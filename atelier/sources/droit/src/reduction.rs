//! La reduction generale d'une paie : son coefficient, son montant, ses trois parts, et sa limite sous deduction forfaitaire.

use socle::conditions::CaisseDesConges;
use socle::grandeurs::SorteDHeures as _;
use serde::Serialize;

use crate::forme_bareme::reduction::SeuilDeSmic;
use crate::forme_bareme::Pile;
use crate::grammaire::reduction_generale::RecouvrementDuChomage;
use socle::echec::R;
use socle::grandeurs::{Coefficient, HeuresRemunerees, Montant, NonNul, Smic, Taux};

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReductionGenerale {
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub coefficient: Coefficient,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub smic_reference: Smic,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub heures: HeuresRemunerees,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub urssaf: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub chomage: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub agirc_arrco: Montant,
}

pub fn reduction_generale(pile: &Pile, brut: Montant, heures: HeuresRemunerees, caisse_conges: CaisseDesConges) -> R<Option<ReductionGenerale>> {
    let Some(remuneration) = NonNul::de(brut).filter(|_| pile.declaration_de_la_reduction.is_some() && brut > Montant::ZERO && heures > HeuresRemunerees::ZERO) else { return Ok(None) };
    let rg = &pile.reduction_generale;
    let smic_ref = (heures.en_heures() * pile.smic_de_la_reduction()?).au_centime();
    let arrondi = &crate::grammaire::calculs()?.arrondis.reduction_generale;
    let coefficient = rg.coefficient(pile.fnal, smic_ref, remuneration, caisse_conges)?;
    let coefficient = if coefficient.est_nul() { coefficient } else { arrondi.en_toutes_decimales(coefficient) };
    reduction_au_coefficient(pile, coefficient, brut, heures).map(Some)
}

/// La reduction d'un coefficient deja fixe (celui de la regularisation annuelle d'un permanent).
pub fn reduction_au_coefficient(pile: &Pile, coefficient: Coefficient, brut: Montant, heures: HeuresRemunerees) -> R<ReductionGenerale> {
    let smic_ref = (heures.en_heures() * pile.smic_de_la_reduction()?).au_centime();
    let produit = &crate::grammaire::calculs()?.mesures.manieres.reduction_d_un_mois_coupe;
    repartir_la_reduction(pile, coefficient, produit.de(brut, coefficient), smic_ref, heures)
}

fn repartir_la_reduction(pile: &Pile, coefficient: Coefficient, montant: Montant, smic_ref: Smic, heures: HeuresRemunerees) -> R<ReductionGenerale> {
    let dsn = pile.dsn_de_la_reduction()?;
    let recouvre = match dsn.cle_total_chomage == dsn.cle_total_urssaf {
        true => RecouvrementDuChomage::ParLUrssaf,
        false => RecouvrementDuChomage::ParFranceTravail,
    };
    let [urssaf, chomage, agirc_arrco] = pile.reduction_generale.parts(pile.fnal, montant, recouvre)?;
    Ok(ReductionGenerale { coefficient, montant, smic_reference: smic_ref, heures, urssaf, chomage, agirc_arrco })
}

/// Celle d'une paie sous deduction forfaitaire specifique : sur `abattu`, dans la limite de celle de `brut`.
pub fn reduction_generale_sous_dfs(
    pile: &Pile, limite: Taux, brut: Montant, abattu: Montant, heures: HeuresRemunerees, caisse_conges: CaisseDesConges,
) -> R<Option<ReductionGenerale>> {
    let Some(apres) = reduction_generale(pile, abattu, heures, caisse_conges)? else { return Ok(None) };
    let sans = match reduction_generale(pile, brut, heures, caisse_conges)? {
        Some(sans) => sans.montant,
        None if brut <= Montant::ZERO => Montant::ZERO,
        None => return Err(socle::echec::refus(socle::du_logiciel!("La réduction générale s'ouvre sur le brut abattu mais pas sur le brut."))),
    };
    let limite = sans.fois_taux(limite).au_centime();
    if apres.montant <= limite {
        return Ok(Some(apres));
    }
    Ok(Some(repartir_la_reduction(pile, apres.coefficient, limite, apres.smic_reference, apres.heures)?))
}

pub fn au_dela_du_seuil(
    pile: &Pile, remuneration: Montant, deduction_forfaitaire: Option<Montant>, heures: HeuresRemunerees, seuil: SeuilDeSmic,
) -> R<bool> {
    let smic = pile.smic_de_la_reduction()?;
    if heures <= HeuresRemunerees::ZERO {
        return Err(socle::refus!("Un seuil de SMIC se compare à des heures rémunérées : la paie n'en porte aucune."));
    }
    let revenus = match deduction_forfaitaire {
        Some(d) => remuneration - d,
        None => remuneration,
    };
    Ok(revenus > (heures.en_heures() * smic).au_centime().montant() * pile.seuil_de_smic(seuil)?)
}
