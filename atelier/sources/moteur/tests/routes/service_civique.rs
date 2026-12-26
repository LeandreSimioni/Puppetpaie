//! UN SERVICE CIVIQUE DE LA FICHE EMPLOYEUR a son virement du mois (guide des organismes de l'Agence du Service Civique,
//! § 4.3 : la prestation de subsistance, « à terme échu ») et sa ligne, dans une partie à part, au registre du personnel
//! (C. trav. L. 1221-13). Il s'ecrit sans date d'effet : chaque ligne dit la sienne.

use serde_json::json;

use crate::outils::{dossier_de_test, reussi, route};

#[test]
fn un_service_civique_a_son_virement_et_sa_ligne_au_registre() {
    let d = dossier_de_test("service_civique", "virement_et_registre");
    let (_, c) = crate::outils::rejeu::rejouer_dossier(&crate::outils::rejeu::scenario("faisceaux-sans-civilite"), &d);
    let volontaire = |fin: &str| json!([{"prenom": "Zélie", "nom": "Marchand", "debut": "2026-02-01", "fin": fin, "iban": "FR7630001007941234567890185"}]);
    for fin in ["2026-07-31", "2026-08-31"] {
        let r = route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "changements": [{"case": "services_civiques", "valeur": volontaire(fin)}]}), "2026-03-02");
        let dit = reussi(&r).to_string();
        assert!(!dit.contains("à partir de"), "{}", dit);
    }
    let etat = |etat: &str| {
        let r = route(&c, "exporter-apercu", json!({"etat": etat, "periode": "2026-02", "format": "pdf"}), "2026-03-02");
        reussi(&r).to_string()
    };
    let virements = etat("etat-des-virements");
    assert!(["MARCHAND Zélie", "Service civique", "114,85", "28/02/2026"].iter().all(|x| virements.contains(x)), "{}", virements);
    let registre = etat("registre-du-personnel");
    assert!(["Volontaires en service civique", "Marchand", "31/08/2026"].iter().all(|x| registre.contains(x)), "{}", registre);
}
