//! LE FEUILLET DU GUSO (la « déclaration unique et simplifiée » d'un employeur occasionnel) SE LIT PAR SES CASES
//! (`import::aem_lu::lire_un_formulaire`) : l'import en tire le salarie et son contrat, au rang d'une AEM ; la page des
//! droits, la paie. Ses textes s'ecrivent une lettre par case, son annee sur deux chiffres, et son contrat peut finir le
//! mois d'apres.

use std::path::Path;

use compagnie::installation::Venue;
use fabrique_pdf::forme::{AjoutDeChamps, Alignement, ChampAjoute};
use fabrique_pdf::mesure as m;
use serde_json::{json, Value};

use crate::outils::{dossier_de_test, reussi};

const JOUR: &str = "2026-10-03";

fn route(racine: &Path, nom: &str, charge: Value) -> Value {
    crate::outils::route(racine, nom, charge, JOUR)
}

/// Un feuillet fictif : les cases du formulaire, une page.
fn feuillet(chemin: &Path) {
    let cases = [
        ("NIFEU", "9900000001"),
        ("CDSRT", "78861779300013"),
        ("LNRS1", "COMITE DES FETES"),
        ("AOPOS", "35000"),
        ("ADBDIS", "RENNES"),
        ("ISNIR_S_B", "2 8 8 1 1 7 5 9 9 9 0 0 1"),
        ("ISNIR_S_C", "4 6"),
        ("LNIND1_S", "B R I O C H E          "),
        ("LNPIN_S", "J U L I E T T E     "),
        ("DDNAI", "0 4  1 1  1 9 8 8"),
        ("AHNRU_S", "    1 7"),
        ("CXVOI_S", "R U E"),
        ("AVRUE_S", "D E   G E R G O V I E    "),
        ("AOPOS_S", "3 5 0 0 0"),
        ("ADBDIS_S", "R E N N E S      "),
        ("CSNLC6", "M U S I C I E N     "),
        ("PJNOUT", "0 4"),
        ("PSCFE", "0 4"),
        ("DDPEL", "3 0  0 1    2 6"),
        ("DFPEL", "0 2  0 2    2 6"),
        ("QMBRG_ENT", "    5 0 1"),
        ("QMBRG_DEC", "2 8"),
    ];
    let mut page = Vec::new();
    crate::bulletins_fictifs::t(&mut page, m!("40"), m!("40"), "Déclaration unique et simplifiée");
    crate::bulletins_fictifs::pdf(vec![page], chemin);
    let champs = cases
        .iter()
        .enumerate()
        .map(|(i, (nom, valeur))| ChampAjoute {
            nom: nom.to_string(),
            page: 1,
            rect: [m!("40"), m!("60") + i * m!("20"), m!("400"), m!("75") + i * m!("20")],
            valeur: Some(valeur.to_string()),
            lecture_seule: true,
            taille: None,
            alignement: Alignement::Gauche,
        })
        .collect();
    let octets = fabrique_pdf::formulaire::ajouter_champs(&std::fs::read(chemin).unwrap(), &AjoutDeChamps { format: fabrique_pdf::FORMAT, champs }).unwrap();
    std::fs::write(chemin, octets).unwrap();
}

#[test]
fn un_feuillet_du_guso_atteste_un_contrat() {
    let racine = routes::accueil::ajouter_venant(&dossier_de_test("guso", "import"), "Comité des fêtes", Venue::Neuve).unwrap().racine;
    std::fs::create_dir_all(racine.join("import")).unwrap();
    feuillet(&racine.join("import/feuillet.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    let contrats: Vec<Value> = engagement::importe::contrats_lus(&mur::lu(&racine).unwrap()).unwrap().iter().map(socle::ecriture::en_valeur).collect();
    assert_eq!(contrats.len(), 1, "{:?}", contrats);
    let c = &contrats[0];
    assert_eq!((&c["periode"], &c["cachets"], &c["jours"], &c["brut"]), (&json!({"du": "2026-01-30", "au": "2026-02-02"}), &json!(4), &json!(4), &json!("501.28")), "{}", c);
    let salaries = crate::outils::lire(&racine, "config/salaries.json").to_string();
    assert!(["BRIOCHE", "1988-11-04", "2881175999001", "GERGOVIE"].iter().all(|x| salaries.contains(x)), "{}", salaries);

    let pieces = compagnie::installation::IdDeCompagnie::installation_de(&racine).join("mes-pieces");
    std::fs::create_dir_all(&pieces).unwrap();
    feuillet(&pieces.join("feuillet.pdf"));
    let droits = reussi(&route(&racine, "droits-des-pieces", json!({}))).to_string();
    assert!(droits.contains("Feuillet GUSO lu"), "{}", droits);
}
