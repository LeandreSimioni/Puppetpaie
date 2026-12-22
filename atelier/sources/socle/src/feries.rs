//! Le calendrier des jours feries : le jour d'une fete dans une annee, et le dimanche de Paques.
//!
//! Les fetes elles-memes, ce que la loi en dit et ce qu'une compagnie en chome se lisent au-dessus du socle
//! (`droit::feries`, la seule lecture de `feries-base.json`) : la forme des sources qu'elles citent vit la. Le socle ne
//! garde que le comput, et les comptes du calendrier qui recoivent des feries (`date`, `paris`).
//!
//! `Jours` : la date et le nom de chaque jour, dans l'ordre du fichier livre.

use crate::date::Jour;
use crate::echec::{refus, R};
use crate::mois::{Annee, MoisDeLAnnee};

/// La date et le nom de chaque jour, une date une fois, dans l'ordre ou elle vient.
pub type Jours = Vec<(Jour, String)>;

/// LE JOUR D'UNE FETE dans l'annee : fixe (un mois de l'annee et son quantieme), ou a tant de jours apres le dimanche de
/// Paques. Il se fabrique de ce que le fichier des feries dit (`fixe`, `apres_paques`) et donne son jour d'une annee
/// (`jour_en`).
///
/// Jour d'une fête dans l'année : fixe (un mois et son quantième) ou à tant de jours après le dimanche de Pâques ; le
/// socle n'en garde que le comput (`socle::feries::paques`) et les comptes du calendrier qui reçoivent des fériés.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuandDUneFete(Quand);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quand {
    Fixe { mois: MoisDeLAnnee, jour: u32 },
    Paques(u32),
}

impl QuandDUneFete {
    /// Le quantieme `jour` du mois `mois`, chaque annee.
    pub fn fixe(mois: MoisDeLAnnee, jour: u32) -> QuandDUneFete {
        QuandDUneFete(Quand::Fixe { mois, jour })
    }

    /// `jours` jours apres le dimanche de Paques (`paques`).
    pub fn apres_paques(jours: u32) -> QuandDUneFete {
        QuandDUneFete(Quand::Paques(jours))
    }

    /// Son jour de l'annee `annee` ; un quantieme que le mois n'a pas se refuse.
    pub fn jour_en(self, annee: Annee) -> R<Jour> {
        match self.0 {
            Quand::Paques(ecart) => paques(annee)?.plus_jours(i64::from(ecart)),
            Quand::Fixe { mois, jour } => date_ou_refus(i64::from(annee.nombre()), i64::from(mois.numero()), i64::from(jour)),
        }
    }
}

/// Le jour `an`-`mois`-`jour`, ou le refus qui dit ce qui ne va pas (l'annee, le mois, le jour).
pub(crate) fn date_ou_refus(an: i64, mois: i64, jour: i64) -> R<Jour> {
    if !(1..=9999).contains(&an) {
        return Err(refus(crate::date::annee_impossible(an)));
    }
    if !(1..=12).contains(&mois) {
        return Err(refus(crate::mois::mois_impossible(mois)));
    }
    Jour::nouveau(an as i32, mois as u32, jour.max(0) as u32)
        .ok_or_else(|| refus(crate::date::jour_impossible(an, mois, jour)))
}

/// Le dimanche de Paques (Meeus, comput gregorien).
pub fn paques(annee: Annee) -> R<Jour> {
    let an = i64::from(annee.nombre());
    let a = an.rem_euclid(19);
    let (b, c) = (an.div_euclid(100), an.rem_euclid(100));
    let (d_, e) = (b.div_euclid(4), b.rem_euclid(4));
    let f = (b + 8).div_euclid(25);
    let g = (b - f + 1).div_euclid(3);
    let h = (19 * a + b - d_ - g + 15).rem_euclid(30);
    let (i, k) = (c.div_euclid(4), c.rem_euclid(4));
    let l = (32 + 2 * e + 2 * i - h - k).rem_euclid(7);
    let m = (a + 11 * h + 22 * l).div_euclid(451);
    let t = h + l - 7 * m + 114;
    date_ou_refus(an, t.div_euclid(31), t.rem_euclid(31) + 1)
}

/// UN COMPTE DU CALENDRIER SUR DES FERIES (des jours ouvres, un delai en heures) : `compte` les recoit de `feries` ; un
/// fichier des feries qui ne se lit pas le rend `Illisible`, tout autre echec du compte sort du calendrier
/// (`CalculImpossible`). Le seul endroit qui le dit.
pub fn compte_du_calendrier<T>(feries: impl Fn(Annee) -> R<Jours>, compte: impl FnOnce(&dyn Fn(Annee) -> R<Jours>) -> R<T>) -> R<T> {
    use crate::echec::Classe;
    let lus = |a: Annee| feries(a).map_err(|m| m.reclasser(Classe::Illisible));
    compte(&lus).map_err(|m| match m.classe {
        Some(Classe::Illisible) => m,
        _ => m.reclasser(Classe::CalculImpossible),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paques au comput gregorien (C. trav. L3133-1, `atelier/reference/sources/code-du-travail/articles-20261021.md`,
    /// l. 92-105 : le lundi de Paques et ceux qui s'en comptent ; les fetes de l'annee : `droit::feries`).
    #[test]
    fn le_dimanche_de_paques() {
        for (an, m, j) in [(2024, 3, 31), (2025, 4, 20), (2026, 4, 5), (2027, 3, 28)] {
            assert_eq!(paques(Annee::nouvelle(an.into()).unwrap()).unwrap(), Jour::nouveau(an, m, j).unwrap());
        }
    }
}
