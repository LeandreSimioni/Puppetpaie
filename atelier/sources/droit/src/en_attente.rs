//! CE QUI N'A NI TEXTE, NI DECISION : chaque choix que le calcul fait pour l'instant, en attente de validation. Il est sur la
//! page des decisions de l'editeur (`source::DECISIONS`), un numero par point, et nulle part ailleurs ; le calcul le lit
//! dans la donnee (`regles-base.json`, `en_attente`), qui cite ce point comme une regle de la loi cite son article. Un point
//! efface de la page, ou que plus aucun calcul ne lit, et le logiciel ne se fabrique pas (`moteur/fabrication/sources.rs`).

use crate::source::{regle, regles};
use socle::valeur_de_texte::{Choisi, MoisEntame};

regles! {
    pub struct EnAttente {
        pub mois_entame: UnMoisEntame,
        pub primes_hors_du_taux_horaire: PrimesHorsDuTauxHoraire,
        pub heure_de_la_semaine: HeureDeLaSemaine,
        pub engagements_du_meme_jour: EngagementsDuMemeJour,
        pub prime_sans_jour: PrimeSansJour,
        pub longue_journee: LongueJournee,
        pub duree_sur_un_lieu: DureeSurUnLieu,
        pub artiste_et_technicien: ArtisteEtTechnicien,
    }
}

regle! {
    /// Un mois entame, pour les conges (`permanents::jours_acquis`).
    pub struct UnMoisEntame {
        pub compte: Choisi<MoisEntame>,
    }
}

regle! {
    /// Ce qui n'entre pas dans la remuneration horaire des heures en plus, et que le BOSS ne nomme pas
    /// (`heures_en_plus::PrimesDuTravail`).
    pub struct PrimesHorsDuTauxHoraire {
        pub a_part: Choisi<LigneQuiPaieSesHeures>,
    }
    designe {
        pub hors: Vec<crate::catalogue::RegleDeRubrique>,
    }
}

regle! {
    /// Le prix d'une heure supplementaire de la semaine (`engagement::heures_en_plus::de_la_semaine`).
    pub struct HeureDeLaSemaine {
        pub taux: Choisi<TauxDeLHeure>,
        pub plusieurs: Choisi<PlusieursTaux>,
    }
}

regle! {
    /// Deux engagements le meme jour : lequel compte ses heures d'abord dans la semaine.
    pub struct EngagementsDuMemeJour {
        pub ordre: Choisi<OrdreDesEngagements>,
    }
}

regle! {
    /// Une prime dont le jour n'est pas dit, dans le prix des heures en plus.
    pub struct PrimeSansJour {
        pub partage: Choisi<PartageDUnePrime>,
    }
}

regle! {
    /// Le taux que la majoration d'une longue journee majore (`engagement::amplitude`).
    pub struct LongueJournee {
        pub taux: Choisi<TauxDUneLongueJournee>,
    }
}

regle! {
    /// La duree d'une affectation ou l'on vient de temps en temps (`engagement::affectation`).
    pub struct DureeSurUnLieu {
        pub duree: Choisi<JoursSurUnLieu>,
    }
}

regle! {
    /// Un salarie artiste et technicien, pour le plafond de l'annee (`plafond::se_regularise`).
    pub struct ArtisteEtTechnicien {
        pub paies: Choisi<PaiesDUnArtiste>,
    }
}

socle::choix_dits! {
    pub enum LigneQuiPaieSesHeures {
        NyEntrePas = "une ligne qui paie ses propres heures",
    }
    pub enum TauxDeLHeure {
        DuJour = "le taux du jour où l'heure est faite",
    }
    pub enum PlusieursTaux {
        LeurMoyenne = "deux taux le même jour : leur moyenne",
    }
    pub enum OrdreDesEngagements {
        LePremierCommence = "l'engagement commencé le premier compte d'abord, puis l'ordre de l'écran",
    }
    pub enum PartageDUnePrime {
        SurToutesLesHeures = "elle se partage sur toutes les heures",
    }
    pub enum TauxDUneLongueJournee {
        LePlusHaut = "le plus haut des deux",
    }
    pub enum JoursSurUnLieu {
        LaSomme = "on additionne les jours passés sur le lieu",
    }
    pub enum PaiesDUnArtiste {
        APart = "ses paies d'artiste restent à part",
    }
}
