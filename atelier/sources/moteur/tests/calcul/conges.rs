//! Les jours ouvrables de `conges` contre `conges.json`, selon les feries chomes. `PUPPETPAIE_REECRIRE_ORACLES=1` reecrit l'oracle.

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
