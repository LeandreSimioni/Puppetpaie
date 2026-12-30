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
    pub struct CongeDUnMoisCoupe {
        pub part: Choisi<PartDuConge>,
    }
}

regle! {
    pub struct IndemnitesDUnMoisCoupe {
        pub part: Choisi<PartDesIndemnites>,
    }
}

regle! {
    pub struct NetDUnArret {
        pub perdu: Choisi<NetPerdu>,
    }
}

regle! {
    pub struct ReductionDUnMoisCoupe {
        pub coefficient: Choisi<CoefficientDuMois>,
    }
}

regle! {
    pub struct HeureSupplementaire {
        pub se_majorent: Choisi<HeuresQuiSeMajorent>,
        pub prix: Choisi<PrixDUneHeure>,
        pub primes: Choisi<HeuresDesPrimes>,
    }
}

regle! {
    pub struct LongueJournee {
        pub hors: crate::catalogue::RubriquesDites,
    }
}

regle! {
    pub struct AuDelaDuDernierPalier {
        pub majoration: Choisi<ApresLeDernierPalier>,
    }
}

regle! {
    pub struct PlafondDuMoisDUnIntermittent {
        pub contrats: Choisi<ContratsDuMois>,
    }
}

regle! {
    pub struct PrevoyanceReintegree {
        pub deduction: Choisi<AssietteDeLaDeduction>,
        pub majoration: Choisi<AssietteDeLaMajoration>,
    }
}

regle! {
    pub struct CongesALaFin {
        pub arrondi: Choisi<ArrondiDesConges>,
    }
}

regle! {
    pub struct CommuneSansTaux {
        pub doit: Choisi<CeQueDoitUneCommune>,
    }
}

regle! {
    pub struct DispositifDUnApprenti {
        pub effectif: Choisi<EffectifDUnApprenti>,
    }
}

regle! {
    pub struct NationaliteDUnTerritoire {
        pub pays: Choisi<PaysDUnTerritoire>,
    }
}

regle! {
    pub struct LieuDUnPermanent {
        pub lieu: Choisi<LieuDuContratAuMois>,
    }
}

regle! {
    pub struct FinDUnContratACheval {
        pub attestation: Choisi<AttestationDUnContratACheval>,
    }
}

regle! {
    pub struct CreditDUnOrganisme {
        pub versement: Choisi<VersementEnCredit>,
    }
}
