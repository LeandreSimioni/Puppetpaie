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
        pub plafond_du_mois_d_un_intermittent: PlafondDuMoisDUnIntermittent,
        pub prevoyance_reintegree: PrevoyanceReintegree,
        pub heures_d_artiste_du_mois: HeuresDArtisteDuMois,
        pub indemnite_a_l_etranger: IndemniteALEtranger,
        pub reduction_du_mois_decoupe: ReductionDuMoisDecoupe,
        pub annee_d_une_reprise: AnneeDUneReprise,
        pub forfait_mobilites_deja_exonere: ForfaitMobilitesDejaExonere,
        pub conges_a_la_fin: CongesALaFin,
        pub semaine_du_cirque: SemaineDuCirque,
        pub jour_absent_du_mois: JourAbsentDuMois,
        pub essai_en_mois: EssaiEnMois,
        pub anciennete_d_un_nouveau: AncienneteDUnNouveau,
        pub usage_dans_l_effectif: UsageDansLEffectif,
        pub contrats_aides: ContratsAides,
        pub commune_sans_taux: CommuneSansTaux,
        pub liste_d_un_contrat: ListeDUnContrat,
        pub gain_d_un_intermittent: GainDUnIntermittent,
        pub accord_d_un_avenant: AccordDUnAvenant,
        pub personnel_du_spectacle: PersonnelDuSpectacle,
        pub taxe_d_une_reprise: TaxeDUneReprise,
        pub emplois_du_mois: EmploisDuMois,
        pub dispositif_d_un_apprenti: DispositifDUnApprenti,
        pub taux_lu_dans_une_dsn: TauxLuDansUneDsn,
        pub nationalite_d_un_territoire: NationaliteDUnTerritoire,
        pub classement_d_un_non_cadre: ClassementDUnNonCadre,
        pub statut_d_un_code_insee: StatutDUnCodeInsee,
        pub lieu_d_un_permanent: LieuDUnPermanent,
        pub deduction_d_une_reprise: DeductionDUneReprise,
        pub etablissement_inconnu: EtablissementInconnu,
        pub fin_d_un_contrat_a_cheval: FinDUnContratACheval,
        pub credit_d_un_organisme: CreditDUnOrganisme,
        pub paiement_au_contrat: PaiementAuContrat,
        pub provision_d_une_reprise: ProvisionDUneReprise,
        pub nom_en_capitales: NomEnCapitales,
        pub fenetre_de_la_dsn: FenetreDeLaDsn,
        pub recettes_d_une_compagnie: RecettesDUneCompagnie,
        pub attestation_des_reception: AttestationDesReception,
        pub absence_dans_l_anciennete: AbsenceDansLAnciennete,
        pub mot_absent_de_la_liste: MotAbsentDeLaListe,
        pub code_du_metier_proche: CodeDuMetierProche,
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
    pub enum ContratsDuMois {
        TousEnsemble = "un seul plafond du mois pour tous ses contrats d'intermittent, dans l'ordre de l'écran",
    }
    pub enum DeductionSurLaPrevoyance {
        NeLaDiminuePas = "la déduction pour frais ne la diminue pas",
    }
    pub enum MajorationDeLaPrevoyance {
        CommeLeReste = "elle se majore comme le reste de l'assiette",
    }
    pub enum LimiteDesHeuresDuMois {
        DAbordSurLesAutres = "la limite se prend d'abord sur les heures qui ne sont pas d'artiste",
    }
    pub enum ChangeDUneMission {
        DuJour = "le taux de chancellerie du jour de la mission",
    }
    pub enum ReductionsDUneMission {
        Ajoutees = "les réductions s'ajoutent",
    }
    pub enum CoefficientDuMoisDecoupe {
        LeMemePartout = "le même coefficient pour toutes ses périodes",
    }
    pub enum DebutDeLAnneeReprise {
        AuPremierMoisPayeIci = "l'année commence au premier mois payé dans PuppetPaie",
    }
    pub enum AbonnementVenuApres {
        NeReprendRien = "le forfait déjà exonéré ne se reprend pas",
    }
    pub enum ArrondiDesConges {
        AChaqueContrat = "les jours s'arrondissent à la fin de chaque contrat",
    }
    pub enum PremiereSemaineDuMois {
        SesSeptPremiersJours = "la première semaine d'un mois est faite de ses sept premiers jours",
    }
    pub enum JourQueLeMoisNAPas {
        LeDernier = "son dernier jour",
    }
    pub enum MoisDEssai {
        DuPremierJour = "on compte à partir du premier jour du contrat, et l'essai finit la veille du même jour",
    }
    pub enum DepartDeLAnciennete {
        DeCeContrat = "son ancienneté part du premier jour de ce contrat",
    }
    pub enum TempsDUnContratDUsage {
        Entier = "il compte entier, pour les jours de son contrat",
    }
    pub enum DureeDeLExclusion {
        ToutLeContrat = "il ne compte à aucun moment",
    }
    pub enum CeQueDoitUneCommune {
        Rien = "rien n'est dû",
    }
    pub enum JourDeLaListe {
        LePremier = "la liste du premier jour du contrat",
    }
    pub enum JoursQuiDivisent {
        LAnneeSansLesJoursIndemnises = "on retire de l'année les jours que France Travail a payés et ceux de ses congés de maternité, de paternité et d'adoption",
    }
    pub enum JourDeLAccord {
        LaValidation = "la modification est convenue le jour où la compagnie la valide",
    }
    pub enum MetierDuPersonnel {
        DeLaNomenclature = "un métier de la nomenclature des emplois du spectacle",
    }
    pub enum AbattementDUneReprise {
        DeToutLeBrut = "tout le brut est tenu pour abattu",
    }
    pub enum CeQuEstUnEmploi {
        UnMetier = "deux contrats du même métier sont un seul emploi",
    }
    pub enum EffectifDUnApprenti {
        DuPremierJour = "l'effectif de l'année où le contrat commence",
    }
    pub enum JourDUnTauxLu {
        LeJourDuVersement = "il est tenu pour reçu le jour du versement du salaire",
    }
    pub enum PaysDUnTerritoire {
        DeRattachement = "la nationalité est celle du pays auquel il est rattaché",
    }
    pub enum CategoriesDuClassement {
        MaitriseOuEmploye = "le code 05 est un agent de maîtrise, les codes 06 et 07 sont des employés",
    }
    pub enum StatutParSonCode {
        DeSaRubrique = "le code Insee dit s'il est artiste ou technicien",
    }
    pub enum LieuDuContratAuMois {
        HabituelDeTravail = "le lieu écrit au contrat est son lieu de travail habituel",
    }
    pub enum LimitesDUneReprise {
        LaisseesDeCote = "la limite annuelle et le minimum de la déduction n'y entrent pas",
    }
    pub enum EtablissementDUneReprise {
        AuSiege = "la paie compte au siège",
    }
    pub enum AttestationDUnContratACheval {
        ParLeSignalement = "son attestation revient du signalement de fin de contrat",
    }
    pub enum VersementEnCredit {
        ZeroEtSeDemande = "le versement est de zéro, et la compagnie demande à l'organisme comment il rend le trop versé",
    }
    pub enum PaiementDuSalaire {
        ParVirement = "chaque mois, par virement",
    }
    pub enum SalaireDUneReprise {
        LeBrutImprime = "le brut imprimé, et celui du dernier mois repris comme salaire du mois",
    }
    pub enum OrdreDuNom {
        LeNomDAbord = "le premier mot est le nom",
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
    pub enum JourDeLAttestation {
        LeJourMeme = "le jour même où la compagnie connaît l'arrêt",
    }
    pub enum CompteDUneAbsence {
        NonComptee = "l'absence ne compte pas dans l'ancienneté",
    }
    pub enum LectureDesListes {
        NomsJoints = "deux noms joints par une barre dans une liste sont le même métier dans l'autre",
    }
    pub enum CodeDUnMetier {
        DuPlusProche = "ceux du métier le plus proche, ou les plus fréquents de son rang",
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

regle! {
    /// Le plafond du mois qui limite les plafonds journaliers d'un intermittent (`engagement::calcul`).
    pub struct PlafondDuMoisDUnIntermittent {
        pub contrats: Choisi<ContratsDuMois>,
    }
}

regle! {
    /// La part de la prevoyance patronale qui depasse sa limite, soumise sans etre versee (`calcul::assiettes`).
    pub struct PrevoyanceReintegree {
        pub deduction: Choisi<DeductionSurLaPrevoyance>,
        pub majoration: Choisi<MajorationDeLaPrevoyance>,
    }
}

regle! {
    /// La limite des heures d'un mois qui mele les annexes 8 et 10 (`cumul::MoisCompte`).
    pub struct HeuresDArtisteDuMois {
        pub limite: Choisi<LimiteDesHeuresDuMois>,
    }
}

regle! {
    /// La limite d'une journee a l'etranger, en euros (`missions`).
    pub struct IndemniteALEtranger {
        pub change: Choisi<ChangeDUneMission>,
        pub reductions: Choisi<ReductionsDUneMission>,
    }
}

regle! {
    /// La reduction generale d'un mois ou le contrat change (`engagement::periodes`).
    pub struct ReductionDuMoisDecoupe {
        pub coefficient: Choisi<CoefficientDuMoisDecoupe>,
    }
}

regle! {
    /// L'annee ou la compagnie quitte un ancien logiciel, pour deux limites annuelles (`engagement::conges`).
    pub struct AnneeDUneReprise {
        pub debut: Choisi<DebutDeLAnneeReprise>,
    }
}

regle! {
    /// Un abonnement qui vient apres un forfait mobilites deja exonere (`engagement::forfait_mobilites_au_dela`).
    pub struct ForfaitMobilitesDejaExonere {
        pub abonnement: Choisi<AbonnementVenuApres>,
    }
}

regle! {
    /// Les jours de conges d'un contrat qui finit (`engagement::conges::a_la_fin`).
    pub struct CongesALaFin {
        pub arrondi: Choisi<ArrondiDesConges>,
    }
}

regle! {
    /// La premiere semaine d'un mois, pour le salaire d'un artiste de cirque (`versement::au_plus_tard_cirque_1285`).
    pub struct SemaineDuCirque {
        pub semaine: Choisi<PremiereSemaineDuMois>,
    }
}

regle! {
    /// Le jour du versement que le mois n'a pas (`versement::Versement::jour`).
    pub struct JourAbsentDuMois {
        pub jour: Choisi<JourQueLeMoisNAPas>,
    }
}

regle! {
    /// Une periode d'essai que le texte dit en mois (`essai::plafond`).
    pub struct EssaiEnMois {
        pub compte: Choisi<MoisDEssai>,
    }
}

regle! {
    /// L'anciennete d'un salarie qu'aucun engagement d'avant ne nomme (`engagement::calcul::DebutDeLAnciennete`).
    pub struct AncienneteDUnNouveau {
        pub depart: Choisi<DepartDeLAnciennete>,
    }
}

regle! {
    /// Un CDD d'usage dans l'effectif d'une annee reprise (`engagement::effectif_repris`).
    pub struct UsageDansLEffectif {
        pub temps: Choisi<TempsDUnContratDUsage>,
    }
}

regle! {
    /// Un contrat que la loi n'ecarte de l'effectif que pour un temps (`effectif::ContratDansLEffectif`).
    pub struct ContratsAides {
        pub duree: Choisi<DureeDeLExclusion>,
    }
}

regle! {
    /// Une commune que la table du versement mobilite ne nomme pas (`mobilite::de_la_commune`).
    pub struct CommuneSansTaux {
        pub doit: Choisi<CeQueDoitUneCommune>,
    }
}

regle! {
    /// La liste de l'annexe 8 d'un contrat, quand elle change (`emplois::SurLaListe::nomme`).
    pub struct ListeDUnContrat {
        pub jour: Choisi<JourDeLaListe>,
    }
}

regle! {
    /// Les jours qui divisent le gain d'une personne au chomage (`maternite::jours_du_gain`).
    pub struct GainDUnIntermittent {
        pub jours: Choisi<JoursQuiDivisent>,
    }
}

regle! {
    /// Le jour ou une modification du contrat est convenue (`engagement::etats::accord_des_parties`).
    pub struct AccordDUnAvenant {
        pub jour: Choisi<JourDeLAccord>,
    }
}

regle! {
    /// Qui est du personnel artistique ou technique du spectacle, en CDD de droit commun (`caisse_conges`).
    pub struct PersonnelDuSpectacle {
        pub metier: Choisi<MetierDuPersonnel>,
    }
}

regle! {
    /// La taxe sur les salaires d'une paie reprise (`documents::taxe_sur_les_salaires::assiette_d_une_reprise`).
    pub struct TaxeDUneReprise {
        pub abattement: Choisi<AbattementDUneReprise>,
    }
}

regle! {
    /// Ce qu'est un emploi, pour le code des emplois multiples de la DSN (`declarations::dsn::emplois_multiples`).
    pub struct EmploisDuMois {
        pub compte: Choisi<CeQuEstUnEmploi>,
    }
}

regle! {
    /// Le code d'un contrat d'apprentissage dans la DSN (`contrat_d_apprentissage::dispositif`).
    pub struct DispositifDUnApprenti {
        pub effectif: Choisi<EffectifDUnApprenti>,
    }
}

regle! {
    /// Le jour ou un taux de prelevement lu dans une DSN a ete recu (`compagnie::taux_pas`).
    pub struct TauxLuDansUneDsn {
        pub recu: Choisi<JourDUnTauxLu>,
    }
}

regle! {
    /// La codification UE d'un territoire rattache a un pays (`nationalite::codification`).
    pub struct NationaliteDUnTerritoire {
        pub pays: Choisi<PaysDUnTerritoire>,
    }
}

regle! {
    /// La categorie que dit un classement non cadre de la DSN (`clauses::categorie_du_classement`).
    pub struct ClassementDUnNonCadre {
        pub categories: Choisi<CategoriesDuClassement>,
    }
}

regle! {
    /// Le statut d'un salarie importe dont les pieces ne disent que le code Insee (`fiche::CodePcsEse::statut_de_sa_fiche`).
    pub struct StatutDUnCodeInsee {
        pub statut: Choisi<StatutParSonCode>,
    }
}

regle! {
    /// Le lieu ecrit au contrat d'un salarie au mois, pour ses frais de deplacement (`engagement::affectation`).
    pub struct LieuDUnPermanent {
        pub lieu: Choisi<LieuDuContratAuMois>,
    }
}

regle! {
    /// La base des cotisations d'une paie reprise, tiree de son brut (`engagement::etats::ChiffresDUneReprise`).
    pub struct DeductionDUneReprise {
        pub limites: Choisi<LimitesDUneReprise>,
    }
}

regle! {
    /// L'etablissement d'une paie reprise que la fiche Employeur ne porte pas (`engagement::importe`).
    pub struct EtablissementInconnu {
        pub compte: Choisi<EtablissementDUneReprise>,
    }
}

regle! {
    /// L'attestation d'un contrat d'usage a cheval sur deux mois (`documents::aer::due`).
    pub struct FinDUnContratACheval {
        pub attestation: Choisi<AttestationDUnContratACheval>,
    }
}

regle! {
    /// Le credit d'un organisme dont aucun texte ne dit comment il le rend (`declarations::dsn`).
    pub struct CreditDUnOrganisme {
        pub versement: Choisi<VersementEnCredit>,
    }
}

regle! {
    /// La periodicite du paiement qu'un contrat ecrit (`documents::contrat_ecrit`).
    pub struct PaiementAuContrat {
        pub dit: Choisi<PaiementDuSalaire>,
    }
}

regle! {
    /// La provision de conges d'un salarie dont les paies sont reprises (`documents::etats_compta`).
    pub struct ProvisionDUneReprise {
        pub salaire: Choisi<SalaireDUneReprise>,
    }
}

regle! {
    /// Un nom complet tout en capitales sur un bulletin (`import::bulletin_lu`).
    pub struct NomEnCapitales {
        pub ordre: Choisi<OrdreDuNom>,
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

regle! {
    /// Le delai de l'attestation de salaire d'un conge de deuil d'enfant (`routes::obligations`).
    pub struct AttestationDesReception {
        pub jour: Choisi<JourDeLAttestation>,
    }
}

regle! {
    /// Une absence non payee, dans l'anciennete du maintien de salaire et de la prime (`engagement::imprevus::anciennete_depuis`).
    pub struct AbsenceDansLAnciennete {
        pub compte: Choisi<CompteDUneAbsence>,
    }
}

regle! {
    /// Un metier que la liste de l'annexe 8 de sa convention n'ecrit pas mot pour mot (`emplois::Metier::nomme_par_l_annexe8`).
    pub struct MotAbsentDeLaListe {
        pub lecture: Choisi<LectureDesListes>,
    }
}

regle! {
    /// Le code Insee, le niveau ou le classement d'un metier qu'aucun texte ne nomme (`emplois::Metier::pcs_ese_dans`, la `note` de chaque metier du catalogue).
    pub struct CodeDuMetierProche {
        pub code: Choisi<CodeDUnMetier>,
    }
}
