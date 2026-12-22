//! Les jours feries et ceux qui sont chomes.
//!
//! Un ferie n'est pas forcement chome : la loi ne rend chome d'office que
//! le 1er mai. Le reste se lit dans la fiche Employeur
//! (`jours_feries_chomes`). Les dates mobiles se comptent depuis Paques (`socle::feries::paques`).
//!
//! `Jours` : la date et le nom de chaque jour, dans l'ordre du fichier livre.

use crate::fiche::JoursFeriesChomes;
use serde::Deserialize;
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::feries::{Jours, QuandDUneFete};
use socle::forme::livree;
use socle::mois::{Annee, MoisDeLAnnee};
use std::sync::{Arc, OnceLock};

/// `feries-base.json` : les fetes legales de L3133-1, dans l'ordre de l'article.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseFeries {
    #[serde(rename = "quoi")]
    _quoi: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "note")]
    _note: String,
    jours: Vec<FeteLue>,
}

/// Une fete du fichier : a date fixe (`mois`, `jour`), ou comptee depuis le dimanche de Paques (`paques`, en jours).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeteLue {
    nom: String,
    #[serde(rename = "article")]
    _article: String,
    mois: Option<MoisDeLAnnee>,
    jour: Option<u32>,
    paques: Option<u32>,
    /// Chome par la loi elle-meme (le 1er mai : la source de `chome`).
    chome_de_droit: bool,
    /// Ce que la loi dit de ce jour chome : celle d'une fete chomee de droit.
    chome: Option<TexteDeLoi>,
    /// Ce que la loi dit du salarie qui travaille ce jour.
    si_travaille: Option<TexteDeLoi>,
}

/// LE PASSAGE D'UNE LOI QU'UNE FETE CITE (`chome`, `si_travaille` de `feries-base.json`) : sa `source`, dans la forme des
/// sources (le passage cite et son article sur Legifrance), lue une fois, au chargement du fichier.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TexteDeLoi {
    source: crate::source::Fondement,
}

/// Une fete legale, telle que le fichier livre la dit ; `chomee` : ce que la loi en dit quand elle la rend chomee.
struct Fete {
    nom: String,
    quand: QuandDUneFete,
    chomee: Option<JourChomeDeDroit>,
}

/// UN JOUR QUE LA LOI REND CHOME (`chome_de_droit` : le 1er mai) : le nom de sa fete, ce que la loi dit de ce jour
/// (`dit`) et du salarie qui y travaille (`si_travaille`), tels que `feries-base.json` les livre, lus en leur forme au
/// chargement du fichier.
///
/// Jour que la loi rend chômé : le 1er mai : le nom de sa fête, la source de ce que la loi dit de ce jour et du salarié
/// qui y travaille, telles que `feries-base.json` les livre, lues une fois, strictes, au chargement du fichier, en
/// `droit::source::Fondement` : la seule lecture des fêtes est dans `droit`, qui voit la forme des sources.
#[derive(Debug, Clone, PartialEq)]
pub struct JourChomeDeDroit {
    pub nom: String,
    pub dit: crate::source::Fondement,
    pub si_travaille: Option<crate::source::Fondement>,
}

const ILLISIBLE: &str = socle::du_logiciel!("Les jours fériés livrés avec le logiciel ne se lisent pas.");

/// LA SEULE LECTURE de `feries-base.json`, rangé dans le programme, une fois par processus. Une fete dit sa date fixe
/// ou son ecart a Paques, l'un ou l'autre.
fn fetes() -> R<Arc<Vec<Fete>>> {
    static CACHE: OnceLock<Arc<Vec<Fete>>> = OnceLock::new();
    livree(&CACHE, include_str!("../../../../logiciel/donnees/feries-base.json"), ILLISIBLE, |b: BaseFeries| {
        b.jours
            .into_iter()
            .enumerate()
            .map(|(i, f)| {
                let quand = match (f.mois, f.jour, f.paques) {
                    (Some(mois), Some(jour), None) => QuandDUneFete::fixe(mois, jour),
                    (None, None, Some(p)) => QuandDUneFete::apres_paques(p),
                    _ => {
                        return Err(socle::echec::a_la_cle(
                            ILLISIBLE,
                            &format!("jours[{}]", i),
                            "une fête dit son mois et son jour, ou son écart à Pâques, l'un ou l'autre",
                        ))
                    }
                };
                // Une fete chomee de droit dit ce que la loi en dit ; une autre n'en dit rien.
                let chomee = match (f.chome_de_droit, f.chome, f.si_travaille) {
                    (true, Some(dit), si_travaille) => Some(JourChomeDeDroit { nom: f.nom.clone(), dit: dit.source, si_travaille: si_travaille.map(|t| t.source) }),
                    (false, None, None) => None,
                    _ => {
                        return Err(socle::echec::a_la_cle(
                            ILLISIBLE,
                            &format!("jours[{}]", i),
                            "une fête chômée de droit dit ce que la loi en dit (`chome`) ; une autre ne dit rien de son chômage",
                        ))
                    }
                };
                Ok(Fete { nom: f.nom, quand, chomee })
            })
            .collect()
    })
}

fn inserer(out: &mut Jours, jour: Jour, nom: &str) {
    match out.iter_mut().find(|(j, _)| *j == jour) {
        Some(e) => e.1 = nom.to_string(),
        None => out.push((jour, nom.to_string())),
    }
}

/// Les onze fetes legales de l'annee.
pub fn feries(annee: Annee) -> R<Jours> {
    let mut out = Jours::new();
    for f in fetes()?.iter() {
        inserer(&mut out, f.quand.jour_en(annee)?, &f.nom);
    }
    Ok(out)
}

/// Ceux que la loi rend chomes : le 1er mai, et lui seul.
pub fn chomes_de_droit(annee: Annee) -> R<Jours> {
    let fetes = fetes()?;
    let noms: Vec<&str> = fetes.iter().filter(|f| f.chomee.is_some()).map(|f| f.nom.as_str()).collect();
    Ok(feries(annee)?.into_iter().filter(|(_, n)| noms.contains(&n.as_str())).collect())
}

/// LE JOUR `jour` EST-IL UNE FETE QUE LA LOI REND CHOMEE (`chomes_de_droit` : le 1er mai) ? Ce que le fichier livre en
/// dit (`JourChomeDeDroit`) ; `None` : un autre jour.
pub fn chome_de_droit(jour: &Jour) -> R<Option<JourChomeDeDroit>> {
    let fetes = fetes()?;
    let Some((_, nom)) = chomes_de_droit(jour.annee())?.into_iter().find(|(j, _)| j == jour) else { return Ok(None) };
    Ok(fetes.iter().find(|f| f.nom == nom).and_then(|f| f.chomee.clone()))
}

/// Les feries chomes dans cette entreprise, cette annee. `dits` : ce que sa fiche en dit (`jours_feries_chomes`) ; rien de
/// dit, le plancher legal.
pub fn chomes(annee: Annee, dits: Option<JoursFeriesChomes>) -> R<Jours> {
    match dits {
        Some(JoursFeriesChomes::Tous) => feries(annee),
        Some(JoursFeriesChomes::PremierMaiSeulement) | None => chomes_de_droit(annee),
    }
}

/// Les feries chomes d'une periode, annees a cheval comprises.
pub fn chomes_entre(periode: &Periode, dits: Option<JoursFeriesChomes>) -> R<Jours> {
    let mut out = Jours::new();
    for annee in periode.debut().annee().jusqu_a(periode.fin().annee()) {
        for (jour, nom) in chomes(annee, dits)? {
            if periode.contient(&jour) {
                inserer(&mut out, jour, &nom);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les onze fetes legales de C. trav. L3133-1 (`atelier/reference/sources/code-du-travail/articles-20261021.md`,
    /// l. 92-105), Paques au comput gregorien (`socle::feries::paques`) ; le 1er mai seul chome de droit (L3133-4).
    #[test]
    fn les_feries_de_l_annee() {
        let a2026: Annee = socle::forme::lire_texte("2026", "L'année du test ne se lit pas.").unwrap();
        let jours: Vec<String> = feries(a2026).unwrap().into_iter().map(|(j, _)| j.iso()).collect();
        assert_eq!(
            jours,
            ["2026-01-01", "2026-04-06", "2026-05-01", "2026-05-08", "2026-05-14", "2026-05-25", "2026-07-14", "2026-08-15", "2026-11-01", "2026-11-11", "2026-12-25"]
        );
        let chomes: Vec<String> = chomes_de_droit(a2026).unwrap().into_iter().map(|(j, _)| j.iso()).collect();
        assert_eq!(chomes, ["2026-05-01"]);
    }
}
