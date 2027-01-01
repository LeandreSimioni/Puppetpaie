//! CE QU'UNE FORMULE ECRIT : ses nombres, dans leur unite, et ce qu'elle rend quand rien n'est du.

use super::{Coefficient, Effectif, Heures, Jours, Montant, NombreDeMois, Taux};
use rust_decimal::Decimal;

/// Rien n'est du : la condition qui le dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasDu(pub &'static str);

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
