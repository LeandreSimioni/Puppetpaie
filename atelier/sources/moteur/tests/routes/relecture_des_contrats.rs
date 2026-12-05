//! UN CONTRAT SOUS LE MINIMUM DE SA CONVENTION LE DIT, AVEC L'ARTICLE (ticket #844, la route `relecture-des-contrats`) :
//! un contrat fictif de la 3090, un comedien engage pour 3 cachets de representation a 20,00 €, deposé dans
//! `mes-contrats/`, se lit (code du travail, art. L1242-12 : l'emploi, la convention, le terme, la remuneration), et
//! sa ligne de cachets se dit sous le minimum de la convention, avec le lien vers l'article qui le fixe. Rien de reel :
//! l'employeur, le spectacle et les montants sont inventes.

use compagnie::installation::{IdDeCompagnie, Venue};
use serde_json::json;

use crate::bulletins_fictifs::{m, pdf_octets, t};
use crate::outils::{dossier_de_test, reussi, route};

#[test]
fn un_contrat_sous_le_minimum_de_la_3090_le_dit_avec_l_article() {
    let inst = crate::outils::installation(&dossier_de_test("relecture_des_contrats", "sous_le_minimum"), "2026.10.22");
    let c = routes::accueil::ajouter_venant(&inst, "Demo", Venue::Neuve).unwrap().racine;
    let mut b = Vec::new();
    t(&mut b, m!("40"), m!("40"), "CONTRAT DE TRAVAIL A DUREE DETERMINEE D'USAGE");
    t(&mut b, m!("40"), m!("70"), "L'employeur : Compagnie des Essais, 12 rue Imaginaire, 99998 Nullepart");
    t(&mut b, m!("40"), m!("90"), "L'artiste est engagé(e) en qualité de Comédien pour le spectacle Essai.");
    t(&mut b, m!("40"), m!("110"), "La convention collective applicable est la convention collective nationale « Spectacle vivant privé » (IDCC 3090).");
    t(&mut b, m!("40"), m!("130"), "Le contrat prend effet le 23/01/2026 et prend fin le 25/01/2026.");
    t(&mut b, m!("40"), m!("150"), "L'artiste perçoit 3 cachets de représentation à 20,00 € brut, soit une rémunération brute totale de 60,00 €.");
    let dossier = IdDeCompagnie::installation_de(&c).join("mes-contrats");
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::write(dossier.join("contrat.pdf"), pdf_octets(vec![b]).unwrap()).unwrap();

    let r = reussi(&route(&c, "relecture-des-contrats", json!({}), "2026-02-01")).clone();
    let contrat = &r["contrats"]["contrats"][0];
    assert_eq!(contrat["marque"], json!("sous"), "le contrat est sous le minimum : {}", r);
    let ligne = &contrat["lignes"][0];
    assert_eq!(ligne["marque"], json!("sous"), "{}", r);
    assert!(ligne["phrase"].as_str().unwrap().contains("Il vous manque"), "{}", r);
    assert_eq!(ligne["lire"]["libelle"], json!("l'article"), "{}", r);
    assert!(ligne["lire"]["adresse"].as_str().unwrap().contains("idcc=3090"), "le lien mène à l'article de la 3090 : {}", r);
}
