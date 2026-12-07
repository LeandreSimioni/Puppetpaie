//! Identifie les sources du calcul : `ENGAGEMENT_SOURCES` (l'empreinte des sources de l'engagement et de chaque crate
//! dont il depend, de celles du mur, qui lit ce que le calcul recoit, et du verrou de l'espace `Cargo.lock` :
//! `../empreinte.rs`). Chaque paie ecrite porte cette marque dans son empreinte (`empreinte::MOTEUR`) : un autre calcul
//! la refait.
#![forbid(unsafe_code)]

include!("../empreinte.rs");

/// Le verrou commun, que la marque couvre avec les sources.
const VERROU: &str = "../Cargo.lock";

/// Le mur lit le dossier de la compagnie pour le calcul (`mur::lu`) sans que l'engagement en depende : ce qu'il lit
/// change la paie, la marque le couvre.
const AUSSI: &[&str] = &["mur"];

fn main() {
    println!("cargo:rustc-env=ENGAGEMENT_SOURCES={:016x}", empreinte_des_sources(std::path::Path::new("."), AUSSI, VERROU, true));
}
