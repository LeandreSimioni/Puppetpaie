//! LE RELEVE D'UN PDF, UNE FOIS PAR GESTE. Le tri (`tri.rs`) et chaque lecteur (`bulletin_lu`, `certificat_lu`,
//! `aem_lu`) lisent les pages que la fabrique releve (`fabrique_pdf::inspection::inspecter`) : pendant une route d'import
//! (`Releves::ouvrir`), chaque fichier se releve une fois, et tous reprennent ce releve tant que le fichier est le meme
//! (son chemin, sa taille, sa date). Hors d'une route d'import, chaque lecture releve le fichier.
//!
//! LE RELEVE SE LIT EN SA FORME (`Inspection`), celle que la fabrique ecrit (`fabrique-pdf/src/inspection.rs`) : une cle
//! qu'elle n'ecrit pas, ou qui manque, refuse le releve.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

use socle::echec::Echec;

/// Une boite sur la page : x0, y0, x1, y1, dans le repere de la page non tournee.
pub type Boite = [Mesure; 4];

/// La place d'un mot ou d'un caractere, telle que la fabrique l'ecrit : sa boite ; ou, quand une de ses polices ne dit
/// pas la hauteur de ses glyphes (ni son programme, ni ses metriques, ni son descripteur : ISO 32000-1, table 122), sa
/// seule ligne de base.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Rect {
    Boite(Boite),
    SurSaBase { base: Boite },
}

impl Rect {
    /// Ce qui place le texte : sa boite, ou sa ligne de base, dont l'abscisse et la hauteur sur la page sont connues.
    pub fn connue(&self) -> Boite {
        match self {
            Rect::Boite(b) => *b,
            Rect::SurSaBase { base } => *base,
        }
    }

    /// Sa boite, pour une case qui a besoin de sa hauteur ; `None` : sa police ne la dit pas.
    pub fn boite(&self) -> Option<Boite> {
        match self {
            Rect::Boite(b) => Some(*b),
            Rect::SurSaBase { .. } => None,
        }
    }
}

pub use fabrique_pdf::mesure::Mesure;

/// CE QUE LA FABRIQUE RELEVE D'UN PDF (`fabrique_pdf::inspection`) : son chiffrement, ses metadonnees, ses pages.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inspection {
    pub chiffrement: Option<Chiffrement>,
    pub metadonnees: BTreeMap<String, String>,
    pub pages: Vec<PageRelevee>,
}

/// Le chiffrement d'un PDF, tel que la fabrique le dit.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chiffrement {
    pub filtre: String,
    /// Les parametres du chiffrement (ISO 32000-1, 7.6.3.2), que l'import ne lit pas.
    #[serde(rename = "V", deserialize_with = "socle::forme::non_lue")]
    pub v: socle::forme::NonLue,
    #[serde(rename = "R", deserialize_with = "socle::forme::non_lue")]
    pub r: socle::forme::NonLue,
    #[serde(deserialize_with = "socle::forme::non_lue")]
    pub longueur: socle::forme::NonLue,
    #[serde(rename = "P", deserialize_with = "socle::forme::non_lue")]
    pub p: socle::forme::NonLue,
    pub methode: String,
}

/// Une page relevee : sa taille, sa rotation, ses polices, ses images, ses traits et ses mots.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageRelevee {
    pub largeur: Mesure,
    pub hauteur: Mesure,
    pub rotation: fabrique_pdf::inspection::Rotation,
    pub polices: Vec<String>,
    pub images: Vec<Boite>,
    pub traits: Vec<Boite>,
    pub mots: Vec<MotReleve>,
    /// Les caracteres que rien ne dit (ISO 32000-1, 9.10.2), chacun a sa place : ils bornent les mots qui les touchent.
    pub inconnus: Vec<InconnuReleve>,
}

/// Un caractere que rien ne dit : la police qui le montre, son code, pourquoi, sa boite et sa ligne.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InconnuReleve {
    pub police: String,
    /// Les octets du code, en hexadecimal entre chevrons (`texte::Inconnu`).
    pub code: String,
    pub pourquoi: String,
    pub rect: Rect,
    pub ligne: usize,
}

impl InconnuReleve {
    /// La phrase qui le nomme, sur la page `page`, pour la case `case` qui en a besoin.
    pub fn phrase(&self, page: usize, case: &str) -> String {
        format!(
            "page {} : la case « {} » porte un caractère que rien ne dit (la police {} montre le code {} : {} ; ISO 32000-1, 9.10.2)",
            page, case, self.police, self.code, self.pourquoi
        )
    }
}

/// Un mot de la page, sa boite et sa ligne.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotReleve {
    pub texte: String,
    pub rect: Rect,
    pub ligne: usize,
}

/// Ce que la fabrique releve d'un PDF : ses pages et ce qu'elle en signale, page par page.
pub struct Releve {
    pub releve: Inspection,
    pub avertissements: Vec<String>,
}

/// Pourquoi un PDF ne se releve pas.
pub enum Refus {
    /// La fabrique ne l'ouvre pas : son refus, dans sa classe (sa phrase commence par le chemin).
    Fabrique(fabrique_pdf::Refus),
    /// Le releve rendu ne se lit pas : son refus.
    Releve(Echec),
}

impl Refus {
    /// Le refus des lecteurs.
    #[track_caller]
    pub fn en_echec(self) -> Echec {
        match self {
            Refus::Fabrique(r) => documents::fabrique::echec(r).reformuler(|p| socle::cite!("PDF que la fabrique n'ouvre pas : {}", p)),
            Refus::Releve(e) => e.reformuler(|p| socle::cite!("releve du PDF illisible ({})", p)),
        }
    }
}

/// Le fichier releve : son chemin, sa taille, sa date.
type Cle = (PathBuf, u64, SystemTime);

thread_local! {
    static MEMO: RefCell<(u32, HashMap<Cle, Rc<Releve>>)> = RefCell::new((0, HashMap::new()));
}

/// Une route d'import ouverte : chaque fichier s'y releve une fois ; le memo se vide quand la derniere se ferme.
pub struct Releves;

impl Releves {
    pub fn ouvrir() -> Releves {
        MEMO.with(|m| m.borrow_mut().0 += 1);
        Releves
    }
}

impl Drop for Releves {
    fn drop(&mut self) {
        MEMO.with(|m| {
            let mut m = m.borrow_mut();
            m.0 -= 1;
            if m.0 == 0 {
                m.1.clear();
            }
        });
    }
}

/// Le releve du PDF `chemin`. Un fichier dont la taille ou la date ne se lisent pas ne s'ouvre pas : la fabrique le dit.
pub fn du_pdf(chemin: &Path) -> Result<Rc<Releve>, Refus> {
    let illisible = |e: std::io::Error| Refus::Fabrique(fabrique_pdf::Refus::illisible(format!("{} illisible ({})", chemin.display(), e)));
    let meta = std::fs::metadata(chemin).map_err(illisible)?;
    let date = meta.modified().map_err(illisible)?;
    let cle: Cle = (chemin.to_path_buf(), meta.len(), date);
    if let Some(r) = MEMO.with(|m| m.borrow().1.get(&cle).cloned()) {
        return Ok(r);
    }
    let (texte, avertissements) = fabrique_pdf::inspection::inspecter(chemin).map_err(Refus::Fabrique)?;
    let releve: Inspection = socle::forme::lire_texte(&texte, "Le relevé du PDF n'a pas la forme que la fabrique écrit.").map_err(Refus::Releve)?;
    let r = Rc::new(Releve { releve, avertissements });
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.0 > 0 {
            m.1.insert(cle, r.clone());
        }
    });
    Ok(r)
}
