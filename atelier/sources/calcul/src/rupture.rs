//! LA CONTRIBUTION DE L'EMPLOYEUR SUR L'INDEMNITE D'UNE RUPTURE CONVENTIONNELLE OU D'UNE MISE A LA RETRAITE
//! (`droit::forme_bareme::ContributionDeRupture`, son taux et ses textes), hors du brut soumis.

use droit::forme_bareme::{CONTRIBUTION_DE_RUPTURE, FAMILLE_DE_L_EMPLOYEUR};
use socle::echec::R;
use socle::grandeurs::Montant;

use crate::cotisation::{BaseDeCotisation, LigneCotisation};
use crate::entrees::Entrees;

/// LA CONTRIBUTION de la paie `e` et son assiette, « leur part exclue de l'assiette des cotisations » (CSS L137-12) ;
/// `None` : la paie n'en verse pas.
pub(crate) fn contribution(e: &Entrees) -> R<Option<(LigneCotisation, Montant)>> {
    let assiette: Montant = e.remuneration.iter().filter(|l| l.contribution_de_rupture).map(|l| l.montant).sum();
    if assiette.est_nul() {
        return Ok(None);
    }
    let taux = e.bareme.contribution_de_rupture.as_ref().ok_or_else(|| socle::fichiers::absent("contribution_de_rupture"))?.taux_pat;
    let ligne = LigneCotisation {
        id: CONTRIBUTION_DE_RUPTURE,
        famille: FAMILLE_DE_L_EMPLOYEUR,
        libelle: "Contribution sur l'indemnité de rupture".into(),
        base: BaseDeCotisation::Montant(assiette),
        taux_pat: Some(taux),
        montant_pat: assiette.fois_taux(taux).au_centime(),
        taux_sal: None,
        montant_sal: Montant::ZERO,
        masquer_base_et_taux: false,
    };
    Ok(Some((ligne, assiette)))
}
