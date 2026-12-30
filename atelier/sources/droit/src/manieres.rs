//! LA MANIERE DE COMPTER QU'UN TEXTE DIT : ce qu'il fait compter, et non un nombre. Chaque choix porte les mots de son texte,
//! que sa citation dit (`regles-base.json`, `manieres`) ; il fait lui-meme son operation (`Choisi::fait`). Une exception a sa
//! propre regle, avec son texte. Ce qu'aucun texte ne dit est dans `decisions` ou `en_attente`.

use crate::source::{regle, regles};
use socle::valeur_de_texte::Choisi;

regles! {
    pub struct Manieres {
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
        TousEnsemble = "l'ensemble des rémunérations dues par un même employeur à un même salarié, y compris au titre de plusieurs contrats, successifs ou non",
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
