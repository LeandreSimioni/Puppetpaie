//! LES VERSIONS DE LA NORME DSN QUE LE LOGICIEL ECRIT (`logiciel/donnees/norme-dsn-base.json`) : l'annee de chacune, le
//! dernier jour ou un signalement s'y constitue, et ce qu'elle ajoute a la precedente, chaque regle avec le texte du cahier
//! technique qui la porte. Sa forme est declaree ici et `normes` est la seule fonction qui lit le fichier ;
//! `declarations::norme` l'applique.

use crate::code_cotisation::CodeCotisation81;
use crate::natures::{RubriqueDeLaNorme, VersionDeLaNorme};
use crate::source::{regle, regles, Fondement};
use socle::date::Jour;
use socle::echec::R;
use socle::mois::{Annee, Mois};
use std::sync::{Arc, OnceLock};

regles! {
    /// `norme-dsn-base.json`.
    pub struct NormesDsn {
        /// Une DSN mensuelle prend la version de l'annee de son mois principal declare.
        pub la_mensuelle_suit_son_mois: Fondement,
        /// Les versions, de la plus ancienne a la plus recente.
        pub versions: Vec<VersionLivree>,
    }
}

regles! {
    /// UNE VERSION DE LA NORME et ses regles d'ecriture. Une regle absente ne s'y applique pas.
    pub struct VersionLivree {
        pub nom: NomDeVersion,
        /// Le dernier jour ou un signalement s'y constitue ; aucun : la derniere version livree.
        pub signalements: Option<DerniersSignalements>,
        /// Le code sous lequel la CET patronale se declare.
        pub cet_patronale: CodeDeLaCet,
        /// Les rubriques que le tableau des usages admet et que la description dit « a ne pas renseigner ».
        pub a_ne_pas_renseigner: Option<Vec<RubriqueRetiree>>,
        /// 40.012 ne compte pas les heures supplementaires structurelles.
        pub reference_sans_heures_supplementaires: Option<Fondement>,
        /// 58.001 et 58.002 du montant net social se disent en date de versement.
        pub net_social_en_date_de_versement: Option<Fondement>,
        /// La part exoneree des indemnites de rupture se declare (58.003, type 13).
        pub part_exoneree_des_indemnites_de_rupture: Option<Fondement>,
        /// Le bloc 65 ne dit que les absences sans maintien de la remuneration.
        pub suspension_sans_maintien_de_remuneration: Option<Fondement>,
    }
}

regle! {
    /// « P27V01 - Année 2027 Version 1 » : la version, et l'annee de ses mois.
    pub struct NomDeVersion {
        pub version: VersionDeLaNorme,
        pub annee: Annee,
    }
}

regle! {
    /// Jusqu'a quel jour un signalement se constitue dans une version, compris.
    pub struct DerniersSignalements {
        pub jusqu_au: Jour,
    }
}

regle! {
    /// Le code de cotisation (S21.G00.81.001) de la CET patronale.
    pub struct CodeDeLaCet {
        pub code: CodeCotisation81,
    }
}

regle! {
    /// Une rubrique « a ne pas renseigner ».
    pub struct RubriqueRetiree {
        pub rubrique: RubriqueDeLaNorme,
    }
}

impl NormesDsn {
    /// Celle d'une DSN mensuelle du mois `mois` : la version de son annee ; un mois d'avant la plus ancienne prend la plus
    /// ancienne ; aucune pour une annee dont la norme n'est pas livree.
    pub fn de_la_mensuelle(&self, mois: Mois) -> Option<&VersionLivree> {
        self.versions.iter().find(|v| mois.annee() <= v.nom.annee)
    }

    /// Celle d'un signalement constitue `jour` : la premiere ou il se constitue encore ; aucune passe l'annee de la derniere.
    pub fn du_signalement(&self, jour: &Jour) -> Option<&VersionLivree> {
        self.versions.iter().find(|v| match &v.signalements {
            Some(s) => *jour <= s.jusqu_au,
            None => jour.annee() <= v.nom.annee,
        })
    }
}

/// Les versions livrées, rangées dans le programme, lues une fois par processus.
pub fn normes() -> R<Arc<NormesDsn>> {
    static CACHE: OnceLock<Arc<NormesDsn>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/norme-dsn-base.json"), socle::du_logiciel!("Les versions de la norme DSN livrées avec le logiciel ne se lisent pas."), Ok)
}
