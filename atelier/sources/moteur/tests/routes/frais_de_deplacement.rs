//! LE REPAS ET LA NUITÉE EN DÉPLACEMENT, AU TARIF DE LA CONVENTION ET DANS LES LIMITES DE L'ARRÊTÉ.
//! - Une ligne sans taux prend le tarif de la convention : 3090, avenant du 21 juillet 2025
//!   (`atelier/reference/sources/legifrance-3090-avenant-salaires-20250721.md`, l. 429-432) : « Chambre et
//!   petit-déjeuner : 70,28 euros. Chaque repas principal : 17,85 euros. »
//! - Arrêté du 4 septembre 2025 (`atelier/reference/sources/dfs/arrete-2025-frais-professionnels/articles-20261103.md`),
//!   valeurs au 1er janvier 2026 (BOSS, Frais professionnels, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`) :
//!   le repas, 21,40 € quand le salarié est contraint de le prendre au restaurant, 10,40 € sinon (art. 3, 1° et 3° ;
//!   § 240-260) ; la nuitée, 76,60 € par jour à Paris et en petite couronne, 56,80 € ailleurs (art. 5, I, 1° ; § 1290) ;
//!   au-delà, la fraction excédentaire entre dans l'assiette sauf si l'employeur prouve son emploi (§ 270).
//! - Hors déduction forfaitaire spécifique, un artiste suit ces limites comme tout salarié : l'annexe 2 de l'arrêté ne
//!   joue qu'« en cas de déduction forfaitaire spécifique »
//!   (`atelier/reference/sources/dfs/annexes-2025/legi-arrete-20250904-frais-professionnels-annexe2-frais-hors-assiette-20250907.txt`, l. 5).
//! - Hors de la métropole : l'arrêté du 3 juillet 2006 (art. 1, a) ; à l'étranger, la journée, à l'indemnité de mission
//!   du pays de son annexe, réduite de ce que la compagnie paie elle-même (art. 2 ; BOSS § 1340-1390).
//! Les Tréteaux du Banc (3090), FULLER, comédienne sans DFS, en tournée en novembre 2026.

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use socle::grandeurs::{Montant, MontantUnitaire};

use crate::outils::{dossier_de_test, grandeur, adresse, le_mois, ligne_de_paie, paie_calculee, paie_ecrite, reussi, route, taux_de_la_ligne, valider_la_carte};

#[test]
fn le_repas_et_la_nuitee_au_dela_de_leur_limite_entrent_dans_l_assiette() {
    let d = dossier_de_test("frais_de_deplacement", "treteaux");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"route\":\"apercu\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);

    let jours = json!(["2026-11-20", "2026-11-21"]);
    // La paie de la carte de FULLER, et, sous `ouverte`, sa carte telle que l'apercu la rend, ses « Détail » ouverts.
    let carte = std::cell::RefCell::new(json!({"neuve": "cddu_spectacle"}));
    let lue = || -> Value {
        let mut p = paie_calculee(&c, "2026-11", "FULLER", "2026-11-02");
        let charge = json!({"mois": "2026-11", "engagement": carte.borrow()["ecrite"], "details": [0, 1, 2]});
        p["ouverte"] = reussi(&route(&c, "apercu", charge, "2026-11-02"))["paies"][0].clone();
        p
    };
    // Aux lignes `lignes`, ecrites (`enregistrer-saisie`).
    let apercu_de = |lignes: Vec<Value>| -> Value {
        let changements = json!([{"case": "salarie", "valeur": "FULLER"}, {"case": "spectacle", "valeur": "le-banc-des-menteurs"}, {"case": "lignes", "valeur": lignes}]);
        let carte_visee = carte.borrow().clone();
        let r = reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte_visee, "changements": changements}), "2026-11-02")).clone();
        *carte.borrow_mut() = json!({"ecrite": r["engagement"]});
        lue()
    };
    // `frais` : les lignes de frais de la carte (« repas », « nuitee »), chacune avec ses cases cochées.
    let paie = |frais: &[(&str, &[&str])]| -> Value {
        let mut lignes = vec![json!({"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": jours, "planning": []})];
        for (rubrique, cases) in frais {
            lignes.push(json!({"rubrique": rubrique, "quantite": {"unites": 2}, "taux": null, "territoire": null, "cases": cases, "lieu": null, "dates": jours, "planning": []}));
        }
        apercu_de(lignes)
    };
    let ligne = ligne_de_paie;
    // Un montant, et le taux d'une ligne (des euros par unite), tels que la reponse les ecrit.
    let n = |v: &Value| grandeur::<Montant>(v.as_str().unwrap());
    let t = taux_de_la_ligne;
    let cases = |p: &Value, i: u64| -> Vec<String> {
        p["ouverte"]["cases"].as_array().unwrap().iter().filter(|c| c["ligne"] == i).map(|c| c["case"].as_str().unwrap().to_string()).collect()
    };
    let sans = paie(&[]);

    // Un repas sans nuitée, sans case : la limite du repas hors des locaux, 10,40 (7,45 au-delà, soumis).
    let repas = paie(&[("repas", &[])]);
    assert_eq!(t(&ligne(&repas, "repas").unwrap()), grandeur("10.4"));
    assert_eq!(n(&ligne(&repas, "repas_au_dela").expect("la part du repas au-delà")["montant"]), grandeur("14.90"));
    // Ses cases se cochent jour par jour, dans son « Détail » : rien sous la ligne.
    let detail = |p: &Value| p["ouverte"]["carte"]["lignes"][1]["par_jour"].clone();
    let titres = |p: &Value| detail(p)["tetes"].as_array().unwrap().iter().map(|x| x["titre"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert!(cases(&repas, 1).is_empty(), "{}", repas["ouverte"]["cases"]);
    assert_eq!(titres(&repas), ["Repas", "Contraint d'aller au restaurant", "Facture"], "{}", detail(&repas));
    // Au restaurant : 17,85 sous 21,40, hors assiette au tarif de la convention. Une ligne qui le dit d'elle-même (sa
    // forme d'avant) : il vaut pour chacun de ses jours, et s'y écrit.
    let restaurant = paie(&[("repas", &["restaurant"])]);
    assert!(ligne(&restaurant, "repas_au_dela").is_none());
    assert_eq!((t(&ligne(&restaurant, "repas").unwrap()), n(&restaurant["brut"])), (grandeur("17.85"), n(&sans["brut"])));
    let vue = crate::outils::saisie(&c, le_mois("2026-11"));
    let ecrite = vue["engagements"].as_array().unwrap().iter().flat_map(|e| e["lignes"].as_array().into_iter().flatten()).find(|l| l["rubrique"] == "repas").expect("la ligne du repas");
    let saisie = reussi(&route(&c, "saisie", json!({"mois": "2026-11"}), "2026-11-02")).clone();
    let montree = saisie["cartes"].as_array().unwrap().iter().flat_map(|x| x["saisie"]["lignes"].as_array().into_iter().flatten()).find(|l| l["rubrique"] == "repas").expect("le repas de la carte en saisie");
    assert!(montree["taux"].is_null(), "{}", montree);
    assert_eq!((&ecrite["cases"], &ecrite["dates"][0]["cases"], &ecrite["dates"][1]["cases"]), (&json!([]), &json!(["restaurant"]), &json!(["restaurant"])), "{}", ecrite);

    // AU RESTAURANT, LA FACTURE : JOUR PAR JOUR, chaque repas à sa limite (arrêté du 4 septembre 2025, art. 3,
    // 1° et 3° : « par repas » ; BOSS § 240-270). Un repas le 20, au restaurant (17,85 sous 21,40 : rien), un le 21, pas
    // au restaurant (17,85 au-delà de 10,40 : 7,45 € entrent dans le brut).
    let un_repas = |jour: &str, cases: &[&str]| json!({"jour": jour, "quantite": {"unites": 1}, "cases": cases});
    let cachets = json!({"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": jours, "planning": []});
    let repas_du_jour = |dates: Value| json!({"rubrique": "repas", "taux": null, "dates": dates, "planning": []});
    let jour_par_jour = apercu_de(vec![cachets.clone(), repas_du_jour(json!([un_repas("2026-11-20", &["restaurant"]), un_repas("2026-11-21", &[])]))]);
    assert_eq!(n(&ligne(&jour_par_jour, "repas_au_dela").expect("la part du repas du 21 au-delà")["montant"]), grandeur("7.45"), "{}", jour_par_jour["remuneration"]);
    assert_eq!(n(&jour_par_jour["brut"]), n(&sans["brut"]) + grandeur::<Montant>("7.45"));
    // Chaque repas à son taux : celui du 20 au tarif saisi, celui du 21 coupé à sa limite.
    let taux_des_repas: Vec<MontantUnitaire> = jour_par_jour["remuneration"].as_array().unwrap().iter().filter(|x| x["code"] == "repas").map(t).collect();
    assert_eq!(taux_des_repas, vec![grandeur::<MontantUnitaire>("17.85"), grandeur("10.4")], "{}", jour_par_jour["remuneration"]);
    let coche = |p: &Value, j: usize, k: usize| detail(p)["jours"][j]["cases"][k]["valeur"].clone();
    assert_eq!((coche(&jour_par_jour, 0, 1), coche(&jour_par_jour, 1, 1), coche(&jour_par_jour, 1, 2)), (json!(true), json!(null), json!(null)), "{}", detail(&jour_par_jour));
    // La facture du 21, à son taux : sa part reste hors de l'assiette (BOSS § 120, § 270).
    let facture_du_21 = json!({"jour": "2026-11-21", "quantite": {"unites": 1}, "facture": "17.85"});
    let justifie_le_21 = apercu_de(vec![cachets.clone(), repas_du_jour(json!([un_repas("2026-11-20", &["restaurant"]), facture_du_21]))]);
    assert!(ligne(&justifie_le_21, "repas_au_dela").is_none());
    assert_eq!(n(&justifie_le_21["brut"]), n(&sans["brut"]));
    // Ce que la facture change à la carte (BOSS § 120, § 270), quels que soient les jours cochés : sans aucune, les 7,45 €
    // du 21 entrent dans le brut.
    let facture = reussi(&route(&c, "la-facture", json!({"mois": "2026-11", "engagement": carte.borrow()["ecrite"], "ligne": 1}), "2026-11-02")).clone();
    assert!(facture["phrase"].as_str().unwrap().starts_with("Sur cette carte, sans aucune facture : 7,45\u{a0}€ entrent dans le brut ;"), "{}", facture);

    // UNE LIGNE DE REPAS ÉCRITE AVANT, ses cases sur elle, se lit telle quelle : elles valent pour chacun de ses jours.
    let fichier = c.join("engagements/2026-11.json");
    let mut ecrit: Value = serde_json::from_slice(&std::fs::read(&fichier).unwrap()).unwrap();
    fn a_l_ancienne(v: &mut Value) {
        match v {
            Value::Object(m) if m.get("rubrique") == Some(&json!("repas")) => {
                m.insert("cases".into(), json!(["restaurant"]));
                m.insert("dates".into(), json!(["2026-11-20", "2026-11-21"]));
            }
            Value::Object(m) => m.values_mut().for_each(a_l_ancienne),
            Value::Array(a) => a.iter_mut().for_each(a_l_ancienne),
            _ => {}
        }
    }
    a_l_ancienne(&mut ecrit);
    std::fs::write(&fichier, serde_json::to_vec_pretty(&ecrit).unwrap()).unwrap();
    let avant = lue();
    assert!(ligne(&avant, "repas_au_dela").is_none(), "{}", avant["remuneration"]);
    assert_eq!((coche(&avant, 0, 1), coche(&avant, 1, 1)), (json!(true), json!(true)), "{}", detail(&avant));

    // En tournée hors de Paris : le repas en grand déplacement à 21,40 sans case ; la nuitée à 56,80, 13,48 au-delà.
    let tournee = paie(&[("repas", &[]), ("nuitee", &[])]);
    // Le tarif de la convention, qu'une case de taux vide laisse prendre, se dit à côté d'elle. Validée et rouverte, la
    // carte se montre telle qu'elle est écrite : ses cases de taux restent vides.
    let pris = |p: &Value| [1, 2].map(|i| p["carte"]["lignes"][i]["taux_pris"].clone());
    assert_eq!(pris(&tournee["ouverte"]), [json!("17.85"), json!("70.28")], "{}", tournee["ouverte"]["carte"]);
    assert!(ligne(&tournee, "repas_au_dela").is_none());
    assert_eq!(t(&ligne(&tournee, "nuitee").unwrap()), grandeur("56.8"));
    assert_eq!(n(&ligne(&tournee, "nuitee_au_dela").expect("la part de la nuitée au-delà")["montant"]), grandeur("26.96"));
    // Ses cases se cochent jour par jour, dans son « Détail », comme celles du repas : rien sous la ligne.
    assert_eq!((cases(&tournee, 1), cases(&tournee, 2)), (Vec::<String>::new(), Vec::<String>::new()));
    let titres_de_la_nuitee = tournee["ouverte"]["carte"]["lignes"][2]["par_jour"]["tetes"].as_array().unwrap().iter().map(|x| x["titre"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(titres_de_la_nuitee, ["Nuitée", "Paris ou petite couronne", "Facture"], "{}", tournee["ouverte"]["carte"]["lignes"][2]);
    // À Paris : 70,28 sous 76,60 ; tout est hors assiette.
    let paris = paie(&[("repas", &[]), ("nuitee", &["paris"])]);
    assert!(ligne(&paris, "nuitee_au_dela").is_none());
    assert_eq!(n(&paris["brut"]), n(&sans["brut"]));
    assert_eq!(n(&paris["net_a_payer"]) - n(&sans["net_a_payer"]), grandeur("176.26"));
    assert_eq!(n(&paris["cout_employeur"]), n(&sans["cout_employeur"]));
    // Au survol de son montant, sans rien ouvrir : ce qui entre dans le brut faute de facture.
    assert_eq!(tournee["ouverte"]["carte"]["lignes"][2]["survol_du_montant"], "Dont 26,96\u{a0}€ dans le brut, faute de facture.", "{}", tournee["ouverte"]["carte"]["lignes"][2]);
    // LA FACTURE DE CHAQUE NUIT (BOSS § 120, § 270) : ce qui dépasse la limite n'est sans cotisations que jusqu'à elle.
    // 62 € : 2 × 8,28 = 16,56 entrent dans le brut ; 70,28 € ou plus : rien.
    let nuits = |facture: &str| -> Value {
        let dates = json!([{"jour": "2026-11-20", "facture": facture}, {"jour": "2026-11-21", "facture": facture}]);
        apercu_de(vec![json!({"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": jours, "planning": []}), json!({"rubrique": "nuitee", "quantite": {"unites": 2}, "taux": null, "dates": dates, "planning": []})])
    };
    assert_eq!(n(&ligne(&nuits("62"), "nuitee_au_dela").expect("la part au-delà de la facture")["montant"]), grandeur("16.56"));
    let justifie = nuits("70.28");
    assert!(ligne(&justifie, "nuitee_au_dela").is_none());
    assert_eq!(n(&justifie["brut"]), n(&sans["brut"]));
    // « TOUT », en tête des « Facture conservée » : la case de la colonne remplit les nuits vides au taux payé, garde
    // celle qu'on a tapée, et les vide toutes une fois cochée.
    let toutes = |p: &Value| p["ouverte"]["carte"]["lignes"][1]["par_jour"]["tetes"].as_array().unwrap().iter().find(|x| x["titre"] == "Facture").expect("la colonne des factures")["toutes"].clone();
    let cliquer = |case: &Value| -> Value {
        let r = reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte.borrow().clone(), "changements": [case["changement"]]}), "2026-11-02")).clone();
        *carte.borrow_mut() = json!({"ecrite": r["engagement"]});
        lue()
    };
    let une_tapee = json!([{"jour": "2026-11-20", "facture": "62"}, "2026-11-21"]);
    let avant = apercu_de(vec![cachets.clone(), json!({"rubrique": "nuitee", "quantite": {"unites": 2}, "taux": null, "dates": une_tapee, "planning": []})]);
    assert_eq!((&toutes(&avant)["libelle"], &toutes(&avant)["cochee"]), (&json!("Tout"), &json!(false)));
    let cochee = cliquer(&toutes(&avant));
    assert_eq!(n(&ligne(&cochee, "nuitee_au_dela").expect("la nuit à 62 €")["montant"]), grandeur("8.28"));
    assert_eq!(toutes(&cochee)["cochee"], true);
    // À droite de chaque montant, la sienne : on n'a pas la facture du 21.
    let du_21 = |p: &Value| p["ouverte"]["carte"]["lignes"][1]["par_jour"]["jours"][1]["cases"].as_array().unwrap().iter().find(|x| x["cle"] == "facture").expect("la facture du 21")["coche"].clone();
    let sans_le_21 = cliquer(&du_21(&cochee));
    assert_eq!((&du_21(&sans_le_21)["cochee"], &toutes(&sans_le_21)["cochee"]), (&json!(false), &json!(false)));
    // 8,28 € de la nuit à 62 €, 13,48 € de celle du 21, sans facture.
    assert_eq!(n(&sans_le_21["brut"]), n(&sans["brut"]) + grandeur::<Montant>("21.76"));
    let cochee = cliquer(&du_21(&sans_le_21));
    let videe = cliquer(&toutes(&cochee));
    assert_eq!((n(&ligne(&videe, "nuitee_au_dela").expect("plus aucune facture")["montant"]), &toutes(&videe)["cochee"]), (grandeur("26.96"), &json!(false)));
    // L'ANCIEN « JUSTIFICATIF CONSERVÉ » qu'une compagnie a écrit se lit et ne dit rien : il ne disait pas la facture.
    let mut ecrit: Value = serde_json::from_slice(&std::fs::read(&fichier).unwrap()).unwrap();
    fn coche_d_avant(v: &mut Value) {
        match v {
            Value::Object(m) if m.get("rubrique") == Some(&json!("nuitee")) => {
                m.insert("cases".into(), json!(["justificatif"]));
                m.insert("dates".into(), json!([{"jour": "2026-11-20", "cases": ["justificatif"]}, "2026-11-21"]));
            }
            Value::Object(m) => m.values_mut().for_each(coche_d_avant),
            Value::Array(a) => a.iter_mut().for_each(coche_d_avant),
            _ => {}
        }
    }
    coche_d_avant(&mut ecrit);
    std::fs::write(&fichier, serde_json::to_vec_pretty(&ecrit).unwrap()).unwrap();
    let ancienne_coche = lue();
    assert_eq!(n(&ligne(&ancienne_coche, "nuitee_au_dela").expect("la part de la nuitée au-delà")["montant"]), grandeur("26.96"), "{}", ancienne_coche["remuneration"]);

    // AU-DELÀ DE TROIS MOIS SUR UN MÊME LIEU (arrêté du 4 septembre 2025, art. 5, II,
    // `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/legifrance-arrete-frais-professionnels-20250904-20261130.txt`,
    // l. 163-177) : 85 % de la limite du 4e au 24e mois, 70 % jusqu'au 60e, « arrondis à la dizaine de centimes d'euro la
    // plus proche », plus rien au-delà. À Paris, 76,60 × 0,85 = 65,11, soit 65,10 ; × 0,70 = 53,62, soit 53,60. Deux nuits
    // à 80 €, le palier choisi sur la ligne : 2 × 14,90 = 29,80 au-delà, puis 2 × 26,40 = 52,80, puis les 160 €.
    for (palier, limite, au_dela) in [("du_4e_au_24e_mois", Some("65.1"), "29.80"), ("du_25e_au_60e_mois", Some("53.6"), "52.80"), ("au_dela_du_60e_mois", None, "160.00")] {
        let nuitee = json!({"rubrique": "nuitee", "quantite": {"unites": 2}, "taux": 80, "territoire": null, "affectation": palier, "cases": ["paris"], "lieu": null, "dates": jours, "planning": []});
        let p = apercu_de(vec![json!({"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": jours, "planning": []}), nuitee]);
        assert_eq!(n(&ligne(&p, "nuitee_au_dela").expect("la part de la nuitée au-delà")["montant"]), grandeur(au_dela), "{}", palier);
        if let Some(limite) = limite {
            assert_eq!(t(&ligne(&p, "nuitee").unwrap()), grandeur(limite), "{}", palier);
        }
    }

    // HORS DE LA MÉTROPOLE, le lieu de la ligne (`territoire`) dit la limite. `frais` : (rubrique, taux, lieu, cases).
    let ailleurs = |frais: &[(&str, &str, &str, &[&str])]| -> Value {
        let mut lignes = vec![json!({"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": jours, "planning": []})];
        for (rubrique, taux, lieu, cases) in frais {
            let q = if *rubrique == "repas" { 4 } else { 2 };
            lignes.push(json!({"rubrique": rubrique, "quantite": {"unites": q}, "taux": taux, "territoire": lieu, "cases": cases, "lieu": null, "dates": jours, "planning": []}));
        }
        apercu_de(lignes)
    };
    // Outre-mer : arrêté du 3 juillet 2006, art. 1, a)
    // (`atelier/reference/sources/arrete-2006-indemnites-de-mission/legifrance-arrete-20060703-indemnites-de-mission-20261103.txt`,
    // l. 17-30 ; BOSS § 1350-1360) : 120 € la nuit, 20 € le repas aux Antilles, 24 € en Nouvelle-Calédonie.
    let dom = ailleurs(&[("nuitee", "130", "dom", &[]), ("repas", "25", "dom", &[])]);
    assert_eq!((t(&ligne(&dom, "nuitee").unwrap()), t(&ligne(&dom, "repas").unwrap())), (grandeur("120"), grandeur("20")));
    assert_eq!(n(&ligne(&dom, "repas_au_dela").unwrap()["montant"]), grandeur("20.00"));
    let noumea = ailleurs(&[("repas", "25", "pacifique", &[])]);
    assert_eq!(t(&ligne(&noumea, "repas").unwrap()), grandeur("24"));
    // UNE JOURNÉE À L'ÉTRANGER : le logement et les repas du jour, dans la limite de l'indemnité de mission du pays (BOSS
    // § 1380-1390 ; l'Allemagne, 240 € depuis le 27/11/2025, `logiciel/donnees/missions/indemnites.csv`), réduite de
    // 17,5 % quand la compagnie paie elle-même un repas (arrêté du 3 juillet 2006, art. 2) : 198 € par jour. Trois jours à
    // 240 €, le repas de midi payé par la compagnie : 3 × 42 = 126 € entrent dans le brut.
    let trois = json!(["2026-11-20", "2026-11-21", "2026-11-22"]);
    let cachets = json!({"rubrique": "cachet", "quantite": {"cachets": 3}, "taux": 150, "lieu": null, "dates": trois, "planning": []});
    let journee = json!({"rubrique": "journee_a_l_etranger", "quantite": {"unites": 3}, "taux": 240, "pays": "DE", "cases": ["midi_offert"], "dates": trois, "planning": []});
    let allemagne = apercu_de(vec![cachets, journee]);
    assert_eq!(t(&ligne(&allemagne, "journee_a_l_etranger").unwrap()), grandeur("198"));
    assert_eq!(n(&ligne(&allemagne, "journee_a_l_etranger_au_dela").expect("la part de la journée au-delà")["montant"]), grandeur("126.00"));

    // UNE PAIE VALIDÉE QU'ON ROUVRE dit de ses lignes ce que la carte en saisie en disait : ses colonnes « Paris ou petite
    // couronne » et « Facture », ses montants, ses aides (`engagement::avec_ses_marques`).
    // Le repas à 17,85 €, une nuit payée le même jour, est sous sa limite de 21,40 € : il n'appelle ni case ni facture.
    let en_saisie = paie(&[("repas", &[]), ("nuitee", &[])]);
    reussi(&valider_la_carte(&c, le_mois("2026-11"), "FULLER", "2026-11-02"));
    let charge = json!({"mois": "2026-11", "engagement": carte.borrow()["ecrite"], "details": [0, 1, 2]});
    let validee = reussi(&route(&c, "apercu", charge, "2026-11-02"))["paies"][0].clone();
    assert_eq!(pris(&validee), pris(&en_saisie["ouverte"]));
    for (i, colonnes) in [(1, 1), (2, 3)] {
        assert!(validee["saisie"]["lignes"][i]["rubrique"].is_string() && validee["saisie"]["lignes"][i]["taux"].is_null(), "{}", validee["saisie"]);
        let par_jour = |p: &Value| p["carte"]["lignes"][i]["par_jour"]["tetes"].clone();
        assert_eq!(par_jour(&validee).as_array().map(Vec::len), Some(colonnes), "{}", validee["carte"]["lignes"][i]);
        assert_eq!(par_jour(&validee), par_jour(&en_saisie["ouverte"]));
        assert_eq!(validee["carte"]["lignes"][i]["montant"], en_saisie["ouverte"]["carte"]["lignes"][i]["montant"]);
    }
}

/// SOUS DEDUCTION FORFAITAIRE SPECIFIQUE, LE REMBOURSEMENT DE FRAIS ENTRE DANS L'ASSIETTE AVANT L'ABATTEMENT QUAND LA
/// COMPAGNIE COCHE « COTISER AUSSI SUR LES FRAIS REMBOURSES » (sinon il reste dehors : BOSS, § 2320) : arrete du
/// 4 septembre 2025, art. 9, I, al. 4 (`atelier/reference/sources/dfs/arrete-2025-frais-professionnels/articles-20261110.md`,
/// l. 43 : « y compris, le cas échéant, les indemnités versées [...] à titre de remboursement des frais professionnels,
/// à l'exception de celles » de son annexe 2) ; BOSS, Frais professionnels, § 2240
/// (`atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`, l. 2794-2796). L'annexe 2
/// (`atelier/reference/sources/dfs/annexes-2025/legi-arrete-20250904-frais-professionnels-annexe2-frais-hors-assiette-20250907.txt`)
/// ne laisse dehors, pour une artiste dramatique, que « Les indemnités journalières de "défraiement" » d'une tournée
/// (I, 2°) : pas un défraiement remboursé au réel. Le chômage d'un intermittent les compte, avant l'abattement (fiche
/// net-entreprises 484 : « 4500 + 500 = 5000 »).
/// FULLER, artiste dramatique (18 % en 2026, art. 9, II), deux cachets de 150 € et 20 € de défraiement au réel : 300 + 20
/// = 320 ; l'assiette abattue, 320 × 0,82 = 262,40 (246 si le défraiement restait dehors) ; la déduction, 320 − 262,40 =
/// 57,60. L'assiette minimum (CSS R. 242-1, al. 6) ne joue pas : un cachet ne paie pas une durée (BOSS, § 2230).
#[test]
fn sous_dfs_le_remboursement_de_frais_n_entre_dans_l_assiette_que_si_la_compagnie_le_coche() {
    let d = dossier_de_test("frais_de_deplacement", "dfs");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let jour = "2026-11-02";
    let mois = le_mois("2026-11");
    // La compagnie opte par accord collectif (art. 9, I, al. 2) ; la fiche de FULLER dit sa profession.
    let option = json!({"nom": "entreprise", "confirme": true, "changements": [{"case": "deduction_forfaitaire_option", "valeur": "accord_collectif"}]});
    let cocher = json!({"nom": "entreprise", "confirme": true, "changements": [{"case": "cotiser_sur_les_frais", "valeur": true}]});
    reussi(&route(&c, "enregistrer-fiche", option, jour));
    let profession = json!({"nom": "salarie", "cle": "FULLER", "confirme": true, "depuis": "2026-11-01",
        "changements": [{"case": "deduction_forfaitaire", "valeur": "artiste_dramatique"}]});
    reussi(&route(&c, "enregistrer-fiche", profession, jour));
    let jours = json!(["2026-11-20", "2026-11-21"]);
    let lignes = json!([
        {"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": jours, "planning": []},
        {"rubrique": "defraiement_reel", "montant": 20},
    ]);
    let carte = json!({"ecrite": adresse(&c, mois, "FULLER", None)});
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}), jour));
    // Un montant de la paie ecrite, en texte ou en nombre.
    let m = |v: &Value| grandeur::<Montant>(v.to_string().trim_matches('"'));
    // Sans la case, les 20 € restent hors de l'assiette : 300 × 0,82 = 246.
    let p = paie_calculee(&c, "2026-11", "FULLER", jour);
    assert_eq!(m(&p["bases"]["brut_dfs"]), grandeur("246"), "{}", p);
    reussi(&route(&c, "enregistrer-fiche", cocher, jour));
    reussi(&valider_la_carte(&c, mois, "FULLER", jour));

    let p = paie_ecrite(&c, "2026-11", "FULLER", None)["paie"].clone();
    let dfs = &p["deduction_forfaitaire"];
    assert_eq!(m(&p["brut"]), grandeur("300"), "{}", p);
    assert_eq!((m(&dfs["frais_reintegres"]), m(&dfs["montant"])), (grandeur("20"), grandeur("57.60")), "{}", p);
    assert_eq!(m(&p["bases"]["brut_dfs"]), grandeur("262.40"), "{}", p);
    assert_eq!((m(&p["bases"]["brut_chomage"]), m(&p["assiette_chomage"])), (grandeur("320"), grandeur("320")), "{}", p);
}

/// LE FORFAIT MOBILITES DURABLES AU-DELA DE LA LIMITE DE L'ANNEE : hors assiette « dans la limite de 600 euros par an et
/// par salarié » (BOSS, Frais professionnels, § 1130, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`
/// l. 1289-1290 ; CGI art. 81, 19° ter, b, `atelier/reference/sources/code-general-des-impots/articles-20261110.md`). FULLER
/// recoit 600 € en novembre 2026, paie validee ; en decembre, 100 € de plus : la limite de l'annee est prise, les 100 €
/// entrent dans le brut (1 cachet de 150 + 100 = 250).
#[test]
fn le_forfait_mobilites_durables_au_dela_de_la_limite_de_l_annee_entre_dans_le_brut() {
    let d = dossier_de_test("frais_de_deplacement", "forfait_mobilites");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let m = |v: &Value| grandeur::<Montant>(v.to_string().trim_matches('"'));
    let ligne = ligne_de_paie;

    let novembre = le_mois("2026-11");
    let lignes = json!([
        {"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": ["2026-11-20", "2026-11-21"], "planning": []},
        {"rubrique": "forfait_mobilites_durables", "montant": 600},
    ]);
    let carte = json!({"ecrite": adresse(&c, novembre, "FULLER", None)});
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}), "2026-11-02"));
    reussi(&valider_la_carte(&c, novembre, "FULLER", "2026-11-02"));
    let p = paie_ecrite(&c, "2026-11", "FULLER", None)["paie"].clone();
    assert!(ligne(&p, "forfait_mobilites_durables_au_dela").is_none(), "{}", p);
    assert_eq!(m(&p["brut"]), grandeur("300"), "{}", p);

    let changements = json!([
        {"case": "salarie", "valeur": "FULLER"},
        {"case": "spectacle", "valeur": "le-banc-des-menteurs"},
        {"case": "lignes", "valeur": [
            {"rubrique": "cachet", "quantite": {"cachets": 1}, "taux": 150, "lieu": null, "dates": ["2026-12-10"], "planning": []},
            {"rubrique": "forfait_mobilites_durables", "montant": 100},
        ]},
    ]);
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-12", "carte": {"neuve": "cddu_spectacle"}, "changements": changements}), "2026-12-01"));
    let p = paie_calculee(&c, "2026-12", "FULLER", "2026-12-01");
    assert_eq!(m(&ligne(&p, "forfait_mobilites_durables_au_dela").expect("la part au-delà de la limite")["montant"]), grandeur("100"), "{}", p);
    assert_eq!(m(&p["brut"]), grandeur("250"), "{}", p);
}

/// L'INDEMNITE KILOMETRIQUE AU BAREME DE L'ANNEE : « d représente la distance annuelle parcourue à titre professionnel »
/// (brochure IR 2026, tableau 5, `atelier/reference/sources/impots-bareme-kilometrique/impots-brochure-ir2026-traitements-salaires-20261201.txt`) ;
/// une voiture de 5 CV : `d × 0,636` jusqu'a 5 000 km, `(d × 0,357) + 1395` de 5 001 a 20 000 km. FULLER fait 3 000 km
/// en novembre 2026, paie validee : 1 908 € ; 4 000 km en decembre, 7 000 km dans l'annee : 3 894 € en tout, 1 986 € ce
/// mois-ci. Sans vehicule sur sa fiche, sa carte ne se calcule pas et la ligne dit quoi remplir ; une fiche qui dit sa
/// voiture et sa puissance sans cocher « Tout électrique » le dit entier (une case a cocher decochee dit non).
#[test]
fn l_indemnite_kilometrique_suit_le_bareme_sur_les_kilometres_de_l_annee() {
    let d = dossier_de_test("frais_de_deplacement", "kilometres");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let m = |v: &Value| grandeur::<Montant>(v.to_string().trim_matches('"'));
    let ligne = ligne_de_paie;
    let novembre = le_mois("2026-11");
    let lignes = json!([
        {"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": ["2026-11-20", "2026-11-21"], "planning": []},
        {"rubrique": "indemnite_kilometrique", "quantite": {"unites": 3000}},
    ]);
    let carte = json!({"ecrite": adresse(&c, novembre, "FULLER", None)});
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}), "2026-11-02"));

    // Sans vehicule : la carte ne se calcule pas, la ligne dit quoi remplir.
    let a = reussi(&route(&c, "apercu", json!({"mois": "2026-11"}), "2026-11-02")).clone();
    assert!(a.to_string().contains(droit::kilometrique::VEHICULE_A_DIRE), "{}", a);

    // « Tout électrique » laissee decochee n'ecrit rien : elle dit non, et le vehicule est entier (ticket #846).
    let vehicule = json!({"nom": "salarie", "cle": "FULLER", "confirme": true, "changements": [
        {"case": "vehicule_personnel", "valeur": "voiture"}, {"case": "puissance_vehicule", "valeur": "5_cv"}]});
    reussi(&route(&c, "enregistrer-fiche", vehicule, "2026-11-02"));
    reussi(&valider_la_carte(&c, novembre, "FULLER", "2026-11-02"));
    let p = paie_ecrite(&c, "2026-11", "FULLER", None)["paie"].clone();
    assert_eq!(m(&ligne(&p, "indemnite_kilometrique").expect("l'indemnité de novembre")["montant"]), grandeur("1908"), "{}", p);
    assert_eq!(m(&p["brut"]), grandeur("300"), "{}", p);
    let ouverte = crate::outils::carte_ouverte(&c, "2026-11", "FULLER", "2026-11-02");
    assert_eq!(ouverte["carte"]["lignes"][1]["taux_ecrit"]["taux"], "0,636\u{a0}€", "{}", ouverte["carte"]);

    // Une paie validee garde ce qu'elle a paye : sa fiche qui change (une voiture 100 % electrique, 0,763 € le km) la
    // relit sans changer son indemnite.
    let electrique = |oui: bool| {
        json!({"nom": "salarie", "cle": "FULLER", "confirme": true, "depuis": "2026-11-02", "changements": [
            {"case": "vehicule_electrique", "valeur": oui}]})
    };
    reussi(&route(&c, "enregistrer-fiche", electrique(true), "2026-11-02"));
    reussi(&route(&c, "apercu", json!({"mois": "2026-11"}), "2026-11-02"));
    let p = paie_ecrite(&c, "2026-11", "FULLER", None)["paie"].clone();
    assert_eq!(m(&ligne(&p, "indemnite_kilometrique").expect("l'indemnité de novembre, relue")["montant"]), grandeur("1908"), "{}", p);
    reussi(&route(&c, "enregistrer-fiche", electrique(false), "2026-11-02"));

    let changements = json!([
        {"case": "salarie", "valeur": "FULLER"},
        {"case": "spectacle", "valeur": "le-banc-des-menteurs"},
        {"case": "lignes", "valeur": [
            {"rubrique": "cachet", "quantite": {"cachets": 1}, "taux": 150, "lieu": null, "dates": ["2026-12-10"], "planning": []},
            {"rubrique": "indemnite_kilometrique", "quantite": {"unites": 4000}},
        ]},
    ]);
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-12", "carte": {"neuve": "cddu_spectacle"}, "changements": changements}), "2026-12-01"));
    let p = paie_calculee(&c, "2026-12", "FULLER", "2026-12-01");
    assert_eq!(m(&ligne(&p, "indemnite_kilometrique").expect("l'indemnité de décembre")["montant"]), grandeur("1986"), "{}", p);
}

/// L'INDEMNITE KILOMETRIQUE D'UN SALARIE QUI CHANGE DE VEHICULE : le vehicule est une case datee de sa fiche, chaque
/// ligne prend celui de son jour, et les kilometres de l'annee se comptent vehicule par vehicule
/// (BOI-RSA-BASE-30-50-30-20, § 440). FULLER fait 3 000 km
/// en voiture de 5 CV en novembre 2026 (`d × 0,636` : 1 908 €), puis, a moto de 3 a 5 CV depuis le 1er decembre,
/// 2 000 km en decembre : le tableau 6 (`d × 0,468` jusqu'a 3 000 km) sur ses seuls 2 000 km a moto, 936 € (et non
/// 164 €, le bareme moto de 5 000 km moins celui de 3 000 km).
#[test]
fn l_indemnite_kilometrique_se_compte_vehicule_par_vehicule() {
    let d = dossier_de_test("frais_de_deplacement", "deux_vehicules");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let m = |v: &Value| grandeur::<Montant>(v.to_string().trim_matches('"'));
    let vehicule = |genre: &str, puissance: &str, depuis: &str| {
        json!({"nom": "salarie", "cle": "FULLER", "confirme": true, "depuis": depuis, "changements": [
            {"case": "vehicule_personnel", "valeur": genre}, {"case": "puissance_vehicule", "valeur": puissance}, {"case": "vehicule_electrique", "valeur": false}]})
    };
    reussi(&route(&c, "enregistrer-fiche", vehicule("voiture", "5_cv", "2026-11-02"), "2026-11-02"));
    let novembre = le_mois("2026-11");
    let lignes = json!([
        {"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": ["2026-11-20", "2026-11-21"], "planning": []},
        {"rubrique": "indemnite_kilometrique", "quantite": {"unites": 3000}},
    ]);
    let carte = json!({"ecrite": adresse(&c, novembre, "FULLER", None)});
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}), "2026-11-02"));
    reussi(&valider_la_carte(&c, novembre, "FULLER", "2026-11-02"));
    let p = paie_ecrite(&c, "2026-11", "FULLER", None)["paie"].clone();
    assert_eq!(m(&ligne_de_paie(&p, "indemnite_kilometrique").expect("l'indemnité de novembre")["montant"]), grandeur("1908"), "{}", p);

    reussi(&route(&c, "enregistrer-fiche", vehicule("moto", "3_4_ou_5_cv", "2026-12-01"), "2026-12-01"));
    let changements = json!([
        {"case": "salarie", "valeur": "FULLER"},
        {"case": "spectacle", "valeur": "le-banc-des-menteurs"},
        {"case": "lignes", "valeur": [
            {"rubrique": "cachet", "quantite": {"cachets": 1}, "taux": 150, "lieu": null, "dates": ["2026-12-10"], "planning": []},
            {"rubrique": "indemnite_kilometrique", "quantite": {"unites": 2000}},
        ]},
    ]);
    reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-12", "carte": {"neuve": "cddu_spectacle"}, "changements": changements}), "2026-12-01"));
    let p = paie_calculee(&c, "2026-12", "FULLER", "2026-12-01");
    assert_eq!(m(&ligne_de_paie(&p, "indemnite_kilometrique").expect("l'indemnité de décembre")["montant"]), grandeur("936"), "{}", p);
}

/// L'ABONNEMENT DE TRANSPORT PRIS EN CHARGE AU-DELA DE LA MOITIE : la prise en charge obligatoire, 50 % du cout du titre
/// (C. trav. R. 3261-1, `atelier/reference/sources/code-du-travail/articles-20261202.md`), hors assiette et non
/// imposable (CGI art. 81, 19° ter, a) ; au-dela, la prise en charge facultative, exoneree « dans la limite des frais
/// réellement engagés » (BOSS, Frais professionnels, § 620, `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`
/// l. 702-704) ; l'impot en laisse 25 % du prix jusqu'en 2026 (loi 2022-1157, art. 2, III), et le reste est imposable.
/// FULLER, un abonnement de 86 € pris en charge a 100 % : 43 € d'obligatoire, 21,50 € que l'impot laisse et 21,50 €
/// imposables, hors du brut tous ; a 50 %, le net imposable a 21,50 € de moins.
#[test]
fn l_abonnement_pris_en_charge_au_dela_de_la_moitie_met_la_part_facultative_a_part() {
    let d = dossier_de_test("frais_de_deplacement", "abonnement");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let m = |v: &Value| grandeur::<Montant>(v.to_string().trim_matches('"'));
    let ligne = ligne_de_paie;
    let novembre = le_mois("2026-11");
    let paie_a = |part: u32| {
        let lignes = json!([
            {"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": ["2026-11-20", "2026-11-21"], "planning": []},
            {"rubrique": "abonnement_transport", "taux_majoration": part, "base": 86},
        ]);
        let carte = json!({"ecrite": adresse(&c, novembre, "FULLER", None)});
        reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}), "2026-11-02"));
        paie_calculee(&c, "2026-11", "FULLER", "2026-11-02")
    };
    let entiere = paie_a(100);
    assert_eq!(m(&ligne(&entiere, "abonnement_transport").expect("la prise en charge obligatoire")["montant"]), grandeur("43"), "{}", entiere);
    assert_eq!(m(&ligne(&entiere, "abonnement_transport_exonere").expect("la part que l'impot laisse")["montant"]), grandeur("21.5"), "{}", entiere);
    assert_eq!(m(&ligne(&entiere, "abonnement_transport_au_dela").expect("la part imposable")["montant"]), grandeur("21.5"), "{}", entiere);
    assert_eq!(m(&entiere["brut"]), grandeur("300"), "{}", entiere);
    let moitie = paie_a(50);
    assert!(ligne(&moitie, "abonnement_transport_au_dela").is_none(), "{}", moitie);
    assert_eq!(m(&moitie["brut"]), grandeur("300"), "{}", moitie);
    assert_eq!(m(&entiere["net_imposable"]) - m(&moitie["net_imposable"]), grandeur("21.5"), "{} {}", entiere, moitie);
}

/// LE CONTRAT DIT CHAQUE FRAIS ENTIER, A COTE DU BRUT, AVEC OU SANS FACTURE (`engagement::au_contrat` ; C. trav.
/// L. 1242-12, 7°, « Le montant de la rémunération et de ses différentes composantes »), quand la paie en coupe la part
/// au-dela de la limite. Un contrat deja parti sous l'ecriture d'avant, qui comptait cette part dans son brut, se refait.
#[test]
fn le_contrat_dit_chaque_frais_entier_a_cote_du_brut() {
    use droit::marqueurs::Marqueur;
    let d = dossier_de_test("frais_de_deplacement", "au_contrat");
    let (_, c) = rejouer_dossier(&scenario("treteaux-du-banc"), &d);
    let (mois, jour) = ("2027-01", "2026-12-20");
    let jours = json!(["2027-01-20", "2027-01-21"]);
    let mut carte = json!({"neuve": "cddu_spectacle"});
    // Le brut, le detail et le hors-brut du contrat de FULLER, ses deux cachets et ses lignes de frais `frais` ; et le
    // brut de sa paie.
    let mut contrat = |frais: Value| -> (String, String, String, Montant) {
        let mut lignes = vec![json!({"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": jours, "planning": []})];
        lignes.extend(frais.as_array().unwrap().iter().cloned());
        let changements = json!([{"case": "salarie", "valeur": "FULLER"}, {"case": "spectacle", "valeur": "le-banc-des-menteurs"}, {"case": "lignes", "valeur": lignes}]);
        let r = reussi(&route(&c, "enregistrer-saisie", json!({"mois": mois, "carte": carte, "changements": changements}), jour)).clone();
        carte = json!({"ecrite": r["engagement"]});
        let ctx = mur::contexte(&c, Some(crate::outils::le_jour(jour))).unwrap().du_mois(le_mois(mois)).unwrap();
        let vue = engagement::vue_requise(&ctx.lu, le_mois(mois)).unwrap();
        let paies = engagement::paies_de_la_saisie(&ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), &vue, &[]).unwrap().paies;
        let p = paies.iter().find(|p| p.engagement.salarie.as_str() == "FULLER").expect("la paie de la carte");
        // La carte n'est pas validée : son numéro se donne.
        let numero = socle::forme::lire_texte("\"FU1.27.01\"", "le numéro du test").unwrap();
        let v = documents::avenant::valeurs_de_la_paie(&ctx, &documents::avenant::ent_du_mois(&ctx, le_mois(mois)), p, Some(&numero)).unwrap();
        let dit = |m: Marqueur| v.get(&m).cloned().expect("ce que le contrat dit").replace('\u{a0}', " ");
        (dit(Marqueur::RemunerationBrut), dit(Marqueur::RemunerationDetail), dit(Marqueur::RemunerationHorsBrut), p.brut)
    };
    let nuitees = |dates: Value| json!([{"rubrique": "nuitee", "quantite": {"unites": 2}, "taux": 71.33, "dates": dates}]);
    let entier = |hors: &str| ("300,00".to_string(), "2 cachets de représentation à 150,00 €".to_string(), hors.to_string());
    let sans_le_brut = |(b, d, h, _): &(String, String, String, Montant)| (b.clone(), d.clone(), h.clone());

    let sans_facture = contrat(nuitees(jours.clone()));
    assert_eq!(sans_le_brut(&sans_facture), entier("142,66 € de nuitée (2 × 71,33 €)"));
    assert!(sans_facture.3 > grandeur("300"), "la paie ne coupe plus la nuitée : {:?}", sans_facture);
    // Un jour a sa facture, l'autre non : deux limites dans la paie, une seule phrase au contrat.
    let une_facture = contrat(nuitees(json!([{"jour": "2027-01-20", "facture": "71.33"}, "2027-01-21"])));
    assert_eq!(sans_le_brut(&une_facture), entier("142,66 € de nuitée (2 × 71,33 €)"));
    // Deux lignes de repas des memes jours, une seule au-dela de sa limite : leur total.
    let repas = |taux: u32, cases: Value| json!({"rubrique": "repas", "quantite": {"unites": 2}, "taux": taux, "dates": jours, "cases": cases});
    let deux_repas = contrat(json!([repas(20, json!(["restaurant"])), repas(30, json!(["restaurant"]))]));
    assert_eq!(sans_le_brut(&deux_repas), entier("100,00 € de repas"));
    // Toutes deux au-dela, la premiere d'un seul des jours de l'autre : rien n'en reste dans le brut.
    let un_jour = json!({"rubrique": "repas", "quantite": {"unites": 1}, "taux": 30, "dates": ["2027-01-20"], "cases": ["restaurant"]});
    let inegaux = contrat(json!([un_jour, repas(30, json!(["restaurant"]))]));
    assert_eq!(sans_le_brut(&inegaux), entier("90,00 € de repas"));

    // LE CONTRAT SIGNE EN NOVEMBRE, tel qu'une version d'avant notait son brut, imprime (sans empreinte) : son fichier
    // perdu se refait, et l'avenant cite le brut signe.
    let journal = c.join("journal/depots.jsonl");
    let ecrit = std::fs::read_to_string(&journal).unwrap();
    let mut change = false;
    let d_avant: Vec<String> = ecrit
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).unwrap();
            for x in v.pointer_mut("/ligne/detail/contrats").and_then(Value::as_array_mut).into_iter().flatten().filter(|x| x["clauses"]["remuneration.brut"] == "300,00") {
                x["clauses"]["remuneration.brut"] = json!("314,90");
                x.as_object_mut().unwrap().remove("empreinte");
                change = true;
            }
            v.to_string()
        })
        .collect();
    assert!(change, "le contrat de novembre n'est pas au journal");
    std::fs::write(&journal, d_avant.join("\n") + "\n").unwrap();
    let nom = "Contrat_FULLER_FU1.26.01_Novembre2026.pdf";
    let parti = c.join("sorties/2026-11/envoi").join(nom);
    std::fs::remove_file(&parti).unwrap();
    reussi(&route(&c, "piece-partie", json!({"mois": "2026-11", "fichier": nom}), jour));
    assert!(parti.exists(), "le contrat parti ne se refait pas");
    let mut lignes = crate::outils::saisie(&c, le_mois("2026-11"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").expect("sa carte")["lignes"].clone();
    lignes[0]["taux"] = json!(170);
    let id = socle::ecriture::en_valeur(&adresse(&c, le_mois("2026-11"), "FULLER", None));
    reussi(&crate::outils::modifier(&c, "2026-11", &id, &json!({ "lignes": lignes }), true, None, jour));
    let avenant = reussi(&route(&c, "avenant-apercu", json!({"salarie": "FULLER", "debut": "2026-11-20", "numero": "FU1.26.01", "mois": "2026-11"}), jour)).to_string();
    assert!(avenant.contains("314,90") && avenant.contains("340,00"), "l'avenant ne cite pas le brut signé : {}", avenant);
}
