//! LES MOTS ET LES NOTIONS DE LA PAIE : en quel type du logiciel un nom se traduit (`langue/notions.json`). La liste des
//! types est celle du logiciel, et elle est fermee (`socle::grandeurs::Notion`).

use crate::arbre::{Arbre, Operation};
use crate::lecture::GROUPE;
use crate::langue::Langue;
use serde::Deserialize;
use socle::grandeurs::Notion;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NotionEcrite {
    notion: Notion,
    dit: Vec<String>,
}

/// Une facon de dire une notion : le mot au coeur, et tous les mots.
#[derive(Debug)]
pub struct Facon {
    notion: Notion,
    dite: String,
    coeur: String,
    mots: Vec<String>,
}

/// Ce qu'un nom designe, et les mots qu'il dit en plus (« verse pendant le contrat »).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Designation {
    pub notion: Notion,
    pub en_plus: Vec<String>,
}

fn mots(nom: &Arbre) -> Vec<String> {
    let mut mots: Vec<String> = nom.to_string().replace(['[', ']'], "").split(' ').map(ToString::to_string).collect();
    mots.sort_unstable();
    mots
}

pub(crate) fn lues(langue: &Langue, json: &str) -> Result<Vec<Facon>, String> {
    let ecrites: Vec<NotionEcrite> = serde_json::from_str(json).map_err(|e| format!("notions.json : {}", e))?;
    if let Some(n) = Notion::TOUTES.iter().find(|n| ecrites.iter().filter(|e| e.notion == **n && !e.dit.is_empty()).count() != 1) {
        return Err(format!("notions.json : {:?} se dit une fois, par un mot au moins", n));
    }
    let mut facons: Vec<Facon> = Vec::new();
    for (notion, dite) in ecrites.into_iter().flat_map(|e| e.dit.into_iter().map(move |d| (e.notion, d))) {
        let nom = langue.lit_comme(&dite, GROUPE).ok_or_else(|| format!("notions.json : « {} » n'est pas un nom du vocabulaire", dite))?;
        let coeur = nom.coeur().ok_or_else(|| format!("notions.json : « {} » ne nomme rien", dite))?.to_string();
        let mots = mots(&nom);
        if let Some(f) = facons.iter().find(|f| f.mots == mots) {
            return Err(format!("notions.json : « {} » se dit deux fois ({:?}, {:?})", dite, f.notion, notion));
        }
        facons.push(Facon { notion, dite, coeur, mots });
    }
    Ok(facons)
}

impl Langue {
    /// La notion que ce nom designe : la facon la plus precise l'emporte ; deux facons aussi precises se refusent.
    pub fn designe(&self, nom: &Arbre) -> Result<Option<Designation>, String> {
        if !matches!(nom, Arbre::Mot(..) | Arbre::Fait(Operation::Avec | Operation::De | Operation::Ce, _)) {
            return Ok(None);
        }
        let dits = mots(nom);
        let plus_precise = |f: &&Facon| f.mots.len();
        let possibles: Vec<&Facon> = self.notions.iter().filter(|f| nom.coeur() == Some(&f.coeur) && f.mots.iter().all(|m| dits.contains(m))).collect();
        let Some(f) = possibles.iter().copied().max_by_key(plus_precise) else { return Ok(None) };
        if let Some(autre) = possibles.iter().find(|a| a.notion != f.notion && a.mots.len() == f.mots.len()) {
            return Err(format!("« {} » désigne deux notions : « {} » et « {} »", nom, f.dite, autre.dite));
        }
        Ok(Some(Designation { notion: f.notion, en_plus: dits.into_iter().filter(|m| !f.mots.contains(m)).collect() }))
    }
}
