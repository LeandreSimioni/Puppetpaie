//! Ce qu'un contrat permanent a de plus : conges, absences, fin de contrat.
//!
//! Le module calcule, il ne decide pas : les nombres vivent dans `permanents-base.json`, avec l'article qui les porte,
//! lu une fois par sa forme (`regles`, la seule lecture : `Regles` et ses types).

use crate::avis::{texte_de, Raison, Selon};
use crate::dit;
use crate::natures::{MotifDeRupture, Nature};
use crate::source::Fondement;
use serde::Deserialize;
use socle::date::{Anciennete, Duree, EnJours, EnMois, Jour, Periode};
use socle::fichiers::CheminRelatif;

/// Les regles livrees des contrats permanents, sous `donnees/`.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("permanents-base.json");
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Jours, MoisDeSalaire, Montant, MontantUnitaire, Taux};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

// ------------------------------------------------------------ la forme du fichier

/// Un objet du fichier et ses notes (`quoi`, `note`, `source`) : elles ne se lisent pas au calcul.
macro_rules! forme {
    ($(#[$m:meta])* pub struct $nom:ident { $($corps:tt)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $nom {
            $($corps)*
            pub quoi: Option<String>,
            pub note: Option<String>,
            pub source: Option<Fondement>,
        }
    };
}

/// Des codes de motif de rupture (DSN S21.G00.62.002) et ce que le texte en dit.
pub type ParMotif = BTreeMap<MotifDeRupture, Raison>;

forme! {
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

forme! {
    /// Le code d'indemnite du bloc S21.G00.52 qu'une section declare.
    pub struct CodeDsn {
        pub code: crate::type_de_prime::TypeDePrime,
    }
}

forme! {
    pub struct CongesPayes {
        pub acquisition: AcquisitionDesConges,
        pub periode_de_reference: PeriodeDeReference,
        pub indemnisation: Indemnisation,
        pub indemnite_compensatrice: IndemniteCompensatriceDeConges,
    }
}

forme! {
    /// Ce qui n'a pas de valeur a soi : le texte qui fonde ce que le moteur fait (`source`), et ce qu'il en dit.
    pub struct Fondee {}
}

forme! {
    pub struct AcquisitionDesConges {
        pub jours_par_mois: Jours,
        pub maximum_annuel: Jours,
        pub arrondi: ArrondiDuConge,
    }
}

/// Vers ou s'arrondit une duree de conge qui n'est pas un nombre entier de jours (L3141-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersArrondi {
    EntierSuperieur,
}

forme! {
    /// `conges_payes.acquisition.arrondi` : L3141-7.
    pub struct ArrondiDuConge {
        pub vers: VersArrondi,
    }
}

forme! {
    /// Son premier jour, chaque annee : son mois de l'annee, et le numero du jour dans ce mois (R3141-4 : le 1er juin).
    pub struct PeriodeDeReference {
        pub debut_mois: socle::mois::MoisDeLAnnee,
        pub debut_jour: u32,
    }
}

forme! {
    pub struct Indemnisation {
        pub dixieme: Coefficient,
    }
}

forme! {
    pub struct IndemniteCompensatriceDeConges {
        /// La rubrique de la ligne que le solde ecrit (`rubriques-base.json`).
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub dsn_bloc52: CodeDsn,
    }
}

forme! {
    /// `indemnite_precarite` : L1243-8 a L1243-10.
    pub struct Precarite {
        pub taux: socle::grandeurs::Coefficient,
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub dsn_bloc52: CodeDsn,
        /// Les natures de contrat (`contrats-base.json`) qui n'y ont pas droit, et pourquoi.
        pub natures_exclues: BTreeMap<crate::natures::NatureDeContrat, Raison>,
        pub motifs_rupture_exclus: ParMotif,
    }
}

forme! {
    /// Ce que la loi dit du preavis d'un permanent (la section `preavis` de `permanents-base.json`) : une forme ; le
    /// preavis d'une fin de contrat est `engagement::saisie::Preavis`, sa duree `engagement::solde::DureeDuPreavis`.
    pub struct ReglesDuPreavis {
        pub tranches: Vec<TrancheDePreavis>,
        pub motifs_sans_preavis: ParMotif,
        /// La loi donne un preavis que le moteur ne compte pas, avec le texte (hors d'un CDD, qui a les siens).
        pub motifs_a_dire: ParMotif,
        pub rupture_anticipee_cdd: RuptureAnticipeeCdd,
        pub delai_de_prevenance: RegleDuDelaiDePrevenance,
        pub indemnite_compensatrice: IndemniteCompensatriceDePreavis,
    }
}

forme! {
    /// Une tranche d'anciennete (en mois, `max` exclu ; `None` : sans borne) et son preavis, en mois de salaire (`None` :
    /// la loi n'en donne pas).
    pub struct TrancheDePreavis {
        pub anciennete_mois_min: Anciennete,
        #[serde(deserialize_with = "socle::date::Anciennete::en_mois_opt")]
        pub anciennete_mois_max: Option<Anciennete>,
        pub mois: Option<Coefficient>,
    }
}

forme! {
    pub struct RuptureAnticipeeCdd {
        pub motifs_sans_preavis: ParMotif,
        pub motifs_a_dire: ParMotif,
    }
}

forme! {
    /// `preavis.delai_de_prevenance` : L1221-25.
    pub struct RegleDuDelaiDePrevenance {
        pub motif_rupture: MotifDeRupture,
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub dsn_bloc52: CodeDsn,
        pub tranches: Vec<TrancheDeDelai>,
        #[serde(deserialize_with = "socle::date::Duree::en_jours")]
        pub cdd_essai_minimum_jours: socle::date::Duree<socle::date::EnJours>,
    }
}

/// Une tranche de presence et son delai : la presence en jours (strictement moins) ou en mois (au plus), aucune pour la
/// derniere ; le delai en jours ou en mois.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrancheDeDelai {
    #[serde(default, deserialize_with = "Duree::en_jours_opt")]
    pub presence_moins_de_jours: Option<Duree<EnJours>>,
    #[serde(default, deserialize_with = "socle::date::Anciennete::en_mois_entiers_opt")]
    pub presence_jusqu_a_mois: Option<Anciennete>,
    #[serde(default, deserialize_with = "Duree::en_jours_opt")]
    pub delai_jours: Option<Duree<EnJours>>,
    #[serde(default, deserialize_with = "Duree::en_mois_opt")]
    pub delai_mois: Option<Duree<EnMois>>,
    pub texte: String,
}

forme! {
    pub struct IndemniteCompensatriceDePreavis {
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub rubrique_par_motif: BTreeMap<MotifDeRupture, crate::catalogue::CodeDeRubrique>,
        pub motifs_sans_indemnite: ParMotif,
        pub motifs_par_un_autre_article: ParMotif,
        pub motifs_a_trancher: ParMotif,
    }
}

forme! {
    pub struct Licenciement {
        pub anciennete_minimale_mois: Anciennete,
        pub taux: Vec<TauxDeLicenciement>,
        pub salaire_de_reference: Fondee,
        pub motifs_sans_indemnite: ParMotif,
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub dsn_bloc52: CodeDsn,
    }
}

forme! {
    /// Une fraction de mois de salaire par annee d'anciennete, jusqu'a `jusqu_a_annees` (`None` : au-dela).
    pub struct TauxDeLicenciement {
        #[serde(deserialize_with = "Anciennete::en_annees_opt")]
        pub jusqu_a_annees: Option<Anciennete>,
        pub fraction_de_mois: Coefficient,
    }
}

forme! {
    pub struct IndemnitesDeRupture {
        pub codes: BTreeMap<crate::type_de_prime::TypeDePrime, CodeDIndemnite>,
    }
}

forme! {
    /// Un code du bloc 52 que les controles CCH-21 a CCH-29 lient a des motifs de rupture.
    pub struct CodeDIndemnite {
        pub libelle: String,
        pub controle: String,
        pub motifs: Vec<MotifDeRupture>,
    }
}

forme! {
    pub struct Regime {
        pub par_indemnite: BTreeMap<String, RegimeDUneIndemnite>,
        pub plafonds: Plafonds,
    }
}

forme! {
    /// Ce qu'une indemnite supporte, que sa rubrique (`rubriques-base.json`) porte a l'identique.
    pub struct RegimeDUneIndemnite {
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub imposable: bool,
        pub soumis: bool,
    }
}

forme! {
    /// Les plafonds de L242-1 II 7°, en plafonds annuels de la Securite sociale : ce que les cotisations exonerent au plus, et
    /// l'indemnite au-dela de laquelle elles la prennent entiere ; et l'exoneration d'impot (CGI 80 duodecies, 1, 3°, 4° et
    /// 6°, a) : la part de l'indemnite, le nombre de fois le brut de l'annee civile d'avant, et leur plus, en plafonds (six ; cinq pour
    /// une mise a la retraite, 4°).
    pub struct Plafonds {
        pub impot_part_de_l_indemnite: Coefficient,
        pub impot_annees_de_brut: Coefficient,
        /// La part d'un mois de salaire que la CSG laisse a qui n'a pas l'anciennete de l'indemnite (BOSS, § 410).
        pub csg_sans_l_anciennete: Coefficient,
        pub impot_exoneration_pass: Coefficient,
        pub impot_exoneration_pass_mise_a_la_retraite: Coefficient,
        pub cotisations_exoneration_pass: Coefficient,
        pub cotisations_au_premier_euro_pass: Coefficient,
    }
}

forme! {
    pub struct RuptureConventionnelle {
        pub motif_rupture: MotifDeRupture,
        pub dsn_bloc52: CodeDsn,
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub indemnite: PlancherDeRupture,
        pub preavis: Fondee,
        pub calendrier: Fondee,
    }
}

forme! {
    /// Le plancher de l'indemnite de rupture conventionnelle : celle de L1234-9 ; sous son anciennete minimale, au prorata
    /// des mois de presence quand `prorata_sous_l_anciennete_minimale` (la circulaire DGT 2009-4, 5.3).
    pub struct PlancherDeRupture {
        pub prorata_sous_l_anciennete_minimale: bool,
    }
}

forme! {
    pub struct MiseALaRetraite {
        pub motif_rupture: MotifDeRupture,
        pub dsn_bloc52: CodeDsn,
        pub dsn_bloc52_conventionnelle: CodeDsn,
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub indemnite: Fondee,
        pub preavis: Fondee,
        pub age: Fondee,
    }
}

forme! {
    pub struct DepartALaRetraite {
        pub motif_rupture: MotifDeRupture,
        pub dsn_bloc52: CodeDsn,
        pub dsn_bloc52_conventionnelle: CodeDsn,
        pub rubrique: crate::catalogue::CodeDeRubrique,
        pub indemnite: IndemniteDeDepart,
        pub preavis: Fondee,
    }
}

forme! {
    pub struct IndemniteDeDepart {
        pub taux: Vec<PalierDeDepart>,
        pub salaire_de_reference: Fondee,
    }
}

forme! {
    /// D1237-1 : un forfait de mois de salaire a partir d'une anciennete.
    pub struct PalierDeDepart {
        #[serde(deserialize_with = "Anciennete::en_annees")]
        pub anciennete_annees: Anciennete,
        pub mois_de_salaire: MoisDeSalaire,
    }
}

forme! {
    /// `heures_en_plus` : lu par `heures_en_plus`.
    pub struct HeuresEnPlus {
        pub heures_supplementaires: HeuresSupplementaires,
        pub heures_complementaires: HeuresComplementaires,
        pub reduction_salariale: ReductionSalariale,
        pub deduction_patronale: DeductionPatronale,
        pub exoneration_impot: ExonerationImpot,
    }
}

forme! {
    /// LES HEURES SUPPLEMENTAIRES DE LA LOI : celles de la semaine au-dela de la duree legale (L3121-27 : trente-cinq
    /// heures ; L3121-28 : « Toute heure accomplie au delà de la durée légale hebdomadaire [...] est une heure
    /// supplémentaire »), majorees en deux paliers, les huit premieres heures puis les suivantes (L3121-36).
    pub struct HeuresSupplementaires {
        pub duree_legale_hebdomadaire: Heures,
        pub paliers_hebdomadaires: (PalierHebdomadaire, PalierHebdomadaire),
    }
}

/// Des heures de la semaine (`None` : les suivantes) a une majoration.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PalierHebdomadaire {
    pub heures: Option<Heures>,
    pub majoration: Taux,
}

/// Une part des heures prevues au contrat (L3123-28, L3123-29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartDuContrat {
    Dixieme,
    Tiers,
}

impl PartDuContrat {
    /// La part, en mots (« dixième », « tiers »).
    pub fn en_mots(self) -> &'static str {
        match self {
            PartDuContrat::Dixieme => "dixième",
            PartDuContrat::Tiers => "tiers",
        }
    }

    /// Les heures de cette part d'un contrat de `contrat` heures.
    pub fn de(self, contrat: Heures) -> Heures {
        match self {
            PartDuContrat::Dixieme => contrat.reparties_sur(10),
            PartDuContrat::Tiers => contrat.reparties_sur(3),
        }
    }
}

forme! {
    pub struct HeuresComplementaires {
        pub plafond_sans_accord: PartDuContrat,
        /// Au moins un : le dernier vaut au-dela de sa part du contrat.
        pub paliers: socle::forme::AuMoinsUn<PalierComplementaire>,
    }
}

/// Les heures complementaires jusqu'a une part du contrat, a une majoration.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PalierComplementaire {
    pub jusqu_au: PartDuContrat,
    pub majoration: Taux,
}

forme! {
    pub struct ReductionSalariale {
        pub taux_maximum: Taux,
    }
}

forme! {
    /// Par heure supplementaire.
    pub struct DeductionPatronale {
        pub moins_de_20_salaries: MontantUnitaire,
        pub au_moins_20_salaries: MontantUnitaire,
    }
}

forme! {
    pub struct ExonerationImpot {
        pub limite_annuelle: Montant,
    }
}

forme! {
    /// `maintien_de_salaire` : L1226-1, D1226-1 a D1226-8.
    pub struct Maintien {
        #[serde(deserialize_with = "socle::date::Anciennete::en_mois_entiers")]
        pub anciennete_mois_minimum: Anciennete,
        #[serde(deserialize_with = "Duree::en_jours")]
        pub carence_jours: Duree<EnJours>,
        pub tranches: Vec<TrancheDeMaintien>,
        pub majoration: Majoration,
    }
}

forme! {
    pub struct TrancheDeMaintien {
        #[serde(deserialize_with = "Duree::en_jours")]
        pub jours: Duree<EnJours>,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub taux: Taux,
    }
}

forme! {
    /// D1226-2 : `jours` de plus par `par_annees` d'anciennete au-dela de la premiere, chaque tranche au plus `plafond_jours`.
    pub struct Majoration {
        #[serde(deserialize_with = "Anciennete::en_annees_entieres")]
        pub par_annees: Anciennete,
        #[serde(deserialize_with = "Duree::en_jours")]
        pub jours: Duree<EnJours>,
        #[serde(deserialize_with = "Duree::en_jours")]
        pub plafond_jours: Duree<EnJours>,
    }
}

forme! {
    /// `indemnites_journalieres` : lu par `engagement::maintien`.
    pub struct IndemnitesJournalieres {
        /// Le rang du premier jour indemnise d'une maladie (R323-1 : « le quatrième jour »), compte du premier jour de
        /// l'arret, celui-ci compris.
        #[serde(deserialize_with = "Duree::en_jours")]
        pub debut_maladie: Duree<EnJours>,
        /// Le rang du jour ou l'indemnite d'un accident se majore (R433-3 : « à partir du vingt-neuvième jour »), compte
        /// de meme.
        #[serde(deserialize_with = "Duree::en_jours")]
        pub majoree_des_le_jour: Duree<EnJours>,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub csg_deductible: Taux,
        pub pas: PasDesIndemnites,
        pub principe: Principe,
        pub principe_accident: PrincipeAccident,
    }
}

forme! {
    /// Ce que le prelevement a la source retient des indemnites subrogees (BOI-IR-PAS-20-10-10).
    pub struct PasDesIndemnites {
        /// Une maladie : celles des `maladie_jours` premiers jours de l'arret, de date a date.
        #[serde(deserialize_with = "Duree::en_jours")]
        pub maladie_jours: Duree<EnJours>,
        /// Un accident du travail ou une maladie professionnelle : ce pourcentage de leur montant.
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub accident: Taux,
    }
}

forme! {
    /// Le montant de principe d'une maladie (R323-4, R323-5).
    pub struct Principe {
        pub mois: usize,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub diviseur: Jours,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub fraction: Coefficient,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub plafond_smic: Coefficient,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub heures_du_mois: Heures,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub csg: Taux,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub crds: Taux,
    }
}

impl Principe {
    /// Ce qu'un mois de paies compte au plus : `plafond_smic` SMIC, au SMIC horaire `smic`, sur la duree legale (R323-4,
    /// al. 5).
    pub fn plafond_du_mois(&self, smic: MontantUnitaire) -> Montant {
        ((self.heures_du_mois * smic) * self.plafond_smic).au_centime()
    }
}

/// UNE INDEMNITE BRUTE, nette de la CSG et de la CRDS des revenus de remplacement (L136-8, II, 1°, b ; ordonnance n° 96-50,
/// art. 19).
pub fn net_de_csg_crds(brute: MontantUnitaire, csg: Taux, crds: Taux) -> MontantUnitaire {
    (brute - brute.fois_taux(csg + crds)).au_centime()
}

forme! {
    /// Le taux forfaitaire qui rend un salaire net (R331-5, al. 2 ; arrete du 28 mars 2013) : le gain journalier net d'un
    /// accident du travail et le gain journalier d'une maternite le lisent.
    pub struct TauxForfaitaire {
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub taux: Taux,
    }
}

forme! {
    /// Le montant de principe d'un accident du travail (R433-1 a R433-4).
    pub struct PrincipeAccident {
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub diviseur: Jours,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub fraction: Coefficient,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub fraction_majoree: Coefficient,
        /// Le pourcentage du plafond annuel de la Securite sociale que le salaire journalier prend au plus (R433-2).
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub plafond_pass: Taux,
        pub plafond_depuis: Jour,
        pub taux_forfaitaire: TauxForfaitaire,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub csg: Taux,
        #[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")]
        pub crds: Taux,
    }
}

forme! {
    pub struct Suspensions {
        pub motifs: Vec<ProprietesDeSuspension>,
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

/// Comment une suspension compte dans l'anciennete (L1225-54 : pour moitie).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AncienneteDeSuspension {
    Moitie,
}

forme! {
    /// Ce qu'un motif du bloc S21.G00.65 (S21.G00.65.001) emporte.
    pub struct ProprietesDeSuspension {
        pub code: MotifDeSuspension,
        pub libelle: String,
        pub remunere: bool,
        pub acquiert_conges: bool,
        pub anciennete: Option<AncienneteDeSuspension>,
        /// Pourquoi ce motif ne se declare pas (le 200, les conges payes), quand il ne se declare pas.
        pub ne_se_declare_pas: Option<String>,
    }
}

impl ProprietesDeSuspension {
    /// Le texte qui fonde ce que le motif dit (`source`) : « article : « citation » », vide sans source.
    pub fn texte(&self) -> String {
        self.source
            .iter()
            .flat_map(|f| f.sources())
            .map(|s| {
                let ou = match s.nom_du_passage() {
                    Some(nom) => nom,
                    None => s.texte.nom(),
                };
                format!("{} : « {} »", ou, s.citation)
            })
            .collect::<Vec<_>>()
            .join(" ; ")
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
    let debut_de = |an: socle::mois::Annee| an.mois(r.debut_mois).jour_exige(r.debut_jour);
    let an = if *jour >= debut_de(jour.annee())? { jour.annee() } else { jour.annee().precedente()? };
    let debut = debut_de(an)?;
    let fin = debut_de(an.suivante()?)?.avant(Duree::jours(1))?;
    Periode::du_au(debut, fin)
}

/// Les jours ouvrables acquis sur une periode de presence : 2,5 par mois,
/// au prorata des jours calendaires de chaque mois traverse.
pub fn jours_acquis(presence: &Periode) -> R<Jours> {
    let par_mois = regles()?.conges_payes.acquisition.jours_par_mois;
    let mut total = Jours::ZERO;
    for mois in presence.mois() {
        let du_mois = Periode::du_mois(mois);
        let Some(commun) = presence.croise(&du_mois) else { continue };
        total += par_mois.fois(commun.jours().count()).reparties_sur(du_mois.jours().count());
    }
    Ok(total)
}

/// Trente jours ouvrables au plus.
pub fn plafonner(acquis: Jours) -> R<Jours> {
    Ok(acquis.min(regles()?.conges_payes.acquisition.maximum_annuel))
}

/// LA DUREE DU CONGE qu'une periode de reference a acquise, quand elle se clot (L3141-7 : un nombre de jours qui n'est
/// pas entier « est porté au nombre entier immédiatement supérieur ») : `acquis`, deja plafonne, arrondi
/// (`conges_payes.acquisition.arrondi`).
pub fn duree_du_conge(acquis: Jours) -> R<Jours> {
    Ok(match regles()?.conges_payes.acquisition.arrondi.vers {
        VersArrondi::EntierSuperieur => acquis.a_l_entier_superieur(),
    })
}

/// L'indemnite pour des jours de conges pris (L3141-24) : le dixieme de la remuneration de la periode, au prorata des
/// jours qu'elle a acquis, le maintien, et celui qui gagne.
pub fn indemnite_conges(
    jours_pris: Jours,
    remuneration_periode: Montant,
    jours_acquis_periode: Jours,
    maintien: Montant,
) -> R<crate::conges::IndemniteDesJours> {
    let taux = regles()?.conges_payes.indemnisation.dixieme;
    // Une periode qui n'a acquis aucun jour ne donne rien au dixieme : le zero est le calcul, pas une absence.
    let dixieme = if jours_acquis_periode > Jours::ZERO {
        (remuneration_periode * taux).prorata(jours_pris, jours_acquis_periode).au_centime()
    } else {
        Montant::ZERO
    };
    Ok(crate::conges::la_plus_forte(dixieme, maintien))
}


/// Des jours de conges acquis sur une periode de reference, et la remuneration de cette periode.
#[derive(Debug, Clone, Copy)]
pub struct Acquisition {
    pub jours: Jours,
    pub remuneration: Montant,
}

/// L'indemnite de `jours` de conges (L3141-24), chaque jour au dixieme DE LA PERIODE OU IL A ETE ACQUIS : les
/// `report_restant` jours du report d'abord (au dixieme de `report`), puis la periode `en_cours`. Le maintien se
/// compare au TOTAL.
pub fn indemnite_des_jours(
    jours: Jours,
    report_restant: Jours,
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
    let dixieme_de = |jours: Jours, a: Acquisition| -> R<Montant> { Ok(indemnite_conges(jours, a.remuneration, a.jours, Montant::ZERO)?.dixieme) };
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
        let texte = texte_de(&r.source, &BASE, "indemnite_precarite")?;
        return Ok(Some(Raison::de(dit!("un CDI n'en a pas"), texte).en_detail(crate::detail!("Elle compense la précarité d'un contrat à durée déterminée."))));
    }
    if let Some(raison) = r.natures_exclues.get(&nature.cle) {
        return Ok(Some(raison.clone()));
    }
    Ok(motif_rupture.and_then(|m| r.motifs_rupture_exclus.get(&m)).cloned())
}

/// 10 % de la remuneration totale brute versee pendant le CDD (L1243-8 ; la fiche Employeur ne porte aucun accord de
/// L1243-9).
pub fn indemnite_precarite(remuneration_totale: Montant) -> R<Montant> {
    Ok((remuneration_totale * regles()?.indemnite_precarite.taux).au_centime())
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
pub fn preavis_mois(anciennete: Anciennete, motif_rupture: Option<MotifDeRupture>, cdd: bool) -> R<Option<Coefficient>> {
    if let Some((sans, _)) = regle_a_part(cdd, motif_rupture)? {
        return Ok(if sans { Some(Coefficient::ZERO) } else { None });
    }
    let rg = regles()?;
    let r = &rg.preavis;
    if dit(&r.motifs_sans_preavis, motif_rupture).is_some() {
        return Ok(Some(Coefficient::ZERO));
    }
    for t in &r.tranches {
        if anciennete >= t.anciennete_mois_min && t.anciennete_mois_max.is_none_or(|h| anciennete < h) {
            return Ok(t.mois);
        }
    }
    Ok(None)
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

/// La rubrique de la ligne qui paie le preavis non effectue, selon le motif : `preavis.indemnite_compensatrice.rubrique`
/// (`indemnite_preavis`, DSN 52 « 023 »), sauf le motif qui a la sienne (`rubrique_par_motif` : le 092, L1226-14,
/// `indemnite_preavis_inaptitude`, DSN 52 « 032 », cahier technique 2026.1 p. 253, `norme-dsn/texte/bloc-S21.G00.52.txt`).
/// Le code du bloc 52 est celui de la rubrique : il suit le motif comme l'indemnite.
pub fn rubrique_de_l_indemnite_de_preavis(motif_rupture: Option<MotifDeRupture>) -> R<crate::catalogue::CodeDeRubrique> {
    let rg = regles()?;
    let ic = &rg.preavis.indemnite_compensatrice;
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
    Ok((motif_rupture == Some(s.motif_rupture)).then(|| s.clone()))
}

/// Le delai de prevenance que L1221-25 donne a cette presence, et le jour ou il expire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelaiDePrevenance {
    /// Ce que la tranche dit (« quarante-huit heures »).
    pub texte: String,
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
        .find(|t| match (t.presence_moins_de_jours, t.presence_jusqu_a_mois) {
            (Some(j), _) => presence_jours < j,
            (None, Some(m)) => presence <= m,
            (None, None) => true,
        })
        .ok_or_else(|| socle::echec::livree(&BASE, "preavis.delai_de_prevenance"))?;
    let expiration = match (tranche.delai_jours, tranche.delai_mois) {
        (Some(d), _) => notification.apres(d)?,
        (None, Some(d)) => notification.apres(d)?,
        (None, None) => return Err(socle::fichiers::absent("delai_jours")),
    };
    Ok(DelaiDePrevenance { texte: tranche.texte.clone(), presence_jours, expiration })
}

/// Le salaire de reference de l'indemnite de licenciement (R1234-4) : la moyenne des douze derniers mois, le tiers des
/// trois derniers, et le plus favorable des deux (`retenu`, par la regle `regle`).
#[derive(Debug, Clone, PartialEq)]
pub struct SalaireDeReference {
    pub moyenne_12_mois: Montant,
    pub tiers_3_mois: Montant,
    pub retenu: Montant,
    /// Laquelle des deux, telle que la phrase la dit.
    pub regle: &'static str,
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

/// LES MOIS DU SALAIRE DE REFERENCE (R1234-4 : « la moyenne mensuelle des douze derniers mois précédant le
/// licenciement, ou lorsque la durée de service du salarié est inférieure à douze mois, la moyenne mensuelle de la
/// rémunération de l'ensemble des mois précédant le licenciement » ; « le tiers des trois derniers mois »), du plus
/// recent au plus ancien : les douze mois civils, au plus, qui precedent le mois `fin` de la rupture, sans remonter
/// avant le mois du `debut_du_service`.
///
/// Quand le salarie est en arret pour sa sante a la rupture, les mois sont ceux qui precedent le mois ou cet arret
/// commence (`absence`, le premier jour de l'arret, ou du temps partiel therapeutique et de l'arret qui l'a
/// precede) : « le salaire de référence [...] est, selon la formule la plus avantageuse pour le salarié, celui des douze
/// ou des trois derniers mois précédant l'arrêt de travail pour maladie » (Cass. soc. 23/05/2017, n° 15-22.223, au visa
/// de L1132-1, l'etat de sante ; `atelier/reference/sources/salaire-de-reference-suspension/
/// cass-soc-20170523-15-22223-JURITEXT000034813531.xml`) ; « celle des douze ou des trois derniers mois précédant le
/// temps partiel thérapeutique et l'arrêt de travail pour maladie l'ayant, le cas échéant, précédé » (Cass. soc.
/// 12/06/2024, n° 23-13.975, `cass-soc-20240612-23-13975-JURITEXT000049733698.xml` ; et 05/03/2025, n° 23-20.172,
/// `cass-soc-20250305-23-20172-JURITEXT000051311721.xml`). INFERENCE : le mois ou l'arret commence n'est pas un des
/// mois « précédant l'arrêt » (il en porte une part) ; et l'arret d'un accident ou d'une maladie professionnelle suit
/// la meme regle, son fondement etant le meme (L1132-1, l'etat de sante).
///
/// Ces arrets jugent l'indemnite de licenciement. La rupture conventionnelle (L1237-13 : « ne peut pas être inférieur à
/// celui de l'indemnité prévue à l'article L. 1234-9 ») et la mise a la retraite (L1237-7 : « au moins égale à
/// l'indemnité de licenciement prévue à l'article L. 1234-9 », `atelier/reference/sources/code-du-travail/xml/`)
/// renvoient a cette indemnite-la : leur plancher se calcule comme elle, arret compris (lecture du renvoi). Le depart a
/// la retraite a son propre texte, sans renvoi (D1237-2 : « des douze derniers mois précédant le départ à la
/// retraite ») : aucun texte depose ne lui etend la regle, il prend ses mois a la lettre (`absence` vide).
///
/// LE CONGE PARENTAL D'EDUCATION A TEMPS PLEIN en cours a la rupture (la suspension 632) deplace les mois de meme, avant
/// son premier jour : aucun texte depose ne le tranche (recherche du 03/12/2026, `salaire-de-reference-suspension/
/// LISEZ-MOI.md`, « Ce qu'aucun texte trouvé ne dit ») ; la clause 2, point 6, de l'accord-cadre maintient les droits
/// acquis pendant le conge (CJUE 08/05/2019, C-486/18), et R1234-4 a la lettre donnerait une indemnite presque nulle a
/// qui est licencie pendant son conge. L'editeur a choisi le salaire d'avant le conge, celui que les arrets ci-dessus
/// prennent pour un arret de sante (Leandre, 21/12/2026 : « Salaire d'avant le congé »).
///
/// LES AUTRES SUSPENSIONS SANS SALAIRE (conge sans solde, sabbatique, mise a pied, greve) ne deplacent rien : aucun texte
/// depose n'etend ces arrets a une suspension sans lien avec la sante (meme recherche). Le texte est donc celui de
/// R1234-4 a la lettre : leurs mois sont parmi « les douze derniers mois », et comptent pour ce qu'ils ont verse, zero
/// s'ils n'ont rien verse (`salaire_de_reference`).
pub fn mois_du_salaire_de_reference(fin: socle::mois::Mois, debut_du_service: &Jour, absence: Option<&Jour>) -> R<Vec<socle::mois::Mois>> {
    let avant = match absence.map(Jour::mois_civil) {
        Some(m) if m < fin => m,
        Some(_) | None => fin,
    };
    let mut mois = Vec::new();
    for i in 1..=12 {
        let m = avant.avant(Duree::mois(i))?;
        if m < debut_du_service.mois_civil() {
            break;
        }
        mois.push(m);
    }
    // Une absence qui commence le mois du debut du service, ou avant, ne laisse aucun mois avant elle : aucun texte
    // depose ne dit alors quel salaire prendre, et le calcul refuse en le disant.
    if let (Some(debut), true) = (absence, mois.is_empty()) {
        return Err(socle::refus!(
            "Le salaire de référence de l'indemnité de fin de contrat (R1234-4) se prend sur les mois qui précèdent l'absence en cours à la fin du contrat (un arrêt pour sa santé, un congé parental à temps plein, ou le congé parental à temps partiel que dit la carte), et cette absence commence le {}, avant tout mois payé depuis le début du service (le {}) : aucun texte ne dit alors quel salaire prendre, et le logiciel ne le choisit pas.",
            debut.jj_mm_aaaa(),
            debut_du_service.jj_mm_aaaa()
        ));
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

/// LE SALAIRE DE REFERENCE DE L'INDEMNITE DE LICENCIEMENT (C. trav. R. 1234-4, `atelier/reference/sources/code-du-travail/
/// articles-20261110.md`) : « selon la formule la plus avantageuse pour le salarié : 1° Soit la moyenne mensuelle des
/// douze derniers mois [...] ; 2° Soit le tiers des trois derniers mois. Dans ce cas, toute prime ou gratification de
/// caractère annuel ou exceptionnel, versée au salarié pendant cette période, n'est prise en compte que dans la limite
/// d'un montant calculé à due proportion. » La convention 3252 le redit, pour l'indemnite de licenciement (art. 4.1.3, B, KALIARTI000051948399 : « toute prime ou gratification de caractère
/// annuel ou exceptionnel, versée au salarié pendant cette période, n'est prise en compte que dans la limite d'un montant
/// calculé à due proportion »). L'indemnite de depart a la retraite prend le meme salaire par le meme chemin (C. trav.
/// D. 1237-2, `atelier/reference/sources/code-du-travail/articles-20260919.md` : « soit le douzième de la rémunération
/// des douze derniers mois précédant le départ à la retraite, soit le tiers des trois derniers mois. Dans ce cas, toute
/// prime ou autre élément de salaire annuel ou exceptionnel qui aurait été versé au salarié pendant cette période est
/// pris en compte à due proportion »).
///
/// `mois` : le brut de chaque mois qui compte (`mois_du_salaire_de_reference`), du plus recent au plus ancien ; les trois
/// premiers sont « les trois derniers mois ». Une prime annuelle versee pendant ces trois mois n'y entre que pour la part
/// de l'annee qu'ils couvrent, trois douziemes (INFERENCE : la « due proportion » d'une prime qui paie l'annee est la
/// part de l'annee que la periode couvre ; la convention 3252 la chiffre ainsi pour le depart volontaire a la retraite,
/// art. 4.1.3, E, KALIARTI000051948399 : « en ajoutant au salaire de base mensuel un douzième de l'élément de
/// rémunération annuel ou exceptionnel » ; aucun texte depose ne la chiffre autrement). Sans aucun mois, il ne se calcule
/// pas : le refus le dit.
pub fn salaire_de_reference(mois: &[BrutDuMoisDeReference]) -> R<SalaireDeReference> {
    if mois.is_empty() {
        return Err(socle::refus!(
            "Le salaire de référence de l'indemnité de fin de contrat (R1234-4) se calcule sur les bruts des douze et des \
             trois derniers mois : il n'en a aucun. Produire ou importer les paies de ces mois-là, puis refaire la fin du \
             contrat."
        ));
    }
    let moyenne = mois.iter().map(|m| m.total()).sum::<Montant>().reparti_sur(mois.len()).au_centime();
    // R1234-4, 2° : « le tiers des trois derniers mois », la prime annuelle pour les trois douziemes de l'annee qu'ils
    // couvrent.
    let trois = &mois[..mois.len().min(3)];
    let ordinaire: Montant = trois.iter().map(|m| m.ordinaire).sum();
    let primes: Montant = trois.iter().map(|m| m.primes_annuelles).sum();
    let tiers = (ordinaire + primes.fois(3).reparti_sur(12)).reparti_sur(3).au_centime();
    Ok(SalaireDeReference {
        moyenne_12_mois: moyenne,
        tiers_3_mois: tiers,
        retenu: moyenne.max(tiers),
        regle: if moyenne >= tiers { "la moyenne des douze derniers mois" } else { "le tiers des trois derniers mois" },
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
    let mini = r.anciennete_minimale_mois;
    if anciennete < mini {
        return Ok(IndemniteLegale::non_due(Raison::de(
            dit!("{} mois d'ancienneté, la loi en demande {}", anciennete.mois_complets().mois_dits(), mini.mois_dits()),
            texte_de(&r.source, &BASE, "indemnite_licenciement")?,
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
    if anciennete < anciennete_minimale()? {
        return Ok((mensuel * regles()?.regime_des_indemnites_de_rupture.plafonds.csg_sans_l_anciennete).au_centime());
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
    let (mut total, mut bas) = (MoisDeSalaire::ZERO, Anciennete::ZERO);
    for t in &rg.indemnite_licenciement.taux {
        // La derniere tranche n'a pas de borne : elle va jusqu'a l'anciennete.
        total = total + comptee.par_annee_dans_la_tranche(bas, t.jusqu_a_annees, t.fraction_de_mois);
        match t.jusqu_a_annees {
            Some(haut) if comptee > haut => bas = haut,
            Some(_) | None => break,
        }
    }
    Ok(((reference * total)?, comptee))
}

/// L'anciennete minimale de l'indemnite de licenciement (L1234-9), en mois.
fn anciennete_minimale() -> R<Anciennete> {
    Ok(regles()?.indemnite_licenciement.anciennete_minimale_mois)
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
        (FinDeCdi::RuptureConventionnelle, rg.rupture_conventionnelle.motif_rupture, &rg.rupture_conventionnelle.rubrique),
        (FinDeCdi::MiseALaRetraite, rg.mise_a_la_retraite.motif_rupture, &rg.mise_a_la_retraite.rubrique),
        (FinDeCdi::DepartALaRetraite, rg.depart_a_la_retraite.motif_rupture, &rg.depart_a_la_retraite.rubrique),
    ]
    .into_iter()
    .find(|(_, motif, _)| *motif == m)
    .map(|(fin, _, rubrique)| (fin, rubrique.clone()));
    Ok(fin)
}

/// `None` si ce code d'indemnite peut accompagner ce motif (CCH-21 a
/// CCH-24), sinon pourquoi non.
/// Les listes des controles sont celles de la norme, plus larges que les motifs qu'une nature permet : `motif_rupture` est
/// un code de la norme.
pub fn code_52_permis(code: Option<crate::type_de_prime::TypeDePrime>, motif_rupture: Option<MotifDeRupture>) -> R<Option<String>> {
    let Some(code) = code else {
        return Ok(None);
    };
    let rg = regles()?;
    let Some(dit) = rg.indemnites_de_rupture.codes.get(&code) else {
        return Ok(None);
    };
    let Some(motif) = motif_rupture else {
        return Ok(None);
    };
    if dit.motifs.contains(&motif) {
        return Ok(None);
    }
    Ok(Some(format!(
        "{} ({}) n'est permis qu'avec les motifs de rupture {}, et celui-ci est {} — {} du cahier technique.",
        code,
        dit.libelle,
        dit.motifs.iter().map(|m| m.code()).collect::<Vec<_>>().join(", "),
        motif,
        dit.controle
    )))
}

/// L'indemnite de mise a la retraite : le bareme du licenciement, sans ses
/// exclusions de motif.
pub fn indemnite_mise_a_la_retraite(anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<IndemniteLegale> {
    let mini = anciennete_minimale()?;
    if anciennete < mini {
        let raison = Raison::de(
            dit!("{} mois d'ancienneté, la loi en demande {}", anciennete.mois_complets().mois_dits(), mini.mois_dits()),
            Selon::from(texte_de(&regles()?.mise_a_la_retraite.indemnite.source, &BASE, "mise_a_la_retraite.indemnite")?)
                .avec(texte_de(&regles()?.indemnite_licenciement.source, &BASE, "indemnite_licenciement")?),
        );
        return Ok(IndemniteLegale::non_due(raison.en_detail(crate::detail!("La convention collective peut en prévoir une."))));
    }
    let (montant, annees) = bareme_licenciement(anciennete, reference()?)?;
    Ok(IndemniteLegale { montant, du: true, pourquoi: None, annees: Some(annees) })
}

/// Le plancher de l'indemnite de rupture conventionnelle (L1237-13 : celle de L1234-9). Sous l'anciennete minimale de
/// L1234-9, au prorata des mois complets quand `rupture_conventionnelle.indemnite` le dit (la circulaire DGT 2009-4, au
/// taux de R1234-2 en vigueur), avec la phrase qui le dit (`pourquoi`) ; sinon pas de plancher.
pub fn indemnite_rupture_conventionnelle(anciennete: Anciennete, reference: &mut dyn FnMut() -> R<Montant>) -> R<PlancherDeLaRupture> {
    let mini = anciennete_minimale()?;
    let rg = regles()?;
    if anciennete < mini {
        let section = &rg.rupture_conventionnelle.indemnite;
        let texte = texte_de(&section.source, &BASE, "rupture_conventionnelle.indemnite")?;
        if section.prorata_sous_l_anciennete_minimale && anciennete.mois_complets() != Anciennete::ZERO {
            let (plancher, annees) = bareme_licenciement(anciennete, reference()?)?;
            let raison = Raison::de(
                dit!("{} mois d'ancienneté : le minimum se compte au prorata des mois de présence", anciennete.mois_complets().mois_dits()),
                texte,
            )
            .en_detail(crate::detail!(
                "La loi demande {} mois d'ancienneté ; sous ce seuil, l'administration, qui homologue la convention, dit l'indemnité due au prorata : un quart de mois de salaire par année, sur les mois de présence.",
                mini.mois_dits()
            ));
            return Ok(PlancherDeLaRupture { plancher: Some(plancher), annees, pourquoi: Some(raison) });
        }
        let raison = Raison::de(
            dit!("{} mois d'ancienneté, la loi en demande {} pour fixer un minimum", anciennete.mois_complets().mois_dits(), mini.mois_dits()),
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
    let mut tries: Vec<&PalierDeDepart> = rg.depart_a_la_retraite.indemnite.taux.iter().collect();
    tries.sort_by(|a, b| a.anciennete_annees.cmp(&b.anciennete_annees));
    let Some(premier) = tries.first() else {
        return Err(socle::echec::livree(&BASE, "depart_a_la_retraite.indemnite.taux"));
    };
    let Some(palier) = tries.iter().filter(|t| anciennete >= t.anciennete_annees).last() else {
        let raison = Raison::de(
            dit!("{} an(s) d'ancienneté, la loi en demande {}", anciennete.annees_au_dixieme(), premier.anciennete_annees.annees_ecrites()),
            texte_de(&premier.source, &BASE, "depart_a_la_retraite.indemnite.taux")?,
        );
        return Ok(IndemniteDuDepart { montant: Montant::ZERO, du: false, mois: MoisDeSalaire::ZERO, palier: None, pourquoi: Some(raison) });
    };
    let mois = palier.mois_de_salaire;
    Ok(IndemniteDuDepart {
        montant: (reference()? * mois)?,
        du: true,
        mois,
        palier: Some(palier.anciennete_annees),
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
            return Ok(Some(Raison::de(dit!("un {} n'en a pas", n.libelle), &crate::avis::textes()?.maintien_des_intermittents)));
        }
    }
    let minimum = section.anciennete_mois_minimum;
    if anciennete < minimum {
        return Ok(Some(Raison::de(
            dit!("{} mois d'ancienneté au premier jour de l'arrêt, la loi en demande {}", anciennete.mois_dits_au_dixieme(), minimum.mois_dits()),
            Selon::from(texte_de(&section.source, &BASE, "maintien_de_salaire")?).avec(&crate::avis::textes()?.anciennete_du_maintien),
        )));
    }
    Ok(None)
}

/// Sept jours de carence, sauf accident du travail (l'accident de trajet
/// garde la sienne).
pub fn jours_de_carence(accident_du_travail: bool, accident_de_trajet: bool) -> R<Duree<EnJours>> {
    if accident_du_travail && !accident_de_trajet {
        return Ok(Duree::jours(0));
    }
    Ok(regles()?.maintien_de_salaire.carence_jours)
}

/// Les tranches d'indemnisation, allongees par l'anciennete : chacune dure des jours.
pub fn duree_du_maintien(anciennete: Anciennete) -> R<Vec<crate::maintien::Tranche>> {
    let rg = regles()?;
    let r = &rg.maintien_de_salaire;
    let maj = &r.majoration;
    // « au-delà de la première » annee revolue.
    let au_dela = anciennete.ans_revolus().au_dela_de(Anciennete::ans(1));
    let bonus = maj.jours.fois(au_dela.fois_entieres(maj.par_annees)?);
    r.tranches
        .iter()
        .map(|t| {
            Ok(crate::maintien::Tranche {
                duree: crate::maintien::DureeDUneTranche::Jours(t.jours.plus(bonus).min(maj.plafond_jours)),
                taux: t.taux,
            })
        })
        .collect()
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
