//! LE PASSAGE DE LA NORME DSN 2026 A LA NORME 2027.

use serde_json::json;

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{adresse, dossier_de_test, individu, le_jour, le_mois, nombre, reussi, route, valeur, valider};

/// UNE COMPAGNIE A 39 HEURES PASSE LE 1er JANVIER 2027 SANS RIEN CHANGER AU CONTRAT (un bug qui a echappe : la DSN de janvier
/// refusait, faute de date a un changement qui n'en est pas un). La norme 2027 retire les heures supplementaires structurelles
/// de la quotite de reference (S21.G00.40.012, `norme-dsn-base.json`, `regles`) : decembre declare 169 h, janvier 151,67 h, sans
/// bloc « Changements Contrat » (41.022).
#[test]
fn une_compagnie_a_39_heures_passe_en_norme_2027() {
    let d = dossier_de_test("norme_2027", "trente_neuf_heures");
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
    reussi(&route(&c, "enregistrer-fiche", fiche, "2026-12-01"));
    let cdi = json!({"salarie": "SVOBODA", "nature": "cdi", "debut": "2026-01-01", "salaire_mensuel": 3400, "quotite_contrat": nombre("169"), "quotite_reference": nombre("169")});
    let id = json!(adresse(&c, le_mois("2026-12"), "SVOBODA", None));
    reussi(&valider(&c, "2026-12", Some(&id), &cdi, "2026-12-01"));
    reussi(&route(&c, "horloge-rattraper", json!({}), "2027-01-31"));

    let dsn = |mois: &str| {
        let r = route(&c, "depot-apercu", json!({"mois": mois}), "2027-01-31");
        individu(&std::fs::read_to_string(reussi(&r)["fichier"].as_str().unwrap()).unwrap(), "SVOBODA")
    };
    let (decembre, janvier) = (dsn("2026-12"), dsn("2027-01"));
    assert_eq!(valeur(&decembre, "S21.G00.40.012").as_deref(), Some("169.00"), "{:?}", decembre);
    assert_eq!(valeur(&janvier, "S21.G00.40.012").as_deref(), Some("151.67"), "{:?}", janvier);
    assert_eq!(valeur(&janvier, "S21.G00.41.022"), None, "{:?}", janvier);
}

/// UN SIGNALEMENT DE JANVIER 2027 PART EN NORME 2026 : la norme 2027 n'ouvre qu'au cours du mois, et la norme 2026 se depose
/// jusqu'au 31 (`atelier/reference/sources/net-entreprises-actualites/LISEZ-MOI.md`, le schema du 08/10/2026).
#[test]
fn un_signalement_de_janvier_part_en_norme_2026() {
    let version = |j: &str| declarations::norme::du_signalement(&le_jour(j)).unwrap().version.to_string();
    assert_eq!((version("2027-01-04"), version("2027-01-31"), version("2027-02-01")), ("P26V01".to_string(), "P26V01".to_string(), "P27V01".to_string()));
}
