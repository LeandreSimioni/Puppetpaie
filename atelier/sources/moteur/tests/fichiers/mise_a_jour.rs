//! La mise a jour d'une INSTALLATION (`compagnie::maj`) : le controle de la version neuve sur les compagnies du poste.

use crate::outils::dossier_de_test;

/// LE CONTROLE D'UNE VERSION SUR UNE COMPAGNIE QUI A SON MOT DE PASSE DU LOGICIEL (`maj::controler`) : refuse, il
/// garderait toutes ces compagnies sur leur version. Le programme installe lance le neuf comme
/// ici : sans fenetre ni console, la demande sur l'entree standard, la compagnie fermee. Personne n'y tape le mot de
/// passe : `configuration` repond quand meme, et sort en 0.
#[test]
fn le_controle_lit_la_configuration_d_une_compagnie_fermee_par_son_mot_de_passe() {
    use std::io::Write;
    let inst = crate::outils::installation(&dossier_de_test("mise_a_jour", "controle_mot_de_passe"), "2026.12.14");
    let racine = routes::accueil::ajouter_venant(&inst, "Compagnie Fermée", compagnie::installation::Venue::Neuve).unwrap().racine;
    let cle = inst.join("cle-du-poste");
    let maintenant = socle::piece::Zone::lue("2026-12-14T10:00:00", socle::piece::format::InstantIso).valeur().unwrap();
    compagnie::coffre::Coffre::sur(&racine, &cle, maintenant).poser_ouverture(&socle::secret::Secret::nouveau("mot-de-passe-essai-1"), None).unwrap();
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_moteur"));
    for v in crate::outils::RETIREES {
        c.env_remove(v);
    }
    let poste = inst.join("configuration-du-poste");
    c.args(["route", "--racine"])
        .arg(&racine)
        .env("PUPPETPAIE_CODE", crate::outils::code_de(&inst))
        .env("PUPPETPAIE_DONNEES", &racine)
        .env("PUPPETPAIE_CLE", &cle)
        .env("XDG_CONFIG_HOME", &poste)
        .env("APPDATA", &poste)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut p = c.spawn().unwrap();
    p.stdin.take().unwrap().write_all(br#"{"route": "configuration", "charge": {}}"#).unwrap();
    let s = p.wait_with_output().unwrap();
    let dit = format!("{}{}", String::from_utf8_lossy(&s.stdout), String::from_utf8_lossy(&s.stderr));
    assert_eq!(s.status.code(), Some(0), "{}", dit);
    assert!(compagnie::coffre::Coffre::sur(&racine, &cle, maintenant).ouverture_exigee().unwrap(), "le mot de passe est toujours pose");
}
