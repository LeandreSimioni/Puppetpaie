//! CE QUE LES HEURES EN PLUS D'UNE PAIE FONT APRES SES COTISATIONS : la reduction des cotisations salariales, la deduction
//! patronale, et l'exoneration d'impot.

use alloc::format;
use alloc::vec::Vec;
use droit::forme_bareme::{IdDeCotisation, CSG_DED, VIEIL_DEPLAF, VIEIL_PLAF};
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
    /// L'assiette de la CSG de ce qui est exonere.
    pub csg_exoneree: Montant,
    pub avis: Vec<Avis>,
}

fn de_base_exoneree(lignes: &[LigneCotisation], exonere: Montant) -> R<Montant> {
    Ok(parts_exonerees(lignes, exonere)?.into_iter().filter(|(id, _)| *id == VIEIL_PLAF || *id == VIEIL_DEPLAF).map(|(_, m)| m).sum())
}

pub(crate) fn apres_les_cotisations(e: &Entrees, h: &HeuresEnPlus, lignes: &[LigneCotisation], a: &Assiettes, tot_pat: Montant) -> R<Suites> {
    let (remuneration, supplementaires, heures) = (h.remuneration, h.supplementaires, h.heures);
    let apprenti = e.apprenti.as_ref().map(|a| &a.exoneration);
    let sal = |f: &dyn Fn(&LigneCotisation) -> bool| lignes.iter().filter(|l| f(l)).fold(Montant::ZERO, |a, l| a + l.montant_sal);
    let mut avis = Vec::new();

    // La reduction salariale.
    let vieillesse = sal(&|l| l.famille == droit::forme_bareme::FAMILLE_RETRAITE);
    // Le brut n'est pas nul : une paie aux heures en plus en a un (`engagement::heures_en_plus::de_la_paie`).
    let entier = NonNul::de(a.brut.montant()).ok_or_else(|| socle::refus!("le brut d'une paie aux heures en plus est nul"))?;
    let moyen = vieillesse.par(entier).en_taux();
    let taux = moyen.min(droit::heures_en_plus::taux_maximum_de_reduction()?).a_deux_decimales();
    let de_base = sal(&|l| l.est(&VIEIL_PLAF) || l.est(&VIEIL_DEPLAF));
    let (cotisee, de_base) = match apprenti {
        Some(e) => (e.heures_en_plus_au_dela(remuneration, entier).au_centime(), de_base - de_base_exoneree(lignes, e.exonere(a.brut.montant()))?),
        None => (remuneration, de_base),
    };
    let reduction = droit::regles::cotisation(cotisee, taux)?.min(de_base).max(Montant::ZERO);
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

    let taux_csg = lignes
        .iter()
        .filter(|l| l.est(&CSG_DED))
        .take(1)
        .map(|l| l.taux_sal.ok_or_else(|| socle::refus!("la ligne de CSG déductible n'a pas de taux salarial")))
        .sum::<R<Taux>>()?;
    let calculs = droit::grammaire::calculs()?;
    let abattue = a.qui_s_abat - calculs.abattement_de_la_csg.de_la_part(a.abattue);
    let assiette_csg = match apprenti {
        Some(e) if !e.csg_due(a.brut) => Montant::ZERO,
        Some(_) => abattue.par(entier) * remuneration,
        None => match NonNul::de(a.qui_s_abat) {
            Some(s_abat) => abattue.par(s_abat) * remuneration,
            None => remuneration,
        },
    };
    let csg_deductible = droit::regles::cotisation(assiette_csg, taux_csg)?;
    let loi = &calculs.mesures.heures_en_plus;
    let net = loi.net_exonere.de(remuneration, csg_deductible).max(Montant::ZERO);
    let deja = h.deja;
    let (limite, texte) = droit::heures_en_plus::limite_de_l_exoneration()?;
    let reste = (limite - deja).max(Montant::ZERO);
    let exonere = net.min(reste);
    let csg_exoneree = match NonNul::de(net) {
        Some(entier) => loi.csg_des_heures_exonerees.assiette(assiette_csg, exonere, entier),
        None => Montant::ZERO,
    };
    if exonere < net {
        avis.push(
            Avis::avertir(dit!("Heures en plus : {} imposables, la limite de l'année est atteinte.", euros(net - exonere)), &texte)
                .en_detail(detail!("{} au plus par an sans impôt ; {} avant ce mois, {} ce mois.", euros(limite), euros(deja), euros(exonere))),
        );
    }
    Ok(Suites { lignes: out, reduction, deduction, remuneration, heures, exonere, csg_exoneree, avis })
}
