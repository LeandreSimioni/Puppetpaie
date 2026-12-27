//! `textes` : le programme des textes deposes et du garde avant commit, jamais livre (`textes::commandes`).
#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    textes::commandes::lancer(&socle::ligne::arguments())
}
