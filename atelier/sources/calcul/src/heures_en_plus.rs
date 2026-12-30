//! CE QUE LES HEURES EN PLUS D'UNE PAIE FONT APRES SES COTISATIONS : la reduction des cotisations salariales, la deduction
//! patronale, et l'exoneration d'impot.

use alloc::format;
use alloc::vec::Vec;
use droit::forme_bareme::{IdDeCotisation, CSG_CRDS_ND, CSG_DED, MUTUELLE, VIEIL_DEPLAF, VIEIL_PLAF};
use droit::avis::Avis;
use droit::{detail, dit};
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, NonNul, Taux, SorteDHeures};
use socle::texte::euros;

use crate::apprenti::parts_exonerees;
use crate::assiettes::Assiettes;
use crate::cotisation::{BaseDeCotisation, LigneCotisation};
use crate::entrees::{Entrees, HeuresEnPlus};

/// Les lignes du bulletin qui portent la reduction salariale et la deduction patronale.
pub const REDUCTION: IdDeCotisation = IdDeCotisation::du_moteur("reduction_heures_en_plus");
pub const DEDUCTION: IdDeCotisation = IdDeCotisation::du_moteur("deduction_heures_supplementaires");

/// Ce que les heures en plus d'une paie font apres ses cotisations.
pub struct Suites {
    pub lignes: Vec<LigneCotisation>,
    pub reduction: Montant,
    pub deduction: Montant,
    pub remuneration: Montant,
    pub heures: Heures,
    pub exonere: Montant,
    pub avis: Vec<Avis>,
}

/// Ce que l'exoneration d'un apprenti, sur `exonere` de sa paie, retire deja a sa vieillesse de base.
fn de_base_exoneree(lignes: &[LigneCotisation], exonere: Montant) -> R<Montant> {
    Ok(parts_exonerees(lignes, exonere)?.into_iter().filter(|(id, _)| *id == VIEIL_PLAF || *id == VIEIL_DEPLAF).map(|(_, m)| m).sum())
}

/// LES SUITES DES HEURES EN PLUS `h` de la paie `e`, de ses assiettes `a` et de ses cotisations `lignes` (la reduction
/// generale comprise), `tot_pat` ses cotisations patronales.
/// - LA REDUCTION DE COTISATIONS SALARIALES (L241-17, II ; D241-21 ; BOSS § 350-370) : la remuneration des heures,
///   majorations comprises, fois le taux moyen des cotisations salariales d'assurance vieillesse (la famille RETRAITE du
///   bulletin : vieillesse, Agirc-Arrco, CET ; pas l'Apec) sur le brut, dans la limite de 11,31 % ; imputee sur la
///   vieillesse salariale de base (L241-3) et dans sa limite (L241-17, II ; BOSS § 450-480). Un apprenti (`Entrees::apprenti`), que
///   son contrat exonere deja sous un plafond, n'en a que pour la part de ces heures qui le depasse (BOSS, exoneration
///   contrat d'apprentissage, § 140), et sa CSG de meme.
/// - LA DEDUCTION PATRONALE (L241-18 et L241-18-1 ; D241-24) : par heure supplementaire (pas complementaire, BOSS § 570),
///   1,50 EUR sous vingt salaries, 0,50 EUR a partir de vingt (l'effectif de L130-1), dans la limite des cotisations
///   patronales du salarie.
/// - L'EXONERATION D'IMPOT (CGI 81 quater) : le montant net des heures sort de la remuneration nette fiscale et se declare
///   a part (fiche net-entreprises 2066, S21.G00.58.003 = 01). La limite annuelle de 7 500 EUR se compte sur ce net,
///   dans l'annee civile, chez l'employeur (`HeuresEnPlus::deja`) : le cas d'exemple 1c de la fiche 2066
///   (`atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche2066-heures-supplementaires-exonerees-20251021.txt`)
///   ecrit « le plafond annuel d'exoneration de 8 037 euros brut est atteint » et « 100 euros brut (soit 93.32 euros
///   net) » : les 7 500 EUR de l'article 81 quater sont un net. Le net est la remuneration des heures moins la CSG
///   deductible qui la frappe (l'exemple 1a de la fiche : 400 EUR, 373,28 EUR, soit 400 moins 6,8 % de 98,25 %) ;
///   et moins ce que ses autres cotisations salariales « au titre des heures concernées » (la meme fiche) laissent apres la reduction.
pub(crate) fn apres_les_cotisations(e: &Entrees, h: &HeuresEnPlus, lignes: &[LigneCotisation], a: &Assiettes, tot_pat: Montant) -> R<Suites> {
    let (bar, remuneration, supplementaires, heures) = (e.bareme, h.remuneration, h.supplementaires, h.heures);
    let apprenti = e.apprenti.as_ref().map(|a| &a.exoneration);
    let sal = |f: &dyn Fn(&LigneCotisation) -> bool| lignes.iter().filter(|l| f(l)).fold(Montant::ZERO, |a, l| a + l.montant_sal);
    let mut avis = Vec::new();

    // La reduction salariale.
    let vieillesse = sal(&|l| l.famille == droit::forme_bareme::FAMILLE_RETRAITE);
    // Le brut n'est pas nul : une paie aux heures en plus en a un (`engagement::heures_en_plus::de_la_paie`).
    let entier = NonNul::de(a.brut).ok_or_else(|| socle::refus!("le brut d'une paie aux heures en plus est nul"))?;
    let moyen = vieillesse.par(entier).en_taux();
    let taux = moyen.min(droit::heures_en_plus::taux_maximum_de_reduction()?).a_deux_decimales();
    let de_base = sal(&|l| l.est(&VIEIL_PLAF) || l.est(&VIEIL_DEPLAF));
    let (cotisee, de_base) = match apprenti {
        Some(e) => (e.heures_en_plus_au_dela(remuneration, entier).au_centime(), de_base - de_base_exoneree(lignes, e.exonere(a.brut))?),
        None => (remuneration, de_base),
    };
    let reduction = cotisee.fois_taux(taux).au_centime().min(de_base).max(Montant::ZERO);
    let genre = if supplementaires.est_nul() { "complémentaires" } else { "supplémentaires" };
    let mut out = Vec::new();
    let de_la_reduction = LigneCotisation {
        id: REDUCTION,
        famille: droit::forme_bareme::FAMILLE_ALLEGEMENTS,
        libelle: format!("Réduction de cotisations salariales sur heures {}", genre),
        base: BaseDeCotisation::Montant(cotisee),
        taux_pat: None,
        montant_pat: Montant::ZERO,
        taux_sal: Some(socle::grandeurs::courte(taux)),
        montant_sal: -reduction,
        masquer_base_et_taux: false,
    };
    if !cotisee.est_nul() {
        out.push(de_la_reduction);
    }

    // La deduction patronale, des heures supplementaires seules.
    let mut deduction = Montant::ZERO;
    if !supplementaires.est_nul() {
        let par_heure = droit::heures_en_plus::deduction_par_heure(h.au_moins_vingt)?;
        deduction = (par_heure * supplementaires).au_centime().min(tot_pat.max(Montant::ZERO));
        if !deduction.est_nul() {
            out.push(LigneCotisation {
                id: DEDUCTION,
                famille: droit::forme_bareme::FAMILLE_ALLEGEMENTS,
                libelle: "Déduction patronale sur heures supplémentaires".into(),
                // Sa base compte des heures : la liste des bases en heures le dit (`cotisation::BASES_EN_HEURES`).
                base: BaseDeCotisation::Heures(supplementaires.en_heures()),
                taux_pat: None,
                montant_pat: -deduction,
                taux_sal: None,
                montant_sal: Montant::ZERO,
                masquer_base_et_taux: true,
            });
        }
    }

    // L'exoneration d'impot : le net des heures.
    // La CSG deductible que la paie retient (une paie sans CSG n'en deduit rien) ; sa ligne porte son taux. Les heures y
    // entrent au taux moyen que l'abattement laisse au brut (`Pile::assiette_csg`).
    let taux_csg = lignes
        .iter()
        .filter(|l| l.est(&CSG_DED))
        .take(1)
        .map(|l| l.taux_sal.ok_or_else(|| socle::refus!("la ligne de CSG déductible n'a pas de taux salarial")))
        .sum::<R<Taux>>()?;
    let assiette_csg = match apprenti {
        Some(e) if !e.csg_due(a.brut) => Montant::ZERO,
        Some(_) => bar.assiette_csg(a.brut_csg, a.abattue).par(entier) * remuneration,
        None => match NonNul::de(a.brut_csg) {
            Some(s_abat) => bar.assiette_csg(a.brut_csg, a.abattue).par(s_abat) * remuneration,
            None => remuneration,
        },
    };
    let csg_deductible = assiette_csg.fois_taux(taux_csg).au_centime();
    let autres = sal(&|l| !(l.est(&CSG_DED) || l.est(&CSG_CRDS_ND) || l.est(&MUTUELLE)));
    let leurs_cotisations = (autres.par(entier) * remuneration).au_centime();
    let net = (remuneration - csg_deductible - (leurs_cotisations - reduction).max(Montant::ZERO)).max(Montant::ZERO);
    let deja = h.deja;
    let (limite, texte) = droit::heures_en_plus::limite_de_l_exoneration()?;
    let reste = (limite - deja).max(Montant::ZERO);
    let exonere = net.min(reste);
    if exonere < net {
        avis.push(
            Avis::avertir(dit!("Heures en plus : {} imposables, la limite de l'année est atteinte.", euros(net - exonere)), &texte)
                .en_detail(detail!("{} au plus par an sans impôt ; {} avant ce mois, {} ce mois.", euros(limite), euros(deja), euros(exonere))),
        );
    }
    Ok(Suites { lignes: out, reduction, deduction, remuneration, heures, exonere, avis })
}
