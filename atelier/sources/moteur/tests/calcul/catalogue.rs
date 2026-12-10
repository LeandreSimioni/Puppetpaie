//! Le catalogue des rubriques de chaque racine de `droit/tests/donnees/racines/` (ce que la compagnie ajuste et
//! ajoute ; ses rubriques datees, lues a la date ; ses refus), tel que le mur le lit (`mur::catalogues`).

use crate::outils::le_jour as jour;
use socle::date::Jour;

fn racines() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../droit/tests/donnees/racines")
}

#[test]
fn les_catalogues_et_les_refus() {
    // Une rubrique de la compagnie changee a une date : la nouvelle valeur a partir d'elle, l'ancienne avant.
    let a = racines().join("a");
    let libelle = |j: Jour| mur::catalogues(&a).unwrap().rubrique(droit::catalogue::CACHET.code(), &j).unwrap().libelle;
    assert_eq!((libelle(jour("2026-12-31")), libelle(jour("2027-01-01"))), ("Cachet maison".to_string(), "Cachet maison 2027".to_string()));
    // Un catalogue de compagnie mal decrit se refuse, sans rien remplir a la place.
    let mut refus = 0;
    for entree in std::fs::read_dir(racines()).unwrap() {
        let entree = entree.unwrap();
        if entree.file_name().to_string_lossy().starts_with("refus_") {
            assert!(mur::catalogues(&entree.path()).and_then(|c| c.au(&jour("2026-10-28"))).is_err(), "{:?}", entree.file_name());
            refus += 1;
        }
    }
    assert_eq!(refus, 9);
}
