//! Les tests des documents sur des valeurs, sans compagnie : le bordereau contre les bordereaux preleves, l'attestation
//! employeur contre les paies, le motif d'un virement contre sa longueur. Les oracles sont dans `documents/tests/donnees/`. Un fichier seul :
//! `cargo nextest run --cargo-profile essais -p documents -E 'test(/^<fichier>::/)'`.
#![forbid(unsafe_code)]

#[path = "../outils/mod.rs"]
mod outils;

mod aer;
mod bordereau;
mod contrat_ecrit;
mod motif_de_virement;
mod virement_sepa;
