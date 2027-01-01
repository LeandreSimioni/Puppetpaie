use droit::assiette::Assiette;
use droit::plafond::{AnneeAnterieure, AssiettesPlafonnees, Regularisees};
use socle::echec::R;
use socle::grandeurs::{AssietteDeLaCsg, Brut, Coefficient, Montant};

use crate::deduction::{remuneration_de_la_retraite, Abattue};
use crate::entrees::Entrees;
use crate::plafonds::plafonnees;

pub(crate) struct Assiettes {
    pub brut: Brut,
    pub qui_s_abat: Montant,
    pub csg: AssietteDeLaCsg,
    pub abattue: Montant,
    pub des_conges: Montant,
}

impl Assiettes {
    pub fn de(e: &Entrees, brut: Brut, qui_s_abat: Montant, abattue: Montant, contributions: Montant) -> R<Assiettes> {
        let (csg, abattue) = assiette_de_la_csg(e, brut, qui_s_abat, abattue, contributions)?;
        Ok(Assiettes { brut, qui_s_abat, csg, abattue, des_conges: assiette_des_conges(e) })
    }
}

fn assiette_de_la_csg(e: &Entrees, brut: Brut, qui_s_abat: Montant, abattue: Montant, contributions: Montant) -> R<(AssietteDeLaCsg, Montant)> {
    let aucune = (AssietteDeLaCsg::ZERO, Montant::ZERO);
    if e.soumises().next().is_none() {
        return Ok(aucune);
    }
    let sans_abattement = match &e.apprenti {
        Some(a) if a.exoneration.csg_due(brut) => Montant::ZERO,
        Some(_) => return Ok(aucune),
        None => brut.montant() - qui_s_abat,
    };
    let abattement = droit::grammaire::calculs()?.abattement_de_la_csg.de_la_part(abattue);
    Ok((AssietteDeLaCsg::dit(qui_s_abat - abattement + sans_abattement + contributions).au_centime(), abattue))
}

fn assiette_des_conges(e: &Entrees) -> Montant {
    if !e.caisse_des_conges.vraie() {
        return Montant::ZERO;
    }
    let paye: Montant = e.soumises().map(|l| l.aux_conges_spectacles).sum();
    let retenu = match e.plafond_des_conges {
        Some(p) => paye.min((e.jours * p).au_centime()),
        None => paye,
    };
    retenu + e.perdu_aux_conges.iter().copied().sum::<Montant>()
}

pub(crate) struct Reintegree {
    pub contribue: Montant,
    pub montant: Montant,
    pub cotise: Montant,
    pub plafonnees: AssiettesPlafonnees,
}

pub(crate) fn reintegrer_la_prevoyance(e: &Entrees, a: &Assiettes, abattue: &mut Option<Abattue>, deja: AssiettesPlafonnees, contributions: Montant) -> R<Reintegree> {
    let (bar, brut) = (e.bareme, a.brut);
    let apres_deduction = abattue.as_ref().map(|a| a.assiette);
    let contribue = contributions.au_centime();
    let remuneration_soumise = match apres_deduction {
        Some(abattu) => abattu,
        None => brut.montant(),
    };
    let montant = if contribue.est_nul() && remuneration_soumise.est_nul() {
        Montant::ZERO
    } else {
        let avant = e.prevoyance_d_avant.clone()?;
        droit::plafond::prevoyance_a_reintegrer(bar.plafond_securite_sociale.annuel(), &avant, contribue, remuneration_soumise)?
    };
    let cotise = brut.montant() + montant;
    if let Some(x) = abattue {
        x.assiette = droit::grammaire::calculs()?.mesures.manieres.deduction_de_la_prevoyance_reintegree.dans(x.assiette, montant);
    }
    let plafonnees = if montant.est_nul() { deja } else { plafonnees(e, cotise, a.qui_s_abat)? };
    Ok(Reintegree { contribue, montant, cotise, plafonnees })
}

pub(crate) fn majoree(assiette: Montant, taux: Coefficient) -> R<Montant> {
    Ok(droit::grammaire::calculs()?.mesures.manieres.majoration_de_la_prevoyance_reintegree.de(assiette, taux))
}

pub fn retraite_sur_l_annee(bar: &droit::forme_bareme::Pile) -> bool {
    bar.rubrique(&droit::forme_bareme::RETRAITE_T1).is_some_and(|r| r.base == Some(Assiette::T1Annuelle))
}

pub(crate) fn retraite(e: &Entrees, cotise: Montant, deduction: Option<&Abattue>) -> R<Option<Regularisees>> {
    let Some(avant): Option<&AnneeAnterieure> = e.retraite_d_avant.as_ref() else { return Ok(None) };
    let remuneration = remuneration_de_la_retraite(cotise, deduction.map(|a| a.assiette), deduction.map(|a| &a.deduction))?;
    droit::plafond::tranches_sous_le_plafond_annuel(remuneration, avant).map(Some)
}
