//! LA SIMULATION D'UNE PAIE FAIT LE CALCUL DE LA CARTE, AU CENTIME (ticket #903, la route `simuler-une-paie`). La paie
//! de MARCHETOT dans la fictive du Fil de Fer, en décembre 2026 : marionnettiste (MAR010) de la 3090, 2 cachets à
//! 140 € (et 2 repas, que la simulation ne compte pas). Validée, elle a un brut de 294,90 €, un coût de 464,64 €
//! (`moteur/tests/donnees/fictives/fictive-fil-de-fer.json`, MA1.26.09) : 66,54 € de cotisations salariales et
//! 169,74 € de patronales : un net de salaire de 228,36 €. La simulation, sans compagnie, rend les mêmes chiffres et n'écrit rien.

use compagnie::installation::Venue;
use serde_json::json;

use crate::outils::{dossier_de_test, reussi, route};

#[test]
fn la_simulation_rend_la_paie_de_la_carte_au_centime() {
    let inst = crate::outils::installation(&dossier_de_test("simulation", "marchetot"), "2026.10.22");
    let c = routes::accueil::ajouter_venant(&inst, "Demo", Venue::Neuve).unwrap().racine;
    let charge = json!({"rubrique": "cachet", "quantite": 2, "montant": 140, "mois": "2026-12", "convention": "3090", "metier": "MAR010", "en_clair": true});
    let r = reussi(&route(&c, "simuler-une-paie", charge, "2026-12-14")).clone();
    let dit = |v: &serde_json::Value| v["dit"].as_str().map(|s| s.to_string());
    let euros = |s: &str| Some(format!("{}\u{a0}€", s));
    assert_eq!(dit(&r["chiffres"]["brut"]), euros("280,00"), "{}", r);
    assert_eq!(dit(&r["chiffres"]["net"]), euros("216,81"), "{}", r);
    assert_eq!(dit(&r["chiffres"]["cout"]), euros("441,17"), "{}", r);
    assert_eq!(dit(&r["barres"]["net"]), euros("216,81"), "{}", r);
    assert_eq!(dit(&r["barres"]["salariales"]), euros("63,19"), "{}", r);
    assert_eq!(dit(&r["barres"]["patronales"]), euros("161,17"), "{}", r);
    assert_eq!(dit(&r["detail"]["en_tout"]["total"]), euros("441,17"), "{}", r);
    // Le bulletin en clair dit les memes montants : le net avant impot, et le total verse par l'employeur, dans sa colonne.
    let rangees = r["bulletin"]["rangees"].as_array().unwrap_or_else(|| panic!("le bulletin en clair : {}", r));
    let montant = |libelle: &str, colonne: usize| rangees.iter().find(|x| x["cellules"][0] == libelle).map(|x| x["cellules"][colonne].as_str().map(str::to_string)).unwrap_or_else(|| panic!("{} : {}", libelle, r));
    assert_eq!(montant("MONTANT NET À PAYER AVANT IMPÔT SUR LE REVENU", 3), euros("216,81"), "{}", r);
    assert_eq!(montant("TOTAL VERSÉ PAR L'EMPLOYEUR", 5), euros("441,17"), "{}", r);
    // Une ligne qui regroupe plusieurs contributions les dit, et leur somme est la ligne : 6,76 = 0,84 + 0,04 + 5,60 + 0,28.
    assert_eq!(montant("Autonomie, dialogue social et formation", 5), euros("6,76"), "{}", r);
    for (libelle, m) in [("CSA", "0,84"), ("dialogue", "0,04"), ("intermittents", "5,60"), ("Afdas", "0,28")] {
        let dont = rangees.iter().find(|x| x["cellules"][0].as_str().is_some_and(|c| c.starts_with("dont ") && c.contains(libelle)));
        assert_eq!(dont.and_then(|x| x["cellules"][5].as_str()).map(str::to_string), euros(m), "{} : {}", libelle, r);
    }
    let installation = compagnie::installation::IdDeCompagnie::installation_de(&c);
    assert!(!installation.join("simulation-d-une-paie").exists(), "la simulation n'écrit rien : {}", r);
}
