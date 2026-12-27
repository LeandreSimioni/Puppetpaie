//! Les tests des declarations sur des valeurs, sans compagnie : l'echeance de la DSN, les expressions des formats de la
//! norme, la nationalite. Un fichier seul :
//! `cargo nextest run --cargo-profile essais -p declarations -E 'test(/^<fichier>::/)'`.
#![forbid(unsafe_code)]

#[path = "../outils/mod.rs"]
mod outils;

mod echeance_dsn;
mod nationalite;
mod usages_formats_ntt;
