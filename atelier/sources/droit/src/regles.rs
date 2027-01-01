//! LES REGLES GENERALES : leurs textes, livres, et ce que la grammaire y lit.

use std::sync::{Arc, OnceLock};

use crate::permanents::Fondee;
use crate::source::{regle, regles, Fondement};
use socle::echec::R;
use socle::grandeurs::{Effectif, Heures, Montant, Taux};
use socle::mois::{Mois, MoisDeLAnnee};
use socle::pays::CodePays;
use socle::valeur_de_texte::Borne;

regles! {
    /// LES TEXTES DES REGLES GENERALES.
    pub struct TextesDesRegles {
        pub contrats_exclus: TextesDesContratsExclus,
        pub versement_mobilite: Fondee,
        pub declaration_des_travailleurs_handicapes: Fondee,
        pub hors_de_la_taxe_sur_les_salaires: Fondee,
        pub rapport_reduit: Fondee,
        pub union_europeenne: Fondee,
        pub hors_des_traites: Fondee,
        pub espace_economique_europeen: Fondee,
        pub grille_des_cddu_2642: Fondee,
        pub taxe_d_apprentissage_des_associations: Fondee,
        pub garanties_maintenues: Fondee,
        pub indemnite_au_dela_du_du: Fondee,
        pub autres_charges: Fondee,
        pub charges_propres_au_spectacle: Fondee,
        pub modele_du_bulletin: Fondee,
        pub cumul_annuel: Fondee,
        pub dispositif_d_un_apprenti: Fondee,
    }
}

regles! {
    /// La loi, puis les libelles que la norme donne a ces contrats.
    pub struct TextesDesContratsExclus {
        pub loi: Fondement,
        pub dispositifs: Fondement,
        pub motifs_de_recours: Fondement,
    }
}

pub fn textes() -> R<Arc<TextesDesRegles>> {
    static CACHE: OnceLock<Arc<TextesDesRegles>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("regles-base.json"), socle::du_logiciel!("Les règles de la loi livrées avec le logiciel ne se lisent pas."), Ok)
}

/// CE QUE LA GRAMMAIRE LIT DANS LES TEXTES DES REGLES GENERALES.
#[derive(Debug, Clone)]
pub struct Regles {
    pub effectifs: SeuilsDEffectif,
    pub emploi_des_travailleurs_handicapes: EmploiDesTravailleursHandicapes,
    pub taxe_sur_les_salaires: PartTaxeeDesSalaires,
    pub nationalites: Nationalites,
    pub grille_audiovisuelle_2642: HeuresDeLaGrille,
    pub taxe_d_apprentissage_des_associations: TaxeDApprentissageDesAssociations,
    pub garanties_maintenues: GarantiesMaintenues,
    pub indemnite_au_dela_du_du: IndemniteAuDelaDuDu,
    pub lignes_du_bulletin: LignesDuBulletin,
    pub dispositif_d_un_apprenti: DispositifDUnApprenti,
}

pub fn regles() -> R<Arc<Regles>> {
    Ok(crate::grammaire::calculs()?.mesures.regles.clone())
}

#[derive(Debug, Clone)]
pub struct SeuilsDEffectif {
    pub contrats_exclus: ContratsExclus,
    pub versement_mobilite: SeuilDEffectif,
}

#[derive(Debug, Clone)]
pub struct EmploiDesTravailleursHandicapes {
    pub declaration: crate::grammaire::mesures::MoisDeDeclaration,
}

#[derive(Debug, Clone)]
pub struct PartTaxeeDesSalaires {
    pub hors_de_la_taxe: PartSoumiseALaTva,
    pub rapport_reduit: RapportReduit,
}

#[derive(Debug, Clone)]
pub struct Nationalites {
    pub union_europeenne: ListeDEtats,
    pub hors_des_traites: ListeDEtats,
    pub espace_economique_europeen: ListeDEtats,
}

#[derive(Debug, Clone)]
pub struct LignesDuBulletin {
    pub autres_charges: LigneDuBulletin,
    pub propres_au_spectacle: LigneDuBulletin,
    pub modele: crate::bulletins::ModeleDuBulletin,
    pub cumul_annuel: CumulAnnuel,
}

regle! {
    /// Les bulletins de l'annee qu'un bulletin cumule, a partir de ce mois.
    pub struct CumulAnnuel {
        pub depuis: MoisDeLAnnee,
    }
}

regle! {
    pub struct SeuilDEffectif {
        pub effectif: Borne<Effectif>,
    }
}

crate::grammaire::mesures::mesures! {
    pub struct PartSoumiseALaTva {
        pub part: Borne<Taux>,
    }
    pub struct RapportReduit {
        pub tableau: TableauDuRapport,
        pub arrondi: socle::arrondi::Arrondi,
    }
    pub struct ListeDEtats {
        pub etats: Vec<CodePays>,
    }
    pub struct HeuresDeLaGrille {
        pub semaine: Heures,
        pub journee: Heures,
    }
    pub struct TaxeDApprentissageDesAssociations {
        pub depuis: Mois,
        pub motifs: Vec<crate::fiche::MotifNonAssujettissement>,
    }
    pub struct ContratsExclus {
        pub dispositifs: Vec<crate::natures::DispositifDePolitiquePublique>,
        pub motifs_de_recours: Vec<crate::natures::MotifDeRecours>,
    }
    pub struct GarantiesMaintenues {
        pub sauf: Vec<crate::natures::MotifDeRupture>,
    }
    pub struct IndemniteAuDelaDuDu {
        pub tout: crate::type_de_prime::TypeDePrime,
        pub exoneree: crate::type_de_prime::TypeDePrime,
    }
    pub struct LigneDuBulletin {
        pub cotisations: Vec<crate::forme_bareme::IdDeCotisation>,
        pub sans_ligne: Vec<String>,
    }
    /// LE CONTRAT D'APPRENTISSAGE QUE LA NORME DISTINGUE, a partir de cet effectif.
    pub struct DispositifDUnApprenti {
        pub effectif: Borne<Effectif>,
        pub dessous: CodesDUnApprenti,
        pub atteint: CodesDUnApprenti,
    }
}

/// LES CODES D'UN APPRENTI DANS LA DSN : son contrat, et son exoneration selon la meme loi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodesDUnApprenti {
    pub dispositif: crate::natures::DispositifDePolitiquePublique,
    pub exoneration: crate::code_cotisation::CodeCotisation81,
}

impl DispositifDUnApprenti {
    /// `atteint` : la compagnie est a cet effectif.
    pub fn codes(&self, atteint: bool) -> CodesDUnApprenti {
        if atteint { self.atteint } else { self.dessous }
    }
}

/// La part des salaires taxee, selon celle du chiffre d'affaires qui n'est pas soumise a la TVA.
#[derive(Debug, Clone)]
pub struct TableauDuRapport(Vec<LigneDuRapport>);

#[derive(Debug, Clone)]
struct LigneDuRapport {
    hors_tva: Taux,
    retenue: Taux,
}

impl TableauDuRapport {
    /// Ses deux rangees, aussi longues l'une que l'autre.
    pub(crate) fn des_rangees(hors_tva: &[Taux], retenue: &[Taux]) -> Option<TableauDuRapport> {
        let lignes: Vec<LigneDuRapport> = hors_tva.iter().zip(retenue).map(|(h, r)| LigneDuRapport { hors_tva: *h, retenue: *r }).collect();
        (!lignes.is_empty() && hors_tva.len() == retenue.len()).then_some(TableauDuRapport(lignes))
    }

    fn retenue(&self, rapport: Taux) -> Taux {
        match (self.0.iter().rfind(|l| l.hors_tva <= rapport), self.0.last()) {
            (Some(l), Some(derniere)) if rapport <= derniere.hors_tva => l.retenue,
            _ => rapport,
        }
    }
}

impl RapportReduit {
    /// La part des salaires que la taxe frappe.
    pub fn part_taxee(&self, hors_tva: Taux) -> Taux {
        self.tableau.retenue(self.arrondi.de(hors_tva))
    }
}

/// UNE COTISATION : le taux pris de son assiette, arrondi comme la decision le dit. La seule facon d'en faire une.
pub fn cotisation(assiette: Montant, taux: Taux) -> R<Montant> {
    Ok(crate::grammaire::calculs()?.arrondis.cotisations.de(assiette.fois_taux(taux)))
}

pub fn declare(m: Montant) -> R<Montant> {
    Ok(crate::grammaire::calculs()?.arrondis.declares.de(m))
}

pub fn due_au_fisc(m: Montant) -> R<Montant> {
    Ok(crate::grammaire::calculs()?.arrondis.dus_au_fisc.de(m))
}

impl Regles {
    pub fn au_tarif_d_un_artiste(&self, taux: Taux) -> R<(Taux, crate::source::Fondement)> {
        let lus = crate::grammaire::calculs()?;
        let (tarif, arrondi) = (&lus.tarif_des_artistes, &lus.arrondis.tarif_d_un_artiste);
        let source = crate::source::Fondement::reunis(vec![tarif.source(), arrondi.source()]).ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?;
        Ok((arrondi.de(self.part_d_un_artiste(taux)?), source))
    }

    pub(crate) fn part_d_un_artiste(&self, taux: Taux) -> R<Taux> {
        Ok(taux * crate::grammaire::calculs()?.tarif_des_artistes.taux().en_coefficient())
    }
}
