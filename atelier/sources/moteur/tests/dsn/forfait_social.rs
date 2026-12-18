//! LE FORFAIT SOCIAL SUR LES CONTRIBUTIONS PATRONALES DE PREVOYANCE, A PARTIR DE ONZE SALARIES. CSS L. 137-15 : la
//! contribution « à la charge de l'employeur » sur ce qui va a la CSG et sort de l'assiette des cotisations, dont ne sont
//! pas redevables « les employeurs de moins de onze salariés au titre des contributions versées [...] pour le financement
//! de prestations complémentaires de prévoyance » ; L. 137-16 : 8 % ; l'effectif, celui de L. 130-1, II (cinq annees
//! civiles consecutives) ; BOSS, protection sociale complementaire, § 50, et assiette generale, § 480
//! (`atelier/reference/sources/boss/`). Au nominatif, la base 05 et la cotisation 071 ; au bordereau, le CTP 479 (table
//! d'equivalence de l'Urssaf, `atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`).
//!
//! Les Treteaux du banc paient FULLER, artiste intermittent, deux cachets en novembre 2026 : sa prevoyance patronale est
//! l'assiette. A quinze salaries depuis cinq ans, le bulletin porte le forfait social, la DSN sa base 05, sa cotisation 071 a
//! 8 % et le CTP 479 ; a cinq, rien de tout cela.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, ecrire, individu, le_mois, paie_ecrite, paires, reussi, route, valider_la_carte};

const JOUR: &str = "2026-12-01";

/// Les Treteaux du banc, la carte de FULLER de novembre 2026 encore en saisie, avec `effectif` salaries chacune des cinq
/// annees civiles d'avant 2026, et la surcouche qu'un tel effectif demande (`seuils_effectif` du socle 2026 : la formation
/// a 1 % a partir de onze, le versement mobilite dit). La carte validee ensuite ; la DSN de novembre, son texte.
fn novembre_a(effectif: u32, test: &str) -> (PathBuf, String) {
    let d = dossier_de_test("forfait_social", test);
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let annees: serde_json::Map<String, Value> = (2021..=2025).map(|a| (a.to_string(), json!({"A01": {"valeur": effectif}}))).collect();
    ecrire(&c, "config/effectifs.json", &json!({"quoi": "effectifs du banc", "annees": annees}));
    if effectif >= 11 {
        let mut bareme = surcouche_ecrite(&c);
        fondre(
            &mut bareme,
            json!({
                "versement_mobilite": "aucun",
                "par_nature": {"permanent": {
                    "cotisations_dsn": {"128": {"taux": 1.0}},
                    "rubriques_ajoutees": {"autres_4": {"taux_pat": 1.0, "composants": [1.0]}}
                }}
            }),
        );
        ecrire(&c, "config/baremes/2026.json", &bareme);
    }
    reussi(&valider_la_carte(&c, le_mois("2026-11"), "FULLER", JOUR));
    let r = route(&c, "depot-apercu", json!({"quoi": "dsn", "mois": "2026-11"}), JOUR);
    let dsn = std::fs::read_to_string(reussi(&r)["fichier"].as_str().unwrap()).unwrap();
    (c, dsn)
}

/// La surcouche 2026 de la compagnie, telle qu'elle est ecrite, ou celle d'une compagnie qui n'en a pas.
fn surcouche_ecrite(c: &Path) -> Value {
    match std::fs::read(c.join("config/baremes/2026.json")) {
        Ok(o) => serde_json::from_slice(&o).unwrap(),
        Err(_) => json!({"annee": 2026, "socle": 2026}),
    }
}

/// `dessus` fondu dans `dessous`, objet par objet.
fn fondre(dessous: &mut Value, dessus: Value) {
    match (dessous, dessus) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                fondre(a.entry(k).or_insert(Value::Null), v);
            }
        }
        (a, b) => *a = b,
    }
}

/// Un montant positif de la norme (« 123.45 »), en centimes.
fn centimes(v: &str) -> i64 {
    let (e, c) = v.split_once('.').unwrap_or((v, "00"));
    e.parse::<i64>().unwrap() * 100 + c.parse::<i64>().unwrap()
}

/// Le bulletin porte-t-il la ligne du forfait social (son libelle, ou son id) ?
fn porte_le_forfait_social(paie: &Value) -> bool {
    let s = paie.to_string();
    s.contains("Forfait social") || s.contains("forfait_social")
}

/// Les valeurs de `rubrique` qui suivent chaque `apres` = `code` dans `v`, jusqu'au bloc suivant de la meme rubrique.
fn sous(v: &[(String, String)], apres: &str, code: &str, rubrique: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut dedans = false;
    for (k, x) in v {
        if k == apres {
            dedans = x == code;
        } else if dedans && k == rubrique {
            out.push(x.clone());
        }
    }
    out
}

#[test]
fn a_onze_salaries_la_prevoyance_patronale_paie_le_forfait_social() {
    let (c, dsn) = novembre_a(15, "quinze");
    let paie = paie_ecrite(&c, "2026-11", "FULLER", None);
    assert!(porte_le_forfait_social(&paie), "le bulletin porte le forfait social : {}", paie);

    let fuller = individu(&dsn, "FULLER");
    let base_05 = sous(&fuller, "S21.G00.78.001", "05", "S21.G00.78.004");
    assert_eq!(base_05.len(), 1, "une base 05 : {:?}", fuller);
    let assiette = centimes(&base_05[0]);
    assert!(assiette > 0, "l'assiette du forfait social, la prevoyance patronale : {:?}", base_05);
    let montant = sous(&fuller, "S21.G00.81.001", "071", "S21.G00.81.004");
    assert_eq!(montant.len(), 1, "une cotisation 071 : {:?}", fuller);
    // L. 137-16 : 8 %, au centime.
    assert_eq!(centimes(&montant[0]), (assiette * 8 + 50) / 100, "071 = 8 % de {}", base_05[0]);

    let tout = paires(&dsn);
    let ctp_479 = sous(&tout, "S21.G00.23.001", "479", "S21.G00.23.004");
    assert_eq!(ctp_479.len(), 1, "le CTP 479 au bordereau : {}", dsn);
    assert_eq!(centimes(&ctp_479[0]), (assiette + 50) / 100 * 100, "le 479 somme la base 05, a l'euro");
}

#[test]
fn sous_onze_salaries_rien_ne_change() {
    let (c, dsn) = novembre_a(5, "cinq");
    let paie = paie_ecrite(&c, "2026-11", "FULLER", None);
    assert!(!porte_le_forfait_social(&paie), "{}", paie);
    let fuller = individu(&dsn, "FULLER");
    assert!(sous(&fuller, "S21.G00.78.001", "05", "S21.G00.78.004").is_empty(), "{:?}", fuller);
    assert!(sous(&fuller, "S21.G00.81.001", "071", "S21.G00.81.004").is_empty(), "{:?}", fuller);
    assert!(sous(&paires(&dsn), "S21.G00.23.001", "479", "S21.G00.23.004").is_empty(), "{}", dsn);
}
