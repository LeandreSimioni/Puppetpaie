//! LES REGLES QUE LA LOI CHIFFRE ET QU'AUCUNE AUTRE DONNEE NE PORTE (`regles-base.json`) : chaque valeur avec le texte qui
//! la dit (`source::regle!`). Le calcul prend la valeur, l'avis qui l'explique prend la `source` de la meme regle.

use std::sync::{Arc, OnceLock};

use crate::source::{regle, Fondement};
use socle::echec::R;
use socle::date::{Duree, EnJours, EnMois};
use socle::grandeurs::{Effectif, Heures, Taux};
use socle::mois::MoisDeLAnnee;
use socle::valeur_de_texte::Borne;

/// `regles-base.json`, entier.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regles {
    pub contribution_supplementaire_a_l_apprentissage: ContributionSupplementaire,
    pub duree_maximale_du_travail: DureeMaximaleDuTravail,
    pub periode_d_essai: PeriodeDEssai,
}

/// LA SEULE LECTURE DE `regles-base.json` : sa forme.
pub fn regles() -> R<Arc<Regles>> {
    static CACHE: OnceLock<Arc<Regles>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/regles-base.json"), socle::du_logiciel!("Les règles de la loi livrées avec le logiciel ne se lisent pas."), Ok)
}

/// La contribution supplementaire a l'apprentissage (C. trav. L6242-1), que `declarations::csa` calcule.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionSupplementaire {
    pub redevables: Redevables,
    /// Dans l'ordre du texte : la premiere qui retient la part d'alternants. Aucune : rien n'est du.
    pub tranches: Vec<TrancheDAlternants>,
    pub grand_effectif: GrandEffectif,
    pub progression: ProgressionDesAlternants,
    pub alsace_moselle: PartEnAlsaceMoselle,
    pub declaration: MoisDUneDeclaration,
    /// Ce sur quoi elle se calcule.
    pub assiette: Fondement,
}

regle! {
    /// Les entreprises qui la doivent.
    pub struct Redevables {
        pub effectif: Borne<Effectif>,
    }
}

regle! {
    /// Le taux du pour une part d'alternants.
    pub struct TrancheDAlternants {
        pub part: Borne<Taux>,
        pub taux: Taux,
    }
}

regle! {
    /// Pour un tel effectif, le taux de la premiere tranche devient celui-ci.
    pub struct GrandEffectif {
        pub effectif: Borne<Effectif>,
        pub taux: Taux,
    }
}

regle! {
    /// L'exoneration : cette part d'alternants, et cette hausse de leur effectif sur l'annee d'avant.
    pub struct ProgressionDesAlternants {
        pub part: Borne<Taux>,
        pub hausse: Borne<Taux>,
    }
}

regle! {
    /// La part des taux qu'un etablissement d'Alsace-Moselle paie.
    pub struct PartEnAlsaceMoselle {
        pub part: Taux,
    }
}

regle! {
    /// Le mois dont la DSN porte la declaration de l'annee d'avant.
    pub struct MoisDUneDeclaration {
        pub mois: MoisDeLAnnee,
    }
}

impl ContributionSupplementaire {
    /// LE TAUX DU pour cette part d'`alternants` (IV) ; `None` quand aucune tranche ne la retient.
    pub fn taux(&self, alternants: Taux, grand_effectif: bool) -> Option<Taux> {
        let rang = self.tranches.iter().position(|t| t.part.retient(alternants))?;
        Some(if rang == 0 && grand_effectif { self.grand_effectif.taux } else { self.tranches[rang].taux })
    }

    /// LES ALTERNANTS SONT-ILS ASSEZ PLUS NOMBREUX que l'annee d'`avant` pour l'exoneration (II) ?
    pub fn en_progression(&self, avant: Effectif, alternants: Effectif) -> bool {
        self.progression.hausse.reportee(|hausse| avant + avant.fois_taux(hausse)).retient(alternants)
    }

    /// Le grand effectif ne change que le taux de la premiere tranche : en est-elle, cette part d'alternants ?
    pub fn premiere_tranche(&self, alternants: Taux) -> bool {
        self.tranches.first().is_some_and(|t| t.part.retient(alternants))
    }
}

/// LES DUREES MAXIMALES DU TRAVAIL (C. trav. L3121-18 a L3121-24), que `engagement::duree` compare aux heures saisies.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DureeMaximaleDuTravail {
    pub journee: HeuresAuPlus,
    /// La journee qu'une convention ou un accord ne peut pas depasser.
    pub journee_convenue: HeuresAuPlus,
    pub semaine: HeuresAuPlus,
    pub moyenne: MoyenneAuPlus,
}

regle! {
    /// Des heures de travail au plus.
    pub struct HeuresAuPlus {
        pub heures: Borne<Heures>,
    }
}

regle! {
    /// Des heures par semaine au plus, en moyenne sur une duree.
    pub struct MoyenneAuPlus {
        pub heures: Borne<Heures>,
        pub sur: Duree<EnJours>,
    }
}

/// LA PERIODE D'ESSAI D'UN CONTRAT, au plus (C. trav. L1242-10 et L1221-19 ; 3090, art. 7.4), que `essai` calcule.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeriodeDEssai {
    pub cdd: EssaiDUnCdd,
    pub ouvriers_et_employes: EssaiDUnCdi,
    pub maitrise_et_techniciens: EssaiDUnCdi,
    pub cadres: EssaiDUnCdi,
    /// Un artiste interprete de la 3090, en CDI.
    pub artistes_3090: EssaiDUnCdi,
}

regle! {
    /// L'essai d'un contrat a duree determinee : `par_semaine`, dans la `limite` pour un `contrat` de cette duree, et dans
    /// la `limite_sinon` pour un autre.
    pub struct EssaiDUnCdd {
        pub par_semaine: Duree<EnJours>,
        pub contrat: Borne<Duree<EnMois>>,
        pub limite: Duree<EnJours>,
        pub limite_sinon: Duree<EnMois>,
    }
}

regle! {
    /// L'essai d'un contrat a duree indeterminee.
    pub struct EssaiDUnCdi {
        pub duree: Duree<EnMois>,
    }
}
