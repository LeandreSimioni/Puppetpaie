//! LES REGLES QUE LA LOI CHIFFRE ET QU'AUCUNE AUTRE DONNEE NE PORTE (`regles-base.json`) : chaque valeur avec le texte qui
//! la dit (`source::regle!`). Le calcul prend la valeur, l'avis qui l'explique prend la `source` de la meme regle.

use std::sync::{Arc, OnceLock};

use crate::source::{regle, Fondement};
use socle::echec::R;
use socle::date::{Duree, EnJours, EnMois};
use socle::grandeurs::{Effectif, Heures, Taux};
use socle::mois::{JourDUnMois, MoisDeLAnnee};
use socle::valeur_de_texte::Borne;

/// `regles-base.json`, entier.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regles {
    pub contribution_supplementaire_a_l_apprentissage: ContributionSupplementaire,
    pub duree_maximale_du_travail: DureeMaximaleDuTravail,
    pub periode_d_essai: PeriodeDEssai,
    pub effectifs: SeuilsDEffectif,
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

/// CE QUI DEPEND DU NOMBRE DE SALARIES, que `contexte::EffectifsParAnnee` compare a l'effectif de la compagnie.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeuilsDEffectif {
    pub franchissement: Franchissement,
    pub versement_mobilite: SeuilDEffectif,
    /// La taxe d'apprentissage et la formation, sur la paie d'un apprenti.
    pub paie_d_un_apprenti: SeuilDEffectif,
    pub formation_professionnelle: SeuilDEffectif,
    pub fnal: SeuilDEffectif,
    pub forfait_social: SeuilDEffectif,
    pub comite: ComiteSocialEtEconomique,
    /// La contribution au FNAS de la CCNEAC, qui suit le comite de la compagnie.
    pub fnas_par_comite: SeuilDEffectif,
    pub deduction_des_heures_supplementaires: SeuilDEffectif,
    pub travailleurs_handicapes: SeuilDEffectif,
    pub echeance_de_la_dsn: EcheanceDeLaDsn,
    pub effort_de_construction: SeuilDEffectif,
    /// L'exemption de la CASC-SVP (3090).
    pub hors_de_la_casc: SeuilDEffectif,
}

impl SeuilsDEffectif {
    /// CE SEUIL EST-IL DE CEUX QU'UNE CASE DE LA FICHE DIT (« au moins cinquante salariés »,
    /// `fiche::ChampsEntreprise::cinquante_salaries_et_plus`) ? A partir du premier d'entre eux, l'echeance du 5.
    pub fn que_la_fiche_dit(&self, seuil: Borne<Effectif>) -> bool {
        seuil.nombre() >= self.echeance_de_la_dsn.effectif.nombre()
    }
}

regle! {
    /// Un effectif qu'un texte pose.
    pub struct SeuilDEffectif {
        pub effectif: Borne<Effectif>,
    }
}

regle! {
    /// Les annees civiles consecutives au bout desquelles un seuil est franchi.
    pub struct Franchissement {
        pub annees: Duree<EnMois>,
    }
}

regle! {
    /// Le comite social et economique : l'`effectif` qui l'exige, atteint `pendant` tant de mois, et le `mandat` de ses elus.
    pub struct ComiteSocialEtEconomique {
        pub effectif: Borne<Effectif>,
        pub pendant: Duree<EnMois>,
        pub mandat: Duree<EnMois>,
    }
}

regle! {
    /// Le jour du mois suivant ou la DSN est due : `jour` pour cet effectif, `jour_sinon` pour un autre.
    pub struct EcheanceDeLaDsn {
        pub effectif: Borne<Effectif>,
        pub jour: JourDUnMois,
        pub jour_sinon: JourDUnMois,
    }
}

/// UN SEUIL D'EFFECTIF QUE LE BAREME ET LE BORDEREAU NOMMENT : son nombre est dans les regles, une fois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeuilNomme {
    FormationProfessionnelle,
    Fnal,
}

impl SeuilNomme {
    /// Sa regle.
    pub fn regle(self, regles: &Regles) -> &SeuilDEffectif {
        match self {
            SeuilNomme::FormationProfessionnelle => &regles.effectifs.formation_professionnelle,
            SeuilNomme::Fnal => &regles.effectifs.fnal,
        }
    }
}
