//! « POUR CHAQUE MOIS », « A L'ARTICLE L. 241-3 » : un nom pris dans une serie, ou dans un autre texte.

use crate::arbre::{Arbre, Operation as O};

impl Arbre {
    /// Ce mot designe-t-il un de ces elements, ou plusieurs ? « chaque mois », « les douze derniers mois ».
    fn est_de(&self, sorte: &str) -> bool {
        match self {
            Arbre::Mot(m, _) => m == sorte,
            Arbre::Fait(O::Chaque | O::Parmi, p) => p[0].est_de(sorte),
            Arbre::Fait(O::Mesure, p) => p[1].coeur() == Some(sorte),
            // « les douze derniers mois ».
            Arbre::Fait(O::Avec, p) => matches!(p[0], Arbre::Fait(O::Mesure, _)) && p[0].est_de(sorte),
            _ => false,
        }
    }

    /// La serie dont une somme prend tous les elements, et la sorte de ces elements.
    pub(crate) fn serie(&self) -> Option<(&Arbre, &str)> {
        match self {
            Arbre::Fait(O::Chaque, p) if p.len() == 1 => Some((self, p[0].coeur()?)),
            Arbre::Fait(O::Parmi, p) => Some((self, p[0].serie().map(|(_, u)| u).or_else(|| p[0].coeur())?)),
            Arbre::Fait(O::Mesure, p) => Some((self, p[1].coeur()?)),
            Arbre::Fait(O::Avec, p) if matches!(p[0], Arbre::Fait(O::Mesure, _)) => p[0].serie().map(|(_, u)| (self, u)),
            Arbre::Fait(O::De | O::Avec | O::Nombre, p) => p.iter().rev().find_map(Arbre::serie),
            _ => None,
        }
    }

    /// L'element que ce nom porte : « le salaire de janvier », et la sorte de cet element.
    pub(crate) fn element(&self) -> Option<(&Arbre, &str)> {
        match self {
            Arbre::Fait(O::Chaque, p) if p.len() == 2 => Some((self, p[0].coeur()?)),
            Arbre::Fait(O::De | O::Avec | O::Nombre, p) => p.iter().find_map(Arbre::element),
            _ => None,
        }
    }

    /// Le nom sans l'element ni la serie : « le salaire de chaque mois », « le salaire du mois », « le salaire ».
    pub(crate) fn hors_de(&self, sorte: &str) -> Arbre {
        match self {
            Arbre::Fait(O::De, p) if p[1].est_de(sorte) => p[0].hors_de(sorte),
            Arbre::Fait(o @ (O::De | O::Avec | O::Nombre), p) => Arbre::Fait(*o, p.iter().map(|x| x.hors_de(sorte)).collect()),
            _ => self.clone(),
        }
    }

    /// Le meme nom, pour cet element-la.
    fn accroche(&self, element: &Arbre) -> Arbre {
        match self {
            Arbre::Fait(O::De, p) => Arbre::Fait(O::De, vec![p[0].clone(), p[1].accroche(element)].into()),
            Arbre::Fait(O::Nombre, p) => Arbre::Fait(O::Nombre, vec![p[0].accroche(element)].into()),
            _ => Arbre::Fait(O::De, vec![self.clone(), element.clone()].into()),
        }
    }

    pub(crate) fn pris_en(&self, sorte: &str, element: &Arbre) -> Arbre {
        // « le montant de chaque cotisation » : la cotisation elle-meme.
        if self.est_de(sorte) { element.clone() } else { self.hors_de(sorte).accroche(element) }
    }

    /// La regle, pour cet element-la. `tous` : elle ne nomme pas la serie, et chacun de ses noms est alors celui de l'element.
    pub(crate) fn pour(&self, sorte: &str, element: &Arbre, tous: bool) -> Arbre {
        match self {
            Arbre::Nombre(_) | Arbre::Fait(O::Mesure | O::Date | O::Total | O::Moyenne | O::Maximum | O::Minimum | O::Article, _) => self.clone(),
            Arbre::Mot(..) | Arbre::Fait(O::De | O::Avec | O::Ce | O::Nombre, _) if tous || self.est_de(sorte) || self.hors_de(sorte) != *self => self.pris_en(sorte, element),
            Arbre::Mot(..) | Arbre::Fait(O::De | O::Avec | O::Ce | O::Nombre, _) => self.clone(),
            Arbre::Fait(O::Est, p) => Arbre::Fait(O::Est, vec![p[0].pour(sorte, element, tous), p[1].clone()].into()),
            Arbre::Fait(o, p) => Arbre::Fait(*o, p.iter().map(|x| x.pour(sorte, element, tous)).collect()),
        }
    }

    /// « pour chaque mois » : la regle se prend element par element, et ce n'est pas une condition.
    pub(crate) fn est_pour_chaque(&self, sorte: &str) -> bool {
        matches!(self, Arbre::Fait(O::Pour, p) if p[0].est_de(sorte))
    }

    /// Ce renvoi designe-t-il un texte ? « l'article L. 241-3 du code de la securite sociale ».
    fn est_un_article(&self) -> bool {
        match self {
            Arbre::Fait(O::Article, _) => true,
            Arbre::Fait(O::De | O::Avec, p) => p.iter().any(Arbre::est_un_article),
            _ => false,
        }
    }

    /// « le taux prevu a l'article L. 241-3 » : le nom, et le texte ou il se trouve.
    pub(crate) fn renvoi(&self) -> Option<(Arbre, &Arbre)> {
        let Arbre::Fait(O::De, p) = self else { return None };
        if p[1].est_un_article() && p[1].renvoi().is_none_or(|(nu, _)| nu.est_un_article() || matches!(nu, Arbre::Nombre(_))) {
            return Some((p[0].clone(), &p[1]));
        }
        let (nu, article) = p[1].renvoi()?;
        Some((Arbre::Fait(O::De, vec![p[0].clone(), nu].into()), article))
    }
}
