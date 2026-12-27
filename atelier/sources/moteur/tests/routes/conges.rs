//! Le solde des conges d'un CDD paye au mois, calcule avant son mois.

use serde_json::json;

/// LE SOLDE D'UN CDD PAYE AU MOIS, CALCULE AVANT SON MOIS : un permanent en CDD de droit commun du 1er au 31 mars, sans
/// conges a la reprise ni caisse des Conges Spectacles (un emploi permanent, `droit::caisse_conges::personnel_du_spectacle`),
/// valide en janvier ; un geste de janvier calcule mars. L'emploi est celui du metier de sa carte, que sa fiche (un
/// technicien du spectacle) ne porte pas : le solde le prend a l'engagement (`emploi_de_la_carte`). Son indemnite
/// compensatrice (C. trav. L. 3141-28, `atelier/reference/sources/code-du-travail/articles-20261102.md`) se calcule, et
/// la pile ne deborde pas.
#[test]
fn le_solde_d_un_cdd_au_mois_valide_avant_son_mois() {
    use crate::outils::rejeu::{rejouer_dossier, scenario};
    use crate::outils::{nombre, reussi, route, valider};
    let d = crate::outils::dossier_de_test("conges", "solde_valide_avant");
    // Les Faisceaux le 05/01/2026, sans l'horloge du 20 fevrier.
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let gestes: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), gestes.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let fiche = json!({"nom": "salarie", "cle": "CRAIG", "confirme": true, "changements": [{"case": "poste_depuis", "valeur": "2026-03-01"},
        {"case": "jours_travailles", "valeur": ["lundi", "mardi", "mercredi", "jeudi", "vendredi"]}]});
    reussi(&route(&c, "enregistrer-fiche", fiche, "2026-01-20"));
    let cdd = json!({"salarie": "CRAIG", "nature": "cdd", "debut": "2026-03-01", "fin": "2026-03-31", "salaire_mensuel": 4500,
        "quotite_contrat": nombre("151.67"), "metier": "CAT-DIRECTEUR-ADMINISTRATIF-FINANCIER", "motif_recours": "02"});
    reussi(&valider(&c, "2026-03", None, &cdd, "2026-01-20"));
    let craig = crate::outils::paie_calculee(&c, "2026-03", "CRAIG", "2026-01-20");
    assert!(craig["remuneration"].as_array().unwrap().iter().any(|l| l["code"] == "indemnite_compensatrice_conges"), "son indemnite compensatrice : {}", craig);
}
