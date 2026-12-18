//! Le code APE (NAF) de la fiche Employeur, en NAF rev. 2 ou en NAF 2025.
//!
//! La NAF 2025 « entre en vigueur le 1er janvier 2027 » et remplace la NAF rev. 2 a la meme date (decret n° 2025-736 du
//! 31/07/2025, art. 2 et 6 ; `atelier/reference/sources/insee-naf-2025/legifrance-decret-2025-736-naf-2025-20250731.txt`).
//! Les deux nomenclatures n'ont aucun code en commun ; la table livree (`logiciel/donnees/naf-base.json`, relevee par
//! `moteur-atelier extraire naf` sur les fichiers de l'INSEE) dit, pour chaque code rev. 2, vers quels codes 2025 son
//! contenu passe. Elle ne choisit pas : `90.01Z` (arts du spectacle vivant) passe en `90.20Y` (activites de spectacle)
//! ou en `90.39G` (production et organisation d'evenements culturels) selon l'activite, et c'est l'INSEE qui attribue le
//! code (decret, art. 5 ; notification, avis de situation Sirene). Le moteur ne le deduit donc jamais de l'ancien : il
//! le demande.
//!
//! Deux usages :
//! - une SAISIE (`faute_de_saisie`) : un code qu'aucune des deux nomenclatures ne connait refuse ; les deux sont admises,
//!   la fiche ne porte qu'un code et le moteur ne decide pas du jour ou la compagnie le change.
//! - UN CODE A CHANGER (`a_changer`) : a partir du mois qui precede l'entree en vigueur, un code NAF rev. 2 se signale
//!   sur la fiche Employeur, sans rien fermer, avec la page de l'INSEE ou la compagnie lit son code NAF 2025 (`SIRENE`).
//!   Aucune declaration ne le refuse : la norme P27V01 ne porte plus le code APE (S21.G00.06.003 et S21.G00.11.002
//!   retires, `logiciel/donnees/norme-dsn-base.json`), et le logiciel n'ecrit pas le bloc S21.G00.85 qui le garde.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use droit::fiche::CodeNaf;
use socle::date::Jour;
use socle::fichiers::{CheminRelatif, Empreinte, NomDeFichier};
use socle::garde_reseau::Url;
use socle::echec::R;

const BASE: CheminRelatif = CheminRelatif::du_moteur("naf-base.json");

/// LA PAGE DE L'INSEE OU UNE ENTREPRISE LIT SON CODE APE EN NAF 2025 : on y saisit son SIREN (« Numéro SIREN »), et sa
/// fiche dit le « Code APE NAF 2025 » (`atelier/reference/sources/insee-naf-2025/
/// insee-sirene-consultation-code-ape-naf-2025-20261216.txt`).
pub const SIRENE: Url = Url::du_moteur("https://sirene.gouv.fr/");

/// Le libelle du lien vers `SIRENE`.
pub const SIRENE_LIBELLE: &str = "sirene.gouv.fr";

/// `naf-base.json` : les sous-classes de la NAF 2025, et celles de la NAF rev. 2 avec les codes 2025 vers lesquels leur
/// contenu passe ; chacune sous son code sans point (`9001Z`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Base {
    #[serde(rename = "quoi")]
    _quoi: String,
    #[serde(rename = "note")]
    _note: String,
    /// L'empreinte de chaque fichier de l'INSEE releve.
    #[serde(rename = "sha256")]
    _sha256: BTreeMap<NomDeFichier, Empreinte>,
    /// Le jour ou la NAF 2025 remplace la NAF rev. 2 (decret n° 2025-736, art. 6).
    en_vigueur_naf_2025: Jour,
    naf_2025: BTreeMap<CodeNaf, Naf2025>,
    naf_rev2: BTreeMap<CodeNaf, NafRev2>,
}

/// Une sous-classe de la NAF 2025 : son code ecrit par l'INSEE (`90.20Y`) et son intitule.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Naf2025 {
    #[serde(rename = "code")]
    _code: String,
    #[serde(rename = "intitule")]
    _intitule: String,
}

/// Une sous-classe de la NAF rev. 2 : son code ecrit par l'INSEE, son intitule, sa correspondance (`Unique`,
/// `Multiple`) et les sous-classes 2025 vers lesquelles son contenu passe.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NafRev2 {
    #[serde(rename = "code")]
    _code: String,
    #[serde(rename = "intitule")]
    _intitule: String,
    #[serde(rename = "type")]
    _type: String,
    #[serde(rename = "vers")]
    _vers: Vec<Vers>,
}

/// Une sous-classe 2025 vers laquelle passe (une part de) une sous-classe rev. 2.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Vers {
    #[serde(rename = "code")]
    _code: String,
    #[serde(rename = "code_insee")]
    _code_insee: String,
    #[serde(rename = "intitule")]
    _intitule: String,
    #[serde(rename = "contenu")]
    _contenu: String,
}

fn base() -> R<Arc<Base>> {
    static CACHE: OnceLock<Arc<Base>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/naf-base.json"), "La table NAF livrée avec le logiciel ne se lit pas : le signaler au développeur.", Ok)
}

/// Le code tel que la fiche le porte : sans espace, en majuscules.
fn net(code: &str) -> String {
    code.trim().to_uppercase()
}

/// Le code `code`, tel que la fiche le porte (`net`), s'il a la forme d'un code APE ; sans elle, il n'est la sous-classe
/// d'aucune des deux nomenclatures.
fn sous_classe(code: &str) -> Option<CodeNaf> {
    match CodeNaf::lire(&net(code)) {
        Ok(c) => Some(c),
        Err(_) => None,
    }
}

/// Le code est-il une sous-classe de la NAF 2025 ?
pub fn en_naf_2025(code: &str) -> R<bool> {
    let b = base()?;
    Ok(sous_classe(code).is_some_and(|c| b.naf_2025.contains_key(&c)))
}

/// Le code est-il une sous-classe de la NAF rev. 2 ?
pub fn en_naf_rev2(code: &str) -> R<bool> {
    let b = base()?;
    Ok(sous_classe(code).is_some_and(|c| b.naf_rev2.contains_key(&c)))
}

/// LE PREMIER JOUR OU LE CODE `code` PEUT VALOIR : un code de la NAF 2025 que la NAF rev. 2 n'a pas, le jour ou la
/// NAF 2025 entre en vigueur (decret n° 2025-736 : `en_vigueur_naf_2025`) ; aucun pour un autre.
pub fn vaut_a_partir_du(code: &str) -> R<Option<Jour>> {
    let b = base()?;
    Ok((en_naf_2025(code)? && !en_naf_rev2(code)?).then(|| b.en_vigueur_naf_2025.clone()))
}

/// Ce qu'on reproche a un code APE saisi, ou `None`.
pub fn faute_de_saisie(code: &str) -> R<Option<socle::forme::PhraseQuiCite>> {
    let c = net(code);
    if en_naf_2025(&c)? || en_naf_rev2(&c)? {
        return Ok(None);
    }
    Ok(Some(socle::cite!(
        "« {} » n'est un code ni de la NAF rev. 2 ni de la NAF 2025 (INSEE, {}) : quatre chiffres et une lettre, \
tels que l'avis de situation Sirene les donne (9001Z en NAF rev. 2 ; 9020Y ou 9039G en NAF 2025, a partir du \
1er janvier 2027)",
        code.trim(),
        BASE
    )))
}

/// UN CODE APE A CHANGER : ce que la fiche Employeur dit, le jour `jour`, du code `code` qu'elle portera en dernier, ou
/// `None`. Un code NAF rev. 2 se signale a partir du mois qui precede l'entree en vigueur de la NAF 2025 (le temps de
/// lire le nouveau code et de le saisir) ; il ne ferme rien. La phrase dit ou lire le nouveau code (`SIRENE`, que la
/// route rend en lien) : le moteur ne le deduit pas de l'ancien.
pub fn a_changer(code: &str, jour: &Jour) -> R<Option<String>> {
    let b = base()?;
    if *jour < b.en_vigueur_naf_2025.mois_civil().precedent().premier_jour() || !en_naf_rev2(code)? {
        return Ok(None);
    }
    let quand = if *jour < b.en_vigueur_naf_2025 { "ne vaut plus à partir du" } else { "ne vaut plus depuis le" };
    Ok(Some(format!(
        "« {} » est un code APE de l'ancienne nomenclature, qui {} {}. Votre nouveau code est sur le site de l'Insee : \
saisissez-y votre SIREN, puis recopiez ici le « Code APE NAF 2025 ».",
        net(code),
        quand,
        b.en_vigueur_naf_2025.jj_mm_aaaa()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La table livree (`logiciel/donnees/naf-base.json`, correspondance de l'INSEE) : 9001Z est de la NAF rev. 2, et passe
    /// en 9020Y ou 9039G, de la NAF 2025
    /// (`atelier/reference/sources/insee-naf-2025/insee-naf-2025-correspondances-divisions-59-60-90-91-20260107.txt`).
    #[test]
    fn la_table_livree_dit_vers_quels_codes_passe_le_9001z() {
        assert!(en_naf_rev2("9001Z").unwrap() && !en_naf_2025("9001Z").unwrap());
        assert!(en_naf_2025("9020Y").unwrap() && en_naf_2025("9039G").unwrap());
        assert!(!en_naf_rev2("9020Y").unwrap());
    }
}
