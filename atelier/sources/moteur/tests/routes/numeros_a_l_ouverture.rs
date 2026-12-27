//! LES CARTES D'AVANT LES NUMEROS (#1026) : l'ouverture donne un numero a chaque engagement qui n'en a pas
//! (`engagement::numero_d_engagement::numeroter_les_engagements`), et sa trace le dit (`engagements_reecrits`) : la page
//! relit alors le mois qu'elle montre (`js/veille.js`, `rafraichirApresVeille`), qu'elle avait pu lire avant.

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, ecrire, le_mois, lire, reussi, route, valider_la_carte};

#[test]
fn l_ouverture_qui_numerote_le_dit_dans_sa_trace() {
    let d = dossier_de_test("numeros_a_l_ouverture", "numerote");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-20";
    reussi(&valider_la_carte(&c, le_mois("2026-11"), "FULLER", jour));

    // Une premiere ouverture : le livre rouvert apres la mise a jour ne compte plus dans ce qui suit.
    reussi(&route(&c, "ouverture", json!({}), jour));
    assert_eq!(lire(&c, "config/.ouverture.json").get("engagements_reecrits"), None);

    // Le fichier tel qu'une installation d'avant les numeros l'a ecrit.
    let mut fichier = lire(&c, "engagements/2026-11.json");
    let mut retires = 0;
    for e in fichier["engagements"].as_array_mut().unwrap() {
        retires += e.as_object_mut().unwrap().remove("numero_d_engagement").is_some() as usize;
    }
    assert!(retires > 0, "{}", fichier);
    ecrire(&c, "engagements/2026-11.json", &fichier);

    reussi(&route(&c, "ouverture", json!({}), jour));
    assert_eq!(lire(&c, "config/.ouverture.json")["engagements_reecrits"], json!(true));
    let numerotes = lire(&c, "engagements/2026-11.json");
    assert!(numerotes["engagements"].as_array().unwrap().iter().all(|e| e["numero_d_engagement"] != Value::Null), "{}", numerotes);

    // Rien a numeroter : la trace ne le dit plus.
    reussi(&route(&c, "ouverture", json!({}), jour));
    assert_eq!(lire(&c, "config/.ouverture.json").get("engagements_reecrits"), None);
}

/// APRES UNE MISE A JOUR, LA COMPAGNIE SE PREPARE D'ABORD, ET UNE FOIS (un bug qui a echappe, Leandre, 27/12/2026 : « il
/// devrait préparer toutes les cases qui ont changé avec la mise à jour ») : les affiches des cartes en saisie sont la, la
/// version est notee, et l'ouverture suivante n'a plus rien a preparer. Le clic sur la compagnie la prepare deja,
/// sans noter la version.
#[test]
fn la_compagnie_se_prepare_apres_une_mise_a_jour() {
    let d = dossier_de_test("numeros_a_l_ouverture", "mise_a_jour");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    // Avant l'embauche du 20/11, que l'horloge de la fictive validerait : sa carte est en saisie.
    let jour = "2026-11-02";
    reussi(&route(&c, "ouverture", json!({}), jour));

    // Un message de l'editeur, tel que la version d'avant l'a garde, deja lu : la boite de bienvenue le montre.
    let boite = compagnie::problemes::boite_de(&c);
    std::fs::create_dir_all(boite.dossier().join("journal")).unwrap();
    ecrire(boite.dossier(), "journal/messages-editeur.json", &json!([{"numero": 1, "texte": "Bonne année !\nMerci à tous.\nFaire un don : https://puppetpaie.fr/", "le": "2026-11-01", "lu": true}]));
    let r = route(&c, "bienvenue", json!({}), jour);
    let bienvenue = reussi(&r);
    let rang = &bienvenue["rangs"][0];
    assert_eq!((&bienvenue["ouvrir_a_l_ouverture"], &rang["titre"], &rang["dit"]), (&json!(true), &json!("Bonne année !"), &json!(["Merci à tous."])), "{}", bienvenue);
    assert_eq!(rang["dossiers"][0]["adresse"], json!("https://puppetpaie.fr/"));

    // La trace telle que la version d'avant l'a laissee, et aucune affiche.
    let mut trace = lire(&c, "config/.ouverture.json");
    let courante = trace["version"].clone();
    trace["version"] = json!("2020.01.01");
    ecrire(&c, "config/.ouverture.json", &trace);
    std::fs::remove_dir_all(c.join("affiches")).unwrap();

    routes::gestes::ouverture::preparer_d_avance(&c);
    let depuis = std::time::Instant::now();
    while !c.join("affiches").exists() {
        assert!(depuis.elapsed().as_secs() < 30, "le clic prepare la compagnie");
        std::thread::yield_now();
    }
    // Une marche attend son tour : la sienne est finie.
    routes::marche(|| ());
    assert_eq!(lire(&c, "config/.ouverture.json")["version"], json!("2020.01.01"));

    reussi(&route(&c, "ouverture", json!({}), jour));
    let trace = lire(&c, "config/.ouverture.json");
    assert_eq!((&trace["version"], &trace["engagements_reecrits"]), (&courante, &json!(true)));
    assert!(std::fs::read_dir(c.join("affiches/2026-11")).unwrap().count() > 0);

    reussi(&route(&c, "ouverture", json!({}), jour));
    assert_eq!(lire(&c, "config/.ouverture.json").get("engagements_reecrits"), None);
}
