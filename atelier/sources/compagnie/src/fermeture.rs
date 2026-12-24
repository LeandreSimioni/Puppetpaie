//! LA FERMETURE INATTENDUE DE LA FENETRE (Léandre, 18/12/2026 : « Il s'est fermé plusieurs fois », sans qu'aucun incident
//! ne le dise) : chaque fermeture que la personne n'a pas demandée arrive chez l'éditeur en incident.
//!
//! Une fenêtre qui s'ouvre pose son témoin (`temoin_de`, dans son dossier sur le poste : `instance::dossier_local`, sous
//! le port de sa page, son identité : deux fenêtres qui partagent un dossier, sans créneau réservé, ont chacune le sien) ;
//! elle le lève en se fermant par son seul chemin (`fermer_proprement` : le bouton, la croix, la mise à jour, le
//! déplacement, la fin du navigateur, et la fin que le système demande, à l'arrêt du poste ou à la fin de la session :
//! WM_ENDSESSION sous Windows, SIGTERM ailleurs). Une fermeture qui ne passe pas par là (une panique, un arrêt brutal du
//! processus, une coupure) le laisse sur le disque : la fenêtre suivante sur le même port le trouve. Si le système a
//! démarré depuis son dernier battement, le poste s'est éteint ou a redémarré la fenêtre ouverte, ce que la personne a
//! voulu : le témoin se lève sans rien dire (`la_precedente`). Sinon, c'est un incident « fermeture inattendue », noté dans la compagnie
//! qui était ouverte (dès le lancement si elle est encore là, et il part aussitôt, sans qu'elle s'ouvre : c'est peut-être
//! elle qui ferme la fenêtre ; sinon dans la première qui s'ouvre : un incident ne part que d'une compagnie,
//! `routes::filet`). Le témoin dit ce qu'on en sait : la version, la durée de la séance (jusqu'à la
//! dernière minute où elle vivait), la dernière panique (son endroit, son message), les routes qui se faisaient (`pendant`) et les dernières actions du fil
//! (`diagnostic::fil`, celles que tout incident joint), prises au plus une fois par minute (`tenir`). L'incident passe la
//! frontière et le caviardage comme tout incident (`incidents::noter`) ; rien ne s'en dit à l'écran.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use socle::echec::R;
use socle::temps::maintenant_ms;

/// Le témoin de la séance de la fenêtre au port `port`, dans son dossier sur le poste.
fn temoin_de(dossier: &Path, port: u16) -> PathBuf {
    dossier.join(format!("seance-en-cours-{}.json", port))
}
/// Le témoin se reprend au plus une fois par minute : la durée d'une séance fermée sans prévenir se sait à la minute.
const TENIR_MS: u64 = 60_000;

/// LE TEMOIN D'UNE SEANCE, tel qu'il s'écrit : son début, la dernière fois qu'elle vivait, la version qui tournait, la
/// compagnie ouverte, sa dernière panique et ses dernières actions.
///
/// Témoin de la séance d'une fenêtre : dans son dossier sur le poste, un par port de sa page : deux fenêtres qui
/// partagent un dossier ont chacune le sien) : son début, la dernière minute où elle vivait, la version, la compagnie
/// ouverte, sa dernière panique et ses dernières actions ; posé à l'ouverture, levé par la fermeture voulue (le bouton,
/// la croix, la mise à jour, la fin que le système demande à l'arrêt du poste ou à la fin de la session) ; trouvé au
/// lancement suivant sur le même port, il devient l'incident « fermeture inattendue », sauf si le système a redémarré
/// depuis sa dernière minute, et se lève alors sans rien dire.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Temoin {
    debut_ms: u64,
    vu_ms: u64,
    version: Option<crate::maj::VersionDuLogiciel>,
    compagnie: Option<PathBuf>,
    panique: Option<Panique>,
    gestes: Vec<String>,
    /// Les routes qui se faisaient, chacune par son nom ; absent d'un témoin posé par une version d'avant.
    #[serde(default)]
    en_cours: Vec<String>,
}

/// UNE PANIQUE DE LA SEANCE : quand, son endroit (« calcul.rs:614 ») et son message.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Panique {
    quand_ms: u64,
    ou: String,
    message: String,
}

/// Ce que la fenêtre sait de la séance d'avant, qui ne s'est pas fermée : son témoin, ou la phrase qui dit qu'il ne se
/// lit pas (il s'écrivait quand elle s'est arrêtée).
enum TemoinLu {
    Lu(Temoin),
    Illisible(String),
}

/// LA SEANCE D'AVANT, qui ne s'est pas fermée et dont le poste n'a pas redémarré depuis : son témoin, et, quand on n'a pas
/// su le dire, pourquoi (`redemarrage_illisible` : l'heure du démarrage du système, ou celle du dernier battement, ne se
/// lit pas ; l'incident se note alors, et le dit).
struct Precedente {
    temoin: TemoinLu,
    redemarrage_illisible: Option<String>,
}

/// LA SEANCE DE CETTE FENETRE : son témoin (où il s'écrit, ce qu'il dit) et la séance d'avant, tant qu'elle n'est pas
/// notée.
struct Seance {
    chemin: PathBuf,
    temoin: Mutex<Temoin>,
    precedente: Mutex<Option<Precedente>>,
    /// Le témoin s'écrit encore ; faux dès que la fenêtre se ferme par son chemin. Tenu le temps d'une écriture : deux
    /// routes ne posent pas un témoin plus vieux sur un plus récent.
    ecrit: Mutex<bool>,
}

/// La séance de la fenêtre de ce processus ; aucune hors d'une fenêtre (`moteur route`, les essais d'une route).
static SEANCE: OnceLock<Seance> = OnceLock::new();

fn tenu<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    }
}

/// Le témoin `t` sur le disque, d'un coup (le fichier d'à côté prend sa place) : une fenêtre qui s'arrête pendant
/// l'écriture laisse le témoin d'avant, entier. Sans marche : la panique l'écrit aussi (`noter_la_panique`).
fn ecrire(chemin: &Path, t: &Temoin) -> R<()> {
    let provisoire = chemin.with_extension("tmp");
    std::fs::write(&provisoire, socle::ecriture::json_en_ligne(t)).map_err(|e| socle::echec::du_disque(&provisoire, &e))?;
    std::fs::rename(&provisoire, chemin).map_err(|e| socle::echec::du_disque(chemin, &e))
}

impl Seance {
    /// Le témoin tel qu'il est maintenant, sur le disque. L'échec va au fil d'erreur du processus : il n'arrête ni une route
    /// ni une panique.
    fn poser(&self) {
        let ecrit = match self.ecrit.try_lock() {
            Ok(g) => g,
            // Une panique née pendant une écriture ne s'attend pas elle-même.
            Err(_) if std::thread::panicking() => return,
            Err(_) => tenu(&self.ecrit),
        };
        if !*ecrit {
            return;
        }
        let t = tenu(&self.temoin).clone();
        if let Err(e) = ecrire(&self.chemin, &t) {
            eprintln!("Le témoin de la séance ne s'écrit pas : {}", e.phrase);
        }
    }
}

/// AU LANCEMENT DE LA FENETRE (`dossier` : le sien sur le poste ; `port` : celui de sa page) : le témoin d'une séance
/// d'avant dit qu'elle ne s'est pas fermée ; elle se note tout de suite dans sa compagnie si elle est encore là
/// (`noter_la_precedente`), sinon dans la première qui s'ouvre. Puis le témoin de cette séance se pose. Rend la compagnie
/// où elle vient de se noter : son incident peut partir.
pub fn ouvrir(dossier: &Path, port: u16) -> R<Option<PathBuf>> {
    let chemin = temoin_de(dossier, port);
    let precedente = match chemin.is_file() {
        false => None,
        true => la_precedente(&chemin),
    };
    let ouverte = match &precedente {
        Some(Precedente { temoin: TemoinLu::Lu(t), .. }) => t.compagnie.clone().filter(|r| r.is_dir()),
        Some(Precedente { temoin: TemoinLu::Illisible(_), .. }) | None => None,
    };
    let t = maintenant_ms();
    let temoin = Temoin { debut_ms: t, vu_ms: t, version: crate::incidents::version(), compagnie: None, panique: None, gestes: Vec::new(), en_cours: Vec::new() };
    std::fs::create_dir_all(dossier).map_err(|e| socle::echec::du_disque(dossier, &e))?;
    ecrire(&chemin, &temoin)?;
    if SEANCE.set(Seance { chemin, temoin: Mutex::new(temoin), precedente: Mutex::new(precedente), ecrit: Mutex::new(true) }).is_err() {
        return Err(socle::echec::refus("Une seconde fenêtre s'ouvre dans le même processus : son témoin ne se pose pas."));
    }
    match ouverte {
        Some(racine) => noter_la_precedente(&racine).map(|()| Some(racine)),
        None => Ok(None),
    }
}

/// LE TEMOIN `chemin` D'UNE SEANCE D'AVANT, qui ne s'est pas fermée par son chemin. Le système a démarré après son
/// dernier battement (`vu_ms`, ou, le témoin illisible, l'heure où il s'est écrit pour la dernière fois) : le poste s'est
/// éteint ou a redémarré la fenêtre ouverte, ce n'est pas une fermeture inattendue, et rien ne se note (`None`). Sinon,
/// la séance d'avant ; quand l'une des deux heures ne se lit pas, avec pourquoi.
fn la_precedente(chemin: &Path) -> Option<Precedente> {
    let temoin = match disque::forme::lire_fichier::<Temoin>(chemin, "Le témoin de la séance d'avant ne se lit pas.") {
        Ok(t) => TemoinLu::Lu(t),
        Err(e) => TemoinLu::Illisible(e.phrase.to_string()),
    };
    let battement = match &temoin {
        TemoinLu::Lu(t) => Ok(t.vu_ms),
        TemoinLu::Illisible(_) => ecrit_a_ms(chemin),
    };
    match battement.and_then(|b| demarrage_du_systeme_ms().map(|d| d > b)) {
        Ok(true) => None,
        Ok(false) => Some(Precedente { temoin, redemarrage_illisible: None }),
        Err(pourquoi) => Some(Precedente { temoin, redemarrage_illisible: Some(pourquoi) }),
    }
}

/// L'heure où le fichier `chemin` s'est écrit pour la dernière fois, en millisecondes depuis 1970.
fn ecrit_a_ms(chemin: &Path) -> Result<u64, String> {
    let quand = std::fs::metadata(chemin).and_then(|m| m.modified()).map_err(|e| format!("l'heure du témoin ne se lit pas : {}", e))?;
    let depuis = quand.duration_since(std::time::UNIX_EPOCH).map_err(|e| format!("l'heure du témoin est avant 1970 : {}", e))?;
    u64::try_from(depuis.as_millis()).map_err(|e| format!("l'heure du témoin ne tient pas : {}", e))
}

/// L'HEURE DU DEMARRAGE DU SYSTEME, en millisecondes depuis 1970, telle que le système la dit : sous Linux, `btime` de
/// `/proc/stat` (en secondes) ; sous Windows, l'heure qu'il est moins le temps écoulé depuis le démarrage
/// (`disque::systeme::depuis_le_demarrage_ms`) ; sous macOS, `kern.boottime` (`sysctl`). Ailleurs, elle ne se lit pas.
#[cfg(target_os = "linux")]
fn demarrage_du_systeme_ms() -> Result<u64, String> {
    let stat = disque::fichiers::texte("/proc/stat").map_err(|e| format!("/proc/stat ne se lit pas : {}", e))?;
    let s = stat.lines().find_map(|l| l.strip_prefix("btime ")).ok_or_else(|| "/proc/stat ne dit pas btime".to_string())?;
    let s: u64 = s.trim().parse().map_err(|e| format!("btime de /proc/stat : {}", e))?;
    Ok(s * 1000)
}

#[cfg(windows)]
fn demarrage_du_systeme_ms() -> Result<u64, String> {
    maintenant_ms().checked_sub(disque::systeme::depuis_le_demarrage_ms()).ok_or_else(|| "l'heure du poste est avant son démarrage".to_string())
}

#[cfg(target_os = "macos")]
fn demarrage_du_systeme_ms() -> Result<u64, String> {
    // « { sec = 1734512345, usec = 123456 } Wed Dec 18 09:12:25 2026 »
    let o = std::process::Command::new("sysctl").args(["-n", "kern.boottime"]).stdin(std::process::Stdio::null()).output().map_err(|e| format!("sysctl : {}", e))?;
    let t = String::from_utf8_lossy(&o.stdout).into_owned();
    let champ = |nom: &str| -> Result<u64, String> {
        let apres = t.split(&format!("{} = ", nom)).nth(1).ok_or_else(|| format!("kern.boottime ne dit pas {} : {}", nom, t.trim()))?;
        let chiffres: String = apres.chars().take_while(char::is_ascii_digit).collect();
        chiffres.parse().map_err(|e| format!("kern.boottime, {} : {}", nom, e))
    };
    Ok(champ("sec")? * 1000 + champ("usec")? / 1000)
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
fn demarrage_du_systeme_ms() -> Result<u64, String> {
    Err(format!("{} ne dit pas l'heure de son démarrage au moteur", std::env::consts::OS))
}

/// Ce programme sert-il une fenêtre ? Non en ligne de commande, qui s'arrête avec sa route.
pub fn dans_une_fenetre() -> bool {
    SEANCE.get().is_some()
}

/// PENDANT LA SEANCE, à chaque demande de la page : la compagnie ouverte (`compagnie`), et au plus une fois par minute
/// la dernière heure où la fenêtre vivait et ses dernières actions (`diagnostic::fil`). Hors d'une fenêtre, rien.
pub fn tenir(compagnie: Option<&Path>) {
    let Some(s) = SEANCE.get() else { return };
    let maintenant = maintenant_ms();
    {
        let t = tenu(&s.temoin);
        if t.compagnie.as_deref() == compagnie && maintenant.saturating_sub(t.vu_ms) < TENIR_MS {
            return;
        }
    }
    // Le fil se lit hors du témoin : la panique ne prend que lui (`noter_la_panique`).
    let gestes = crate::diagnostic::fil(maintenant);
    {
        let mut t = tenu(&s.temoin);
        t.compagnie = compagnie.map(Path::to_path_buf);
        t.vu_ms = maintenant;
        t.gestes = gestes;
    }
    s.poser();
}

/// LE TEMPS D'UNE ROUTE, le témoin la nomme, et la compagnie `racine` qu'elle lit : une fenêtre qui s'arrête au milieu dit
/// laquelle, même avant que la compagnie ait fini de s'ouvrir. Hors d'une fenêtre, rien.
#[must_use = "la route n'est nommée que le temps que cette valeur vit"]
pub fn pendant(route: &str, racine: Option<&Path>) -> RouteEnCours {
    let nom = route.to_string();
    if let Some(s) = SEANCE.get() {
        {
            let mut t = tenu(&s.temoin);
            t.en_cours.push(nom.clone());
            if let Some(r) = racine {
                t.compagnie = Some(r.to_path_buf());
            }
        }
        s.poser();
    }
    RouteEnCours(nom)
}

/// UNE ROUTE QUI SE FAIT (`pendant`) : le témoin l'oublie quand elle finit. Il s'écrit à la route suivante.
pub struct RouteEnCours(String);

impl Drop for RouteEnCours {
    fn drop(&mut self) {
        let Some(s) = SEANCE.get() else { return };
        let mut t = tenu(&s.temoin);
        if let Some(i) = t.en_cours.iter().position(|r| *r == self.0) {
            t.en_cours.remove(i);
        }
    }
}

/// UNE PANIQUE, d'où qu'elle vienne (`diagnostic::installer`) : elle s'écrit dans le témoin avant que la fenêtre se
/// ferme, et la fenêtre suivante la dit si celle-ci ne s'est pas fermée proprement. Une panique rattrapée (une route
/// tombée, déjà notée par sa route) ne fait rien de plus : la fenêtre se ferme ensuite par son chemin, et le témoin part.
pub fn noter_la_panique(ou: &str, message: &str) {
    let Some(s) = SEANCE.get() else { return };
    {
        let mut t = tenu(&s.temoin);
        t.panique = Some(Panique { quand_ms: maintenant_ms(), ou: ou.to_string(), message: message.to_string() });
        t.vu_ms = maintenant_ms();
    }
    s.poser();
}

/// LA FENETRE SE FERME PAR SON CHEMIN : son témoin part, et une route qui finit encore n'en pose plus. Hors d'une fenêtre,
/// rien.
pub fn fermer_proprement() -> R<()> {
    let Some(s) = SEANCE.get() else { return Ok(()) };
    let mut ecrit = tenu(&s.ecrit);
    *ecrit = false;
    match std::fs::remove_file(&s.chemin) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(socle::echec::du_disque(&s.chemin, &e)),
    }
}

/// CE QUE L'INCIDENT DIT D'UNE FERMETURE INATTENDUE : ce que son témoin en savait, ou qu'il ne se lisait pas.
#[derive(Serialize)]
#[serde(untagged)]
enum FermetureDite {
    Temoin {
        version: Option<crate::maj::VersionDuLogiciel>,
        /// La durée de la séance, jusqu'à la dernière minute où elle vivait (« 12:03 »).
        duree: String,
        derniere_panique: Option<PaniqueDite>,
        gestes: Vec<String>,
        /// Les routes commencées en dernier, dont l'une ne finissait peut-être pas.
        en_cours: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        redemarrage_illisible: Option<String>,
    },
    Illisible {
        temoin_illisible: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        redemarrage_illisible: Option<String>,
    },
}

/// La dernière panique de la séance : son endroit, son message, et quand, depuis le début de la séance.
#[derive(Serialize)]
struct PaniqueDite {
    ou: String,
    message: String,
    apres: String,
}

/// LA SEANCE D'AVANT, qui ne s'est pas fermée, se note dans la compagnie `racine` (à l'ouverture de la fenêtre si sa
/// compagnie est là, sinon à celle de la première compagnie, `Fenetre::ouvrir`), une fois. Rien quand il n'y en a pas.
pub fn noter_la_precedente(racine: &Path) -> R<()> {
    let Some(s) = SEANCE.get() else { return Ok(()) };
    let Some(p) = tenu(&s.precedente).take() else { return Ok(()) };
    let dite = |ms: u64| socle::temps::ecrit::minutes_et_secondes_dites(Duration::from_millis(ms));
    let redemarrage_illisible = p.redemarrage_illisible.clone();
    let (resume, detail) = match &p.temoin {
        TemoinLu::Lu(t) => (
            match &t.panique {
                Some(pa) => format!("Fermeture inattendue de la fenêtre, après une panique : {}", pa.message),
                // La route dite dans le résumé : deux fermetures pendant deux routes sont deux incidents.
                None => match t.en_cours.last() {
                    Some(route) => format!("Fermeture inattendue de la fenêtre, pendant {}", route),
                    None => "Fermeture inattendue de la fenêtre".to_string(),
                },
            },
            FermetureDite::Temoin {
                version: t.version.clone(),
                duree: dite(t.vu_ms.saturating_sub(t.debut_ms)),
                derniere_panique: t.panique.as_ref().map(|pa| PaniqueDite { ou: pa.ou.clone(), message: pa.message.clone(), apres: dite(pa.quand_ms.saturating_sub(t.debut_ms)) }),
                gestes: t.gestes.clone(),
                en_cours: t.en_cours.clone(),
                redemarrage_illisible,
            },
        ),
        TemoinLu::Illisible(phrase) => ("Fermeture inattendue de la fenêtre".to_string(), FermetureDite::Illisible { temoin_illisible: phrase.clone(), redemarrage_illisible }),
    };
    let ou = match &p.temoin {
        TemoinLu::Lu(Temoin { panique: Some(pa), .. }) => pa.ou.clone(),
        TemoinLu::Lu(_) | TemoinLu::Illisible(_) => "fenetre".to_string(),
    };
    let note = crate::incidents::Note {
        nature: crate::incidents::LOGICIEL,
        resume: &resume,
        ou: &ou,
        quoi: crate::incidents::FERMETURE_INATTENDUE,
        detail,
        trace: None,
        // Le fil de cette séance n'a rien à voir : celui de la séance fermée est dans le détail.
        sans_contexte: true,
    };
    match crate::incidents::noter(racine, &note) {
        Ok(_) => Ok(()),
        Err(e) => {
            // Pas notée : elle attend la compagnie suivante.
            *tenu(&s.precedente) = Some(p);
            Err(e)
        }
    }
}
