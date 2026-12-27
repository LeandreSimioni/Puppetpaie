//! Le bouton « Un probleme, une idee ? » : l'apercu de ce qui partira, l'envoi chez
//! l'editeur, la boite des signalements faits depuis ce poste, la releve des
//! reponses de l'editeur et leur lecture ; et les messages que l'editeur ecrit au poste (`relever_messages`,
//! `MessageDeLEditeur`), gardes dans la meme boite, montres par la boite de l'ouverture d'une compagnie
//! (`routes::messages`) et notes lus un par un (`message_lu`).
//!
//! Ce qui part (`Corps`, la forme que le serveur lit, `retourner` de `infra/filet/`) : le texte (caviarde, mis en forme
//! par `diagnostic`), la version, l'ecran, la machine (en entier, `diagnostic::machine`), le fil des trois minutes
//! d'avant (`diagnostic::fil`), les dix derniers incidents (chemin du dossier et adresses retires) et cinq captures
//! PNG ou JPEG au plus.
//!
//! UNE SEULE BOITE, CELLE DU POSTE (Leandre, 03/12/2026 : « que les messages un problème une idée soit lié au poste pas
//! a la cie ») : le dossier `.accueil` de l'installation (`boite_du_poste`), ou que le message s'ecrive -- une compagnie,
//! l'accueil, la ligne de commande. Son `journal/signalements.json` garde ce que ce poste a signale (`Signalement`), du
//! plus ancien au plus recent, chacun avec le dossier de la compagnie d'ou il est parti ; la page le lit du plus recent au
//! plus ancien. Elle part et releve sous l'identite de son dossier. Ce qu'une compagnie gardait dans sa propre boite
//! (`SIGNALEMENTS` sous sa racine) y entre une fois, a son ouverture (`reprendre_l_ancienne_boite`).
//!
//! L'ENVOI SE FAIT EN FOND : « Envoyer » enregistre le
//! message (`envoyer` : sa ligne `en-attente` dans la boite, son corps exact dans
//! `journal/signalements/<id>.json`) et rend la main ; `partir` le fait partir,
//! lance aussitot par l'interface et relance par la veille tant qu'il attend --
//! le modele des incidents (`en-attente`, `depose`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::diagnostic::{Ecriture, Machine};
use crate::editeur::{NumeroDeRetour, Retour};
use crate::incidents::{self, Canal, EtatEnvoi, PourLEditeur, DEPOSE, EN_ATTENTE};
use crate::installation::DossierRattache;
use disque::ecriture::ecrire_json;
use socle::echec::{erreur, Classe, R};
use socle::grandeurs::Octets;
use socle::paris::Moment;
use disque::verrou::Verrou;

pub const TEXTE_MAX: usize = 5000;
/// 1,5 Mo decodes.
pub const CAPTURE_MAX: Octets = Octets::en_ko(1536);
pub const CAPTURES_MAX: usize = 5;
const INCIDENTS_JOINTS: usize = 10;
/// « Un probleme, une idee ? », sous la racine de la boite du poste ; sous celle d'une compagnie, la boite qu'elle
/// gardait avant que la boite soit celle du poste, et que son ouverture reprend (`reprendre_l_ancienne_boite`).
pub const SIGNALEMENTS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("journal/signalements.json");
/// Le dossier de la boite du poste dans l'installation : le nom `.accueil` qu'il a deja dans les installations posees.
const BOITE_DU_POSTE: &str = ".accueil";

/// LA BOITE DU POSTE d'une installation : le dossier `.accueil` de l'installation, ou vivent ses messages, leurs corps qui
/// attendent, et l'identite du poste sous laquelle ils partent. Faite par `boite_du_poste` et `boite_de` seulement : la
/// racine d'une compagnie n'en est pas une, et ce qui fait partir, releve ou lit les messages ne prend qu'elle.
///
/// Boîte du poste : les messages « Un problème, une idée ? » de l'installation, le dossier `.accueil` ; les messages «
/// Un problème, une idée ? » d'une installation, d'où qu'ils s'écrivent (une compagnie, l'accueil, la ligne de
/// commande) : le dossier `.accueil` de l'installation, son journal `journal/signalements.json`, les corps qui
/// attendent, l'identité sous laquelle ils partent et relèvent leurs réponses ; et les messages que l'éditeur écrit au
/// poste (`journal/messages-editeur.json`, `problemes::MessageDeLEditeur`), et le chrono des problèmes réglés
/// (`journal/chrono-editeur.json`, `editeur::ChronoDesProblemes`). Faite par `problemes::boite_du_poste` (une
/// installation) et `problemes::boite_de` (celle d'une compagnie) seulement : la racine d'une compagnie n'en est pas
/// une. L'ancienne boîte d'une compagnie (son `journal/signalements.json`) ne se lit que par
/// `problemes::reprendre_l_ancienne_boite`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoiteDuPoste {
    installation: PathBuf,
    dossier: PathBuf,
}

impl BoiteDuPoste {
    /// Son dossier (`<installation>/.accueil`) : son journal des incidents, sa configuration, son identite.
    pub fn dossier(&self) -> &Path {
        &self.dossier
    }

    /// L'installation dont elle est la boite : les dossiers des compagnies (`DossierRattache`) s'y lisent.
    pub fn installation(&self) -> &Path {
        &self.installation
    }
}

/// La boite du poste de l'installation `installation`.
pub fn boite_du_poste(installation: &Path) -> BoiteDuPoste {
    BoiteDuPoste { installation: installation.to_path_buf(), dossier: installation.join(BOITE_DU_POSTE) }
}

/// La boite du poste de l'installation de la compagnie `racine` (`IdDeCompagnie::installation_de`).
pub fn boite_de(racine: &Path) -> BoiteDuPoste {
    boite_du_poste(&crate::installation::IdDeCompagnie::installation_de(racine))
}

/// Le dossier de la compagnie `racine` dans l'installation de `boite` (`DossierRattache::de`). Une racine qui n'est pas
/// sous l'installation n'a pas de dossier : la boite ne saurait pas la relire, et rien ne s'ecrit.
fn dossier_dans(boite: &BoiteDuPoste, racine: &Path) -> R<DossierRattache> {
    DossierRattache::de(boite.installation(), racine)?.ok_or_else(|| {
        erreur(Classe::Illisible, socle::mots!("La compagnie {} n'est pas dans l'installation {} : la boîte des messages ne peut pas la nommer.", racine.display(), boite.installation().display()))
    })
}

fn tete(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn refus(m: &str) -> socle::echec::Echec {
    erreur(Classe::Illisible, m)
}

/// Le base64 d'une capture, lu strictement : seulement des caracteres de
/// l'alphabet, le remplissage qu'il faut et rien apres.
pub fn base64_strict(t: &str) -> Option<Vec<u8>> {
    let o = t.as_bytes();
    let utile = match o.iter().position(|&c| c == b'=') {
        Some(i) => i,
        None => o.len(),
    };
    let (donnees, reste) = o.split_at(utile);
    let valeur = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a') as u32 + 26),
            b'0'..=b'9' => Some((c - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let n = donnees.len();
    // Au plus deux `=`, ignores quand les donnees finissent sur un bloc complet ; sinon ils
    // doivent completer le bloc.
    if reste.len() > 2 || !reste.iter().all(|&c| c == b'=') {
        return None;
    }
    match n % 4 {
        0 => {}
        1 => return None,
        2 if reste.len() < 2 => return None,
        3 if reste.len() != 1 => return None,
        _ => {}
    }
    let mut sortie = Vec::with_capacity(n / 4 * 3 + 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for &c in donnees {
        acc = (acc << 6) | valeur(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            sortie.push((acc >> bits & 0xff) as u8);
        }
    }
    Some(sortie)
}

/// LE TYPE D'IMAGE D'UNE CAPTURE jointe a un message a l'editeur : PNG ou JPEG, une liste du logiciel (ce que la
/// page envoie, ce que le serveur de l'editeur garde). Ecrit par son type MIME (`image/png`, `image/jpeg`) ; un autre se
/// refuse a la lecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum TypeDeCapture {
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/jpeg")]
    Jpeg,
}

impl TypeDeCapture {
    pub const TOUS: [TypeDeCapture; 2] = [TypeDeCapture::Png, TypeDeCapture::Jpeg];

    /// Son type MIME, tel que la page et le corps du message l'ecrivent.
    pub fn texte(self) -> &'static str {
        match self {
            TypeDeCapture::Png => "image/png",
            TypeDeCapture::Jpeg => "image/jpeg",
        }
    }
}

impl<'de> Deserialize<'de> for TypeDeCapture {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mot = String::deserialize(d)?;
        match TypeDeCapture::TOUS.into_iter().find(|t| t.texte() == mot) {
            Some(t) => Ok(t),
            None => Err(serde::de::Error::custom("Une capture doit être une image PNG ou JPEG.")),
        }
    }
}

/// UNE CAPTURE DE LA PAGE : son type d'image, ses donnees en base64 (avec ou sans le prefixe `data:image/...;base64,`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureDeLaPage {
    #[serde(rename = "type")]
    pub genre: TypeDeCapture,
    pub donnees: String,
}

/// Une capture qui part : son type, ses donnees en base64 sans prefixe.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureQuiPart {
    #[serde(rename = "type")]
    pub genre: TypeDeCapture,
    pub donnees: String,
}

/// Une capture lue : ce qui part, et sa taille decodee.
struct Capture {
    part: CaptureQuiPart,
    octets: Octets,
}

fn capture_valide(c: &CaptureDeLaPage) -> R<Capture> {
    let donnees = match c.donnees.strip_prefix("data:") {
        Some(d) => match d.split_once(',') {
            Some((_, r)) => r.to_string(),
            None => return Err(refus(&socle::mots!("Une capture est illisible."))),
        },
        None => c.donnees.clone(),
    };
    let Some(brut) = base64_strict(&donnees) else { return Err(refus(&socle::mots!("Une capture est illisible."))) };
    if brut.is_empty() {
        return Err(refus(&socle::mots!("Une capture est vide.")));
    }
    let octets = Octets::de(&brut);
    if octets > CAPTURE_MAX {
        return Err(refus(&format!("Une capture dépasse {}.", CAPTURE_MAX)));
    }
    Ok(Capture { part: CaptureQuiPart { genre: c.genre, donnees }, octets })
}

fn captures_valides(captures: &[CaptureDeLaPage]) -> R<Vec<Capture>> {
    if captures.len() > CAPTURES_MAX {
        return Err(refus(&format!("{} captures au plus.", CAPTURES_MAX)));
    }
    captures.iter().map(capture_valide).collect()
}

/// Ce que le message dit de son contexte (`contexte` du serveur).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contexte {
    /// Ou l'on etait, quand la page ou le LLM le dit.
    pub ecran: Option<String>,
    /// Le nom du champ que le serveur de l'editeur attend (son contrat, `infra/filet/`) : le retour vient d'une compagnie
    /// fictive.
    pub demonstration: bool,
    /// Le dossier d'une compagnie fictive ; une compagnie reelle n'est pas nommee.
    pub compagnie: Option<socle::fichiers::NomDeFichier>,
    pub systeme: String,
    /// LA MACHINE EN ENTIER, et ce que la page a vu (`diagnostic::machine`) : de quoi deboguer sans redemander.
    pub machine: Machine,
}

/// LE CORPS EXACT D'UN MESSAGE AU DEVELOPPEUR (`POST /retour`), le numero du poste a part (`editeur::Client`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corps<C> {
    pub texte: String,
    /// La version du logiciel ; vide quand `VERSION` ne se lisait pas (`incidents::version`).
    pub version: Option<crate::maj::VersionDuLogiciel>,
    pub contexte: Contexte,
    /// LES TROIS MINUTES D'AVANT : chaque geste et chaque route, une ligne par action.
    pub fil: Vec<String>,
    /// Et, entieres (mises en forme), les ecritures et les refus de la page dans ces trois minutes : de quoi les rejouer.
    pub ecritures: Vec<Ecriture>,
    pub incidents: Vec<PourLEditeur>,
    pub captures: Vec<C>,
}

/// Une capture telle que l'apercu la montre : sa taille, pas ses octets.
#[derive(Debug, Clone, Serialize)]
pub struct CaptureMontree {
    #[serde(rename = "type")]
    pub genre: TypeDeCapture,
    pub donnees: String,
}

/// Le corps exact qui part, et les tailles des captures lues.
fn corps_signalement(racine: &Path, texte: &socle::forme::TexteDit, ecran: Option<&str>, captures: &[CaptureDeLaPage]) -> R<(Corps<CaptureQuiPart>, Vec<Octets>)> {
    // Le texte est dit (`TexteDit` : jamais blanc) ; ses blancs autour ne partent pas.
    let texte = texte.trim_matches(socle::forme::blanc).to_string();
    if texte.chars().count() > TEXTE_MAX {
        return Err(refus(&format!("Le texte dépasse {} caractères.", TEXTE_MAX)));
    }
    let caps = captures_valides(captures)?;
    let (texte, _) = incidents::caviarder(&texte);
    // La frontiere (`diagnostic`) vaut aussi pour ce que la personne ecrit : un salarie nomme devient son numero.
    let texte = crate::diagnostic::texte_en_forme(Some(racine), &texte, TEXTE_MAX + 200);
    let fictive = crate::installation::est_fictive(racine)?;
    let compagnie = match (fictive, racine.file_name()) {
        (true, Some(_)) => Some(socle::fichiers::NomDeFichier::du(racine)?),
        (true, None) | (false, _) => None,
    };
    let lues = incidents::lire(racine)?;
    let debut = lues.len().saturating_sub(INCIDENTS_JOINTS);
    let maintenant = socle::temps::maintenant_ms();
    let corps = Corps {
        texte,
        version: incidents::version(),
        contexte: Contexte {
            ecran: ecran.map(|e| tete(e, 200)),
            demonstration: fictive,
            compagnie,
            systeme: incidents::machine(),
            machine: crate::diagnostic::machine(racine),
        },
        fil: crate::diagnostic::fil(maintenant),
        ecritures: crate::diagnostic::ecritures(maintenant, 12),
        incidents: lues[debut..].iter().map(|l| incidents::pour_l_editeur(racine, l)).collect(),
        captures: caps.iter().map(|c| c.part.clone()).collect(),
    };
    Ok((corps, caps.iter().map(|c| c.octets).collect()))
}

/// Ce que rend l'apercu d'un message.
#[derive(Debug, Serialize)]
pub struct Apercu {
    /// Ce qui partira, au mot pres (les octets des captures mis a part).
    pub corps: Corps<CaptureMontree>,
    pub captures: usize,
    pub incidents: usize,
}

/// `signalement_apercu` : ce qui partira, au mot pres (les octets des captures
/// mis a part). On peut envoyer sans l'avoir regarde. Ce qui part se prend dans `compagnie` (sans compagnie, dans la
/// boite), comme a l'envoi (`envoyer`).
pub fn apercu(boite: &BoiteDuPoste, compagnie: Option<&Path>, texte: &socle::forme::TexteDit, ecran: Option<&str>, captures: &[CaptureDeLaPage]) -> R<Apercu> {
    let source = match compagnie {
        Some(r) => r,
        None => boite.dossier(),
    };
    let (corps, tailles) = corps_signalement(source, texte, ecran, captures)?;
    let incidents = corps.incidents.len();
    let montrees = corps
        .captures
        .iter()
        .zip(&tailles)
        .map(|(c, n)| CaptureMontree { genre: c.genre, donnees: format!("({}, non affichés)", n) })
        .collect();
    let corps = Corps {
        texte: corps.texte,
        version: corps.version,
        contexte: corps.contexte,
        fil: corps.fil,
        ecritures: corps.ecritures,
        incidents: corps.incidents,
        captures: montrees,
    };
    Ok(Apercu { corps, captures: tailles.len(), incidents })
}

// ------------------------------------------------------------ la boite des messages

/// L'envoi d'un message : son etat, quand il est parti, son dernier essai, et pourquoi il n'est pas parti.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvoiDuMessage {
    pub etat: EtatEnvoi,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    pub quand: Option<Moment>,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    pub essai: Option<Moment>,
    pub erreur: Option<String>,
}

/// UN MESSAGE DE LA BOITE (`journal/signalements.json`) : ce qu'on a ecrit, son envoi, et ce que le serveur en a dit
/// (son numero, ou l'editeur le suit, sa reponse ; vides tant qu'il n'a rien dit).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signalement {
    pub id: IdDeMessage,
    #[serde(with = "socle::paris::ecrit::minute")]
    pub quand: Moment,
    pub texte: String,
    pub captures: usize,
    pub incidents: usize,
    pub empreinte: socle::fichiers::Empreinte,
    /// L'heure ou il s'est enregistre, en secondes de l'heure de Paris (les doublons).
    #[serde(with = "socle::paris::ecrit::secondes_locales")]
    pub enregistre: Moment,
    pub envoi: EnvoiDuMessage,
    pub numero: Option<NumeroDeRetour>,
    pub ticket: Option<socle::adresse::Url>,
    pub ticket_numero: Option<crate::editeur::NumeroDeTicket>,
    pub reponse: Option<String>,
    #[serde(with = "socle::paris::ecrit::minute_utc::option")]
    pub repondu_le: Option<socle::paris::Moment>,
    pub lu: Option<bool>,
    /// LE DOSSIER DE LA COMPAGNIE D'OU IL S'EST ECRIT, relatif a l'installation (`DossierRattache`) : un renommage ne le
    /// perd pas, et une copie n'est pas la compagnie qu'elle copie. Son nom se lit au moment de montrer le message. Vide :
    /// sans compagnie (l'accueil, la ligne de commande). Il reste sur le poste : rien de lui n'entre dans ce qui part
    /// (`Corps`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compagnie: Option<DossierRattache>,
    /// LE DOSSIER DONT L'IDENTITE L'A FAIT PARTIR, quand ce n'est pas celle de la boite : un message parti de la boite
    /// d'une compagnie, avant que la boite soit celle du poste (`reprendre_l_ancienne_boite`). Sa reponse ne se demande
    /// que sous cette identite (`relever_reponses`). Il ne se deduit pas de `compagnie` : un message repris qui attendait
    /// encore part sous l'identite de la boite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parti_sous: Option<DossierRattache>,
}

/// Ou en est un message, pour la page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EtatDuMessage {
    /// Arrive chez l'editeur.
    Arrive,
    /// Il part, ou partira tout de suite.
    EnCours,
    /// Un essai a manque.
    PasParti,
}

/// Un message, tel que la page le lit : ce que la boite garde, ou il en est, et pourquoi il n'est pas parti.
#[derive(Debug, Clone, Serialize)]
pub struct SignalementVu {
    #[serde(flatten)]
    pub garde: Signalement,
    pub etat: EtatDuMessage,
    pub raison: Option<String>,
}

/// Au plus tant de messages par passage : chacun peut attendre le serveur 60 s, et le verrou d'envoi se tient pour
/// abandonne passe `verrou::DELAI_VERROU` (10 minutes).
const PAR_PASSAGE: usize = 8;
const DOSSIER_ATTENTE: &str = "signalements";
/// Le verrou de la boite (`verrouiller`), et celui d'un passage d'envoi (`passage`), a cote de son journal.
const VERROU_BOITE: &str = ".signalements.verrou";
const VERROU_ENVOI: &str = ".signalements-envoi.verrou";

fn chemin_signalements(racine: &Path) -> PathBuf {
    // A cote du journal des incidents, qu'un essai deplace (`incidents::chemin`).
    incidents::chemin(racine).with_file_name(SIGNALEMENTS.nom().texte())
}

/// `journal/signalements/` : le corps exact de chaque message qui attend son depart, un fichier par message.
fn dossier_attente(racine: &Path) -> PathBuf {
    chemin_signalements(racine).with_file_name(DOSSIER_ATTENTE)
}

fn chemin_corps(racine: &Path, id: &IdDeMessage) -> PathBuf {
    dossier_attente(racine).join(format!("{}.json", id))
}

/// Ecrit en entier ou pas du tout : un fichier a cote, puis renomme. Un lecteur ne voit jamais un fichier a moitie.
fn ecrire_entier<T: Serialize + ?Sized>(p: &Path, v: &T) -> R<()> {
    let provisoire = disque::ecriture::provisoire(p);
    ecrire_json(&provisoire, v, 2).map_err(|e| e.reclasser(Classe::Disque))?;
    std::fs::rename(&provisoire, p).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))
}

/// `signalements` : ceux faits depuis ce poste (la boite `boite`), du plus recent au plus ancien, chacun avec ce que la
/// page en dit.
pub fn signalements(boite: &BoiteDuPoste) -> R<Vec<SignalementVu>> {
    let mut a: Vec<SignalementVu> = en_ordre(boite.dossier())?.into_iter().map(pour_la_page).collect();
    a.reverse();
    Ok(a)
}

fn pour_la_page(l: Signalement) -> SignalementVu {
    let (etat, raison) = match (en_attente(&l), &l.envoi.erreur) {
        (true, Some(e)) => (EtatDuMessage::PasParti, Some(e.clone())),
        (true, None) => (EtatDuMessage::EnCours, None),
        (false, _) => (EtatDuMessage::Arrive, None),
    };
    SignalementVu { garde: l, etat, raison }
}

/// La boite telle qu'elle est, du plus ancien au plus recent : vide sans fichier ; un fichier qui ne se lit pas se
/// refuse -- reecrire par-dessus perdrait tout ce qu'il garde.
fn en_ordre(racine: &Path) -> R<Vec<Signalement>> {
    let p = chemin_signalements(racine);
    if !p.is_file() {
        return Ok(Vec::new());
    }
    Ok(disque::forme::lire_fichier(&p, "La boîte des messages à l'éditeur ne se lit pas : rien n'y est écrit, pour ne rien perdre de ce qu'elle garde.")?)
}

/// Un message qui n'est pas encore arrive chez l'editeur.
fn en_attente(l: &Signalement) -> bool {
    l.envoi.etat == EN_ATTENTE
}

/// Le verrou de la boite : chaque ecriture le tient le temps de relire et de reecrire le fichier, jamais le temps d'un
/// appel au serveur. Tenu par un autre, on attend un peu (dix secondes) ; passe ce delai, `None`.
fn verrouiller(racine: &Path) -> R<Option<Verrou>> {
    let p = chemin_signalements(racine).with_file_name(VERROU_BOITE);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e).reclasser(Classe::Disque))?;
    }
    let marque = disque::verrou::marque("signalements", socle::processus::numero(), &socle::paris::ecrit::seconde::texte(socle::temps::secondes()));
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match Verrou::prendre(&p, &marque, disque::verrou::DELAI_VERROU).map_err(|e| e.reclasser(Classe::Disque))? {
            Ok(v) => return Ok(Some(v)),
            Err(disque::verrou::Verrouille { .. }) if std::time::Instant::now() >= fin => return Ok(None),
            Err(disque::verrou::Verrouille { .. }) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
}

/// Relit la boite sous son verrou, la passe a `f`, et la reecrit si `f` dit qu'elle a change. `None` : la boite est
/// restee occupee.
fn modifier<T>(racine: &Path, f: impl FnOnce(&mut Vec<Signalement>) -> R<(T, bool)>) -> R<Option<T>> {
    let Some(_verrou) = verrouiller(racine)? else { return Ok(None) };
    let mut lignes = en_ordre(racine)?;
    let (t, change) = f(&mut lignes)?;
    if change {
        ecrire_entier(&chemin_signalements(racine), &lignes)?;
    }
    Ok(Some(t))
}

/// L'IDENTIFIANT D'UN MESSAGE AU DEVELOPPEUR, propre au poste, qui nomme son fichier d'attente : l'heure de Paris
/// `AAAAMMJJTHHMMSS`, un tiret, et six octets tires au hasard en douze hexadecimaux minuscules. La forme que son seul
/// ecrivain fait (`nouvel_id`), lue strictement ; il s'ecrit et se lit par son texte.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdDeMessage(String);

impl IdDeMessage {
    /// L'identifiant que ce texte ecrit, s'il en a la forme.
    pub fn lu(texte: &str) -> Option<IdDeMessage> {
        let o = texte.as_bytes();
        let chiffres = |a: &[u8]| a.iter().all(u8::is_ascii_digit);
        let forme = o.len() == 28
            && chiffres(&o[..8])
            && o[8] == b'T'
            && chiffres(&o[9..15])
            && o[15] == b'-'
            && o[16..].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c));
        forme.then(|| IdDeMessage(texte.to_string()))
    }

    /// L'identifiant ecrit `texte` ; refus s'il n'en a pas la forme.
    pub fn lire(texte: &str) -> R<IdDeMessage> {
        IdDeMessage::lu(texte).ok_or_else(|| {
            socle::refus!("Identifiant de message {} : il s'écrit AAAAMMJJTHHMMSS, un tiret et douze chiffres hexadécimaux minuscules.", socle::fichiers::repr(texte))
        })
    }

    /// L'identifiant tel qu'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for IdDeMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IdDeMessage {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<IdDeMessage> {
        IdDeMessage::lire(&s)
    }
}

impl From<IdDeMessage> for String {
    fn from(i: IdDeMessage) -> String {
        i.0
    }
}

/// Un identifiant de message neuf : l'heure et six octets tires au hasard.
fn nouvel_id() -> R<IdDeMessage> {
    let mut alea = [0u8; 6];
    socle::temps::aleas(&mut alea).map_err(|e| e.reclasser(Classe::Disque))?;
    let heure: String = socle::paris::ecrit::seconde::texte(socle::temps::secondes()).chars().filter(char::is_ascii_alphanumeric).collect();
    Ok(IdDeMessage(format!("{}-{}", heure, alea.iter().map(|o| format!("{:02x}", o)).collect::<String>())))
}

/// Ce que rend l'enregistrement d'un message : son identifiant, et s'il l'etait deja.
#[derive(Debug, Serialize)]
pub struct Enregistre {
    pub id: IdDeMessage,
    pub deja: bool,
}

/// `signalement-envoyer` : ENREGISTRE le message dans la boite du poste `boite`, et rend la main tout de suite (le
/// bouton ne reste pas sur « Envoi… » le temps du serveur). Rien ne part d'ici : le depart est `partir`, que l'interface
/// lance aussitot en fond et que la veille relance tant que le message attend. Le corps exact qui partira (celui de
/// l'apercu, captures comprises) est fige maintenant, dans `journal/signalements/<id>.json` ; la boite
/// (`journal/signalements.json`) en garde la ligne, `en-attente`.
///
/// UN MEME MESSAGE NE S'ENREGISTRE QU'UNE FOIS (sinon il partirait deux fois, l'un « arrive », l'autre « pas encore
/// parti, le contenu n'est plus sur cet ordinateur »). Deux gardes :
/// - le meme texte avec les memes captures, enregistre depuis moins de `DOUBLON` (un double clic, une requete
///   rejouee par la fenetre), n'ajoute pas de ligne : la route rend celle qui existe (`deja`) ;
/// - le corps et sa ligne s'ecrivent sous le meme verrou, que l'effacement (`effacer_les_partis`) tient aussi : un
///   passage de `partir` lance par le premier envoi ne peut pas effacer le corps du second avant que sa ligne l'annonce.
///
/// `compagnie` : la racine de la compagnie d'ou il s'ecrit ; ce qui part avec lui s'y prend (`corps_signalement`) et sa
/// ligne garde son dossier. Sans compagnie, rien d'une compagnie ne part : ce qui part se prend dans la boite.
pub fn envoyer(boite: &BoiteDuPoste, compagnie: Option<&Path>, texte: &socle::forme::TexteDit, ecran: Option<&str>, captures: &[CaptureDeLaPage]) -> R<Enregistre> {
    let (source, dossier) = match compagnie {
        Some(r) => (r, Some(dossier_dans(boite, r)?)),
        None => (boite.dossier(), None),
    };
    let (corps, _tailles) = corps_signalement(source, texte, ecran, captures)?;
    let empreinte = empreinte_du_message(&corps);
    let maintenant = socle::temps::secondes().a_la_seconde();
    let id = nouvel_id()?;
    let boite = boite.dossier();
    let fichier = chemin_corps(boite, &id);
    let ligne = Signalement {
        id: id.clone(),
        quand: socle::temps::secondes().a_la_minute(),
        texte: corps.texte.clone(),
        captures: corps.captures.len(),
        incidents: corps.incidents.len(),
        empreinte: empreinte.clone(),
        enregistre: maintenant,
        envoi: EnvoiDuMessage { etat: EN_ATTENTE, quand: None, essai: None, erreur: None },
        numero: None,
        ticket: None,
        ticket_numero: None,
        reponse: None,
        repondu_le: None,
        lu: None,
        compagnie: dossier,
        parti_sous: None,
    };
    let ecrit = modifier(boite, |lignes| {
        if let Some(deja) = lignes.iter().rev().find(|l| l.empreinte == empreinte && (en_attente(l) || !maintenant.depuis(l.enregistre).is_some_and(|d| d >= DOUBLON))) {
            return Ok((Some(deja.id.clone()), false));
        }
        if let Some(d) = fichier.parent() {
            std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e).reclasser(Classe::Disque))?;
        }
        ecrire_entier(&fichier, &corps)?;
        lignes.push(ligne);
        Ok((None, true))
    });
    match ecrit {
        Ok(Some(Some(existant))) => Ok(Enregistre { id: existant, deja: true }),
        Ok(Some(None)) => Ok(Enregistre { id, deja: false }),
        Ok(None) => Err(erreur(Classe::Refuse, socle::mots!("La boîte des messages est occupée : réessayez dans un instant. Rien n'est enregistré."))),
        Err(e) => match std::fs::remove_file(&fichier) {
            Ok(()) => Err(e),
            Err(x) if x.kind() == std::io::ErrorKind::NotFound => Err(e),
            Err(x) => {
                let d = socle::echec::du_disque(&fichier, &x);
                Err(socle::echec::Echec { a_part: e.a_part.or(d.a_part), phrase: format!("{} {}", e.phrase, d.phrase), ..e })
            }
        },
    }
}

/// Un message enregistre depuis moins de dix minutes, et identique, est le meme message.
const DOUBLON: std::time::Duration = std::time::Duration::from_secs(600);

/// L'empreinte de ce qu'on a ecrit : le texte (caviarde) et les captures, rien de ce qui change d'une seconde a l'autre
/// (incidents joints, version).
fn empreinte_du_message(corps: &Corps<CaptureQuiPart>) -> socle::fichiers::Empreinte {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(corps.texte.as_bytes());
    for c in &corps.captures {
        h.update(b"\n");
        h.update(c.donnees.as_bytes());
    }
    socle::fichiers::Empreinte::du_hachage(h)
}

/// LE BILAN D'UN PASSAGE des messages : partis, ce qui attend encore, la panne, et si un autre passage tenait la boite.
#[derive(Debug, Serialize)]
pub struct BilanMessages {
    pub partis: usize,
    pub reste: usize,
    pub erreur: Option<String>,
    pub occupe: bool,
}

/// FAIT PARTIR chez l'editeur ce qui attend, du plus ancien au plus recent, et ne leve jamais.
/// UN SEUL PASSAGE A LA FOIS (`journal/.signalements-envoi.verrou`) : un autre en cours, celui-ci rend `occupe` -- et
/// l'autre prend aussi ce qui s'est enregistre pendant qu'il tournait. Arrive, un message passe a `depose` avec le numero
/// que le serveur lui a donne, et son fichier d'attente s'efface (les captures ne restent pas sur le poste). Une panne
/// arrete le passage : tout ce qui attend garde sa ligne, et la raison ; la veille suivante reessaie.
pub fn partir(boite: &BoiteDuPoste) -> BilanMessages {
    let racine = boite.dossier();
    match passage(racine) {
        Ok(b) => b,
        Err(e) => {
            let reste = match en_ordre(racine) {
                Ok(l) => l.iter().filter(|l| en_attente(l)).count(),
                Err(f) => return BilanMessages { partis: 0, reste: 0, erreur: Some(format!("{} {}", e.phrase, f.phrase)), occupe: false },
            };
            BilanMessages { partis: 0, reste, erreur: Some(e.phrase), occupe: false }
        }
    }
}

/// Le verrou d'un passage d'envoi, tenu tant que des messages partent ; `None` : un autre passage le tient.
fn verrou_d_envoi(racine: &Path) -> R<Option<Verrou>> {
    let p = chemin_signalements(racine).with_file_name(VERROU_ENVOI);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e).reclasser(Classe::Disque))?;
    }
    let marque = disque::verrou::marque("signalements-envoi", socle::processus::numero(), &socle::paris::ecrit::seconde::texte(socle::temps::secondes()));
    Ok(Verrou::prendre(&p, &marque, disque::verrou::DELAI_VERROU).map_err(|e| e.reclasser(Classe::Disque))?.ok())
}

fn passage(racine: &Path) -> R<BilanMessages> {
    let bilan = |partis: usize, reste: usize, erreur: Option<String>, occupe: bool| BilanMessages { partis, reste, erreur, occupe };
    let Some(_envoi) = verrou_d_envoi(racine)? else {
        return Ok(bilan(0, en_ordre(racine)?.iter().filter(|l| en_attente(l)).count(), None, true));
    };
    effacer_les_partis(racine)?;
    // Ce qui attend part maintenant : la boite le dit « en cours d'envoi ».
    let essai = socle::temps::secondes().a_la_seconde();
    let attendent = modifier(racine, |lignes| {
        let mut n = 0;
        for l in lignes.iter_mut().filter(|l| en_attente(l)) {
            l.envoi.essai = Some(essai);
            l.envoi.erreur = None;
            n += 1;
        }
        Ok((n, n > 0))
    })?;
    let Some(attendent) = attendent else { return Ok(bilan(0, 0, Some("La boîte des messages est occupée.".to_string()), false)) };
    if attendent == 0 {
        return Ok(bilan(0, 0, None, false));
    }
    let mut client = None;
    let (mut partis, mut tentes, mut panne) = (0, Vec::<IdDeMessage>::new(), None::<String>);
    while tentes.len() < PAR_PASSAGE {
        // Le plus ancien qui attend et n'a pas ete tente : un message enregistre pendant le passage part avec lui.
        let lignes = en_ordre(racine)?;
        let Some(id) = lignes.iter().filter(|l| en_attente(l)).map(|l| &l.id).find(|i| !tentes.contains(i)).cloned() else {
            break;
        };
        tentes.push(id.clone());
        let fichier = chemin_corps(racine, &id);
        if !fichier.is_file() {
            noter_raison(racine, &[id], "le contenu de ce message n'est plus sur cet ordinateur : il ne peut pas partir.")?;
            continue;
        }
        let corps: Corps<CaptureQuiPart> = disque::forme::lire_fichier(&fichier, "Le contenu d'un message à l'éditeur ne se lit pas.")?;
        if client.is_none() {
            match incidents::canal(racine)? {
                Canal::Panne(e) => {
                    panne = Some(e.dite());
                    break;
                }
                Canal::Pret(c) => client = Some(c),
            }
        }
        let c = client.as_ref().expect("pose juste au-dessus");
        match c.signaler(&corps) {
            Ok(r) => {
                marquer_arrive(racine, &id, &r)?;
                disque::ecriture::effacer(&fichier).map_err(|e| e.reclasser(Classe::Disque))?;
                partis += 1;
            }
            Err(e) => {
                panne = Some(e.dite());
                break;
            }
        }
    }
    // Ce qui attend encore, et que ce passage n'a pas fait partir, dit la panne si elle a eu lieu (elle vaut pour tous) ;
    // sans panne, il part encore : rien ne s'ecrit. Le navigateur (la démo en ligne, la page des droits) n'a pas de passage
    // suivant de lui-même : un message qui n'est pas parti s'y dit tel.
    let en_ligne = crate::demo::dans_le_navigateur();
    let reste = modifier(racine, |lignes| {
        let mut n = 0;
        let mut change = false;
        for l in lignes.iter_mut().filter(|l| en_attente(l)) {
            n += 1;
            match (&panne, &l.envoi.erreur) {
                (Some(p), _) => {
                    l.envoi.erreur = Some(p.clone());
                    change = true;
                }
                (None, None) if en_ligne => {
                    l.envoi.erreur = Some("Il n'est pas parti.".to_string());
                    change = true;
                }
                (None, _) => {}
            }
        }
        Ok((n, change))
    })?;
    match reste {
        Some(n) => Ok(bilan(partis, n, panne, false)),
        None => Ok(bilan(partis, attendent - partis, Some("La boîte des messages est occupée.".to_string()), false)),
    }
}

/// LA BOITE QU'UNE COMPAGNIE GARDAIT SOUS SA RACINE (`SIGNALEMENTS`, et les corps qui attendaient) ENTRE, UNE FOIS, DANS
/// LA BOITE DU POSTE (`boite_de`), a l'ouverture de la compagnie : chaque ligne, avec le dossier de la compagnie ; le corps fige
/// de celle qui attend encore, qui part alors avec les autres (`partir`). UN MESSAGE DEJA PARTI L'A ETE SOUS L'IDENTITE
/// DE LA COMPAGNIE : sa ligne garde son dossier (`parti_sous`), et sa reponse ne se demande que sous elle
/// (`relever_reponses`). Puis la boite de la compagnie s'efface, son dossier des corps vide et ses verrous que personne ne
/// tient avec elle : rien ne l'y relit. Un message deja repris (une reprise coupee avant l'effacement) ne s'ajoute pas
/// deux fois. La boite du poste occupee : rien ne passe cette fois, la prochaine ouverture reprend. Rend le nombre de
/// messages repris.
pub fn reprendre_l_ancienne_boite(racine: &Path) -> R<usize> {
    let poste = boite_de(racine);
    let boite = poste.dossier();
    let source = chemin_signalements(racine);
    // Un essai qui deplace le journal (`incidents::chemin`) y met les deux boites au meme endroit : rien a reprendre.
    if !source.is_file() || source == chemin_signalements(boite) {
        return Ok(0);
    }
    let dossier = dossier_dans(&poste, racine)?;
    let anciennes = en_ordre(racine)?;
    let repris = modifier(boite, |lignes| {
        let mut n = 0;
        for l in &anciennes {
            if lignes.iter().any(|x| x.id == l.id) {
                continue;
            }
            let attend = en_attente(l);
            let corps = chemin_corps(racine, &l.id);
            if attend && corps.is_file() {
                let vers = chemin_corps(boite, &l.id);
                if let Some(d) = vers.parent() {
                    std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e).reclasser(Classe::Disque))?;
                }
                std::fs::copy(&corps, &vers).map_err(|e| socle::echec::du_disque(&vers, &e).reclasser(Classe::Disque))?;
            }
            lignes.push(Signalement { compagnie: Some(dossier.clone()), parti_sous: (!attend).then(|| dossier.clone()), ..l.clone() });
            n += 1;
        }
        // Du plus ancien au plus recent, comme la boite les garde : le plus ancien qui attend part le premier.
        lignes.sort_by_key(|l| l.enregistre);
        Ok((n, n > 0))
    })?;
    let Some(n) = repris else { return Ok(0) };
    disque::ecriture::effacer(&source).map_err(|e| e.reclasser(Classe::Disque))?;
    for l in &anciennes {
        disque::ecriture::effacer(&chemin_corps(racine, &l.id)).map_err(|e| e.reclasser(Classe::Disque))?;
    }
    // Le dossier des corps, vide : rien n'y attend plus (un fichier qui y reste, inconnu de la boite, le garde).
    let attente = dossier_attente(racine);
    if disque::fichiers::lister(&attente)?.is_some_and(|f| f.is_empty()) {
        std::fs::remove_dir(&attente).map_err(|e| socle::echec::du_disque(&attente, &e).reclasser(Classe::Disque))?;
    }
    // Les verrous de l'ancienne boite : pris, ils se retirent en sortant de portee (`Verrou`) ; un verrou tenu par un
    // passage en cours reste, et le delai le levera.
    for nom in [VERROU_BOITE, VERROU_ENVOI] {
        let p = chemin_signalements(racine).with_file_name(nom);
        if p.is_file() {
            let marque = disque::verrou::marque("signalements-reprise", socle::processus::numero(), &socle::paris::ecrit::seconde::texte(socle::temps::secondes()));
            let _pris = Verrou::prendre(&p, &marque, disque::verrou::DELAI_VERROU).map_err(|e| e.reclasser(Classe::Disque))?;
        }
    }
    Ok(n)
}

/// La ligne `id` est arrivee chez l'editeur : `depose`, avec ce que le serveur a rendu.
fn marquer_arrive(racine: &Path, id: &IdDeMessage, r: &Retour) -> R<()> {
    let quand = socle::temps::secondes().a_la_seconde();
    let fait = modifier(racine, |lignes| {
        let mut change = false;
        for l in lignes.iter_mut().filter(|l| l.id == *id) {
            l.envoi = EnvoiDuMessage { etat: DEPOSE, quand: Some(quand), essai: l.envoi.essai, erreur: None };
            l.numero = Some(r.numero.clone());
            l.ticket = r.ticket.clone();
            l.ticket_numero = r.ticket_numero;
            change = true;
        }
        Ok(((), change))
    })?;
    // La boite est restee occupee dix secondes : le message est parti, mais sa ligne le dirait en attente et la veille le
    // renverrait. On le dit, sans rien effacer.
    fait.ok_or_else(|| erreur(Classe::Refuse, socle::mots!("Le message {} est parti, mais la boîte des messages est restée occupée : il n'a pas pu être noté.", id)))
}

fn noter_raison(racine: &Path, ids: &[IdDeMessage], raison: &str) -> R<()> {
    modifier(racine, |lignes| {
        let mut change = false;
        for l in lignes.iter_mut().filter(|l| en_attente(l) && ids.contains(&l.id)) {
            l.envoi.erreur = Some(raison.to_string());
            change = true;
        }
        Ok(((), change))
    })?;
    Ok(())
}

/// Les fichiers d'attente dont le message n'attend plus (parti, ou que la boite ne connait pas : son enregistrement n'a
/// pas abouti, et la page l'a dit) s'effacent.
///
/// SOUS LE VERROU DE LA BOITE : `envoyer` y ecrit le corps et sa ligne ensemble ; un corps sans ligne, vu
/// d'ici, n'est jamais celui d'un message en train de s'enregistrer. Boite occupee : rien ne s'efface ce passage-ci.
fn effacer_les_partis(racine: &Path) -> R<()> {
    modifier(racine, |lignes| {
        let Some(fichiers) = disque::fichiers::lister(&dossier_attente(racine))? else { return Ok(((), false)) };
        for f in fichiers {
            let nom = match f.file_name() {
                Some(n) => n.to_string_lossy().into_owned(),
                None => continue,
            };
            let Some(id) = nom.strip_suffix(".json") else { continue };
            // Un nom qui n'est pas un identifiant n'est celui d'aucun message qui attend : il s'efface aussi.
            let id = IdDeMessage::lu(id);
            if !lignes.iter().any(|l| en_attente(l) && Some(&l.id) == id.as_ref()) {
                disque::ecriture::effacer(&f).map_err(|e| e.reclasser(Classe::Disque))?;
            }
        }
        Ok(((), false))
    })?;
    Ok(())
}

/// La racine dont l'identite a fait partir un message : celle de la boite, ou celle du dossier `sous` (`parti_sous`) ;
/// `None` : ce dossier n'est plus la.
fn racine_de_l_identite(poste: &BoiteDuPoste, sous: Option<&DossierRattache>) -> Option<PathBuf> {
    match sous {
        None => Some(poste.dossier().to_path_buf()),
        Some(dossier) => Some(dossier.racine(poste.installation())).filter(|d| d.is_dir()),
    }
}

/// CE QU'UNE SUPPRESSION A EFFACE (`supprimer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suppression {
    /// Plus rien, ni ici ni chez l'editeur.
    Partout,
    /// D'ici ; chez l'editeur, rien ne le prouve : ses six mois l'effacent.
    IciSeulement,
    /// La boite ne l'avait plus.
    DejaFaite,
}

/// LE MESSAGE `id` S'EFFACE DE CHEZ L'EDITEUR, PUIS DE LA BOITE : son texte, ses captures et ce qui y etait joint (Leandre,
/// 26/12/2026 : « ça me plaît pas qu'on puisse pas les supprimer »). Le serveur ne repond pas : rien ne s'efface ici non
/// plus, son numero est ce qui permet de le lui redemander. Pas encore parti : il ne part plus.
pub fn supprimer(poste: &BoiteDuPoste, id: &IdDeMessage) -> R<Suppression> {
    let boite = poste.dossier();
    // Un message qui part n'a pas encore son numero : efface d'ici, il resterait chez l'editeur.
    let Some(_envoi) = verrou_d_envoi(boite)? else {
        return Err(erreur(Classe::Refuse, socle::mots!("Un message part en ce moment : supprimez celui-ci dans un instant.")));
    };
    let Some(message) = en_ordre(boite)?.into_iter().find(|l| l.id == *id) else { return Ok(Suppression::DejaFaite) };
    let chez_l_editeur = match &message.numero {
        // Seule l'identite qui l'a fait partir l'efface chez l'editeur : son dossier n'est plus la, ou n'en a plus, il ne
        // s'efface qu'ici. Une identite neuve ne le pourrait pas : aucune ne se demande.
        Some(numero) => match racine_de_l_identite(poste, message.parti_sous.as_ref()) {
            Some(racine) => match incidents::client_connu(&racine, &incidents::lire_config(&racine)?)? {
                Some(client) => client.effacer(numero).map_err(|e| e.en_echec())?,
                None => false,
            },
            None => false,
        },
        // Jamais essaye, il n'a pas quitte ce poste ; essaye, il a pu arriver sans que son numero revienne.
        None => message.envoi.essai.is_none(),
    };
    let efface = modifier(boite, |lignes| {
        lignes.retain(|l| l.id != *id);
        Ok(((), true))
    })?;
    if efface.is_none() {
        return Err(erreur(Classe::Refuse, socle::mots!("La boîte des messages est occupée : supprimez ce message dans un instant.")));
    }
    disque::ecriture::effacer(&chemin_corps(boite, id)).map_err(|e| e.reclasser(Classe::Disque))?;
    Ok(if chez_l_editeur { Suppression::Partout } else { Suppression::IciSeulement })
}

/// `relever_reponses` : rend le nombre de reponses nouvelles de la boite `poste`. Rien a demander, rien ne part que les
/// numeros des signalements qui n'en ont pas encore, chacun sous l'identite qui l'a fait partir : celle de la boite, ou
/// celle du dossier de la compagnie d'ou il est parti avant que la boite soit celle du poste (`parti_sous`). Un dossier
/// qui n'est plus la : ses reponses ne se relevent pas, rien d'autre ne s'arrete, et le journal du moteur le note.
pub fn relever_reponses(poste: &BoiteDuPoste) -> R<usize> {
    let boite = poste.dossier();
    let mut groupes: Vec<(Option<DossierRattache>, Vec<NumeroDeRetour>)> = Vec::new();
    for l in en_ordre(boite)?.into_iter().filter(|l| l.reponse.is_none()) {
        let Some(numero) = l.numero else { continue };
        match groupes.iter_mut().find(|(sous, _)| *sous == l.parti_sous) {
            Some((_, numeros)) => numeros.push(numero),
            None => groupes.push((l.parti_sous, vec![numero])),
        }
    }
    // Ce qu'une identite n'a pas pu demander ne retient pas les reponses des autres : sa raison remonte apres elles.
    let (mut recues, mut panne, mut absents) = (Vec::new(), None::<socle::echec::Echec>, Vec::<String>::new());
    for (sous, attendent) in groupes {
        let Some(identite) = racine_de_l_identite(poste, sous.as_ref()) else {
            absents.extend(sous.iter().map(DossierRattache::to_string));
            continue;
        };
        let demande = incidents::canal(&identite).and_then(|canal| match canal {
            Canal::Panne(e) if e.est_filet() => Ok(None), // la veille suivante reessaie
            Canal::Panne(e) => Err(e.en_echec()),
            Canal::Pret(client) => match client.reponses(&attendent[attendent.len().saturating_sub(200)..]) {
                Ok(r) => Ok(Some(r)),
                Err(e) if e.est_filet() => Ok(None), // la veille suivante reessaie
                Err(e) => Err(e.en_echec()),
            },
        });
        match demande {
            // Une reponse vide : l'editeur n'a pas encore repondu.
            Ok(Some(r)) => recues.extend(r.retours.into_iter().filter(|x| !x.reponse.is_empty())),
            Ok(None) => {}
            Err(e) => panne = panne.or(Some(e)),
        }
    }
    if !absents.is_empty() {
        crate::diagnostic::noter_moteur(&format!(
            "Réponses de l'éditeur : des messages partis sous l'identité d'une compagnie dont le dossier n'est plus là ne se relèvent pas ({}).",
            absents.join(", ")
        ));
    }
    let n = noter_les_reponses(boite, &recues)?;
    match panne {
        Some(e) => Err(e),
        None => Ok(n),
    }
}

/// Pose dans la boite les reponses `recues`, chacune sur la ligne de son numero ; rend le nombre pose.
fn noter_les_reponses(boite: &Path, recues: &[crate::editeur::ReponseDuServeur]) -> R<usize> {
    if recues.is_empty() {
        return Ok(0);
    }
    // La boite se relit sous son verrou apres l'appel : un message enregistre ou parti pendant ce temps reste.
    let n = modifier(boite, |lignes| {
        let mut n = 0;
        for l in lignes.iter_mut().filter(|l| l.reponse.is_none()) {
            let Some(x) = recues.iter().rev().find(|x| l.numero.as_ref() == Some(&x.numero)) else { continue };
            l.reponse = Some(tete(&x.reponse, 2000));
            l.repondu_le = x.repondu_le;
            l.lu = Some(false);
            n += 1;
        }
        Ok((n, n > 0))
    })?;
    n.ok_or_else(|| erreur(Classe::Refuse, socle::mots!("La boîte des messages est occupée : les réponses seront relevées au prochain passage.")))
}

/// `signalements_lus` : la boite est ouverte, les reponses de l'editeur qu'elle montre sont lues. Rend le nombre marque.
/// Le fichier se relit et se reecrit sous le verrou : la boite occupee, rien ne s'ecrit.
pub fn signalements_lus(boite: &BoiteDuPoste) -> R<usize> {
    let racine = boite.dossier();
    let Some(_verrou) = verrouiller(racine)? else {
        return Err(erreur(Classe::Refuse, socle::mots!("La boîte des messages est occupée : réessayez dans un instant.")));
    };
    let mut lignes = en_ordre(racine)?;
    let mut reponses = 0;
    for l in lignes.iter_mut().filter(|l| l.reponse.is_some() && l.lu != Some(true)) {
        l.lu = Some(true);
        reponses += 1;
    }
    if reponses > 0 {
        ecrire_entier(&chemin_signalements(racine), &lignes)?;
    }
    Ok(reponses)
}

// ------------------------------------------------------------------ les messages de l'editeur

/// Les messages de l'editeur, sous la racine de la boite du poste, a cote de ses signalements.
const MESSAGES_DE_L_EDITEUR: &str = "messages-editeur.json";

/// UN MESSAGE DE L'EDITEUR GARDE DANS LA BOITE DU POSTE (`journal/messages-editeur.json`) : l'editeur ecrit a un poste, a
/// tous, ou aux postes restes sur une vieille version (Leandre, 17/12/2026 : « de maniere generale j'aimerais pouvoir
/// envoyer des messages », #1002). Son numero (celui du ticket qui le porte chez l'editeur), son texte tel que l'editeur
/// l'a ecrit, entier, son jour, et s'il est lu. Garde une fois : le serveur le rend a chaque releve tant qu'il le diffuse,
/// et son numero le retient.
///
/// Message de l'éditeur à un poste : à tous, à ce poste, ou aux postes restés sur une vieille version), gardé dans la
/// boîte du poste : son numéro, son texte entier, son jour, s'il est lu ; relevé à l'ouverture d'une compagnie, sous
/// son interrupteur, jamais au lancement (`problemes::relever_messages`) ; montré, tant qu'il n'est pas lu, dans la
/// boîte de l'ouverture d'une compagnie (`rappels`, un rang chacun : `routes::messages::MessageDit`), avec son geste «
/// Lu » (`message-lu`), qui le note lu dans la boîte du poste (`problemes::message_lu`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageDeLEditeur {
    pub numero: crate::editeur::NumeroDeMessage,
    pub texte: String,
    pub le: socle::date::Jour,
    pub lu: bool,
}

fn chemin_messages(racine: &Path) -> PathBuf {
    chemin_signalements(racine).with_file_name(MESSAGES_DE_L_EDITEUR)
}

/// LE CHRONO DES PROBLEMES REGLES que la boite garde (`journal/chrono-editeur.json`), tel que le filet l'a rendu au
/// dernier releve (`relever_messages`) : « Un problème, une idée ? » le montre (Léandre, 21/12/2026 : « Moyenne ça va nous
/// pousser à résoudre »).
const CHRONO_DE_L_EDITEUR: &str = "chrono-editeur.json";

/// UN CHRONO SE MONTRE SEPT JOURS APRES SON RELEVE, pas plus : il dit « ces 90 derniers jours », et un poste qui ne le
/// releve plus (l'envoi coupe depuis, le filet qui ne le rend plus) ne montre pas un chiffre d'il y a des mois.
const CHRONO_VALABLE: std::time::Duration = std::time::Duration::from_secs(7 * 86_400);

fn chemin_chrono(racine: &Path) -> PathBuf {
    chemin_signalements(racine).with_file_name(CHRONO_DE_L_EDITEUR)
}

/// `chrono` : le chrono que garde la boite `boite`, releve ces sept derniers jours (`CHRONO_VALABLE`, la date du
/// fichier, que seul le releve ecrit) ; aucun tant qu'aucun releve ne l'a rendu, ni plus tard. Un fichier qui ne se lit
/// pas ne montre rien et ne ferme rien : la panne se note au journal du moteur une fois par lancement, et le releve
/// suivant le reecrit.
pub fn chrono(boite: &BoiteDuPoste) -> Option<crate::editeur::ChronoDesProblemes> {
    let p = chemin_chrono(boite.dossier());
    if !p.is_file() {
        return None;
    }
    static DIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let lu = std::fs::metadata(&p).map_err(|e| socle::echec::du_disque(&p, &e)).and_then(|m| {
        // Un fichier que le systeme date hors du calendrier (`mtime` : `None`) ne se dit pas recent.
        let releve = disque::fichiers::mtime(&m);
        let depuis = socle::temps::secondes().moins_duree(CHRONO_VALABLE);
        match (releve, depuis) {
            (Some(r), Some(d)) if r >= d => {
                disque::forme::lire_fichier(&p, "Le chrono des problèmes réglés gardé sur ce poste ne se lit pas.").map(Some)
            }
            _ => Ok(None),
        }
    });
    match lu {
        Ok(c) => c,
        Err(e) => {
            if !DIT.swap(true, std::sync::atomic::Ordering::Relaxed) {
                crate::diagnostic::noter_moteur(&format!("Chrono de l'éditeur ({}) : {} Le prochain relevé le réécrit.", p.display(), e.phrase));
            }
            None
        }
    }
}

/// LES MESSAGES DE L'EDITEUR QUE GARDE LA BOITE, dans l'ordre ou ils sont arrives : aucun sans fichier. Un fichier qui ne
/// se lit pas ne ferme rien (`None`) : les messages ne se montrent pas, rien d'autre ne s'arrete, la panne se note au
/// journal du moteur une fois par lancement (chaque pose du bandeau le relit), et le releve suivant le met de cote puis
/// le refait depuis ce que le serveur rend (`relever_messages`).
fn messages_lus(racine: &Path) -> Option<Vec<MessageDeLEditeur>> {
    static DIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let p = chemin_messages(racine);
    if !p.is_file() {
        return Some(Vec::new());
    }
    match disque::forme::lire_fichier(&p, "Les messages de l'éditeur gardés sur ce poste ne se lisent pas.") {
        Ok(m) => Some(m),
        Err(e) => {
            if !DIT.swap(true, std::sync::atomic::Ordering::Relaxed) {
                crate::diagnostic::noter_moteur(&format!("Messages de l'éditeur ({}) : {} Le prochain relevé le met de côté.", p.display(), e.phrase));
            }
            None
        }
    }
}

/// LE FICHIER DES MESSAGES QUI NE SE LIT PAS, MIS DE COTE a cote de lui (`messages-editeur-illisible.json`, `-2`… s'il y
/// en a deja un), sans rien effacer, comme le coffre revenu qu'un poste n'ouvre pas (`restauration::ranger_le_coffre`) :
/// le releve ecrit le neuf a sa place. Se note au journal du moteur.
fn mettre_les_messages_de_cote(racine: &Path) -> R<()> {
    let chemin = chemin_messages(racine);
    let mut n = 1;
    let de_cote = loop {
        let nom = if n == 1 { "messages-editeur-illisible.json".to_string() } else { format!("messages-editeur-illisible-{}.json", n) };
        let p = chemin.with_file_name(nom);
        if !disque::fichiers::present(&p)? {
            break p;
        }
        n += 1;
    };
    std::fs::rename(&chemin, &de_cote).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
    crate::diagnostic::noter_moteur(&format!("Messages de l'éditeur : le fichier qui ne se lisait pas est mis de côté ({}).", de_cote.display()));
    Ok(())
}

/// `messages_non_lus` : ceux que garde la boite `boite` et qu'aucun « Lu » n'a notes (`message_lu`), du plus ancien au
/// plus recent, que montre la boite de l'ouverture (`routes::messages`) ; aucun quand leur fichier ne se lit pas
/// (`messages_lus`).
pub fn messages_non_lus(boite: &BoiteDuPoste) -> Vec<MessageDeLEditeur> {
    match messages_lus(boite.dossier()) {
        Some(m) => m.into_iter().filter(|m| !m.lu).collect(),
        None => Vec::new(),
    }
}

/// `message_lu` : le message `numero` que garde la boite `boite` se note lu, sous le verrou de la boite ; il ne se montre
/// plus. Deja lu, rien ne change. Un numero que la boite ne garde pas, ou un fichier qui ne se lit pas (le releve suivant
/// le met de cote), se refuse : rien n'est ecrit.
pub fn message_lu(boite: &BoiteDuPoste, numero: crate::editeur::NumeroDeMessage) -> R<()> {
    let racine = boite.dossier();
    let Some(_verrou) = verrouiller(racine)? else {
        return Err(erreur(Classe::Refuse, socle::mots!("La boîte des messages est occupée : réessayez dans un instant.")));
    };
    let Some(mut gardes) = messages_lus(racine) else {
        return Err(erreur(Classe::Refuse, socle::mots!("Les messages de l'éditeur gardés sur ce poste ne se lisent pas : ils se relèveront à la prochaine ouverture. Rien n'est écrit.")));
    };
    let Some(m) = gardes.iter_mut().find(|m| m.numero == numero) else {
        return Err(erreur(Classe::Refuse, socle::mots!("Aucun message de l'éditeur ne porte le numéro {}. Rien n'est écrit.", numero)));
    };
    if !m.lu {
        m.lu = true;
        ecrire_entier(&chemin_messages(racine), &gardes)?;
    }
    Ok(())
}

/// Ce que l'ecran « Ce qui part chez l'éditeur » de `racine` dit de la demande des messages de l'editeur
/// (`relever_messages`), selon ce qui l'empeche : ce qui part pour elle, le numero du poste et sa version (celle qui part,
/// quand `VERSION` se lit) ; coupee, rien ne part ; depuis une compagnie d'essai, rien : le signal de vie le dit deja.
/// `envoi` : l'interrupteur, deja lu (`None` : il ne se lit pas).
pub fn ce_qui_part_pour_les_messages(racine: &Path, envoi: Option<bool>) -> R<Option<String>> {
    Ok(match crate::nombre_de_paies::empechement_de(racine, envoi)? {
        None => Some(match incidents::version() {
            Some(v) => format!("À chaque ouverture, pour recevoir les messages de l'éditeur : le numéro de ce poste et sa version ({}) ; pour le délai moyen des problèmes réglés : rien.", v),
            None => "À chaque ouverture, pour recevoir les messages de l'éditeur : le numéro de ce poste (sa version ne se lit pas) ; pour le délai moyen des problèmes réglés : rien.".to_string(),
        }),
        Some(crate::nombre_de_paies::ENVOI_COUPE) => {
            Some("Les messages de l'éditeur se demanderaient avec le numéro de ce poste et sa version : l'envoi est coupé, rien ne part.".to_string())
        }
        Some(crate::nombre_de_paies::ENVOI_ILLISIBLE) => {
            Some("Les messages de l'éditeur se demanderaient avec le numéro de ce poste et sa version : le réglage de l'envoi ne se lit pas, rien ne part.".to_string())
        }
        Some(_) => None,
    })
}

/// `relever_messages` : demande a l'editeur ses messages pour ce poste et les garde dans la boite `poste`, non lus, ceux
/// qu'elle n'a pas encore. `sous` : la compagnie ouverte (et elle seule : au lancement, rien ne se demande) ; son interrupteur et ses
/// empechements decident, les memes que pour le signal de vie (`nombre_de_paies::empechement_de` : l'envoi coupe ou
/// illisible, une compagnie fictive, la copie de developpement, le binaire de l'atelier), et son identite de poste, deja
/// posee, porte la demande (partent le
/// numero du poste et sa version, `editeur::Client::messages`) : aucune identite ne se demande pour cela. Rend le nombre
/// garde. Au meme passage, le chrono des problemes regles (`chrono`), qui ne porte rien. Le serveur injoignable ou qui
/// refuse : rien ne change, et le releve suivant le refait. Un fichier des messages
/// qui ne se lisait pas se met de cote (`mettre_les_messages_de_cote`) et se reecrit depuis ce que le serveur rend.
pub fn relever_messages(poste: &BoiteDuPoste, sous: &Path) -> R<usize> {
    // La démo en ligne n'a pas cette action (`editeur::ACTIONS_DU_NAVIGATEUR`) : le serveur ne la lui sert pas.
    if crate::demo::dans_le_navigateur() {
        return Ok(0);
    }
    let c = incidents::lire_config(sous)?;
    if crate::nombre_de_paies::empechement_de(sous, c.envoi_lu())?.is_some() {
        return Ok(0);
    }
    let Some(client) = incidents::client_connu(sous, &c)? else { return Ok(0) };
    let recus = match client.messages(incidents::version().as_ref()) {
        Ok(m) => m,
        Err(e) if e.est_filet() => return Ok(0), // le releve suivant le refait
        Err(e) => return Err(e.en_echec()),
    };
    // LE CHRONO DES PROBLEMES REGLES, demande au meme passage, sans rien envoyer (`editeur::Client::delais`). Un filet
    // injoignable, ou d'avant sa version 19 (qui ne connait pas l'action) : le chrono garde reste. Ce qui le
    // concerne ne retient jamais les messages : une autre panne se note au journal du moteur.
    let chrono = match client.delais() {
        Ok(d) => Some(d),
        Err(e) if e.est_filet() => None,
        Err(e) => {
            crate::diagnostic::noter_moteur(&format!("Chrono de l'éditeur : {}", e.en_echec().phrase));
            None
        }
    };
    // La boite se relit sous son verrou apres l'appel : un message garde par un autre releve pendant ce temps ne se double pas.
    let boite = poste.dossier();
    let Some(_verrou) = verrouiller(boite)? else {
        return Err(erreur(Classe::Refuse, socle::mots!("La boîte des messages est occupée : les messages de l'éditeur seront relevés au prochain passage.")));
    };
    let (mut gardes, a_reecrire) = match messages_lus(boite) {
        Some(g) => (g, false),
        None => {
            mettre_les_messages_de_cote(boite)?;
            (Vec::new(), true)
        }
    };
    let mut n = 0;
    for m in recus.messages {
        if gardes.iter().any(|g| g.numero == m.numero) {
            continue;
        }
        gardes.push(MessageDeLEditeur { numero: m.numero, texte: m.texte, le: m.le, lu: false });
        n += 1;
    }
    if n > 0 || a_reecrire {
        ecrire_entier(&chemin_messages(boite), &gardes)?;
    }
    if let Some(d) = &chrono {
        if let Err(e) = ecrire_entier(&chemin_chrono(boite), d) {
            crate::diagnostic::noter_moteur(&format!("Chrono de l'éditeur : {}", e.phrase));
        }
    }
    Ok(n)
}
