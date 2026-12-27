//! LES MENTIONS QUE LA LOI EXIGE D'UN CONTRAT ECRIT : le CDD « est établi par écrit » avec ses mentions (code du travail
//! L. 1242-12, `atelier/reference/sources/code-du-travail/xml/L1242-12.xml`), tout salarié reçoit par écrit les
//! informations de R. 1221-34 (`xml/R1221-34.xml`). Chaque modèle livré se lit (chacun de ses marqueurs est connu) et
//! porte ces mentions ; un modèle qui en perd une est refusé, et le refus nomme la mention et son texte.

use std::path::Path;

use documents::contrat_ecrit::manques;
use documents::marqueurs::ModeleLu;

const MODELES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../logiciel/donnees/modeles");

fn texte(nom: &str) -> String {
    std::fs::read_to_string(Path::new(MODELES).join(nom)).unwrap()
}

#[test]
fn chaque_modele_livre_se_lit_et_porte_les_mentions_de_l1242_12_et_r1221_34() {
    for f in std::fs::read_dir(MODELES).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_some_and(|e| e == "modele") {
            ModeleLu::du_fichier(&p).unwrap_or_else(|r| panic!("{} : {}", p.display(), r.phrase));
        }
    }
    for nature in droit::natures::NatureDeContrat::TOUTES {
        let nat = nature.proprietes().unwrap();
        // Un contrat en alternance se signe sur son formulaire Cerfa : il n'a pas de modele ici.
        let Some(nom) = nat.modele_contrat() else { continue };
        assert!(nat.mentions_obligatoires().unwrap().len() >= 15, "{} : ses mentions", nature);
        let dits = manques(&nat, &texte(nom.texte()), None).unwrap();
        assert!(dits.is_empty(), "{} : {:?}", nom, dits);
    }
}
