//! Les tests du droit : l'exemple d'un texte depose, et ce qu'une version d'avant a ecrit. Un fichier seul : `cargo nextest run --cargo-profile essais -p droit -E 'test(/^<fichier>::/)'`.
#![forbid(unsafe_code)]

#[path = "../outils/mod.rs"]
mod outils;

mod allocation;
mod caisse_conges;
mod catalogue;
mod clauses;
mod contexte;
mod emplois;
mod essai;
mod maintien;
mod maladie;
mod minima;
mod pas;
mod mois_incomplet;
mod plafond;
mod reduction;
