use crate::bulletins::{LogicielDUnBulletin, RegroupementDeComparaison};
use crate::fiche::Statut;
use crate::forme_bareme::{NomDeTaux, TauxDit};
use crate::source::{regles, Fondement};
use serde::{Deserialize, Serialize};
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};
use socle::mois::Mois;
use socle::valeur_de_texte::{Designation, Libelle};
use std::sync::{Arc, OnceLock};

regles! {
    pub struct EcartsConnus {
        pub ecarts: Vec<EcartConnu>,
    }
}

regles! {
    pub struct EcartConnu {
        pub constate: Constate,
    }
    designe {
        pub sorte: SorteDeDifference,
        pub cotisation: RegroupementDeComparaison,
        pub vu: Observation,
        pub statut: Option<Statut>,
        pub pour: Libelle,
        pub explication: Libelle,
    }
}

regles! {
    pub enum Constate {
        TauxEmployeur(TauxVu),
        AbsenteDuCalcul(ImprimeeATort),
    }
}

regles! {
    pub struct TauxVu {
        pub applique: AncienTaux,
    }
    designe {
        pub texte: Vec<NomDeTaux>,
    }
}

regles! {
    pub enum AncienTaux {
        DuBareme(TauxDUnAutreMois),
        DUnTexteRemplace(TauxDit),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TauxDUnAutreMois {
    pub au: Mois,
    pub taux: Vec<NomDeTaux>,
}

impl Designation for TauxDUnAutreMois {}

regles! {
    pub struct ImprimeeATort {
        pub source: Fondement,
    }
    designe {
        pub effet: EffetSurLaPaie,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub logiciel: LogicielDUnBulletin,
    pub de: Mois,
    pub a: Mois,
}

impl Designation for Observation {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffetSurLaPaie {
    Deduction,
}

impl EffetSurLaPaie {
    pub fn ecart(self, imprimes: &mut dyn Iterator<Item = Montant>) -> Montant {
        let somme = imprimes.fold(Montant::ZERO, |a, m| a + m);
        match self {
            EffetSurLaPaie::Deduction => -somme.abs(),
        }
    }
}

impl Designation for EffetSurLaPaie {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteDeDifference {
    Erreur,
    Interpretation,
}

impl Designation for SorteDeDifference {}

fn somme_au(noms: &[NomDeTaux], mois: Mois) -> R<Taux> {
    let bareme = crate::contexte::socle_livre_au(&mois.dernier_jour())??;
    noms.iter().map(|n| bareme.taux.du_nom(n).ok_or_else(|| socle::refus!(concat!("Le barème n'a pas de taux « {} », qu'un écart connu nomme. ", socle::fin_du_logiciel!()), n))).sum()
}

impl TauxVu {
    pub fn au_texte(&self, mois: Mois) -> R<Taux> {
        somme_au(&self.texte, mois)
    }

    pub fn applique(&self) -> R<Taux> {
        match &self.applique {
            AncienTaux::DuBareme(t) => somme_au(&t.taux, t.au),
            AncienTaux::DUnTexteRemplace(t) => Ok(t.taux.taux()),
        }
    }
}

pub fn ecarts_connus() -> R<Arc<EcartsConnus>> {
    static CACHE: OnceLock<Arc<EcartsConnus>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/ecarts-connus-base.json"), socle::du_logiciel!("La table livrée des écarts connus des anciens logiciels ne se lit pas."), |lus: EcartsConnus| {
        for e in &lus.ecarts {
            if let Constate::TauxEmployeur(t) = &e.constate {
                t.au_texte(e.vu.de)?;
                t.au_texte(e.vu.a)?;
                t.applique()?;
            }
        }
        Ok(lus)
    })
}
