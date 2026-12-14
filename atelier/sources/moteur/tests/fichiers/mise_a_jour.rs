//! La mise a jour d'une INSTALLATION (`compagnie::maj`) : `--cle-github` lance depuis une installation. Le programme de l'archive
//! est le `moteur` des essais, copie sous le nom de la fenetre de ce systeme (`linux/puppetpaie` ici). Rien ne sort du dossier
//! du test, rien ne touche le reseau.

use std::path::{Path, PathBuf};

use compagnie::maj;

use crate::outils::{code_livre, copier, dossier_de_test};

/// Un `logiciel/` : VERSION, les donnees livrees, une page, et le programme de ce systeme (le `moteur` des essais, nomme
/// comme la fenetre : `linux/puppetpaie` ici).
fn logiciel(dossier: &Path, version: &str) -> PathBuf {
    copier(&code_livre(), &dossier.join("donnees"));
    std::fs::create_dir_all(dossier.join("interface")).unwrap();
    std::fs::write(dossier.join("interface").join("index.html"), format!("<p>{}</p>\n", version)).unwrap();
    std::fs::write(dossier.join("VERSION"), format!("{}\n", version)).unwrap();
    let exe = maj::programme(dossier, "puppetpaie");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_moteur"), &exe).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dossier.to_path_buf()
}

/// `--cle-github` SANS DOSSIER, lance depuis une installation (le programme dans `<installation>/logiciel/`) : la graine
/// va dans `<installation>/maj/`, pas dans le dossier ou le programme a ete compile (`installation()` apres
/// `fixer_le_code`) ; sinon Windows ecrirait la graine dans
/// le dossier de compilation.
#[test]
fn la_cle_de_github_va_dans_le_dossier_maj_de_l_installation() {
    let inst = dossier_de_test("mise_a_jour", "cle_github_installation");
    let code = logiciel(&inst.join("logiciel"), "2026.10.14");
    let s = std::process::Command::new(maj::programme(&code, "puppetpaie"))
        .args(["maj", "--cle-github"])
        .env_remove("PUPPETPAIE_CODE")
        .env_remove(moteur::publication::VARIABLE_GRAINE)
        .current_dir(&inst)
        .output()
        .unwrap();
    let dit = format!("{}{}", String::from_utf8_lossy(&s.stdout), String::from_utf8_lossy(&s.stderr));
    assert_eq!(s.status.code(), Some(0), "{}", dit);
    assert!(inst.join("maj").join("cle-github-graine.txt").is_file(), "{}", dit);
    assert!(inst.join("maj").join("cle-github-publique.txt").is_file(), "{}", dit);
}

/// LE CONTROLE D'UNE VERSION SUR UNE COMPAGNIE QUI A SON MOT DE PASSE DU LOGICIEL (`maj::controler`, incident du
/// 14/12/2026 : la 2026.12.14 refusee au controle sur toutes ces compagnies). Le programme installe lance le neuf comme
/// ici : sans fenetre ni console, la demande sur l'entree standard, la compagnie fermee. Personne n'y tape le mot de
/// passe : `configuration` repond quand meme, et sort en 0.
#[test]
fn le_controle_lit_la_configuration_d_une_compagnie_fermee_par_son_mot_de_passe() {
    use std::io::Write;
    let inst = crate::outils::installation(&dossier_de_test("mise_a_jour", "controle_mot_de_passe"), "2026.12.14");
    crate::outils::debloquer(&inst);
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
