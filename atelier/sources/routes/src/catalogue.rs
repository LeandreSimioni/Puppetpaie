//! LA FICHE D'UNE ROUTE ET LE CATALOGUE (`moteur routes`). Chaque route porte sa fiche dans la liste `ROUTES` de son
//! module : le geste qu'elle sert, sa charge et un exemple, ce qu'elle rend, si elle lit,
//! ecrit ou engage, si elle est « avancee », et la place des phrases qu'elle rend. La page et le LLM passent par les memes
//! routes ; le catalogue est leur documentation, tiree du code : celles d'une compagnie et celles de l'installation
//! (`accueil`). Les routes de l'atelier (l'horloge du banc, la route d'essai qui tombe) n'y sont pas.

use droit::page::PageDeLaConfiguration;
use droit::natures::NatureDeContrat;
use engagement::carte::{CarteValide, Exige};
use engagement::saisie::Champ as CaseDeCarte;
use socle::echec::{Classe, R};

use super::enveloppe::{en_json, Charge, Dite, Rendu};

pub use crate::affiche::Affiche;
use crate::declaration::{ChampDuType, ChargeDuType};
use crate::ouverture::Choix;

/// LES ROUTES, chacune une fois, par son nom : celui de `/api/<route>` et de `moteur route`. Une variante par fiche du
/// catalogue (`au_catalogue`), et celles de l'atelier, qui n'en ont pas : l'horloge du banc, la route d'essai qui tombe.
/// Le nom d'une route se lit une fois, a l'entree (`Route::lire`) ; le moteur ne compare plus de noms en texte, et une
/// route mal orthographiee dans le code ne compile pas.
macro_rules! routes {
    (catalogue { $($v:ident = $n:literal,)* } atelier { $($a:ident = $an:literal,)* }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        pub enum Route {
            $($v,)*
            $($a,)*
        }

        impl Route {
            /// Toutes les routes, celles du catalogue d'abord.
            pub const TOUTES: &'static [Route] = &[$(Route::$v,)* $(Route::$a,)*];

            /// Le nom de la route, tel que la page et la ligne de commande l'ecrivent.
            pub const fn nom(self) -> &'static str {
                match self {
                    $(Route::$v => $n,)*
                    $(Route::$a => $an,)*
                }
            }

            /// La route a-t-elle sa fiche au catalogue ? Celles de l'atelier n'en ont pas.
            pub const fn au_catalogue(self) -> bool {
                match self {
                    $(Route::$v => true,)*
                    $(Route::$a => false,)*
                }
            }
        }
    };
}

routes! {
    catalogue {
        ValiderEngagement = "valider-engagement",
        ModifierEngagement = "modifier-engagement",
        AnnulerModification = "annuler-modification",
        RetirerEngagement = "retirer-engagement",
        Mois = "mois",
        Demarrage = "demarrage",
        EtatParEngagement = "etat-par-engagement",
        EmbauchesDuMois = "embauches-du-mois",
        EtatDuMois = "etat-du-mois",
        Saisie = "saisie",
        Apercu = "apercu",
        ContratsEnCours = "contrats-en-cours",
        ContratsPasses = "contrats-passes",
        ConventionDuMetier = "convention-du-metier",
        Explication = "explication",
        Propositions = "propositions",
        Liste = "liste",
        FormesDesRubriques = "formes-des-rubriques",
        TrousseDesCartes = "trousse-des-cartes",
        DOuVientLaRubrique = "d-ou-vient-la-rubrique",
        Convention = "convention",
        EnregistrerSaisie = "enregistrer-saisie",
        CopierEngagement = "copier-engagement",
        Ajuster = "ajuster",
        LaFacture = "la-facture",
        MoisAOuvrir = "mois-a-ouvrir",
        Imprevus = "imprevus",
        FinsDeContrat = "fins-de-contrat",
        ArretEnregistrer = "arret-enregistrer",
        ArretProlonger = "arret-prolonger",
        ArretReprise = "arret-reprise",
        ArretIndemnites = "arret-indemnites",
        ArretSignaler = "arret-signaler",
        ArretOublier = "arret-oublier",
        SuspensionSaisie = "suspension-saisie",
        SuspensionEnregistrer = "suspension-enregistrer",
        SuspensionModifier = "suspension-modifier",
        SuspensionOublier = "suspension-oublier",
        TropPercuRembourse = "trop-percu-rembourse",
        TropPercuOublier = "trop-percu-oublier",
        TropPercuDejaVerse = "trop-percu-deja-verse",
        TropPercuPasVerse = "trop-percu-pas-verse",
        TropPercuDejaVerseOublier = "trop-percu-deja-verse-oublier",
        FinContratSignaler = "fin-contrat-signaler",
        FinContratDocuments = "fin-contrat-documents",
        DossierSalarie = "dossier-salarie",
        SignatureApercu = "signature-apercu",
        DemanderSignature = "demander-signature",
        PiecesParties = "pieces-parties",
        AvenantApercu = "avenant-apercu",
        PapierApercu = "papier-apercu",
        ContratsImprimer = "contrats-imprimer",
        ContratRecu = "contrat-recu",
        VersionsDuContrat = "versions-du-contrat",
        RevenirALaVersion = "revenir-a-la-version",
        DpaePartie = "dpae-partie",
        DsnPartie = "dsn-partie",
        ModelesContrat = "modeles-contrat",
        ModeleContrat = "modele-contrat",
        EcrireModeleContrat = "ecrire-modele-contrat",
        ArchiverModeleContrat = "archiver-modele-contrat",
        ApercuModeleContrat = "apercu-modele-contrat",
        SupprimerModeleContrat = "supprimer-modele-contrat",
        DepotApercu = "depot-apercu",
        FichierDeLaDeclaration = "fichier-de-la-declaration",
        Deposer = "deposer",
        SuivreDepot = "suivre-depot",
        BilanRepetition = "bilan-repetition",
        EnvoiApercu = "envoi-apercu",
        EnvoyerDocuments = "envoyer-documents",
        DocumentsImprimer = "documents-imprimer",
        PiecePartie = "piece-partie",
        ApercuDuBulletin = "apercu-du-bulletin",
        ApercuDuCertificat = "apercu-du-certificat",
        CoffreEtat = "coffre-etat",
        GoogleEtat = "google-etat",
        CoffrePoser = "coffre-poser",
        CoffreVerifier = "coffre-verifier",
        CoffreOublier = "coffre-oublier",
        MotDePasseChanger = "mot-de-passe-changer",
        MotDePasseOublie = "mot-de-passe-oublie",
        MotDePasseRetirer = "mot-de-passe-retirer",
        MotDePasseAuxActes = "mot-de-passe-aux-actes",
        GoogleAutoriser = "google-autoriser",
        GoogleOublier = "google-oublier",
        DriveEtat = "drive-etat",
        DriveActualiser = "drive-actualiser",
        DriveSupprimer = "drive-supprimer",
        DrivePrendreLaMain = "drive-prendre-la-main",
        DriveCompagnies = "drive-compagnies",
        DriveLier = "drive-lier",
        DriveReprendre = "drive-reprendre",
        DriveOublier = "drive-oublier",
        DriveAbandonner = "drive-abandonner",
        CompagnieOuvrir = "compagnie-ouvrir",
        ImportationEtat = "importation-etat",
        ImportationApercu = "importation-apercu",
        Importer = "importer",
        ImportationNature = "importation-nature",
        ImportationIdentite = "importation-identite",
        ImportationBrut = "importation-brut",
        ImportationActivite = "importation-activite",
        DossierFormes = "dossier-formes",
        ExportsPeriodes = "exports-periodes",
        ExportsEcran = "exports-ecran",
        LibellesCourts = "libelles-courts",
        LibellesCourtsEnregistrer = "libelles-courts-enregistrer",
        CascRegularise = "casc-regularise",
        Exporter = "exporter",
        ExporterApercu = "exporter-apercu",
        DossierEnvoyer = "dossier-envoyer",
        Droits = "droits",
        DroitsDesPieces = "droits-des-pieces",
        ConventionsPrises = "conventions-prises",
        RelectureDesContrats = "relecture-des-contrats",
        SimulerUnePaie = "simuler-une-paie",
        CascEnvoyer = "casc-envoyer",
        Exercices = "exercices",
        Regularisations = "regularisations",
        Cloture = "cloture",
        ExportCompta = "export-compta",
        JournalReprise = "journal-reprise",
        JournalReprendre = "journal-reprendre",
        JournalDesGestes = "journal-des-gestes",
        HistoriqueEcran = "historique-ecran",
        Fiche = "fiche",
        EnregistrerFiche = "enregistrer-fiche",
        ActiverFiche = "activer-fiche",
        SupprimerSalarie = "supprimer-salarie",
        DemanderTaux = "demander-taux",
        FicheDemander = "fiche-demander",
        ListeSalaries = "liste-salaries",
        ListeSpectacles = "liste-spectacles",
        FichesRelever = "fiches-relever",
        FicheOublierDemande = "fiche-oublier-demande",
        Effectif = "effectif",
        Couts = "couts",
        SauvegardeMaintenant = "sauvegarde-maintenant",
        CompagnieSupprimer = "compagnie-supprimer",
        Identite = "identite",
        IdentiteImage = "identite-image",
        IdentiteAllegement = "identite-allegement",
        PoserIdentite = "poser-identite",
        RetirerIdentite = "retirer-identite",
        MetiersCatalogue = "metiers-catalogue",
        MetiersRetenus = "metiers-retenus",
        MetierCree = "metier-cree",
        MetierModifie = "metier-modifie",
        Rubriques = "rubriques",
        RubriqueCopiee = "rubrique-copiee",
        RubriqueRenommee = "rubrique-renommee",
        RubriquesProposees = "rubriques-proposees",
        RubriquesDeLaConvention = "rubriques-de-la-convention",
        PlanComptable = "plan-comptable",
        PlanComptableEnregistrer = "plan-comptable-enregistrer",
        PlanComptableLivre = "plan-comptable-livre",
        AssistantReglages = "assistant-reglages",
        AssistantEnregistrer = "assistant-enregistrer",
        AssistantCleRetirer = "assistant-cle-retirer",
        Assistant = "assistant",
        AssistantDemander = "assistant-demander",
        AssistantArreter = "assistant-arreter",
        AssistantNouvelle = "assistant-nouvelle",
        BulletinModeleApercu = "bulletin-modele-apercu",
        OrganismesContrats = "organismes-contrats",
        OrganismesEnregistrer = "organismes-enregistrer",
        SignalementApercu = "signalement-apercu",
        SignalementEnvoyer = "signalement-envoyer",
        Signalements = "signalements",
        SignalementsLus = "signalements-lus",
        SignalementSupprimer = "signalement-supprimer",
        IncidentNavigateur = "incident-navigateur",
        DiagnosticEtat = "diagnostic-etat",
        DiagnosticRegler = "diagnostic-regler",
        IncidentsOublier = "incidents-oublier",
        Historique = "historique",
        Etat = "etat",
        Configuration = "configuration",
        ValeursIllisibles = "valeurs-illisibles",
        MajEtat = "maj-etat",
        CourrielsFictifs = "courriels-fictifs",
        Rappels = "rappels",
        PourDemarrer = "pour-demarrer",
        EcheanceFaite = "echeance-faite",
        Bienvenue = "bienvenue",
        ConseilDuJour = "conseil-du-jour",
        ConseilsSalarie = "conseils-salarie",
        Ouverture = "ouverture",
        ArretObligations = "arret-obligations",
        ArretConnaissance = "arret-connaissance",
        AccidentDeclare = "accident-declare",
        AccidentRecapitulatif = "accident-recapitulatif",
        AttestationDeclare = "attestation-declare",
        Compagnies = "compagnies",
        ConditionsLire = "conditions-lire",
        ConditionsAccepter = "conditions-accepter",
        CompagnieAAjouter = "compagnie-a-ajouter",
        CompagnieAjouter = "compagnie-ajouter",
        CompagnieCouleur = "compagnie-couleur",
        CompagnieRemettreAZero = "compagnie-remettre-a-zero",
        FictivesTelecharger = "fictives-telecharger",
        CompagniesGarder = "compagnies-garder",
        FermetureSignaler = "fermeture-signaler",
        PortableCompleter = "portable-completer",
        PortableRetirer = "portable-retirer",
        LogicielOu = "logiciel-ou",
        LogicielDeplacer = "logiciel-deplacer",
        LogicielRendrePortable = "logiciel-rendre-portable",
        MajRecherche = "maj-recherche",
        Routes = "routes",
        PlanDesRoutes = "plan-des-routes",
        MotsDeLaPage = "mots-de-la-page",
    }
    atelier {
        HorlogeRattraper = "horloge-rattraper",
        EssaiDefautDuLogiciel = "essai-defaut-du-logiciel",
    }
}

/// Le refus d'un nom qui n'est celui d'aucune route ; le nom va a part.
pub(crate) const ROUTE_INCONNUE: &str = "Cette route n'existe pas : la liste des routes le dit.";

impl Route {
    /// La route nommee `nom`, s'il en est une.
    pub fn lire(nom: &str) -> Option<Route> {
        Route::TOUTES.iter().copied().find(|r| r.nom() == nom)
    }
}

impl std::fmt::Display for Route {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

impl serde::Serialize for Route {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

impl<'de> serde::Deserialize<'de> for Route {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Route, D::Error> {
        let nom = String::deserialize(d)?;
        Route::lire(&nom).ok_or_else(|| serde::de::Error::custom(ROUTE_INCONNUE))
    }
}

/// Dans une charge, une route se dit de son nom.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for Route {
    const FORME: Forme = Forme::Texte;
}

/// Ce que fait la route.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Acte {
    /// Elle lit : rien ne s'ecrit, et une chose abimee n'y ferme pas les autres (`moteur/tests/une_chose_abimee.rs`).
    Lit,
    /// Elle ecrit le brouillon d'une carte, et rien autour (Leandre, 10/12/2026 : « Un brouillon, c'est un brouillon. Et tant
    /// qu'il est en brouillon, il touche rien de ce qu'il y a autour ») : ni le mois ni l'ouverture ne se refont apres elle
    /// (`crate::refait_ce_qui_l_entoure`) ; ils se refont a la validation, ou quand ils s'affichent.
    Brouillon,
    /// Elle note ce que la page a vu (un incident), au journal des incidents, et rien de la compagnie : ce n'est le
    /// geste de personne (`journal_des_gestes::noter` ne le note pas), et rien ne se refait ni ne se relit apres elle.
    Note,
    /// Elle ecrit dans la compagnie ; rien ne part.
    Ecrit,
    /// Un acte reel (un envoi, un depot, une signature) : le mot de passe du logiciel, tape par un humain.
    Engage,
}

impl Acte {
    pub fn mot(self) -> &'static str {
        match self {
            Acte::Lit => "lit",
            Acte::Brouillon => "brouillon",
            Acte::Note => "note",
            Acte::Ecrit => "écrit",
            Acte::Engage => "engage",
        }
    }

    /// Le mot de l'acte dans une fiche écrite, tel que la page le lit.
    pub fn mot_ecrit(self) -> &'static str {
        match self {
            Acte::Lit => "lit",
            Acte::Brouillon => "brouillon",
            Acte::Note => "note",
            Acte::Ecrit => "ecrit",
            Acte::Engage => "engage",
        }
    }
}

/// LES PLACES DE L'ECRAN, telles que la page les nomme : l'onglet, et la page de la Configuration. Une place se
/// nomme d'une seule facon, ici ; une fiche ne peut nommer qu'une de ces places.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Paie,
    /// Les trois pages de fiches de la Configuration : la charge dit laquelle.
    Fiches,
    /// Une page de la Configuration.
    Configuration(PageDeLaConfiguration),
    Historique,
    Exports,
    Signaler,
    /// La petite fenêtre de l'assistant, que son rond ouvre (`assistant`).
    Assistant,
    Bandeau,
    /// L'accueil : les tuiles des compagnies de ce poste (`accueil::liste`).
    Accueil,
    /// Le « + » de l'accueil : d'où vient la compagnie qu'on ajoute, son nom, ou son Drive (`accueil::ajout`, `accueil::drive`).
    AccueilAjouter,
    /// La boîte « Le logiciel sur ce poste », au pied de l'accueil : où il est, le déplacer (`accueil::deplacement`).
    AccueilLogiciel,
    /// La boîte des conditions d'utilisation, au pied de l'accueil (`accueil::conditions`).
    AccueilConditions,
}

impl Place {
    /// Le nom que l'ecran montre (la page le porte en `data-place`).
    pub fn nom(self) -> &'static str {
        match self {
            Place::Paie => "Engagements",
            Place::Fiches => concat!(droit::page!(Employeur), ", Salariés, Spectacles"),
            Place::Configuration(p) => p.nom(),
            Place::Historique => "Historique",
            Place::Exports => "Exports",
            Place::Signaler => "Un problème, une idée ?",
            Place::Assistant => "Assistant",
            Place::Bandeau => "Le bandeau",
            Place::Accueil => "L'accueil des compagnies",
            Place::AccueilAjouter => "L'accueil des compagnies › Ajouter une compagnie",
            Place::AccueilLogiciel => "L'accueil des compagnies › Le logiciel sur ce poste",
            Place::AccueilConditions => "L'accueil des compagnies › Conditions d'utilisation",
        }
    }
}

/// OU LA ROUTE SE VOIT A L'ECRAN, et si elle est « avancee » : hors du chemin simple (le catalogue sans `avance` ne la
/// dit pas). L'ecran seul le dit.
/// AUCUN ECRAN N'EST FAIT MAIN : chaque route se montre par ce que rend une route (son ecran, un geste), ou nourrit un
/// ecran (une piece, une lecture) ; il n'y a pas de sorte d'ecran qu'une page dessine seule (Leandre, 12/12/2026 : « un
/// seul logiciel, un seul dessin »).
/// ET CE QU'ELLE MONTRE SE VOIT, QUI QUE SOIT LA MAIN (Leandre, 24/12/2026 : « c'est le même logiciel ») : servie a la
/// ligne de commande par la fenetre, la route s'y montre comme d'un clic, selon la sorte dite ici (`MONTRER`,
/// `js/servies.js` : une entree par sorte, sans defaut).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ecran {
    /// Le chemin simple : la lecture qui rend l'ecran de cette place tel qu'on le voit et le saisit
    /// (`ecran::EcranRendu` : ce qu'il dit en tete, ses rangs, ses cases et le geste qui les enregistre) ; la page le
    /// pose depuis sa reponse (`js/avance.js`, `poserLEcranRendu`), sans la nommer.
    Rendu(Place),
    /// Avancee : la lecture qui rend l'ecran de cette place, comme `Rendu`, hors du chemin simple.
    RenduAvance(Place),
    /// Le chemin simple : la route qui rend un ecran (`ecran::EcranEnBoite` : son titre, le mot qui la referme, l'ecran ;
    /// elle lit, ou fait d'abord ce que s'ouvrir demande : la boite des contrats releve la boite courriel)
    /// que la page ouvre en boite sur cette place, d'un geste qu'une autre route rend (`etapes::Action`) : la page lit
    /// cet affichage dans le plan des routes et le pose avec le meme dessinateur (`ouvrirLEcranEnBoite`, `js/avance.js`), sans la nommer.
    Boite(Place),
    /// Le chemin simple : la lecture qui rend un ecran en boite, comme `Boite`, ou que l'on soit (le « i » d'une case,
    /// `explication`) : elle n'a pas de place.
    BoitePartout,
    /// Le chemin simple : la lecture qu'un rang de l'ecran de cette place ouvre sous lui (`RangDeLEcran::qui_deplie`).
    Deplie(Place),
    /// Avancee : ouverte sous un rang, comme `Deplie`, hors du chemin simple.
    DeplieAvance(Place),
    /// Le chemin simple : la demande d'une valeur a saisir de nouveau (`redire`), dans sa boite, ou que l'on soit.
    Demande,
    /// Le chemin simple : une autre route de cette place la rend en geste (sa route, sa charge, son libelle, les cases
    /// a saisir) ; la page le dessine et fait saisir ces cases depuis sa fiche (`js/avance.js`), sans la nommer.
    Geste(Place),
    /// Avancee : rendue en geste, comme `Geste`, hors du chemin simple.
    GesteAvance(Place),
    /// Le chemin simple : une lecture qui nourrit l'ecran de cette place (une de ses pieces : l'etat d'un mois, la
    /// configuration, l'image d'une signature), ou la carte que sa charge designe.
    Piece(Place),
    /// Avancee : une lecture qui nourrit l'ecran de cette place, hors du chemin simple.
    PieceAvancee(Place),
    /// Le chemin simple : une lecture qui nourrit plusieurs ecrans (l'etat de la compagnie, les propositions d'une case,
    /// une page du site) ; aucun ne la montre seule, elle n'a pas de place.
    Lecture,
    /// Avancee : une lecture qui nourrit plusieurs ecrans, hors du chemin simple.
    LectureAvancee,
    /// AUCUN ECRAN NE LA MONTRE : la page l'appelle d'elle-meme (ce qui casse en elle), ou d'un geste qui ne se montre
    /// pas ; en ligne de commande, on l'appelle par son nom. Hors du chemin simple.
    SansEcran,
}

impl Ecran {
    pub fn place(self) -> Option<Place> {
        match self {
            Ecran::Rendu(p) | Ecran::RenduAvance(p) | Ecran::Boite(p) | Ecran::Deplie(p) | Ecran::DeplieAvance(p) | Ecran::Geste(p) | Ecran::GesteAvance(p) | Ecran::Piece(p) | Ecran::PieceAvancee(p) => Some(p),
            Ecran::BoitePartout | Ecran::Demande | Ecran::Lecture | Ecran::LectureAvancee | Ecran::SansEcran => None,
        }
    }

    /// La route est-elle « avancee » (hors du chemin simple) ?
    pub fn avance(self) -> bool {
        match self {
            Ecran::Rendu(_) | Ecran::Boite(_) | Ecran::BoitePartout | Ecran::Deplie(_) | Ecran::Demande | Ecran::Geste(_) | Ecran::Piece(_) | Ecran::Lecture => false,
            Ecran::RenduAvance(_) | Ecran::DeplieAvance(_) | Ecran::GesteAvance(_) | Ecran::PieceAvancee(_) | Ecran::LectureAvancee | Ecran::SansEcran => true,
        }
    }

    /// Un rang peut-il se deplier sur elle : ce que rend une lecture qui s'ouvre sous un rang, ou l'ecran d'une place (ses
    /// annees, ses messages plus anciens) ?
    pub(crate) fn se_deplie(self) -> bool {
        matches!(self, Ecran::Deplie(_) | Ecran::DeplieAvance(_) | Ecran::Rendu(_) | Ecran::RenduAvance(_))
    }

    /// Ce qui se voit ainsi est-il une lecture ? Une boite et un geste peuvent ecrire.
    const fn ne_fait_que_lire(self) -> bool {
        match self {
            Ecran::Rendu(_) | Ecran::RenduAvance(_) | Ecran::Deplie(_) | Ecran::DeplieAvance(_) | Ecran::Demande | Ecran::Piece(_) | Ecran::PieceAvancee(_) | Ecran::Lecture | Ecran::LectureAvancee => true,
            Ecran::Boite(_) | Ecran::BoitePartout | Ecran::Geste(_) | Ecran::GesteAvance(_) | Ecran::SansEcran => false,
        }
    }

    fn mot(self) -> &'static str {
        match self {
            Ecran::Rendu(_) | Ecran::RenduAvance(_) => "rendu",
            Ecran::Boite(_) | Ecran::BoitePartout => "boite",
            Ecran::Deplie(_) | Ecran::DeplieAvance(_) => "deplie",
            Ecran::Demande => "demande",
            Ecran::Geste(_) | Ecran::GesteAvance(_) => "geste",
            Ecran::Piece(_) | Ecran::PieceAvancee(_) => "piece",
            Ecran::Lecture | Ecran::LectureAvancee => "lecture",
            Ecran::SansEcran => "sans-ecran",
        }
    }

}

/// LA FORME D'UNE VALEUR DE LA CHARGE : ce que l'ecran saisit (une case, un nombre, un mois…) et ce que le LLM ecrit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Forme {
    Texte,
    /// UN TEXTE LIBRE QUI SE PROPOSE PENDANT QU'ON TAPE : il se lit comme un texte ; la route `propositions`, sous la
    /// cle de la case (`propositions::TexteAPropositions`), dit ce que la compagnie a deja ecrit qui ressemble a ce
    /// qu'on tape, et l'ecran le montre sous la case, ou un clic l'ecrit tel quel (le lieu).
    TextePropose,
    /// UN TEXTE LONG, sur plusieurs lignes (un alinea d'un modele de contrat, le motif d'un depot reel sans test) : il se
    /// lit comme un texte ; l'ecran le fait taper dans une zone de texte.
    TexteLong,
    OuiNon,
    Nombre,
    /// UN MONTANT (des euros, ou des euros par unite : le taux d'une ligne de paie) : il se montre comme la page ecrit un
    /// montant, et se tape avec une virgule ou un point (`socle::grandeurs::lu::tapee`).
    Montant,
    /// UN TAUX, EN POURCENT : on tape 7,5 pour 7,5 % (`socle::grandeurs::Taux`) ; il se montre et se tape avec une virgule ou
    /// un point, comme un montant, et l'ecran ou la ligne de commande le lit pour un pourcentage sans qu'une phrase le dise.
    Taux,
    /// AAAA-MM.
    Mois,
    /// UNE PERIODE : un mois (`AAAA-MM`), une annee (`AAAA`), ou toutes les annees (`toutes`), parmi celles que la route
    /// rend a cote, sous la cle de la case (des choix : leur code est ce que la charge ecrit, leur groupe l'annee) ;
    /// l'ecran la fait choisir dans son calendrier des periodes, d'un clic.
    Periode,
    /// AAAA-MM-JJ : l'ecran la fait choisir dans son calendrier (`js/calendrier.js`), d'un jour.
    Date,
    /// AAAA-MM-JJ, OU LE JOUR ET LE MOIS SEULS, JJ/MM (`socle::date::DateOuJourEtMois`) : la route y met l'annee, et rend
    /// la date entiere ; l'ecran la dessine comme une date.
    DateOuJourEtMois,
    /// Des jours, chacun AAAA-MM-JJ : l'ecran les fait cocher dans le meme calendrier, plusieurs a la fois (les jours
    /// d'une ligne de paie).
    Jours,
    /// Une liste de textes.
    Liste,
    /// UNE QUANTITE D'UNE LIGNE DE PAIE, dans l'unite de sa rubrique : `{"cachets": 2}`, la cle que dit `quantite` de la
    /// rubrique (route formes-des-rubriques) ; la grandeur s'ecrit elle-meme (des cachets en entier).
    Quantite,
    /// DES LIGNES DE PAIE : chacune dit les cles de sa rubrique (`rubriques[].cles` de la route formes-des-rubriques), chaque cle sa forme ;
    /// l'ecran les montre en lignes, une colonne par cle.
    Lignes,
    /// Une valeur composee (un objet, une liste d'objets) : le `sens` la decrit ; l'ecran ne la saisit pas d'une case.
    Objet,
    /// UNE VALEUR D'UNE LISTE FERMEE : ses valeurs et leurs libelles, tires du type qui la lit (`ListeDeChoix::de`) ;
    /// l'ecran la fait choisir dans une liste deroulante, la ligne de commande la lit telle quelle.
    Choix(ListeDeChoix),
    /// DES VALEURS D'UNE LISTE FERMEE, plusieurs a la fois (`Vec` d'une `ListeFermee`) : ses valeurs et leurs libelles,
    /// comme d'un choix ; l'ecran les fait cocher, une case par valeur, et la charge porte les codes coches, dans l'ordre
    /// de la liste.
    PlusieursChoix(ListeDeChoix),
    /// Une valeur d'une liste fermee que la route rend a cote, tiree des donnees, sous la cle de la case : les salaries,
    /// les spectacles, les metiers et les etablissements d'une carte (le `choix` de sa case), le genre d'un avantage en
    /// nature et le lieu d'une ligne de frais (`rubriques[].choix`), la rubrique d'une ligne (celles que la carte propose,
    /// `propose`) ; l'ecran la fait choisir.
    ChoixRendu,
    /// DES VALEURS D'UNE LISTE FERMEE QUE LA ROUTE REND A COTE, plusieurs a la fois, sous la cle de la case (les salaries a
    /// qui partent les documents du mois : `choix` d'un geste) : l'ecran les fait cocher, une case par valeur, comme
    /// `PlusieursChoix`, et la charge porte les codes coches.
    PlusieursChoixRendus,
    /// UNE VALEUR FAITE DE PARTIES, chacune sa cle, son libelle et sa forme simple (`Partie`) : la route etat les rend
    /// sous la cle de la case (`parties`) ; la partie qui se choisit offre ce que la route rend sous la meme cle
    /// (`choix`), et chaque valeur offerte dit les parties qu'elle ouvre (`ouvre`) : une partie qui n'est pas de toujours
    /// ne se saisit que si la valeur choisie l'ouvre. Le preavis d'une fin de contrat : son type, puis ses dates quand
    /// le type en a.
    Parties(&'static [Partie]),
    /// DES RANGEES : une liste d'objets, chacun les memes parties (`routes::fiches::PartieDeLaFiche`, rendues a cote de la
    /// case), qu'on ajoute et retire (les autres etablissements de l'entreprise, les conges pris d'un mois).
    Rangees,
    /// Du HTML colle (la signature des courriels) : le moteur le nettoie et en dit le poids (`droit::fiche::SorteDeCase::Html`).
    Html,
    /// UN FICHIER QUE LA PERSONNE CHOISIT SUR SON POSTE, d'un des types de media que la fiche admet (`image/png`…) : la
    /// charge porte ses octets en base64 (une adresse data: aussi), ce que la ligne de commande donne pour le meme geste.
    Fichier(&'static [&'static str]),
    /// DES FICHIERS QUE LA PERSONNE CHOISIT OU GLISSE DEPUIS SON POSTE, chacun son nom et ses octets
    /// (`crate::import::FichierDuPoste`) : la charge les porte en liste, ce que la ligne de commande donne pour le meme
    /// geste. Le geste qui la prend seule ouvre le selecteur du poste, et ce qu'on lache sur son ecran le fait partir
    /// (`GesteDeRoute::prenant_les_fichiers`).
    Fichiers,
    /// UN DOSSIER DU POSTE, dit en entier (le dossier ou le logiciel va) : il se lit comme un texte, la charge porte son
    /// chemin ; la fenetre qui sait faire choisir un dossier l'ouvre dans le selecteur du systeme, sinon il se tape.
    Dossier,
    /// UN MOT DE PASSE QU'UN HUMAIN TAPE : la case le masque, et ni la page ni le journal de ses gestes ne le gardent ; il
    /// part dans la charge, ce que la ligne de commande ne donne jamais (le moteur le demande lui-meme a un humain).
    MotDePasse,
    /// DES CAPTURES QUE LA PERSONNE MONTRE (« Un problème, une idée ? ») : des images collées, choisies sur le poste ou prises
    /// de l'écran, chacune son type et ses octets en base64 (`compagnie::problemes::CaptureDeLaPage`). La case qui les
    /// prend dit leurs limites (`filet::CaseDesCaptures`) ; prendre l'écran est le confort de la main.
    Captures,
}

/// UNE PARTIE D'UNE VALEUR FAITE DE PARTIES (`Forme::Parties`) : sa cle dans la valeur, son libelle, sa forme, et si elle
/// est de toujours (sinon, la valeur choisie d'une autre partie l'ouvre).
///
/// Partie d'une valeur faite de parties : le type et les dates d'un préavis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Partie {
    pub cle: &'static str,
    pub libelle: Affiche,
    pub forme: Forme,
    pub toujours: bool,
}

/// LES PARTIES DU PREAVIS D'UNE FIN DE CONTRAT (`engagement::saisie::Preavis`, S21.G00.62.006 a 008) : son type, au
/// choix parmi ceux qui se saisissent (`droit::preavis::TypePreavis`), puis son debut et sa fin quand le type en a.
pub const PARTIES_DU_PREAVIS: &[Partie] = &[
    Partie { cle: "type", libelle: Affiche::new("Type"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "debut", libelle: Affiche::new("Du"), forme: Forme::Date, toujours: false },
    Partie { cle: "fin", libelle: Affiche::new("Au"), forme: Forme::Date, toujours: false },
];

/// LES PARTIES D'UN CONGE PRIS (`engagement::saisie::CongePris`) : son premier et son dernier jour.
pub const PARTIES_D_UN_CONGE_PRIS: &[Partie] = &[
    Partie { cle: "debut", libelle: Affiche::new("Du"), forme: Forme::Date, toujours: true },
    Partie { cle: "fin", libelle: Affiche::new("Au"), forme: Forme::Date, toujours: true },
];

/// UNE FORME S'ECRIT PAR SON MOT (`Forme::mot`) : la page et le LLM la lisent ainsi ; les valeurs d'une liste fermee
/// s'ecrivent a cote (`ChampEcrit.choix`).
impl serde::Serialize for Forme {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.mot())
    }
}

/// LES VALEURS D'UNE LISTE FERMEE (`Forme::Choix`, `Forme::PlusieursChoix`), tirees du type qui lit le champ (`socle::liste::ListeFermee`) : elle
/// ne se fabrique que par lui (`de`), jamais d'une liste ecrite a cote.
#[derive(Clone, Copy)]
pub struct ListeDeChoix(fn() -> R<Vec<Choix>>);

impl ListeDeChoix {
    /// Les valeurs du type `T`, chacune son code et son libelle.
    pub const fn de<T: socle::liste::ListeFermee>() -> ListeDeChoix {
        ListeDeChoix(ecrits::<T>)
    }

    /// Les valeurs, ecrites.
    pub(crate) fn ecrites(self) -> R<Vec<Choix>> {
        (self.0)()
    }
}

/// Une liste fermee s'ecrit par ses valeurs, chacune son code et son libelle.
impl serde::Serialize for ListeDeChoix {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.ecrites().map_err(|m| serde::ser::Error::custom(m))?.serialize(s)
    }
}

/// Deux listes sont la meme si elles viennent du meme type.
impl PartialEq for ListeDeChoix {
    fn eq(&self, autre: &ListeDeChoix) -> bool {
        std::ptr::fn_addr_eq(self.0, autre.0)
    }
}

impl Eq for ListeDeChoix {}

impl std::fmt::Debug for ListeDeChoix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ListeDeChoix")
    }
}

/// Les valeurs du type `T`, ecrites.
pub(crate) fn ecrits<T: socle::liste::ListeFermee>() -> R<Vec<Choix>> {
    T::TOUTES.iter().map(|v| Ok(Choix::de(v.code()?, v.libelle()?))).collect()
}

impl Forme {
    pub fn mot(self) -> &'static str {
        match self {
            Forme::Texte => "texte",
            Forme::TextePropose => "texte_propose",
            Forme::TexteLong => "texte_long",
            Forme::OuiNon => "oui_non",
            Forme::Nombre => "nombre",
            Forme::Montant => "montant",
            Forme::Taux => "taux",
            Forme::Mois => "mois",
            Forme::Periode => "periode",
            Forme::Date => "date",
            Forme::DateOuJourEtMois => "date_ou_jour_et_mois",
            Forme::Jours => "jours",
            Forme::Liste => "liste",
            Forme::Quantite => "quantite",
            Forme::Lignes => "lignes",
            Forme::Objet => "objet",
            Forme::Choix(_) => "choix",
            Forme::PlusieursChoix(_) => "plusieurs_choix",
            Forme::ChoixRendu => "choix_rendu",
            Forme::PlusieursChoixRendus => "plusieurs_choix_rendus",
            Forme::Parties(_) => "parties",
            Forme::Rangees => "rangees",
            Forme::Html => "html",
            Forme::Fichier(_) => "fichier",
            Forme::Fichiers => "fichiers",
            Forme::Dossier => "dossier",
            Forme::MotDePasse => "mot_de_passe",
            Forme::Captures => "captures",
        }
    }

    /// Les valeurs d'une liste fermee, ecrites ; aucune pour une autre forme.
    fn choix(self) -> R<Option<Vec<Choix>>> {
        match self {
            Forme::Choix(c) | Forme::PlusieursChoix(c) => Ok(Some(c.ecrites()?)),
            Forme::Texte | Forme::TextePropose | Forme::TexteLong | Forme::OuiNon | Forme::Nombre | Forme::Montant | Forme::Taux | Forme::Mois | Forme::Periode | Forme::Date | Forme::DateOuJourEtMois | Forme::Jours | Forme::Liste | Forme::Quantite | Forme::Lignes | Forme::Objet | Forme::ChoixRendu | Forme::PlusieursChoixRendus | Forme::Parties(_) | Forme::Rangees | Forme::Html | Forme::Fichier(_) | Forme::Fichiers | Forme::Dossier | Forme::MotDePasse | Forme::Captures => Ok(None),
        }
    }

    /// Les types de media qu'un fichier admet ; aucun pour une autre forme.
    pub(crate) fn admis(self) -> Option<&'static [&'static str]> {
        match self {
            Forme::Fichier(a) => Some(a),
            Forme::Texte | Forme::TextePropose | Forme::TexteLong | Forme::OuiNon | Forme::Nombre | Forme::Montant | Forme::Taux | Forme::Mois | Forme::Periode | Forme::Date | Forme::DateOuJourEtMois | Forme::Jours | Forme::Liste | Forme::Quantite | Forme::Lignes | Forme::Objet | Forme::Choix(_) | Forme::PlusieursChoix(_) | Forme::ChoixRendu | Forme::PlusieursChoixRendus | Forme::Parties(_) | Forme::Rangees | Forme::Html | Forme::Fichiers | Forme::Dossier | Forme::MotDePasse | Forme::Captures => None,
        }
    }

    /// LA FORME D'UNE CASE DE LA CARTE, tiree du type de son champ (`engagement::saisie::Carte`) : un jour se choisit
    /// dans le calendrier, un nombre se tape, un oui-non se coche, une fiche (salarie, spectacle, metier, etablissement)
    /// se choisit dans ce que sa case offre (`choix`) ; les lignes sont des lignes (`rubriques[].cles` de la route
    /// formes-des-rubriques) ; les conges pris sont des rangees, le preavis a ses parties, une autre valeur composee est un objet. Chaque champ y est classe : un
    /// champ neuf de la carte ne compile pas tant que sa forme n'est pas dite. C'est la seule declaration de la forme d'une
    /// case de la carte.
    pub const fn de_la_case(c: engagement::saisie::Champ) -> Forme {
        use engagement::saisie::Champ as C;
        match c {
            C::Debut | C::Fin | C::DatePaiement | C::NotificationRupture | C::EngagementLicenciement | C::SignatureConvention | C::DernierJourPaye | C::DateModification | C::CongeParentalPartiel | C::FinDApprentissage | C::FinDeProfessionnalisation => Forme::Date,
            C::QuotiteContrat
            | C::QuotiteReference
            | C::PeriodeEssaiJours
            | C::Jours
            | C::HeuresDePresence
            | C::HeuresSupplementaires
            | C::HeuresSupplementairesA50
            | C::HeuresComplementaires
            | C::HeuresEnPlusAvant
            | C::HeuresEnPlusAvantA50
            | C::PreavisMois
            | C::JoursContrat => Forme::Nombre,
            C::SalaireMensuel | C::GratificationHoraire | C::IndemniteLicenciement | C::SalaireReconstitue => Forme::Montant,
            C::FauteGrave | C::EnDroitALaRetraite | C::PreavisNonEffectue | C::PrecariteDue | C::BacPro | C::Importe => Forme::OuiNon,
            C::Salarie | C::Spectacle | C::Etablissement | C::Metier | C::Niveau | C::MotifRupture | C::Transaction | C::ModeleContrat | C::Nature | C::MotifRecours | C::AnneeDApprentissage | C::DiplomePrepare => {
                Forme::ChoixRendu
            }
            C::Lieu => Forme::TextePropose,
            C::Numero
            | C::ModaliteTempsTravail
            | C::Emploi
            | C::PcsEse
            | C::CodeEmploiFt
            | C::Statut
            | C::StatutConventionnel
            | C::StatutCategorielRc
            | C::EmploiAffichage
            | C::PersonneRemplacee
            | C::RepartitionHoraire
            | C::ClausesParticulieres
            | C::PrecaritePourquoi => Forme::Texte,
            C::Lignes => Forme::Lignes,
            C::Preavis => Forme::Parties(PARTIES_DU_PREAVIS),
            C::CongesPris => Forme::Rangees,
            C::Primes | C::Avant | C::Valide => Forme::Objet,
        }
    }

    /// LA FORME D'UNE CLE D'UNE LIGNE DE PAIE (`engagement::ligne::Cle`) : ses jours (`dates`, et ceux des mois suivants,
    /// `planning`) se cochent dans le calendrier, ses nombres se tapent, ses cases de frais se cochent, son genre et son
    /// lieu hors de la metropole se choisissent dans ce que la route etat rend de sa rubrique.
    pub fn de_la_cle(c: engagement::ligne::Cle) -> Forme {
        use engagement::ligne::Cle as C;
        match c {
            C::Dates | C::Planning => Forme::Jours,
            C::Quantite => Forme::Quantite,
            C::Heures => Forme::Nombre,
            C::TauxMajoration => Forme::Taux,
            C::Taux | C::Base | C::Montant => Forme::Montant,
            C::Cases => Forme::Liste,
            C::Rubrique | C::Genre | C::Territoire | C::Pays | C::Affectation | C::Majore | C::MoisRappele => Forme::ChoixRendu,
            C::Lieu => Forme::TextePropose,
        }
    }
}

/// Un champ de la charge : son nom, ce que l'ecran en montre (`libelle`) et sa forme, son sens pour le LLM.
#[derive(Clone, Copy, Debug)]
pub struct Champ {
    pub nom: &'static str,
    pub libelle: Affiche,
    pub forme: Forme,
    pub sens: &'static str,
}

/// Un champ de la charge, tel que le catalogue l'ecrit.
#[derive(serde::Serialize)]
pub struct ChampEcrit {
    nom: &'static str,
    libelle: &'static str,
    forme: Forme,
    #[serde(skip_serializing_if = "Option::is_none")]
    choix: Option<Vec<Choix>>,
    /// Les types de media qu'un fichier admet (`Forme::Fichier`).
    #[serde(skip_serializing_if = "Option::is_none")]
    admis: Option<&'static [&'static str]>,
    sens: &'static str,
    /// Vrai : la route ne se fait pas sans lui (son type n'est pas `Option`).
    obligatoire: bool,
}

impl Champ {
    pub fn ecrit(&self, obligatoire: bool) -> R<ChampEcrit> {
        Ok(ChampEcrit { nom: self.nom, libelle: self.libelle.texte(), forme: self.forme, choix: self.forme.choix()?, admis: self.forme.admis(), sens: self.sens, obligatoire })
    }
}

/// LES CASES D'UNE CARTE, chacune dite une fois : son libelle et sa forme ; celles que toute nature laisse facultatives ;
/// et par nature, ce qu'elle exige et ce qu'elle a de plus. Tirees du type (`engagement::carte::CarteValide::cases_de`).
///
/// Cases de la carte : les cases d'une carte, chacune une fois, et ce que chaque nature en exige.
#[derive(serde::Serialize)]
pub struct CasesDeLaCarte {
    cases: Vec<CaseDuCatalogue>,
    facultatives_partout: Vec<&'static str>,
    natures: Vec<NatureAuCatalogue>,
}

#[derive(serde::Serialize)]
struct CaseDuCatalogue {
    cle: &'static str,
    libelle: &'static str,
    forme: Forme,
}

#[derive(serde::Serialize)]
struct NatureAuCatalogue {
    nature: NatureDeContrat,
    obligatoires: Vec<&'static str>,
    facultatives: Vec<&'static str>,
}

impl CasesDeLaCarte {
    /// Celles d'une fiche dont la charge porte les changements d'une carte ; `None` pour une autre.
    fn de(charge: &ChargeDuType) -> Option<CasesDeLaCarte> {
        if !charge.champs.iter().any(|c| c.carte) {
            return None;
        }
        // Les cases d'une nature, et celles qu'un de ses motifs de recours ajoute, facultatives.
        let siennes = |n: NatureDeContrat| CarteValide::cases_de(n).iter().copied().chain(CarteValide::du_motif_de(n).iter().map(|c| (*c, Exige::Facultatif)));
        let mut toutes: Vec<CaseDeCarte> = Vec::new();
        for (c, _) in NatureDeContrat::TOUTES.iter().flat_map(|n| siennes(*n)) {
            if !toutes.contains(&c) {
                toutes.push(c);
            }
        }
        let cles = |n: NatureDeContrat, exige: Exige| -> Vec<&'static str> { toutes.iter().filter(|c| siennes(n).any(|(k, e)| k == **c && e == exige)).map(|c| c.nom()).collect() };
        let facultatives: Vec<Vec<&'static str>> = NatureDeContrat::TOUTES.iter().map(|n| cles(*n, Exige::Facultatif)).collect();
        let facultatives_partout: Vec<&'static str> = toutes.iter().map(|c| c.nom()).filter(|cle| facultatives.iter().all(|f| f.contains(cle))).collect();
        let natures = NatureDeContrat::TOUTES
            .iter()
            .zip(facultatives)
            .map(|(n, f)| NatureAuCatalogue { nature: *n, obligatoires: cles(*n, Exige::Obligatoire), facultatives: f.into_iter().filter(|c| !facultatives_partout.contains(c)).collect() })
            .collect();
        let cases = toutes.iter().map(|c| CaseDuCatalogue { cle: c.nom(), libelle: engagement::carte::libelle(*c), forme: Forme::de_la_case(*c) }).collect();
        Some(CasesDeLaCarte { cases, facultatives_partout, natures })
    }

    fn en_texte(&self) -> String {
        let cases: Vec<String> = self.cases.iter().map(|c| format!("{} ({}, {})", c.cle, c.libelle, c.forme.mot())).collect();
        let mut t = format!("  Cases d'une carte : {}\n  Facultatives partout : {}\n", cases.join(" ; "), self.facultatives_partout.join(", "));
        for n in &self.natures {
            t.push_str(&format!("  Carte {} : obligatoires {}", n.nature, n.obligatoires.join(", ")));
            if !n.facultatives.is_empty() {
                t.push_str(&format!(" ; facultatives {}", n.facultatives.join(", ")));
            }
            t.push('\n');
        }
        t
    }
}

/// LA FICHE D'UNE ROUTE TELLE QUE LE CATALOGUE L'ECRIT (`moteur routes --json`, la route `routes`) : ce que le LLM et
/// `js/avance.js` en lisent.
#[derive(serde::Serialize)]
pub struct FicheEcrite {
    nom: &'static str,
    geste: &'static str,
    charge: Vec<ChampEcrit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    carte: Option<CasesDeLaCarte>,
    exemple: Charge,
    rend: &'static str,
    acte: &'static str,
    avance: bool,
    ecran: Option<&'static str>,
    affichage: &'static str,
}

/// Le catalogue entier, tel que `moteur routes --json` l'imprime.
#[derive(serde::Serialize)]
struct CatalogueEcrit {
    routes: Vec<FicheEcrite>,
}

/// LA FICHE D'UNE ROUTE.
#[derive(Clone, Copy, Debug)]
pub struct Fiche {
    pub route: Route,
    /// Le geste, en une phrase breve.
    pub geste: &'static str,
    /// Sa charge : `&Type::CHARGE`, celle que la route declare (`charge!`).
    pub charge: &'static ChargeDuType,
    /// Une charge que la route accepte sur une compagnie de test (`tests/fichiers/routes.rs`), en JSON.
    pub exemple: &'static str,
    pub rend: &'static str,
    pub acte: Acte,
    /// La place, en caracteres, de la phrase que la route rend pour l'affichage (`phrase`) ; 0 : elle n'en rend pas.
    pub phrase: usize,
    /// Ou la route se voit a l'ecran, et si elle est avancee.
    pub ecran: Ecran,
}

impl Fiche {
    /// Le nom de la route.
    pub const fn nom(&self) -> &'static str {
        self.route.nom()
    }

    /// La fiche telle que le catalogue l'ecrit. Un exemple qui n'est pas une charge est un defaut du logiciel.
    pub fn ecrite(&self) -> R<FicheEcrite> {
        let exemple = socle::forme::lire_texte(self.exemple, socle::du_logiciel!("L'exemple d'une route n'est pas une charge."))
            .map_err(|m| m.reclasser(Classe::DefautDuLogiciel))?;
        Ok(FicheEcrite {
            nom: self.nom(),
            geste: self.geste,
            charge: self.charge.champs.iter().map(|c| c.champ.ecrit(c.obligatoire)).collect::<R<_>>()?,
            carte: CasesDeLaCarte::de(self.charge),
            exemple,
            rend: self.rend,
            acte: self.acte.mot_ecrit(),
            avance: self.ecran.avance(),
            ecran: self.ecran.place().map(Place::nom),
            affichage: self.ecran.mot(),
        })
    }

    pub fn en_texte(&self) -> R<String> {
        let place = self.ecran.place().map(|p| format!(" ; écran : {}", p.nom()));
        let mut t = format!("{} : {}\n  Acte : {}{}\n", self.nom(), self.geste, self.acte.mot(), place.into_iter().collect::<String>());
        if !self.charge.champs.is_empty() {
            t.push_str("  Charge :\n");
        }
        for ChampDuType { champ: c, obligatoire, .. } in self.charge.champs {
            let admis = match c.forme.admis() {
                Some(a) => format!(" (un fichier : {})", a.join(", ")),
                None => String::new(),
            };
            // Une liste fermee se lit telle que l'ecran la propose : chaque code et son libelle.
            let choix = match c.forme.choix()? {
                Some(v) => format!(" ; au choix : {}", v.iter().map(|x| format!("{} ({})", x.code(), x.libelle())).collect::<Vec<_>>().join(", ")),
                None => String::new(),
            };
            t.push_str(&format!("    {} ({}{}) : {}{}{}\n", c.nom, c.forme.mot(), if *obligatoire { "" } else { ", facultatif" }, c.sens, admis, choix));
        }
        if let Some(c) = CasesDeLaCarte::de(self.charge) {
            t.push_str(&c.en_texte());
        }
        t.push_str(&format!("  Exemple : echo '{{\"route\":\"{}\",\"charge\":{}}}' | moteur route\n", self.nom(), self.exemple));
        t.push_str(&format!("  Rend : {}\n", self.rend));
        Ok(t)
    }
}

/// La fiche de `nom` dans `fiches`, si elle y est.
pub fn dans(fiches: &[Fiche], route: Route) -> Option<Fiche> {
    fiches.iter().find(|f| f.route == route).copied()
}

/// La route du catalogue, pour la page (l'acte d'une route, ce qui est avance) : avec `avance`, ce que
/// `moteur routes --json` imprime.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Routes,
        geste: "Dire les routes : leur fiche, le chemin simple d'abord.",
        charge: &ChargeDuCatalogue::CHARGE,
        exemple: r#"{"avance": true}"#,
        rend: "routes : la fiche de chaque route (nom, geste, charge, exemple, rend, acte, avance), ou de celles que noms nomme",
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::LectureAvancee,
    },
    Fiche {
        route: Route::PlanDesRoutes,
        geste: "Dire où chaque route se voit, et son acte.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "routes : nom, acte, avance, ecran ; portes : celles que la page appelle d'elle-même ; menu : celui de la \
            Configuration",
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::LectureAvancee,
    },
    Fiche {
        route: Route::MotsDeLaPage,
        geste: "Dire les mots communs de la page : ses boutons, ses tiroirs, ses boîtes.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "mots_communs : chacun sous sa clé (« fiche_annuler » : Annuler, « avance » : Avancé…) ; la fenêtre les pose dans ses pages avec sa cale, une page du site les lit ici",
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Lecture,
    },
];

/// LES MOTS COMMUNS DE LA PAGE (`mots-de-la-page`) : chacun sous sa cle.
///
/// Mots communs de la page : les mots que toute page dit sans qu'une route les rende : « Annuler », « Compris », «
/// Avancé », « Historique des valeurs »… ; la fenêtre les pose avec sa cale, `window.MOTS`, et une page du site les
/// demande à la route `mots-de-la-page` ; leur liste : `routes::ouverture::mots_de_la_page`.
#[derive(serde::Serialize)]
struct MotsDeLaPage {
    mots_communs: std::collections::BTreeMap<&'static str, &'static str>,
}

impl Dite for MotsDeLaPage {}

/// OU CHAQUE ROUTE SE VOIT, ET SON ACTE (`plan-des-routes`) : ce que la page lit en s'ouvrant pour poser ses portes. La
/// charge d'une route, et le reste de sa fiche, se lisent quand un geste l'appelle (`routes` avec `noms`) : AGENTS,
/// « On ne charge que ce qu'on ouvre ».
///
/// Route au plan : ce que la page sait d'une route sans sa fiche : son nom, son acte, sa place, si elle est hors du
/// chemin simple, et la sorte de son écran ; la fiche entière, la route `routes` la rend quand un geste l'appelle.
#[derive(serde::Serialize)]
struct RouteAuPlan {
    nom: &'static str,
    acte: &'static str,
    avance: bool,
    ecran: Option<&'static str>,
    affichage: &'static str,
}

/// Ce que rend `plan-des-routes`.
#[derive(serde::Serialize)]
struct LePlan {
    routes: Vec<RouteAuPlan>,
    portes: PortesDeLaPage,
    menu: Vec<GroupeAuMenu>,
}

/// LE MENU DE LA CONFIGURATION : ses groupes et leurs pages, dans leur ordre (`droit::page`) ; la page le pose tel quel
/// (`poserLeMenuDeLaConfiguration`, `js/configuration.js`).
#[derive(serde::Serialize)]
struct GroupeAuMenu {
    titre: &'static str,
    pages: Vec<PageAuMenu>,
}

/// Une page du menu : la cle de son onglet, son titre, sa place, celle (`ecran`) des routes qui s'y voient, et les noms
/// qu'une phrase lui donne, chacun un lien.
#[derive(serde::Serialize)]
struct PageAuMenu {
    cle: &'static str,
    titre: &'static str,
    place: &'static str,
    noms: Vec<&'static str>,
}

fn menu_de_la_configuration() -> Vec<GroupeAuMenu> {
    let page = |p: PageDeLaConfiguration| PageAuMenu { cle: p.onglet(), titre: p.titre(), place: p.nom(), noms: p.noms() };
    droit::page::GroupeDuMenu::TOUS.iter().map(|g| GroupeAuMenu { titre: g.titre(), pages: g.pages().map(page).collect() }).collect()
}

/// LES PORTES DE LA PAGE : les routes que la page appelle d'elle-même, et elles seules. `plan-des-routes` est la seule
/// route que la page nomme ; toute autre lui est donnée par une réponse : ici, celles qu'elle appelle sans qu'un écran
/// les lui donne (ouvrir la compagnie, relire l'état après une écriture, un mois, une liste qu'on ouvre…) ; ailleurs,
/// celles d'un écran (les pièces du mois, les routes des cartes, un geste, une lecture). Le garde « chaque route se
/// clique » refuse un appel qu'aucune réponse n'a donné (`atelier/outils/garde/cliquable.js`).
#[derive(serde::Serialize)]
struct PortesDeLaPage {
    /// Ce que la page lit en s'ouvrant (`demarrage`), puis l'écran d'un mois qu'on ouvre (`mois`).
    demarrage: Route,
    mois: Route,
    /// L'état de la compagnie, relu après une écriture.
    etat: Route,
    /// La fiche des routes qu'un geste appelle (`routes`, avec `noms`).
    routes: Route,
    /// Les choix d'une liste qu'on ouvre ou qu'on tape, ce que le moteur propose pour une case, la forme et l'origine
    /// d'une rubrique qu'une ligne prend.
    liste: Route,
    propositions: Route,
    formes_des_rubriques: Route,
    d_ou_vient_la_rubrique: Route,
    /// Une valeur d'une fiche qu'on écrit : la redite d'une valeur qui ne se lit plus (la demande, elle, vient du geste
    /// `redire` d'une réponse).
    enregistrer_fiche: Route,
    /// Une fiche qu'on ouvre (`fiche`), et celles qu'une compagnie fictive relève.
    fiche: Route,
    fiches_relever: Route,
    /// Les écrans qu'un onglet ou un bouton du bandeau ouvre : la grille des mois, les exports, l'exercice à clore,
    /// « Un problème, une idée ? », le conseil du jour.
    historique: Route,
    exports_ecran: Route,
    exercices: Route,
    signalements: Route,
    conseil_du_jour: Route,
    /// La boîte de l'ouverture, et « Pour démarrer » dessous ou en tête de Configuration › Employeur.
    bienvenue: Route,
    rappels: Route,
    pour_demarrer: Route,
    /// Le suivi d'un dépôt réel qui vient de partir, et les courriels d'une compagnie fictive.
    suivre_depot: Route,
    courriels_fictifs: Route,
    /// À la page du premier mot de passe, le poser.
    mot_de_passe_changer: Route,
    /// À la page du mot de passe, l'oublier : le coffre s'efface et la compagnie demande un mot de passe neuf.
    mot_de_passe_oublie: Route,
    /// Au pied, à l'accueil comme dans une compagnie : où en est la recherche de la mise à jour, relue quand elle le dit.
    maj: Route,
}

const PORTES: PortesDeLaPage = PortesDeLaPage {
    demarrage: Route::Demarrage,
    mois: Route::Mois,
    etat: Route::Etat,
    routes: Route::Routes,
    liste: Route::Liste,
    propositions: Route::Propositions,
    formes_des_rubriques: Route::FormesDesRubriques,
    d_ou_vient_la_rubrique: Route::DOuVientLaRubrique,
    enregistrer_fiche: Route::EnregistrerFiche,
    fiche: Route::Fiche,
    fiches_relever: Route::FichesRelever,
    historique: Route::Historique,
    exports_ecran: Route::ExportsEcran,
    exercices: Route::Exercices,
    signalements: Route::Signalements,
    conseil_du_jour: Route::ConseilDuJour,
    bienvenue: Route::Bienvenue,
    rappels: Route::Rappels,
    pour_demarrer: Route::PourDemarrer,
    suivre_depot: Route::SuivreDepot,
    courriels_fictifs: Route::CourrielsFictifs,
    mot_de_passe_changer: Route::MotDePasseChanger,
    mot_de_passe_oublie: Route::MotDePasseOublie,
    maj: Route::MajRecherche,
};

impl Dite for LePlan {}

crate::declaration::charge! {
    /// La charge de `routes` : toutes les routes (`avance`), ou le chemin simple.
    struct ChargeDuCatalogue {
        avance: Option<bool> = crate::declaration::dit("Toutes les routes", "vrai : toutes les routes, les avancées comprises"),
        noms: Option<Vec<Route>> = crate::declaration::dit("Routes", "les routes dont on veut la fiche, et elles seules"),
    }
}

/// Ce que rend `routes` : la fiche de chaque route.
#[derive(serde::Serialize)]
struct LeCatalogue {
    routes: Vec<FicheEcrite>,
}

impl Dite for LeCatalogue {}

/// `routes` : le catalogue, ce que `moteur routes --json` imprime. Il ne porte sur aucune compagnie.
pub fn route(route: Route, charge: &Charge) -> R<Rendu> {
    match route {
        Route::Routes => {
            let catalogue: LeCatalogue = le_catalogue(charge.lire()?)?;
            en_json(catalogue)
        }
        Route::PlanDesRoutes => {
            let crate::SansCharge {} = charge.lire()?;
            let routes: Vec<RouteAuPlan> = catalogue()
                .iter()
                .map(|f| RouteAuPlan { nom: f.nom(), acte: f.acte.mot_ecrit(), avance: f.ecran.avance(), ecran: f.ecran.place().map(Place::nom), affichage: f.ecran.mot() })
                .collect();
            en_json(LePlan { routes, portes: PORTES, menu: menu_de_la_configuration() })
        }
        Route::MotsDeLaPage => {
            let crate::SansCharge {} = charge.lire()?;
            let mots = crate::ouverture::mots_de_la_page();
            en_json(MotsDeLaPage { mots_communs: mots })
        }
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

fn le_catalogue(c: ChargeDuCatalogue) -> R<LeCatalogue> {
    let fiches: Vec<Fiche> = match &c.noms {
        Some(noms) => catalogue().into_iter().filter(|f| noms.contains(&f.route)).collect(),
        None => catalogue().into_iter().filter(|f| c.avance == Some(true) || !f.ecran.avance()).collect(),
    };
    Ok(LeCatalogue { routes: fiches.iter().map(Fiche::ecrite).collect::<R<_>>()? })
}

/// Les modules dont les routes portent leur fiche, dans l'ordre du catalogue : l'ordre ou leurs exemples se jouent.
pub const FICHES: [&[Fiche]; 49] = [
    crate::engagement::ROUTES,
    crate::etat_garde::ROUTES,
    crate::mois::ROUTES,
    crate::convention_du_metier::ROUTES,
    crate::explication::ROUTES,
    crate::propositions::ROUTES,
    crate::liste::ROUTES,
    crate::convention::ROUTES,
    crate::etapes::ROUTES,
    crate::imprevus::ROUTES,
    crate::dossier_salarie::ROUTES,
    crate::contrats::ROUTES,
    crate::modeles_contrat::ROUTES,
    crate::depots::ROUTES,
    crate::documents::ROUTES,
    crate::coffre::ROUTES,
    crate::drive::ROUTES,
    crate::import::ROUTES,
    crate::archives::ROUTES,
    crate::libelles_courts::ROUTES,
    crate::historique::ROUTES,
    crate::trop_percu::ROUTES,
    crate::journal_des_gestes::ROUTES,
    crate::fiches::ROUTES,
    crate::identite::ROUTES,
    crate::metiers::ROUTES,
    crate::rubriques::ROUTES,
    crate::plan_comptable::ROUTES,
    crate::assistant::ROUTES,
    crate::bulletin::ROUTES,
    crate::gestes::organismes::ROUTES,
    crate::filet::ROUTES,
    crate::partis_et_revenus::ROUTES,
    crate::ouverture::ROUTES,
    crate::ouverture::liste_des_fiches::ROUTES,
    crate::redire::ROUTES,
    crate::rappels::ROUTES,
    crate::gestes::conseils::ROUTES,
    crate::gestes::ouverture::ROUTES,
    crate::obligations::ROUTES,
    crate::accueil::ajout::ROUTES,
    // Reprendre une compagnie de son Drive, a l'accueil : avant les autres routes de l'accueil.
    crate::accueil::drive::ROUTES,
    crate::accueil::deplacement::ROUTES,
    crate::accueil::droits_des_pieces::ROUTES,
    crate::accueil::conventions_prises::ROUTES,
    crate::accueil::relecture_des_contrats::ROUTES,
    crate::accueil::simulation::ROUTES,
    crate::accueil::ROUTES,
    ROUTES,
];

/// CHAQUE ROUTE DU CATALOGUE A SA FICHE, UNE SEULE, qui dit son geste et ce qu'elle rend ; une route de l'atelier n'en a
/// pas, et une fiche qui se montre comme une lecture n'ecrit pas. Sinon, rien ne se compile.
const _: () = {
    let mut fiches = [0; Route::TOUTES.len()];
    let mut i = 0;
    while i < FICHES.len() {
        let mut j = 0;
        while j < FICHES[i].len() {
            let f = &FICHES[i][j];
            assert!(!f.ecran.ne_fait_que_lire() || matches!(f.acte, Acte::Lit), "une route qui ecrit se montre comme une lecture");
            assert!(!f.geste.is_empty() && !f.rend.is_empty(), "une fiche dit son geste et ce que la route rend");
            fiches[f.route as usize] += 1;
            j += 1;
        }
        i += 1;
    }
    let mut r = 0;
    while r < Route::TOUTES.len() {
        let route = Route::TOUTES[r];
        assert!(fiches[route as usize] == route.au_catalogue() as usize, "une route du catalogue a une fiche, une seule ; une route de l'atelier n'en a pas");
        r += 1;
    }
};

/// LE CATALOGUE : toutes les routes, d'une compagnie et de l'installation, chacune une fois, dans l'ordre des modules.
pub fn catalogue() -> Vec<Fiche> {
    FICHES.iter().flat_map(|l| l.iter().copied()).collect()
}

/// L'EXEMPLE DE CHAQUE CHAMP DE LA CHARGE DE `route`, quand c'est un mot ou un nombre : ce que montre sa case vide.
pub(crate) fn exemples_de(route: Route) -> std::collections::BTreeMap<String, String> {
    let Some(fiche) = FICHES.iter().flat_map(|l| l.iter()).find(|f| f.route == route) else { return Default::default() };
    let exemple: socle::forme::Objet = match socle::forme::lire_texte(fiche.exemple, socle::du_logiciel!("L'exemple d'une route n'est pas une charge.")) {
        Ok(o) => o,
        Err(m) => unreachable!("l'exemple de la route {} n'est pas une charge : {}", route.nom(), m.phrase),
    };
    let cases = socle::ecriture::ValeurDeCase::de(&exemple).and_then(|v| v.cases()).into_iter().flatten();
    cases.filter_map(|(cle, v)| Some((cle, v?.ecrite().mot()?.to_string()))).collect()
}

/// `moteur routes [NOM] [--avance] [--json]` : le catalogue en texte (les ecrans et les lectures du chemin simple : un geste se
/// lit sur l'ecran qui le rend, avec sa commande ; toutes avec `--avance`), en JSON
/// (toutes : chaque fiche porte `avance`), ou la fiche entiere d'une route.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let args = socle::ligne::textes(args);
    // Une option que `routes` ne prend pas se refuse, comme a `moteur route` (code 2) : sa valeur se lirait comme un nom.
    if let Some(o) = args.iter().find(|a| a.starts_with("--") && !["--json", "--avance"].contains(&a.as_str())) {
        eprintln!("option inconnue : {} (moteur routes [NOM] [--avance] [--json] ; --racine et --date sont de moteur route)", o);
        return ExitCode::from(2);
    }
    // Les referentiels : ceux de l'installation du programme, comme a `moteur route` ; les natures d'une carte s'y lisent.
    if let Err(e) = compagnie::installation::fixer_le_code() {
        eprintln!("{}", e.en_lignes());
        return ExitCode::FAILURE;
    }
    let json = args.iter().any(|a| a == "--json");
    let avance = args.iter().any(|a| a == "--avance");
    let nom = args.iter().find(|a| !a.starts_with("--"));
    let tout = catalogue();
    if let Some(nom) = nom {
        let Some(f) = Route::lire(nom).and_then(|r| dans(&tout, r)) else {
            eprintln!("route inconnue : {} (moteur routes --avance les dit toutes)", nom);
            return ExitCode::from(2);
        };
        let ecrite = if json { f.ecrite().map(|e| format!("{}\n", socle::ecriture::json_en_ligne(&e))) } else { f.en_texte() };
        match ecrite {
            Ok(t) => dire_sans_ligne!("{}", t),
            Err(e) => {
                eprintln!("{}", e.en_lignes());
                return ExitCode::FAILURE;
            }
        }
        return ExitCode::SUCCESS;
    }
    if json {
        return match catalogue().iter().map(Fiche::ecrite).collect::<R<Vec<_>>>() {
            Ok(routes) => {
                dire!("{}", socle::ecriture::json_en_ligne(&CatalogueEcrit { routes }));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{}", e.en_lignes());
                ExitCode::FAILURE
            }
        };
    }
    let montrees: Vec<&Fiche> = tout.iter().filter(|f| avance || !(f.ecran.avance() || matches!(f.ecran, Ecran::Geste(_)))).collect();
    dire!("Jouer : echo '{{\"route\":NOM,\"charge\":{{…}}}}' | moteur route. Sa fiche : moteur routes NOM. Un geste se lit sur l'écran qui le rend, avec sa commande.");
    // Par ecran, chacun dit une fois, dans l'ordre du catalogue.
    let ecran = |f: &Fiche| match f.ecran.place() {
        Some(p) => p.nom(),
        None => "Partout",
    };
    let mut ecrans: Vec<&'static str> = Vec::new();
    for e in montrees.iter().map(|f| ecran(f)) {
        if !ecrans.contains(&e) {
            ecrans.push(e);
        }
    }
    for e in ecrans {
        dire!("\n{}", e);
        for f in montrees.iter().filter(|f| ecran(f) == e) {
            let acte = match f.acte {
                Acte::Lit => String::new(),
                autre => format!(" ({})", autre.mot()),
            };
            dire!("  {}{} : {}", f.nom(), acte, f.geste);
        }
    }
    let cachees = tout.len() - montrees.len();
    if cachees > 0 {
        dire!("\n{} autres, les gestes et les routes avancées : moteur routes --avance", cachees);
    }
    ExitCode::SUCCESS
}
