//! LES VALEURS DE LA REDUCTION GENERALE : Tmin et Tdelta, selon la contribution au logement de l'employeur.

use super::mesures::notion;
use super::seuils::Effet;
use super::{Calculs, Lecteur, Lu, MotDeLaPaie, Regle};
use crate::source::{Fondement, Source};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::Coefficient;

/// Tmin ET Tdelta, et la phrase qui les dit.
#[derive(Debug, Clone)]
pub struct ValeursDeLaReduction {
    pub tmin: Coefficient,
    pub tdelta: Coefficient,
    pub source: Fondement,
}

impl ValeursDeLaReduction {
    pub fn ensemble(&self) -> Coefficient {
        self.tmin + self.tdelta
    }
}

impl socle::valeur_de_texte::Regle for ValeursDeLaReduction {
    fn citations(&self) -> Vec<&str> {
        self.source.citations()
    }
}

/// CELLES DE CHAQUE TAUX DE LA CONTRIBUTION AU LOGEMENT, a compter d'un jour ; les premieres n'en ont pas.
#[derive(Debug, Clone)]
pub(super) struct Version {
    a_compter_du: Option<Jour>,
    /// Le taux, par le numero que l'article qui le fixe lui donne.
    par_taux: Vec<(Coefficient, ValeursDeLaReduction)>,
}

impl Calculs {
    pub fn valeurs_de_la_reduction(&self, taux: Coefficient, jour: Jour) -> R<&ValeursDeLaReduction> {
        let version = self.valeurs_de_la_reduction.iter().rfind(|v| v.a_compter_du.is_none_or(|d| d <= jour));
        let dites = version.and_then(|v| v.par_taux.iter().find(|(numero, _)| *numero == taux));
        dites.map(|(_, v)| v).ok_or_else(|| socle::fichiers::absent("les valeurs de la réduction générale"))
    }

    /// Les jours ou ces valeurs changent.
    pub fn jours_de_la_reduction(&self) -> impl Iterator<Item = Jour> + '_ {
        self.valeurs_de_la_reduction.iter().filter_map(|v| v.a_compter_du)
    }

    pub fn formules_de_la_reduction(&self) -> Vec<String> {
        use socle::texte::virgule;
        let mut dites = Vec::new();
        for version in &self.valeurs_de_la_reduction {
            let depuis = version.a_compter_du.map(|d| format!(" à compter du {}", d.jj_mm_aaaa())).into_iter().collect::<String>();
            let une = |(numero, v): &(Coefficient, ValeursDeLaReduction)| format!("[réduction générale]{}, contribution au logement au taux du {}° : Tmin = {}, Tdelta = {}", depuis, virgule(*numero), virgule(v.tmin), virgule(v.tdelta));
            dites.extend(version.par_taux.iter().map(une));
        }
        dites
    }
}

impl Lecteur<'_> {
    pub(super) fn valeurs_de_la_reduction(&self) -> R<Vec<Version>> {
        let textes = self.rediges(&self.mots.valeurs_de_la_reduction)?;
        let [s] = textes.dits[..] else { return Err(socle::fichiers::absent("le texte de Tmin et de Tdelta")) };
        let mut versions = vec![Version { a_compter_du: None, par_taux: self.tmin_et_tdelta(s)? }];
        for (remplacement, jour, [par, effet]) in &textes.remplaces {
            let Some(avant) = versions.last().filter(|_| super::est_de_l_article(s, &remplacement.article)) else {
                return Err(self.faute(par, "elle ne remplace rien de l'article qui dit ces valeurs"));
            };
            let mut par_taux = avant.par_taux.clone();
            for (avant, apres) in &remplacement.valeurs {
                let mut change = false;
                for v in par_taux.iter_mut().flat_map(|(_, v)| [&mut v.tmin, &mut v.tdelta]).filter(|v| Lu::Nombre(**v) == *avant) {
                    if let Lu::Nombre(n) = apres {
                        (*v, change) = (*n, true);
                    }
                }
                if !change {
                    return Err(self.faute(par, "aucun texte ne dit la valeur qu'elle remplace"));
                }
            }
            for (_, v) in &mut par_taux {
                v.source = Fondement::de(vec![s.clone(), (*par).clone(), (*effet).clone()].into());
            }
            versions.push(Version { a_compter_du: Some(*jour), par_taux });
        }
        Ok(versions)
    }

    /// « Tmin = … ; Tdelta = … », pour les employeurs redevables de la contribution a chacun de ses taux.
    fn tmin_et_tdelta(&self, s: &Source) -> R<Vec<(Coefficient, ValeursDeLaReduction)>> {
        const PLACE: &str = "un de ses mots n'est pas à sa place";
        let autres = [Lu::Mot(MotDeLaPaie::Remuneration), notion("du"), Lu::Regle(Regle::Effet(Effet::Assujetti)), Lu::Regle(Regle::Et)];
        let mut lus = self.lire(s)?.into_iter().filter(|l| !autres.contains(l) && !matches!(l, Lu::Qui(super::Qui::Employeur)));
        let mut dites = Vec::new();
        while let Some(lu) = lus.next() {
            match lu {
                // La contribution, par son article.
                Lu::Article(_) if dites.is_empty() => {}
                Lu::DeLAlinea(taux) => match (lus.next(), lus.next(), lus.next(), lus.next(), lus.next()) {
                    (Some(Lu::Article(_)), Some(l_un), Some(Lu::Nombre(tmin)), Some(l_autre), Some(Lu::Nombre(tdelta))) if l_un == notion("tmin") && l_autre == notion("tdelta") => {
                        dites.push((taux, ValeursDeLaReduction { tmin, tdelta, source: Fondement::de(vec![s.clone()].into()) }));
                    }
                    _ => return Err(self.faute(s, PLACE)),
                },
                _ => return Err(self.faute(s, PLACE)),
            }
        }
        Ok(dites)
    }
}
