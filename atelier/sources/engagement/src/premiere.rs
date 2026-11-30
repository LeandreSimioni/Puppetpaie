//! LA PREMIERE REPRESENTATION PREVUE D'UN SPECTACLE (`premiere_representation` de sa fiche, `champs-base.json` cite le
//! texte qui la demande au contrat) : elle se dit pour un engagement qui ne fait que repeter un spectacle que la
//! compagnie n'a pas encore joue (`se_dit_pour`). La carte de cet engagement la montre (`routes::mois`), son contrat
//! l'imprime (`documents::avenant`). Ce qu'une ligne fait du spectacle, sa rubrique le dit
//! (`droit::catalogue::Rubrique::travail_du_spectacle`).

use std::path::Path;

use droit::catalogue::TravailDuSpectacle;
use droit::contexte::IdSpectacle;
use socle::date::Jour;
use socle::echec::R;

use crate::ligne::DateDeLigne;
use crate::LignePaie;

/// Ce que le travail de la ligne `l` fait du spectacle, sa rubrique lue au jour `jour` ; `None` : elle ne paie pas de
/// travail.
fn travail(racine: &Path, l: &LignePaie, jour: &Jour) -> R<Option<TravailDuSpectacle>> {
    Ok(droit::catalogue::rubrique(racine, l.rubrique(), jour)?.travail_du_spectacle())
}

/// LA PREMIERE SE DIT-ELLE POUR L'ENGAGEMENT du spectacle `spectacle` qui commence le `debut` et paie les lignes
/// `lignes` ? Oui quand tout le travail que ses lignes paient repete le spectacle (une repetition au moins, aucune ligne
/// qui le joue), et que le spectacle n'a ete joue, avant `debut`, dans aucun engagement actif de la compagnie
/// (`joue_avant`). La rubrique d'une ligne se lit a son premier jour, sinon au `debut`.
pub fn se_dit_pour(racine: &Path, spectacle: &IdSpectacle, lignes: &[LignePaie], debut: Jour) -> R<bool> {
    let mut repete = false;
    for l in lignes {
        let jour = match l.premier_jour() {
            Some(j) => j,
            None => debut,
        };
        match travail(racine, l, &jour)? {
            Some(TravailDuSpectacle::Joue) => return Ok(false),
            Some(TravailDuSpectacle::Repetition) => repete = true,
            None => {}
        }
    }
    Ok(repete && !joue_avant(racine, spectacle, debut)?)
}

/// LE SPECTACLE `spectacle` A-T-IL ETE JOUE AVANT LE `jour` : un engagement actif de la compagnie qui le nomme (sa carte
/// ecrite, brouillon compris) a une ligne qui le joue (`TravailDuSpectacle::Joue`) un jour d'avant, de ses jours du mois
/// ou de son planning. Une paie importee d'un ancien logiciel n'a pas de ligne datee sur sa carte (son bulletin en garde
/// les lignes, sans leurs jours) : elle ne dit pas qu'il a ete joue.
fn joue_avant(racine: &Path, spectacle: &IdSpectacle, jour: Jour) -> R<bool> {
    for o in crate::stock::objets(racine)?.iter().filter(|o| !o.est_non_actif()) {
        let carte = o.carte();
        if carte.spectacle.as_ref() != Some(spectacle) {
            continue;
        }
        for l in carte.lignes() {
            let Some(premier) = l.dates().iter().chain(l.planning()).map(DateDeLigne::jour).filter(|j| *j < jour).min() else { continue };
            if travail(racine, l, &premier)? == Some(TravailDuSpectacle::Joue) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
