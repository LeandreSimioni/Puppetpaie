//! UN ARRET DONT CE QUI EST PARTI NE SE LIT PAS NE FERME NI LES IMPREVUS NI LES RAPPELS (ticket #812 du prive). Une
//! compagnie a deux etablissements ; son salarie est rattache a un etablissement que la fiche Employeur ne porte plus, et
//! la DSN mensuelle de janvier a reporte son arret de janvier : pour dire ce qui en est parti, le moteur lit son
//! rattachement, que la fiche Employeur ne porte pas. Cet arret le dit sur lui, une fois, sans geste qui le lirait ; une
//! route qui ecrit et le lit refuse sans rien ecrire ; celui de fevrier, qu'aucune DSN n'a reporte, se lit (« Le logiciel
//! est doux », `atelier/AGENTS.md`).

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, ecrire, le_jour, le_mois, lire, modifier, reussi, route};

#[test]
fn l_arret_dont_ce_qui_est_parti_ne_se_lit_pas_le_dit_et_les_autres_se_lisent() {
    let d = dossier_de_test("arret_qui_ne_se_lit_pas", "rattachement_perdu");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    // Les Faisceaux : SVOBODA, en CDI depuis le 05/01/2026, siege au NIC 00011.
    std::fs::copy(scenario("faisceaux-sans-civilite").join("gestes.jsonl"), sc.join("gestes.jsonl")).unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-02-20";

    // Deux autres etablissements ; SVOBODA, son engagement de janvier valide, rattache au second.
    let etablissements = |nics: &[&str]| {
        let mut f = lire(&c, "config/entreprise.json");
        f["etablissements"] = json!([{"valeur": nics.iter().map(|n| json!({
            "nic": n,
            "libelle": format!("Atelier {}", n),
            "adresse_affichage": "12 rue des Ateliers",
            "adresse": "12 RUE DES ATELIERS",
            "code_postal": "75011",
            "commune_affichage": "Paris",
            "commune": "PARIS",
            "taux_atmp": {"code_risque": "923AD", "valeur": 1.1, "depuis": "2026-01-01"}
        })).collect::<Vec<_>>()}]);
        ecrire(&c, "config/entreprise.json", &f);
    };
    etablissements(&["00029", "00037"]);
    let svoboda = json!(crate::outils::adresse_du(&c, le_mois("2026-01"), "SVOBODA", Some("2026-01-05")));
    reussi(&modifier(&c, "2026-01", &svoboda, &json!({"etablissement": "00037"}), true, None, jour));

    // Deux arrets : en janvier, puis en fevrier.
    for (dernier, debut, fin) in [("2026-01-20", "2026-01-21", "2026-01-25"), ("2026-02-10", "2026-02-11", "2026-02-15")] {
        reussi(&route(&c, "arret-enregistrer", json!({"salarie": "SVOBODA", "dernier_jour": dernier, "debut": debut, "fin": fin, "motif": "01"}), jour));
    }
    let imprevus = || -> Vec<Value> { reussi(&route(&c, "imprevus", json!({"salarie": "SVOBODA"}), jour))["imprevus"].as_array().unwrap().clone() };
    let l_arret = |l: &[Value], dernier: &str| -> Value { l.iter().find(|i| i["dernier_jour_travaille"] == dernier).cloned().unwrap_or_else(|| panic!("pas d'arret au {} : {:?}", dernier, l)) };

    // La DSN mensuelle de janvier, partie en reel le lendemain de la saisie des arrets : elle reporte l'arret de janvier.
    let saisi = l_arret(&imprevus(), "2026-01-20")["saisi_le"].as_str().unwrap().to_string();
    let lendemain = le_jour(&saisi[..10]).apres(socle::date::Duree::jours(1)).unwrap();
    let mut detail = envois::journal::DetailDsn::nouveau(false);
    detail.nature_declaration = Some(droit::nature_declaration::NatureDeLaDeclaration::Mensuelle);
    let mut e = envois::journal::Envoi::nouveau(socle::mode::Mode::Reel, "test", true, "net-entreprises", "", detail);
    e.mois = Some(le_mois("2026-01"));
    let date = envois::journal::Datation::Lue { quand: socle::paris::Moment::a_paris(lendemain, const { socle::paris::HeureDuJour::a(10, 0) }).unwrap().into(), origine: "le test".into() };
    envois::journal::noter(&c, envois::journal::Ligne::Dsn(e), None, date).unwrap();
    // La fiche Employeur ne porte plus l'etablissement de SVOBODA.
    etablissements(&["00029"]);

    let l = imprevus();
    let janvier = l_arret(&l, "2026-01-20");
    let texte = janvier.to_string();
    assert_eq!(texte.matches("ne se lit pas : ").count(), 1, "l'arret de janvier dit une fois pourquoi : {}", janvier);
    assert!(texte.contains("00037"), "l'arret de janvier dit pourquoi : {}", janvier);
    // Ce qui est du d'un arret se lit dans « Ce qui est dû » de son mois (les rangs de `fins-de-contrat`).
    let signalements_dus = |mois: &str| reussi(&route(&c, "fins-de-contrat", json!({"mois": mois}), jour))["rangs"].as_array().into_iter().flatten()
        .filter(|d| d["titre"].as_str().unwrap().starts_with("Signalement") && !d["titre"].as_str().unwrap().contains("fin de contrat"))
        .filter(|d| d["dit"][0].as_str().unwrap().to_uppercase().contains("SVOBODA")).count();
    assert_eq!(signalements_dus("2026-01"), 0, "on ne sait pas si ses signalements sont partis : {}", janvier);
    let lisent = ["arret-signaler", "arret-oublier", "arret-prolonger"];
    assert!(janvier["gestes"].as_array().unwrap().iter().all(|g| !lisent.contains(&g["route"].as_str().unwrap())), "aucun geste qui lit ce qui est parti : {}", janvier);
    let fevrier = l_arret(&l, "2026-02-10");
    assert!(!fevrier.to_string().contains("ne se lit pas"), "l'arret de fevrier se lit : {}", fevrier);
    assert!(fevrier.get("etat").is_some() && signalements_dus("2026-02") > 0, "l'arret de fevrier dit son signalement : {}", fevrier);

    // Une route qui ecrit et lit ce qui est parti refuse, et n'ecrit rien.
    let avant = std::fs::read(c.join("imprevus").join("2026-01.json")).unwrap();
    for (nom, charge) in [
        ("arret-oublier", json!({"salarie": "SVOBODA", "dernier_jour": "2026-01-20"})),
        ("arret-prolonger", json!({"salarie": "SVOBODA", "dernier_jour": "2026-01-20", "fin": "2026-01-28"})),
    ] {
        let r = route(&c, nom, charge, jour);
        assert_eq!(r["ok"], json!(false), "{} refuse : {}", nom, r);
        assert_eq!(std::fs::read(c.join("imprevus").join("2026-01.json")).unwrap(), avant, "{} n'ecrit rien", nom);
    }

    // Les rappels : une ligne pour l'arret de janvier, qui dit pourquoi ; ceux de fevrier.
    let r = reussi(&route(&c, "rappels", json!({}), jour)).clone();
    let rappels = r["rappels"].as_array().unwrap();
    let de = |dernier: &str| -> Vec<&Value> { rappels.iter().filter(|x| x["cle"].as_str().is_some_and(|k| k.contains(":SVOBODA:") && k.ends_with(dernier))).collect() };
    let janvier = de("2026-01-20");
    assert!(janvier.len() == 1 && janvier[0]["cle"] == "parti-illisible:SVOBODA:2026-01-20" && janvier[0]["detail"].as_str().unwrap().contains("00037"), "un rappel pour l'arret de janvier, qui dit pourquoi : {}", r);
    assert!(!de("2026-02-10").is_empty() && de("2026-02-10").iter().all(|x| !x.to_string().contains("ne se lit pas")), "l'arret de fevrier a ses rappels : {}", r);
}
