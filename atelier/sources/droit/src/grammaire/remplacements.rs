//! CE QU'UN TEXTE REMPLACE DANS UN AUTRE : une valeur par une autre, et a compter de quand.

use super::mesures::notion;
use super::seuils::Effet;
use super::{Lecteur, Lu, Regle};
use crate::source::{Fondement, Source};
use socle::date::Jour;
use socle::echec::R;

/// LES VALEURS QU'UN TEXTE REMPLACE dans un article, dans l'ordre ou il les dit.
#[derive(Debug, Clone)]
pub(super) struct Remplacement {
    pub(super) article: String,
    pub(super) valeurs: Vec<(Lu, Lu)>,
}

impl Remplacement {
    /// Ce que devient cette valeur ; aucune quand il n'en parle pas.
    pub(super) fn de(&self, avant: &Lu) -> Option<&Lu> {
        self.valeurs.iter().find(|(a, _)| a == avant).map(|(_, apres)| apres)
    }
}

/// LES TEXTES D'UNE REGLE : ceux qui la disent, et ce que d'autres y remplacent.
pub(super) struct Rediges<'a> {
    pub(super) dits: Vec<&'a Source>,
    pub(super) remplaces: Vec<(Remplacement, Jour, [&'a Source; 2])>,
}

impl Lecteur<'_> {
    /// Ce que ce texte remplace ; aucun quand il ne remplace rien.
    pub(super) fn remplacement(&self, s: &Source) -> R<Option<Remplacement>> {
        let (lus, remplace) = (self.lire(s)?, notion("remplace"));
        if !lus.contains(&remplace) {
            return Ok(None);
        }
        let une_valeur = |l: &Lu| matches!(l, Lu::Taux(_) | Lu::Montant(_) | Lu::Nombre(_));
        let mut articles = lus.iter().filter_map(|l| if let Lu::Article(a) = l { Some(a) } else { None });
        let (Some(article), None) = (articles.next(), articles.next()) else { return Err(self.faute(s, "elle ne dit pas quel article elle modifie")) };
        let mut valeurs = Vec::new();
        for (i, _) in lus.iter().enumerate().filter(|(_, l)| **l == remplace) {
            match (i.checked_sub(1).and_then(|avant| lus.get(avant)), lus.get(i + 1)) {
                (Some(avant), Some(apres)) if une_valeur(avant) && std::mem::discriminant(avant) == std::mem::discriminant(apres) => valeurs.push((avant.clone(), apres.clone())),
                _ => return Err(self.faute(s, "elle remplace autre chose qu'une valeur par une autre")),
            }
        }
        let autres = [remplace, notion("modifie"), Lu::Regle(Regle::Et)];
        if lus.iter().any(|l| !(une_valeur(l) || matches!(l, Lu::Article(_)) || autres.contains(l))) {
            return Err(self.faute(s, "elle dit autre chose que ce qu'elle remplace"));
        }
        Ok(Some(Remplacement { article: article.clone(), valeurs }))
    }

    /// Le jour a compter duquel vaut le texte dont c'est la prise d'effet ; aucun quand ce n'en est pas une.
    fn prise_d_effet(&self, s: &Source) -> R<Option<Jour>> {
        let lus = self.lire(s)?;
        let dit = [notion("present_texte"), Lu::Regle(Regle::Effet(Effet::Assujetti)), notion("cotisations_et_contributions")];
        Ok(match lus.split_last() {
            Some((Lu::Jour(jour), avant)) if avant == dit => Some(*jour),
            _ => None,
        })
    }

    /// Les textes de cette regle, chaque remplacement avec sa prise d'effet, que le texte qui remplace dit juste apres.
    pub(super) fn rediges<'a>(&self, textes: &'a Fondement) -> R<Rediges<'a>> {
        let mut r = Rediges { dits: Vec::new(), remplaces: Vec::new() };
        let mut sources = textes.sources().into_iter();
        while let Some(s) = sources.next() {
            let Some(remplacement) = self.remplacement(s)? else {
                r.dits.push(s);
                continue;
            };
            let effet = sources.next().filter(|e| e.est_du_texte_de(s)).ok_or_else(|| self.faute(s, "le jour où elle prend effet n'est pas cité"))?;
            let jour = self.prise_d_effet(effet)?.ok_or_else(|| self.faute(effet, "elle ne dit pas quand prend effet ce qui est remplacé"))?;
            r.remplaces.push((remplacement, jour, [s, effet]));
        }
        Ok(r)
    }
}
