//! LE PLAN COMPTABLE LIVRE (`logiciel/donnees/plan-comptable-base.json`) : le compte que l'export comptable donne a chaque
//! ligne d'une paie, et les mots du plan comptable general (Autorite des normes comptables,
//! `atelier/reference/sources/plan-comptable-general/`) qui nomment ce compte. Un compte du plan general se complete a six
//! chiffres (« 6411 » : 641100) ; le comptable de la compagnie remplace ceux qu'il veut (`config/plan-comptable.json`,
//! `documents::plan_comptable`). Sa forme est declaree ici et `plan_livre` est la seule fonction qui le lit.

use crate::bulletins::RegroupementDeComparaison;
use crate::catalogue::RegleDeRubrique;
use crate::organismes::CleDOrganisme;
use crate::source::{regle, regles};
use socle::echec::{Classe, R};
use socle::valeur_de_texte::{Libelle, Regle, ValeurDeTexte};
use std::sync::{Arc, OnceLock};

crate::cle_opaque! {
    /// LE NUMERO D'UN COMPTE du plan comptable (« 641100 », un sous-compte individuel « 421001 ») : ceux du brut, du net,
    /// des frais, du prelevement a la source, des retenues, des lignes, des tiers et de la provision de conges, celui de
    /// chaque ligne d'ecriture. Sa largeur et ses chiffres, chaque logiciel du comptable les borne a l'ecriture.
    pub struct NumeroDeCompte, "numéro de compte";
}

/// Un texte nomme le compte (« 6411 Salaires, appointements »), ou celui dont il est une subdivision (« 437 Autres
/// organismes sociaux », pour le 437200).
impl ValeurDeTexte for NumeroDeCompte {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NumeroDeCompte, D::Error> {
        serde::Deserialize::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.split(|c: char| !c.is_ascii_digit()).any(|n| n.len() >= COMPTE_AU_MOINS && self.as_str().starts_with(n))
    }
}

/// Un compte du plan general a trois chiffres au moins ; ce qui est plus court nomme une classe, ou n'est pas un compte.
const COMPTE_AU_MOINS: usize = 3;

regles! {
    /// `plan-comptable-base.json`.
    pub struct PlanLivre {
        pub brut: CompteLivre,
        pub net: CompteLivre,
        /// Ce que le net paie en plus du brut, sans cotisation : les repas et les defraiements des intermittents.
        pub frais: CompteLivre,
        /// La valeur des avantages en nature : du brut, que le net ne paie pas ; elle passe au credit de ce compte.
        pub avantages_en_nature: CompteLivre,
        /// Le prelevement a la source retenu sur les bulletins du mois.
        pub pas: CompteLivre,
        pub retenues: Vec<CompteDesRetenues>,
        pub organismes: Vec<CompteDesOrganismes>,
        /// Ce dont rien ne dit l'organisme, et ce que l'organisme n'a pas de compte pour porter.
        pub a_repartir: CompteLivre,
        /// Le net trop verse, une creance sur le salarie.
        pub a_recuperer: CompteLivre,
        pub charges: Vec<CompteDeCharge>,
        pub provision_conges: ProvisionDesConges,
    }
    designe {
        /// Le code du journal, et son libelle au FEC (`JournalLib`).
        pub journal: Libelle,
        pub journal_libelle: Libelle,
    }
}

regle! {
    /// UN COMPTE DU PLAN LIVRE, et le nom que l'export lui donne.
    pub struct CompteLivre {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub libelle: Libelle,
    }
}

regle! {
    /// Le compte des retenues de ces rubriques (un acompte) : une retenue n'est pas une charge.
    pub struct CompteDesRetenues {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub retenues: Vec<Poste<RegleDeRubrique>>,
    }
}

regle! {
    /// Le compte de tiers de ces organismes, sous l'identifiant que la DSN leur donne (ou leur cle, hors DSN) ; ses
    /// derniers chiffres sont ceux que le logiciel lui donne, pour distinguer les organismes d'un meme compte.
    pub struct CompteDesOrganismes {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub organismes: Vec<Poste<CleDOrganisme>>,
    }
}

regle! {
    /// Le compte de charge de ces lignes du bulletin (une cotisation, ou un regroupement qu'un bulletin importe ne ventile
    /// pas), et le nom que l'export lui donne.
    pub struct CompteDeCharge {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub libelle: Libelle,
        pub lignes: Vec<Poste<RegroupementDeComparaison>>,
    }
}

regles! {
    /// L'ecriture de cloture des conges acquis et non pris des salaries au mois : la charge, et la dette.
    pub struct ProvisionDesConges {
        pub conges: CompteLivre,
        pub dette: CompteLivre,
    }
}

/// CE QU'UN COMPTE PORTE, et le nom que la page « Plan comptable » lui donne.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Poste<C> {
    pub cle: C,
    pub libelle: Libelle,
}

impl<C: Regle> Regle for Poste<C> {}

/// Le plan comptable livré, rangé dans le programme, lu une fois par processus.
pub fn plan_livre() -> R<Arc<PlanLivre>> {
    static CACHE: OnceLock<Arc<PlanLivre>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/plan-comptable-base.json"), socle::du_logiciel!("Le plan comptable livré ne se lit pas."), Ok).map_err(|m| m.reclasser(Classe::Illisible))
}
