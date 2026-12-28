//! LA CSG ET LA CRDS DE L'INDEMNITE D'ACTIVITE PARTIELLE (`droit::forme_bareme::ActivitePartielle`, ses taux et leurs
//! textes) : un revenu de remplacement (C. trav. L5122-4, `atelier/reference/sources/code-du-travail/xml/L5122-4.xml`),
//! hors du brut soumis, qui a son assiette et ses deux lignes au bulletin.

use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::forme_bareme::{IdDeCotisation, CSG_CRDS_ND_REMPLACEMENT, CSG_DED_REMPLACEMENT, FAMILLE_CSG};
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};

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

/// LA CSG ET LA CRDS DE L'INDEMNITE de la paie `e`, de `brut` soumis et `salariales` cotisations du salarie ; `None` : elle
/// n'en verse pas, ou son salarie, domicilie hors de France, ne les doit pas (CSS L136-1).
///
/// LE SALAIRE MINIMUM : la contribution « ne peut avoir pour effet de porter [...] le montant cumulé de la rémunération
/// d'activité et de l'allocation [...] perçu, en deçà du montant du salaire minimum de croissance » (CSS L136-1-2, II, 4°,
/// `atelier/reference/sources/code-de-la-securite-sociale/xml/L136-1-2.xml`). INFERENCES : ce montant est le Smic brut du
/// mois, sans prorata (l'Urssaf, CTP 616 : « ne soit pas inférieur au SMIC brut »,
/// `atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`) ; ce qui reste du se partage entre
/// la part deductible et l'autre comme leurs taux, aucun texte depose ne disant laquelle cede la premiere.
pub(crate) fn csg_du_remplacement(e: &Entrees, brut: Montant, salariales: Montant) -> R<Option<DuRemplacement>> {
    let indemnite: Montant = e.remuneration.iter().filter(|l| l.revenu_de_remplacement).map(|l| l.montant).sum();
    if indemnite.est_nul() || !e.salarie.domicile.assujetti_a_la_csg() {
        return Ok(None);
    }
    let regle = e.bareme.activite_partielle.as_ref().ok_or_else(|| socle::fichiers::absent("activite_partielle"))?;
    let assiette = (indemnite * e.bareme.abattement_csg.reste()).au_centime();
    let non_deductible = regle.csg.non_deductible + regle.csg.crds;
    let due_deductible = assiette.fois_taux(regle.csg.deductible).au_centime();
    let due_non_deductible = assiette.fois_taux(non_deductible).au_centime();
    let due = due_deductible + due_non_deductible;
    let au_plus = (brut - salariales + indemnite - droit::contrat_d_apprentissage::smic_mensuel(e.smic)?).max(Montant::ZERO);
    let retenue = due.min(au_plus);
    let ecretee = retenue < due;
    let de_la_non_deductible = if ecretee { retenue.prorata(non_deductible, regle.csg.deductible + non_deductible).au_centime() } else { due_non_deductible };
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
            ligne(CSG_DED_REMPLACEMENT, "CSG déductible de l'activité partielle", regle.csg.deductible, retenue - de_la_non_deductible),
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
