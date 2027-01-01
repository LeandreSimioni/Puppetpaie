//! LES PLAFONDS DE LA FRANCHISE DE TVA, que la taxe sur les salaires reprend.

use super::loi::REMUNERATION;
use super::{notion, Rapport};
use crate::grammaire::seuils::Effet;
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::{ColonneDeTaux, Lecteur, Lu, MotDeLaPaie, Regle};
use crate::mots::TextesDeLaFranchise;
use crate::source::Fondement;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::Montant;
use socle::valeur_de_texte::Fois;

mesures! {
    /// LES PLAFONDS DU CHIFFRE D'AFFAIRES de l'annee d'avant : celui des prestations de services, et le total.
    pub struct PlafondsDeLaFranchise {
        pub prestations_de_services: Montant,
        pub total: Montant,
    }
}

#[derive(Debug, Clone)]
pub struct FranchiseDeTva {
    du_code_general: PlafondsDeLaFranchise,
    du_code_des_impositions: PlafondsDeLaFranchise,
    entree_en_vigueur: Jour,
}

impl FranchiseDeTva {
    pub fn au(&self, jour: Jour) -> &PlafondsDeLaFranchise {
        if jour < self.entree_en_vigueur { &self.du_code_general } else { &self.du_code_des_impositions }
    }
}

impl Lecteur<'_> {
    pub(super) fn franchise_de_tva(&self, t: &TextesDeLaFranchise, formules: &mut Vec<String>) -> R<FranchiseDeTva> {
        let n = notion;
        let plafond = Lu::Mot(MotDeLaPaie::Plafond);
        let exonere = [REMUNERATION, n("chiffre_d_affaires"), n("annee_civile"), n("avant"), plafond.clone(), Lu::Regle(Regle::Effet(Effet::Exonere)), Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::Taxe))];
        self.selon(&t.exoneration, &exonere, formules, |_| Ok(()))?;
        self.selon(&t.exoneration_de_2027, &[&exonere[..], &[n("franchise"), n("tva")]].concat(), formules, |_| Ok(()))?;
        let avant = [n("periode_d_evaluation"), n("annee_precedente")];
        let services = [n("prestations_de_services"), Lu::Regle(Regle::Non), n("vente_a_consommer_sur_place")];
        let sujets = [&avant[..], &services, &[n("chiffre_d_affaires"), Lu::Regle(Regle::Colonne(ColonneDeTaux::Total)), n("prestations_d_hebergement")]].concat();
        let (total, des_services) = self.selon(&t.plafonds, &sujets, formules, |x| {
            let (total, services): (Fois, Fois) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            Ok((Montant::UN_EURO * total.nombre(), Montant::UN_EURO * services.nombre()))
        })?;
        let ligne = [&[n("operations")], &avant[..], &[plafond]].concat();
        let total_de_2027: Montant = self.selon(&t.total_de_2027, &ligne, formules, |x| x.posee(Rapport::Vaut))?;
        let services_de_2027: Montant = self.selon(&t.services_de_2027, &[&ligne[..], &services, &[n("restauration_et_hebergement")]].concat(), formules, |x| x.posee(Rapport::Vaut))?;
        let entree_en_vigueur = self.selon(&t.entree_en_vigueur, &[n("entree_en_vigueur")], formules, |x| x.posee(Rapport::Vaut))?;
        let absent = || socle::fichiers::absent("les plafonds de la franchise de TVA");
        Ok(FranchiseDeTva {
            du_code_general: PlafondsDeLaFranchise { prestations_de_services: des_services, total, source: Fondement::reunis(vec![&t.exoneration, &t.plafonds]).ok_or_else(absent)? },
            du_code_des_impositions: PlafondsDeLaFranchise {
                prestations_de_services: services_de_2027,
                total: total_de_2027,
                source: Fondement::reunis(vec![&t.exoneration_de_2027, &t.total_de_2027, &t.services_de_2027, &t.entree_en_vigueur]).ok_or_else(absent)?,
            },
            entree_en_vigueur,
        })
    }
}
