//! LES MOTS : chaque type du logiciel et son nom en francais, un pour un.

/// Ce qu'un nom designe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sorte {
    /// Une somme, qui a son type.
    Montant,
    /// Une quantite, une duree.
    Quantite,
    /// Un taux, un rapport.
    Taux,
    /// Le jour dont depend la version d'une formule.
    Jour,
    /// L'annee dont elle depend.
    Annee,
    /// Une liste fermee.
    Choix,
    /// L'une des valeurs d'une liste.
    Valeur,
    /// Ce que les textes rangent sous un seul nom.
    Famille,
    /// Un oui ou un non.
    Condition,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mot {
    pub rust: String,
    pub francais: String,
    pub sorte: Sorte,
    /// Le logiciel a deja ce type : le module ne le declare pas.
    #[serde(default)]
    pub du_logiciel: bool,
}

#[derive(Debug)]
pub struct Mots(Vec<Mot>);

/// Les unites d'un nombre : ce qui le fait en Rust, puis comment elle se dit, pour un et pour plusieurs.
pub(crate) const UNITES: [(&str, &str, &str); 7] = [
    ("pour_cent", " %", " %"),
    ("euros", " €", " €"),
    ("salaries", " salarié", " salariés"),
    ("heures", " heure", " heures"),
    ("jours", " jour", " jours"),
    ("mois", " mois", " mois"),
    ("fois", " fois", " fois"),
];

impl Mots {
    pub fn lus(json: &str) -> Result<Mots, String> {
        let mots: Vec<Mot> = serde_json::from_str(json).map_err(|e| format!("mots.json : {}", e))?;
        for (i, m) in mots.iter().enumerate() {
            if let Some(autre) = mots[..i].iter().find(|a| a.rust == m.rust || a.francais == m.francais) {
                return Err(format!("mots.json : « {} » et « {} » se confondent", autre.rust, m.rust));
            }
        }
        Ok(Mots(mots))
    }

    /// Ceux du logiciel.
    pub fn du_logiciel() -> Result<Mots, String> {
        Mots::lus(include_str!("../mots.json"))
    }

    pub(crate) fn tous(&self) -> &[Mot] {
        &self.0
    }

    pub(crate) fn du_type(&self, rust: &str) -> Result<&Mot, String> {
        self.0.iter().find(|m| m.rust == rust).ok_or_else(|| format!("« {} » n'a pas de nom en français", rust))
    }

    pub(crate) fn du_francais_seul(&self, francais: &str) -> Result<String, String> {
        self.0.iter().find(|m| m.francais == francais).map(|m| m.rust.clone()).ok_or_else(|| format!("« {} » n'a pas de type", francais))
    }

    /// Le type de cette variable : elle porte le nom du sien.
    pub(crate) fn de_la_variable(&self, variable: &str) -> Result<&Mot, String> {
        self.0.iter().find(|m| m.sorte != Sorte::Valeur && variable_de(&m.rust) == variable).ok_or_else(|| format!("« {} » ne porte le nom d'aucun type", variable))
    }
}

/// `NatureDeContrat` : `nature_de_contrat`.
pub(crate) fn variable_de(type_rust: &str) -> String {
    let mut s = String::new();
    for c in type_rust.chars() {
        if c.is_uppercase() && !s.is_empty() {
            s.push('_');
        }
        s.extend(c.to_lowercase());
    }
    s
}
