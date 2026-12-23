//! La fenetre de PuppetPaie : le serveur local qui sert la page, l'accueil des compagnies et l'instance unique du
//! poste.
//!
//! UN SERVEUR LOCAL, TROIS ETATS. Le serveur (127.0.0.1, un jeton exige a chaque appel) sert `/` selon l'etat :
//!   - l'ACCUEIL : les tuiles des compagnies ;
//!   - le MOT DE PASSE de la compagnie choisie (ou son choix, a la premiere ouverture) ; une fictive n'en a pas ;
//!   - la COMPAGNIE OUVERTE : la page du logiciel (`moteur/interface/`), ses appels `/api/<route>` (`api.rs`) et la veille.
//! Les pages de l'accueil appellent `window.pywebview.api.<nom>(...)`, comme dans la fenetre pywebview : une cale
//! (`CALE`) poste ces appels a `/lanceur/<nom>`. La page ne sait pas dans quoi elle tourne.
//!
//! LA FENETRE. Tauri (`fenetre/`, le binaire `puppetpaie`) montre `adresse()` dans une vraie fenetre ; `moteur interface`
//! l'ouvre dans un Chromium en mode application, sinon dans le navigateur par defaut (`navigateur.rs`).

pub mod api;
pub mod http;
pub mod navigateur;
pub mod onglet;
pub mod veille;

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use http::{Reponse, Requete};
use routes::accueil::suppression;
use compagnie::installation::{self, JOURNAL_INTERFACE};
use compagnie::instance::{self, Instance, Prise};
use compagnie::poste;
use routes::veille::EtatDeLaVeille;
use veille::Veille;
use routes::catalogue::Route;
use routes::enveloppe::{Charge, Refus, Reponse as RouteReponse};
use socle::echec::{Classe, R};
use socle::memoire::{repris, tenu};

/// Le temps entre deux passages de la veille, par defaut (`--veille MINUTES`).
pub const VEILLE: std::time::Duration = std::time::Duration::from_secs(20 * 60);

const MOT_DE_PASSE: &str = include_str!("pages/mot_de_passe.html");
const CHOIX_MOT_DE_PASSE: &str = include_str!("pages/choix_mot_de_passe.html");
const ACCUEIL: &str = include_str!("pages/accueil.html");
/// LE CADRE de l'accueil et des pages du mot de passe, le meme pour les trois (`page`) : en haut, la base, « Un probleme,
/// une idee ? » et la boite d'un geste ; en bas, sa pastille, et le pied (la mise a jour, l'auteur).
const CADRE_HAUT: &str = include_str!("pages/cadre_haut.html");
const CADRE_BAS: &str = include_str!("pages/cadre_bas.html");
/// Ou la page de l'accueil prend le logo d'une tuile (`logo_d_une_tuile`).
const LOGO_D_UNE_TUILE: &str = "/accueil/logo";

/// Les appels `window.pywebview.api.<nom>(...)` de l'accueil, postes au serveur. Une reponse qui dit `recharger`
/// fait revenir la fenetre sur `/` : c'est le serveur qui sait quelle page montrer ensuite.
const CALE: &str = r#"<script>
(function () {
  const JETON = "{{JETON}}";
  // Une reponse se lit toujours en `{ok, resultat}` ou `{ok: false, refus: {phrase}}`, comme le moteur la rend : un corps
  // qui n'est pas du JSON ou un serveur parti ne levent pas dans la page.
  const lire = (r) => r.text().then((t) => {
    try { return JSON.parse(t); }
    catch (e) { return { ok: false, refus: { phrase: "PuppetPaie a répondu " + r.status + " sans dire pourquoi." } }; }
  });
  // CE QUE LA PAGE DIT QUAND LE MOTEUR NE PEUT PLUS LE DIRE (`PhrasesDeLaFenetre`) : la page n'en ecrit aucune.
  const PHRASES = {{PHRASES}};
  // PUPPETPAIE REPOND-IL ENCORE ? Une feuille qu'il sert a toutes les pages, prise sans cache : une lecture, qui n'ecrit
  // rien. La seule verification de toutes les pages (`js/tuyau.js` la prend ici).
  const serveurRepond = () => fetch("/js/ecran-partage.js", { cache: "no-store" }).then((r) => r.ok, () => false);
  window.serveurRepond = serveurRepond;
  // Une demande qui n'a pas eu de reponse : le plus souvent, la connexion du poste a coupe celle-la seule ; `injoignable`
  // le dit a la page, qui peut redemander une lecture, et la phrase dit seulement qu'il n'a pas repondu a l'instant.
  // PuppetPaie qui ne repond plus du tout se dit arrete (`arrete`), avec ce qu'il y a a faire. « Regardez si c'est fait »
  // ne se dit que d'une route qui ecrit : une lecture (son acte dans le catalogue de la page) et un geste de la fenetre
  // n'ont rien pu faire.
  const lit = (nom) => typeof CATALOGUE !== "undefined" && !!CATALOGUE[nom] && CATALOGUE[nom].acte === "lit";
  window.phraseSansReponse = (nom) => (lit(nom) ? PHRASES.perdu_lecture : PHRASES.perdu_court);
  const parti = (phrase) => () => serveurRepond().then((oui) => ({ ok: false, injoignable: true, arrete: !oui, refus: { phrase: oui ? phrase : PHRASES.perdu } }));
  // LA PAGE SUIVANTE (la compagnie qu'on ouvre, l'accueil qu'on retrouve, la compagnie qui revient changee) : le serveur sait
  // laquelle montrer. Le seul chemin qui remplace la page ; qui la tient dans un cadre peut le prendre, pour garder l'ecran
  // d'avant jusqu'a ce que la suivante soit peinte (`direPeinte`).
  window.rouvrirLaPage = () => location.replace("/");
  window.direPeinte = () => {
    document.documentElement.dataset.peinte = "1";
    window.dispatchEvent(new Event("page-peinte"));
  };
  const appel = (nom, args) => fetch("/lanceur/" + nom, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Jeton": JETON },
      body: JSON.stringify(args),
    }).then(lire, parti(PHRASES.perdu_lecture))
      .then((d) => {
        if (d && d.recharger) window.rouvrirLaPage();
        return d;
      });
  const api = {};
  for (const nom of {{NOMS}}) api[nom] = (...args) => appel(nom, args);
  // LES GESTES DE LA FENETRE QUI ATTENDENT UN AUTRE FIL (`GESTES_QUI_ATTENDENT`) : ils ne sont pas un travail de la page
  // (`js/ecran-partage.js`).
  window.ATTENTES_DE_LA_FENETRE = {{ATTENDENT}}.map((nom) => "/lanceur/" + nom);
  window.pywebview = { api };
  // LES MOTS COMMUNS DE LA PAGE (`routes::ouverture::mots_de_la_page`) : la page n'en ecrit aucun (`motDe`).
  window.MOTS = {{MOTS}};
  // UNE ROUTE DU CATALOGUE, par la porte de toute la page (`/api/<route>`) : la reponse du moteur, telle quelle.
  window.appel = (nom, charge) => fetch("/api/" + nom, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Jeton": JETON },
      body: JSON.stringify(charge),
    }).then(lire, parti(window.phraseSansReponse(nom)));
  document.addEventListener("DOMContentLoaded", () => window.dispatchEvent(new Event("pywebviewready")));
})();
</script>
<script src="/js/ecran-partage.js?v={{EMPREINTE}}"></script>
"#;

/// LES GESTES DE LA FENETRE ELLE-MEME (`window.pywebview.api.<nom>`, servis par `Fenetre::lanceur`) : aucun n'est un geste
/// du logiciel, chacun dit ce que la fenetre montre ou fait d'elle-meme. Tout le reste passe par la porte de la page, les
/// routes du catalogue (`window.appel`, `/api/<route>`). A l'accueil et aux pages du mot de passe :
/// - `choisir` : montrer la compagnie d'une tuile (sa page, ou d'abord son mot de passe) ; `verifier` : la deverrouiller dans
///   cette fenetre par son mot de passe (en ligne de commande, `--racine` et la seance du coffre) ; `accueil` : revenir
///   aux tuiles ;
/// - `ligne_de_commande` : la ligne de commande a-t-elle fait prendre une compagnie a la fenetre (la page revient sur `/`) ;
/// - `fermer`, `redemarrer` : fermer la fenetre, la rouvrir sur la version prete (ou en est sa recherche, c'est la route
///   `maj-recherche`) ; `site` : ouvrir dans le navigateur du poste le site
///   de l'editeur (le lien de l'auteur, `poste::ouvrir_site`, qui refuse toute autre adresse) ; `ouvrir` : ouvrir dans
///   l'explorateur un dossier de l'installation qu'une route a rendu (« Le logiciel sur ce poste »).
/// Dans l'une et l'autre page, quand la fenetre sait faire choisir un dossier (`Fenetre::choisir_un_dossier`, posee par la
/// fenetre Tauri) : `choisir_dossier`, le selecteur de dossier du systeme ; sans lui, la page ne le voit pas.
/// Dans la page d'une compagnie, quand la fenetre sait l'ouvrir (`Fenetre::enregistrer_sous`) : `enregistrer_sous`, un
/// fichier ecrit copie la ou la personne le choisit ; sans lui, la page le telecharge.
/// Dans l'une et l'autre page : `ecran_attendre`, `ecran_travaille` et `ecran_rendre`, l'ecran partage avec l'agent (`EcranPartage`).
/// Le parametre de l'adresse qui porte le jeton de la fenetre (`autorise`), la premiere fois : ensuite, un cookie.
const JETON: &str = "jeton";
const NOMS_ACCUEIL: &[&str] = &["choisir", "verifier", "accueil", "fermer", "redemarrer", "site", "ouvrir", "ligne_de_commande", "ecran_attendre", "ecran_travaille", "ecran_rendre"];
/// Dans la page d'une compagnie : revenir aux compagnies, redemarrer sur la version prete (`js/mise-a-jour.js`), ouvrir ce qu'une route a
/// rendu (`poste.rs`), le site de l'editeur (`site`), la veille de la fenetre (`js/veille.js`).
const NOMS_LOGICIEL: &[&str] = &["accueil", "redemarrer", "site", "ouvrir", "veille", "veille_etape", "veille_maintenant", "servies", "ecran_attendre", "ecran_travaille", "ecran_rendre"];
/// Les gestes de l'ecran partage avec l'agent et des routes que la ligne de commande fait servir : ils attendent un autre fil,
/// ou n'ont de sens qu'avec lui. Ils n'ont pas de sens la ou il n'y a qu'un fil (`Fenetre::noms`), et ne sont pas un travail
/// de la page (`js/ecran-partage.js`, `ATTENTES_DE_LA_FENETRE`).
const GESTES_QUI_ATTENDENT: &[&str] = &["ecran_attendre", "ecran_travaille", "ecran_rendre", "servies"];
/// Le selecteur de dossier du systeme, quand la fenetre en a un.
const CHOISIR_DOSSIER: &str = "choisir_dossier";
/// « Enregistrer sous » du systeme, quand la fenetre en a un : dans la page d'une compagnie, un fichier ecrit
/// (`socle::ecran::FichierEcrit`) s'enregistre la ou la personne le choisit.
const ENREGISTRER_SOUS: &str = "enregistrer_sous";

/// CE QUE FAIT « CHOISIR UN DOSSIER » : ouvrir le selecteur de dossier du systeme, depuis le dossier donne s'il en est
/// un, et rendre le dossier choisi ; aucun : on a annule. `Err` : le systeme rend ce qui n'est pas un dossier du disque.
///
/// Ce que fait « choisir un dossier », un geste de la fenêtre : `choisir_dossier`, offert seulement quand la fenêtre
/// Tauri l'a posé) : le sélecteur de dossier du système, ouvert sur le dossier donné s'il en est un ; le dossier
/// choisi, ou rien si l'on a annulé.
pub type ChoisirUnDossier = Arc<dyn Fn(Option<&Path>) -> R<Option<PathBuf>> + Send + Sync>;

/// CE QUE FAIT « ENREGISTRER SOUS » (Léandre, 17/12/2026, #997 : le téléchargement de la fenêtre rangeait le fichier
/// dans « Téléchargements » sans rien montrer ; « moi je préfère que l'on ouvre la boîte enregistrer sous ») : ouvrir la
/// boite du systeme, le nom du fichier propose, et rendre ou l'enregistrer ; aucun : on a annule.
pub type EnregistrerSous = Arc<dyn Fn(&str) -> R<Option<PathBuf>> + Send + Sync>;

/// UN ARGUMENT D'UN GESTE DE LA FENETRE (`window.pywebview.api.<nom>(...)`, poste en liste) : un texte, ou un oui-non.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Argument {
    Texte(String),
    OuiNon(bool),
}

/// Le texte `i` des arguments d'un geste, ou le refus du geste qui ne le porte pas.
fn texte(args: &[Argument], i: usize) -> R<&str> {
    match args.get(i) {
        Some(Argument::Texte(t)) => Ok(t),
        Some(Argument::OuiNon(_)) | None => Err(socle::refus!("Ce geste de la fenêtre attend un texte en argument {}.", i + 1)),
    }
}

/// Le oui-non `i` des arguments d'un geste, ou le refus du geste qui ne le porte pas.
fn oui_non(args: &[Argument], i: usize) -> R<bool> {
    match args.get(i) {
        Some(Argument::OuiNon(b)) => Ok(*b),
        Some(Argument::Texte(_)) | None => Err(socle::refus!("Ce geste de la fenêtre attend un oui ou un non en argument {}.", i + 1)),
    }
}

/// CE QUE REND UN GESTE DE LA FENETRE (`Fenetre::lanceur`), lu par la page comme une route : `ok` et ce que le geste dit,
/// ou son refus.
#[derive(Serialize)]
#[serde(untagged)]
enum Geste {
    /// Fait ; `recharger` : la fenetre revient sur `/`, le serveur sait quelle page montrer.
    Fait { ok: bool, recharger: bool },
    Dit { ok: bool, phrase: String },
    /// Le fichier enregistre ou la personne l'a choisi, et la phrase qui le dit ; aucune : on a annule.
    Enregistre {
        ok: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        phrase: Option<String>,
    },
    /// Le dossier choisi dans le selecteur du systeme ; aucun : on a annule.
    Dossier {
        ok: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        chemin: Option<String>,
    },
    Veille { ok: bool, etat: Box<EtatDeLaVeille> },
    Etape { ok: bool, etat: veille::EtapeDeLaVeille },
    /// Les routes que la ligne de commande a fait servir par la fenetre apres le numero que la page a vu
    /// (`Fenetre::de_la_ligne_de_commande`), et le dernier numero.
    Servies { ok: bool, dernier: u64, servies: Vec<RouteServie> },
    /// Le geste de l'agent que la page fait maintenant (`EcranPartage`), sous son numero.
    Ecran {
        ok: bool,
        numero: u64,
        #[serde(flatten)]
        geste: routes::mcp::GesteALEcran,
    },
    Refuse { ok: bool, refus: Refus },
}

/// L'ECRAN PARTAGE (Léandre, 12/12/2026 : « Tout ce qui est visible par l'agent est visible par l'utilisateur […] Tout ce
/// que fait l'utilisateur est visible par l'agent ») : l'agent (`routes::mcp`) regarde la page de cette fenetre, y clique et
/// y remplit des cases ; la page fait chacun de ses gestes et rend l'ecran en texte (`js/ecran-partage.js`). Un geste a la
/// fois : le suivant attend que la page ait rendu le precedent. Une page neuve (rechargee, ou la suivante) reprend le
/// geste pris par celle d'avant et pas encore rendu en regardant seulement : il ne se fait pas deux fois.
#[derive(Default)]
struct EcranPartage {
    dernier: u64,
    a_faire: Option<(u64, routes::mcp::GesteALEcran)>,
    pris: Option<GestePris>,
    rendus: std::collections::HashMap<u64, String>,
    /// La page qui suit l'ecran (son nom, tire a son ouverture) : celle d'avant cesse d'attendre.
    page: String,
}

/// LE GESTE DE L'AGENT QU'UNE PAGE A PRIS, et quand elle a fait signe pour la derniere fois qu'elle y travaille
/// (`ecran_travaille`) : une page qui se tait plus de `routes::mcp::SILENCE_DE_LA_PAGE` est partie.
struct GestePris {
    numero: u64,
    signe: Instant,
    /// Une page neuve l'a repris en regardant : celle qui l'avait pris est partie (le geste l'a rechargee, ou autre chose).
    repris: bool,
}

/// Ce que lit l'agent quand la page a change pendant son geste (`GestePris::repris`).
const PAGE_CHANGEE: &str = "La page s'est rechargée pendant le geste : voici l'écran qui en résulte ; regarder avant de recommencer si le geste n'y paraît pas.";

/// Le numero d'un geste de l'agent, tel que la page le rend.
fn numero_d_un_geste(t: &str) -> R<u64> {
    t.parse().map_err(|_| socle::refus!("Le numéro d'un geste de l'agent se lit en chiffres."))
}

/// CE QUE REND UN GESTE DU BANC D'ESSAI (`Fenetre::atelier`).
#[cfg(feature = "atelier")]
#[derive(Serialize)]
#[serde(untagged)]
enum Atelier {
    Etat {
        ok: bool,
        simule: bool,
        jour: socle::date::Jour,
        #[serde(with = "socle::paris::ecrit::seconde")]
        heure: socle::paris::Moment,
        secondes: socle::paris::Moment,
        scenario: Option<String>,
        compagnie: Option<String>,
        simulee: bool,
        ajoutee: bool,
    },
    Jour {
        ok: bool,
        jour: socle::date::Jour,
        #[serde(skip_serializing_if = "Option::is_none")]
        veille: Option<EtatDeLaVeille>,
    },
    Fait { ok: bool },
    Refuse { ok: bool, refus: Refus },
}

/// La charge du geste `jour` du banc.
#[cfg(feature = "atelier")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChargeJour {
    jour: socle::date::Jour,
}

/// UNE ROUTE QUE LA LIGNE DE COMMANDE A FAIT SERVIR PAR LA FENETRE (`Fenetre::de_la_ligne_de_commande`), qu'elle lise ou
/// qu'elle ecrive : la page la lit (`servies`) et la montre comme apres son propre clic sur ce geste (`js/carte.js`,
/// `montrerLaRouteServie`). La charge est sans ses secrets (`routes::demande_d_un_programme`).
#[derive(Clone, Serialize)]
struct RouteServie {
    numero: u64,
    route: &'static str,
    charge: Charge,
    reponse: RouteReponse,
}

/// Les routes que la ligne de commande a fait servir par la fenetre (`RouteServie`), numerotees depuis l'ouverture de la
/// fenetre : les plus vieilles partent. La page qui les suit (`page`, son nom) attend la suivante (`servies`).
#[derive(Default)]
struct Servies {
    dernier: u64,
    liste: std::collections::VecDeque<RouteServie>,
    page: String,
}

const SERVIES_GARDEES: usize = 50;

#[derive(Clone)]
enum Phase {
    Accueil,
    MotDePasse { racine: PathBuf, premiere: bool },
    Ouverte { racine: PathBuf, veille: Arc<Veille> },
}

pub struct Fenetre {
    jeton: socle::secret::Secret,
    /// Le port de la page : le cookie du jeton porte son nom (`jeton-<port>`), car un cookie ne connait pas le port --
    /// deux installations ouvertes dans le meme navigateur ne s'ecrasent pas leur jeton.
    port: u16,
    /// Le dossier de cette fenetre sur le poste (`instance::dossier_local`) : le jeton, le profil du navigateur, le
    /// journal d'avant toute compagnie.
    local: PathBuf,
    phase: Mutex<Phase>,
    temoin: Mutex<Instant>,
    journal: Mutex<Option<PathBuf>>,
    veille: std::time::Duration,
    /// Ce que fait « fermer » : arreter le processus (le navigateur), ou fermer la fenetre Tauri ; vrai si la fermeture
    /// est partie.
    pub fermer: Mutex<Option<Box<dyn Fn() -> bool + Send>>>,
    /// Le selecteur de dossier du systeme (la fenetre Tauri le pose) ; aucun : le navigateur, la demo, ou il n'y en a pas.
    pub choisir_un_dossier: Mutex<Option<ChoisirUnDossier>>,
    /// « Enregistrer sous » du systeme (la fenetre Tauri le pose) ; aucun : le fichier se telecharge.
    pub enregistrer_sous: Mutex<Option<EnregistrerSous>>,
    /// Les routes que la ligne de commande a fait servir par cette fenetre, pour la page (`Servies`).
    servies: Mutex<Servies>,
    servie: Condvar,
    /// L'ecran partage avec l'agent, et ce qui reveille ceux qui l'attendent.
    ecran: Mutex<EcranPartage>,
    ecran_change: Condvar,
}

/// La cle d'une compagnie dans la fenetre : son dossier resolu ; un dossier qui ne se resout plus (efface, deplace) se
/// nomme par son chemin, qui le designe encore.
fn cle_du_dossier(p: &Path) -> PathBuf {
    match disque::fichiers::resolu(p) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => p.to_path_buf(),
        Err(e) => {
            eprintln!("{}", socle::echec::du_disque(&p, &e).en_lignes());
            p.to_path_buf()
        }
    }
}


/// La version telle que la fenetre la montre : `JJ.MM.AAAA` (`VersionDuLogiciel::lue`) ; le fichier garde l'identifiant.
/// Le binaire de l'atelier n'est pas une version publiee : il dit de quelles sources il est fait (le commit, `build.rs`).
#[cfg(feature = "atelier")]
fn version() -> String {
    let commit = env!("PAIE_COMMIT");
    if commit.is_empty() {
        "de développement".to_string()
    } else {
        format!("de développement, {}", commit)
    }
}

#[cfg(not(feature = "atelier"))]
fn version() -> String {
    match compagnie::maj::courante(&installation::logiciel()) {
        Ok(v) => v.lue(),
        Err(e) => format!("illisible ({})", e.phrase),
    }
}

fn ressources() -> PathBuf {
    installation::logiciel().join("interface")
}

/// Douze caracteres qui changent des qu'une feuille ou un script change : la fenetre ne garde rien de perime.
/// Tous les `.css` et `.js` de `interface/` et de `interface/js/`, tries par nom : la meme empreinte d'un
/// lancement a l'autre. Le nom entre dans le condensat avec le contenu.
fn empreinte() -> String {
    use sha2::{Digest, Sha256};
    use std::sync::OnceLock;
    /// La date et la taille d'un fichier, ou ce qui l'empeche de se lire.
    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
    enum Signature {
        Lue(Option<(u128, u64)>),
        Illisible(String),
    }
    let mut noms: Vec<(String, Signature)> = Vec::new();
    // Un dossier qui ne se lit pas entre dans l'empreinte par son erreur : la page se refera quand il se lira.
    const DOSSIERS: [&str; 2] = ["", "js"];
    for dossier in DOSSIERS {
        let it = match std::fs::read_dir(ressources().join(dossier)) {
            Ok(it) => it,
            Err(e) => {
                noms.push((format!("{}/", dossier), Signature::Illisible(e.to_string())));
                continue;
            }
        };
        for e in it {
            // Une entree qui ne se lit pas entre dans l'empreinte par son erreur, comme son dossier.
            let e = match e {
                Ok(e) => e,
                Err(x) => {
                    noms.push((format!("{}/", dossier), Signature::Illisible(x.to_string())));
                    continue;
                }
            };
            let nom = e.file_name().to_string_lossy().into_owned();
            let fichier = match e.file_type() {
                Ok(t) => t.is_file(),
                Err(x) => {
                    noms.push((format!("{}/{}", dossier, nom), Signature::Illisible(x.to_string())));
                    continue;
                }
            };
            if fichier && (nom.ends_with(".css") || nom.ends_with(".js")) {
                let nom = if dossier.is_empty() { nom } else { format!("{}/{}", dossier, nom) };
                let sig = match disque::fichiers::signature(&ressources().join(&nom)) {
                    Ok(s) => Signature::Lue(s),
                    Err(e) => Signature::Illisible(e.en_lignes()),
                };
                noms.push((nom, sig));
            }
        }
    }
    noms.sort();
    // LE CONTENU NE SE RELIT QUE S'IL A CHANGE : la date et la taille de chaque fichier suffisent a savoir
    // que rien n'a bouge depuis la derniere page -- la relecture et le condensat de 800 Ko a chaque `GET /` coutaient.
    static DERNIERE: OnceLock<Mutex<Option<(Vec<(String, Signature)>, String)>>> = OnceLock::new();
    let memo = DERNIERE.get_or_init(|| Mutex::new(None));
    if let Some((vus, e)) = tenu(memo).as_ref() {
        if *vus == noms {
            return e.clone();
        }
    }
    let mut h = Sha256::new();
    for (nom, _) in &noms {
        h.update(nom.as_bytes());
        h.update([0u8]);
        match disque::fichiers::octets(ressources().join(nom)) {
            Ok(o) => {
                h.update((o.len() as u64).to_le_bytes());
                h.update(&o);
            }
            Err(e) => h.update(e.to_string().as_bytes()),
        }
    }
    let e: String = h.finalize().iter().take(6).map(|b| format!("{:02x}", b)).collect();
    *tenu(memo) = Some((noms, e.clone()));
    e
}

/// Un fichier de la page (`interface/`), servi tel quel. Le chemin arrive decode : il n'est pris que s'il est fait de
/// noms ordinaires (ni `..`, ni `.`, ni racine, ni lecteur, ni `\`, ni `:`), d'une extension connue, et si, resolu,
/// il est un fichier SOUS `interface/`. Tout le reste est un 404 (`Ok(None)`) ; un fichier qui est la mais ne se lit
/// pas, l'erreur du disque.
fn fichier_de_la_page(chemin: &str) -> R<Option<(Vec<u8>, &'static str)>> {
    use std::path::Component;
    let Some(rel) = chemin.strip_prefix('/') else { return Ok(None) };
    if rel.is_empty() || rel.contains('\\') || rel.contains(':') || rel.contains('\0') {
        return Ok(None);
    }
    if rel.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
        return Ok(None);
    }
    let rel = Path::new(rel);
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Ok(None);
    }
    let mime = match rel.extension().and_then(|e| e.to_str()) {
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("html") => "text/html; charset=utf-8",
        _ => return Ok(None),
    };
    let present = |p: &Path| match disque::fichiers::resolu(p) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(socle::echec::du_disque(&p, &e)),
    };
    let Some(racine) = present(&ressources())? else { return Ok(None) };
    let Some(vrai) = present(&racine.join(rel))? else { return Ok(None) };
    if !vrai.starts_with(&racine) || !vrai.is_file() {
        return Ok(None);
    }
    disque::fichiers::octets(&vrai).map(|o| Some((o, mime))).map_err(|e| socle::echec::du_disque(&vrai, &e))
}

/// Le jeton de cette fenetre, tire une fois et garde dans son dossier sur le poste (`instance::dossier_local`), ou la
/// ligne de commande le lit pour lui confier ses routes (`routes::service`). Un jeton garde d'une autre forme se tire a
/// neuf. UN TIRAGE QUI ECHOUE REFUSE : la fenetre ne demarre pas avec un jeton previsible.
fn jeton(local: &Path) -> R<socle::secret::Secret> {
    if let Some(j) = instance::jeton_garde(local)? {
        return Ok(j);
    }
    let p = local.join(instance::JETON_DE_LA_FENETRE);
    let mut o = [0u8; 24];
    getrandom::fill(&mut o).map_err(|e| socle::refus!("Le jeton de la fenetre ne se tire pas au hasard : {}", e))?;
    let j: String = o.iter().map(|b| format!("{:02x}", b)).collect();
    std::fs::create_dir_all(local).map_err(|e| socle::echec::du_disque(local, &e))?;
    std::fs::write(&p, &j).map_err(|e| socle::echec::du_disque(&p, &e))?;
    Ok(socle::secret::Secret::nouveau(j))
}

/// Un JSON posé dans un `<script>` de la page, en donnée ou en littéral JS : rien ne peut y fermer la balise.
fn json_dans_la_page(v: &impl serde::Serialize) -> String {
    socle::ecriture::json_en_ligne(v).replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026")
}

/// LA CALE d'une page, la meme pour toutes (`CALE`) : son jeton, les gestes de la fenetre qu'elle a (`noms`), et les mots
/// et phrases qu'elle ne fait que montrer.
fn cale(jeton: &socle::secret::Secret, noms: &[&str]) -> String {
    CALE.replace("{{JETON}}", jeton.devoiler())
        .replace("{{NOMS}}", &socle::ecriture::json_en_ligne(noms))
        .replace("{{ATTENDENT}}", &socle::ecriture::json_en_ligne(GESTES_QUI_ATTENDENT))
        .replace("{{EMPREINTE}}", &empreinte())
        .replace("{{PHRASES}}", &json_dans_la_page(&PHRASES_DE_LA_FENETRE))
        .replace("{{MOTS}}", &json_dans_la_page(&routes::ouverture::mots_de_la_page()))
}

fn page(corps: &str, jeton: &socle::secret::Secret, noms: &[&str]) -> String {
    // Ce que l'accueil et les pages du mot de passe disent : les phrases de la fenetre (`{{P:...}}`), la page n'en ecrit aucune.
    let corps = PHRASES_DE_L_ACCUEIL.iter().fold(corps.to_string(), |c, (cle, phrase)| c.replace(&format!("{{{{P:{}}}}}", cle), phrase));
    // Le cadre autour ; ses marques se remplacent en lui seul. La version se lit au pied (`maj::Recherche::etat`).
    let corps = format!(
        "{}{}{}",
        CADRE_HAUT.replace("{{EMPREINTE}}", &empreinte()),
        corps,
        CADRE_BAS.replace("{{EMPREINTE}}", &empreinte()).replace("{{AUTEUR}}", &json_dans_la_page(&compagnie::auteur::auteur()))
    );
    format!(
        "<!doctype html>\n<html lang=\"fr\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><title>PuppetPaie</title>\n{}</head><body>\n{}\n</body></html>",
        cale(jeton, noms),
        corps
    )
}

/// L'accueil : son gabarit ; ses tuiles, et la question de garder les compagnies creees en demo, sont
/// l'ecran que rend la route `compagnies`, que la page pose (`js/avance.js`). La version se lit au pied
/// (`maj::Recherche::etat`) ; sous le nom, ce que la demo en ligne dit d'elle-meme.
fn page_accueil() -> String {
    let en_ligne = compagnie::demo::dans_le_navigateur();
    ACCUEIL.replace("{{EMPREINTE}}", &empreinte()).replace("{{SOUS_TITRE}}", if en_ligne { "des compagnies fictives, et rien ne part" } else { "" })
}

/// La couleur de la compagnie, posee dans sa page ; la copie de developpement garde celle de la charte.
fn style_de_la_compagnie(racine: &Path) -> R<String> {
    Ok(if installation::est_copie(racine) { String::new() } else { format!("<style>:root {{ --compagnie: {}; }}</style>", installation::couleur(racine)?) })
}

/// LA PAGE DE LA CONVENTION (`convention.html`), ouverte a cote du logiciel : la reponse de la route `convention`, posee
/// dans la page, que `js/convention.js` dessine. La page n'appelle aucune route : elle n'a ni jeton ni porte vers le
/// moteur, et chaque lien qu'elle montre est l'adresse d'une autre page de la convention
/// (`droit::texte_de_convention::adresse`).
fn page_de_la_convention(racine: &Path, reponse: &RouteReponse) -> R<String> {
    let chemin = ressources().join("convention.html");
    let brut = disque::fichiers::texte(&chemin).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
    Ok(brut
        .replace("{{EMPREINTE}}", &empreinte())
        .replace("{{STYLE_COMPAGNIE}}", &style_de_la_compagnie(racine)?)
        .replace("{{REPONSE}}", &json_dans_la_page(reponse)))
}

/// La page du logiciel, telle que la fenetre la recoit (publique pour `tests/interface_fichiers.rs`).
pub fn page_logiciel(racine: &Path, jeton: &socle::secret::Secret, noms: &[&str]) -> R<String> {
    let brut = disque::fichiers::texte(ressources().join("index.html")).map_err(|e| socle::echec::du_disque(&ressources().join("index.html"), &e))?;
    let copie = installation::est_copie(racine);
    let mut p = brut
        .replace("{{JETON}}", jeton.devoiler())
        .replace("{{EMPREINTE}}", &empreinte())
        .replace("{{COPIE}}", if copie { "1" } else { "" })
        .replace("{{COPIE_TEXTE}}", &installation::texte_copie(racine)?)
        .replace("{{STYLE_COMPAGNIE}}", &style_de_la_compagnie(racine)?)
        .replace("{{PHRASES}}", &socle::ecriture::json_en_ligne(&PHRASES_DE_LA_FENETRE))
        // La version se lit a cote de « Logiciel a jour » (`maj::Recherche::etat`) ; sous le nom, la demo seule.
        .replace("{{VERSION_DITE}}", if compagnie::demo::dans_le_navigateur() { "d&eacute;mo" } else { "" });
    let cale = cale(jeton, noms);
    // Avant le PREMIER script de la page (`/js/montrer.js`, puis `/js/tuyau.js`, qui definit `api`) : la cale doit exister
    // avant eux.
    p = p.replacen("<script src=\"/js/", &format!("{}<script src=\"/js/", cale), 1);
    Ok(p)
}

impl Fenetre {
    pub fn nouvelle(veille: std::time::Duration, local: PathBuf, port: u16) -> R<Arc<Fenetre>> {
        Ok(Arc::new(Fenetre {
            jeton: jeton(&local)?,
            port,
            local,
            phase: Mutex::new(Phase::Accueil),
            temoin: Mutex::new(Instant::now()),
            journal: Mutex::new(None),
            veille,
            fermer: Mutex::new(None),
            choisir_un_dossier: Mutex::new(None),
            enregistrer_sous: Mutex::new(None),
            servies: Mutex::new(Servies::default()),
            servie: Condvar::new(),
            ecran: Mutex::new(EcranPartage::default()),
            ecran_change: Condvar::new(),
        }))
    }

    pub fn ecrire(&self, texte: &str) {
        // Aucune compagnie ouverte encore : le journal de la fenetre est dans son dossier sur le poste.
        let chemin = match tenu(&self.journal).clone() {
            Some(j) => j,
            None => self.local.join("interface.log"),
        };
        // Le journal de la fenetre n'a personne a qui dire qu'il ne s'ecrit pas : l'echec se note (`echec::noter_echec`,
        // que les incidents lisent), et la fenetre continue.
        if let Err(e) = ajouter_au_journal(&chemin, texte) {
            socle::echec::noter_echec(Some(socle::echec::Classe::du_disque(&e)), &format!("Le journal de la fenêtre ne s'écrit pas ({}) : {}", chemin.display(), e));
        }
    }

    fn phase(&self) -> Phase {
        tenu(&self.phase).clone()
    }

    /// La phase change. La compagnie qu'on quitte arrete sa veille.
    fn poser_phase(&self, p: Phase) {
        let avant = std::mem::replace(&mut *tenu(&self.phase), p);
        if let Phase::Ouverte { veille, .. } = avant {
            veille.arreter();
        }
    }

    /// Le dossier de cette fenetre sur le poste (`instance::dossier_local`).
    pub fn dossier_local(&self) -> &Path {
        &self.local
    }

    /// UN ECHEC DE LA FENETRE DU POSTE (`fenetre/src/main.rs` : une fenetre qui ne s'ouvre pas), que sa sortie d'erreur ne
    /// porte a personne sous Windows : il va au journal des incidents de la compagnie ouverte, comme le refus d'une route
    /// (`compagnie::incidents::depuis_exception`), et de la chez l'editeur ; sans compagnie ouverte, dans la memoire du
    /// diagnostic, qui part avec le prochain incident (`compagnie::diagnostic::noter_moteur`). `ou` : l'endroit qui echoue.
    pub fn noter_un_echec_de_la_fenetre(&self, ou: &str, message: &str) {
        eprintln!("{}", message);
        match self.phase() {
            Phase::Ouverte { racine, .. } => {
                if let Err(e) = routes::marche(|| compagnie::incidents::depuis_exception(&racine, None, message, Some(compagnie::incidents::LOGICIEL), ou, (), None)) {
                    compagnie::diagnostic::noter_moteur(&format!("{} (le journal des incidents ne l'a pas noté : {})", message, e.phrase));
                }
            }
            Phase::Accueil | Phase::MotDePasse { .. } => compagnie::diagnostic::noter_moteur(message),
        }
    }

    /// Le nom du cookie du jeton : un par port (un cookie ne distingue pas les ports d'un meme hote).
    fn nom_du_cookie(&self) -> String {
        format!("jeton-{}", self.port)
    }

    /// Les secondes depuis la derniere requete autorisee (le guet du navigateur : plus de page, plus de serveur).
    pub fn silence(&self) -> Duration {
        tenu(&self.temoin).elapsed()
    }

    /// La compagnie choisie devient celle de la fenetre ; une fictive s'ouvre sans mot de passe.
    fn prendre(&self, racine: PathBuf) -> R<()> {
        // Aucune variable du processus ne dit la compagnie : chaque route la recoit (`--racine`, `o["racine"]`,
        // le `Contexte`), et la fenetre pourra en servir plusieurs a la fois.
        let journal = JOURNAL_INTERFACE.dans(&racine);
        if let Some(d) = journal.parent() {
            std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(d, &e))?;
        }
        std::fs::write(&journal, "").map_err(|e| socle::echec::du_disque(&journal, &e))?;
        *tenu(&self.journal) = Some(journal);
        self.ecrire(&format!("Compagnie : {}\n", racine.display()));
        if compagnie::demo::dans_le_navigateur() || installation::est_fictive(&racine)? {
            self.ouvrir(racine)?;
            return Ok(());
        }
        let coffre = compagnie::coffre::Coffre::du_poste(&racine);
        let exigee = coffre.ouverture_exigee()?;
        // UNE SEANCE EST OUVERTE pour cette compagnie (par la fenetre, ou par la ligne de commande) : elle s'ouvre sans
        // redemander le mot de passe, une seule seance pour toutes les mains.
        if let (true, Some(m)) = (exigee, coffre.ouverture_gardee()?) {
            coffre.tenir_ouvert(&m)?;
            self.ecrire("Ouverte par la seance en cours.\n");
            self.ouvrir(racine)?;
            return Ok(());
        }
        self.poser_phase(Phase::MotDePasse { racine, premiere: !exigee });
        Ok(())
    }

    /// LA FENETRE LACHE LA COMPAGNIE `racine`, qui va etre supprimee ou deplacee (`suppression.rs`) : ouverte, sa veille
    /// s'arrete (le tour en cours se finit) et l'on revient a l'accueil, son journal n'est plus celui de la fenetre ; sa
    /// file quitte le fil des calculs (le calcul en cours se finit). Ensuite rien de la fenetre n'ecrit plus dans son
    /// dossier, et rien ne la refait apparaitre.
    fn lacher(&self, racine: &Path) -> R<()> {
        let cle = cle_du_dossier(racine);
        // D'ABORD L'ACCUEIL, avant toute attente : la page ne sert plus aucune route de cette compagnie, et sa veille ne
        // commence plus de tour.
        let veille = match self.phase() {
            Phase::Ouverte { racine: r, veille, .. } if cle_du_dossier(&r) == cle => {
                self.poser_phase(Phase::Accueil);
                Some(veille)
            }
            _ => None,
        };
        // Un envoi en fond ecrit dans ce dossier : il va au bout avant que la compagnie s'en aille, et rien de neuf ne part.
        routes::envois_en_fond::lacher(racine)?;
        if let Some(v) = veille {
            v.arreter_et_attendre();
        }
        // Le coffre se referme une fois la veille arretee : un tour en cours le lisait encore.
        compagnie::coffre::Coffre::du_poste(racine).lacher_ouvert()?;
        // Le journal de la fenetre est celui de la derniere compagnie ouverte, meme revenu a l'accueil : il ne doit plus
        // recreer son dossier.
        {
            let mut journal = tenu(&self.journal);
            if journal.as_ref().is_some_and(|j| j.starts_with(racine) || j.starts_with(&cle)) {
                *journal = None;
            }
        }
        Ok(())
    }

    fn ouvrir(&self, racine: PathBuf) -> R<()> {
        // La mise a jour ne se fait pas ici : le logiciel la cherche au lancement (`maj::chercher_en_fond`) et l'applique
        // au lancement suivant, avant toute fenetre (`maj::au_lancement`), sans qu'aucune compagnie soit ouverte.
        // Les envois partis en fond de la compagnie : la veille les dit dans le bandeau ; gardes quand la compagnie se
        // ferme et se rouvre (`routes::envois_en_fond`).
        let veille = Veille::nouvelle(&racine, self.veille, routes::envois_en_fond::de_la_compagnie(&racine)?);
        veille.demarrer();
        // Une seance d'avant fermee sans prevenir, dont la compagnie n'etait plus la au lancement : elle se note dans
        // celle-ci (`compagnie::fermeture`). Une note qui ne s'ecrit pas ne ferme pas la compagnie : elle se dit au journal,
        // et attend la suivante.
        if let Err(e) = compagnie::fermeture::noter_la_precedente(&racine) {
            self.ecrire(&format!("La fermeture inattendue d'avant ne se note pas : {}\n", e.phrase));
        }
        self.poser_phase(Phase::Ouverte { racine, veille });
        Ok(())
    }

    fn autorise(&self, r: &Requete) -> bool {
        let fourni = r.param(JETON).map(String::from).or_else(|| r.entete("x-jeton").map(String::from)).or_else(|| r.cookie(&self.nom_du_cookie()));
        let ok = fourni.is_some_and(|f| self.jeton.egal_a(&f));
        if ok {
            *tenu(&self.temoin) = Instant::now();
        }
        ok
    }

    /// FERMER LE LOGICIEL : par son bouton, pour redemarrer a la mise a jour, ou par la croix de la fenetre Tauri
    /// (`fenetre/src/main.rs`) -- un seul chemin. Un envoi parti en fond va d'abord au bout
    /// (`envois_en_fond::fermer_apres_les_envois`, que le bandeau dit), jamais coupe au milieu, et la version neuve ne
    /// s'installe qu'apres lui.
    pub fn fermer_le_logiciel(&self) {
        // FERMER LA FENETRE FERME LA SEANCE, pour toutes les mains, comme revenir a l'accueil : la rouvrir, ici ou en ligne
        // de commande, redemande le mot de passe. Une seance qui ne s'efface pas se note ; elle finit a son heure.
        self.fermer_apres_les_envois(|| {
            if let Phase::Ouverte { racine, .. } = self.phase() {
                if let Err(e) = compagnie::coffre::Coffre::du_poste(&racine).oublier_ouverture_gardee() {
                    self.ecrire(&format!("La seance ne s'efface pas : {}\n", e.phrase));
                }
            }
        });
    }

    /// LA FIN QUE LE SYSTEME DEMANDE (SIGTERM : l'arret du poste, la fin de la session) est une fermeture voulue : par le
    /// seul chemin (`fermer_le_logiciel`) quand la fermeture est posee ; avant elle (la fenetre s'ouvre encore), le
    /// temoin part et le processus s'arrete, comme le signal le demande. Sous Windows, la fin de la session arrive a la
    /// fenetre Tauri (`fenetre/src/main.rs`, `RunEvent::Exit`).
    #[cfg(unix)]
    fn a_la_fin_demandee(&self) {
        if tenu(&self.fermer).is_some() {
            self.fermer_le_logiciel();
            return;
        }
        if let Err(e) = compagnie::fermeture::fermer_proprement() {
            self.ecrire(&format!("Le témoin de la séance ne s'efface pas : {}\n", e.phrase));
        }
        std::process::exit(0);
    }

    /// Fermer, apres les envois en vol, puis `avant` (quitter la compagnie : sa veille dit l'attente dans le bandeau
    /// jusque-la). Sans fermeture posee, ou si elle ne part pas, rien ne s'est ferme : les envois repartent.
    fn fermer_apres_les_envois(&self, avant: impl FnOnce()) {
        routes::envois_en_fond::fermer_apres_les_envois(|| {
            avant();
            match tenu(&self.fermer).as_ref() {
                Some(f) => f(),
                None => false,
            }
        });
    }

    /// LES GESTES DU BANC D'ESSAI (l'atelier seulement ; `atelier/outils/banc/`) : `/atelier/<geste>`, avec le jeton.
    /// - `etat` : le jour simule, le scenario, la compagnie ouverte ;
    /// - `jour` `{"jour": "AAAA-MM-JJ"}` : le calendrier avance jusqu'a ce jour, 9 h (Paris) ; puis, si une compagnie est
    ///   ouverte, un passage de la veille, comme a l'ouverture : l'horloge d'une fictive aux envois simules joue ce qui
    ///   etait du, les retours des depots joues reviennent. Rend ce que la veille a fait ;
    /// - `simuler` : la compagnie ouverte, une fictive ajoutee par le « + », devient une fictive aux envois simules
    ///   (`scenario::rendre_simulee`).
    #[cfg(feature = "atelier")]
    fn atelier(&self, geste: &str, corps: &[u8]) -> R<Atelier> {
        let phase = self.phase();
        let ouverte = match &phase {
            Phase::Ouverte { racine, .. } => Some(racine.clone()),
            _ => None,
        };
        let enr = routes::scenario::enregistreur_actif();
        match geste {
            "etat" => Ok(Atelier::Etat {
                ok: true,
                simule: socle::temps::simule(),
                jour: socle::temps::jour_de_paris(),
                heure: socle::temps::secondes().a_la_seconde(),
                secondes: socle::temps::secondes(),
                scenario: enr.map(|e| e.dossier().display().to_string()),
                compagnie: ouverte.as_ref().map(|r| r.display().to_string()),
                simulee: ouverte.as_deref().map(compagnie::demo::branchement).transpose()?.is_some_and(|b| b.joue()),
                ajoutee: ouverte.as_deref().map(installation::est_ajoutee).transpose()?.is_some_and(|a| a),
            }),
            "jour" => {
                if !socle::temps::simule() {
                    return Err(socle::echec::refus("Le temps n'est pas simulé : relancer la fenêtre en lui donnant un jour."));
                }
                let texte = std::str::from_utf8(corps).map_err(|e| socle::echec::refus(e.to_string()))?;
                let ChargeJour { jour } = socle::forme::lire_texte(texte, "Il faut {\"jour\": \"AAAA-MM-JJ\"}.")?;
                let instant = socle::paris::Moment::a_paris(jour, const { socle::paris::HeureDuJour::a(9, 0) }).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?;
                if instant <= socle::temps::secondes() {
                    return Err(socle::refus!("Le {} n'est pas apres l'instant simule ({}) : le calendrier n'avance que vers demain.", jour.iso(), socle::paris::ecrit::seconde::texte(socle::temps::secondes())));
                }
                socle::temps::couler_depuis(instant);
                if let Some(e) = enr {
                    // La compagnie ouverte passe sa veille : l'horloge joue dans la route `ouverture` qui suit, et
                    // seulement la (`scenario::rejouer`).
                    use routes::scenario::{Genre, Geste};
                    e.geste(|| Ok(((), Geste { jour: Some(jour), veille: ouverte.is_some().then_some(true), ..Geste::du_banc(Genre::Jour) })))?;
                }
                self.ecrire(&format!("Banc d'essai : le calendrier avance au {}.\n", jour.iso()));
                let veille = match phase {
                    Phase::Ouverte { veille, .. } => Some(veille.tour(false, false)),
                    Phase::Accueil | Phase::MotDePasse { .. } => None,
                };
                Ok(Atelier::Jour { ok: true, jour, veille })
            }
            "simuler" => {
                let racine = ouverte.ok_or_else(|| socle::echec::refus("Aucune compagnie n'est ouverte."))?;
                use routes::scenario::{Genre, Geste};
                // Rendre la compagnie simulee ecrit dans son dossier : une marche, prise sous le tour de l'enregistreur,
                // dans le meme ordre que ses routes et son fond (`routes::scenario::Enregistreur`).
                match enr {
                    Some(e) => e.geste(|| routes::marche(|| {
                        routes::scenario::rendre_simulee(&racine)?;
                        Ok(((), Geste { compagnie: Some(e.compagnie(&racine)?), ..Geste::du_banc(Genre::Simuler) }))
                    }))?,
                    None => routes::marche(|| routes::scenario::rendre_simulee(&racine))?,
                }
                self.ecrire("Banc d'essai : la compagnie devient une fictive aux envois simules.\n");
                Ok(Atelier::Fait { ok: true })
            }
            _ => Err(socle::refus!("Geste d'atelier inconnu : {}.", geste)),
        }
    }

    /// UNE ROUTE DE L'INSTALLATION, demandee par la page (`routes::accueil`). La fenetre n'y ajoute que ce qui la regarde :
    /// avant que les compagnies creees en demo soient gardees ou supprimees, elle lache ce qu'elle en tient (`lacher`).
    fn route_de_l_installation(&self, nom: Route, charge: &Charge) -> RouteReponse {
        let inst = installation::base();
        // On ne lache que ce qui s'en va, une fois decide qu'il s'en va (`accueil::garder_ou_supprimer`, compagnie par
        // compagnie : une compagnie gardee avant qu'elle change de dossier, une supprimee apres sa preuve) ; une
        // compagnie nommee nulle part reste, avec ses envois. Un echec a la lacher se dit pour elle.
        if nom == Route::CompagniesGarder {
            return routes::garde_dans_la_fenetre(nom, || {
                routes::marche(|| {
                    let rendu = charge.lire::<routes::accueil::ChargeGarder>().map_err(|e| routes::case_nommee(nom, e)).and_then(|c| routes::accueil::garder_ou_supprimer(&inst, c, &|r| self.lacher(r)));
                    RouteReponse::de(nom, rendu)
                })
            });
        }
        // Un deplacement demande part au relais, et le logiciel se ferme comme par sa croix : ses envois en vol vont
        // d'abord au bout (le relais n'attend la fin de la fenetre qu'un temps borne), puis le relais se lance et la
        // fenetre se ferme ; il attend sa fin, deplace, et rouvre la fenetre au nouvel endroit (`compagnie::deplacement`).
        // Le relais qui ne se lance pas : la fenetre reste ouverte, et la route le refuse.
        if nom == Route::LogicielDeplacer {
            let rendu = api::route_de_l_installation(nom, charge);
            if !rendu.est_rendue() || !compagnie::deplacement::une_demande_attend(&inst) {
                return rendu;
            }
            self.ecrire("Le logiciel se fermera pour se deplacer, ses envois finis.\n");
            let pas_parti = std::cell::RefCell::new(None);
            routes::envois_en_fond::fermer_apres_les_envois(|| match compagnie::deplacement::lancer_s_il_est_demande(&inst) {
                Ok(true) => {
                    self.poser_phase(Phase::Accueil);
                    tenu(&self.fermer).as_ref().is_some_and(|f| f())
                }
                Ok(false) => false,
                Err(e) => {
                    *pas_parti.borrow_mut() = Some(e);
                    false
                }
            });
            return match pas_parti.into_inner() {
                Some(e) => RouteReponse::de(nom, Err(e.reclasser(Classe::Refuse))),
                None => rendu,
            };
        }
        api::route_de_l_installation(nom, charge)
    }

    /// Les gestes de la fenetre qu'une page voit : les siens (`de_la_page`), le selecteur de dossier quand la fenetre en
    /// a un, et « Enregistrer sous » dans la page d'une compagnie (`d_une_compagnie`) quand elle l'a. Dans
    /// l'onglet du navigateur (la demo, `wasm32-wasip1`), un seul fil : un geste qui attend un autre fil
    /// (`GESTES_QUI_ATTENDENT`) y arreterait le moteur, et l'onglet ne l'offre pas.
    fn noms(&self, de_la_page: &[&'static str], d_une_compagnie: bool) -> Vec<&'static str> {
        let mut noms: Vec<&'static str> =
            de_la_page.iter().copied().filter(|n| !(cfg!(target_family = "wasm") && GESTES_QUI_ATTENDENT.contains(n))).collect();
        if tenu(&self.choisir_un_dossier).is_some() {
            noms.push(CHOISIR_DOSSIER);
        }
        if d_une_compagnie && tenu(&self.enregistrer_sous).is_some() {
            noms.push(ENREGISTRER_SOUS);
        }
        noms
    }

    /// Les gestes de la fenetre elle-meme (`window.pywebview.api.<nom>(...)`, `NOMS_ACCUEIL`, `NOMS_LOGICIEL`).
    fn lanceur(&self, nom: &str, args: &[Argument]) -> Geste {
        match self.geste(nom, args) {
            Ok(g) => g,
            Err(e) => Geste::Refuse { ok: false, refus: Refus::de(None, e.reclasser(Classe::Refuse)) },
        }
    }

    fn geste(&self, nom: &str, args: &[Argument]) -> R<Geste> {
        let fait = |recharger: bool| Geste::Fait { ok: true, recharger };
        match (nom, self.phase()) {
            ("choisir", Phase::Accueil) => {
                let r = installation::racine_choisie(&installation::base(), &installation::IdDeCompagnie::lire(texte(args, 0)?)?)?;
                self.prendre(r)?;
                Ok(fait(true))
            }
            ("verifier", Phase::MotDePasse { racine, .. }) => {
                let motdepasse = &socle::secret::Secret::nouveau(texte(args, 0)?);
                // Le coffre reste ouvert tant que la compagnie l'est : ses routes et sa veille relevent, deposent et
                // sauvegardent sans redemander le mot de passe (un acte reel le redemande toujours).
                let coffre = compagnie::coffre::Coffre::du_poste(&racine);
                if !coffre.verifier_ouverture(motdepasse)? {
                    return Err(socle::echec::refus("Mot de passe refusé."));
                }
                coffre.tenir_ouvert(motdepasse)?;
                compagnie::demande::garder_la_seance(&racine, motdepasse)?;
                self.ouvrir(racine)?;
                Ok(fait(true))
            }
            // LA PAGE DE L'ACCUEIL SUIT LA LIGNE DE COMMANDE : quand une route de la ligne de commande a fait prendre une
            // compagnie a la fenetre (`de_la_ligne_de_commande`), la page revient sur `/`, qui montre son mot de passe ou
            // la compagnie.
            ("ligne_de_commande", phase) => Ok(fait(!matches!(phase, Phase::Accueil))),
            ("accueil", phase) => {
                // La compagnie quittee referme son coffre et sa seance, pour toutes les mains, sa veille arretee d'abord
                // (un tour en cours le lit) : la rouvrir, ici ou en ligne de commande, redemande le mot de passe.
                if let Phase::Ouverte { racine, veille, .. } = phase {
                    veille.arreter_et_attendre();
                    let coffre = compagnie::coffre::Coffre::du_poste(&racine);
                    coffre.lacher_ouvert()?;
                    coffre.oublier_ouverture_gardee()?;
                }
                self.ecrire("Retour a l'accueil.\n");
                self.poser_phase(Phase::Accueil);
                Ok(fait(true))
            }
            ("fermer", _) => {
                self.fermer_le_logiciel();
                Ok(fait(false))
            }
            // LES GESTES DU POSTE (`poste.rs`) : ouvrir ce qu'une route a rendu (un chemin).
            ("ouvrir", Phase::Ouverte { racine, .. }) => {
                let phrase = poste::ouvrir_pour_la_page(&racine, texte(args, 0)?, oui_non(args, 1)?)?;
                Ok(Geste::Dit { ok: true, phrase })
            }
            // A l'accueil : le seul dossier que la route rend (« Le logiciel sur ce poste ») est celui de l'installation, et
            // seul lui s'ouvre ; tout autre chemin se refuse (l'explorateur lancerait un programme qu'on lui donne).
            ("ouvrir", Phase::Accueil) => {
                let base = installation::base();
                let [Argument::Texte(chemin), Argument::OuiNon(false)] = args else {
                    return Err(socle::echec::refus("À l'accueil, ce geste de la fenêtre n'ouvre que le dossier du logiciel."));
                };
                if Path::new(chemin.trim()) != base {
                    return Err(socle::echec::refus_avec(
                        "À l'accueil, seul le dossier du logiciel s'ouvre.",
                        socle::echec::Lieu { chemin: Some(chemin.clone()), ..Default::default() },
                    ));
                }
                Ok(Geste::Dit { ok: true, phrase: poste::ouvrir(&base)? })
            }
            // L'ECRAN PARTAGE (`EcranPartage`) : la page attend le geste suivant de l'agent ; une page neuve reprend en
            // regardant celui que la precedente a pris sans le rendre, et la precedente cesse d'attendre.
            ("ecran_attendre", _) => {
                let page = texte(args, 0)?;
                let mut e = tenu(&self.ecran);
                if e.page != page {
                    e.page = page.to_string();
                    self.ecran_change.notify_all();
                    if let Some(p) = e.pris.as_mut() {
                        p.signe = Instant::now();
                        p.repris = true;
                        return Ok(Geste::Ecran { ok: true, numero: p.numero, geste: routes::mcp::GesteALEcran::Regarder });
                    }
                }
                // L'attente est courte, et la page la redemande : celle d'un onglet ferme ne tient pas plus longtemps, et
                // ne prend pas un geste que personne ne ferait.
                let debut = Instant::now();
                loop {
                    if e.page != page {
                        return Err(socle::echec::refus("Une autre page suit l'écran."));
                    }
                    if let Some((numero, geste)) = e.a_faire.take() {
                        e.pris = Some(GestePris { numero, signe: Instant::now(), repris: false });
                        return Ok(Geste::Ecran { ok: true, numero, geste });
                    }
                    let Some(reste) = routes::mcp::ATTENTE_D_UN_GESTE.checked_sub(debut.elapsed()) else { return Ok(fait(false)) };
                    e = repris(self.ecran_change.wait_timeout(e, reste)).0;
                }
            }
            // La page fait signe qu'elle travaille encore au geste qu'elle a pris.
            ("ecran_travaille", _) => {
                let numero = numero_d_un_geste(texte(args, 0)?)?;
                if let Some(p) = tenu(&self.ecran).pris.as_mut().filter(|p| p.numero == numero) {
                    p.signe = Instant::now();
                }
                Ok(fait(false))
            }
            // L'ecran rendu va a l'agent qui l'attend : celui du geste pris. Un rendu que plus personne n'attend (l'agent a
            // conclu que la page etait partie, ou une page neuve l'a deja rendu) ne se garde pas.
            ("ecran_rendre", _) => {
                let numero = numero_d_un_geste(texte(args, 0)?)?;
                let ecran = texte(args, 1)?.to_string();
                let mut e = tenu(&self.ecran);
                if let Some(p) = e.pris.take_if(|p| p.numero == numero) {
                    // L'agent sait que la page a change pendant son geste : ce qu'il voit n'est peut-etre pas ce qu'il a fait.
                    let ecran = if p.repris { format!("{}\n\n{}", PAGE_CHANGEE, ecran) } else { ecran };
                    e.rendus.insert(numero, ecran);
                    self.ecran_change.notify_all();
                }
                Ok(fait(false))
            }
            // LE SELECTEUR DE DOSSIER DU SYSTEME, depuis le dossier que la case porte deja s'il en est un : le dossier
            // choisi, ou rien si l'on a annule. Une fenetre sans selecteur ne l'offre pas (`noms`).
            (CHOISIR_DOSSIER, _) => {
                let depuis = match args.first() {
                    Some(Argument::Texte(t)) if !t.trim().is_empty() => Some(PathBuf::from(t.trim())),
                    Some(Argument::Texte(_)) | None => None,
                    Some(Argument::OuiNon(_)) => return Err(socle::refus!("Ce geste de la fenêtre attend un texte en argument 1.")),
                };
                // Le selecteur se prend hors du verrou : la page se sert pendant qu'il est ouvert.
                let choisir = tenu(&self.choisir_un_dossier).clone();
                let Some(choisir) = choisir else {
                    return Err(socle::echec::refus("Cette fenêtre ne sait pas faire choisir un dossier : tapez-le dans sa case."));
                };
                let depuis = depuis.filter(|d| d.is_dir());
                Ok(Geste::Dossier { ok: true, chemin: choisir(depuis.as_deref())?.map(|d| d.to_string_lossy().into_owned()) })
            }
            // « ENREGISTRER SOUS » : un fichier que le logiciel a ecrit sous la compagnie (`fichier_ecrit_sous`, comme
            // `/fichier-ecrit` le sert), copie la ou la personne le choisit. La boite se prend hors du verrou.
            (ENREGISTRER_SOUS, Phase::Ouverte { racine, .. }) => {
                let chemin = socle::fichiers::CheminRelatif::lire(texte(args, 0)?)?;
                let vrai = match fichier_ecrit_sous(&racine, &chemin) {
                    Ok(v) => v,
                    Err(PasPris::Interdit) => return Err(socle::echec::refus("Ce fichier ne s'enregistre pas d'ici.")),
                    Err(PasPris::Introuvable) => return Err(socle::echec::refus("Ce fichier n'est plus dans son dossier : écrivez-le de nouveau.")),
                    Err(PasPris::Panne(e)) => return Err(socle::echec::refus(socle::fichiers::panne_fichier(&e, Path::new(chemin.texte())))),
                    Err(PasPris::PanneDeLaPorte(e)) => return Err(e),
                    Err(PasPris::PasDansLArchive(pas_la)) => return Err(pas_la.refus()),
                };
                let enregistrer = tenu(&self.enregistrer_sous).clone();
                let Some(enregistrer) = enregistrer else {
                    return Err(socle::echec::refus("Cette fenêtre ne sait pas ouvrir « Enregistrer sous » : téléchargez le fichier."));
                };
                let Some(vers) = enregistrer(chemin.nom().texte())? else { return Ok(Geste::Enregistre { ok: true, phrase: None }) };
                // Le fichier lui-meme, choisi dans son dossier : rien a copier (une copie sur soi-meme le viderait).
                if vers.canonicalize().ok().as_ref() != Some(&vrai) {
                    std::fs::copy(&vrai, &vers).map_err(|e| socle::echec::refus(socle::fichiers::panne_fichier(&e, &vers)))?;
                }
                Ok(Geste::Enregistre { ok: true, phrase: Some(format!("Enregistré : {}.", vers.display())) })
            }
            // LA VEILLE DE LA FENETRE : son etat, l'etape du passage en cours, un passage tout de suite (un passage appelle
            // la route `ouverture`, qui releve et sauvegarde).
            // LES ROUTES SERVIES APRES CELLE QUE LA PAGE `page` A VUE : la fenetre repond quand il y en a une. Rien vu encore
            // (`""`, la page qui s'ouvre) : le dernier numero seul, tout de suite. Une page neuve prend la suite, et celle
            // d'avant cesse d'attendre (comme `ecran_attendre`).
            ("servies", Phase::Ouverte { .. }) => {
                let page = texte(args, 0)?;
                let vu = texte(args, 1)?;
                let mut e = tenu(&self.servies);
                if e.page != page {
                    e.page = page.to_string();
                    self.servie.notify_all();
                }
                if vu.is_empty() {
                    return Ok(Geste::Servies { ok: true, dernier: e.dernier, servies: Vec::new() });
                }
                let vu: u64 = vu.parse().map_err(|_| socle::refus!("Le numéro vu se lit en chiffres : {}.", vu))?;
                loop {
                    if e.page != page {
                        return Err(socle::echec::refus("Une autre page suit les routes servies."));
                    }
                    if e.dernier > vu {
                        let servies = e.liste.iter().filter(|x| x.numero > vu).cloned().collect();
                        return Ok(Geste::Servies { ok: true, dernier: e.dernier, servies });
                    }
                    e = repris(self.servie.wait(e));
                }
            }
            ("veille", Phase::Ouverte { veille, .. }) => Ok(Geste::Veille { ok: true, etat: Box::new(veille.suivie()) }),
            ("veille_etape", Phase::Ouverte { veille, .. }) => Ok(Geste::Etape { ok: true, etat: veille.etape() }),
            ("veille_maintenant", Phase::Ouverte { veille, .. }) => Ok(Geste::Veille { ok: true, etat: Box::new(veille.tour(false, false)) }),
            // Le site de l'editeur, dans le navigateur du poste : la fenetre ne quitte jamais sa page.
            ("site", _) => {
                poste::ouvrir_site(&socle::adresse::Url::lire(texte(args, 0)?)?)?;
                Ok(fait(false))
            }
            // « Redemarrer pour mettre a jour » : la version prete part au relais, puis le logiciel se ferme comme par sa
            // croix (la veille s'arrete) ; le relais attend sa fin, installe et rouvre la fenetre neuve. Rien de pret :
            // refuse, et rien ne se ferme.
            ("redemarrer", _) => {
                let v = compagnie::maj::redemarrer_pour_mettre_a_jour(&compagnie::maj::installation(), &compagnie::maj::RECHERCHE)?;
                self.ecrire(&format!("Redemarrage pour la mise a jour {}.\n", v.lue()));
                // La compagnie reste ouverte tant qu'un envoi va au bout : son bandeau dit l'attente.
                self.fermer_apres_les_envois(|| self.poser_phase(Phase::Accueil));
                Ok(fait(false))
            }
            _ => Err(socle::refus!("Geste inconnu ici : {}.", nom)),
        }
    }

    /// UN GESTE DE L'AGENT SUR L'ECRAN (`routes::mcp`, `EcranPartage`) : il attend que le precedent soit rendu, la page le
    /// fait, et l'ecran qu'elle rend en texte est la reponse.
    fn de_l_agent(&self, r: &Requete) -> Reponse {
        let geste: routes::mcp::GesteALEcran = match std::str::from_utf8(&r.corps).map_err(|e| socle::echec::refus(format!("La demande ne se lit pas : ce n'est pas du texte ({}).", e))).and_then(|t| socle::forme::lire_texte(t, "Un geste de l'agent sur l'écran.")) {
            Ok(d) => d,
            Err(e) => return Reponse::nouvelle(400, "text/plain; charset=utf-8", e.en_lignes()),
        };
        // Le geste n'a ete pris par aucune page, ou la page qui l'a pris s'est tue (`routes::mcp::GestePasFait`).
        use routes::mcp::GestePasFait;
        let mut e = tenu(&self.ecran);
        // Le geste precedent finit : son agent l'attend, et conclut seul si sa page s'est tue.
        while e.a_faire.is_some() || e.pris.is_some() {
            e = repris(self.ecran_change.wait(e));
        }
        e.dernier += 1;
        let numero = e.dernier;
        e.a_faire = Some((numero, geste));
        self.ecran_change.notify_all();
        let pose = Instant::now();
        loop {
            if let Some(ecran) = e.rendus.remove(&numero) {
                return Reponse::nouvelle(200, "text/plain; charset=utf-8", ecran);
            }
            let attente = match (&e.a_faire, &e.pris) {
                (Some((n, _)), _) if *n == numero => routes::mcp::PRISE_PAR_LA_PAGE.checked_sub(pose.elapsed()).ok_or(GestePasFait::SansPage),
                (_, Some(p)) if p.numero == numero => routes::mcp::SILENCE_DE_LA_PAGE.checked_sub(p.signe.elapsed()).ok_or(GestePasFait::PagePartie),
                // Ni a faire, ni pris, ni rendu : rien ne le retire d'autre que cet agent.
                _ => Err(GestePasFait::PagePartie),
            };
            match attente {
                Ok(reste) => e = repris(self.ecran_change.wait_timeout(e, reste)).0,
                Err(pas_fait) => {
                    e.a_faire = None;
                    e.pris = None;
                    self.ecran_change.notify_all();
                    return Reponse::nouvelle(pas_fait.code(), "text/plain; charset=utf-8", pas_fait.phrase().as_bytes().to_vec());
                }
            }
        }
    }

    /// UNE ROUTE DE LA LIGNE DE COMMANDE, SERVIE PAR LA FENETRE (`routes::service::LIGNE_DE_COMMANDE`) : la meme que la page
    /// demanderait, sur la compagnie ouverte, et sur ce processus (une marche apres celles de la page). Un acte reel y
    /// demande le mot de passe par la boite du poste, comme `moteur route` (`compagnie::demande::canal_de_la_route`) ; il
    /// attend son transport, comme `moteur route`. Une autre compagnie, aucune, ou une route de l'installation : la
    /// fenetre ne la sert pas (`CONFLIT`), la ligne de commande la sert elle-meme. Ce qu'elle sert va a la page
    /// (`servies`), qui le montre.
    fn de_la_ligne_de_commande(self: &Arc<Self>, r: &Requete) -> Reponse {
        const MOT_DE_PASSE_A_TAPER: &str = "La fenêtre PuppetPaie demande le mot de passe du logiciel pour ouvrir cette compagnie : le taper dans la fenêtre, puis recommencer.";
        let ailleurs = || Reponse::nouvelle(routes::service::CONFLIT, "text/plain; charset=utf-8", Vec::new());
        let illisible = |phrase: String| Reponse::json(200, &RouteReponse::refusee(Refus::nouveau(Classe::DemandeIllisible, phrase)));
        let texte = match std::str::from_utf8(&r.corps) {
            Ok(t) => t,
            Err(e) => return illisible(format!("La demande ne se lit pas : ce n'est pas du texte ({}).", e)),
        };
        let relayee: routes::service::DemandeRelayee = match socle::forme::lire_texte(texte, "La ligne de commande passe la compagnie et la demande.") {
            Ok(d) => d,
            Err(e) => return Reponse::json(200, &RouteReponse::refusee(Refus::de(None, e.reclasser(Classe::DemandeIllisible)))),
        };
        let d = match routes::demande_d_un_programme(&relayee.entree) {
            Ok(d) => d,
            Err(e) => return Reponse::json(200, &RouteReponse::refusee(Refus::de(None, e))),
        };
        // `compagnie-ouvrir` est la seule route de l'installation que la fenetre sert a la ligne de commande : elle prend la
        // compagnie (`routes::service::par_la_fenetre` en passe le dossier).
        let ouvrir = d.route == Route::CompagnieOuvrir;
        if !ouvrir && (routes::accueil::est_de_l_installation(d.route) || routes::catalogue::dans(routes::catalogue::ROUTES, d.route).is_some()) {
            return ailleurs();
        }
        let nommee = cle_du_dossier(&relayee.racine);
        // LA FENETRE A L'ACCUEIL PREND LA COMPAGNIE QUE LA LIGNE DE COMMANDE NOMME, si c'est une des siennes, comme d'un
        // clic sur sa tuile : celui qui la tient sert la route. Elle s'ouvre si une seance l'est deja ; sinon la fenetre
        // demande le mot de passe, et la page, qui suit l'accueil (`ligne_de_commande`), le montre.
        if let Phase::Accueil = self.phase() {
            // Une liste qui ne se lit pas ne fait prendre aucune compagnie : la ligne de commande sert la sienne, et l'accueil
            // dit ce qui ne se lit pas.
            let Ok(siennes) = installation::liste_de(&installation::base()) else {
                return ailleurs();
            };
            if let Some(c) = siennes.into_iter().find(|c| cle_du_dossier(&c.racine) == nommee) {
                if let Err(e) = self.prendre(c.racine) {
                    return Reponse::json(200, &RouteReponse::de(d.route, Err(e)));
                }
            }
        }
        let (racine, veille) = match self.phase() {
            Phase::Ouverte { racine, veille } if cle_du_dossier(&racine) == nommee => (racine, Some(veille)),
            // Une compagnie sans mot de passe pose se sert comme la page la sert, pendant que la fenetre demande de le choisir.
            Phase::MotDePasse { racine, premiere: true } if cle_du_dossier(&racine) == nommee => (racine, None),
            // Le mot de passe oublie se sert pendant que la fenetre le demande : c'est le seul geste qui s'y passe de lui.
            Phase::MotDePasse { racine, premiere: false } if cle_du_dossier(&racine) == nommee && d.route == Route::MotDePasseOublie => (racine, None),
            Phase::MotDePasse { racine, premiere: false } if cle_du_dossier(&racine) == nommee => {
                return Reponse::json(200, &RouteReponse::refusee_par(d.route, Refus::nouveau(Classe::Refuse, MOT_DE_PASSE_A_TAPER)));
            }
            _ => return ailleurs(),
        };
        if ouvrir {
            return Reponse::json(200, &self.route_de_l_installation(d.route, &d.charge));
        }
        let canal = match compagnie::demande::canal_de_la_route(&racine) {
            Ok(c) => c,
            Err(e) => return Reponse::json(200, &RouteReponse::de(d.route, Err(e))),
        };
        let _canaux = compagnie::demande::installer(canal);
        let rendu = routes::journal_des_gestes::par_la_ligne_de_commande(|| self.servir_dans_la_compagnie(racine, veille, d.route, &d.charge, false));
        // La page la montre comme apres son propre clic (`servies`), qu'elle lise ou qu'elle ecrive.
        {
            let mut e = tenu(&self.servies);
            e.dernier += 1;
            let numero = e.dernier;
            e.liste.push_back(RouteServie { numero, route: d.route.nom(), charge: d.charge, reponse: rendu.clone() });
            while e.liste.len() > SERVIES_GARDEES {
                e.liste.pop_front();
            }
            self.servie.notify_all();
        }
        Reponse::json(200, &rendu)
    }

    /// UNE ROUTE DE LA COMPAGNIE OUVERTE `racine`, servie par la fenetre : celle que la page demande (`/api/<route>`), et
    /// celle que la ligne de commande lui passe quand la fenetre est ouverte (`/ligne-de-commande`) -- le meme geste, sur le
    /// meme processus, une marche apres l'autre. `en_fond` : une route qui engage part sur un fil a elle, et la page attend
    /// sa verification, pas son transport (`routes::envois_en_fond`) ; la ligne de commande, elle, attend le transport,
    /// comme `moteur route`.
    fn servir_dans_la_compagnie(self: &Arc<Self>, racine: PathBuf, veille: Option<Arc<Veille>>, nom: Route, charge: &Charge, en_fond: bool) -> RouteReponse {
        if nom == Route::CompagnieSupprimer {
            let c: suppression::ChargeSupprimer = match charge.lire() {
                Ok(c) => c,
                Err(e) => return RouteReponse::de(nom, Err(routes::case_nommee(nom, e))),
            };
            if c.confirme == Some(true) {
                let envoi_en_vol = routes::envois_en_fond::existants(&racine).map(|e| e.is_some_and(|e| e.en_vol()));
                let rendu = if veille.as_ref().is_some_and(|v| v.occupee()) {
                    RouteReponse::refusee_par(nom, Refus::nouveau(Classe::Refuse, "Un relevé ou une sauvegarde de cette compagnie est en cours : attendez qu'il se termine, puis recommencez. Rien n'a été supprimé."))
                } else if matches!(envoi_en_vol, Ok(true)) {
                    RouteReponse::refusee_par(nom, Refus::nouveau(Classe::Refuse, "Un envoi de cette compagnie est en cours : attendez que le bandeau le dise parti, puis recommencez. Rien n'a été supprimé."))
                } else if let Err(e) = envoi_en_vol {
                    RouteReponse::refusee_par(nom, Refus::de(None, e.reclasser(Classe::Refuse)))
                } else {
                    match routes::marche(|| suppression::route(&racine, c, charge.mot_de_passe(), &|r| self.lacher(r))) {
                        Ok(s) => RouteReponse::de(nom, routes::enveloppe::en_json(s)),
                        Err(m) => RouteReponse::refusee_par(nom, Refus::de(None, m.reclasser(Classe::Refuse))),
                    }
                };
                if rendu.est_rendue() {
                    self.ecrire(&format!("Compagnie supprimee : {}.\n", racine.display()));
                }
                return rendu;
            }
        }
        let debut = Instant::now();
        // UNE ROUTE QUI ENGAGE (un envoi, un depot reel) se fait sur un fil a elle : la page attend sa
        // verification, pas son transport (`routes::envois_en_fond`). Toute autre, ici.
        let rendu = if en_fond && routes::envois_en_fond::part_en_fond(nom) {
            match routes::envois_en_fond::de_la_compagnie(&racine) {
                Ok(envois) => {
                    let (r, c) = (racine.clone(), charge.clone());
                    envois.servir(nom, move || api::repondre(&r, nom, &c, None))
                }
                Err(e) => RouteReponse::de(nom, Err(e)),
            }
        } else {
            // UNE ROUTE QUI REMPLACE LE DOSSIER DE LA COMPAGNIE OUVERTE (`drive-prendre-la-main`) la fait lacher
            // par la fenetre (sa veille, ses envois, son journal), juste avant
            // (`LacherLaCompagnie`) ; la fenetre la rouvre ensuite, telle qu'elle est alors.
            let lachee = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let lacher = veille.is_some().then(|| {
                let (fenetre, l) = (Arc::clone(self), Arc::clone(&lachee));
                routes::enveloppe::LacherLaCompagnie::nouveau(move |r| fenetre.lacher(r).map(|()| l.store(true, std::sync::atomic::Ordering::SeqCst)))
            });
            let rendu = api::repondre(&racine, nom, &charge, lacher);
            // CE QUE LA REPONSE DIT SUIVRE (`ensuite` : la sauvegarde du Drive lie), la veille le fait, sur son fil :
            // celle de la compagnie rouverte, si la route l'a fait lacher.
            if lachee.load(std::sync::atomic::Ordering::SeqCst) {
                // Le journal de la fenetre redevient celui de la compagnie (lacher l'avait laisse), sans le recommencer.
                *tenu(&self.journal) = Some(JOURNAL_INTERFACE.dans(&racine));
                if let Err(e) = self.ouvrir(racine.clone()) {
                    self.ecrire(&format!("La compagnie ne se rouvre pas apres {} : {}\n", nom, e.en_lignes()));
                }
                if let Phase::Ouverte { veille, .. } = self.phase() {
                    veille.faire_suivre(&rendu);
                }
            } else if let Some(v) = &veille {
                v.faire_suivre(&rendu);
            }
            rendu
        };
        // LE MOT DE PASSE OUBLIE : le coffre efface, la fenetre demande d'en choisir un neuf, sur la meme compagnie.
        if nom == Route::MotDePasseOublie && rendu.est_rendue() {
            if let Phase::MotDePasse { racine: r, premiere: false } = self.phase() {
                if cle_du_dossier(&r) == cle_du_dossier(&racine) {
                    self.poser_phase(Phase::MotDePasse { racine: r, premiere: true });
                }
            }
        }
        self.ecrire(&ligne_de_route(nom, debut.elapsed(), &rendu));
        rendu
    }

    /// Une requete de la fenetre.
    pub fn traiter(self: &Arc<Self>, r: Requete) -> Reponse {
        let texte = |code: u16| Reponse::nouvelle(code, "text/plain; charset=utf-8", Vec::new());
        if r.methode == "POST" {
            // Un refus du serveur, avant toute route ou tout geste, se dit comme le refus d'une route (`refus`), que la page
            // lit de meme pour un geste de la fenetre.
            let refus = |code: u16, classe: Classe, message: String| Reponse::json(code, &RouteReponse::refusee(Refus::nouveau(classe, message)));
            if !self.autorise(&r) {
                return refus(403, Classe::NonAutorise, "Cette page n'est plus reconnue par PuppetPaie (jeton absent) : fermez la fenêtre et relancez le logiciel.".into());
            }
            // La seance vit : son temoin le dit, au plus une fois par minute, avec la compagnie ouverte
            // (`compagnie::fermeture`).
            let ouverte = match self.phase() {
                Phase::Ouverte { racine, .. } => Some(racine),
                Phase::Accueil | Phase::MotDePasse { .. } => None,
            };
            compagnie::fermeture::tenir(ouverte.as_deref());
            if let Some(nom) = r.chemin.strip_prefix("/lanceur/") {
                let texte = match std::str::from_utf8(&r.corps) {
                    Ok(t) => t,
                    Err(e) => return refus(400, Classe::DemandeIllisible, format!("La demande ne se lit pas : ce n'est pas du texte ({}).", e)),
                };
                return match socle::forme::lire_texte::<Vec<Argument>>(texte, "Les arguments d'un geste de la fenêtre sont une liste de textes et de oui-non.") {
                    Ok(args) => Reponse::json(200, &self.lanceur(nom, &args)),
                    Err(m) => Reponse::json(400, &RouteReponse::refusee(Refus::de(None, m.reclasser(Classe::DemandeIllisible)))),
                };
            }
            #[cfg(feature = "atelier")]
            if let Some(nom) = r.chemin.strip_prefix("/atelier/") {
                return match self.atelier(nom, &r.corps) {
                    Ok(a) => Reponse::json(200, &a),
                    Err(e) => Reponse::json(200, &Atelier::Refuse { ok: false, refus: Refus::de(None, e.reclasser(Classe::Refuse)) }),
                };
            }
            if r.chemin == routes::service::LIGNE_DE_COMMANDE {
                return self.de_la_ligne_de_commande(&r);
            }
            if r.chemin == routes::mcp::ECRAN {
                return self.de_l_agent(&r);
            }
            if let Some(texte) = r.chemin.strip_prefix("/api/") {
                // LE NOM DE LA ROUTE SE LIT ICI, UNE FOIS : un nom qui n'est celui d'aucune route se refuse ; une charge qui
                // n'est pas un objet aussi.
                let nom = match routes::enveloppe::route_nommee(texte) {
                    Ok(n) => n,
                    Err(e) => return Reponse::json(200, &RouteReponse::refusee(Refus::de(None, e))),
                };
                let charge = match Charge::du_texte(&r.corps) {
                    Ok(c) => c,
                    Err(e) => return Reponse::json(200, &RouteReponse::de(nom, Err(e))),
                };
                // LA SEULE PORTE DE LA PAGE VERS LE MOTEUR : une route du catalogue. Celle de l'installation se sert a tout
                // moment ; celle d'une compagnie, quand la compagnie est ouverte -- ou quand elle n'a pas encore de mot de
                // passe (rien a deverrouiller : la page du premier mot de passe le pose par sa route).
                // Le catalogue (`routes`) ne porte sur aucune compagnie : l'accueil le lit pour ses écrans rendus et leurs gestes (`js/avance.js`).
                let catalogue = routes::catalogue::dans(routes::catalogue::ROUTES, nom).is_some();
                if routes::accueil::est_de_l_installation(nom) || catalogue {
                    let debut = Instant::now();
                    let rendu = self.route_de_l_installation(nom, &charge);
                    self.ecrire(&ligne_de_route(nom, debut.elapsed(), &rendu));
                    return Reponse::json(200, &rendu);
                }
                let (racine, veille) = match self.phase() {
                    Phase::Ouverte { racine, veille } => (racine, Some(veille)),
                    Phase::MotDePasse { racine, premiere: true } => (racine, None),
                    Phase::MotDePasse { racine, premiere: false } if nom == Route::MotDePasseOublie => (racine, None),
                    // « Un probleme, une idee ? » sans compagnie ouverte (l'accueil) : la boite du poste, comme en ligne
                    // de commande sans `--racine` (`routes::filet::route_sans_compagnie`).
                    _ if routes::catalogue::dans(routes::filet::ROUTES, nom).is_some() => {
                        let debut = Instant::now();
                        let rendu = self.route_de_l_installation(nom, &charge);
                        self.ecrire(&ligne_de_route(nom, debut.elapsed(), &rendu));
                        return Reponse::json(200, &rendu);
                    }
                    _ => return Reponse::json(200, &RouteReponse::refusee_par(nom, Refus::nouveau(Classe::Refuse, "Aucune compagnie n'est ouverte."))),
                };
                // LE JOURNAL DE L'INTERFACE note chaque route et sa duree (de quoi mesurer l'ouverture sur le poste) :
                // l'heure, le nom, les millisecondes, et la classe d'un refus. Jamais la charge : elle peut porter un mot
                // de passe.
                // CE QUE LA PAGE A FAIT depuis sa derniere demande (`X-Gestes`, js/tuyau.js : clics, champs, boites, console),
                // note dans le fil AVANT la route qu'il a declenchee (`diagnostic::noter_gestes`, qui le met en forme).
                if let Some(g) = r.entete("x-gestes").filter(|g| !g.is_empty()) {
                    compagnie::diagnostic::noter_gestes(&racine, &http::decoder_pourcent(g));
                }
                // La page tape le mot de passe dans la case de sa boite : une route qui le demande encore l'a trouvee vide.
                let _canaux = compagnie::demande::installer(std::rc::Rc::new(compagnie::demande::CaseDeLaFenetre));
                // SUPPRIMER LA COMPAGNIE OUVERTE (`compagnie-supprimer` confirmee) : la route decide tout
                // (`suppression::route`) ; la fenetre lache d'abord ce qu'elle tient de la compagnie (sa veille, son
                // journal), et ne note rien apres dans un dossier qui n'est plus. Un passage de la veille en
                // cours ecrit dans ce dossier : on attend qu'il finisse.
                return Reponse::json(200, &self.servir_dans_la_compagnie(racine, veille, nom, &charge, true));
            }
            return refus(404, Classe::RouteInconnue, "Cette adresse n'est ni une route ni un geste de la fenêtre.".into());
        }
        match r.chemin.as_str() {
            "/" | "/index.html" => {
                if !self.autorise(&r) {
                    return Reponse::nouvelle(403, "text/plain; charset=utf-8", "jeton absent ou invalide");
                }
                if r.params.contains_key(JETON) && r.chemin == "/" {
                    // Le jeton passe en cookie, et l'adresse redevient propre.
                    return Reponse::nouvelle(303, "text/plain", Vec::new())
                        .avec("Location", "/")
                        .avec("Set-Cookie", format!("{}={}; Path=/; HttpOnly; SameSite=Strict", self.nom_du_cookie(), self.jeton.devoiler()));
                }
                let html = match self.phase() {
                    Phase::Accueil => page(&page_accueil(), &self.jeton, &self.noms(NOMS_ACCUEIL, false)),
                    Phase::MotDePasse { premiere, .. } => {
                        let gabarit = if premiere { CHOIX_MOT_DE_PASSE } else { MOT_DE_PASSE };
                        page(gabarit, &self.jeton, &self.noms(NOMS_ACCUEIL, false))
                    }
                    Phase::Ouverte { racine, .. } => match page_logiciel(&racine, &self.jeton, &self.noms(NOMS_LOGICIEL, true)) {
                        Ok(p) => p,
                        Err(e) => return Reponse::nouvelle(500, "text/plain; charset=utf-8", e.phrase),
                    },
                };
                Reponse::nouvelle(200, "text/html; charset=utf-8", html)
            }
            LOGO_D_UNE_TUILE => self.logo_d_une_tuile(&r),
            "/fictive/page" => self.piece_fictive(&r),
            "/apercu/bulletin" => self.apercu_bulletin(&r),
            socle::ecran::ADRESSE_D_UN_FICHIER_ECRIT => self.fichier_ecrit(&r),
            routes::convention::CHEMIN => self.convention(&r),
            routes::import::PIECE_DE_L_IMPORT => self.piece_de_l_import(&r),
            c if c.starts_with(routes::import::DOSSIER_DU_LECTEUR) => self.lecteur(&r, c.trim_start_matches(routes::import::DOSSIER_DU_LECTEUR)),
            c if c.starts_with("/identite/") => self.identite(&r, c.trim_start_matches("/identite/")),
            c => match fichier_de_la_page(c) {
                // UNE FEUILLE OU UN SCRIPT NOMME PAR SON EMPREINTE (`?v=`, `empreinte`) se garde : la page
                // d'une compagnie charge vingt-cinq fichiers, qu'elle ne redemande plus a chaque ouverture. Ce qui change
                // change d'empreinte, donc d'adresse : rien de perime ne se garde.
                Ok(Some((o, mime))) if r.params.contains_key("v") && (c.ends_with(".js") || c.ends_with(".css")) => {
                    Reponse::nouvelle(200, mime, o).avec("Cache-Control", "max-age=31536000, immutable")
                }
                Ok(Some((o, mime))) => Reponse::nouvelle(200, mime, o),
                Ok(None) => texte(404),
                Err(e) => {
                    self.ecrire(&format!("{}\n", e.en_lignes()));
                    texte(404)
                }
            },
        }
    }

    /// LE LOGO D'UNE TUILE DE L'ACCUEIL, tel quel : le fichier que la route `compagnies` nomme (`f`), s'il est le logo d'une
    /// compagnie de ce poste (`installation::logo`) ; rien d'autre ne se sert ici.
    fn logo_d_une_tuile(&self, r: &Requete) -> Reponse {
        if !self.autorise(r) {
            return Reponse::nouvelle(403, "text/plain", Vec::new());
        }
        let rien = || Reponse::nouvelle(404, "text/plain", Vec::new());
        let Some(f) = r.param("f") else { return rien() };
        let logos = match installation::liste_de(&installation::base()) {
            Ok(l) => l.into_iter().filter_map(|c| installation::logo(&c.racine)).collect::<Vec<_>>(),
            Err(e) => return Reponse::nouvelle(404, "text/plain; charset=utf-8", e.phrase.into_bytes()),
        };
        let Some(logo) = logos.into_iter().find(|l| l.to_string_lossy() == f) else { return rien() };
        let mime = if logo.extension().is_some_and(|e| e == "svg") { "image/svg+xml" } else { "image/png" };
        match disque::fichiers::octets(&logo) {
            Ok(o) => Reponse::nouvelle(200, mime, o),
            Err(e) => Reponse::nouvelle(404, "text/plain; charset=utf-8", socle::echec::du_disque(&logo, &e).phrase.into_bytes()),
        }
    }

    /// Le PDF joint a un courriel joue d'une compagnie fictive, tel quel (le lecteur de la fenetre l'affiche).
    fn piece_fictive(&self, r: &Requete) -> Reponse {
        let interdit = Reponse::nouvelle(403, "text/plain", Vec::new());
        let Phase::Ouverte { racine, .. } = self.phase() else { return interdit };
        if !self.autorise(r) {
            return interdit;
        }
        // Une piece fictive ne se sert que d'une compagnie dont les envois sont joues ; un marqueur illisible ne le dit pas.
        let joue = match compagnie::demo::branchement(&racine) {
            Ok(b) => b.joue(),
            Err(e) => {
                self.ecrire(&format!("{}\n", e.phrase));
                return interdit;
            }
        };
        if !joue {
            return interdit;
        }
        let rien = || Reponse::nouvelle(404, "text/plain", Vec::new());
        let panne = |m: String| Reponse::nouvelle(500, "text/plain; charset=utf-8", m.into_bytes());
        // `c` : le courriel joue ; `p` : le rang de sa piece jointe.
        let (Some(nom), Some(rang)) = (r.param("c"), r.param("p")) else { return rien() };
        let rang: usize = match rang.parse() {
            Ok(n) => n,
            Err(e) => return panne(format!("Le rang de la pièce ne se lit pas : {}.", e)),
        };
        let joues = match envois::simulation_courriels::courriels(&racine) {
            Ok(j) => j,
            Err(e) => return panne(e.phrase),
        };
        let Some(brut) = joues.into_iter().find(|(n, _)| n == nom).map(|(_, o)| o) else { return rien() };
        let m = match mailparse::parse_mail(&brut) {
            Ok(m) => m,
            Err(e) => return panne(format!("Le courriel joué ne se lit pas : {}.", e)),
        };
        let mut feuilles = Vec::new();
        envois::simulation_courriels::feuilles(&m, &mut feuilles);
        let pieces: Vec<_> = feuilles.into_iter().filter_map(|f| envois::simulation_courriels::nom_de_fichier(f).map(|n| (f, n))).collect();
        let Some((piece, nom_pdf)) = pieces.get(rang) else { return rien() };
        let octets = match piece.get_body_raw() {
            Ok(o) => o,
            Err(e) => return panne(format!("La pièce jointe ne se lit pas : {}.", e)),
        };
        if piece.ctype.mimetype != "application/pdf" || !octets.starts_with(b"%PDF") {
            return rien();
        }
        let sur: String = nom_pdf.chars().map(|c| if c.is_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
        Reponse::nouvelle(200, "application/pdf", octets)
            .avec("Content-Disposition", format!("inline; filename=\"{}\"", sur))
            .avec("Content-Security-Policy", "default-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'self'")
    }

    /// L'apercu d'un modele de bulletin : le PDF d'une paie fictive, que la route `bulletin-modele-apercu` fait dans le
    /// processus de la fenetre, comme toute route ; la fiche Employeur l'ouvre a cote de chaque modele.
    fn apercu_bulletin(&self, r: &Requete) -> Reponse {
        let interdit = Reponse::nouvelle(403, "text/plain", Vec::new());
        let Phase::Ouverte { racine, .. } = self.phase() else { return interdit };
        if !self.autorise(r) {
            return interdit;
        }
        let Some(modele) = r.param("modele").and_then(droit::fiche::ModeleBulletin::de_l_adresse) else {
            return Reponse::nouvelle(404, "text/plain", Vec::new());
        };
        // La route, comme la page l'appellerait : sa charge et sa reponse lues par leur forme.
        let lire = || -> R<Vec<u8>> {
            let charge = Charge::de_forme(&routes::bulletin::ChargeModele { modele })?;
            let a: routes::bulletin::ApercuModele = api::route(&racine, Route::BulletinModeleApercu, &charge).lire().map_err(|x| socle::echec::refus(x.phrase))?;
            socle::base64::lire(&a.pdf).map_err(|e| e.reformuler(|p| format!("L'aperçu du bulletin ne se lit pas : {}.", p)))
        };
        match lire() {
            Ok(octets) if octets.starts_with(b"%PDF") => Reponse::nouvelle(200, "application/pdf", octets)
                .avec("Content-Disposition", format!("inline; filename=\"apercu-bulletin-{}.pdf\"", modele.dans_l_adresse()))
                .avec("Content-Security-Policy", "default-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'self'"),
            Ok(_) => Reponse::nouvelle(500, "text/plain; charset=utf-8", "L'aperçu du bulletin n'est pas un PDF."),
            Err(e) => Reponse::nouvelle(500, "text/plain; charset=utf-8", e.phrase),
        }
    }

    /// UN FICHIER QUE LE LOGICIEL A ECRIT, a telecharger (`socle::ecran::FichierEcrit`, le document d'un mois de
    /// l'Historique) : son chemin sous la compagnie (`f`), pris seulement dans les dossiers ou le logiciel ecrit ce qui se
    /// telecharge : les exports, les exercices, les apercus (celui d'un bulletin, d'un modele de contrat) et les documents
    /// de chaque mois (`sorties/<mois>/`, son envoi compris). Les fiches des salaries, sous `sorties/` mais hors d'un mois,
    /// ne s'y servent pas.
    fn fichier_ecrit(&self, r: &Requete) -> Reponse {
        let dit = |statut: u16, phrase: String| Reponse::nouvelle(statut, "text/plain; charset=utf-8", phrase.into_bytes());
        let interdit = || dit(403, "Ce fichier ne se télécharge pas d'ici.".to_string());
        let introuvable = || dit(404, "Ce fichier n'est plus dans son dossier : écrivez-le de nouveau.".to_string());
        let Phase::Ouverte { racine, .. } = self.phase() else { return interdit() };
        if !self.autorise(r) {
            return interdit();
        }
        let Some(Ok(chemin)) = r.param("f").map(socle::fichiers::CheminRelatif::lire) else { return introuvable() };
        let panne = |e: std::io::Error| dit(500, socle::fichiers::panne_fichier(&e, std::path::Path::new(chemin.texte())));
        let vrai = match fichier_ecrit_sous(&racine, &chemin) {
            Ok(v) => v,
            Err(PasPris::Interdit) => return interdit(),
            Err(PasPris::Introuvable) => return introuvable(),
            Err(PasPris::Panne(e)) => return panne(e),
            Err(PasPris::PanneDeLaPorte(e)) => return dit(500, e.phrase),
            Err(PasPris::PasDansLArchive(pas_la)) => return dit(404, pas_la.refus().phrase),
        };
        let sorte = match vrai.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("zip") => "application/zip",
            Some("csv") => "text/csv; charset=utf-8",
            Some("pdf") => "application/pdf",
            _ => "application/octet-stream",
        };
        match std::fs::read(&vrai) {
            Ok(octets) => Reponse::nouvelle(200, sorte, octets)
                .avec("Content-Disposition", format!("attachment; filename*=UTF-8''{}", socle::html::pourcent(chemin.nom().texte(), ""))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => introuvable(),
            Err(e) => panne(e),
        }
    }

    /// La convention a lire, a son adresse (`droit::texte_de_convention::adresse`) : la route `convention`, comme la page
    /// l'appellerait, sur la charge que porte l'adresse ; sa reponse, refus compris, posee dans sa page.
    fn convention(&self, r: &Requete) -> Reponse {
        if !self.autorise(r) {
            return Reponse::nouvelle(403, "text/plain", Vec::new());
        }
        let Phase::Ouverte { racine, .. } = self.phase() else { return Reponse::nouvelle(404, "text/plain", Vec::new()) };
        // CHAQUE PARAMETRE DE L'ADRESSE EST UNE CLE DE LA CHARGE, sa valeur le texte ecrit : la route la lit comme celle de
        // `/api/convention`, strictement (une cle qu'elle ne connait pas, une valeur qui ne se lit pas la refusent), et
        // la page dit le refus. Le jeton n'en est pas : il ouvre la porte (`autorise`), et ne va ni dans la charge ni dans
        // un incident.
        let mut cles = r.params.clone();
        cles.remove(JETON);
        let reponse = match Charge::de_forme(&cles) {
            Ok(c) => api::route(&racine, Route::Convention, &c),
            Err(e) => RouteReponse::de(Route::Convention, Err(e)),
        };
        match page_de_la_convention(&racine, &reponse) {
            Ok(p) => Reponse::nouvelle(200, "text/html; charset=utf-8", p),
            Err(e) => Reponse::nouvelle(500, "text/plain; charset=utf-8", e.phrase),
        }
    }

    /// La signature, le logo ou le cachet, tels que la route `identite-image` les rend (l'image posee, ou le cachet que
    /// le logiciel dessine), dans le processus de la fenetre, comme toute route : l'ecran Signature & tampon les nomme a
    /// cette adresse (`identite::adresse_de_l_image`).
    fn identite(&self, r: &Requete, quoi: &str) -> Reponse {
        if !self.autorise(r) {
            return Reponse::nouvelle(403, "text/plain", Vec::new());
        }
        let Phase::Ouverte { racine, .. } = self.phase() else { return Reponse::nouvelle(404, "text/plain", Vec::new()) };
        // La route, comme la page l'appellerait : sa charge et sa reponse lues par leur forme.
        let lire = || -> R<(String, Vec<u8>)> {
            let quoi = documents::SorteDImage::du_nom(quoi).ok_or_else(|| socle::echec::refus("Cette image n'existe pas."))?;
            let charge = Charge::de_forme(&routes::identite::ChargeQuoi { quoi })?;
            let i: routes::identite::ImageDeLIdentite = api::route(&racine, Route::IdentiteImage, &charge).lire().map_err(|x| socle::echec::refus(x.phrase))?;
            let octets = socle::base64::lire(&i.image).map_err(|e| e.reformuler(|p| format!("L'image ne se lit pas : {}.", p)))?;
            Ok((i.media, octets))
        };
        match lire() {
            Ok((media, octets)) => Reponse::nouvelle(200, &media, octets),
            Err(e) => Reponse::nouvelle(404, "text/plain; charset=utf-8", e.phrase),
        }
    }

    /// UNE PIECE DU DOSSIER D'IMPORT DE LA COMPAGNIE OUVERTE, telle quelle (`routes::import::piece_de_l_import`, son chemin
    /// en parametre `f`) : la page en reconnait les mots, au geste « Lire les pièces scannées ».
    fn piece_de_l_import(&self, r: &Requete) -> Reponse {
        if !self.autorise(r) {
            return Reponse::nouvelle(403, "text/plain", Vec::new());
        }
        let Phase::Ouverte { racine, .. } = self.phase() else { return Reponse::nouvelle(404, "text/plain", Vec::new()) };
        let Some(chemin) = r.param("f") else { return Reponse::nouvelle(404, "text/plain", Vec::new()) };
        match routes::import::piece_de_l_import(&racine, chemin) {
            Ok((octets, mime)) => Reponse::nouvelle(200, mime, octets),
            Err(e) => Reponse::nouvelle(404, "text/plain; charset=utf-8", e.phrase),
        }
    }

    /// UN FICHIER DU LECTEUR DES PIECES EN IMAGE (`routes::import::lecteur`), garde sur le poste ou pris au depot. Le
    /// moteur de la reconnaissance est du WebAssembly, que son worker compile : ces fichiers, et eux seuls, le permettent
    /// (`'wasm-unsafe-eval'`, comme la page des droits de puppetpaie.fr : `atelier/site/droits/LISEZ-MOI.md`).
    fn lecteur(&self, r: &Requete, nom: &str) -> Reponse {
        if !self.autorise(r) {
            return Reponse::nouvelle(403, "text/plain", Vec::new());
        }
        let Phase::Ouverte { racine, .. } = self.phase() else { return Reponse::nouvelle(404, "text/plain", Vec::new()) };
        let installation = compagnie::installation::IdDeCompagnie::installation_de(&racine);
        match routes::import::lecteur::fichier(&installation, nom) {
            Ok(Some((f, octets))) => Reponse::nouvelle(200, f.mime, octets)
                .avec("Content-Security-Policy", "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; frame-ancestors 'none'")
                .avec("Cache-Control", "max-age=31536000, immutable"),
            Ok(None) => Reponse::nouvelle(404, "text/plain", Vec::new()),
            Err(e) => Reponse::nouvelle(502, "text/plain; charset=utf-8", e.phrase),
        }
    }

    /// L'adresse que la fenetre charge (avec le jeton, qui passe aussitot en cookie).
    pub fn adresse(&self, hote: &str, port: u16) -> String {
        format!("http://{}:{}{}", hote, port, self.premiere_page())
    }

    /// La premiere page que la fenetre sert, avec son jeton : `/?jeton=…`.
    pub fn premiere_page(&self) -> String {
        format!("/?jeton={}", self.jeton.devoiler())
    }
}

/// Ajoute `texte` au journal `chemin` (cree avec son dossier) ; le disque qui refuse se dit.
fn ajouter_au_journal(chemin: &Path, texte: &str) -> std::io::Result<()> {
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(chemin)?;
    f.write_all(texte.as_bytes())
}

/// La ligne du journal de l'interface pour une route servie : `HH:MM:SS route NOM N ms`, et ` refus CLASSE` quand elle a
/// refuse. Ni la charge ni la reponse : seulement de quoi mesurer.
pub fn ligne_de_route(nom: Route, duree: Duration, rendu: &RouteReponse) -> String {
    let heure = socle::paris::ecrit::seconde::texte(socle::temps::secondes());
    // L'heure seule (`HH:MM:SS`), apres la date de l'horodatage.
    let a_l_heure = match heure.get(11..) {
        Some(h) => h,
        None => heure.as_str(),
    };
    let mut ligne = format!("{} route {} {} ms", a_l_heure, nom, socle::temps::ecrit::millisecondes_dites(duree));
    if let Some(r) = rendu.refus() {
        ligne.push_str(&format!(" refus {}", socle::echec::classe_notee(r.classe)));
    }
    ligne.push('\n');
    ligne
}


/// AU LANCEMENT, avant tout : la livraison de fictives prete (`maj::poser_les_fictives_pretes`), et le reste cache d'une
/// compagnie supprimee (`suppression::effacer_les_restes`). Ce qui s'est passe va dans le journal de l'installation
/// (`maj::noter`).
pub fn preparer_l_installation() {
    let inst = compagnie::maj::installation();
    // Une livraison de compagnies fictives qu'une version d'avant a preparee remplace celles du poste, avant toute fenetre.
    if let Some(t) = compagnie::maj::poser_les_fictives_pretes(&inst) {
        compagnie::maj::noter(&inst, &t);
    }
    // Les photos d'origine des fictives qu'une version d'avant prenait : plus rien ne les lit.
    if let Err(e) = installation::effacer_les_anciennes_photos(&inst) {
        compagnie::maj::noter(&inst, &format!("Les anciennes photos d'origine des fictives ne s'effacent pas : {}", e.phrase));
    }
    // Une compagnie supprimee dont un fichier resistait (`suppression::effacer`) : son reste cache part maintenant.
    match suppression::effacer_les_restes(&inst) {
        Ok(restes) => {
            if !restes.partis.is_empty() {
                let noms: Vec<String> = restes.partis.iter().map(|p| p.display().to_string()).collect();
                compagnie::maj::noter(&inst, &format!("Restes de compagnies supprimees effaces : {}.", noms.join(", ")));
            }
            for phrase in &restes.resistent {
                compagnie::maj::noter(&inst, &format!("Un reste de compagnie supprimee resiste, il s'effacera au lancement suivant : {}", phrase));
            }
        }
        Err(e) => compagnie::maj::noter(&inst, &format!("Les restes de compagnies supprimees ne se cherchent pas : {}", e.phrase)),
    }
}

/// LE VERROU DE CETTE INSTALLATION (`compagnie::instance`) : un creneau par installation -- son verrou et le port de sa page.
/// La meme installation relancee : `Devant` (sa fenetre est revenue devant) ; une autre installation ouverte sur le poste
/// ne change rien, chacune a son creneau.
pub fn prendre_instance(devant: impl Fn() + Send + 'static) -> socle::echec::R<Instance> {
    instance::prendre(devant)
}

/// Demarre le serveur de la fenetre dans un fil, sur l'ecoute de la page que le verrou a prise (`Prise`, que l'appelant
/// garde tant que la fenetre vit : elle porte le verrou). Rend la fenetre et son port.
pub fn demarrer(veille: std::time::Duration, prise: &Prise) -> std::io::Result<(Arc<Fenetre>, u16)> {
    let page = prise.page.try_clone()?;
    instance::sans_heritage(&page);
    servir_sur(veille, page, prise.port)
}

/// Demarre le serveur de la fenetre dans un fil, au port `port` s'il est libre (sinon un port que le systeme donne : la
/// ligne « la fenetre ecoute sur » dit lequel). Rend la fenetre et le port. Hors du verrou : `moteur interface --port`, et
/// les essais.
pub fn demarrer_sur(veille: std::time::Duration, port: u16) -> std::io::Result<(Arc<Fenetre>, u16)> {
    let (ecouteur, port) = http::ecouter(port)?;
    servir_sur(veille, ecouteur, port)
}

fn servir_sur(veille: std::time::Duration, ecouteur: TcpListener, port: u16) -> std::io::Result<(Arc<Fenetre>, u16)> {
    // L'heure du lancement et les paniques notees (`diagnostic`) : ce qu'un retour et un incident disent de la fenetre.
    compagnie::diagnostic::installer();
    let f = Fenetre::nouvelle(veille, instance::dossier_local(&installation::base(), port), port).map_err(|e| std::io::Error::other(e.en_lignes()))?;
    // Le témoin de la séance (`compagnie::fermeture`) : celle d'avant, si elle ne s'est pas fermée, devient un incident.
    // Un témoin qui ne se pose pas ne ferme pas la fenêtre : il se dit à son journal.
    // L'incident part aussitôt, avant qu'une compagnie s'ouvre : c'est peut-être elle qui ferme la fenêtre.
    match compagnie::fermeture::ouvrir(f.dossier_local(), port) {
        Ok(None) => {}
        Ok(Some(racine)) => api::incidents_en_fond(&racine),
        Err(e) => f.ecrire(&format!("Le témoin de la séance ne se pose pas : {}\n", e.phrase)),
    }
    #[cfg(unix)]
    {
        let a_la_fin = f.clone();
        if let Err(e) = disque::systeme::a_la_fin_demandee(move || a_la_fin.a_la_fin_demandee()) {
            f.ecrire(&format!("La fin que le système demande ne s'attend pas ({}) : elle arrêtera la fenêtre sans lever son témoin.\n", e));
        }
    }
    let servie = f.clone();
    std::thread::Builder::new().spawn(move || http::servir(ecouteur, Arc::new(move |r| servie.traiter(r))))?;
    f.ecrire(&format!("PuppetPaie {} : la fenetre ecoute sur 127.0.0.1:{}.\n", version(), port));
    Ok((f, port))
}

/// Ce que `moteur interface` a lu de sa ligne de commande. `port` : celui qu'on impose ; sans lui, celui de l'installation
/// (`compagnie::instance`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub port: Option<u16>,
    pub veille: std::time::Duration,
    pub sans_navigateur: bool,
}

const USAGE: &str = "Usage : moteur interface [--port N] [--sans-navigateur] [--veille MINUTES]";

/// Les options de `moteur interface`. Une valeur qui ne se lit pas est refusee, jamais remplacee par le defaut.
pub fn lire_options(args: &[socle::ligne::Argument]) -> R<Options> {
    let args = socle::ligne::textes(args);
    let mut o = Options { port: None, veille: VEILLE, sans_navigateur: false };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--sans-navigateur" => {
                o.sans_navigateur = true;
                i += 1;
            }
            "--port" if i + 1 < args.len() => {
                let port: u16 = args[i + 1].parse().map_err(|e| socle::refus!("Port illisible : {} ({}). {}", args[i + 1], e, USAGE))?;
                if port == 0 {
                    return Err(socle::refus!("Port illisible : 0. {}", USAGE));
                }
                o.port = Some(port);
                i += 2;
            }
            "--veille" if i + 1 < args.len() => {
                // Des minutes entieres, la porte de la ligne de commande.
                let minutes: u64 = args[i + 1].parse().map_err(|_| socle::refus!("Duree de veille illisible : {}. {}", args[i + 1], USAGE))?;
                o.veille = minutes.checked_mul(60).map(std::time::Duration::from_secs).ok_or_else(|| socle::refus!("Duree de veille illisible : {}. {}", args[i + 1], USAGE))?;
                i += 2;
            }
            autre => return Err(socle::refus!("Option inconnue : {}. {}", autre, USAGE)),
        }
    }
    Ok(o)
}

/// LE BANC D'ESSAI (l'atelier seulement ; `atelier/outils/banc/`) : `moteur-atelier interface ... [--enregistrer
/// DOSSIER [--lectures]] [--jour AAAA-MM-JJ]`. `--jour` : le temps du moteur coule depuis ce jour, 9 h a Paris (`temps`) ;
/// `--enregistrer` : chaque geste qui ecrit entre dans le scenario `DOSSIER` (`scenario::Enregistreur`), les lectures
/// aussi avec `--lectures`. Un scenario deja commence se poursuit : sans `--jour`, le temps reprend une minute apres son dernier geste ; un `--jour` avant lui est
/// refuse. Rend les autres options, pour `lire_options`.
#[cfg(feature = "atelier")]
fn poser_le_banc(args: &[socle::ligne::Argument]) -> R<Vec<socle::ligne::Argument>> {
    let (mut reste, mut dossier, mut jour, mut lectures) = (Vec::new(), None, None, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].texte() {
            "--enregistrer" if i + 1 < args.len() => {
                dossier = Some(PathBuf::from(args[i + 1].texte()));
                i += 2;
            }
            "--lectures" => {
                lectures = true;
                i += 1;
            }
            "--jour" if i + 1 < args.len() => {
                jour = Some(args[i + 1].jour().map_err(|_| socle::refus!("Jour illisible : {} (AAAA-MM-JJ).", args[i + 1].texte()))?);
                i += 2;
            }
            _ => {
                reste.push(args[i].clone());
                i += 1;
            }
        }
    }
    let enr = match &dossier {
        Some(d) => Some(routes::scenario::Enregistreur::demarrer(d, &installation::base(), lectures)?),
        None => None,
    };
    let dernier = match enr {
        Some(e) => e.dernier_instant()?,
        None => None,
    };
    let hors_calendrier = || socle::echec::refus(socle::date::HORS_CALENDRIER);
    let depart = match (jour, dernier) {
        (Some(j), dernier) => {
            let neuf_heures = socle::paris::Moment::a_paris(j, const { socle::paris::HeureDuJour::a(9, 0) }).ok_or_else(hors_calendrier)?;
            if let Some(t) = dernier.filter(|t| neuf_heures <= *t) {
                return Err(socle::echec::refus_avec(
                    format!("Le scénario va déjà jusqu'au {} : ce jour le ferait reculer.", socle::paris::ecrit::seconde::texte(t)),
                    socle::echec::Lieu { detail: Some(j.iso()), ..Default::default() },
                ));
            }
            Some(neuf_heures)
        }
        (None, Some(t)) => Some(t.plus_duree(std::time::Duration::from_secs(60)).ok_or_else(hors_calendrier)?),
        (None, None) => None,
    };
    if let Some(t) = depart {
        socle::temps::couler_depuis(t);
    }
    if let Some(e) = enr {
        // LES ALEAS DU BANC sont ceux du rejeu (`temps::aleas`) : la compagnie du banc et son rejeu s'ecrivent pareil, et
        // `scenario::verifier` le controle. Le banc n'est jamais un poste.
        socle::temps::aleas_fixes();
        use routes::scenario::{Genre, Geste};
        e.geste(|| Ok(((), Geste { jour: Some(socle::temps::jour_de_paris()), logiciel: Some(version()), format: Some(routes::scenario::FORMAT), ..Geste::du_banc(Genre::Debut) })))?;
    }
    Ok(reste)
}

/// `moteur interface [--port N] [--sans-navigateur] [--veille MINUTES]` : la fenetre dans le navigateur du poste.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    if let Err(e) = installation::fixer_le_code() {
        eprintln!("{}", e.en_lignes());
        return ExitCode::FAILURE;
    }
    routes::brancher();
    // Le logiciel qui se deplace (`compagnie::deplacement`) : rien ne s'y ouvre avant la fin.
    if let Err(e) = compagnie::deplacement::refuser_s_il_se_deplace(&installation::base(), None) {
        eprintln!("{}", e.en_lignes());
        return ExitCode::FAILURE;
    }
    #[cfg(feature = "atelier")]
    let args = &match poser_le_banc(args) {
        Ok(reste) => reste,
        Err(e) => {
            eprintln!("{}", e.en_lignes());
            return ExitCode::from(2);
        }
    };
    let options = match lire_options(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e.en_lignes());
            return ExitCode::from(2);
        }
    };
    let veille = options.veille;
    let devant: Arc<Mutex<Option<(String, PathBuf)>>> = Arc::new(Mutex::new(None));
    let pour_devant = devant.clone();
    let instance = prendre_instance(move || {
        if let Some((a, profil)) = tenu(&pour_devant).clone() {
            navigateur::ouvrir(&a, &profil, &|_| {});
        }
    });
    let prise = match instance {
        Ok(Instance::Tenue(p)) => p,
        Ok(Instance::Devant) => {
            dire!("PuppetPaie est deja ouvert depuis cette installation : sa fenetre revient devant.");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("La fenetre ne demarre pas : {}", e.phrase);
            return ExitCode::FAILURE;
        }
    };
    // La mise a jour se cherche au lancement, pour l'installation (`maj::chercher_en_fond`) ; elle s'appliquera au
    // prochain lancement de la fenetre.
    preparer_l_installation();
    compagnie::maj::chercher_en_fond();
    // Les reponses de l'editeur aux messages de la boite du poste, de meme, en fond (`routes::filet::relever_en_fond`).
    routes::filet::relever_en_fond();
    let demarre = match options.port {
        Some(p) => demarrer_sur(veille, p),
        None => demarrer(veille, &prise),
    };
    let (f, port) = match demarre {
        Ok(x) => x,
        Err(e) => {
            eprintln!("La fenetre ne demarre pas : {}.", e);
            return ExitCode::FAILURE;
        }
    };
    // Ce qui arrete la fenetre arrive au fil principal, qui rend son code de sortie : « fermer » (la reponse part
    // d'abord), ou la fin du navigateur a nous.
    let (signal, signaux) = std::sync::mpsc::channel::<Signal>();
    let pour_fermer = signal.clone();
    *tenu(&f.fermer) = Some(Box::new(move || {
        let pour_fermer = pour_fermer.clone();
        let attendre_la_reponse = std::thread::Builder::new().spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            // Le fil principal deja sorti n'attend plus rien.
            let _ = pour_fermer.send(Signal::Fermer);
        });
        match attendre_la_reponse {
            Ok(_) => true,
            Err(e) => {
                eprintln!("Un fil du moteur ne demarre pas : {} ; la fenetre ne se ferme pas.", e);
                false
            }
        }
    }));
    let url = f.adresse("puppetpaie.localhost", port);
    *tenu(&devant) = Some((url.clone(), f.dossier_local().join("navigateur")));
    dire!("{}", url);
    let navigateur = if options.sans_navigateur { None } else { navigateur::ouvrir(&url, &f.dossier_local().join("navigateur"), &|t| f.ecrire(t)) };
    // Le navigateur a nous : sa fermeture arrete PuppetPaie. Sinon, plus aucune page depuis cinq minutes l'arrete
    // (la page interroge la veille chaque minute) ; sans navigateur, seul « fermer ».
    let mut guetter_le_silence = !options.sans_navigateur;
    if let Some(mut p) = navigateur {
        let guet = std::thread::Builder::new().spawn(move || {
            let debut = Instant::now();
            let fin = p.wait().map(|_ferme| debut.elapsed());
            let _ = signal.send(Signal::NavigateurFini(fin));
        });
        match guet {
            Ok(_) => guetter_le_silence = false,
            // Le navigateur ne se laisse pas attendre : le guet du silence arretera la fenetre.
            Err(e) => f.ecrire(&format!("Le fil qui attend le navigateur ne demarre pas ({}) : la fenetre s'arretera apres cinq minutes sans page.\n", e)),
        }
    }
    // Chaque fin ici est la fenetre qui se ferme par son chemin : son temoin part (`compagnie::fermeture`).
    let fin = loop {
        match signaux.recv_timeout(Duration::from_secs(5)) {
            Ok(Signal::Fermer) => break ExitCode::SUCCESS,
            Ok(Signal::NavigateurFini(Ok(duree))) if duree > Duration::from_secs(5) => break ExitCode::SUCCESS,
            Ok(Signal::NavigateurFini(Ok(_))) => guetter_le_silence = true,
            // Le navigateur ne se laisse pas attendre : le guet du silence arretera la fenetre.
            Ok(Signal::NavigateurFini(Err(e))) => {
                f.ecrire(&format!("Le navigateur ne se laisse pas attendre ({}) : la fenetre s'arretera apres cinq minutes sans page.\n", e));
                guetter_le_silence = true;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break ExitCode::SUCCESS,
        }
        if guetter_le_silence && f.silence() > Duration::from_secs(5 * 60) {
            break ExitCode::SUCCESS;
        }
    };
    if let Err(e) = compagnie::fermeture::fermer_proprement() {
        f.ecrire(&format!("Le témoin de la séance ne s'efface pas : {}\n", e.phrase));
    }
    fin
}

/// Ce qui arrete la fenetre dans le navigateur, dit au fil principal (`commande`).
enum Signal {
    /// La route « fermer ».
    Fermer,
    /// Le navigateur a nous s'est ferme (apres combien de temps), ou ne se laisse pas attendre.
    NavigateurFini(std::io::Result<Duration>),
}

/// CE QUE LA PAGE DIT QUAND LE MOTEUR NE PEUT PLUS LE DIRE : le serveur qui ne repond plus, une reponse illisible. La
/// fenetre les pose dans la page qu'elle sert (`{{PHRASES}}` de `index.html`), la page n'en ecrit aucune.
#[derive(Serialize)]
struct PhrasesDeLaFenetre {
    perdu: &'static str,
    /// Une demande sans reponse d'une route qui ecrit (son acte n'est pas `lit`, `routes::catalogue::Acte`) : elle a pu se
    /// faire.
    perdu_court: &'static str,
    /// Une demande sans reponse d'une lecture, ou d'un geste de la fenetre elle-meme : rien n'a pu s'ecrire.
    perdu_lecture: &'static str,
    illisible: &'static str,
    lecture_absente: &'static str,
}

const PHRASES_DE_LA_FENETRE: PhrasesDeLaFenetre = PhrasesDeLaFenetre {
    perdu: "PuppetPaie s'est arrêté. Relancez-le, puis rechargez cette page : ce qui n'était pas encore enregistré sera à refaire.",
    perdu_court: "PuppetPaie n'a pas répondu à l'instant : regardez si c'est fait avant de recommencer.",
    perdu_lecture: "PuppetPaie n'a pas répondu à l'instant.",
    illisible: "PuppetPaie a répondu sans dire pourquoi. Rien n'est sûr d'avoir été enregistré.",
    lecture_absente: "Lecture absente de l'état du mois.",
};

/// CE QUE DISENT L'ACCUEIL DES COMPAGNIES ET LES PAGES DU MOT DE PASSE, que la fenetre sert (`pages/`) : chacune a sa
/// place dans le gabarit (`{{P:cle}}`), y compris dans ses scripts (sans guillemet droit ni retour a la ligne).
const PHRASES_DE_L_ACCUEIL: &[(&str, &str)] = &[
    ("choisissez", "Choisissez le mot de passe du logiciel"),
    ("demande_ouverture", "Il sera demandé à chaque ouverture et à chaque dépôt réel. Ce n'est pas celui d'un organisme."),
    ("retour_choix", "Revenir au choix de la compagnie"),
    ("mdp_logiciel", "Mot de passe du logiciel"),
    ("mdp_redemande", "Celui du logiciel, pas celui d'un organisme."),
    ("mdp_oublie", "Mot de passe oublié ?"),
    ("mdp_oublie_dit", "Le mot de passe du logiciel protège les mots de passe que vous y avez enregistrés : net-entreprises, Urssaf, votre boîte mail, et le lien au Drive. Sans lui, ils ne se relisent plus : ils seront effacés, et vous les saisirez de nouveau dans Configuration, Mots de passe. Les paies, les fiches et les déclarations restent."),
    ("mdp_oublie_effacer", "Effacer ces mots de passe et en choisir un nouveau"),
    ("annuler", "Annuler"),
];

/// POURQUOI UN FICHIER ECRIT NE SE PREND PAS (`fichier_ecrit_sous`).
enum PasPris {
    /// Hors des dossiers ou la compagnie range ce qu'elle ecrit.
    Interdit,
    /// Plus dans son dossier.
    Introuvable,
    Panne(std::io::Error),
    /// La porte des sorties du mois n'a pas pu lire ce qu'elle ouvre (la liste des exercices clos, l'archive d'un
    /// exercice, sa copie, le disque) : sa panne, sa phrase dite par le nom du fichier et son exercice, sans chemin.
    PanneDeLaPorte(socle::echec::Echec),
    /// L'archive de l'exercice clos ne le porte pas (`SortiesDuMois::a_ouvrir`).
    PasDansLArchive(documents::sorties_du_mois::PasDansLArchive),
}

/// UN FICHIER QUE LE LOGICIEL A ECRIT SOUS LA COMPAGNIE `racine`, tel qu'il est sur le disque : seulement sous ses
/// exports, ses exercices, ses apercus ou le dossier d'un mois de ses sorties. Le servir (`/fichier-ecrit`) et
/// l'enregistrer ailleurs (`enregistrer_sous`) le prennent ici, et nulle part ailleurs. Celui d'un mois passe par la
/// porte des sorties du mois, comme tout ce qui s'en ouvre (`SortiesDuMois::a_ouvrir`) : un mois d'une annee close se
/// prend dans la copie que cette porte tire de l'archive de son exercice.
fn fichier_ecrit_sous(racine: &Path, chemin: &socle::fichiers::CheminRelatif) -> Result<PathBuf, PasPris> {
    // Sous l'un des dossiers permis, avant de rien demander au disque : un chemin d'ailleurs ne dit pas s'il existe.
    let mut permis = vec![
        documents::DossierDeTravail::Exports.sous(racine),
        documents::DossierHorsDuMois::Exercices.sous(racine),
        documents::DossierDeTravail::Apercus.sous(racine),
    ];
    let fichier = racine.join(chemin.texte());
    // Sous les sorties, le dossier qui porte le nom d'un mois, et lui seul : lu dans le chemin, sans rien demander au disque.
    let des_mois = documents::DossierDuMois::des_mois(racine);
    let mut le_mois = None;
    if let Ok(sous) = fichier.strip_prefix(&des_mois) {
        if let Some(n) = sous.components().next().map(|c| c.as_os_str()) {
            le_mois = socle::mois::Mois::du_nom(n);
            permis.extend(le_mois.map(|_| des_mois.join(n)));
        }
    }
    let Some(sien) = permis.iter().find(|d| fichier.starts_with(d)) else { return Err(PasPris::Interdit) };
    // D'un mois, par la porte de ses sorties : hors de la compagnie, c'est la copie qu'elle a tiree de l'archive.
    let fichier = match le_mois {
        Some(m) => match documents::sorties_du_mois::SortiesDuMois::a_ouvrir(racine, chemin) {
            Ok(Ok(f)) => f,
            Ok(Err(pas_la)) => return Err(PasPris::PasDansLArchive(pas_la)),
            Err(panne) => {
                let dite = format!("Le fichier {} de l'exercice {} ne se lit pas.", chemin.nom(), m.annee());
                return Err(PasPris::PanneDeLaPorte(panne.reformuler(|_| dite)));
            }
        },
        None => fichier,
    };
    if !fichier.starts_with(racine) {
        return match fichier.is_file() {
            true => Ok(fichier),
            false => Err(PasPris::Introuvable),
        };
    }
    // Puis tel qu'il est sur le disque, liens suivis, et son dossier aussi : un lien pose dans `exports/` vers un
    // autre dossier ne s'y sert pas. Ce qui est lu est ce qui a ete verifie.
    let vrai = match fichier.canonicalize() {
        Ok(v) if v.is_file() => v,
        Ok(_) => return Err(PasPris::Introuvable),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(PasPris::Introuvable),
        Err(e) => return Err(PasPris::Panne(e)),
    };
    // Le dossier permis, tel qu'il est sur le disque, est lui-meme dans la compagnie : un dossier permis qui serait un
    // lien vers ailleurs ne se sert pas.
    match (sien.canonicalize(), racine.canonicalize()) {
        (Ok(d), Ok(r)) if vrai.starts_with(&d) && d.starts_with(&r) => {}
        (Ok(_), Ok(_)) => return Err(PasPris::Interdit),
        (Err(e), _) | (_, Err(e)) => return Err(PasPris::Panne(e)),
    }
    Ok(vrai)
}
