//! Les jours feries et ceux qui sont chomes.
//!
//! Un ferie n'est pas forcement chome : la loi ne rend chome d'office que
//! le 1er mai. Le reste se lit dans la fiche entreprise
//! (`jours_feries_chomes`). Les dates mobiles se comptent depuis Paques.
//!
//! `Jours` : la date et le nom de chaque jour, dans l'ordre du fichier livre.

use crate::date::{Jour, Periode};
use crate::mois::Annee;
use crate::fichiers::{forme_en_cache, FormeGardee};
use crate::echec::{refus, R};
use serde::Deserialize;
use std::sync::{Arc, OnceLock};

/// La date et le nom de chaque jour, une date une fois, dans l'ordre ou elle vient.
pub type Jours = Vec<(Jour, String)>;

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
    mois: Option<i64>,
    jour: Option<i64>,
    paques: Option<i64>,
    /// Chome par la loi elle-meme (le 1er mai : la source de `chome`).
    chome_de_droit: bool,
    /// Ce que la loi dit de ce jour chome : celle d'une fete chomee de droit.
    chome: Option<TexteDeLoi>,
    /// Ce que la loi dit du salarie qui travaille ce jour.
    si_travaille: Option<TexteDeLoi>,
}

/// LE PASSAGE D'UNE LOI QU'UNE FETE CITE (`chome`, `si_travaille` de `feries-base.json`) : sa `source`, dans la forme des
/// sources (`droit::source::Fondement`, le passage cite et son article sur Legifrance). Le socle ne prend pas cette forme,
/// qui vit au-dessus de lui : il la garde sans la lire (`forme::Objet`), et qui la montre la lit en sa forme.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TexteDeLoi {
    source: crate::forme::Objet,
}

/// Le jour d'une fete : fixe dans l'annee, ou a tant de jours du dimanche de Paques.
enum Quand {
    Fixe { mois: i64, jour: i64 },
    Paques(i64),
}

/// Une fete legale, telle que le fichier livre la dit ; `chomee` : ce que la loi en dit quand elle la rend chomee.
struct Fete {
    nom: String,
    quand: Quand,
    chomee: Option<JourChomeDeDroit>,
}

/// UN JOUR QUE LA LOI REND CHOME (`chome_de_droit` : le 1er mai) : le nom de sa fete, la source de ce que la loi dit de
/// ce jour (`dit`) et du salarie qui y travaille (`si_travaille`), telles que `feries-base.json` les livre (`TexteDeLoi`) :
/// chacune se lit en `droit::source::Fondement`.
#[derive(Debug, Clone, PartialEq)]
pub struct JourChomeDeDroit {
    pub nom: String,
    pub dit: crate::forme::Objet,
    pub si_travaille: Option<crate::forme::Objet>,
}

const ILLISIBLE: &str = "Les jours fériés livrés avec le logiciel ne se lisent pas : le signaler au développeur.";

/// LA SEULE LECTURE de `feries-base.json`, une fois tant qu'il ne change pas. Une fete dit sa date fixe ou son ecart a
/// Paques, l'un ou l'autre.
fn fetes() -> R<Arc<Vec<Fete>>> {
    static CACHE: OnceLock<FormeGardee<Vec<Fete>>> = OnceLock::new();
    forme_en_cache(&CACHE, &const { crate::fichiers::CheminRelatif::du_moteur("feries-base.json") }, ILLISIBLE, |b: BaseFeries| {
        b.jours
            .into_iter()
            .enumerate()
            .map(|(i, f)| {
                let quand = match (f.mois, f.jour, f.paques) {
                    (Some(mois), Some(jour), None) => Quand::Fixe { mois, jour },
                    (None, None, Some(p)) => Quand::Paques(p),
                    _ => {
                        return Err(crate::echec::a_la_cle(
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
                        return Err(crate::echec::a_la_cle(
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

/// Le jour `an`-`mois`-`jour`, ou le refus qui dit ce qui ne va pas (l'annee, le mois, le jour).
pub(crate) fn date_ou_refus(an: i64, mois: i64, jour: i64) -> R<Jour> {
    if !(1..=9999).contains(&an) {
        return Err(refus(crate::date::annee_impossible(an)));
    }
    if !(1..=12).contains(&mois) {
        return Err(refus(crate::mois::mois_impossible(mois)));
    }
    Jour::nouveau(an as i32, mois as u32, jour.max(0) as u32)
        .ok_or_else(|| refus(crate::date::jour_impossible(an, mois, jour)))
}

fn inserer(out: &mut Jours, jour: Jour, nom: &str) {
    match out.iter_mut().find(|(j, _)| *j == jour) {
        Some(e) => e.1 = nom.to_string(),
        None => out.push((jour, nom.to_string())),
    }
}

/// Le dimanche de Paques (Meeus, comput gregorien).
pub fn paques(annee: Annee) -> R<Jour> {
    let an = i64::from(annee.nombre());
    let a = an.rem_euclid(19);
    let (b, c) = (an.div_euclid(100), an.rem_euclid(100));
    let (d_, e) = (b.div_euclid(4), b.rem_euclid(4));
    let f = (b + 8).div_euclid(25);
    let g = (b - f + 1).div_euclid(3);
    let h = (19 * a + b - d_ - g + 15).rem_euclid(30);
    let (i, k) = (c.div_euclid(4), c.rem_euclid(4));
    let l = (32 + 2 * e + 2 * i - h - k).rem_euclid(7);
    let m = (a + 11 * h + 22 * l).div_euclid(451);
    let t = h + l - 7 * m + 114;
    date_ou_refus(an, t.div_euclid(31), t.rem_euclid(31) + 1)
}

/// Les onze fetes legales de l'annee.
pub fn feries(annee: Annee) -> R<Jours> {
    let mut out = Jours::new();
    let dimanche = paques(annee)?;
    for f in fetes()?.iter() {
        let jour = match f.quand {
            Quand::Paques(ecart) => dimanche.plus_jours(ecart)?,
            Quand::Fixe { mois, jour } => date_ou_refus(i64::from(annee.nombre()), mois, jour)?,
        };
        inserer(&mut out, jour, &f.nom);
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

/// Ce que la fiche entreprise chome : `tous` les feries, sinon le 1er mai seulement.
pub const TOUS: &str = "tous";

/// Les feries chomes dans cette entreprise, cette annee. `dits` : ce que sa fiche en dit (`jours_feries_chomes` : `tous`,
/// `1er mai seulement`) ; rien de dit, le plancher legal.
pub fn chomes(annee: Annee, dits: Option<&str>) -> R<Jours> {
    match dits {
        Some(TOUS) => feries(annee),
        _ => chomes_de_droit(annee),
    }
}

/// UN COMPTE DU CALENDRIER SUR DES FERIES (des jours ouvres, un delai en heures) : `compte` les recoit de `feries` ; un
/// fichier des feries qui ne se lit pas le rend `Illisible`, tout autre echec du compte sort du calendrier
/// (`CalculImpossible`). Le seul endroit qui le dit.
pub fn compte_du_calendrier<T>(feries: impl Fn(Annee) -> R<Jours>, compte: impl FnOnce(&dyn Fn(Annee) -> R<Jours>) -> R<T>) -> R<T> {
    use crate::echec::Classe;
    let lus = |a: Annee| feries(a).map_err(|m| m.reclasser(Classe::Illisible));
    compte(&lus).map_err(|m| match m.classe {
        Some(Classe::Illisible) => m,
        _ => m.reclasser(Classe::CalculImpossible),
    })
}

/// Les feries chomes d'une periode, annees a cheval comprises.
pub fn chomes_entre(periode: &Periode, dits: Option<&str>) -> R<Jours> {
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
    /// l. 92-105), Paques au comput gregorien ; le 1er mai seul chome de droit (L3133-4).
    #[test]
    fn les_feries_de_l_annee() {
        for (an, m, j) in [(2024, 3, 31), (2025, 4, 20), (2026, 4, 5), (2027, 3, 28)] {
            assert_eq!(paques(Annee::nouvelle(an.into()).unwrap()).unwrap(), Jour::nouveau(an, m, j).unwrap());
        }
        let a2026 = Annee::nouvelle(2026).unwrap();
        let jours: Vec<String> = feries(a2026).unwrap().into_iter().map(|(j, _)| j.iso()).collect();
        assert_eq!(
            jours,
            ["2026-01-01", "2026-04-06", "2026-05-01", "2026-05-08", "2026-05-14", "2026-05-25", "2026-07-14", "2026-08-15", "2026-11-01", "2026-11-11", "2026-12-25"]
        );
        let chomes: Vec<String> = chomes_de_droit(a2026).unwrap().into_iter().map(|(j, _)| j.iso()).collect();
        assert_eq!(chomes, ["2026-05-01"]);
    }
}
