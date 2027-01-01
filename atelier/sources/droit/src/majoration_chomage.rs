//! LA MAJORATION DE LA CONTRIBUTION CHOMAGE D'UN CDD D'USAGE COURT (`mesures::MajorationDuChomage`).

use socle::date::PeriodeOuverte;
use socle::echec::R;

use crate::natures::Nature;

pub fn due(nat: &Nature, motif_recours: Option<crate::natures::MotifDeRecours>, contrat: &PeriodeOuverte) -> R<bool> {
    let (nature, _, motif) = crate::cpf_cdd::codes_de(nat, motif_recours)?;
    if nature != Some(crate::natures::NatureDuContratDsn::CddDroitPrive) || motif != Some(crate::natures::MotifDeRecours::ContratDUsage) {
        return Ok(false);
    }
    match contrat.fin() {
        Some(fin) => crate::grammaire::calculs()?.mesures.majoration_du_chomage.duree.retient_du_au(&contrat.debut(), &fin),
        None => Ok(false),
    }
}
