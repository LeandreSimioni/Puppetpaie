//! LE SERVICE CIVIQUE : ce que la compagnie doit a un volontaire qu'elle accueille. L'Etat lui verse son indemnite ; la
//! compagnie, la prestation de subsistance, sans cotisation ni declaration au montant fixe (guide des organismes de l'Agence
//! du Service Civique, § 4.3, `atelier/reference/sources/service-civique/`). Les montants sont dans
//! `service-civique-base.json`.

use std::sync::{Arc, OnceLock};

use crate::fiche::{cochee, Lue as _, ServiceCivique};
use crate::source::{regle, regles as groupe};
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Jours, Montant, NonNul};
use socle::mois::{JourDUnMois, Mois};
use socle::valeur_de_texte::{AuProrata, FractionDeTexte};

groupe! {
    /// `service-civique-base.json`, entier.
    pub struct ReglesDuServiceCivique {
        pub prestation: Prestation,
        /// Un mois commence ou fini en cours : ce que la mission y a dure.
        pub mois_commence: MoisCommence,
        pub au_milieu_du_mois: AuMilieuDuMois,
    }
}

regle! {
    /// La prestation d'un mois entier.
    pub struct Prestation {
        pub montant: Montant,
    }
}

regle! {
    /// Un mois commence ou fini en cours de route.
    pub struct MoisCommence {
        pub compte: AuProrata<Jours>,
    }
}

regle! {
    /// La `part` d'un mois que la mission commence ou finit ce `jour`-la.
    pub struct AuMilieuDuMois {
        pub jour: JourDUnMois,
        pub part: FractionDeTexte,
    }
}

/// LA SEULE LECTURE DE `service-civique-base.json` : sa forme.
pub fn regles() -> R<Arc<ReglesDuServiceCivique>> {
    static CACHE: OnceLock<Arc<ReglesDuServiceCivique>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        include_str!("../../../../logiciel/donnees/service-civique-base.json"),
        socle::du_logiciel!("Les règles du service civique livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}

/// CE QUE LA COMPAGNIE VERSE A UN VOLONTAIRE POUR UN MOIS (`ServiceCivique::prestation`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrestationDuMois {
    /// Rien : il n'est pas la ce mois-la, ou sa prestation est servie en nature.
    Rien,
    /// Son debut n'est pas dit : rien ne se calcule.
    SansDebut,
    AVirer(Montant),
}

impl ServiceCivique {
    /// Son nom, comme celui d'un salarie : « NOM Prénom ».
    pub fn nomme(&self) -> Option<String> {
        socle::texte::salarie_nomme(self.nom.portee(), None, self.prenom.portee(), None)
    }

    /// Est-il la au moins un jour entre `du` et `au` ? Sans debut, rien ne le dit ; sans fin, il y est encore.
    pub fn present(&self, du: Jour, au: Jour) -> bool {
        self.debut.is_some_and(|d| d <= au) && !self.fin.is_some_and(|f| f < du)
    }

    /// LA PRESTATION DE `mois` : « au prorata du temps passé le premier mois et le dernier mois du contrat lorsque le contrat
    /// prend effet ou fin en cours de mois. Par exemple, si la mission débute ou se termine le 15 du mois l'indemnité
    /// mensuelle doit être réduite de moitié » (guide des organismes, § 4.3) : le 15 fait la moitie, quel que soit le mois ;
    /// pour un autre jour, ce prorata compte les jours de la mission sur ceux du mois.
    pub fn prestation(&self, mois: Mois) -> R<PrestationDuMois> {
        if cochee(self.en_nature) {
            return Ok(PrestationDuMois::Rien);
        }
        if self.debut.is_none() {
            return Ok(PrestationDuMois::SansDebut);
        }
        let du_mois = Periode::du_mois(mois);
        let presents = socle::compte::Compte::de(du_mois.jours().filter(|j| self.present(*j, *j)));
        if presents.est_nul() {
            return Ok(PrestationDuMois::Rien);
        }
        let regles = regles()?;
        let montant = regles.prestation.montant;
        let milieu = mois.jour(regles.au_milieu_du_mois.jour.a_ecrire());
        let finit_au_milieu = self.fin == milieu && self.present(du_mois.debut(), du_mois.debut());
        let debute_au_milieu = self.debut == milieu && self.present(du_mois.fin(), du_mois.fin());
        let due = match finit_au_milieu || debute_au_milieu {
            true => regles.au_milieu_du_mois.part.de(montant),
            false => regles.mois_commence.compte.de(montant, Jours::de_dates(presents), NonNul::du_mois(mois)),
        };
        Ok(PrestationDuMois::AVirer(due.au_centime()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Guide des organismes, § 4.3 : le mois entier, puis « si la mission […] se termine le 15 du mois l'indemnité mensuelle
    /// doit être réduite de moitié ».
    #[test]
    fn la_prestation_du_mois_et_son_prorata() {
        let jour = |j: &str| -> Jour { socle::forme::lire_texte(&format!("\"{}\"", j), "le jour du test").unwrap() };
        let mois = |m: &str| -> Mois { socle::forme::lire_texte(&format!("\"{}\"", m), "le mois du test").unwrap() };
        let montant = |n: &str| PrestationDuMois::AVirer(socle::grandeurs::lu::norme::<Montant>(n).unwrap());
        let s = ServiceCivique { debut: Some(jour("2026-03-15")), fin: Some(jour("2026-10-15")), ..Default::default() };
        assert_eq!(s.prestation(mois("2026-03")).unwrap(), montant("57.43"));
        assert_eq!(s.prestation(mois("2026-04")).unwrap(), montant("114.85"));
        assert_eq!(s.prestation(mois("2026-10")).unwrap(), montant("57.43"));
        assert_eq!(s.prestation(mois("2026-11")).unwrap(), PrestationDuMois::Rien);
    }
}
