//! LES MOTS ET LES NOTIONS DE LA PAIE : en quel type du logiciel un nom se traduit (`type`, dans `langue/mots.json`). La liste des
//! types est celle du logiciel, et elle est fermee (`socle::grandeurs::TypeDUnMot`).

use crate::arbre::{Arbre, Operation};
use crate::lecture::{GROUPE, TERME};
use crate::langue::Langue;
use socle::grandeurs::TypeDUnMot;

/// Une facon de dire une notion : le mot au coeur, et tous les mots.
#[derive(Debug)]
pub struct Facon {
    notion: TypeDUnMot,
    dite: String,
    coeur: String,
    mots: Vec<String>,
}

/// Ce qu'un nom designe, et les mots qu'il dit en plus (« verse pendant le contrat »).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Designation {
    pub notion: TypeDUnMot,
    pub en_plus: Vec<String>,
}

/// Le mot au coeur de ce qui est nomme, ou de ce qu'un nombre compte : « le nombre de cachets ».
pub(crate) fn coeur(nom: &Arbre) -> Option<&str> {
    nom.compte().or_else(|| nom.coeur())
}

pub(crate) fn mots(nom: &Arbre) -> Vec<String> {
    let mut mots: Vec<String> = nom.to_string().replace(['[', ']'], "").split(' ').map(ToString::to_string).collect();
    mots.sort_unstable();
    mots
}

/// Les facons de dire chaque type : les mots du vocabulaire qui le portent.
pub(crate) fn lues(langue: &Langue, types: Vec<(TypeDUnMot, String)>) -> Result<Vec<Facon>, String> {
    if let Some(n) = TypeDUnMot::tous().find(|n| !types.iter().any(|(t, _)| t == n)) {
        return Err(format!("mots.json : aucun mot ne dit le type {:?}", n));
    }
    let mut facons: Vec<Facon> = Vec::new();
    for (notion, dite) in types {
        let nom = langue.lit_comme(&dite, GROUPE).or_else(|| langue.lit_comme(&dite, TERME)).ok_or_else(|| format!("mots.json : « {} » n'est pas un nom du vocabulaire", dite))?;
        let coeur = coeur(&nom).ok_or_else(|| format!("mots.json : « {} » ne nomme rien", dite))?.to_string();
        let mots = mots(&nom);
        if let Some(f) = facons.iter().find(|f| f.mots == mots) {
            if f.notion == notion {
                continue;
            }
            return Err(format!("mots.json : « {} » se dit deux fois ({:?}, {:?})", dite, f.notion, notion));
        }
        facons.push(Facon { notion, dite, coeur, mots });
    }
    Ok(facons)
}

impl Langue {
    /// La condition qu'un fait demande : « en cas de faute grave », « le salarié est cadre ».
    fn condition(&self, fait: &Arbre) -> Result<Option<Designation>, String> {
        let dite = match fait {
            Arbre::Fait(Operation::Pour, p) => p.first(),
            Arbre::Fait(Operation::Est, p) => p.get(1),
            _ => None,
        };
        Ok(dite.map(|d| self.designe(d)).transpose()?.flatten().filter(|d| matches!(d.notion, TypeDUnMot::Condition(_))))
    }

    /// La notion que ce nom designe : la facon la plus precise l'emporte ; deux facons aussi precises se refusent.
    pub fn designe(&self, nom: &Arbre) -> Result<Option<Designation>, String> {
        if matches!(nom, Arbre::Fait(Operation::Pour | Operation::Est, _)) {
            return self.condition(nom);
        }
        if !matches!(nom, Arbre::Mot(..) | Arbre::Fait(Operation::Avec | Operation::De | Operation::Ce | Operation::Nombre, _)) {
            return Ok(None);
        }
        let dits = mots(nom);
        let plus_precise = |f: &&Facon| f.mots.len();
        let possibles: Vec<&Facon> = self.notions.iter().filter(|f| coeur(nom) == Some(&f.coeur) && f.mots.iter().all(|m| dits.contains(m))).collect();
        let Some(f) = possibles.iter().copied().max_by_key(plus_precise) else { return Ok(None) };
        if let Some(autre) = possibles.iter().find(|a| a.notion != f.notion && a.mots.len() == f.mots.len()) {
            return Err(format!("« {} » désigne deux notions : « {} » et « {} »", nom, f.dite, autre.dite));
        }
        Ok(Some(Designation { notion: f.notion, en_plus: dits.into_iter().filter(|m| !f.mots.contains(m)).collect() }))
    }
}
