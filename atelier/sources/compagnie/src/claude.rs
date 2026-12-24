//! LES REGLAGES DE L'APPLI CLAUDE DU POSTE : une version d'avant y a pose ce programme, lance avec `mcp`. L'appli le lance
//! encore a chacune de ses ouvertures : il en retire alors son entree, et elle seule, puis s'arrete. Le fichier est celui
//! de l'appli (`atelier/reference/sources/reglages-de-claude/`, l. 78-80 et 86-100).

use std::path::PathBuf;
use std::process::ExitCode;

use socle::echec::R;
use socle::forme::Objet;

/// Le nom sous lequel PuppetPaie est pose dans les reglages de Claude.
const NOM: &str = "puppetpaie";
/// L'objet des serveurs d'outils, dans les reglages de Claude (l. 88).
const SERVEURS: &str = "mcpServers";

/// LE FICHIER DES REGLAGES DE CLAUDE sur ce poste (l. 78-80) : `%APPDATA%\Claude` sous Windows,
/// `~/Library/Application Support/Claude` sous macOS, `~/.config/Claude` ailleurs ; le dossier de configuration du
/// systeme se lit comme celui de la cle du poste (`coffre::dossier_cle_de`).
fn fichier_des_reglages() -> PathBuf {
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

/// RETIRE PUPPETPAIE DES REGLAGES DE CLAUDE, s'il y est ; tout le reste y reste tel quel. Des reglages qui ne se lisent
/// pas ne se touchent pas.
fn retirer() -> R<bool> {
    let chemin = fichier_des_reglages();
    let texte = match std::fs::read_to_string(&chemin) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(socle::echec::du_disque(&chemin, &e)),
    };
    let illisible = format!("Les réglages de l'appli Claude ne se lisent pas ({}) : rien n'y est écrit.", chemin.display());
    let mut reglages = Objet::du_texte(&texte, &illisible, &illisible)?;
    if !reglages.retirer_dans(SERVEURS, NOM) {
        return Ok(false);
    }
    disque::ecriture::ecrire_json(&chemin, &reglages, 2)?;
    Ok(true)
}

/// Le mot `mcp` : se retirer des reglages de Claude, et le dire (sur la sortie d'erreur, que l'appli garde a son journal).
pub fn commande() -> ExitCode {
    match retirer() {
        Ok(true) => eprintln!("PuppetPaie s'est retiré des réglages de l'appli Claude : il se pilote par « moteur route », ou par son assistant."),
        Ok(false) => eprintln!("PuppetPaie n'a plus de serveur d'outils : il se pilote par « moteur route », ou par son assistant."),
        Err(e) => {
            eprintln!("{}", e.en_lignes());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
