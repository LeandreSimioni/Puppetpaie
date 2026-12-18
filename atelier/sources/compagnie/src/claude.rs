//! L'APPLI CLAUDE DU POSTE : « Installer pour Claude » (Configuration › Mots de passe) pose le serveur d'outils de
//! PuppetPaie, ce programme lance avec `mcp`, dans les reglages de l'appli, la ou elle les lit
//! (`atelier/reference/sources/reglages-de-claude/`, l. 78-80 et 86-100). L'agent s'y sert ensuite de la fenetre comme
//! la personne (`routes::mcp`). Le fichier est celui de l'appli : le moteur n'y pose que son entree, et garde le reste.

use std::path::PathBuf;

use serde::Serialize;
use socle::echec::R;
use socle::forme::Objet;

/// Le nom du serveur d'outils de PuppetPaie dans les reglages de Claude.
const NOM: &str = "puppetpaie";
/// L'objet des serveurs d'outils, dans les reglages de Claude (l. 88).
const SERVEURS: &str = "mcpServers";

/// UN SERVEUR D'OUTILS, tel que les reglages de Claude le disent (l. 89-98) : le programme, par son chemin absolu
/// (l. 182), et ses arguments.
#[derive(Serialize)]
struct Serveur {
    command: String,
    args: [&'static str; 1],
}

/// L'appli Claude peut-elle prendre PuppetPaie ici ? Pas dans le navigateur (la demo) : aucun programme ne s'y installe.
pub fn possible() -> bool {
    !cfg!(target_os = "wasi")
}

/// LE FICHIER DES REGLAGES DE CLAUDE sur ce poste (l. 78-80) : `%APPDATA%\Claude` sous Windows,
/// `~/Library/Application Support/Claude` sous macOS, `~/.config/Claude` ailleurs ; le dossier de configuration du
/// systeme se lit comme celui de la cle du poste (`coffre::dossier_cle_de`).
pub fn fichier_des_reglages() -> PathBuf {
    let env = crate::coffre::env_du_poste;
    let maison = || crate::coffre::maison_de(&env);
    let configuration = if cfg!(windows) {
        match env("APPDATA") {
            Some(b) => PathBuf::from(b),
            None => maison().join("AppData").join("Roaming"),
        }
    } else if cfg!(target_os = "macos") {
        maison().join("Library").join("Application Support")
    } else {
        match env("XDG_CONFIG_HOME") {
            Some(b) if std::path::Path::new(&b).is_absolute() => PathBuf::from(b),
            Some(_) | None => maison().join(".config"),
        }
    };
    configuration.join("Claude").join("claude_desktop_config.json")
}

/// Ce programme, en serveur d'outils.
fn ce_programme() -> R<Serveur> {
    let exe = std::env::current_exe().map_err(|e| socle::refus!("Le chemin de PuppetPaie sur ce poste ne se lit pas : {}.", e))?;
    let Some(chemin) = exe.to_str() else {
        return Err(socle::refus!("Le chemin de PuppetPaie sur ce poste n'est pas du texte : {}.", exe.display()));
    };
    Ok(Serveur { command: chemin.to_string(), args: ["mcp"] })
}

/// Les reglages tels que l'appli les a ecrits : aucun fichier, aucun reglage ; un fichier qui ne se lit pas se refuse,
/// et rien n'y est ecrit.
fn reglages() -> R<Objet> {
    let chemin = fichier_des_reglages();
    let texte = match std::fs::read_to_string(&chemin) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Objet::sans_cle()),
        Err(e) => return Err(socle::echec::du_disque(&chemin, &e)),
    };
    // La phrase de la porte (`du_texte`) est ecrite dans le code : elle se redit, le chemin a sa place.
    let illisible = "Les réglages de l'appli Claude ne se lisent pas.";
    Objet::du_texte(&texte, illisible, illisible)
        .map_err(|e| e.reformuler(|_| socle::cite!("Les réglages de l'appli Claude ne se lisent pas ({}) : rien n'y est écrit.", chemin.display())))
}

/// PuppetPaie est-il pose dans les reglages de Claude, avec ce programme ?
pub fn installe() -> R<bool> {
    Ok(reglages()?.porte_dans(SERVEURS, NOM, &ce_programme()?))
}

/// POSE PUPPETPAIE DANS LES REGLAGES DE CLAUDE (ce programme, `mcp`), et rend le fichier ecrit. L'appli le prend a sa
/// relance (l. 144).
pub fn installer() -> R<PathBuf> {
    let chemin = fichier_des_reglages();
    let mut r = reglages()?;
    let pas_un_objet = "Les réglages de l'appli Claude n'ont pas de liste de serveurs.";
    r.poser_dans(SERVEURS, NOM, &ce_programme()?, pas_un_objet).map_err(|e| {
        e.reformuler(|_| {
            socle::cite!("Les réglages de l'appli Claude ({}) ont un « {} » qui n'est pas une liste de serveurs : rien n'y est écrit.", chemin.display(), socle::forme::Mot(SERVEURS))
        })
    })?;
    socle::ecriture::ecrire_json(&chemin, &r, 2)?;
    Ok(chemin)
}
