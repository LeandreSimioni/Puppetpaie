//! UN CONTRAT SOUS LE MINIMUM DE SA CONVENTION LE DIT, CHIFFRE, AVEC L'ARTICLE ; UN BRUT SEUL SE PARTAGE (ticket #844,
//! la route `relecture-des-contrats`). Deux contrats fictifs deposes dans `mes-contrats/`. Le premier, de la 3090 : un
//! comedien engage du 23 au 25/01/2026 pour 3 cachets de representation a 87,00 €, juste sous le plus bas minimum du
//! cachet que la grille lui fixe a ce jour, 87,03 € (annexe 1, salle jusqu'a 200 places, plus de 48 representations
//! garanties sur 3 mois : avenant du 21/07/2025, KALIARTI000053721752, `logiciel/donnees/minima-conventionnels.json`) :
//! il manque 3 x 0,03 = 0,09 €, et le lien ouvre cet article. Le second, l'exemple de Leandre en deux phrases (« 4
//! cachets de représentation », « 600 euros bruts ») : 600 € pour 4 cachets, soit 150,00 € le cachet. Le troisieme, un
//! prix « par cachet » dans une autre phrase (« Rémunération brute de 150 € par cachet. ») : le prix des 4 cachets, au
//! minimum, et aucun partage. Le quatrieme, de la 1285, en decembre 2026. Le cinquieme, le premier
//! rejoue en decembre 2026 a 88,00 € : la grille de l'avenant du 23/07/2026, 88,34 €, il manque 3 x 0,34 = 1,02 €. SOUS CHACUN, CE QUE SA CONVENTION DOIT EN
//! DEPLACEMENT (ticket #845), au jour du contrat : la 3090, 70,28 € la chambre et 17,85 € le repas (KALIARTI000053721755), 71,33 €
//! et 18,12 € en decembre 2026 (KALIARTI000055221788), le
//! voyage aux frais de l'employeur (KALIARTI000028157849) ; la 1285, 76,60 € et 21,40 € depuis le 01/09/2026
//! (KALIARTI000054981901), le voyage aussi (KALIARTI000020810257). Rien de reel :
//! les employeurs, le spectacle et les montants sont inventes.

use compagnie::installation::{IdDeCompagnie, Venue};
use serde_json::json;

use crate::bulletins_fictifs::{m, pdf_octets, t};
use crate::outils::{dossier_de_test, reussi, route};

#[test]
fn un_contrat_sous_le_minimum_le_dit_et_un_brut_seul_se_partage() {
    let inst = crate::outils::installation(&dossier_de_test("relecture_des_contrats", "sous_le_minimum"), "2026.10.22");
    let c = routes::accueil::ajouter_venant(&inst, "Demo", Venue::Neuve).unwrap().racine;
    let dossier = IdDeCompagnie::installation_de(&c).join("mes-contrats");
    std::fs::create_dir_all(&dossier).unwrap();

    let mut b = Vec::new();
    t(&mut b, m!("40"), m!("40"), "CONTRAT DE TRAVAIL A DUREE DETERMINEE D'USAGE");
    t(&mut b, m!("40"), m!("70"), "L'employeur : Compagnie des Essais, 12 rue Imaginaire, 99998 Nullepart");
    t(&mut b, m!("40"), m!("90"), "L'artiste est engagé(e) en qualité de Comédien pour le spectacle Essai.");
    t(&mut b, m!("40"), m!("110"), "La convention collective applicable est la convention collective nationale « Spectacle vivant privé » (IDCC 3090).");
    t(&mut b, m!("40"), m!("130"), "Le contrat prend effet le 23/01/2026 et prend fin le 25/01/2026.");
    t(&mut b, m!("40"), m!("150"), "L'artiste perçoit 3 cachets de représentation à 87,00 € brut, soit une rémunération brute totale de 261,00 €.");
    std::fs::write(dossier.join("a-sous-le-minimum.pdf"), pdf_octets(vec![b]).unwrap()).unwrap();

    let mut b = Vec::new();
    t(&mut b, m!("40"), m!("40"), "CONTRAT DE TRAVAIL A DUREE DETERMINEE D'USAGE");
    t(&mut b, m!("40"), m!("70"), "L'employeur : Théâtre des Essais, 3 place Imaginaire, 99997 Nullepart");
    t(&mut b, m!("40"), m!("90"), "L'artiste effectue 4 cachets de représentation.");
    t(&mut b, m!("40"), m!("110"), "Rémunération : 600 euros bruts.");
    std::fs::write(dossier.join("b-partage.pdf"), pdf_octets(vec![b]).unwrap()).unwrap();

    let mut b = Vec::new();
    t(&mut b, m!("40"), m!("40"), "CONTRAT DE TRAVAIL A DUREE DETERMINEE D'USAGE");
    t(&mut b, m!("40"), m!("70"), "L'employeur : Compagnie du Prix, 5 allée Imaginaire, 99996 Nullepart");
    t(&mut b, m!("40"), m!("90"), "L'artiste est engagé(e) en qualité de Comédien pour le spectacle Essai.");
    t(&mut b, m!("40"), m!("110"), "La convention collective applicable est la convention collective nationale « Spectacle vivant privé » (IDCC 3090).");
    t(&mut b, m!("40"), m!("130"), "Le contrat prend effet le 26/01/2026 et prend fin le 29/01/2026.");
    t(&mut b, m!("40"), m!("150"), "L'artiste effectue 4 cachets de représentation.");
    t(&mut b, m!("40"), m!("170"), "Rémunération brute de 150 € par cachet.");
    std::fs::write(dossier.join("c-par-cachet.pdf"), pdf_octets(vec![b]).unwrap()).unwrap();

    let mut b = Vec::new();
    t(&mut b, m!("40"), m!("40"), "CONTRAT DE TRAVAIL A DUREE DETERMINEE D'USAGE");
    t(&mut b, m!("40"), m!("70"), "L'employeur : Centre des Essais, 7 quai Imaginaire, 99995 Nullepart");
    t(&mut b, m!("40"), m!("90"), "L'artiste est engagé(e) en qualité de Comédien pour le spectacle Essai.");
    t(&mut b, m!("40"), m!("110"), "La convention collective applicable est la convention collective nationale des entreprises artistiques et culturelles (IDCC 1285).");
    t(&mut b, m!("40"), m!("130"), "Le contrat prend effet le 18/12/2026 et prend fin le 19/12/2026.");
    t(&mut b, m!("40"), m!("150"), "L'artiste perçoit 2 cachets de représentation à 200,00 € brut, soit une rémunération brute totale de 400,00 €.");
    std::fs::write(dossier.join("d-public.pdf"), pdf_octets(vec![b]).unwrap()).unwrap();

    // Le premier contrat, en decembre 2026 : la grille de l'avenant du 23/07/2026, etendu le 24/11/2026.
    let mut b = Vec::new();
    t(&mut b, m!("40"), m!("40"), "CONTRAT DE TRAVAIL A DUREE DETERMINEE D'USAGE");
    t(&mut b, m!("40"), m!("70"), "L'employeur : Compagnie de Décembre, 9 cour Imaginaire, 99994 Nullepart");
    t(&mut b, m!("40"), m!("90"), "L'artiste est engagé(e) en qualité de Comédien pour le spectacle Essai.");
    t(&mut b, m!("40"), m!("110"), "La convention collective applicable est la convention collective nationale « Spectacle vivant privé » (IDCC 3090).");
    t(&mut b, m!("40"), m!("130"), "Le contrat prend effet le 04/12/2026 et prend fin le 06/12/2026.");
    t(&mut b, m!("40"), m!("150"), "L'artiste perçoit 3 cachets de représentation à 88,00 € brut, soit une rémunération brute totale de 264,00 €.");
    std::fs::write(dossier.join("e-decembre.pdf"), pdf_octets(vec![b]).unwrap()).unwrap();

    let r = reussi(&route(&c, "relecture-des-contrats", json!({}), "2026-02-01")).clone();
    let sous = &r["contrats"]["contrats"][0];
    assert_eq!(sous["marque"], json!("sous"), "le contrat est sous le minimum : {}", r);
    let ligne = &sous["lignes"][0];
    assert_eq!(ligne["marque"], json!("sous"), "{}", r);
    let phrase = ligne["phrase"].as_str().unwrap();
    assert!(phrase.contains("le minimum est de 87,03\u{a0}€ par cachet"), "{}", r);
    assert!(phrase.contains("Il vous manque 0,09\u{a0}€"), "{}", r);
    assert_eq!(ligne["lire"]["libelle"], json!("Lire l'article"), "{}", r);
    assert!(ligne["lire"]["adresse"].as_str().unwrap().contains("KALIARTI000053721752"), "le lien ouvre l'article de la grille : {}", r);

    let decembre = &r["contrats"]["contrats"][4]["lignes"][0];
    let phrase = decembre["phrase"].as_str().unwrap();
    assert!(phrase.contains("le minimum est de 88,34\u{a0}€ par cachet") && phrase.contains("Il vous manque 1,02\u{a0}€"), "{}", r);
    assert!(decembre["lire"]["adresse"].as_str().unwrap().contains("KALIARTI0000552217"), "le lien ouvre l'article de la grille de 2026 : {}", r);

    let partage = &r["contrats"]["contrats"][1];
    let phrase = partage["lignes"][0]["phrase"].as_str().unwrap();
    assert!(phrase.starts_with("600,00\u{a0}€ pour 4 ") && phrase.contains("soit 150,00\u{a0}€ le cachet"), "le brut se partage : {}", r);

    let par_cachet = &r["contrats"]["contrats"][2];
    assert_eq!(par_cachet["marque"], json!("au_minimum"), "150 € par cachet est le prix d'un cachet, pas le brut : {}", r);
    let phrase = par_cachet["lignes"][0]["phrase"].as_str().unwrap();
    assert!(phrase.starts_with("4 cachets de représentation à 150,00\u{a0}€"), "le prix du cachet, sans partage : {}", r);

    let du = |rang: usize| -> Vec<(String, String, String)> {
        let frais = r["contrats"]["contrats"][rang]["deplacement"]["frais"].as_array().unwrap_or_else(|| panic!("{}", r));
        let dit = |v: &serde_json::Value| v.as_str().unwrap().replace('\u{a0}', " ");
        frais.iter().map(|f| (dit(&f["quoi"]), dit(&f["paye"]), dit(&f["lire"]["adresse"]))).collect()
    };
    let attendus: [(usize, &[(&str, &str, &str)]); 3] = [
        (0, &[("Chambre et petit déjeuner", "70,28 €", "KALIARTI000053721755"), ("Chaque repas principal", "17,85 €", "KALIARTI000053721755"), ("Voyage", "aux frais de l'employeur", "KALIARTI000028157849")]),
        (4, &[("Chambre et petit déjeuner", "71,33 €", "KALIARTI000055221788"), ("Chaque repas principal", "18,12 €", "KALIARTI000055221788"), ("Voyage", "aux frais de l'employeur", "KALIARTI000028157849")]),
        (3, &[("Chambre et petit déjeuner", "76,60 €", "KALIARTI000054981901"), ("Chaque repas principal", "21,40 €", "KALIARTI000054981901"), ("Voyage", "aux frais de l'employeur", "KALIARTI000020810257"), ("Votre voiture, si l'employeur le demande", "frais kilométriques", "KALIARTI000020810261")]),
    ];
    for (rang, attendu) in attendus {
        let lus = du(rang);
        assert_eq!(lus.len(), attendu.len(), "{:?}", lus);
        for ((quoi, paye, adresse), (q, p, article)) in lus.iter().zip(attendu) {
            assert!(quoi == q && paye == p && adresse.contains(article), "attendu {} {} {} ; lu {} {} {}", q, p, article, quoi, paye, adresse);
        }
    }
}
