//! LA DEMO. Il n'y a qu'un logiciel ; sa demo, ce sont ses COMPAGNIES FICTIVES (`installation::est_fictive`), sur un
//! poste comme dans le navigateur (Leandre, 19/12/2026 : « Dans le vrai logiciel, on doit pouvoir faire des démos […]
//! dans le navigateur, il n'y a que cette partie-là »). Ce qui depend de l'endroit ou tourne une installation
//! (`LieuDuLogiciel`) se choisit ici, et nulle part ailleurs :
//! - DANS LE NAVIGATEUR (la demo en ligne, compilee pour `wasm32-wasip1`) : l'accueil ne propose que les compagnies
//!   fictives, et son « + » ajoute une FICTIVE AJOUTEE (`installation::est_ajoutee`) ; il n'envoie a l'editeur que ce
//!   que `editeur::ACTIONS_DU_NAVIGATEUR` nomme ;
//! - SUR UN POSTE : toutes les compagnies, et son « + » ajoute une compagnie reelle ;
//! - A LA FABRIQUE DES FICTIVES (l'installation d'un rejeu de scenario, celle du banc d'essai de l'atelier) : son « + »
//!   ajoute une fictive.
//!
//! L'IMPORT ne reprend des pieces que dans une compagnie reelle (Leandre, 19/12/2026 : « on peut créer une fictive, on
//! peut modifier une fictive, mais on ne peut pas importer des pièces dans une version démo ») ; seule la fabrique en
//! reprend dans une fictive : c'est ainsi qu'une fictive livree a son passe.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use socle::echec::R;

/// OU TOURNE UNE INSTALLATION.
///
/// Lieu où tourne une installation : le navigateur de la démo en ligne, un poste, la fabrique des fictives :
/// l'installation d'un rejeu ou du banc ; le navigateur (la démo en ligne : les fictives seules, ni import, ni envoi),
/// un poste (le « + » ajoute une compagnie réelle ; une fictive n'importe pas de pièces, rien n'en part), la fabrique
/// des fictives (le rejeu et le banc de l'atelier : le « + » ajoute une fictive, l'import s'y fait). Il se lit à la
/// cible et à l'installation, rien ne l'écrit : `.edition.json` et `logiciel/EDITION.json`, qu'écrivaient les versions
/// d'avant, ne se lisent plus, et la clé `edition` d'un incident se lit et ne dit rien (`NonLue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LieuDuLogiciel {
    /// La demo en ligne.
    Navigateur,
    /// Une installation : l'installeur, une archive decompressee, un dossier portable.
    Poste,
    /// L'installation d'un rejeu de scenario (`installation::est_celle_du_rejeu`), ou celle du banc d'essai qui
    /// l'enregistre (`ouvrir_le_banc`).
    Fabrique,
}

/// L'installation du banc d'essai de l'atelier, pour tout le processus (`ouvrir_le_banc`).
static BANC: OnceLock<PathBuf> = OnceLock::new();

/// Le processus est le banc d'essai de l'atelier, qui enregistre un scenario dans l'installation `inst`
/// (`routes::scenario::Enregistreur`).
pub fn ouvrir_le_banc(inst: &Path) -> R<()> {
    BANC.set(inst.to_path_buf()).map_err(|_| socle::echec::refus("Un banc d'essai est déjà ouvert dans ce processus."))
}

/// Ou tourne l'installation `inst` (le dossier qui porte `logiciel/`, `compagnies/`, `fictives/`).
pub fn lieu_de(inst: &Path) -> R<LieuDuLogiciel> {
    if cfg!(target_os = "wasi") {
        return Ok(LieuDuLogiciel::Navigateur);
    }
    let du_banc = match BANC.get() {
        Some(b) => crate::installation::meme_dossier(b, inst)?,
        None => false,
    };
    Ok(if du_banc || crate::installation::est_celle_du_rejeu(inst)? { LieuDuLogiciel::Fabrique } else { LieuDuLogiciel::Poste })
}

/// La demo en ligne : le programme est compile pour le navigateur.
pub fn dans_le_navigateur() -> bool {
    cfg!(target_os = "wasi")
}

/// Le « + » de l'accueil de l'installation `inst` ajoute une fictive (la demo en ligne, la fabrique), ou une compagnie
/// reelle (un poste).
pub fn le_plus_ajoute_une_fictive(inst: &Path) -> R<bool> {
    Ok(lieu_de(inst)? != LieuDuLogiciel::Poste)
}

/// LE REFUS D'UN ENVOI DEPUIS UNE FICTIVE AJOUTEE, mot pour mot : le meme pour tout geste qui ferait partir quelque chose
/// vers un organisme ou une personne. Sa classe : `EnvoiDeDemo` (la page la reconnait et montre la phrase dans sa boite,
/// `js/tuyau.js`).
pub const REFUS_D_ENVOI: &str = "L'envoi n'est pas possible depuis la version démo.";

/// LE BRANCHEMENT DE LA COMPAGNIE `racine` (`envois::branchement`), choisi ici et nulle part ailleurs :
/// - une FICTIVE AJOUTEE (`installation::est_ajoutee`) n'envoie rien : le message, `REFUS_D_ENVOI` ;
/// - une compagnie FICTIVE (son marqueur, `installation::est_fictive`), ou toute compagnie de la demo en ligne : le
///   simulateur ;
/// - toute autre : le monde.
///
/// Chaque envoi vers un organisme ou une personne l'ouvre avant que rien ne s'ecrive (`Branchement::ouvrir`). Ce qui va
/// a l'editeur (incidents, « Un probleme, une idee ? ») et la verification d'un mot de passe ne sont pas des envois.
pub fn branchement(racine: &Path) -> R<envois::branchement::Branchement> {
    use crate::installation::{est_ajoutee, est_fictive};
    use envois::branchement::{Branchement, Refus};
    Ok(if est_ajoutee(racine)? {
        Branchement::Message(Refus { classe: socle::echec::Classe::EnvoiDeDemo, phrase: REFUS_D_ENVOI, boite: envois::branchement::BoiteDuRefus { titre: "Version démo", fermer: "Fermer" } })
    } else if dans_le_navigateur() || est_fictive(racine)? {
        Branchement::Simulateur
    } else {
        Branchement::Monde
    })
}

/// L'IMPORT DANS LA DEMO EN LIGNE, mot pour mot (Leandre, 19/12/2026 : « les gens ne sont pas censés devoir importer,
/// ils doivent télécharger le logiciel »).
pub const REFUS_D_IMPORT_EN_LIGNE: &str = "L'import n'est pas possible dans la démo en ligne : téléchargez le logiciel pour reprendre vos pièces.";

/// L'IMPORT DANS UNE COMPAGNIE FICTIVE D'UN POSTE, mot pour mot : il se fait dans la compagnie qu'on ajoute par le « + ».
pub const REFUS_D_IMPORT_FICTIVE: &str = "L'import n'est pas possible dans une compagnie fictive : ajoutez votre compagnie par le « + » de l'accueil pour reprendre vos pièces.";

/// L'import reprend-il des pieces dans la compagnie `racine` ? Rien s'il le fait ; sinon la phrase qui dit pourquoi :
/// ferme dans la demo en ligne, et dans une fictive d'un poste ; ouvert a la fabrique (l'installation de `racine`).
pub fn import_ferme(racine: &Path) -> R<Option<&'static str>> {
    let inst = crate::installation::IdDeCompagnie::installation_de(racine);
    Ok(match lieu_de(&inst)? {
        LieuDuLogiciel::Navigateur => Some(REFUS_D_IMPORT_EN_LIGNE),
        LieuDuLogiciel::Fabrique => None,
        LieuDuLogiciel::Poste => crate::installation::est_fictive(racine)?.then_some(REFUS_D_IMPORT_FICTIVE),
    })
}
