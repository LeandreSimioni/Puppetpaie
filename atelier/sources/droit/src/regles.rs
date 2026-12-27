//! LES REGLES QUE LA LOI CHIFFRE ET QU'AUCUNE AUTRE DONNEE NE PORTE (`regles-base.json`) : chaque valeur avec le texte qui
//! la dit (`source::regle!`). Le calcul prend la valeur, l'avis qui l'explique prend la `source` de la meme regle.

use std::sync::{Arc, OnceLock};

use crate::source::{regle, Fondement};
use socle::echec::R;
use socle::date::{Duree, EnJours, EnMois, JoursOuvrables, JoursOuvres};
use socle::grandeurs::{Cachets, Coefficient, Effectif, Heures, HeuresParUnite, Montant, Services, Taux};
use socle::mois::{Annee, JourDUnMois, MoisDeLAnnee};
use socle::valeur_de_texte::{Borne, FractionDeTexte, JourDUneAnnee, Rang};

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
    pub taxe_sur_les_salaires: TaxeSurLesSalaires,
    pub tarif_d_un_artiste: TarifDUnArtiste,
    pub etablissement_neuf: EtablissementNeuf,
    pub affectation_sur_un_lieu: AffectationSurUnLieu,
    pub portabilite: Portabilite,
    pub indemnites_deja_percues: IndemnitesDejaPercues,
    pub abonnement_de_transport: AbonnementDeTransport,
    pub formule_de_la_reduction: FormulesDeLaReduction,
    pub droits_au_chomage: DroitsAuChomage,
    /// CCNEAC, X.3.
    pub mois_incomplet_d_un_artiste_1285: MoisIncompletDUnArtiste,
    /// CCN 3090, annexe 4.
    pub cachet_de_repetition_3090: CachetDeRepetition,
    /// CCN 2642, IV.2.
    pub cddu_audiovisuel_2642: CdduAudiovisuel,
    /// CCN 3097, titre III.
    pub artiste_a_la_semaine_3097: ArtisteALaSemaine,
    /// CCN 3090, la grille administrative.
    pub echelons_3090: EchelonsDAnciennete,
    pub ferie_chome: FerieChome,
    pub exoneration_de_la_taxe_d_apprentissage: ExonerationDeLaTaxeDApprentissage,
    pub reponse_de_la_dgfip: ReponseDeLaDgfip,
    pub decisions: Decisions,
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
    /// Combien de fois les heures d'un mois font celles d'une semaine (`natures::heures_par_semaine`).
    pub struct Mensualisation {
        pub semaines_par_mois: FractionDeTexte,
    }
}

/// CE QUE LA TAXE SUR LES SALAIRES A DE FIXE D'UNE ANNEE A L'AUTRE (`documents::taxe_sur_les_salaires`) ; ses taux et ses
/// seuils de l'annee sont au bareme (`forme_bareme::TaxeSurLesSalaires`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxeSurLesSalaires {
    pub hors_de_la_taxe: PartSoumiseALaTva,
    pub decote: DecoteDeLaTaxe,
    pub versements: VersementsDeLaTaxe,
}

regle! {
    /// La part de ses recettes soumise a la TVA qui met une compagnie hors de la taxe.
    pub struct PartSoumiseALaTva {
        pub part: Borne<Taux>,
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
    /// La part des taux du regime general qu'un artiste paie (`bareme::taux_atmp_du_statut`, `bareme::bareme_vm`).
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

/// UN GRAND DEPLACEMENT SUR UN MEME LIEU DE TRAVAIL (arrete du 4 septembre 2025, art. 5, II) : la limite de ses indemnites
/// baisse avec les mois (`engagement::PalierDAffectation`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AffectationSurUnLieu {
    pub premiere_baisse: PremiereBaisse,
    pub seconde_baisse: SecondeBaisse,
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
    /// La duree du maintien des garanties apres le contrat, au plus (`engagement::portabilite`).
    pub struct Portabilite {
        pub duree: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// Les mois d'avant l'arret ou se comptent les jours deja indemnises (`engagement::maintien::deja_indemnises`).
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

/// CE QUE LES DEUX FORMULES DE LA REDUCTION GENERALE ONT DE FIXE (`reduction::reduction_generale`) ; leurs parametres de
/// l'annee sont au bareme.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormulesDeLaReduction {
    /// Jusqu'a 2025.
    pub par_t: DiviseurDeT,
    /// Depuis 2026.
    pub par_tdelta: FractionDuCrochet,
}

regle! {
    /// Le diviseur du parametre T.
    pub struct DiviseurDeT {
        pub diviseur: Coefficient,
    }
}

regle! {
    /// Ce que la formule prend du crochet.
    pub struct FractionDuCrochet {
        pub fraction: FractionDeTexte,
    }
}

/// CE QUE LES ANNEXES VIII ET X FIXENT des droits d'un intermittent, hors de l'allocation (`allocation::Allocation`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DroitsAuChomage {
    pub date_anniversaire: DateAnniversaire,
    pub enseignement: AgeDeLEnseignement,
}

regle! {
    /// De la fin du contrat qui ouvre les droits a leur date anniversaire.
    pub struct DateAnniversaire {
        pub apres: Duree<EnMois>,
    }
}

regle! {
    /// L'age d'ou les heures d'enseignement ont leur plafond haut (`cumul::plafond_enseignement`).
    pub struct AgeDeLEnseignement {
        pub age: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// La part du salaire mensuel que vaut un jour ouvre d'un premier ou d'un dernier mois incomplet (`periodes::part_du_mois`).
    pub struct MoisIncompletDUnArtiste {
        pub par_jour: FractionDeTexte,
    }
}

regle! {
    /// Ce qu'un cachet de repetition paie : les services d'une meme journee, au plus.
    pub struct CachetDeRepetition {
        pub services_par_jour: Services,
    }
}

/// LE MINIMUM D'UN CDDU DE LA 2642 selon la duree du contrat, depuis la semaine de sa grille (`engagement::minima`).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CdduAudiovisuel {
    pub grille: HeuresDeLaGrille,
    pub court: CdduCourt,
    pub au_mois: CdduAuMois,
}

regle! {
    /// Les heures de la semaine et de la journee que la grille paie.
    pub struct HeuresDeLaGrille {
        pub semaine: HeuresParUnite,
        pub journee: HeuresParUnite,
    }
}

regle! {
    /// La journee d'un `contrat` court : la semaine divisee par `diviseur`.
    pub struct CdduCourt {
        pub contrat: Borne<Duree<EnJours>>,
        pub diviseur: Coefficient,
    }
}

regle! {
    /// Le mois d'un `contrat` long : `semaines` fois la semaine, et pas moins que cette part du SMIC.
    pub struct CdduAuMois {
        pub contrat: Borne<Duree<EnMois>>,
        pub semaines: Coefficient,
        pub part_du_smic: Taux,
    }
}

regle! {
    /// L'engagement d'un artiste a la semaine : la duree de l'engagement, et les cachets d'une semaine de cinq et de six jours.
    pub struct ArtisteALaSemaine {
        pub engagement: Borne<Duree<EnJours>>,
        pub semaine_courte: Cachets,
        pub semaine_longue: Cachets,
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
    /// Ce que les remunerations d'un mois font au plus, en SMIC mensuels, pour que l'employeur d'un apprenti ne doive pas la
    /// taxe d'apprentissage (`engagement::taxe_apprentissage`).
    pub struct ExonerationDeLaTaxeDApprentissage {
        pub smic_mensuels: Borne<Coefficient>,
    }
}

regle! {
    /// Le temps que la DGFiP prend pour rendre un taux (`compagnie::amorcage_demande`).
    pub struct ReponseDeLaDgfip {
        pub delai: JoursOuvres,
    }
}

/// CE QUE L'EDITEUR A DECIDE, la ou aucun texte ne fixe rien : chaque valeur cite son point de la page des decisions
/// (`atelier/docs/DEDUCTIONS.md`), comme une regle de la loi cite son article.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decisions {
    pub fiche_archivee: FicheArchivee,
    pub absence_du_lieu: AbsenceDuLieu,
    pub chapitres_d_avance: ChapitresDAvance,
    pub agenda: Agenda,
    pub article_abroge: ArticleAbroge,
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
