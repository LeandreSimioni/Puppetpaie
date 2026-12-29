//! LE VOCABULAIRE : les mots qu'une regle emploie, chacun defini une seule fois (`vocabulaire.json`), par un texte du dehors (un
//! code, le BOSS, une convention) ou par la page de l'editeur (`source::DECISIONS`). Une regle qui dit « heure
//! supplementaire » prend sa definition ici, et ses textes suivent le calcul (`fonde::Fonde`) ; un article qui change fait
//! sonner tout ce qui s'appuie dessus (`textes`, la veille). Les mots de calcul (« par », « les premières ») sont les types
//! du socle, sans texte.

use crate::avis::Selon;
use crate::source::{regle, regles, Fondement};
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresComplementaires, HeuresSupplementaires, Par, Semaines};
use socle::date::{Jour, Periode};
use socle::valeur_de_texte::{Choisi, MajorationDeSalaire, MotsDuTexte};
use std::sync::{Arc, OnceLock};

regles! {
    /// `vocabulaire.json`, entier.
    pub struct Vocabulaire {
        pub duree_legale: DureeLegale,
        pub heure_supplementaire: Definition,
        /// « Les heures supplémentaires se décomptent par semaine. »
        pub decompte_par_semaine: Definition,
        pub semaine: UneSemaine,
        pub heure_complementaire: Definition,
        pub remuneration_horaire: RemunerationHoraire,
        pub majoration_de_salaire: Definition,
        /// Ce que paient des heures en plus.
        pub remuneration_des_heures_en_plus: Definition,
    }
}

regle! {
    /// La duree d'une semaine a temps complet, au-dela de laquelle une heure est supplementaire.
    pub struct DureeLegale {
        pub par_semaine: Par<Heures, Semaines>,
    }
}

regle! {
    /// D'ou a ou va une semaine (`semaine_du`).
    pub struct UneSemaine {
        pub va: Choisi<JoursDeLaSemaine>,
    }
}

socle::choix_dits! {
    pub enum JoursDeLaSemaine {
        DuLundiAuDimanche = "la semaine débute le lundi à 0 heure et se termine le dimanche à 24 heures",
    }
}

regle! {
    /// LA REMUNERATION HORAIRE que la majoration des heures en plus multiplie : la remuneration soumise du mois sur ses heures
    /// (`heures_en_plus::remuneration_horaire`, `heures_en_plus::PrimesDuTravail`).
    pub struct RemunerationHoraire {
        pub mot: MotsDuTexte,
        /// Les rubriques soumises qui n'y entrent pas.
        pub hors: crate::catalogue::RubriquesDites,
    }
}

regle! {
    /// UN MOT ET CE QUI LE DEFINIT : sa source, un texte du dehors ou la page de l'editeur, ecrit le mot.
    pub struct Definition {
        pub mot: MotsDuTexte,
    }
}

impl Definition {
    pub fn texte(&self) -> &Fondement {
        &self.source
    }
}

/// Le vocabulaire, livre.
pub const MOTS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("vocabulaire.json");
const ILLISIBLE: &str = socle::du_logiciel!("Le vocabulaire livré avec le logiciel ne se lit pas.");

/// LA SEULE LECTURE DE `vocabulaire.json`.
pub fn mots() -> R<Arc<Vocabulaire>> {
    static CACHE: OnceLock<Arc<Vocabulaire>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/vocabulaire.json"), ILLISIBLE, Ok)
}

/// LA DUREE LEGALE D'UNE SEMAINE a temps complet.
pub fn duree_legale() -> R<Par<Heures, Semaines>> {
    Ok(mots()?.duree_legale.par_semaine)
}

/// LA SEMAINE OU TOMBE LE JOUR `j`.
#[track_caller]
pub fn semaine_du(j: Jour) -> R<Periode> {
    mots()?.semaine.va.fait(|c| match c {
        JoursDeLaSemaine::DuLundiAuDimanche => Periode::semaine_civile(j),
    })
}

/// UN MOT DE LA LOI QUE LE CALCUL PORTE DANS UN TYPE : ses definitions suivent toute valeur qui en est faite. Un type qui n'en
/// a pas ne passe pas la ou une regle en demande un.
#[diagnostic::on_unimplemented(message = "« {Self} » n'a pas de définition : un mot en a une, dans `vocabulaire.json`")]
pub trait Defini {
    fn definition() -> R<Selon>;
}

impl Defini for HeuresSupplementaires {
    fn definition() -> R<Selon> {
        let m = mots()?;
        Ok(Selon::from(m.heure_supplementaire.texte()).joint(&m.duree_legale.source).joint(m.decompte_par_semaine.texte()).joint(&m.semaine.source))
    }
}

impl Defini for HeuresComplementaires {
    fn definition() -> R<Selon> {
        Ok(mots()?.heure_complementaire.texte().into())
    }
}

impl Defini for MajorationDeSalaire {
    fn definition() -> R<Selon> {
        Ok(mots()?.majoration_de_salaire.texte().into())
    }
}
