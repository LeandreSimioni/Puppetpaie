//! UN ARRET DONT CE QUI EST PARTI NE SE LIT PAS NE FERME NI LES IMPREVUS NI LES RAPPELS (ticket #812 du prive). Une
//! compagnie a deux etablissements ; son salarie est rattache a un etablissement que la fiche Entreprise ne porte plus, et
//! la DSN mensuelle de janvier a reporte son arret de janvier : pour dire ce qui en est parti, le moteur lit son
//! rattachement, que la fiche Entreprise ne porte pas. Cet arret le dit sur lui ; celui de fevrier, qu'aucune DSN n'a
//! reporte, se lit (« Le logiciel est doux », `atelier/AGENTS.md`).

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, ecrire, identite, le_jour, le_mois, lire, reussi, route};

#[test]
fn l_arret_dont_ce_qui_est_parti_ne_se_lit_pas_le_dit_et_les_autres_se_lisent() {
    let d = dossier_de_test("arret_qui_ne_se_lit_pas", "rattachement_perdu");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    // Les Faisceaux : SVOBODA, en CDI depuis le 05/01/2026, siege au NIC 00011.
    std::fs::copy(scenario("faisceaux-sans-civilite").join("gestes.jsonl"), sc.join("gestes.jsonl")).unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-02-20";

    // Deux autres etablissements ; SVOBODA rattache au second.
    let etablissements = |nics: &[&str]| {
        let mut f = lire(&c, "config/entreprise.json");
        f["etablissements"] = json!([{"valeur": nics.iter().map(|n| json!({"nic": n, "libelle": format!("Atelier {}", n)})).collect::<Vec<_>>()}]);
        ecrire(&c, "config/entreprise.json", &f);
    };
    etablissements(&["00029", "00037"]);
    let carte = identite(&c, le_mois("2026-01"), "SVOBODA", None);
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-01", "carte": {"ecrite": carte}, "changements": [{"case": "etablissement", "valeur": "00037"}]}), jour));

    // Deux arrets : en janvier, puis en fevrier.
    for (dernier, debut, fin) in [("2026-01-20", "2026-01-21", "2026-01-25"), ("2026-02-10", "2026-02-11", "2026-02-15")] {
        reussi(&route(&c, "arret-enregistrer", json!({"salarie": "SVOBODA", "dernier_jour": dernier, "debut": debut, "fin": fin, "motif": "01"}), jour));
    }
    let imprevus = || -> Vec<Value> { reussi(&route(&c, "imprevus", json!({"salarie": "SVOBODA"}), jour))["imprevus"].as_array().unwrap().clone() };
    let l_arret = |l: &[Value], dernier: &str| -> Value { l.iter().find(|i| i["dernier_jour_travaille"] == dernier).cloned().unwrap_or_else(|| panic!("pas d'arret au {} : {:?}", dernier, l)) };

    // La DSN mensuelle de janvier, partie en reel le lendemain de la saisie : elle reporte l'arret de janvier.
    let saisi = l_arret(&imprevus(), "2026-01-20")["saisi_le"].as_str().unwrap().to_string();
    let quand = le_jour(&saisi[..10]).apres(socle::date::Duree::jours(1)).unwrap().iso();
    let ligne = json!({"id": "0812081208120812", "ligne": {
        "quoi": "dsn", "quand": quand, "origine": "", "mois": "2026-01", "fichier": null, "empreinte": null, "mode": "reel",
        "qui": "test", "accepte": true, "destinataire": "net-entreprises", "flux": null, "retours": [], "reponse": "", "trace": null,
        "detail": {"reconstruit": false, "nature": "01", "repetition": null, "ordre_test": null}}});
    let journal = c.join("journal").join("depots.jsonl");
    std::fs::create_dir_all(journal.parent().unwrap()).unwrap();
    let avant = std::fs::read_to_string(&journal).unwrap_or_default();
    std::fs::write(&journal, format!("{}{}\n", avant, ligne)).unwrap();
    // La fiche Entreprise ne porte plus l'etablissement de SVOBODA.
    etablissements(&["00029"]);

    let l = imprevus();
    let janvier = l_arret(&l, "2026-01-20");
    let dit = |a: &Value| a["parti"].as_array().unwrap().iter().map(|p| p["phrase"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(" | ");
    assert!(dit(&janvier).contains("ne se lit pas") && dit(&janvier).contains("00037"), "l'arret de janvier dit pourquoi : {}", janvier);
    let fevrier = l_arret(&l, "2026-02-10");
    assert!(!dit(&fevrier).contains("ne se lit pas"), "l'arret de fevrier se lit : {}", fevrier);
    assert!(fevrier.get("etat").is_some(), "l'arret de fevrier dit l'etat de son signalement : {}", fevrier);

    let r = reussi(&route(&c, "rappels", json!({}), jour)).clone();
    let rappels = r["rappels"].as_array().unwrap();
    let de = |dernier: &str| -> Vec<&Value> { rappels.iter().filter(|x| x["cle"].as_str().is_some_and(|k| k.contains(":SVOBODA:") && k.ends_with(dernier))).collect() };
    assert!(de("2026-01-20").iter().any(|x| x["detail"].as_str().unwrap().contains("00037")), "le rappel de l'arret de janvier dit pourquoi : {}", r);
    assert!(!de("2026-02-10").is_empty() && de("2026-02-10").iter().all(|x| !x["detail"].as_str().unwrap().contains("ne se lit pas")), "l'arret de fevrier a ses rappels : {}", r);
}
