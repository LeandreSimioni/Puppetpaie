//! `equivalence <chemin>` : d'un `.rs`, son francais type ; d'un autre fichier, son Rust ; d'un dossier, le Rust de toutes ses regles.

fn rendue() -> Result<String, String> {
    let chemin = std::env::args().nth(1).ok_or("equivalence <fichier>")?;
    let mots = equivalence::Mots::du_logiciel()?;
    if std::path::Path::new(&chemin).is_dir() {
        return mots.du_dossier(std::path::Path::new(&chemin));
    }
    let texte = std::fs::read_to_string(&chemin).map_err(|e| format!("{} : {}", chemin, e))?;
    if chemin.ends_with(".rs") { mots.en_francais(&mots.du_rust(&texte)?) } else { mots.en_rust(&mots.du_francais(&texte)?) }
}

fn main() -> std::process::ExitCode {
    match rendue() {
        Ok(t) => {
            print!("{}", t);
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", e);
            std::process::ExitCode::FAILURE
        }
    }
}
