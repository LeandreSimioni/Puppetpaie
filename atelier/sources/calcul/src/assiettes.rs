//! LES ASSIETTES D'UNE PAIE : la CSG, les Conges Spectacles, la retraite d'un intermittent sur l'annee, et ce que la limite de
//! la prevoyance y reintegre. Chacune se calcule une fois, sur la paie entiere, et s'arrondit une fois.

use droit::assiette::Assiette;
use droit::plafond::{AnneeAnterieure, AssiettesPlafonnees, Regularisees};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant};

use crate::deduction::{remuneration_de_la_retraite, Abattue};
use crate::entrees::Entrees;
use crate::plafonds::plafonnees;

/// LE BRUT D'UNE PAIE (7.4), et ce que la CSG et les Conges Spectacles en prennent.
pub(crate) struct Assiettes {
    /// Le brut soumis de la paie.
    pub brut: Montant,
    /// Celui que l'abattement de la CSG compte.
    pub brut_csg: Montant,
    pub csg: Montant,
    /// La part du brut que l'abattement de la CSG a abattue, telle qu'elle s'est appliquee.
    pub abattue: Montant,
    pub brut_cs: Montant,
}

impl Assiettes {
    /// Celles de la paie `e`, dont l'abattement de la CSG abat `abattue`, et l'employeur verse `contributions` aux garanties
    /// collectives.
    pub fn de(e: &Entrees, brut: Montant, brut_csg: Montant, abattue: Montant, contributions: Montant) -> Assiettes {
        let (csg, abattue) = assiette_de_la_csg(e, brut, brut_csg, abattue, contributions);
        Assiettes { brut, brut_csg, csg, abattue, brut_cs: assiette_des_conges(e) }
    }
}

/// L'ASSIETTE DE LA CSG, et la part du brut qu'elle abat. Elle abat la part du brut sous quatre plafonds, le plafond de la vieillesse, regularisee sur
/// l'annee comme lui (CSS L. 136-2, I ; BOSS, assiette generale, § 290 : `regularisees.abattue_csg`, `Pile::assiette_csg`), et
/// compte les contributions de l'employeur aux garanties collectives (CSS L136-1-1, I, « toutes les sommes [...] dues [...] a
/// l'occasion d'un travail », dont le III, 2°, n'exclut pas ces contributions : `atelier/reference/sources/suspension-non-remuneree/
/// legi-extrait-code-de-la-securite-sociale-20261015.md`), un mois sans salaire ou elles restent dues compris. Sous deduction
/// forfaitaire specifique, les frais reintegres (7.5 bis) n'y entrent pas : ce qui les reintegre est la deduction (arrete du
/// 4 septembre 2025, art. 9, I, al. 4), et elle « ne s'applique pas au calcul de la CSG et de la CRDS » (Urssaf,
/// `atelier/reference/sources/urssaf-frais-professionnels/urssaf-frais-professionnels-20261030.txt`). Une paie sans ligne
/// soumise n'en a pas, et la suivante de l'annee rattrape l'abattement qu'elle n'applique pas.
fn assiette_de_la_csg(e: &Entrees, brut: Montant, brut_csg: Montant, abattue: Montant, contributions: Montant) -> (Montant, Montant) {
    let aucune = (Montant::ZERO, Montant::ZERO);
    if e.soumises().next().is_none() {
        return aucune;
    }
    let sans_abattement = match &e.apprenti {
        Some(a) if a.exoneration.csg_due(brut) => Montant::ZERO,
        Some(_) => return aucune,
        None => brut - brut_csg,
    };
    ((e.bareme.assiette_csg(brut_csg, abattue) + sans_abattement + contributions).au_centime(), abattue)
}

/// L'ASSIETTE DES CONGES SPECTACLES : les rubriques que le catalogue y met, d'un contrat que l'employeur declare a la caisse,
/// et d'aucun autre (un CDI, un contrat de douze mois ou plus : `caisse_conges::affilie`), dans la limite du plafond
/// journalier que l'accord de la convention ecrit pour l'emploi, quand la compagnie dit qu'il la lie
/// (`clauses::plafond_conges_spectacles` ; C. trav. D. 7121-37), multiplie par les jours travailles de la paie ; et LE SALAIRE
/// QU'UN ARRET A FAIT PERDRE (C. trav. D. 7121-44), que ce plafond ne retire pas : il borne ce qui paie les jours travailles.
fn assiette_des_conges(e: &Entrees) -> Montant {
    if !e.caisse_des_conges {
        return Montant::ZERO;
    }
    let paye: Montant = e.soumises().map(|l| l.aux_conges_spectacles).sum();
    let retenu = match e.plafond_des_conges {
        Some(p) => paye.min((e.jours * p).au_centime()),
        None => paye,
    };
    retenu + e.perdu_aux_conges.iter().copied().sum::<Montant>()
}

/// Ce que la limite de la prevoyance change a une paie (7.5 quater).
pub(crate) struct Reintegree {
    /// Les contributions de l'employeur aux garanties collectives, au centime.
    pub contribue: Montant,
    /// Ce qui en depasse la limite, soumis aux cotisations sans etre verse.
    pub montant: Montant,
    /// La base de calcul des cotisations de securite sociale, sans la deduction forfaitaire specifique : le brut, et ce
    /// qui s'y reintegre de la prevoyance.
    pub cotise: Montant,
    /// Les assiettes plafonnees, sur cette base.
    pub plafonnees: AssiettesPlafonnees,
}

/// 7.5 quater : la limite d'exclusion de la prevoyance (CSS D. 242-1 ; BOSS, protection sociale complementaire,
/// § 170-180, `atelier/reference/sources/boss/boss-protection-sociale-complementaire-20260101.txt` l. 280-285). Les
/// contributions de l'employeur aux garanties collectives (7.3) ne sont exclues de l'assiette des cotisations que dans
/// une limite de l'annee, comptee chez la compagnie, salarie par salarie (`droit::plafond::prevoyance_a_reintegrer`) :
/// la part qui la depasse « doit être intégrée dans l'assiette des cotisations de sécurité sociale et n'est dès lors pas
/// assujettie au forfait social » (§ 110). Elle entre dans la base de calcul des cotisations, jamais dans le brut verse :
/// un montant soumis non verse, comme les frais que la deduction forfaitaire specifique reintegre. L'abattement de la
/// deduction ne le touche pas (`droit::manieres::PrevoyanceReintegree`) ; le BOSS le dit de celui de la CSG : ces
/// contributions « ne peuvent donner lieu à l'application de l'abattement au titre des frais professionnels » (§ 50, l. 66
/// du meme fichier).
/// Le chomage et la retraite complementaire la comptent : leur assiette est celle de la securite sociale (Unedic,
/// reglement general, art. 49 ; circulaire Agirc-Arrco 2018-09-DC, art. 30). La regle est la meme pour toute paie, avec
/// ou sans contribution patronale : la limite monte avec la remuneration de l'annee, et une paie qui la releve rend ce
/// que l'annee avait reintegre de trop (`droit::plafond::prevoyance_a_reintegrer`, § 170 : « Le montant annuel »).
/// Les contributions sont celles de 7.3, au centime, comme chaque paie d'avant les a comptees (`annee::ALaLimite`).
/// Une paie sans contribution ni remuneration ne change ni les contributions de l'annee ni sa limite : elle n'a rien a
/// reintegrer ni a rendre, et ne lit pas l'annee. Toute autre la lit, et refuse si une paie d'avant ne se lit pas, en
/// la nommant (`conges::prevoyance_des_mois_anterieurs`), comme le plafond regularise.
pub(crate) fn reintegrer_la_prevoyance(e: &Entrees, a: &Assiettes, abattue: &mut Option<Abattue>, deja: AssiettesPlafonnees, contributions: Montant) -> R<Reintegree> {
    let (bar, brut) = (e.bareme, a.brut);
    let brut_abattu = abattue.as_ref().map(|a| a.brut);
    let contribue = contributions.au_centime();
    // Sous la deduction forfaitaire specifique, la remuneration soumise est le brut abattu ; sans elle, le brut.
    let remuneration_soumise = match brut_abattu {
        Some(abattu) => abattu,
        None => brut,
    };
    let montant = if contribue.est_nul() && remuneration_soumise.est_nul() {
        Montant::ZERO
    } else {
        let avant = e.prevoyance_d_avant.clone()?;
        droit::plafond::prevoyance_a_reintegrer(&bar.limite_prevoyance, bar.plafond_securite_sociale.annuel(), &avant, contribue, remuneration_soumise)
    };
    let cotise = brut + montant;
    let regle = &droit::regles::regles()?.manieres.prevoyance_reintegree;
    if let Some(x) = abattue {
        x.brut += regle.deduction.fait(|c| match c {
            droit::manieres::AssietteDeLaDeduction::CeQuiEstAcquisAuSalarie => montant,
        });
    }
    // Les tranches se refont sur la base de calcul des cotisations, regularisees comme elle (BOSS, assiette generale,
    // § 1220 ; `droit::plafond::RemunerationsRegularisees`) ; l'abattement de la CSG reste celui du brut (7.4).
    let plafonnees = if montant.est_nul() { deja } else { plafonnees(e, cotise, a.brut_csg) };
    Ok(Reintegree { contribue, montant, cotise, plafonnees })
}

/// L'ASSIETTE `assiette`, la prevoyance reintegree comprise, MAJOREE de `taux` (CSS L. 243-1-3 : 11,5 % ; 10 % pour
/// l'apprentissage) : la majoration porte sur tout ce qui cotise (`manieres::PrevoyanceReintegree`), sur le brut abattu quand
/// la deduction forfaitaire specifique l'abat, la part des frais reintegres comprise (lettre circulaire Acoss 2013-019, annexe
/// 1, R6 ; fiche Audiens « Les Conges Spectacles », 2023 : 334,50 = 300 x 1,115 ;
/// atelier/reference/sources/majoration-caisses-conges/).
pub(crate) fn majoree(assiette: Montant, taux: Coefficient) -> R<Montant> {
    Ok(droit::regles::regles()?.manieres.prevoyance_reintegree.majoration.fait(|c| match c {
        droit::manieres::AssietteDeLaMajoration::TouteEntiere => (assiette * taux).au_centime(),
    }))
}

/// LA RETRAITE COMPLEMENTAIRE SE COMPTE-T-ELLE SUR L'ANNEE sous ce bareme ? Seule cotise sur l'annee la paie dont le bareme
/// pose la ligne `retraite_t1` sur `t1_annuelle` : un cadre intermittent cotise sur ses tranches journalieres
/// (`par_categorie.cadre`, Audiens), et un permanent sur ses tranches du mois ; ni l'un ni l'autre n'a de tranche de
/// l'annee.
pub fn retraite_sur_l_annee(bar: &droit::forme_bareme::Pile) -> bool {
    bar.rubrique(&droit::forme_bareme::RETRAITE_T1).is_some_and(|r| r.base == Some(Assiette::T1Annuelle))
}

/// 7.5 ter : la retraite complementaire d'un intermittent, sur le plafond de l'annee chez la compagnie
/// (`droit::plafond::tranches_sous_le_plafond_annuel` : Audiens, « ce sont les plafonds annuels qui doivent etre
/// retenus » pour un non-cadre ; circulaire Agirc-Arrco 2018-09-DC, annexe A, art. 1, pour tout intermittent), sur la
/// remuneration que la retraite compte (`remuneration_de_la_retraite`). `None` : elle ne se compte pas sur l'annee
/// (`retraite_sur_l_annee`).
pub(crate) fn retraite(e: &Entrees, cotise: Montant, deduction: Option<&Abattue>) -> R<Option<Regularisees>> {
    let Some(avant): Option<&AnneeAnterieure> = e.retraite_d_avant.as_ref() else { return Ok(None) };
    let remuneration = remuneration_de_la_retraite(cotise, deduction.map(|a| a.brut), deduction.map(|a| &a.deduction))?;
    Ok(Some(droit::plafond::tranches_sous_le_plafond_annuel(remuneration, &e.bareme.tranches_du_plafond, avant)))
}
