use droit::catalogue::RubriquesDeLaCompagnie;

#[test]
fn une_rubrique_ecrite_avec_sa_source_se_relit() {
    let avant = r#"{"rubriques": {"filage": {"libelle": [{"valeur": "Filage"}], "source": "IDCC 3090", "note": "Le service de filage."}}}"#;
    let lue: RubriquesDeLaCompagnie = crate::outils::typee::lu(avant);
    let ecrite = socle::ecriture::json_en_ligne(&lue);
    assert!(ecrite.contains("Filage") && ecrite.contains("Le service de filage."), "{}", ecrite);
    assert!(!ecrite.contains("source"), "{}", ecrite);
}
