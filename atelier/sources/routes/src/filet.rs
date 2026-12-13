//! Les routes du filet et du canal de l'editeur :
//!
//! - `incident-navigateur` : ce qui casse dans la page (le journal des incidents ecrit, et c'est tout) ;
//! - `diagnostic-etat`, `diagnostic-envoyer`, `diagnostic-regler` : ce qui est parti chez l'editeur, et l'envoi de ce
//!   qui attend ;
//! - `signalements`, `signalement-apercu`, `signalement-envoyer` (enregistre, ne part pas), `signalements-partir` (le
//!   depart, en fond), `signalements-lus` : « Un probleme, une idee ? » ;
//! - `incidents-lire`, `incidents-regrouper`, `incidents-oublier`, `incidents-envoyer` : les incidents gardes, pour la
//!   veille et la ligne de commande.
//!
//! Le canal de l'editeur est `editeur.rs` ; jamais d'autre serveur que celui de la configuration.

use std::path::Path;

use serde::Serialize;

use compagnie::incidents::{self, BilanIncidents, Ligne, Nature, Paquet, PourLEditeur, DEPOSE, EN_ATTENTE};
use compagnie::nombre_de_paies::{AnneePartie, ContenuParti};
use compagnie::problemes::{self, Apercu, BilanMessages, CaptureDeLaPage, EtatDuMessage, SignalementVu};
use crate::catalogue::{Acte, Affiche, Fiche, FORME, OPERATION};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::declaration::{charge, dit, ChampDuType, ChargeDuType, Legende};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::SansCharge;
use socle::ecran::Pastille;
use socle::echec::R;
use socle::paris::Moment;

const QUOI: Legende = dit("Nature", "une seule nature d'incident ; toutes sinon").avancee();
// La charge de `incident-navigateur`, champ par champ : sa structure est celle du journal des incidents
// (`compagnie::incidents::RapportNavigateur`), d'une autre crate que `charge!`.
const CHARGE_INCIDENT_NAVIGATEUR: ChargeDuType = ChargeDuType {
    champs: &[
        ChampDuType::du_type::<_, String>("genre", dit("Genre", "le genre de l'erreur (TypeError…)")),
        ChampDuType::du_type::<_, String>("message", dit("Ce que la page a vu", "ce que la page a vu")),
        ChampDuType::du_type::<_, Option<String>>("fichier", dit("Fichier", "le fichier de la page, quand elle le sait")),
        ChampDuType::du_type::<_, Option<u64>>("ligne", dit("Ligne", "sa ligne, quand elle la sait")),
        ChampDuType::du_type::<_, Option<u64>>("colonne", dit("Colonne", "sa colonne, quand elle la sait")),
        ChampDuType::du_type::<_, Option<String>>("pile", dit("Pile", "la pile des appels ; une ressource absente n'en a pas")),
        ChampDuType::du_type::<_, incidents::CanalDeLaPage>("canal", dit("Canal", "par où la page l'a vu casser")),
        ChampDuType::du_type::<_, String>("ou_dans_la_page", dit("Écran", "l'écran de la page où c'est arrivé")),
    ],
};
const DIAGNOSTIC_REND: &str = "envoi (vrai : actif), total, en_attente, groupes (chacun son resume et son empreinte : ce qui part, mot pour mot, se lit par incident-tel-qu-il-part ; le nombre de paies d'une annee, tel qu'il part), phrases (le signal de vie du poste, en mots), pastille";

/// Ou ces routes se voient a l'ecran (une place par module).
const ECRAN: Ecran = Ecran::Dessine(Place::Signaler);

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::SignalementApercu,
        geste: "Montrer, mot pour mot, ce qu'un message au développeur emporterait.",
        charge: &ChargeMessage::CHARGE,
        exemple: r#"{"texte":"La phrase de la DSN est coupée.","ecran":"Engagements, novembre 2026","captures":[{"type":"image/png","donnees":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="}]}"#,
        rend: "corps (ce qui part), caviarde, serveur, captures, incidents",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::SignalementEnvoyer,
        geste: "Écrire au développeur (un problème, une idée) ; le message part seul.",
        charge: &ChargeMessage::CHARGE,
        exemple: r#"{"texte":"La phrase de la DSN est coupée.","ecran":"Engagements, novembre 2026","captures":[{"type":"image/png","donnees":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="}]}"#,
        rend: "signalements (chacun son état et son départ)",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::Signalements,
        geste: "Dire les messages écrits au développeur depuis ce poste, et ses réponses.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "signalements (chacun d'où il est parti, son état, sa pastille, ses réponses)",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::SignalementsLus,
        geste: "Marquer lues les réponses du développeur.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "lues (le nombre marqué)",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::SignalementsPartir,
        geste: "Faire partir chez le développeur les messages qui attendent.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "le bilan du passage (partis, reste, erreur, occupe), phrase ; ne refuse jamais",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Envoyer les messages qui attendent")),
    },
    Fiche {
        route: Route::IncidentNavigateur,
        geste: "Noter ce qui a cassé dans la page.",
        charge: &CHARGE_INCIDENT_NAVIGATEUR,
        exemple: r#"{"genre":"TypeError","message":"exemple","canal":"erreur","ou_dans_la_page":"paie"}"#,
        rend: "note (vrai : noté), empreinte",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::DessineAvance(Place::Signaler),
    },
    Fiche {
        route: Route::DiagnosticEtat,
        geste: "Dire ce qui est parti chez le développeur, et ce qui attend.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: DIAGNOSTIC_REND,
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Voir ce qui est parti")),
    },
    Fiche {
        route: Route::DiagnosticEnvoyer,
        geste: "Envoyer au développeur les incidents qui attendent.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ce que diagnostic-etat rend, bilan et couleur",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Envoyer maintenant ce qui attend")),
    },
    Fiche {
        route: Route::DiagnosticRegler,
        geste: "Couper l'envoi des incidents au développeur, ou le rétablir.",
        charge: &ChargeRegler::CHARGE,
        exemple: r#"{"actif":true}"#,
        rend: DIAGNOSTIC_REND,
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Régler l'envoi des incidents")),
    },
    Fiche {
        route: Route::IncidentsLire,
        geste: "Lire les incidents gardés sur le poste.",
        charge: &ChargeIncidents::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase, phrases (une par incident), lignes (les plus récentes en dernier : chacune sa nature, quand, son empreinte, où, son genre, son résumé, combien de fois, la dernière, son envoi ; ce qui part, mot pour mot, se lit par incident-tel-qu-il-part)",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Lire les incidents gardés")),
    },
    Fiche {
        route: Route::IncidentTelQuIlPart,
        geste: "Lire, mot pour mot, ce qui part d'un incident chez le développeur.",
        charge: &ChargeIncident::CHARGE,
        exemple: r#"{"empreinte":"0123456789ab"}"#,
        rend: "phrase, phrases (une par incident), incidents : chacun exactement tel qu'il part (les plus récents en dernier) ; aucun : rien de cette empreinte n'est gardé",
        refus: &[FORME, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Lire ce qui part d'un incident")),
    },
    Fiche {
        route: Route::IncidentsRegrouper,
        geste: "Regrouper les incidents gardés, le plus fréquent en tête.",
        charge: &ChargeNature::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase, phrases (une par paquet), paquets",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Regrouper les incidents")),
    },
    Fiche {
        route: Route::IncidentsEnvoyer,
        geste: "Déposer chez le développeur les incidents qui attendent.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "envoyes, reste, erreur, occupe, phrase ; ne refuse jamais",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Envoyer les incidents qui attendent")),
    },
    Fiche {
        route: Route::IncidentsOublier,
        geste: "Effacer les incidents gardés, tous ou d'une nature.",
        charge: &ChargeNature::CHARGE,
        exemple: r#"{"quoi":"logiciel"}"#,
        rend: "retires (le nombre), phrase",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Auto(Place::Signaler, Affiche::new("Effacer les incidents")),
    },
];
/// Une route de ce module, pour la compagnie de la porte, branchee sur l'enveloppe : ses messages vont a la boite du poste
/// (`problemes::boite_de`), avec ce qui part de la compagnie.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    route_de(&problemes::boite_de(&porte.ctx.racine), Some(&porte.ctx.racine), porte.route, charge)
}

/// UNE ROUTE DE CE MODULE, SANS COMPAGNIE (l'accueil, la ligne de commande sans `--racine`) : la boite du poste de
/// l'installation (`problemes::boite_du_poste`) ; aucune compagnie n'est lue, le message part sans ses renseignements.
/// Les reponses de l'editeur ne se relevent pas ici (une route qui lit ne fait que lire) : a l'ouverture d'une compagnie,
/// et au lancement de la fenetre (`relever_en_fond`).
pub(crate) fn route_sans_compagnie(o: &super::enveloppe::Options, nom: Route, charge: &Charge) -> R<Rendu> {
    let boite = problemes::boite_du_poste(&super::accueil::installation(o));
    std::fs::create_dir_all(boite.dossier()).map_err(|e| socle::echec::du_disque(boite.dossier(), &e))?;
    route_de(&boite, None, nom, charge)
}

/// LES REPONSES DE L'EDITEUR A LA BOITE DU POSTE de l'installation, relevees en fond au lancement de la fenetre, comme la
/// mise a jour se cherche (`compagnie::maj::chercher_en_fond`) : l'accueil n'ouvre aucune compagnie qui les releverait.
/// Rien ne part s'il n'en attend aucune ; un releve qui echoue se note au journal du moteur.
pub fn relever_en_fond() {
    let boite = problemes::boite_du_poste(&super::accueil::installation(&super::enveloppe::Options::sans_compagnie()));
    crate::en_fond(move || {
        if let Err(e) = crate::marche(|| problemes::relever_reponses(&boite)) {
            compagnie::diagnostic::noter_moteur(&format!("Réponses de l'éditeur, au lancement : {}", e));
        }
    });
}

// ------------------------------------------------------------------ les charges

charge! {
    /// La charge de `diagnostic-regler`.
    #[derive(Debug)]
    struct ChargeRegler {
        actif: bool = dit("Envoyer les incidents", "vrai : les envoyer"),
    }
}

charge! {
    /// La charge de `incidents-lire` : une seule nature, ou toutes ; ceux qui attendent seulement (absent : tous).
    #[derive(Debug)]
    struct ChargeIncidents {
        quoi: Option<Nature> = QUOI,
        en_attente: Option<bool> = dit("Seulement ceux qui attendent", "vrai : seulement ceux qui ne sont pas partis").avancee(),
    }
}

charge! {
    /// La charge de `incident-tel-qu-il-part` : l'empreinte de l'incident, celle que `diagnostic-etat` et
    /// `incidents-lire` rendent.
    #[derive(Debug)]
    struct ChargeIncident {
        empreinte: incidents::CleDIncident = dit("Empreinte", "l'empreinte de l'incident, douze chiffres hexadécimaux"),
    }
}

charge! {
    /// La charge de `incidents-regrouper` et `incidents-oublier` : une seule nature, ou toutes.
    #[derive(Debug)]
    struct ChargeNature {
        quoi: Option<Nature> = QUOI,
    }
}

charge! {
    /// La charge d'un message au developpeur : son texte, ou l'on etait, ses captures.
    #[derive(Debug)]
    struct ChargeMessage {
        texte: String = dit("Message", "le message, en mots"),
        ecran: Option<String> = dit("Où l'on était", "où l'on était (l'écran, ou ce que le LLM a tenté : la route, la charge sans donnée personnelle, la réponse)"),
        captures: Option<Vec<CaptureDeLaPage>> = dit("Captures", "les captures que la personne a montrées, chacune {type : image/png ou image/jpeg, donnees : l'image en base64} ; cinq au plus, de 1,5 Mo chacune au plus"),
    }
}

impl ChargeMessage {
    fn captures(&self) -> &[CaptureDeLaPage] {
        match &self.captures {
            Some(c) => c,
            None => &[],
        }
    }
}

// ------------------------------------------------------------------ ce que les routes rendent

/// Ce que rend une route qui ne dit qu'un compte : sa phrase, et ce qu'elle a compte.
#[derive(Debug, Serialize)]
struct Compte {
    phrase: Phrase,
    #[serde(skip_serializing_if = "Option::is_none")]
    retires: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lues: Option<usize>,
}

/// Ce que rend `incident-navigateur`.
#[derive(Debug, Serialize)]
struct IncidentNote {
    phrase: Phrase,
    note: bool,
    empreinte: Option<incidents::CleDIncident>,
}

/// Ce que rendent `incidents-lire` et `incidents-regrouper` : les lignes gardees (`compagnie::incidents`), en phrases.
#[derive(Debug, Serialize)]
struct Incidents {
    phrase: Phrase,
    phrases: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lignes: Option<Vec<LigneVue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    paquets: Option<Vec<Paquet>>,
}

/// Ce que rend un passage d'envoi (`incidents-envoyer`, `signalements-partir`) : son bilan, et sa phrase.
#[derive(Debug, Serialize)]
struct Envoi<B: Serialize> {
    phrase: Phrase,
    #[serde(flatten)]
    bilan: B,
}

/// Ce que rend `signalement-apercu` : ce que `compagnie::problemes` en dit, et sa phrase.
#[derive(Debug, Serialize)]
struct Message {
    phrase: Phrase,
    #[serde(flatten)]
    apercu: Apercu,
}

/// Un message au developpeur, tel que l'ecran le liste : ce que `compagnie::problemes` en dit, son jour en mots, sa
/// pastille et son depart.
#[derive(Debug, Serialize)]
struct SignalementDit {
    #[serde(flatten)]
    vu: SignalementVu,
    quand_dit: String,
    /// D'ou il est parti : le nom de la compagnie, ou « accueil » (sans compagnie).
    de: String,
    /// Ou l'editeur suit le signalement, dit en mots pour la page ; absent quand rien ne le suit.
    ticket_dit: Option<String>,
    /// Ou il en est, dans « Vos messages ».
    pastille: Pastille,
    /// Ou en est son depart, que la boite dit juste apres l'envoi, avec son merci (`merci`) et, s'il n'est pas parti,
    /// pourquoi (`pas_parti`).
    depart: Pastille,
    merci: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pas_parti: Option<String>,
    /// Une reponse que la boite n'a pas encore montree.
    nouvelle_reponse: bool,
}

/// Ce que rend `signalements` (et ce que `signalement-envoyer` rend avec lui) : les messages, les reponses non lues.
#[derive(Debug, Serialize)]
pub(crate) struct Signalements {
    phrase: Phrase,
    signalements: Vec<SignalementDit>,
    non_lues: usize,
    reponses_dit: Option<String>,
    phrases: Vec<String>,
    ecran: EcranDuMessage,
}

/// Ce que rend `signalement-envoyer` : le message enregistre, et la liste des messages.
#[derive(Debug, Serialize)]
struct Envoye {
    phrase: Phrase,
    id: problemes::IdDeMessage,
    deja: bool,
    signalements: Vec<SignalementDit>,
    non_lues: usize,
    reponses_dit: Option<String>,
    ecran: EcranDuMessage,
}

/// UN INCIDENT GARDE, tel que `incidents-lire` le rend : ce qui le nomme et son envoi ; ce qui part, mot pour mot (son
/// detail, sa trace, la machine), se lit par `incident-tel-qu-il-part`, quand on le demande.
#[derive(Debug, Serialize)]
struct LigneVue {
    quoi: Nature,
    #[serde(with = "socle::paris::ecrit::seconde")]
    quand: Moment,
    empreinte: incidents::CleDIncident,
    ou: String,
    genre: String,
    resume: String,
    fois: u64,
    #[serde(with = "socle::paris::ecrit::seconde")]
    derniere: Moment,
    envoi: incidents::Envoi,
}

impl LigneVue {
    fn de(l: Ligne) -> LigneVue {
        LigneVue { quoi: l.quoi, quand: l.quand, empreinte: l.empreinte, ou: l.ou, genre: l.genre, resume: l.resume, fois: l.fois, derniere: l.derniere, envoi: l.envoi }
    }
}

/// Ce que rend `incident-tel-qu-il-part` : chaque incident de l'empreinte, exactement tel qu'il part.
#[derive(Debug, Serialize)]
struct IncidentsQuiPartent {
    phrase: Phrase,
    phrases: Vec<String>,
    incidents: Vec<PourLEditeur>,
}

/// D'ou vient un groupe : un incident, par son empreinte (ce qui part, mot pour mot, se lit par
/// `incident-tel-qu-il-part`), ou le nombre de paies d'une annee, exactement tel qu'il part.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Contenu {
    Incident { empreinte: incidents::CleDIncident },
    Paies(ContenuParti),
}

/// Un groupe d'incidents semblables, tel que l'ecran « ce qui est parti chez l'editeur » le montre.
#[derive(Debug, Serialize)]
struct Groupe {
    quoi: &'static str,
    ou: String,
    genre: Option<String>,
    resume: String,
    combien: u64,
    partis: u64,
    en_attente: u64,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    premiere: Option<Moment>,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    derniere: Option<Moment>,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    parti_le: Option<Moment>,
    contenu: Contenu,
    dernier_dit: String,
    quoi_dit: &'static str,
    pastille: Pastille,
}

/// L'ecran « ce qui est parti chez l'editeur » : le serveur, si l'envoi est actif, les comptes, les groupes.
#[derive(Debug, Serialize)]
struct Diagnostic {
    phrase: Phrase,
    serveur: socle::garde_reseau::Url,
    envoi: bool,
    total: usize,
    partis: u64,
    en_attente: u64,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    dernier_envoi: Option<Moment>,
    paies_annuelles: Vec<AnneePartie>,
    /// Ce qui part d'autre que les incidents, en mots : le signal de vie du poste (`signal_de_vie::ce_qui_part`).
    phrases: Vec<String>,
    groupes: Vec<Groupe>,
    pastille: Pastille,
    #[serde(skip_serializing_if = "Option::is_none")]
    bilan: Option<BilanIncidents>,
    #[serde(skip_serializing_if = "Option::is_none")]
    couleur: Option<&'static str>,
}

macro_rules! dites {
    ($($t:ty),*) => {
        $(impl Dite for $t {
            fn phrase(&self) -> &Phrase {
                &self.phrase
            }
        })*
    };
}
dites!(Compte, Incidents, IncidentsQuiPartent, Message, Signalements, Envoye, Diagnostic);

impl<B: Serialize> Dite for Envoi<B> {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for IncidentNote {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

// ------------------------------------------------------------------ les routes

/// `boite` : la boite du poste, ou vont les messages. `compagnie` : la racine de la compagnie de la route, dont le journal
/// des incidents se lit et d'ou part ce qui accompagne un message ; aucune sans compagnie, et tout se lit dans la boite.
fn route_de(boite: &problemes::BoiteDuPoste, compagnie: Option<&Path>, nom: Route, charge: &Charge) -> R<Rendu> {
    let racine = match compagnie {
        Some(r) => r,
        None => boite.dossier(),
    };
    match nom {
        Route::Signalements => {
            let SansCharge {} = charge.lire()?;
            en_json(signalements_route(boite, compagnie.is_none())?)
        }
        Route::IncidentNavigateur => {
            // Ce que la page a vu (`incidents::RapportNavigateur`), que le journal des incidents met en forme.
            let ligne = incidents::depuis_navigateur(racine, &charge.lire()?)?;
            en_json(IncidentNote {
                phrase: Phrase::fixe(if ligne.is_some() { "Incident noté." } else { "Rien n'est noté." }),
                note: ligne.is_some(),
                empreinte: ligne.map(|l| l.empreinte),
            })
        }
        Route::DiagnosticEtat => {
            let SansCharge {} = charge.lire()?;
            en_json(diagnostic_etat(racine)?)
        }
        Route::DiagnosticEnvoyer => {
            let SansCharge {} = charge.lire()?;
            let bilan = incidents::envoyer(racine);
            let mut etat = diagnostic_etat(racine)?;
            // La couleur du message qui le dit : un envoi impossible est refuse, sinon parti.
            etat.couleur = Some(socle::ecran::couleur_de_l_etat(if bilan.erreur.is_some() { socle::ecran::EtatDEcran::Refuse } else { socle::ecran::EtatDEcran::Fait }));
            etat.phrase = match &bilan.erreur {
                Some(e) => socle::phrase!("Envoi impossible : {}", e),
                None => socle::phrase!("{} incident(s) envoyé(s).", bilan.envoyes),
            };
            etat.bilan = Some(bilan);
            en_json(etat)
        }
        Route::IncidentsEnvoyer => {
            let SansCharge {} = charge.lire()?;
            let bilan = incidents::envoyer(racine);
            en_json(Envoi { phrase: phrase_d_envoi(bilan.envoyes, bilan.reste, bilan.erreur.as_deref(), bilan.occupe), bilan })
        }
        // Couper ou rendre l'envoi des incidents a l'editeur.
        Route::DiagnosticRegler => {
            let c: ChargeRegler = charge.lire()?;
            incidents::regler_envoi(racine, c.actif)?;
            let mut etat = diagnostic_etat(racine)?;
            etat.phrase = if etat.envoi {
                Phrase::fixe("Le signalement des dysfonctionnements est réactivé.")
            } else {
                Phrase::fixe("Le signalement des dysfonctionnements est désactivé : rien ne part plus chez l'éditeur.")
            };
            en_json(etat)
        }
        Route::IncidentsLire => {
            let c: ChargeIncidents = charge.lire()?;
            let lignes = incidents::lire(racine, c.quoi, c.en_attente == Some(true))?;
            let phrases = lignes.iter().map(phrase_d_incident).collect();
            en_json(Incidents { phrase: socle::phrase!("{} incident(s) gardé(s) sur ce poste.", lignes.len()), phrases, lignes: Some(lignes.into_iter().map(LigneVue::de).collect()), paquets: None })
        }
        Route::IncidentTelQuIlPart => {
            let c: ChargeIncident = charge.lire()?;
            let siennes: Vec<Ligne> = incidents::lire(racine, None, false)?.into_iter().filter(|l| l.empreinte == c.empreinte).collect();
            let phrase = match siennes.len() {
                0 => Phrase::fixe("Aucun incident de cette empreinte n'est gardé sur ce poste."),
                n => socle::phrase!("{} incident(s) de cette empreinte, tels qu'ils partent.", n),
            };
            let phrases = siennes.iter().map(phrase_d_incident).collect();
            en_json(IncidentsQuiPartent { phrase, phrases, incidents: siennes.iter().map(|l| incidents::pour_l_editeur(racine, l)).collect() })
        }
        Route::IncidentsRegrouper => {
            let c: ChargeNature = charge.lire()?;
            let paquets = incidents::regrouper(racine, c.quoi)?;
            en_json(Incidents { phrase: socle::phrase!("{} sorte(s) d'incident gardée(s) sur ce poste.", paquets.len()), phrases: paquets.iter().map(phrase_de_paquet).collect(), lignes: None, paquets: Some(paquets) })
        }
        Route::IncidentsOublier => {
            let c: ChargeNature = charge.lire()?;
            let n = incidents::oublier(racine, c.quoi)?;
            en_json(Compte { phrase: socle::phrase!("{} incident(s) effacé(s) de ce poste.", n), retires: Some(n), lues: None })
        }
        Route::SignalementApercu => {
            let c: ChargeMessage = charge.lire()?;
            let apercu = problemes::apercu(boite, compagnie, &c.texte, c.ecran.as_deref(), c.captures())?;
            let phrase = socle::phrase!("Ce message partirait chez {}, avec {} incidents et {} captures.", apercu.serveur, apercu.incidents, apercu.captures);
            en_json(Message { phrase, apercu })
        }
        Route::SignalementEnvoyer => {
            let c: ChargeMessage = charge.lire()?;
            let e = problemes::envoyer(boite, compagnie, &c.texte, c.ecran.as_deref(), c.captures())?;
            let liste = signalements_route(boite, compagnie.is_none())?;
            let depart = liste.signalements.iter().find(|s| s.vu.garde.id == e.id).map(|s| s.depart.mots.clone());
            let dit = if e.deja { "Ce message est déjà enregistré" } else { "Message enregistré pour le développeur" };
            let avec = match c.captures().len() {
                0 => String::from("sans capture"),
                1 => String::from("avec 1 capture"),
                n => format!("avec {n} captures"),
            };
            let phrase = match depart {
                Some(d) => socle::phrase!("{}, {}. {}", dit, avec, d),
                None => socle::phrase!("{}, {}.", dit, avec),
            };
            en_json(Envoye { phrase, id: e.id, deja: e.deja, signalements: liste.signalements, non_lues: liste.non_lues, reponses_dit: liste.reponses_dit, ecran: liste.ecran })
        }
        Route::SignalementsLus => {
            let SansCharge {} = charge.lire()?;
            let n = problemes::signalements_lus(boite)?;
            en_json(Compte { phrase: socle::phrase!("Réponses marquées lues : {}.", n), retires: None, lues: Some(n) })
        }
        Route::SignalementsPartir => {
            let SansCharge {} = charge.lire()?;
            let bilan: BilanMessages = problemes::partir(boite);
            en_json(Envoi { phrase: phrase_d_envoi(bilan.partis, bilan.reste, bilan.erreur.as_deref(), bilan.occupe), bilan })
        }
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

/// LES PASTILLES DU DIAGNOSTIC (`couleur_de_l_etat`) : coupe par la compagnie, une information ; rien de note ou tout
/// parti, fait ; des incidents en attente, une information (ils partent d'eux-memes).
fn pastille_du_diagnostic(envoi: bool, total: usize, attente: u64) -> Pastille {
    if !envoi {
        Pastille::de(socle::ecran::EtatDEcran::Information, "désactivé")
    } else if total == 0 {
        Pastille::de(socle::ecran::EtatDEcran::Fait, "rien à signaler")
    } else if attente > 0 {
        Pastille::de(socle::ecran::EtatDEcran::Information, &format!("{} en attente", attente))
    } else {
        Pastille::de(socle::ecran::EtatDEcran::Fait, "tout est parti")
    }
}

/// Le nom de ce qui est parti, tel que la boite le titre.
fn quoi_dit(quoi: Nature) -> &'static str {
    match quoi {
        Nature::Logiciel => "plantage",
        Nature::Refus => "refus du moteur",
        Nature::Dpae => "DPAE rejetée",
        Nature::Dsn => "DSN rejetée",
    }
}

/// `diagnostic_etat` : l'ecran « ce qui est parti chez l'editeur ». Le journal des incidents, regroupe, avec pour chaque
/// groupe ce qui est parti et ce qui attend, et son empreinte : EXACTEMENT ce qui part (`pour_l_editeur`), pas un
/// resume, se lit par `incident-tel-qu-il-part`, quand on le demande (AGENTS, « On ne charge que ce qu'on ouvre ») :
/// l'utilisateur lit ce qui quitte son poste.
fn diagnostic_etat(racine: &Path) -> R<Diagnostic> {
    let (serveur, _) = incidents::configuration(racine)?;
    let lignes = incidents::lire(racine, None, false)?;
    // Un groupe par cle d'incident ; un rejet de declaration, qui ne se regroupe pas, a la sienne avec son instant.
    let mut groupes: Vec<((incidents::CleDIncident, Option<Moment>), Groupe)> = Vec::new();
    for l in &lignes {
        let cle = (l.empreinte.clone(), (!l.quoi.se_regroupe()).then_some(l.quand));
        let i = match groupes.iter().position(|(k, _)| *k == cle) {
            Some(i) => i,
            None => {
                let g = Groupe {
                    quoi: l.quoi.nom(),
                    ou: l.ou.clone(),
                    genre: Some(l.genre.clone()),
                    resume: l.resume.clone(),
                    combien: 0,
                    partis: 0,
                    en_attente: 0,
                    premiere: Some(l.quand),
                    derniere: Some(l.quand),
                    parti_le: None,
                    contenu: Contenu::Incident { empreinte: l.empreinte.clone() },
                    dernier_dit: String::new(),
                    quoi_dit: quoi_dit(l.quoi),
                    pastille: Pastille::de(socle::ecran::EtatDEcran::Information, ""),
                };
                groupes.push((cle, g));
                groupes.len() - 1
            }
        };
        let g = &mut groupes[i].1;
        // Un incident revu (ses doublons, `fois`) compte autant de fois qu'il a eu lieu.
        g.combien += l.fois;
        g.derniere = Some(l.derniere);
        g.dernier_dit = format!("dernier le {}", l.derniere.dit());
        if !l.resume.is_empty() {
            g.resume = l.resume.clone();
        }
        if l.envoi.etat == DEPOSE {
            g.partis += l.fois;
            if let Some(q) = l.envoi.quand {
                g.parti_le = Some(q);
            }
        } else if l.envoi.etat == EN_ATTENTE {
            g.en_attente += l.fois;
        }
    }
    let mut liste: Vec<Groupe> = groupes.into_iter().map(|(_, g)| g).collect();
    for g in liste.iter_mut() {
        g.pastille = match &g.parti_le {
            _ if g.en_attente > 0 => Pastille::de(socle::ecran::EtatDEcran::Information, &format!("{} en attente", g.en_attente)),
            Some(le) => Pastille::de(socle::ecran::EtatDEcran::Fait, &format!("parti le {}", le.dit())),
            None => Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti"),
        };
    }
    let partis: Vec<Moment> =liste.iter().filter_map(|g| g.parti_le).collect();
    let (partis_total, en_attente_total) = (liste.iter().map(|g| g.partis).sum::<u64>(), liste.iter().map(|g| g.en_attente).sum::<u64>());
    // LE NOMBRE DE PAIES DE L'ANNEE se voit dans la meme liste : une entree par annee partie, avec exactement ce qui a
    // quitte le poste. Ce n'est pas un incident : il ne compte ni dans `total`, ni dans `partis`.
    let annees = compagnie::nombre_de_paies::annees_parties(racine)?;
    for a in &annees {
        liste.push(Groupe {
            quoi: "paies",
            ou: "une fois par an".to_string(),
            genre: None,
            resume: format!("{} : {} paie(s) faite(s)", a.annee, a.paies),
            combien: 1,
            partis: 1,
            en_attente: 0,
            premiere: a.parti_le,
            derniere: a.parti_le,
            parti_le: a.parti_le,
            contenu: Contenu::Paies(a.contenu.clone()),
            dernier_dit: if let Some(q) = a.parti_le { format!("dernier le {}", q.dit()) } else { "pas encore parti".to_string() },
            quoi_dit: "nombre de paies",
            pastille: match a.parti_le {
                Some(q) => Pastille::de(socle::ecran::EtatDEcran::Fait, &format!("parti le {}", q.dit())),
                None => Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti"),
            },
        });
    }
    // Les plus recents d'abord ; tri stable.
    liste.sort_by(|a, b| b.derniere.cmp(&a.derniere));
    let envoi = incidents::envoi(racine)?;
    let dernier_envoi = partis.into_iter().max();
    let total = lignes.len();
    Ok(Diagnostic {
        phrase: socle::phrase!(
            "Signalement des dysfonctionnements : {} ; incidents gardés : {}, partis : {}, en attente : {}.",
            if envoi { "actif" } else { "désactivé" },
            total,
            partis_total,
            en_attente_total
        ),
        pastille: pastille_du_diagnostic(envoi, total, en_attente_total),
        serveur,
        envoi,
        total,
        partis: partis_total,
        en_attente: en_attente_total,
        dernier_envoi,
        paies_annuelles: annees,
        phrases: vec![compagnie::signal_de_vie::ce_qui_part(racine)?.to_string()],
        groupes: liste,
        bilan: None,
        couleur: None,
    })
}

/// La route `signalements` : les messages faits depuis ce poste (la boite `boite`), et les reponses non lues.
/// `sans_compagnie` : lue sans compagnie, rien d'une compagnie ne partirait avec un message.
pub(crate) fn signalements_route(boite: &problemes::BoiteDuPoste, sans_compagnie: bool) -> R<Signalements> {
    let liste = problemes::signalements(boite)?;
    let ecran = ecran_du_message(sans_compagnie, compagnie::bridage::paquet_soude());
    // Les reponses que la boite n'a pas encore montrees.
    let non_lues = liste.iter().filter(|s| s.garde.reponse.is_some() && s.garde.lu != Some(true)).count();
    // D'ou chacun est parti : le nom de sa compagnie, lu maintenant (`installation::nom_de` de son dossier ; un dossier
    // qui n'est plus la se dit par son nom de dossier, comme sa tuile), une fois par dossier ; « accueil » sans compagnie.
    let mut noms: Vec<(compagnie::installation::DossierRattache, String)> = Vec::new();
    let mut dits: Vec<SignalementDit> = Vec::with_capacity(liste.len());
    for vu in liste {
        // Son depart, que la boite du message dit juste apres l'envoi (une information ; pourquoi il n'est pas
        // parti, `problemes::passage` le note).
        let (pastille, depart) = match vu.etat {
            EtatDuMessage::EnCours => (Pastille::de(socle::ecran::EtatDEcran::Information, "en cours d'envoi"), Pastille::de(socle::ecran::EtatDEcran::Information, "Envoi en cours…")),
            EtatDuMessage::PasParti => (Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti"), Pastille::de(socle::ecran::EtatDEcran::Information, "Pas encore parti")),
            EtatDuMessage::Arrive => (Pastille::de(socle::ecran::EtatDEcran::Information, ecran.attente), Pastille::de(socle::ecran::EtatDEcran::Fait, "Message envoyé.")),
        };
        let merci = if matches!(vu.etat, EtatDuMessage::Arrive) { ecran.merci_parti } else { ecran.merci };
        // Pas parti : ce qui l'a arrete, quand un envoi a echoue ; aucun echec, il attend son envoi, et la boite le dit.
        let pas_parti = matches!(vu.etat, EtatDuMessage::PasParti).then(|| match &vu.raison {
            Some(raison) => raison.clone(),
            None => ecran.pas_parti.to_string(),
        });
        let nouvelle_reponse = vu.garde.reponse.is_some() && vu.garde.lu != Some(true);
        let ticket_dit = vu.garde.ticket.as_ref().map(|_| match vu.garde.ticket_numero {
            Some(n) => format!("ticket n° {}", n),
            None => "ticket".to_string(),
        });
        let de = match &vu.garde.compagnie {
            None => "accueil".to_string(),
            Some(d) => match noms.iter().find(|(x, _)| x == d) {
                Some((_, nom)) => nom.clone(),
                None => {
                    let nom = compagnie::installation::nom_de(&d.racine(boite.installation()))?;
                    noms.push((d.clone(), nom.clone()));
                    nom
                }
            },
        };
        dits.push(SignalementDit { quand_dit: vu.garde.quand.dit(), de, ticket_dit, pastille, depart, merci, pas_parti, nouvelle_reponse, vu });
    }
    let reponses_dit = (non_lues > 0).then(|| socle::ecran::compte(non_lues, "réponse", "réponses"));
    // Chaque message par son jour, d'ou il est parti et son depart, en mots du moteur : son texte est celui que la
    // personne a ecrit (il peut porter un nom de fichier, un bout de code) ; il se lit dans `signalements`, tel qu'elle
    // l'a ecrit.
    let phrases = dits.iter().map(|s| format!("Message du {} ({}) : {}", s.quand_dit, s.de, s.depart.mots.to_lowercase())).collect();
    Ok(Signalements {
        phrase: socle::phrase!("Messages au développeur : {} ; réponses non lues : {}.", dits.len(), non_lues),
        signalements: dits,
        non_lues,
        reponses_dit,
        phrases,
        ecran,
    })
}

/// Un passage d'envoi (incidents ou messages) : ce qui est parti, ce qui attend, et pourquoi.
fn phrase_d_envoi(partis: usize, reste: usize, erreur: Option<&str>, occupe: bool) -> Phrase {
    if occupe {
        return Phrase::fixe("Un autre envoi est en cours : il prend aussi ceux-ci.");
    }
    let erreur: String = erreur.iter().map(|e| format!(" {}", e)).collect();
    socle::phrase!("{} parti(s) chez le développeur ; {} en attente.{}", partis, reste, erreur)
}

/// Un incident garde : quand, sa nature, ce qu'il dit, et s'il est parti.
fn phrase_d_incident(l: &Ligne) -> String {
    format!("{} · {} · {} — {}", l.quand.dit(), l.quoi.nom(), l.resume, if l.envoi.etat == DEPOSE { "parti" } else { "pas encore parti" })
}

/// Un paquet d'incidents semblables : combien, sa nature, ce qu'il dit, le dernier.
fn phrase_de_paquet(p: &Paquet) -> String {
    format!("{} fois · {} · {} — le dernier le {}", p.combien, p.quoi.nom(), p.resume, p.derniere.dit())
}

/// CE QUE LA BOITE « Un problème, une idée ? » DIT (`ecran` de `signalements` et `signalement-envoyer`) : la question, les
/// captures, ce qui part avec le message, et ce qu'elle dit d'un message envoye.
#[derive(Debug, Serialize)]
pub(crate) struct EcranDuMessage {
    titre: &'static str,
    question: &'static str,
    /// Les limites du message, que `problemes` tient (son refus les redit) : la page ne prend pas plus.
    texte_max: usize,
    captures_max: usize,
    capture_max: socle::grandeurs::Octets,
    types: Vec<&'static str>,
    captures: String,
    /// Aucun dans le paquet soudé (la démo, la page des droits) : la page de confidentialité du site le dit (Léandre,
    /// 27/11/2026 : « si les gens décident d'envoyer un message ils envoient un message »).
    #[serde(skip_serializing_if = "Option::is_none")]
    ce_qui_part: Option<&'static str>,
    trop: String,
    format: &'static str,
    taille: &'static str,
    ratee: &'static str,
    merci: &'static str,
    merci_parti: &'static str,
    pas_parti: &'static str,
    deja: &'static str,
    attente: &'static str,
    vos_messages: &'static str,
    envoi: &'static str,
    /// La pastille de la boite reduite, qui la rouvre.
    reduite: &'static str,
    retirer: &'static str,
    en_capture: &'static str,
}

/// `sans_compagnie` : aucune compagnie n'est lue, rien des salariés ne part (`diagnostic::texte_en_forme` ne connaît
/// personne). `soude` : le paquet soudé (la démo, la page des droits) ne garde rien d'une ouverture à l'autre, et
/// rien ne repasse de lui-même (pas de veille) : il ne promet ni réponse ni renvoi.
fn ecran_du_message(sans_compagnie: bool, soude: bool) -> EcranDuMessage {
    EcranDuMessage {
        titre: Place::Signaler.nom(),
        texte_max: problemes::TEXTE_MAX,
        captures_max: problemes::CAPTURES_MAX,
        capture_max: problemes::CAPTURE_MAX,
        types: problemes::TypeDeCapture::TOUS.iter().map(|t| t.texte()).collect(),
        question: "Ce qui ne va pas, ce qui vous manque, ce que vous aimeriez :",
        captures: format!("Captures d'écran, {} au plus : collez-les (Ctrl+V), choisissez des images ou capturez l'écran.", problemes::CAPTURES_MAX),
        ce_qui_part: if soude {
            None
        } else if sans_compagnie {
            Some("Pour qu'on trouve la panne sans vous redemander, partent avec votre message : cet ordinateur (système, version, mémoire, disque, écran), tout ce que vous et PuppetPaie avez fait ces 3 dernières minutes, et les derniers dysfonctionnements notés. Les NIR, IBAN, courriels et téléphones y sont remplacés par leur forme ; noms, montants, dates et codes restent tels quels.")
        } else {
            Some("Pour qu'on trouve la panne sans vous redemander, partent avec votre message : cet ordinateur (système, version, mémoire, disque, écran), tout ce que vous et PuppetPaie avez fait ces 3 dernières minutes, et les derniers dysfonctionnements notés. Les noms, NIR, adresses, IBAN, naissances, courriels et téléphones de vos salariés y sont remplacés par leur forme (« salarié n°2 ») et la compagnie n'est pas nommée ; montants, dates et codes restent tels quels.")
        },
        trop: format!("{} captures au plus.", problemes::CAPTURES_MAX),
        format: "Une capture doit être une image PNG ou JPEG.",
        taille: "Une capture dépasse 1,5 Mo : réduisez-la, ou découpez-la.",
        ratee: "La capture n'a pas pu se faire.",
        merci: "Merci, votre message est enregistré.",
        merci_parti: if soude { "Merci ! Votre message est parti chez l'éditeur." } else { "Merci ! La réponse de l'éditeur viendra ici, dans « Vos messages »." },
        pas_parti: if soude { "Il n'est pas parti." } else { "PuppetPaie le renverra de lui-même." },
        deja: "Ce message était déjà enregistré : il ne part qu'une fois.",
        attente: if soude { "arrivé" } else { "arrivé, en attente de réponse" },
        vos_messages: "Vos messages",
        envoi: "Envoi…",
        reduite: "Message en cours — reprendre",
        retirer: "Retirer cette capture",
        en_capture: "capture…",
    }
}
