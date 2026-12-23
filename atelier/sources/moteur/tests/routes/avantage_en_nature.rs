//! L'AVANTAGE EN NATURE N'EST PAS UNE SOMME VERSEE : le bulletin porte « la somme qui aurait été versée au salarié en
//! l'absence de retenue à la source » (C. trav. R. 3243-1, 9°, le net a payer avant impot) et « Le montant de la somme
//! effectivement reçue par le salarié » (10°, ce net moins l'impot preleve), `atelier/reference/sources/code-du-travail/
//! xml/R3243-1.xml` ; qu'un repas fourni ne soit pas une somme est une inference. L'avantage entre
//! dans le brut et dans le montant net social, qui compte « les avantages et accessoires en nature ou en argent » (arrete
//! du 25/02/2016, art. 1er, II, 1°, `atelier/reference/sources/montant-net-social/legi-arrete-20160225-bulletin.md`) ; le
//! net a payer, non. Le banc des Treteaux : FULLER, deux cachets en novembre 2026, et un repas fourni de 20 €.

use serde_json::json;

use crate::outils::rejeu::{rejouer_dossier, scenario};
use socle::grandeurs::Montant;

use crate::outils::{dossier_de_test, grandeur, adresse, le_mois, paie_ecrite, reussi, route, valider, valider_la_carte};

#[test]
fn le_net_a_payer_ne_compte_pas_l_avantage_en_nature() {
    let d = dossier_de_test("avantage_en_nature", "net_a_payer");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-02";
    let mois = le_mois("2026-11");
    let lignes = json!([
        {"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": "Salle fictive de Rezé", "dates": ["2026-11-20", "2026-11-21"], "planning": []},
        {"rubrique": "avantage_nature", "montant": 20, "genre": "02"},
    ]);
    let carte = json!({"ecrite": adresse(&c, mois, "FULLER", None)});
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}), jour));
    reussi(&valider_la_carte(&c, mois, "FULLER", jour));

    // La paie ecrite porte ses montants sous `paie` (`engagement::paie_ecrite::PaieEcrite`).
    let p = paie_ecrite(&c, "2026-11", "FULLER", None)["paie"].clone();
    let m = |cle: &str| grandeur::<Montant>(p[cle].as_str().unwrap_or_else(|| panic!("{} : {}", cle, p)));
    let avantage = grandeur::<Montant>("20");
    let remuneration = p["remuneration"].as_array().unwrap();
    assert!(remuneration.iter().any(|l| l["code"] == "avantage_nature" && grandeur::<Montant>(l["montant"].as_str().unwrap()) == avantage), "{}", p);
    // Aucune autre ligne hors assiette : le net d'avant (brut moins cotisations salariales) est le montant net social.
    assert!(remuneration.iter().all(|l| l["soumis"] == json!(true)), "{}", p);
    assert_eq!(m("net_social"), m("brut") - m("total_sal"), "{}", p);
    assert_eq!(m("net_a_payer"), m("net_social") - avantage, "{}", p);
}

/// LE REPAS D'UN STAGIAIRE DONT LA GRATIFICATION N'EST PAS OBLIGATOIRE entre dans la franchise (Urssaf, « Accueillir un
/// stagiaire étudiant », `atelier/reference/sources/apprentissage-et-stages/`, l. 214-216 : « Ils seront exonérés si la somme
/// (gratification plus avantages en nature) ne dépasse pas le seuil de la franchise ; dans le cas contraire, le dépassement sera
/// soumis à cotisations sociales »). FULLER, en stage deux semaines de novembre 2026 : 70 h a 2 €, 140 €, et 200 € de repas.
/// La franchise est de 70 x 4,50 = 315 € : elle prend 175 € des repas, et 25 € cotisent. Aucun contrat de sante ni de
/// prevoyance ne se demande a la compagnie, dont le seul salarie au mois est un stagiaire.
#[test]
fn le_repas_d_un_stagiaire_entre_dans_la_franchise() {
    let d = dossier_de_test("avantage_en_nature", "stagiaire");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-02";
    let changements = json!([{"case": "emploie_des_permanents", "valeur": true}, {"case": "date_de_versement_permanents", "valeur": {"quand": "fin_du_mois"}}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": changements}), jour));
    let ses_jours = json!([{"case": "jours_travailles", "valeur": ["lundi", "mardi", "mercredi", "jeudi", "vendredi"]}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "salarie", "cle": "FULLER", "confirme": true, "changements": ses_jours}), jour));
    let stage = json!({"salarie": "FULLER", "nature": "stage", "debut": "2026-11-02", "fin": "2026-11-13", "gratification_horaire": 2, "heures_de_presence": 70,
        "lignes": [{"rubrique": "avantage_nature", "montant": 200, "genre": "02"}]});
    reussi(&valider(&c, "2026-11", None, &stage, jour));

    let p = paie_ecrite(&c, "2026-11", "FULLER", None)["paie"].clone();
    let m = |cle: &str| grandeur::<Montant>(p[cle].as_str().unwrap_or_else(|| panic!("{} : {}", cle, p)));
    let ligne = |code: &str| p["remuneration"].as_array().unwrap().iter().find(|l| l["code"] == code).map(|l| grandeur::<Montant>(l["montant"].as_str().unwrap()));
    assert_eq!(ligne("gratification_stage"), Some(grandeur("140")), "{}", p);
    assert_eq!(ligne("avantage_nature_stage"), Some(grandeur("175")), "{}", p);
    assert_eq!(ligne("avantage_nature"), Some(grandeur("25")), "{}", p);
    assert_eq!(m("brut"), grandeur("25"), "{}", p);
    // Les repas sont une remuneration, et pas une somme versee.
    assert_eq!(m("net_social"), grandeur::<Montant>("340") - m("total_sal"), "{}", p);
    assert_eq!(m("net_a_payer"), grandeur::<Montant>("140") - m("total_sal"), "{}", p);
    assert_eq!(m("cout_employeur"), grandeur::<Montant>("340") + m("total_pat"), "{}", p);

    for quand in ["2026-10-20", jour, "2026-12-01"] {
        let demarrage = reussi(&route(&c, "pour-demarrer", json!({}), quand)).to_string();
        assert!(!demarrage.contains("organismes_permanents"), "{} : {}", quand, demarrage);
    }
}
