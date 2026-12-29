//! LE COMPTE : combien de choses il y a (les dates d'un contrat, les mois d'une moyenne, les semaines d'une duree). Il
//! devient la grandeur de ce qu'il compte (`Jours::de_dates`, `Effectif::de_personnes`), et ne vient que de choses comptees,
//! d'une duree, ou d'une case remplie par une personne : le « 3 » d'un tiers est une fraction, qu'un texte dit
//! (`valeur_de_texte::FractionDeTexte`).

use crate::num::Decimal;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(transparent)]
pub struct Compte(usize);

impl Compte {
    /// Aucune chose.
    pub const AUCUN: Compte = Compte(0);

    /// Une chose.
    pub const UN: Compte = Compte(1);

    /// Combien il y a de ces choses.
    pub fn de(choses: impl IntoIterator) -> Compte {
        Compte(choses.into_iter().count())
    }

    /// Le compte d'une unite entiere : les jours d'une duree, les annees d'une anciennete.
    pub(crate) fn d_unites(n: u32) -> Compte {
        Compte(n as usize)
    }

    /// Celles-ci et `autres`.
    pub fn et(self, autres: Compte) -> Compte {
        Compte(self.0 + autres.0)
    }

    /// N'y en a-t-il aucune ?
    pub fn est_nul(self) -> bool {
        self.0 == 0
    }

    /// Le nombre, pour prendre autant de choses ou l'ecrire.
    pub fn combien(self) -> usize {
        self.0
    }

    pub(crate) fn en_decimal(self) -> Decimal {
        Decimal::from(self.0)
    }
}

impl std::fmt::Display for Compte {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::iter::Sum for Compte {
    fn sum<I: Iterator<Item = Compte>>(i: I) -> Compte {
        i.fold(Compte::AUCUN, Compte::et)
    }
}

/// Une personne le tape, ou un fichier l'ecrit (`grandeurs::lu::entier`).
impl<'de> serde::Deserialize<'de> for Compte {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Compte, D::Error> {
        let n = crate::grandeurs::lu::entier(d, "un nombre entier")?;
        usize::try_from(n).map(Compte).map_err(serde::de::Error::custom)
    }
}
