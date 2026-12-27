use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{adresse, dossier_de_test, le_mois, reussi, route, valider_la_carte};

/// LA DEMANDE DE TAUX PART AVEC LA DPAE : deposee en test (route `deposer`, la DPAE du mois designee), la DPAE d'une
/// embauche sans taux de PAS emporte, dans le meme geste et le meme mode, le signalement d'amorcage (nature 08, motif 01) que sa
/// production a ecrit.
#[test]
fn la_dpae_deposee_emporte_la_demande_de_taux() {
    let d = dossier_de_test("case_de_depot", "dpae_amorcage");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-20";
    reussi(&valider_la_carte(&c, le_mois("2026-11"), "FULLER", jour));

    reussi(&route(&c, "deposer", json!({"quoi": "dpae", "mois": "2026-11", "mode": "test"}), jour));

    let journal = crate::outils::journal(&c);
    let lignes = journal.as_array().or_else(|| journal["lignes"].as_array()).cloned().unwrap_or_default();
    let parti = lignes.iter().any(|l| l["quoi"] == "dsn" && l["mode"] == "test" && l["fichier"] == "Amorcage01_FULLER_20261120.dsn");
    assert!(parti, "le signalement d'amorcage n'est pas parti avec la DPAE : {:?}", lignes.iter().map(|l| (&l["quoi"], &l["mode"], &l["fichier"])).collect::<Vec<_>>());
}

/// UNE DPAE QUI MANQUE D'UNE CASE REFUSE ET LE DIT, MEME QUAND UNE DPAE DU MOIS EST DEJA PARTIE : le depot ne reprend la
/// DPAE partie que quand rien ne reste a declarer. (Un salarie sans NIR ni sexe : la DPAE refusait en silence et l'ancien
/// fichier repartait a sa place.)
#[test]
fn une_dpae_a_qui_il_manque_une_case_refuse_au_lieu_de_reprendre_la_partie() {
    let d = dossier_de_test("case_de_depot", "dpae_manque");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-20";
    reussi(&valider_la_carte(&c, le_mois("2026-11"), "FULLER", jour));
    reussi(&route(&c, "deposer", json!({"quoi": "dpae", "mois": "2026-11", "mode": "test"}), jour));
    let lignes = || -> usize {
        let j = crate::outils::journal(&c);
        j.as_array().or_else(|| j["lignes"].as_array()).map_or(0, |l| l.iter().filter(|x| x["quoi"] == "dpae").count())
    };
    let avant = lignes();

    let chemin = c.join("config/salaries.json");
    let mut s: serde_json::Value = serde_json::from_slice(&std::fs::read(&chemin).unwrap()).unwrap();
    s["FULLER"].as_object_mut().unwrap().remove("date_naissance");
    std::fs::write(&chemin, serde_json::to_vec_pretty(&s).unwrap()).unwrap();

    let r = route(&c, "deposer", json!({"quoi": "dpae", "mois": "2026-11", "mode": "test"}), jour);
    assert_eq!(r["ok"], json!(false), "la DPAE est repartie sans sa case : {}", r);
    assert_eq!(lignes(), avant, "rien ne part d'un refus");
}

/// UNE DSN REELLE NE SE REFUSE JAMAIS A CELLE QUI VEUT L'ENVOYER (Leandre, 25/12/2026 : « le message il peut me prevenir mais
/// pas me bloquer »). La paie change, la DSN se refait, la paie revient, et le test d'apres reprend le fichier du premier : la
/// note de ce fichier suit la paie du jour, et l'envoi reel part sans question. La paie change encore, sans test : une
/// question, et « Envoyer quand même » (`forcer`, ce que la question dit) l'envoie.
#[test]
fn une_dsn_reelle_previent_et_ne_bloque_pas() {
    let d = dossier_de_test("case_de_depot", "dsn_reelle");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-12-02";
    reussi(&valider_la_carte(&c, le_mois("2026-11"), "FULLER", jour));
    let deposer = |mode: &str, forcer: Value| route(&c, "deposer", json!({"quoi": "dsn", "mois": "2026-11", "mode": mode, "forcer": forcer}), jour);
    // La paie de FULLER au taux `taux` (sa carte changee, puis « Modifier l'engagement »), et la DSN refaite comme a
    // l'ouverture de sa boite.
    let payer = |taux: u32| {
        let a = serde_json::to_value(adresse(&c, le_mois("2026-11"), "FULLER", None)).unwrap();
        let changement = json!([{"case": "ligne", "valeur": {"geste": "taux", "ligne": 0, "taux": taux}}]);
        reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": {"ecrite": a}, "changements": changement}), jour));
        reussi(&route(&c, "modifier-engagement", json!({"mois": "2026-11", "engagement": a, "confirme": true}), jour));
        reussi(&route(&c, "depot-apercu", json!({"mois": "2026-11"}), jour));
    };
    payer(200);
    reussi(&deposer("test", json!(null)));
    payer(210);
    payer(200);
    reussi(&deposer("test", json!(null)));
    payer(220);
    let question = deposer("reel", json!(null));
    assert_eq!(question["ok"], json!(false), "une paie jamais testee part sans rien dire : {}", question);
    assert!(question.to_string().contains("Envoyer quand même"), "{}", question);
    payer(200);
    // CE QUE LA DSN SEULE PORTE LA REND PERIMEE (le bug : le motif de fin ne s'imprime pas au bulletin, qui garde son numero
    // une fois parti, et la DSN testee partait avec l'ancien) : le bulletin remis, un autre motif demande un autre test.
    reussi(&route(&c, "envoyer-documents", json!({"mois": "2026-11"}), jour));
    let finir = |motif: Value| {
        let a = serde_json::to_value(adresse(&c, le_mois("2026-11"), "FULLER", None)).unwrap();
        reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": {"ecrite": a}, "changements": [{"case": "motif_rupture", "valeur": motif}]}), jour));
        reussi(&route(&c, "modifier-engagement", json!({"mois": "2026-11", "engagement": a, "confirme": true}), jour));
    };
    let bulletin = || crate::outils::paie_ecrite(&c, "2026-11", "FULLER", None)["bulletin"].clone();
    let remis = bulletin();
    finir(json!("034"));
    assert!(remis.is_string() && bulletin() == remis, "le bulletin remis reste juste : {}", bulletin());
    assert_eq!(deposer("reel", json!(null))["ok"], json!(false), "la DSN testee part avec l'ancien motif");
    finir(json!(null));
    reussi(&deposer("reel", json!(null)));
    payer(230);
    let question = deposer("reel", json!(null));
    reussi(&deposer("reel", question["refus"]["a_part"]["confirmer"]["valeur"].clone()));
}
