//! LES CHOIX DE L'EDITEUR QUI DISENT UN CALCUL, et non un nombre : la ou un texte s'arrete avant la reponse, Leandre a choisi, et
//! la page des decisions porte la phrase qu'il a signee (`source::DECISIONS`). Le calcul les lit dans la donnee
//! (`regles-base.json`, `decisions`), qui cite leur point comme une regle de la loi cite son article ; le choix fait lui-meme
//! son operation (`Choisi::fait`).

use crate::source::regle;
use socle::valeur_de_texte::Choisi;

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
    pub enum CompteDUneAbsence {
        NonComptee = "un congé sans solde ne compte pas dans l'ancienneté",
    }
}

regle! {
    /// Un salarie artiste et technicien, pour le plafond de l'annee (`plafond::se_regularise`).
    pub struct ArtisteEtTechnicien {
        pub paies: Choisi<PaiesDUnArtiste>,
    }
}

regle! {
    /// L'annee du contingent et des paliers annuels des heures supplementaires (`engagement::variables`).
    pub struct AnneeDesHeures {
        pub sans_date: Choisi<AnneeSansDate>,
    }
}

regle! {
    /// La limite d'une journee a l'etranger, en euros (`missions`).
    pub struct IndemniteALEtranger {
        pub change: Choisi<ChangeDUneMission>,
    }
}

regle! {
    /// Qui est du personnel artistique ou technique du spectacle, en CDD de droit commun (`caisse_conges`).
    pub struct PersonnelDuSpectacle {
        pub metier: Choisi<MetierDuPersonnel>,
    }
}

regle! {
    /// Ce qu'est un emploi, pour le code des emplois multiples de la DSN (`declarations::dsn::emplois_multiples`).
    pub struct EmploisDuMois {
        pub compte: Choisi<CeQuEstUnEmploi>,
    }
}

regle! {
    /// Le jour ou un taux de prelevement lu dans une DSN a ete recu (`compagnie::taux_pas`).
    pub struct TauxLuDansUneDsn {
        pub recu: Choisi<JourDUnTauxLu>,
    }
}

regle! {
    /// Une absence non payee, dans l'anciennete du maintien de salaire et de la prime (`engagement::imprevus::anciennete_depuis`).
    pub struct AbsenceDansLAnciennete {
        pub compte: Choisi<CompteDUneAbsence>,
    }
}
