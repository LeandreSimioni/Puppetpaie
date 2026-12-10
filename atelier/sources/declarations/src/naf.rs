//! Le code APE (NAF) de la fiche Employeur, en NAF rev. 2 ou en NAF 2025.
//!
//! La NAF 2025 « entre en vigueur le 1er janvier 2027 » et remplace la NAF rev. 2 a la meme date (decret n° 2025-736 du
//! 31/07/2025, art. 2 et 6 ; `atelier/reference/sources/insee-naf-2025/legifrance-decret-2025-736-naf-2025-20250731.txt`).
//! Les deux nomenclatures n'ont aucun code en commun ; la table livree (`logiciel/donnees/naf-base.json`, relevee par
//! `moteur-atelier extraire naf` sur les fichiers de l'INSEE) dit, pour chaque code rev. 2, vers quels codes 2025 son
//! contenu passe. Elle ne choisit pas : `90.01Z` (arts du spectacle vivant) passe en `90.20Y` (activites de spectacle)
//! ou en `90.39G` (production et organisation d'evenements culturels) selon l'activite, et c'est l'INSEE qui attribue le
//! code (decret, art. 5 ; notification, avis de situation Sirene).
//!
//! Deux usages :
//! - une SAISIE (`faute_de_saisie`) : un code qu'aucune des deux nomenclatures ne connait refuse ; les deux sont admises,
//!   la fiche ne porte qu'un code et le moteur ne decide pas du jour ou la compagnie le change.
//! - un fichier DSN en norme P27V01 (`verifier_pour`) : « Il convient neanmoins de s'assurer que le code NAF soit modifie
//!   en adequation avec cette nouvelle nomenclature (NAF 2025) », et « a compter de la mise en production DSN de janvier
//!   2027, il est prevu que la nomenclature NAF 2025 s'applique quelle que soit la version de norme (P27 et P26) »
//!   (actualite net-entreprises du 08/10/2026, `atelier/reference/sources/net-entreprises-actualites/
//!   net-entreprises-actualite-naf-2025-en-dsn-janvier-2027-20261008.txt`). Un fichier P27V01 n'existe qu'apres cette
//!   mise en production : la fiche Employeur (et chaque etablissement qui porte son code) doit alors etre en NAF 2025.
//!   La regle se lit dans la version (`regles.code_naf_en_naf_2025` de `norme-dsn-base.json`). Un fichier P26V01 ne se
//!   controle pas : avant la mise en production il se depose en NAF rev. 2, apres en NAF 2025, et le jour de la mise en
//!   production n'est pas publie (D1).

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use droit::fiche::Lue as _;
use droit::fiche::CodeNaf;
use socle::fichiers::{CheminRelatif, Empreinte, NomDeFichier};
use crate::norme::Norme;
use socle::echec::{refus, refus_avec, Lieu, R};

const BASE: CheminRelatif = CheminRelatif::du_moteur("naf-base.json");

/// La regle de `norme-dsn-base.json` qui demande la NAF 2025.
pub const REGLE: &str = "code_naf_en_naf_2025";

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
    #[serde(rename = "en_vigueur_naf_2025")]
    _en_vigueur_naf_2025: String,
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
    code: String,
    intitule: String,
    #[serde(rename = "type")]
    _type: String,
    vers: Vec<Vers>,
}

/// Une sous-classe 2025 vers laquelle passe (une part de) une sous-classe rev. 2.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Vers {
    #[serde(rename = "code")]
    _code: String,
    code_insee: String,
    intitule: String,
    contenu: String,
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

/// Ce qu'on reproche a un code APE saisi, ou `None`.
pub fn faute_de_saisie(code: &str) -> R<Option<String>> {
    let c = net(code);
    if en_naf_2025(&c)? || en_naf_rev2(&c)? {
        return Ok(None);
    }
    let sans_point = c.replace('.', "");
    if sans_point != c && (en_naf_2025(&sans_point)? || en_naf_rev2(&sans_point)?) {
        return Ok(Some(format!("le code APE s'ecrit sans le point : {}", sans_point)));
    }
    Ok(Some(format!(
        "« {} » n'est un code ni de la NAF rev. 2 ni de la NAF 2025 (INSEE, {}) : quatre chiffres et une lettre, sans \
point, tels que l'avis de situation Sirene les donne (9001Z en NAF rev. 2 ; 9020Y ou 9039G en NAF 2025, a partir du \
1er janvier 2027)",
        code.trim(),
        BASE
    )))
}

/// La phrase d'un code NAF rev. 2 dans un fichier qui veut la NAF 2025 : vers quels codes il passe, et quoi faire.
fn refus_rev2(ou: &str, code: &str, version: droit::natures::VersionDeLaNorme) -> R<String> {
    let b = base()?;
    let Some(e) = sous_classe(code).and_then(|c| b.naf_rev2.get(&c)) else {
        return Err(socle::refus!("Code APE (NAF) {} : « {} » n'est pas dans la NAF rev. 2 livrée : le signaler au développeur.", ou, code));
    };
    let vers: Vec<String> =
        e.vers.iter().map(|x| format!("{} ({} : {})", x.code_insee, x.intitule, x.contenu.trim_start_matches("- "))).collect();
    let devient = match vers.len() {
        0 => "n'a pas de correspondance dans la table de l'INSEE".to_string(),
        1 => format!("devient {}", vers[0]),
        _ => format!("devient, selon l'activite, {}", vers.join(" ou ")),
    };
    Ok(format!(
        "Code APE (NAF) {} : « {} » ({}) est un code de la NAF rev. 2, qui n'a plus cours depuis le 1er janvier 2027 \
(decret n° 2025-736, art. 2 et 6). Un fichier DSN en norme {} se depose apres la mise en production de janvier 2027, \
quand « la nomenclature NAF 2025 s'applique quelle que soit la version de norme » (net-entreprises, 08/10/2026). En NAF \
2025, {} {}. C'est l'INSEE qui attribue le code (notification, avis de situation Sirene) : le logiciel ne le choisit \
pas. Saisir le code notifie dans Configuration › Employeur, « Code APE (NAF) », sans le point. Rien n'est ecrit.",
        ou,
        code,
        e.intitule,
        version,
        e.code,
        devient
    ))
}

/// Le code APE que porte la fiche Employeur (un autre etablissement n'en porte pas).
fn codes_de(ent: &droit::fiche::ChampsEntreprise) -> Vec<(String, String)> {
    ent.naf.remplie().filter(|c| !c.trim().is_empty()).map(|c| ("de la fiche Employeur".to_string(), net(c))).into_iter().collect()
}

/// Un fichier DSN de la version `norme` peut-il partir avec les codes APE de cette fiche Employeur ? Seule une version
/// qui porte la regle `code_naf_en_naf_2025` les controle : un code NAF rev. 2 refuse avec la phrase qui dit vers quels
/// codes il passe ; un code que la NAF 2025 ne connait pas refuse.
pub fn verifier_pour(norme: &Norme, ent: &droit::fiche::ChampsEntreprise) -> R<()> {
    if norme.regle(REGLE)?.is_none() {
        return Ok(());
    }
    for (ou, code) in codes_de(ent) {
        if en_naf_2025(&code)? {
            continue;
        }
        if en_naf_rev2(&code)? {
            return Err(refus(refus_rev2(&ou, &code, norme.version)?));
        }
        return Err(refus_avec(
            format!(
                "Code APE (NAF) {} : « {} » n'est pas un code de la NAF 2025 (INSEE), que tout fichier DSN \
en norme {} demande (net-entreprises, 08/10/2026). Saisir dans Configuration › Employeur, « Code APE (NAF) », le code que \
l'INSEE a notifie, sans le point. Rien n'est ecrit.",
                ou, code, norme.version
            ),
            Lieu { fichier: Some(BASE), ..Default::default() },
        ));
    }
    Ok(())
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
