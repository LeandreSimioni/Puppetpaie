use crate::fiche::Idcc;
use crate::source::{regle, regles};
use serde::Deserialize;
use socle::echec::{erreur, Classe, R};
use socle::valeur_de_texte::{DernierJour, Designation, Mots};
use std::sync::{Arc, OnceLock};

regles! {
    pub struct Echeancier {
        pub afdas: Limite,
        pub dsn: ModeleDsn,
        pub annuelles: Vec<Annuelle>,
    }
}

regles! {
    pub struct ModeleDsn {}
    designe {
        pub titre: Mots,
        pub detail: Mots,
    }
}

regle! {
    pub struct Limite {
        pub dernier_jour: DernierJour,
    }
}

regles! {
    pub struct Annuelle {
        pub limite: Option<Limite>,
    }
    designe {
        pub cle: CleDAnnuelle,
        pub idcc: Option<Vec<Idcc>>,
        pub titre: Mots,
        pub detail: Mots,
        pub montant: Option<ContributionAnnuelle>,
        pub fait_par: FaitPar,
    }
}

impl Echeancier {
    pub fn limite_de<'a>(&'a self, e: &'a Annuelle) -> Option<&'a Limite> {
        match e.montant {
            Some(ContributionAnnuelle::Afdas) => Some(&self.afdas),
            Some(ContributionAnnuelle::FcapSvp | ContributionAnnuelle::Paritarisme) | None => e.limite.as_ref(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionAnnuelle {
    FcapSvp,
    Afdas,
    Paritarisme,
}

impl Designation for ContributionAnnuelle {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaitPar {
    ExerciceClos,
    Coche,
}

impl Designation for FaitPar {}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct CleDAnnuelle(std::borrow::Cow<'static, str>);

impl CleDAnnuelle {
    pub fn lire(texte: &str) -> R<CleDAnnuelle> {
        if texte.is_empty() || texte.contains(':') {
            return Err(erreur(Classe::Refuse, socle::mots!("Échéance inconnue : {}.", socle::fichiers::repr(texte))));
        }
        Ok(CleDAnnuelle(std::borrow::Cow::Owned(texte.to_string())))
    }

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

pub fn echeancier() -> R<Arc<Echeancier>> {
    static CACHE: OnceLock<Arc<Echeancier>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/echeancier-base.json"), socle::du_logiciel!("L'échéancier livré avec le logiciel ne se lit pas."), Ok)
        .map_err(|m| m.reclasser(Classe::Illisible))
}
