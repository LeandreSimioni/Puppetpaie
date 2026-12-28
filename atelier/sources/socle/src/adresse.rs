//! L'adresse d'un service ou d'un texte (`Url`) : une valeur, que le reseau (`disque::garde_reseau`) joint.

use crate::echec::{Echec, R};

/// UNE ADRESSE que le moteur appelle ou montre : un service (Google, net-entreprises, l'Urssaf, le serveur du filet, un
/// depot des mises a jour), un texte (Legifrance, le CASC-SVP). Elle commence par `http://` ou `https://` : c'est tout ce
/// que le code en sait (la RFC 3986 n'est pas deposee). Elle s'ecrit et s'envoie au caractere pres telle qu'on l'a lue ;
/// une adresse que le code compose se fait par `joindre`, une que le moteur ecrit en Rust par `du_moteur`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Url(std::borrow::Cow<'static, str>);

crate::designations!(Url);

/// `texte` commence-t-il par `prefixe` ? (utilisable a la compilation)
const fn commence_par(texte: &[u8], prefixe: &[u8]) -> bool {
    if texte.len() < prefixe.len() {
        return false;
    }
    let mut i = 0;
    while i < prefixe.len() {
        if texte[i] != prefixe[i] {
            return false;
        }
        i += 1;
    }
    true
}

impl Url {
    /// Une adresse que le moteur ecrit en Rust ; une autre forme ne compile pas (dans une constante).
    pub const fn du_moteur(texte: &'static str) -> Url {
        assert!(commence_par(texte.as_bytes(), b"http://") || commence_par(texte.as_bytes(), b"https://"), "une adresse commence par http:// ou https://");
        Url(std::borrow::Cow::Borrowed(texte))
    }

    /// L'adresse `texte`, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> R<Url> {
        if !(texte.starts_with("http://") || texte.starts_with("https://")) {
            return Err(crate::refus!("{} n'est pas une adresse : elle commence par http:// ou https://.", crate::fichiers::repr(texte)));
        }
        Ok(Url(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// L'adresse suivie de `suite`, telle quelle (`/drive/v3/files`, `?q=…`) : le debut ne change pas.
    pub fn joindre(&self, suite: &str) -> Url {
        Url(std::borrow::Cow::Owned(format!("{}{}", self.0, suite)))
    }

    /// L'adresse telle qu'ecrite.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Url {
    type Error = Echec;
    fn try_from(s: String) -> R<Url> {
        Url::lire(&s)
    }
}

impl From<Url> for String {
    fn from(u: Url) -> String {
        u.0.into_owned()
    }
}
