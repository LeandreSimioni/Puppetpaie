//! Les rubriques d'une compagnie, telles qu'une version d'avant les a ecrites.

use droit::catalogue::RubriquesDeLaCompagnie;

/// `source`, une case retiree d'une rubrique : le fichier d'une version d'avant se lit, et le premier enregistrement
/// l'ecrit sans elle. Sa `note`, qui dit la meme chose, reste.
#[test]
fn une_rubrique_ecrite_avec_sa_source_se_relit() {
    let avant = r#"{"rubriques": {"filage": {"libelle": [{"valeur": "Filage"}], "source": "IDCC 3090", "note": "Le service de filage."}}}"#;
    let lue: RubriquesDeLaCompagnie = crate::outils::typee::lu(avant);
    let ecrite = socle::ecriture::json_en_ligne(&lue);
    assert!(ecrite.contains("Filage") && ecrite.contains("Le service de filage."), "{}", ecrite);
    assert!(!ecrite.contains("source"), "{}", ecrite);
}
