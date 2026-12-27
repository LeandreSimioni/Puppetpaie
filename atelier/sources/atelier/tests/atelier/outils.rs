//! Les aides des essais de l'atelier : les donnees livrees, et si une copie relevee se reecrit.

use std::path::{Path, PathBuf};

/// Les données livrées (`logiciel/donnees`).
pub fn code_livre() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees")
}

/// `PUPPETPAIE_REECRIRE_ORACLES=1` : les referentiels se reecrivent de leur texte depose au lieu de s'y comparer.
pub fn reecrire_oracles() -> bool {
    std::env::var("PUPPETPAIE_REECRIRE_ORACLES").is_ok_and(|v| v == "1")
}
