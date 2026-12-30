use crate::bulletins::RegroupementDeComparaison;
use crate::catalogue::RegleDeRubrique;
use crate::organismes::CleDOrganisme;
use crate::source::{regle, regles};
use socle::echec::{Classe, R};
use socle::valeur_de_texte::{Libelle, Regle, ValeurDeTexte};
use std::sync::{Arc, OnceLock};

crate::cle_opaque! {
    pub struct NumeroDeCompte, "numéro de compte";
}

impl ValeurDeTexte for NumeroDeCompte {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NumeroDeCompte, D::Error> {
        serde::Deserialize::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.split(|c: char| !c.is_ascii_digit()).any(|n| n.len() >= COMPTE_AU_MOINS && self.as_str().starts_with(n))
    }
}

const COMPTE_AU_MOINS: usize = 3;

regles! {
    pub struct PlanLivre {
        pub brut: CompteLivre,
        pub net: CompteLivre,
        pub frais: CompteLivre,
        pub avantages_en_nature: CompteLivre,
        pub pas: CompteLivre,
        pub retenues: Vec<CompteDesRetenues>,
        pub organismes: Vec<CompteDesOrganismes>,
        pub a_repartir: CompteLivre,
        pub a_recuperer: CompteLivre,
        pub charges: Vec<CompteDeCharge>,
        pub provision_conges: ProvisionDesConges,
    }
    designe {
        pub journal: Libelle,
        pub journal_libelle: Libelle,
    }
}

regle! {
    pub struct CompteLivre {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub libelle: Libelle,
    }
}

regle! {
    pub struct CompteDesRetenues {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub retenues: Vec<Poste<RegleDeRubrique>>,
    }
}

regle! {
    pub struct CompteDesOrganismes {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub organismes: Vec<Poste<CleDOrganisme>>,
    }
}

regle! {
    pub struct CompteDeCharge {
        pub compte: NumeroDeCompte,
    }
    designe {
        pub libelle: Libelle,
        pub lignes: Vec<Poste<RegroupementDeComparaison>>,
    }
}

regles! {
    pub struct ProvisionDesConges {
        pub conges: CompteLivre,
        pub dette: CompteLivre,
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Poste<C> {
    pub cle: C,
    pub libelle: Libelle,
}

impl<C: Regle> Regle for Poste<C> {}

pub fn plan_livre() -> R<Arc<PlanLivre>> {
    static CACHE: OnceLock<Arc<PlanLivre>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/plan-comptable-base.json"), socle::du_logiciel!("Le plan comptable livré ne se lit pas."), Ok).map_err(|m| m.reclasser(Classe::Illisible))
}
