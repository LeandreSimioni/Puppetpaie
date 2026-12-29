//! La reduction generale degressive unique (CSS L. 241-13, D. 241-7 ; parametres dans la section `reduction_generale`
//! du bareme) : le coefficient d'un brut paye pour des heures, son montant et ses parts Urssaf, chomage et
//! Agirc-Arrco, sa limite sous deduction forfaitaire specifique, et le seuil de SMIC d'une cotisation qui ne s'applique
//! qu'au-dela. Le droit recoit le bareme, le brut et les heures ; l'engagement l'appelle a son calcul.

use serde::Serialize;

use crate::forme_bareme::reduction::{FormuleDeLaReduction, SeuilDeSmic};
use crate::forme_bareme::Pile;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Montant, NonNul, Taux};

/// La reduction generale appliquee : ce que la DSN declare. Elle s'ecrit chaque nombre en texte (`nombre`).
///
/// Réduction générale d'une paie : ce que la loi en fixe est au barème,
/// `droit::forme_bareme::reduction::ReductionDuBareme`, et ses codes en DSN, `droit::forme_bareme::CodesDeLaReductionEnDsn`.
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

/// LA REDUCTION GENERALE d'un contrat (CSS D. 241-7), ou `None` : son salarie n'y a pas droit (la pile n'en declare aucune),
/// ou rien n'est paye. Au plafond de SMIC et au-dela, elle est nulle.
pub fn reduction_generale(pile: &Pile, brut: Montant, heures: Heures, caisse_conges: bool) -> R<Option<ReductionGenerale>> {
    let Some(remuneration) = NonNul::de(brut).filter(|_| pile.declaration_de_la_reduction.is_some() && brut > Montant::ZERO && heures > Heures::ZERO) else { return Ok(None) };
    let rg = &pile.reduction_generale;
    let smic_ref = (heures * pile.smic_de_la_reduction()?).au_centime();
    let plafond = rg.plafond().le_montant(smic_ref);
    let mut coefficient = Coefficient::ZERO;
    if brut < plafond {
        let rapport = plafond.par(remuneration).en_coefficient() - Coefficient::UN;
        coefficient = match &rg.formule {
            FormuleDeLaReduction::ParT(f) => {
                let t = f.t.de(pile.fnal).valeur.nombre();
                let x = t.par(f.calcul.diviseur.nombre()) * rapport;
                socle::grandeurs::decimales_ecrites(rg.arrondi.a.de(t.min(x)), 4)
            }
            FormuleDeLaReduction::ParTdelta(f) => {
                let (crochet, puissance) = (Coefficient::UN.min(f.calcul.fraction.de(rapport)), f.puissance.valeur.nombre());
                // La phrase du refus cite les deux nombres : sa porte.
                let terme = crochet.puissance(puissance).ok_or_else(|| {
                    socle::refus!("la réduction générale ne se calcule pas : {} puissance {}", socle::grandeurs::ecrit::texte::dit(crochet), socle::grandeurs::ecrit::texte::dit(puissance))
                })?;
                f.tmin.valeur.nombre() + f.tdelta.de(pile.fnal).valeur.nombre() * terme
            }
        };
    }
    if caisse_conges && !coefficient.est_nul() {
        coefficient = rg.majoration_des_caisses.fraction.de(coefficient);
    }
    let coefficient = if coefficient.est_nul() { coefficient } else { socle::grandeurs::decimales_ecrites(rg.arrondi.a.de(coefficient), 4) };
    reduction_au_coefficient(pile, coefficient, brut, heures).map(Some)
}

/// La reduction d'un coefficient deja fixe (celui de la regularisation annuelle d'un permanent).
pub fn reduction_au_coefficient(pile: &Pile, coefficient: Coefficient, brut: Montant, heures: Heures) -> R<ReductionGenerale> {
    let smic_ref = (heures * pile.smic_de_la_reduction()?).au_centime();
    repartir_la_reduction(pile, coefficient, (brut * coefficient).au_centime(), smic_ref, heures)
}

/// LE PARTAGE DE LA REDUCTION entre les organismes (D. 241-7, VI ; `ImputationDeLaReduction`) : le chomage et la retraite
/// complementaire prennent le rapport de leurs points au coefficient le plus haut, l'Urssaf le reste.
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
    // Sans la deduction (memes parametres, memes heures, qui ont ouvert la reduction sur l'abattu), seul le
    // brut compte : une paie sans brut (des frais reintegres seuls) n'y a aucune reduction (`reduction_generale` n'en
    // calcule pas sur un brut nul), et 130 % de rien est rien.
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

/// Les revenus d'activite du contrat depassent-ils le seuil de SMIC `seuil` (SMIC horaire de la reduction
/// x heures remunerees) ? Une ligne sans seuil (le fichier n'en pose pas) n'appelle pas cette question : elle vaut
/// toujours. Un seuil sans heures ne se compare pas : il se refuse.
///
/// Ce qui se compare au seuil, ce sont « les revenus d'activité tels qu'ils sont pris en compte pour la détermination de
/// l'assiette des cotisations définie à l'article L. 242-1 » (CSS L. 241-2-1 et L. 241-6-1, versions du 01/01/2025 au
/// 01/01/2026, `atelier/reference/sources/legi-entrepot/`) : la remuneration avant l'abattement (`remuneration` : le
/// brut, et sous deduction forfaitaire specifique les frais qu'elle reintegre), moins la deduction du contrat quand il
/// en a une (`deduction_forfaitaire`, son montant), puisque sous elle « l'assiette des cotisations » est le montant
/// global des remunerations, remboursements de frais compris, abattu de la deduction (arrete du 4 septembre 2025, art. 9,
/// I, `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/`). Ces deux articles ne reprennent pas la limite
/// propre a la reduction generale (L. 241-13, III, al. 4 : la remuneration du coefficient « ne tient compte des
/// déductions au titre de frais professionnels calculées forfaitairement [...] que dans des limites et conditions
/// fixées par arrêté ») : ils n'empruntent a L. 241-13 que le calcul du SMIC (« deuxième alinéa du III »). Le BOSS lit
/// de meme « la rémunération [...] définie à l'article L. 242-1 » sous deduction forfaitaire specifique : « La rémunération
/// à prendre en compte pour la réduction est égale à 1 900 × (1 – 10%) soit 1 710 € » (Allegements generaux, § 190,
/// `atelier/reference/sources/boss/boss-allegements-generaux-20261123.txt`, l. 241-252 ; la version 2026, celle de la
/// reduction generale, la seule que le BOSS serve encore).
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
    Ok(revenus > pile.seuil_de_smic(seuil)?.le_montant((heures * smic).au_centime()))
}
