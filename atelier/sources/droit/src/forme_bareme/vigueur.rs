//! LES LIGNES DU BAREME LIVRE QUI NE VALENT PAS TOUJOURS : une ligne dit ce qui la fait valoir (un taux de la table, un seuil
//! de SMIC), qui porte deja sa date et son texte ; elle ne redit pas la date.

use super::reduction::{SeuilDeSmic, SeuilsDeSmic};
use super::taux::NomDeTaux;
use super::LECTURE;
use serde::de::{DeserializeSeed, Error, IgnoredAny, IntoDeserializer, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// CE QUI FAIT VALOIR UNE LIGNE, nomme par la ligne : `{"taux": "sante_travail_tranche_a"}`, `{"seuil_de_smic": "maladie"}`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CeQuiVaut {
    Taux(NomDeTaux),
    SeuilDeSmic(SeuilDeSmic),
}

impl CeQuiVaut {
    /// Son texte lui donne-t-il une valeur au jour de la lecture en cours ?
    fn vaut<E: Error>(&self) -> Result<bool, E> {
        match self {
            CeQuiVaut::Taux(nom) => super::taux::en_vigueur(nom),
            CeQuiVaut::SeuilDeSmic(seuil) => seuil_en_vigueur(*seuil),
        }
    }
}

/// UNE LIGNE, OU UNE LIGNE SOUS CONDITION : `{"tant_que_vaut": …, "ligne": {…}}`, `{"tant_que_ne_vaut_pas": …, "ligne": {…}}`. Hors
/// de ses jours, la ligne n'existe pas et ne se decode pas (`None`) : les taux qu'elle nomme peuvent n'avoir aucune valeur.
struct SousCondition<T>(Option<T>);

const TANT_QUE_VAUT: &str = "tant_que_vaut";
const TANT_QUE_NE_VAUT_PAS: &str = "tant_que_ne_vaut_pas";
const LIGNE: &str = "ligne";

impl<'de, T: Deserialize<'de>> Deserialize<'de> for SousCondition<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Lecteur<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Lecteur<T> {
            type Value = SousCondition<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("une ligne du barème, ou « tant_que_vaut » et sa « ligne »")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
                let premiere = m.next_key::<String>()?;
                let attendu = match premiere.as_deref() {
                    Some(TANT_QUE_VAUT) => true,
                    Some(TANT_QUE_NE_VAUT_PAS) => false,
                    _ => return T::deserialize(serde::de::value::MapAccessDeserializer::new(Reprise { premiere, m })).map(|l| SousCondition(Some(l))),
                };
                let vaut = m.next_value::<CeQuiVaut>()?.vaut::<A::Error>()? == attendu;
                match m.next_key::<String>()?.as_deref() {
                    Some(LIGNE) => {}
                    _ => return Err(A::Error::missing_field(LIGNE)),
                }
                let ligne = match vaut {
                    true => Some(m.next_value()?),
                    false => m.next_value::<IgnoredAny>().map(|_| None)?,
                };
                match m.next_key::<String>()? {
                    None => Ok(SousCondition(ligne)),
                    Some(autre) => Err(A::Error::custom(format!("clé inconnue après la « ligne » : « {} »", autre))),
                }
            }
        }
        d.deserialize_map(Lecteur(std::marker::PhantomData))
    }
}

/// Un objet dont la premiere cle est deja lue, et rendue a qui le lit.
struct Reprise<A> {
    premiere: Option<String>,
    m: A,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for Reprise<A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, A::Error> {
        match self.premiere.take() {
            Some(cle) => seed.deserialize(cle.into_deserializer()).map(Some),
            None => self.m.next_key_seed(seed),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, A::Error> {
        self.m.next_value_seed(seed)
    }
}

/// Les lignes d'une liste, celles qui valent au jour de la lecture.
pub(super) fn lignes<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<SousCondition<T>>::deserialize(d)?.into_iter().filter_map(|l| l.0).collect())
}

/// Les lignes d'une liste facultative (`lignes`).
pub(super) fn lignes_facultatives<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Vec<T>>, D::Error> {
    Ok(Option::<Vec<SousCondition<T>>>::deserialize(d)?.map(|l| l.into_iter().filter_map(|l| l.0).collect()))
}

/// Les lignes d'une section facultative, chacune sous sa cle (`lignes`).
pub(super) fn section_facultative<'de, D: Deserializer<'de>, K: Deserialize<'de> + Ord, T: Deserialize<'de>>(d: D) -> Result<Option<BTreeMap<K, T>>, D::Error> {
    Ok(Option::<BTreeMap<K, SousCondition<T>>>::deserialize(d)?.map(|s| s.into_iter().filter_map(|(cle, l)| l.0.map(|l| (cle, l))).collect()))
}

/// LES SEUILS DE SMIC DU BAREME LIVRE, lus avant ses lignes : la lecture en cours garde ceux du jour lu.
pub(super) fn seuils<'de, D: Deserializer<'de>>(d: D) -> Result<SeuilsDeSmic, D::Error> {
    let seuils = SeuilsDeSmic::deserialize(d)?;
    LECTURE.with(|l| {
        if let Some(l) = l.borrow_mut().as_mut() {
            l.seuils = Some(seuils.clone());
        }
    });
    Ok(seuils)
}

fn seuil_en_vigueur<E: Error>(seuil: SeuilDeSmic) -> Result<bool, E> {
    LECTURE.with(|l| match l.borrow().as_ref().and_then(|l| l.seuils.as_ref()) {
        Some(seuils) => Ok(seuils.du(seuil).is_some()),
        None => Err(E::custom("les seuils de SMIC se lisent avant les lignes qui les nomment")),
    })
}

/// LE SEUIL DE SMIC AU-DELA DUQUEL UNE COTISATION EST DUE, tant que son texte lui donne une valeur ; ensuite, aucun : elle
/// est due sans seuil.
pub(super) fn seuil_facultatif<'de, D: Deserializer<'de>>(d: D) -> Result<Option<SeuilDeSmic>, D::Error> {
    match Option::<SeuilDeSmic>::deserialize(d)? {
        Some(seuil) if super::taux::bareme_livre() && !seuil_en_vigueur::<D::Error>(seuil)? => Ok(None),
        dit => Ok(dit),
    }
}
