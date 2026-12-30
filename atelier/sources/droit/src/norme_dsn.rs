use crate::code_cotisation::CodeCotisation81;
use crate::natures::{RubriqueDeLaNorme, VersionDeLaNorme};
use crate::source::{regle, regles, Fondement};
use socle::date::Jour;
use socle::echec::R;
use socle::mois::{Annee, Mois};
use std::sync::{Arc, OnceLock};

regles! {
    pub struct NormesDsn {
        pub la_mensuelle_suit_son_mois: Fondement,
        pub versions: Vec<VersionLivree>,
    }
}

regles! {
    pub struct VersionLivree {
        pub nom: NomDeVersion,
        pub signalements: Option<DerniersSignalements>,
        pub cet_patronale: CodeDeLaCet,
        pub a_ne_pas_renseigner: Option<Vec<RubriqueRetiree>>,
        pub reference_sans_heures_supplementaires: Option<Fondement>,
        pub net_social_en_date_de_versement: Option<Fondement>,
        pub part_exoneree_des_indemnites_de_rupture: Option<Fondement>,
        pub suspension_sans_maintien_de_remuneration: Option<Fondement>,
    }
}

regle! {
    pub struct NomDeVersion {
        pub version: VersionDeLaNorme,
        pub annee: Annee,
    }
}

regle! {
    pub struct DerniersSignalements {
        pub jusqu_au: Jour,
    }
}

regle! {
    pub struct CodeDeLaCet {
        pub code: CodeCotisation81,
    }
}

regle! {
    pub struct RubriqueRetiree {
        pub rubrique: RubriqueDeLaNorme,
    }
}

impl NormesDsn {
    pub fn de_la_mensuelle(&self, mois: Mois) -> Option<&VersionLivree> {
        self.versions.iter().find(|v| mois.annee() <= v.nom.annee)
    }

    pub fn du_signalement(&self, jour: &Jour) -> Option<&VersionLivree> {
        self.versions.iter().find(|v| match &v.signalements {
            Some(s) => *jour <= s.jusqu_au,
            None => jour.annee() <= v.nom.annee,
        })
    }
}

pub fn normes() -> R<Arc<NormesDsn>> {
    static CACHE: OnceLock<Arc<NormesDsn>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/norme-dsn-base.json"), socle::du_logiciel!("Les versions de la norme DSN livrées avec le logiciel ne se lisent pas."), Ok)
}
