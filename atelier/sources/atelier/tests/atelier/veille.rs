//! UN TEXTE CITE SONNE S'IL CHANGE (Léandre, 26/12/2026 : « Un calcul doit toujours être sourcé pour pouvoir périmer ») :
//! aucun ne se cite sans qu'on sache comment il se surveille, et une phrase qui n'y est plus nomme la valeur qu'elle fonde.

use std::path::Path;

use atelier::veille::{sans_suivi, textes_cites, verifier, Suivi};
use socle::date::Jour;
use socle::refus;

use crate::outils::code_livre;

fn depot() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn jour(t: &str) -> Jour {
    socle::forme::lire_texte(&format!("\"{}\"", t), "le jour").unwrap()
}

#[test]
fn chaque_texte_cite_est_suivi() {
    let sans = sans_suivi(&depot(), &atelier::sources::manifeste(&code_livre()).unwrap()).unwrap();
    assert!(sans.is_empty(), "sources.json, `textes_cites` :\n{}", sans.join("\n"));
}

/// Un texte entier que la page des droits ouvre est un de ceux qui se relisent, a la meme adresse.
#[test]
fn un_texte_a_lire_est_un_texte_relu() {
    let manifeste = atelier::sources::manifeste(&code_livre()).unwrap();
    let livre = std::fs::read_to_string(depot().join("logiciel/donnees/allocation-intermittents.json")).unwrap();
    let adresses: Vec<String> = atelier::releve::codes::valeurs(&livre, "allocation").unwrap().into_iter().filter(|(p, _)| p.starts_with("/textes/") && p.ends_with("/adresse")).map(|(_, a)| a).collect();
    assert!(!adresses.is_empty());
    for a in adresses {
        assert!(manifeste.textes_cites.0.iter().any(|(_, s)| matches!(s, Suivi::Relu { a: lu, .. } if lu.to_string() == a)), "{} n'est pas relu", a);
    }
}

/// Un lien de la page des questions ouvre un texte que le logiciel cite, a l'adresse ou il se surveille.
#[test]
fn un_lien_de_la_page_des_questions_ouvre_un_texte_cite() {
    let lire = |f: &str| std::fs::read_to_string(depot().join(f)).unwrap();
    let connus = ["logiciel/donnees/sources.json", "logiciel/donnees/conseils.json", "atelier/site/questions/textes.json", "atelier/reference/sources/dfs/arrete-2025-frais-professionnels/legifrance-arrete-frais-professionnels-20250904-20261130.txt"].map(lire).concat();
    let page = lire("atelier/site/questions/index.html");
    let liens: Vec<&str> = page.split("<p class=\"textes\">").skip(1).filter_map(|p| p.split("</p>").next()).flat_map(|p| p.split("href=\"").skip(1)).filter_map(|l| l.split('"').next()).collect();
    assert!(!liens.is_empty());
    for l in liens {
        let cherche = l.strip_prefix("https://www.legifrance.gouv.fr/codes/article_lc/").into_iter().chain([l]).next().unwrap();
        assert!(connus.contains(cherche), "{} n'est pas l'adresse d'un texte cité", l);
    }
}

#[test]
fn un_texte_qui_change_nomme_ses_valeurs() {
    let manifeste = atelier::sources::manifeste(&code_livre()).unwrap();
    // En ligne, chaque telechargement est notre copie, et la page d'un texte relu porte ce qu'on en cite, sauf une phrase.
    let cites = textes_cites(&depot()).unwrap();
    let relus: Vec<(String, String)> = manifeste.textes_cites.0.iter().filter_map(|(f, s)| match s { Suivi::Relu { a, .. } => Some((f.clone(), a.to_string())), _ => None }).collect();
    let page = |sauf: &str, f: &str| cites[f].iter().filter_map(|c| c.phrase.as_ref()).filter(|p| **p != sauf).map(|p| p.replace(' ', "&nbsp;").replace("é", "&eacute;")).collect::<Vec<_>>().join("</p><p>");
    let voir = |sauf: String, muet: String, le: &str| {
        let lire = |u: &socle::adresse::Url| {
            let sienne: Vec<String> = relus.iter().filter(|(_, a)| *a == u.to_string()).map(|(f, _)| page(&sauf, f)).collect();
            let copie = manifeste.sources.0.iter().find(|(_, s)| sienne.is_empty() && s.url.to_string() == u.to_string());
            if let Some((_, s)) = copie {
                return Ok(std::fs::read(depot().join("atelier/reference/sources").join(&s.fichier)).unwrap());
            }
            if u.to_string() == muet { Err(refus!("404")) } else { Ok(format!("<html><p>{}</p></html>", sienne.join("</p><p>")).into_bytes()) }
        };
        verifier(&depot(), &manifeste, &jour(le), &lire).map_err(|e| e.phrase)
    };
    let (fichier, adresse) = relus.iter().find(|(f, _)| f.contains("unedic-annexe10")).unwrap();
    let phrase = &cites[fichier][0];
    let rien = String::new;
    voir(rien(), rien(), "2026-12-26").unwrap();
    let dit = voir(phrase.phrase.clone().unwrap(), rien(), "2026-12-26").unwrap_err();
    assert!(dit.contains(&phrase.ou) && dit.contains("1 à revoir"), "{}", dit);
    let dit = voir(rien(), adresse.clone(), "2026-12-26").unwrap_err();
    assert!(dit.contains(&phrase.ou) && dit.contains("404"), "{}", dit);
    // Un texte qui ne se relit qu'a la main sonne le jour venu.
    assert!(voir(rien(), rien(), "2027-01-10").unwrap_err().contains("à relire à la main depuis le 10/01/2027"));
}
