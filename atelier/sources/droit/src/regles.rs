//! LES REGLES QUE LA LOI CHIFFRE ET QU'AUCUNE AUTRE DONNEE NE PORTE (`regles-base.json`) : chaque valeur avec le texte qui
//! la dit (`source::regle!`). Le calcul prend la valeur, l'avis qui l'explique prend la `source` de la meme regle.

use std::sync::{Arc, OnceLock};

use crate::source::{regle, Fondement};
use socle::echec::R;
use socle::date::{Duree, EnJours, EnMois, JoursOuvrables};
use socle::grandeurs::{Coefficient, Effectif, Heures, Taux};
use socle::mois::{JourDUnMois, MoisDeLAnnee};
use socle::valeur_de_texte::{Borne, Rang};

/// `regles-base.json`, entier.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regles {
    pub contribution_supplementaire_a_l_apprentissage: ContributionSupplementaire,
    pub duree_maximale_du_travail: DureeMaximaleDuTravail,
    pub periode_d_essai: PeriodeDEssai,
    pub effectifs: SeuilsDEffectif,
    pub emploi_des_travailleurs_handicapes: EmploiDesTravailleursHandicapes,
    pub contrat_court: ContratCourt,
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
}

/// LA SEULE LECTURE DE `regles-base.json` : sa forme.
pub fn regles() -> R<Arc<Regles>> {
    static CACHE: OnceLock<Arc<Regles>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/regles-base.json"), socle::du_logiciel!("Les règles de la loi livrées avec le logiciel ne se lisent pas."), Ok)
}

/// La contribution supplementaire a l'apprentissage (C. trav. L6242-1), que `declarations::csa` calcule.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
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
    /// Le mois dont la DSN porte la declaration de l'annee d'avant.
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

/// LES DUREES MAXIMALES DU TRAVAIL (C. trav. L3121-18 a L3121-24), que `engagement::duree` compare aux heures saisies.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DureeMaximaleDuTravail {
    pub journee: HeuresAuPlus,
    /// La journee qu'une convention ou un accord ne peut pas depasser.
    pub journee_convenue: HeuresAuPlus,
    pub semaine: HeuresAuPlus,
    pub moyenne: MoyenneAuPlus,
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

/// LA PERIODE D'ESSAI D'UN CONTRAT, au plus (C. trav. L1242-10 et L1221-19 ; 3090, art. 7.4), que `essai` calcule.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeriodeDEssai {
    pub cdd: EssaiDUnCdd,
    pub ouvriers_et_employes: EssaiDUnCdi,
    pub maitrise_et_techniciens: EssaiDUnCdi,
    pub cadres: EssaiDUnCdi,
    /// Un artiste interprete de la 3090, en CDI.
    pub artistes_3090: EssaiDUnCdi,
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
    /// L'essai d'un contrat a duree indeterminee.
    pub struct EssaiDUnCdi {
        pub duree: Duree<EnMois>,
    }
}

/// CE QUI DEPEND DU NOMBRE DE SALARIES, que `contexte::EffectifsParAnnee` compare a l'effectif de la compagnie.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeuilsDEffectif {
    pub franchissement: Franchissement,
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

impl SeuilNomme {
    /// Sa regle.
    pub fn regle(self, regles: &Regles) -> &SeuilDEffectif {
        match self {
            SeuilNomme::FormationProfessionnelle => &regles.effectifs.formation_professionnelle,
            SeuilNomme::Fnal => &regles.effectifs.fnal,
        }
    }
}

/// L'OBLIGATION D'EMPLOI DES TRAVAILLEURS HANDICAPES (C. trav. L5212-1 et suivants), que `declarations::oeth` calcule ;
/// l'effectif qui la fait naitre est aux seuils (`SeuilsDEffectif::travailleurs_handicapes`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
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

regle! {
    /// Une part de l'effectif.
    pub struct PartDeLEffectif {
        pub taux: Taux,
    }
}

regle! {
    /// Tant de fois le SMIC horaire.
    pub struct FoisLeSmic {
        pub fois: Coefficient,
    }
}

regle! {
    /// Tant de fois le SMIC horaire par beneficiaire manquant, pour cet effectif.
    pub struct MontantParManquant {
        pub effectif: Borne<Effectif>,
        pub fois: Coefficient,
    }
}

regle! {
    /// Tant de fois le SMIC horaire, a qui n'a rien fait depuis cette duree.
    pub struct SansAction {
        pub depuis: Borne<Duree<EnMois>>,
        pub fois: Coefficient,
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
    pub fn fois_le_smic(&self, effectif: Effectif, sans_action: bool) -> Coefficient {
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
        pub fois_le_plafond_horaire: Coefficient,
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
        pub delai: JoursOuvrables,
    }
}

regle! {
    /// L'avance et le retard que la norme admet au depot d'une DSN (`declarations::echeance_dsn`).
    pub struct DepotDeLaDsn {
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
    /// Les semaines que font les mois d'une annee payee au mois (`natures::heures_par_semaine`).
    pub struct Mensualisation {
        pub semaines: usize,
        pub mois: usize,
    }
}
