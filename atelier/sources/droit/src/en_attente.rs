//! CE QUI N'A NI TEXTE, NI DECISION : chaque choix que le calcul fait pour l'instant, en attente de validation. Il est sur la
//! page des decisions de l'editeur (`source::DECISIONS`), un numero par point, et nulle part ailleurs ; le calcul le lit
//! dans la donnee (`regles-base.json`, `en_attente`), qui cite ce point comme une regle de la loi cite son article. Un point
//! efface de la page, ou qu'aucune regle ne cite, et le logiciel ne se fabrique pas (`moteur/fabrication/sources.rs`). Le
//! choix fait lui-meme son operation (`Choisi::fait`).

use crate::source::{regle, regles};
use socle::grandeurs::{Heures, Jours, Montant, Taux};
use socle::valeur_de_texte::{AuProrata, Choisi, FinesseDUnPrix, HeuresDUnePiece, MaintienSansHeure, PartDUnJour, Repartition};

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
        pub prix_garde: PrixGarde,
        pub amplitude_deduite: AmplitudeDeduite,
        pub primes_de_plusieurs_engagements: PrimesDePlusieursEngagements,
        pub artiste_a_l_heure: ArtisteALHeure,
        pub duree_equivalente: DureeEquivalente,
        pub au_dela_du_dernier_palier: AuDelaDuDernierPalier,
        pub contrat_change_dans_le_mois: ContratChangeDansLeMois,
        pub annee_des_heures: AnneeDesHeures,
        pub a_50_au_dela_du_total: A50AuDelaDuTotal,
        pub net_exonere: NetExonere,
        pub quantite_partagee: QuantitePartagee,
        pub journees_a_l_etranger: JourneesALEtranger,
        pub jour_coche: JourCoche,
        pub nuitee: Nuitee,
        pub maintien_sans_absence: MaintienSansAbsence,
        pub piece_reprise: PieceReprise,
        pub apprenti_d_avant_mars_2025: ApprentiDAvantMars2025,
        pub part_d_une_ligne: PartDUneLigne,
        pub mois_coupe: MoisCoupe,
        pub arrets_du_mois: ArretsDuMois,
        pub csg_au_smic: CsgAuSmic,
        pub mutuelle_de_plusieurs_paies: MutuelleDePlusieursPaies,
        pub salaire_au_dela_des_heures: SalaireAuDelaDesHeures,
    }
}

regle! {
    /// La quantite d'une ligne, sur ses jours qui ne disent pas la leur (`socle::grandeurs::repartie`).
    pub struct QuantitePartagee {
        pub sur_les_jours: Choisi<Repartition>,
    }
}

regle! {
    /// Le plafond de l'exoneration d'un ancien contrat d'apprentissage, le mois de l'embauche ou de la fin
    /// (`contrat_d_apprentissage::exoneration`).
    pub struct ApprentiDAvantMars2025 {
        pub reduit: AuProrata<Jours>,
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
    /// La mutuelle d'un contrat qui ne couvre pas le mois, ou d'un mois de plusieurs paies (`engagement::calcul`).
    pub struct MutuelleDePlusieursPaies {
        pub sans_reponse: Choisi<MutuelleSansReponse>,
        pub partage: AuProrata<Jours>,
    }
}

regle! {
    /// Ce que valent les heures qui depassent la limite du mois, dans les droits (`routes::accueil::droits_des_pieces`).
    pub struct SalaireAuDelaDesHeures {
        pub estime: AuProrata<Heures>,
    }
}

regle! {
    /// Les heures du contrat, telles qu'une DSN ou un bulletin importe les dit (`natures::heures_d_une_piece`).
    pub struct PieceReprise {
        pub heures_du_contrat: Choisi<HeuresDUnePiece>,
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

regle! {
    /// Un jour coche sur une ligne qui n'en dit pas la quantite (`engagement::ligne::QuantiteDeLigne::par_dates`).
    pub struct JourCoche {
        pub compte: Choisi<CeQuUnJourCompte>,
    }
}

regle! {
    /// La limite d'une nuitee, quand le texte la dit par jour (`engagement::textes_de_la_limite`).
    pub struct Nuitee {
        pub limite: Choisi<UneNuit>,
    }
}

regle! {
    /// Un mois entame, pour les conges (`permanents::jours_acquis`).
    pub struct UnMoisEntame {
        pub compte: AuProrata<Jours>,
    }
}

regle! {
    /// Ce qui n'entre pas dans la remuneration horaire des heures en plus, et que le BOSS ne nomme pas
    /// (`heures_en_plus::PrimesDuTravail`).
    pub struct PrimesHorsDuTauxHoraire {
        pub a_part: Choisi<LigneDeSalaireAPart>,
        pub indemnites: Choisi<UneIndemnite>,
        pub hors: crate::catalogue::RubriquesDites,
    }
}

regle! {
    /// Le prix d'une heure supplementaire de la semaine (`semaine::JourDeTravail`).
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
        pub partage: AuProrata<Heures>,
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

regle! {
    /// Ce qu'on garde du prix d'une heure en plus.
    pub struct PrixGarde {
        pub finesse: Choisi<FinesseDUnPrix>,
    }
}

socle::choix_dits! {
    pub enum CeQuUnJourCompte {
        Un = "un jour coché compte un cachet, une journée, un service, une nuit ou un jour de frais",
    }
    pub enum UneNuit {
        SaLimiteDUnJour = "la limite « par jour » du logement est celle d'une nuit",
    }
    pub enum LigneDeSalaireAPart {
        NyEntrePas = "une ligne de salaire à part",
    }
    pub enum UneIndemnite {
        NyEntrePas = "une indemnité",
    }
    pub enum TauxDeLHeure {
        DuJour = "le taux du jour où l'heure est faite, dans son engagement",
    }
    pub enum PlusieursTaux {
        LeurMoyenne = "deux taux ce jour-là dans le même engagement : leur moyenne",
    }
    pub enum OrdreDesEngagements {
        LePremierCommence = "l'engagement commencé le premier compte d'abord, puis l'ordre de l'écran",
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
    pub enum QuiLaDeduit {
        ChacunSonTour = "les engagements la déduisent chacun leur tour, dans l'ordre de leurs heures, au plus ce que chacun doit de majoration",
    }
    pub enum SurQuoi {
        SansLesPrimes = "sans compter la part des primes",
    }
    pub enum PrimesEnCommun {
        SurLaDureeLegale = "toutes les primes de la semaine se partagent sur ses heures dans la durée légale, quel que soit l'engagement",
    }
    pub enum HeuresDUnArtiste {
        Aucune = "aucune heure supplémentaire",
    }
    pub enum DureeEquivalenteALaLegale {
        NeCompteQueLaLegale = "le logiciel compte toujours à partir de la durée légale",
    }
    pub enum ApresLeDernierPalier {
        SaMajoration = "la majoration du dernier palier",
    }
    pub enum AnneeSansDate {
        Civile = "l'année civile",
    }
    pub enum A50EnTrop {
        ToutesPayees = "elles sont toutes payées, à 50 %",
    }
    pub enum MutuelleSansReponse {
        SesJours = "seuls ses jours comptent",
    }
}

regle! {
    /// La majoration d'une longue journee, quand l'annexe la deduit de celle des heures supplementaires.
    pub struct AmplitudeDeduite {
        pub tour: Choisi<QuiLaDeduit>,
        pub sur: Choisi<SurQuoi>,
    }
}

regle! {
    /// Les primes d'une semaine faite sous plusieurs engagements.
    pub struct PrimesDePlusieursEngagements {
        pub partage: Choisi<PrimesEnCommun>,
    }
}

regle! {
    /// Un artiste paye par ses lignes, sans salaire au mois (`semaine::RegleDeLaSemaine::visant`).
    pub struct ArtisteALHeure {
        pub heures: Choisi<HeuresDUnArtiste>,
    }
}

regle! {
    /// Une duree du travail que la loi tient pour equivalente a la duree legale.
    pub struct DureeEquivalente {
        pub compte: Choisi<DureeEquivalenteALaLegale>,
    }
}

regle! {
    /// Les heures complementaires au-dela du tiers des heures du contrat.
    pub struct AuDelaDuDernierPalier {
        pub majoration: Choisi<ApresLeDernierPalier>,
    }
}

regle! {
    /// Le dixieme et le tiers des heures du contrat, quand il change dans le mois.
    pub struct ContratChangeDansLeMois {
        pub part: AuProrata<Jours>,
    }
}

regle! {
    /// L'annee du contingent et des paliers annuels des heures supplementaires (`engagement::variables`).
    pub struct AnneeDesHeures {
        pub sans_date: Choisi<AnneeSansDate>,
    }
}

regle! {
    /// Plus d'heures a 50 % que d'heures supplementaires dans le mois.
    pub struct A50AuDelaDuTotal {
        pub heures: Choisi<A50EnTrop>,
    }
}

regle! {
    /// Le montant net des heures en plus que l'impot ne prend pas (`calcul::heures_en_plus`).
    pub struct NetExonere {
        pub cotisations: AuProrata<Montant>,
    }
}
