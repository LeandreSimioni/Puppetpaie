//! LA VALEUR QUI S'APPLIQUE UN JOUR DONNE : la decision D18 le dit (`regles_typees`), et elle seule.

use crate::avis::{Avis, PhraseCourte, Selon};
use crate::regles_typees::{regle_a_appliquer, RegleAAppliquer, RegleSuivanteDansLeLogiciel, SesDates};
use socle::date::Jour;
use socle::echec::R;

/// Une valeur qui s'applique ce jour-la.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnVigueur<T> {
    pub valeur: T,
    /// Son dernier jour, quand elle n'est plus a jour.
    finie: Option<Jour>,
}

/// De ces versions d'une valeur, celle qui s'applique le `jour`.
pub fn au_jour<T>(versions: impl IntoIterator<Item = (SesDates, T)>, jour: Jour) -> R<Option<EnVigueur<T>>> {
    let mut commencees: Vec<(SesDates, T)> = versions.into_iter().filter(|(d, _)| d.commencee(jour)).collect();
    commencees.sort_by_key(|(d, _)| d.depuis);
    let mut reste = commencees.into_iter().peekable();
    while let Some((dates, valeur)) = reste.next() {
        let suivante = reste.peek().map(|(d, _)| *d);
        let dates = match suivante {
            Some(s) => dates.puis(s)?,
            None => dates,
        };
        match dates.au(jour, RegleSuivanteDansLeLogiciel(suivante.is_some()), regle_a_appliquer).choix() {
            Some(RegleAAppliquer::CelleCi) => return Ok(Some(EnVigueur { valeur, finie: None })),
            Some(RegleAAppliquer::CelleCiPerimee) => return Ok(Some(EnVigueur { valeur, finie: dates.jusque })),
            Some(RegleAAppliquer::CeQueDitCetteDisposition) => return Ok(None),
            Some(RegleAAppliquer::LaSuivante) | None => {}
        }
    }
    Ok(None)
}

impl<T> EnVigueur<T> {
    /// L'avertissement de sa peremption, si elle n'est plus a jour : `phrase` recoit son dernier jour.
    pub fn avertissement(&self, phrase: impl FnOnce(Jour) -> PhraseCourte, selon: impl Into<Selon>) -> R<Option<Avis>> {
        let Some(fin) = self.finie else { return Ok(None) };
        Ok(Some(Avis::avertir(phrase(fin), selon.into().joint(&crate::avis::textes()?.valeur_perimee.source))))
    }
}
