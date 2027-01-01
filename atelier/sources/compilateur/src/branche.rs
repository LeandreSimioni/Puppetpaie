//! LA REGLE BRANCHEE : elle recoit des grandeurs de la paie et en rend une, chacune dans son type. Un nom de sa phrase qui n'est
//! aucune de celles-la se refuse quand la regle se branche, avant tout calcul.

use crate::arbre::Arbre;
use crate::calcul::{calcule, Connu, Reponse, LE_JOUR};
use crate::langue::Langue;
use crate::lecture::Lecture;
use rust_decimal::Decimal;
use socle::date::Jour;
use socle::grandeurs::{ecrit::texte, Nommee, TypeDUnMot};
use std::collections::BTreeMap;
use std::marker::PhantomData;

/// Ce qu'un endroit de la paie donne a sa regle.
pub trait Donne {
    fn notions() -> Vec<TypeDUnMot>;
    fn valeurs(&self) -> Vec<(TypeDUnMot, String)>;
}

macro_rules! ensemble {
    ($($t:ident $i:tt),*) => {
        impl<$($t: Nommee),*> Donne for ($($t,)*) {
            fn notions() -> Vec<TypeDUnMot> {
                vec![$($t::TYPE),*]
            }
            fn valeurs(&self) -> Vec<(TypeDUnMot, String)> {
                vec![$(($t::TYPE, texte::dit(self.$i))),*]
            }
        }
    };
}

ensemble!(A 0);
ensemble!(A 0, B 1);
ensemble!(A 0, B 1, C 2);
ensemble!(A 0, B 1, C 2, D 3);

/// Un texte lu, qui recoit `E` et rend `S`.
#[derive(Debug)]
pub struct Branchee<E, S> {
    lues: Vec<Lecture>,
    /// Ce que chaque nom de la regle designe.
    noms: BTreeMap<String, TypeDUnMot>,
    rendu: String,
    va: PhantomData<fn(E) -> S>,
}

impl<E: Donne, S: Nommee> Branchee<E, S> {
    pub fn de(langue: &Langue, texte: &str) -> Result<Branchee<E, S>, String> {
        let lues = langue.lit(texte).map_err(|e| format!("« {} » ne se lit pas : {:?}", texte, e))?;
        let seule = |nom: &Arbre| -> Result<Option<TypeDUnMot>, String> {
            match langue.designe(nom)? {
                Some(d) if d.en_plus.is_empty() => Ok(Some(d.notion)),
                Some(d) => Err(format!("« {} » dit plus que {:?} : {}", nom, d.notion, d.en_plus.join(", "))),
                None => Ok(None),
            }
        };
        let sujets: Vec<&Arbre> = lues.iter().filter_map(|l| l.regle.sujet()).collect();
        let mut rendus: Vec<String> = Vec::new();
        for s in &sujets {
            if seule(s)? == Some(S::TYPE) && !rendus.contains(&s.to_string()) {
                rendus.push(s.to_string());
            }
        }
        let [rendu] = &rendus[..] else { return Err(format!("« {} » ne dit pas une fois {:?}", texte, S::TYPE)) };
        let mut noms = BTreeMap::new();
        for l in &lues {
            for nom in l.regle.noms_demandes() {
                let dit = nom.to_string();
                if sujets.contains(&&nom) || dit == LE_JOUR {
                    continue;
                }
                let notion = seule(&nom)?.filter(|n| E::notions().contains(n)).ok_or_else(|| format!("« {} » n'est rien de ce que cet endroit de la paie donne ({:?})", dit, E::notions()))?;
                noms.insert(dit, notion);
            }
        }
        let rendu = rendu.clone();
        Ok(Branchee { lues, noms, rendu, va: PhantomData })
    }

    pub fn calcule(&self, donne: &E, le_jour: &Jour) -> Result<S, String> {
        let faute = |e: rust_decimal::Error| e.to_string();
        let mut valeurs: BTreeMap<String, Decimal> = BTreeMap::new();
        valeurs.insert(LE_JOUR.to_string(), le_jour.aaaammjj().parse().map_err(faute)?);
        for (notion, v) in donne.valeurs() {
            let v: Decimal = v.parse().map_err(faute)?;
            valeurs.extend(self.noms.iter().filter(|(_, n)| **n == notion).map(|(nom, _)| (nom.clone(), v)));
        }
        let rendues = calcule(&self.lues, &DeCetEndroit(valeurs))?;
        match rendues.iter().find(|(nom, _)| *nom == self.rendu) {
            Some((_, Reponse::Valeur(v))) => texte::deserialize(serde::de::value::StringDeserializer::<serde::de::value::Error>::new(v.to_string())).map_err(|e| e.to_string()),
            _ => Err(format!("la règle ne donne pas « {} » ici", self.rendu)),
        }
    }
}

struct DeCetEndroit(BTreeMap<String, Decimal>);

impl Connu for DeCetEndroit {
    fn valeur(&self, nom: &str) -> Option<Decimal> {
        self.0.get(nom).copied()
    }
    fn fait(&self, _: &str) -> Option<bool> {
        None
    }
    fn liste(&self, _: &str) -> Option<Vec<String>> {
        None
    }
    fn article(&self, _: &str) -> Option<&[Lecture]> {
        None
    }
}
