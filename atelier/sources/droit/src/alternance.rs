//! LES CONTRATS D'ALTERNANCE : l'apprentissage (`contrat_d_apprentissage`) et la professionnalisation, a duree determinee ou
//! au debut d'un CDI, et le salaire minimum de chacun. Le salarie en professionnalisation cotise comme un autre ; ses valeurs
//! sont dans `contrat-de-professionnalisation-base.json`.

use std::sync::{Arc, OnceLock};

use crate::avis::{Raison, Selon};
use crate::contrat_d_apprentissage::Formation;
use crate::dit;
use crate::natures::DispositifDePolitiquePublique;
use crate::source::{regle, regles as groupe};
use socle::date::{Anciennete, Duree, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::Taux;
use socle::valeur_de_texte::Borne;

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

impl Alternance {
    /// Elle sans ce que la DSN n'en declare pas : le diplome qu'a deja le salarie, dont seul son salaire minimum depend.
    pub fn sans_son_diplome(self) -> Alternance {
        Alternance {
            contrat: match self.contrat {
                ContratDAlternance::Apprentissage(f) => ContratDAlternance::Apprentissage(Formation { majoree: false, ..f }),
                ContratDAlternance::Professionnalisation { bac_pro: _ } => ContratDAlternance::Professionnalisation { bac_pro: false },
            },
            jusqu_au: self.jusqu_au,
        }
    }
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
        match self {
            ContratDAlternance::Apprentissage(_) => crate::contrat_d_apprentissage::textes_des_minimums(),
            ContratDAlternance::Professionnalisation { .. } => {
                let regles = regles()?;
                Ok(regles.jeunes.iter().fold(Selon::from(&regles.adultes.source), |s, m| s.avec(&m.source)))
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
                crate::contrat_d_apprentissage::minimum(age, annee, f.majoree)
            }
            ContratDAlternance::Professionnalisation { bac_pro } => {
                let regles = regles()?;
                let pourquoi = dit!("à son âge et avec son diplôme");
                if regles.adultes.age.reportee(Anciennete::from).retient(age) {
                    return Ok(Minimum {
                        part_du_smic: Taux::CENT_POUR_CENT,
                        part_du_conventionnel: Some(regles.adultes.part_du_conventionnel),
                        majoree: None,
                        pourquoi: Raison::de(pourquoi, &regles.adultes.source),
                    });
                }
                let m = regles.jeunes.iter().find(|m| m.age.reportee(Anciennete::from).retient(age)).ok_or_else(|| socle::fichiers::absent("jeunes"))?;
                Ok(Minimum {
                    part_du_smic: match bac_pro {
                        true => m.part_du_smic_au_bac_pro,
                        false => m.part_du_smic,
                    },
                    part_du_conventionnel: None,
                    majoree: None,
                    pourquoi: Raison::de(pourquoi, &m.source),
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
    /// Cette meme part, majoree (`contrat_d_apprentissage::minimum`).
    pub majoree: Option<crate::contrat_d_apprentissage::PartMajoree>,
    /// Ce dont cette part depend, tel que l'avertissement le dit, et le texte qui la fixe.
    pub pourquoi: Raison,
}

/// L'age que son texte borne.
pub type AgeDUnContrat = Borne<Duree<EnMois>>;

groupe! {
    /// `contrat-de-professionnalisation-base.json`, entier.
    pub struct ReglesDeLaProfessionnalisation {
        /// Avant l'age des `adultes`, une tranche d'age apres l'autre.
        pub jeunes: Vec<MinimumDesJeunes>,
        pub adultes: MinimumDesAdultes,
    }
}

regle! {
    /// Le salaire minimum d'un salarie de cet `age`, en part du SMIC.
    pub struct MinimumDesJeunes {
        pub age: AgeDUnContrat,
        pub part_du_smic: Taux,
        /// Celle du titulaire d'un baccalaureat professionnel, ou plus.
        pub part_du_smic_au_bac_pro: Taux,
    }
}

regle! {
    /// Le salaire minimum d'un salarie de cet `age` : le SMIC entier, ou cette part du minimum conventionnel.
    pub struct MinimumDesAdultes {
        pub age: AgeDUnContrat,
        pub part_du_conventionnel: Taux,
    }
}

/// LA SEULE LECTURE DE `contrat-de-professionnalisation-base.json` : sa forme.
pub fn regles() -> R<Arc<ReglesDeLaProfessionnalisation>> {
    static CACHE: OnceLock<Arc<ReglesDeLaProfessionnalisation>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        include_str!("../../../../logiciel/donnees/contrat-de-professionnalisation-base.json"),
        socle::du_logiciel!("Les règles du contrat de professionnalisation livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}
