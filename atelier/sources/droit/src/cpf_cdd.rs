//! La contribution CPF-CDD (code du travail L. 6331-6) : un contrat l'ouvre-t-il ? La meme regle pour le bulletin, le
//! nominatif (cotisation 129), le bordereau (CTP 987) et le bloc S21.G00.44 (013/014). Le droit la juge sur ce que la
//! DSN ecrit d'un contrat : nature (40.007), dispositif (40.008), motif de recours (40.021).

use socle::echec::R;

use crate::natures::{DispositifDePolitiquePublique, MotifDeRecours, Nature, NatureDeContrat, NatureDuContratDsn};

/// Le contrat de nature `nature` ouvre-t-il la contribution CPF-CDD ? Il se juge sur ce que la DSN en ecrit
/// (`codes_de` : le code de la nature, son dispositif, le motif de recours de la nature, sinon celui de l'engagement).
/// C'est la ou le calcul lit le motif de recours saisi : un CDD sans motif refuse (le motif dit s'il est saisonnier), un
/// motif que la nature n'a pas aussi (`Nature::motif_recours_refuse`). `qui` nomme le contrat dans un refus
/// (`engagement::numeros::le_contrat`) ; `ou` dit ou le motif se dit (`juger`).
pub fn ouvre_cpf_cdd(nature: NatureDeContrat, motif_recours: Option<MotifDeRecours>, qui: &str, ou: OuSeDitLeMotif) -> R<bool> {
    match juger(nature, motif_recours, qui, ou)? {
        Jugement::Ouvre => Ok(true),
        Jugement::NOuvrePas => Ok(false),
        Jugement::MotifADire(refus) => Err(refus),
    }
}

/// CE QUE LE DROIT DIT D'UN CONTRAT POUR LA CPF-CDD (`juger`) : il l'ouvre, il ne l'ouvre pas, ou il ne se juge pas
/// faute du motif d'un CDD, une case que la compagnie n'a pas dite (le refus qui la nomme). Ce qui juge plusieurs
/// contrats (le bloc S21.G00.44 de l'annee) n'a pas besoin de ce motif quand un autre contrat ouvre deja la contribution ;
/// tout autre refus (un defaut, une panne) remonte de `juger`.
///
/// Jugement d'un contrat pour la contribution CPF-CDD : il l'ouvre, il ne l'ouvre pas, ou le motif du CDD reste à dire,
/// une case que la compagnie n'a pas dite et qui ne bloque le bloc S21.G00.44 que si aucun autre contrat de l'année
/// n'ouvre la contribution ; un défaut ou une panne remonte, `cpf_cdd::juger` ; le bulletin, le nominatif et le
/// bordereau lisent `ouvre_cpf_cdd`, qui refuse le motif à dire.
#[derive(Debug)]
pub enum Jugement {
    Ouvre,
    NOuvrePas,
    MotifADire(socle::echec::Echec),
}

/// OU SE DIT LE MOTIF D'UN CDD, tel que le refus qui le demande le nomme : sur la carte d'un engagement d'ici, ou, d'un
/// contrat repris d'un ancien logiciel (qui n'a pas de carte), dans la ligne de sa nature de l'ecran de l'import
/// (la route `importation-nature`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OuSeDitLeMotif {
    SurLaCarte,
    DansLaReprise,
}

impl OuSeDitLeMotif {
    /// Ou se dit le motif, tel que la personne le voit.
    pub fn dit(self) -> &'static str {
        match self {
            OuSeDitLeMotif::SurLaCarte => "sur la carte de l'engagement",
            OuSeDitLeMotif::DansLaReprise => "Configuration › Reprendre l'historique",
        }
    }
}

/// Le contrat de nature `nature` ouvre-t-il la contribution CPF-CDD (`ouvre_cpf_cdd`), le motif qui manque a part
/// (`Jugement::MotifADire`, dont le refus dit ou le motif se dit : `ou`) ?
pub fn juger(nature: NatureDeContrat, motif_recours: Option<MotifDeRecours>, qui: &str, ou: OuSeDitLeMotif) -> R<Jugement> {
    let cle = nature;
    let nat = nature.proprietes()?;
    if let Some(refus) = nat.motif_recours_fixe().is_none().then(|| motif_recours.and_then(|m| nat.motif_recours_refuse(m, qui))).flatten() {
        return Err(socle::echec::refus(refus));
    }
    let (nature, dispositif, motif) = codes_de(&nat, motif_recours)?;
    let Some(nature) = nature else {
        return Err(socle::refus!(socle::du_logiciel!("La nature de {} ne dit pas son code (S21.G00.40.007)."), qui));
    };
    // « titulaires d'un contrat à durée déterminée » : la nature 02 (CDD de droit prive) seule.
    if nature != NatureDuContratDsn::CddDroitPrive {
        return Ok(Jugement::NOuvrePas);
    }
    match motif {
        // L. 6331-55 : la participation unique des employeurs d'intermittents du spectacle, « par dérogation [...] à
        // l'article L. 6331-6 ». INFERENCE : le CDD d'usage (05) d'une compagnie est celui d'un intermittent.
        Some(MotifDeRecours::ContratDUsage) => return Ok(Jugement::NOuvrePas),
        // L. 6331-6 : « ceux visant les salariés occupant un emploi à caractère saisonnier défini au 3° de l'article
        // L. 1242-2 ». Le contrat vendanges (04) est un emploi saisonnier (INFERENCE).
        Some(MotifDeRecours::Saisonnier | MotifDeRecours::Vendanges) => return Ok(Jugement::NOuvrePas),
        // D. 6331-72, 2° : « Des contrats d'apprentissage »
        // (`atelier/reference/sources/apprentissage-et-stages/legi-apprentissage-et-professionnalisation-20261222.txt`).
        Some(MotifDeRecours::Apprentissage) => return Ok(Jugement::NOuvrePas),
        // D. 6331-72, 3° : « Des contrats de professionnalisation ».
        Some(_) if cle == NatureDeContrat::Professionnalisation => return Ok(Jugement::NOuvrePas),
        None => {
            return Ok(Jugement::MotifADire(socle::refus!(
                "Dites pourquoi ce CDD est conclu (« Motif du CDD », {}) : {} n'en dit pas le motif.\n\
Le motif dit si le contrat ouvre la contribution CPF-CDD (code du travail, L. 6331-6 : pas un CDD saisonnier) ; la DSN \
le déclare (S21.G00.40.021).",
                ou.dit(),
                qui
            )))
        }
        _ => {}
    }
    // D. 6331-72 : contrats d'accompagnement dans l'emploi, d'apprentissage, de professionnalisation, et ceux de
    // L. 6321-9 -- tous portent un dispositif de politique publique (40.008), et le moteur n'en ecrit aucun.
    if let Some(dispositif) = dispositif.filter(|d| *d != DispositifDePolitiquePublique::NonConcerne) {
        return Err(socle::refus!(
            "Un CDD sous le dispositif de politique publique {1} (S21.G00.40.008), {0}. D. 6331-72 du code du travail en \
exclut certains de la contribution CPF-CDD (contrats d'accompagnement dans l'emploi, d'apprentissage, de \
professionnalisation, ceux de L. 6321-9) : le moteur ne sait pas lequel c'est, et ne declare pas le bloc \
S21.G00.44 sur une supposition.",
            qui, dispositif
        ));
    }
    Ok(Jugement::Ouvre)
}

/// Ce que la DSN ecrit d'un contrat de nature `nat` : nature, dispositif, motif (celui de la nature, sinon celui de
/// l'engagement).
/// Un code que la nature ni l'engagement ne disent est `None`.
pub fn codes_de(nat: &Nature, motif_recours: Option<MotifDeRecours>) -> R<(Option<NatureDuContratDsn>, Option<DispositifDePolitiquePublique>, Option<MotifDeRecours>)> {
    Ok((nat.nature_dsn()?, nat.dispositif()?, nat.motif_recours_fixe().or(motif_recours)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_cpf_cdd_suit_la_nature_et_le_motif() {
        assert!(!ouvre_cpf_cdd(NatureDeContrat::Cdi, None, "x", OuSeDitLeMotif::SurLaCarte).unwrap(), "un CDI");
        assert!(!ouvre_cpf_cdd(NatureDeContrat::CdduSpectacle, None, "x", OuSeDitLeMotif::SurLaCarte).unwrap(), "un CDD d'usage : L. 6331-55");
        assert!(!ouvre_cpf_cdd(NatureDeContrat::Cdd, Some(MotifDeRecours::Saisonnier), "x", OuSeDitLeMotif::SurLaCarte).unwrap(), "un saisonnier : L. 6331-6");
        assert!(!ouvre_cpf_cdd(NatureDeContrat::Apprentissage, None, "x", OuSeDitLeMotif::SurLaCarte).unwrap(), "un apprenti : D. 6331-72, 2°");
        assert!(!ouvre_cpf_cdd(NatureDeContrat::Professionnalisation, None, "x", OuSeDitLeMotif::SurLaCarte).unwrap(), "en professionnalisation : D. 6331-72, 3°");
        assert!(ouvre_cpf_cdd(NatureDeContrat::Cdd, Some(MotifDeRecours::Accroissement), "x", OuSeDitLeMotif::SurLaCarte).unwrap(), "un accroissement d'activite");
        assert!(ouvre_cpf_cdd(NatureDeContrat::Cdd, None, "x", OuSeDitLeMotif::SurLaCarte).is_err(), "sans motif, on ne sait pas");
    }
}
