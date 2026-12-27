//! Identifie le commit des sources : `PAIE_COMMIT`. La marque des sources que l'etat garde de l'ouverture porte est
//! celle des routes (`routes/build.rs`).
//!
//! Et refuse de fabriquer le programme quand une valeur livree n'a pas son texte (`fabrication/sources.rs`).
#![forbid(unsafe_code)]

#[path = "fabrication/sources.rs"]
mod sources;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=fabrication");
    let fautes = sources::fautes();
    assert!(fautes.is_empty(), "LE LOGICIEL NE SE FABRIQUE PAS : {} valeur(s) sans leur texte.\n{}", fautes.len(), fautes.join("\n"));
    // LE COMMIT DES SOURCES, que la fenetre de l'atelier montre a la place d'une version publiee : `logiciel/VERSION`
    // ne change qu'a la publication. Sans git, rien.
    let commit = std::process::Command::new("git")
        .args(["log", "-1", "--format=%h du %cd", "--date=format:%d/%m/%Y"])
        .output()
        .ok()
        .filter(|s| s.status.success())
        .map(|s| String::from_utf8_lossy(&s.stdout).trim().to_string())
        .unwrap_or_default();
    println!("cargo:rustc-env=PAIE_COMMIT={}", commit);
    // Un commit neuf refait la marque : le journal de HEAD bouge a chaque commit.
    if let Some(git) = std::process::Command::new("git")
        .args(["rev-parse", "--absolute-git-dir"])
        .output()
        .ok()
        .filter(|s| s.status.success())
        .map(|s| String::from_utf8_lossy(&s.stdout).trim().to_string())
    {
        println!("cargo:rerun-if-changed={}/HEAD", git);
        println!("cargo:rerun-if-changed={}/logs/HEAD", git);
    }
}
