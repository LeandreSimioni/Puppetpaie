use crate::source::regle;
use socle::grandeurs::Jours;
use socle::valeur_de_texte::{AuProrata, Choisi};

socle::choix_dits! {
    pub enum PaiesDUnArtiste {
        APart = "ses paies d'artiste, qui ne se régularisent pas",
    }
    pub enum AnneeSansDate {
        Civile = "elle va du 1er janvier au 31 décembre",
    }
    pub enum ChangeDUneMission {
        DuJour = "la limite se convertit au taux officiel de l'État en vigueur le jour de la mission",
    }
    pub enum MetierDuPersonnel {
        DeLaNomenclature = "la liste officielle des emplois du spectacle, celle des codes de la DSN",
    }
    pub enum CeQuEstUnEmploi {
        UnMetier = "plusieurs contrats pour le même métier font un seul emploi",
    }
    pub enum JourDUnTauxLu {
        LeJourDuVersement = "est compté comme reçu le jour où le salaire a été payé",
    }
    pub enum ValeurDUnePeriodeFinie {
        Continue = "la dernière valeur publiée continue de s'appliquer",
    }
    pub enum CompteDUneAbsence {
        NonComptee = "un congé sans solde ne compte pas dans l'ancienneté",
    }
    pub enum LigneDeSalaireAPart {
        NyEntrePas = "les primes qui ne paient pas le temps de travail",
    }
    pub enum PlaceDuCentime {
        UneCotisationDeLaCompagnie = "se place sur une cotisation de la compagnie, jamais sur la retraite",
    }
    pub enum UneIndemnite {
        NyEntrePas = "les primes qui ne paient pas le temps de travail",
    }
}

regle! {
    pub struct UnMoisCommence {
        pub compte: AuProrata<Jours>,
    }
}

regle! {
    pub struct PrimesHorsDuTauxHoraire {
        pub a_part: Choisi<LigneDeSalaireAPart>,
        pub indemnites: Choisi<UneIndemnite>,
        pub hors: crate::catalogue::RubriquesDites,
    }
}

regle! {
    pub struct CoutVise {
        pub centime: Choisi<PlaceDuCentime>,
    }
}

regle! {
    pub struct ArtisteEtTechnicien {
        pub paies: Choisi<PaiesDUnArtiste>,
    }
}

regle! {
    pub struct AnneeDesHeures {
        pub sans_date: Choisi<AnneeSansDate>,
    }
}

regle! {
    pub struct IndemniteALEtranger {
        pub change: Choisi<ChangeDUneMission>,
    }
}

regle! {
    pub struct PersonnelDuSpectacle {
        pub metier: Choisi<MetierDuPersonnel>,
    }
}

regle! {
    pub struct EmploisDuMois {
        pub compte: Choisi<CeQuEstUnEmploi>,
    }
}

regle! {
    pub struct PeriodeFinie {
        pub valeur: Choisi<ValeurDUnePeriodeFinie>,
    }
}

regle! {
    pub struct TauxLuDansUneDsn {
        pub recu: Choisi<JourDUnTauxLu>,
    }
}

regle! {
    pub struct AbsenceDansLAnciennete {
        pub compte: Choisi<CompteDUneAbsence>,
    }
}
