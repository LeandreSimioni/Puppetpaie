//! LES CONVENTIONS QUE LE LOGICIEL VISE (`conventions-visees.json`) : celles que l'editeur veut porter, dans l'ordre ou
//! l'accueil de puppetpaie.fr les montre, chacune son IDCC et son nom. C'est une decision d'editeur, et elle seule s'ecrit
//! ici : qu'une convention soit prise en charge se lit au texte que le logiciel envoie (`texte_de_convention::envoye_sous`,
//! la route `conventions-prises`).

use serde::Deserialize;
use socle::echec::R;
use socle::fichiers::{dossier_du_code, CheminRelatif};

use crate::fiche::Idcc;

/// Le fichier des conventions visees, dans les donnees livrees.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("conventions-visees.json");

const ILLISIBLE: &str = "Les conventions visées livrées avec le logiciel ne se lisent pas : le signaler au développeur.";

/// `conventions-visees.json` : ses notes, puis les conventions, dans leur ordre.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseDesConventionsVisees {
    #[serde(rename = "quoi")]
    _quoi: String,
    #[serde(rename = "note")]
    _note: String,
    conventions: Vec<ConventionVisee>,
}

/// UNE CONVENTION QUE LE LOGICIEL VISE : son IDCC, et son nom tel que l'accueil de puppetpaie.fr l'ecrit.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConventionVisee {
    pub idcc: Idcc,
    pub nom: String,
}

/// LES CONVENTIONS VISEES, dans l'ordre du fichier ; une convention ecrite deux fois le refuse.
pub fn visees() -> R<Vec<ConventionVisee>> {
    let b: BaseDesConventionsVisees = socle::forme::lire_fichier(&BASE.dans(&dossier_du_code()), ILLISIBLE)?;
    for (i, c) in b.conventions.iter().enumerate() {
        if b.conventions[..i].iter().any(|a| a.idcc == c.idcc) {
            return Err(socle::echec::refus(format!("{} La convention {} y est deux fois.", ILLISIBLE, c.idcc)));
        }
    }
    Ok(b.conventions)
}
