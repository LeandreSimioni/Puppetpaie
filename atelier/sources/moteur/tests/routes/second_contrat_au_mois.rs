//! UN CDI NE SE REFAIT PAS D'UNE CARTE NEUVE : le debut ecrit sur la carte neuve d'un salarie dont le CDI commence le
//! meme jour et court deja se refuse et n'ecrit rien : un CDI revalide chaque mois reste un seul contrat, et le CDI se
//! modifie depuis sa carte.

use serde_json::json;

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, adresse, nombre, refus, reussi, route, saisir, valider};

#[test]
fn une_carte_neuve_ne_refait_pas_le_cdi_qui_court() {
    let d = dossier_de_test("second_contrat_au_mois", "cdi_revalide");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    // Les Faisceaux jusqu'a la carte de janvier : SVOBODA, en CDI depuis le 05/01/2026.
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let gestes: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), gestes.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);

    let saisie = json!({"salarie": "SVOBODA", "nature": "cdi", "debut": "2026-01-05", "salaire_mensuel": 3400, "quotite_contrat": nombre("151.67")});
    let id = json!(adresse(&c, crate::outils::le_mois("2026-01"), "SVOBODA", None));
    reussi(&valider(&c, "2026-01", Some(&id), &saisie, "2026-01-05"));

    let ecrits = || {
        let mut v: Vec<_> = std::fs::read_dir(c.join("engagements")).unwrap().map(|f| f.unwrap().path()).collect();
        v.sort();
        v.into_iter().map(|p| (p.clone(), std::fs::read(p).unwrap())).collect::<Vec<_>>()
    };
    // Une carte neuve de fevrier : son debut, qui dit le meme contrat, se refuse quand il arrive.
    let sans_debut = json!({"salarie": "SVOBODA", "nature": "cdi", "salaire_mensuel": 3400, "quotite_contrat": nombre("151.67")});
    let neuve = reussi(&saisir(&c, "2026-02", None, &sans_debut, "2026-02-02"))["engagement"].clone();
    let avant = ecrits();
    let (classe, phrase) = refus(&route(
        &c,
        "enregistrer-saisie",
        json!({"mois": "2026-02", "carte": {"ecrite": neuve}, "changements": [{"case": "debut", "valeur": "2026-01-05"}]}),
        "2026-02-02",
    ));
    assert_eq!(classe, "Refuse", "{}", phrase);
    assert!(ecrits() == avant, "le refus a ecrit : {}", phrase);
}

/// LES PRIMES D'UN CDI ECRIT AVANT QU'ELLES SOIENT DES LIGNES (la case « Primes » de la carte au mois, telle qu'une
/// installation l'ecrivait) se lisent et ne se perdent pas (AGENTS, regle de travail 2 ; `carte::FaitQuiOuvre::PrimesEcrites`) :
/// la carte les garde, un enregistrement les reecrit telles quelles, et le calcul pose pour chacune la ligne qu'il posait,
/// son libelle compris (`conges::lignes_du_mois`). Une prime sans rubrique fait refuser le calcul de sa carte seule, en
/// nommant la case ; sa rubrique dite, la carte se calcule.
#[test]
fn les_primes_d_un_cdi_ecrit_avant_se_lisent_en_lignes() {
    let d = dossier_de_test("second_contrat_au_mois", "primes_d_avant");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let gestes: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), gestes.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);

    let saisie = json!({"salarie": "SVOBODA", "nature": "cdi", "debut": "2026-01-05", "salaire_mensuel": 3400, "quotite_contrat": nombre("151.67")});
    // Le scenario a deja la carte de son CDI : elle se saisit depuis elle.
    let id = json!(adresse(&c, crate::outils::le_mois("2026-01"), "SVOBODA", None));
    reussi(&saisir(&c, "2026-01", Some(&id), &saisie, "2026-01-05"));
    // La carte telle que ses fichiers la disent au moment du geste : son adresse suit ce qui y est ecrit.
    let ecrite = || json!({"ecrite": crate::outils::adresse(&c, crate::outils::le_mois("2026-01"), "SVOBODA", None)});
    let fichier = "engagements/2026-01.json";
    let carte_ecrite = |f: &serde_json::Value| -> serde_json::Value {
        f["engagements"].as_array().unwrap().iter().find(|e| e["saisie"]["carte"]["salarie"] == "SVOBODA").expect("le CDI de SVOBODA")["saisie"]["carte"].clone()
    };
    let nommee = json!({"montant": 150, "rubrique": "prime", "libelle": "Prime de fin d'année"});
    let mut f = crate::outils::lire(&c, fichier);
    let e = f["engagements"].as_array_mut().unwrap().iter_mut().find(|e| e["saisie"]["carte"]["salarie"] == "SVOBODA").unwrap();
    e["saisie"]["carte"]["primes"] = json!([nommee, {"montant": 20, "rubrique": null, "libelle": null}]);
    crate::outils::ecrire(&c, fichier, &f);

    // La route lit les deux primes, telles qu'elles sont ecrites.
    let deux_primes = |primes: &serde_json::Value| {
        let p = primes.as_array().unwrap_or_else(|| panic!("des primes : {}", primes));
        assert_eq!(p.len(), 2, "{}", primes);
        assert_eq!(p[0]["libelle"], json!("Prime de fin d'année"), "{}", primes);
        assert!(p[1]["rubrique"].is_null(), "{}", primes);
    };
    let vue = crate::outils::saisie(&c, crate::outils::le_mois("2026-01"));
    deux_primes(&vue["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "SVOBODA").expect("la carte de SVOBODA")["primes"]);

    // La prime sans rubrique fait refuser le calcul de sa carte, elle seule, en nommant la case.
    let ouverte = crate::outils::carte_ouverte(&c, "2026-01", "SVOBODA", "2026-01-05");
    assert!(ouverte.to_string().contains("« Rubrique » de la prime de 20"), "{}", ouverte);

    // Un enregistrement les reecrit telles quelles.
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-01", "carte": ecrite(), "changements": [{"case": "lieu", "valeur": "Nantes"}]}), "2026-01-05"));
    deux_primes(&carte_ecrite(&crate::outils::lire(&c, fichier))["primes"]);

    // Sa rubrique dite, la carte se calcule : chaque prime est la ligne que le calcul posait, son libelle compris.
    let dite = json!([nommee, {"montant": 20, "rubrique": "prime", "libelle": null}]);
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-01", "carte": ecrite(), "changements": [{"case": "primes", "valeur": dite}]}), "2026-01-05"));
    let ouverte = crate::outils::paie_calculee(&c, "2026-01", "SVOBODA", "2026-01-05");
    let lignes = ouverte["remuneration"].as_array().unwrap_or_else(|| panic!("sa paie : {}", ouverte));
    let primes: Vec<&serde_json::Value> = lignes.iter().filter(|l| l["code"] == "prime").collect();
    assert_eq!(primes.len(), 2, "{}", ouverte);
    assert!(primes[0]["libelle"].as_str().unwrap().starts_with("Prime de fin d'année"), "{}", ouverte);
    let montant = |l: &serde_json::Value| crate::outils::grandeur::<socle::grandeurs::Montant>(l["montant"].as_str().unwrap());
    assert_eq!((montant(primes[0]), montant(primes[1])), (crate::outils::grandeur("150"), crate::outils::grandeur("20")), "{}", ouverte);

    // Un repas sans taux prend, sur une carte au mois comme sur un cachet, le tarif de la convention : le calcul paie ce
    // que la carte montre.
    let repas = json!([{"rubrique": "repas", "quantite": {"unites": 1}, "taux": null, "cases": ["restaurant"], "lieu": null, "dates": ["2026-01-12"], "planning": []}]);
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-01", "carte": ecrite(), "changements": [{"case": "lignes", "valeur": repas}]}), "2026-01-05"));
    let montree = crate::outils::carte_ouverte(&c, "2026-01", "SVOBODA", "2026-01-05")["carte"]["lignes"][0].clone();
    let payee = crate::outils::paie_calculee(&c, "2026-01", "SVOBODA", "2026-01-05");
    let payee = payee["remuneration"].as_array().unwrap().iter().find(|l| l["code"] == "repas").unwrap_or_else(|| panic!("le repas : {}", payee));
    assert_eq!((&montree["montant"], &montree["taux_pris"]), (&payee["montant"], &payee["montant"]), "{}", montree);
}
