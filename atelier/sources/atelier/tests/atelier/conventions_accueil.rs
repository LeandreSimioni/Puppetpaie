//! LE TABLEAU DES CONVENTIONS QUE « PUBLIER » JOINT A LA RELEASE (`moteur-atelier conventions-accueil`), que la mise en
//! ligne pose dans l'accueil de puppetpaie.fr, porte chaque convention que rend la route `conventions-prises`, dans son
//! ordre, cochee comme elle le dit, avec sa phrase en `title` quand elle est prise.

use std::process::{Command, Stdio};

use routes::catalogue::Route;
use routes::enveloppe::{Charge, Options};
use serde_json::Value;

use crate::outils::{code_livre, dossier_de_test};

#[test]
fn le_tableau_de_l_accueil_porte_les_conventions_de_la_route() {
    let sortie = dossier_de_test("conventions_accueil", "tableau").join("conventions-accueil.html");
    let s = Command::new(env!("CARGO_BIN_EXE_moteur-atelier"))
        .arg("conventions-accueil")
        .arg(&sortie)
        .env("PUPPETPAIE_CODE", code_livre())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(s.status.success(), "conventions-accueil : {}", String::from_utf8_lossy(&s.stderr));
    let bloc = std::fs::read_to_string(&sortie).unwrap();

    let rendu: Value = routes::dans_la_fenetre(&Options::sans_compagnie(), Route::ConventionsPrises, &Charge::vide())
        .lire()
        .unwrap_or_else(|r| panic!("conventions-prises : {}", r.phrase));
    let conventions = rendu["conventions"].as_array().unwrap();
    let lignes: Vec<&str> = bloc.lines().filter(|l| l.trim_start().starts_with("<li")).collect();
    assert_eq!(lignes.len(), conventions.len(), "le tableau n'a pas une ligne par convention de la route :\n{}", bloc);
    for (ligne, c) in lignes.iter().zip(conventions) {
        let idcc = c["idcc"].as_str().unwrap();
        assert!(ligne.contains(&format!("<span class=\"idcc\">{}</span>", idcc)), "{} n'est pas à sa place :\n{}", idcc, bloc);
        assert!(ligne.contains(c["nom"].as_str().unwrap()), "{} n'a pas son nom :\n{}", idcc, ligne);
        let prise = c["prise"].as_bool().unwrap();
        assert_eq!(ligne.contains("class=\"prise\"") && ligne.contains('☑'), prise, "{} n'est pas cochée comme la route le dit :\n{}", idcc, ligne);
        match c.get("phrase").and_then(Value::as_str) {
            Some(p) => assert!(ligne.contains(&format!("<span class=\"jour\">{}</span>", p)), "{} n'a pas sa phrase :\n{}", idcc, ligne),
            None => assert!(!ligne.contains("class=\"jour\""), "{} a une phrase que la route ne dit pas :\n{}", idcc, ligne),
        }
    }
    assert!(bloc.contains(&format!("<h2 id=\"t-conventions\">{}</h2>", rendu["titre"].as_str().unwrap())), "le titre :\n{}", bloc);
    assert!(bloc.contains("<p class=\"textes-de-loi\">Textes de loi (codes du travail, de la sécurité sociale, des impôts) : mis à jour le "), "le jour des codes :\n{}", bloc);
}
