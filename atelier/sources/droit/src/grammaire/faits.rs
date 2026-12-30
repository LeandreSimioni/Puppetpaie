//! LES CONDITIONS QU'UNE PHRASE DIT : des faits, vrais ou non.

use std::collections::BTreeMap;
use std::fmt::Display;

pub(super) type Faits<F> = BTreeMap<F, bool>;

/// Chaque condition est-elle remplie ?
pub(super) fn remplis<F: Copy>(faits: &Faits<F>, est: impl Fn(F) -> bool) -> bool {
    faits.iter().all(|(f, vrai)| est(*f) == *vrai)
}

pub(super) fn si<F: Display>(faits: &Faits<F>) -> String {
    let dits: Vec<String> = faits.iter().map(|(f, vrai)| format!("{}[{}]", if *vrai { "" } else { "NON " }, f)).collect();
    format!("SI {}", dits.join(" ET "))
}

/// Les faits qu'une phrase dit, a mesure qu'on la lit.
pub(super) struct Situation<F> {
    pub(super) faits: Faits<F>,
    pub(super) dernier: Option<(F, bool)>,
    /// « ou » vient d'etre lu.
    pub(super) ou: bool,
    pub(super) nie: bool,
}

impl<F> Default for Situation<F> {
    fn default() -> Situation<F> {
        Situation { faits: Faits::new(), dernier: None, ou: false, nie: false }
    }
}

impl<F: Copy + Ord> Situation<F> {
    /// Un fait de plus ; aucun quand « ou » le separe d'un autre fait, ou qu'elle a dit le contraire.
    pub(super) fn dit(&mut self, fait: F, vrai: bool) -> Option<()> {
        if std::mem::take(&mut self.ou) && self.dernier != Some((fait, vrai)) {
            return None;
        }
        self.dernier = Some((fait, vrai));
        (self.faits.insert(fait, vrai).is_none_or(|d| d == vrai)).then_some(())
    }
}
