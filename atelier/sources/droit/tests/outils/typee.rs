use serde::de::DeserializeOwned;

/// Un texte JSON lu par la porte du socle, dans son type.
pub fn lu<T: DeserializeOwned>(texte: &str) -> T {
    socle::forme::lire_texte(texte, "Le texte du test ne se lit pas.").unwrap_or_else(|e| panic!("{}", e.phrase))
}
