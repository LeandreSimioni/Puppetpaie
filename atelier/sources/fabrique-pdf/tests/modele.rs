//! Le contrat et l'avenant livres, lus par la fabrique avec tous leurs marqueurs.

use std::path::Path;

use fabrique_pdf::modele::{self, Valeurs};
use serde_json::{json, Value};

fn fabriquer(v: &Value) -> Result<Vec<u8>, String> {
    fabrique_pdf::Description::lire(&v.to_string()).and_then(|d| fabrique_pdf::fabriquer(&d)).map_err(|r| r.phrase)
}

fn refus(v: &Value) -> String {
    let e = fabriquer(v).expect_err("la description aurait dû être refusée");
    assert!(!e.contains('\n'), "une seule ligne : {:?}", e);
    e
}

#[test]
fn le_vrai_contrat_cddu_passe_avec_tous_ses_marqueurs() {
    let chemin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees/modeles/contrat-cddu.modele");
    let texte = std::fs::read_to_string(&chemin).unwrap();
    // Le modèle se lit.
    modele::lire_modele(&texte, "contrat-cddu.modele").unwrap();
    // Chaque marqueur qui n'est pas dans un commentaire reçoit une valeur.
    let mut v = Valeurs::new();
    for ligne in texte.lines().filter(|l| !l.trim_start().starts_with('#')) {
        for morceau in ligne.split("{{").skip(1) {
            if let Some((cle, _)) = morceau.split_once("}}") {
                v.insert(cle.trim().to_string(), "valeur".to_string());
            }
        }
    }
    for k in ["employeur.signataire", "employeur.signataire_fonction", "salarie.nom_complet", "salarie.case_signature"] {
        v.insert(k.to_string(), "valeur".to_string());
    }
    let d = json!({"format": 2, "style": "contrat",
        "documents": [{"modele": {"chemin": chemin.to_str().unwrap(), "valeurs": v}},
                      {"modele": {"chemin": chemin.to_str().unwrap(), "valeurs": v}}]});
    let pdf = fabriquer(&d).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // Un marqueur retiré des valeurs, et le contrat n'est pas produit.
    v.remove("employeur.siret");
    let d = json!({"format": 2, "style": "contrat",
        "documents": [{"modele": {"chemin": chemin.to_str().unwrap(), "valeurs": v}}]});
    let e = refus(&d);
    assert!(e.starts_with("marqueur inconnu dans le modèle de contrat : {{employeur.siret}}"), "{}", e);
}

#[test]
fn le_vrai_avenant_passe_avec_tous_ses_marqueurs() {
    let chemin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees/modeles/avenant-cddu.modele");
    let texte = std::fs::read_to_string(&chemin).unwrap();
    let m = modele::lire_modele(&texte, "avenant-cddu.modele").unwrap();
    assert!(!m.modification.is_empty());
    let mut v = Valeurs::new();
    for ligne in texte.lines().filter(|l| !l.trim_start().starts_with('#')) {
        for morceau in ligne.split("{{").skip(1) {
            if let Some((cle, _)) = morceau.split_once("}}") {
                if !cle.trim().starts_with("modification.") {
                    v.insert(cle.trim().to_string(), "valeur".to_string());
                }
            }
        }
    }
    for k in ["employeur.signataire", "employeur.signataire_fonction", "salarie.nom_complet", "salarie.case_signature"] {
        v.insert(k.to_string(), "valeur".to_string());
    }
    let d = json!({"format": 2, "style": "avenant",
        "documents": [{"modele": {"chemin": chemin.to_str().unwrap(), "valeurs": v,
            "modifications": [{"numero": 4, "article": "Rémunération", "avant": ["a"], "apres": ["b"]}]}}]});
    assert!(fabriquer(&d).unwrap().starts_with(b"%PDF"));
}
