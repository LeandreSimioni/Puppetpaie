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
    assert_eq!(montant("MONTANT NET A PAYER AVANT IMPOT SUR LE REVENU", 3), euros("216,81"), "{}", r);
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

/// LE SEUIL QUE DIT LA PAGE DES LIMITES (`atelier/site/limites/index.html`) EST CELUI DU MOTEUR : le paragraphe qui porte
/// `data-smic-mensuels` et `data-mois` dit autant de Smic mensuels de ce mois-la, a l'euro.
#[test]
fn le_seuil_de_la_page_des_limites_est_celui_du_moteur() {
    let page = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/limites/index.html")).unwrap();
    let (_, suite) = page.split_once("data-smic-mensuels=\"").expect("le paragraphe du seuil");
    let (combien, suite) = suite.split_once("\" data-mois=\"").unwrap();
    let (mois, texte) = suite.split_once('"').unwrap();
    let smic = droit::contexte::smic_au(&crate::outils::le_jour(&format!("{}-01", mois))).unwrap().expect("le Smic du mois");
    let seuil = droit::contrat_d_apprentissage::smic_mensuel(smic).unwrap().montant() * socle::grandeurs::lu::en_texte::<socle::grandeurs::Coefficient>(combien).unwrap();
    let dit = socle::texte::euros(seuil);
    let (euros, _) = dit.split_once(',').unwrap();
    let paragraphe = texte.split("</p>").next().unwrap().replace("&nbsp;", " ");
    assert!(paragraphe.contains(&format!("{} €", euros.replace(['\u{a0}', '\u{202f}'], " "))), "la page ne dit pas {} : {}", dit, paragraphe);
}

/// LES MONTANTS DE LA PAGE DES QUESTIONS (`atelier/site/questions/index.html`) SONT CEUX DU MOTEUR : un paragraphe qui
/// porte `data-simuler`, la charge de la route, dit le net et le cout qu'elle rend.
#[test]
fn les_reponses_chiffrees_du_site_sont_celles_du_moteur() {
    let inst = crate::outils::installation(&dossier_de_test("simulation", "questions"), "2026.10.22");
    let c = routes::accueil::ajouter_venant(&inst, "Demo", Venue::Neuve).unwrap().racine;
    let page = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/questions/index.html")).unwrap();
    let mut jouees = 0;
    for morceau in page.split("data-simuler=\"").skip(1) {
        let (charge, suite) = morceau.split_once('"').unwrap();
        let texte = suite.split("</p>").next().unwrap().split("</li>").next().unwrap().replace("&nbsp;", "\u{a0}");
        let r = reussi(&route(&c, "simuler-une-paie", serde_json::from_str(&charge.replace("&quot;", "\"")).unwrap(), "2026-12-22")).clone();
        for chiffre in ["net", "cout"] {
            let dit = r["chiffres"][chiffre]["dit"].as_str().unwrap();
            assert!(texte.contains(dit), "la page ne dit pas {} ({}) : {}", dit, chiffre, texte);
        }
        jouees += 1;
    }
    assert!(jouees > 0, "aucune réponse calculée sur la page des questions");
}
