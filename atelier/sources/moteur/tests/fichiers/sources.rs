//! CE QUE LES MINIMUMS CONVENTIONNELS DESIGNENT DANS LES AUTRES FICHIERS, et les tarifs du bareme. Que chaque source soit un texte depose, et que sa citation s'y lise, c'est la
//! fabrication du programme qui l'exige (`moteur/fabrication/sources.rs`).

use crate::outils::code_livre;

use droit::source::Fondement;
use serde_json::Value;

fn lu(nom: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(code_livre().join(nom)).unwrap()).unwrap()
}

/// CE QUE LA CONVENTION RELEVE POUR UN METIER DESIGNE CE QUE LES AUTRES FICHIERS PORTENT : chaque metier releve (`metiers` d'une
/// convention) est un metier du catalogue, chaque classement du catalogue une cle de la grille par classement de sa
/// convention, chaque rubrique une rubrique livree ; une rubrique relevee sans minimums qui a un tarif l'a dans un bareme, une
/// autre (`engagement::a_un_tarif_conventionnel`) porte la regle qui dit comment la convention la paie. Chaque tarif du
/// bareme (`tarifs_conventionnels`), dans chaque bareme livre et a chacune de ses dates, est dans un passage de sa source.
#[test]
fn ce_qui_est_releve_pour_un_metier_designe_ce_que_les_autres_fichiers_portent() {
    let (minima, emplois, rubriques) = (lu("minima-conventionnels.json"), lu("emplois-base.json"), lu("rubriques-base.json"));
    // Chaque valeur datee des conventions du bareme livre, du plus ancien au plus recent, sous le jour ou elle commence.
    let livre = lu("bareme.json");
    let baremes: Vec<(String, Value)> = livre["par_convention"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (match d.get("depuis") { Some(jour) => jour, None => &livre["debut"] }.to_string(), serde_json::json!({ "par_convention": d["valeur"] })))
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
            vus += 1;
            if !r["minima"].as_array().unwrap().is_empty() {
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
