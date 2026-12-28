//! LES ECARTS CONNUS DES ANCIENS LOGICIELS (`logiciel/donnees/ecarts-connus-base.json`) : ce que l'editeur a vu sur des
//! bulletins qu'un ancien logiciel a faits, et que ce moteur a raison de ne pas reproduire. Aucun taux n'y est recopie :
//! une ligne nomme ceux du bareme (`forme_bareme::NomDeTaux`), celui du texte comme l'ancien, ou cite le texte remplace.
//! `engagement::ecarts_connus` s'en sert. Sa forme est declaree ici et `ecarts_connus` est la seule fonction qui la lit.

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
    /// `ecarts-connus-base.json`.
    pub struct EcartsConnus {
        pub ecarts: Vec<EcartConnu>,
    }
}

regles! {
    /// UN ECART CONNU D'UN ANCIEN LOGICIEL, sur une cotisation.
    pub struct EcartConnu {
        pub constate: Constate,
    }
    designe {
        pub sorte: SorteDeDifference,
        pub cotisation: RegroupementDeComparaison,
        /// Ou l'editeur l'a vu.
        pub vu: Observation,
        /// Le statut de la paie que la ligne vise ; vide : toute paie.
        pub statut: Option<Statut>,
        /// Ce que la cotisation finance, tel que la carte le dit (« la prévoyance de ses salariés »).
        pub pour: Libelle,
        /// Pourquoi l'ancien logiciel l'a fait, en une phrase courte, pour la carte de la paie importee.
        pub explication: Libelle,
    }
}

regles! {
    /// CE QU'UNE LIGNE CONSTATE : le taux de l'employeur, ou une cotisation que le bulletin imprime a tort.
    pub enum Constate {
        TauxEmployeur(TauxVu),
        AbsenteDuCalcul(ImprimeeATort),
    }
}

regles! {
    /// Le taux que l'ancien logiciel a applique, au lieu de la somme de ceux que le bareme nomme.
    pub struct TauxVu {
        pub applique: AncienTaux,
    }
    designe {
        pub texte: Vec<NomDeTaux>,
    }
}

regles! {
    /// LE TAUX QU'UN ANCIEN LOGICIEL APPLIQUAIT ENCORE : celui du bareme a un autre mois, ou d'un autre nom ; ou celui d'un
    /// texte remplace avant le debut du bareme, qui le dit.
    pub enum AncienTaux {
        DuBareme(TauxDUnAutreMois),
        DUnTexteRemplace(TauxDit),
    }
}

/// Des taux du bareme, pris au mois `au` : leur somme.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TauxDUnAutreMois {
    pub au: Mois,
    pub taux: Vec<NomDeTaux>,
}

impl Designation for TauxDUnAutreMois {}

regles! {
    /// Une cotisation que le bulletin imprime et que son texte n'ouvre pas a cette paie.
    pub struct ImprimeeATort {
        pub source: Fondement,
    }
    designe {
        pub effet: EffetSurLaPaie,
    }
}

/// UN FAIT, PAS UNE REGLE : ce que l'editeur a lu sur des bulletins importes, du premier au dernier mois ou il l'a vu.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub logiciel: LogicielDUnBulletin,
    pub de: Mois,
    pub a: Mois,
}

impl Designation for Observation {}

/// CE QU'UNE COTISATION IMPRIMEE A TORT FAIT A CE QUE LA PAIE A COTISE, que la ligne connue dit et fonde (sa `source`) :
/// une reduction ou une exoneration (`Deduction` : la mention « Exonérations et allègements de cotisations » de
/// l'arrete du 25/02/2016, art. 4, la somme des reductions, deduite de ce qui est du). Ce que le bulletin imprime
/// compte de moins, quel que soit le signe que l'ancien logiciel lui donne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffetSurLaPaie {
    Deduction,
}

impl EffetSurLaPaie {
    /// Ce que les montants `imprimes` ont fait cotiser de moins (negatif, une deduction) : leur somme, signes compris
    /// (une regularisation imprimee en sens contraire s'en retranche), puis son effet.
    pub fn ecart(self, imprimes: &mut dyn Iterator<Item = Montant>) -> Montant {
        let somme = imprimes.fold(Montant::ZERO, |a, m| a + m);
        match self {
            EffetSurLaPaie::Deduction => -somme.abs(),
        }
    }
}

impl Designation for EffetSurLaPaie {}

/// CE QU'UNE DIFFERENCE CONNUE EST (Léandre, 24/12/2026 : « soit c'était une erreur et la prochaine pourra prévenir […]
/// soit c'est une différence d'interprétation et on laisse couler ») : une erreur de l'ancien logiciel, que la carte de la
/// paie importee explique a la compagnie ; une autre lecture des textes, dont on ne dit rien.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteDeDifference {
    Erreur,
    Interpretation,
}

impl Designation for SorteDeDifference {}

/// La somme des taux que le bareme du mois `mois` nomme `noms`.
fn somme_au(noms: &[NomDeTaux], mois: Mois) -> R<Taux> {
    let bareme = crate::contexte::socle_livre_au(&mois.dernier_jour())??;
    noms.iter().map(|n| bareme.taux.du_nom(n).ok_or_else(|| socle::refus!(concat!("Le barème n'a pas de taux « {} », qu'un écart connu nomme. ", socle::fin_du_logiciel!()), n))).sum()
}

impl TauxVu {
    /// Le taux du texte au mois `mois`.
    pub fn au_texte(&self, mois: Mois) -> R<Taux> {
        somme_au(&self.texte, mois)
    }

    /// Le taux que l'ancien logiciel a applique.
    pub fn applique(&self) -> R<Taux> {
        match &self.applique {
            AncienTaux::DuBareme(t) => somme_au(&t.taux, t.au),
            AncienTaux::DUnTexteRemplace(t) => Ok(t.taux.taux()),
        }
    }
}

/// Les écarts connus livrés, rangés dans le programme, lus une fois par processus ; chaque taux qu'ils nomment est au barème.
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
