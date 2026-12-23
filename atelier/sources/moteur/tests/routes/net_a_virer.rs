//! CE QUE LA COMPAGNIE VIRE EST LA SOMME EFFECTIVEMENT RECUE PAR LE SALARIE (C. trav. R. 3243-1, 10°,
//! `atelier/reference/sources/code-du-travail/articles-20261029.md`) : le « MONTANT NET À PAYER » du bulletin, le net a
//! payer moins l'impot preleve a la source (9° du meme article). Le banc des Treteaux, FULLER a un taux DGFiP de 10 % :
//! le net du mois, celui de sa carte et celui de sa ligne dans « Le mois » sont son net apres impot.

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use socle::grandeurs::{Montant, Taux};

use crate::outils::{dossier_de_test, ecrire, grandeur, lire, paie_calculee, reussi, route};

#[test]
fn le_net_a_virer_est_le_net_apres_impot() {
    let d = dossier_de_test("net_a_virer", "apres_impot");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-02";
    let mut fiches = lire(&c, "config/salaries.json");
    fiches["FULLER"]["taux_pas"] = json!([{"valeur": {
        "taux": "10.00", "type": "01", "identifiant": "190151266", "mis_a_disposition": "20261015100000",
    }}]);
    ecrire(&c, "config/salaries.json", &fiches);

    let r = route(&c, "apercu", json!({"mois": "2026-11"}), jour);
    let a = reussi(&r);
    let paies = a["paies"].as_array().unwrap();
    let fuller: &Value = paies.iter().find(|p| p["salarie"]["cle"] == "FULLER").expect("FULLER n'est pas dans l'apercu");
    let calculee = paie_calculee(&c, "2026-11", "FULLER", jour);
    let avant = grandeur::<Montant>(calculee["net_a_payer"].as_str().unwrap());
    let impot = grandeur::<Montant>(calculee["net_imposable"].as_str().unwrap()).fois_taux(Taux::points(10)).au_centime();
    assert!(impot > Montant::ZERO, "aucun impot a prelever : {}", fuller);
    let paye = avant - impot;
    let net_paye = |p: &Value| p["montants"].as_array().unwrap().iter().find(|m| m["libelle"] == "Net à payer").map(|m| grandeur::<Montant>(m["montant"].as_str().unwrap()));
    assert_eq!(net_paye(fuller), Some(paye), "{}", fuller);
    let ligne = a["par_salarie"].as_array().unwrap().iter().find(|g| g["salarie"] == "FULLER").unwrap();
    assert_eq!(grandeur::<Montant>(ligne["net_paye"].as_str().unwrap()), paye, "{}", ligne);
    // Le net du mois est connu quand celui de chaque paie l'est (une paie pas encore validee n'a pas son prelevement).
    let total: Option<Montant> = paies.iter().map(net_paye).sum();
    assert_eq!(a["total_net"].as_str().map(grandeur), total);
}
