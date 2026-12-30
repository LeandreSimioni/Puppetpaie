//! LES REGLES QUE LA LOI CHIFFRE ET QU'AUCUNE AUTRE DONNEE NE PORTE (`regles-base.json`) : chaque valeur avec le texte qui
//! la dit (`source::regle!`). Le calcul prend la valeur, l'avis qui l'explique prend la `source` de la meme regle.

use std::sync::{Arc, OnceLock};

use crate::source::{regle, regles, Fondement};
use crate::organismes::CodeCtp;
use socle::echec::R;
use socle::date::{Duree, EnJours, EnMois, DelaiEnJoursOuvrables, JoursOuvres};
use socle::grandeurs::{Cachets, Effectif, Heures, HeuresSupplementaires, Jours, JoursOuvrables, Montant, NombreDeMois, NonNul, Semaines, Taux};
use socle::mois::{Annee, JourDUnMois, Mois, MoisDeLAnnee};
use socle::arrondi::Arrondi;
use socle::valeur_de_texte::{AuProrata, Borne, Choisi, CompteDe, Diviseur, Fois, FractionDeTexte, FractionPar, JourDUneAnnee, Rang};

regles! {
    /// `regles-base.json`, entier.
    pub struct Regles {
        pub contribution_supplementaire_a_l_apprentissage: ContributionSupplementaire,
        pub duree_maximale_du_travail: DureeMaximaleDuTravail,
        pub periode_d_essai: PeriodeDEssai,
        pub effectifs: SeuilsDEffectif,
        pub emploi_des_travailleurs_handicapes: EmploiDesTravailleursHandicapes,
        pub contrat_court: ContratCourt,
        pub suite_d_un_cdd: SuiteDUnCdd,
        pub taux_de_prelevement_transmis: TauxDePrelevementTransmis,
        pub plafond_d_un_artiste: PlafondDUnArtiste,
        pub majoration_du_chomage: MajorationDuChomage,
        pub declaration_avant_l_embauche: DeclarationAvantLEmbauche,
        pub remise_du_contrat: RemiseDuContrat,
        pub depot_de_la_dsn: DepotDeLaDsn,
        pub salaire_du_cirque: SalaireDuCirque,
        pub conges_a_la_caisse: CongesALaCaisse,
        pub mission_a_l_etranger: MissionALEtranger,
        pub mensualisation: Mensualisation,
        pub plafond_d_un_mois_commence: PlafondDUnMoisCommence,
        pub effectif_d_un_mois_commence: EffectifDUnMoisCommence,
        pub plafond_d_une_absence: PlafondDUneAbsence,
        pub plafond_d_une_activite_partielle: PlafondDUneActivitePartielle,
        pub plafond_des_jours_payes: PlafondDesJoursPayes,
        pub plafond_d_un_temps_partiel: PlafondDUnTempsPartiel,
        pub salaire_d_un_temps_partiel: SalaireDUnTempsPartiel,
        pub smic_d_un_mois_d_absence: SmicDUnMoisDAbsence,
        pub heures_d_un_jour: HeuresDUnJour,
        pub taxe_sur_les_salaires: TaxeSurLesSalaires,
        pub tarif_d_un_artiste: TarifDUnArtiste,
        pub etablissement_neuf: EtablissementNeuf,
        pub declarations_de_l_annee: DeclarationsDeLAnnee,
        pub retours_gardes: RetoursGardes,
        pub nationalites: Nationalites,
        pub codes_du_bordereau: CodesDuBordereau,
        pub arrondis: Arrondis,
        pub affectation_sur_un_lieu: AffectationSurUnLieu,
        pub indemnites_deja_percues: IndemnitesDejaPercues,
        pub abonnement_de_transport: AbonnementDeTransport,
        pub abonnement_exonere: AbonnementExonere,
        /// CCNEAC, X.3.
        pub mois_incomplet_d_un_artiste_1285: MoisIncompletDUnArtiste,
        /// CCN 2642, IV.2.
        pub cddu_audiovisuel_2642: CdduAudiovisuel,
        /// CCN 3097, titre III.
        pub artiste_a_la_semaine_3097: ArtisteALaSemaine,
        /// CCN 3090, la grille administrative.
        pub echelons_3090: EchelonsDAnciennete,
        pub ferie_chome: FerieChome,
        pub exoneration_de_la_taxe_d_apprentissage: ExonerationDeLaTaxeDApprentissage,
        pub taxe_d_apprentissage_des_associations: TaxeDApprentissageDesAssociations,
        pub garanties_maintenues: GarantiesMaintenues,
        pub indemnite_au_dela_du_du: IndemniteAuDelaDuDu,
        pub lignes_du_bulletin: LignesDuBulletin,
        pub ce_que_comptent_les_lignes: CeQueComptentLesLignes,
        pub reponse_de_la_dgfip: ReponseDeLaDgfip,
        pub recu_pour_solde_de_tout_compte: RecuPourSoldeDeToutCompte,
        pub demande_du_remboursement_de_l_activite_partielle: DemandeDuRemboursement,
        pub conservation_des_bulletins: ConservationDesBulletins,
        pub conservation_du_registre: ConservationDuRegistre,
        pub manieres: crate::manieres::Manieres,
        pub decisions: Decisions,
        pub en_attente: crate::en_attente::EnAttente,
    }
}

regles! {
    /// CE QUE COMPTENT LES LIGNES DE PAIE dont l'unite ne le dit pas entier : celles d'un conge, celles des heures supplementaires.
    pub struct CeQueComptentLesLignes {
        pub jours_de_conge: JoursDeConge,
        pub heures_supplementaires: HeuresDUneLigneSupplementaire,
    }
}

regle! {
    /// Les jours d'une ligne de conge.
    pub struct JoursDeConge {
        pub compte: CompteDe<JoursOuvrables>,
    }
}

regle! {
    /// Les heures d'une ligne d'heures supplementaires.
    pub struct HeuresDUneLigneSupplementaire {
        pub compte: CompteDe<HeuresSupplementaires>,
    }
}

/// LA SEULE LECTURE DE `regles-base.json` : sa forme.
pub fn regles() -> R<Arc<Regles>> {
    static CACHE: OnceLock<Arc<Regles>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/regles-base.json"), socle::du_logiciel!("Les règles de la loi livrées avec le logiciel ne se lisent pas."), Ok)
}

regles! {
    /// La contribution supplementaire a l'apprentissage (C. trav. L6242-1), que `declarations::csa` calcule.
    pub struct ContributionSupplementaire {
        pub redevables: Redevables,
        /// Dans l'ordre du texte : la premiere qui retient la part d'alternants. Aucune : rien n'est du.
        pub tranches: Vec<TrancheDAlternants>,
        pub grand_effectif: GrandEffectif,
        pub progression: ProgressionDesAlternants,
        pub alsace_moselle: PartEnAlsaceMoselle,
        pub declaration: MoisDUneDeclaration,
        /// Ce sur quoi elle se calcule.
        pub assiette: Fondement,
    }
}

regle! {
    /// Les entreprises qui la doivent.
    pub struct Redevables {
        pub effectif: Borne<Effectif>,
    }
}

regle! {
    /// Le taux du pour une part d'alternants.
    pub struct TrancheDAlternants {
        pub part: Borne<Taux>,
        pub taux: Taux,
    }
}

regle! {
    /// Pour un tel effectif, le taux de la premiere tranche devient celui-ci.
    pub struct GrandEffectif {
        pub effectif: Borne<Effectif>,
        pub taux: Taux,
    }
}

regle! {
    /// L'exoneration : cette part d'alternants, et cette hausse de leur effectif sur l'annee d'avant.
    pub struct ProgressionDesAlternants {
        pub part: Borne<Taux>,
        pub hausse: Borne<Taux>,
    }
}

regle! {
    /// La part des taux qu'un etablissement d'Alsace-Moselle paie.
    pub struct PartEnAlsaceMoselle {
        pub part: Taux,
    }
}

regle! {
    /// Le mois dont la DSN porte une declaration de l'annee.
    pub struct MoisDUneDeclaration {
        pub mois: MoisDeLAnnee,
    }
}

impl ContributionSupplementaire {
    /// LE TAUX DU pour cette part d'`alternants` (IV) ; `None` quand aucune tranche ne la retient.
    pub fn taux(&self, alternants: Taux, grand_effectif: bool) -> Option<Taux> {
        let rang = self.tranches.iter().position(|t| t.part.retient(alternants))?;
        Some(if rang == 0 && grand_effectif { self.grand_effectif.taux } else { self.tranches[rang].taux })
    }

    /// LES ALTERNANTS SONT-ILS ASSEZ PLUS NOMBREUX que l'annee d'`avant` pour l'exoneration (II) ?
    pub fn en_progression(&self, avant: Effectif, alternants: Effectif) -> bool {
        self.progression.hausse.reportee(|hausse| avant + avant.fois_taux(hausse)).retient(alternants)
    }

    /// Le grand effectif ne change que le taux de la premiere tranche : en est-elle, cette part d'alternants ?
    pub fn premiere_tranche(&self, alternants: Taux) -> bool {
        self.tranches.first().is_some_and(|t| t.part.retient(alternants))
    }
}

regles! {
    /// LES DUREES MAXIMALES DU TRAVAIL (C. trav. L3121-18 a L3121-24), que `engagement::duree` compare aux heures saisies.
    pub struct DureeMaximaleDuTravail {
        pub journee: HeuresAuPlus,
        /// La journee qu'une convention ou un accord ne peut pas depasser.
        pub journee_convenue: HeuresAuPlus,
        pub semaine: HeuresAuPlus,
        pub moyenne: MoyenneAuPlus,
    }
}

regle! {
    /// Des heures de travail au plus.
    pub struct HeuresAuPlus {
        pub heures: Borne<Heures>,
    }
}

regle! {
    /// Des heures par semaine au plus, en moyenne sur une duree.
    pub struct MoyenneAuPlus {
        pub heures: Borne<Heures>,
        pub sur: Duree<EnJours>,
    }
}

regles! {
    /// LA PERIODE D'ESSAI D'UN CONTRAT, au plus (C. trav. L1242-10 et L1221-19 ; 3090, art. 7.4), que `essai` calcule.
    pub struct PeriodeDEssai {
        pub cdd: EssaiDUnCdd,
        pub ouvriers_et_employes: EssaiDUnCdi,
        pub maitrise_et_techniciens: EssaiDUnCdi,
        pub cadres: EssaiDUnCdi,
        /// Un artiste interprete de la 3090, en CDI.
        pub artistes_3090: EssaiDUnCdi,
    }
}

regle! {
    /// L'essai d'un contrat a duree determinee : `par_semaine`, dans la `limite` pour un `contrat` de cette duree, et dans
    /// la `limite_sinon` pour un autre.
    pub struct EssaiDUnCdd {
        pub par_semaine: Duree<EnJours>,
        pub contrat: Borne<Duree<EnMois>>,
        pub limite: Duree<EnJours>,
        pub limite_sinon: Duree<EnMois>,
    }
}

regle! {
    /// Ce que compte dans l'effectif une personne employee une partie du mois (`effectif::effectif_du_mois`).
    pub struct EffectifDUnMoisCommence {
        pub compte: AuProrata<Jours>,
    }
}

regle! {
    /// Le plafond d'un contrat qui ne couvre pas le mois (`plafond::plafond_de_la_periode`).
    pub struct PlafondDUnMoisCommence {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    /// Le plafond d'un mois ou des jours ne sont pas payes (`plafond::JoursSansRemuneration`).
    pub struct PlafondDUneAbsence {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    /// Le plafond des jours dont l'activite partielle reduit les heures (`plafond::JoursSansRemuneration`).
    pub struct PlafondDUneActivitePartielle {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    /// Le plafond d'un artiste dont la compagnie ne compte que les jours payes (`plafond::EngagementPlafond`).
    pub struct PlafondDesJoursPayes {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    /// Le plafond d'un salarie a temps partiel, que la compagnie corrige (`plafond::plafond_de_la_periode`).
    pub struct PlafondDUnTempsPartiel {
        pub corrige: AuProrata<Heures>,
    }
}

regle! {
    /// Un salaire conventionnel, pour un temps partiel (la prime d'anciennete).
    pub struct SalaireDUnTempsPartiel {
        pub compte: AuProrata<Heures>,
    }
}

regle! {
    /// Les heures d'un jour travaille, quand le contrat n'en dit que la duree de la semaine (`conges::heures_par_jour`).
    pub struct HeuresDUnJour {
        pub reparties: Choisi<HeuresReparties>,
    }
}

socle::choix_dits! {
    pub enum HeuresReparties {
        SurLesJoursOeuvres = "Nb d'heures travaillées/jours œuvrés",
    }
}

regle! {
    /// Le SMIC de la reduction generale, un mois d'absence (`calcul::reduction`).
    pub struct SmicDUnMoisDAbsence {
        pub corrige: AuProrata<Montant>,
    }
}

regle! {
    /// L'essai d'un contrat a duree indeterminee.
    pub struct EssaiDUnCdi {
        pub duree: Duree<EnMois>,
    }
}

regles! {
    /// CE QUI DEPEND DU NOMBRE DE SALARIES, que `contexte::EffectifsParAnnee` compare a l'effectif de la compagnie.
    pub struct SeuilsDEffectif {
        pub franchissement: Franchissement,
        pub contrats_exclus: ContratsExclus,
        pub versement_mobilite: SeuilDEffectif,
        /// La taxe d'apprentissage et la formation, sur la paie d'un apprenti.
        pub paie_d_un_apprenti: SeuilDEffectif,
        pub formation_professionnelle: SeuilDEffectif,
        pub fnal: SeuilDEffectif,
        pub forfait_social: SeuilDEffectif,
        pub comite: ComiteSocialEtEconomique,
        /// La contribution au FNAS de la CCNEAC, qui suit le comite de la compagnie.
        pub fnas_par_comite: SeuilDEffectif,
        pub deduction_des_heures_supplementaires: SeuilDEffectif,
        pub travailleurs_handicapes: SeuilDEffectif,
        pub echeance_de_la_dsn: EcheanceDeLaDsn,
        pub effort_de_construction: SeuilDEffectif,
        /// L'exemption de la CASC-SVP (3090).
        pub hors_de_la_casc: SeuilDEffectif,
    }
}

impl SeuilsDEffectif {
    /// CE SEUIL EST-IL DE CEUX QU'UNE CASE DE LA FICHE DIT (« au moins cinquante salariés »,
    /// `fiche::ChampsEntreprise::cinquante_salaries_et_plus`) ? A partir du premier d'entre eux, l'echeance du 5.
    pub fn que_la_fiche_dit(&self, seuil: Borne<Effectif>) -> bool {
        seuil.nombre() >= self.echeance_de_la_dsn.effectif.nombre()
    }
}

regle! {
    /// Un effectif qu'un texte pose.
    pub struct SeuilDEffectif {
        pub effectif: Borne<Effectif>,
    }
}

regle! {
    /// Les annees civiles consecutives au bout desquelles un seuil est franchi.
    pub struct Franchissement {
        pub annees: Duree<EnMois>,
    }
}

regle! {
    /// Le comite social et economique : l'`effectif` qui l'exige, atteint `pendant` tant de mois, et le `mandat` de ses elus.
    pub struct ComiteSocialEtEconomique {
        pub effectif: Borne<Effectif>,
        pub pendant: Duree<EnMois>,
        pub mandat: Duree<EnMois>,
    }
}

regle! {
    /// Le jour du mois suivant ou la DSN est due : `jour` pour cet effectif, `jour_sinon` pour un autre.
    pub struct EcheanceDeLaDsn {
        pub effectif: Borne<Effectif>,
        pub jour: JourDUnMois,
        pub jour_sinon: JourDUnMois,
    }
}

/// UN SEUIL D'EFFECTIF QUE LE BAREME ET LE BORDEREAU NOMMENT : son nombre est dans les regles, une fois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeuilNomme {
    FormationProfessionnelle,
    Fnal,
}

impl socle::valeur_de_texte::Designation for SeuilNomme {}

impl SeuilNomme {
    /// Sa regle.
    pub fn regle(self, regles: &Regles) -> &SeuilDEffectif {
        match self {
            SeuilNomme::FormationProfessionnelle => &regles.effectifs.formation_professionnelle,
            SeuilNomme::Fnal => &regles.effectifs.fnal,
        }
    }
}

regles! {
    /// L'OBLIGATION D'EMPLOI DES TRAVAILLEURS HANDICAPES (C. trav. L5212-1 et suivants), que `declarations::oeth` calcule ;
    /// l'effectif qui la fait naitre est aux seuils (`SeuilsDEffectif::travailleurs_handicapes`).
    pub struct EmploiDesTravailleursHandicapes {
        /// La part de l'effectif a employer.
        pub obligation: PartDeLEffectif,
        /// Dans l'ordre du texte : la premiere qui retient l'effectif, sinon `montant_au_dela`.
        pub montants: Vec<MontantParManquant>,
        pub montant_au_dela: FoisLeSmic,
        pub sans_action: SansAction,
        /// La deduction par emploi exigeant des conditions d'aptitude particulieres.
        pub aptitude_particuliere: FoisLeSmic,
        pub sous_traitance: LimiteDeLaSousTraitance,
        pub depenses: LimiteDesDepenses,
        pub declaration: MoisDUneDeclaration,
    }
}

regle! {
    /// Une part de l'effectif.
    pub struct PartDeLEffectif {
        pub taux: Taux,
    }
}

regle! {
    /// Tant de fois le SMIC horaire.
    pub struct FoisLeSmic {
        pub fois: Fois,
    }
}

regle! {
    /// Tant de fois le SMIC horaire par beneficiaire manquant, pour cet effectif.
    pub struct MontantParManquant {
        pub effectif: Borne<Effectif>,
        pub fois: Fois,
    }
}

regle! {
    /// Tant de fois le SMIC horaire, a qui n'a rien fait depuis cette duree.
    pub struct SansAction {
        pub depuis: Borne<Duree<EnMois>>,
        pub fois: Fois,
    }
}

regle! {
    /// La part de la contribution que la sous-traitance reduit au plus : `limite` pour qui emploie cette `part` de son
    /// obligation, `limite_sinon` pour un autre.
    pub struct LimiteDeLaSousTraitance {
        pub part: Borne<Taux>,
        pub limite: Taux,
        pub limite_sinon: Taux,
    }
}

regle! {
    /// La part de la contribution que les depenses reduisent au plus.
    pub struct LimiteDesDepenses {
        pub limite: Taux,
    }
}

impl EmploiDesTravailleursHandicapes {
    /// COMBIEN DE FOIS LE SMIC HORAIRE par beneficiaire manquant, selon l'effectif d'assujettissement (D5212-20) ;
    /// `sans_action` : rien n'a ete fait depuis la duree de D5212-21.
    pub fn fois_le_smic(&self, effectif: Effectif, sans_action: bool) -> Fois {
        if sans_action {
            return self.sans_action.fois;
        }
        match self.montants.iter().find(|m| m.effectif.retient(effectif)) {
            Some(m) => m.fois,
            None => self.montant_au_dela.fois,
        }
    }
}

regle! {
    /// Le contrat court, que le prelevement par defaut abat (`natures::contrat_court`).
    pub struct ContratCourt {
        pub duree: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// Jusqu'a quand vaut un taux que la DGFiP a transmis (`pas::fin_de_validite`).
    pub struct TauxDePrelevementTransmis {
        pub jusqu_a_la_fin_du: Rang<EnMois>,
    }
}

regle! {
    /// Le plafond d'un artiste engage peu de jours : tant de fois le plafond horaire par journee de travail (`plafond`).
    pub struct PlafondDUnArtiste {
        pub engagement: Borne<Duree<EnJours>>,
        pub fois_le_plafond_horaire: Fois,
    }
}

regle! {
    /// LA SUITE D'UN CDD : combien de temps apres lui un CDI le continue, quand sa carte ne le dit pas
    /// (`engagement::solde::suite_d_un_cdd`).
    pub struct SuiteDUnCdd {
        pub interruption: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// Le CDD d'usage dont la contribution chomage est majoree (`majoration_chomage`).
    pub struct MajorationDuChomage {
        pub duree: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// Combien de jours avant l'embauche sa declaration peut partir (`echeances::dpae_au_plus_tot`).
    pub struct DeclarationAvantLEmbauche {
        pub au_plus_tot: Duree<EnJours>,
    }
}

regle! {
    /// Combien de jours apres l'embauche un contrat a duree determinee se remet (`echeances::remise_du_contrat`).
    pub struct RemiseDuContrat {
        pub delai: DelaiEnJoursOuvrables,
    }
}

regle! {
    /// L'heure limite du depot d'une DSN, l'avance et le retard que la norme y admet (`declarations::echeance_dsn`).
    pub struct DepotDeLaDsn {
        pub heure_limite: socle::paris::HeureDuJour,
        pub avance: Duree<EnMois>,
        pub retard: Duree<EnMois>,
    }
}

regle! {
    /// La semaine du mois suivant ou se regle au plus tard le salaire d'un artiste de cirque en CDD (`versement`).
    pub struct SalaireDuCirque {
        pub jusqu_a_la_fin_de: Rang<EnJours>,
    }
}

regle! {
    /// La duree d'un emploi continu, que la caisse des conges ne prend plus (`caisse_conges`).
    pub struct CongesALaCaisse {
        pub emploi_continu: Duree<EnMois>,
    }
}

regle! {
    /// Ce que l'indemnite d'un jour a l'etranger perd quand le salarie est loge ou nourri (`missions`).
    pub struct MissionALEtranger {
        pub loge: Taux,
        pub un_repas: Taux,
        pub deux_repas: Taux,
    }
}

regle! {
    /// Combien de fois les heures d'un mois font celles d'une semaine (`natures::heures_par_semaine`).
    pub struct Mensualisation {
        pub semaines_par_mois: FractionPar<Semaines, NombreDeMois>,
    }
}

regles! {
    /// CE QUE LA TAXE SUR LES SALAIRES A DE FIXE D'UNE ANNEE A L'AUTRE (`documents::taxe_sur_les_salaires`) ; ses taux et ses
    /// seuils de l'annee sont au bareme (`forme_bareme::TaxeSurLesSalaires`).
    pub struct TaxeSurLesSalaires {
        pub hors_de_la_taxe: PartSoumiseALaTva,
        pub rapport_reduit: RapportReduit,
        pub decote: DecoteDeLaTaxe,
        pub versements: VersementsDeLaTaxe,
    }
}

regle! {
    /// La part de ses recettes soumise a la TVA qui met une compagnie hors de la taxe.
    pub struct PartSoumiseALaTva {
        pub part: Borne<Taux>,
    }
}

regle! {
    /// Une compagnie presque toute a la TVA est taxee sur moins que la part de ses recettes qui n'y est pas.
    pub struct RapportReduit {
        pub tableau: TableauDuRapport,
    }
}

/// LE TABLEAU QUI REDUIT LE RAPPORT D'ASSUJETTISSEMENT A LA TAXE SUR LES SALAIRES, dans l'ordre : a chaque part des recettes
/// hors de la TVA, la part des salaires que la taxe retient. Son texte ecrit ses deux rangees, chacune d'un trait.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(transparent)]
pub struct TableauDuRapport(Vec<LigneDuRapport>);

/// Une colonne du tableau : la part des recettes hors de la TVA, et la part des salaires retenue.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LigneDuRapport {
    hors_tva: Taux,
    retenue: Taux,
}

impl TableauDuRapport {
    /// La part des salaires que la taxe retient pour ce `rapport` : le tableau va d'unite en unite, il s'y lit donc a
    /// l'unite inferieure, l'arrondi que la notice permet ; passe la derniere colonne, le rapport tel quel (« Pas de réduction »).
    pub fn retenue(&self, rapport: Taux) -> Taux {
        match (self.0.iter().rfind(|l| l.hors_tva <= rapport), self.0.last()) {
            (Some(l), Some(derniere)) if rapport <= derniere.hors_tva => l.retenue,
            _ => rapport,
        }
    }
}

impl socle::valeur_de_texte::ValeurDeTexte for TableauDuRapport {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TableauDuRapport, D::Error> {
        <TableauDuRapport as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let rangee = |part: fn(&LigneDuRapport) -> Taux| {
            let nombres: Vec<String> = self.0.iter().map(|l| socle::texte::virgule(part(l))).collect();
            socle::valeur_de_texte::mots_dits_dans(texte, &nombres.join(" "))
        };
        !self.0.is_empty() && rangee(|l| l.hors_tva) && rangee(|l| l.retenue)
    }
}

regle! {
    /// La decote : cette fraction de ce qui separe la taxe de la limite de l'annee.
    pub struct DecoteDeLaTaxe {
        pub fraction: FractionDeTexte,
    }
}

regle! {
    /// Quand la taxe se verse, selon celle de l'annee d'avant : `annuel`, une fois, avec la declaration due a l'`echeance` ;
    /// `mensuel` ; sinon par trimestre.
    pub struct VersementsDeLaTaxe {
        pub annuel: Borne<Montant>,
        pub echeance: JourDUneAnnee,
        pub mensuel: Borne<Montant>,
    }
}

regle! {
    /// La part des taux du regime general qu'un artiste paie (`Regles::au_tarif_d_un_artiste`).
    pub struct TarifDUnArtiste {
        pub part: Taux,
    }
}

regle! {
    /// Les annees civiles, apres celle de sa creation, ou un etablissement a le taux collectif de son risque
    /// (`bareme::etablissement_neuf`) ; `avant` : la premiere annee que regit un autre texte.
    pub struct EtablissementNeuf {
        pub annees: Duree<EnMois>,
        pub avant: Annee,
    }
}

regles! {
    /// Ce que la DSN d'un seul mois de l'annee porte.
    pub struct DeclarationsDeLAnnee {
        /// Pour l'annee d'avant.
        pub solde_de_la_taxe_d_apprentissage: MoisDUneDeclaration,
        /// Pour l'annee qui finit.
        pub assujettissement_fiscal: MoisDUneDeclaration,
    }
}

regles! {
    /// LES CODES TYPES DE PERSONNEL QUE LE MOTEUR NOMME AU BORDEREAU DE L'URSSAF.
    pub struct CodesDuBordereau {
        pub taxe_d_apprentissage: CodeDuBordereau,
        pub taxe_d_apprentissage_en_alsace_moselle: CodeDuBordereau,
        pub solde_de_la_taxe_d_apprentissage: CodeDuBordereau,
        pub contribution_supplementaire_a_l_apprentissage: CodeDuBordereau,
        pub formation_des_intermittents: CodeDuBordereau,
        pub formation_d_une_petite_entreprise: CodeDuBordereau,
        pub formation_d_une_grande_entreprise: CodeDuBordereau,
        pub contribution_pour_l_emploi_des_handicapes: CodeDuBordereau,
        pub depenses_non_engagees_d_un_accord: CodeDuBordereau,
        pub versement_mobilite: CodeDuBordereau,
        pub versement_mobilite_des_artistes: CodeDuBordereau,
        pub versement_mobilite_additionnel: CodeDuBordereau,
        pub versement_mobilite_additionnel_des_artistes: CodeDuBordereau,
        pub versement_mobilite_regional_et_rural: CodeDuBordereau,
        pub versement_mobilite_regional_et_rural_des_artistes: CodeDuBordereau,
    }
}

impl CodesDuBordereau {
    /// Ceux de la taxe d'apprentissage : hors d'Alsace-Moselle, et en Alsace-Moselle.
    pub fn de_la_taxe_d_apprentissage(&self) -> [CodeCtp; 2] {
        [self.taxe_d_apprentissage.code.clone(), self.taxe_d_apprentissage_en_alsace_moselle.code.clone()]
    }

    /// Est-ce un code de la formation professionnelle ?
    pub fn de_la_formation(&self, code: &CodeCtp) -> bool {
        [&self.formation_des_intermittents, &self.formation_d_une_petite_entreprise, &self.formation_d_une_grande_entreprise].iter().any(|c| c.code == *code)
    }
}

regle! {
    /// UN CODE TYPE DE PERSONNEL, par le libelle que l'Urssaf lui donne.
    pub struct CodeDuBordereau {
        pub code: CodeCtp,
    }
}

regles! {
    /// CE QUE LA DSN DECLARE D'UNE NATIONALITE (S21.G00.30.013) : les listes d'Etats dont elle se deduit.
    pub struct Nationalites {
        pub union_europeenne: ListeDEtats,
        /// Les traites ne s'y appliquent pas, alors que leur pays de rattachement est de l'Union.
        pub hors_des_traites: ListeDEtats,
        pub espace_economique_europeen: ListeDEtats,
    }
}

regle! {
    /// UNE LISTE D'ETATS QU'UN TEXTE NOMME, par leurs codes ISO.
    pub struct ListeDEtats {} designe {
        pub etats: Vec<socle::pays::CodePays>,
    }
}

regle! {
    /// CE QUE LA PLATE-FORME DE LA DSN GARDE AU TELECHARGEMENT : un retour plus vieux ne s'y lit plus.
    pub struct RetoursGardes {
        pub pendant: Duree<EnMois>,
    }
}

regles! {
    /// LES ARRONDIS QUE LA LOI DIT, chacun pour ce qu'elle arrondit ; ceux d'un calcul (la reduction generale, le plafond, une
    /// franchise) sont dans la regle de ce calcul.
    pub struct Arrondis {
        /// Les cotisations et leurs assiettes, a l'Urssaf (CSS L. 133-10).
        pub declares: ArrondiDit,
        /// Ce qui se doit au fisc : le prelevement a la source, la taxe sur les salaires (CGI 1724).
        pub dus_au_fisc: ArrondiDit,
        /// L'effectif d'une annee (CSS R. 130-1).
        pub effectif: ArrondiDit,
        /// Les beneficiaires de l'obligation d'emploi (C. trav. D5212-2).
        pub travailleurs_handicapes_dus: ArrondiDit,
        /// Les limites reduites d'un grand deplacement (`engagement::PalierDAffectation`).
        pub grand_deplacement: ArrondiDit,
        /// La base de conges et le brut d'un certificat des Conges Spectacles.
        pub certificat_conges_spectacles: ArrondiDit,
        /// Les salaires de la liste nominative du CASC-SVP.
        pub liste_du_casc: ArrondiDit,
    }
}

regle! {
    pub struct ArrondiDit {
        pub a: Arrondi,
    }
}

regles! {
    /// UN GRAND DEPLACEMENT SUR UN MEME LIEU DE TRAVAIL (arrete du 4 septembre 2025, art. 5, II) : la limite de ses indemnites
    /// baisse avec les mois (`engagement::PalierDAffectation`).
    pub struct AffectationSurUnLieu {
        pub premiere_baisse: PremiereBaisse,
        pub seconde_baisse: SecondeBaisse,
    }
}

regle! {
    /// La part de la limite gardee `depuis` tant de mois, et jusqu'ou.
    pub struct PremiereBaisse {
        pub part: Taux,
        pub depuis: Borne<Duree<EnMois>>,
        pub jusqu_a: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// La part de la limite gardee `depuis` tant de mois ; apres la fin du dernier, plus aucun forfait.
    pub struct SecondeBaisse {
        pub part: Taux,
        pub depuis: Borne<Duree<EnMois>>,
        pub jusqu_au: Rang<EnMois>,
    }
}

impl AffectationSurUnLieu {
    /// Ses trois textes, pour l'avis qui l'explique.
    pub fn selon(&self) -> crate::avis::Selon {
        crate::avis::Selon::from(&self.premiere_baisse.source).avec(&self.seconde_baisse.source)
    }
}

regle! {
    /// Les mois d'avant la periode de paie ou la loi compte les jours deja indemnises (`engagement::maintien::deja_indemnises`).
    pub struct IndemnitesDejaPercues {
        pub durant: Duree<EnMois>,
    }
}

regle! {
    /// La part de l'abonnement que la compagnie prend en charge obligatoirement (`engagement::abonnement_au_dela`).
    pub struct AbonnementDeTransport {
        pub part: Taux,
    }
}

regle! {
    /// CE QUE L'IMPOT LAISSE DE LA PRISE EN CHARGE FACULTATIVE D'UN ABONNEMENT : cette `part` de son prix, d'une annee a
    /// l'autre comprise (`engagement::abonnement_au_dela`).
    pub struct AbonnementExonere {
        pub part: Taux,
        pub de: Annee,
        pub a: Annee,
    }
}

impl AbonnementExonere {
    /// La part exoneree de l'abonnement d'une paie de cette `annee` : rien hors des annees du texte.
    pub fn de_l_annee(&self, annee: Annee) -> Option<Taux> {
        (self.de..=self.a).contains(&annee).then_some(self.part)
    }
}

regle! {
    /// La part du salaire mensuel que vaut un jour ouvre d'un premier ou d'un dernier mois incomplet (`periodes::part_du_mois`).
    pub struct MoisIncompletDUnArtiste {
        pub par_jour: FractionDeTexte,
    }
}

regles! {
    /// LE MINIMUM D'UN CDDU DE LA 2642 selon la duree du contrat, depuis la semaine de sa grille (`engagement::minima`).
    pub struct CdduAudiovisuel {
        pub grille: HeuresDeLaGrille,
        pub court: CdduCourt,
        pub au_mois: CdduAuMois,
    }
}

regle! {
    /// Les heures de la semaine et de la journee que la grille paie.
    pub struct HeuresDeLaGrille {
        pub semaine: Heures,
        pub journee: Heures,
    }
}

regle! {
    /// La journee d'un `contrat` court : la semaine divisee par `diviseur`.
    pub struct CdduCourt {
        pub contrat: Borne<Duree<EnJours>>,
        pub diviseur: Diviseur<Jours>,
    }
}

regle! {
    /// Le mois d'un `contrat` long : `semaines` fois la semaine, et pas moins que cette part du SMIC.
    pub struct CdduAuMois {
        pub contrat: Borne<Duree<EnMois>>,
        pub semaines: Fois,
        pub part_du_smic: Taux,
    }
}

regle! {
    /// L'engagement d'un artiste a la semaine : la duree de l'engagement, et les cachets d'une semaine de cinq et de six jours.
    pub struct ArtisteALaSemaine {
        pub engagement: Borne<Duree<EnJours>>,
        pub semaine_courte: NonNul<Cachets>,
        pub semaine_longue: NonNul<Cachets>,
    }
}

regle! {
    /// Un echelon de plus a chacun de ces temps passes dans l'entreprise et dans la fonction.
    pub struct EchelonsDAnciennete {
        pub depuis: Vec<Borne<Duree<EnMois>>>,
    }
}

regle! {
    /// L'anciennete qu'il faut pour qu'un ferie chome soit paye (`conges::feries_non_payes`).
    pub struct FerieChome {
        pub anciennete: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// Le temps que l'employeur garde les mentions du registre du personnel, depuis le depart du salarie.
    pub struct ConservationDuRegistre {
        pub pendant: Duree<EnMois>,
    }
}

regle! {
    /// Le temps que l'employeur garde un double des bulletins (L3243-4).
    pub struct ConservationDesBulletins {
        pub pendant: Duree<EnMois>,
    }
}

regle! {
    /// Ce que les remunerations d'un mois font au plus, en SMIC mensuels, pour que l'employeur d'un apprenti ne doive pas la
    /// taxe d'apprentissage (`engagement::taxe_apprentissage`).
    pub struct ExonerationDeLaTaxeDApprentissage {
        pub smic_mensuels: Borne<Fois>,
    }
}

regle! {
    /// La premiere periode d'emploi ou une association a activites non lucratives doit la taxe d'apprentissage. Elle la doit
    /// donc pour l'annee de ce mois, qui se declare due (`apprentissage::taxe_apprentissage_non_due`).
    pub struct TaxeDApprentissageDesAssociations {
        pub depuis: Mois,
    } designe {
        /// Le motif de la table MNATA que dit une telle association.
        pub motif: crate::fiche::MotifNonAssujettissement,
    }
}

regle! {
    /// LES CONTRATS QUE L'EFFECTIF NE COMPTE PAS (`effectif::ContratDansLEffectif`).
    pub struct ContratsExclus {} designe {
        pub dispositifs: Vec<crate::natures::DispositifDePolitiquePublique>,
        pub motifs_de_recours: Vec<crate::natures::MotifDeRecours>,
    }
}

regle! {
    /// La fin d'un contrat qui ne laisse au salarie ni sante ni prevoyance (`engagement::portabilite`).
    pub struct GarantiesMaintenues {} designe {
        pub sauf: Vec<crate::natures::MotifDeRupture>,
    }
}

regle! {
    /// SOUS QUELS TYPES LA DSN DECLARE CE QU'UNE INDEMNITE DE RUPTURE VERSE AU-DELA DU DU : `tout`, et `exoneree`, sa part
    /// exoneree d'impot.
    pub struct IndemniteAuDelaDuDu {} designe {
        pub tout: crate::type_de_prime::TypeDePrime,
        pub exoneree: crate::type_de_prime::TypeDePrime,
    }
}

regles! {
    /// LES LIGNES DU MODELE DU BULLETIN QUI REUNISSENT PLUSIEURS COTISATIONS (`bulletins::RegroupementDeComparaison`).
    pub struct LignesDuBulletin {
        pub autres_charges: LigneDuBulletin,
        /// Celles de l'employeur seul qui sont propres au spectacle : au bulletin, elles vont aux autres charges.
        pub propres_au_spectacle: LigneDuBulletin,
        pub convention: LigneDuBulletin,
        pub apec: LigneDuBulletin,
    }
}

regle! {
    /// Ce qu'une ligne du bulletin reunit.
    pub struct LigneDuBulletin {} designe {
        pub cotisations: Vec<crate::forme_bareme::IdDeCotisation>,
    }
}

regle! {
    /// Le temps que la DGFiP prend pour rendre un taux (`compagnie::amorcage_demande`).
    pub struct ReponseDeLaDgfip {
        pub delai: JoursOuvres,
    }
}

regle! {
    /// Le temps, depuis sa signature, ou le salarie peut denoncer son recu (`documents::fin_de_contrat`).
    pub struct RecuPourSoldeDeToutCompte {
        pub denonce_dans: Duree<EnMois>,
    }
}

regle! {
    /// Le temps, depuis la fin de la periode autorisee, ou l'activite partielle se fait rembourser
    /// (`engagement::activite_partielle`).
    pub struct DemandeDuRemboursement {
        pub dans: Duree<EnMois>,
    }
}

regles! {
    /// CE QUE L'EDITEUR A DECIDE, la ou aucun texte ne fixe rien : chaque valeur cite son point de la page des decisions
    /// (`atelier/reference/decisions-de-l-editeur.md`), comme une regle de la loi cite son article.
    pub struct Decisions {
        pub fiche_archivee: FicheArchivee,
        pub absence_du_lieu: AbsenceDuLieu,
        pub chapitres_d_avance: ChapitresDAvance,
        pub agenda: Agenda,
        pub article_abroge: ArticleAbroge,
        pub arrondi_du_tarif_d_un_artiste: ArrondiDuTarifDUnArtiste,
        pub cout_vise: crate::decisions::CoutVise,
        pub artiste_et_technicien: crate::decisions::ArtisteEtTechnicien,
        pub annee_des_heures: crate::decisions::AnneeDesHeures,
        pub indemnite_a_l_etranger: crate::decisions::IndemniteALEtranger,
        pub personnel_du_spectacle: crate::decisions::PersonnelDuSpectacle,
        pub emplois_du_mois: crate::decisions::EmploisDuMois,
        pub taux_lu_dans_une_dsn: crate::decisions::TauxLuDansUneDsn,
        pub absence_dans_l_anciennete: crate::decisions::AbsenceDansLAnciennete,
        pub mois_commence: crate::decisions::UnMoisCommence,
        pub primes_hors_du_taux_horaire: crate::decisions::PrimesHorsDuTauxHoraire,
    }
}

regle! {
    /// L'arrondi des taux reduits d'un artiste (`Regles::au_tarif_d_un_artiste`).
    pub struct ArrondiDuTarifDUnArtiste {
        pub a: Arrondi,
    }
}

/// UN MONTANT TEL QU'UNE DECLARATION A L'URSSAF L'ECRIT (CSS L. 133-10), ses deux decimales a zero.
pub fn declare(m: Montant) -> R<Montant> {
    Ok(regles()?.arrondis.declares.a.de(m))
}

/// UNE SOMME DUE AU FISC (CGI 1724).
pub fn due_au_fisc(m: Montant) -> R<Montant> {
    Ok(regles()?.arrondis.dus_au_fisc.a.de(m))
}

impl Regles {
    /// UN TAUX DU REGIME GENERAL, TEL QU'UN ARTISTE LE PAIE, ET SES TEXTES : la part que dit l'arrete de 1975, arrondie comme
    /// l'editeur l'a decide. Le seul endroit qui le calcule : le bareme d'un artiste (`forme_bareme::taux`), son versement mobilite
    /// (`bareme::bareme_vm`), son taux AT/MP au bulletin (`bareme::bareme_atmp`) et au bordereau (`bareme::taux_atmp_du_statut`).
    pub fn au_tarif_d_un_artiste(&self, taux: Taux) -> (Taux, [&crate::source::Fondement; 2]) {
        let arrondi = &self.decisions.arrondi_du_tarif_d_un_artiste;
        (arrondi.a.de(self.part_d_un_artiste(taux)), [&self.tarif_d_un_artiste.source, &arrondi.source])
    }

    /// La part d'un artiste sans son arrondi.
    pub(crate) fn part_d_un_artiste(&self, taux: Taux) -> Taux {
        taux * self.tarif_d_un_artiste.part.en_coefficient()
    }
}

regle! {
    /// Ce qu'aucune piece ne nomme depuis ce temps se range parmi les archives (`import::derniere_piece`).
    pub struct FicheArchivee {
        pub apres: Duree<EnMois>,
    }
}

regle! {
    /// L'absence d'un lieu qui y fait repartir le compte de l'affectation (`engagement::affectation`).
    pub struct AbsenceDuLieu {
        pub absence: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// Les mois d'un engagement ecrits d'avance (`engagement::etats`).
    pub struct ChapitresDAvance {
        pub mois: Duree<EnMois>,
    }
}

regle! {
    /// Jusqu'ou va l'agenda des echeances (`routes::rappels`).
    pub struct Agenda {
        pub a_venir: Duree<EnMois>,
    }
}

regle! {
    /// Le temps qu'un article de convention qui n'est plus en vigueur se montre encore (`routes::convention`).
    pub struct ArticleAbroge {
        pub montre: Duree<EnMois>,
    }
}
