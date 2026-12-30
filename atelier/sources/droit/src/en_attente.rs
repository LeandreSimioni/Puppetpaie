//! CE QUI N'A NI TEXTE, NI DECISION : chaque choix que le calcul fait pour l'instant, en attente de validation. Il est sur la
//! page des decisions de l'editeur (`source::DECISIONS`), un numero par point, et nulle part ailleurs ; le calcul le lit
//! dans la donnee (`regles-base.json`, `en_attente`), qui cite ce point comme une regle de la loi cite son article. Un point
//! efface de la page, ou qu'aucune regle ne cite, et le logiciel ne se fabrique pas (`moteur/fabrication/sources.rs`). Le
//! choix fait lui-meme son operation (`Choisi::fait`).

use crate::source::{regle, regles};
use socle::grandeurs::{Heures, Jours, Montant, Taux};
use socle::valeur_de_texte::{AuProrata, Choisi, MaintienSansHeure, PartDUnJour, Repartition};

regles! {
    pub struct EnAttente {
        pub quantite_partagee: QuantitePartagee,
        pub journees_a_l_etranger: JourneesALEtranger,
        pub maintien_sans_absence: MaintienSansAbsence,
        pub part_d_une_ligne: PartDUneLigne,
        pub mois_coupe: MoisCoupe,
        pub arrets_du_mois: ArretsDuMois,
        pub csg_au_smic: CsgAuSmic,
        pub salaire_au_dela_des_heures: SalaireAuDelaDesHeures,
        pub heures_d_artiste_du_mois: HeuresDArtisteDuMois,
        pub reduction_du_mois_decoupe: ReductionDuMoisDecoupe,
        pub semaine_du_cirque: SemaineDuCirque,
        pub essai_en_mois: EssaiEnMois,
        pub taxe_d_une_reprise: TaxeDUneReprise,
        pub deduction_d_une_reprise: DeductionDUneReprise,
        pub provision_d_une_reprise: ProvisionDUneReprise,
        pub fenetre_de_la_dsn: FenetreDeLaDsn,
        pub recettes_d_une_compagnie: RecettesDUneCompagnie,
    }
}

regle! {
    /// La quantite d'une ligne, sur ses jours qui ne disent pas la leur (`socle::grandeurs::repartie`).
    pub struct QuantitePartagee {
        pub sur_les_jours: Choisi<Repartition>,
    }
}

regle! {
    /// Ce qui se calcule sur la paie entiere, et que chacune de ses lignes porte.
    pub struct PartDUneLigne {
        pub partage: AuProrata<Montant>,
    }
}

regle! {
    /// Ce qui se dit pour le mois entier, quand le contrat y change : la part de chacune de ses periodes.
    pub struct MoisCoupe {
        pub de_ce_qu_elle_retire: AuProrata<Montant>,
        pub de_ses_heures: AuProrata<Heures>,
        pub de_ses_jours: AuProrata<Jours>,
    }
}

regle! {
    /// Le net que chaque part du mois absente a fait perdre, quand la garantie est en net (`engagement::maintien`).
    pub struct ArretsDuMois {
        pub du_net_perdu: AuProrata<Montant>,
    }
}

regle! {
    /// La CSG d'un revenu de remplacement que le SMIC limite (`calcul::remplacement`).
    pub struct CsgAuSmic {
        pub partage: AuProrata<Taux>,
    }
}

regle! {
    /// Ce que valent les heures qui depassent la limite du mois, dans les droits (`routes::accueil::droits_des_pieces`).
    pub struct SalaireAuDelaDesHeures {
        pub estime: AuProrata<Heures>,
    }
}

regle! {
    /// La ligne du maintien d'un arret qui n'a fait perdre aucune heure (`engagement::maintien`).
    pub struct MaintienSansAbsence {
        pub quantite: Choisi<MaintienSansHeure>,
    }
}

regle! {
    /// La quantite d'une ligne « Journée à l'étranger », sur ses jours (`engagement::journees_a_l_etranger`).
    pub struct JourneesALEtranger {
        pub part: Choisi<PartDUnJour>,
    }
}

socle::choix_dits! {
    pub enum LimiteDesHeuresDuMois {
        DAbordSurLesAutres = "la limite se prend d'abord sur les heures qui ne sont pas d'artiste",
    }
    pub enum CoefficientDuMoisDecoupe {
        LeMemePartout = "le même coefficient pour toutes ses périodes",
    }
    pub enum PremiereSemaineDuMois {
        SesSeptPremiersJours = "la première semaine d'un mois est faite de ses sept premiers jours",
    }
    pub enum MoisDEssai {
        DuPremierJour = "on compte à partir du premier jour du contrat, et l'essai finit la veille du même jour",
    }
    pub enum AbattementDUneReprise {
        DeToutLeBrut = "tout le brut est tenu pour abattu",
    }
    pub enum LimitesDUneReprise {
        LaisseesDeCote = "la limite annuelle et le minimum de la déduction n'y entrent pas",
    }
    pub enum SalaireDUneReprise {
        LeBrutImprime = "le brut imprimé, et celui du dernier mois repris comme salaire du mois",
    }
    pub enum DepartDeLAvance {
        DuCinqOuDuQuinze = "l'avance se compte depuis le 5 ou le 15",
    }
    pub enum DepartDuRetard {
        DuJourReporte = "le retard se compte depuis le jour reporté",
    }
    pub enum SpectacleVendu {
        UnePrestation = "un spectacle vendu est une prestation de services, et une subvention n'en est pas une",
    }
}

regle! {
    /// La limite des heures d'un mois qui mele les annexes 8 et 10 (`cumul::MoisCompte`).
    pub struct HeuresDArtisteDuMois {
        pub limite: Choisi<LimiteDesHeuresDuMois>,
    }
}

regle! {
    /// La reduction generale d'un mois ou le contrat change (`engagement::periodes`).
    pub struct ReductionDuMoisDecoupe {
        pub coefficient: Choisi<CoefficientDuMoisDecoupe>,
    }
}

regle! {
    /// La premiere semaine d'un mois, pour le salaire d'un artiste de cirque (`versement::au_plus_tard_cirque_1285`).
    pub struct SemaineDuCirque {
        pub semaine: Choisi<PremiereSemaineDuMois>,
    }
}

regle! {
    /// Une periode d'essai que le texte dit en mois (`essai::plafond`).
    pub struct EssaiEnMois {
        pub compte: Choisi<MoisDEssai>,
    }
}

regle! {
    /// La taxe sur les salaires d'une paie reprise (`documents::taxe_sur_les_salaires::assiette_d_une_reprise`).
    pub struct TaxeDUneReprise {
        pub abattement: Choisi<AbattementDUneReprise>,
    }
}

regle! {
    /// La base des cotisations d'une paie reprise, tiree de son brut (`engagement::etats::ChiffresDUneReprise`).
    pub struct DeductionDUneReprise {
        pub limites: Choisi<LimitesDUneReprise>,
    }
}

regle! {
    /// La provision de conges d'un salarie dont les paies sont reprises (`documents::etats_compta`).
    pub struct ProvisionDUneReprise {
        pub salaire: Choisi<SalaireDUneReprise>,
    }
}

regle! {
    /// D'ou se comptent l'avance et le retard admis d'une DSN (`declarations::echeance_dsn`).
    pub struct FenetreDeLaDsn {
        pub avance: Choisi<DepartDeLAvance>,
        pub retard: Choisi<DepartDuRetard>,
    }
}

regle! {
    /// Les deux plafonds de la franchise de TVA (`documents::taxe_sur_les_salaires::question_franchise`).
    pub struct RecettesDUneCompagnie {
        pub spectacles: Choisi<SpectacleVendu>,
    }
}
