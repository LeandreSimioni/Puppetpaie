use crate::num::Decimal;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(transparent)]
pub struct Compte(usize);

impl Compte {
    pub const AUCUN: Compte = Compte(0);

    pub const UN: Compte = Compte(1);

    pub fn de(choses: impl IntoIterator) -> Compte {
        Compte(choses.into_iter().count())
    }

    pub(crate) fn d_unites(n: u32) -> Compte {
        Compte(n as usize)
    }

    pub fn et(self, autres: Compte) -> Compte {
        Compte(self.0 + autres.0)
    }

    pub fn est_nul(self) -> bool {
        self.0 == 0
    }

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

impl<'de> serde::Deserialize<'de> for Compte {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Compte, D::Error> {
        let n = crate::grandeurs::lu::entier(d, "un nombre entier")?;
        usize::try_from(n).map(Compte).map_err(serde::de::Error::custom)
    }
}
