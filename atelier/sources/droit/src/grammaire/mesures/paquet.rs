//! LES PHRASES D'UNE REGLE, lues l'une apres l'autre.

use super::fin_de_contrat::Fautes;
use super::Dite;
use crate::grammaire::{Lecteur, Lu};
use crate::source::{Fondement, Source};
use socle::arrondi::Arrondi;
use socle::echec::R;

pub(super) type Montree<T> = fn(&mut Dite<'_, '_>) -> R<T>;

/// LES PHRASES D'UNE REGLE, lues dans l'ordre ou elle les range : toutes, et leurs fautes ensemble.
pub(super) struct Paquet<'l, 'a, 'f> {
    pub(super) lecteur: &'l Lecteur<'a>,
    textes: &'l Fondement,
    sources: std::vec::IntoIter<&'l Source>,
    fautes: &'f mut Fautes,
    formules: &'f mut Vec<String>,
}

impl<'l, 'a, 'f> Paquet<'l, 'a, 'f> {
    pub(super) fn de(lecteur: &'l Lecteur<'a>, textes: &'l Fondement, fautes: &'f mut Fautes, formules: &'f mut Vec<String>) -> Self {
        Paquet { lecteur, textes, sources: textes.sources().into_iter(), fautes, formules }
    }

    pub(super) fn suivante(&mut self) -> R<&'l Source> {
        self.sources.next().ok_or_else(|| socle::fichiers::absent("une phrase d'une règle"))
    }

    pub(super) fn essaie<T>(&mut self, faire: impl FnOnce(&mut Self) -> R<T>) -> Option<T> {
        let fait = faire(self);
        self.fautes.note(fait)
    }

    pub(super) fn lue<T>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> R<(T, &'l Source)> {
        let s = self.suivante()?;
        let seule = Fondement::de(vec![s.clone()].into());
        Ok((self.lecteur.selon(&seule, sujets, self.formules, |x| prendre(x))?, s))
    }

    pub(super) fn dit<T>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> Option<T> {
        self.essaie(|p| p.lue(sujets, prendre).map(|(lu, _)| lu))
    }

    /// La phrase, et l'arrondi qu'elle dit.
    pub(super) fn dit_et_arrondit<T>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> Option<(T, Arrondi)> {
        self.essaie(|p| {
            let (lu, s) = p.lue(sujets, prendre)?;
            Ok((lu, p.lecteur.arrondi_dit(s)?))
        })
    }

    /// La meme phrase dans les deux annexes.
    pub(super) fn les_deux<T: PartialEq>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> Option<T> {
        let (une, autre) = (self.dit(sujets, prendre), self.dit(sujets, prendre));
        let (une, autre) = (une?, autre?);
        self.accord(une == autre, "les annexes VIII et X ne disent plus la même chose")?;
        Some(une)
    }

    /// Deux phrases du paquet se repondent.
    pub(super) fn accord(&mut self, tenu: bool, sinon: &str) -> Option<()> {
        self.essaie(|p| match (tenu, p.textes.sources().first()) {
            (true, _) => Ok(()),
            (false, Some(s)) => Err(p.lecteur.faute(s, sinon)),
            (false, None) => Err(socle::fichiers::absent("le texte d'une règle")),
        })
    }

    /// Toutes ses phrases sont lues.
    pub(super) fn source(mut self) -> Option<Fondement> {
        let reste = self.sources.next().is_some();
        self.accord(!reste, "une phrase de son paquet n'est pas lue")?;
        Some(self.textes.clone())
    }
}
