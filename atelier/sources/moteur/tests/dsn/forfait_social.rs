//! LE FORFAIT SOCIAL SUR LES CONTRIBUTIONS PATRONALES DE PREVOYANCE, A PARTIR DE ONZE SALARIES. BOSS, assiette generale,
//! § 480 (`atelier/reference/sources/boss/boss-assiette-generale-20260801.txt`) : il « n’est pas dû sur [...] les
//! contributions patronales au financement de prestations complémentaires de prévoyance, pour les entreprises qui
//! emploient moins de 11 salariés » (CSS L. 137-15) ; son taux, 8 % (CSS L. 137-16) ; l'effectif, celui du code de la
//! securite sociale (L. 130-1, II : le seuil est franchi quand il est atteint cinq annees civiles consecutives,
//! `contexte::EffectifsParAnnee::atteint`). Au nominatif, la base 05 et la cotisation 071 ; au bordereau, le CTP 479
//! (table d'equivalence de l'Urssaf, `atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`).
//!
//! Les Treteaux du banc paient FULLER, artiste intermittent, deux cachets en novembre 2026 : sa prevoyance patronale est
//! l'assiette. Onze salaries chacune des cinq annees d'avant : le bulletin porte le forfait social a 8 % de sa base au
//! centime, la DSN sa base 05, sa cotisation 071 et le CTP 479. Quinze de 2021 a 2024, puis cinq en 2025 : le seuil n'est
//! pas franchi, rien de tout cela.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, ecrire, identite, individu, le_mois, nombre, paie_ecrite, paires, reussi, route, valider, valider_la_carte};

const JOUR: &str = "2026-12-01";

/// Les Treteaux du banc, la carte de FULLER de novembre 2026 encore en saisie, avec `effectifs` salaries de 2021 a 2025.
/// `du` : le seuil est franchi, et la compagnie a la surcouche qu'un tel effectif demande (`seuils_effectif` du socle
/// 2026 : la formation a 1 % a partir de onze, le versement mobilite dit). La carte validee ensuite ; la DSN de novembre,
/// son texte.
fn novembre_a(effectifs: [u32; 5], du: bool, test: &str) -> (PathBuf, String) {
    let d = dossier_de_test("forfait_social", test);
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let annees: serde_json::Map<String, Value> = (2021..=2025).zip(effectifs).map(|(a, n)| (a.to_string(), json!({"A01": {"valeur": n}}))).collect();
    ecrire(&c, "config/effectifs.json", &json!({"quoi": "effectifs du banc", "annees": annees}));
    if du {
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

/// Un montant positif ecrit (« 123.45 », « 27.3 », « 300 »), en centimes.
fn centimes(v: &str) -> i64 {
    let (e, c) = v.split_once('.').unwrap_or((v, ""));
    assert!(c.len() <= 2, "un montant au centime : {}", v);
    e.parse::<i64>().unwrap() * 100 + format!("{:0<2}", c).parse::<i64>().unwrap()
}

/// La paie de la page de `salarie` en `mois` (`outils::paie_ecrite` rend la page, la paie est dessous).
fn paie_de(c: &Path, mois: &str, salarie: &str) -> Value {
    paie_ecrite(c, mois, salarie, None)["paie"].clone()
}

/// La ligne de cotisation du forfait social de la paie ecrite (son id, `droit::forme_bareme::FORFAIT_SOCIAL`), s'il y en a.
fn ligne_du_forfait_social(paie: &Value) -> Option<&Value> {
    paie["lignes"].as_array().unwrap_or_else(|| panic!("une paie ecrite a ses lignes : {}", paie)).iter().find(|l| l["id"] == "forfait_social")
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
fn onze_salaries_cinq_annees_de_suite_le_forfait_social_est_du() {
    let (c, dsn) = novembre_a([11; 5], true, "onze");
    let paie = paie_de(&c, "2026-11", "FULLER");
    let ligne = ligne_du_forfait_social(&paie).unwrap_or_else(|| panic!("le bulletin porte le forfait social : {}", paie));
    let base = centimes(ligne["base"].as_str().unwrap());
    assert!(base > 0, "l'assiette du forfait social, la prevoyance patronale : {}", ligne);
    // CSS L. 137-16 : 8 %, au centime.
    assert_eq!(centimes(ligne["montant_pat"].as_str().unwrap()), (base * 8 + 50) / 100, "le forfait social du bulletin, 8 % de sa base : {}", ligne);

    let fuller = individu(&dsn, "FULLER");
    let base_05 = sous(&fuller, "S21.G00.78.001", "05", "S21.G00.78.004");
    assert_eq!(base_05, vec![format!("{}.{:02}", base / 100, base % 100)], "la base 05 est celle du bulletin : {:?}", fuller);
    let montant = sous(&fuller, "S21.G00.81.001", "071", "S21.G00.81.004");
    assert_eq!(montant.len(), 1, "une cotisation 071 : {:?}", fuller);
    assert_eq!(centimes(&montant[0]), (base * 8 + 50) / 100, "071 = 8 % de la base 05");

    let ctp_479 = sous(&paires(&dsn), "S21.G00.23.001", "479", "S21.G00.23.004");
    assert_eq!(ctp_479.len(), 1, "le CTP 479 au bordereau : {}", dsn);
    assert_eq!(centimes(&ctp_479[0]), (base + 50) / 100 * 100, "le 479 somme la base 05, a l'euro");
}

#[test]
fn une_annee_sous_onze_et_le_seuil_n_est_pas_franchi() {
    let (c, dsn) = novembre_a([15, 15, 15, 15, 5], false, "quinze-puis-cinq");
    let paie = paie_de(&c, "2026-11", "FULLER");
    assert!(ligne_du_forfait_social(&paie).is_none(), "{}", paie);
    let fuller = individu(&dsn, "FULLER");
    assert!(sous(&fuller, "S21.G00.78.001", "05", "S21.G00.78.004").is_empty(), "{:?}", fuller);
    assert!(sous(&fuller, "S21.G00.81.001", "071", "S21.G00.81.004").is_empty(), "{:?}", fuller);
    assert!(sous(&paires(&dsn), "S21.G00.23.001", "479", "S21.G00.23.004").is_empty(), "{}", dsn);
}

/// LA LIMITE D'EXCLUSION DE LA PREVOYANCE, DE LA PAIE A LA DSN. CSS D. 242-1 ; BOSS, protection sociale complementaire,
/// § 170 (`atelier/reference/sources/boss/boss-protection-sociale-complementaire-20260101.txt`) : les contributions
/// patronales de l'annee sont exclues de l'assiette dans la limite de 6 % du plafond annuel et 1,5 % de la remuneration,
/// au plus 12 % du plafond ; « Le montant annuel » qui la depasse entre dans la base des cotisations, la paie qui la
/// franchit portant ce que l'annee n'avait pas encore reintegre. Les Faisceaux paient SVOBODA, en CDI depuis le
/// 01/01/2026 (dans la compagnie depuis le 01/10/2025), 2 500 € par mois. Ses garanties a la charge de l'employeur : le contrat
/// de prevoyance, 12 % de la tranche 1 (300 €), et la complementaire sante conventionnelle, 0,55 % du plafond mensuel (22,03 €),
/// que la limite compte aussi (BOSS, meme fichier, § 280, l. 424 : « les remboursements de frais de sante ») : 322,03 € par
/// mois. La limite, en 2026 (plafond annuel 48 060 €, ses parts a l'euro) : 2 884 € (6 %) plus
/// 1,5 % de la remuneration, au plus 5 767 € (12 %). En octobre, 3 220,30 € pour 3 259 € : rien. En novembre, 3 542,33 € pour
/// 2 884 + 412,50 = 3 296,50 € : 245,83 € reintegres. En decembre, 3 864,36 € pour 2 884 + 450 = 3 334 € : 530,36 € sur l'annee,
/// dont 284,53 € en decembre. De janvier a octobre, rien : ni la cle `prevoyance_reintegree`, ni composant 04 dans la DSN. Celle de
/// decembre declare la base brute avec l'excedent, et l'excedent en composant 04 (`declarations::dsn`, bloc S21.G00.79).
#[test]
fn la_prevoyance_au_dela_de_la_limite_entre_dans_la_base_de_la_paie_et_de_la_dsn() {
    let d = dossier_de_test("forfait_social", "limite_prevoyance");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);

    // Le contrat de prevoyance de la compagnie : 12 % de la tranche 1, toute la part a l'employeur.
    let contrat = json!({"regime": "contrat", "taux": {"t1_non_cadre": 12, "t1_cadre": 12, "part_patronale": 100}});
    // Et ce que la DSN demande a l'employeur, que le scenario laisse vide : qui les organismes contactent, la taxe sur les
    // salaires.
    let contact = json!({"civilite": "01", "nom_prenom_affichage": "Appia Adolphe", "tel": "0100000052", "email": "direction@les-faisceaux.invalid"});
    let fiche = json!({"nom": "entreprise", "confirme": true, "changements": [
        {"case": "prevoyance_permanents", "valeur": contrat},
        {"case": "declarant_dsn", "valeur": contact},
        {"case": "taxe_sur_les_salaires", "valeur": {"tva": "assujettie", "part_tva": 100}}
    ]});
    reussi(&route(&c, "enregistrer-fiche", fiche, "2026-01-05"));

    // Dans la compagnie depuis le 01/10/2025 : trois mois d'anciennete au 01/01/2026, le jour de l'an est paye (L. 3133-3)
    // et janvier vaut 2 500 € comme les autres mois.
    let depuis = json!({"nom": "salarie", "cle": "SVOBODA", "confirme": true, "changements": [{"case": "date_anciennete", "valeur": "2025-10-01"}]});
    reussi(&route(&c, "enregistrer-fiche", depuis, "2026-01-05"));
    let cdi = json!({"salarie": "SVOBODA", "nature": "cdi", "debut": "2026-01-01", "salaire_mensuel": 2500, "quotite_contrat": nombre("151.67")});
    let id = json!(identite(&c, le_mois("2026-01"), "SVOBODA", None));
    reussi(&valider(&c, "2026-01", Some(&id), &cdi, "2026-01-05"));
    // La validation de janvier ecrit les mois suivants du CDI, chacun lisant ceux d'avant.

    // Novembre : 245,83 € ; decembre : 284,53 € ; rien avant.
    let attendue = |m: u32| -> Option<i64> {
        match m {
            11 => Some(24_583),
            12 => Some(28_453),
            _ => None,
        }
    };
    let ecrit = |v: &Value| centimes(v.as_str().unwrap_or_else(|| panic!("un montant ecrit : {}", v)));
    for m in 1..=12 {
        let mois = format!("2026-{:02}", m);
        let page = paie_ecrite(&c, &mois, "SVOBODA", None);
        let paie = &page["paie"];
        assert_eq!(ecrit(&paie["brut"]), 250_000, "2 500 € en {} : {}", mois, paie);
        // Ce que le code compte pour la limite, toutes les garanties de la paie : ce que son apport a l'annee porte.
        assert_eq!(ecrit(&page["annee"]["prevoyance"]["contributions"]), 32_203, "les garanties de {}, 300 € + 22,03 € : {}", mois, page["annee"]);
        match attendue(m) {
            None => assert!(paie.get("prevoyance_reintegree").is_none(), "{} n'excede rien : {}", mois, paie),
            Some(a) => assert_eq!(ecrit(&paie["prevoyance_reintegree"]), a, "l'excedent de {} : {}", mois, paie),
        }
        let r = route(&c, "depot-apercu", json!({"quoi": "dsn", "mois": mois}), "2026-12-28");
        let dsn = std::fs::read_to_string(reussi(&r)["fichier"].as_str().unwrap()).unwrap();
        let svoboda = individu(&dsn, "SVOBODA");
        let composant_04 = sous(&svoboda, "S21.G00.79.001", "04", "S21.G00.79.004");
        match m {
            12 => {
                assert_eq!(sous(&svoboda, "S21.G00.78.001", "03", "S21.G00.78.004"), vec!["2784.53".to_string()], "la base brute, excedent compris : {:?}", svoboda);
                assert_eq!(composant_04, vec!["284.53".to_string()], "l'excedent en composant 04 : {:?}", svoboda);
            }
            11 => assert_eq!(composant_04, vec!["245.83".to_string()], "l'excedent en composant 04 : {:?}", svoboda),
            _ => assert!(composant_04.is_empty(), "aucun composant 04 en {} : {:?}", mois, svoboda),
        }
    }
}
