//! Les aides des essais de l'atelier : les donnees livrees, et les oracles.

use std::path::{Path, PathBuf};

#[path = "../../../socle/tests/outils/oracles.rs"]
pub mod oracles;
pub use oracles::*;

/// Les données livrées (`logiciel/donnees`).
pub fn code_livre() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees")
}
