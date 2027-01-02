//! CE QU'ON FAIT LIRE D'UNE CITATION : elle-meme, ou sa reecriture (`langue/reecritures.json`), ecrite en face d'elle.

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reecrite {
    pub citation: String,
    pub reecriture: String,
    /// Pourquoi la citation ne se lit pas telle quelle.
    pub motif: String,
}

pub fn toutes() -> Result<Vec<Reecrite>, String> {
    serde_json::from_str(include_str!("../langue/reecritures.json")).map_err(|e| format!("reecritures.json : {}", e))
}

pub fn a_lire(citation: &str) -> Result<String, String> {
    Ok(match toutes()?.into_iter().find(|r| r.citation == citation) {
        Some(r) => r.reecriture,
        None => citation.to_string(),
    })
}
