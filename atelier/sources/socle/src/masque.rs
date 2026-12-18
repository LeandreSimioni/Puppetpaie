//! LE MASQUE DE CE QUI PART A L'EDITEUR (regle de fond 9) : un texte qu'une personne a tape, ou qu'une piece porte,
//! part avec sa forme et rien d'autre. Toute lettre devient `X`, tout chiffre `9` ; la ponctuation, les blancs et la
//! longueur restent, pour que l'editeur voie la forme qui a fait tomber le lecteur (un point, une virgule, un mot de
//! trop). Un code de rubrique DSN (`S21.G00.40.001`) reste, et les mots d'un vocabulaire donne (ceux de la table de
//! lecture des bulletins, `routes::importation::incident`), parce qu'ils ne designent personne. Le seul masque : la
//! charge d'une route (`routes::enveloppe::Charge::a_noter`), ce qu'une phrase de refus cite
//! (`forme::PhraseQuiCite::masquee`) et la memoire des echecs (`echec::noter_et`) passent par lui.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;

use crate::texte::sans_accent;

/// Un code de rubrique DSN, ou un mot (lettres et chiffres d'un seul tenant).
pub fn jeton() -> &'static Regex {
    static J: OnceLock<Regex> = OnceLock::new();
    J.get_or_init(|| Regex::new(r"S\d{2}\.G\d{2}\.\d{2}(?:\.\d{3})?|[\p{L}\p{N}]+").expect("motif d'un mot"))
}

/// Un mot tel que le vocabulaire le compare : en capitales, sans accent.
pub fn plie(mot: &str) -> String {
    sans_accent(mot).to_uppercase()
}

/// Le texte masque, sauf les codes de rubrique DSN et les mots du vocabulaire.
pub fn masquer_avec(texte: &str, vocabulaire: &HashSet<String>) -> String {
    let mut sortie = String::with_capacity(texte.len());
    let mut fin = 0;
    for m in jeton().find_iter(texte) {
        sortie.push_str(&texte[fin..m.start()]);
        let mot = m.as_str();
        let garde = (mot.starts_with('S') && mot.contains(".G")) || (mot.chars().all(char::is_alphabetic) && vocabulaire.contains(&plie(mot)));
        if garde {
            sortie.push_str(mot);
        } else {
            sortie.extend(mot.chars().map(|c| if c.is_numeric() { '9' } else { 'X' }));
        }
        fin = m.end();
    }
    sortie.push_str(&texte[fin..]);
    sortie
}

/// Le texte masque tout entier : aucun vocabulaire ne garde un mot (un texte libre tape dans une case, une valeur
/// qu'une fiche porte et ne lit pas, ce qu'une phrase de refus cite).
pub fn masquer(texte: &str) -> String {
    masquer_avec(texte, &HashSet::new())
}

// ======================================================================================= une forme pour l'editeur

/// LE NOM DE CE QUI S'ECRIT DEJA MASQUE (`forme::PhraseMasquee`, `forme::ObjetMasque`, `DetailMasque`) : une forme qui
/// le porte et qui part a l'editeur (`DetailMasque::de`) le prend tel quel.
pub const DEJA_MASQUE: &str = "socle::masque::DejaMasque";

/// LE NOM DE CE QUI PART EN CLAIR : un champ d'une forme dont le type est en clair (un mois, un code, une convention : ce
/// que `forme::Citable` dit en clair) s'ecrit par `en_clair`, et `DetailMasque::de` le prend tel quel. En JSON, rien ne
/// change : `serde_json` ecrit une structure a un champ comme ce champ.
pub const EN_CLAIR: &str = "socle::masque::EnClair";

/// `#[serde(serialize_with = "socle::masque::en_clair")]` : le champ, en clair a travers le masque (`EN_CLAIR`).
pub fn en_clair<T: serde::Serialize + ?Sized, S: serde::Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_newtype_struct(EN_CLAIR, v)
}

/// Le nom sous lequel un nombre ecrit en son texte (`serde_json`, `arbitrary_precision` ; un `Decimal`) se serialise.
const NOMBRE_EN_TEXTE: &str = "$serde_json::private::Number";

/// UNE FORME TELLE QU'ELLE PART A L'EDITEUR (le detail d'un incident, ce qu'un refus porte a part) : seul le masque la
/// fait (`de`). Son type dit ce qui reste en clair : les nombres et les oui-non, les noms des champs et des variantes
/// (ecrits dans le code), et ce qui est deja masque (`DEJA_MASQUE`) ; chaque texte, et chaque cle d'une table (un nom
/// peut ranger des fiches), ne garde que sa forme (`masquer`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DetailMasque(serde_json::Value);

thread_local! {
    /// Vrai le temps d'ecrire le detail d'un incident (`DetailMasque::de`) : une donnee personnelle y dit le nom de son
    /// type (`personnel::ecrite`).
    static EN_MASQUE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Ecrit-on le detail d'un incident (`EN_MASQUE`) ?
pub(crate) fn en_masque() -> bool {
    EN_MASQUE.get()
}

/// Le temps d'ecrire un detail (`EN_MASQUE`) : l'etat d'avant revient en sortant, panique comprise.
struct EnMasque(bool);

impl Drop for EnMasque {
    fn drop(&mut self) {
        EN_MASQUE.set(self.0);
    }
}

impl DetailMasque {
    /// La forme `v`, masquee par ses types : une donnee personnelle, le nom de son type (`personnel::ecrite`). Une forme
    /// qui refuse de s'ecrire part avec ce qu'elle a dit, masque.
    pub fn de<T: serde::Serialize + ?Sized>(v: &T) -> DetailMasque {
        let _remise = EnMasque(EN_MASQUE.replace(true));
        match v.serialize(Masqueur) {
            Ok(x) => DetailMasque(x),
            Err(ErreurDuMasque(m)) => DetailMasque(serde_json::Value::String(format!("la forme ne s'écrit pas : {}", masquer(&m)))),
        }
    }

    /// Aucun detail.
    pub fn rien() -> DetailMasque {
        DetailMasque(serde_json::Value::Null)
    }

    /// N'en porte-t-il aucun ?
    pub fn est_rien(&self) -> bool {
        self.0.is_null()
    }
}

impl serde::Serialize for DetailMasque {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_newtype_struct(DEJA_MASQUE, &self.0)
    }
}

/// Ce qu'une forme a dit en refusant de s'ecrire (`DetailMasque::de`).
#[derive(Debug)]
struct ErreurDuMasque(String);

impl std::fmt::Display for ErreurDuMasque {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ErreurDuMasque {}

impl serde::ser::Error for ErreurDuMasque {
    fn custom<T: std::fmt::Display>(m: T) -> ErreurDuMasque {
        ErreurDuMasque(m.to_string())
    }
}

use serde_json::Value;

/// Une valeur deja masquee, ecrite telle quelle.
fn telle_quelle<T: serde::Serialize + ?Sized>(v: &T) -> Result<Value, ErreurDuMasque> {
    serde_json::to_value(v).map_err(|e| ErreurDuMasque(e.to_string()))
}

/// Le serialiseur du masque (`DetailMasque::de`).
struct Masqueur;

struct Suite(Vec<Value>);
struct SuiteDeVariante(&'static str, Vec<Value>);
struct Table(serde_json::Map<String, Value>, Option<String>);
struct Champs {
    champs: serde_json::Map<String, Value>,
    nombre: bool,
}
struct ChampsDeVariante(&'static str, serde_json::Map<String, Value>);

impl serde::Serializer for Masqueur {
    type Ok = Value;
    type Error = ErreurDuMasque;
    type SerializeSeq = Suite;
    type SerializeTuple = Suite;
    type SerializeTupleStruct = Suite;
    type SerializeTupleVariant = SuiteDeVariante;
    type SerializeMap = Table;
    type SerializeStruct = Champs;
    type SerializeStructVariant = ChampsDeVariante;

    fn serialize_bool(self, v: bool) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Bool(v))
    }
    fn serialize_i8(self, v: i8) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_i16(self, v: i16) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_i32(self, v: i32) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_i64(self, v: i64) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_i128(self, v: i128) -> Result<Value, ErreurDuMasque> {
        telle_quelle(&v)
    }
    fn serialize_u8(self, v: u8) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_u16(self, v: u16) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_u32(self, v: u32) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_u64(self, v: u64) -> Result<Value, ErreurDuMasque> {
        Ok(Value::from(v))
    }
    fn serialize_u128(self, v: u128) -> Result<Value, ErreurDuMasque> {
        telle_quelle(&v)
    }
    fn serialize_f32(self, v: f32) -> Result<Value, ErreurDuMasque> {
        telle_quelle(&v)
    }
    fn serialize_f64(self, v: f64) -> Result<Value, ErreurDuMasque> {
        telle_quelle(&v)
    }
    fn serialize_char(self, v: char) -> Result<Value, ErreurDuMasque> {
        Ok(Value::String(masquer(&v.to_string())))
    }
    fn serialize_str(self, v: &str) -> Result<Value, ErreurDuMasque> {
        Ok(Value::String(masquer(v)))
    }
    fn serialize_bytes(self, v: &[u8]) -> Result<Value, ErreurDuMasque> {
        Ok(Value::String(masquer(&String::from_utf8_lossy(v))))
    }
    fn serialize_none(self) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Null)
    }
    fn serialize_some<T: serde::Serialize + ?Sized>(self, v: &T) -> Result<Value, ErreurDuMasque> {
        v.serialize(self)
    }
    fn serialize_unit(self) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Null)
    }
    fn serialize_unit_struct(self, _: &'static str) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Null)
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, variante: &'static str) -> Result<Value, ErreurDuMasque> {
        Ok(Value::String(variante.to_string()))
    }
    fn serialize_newtype_struct<T: serde::Serialize + ?Sized>(self, nom: &'static str, v: &T) -> Result<Value, ErreurDuMasque> {
        match nom == DEJA_MASQUE || nom == EN_CLAIR {
            true => telle_quelle(v),
            false => v.serialize(self),
        }
    }
    fn serialize_newtype_variant<T: serde::Serialize + ?Sized>(self, _: &'static str, _: u32, variante: &'static str, v: &T) -> Result<Value, ErreurDuMasque> {
        let mut o = serde_json::Map::new();
        o.insert(variante.to_string(), v.serialize(Masqueur)?);
        Ok(Value::Object(o))
    }
    fn serialize_seq(self, n: Option<usize>) -> Result<Suite, ErreurDuMasque> {
        Ok(Suite(Vec::with_capacity(n.unwrap_or(0))))
    }
    fn serialize_tuple(self, n: usize) -> Result<Suite, ErreurDuMasque> {
        Ok(Suite(Vec::with_capacity(n)))
    }
    fn serialize_tuple_struct(self, _: &'static str, n: usize) -> Result<Suite, ErreurDuMasque> {
        Ok(Suite(Vec::with_capacity(n)))
    }
    fn serialize_tuple_variant(self, _: &'static str, _: u32, variante: &'static str, n: usize) -> Result<SuiteDeVariante, ErreurDuMasque> {
        Ok(SuiteDeVariante(variante, Vec::with_capacity(n)))
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Table, ErreurDuMasque> {
        Ok(Table(serde_json::Map::new(), None))
    }
    fn serialize_struct(self, nom: &'static str, _: usize) -> Result<Champs, ErreurDuMasque> {
        Ok(Champs { champs: serde_json::Map::new(), nombre: nom == NOMBRE_EN_TEXTE })
    }
    fn serialize_struct_variant(self, _: &'static str, _: u32, variante: &'static str, _: usize) -> Result<ChampsDeVariante, ErreurDuMasque> {
        Ok(ChampsDeVariante(variante, serde_json::Map::new()))
    }
}

impl serde::ser::SerializeSeq for Suite {
    type Ok = Value;
    type Error = ErreurDuMasque;
    fn serialize_element<T: serde::Serialize + ?Sized>(&mut self, v: &T) -> Result<(), ErreurDuMasque> {
        self.0.push(v.serialize(Masqueur)?);
        Ok(())
    }
    fn end(self) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Array(self.0))
    }
}

impl serde::ser::SerializeTuple for Suite {
    type Ok = Value;
    type Error = ErreurDuMasque;
    fn serialize_element<T: serde::Serialize + ?Sized>(&mut self, v: &T) -> Result<(), ErreurDuMasque> {
        serde::ser::SerializeSeq::serialize_element(self, v)
    }
    fn end(self) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Array(self.0))
    }
}

impl serde::ser::SerializeTupleStruct for Suite {
    type Ok = Value;
    type Error = ErreurDuMasque;
    fn serialize_field<T: serde::Serialize + ?Sized>(&mut self, v: &T) -> Result<(), ErreurDuMasque> {
        serde::ser::SerializeSeq::serialize_element(self, v)
    }
    fn end(self) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Array(self.0))
    }
}

impl serde::ser::SerializeTupleVariant for SuiteDeVariante {
    type Ok = Value;
    type Error = ErreurDuMasque;
    fn serialize_field<T: serde::Serialize + ?Sized>(&mut self, v: &T) -> Result<(), ErreurDuMasque> {
        self.1.push(v.serialize(Masqueur)?);
        Ok(())
    }
    fn end(self) -> Result<Value, ErreurDuMasque> {
        let mut o = serde_json::Map::new();
        o.insert(self.0.to_string(), Value::Array(self.1));
        Ok(Value::Object(o))
    }
}

impl serde::ser::SerializeMap for Table {
    type Ok = Value;
    type Error = ErreurDuMasque;
    fn serialize_key<T: serde::Serialize + ?Sized>(&mut self, k: &T) -> Result<(), ErreurDuMasque> {
        // Une cle de table est une donnee (un nom peut ranger des fiches) : masquee comme un texte ; une variante, un
        // nombre, un oui-non restent ce qu'ils sont.
        self.1 = Some(match k.serialize(Masqueur)? {
            Value::String(t) => t,
            autre => autre.to_string(),
        });
        Ok(())
    }
    fn serialize_value<T: serde::Serialize + ?Sized>(&mut self, v: &T) -> Result<(), ErreurDuMasque> {
        let cle = self.1.take().ok_or_else(|| ErreurDuMasque("une valeur de table sans sa clé".to_string()))?;
        self.0.insert(cle, v.serialize(Masqueur)?);
        Ok(())
    }
    fn end(self) -> Result<Value, ErreurDuMasque> {
        Ok(Value::Object(self.0))
    }
}

impl serde::ser::SerializeStruct for Champs {
    type Ok = Value;
    type Error = ErreurDuMasque;
    fn serialize_field<T: serde::Serialize + ?Sized>(&mut self, nom: &'static str, v: &T) -> Result<(), ErreurDuMasque> {
        let x = match self.nombre {
            true => telle_quelle(v)?,
            false => v.serialize(Masqueur)?,
        };
        self.champs.insert(nom.to_string(), x);
        Ok(())
    }
    fn end(self) -> Result<Value, ErreurDuMasque> {
        match self.nombre {
            // Un nombre ecrit en son texte : il reste un nombre, en clair.
            true => match self.champs.into_iter().next() {
                Some((_, Value::String(t))) => serde_json::from_str(&t).map_err(|e| ErreurDuMasque(e.to_string())),
                Some((_, autre)) => Ok(autre),
                None => Ok(Value::Null),
            },
            false => Ok(Value::Object(self.champs)),
        }
    }
}

impl serde::ser::SerializeStructVariant for ChampsDeVariante {
    type Ok = Value;
    type Error = ErreurDuMasque;
    fn serialize_field<T: serde::Serialize + ?Sized>(&mut self, nom: &'static str, v: &T) -> Result<(), ErreurDuMasque> {
        self.1.insert(nom.to_string(), v.serialize(Masqueur)?);
        Ok(())
    }
    fn end(self) -> Result<Value, ErreurDuMasque> {
        let mut o = serde_json::Map::new();
        o.insert(self.0.to_string(), Value::Object(self.1));
        Ok(Value::Object(o))
    }
}
