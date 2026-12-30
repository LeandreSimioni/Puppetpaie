use alloc::vec::Vec;

use droit::forme_bareme::{IdDeCotisation, ALLOCATIONS_FAMILIALES, CHOMAGE};
use socle::grandeurs::Montant;

use crate::cotisation::LigneCotisation;

const PRENNENT_LE_CENTIME: [IdDeCotisation; 2] = [ALLOCATIONS_FAMILIALES, CHOMAGE];

pub fn poser_les_centimes(lignes: &mut [LigneCotisation], manque: Montant) -> Montant {
    let un = match manque < Montant::ZERO {
        true => -Montant::UN_CENTIME,
        false => Montant::UN_CENTIME,
    };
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
