//! Les jours ouvrables de `conges` contre `conges.json`, selon les feries chomes. `PUPPETPAIE_REECRIRE_ORACLES=1` reecrit l'oracle.
//! Le solde des conges d'un CDD paye au mois, calcule avant son mois.

use crate::outils::{lire_oracle, oracle};
use droit::conges::jours_ouvrables;
use serde_json::{json, Value};
use socle::date::Jour;

fn err(e: socle::echec::Echec) -> Value {
    json!({"err": e.en_lignes()})
}

/// Des jours, ecrits en nombre dans l'oracle.
#[derive(serde::Serialize)]
#[serde(transparent)]
struct EnNombre(#[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")] socle::grandeurs::Jours);

/// LE SOLDE D'UN CDD PAYE AU MOIS, CALCULE AVANT SON MOIS : un permanent en CDD de droit commun du 1er au 31 mars, sans
/// conges a la reprise ni caisse des Conges Spectacles (un emploi permanent, `droit::caisse_conges::personnel_du_spectacle`),
/// valide en janvier ; un geste de janvier calcule mars. Son indemnite compensatrice (C. trav. L. 3141-28,
/// `atelier/reference/sources/code-du-travail/articles-20261102.md`) cherche le premier mois paye ici avant mars, puis ne
/// lit au mois meme que les paies ecrites (`conges::compte_sans_la_reprise`) : la paie de mars ne se recalcule pas pour
/// elle-meme, et la pile ne deborde plus.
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
    // Son emploi, permanent : la fiche le declare comme la DSN (S21.G00.40.005, 999SPT) et le nomme par son emploi
    // (`droit::emplois::controler_fiche`), celui que le metier de sa carte porte au catalogue.
    let fiche = json!({"nom": "salarie", "cle": "CRAIG", "confirme": true, "changements": [{"case": "poste_depuis", "valeur": "2026-03-01"},
        {"case": "jours_travailles", "valeur": ["lundi", "mardi", "mercredi", "jeudi", "vendredi"]},
        {"case": "code_emploi_ft", "valeur": "999SPT"}, {"case": "emploi", "valeur": "DIRECTEUR ADMINISTRATIF ET FINANCIER"},
        {"case": "emploi_affichage", "valeur": "Directeur administratif et financier"}, {"case": "pcs_ese", "valeur": "373d"},
        {"case": "statut_conventionnel", "valeur": "04"}]});
    reussi(&route(&c, "enregistrer-fiche", fiche, "2026-01-20"));
    let cdd = json!({"salarie": "CRAIG", "nature": "cdd", "debut": "2026-03-01", "fin": "2026-03-31", "salaire_mensuel": 4500,
        "quotite_contrat": nombre("151.67"), "metier": "CAT-DIRECTEUR-ADMINISTRATIF-FINANCIER", "motif_recours": "02"});
    reussi(&valider(&c, "2026-03", None, &cdd, "2026-01-20"));
    let ap = route(&c, "apercu", json!({"mois": "2026-03", "modifications": []}), "2026-01-20");
    let craig = reussi(&ap)["paies"].as_array().unwrap().iter().find(|p| p.to_string().contains("CRAIG")).cloned().expect("la paie de mars de CRAIG");
    assert!(craig["remuneration"].as_array().unwrap().iter().any(|l| l["rubrique"] == "indemnite_compensatrice_conges"), "son indemnite compensatrice : {}", craig);
}

#[test]
fn jours_ouvrables_selon_les_feries_chomes() {
    let mut cas = lire_oracle("conges.json")["jours_ouvrables"].clone();
    // La fiche dit un choix (`droit::fiche::JoursFeriesChomes`) : « tous », « 1er mai seulement », ou rien.
    cas.as_array_mut().unwrap().retain(|c| c[0].is_string());
    for c in cas.as_array_mut().unwrap() {
        let dits = c[0].as_str().filter(|d| *d != "<absent>").map(|d| droit::fiche::JoursFeriesChomes::du_code(d).unwrap());
        // Le cas, lu par sa forme : (feries chomes, du, au).
        let (_, du, au): (Value, Jour, Jour) = serde_json::from_value(Value::Array(c.as_array().unwrap()[..3].to_vec())).unwrap();
        c[3] = socle::date::Periode::du_au(du, au).and_then(|p| jours_ouvrables(&p, dits)).map_or_else(err, |n| json!(EnNombre(n)));
    }
    assert!(!cas.as_array().unwrap().is_empty());
    oracle("conges.json", "/jours_ouvrables", &cas);
}
