//! LE BRIDAGE PAR DEFAUT (debloque tant que rien ne dit qu'il est bride) : `compagnie/src/bridage.rs`, sur des
//! installations de test.
//!
//! - une installation neuve (une archive de la Release decompressee : `logiciel/` sans `EDITION.json`, rien a cote) est
//!   debloquee, et le geste de l'accueil la bride (`.edition.json`), puis la debloque ;
//! - seul `.edition.json` « bride » bride, et un `.edition.json` illisible ne debloque pas ;
//! - le paquet soude (`logiciel/EDITION.json`, `"edition": "bride"`) l'emporte toujours, et le geste n'y fait rien ;
//! - l'accueil bride ne propose pas les compagnies reelles de l'installation, debloque si.
//! - le branchement : une fictive livree joue ses envois, une fictive ajoutee recoit le message, toute autre envoie.

use std::path::{Path, PathBuf};

use compagnie::bridage::{est_bride_de, paquet_soude_de};
use compagnie::installation::liste_de;

use crate::outils::dossier_de_test;

/// Une installation telle qu'une archive la pose : `logiciel/` (sans `EDITION.json`), rien a cote.
fn installation(nom: &str) -> PathBuf {
    let d = dossier_de_test("bridage", nom);
    std::fs::create_dir_all(d.join("logiciel")).unwrap();
    std::fs::write(d.join("logiciel").join("VERSION"), "2026.10.22\n").unwrap();
    d
}

fn geste(inst: &Path, mot: &str) {
    std::fs::write(inst.join(".edition.json"), format!("{{\"edition\": \"{}\"}}", mot)).unwrap();
}

#[test]
fn sans_rien_qui_dise_bride_le_logiciel_est_debloque() {
    let inst = installation("neuve");
    assert!(!inst.join("logiciel/EDITION.json").exists() && !inst.join(".edition.json").exists());
    assert!(!est_bride_de(&inst), "une archive decompressee dans un dossier neuf s'ouvre debloquee");
    assert!(!paquet_soude_de(&inst));
}

#[test]
fn seul_le_geste_bride() {
    let inst = installation("seul-le-geste");
    geste(&inst, "debloque");
    assert!(!est_bride_de(&inst), "un .edition.json « debloque »");
    geste(&inst, "complete");
    assert!(!est_bride_de(&inst), "« complete » se lit debloque");
    geste(&inst, "bride");
    assert!(est_bride_de(&inst));
    std::fs::write(inst.join(".edition.json"), "pas du json").unwrap();
    assert!(est_bride_de(&inst), "un .edition.json illisible ne debloque pas");
    std::fs::remove_file(inst.join(".edition.json")).unwrap();
    // Une cle `defaut` dans `logiciel/EDITION.json` ne se lit pas : elle ne bride rien.
    std::fs::write(inst.join("logiciel").join("EDITION.json"), r#"{"defaut": "bride"}"#).unwrap();
    assert!(!est_bride_de(&inst), "seul .edition.json bride");
}

#[test]
fn l_accueil_bride_ne_propose_que_les_fictives() {
    let inst = installation("accueil");
    for c in ["compagnies/essai", "fictives/fictive-essai"] {
        crate::outils::ecrire(&inst.join(c), "config/entreprise.json", &serde_json::json!({"nom_affichage": c}));
    }
    let reelles = |inst: &Path| liste_de(inst).unwrap().into_iter().filter(|c| c.reelle).count();
    assert_eq!(reelles(&inst), 1, "debloque par defaut : la compagnie reelle");
    geste(&inst, "bride");
    assert_eq!(reelles(&inst), 0, "bride par le geste : pas de compagnie reelle");
    assert_eq!(liste_de(&inst).unwrap().len(), 1, "la fictive");
}

