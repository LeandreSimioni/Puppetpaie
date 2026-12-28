//! `moteur-atelier extraire naf <structure.xlsx> <correspondances.xlsx> <sortie.json>` : les codes de la NAF 2025 et de la NAF
//! rev. 2 (INSEE), pour `logiciel/donnees/naf-base.json` (que lit `droit::naf`).
//!
//! Les deux classeurs sont ceux de la page INSEE « NAF 2025 » (https://www.insee.fr/fr/information/8181066), deposes dans
//! `atelier/reference/sources/insee-naf-2025/` (son `LISEZ-MOI.md`) :
//!   - la structure (`insee-naf-2025-structure-20241004.xlsx`), feuille « Sous-classes » : le code (`90.20Y`) de chaque
//!     sous-classe ;
//!   - la correspondance (`insee-naf-2025-correspondances-naf-rev2-vers-naf-2025-20260107.xlsx`), feuille « NAF rév. 2
//!     vers NAF 2025 » : chaque sous-classe NAF rev. 2.
//!
//! Les codes s'ecrivent dans le JSON comme la fiche Employeur les porte : quatre chiffres et une lettre, sans le point
//! (`9020Y`). Rien n'est interprete : le releve recopie. La date d'entree en vigueur vient du decret n° 2025-736 du
//! 31/07/2025, depose a cote, avec sa source.

use std::path::Path;

use regex::Regex;
use serde::Serialize;

use super::{case, date_du_releve, propre, sha256, EnOrdre, Rang, Releve};
use socle::date::Jour;
use socle::fichiers::{repr, NomDeFichier};
use disque::lecture_xlsx;
use socle::echec::R;

const QUOI: &str = "Les codes de la NAF 2025 et de la NAF rév. 2 (sous-classes). La fiche Employeur porte le code APE sans \
                    point (`9020Y`). Le moteur s'en sert pour reconnaître un code saisi et pour signaler sur la fiche, à \
                    partir du mois qui précède l'entrée en vigueur, un code NAF rév. 2 à changer : il ne déduit jamais le \
                    nouveau code de l'ancien, c'est l'INSEE qui l'attribue (`droit/src/naf.rs`).";

/// Le referentiel `naf-base.json`, apres `quoi` et `note`.
#[derive(Serialize)]
struct Naf {
    sha256: EnOrdre<socle::fichiers::Empreinte>,
    en_vigueur_naf_2025: EntreeEnVigueur,
    naf_2025: Vec<String>,
    naf_rev2: Vec<String>,
}

/// Le jour ou la NAF 2025 entre en vigueur, et le decret qui le dit.
#[derive(Serialize)]
struct EntreeEnVigueur {
    le: &'static str,
    source: Decret,
}

#[derive(Serialize)]
struct Decret {
    fichier: &'static str,
    emetteur: &'static str,
    article: &'static str,
    lien: &'static str,
    citation: &'static str,
}

fn sans_point(code: &str) -> String {
    code.replace('.', "")
}

/// Le releve : `naf_2025` et `naf_rev2`, les codes de chacune, dans l'ordre des classeurs.
pub fn relever(structure: &Path, correspondances: &Path, jour: &Jour) -> R<Releve> {
    let code = Regex::new(r"\A\d\d\.\d\d[A-Z]\z").expect("motif");
    let codes = |classeur: &Path, feuille: &str| -> R<Vec<String>> {
        let mut lus: Vec<String> = Vec::new();
        for r in lecture_xlsx::lignes(classeur, feuille)? {
            let r: Rang = r.iter().map(propre).collect();
            let Some(c) = case(&r, 0).filter(|c| code.is_match(c)).map(sans_point) else { continue };
            if !lus.contains(&c) {
                lus.push(c);
            }
        }
        Ok(lus)
    };
    let naf_2025 = codes(structure, "Sous-classes")?;
    let naf_rev2 = codes(correspondances, "NAF rév. 2 vers NAF 2025")?;
    let communs: Vec<String> = naf_2025.iter().filter(|c| naf_rev2.contains(c)).map(|c| repr(c)).collect();
    if !communs.is_empty() {
        return Err(refus!("codes communs aux deux nomenclatures, le moteur ne saurait pas les dater : [{}]", communs.join(", ")));
    }
    let (n_2025, n_rev2) = (naf_2025.len(), naf_rev2.len());
    let (nom_s, nom_c) = (NomDeFichier::du(structure)?.to_string(), NomDeFichier::du(correspondances)?.to_string());
    let sha = EnOrdre(vec![(nom_s.clone(), sha256(structure)?), (nom_c.clone(), sha256(correspondances)?)]);
    let note = format!(
        "INSEE, page « NAF 2025 » (https://www.insee.fr/fr/information/8181066) : {} (structure, feuille \
         « Sous-classes ») et {} (feuille « NAF rév. 2 vers NAF 2025 »), deposes dans \
         atelier/reference/sources/insee-naf-2025/. Releve automatiquement par `moteur extraire naf` le {}.",
        nom_s, nom_c, date_du_releve(jour)
    );
    let en_vigueur_naf_2025 = EntreeEnVigueur {
        le: "2027-01-01",
        source: Decret {
            fichier: "atelier/reference/sources/insee-naf-2025/legifrance-decret-2025-736-naf-2025-20250731.txt",
            emetteur: "loi",
            article: "décret n° 2025-736 du 31 juillet 2025, art. 2",
            lien: "https://www.legifrance.gouv.fr/loda/id/JORFTEXT000052019213/",
            citation: "Cette nomenclature entre en vigueur le 1er janvier 2027 en métropole",
        },
    };
    let corps = Naf { sha256: sha, en_vigueur_naf_2025, naf_2025, naf_rev2 };
    Ok(Releve::nouveau(QUOI, note, corps, 1, false, vec![format!("{} sous-classes NAF 2025, {} sous-classes NAF rev. 2", n_2025, n_rev2)]))
}
