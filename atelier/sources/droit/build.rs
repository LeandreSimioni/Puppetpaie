#![forbid(unsafe_code)]
//! LES DONNEES LIVREES, chaque phrase qu'elles designent prise entiere dans son texte.
use std::path::{Path, PathBuf};

use officiel::depot::{Depot, Donnee};

fn suivi(chemin: PathBuf) -> PathBuf {
    println!("cargo:rerun-if-changed={}", chemin.display());
    chemin
}

/// Les fichiers de donnees sous `dossier`, par leur nom sous `racine`.
fn donnees(racine: &Path, dossier: PathBuf, out: &mut Vec<Donnee>) {
    let mut chemins: Vec<PathBuf> = std::fs::read_dir(suivi(dossier)).unwrap().map(|e| e.unwrap().path()).collect();
    chemins.sort();
    for p in chemins {
        if p.is_dir() {
            donnees(racine, p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            let nom = p.strip_prefix(racine).unwrap().to_str().unwrap().replace('\\', "/");
            out.push(Donnee { nom, texte: std::fs::read_to_string(suivi(p)).unwrap() });
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let depot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let racine = depot.join("logiciel/donnees");
    let mut livrees = Vec::new();
    donnees(&racine, racine.clone(), &mut livrees);
    let lire = |chemin: &str| std::fs::read(suivi(depot.join(chemin))).map_err(|e| socle::refus!("{} : {}", chemin, e));
    let citees = match Depot::nouveau(&lire).citees(&livrees) {
        Ok(citees) => citees,
        Err(fautes) => panic!("LE LOGICIEL NE SE FABRIQUE PAS : {} phrase(s) que leur texte ne porte pas.\n{}", fautes.len(), fautes.join("\n")),
    };
    let sortie = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut liste = String::new();
    for d in &citees {
        let p = sortie.join("donnees").join(&d.nom);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, &d.texte).unwrap();
        liste.push_str(&format!("({:?}, include_str!(concat!(env!(\"OUT_DIR\"), \"/donnees/{}\"))),\n", d.nom, d.nom));
    }
    std::fs::write(sortie.join("donnees.rs"), format!("&[\n{}]", liste)).unwrap();
}
