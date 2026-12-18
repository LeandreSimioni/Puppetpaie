//! LA FERMETURE INATTENDUE DE LA FENETRE (Léandre, 18/12/2026 : « Il s'est fermé plusieurs fois », sans qu'aucun incident
//! ne le dise) : chaque fermeture que la personne n'a pas demandée arrive chez l'éditeur en incident.
//!
//! Une fenêtre qui s'ouvre pose son témoin (`TEMOIN`, dans son dossier sur le poste : `instance::dossier_local`) ; elle le
//! lève en se fermant par son seul chemin (`fermer_proprement` : le bouton, la croix, la mise à jour, le déplacement, la
//! fin du navigateur). Une fermeture qui ne passe pas par là (une panique, un arrêt du processus, une coupure) le laisse
//! sur le disque : la fenêtre suivante le trouve, et c'est un incident « fermeture inattendue », noté dans la compagnie
//! qui était ouverte (dès le lancement si elle est encore là, sinon dans la première qui s'ouvre : un incident ne part
//! que d'une compagnie, `routes::filet`). Le témoin dit ce qu'on en sait : la version, la durée de la séance (jusqu'à la
//! dernière minute où elle vivait), la dernière panique (son endroit, son message) et les dernières actions du fil
//! (`diagnostic::fil`, celles que tout incident joint), prises au plus une fois par minute (`tenir`). L'incident passe la
//! frontière et le caviardage comme tout incident (`incidents::noter`) ; rien ne s'en dit à l'écran.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use socle::echec::R;
use socle::temps::maintenant_ms;

/// Le témoin de la séance, dans le dossier de la fenêtre sur le poste.
const TEMOIN: &str = "seance-en-cours.json";
/// Le témoin se reprend au plus une fois par minute : la durée d'une séance fermée sans prévenir se sait à la minute.
const TENIR_MS: u64 = 60_000;

/// LE TEMOIN D'UNE SEANCE, tel qu'il s'écrit : son début, la dernière fois qu'elle vivait, la version qui tournait, la
/// compagnie ouverte, sa dernière panique et ses dernières actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Temoin {
    debut_ms: u64,
    vu_ms: u64,
    version: Option<crate::maj::VersionDuLogiciel>,
    compagnie: Option<PathBuf>,
    panique: Option<Panique>,
    gestes: Vec<String>,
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
enum Precedente {
    Lue(Temoin),
    Illisible(String),
}

/// LA SEANCE DE CETTE FENETRE : son témoin (où il s'écrit, ce qu'il dit) et la séance d'avant, tant qu'elle n'est pas
/// notée.
struct Seance {
    chemin: PathBuf,
    temoin: Mutex<Temoin>,
    precedente: Mutex<Option<Precedente>>,
}

/// La séance de la fenêtre de ce processus ; aucune hors d'une fenêtre (`moteur route`, les essais d'une route).
static SEANCE: OnceLock<Seance> = OnceLock::new();

fn tenu<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    }
}

/// Le témoin `t` sur le disque. Une écriture simple, sans marche ni verrou : la panique l'écrit aussi
/// (`noter_la_panique`), d'où qu'elle vienne.
fn ecrire(chemin: &Path, t: &Temoin) -> R<()> {
    std::fs::write(chemin, socle::ecriture::json_en_ligne(t)).map_err(|e| socle::echec::du_disque(chemin, &e))
}

/// AU LANCEMENT DE LA FENETRE (`dossier` : le sien sur le poste) : le témoin d'une séance d'avant dit qu'elle ne s'est
/// pas fermée ; elle se note tout de suite dans sa compagnie si elle est encore là (`noter_la_precedente`), sinon dans la
/// première qui s'ouvre. Puis le témoin de cette séance se pose.
pub fn ouvrir(dossier: &Path) -> R<()> {
    let chemin = dossier.join(TEMOIN);
    let precedente = match chemin.is_file() {
        false => None,
        true => Some(match socle::forme::lire_fichier::<Temoin>(&chemin, "Le témoin de la séance d'avant ne se lit pas.") {
            Ok(t) => Precedente::Lue(t),
            Err(e) => Precedente::Illisible(e.phrase.to_string()),
        }),
    };
    let ouverte = match &precedente {
        Some(Precedente::Lue(t)) => t.compagnie.clone().filter(|r| r.is_dir()),
        Some(Precedente::Illisible(_)) | None => None,
    };
    let t = maintenant_ms();
    let temoin = Temoin { debut_ms: t, vu_ms: t, version: crate::incidents::version(), compagnie: None, panique: None, gestes: Vec::new() };
    std::fs::create_dir_all(dossier).map_err(|e| socle::echec::du_disque(dossier, &e))?;
    ecrire(&chemin, &temoin)?;
    if SEANCE.set(Seance { chemin, temoin: Mutex::new(temoin), precedente: Mutex::new(precedente) }).is_err() {
        return Err(socle::echec::refus("Une seconde fenêtre s'ouvre dans le même processus : son témoin ne se pose pas."));
    }
    match ouverte {
        Some(racine) => noter_la_precedente(&racine),
        None => Ok(()),
    }
}

/// PENDANT LA SEANCE, à chaque demande de la page : la compagnie ouverte (`compagnie`), et au plus une fois par minute
/// la dernière heure où la fenêtre vivait et ses dernières actions (`diagnostic::fil`). Hors d'une fenêtre, rien.
pub fn tenir(compagnie: Option<&Path>) -> R<()> {
    let Some(s) = SEANCE.get() else { return Ok(()) };
    let maintenant = maintenant_ms();
    {
        let t = tenu(&s.temoin);
        if t.compagnie.as_deref() == compagnie && maintenant.saturating_sub(t.vu_ms) < TENIR_MS {
            return Ok(());
        }
    }
    // Le fil se lit hors du témoin : la panique ne prend que lui (`noter_la_panique`).
    let gestes = crate::diagnostic::fil(maintenant);
    let t = {
        let mut t = tenu(&s.temoin);
        t.compagnie = compagnie.map(Path::to_path_buf);
        t.vu_ms = maintenant;
        t.gestes = gestes;
        t.clone()
    };
    ecrire(&s.chemin, &t)
}

/// UNE PANIQUE, d'où qu'elle vienne (`diagnostic::installer`) : elle s'écrit dans le témoin avant que la fenêtre se
/// ferme, et la fenêtre suivante la dit si celle-ci ne s'est pas fermée proprement. Une panique rattrapée (une route
/// tombée, déjà notée par sa route) ne fait rien de plus : la fenêtre se ferme ensuite par son chemin, et le témoin part.
pub fn noter_la_panique(ou: &str, message: &str) {
    let Some(s) = SEANCE.get() else { return };
    let t = {
        let mut t = tenu(&s.temoin);
        t.panique = Some(Panique { quand_ms: maintenant_ms(), ou: ou.to_string(), message: message.to_string() });
        t.vu_ms = maintenant_ms();
        t.clone()
    };
    // La panique est en cours : l'échec d'écriture ne peut aller qu'au fil d'erreur du processus.
    if let Err(e) = ecrire(&s.chemin, &t) {
        eprintln!("Le témoin de la séance ne s'écrit pas : {}", e.phrase);
    }
}

/// LA FENETRE SE FERME PAR SON CHEMIN : son témoin part. Hors d'une fenêtre, rien.
pub fn fermer_proprement() -> R<()> {
    let Some(s) = SEANCE.get() else { return Ok(()) };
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
    },
    Illisible {
        temoin_illisible: String,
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
    let (resume, detail) = match &p {
        Precedente::Lue(t) => (
            match &t.panique {
                Some(pa) => format!("Fermeture inattendue de la fenêtre, après une panique : {}", pa.message),
                None => "Fermeture inattendue de la fenêtre".to_string(),
            },
            FermetureDite::Temoin {
                version: t.version.clone(),
                duree: dite(t.vu_ms.saturating_sub(t.debut_ms)),
                derniere_panique: t.panique.as_ref().map(|pa| PaniqueDite { ou: pa.ou.clone(), message: pa.message.clone(), apres: dite(pa.quand_ms.saturating_sub(t.debut_ms)) }),
                gestes: t.gestes.clone(),
            },
        ),
        Precedente::Illisible(phrase) => ("Fermeture inattendue de la fenêtre".to_string(), FermetureDite::Illisible { temoin_illisible: phrase.clone() }),
    };
    let ou = match &p {
        Precedente::Lue(Temoin { panique: Some(pa), .. }) => pa.ou.clone(),
        Precedente::Lue(_) | Precedente::Illisible(_) => "fenetre".to_string(),
    };
    let note = crate::incidents::Note {
        nature: crate::incidents::LOGICIEL,
        resume: &resume,
        ou: &ou,
        quoi: "FermetureInattendue",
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
