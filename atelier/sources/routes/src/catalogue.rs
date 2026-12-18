//! LA FICHE D'UNE ROUTE ET LE CATALOGUE (`moteur routes`). Chaque route porte sa fiche dans la liste `ROUTES` de son
//! module : le geste qu'elle sert, sa charge et un exemple, ce qu'elle rend, ses refus et quoi corriger, si elle lit,
//! ecrit ou engage, si elle est « avancee », et la place des phrases qu'elle rend. La page et le LLM passent par les memes
//! routes ; le catalogue est leur documentation, tiree du code : celles d'une compagnie et celles de l'installation
//! (`accueil`). Les routes de l'atelier (l'horloge du banc, la route d'essai qui tombe) n'y sont pas.

use engagement::carte::{CarteValide, Exige, NatureDecrite};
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
        Propositions = "propositions",
        Liste = "liste",
        FormesDesRubriques = "formes-des-rubriques",
        CasesDeLaNature = "cases-de-la-nature",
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
        DocumentsPartis = "documents-partis",
        ModelesContrat = "modeles-contrat",
        ModeleContrat = "modele-contrat",
        CopierModeleContrat = "copier-modele-contrat",
        RenommerModeleContrat = "renommer-modele-contrat",
        EcrireParagrapheContrat = "ecrire-paragraphe-contrat",
        AjouterParagrapheContrat = "ajouter-paragraphe-contrat",
        DeplacerParagrapheContrat = "deplacer-paragraphe-contrat",
        SupprimerParagrapheContrat = "supprimer-paragraphe-contrat",
        ApercuModeleContrat = "apercu-modele-contrat",
        SupprimerModeleContrat = "supprimer-modele-contrat",
        ModeleContratParDefaut = "modele-contrat-par-defaut",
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
        CoffreEtat = "coffre-etat",
        GoogleEtat = "google-etat",
        CoffrePoser = "coffre-poser",
        CoffreVerifier = "coffre-verifier",
        CoffreOublier = "coffre-oublier",
        MotDePasseChanger = "mot-de-passe-changer",
        MotDePasseRetirer = "mot-de-passe-retirer",
        MotDePasseAuxActes = "mot-de-passe-aux-actes",
        ClaudeInstaller = "claude-installer",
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
        ImportationDeposer = "importation-deposer",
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
        BulletinModeleApercu = "bulletin-modele-apercu",
        OrganismesContrats = "organismes-contrats",
        OrganismesEnregistrer = "organismes-enregistrer",
        SignalementApercu = "signalement-apercu",
        SignalementEnvoyer = "signalement-envoyer",
        Signalements = "signalements",
        SignalementsLus = "signalements-lus",
        IncidentNavigateur = "incident-navigateur",
        DiagnosticEtat = "diagnostic-etat",
        DiagnosticRegler = "diagnostic-regler",
        IncidentsOublier = "incidents-oublier",
        HistoriqueMois = "historique-mois",
        Historique = "historique",
        Etat = "etat",
        Configuration = "configuration",
        ValeursIllisibles = "valeurs-illisibles",
        MajEtat = "maj-etat",
        CourrielsFictifs = "courriels-fictifs",
        Rappels = "rappels",
        Echeancier = "echeancier",
        PourDemarrer = "pour-demarrer",
        EcheanceFaite = "echeance-faite",
        MessageLu = "message-lu",
        ConseilDuJour = "conseil-du-jour",
        ConseilsSalarie = "conseils-salarie",
        Ouverture = "ouverture",
        ArretObligations = "arret-obligations",
        ArretConnaissance = "arret-connaissance",
        AccidentDeclare = "accident-declare",
        AccidentRecapitulatif = "accident-recapitulatif",
        AttestationDeclare = "attestation-declare",
        Compagnies = "compagnies",
        CompagnieAAjouter = "compagnie-a-ajouter",
        CompagnieAjouter = "compagnie-ajouter",
        CompagnieCouleur = "compagnie-couleur",
        CompagnieRemettreAZero = "compagnie-remettre-a-zero",
        FictivesTelecharger = "fictives-telecharger",
        CompagniesGarder = "compagnies-garder",
        PortableCompleter = "portable-completer",
        PortableRetirer = "portable-retirer",
        LogicielOu = "logiciel-ou",
        LogicielDeplacer = "logiciel-deplacer",
        LogicielRendrePortable = "logiciel-rendre-portable",
        Basculer = "basculer",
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

/// Le nom d'une route : en clair.
impl socle::forme::Citable for Route {
    fn citation(&self) -> socle::forme::Citation {
        socle::forme::Citation::en_clair(self.nom())
    }
}

/// Le nom d'une route est un mot du logiciel : il part en clair chez l'editeur (`socle::masque::en_clair`).
impl serde::Serialize for Route {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        socle::masque::en_clair(self.nom(), s)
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
    /// Le nom d'une route, en clair si c'en est un.
    const MASQUE: crate::declaration::MasqueDuType = crate::declaration::MasqueDuType::Code;
}

/// Ce que fait la route.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Acte {
    /// Elle lit : rien ne s'ecrit.
    Lit,
    /// Elle ecrit le brouillon d'une carte, et rien autour (Leandre, 10/12/2026 : « Un brouillon, c'est un brouillon. Et tant
    /// qu'il est en brouillon, il touche rien de ce qu'il y a autour ») : ni le mois ni l'ouverture ne se refont apres elle
    /// (`crate::refait_ce_qui_l_entoure`) ; ils se refont a la validation, ou quand ils s'affichent.
    Brouillon,
    /// Elle ecrit dans la compagnie ; rien ne part.
    Ecrit,
    /// Un acte reel (un envoi, un depot, une signature) : le mot de passe du logiciel, tape par un humain.
    Engage,
}

impl Acte {
    pub fn mot(self) -> &'static str {
        match self {
            Acte::Lit => "lit",
            Acte::Brouillon => "écrit un brouillon",
            Acte::Ecrit => "écrit",
            Acte::Engage => "engage (le mot de passe du logiciel, tapé par un humain)",
        }
    }

    /// Le mot de l'acte dans une fiche écrite, tel que la page le lit.
    pub fn mot_ecrit(self) -> &'static str {
        match self {
            Acte::Lit => "lit",
            Acte::Brouillon => "brouillon",
            Acte::Ecrit => "ecrit",
            Acte::Engage => "engage",
        }
    }
}

/// CE QUE FAIT LA ROUTE PENDANT QU'UNE VALEUR D'UNE FICHE ATTEND D'ETRE SAISIE DE NOUVEAU (`crate::redire`) : tant que la
/// compagnie n'a pas repondu, rien ne se calcule, ne s'ecrit de soi-meme ni ne part. Le barrage (`redire::barrage`) ne lit
/// que ceci : chaque fiche le dit, une route neuve ne compile pas sans le dire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PendantLaDemande {
    /// Elle se sert : elle lit l'etat de la compagnie sans rien calculer, elle est la demande ou sa reponse, ou elle ne
    /// porte sur aucune compagnie (l'accueil, le catalogue, ecrire au developpeur).
    Servie,
    /// Elle refuse en renvoyant a la demande (`Classe::ValeurARedire`).
    Refusee,
}

/// LES PLACES DE L'ECRAN, telles que la page les nomme : l'onglet, et le sous-onglet de la Configuration. Une place se
/// nomme d'une seule facon, ici ; une fiche ne peut nommer qu'une de ces places.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Paie,
    Fiches,
    /// Configuration › Salariés : la liste que la route rend (`ouverture::liste_des_fiches`).
    Salaries,
    /// Configuration › Spectacles : la liste que la route rend.
    Spectacles,
    Metiers,
    Rubriques,
    PlanComptable,
    Organismes,
    ModelesContrat,
    Identite,
    Coffre,
    Drive,
    Import,
    Historique,
    Exports,
    Signaler,
    Bandeau,
    /// L'accueil : les tuiles des compagnies de ce poste (`accueil::liste`).
    Accueil,
    /// Le « + » de l'accueil : d'où vient la compagnie qu'on ajoute, son nom, ou son Drive (`accueil::ajout`, `accueil::drive`).
    AccueilAjouter,
    /// Sous les tuiles : où est le logiciel, le déplacer (`accueil::deplacement`).
    AccueilLogiciel,
}

impl Place {
    /// Le nom que l'ecran montre (la page le porte en `data-place`).
    pub fn nom(self) -> &'static str {
        match self {
            Place::Paie => "Engagements",
            Place::Fiches => "Configuration › Employeur, Salariés, Spectacles",
            Place::Salaries => "Configuration › Salariés",
            Place::Spectacles => "Configuration › Spectacles",
            Place::Metiers => "Configuration › Métiers",
            Place::Rubriques => "Configuration › Rubriques",
            Place::PlanComptable => "Configuration › Plan comptable",
            Place::Organismes => "Configuration › Organismes et contrats",
            Place::ModelesContrat => "Configuration › Modèles de contrat",
            Place::Identite => "Configuration › Signature & tampon",
            Place::Coffre => "Configuration › Mots de passe",
            Place::Drive => "Configuration › Le Drive",
            Place::Import => "Configuration › Reprendre l'historique",
            Place::Historique => "Historique",
            Place::Exports => "Exports",
            Place::Signaler => "Un problème, une idée ?",
            Place::Bandeau => "Le bandeau",
            Place::Accueil => "L'accueil des compagnies",
            Place::AccueilAjouter => "L'accueil des compagnies › Ajouter une compagnie",
            Place::AccueilLogiciel => "L'accueil des compagnies › Où est le logiciel",
        }
    }
}

/// OU LA ROUTE SE VOIT A L'ECRAN, et si elle est « avancee » : hors du chemin simple (le catalogue sans `avance` ne la
/// dit pas ; la porte d'un ecran rendu va dans le groupe « Réglages de la paie » de sa barre, `GroupeDesPortes`). L'ecran seul le dit.
/// AUCUN ECRAN N'EST FAIT MAIN : chaque route se montre par ce que rend une route (son ecran, un geste), ou nourrit un
/// ecran (une piece, une lecture) ; il n'y a pas de sorte d'ecran qu'une page dessine seule (Leandre, 12/12/2026 : « un
/// seul logiciel, un seul dessin »).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ecran {
    /// Le chemin simple : la lecture qui rend l'ecran de cette place tel qu'on le voit et le saisit
    /// (`ecran::EcranRendu` : ce qu'il dit en tete, ses rangs, ses cases et le geste qui les enregistre) ; la page le
    /// pose depuis sa reponse (`js/avance.js`, `poserLEcranRendu`), sans la nommer.
    Rendu(Place),
    /// Avancee : la lecture qui rend l'ecran de cette place, comme `Rendu`, hors du chemin simple (la porte de sa place
    /// va dans le groupe « Réglages de la paie » de sa barre, `GroupeDesPortes`).
    RenduAvance(Place),
    /// Le chemin simple : la route qui rend un ecran (`ecran::EcranEnBoite` : son titre, le mot qui la referme, l'ecran ;
    /// elle lit, ou fait d'abord ce que s'ouvrir demande : la boite des contrats releve la boite courriel)
    /// que la page ouvre en boite sur cette place, d'un geste qu'une autre route rend (`etapes::Action`) : la page lit
    /// cet affichage dans le plan des routes et le pose avec le meme dessinateur (`ouvrirLEcranEnBoite`, `js/avance.js`), sans la nommer.
    Boite(Place),
    /// Le chemin simple : une autre route de cette place la rend en geste (sa route, sa charge, son libelle, les cases
    /// a saisir) ; la page le dessine et fait saisir ces cases depuis sa fiche (`js/avance.js`), sans la nommer.
    Geste(Place),
    /// Avancee : rendue en geste, comme `Geste`, hors du chemin simple.
    GesteAvance(Place),
    /// Le chemin simple : une lecture qui nourrit l'ecran de cette place (une de ses pieces : l'etat d'un mois, la
    /// configuration, l'image d'une signature) ; la fenetre qui la sert a la ligne de commande y va.
    Piece(Place),
    /// Avancee : une lecture qui nourrit l'ecran de cette place, hors du chemin simple.
    PieceAvancee(Place),
    /// Le chemin simple : une lecture qui nourrit plusieurs ecrans (l'etat de la compagnie, les propositions d'une case,
    /// une page du site) ; aucun ne la montre seule, elle n'a pas de place.
    Lecture,
    /// Avancee : une lecture qui nourrit plusieurs ecrans, hors du chemin simple.
    LectureAvancee,
    /// AUCUN ECRAN NE LA MONTRE : la page l'appelle d'elle-meme (ce qui casse en elle), ou d'un geste qui ne se montre
    /// pas (le geste secret de l'accueil, qui bride ou debloque le logiciel) ; en ligne de commande, on l'appelle par son
    /// nom. Hors du chemin simple.
    SansEcran,
}

impl Ecran {
    pub fn place(self) -> Option<Place> {
        match self {
            Ecran::Rendu(p) | Ecran::RenduAvance(p) | Ecran::Boite(p) | Ecran::Geste(p) | Ecran::GesteAvance(p) | Ecran::Piece(p) | Ecran::PieceAvancee(p) => Some(p),
            Ecran::Lecture | Ecran::LectureAvancee | Ecran::SansEcran => None,
        }
    }

    /// La route est-elle « avancee » (hors du chemin simple) ?
    pub fn avance(self) -> bool {
        match self {
            Ecran::Rendu(_) | Ecran::Boite(_) | Ecran::Geste(_) | Ecran::Piece(_) | Ecran::Lecture => false,
            Ecran::RenduAvance(_) | Ecran::GesteAvance(_) | Ecran::PieceAvancee(_) | Ecran::LectureAvancee | Ecran::SansEcran => true,
        }
    }

    fn mot(self) -> &'static str {
        match self {
            Ecran::Rendu(_) | Ecran::RenduAvance(_) => "rendu",
            Ecran::Boite(_) => "boite",
            Ecran::Geste(_) | Ecran::GesteAvance(_) => "geste",
            Ecran::Piece(_) | Ecran::PieceAvancee(_) | Ecran::Lecture | Ecran::LectureAvancee => "lecture",
            Ecran::SansEcran => "sans-ecran",
        }
    }

    /// Ce que `moteur routes` en dit.
    pub fn texte(self) -> String {
        match self {
            Ecran::Rendu(p) | Ecran::RenduAvance(p) => format!("{} (l'écran que la route rend)", p.nom()),
            Ecran::Boite(p) => format!("{} (l'écran que la route rend, en boîte, d'un geste)", p.nom()),
            Ecran::Geste(p) | Ecran::GesteAvance(p) => format!("{} (un geste qu'une route rend)", p.nom()),
            Ecran::Piece(p) | Ecran::PieceAvancee(p) => format!("{} (une lecture de cet écran)", p.nom()),
            Ecran::Lecture | Ecran::LectureAvancee => "(une lecture de plusieurs écrans)".to_string(),
            Ecran::SansEcran => "(aucun écran : la page l'appelle d'elle-même, ou d'un geste qui ne se montre pas)".to_string(),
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
    /// les spectacles, les metiers et les etablissements d'une carte (`nouvelle_carte.choix` de la route trousse-des-cartes), le genre d'un avantage en
    /// nature et le lieu d'une ligne de frais (`rubriques[].choix`), la rubrique d'une ligne (celles que la carte propose,
    /// `propose`) ; l'ecran la fait choisir.
    ChoixRendu,
    /// DES VALEURS D'UNE LISTE FERMEE QUE LA ROUTE REND A COTE, plusieurs a la fois, sous la cle de la case (les salaries a
    /// qui partent les documents du mois : `choix` d'un geste) : l'ecran les fait cocher, une case par valeur, comme
    /// `PlusieursChoix`, et la charge porte les codes coches.
    PlusieursChoixRendus,
    /// UNE VALEUR QUI DESIGNE UNE PERSONNE, CHOISIE PARMI CELLES QUE LA ROUTE REND A COTE (la cle d'un salarie, que son
    /// nom fait : `fiches::cle_neuve` ; un NIR que portent les pieces) : elle se choisit et se dessine comme un choix
    /// rendu (son mot est le sien, `choix_rendu` : la page n'a qu'un dessin pour eux), et ne part jamais a l'editeur qu'a sa forme (`Forme::masque`). Son type la dit
    /// (`ValeurDeLaCharge::RENDUE`) ; la case « Salarié » d'une carte aussi (`de_la_case`).
    ChoixDUnePersonne,
    /// PLUSIEURS VALEURS QUI DESIGNENT CHACUNE UNE PERSONNE, choisies parmi celles que la route rend a cote (les salaries
    /// a qui partent les documents du mois) : elles se cochent comme `PlusieursChoixRendus` (son mot est le sien, `plusieurs_choix_rendus`), et ne
    /// partent a l'editeur qu'a leur forme.
    ChoixDePersonnes,
    /// UNE VALEUR FAITE DE PARTIES, chacune sa cle, son libelle et sa forme simple (`Partie`) : la route etat les rend
    /// sous la cle de la case (`parties`) ; la partie qui se choisit offre ce que la route rend sous la meme cle
    /// (`choix`), et chaque valeur offerte dit les parties qu'elle ouvre (`ouvre`) : une partie qui n'est pas de toujours
    /// ne se saisit que si la valeur choisie l'ouvre. Le preavis d'une fin de contrat : son type, puis ses dates quand
    /// le type en a.
    Parties(&'static [Partie]),
    /// DES RANGEES D'UNE FICHE : une liste d'objets, chacun les memes parties (`routes::fiches::PartieDeLaFiche`, rendues
    /// a cote de la case), qu'on ajoute et retire (les autres etablissements de l'entreprise). Les parties que la charge
    /// declare d'avance (les alineas d'un paragraphe : `Parties` en liste) ; aucune quand l'ecran les rend a cote (une
    /// fiche).
    Rangees(&'static [Partie]),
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
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Partie {
    pub cle: &'static str,
    pub libelle: Affiche,
    pub forme: Forme,
    pub toujours: bool,
}

/// Une partie, telle que la route etat l'ecrit.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct PartieEcrite {
    cle: &'static str,
    libelle: &'static str,
    forme: Forme,
    toujours: bool,
}

impl Partie {
    pub(crate) fn ecrite(&self) -> PartieEcrite {
        PartieEcrite { cle: self.cle, libelle: self.libelle.texte(), forme: self.forme, toujours: self.toujours }
    }
}

/// LES PARTIES DU PREAVIS D'UNE FIN DE CONTRAT (`engagement::saisie::Preavis`, S21.G00.62.006 a 008) : son type, au
/// choix parmi ceux qui se saisissent (`droit::preavis::TypePreavis`), puis son debut et sa fin quand le type en a.
pub const PARTIES_DU_PREAVIS: &[Partie] = &[
    Partie { cle: "type", libelle: Affiche::new("Type"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "debut", libelle: Affiche::new("Du"), forme: Forme::Date, toujours: false },
    Partie { cle: "fin", libelle: Affiche::new("Au"), forme: Forme::Date, toujours: false },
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
fn ecrits<T: socle::liste::ListeFermee>() -> R<Vec<Choix>> {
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
            Forme::ChoixRendu | Forme::ChoixDUnePersonne => "choix_rendu",
            Forme::PlusieursChoixRendus | Forme::ChoixDePersonnes => "plusieurs_choix_rendus",
            Forme::Parties(_) => "parties",
            Forme::Rangees(_) => "rangees",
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
            Forme::Texte | Forme::TextePropose | Forme::TexteLong | Forme::OuiNon | Forme::Nombre | Forme::Montant | Forme::Mois | Forme::Periode | Forme::Date | Forme::DateOuJourEtMois | Forme::Jours | Forme::Liste | Forme::Quantite | Forme::Lignes | Forme::Objet | Forme::ChoixRendu | Forme::PlusieursChoixRendus | Forme::ChoixDUnePersonne | Forme::ChoixDePersonnes | Forme::Parties(_) | Forme::Rangees(_) | Forme::Html | Forme::Fichier(_) | Forme::Fichiers | Forme::Dossier | Forme::MotDePasse | Forme::Captures => Ok(None),
        }
    }

    /// Les types de media qu'un fichier admet ; aucun pour une autre forme.
    fn admis(self) -> Option<&'static [&'static str]> {
        match self {
            Forme::Fichier(a) => Some(a),
            Forme::Texte | Forme::TextePropose | Forme::TexteLong | Forme::OuiNon | Forme::Nombre | Forme::Montant | Forme::Mois | Forme::Periode | Forme::Date | Forme::DateOuJourEtMois | Forme::Jours | Forme::Liste | Forme::Quantite | Forme::Lignes | Forme::Objet | Forme::Choix(_) | Forme::PlusieursChoix(_) | Forme::ChoixRendu | Forme::PlusieursChoixRendus | Forme::ChoixDUnePersonne | Forme::ChoixDePersonnes | Forme::Parties(_) | Forme::Rangees(_) | Forme::Html | Forme::Fichiers | Forme::Dossier | Forme::MotDePasse | Forme::Captures => None,
        }
    }

    /// CE QU'UNE VALEUR DE CETTE FORME LAISSE VOIR AU FIL DES GESTES DE LA PAGE (`masque::valeur_de_case_au_fil`), la regle
    /// de la charge (`Forme::masque`) : `Some(lit)` quand la charge la laisse en clair (un jour, un mois, un nombre, un
    /// montant, un code d'une liste fermee), et elle part en clair si `lit` la lit ; `None` quand elle peut tout porter
    /// (un texte, un nom, un choix tire des donnees : un salarie, un spectacle), et part masquee.
    fn au_fil(self) -> Option<fn(&str) -> bool> {
        match self.masque() {
            socle::forme::Masque::Clair => Some(self.lue_au_fil()),
            _ => None,
        }
    }

    /// Ce qui lit, tapee dans sa case, une valeur que la charge laisse en clair (`Forme::au_fil`).
    fn lue_au_fil(self) -> fn(&str) -> bool {
        fn jour(v: &str) -> bool {
            socle::forme::texte_se_lit::<socle::date::Jour>(v)
        }
        fn mois(v: &str) -> bool {
            socle::forme::texte_se_lit::<socle::mois::Mois>(v)
        }
        fn periode(v: &str) -> bool {
            mois(v) || socle::forme::texte_se_lit::<socle::mois::Annee>(v)
        }
        fn nombre(v: &str) -> bool {
            socle::forme::Nombre::a_virgule(v.trim()).is_some()
        }
        // Un code d'une liste fermee : la case est la liste deroulante de ses seuls codes.
        fn code(_: &str) -> bool {
            true
        }
        // Une forme que la charge masque : rien ne la lit en clair.
        fn aucune(_: &str) -> bool {
            false
        }
        match self {
            Forme::Date | Forme::DateOuJourEtMois | Forme::Jours => jour,
            Forme::Mois => mois,
            Forme::Periode => periode,
            Forme::Nombre | Forme::Montant | Forme::Quantite => nombre,
            Forme::Choix(_) | Forme::PlusieursChoix(_) | Forme::OuiNon => code,
            Forme::Texte
            | Forme::TextePropose
            | Forme::TexteLong
            | Forme::Liste
            | Forme::Lignes
            | Forme::Objet
            | Forme::ChoixRendu
            | Forme::PlusieursChoixRendus
            | Forme::ChoixDUnePersonne
            | Forme::ChoixDePersonnes
            | Forme::Parties(_)
            | Forme::Rangees(_)
            | Forme::Html
            | Forme::Fichier(_)
            | Forme::Fichiers
            | Forme::Dossier
            | Forme::MotDePasse
            | Forme::Captures => aucune,
        }
    }

    /// CE QU'UNE VALEUR LAISSE VOIR AU FIL, par le mot de sa forme (`data-forme`, que la page pose depuis la route :
    /// `Forme::mot`) : la forme de ce mot (`Forme::au_fil`) ; un mot qu'aucune forme n'ecrit, rien (elle part masquee).
    /// Les formes faites de donnees n'y sont que pour leur mot : leurs donnees n'y servent pas.
    pub(crate) fn au_fil_du_mot(mot: &str) -> Option<fn(&str) -> bool> {
        fn aucun_choix() -> R<Vec<Choix>> {
            Ok(Vec::new())
        }
        const TOUTES: [Forme; 29] = [
            Forme::Texte,
            Forme::TextePropose,
            Forme::TexteLong,
            Forme::OuiNon,
            Forme::Nombre,
            Forme::Montant,
            Forme::Mois,
            Forme::Periode,
            Forme::Date,
            Forme::DateOuJourEtMois,
            Forme::Jours,
            Forme::Liste,
            Forme::Quantite,
            Forme::Lignes,
            Forme::Objet,
            Forme::Choix(ListeDeChoix(aucun_choix)),
            Forme::PlusieursChoix(ListeDeChoix(aucun_choix)),
            Forme::ChoixRendu,
            Forme::PlusieursChoixRendus,
            Forme::ChoixDUnePersonne,
            Forme::ChoixDePersonnes,
            Forme::Parties(&[]),
            Forme::Rangees(&[]),
            Forme::Html,
            Forme::Fichier(&[]),
            Forme::Fichiers,
            Forme::Dossier,
            Forme::MotDePasse,
            Forme::Captures,
        ];
        // Deux formes peuvent ecrire le meme mot (`choix_rendu`) : il ne part en clair que si chacune le dit.
        let de_ce_mot: Vec<Option<fn(&str) -> bool>> = TOUTES.iter().filter(|f| f.mot() == mot).map(|f| f.au_fil()).collect();
        match de_ce_mot.as_slice() {
            [] => None,
            [premiere, ..] if de_ce_mot.iter().all(Option::is_some) => *premiere,
            [_, ..] => None,
        }
    }

    /// LA FORME D'UNE CASE DE LA CARTE, tiree du type de son champ (`engagement::saisie::Carte`) : un jour se choisit
    /// dans le calendrier, un nombre se tape, un oui-non se coche, une fiche (salarie, spectacle, metier, etablissement)
    /// se choisit dans ce que la route trousse-des-cartes rend (`nouvelle_carte.choix`) ; les lignes sont des lignes (`rubriques[].cles` de la route
    /// formes-des-rubriques) ; une autre valeur composee (les conges, le preavis) est un objet. Chaque champ y est classe : un
    /// champ neuf de la carte ne compile pas tant que sa forme n'est pas dite. C'est la seule declaration de la forme d'une
    /// case de la carte.
    pub const fn de_la_case(c: engagement::saisie::Champ) -> Forme {
        use engagement::saisie::Champ as C;
        match c {
            C::Debut | C::Fin | C::DatePaiement | C::NotificationRupture | C::EngagementLicenciement | C::SignatureConvention | C::DernierJourPaye | C::DateModification => Forme::Date,
            C::QuotiteContrat
            | C::QuotiteReference
            | C::PeriodeEssaiJours
            | C::Jours
            | C::HeuresSupplementaires
            | C::HeuresSupplementairesA50
            | C::HeuresComplementaires
            | C::PreavisMois
            | C::JoursContrat => Forme::Nombre,
            C::SalaireMensuel | C::IndemniteLicenciement => Forme::Montant,
            C::FauteGrave | C::EnDroitALaRetraite | C::PreavisNonEffectue | C::PrecariteDue | C::Importe => Forme::OuiNon,
            // La cle d'un salarie se fait de son nom (`fiches::cle_neuve`).
            C::Salarie => Forme::ChoixDUnePersonne,
            C::Spectacle | C::Etablissement | C::Metier | C::Niveau | C::MotifRupture | C::Transaction | C::ModeleContrat | C::Nature | C::MotifRecours => {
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
            C::CongesPris | C::Primes | C::Avant | C::Valide => Forme::Objet,
        }
    }

    /// CE QUI SE MASQUE DE LA VALEUR D'UNE CASE D'UNE CARTE (`enveloppe::Charge::a_noter`) : ce que dit le type de sa
    /// valeur (`engagement::saisie::Carte`) quand la case porte un code ou un choix d'une liste fermee que sa forme tait,
    /// sa forme sinon.
    pub(crate) const fn masque_de_la_case(c: engagement::saisie::Champ) -> crate::declaration::MasqueDuType {
        use crate::declaration::masque_de;
        use engagement::saisie::Champ as C;
        use crate::declaration::MasqueDuType;
        match c {
            C::Numero => masque_de::<_, engagement::numeros::NumeroContrat>(),
            C::PcsEse => masque_de::<_, droit::fiche::CodePcsEse>(),
            C::CodeEmploiFt => masque_de::<_, droit::fiche::CodeEmploiFt>(),
            C::Statut => masque_de::<_, droit::fiche::Statut>(),
            C::StatutConventionnel => masque_de::<_, droit::fiche::StatutConventionnel>(),
            C::StatutCategorielRc => masque_de::<_, droit::fiche::StatutCategorielRc>(),
            C::ModaliteTempsTravail => masque_de::<_, droit::natures::ModaliteDuTempsDeTravail>(),
            C::Etablissement => masque_de::<_, droit::fiche::Nic>(),
            C::Metier => masque_de::<_, droit::emplois::CodeEmploi>(),
            C::Nature => masque_de::<_, droit::natures::NatureDeContrat>(),
            C::MotifRecours => masque_de::<_, droit::natures::MotifDeRecours>(),
            // Les types fermes de leur changement (`engagement::carte::Changement`) les ont lus.
            C::MotifRupture | C::Transaction => MasqueDuType::Code,
            // Le changement les lit en texte (`engagement::carte::Changements`) : le spectacle, en clair s'il est un de
            // la compagnie ; le modele, en clair si son type, ferme, le lit.
            C::Spectacle => MasqueDuType::Ouvert(socle::forme::Connue::Spectacle),
            C::ModeleContrat => MasqueDuType::LuPar(socle::forme::se_lit::<engagement::carte::IdDeModele>),
            c => MasqueDuType::ParSaForme(Forme::de_la_case(c)),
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
            C::Heures | C::TauxMajoration => Forme::Nombre,
            C::Taux | C::Base | C::Montant => Forme::Montant,
            C::Cases => Forme::Liste,
            C::Rubrique | C::Genre | C::Territoire | C::Pays | C::Affectation | C::Majore | C::MoisRappele => Forme::ChoixRendu,
            C::Lieu => Forme::TextePropose,
        }
    }

    /// CE QUI SE MASQUE D'UNE VALEUR DE CETTE FORME AVANT DE PARTIR A L'EDITEUR (`socle::forme::Masque` ;
    /// `enveloppe::Charge::a_noter`), une fois que son type l'a lue (une valeur qu'il refuse part entiere, quelle que soit
    /// sa forme) : ce que dit la forme d'un type qui ne dit rien de plus (`declaration::MasqueDuType` : un code, un objet
    /// qui declare ses cles). Ce qui se
    /// tape ou se colle en texte (un nom, un NIR, un IBAN, un courriel, un dossier du poste, un fichier, une capture) et le
    /// choix d'une personne (la cle d'un salarie, que son nom fait ; un NIR : `ChoixDUnePersonne`, `ChoixDePersonnes`)
    /// peuvent designer une personne : entiers. Un jour, un mois, une periode, un nombre, un montant, une quantite, un
    /// oui-non, un choix d'une liste fermee (son type, `Choix`, la porte) : clairs. Un choix de ce que la route rend
    /// (`ChoixRendu`) : la forme ne dit pas si son type est ferme ; entier, sauf ce que le type dit de plus (un code ferme,
    /// `MasqueDuType::Code` ; un nom que la compagnie connait, `MasqueDuType::Ouvert`). Une valeur faite de parties :
    /// partie par partie, par la forme de chacune ; des lignes de paie : cle par cle (`masque_de_la_cle`). Une valeur
    /// composee que rien ne decrit (un objet, des rangees dont la charge ne declare pas les parties), et une partie ou une
    /// cle qui n'est pas declaree : entieres.
    pub(crate) fn masque(self) -> socle::forme::Masque {
        use socle::forme::Masque;
        match self {
            Forme::OuiNon | Forme::Nombre | Forme::Montant | Forme::Mois | Forme::Periode | Forme::Date | Forme::DateOuJourEtMois | Forme::Jours | Forme::Quantite | Forme::Choix(_) | Forme::PlusieursChoix(_) => Masque::Clair,
            Forme::Texte | Forme::TextePropose | Forme::TexteLong | Forme::Liste | Forme::ChoixRendu | Forme::PlusieursChoixRendus | Forme::ChoixDUnePersonne | Forme::ChoixDePersonnes | Forme::Html | Forme::Fichier(_) | Forme::Fichiers | Forme::Dossier | Forme::MotDePasse | Forme::Captures | Forme::Objet => Masque::Entier,
            Forme::Parties(parties) | Forme::Rangees(parties) if !parties.is_empty() => {
                Masque::ParCle(Box::new(move |cle| Ok(parties.iter().find(|p| p.cle == cle).map_or(Masque::Entier, |p| p.forme.masque()))))
            }
            Forme::Parties(_) | Forme::Rangees(_) => Masque::Entier,
            // Une cle que la ligne ne declare pas (son nom ne se lit pas en `engagement::ligne::Cle`) peut tout porter :
            // entiere.
            Forme::Lignes => Masque::ParCle(Box::new(|cle| {
                Ok(match cle_de_ligne(cle) {
                    Ok(c) => Forme::masque_de_la_cle(c),
                    Err(_) => Masque::Entier,
                })
            })),
        }
    }

    /// CE QUI SE MASQUE DE LA VALEUR D'UNE CLE D'UNE LIGNE DE PAIE (`engagement::ligne::Cle`), lue dans le type de la
    /// ligne (`engagement::ligne::LigneDonnee`) : la rubrique (`CodeDeRubrique`, ouvert), en clair si la compagnie la
    /// connait ; le genre, le territoire, le pays, le palier, le taux majore et le mois rappele, des choix que leurs types
    /// ferment, en clair ; une autre cle, par sa forme (`de_la_cle`).
    fn masque_de_la_cle(c: engagement::ligne::Cle) -> socle::forme::Masque {
        use engagement::ligne::Cle as C;
        use socle::forme::Masque;
        match c {
            C::Rubrique => Masque::SiConnue(socle::forme::Connue::Rubrique),
            C::Genre | C::Territoire | C::Pays | C::Affectation | C::Majore | C::MoisRappele => Masque::Clair,
            c => Forme::de_la_cle(c).masque(),
        }
    }
}

/// LA CLE D'UNE LIGNE DE PAIE NOMMEE `nom`, telle que la ligne l'ecrit (`engagement::ligne::Cle`), ou le refus d'un nom
/// qu'elle ne declare pas.
fn cle_de_ligne(nom: &str) -> Result<engagement::ligne::Cle, serde::de::value::Error> {
    use serde::de::IntoDeserializer;
    let d: serde::de::value::StrDeserializer<'_, serde::de::value::Error> = nom.into_deserializer();
    serde::Deserialize::deserialize(d)
}

/// LES NATURES D'UNE CARTE ET LEURS CASES, chacune sa forme (`Forme::de_la_case`) : ce que le catalogue et la route etat
/// en disent.
pub fn natures_des_cartes() -> R<Vec<NatureDecrite<Forme>>> {
    CarteValide::natures(Forme::de_la_case)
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

/// La charge de la fiche porte-t-elle les changements d'une carte (`changements`) ?
fn porte_une_carte(charge: &ChargeDuType) -> bool {
    charge.champs.iter().any(|c| c.carte)
}

/// LES NATURES D'UNE CARTE ET LEURS CASES, tirees du type (`engagement::carte::CarteValide::natures`), pour une fiche dont
/// la charge porte une carte ; aucune sinon.
fn natures_de_la_carte(charge: &ChargeDuType) -> R<Vec<NatureDecrite<Forme>>> {
    if porte_une_carte(charge) { natures_des_cartes() } else { Ok(Vec::new()) }
}

/// Un refus : sa classe, et ce qu'il faut corriger.
#[derive(Clone, Copy, Debug)]
pub struct Refus {
    pub classe: Classe,
    pub corriger: &'static str,
}

/// Un refus de la fiche, tel que le catalogue l'ecrit.
#[derive(serde::Serialize)]
pub(crate) struct RefusEcrit {
    classe: Classe,
    corriger: &'static str,
}

/// LA FICHE D'UNE ROUTE TELLE QUE LE CATALOGUE L'ECRIT (`moteur routes --json`, la route `routes`) : ce que le LLM et
/// `js/avance.js` en lisent.
#[derive(serde::Serialize)]
pub struct FicheEcrite {
    nom: &'static str,
    geste: &'static str,
    charge: Vec<ChampEcrit>,
    natures: Vec<NatureDecrite<Forme>>,
    exemple: Charge,
    rend: &'static str,
    refus: Vec<RefusEcrit>,
    acte: &'static str,
    avance: bool,
    /// La longueur permise de la phrase que la route rend (`Fiche::phrase`).
    longueur_de_phrase: usize,
    ecran: Option<&'static str>,
    affichage: &'static str,
    /// Vrai : elle se sert pendant qu'une valeur attend d'etre saisie de nouveau (`Fiche::pendant_la_demande`).
    servie_pendant_la_demande: bool,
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
    pub refus: &'static [Refus],
    pub acte: Acte,
    /// La place, en caracteres, de la phrase que la route rend pour l'affichage (`phrase`) ; 0 : elle n'en rend pas.
    pub phrase: usize,
    /// Ou la route se voit a l'ecran, et si elle est avancee.
    pub ecran: Ecran,
    /// Ce qu'elle fait pendant qu'une valeur d'une fiche attend d'etre saisie de nouveau.
    pub pendant_la_demande: PendantLaDemande,
}

/// Ce que bien des fiches partagent : les refus de la forme de la charge.
pub const MANQUE: Refus = Refus { classe: Classe::Manque, corriger: "le champ de la charge, ou la fiche, que la phrase nomme" };
pub(crate) const ILLISIBLE: Refus = Refus { classe: Classe::Illisible, corriger: "la date ou la valeur que la phrase dit illisible" };
pub const FORME: Refus = Refus { classe: Classe::MalFormee, corriger: "le champ de la charge que la phrase nomme" };
/// Le refus d'une charge qui laisse vide une case qu'elle exige (`case_nommee`) : un refus ordinaire. Toute fiche dont
/// la charge exige un champ le porte (`Fiche::tous_les_refus`).
pub const CASE_VIDE: Refus = Refus { classe: Classe::SaisieIncomplete, corriger: "la case que la phrase nomme, à remplir" };
pub const OPERATION: Refus = Refus { classe: Classe::Refuse, corriger: "ce que la phrase dit ; rien n'est écrit" };
/// Le refus d'un acte ou d'un calcul qui attend une case de la configuration (`Classe::CaseExigee`).
pub const CASE_EXIGEE: Refus = Refus { classe: Classe::CaseExigee, corriger: "les cases que la phrase nomme, dans Configuration" };

impl Fiche {
    /// Le nom de la route.
    pub const fn nom(&self) -> &'static str {
        self.route.nom()
    }

    /// SES REFUS : ceux que sa fiche declare, et celui d'une case exigee laissee vide (`CASE_VIDE`) des que sa charge
    /// exige un champ (`ChampDuType::obligatoire`), si elle n'en declare pas deja un : il se tire de la charge.
    pub fn tous_les_refus(&self) -> Vec<Refus> {
        let exige = self.charge.champs.iter().any(|c| c.obligatoire) && !self.refus.iter().any(|r| r.classe == Classe::SaisieIncomplete);
        self.refus.iter().copied().chain(exige.then_some(CASE_VIDE)).collect()
    }

    /// La fiche telle que le catalogue l'ecrit. Un exemple qui n'est pas une charge est un defaut du logiciel.
    pub fn ecrite(&self) -> R<FicheEcrite> {
        let exemple = socle::forme::lire_texte(self.exemple, "Défaut du logiciel : l'exemple d'une route n'est pas une charge.")
            .map_err(|m| m.reclasser(Classe::DefautDuLogiciel))?;
        Ok(FicheEcrite {
            nom: self.nom(),
            geste: self.geste,
            charge: self.charge.champs.iter().map(|c| c.champ.ecrit(c.obligatoire)).collect::<R<_>>()?,
            natures: natures_de_la_carte(self.charge)?,
            exemple,
            rend: self.rend,
            refus: self.tous_les_refus().iter().map(|r| RefusEcrit { classe: r.classe, corriger: r.corriger }).collect(),
            acte: self.acte.mot_ecrit(),
            avance: self.ecran.avance(),
            longueur_de_phrase: self.phrase,
            ecran: self.ecran.place().map(Place::nom),
            affichage: self.ecran.mot(),
            servie_pendant_la_demande: self.pendant_la_demande == PendantLaDemande::Servie,
        })
    }

    pub fn en_texte(&self) -> R<String> {
        let mut t = format!("{}{} : {}\n  Acte : {}\n  Charge :\n", self.nom(), if self.ecran.avance() { " (avancé)" } else { "" }, self.geste, self.acte.mot());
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
            // Ce que la ligne dit du champ, comme d'une case d'une carte : sa forme, s'il est obligatoire.
            let dit = [c.forme.mot(), if *obligatoire { "obligatoire" } else { "facultatif" }];
            t.push_str(&format!("    {} ({}) : {}{}{}\n", c.nom, dit.join(", "), c.sens, admis, choix));
        }
        for n in natures_de_la_carte(self.charge)? {
            t.push_str(&format!(
                "  Cases d'une carte {} (cases de changements, carte neuve \"{}\" ; celles qu'un fait ouvre, et la place de chacune : `carte.cases` de chaque paie de la route apercu) :\n",
                n.nature, n.nature
            ));
            for c in &n.cases {
                t.push_str(&format!("    {} ({}, {}) : {}\n", c.cle, c.libelle, c.forme.mot(), if c.exige == Exige::Obligatoire { "obligatoire" } else { "facultative, null si rien n'est dit" }));
            }
            for m in &n.motifs_recours {
                let en_plus: Vec<&str> = m.cases.iter().map(|c| c.cle).collect();
                t.push_str(&format!("    motif_recours \"{}\"{}\n", m.code, if en_plus.is_empty() { String::new() } else { format!(" : et {} (facultative)", en_plus.join(", ")) }));
            }
        }
        t.push_str(&format!("  Exemple : echo '{{\"route\":\"{}\",\"charge\":{}}}' | moteur route\n", self.nom(), self.exemple));
        t.push_str(&format!("  Rend : {}\n", self.rend));
        t.push_str(&format!("  Écran : {}\n", self.ecran.texte()));
        if self.pendant_la_demande == PendantLaDemande::Servie {
            t.push_str("  Servie aussi quand une valeur d'une fiche attend d'être saisie de nouveau\n");
        }
        if self.phrase > 0 {
            t.push_str(&format!("  Phrase : au plus {} caractères\n", self.phrase));
        }
        t.push_str("  Refus :\n");
        for r in self.tous_les_refus() {
            t.push_str(&format!("    {} : {}\n", r.classe, r.corriger));
        }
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
        rend: "routes : la fiche de chaque route (nom, geste, charge, exemple, rend, refus, acte, avance, longueur_de_phrase), ou de celles que noms nomme",
        refus: &[FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::LectureAvancee,
        pendant_la_demande: PendantLaDemande::Servie,
    },
    Fiche {
        route: Route::PlanDesRoutes,
        geste: "Dire où chaque route se voit, et son acte.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "routes : chacune son nom, son acte, avance, sa place (ecran), et son affichage ; sa charge se lit par la route routes, avec noms ; portes : les routes que la page appelle d'elle-même (demarrage, mois, etat, liste…) ; reglages : le nom du groupe des portes de la Configuration hors du chemin simple, et ses routes",
        refus: &[FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::LectureAvancee,
        pendant_la_demande: PendantLaDemande::Servie,
    },
    Fiche {
        route: Route::MotsDeLaPage,
        geste: "Dire les mots communs de la page : ses boutons, ses tiroirs, ses boîtes.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "mots_communs : chacun sous sa clé (« fiche_annuler » : Annuler, « avance » : Avancé…) ; la fenêtre les pose dans ses pages avec sa cale, une page du site les lit ici",
        refus: &[FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Lecture,
        pendant_la_demande: PendantLaDemande::Servie,
    },
];

/// LES MOTS COMMUNS DE LA PAGE (`mots-de-la-page`) : chacun sous sa cle.
#[derive(serde::Serialize)]
struct MotsDeLaPage {
    phrase: socle::texte::Phrase,
    mots_communs: std::collections::BTreeMap<&'static str, &'static str>,
}

impl Dite for MotsDeLaPage {
    fn phrase(&self) -> &socle::texte::Phrase {
        &self.phrase
    }
}

/// OU CHAQUE ROUTE SE VOIT, ET SON ACTE (`plan-des-routes`) : ce que la page lit en s'ouvrant pour poser ses portes. La
/// charge d'une route, et le reste de sa fiche, se lisent quand un geste l'appelle (`routes` avec `noms`) : AGENTS,
/// « On ne charge que ce qu'on ouvre ».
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
    phrase: socle::texte::Phrase,
    routes: Vec<RouteAuPlan>,
    portes: PortesDeLaPage,
    reglages: GroupeDesPortes,
}

/// LE GROUPE DES PORTES HORS DU CHEMIN SIMPLE DE LA CONFIGURATION, dans sa barre : son nom, et les routes dont il porte
/// la porte (`Ecran::RenduAvance`), dans l'ordre du catalogue ; la page le dessine en liste repliee sous ce nom.
#[derive(serde::Serialize)]
struct GroupeDesPortes {
    nom: &'static str,
    routes: Vec<&'static str>,
}

/// Le nom du groupe des portes avancees de la Configuration : ce qu'il contient (les metiers, les organismes et contrats,
/// les modeles de contrat, les rubriques, le plan comptable), et non « Avancé ».
const REGLAGES_DE_LA_PAIE: &str = "Réglages de la paie";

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
    rappels: Route,
    pour_demarrer: Route,
    /// Le rang qu'une autre place ouvre : un mois de l'Historique (depuis son étape), le dossier d'un salarié dans les
    /// Exports (depuis sa fiche).
    historique_mois: Route,
    dossier_formes: Route,
    /// Le suivi d'un dépôt réel qui vient de partir, et les courriels d'une compagnie fictive.
    suivre_depot: Route,
    courriels_fictifs: Route,
    /// À l'accueil, le geste caché qui bascule vers la copie de développement ; à la page du premier mot de passe, le
    /// poser.
    basculer: Route,
    mot_de_passe_changer: Route,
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
    rappels: Route::Rappels,
    pour_demarrer: Route::PourDemarrer,
    historique_mois: Route::HistoriqueMois,
    dossier_formes: Route::DossierFormes,
    suivre_depot: Route::SuivreDepot,
    courriels_fictifs: Route::CourrielsFictifs,
    basculer: Route::Basculer,
    mot_de_passe_changer: Route::MotDePasseChanger,
    maj: Route::MajRecherche,
};

impl Dite for LePlan {
    fn phrase(&self) -> &socle::texte::Phrase {
        &self.phrase
    }
}

crate::declaration::charge! {
    /// La charge de `routes` : toutes les routes (`avance`), ou le chemin simple.
    struct ChargeDuCatalogue {
        avance: Option<bool> = crate::declaration::dit("Toutes les routes", "vrai : toutes les routes, les avancées comprises"),
        noms: Option<Vec<Route>> = crate::declaration::dit("Routes", "les routes dont on veut la fiche, et elles seules"),
    }
}

/// Ce que rend `routes` : la phrase, une ligne par route (« nom : geste »), et la fiche de chacune.
#[derive(serde::Serialize)]
struct LeCatalogue {
    phrase: socle::texte::Phrase,
    phrases: Vec<socle::texte::Phrase>,
    routes: Vec<FicheEcrite>,
}

impl Dite for LeCatalogue {
    fn phrase(&self) -> &socle::texte::Phrase {
        &self.phrase
    }
}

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
            let reglages = GroupeDesPortes {
                nom: REGLAGES_DE_LA_PAIE,
                routes: catalogue().iter().filter(|f| matches!(f.ecran, Ecran::RenduAvance(_))).map(Fiche::nom).collect(),
            };
            en_json(LePlan { phrase: socle::phrase!("Routes : {}.", routes.len()), routes, portes: PORTES, reglages })
        }
        Route::MotsDeLaPage => {
            let crate::SansCharge {} = charge.lire()?;
            let mots = crate::ouverture::mots_de_la_page();
            en_json(MotsDeLaPage { phrase: socle::phrase!("Mots de la page : {}.", mots.len()), mots_communs: mots })
        }
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

fn le_catalogue(c: ChargeDuCatalogue) -> R<LeCatalogue> {
    let fiches: Vec<Fiche> = match &c.noms {
        Some(noms) => catalogue().into_iter().filter(|f| noms.contains(&f.route)).collect(),
        None => catalogue().into_iter().filter(|f| c.avance == Some(true) || !f.ecran.avance()).collect(),
    };
    let phrases: Vec<socle::texte::Phrase> = fiches.iter().map(|f| socle::phrase!("{} : {}", f.nom(), f.geste)).collect();
    Ok(LeCatalogue { phrase: socle::phrase!("Routes : {} (la fiche de chacune : moteur routes NOM).", phrases.len()), phrases, routes: fiches.iter().map(Fiche::ecrite).collect::<R<_>>()? })
}

/// Les modules dont les routes portent leur fiche, dans l'ordre du catalogue : l'ordre ou leurs exemples se jouent.
pub const FICHES: [&[Fiche]; 46] = [
    crate::engagement::ROUTES,
    crate::etat_garde::ROUTES,
    crate::mois::ROUTES,
    crate::convention_du_metier::ROUTES,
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
    crate::journal_des_gestes::ROUTES,
    crate::fiches::ROUTES,
    crate::identite::ROUTES,
    crate::metiers::ROUTES,
    crate::rubriques::ROUTES,
    crate::plan_comptable::ROUTES,
    crate::bulletin::ROUTES,
    crate::gestes::organismes::ROUTES,
    crate::filet::ROUTES,
    crate::historique_mois::ROUTES,
    crate::ouverture::ROUTES,
    crate::ouverture::liste_des_fiches::ROUTES,
    crate::redire::ROUTES,
    crate::rappels::ROUTES,
    crate::gestes::conseils::ROUTES,
    crate::gestes::ouverture::ROUTES,
    crate::obligations::ROUTES,
    crate::accueil::ajout::ROUTES,
    // Reprendre une compagnie de son Drive, a l'accueil : avant les autres routes de l'accueil, dont la derniere
    // (`basculer`) debride l'installation des exemples, ou la compagnie reprise est une fictive.
    crate::accueil::drive::ROUTES,
    crate::accueil::deplacement::ROUTES,
    crate::accueil::droits_des_pieces::ROUTES,
    crate::accueil::conventions_prises::ROUTES,
    crate::accueil::relecture_des_contrats::ROUTES,
    crate::accueil::simulation::ROUTES,
    crate::accueil::ROUTES,
    ROUTES,
];

/// LE CATALOGUE : toutes les routes, d'une compagnie et de l'installation, chacune une fois, dans l'ordre des modules.
pub fn catalogue() -> Vec<Fiche> {
    FICHES.iter().flat_map(|l| l.iter().copied()).collect()
}

/// `moteur routes [NOM] [--avance] [--json]` : le catalogue en texte (le chemin simple ; toutes avec `--avance`), en JSON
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
    let montrees: Vec<&Fiche> = tout.iter().filter(|f| avance || !f.ecran.avance()).collect();
    dire!("Les routes (echo '{{\"route\":NOM,\"charge\":{{…}}}}' | moteur route ; la fiche : moteur routes NOM ; toutes : --avance)\n");
    let large = montrees.iter().map(|f| f.nom().len()).fold(0, usize::max);
    for f in &montrees {
        dire!("  {:<large$}  {:<5}  {}  [{}]", f.nom(), match f.acte { Acte::Lit => "lit", Acte::Brouillon => "brouillon", Acte::Ecrit => "écrit", Acte::Engage => "engage" }, f.geste, f.ecran.texte());
    }
    let cachees = tout.len() - montrees.len();
    if cachees > 0 {
        dire!("\n{} routes avancées ne sont pas montrées : moteur routes --avance", cachees);
    }
    ExitCode::SUCCESS
}
