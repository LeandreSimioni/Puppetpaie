//! LE STAGE D'UN ETUDIANT (C. educ. L. 124-1 et suivants) : la franchise de sa gratification, quand elle est obligatoire, sa
//! duree au plus. Les valeurs sont dans `stage-base.json`.

use std::sync::{Arc, OnceLock};

use crate::source::{regle, regles, Fondement};
use socle::date::{Duree, EnMois};
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, Montant, NombreDeMois, Par, Taux};
use socle::valeur_de_texte::Borne;

regles! {
    /// `stage-base.json`, entier.
    pub struct ReglesDuStage {
        pub gratification: Gratification,
        pub obligatoire: Obligatoire,
        pub duree: DureeDuStage,
        pub presence: Presence,
    }
}

regle! {
    /// La part du plafond horaire de la securite sociale que chaque heure de stage exonere, et qu'une gratification
    /// obligatoire atteint au moins.
    pub struct Gratification {
        pub part_du_plafond_horaire: Taux,
    }
}

regle! {
    /// La duree du stage dont la gratification est obligatoire.
    pub struct Obligatoire {
        pub duree: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// La duree d'un stage, au plus, par annee d'enseignement.
    pub struct DureeDuStage {
        pub duree: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// Ce que vaut un mois de stage : ses jours de presence, chacun de sept heures.
    pub struct Presence {
        pub jours_par_mois: Par<Jours, NombreDeMois>,
        pub heures_par_jour: Par<Heures, Jours>,
    }
}

impl ReglesDuStage {
    /// LA FRANCHISE D'UNE HEURE DE STAGE, au plafond horaire `plafond` de l'annee : ce qui ne cotise pas de la gratification
    /// d'une heure, et le minimum d'une gratification obligatoire (4,50 € en 2026).
    pub fn franchise_horaire(&self, plafond: Par<Montant, Heures>) -> Par<Montant, Heures> {
        plafond.fois_taux(self.gratification.part_du_plafond_horaire)
    }

    /// LES HEURES DE `jours` JOURS DE PRESENCE.
    pub fn heures_de(&self, jours: Jours) -> Heures {
        self.presence.heures_par_jour * jours
    }

    /// Les textes d'une gratification due : au-dela de quelle duree, et combien par heure.
    pub fn textes_de_la_gratification(&self) -> crate::avis::Selon {
        crate::avis::Selon::from(&self.obligatoire.source).avec(&self.gratification.source)
    }

    /// Le texte de la duree d'un stage, au plus.
    pub fn texte_de_la_duree(&self) -> &Fondement {
        &self.duree.source
    }

    /// Les heures de presence d'un stage de cette duree.
    fn heures_du_stage(&self, duree: Duree<EnMois>) -> Heures {
        self.heures_de(self.presence.jours_par_mois * duree.en_nombre())
    }

    /// La gratification est-elle obligatoire pour un stage de `heures` heures : « à partir de la 309ème heure » ?
    pub fn gratification_obligatoire(&self, heures: Heures) -> bool {
        self.obligatoire.duree.reportee(|d| self.heures_du_stage(d)).retient(heures)
    }

    /// La duree d'un stage, au plus.
    pub fn duree_au_plus(&self) -> Heures {
        self.heures_du_stage(self.duree.duree.nombre())
    }

    /// Un stage de `heures` heures depasse-t-il sa duree au plus ?
    pub fn trop_long(&self, heures: Heures) -> bool {
        !self.duree.duree.reportee(|d| self.heures_du_stage(d)).retient(heures)
    }
}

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
        let nombre = |n: &str| socle::grandeurs::lu::norme::<Par<Montant, Heures>>(n).unwrap();
        assert_eq!(r.franchise_horaire(nombre("30.00")), nombre("4.50"));
        let heures = |h: &str| socle::grandeurs::lu::norme::<Heures>(h).unwrap();
        assert!(!r.gratification_obligatoire(heures("308.00")));
        assert!(r.gratification_obligatoire(heures("309.00")));
        assert!(!r.trop_long(heures("924.00")));
    }
}
