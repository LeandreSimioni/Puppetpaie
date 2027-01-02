//! LE JOUR OU AUDIENS EST PAYE, et ce qui s'y paie.

use super::notion;
use crate::grammaire::{Lecteur, Lu, MotCalcule, Regle};
use crate::source::Fondement;
use socle::echec::R;
use socle::mois::JourDUnMois;

/// LE JOUR DU MOIS QUI SUIT LE MOIS DECLARE.
#[derive(Debug, Clone)]
pub struct PaiementAAudiens {
    pub jour_du_mois_suivant: JourDUnMois,
    pub source: Fondement,
}

impl Lecteur<'_> {
    /// « pour un mois M, le 25 du mois M+1 » ; « Cette date est retenue pour les paiements retraite et Congés Spectacles ».
    pub(super) fn paiement_a_audiens(&self, t: &Fondement, formules: &mut Vec<String>) -> R<PaiementAAudiens> {
        let [echeance, organismes] = self.sources_de::<2>(t)?;
        let dite = self.lire(echeance)?;
        let [e, m, Lu::JourDuMois(jour), Lu::Regle(Regle::MoisSuivant)] = &dite[..] else { return Err(self.faute(echeance, "elle ne dit pas un jour du mois suivant")) };
        if *e != notion("echeance_de_paiement") || *m != notion("mois_declare") {
            return Err(self.faute(echeance, "elle n'est pas l'échéance d'un paiement"));
        }
        let conges_spectacles = Lu::Calcule(MotCalcule::Cotisation(crate::mots::NomDeCotisation::du_moteur("conges_spectacles")));
        let attendus = [notion("paiement"), notion("retraite"), Lu::Regle(Regle::Et), conges_spectacles, Lu::Regle(Regle::Et), notion("renseigne"), notion("bloc_de_paiement"), notion("audiens_sante_prevoyance")];
        if self.lire(organismes)? != attendus {
            return Err(self.faute(organismes, "elle ne dit pas ce qui se paie ce jour-là"));
        }
        formules.push(format!("[paiement de la retraite, des Congés Spectacles et de la prévoyance à Audiens] = le {} du mois suivant", jour.a_ecrire()));
        Ok(PaiementAAudiens { jour_du_mois_suivant: *jour, source: t.clone() })
    }
}
