//! LA PREMIERE REPRESENTATION PREVUE D'UN SPECTACLE (`premiere_representation` de sa fiche, `champs-base.json` cite le
//! texte qui la demande au contrat) : elle se dit pour un engagement qui ne fait que repeter un spectacle que la
//! compagnie n'a pas encore joue (`se_dit_pour`). La carte de cet engagement la montre (`routes::mois`), son contrat
//! l'imprime (`documents::avenant`). Ce qu'une ligne fait du spectacle, sa rubrique le dit par sa place dans la
//! livraison (`droit::catalogue::travail_du_spectacle`) : le repeter, ou le jouer, un cachet de representation (le
//! texte qui le fonde : `representations.cachet.source` de `rubriques-base.json`).

use droit::catalogue::{travail_du_spectacle, Regles, TravailDuSpectacle};
use droit::contexte::IdSpectacle;
use socle::date::Jour;
use socle::echec::R;

use crate::ligne::DateDeLigne;
use crate::stock::{Objet, Saisie};
use crate::LignePaie;

/// LA PREMIERE SE DIT-ELLE POUR L'ENGAGEMENT du spectacle `spectacle` qui commence le `debut` et paie les lignes
/// `lignes` ? Oui quand une de ses lignes repete le spectacle, qu'aucune ne le joue, et que le spectacle n'a ete joue,
/// avant `debut`, dans aucun engagement de la compagnie (`joue_avant`). Les autres lignes (des heures, un frais, une
/// prime) ne disent rien du spectacle. `regles` : celles des rubriques de la compagnie
/// (`droit::contexte::LuDeLaCompagnie::regles`).
pub fn se_dit_pour(racine: &std::path::Path, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>, regles: &droit::catalogue::Regles, spectacle: &IdSpectacle, lignes: &[LignePaie], debut: Jour) -> R<bool> {
    let mut repete = false;
    for l in lignes {
        match travail_du_spectacle(&regles.de(l.rubrique()))? {
            Some(TravailDuSpectacle::Representation) => return Ok(false),
            Some(TravailDuSpectacle::Repetition) => repete = true,
            None => {}
        }
    }
    Ok(repete && !joue_avant(&*crate::stock::Stock::du_dossier(racine, catalogues)?, regles, spectacle, debut)?)
}

/// CE QUE L'ENGAGEMENT `o` A ENGAGE : la saisie de sa validation (celle qu'une modification en cours va remplacer
/// comprise ; une validation qui ne garde pas sa saisie valide celle qui est ecrite). `None` : un brouillon jamais
/// valide, ou un engagement qui n'est plus actif ; il ne dit pas que le spectacle a ete joue.
fn saisie_engagee(o: &Objet) -> Option<&Saisie> {
    if o.est_non_actif() {
        return None;
    }
    let v = o.brut.valide.as_ref().or(o.brut.precedente.as_ref())?;
    Some(match &v.saisie {
        Some(s) => s,
        None => &o.brut.saisie,
    })
}

/// LE SPECTACLE `spectacle` A-T-IL ETE JOUE AVANT LE `jour` : un engagement de la compagnie, tel qu'il est engage
/// (`saisie_engagee`), nomme ce spectacle, et une de ses lignes, de son premier mois ou d'un mois d'apres, paie un cachet
/// de representation (`TravailDuSpectacle::Representation`) un jour d'avant, de ses jours ou de son planning. Une ligne qui
/// ne dit aucun jour ne dit que son mois : elle compte quand ce mois est avant celui du `jour`. Du meme mois, elle ne
/// compte pas : rien ne dit si la representation qu'elle paie vient avant le `jour` ou apres, et rien ne se devine ; la
/// premiere prevue reste alors a dire, ce qui ne prive le contrat d'aucune mention (le compter joue l'en priverait sur une
/// supposition). Une paie importee d'un ancien logiciel n'a pas de ligne sur sa carte (son
/// bulletin en garde les lignes, sans leurs jours) : elle ne dit pas qu'il a ete joue. Le spectacle se lit sur la carte
/// du premier mois, pas dans les avenants.
fn joue_avant(stock: &crate::stock::Stock, regles: &Regles, spectacle: &IdSpectacle, jour: Jour) -> R<bool> {
    // Un engagement s'ecrit au fichier du mois ou il commence : ceux des fichiers d'apres le `jour` n'ont rien joue avant.
    stock.les_fichiers_se_lisent_jusqu_a(socle::mois::Mois::du_jour(&jour))?;
    for o in stock.objets_des_fichiers_lus().iter() {
        let Some(s) = saisie_engagee(o) else { continue };
        if s.carte.spectacle.as_ref() != Some(spectacle) {
            continue;
        }
        let cartes = std::iter::once((o.fichier, &s.carte)).chain(s.faits.iter().map(|(m, c)| (*m, c)));
        for (mois, carte) in cartes {
            for l in carte.lignes() {
                if travail_du_spectacle(&regles.de(l.rubrique()))? != Some(TravailDuSpectacle::Representation) {
                    continue;
                }
                let mut jours = l.dates().iter().chain(l.planning()).map(DateDeLigne::jour).peekable();
                let avant = match jours.peek() {
                    Some(_) => jours.any(|j| j < jour),
                    None => mois < jour.mois_civil(),
                };
                if avant {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}
