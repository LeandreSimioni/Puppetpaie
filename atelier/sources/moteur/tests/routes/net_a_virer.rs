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

/// UN ARGENT GARDE NE SE VERSE PAS UNE SECONDE FOIS (un bug qui a echappe, vu sur une compagnie inventee : 180 € baisses a
/// 170 €, puis remis a 180 €, faisaient virer de nouveau la difference, et la dette disparaissait). La paie de novembre de
/// FULLER, versee et declaree, baisse apres sa DSN : decembre dit la difference a recuperer. Remontee apres la DSN de
/// decembre, janvier ne vire rien, et FULLER ne doit plus rien.
#[test]
fn un_argent_garde_ne_se_verse_pas_une_seconde_fois() {
    let d = dossier_de_test("net_a_virer", "argent_garde");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let mut gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let compagnie = "fictives/ajoutee-les-treteaux-du-banc";
    let saisie = gestes.lines().rfind(|l| l.contains("\"route\":\"enregistrer-saisie\"")).expect("la carte de FULLER");
    let mut baisse: Value = serde_json::from_str(saisie).unwrap();
    let carte = baisse["charge"]["carte"]["ecrite"].clone();
    let lignes = baisse["charge"]["changements"][0]["valeur"].clone();
    let taux = lignes[0]["taux"].clone();
    let au_taux = |t: &Value| -> Value {
        let mut l = lignes.clone();
        l[0]["taux"] = t.clone();
        l
    };
    baisse["charge"]["changements"][0]["valeur"] = au_taux(&json!(140));
    let modifier = json!({"compagnie": compagnie, "route": "modifier-engagement", "charge": {"mois": "2026-11", "engagement": carte, "confirme": true, "jour": null}, "ecrit": true, "ok": true});
    let janvier = json!({"geste": "jour", "jour": "2027-01-16"});
    let ouverture = json!({"compagnie": compagnie, "route": "ouverture", "charge": {"jours": 30, "veille": false, "incidents_editeur": true, "sauvegarder": false}, "ecrit": true, "ok": true});
    for g in [&baisse, &modifier, &janvier, &ouverture] {
        gestes.push_str(&format!("{}\n", g));
    }
    std::fs::write(sc.join("gestes.jsonl"), gestes).unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);

    let jour = "2027-01-20";
    let virements = |mois: &str| reussi(&route(&c, "exporter-apercu", json!({"etat": "etat-des-virements", "periode": mois, "format": "csv"}), jour)).clone();
    let decembre = virements("2026-12").to_string();
    assert!(decembre.contains("\"a_recuperer\":\""), "decembre ne dit pas la difference a recuperer : {}", decembre);

    let r = crate::outils::modifier(&c, "2026-11", &carte, &json!({"lignes": au_taux(&taux)}), true, None, jour);
    assert_eq!(reussi(&r)["change"], json!(true), "{}", r);
    let janvier = virements("2027-01");
    let vire: Montant = janvier["sections"].as_array().into_iter().flatten().flat_map(|s| s["lignes"].as_array().into_iter().flatten()).filter_map(|l| l["net_paye"].as_str()).map(grandeur::<Montant>).sum();
    assert_eq!(vire, Montant::ZERO, "janvier vire ce que FULLER a garde : {}", janvier);
    let dit = reussi(&route(&c, "historique-ecran", json!({"partie": "trop-percus"}), jour)).to_string();
    assert!(dit.contains("Trop-perçus : 0."), "FULLER devrait encore quelque chose : {}", dit);
}
