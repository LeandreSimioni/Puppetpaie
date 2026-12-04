//! `resoudre` sur les codes de la fictive, du catalogue et de la nomenclature, et un code inconnu ; contre la reference
//! `emplois-resolus.json`, que `PUPPETPAIE_REECRIRE_ORACLES=1` reecrit.

use crate::outils::typee::{cas_de, verifier, Ligne};
use droit::emplois::{resoudre, CodeEmploi};
use serde::{Deserialize, Serialize};

/// Aucune compagnie : les codes de ces cas sont du catalogue ou de la nomenclature, qui ne lisent pas ses metiers crees.
fn sans_compagnie() -> &'static std::path::Path {
    std::path::Path::new("")
}

/// Un code, la case cadre de la fiche (vide, oui ou non), le feminin.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CasResolu {
    code: String,
    cadre: Option<bool>,
    feminin: bool,
}

/// Les sept champs declares, ou le refus.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Resolution {
    #[serde(rename = "champs")]
    Champs {
        emploi: String,
        emploi_affichage: String,
        pcs_ese: Option<String>,
        code_emploi_ft: Option<String>,
        statut: String,
        statut_conventionnel: Option<String>,
        statut_categoriel_rc: String,
    },
    #[serde(rename = "refus")]
    Refus(String),
}

fn resolution(c: &CasResolu) -> Resolution {
    // Le code tel qu'une saisie le range, puis lu (`CodeEmploi`).
    match CodeEmploi::lire(&CodeEmploi::rangee(&c.code)).and_then(|code| code.metier(sans_compagnie())).and_then(|m| resoudre(&m, c.cadre, c.feminin, None, None)) {
        Ok(r) => Resolution::Champs {
            emploi: r.emploi,
            emploi_affichage: r.emploi_affichage,
            pcs_ese: r.pcs_ese.map(|p| p.to_string()),
            code_emploi_ft: r.code_emploi_ft.map(|c| c.to_string()),
            statut: r.statut.to_string(),
            statut_conventionnel: r.statut_conventionnel.map(|s| s.to_string()),
            statut_categoriel_rc: r.statut_categoriel_rc.to_string(),
        },
        Err(m) => Resolution::Refus(m.phrase),
    }
}

#[test]
fn resoudre_un_metier() {
    let cas: Vec<CasResolu> = cas_de("emplois-resolus.json");
    let refus = cas.iter().map(resolution).filter(|r| matches!(r, Resolution::Refus(_))).count();
    assert!(cas.len() - refus > 700, "{}", cas.len());
    assert_eq!(refus, 28); // XXX999 et le code vide (quatre variantes chacun), et les 10 metiers hors catalogue sans `cadre` dit (deux variantes)
    verifier("emplois-resolus.json", cas.into_iter().map(|c| Ligne { attendu: resolution(&c), cas: c }).collect());
    // Le dramaturge est cadre dans la 1285 (groupe B de la filiere artistique, art. XI.2.1) ; la grille 3090 ne le
    // nomme pas, le defaut du catalogue vaut.
    let cadre = |idcc: &droit::fiche::Idcc| resoudre(&CodeEmploi::lire("DRA010").unwrap().metier(sans_compagnie()).unwrap(), None, false, Some(idcc), None).unwrap();
    let (ccneac, svp) = (droit::clauses::IDCC_CCNEAC, droit::fiche::IDCC_3090);
    assert_eq!((cadre(&ccneac).statut_conventionnel.map(|s| s.as_str()), cadre(&ccneac).statut_categoriel_rc.as_str()), (Some("04"), "01"));
    assert_eq!((cadre(&svp).statut_conventionnel.map(|s| s.as_str()), cadre(&svp).statut_categoriel_rc.as_str()), (Some("05"), "04"));
}

/// LA FICHE FIGEE D'UNE PAIE, ECRITE AUJOURD'HUI, SE RELIT (`droit::fiche::SalarieDuContrat`, sa cle `metier`, un
/// `MetierFige`) : le metier de la carte, ou celui du code declare, revient tel qu'il s'est ecrit ; une fiche ecrite
/// avant qu'il s'ecrive se lit sans lui.
#[test]
fn une_fiche_figee_se_relit() {
    use droit::contexte::IdSalarie;
    use droit::fiche::{FicheSalarie, SalarieDuContrat};
    let fiche = || FicheSalarie { id: IdSalarie::lire("X").unwrap(), champs: crate::outils::typee::lu(r#"{"code_emploi_ft": "COM010", "statut": "artiste"}"#) };
    let de_la_carte = SalarieDuContrat::de_la_carte(fiche(), Some(CodeEmploi::lire("DRA010").unwrap().metier(sans_compagnie()).unwrap()));
    for ecrite in [de_la_carte, SalarieDuContrat::sans_carte(fiche())] {
        let figee = ecrite.fige().unwrap();
        let texte = socle::ecriture::json_en_ligne(&figee);
        let relue: SalarieDuContrat = socle::forme::lire_texte(&texte, "la fiche figée").unwrap();
        assert!(relue.porte_son_metier() && relue.lit_comme(&figee), "{}", texte);
        assert_eq!(relue.metier_de_la_paie().unwrap(), figee.metier_de_la_paie().unwrap());
        assert_eq!(relue.metier_de_la_carte(), figee.metier_de_la_carte());
        assert_eq!(socle::ecriture::json_en_ligne(&relue), texte);
    }
    let avant: SalarieDuContrat = socle::forme::lire_texte(r#"{"cle": "X", "champs": {"code_emploi_ft": "COM010"}}"#, "la fiche figée d'avant").unwrap();
    assert!(!avant.porte_son_metier());
}
