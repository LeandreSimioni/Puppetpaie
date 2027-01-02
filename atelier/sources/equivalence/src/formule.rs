//! CE QU'EST UNE FORMULE : ce qu'elle recoit, ses cas, ce qu'elle rend. Un nom y est toujours celui de son type en Rust.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formule {
    /// Le texte qui la dit, et son article.
    pub selon: String,
    /// L'adresse de la version qui la dit.
    pub lien: String,
    pub validite: Validite,
    /// Les textes auxquels il renvoie, mot pour mot.
    pub renvois: Vec<String>,
    /// Un fait que la personne repond, et qui il vise, mot pour mot.
    pub qui: Vec<(String, String)>,
    /// Ce qu'une somme est pour ce texte, et l'endroit qui le dit.
    pub est: Vec<(String, String, String)>,
    /// Ce qu'il vise : une somme est de toutes ces lignes, et de l'un des noms de chacune.
    pub vise: Vec<Vec<String>>,
    /// Il regle une somme avant qu'elle entre dans le calcul suivant.
    pub avant_le_suivant: bool,
    pub rend: String,
    pub recoit: Vec<String>,
    pub pas: Vec<Pas>,
    pub sinon: Resultat,
}

impl Formule {
    /// Un montant que le texte ecrit en chiffres, dans tous ses cas.
    pub(crate) fn ecrite(&self) -> bool {
        let cas = self.pas.iter().filter_map(|p| match p {
            Pas::Si(_, r) => Some(r),
            Pas::Soit(..) => None,
        });
        cas.chain([&self.sinon]).all(|r| matches!(r, Resultat::Vaut(Valeur::Nombre(..))))
    }
}

/// Quand elle vaut (un jour s'ecrit `2014-01-01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Validite {
    /// Du premier au dernier jour ; `jour`, celui qu'elle regarde, quand son texte le nomme.
    Jours { jour: Option<String>, depuis: String, jusque: Option<String> },
    /// Une annee, et elle seule : laquelle elle regarde, puis l'annee.
    Annee(String, String),
    /// Une decision : le jour de sa signature.
    Signee(String),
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
    /// Il n'y en a pas : pareil.
    Aucun,
    /// L'une des valeurs d'un choix.
    Choisi(String),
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
    /// Une valeur changee dans la proportion des deux autres : « a × b / c ».
    Proportion(Box<Valeur>, Box<Valeur>, Box<Valeur>),
    /// « 3/4 » d'une valeur.
    Fraction(String, Box<Valeur>),
    PlusPetit(Box<Valeur>, Box<Valeur>),
    PlusGrand(Box<Valeur>, Box<Valeur>),
    Arrondi(Arrondi, Box<Valeur>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrondi {
    AuCentime,
    ALEuro,
}

impl Arrondi {
    /// Chacun, en Rust et en francais.
    pub(crate) const TOUS: [(Arrondi, &'static str, &'static str); 2] = [
        (Arrondi::AuCentime, "au_centime", "au centime le plus proche"),
        (Arrondi::ALEuro, "a_l_euro", "à l'euro le plus proche, 50 centimes comptant pour un euro"),
    ];

    pub(crate) fn ecrit(self) -> (&'static str, &'static str) {
        let (_, rust, francais) = match self {
            Arrondi::AuCentime => Self::TOUS[0],
            Arrondi::ALEuro => Self::TOUS[1],
        };
        (rust, francais)
    }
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
