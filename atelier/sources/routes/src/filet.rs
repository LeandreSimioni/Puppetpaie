//! Les routes du filet et du canal de l'editeur :
//!
//! - `incident-navigateur` : ce qui casse dans la page (le journal des incidents ecrit, et c'est tout) ;
//! - `signalements`, `signalement-apercu`, `signalement-envoyer` (enregistre ; le message part juste apres,
//!   `faire_partir_les_messages`), `signalements-lus` : « Un probleme, une idee ? » ;
//! - `diagnostic-etat`, `diagnostic-regler`, `incidents-oublier` : sous « Avancé » de la boite, ce qui part chez l'editeur
//!   (les incidents gardes, chacun tel qu'il part), la case qui coupe leur envoi, et leur effacement. Ce qui attend part
//!   seul : a l'ouverture (`gestes::ouverture`) et au moment ou c'est note.
//!
//! Le canal de l'editeur est `editeur.rs` ; jamais d'autre serveur que celui de la configuration.

use std::path::Path;

use serde::Serialize;

use compagnie::incidents::{self, Ligne, Nature, DEPOSE, EN_ATTENTE};
use compagnie::problemes::{self, CaptureDeLaPage, EtatDuMessage};
use crate::catalogue::{Acte, Affiche, Fiche, FORME, OPERATION};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::declaration::{charge, dit, ChampDuType, ChargeDuType, Legende};
use crate::ecran::{EcranRendu, EnregistrerLEcran, FilRendu, MessageDuFil, ReponseDuFil};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::CaseDeLaFiche;
use crate::SansCharge;
use socle::ecran::Pastille;
use socle::echec::R;
use socle::forme::{PhraseMasquee, TexteDit};
use socle::masque::DetailMasque;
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
        rend: "phrase (combien d'incidents et de captures partiraient), rangs (ce qui part avec le message, mot pour mot, les octets des captures mis à part)",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        // Le lien « Ce qui part avec votre message » sous la case du message (`LectureDeLaCase`), qui la rend avec ce que
        // les cases de la boite disent.
        ecran: Ecran::Piece(Place::Signaler),
    },
    Fiche {
        route: Route::SignalementEnvoyer,
        geste: "Écrire à l'éditeur (un problème, une idée) ; le message part seul.",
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
        rend: "titre, les cases du message et des captures, le geste qui l'envoie (sa charge porte ecran), le fil de vos messages, les plus récents d'abord, une poignée (chacun sa question et son jour, et sous elle la réponse de l'éditeur, son jour et « Nouvelle » tant qu'elle n'est pas lue, ou où en est son départ), et s'il y en a d'autres, le rang « Voir les autres » qui se déplie sur eux (autres : ces messages seuls), en_se_montrant (signalements-lus, quand des réponses ne sont pas lues), reponses_dit, en_cours",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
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
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        // L'ecran de la boite l'appelle en se montrant (`en_se_montrant`).
        ecran: Ecran::Geste(Place::Signaler),
    },
    Fiche {
        route: Route::IncidentNavigateur,
        geste: "Noter ce qui a cassé dans la page.",
        charge: &CHARGE_INCIDENT_NAVIGATEUR,
        exemple: r#"{"genre":"TypeError","message":"exemple","canal":"erreur","ou_dans_la_page":"paie"}"#,
        rend: "note (vrai : noté), neuve (vrai : sur une ligne neuve, qui partira ; faux : compté sur sa ligne), empreinte",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        // La page l'appelle d'elle-meme, quand quelque chose casse en elle (`js/tuyau.js`).
        ecran: Ecran::SansEcran,
    },
    Fiche {
        route: Route::DiagnosticEtat,
        geste: "Montrer les incidents gardés sur ce poste, chacun tel qu'il part chez l'éditeur.",
        charge: &ChargeCeQuiPart::CHARGE,
        exemple: r#"{}"#,
        rend: "l'écran « Ce qui part chez l'éditeur » : la case qui coupe ou rétablit l'envoi des incidents (diagnostic-regler), le geste qui les efface (incidents-oublier), un rang par sorte d'incident gardée, les plus récentes d'abord, une poignée (« Voir les autres » se déplie sur le reste : autres), chacun se dépliant sur ce qui part de lui (empreinte : un rang par incident, ce qui part, mot pour mot) ; le nombre de paies d'une année et le numéro du poste, tels qu'ils partent",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        // Le rang « Ce qui part chez l'éditeur » de la boite (`signalements`) se deplie sur elle, sous « Avancé ».
        ecran: Ecran::PieceAvancee(Place::Signaler),
    },
    Fiche {
        route: Route::DiagnosticRegler,
        geste: "Couper l'envoi des incidents à l'éditeur, ou le rétablir.",
        charge: &ChargeRegler::CHARGE,
        exemple: r#"{"actif":true}"#,
        rend: "phrase",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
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
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 0,
        // Le geste de « Ce qui part chez l'éditeur » (`diagnostic-etat`).
        ecran: Ecran::Geste(Place::Signaler),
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
            compagnie::diagnostic::noter_moteur(PhraseMasquee::mots("Réponses de l'éditeur, au lancement : ").puis(e.phrase.masquee()));
        }
    });
}

// ------------------------------------------------------------------ les charges

/// Le libelle de la case qui coupe ou retablit l'envoi des incidents : celui du champ de sa charge, et du geste qui la coche.
const ENVOYER_LES_INCIDENTS: &str = "Envoyer les incidents à l'éditeur";
/// Le geste qui ecrit « non » quand le reglage de l'envoi ne se lit pas (`ce_qui_part`).
const NE_RIEN_ENVOYER: &str = "Ne rien envoyer";

charge! {
    /// La charge de `diagnostic-regler` : la case cochee, l'envoi des incidents ; decochee, rien ne part plus.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeRegler {
        actif: bool = dit(ENVOYER_LES_INCIDENTS, "cochée : ce que PuppetPaie note quand il bute part chez l'éditeur ; décochée, rien ne part"),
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
const OU_L_ON_ETAIT: Legende = dit("Où l'on était", "où l'on était (l'écran, ou ce que le LLM a tenté : la route, la charge sans donnée personnelle, la réponse)");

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
}

charge! {
    /// La charge d'un message a l'editeur : son texte, ou l'on etait, ses captures.
    #[derive(Debug)]
    struct ChargeMessage {
        texte: TexteDit = dit("Ce qui ne va pas, ce qui vous manque", "le message, en mots").longue(),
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

/// Ce que dit le bouton du bandeau des reponses non lues : leur compte, aucune phrase sans elles.
fn reponses_dit(non_lues: usize) -> Option<String> {
    (non_lues > 0).then(|| socle::ecran::compte(non_lues, "réponse", "réponses"))
}

/// Le bouton du bandeau (`BoutonDuFilet`), depuis la boite du poste.
pub(crate) fn bouton_du_filet(boite: &problemes::BoiteDuPoste) -> R<BoutonDuFilet> {
    let n = non_lues(&problemes::signalements(boite)?);
    Ok(BoutonDuFilet { phrase: socle::phrase!("Réponses non lues : {}.", n), titre: Place::Signaler.nom(), survol: "Écrire à l'éditeur : un problème, ce qui vous manque.", reponses_dit: reponses_dit(n) })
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


/// CE QUE REND `diagnostic-etat` : l'ecran « Ce qui part chez l'éditeur » (la liste des incidents gardes, ou un incident
/// ouvert, tel qu'il part), et sa phrase.
#[derive(Debug, Serialize)]
struct CeQuiPart {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDuCeQuiPart, &'static str>,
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
dites!(Compte, Message, Signalements, BoutonDuFilet, CeQuiPart);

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
                Some(n) => Compte { phrase: socle::phrase!("{} incident(s) effacé(s) de ce poste.", n), retires: Some(n), lues: None },
                None => Compte { phrase: Phrase::fixe("Le journal des incidents, qui ne se lisait pas, est effacé de ce poste."), retires: None, lues: None },
            })
        }
        Route::SignalementApercu => {
            let c: ChargeMessage = charge.lire()?;
            let apercu = problemes::apercu(boite, compagnie, &c.texte, c.ecran.as_deref(), c.captures())?;
            let phrase = socle::phrase!("Avec ce message partiraient chez l'éditeur {} incident(s) et {} capture(s).", apercu.incidents, apercu.captures);
            // Sans titre : le rang se pose sous le lien « Ce qui part avec votre message », qui le dit deja.
            let rang = crate::ecran::RangDeLEcran::dit(String::new(), mot_pour_mot(&apercu.corps));
            en_json(Message { phrase, ecran: EcranRendu { rangs: vec![rang], ..EcranRendu::vide() } })
        }
        Route::SignalementEnvoyer => {
            let c: ChargeMessage = charge.lire()?;
            let e = problemes::envoyer(boite, compagnie, &c.texte, c.ecran.as_deref(), c.captures())?;
            let mut boite_vue = signalements_route(boite, compagnie.is_none(), c.ecran.clone(), Some(merci_du_message(e.deja)))?;
            let dit = if e.deja { "Ce message est déjà enregistré" } else { "Message enregistré pour l'éditeur" };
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
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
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
fn rang_d_une_sorte(s: SorteDIncident, envoi: bool) -> crate::ecran::RangDeLEcran<ChargeDuCeQuiPart, SansCharge, SansCharge> {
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
        Err(e) if e.classe == Some(socle::echec::Classe::Abime) => Ok(Err(e.phrase.dite())),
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
        return Ok(CeQuiPart { phrase: socle::phrase!("Incidents gardés sur ce poste : {} sorte(s) plus ancienne(s).", rangs.len()), ecran: EcranRendu { rangs, ..EcranRendu::vide() } });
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
    let regler = |actif: bool, libelle: &'static str| crate::imprevus::GesteDeRoute::avec_cases(Route::DiagnosticRegler, ChargeDuCeQuiPart::Regler(ChargeRegler { actif }), Affiche::new(libelle), Vec::new(), SansCharge {}, SansCharge {});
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
            crate::imprevus::GesteDeRoute::avec_cases(Route::IncidentsOublier, ChargeDuCeQuiPart::Rien(SansCharge {}), EFFACER, Vec::new(), SansCharge {}, SansCharge {})
                .disant(vec!["Effacer de ce poste les incidents gardés ? Ceux qui ne sont pas encore partis ne partiront pas.".to_string()]),
        );
    }
    let en_attente: u64 = sortes.iter().map(|s| s.en_attente).sum();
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
                rangs.push(crate::ecran::RangDeLEcran { pastille: Some(pastille), ..crate::ecran::RangDeLEcran::dit(format!("{} : {} paie(s) faite(s)", a.annee, a.paies), dit) });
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
    rangs.push(crate::ecran::RangDeLEcran::dit("Le numéro de ce poste".to_string(), dit));
    Ok(CeQuiPart {
        phrase: socle::phrase!(
            "Envoi des incidents à l'éditeur : {} ; incidents gardés : {}, en attente : {}.",
            match reglage {
                Some(true) => "oui",
                Some(false) => "non",
                None => "ne se lit pas",
            },
            match &journal_illisible {
                Some(_) => "le journal ne se lit pas".to_string(),
                None => lignes.len().to_string(),
            },
            en_attente
        ),
        ecran: EcranRendu { encarts, gestes, rangs, suite, ..EcranRendu::vide() },
    })
}

/// `diagnostic-etat`, UNE SORTE OUVERTE (`empreinte`, et `le` pour un rejet : `cle_de_sorte`) : chaque incident de cette
/// sorte, les plus recents en dernier, un rang chacun, avec EXACTEMENT ce qui part de lui (`incidents::pour_l_editeur`),
/// mot pour mot.
fn incident_ouvert(racine: &Path, sorte: &(incidents::CleDIncident, Option<Moment>)) -> R<CeQuiPart> {
    // Le journal abime ne ferme pas l'ecran : la sorte ouverte le dit.
    let siens: Vec<Ligne> = match si_lisible(incidents::lire(racine))? {
        Ok(lignes) => lignes.into_iter().filter(|l| cle_de_sorte(l) == *sorte).collect(),
        Err(p) => return Ok(CeQuiPart { phrase: socle::phrase!("{}", p), ecran: EcranRendu::vide() }),
    };
    let phrase = match siens.len() {
        0 => Phrase::fixe("Aucun incident de cette sorte n'est gardé sur ce poste."),
        n => socle::phrase!("{} incident(s) de cette sorte, tels qu'ils partent.", n),
    };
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
    Ok(CeQuiPart { phrase, ecran: EcranRendu { rangs, ..EcranRendu::vide() } })
}

/// CE QUI PART, MOT POUR MOT : le texte meme qui part chez l'editeur, une ligne par ligne.
fn mot_pour_mot<T: Serialize>(t: &T) -> Vec<String> {
    socle::ecriture::json_indente(t, 2).lines().map(str::to_string).collect()
}

/// Les cles des cases de la boite, celles de la charge de `signalement-envoyer` (`ChargeMessage`).
const ENVOYER: Affiche = Affiche::new("Envoyer");
const VOS_MESSAGES: Affiche = Affiche::new("Vos messages");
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
        None => Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::cite!("Défaut du logiciel : la charge du message n'a pas de champ « {} ».", nom))),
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
    let fil = fil_des_messages(&liste[..d_abord], soude);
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
    // Ce qui part avec le message se dit dans le « i » de sa case, et se lit mot pour mot sous elle, par la route qui le
    // montre (`signalement-apercu`, avec ce que les cases disent). Rien dans le paquet soudé (la démo, la page des droits) :
    // la page de confidentialité du site le dit (Léandre, 27/11/2026 : « si les gens décident d'envoyer un message ils
    // envoient un message »).
    let voir = || -> R<crate::fiches::LectureDeLaCase> {
        Ok(crate::fiches::LectureDeLaCase { libelle: CE_QUI_PART_AVEC.texte(), route: Route::SignalementApercu, charge: crate::enveloppe::Charge::de_forme(&OuLOnEtait { ecran: ou.clone() })? })
    };
    let texte = if soude {
        texte
    } else if sans_compagnie {
        texte.informant(String::from("Pour qu'on trouve la panne sans vous redemander, partent avec votre message : cet ordinateur (système, version, mémoire, disque, écran), tout ce que vous et PuppetPaie avez fait ces 3 dernières minutes, et les derniers dysfonctionnements notés. Les NIR, IBAN, courriels et téléphones y sont remplacés par leur forme ; noms, montants, dates et codes restent tels quels.")).faisant_lire(voir()?)
    } else {
        texte.informant(String::from("Pour qu'on trouve la panne sans vous redemander, partent avec votre message : cet ordinateur (système, version, mémoire, disque, écran), tout ce que vous et PuppetPaie avez fait ces 3 dernières minutes, et les derniers dysfonctionnements notés. Les noms, NIR, adresses, IBAN, naissances, courriels et téléphones de vos salariés y sont remplacés par leur forme (« salarié n°2 ») et la compagnie n'est pas nommée ; montants, dates et codes restent tels quels.")).faisant_lire(voir()?)
    };
    let cases = vec![
        texte,
        case_du_message(crate::declaration::cle!(ChargeMessage, captures))?
            .informant(format!("{} au plus : collez-les (Ctrl+V), choisissez des images ou capturez l'écran.", problemes::CAPTURES_MAX))
            .limitee(captures),
    ];
    let reponses_dit = reponses_dit(non_lues);
    Ok(Signalements {
        phrase: socle::phrase!("Messages à l'éditeur : {} ; réponses non lues : {}.", n, non_lues),
        titre: Place::Signaler.nom(),
        ecran: EcranRendu {
            encarts: merci.into_iter().collect(),
            cases,
            fil,
            suite,
            // SOUS « AVANCÉ » (sa lecture est avancee : `diagnostic-etat`), ce qui part chez l'editeur, lu quand on l'ouvre.
            rangs: vec![crate::ecran::RangDeLEcran::qui_deplie(
                CE_QUI_PART.texte().to_string(),
                vec!["Ce que PuppetPaie note quand il bute, tel qu'il part chez l'éditeur.".to_string()],
                Route::DiagnosticEtat,
                ChargeDeLaBoiteRendue::CeQuiPart(ChargeCeQuiPart { empreinte: None, le: None, autres: None }),
            )],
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

/// « VOS MESSAGES » (`liste`), LE FIL (`FilRendu`) : chaque message sa question (son texte et son jour : qui l'a ecrit,
/// c'est toujours la compagnie, la boite ne le redit pas), puis la reponse de l'editeur et son jour, « Nouvelle » tant
/// qu'elle n'est pas lue ; sans reponse, ou en est le message (pas encore de reponse, il part, ce qui l'a arrete). Aucun
/// message : aucun fil. `soude` : le paquet soude, qui ne promet ni reponse ni renvoi.
fn fil_des_messages(liste: &[problemes::SignalementVu], soude: bool) -> Option<FilRendu> {
    let attente = |t: &str| ReponseDuFil::Attente { texte: t.to_string() };
    let messages: Vec<MessageDuFil> = liste
        .iter()
        .map(|vu| {
            let question = match (&vu.garde.ticket, vu.garde.ticket_numero) {
                (_, Some(t)) => format!("{} (ticket n° {})", vu.garde.texte, t),
                (Some(_), None) => format!("{} (ticket)", vu.garde.texte),
                (None, None) => vu.garde.texte.clone(),
            };
            let reponse = match (&vu.garde.reponse, vu.etat, &vu.raison) {
                (Some(r), _, _) => ReponseDuFil::Reponse {
                    qui: REPONSE_DE_L_EDITEUR,
                    texte: r.to_string(),
                    le: vu.garde.repondu_le.map(|q| q.dit()),
                    nouvelle: (vu.garde.lu != Some(true)).then(|| Pastille::de(socle::ecran::EtatDEcran::Information, NOUVELLE)),
                },
                (None, EtatDuMessage::Arrive, _) if soude => attente("Il est arrivé chez l'éditeur."),
                (None, EtatDuMessage::Arrive, _) => attente("Pas encore de réponse."),
                (None, EtatDuMessage::EnCours, _) => attente("Pas encore de réponse : il part."),
                (None, EtatDuMessage::PasParti, Some(raison)) if soude => attente(raison),
                (None, EtatDuMessage::PasParti, Some(raison)) => attente(&format!("Pas encore parti : {}", raison)),
                (None, EtatDuMessage::PasParti, None) if soude => attente("Il n'est pas parti."),
                (None, EtatDuMessage::PasParti, None) => attente("Pas encore parti."),
            };
            MessageDuFil { question, le: vu.garde.quand.dit(), reponse }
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
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `signalements` `autres` : les messages plus anciens que ceux que la boite montre d'abord (`MONTRES_D_ABORD`), seuls.
fn autres_signalements(boite: &problemes::BoiteDuPoste) -> R<AutresMessages> {
    let liste = problemes::signalements(boite)?;
    let anciens = &liste[crate::ecran::MONTRES_D_ABORD.min(liste.len())..];
    let fil = fil_des_messages(anciens, compagnie::bridage::paquet_soude());
    Ok(AutresMessages { phrase: socle::phrase!("Messages à l'éditeur : {} plus anciens.", anciens.len()), ecran: EcranRendu { fil, ..EcranRendu::vide() } })
}

/// LE MERCI D'UN MESSAGE QU'ON VIENT D'ENVOYER, en tete de la boite : enregistre, il part seul ; deja enregistre (un
/// second clic), il ne part qu'une fois.
fn merci_du_message(deja: bool) -> crate::Encart {
    let suite = "Il part chez l'éditeur.";
    let phrase = if deja { format!("Ce message était déjà enregistré : il ne part qu'une fois. {}", suite) } else { suite.to_string() };
    crate::Encart::de(socle::ecran::EtatDEcran::Fait, "Merci, votre message est enregistré.", phrase)
}


/// LES MESSAGES A L'EDITEUR PARTENT, juste apres que `signalement-envoyer` les a enregistres (la fenetre le fait en
/// fond, la ligne de commande en attend la fin) : ceux de la boite de la compagnie que nomme `o`, ou, sans compagnie,
/// ceux de la boite du poste. Ce qui ne part pas garde sa ligne et part a l'ouverture suivante ; la panne se note au
/// journal du moteur. Ranger ce qui est parti est une marche.
pub fn faire_partir_les_messages(o: &super::enveloppe::Options) {
    let boite = if crate::service::compagnie_nommee(o) { problemes::boite_de(&crate::service::racine_de(o)) } else { problemes::boite_du_poste(&super::accueil::installation(o)) };
    if let Some(e) = crate::marche(|| problemes::partir(&boite)).erreur {
        compagnie::diagnostic::noter_moteur(PhraseMasquee::mots("Les messages à l'éditeur ne partent pas : ").puis(e));
    }
}

/// FAIT PARTIR LES INCIDENTS QUI ATTENDENT, juste apres qu'un incident s'est note pendant la seance (un refus de route,
/// une erreur de la page : `interface::api`), si l'envoi est coche (`incidents::envoyer` le regarde). Aller au reseau
/// n'ecrit rien et se fait hors de toute marche ; ranger ce qui est parti en est une, que `incidents::envoyer` prend
/// lui-meme. Une panne se note au journal du moteur, et ce qui attend garde sa ligne.
pub fn faire_partir_les_incidents(racine: &Path) {
    if let Some(e) = incidents::envoyer(racine).erreur {
        compagnie::diagnostic::noter_moteur(PhraseMasquee::mots("Les incidents ne partent pas chez l'éditeur : ").puis(e));
    }
}

/// LES REFUS QU'UNE ROUTE NOTE AU JOURNAL DES INCIDENTS, selon qui l'a demandee.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefusANoter {
    /// Ceux de la page (`interface::api::repondre`) : tout refus, sauf ceux qui ne sont pas des defauts du logiciel
    /// (`PAS_DES_INCIDENTS`).
    DeLaPage,
    /// Ceux d'une route qu'aucune page ne regarde (la veille, le fond) ou que la ligne de commande demande (`moteur
    /// route`, servie ici ou relayee par la fenetre) : ses pannes seulement (`incidents::nature_de` : `LOGICIEL`),
    /// qu'aucun autre chemin ne porterait a l'editeur ; un refus d'usage se lit dans la reponse. Ni une panne de passage
    /// (`envois::suites::classe_de_passage`), ni un tiers qui ne dit rien du logiciel
    /// (`socle::echec::PanneDUnTiers::dit_quelque_chose_du_logiciel` : injoignable, ou en panne de son service) : la
    /// releve ne les note pas non plus.
    Pannes,
}

/// Les refus qui ne sont pas des defauts du logiciel : une saisie en cours, un mot de passe mal tape, un mois sans
/// paie, et ceux que la page traite elle-meme (une fiche refusee, un depot deja fait...). On ne les compte pas en
/// incidents. Une valeur a saisir de nouveau est deja chez l'editeur, une fois par case (`routes::non_lus`).
const PAS_DES_INCIDENTS: [socle::echec::Classe; 8] = [
    socle::echec::Classe::ValeurARedire,
    socle::echec::Classe::SaisieIncomplete,
    socle::echec::Classe::PreuveInsuffisante,
    socle::echec::Classe::AucunDocument,
    socle::echec::Classe::FicheRefusee,
    socle::echec::Classe::DsnDejaDeposee,
    socle::echec::Classe::RepetitionManquante,
    socle::echec::Classe::ModificationNonDeclarable,
];

impl RefusANoter {
    /// LES REFUS QUE NOTE LA MAIN `main` DU GESTE (`journal_des_gestes::Main::du_geste`) : la personne dans la fenetre, et
    /// l'agent qui y clique (l'ecran partage : la page fait son geste, et voit ses refus comme les siens), ceux de la
    /// page ; la ligne de commande, ses pannes. La main decide, pas le chemin : `moteur route` relaye par la fenetre
    /// ouverte note ce qu'il noterait fenetre fermee.
    pub fn de_la_main(main: crate::journal_des_gestes::Main) -> RefusANoter {
        match main {
            crate::journal_des_gestes::Main::Fenetre | crate::journal_des_gestes::Main::EcranPartage => RefusANoter::DeLaPage,
            crate::journal_des_gestes::Main::LigneDeCommande => RefusANoter::Pannes,
        }
    }

    /// Le refus `r` se note-t-il ?
    fn note(self, r: &crate::enveloppe::Refus) -> bool {
        match self {
            RefusANoter::DeLaPage => !r.classe.is_some_and(|c| PAS_DES_INCIDENTS.contains(&c)),
            RefusANoter::Pannes => {
                let muette = r.tiers.as_ref().is_some_and(|p| !p.dit_quelque_chose_du_logiciel());
                incidents::nature_de(r.classe) == incidents::LOGICIEL && !envois::suites::classe_de_passage(r.classe) && !muette
            }
        }
    }
}

/// CE QUE PORTE L'INCIDENT DU REFUS D'UNE ROUTE, de quoi la rejouer, a cote de sa charge deja masquee
/// (`incidents::Note::charge`) : sa duree, l'etat du mois qu'elle touche (ou pourquoi il ne se lit pas), ce que le refus
/// portait a part, et pourquoi la charge ne part pas quand elle ne s'est pas masquee.
#[derive(Serialize)]
struct RefusDUneRoute<'a> {
    route: Route,
    #[serde(skip_serializing_if = "Option::is_none")]
    charge_non_masquee: Option<PhraseMasquee>,
    duree_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    mois: Option<compagnie::diagnostic::EtatDuMois>,
    #[serde(skip_serializing_if = "Option::is_none")]
    etat_illisible: Option<PhraseMasquee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refus: Option<&'a DetailMasque>,
}

/// LE REFUS QU'UNE ROUTE A RENDU (`reponse`), AU JOURNAL DES INCIDENTS de la compagnie `racine`, s'il est de ceux que
/// `quels` note : la route, de quoi la rejouer (`RefusDUneRoute`), la trace depuis `debut_ms` (le debut de la route,
/// `diagnostic::trace_du_refus`) ; le fil et la machine s'y ajoutent dans `incidents::noter`. Le seul chemin du refus
/// d'une route vers l'editeur, que la main soit la page, la veille ou un programme. Noter ecrit dans la compagnie : une
/// marche. Rend la ligne notee (`Notee::neuve` : elle a a partir), rien si le refus ne se note pas.
pub fn noter_le_refus(racine: &Path, route: Route, charge: &Charge, reponse: &crate::enveloppe::Reponse, duree: std::time::Duration, debut_ms: u64, quels: RefusANoter) -> R<Option<incidents::Notee>> {
    let Some(r) = reponse.refus() else { return Ok(None) };
    // Une erreur de la page note son propre incident (la route `incident-navigateur`).
    if route == Route::IncidentNavigateur || !quels.note(r) {
        return Ok(None);
    }
    // UNE CHARGE QUI NE SE MASQUE PAS (la table des fiches ne dit pas une case) ne part pas, et l'incident part quand
    // meme, avec la panne du masque : comme au fil (`moteur::interface::api`).
    let (notee, charge_non_masquee) = match reponse.charge_notee() {
        Some(Ok(n)) => (Some(n.clone()), None),
        Some(Err(e)) => (None, Some(e.phrase.masquee())),
        None => (None, None),
    };
    // LE MOIS DONT L'ETAT SE NOTE : celui de la paie que le refus vise (`engagement::etats::PaieARecalculer`, qu'il porte a
    // part : le mois entier, ou la paie d'un contrat), quel que soit celui de la charge : c'est elle qui refuse ; sans elle, celui
    // de la charge.
    let vise = r.a_part.as_ref().and_then(|a| a.paie.as_ref()).map(|p| p.mois());
    let mois_note = match vise {
        Some(m) => Ok(Some(m)),
        None => charge.mois(),
    };
    let (mois, etat_illisible) = match mois_note {
        Ok(Some(m)) => match compagnie::diagnostic::etat_du_mois(racine, m) {
            Ok(etat) => (Some(etat), None),
            Err(e) => (None, Some(e.en_lignes_masquees())),
        },
        Ok(None) => (None, None),
        Err(e) => (None, Some(e.en_lignes_masquees())),
    };
    // Ce qui part a l'editeur : la phrase et ce qui est a part, ce qui a ete tape dans une case masque (`Refus::pour_l_editeur`).
    let (phrase, a_part) = r.pour_l_editeur();
    let detail = RefusDUneRoute { route, charge_non_masquee, duree_ms: duree.as_millis() as u64, mois, etat_illisible, refus: a_part.as_ref() };
    let detail = DetailMasque::de(&detail);
    crate::marche(|| incidents::depuis_exception(racine, r.classe, phrase, None, route.nom(), detail, notee.as_ref(), r.ne.as_ref(), Some(debut_ms)))
}
