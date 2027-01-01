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

/// CE QU'UN TEXTE RETIRE d'un alinea : ces mots, ou l'alinea entier quand il l'abroge.
#[derive(Debug, Clone)]
pub(super) struct Retrait {
    pub(super) article: String,
    pub(super) alinea: char,
    pub(super) mots: Option<Vec<Lu>>,
}

/// CE QU'UN TEXTE CHANGE DANS UN AUTRE.
#[derive(Debug, Clone)]
pub(super) enum ModificationDUnTexte {
    Remplace(Remplacement),
    Retire(Retrait),
}

/// Ce qui change, le jour ou cela prend effet, et les deux textes qui le disent.
type AvecSonEffet<'a, M> = (M, Jour, [&'a Source; 2]);

/// LES TEXTES D'UNE REGLE : ceux qui la disent, et ce que d'autres y changent.
pub(super) struct Modifies<'a> {
    pub(super) dits: Vec<&'a Source>,
    pub(super) modifications: Vec<AvecSonEffet<'a, ModificationDUnTexte>>,
}

/// LES TEXTES D'UNE REGLE dont seules des valeurs changent.
pub(super) struct Rediges<'a> {
    pub(super) dits: Vec<&'a Source>,
    pub(super) remplaces: Vec<AvecSonEffet<'a, Remplacement>>,
}

/// La lettre de l'alinea qu'une citation finit par dire (« 1° ... : b) Les indemnites... »).
pub(super) fn lettre_de_l_alinea(citation: &str) -> Option<char> {
    let lettres = citation.char_indices().filter_map(|(i, c)| {
        let suivie = citation[i..].strip_prefix(c)?.starts_with(") ");
        let seule = citation[..i].chars().next_back().is_none_or(char::is_whitespace);
        (c.is_ascii_lowercase() && suivie && seule).then_some(c)
    });
    lettres.last()
}

/// L'alinea que designe le debut d'une phrase (« Au b du 1° du II de l'article... »).
fn alinea_designe(citation: &str) -> Option<char> {
    let mut mots = citation.split_whitespace().skip_while(|m| !["Le", "Au"].contains(m)).skip(1);
    match (mots.next().map(|m| m.chars().collect::<Vec<_>>()), mots.next()) {
        (Some(lettre), Some("du")) => match lettre[..] {
            [c] if c.is_ascii_lowercase() => Some(c),
            _ => None,
        },
        _ => None,
    }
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

    /// Ce que ce texte retire d'un alinea ; aucun quand il ne retire rien.
    fn retrait(&self, s: &Source) -> R<Option<Retrait>> {
        let (lus, abroge, supprime, les_mots) = (self.lire(s)?, notion("abroge"), notion("supprime"), notion("les_mots"));
        let Some((quoi, reste)) = lus.split_last().filter(|(l, _)| [&abroge, &supprime].contains(l)) else { return Ok(None) };
        let faute = || self.faute(s, "elle ne dit pas ce qu'elle retire, ni d'où");
        let Some((Lu::Article(article), mots)) = reste.split_first() else { return Err(faute()) };
        let mots = match (*quoi == abroge, mots) {
            (true, []) => None,
            (false, [premier, ..]) if *premier == les_mots => {
                let autres = [les_mots, notion("terme"), Lu::Regle(Regle::Et)];
                Some(mots.iter().filter(|l| !autres.contains(l)).cloned().collect())
            }
            _ => return Err(faute()),
        };
        Ok(Some(Retrait { article: article.clone(), alinea: alinea_designe(&s.citation).ok_or_else(faute)?, mots }))
    }

    /// Le jour a compter duquel vaut le texte dont c'est la prise d'effet ; aucun quand ce n'en est pas une.
    fn prise_d_effet(&self, s: &Source) -> R<Option<Jour>> {
        let lus = self.lire(s)?;
        let dits = [
            vec![notion("present_texte"), Lu::Regle(Regle::Effet(Effet::Assujetti)), notion("cotisations_et_contributions")],
            vec![notion("cotisations_et_contributions")],
            vec![notion("allocation"), Lu::Regle(Regle::Et), notion("avantage")],
        ];
        Ok(match lus.split_last() {
            Some((Lu::Jour(jour), avant)) if dits.iter().any(|d| avant == d) => Some(*jour),
            _ => None,
        })
    }

    /// Les textes de cette regle, chaque modification avec sa prise d'effet, que le texte qui modifie dit juste apres.
    pub(super) fn modifies<'a>(&self, textes: &'a Fondement) -> R<Modifies<'a>> {
        let mut r = Modifies { dits: Vec::new(), modifications: Vec::new() };
        let mut sources = textes.sources().into_iter();
        while let Some(s) = sources.next() {
            let modification = match (self.remplacement(s)?, self.retrait(s)?) {
                (Some(remplacement), _) => ModificationDUnTexte::Remplace(remplacement),
                (None, Some(retrait)) => ModificationDUnTexte::Retire(retrait),
                (None, None) => {
                    r.dits.push(s);
                    continue;
                }
            };
            let effet = sources.next().filter(|e| e.est_du_texte_de(s)).ok_or_else(|| self.faute(s, "le jour où elle prend effet n'est pas cité"))?;
            let jour = self.prise_d_effet(effet)?.ok_or_else(|| self.faute(effet, "elle ne dit pas quand prend effet ce qui change"))?;
            r.modifications.push((modification, jour, [s, effet]));
        }
        Ok(r)
    }

    /// Les textes d'une regle dont seules des valeurs changent.
    pub(super) fn rediges<'a>(&self, textes: &'a Fondement) -> R<Rediges<'a>> {
        let Modifies { dits, modifications } = self.modifies(textes)?;
        let une = |(m, jour, sources): AvecSonEffet<'a, ModificationDUnTexte>| match m {
            ModificationDUnTexte::Remplace(r) => Ok((r, jour, sources)),
            ModificationDUnTexte::Retire(_) => Err(self.faute(sources[0], "elle retire des mots, et cette règle ne lit que des valeurs")),
        };
        Ok(Rediges { dits, remplaces: modifications.into_iter().map(une).collect::<R<_>>()? })
    }
}
