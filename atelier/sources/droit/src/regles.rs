use std::sync::{Arc, OnceLock};

use crate::source::{regle, regles};
use socle::echec::R;
use socle::grandeurs::{Effectif, Heures, Montant, Taux};
use socle::mois::{Mois, MoisDeLAnnee};
use socle::valeur_de_texte::Borne;

regles! {
    pub struct Regles {
        pub effectifs: SeuilsDEffectif,
        pub emploi_des_travailleurs_handicapes: EmploiDesTravailleursHandicapes,
        pub taxe_sur_les_salaires: TaxeSurLesSalaires,
        pub nationalites: Nationalites,
        pub cddu_audiovisuel_2642: CdduAudiovisuel,
        pub taxe_d_apprentissage_des_associations: TaxeDApprentissageDesAssociations,
        pub garanties_maintenues: GarantiesMaintenues,
        pub indemnite_au_dela_du_du: IndemniteAuDelaDuDu,
        pub lignes_du_bulletin: LignesDuBulletin,
        pub manieres: crate::manieres::Manieres,
    }
}

pub fn regles() -> R<Arc<Regles>> {
    static CACHE: OnceLock<Arc<Regles>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("regles-base.json"), socle::du_logiciel!("Les règles de la loi livrées avec le logiciel ne se lisent pas."), Ok)
}

regle! {
    pub struct MoisDUneDeclaration {
        pub mois: MoisDeLAnnee,
    }
}

regles! {
    pub struct SeuilsDEffectif {
        pub contrats_exclus: ContratsExclus,
        pub versement_mobilite: SeuilDEffectif,
    }
}

regle! {
    pub struct SeuilDEffectif {
        pub effectif: Borne<Effectif>,
    }
}

regles! {
    pub struct EmploiDesTravailleursHandicapes {
        pub declaration: MoisDUneDeclaration,
    }
}

regles! {
    pub struct TaxeSurLesSalaires {
        pub hors_de_la_taxe: PartSoumiseALaTva,
        pub rapport_reduit: RapportReduit,
    }
}

regle! {
    pub struct PartSoumiseALaTva {
        pub part: Borne<Taux>,
    }
}

regle! {
    pub struct RapportReduit {
        pub tableau: TableauDuRapport,
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(transparent)]
pub struct TableauDuRapport(Vec<LigneDuRapport>);

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LigneDuRapport {
    hors_tva: Taux,
    retenue: Taux,
}

impl TableauDuRapport {
    pub fn retenue(&self, rapport: Taux) -> Taux {
        match (self.0.iter().rfind(|l| l.hors_tva <= rapport), self.0.last()) {
            (Some(l), Some(derniere)) if rapport <= derniere.hors_tva => l.retenue,
            _ => rapport,
        }
    }
}

impl socle::valeur_de_texte::ValeurDeTexte for TableauDuRapport {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TableauDuRapport, D::Error> {
        <TableauDuRapport as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let rangee = |part: fn(&LigneDuRapport) -> Taux| {
            let nombres: Vec<String> = self.0.iter().map(|l| socle::texte::virgule(part(l))).collect();
            socle::valeur_de_texte::mots_dits_dans(texte, &nombres.join(" "))
        };
        !self.0.is_empty() && rangee(|l| l.hors_tva) && rangee(|l| l.retenue)
    }
}

regles! {
    pub struct Nationalites {
        pub union_europeenne: ListeDEtats,
        pub hors_des_traites: ListeDEtats,
        pub espace_economique_europeen: ListeDEtats,
    }
}

regle! {
    pub struct ListeDEtats {} designe {
        pub etats: Vec<socle::pays::CodePays>,
    }
}

regles! {
    pub struct CdduAudiovisuel {
        pub grille: HeuresDeLaGrille,
    }
}

regle! {
    pub struct HeuresDeLaGrille {
        pub semaine: Heures,
        pub journee: Heures,
    }
}

regle! {
    pub struct TaxeDApprentissageDesAssociations {
        pub depuis: Mois,
    } designe {
        pub motif: crate::fiche::MotifNonAssujettissement,
    }
}

regle! {
    pub struct ContratsExclus {} designe {
        pub dispositifs: Vec<crate::natures::DispositifDePolitiquePublique>,
        pub motifs_de_recours: Vec<crate::natures::MotifDeRecours>,
    }
}

regle! {
    pub struct GarantiesMaintenues {} designe {
        pub sauf: Vec<crate::natures::MotifDeRupture>,
    }
}

regle! {
    pub struct IndemniteAuDelaDuDu {} designe {
        pub tout: crate::type_de_prime::TypeDePrime,
        pub exoneree: crate::type_de_prime::TypeDePrime,
    }
}

regles! {
    pub struct LignesDuBulletin {
        pub autres_charges: LigneDuBulletin,
        pub propres_au_spectacle: LigneDuBulletin,
        pub convention: LigneDuBulletin,
        pub apec: LigneDuBulletin,
    }
}

regle! {
    pub struct LigneDuBulletin {} designe {
        pub cotisations: Vec<crate::forme_bareme::IdDeCotisation>,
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
