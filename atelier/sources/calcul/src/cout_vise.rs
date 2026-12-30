//! LE COUT EMPLOYEUR QUI TOMBE PILE (`droit::decisions::CoutVise`) : chaque ligne s'arrondit au centime, et la somme des lignes
//! peut manquer d'un centime le cout que la compagnie vise. Ce centime se place sur une cotisation de la compagnie, jamais sur
//! la retraite : celle dont le montant exact en est le plus pres.

use alloc::vec::Vec;

use droit::forme_bareme::{IdDeCotisation, ALLOCATIONS_FAMILIALES, CHOMAGE};
use socle::grandeurs::Montant;

use crate::cotisation::LigneCotisation;

/// LES COTISATIONS QUI PRENNENT UN CENTIME : la compagnie les paie, et la DSN les verse sur la somme des assiettes
/// de tous ses salaries, jamais sur le montant d'un bulletin. La retraite et les Conges Spectacles declarent celui de chacun.
const PRENNENT_LE_CENTIME: [IdDeCotisation; 2] = [ALLOCATIONS_FAMILIALES, CHOMAGE];

/// Pose sur les `lignes` d'une paie les centimes qui manquent a son cout (`manque`, negatif quand il depasse), un au plus par
/// cotisation. Rend ce qui est pose : tout, ou rien quand l'ecart n'est pas un arrondi (la carte ne vaut plus ce cout).
pub fn poser_les_centimes(lignes: &mut [LigneCotisation], manque: Montant) -> Montant {
    let un = match manque < Montant::ZERO {
        true => -Montant::UN_CENTIME,
        false => Montant::UN_CENTIME,
    };
    // De combien chaque ligne s'ecarterait de son montant exact, un centime pose.
    let mut places: Vec<(Montant, usize)> = Vec::new();
    for (i, l) in lignes.iter().enumerate().filter(|(_, l)| PRENNENT_LE_CENTIME.iter().any(|id| l.est(id))) {
        if let (Some(base), Some(taux)) = (l.base.montant(), l.taux_pat) {
            if l.montant_pat > Montant::UN_CENTIME {
                places.push(((l.montant_pat + un - base.fois_taux(taux)).abs(), i));
            }
        }
    }
    places.sort();
    let mut choisies = Vec::new();
    let mut reste = manque;
    for (_, i) in places {
        if reste.est_nul() {
            break;
        }
        choisies.push(i);
        reste -= un;
    }
    if !reste.est_nul() {
        return Montant::ZERO;
    }
    for i in choisies {
        lignes[i].montant_pat += un;
    }
    manque
}
