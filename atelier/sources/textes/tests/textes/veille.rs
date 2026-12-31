//! UN TEXTE CITE SONNE S'IL CHANGE (Léandre, 26/12/2026 : « Un calcul doit toujours être sourcé pour pouvoir périmer ») :
//! aucun ne se cite sans qu'on sache comment il se surveille, et une phrase qui n'y est plus nomme la valeur qu'elle fonde.

use std::path::Path;

use textes::veille::sans_suivi;

use crate::outils::code_livre;

fn depot() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn chaque_texte_cite_est_suivi() {
    let sans = sans_suivi(&depot(), &textes::sources::manifeste(&code_livre()).unwrap()).unwrap();
    assert!(sans.is_empty(), "des textes cités ne sont pas suivis :\n{}", sans.join("\n"));
}
