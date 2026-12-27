//! LES MONTANTS DES MINIMUMS CONVENTIONNELS ET LEURS PASSAGES : ce que la convention releve pour un metier, et ce que dit une
//! regle, se lisent dans l'article cite. Que chaque source soit un texte depose, et que sa citation s'y lise, c'est la
//! fabrication du programme qui l'exige (`moteur/fabrication/sources.rs`).

use crate::outils::code_livre;

use droit::fiche::Idcc;
use droit::source::Fondement;
use droit::texte_de_convention::TexteDeLaConvention;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

fn depot() -> PathBuf {
    code_livre().join("../..")
}

fn lu(nom: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(code_livre().join(nom)).unwrap()).unwrap()
}

/// LE TEXTE D'UN ARTICLE DE CONVENTION TEL QUE LA PAGE LE MONTRE, ses lignes, ses rangees et sa note jointes d'un blanc
/// (`droit::texte_de_convention::a_plat`), dans le texte que le logiciel envoie (`mur::texte_servi`, sous
/// `conventions/` du depot) ; aucun si la convention n'est pas servie ou ne porte pas l'article.
fn article_de_convention(lus: &mut HashMap<Idcc, Option<TexteDeLaConvention>>, idcc: &Idcc, article: &droit::dila::Kaliarti) -> Option<String> {
    let texte = lus.entry(idcc.clone()).or_insert_with(|| mur::texte_servi(&depot().join(droit::texte_de_convention::DOSSIER_DU_DEPOT), idcc).unwrap());
    let a = texte.as_ref()?.article(article)?;
    Some(format!("{} {}", droit::texte_de_convention::a_plat(&a.blocs), droit::texte_de_convention::a_plat(&a.nota)))
}

/// CE QUE LA CONVENTION RELEVE POUR UN METIER SE LIT DANS SON TEXTE : chaque minimum que l'aide d'une ligne de paie peut
/// rendre (`metiers` d'une convention, `droit::minima::MetierDansLaConvention`, et chaque grille par classement d'une
/// partie, `droit::minima::Annexe::par_classement`) est dans le passage qu'elle surligne, avec
/// son article (`Fondement::passages_du_montant`), le montant qu'il reprend de la repetition d'une annexe
/// comme celui qu'il ecrit (`droit::minima::Convention::montant_du`), chaque valeur du tarif du bareme qu'il reprend
/// (`droit::minima::TarifRepris`), et l'abattement ou la part qu'il applique a une reprise. Le tarif d'une rubrique sans minimums (le repas, la
/// nuitee, une prime d'un montant fixe) vit au bareme (`tarifs_conventionnels` de la couche de la convention) : chaque
/// tarif, dans chaque bareme livre et a chacune de ses dates, est dans un passage de la source des tarifs, la ou l'aide
/// le cite (`engagement::tarif_et_passages`) ; une rubrique relevee sans minimums qui a un tarif l'a dans un bareme, une
/// autre (`engagement::a_un_tarif_conventionnel`) porte la regle qui dit comment la convention la paie. Chaque rubrique est une rubrique
/// livree, chaque metier un metier du catalogue. Un avenant qui change un montant sans son passage ne passe pas.
#[test]
fn chaque_minimum_releve_pour_un_metier_est_dans_son_passage() {
    let (minima, emplois, rubriques) = (lu("minima-conventionnels.json"), lu("emplois-base.json"), lu("rubriques-base.json"));
    // Chaque valeur datee des conventions du bareme livre, du plus ancien au plus recent, sous le jour ou elle commence.
    let livre = lu("bareme.json");
    let baremes: Vec<(String, Value)> = livre["par_convention"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["depuis"].as_str().unwrap().to_string(), serde_json::json!({ "par_convention": d["valeur"] })))
        .collect();
    let mut fautes = Vec::new();
    let mut vus = 0;
    for (idcc, c) in minima["conventions"].as_object().unwrap() {
        // Les rubriques que releve chaque metier, et chaque grille par classement d'une partie
        // (`droit::minima::Annexe::par_classement`), dont le releve d'un metier de ce classement est fait.
        let mut relevees: Vec<(String, &Value)> = Vec::new();
        for m in c["metiers"].as_array().into_iter().flatten() {
            for code in m["metiers"].as_array().unwrap() {
                if !emplois["emplois"][code.as_str().unwrap()].is_object() {
                    fautes.push(format!("conventions.{}.metiers : {} n'est pas un metier du catalogue", idcc, code));
                }
            }
            for a in m["annexes"].as_array().unwrap() {
                relevees.extend(a["rubriques"].as_array().unwrap().iter().map(|r| (format!("conventions.{}.metiers {:?}, annexe {}", idcc, m["metiers"], a["annexe"]), r)));
            }
        }
        let mut classements: Vec<&String> = Vec::new();
        for (partie, a) in c["annexes"].as_object().into_iter().flatten() {
            for (classement, g) in a["par_classement"].as_object().into_iter().flatten() {
                classements.push(classement);
                relevees.extend(g["rubriques"].as_array().unwrap().iter().map(|r| (format!("conventions.{}.annexes.{}.par_classement.{}", idcc, partie, classement), r)));
            }
        }
        // Chaque grille par niveau (`techniciens` des clauses communes ou d'une annexe), dont le releve d'un technicien
        // de ce niveau est fait.
        let par_niveau = std::iter::once(("clauses_communes".to_string(), &c["clauses_communes"])).chain(c["annexes"].as_object().into_iter().flatten().map(|(p, a)| (format!("annexes.{}", p), a)));
        for (partie, a) in par_niveau {
            for (niveau, g) in a["techniciens"].as_object().into_iter().flatten().filter(|(_, g)| g["rubriques"].is_array()) {
                relevees.extend(g["rubriques"].as_array().unwrap().iter().map(|r| (format!("conventions.{}.{}.techniciens.{}", idcc, partie, niveau), r)));
            }
        }
        // Le classement d'un metier au catalogue dans une convention dont une partie a une grille par classement
        // (`droit::emplois::Metier::cle_par_classement`) est une cle de cette grille : une faute de frappe lui
        // enleverait sa comparaison sans un mot.
        if !classements.is_empty() {
            for (code, e) in emplois["emplois"].as_object().unwrap() {
                if let Some(classement) = e["classement"][idcc.as_str()].as_str() {
                    if !classements.iter().any(|k| k.as_str() == classement) {
                        fautes.push(format!("emplois-base.json, {} : le classement {} n'est la cle d'aucune grille par classement de la {}", code, classement, idcc));
                    }
                }
            }
        }
        for (lieu, r) in relevees {
            let rubrique = r["rubrique"].as_str().unwrap();
            let ou = format!("{}, {}", lieu, rubrique);
            if !rubriques["rubriques"][rubrique].is_object() {
                fautes.push(format!("{} : pas une rubrique livree", ou));
            }
            let minima_releves = r["minima"].as_array().unwrap();
            for x in minima_releves {
                vus += 1;
                // Un minimum que le texte nomme sans montant qui se lise : son passage, avec son article, le
                // montre (`droit::minima::MinimumDeLAnnexe::montant`), et sa note dit pourquoi le texte ne le
                // chiffre pas (une case vide, un nombre abime ; `MinimumDeLAnnexe::note`).
                if x["montant"].is_null() {
                    if !socle::forme::lire::<Fondement>(&x["source"], "une source").is_ok_and(|f| f.sources().into_iter().any(|s| s.article_dit().is_some())) {
                        fautes.push(format!("{} : un minimum sans montant n'a pas de passage avec son article", ou));
                    }
                    if !x["note"].as_str().is_some_and(|n| !n.trim().is_empty()) {
                        fautes.push(format!("{} : le minimum sans montant {:?} n'a pas de note qui dise pourquoi le texte ne le chiffre pas", ou, x["quoi"]));
                    }
                    continue;
                }
                // Le montant ecrit, celui de la repetition de l'annexe qu'il reprend, le palier de la grille de
                // cachets qu'il reprend, qui finit ou il finit, ou le montant de l'annexe qu'il reprend : dans la
                // convention et dans chacun de ses accords de salaires, ou un montant repris se date
                // (`droit::minima::grille_au`).
                let Ok(fondement) = socle::forme::lire::<Fondement>(&x["source"], "une source") else {
                    fautes.push(format!("{} : le minimum {:?} n'a pas de source", ou, x["quoi"]));
                    continue;
                };
                // Le tarif du bareme qu'il reprend (`droit::minima::TarifRepris`) : chacune de ses valeurs, dans
                // chaque bareme livre et a chacune de ses dates, est dans un de ses passages, avec son article.
                if let Some(tarif) = x["montant"].get("tarif").and_then(Value::as_str) {
                    let mut valeurs = 0;
                    for (an, b) in &baremes {
                        let datees = &b["par_convention"][idcc]["bareme"]["tarifs_conventionnels"][tarif];
                        let lues: Vec<&Value> = match datees {
                            Value::Array(d) => d.iter().map(|d| &d["valeur"]).filter(|v| !v.is_null()).collect(),
                            Value::Null => Vec::new(),
                            seule => vec![seule],
                        };
                        for v in lues {
                            valeurs += 1;
                            let Ok(montant) = socle::forme::lire::<socle::grandeurs::MontantUnitaire>(v, "un montant") else {
                                fautes.push(format!("{} : le tarif {} du barème {} n'est pas un montant ({})", ou, tarif, an, v));
                                continue;
                            };
                            if fondement.passages_du_montant(montant).is_empty() {
                                fautes.push(format!("{} : aucun passage, avec son article, ne porte {} (tarif {}, barème {})", ou, socle::texte::chiffres_en_euros(montant), tarif, an));
                            }
                        }
                    }
                    if valeurs == 0 {
                        fautes.push(format!("{} : le tarif {} qu'il reprend n'est dans aucun barème livré", ou, tarif));
                    }
                    continue;
                }
                let grilles: Vec<&Value> = std::iter::once(c).chain(c["accords"].as_array().into_iter().flatten()).collect();
                let repris = x["montant"].is_object();
                // Une ligne de grille reprise n'est que dans les grilles qui la portent (`droit::minima::MinimumDeLAnnexe::peut_valoir`) :
                // au moins une.
                let d_une_ligne = x["montant"].get("ligne").is_some();
                let mut portee = false;
                for g in grilles.iter().take(if repris { grilles.len() } else { 1 }) {
                    let valeur = match &x["montant"] {
                        Value::Object(o) if o.contains_key("cachets") => {
                            let paliers = &g["annexes"][o["annexe"].as_str().unwrap_or("")]["cachets"][o["cachets"].as_str().unwrap_or("")]["paliers"];
                            paliers.as_array().into_iter().flatten().find(|p| p["jusqu_a"] == x["jusqu_a"]).map(|p| &p["montant"]).unwrap_or(&Value::Null)
                        }
                        // Le mensuel repris, celui que le passage porte, meme quand le minimum le ramene a l'heure
                        // (`a_l_heure`).
                        // La ligne de la grille reprise (`droit::minima::LigneReprise`), mensuelle meme ramenee a l'heure.
                        Value::Object(o) if o.contains_key("ligne") => {
                            let grille = g["grilles"].as_array().into_iter().flatten().find(|x| x["nom"] == o["grille"]);
                            grille.map(|x| &x["valeurs"][o["ligne"].as_str().unwrap_or("")]).unwrap_or(&Value::Null)
                        }
                        Value::Object(o) if o.contains_key("montants") => {
                            let partie = o["annexe"].as_str().unwrap_or("");
                            let montants = if partie == "clauses_communes" { &g[partie]["montants"] } else { &g["annexes"][partie]["montants"] };
                            let nomme = &montants[o["montants"].as_str().unwrap_or("")];
                            // Un nombre abime dans le texte de cette grille : sa note le dit (`droit::minima::MontantDeLAnnexe`).
                            if nomme["montant"].is_null() && nomme["note"].as_str().is_some_and(|n| !n.trim().is_empty()) {
                                continue;
                            }
                            &nomme["montant"]
                        }
                        Value::Object(o) => &g["annexes"][o["annexe"].as_str().unwrap_or("")]["repetition"][o["repetition"].as_str().unwrap_or("")],
                        ecrit => ecrit,
                    };
                    if d_une_ligne && valeur.is_null() {
                        continue;
                    }
                    portee = true;
                    let Ok(montant) = socle::forme::lire::<socle::grandeurs::MontantUnitaire>(valeur, "un montant") else {
                        fautes.push(format!("{} : le montant manque ({})", ou, x["montant"]));
                        continue;
                    };
                    let ecrit = socle::texte::chiffres_en_euros(montant);
                    if fondement.passages_du_montant(montant).is_empty() {
                        fautes.push(format!("{} : aucun passage, avec son article, ne porte {} ({:?})", ou, ecrit, g["texte"]));
                    }
                }
                if d_une_ligne && !portee {
                    fautes.push(format!("{} : la ligne qu'il reprend n'est dans aucune grille ({})", ou, x["montant"]));
                }
                // L'abattement qu'il applique au montant repris : dans un passage, avec son article.
                if let Some(a) = x["montant"].get("abattement") {
                    let dit = format!("abattement de {} %", a);
                    if !fondement.sources().into_iter().any(|s| s.article_dit().is_some() && s.citation.replace(['\u{a0}', '\u{202f}'], " ").contains(&dit)) {
                        fautes.push(format!("{} : aucun passage, avec son article, ne porte « {} »", ou, dit));
                    }
                }
                // La part du cachet repris qu'il dit (« 75 % du cachet de base ») : dans un passage, avec son
                // article.
                if let Some(p) = x["montant"].get("part") {
                    let dit = format!("{} % du", p);
                    if !fondement.sources().into_iter().any(|s| s.article_dit().is_some() && s.citation.replace(['\u{a0}', '\u{202f}'], " ").contains(&dit)) {
                        fautes.push(format!("{} : aucun passage, avec son article, ne porte « {} »", ou, dit));
                    }
                }
            }
            if !minima_releves.is_empty() {
                continue;
            }
            // Une rubrique sans minimums : le tarif de la convention, au bareme (ses passages, plus bas).
            let tarifs_vus = baremes.iter().filter(|(_, b)| !b["par_convention"][idcc]["bareme"]["tarifs_conventionnels"][rubrique].is_null()).count();
            // Le tarif d'une rubrique qui en a un est au bareme. Une autre n'a pas de minimum de la convention
            // (l'aide le dit ; son travail se compare a un plancher, `Rubrique::declaree_en`) : une
            // regle porte le passage qui dit comment la convention la paie.
            // La rubrique que le releve cite est une regle, lue comme la convention la lit.
            let code: droit::catalogue::RegleDeRubrique = serde_json::from_value(serde_json::Value::String(rubrique.to_string())).unwrap();
            if engagement::a_un_tarif_conventionnel(&code) && tarifs_vus == 0 {
                fautes.push(format!("{} : son tarif de la convention n'est dans aucun barème livré", ou));
            }
            if !engagement::a_un_tarif_conventionnel(&code) && r["regles"].as_array().is_none_or(|g| g.is_empty()) {
                fautes.push(format!("{} : ni minimum, ni tarif, ni règle dont le passage dise comment la convention la paie", ou));
            }
        }
        // L'abattement qu'une partie fixe a une categorie de salaries (`droit::minima::AbattementDUneCategorie`), dans la
        // convention et dans chacun de ses accords : son passage, avec son article, le porte tel que le texte l'ecrit
        // (« – 30 % »).
        for g in std::iter::once(c).chain(c["accords"].as_array().into_iter().flatten()) {
            for (partie, a) in g["annexes"].as_object().into_iter().flatten() {
                for x in a["abattements"].as_array().into_iter().flatten() {
                    vus += 1;
                    let dit = format!("– {} %", x["taux"]);
                    let porte = socle::forme::lire::<Fondement>(&x["source"], "une source").is_ok_and(|f| f.sources().into_iter().any(|s| s.article_dit().is_some() && s.citation.replace(['\u{a0}', '\u{202f}'], " ").contains(&dit)));
                    if !porte {
                        fautes.push(format!("conventions.{}, partie {}, abattement {:?} : aucun passage, avec son article, ne porte « {} »", idcc, partie, x["quoi"], dit));
                    }
                }
            }
        }
    }
    // Chaque tarif de chaque convention, dans chaque bareme livre et a chacune de ses dates (celui d'une rubrique relevee
    // pour un metier comme celui d'une prime que les clauses generales reglent) : un passage de la source des tarifs, avec
    // son article, le porte, celui que l'aide cite (`Fondement::passages_du_montant`).
    let mut tarifs_vus = 0;
    for (an, b) in &baremes {
        for (idcc, c) in b["par_convention"].as_object().into_iter().flatten() {
            let tarifs = &c["bareme"]["tarifs_conventionnels"];
            let fondement = socle::forme::lire::<Fondement>(&tarifs["source"], "une source");
            for (rubrique, v) in tarifs.as_object().into_iter().flatten().filter(|(k, _)| !["source", "note", "quoi"].contains(&k.as_str())) {
                let ou = format!("barème {}, convention {}, tarif {}", an, idcc, rubrique);
                let valeurs: Vec<&Value> = match v {
                    Value::Array(datees) => datees.iter().map(|d| &d["valeur"]).filter(|v| !v.is_null()).collect(),
                    Value::Null => Vec::new(),
                    seule => vec![seule],
                };
                for v in valeurs {
                    tarifs_vus += 1;
                    let Ok(montant) = socle::forme::lire::<socle::grandeurs::MontantUnitaire>(v, "un montant") else {
                        fautes.push(format!("{} : le tarif n'est pas un montant ({})", ou, v));
                        continue;
                    };
                    match &fondement {
                        Ok(f) if !f.passages_du_montant(montant).is_empty() => {}
                        Ok(_) => fautes.push(format!("{} : aucune citation de la source du tarif, avec son article, ne porte {}", ou, socle::texte::chiffres_en_euros(montant))),
                        Err(e) => fautes.push(format!("{} : la source du tarif ne se lit pas ({:?})", ou, e)),
                    }
                }
            }
        }
    }
    // Ce que le test parcourt n'est jamais vide : une cle renommee le ferait reussir sans rien verifier.
    assert!(vus > 0 && tarifs_vus > 0);
    assert!(fautes.is_empty(), "{} faute(s) :\n{}", fautes.len(), fautes.join("\n"));
}

/// CHAQUE MONTANT QUE DIT UNE REGLE D'UNE CONVENTION EST DANS SON TEXTE, dans chaque grille : celui de la convention et de
/// chacun de ses accords de salaires (`droit::minima::PhraseDeRegle`), dans l'un des articles que la regle cite.
#[test]
fn chaque_montant_d_une_regle_est_dans_un_article_qu_elle_cite() {
    /// Chaque regle que `v` ecrit, ou qu'elle soit : ce qu'elle dit (`dit`), et sa source.
    fn regles(v: &Value, out: &mut Vec<(droit::minima::PhraseDeRegle, Fondement)>) {
        if v["dit"].is_string() && v["source"].is_object() {
            let lue = |cle: &str| format!("{} : {} illisible", v["dit"], cle);
            out.push((socle::forme::lire(&v["dit"], &lue("dit")).unwrap(), socle::forme::lire(&v["source"], &lue("source")).unwrap()));
        }
        match v {
            Value::Object(o) => o.values().for_each(|x| regles(x, out)),
            Value::Array(a) => a.iter().for_each(|x| regles(x, out)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    let table = droit::minima::table().unwrap();
    let ecrits: Value = serde_json::from_str(&std::fs::read_to_string(code_livre().join("minima-conventionnels.json")).unwrap()).unwrap();
    let (mut lus, mut vus, mut fautes) = (HashMap::new(), 0, Vec::new());
    for (idcc, c) in &table.conventions {
        let mut siennes = Vec::new();
        regles(&ecrits["conventions"][idcc.to_string()], &mut siennes);
        for (dit, source) in &siennes {
            for grille in std::iter::once(c).chain(c.accords.iter().flatten()) {
                for montant in dit.montants(grille).unwrap() {
                    vus += 1;
                    let ecrit = socle::texte::chiffres_en_euros(montant).replace(['\u{a0}', '\u{202f}'], " ");
                    let porte = source.sources().into_iter().filter_map(|s| s.article_de_convention()).any(|(i, a)| article_de_convention(&mut lus, i, a).is_some_and(|t| t.replace(['\u{a0}', '\u{202f}'], " ").contains(&ecrit)));
                    if !porte {
                        fautes.push(format!("{}, « {} » ({:?}) : aucun article cité ne porte {}", idcc, dit.dite(grille).unwrap(), grille.texte, ecrit));
                    }
                }
            }
        }
    }
    assert!(vus > 100, "{} montants", vus);
    assert!(fautes.is_empty(), "{}", fautes.join("\n"));
}
