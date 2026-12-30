//! L'IDENTIFIANT D'UNE CONVENTION COLLECTIVE.
use serde::{Deserialize, Deserializer, Serialize};
use socle::echec::R;

/// L'IDCC, L'IDENTIFIANT D'UNE CONVENTION COLLECTIVE : 4 chiffres (DSN, « Code convention collective applicable »,
/// S21.G00.40.017, et « Code convention collective principale », S21.G00.11.022, X [4,4] :
/// `logiciel/donnees/formats-dsn-base.json`). C'est la cle des tables par convention : il s'ecrit et se trie
/// comme son texte (quatre chiffres : l'ordre du texte est celui des nombres), et une table qu'il indexe s'ecrit dans
/// l'ordre de ses cles telles qu'ecrites. Une convention que le moteur nomme lui-meme est une constante (`du_moteur`).
///
/// IDCC : l'identifiant d'une convention collective : la notion « convention ». Quatre chiffres, il s'écrit et se trie
/// comme son texte ; la clé des tables par convention (minima, clauses, organismes, prévoyance, emplois, barème, plan
/// comptable) ; une convention que le moteur nomme est une constante (`Idcc::du_moteur` : `IDCC_3090`…,
/// `clauses::IDCC_CCNEAC`). Dans l'atelier, le suivi KALI d'une source, la fiche d'une convention que la veille garde,
/// l'IDCC que `releve-conventions` prend ; `minima::Convention`, `clauses::Convention`, `forme_bareme::Convention` sont
/// des formes de fichiers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Idcc(std::borrow::Cow<'static, str>);

impl Idcc {
    pub const LONGUEUR: usize = 4;

    /// L'identifiant `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<Idcc> {
        if texte.len() == Self::LONGUEUR && texte.bytes().all(|b| b.is_ascii_digit()) {
            Ok(Idcc(std::borrow::Cow::Owned(texte.to_string())))
        } else {
            Err(socle::refus!(
                "« {texte} » n'est pas un IDCC : une convention collective se dit en {max} chiffres, 3090 par exemple \
(DSN, S21.G00.40.017). Corrigez-le",
                texte = texte,
                max = Self::LONGUEUR
            ))
        }
    }

    /// UNE CONVENTION QUE LE MOTEUR NOMME, ecrite en Rust : une constante (`const X: Idcc = Idcc::du_moteur("…")`),
    /// dont le compilateur refuse un texte qui n'est pas fait de quatre chiffres.
    pub const fn du_moteur(texte: &'static str) -> Idcc {
        let octets = texte.as_bytes();
        assert!(octets.len() == Self::LONGUEUR, "un IDCC a quatre chiffres");
        let mut i = 0;
        while i < octets.len() {
            assert!(octets[i].is_ascii_digit(), "un IDCC a quatre chiffres");
            i += 1;
        }
        Idcc(std::borrow::Cow::Borrowed(texte))
    }
}

impl Idcc {
    /// Le texte saisi `texte` dans sa forme, avant d'etre lu.
    pub fn rangee(texte: &str) -> String {
        socle::texte::sans_blancs(texte)
    }

    /// Ce qui refuse `texte` a la saisie ; rien pour un texte vide.
    pub fn faute(texte: &str) -> Option<String> {
        if texte.is_empty() {
            return None;
        }
        Idcc::lire(texte).err().map(|e| e.phrase)
    }
}

impl AsRef<str> for Idcc {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for Idcc {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Idcc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Idcc {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Idcc::lire(&socle::forme::range_si_saisi(String::deserialize(d)?, Idcc::rangee)).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

impl socle::valeur_de_texte::Designation for Idcc {}

/// Les conventions que le moteur nomme lui-meme (une regle propre a l'une d'elles), par leur IDCC.
pub const IDCC_CCNEAC: Idcc = Idcc::du_moteur("1285");
pub const IDCC_1734: Idcc = Idcc::du_moteur("1734");
pub const IDCC_1790: Idcc = Idcc::du_moteur("1790");
pub const IDCC_2642: Idcc = Idcc::du_moteur("2642");
pub const IDCC_3090: Idcc = Idcc::du_moteur("3090");
pub const IDCC_3097: Idcc = Idcc::du_moteur("3097");
pub const IDCC_3241: Idcc = Idcc::du_moteur("3241");
