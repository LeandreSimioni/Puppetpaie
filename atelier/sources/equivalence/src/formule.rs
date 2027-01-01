//! CE QU'EST UNE FORMULE : ce qu'elle recoit, ses cas, ce qu'elle rend. Un nom y est toujours celui de son type en Rust.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formule {
    pub rend: String,
    pub recoit: Vec<String>,
    pub pas: Vec<Pas>,
    pub sinon: Resultat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pas {
    /// Une valeur nommee avant de servir.
    Soit(String, Valeur),
    Si(Condition, Resultat),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultat {
    Vaut(Valeur),
    /// Rien n'est du : la condition dit pourquoi.
    RienNEstDu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Valeur {
    Nom(String),
    /// Ses chiffres, le point pour virgule, et ce qui le fait en Rust (`pour_cent`, `euros`).
    Nombre(String, &'static str),
    Plus(Box<Valeur>, Box<Valeur>),
    Moins(Box<Valeur>, Box<Valeur>),
    Multiplie(Box<Valeur>, Box<Valeur>),
    /// Un taux d'une valeur.
    Part(Box<Valeur>, Box<Valeur>),
    PlusPetit(Box<Valeur>, Box<Valeur>),
    PlusGrand(Box<Valeur>, Box<Valeur>),
    AuCentime(Box<Valeur>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// Ce choix est l'une de ces valeurs.
    Est(String, Vec<String>),
    /// Une condition de la paie.
    Vraie(String),
    Compare(Valeur, Comparaison, Valeur),
    Et(Vec<Condition>),
    Ou(Vec<Condition>),
    Non(Box<Condition>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparaison {
    Depasse,
    Atteint,
    EnDessous,
    NeDepassePas,
    Vaut,
}

impl Comparaison {
    /// Chacune, en Rust et en francais.
    pub(crate) const TOUTES: [(Comparaison, &'static str, &'static str); 5] = [
        (Comparaison::Depasse, ">", ">"),
        (Comparaison::Atteint, ">=", "≥"),
        (Comparaison::EnDessous, "<", "<"),
        (Comparaison::NeDepassePas, "<=", "≤"),
        (Comparaison::Vaut, "==", "="),
    ];

    pub(crate) fn ecrite(self) -> (&'static str, &'static str) {
        match self {
            Comparaison::Depasse => (Self::TOUTES[0].1, Self::TOUTES[0].2),
            Comparaison::Atteint => (Self::TOUTES[1].1, Self::TOUTES[1].2),
            Comparaison::EnDessous => (Self::TOUTES[2].1, Self::TOUTES[2].2),
            Comparaison::NeDepassePas => (Self::TOUTES[3].1, Self::TOUTES[3].2),
            Comparaison::Vaut => (Self::TOUTES[4].1, Self::TOUTES[4].2),
        }
    }
}

impl Formule {
    /// Peut-elle ne rien devoir ?
    pub(crate) fn peut_ne_rien_devoir(&self) -> bool {
        self.sinon == Resultat::RienNEstDu || self.pas.iter().any(|p| matches!(p, Pas::Si(_, Resultat::RienNEstDu)))
    }
}
