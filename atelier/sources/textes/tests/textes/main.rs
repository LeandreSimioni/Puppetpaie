//! Les essais des textes : le garde avant commit et le verrou des donnees reelles, chaque texte cite suivi, et chaque
//! convention suivie servie. Un fichier seul : `cargo nextest run --cargo-profile essais -p textes -E 'test(/^<fichier>::/)'`.
#![forbid(unsafe_code)]

mod outils;

mod conventions_servies;
mod donnees_reelles;
mod veille;
mod verifier_avant_commit;
