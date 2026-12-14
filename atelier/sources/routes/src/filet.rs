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
use compagnie::problemes::{self, Apercu, BilanMessages, CaptureDeLaPage, EtatDuMessage};
use crate::catalogue::{Acte, Affiche, Fiche, FORME, OPERATION};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::declaration::{charge, dit, ChampDuType, ChargeDuType, Legende};
use crate::ecran::{EcranRendu, EnregistrerLEcran};
use socle::ecran::{ColonneRendue, RangeeRendue, SorteDeRangee, TableauRendu};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::CaseDeLaFiche;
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
        // « Voir ce qui part », hors de la boite : ce qui part se dit dans le « i » de son message.
        ecran: Ecran::LectureAvancee,
    },
    Fiche {
        route: Route::SignalementEnvoyer,
        geste: "Écrire au développeur (un problème, une idée) ; le message part seul.",
        charge: &ChargeMessage::CHARGE,
        exemple: r#"{"texte":"La phrase de la DSN est coupée.","ecran":"Engagements, novembre 2026","captures":[{"type":"image/png","donnees":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="}]}"#,
        rend: "ce que rend signalements, la boîte vidée pour un message neuf, qui dit merci ; id, deja (vrai : il était déjà enregistré)",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        // La boite que rend signalements l'envoie.
        ecran: Ecran::Geste(Place::Signaler),
    },
    Fiche {
        route: Route::Signalements,
        geste: "La boîte « Un problème, une idée ? » : le message, ses captures, vos messages.",
        charge: &ChargeDeLaBoite::CHARGE,
        exemple: r#"{"ecran":"Engagements"}"#,
        rend: "titre, les cases du message et des captures, le geste qui l'envoie (sa charge porte ecran), le tableau de vos messages, les plus récents d'abord, une poignée (chacun son texte, son jour, où en est son départ, et sous lui la réponse de l'éditeur et son jour), et s'il y en a d'autres, le rang « Voir les autres » qui se déplie sur eux (autres : ces messages seuls), en_se_montrant (signalements-lus, quand des réponses ne sont pas lues), reponses_dit, en_cours",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Rendu(Place::Signaler),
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
        // L'ecran de la boite l'appelle en se montrant (`en_se_montrant`).
        ecran: Ecran::Geste(Place::Signaler),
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
        // La page l'appelle d'elle-meme, quand quelque chose casse en elle (`js/tuyau.js`).
        ecran: Ecran::SansEcran,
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

/// Ou l'on etait : l'ecran, ou ce que le LLM a tente.
const OU_L_ON_ETAIT: Legende = dit("Où l'on était", "où l'on était (l'écran, ou ce que le LLM a tenté : la route, la charge sans donnée personnelle, la réponse)");

charge! {
    /// La charge de `signalements` : ou l'on etait, que le message emportera (le geste qui l'envoie le redit) ; les
    /// messages montres d'abord (les plus recents), ou les autres, seuls.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeDeLaBoite {
        #[serde(skip_serializing_if = "Option::is_none")]
        ecran: Option<String> = OU_L_ON_ETAIT,
        #[serde(skip_serializing_if = "Option::is_none")]
        autres: Option<bool> = dit("Les autres", "vrai : les messages plus anciens que ceux que la boîte montre d'abord, seuls").avancee(),
    }
}

/// CE QUE LA BOITE DONNE A SES ROUTES : ou l'on etait, au geste qui envoie le message ; les autres messages, au rang qui
/// les deplie.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLaBoiteRendue {
    Envoi(OuLOnEtait),
    Autres(ChargeDeLaBoite),
}

charge! {
    /// La charge d'un message au developpeur : son texte, ou l'on etait, ses captures.
    #[derive(Debug)]
    struct ChargeMessage {
        texte: String = dit("Ce qui ne va pas, ce qui vous manque", "le message, en mots").longue(),
        ecran: Option<String> = OU_L_ON_ETAIT,
        captures: Option<Vec<CaptureDeLaPage>> = dit("Captures d'écran", "les captures que la personne a montrées, chacune {type : image/png ou image/jpeg, donnees : l'image en base64} ; cinq au plus, de 1,5 Mo chacune au plus"),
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

/// LE BOUTON DU BANDEAU « Un problème, une idée ? », tel que l'ouverture le rend (`demarrage`) : son titre, ce qu'il
/// fait (au survol), et les reponses non lues qu'il dit. On ne charge que ce qu'on ouvre : la boite elle-meme se lit quand il se clique
/// (`signalements`).
#[derive(Debug, Serialize)]
pub(crate) struct BoutonDuFilet {
    phrase: Phrase,
    titre: &'static str,
    /// Ce qu'il fait, au survol.
    survol: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reponses_dit: Option<String>,
}

/// Les reponses non lues : celles que la boite n'a pas encore montrees.
fn non_lues(liste: &[problemes::SignalementVu]) -> usize {
    liste.iter().filter(|s| s.garde.reponse.is_some() && s.garde.lu != Some(true)).count()
}

/// Ce que dit le bouton du bandeau des reponses non lues : leur compte, aucune phrase sans elles.
fn reponses_dit(non_lues: usize) -> Option<String> {
    (non_lues > 0).then(|| socle::ecran::compte(non_lues, "réponse", "réponses"))
}

/// Le bouton du bandeau (`BoutonDuFilet`), depuis la boite du poste.
pub(crate) fn bouton_du_filet(boite: &problemes::BoiteDuPoste) -> R<BoutonDuFilet> {
    let n = non_lues(&problemes::signalements(boite)?);
    Ok(BoutonDuFilet { phrase: socle::phrase!("Réponses non lues : {}.", n), titre: Place::Signaler.nom(), survol: "Écrire au développeur : un problème, ce qui vous manque.", reponses_dit: reponses_dit(n) })
}

/// CE QUE REND `signalements` : la boite « Un problème, une idée ? » telle qu'on la voit et la saisit (son titre, la case
/// du message et celle des captures, le geste qui l'envoie, et « Vos messages », un rang chacun), les reponses non lues
/// (que le bouton du bandeau dit), et si un message part encore. `reduire` et `reprendre` : la boite rangee le temps de
/// prendre l'ecran qu'elle cachait, et la pastille qui la rouvre.
#[derive(Debug, Serialize)]
pub(crate) struct Signalements {
    phrase: Phrase,
    titre: &'static str,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLaBoiteRendue, &'static str>,
    fermer: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reponses_dit: Option<String>,
    /// Un message part encore : la boite ouverte se relit jusqu'a ce qu'il soit parti.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    en_cours: bool,
    reduire: &'static str,
    reprendre: &'static str,
}

/// Ce que rend `signalement-envoyer` : le message enregistre, et la boite, videe pour un message neuf, qui dit merci.
#[derive(Debug, Serialize)]
struct Envoye {
    id: problemes::IdDeMessage,
    deja: bool,
    #[serde(flatten)]
    boite: Signalements,
}

impl Dite for Envoye {
    fn phrase(&self) -> &Phrase {
        &self.boite.phrase
    }
}

/// OU L'ON ETAIT QUAND ON A OUVERT LA BOITE (la charge de `signalements`, et celle du geste qui envoie) : le message
/// l'emporte. Rien : l'accueil, la ligne de commande.
#[derive(Debug, Serialize)]
pub(crate) struct OuLOnEtait {
    #[serde(skip_serializing_if = "Option::is_none")]
    ecran: Option<String>,
}

/// LA CASE DES CAPTURES D'UN MESSAGE (`catalogue::Forme::Captures`) : combien au plus, leur poids et leurs types (le
/// refus de `problemes` les redit), et les mots de ses gestes : choisir des images, prendre l'ecran (la page sans la
/// boite), retirer une capture, celle qui se prend encore, et celle qui a manque ; et ce qu'elle dit d'une image qu'elle
/// ne prend pas (le moteur la refuserait a l'envoi).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseDesCaptures {
    nombre: usize,
    poids: socle::grandeurs::Octets,
    types: Vec<&'static str>,
    choisir: &'static str,
    capturer: &'static str,
    retirer: &'static str,
    en_capture: &'static str,
    ratee: &'static str,
    /// Ce qu'elle dit d'une image qu'elle ne prend pas : une de trop, d'un autre type, trop lourde.
    trop: String,
    format: &'static str,
    taille: &'static str,
}

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for Vec<CaptureDeLaPage> {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::Captures;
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
dites!(Compte, Incidents, IncidentsQuiPartent, Message, Signalements, BoutonDuFilet, Diagnostic);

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
            let c: ChargeDeLaBoite = charge.lire()?;
            match c.autres {
                Some(true) => en_json(autres_signalements(boite)?),
                _ => en_json(signalements_route(boite, compagnie.is_none(), c.ecran, None)?),
            }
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
            let mut boite_vue = signalements_route(boite, compagnie.is_none(), c.ecran.clone(), Some(merci_du_message(e.deja)))?;
            let dit = if e.deja { "Ce message est déjà enregistré" } else { "Message enregistré pour le développeur" };
            let avec = match c.captures().len() {
                0 => String::from("sans capture"),
                1 => String::from("avec 1 capture"),
                n => format!("avec {n} captures"),
            };
            boite_vue.phrase = socle::phrase!("{}, {}.", dit, avec);
            en_json(Envoye { id: e.id, deja: e.deja, boite: boite_vue })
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
/// Les cles des cases de la boite, celles de la charge de `signalement-envoyer` (`ChargeMessage`).
const ENVOYER: Affiche = Affiche::new("Envoyer");
const VOS_MESSAGES: Affiche = Affiche::new("Vos messages");
const FERMER: Affiche = Affiche::new("Fermer");
const REDUIRE: Affiche = Affiche::new("Réduire");
const REPRENDRE: Affiche = Affiche::new("Message en cours — reprendre");
const CHOISIR: Affiche = Affiche::new("Choisir des images");
const CAPTURER: Affiche = Affiche::new("Capturer l'écran");
const RETIRER: Affiche = Affiche::new("Retirer cette capture");
const EN_CAPTURE: Affiche = Affiche::new("Capture…");

/// LA CASE D'UN CHAMP DE LA CHARGE DU MESSAGE, son libelle et sa forme tels que la charge les declare : qui lit la fiche
/// de `signalement-envoyer` voit la meme case que la personne.
fn case_du_message(nom: &'static str) -> R<CaseDeLaFiche<&'static str>> {
    match ChargeMessage::CHARGE.champs.iter().find(|c| c.champ.nom == nom) {
        Some(c) => Ok(CaseDeLaFiche::simple(nom, c.champ.libelle, c.champ.forme, None)),
        None => Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, format!("Défaut du logiciel : la charge du message n'a pas de champ « {} ».", nom))),
    }
}

/// La route `signalements` : la boite « Un problème, une idée ? », les messages faits depuis ce poste (la boite `boite`)
/// et leurs reponses. `sans_compagnie` : lue sans compagnie, rien d'une compagnie ne partirait avec un message. `ou` : ou
/// l'on etait, que le message emportera. `merci` : ce que la boite dit en tete, juste apres un envoi.
pub(crate) fn signalements_route(boite: &problemes::BoiteDuPoste, sans_compagnie: bool, ou: Option<String>, merci: Option<crate::Encart>) -> R<Signalements> {
    let liste = problemes::signalements(boite)?;
    // Le paquet soudé (la démo, la page des droits) ne garde rien d'une ouverture à l'autre, et rien ne repasse de
    // lui-même (pas de veille) : il ne promet ni réponse ni renvoi.
    let soude = compagnie::bridage::paquet_soude();
    // Les reponses que la boite n'a pas encore montrees.
    let non_lues = non_lues(&liste);
    let en_cours = liste.iter().any(|s| matches!(s.etat, EtatDuMessage::EnCours));
    let n = liste.len();
    // VOS MESSAGES, les plus recents d'abord, une poignee ; les autres se deplient dessous, lus quand on l'ouvre.
    let d_abord = crate::ecran::MONTRES_D_ABORD.min(n);
    let tableaux = tableau_des_messages(&liste[..d_abord], soude).into_iter().collect();
    let suite = (n > d_abord).then(|| crate::ecran::RangDeLEcran::les_autres(n - d_abord, Route::Signalements, ChargeDeLaBoiteRendue::Autres(ChargeDeLaBoite { ecran: None, autres: Some(true) })));
    let captures = CaseDesCaptures {
        nombre: problemes::CAPTURES_MAX,
        poids: problemes::CAPTURE_MAX,
        types: problemes::TypeDeCapture::TOUS.iter().map(|t| t.texte()).collect(),
        choisir: CHOISIR.texte(),
        capturer: CAPTURER.texte(),
        retirer: RETIRER.texte(),
        en_capture: EN_CAPTURE.texte(),
        ratee: "La capture n'a pas pu se faire.",
        trop: format!("{} captures au plus.", problemes::CAPTURES_MAX),
        format: "Une capture doit être une image PNG ou JPEG.",
        taille: "Une capture dépasse 1,5 Mo : réduisez-la, ou découpez-la.",
    };
    let texte = case_du_message(crate::declaration::cle!(ChargeMessage, texte))?;
    // Ce qui part avec le message se dit dans le « i » de sa case. Rien dans le paquet soudé (la démo, la page des droits) :
    // la page de confidentialité du site le dit (Léandre, 27/11/2026 : « si les gens décident d'envoyer un message ils
    // envoient un message »).
    let texte = if soude {
        texte
    } else if sans_compagnie {
        texte.informant(String::from("Pour qu'on trouve la panne sans vous redemander, partent avec votre message : cet ordinateur (système, version, mémoire, disque, écran), tout ce que vous et PuppetPaie avez fait ces 3 dernières minutes, et les derniers dysfonctionnements notés. Les NIR, IBAN, courriels et téléphones y sont remplacés par leur forme ; noms, montants, dates et codes restent tels quels."))
    } else {
        texte.informant(String::from("Pour qu'on trouve la panne sans vous redemander, partent avec votre message : cet ordinateur (système, version, mémoire, disque, écran), tout ce que vous et PuppetPaie avez fait ces 3 dernières minutes, et les derniers dysfonctionnements notés. Les noms, NIR, adresses, IBAN, naissances, courriels et téléphones de vos salariés y sont remplacés par leur forme (« salarié n°2 ») et la compagnie n'est pas nommée ; montants, dates et codes restent tels quels."))
    };
    let cases = vec![
        texte,
        case_du_message(crate::declaration::cle!(ChargeMessage, captures))?
            .informant(format!("{} au plus : collez-les (Ctrl+V), choisissez des images ou capturez l'écran.", problemes::CAPTURES_MAX))
            .limitee(captures),
    ];
    let reponses_dit = reponses_dit(non_lues);
    Ok(Signalements {
        phrase: socle::phrase!("Messages au développeur : {} ; réponses non lues : {}.", n, non_lues),
        titre: Place::Signaler.nom(),
        ecran: EcranRendu {
            encarts: merci.into_iter().collect(),
            cases,
            tableaux,
            suite,
            enregistrer: Some(EnregistrerLEcran::a_plat(Route::SignalementEnvoyer, ChargeDeLaBoiteRendue::Envoi(OuLOnEtait { ecran: ou }), ENVOYER)),
            // Ouvrir la boite rend lues les reponses qui ne l'etaient pas.
            en_se_montrant: (non_lues > 0).then_some(Route::SignalementsLus),
            ..EcranRendu::vide()
        },
        reponses_dit,
        en_cours,
        fermer: FERMER.texte(),
        reduire: REDUIRE.texte(),
        reprendre: REPRENDRE.texte(),
    })
}

/// LE TABLEAU DE MESSAGES `liste` (« Vos messages »), des choses pareilles : chacun son texte, son jour et ou il en est
/// (qui l'a ecrit, c'est toujours la compagnie : la boite ne le redit pas) ; sous lui, rattachee a lui, la reponse de
/// l'editeur et son jour, ou ce qui l'a arrete quand un envoi a manque. Aucun message : aucun tableau. `soude` : le paquet
/// soude, qui ne promet ni reponse ni renvoi.
fn tableau_des_messages(liste: &[problemes::SignalementVu], soude: bool) -> Option<TableauRendu> {
    let mut rangees: Vec<RangeeRendue> = Vec::with_capacity(liste.len() * 2);
    for vu in liste {
        let texte = match (&vu.garde.ticket, vu.garde.ticket_numero) {
            (_, Some(t)) => format!("{} (ticket n° {})", vu.garde.texte, t),
            (Some(_), None) => format!("{} (ticket)", vu.garde.texte),
            (None, None) => vu.garde.texte.clone(),
        };
        let pastille = match (&vu.garde.reponse, vu.etat) {
            (Some(_), _) if vu.garde.lu != Some(true) => Pastille::de(socle::ecran::EtatDEcran::Information, "nouvelle réponse"),
            (Some(_), _) => Pastille::de(socle::ecran::EtatDEcran::Fait, "répondu"),
            (None, EtatDuMessage::EnCours) => Pastille::de(socle::ecran::EtatDEcran::Information, "en cours d'envoi"),
            (None, EtatDuMessage::PasParti) => Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti"),
            (None, EtatDuMessage::Arrive) => Pastille::de(socle::ecran::EtatDEcran::Fait, if soude { "arrivé" } else { "arrivé, en attente de réponse" }),
        };
        let dessous = match (&vu.garde.reponse, vu.etat, &vu.raison) {
            (Some(r), _, _) => Some(match vu.garde.repondu_le {
                Some(le) => format!("Réponse de l'éditeur, le {} : {}", le.dit(), r),
                None => format!("Réponse de l'éditeur : {}", r),
            }),
            (None, EtatDuMessage::PasParti, Some(raison)) => Some(raison.clone()),
            (None, EtatDuMessage::PasParti, None) => Some(String::from(if soude { "Il n'est pas parti." } else { "PuppetPaie le renverra de lui-même." })),
            (None, EtatDuMessage::EnCours | EtatDuMessage::Arrive, _) => None,
        };
        rangees.push(RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(texte), Some(vu.garde.quand.dit()), Some(pastille.mots.clone())]).en_etat(&pastille));
        if let Some(d) = dessous {
            rangees.push(RangeeRendue::de(SorteDeRangee::Detail, vec![Some(d), None, None]));
        }
    }
    if rangees.is_empty() {
        return None;
    }
    let colonnes = vec![ColonneRendue::de_texte("Message"), ColonneRendue::discrete("Le"), ColonneRendue::de_l_etat("Où il en est")];
    Some(TableauRendu::de(colonnes, rangees).intitule(VOS_MESSAGES.texte()))
}

/// Ce que rend `signalements` pour les autres messages : sa phrase, et leur tableau.
#[derive(Debug, Serialize)]
struct AutresMessages {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLaBoiteRendue, &'static str>,
}

impl Dite for AutresMessages {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `signalements` `autres` : les messages plus anciens que ceux que la boite montre d'abord (`MONTRES_D_ABORD`), seuls.
fn autres_signalements(boite: &problemes::BoiteDuPoste) -> R<AutresMessages> {
    let liste = problemes::signalements(boite)?;
    let anciens = &liste[crate::ecran::MONTRES_D_ABORD.min(liste.len())..];
    let tableaux = tableau_des_messages(anciens, compagnie::bridage::paquet_soude()).into_iter().collect();
    Ok(AutresMessages { phrase: socle::phrase!("Messages au développeur : {} plus anciens.", anciens.len()), ecran: EcranRendu { tableaux, ..EcranRendu::vide() } })
}

/// LE MERCI D'UN MESSAGE QU'ON VIENT D'ENVOYER, en tete de la boite : enregistre, il part seul ; deja enregistre (un
/// second clic), il ne part qu'une fois.
fn merci_du_message(deja: bool) -> crate::Encart {
    let suite = if compagnie::bridage::paquet_soude() { "Il part chez l'éditeur." } else { "Il part seul ; la réponse de l'éditeur viendra ici, dans « Vos messages »." };
    let phrase = if deja { format!("Ce message était déjà enregistré : il ne part qu'une fois. {}", suite) } else { suite.to_string() };
    crate::Encart::de(socle::ecran::EtatDEcran::Fait, "Merci, votre message est enregistré.", phrase)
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
