//! UNE DECLARATION EN CLAIR (Leandre, 18/12/2026 : « quand on affiche la DSN, on puisse afficher la DSN avec le nom, à
//! quoi correspond le code », « démocratiser la paye, la rendre accessible » ; 19/12/2026 : « il y avait le fichier à
//! droite. Et après, à quoi ça correspondait à gauche », « dans la partie de droite, il faudrait voir le [fichier] le
//! plus possible tel qu'il est ») : le fichier deja ecrit, lu morceau par morceau, chaque morceau tel qu'il est ecrit,
//! avec ce qu'il est et ce qu'il dit. Rien ne s'y recalcule et rien n'y change : le fichier reste tel qu'il part.
//!
//! - UNE DSN OU UN SIGNALEMENT (`dsn`) : une rangee par ligne du fichier, une partie par bloc qui commence (chaque
//!   cotisation, chaque contrat). Le nom d'un
//!   bloc et celui d'une rubrique sont ceux du tableau des usages (`usages-dsn-base.json` : « S21.G00.40 Contrat
//!   (Contrat de travail, convention, mandat) », « S21.G00.40.021 Motif de recours ») ; le sens d'un code, celui de sa
//!   liste de valeurs (`formats-dsn-base.json` : « 02 » -> « Accroissement temporaire de l'activité de l'entreprise ») :
//!   les tables de la version de la norme que le fichier porte (S10.G00.00.006, `norme::du_fichier`). Une date et un
//!   nombre se lisent dans la forme que le classeur de la norme leur donne (`formats::FormeEnClair`), que seule sa
//!   version 2027 releve : la forme d'une rubrique est celle de la premiere version livree qui la dit, comme son format
//!   pour une saisie (`formats::format_de`).
//! - UNE DPAE (`dpae`) : une rangee par zone remplie du dessin d'enregistrement (`dpae::DESSIN`), les blancs des zones
//!   vides qui la suivent colles a son morceau du fichier ; une partie par embauche quand le fichier en porte plusieurs.

use crate::usages::{lignes, rubrique_valeur};
use socle::echec::R;

/// UNE RANGEE D'UNE DECLARATION EN CLAIR : le titre de la partie qui commence (un bloc d'une DSN, une embauche d'une
/// DPAE), ou un morceau du fichier : ce qu'il est (aucun nom : la norme ne le nomme pas), ce qu'il dit en clair, et le
/// morceau tel qu'il est ecrit, blancs compris.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeeEnClair {
    /// Une partie : son titre (aucun : la norme ne nomme pas le bloc), et ce que le fichier ecrit d'elle (le code d'un bloc).
    Partie { titre: Option<String>, fichier: Option<String> },
    Valeur { nom: Option<String>, dit: String, fichier: String },
}

/// Le libelle d'un code, sa premiere lettre en capitale (« accroissement temporaire... » -> « Accroissement... »).
fn capitale(libelle: &str) -> String {
    let mut c = libelle.chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// La DSN ou le signalement `texte`, tel qu'il est ecrit, en clair, dans l'ordre du fichier ; une ligne qui n'ecrit pas
/// une rubrique de la norme n'en donne aucune. Un fichier qui ne porte pas sa version de la norme se refuse
/// (`norme::du_fichier`).
pub fn dsn(texte: &str) -> R<Vec<RangeeEnClair>> {
    let norme = crate::norme::du_fichier(texte)?;
    let (usages, formats) = (crate::usages::table_de(&norme)?, crate::formats::table_de(&norme)?);
    let toutes = crate::norme::versions()?.iter().map(crate::formats::table_de).collect::<R<Vec<_>>>()?;
    let mut out = Vec::new();
    let mut precedente: Option<droit::natures::RubriqueDeLaNorme> = None;
    for ligne in lignes(texte) {
        let Some((rubrique, ecrit)) = rubrique_valeur(ligne) else { continue };
        // Un bloc commence quand la rubrique change de bloc, ou que son numero ne monte plus (une seconde cotisation
        // a la suite de la premiere).
        if !precedente.is_some_and(|p| p.du_meme_bloc(rubrique) && p < rubrique) {
            // Le bloc, sous le nom que le tableau lui donne, et son code tel que le fichier l'ecrit.
            out.push(RangeeEnClair::Partie { titre: usages.blocs.get(&rubrique.bloc()).cloned(), fichier: Some(rubrique.bloc().to_string()) });
        }
        precedente = Some(rubrique);
        let code = formats.formats.get(&rubrique).and_then(|f| f.valeurs.as_ref()).and_then(|v| v.get(ecrit));
        let forme = toutes.iter().find_map(|t| t.formats.get(&rubrique).and_then(|f| f.forme));
        let dit = match (code, forme) {
            (Some(libelle), _) => capitale(libelle),
            (None, Some(forme)) => forme.dire(ecrit),
            (None, None) => ecrit.to_string(),
        };
        out.push(RangeeEnClair::Valeur { nom: usages.usages.get(&rubrique).map(|e| e.libelle.clone()), dit, fichier: ligne.to_string() });
    }
    Ok(out)
}

/// La DPAE `texte`, telle qu'elle est ecrite, en clair : chaque embauche zone par zone (`dpae::DESSIN`), une rangee par
/// zone remplie, son morceau du fichier suivi des zones a blanc qui la suivent (celles qui ouvrent l'enregistrement
/// precedent la premiere remplie).
pub fn dpae(texte: &str) -> Vec<RangeeEnClair> {
    let enregistrements = crate::dpae::lire_enregistrements(texte);
    // Un fichier qui ne se decoupe pas en enregistrements se montre entier, tel qu'il est ecrit.
    if enregistrements.is_empty() {
        return vec![RangeeEnClair::Valeur { nom: None, dit: texte.trim().to_string(), fichier: texte.to_string() }];
    }
    let plusieurs = enregistrements.len() > 1;
    let mut out = Vec::new();
    for (i, e) in enregistrements.iter().enumerate() {
        if plusieurs {
            out.push(RangeeEnClair::Partie { titre: Some(format!("Embauche {}", i + 1)), fichier: None });
        }
        let mut avant = String::new();
        let mut derniere: Option<usize> = None;
        for z in &crate::dpae::DESSIN {
            let morceau: String = e[z.debut - 1..z.fin].iter().collect();
            let ecrit = morceau.trim();
            match (ecrit.is_empty(), derniere) {
                (true, Some(d)) => {
                    if let RangeeEnClair::Valeur { fichier, .. } = &mut out[d] {
                        fichier.push_str(&morceau);
                    }
                }
                (true, None) => avant.push_str(&morceau),
                (false, _) => {
                    let dit = match (z.sens.and_then(|s| s(ecrit)), z.forme) {
                        (Some(libelle), _) => libelle.to_string(),
                        (None, Some(forme)) => forme.dire(ecrit),
                        (None, None) => ecrit.to_string(),
                    };
                    derniere = Some(out.len());
                    out.push(RangeeEnClair::Valeur { nom: Some(z.libelle.to_string()), dit, fichier: std::mem::take(&mut avant) + &morceau });
                }
            }
        }
    }
    out
}
