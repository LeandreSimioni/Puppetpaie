//! Les jours feries et ceux qui sont chomes.
//!
//! Un ferie n'est pas forcement chome : la loi ne rend chome d'office que
//! le 1er mai. Le reste se lit dans la fiche Employeur
//! (`jours_feries_chomes`). Les dates mobiles se comptent depuis Paques (`socle::feries::paques`).
//!
//! `Jours` : la date et le nom de chaque jour, dans l'ordre du fichier livre.

use crate::fiche::JoursFeriesChomes;
use crate::source::{regles, Fondement};
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::feries::{Jours, QuandDUneFete};
use socle::forme::livree;
use socle::mois::Annee;
use socle::valeur_de_texte::Libelle;
use std::sync::{Arc, OnceLock};

regles! {
    /// Les textes de `feries-base.json`.
    pub struct TextesDesFetes {
        pub jours: Vec<TexteDUneFete>,
    }
}

regles! {
    pub struct TexteDUneFete {
        pub quand: Fondement,
        pub chome: Option<JourChomeDeDroit>,
    }
    designe {
        pub nom: Libelle,
    }
}

/// UNE FETE LEGALE, le jour que son texte dit.
#[derive(Debug, Clone)]
pub struct Fete {
    pub nom: Libelle,
    pub quand: QuandDUneFete,
    pub chome: Option<JourChomeDeDroit>,
}

regles! {
    pub struct JourChomeDeDroit {
        pub dit: Fondement,
        pub si_travaille: Fondement,
    }
}

const ILLISIBLE: &str = socle::du_logiciel!("Les jours fériés livrés avec le logiciel ne se lisent pas.");

pub(crate) fn textes_livres() -> R<Arc<TextesDesFetes>> {
    static CACHE: OnceLock<Arc<TextesDesFetes>> = OnceLock::new();
    livree(&CACHE, crate::donnee!("feries-base.json"), ILLISIBLE, Ok)
}

fn fetes() -> R<Arc<Vec<Fete>>> {
    Ok(crate::grammaire::calculs()?.mesures.fetes.clone())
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
        inserer(&mut out, f.quand.jour_en(annee)?, f.nom.as_str());
    }
    Ok(out)
}

/// Ceux que la loi rend chomes : le 1er mai, et lui seul.
pub fn chomes_de_droit(annee: Annee) -> R<Jours> {
    let mut out = Jours::new();
    for f in fetes()?.iter().filter(|f| f.chome.is_some()) {
        inserer(&mut out, f.quand.jour_en(annee)?, f.nom.as_str());
    }
    Ok(out)
}

pub fn chome_de_droit(jour: &Jour) -> R<Option<(Libelle, JourChomeDeDroit)>> {
    for f in fetes()?.iter() {
        if let Some(chome) = &f.chome {
            if f.quand.jour_en(jour.annee())? == *jour {
                return Ok(Some((f.nom.clone(), chome.clone())));
            }
        }
    }
    Ok(None)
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
