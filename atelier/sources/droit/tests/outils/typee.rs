//! Les aides des tests du droit : un fichier livre ou un texte se lit par la porte du socle, dans son type.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

/// Les donnees livrees (`logiciel/donnees`).
pub fn code_livre() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees")
}

/// Un texte JSON lu par la porte du socle, dans son type.
pub fn lu<T: DeserializeOwned>(texte: &str) -> T {
    socle::forme::lire_texte(texte, "Le texte du test ne se lit pas.").unwrap_or_else(|e| panic!("{}", e.phrase))
}

/// Le fichier `chemin`, lu par la porte du socle, dans son type.
pub fn lire_chemin<T: DeserializeOwned>(chemin: &Path) -> T {
    let texte = std::fs::read_to_string(chemin).unwrap_or_else(|e| panic!("{} illisible : {}", chemin.display(), e));
    socle::forme::lire_texte(&texte, &format!("{} ne se lit pas.", chemin.display()))
        .unwrap_or_else(|e| panic!("{} : {}", chemin.display(), e.phrase))
}

/// Le fichier `rel` sous `racine`.
pub fn lire<T: DeserializeOwned>(racine: &Path, rel: &str) -> T {
    lire_chemin(&racine.join(rel))
}
