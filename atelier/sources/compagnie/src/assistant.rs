//! L'ASSISTANT DE LA COMPAGNIE (Configuration › Assistant) : s'il est branche, chez quel fournisseur et avec quel modele,
//! dans `config/assistant.json` ; sa cle d'API, dans le coffre (`Coffre::cle_de_l_assistant`). Sans ce fichier, il ne l'est
//! pas : c'est la compagnie qui le branche.

use std::path::Path;

use envois::assistant::{Chez, Fournisseur};
use serde::{Deserialize, Serialize};
use socle::echec::R;
use socle::fichiers::CheminRelatif;

const FICHIER: CheminRelatif = CheminRelatif::du_moteur("config/assistant.json");

/// LES REGLAGES DE L'ASSISTANT.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reglages {
    /// « Connecter un LLM à la machine ».
    pub actif: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fournisseur: Option<Fournisseur>,
    /// L'adresse de l'API d'un autre fournisseur que ceux connus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adresse: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modele: Option<String>,
    /// Les modeles que le fournisseur donnait a la cle quand elle s'est enregistree : le choix de l'ecran.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modeles: Vec<String>,
}

impl Reglages {
    /// Ou vont ses demandes ; aucun fournisseur choisi : nulle part.
    pub fn chez(&self) -> R<Option<Chez>> {
        self.fournisseur.map(|f| Chez::de(f, self.adresse.as_deref())).transpose()
    }
}

/// Les reglages de la compagnie `racine` ; aucun fichier : l'assistant n'est pas branche.
pub fn reglages(racine: &Path) -> R<Reglages> {
    let chemin = FICHIER.dans(racine);
    if !disque::fichiers::existe_lu(&chemin)? {
        return Ok(Reglages::default());
    }
    disque::forme::lire_fichier(&chemin, "Les réglages de l'assistant ne se lisent pas.")
}

pub fn ecrire(racine: &Path, r: &Reglages) -> R<()> {
    disque::ecriture::ecrire_json(&FICHIER.dans(racine), r, 2)
}
