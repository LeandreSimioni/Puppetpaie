//! Les clauses d'une convention collective qui changent la fin d'un contrat ou un arret : preavis, indemnites de
//! licenciement et de retraite, maintien de salaire, prime d'anciennete, heures en plus, remise du contrat.
//!
//! Le catalogue est `clauses-conventionnelles-base.json`, lu par sa forme (`Table`) une fois tant que le fichier ne
//! change pas ; chaque clause y porte le texte qui la fonde (`source`, verifie par `moteur/tests/fichiers/sources.rs`).
//! Le module rend ce que dit la convention, ou ce qui manque pour le dire ; il ne choisit pas entre la convention et la
//! loi (l'appelant : `engagement::solde`).

use crate::emplois;
use crate::fiche::{AnnexeConvention, CategorieConventionnelle, ChampsSalarie, CodeEmploiFt, Idcc, JaugeAnnexe1, Lue, Statut, StatutCategorielRc};
use crate::minima::CleDeGrille;
use crate::natures::MotifDeRupture;
use crate::permanents::PartDuContrat;
use crate::source::forme_notee as forme;
use serde::Deserialize;
use socle::date::{Anciennete, Duree, EnJours, EnMois, Jour};
use socle::forme::en_ordre;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Jours, JoursParSemaine, MoisDeSalaire, Montant, Taux};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// La table livree des clauses conventionnelles, sous `donnees/`.
pub const FICHIER: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("clauses-conventionnelles-base.json");

// ------------------------------------------------------------ le catalogue
forme! {
    /// `clauses-conventionnelles-base.json`, entier : les clauses de chaque convention relevee, sous son IDCC. Une
    /// convention absente n'a pas ses clauses relevees : le moteur calcule la loi seule et le dit.
    pub struct Table {
        pub conventions: BTreeMap<Idcc, Convention>,
    }
}

/// Une clause de rupture que la convention laisse a la loi (`Convention::loi_seule`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Preavis,
    IndemniteLicenciement,
    MiseALaRetraite,
    DepartALaRetraite,
}

forme! {
    /// Les clauses relevees d'une convention. Une section absente n'est pas relevee ; une section que la convention
    /// laisse a la loi se dit dans `loi_seule`, avec la phrase qui le dit.
    pub struct Convention {
        /// Le titre de la convention dans KALI : `idcc_nomme` y cherche le nom qu'un bulletin imprime.
        pub libelle: String,
        pub loi_seule: Option<BTreeMap<Section, String>>,
        pub categories: Option<Categories>,
        pub preavis: Option<SectionDuPreavis>,
        pub indemnite_licenciement: Option<Licenciement>,
        pub rupture_conventionnelle: Option<RuptureConventionnelle>,
        pub mise_a_la_retraite: Option<MiseALaRetraite>,
        pub depart_a_la_retraite: Option<DepartALaRetraite>,
        pub maintien_de_salaire: Option<MaintienDeSalaire>,
        pub prime_anciennete: Option<PrimeAnciennete>,
        pub heures_supplementaires: Option<HeuresSupplementaires>,
        pub heures_complementaires: Option<HeuresComplementaires>,
        pub remise_du_contrat: Option<RemiseDuContrat>,
        pub avenant_ecrit: Option<AvenantEcrit>,
        pub plafond_conges_spectacles: Option<PlafondCongesSpectacles>,
        pub amplitude_journaliere: Option<Vec<AmplitudeJournaliere>>,
        pub heures_supplementaires_de_la_semaine: Option<Vec<HeuresSupplementairesDeLaSemaine>>,
    }
}

forme! {
    /// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE qu'une annexe fixe a ses techniciens, quelle que soit la nature de leur
    /// contrat, une par annexe avec son texte (`source`) : celles de la semaine civile au-dela de la duree legale, aux
    /// taux de la loi (3090, annexe IV, art. 3.2.9 : « Les heures supplémentaires sont payées au taux majoré de 25 % de
    /// la 36e à la 43e heure et au taux de 50 % à compter de la 44e heure » ; annexe II, III.3, art. 3 : les memes que
    /// L3121-27 et L3121-36, `permanents::HeuresSupplementaires`, que la donnee ne recopie pas). Ce que l'annexe y
    /// ajoute : `amplitude_deduite`, la majoration des journees de grande amplitude de la semaine
    /// (`AmplitudeJournaliere`) se deduit de la leur (annexe IV, art. 3.3.1 ; note [1] de l'avenant de salaires du
    /// 21/07/2025). Elle vaut pour qui la majoration d'amplitude de la meme annexe vaut
    /// (`heures_supplementaires_de_la_semaine`).
    pub struct HeuresSupplementairesDeLaSemaine {
        pub article: String,
        pub annexe: AnnexeConvention,
        pub amplitude_deduite: bool,
    }
}

/// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE (`HeuresSupplementairesDeLaSemaine`) qui visent un engagement de la compagnie
/// (convention `idcc`, annexe `annexe` de sa fiche Employeur) dont la carte dit ce `statut` : celles que la convention
/// fixe a cette annexe, pour un salarie qui n'est pas artiste (les titres III des annexes II et IV visent le personnel
/// technique ; un artiste au cachet est paye au forfait, sans heure). `None` : la convention n'en fixe pas a cette
/// annexe, l'annexe n'est pas dite, le salarie est artiste, ou son statut n'est pas encore dit.
pub fn heures_supplementaires_de_la_semaine(idcc: Option<&Idcc>, annexe: Option<AnnexeConvention>, statut: Option<Statut>) -> R<Option<HeuresSupplementairesDeLaSemaine>> {
    if statut != Some(Statut::Technicien) {
        return Ok(None);
    }
    let Some(annexe) = annexe else { return Ok(None) };
    let t = table()?;
    Ok(t.convention(idcc).and_then(|c| c.heures_supplementaires_de_la_semaine.as_ref()).and_then(|l| l.iter().find(|h| h.annexe == annexe)).cloned())
}

forme! {
    /// LA MAJORATION DES HEURES D'UNE JOURNEE DE GRANDE AMPLITUDE qu'une annexe fixe, une par annexe, chacune avec son
    /// texte (`source`) : un jour dont l'amplitude de travail passe `amplitude` heures, les heures de travail effectif
    /// au-dela de `au_dela` heures effectuees ce jour-la sont majorees de `majoration` (3090 : annexe IV, titre III,
    /// art. 3.3.1, « Pour une amplitude de travail supérieure à 10 heures, les heures effectuées au-delà de 8 heures
    /// seront majorées de 25 % », `atelier/reference/sources/kali-3090-annexe-iv-titre-iii/` ; l'avenant de salaires du
    /// 21/07/2025, note [1] sous les grilles des techniciens de l'annexe 2 et de l'annexe 4). Elle vaut pour tout salarie
    /// qui n'est pas artiste (`amplitude_journaliere`). L'amplitude d'un jour, pauses comprises, ne se deduit pas toujours
    /// de ses heures : elle se dit, jour par jour, sur la ligne d'heures (`engagement::ligne::CaseCochee::Amplitude`) ;
    /// mais un jour dont les heures de travail et la pause qu'elles imposent (`pause`) passent l'amplitude la passe
    /// forcement (`passe_forcement`). `article` : ce que la reference de la case en dit.
    pub struct AmplitudeJournaliere {
        pub article: String,
        pub annexe: AnnexeConvention,
        pub amplitude: Heures,
        pub au_dela: Heures,
        pub majoration: Taux,
        pub pause: PauseDuJour,
    }
}

forme! {
    /// LA PAUSE QU'UNE JOURNEE DE TRAVAIL IMPOSE, celle que l'amplitude du jour compte : au moins `duree` des que le
    /// travail du jour atteint `des` heures (3090, annexe IV, art. 3.2.7 : « Le salarié bénéficie d'un temps de pause
    /// d'une durée minimale de 20 minutes par période de travail de 6 heures » ; C. trav. L. 3121-16 : « Dès que le temps
    /// de travail quotidien atteint six heures, le salarié bénéficie d'un temps de pause d'une durée minimale de vingt
    /// minutes consécutives »).
    pub struct PauseDuJour {
        pub duree: socle::grandeurs::Minutes,
        pub des: Heures,
    }
}

impl AmplitudeJournaliere {
    /// UN JOUR DE `heures` HEURES DE TRAVAIL PASSE-T-IL FORCEMENT L'AMPLITUDE ? Oui quand la pause qu'elles imposent
    /// (`pause`) leur est due et que, ajoutee a elles, elle passe l'amplitude : 9 h 40 de travail et 20 minutes de pause
    /// font 10 h, donc au-dela de 9 h 40 l'amplitude passe 10 h. Le seuil se compte en minutes, exactement.
    pub fn passe_forcement(&self, heures: Heures) -> bool {
        heures >= self.pause.des && heures.en_minutes() + self.pause.duree > self.amplitude.en_minutes()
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
    Ok(t.convention(idcc).and_then(|c| c.amplitude_journaliere.as_ref()).and_then(|l| l.iter().find(|a| a.annexe == annexe)).cloned())
}

forme! {
    /// LE PLAFOND JOURNALIER DE LA BASE CONGES SPECTACLES qu'un accord de la convention fixe (C. trav. D. 7121-37 : « Le
    /// montant de l'indemnité journalière ne peut excéder le chiffre maximum fixé dans les conventions collectives » ;
    /// Audiens : « ce montant s'entend de la base de calcul de la cotisation », par jour). Seuls les montants que l'accord
    /// ecrit pour des emplois qu'il nomme sont releves (`par_emploi`) ; un plafond qui se calcule d'un minimum de la
    /// grille ne l'est pas, le moteur ne sachant pas toujours quel minimum s'applique. L'accord n'etant pas etendu, seule
    /// la compagnie sait s'il la lie : la case `plafond_conges_spectacles` de sa fiche, que seule une convention qui en a
    /// un ouvre (`champs-base.json`, `si`).
    pub struct PlafondCongesSpectacles {
        pub par_emploi: Vec<PlafondDesEmplois>,
    }
}

forme! {
    /// Le plafond journalier que l'accord ecrit pour ces emplois (les codes de la nomenclature des emplois du spectacle).
    pub struct PlafondDesEmplois {
        pub emplois: Vec<CodeEmploiFt>,
        pub par_jour: socle::grandeurs::MontantUnitaire,
    }
}

/// LE PLAFOND JOURNALIER DE LA BASE CONGES SPECTACLES du salarie dont le metier est `code`, quand la compagnie dit que
/// l'accord de sa convention la lie (`applique`, la case de sa fiche) : celui que l'accord ecrit pour cet emploi.
/// `None` : la compagnie ne le dit pas (la base reste le brut : Audiens, « À défaut, il convient d'appliquer la règle
/// générale »), la convention n'a pas de plafond releve, ou l'accord n'ecrit pas de montant pour cet emploi.
pub fn plafond_conges_spectacles(idcc: Option<&Idcc>, applique: Option<bool>, code: Option<&CodeEmploiFt>) -> R<Option<socle::grandeurs::MontantUnitaire>> {
    if applique != Some(true) {
        return Ok(None);
    }
    let (Some(conv), Some(code)) = (releve(idcc)?, code) else { return Ok(None) };
    Ok(conv.plafond_conges_spectacles.and_then(|p| p.par_emploi.into_iter().find(|e| e.emplois.contains(code)).map(|e| e.par_jour)))
}

impl Convention {
    /// La phrase qui dit que la convention laisse cette clause a la loi, si elle la laisse.
    pub fn loi_seule(&self, s: Section) -> Option<&str> {
        self.loi_seule.as_ref().and_then(|l| l.get(&s)).map(String::as_str)
    }
}

forme! {
    /// Les categories de la convention, dans l'ordre du texte, chacune dite en mots (ce que le bulletin imprime : la
    /// premiere phrase).
    pub struct Categories {
        #[serde(deserialize_with = "categories_en_ordre")]
        pub valeurs: Vec<(CategorieConventionnelle, String)>,
        /// Vrai : la convention ne distingue que le cadre et le non-cadre, et la case cadre de la fiche le dit.
        pub cadre_ou_non_cadre: Option<bool>,
        /// La categorie de chaque niveau de la grille 3090 (`emplois-base.json`, `classification_3090.niveau`).
        #[serde(default, deserialize_with = "categories_des_niveaux")]
        pub par_niveau_3090: Option<BTreeMap<CleDeGrille, CategorieConventionnelle>>,
        /// La categorie de chaque classement que le catalogue donne au metier dans cette convention
        /// (`emplois::Metier::cle_par_classement` : le groupe d'un emploi autre qu'artistique de la 1285, XI.3.1).
        #[serde(default, deserialize_with = "categories_des_niveaux")]
        pub par_classement: Option<BTreeMap<CleDeGrille, CategorieConventionnelle>>,
        /// Les fonctions que la convention range parmi ses cadres de direction, dans une de ses annexes.
        pub cadres_de_direction: Option<CadresDeDirection>,
    }
}

forme! {
    /// LES CADRES DE DIRECTION D'UNE ANNEXE DE LA CONVENTION (`CategorieConventionnelle::CadreDeDirection`) : les
    /// fonctions d'une grille a un niveau, que son texte nomme ainsi (3090, annexe I, titre V, art. 5.1 : « les fonctions
    /// administratives classifiées en cadre groupe 1 »). Le metier de l'engagement le dit par son niveau
    /// (`emplois-base.json`, `classification_3090`), dans l'annexe que la fiche de l'employeur dit.
    pub struct CadresDeDirection {
        pub annexe: AnnexeConvention,
        pub grille: CleDeGrille,
        pub niveau: CleDeGrille,
    }
}

/// Une categorie que la convention nomme (`CategorieConventionnelle::de_la_convention`), `non_cadre` compris.
fn de_la_convention<E: serde::de::Error>(texte: &str) -> Result<CategorieConventionnelle, E> {
    CategorieConventionnelle::de_la_convention(texte).map_err(|e| E::custom(e.phrase))
}

/// Les categories d'une convention, dans l'ordre du texte, chacune dite en mots.
fn categories_en_ordre<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<(CategorieConventionnelle, String)>, D::Error> {
    let lues: Vec<(String, String)> = en_ordre(d)?;
    lues.into_iter().map(|(k, v)| Ok((de_la_convention(&k)?, v))).collect()
}

/// La categorie de chaque cle d'une grille (un niveau 3090, un classement), quand la convention la dit.
fn categories_des_niveaux<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<BTreeMap<CleDeGrille, CategorieConventionnelle>>, D::Error> {
    let lues: Option<BTreeMap<CleDeGrille, String>> = Deserialize::deserialize(d)?;
    lues.map(|l| l.into_iter().map(|(k, v)| Ok((k, de_la_convention(&v)?))).collect()).transpose()
}

/// Le preavis de chaque categorie, quand la convention le dit par categorie.
fn preavis_par_categorie<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<BTreeMap<CategorieConventionnelle, PreavisDeLaCategorie>>, D::Error> {
    let lus: Option<BTreeMap<String, PreavisDeLaCategorie>> = Deserialize::deserialize(d)?;
    lus.map(|l| l.into_iter().map(|(k, v)| Ok((de_la_convention(&k)?, v))).collect()).transpose()
}

forme! {
    /// Ce qu'une convention ecrit du preavis (une forme de `clauses-base.json`) : par categorie, ou le meme pour toutes ;
    /// des motifs qui n'en ouvrent pas ; un supplement selon l'age. Ce qu'elle en dit pour un salarie : `PreavisDit`.
    pub struct SectionDuPreavis {
        pub article: String,
        /// Les motifs de rupture (S21.G00.62.002) qui n'ouvrent pas ce preavis, chacun avec la phrase qui le dit.
        pub motifs_hors_preavis: Option<BTreeMap<MotifDeRupture, String>>,
        /// Au moins une tranche, quand le preavis est le meme pour toutes les categories.
        pub toutes_categories: Option<socle::forme::AuMoinsUn<TranchePreavis>>,
        #[serde(default, deserialize_with = "preavis_par_categorie")]
        pub par_categorie: Option<BTreeMap<CategorieConventionnelle, PreavisDeLaCategorie>>,
        /// Ajoute a l'age du salarie, au licenciement (et a la demission si `supplement_age_demission`) ; au moins un.
        pub supplement_age: Option<socle::forme::AuMoinsUn<SupplementAge>>,
        pub supplement_age_demission: Option<bool>,
    }
}

forme! {
    /// Le preavis d'une categorie : celui du licenciement, et celui de la demission quand il differe (sans
    /// `demission`, le preavis est reciproque ; une liste vide : la convention n'en fixe pas).
    pub struct PreavisDeLaCategorie {
        pub licenciement: Vec<TranchePreavis>,
        pub demission: Option<Vec<TranchePreavis>>,
    }
}

/// Une tranche d'anciennete du preavis : des mois (de salaire), ou des jours par semaine calendaire d'anciennete sous un
/// plafond.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranchePreavis {
    pub anciennete_mois_min: Anciennete,
    /// `null` : sans borne.
    pub anciennete_mois_max: Option<Anciennete>,
    pub mois: Option<Coefficient>,
    pub jours_par_semaine: Option<JoursParSemaine>,
    pub plafond_jours: Option<Jours>,
}

/// Des mois de preavis de plus, de `age_min` inclus a `age_max` exclu.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplementAge {
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub age_min: Anciennete,
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub age_max: Anciennete,
    pub mois: Coefficient,
}

forme! {
    /// L'indemnite de licenciement de la convention commune, et les clauses d'annexe qui la remplacent pour certains.
    pub struct Licenciement {
        pub article: String,
        pub anciennete_minimale_mois: Anciennete,
        pub motifs_sans_indemnite: Option<Vec<MotifDeRupture>>,
        /// Le bareme, quand il ne depend pas du motif.
        pub taux: Option<Vec<Tranche>>,
        /// Le bareme du motif economique, et celui des autres.
        pub par_motif: Option<ParMotif>,
        pub plafond_mois: Option<MoisDeSalaire>,
        /// Avant `mois` d'anciennete, une fraction a part par annee.
        pub taux_avant: Option<TauxAvant>,
        /// Une majoration a partir d'un age (la 3097).
        pub majoration_age: Option<MajorationAge>,
        /// Plusieurs ages, chacun son pourcentage et son plancher (la 2121), sous `plafond_majore_mois` ; au moins un.
        pub majorations_age: Option<socle::forme::AuMoinsUn<MajorationParAge>>,
        /// Des mois de plus par annee d'anciennete a partir d'un age, plafonnes, sous `plafond_majore_mois` (la 3252,
        /// dans un laboratoire cinematographique).
        pub majoration_age_par_annee: Option<MajorationAgeParAnnee>,
        pub plafond_majore_mois: Option<MoisDeSalaire>,
        /// Les clauses de chaque annexe (« 1 », « 3 »).
        pub par_annexe: Option<BTreeMap<AnnexeConvention, ClausesDAnnexe>>,
        /// L'indemnite qui remplace entiere celle-ci dans les entreprises qu'un texte vise, quand la fiche Employeur le
        /// dit.
        pub variante: Option<Box<VarianteDuLicenciement>>,
    }
}

/// L'INDEMNITE DE LICENCIEMENT D'UN TEXTE QUI REMPLACE ENTIERE CELLE DE LA CONVENTION dans les seules entreprises d'une
/// activite que la compagnie connait (`si_entreprise`, ce que sa fiche Employeur en dit) : dans un laboratoire
/// cinematographique, l'accord du 21/02/2008, art. 7, auquel renvoie l'annexe I de la 3252, art. 7.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VarianteDuLicenciement {
    pub si_entreprise: crate::minima::SiEntreprise,
    pub indemnite: Licenciement,
}

/// Un bareme en mois de salaire : par tranches (`taux`, R1234-2), ou par bandes (`bandes` : la bande atteinte donne sa
/// fraction a toutes les annees). Sous `economique`, les motifs de rupture qu'il vise.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bareme {
    pub motifs: Option<Vec<MotifDeRupture>>,
    pub taux: Option<Vec<Tranche>>,
    pub bandes: Option<Vec<Bande>>,
}

/// Une tranche d'annees et sa fraction de mois ; `annees_entieres` : le bareme ne compte que les annees revolues.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tranche {
    /// `null` : sans borne.
    #[serde(default, deserialize_with = "Anciennete::en_annees_opt")]
    pub jusqu_a_annees: Option<Anciennete>,
    /// Les mois de salaire de chaque annee de la tranche.
    pub fraction_de_mois: Coefficient,
    pub annees_entieres: Option<bool>,
}

/// Une bande : a partir de `anciennete_annees_min`, la fraction de toutes les annees.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bande {
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub anciennete_annees_min: Anciennete,
    pub fraction_de_mois: Coefficient,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParMotif {
    pub economique: Option<Bareme>,
    pub autre: Bareme,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TauxAvant {
    pub mois: Anciennete,
    pub fraction_de_mois: Coefficient,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MajorationAge {
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub age_min: Anciennete,
    pub anciennete_mois_min: Anciennete,
    pub pourcentage: Taux,
}

/// Des mois de salaire de plus pour un salarie de `age_min` ans ou plus : `fraction_de_mois` par annee d'anciennete,
/// `plafond_mois` au plus.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MajorationAgeParAnnee {
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub age_min: Anciennete,
    pub fraction_de_mois: Coefficient,
    pub plafond_mois: MoisDeSalaire,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MajorationParAge {
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub age_min: Anciennete,
    #[serde(default, deserialize_with = "Anciennete::en_annees_opt")]
    pub age_max: Option<Anciennete>,
    pub anciennete_mois_min: Anciennete,
    pub pourcentage: Taux,
    pub plancher_mois: Option<MoisDeSalaire>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClausesDAnnexe {
    pub technicien: Option<ClauseDAnnexe>,
    pub cadre_de_direction: Option<ClauseDAnnexe>,
    pub artiste: Option<ClauseDAnnexe>,
}

forme! {
    /// La clause d'une annexe qui remplace l'indemnite commune pour une categorie : ses lectures du texte, dans l'ordre
    /// du fichier (deux qui divergent : l'appelant demande le montant retenu).
    pub struct ClauseDAnnexe {
        pub article: String,
        pub anciennete_minimale_mois: Anciennete,
        pub plafond_mois: Option<MoisDeSalaire>,
        /// Le salaire de reference s'entend hors primes.
        pub hors_primes: Option<bool>,
        /// Les motifs pour lesquels l'annexe renvoie a la loi.
        pub motifs_legaux_seulement: Option<Vec<MotifDeRupture>>,
        #[serde(deserialize_with = "en_ordre")]
        pub lectures: Vec<(String, Bareme)>,
    }
}

forme! {
    /// La rupture conventionnelle : son plancher est l'indemnite conventionnelle de licenciement.
    pub struct RuptureConventionnelle {
        pub article: String,
    }
}

forme! {
    /// L'indemnite de mise a la retraite : par paliers, par le bareme d'un licenciement (`taux`), ou une fraction par
    /// annee et une autre au-dela de `au_dela_de_annees`.
    pub struct MiseALaRetraite {
        pub article: String,
        /// Au moins un palier, quand il y en a.
        pub paliers: Option<socle::forme::AuMoinsUn<Palier>>,
        pub prorata: Option<Prorata>,
        /// Au moins une tranche, quand il y en a.
        pub taux: Option<socle::forme::AuMoinsUn<Tranche>>,
        pub plafond_mois: Option<MoisDeSalaire>,
        pub par_annee: Option<Coefficient>,
        #[serde(default, deserialize_with = "Anciennete::en_annees_opt")]
        pub au_dela_de_annees: Option<Anciennete>,
        pub en_plus_par_annee_au_dela: Option<Coefficient>,
        pub hors_primes: Option<bool>,
        /// Le delai d'information, en mois : rappele, pas paye.
        #[serde(default, deserialize_with = "Duree::en_mois_opt")]
        pub prevenance_mois: Option<Duree<EnMois>>,
        /// La clause du cadre de direction, relevee et non calculee : l'appelant demande le montant.
        pub cadre_de_direction: Option<CadreDeDirection>,
    }
}

forme! {
    pub struct CadreDeDirection {
        pub article: String,
    }
}

forme! {
    /// L'indemnite de depart volontaire a la retraite : un palier, ou le bareme d'un licenciement (`taux`) passe une
    /// anciennete minimale.
    pub struct DepartALaRetraite {
        pub article: String,
        /// Au moins un palier, quand il y en a.
        pub paliers: Option<socle::forme::AuMoinsUn<Palier>>,
        pub prorata: Option<Prorata>,
        /// Au moins une tranche, quand il y en a.
        pub taux: Option<socle::forme::AuMoinsUn<Tranche>>,
        #[serde(default, deserialize_with = "Anciennete::en_mois_opt")]
        pub anciennete_minimale_mois: Option<Anciennete>,
        #[serde(default, deserialize_with = "Duree::en_mois_opt")]
        pub prevenance_mois: Option<Duree<EnMois>>,
    }
}

/// A partir de `anciennete_annees`, `mois_de_salaire`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palier {
    #[serde(deserialize_with = "Anciennete::en_annees_entieres")]
    pub anciennete_annees: Anciennete,
    pub mois_de_salaire: MoisDeSalaire,
}

/// Avant le premier palier, a partir de `anciennete_annees_min`, une fraction de mois par annee.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prorata {
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub anciennete_annees_min: Anciennete,
    pub fraction_de_mois: Coefficient,
}

forme! {
    /// Le maintien de salaire d'un arret : la maladie, et l'accident du travail quand la convention le distingue.
    pub struct MaintienDeSalaire {
        pub maladie: Option<MaintienMaladie>,
        pub accident_du_travail: Option<MaintienAccident>,
    }
}

/// A qui la convention donne la subrogation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Subrogation {
    ToutSalarie,
}

forme! {
    /// Le maintien en maladie : une ligne par anciennete.
    pub struct MaintienMaladie {
        pub article: String,
        pub anciennete_mois_minimum: Anciennete,
        #[serde(deserialize_with = "Duree::en_jours")]
        pub carence_jours: Duree<EnJours>,
        pub base: crate::maintien::Base,
        pub plafond_net: Option<bool>,
        pub subrogation: Option<Subrogation>,
        pub par_anciennete: Vec<LigneDeMaintien>,
    }
}

/// A partir de `anciennete_annees_min` : ses tranches, ou des jours a 90 % puis des jours a deux tiers.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LigneDeMaintien {
    #[serde(deserialize_with = "Anciennete::en_annees")]
    pub anciennete_annees_min: Anciennete,
    pub tranches: Option<Vec<TrancheDeMaintien>>,
    #[serde(default, deserialize_with = "Duree::en_jours_opt")]
    pub jours_90: Option<Duree<EnJours>>,
    #[serde(default, deserialize_with = "Duree::en_jours_opt")]
    pub jours_66: Option<Duree<EnJours>>,
}

forme! {
    /// Le maintien d'un accident du travail : les origines qu'il couvre (celles que l'article nomme), ses tranches, et
    /// celles d'une anciennete plus longue.
    pub struct MaintienAccident {
        pub article: String,
        pub couvre: Vec<crate::maintien::Origine>,
        pub anciennete_mois_minimum: Anciennete,
        #[serde(deserialize_with = "Duree::en_jours")]
        pub carence_jours: Duree<EnJours>,
        pub base: crate::maintien::Base,
        pub plafond_net: Option<bool>,
        pub subrogation: Option<Subrogation>,
        /// Passe cette anciennete, l'accident suit la clause de la maladie.
        pub comme_maladie_apres_mois: Option<Anciennete>,
        pub tranches: Vec<TrancheDeMaintien>,
        /// A deux ans d'anciennete.
        pub tranches_deux_ans: Option<Vec<TrancheDeMaintien>>,
        pub tranches_apres: Option<TranchesApres>,
    }
}

/// Une tranche de maintien : `jours`, `mois` de calendrier, ou tant que la caisse indemnise (`pendant_ij`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrancheDeMaintien {
    #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
    pub taux: socle::grandeurs::Taux,
    #[serde(default, deserialize_with = "Duree::en_jours_opt")]
    pub jours: Option<Duree<EnJours>>,
    #[serde(default, deserialize_with = "Duree::en_mois_opt")]
    pub mois: Option<Duree<EnMois>>,
    pub pendant_ij: Option<bool>,
}

/// Au-dela de `anciennete_mois` d'anciennete, ces tranches.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranchesApres {
    pub anciennete_mois: Anciennete,
    pub tranches: Vec<TrancheDeMaintien>,
}

forme! {
    /// La prime d'anciennete des techniciens d'une annexe : un pourcentage par annee de presence passe `apres_annees`,
    /// sous un plafond, du salaire conventionnel de la grille en vigueur.
    pub struct PrimeAnciennete {
        pub article: String,
        pub annexe: AnnexeConvention,
        #[serde(deserialize_with = "Anciennete::en_annees_entieres")]
        pub apres_annees: Anciennete,
        pub pourcentage_par_annee: Taux,
        pub plafond_pourcentage: Taux,
        /// Les familles de metiers payees a la grille du costume.
        pub familles_costume: Option<Vec<crate::emplois::FamilleDeMetier>>,
        /// La ligne de la grille de chaque niveau 3090.
        pub niveaux: BTreeMap<CleDeGrille, CleDeGrille>,
        /// Les grilles, dans l'ordre de leurs dates.
        pub salaires_conventionnels: Vec<GrilleDeSalaires>,
    }
}

forme! {
    /// Une grille de salaires conventionnels, a partir de `depuis` : celle du costume, celle des techniques par jauge
    /// de la salle (dans l'ordre du texte).
    pub struct GrilleDeSalaires {
        pub depuis: Jour,
        pub costume: BTreeMap<CleDeGrille, Montant>,
        /// Par jauge de la salle, la case de la fiche Employeur (`jauge_annexe_1`).
        #[serde(deserialize_with = "en_ordre")]
        pub technique: Vec<(JaugeAnnexe1, BTreeMap<CleDeGrille, Montant>)>,
    }
}

forme! {
    /// Les heures supplementaires : le contingent annuel, et les paliers annuels de majoration quand la convention les
    /// fixe (au-dela du dernier, `au_dela_du_contingent`).
    pub struct HeuresSupplementaires {
        pub contingent_annuel: Option<Heures>,
        /// Au moins un, quand la convention les fixe.
        pub paliers_annuels: Option<socle::forme::AuMoinsUn<PalierDHeures>>,
        pub au_dela_du_contingent: Option<Taux>,
    }
}

/// `heures` de plus a `majoration`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PalierDHeures {
    pub heures: Heures,
    pub majoration: Taux,
}

forme! {
    /// Les heures complementaires : la part du contrat qu'elles peuvent atteindre.
    pub struct HeuresComplementaires {
        pub plafond: PartDuContrat,
    }
}

forme! {
    /// La remise du contrat a duree determinee, plus tot que la loi pour les metiers qu'elle nomme.
    pub struct RemiseDuContrat {
        pub article: String,
        pub jours_ouvrables_avant: socle::date::JoursOuvrables,
        pub metiers: Vec<emplois::CodeEmploi>,
    }
}

forme! {
    /// L'avenant ecrit qui modifie le contrat : au plus tard tant de jours ouvres apres l'accord des parties (3090,
    /// art. 7.1 ; 1285, V.3).
    pub struct AvenantEcrit {
        pub article: String,
        pub jours_ouvres_apres: socle::date::JoursOuvres,
        /// L'article ne vise que les contrats a duree indeterminee (3090, art. 7.1, « Contrats à durée
        /// indéterminée ») ; sinon, tout contrat (1285, V.3).
        pub duree_indeterminee_seulement: bool,
    }
}

/// Le catalogue livre, rangé dans le programme.
pub fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/clauses-conventionnelles-base.json"), "Les clauses conventionnelles livrées ne se lisent pas : le signaler au développeur.", Ok)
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
    /// Les clauses de la convention `idcc`, si elles sont relevees.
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
    let mut trouves = t.conventions.iter().filter(|(_, c)| lus.is_subset(&mots_du_nom(&c.libelle)));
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

/// La categorie `c` dite par la convention `idcc`, telle que le bulletin l'imprime (la premiere phrase de son libelle),
/// ou `None` si la convention ne la nomme pas.
pub fn categorie_imprimee(idcc: Option<&Idcc>, c: &CategorieConventionnelle) -> R<Option<String>> {
    let t = table()?;
    let dite = t.convention(idcc).and_then(|conv| conv.categories.as_ref()).and_then(|s| s.valeurs.iter().find(|(k, _)| k == c));
    let premiere_phrase = |l: &str| match l.split_once(". ") {
        Some((p, _)) => p.trim_end_matches('.').to_string(),
        None => l.trim_end_matches('.').to_string(),
    };
    Ok(dite.map(|(_, l)| premiere_phrase(l)))
}

fn non_relevees(idcc: Option<&Idcc>) -> String {
    format!("les clauses de {} ne sont pas relevées", nom(idcc))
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
            "le métier {} ne dit pas s'il est cadre : choisissez sur la carte un métier qui le dit, ou créez-le dans Configuration › Métiers",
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
        "le métier {} ne dit pas la catégorie du salarié dans {} : choisissez sur la carte un métier qui la dit, ou créez-le dans Configuration › Métiers",
        code,
        nom(idcc)
    )))
}

/// LA CATEGORIE DANS LA CONVENTION QUE DIT UN CLASSEMENT NON CADRE DE LA DSN (S21.G00.40.002,
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`, l. 135-136 : « Le classement s'entend au sens de la
/// convention collective applicable dans l'entreprise » ; les valeurs, l. 145-147). Chacune des trois est une INFERENCE :
/// 05, « profession intermédiaire (technicien, contremaître, agent de maîtrise, clergé) », agent de maitrise : la norme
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

// --------------------------------------------------------------- le preavis
/// Le preavis de la convention, en mois de salaire. `mois` vaut `None` quand la convention ne dit rien -- pas relevee, ou
/// pas de categorie -- et `pourquoi` le dit ; 0 quand le motif n'ouvre pas de preavis ; `jours` pour un preavis dit en
/// jours.
#[derive(Debug, Clone, PartialEq)]
pub struct PreavisDit {
    pub mois: Option<Coefficient>,
    pub article: Option<String>,
    pub jours: Option<Jours>,
    pub pourquoi: Option<String>,
}

/// Le motif est un code de la norme (S21.G00.62.002) : les listes d'une convention suivent son texte, plus large que les
/// motifs qu'une nature permet (089).
pub fn preavis_mois(idcc: Option<&Idcc>, categorie: Option<&CategorieConventionnelle>, anciennete: Anciennete, motif: Option<MotifDeRupture>, age: Option<Anciennete>) -> R<PreavisDit> {
    let rien = |article: Option<String>, pourquoi: String| PreavisDit { mois: None, article, jours: None, pourquoi: Some(pourquoi) };
    let t = table()?;
    let conv = t.convention(idcc);
    if let Some(loi) = conv.and_then(|c| c.loi_seule(Section::Preavis)) {
        return Ok(rien(None, loi.to_string()));
    }
    let Some(sec) = conv.and_then(|c| c.preavis.as_ref()) else {
        return Ok(rien(None, non_relevees(idcc)));
    };
    let article = format!("{}, art. {}", nom(idcc), sec.article);
    if let Some(hors) = motif.and_then(|m| sec.motifs_hors_preavis.as_ref().and_then(|h| h.get(&m))).filter(|h| !h.is_empty()) {
        return Ok(PreavisDit { mois: Some(Coefficient::ZERO), article: Some(article), jours: None, pourquoi: Some(hors.clone()) });
    }
    let demission = motif == Some(MotifDeRupture::Demission);
    let tranches: Vec<&TranchePreavis> = match &sec.toutes_categories {
        Some(t) => t.iter().collect(),
        None => {
            let Some(c) = categorie else {
                return Ok(rien(Some(article), "la catégorie du salarié dans la convention n'est pas connue".into()));
            };
            match sec.par_categorie.as_ref().and_then(|m| m.get(c)) {
                Some(pc) if demission => match &pc.demission {
                    Some(d) => d.iter().collect(),
                    None => pc.licenciement.iter().collect(),
                },
                Some(pc) => pc.licenciement.iter().collect(),
                None => Vec::new(),
            }
        }
    };
    if tranches.is_empty() {
        let pourquoi = match categorie {
            Some(c) => format!("{} ne fixe pas de préavis pour la catégorie {}", nom(idcc), categorie_en_mots(c)),
            None => format!("{} ne fixe pas de préavis", nom(idcc)),
        };
        return Ok(rien(Some(article), pourquoi));
    }
    for t in tranches {
        if anciennete >= t.anciennete_mois_min && t.anciennete_mois_max.is_none_or(|h| anciennete < h) {
            if let Some(par_semaine) = t.jours_par_semaine {
                // « 1 jour par semaine calendaire, dans la limite de 15 jours » : des jours, rendus en mois de 30 jours.
                let plafond = t.plafond_jours.ok_or_else(|| manque("plafond_jours"))?;
                let produit = anciennete.semaines_entieres() * par_semaine;
                let jours = if produit < plafond { produit } else { plafond };
                let mois = socle::grandeurs::decimales_ecrites(jours.en_mois_de_trente_jours().a_decimales(4), 4);
                return Ok(PreavisDit { mois: Some(mois), article: Some(article), jours: Some(jours), pourquoi: None });
            }
            let mut mois = t.mois.ok_or_else(|| manque("mois"))?;
            if let Some(supplements) = sec.supplement_age.as_ref().filter(|_| !demission || sec.supplement_age_demission == Some(true)) {
                let Some(age) = age else {
                    let pourquoi = format!("le préavis de {} dépend de l'âge du salarié, et sa \
                            date de naissance manque", article);
                    return Ok(rien(Some(article), pourquoi));
                };
                for sup in supplements.iter() {
                    if sup.age_min <= age && age < sup.age_max {
                        mois = mois + sup.mois;
                    }
                }
            }
            return Ok(PreavisDit { mois: Some(mois), article: Some(article), jours: None, pourquoi: None });
        }
    }
    let pourquoi = format!("aucune tranche de {} ne couvre {} mois d'ancienneté", article, anciennete.mois_ecrits());
    Ok(rien(Some(article), pourquoi))
}

// ------------------------------------------------------------- les baremes
/// En mois de salaire : chaque tranche d'annees a sa fraction (R1234-2) ; `entieres` : les annees revolues seules.
pub fn par_tranches<'t>(taux: impl IntoIterator<Item = &'t Tranche>, anciennete: Anciennete, entieres: bool) -> MoisDeSalaire {
    let anciennete = if entieres { anciennete.ans_revolus() } else { anciennete };
    let (mut total, mut bas) = (MoisDeSalaire::ZERO, Anciennete::ZERO);
    for t in taux {
        // La derniere tranche n'a pas de borne : elle va jusqu'a l'anciennete.
        let haut = match t.jusqu_a_annees {
            Some(h) => h,
            None => anciennete,
        };
        total = total + anciennete.par_annee_dans_la_tranche(bas, Some(haut), t.fraction_de_mois);
        bas = haut;
        if anciennete <= haut {
            break;
        }
    }
    total
}

/// Par tranches, en annees revolues quand une tranche le dit.
fn tranches<'t>(taux: impl IntoIterator<Item = &'t Tranche> + Clone, anciennete: Anciennete) -> MoisDeSalaire {
    let entieres = taux.clone().into_iter().any(|t| t.annees_entieres == Some(true));
    par_tranches(taux, anciennete, entieres)
}

/// En mois de salaire : la bande atteinte donne sa fraction a TOUTES les annees.
pub fn par_bandes(bandes: &[Bande], anciennete: Anciennete) -> MoisDeSalaire {
    let mut triees: Vec<&Bande> = bandes.iter().collect();
    triees.sort_by_key(|b| b.anciennete_annees_min);
    let mut fraction = Coefficient::ZERO;
    for b in triees {
        if anciennete >= b.anciennete_annees_min {
            fraction = b.fraction_de_mois;
        }
    }
    anciennete.par_annee_dans_la_tranche(Anciennete::ZERO, None, fraction)
}

impl Bareme {
    /// Les mois de salaire de cette anciennete : par bandes, sinon par tranches.
    pub fn mois(&self, anciennete: Anciennete) -> R<MoisDeSalaire> {
        match (&self.bandes, &self.taux) {
            (Some(b), _) => Ok(par_bandes(b, anciennete)),
            (None, Some(t)) => Ok(tranches(t, anciennete)),
            (None, None) => Err(manque("taux")),
        }
    }
}

// ----------------------------------------------- l'indemnite de licenciement
/// La clause d'annexe qui s'applique a ce salarie, ou `None`. Le personnel technique de l'annexe I se lit sur la
/// GRILLE du metier.
pub fn clause_d_annexe(idcc: Option<&Idcc>, annexe: Option<AnnexeConvention>, prof: &Profil, motif: Option<MotifDeRupture>) -> R<Option<ClauseDAnnexe>> {
    let t = table()?;
    Ok(t.convention(idcc).and_then(|c| c.indemnite_licenciement.as_ref()).and_then(|s| clause_de_la_section(s, annexe, prof, motif)))
}

/// La clause d'annexe de l'indemnite `sec` qui s'applique a ce salarie (`clause_d_annexe`), ou `None`.
fn clause_de_la_section(sec: &Licenciement, annexe: Option<AnnexeConvention>, prof: &Profil, motif: Option<MotifDeRupture>) -> Option<ClauseDAnnexe> {
    let par = sec.par_annexe.as_ref().zip(annexe).and_then(|(m, a)| m.get(&a))?;
    let cat = prof.categorie.as_ref();
    let choix = match (&par.cadre_de_direction, &par.technicien, &par.artiste) {
        (Some(c), _, _) if cat == Some(&CategorieConventionnelle::CadreDeDirection) => Some(c),
        (_, Some(c), _) if prof.grille.as_ref() == Some(&crate::minima::TECHNIQUE) && cat != Some(&CategorieConventionnelle::Artiste) && cat != Some(&CategorieConventionnelle::CadreDeDirection) => Some(c),
        (_, _, Some(c)) if cat == Some(&CategorieConventionnelle::Artiste) => Some(c),
        _ => None,
    };
    choix.filter(|c| !motif.is_some_and(|mo| c.motifs_legaux_seulement.iter().flatten().any(|m| *m == mo))).cloned()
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
    /// Chaque lecture du texte et son montant, dans l'ordre du fichier.
    pub lectures: Vec<(String, Montant)>,
    pub hors_primes: bool,
    pub article: Option<String>,
    pub pourquoi: Option<String>,
}

/// L'entreprise `entreprise` (sa fiche Employeur) choisit l'indemnite : celle d'un texte qui remplace entiere celle de
/// la convention dans les entreprises qu'il vise, quand la fiche le dit (`Licenciement::variante`), sinon celle de la
/// convention.
#[allow(clippy::too_many_arguments)]
pub fn indemnite_licenciement(
    idcc: Option<&Idcc>,
    entreprise: &crate::fiche::ChampsEntreprise,
    annexe: Option<AnnexeConvention>,
    prof: &Profil,
    anciennete: Anciennete,
    reference: &mut dyn FnMut() -> R<Montant>,
    motif: Option<MotifDeRupture>,
    age: Option<Anciennete>,
) -> R<Indemnite> {
    let pas_releve = |pourquoi: String| Indemnite { releve: false, du: false, bas: None, haut: None, lectures: Vec::new(), hors_primes: false, article: None, pourquoi: Some(pourquoi) };
    let t = table()?;
    let conv = t.convention(idcc);
    if let Some(loi) = conv.and_then(|c| c.loi_seule(Section::IndemniteLicenciement)) {
        return Ok(pas_releve(loi.to_string()));
    }
    let Some(sec) = conv.and_then(|c| c.indemnite_licenciement.as_ref()) else {
        return Ok(pas_releve(non_relevees(idcc)));
    };
    let sec = match sec.variante.as_deref().filter(|v| v.si_entreprise.remplie(entreprise)) {
        Some(v) => &v.indemnite,
        None => sec,
    };
    let dans = |l: &[MotifDeRupture]| motif.is_some_and(|m| l.contains(&m));
    let mut lectures: Vec<(String, Montant)> = Vec::new();
    let mut article = format!("{}, art. {}", nom(idcc), sec.article);
    let mut hors_primes = false;
    let mut pourquoi = None;
    let sortie = |lectures: Vec<(String, Montant)>, article: String, hors_primes: bool, pourquoi: Option<String>, du: bool| -> R<Indemnite> {
        let (bas, haut) = if du { (lectures.iter().map(|x| x.1).min(), lectures.iter().map(|x| x.1).max()) } else { (None, None) };
        Ok(Indemnite { releve: true, du, bas, haut, lectures, hors_primes, article: Some(article), pourquoi })
    };
    if let Some(m) = motif.filter(|_| sec.motifs_sans_indemnite.as_deref().is_some_and(dans)) {
        let p = format!("le motif {} n'ouvre pas d'indemnite de licenciement", m);
        return sortie(lectures, article, hors_primes, Some(p), false);
    }

    // La convention commune d'abord ; ou, pour une convention qui distingue le motif, le bareme du motif.
    if anciennete >= sec.anciennete_minimale_mois {
        let ref_ = reference()?;
        let mut mois = match (&sec.par_motif, &sec.taux) {
            (Some(pm), _) => {
                let choix = match pm.economique.as_ref().filter(|e| e.motifs.as_deref().is_some_and(dans)) {
                    Some(economique) => economique,
                    None => &pm.autre,
                };
                choix.mois(anciennete)?
            }
            (None, Some(taux)) => tranches(taux, anciennete),
            (None, None) => return Err(manque("indemnite_licenciement.taux")),
        };
        if let Some(plafond) = sec.plafond_mois {
            mois = mois.min(plafond);
        }
        // Les mois de salaire de la clause commune ; avant le bareme, une fraction a part.
        let mois_commun = match sec.taux_avant.as_ref().filter(|avant| anciennete < avant.mois) {
            Some(avant) => anciennete.par_annee_dans_la_tranche(Anciennete::ZERO, None, avant.fraction_de_mois),
            None => mois,
        };
        let mut commun = (ref_ * mois_commun)?;
        if let Some(majorations) = &sec.majorations_age {
            // Plusieurs ages, chacun son pourcentage et son plancher, puis le plafond. L'age en annees revolues ; sans
            // lui, les deux lectures.
            let mut vises: Vec<&MajorationParAge> = majorations.iter().filter(|m| anciennete >= m.anciennete_mois_min).collect();
            match age {
                None if !vises.is_empty() => {
                    set(&mut lectures, "sans_majoration_age", commun);
                    pourquoi = Some(format!("l'indemnite de {} depend de l'age du salarie, et sa date de naissance manque", article));
                    vises = vises.split_off(vises.len() - 1);
                }
                Some(age) => vises.retain(|m| m.age_min <= age && m.age_max.is_none_or(|h| age < h)),
                None => {}
            }
            let mut meilleur = commun;
            for m in vises {
                let f = Coefficient::UN + m.pourcentage.en_coefficient();
                let mut v = (ref_ * (mois * f))?;
                if let Some(plancher) = m.plancher_mois {
                    v = v.max((ref_ * plancher)?);
                }
                meilleur = meilleur.max(v);
            }
            if let Some(plafond) = sec.plafond_majore_mois {
                meilleur = meilleur.min((ref_ * plafond)?);
            }
            commun = meilleur;
        } else if let Some(maj) = sec.majoration_age.as_ref().filter(|m| anciennete >= m.anciennete_mois_min) {
            // Une majoration a partir d'un age, sur la valeur exacte des mois de salaire, arrondie une fois (Leandre,
            // 17/11). Sans l'age, les deux lectures.
            let majore = (ref_ * (mois_commun * (Coefficient::UN + maj.pourcentage.en_coefficient())))?;
            match age {
                None => {
                    set(&mut lectures, "sans_majoration_age", commun);
                    commun = majore;
                    pourquoi = Some(format!(
                        "la majoration de {} % depend de l'age du salarie, et sa date de \
                         naissance manque",
                        socle::grandeurs::ecrit::texte::dit(maj.pourcentage)
                    ));
                }
                Some(age) if age >= maj.age_min => commun = majore,
                Some(_) => {}
            }
        } else if let Some(maj) = &sec.majoration_age_par_annee {
            // Des mois de plus par annee d'anciennete, plafonnes, puis le plafond de l'ensemble. Le moteur ne sait pas
            // ce qui en prive un salarie de cet age (un reclassement accepte, une preretraite ou une retraite sans
            // abattement possibles : des faits que seule la compagnie connait) : passe cet age, comme sans l'age, les
            // deux lectures, et la compagnie retient la sienne.
            let en_plus = anciennete.par_annee_dans_la_tranche(Anciennete::ZERO, None, maj.fraction_de_mois).min(maj.plafond_mois);
            let mut total = mois_commun + en_plus;
            if let Some(plafond) = sec.plafond_majore_mois {
                total = total.min(plafond);
            }
            let majore = (ref_ * total)?;
            let sans_l_age = match age {
                None => Some(format!("la majoration d'age de {} depend de l'age du salarie, et sa date de naissance manque", article)),
                Some(age) if age >= maj.age_min => Some(format!(
                    "la majoration d'age de {} ne vaut pas pour un salarie qui accepte un reclassement avec l'aide de \
                     l'employeur, peut beneficier d'une preretraite, ou peut liquider sa retraite sans abattement",
                    article
                )),
                Some(_) => None,
            };
            if let Some(p) = sans_l_age {
                set(&mut lectures, "sans_majoration_age", commun);
                commun = majore;
                pourquoi = Some(p);
            }
        }
        set(&mut lectures, "convention", commun);
    }
    // Puis la clause de l'annexe, si elle vise ce salarie : elle REMPLACE la clause commune pour lui, et la loi reste
    // le plancher (l'appelant).
    if let Some(c) = clause_de_la_section(sec, annexe, prof, motif) {
        article = format!("{}, {}", nom(idcc), c.article);
        hors_primes = c.hors_primes == Some(true);
        if anciennete < c.anciennete_minimale_mois {
            let p = format!("{} demande {} mois d'anciennete", article, c.anciennete_minimale_mois.mois_dits());
            return sortie(Vec::new(), article, hors_primes, Some(p), false);
        }
        let ref_ = reference()?;
        lectures = Vec::new();
        for (n, bareme) in &c.lectures {
            let mut mois = bareme.mois(anciennete)?;
            if let Some(plafond) = c.plafond_mois {
                mois = mois.min(plafond);
            }
            set(&mut lectures, n, (ref_ * mois)?);
        }
    }
    if lectures.is_empty() {
        let p = format!("{} mois d'anciennete, et {} en demande {}", anciennete.mois_complets().mois_ecrits(), article, sec.anciennete_minimale_mois.mois_dits());
        return sortie(lectures, article, hors_primes, Some(p), false);
    }
    sortie(lectures, article, hors_primes, pourquoi, true)
}

/// Pose `k` a `v` dans une liste ordonnee de paires : une cle existante garde sa place.
fn set(l: &mut Vec<(String, Montant)>, k: &str, v: Montant) {
    match l.iter_mut().find(|x| x.0 == k) {
        Some(x) => x.1 = v,
        None => l.push((k.to_string(), v)),
    }
}

// ------------------------------------------------------------ la retraite
/// `(mois de salaire, palier atteint)` d'un bareme par paliers, avec la part au prorata qui le precede quand la
/// convention en a une.
pub fn paliers(paliers: &socle::forme::AuMoinsUn<Palier>, prorata: Option<&Prorata>, anciennete: Anciennete) -> (MoisDeSalaire, Option<Anciennete>) {
    let mut triees: Vec<&Palier> = paliers.iter().collect();
    triees.sort_by_key(|p| p.anciennete_annees);
    let atteint = triees.into_iter().filter(|x| anciennete >= x.anciennete_annees).last();
    if let Some(x) = atteint {
        return (x.mois_de_salaire, Some(x.anciennete_annees));
    }
    match prorata {
        Some(pr) if anciennete >= pr.anciennete_annees_min => (anciennete.par_annee_dans_la_tranche(Anciennete::ZERO, None, pr.fraction_de_mois), None),
        _ => (MoisDeSalaire::ZERO, None),
    }
}

/// Une indemnite conventionnelle de retraite. `releve` faux : la convention n'est pas relevee ; `montant` `None` : elle
/// laisse l'indemnite a la loi, et `pourquoi` le dit. `mois` et `palier` : ceux du depart volontaire.
#[derive(Debug, Clone, PartialEq)]
pub struct Retraite {
    pub releve: bool,
    pub montant: Option<Montant>,
    pub mois: Option<MoisDeSalaire>,
    /// L'anciennete du palier atteint.
    pub palier: Option<Anciennete>,
    pub article: Option<String>,
    pub hors_primes: bool,
    pub prevenance_mois: Option<Duree<EnMois>>,
    /// L'article de la clause du cadre de direction (mise a la retraite).
    pub cadre_de_direction: Option<String>,
    pub pourquoi: Option<String>,
}

impl Retraite {
    fn sans_montant(releve: bool, pourquoi: String) -> Retraite {
        Retraite { releve, montant: None, mois: None, palier: None, article: None, hors_primes: false, prevenance_mois: None, cadre_de_direction: None, pourquoi: Some(pourquoi) }
    }
}

/// `mois` de salaire de reference, en euros. Sans aucun mois, rien n'est du et la reference (R1234-4) ne se lit pas :
/// sans paies precedentes elle refuserait.
fn fois_la_reference(mois: MoisDeSalaire, reference: &mut dyn FnMut() -> R<Montant>) -> R<Montant> {
    if mois <= MoisDeSalaire::ZERO {
        return Ok(Montant::ZERO);
    }
    reference()? * mois
}

/// L'indemnite conventionnelle de mise a la retraite.
pub fn indemnite_mise_a_la_retraite(idcc: Option<&Idcc>, anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<Retraite> {
    let t = table()?;
    let conv = t.convention(idcc);
    if let Some(loi) = conv.and_then(|c| c.loi_seule(Section::MiseALaRetraite)) {
        return Ok(Retraite::sans_montant(true, loi.to_string()));
    }
    let Some(sec) = conv.and_then(|c| c.mise_a_la_retraite.as_ref()) else {
        return Ok(Retraite::sans_montant(false, non_relevees(idcc)));
    };
    let (a_des_paliers, a_des_taux) = (sec.paliers.is_some(), sec.taux.is_some());
    let mois = if let Some(pal) = &sec.paliers {
        paliers(pal, sec.prorata.as_ref(), anciennete).0
    } else if let Some(taux) = &sec.taux {
        // Le bareme du licenciement, par tranches, avec son plafond.
        let mois = tranches(taux.iter(), anciennete);
        match sec.plafond_mois {
            Some(plafond) => mois.min(plafond),
            None => mois,
        }
    } else {
        let par_annee = sec.par_annee.ok_or_else(|| manque("mise_a_la_retraite.par_annee"))?;
        let au_dela = anciennete.au_dela_de(sec.au_dela_de_annees.ok_or_else(|| manque("mise_a_la_retraite.au_dela_de_annees"))?);
        let mut mois = anciennete.par_annee_dans_la_tranche(Anciennete::ZERO, None, par_annee);
        if au_dela > Anciennete::ZERO {
            let en_plus = sec.en_plus_par_annee_au_dela.ok_or_else(|| manque("mise_a_la_retraite.en_plus_par_annee_au_dela"))?;
            mois = mois + au_dela.par_annee_dans_la_tranche(Anciennete::ZERO, None, en_plus);
        }
        mois
    };
    Ok(Retraite {
        releve: true,
        montant: Some(fois_la_reference(mois, reference)?),
        mois: None,
        palier: None,
        article: Some(format!("{}, art. {}", nom(idcc), sec.article)),
        // Un bareme par paliers ne dit pas de salaire hors primes.
        hors_primes: !a_des_paliers && sec.hors_primes == Some(true),
        prevenance_mois: sec.prevenance_mois,
        cadre_de_direction: sec.cadre_de_direction.as_ref().filter(|_| !a_des_paliers && !a_des_taux).map(|c| c.article.clone()),
        pourquoi: None,
    })
}

/// L'indemnite conventionnelle de depart volontaire a la retraite : un palier, pas un cumul.
pub fn indemnite_depart_retraite(idcc: Option<&Idcc>, anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<Retraite> {
    let t = table()?;
    let conv = t.convention(idcc);
    if let Some(loi) = conv.and_then(|c| c.loi_seule(Section::DepartALaRetraite)) {
        return Ok(Retraite::sans_montant(true, loi.to_string()));
    }
    let Some(sec) = conv.and_then(|c| c.depart_a_la_retraite.as_ref()) else {
        return Ok(Retraite::sans_montant(false, non_relevees(idcc)));
    };
    let (mois, palier) = if let Some(taux) = &sec.taux {
        // Le bareme d'un licenciement, par tranches.
        let minimale = sec.anciennete_minimale_mois.ok_or_else(|| manque("depart_a_la_retraite.anciennete_minimale_mois"))?;
        (if anciennete >= minimale { tranches(taux.iter(), anciennete) } else { MoisDeSalaire::ZERO }, None)
    } else if let Some(pal) = &sec.paliers {
        paliers(pal, sec.prorata.as_ref(), anciennete)
    } else {
        return Err(manque("depart_a_la_retraite.paliers"));
    };
    Ok(Retraite {
        releve: true,
        montant: Some(fois_la_reference(mois, reference)?),
        mois: Some(mois),
        palier,
        article: Some(format!("{}, art. {}", nom(idcc), sec.article)),
        hors_primes: false,
        prevenance_mois: sec.prevenance_mois,
        cadre_de_direction: None,
        pourquoi: None,
    })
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
    pub article: String,
    pub pourquoi: Option<String>,
    /// Les ans de presence, revolus.
    pub annees: Anciennete,
}

/// La rubrique de la prime d'anciennete (`rubriques-base.json`) : la ligne que le calcul compose pour un contrat paye au
/// mois, et que la carte ne propose qu'a ceux que la prime peut viser (`prime_anciennete_possible`).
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
/// ne la lit qu'avec la cle de la grille de l'annexe, qu'un technicien de l'annexe seul donne.
pub fn prime_anciennete(
    idcc: Option<&Idcc>,
    annexe: Option<AnnexeConvention>,
    fiche: &ChampsSalarie,
    e: &DitParLEngagement,
    jour: &Jour,
    jauge: impl FnOnce(&crate::minima::ParLaGrille) -> Option<JaugeAnnexe1>,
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
    let article = format!("{}, {}", nom(idcc), sec.article);
    // Les « ans de presence » (art. 3.11) partent de la date d'anciennete de la fiche, que le calcul a posee a l'embauche
    // quand ce contrat l'est (`engagement::calcul::DebutDeLAnciennete`) ; sans elle, la prime ne se calcule pas.
    let debut = *fiche.date_anciennete.dite().ok_or_else(|| {
        socle::echec::cle(
            "La prime d'ancienneté compte les années de présence : la fiche du salarié ne dit pas depuis quand il est dans la compagnie (« Dans la compagnie depuis »).",
            "date_anciennete",
        )
    })?;
    let annees = Anciennete::revolue(&debut, jour).ans_revolus();
    // Un pourcentage par annee de presence a partir de la `apres_annees`-ieme, comprise.
    let presence_comptee = if annees >= sec.apres_annees { annees.au_dela_de(sec.apres_annees).fois_entieres(Anciennete::ans(1))? + 1 } else { 0 };
    let pourcentage = sec.plafond_pourcentage.min(sec.pourcentage_par_annee.fois(presence_comptee as usize));
    if pourcentage <= Taux::ZERO {
        return Ok(None);
    }
    let prime = |base: Option<Montant>, pourquoi: Option<String>| Prime { pourcentage, base, article: article.clone(), pourquoi, annees };
    let Some(g) = sec.salaires_conventionnels.iter().filter(|g| g.depuis <= *jour).last() else {
        let premiere = sec.salaires_conventionnels.first().map(|g| g.depuis.iso()).ok_or_else(|| manque("prime_anciennete.salaires_conventionnels"))?;
        return Ok(Some(prime(None, Some(format!(
            "les grilles de salaire conventionnel de l'annexe I ne sont relevees qu'a partir du {}",
            premiere
        )))));
    };
    // Le salaire conventionnel est celui du niveau du metier, que le catalogue sait ou que la carte dit
    // (`Metier::niveau_paye`) : sans lui, la prime ne se calcule pas, et demande la case de la carte, qu'elle nomme.
    let case_du_niveau = |phrase: socle::forme::PhraseQuiCite| socle::echec::refus(phrase).reclasser(socle::echec::Classe::CaseExigee);
    let Some(niveau_du_metier) = m.niveau_paye(e.niveau.as_ref()) else {
        if let Some(dit) = &e.niveau {
            return Err(case_du_niveau(socle::cite!(
                "La prime d'ancienneté se calcule sur le salaire conventionnel du niveau du métier, et le niveau {} que la carte dit n'est pas un des niveaux de {} ({}) : en choisir un sur la carte de l'engagement (« Niveau dans la grille »).",
                dit,
                m.libelle(),
                code
            )));
        }
        return Err(case_du_niveau(socle::cite!(
            "La prime d'ancienneté se calcule sur le salaire conventionnel du niveau du métier, et le catalogue ne sait pas celui de {} ({}) dans la grille de fonctions de la convention : le dire sur la carte de l'engagement (« Niveau dans la grille »).",
            m.libelle(),
            code
        )));
    };
    let Some(niveau) = sec.niveaux.get(niveau_du_metier) else {
        if m.niveau_a_dire() {
            return Err(case_du_niveau(socle::cite!(
                "La prime d'ancienneté ne connaît pas le niveau {} que la carte dit pour {} ({}) : en choisir un de la grille sur la carte de l'engagement (« Niveau dans la grille »).",
                niveau_du_metier,
                m.libelle(),
                code
            )));
        }
        return Ok(Some(prime(None, Some(format!("le niveau 3090 du metier {} n'est pas connu", code)))));
    };
    let base = if famille.is_some_and(|famille| sec.familles_costume.iter().flatten().any(|f| *f == famille)) {
        g.costume.get(niveau).ok_or_else(|| manque(&format!("prime_anciennete.salaires_conventionnels.costume.{}", niveau)))?
    } else {
        let jauge = jauge(&crate::minima::ParLaGrille::de_l_annexe());
        let Some((_, salaires)) = jauge.and_then(|j| g.technique.iter().find(|(k, _)| *k == j)) else {
            let cles: Vec<String> = g.technique.iter().map(|(k, _)| format!("\"{}\"", k)).collect();
            return Ok(Some(prime(None, Some(format!(
                "le salaire conventionnel d'un technicien de l'annexe I depend de la JAUGE de la \
                 salle, et la fiche de la compagnie ne la dit pas (`jauge_annexe_1` : {})",
                cles.join(", ")
            )))));
        };
        salaires.get(niveau).ok_or_else(|| manque(&format!("prime_anciennete.salaires_conventionnels.technique.{}", niveau)))?
    };
    Ok(Some(prime(Some(*base), None)))
}
