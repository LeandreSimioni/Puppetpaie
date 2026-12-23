//! LES MOTS LUS SUR L'IMAGE D'UNE PIECE : une piece scannee (un PDF sans texte, une photo) se lit hors du moteur, dans
//! le navigateur ou la fenetre (la reconnaissance, `atelier/site/droits/reconnaissance.js`), et ce qui revient au moteur,
//! ce sont ses mots, page par page, chacun avec sa boite. C'est le moteur qui les lit, par le lecteur des bulletins
//! (`bulletin_lu::lire_sur_image`) ou des AEM (`aem_lu::lire_sur_image`). La page des droits, la relecture des contrats
//! et l'import les recoivent dans leur charge (`lu_sur_image`).
//!
//! L'IMPORT LES RANGE (Léandre, 06/12/2026 : « ce qui revient, ce sont les mots lus, gardés à côté de la pièce ») : la
//! piece reste telle quelle dans `import/` (on ne reecrit jamais une piece), et ses mots se rangent dans la compagnie,
//! sous l'empreinte de la piece (`historique/lu-sur-image/<empreinte courte>.json`) : rien de personnel dans le nom, et
//! une piece renommee ou deplacee garde ses mots. Une version plus recente du logiciel relit ces mots sans relire
//! l'image.

use socle::echec::R;
use socle::fichiers::{CheminRelatif, EmpreinteCourte, NomDeFichier};
use std::path::{Path, PathBuf};

/// UNE PIECE EN IMAGE, LUE HORS DU MOTEUR : le fichier, tel que la route l'a nomme, et les mots reconnus sur chacune de
/// ses pages, dans l'ordre des pages.
///
/// Pièce en image de l'écran des droits d'un intermittent, du dossier d'import, ou contrat en image de la relecture des
/// contrats, lue hors du moteur : le fichier posé dans `mes-pieces/`, `import/` ou `mes-contrats/`, et page par page la
/// taille de l'image en pixels et les mots reconnus, chacun sa boîte : la charge `lu_sur_image` de `droits-des-pieces`,
/// d'`importer` et de `relecture-des-contrats`) ; l'import range les mots d'une pièce dans la compagnie sous
/// l'empreinte de la pièce (`historique/lu-sur-image/`), la pièce restant telle quelle ; ce qu'on sait des mots d'une
/// pièce : pas encore lue, ses mots, ou une feuille qui ne se relit pas, et la pièce attend d'être relue.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceLueSurImage {
    pub fichier: String,
    pub pages: Vec<PageLueSurImage>,
}

/// Une page d'une piece en image : la taille de l'image en pixels, et les mots reconnus.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct PageLueSurImage {
    pub largeur: u32,
    pub hauteur: u32,
    pub mots: Vec<MotLuSurImage>,
}

impl PageLueSurImage {
    /// Les mots de la page, tels que les lecteurs les prennent.
    pub fn mots(&self) -> Vec<crate::bulletin_lu::MotSurImage<'_>> {
        self.mots.iter().map(|m| crate::bulletin_lu::MotSurImage { texte: &m.texte, boite: m.boite }).collect()
    }
}

/// Un mot reconnu sur une image : son texte, et sa boite en pixels (x0, y0, x1, y1 ; origine en haut a gauche).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct MotLuSurImage {
    pub texte: String,
    pub boite: [u32; 4],
}

/// LA FEUILLE DES MOTS RANGES D'UNE PIECE : ses pages lues, dans l'ordre.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct MotsRanges {
    pages: Vec<PageLueSurImage>,
}

/// Le dossier des mots ranges, dans `crate::mois::HISTORIQUE`.
const LU_SUR_IMAGE: NomDeFichier = NomDeFichier::du_moteur("lu-sur-image");

/// La feuille des mots de la piece d'empreinte `empreinte`, sous la compagnie `racine`.
pub fn feuille(racine: &Path, empreinte: &EmpreinteCourte) -> R<PathBuf> {
    let nom = NomDeFichier::lire(&format!("{}.json", empreinte))?;
    Ok(CheminRelatif::from(crate::mois::HISTORIQUE).joint(&LU_SUR_IMAGE).joint(&nom).dans(racine))
}

/// CE QU'ON SAIT DES MOTS D'UNE PIECE EN IMAGE, page par page (`P` : les mots ranges d'une page, ou la page que la lecture
/// en tire, `importation::lecture`) : pas encore lue, ses pages, ou une feuille qui ne se relit pas : la piece attend
/// alors d'etre relue, comme une piece pas encore lue, et l'import continue.
pub enum MotsDeLaPiece<P = PageLueSurImage> {
    PasLue,
    Lus(Vec<P>),
    Illisibles,
}

/// LES MOTS RANGES DE LA PIECE D'EMPREINTE `empreinte` (`MotsDeLaPiece`) : une feuille qui ne se lit pas (ni texte, ni
/// sa forme) se dit illisible, et sa cause va au diagnostic. Seule une panne du disque remonte.
pub fn ranges(racine: &Path, empreinte: &EmpreinteCourte) -> R<MotsDeLaPiece> {
    let f = feuille(racine, empreinte)?;
    if !disque::fichiers::existe_lu(&f)? {
        return Ok(MotsDeLaPiece::PasLue);
    }
    let octets = disque::fichiers::octets(&f).map_err(|e| socle::echec::du_disque(&f, &e))?;
    socle::compteurs::compter(socle::compteurs::Compteur::FeuillesLues);
    let lu = match String::from_utf8(octets) {
        Ok(texte) => socle::forme::lire_texte::<MotsRanges>(&texte, "Les mots lus sur une pièce scannée de l'import").map_err(|e| e.en_lignes()),
        Err(_) => Err("ce n'est pas du texte (UTF-8)".to_string()),
    };
    Ok(match lu {
        Ok(m) => MotsDeLaPiece::Lus(m.pages),
        Err(cause) => {
            compagnie::diagnostic::noter_moteur(&format!("Les mots lus d'une pièce scannée ne se relisent pas ({}) : {}", f.display(), cause));
            MotsDeLaPiece::Illisibles
        }
    })
}

/// RANGE LES MOTS `pages` DE LA PIECE D'EMPREINTE `empreinte` : ceux d'une lecture plus recente remplacent les
/// precedents. Rend la feuille ecrite.
pub fn ranger(racine: &Path, empreinte: &EmpreinteCourte, pages: &[PageLueSurImage]) -> R<PathBuf> {
    let f = feuille(racine, empreinte)?;
    disque::ecriture::ecrire_json(&f, &MotsRanges { pages: pages.to_vec() }, 0)?;
    Ok(f)
}
