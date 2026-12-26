//! LES CONTRATS D'ALTERNANCE : l'apprentissage (`contrat_d_apprentissage`) et la professionnalisation, a duree determinee ou
//! au debut d'un CDI, et le salaire minimum de chacun. Le salarie en professionnalisation cotise comme un autre ; ses valeurs
//! sont dans `contrat-de-professionnalisation-base.json`.

use std::sync::{Arc, OnceLock};

use crate::avis::{texte_de, Raison, Selon};
use crate::contrat_d_apprentissage::Formation;
use crate::dit;
use crate::natures::DispositifDePolitiquePublique;
use crate::source::forme_notee;
use socle::date::{Anciennete, Jour};
use socle::echec::R;
use socle::grandeurs::Taux;

/// CE QUE LA CARTE DIT DE L'ALTERNANCE : le contrat, et le dernier jour de sa periode dans un CDI. « Lorsqu'il est conclu pour
/// une durée indéterminée, le contrat débute par la période d'apprentissage, pendant laquelle il est régi par le présent
/// titre. A l'issue de cette période, la relation contractuelle est régie par les titres II et III du livre II de la première
/// partie » (C. trav. L. 6222-7) ; « l'action de professionnalisation [...] qui se situe au début d'un contrat de
/// professionnalisation à durée indéterminée » (L. 6325-11). Un contrat a duree determinee l'est jusqu'a sa fin
/// (`jusqu_au` : `None`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternance {
    pub contrat: ContratDAlternance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jusqu_au: Option<Jour>,
}

/// LE CONTRAT D'ALTERNANCE : l'apprentissage avec sa formation, la professionnalisation avec le diplome qu'a deja le salarie.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ContratDAlternance {
    Apprentissage(Formation),
    /// `bac_pro` : il est « titulaire d'une qualification au moins égale à celle d'un baccalauréat professionnel » (D. 6325-15).
    Professionnalisation { bac_pro: bool },
}

impl ContratDAlternance {
    /// LE DISPOSITIF QUE LA DSN EN DECLARE (S21.G00.40.008) : 64 ou 65 pour l'apprentissage, selon que la compagnie avait
    /// atteint `onze` salaries l'annee du premier jour, « 61 - Contrat de Professionnalisation »
    /// (`atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`).
    pub fn dispositif(&self, onze: bool) -> DispositifDePolitiquePublique {
        match self {
            ContratDAlternance::Apprentissage(_) => crate::contrat_d_apprentissage::dispositif(onze),
            ContratDAlternance::Professionnalisation { .. } => DispositifDePolitiquePublique::Professionnalisation,
        }
    }

    /// Les textes de tous ses minimums, selon l'age : ce qui fonde de demander la naissance.
    pub fn textes_des_minimums(&self) -> R<Selon> {
        let fondements: Vec<_> = match self {
            ContratDAlternance::Apprentissage(_) => crate::contrat_d_apprentissage::textes_des_minimums()?,
            ContratDAlternance::Professionnalisation { .. } => regles()?.minimums.iter().map(|m| texte_de(&m.source, &FICHIER, "minimums").cloned()).collect::<R<_>>()?,
        };
        let (premier, autres) = fondements.split_first().ok_or_else(|| socle::fichiers::absent("minimums"))?;
        Ok(autres.iter().fold(Selon::from(premier), |s, f| s.avec(f)))
    }

    /// LE SALAIRE MINIMUM du salarie ne le `naissance`, pour la paie du mois du `jour`, d'un contrat commence le `debut`. Son
    /// age est celui qu'il avait la veille du premier jour du mois (D. 6222-31, D. 6325-16 : « à partir du premier jour du
    /// mois suivant le jour où le titulaire du contrat a atteint l'âge indiqué »).
    pub fn minimum(&self, naissance: &Jour, debut: &Jour, jour: &Jour) -> R<Minimum> {
        let age = Anciennete::age(naissance, &jour.mois_civil().precedent().dernier_jour());
        match self {
            ContratDAlternance::Apprentissage(f) => {
                let annee = crate::contrat_d_apprentissage::annee_au(f.annee_au_debut, debut, jour);
                crate::contrat_d_apprentissage::minimum(age, annee)
            }
            ContratDAlternance::Professionnalisation { bac_pro } => {
                let regles = regles()?;
                let m = regles
                    .minimums
                    .iter()
                    .find(|m| m.moins_de.is_none_or(|ans| age < Anciennete::ans(ans)))
                    .ok_or_else(|| socle::fichiers::absent("minimums"))?;
                Ok(Minimum {
                    part_du_smic: match bac_pro {
                        true => m.part_du_smic_au_bac_pro,
                        false => m.part_du_smic,
                    },
                    part_du_conventionnel: m.part_du_conventionnel,
                    pourquoi: Raison::de(dit!("à son âge et avec son diplôme"), texte_de(&m.source, &FICHIER, "minimums")?),
                })
            }
        }
    }
}

/// LE SALAIRE MINIMUM D'UN SALARIE EN ALTERNANCE pour un mois : sa part du SMIC, et la part du minimum conventionnel de son
/// emploi qui vaut quand elle est superieure (`None` : aucune).
#[derive(Debug, Clone, PartialEq)]
pub struct Minimum {
    pub part_du_smic: Taux,
    pub part_du_conventionnel: Option<Taux>,
    /// Ce dont cette part depend, tel que l'avertissement le dit, et le texte qui la fixe.
    pub pourquoi: Raison,
}

forme_notee! {
    /// `contrat-de-professionnalisation-base.json`, entier.
    pub struct ReglesDeLaProfessionnalisation {
        pub minimums: Vec<MinimumDeProfessionnalisation>,
    }
}

forme_notee! {
    /// Le salaire minimum d'un salarie en professionnalisation qui a moins de `moins_de` ans (`None` : la derniere tranche
    /// d'age).
    pub struct MinimumDeProfessionnalisation {
        pub moins_de: Option<u32>,
        pub part_du_smic: Taux,
        /// Celle du titulaire d'un baccalaureat professionnel, ou plus.
        pub part_du_smic_au_bac_pro: Taux,
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub part_du_conventionnel: Option<Taux>,
    }
}

const FICHIER: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("contrat-de-professionnalisation-base.json");

/// LA SEULE LECTURE DE `contrat-de-professionnalisation-base.json` : sa forme.
fn regles() -> R<Arc<ReglesDeLaProfessionnalisation>> {
    static CACHE: OnceLock<Arc<ReglesDeLaProfessionnalisation>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        include_str!("../../../../logiciel/donnees/contrat-de-professionnalisation-base.json"),
        socle::du_logiciel!("Les règles du contrat de professionnalisation livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C. trav. D. 6325-15, D. 6325-16 et D. 6325-18.
    #[test]
    fn le_minimum_en_professionnalisation() {
        let jour = |j: &str| -> Jour { socle::forme::lire_texte(&format!("\"{}\"", j), "le jour du test").unwrap() };
        let m = |ne: &str, bac_pro: bool, paie: &str| {
            let m = ContratDAlternance::Professionnalisation { bac_pro }.minimum(&jour(ne), &jour("2026-09-01"), &jour(paie)).unwrap();
            (m.part_du_smic, m.part_du_conventionnel)
        };
        assert_eq!(m("2006-01-10", false, "2026-12-31"), (Taux::points(55), None));
        assert_eq!(m("2006-01-10", true, "2027-01-31"), (Taux::points(65), None), "vingt et un ans en janvier : le mois suivant");
        assert_eq!(m("2006-01-10", true, "2027-02-28"), (Taux::points(80), None));
        assert_eq!(m("1998-01-10", true, "2026-12-31"), (Taux::points(100), Some(Taux::points(85))));
    }
}
