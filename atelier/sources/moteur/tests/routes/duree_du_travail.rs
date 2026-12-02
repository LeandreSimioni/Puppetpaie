//! UNE JOURNEE DE TRAVAIL SAISIE : au-dela de 24 heures, elle se refuse (une journee n'en a que 24) ; au-dela de la duree
//! quotidienne maximale de 10 heures (code du travail, L. 3121-18 ; jusqu'a 12 heures par convention ou accord,
//! L. 3121-19 : `atelier/reference/sources/code-du-travail/articles-20261030.md`), elle se dit sur sa carte sans se
//! refuser. Le banc des Treteaux, FULLER payee a l'heure le 28/11.

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, refus, reussi, route, saisie, saisir};

#[test]
fn une_journee_de_plus_de_24_heures_se_refuse_et_plus_de_10_heures_se_dit() {
    let d = dossier_de_test("duree_du_travail", "journee");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-02";
    let spectacle = saisie(&c, crate::outils::le_mois("2026-11"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").unwrap()["spectacle"].clone();
    let regie = |heures: Value| json!({"salarie": "FULLER", "nature": "cddu_spectacle", "spectacle": spectacle, "lignes": [{"rubrique": "heure", "quantite": {"heures": heures}, "taux": 19, "lieu": null, "dates": ["2026-11-28"], "planning": []}]});
    let id = reussi(&saisir(&c, "2026-11", None, &regie(json!(25)), jour))["engagement"].clone();
    let (_, r) = refus(&route(&c, "valider-engagement", json!({"mois": "2026-11", "engagement": id}), jour));
    assert!(r.contains("25 h") && r.contains("24 heures"), "{}", r);

    let id = reussi(&saisir(&c, "2026-11", Some(&id), &regie(json!(11)), jour))["engagement"].clone();
    let a = route(&c, "apercu", json!({"mois": "2026-11", "modifications": []}), jour);
    let dits: Vec<Value> = reussi(&a)["paies"].as_array().unwrap().iter().filter(|p| p["bornes"]["du"] == "2026-11-28").flat_map(|p| p["avertissements"].as_array().cloned().unwrap_or_default()).collect();
    assert!(dits.iter().any(|t| t["texte"].as_str().is_some_and(|t| t.contains("11 h le 28/11") && t.contains("L. 3121-18"))), "{:?}", dits);
    reussi(&route(&c, "valider-engagement", json!({"mois": "2026-11", "engagement": id}), jour));
}

/// LA SEMAINE (L. 3121-20, `code-du-travail/articles-20261030.md`) : 59 h du lundi 23/11 au samedi 28/11, aucune journee
/// au-dela de 10 heures, se dit sur la carte ; 47 h ne disent rien.
#[test]
fn une_semaine_de_plus_de_48_heures_se_dit() {
    let d = dossier_de_test("duree_du_travail", "semaine");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-02";
    let spectacle = saisie(&c, crate::outils::le_mois("2026-11"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").unwrap()["spectacle"].clone();
    let dates = ["2026-11-23", "2026-11-24", "2026-11-25", "2026-11-26", "2026-11-27", "2026-11-28"];
    let regie = |heures: Value| json!({"salarie": "FULLER", "nature": "cddu_spectacle", "spectacle": spectacle, "lignes": [{"rubrique": "heure", "quantite": {"heures": heures}, "taux": 19, "lieu": null, "dates": dates, "planning": []}]});
    let semaine = |id: Option<&Value>, heures: Value| {
        let id = reussi(&saisir(&c, "2026-11", id, &regie(heures), jour))["engagement"].clone();
        let a = route(&c, "apercu", json!({"mois": "2026-11", "modifications": []}), jour);
        let dits: Vec<String> = reussi(&a)["paies"].as_array().unwrap().iter().filter(|p| p["bornes"]["du"] == "2026-11-23").flat_map(|p| p["avertissements"].as_array().cloned().unwrap_or_default()).filter_map(|t| t["texte"].as_str().map(String::from)).collect();
        (id, dits)
    };
    let (id, dits) = semaine(None, json!(59));
    assert!(dits.iter().any(|t| t.contains("59 h dans la semaine du 23/11") && t.contains("L. 3121-20")), "{:?}", dits);
    let (_, dits) = semaine(Some(&id), json!(47));
    assert!(!dits.iter().any(|t| t.contains("dans la semaine du")), "{:?}", dits);
}
