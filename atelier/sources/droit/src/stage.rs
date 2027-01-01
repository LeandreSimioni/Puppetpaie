//! LE STAGE D'UN ETUDIANT : la franchise de sa gratification, quand elle est obligatoire, sa duree au plus. `stage-base.json`
//! designe les textes, la grammaire les lit.

use std::sync::{Arc, OnceLock};

use crate::grammaire::mesures::StageDeLaLoi;
use crate::source::{regles, Fondement};
use socle::date::{Duree, EnMois};
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, Montant, Par};

regles! {
    /// `stage-base.json`, entier.
    pub struct TextesDuStage {
        pub franchise: Fondement,
        pub gratification: Fondement,
        pub duree: Fondement,
        pub presence: Fondement,
    }
}

impl StageDeLaLoi {
    /// LA FRANCHISE D'UNE HEURE DE STAGE, au plafond horaire `plafond` de l'annee, et le minimum d'une gratification obligatoire.
    pub fn franchise_horaire(&self, plafond: Par<Montant, Heures>) -> Par<Montant, Heures> {
        plafond.fois_taux(self.franchise.part_du_plafond_horaire)
    }

    /// LES HEURES DE `jours` JOURS DE PRESENCE.
    pub fn heures_de(&self, jours: Jours) -> Heures {
        self.presence.heures * jours
    }

    /// Les textes d'une gratification due : au-dela de quelle duree, et combien par heure.
    pub fn textes_de_la_gratification(&self) -> crate::avis::Selon {
        crate::avis::Selon::from(&self.gratification.source).avec(&self.franchise.source)
    }

    /// Le texte de la duree d'un stage, au plus.
    pub fn texte_de_la_duree(&self) -> &Fondement {
        &self.duree.source
    }

    fn heures_du_stage(&self, duree: Duree<EnMois>) -> Heures {
        self.heures_de(self.presence.jours * duree.en_nombre())
    }

    /// La gratification est-elle obligatoire pour un stage de `heures` heures ?
    pub fn gratification_obligatoire(&self, heures: Heures) -> bool {
        self.gratification.au_dela.reportee(|d| self.heures_du_stage(d)).retient(heures)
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
pub fn regles() -> R<Arc<TextesDuStage>> {
    static CACHE: OnceLock<Arc<TextesDuStage>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        crate::donnee!("stage-base.json"),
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
        let r = &crate::grammaire::calculs().unwrap().mesures.stage;
        let nombre = |n: &str| socle::grandeurs::lu::norme::<Par<Montant, Heures>>(n).unwrap();
        assert_eq!(r.franchise_horaire(nombre("30.00")), nombre("4.50"));
        let heures = |h: &str| socle::grandeurs::lu::norme::<Heures>(h).unwrap();
        assert!(!r.gratification_obligatoire(heures("308.00")));
        assert!(r.gratification_obligatoire(heures("309.00")));
        assert!(!r.trop_long(heures("924.00")));
    }
}
