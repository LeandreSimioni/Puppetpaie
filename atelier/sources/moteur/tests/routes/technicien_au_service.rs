//! LE SERVICE EST L'UNITE DE PAIE DES ARTISTES : les conventions payent au service les repetitions des artistes
//! (1285, art. X.3.2 C et X.3.3, `atelier/reference/sources/kali-1285-x3-remuneration-artistes-20260929.md`) ; un
//! technicien s'y paie a l'heure (1285, titre VI, `atelier/reference/sources/kali-1285-titre-vi-duree-du-travail-20261102.md` ;
//! 3252, ses grilles de techniciens a l'heure, au jour ou au mois, `logiciel/donnees/minima-conventionnels.json`). Un
//! engagement neuf qui paie un technicien au service se valide, et sa carte le dit avec son texte.

use serde_json::{json, Value};

use crate::outils::rejeu::rejouer;
use crate::outils::{nombre, reussi, route, saisir, valider};

#[test]
fn un_technicien_paye_au_service_se_dit() {
    let d = crate::outils::dossier_de_test("technicien_au_service", "craig");
    // Les Faisceaux le 20/02/2026 : CRAIG est technicien.
    let (_, c) = rejouer("faisceaux-sans-civilite", &d);
    let carte_de = |ligne: Value| json!({"salarie": "CRAIG", "nature": "cddu_spectacle", "spectacle": "nuits-d-ete", "lignes": [ligne]});
    let repetition = json!({"rubrique": "repetition", "quantite": {"services": 2}, "taux": nombre("70.0"), "heures": 4, "lieu": null, "dates": ["2026-03-10"], "planning": []});
    let heures = json!({"rubrique": "heure", "quantite": {"heures": 8}, "taux": nombre("17.5"), "lieu": null, "dates": ["2026-03-10"], "planning": []});
    let id = reussi(&saisir(&c, "2026-03", None, &carte_de(repetition), "2026-02-25"))["engagement"].clone();
    let dits = crate::outils::paie_calculee(&c, "2026-03", "CRAIG", "2026-02-25")["avertissements"].to_string();
    assert!(dits.contains("un technicien au service") && dits.contains("payez-le en heures"), "{}", dits);
    reussi(&route(&c, "valider-engagement", json!({"mois": "2026-03", "engagement": id}), "2026-02-25"));
    reussi(&route(&c, "modifier-engagement", json!({"mois": "2026-03", "engagement": id, "confirme": true}), "2026-02-25"));
    reussi(&valider(&c, "2026-03", Some(&id), &carte_de(heures), "2026-02-25"));
    // UN ARTISTE CADRE AU CACHET SE PAIE (la cle apec_t2_journaliere manquait au calcul) : le metteur
    // en scene, cadre (3090, art. 6.3), paie l'Apec au-dela de la T1 journaliere, une base de tout le contrat.
    let mes = json!({"salarie": "CRAIG", "nature": "cddu_spectacle", "spectacle": "nuits-d-ete", "metier": "MET040",
        "lignes": [{"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": nombre("400.0"), "lieu": null, "dates": ["2026-04-10", "2026-04-11"], "planning": []}]});
    reussi(&valider(&c, "2026-04", None, &mes, "2026-02-25"));
}
