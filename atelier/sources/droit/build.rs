#![forbid(unsafe_code)]
//! LES DONNEES LIVREES, chaque phrase qu'elles designent prise entiere dans son texte, et les regles que ces phrases disent.
use std::path::{Path, PathBuf};

use compilateur::{Branchee, Langue};
use officiel::depot::{Depot, Donnee};
use socle::grandeurs::{Brut, IndemniteDeFinDeContrat};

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

/// Chaque regle de la liste, lue dans le texte que sa donnee cite : son nom, et ce qui en part avec le logiciel.
macro_rules! regles_des_textes {
    ($($nom:ident: $recoit:ty => $rend:ty, $donnee:literal, $ou:literal;)*) => {
        fn regles(langue: &Langue, donnees: &[Donnee]) -> Vec<(&'static str, Result<String, String>)> {
            let texte = |nom: &str| donnees.iter().find(|d| d.nom == nom).map(|d| d.texte.as_str()).ok_or_else(|| format!("{} n'est pas une donnée livrée", nom));
            vec![$((stringify!($nom), texte($donnee).and_then(|t| Branchee::<$recoit, $rend>::de_la_donnee(langue, t, $ou)))),*]
        }
    };
}

include!("src/regles_des_textes/liste.rs");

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
    let langue = Langue::du_depot().unwrap();
    let sortie = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let mut liste = String::new();
    for d in &citees {
        let p = sortie.join("donnees").join(&d.nom);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, &d.texte).unwrap();
        liste.push_str(&format!("({:?}, include_str!(concat!(env!(\"OUT_DIR\"), \"/donnees/{}\"))),\n", d.nom, d.nom));
    }
    std::fs::create_dir_all(sortie.join("regles")).unwrap();
    suivi(PathBuf::from("src/regles_des_textes/liste.rs"));
    for (nom, regle) in regles(&langue, &citees) {
        match regle {
            Ok(r) => std::fs::write(sortie.join("regles").join(format!("{}.json", nom)), r).unwrap(),
            Err(e) => panic!("LE LOGICIEL NE SE FABRIQUE PAS : la règle « {} » ne sort pas de son texte.\n{}", nom, e),
        }
    }
    let typees = suivi(PathBuf::from("../equivalence/regles"));
    for f in std::fs::read_dir(&typees).unwrap() {
        suivi(f.unwrap().path());
    }
    match equivalence::Mots::du_logiciel().and_then(|m| m.du_dossier(&typees)) {
        Ok(rust) => std::fs::write(sortie.join("regles_typees.rs"), rust).unwrap(),
        Err(e) => panic!("LE LOGICIEL NE SE FABRIQUE PAS : une règle en français typé ne donne pas son Rust.\n{}", e),
    }
    std::fs::write(sortie.join("donnees.rs"), format!("&[\n{}]", liste)).unwrap();
}
