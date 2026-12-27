//! LE REJEU D'UN SCENARIO : un scenario enregistre au banc d'essai (`routes/src/scenario.rs`, `atelier/outils/banc/`),
//! dans `tests/donnees/scenarios/<nom>/` (`gestes.jsonl`, `pieces/`), se rejoue dans un `dossier_de_test`, dans le
//! processus du test ; une fictive de reference se livre telle qu'elle est un soir (`livrer`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Un rejeu a la fois par processus : le temps du moteur est celui du processus (`temps.rs`).
static UN_A_LA_FOIS: Mutex<()> = Mutex::new(());

/// Le dossier d'un scenario fige : `tests/donnees/scenarios/<nom>`.
pub fn scenario(nom: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/donnees/scenarios").join(nom)
}

/// Le scenario d'une fictive de reference : `<depot>/atelier/fictives/<nom>` (`scenario::DOSSIER_REFERENCE`).
pub fn reference(nom: &str) -> PathBuf {
    depot().join(routes::scenario::DOSSIER_REFERENCE).join(nom)
}

/// Le depot de ce checkout : ses fictives de reference, et les textes de conventions qu'il sert.
pub fn depot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Rejoue le scenario `nom` dans `dossier` (une installation neuve) ; rend le compte rendu et la racine de la compagnie
/// qu'il a ajoutee (la premiere). Un ecart avec l'enregistrement fait echouer le test.
pub fn rejouer(nom: &str, dossier: &Path) -> (routes::scenario::Rejeu, PathBuf) {
    rejouer_dossier(&scenario(nom), dossier)
}

/// `rejouer`, pour un scenario pris ailleurs que dans `tests/donnees/scenarios/` (un scenario elague par le test).
pub fn rejouer_dossier(sc: &Path, dossier: &Path) -> (routes::scenario::Rejeu, PathBuf) {
    let nom = sc.display();
    let r = un_rejeu(sc, || routes::scenario::rejouer(sc, &dossier.join("installation"), &routes::scenario::OptionsRejeu::entier()));
    assert!(r.ecarts.is_empty(), "le rejeu de {} s'ecarte de l'enregistrement :\n{}", nom, r.ecarts.join("\n"));
    let racine = r.compagnies.first().map(|(_, p)| p.clone()).unwrap_or_else(|| panic!("le scenario {} n'ajoute aucune compagnie", nom));
    (r, racine)
}

/// LIVRE le scenario `sc` tel qu'il est le soir de `jour` (`scenario::livrer`, ce que « Publier » pose) dans
/// `dossier/installation/fictives/<nom du scenario>` ; rend la racine de la fictive livree.
pub fn livrer(sc: &Path, dossier: &Path, jour: socle::date::Jour) -> PathBuf {
    let dest = dossier.join("installation").join("fictives").join(sc.file_name().unwrap());
    un_rejeu(sc, || routes::scenario::livrer(sc, &dest, Some(jour)));
    dest
}

/// UN REJEU DU SCENARIO `sc`, par `faire`, le seul chemin de tout rejeu de ce fichier (`rejouer`, `rejouer_dossier`,
/// `livrer`) : un a la fois dans le processus ; un refus fait echouer le test.
fn un_rejeu(sc: &Path, faire: impl FnOnce() -> socle::echec::R<routes::scenario::Rejeu>) -> routes::scenario::Rejeu {
    let _un = UN_A_LA_FOIS.lock().unwrap_or_else(|p| p.into_inner());
    faire().unwrap_or_else(|m| panic!("le scenario {} ne se rejoue pas : {}", sc.display(), m.en_lignes()))
}
