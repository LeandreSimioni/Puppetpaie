//! La reduction generale degressive unique (CSS L. 241-13, D. 241-7 ; parametres dans la section `reduction_generale`
//! du bareme) : le coefficient d'un brut paye pour des heures, son montant et ses parts Urssaf, chomage et
//! Agirc-Arrco, sa limite sous deduction forfaitaire specifique, et le seuil de SMIC d'une cotisation qui ne s'applique
//! qu'au-dela. Le droit recoit le bareme, le brut et les heures ; l'engagement l'appelle a son calcul.

use serde::Serialize;

use crate::forme_bareme::reduction::{FormuleDeLaReduction, SeuilDeSmic};
use crate::forme_bareme::Pile;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Montant, NonNul, Taux};

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReductionGenerale {
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub coefficient: Coefficient,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub smic_reference: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub heures: Heures,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub urssaf: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub chomage: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub agirc_arrco: Montant,
}

pub fn reduction_generale(pile: &Pile, brut: Montant, heures: Heures, caisse_conges: bool) -> R<Option<ReductionGenerale>> {
    let Some(remuneration) = NonNul::de(brut).filter(|_| pile.declaration_de_la_reduction.is_some() && brut > Montant::ZERO && heures > Heures::ZERO) else { return Ok(None) };
    let rg = &pile.reduction_generale;
    let smic_ref = (heures * pile.smic_de_la_reduction()?).au_centime();
    let plafond = rg.plafond().le_montant(smic_ref);
    let arrondi = &crate::grammaire::calculs()?.arrondis.reduction_generale;
    let mut coefficient = Coefficient::ZERO;
    if brut < plafond {
        let rapport = plafond.par(remuneration).en_coefficient() - Coefficient::UN;
        coefficient = match &rg.formule {
            FormuleDeLaReduction::ParT(f) => {
                let t = f.t.de(pile.fnal).valeur.nombre();
                let x = t.par(f.calcul.diviseur.nombre()) * rapport;
                arrondi.en_toutes_decimales(t.min(x))
            }
            FormuleDeLaReduction::ParTdelta(f) => {
                let (crochet, puissance) = (Coefficient::UN.min(f.calcul.fraction.de(rapport)), f.puissance.valeur.nombre());
                let terme = crochet.puissance(puissance).ok_or_else(|| {
                    socle::refus!("la réduction générale ne se calcule pas : {} puissance {}", socle::grandeurs::ecrit::texte::dit(crochet), socle::grandeurs::ecrit::texte::dit(puissance))
                })?;
                let valeurs = f.valeurs.de(pile.fnal);
                valeurs.tmin + valeurs.tdelta * terme
            }
        };
    }
    if caisse_conges && !coefficient.est_nul() {
        coefficient = rg.majoration_des_caisses.fraction.de(coefficient);
    }
    let coefficient = if coefficient.est_nul() { coefficient } else { arrondi.en_toutes_decimales(coefficient) };
    reduction_au_coefficient(pile, coefficient, brut, heures).map(Some)
}

/// La reduction d'un coefficient deja fixe (celui de la regularisation annuelle d'un permanent).
pub fn reduction_au_coefficient(pile: &Pile, coefficient: Coefficient, brut: Montant, heures: Heures) -> R<ReductionGenerale> {
    let smic_ref = (heures * pile.smic_de_la_reduction()?).au_centime();
    let produit = &crate::grammaire::calculs()?.mesures.manieres.reduction_d_un_mois_coupe;
    repartir_la_reduction(pile, coefficient, produit.de(brut, coefficient), smic_ref, heures)
}

fn repartir_la_reduction(pile: &Pile, coefficient: Coefficient, montant: Montant, smic_ref: Montant, heures: Heures) -> R<ReductionGenerale> {
    let rg = &pile.reduction_generale;
    let par_point = NonNul::de(rg.coefficient_maximal(pile.fnal).en_taux()).map(|tous| montant.par(tous)).ok_or_else(|| socle::fichiers::absent("le coefficient le plus haut de la réduction générale"))?;
    let chomage = (par_point * rg.imputation.chomage.taux()).au_centime();
    let agirc = (par_point * rg.imputation.agirc_arrco.points.taux()).au_centime();
    Ok(ReductionGenerale {
        coefficient, montant, smic_reference: smic_ref, heures,
        urssaf: montant - chomage - agirc, chomage, agirc_arrco: agirc,
    })
}

/// La reduction generale d'une paie sous deduction forfaitaire specifique. CSS L. 241-13, III : elle << ne tient compte
/// des deductions au titre de frais professionnels calculees forfaitairement en pourcentage de cette remuneration que
/// dans des limites et conditions fixees par arrete >> ; arrete du 4 decembre 2019, art. 1er (redaction de l'arrete du
/// 4 septembre 2025, art. 11 ; `atelier/reference/sources/dfs/arrete-2019-reduction-generale/`) : << Le montant de la
/// reduction generale [...] calcule pour les remunerations apres application de l'abattement forfaitaire [...] ne peut
/// exceder, pour ces remunerations, 130 % du montant la reduction calcule sans application du meme abattement. >> Le
/// BOSS, Allegements generaux (`atelier/reference/sources/boss/boss-allegements-generaux-20261123.txt`), dit les deux
/// remunerations :
/// - avec la deduction, `abattu` : le brut et les frais qu'elle reintegre, abattus (§ 190, l. 241-252 : « la
///   rémunération intègre les sommes versées au titre du remboursement de frais professionnels » ; « 1 900 × (1 – 10%)
///   soit 1 710 € », 100 € de frais compris) ;
/// - sans elle, `brut` : le brut seul, les frais restant alors hors de l'assiette (§ 350, l. 523-560 : 2 200 € de brut
///   et 200 € de frais, puis 2 200 € et 100 € de frais, donnent le meme montant « si cette déduction n'avait pas été
///   prise en compte », 537,53 €, celui des 2 200 € seuls).
/// La reduction se calcule sur `abattu`, dans la limite (`limite`, lue au bareme :
/// `deduction_forfaitaire.limite_reduction_generale`) de celle de `brut` (§ 350 : « plafonné à 130 % du montant qui
/// aurait été calculé si cette déduction n'avait pas été prise en compte »).
pub fn reduction_generale_sous_dfs(
    pile: &Pile, limite: Taux, brut: Montant, abattu: Montant, heures: Heures, caisse_conges: bool,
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
    pile: &Pile, remuneration: Montant, deduction_forfaitaire: Option<Montant>, heures: Heures, seuil: SeuilDeSmic,
) -> R<bool> {
    let smic = pile.smic_de_la_reduction()?;
    if heures <= Heures::ZERO {
        return Err(socle::refus!("Un seuil de SMIC se compare à des heures rémunérées : la paie n'en porte aucune."));
    }
    let revenus = match deduction_forfaitaire {
        Some(d) => remuneration - d,
        None => remuneration,
    };
    Ok(revenus > (heures * smic).au_centime() * pile.seuil_de_smic(seuil)?)
}
