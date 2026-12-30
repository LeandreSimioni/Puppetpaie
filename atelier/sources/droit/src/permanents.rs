//! Ce qu'un contrat permanent a de plus : conges, absences, fin de contrat.
//!
//! Le module calcule, il ne decide pas : les nombres vivent dans `permanents-base.json`, avec l'article qui les porte,
//! lu une fois par sa forme (`regles`, la seule lecture : `Regles` et ses types).

use crate::avis::{Raison, Selon};
use crate::dit;
use crate::mois_de_salaire::{par_tranches, Palier, ParAnnee};
use crate::natures::{MotifDeRupture, Nature};
use crate::source::{regle, regles, Fondement};
use socle::anciennetes::Anciennetes;
use socle::date::{Anciennete, Duree, EnJours, EnMois, Jour, Periode};
use socle::fichiers::CheminRelatif;

/// Les regles livrees des contrats permanents, sous `donnees/`.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("permanents-base.json");
use socle::echec::R;
use socle::valeur_de_texte::{Borne, DernieresPaies, Diviseur, DureeCivile, Fois, FractionDeTexte, JourDUneAnnee, MajorationDeSalaire, MontantDUneCase, Mots, MotsDuTexte, Premieres, PriseDEffet, Rang, VautUnMois};
use socle::grandeurs::{Heures, HeuresSupplementaires, Jours, JoursOuvrables, MoisDeSalaire, Montant, NombreDeMois, NonNul, Par, Taux};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

// ------------------------------------------------------------ la forme du fichier

/// Des codes de motif de rupture (DSN S21.G00.62.002) et ce que le texte en dit.
pub type ParMotif = BTreeMap<MotifDeRupture, Raison>;

regles! {
    /// `permanents-base.json`, entier.
    pub struct Regles {
        pub conges_payes: CongesPayes,
        pub indemnite_precarite: Precarite,
        pub preavis: ReglesDuPreavis,
        pub indemnite_licenciement: Licenciement,
        pub indemnites_de_rupture: IndemnitesDeRupture,
        pub regime_des_indemnites_de_rupture: Regime,
        pub rupture_conventionnelle: RuptureConventionnelle,
        pub mise_a_la_retraite: MiseALaRetraite,
        pub depart_a_la_retraite: DepartALaRetraite,
        pub heures_en_plus: HeuresEnPlus,
        pub maintien_de_salaire: Maintien,
        pub indemnites_journalieres: IndemnitesJournalieres,
        pub suspensions: Suspensions,
    }
}

regles! {
    pub struct CongesPayes {
        pub acquisition: AcquisitionDesConges,
        pub equivalence: EquivalenceDUnMois,
        pub arrondi: ArrondiDuConge,
        pub periode_de_reference: PeriodeDeReference,
        pub indemnisation: Indemnisation,
        pub indemnite_compensatrice: IndemniteCompensatriceDeConges,
    }
}

regle! {
    pub struct Fondee {}
}

regle! {
    pub struct AcquisitionDesConges {
        pub jours_par_mois: Par<JoursOuvrables, NombreDeMois>,
        pub maximum_annuel: Borne<JoursOuvrables>,
    }
}

regle! {
    pub struct EquivalenceDUnMois {
        pub un_mois: VautUnMois,
    }
}

regle! {
    pub struct ArrondiDuConge {
        pub vers: socle::arrondi::Arrondi,
    }
}

regle! {
    pub struct PeriodeDeReference {
        pub debut: JourDUneAnnee,
    }
}

regle! {
    pub struct Indemnisation {
        pub part: FractionDeTexte,
    }
}

regle! {
    pub struct IndemniteCompensatriceDeConges {}
    designe {
        /// La rubrique de la ligne que le solde ecrit (`rubriques-base.json`).
        pub rubrique: crate::catalogue::CodeDeRubrique,
    }
}

regles! {
    /// `indemnite_precarite` : L1243-8 a L1243-10.
    pub struct Precarite {
        pub indemnite: IndemniteDePrecarite,
        /// Les natures de contrat (`contrats-base.json`) qui n'y ont pas droit, et pourquoi.
        pub natures_exclues: BTreeMap<crate::natures::NatureDeContrat, Raison>,
        pub motifs_rupture_exclus: ParMotif,
    }
}

regle! {
    pub struct IndemniteDePrecarite {
        pub taux: Taux,
    }
    designe {
        pub rubrique: crate::catalogue::CodeDeRubrique,
    }
}

regles! {
    /// Ce que la loi dit du preavis d'un permanent (la section `preavis` de `permanents-base.json`) : une forme ; le
    /// preavis d'une fin de contrat est `engagement::saisie::Preavis`, sa duree `engagement::solde::DureeDuPreavis`.
    pub struct ReglesDuPreavis {
        pub principe: Fondee,
        pub tranches: Vec<TrancheDePreavis>,
        pub motifs_sans_preavis: ParMotif,
        /// La loi donne un preavis que le moteur ne compte pas, avec le texte (hors d'un CDD, qui a les siens).
        pub motifs_a_dire: ParMotif,
        pub rupture_anticipee_cdd: RuptureAnticipeeCdd,
        pub delai_de_prevenance: RegleDuDelaiDePrevenance,
        pub indemnite_compensatrice: IndemniteCompensatriceDePreavis,
    }
}

regle! {
    pub struct TrancheDePreavis {
        pub anciennete: Option<Anciennetes>,
        pub duree: Duree<EnMois>,
    }
}

pub(crate) fn preavis_atteint(tranches: &[TrancheDePreavis], anciennete: Anciennete) -> Option<&TrancheDePreavis> {
    tranches.iter().rfind(|t| t.anciennete.is_none_or(|a| a.atteintes(anciennete)))
}

regles! {
    pub struct RuptureAnticipeeCdd {
        pub motifs_sans_preavis: ParMotif,
        pub motifs_a_dire: ParMotif,
    }
}

regles! {
    /// `preavis.delai_de_prevenance` : L1221-25.
    pub struct RegleDuDelaiDePrevenance {
        pub indemnite: IndemniteDuDelai,
        pub tranches: Vec<TrancheDeDelai>,
        pub essai_d_un_cdd: EssaiDUnCdd,
    }
}

regle! {
    pub struct IndemniteDuDelai {}
    designe {
        pub motif_rupture: MotifDeRupture,
        pub rubrique: crate::catalogue::CodeDeRubrique,
    }
}

regle! {
    pub struct EssaiDUnCdd {
        pub duree: Borne<Duree<EnJours>>,
    }
}

regle! {
    pub struct TrancheDeDelai {
        pub depuis_jours: Option<Borne<Duree<EnJours>>>,
        pub depuis_mois: Option<Borne<Duree<EnMois>>>,
        pub delai: DureeCivile,
        pub dit: MotsDuTexte,
    }
}

regles! {
    pub struct IndemniteCompensatriceDePreavis {
        pub principe: IndemniteDuPreavis,
        pub motifs_sans_indemnite: ParMotif,
        pub motifs_par_un_autre_article: ParMotif,
        pub motifs_a_trancher: ParMotif,
    }
}

regle! {
    pub struct IndemniteDuPreavis {}
    designe {
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub rubrique_par_motif: BTreeMap<MotifDeRupture, crate::catalogue::CodeDeRubrique>,
    }
}

regles! {
    pub struct Licenciement {
        pub droit: DroitALIndemnite,
        pub tranches: Vec<ParAnnee>,
        pub salaire_de_reference: MoisDeReference,
        pub motifs_sans_indemnite: ParMotif,
    }
}

regle! {
    pub struct DroitALIndemnite {
        pub anciennete: Borne<Duree<EnMois>>,
    }
    designe {
        pub rubrique: crate::catalogue::CodeDeRubrique,
    }
}

regle! {
    pub struct MoisDeReference {
        pub derniers_mois: Duree<EnMois>,
        pub part: FractionDeTexte,
        pub mois_proches: Duree<EnMois>,
    }
}

regles! {
    pub struct IndemnitesDeRupture {
        pub codes: Vec<CodeDIndemnite>,
    }
}

regle! {
    /// Un code du bloc 52 que les controles CCH-21 a CCH-29 lient a des motifs de rupture.
    pub struct CodeDIndemnite {
        pub code: crate::type_de_prime::TypeDePrime,
        pub libelle: MotsDuTexte,
        pub motifs: Vec<MotifDeRupture>,
    }
}

regles! {
    pub struct Regime {
        pub licenciement_sans_csg: Fondee,
        pub licenciement_au_dela_soumise: Fondee,
        pub mise_a_la_retraite: Fondee,
        pub rupture_conventionnelle: Fondee,
        pub rupture_conventionnelle_en_droit_a_la_retraite: Fondee,
        pub impot: LimitesDeLImpot,
        pub impot_mise_a_la_retraite: LimiteEnPlafonds,
        pub csg_sans_l_anciennete: PartQueLaCsgLaisse,
        pub cotisations: LimiteEnPlafonds,
        pub cotisations_au_premier_euro: SeuilEnPlafonds,
    }
}

regle! {
    pub struct LimitesDeLImpot {
        pub part_de_l_indemnite: Taux,
        pub annees_de_brut: Fois,
        pub plafonds: Fois,
    }
}

regle! {
    pub struct LimiteEnPlafonds {
        pub plafonds: Fois,
    }
}

regle! {
    pub struct SeuilEnPlafonds {
        pub plafonds: Borne<Fois>,
    }
}

regle! {
    pub struct PartQueLaCsgLaisse {
        pub part: FractionDeTexte,
    }
}

regles! {
    pub struct RuptureConventionnelle {
        pub indemnite: IndemniteDUneFin,
    }
}

regle! {
    pub struct IndemniteDUneFin {}
    designe {
        pub motif_rupture: MotifDeRupture,
        pub rubrique: crate::catalogue::CodeDeRubrique,
    }
}

regles! {
    pub struct MiseALaRetraite {
        pub indemnite: IndemniteDUneFin,
        pub preavis: Fondee,
        pub age: Fondee,
    }
}

regles! {
    pub struct DepartALaRetraite {
        pub indemnite: IndemniteDUneFin,
        pub paliers: Vec<Palier>,
        pub salaire_de_reference: Fondee,
        pub preavis: Fondee,
    }
}

regles! {
    /// `heures_en_plus` : lu par `heures_en_plus`.
    pub struct HeuresEnPlus {
        pub pause_du_jour: PauseDuJour,
        pub heures_supplementaires: MajorationDesHeuresSupplementaires,
        pub heures_complementaires: HeuresComplementaires,
        pub reduction_salariale: ReductionSalariale,
        pub deduction_patronale: DeductionPatronale,
        pub exoneration_impot: ExonerationImpot,
    }
}

regle! {
    pub struct PauseDuJour {
        pub des: Borne<Heures>,
        pub duree: socle::grandeurs::Minutes,
    }
}

regles! {
    pub struct MajorationDesHeuresSupplementaires {
        pub premieres: PremieresHeuresSupplementaires,
        pub suivantes: HeuresSuivantes,
    }
}

regle! {
    pub struct PremieresHeuresSupplementaires {
        pub heures: Premieres<HeuresSupplementaires>,
        pub majoration: MajorationDeSalaire,
    }
}

regle! {
    pub struct HeuresSuivantes {
        pub majoration: MajorationDeSalaire,
    }
}

#[derive(Debug, Clone)]
pub struct PalierHebdomadaire {
    pub heures: Option<HeuresSupplementaires>,
    pub majoration: crate::fonde::Fonde<MajorationDeSalaire>,
}

impl MajorationDesHeuresSupplementaires {
    pub fn paliers(&self) -> [PalierHebdomadaire; 2] {
        [
            PalierHebdomadaire { heures: Some(self.premieres.heures.nombre()), majoration: crate::fonde::Fonde::de(self.premieres.majoration, &self.premieres.source) },
            PalierHebdomadaire { heures: None, majoration: crate::fonde::Fonde::de(self.suivantes.majoration, &self.suivantes.source) },
        ]
    }
}

regles! {
    pub struct HeuresComplementaires {
        pub sans_accord: PlafondSansAccord,
        /// Au moins un : le dernier vaut au-dela de sa part du contrat.
        pub paliers: socle::forme::AuMoinsUn<PalierComplementaire>,
    }
}

regle! {
    pub struct PlafondSansAccord {
        pub part: FractionDeTexte,
    }
}

regle! {
    pub struct PalierComplementaire {
        pub jusqu_au: FractionDeTexte,
        pub majoration: MajorationDeSalaire,
    }
}

regle! {
    pub struct ReductionSalariale {
        pub taux_maximum: Taux,
    }
}

regles! {
    pub struct DeductionPatronale {
        pub sous_le_seuil: DeductionParHeure,
        pub au_seuil: DeductionParHeure,
    }
}

impl DeductionPatronale {
    pub fn texte(&self) -> Fondement {
        Fondement::de([&self.sous_le_seuil, &self.au_seuil].into_iter().flat_map(|d| d.source.sources().into_iter().chain(d.en_tete.source.sources())).cloned().collect())
    }
}

regle! {
    pub struct DeductionParHeure {
        pub montant: MontantDUneCase,
    } designe {
        pub en_tete: crate::minima::EnTete<socle::grandeurs::HeuresSupplementaires>,
    }
}

regle! {
    pub struct ExonerationImpot {
        pub limite_annuelle: Montant,
    }
}

regles! {
    /// `maintien_de_salaire` : L1226-1, D1226-1 a D1226-8.
    pub struct Maintien {
        pub droit: AncienneteRequise,
        pub carence: CarenceDuMaintien,
        pub tranches: Vec<TrancheDeMaintien>,
        pub majoration: Majoration,
        pub deuil_d_un_enfant: Fondee,
    }
}

regle! {
    pub struct AncienneteRequise {
        pub anciennete: Anciennetes,
    }
}

regle! {
    pub struct CarenceDuMaintien {
        pub jours: Duree<EnJours>,
    }
}

regle! {
    pub struct TrancheDeMaintien {
        pub jours: Duree<EnJours>,
        pub taux: crate::maintien::PartMaintenue,
    }
}

regle! {
    pub struct Majoration {
        pub au_dela_de: Duree<EnMois>,
        pub par_annees: Duree<EnMois>,
        pub jours: Duree<EnJours>,
        pub plafond: Duree<EnJours>,
    }
}

regles! {
    /// `indemnites_journalieres` : lu par `engagement::maintien`.
    pub struct IndemnitesJournalieres {
        pub debut_maladie: DebutDesIndemnites,
        pub majoration_d_un_accident: MajorationDUnAccident,
        pub csg: ContributionDesIndemnites,
        pub csg_deductible: ContributionDesIndemnites,
        pub crds: ContributionDesIndemnites,
        pub pas: PasDesIndemnites,
        pub principe: Principe,
        pub principe_accident: PrincipeAccident,
    }
}

regle! {
    pub struct DebutDesIndemnites {
        pub rang: Rang<EnJours>,
    }
}

regle! {
    pub struct MajorationDUnAccident {
        pub rang: Rang<EnJours>,
        pub part: Taux,
    }
}

regle! {
    pub struct ContributionDesIndemnites {
        pub taux: Taux,
    }
}

regles! {
    /// Ce que le prelevement a la source retient des indemnites subrogees (BOI-IR-PAS-20-10-10).
    pub struct PasDesIndemnites {
        pub maladie: PremiersJoursAuPas,
        pub accident: PartAuPas,
    }
}

regle! {
    pub struct PremiersJoursAuPas {
        pub jours: Duree<EnJours>,
    }
}

regle! {
    pub struct PartAuPas {
        pub part: FractionDeTexte,
    }
}

regles! {
    /// Le montant de principe d'une maladie (R323-4, R323-5).
    pub struct Principe {
        pub salaire_journalier: SalaireJournalierDUneMaladie,
        pub plafond: PlafondEnSmic,
        pub indemnite: PartDuSalaireJournalier,
    }
}

regle! {
    pub struct SalaireJournalierDUneMaladie {
        pub paies: DernieresPaies,
        pub diviseur: Diviseur<Jours>,
    }
}

regle! {
    pub struct PlafondEnSmic {
        pub smic: Fois,
    }
}

regle! {
    pub struct PartDuSalaireJournalier {
        pub part: FractionDeTexte,
    }
}

impl Principe {
    pub fn plafond_du_mois(&self, smic: Par<Montant, Heures>) -> R<Montant> {
        Ok(self.plafond.smic.le_montant(crate::contrat_d_apprentissage::smic_mensuel(smic)?).au_centime())
    }
}

impl IndemnitesJournalieres {
    pub fn nette(&self, brute: Par<Montant, Jours>) -> Par<Montant, Jours> {
        (brute - brute.fois_taux(self.retenue())).au_centime()
    }

    pub fn retenue(&self) -> Taux {
        self.csg.taux + self.crds.taux
    }
}

regles! {
    /// Le montant de principe d'un accident du travail (R433-1 a R433-4).
    pub struct PrincipeAccident {
        pub salaire_journalier: SalaireJournalierDUnAccident,
        pub indemnite: PartDUnAccident,
        pub plafond: PlafondDUnAccident,
        pub taux_forfaitaire: TauxForfaitaire,
    }
}

regle! {
    pub struct SalaireJournalierDUnAccident {
        pub diviseur: Diviseur<Jours>,
    }
}

regle! {
    pub struct PartDUnAccident {
        pub part: Taux,
    }
}

regle! {
    pub struct PlafondDUnAccident {
        pub part_du_plafond_annuel: Taux,
        pub depuis: PriseDEffet,
    }
}

regle! {
    pub struct TauxForfaitaire {
        pub taux: Taux,
    }
}

regles! {
    pub struct Suspensions {
        pub conges: CongesDUneSuspension,
        pub anciennete: AncienneteDUneSuspension,
        pub motifs: Vec<ProprietesDeSuspension>,
    }
}

regle! {
    pub struct CongesDUneSuspension {}
    designe {
        pub acquiert: bool,
    }
}

regle! {
    pub struct AncienneteDUneSuspension {}
    designe {
        pub compte: AncienneteDeSuspension,
    }
}

crate::natures::codes_fermes! {
    /// LE MOTIF DE SUSPENSION D'UN CONTRAT (S21.G00.65.001), la liste entiere de la norme (cahier technique DSN 2026.1,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.65.txt` ; relevee dans `formats-dsn-*-base.json`). 609, 648 et 681
    /// ne sont pas dans la liste 2027 (`formats-dsn-p27v01-base.json`). Ce que chacun emporte (remunere, conges,
    /// anciennete), `permanents-base.json` le dit (`suspensions.motifs`, `ProprietesDeSuspension`).
    MotifDeSuspension, "Motif de suspension", "S21.G00.65.001" {
        InvaliditeCategorie1 = "112",
        InvaliditeCategorie2 = "114",
        InvaliditeCategorie3 = "116",
        CongesPayes = "200",
        CongeDeFormationProfessionnelle = "301",
        CongeDiversNonRemunere = "501",
        ChomageIntemperies = "507",
        Mobilite = "601",
        ChomageSansRupture = "602",
        DetentionProvisoire = "603",
        CongeStatutaire = "605",
        DetachementIeg = "606",
        CongeDePresenceParentale = "607",
        CasaCats = "608",
        Cif = "609" jusqu_a P26V01,
        TransitionProfessionnelle = "610",
        BilanDeCompetences = "611",
        CandidatParlementaireOuElu = "612",
        FormationDeCadresJeunesse = "615",
        FormationMoinsDe25Ans = "617",
        FormationEconomiqueSocialeSyndicale = "618",
        CongeDeMobilite = "620",
        InstancesDEmploiOuDeFormation = "621",
        CongeDeReclassement = "625",
        CongeDeRepresentation = "626",
        SolidariteFamiliale = "627",
        SolidariteInternationale = "628",
        EnseignementOuRecherche = "630",
        MutualisteDeFormation = "631",
        ParentalDEducation = "632",
        AcquisitionDeLaNationalite = "633",
        CatastropheNaturelle = "634",
        CreationOuRepriseDEntreprise = "635",
        EnfantMalade = "636",
        EvenementFamilial = "637",
        ValidationDesAcquis = "638",
        Sabbatique = "639",
        FneTempsPartiel = "642",
        ConversionPriseEnChargeParLEtat = "643",
        ConversionSansPriseEnCharge = "644",
        PreretraiteProgressive = "645",
        PreretraiteDEntreprise = "646",
        ReductionDuTempsDEmploi = "647",
        Asfne = "648" jusqu_a P26V01,
        ProcheAidant = "650",
        MandatParlementaire = "651",
        InaptitudeTemporaireGrossesse = "652",
        MaintienNavigantAeronautique = "653",
        InactiviteNavigantAeronautique = "654",
        FpDetachementAvecPension = "655",
        FpCessationAmiante = "656",
        FpAbsenceConcertee = "657",
        FpCongeSpecial = "658",
        FpInstructionMilitaire = "659",
        FpInstructionMilitaireObligatoire = "660",
        FpOrganisationsDeJeunesse = "661",
        FpSiegerAupresDUneInstance = "662",
        FpMandatsLocaux = "663",
        FpReserveDeSecuriteCivile = "664",
        FpReserveSanitaire = "665",
        FpRecherches = "666",
        FpSapeursPompiersActivitesPrivees = "667",
        FpSapeursPompiersCotise = "668",
        FpSapeursPompiersDifficultes = "669",
        FpReserveCivileDeLaPolice = "670",
        FpExclusionTemporaire = "671",
        FpSuspension = "672",
        FpAbsencesIrregulieres = "673",
        FpDetachementSansPension = "674",
        FpDisponibilite = "675",
        FpDisponibilitePourMaladie = "676",
        DisponibilitePourEleverUnEnfant = "677",
        FpHorsCadres = "678",
        SansSoldeCotise = "680",
        DetachementHorsIeg = "681" jusqu_a P26V01,
        NouveauMotifA = "683",
        NouveauMotifB = "684",
        NouveauMotifC = "685",
        Expatriation = "686",
        NouveauMotifD = "687",
        NouveauMotifE = "688",
        Annulation = "998",
    }
}

socle::noms_fermes! {
    AncienneteDeSuspension, "Ce que la suspension compte dans l'ancienneté" {
        Entiere = "entiere",
        Moitie = "moitie",
        Aucune = "aucune",
    }
}

regle! {
    pub struct ProprietesDeSuspension {
        pub code: MotifDeSuspension,
    }
    designe {
        pub libelle: Mots,
        pub remunere: bool,
        pub acquiert_conges: Option<bool>,
        pub anciennete: Option<AncienneteDeSuspension>,
        pub ne_se_declare_pas: Option<Mots>,
    }
}

impl ProprietesDeSuspension {
    pub fn acquiert(&self) -> R<bool> {
        Ok(match self.acquiert_conges {
            Some(dit) => dit,
            None => regles()?.suspensions.conges.acquiert,
        })
    }

    pub fn compte_dans_l_anciennete(&self) -> R<(AncienneteDeSuspension, Selon)> {
        let generale = &regles()?.suspensions.anciennete;
        Ok(match self.anciennete {
            Some(dit) => (dit, Selon::from(&self.source)),
            None => (generale.compte, Selon::from(&generale.source)),
        })
    }
}

const ILLISIBLE: &str = socle::du_logiciel!("Les règles des contrats permanents livrées avec le logiciel ne se lisent pas.");

/// LA SEULE LECTURE DE `permanents-base.json` : sa forme.
pub fn regles() -> R<Arc<Regles>> {
    static CACHE: OnceLock<Arc<Regles>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/permanents-base.json"), ILLISIBLE, Ok)
}

/// Le motif de suspension `code` (`suspensions.motifs`), s'il existe.
pub fn motif_de_suspension(code: MotifDeSuspension) -> R<Option<ProprietesDeSuspension>> {
    Ok(regles()?.suspensions.motifs.iter().find(|m| m.code == code).cloned())
}

// ------------------------------------------------------------ les aides
/// Le refus d'un motif de rupture que la fiche ne dit pas, quand la regle en a besoin.
fn motif_requis(motif: Option<MotifDeRupture>, pour: &str) -> R<MotifDeRupture> {
    motif.ok_or_else(|| socle::refus!("{} : le motif de la fin du contrat n'est pas dit (case « Motif de la fin »).", pour))
}

/// Ce que `liste` dit de ce motif, s'il y est.
fn dit(liste: &ParMotif, motif: Option<MotifDeRupture>) -> Option<Raison> {
    motif.and_then(|m| liste.get(&m)).cloned()
}

// --------------------------------------------------------------- les conges
/// Les bornes de la periode de reference qui contient `jour` : du 1er juin au 31 mai (`conges_payes.periode_de_reference`).
pub fn periode_de_reference(jour: &Jour) -> R<Periode> {
    let rg = regles()?;
    let r = &rg.conges_payes.periode_de_reference;
    let debut_de = |an: socle::mois::Annee| r.debut.de(an);
    let an = if *jour >= debut_de(jour.annee())? { jour.annee() } else { jour.annee().precedente()? };
    let debut = debut_de(an)?;
    let fin = debut_de(an.suivante()?)?.veille()?;
    Periode::du_au(debut, fin)
}

/// Les jours ouvrables acquis sur une periode de presence : 2,5 par mois,
/// au prorata des jours calendaires de chaque mois traverse.
pub fn jours_acquis(presence: &Periode) -> R<JoursOuvrables> {
    let par_mois = regles()?.conges_payes.acquisition.jours_par_mois;
    let entame = crate::regles::regles()?.decisions.mois_commence.compte;
    let mut total = JoursOuvrables::ZERO;
    for mois in presence.mois() {
        let Some(commun) = presence.croise(&Periode::du_mois(mois)) else { continue };
        total += entame.de(par_mois * NombreDeMois::UN, Jours::du_compte(socle::compte::Compte::de(commun.jours())), Jours::d_un_mois(mois));
    }
    Ok(total)
}

pub fn jours_par_quatre_semaines(service: Duree<EnJours>) -> R<JoursOuvrables> {
    let conges = &regles()?.conges_payes;
    let mois = conges.equivalence.un_mois.mois(service).ok_or_else(|| socle::echec::cle("La période de travail qui vaut un mois est nulle.", "conges_payes.equivalence.un_mois"))?;
    Ok(conges.acquisition.jours_par_mois * mois)
}

/// Trente jours ouvrables au plus.
pub fn plafonner(acquis: JoursOuvrables) -> R<JoursOuvrables> {
    Ok(regles()?.conges_payes.acquisition.maximum_annuel.haut_de_la_tranche(acquis))
}

pub fn duree_du_conge(acquis: JoursOuvrables) -> R<JoursOuvrables> {
    Ok(regles()?.conges_payes.arrondi.vers.de(acquis))
}

/// L'indemnite pour des jours de conges pris (L3141-24) : le dixieme de la remuneration de la periode, au prorata des
/// jours qu'elle a acquis, le maintien, et celui qui gagne.
pub fn indemnite_conges(
    jours_pris: JoursOuvrables,
    remuneration_periode: Montant,
    jours_acquis_periode: JoursOuvrables,
    maintien: Montant,
) -> R<crate::conges::IndemniteDesJours> {
    let part = regles()?.conges_payes.indemnisation.part;
    // Une periode qui n'a acquis aucun jour ne donne rien au dixieme : le zero est le calcul, pas une absence.
    let dixieme = match NonNul::de(jours_acquis_periode).filter(|_| jours_acquis_periode > JoursOuvrables::ZERO) {
        Some(acquis) => (part.de(remuneration_periode).par(acquis) * jours_pris).au_centime(),
        None => Montant::ZERO,
    };
    Ok(crate::conges::la_plus_forte(dixieme, maintien))
}

/// Des jours de conges acquis sur une periode de reference, et la remuneration de cette periode.
#[derive(Debug, Clone, Copy)]
pub struct Acquisition {
    pub jours: JoursOuvrables,
    pub remuneration: Montant,
}

/// L'indemnite de `jours` de conges (L3141-24), chaque jour au dixieme DE LA PERIODE OU IL A ETE ACQUIS : les
/// `report_restant` jours du report d'abord (au dixieme de `report`), puis la periode `en_cours`. Le maintien se
/// compare au TOTAL.
pub fn indemnite_des_jours(
    jours: JoursOuvrables,
    report_restant: JoursOuvrables,
    report: Acquisition,
    en_cours: Acquisition,
    maintien: Montant,
) -> R<crate::conges::IndemniteDesJours> {
    let sur_report = jours.min(report_restant);
    let reste = jours - sur_report;
    let mut dixieme = Montant::ZERO;
    // Le dixieme d'une periode est proportionnel a la duree du conge qu'elle a fait due (L3141-24, I,
    // `code-du-travail/articles-20261110.md`) : des jours pris sur une periode qui n'en a acquis aucun (pris par
    // anticipation) n'y ont rien au dixieme ; le maintien (L3141-24, II) les paie.
    let dixieme_de = |jours: JoursOuvrables, a: Acquisition| -> R<Montant> { Ok(indemnite_conges(jours, a.remuneration, a.jours, Montant::ZERO)?.dixieme) };
    if !sur_report.est_nul() {
        dixieme += dixieme_de(sur_report, report)?;
    }
    if !reste.est_nul() {
        dixieme += dixieme_de(reste, en_cours)?;
    }
    Ok(crate::conges::la_plus_forte(dixieme, maintien))
}
// ------------------------------------------------------- la fin du contrat
/// `None` si l'indemnite de fin de CDD est due, sinon pourquoi elle ne l'est pas.
pub fn precarite_due(nature: &Nature, motif_rupture: Option<MotifDeRupture>) -> R<Option<Raison>> {
    let rg = regles()?;
    let r = &rg.indemnite_precarite;
    if nature.duree_indeterminee {
        return Ok(Some(Raison::de(dit!("un CDI n'en a pas"), &r.indemnite.source).en_detail(crate::detail!("Elle compense la précarité d'un contrat à durée déterminée."))));
    }
    if let Some(raison) = r.natures_exclues.get(&nature.cle) {
        return Ok(Some(raison.clone()));
    }
    Ok(motif_rupture.and_then(|m| r.motifs_rupture_exclus.get(&m)).cloned())
}

/// 10 % de la remuneration totale brute versee pendant le CDD (L1243-8 ; la fiche Employeur ne porte aucun accord de
/// L1243-9).
pub fn indemnite_precarite(remuneration_totale: Montant) -> R<Montant> {
    Ok(remuneration_totale.fois_taux(regles()?.indemnite_precarite.indemnite.taux).au_centime())
}

/// Ce que le texte dit a part du preavis de ce motif : `Some(true)` aucun preavis, `Some(false)` un preavis que le moteur
/// ne compte pas, avec le texte ; `None`, les tranches et `preavis.motifs_sans_preavis`. D'un CDD
/// (`preavis.rupture_anticipee_cdd` : L1243-2), ou de l'apprenti qui rompt un CDI (`preavis.motifs_a_dire` : L6222-18).
fn regle_a_part(cdd: bool, motif_rupture: Option<MotifDeRupture>) -> R<Option<(bool, Raison)>> {
    let rg = regles()?;
    if !cdd {
        return Ok(dit(&rg.preavis.motifs_a_dire, motif_rupture).map(|t| (false, t)));
    }
    let sec = &rg.preavis.rupture_anticipee_cdd;
    let Some(m) = motif_rupture else { return Ok(None) };
    for (liste, sans) in [(&sec.motifs_sans_preavis, true), (&sec.motifs_a_dire, false)] {
        if let Some(t) = liste.get(&m) {
            return Ok(Some((sans, t.clone())));
        }
    }
    Ok(None)
}

/// La duree du preavis, en mois de salaire (ce que paie son indemnite compensatrice), ou `None` quand la loi ne la donne
/// pas (ou que le moteur ne sait pas la compter : `regle_du_preavis`) ; zero : le motif n'en ouvre pas. `cdd` : le
/// contrat est a duree determinee, et ses motifs de rupture anticipee ont leur regle.
pub fn preavis_mois(anciennete: Anciennete, motif_rupture: Option<MotifDeRupture>, cdd: bool) -> R<Option<NombreDeMois>> {
    if let Some((sans, _)) = regle_a_part(cdd, motif_rupture)? {
        return Ok(if sans { Some(NombreDeMois::ZERO) } else { None });
    }
    let rg = regles()?;
    let r = &rg.preavis;
    if dit(&r.motifs_sans_preavis, motif_rupture).is_some() {
        return Ok(Some(NombreDeMois::ZERO));
    }
    Ok(preavis_atteint(&r.tranches, anciennete).map(|t| t.duree.en_nombre()))
}

pub fn anciennete_du_premier_preavis() -> R<Anciennete> {
    match regles()?.preavis.tranches.first().and_then(|t| t.anciennete) {
        Some(a) => Ok(a.debut()),
        None => Err(socle::echec::livree(&BASE, "preavis.tranches")),
    }
}

pub fn textes_du_preavis(motif_rupture: Option<MotifDeRupture>) -> R<Selon> {
    let rg = regles()?;
    let selon = Selon::from(&rg.preavis.principe.source);
    Ok(match rupture(motif_rupture)?.map(|(fin, _)| fin) {
        Some(FinDeCdi::MiseALaRetraite) => selon.avec(&rg.mise_a_la_retraite.preavis.source),
        Some(FinDeCdi::DepartALaRetraite) => selon.avec(&rg.depart_a_la_retraite.preavis.source),
        Some(FinDeCdi::RuptureConventionnelle) | None => selon,
    })
}

/// Le preavis que la loi donne pour ce motif sans que le moteur sache le compter (`motifs_a_dire` : L1243-2, L6222-18).
pub fn regle_du_preavis(motif_rupture: Option<MotifDeRupture>, cdd: bool) -> R<Option<Raison>> {
    Ok(regle_a_part(cdd, motif_rupture)?.filter(|(sans, _)| !sans).map(|(_, t)| t))
}

/// Pourquoi la loi ne donne aucun preavis pour ce motif (`preavis.motifs_sans_preavis`, et pour un CDD
/// `preavis.rupture_anticipee_cdd.motifs_sans_preavis`), quand il est de cette liste.
pub fn raison_sans_preavis(motif_rupture: Option<MotifDeRupture>, cdd: bool) -> R<Option<Raison>> {
    if let Some((sans, t)) = regle_a_part(cdd, motif_rupture)? {
        return Ok(if sans { Some(t) } else { None });
    }
    Ok(dit(&regles()?.preavis.motifs_sans_preavis, motif_rupture))
}

pub fn raison_sans_indemnite(motif_rupture: Option<MotifDeRupture>) -> R<Option<Raison>> {
    Ok(dit(&regles()?.indemnite_licenciement.motifs_sans_indemnite, motif_rupture))
}

/// Ce motif est-il de `preavis.motifs_sans_preavis` (sans la regle d'un CDD) ?
pub fn sans_preavis(motif_rupture: Option<MotifDeRupture>) -> R<bool> {
    let rg = regles()?;
    Ok(motif_rupture.is_some_and(|m| rg.preavis.motifs_sans_preavis.contains_key(&m)))
}

/// Ce que le texte fait du preavis non effectue, pour ce motif (`preavis.indemnite_compensatrice`).
#[derive(Debug, Clone, PartialEq)]
pub enum IndemniteDePreavis {
    /// L1234-5, l'indemnite du salarie licencie : le motif n'est dans aucune des listes.
    Licenciement,
    /// Aucune indemnite (`motifs_sans_indemnite`), avec le texte qui le dit.
    Aucune(Raison),
    /// Une indemnite d'un montant egal, par un autre article (`motifs_par_un_autre_article`).
    AutreArticle(Raison),
    /// Aucun texte depose ne tranche (`motifs_a_trancher`) : le moteur paie l'indemnite (L1234-5), et le dit.
    ATrancher(Raison),
}

/// L'indemnite compensatrice d'un preavis non effectue, selon le motif de rupture. L1234-5 est au chapitre du
/// licenciement d'un CDI ; les autres fins de contrat ont leurs articles (`code-du-travail/articles-20261013.md`,
/// « Le preavis non effectue : ce que chaque fin de contrat en fait »). Un motif sans preavis ne passe pas par ici.
pub fn indemnite_de_preavis(motif_rupture: Option<MotifDeRupture>) -> R<IndemniteDePreavis> {
    let rg = regles()?;
    let ic = &rg.preavis.indemnite_compensatrice;
    let m = motif_requis(motif_rupture, "Le préavis non effectué")?;
    Ok(if let Some(t) = ic.motifs_sans_indemnite.get(&m) {
        IndemniteDePreavis::Aucune(t.clone())
    } else if let Some(t) = ic.motifs_par_un_autre_article.get(&m) {
        IndemniteDePreavis::AutreArticle(t.clone())
    } else if let Some(t) = ic.motifs_a_trancher.get(&m) {
        IndemniteDePreavis::ATrancher(t.clone())
    } else {
        IndemniteDePreavis::Licenciement
    })
}

pub fn rubrique_de_l_indemnite_de_preavis(motif_rupture: Option<MotifDeRupture>) -> R<crate::catalogue::CodeDeRubrique> {
    let rg = regles()?;
    let ic = &rg.preavis.indemnite_compensatrice.principe;
    let m = motif_requis(motif_rupture, "L'indemnité de préavis")?;
    Ok(match ic.rubrique_par_motif.get(&m) {
        Some(propre) => propre.clone(),
        None => ic.rubrique.clone(),
    })
}

// ------------------------------------------------ le delai de prevenance d'une fin d'essai (L1221-25)

/// La section `preavis.delai_de_prevenance` si ce motif est le sien (034 : la fin d'essai a l'initiative de l'employeur),
/// sinon `None` : le 035 (L1221-26) n'ouvre rien au salarie.
pub fn regle_du_delai_de_prevenance(motif_rupture: Option<MotifDeRupture>) -> R<Option<RegleDuDelaiDePrevenance>> {
    let rg = regles()?;
    let s = &rg.preavis.delai_de_prevenance;
    Ok((motif_rupture == Some(s.indemnite.motif_rupture)).then(|| s.clone()))
}

/// Le delai de prevenance que L1221-25 donne a cette presence, et le jour ou il expire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelaiDePrevenance {
    /// Ce que la tranche dit (« quarante-huit heures »).
    pub texte: MotsDuTexte,
    /// Les jours de presence, du premier jour du contrat a la notification, l'un et l'autre compris.
    pub presence_jours: Duree<EnJours>,
    /// Le dernier jour du delai : le salarie l'a recu si le contrat finit ce jour-la ou apres.
    pub expiration: Jour,
}

/// L1221-25 : le delai de prevenance d'une fin d'essai notifiee le `notification` dans un contrat commence le `debut`
/// (`preavis.delai_de_prevenance.tranches`). Le decompte est une lecture, ecrite dans la `note` de la section : la
/// presence va du debut a la notification compris ; le delai court du lendemain de la notification, en jours entiers, ou
/// jusqu'au meme quantieme du mois suivant.
pub fn delai_de_prevenance(debut: &Jour, notification: &Jour) -> R<DelaiDePrevenance> {
    let rg = regles()?;
    let presence_jours = Anciennete::en_jours(debut, notification);
    let presence = Anciennete::entre(debut, notification);
    let tranche = rg
        .preavis
        .delai_de_prevenance
        .tranches
        .iter()
        .rfind(|t| t.depuis_jours.is_none_or(|b| b.retient(presence_jours)) && t.depuis_mois.is_none_or(|b| b.reportee(Anciennete::from).retient(presence)))
        .ok_or_else(|| socle::echec::livree(&BASE, "preavis.delai_de_prevenance"))?;
    Ok(DelaiDePrevenance { texte: tranche.dit.clone(), presence_jours, expiration: tranche.delai.apres(notification)? })
}

/// Le salaire de reference de l'indemnite de licenciement (R1234-4) : la moyenne des douze derniers mois, le tiers des
/// trois derniers, et le plus favorable des deux (`retenu`, par la regle `regle`).
#[derive(Debug, Clone, PartialEq)]
pub struct SalaireDeReference {
    pub moyenne_12_mois: Montant,
    pub tiers_3_mois: Montant,
    pub retenu: Montant,
    /// Laquelle des deux, telle que la phrase la dit.
    pub regle: String,
}

/// Une indemnite legale (licenciement, mise a la retraite) : son montant, si elle est due, et pourquoi elle ne l'est
/// pas ; l'anciennete qui la compte (ses mois complets, R1234-1), quand elle l'est.
#[derive(Debug, Clone, PartialEq)]
pub struct IndemniteLegale {
    pub montant: Montant,
    pub du: bool,
    pub pourquoi: Option<Raison>,
    pub annees: Option<Anciennete>,
}

impl IndemniteLegale {
    fn non_due(pourquoi: Raison) -> IndemniteLegale {
        IndemniteLegale { montant: Montant::ZERO, du: false, pourquoi: Some(pourquoi), annees: None }
    }
}

/// Le plancher legal de l'indemnite de rupture conventionnelle (`None` : la loi n'en donne pas), l'anciennete qui le
/// compte (ses mois complets quand il y en a un), et la phrase qui l'explique.
#[derive(Debug, Clone, PartialEq)]
pub struct PlancherDeLaRupture {
    pub plancher: Option<Montant>,
    pub annees: Anciennete,
    pub pourquoi: Option<Raison>,
}

/// L'indemnite legale de depart a la retraite : son montant, les mois de salaire et le palier (en annees) qui la
/// donnent.
#[derive(Debug, Clone, PartialEq)]
pub struct IndemniteDuDepart {
    pub montant: Montant,
    pub du: bool,
    pub mois: MoisDeSalaire,
    /// L'anciennete du palier atteint.
    pub palier: Option<Anciennete>,
    pub pourquoi: Option<Raison>,
}

pub fn mois_du_salaire_de_reference(fin: socle::mois::Mois, debut_du_service: &Jour, absence: Option<&Jour>) -> R<Vec<socle::mois::Mois>> {
    let avant = match absence.map(Jour::mois_civil) {
        Some(m) if m < fin => m,
        Some(_) | None => fin,
    };
    let mut mois = Vec::new();
    for m in regles()?.indemnite_licenciement.salaire_de_reference.derniers_mois.mois_avant(avant) {
        let m = m?;
        if m < debut_du_service.mois_civil() {
            break;
        }
        mois.push(m);
    }
    // Une absence qui commence le mois du debut du service, ou avant, ne laisse aucun mois avant elle : aucun texte
    // depose ne dit alors quel salaire prendre, et le calcul refuse en le disant.
    if let (Some(debut), true) = (absence, mois.is_empty()) {
        return Err(socle::refus!(
            "Le salaire de référence de l'indemnité se prend sur les mois d'avant l'absence en cours. Elle commence le {}, avant tout mois payé depuis le début du service (le {}) : aucun texte ne dit alors quel salaire prendre.",
            debut.jj_mm_aaaa(),
            debut_du_service.jj_mm_aaaa()
        )
        .selon(&crate::avis::textes()?.salaire_d_avant_une_absence));
    }
    Ok(mois)
}

/// LE BRUT D'UN MOIS DU SALAIRE DE REFERENCE (R1234-4), en deux parts, parce que ses deux formules ne les prennent pas de
/// meme : `ordinaire`, tout ce qui a ete verse ce mois hors des primes annuelles, et `primes_annuelles`, ce que les lignes
/// d'une rubrique de prime ou de gratification de caractere annuel ont verse ce mois (`catalogue::PrimeAnnuelle`, la
/// place de la rubrique dans `rubriques-base.json`). La moyenne des douze derniers mois prend les deux telles quelles ; le
/// tiers des trois derniers ne prend une prime annuelle qu'a due proportion (`salaire_de_reference`). La paie reprise
/// d'un ancien logiciel, telle que l'import la rend au solde, ne garde pas ses lignes : son brut entier est ordinaire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrutDuMoisDeReference {
    pub ordinaire: Montant,
    pub primes_annuelles: Montant,
}

impl BrutDuMoisDeReference {
    /// Tout ce que le mois a verse : ce que la moyenne des douze derniers mois en prend.
    pub fn total(self) -> Montant {
        self.ordinaire + self.primes_annuelles
    }
}

pub fn salaire_de_reference(mois: &[BrutDuMoisDeReference]) -> R<SalaireDeReference> {
    let Some(moyenne) = socle::grandeurs::moyenne(mois.iter().map(|m| m.total())).map(Montant::au_centime) else {
        return Err(socle::refus!(
            "L'indemnité de fin de contrat se calcule sur les bruts des {} derniers mois, et il n'y en a aucun. Faites ou \
             importez les paies de ces mois-là, puis refaites la fin du contrat.",
            regles()?.indemnite_licenciement.salaire_de_reference.derniers_mois.compte()
        )
        .selon(&regles()?.indemnite_licenciement.salaire_de_reference.source));
    };
    // R1234-4, 2° : « le tiers des trois derniers mois », la prime annuelle pour les trois douziemes de l'annee qu'ils
    // couvrent.
    let regle = &regles()?.indemnite_licenciement.salaire_de_reference;
    let trois = &mois[..mois.len().min(regle.mois_proches.compte().combien())];
    let ordinaire: Montant = trois.iter().map(|m| m.ordinaire).sum();
    let primes: Montant = trois.iter().map(|m| m.primes_annuelles).sum();
    let tiers = regle.part.de(ordinaire + regle.mois_proches.part_de_l_annee(primes)).au_centime();
    Ok(SalaireDeReference {
        moyenne_12_mois: moyenne,
        tiers_3_mois: tiers,
        retenu: moyenne.max(tiers),
        regle: match moyenne >= tiers {
            true => format!("la moyenne des {} derniers mois", regle.derniers_mois.compte()),
            false => format!("{} des {} derniers mois", regle.part, regle.mois_proches.compte()),
        },
    })
}

/// L'indemnite legale de licenciement. `reference` lit le salaire de reference (R1234-4) : il n'est lu qu'une fois
/// l'indemnite sue due, car sans paies precedentes il refuse. De meme pour chaque indemnite de fin de CDI.
pub fn indemnite_licenciement(
    anciennete: Anciennete,
    reference: &mut dyn FnMut() -> R<Montant>,
    motif_rupture: Option<MotifDeRupture>,
) -> R<IndemniteLegale> {
    let rg = regles()?;
    let r = &rg.indemnite_licenciement;
    if let Some(e) = dit(&r.motifs_sans_indemnite, motif_rupture) {
        return Ok(IndemniteLegale::non_due(e));
    }
    if !r.droit.ouvert(anciennete) {
        return Ok(IndemniteLegale::non_due(Raison::de(
            dit!("{} mois d'ancienneté, la loi en demande {}", anciennete.mois_complets().mois_dits(), r.droit.anciennete.nombre().compte()),
            &r.droit.source,
        )));
    }
    let (montant, annees) = bareme_licenciement(anciennete, reference()?)?;
    Ok(IndemniteLegale { montant, du: true, pourquoi: None, annees: Some(annees) })
}

/// CE QUE LA CSG LAISSE D'UNE INDEMNITE DE LICENCIEMENT QUE LA LOI NE DOIT PAS : « en l'absence de montant légal ou
/// conventionnel pour le motif concerné, le montant de l'indemnité légale ou conventionnelle de licenciement » (CSS
/// L136-1-1, III, 5°, a, `atelier/reference/sources/code-de-la-securite-sociale/xml/L136-1-1.xml`), donc le bareme sans les
/// motifs qu'il exclut ; sous l'anciennete de L1234-9, « 2/10ème de la rémunération mensuelle » (BOSS, Indemnites de
/// rupture, § 410, `atelier/reference/sources/boss/boss-indemnites-de-rupture-20260601.txt`), le salaire `mensuel` de son
/// contrat : `reference` ne se lit que quand l'anciennete y est, car sans paies precedentes il refuse.
pub fn indemnite_que_la_csg_laisse(anciennete: Anciennete, mensuel: Montant, reference: &mut dyn FnMut() -> R<Montant>) -> R<Montant> {
    let rg = regles()?;
    if !rg.indemnite_licenciement.droit.ouvert(anciennete) {
        return Ok(rg.regime_des_indemnites_de_rupture.csg_sans_l_anciennete.part.de(mensuel).au_centime());
    }
    Ok(bareme_licenciement(anciennete, reference()?)?.0)
}

/// L'INDEMNITE SPECIALE DE LICENCIEMENT de l'inaptitude d'origine professionnelle : « égale au double de l'indemnité
/// prévue par l'article L. 1234-9 » (L1226-14, atelier/reference/sources/code-du-travail/xml/L1226-14.xml), sans la
/// condition d'anciennete de L1234-9 : « l'article L. 122-32-6 ne prévoit aucune condition de durée d'emploi pour l'octroi
/// de ladite indemnité, la référence qui y est faite à l'article L. 122-9 concernant exclusivement le montant »
/// (Cass. soc. 10/11/1988, n° 86-41.100, et 25/05/1994, n° 91-40.442, sur les articles devenus L1226-14 et L1234-9 :
/// atelier/reference/sources/cassation-indemnite-speciale/). `reference` est le salaire de L1226-16.
pub fn indemnite_speciale_licenciement(anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<IndemniteLegale> {
    let (montant, annees) = bareme_licenciement(anciennete, reference()?)?;
    Ok(IndemniteLegale { montant: (montant + montant), du: true, pourquoi: None, annees: Some(annees) })
}

/// Le montant de R1234-2, sans condition ni exclusion : un quart de mois
/// par annee jusqu'a dix ans, un tiers au-dela. Sert au licenciement, a la
/// mise a la retraite et a la rupture conventionnelle.
/// R1234-1 : « En cas d'année incomplète, l'indemnité est calculée proportionnellement au nombre de mois complets » ; le
/// mois entame ne compte pas.
fn bareme_licenciement(anciennete: Anciennete, reference: Montant) -> R<(Montant, Anciennete)> {
    let rg = regles()?;
    let comptee = anciennete.mois_complets();
    Ok(((reference * par_tranches(&rg.indemnite_licenciement.tranches, comptee))?, comptee))
}

impl DroitALIndemnite {
    fn ouvert(&self, anciennete: Anciennete) -> bool {
        self.anciennete.reportee(Anciennete::from).retient(anciennete)
    }
}

// ------------------------------------- les trois autres fins d'un CDI
/// Les trois autres fins d'un CDI, chacune sa section de `permanents-base.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinDeCdi {
    RuptureConventionnelle,
    MiseALaRetraite,
    DepartALaRetraite,
}

impl FinDeCdi {
    /// La cle de sa section (`rupture_conventionnelle`, `mise_a_la_retraite`, `depart_a_la_retraite`).
    pub fn cle(self) -> &'static str {
        match self {
            FinDeCdi::RuptureConventionnelle => "rupture_conventionnelle",
            FinDeCdi::MiseALaRetraite => "mise_a_la_retraite",
            FinDeCdi::DepartALaRetraite => "depart_a_la_retraite",
        }
    }
}

/// La fin d'un CDI que ce motif designe (043 rupture conventionnelle, 038 mise a la retraite, 039 depart a la
/// retraite), et la rubrique de son indemnite.
pub fn rupture(motif_rupture: Option<MotifDeRupture>) -> R<Option<(FinDeCdi, crate::catalogue::CodeDeRubrique)>> {
    let rg = regles()?;
    let Some(m) = motif_rupture else { return Ok(None) };
    let fin = [
        (FinDeCdi::RuptureConventionnelle, &rg.rupture_conventionnelle.indemnite),
        (FinDeCdi::MiseALaRetraite, &rg.mise_a_la_retraite.indemnite),
        (FinDeCdi::DepartALaRetraite, &rg.depart_a_la_retraite.indemnite),
    ]
    .into_iter()
    .find(|(_, i)| i.motif_rupture == m)
    .map(|(fin, i)| (fin, i.rubrique.clone()));
    Ok(fin)
}

/// `None` si ce code d'indemnite peut accompagner ce motif (CCH-21 a
/// CCH-24), sinon pourquoi non.
/// Les listes des controles sont celles de la norme, plus larges que les motifs qu'une nature permet : `motif_rupture` est
/// un code de la norme.
pub fn code_52_permis(code: Option<crate::type_de_prime::TypeDePrime>, motif_rupture: Option<MotifDeRupture>) -> R<Option<Raison>> {
    let Some(code) = code else {
        return Ok(None);
    };
    let rg = regles()?;
    let Some(dit) = rg.indemnites_de_rupture.codes.iter().find(|c| c.code == code) else {
        return Ok(None);
    };
    let Some(motif) = motif_rupture else {
        return Ok(None);
    };
    if dit.motifs.contains(&motif) {
        return Ok(None);
    }
    let raison = Raison::de(dit!("{} ({}) ne va pas avec le motif de rupture {}.", code, dit.libelle, motif), &dit.source);
    Ok(Some(raison.en_detail(crate::detail!("La DSN l'admet avec les motifs {}.", dit.motifs.iter().map(|m| m.code()).collect::<Vec<_>>().join(", ")))))
}

/// L'indemnite de mise a la retraite : le bareme du licenciement, sans ses
/// exclusions de motif.
pub fn indemnite_mise_a_la_retraite(anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<IndemniteLegale> {
    let rg = regles()?;
    let droit = &rg.indemnite_licenciement.droit;
    if !droit.ouvert(anciennete) {
        let raison = Raison::de(
            dit!("{} mois d'ancienneté, la loi en demande {}", anciennete.mois_complets().mois_dits(), droit.anciennete.nombre().compte()),
            Selon::from(&rg.mise_a_la_retraite.indemnite.source).avec(&droit.source),
        );
        return Ok(IndemniteLegale::non_due(raison.en_detail(crate::detail!("La convention collective peut en prévoir une."))));
    }
    let (montant, annees) = bareme_licenciement(anciennete, reference()?)?;
    Ok(IndemniteLegale { montant, du: true, pourquoi: None, annees: Some(annees) })
}

pub fn indemnite_rupture_conventionnelle(anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<PlancherDeLaRupture> {
    let rg = regles()?;
    let licenciement = &rg.indemnite_licenciement;
    if !licenciement.droit.ouvert(anciennete) {
        let texte = &rg.rupture_conventionnelle.indemnite.source;
        let mini = licenciement.droit.anciennete.nombre().compte();
        if anciennete.mois_complets() != Anciennete::ZERO {
            let (plancher, annees) = bareme_licenciement(anciennete, reference()?)?;
            let raison = Raison::de(
                dit!("{} mois d'ancienneté : le minimum se compte au prorata des mois de présence", anciennete.mois_complets().mois_dits()),
                texte,
            )
            .en_detail(crate::detail!(
                "La loi demande {} mois d'ancienneté ; sous ce seuil, l'administration, qui homologue la convention, dit l'indemnité due au prorata : {} de mois de salaire par année, sur les mois de présence.",
                mini,
                licenciement.tranches.iter().take(1).map(|t| t.part_d_un_mois.to_string()).collect::<String>()
            ));
            return Ok(PlancherDeLaRupture { plancher: Some(plancher), annees, pourquoi: Some(raison) });
        }
        let raison = Raison::de(
            dit!("{} mois d'ancienneté, la loi en demande {} pour fixer un minimum", anciennete.mois_complets().mois_dits(), mini),
            texte,
        );
        return Ok(PlancherDeLaRupture { plancher: None, annees: anciennete, pourquoi: Some(raison) });
    }
    let (plancher, annees) = bareme_licenciement(anciennete, reference()?)?;
    Ok(PlancherDeLaRupture { plancher: Some(plancher), annees, pourquoi: None })
}

/// L'indemnite de depart volontaire a la retraite : un PALIER, pas un cumul,
/// et rien sous le premier.
pub fn indemnite_depart_retraite(anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<IndemniteDuDepart> {
    let rg = regles()?;
    let paliers = &rg.depart_a_la_retraite.paliers;
    let Some(premier) = paliers.first() else {
        return Err(socle::echec::livree(&BASE, "depart_a_la_retraite.paliers"));
    };
    let Some(palier) = paliers.iter().rfind(|p| anciennete >= p.debut()) else {
        let raison = Raison::de(dit!("moins de {} ans d'ancienneté", premier.debut().annees_ecrites()), &premier.source);
        return Ok(IndemniteDuDepart { montant: Montant::ZERO, du: false, mois: MoisDeSalaire::ZERO, palier: None, pourquoi: Some(raison) });
    };
    let mois = palier.mois_de_salaire;
    Ok(IndemniteDuDepart {
        montant: (reference()? * mois)?,
        du: true,
        mois,
        palier: Some(palier.debut()),
        pourquoi: None,
    })
}

// -------------------------------------------------- le maintien de salaire
/// Pourquoi le maintien de salaire n'est PAS du, `None` s'il l'est
/// (`nature` absente : seule l'anciennete compte).
pub fn droit_au_maintien(nature: Option<&Nature>, anciennete: Anciennete) -> R<Option<Raison>> {
    let rg = regles()?;
    let section = &rg.maintien_de_salaire;
    if let Some(n) = nature {
        if !n.mensuelle() {
            return Ok(Some(Raison::de(dit!("un {} n'en a pas", n.libelle), Selon::from(&crate::avis::textes()?.maintien_des_intermittents).avec(&crate::avis::textes()?.anciennete_du_maintien))));
        }
    }
    let minimum = section.droit.anciennete;
    if !minimum.atteintes(anciennete) {
        return Ok(Some(Raison::de(
            dit!("{} mois d'ancienneté au premier jour de l'arrêt, la loi en demande {}", anciennete.mois_dits_au_dixieme(), minimum.debut().mois_dits()),
            Selon::from(&section.droit.source).avec(&crate::avis::textes()?.anciennete_du_maintien),
        )));
    }
    Ok(None)
}

/// Sept jours de carence, sauf accident du travail (l'accident de trajet
/// garde la sienne).
pub fn jours_de_carence(accident_du_travail: bool, accident_de_trajet: bool) -> R<Duree<EnJours>> {
    if accident_du_travail && !accident_de_trajet {
        return Ok(Duree::NULLE);
    }
    Ok(regles()?.maintien_de_salaire.carence.jours)
}

/// Les tranches d'indemnisation, allongees par l'anciennete : chacune dure des jours.
pub fn duree_du_maintien(anciennete: Anciennete) -> R<Vec<crate::maintien::Tranche>> {
    let rg = regles()?;
    let r = &rg.maintien_de_salaire;
    let tranches = r.tranches.iter().map(|t| crate::maintien::Tranche { duree: crate::maintien::DureeDUneTranche::Jours(t.jours), taux: t.taux }).collect();
    r.majoration.allonger(tranches, anciennete)
}

impl Majoration {
    pub fn allonger(&self, tranches: Vec<crate::maintien::Tranche>, anciennete: Anciennete) -> R<Vec<crate::maintien::Tranche>> {
        use crate::maintien::DureeDUneTranche;
        let au_dela = anciennete.ans_revolus().au_dela_de(self.au_dela_de.into());
        let bonus = self.jours.fois(au_dela.fois_entieres(self.par_annees.into())?);
        Ok(tranches
            .into_iter()
            .map(|mut t| {
                if let DureeDUneTranche::Jours(j) = t.duree {
                    t.duree = DureeDUneTranche::Jours(j.plus(bonus).min(self.plafond));
                }
                t
            })
            .collect())
    }
}

/// UN FAIT DE LA FIN QU'UN MOTIF APPELLE (`faits_de_rupture`) : chacun ouvre sa case de la carte, de meme nom
/// (`engagement::carte::FaitQuiOuvre::DuMotif`).
///
/// Fait de la fin qu'un motif appelle : notification, engagement du licenciement, signature de la convention,
/// transaction, droit à la retraite, préavis non effectué, précarité due, salaire reconstitué, congé parental à temps
/// partiel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FaitDeRupture {
    NotificationRupture,
    EngagementLicenciement,
    SignatureConvention,
    Transaction,
    EnDroitALaRetraite,
    PreavisNonEffectue,
    PrecariteDue,
    SalaireReconstitue,
    CongeParentalPartiel,
}

/// LES FAITS DE LA FIN QU'UN MOTIF APPELLE, et eux seuls (« si compagnie simple, interface simple ») : les cases de la
/// carte (`FaitDeRupture`) que la carte ouvre pour ce motif, qu'elle garde (une case que le motif n'a pas se vide :
/// `engagement::carte::Changements::appliquer`) et que le calcul juge. Sans motif dit (`None`), ce sont ceux du motif
/// par defaut de la nature (`Nature::motif_rupture_par_defaut` : un CDD a son terme, 031) ; une nature sans motif par
/// defaut (le CDI) n'en a aucun.
pub fn faits_de_rupture(n: &Nature, motif: Option<MotifDeRupture>) -> R<Vec<FaitDeRupture>> {
    use FaitDeRupture as F;
    use MotifDeRupture::*;
    let Some(m) = motif.or_else(|| n.motif_rupture_par_defaut()) else { return Ok(Vec::new()) };
    let sans_notification = matches!(m, FinDeCdd | RuptureConventionnelle | DecesDeLEmployeur | ForceMajeure | CommunAccord);
    let licenciement = matches!(
        m,
        LicenciementEconomique | LicenciementAutreMotif | LicenciementFauteGrave | LicenciementFauteLourde | InaptitudeNonProfessionnelle | InaptitudeProfessionnelle | RuptureAnticipeeFauteGrave | RuptureAnticipeeFauteLourde
    );
    let mut faits = Vec::new();
    // La rupture conventionnelle : le fait change l'impot de son indemnite (CGI 80 duodecies 6°).
    let sec = rupture(Some(m))?;
    if sec.is_some_and(|(fin, _)| fin == FinDeCdi::RuptureConventionnelle) {
        faits.push(F::EnDroitALaRetraite);
    }
    // Un contrat a duree indeterminee dont le motif ouvre un preavis, et dont le preavis non effectue se paie : pas
    // celui que le texte n'indemnise pas (`preavis.indemnite_compensatrice.motifs_sans_indemnite` : 059, 039, 091).
    let sans_indemnite = matches!(indemnite_de_preavis(Some(m))?, IndemniteDePreavis::Aucune(_));
    if n.duree_indeterminee && !sans_indemnite && !sans_preavis(Some(m))? {
        faits.push(F::PreavisNonEffectue);
    }
    // Un CDD dont l'indemnite de fin de contrat est due.
    if !n.duree_indeterminee && precarite_due(n, Some(m))?.is_none() {
        faits.push(F::PrecariteDue);
    }
    // LES DATES ET LA TRANSACTION SELON LE MOTIF : une rupture decidee par l'un des deux se NOTIFIE ; un licenciement
    // s'ENGAGE par la convocation a l'entretien prealable ; une rupture conventionnelle se date par la SIGNATURE de la
    // convention ; la TRANSACTION suit un litige. Et toujours quand le signalement l'exige (CCH-12 de S21.G00.62.003,
    // `preavis::notification_exigee`) : la force majeure (083) est de la liste ci-dessus, et sa date de notification est
    // pourtant obligatoire dans un FCTU.
    if !sans_notification || crate::preavis::notification_exigee(m)? {
        faits.push(F::NotificationRupture);
    }
    if licenciement {
        faits.push(F::EngagementLicenciement);
    }
    if m == RuptureConventionnelle {
        faits.push(F::SignatureConvention);
    }
    if licenciement || matches!(m, MiseALaRetraite | PriseDActe) {
        faits.push(F::Transaction);
    }
    // L1226-16 : l'indemnite speciale d'une inaptitude d'origine professionnelle se calcule sur le salaire « qui aurait ete
    // percu » ; seule la compagnie le connait (le moteur le propose : `engagement::solde::salaire_reconstitue_propose`).
    if m == InaptitudeProfessionnelle {
        faits.push(F::SalaireReconstitue);
    }
    // Un licenciement qui ouvre l'indemnite de L1234-9 sur le salaire de R1234-4 : un salarie en conge parental a temps
    // partiel la prend sur sa remuneration a temps complet (CJUE 08/05/2019 C-486/18 ; Cass. soc. 18/03/2020
    // n° 16-27.825, atelier/reference/sources/salaire-de-reference-suspension/). La DSN ne le declare pas (un temps
    // partiel n'est pas une suspension) : seule la compagnie le sait, et le dit par sa date.
    if n.duree_indeterminee && matches!(m, LicenciementEconomique | LicenciementAutreMotif | InaptitudeNonProfessionnelle) {
        faits.push(F::CongeParentalPartiel);
    }
    Ok(faits)
}
