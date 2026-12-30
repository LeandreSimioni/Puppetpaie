use crate::avis::Selon;
use crate::source::{regle, regles, Fondement};
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresComplementaires, HeuresSupplementaires, Par, Semaines};
use socle::date::{Jour, Periode};
use socle::valeur_de_texte::{Choisi, MajorationDeSalaire, MotsDuTexte};
use std::sync::{Arc, OnceLock};

regles! {
    pub struct Vocabulaire {
        pub duree_legale: DureeLegale,
        pub heure_supplementaire: Definition,
        pub decompte_par_semaine: Definition,
        pub semaine: UneSemaine,
        pub heure_complementaire: Definition,
        pub remuneration_horaire: RemunerationHoraire,
        pub majoration_de_salaire: Definition,
        pub remuneration_des_heures_en_plus: Definition,
        pub remuneration: UnMot,
        pub plafond: UnMot,
        pub cadre: UnMot,
        pub tranche_1: UnMot,
        pub tranche_2: LaTranche2,
        pub tranches_1_et_2: UnMot,
        pub contribution_d_equilibre_technique: UnMot,
        pub apec: UnMot,
        pub assiette_du_chomage: UnMot,
        pub abattement_de_la_csg: UnMot,
        pub employeur: UnMot,
        pub salarie: UnMot,
        pub artiste_du_spectacle: UnMot,
        pub assurances_sociales: UnMot,
        pub assurance_maladie: UneCotisationReduite,
        pub assurance_vieillesse: UnMot,
        pub allocations_familiales: UneCotisationReduite,
        pub accidents_du_travail: UnMot,
        pub versement_mobilite: UnMot,
        pub fonds_national_d_aide_au_logement: LeFnal,
        pub tarif_des_artistes: Fondement,
        pub contribution_sociale_generalisee: UnMot,
        pub part_deductible_de_la_csg: Fondement,
        pub remboursement_de_la_dette_sociale: UnMot,
        pub solidarite_pour_l_autonomie: UnMot,
        pub dialogue_social: UnMot,
    }
}

regle! {
    pub struct DureeLegale {
        pub par_semaine: Par<Heures, Semaines>,
    }
}

regle! {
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
    pub struct RemunerationHoraire {
        pub mot: MotsDuTexte,
        pub hors: crate::catalogue::RubriquesDites,
    }
}

regle! {
    pub struct Definition {
        pub mot: MotsDuTexte,
    }
}

/// LES FACONS DONT LES TEXTES DISENT UN MOT.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(transparent)]
pub struct Facons(Vec<String>);

impl Facons {
    pub(crate) fn toutes(&self) -> &[String] {
        &self.0
    }
}

impl socle::valeur_de_texte::Designation for Facons {}

regle! {
    /// UN MOT, ET LE TEXTE QUI LE DEFINIT.
    pub struct UnMot {} designe {
        pub facons: Facons,
    }
}

regles! {
    /// LA TRANCHE 2 : un mot, deux definitions.
    pub struct LaTranche2 {
        pub retraite_complementaire: Fondement,
        pub prevoyance: Fondement,
    } designe {
        pub facons: Facons,
    }
}

regles! {
    /// UNE COTISATION, ET LE TEXTE QUI LA REDUIT.
    pub struct UneCotisationReduite {
        pub source: Fondement,
        pub reduction: Fondement,
    } designe {
        pub facons: Facons,
    }
}

regles! {
    /// LE FNAL : un mot, deux taux.
    pub struct LeFnal {
        pub moins_de_cinquante_salaries: Fondement,
        pub autres_employeurs: Fondement,
    } designe {
        pub facons: Facons,
    }
}

impl Definition {
    pub fn texte(&self) -> &Fondement {
        &self.source
    }
}

pub const MOTS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("vocabulaire.json");
const ILLISIBLE: &str = socle::du_logiciel!("Le vocabulaire livré avec le logiciel ne se lit pas.");

pub fn mots() -> R<Arc<Vocabulaire>> {
    static CACHE: OnceLock<Arc<Vocabulaire>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/vocabulaire.json"), ILLISIBLE, Ok)
}

pub fn duree_legale() -> R<Par<Heures, Semaines>> {
    Ok(mots()?.duree_legale.par_semaine)
}

#[track_caller]
pub fn semaine_du(j: Jour) -> R<Periode> {
    mots()?.semaine.va.fait(|c| match c {
        JoursDeLaSemaine::DuLundiAuDimanche => Periode::semaine_civile(j),
    })
}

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
