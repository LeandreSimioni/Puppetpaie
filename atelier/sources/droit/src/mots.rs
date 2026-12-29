//! LES MOTS DE LA LOI : ce qu'un texte du dehors (un code, le BOSS, une convention) definit, chacun une seule fois
//! (`mots-de-la-loi.json`). Une regle qui emploie « heure supplementaire » prend sa definition ici, et ses textes suivent le
//! calcul (`fonde::Fonde`) ; un article qui change fait sonner tout ce qui s'appuie dessus (`textes`, la veille). Un mot que
//! l'editeur definit n'est pas ici : il est dans ses decisions, et une definition qui en vient ne se lit pas. Les mots de
//! calcul (« par », « les premières ») sont les types du socle.

use crate::avis::Selon;
use crate::source::{regle, regles, Fondement};
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresComplementaires, HeuresSupplementaires};
use socle::valeur_de_texte::{MajorationDeSalaire, MotsDuTexte};
use std::sync::{Arc, OnceLock};

regles! {
    /// `mots-de-la-loi.json`, entier.
    pub struct MotsDeLaLoi {
        pub duree_legale: DureeLegale,
        pub heure_supplementaire: Definition,
        /// « Les heures supplémentaires se décomptent par semaine. »
        pub decompte_par_semaine: Definition,
        pub semaine: Definition,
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
        pub par_semaine: Heures,
    }
}

regle! {
    /// LA REMUNERATION HORAIRE que la majoration des heures en plus multiplie : la remuneration soumise du mois sur ses heures
    /// (`heures_en_plus::remuneration_horaire`, `heures_en_plus::dans_le_taux_horaire`).
    pub struct RemunerationHoraire {
        pub mot: MotsDuTexte,
    }
    designe {
        /// Les rubriques soumises qui n'y entrent pas (une prime sans lien avec le travail, la compensation d'un frais, ce
        /// qui paie d'autres heures).
        pub hors: Vec<crate::catalogue::RegleDeRubrique>,
    }
}

/// UN MOT ET LE TEXTE DU DEHORS QUI LE DEFINIT : ce texte ecrit le mot, et n'est jamais une decision de l'editeur.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(try_from = "MotEcrit")]
pub struct Definition(MotEcrit);

regle! {
    pub struct MotEcrit {
        pub mot: MotsDuTexte,
    }
}

impl TryFrom<MotEcrit> for Definition {
    type Error = String;
    fn try_from(m: MotEcrit) -> Result<Definition, String> {
        match m.source.sources().iter().any(|s| s.emetteur.est_l_editeur()) {
            true => Err(format!("« {} » : un mot que l'éditeur définit est dans ses décisions, pas dans les mots de la loi", m.mot)),
            false => Ok(Definition(m)),
        }
    }
}

impl socle::valeur_de_texte::Regle for Definition {
    fn citations(&self) -> Vec<&str> {
        self.0.source.citations()
    }
}

impl Definition {
    pub fn texte(&self) -> &Fondement {
        &self.0.source
    }
}

/// Les mots de la loi, livres.
pub const MOTS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("mots-de-la-loi.json");
const ILLISIBLE: &str = socle::du_logiciel!("Les mots de la loi livrés avec le logiciel ne se lisent pas.");

/// LA SEULE LECTURE DE `mots-de-la-loi.json`.
pub fn mots() -> R<Arc<MotsDeLaLoi>> {
    static CACHE: OnceLock<Arc<MotsDeLaLoi>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/mots-de-la-loi.json"), ILLISIBLE, Ok)
}

/// LA DUREE LEGALE D'UNE SEMAINE a temps complet.
pub fn duree_legale() -> R<Heures> {
    Ok(mots()?.duree_legale.par_semaine)
}

/// UN MOT DE LA LOI QUE LE CALCUL PORTE DANS UN TYPE : ses definitions suivent toute valeur qui en est faite. Un type qui n'en
/// a pas ne passe pas la ou une regle en demande un.
#[diagnostic::on_unimplemented(message = "« {Self} » n'a pas de définition : un mot de la loi en a une, dans `mots-de-la-loi.json`")]
pub trait Defini {
    fn definition() -> R<Selon>;
}

impl Defini for HeuresSupplementaires {
    fn definition() -> R<Selon> {
        let m = mots()?;
        Ok(Selon::from(m.heure_supplementaire.texte()).joint(&m.duree_legale.source).joint(m.decompte_par_semaine.texte()).joint(m.semaine.texte()))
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
