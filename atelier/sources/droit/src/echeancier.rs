//! L'ECHEANCIER LIVRE (`logiciel/donnees/echeancier-base.json`) : les phrases de la DSN mensuelle, et les echeances de
//! l'annee, chacune avec le texte de son dernier jour. Sa forme est declaree ici et `echeancier` est la seule fonction qui
//! lit le fichier : les rappels (`routes::rappels`) et l'etat des contributions Afdas
//! (`declarations::etats_organismes::afdas_2642`) y prennent la meme date.

use crate::fiche::Idcc;
use crate::source::{regle, regles};
use serde::Deserialize;
use socle::echec::{erreur, Classe, R};
use socle::valeur_de_texte::{DernierJour, Designation, Mots};
use std::sync::{Arc, OnceLock};

regles! {
    /// `echeancier-base.json`.
    pub struct Echeancier {
        /// Le dernier jour des contributions que l'Afdas collecte une fois l'an, pour tout employeur.
        pub afdas: Limite,
        pub dsn: ModeleDsn,
        pub annuelles: Vec<Annuelle>,
    }
}

regles! {
    /// La DSN mensuelle : son titre (`{de_mois}`), son detail (`{report}`). Ses textes : `echeance_dsn::Echeance::selon`.
    pub struct ModeleDsn {}
    designe {
        pub titre: Mots,
        pub detail: Mots,
    }
}

regle! {
    /// LE DERNIER JOUR D'UNE CONTRIBUTION qui se paie une fois l'an, sur les salaires de l'annee d'avant.
    pub struct Limite {
        pub dernier_jour: DernierJour,
    }
}

regles! {
    /// UNE ECHEANCE DE L'ANNEE : son titre et son detail (`{annee}`, `{annee_precedente}`, `{jour_dsn}`), les conventions
    /// qu'elle concerne (aucune : toutes), ce qu'elle fait payer, qui la dit faite. Elle porte sur l'annee ecoulee : elle est a
    /// faire des janvier. Sans `limite`, aucun texte ne dit son dernier jour : elle n'est jamais en retard.
    pub struct Annuelle {
        pub limite: Option<Limite>,
    }
    designe {
        pub cle: CleDAnnuelle,
        pub idcc: Option<Vec<Idcc>>,
        pub titre: Mots,
        pub detail: Mots,
        /// La contribution qu'elle fait payer, dont la donnee porte les textes.
        pub montant: Option<ContributionAnnuelle>,
        pub fait_par: FaitPar,
    }
}

impl Echeancier {
    /// Le dernier jour de l'echeance `e`, et son texte ; aucun : aucun texte ne le dit.
    pub fn limite_de<'a>(&'a self, e: &'a Annuelle) -> Option<&'a Limite> {
        match e.montant {
            Some(ContributionAnnuelle::Afdas) => Some(&self.afdas),
            Some(ContributionAnnuelle::FcapSvp | ContributionAnnuelle::Paritarisme) | None => e.limite.as_ref(),
        }
    }
}

/// UNE CONTRIBUTION QUE LA CONVENTION FAIT PAYER UNE FOIS L'AN, hors DSN : celle qu'une echeance de l'annee rappelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionAnnuelle {
    FcapSvp,
    Afdas,
    Paritarisme,
}

impl Designation for ContributionAnnuelle {}

/// Qui dit une echeance annuelle faite : la cloture de l'exercice, ou la compagnie qui la coche. Une echeance n'existe
/// que s'il y a quelque chose a faire : ce qui n'est qu'une information n'en est pas une.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaitPar {
    ExerciceClos,
    Coche,
}

impl Designation for FaitPar {}

/// UNE ECHEANCE DE L'ANNEE : la `cle` d'une echeance d'`echeancier-base.json`, ou l'export comptable. INFERENCE (aucun
/// texte n'en fixe la forme : c'est une cle du logiciel) : jamais vide, sans deux-points (elle est le `quoi` d'une cle
/// d'echeance `quoi:AAAA`). Celles que le moteur lit sont des constantes ; celle de l'echeancier se lit. Elle s'ecrit
/// comme son texte.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct CleDAnnuelle(std::borrow::Cow<'static, str>);

impl CleDAnnuelle {
    /// La cle ecrite `texte` ; vide, ou avec un deux-points, elle se refuse.
    pub fn lire(texte: &str) -> R<CleDAnnuelle> {
        if texte.is_empty() || texte.contains(':') {
            return Err(erreur(Classe::Refuse, socle::mots!("Échéance inconnue : {}.", socle::fichiers::repr(texte))));
        }
        Ok(CleDAnnuelle(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// LA CLE QUE LE MOTEUR NOMME, ecrite en Rust : une constante, dont le compilateur refuse une cle vide ou a
    /// deux-points.
    pub const fn du_moteur(cle: &'static str) -> CleDAnnuelle {
        assert!(!cle.is_empty(), "échéance de l'année vide");
        let octets = cle.as_bytes();
        let mut i = 0;
        while i < octets.len() {
            assert!(octets[i] != b':', "échéance de l'année à deux-points");
            i += 1;
        }
        CleDAnnuelle(std::borrow::Cow::Borrowed(cle))
    }
}

impl std::fmt::Display for CleDAnnuelle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CleDAnnuelle {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<CleDAnnuelle> {
        CleDAnnuelle::lire(&s)
    }
}

impl Designation for CleDAnnuelle {}

/// L'échéancier livré, rangé dans le programme, lu une fois par processus.
pub fn echeancier() -> R<Arc<Echeancier>> {
    static CACHE: OnceLock<Arc<Echeancier>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/echeancier-base.json"), socle::du_logiciel!("L'échéancier livré avec le logiciel ne se lit pas."), Ok)
        .map_err(|m| m.reclasser(Classe::Illisible))
}
