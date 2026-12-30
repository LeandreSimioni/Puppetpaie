//! LA MANIERE DE COMPTER QU'UN TEXTE DIT : ce qu'il fait compter, et non un nombre. Chaque choix porte les mots de son texte,
//! que sa citation dit (`regles-base.json`, `manieres`) ; il fait lui-meme son operation (`Choisi::fait`). Une exception a sa
//! propre regle, avec son texte. Ce qu'aucun texte ne dit est dans `decisions`.

use crate::source::{regle, regles};
use socle::valeur_de_texte::Choisi;

regles! {
    pub struct Manieres {
        pub conge_d_un_mois_coupe: CongeDUnMoisCoupe,
        pub indemnites_d_un_mois_coupe: IndemnitesDUnMoisCoupe,
        pub net_d_un_arret: NetDUnArret,
        pub reduction_d_un_mois_coupe: ReductionDUnMoisCoupe,
        pub heure_supplementaire: HeureSupplementaire,
        pub longue_journee: LongueJournee,
        pub au_dela_du_dernier_palier: AuDelaDuDernierPalier,
        pub plafond_du_mois_d_un_intermittent: PlafondDuMoisDUnIntermittent,
        pub prevoyance_reintegree: PrevoyanceReintegree,
        pub conges_a_la_fin: CongesALaFin,
        pub commune_sans_taux: CommuneSansTaux,
        pub dispositif_d_un_apprenti: DispositifDUnApprenti,
        pub nationalite_d_un_territoire: NationaliteDUnTerritoire,
        pub lieu_d_un_permanent: LieuDUnPermanent,
        pub fin_d_un_contrat_a_cheval: FinDUnContratACheval,
        pub credit_d_un_organisme: CreditDUnOrganisme,
    }
}

socle::choix_dits! {
    pub enum PartDuConge {
        CelleDeSonSalaire = "la rémunération qui aurait été perçue pendant la période de congé si le salarié avait continué à travailler",
    }
    pub enum PartDesIndemnites {
        CelleDuComplement = "Sont déduites de l'indemnité complémentaire les allocations que le salarié perçoit de la sécurité sociale",
    }
    pub enum NetPerdu {
        CeluiQuIlAuraitPercu = "la rémunération nette que le salarié aurait perçue s'il avait continué de travailler",
    }
    pub enum CoefficientDuMois {
        CeluiDuContrat = "pour chaque contrat de travail",
    }
    pub enum HeuresQuiSeMajorent {
        CellesDuJour = "la rémunération des heures réalisées au-delà de la durée légale du travail",
    }
    pub enum PrixDUneHeure {
        LaRemunerationSurSesHeures = "rapportée au nombre d'heures",
    }
    pub enum HeuresDesPrimes {
        CellesDeLaDureeLegale = "sans tenir compte des heures supplémentaires",
    }
    pub enum ApresLeDernierPalier {
        SaMajoration = "25 % pour les suivantes",
    }
    pub enum ContratsDuMois {
        TousEnsemble = "dans la limite du plafond mensuel",
    }
    pub enum AssietteDeLaDeduction {
        CeQuiEstAcquisAuSalarie = "le montant global des rémunérations, indemnités, primes, gratifications ou autres acquises aux intéressés",
    }
    pub enum AssietteDeLaMajoration {
        TouteEntiere = "une majoration de l’assiette afférente aux contributions VT et FNAL",
    }
    pub enum ArrondiDesConges {
        AChaqueContrat = "durant ce contrat",
    }
    pub enum CeQueDoitUneCommune {
        RienSansDeliberation = "est institué par délibération",
    }
    pub enum EffectifDUnApprenti {
        DuContrat = "Contrat d'apprentissage entreprises artisanales ou de moins de 11 salariés",
    }
    pub enum PaysDUnTerritoire {
        DeRattachement = "pays de rattachement",
    }
    pub enum LieuDuContratAuMois {
        HabituelDeTravail = "Le ou les lieux habituels d'exécution du travail doivent être indiqués dans le contrat de travail",
    }
    pub enum AttestationDUnContratACheval {
        ParLeSignalement = "Dans les autres cas, le déclarant doit procéder selon la procédure de droit commun (signalement)",
    }
    pub enum VersementEnCredit {
        Zero = "non signé, valeur zéro autorisée",
    }
}

regle! {
    /// L'indemnite d'un conge que le contrat traverse en changeant (`engagement::conges`) : « la rémunération qui aurait été
    /// perçue » est, a chaque periode, le salaire que le conge y retire.
    pub struct CongeDUnMoisCoupe {
        pub part: Choisi<PartDuConge>,
    }
}

regle! {
    /// Les indemnites journalieres d'un arret que le contrat traverse en changeant (`engagement::maintien`) : elles se deduisent
    /// du complement, que chaque periode doit sur le salaire que l'arret y retire.
    pub struct IndemnitesDUnMoisCoupe {
        pub part: Choisi<PartDesIndemnites>,
    }
}

regle! {
    /// Plusieurs absences le meme mois, et une garantie en net (`engagement::maintien::au_net`) : de ce que toutes font perdre,
    /// chacune a la part du brut qu'elle retire.
    pub struct NetDUnArret {
        pub perdu: Choisi<NetPerdu>,
    }
}

regle! {
    /// La reduction generale d'un mois ou le contrat change (`engagement::periodes`) : le contrat est le meme, son coefficient aussi.
    pub struct ReductionDUnMoisCoupe {
        pub coefficient: Choisi<CoefficientDuMois>,
    }
}

regle! {
    /// Ce que vaut une heure supplementaire de la semaine (`semaine::dues`) : les heures qui se majorent, celles du jour ou elles
    /// sont faites, quel que soit l'engagement ; leur prix, ce que le jour paie sur ses heures ; les primes, sur la duree legale.
    pub struct HeureSupplementaire {
        pub se_majorent: Choisi<HeuresQuiSeMajorent>,
        pub prix: Choisi<PrixDUneHeure>,
        pub primes: Choisi<HeuresDesPrimes>,
    }
}

regle! {
    /// L'exception de la 3090 : la majoration d'une longue journee se deduit de celle des heures supplementaires ; elle n'en
    /// rencherit donc pas le prix (`heures_en_plus::PrimesDuTravail`).
    pub struct LongueJournee {
        pub hors: crate::catalogue::RubriquesDites,
    }
}

regle! {
    /// Les heures complementaires au-dela du dernier palier de la loi, le tiers des heures du contrat.
    pub struct AuDelaDuDernierPalier {
        pub majoration: Choisi<ApresLeDernierPalier>,
    }
}

regle! {
    /// Le plafond du mois qui limite les plafonds journaliers d'un intermittent (`engagement::calcul`).
    pub struct PlafondDuMoisDUnIntermittent {
        pub contrats: Choisi<ContratsDuMois>,
    }
}

regle! {
    /// La part de la prevoyance patronale qui depasse sa limite, soumise sans etre versee (`calcul::assiettes`) : la deduction
    /// forfaitaire ne porte que sur ce qui est acquis au salarie ; la majoration des caisses de conges, sur toute l'assiette.
    pub struct PrevoyanceReintegree {
        pub deduction: Choisi<AssietteDeLaDeduction>,
        pub majoration: Choisi<AssietteDeLaMajoration>,
    }
}

regle! {
    /// Les jours de conges d'un contrat qui finit (`engagement::conges::a_la_fin`).
    pub struct CongesALaFin {
        pub arrondi: Choisi<ArrondiDesConges>,
    }
}

regle! {
    /// Une commune que la table du versement mobilite ne nomme pas (`mobilite::de_la_commune`).
    pub struct CommuneSansTaux {
        pub doit: Choisi<CeQueDoitUneCommune>,
    }
}

regle! {
    /// Le code d'un contrat d'apprentissage dans la DSN (`contrat_d_apprentissage::dispositif`) : il nomme le contrat, tel qu'il a
    /// commence.
    pub struct DispositifDUnApprenti {
        pub effectif: Choisi<EffectifDUnApprenti>,
    }
}

regle! {
    /// La codification UE d'un territoire rattache a un pays (`nationalite::codification`).
    pub struct NationaliteDUnTerritoire {
        pub pays: Choisi<PaysDUnTerritoire>,
    }
}

regle! {
    /// Le lieu ecrit au contrat d'un salarie au mois, pour ses frais de deplacement (`engagement::affectation`).
    pub struct LieuDUnPermanent {
        pub lieu: Choisi<LieuDuContratAuMois>,
    }
}

regle! {
    /// L'attestation d'un contrat d'usage a cheval sur deux mois (`documents::aer::due`).
    pub struct FinDUnContratACheval {
        pub attestation: Choisi<AttestationDUnContratACheval>,
    }
}

regle! {
    /// Le versement d'un organisme a qui la compagnie a trop verse (`declarations::dsn`).
    pub struct CreditDUnOrganisme {
        pub versement: Choisi<VersementEnCredit>,
    }
}
