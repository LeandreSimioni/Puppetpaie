//! L'ACTIVITE PARTIELLE D'UN PERMANENT, DE L'ABSENCE A LA DSN (C. trav. R5122-18, `atelier/reference/sources/
//! code-du-travail/xml/R5122-18.xml`), et l'avis qu'un contrat d'usage en recoit.

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{adresse, dossier_de_test, grandeur, individu, ligne_de_paie, nombre, paie_ecrite, paires, reussi, route, sous, valider};
use socle::grandeurs::Montant;

/// Les Faisceaux paient SVOBODA, en CDI, 3 000 € pour 151,67 h ; l'etablissement ferme du lundi 14 au vendredi 18 decembre
/// 2026 : 35 heures chomees. L'heure : 3 000 / 151,67 = 19,78 €, dont 60 % font 11,87 € (au-dessus du minimum de 9,90 €) ;
/// 35 x 11,87 = 415,45 €. Sa CSG se calcule sur 98,25 % : 408,18 € ; 3,8 % deductibles, 15,51 € ; 2,9 % avec la CRDS, 11,84 €.
/// La DSN porte la suspension 602 (bloc 65), la remuneration 019 avec ses 35 heures, la CSG de l'indemnite a 6,20 % sous la base
/// 04, et le CTP 060 du bordereau. Un horaire reduit de 10 heures n'indemnise que ces heures.
#[test]
fn une_semaine_d_activite_partielle_de_l_absence_a_la_dsn() {
    let d = dossier_de_test("activite_partielle", "semaine");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let contact = json!({"civilite": "01", "nom_prenom_affichage": "Appia Adolphe", "tel": "0100000052", "email": "direction@les-faisceaux.invalid"});
    let fiche = json!({"nom": "entreprise", "confirme": true, "changements": [
        {"case": "declarant_dsn", "valeur": contact},
        {"case": "taxe_sur_les_salaires", "valeur": {"tva": "assujettie", "part_tva": 100}}
    ]});
    let jour = "2026-12-28";
    reussi(&route(&c, "enregistrer-fiche", fiche, "2026-12-01"));
    let cdi = json!({"salarie": "SVOBODA", "nature": "cdi", "debut": "2026-01-01", "salaire_mensuel": 3000, "quotite_contrat": nombre("151.67")});
    let id = json!(adresse(&c, crate::outils::le_mois("2026-12"), "SVOBODA", None));
    reussi(&valider(&c, "2026-12", Some(&id), &cdi, "2026-12-01"));

    reussi(&route(&c, "suspension-enregistrer", json!({"salarie": "SVOBODA", "debut": "2026-12-14", "fin": "2026-12-18", "motif": "602"}), jour));
    reussi(&route(&c, "mois", json!({"mois": "2026-12"}), jour));
    let paie = paie_ecrite(&c, "2026-12", "SVOBODA", None)["paie"].clone();
    let montant = |v: &Value| grandeur::<Montant>(v.as_str().unwrap_or_else(|| panic!("un montant : {}", v)));
    let cotisation = |id: &str| paie["lignes"].as_array().unwrap().iter().find(|l| l["id"] == id).map(|l| montant(&l["montant_sal"]));
    let indemnite = ligne_de_paie(&paie, "activite_partielle").unwrap_or_else(|| panic!("l'indemnite : {}", paie));
    assert_eq!(montant(&indemnite["montant"]), grandeur("415.45"), "{}", indemnite);
    assert_eq!(cotisation("csg_ded_remplacement"), Some(grandeur("15.51")), "{}", paie["lignes"]);
    assert_eq!(cotisation("csg_crds_nd_remplacement"), Some(grandeur("11.84")), "{}", paie["lignes"]);

    // « Voir le bulletin » s'ouvre (un bug qui a echappe : la ligne de l'indemnite le fermait), et son « i » porte le texte du calcul.
    let bulletin = reussi(&route(&c, "apercu-du-bulletin", json!({"mois": "2026-12", "salarie": "SVOBODA"}), jour)).to_string();
    assert!(bulletin.contains("415,45") && bulletin.contains("LEGIARTI000046824694"), "{}", bulletin);

    let r = route(&c, "depot-apercu", json!({"mois": "2026-12"}), jour);
    let dsn = std::fs::read_to_string(reussi(&r)["fichier"].as_str().unwrap()).unwrap();
    let svoboda = individu(&dsn, "SVOBODA");
    assert_eq!(sous(&svoboda, "S21.G00.65.001", "602", "S21.G00.65.002"), vec!["14122026"], "{:?}", svoboda);
    assert_eq!(sous(&svoboda, "S21.G00.51.011", "019", "S21.G00.51.012"), vec!["35.00"], "{:?}", svoboda);
    assert_eq!(sous(&svoboda, "S21.G00.51.011", "019", "S21.G00.51.013"), vec!["415.45"], "{:?}", svoboda);
    assert!(sous(&svoboda, "S21.G00.81.001", "072", "S21.G00.81.003").contains(&"408.18".to_string()), "{:?}", svoboda);
    assert_eq!(sous(&paires(&dsn), "S21.G00.23.001", "060", "S21.G00.23.004"), vec!["408.00"], "{}", dsn);

    reussi(&route(&c, "suspension-modifier", json!({"salarie": "SVOBODA", "debut": "2026-12-14", "heures": 10}), jour));
    reussi(&route(&c, "mois", json!({"mois": "2026-12"}), jour));
    let paie = paie_ecrite(&c, "2026-12", "SVOBODA", None)["paie"].clone();
    assert_eq!(montant(&ligne_de_paie(&paie, "activite_partielle").expect("l'indemnite")["montant"]), grandeur("118.70"), "{}", paie);
}
