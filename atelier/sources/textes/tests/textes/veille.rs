//! UN TEXTE CITE SONNE S'IL CHANGE (Léandre, 26/12/2026 : « Un calcul doit toujours être sourcé pour pouvoir périmer ») :
//! aucun ne se cite sans qu'on sache comment il se surveille, et une phrase qui n'y est plus nomme la valeur qu'elle fonde.

use std::path::Path;

use textes::veille::{pages_du_site, sans_suivi, textes_cites};
use socle::date::Jour;

use crate::outils::code_livre;

fn depot() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn jour(t: &str) -> Jour {
    socle::forme::lire_texte(&format!("\"{}\"", t), "le jour").unwrap()
}

#[test]
fn chaque_texte_cite_est_suivi() {
    let sans = sans_suivi(&depot(), &textes::sources::manifeste(&code_livre()).unwrap()).unwrap();
    assert!(sans.is_empty(), "sources.json, `textes_cites` :\n{}", sans.join("\n"));
}

/// Chaque explication d'une page du site ecrite a la main montre les mots de ses textes et leur lien, ceux que cite le
/// moteur ; `PUPPETPAIE_REECRIRE_ORACLES=1` les y ecrit.
#[test]
fn une_page_du_site_montre_ses_textes() {
    for p in pages_du_site(&depot()).unwrap() {
        if std::env::var("PUPPETPAIE_REECRIRE_ORACLES").is_ok_and(|v| v == "1") {
            std::fs::write(&p.chemin, &p.attendue).unwrap();
        } else {
            assert!(p.ecrite == p.attendue, "{} ne montre pas les textes de textes.json (PUPPETPAIE_REECRIRE_ORACLES=1 les y écrit)", p.chemin.display());
        }
    }
}
