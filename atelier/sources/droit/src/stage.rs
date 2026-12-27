//! LE STAGE D'UN ETUDIANT (C. educ. L. 124-1 et suivants) : la franchise de sa gratification, quand elle est obligatoire, sa
//! duree au plus. Les valeurs sont dans `stage-base.json`.

use std::sync::{Arc, OnceLock};

use crate::avis::texte_de;
use crate::source::{forme_notee, Fondement};
use socle::date::{Duree, EnMois};
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresParUnite, Jours, MontantUnitaire, Taux};

forme_notee! {
    /// `stage-base.json`, entier.
    pub struct ReglesDuStage {
        gratification: Gratification,
        obligatoire: Obligatoire,
        duree: DureeDuStage,
        presence: Presence,
    }
}

forme_notee! {
    /// La part du plafond horaire de la securite sociale que chaque heure de stage exonere, et qu'une gratification
    /// obligatoire atteint au moins.
    pub struct Gratification {
        part_du_plafond_horaire: Taux,
    }
}

forme_notee! {
    /// La gratification est obligatoire au-dela de ce nombre de mois de stage.
    pub struct Obligatoire {
        #[serde(deserialize_with = "Duree::en_mois")]
        au_dela_de_mois: Duree<EnMois>,
    }
}

forme_notee! {
    /// La duree d'un stage, au plus, par annee d'enseignement.
    pub struct DureeDuStage {
        #[serde(deserialize_with = "Duree::en_mois")]
        mois_au_plus: Duree<EnMois>,
    }
}

forme_notee! {
    /// Ce que vaut un mois de stage : ses jours de presence, chacun de sept heures.
    pub struct Presence {
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        jours_par_mois: Jours,
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        heures_par_jour: HeuresParUnite,
    }
}

impl ReglesDuStage {
    /// LA FRANCHISE D'UNE HEURE DE STAGE, au plafond horaire `plafond` de l'annee : ce qui ne cotise pas de la gratification
    /// d'une heure, et le minimum d'une gratification obligatoire (4,50 € en 2026).
    pub fn franchise_horaire(&self, plafond: MontantUnitaire) -> MontantUnitaire {
        plafond.fois_taux(self.gratification.part_du_plafond_horaire)
    }

    /// LES HEURES DE `jours` JOURS DE PRESENCE.
    pub fn heures_de(&self, jours: Jours) -> Heures {
        jours * self.presence.heures_par_jour
    }

    /// Les textes d'une gratification due : au-dela de quelle duree, et combien par heure.
    pub fn textes_de_la_gratification(&self) -> R<crate::avis::Selon> {
        let due = texte_de(&self.obligatoire.source, &FICHIER, "obligatoire")?;
        Ok(crate::avis::Selon::from(due).avec(texte_de(&self.gratification.source, &FICHIER, "gratification")?))
    }

    /// Le texte de la duree d'un stage, au plus.
    pub fn texte_de_la_duree(&self) -> R<&Fondement> {
        texte_de(&self.duree.source, &FICHIER, "duree")
    }

    /// La gratification est-elle obligatoire pour un stage de `heures` heures : « à partir de la 309ème heure » ?
    pub fn gratification_obligatoire(&self, heures: Heures) -> bool {
        heures > self.heures_de(self.presence.jours_par_mois.fois(self.obligatoire.au_dela_de_mois.compte()))
    }

    /// La duree d'un stage, au plus.
    pub fn duree_au_plus(&self) -> Heures {
        self.heures_de(self.presence.jours_par_mois.fois(self.duree.mois_au_plus.compte()))
    }

    /// Un stage de `heures` heures depasse-t-il sa duree au plus ?
    pub fn trop_long(&self, heures: Heures) -> bool {
        heures > self.duree_au_plus()
    }
}

const FICHIER: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("stage-base.json");

/// LA SEULE LECTURE DE `stage-base.json` : sa forme.
pub fn regles() -> R<Arc<ReglesDuStage>> {
    static CACHE: OnceLock<Arc<ReglesDuStage>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        include_str!("../../../../logiciel/donnees/stage-base.json"),
        socle::du_logiciel!("Les règles du stage livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C. educ. L. 124-6 ; Urssaf : « Soit 4,50 € par heure de stage effectuée en 2026 », « ou à partir de la 309ème heure ».
    #[test]
    fn la_franchise_d_une_heure_et_la_gratification_obligatoire() {
        let r = regles().unwrap();
        let nombre = |n: &str| socle::grandeurs::lu::norme::<socle::grandeurs::Montant>(n).unwrap().pour_une_unite();
        assert_eq!(r.franchise_horaire(nombre("30.00")), nombre("4.50"));
        let heures = |h: &str| socle::grandeurs::lu::norme::<Heures>(h).unwrap();
        assert!(!r.gratification_obligatoire(heures("308.00")));
        assert!(r.gratification_obligatoire(heures("309.00")));
        assert!(!r.trop_long(heures("924.00")));
    }
}
