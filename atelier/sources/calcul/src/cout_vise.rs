use droit::grammaire::arrondis::CentimeDuCoutVise;
use socle::grandeurs::Montant;

use crate::cotisation::LigneCotisation;

/// LE TOTAL TOMBE PILE : les centimes qui manquent ou qui depassent se posent un a un, chacun la ou il ecarte le moins.
/// Rend ce qui est pose. Ce que les arrondis des lignes n'expliquent pas n'est pas un centime, et rien ne se pose.
pub fn poser_les_centimes(lu: &CentimeDuCoutVise, lignes: &mut [LigneCotisation], manque: Montant) -> Montant {
    let des_arrondis: Montant = lignes.iter().map(|_| Montant::UN_CENTIME).sum();
    if manque.abs() > des_arrondis {
        return Montant::ZERO;
    }
    let un = if manque < Montant::ZERO { -Montant::UN_CENTIME } else { Montant::UN_CENTIME };
    let mut pose = Montant::ZERO;
    // Une part de centime ne se pose pas.
    while (manque - pose).abs() >= Montant::UN_CENTIME {
        let ecart = |l: &LigneCotisation| Some((l.montant_pat + un - l.base.montant()?.fois_taux(l.taux_pat?)).abs());
        let prenante = lignes
            .iter_mut()
            .filter(|l| lu.sur().iter().any(|id| l.est(id)) && l.montant_pat + un > Montant::ZERO)
            .filter_map(|l| Some((ecart(l)?, l)))
            .min_by_key(|(ecart, _)| *ecart);
        let Some((_, l)) = prenante else { break };
        l.montant_pat += un;
        pose += un;
    }
    pose
}
