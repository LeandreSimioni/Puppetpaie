//! LA REGLE BRANCHEE : elle recoit des grandeurs de la paie et en rend une, chacune dans son type. Un nom de sa phrase qui n'est
//! aucune de celles-la se refuse quand la regle se branche, avant tout calcul.

use crate::arbre::{Arbre, Operation};
use crate::calcul::{calcule, comptee_en, Connu, Reponse, LE_JOUR};
use crate::langue::Langue;
use crate::lecture::Lecture;
use crate::reecritures;
use rust_decimal::Decimal;
use socle::date::Jour;
use socle::grandeurs::{ecrit::texte, Grandeur, Nommee, Taux, TypeDUnMot, ValeurDUnMot};
use std::collections::BTreeMap;
use std::marker::PhantomData;

/// Ce qu'un endroit de la paie donne a sa regle.
pub trait Donne {
    fn notions() -> Vec<TypeDUnMot>;
    fn valeurs(&self) -> Vec<(TypeDUnMot, ValeurDUnMot)>;
}

macro_rules! ensemble {
    ($($t:ident $i:tt),*) => {
        impl<$($t: Nommee),*> Donne for ($($t,)*) {
            fn notions() -> Vec<TypeDUnMot> {
                vec![$($t::TYPE),*]
            }
            fn valeurs(&self) -> Vec<(TypeDUnMot, ValeurDUnMot)> {
                vec![$(($t::TYPE, self.$i.valeur())),*]
            }
        }
    };
}

ensemble!(A 0);
ensemble!(A 0, B 1);
ensemble!(A 0, B 1, C 2);
ensemble!(A 0, B 1, C 2, D 3);

/// Un texte lu, qui recoit `E` et rend `S`.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound = "", deny_unknown_fields)]
pub struct Branchee<E, S> {
    lues: Vec<Lecture>,
    /// Ce que chaque nom de la regle designe.
    noms: BTreeMap<String, TypeDUnMot>,
    rendu: String,
    #[serde(skip)]
    va: PhantomData<fn(E) -> S>,
}

impl<E: Donne, S: Nommee + Grandeur> Branchee<E, S> {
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

    /// La regle qu'un texte cite donne a cet endroit : lue de sa reecriture s'il en a une, et prete a partir avec le logiciel.
    pub fn fabriquee(langue: &Langue, citation: &str) -> Result<String, String> {
        let regle = Self::de(langue, &reecritures::a_lire(citation)?)?;
        serde_json::to_string(&regle).map_err(|e| e.to_string())
    }

    /// La meme, de la source d'une donnee livree : `ou`, son chemin (« /indemnite/source »).
    pub fn de_la_donnee(langue: &Langue, donnee: &str, ou: &str) -> Result<String, String> {
        let donnee: serde_json::Value = serde_json::from_str(donnee).map_err(|e| e.to_string())?;
        let citation = donnee.pointer(&format!("{}/citation", ou)).and_then(|c| c.as_str()).ok_or_else(|| format!("{} : aucun texte n'y est cité", ou))?;
        Self::fabriquee(langue, citation).map_err(|e| format!("{} : {}", ou, e))
    }

    /// La meme, relue par le logiciel.
    pub fn livree(ecrite: &str) -> Result<Branchee<E, S>, String> {
        serde_json::from_str(ecrite).map_err(|e| e.to_string())
    }

    /// Son pourcentage, quand elle n'est que « N % de » ce qu'elle recoit.
    pub fn pourcentage(&self) -> Option<Taux> {
        use Operation as O;
        let mut dites = self.lues.iter().filter_map(|l| match &l.regle {
            Arbre::Fait(O::Egal, p) if p[0].to_string() == self.rendu => Some(&p[1]),
            _ => None,
        });
        let (Some(Arbre::Fait(O::Fois, p)), None) = (dites.next(), dites.next()) else { return None };
        match (&p[0], self.noms.contains_key(&p[1].to_string())) {
            (Arbre::Fait(O::Divise, q), true) if q[1] == Arbre::Nombre(Decimal::ONE_HUNDRED) => match &q[0] {
                Arbre::Nombre(n) => dans_son_type(*n).ok(),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn calcule(&self, donne: &E, le_jour: &Jour) -> Result<S, String> {
        let faute = |e: rust_decimal::Error| e.to_string();
        let mut ici = DeCetEndroit::default();
        ici.valeurs.insert(LE_JOUR.to_string(), le_jour.aaaammjj().parse().map_err(faute)?);
        for (notion, v) in donne.valeurs() {
            for nom in self.noms.iter().filter(|(_, n)| **n == notion).map(|(nom, _)| nom.clone()) {
                match &v {
                    ValeurDUnMot::OuiNon(oui) => {
                        ici.faits.insert(nom, *oui);
                    }
                    ValeurDUnMot::Nombre(v) => {
                        ici.valeurs.insert(nom, v.parse().map_err(faute)?);
                    }
                    ValeurDUnMot::Mois(v) => {
                        ici.valeurs.insert(comptee_en(&nom, "mois"), v.parse().map_err(faute)?);
                    }
                }
            }
        }
        let rendues = calcule(&self.lues, &ici)?;
        match rendues.iter().find(|(nom, _)| *nom == self.rendu) {
            Some((_, Reponse::Valeur(v))) => dans_son_type(*v),
            _ => Err(format!("la règle ne donne pas « {} » ici", self.rendu)),
        }
    }
}

fn dans_son_type<G: Grandeur>(v: Decimal) -> Result<G, String> {
    texte::deserialize(serde::de::value::StringDeserializer::<serde::de::value::Error>::new(v.to_string())).map_err(|e| e.to_string())
}

#[derive(Default)]
struct DeCetEndroit {
    valeurs: BTreeMap<String, Decimal>,
    faits: BTreeMap<String, bool>,
}

impl Connu for DeCetEndroit {
    fn valeur(&self, nom: &str) -> Option<Decimal> {
        self.valeurs.get(nom).copied()
    }
    fn fait(&self, nom: &str) -> Option<bool> {
        self.faits.get(nom).copied()
    }
    fn liste(&self, _: &str) -> Option<Vec<String>> {
        None
    }
    fn article(&self, _: &str) -> Option<&[Lecture]> {
        None
    }
}
