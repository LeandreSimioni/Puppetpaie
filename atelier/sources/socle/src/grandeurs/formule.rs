//! CE QU'UNE FORMULE ECRIT : ses nombres, dans leur unite, et ce qu'elle rend quand rien n'est du.

use super::{Coefficient, Effectif, Grandeur, Heures, Jours, Montant, NombreDeMois, Taux};
use crate::arrondi::{Arrondi, Unite, Vers};
use crate::date::Jour;
use rust_decimal::Decimal;

/// Une formule qui ne rend pas de montant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SansMontant {
    /// La condition qui le dit.
    RienNEstDu(&'static str),
    /// Son texte ne vaut pas ce jour-la.
    HorsDeSaDate,
}

/// « 3/4 ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FractionEcrite(u32, u32);

impl FractionEcrite {
    pub fn de<G: Grandeur>(self, g: G) -> G {
        super::fraction_de(g, self.0, self.1)
    }
}

impl Montant {
    /// A l'euro le plus proche, un demi compte pour un.
    pub fn a_l_euro(self) -> Montant {
        Arrondi::a(Unite::Entier, Vers::LePlusProche).de(self)
    }
}

/// Les deux ou trois nombres entiers que ce signe separe.
const fn entiers(ecrit: &'static str, signe: u8) -> [u32; 3] {
    let (o, mut i, mut rang, mut n) = (ecrit.as_bytes(), 0, 0, [0u32; 3]);
    while i < o.len() {
        if o[i] == signe {
            rang += 1;
        } else {
            assert!(o[i].is_ascii_digit(), "un nombre s'ecrit en chiffres");
            n[rang] = n[rang] * 10 + (o[i] - b'0') as u32;
        }
        i += 1;
    }
    n
}

pub const fn fraction(ecrite: &'static str) -> FractionEcrite {
    let [n, d, _] = entiers(ecrite, b'/');
    assert!(d != 0, "une fraction a un denominateur");
    FractionEcrite(n, d)
}

/// « 2014-01-01 ».
pub const fn jour(ecrit: &'static str) -> Jour {
    let [an, mois, jour] = entiers(ecrit, b'-');
    assert!(mois >= 1 && mois <= 12 && jour >= 1 && jour <= 31, "un jour s'ecrit 2014-01-01");
    Jour { an: an as i32, mois, jour }
}

/// « 1000.50 » : ses chiffres, le point pour virgule.
const fn decimal(ecrit: &'static str) -> Decimal {
    let (o, mut i, mut n, mut decimales, mut apres) = (ecrit.as_bytes(), 0, 0u32, 0, false);
    while i < o.len() {
        if o[i] == b'.' {
            assert!(!apres, "un nombre a une seule virgule");
            apres = true;
        } else {
            assert!(o[i].is_ascii_digit(), "un nombre s'ecrit en chiffres");
            assert!(n < u32::MAX / 10, "un nombre trop long pour une formule");
            n = n * 10 + (o[i] - b'0') as u32;
            if apres {
                decimales += 1;
            }
        }
        i += 1;
    }
    assert!(!o.is_empty(), "un nombre a des chiffres");
    Decimal::from_parts(n, 0, 0, false, decimales)
}

macro_rules! nombres {
    ($($unite:ident => $nom:ident),*) => {$(
        pub const fn $unite(ecrit: &'static str) -> $nom {
            $nom(decimal(ecrit))
        }
    )*};
}

nombres!(pour_cent => Taux, euros => Montant, salaries => Effectif, heures => Heures, jours => Jours, mois => NombreDeMois, fois => Coefficient);
