//! LES CONTRATS D'ALTERNANCE : l'apprentissage (`contrat_d_apprentissage`) et la professionnalisation, a duree determinee ou
//! au debut d'un CDI, et le salaire minimum de chacun. Le salarie en professionnalisation cotise comme un autre ; `contrat-de-professionnalisation-base.json`
//! designe ses textes.

use std::sync::{Arc, OnceLock};

use crate::avis::{Raison, Selon};
use crate::contrat_d_apprentissage::Formation;
use crate::dit;
use crate::natures::DispositifDePolitiquePublique;
use crate::source::{regles as groupe, Fondement};
use socle::conditions::{BacPro, DejaCeNiveau};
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
    Professionnalisation { bac_pro: BacPro },
}

impl Alternance {
    pub fn sans_son_diplome(self) -> Alternance {
        Alternance {
            contrat: match self.contrat {
                ContratDAlternance::Apprentissage(f) => ContratDAlternance::Apprentissage(Formation { deja_ce_niveau: DejaCeNiveau::si(false), ..f }),
                ContratDAlternance::Professionnalisation { bac_pro: _ } => ContratDAlternance::Professionnalisation { bac_pro: BacPro::si(false) },
            },
            jusqu_au: self.jusqu_au,
        }
    }
}

impl ContratDAlternance {
    /// LE DISPOSITIF QUE LA DSN EN DECLARE ; `onze` : la compagnie a l'effectif de `DispositifDUnApprenti`.
    pub fn dispositif(&self, onze: bool) -> socle::echec::R<DispositifDePolitiquePublique> {
        Ok(match self {
            ContratDAlternance::Apprentissage(_) => crate::regles::regles()?.dispositif_d_un_apprenti.codes(onze).dispositif,
            ContratDAlternance::Professionnalisation { .. } => DispositifDePolitiquePublique::Professionnalisation,
        })
    }

    /// Les textes de tous ses minimums, selon l'age : ce qui fonde de demander la naissance.
    pub fn textes_des_minimums(&self) -> R<Selon> {
        match self {
            ContratDAlternance::Apprentissage(_) => crate::contrat_d_apprentissage::textes_des_minimums(),
            ContratDAlternance::Professionnalisation { .. } => {
                let regles = &crate::grammaire::calculs()?.mesures.professionnalisation;
                Ok(Selon::from(&regles.adultes.source).avec(&regles.jeunes.source))
            }
        }
    }

    /// LE SALAIRE MINIMUM du salarie ne le `naissance`, pour la paie du mois du `jour`, d'un contrat commence le `debut`. Son
    /// age est celui qu'il avait la veille du premier jour du mois (D. 6222-31, D. 6325-16 : « à partir du premier jour du
    /// mois suivant le jour où le titulaire du contrat a atteint l'âge indiqué »).
    pub fn minimum(&self, naissance: &Jour, debut: &Jour, jour: &Jour) -> R<Minimum> {
        let age = Anciennete::age(naissance, &jour.mois_civil().precedent().dernier_jour());
        match self {
            ContratDAlternance::Apprentissage(f) => {
                let annee = crate::contrat_d_apprentissage::annee_au(f.annee_au_debut, debut, jour)?;
                crate::contrat_d_apprentissage::minimum(age, annee, f.deja_ce_niveau)
            }
            ContratDAlternance::Professionnalisation { bac_pro } => {
                let regles = &crate::grammaire::calculs()?.mesures.professionnalisation;
                let pourquoi = dit!("à son âge et avec son diplôme");
                let adultes = &regles.adultes;
                if adultes.age.reportee(Anciennete::from).retient(age) {
                    return Ok(Minimum { part_du_smic: Taux::CENT_POUR_CENT, part_du_conventionnel: Some(adultes.part_du_conventionnel), majoree: None, pourquoi: Raison::de(pourquoi, &adultes.source) });
                }
                let jeunes = &regles.jeunes;
                let part = match jeunes.avant.reportee(Anciennete::from).retient(age) {
                    true => jeunes.part_avant,
                    false => jeunes.part_ensuite,
                };
                let part_du_smic = match bac_pro.vraie() {
                    true => part.au_bac_pro,
                    false => part.sans,
                };
                Ok(Minimum { part_du_smic, part_du_conventionnel: None, majoree: None, pourquoi: Raison::de(pourquoi, &jeunes.source) })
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
    pub majoree: Option<crate::contrat_d_apprentissage::PartMajoree>,
    /// Ce dont cette part depend, tel que l'avertissement le dit, et le texte qui la fixe.
    pub pourquoi: Raison,
}

groupe! {
    /// `contrat-de-professionnalisation-base.json`, entier.
    pub struct TextesDeLaProfessionnalisation {
        pub jeunes: Fondement,
        pub jeunes_au_bac_pro: Fondement,
        pub adultes: Fondement,
        pub adultes_et_la_convention: Fondement,
    }
}

/// LA SEULE LECTURE DE `contrat-de-professionnalisation-base.json` : sa forme.
pub fn regles() -> R<Arc<TextesDeLaProfessionnalisation>> {
    static CACHE: OnceLock<Arc<TextesDeLaProfessionnalisation>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        crate::donnee!("contrat-de-professionnalisation-base.json"),
        socle::du_logiciel!("Les règles du contrat de professionnalisation livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}
