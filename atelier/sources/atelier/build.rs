//! Identifie les sources de l'atelier : `ATELIER_SOURCES` (l'empreinte des sources de l'atelier et de chaque crate dont
//! il depend, et du verrou de l'espace : `../empreinte.rs`). Le binaire la compare, a son lancement, a celle des sources
//! presentes (`fraicheur`) : un binaire garde dans le depot qui date d'avant elles le dit.
#![forbid(unsafe_code)]

include!("../empreinte.rs");

/// Le verrou commun, que la marque couvre avec les sources.
const VERROU: &str = "../Cargo.lock";

fn main() {
    println!("cargo:rustc-env=ATELIER_SOURCES={:016x}", empreinte_des_sources(std::path::Path::new("."), &[], VERROU, true));
}
