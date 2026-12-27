//! Les routes du filet et du canal de l'editeur :
//!
//! - `incident-navigateur` : ce qui casse dans la page (le journal des incidents ecrit, et c'est tout) ;
//! - `signalements`, `signalement-apercu`, `signalement-envoyer` (enregistre ; le message part juste apres,
//!   `faire_partir_les_messages`), `signalements-lus`, `signalement-supprimer` : « Un probleme, une idee ? » ;
//! - `diagnostic-etat`, `diagnostic-regler`, `incidents-oublier` : sous « Avancé » de la boite, ce qui part chez l'editeur
//!   (les incidents gardes, chacun tel qu'il part), la case qui coupe leur envoi, et leur effacement. Ce qui attend part
//!   seul : a l'ouverture (`gestes::ouverture`) et au moment ou c'est note.
//!
//! Le canal de l'editeur est `editeur.rs` ; jamais d'autre serveur que celui de la configuration.

use std::path::Path;

use droit::contexte::Contexte;

use serde::Serialize;

use compagnie::incidents::{self, Ligne, Nature, DEPOSE, EN_ATTENTE};
use compagnie::problemes::{self, CaptureDeLaPage, EtatDuMessage};
use crate::catalogue::{Acte, Affiche, Fiche};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::declaration::{charge, dit, ChampDuType, ChargeDuType, Legende};
use crate::ecran::{EcranRendu, EnregistrerLEcran, FilRendu, MessageDuFil, ReponseDuFil};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::CaseDeLaFiche;
use crate::SansCharge;
use socle::ecran::Pastille;
use socle::echec::{Classe, R};
use socle::forme::TexteDit;
use socle::paris::Moment;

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

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::SignalementApercu,
        geste: "Montrer, mot pour mot, ce qu'un message à l'éditeur emporterait.",
        charge: &ChargeMessage::CHARGE,
        exemple: r#"{"texte":"La phrase de la DSN est coupée.","ecran":"Engagements, novembre 2026","captures":[{"type":"image/png","donnees":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="}]}"#,
        rend: "rangs (ce qui part avec le message, mot pour mot, les octets des captures mis à part)",
        acte: Acte::Lit,
        phrase: 0,
        // Le lien « Ce qui part avec votre message » sous la case du message (`LectureDeLaCase`), qui la rend avec ce que
        // les cases de la boite disent.
        ecran: Ecran::Piece(Place::Signaler),
    },
    Fiche {
        route: Route::SignalementEnvoyer,
        geste: "Écrire à l'éditeur (un problème, une idée) ; urgent, un courriel en plus.",
        charge: &ChargeMessage::CHARGE,
        exemple: r#"{"texte":"La phrase de la DSN est coupée.","ecran":"Engagements, novembre 2026","captures":[{"type":"image/png","donnees":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="}]}"#,
        rend: "ce que rend signalements, la boîte vidée pour un message neuf, qui dit merci ; id, deja (vrai : il était déjà enregistré)",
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
        rend: "un écran : le message à écrire et ses captures, le geste qui l'envoie, puis vos messages, les plus \
            récents d'abord, chacun avec la réponse de l'éditeur ou où en est son départ (autres : les plus anciens)",
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Rendu(Place::Signaler),
    },
    Fiche {
        route: Route::SignalementsLus,
        geste: "Marquer lues les réponses de l'éditeur.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "lues (le nombre marqué)",
        acte: Acte::Ecrit,
        phrase: 0,
        // L'ecran de la boite l'appelle en se montrant (`en_se_montrant`).
        ecran: Ecran::Geste(Place::Signaler),
    },
    Fiche {
        route: Route::SignalementSupprimer,
        geste: "Supprimer un message envoyé à l'éditeur, chez lui comme ici.",
        charge: &ChargeDuMessage::CHARGE,
        exemple: r#"{"message":"20261102T101500-0a1b2c3d4e5f"}"#,
        rend: "phrase",
        acte: Acte::Ecrit,
        phrase: 0,
        // Le geste de chaque message de « Vos messages » (`fil_des_messages`).
        ecran: Ecran::Geste(Place::Signaler),
    },
    Fiche {
        route: Route::IncidentNavigateur,
        geste: "Noter ce qui a cassé dans la page.",
        charge: &CHARGE_INCIDENT_NAVIGATEUR,
        exemple: r#"{"genre":"TypeError","message":"exemple","canal":"erreur","ou_dans_la_page":"paie"}"#,
        rend: "note (vrai : noté), neuve (vrai : sur une ligne neuve, qui partira ; faux : compté sur sa ligne), empreinte",
        acte: Acte::Note,
        phrase: 0,
        // La page l'appelle d'elle-meme, quand quelque chose casse en elle (`js/tuyau.js`).
        ecran: Ecran::SansEcran,
    },
    Fiche {
        route: Route::DiagnosticEtat,
        geste: "Montrer les incidents gardés sur ce poste, chacun tel qu'il part chez l'éditeur.",
        charge: &ChargeCeQuiPart::CHARGE,
        exemple: r#"{}"#,
        rend: "un écran, ce qui part chez l'éditeur : couper ou rétablir l'envoi des incidents, les effacer, chaque \
            sorte gardée et, dépliée (empreinte), ce qui part mot pour mot ; le nombre de paies d'une année, le \
            numéro du poste et sa version",
        acte: Acte::Lit,
        phrase: 0,
        // Le rang « Ce qui part chez l'éditeur » de la boite (`signalements`) se deplie sur elle, sous « Avancé ».
        ecran: Ecran::DeplieAvance(Place::Signaler),
    },
    Fiche {
        route: Route::DiagnosticRegler,
        geste: "Couper l'envoi des incidents à l'éditeur, ou le rétablir.",
        charge: &ChargeRegler::CHARGE,
        exemple: r#"{"actif":true}"#,
        rend: "phrase",
        acte: Acte::Ecrit,
        phrase: 0,
        // Sa case, en tete de « Ce qui part chez l'éditeur » (`diagnostic-etat`), qui se coche ou se decoche.
        ecran: Ecran::Geste(Place::Signaler),
    },
    Fiche {
        route: Route::IncidentsOublier,
        geste: "Effacer les incidents gardés sur ce poste.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "retires (le nombre), phrase",
        acte: Acte::Ecrit,
        phrase: 0,
        // Le geste de « Ce qui part chez l'éditeur » (`diagnostic-etat`).
        ecran: Ecran::Geste(Place::Signaler),
    },
];
/// Une route de ce module, pour la compagnie de la porte, branchee sur l'enveloppe : ses messages vont a la boite du poste
/// (`problemes::boite_de`), avec ce qui part de la compagnie.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    route_de(&problemes::boite_de(&porte.ctx.racine), Some(porte.ctx), porte.route, charge)
}

/// UNE ROUTE DE CE MODULE, SANS COMPAGNIE (l'accueil, la ligne de commande sans `--racine`) : la boite du poste de
/// l'installation (`problemes::boite_du_poste`) ; aucune compagnie n'est lue, le message part sans ses renseignements.
/// Les reponses de l'editeur ne se relevent pas ici (une route qui lit ne fait que lire) : a l'ouverture d'une compagnie,
/// et au lancement de la fenetre (`relever_en_fond`) ; ses messages au poste, a l'ouverture d'une compagnie seulement.
pub(crate) fn route_sans_compagnie(o: &super::enveloppe::Options, nom: Route, charge: &Charge) -> R<Rendu> {
    let boite = problemes::boite_du_poste(&super::accueil::installation(o));
    std::fs::create_dir_all(boite.dossier()).map_err(|e| socle::echec::du_disque(boite.dossier(), &e))?;
    route_de(&boite, None, nom, charge)
}

/// LES REPONSES DE L'EDITEUR A LA BOITE DU POSTE de l'installation, relevees en fond au lancement de la fenetre, comme la
/// mise a jour se cherche (`compagnie::maj::chercher_en_fond`) : l'accueil n'ouvre aucune compagnie qui les releverait.
/// Aucune reponse ne se demande s'il n'en attend aucune ; un releve qui echoue se note au journal du moteur. Les messages
/// de l'editeur au poste ne se demandent pas ici : seulement a l'ouverture d'une compagnie, sous son interrupteur
/// (`problemes::relever_messages`), ce que son ecran « Ce qui part » dit (« À chaque ouverture »).
pub fn relever_en_fond() {
    let boite = problemes::boite_du_poste(&super::accueil::installation(&super::enveloppe::Options::sans_compagnie()));
    crate::en_fond(move || {
        if let Err(e) = crate::marche(|| problemes::relever_reponses(&boite)) {
            compagnie::diagnostic::noter_moteur(&format!("Réponses de l'éditeur, au lancement : {}", e));
        }
    });
}

// ------------------------------------------------------------------ les charges

/// Le libelle de la case qui coupe ou retablit l'envoi des incidents : celui du champ de sa charge, et du geste qui la coche.
const ENVOYER_LES_INCIDENTS: &str = "Envoyer les incidents à l'éditeur";
/// Le geste qui ecrit « non » quand le reglage de l'envoi ne se lit pas (`ce_qui_part`).
const NE_RIEN_ENVOYER: &str = "Ne rien envoyer";

charge! {
    /// La charge de `diagnostic-regler` : la case cochee, l'envoi des incidents ; decochee, rien ne part sans un clic.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeRegler {
        actif: bool = dit(ENVOYER_LES_INCIDENTS, "cochée : ce que PuppetPaie note quand il bute part chez l'éditeur ; décochée, rien ne part sans votre clic"),
    }
}

charge! {
    /// La charge de `diagnostic-etat` : rien, la liste des incidents gardes ; une empreinte, cet incident ouvert, tel
    /// qu'il part (avec `le`, l'instant d'un rejet, qui ne se regroupe pas) ; `autres`, les sortes d'incident plus
    /// anciennes que celles que la liste montre d'abord, seules.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeCeQuiPart {
        #[serde(skip_serializing_if = "Option::is_none")]
        empreinte: Option<incidents::CleDIncident> = dit("Incident", "l'empreinte d'un incident de la liste, que son rang donne : il s'ouvre, tel qu'il part"),
        #[serde(skip_serializing_if = "Option::is_none")]
        le: Option<Moment> = dit("Le", "l'instant d'un rejet de DPAE ou de DSN de la liste, que son rang donne avec son empreinte : ce rejet seul"),
        #[serde(skip_serializing_if = "Option::is_none")]
        autres: Option<bool> = dit("Les autres", "vrai : les incidents plus anciens que ceux que la liste montre d'abord, seuls"),
    }
}

/// CE QUE « CE QUI PART CHEZ L'EDITEUR » DONNE A SES ROUTES : la case qui coupe l'envoi (`diagnostic-regler`), l'effacement
/// (`incidents-oublier`), et ses propres lectures, un incident ouvert ou les autres (`diagnostic-etat`).
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDuCeQuiPart {
    Regler(ChargeRegler),
    Lire(ChargeCeQuiPart),
    Rien(SansCharge),
}

/// Ou l'on etait : l'ecran, ou ce que le LLM a tente.
const OU_L_ON_ETAIT: Legende = dit("Où l'on était", "où l'on était : l'écran, ou ce que tu as tenté (la route, la charge sans donnée personnelle, la réponse)");

charge! {
    /// La charge de `signalements` : ou l'on etait, que le message emportera (le geste qui l'envoie le redit) ; les
    /// messages montres d'abord (les plus recents), ou les autres, seuls.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeDeLaBoite {
        #[serde(skip_serializing_if = "Option::is_none")]
        ecran: Option<String> = OU_L_ON_ETAIT,
        #[serde(skip_serializing_if = "Option::is_none")]
        autres: Option<bool> = dit("Les autres", "vrai : les messages plus anciens que ceux que la boîte montre d'abord, seuls"),
    }
}

/// CE QUE LA BOITE DONNE A SES ROUTES : ou l'on etait, au geste qui envoie le message ; les autres messages, au rang qui
/// les deplie ; la liste de ce qui part chez l'editeur, au rang qui la deplie, sous « Avancé ».
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLaBoiteRendue {
    Envoi(OuLOnEtait),
    Autres(ChargeDeLaBoite),
    CeQuiPart(ChargeCeQuiPart),
    Message(ChargeDuMessage),
}

charge! {
    /// La charge de `signalement-supprimer` : le message, que son geste designe.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDuMessage {
        message: problemes::IdDeMessage = dit("Message", "l'identifiant du message, que son geste dans « Vos messages » donne"),
    }
}

charge! {
    /// La charge d'un message a l'editeur : son texte, ou l'on etait, ses captures.
    #[derive(Debug)]
    struct ChargeMessage {
        texte: TexteDit = dit("Ce qui ne va pas, ce qui vous manque", "le message, en mots").longue(),
        ecran: Option<String> = OU_L_ON_ETAIT,
        captures: Option<Vec<CaptureDeLaPage>> = dit("Captures d'écran", "les captures que la personne a montrées, chacune {type : image/png ou image/jpeg, donnees : l'image en base64} ; cinq au plus, de 1,5 Mo chacune au plus"),
        urgent: Option<bool> = dit("Urgent", "cochée : un courriel part aussi, tout de suite, de la boîte de la compagnie au développeur ; une compagnie réelle seulement"),
        confirme: Option<bool> = dit("Confirmé", "la réponse à la boîte du message urgent : vrai, il part en urgent, sous le mot de passe du logiciel ; \
            faux, en message normal"),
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

/// Ce que rend `incident-navigateur`. `note` : l'incident s'est note ; `neuve` : sur une ligne neuve, la seule qui ait
/// quelque chose a faire partir (`incidents::Notee`). La fenetre le relit en sa forme (`Reponse::lire`) pour savoir si
/// elle fait partir les incidents (`interface::api`).
#[derive(Debug, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncidentNote {
    phrase: Phrase,
    note: bool,
    pub neuve: bool,
    empreinte: Option<incidents::CleDIncident>,
}

/// Ce que rend `signalement-apercu` : sa phrase, et l'ecran qui se pose sous la case du message (`LectureDeLaCase`) :
/// ce qui part avec lui, mot pour mot (les octets des captures mis a part).
#[derive(Debug, Serialize)]
struct Message {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<SansCharge, &'static str>,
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

/// Ce que dit le bouton du bandeau des reponses non lues : leur compte, aucune phrase sans elles. Les messages de l'editeur
/// se montrent dans la boite de l'ouverture (`crate::messages`), pas ici.
fn reponses_dit(reponses: usize) -> Option<String> {
    (reponses > 0).then(|| socle::ecran::compte(reponses, "réponse", "réponses"))
}

/// Le bouton du bandeau (`BoutonDuFilet`), depuis la boite du poste.
pub(crate) fn bouton_du_filet(boite: &problemes::BoiteDuPoste) -> R<BoutonDuFilet> {
    let n = non_lues(&problemes::signalements(boite)?);
    Ok(BoutonDuFilet {
        phrase: socle::phrase!("Réponses non lues : {}.", n),
        titre: Place::Signaler.nom(),
        survol: "Écrire à l'éditeur : un problème, ce qui vous manque.",
        reponses_dit: reponses_dit(n),
    })
}

/// CE QUE REND `signalements` : la boite « Un problème, une idée ? » telle qu'on la voit et la saisit (son titre, la case
/// du message et celle des captures, le geste qui l'envoie, et « Vos messages », un rang chacun), les reponses non lues
/// (que le bouton du bandeau dit), et si un message part encore. `reduire` et `reprendre` : la boite rangee le temps de
/// prendre l'ecran qu'elle cachait, et la pastille qui la rouvre.
#[derive(Debug, Serialize)]
pub(crate) struct Signalements {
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
    phrase: Phrase,
    id: problemes::IdDeMessage,
    deja: bool,
    #[serde(flatten)]
    boite: Signalements,
}

impl Dite for Envoye {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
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


/// CE QUE REND `diagnostic-etat` : l'ecran « Ce qui part chez l'éditeur » (la liste des incidents gardes, ou un incident
/// ouvert, tel qu'il part), et sa phrase.
///
/// Ce qui part chez l'éditeur, que l'Avancé de « Un problème, une idée ? » déplie : `diagnostic-etat`) : la coche qui
/// envoie ou non les incidents (`ChargeRegler`), les incidents gardés par sorte (`SorteDIncident` : son empreinte, et
/// l'instant d'un rejet de DPAE ou de DSN, qui ne se regroupe pas ; son dernier, combien attendent), chacune ouverte
/// sur ce qui part d'elle, mot pour mot (`ChargeCeQuiPart`, son `empreinte` et son `le`), le geste qui les efface, le
/// nombre de paies de chaque année et le numéro du poste, tel qu'il part ; les charges des gestes de cet écran
/// (`ChargeDuCeQuiPart` ; `routes::filet::ChargeCeQuiPart` ; `routes::filet::ChargeRegler` ;
/// `routes::filet::ChargeDuCeQuiPart` ; `routes::filet::SorteDIncident`.
#[derive(Debug, Serialize)]
struct CeQuiPart {
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDuCeQuiPart, &'static str>,
}

macro_rules! dites {
    ($($t:ty),*) => {
        $(impl Dite for $t {
            fn phrase(&self) -> Option<&Phrase> {
                Some(&self.phrase)
            }
        })*
    };
}
dites!(Compte, Message, BoutonDuFilet);
impl Dite for CeQuiPart {}
impl Dite for Signalements {}

impl Dite for IncidentNote {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

// ------------------------------------------------------------------ les routes

/// `boite` : la boite du poste, ou vont les messages. `compagnie` : la racine de la compagnie de la route, dont le journal
/// des incidents se lit et d'ou part ce qui accompagne un message ; aucune sans compagnie, et tout se lit dans la boite.
fn route_de(boite: &problemes::BoiteDuPoste, ctx: Option<&Contexte>, nom: Route, charge: &Charge) -> R<Rendu> {
    let compagnie = ctx.map(|c| c.racine.as_path());
    let racine = match compagnie {
        Some(r) => r,
        None => boite.dossier(),
    };
    match nom {
        Route::Signalements => {
            let c: ChargeDeLaBoite = charge.lire()?;
            match c.autres {
                Some(true) => en_json(autres_signalements(boite)?),
                _ => en_json(signalements_route(boite, compagnie.is_none(), urgent_possible(ctx)?, c.ecran, None)?),
            }
        }
        Route::IncidentNavigateur => {
            // Ce que la page a vu (`incidents::RapportNavigateur`), que le journal des incidents met en forme.
            let notee = incidents::depuis_navigateur(racine, &charge.lire()?)?;
            en_json(IncidentNote {
                phrase: Phrase::fixe(match &notee {
                    Some(n) if n.neuve => "Incident noté.",
                    Some(_) => "Incident déjà noté : il se compte sur sa ligne.",
                    None => "Rien n'est noté.",
                }),
                note: notee.is_some(),
                neuve: notee.as_ref().is_some_and(|n| n.neuve),
                empreinte: notee.map(|n| n.ligne.empreinte),
            })
        }
        Route::DiagnosticEtat => {
            let c: ChargeCeQuiPart = charge.lire()?;
            en_json(match c.empreinte {
                Some(e) => incident_ouvert(racine, &(e, c.le))?,
                None => ce_qui_part(racine, c.autres == Some(true))?,
            })
        }
        // Couper ou rendre l'envoi des incidents a l'editeur : la case se coche ou se decoche.
        Route::DiagnosticRegler => {
            let c: ChargeRegler = charge.lire()?;
            incidents::regler_envoi(racine, c.actif)?;
            let phrase = if c.actif { Phrase::fixe("Les incidents partent de nouveau chez l'éditeur.") } else { Phrase::fixe("Les incidents ne partent plus chez l'éditeur.") };
            en_json(Compte { phrase, retires: None, lues: None })
        }
        Route::IncidentsOublier => {
            let SansCharge {} = charge.lire()?;
            en_json(match incidents::oublier(racine)? {
                Some(n) => Compte { phrase: socle::phrase!("{} de ce poste.", socle::ecran::compte(n, "incident effacé", "incidents effacés")), retires: Some(n), lues: None },
                None => Compte { phrase: Phrase::fixe("Le journal des incidents, qui ne se lisait pas, est effacé de ce poste."), retires: None, lues: None },
            })
        }
        Route::SignalementApercu => {
            let c: ChargeMessage = charge.lire()?;
            let apercu = problemes::apercu(boite, compagnie, &c.texte, c.ecran.as_deref(), c.captures())?;
            let phrase = socle::phrase!("Avec ce message partiraient chez l'éditeur {} et {}.", socle::ecran::compte(apercu.incidents, "incident", "incidents"), socle::ecran::compte(apercu.captures, "capture", "captures"));
            // Sans titre : le rang se pose sous le lien « Ce qui part avec votre message », qui le dit deja.
            let rang = crate::ecran::RangDeLEcran::dit(String::new(), mot_pour_mot(&apercu.corps));
            en_json(Message { phrase, ecran: EcranRendu { rangs: vec![rang], ..EcranRendu::vide() } })
        }
        Route::SignalementEnvoyer => {
            let c: ChargeMessage = charge.lire()?;
            let urgent = urgent_possible(ctx)?;
            // L'URGENT : la boite le fait confirmer d'abord (`confirmer_l_urgent`) ; confirme, le courriel part avant que le
            // message s'enregistre (refuse : rien n'est enregistre) ; « Ticket normal », le message part seul.
            let parti = match (c.urgent == Some(true), c.confirme, ctx) {
                (false, _, _) | (true, Some(false), _) => None,
                (true, _, Some(ctx)) if urgent => match c.confirme {
                    Some(true) => Some(envoyer_l_urgent(ctx, &c.texte, charge.mot_de_passe())?),
                    _ => return Err(confirmer_l_urgent(ctx)?),
                },
                (true, _, _) => return Err(socle::echec::erreur(Classe::Refuse, URGENT_IMPOSSIBLE)),
            };
            let e = problemes::envoyer(boite, compagnie, &c.texte, c.ecran.as_deref(), c.captures())?;
            let boite_vue = signalements_route(boite, compagnie.is_none(), urgent, c.ecran.clone(), Some(merci_du_message(e.deja)))?;
            let dit = if e.deja { "Ce message est déjà enregistré" } else { "Message enregistré pour l'éditeur" };
            let avec = match c.captures().len() {
                0 => String::from("sans capture"),
                1 => String::from("avec 1 capture"),
                n => format!("avec {n} captures"),
            };
            let phrase = match parti {
                Some(de) => socle::phrase!("{}, {} ; le courriel urgent est parti de {} au développeur.", dit, avec, de),
                None => socle::phrase!("{}, {}.", dit, avec),
            };
            en_json(Envoye { phrase, id: e.id, deja: e.deja, boite: boite_vue })
        }
        Route::SignalementsLus => {
            let SansCharge {} = charge.lire()?;
            let n = problemes::signalements_lus(boite)?;
            en_json(Compte { phrase: socle::phrase!("Réponses de l'éditeur marquées lues : {}.", n), retires: None, lues: Some(n) })
        }
        Route::SignalementSupprimer => {
            let c: ChargeDuMessage = charge.lire()?;
            let phrase = Phrase::fixe(match problemes::supprimer(boite, &c.message)? {
                problemes::Suppression::Partout => "Message supprimé.",
                problemes::Suppression::IciSeulement => "Message supprimé de cet ordinateur. S'il est encore chez l'éditeur, il s'y efface au bout de six mois.",
                problemes::Suppression::DejaFaite => "Ce message était déjà supprimé.",
            });
            en_json(Compte { phrase, retires: None, lues: None })
        }
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}


// ------------------------------------------------------------------ l'urgent

/// L'ADRESSE DU DEVELOPPEUR, ou part un message urgent (Léandre, 21/12/2026).
const ADRESSE_URGENTE: &str = "pupp.et.paie@gmail.com";
/// Le geste de l'urgent, tel que la demande du mot de passe le dit.
const GESTE_URGENT: &str = "envoyer de votre part un courriel urgent au développeur";
/// CE QUE DIT LA BOITE DE L'URGENT, avant qu'il parte (Léandre, 21/12/2026 : « On conscientise ») : la phrase du refus qui la porte.
const URGENT_DIT: &str = "Les mises à jour sortent souvent, et chaque message y est lu et traité. « Envoyer en urgent » envoie aussi, tout de suite, un courriel de votre boîte au développeur, à votre nom. Gardez-le pour ce qui vous bloque.";
/// Le refus de l'urgent sans boite courriel posee : il part de cette boite.
const URGENT_SANS_BOITE: &str = concat!("Un message urgent part de votre boîte courriel, qui n'est pas posée : posez-la dans ", droit::page!(MotsDePasse), ", ou décochez « Urgent ». Rien n'a été enregistré.");
/// Le refus de l'urgent la ou la boite ne l'offre pas.
const URGENT_IMPOSSIBLE: &str = "Un message urgent ne part que d'une compagnie réelle, ouverte dans le logiciel : décochez « Urgent ». Rien n'a été enregistré.";

/// L'URGENT S'OFFRE a une compagnie reelle dont les envois partent pour de bon : ni une fictive, ni la demo du navigateur
/// (son branchement est joue), ni la boite sans compagnie (l'accueil).
fn urgent_possible(ctx: Option<&Contexte>) -> R<bool> {
    let Some(ctx) = ctx else { return Ok(false) };
    Ok(matches!(compagnie::demo::branchement(&ctx.racine)?, envois::branchement::Branchement::Monde))
}

/// LA BOITE DE L'URGENT, que le refus porte (`ConfirmerLeGeste`) : ce que fait l'urgent, le mot de passe du logiciel
/// quand la compagnie le demande aux actes reels, « Envoyer en urgent » (la case `confirme` vraie) ou « Ticket normal »
/// (fausse). Rien n'est enregistre.
fn confirmer_l_urgent(ctx: &Contexte) -> R<socle::echec::Echec> {
    // Sans boite courriel, l'urgent ne partirait pas : le refus le dit avant la boite et le mot de passe.
    if !compagnie::boite::disponible(&ctx.racine)? {
        return Ok(socle::echec::erreur(Classe::BoiteAbsente, URGENT_SANS_BOITE));
    }
    let demande = crate::coffre::demande_d_un_acte(&ctx.racine, GESTE_URGENT)?;
    let confirmer = crate::ecran::ConfirmerLeGeste {
        titre: "Message urgent".into(),
        encarts: vec![crate::Encart::de(socle::ecran::EtatDEcran::Information, "", URGENT_DIT)],
        jour: None,
        non: "Ticket normal".into(),
        oui: "Envoyer en urgent".into(),
        cle: crate::declaration::cle!(ChargeMessage, confirme).into(),
        valeur: Vec::new(),
        mot_de_passe: demande.map(|_| "Mot de passe du logiciel".into()),
        non_refait: true,
    };
    let a_part = crate::enveloppe::APart { confirmer: Some(confirmer), ..Default::default() };
    Ok(a_part.refus(socle::echec::erreur(Classe::Refuse, URGENT_DIT)))
}

/// LE COURRIEL URGENT : de la boite de la compagnie au developpeur, sous le mot de passe du logiciel (un acte reel :
/// `verifier_preuve`), le message tel qu'on l'a ecrit, a son nom. Rend l'adresse d'ou il est parti.
fn envoyer_l_urgent(ctx: &Contexte, texte: &TexteDit, mot_de_passe: Option<&socle::secret::Secret>) -> R<String> {
    let mut client = crate::documents::client_courriel(ctx)?;
    compagnie::preuve::verifier_preuve(ctx, Some(&compagnie::preuve::Preuve::du_mot_de_passe(mot_de_passe.cloned())), &crate::coffre::demande(&ctx.racine, GESTE_URGENT)?)?;
    let expediteur = client.compte().to_lowercase();
    // La compagnie se nomme quand sa fiche dit son nom ; l'adresse d'ou il part la dit toujours.
    let nom = match ctx.entreprise.nommee() {
        Some(n) => format!(" ({n})"),
        None => String::new(),
    };
    let message = envois::envoi::Message {
        pour: (),
        nom: String::from("PuppetPaie"),
        destinataire: ADRESSE_URGENTE.to_string(),
        sujet: format!("PuppetPaie, urgent : {}{}", expediteur, nom),
        corps: format!("Message urgent de {}{}, écrit dans PuppetPaie :\n\n{}\n", expediteur, nom, texte),
        pieces: Vec::new(),
        html: None,
    };
    envois::envoi::envoyer(&[message], &expediteur, client.as_mut(), None, None)?;
    Ok(expediteur)
}
/// Le nom d'une sorte d'incident, tel que « Ce qui part chez l'éditeur » le dit en titre de son rang.
fn quoi_dit(quoi: Nature) -> &'static str {
    match quoi {
        Nature::Logiciel => "Plantage",
        Nature::Refus => "Geste refusé",
        Nature::Dpae => "DPAE rejetée",
        Nature::Dsn => "DSN rejetée",
    }
}

/// Les mots du libelle de « Ce qui part chez l'éditeur », de sa case et de son geste.
const CE_QUI_PART: Affiche = Affiche::new("Ce qui part chez l'éditeur");
const EFFACER: Affiche = Affiche::new("Effacer les incidents");
/// Le lien sous la case du message, qui montre ce qui part avec lui (`signalement-apercu`).
const CE_QUI_PART_AVEC: Affiche = Affiche::new("Ce qui part avec votre message");

/// UNE SORTE D'INCIDENT GARDEE (une empreinte ; un rejet de declaration, qui ne se regroupe pas, a la sienne avec son
/// instant) : sa nature, ou, combien de fois, le dernier, ce qui est parti et ce qui attend.
struct SorteDIncident {
    cle: (incidents::CleDIncident, Option<Moment>),
    quoi: Nature,
    ou: String,
    combien: u64,
    en_attente: u64,
    derniere: Moment,
    parti_le: Option<Moment>,
}

/// LA SORTE D'UN INCIDENT : son empreinte ; un rejet de DPAE ou de DSN, qui ne se regroupe pas (`Nature::se_regroupe`),
/// son empreinte et son instant.
fn cle_de_sorte(l: &Ligne) -> (incidents::CleDIncident, Option<Moment>) {
    (l.empreinte.clone(), (!l.quoi.se_regroupe()).then_some(l.quand))
}

/// LES SORTES D'INCIDENT GARDEES SUR CE POSTE (`lignes`, le journal des incidents), les plus recentes d'abord : un
/// incident revu (`fois`) compte autant de fois qu'il a eu lieu.
fn sortes_d_incident(lignes: &[Ligne]) -> Vec<SorteDIncident> {
    let mut sortes: Vec<SorteDIncident> = Vec::new();
    for l in lignes {
        let cle = cle_de_sorte(l);
        let i = match sortes.iter().position(|s| s.cle == cle) {
            Some(i) => i,
            None => {
                sortes.push(SorteDIncident { cle, quoi: l.quoi, ou: l.ou.clone(), combien: 0, en_attente: 0, derniere: l.derniere, parti_le: None });
                sortes.len() - 1
            }
        };
        // Ce que le poste a compte : ce qui est parti (`fois`), et ce qui a ete revu depuis (`depuis_le_depart`).
        let s = &mut sortes[i];
        match &l.depuis_le_depart {
            Some(d) => {
                s.combien += l.fois + d.fois;
                s.derniere = d.derniere.max(l.derniere);
            }
            None => {
                s.combien += l.fois;
                s.derniere = l.derniere;
            }
        }
        if l.envoi.etat == DEPOSE {
            if let Some(q) = l.envoi.quand {
                s.parti_le = Some(q);
            }
        } else if l.envoi.etat == EN_ATTENTE {
            s.en_attente += l.fois;
        }
    }
    sortes.sort_by(|a, b| b.derniere.cmp(&a.derniere));
    sortes
}

/// LE RANG D'UNE SORTE D'INCIDENT : sa nature et ou (ou son jour), combien de fois et le dernier, sa pastille ; il se
/// deplie sur ce qui part de lui, mot pour mot (`incident_ouvert`).
fn rang_d_une_sorte(s: SorteDIncident, envoi: bool) -> crate::ecran::RangDeLEcran<ChargeDuCeQuiPart> {
    let pastille = match s.parti_le {
        _ if s.en_attente > 0 && !envoi => Pastille::de(socle::ecran::EtatDEcran::Information, "ne part pas"),
        _ if s.en_attente > 0 => Pastille::de(socle::ecran::EtatDEcran::Information, &format!("{} en attente", s.en_attente)),
        Some(le) => Pastille::de(socle::ecran::EtatDEcran::Fait, &format!("parti le {}", le.dit())),
        None => Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti"),
    };
    // Le titre dit ce que c'est, en mots de la personne : sa sorte, et la place de l'ecran ou il est arrive, ou son jour.
    // Le resume (« TypeError: … ») est ce qui part : il se lit mot pour mot quand on ouvre le rang (`incident_ouvert`).
    let titre = match place_de(&s.ou) {
        Some(p) => format!("{} · {}", quoi_dit(s.quoi), p),
        None => {
            // Le jour de la sorte (un plantage se range par jour), sinon celui de son dernier.
            let jour = match s.cle.1 {
                Some(le) => le,
                None => s.derniere,
            };
            format!("{} le {}", quoi_dit(s.quoi), jour.jour_de_paris().jj_mm_aaaa())
        }
    };
    let dit = vec![format!("{} fois, le dernier le {}", s.combien, s.derniere.dit())];
    let charge = ChargeDuCeQuiPart::Lire(ChargeCeQuiPart { empreinte: Some(s.cle.0), le: s.cle.1, autres: None });
    crate::ecran::RangDeLEcran { pastille: Some(pastille), ..crate::ecran::RangDeLEcran::qui_deplie(titre, dit, Route::DiagnosticEtat, charge) }
}

/// OU UN INCIDENT EST ARRIVE, DIT A LA PERSONNE : `ou` porte le nom d'une route (`depot-apercu`) ou un fichier de la page
/// et sa ligne (`montrer.js:10`) ; seule se dit la place de l'ecran ou la route se voit (sa fiche, `Fiche::ecran`).
fn place_de(ou: &str) -> Option<&'static str> {
    let route = Route::lire(ou)?;
    crate::catalogue::catalogue().into_iter().find(|f| f.route == route)?.ecran.place().map(Place::nom)
}

/// CE QUI SE LIT, OU LA PHRASE QUI DIT QUEL FICHIER NE SE LIT PAS (`Classe::Abime`) : regarder n'est jamais refuse
/// (AGENTS, « Le logiciel est doux ») ; la ligne qui en a besoin le dit, en nommant le fichier. Une panne du disque, elle,
/// remonte.
fn si_lisible<T>(r: R<T>) -> R<Result<T, String>> {
    match r {
        Ok(t) => Ok(Ok(t)),
        Err(e) if e.classe == Some(socle::echec::Classe::Abime) => Ok(Err(e.phrase)),
        Err(e) => Err(e),
    }
}

/// `diagnostic-etat`, LA LISTE : « Ce qui part chez l'éditeur ». En tete, la case qui coupe ou retablit l'envoi des
/// incidents, et le geste qui les efface ; puis une sorte d'incident par rang, les plus recentes d'abord, une poignee
/// (« Voir les autres » se deplie sur le reste : `autres`, ces sortes seules) ; puis le nombre de paies de chaque annee
/// partie et le numero du poste, exactement tels qu'ils partent. Ce qui part d'un incident, mot pour mot, se lit quand on
/// l'ouvre (AGENTS, « On ne charge que ce qu'on ouvre ») : l'utilisateur lit ce qui quitte son poste. La configuration
/// du signalement se lit une fois (`incidents::lire_config`) : l'envoi, les annees parties, le numero et le signal de vie
/// en viennent tous.
fn ce_qui_part(racine: &Path, autres: bool) -> R<CeQuiPart> {
    // Le journal abime ne ferme pas l'ecran : il le dit, et rien d'autre ne manque.
    let (lignes, journal_illisible) = match si_lisible(incidents::lire(racine))? {
        Ok(l) => (l, None),
        Err(phrase) => (Vec::new(), Some(phrase)),
    };
    let sortes = sortes_d_incident(&lignes);
    let n = sortes.len();
    let d_abord = crate::ecran::MONTRES_D_ABORD.min(n);
    // La configuration abimee ne ferme pas l'ecran. Une case illisible (`ConfigDiagnostic::illisibles`) ne touche
    // qu'elle : un envoi illisible (`reglage` vide) ne part pas, et se dit « ne se lit pas », jamais « coupé ».
    let config = si_lisible(incidents::lire_config(racine))?;
    let reglage = config.as_ref().ok().and_then(incidents::ConfigDiagnostic::envoi_lu);
    let envoi = reglage == Some(true);
    if autres {
        let rangs = sortes.into_iter().skip(d_abord).map(|s| rang_d_une_sorte(s, envoi)).collect::<Vec<_>>();
        return Ok(CeQuiPart { ecran: EcranRendu { rangs, ..EcranRendu::vide() } });
    }
    let mut encarts = Vec::new();
    if journal_illisible.is_some() {
        encarts.push(crate::Encart::de(
            socle::ecran::EtatDEcran::Information,
            "Le journal des incidents ne se lit pas.",
            "Rien ne s'y note tant qu'il n'est pas effacé : « Effacer les incidents » le remet à neuf.",
        ));
    } else if lignes.is_empty() {
        encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::Fait, "Rien à signaler.", "Aucun incident n'est gardé sur ce poste."));
    }
    // LA CASE DE L'ENVOI, cochee ou non, quand son reglage se lit. Quand il ne se lit pas, ni oui ni non : deux gestes,
    // « Envoyer les incidents » et « Ne rien envoyer », chacun ecrit sa valeur (`incidents::regler_envoi`). Le fichier
    // entier illisible, rien ne se montre pour lui : le reecrire perdrait l'identite du poste, qui y est aussi ; l'encart
    // nomme le fichier.
    let regler = |actif: bool, libelle: &'static str| crate::imprevus::GesteDeRoute::de(Route::DiagnosticRegler, ChargeDuCeQuiPart::Regler(ChargeRegler { actif }), Affiche::new(libelle));
    let mut gestes = Vec::new();
    match (&config, reglage) {
        (Ok(_), Some(e)) => gestes.push(regler(!e, ENVOYER_LES_INCIDENTS).en_coche(e)),
        (Ok(_), None) => {
            gestes.push(regler(true, ENVOYER_LES_INCIDENTS));
            gestes.push(regler(false, NE_RIEN_ENVOYER));
            encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::Information, "Le réglage de l'envoi ne se lit pas.", "Rien ne part chez l'éditeur tant qu'il n'est pas réécrit."));
        }
        (Err(p), _) => encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::Information, "L'envoi ne se lit pas.", format!("{} Rien ne part chez l'éditeur.", p))),
    }
    // EFFACER, aussi quand le journal ne se lit pas : c'est le journal des incidents du poste, et tant qu'il ne se lit
    // pas, aucun incident ne s'y note (`incidents::oublier` l'efface tel quel).
    if !lignes.is_empty() || journal_illisible.is_some() {
        gestes.push(
            crate::imprevus::GesteDeRoute::de(Route::IncidentsOublier, ChargeDuCeQuiPart::Rien(SansCharge {}), EFFACER)
                .disant(vec!["Effacer de ce poste les incidents gardés ? Ceux qui ne sont pas encore partis ne partiront pas.".to_string()]),
        );
    }
    let suite = (n > d_abord).then(|| crate::ecran::RangDeLEcran::les_autres(n - d_abord, Route::DiagnosticEtat, ChargeDuCeQuiPart::Lire(ChargeCeQuiPart { empreinte: None, le: None, autres: Some(true) })));
    let mut rangs: Vec<_> = sortes.into_iter().take(d_abord).map(|s| rang_d_une_sorte(s, envoi)).collect();
    // LE NOMBRE DE PAIES DE CHAQUE ANNEE PARTIE, exactement tel qu'il a quitte le poste ; ce n'est pas un incident.
    let paies_illisibles = |phrase: String| crate::ecran::RangDeLEcran::dit("Le nombre de paies de chaque année".to_string(), vec![phrase]);
    match config.as_ref().map(compagnie::nombre_de_paies::annees_parties) {
        Ok(Some(annees)) => {
            for a in annees {
                let pastille = match a.parti_le {
                    Some(q) => Pastille::de(socle::ecran::EtatDEcran::Fait, &format!("parti le {}", q.dit())),
                    None => Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti"),
                };
                let mut dit = vec!["Une fois par an : le nombre de paies faites.".to_string()];
                dit.extend(mot_pour_mot(&a.contenu));
                rangs.push(crate::ecran::RangDeLEcran { pastille: Some(pastille), ..crate::ecran::RangDeLEcran::dit(format!("{} : {} {}", a.annee, a.paies, if a.paies > 1 { "paies faites" } else { "paie faite" }), dit) });
            }
        }
        Ok(None) => rangs.push(paies_illisibles(compagnie::nombre_de_paies::ANNEES_ILLISIBLES.to_string())),
        Err(p) => rangs.push(paies_illisibles(p.clone())),
    }
    // LE NUMERO DU POSTE, chaque jour d'ouverture (`signal_de_vie::ce_qui_part`), tel qu'il part.
    let numero = match &config {
        Ok(c) if c.poste_illisible() => "Le numéro de ce poste ne se lit pas dans sa configuration.".to_string(),
        Ok(c) => match si_lisible(incidents::numero_du_poste(racine, c))? {
            Ok(Some(n)) => n.to_string(),
            Ok(None) => "Ce poste n'a pas encore de numéro.".to_string(),
            Err(p) => p,
        },
        Err(p) => p.clone(),
    };
    let mut dit = vec![numero];
    dit.push(match si_lisible(compagnie::signal_de_vie::ce_qui_part(racine, reglage))? {
        Ok(s) => s.to_string(),
        Err(p) => format!("Ce qui part chaque jour d'ouverture ne se lit pas : {}", p),
    });
    // LA DEMANDE DES MESSAGES DE L'EDITEUR (`problemes::relever_messages`), et ce qui part pour elle, selon le meme
    // empechement que le signal de vie : ce qui ne se lit pas pour elle, la ligne du signal de vie vient de le dire.
    if let Ok(Some(s)) = si_lisible(problemes::ce_qui_part_pour_les_messages(racine, reglage))? {
        dit.push(s);
    }
    rangs.push(crate::ecran::RangDeLEcran::dit("Le numéro de ce poste".to_string(), dit));
    Ok(CeQuiPart {
        ecran: EcranRendu { encarts, gestes, rangs, suite: suite.into_iter().collect(), ..EcranRendu::vide() },
    })
}

/// `diagnostic-etat`, UNE SORTE OUVERTE (`empreinte`, et `le` pour un rejet : `cle_de_sorte`) : chaque incident de cette
/// sorte, les plus recents en dernier, un rang chacun, avec EXACTEMENT ce qui part de lui (`incidents::pour_l_editeur`),
/// mot pour mot.
fn incident_ouvert(racine: &Path, sorte: &(incidents::CleDIncident, Option<Moment>)) -> R<CeQuiPart> {
    // Le journal abime ne ferme pas l'ecran : la sorte ouverte le dit.
    let siens: Vec<Ligne> = match si_lisible(incidents::lire(racine))? {
        Ok(lignes) => lignes.into_iter().filter(|l| cle_de_sorte(l) == *sorte).collect(),
        Err(p) => return Ok(CeQuiPart { ecran: EcranRendu { rangs: vec![crate::ecran::RangDeLEcran::dit(p, Vec::new())], ..EcranRendu::vide() } }),
    };
    if siens.is_empty() {
        let rang = crate::ecran::RangDeLEcran::dit("Aucun incident de cette sorte n'est gardé sur ce poste.".to_string(), Vec::new());
        return Ok(CeQuiPart { ecran: EcranRendu { rangs: vec![rang], ..EcranRendu::vide() } });
    }
    // Chaque ligne, exactement ce qui part (ou est parti) d'elle ; puis, a part, ce que le poste a compte depuis son depart
    // (`Ligne::depuis_le_depart`), qui ne part pas.
    let mut rangs = Vec::new();
    for l in &siens {
        let pastille = if l.envoi.etat == DEPOSE { Pastille::de(socle::ecran::EtatDEcran::Fait, "parti") } else { Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti") };
        rangs.push(crate::ecran::RangDeLEcran { pastille: Some(pastille), ..crate::ecran::RangDeLEcran::dit(format!("Le {}", l.quand.dit()), mot_pour_mot(&incidents::pour_l_editeur(racine, l))) });
        if let Some(d) = &l.depuis_le_depart {
            rangs.push(crate::ecran::RangDeLEcran::dit(
                "Revu depuis son départ".to_string(),
                vec![format!("{} fois, la dernière le {} : cela reste sur ce poste, l'éditeur a reçu l'incident tel qu'il est au-dessus.", d.fois, d.derniere.dit())],
            ));
        }
    }
    Ok(CeQuiPart { ecran: EcranRendu { rangs, ..EcranRendu::vide() } })
}

/// CE QUI PART, MOT POUR MOT : le texte meme qui part chez l'editeur, une ligne par ligne.
fn mot_pour_mot<T: Serialize>(t: &T) -> Vec<String> {
    socle::ecriture::json_indente(t, 2).lines().map(str::to_string).collect()
}

/// Les cles des cases de la boite, celles de la charge de `signalement-envoyer` (`ChargeMessage`).
const ENVOYER: Affiche = Affiche::new("Envoyer");
const VOS_MESSAGES: Affiche = Affiche::new("Vos messages");
const SUPPRIMER: Affiche = Affiche::new("Supprimer");
/// Le libelle d'une reponse dans le fil, et la pastille d'une reponse pas encore lue.
const REPONSE_DE_L_EDITEUR: &str = "Réponse de l'éditeur";
const NOUVELLE: &str = "Nouvelle";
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
        None => Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La charge du message n'a pas de champ « {} »."), nom))),
    }
}

/// La route `signalements` : la boite « Un problème, une idée ? », les messages faits depuis ce poste (la boite `boite`)
/// et leurs reponses. `sans_compagnie` : lue sans compagnie, rien d'une compagnie ne partirait avec un message. `ou` : ou
/// l'on etait, que le message emportera. `merci` : ce que la boite dit en tete, juste apres un envoi.
pub(crate) fn signalements_route(boite: &problemes::BoiteDuPoste, sans_compagnie: bool, urgent: bool, ou: Option<String>, merci: Option<crate::Encart>) -> R<Signalements> {
    let liste = problemes::signalements(boite)?;
    // Le navigateur (la démo en ligne, la page des droits) ne garde rien d'une ouverture à l'autre, et rien ne repasse de
    // lui-même (pas de veille) : il ne promet ni réponse ni renvoi.
    let en_ligne = compagnie::demo::dans_le_navigateur();
    // Les reponses de l'editeur que la boite n'a pas encore montrees.
    let non_lues = non_lues(&liste);
    let en_cours = liste.iter().any(|s| matches!(s.etat, EtatDuMessage::EnCours));
    let n = liste.len();
    // VOS MESSAGES, une poignee ; les autres se deplient dessous, lus quand on l'ouvre.
    let d_abord = crate::ecran::MONTRES_D_ABORD.min(n);
    let fil = fil_des_messages(&liste[..d_abord], en_ligne);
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
    // Ce qui part avec le message se dit dans l'aide de sa case, et se lit mot pour mot sous elle, par la route qui le
    // montre (`signalement-apercu`, avec ce que les cases disent). Rien dans le navigateur (la démo en ligne, la page des
    // droits) : la page de confidentialité du site le dit (Léandre, 27/11/2026 : « si les gens décident d'envoyer un
    // message ils envoient un message »).
    let voir = || -> R<crate::fiches::LectureDeLaCase> {
        Ok(crate::fiches::LectureDeLaCase { libelle: CE_QUI_PART_AVEC.texte(), route: Route::SignalementApercu, charge: crate::enveloppe::Charge::de_forme(&OuLOnEtait { ecran: ou.clone() })? })
    };
    let texte = if en_ligne {
        texte
    } else if sans_compagnie {
        texte.aidant("Part aussi ce qui aide à trouver la panne, sans NIR, IBAN, courriel ni téléphone ; les noms y restent. À lire ci-dessous.").faisant_lire(voir()?)
    } else {
        texte.aidant("Part aussi ce qui aide à trouver la panne, sans le nom de la compagnie ni ceux des salariés : à lire ci-dessous.").faisant_lire(voir()?)
    };
    let cases = vec![
        texte,
        case_du_message(crate::declaration::cle!(ChargeMessage, captures))?
            .aidant(format!("{} au plus : collez-les (Ctrl+V), choisissez des images ou capturez l'écran.", problemes::CAPTURES_MAX))
            .limitee(captures),
    ];
    let mut cases = cases;
    // « URGENT » : une compagnie reelle seulement (`urgent_possible`) ; « Envoyer » le fait confirmer (`confirmer_l_urgent`).
    if urgent {
        cases.push(case_du_message(crate::declaration::cle!(ChargeMessage, urgent))?);
    }
    // « Urgent » dit comment « Envoyer » part, et se montre avec lui (Léandre, 21/12/2026).
    let envoyer = EnregistrerLEcran::a_plat(Route::SignalementEnvoyer, ChargeDeLaBoiteRendue::Envoi(OuLOnEtait { ecran: ou }), ENVOYER);
    let envoyer = if urgent { envoyer.que_precise(crate::declaration::cle!(ChargeMessage, urgent)) } else { envoyer };
    let reponses_dit = reponses_dit(non_lues);
    Ok(Signalements {
        titre: Place::Signaler.nom(),
        ecran: EcranRendu {
            // LE CHRONO DES PROBLEMES REGLES, sous le merci : ce que le dernier releve a rendu (`problemes::chrono`).
            encarts: merci.into_iter().chain(problemes::chrono(boite).as_ref().and_then(chrono_dit)).collect(),
            cases,
            fil,
            suite: suite.into_iter().collect(),
            // SOUS « AVANCÉ » (sa lecture est avancee : `diagnostic-etat`), ce qui part chez l'editeur, lu quand on l'ouvre.
            rangs: vec![crate::ecran::RangDeLEcran::qui_deplie(
                CE_QUI_PART.texte().to_string(),
                vec!["Ce que PuppetPaie note quand il bute, tel qu'il part chez l'éditeur.".to_string()],
                Route::DiagnosticEtat,
                ChargeDeLaBoiteRendue::CeQuiPart(ChargeCeQuiPart { empreinte: None, le: None, autres: None }),
            )],
            enregistrer: Some(envoyer),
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

/// LE CHRONO EN MOTS (Léandre, 21/12/2026 : du message envoyé à la mise à jour publiée qui le règle, les problèmes réglés
/// seuls, en moyenne) : aucun sous cinq problemes (`dixiemes_de_jour` vide). Un jour et plus, au dixième ; moins,
/// « moins d'un jour ».
fn chrono_dit(d: &compagnie::editeur::ChronoDesProblemes) -> Option<crate::Encart> {
    let dixiemes = d.dixiemes_de_jour?;
    let duree = if dixiemes < 10 {
        "moins d'un jour".to_string()
    } else {
        let ecrit = match dixiemes % 10 {
            0 => (dixiemes / 10).to_string(),
            d => format!("{},{}", dixiemes / 10, d),
        };
        format!("{} {}", ecrit, if dixiemes < 20 { "jour" } else { "jours" })
    };
    Some(crate::Encart::de(
        etat_du_delai(dixiemes),
        format!("Les tickets réglés ces {} derniers jours l'ont été en {} en moyenne.", d.periode, duree),
        format!("{} tickets, du message envoyé à la mise à jour qui le règle.", d.regles),
    ))
}

/// LA COULEUR DU DELAI (Léandre, 27/12/2026), `dixiemes` de jour en moyenne : bleu sous trois jours, vert jusqu'à la
/// semaine, orange au-delà, rouge au-delà du mois (trente jours).
fn etat_du_delai(dixiemes: u32) -> socle::ecran::EtatDEcran {
    use socle::ecran::EtatDEcran;
    match dixiemes {
        0..30 => EtatDEcran::Remarquable,
        30..=70 => EtatDEcran::Fait,
        71..=300 => EtatDEcran::EnRetard,
        301.. => EtatDEcran::Refuse,
    }
}

/// « VOS MESSAGES » (`liste`), LE FIL (`FilRendu`) : chaque message sa question (son texte et son jour : qui l'a ecrit,
/// c'est toujours la compagnie, la boite ne le redit pas), puis la reponse de l'editeur et son jour, « Nouvelle » tant
/// qu'elle n'est pas lue ; sans reponse, ou en est le message (pas encore de reponse, il part, ce qui l'a arrete). Aucun
/// message : aucun fil. Chacun se supprime, chez l'editeur comme ici, sauf pendant qu'il part. `en_ligne` : le navigateur,
/// qui ne promet ni reponse ni renvoi. Les messages que l'editeur ecrit de lui-meme se montrent dans la boite de l'ouverture (`crate::messages`).
fn fil_des_messages(liste: &[problemes::SignalementVu], en_ligne: bool) -> Option<FilRendu<ChargeDeLaBoiteRendue>> {
    let attente = |t: &str| ReponseDuFil::Attente { texte: t.to_string() };
    // Un message qui part n'a pas encore son numero : rien a en faire avant qu'il soit arrive, ou arrete.
    let supprimer = |vu: &problemes::SignalementVu| {
        let dit = match vu.etat {
            EtatDuMessage::EnCours => return None,
            EtatDuMessage::Arrive => "Le message, ses captures et sa réponse s'effacent chez l'éditeur et sur cet ordinateur.",
            EtatDuMessage::PasParti => "Ce message ne partira pas, et s'efface de cet ordinateur.",
        };
        let charge = ChargeDeLaBoiteRendue::Message(ChargeDuMessage { message: vu.garde.id.clone() });
        Some(crate::imprevus::GesteDeRoute::de(Route::SignalementSupprimer, charge, SUPPRIMER).disant(vec![dit.to_string()]))
    };
    let messages: Vec<MessageDuFil<ChargeDeLaBoiteRendue>> = liste
        .iter()
        .map(|vu| {
            let reponse = match (&vu.garde.reponse, vu.etat, &vu.raison) {
                (Some(r), _, _) => ReponseDuFil::Reponse {
                    qui: REPONSE_DE_L_EDITEUR,
                    texte: r.to_string(),
                    le: vu.garde.repondu_le.map(|q| q.dit()),
                    nouvelle: (vu.garde.lu != Some(true)).then(|| Pastille::de(socle::ecran::EtatDEcran::Information, NOUVELLE)),
                },
                (None, EtatDuMessage::Arrive, _) if en_ligne => attente("Il est arrivé chez l'éditeur."),
                (None, EtatDuMessage::Arrive, _) => attente("Pas encore de réponse."),
                (None, EtatDuMessage::EnCours, _) => attente("Pas encore de réponse : il part."),
                (None, EtatDuMessage::PasParti, Some(raison)) if en_ligne => attente(raison),
                (None, EtatDuMessage::PasParti, Some(raison)) => attente(&format!("Pas encore parti : {}", raison)),
                (None, EtatDuMessage::PasParti, None) if en_ligne => attente("Il n'est pas parti."),
                (None, EtatDuMessage::PasParti, None) => attente("Pas encore parti."),
            };
            MessageDuFil { question: vu.garde.texte.clone(), le: vu.garde.quand.dit(), reponse, gestes: supprimer(vu).into_iter().collect() }
        })
        .collect();
    (!messages.is_empty()).then(|| FilRendu { intitule: VOS_MESSAGES.texte(), messages })
}

/// Ce que rend `signalements` pour les autres messages : sa phrase, et leur fil.
#[derive(Debug, Serialize)]
struct AutresMessages {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLaBoiteRendue, &'static str>,
}

impl Dite for AutresMessages {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// `signalements` `autres` : les messages plus anciens que ceux que la boite montre d'abord (`MONTRES_D_ABORD`), seuls.
fn autres_signalements(boite: &problemes::BoiteDuPoste) -> R<AutresMessages> {
    let liste = problemes::signalements(boite)?;
    let anciens = &liste[crate::ecran::MONTRES_D_ABORD.min(liste.len())..];
    let fil = fil_des_messages(anciens, compagnie::demo::dans_le_navigateur());
    Ok(AutresMessages { phrase: socle::phrase!("Messages à l'éditeur : {} plus anciens.", anciens.len()), ecran: EcranRendu { fil, ..EcranRendu::vide() } })
}

/// LE MERCI D'UN MESSAGE QU'ON VIENT D'ENVOYER, en tete de la boite : enregistre, il part seul ; deja enregistre (un
/// second clic), il ne part qu'une fois.
fn merci_du_message(deja: bool) -> crate::Encart {
    let suite = "Il part chez l'éditeur.";
    let phrase = if deja { format!("Ce message était déjà enregistré : il ne part qu'une fois. {}", suite) } else { suite.to_string() };
    crate::Encart::de(socle::ecran::EtatDEcran::Fait, "Merci, votre message est enregistré.", phrase)
}


/// LES GESTES APRES LESQUELS CE QUI ATTEND PART (`faire_partir_les_messages`) : un message ecrit, et un message supprime,
/// qui tenait l'envoi le temps du serveur (`problemes::supprimer`).
pub fn les_messages_partent_apres(nom: Route) -> bool {
    matches!(nom, Route::SignalementEnvoyer | Route::SignalementSupprimer)
}

/// LES MESSAGES A L'EDITEUR PARTENT, juste apres que `signalement-envoyer` les a enregistres (la fenetre le fait en
/// fond, la ligne de commande en attend la fin) : ceux de la boite de la compagnie que nomme `o`, ou, sans compagnie,
/// ceux de la boite du poste. Ce qui ne part pas garde sa ligne et part a l'ouverture suivante ; la panne se note au
/// journal du moteur. Ranger ce qui est parti est une marche.
pub fn faire_partir_les_messages(o: &super::enveloppe::Options) {
    let boite = if crate::service::compagnie_nommee(o) { problemes::boite_de(&crate::service::racine_de(o)) } else { problemes::boite_du_poste(&super::accueil::installation(o)) };
    if let Some(e) = crate::marche(|| problemes::partir(&boite)).erreur {
        compagnie::diagnostic::noter_moteur(&format!("Les messages à l'éditeur ne partent pas : {}", e));
    }
}

/// FAIT PARTIR LES INCIDENTS QUI ATTENDENT, juste apres qu'un incident s'est note pendant la seance (un refus de route,
/// une erreur de la page : `interface::api`), si l'envoi est coche (`incidents::envoyer` le regarde). Aller au reseau
/// n'ecrit rien et se fait hors de toute marche ; ranger ce qui est parti en est une, que `incidents::envoyer` prend
/// lui-meme. Une panne se note au journal du moteur, et ce qui attend garde sa ligne.
pub fn faire_partir_les_incidents(racine: &Path) {
    if let Some(e) = incidents::envoyer(racine).erreur {
        compagnie::diagnostic::noter_moteur(&format!("Les incidents ne partent pas chez l'éditeur : {}", e));
    }
}
