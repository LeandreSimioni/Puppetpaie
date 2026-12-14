//! LA SIMULATION D'UNE PAIE FAIT LE CALCUL DE LA CARTE, AU CENTIME (ticket #903, la route `simuler-une-paie`). La paie
//! de MARCHETOT dans la fictive du Fil de Fer, en décembre 2026 : marionnettiste (MAR010) de la 3090, 2 cachets à
//! 140 €, 2 repas. Validée, elle a un brut de 294,90 €, un net de 249,16 € dont 20,80 € de repas, un coût de 464,64 €
//! (`moteur/tests/donnees/fictives/fictive-fil-de-fer.json`, MA1.26.09) : 66,54 € de cotisations salariales et
//! 169,74 € de patronales. La simulation, sans compagnie, rend les mêmes chiffres et n'écrit rien.

use compagnie::installation::Venue;
use serde_json::json;

use crate::outils::{dossier_de_test, reussi, route};

#[test]
fn la_simulation_rend_la_paie_de_la_carte_au_centime() {
    let inst = crate::outils::installation(&dossier_de_test("simulation", "marchetot"), "2026.10.22");
    let c = routes::accueil::ajouter_venant(&inst, "Demo", Venue::Neuve).unwrap().racine;
    let charge = json!({"rubrique": "cachet", "quantite": 2, "montant": 140, "repas": 2, "mois": "2026-12", "convention": "3090", "metier": "MAR010"});
    let r = reussi(&route(&c, "simuler-une-paie", charge, "2026-12-14")).clone();
    let dit = |v: &serde_json::Value| v["dit"].as_str().map(|s| s.to_string());
    let euros = |s: &str| Some(format!("{}\u{a0}€", s));
    assert_eq!(dit(&r["chiffres"]["brut"]), euros("294,90"), "{}", r);
    assert_eq!(dit(&r["chiffres"]["net"]), euros("249,16"), "{}", r);
    assert_eq!(dit(&r["chiffres"]["repas"]), euros("20,80"), "{}", r);
    assert_eq!(dit(&r["chiffres"]["cout"]), euros("464,64"), "{}", r);
    assert_eq!(dit(&r["barres"]["net"]), euros("228,36"), "{}", r);
    assert_eq!(dit(&r["barres"]["salariales"]), euros("66,54"), "{}", r);
    assert_eq!(dit(&r["barres"]["patronales"]), euros("169,74"), "{}", r);
    assert_eq!(dit(&r["detail"]["en_tout"]["total"]), euros("464,64"), "{}", r);
    let installation = compagnie::installation::IdDeCompagnie::installation_de(&c);
    assert!(!installation.join("simulation-d-une-paie").exists(), "la simulation n'écrit rien : {}", r);
}
