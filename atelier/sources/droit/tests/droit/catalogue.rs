//! Le catalogue des rubriques de chaque racine de `tests/donnees/racines/` (ce que la compagnie ajuste et ajoute ; ses
//! rubriques datees, lues a la date ; ses refus).

use crate::outils::le_jour as jour;
use crate::outils::typee::chemin_donnee;
use droit::catalogue::catalogues;
use socle::date::Jour;

#[test]
fn les_catalogues_et_les_refus() {
    // Une rubrique de la compagnie changee a une date : la nouvelle valeur a partir d'elle, l'ancienne avant.
    let a = chemin_donnee("racines").join("a");
    let libelle = |j: Jour| catalogues(&a).unwrap().rubrique(droit::catalogue::CACHET.code(), &j).unwrap().libelle;
    assert_eq!((libelle(jour("2026-12-31")), libelle(jour("2027-01-01"))), ("Cachet maison".to_string(), "Cachet maison 2027".to_string()));
    // Un catalogue de compagnie mal decrit se refuse, sans rien remplir a la place.
    let mut refus = 0;
    for entree in std::fs::read_dir(chemin_donnee("racines")).unwrap() {
        let entree = entree.unwrap();
        if entree.file_name().to_string_lossy().starts_with("refus_") {
            assert!(catalogues(&entree.path()).and_then(|c| c.au(&jour("2026-10-28"))).is_err(), "{:?}", entree.file_name());
            refus += 1;
        }
    }
    assert_eq!(refus, 9);
}
