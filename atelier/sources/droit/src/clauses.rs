//! Les clauses d'une convention collective qui changent la fin d'un contrat ou un arret : preavis, indemnites de
//! licenciement et de retraite, maintien de salaire, prime d'anciennete, heures en plus, remise du contrat.
//!
//! Le catalogue est `clauses-conventionnelles-base.json`, lu par sa forme (`Table`) une fois tant que le fichier ne
//! change pas ; chaque clause y porte le texte qui la fonde (`source`, verifie par `moteur/fabrication/sources.rs`).
//! Le module rend ce que dit la convention, ou ce qui manque pour le dire ; il ne choisit pas entre la convention et la
//! loi (l'appelant : `engagement::solde`).

use crate::avis::{Detail, Raison, Selon};
use crate::detail;
use crate::emplois;
use crate::fiche::{AnnexeConvention, CategorieConventionnelle, ChampsSalarie, CodeEmploiFt, Idcc, JaugeAnnexe1, Lue, Statut, StatutCategorielRc};
use crate::minima::CleDeGrille;
use crate::natures::MotifDeRupture;
use crate::mois_de_salaire::{Bareme, ParAnnee};
use crate::permanents::{AncienneteRequise, Fondee, ParMotif, TrancheDePreavis};
use socle::date::{Anciennete, Duree, EnJours, EnMois, Jour, Periode};
use crate::source::{regle, regles};
use socle::anciennetes::{Anciennetes, HeuresDeLaSemaine};
use socle::valeur_de_texte::{Ages, Borne, FractionDeTexte, Mots};
use socle::forme::AuMoinsUn;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Jours, MoisDeSalaire, Montant, NombreDeMois, Par, Taux};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// La table livree des clauses conventionnelles, sous `donnees/`.
pub const FICHIER: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("clauses-conventionnelles-base.json");

// ------------------------------------------------------------ le catalogue
regles! {
    /// `clauses-conventionnelles-base.json`, entier : les clauses de chaque convention relevee, sous son IDCC. Une
    /// convention absente n'a pas ses clauses relevees : le moteur calcule la loi seule et le dit.
    pub struct Table {
        pub motifs_economiques: MotifsEconomiques,
        pub conventions: BTreeMap<Idcc, Convention>,
    }
}

socle::noms_fermes! {
    /// Une clause de rupture, que la convention ecrit ou laisse a la loi (`Convention::loi_seule`).
    Section, "la clause d'une convention" {
        Preavis = "preavis",
        IndemniteLicenciement = "indemnite_licenciement",
        MiseALaRetraite = "mise_a_la_retraite",
        DepartALaRetraite = "depart_a_la_retraite",
    }
}

regles! {
    /// Les clauses relevees d'une convention. Une section absente n'est pas relevee ; une section que la convention
    /// laisse a la loi se dit dans `loi_seule`, avec le texte qui vaut alors.
    pub struct Convention {
        /// Les clauses qu'elle laisse a la loi, et ce que la loi en dit.
        pub loi_seule: Option<BTreeMap<Section, Raison>>,
        pub categories: Option<Categories>,
        pub preavis: Option<SectionDuPreavis>,
        pub indemnite_licenciement: Option<Licenciement>,
        /// Son plancher est l'indemnite conventionnelle de licenciement.
        pub rupture_conventionnelle: Option<Fondee>,
        pub mise_a_la_retraite: Option<ClauseDeRetraite>,
        pub depart_a_la_retraite: Option<ClauseDeRetraite>,
        /// Un par groupe d'origines ; ce qu'aucun ne couvre suit la loi.
        pub maintien_de_salaire: Option<AuMoinsUn<MaintienDUnArret>>,
        pub prime_anciennete: Option<PrimeAnciennete>,
        pub heures_supplementaires: Option<HeuresSupplementaires>,
        pub heures_complementaires: Option<HeuresComplementaires>,
        pub remise_du_contrat: Option<RemiseDuContrat>,
        pub avenant_ecrit: Option<AvenantEcrit>,
        pub plafond_conges_spectacles: Option<PlafondCongesSpectacles>,
        pub amplitude_journaliere: Option<BTreeMap<AnnexeConvention, AmplitudeJournaliere>>,
        pub heures_supplementaires_de_la_semaine: Option<BTreeMap<AnnexeConvention, HeuresSupplementairesDeLaSemaine>>,
    }
    designe {
        /// Le titre de la convention, sans ses dates : `idcc_nomme` y cherche le nom qu'un bulletin imprime.
        pub libelle: Mots,
    }
}

regles! {
    /// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE qu'une annexe fixe a ceux qui n'y sont pas artistes, quelle que soit la
    /// nature de leur contrat : celles de la semaine civile au-dela de la duree legale, chacune a la majoration de son rang
    /// (3090, annexe III, titre VII, art. 7.2 ; annexe IV, art. 3.2.9 ; annexe II, III.3, art. 3). Elles valent pour qui la
    /// majoration d'amplitude de la meme annexe vaut (`heures_supplementaires_de_la_semaine`).
    pub struct HeuresSupplementairesDeLaSemaine {
        /// La semaine ou elles se comptent, quand l'annexe la dit.
        pub semaine: Option<Fondee>,
        /// De la premiere heure de la semaine a la derniere.
        pub paliers: AuMoinsUn<HeuresAUnRang>,
        /// La majoration des journees de grande amplitude de la semaine (`AmplitudeJournaliere`) se deduit de la leur
        /// (annexe IV, art. 3.3.1 ; note [1] de l'avenant de salaires du 21/07/2025).
        pub amplitude_deduite: Option<Fondee>,
    }
    designe {
        /// Les seuls metiers qu'elles visent ; absents, tous ceux de l'annexe.
        pub metiers: Option<Vec<emplois::CodeEmploi>>,
    }
}

regle! {
    /// Les heures de ces rangs dans la semaine, a une majoration.
    pub struct HeuresAUnRang {
        pub heures: HeuresDeLaSemaine,
        pub majoration: socle::valeur_de_texte::MajorationDeSalaire,
    }
}

/// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE (`HeuresSupplementairesDeLaSemaine`) qui visent un engagement de la compagnie
/// (convention `idcc`, annexe `annexe` de sa fiche Employeur) pour un salarie qui n'est pas artiste, de metier
/// `metier`. `None` : la convention n'en fixe pas a cette annexe ni a ce metier, ou l'annexe n'est pas dite ; celles de
/// la convention entiere, sinon de la loi, valent alors (`semaine::RegleDeLaSemaine`, qui seule les appelle).
pub(crate) fn heures_supplementaires_de_la_semaine(idcc: Option<&Idcc>, annexe: Option<AnnexeConvention>, metier: Option<&emplois::CodeEmploi>) -> R<Option<HeuresSupplementairesDeLaSemaine>> {
    let Some(annexe) = annexe else { return Ok(None) };
    let t = table()?;
    Ok(t.convention(idcc).and_then(|c| c.heures_supplementaires_de_la_semaine.as_ref()).and_then(|l| l.get(&annexe)).filter(|h| h.metiers.as_ref().is_none_or(|v| metier.is_some_and(|m| v.contains(m)))).cloned())
}

regle! {
    /// LA MAJORATION DES HEURES D'UNE JOURNEE DE GRANDE AMPLITUDE qu'une annexe fixe : un jour dont l'amplitude de travail
    /// passe `amplitude`, les heures de travail effectif au-dela de `au_dela` sont majorees de `majoration` (3090, annexe IV,
    /// titre III, art. 3.3.1 ; l'avenant de salaires du 21/07/2025, note [1] sous les grilles des techniciens de l'annexe 2
    /// et de l'annexe 4). Elle vaut pour tout salarie qui n'est pas artiste (`amplitude_journaliere`). L'amplitude d'un
    /// jour, pauses comprises, ne se deduit pas toujours de ses heures : elle se dit, jour par jour, sur la ligne d'heures
    /// (`engagement::ligne::CaseCochee::Amplitude`) ; mais un jour dont les heures de travail et la pause qu'elles imposent
    /// passent l'amplitude la passe forcement (`passe_forcement`).
    pub struct AmplitudeJournaliere {
        pub amplitude: Borne<Heures>,
        pub au_dela: Borne<Heures>,
        pub majoration: Taux,
    }
}

impl AmplitudeJournaliere {
    /// UN JOUR DE `heures` HEURES DE TRAVAIL PASSE-T-IL FORCEMENT L'AMPLITUDE ? Oui quand la pause que la loi leur donne
    /// (`permanents::PauseDuJour`), ajoutee a elles, la passe : 9 h 40 de travail et 20 minutes de pause font 10 h, donc
    /// au-dela de 9 h 40 l'amplitude passe 10 h. Le seuil se compte en minutes, exactement.
    pub fn passe_forcement(&self, heures: Heures) -> R<bool> {
        let regles = crate::permanents::regles()?;
        let pause = &regles.heures_en_plus.pause_du_jour;
        Ok(pause.des.retient(heures) && self.amplitude.reportee(Heures::en_minutes).retient(heures.en_minutes() + pause.duree))
    }

    /// CELLES DES `heures` D'UN JOUR DE GRANDE AMPLITUDE QU'ELLE MAJORE ; `None` : aucune.
    pub fn majorees(&self, heures: Heures) -> Option<Heures> {
        self.au_dela.retient(heures).then(|| heures - self.au_dela.nombre())
    }
}

/// LA MAJORATION DES JOURNEES DE GRANDE AMPLITUDE (`AmplitudeJournaliere`) qui vise un engagement de la compagnie
/// (convention `idcc`, annexe `annexe` de sa fiche Employeur) dont la carte dit ce `statut` : celle que la convention
/// fixe a cette annexe, pour un salarie qui n'est pas artiste (le titre III de l'annexe IV vaut pour le personnel
/// technique et le personnel administratif ; la note de l'avenant de salaires est sous les grilles des techniciens).
/// `None` : la convention n'en fixe pas a cette annexe, l'annexe n'est pas dite, le salarie est artiste, ou son statut
/// n'est pas encore dit (rien ne se devine).
pub fn amplitude_journaliere(idcc: Option<&Idcc>, annexe: Option<AnnexeConvention>, statut: Option<Statut>) -> R<Option<AmplitudeJournaliere>> {
    if statut != Some(Statut::Technicien) {
        return Ok(None);
    }
    let Some(annexe) = annexe else { return Ok(None) };
    let t = table()?;
    Ok(t.convention(idcc).and_then(|c| c.amplitude_journaliere.as_ref()).and_then(|l| l.get(&annexe)).cloned())
}

regles! {
    /// LE PLAFOND JOURNALIER DE LA BASE CONGES SPECTACLES qu'un accord de la convention fixe. `principe` : la loi borne
    /// l'indemnite journaliere au chiffre de la convention, Audiens en fait la base de la cotisation. Seuls les montants que
    /// l'accord ecrit pour des emplois qu'il nomme sont releves ; un plafond qui se calcule d'un minimum de la grille ne
    /// l'est pas, le moteur ne sachant pas toujours quel minimum s'applique. L'accord n'etant pas etendu, seule la compagnie
    /// sait s'il la lie : la case `plafond_conges_spectacles` de sa fiche, que seule une convention qui en a un ouvre
    /// (`champs-base.json`, `si`).
    pub struct PlafondCongesSpectacles {
        pub principe: Fondee,
        pub par_emploi: Vec<PlafondDesEmplois>,
    }
}

regle! {
    /// Le plafond journalier que l'accord ecrit pour ces emplois (les codes de la nomenclature des emplois du spectacle).
    pub struct PlafondDesEmplois {
        pub par_jour: Par<Montant, Jours>,
    }
    designe {
        pub emplois: Vec<CodeEmploiFt>,
    }
}

/// LE PLAFOND JOURNALIER DE LA BASE CONGES SPECTACLES du salarie dont le metier est `code`, quand la compagnie dit que
/// l'accord de sa convention la lie (`applique`, la case de sa fiche) : celui que l'accord ecrit pour cet emploi.
/// `None` : la compagnie ne le dit pas (la base reste le brut : Audiens, « À défaut, il convient d'appliquer la règle
/// générale »), la convention n'a pas de plafond releve, ou l'accord n'ecrit pas de montant pour cet emploi.
pub fn plafond_conges_spectacles(idcc: Option<&Idcc>, applique: Option<bool>, code: Option<&CodeEmploiFt>) -> R<Option<Par<Montant, Jours>>> {
    if applique != Some(true) {
        return Ok(None);
    }
    let (Some(conv), Some(code)) = (releve(idcc)?, code) else { return Ok(None) };
    Ok(conv.plafond_conges_spectacles.and_then(|p| p.par_emploi.into_iter().find(|e| e.emplois.contains(code)).map(|e| e.par_jour)))
}

impl Convention {
    /// Pourquoi la loi seule vaut pour cette clause, si la convention la lui laisse.
    fn loi_seule(&self, s: Section) -> Option<&Raison> {
        self.loi_seule.as_ref().and_then(|l| l.get(&s))
    }
}

regles! {
    /// Les categories de la convention (`classification` : le texte qui les nomme), chacune dite en mots, ce que le bulletin
    /// imprime.
    pub struct Categories {
        pub classification: Fondee,
        /// Les fonctions que la convention range parmi ses cadres de direction, dans une de ses annexes.
        pub cadres_de_direction: Option<CadresDeDirection>,
    }
    designe {
        pub valeurs: BTreeMap<CategorieConventionnelle, Mots>,
        /// Vrai : la convention ne distingue que le cadre et le non-cadre, et la case cadre de la fiche le dit.
        pub cadre_ou_non_cadre: Option<bool>,
        /// La categorie de chaque niveau de la grille 3090 (`emplois-base.json`, `classification_3090.niveau`).
        pub par_niveau_3090: Option<BTreeMap<CleDeGrille, CategorieConventionnelle>>,
        /// La categorie de chaque classement que le catalogue donne au metier dans cette convention
        /// (`emplois::Metier::cle_par_classement` : le groupe d'un emploi autre qu'artistique de la 1285, XI.3.1).
        pub par_classement: Option<BTreeMap<CleDeGrille, CategorieConventionnelle>>,
    }
}

regle! {
    /// LES CADRES DE DIRECTION D'UNE ANNEXE DE LA CONVENTION (`CategorieConventionnelle::CadreDeDirection`) : les
    /// fonctions d'une grille a un niveau, que son texte nomme ainsi (3090, annexe I, titre V, art. 5.1 : « les fonctions
    /// administratives classifiées en cadre groupe 1 »). Le metier de l'engagement le dit par son niveau
    /// (`emplois-base.json`, `classification_3090`), dans l'annexe que la fiche de l'employeur dit.
    pub struct CadresDeDirection {}
    designe {
        pub annexe: AnnexeConvention,
        pub grille: CleDeGrille,
        pub niveau: CleDeGrille,
    }
}

regle! {
    /// LES FINS DE CONTRAT POUR MOTIF ECONOMIQUE (S21.G00.62.002), qu'une convention distingue des autres licenciements : le
    /// licenciement economique et tout ce que la loi y assimile (L1233-3).
    pub struct MotifsEconomiques {}
    designe {
        pub motifs: Vec<MotifDeRupture>,
    }
}

regles! {
    /// Ce qu'une convention ecrit du preavis : par categorie, ou le meme pour toutes. Le depart et la mise a la retraite ont le
    /// leur quand sa clause le dit (`ClauseDeRetraite.preavis`) ; un motif sans preavis selon la loi n'en a pas ici non plus
    /// (`permanents::raison_sans_preavis`). Ce qu'elle en dit pour un salarie : `PreavisDit`.
    pub struct SectionDuPreavis {
        /// Les autres motifs de rupture (S21.G00.62.002) que la convention laisse sans preavis.
        pub motifs_hors_preavis: Option<ParMotif>,
        pub toutes_categories: Option<PreavisDeLaCategorie>,
        pub par_categorie: Option<BTreeMap<CategorieConventionnelle, PreavisDeLaCategorie>>,
        /// Les mois de plus que l'age du salarie donne a son licenciement : la derniere de ces lignes ou il est.
        pub supplements_d_age: Option<AuMoinsUn<SupplementDAge>>,
    }
}

regles! {
    /// Le preavis d'une categorie : celui du licenciement, et celui de la demission quand il differe (sans `demission`, le
    /// preavis est reciproque ; une liste vide : la convention n'en fixe pas).
    pub struct PreavisDeLaCategorie {
        pub par_semaine: Option<PreavisParSemaine>,
        pub licenciement: Vec<TrancheDePreavis>,
        pub demission: Option<Vec<TrancheDePreavis>>,
        /// Celui que la convention ecrit a part pour certains ages, licenciement et demission : la derniere de ces lignes ou est
        /// le salarie.
        pub par_age: Option<AuMoinsUn<PreavisAUnAge>>,
    }
}

regle! {
    /// Un preavis entier a ces ages et a ces anciennetes.
    pub struct PreavisAUnAge {
        pub ages: Ages,
        pub anciennete: Option<Anciennetes>,
        pub duree: Duree<EnMois>,
    }
}

regle! {
    /// Un preavis en jours, autant pour chaque semaine calendaire de ces anciennetes, sous un plafond.
    pub struct PreavisParSemaine {
        pub anciennete: Anciennetes,
        pub par_semaine: Duree<EnJours>,
        pub plafond: Duree<EnJours>,
    }
}

regle! {
    /// Des mois de preavis de plus a ces ages, au licenciement.
    pub struct SupplementDAge {
        pub ages: Ages,
        pub duree: Duree<EnMois>,
    }
}

regles! {
    /// L'indemnite de licenciement de la convention commune, et les clauses d'annexe qui la remplacent pour certains.
    pub struct Licenciement {
        pub anciennete: AncienneteRequise,
        /// Les motifs qu'elle laisse a la loi seule, au-dela de ceux que la loi prive d'indemnite.
        pub motifs_sans_indemnite: Option<ParMotif>,
        pub bareme: Bareme,
        /// Celui des motifs economiques, quand il differe.
        pub economique: Option<Bareme>,
        /// Avant le bareme, a ces anciennetes.
        pub avant: Option<ParAnnee>,
        /// La derniere de ces lignes ou le salarie est, par son age et son anciennete.
        pub majorations_d_age: Option<AuMoinsUn<MajorationDAge>>,
        pub plafond: Option<PlafondEnMois>,
        pub par_annexe: Option<BTreeMap<AnnexeConvention, ClausesDAnnexe>>,
    }
}

regle! {
    /// Ce que l'indemnite ne depasse pas.
    pub struct PlafondEnMois {
        pub mois_de_salaire: MoisDeSalaire,
    }
}

regle! {
    /// Une indemnite majoree a ces ages : son pourcentage, et ce qu'elle vaut au moins.
    pub struct MajorationDAge {
        pub ages: Ages,
        pub anciennete: Anciennetes,
        pub pourcentage: Option<Taux>,
        pub au_moins: Option<MoisDeSalaire>,
    }
}

regles! {
    pub struct ClausesDAnnexe {
        pub technicien: Option<ClauseDAnnexe>,
        pub cadre_de_direction: Option<ClauseDAnnexe>,
        pub artiste: Option<ClauseDAnnexe>,
    }
}

regles! {
    /// La clause d'une annexe qui remplace l'indemnite commune pour une categorie.
    pub struct ClauseDAnnexe {
        /// Pour qui elle est.
        pub principe: Fondee,
        pub anciennete: Option<AncienneteRequise>,
        /// Ses lectures : deux qui divergent, et l'appelant demande le montant retenu.
        pub lectures: BTreeMap<Lecture, Bareme>,
        pub plafond: Option<PlafondEnMois>,
        /// Le salaire de reference s'entend hors primes.
        pub hors_primes: Option<Fondee>,
        /// Au motif economique, l'annexe renvoie a la loi.
        pub economique_a_la_loi: Option<Fondee>,
    }
}

socle::noms_fermes! {
    /// COMMENT SE LIT UNE INDEMNITE DE LICENCIEMENT quand son texte a deux lectures, telle que la phrase la nomme.
    Lecture, "la lecture d'une indemnité" {
        Convention = "convention",
        SansMajorationDAge = "sans_majoration_age",
        ParTranches = "par_tranches",
        ParBandes = "par_bandes",
        AuProrata = "au_prorata",
        AnneesEntieres = "annees_entieres",
    }
}

regles! {
    /// L'indemnite d'une mise ou d'un depart a la retraite.
    pub struct ClauseDeRetraite {
        pub indemnite: IndemniteDeRetraite,
        /// Son preavis, quand la clause en fixe un a part.
        pub preavis: Option<TrancheDePreavis>,
        /// Le delai d'information : rappele, pas paye.
        pub prevenance: Option<Prevenance>,
        /// La clause du cadre de direction, relevee et non calculee : l'appelant demande le montant.
        pub cadre_de_direction: Option<AncienneteRequise>,
    }
}

regle! {
    pub struct Prevenance {
        pub delai: Duree<EnMois>,
    }
}

regles! {
    /// Son montant : un bareme a elle, ou celui d'une autre clause de la convention, a laquelle son texte renvoie.
    pub enum IndemniteDeRetraite {
        Bareme(Bareme),
        CommeLeLicenciement(Fondee),
        CommeLeLicenciementEconomique(Fondee),
        CommeLeDepart(Fondee),
    }
}

regles! {
    /// LE MAINTIEN DE SALAIRE D'UN ARRET des origines qu'il couvre : ce que la convention garantit a l'anciennete du salarie, au
    /// premier jour de l'absence.
    pub struct MaintienDUnArret {
        pub principe: PrincipeDuMaintien,
        /// L'anciennete qu'elle demande ; aucune, quand elle n'en demande pas.
        pub anciennete: Option<AncienneteRequise>,
        /// Ce qu'elle garantit deja avant cette anciennete, a certaines de ces origines.
        pub avant: Option<MaintienAvantLAnciennete>,
        /// Absente : elle n'en ecrit aucune, ou l'ecarte.
        pub carence: Option<CarenceDUnArret>,
        /// De la plus courte anciennete a la plus longue : la derniere atteinte vaut.
        pub lignes: AuMoinsUn<LigneDeMaintien>,
        pub majoration: Option<crate::permanents::Majoration>,
        /// Le salarie ne percoit pas plus que son net, sommes de toutes provenances.
        pub plafond_net: Option<Fondee>,
        /// Elle donne la subrogation a tout salarie.
        pub subrogation: Option<Fondee>,
        /// Les jours deja indemnises qu'elle retire de ses tranches ; absent, elle n'en retire aucun.
        pub deja_indemnises: Option<CompteDesJoursIndemnises>,
    }
}

regle! {
    /// La periode ou se comptent les jours deja indemnises (`maintien::JoursDejaIndemnises`).
    pub struct CompteDesJoursIndemnises {
        pub durant: Option<Duree<EnMois>>,
    }
    designe {
        pub depuis: crate::maintien::DepartDuCompte,
    }
}

regle! {
    /// Les origines que l'article nomme, et le salaire, brut ou net, dont il garantit une part.
    pub struct PrincipeDuMaintien {}
    designe {
        pub couvre: Vec<crate::maintien::Origine>,
        pub base: crate::maintien::Base,
    }
}

regle! {
    pub struct MaintienAvantLAnciennete {
        pub anciennete: Anciennetes,
        pub tranches: Vec<crate::maintien::Tranche>,
    }
    designe {
        pub couvre: Vec<crate::maintien::Origine>,
    }
}

regles! {
    /// La carence, telle que l'article l'ecrit.
    pub enum CarenceDUnArret {
        /// Des jours que l'indemnisation passe.
        Dure(crate::permanents::CarenceDuMaintien),
        /// Le jour de l'arret ou elle commence.
        IndemniseDes(crate::permanents::DebutDesIndemnites),
    }
}

impl CarenceDUnArret {
    pub fn jours(&self) -> Duree<EnJours> {
        match self {
            CarenceDUnArret::Dure(c) => c.jours,
            CarenceDUnArret::IndemniseDes(d) => d.rang.duree().avant_ce_rang(),
        }
    }

    pub fn source(&self) -> &crate::source::Fondement {
        match self {
            CarenceDUnArret::Dure(c) => &c.source,
            CarenceDUnArret::IndemniseDes(d) => &d.source,
        }
    }
}

regle! {
    /// Ce que l'article garantit a ces anciennetes ; sans elles, a toutes.
    pub struct LigneDeMaintien {
        pub anciennete: Option<Anciennetes>,
        pub tranches: Vec<crate::maintien::Tranche>,
    }
}

regle! {
    /// La prime d'anciennete des techniciens d'une annexe : un pourcentage par annee de presence, `apres` tant d'annees,
    /// sous un plafond, du salaire conventionnel de la grille en vigueur.
    pub struct PrimeAnciennete {
        pub apres: Borne<Duree<EnMois>>,
        pub par_annee: Taux,
        pub plafond: Taux,
    }
    designe {
        pub annexe: AnnexeConvention,
        /// Les familles de metiers payees a la grille du costume.
        pub familles_costume: Vec<crate::emplois::FamilleDeMetier>,
        /// La ligne de la grille de chaque niveau 3090.
        pub niveaux: BTreeMap<CleDeGrille, CleDeGrille>,
        /// Le salaire conventionnel de chaque niveau : la ligne des montants de l'annexe (`minima::Annexe::montants`) qui le
        /// fixe. Le montant se lit dans la grille qui lie la compagnie : il n'est ecrit qu'une fois.
        pub costume: BTreeMap<CleDeGrille, CleDeGrille>,
        /// De meme pour les techniques, par jauge de la salle, la case de la fiche Employeur (`jauge_annexe_1`).
        pub technique: BTreeMap<JaugeAnnexe1, BTreeMap<CleDeGrille, CleDeGrille>>,
    }
}

regles! {
    /// Les heures supplementaires : le contingent annuel, et les paliers annuels de majoration quand la convention les
    /// fixe (au-dela du dernier, `au_dela_du_contingent`).
    pub struct HeuresSupplementaires {
        pub contingent: Option<ContingentAnnuel>,
        /// Au moins un, quand la convention les fixe ; ils se lisent avec `au_dela_du_contingent`.
        pub paliers_annuels: Option<PaliersAnnuels>,
    }
}

regle! {
    pub struct ContingentAnnuel {
        pub heures: Heures,
    }
}

regles! {
    /// LES PALIERS DES HEURES SUPPLEMENTAIRES DE L'ANNEE : la n-ieme prend la majoration du sien, et celles d'apres le dernier,
    /// `au_dela_du_contingent`.
    pub struct PaliersAnnuels {
        pub paliers: AuMoinsUn<PalierDHeures>,
        pub au_dela_du_contingent: crate::permanents::HeuresSuivantes,
    }
}

regle! {
    /// `heures` de plus a `majoration`.
    pub struct PalierDHeures {
        pub heures: socle::grandeurs::HeuresSupplementaires,
        pub majoration: socle::valeur_de_texte::MajorationDeSalaire,
    }
}

regle! {
    /// Les heures complementaires : la part du contrat qu'elles peuvent atteindre.
    pub struct HeuresComplementaires {
        pub plafond: FractionDeTexte,
    }
}

regle! {
    /// La remise du contrat a duree determinee, plus tot que la loi pour les metiers qu'elle nomme.
    pub struct RemiseDuContrat {
        pub jours_ouvrables_avant: socle::date::DelaiEnJoursOuvrables,
    }
    designe {
        pub metiers: Vec<emplois::CodeEmploi>,
    }
}

regle! {
    /// L'avenant ecrit qui modifie le contrat : au plus tard tant de jours ouvres apres l'accord des parties (3090,
    /// art. 7.1 ; 1285, V.3).
    ///
    /// Délai de l'avenant écrit qu'une convention fixe après l'accord des parties : 3090, art. 7.1 ; 1285, V.3 : 15
    /// jours ouvrés), d'où l'échéance de l'avenant à faire, comptée depuis la validation de la version qu'il fait
    /// signer (`droit::echeances::avenant_ecrit`.
    pub struct AvenantEcrit {
        pub jours_ouvres_apres: socle::date::JoursOuvres,
    }
    designe {
        /// L'article ne vise que les contrats a duree indeterminee (3090, art. 7.1, « Contrats à durée
        /// indéterminée ») ; sinon, tout contrat (1285, V.3).
        pub duree_indeterminee_seulement: bool,
    }
}

/// Le catalogue livre, rangé dans le programme.
pub fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/clauses-conventionnelles-base.json"), socle::du_logiciel!("Les clauses conventionnelles livrées ne se lisent pas."), Ok)
}

/// Une clause que la convention laisse a la loi n'est pas aussi relevee. Rangé dans le programme, le catalogue ne
/// change plus apres la compilation : il se controle dans la suite, avant qu'un binaire ne parte.
#[cfg(test)]
#[test]
fn une_clause_laissee_a_la_loi_n_est_pas_relevee() {
    let tenue = |t: &Table| -> R<()> {
        for (idcc, c) in &t.conventions {
            let releves = [
                (Section::Preavis, c.preavis.is_some()),
                (Section::IndemniteLicenciement, c.indemnite_licenciement.is_some()),
                (Section::MiseALaRetraite, c.mise_a_la_retraite.is_some()),
                (Section::DepartALaRetraite, c.depart_a_la_retraite.is_some()),
            ];
            if let Some((s, _)) = releves.iter().find(|(s, releve)| *releve && c.loi_seule.as_ref().is_some_and(|l| l.contains_key(s))) {
                return Err(socle::echec::livree(&FICHIER, &format!("conventions.{}.loi_seule.{:?}", idcc, s)));
            }
        }
        Ok(())
    };
    if let Err(e) = table().and_then(|t| tenue(&t)) {
        panic!("{}", e);
    }
}

impl Table {
    /// La convention `idcc` ; `None` : elle n'est pas relevee, ou la compagnie n'a pas d'IDCC.
    pub fn convention(&self, idcc: Option<&Idcc>) -> Option<&Convention> {
        idcc.and_then(|i| self.conventions.get(i))
    }
}

/// Les clauses relevees de cette convention, ou `None` si elles ne le sont pas (ou si la compagnie n'a pas d'IDCC).
pub fn releve(idcc: Option<&Idcc>) -> R<Option<Convention>> {
    Ok(table()?.convention(idcc).cloned())
}

// ------------------------------------------------------------ les aides
#[track_caller]
fn manque(cle: &str) -> socle::echec::Echec {
    socle::echec::livree(&FICHIER, cle)
}

/// Pour les phrases : « la convention 3090 », ou « la convention collective » quand l'IDCC manque.
pub fn nom(idcc: Option<&Idcc>) -> String {
    match idcc {
        Some(i) => format!("la convention {}", i),
        None => "la convention collective".to_string(),
    }
}

/// Les mots d'un nom de convention qui la distinguent : sans accent ni ponctuation, sans les mots que tout titre de
/// convention porte (« convention collective nationale »), les mots de liaison, les dates.
fn mots_du_nom(nom: &str) -> std::collections::BTreeSet<String> {
    const COMMUNS: &[&str] = &[
        "convention", "collective", "nationale", "ccn", "pour", "des", "les", "aux", "dans", "janvier", "fevrier", "mars",
        "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre",
    ];
    socle::texte::cle_recherche(nom)
        .split(' ')
        .filter(|m| m.chars().count() > 2 && m.chars().all(char::is_alphabetic) && !COMMUNS.contains(m))
        .map(str::to_string)
        .collect()
}

/// L'IDCC d'une convention que le bulletin nomme sans son numéro : celle, seule, dont le libellé de la table (le
/// titre de la convention dans KALI) porte tous les mots distinctifs du nom imprimé. Un nom que plusieurs conventions
/// portent (« spectacle », « production »), ou qu'aucune ne porte entier, ne donne rien : rien ne se devine (règle 1).
pub fn idcc_nomme(nom: &str) -> R<Option<crate::fiche::Idcc>> {
    let lus = mots_du_nom(nom);
    if lus.is_empty() {
        return Ok(None);
    }
    let t = table()?;
    let mut trouves = t.conventions.iter().filter(|(_, c)| lus.is_subset(&mots_du_nom(c.libelle.as_str())));
    match (trouves.next(), trouves.next()) {
        (Some((idcc, _)), None) => Ok(Some(idcc.clone())),
        _ => Ok(None),
    }
}

/// LA CONVENTION COLLECTIVE QU'UNE PIECE IMPRIME (un bulletin, un contrat) : son IDCC (« IDCC n° 3090 - ... »), sinon
/// la convention que son nom designe, et elle seule (`idcc_nomme`) ; rien si le texte ne la dit pas.
pub fn idcc_imprime(texte: &str) -> R<Option<crate::fiche::Idcc>> {
    let haut = texte.to_uppercase();
    if let Some(i) = haut.find("IDCC") {
        let apres: String = haut[i + 4..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
        let saut = haut[i + 4..].chars().take_while(|c| !c.is_ascii_digit()).count();
        if saut <= 6 {
            if let Ok(idcc) = crate::fiche::Idcc::lire(&apres) {
                return Ok(Some(idcc));
            }
        }
    }
    idcc_nomme(texte)
}

/// Une categorie de la convention dite en mots (« agent de maîtrise », « non-cadre »), telle que la fiche la nomme.
pub fn categorie_en_mots(c: &CategorieConventionnelle) -> String {
    match c {
        CategorieConventionnelle::Artiste => "artiste",
        CategorieConventionnelle::Employe => "employé",
        CategorieConventionnelle::Technicien => "technicien",
        CategorieConventionnelle::AgentDeMaitrise => "agent de maîtrise",
        CategorieConventionnelle::Cadre => "cadre",
        CategorieConventionnelle::CadreDeDirection => "cadre de direction",
        CategorieConventionnelle::NonCadre => "non-cadre",
    }
    .into()
}

/// La categorie `c` dite par la convention `idcc`, telle que le bulletin l'imprime, ou `None` si la convention ne la nomme pas.
pub fn categorie_imprimee(idcc: Option<&Idcc>, c: &CategorieConventionnelle) -> R<Option<String>> {
    let t = table()?;
    Ok(t.convention(idcc).and_then(|conv| conv.categories.as_ref()).and_then(|s| s.valeurs.get(c)).map(|l| l.as_str().to_string()))
}

fn non_relevees(idcc: Option<&Idcc>) -> Detail {
    detail!("les clauses de {} ne sont pas relevées", nom(idcc))
}

// ------------------------------------------------------------ la categorie
/// CE QUE L'ENGAGEMENT DIT DU SALARIE la ou la fiche le dit aussi : il l'emporte sur elle. Chaque champ seulement
/// quand l'engagement le dit ; `Default` : il ne dit rien.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DitParLEngagement {
    pub statut: Option<Statut>,
    /// Le metier qu'il choisit, lu (`emplois::CodeEmploi::metier`).
    pub metier: Option<emplois::Metier>,
    pub debut: Option<Jour>,
    /// Le niveau de son metier dans la grille de fonctions, que sa carte dit quand le catalogue ne le sait pas
    /// (`emplois::Metier::niveau_a_dire`, `saisie::Carte.niveau`).
    pub niveau: Option<CleDeGrille>,
}

impl DitParLEngagement {
    /// Le metier de la paie (`emplois::metier_paye`) : celui que l'engagement choisit, sinon celui que nomme le code
    /// emploi de la fiche.
    fn metier_lu(&self, fiche: &ChampsSalarie) -> R<Option<emplois::Metier>> {
        emplois::metier_paye(self.metier.as_ref(), fiche.code_emploi_ft.dite())
    }
}

/// La categorie conventionnelle d'un salarie pour CET engagement : `categorie` vaut `None` quand rien ne permet de la
/// lire sans deviner, et `source` dit alors a la personne quoi faire ; `grille` est celle du niveau 3090 du metier.
#[derive(Debug, Clone, PartialEq)]
pub struct Profil {
    pub categorie: Option<CategorieConventionnelle>,
    pub grille: Option<CleDeGrille>,
    pub source: String,
    /// La phrase du calcul qui a besoin de l'annexe de la convention et ne l'a pas : le metier est une fonction de
    /// direction (`CadresDeDirection`) et la fiche Employeur ne dit pas son annexe. L'indemnite de licenciement et la
    /// mise a la retraite refusent en la disant ; le reste se calcule (le preavis d'un cadre de direction est celui d'un
    /// cadre).
    pub annexe_a_dire: Option<String>,
}

/// CE QUE LA CONVENTION `idcc` DIT DE LA CATEGORIE D'UN METIER NON CADRE (40.003 = 04), et d'ou : la seule lecture de
/// la categorie d'un non-cadre, que lisent les clauses (`profil`) et la DSN (`emplois::Metier::statut_non_cadre`).
///
/// La catégorie d'un métier non cadre selon le texte de la convention de l'engagement : 2642 IV.1, 3090 tableau des
/// niveaux, 1285 XI.3.1), seule lecture que suivent le profil, le bulletin et la DSN 40.002
/// (`clauses::categorie_du_non_cadre`.
pub struct LectureDuNonCadre {
    pub categorie: CategorieConventionnelle,
    pub dit: String,
}

/// LA CATEGORIE QUE LA CONVENTION `idcc` DONNE AU METIER `m` NON CADRE, au niveau que l'engagement dit (`niveau_dit`),
/// par son texte, et par lui seul : la 2642 et les conventions qui ne distinguent que le cadre et le non-cadre
/// (`Categories::cadre_ou_non_cadre`, IV.1 pour la 2642) ; la 3090, par le niveau du metier dans sa grille (art. 6.3,
/// `par_niveau_3090`), et pour un niveau qu'elle range chez ses cadres, le classement non cadre que le metier dit
/// lui-meme (`Metier::classement_dit`, `categorie_du_classement`), sinon cadre ; la 1285, par le groupe que le catalogue
/// donne au metier (XI.3.1, `par_classement`). `None` : la convention ne le dit pas par le metier (la 1790, la 2121).
pub fn categorie_du_non_cadre(idcc: Option<&Idcc>, m: &emplois::Metier, niveau_dit: Option<&CleDeGrille>) -> R<Option<LectureDuNonCadre>> {
    let t = table()?;
    let Some(sec) = t.convention(idcc).and_then(|c| c.categories.as_ref()) else { return Ok(None) };
    let code = &m.code;
    let lu = |categorie, dit: String| Ok(Some(LectureDuNonCadre { categorie, dit }));
    if sec.cadre_ou_non_cadre == Some(true) {
        return lu(CategorieConventionnelle::NonCadre, format!("le métier {} n'est pas cadre", code));
    }
    // Le niveau de son metier : celui que l'engagement dit quand il est a dire (l'engagement ne le disant pas, aucun : le
    // plus bas d'une grille qui hesite ne vaut que pour l'aide, `Metier::niveau_sur`) ; sinon celui du catalogue, dans sa
    // grille. Un niveau que la grille ne range pas ne dit rien (la DSN le refuse : `Metier::statut_non_cadre`).
    let niveau = match m.niveau_a_dire() {
        true => m.niveau_paye(niveau_dit).cloned(),
        false => m.classification_3090().map(|c| c.niveau.clone()),
    };
    let du_niveau = sec.par_niveau_3090.as_ref().zip(niveau.as_ref()).and_then(|(p, n)| p.get(n).copied());
    if let (Some(c), Some(niveau)) = (du_niveau, niveau.as_ref()) {
        if c != CategorieConventionnelle::Cadre {
            return lu(c, format!("le niveau 3090 du métier {} ({})", code, niveau));
        }
        return match m.classement_dit(idcc).and_then(categorie_du_classement) {
            Some(c) => lu(c, format!("le classement conventionnel du métier {}", code)),
            None => lu(CategorieConventionnelle::Cadre, format!("le niveau 3090 du métier {} ({})", code, niveau)),
        };
    }
    let par_classement = match (sec.par_classement.as_ref(), idcc) {
        (Some(p), Some(i)) => m.cle_par_classement(i)?.and_then(|k| p.get(&k).copied().map(|c| (k, c))),
        _ => None,
    };
    match par_classement {
        Some((k, c)) => lu(c, format!("le classement du métier {} dans {} ({})", code, nom(idcc), k)),
        None => Ok(None),
    }
}

/// LE METIER `m` EST-IL UNE FONCTION DE DIRECTION de la convention `idcc` (`CadresDeDirection`), quelle que soit
/// l'annexe ? Sa fonction, au niveau de la grille que le texte nomme ; un niveau dont la grille hesite (`parmi`) ne le
/// dit pas. L'annexe ou la fonction vaut, `None` sinon.
fn fonction_de_direction<'t>(sec: Option<&'t Categories>, m: &emplois::Metier) -> Option<&'t CadresDeDirection> {
    let dir = sec.and_then(|s| s.cadres_de_direction.as_ref())?;
    m.classification_3090().is_some_and(|c| c.grille == dir.grille && c.niveau == dir.niveau && c.parmi.is_none()).then_some(dir)
}

/// LA CATEGORIE D'UN SALARIE DANS LA CONVENTION, POUR UN ENGAGEMENT : l'engagement et son metier seuls la disent (le
/// metier appartient a l'engagement ; la fiche du salarie ne la dit pas, sauf, comme pour la DSN, cadre ou non quand la
/// carte n'a pas de metier). Le statut artiste ; cadre ou non, tel que la DSN le declare (`emplois::cadre_du_contrat` :
/// le statut categoriel que l'emploi de l'engagement ecrit sur `fiche`, la fiche telle que l'engagement la voit), et le
/// cadre de direction de l'annexe de l'entreprise (`annexe`) dont la convention nomme la fonction (`CadresDeDirection`) ;
/// non cadre, ce que la convention en dit par le metier (`categorie_du_non_cadre`, que la DSN lit aussi). Le metier est
/// celui de la paie (`emplois::metier_paye`) : celui que la carte choisit, sinon celui que nomme le code emploi de `fiche`.
pub fn profil(idcc: Option<&Idcc>, annexe: Option<AnnexeConvention>, fiche: &ChampsSalarie, e: &DitParLEngagement) -> R<Profil> {
    let t = table()?;
    let sec = t.convention(idcc).and_then(|c| c.categories.as_ref());
    let m = e.metier_lu(fiche)?;
    let c3090 = m.as_ref().and_then(|m| m.classification_3090());
    let grille = c3090.map(|c| c.grille.clone());
    let profil = |categorie: Option<CategorieConventionnelle>, source: String| Profil { categorie, grille: grille.clone(), source, annexe_a_dire: None };

    let statut = match (e.statut, &m) {
        (Some(s), _) => Some(s),
        (None, Some(m)) => Some(m.statut()),
        (None, None) => None,
    };
    if statut == Some(Statut::Artiste) {
        return Ok(profil(Some(CategorieConventionnelle::Artiste), "le statut artiste".into()));
    }
    let Some(m) = m.as_ref() else {
        return Ok(profil(None, "l'engagement n'a pas de métier : choisissez-le sur sa carte".into()));
    };
    // Le code que les phrases citent : celui du metier de la paie (son code propre, pas le voisin qu'il declare).
    let code = &m.code;
    let lu = profil_hors_direction(idcc, fiche, e, m, &profil)?;
    // Le cadre de direction : sa fonction, dans l'annexe de l'entreprise que le texte nomme ; le bulletin imprime ce
    // qu'il imprimait. Sans annexe dite, rien ne dit s'il l'est : ce qui en a besoin refuse (`annexe_a_dire`).
    let Some(dir) = fonction_de_direction(sec, m) else { return Ok(lu) };
    Ok(match annexe {
        Some(a) if a == dir.annexe => Profil {
            categorie: Some(CategorieConventionnelle::CadreDeDirection),
            source: format!("le métier {} est une fonction de direction", code),
            ..lu
        },
        Some(_) => lu,
        None => Profil {
            annexe_a_dire: Some(format!(
                "le métier {} est une fonction de direction, que {} dit cadre de direction dans son annexe {} : dire l'annexe de la convention sur la fiche Employeur (« Annexe »)",
                code,
                nom(idcc),
                dir.annexe
            )),
            ..lu
        },
    })
}

/// `profil`, sans le cadre de direction.
fn profil_hors_direction(
    idcc: Option<&Idcc>,
    fiche: &ChampsSalarie,
    e: &DitParLEngagement,
    m: &emplois::Metier,
    profil: &dyn Fn(Option<CategorieConventionnelle>, String) -> Profil,
) -> R<Profil> {
    let code = &m.code;
    let est_cadre = emplois::cadre_du_contrat(fiche, Some(m), idcc, e.niveau.as_ref())?.map(|rc| rc == StatutCategorielRc::Cadre);
    let Some(est_cadre) = est_cadre else {
        if e.metier.is_none() {
            return Ok(profil(None, "l'engagement n'a pas de métier, et la fiche ne dit pas s'il est cadre : choisissez le métier sur sa carte".into()));
        }
        return Ok(profil(None, format!(
            concat!("le métier {} ne dit pas s'il est cadre : choisissez sur la carte un métier qui le dit, ou créez-le dans ", crate::page!(Metiers)),
            code
        )));
    };
    if est_cadre {
        return Ok(profil(Some(CategorieConventionnelle::Cadre), format!("le métier {} est cadre", code)));
    }
    if let Some(l) = categorie_du_non_cadre(idcc, m, e.niveau.as_ref())? {
        return Ok(profil(Some(l.categorie), l.dit));
    }
    Ok(profil(None, format!(
        concat!("le métier {} ne dit pas la catégorie du salarié dans {} : choisissez sur la carte un métier qui la dit, ou créez-le dans ", crate::page!(Metiers)),
        code,
        nom(idcc)
    )))
}

/// LA CATEGORIE DANS LA CONVENTION QUE DIT UN CLASSEMENT NON CADRE DE LA DSN (S21.G00.40.002,
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`, l. 135-136 : « Le classement s'entend au sens de la
/// convention collective applicable dans l'entreprise » ; les valeurs, l. 145-147). Chacune des trois est une INFERENCE : 05, «
/// profession intermédiaire (technicien, contremaître, agent de maîtrise, clergé) », agent de maitrise : la norme
/// met technicien et agent de maitrise ensemble sous 05, et le choix tient parce que la grille de la 3090 (art. 6.3,
/// KALIARTI000028157356 ; `categories.par_niveau_3090` de `clauses-conventionnelles-base.json`) n'a pas de categorie
/// technicien parmi ses non-cadres ; 06, « employé administratif d'entreprise, de commerce, agent de service », employe,
/// pour la meme raison ; 07, « ouvriers qualifiés et non qualifiés », employe : les « Employés » de la grille de
/// fonctions technique de la 3090 se declarent 07 (`statut_conventionnel` dans la `note` de `emplois-base.json`), et
/// c'est cette lecture, a rebours, qui les rend. Un classement de cadre (03, 04) n'en dit aucune.
fn categorie_du_classement(s: crate::fiche::StatutConventionnel) -> Option<CategorieConventionnelle> {
    use crate::fiche::StatutConventionnel as S;
    match s {
        S::AgentDeMaitrise => Some(CategorieConventionnelle::AgentDeMaitrise),
        S::Employe06 | S::Employe07 => Some(CategorieConventionnelle::Employe),
        S::Cadre03 | S::Cadre04 => None,
    }
}

/// Ce qui fonde la loi seule, quand la convention n'est pas relevee : ses clauses ne s'appliquent que plus favorables, et la
/// personne les verifie.
fn par_la_loi() -> R<Selon> {
    Ok((&crate::avis::textes()?.clauses_de_la_convention).into())
}

// --------------------------------------------------------------- le preavis
/// La durée d'un préavis, dans l'unité de son texte : des mois de salaire, ou des jours, payés pour ce que le salarié y
/// aurait gagné.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempsDePreavis {
    Mois(NombreDeMois),
    Jours(Duree<EnJours>),
}

impl TempsDePreavis {
    /// Il n'y en a pas : le motif de la rupture n'en ouvre pas (`AUCUN`), ou l'anciennete n'en donne aucun jour.
    pub fn est_nul(self) -> bool {
        match self {
            TempsDePreavis::Mois(m) => m.est_nul(),
            TempsDePreavis::Jours(j) => j == Duree::NULLE,
        }
    }

    /// Celui d'une rupture dont le motif n'en ouvre pas.
    pub const AUCUN: TempsDePreavis = TempsDePreavis::Mois(NombreDeMois::ZERO);
}

impl std::fmt::Display for TempsDePreavis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TempsDePreavis::Mois(m) => write!(f, "{} mois", socle::texte::virgule(*m)),
            TempsDePreavis::Jours(j) => write!(f, "{}", j),
        }
    }
}

/// Préavis que la convention dit pour un salarié : sa durée et le texte qui la dit, ou pourquoi elle n'en
/// donne pas ; ce que la convention en écrit, `SectionDuPreavis`, ce que la loi en dit, `droit::permanents::ReglesDuPreavis`.
#[derive(Debug, Clone, PartialEq)]
pub struct PreavisDit {
    /// Faux : la convention n'est pas relevee, ou laisse le preavis a la loi.
    pub releve: bool,
    /// `None` : la convention ne dit rien (pas relevee, pas de categorie), et `pourquoi` le dit ; 0 : le motif n'ouvre pas de
    /// preavis.
    pub duree: Option<TempsDePreavis>,
    pub pourquoi: Option<Detail>,
    pub selon: Selon,
}

/// `contrat` : du premier au dernier jour, d'ou se comptent son anciennete et ses semaines entieres. Le motif est un code de la
/// norme (S21.G00.62.002) : les listes d'une convention suivent son texte, plus large que les
/// motifs qu'une nature permet (089).
pub fn preavis(idcc: Option<&Idcc>, categorie: Option<&CategorieConventionnelle>, contrat: &Periode, motif: Option<MotifDeRupture>, age: Option<Anciennete>) -> R<PreavisDit> {
    let anciennete = contrat.anciennete();
    let rien = |pourquoi: Detail, selon: Selon| PreavisDit { releve: true, duree: None, pourquoi: Some(pourquoi), selon };
    let par_la_loi_seule = |pourquoi: Detail, selon: Selon| PreavisDit { releve: false, ..rien(pourquoi, selon) };
    let t = table()?;
    let Some(conv) = t.convention(idcc) else {
        return Ok(par_la_loi_seule(non_relevees(idcc), par_la_loi()?));
    };
    if let Some(loi) = conv.loi_seule(Section::Preavis) {
        return Ok(par_la_loi_seule(detail!("{}", loi.dit()), loi.into()));
    }
    let Some(sec) = &conv.preavis else {
        return Ok(par_la_loi_seule(non_relevees(idcc), par_la_loi()?));
    };
    let hors = match motif.and_then(|m| sec.motifs_hors_preavis.as_ref().and_then(|l| l.get(&m))) {
        Some(raison) => Some(raison.clone()),
        None => crate::permanents::raison_sans_preavis(motif, false)?,
    };
    if let Some(raison) = hors {
        return Ok(PreavisDit { releve: true, duree: Some(TempsDePreavis::AUCUN), pourquoi: Some(detail!("{}", raison.dit())), selon: (&raison).into() });
    }
    // La clause de la retraite, quand elle dit son preavis.
    let retraite = match motif {
        Some(MotifDeRupture::MiseALaRetraite) => conv.mise_a_la_retraite.as_ref(),
        Some(MotifDeRupture::DepartALaRetraite) => conv.depart_a_la_retraite.as_ref(),
        _ => None,
    };
    if let Some(p) = retraite.and_then(|c| c.preavis.as_ref()) {
        return Ok(PreavisDit { releve: true, duree: Some(TempsDePreavis::Mois(p.duree.en_nombre())), pourquoi: None, selon: (&p.source).into() });
    }
    let clause = match (&sec.toutes_categories, categorie) {
        (Some(c), _) => Some(c),
        (None, Some(c)) => sec.par_categorie.as_ref().and_then(|m| m.get(c)),
        (None, None) => return Ok(rien(detail!("la catégorie du salarié dans la convention n'est pas connue"), par_la_loi()?)),
    };
    let demission = motif == Some(MotifDeRupture::Demission);
    let pas_fixe = |precision: &str| {
        let de_la_categorie = categorie.map(|c| format!(" pour la catégorie {}", categorie_en_mots(c))).into_iter().collect::<String>();
        detail!("{} ne fixe pas de préavis{}{}", nom(idcc), de_la_categorie, precision)
    };
    let Some(clause) = clause else {
        return Ok(rien(pas_fixe(""), par_la_loi()?));
    };
    if let Some(p) = clause.par_semaine.as_ref().filter(|p| p.anciennete.comprennent(anciennete)) {
        let jours = p.par_semaine.fois(contrat.duree().en_semaines()).min(p.plafond);
        return Ok(PreavisDit { releve: true, duree: Some(TempsDePreavis::Jours(jours)), pourquoi: None, selon: (&p.source).into() });
    }
    let tranches = match &clause.demission {
        Some(d) if demission => d,
        _ => &clause.licenciement,
    };
    let Some(premiere) = tranches.first() else {
        return Ok(rien(pas_fixe(""), par_la_loi()?));
    };
    let Some(tranche) = crate::permanents::preavis_atteint(tranches, anciennete) else {
        return Ok(rien(pas_fixe(&format!(" à {} mois d'ancienneté", anciennete.mois_dits_au_dixieme())), (&premiere.source).into()));
    };
    let selon = Selon::from(&tranche.source);
    let supplements = sec.supplements_d_age.as_ref().filter(|_| !demission);
    let Some(age) = age else {
        let selon_l_age = clause.par_age.iter().map(|l| &l.premier().source).chain(supplements.map(|l| &l.premier().source)).fold(selon.clone(), |s, x| s.avec(x));
        return Ok(match clause.par_age.is_some() || supplements.is_some() {
            true => rien(detail!("le préavis de {} dépend de l'âge du salarié, et sa date de naissance manque", nom(idcc)), selon_l_age),
            false => PreavisDit { releve: true, duree: Some(TempsDePreavis::Mois(tranche.duree.en_nombre())), pourquoi: None, selon },
        });
    };
    if let Some(p) = clause.par_age.iter().flat_map(|l| l.iter()).filter(|p| p.ages.comprennent(age) && p.anciennete.is_none_or(|a| a.atteintes(anciennete))).last() {
        return Ok(PreavisDit { releve: true, duree: Some(TempsDePreavis::Mois(p.duree.en_nombre())), pourquoi: None, selon: (&p.source).into() });
    }
    Ok(match supplements.and_then(|l| l.iter().filter(|s| s.ages.comprennent(age)).last()) {
        Some(s) => PreavisDit { releve: true, duree: Some(TempsDePreavis::Mois(tranche.duree.en_nombre() + s.duree.en_nombre())), pourquoi: None, selon: selon.avec(&s.source) },
        None => PreavisDit { releve: true, duree: Some(TempsDePreavis::Mois(tranche.duree.en_nombre())), pourquoi: None, selon },
    })
}

// ----------------------------------------------- l'indemnite de licenciement
/// La clause d'annexe qui s'applique a ce salarie, ou `None`. Le personnel technique de l'annexe I se lit sur la
/// GRILLE du metier.
fn clause_d_annexe<'l>(sec: &'l Licenciement, annexe: Option<AnnexeConvention>, prof: &Profil, economique: bool) -> Option<&'l ClauseDAnnexe> {
    let par = sec.par_annexe.as_ref().zip(annexe).and_then(|(m, a)| m.get(&a))?;
    let cat = prof.categorie.as_ref();
    let choix = match (&par.cadre_de_direction, &par.technicien, &par.artiste) {
        (Some(c), _, _) if cat == Some(&CategorieConventionnelle::CadreDeDirection) => Some(c),
        (_, Some(c), _) if prof.grille.as_ref() == Some(&crate::minima::TECHNIQUE) && cat != Some(&CategorieConventionnelle::Artiste) && cat != Some(&CategorieConventionnelle::CadreDeDirection) => Some(c),
        (_, _, Some(c)) if cat == Some(&CategorieConventionnelle::Artiste) => Some(c),
        _ => None,
    };
    choix.filter(|c| !(economique && c.economique_a_la_loi.is_some()))
}

/// L'indemnite CONVENTIONNELLE de licenciement. `bas` et `haut` sont egaux quand le texte n'a qu'une lecture ; quand
/// ils different, le montant n'est pas tranche et l'appelant demande. `releve` faux : la convention n'est pas relevee
/// (ou laisse l'indemnite a la loi), et `pourquoi` le dit.
#[derive(Debug, Clone, PartialEq)]
pub struct Indemnite {
    pub releve: bool,
    pub du: bool,
    pub bas: Option<Montant>,
    pub haut: Option<Montant>,
    /// Chaque lecture du texte et son montant.
    pub lectures: Vec<(Lecture, Montant)>,
    pub hors_primes: bool,
    pub pourquoi: Option<Detail>,
    /// Le texte qui la dit : la clause commune, ou celle de l'annexe qui la remplace.
    pub selon: Selon,
}

impl Indemnite {
    fn aucune(releve: bool, pourquoi: Detail, selon: Selon) -> Indemnite {
        Indemnite { releve, du: false, bas: None, haut: None, lectures: Vec::new(), hors_primes: false, pourquoi: Some(pourquoi), selon }
    }

    /// Une indemnite qu'on ne sait pas compter, son salaire manquant : seule la loi l'est, et `pourquoi` le dit.
    pub fn pas_comptee(pourquoi: Detail) -> R<Indemnite> {
        Ok(Indemnite::aucune(false, pourquoi, par_la_loi()?))
    }
}

/// Des mois de salaire comptes d'un texte : une lecture, ou plusieurs quand il n'en impose pas une.
struct MoisLus {
    lectures: Vec<(Lecture, MoisDeSalaire)>,
    /// Ce qui manque pour n'en garder qu'une.
    pourquoi: Option<Detail>,
    selon: Selon,
}

impl MoisLus {
    /// Une seule lecture : celle de la convention.
    fn seule(mois: MoisDeSalaire, selon: Selon) -> MoisLus {
        MoisLus { lectures: vec![(Lecture::Convention, mois)], pourquoi: None, selon }
    }

    /// Chacune en euros. Sans aucun mois, rien n'est du et la reference (R1234-4) ne se lit pas : sans paies precedentes elle
    /// refuserait.
    fn en_montants(&self, reference: &mut dyn FnMut() -> R<Montant>) -> R<Vec<(Lecture, Montant)>> {
        self.lectures.iter().map(|(l, mois)| Ok((*l, if *mois > MoisDeSalaire::ZERO { (reference()? * *mois)? } else { Montant::ZERO }))).collect()
    }
}

/// Le plus petit et le plus grand de ces montants.
fn bornes(lectures: &[(Lecture, Montant)]) -> (Option<Montant>, Option<Montant>) {
    (lectures.iter().map(|x| x.1).min(), lectures.iter().map(|x| x.1).max())
}

/// Les `mois` sous leur plafond, s'il y en a un.
fn sous(plafond: &Option<PlafondEnMois>, mois: MoisDeSalaire) -> MoisDeSalaire {
    match plafond {
        Some(p) => mois.min(p.mois_de_salaire),
        None => mois,
    }
}

impl MajorationDAge {
    /// `mois`, une fois majores : exacts, un seul arrondi au montant.
    fn majores(&self, mois: MoisDeSalaire) -> MoisDeSalaire {
        let majores = match self.pourcentage {
            Some(p) => mois * (Coefficient::UN + p.en_coefficient()),
            None => mois,
        };
        match self.au_moins {
            Some(plancher) => majores.max(plancher),
            None => majores,
        }
    }
}

impl Licenciement {
    /// LES MOIS DE SALAIRE DE LA CLAUSE COMMUNE ; `None` sous l'anciennete qu'elle demande. Sans l'`age`, deux lectures : sans
    /// majoration, et avec celle que l'anciennete ouvre au plus.
    fn mois(&self, anciennete: Anciennete, economique: bool, age: Option<Anciennete>) -> Option<MoisLus> {
        if !self.anciennete.anciennete.atteintes(anciennete) {
            return None;
        }
        let mut selon = Selon::from(&self.anciennete.source);
        let mois = match self.avant.as_ref().filter(|a| a.annees.is_some_and(|x| x.comprennent(anciennete))) {
            Some(avant) => {
                selon = selon.avec(&avant.source);
                crate::mois_de_salaire::par_tranches([avant], anciennete)
            }
            None => {
                let bareme = match self.economique.as_ref().filter(|_| economique) {
                    Some(e) => e,
                    None => &self.bareme,
                };
                selon = selon.avec(bareme.selon());
                bareme.mois(anciennete)
            }
        };
        if let Some(p) = &self.plafond {
            selon = selon.avec(&p.source);
        }
        let ouvertes = self.majorations_d_age.iter().flat_map(|l| l.iter()).filter(|m| m.anciennete.atteintes(anciennete));
        let majoration = match age {
            Some(age) => ouvertes.filter(|m| m.ages.comprennent(age)).last(),
            None => ouvertes.last(),
        };
        let Some(m) = majoration else {
            return Some(MoisLus::seule(sous(&self.plafond, mois), selon));
        };
        let mut lus = MoisLus::seule(sous(&self.plafond, m.majores(mois)), selon.avec(&m.source));
        if age.is_none() {
            lus.lectures.insert(0, (Lecture::SansMajorationDAge, sous(&self.plafond, mois)));
            lus.pourquoi = Some(detail!("l'indemnité dépend de l'âge du salarié, et sa date de naissance manque"));
        }
        Some(lus)
    }
}

impl ClauseDAnnexe {
    /// Les mois de salaire de chaque lecture de la clause.
    fn mois(&self, anciennete: Anciennete) -> MoisLus {
        let textes = [self.anciennete.as_ref().map(|a| &a.source), self.plafond.as_ref().map(|p| &p.source), self.hors_primes.as_ref().map(|f| &f.source)];
        let selon = self.lectures.values().fold(Selon::from(&self.principe.source), |s, b| s.avec(b.selon()));
        MoisLus {
            lectures: self.lectures.iter().map(|(l, b)| (*l, sous(&self.plafond, b.mois(anciennete)))).collect(),
            pourquoi: None,
            selon: textes.into_iter().flatten().fold(selon, |s, t| s.avec(t)),
        }
    }
}

pub fn indemnite_licenciement(
    idcc: Option<&Idcc>,
    annexe: Option<AnnexeConvention>,
    prof: &Profil,
    anciennete: Anciennete,
    reference: &mut dyn FnMut() -> R<Montant>,
    motif: Option<MotifDeRupture>,
    age: Option<Anciennete>,
) -> R<Indemnite> {
    let t = table()?;
    let Some(conv) = t.convention(idcc) else {
        return Ok(Indemnite::aucune(false, non_relevees(idcc), par_la_loi()?));
    };
    if let Some(loi) = conv.loi_seule(Section::IndemniteLicenciement) {
        return Ok(Indemnite::aucune(false, detail!("{}", loi.dit()), loi.into()));
    }
    let Some(sec) = &conv.indemnite_licenciement else {
        return Ok(Indemnite::aucune(false, non_relevees(idcc), par_la_loi()?));
    };
    let sans = match motif.and_then(|m| sec.motifs_sans_indemnite.as_ref().and_then(|l| l.get(&m))) {
        Some(raison) => Some(raison.clone()),
        None => crate::permanents::raison_sans_indemnite(motif)?,
    };
    if let Some(raison) = sans {
        return Ok(Indemnite::aucune(true, detail!("{}", raison.dit()), (&raison).into()));
    }
    let economique = motif.is_some_and(|m| t.motifs_economiques.motifs.contains(&m));
    // La clause de l'annexe REMPLACE la clause commune pour qui elle vise, et la loi reste le plancher (l'appelant).
    let annexe = clause_d_annexe(sec, annexe, prof, economique);
    let demandee = match annexe {
        Some(c) => c.anciennete.as_ref(),
        None => Some(&sec.anciennete),
    };
    let lus = match annexe {
        Some(c) if c.anciennete.as_ref().is_none_or(|a| a.anciennete.atteintes(anciennete)) => Some(c.mois(anciennete)),
        Some(_) => None,
        None => sec.mois(anciennete, economique, age),
    };
    let Some(lus) = lus else {
        let (dite, selon) = match demandee {
            Some(a) => (a.anciennete.debut(), Selon::from(&a.source)),
            None => (Anciennete::ZERO, par_la_loi()?),
        };
        let pourquoi = detail!("{} mois d'ancienneté, et {} en demande {}", anciennete.mois_complets().mois_dits(), nom(idcc), dite.mois_dits());
        return Ok(Indemnite::aucune(true, pourquoi, selon));
    };
    let lectures = lus.en_montants(reference)?;
    let (bas, haut) = bornes(&lectures);
    Ok(Indemnite { releve: true, du: true, bas, haut, lectures, hors_primes: annexe.is_some_and(|c| c.hors_primes.is_some()), pourquoi: lus.pourquoi, selon: lus.selon })
}

// ------------------------------------------------------------ la retraite
/// Une indemnite conventionnelle de retraite. `releve` faux : la convention n'est pas relevee ; sans montant : elle laisse
/// l'indemnite a la loi, et `pourquoi` le dit. `bas` et `haut` different quand son texte a deux lectures.
#[derive(Debug, Clone, PartialEq)]
pub struct Retraite {
    pub releve: bool,
    pub bas: Option<Montant>,
    pub haut: Option<Montant>,
    /// Le delai d'information que la clause demande.
    pub prevenance: Option<Duree<EnMois>>,
    /// L'anciennete que demande la clause du cadre de direction (mise a la retraite).
    pub cadre_de_direction: Option<Anciennetes>,
    pub pourquoi: Option<Detail>,
    /// Les textes qui la disent.
    pub selon: Selon,
}

impl Retraite {
    fn sans_montant(releve: bool, pourquoi: Detail, selon: Selon) -> Retraite {
        Retraite { releve, bas: None, haut: None, prevenance: None, cadre_de_direction: None, pourquoi: Some(pourquoi), selon }
    }
}

/// L'INDEMNITE CONVENTIONNELLE D'UNE RETRAITE, de sa mise (`Section::MiseALaRetraite`) ou de son depart
/// (`Section::DepartALaRetraite`).
pub fn indemnite_de_retraite(idcc: Option<&Idcc>, section: Section, anciennete: Anciennete, age: Option<Anciennete>, reference: &mut dyn FnMut() -> R<Montant>) -> R<Retraite> {
    let t = table()?;
    let Some(conv) = t.convention(idcc) else {
        return Ok(Retraite::sans_montant(false, non_relevees(idcc), par_la_loi()?));
    };
    if let Some(loi) = conv.loi_seule(section) {
        return Ok(Retraite::sans_montant(true, detail!("{}", loi.dit()), loi.into()));
    }
    let clause = if section == Section::MiseALaRetraite { &conv.mise_a_la_retraite } else { &conv.depart_a_la_retraite };
    let Some(clause) = clause else {
        return Ok(Retraite::sans_montant(false, non_relevees(idcc), par_la_loi()?));
    };
    let lus = conv.mois_de_retraite(&clause.indemnite, anciennete, age)?;
    let textes = [clause.prevenance.as_ref().map(|p| &p.source), clause.cadre_de_direction.as_ref().map(|c| &c.source)];
    let lectures = lus.en_montants(reference)?;
    let (bas, haut) = bornes(&lectures);
    Ok(Retraite {
        releve: true,
        bas,
        haut,
        prevenance: clause.prevenance.as_ref().map(|p| p.delai),
        cadre_de_direction: clause.cadre_de_direction.as_ref().map(|c| c.anciennete),
        pourquoi: lus.pourquoi,
        selon: textes.into_iter().flatten().fold(lus.selon, |s, t| s.avec(t)),
    })
}

impl Convention {
    /// Les mois de salaire d'une retraite, dans le bareme que sa clause dit ou auquel elle renvoie.
    fn mois_de_retraite(&self, indemnite: &IndemniteDeRetraite, anciennete: Anciennete, age: Option<Anciennete>) -> R<MoisLus> {
        let comme_le_licenciement = |renvoi: &Fondee, economique: bool| -> R<MoisLus> {
            let sec = self.indemnite_licenciement.as_ref().ok_or_else(|| manque("indemnite_licenciement"))?;
            let selon = Selon::from(&renvoi.source);
            Ok(match sec.mois(anciennete, economique, age) {
                Some(lus) => MoisLus { selon: selon.avec(&lus.selon), ..lus },
                None => MoisLus::seule(MoisDeSalaire::ZERO, selon.avec(&sec.anciennete.source)),
            })
        };
        match indemnite {
            IndemniteDeRetraite::Bareme(b) => Ok(MoisLus::seule(b.mois(anciennete), b.selon())),
            IndemniteDeRetraite::CommeLeLicenciement(renvoi) => comme_le_licenciement(renvoi, false),
            IndemniteDeRetraite::CommeLeLicenciementEconomique(renvoi) => comme_le_licenciement(renvoi, true),
            IndemniteDeRetraite::CommeLeDepart(renvoi) => {
                let depart = self.depart_a_la_retraite.as_ref().ok_or_else(|| manque("depart_a_la_retraite"))?;
                match &depart.indemnite {
                    IndemniteDeRetraite::Bareme(b) => Ok(MoisLus::seule(b.mois(anciennete), Selon::from(&renvoi.source).avec(b.selon()))),
                    _ => Err(manque("depart_a_la_retraite.indemnite.bareme")),
                }
            }
        }
    }
}

// ------------------------------------------------- la prime d'anciennete
/// La prime d'anciennete d'un technicien pour le mois qui finit un jour : `base` vaut `None` et `pourquoi` dit ce qui
/// manque (la jauge de la salle, une grille non relevee pour cette date, le niveau du metier).
#[derive(Debug, Clone, PartialEq)]
pub struct Prime {
    /// Le pourcentage du salaire conventionnel qu'elle paie.
    pub pourcentage: Taux,
    /// Le salaire conventionnel mensuel de la grille, a la duree legale (151,67 h).
    pub base: Option<Montant>,
    pub pourquoi: Option<Detail>,
    pub selon: Selon,
    /// Les ans de presence, revolus.
    pub annees: Anciennete,
}

/// La rubrique de la prime d'anciennete (`rubriques-base.json`) : la ligne que le calcul compose (`engagement::conges`
/// pour un contrat paye au mois, `engagement::presence` pour un contrat d'usage), et que la carte ne propose qu'a ceux que la prime peut viser (`prime_anciennete_possible`).
pub const RUBRIQUE_PRIME_ANCIENNETE: crate::catalogue::RegleDeRubrique = crate::catalogue::RegleDeRubrique::du_moteur("prime_anciennete");

/// L'IDCC DE LA CCNEAC (convention collective des entreprises artistiques et culturelles, KALITEXT000005662413 :
/// `atelier/reference/sources/kali-1285-x3-remuneration-artistes-20260929.md`, « IDCC : 1285 (CCNEAC) »). Ses regles
/// propres (le mois incomplet d'un artiste, art. X.3 ; le plancher horaire d'un technicien, titre VI et les accords de
/// salaires) ne se lisent que sous lui : la seule ecriture de ce code dans le calcul.
pub const IDCC_CCNEAC: Idcc = Idcc::du_moteur("1285");

/// La prime d'anciennete de la convention `idcc`, si elle en porte une pour l'annexe `annexe`.
fn prime_de_l_annexe<'t>(t: &'t Table, idcc: Option<&Idcc>, annexe: Option<AnnexeConvention>) -> Option<&'t PrimeAnciennete> {
    t.convention(idcc).and_then(|c| c.prime_anciennete.as_ref()).filter(|sec| annexe == Some(sec.annexe))
}

/// LE METIER EST-IL DU PERSONNEL QUE LA PRIME VISE ? Le titre III de l'annexe I vaut pour le « personnel technique (y
/// compris régisseurs, habilleuses et couturières) » (art. 3.1,
/// `atelier/reference/sources/legifrance-3090-annexe-I/legifrance-3090-annexe-I-20261110.txt`) : ni les administratifs,
/// ni les artistes, ni les emplois qu'un texte range hors du personnel technique (`Metier::du_personnel_technique`). Un
/// metier qu'aucune grille ne classe n'est pas ecarte : son niveau se dit sur la carte de l'engagement, et la prime le
/// demande quand il manque (`prime_anciennete`).
fn vise_par_la_prime(m: &emplois::Metier) -> bool {
    m.du_personnel_technique()
}

/// Le texte de la prime d'anciennete des techniciens de l'annexe I de la 3090, la seule convention qui en porte une ici.
pub fn texte_de_la_prime() -> R<Selon> {
    let t = table()?;
    let sec = t.convention(Some(&crate::fiche::IDCC_3090)).and_then(|c| c.prime_anciennete.as_ref());
    Ok(Selon::from(&sec.ok_or_else(|| manque("prime_anciennete"))?.source))
}

/// La prime d'anciennete peut-elle viser un engagement de la compagnie (convention `idcc`, annexe `annexe`) dont la carte
/// dit ce `metier` (le metier de la paie, `emplois::metier_paye`) et ce `statut` : les conditions de `prime_anciennete`,
/// quelle que soit la nature du contrat (l'art. 3.1 de l'annexe I nomme le CDI et le CDD du personnel technique, l'art.
/// 3.11 « chaque technicien »). Ce que la carte ne dit pas encore (son metier, son statut) ne l'ecarte pas.
pub fn prime_anciennete_possible(idcc: Option<&Idcc>, annexe: Option<AnnexeConvention>, metier: Option<&emplois::Metier>, statut: Option<Statut>) -> R<bool> {
    let t = table()?;
    if prime_de_l_annexe(&t, idcc, annexe).is_none() || statut == Some(Statut::Artiste) {
        return Ok(false);
    }
    Ok(metier.is_none_or(vise_par_la_prime))
}

/// La prime d'anciennete d'un technicien de l'annexe de la convention qui en porte une, pour le mois qui finit `jour`,
/// ou `None` si elle ne le concerne pas. La jauge de la salle est une case du metier (`fiche::Piece::Metier`) : `jauge`
/// ne la lit qu'avec la cle de la grille de l'annexe, qu'un technicien de l'annexe seul donne. `grille` : celle des minima
/// qui lie la compagnie au mois de la paie, lue seulement quand la prime est due.
pub fn prime_anciennete<'g>(
    idcc: Option<&Idcc>,
    annexe: Option<AnnexeConvention>,
    fiche: &ChampsSalarie,
    e: &DitParLEngagement,
    jour: &Jour,
    jauge: impl FnOnce(&crate::minima::ParLaGrille) -> Option<JaugeAnnexe1>,
    grille: impl FnOnce() -> R<Option<&'g crate::minima::Convention>>,
) -> R<Option<Prime>> {
    let t = table()?;
    let Some(sec) = prime_de_l_annexe(&t, idcc, annexe) else { return Ok(None) };
    let m = e.metier_lu(fiche)?;
    let Some(m) = m.as_ref() else { return Ok(None) };
    let code = &m.code;
    if !vise_par_la_prime(m) {
        return Ok(None);
    }
    // Artiste : l'engagement le dit, sinon la fiche, sinon son metier, qui est ici d'une grille technique (`m.statut()`).
    // Le metier n'est pas une valeur par defaut : c'est ce que l'engagement dit de plus precis quand ni lui ni la fiche
    // ne nomment le statut.
    let statut = match e.statut.or_else(|| fiche.statut.dite().copied()) {
        Some(s) => s,
        None => m.statut(),
    };
    if statut == Statut::Artiste {
        return Ok(None);
    }
    let famille = m.famille();
    // Les « ans de presence » (art. 3.11) partent de la date d'anciennete de la fiche, que le calcul a posee a l'embauche
    // quand ce contrat l'est (`engagement::calcul::DebutDeLAnciennete`), ou du temps des contrats d'usage ajoutes
    // (`engagement::presence`) ; sans elle, la prime ne se calcule pas.
    let debut = *fiche.date_anciennete.dite().ok_or_else(|| {
        socle::echec::cle(
            concat!("La prime d'ancienneté compte les années de présence : la fiche du salarié (", crate::page!(Salaries), ") ne dit pas depuis quand il est dans la compagnie (« Dans la compagnie depuis »)."),
            "date_anciennete",
        )
    })?;
    let annees = Anciennete::revolue(&debut, jour).ans_revolus();
    // « Après 3 ans de présence [...] 4e année : 1 % ; 5e année : 2 % » : un pourcentage de plus par annee, des la premiere
    // qui suit.
    let presence_comptee = annees.au_dela_de(Anciennete::from(sec.apres.nombre()).au_dela_de(Duree::UNE_ANNEE.into())).en_annees_revolues()?;
    let pourcentage = sec.plafond.min(sec.par_annee.par(NombreDeMois::d_une_annee()) * presence_comptee.en_nombre());
    if pourcentage <= Taux::ZERO {
        return Ok(None);
    }
    let selon = Selon::from(&sec.source);
    let prime = |base: Option<Montant>, pourquoi: Option<Detail>| Prime { pourcentage, base, pourquoi, selon: selon.clone(), annees };
    let grille = grille()?.ok_or_else(|| manque("prime_anciennete.niveaux"))?;
    let relevee = grille.fixee_par.en_vigueur;
    if relevee > *jour {
        return Ok(Some(prime(None, Some(detail!(
            "les grilles de salaire conventionnel de l'annexe I ne sont relevées qu'à partir du {}",
            relevee.iso()
        )))));
    }
    // Le salaire conventionnel est celui du niveau du metier, que le catalogue sait ou que la carte dit
    // (`Metier::niveau_paye`) : sans lui, la prime ne se calcule pas, et demande la case de la carte, qu'elle nomme.
    let case_du_niveau = |phrase: String| socle::echec::refus(phrase).reclasser(socle::echec::Classe::CaseExigee);
    let Some(niveau_du_metier) = m.niveau_paye(e.niveau.as_ref()) else {
        if let Some(dit) = &e.niveau {
            return Err(case_du_niveau(format!(
                "La prime d'ancienneté se calcule sur le salaire conventionnel du niveau du métier, et le niveau {} que la carte dit n'est pas un des niveaux de {} ({}) : en choisir un sur la carte de l'engagement (« Niveau dans la grille »).",
                dit,
                m.libelle(),
                code
            )));
        }
        return Err(case_du_niveau(format!(
            "La prime d'ancienneté se calcule sur le salaire conventionnel du niveau du métier, et le catalogue ne sait pas celui de {} ({}) dans la grille de fonctions de la convention : le dire sur la carte de l'engagement (« Niveau dans la grille »).",
            m.libelle(),
            code
        )));
    };
    let Some(niveau) = sec.niveaux.get(niveau_du_metier) else {
        if m.niveau_a_dire() {
            return Err(case_du_niveau(format!(
                "La prime d'ancienneté ne connaît pas le niveau {} que la carte dit pour {} ({}) : en choisir un de la grille sur la carte de l'engagement (« Niveau dans la grille »).",
                niveau_du_metier,
                m.libelle(),
                code
            )));
        }
        return Ok(Some(prime(None, Some(detail!("le niveau 3090 du métier {} n'est pas connu", code)))));
    };
    let ligne = if famille.is_some_and(|famille| sec.familles_costume.contains(&famille)) {
        sec.costume.get(niveau).ok_or_else(|| manque(&format!("prime_anciennete.costume.{}", niveau)))?
    } else {
        let jauge = jauge(&crate::minima::ParLaGrille::de_l_annexe());
        let Some(salaires) = jauge.and_then(|j| sec.technique.get(&j)) else {
            let cles: Vec<String> = sec.technique.keys().map(|k| format!("\"{}\"", k)).collect();
            return Ok(Some(prime(None, Some(detail!(
                "le salaire conventionnel d'un technicien de l'annexe I dépend de la jauge de la \
                 salle : dites-la dans la fiche Employeur ({})",
                cles.join(", ")
            )))));
        };
        salaires.get(niveau).ok_or_else(|| manque(&format!("prime_anciennete.technique.{}", niveau)))?
    };
    let salaire = grille.montant_de_la_partie(&crate::minima::PartieDeLaConvention::de_l_annexe(sec.annexe), ligne)?;
    let base = salaire.montant.ok_or_else(|| manque(&format!("prime_anciennete.niveaux : {}", ligne)))?.sans_en_tete::<NombreDeMois>() * NombreDeMois::UN;
    Ok(Some(prime(Some(base), None)))
}
