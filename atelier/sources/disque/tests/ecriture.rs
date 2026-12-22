//! L'ecriture des fichiers (`ecriture`) et le verrou des compteurs (`verrou`). Un JSON de la compagnie s'ecrit en LF,
//! avec un saut final, ses dossiers crees ; le verrou des compteurs n'est rendu que par celui qui le tient, et un
//! verrou abandonne se reprend.
#![forbid(unsafe_code)]

use disque::ecriture::ecrire_json;
use disque::verrou;
use std::path::PathBuf;

fn dossier(nom: &str) -> PathBuf {
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("ecriture").join(nom);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn ecrire_json_en_lf_avec_saut_final_et_dossiers() {
    let d = dossier("json");
    let f = d.join("a/b/c.json");
    // Le nombre se lit par son texte (`arbitrary_precision`) : `2.0` s'écrit tel qu'il est écrit.
    let v: serde_json::Value = serde_json::from_str(r#"{"é": [1, 2.0]}"#).unwrap();
    ecrire_json(&f, &v, 2).unwrap();
    assert_eq!(std::fs::read(&f).unwrap(), "{\n  \"é\": [\n    1,\n    2.0\n  ]\n}\n".as_bytes());
}

#[test]
fn le_verrou_se_prend_se_refuse_se_rend() {
    let d = dossier("verrou");
    let p = d.join(".compteurs.verrou");
    assert_eq!(verrou::prendre(&p, "moi pid 1 x", verrou::DELAI_VERROU).unwrap(), Ok(()));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "moi pid 1 x");
    let refus = verrou::prendre(&p, "autre pid 2 y", verrou::DELAI_VERROU).unwrap().unwrap_err();
    assert_eq!(refus.detenteur, "moi pid 1 x");
    // Le sortant ne retire que le sien.
    verrou::rendre(&p, "autre pid 2 y").unwrap();
    assert!(p.exists());
    verrou::rendre(&p, "moi pid 1 x").unwrap();
    assert!(!p.exists());
}

#[test]
fn un_verrou_perime_est_repris() {
    let d = dossier("perime");
    let p = d.join(".compteurs.verrou");
    std::fs::write(&p, "mort pid 9 z").unwrap();
    // Delai nul : tout verrou existant est deja abandonne.
    assert_eq!(verrou::prendre(&p, "moi pid 1 x", std::time::Duration::ZERO).unwrap(), Ok(()));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "moi pid 1 x");
}
