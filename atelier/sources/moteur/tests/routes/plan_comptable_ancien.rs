//! UNE MISE A JOUR NE FERME JAMAIS UNE COMPAGNIE (`atelier/AGENTS.md`, deuxieme regle de travail) : le plan comptable
//! qu'une compagnie a ecrit quand chaque ligne de cotisation disait son compte de tiers (`lignes.<ligne>.tiers`,
//! `regroupements.<regroupement>.tiers`, et le nom des comptes sous `tiers`) se lit encore. Ce qui se traduit sans doute
//! en un compte par organisme se reprend ; ce qui ne se traduit pas se dit sur l'ecran du plan.
//!
//! La compagnie creditait l'assurance chomage au 437250 (une seule ligne au 437200 du plan livre : France Travail prend
//! le 437250, sous le nom qu'elle lui donnait), et la seule prevoyance au 437150 (les autres lignes du 437100 restent au
//! 437100 : deux comptes pour un organisme, qui se dit).

use compagnie::installation::Venue;
use serde_json::{json, Value};

use crate::outils::{dossier_de_test, reussi, route};

#[test]
fn le_plan_d_une_compagnie_a_l_ancienne_se_lit_et_dit_ce_qu_il_ne_reprend_pas() {
    let inst = crate::outils::installation(&dossier_de_test("plan_comptable_ancien", "tiers_par_ligne"), "2026.12.15");
    let c = routes::accueil::ajouter_venant(&inst, "Compagnie à l'ancienne", Venue::Neuve).unwrap().racine;
    let ancien = json!({
        "tiers": {"437250": "Pôle emploi"},
        "lignes": {
            "chomage": {"charge": "645400", "tiers": "437250"},
            "prevoyance": {"charge": "645300", "tiers": "437150"}
        }
    });
    std::fs::create_dir_all(c.join("config")).unwrap();
    std::fs::write(c.join("config/plan-comptable.json"), serde_json::to_string_pretty(&ancien).unwrap()).unwrap();

    let r = reussi(&route(&c, "plan-comptable", json!({}), "2026-12-15")).clone();
    let case = |cle: &str| -> Value {
        r["cases"].as_array().unwrap().iter().find(|k| k["cle"] == json!(cle)).cloned().unwrap_or_else(|| panic!("pas de case {} : {}", cle, r))
    };
    let france_travail = case("organismes.13000548100010");
    assert_eq!(france_travail["valeur"]["tiers"], json!("437250"), "{}", france_travail);
    assert_eq!(france_travail["libelle"], json!("Pôle emploi"), "{}", france_travail);
    // Le compte de charge que la compagnie ecrivait se garde.
    assert_eq!(case("lignes.chomage")["valeur"]["charge"], json!("645400"));
    // L'Audiens de la retraite garde le 437100 du plan livre, et l'ecran dit pourquoi.
    assert_eq!(case("organismes.44832375800038")["valeur"]["tiers"], json!("437100"));
    let encarts: Vec<&str> = r["encarts"].as_array().unwrap().iter().filter_map(|e| e["phrase"].as_str()).collect();
    assert!(encarts.iter().any(|p| p.contains("prevoyance") && p.contains("437150") && p.contains("437100")), "{:?}", encarts);
}
