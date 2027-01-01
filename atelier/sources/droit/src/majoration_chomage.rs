//! LA MAJORATION DE LA CONTRIBUTION CHOMAGE D'UN CDD D'USAGE COURT (`Calculs::due_pour_le_contrat`).

use socle::conditions::MajorationChomage;
use socle::date::PeriodeOuverte;
use socle::echec::R;

use crate::mots::{NomDeCotisation, NomDeDefinition};
use crate::natures::Nature;

const ASSURANCE_CHOMAGE: NomDeCotisation = NomDeCotisation::du_moteur("assurance_chomage");
const MAJORATION_DES_CDDU: NomDeDefinition = NomDeDefinition::du_moteur("majoration_des_cddu");

pub fn due(nat: &Nature, motif_recours: Option<crate::natures::MotifDeRecours>, contrat: &PeriodeOuverte) -> R<MajorationChomage> {
    let (nature, _, motif) = crate::cpf_cdd::codes_de(nat, motif_recours)?;
    match motif {
        Some(motif) if nature == Some(crate::natures::NatureDuContratDsn::CddDroitPrive) => Ok(MajorationChomage::si(crate::grammaire::calculs()?.due_pour_le_contrat(&ASSURANCE_CHOMAGE, &MAJORATION_DES_CDDU, motif, contrat)?)),
        _ => Ok(MajorationChomage::si(false)),
    }
}
