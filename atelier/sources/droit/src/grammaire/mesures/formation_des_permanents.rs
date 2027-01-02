//! LA CONTRIBUTION CONVENTIONNELLE A LA FORMATION DES PERMANENTS, que l'Afdas encaisse, selon l'effectif.

use super::notion;
use crate::forme_bareme::ChampDeLaFormation;
use crate::grammaire::{Cas, ColonneDeTaux, Lecteur, Lu, Qui, Regle};
use crate::mots::TextesDeLaFormation;
use crate::source::{Fondement, Source};
use socle::echec::R;
use socle::grandeurs::{Effectif, Taux};
use socle::valeur_de_texte::{Borne, Palier};

#[derive(Debug, Clone)]
pub struct TauxDeFormation {
    pub effectif: Palier<Effectif>,
    /// `None` : le tableau n'en dit aucun.
    pub taux: Option<Taux>,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct FormationDesPermanents {
    audiovisuel_et_cinema: Vec<TauxDeFormation>,
    espaces_de_loisirs: Vec<TauxDeFormation>,
}

impl FormationDesPermanents {
    pub fn de(&self, champ: ChampDeLaFormation) -> &[TauxDeFormation] {
        match champ {
            ChampDeLaFormation::AudiovisuelEtCinema => &self.audiovisuel_et_cinema,
            ChampDeLaFormation::EspacesDeLoisirs => &self.espaces_de_loisirs,
        }
    }
}

impl Lecteur<'_> {
    /// « Entreprises de 11 à 49 salariés | 1 % | 0,30 % | 1,30 % », sous le titre de son champ.
    fn taux_de_formation(&self, s: &Source, champ: &[Lu]) -> R<TauxDeFormation> {
        let faute = || self.faute(s, "elle n'est pas une ligne du tableau de ce champ");
        let lus = self.lire(s)?;
        let colonne = |c| Lu::Regle(Regle::Colonne(c));
        let suite = lus.strip_prefix(champ).and_then(|l| l.strip_prefix(&[super::notion("variable"), Lu::Effectif, Lu::Qui(Qui::Employeur)])).ok_or_else(faute)?;
        let (effectif, suite) = match suite {
            [Lu::Cas(Cas::MoinsDe(n), true), suite @ ..] => (Palier::Borne(Borne::moins_de(*n)), suite),
            [Lu::Cas(Cas::MoinsDe(n), false), suite @ ..] => (Palier::Borne(Borne::au_moins(*n)), suite),
            [Lu::Nombre(de), Lu::Nombre(a), suite @ ..] => (Palier::De(Effectif::UNE_PERSONNE * *de, Effectif::UNE_PERSONNE * *a), suite),
            _ => return Err(faute()),
        };
        let [legale, Lu::Taux(legal), conventionnelle, dit @ .., totale, Lu::Taux(total)] = suite else { return Err(faute()) };
        if *legale != colonne(ColonneDeTaux::Legal) || *conventionnelle != colonne(ColonneDeTaux::Conventionnel) || *totale != colonne(ColonneDeTaux::Total) {
            return Err(faute());
        }
        let taux = match dit {
            [Lu::Taux(t)] => Some(*t),
            // « 0,20 », dans une colonne de taux.
            [Lu::Nombre(n)] => Some(Taux::UN_POUR_CENT * *n),
            [] => None,
            _ => return Err(faute()),
        };
        if *legal + taux.into_iter().sum::<Taux>() != *total {
            return Err(self.faute(s, "ses taux ne font pas son total"));
        }
        Ok(TauxDeFormation { effectif, taux, source: Fondement::de(vec![s.clone()].into()) })
    }

    pub(super) fn formation_des_permanents(&self, t: &TextesDeLaFormation, formules: &mut Vec<String>) -> R<FormationDesPermanents> {
        let mut lignes = |nom: &str, t: &Fondement, champ: &[Lu]| -> R<Vec<TauxDeFormation>> {
            let taux = t.sources().into_iter().map(|s| self.taux_de_formation(s, champ)).collect::<R<Vec<_>>>()?;
            for l in &taux {
                let dit = match l.taux {
                    Some(t) => format!("{} %", socle::texte::virgule(t)),
                    None => "rien".to_string(),
                };
                formules.push(format!("[formation des permanents, {}, effectif {:?}] = {}", nom, l.effectif, dit));
            }
            Ok(taux)
        };
        let audiovisuel_et_cinema = lignes("audiovisuel et cinéma", &t.audiovisuel_et_cinema, &[Lu::Qui(Qui::Employeur), notion("audiovisuel"), Lu::Regle(Regle::Et), notion("production_cinematographique")])?;
        let espaces_de_loisirs = lignes("espaces de loisirs", &t.espaces_de_loisirs, &[Lu::Qui(Qui::Employeur), notion("espaces_de_loisirs")])?;
        Ok(FormationDesPermanents { audiovisuel_et_cinema, espaces_de_loisirs })
    }
}
