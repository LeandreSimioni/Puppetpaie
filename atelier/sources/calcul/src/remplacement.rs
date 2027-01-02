//! LA CSG ET LA CRDS DE L'INDEMNITE D'ACTIVITE PARTIELLE, hors du brut soumis : son assiette et ses deux lignes au bulletin.

use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::forme_bareme::{IdDeCotisation, CSG_CRDS_ND_REMPLACEMENT, CSG_DED_REMPLACEMENT, FAMILLE_CSG};
use socle::echec::R;
use socle::grandeurs::{Brut, CotisationsDuSalarie, Montant, NonNul, Taux};

use crate::cotisation::{BaseDeCotisation, LigneCotisation};
use crate::entrees::Entrees;

/// Ce que l'indemnite ajoute a la paie.
pub(crate) struct DuRemplacement {
    pub lignes: Vec<LigneCotisation>,
    /// L'indemnite abattue, entiere (CTP 060).
    pub assiette: Montant,
    /// Ce que le salaire minimum retire de la CSG et de la CRDS dues (CTP 616).
    pub ecretement: Montant,
}

pub(crate) fn csg_du_remplacement(e: &Entrees, brut: Brut, salariales: CotisationsDuSalarie) -> R<Option<DuRemplacement>> {
    let indemnite: Montant = e.remuneration.iter().filter(|l| l.revenu_de_remplacement.vraie()).map(|l| l.montant).sum();
    if indemnite.est_nul() || !e.salarie.domicile.assujetti_a_la_csg() {
        return Ok(None);
    }
    let csg = e.retenues_du_remplacement.as_ref().ok_or_else(|| socle::fichiers::absent("la CSG de l'activité partielle"))?;
    let assiette = (indemnite - droit::grammaire::calculs()?.abattement_de_la_csg.de_la_part(indemnite)).au_centime();
    let non_deductible = csg.non_deductible();
    let due_deductible = droit::regles::cotisation(assiette, csg.csg_deductible)?;
    let due_non_deductible = droit::regles::cotisation(assiette, non_deductible)?;
    let due = due_deductible + due_non_deductible;
    let au_plus = (brut.montant() - salariales.montant() + indemnite - droit::contrat_d_apprentissage::smic_mensuel(e.smic)?.montant()).max(Montant::ZERO);
    let retenue = due.min(au_plus);
    let ecretee = retenue < due;
    let de_la_non_deductible = match NonNul::de(csg.csg_deductible + non_deductible).filter(|_| ecretee) {
        Some(les_deux) => (retenue.par(les_deux) * non_deductible).au_centime(),
        None => due_non_deductible,
    };
    let ligne = |id: IdDeCotisation, libelle: &str, taux: Taux, montant: Montant| LigneCotisation {
        id,
        famille: FAMILLE_CSG,
        libelle: libelle.into(),
        base: BaseDeCotisation::Montant(assiette),
        taux_pat: None,
        montant_pat: Montant::ZERO,
        taux_sal: Some(taux),
        montant_sal: montant,
        // Une ligne reduite n'est plus sa base fois son taux.
        masquer_base_et_taux: ecretee,
    };
    Ok(Some(DuRemplacement {
        lignes: [
            ligne(CSG_DED_REMPLACEMENT, "CSG déductible de l'activité partielle", csg.csg_deductible, retenue - de_la_non_deductible),
            ligne(CSG_CRDS_ND_REMPLACEMENT, "CSG/CRDS non déductible de l'activité partielle", non_deductible, de_la_non_deductible),
        ]
        .into_iter()
        .filter(|l| !l.montant_sal.est_nul())
        .collect(),
        assiette,
        ecretement: due - retenue,
    }))
}

/// Les assiettes que l'indemnite donne a la paie.
pub(crate) fn assiettes(d: &DuRemplacement) -> impl Iterator<Item = (Assiette, Montant)> {
    [(Assiette::CsgRemplacement, d.assiette), (Assiette::CsgRemplacementEcretee, d.ecretement)].into_iter().filter(|(_, m)| !m.est_nul())
}
