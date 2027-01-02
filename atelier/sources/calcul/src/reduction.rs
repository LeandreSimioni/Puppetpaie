//! LA REDUCTION GENERALE D'UNE PAIE (7.9), et le SMIC d'un mois ou une absence retire du salaire.

use socle::conditions::CaisseDesConges;
use socle::grandeurs::SorteDHeures as _;
use droit::assiette::Assiette;
use droit::reduction::{reduction_generale, reduction_generale_sous_dfs, ReductionGenerale};
use socle::echec::R;
use socle::grandeurs::{Brut, CotisationsDeLEmployeur, Heures, HeuresRemunerees, Montant, NonNul, Par, Smic};

use crate::bases::Bases;
use crate::cotisation::{BaseDeCotisation, LigneCotisation};
use crate::cotisations::Cotisations;
use crate::entrees::{Entrees, Remuneration};

/// Le SMIC de la reduction generale d'un mois ou une absence retire du salaire.
pub struct SmicDUneAbsence {
    /// La remuneration percue hors elements non affectes par l'absence (S21.G00.51.011 = 028).
    pub percue: Montant,
    /// La remuneration habituelle du mois complet hors ces elements (S21.G00.51.011 = 029).
    pub habituelle: Montant,
    /// Les heures dont le SMIC horaire fait le SMIC du mois, quand le bareme dit le SMIC horaire de la reduction.
    pub heures: Option<HeuresRemunerees>,
}

/// CSS D. 241-7, IV, dernier alinea (`atelier/reference/sources/code-de-la-securite-sociale/xml-versions/D241-7-20260615.xml`) : quand le
/// contrat est suspendu sans paiement de la remuneration ou avec un paiement partiel, « la fraction du montant du salaire
/// minimum a retenir pour le mois ou a lieu l'absence est corrigee selon le rapport entre les revenus d'activite [...] dus
/// et ceux qui auraient ete dus si le salarie avait ete present tout le mois, hors elements de remuneration qui ne sont pas
/// affectes par l'absence », l'affectation s'entendant « d'une proratisation strictement proportionnelle au temps
/// d'absence » ; un paiement integral garde le SMIC entier (alinea precedent). La fiche net-entreprises 2681
/// (`atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche2681-reduction-generale-absence-
/// proratisation-smic-types-028-029-20260609.txt`, exemples « Prime d'anciennete et maladie » et « garantie sur le net »)
/// met au numerateur le salaire, l'absence, le maintien et les IJSS brutes deduites, hors IJSS subrogees non soumises, et
/// au denominateur le salaire du mois complet ; « SMIC = 1766.92 x 1 104.27 / 1 820.04 ».
///
/// Dans ce calcul, une absence ne proratise que le salaire de base : les lignes `retabli` (l'absence, le maintien, les IJSS
/// brutes) se calculent sur lui (`maintien`, `imprevus`). Le numerateur est donc le salaire de base et ces lignes, le
/// denominateur le salaire de base. Le SMIC du mois du salaire de base (`smic_horaire` x ses heures, au centime) prend le
/// rapport, comme la fiche l'ecrit ; les autres heures payees (en plus du mois) restent entieres. `heures` est ce SMIC
/// rapporte au SMIC horaire : la reduction le retrouve (`droit::reduction`). Sans ligne `retabli` non nulle : aucun rapport.
pub fn smic_d_une_absence(lb: &[Remuneration], smic_horaire: Par<Smic, Heures>) -> R<Option<SmicDUneAbsence>> {
    let rien: Montant = socle::grandeurs::nulle();
    let montants = |f: &dyn Fn(&Remuneration) -> bool| lb.iter().filter(|l| f(l)).fold(rien, |a, l| a + l.montant);
    let heures = |f: &dyn Fn(&Remuneration) -> bool| lb.iter().filter(|l| f(l)).fold(Heures::ZERO, |a, l| a + l.heures_annexes);
    if !lb.iter().any(|l| l.retabli.vraie() && !l.montant.est_nul()) {
        return Ok(None);
    }
    let habituelle = montants(&|l| l.salaire_de_base.vraie());
    let Some(entiere) = NonNul::de(habituelle).filter(|_| habituelle > rien) else { return Ok(None) };
    let percue = rien.max(habituelle + montants(&|l| l.retabli.vraie() && l.soumis.vraie()));
    let smic_du_salaire = (heures(&|l| l.salaire_de_base.vraie()) * smic_horaire).au_centime();
    let autres = heures(&|l| !l.salaire_de_base.vraie() && !l.retabli.vraie());
    let corrige = droit::grammaire::calculs()?.mesures.proratas.smic_d_un_mois_d_absence.prorata;
    let heures = smic_horaire.combien_font(corrige.de(smic_du_salaire, percue, entiere)).map(|h| HeuresRemunerees::dites(Heures::ZERO.max(h + autres)));
    Ok(Some(SmicDUneAbsence { percue, habituelle, heures }))
}

/// La ligne du bulletin qui porte la reduction generale `rg` d'un brut `brut`.
pub fn ligne_de_reduction(rg: &ReductionGenerale, brut: Brut) -> LigneCotisation {
    LigneCotisation {
        id: droit::forme_bareme::REDUCTION_GENERALE,
        famille: droit::forme_bareme::FAMILLE_ALLEGEMENTS,
        libelle: "Réduction générale dégressive unique".into(),
        base: BaseDeCotisation::Montant(brut.montant()),
        taux_pat: None,
        montant_pat: -rg.montant,
        taux_sal: None,
        montant_sal: Montant::ZERO,
        masquer_base_et_taux: true,
    }
}

/// 7.9 : LA REDUCTION GENERALE de la paie `e`, apres ses cotisations, sa ligne posee a leur suite ; et les heures de son
/// SMIC de reference, qu'elle en donne une ou non (`Chiffres::heures_de_la_reduction`).
pub(crate) fn reduire(e: &Entrees, bases: &mut Bases, c: &mut Cotisations, brut: Brut, cotise: Montant, apres_deduction: Option<Montant>) -> R<(Option<ReductionGenerale>, HeuresRemunerees)> {
    let bar = e.bareme;
    let caisse_conges = CaisseDesConges::si(bases[&Assiette::BrutCs] > Montant::ZERO);
    // Sous DFS, la reduction se calcule sur le brut abattu, dans une limite de celle du brut seul, sans
    // les frais reintegres (`reduction_generale_sous_dfs`).
    let absence = smic_d_une_absence(e.remuneration, bar.smic_de_la_reduction()?)?;
    let heures_rg = match absence.as_ref().and_then(|a| a.heures) {
        Some(h) => h,
        None => HeuresRemunerees::dites(e.heures().en_heures()),
    };
    if let Some(a) = &absence {
        bases.insert(Assiette::RemunerationPercueHorsEna, a.percue);
        bases.insert(Assiette::RemunerationHabituelleHorsEna, a.habituelle);
    }
    let rg = match apres_deduction {
        Some(abattu) => {
            let limite = droit::grammaire::calculs()?.mesures.deduction_des_professions.limite_de_la_reduction;
            reduction_generale_sous_dfs(bar, limite, cotise, abattu, heures_rg, caisse_conges)?
        }
        // La remuneration de la reduction est « la rémunération annuelle soumise à cotisations de sécurité sociale au sens
        // de l'article L. 242-1 » (BOSS, allegements generaux, § 610, `atelier/reference/sources/boss/boss-allegements-
        // generaux-20261123.txt` l. 956) : la prevoyance reintegree comprise (7.5 quater).
        None => reduction_generale(bar, cotise, heures_rg, caisse_conges)?,
    };
    // Le SMIC se calcule sur les heures exactes du rapport ; le bulletin les dit au centieme.
    let rg = rg.map(|mut r| {
        if absence.as_ref().is_some_and(|a| a.heures.is_some()) {
            r.heures = r.heures.a_deux_decimales();
        }
        r
    });
    if let Some(rg) = rg.as_ref().filter(|rg| !rg.montant.est_nul()) {
        c.lignes.push(ligne_de_reduction(rg, brut));
        c.patronales -= CotisationsDeLEmployeur::dit(rg.montant);
    }
    Ok((rg, heures_rg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use socle::conditions::*;

    fn ligne(montant: &str, heures: &str, salaire_de_base: bool, retabli: bool, soumis: bool) -> Remuneration {
        Remuneration {
            montant: lue(montant),
            heures_annexes: lue(heures),
            au_cachet: false,
            soumis: Soumis::si(soumis),
            imposable: Imposable::si(soumis),
            aux_conges_spectacles: Montant::ZERO,
            salaire_de_base: AuSalaireDeBase::si(salaire_de_base),
            retabli: Retabli::si(retabli),
            prime_declaree: false,
            en_nature: EnNature::si(false),
            revenu_hors_du_brut: false,
            revenu_de_remplacement: RevenuDeRemplacement::si(false),
            gratification: false,
            ij_subrogees: None,
            csg_sans_abattement: CsgSansAbattement::si(false),
            contribution_de_rupture: ContributionDeRupture::si(false),
        }
    }

    /// La grandeur que l'exemple de la fiche ecrit.
    fn lue<G: socle::grandeurs::Grandeur>(t: &str) -> G {
        socle::grandeurs::lu::en_texte(t).unwrap()
    }

    /// CSS D. 241-7, IV, dernier alinea, et la fiche net-entreprises 2681 (`atelier/reference/sources/
    /// net-entreprises-base-connaissances/net-entreprises-fiche2681-reduction-generale-absence-proratisation-smic-types-028-029-
    /// 20260609.txt`), premier exemple : un salaire de 2 000 EUR, une absence qui en retire la moitie, une prime annuelle
    /// non affectee par l'absence ; « 028 » 1 000, « 029 » 2 000, « Smic = 1766.92 x 1000 /2000 = 883.46 » (SMIC horaire
    /// 11,65). Une IJSS subrogee, non soumise, n'entre pas au rapport ; un maintien integral garde le SMIC entier.
    #[test]
    fn le_smic_d_un_mois_d_absence_suit_le_rapport_des_remunerations() {
        let smic = lue::<Par<Smic, Heures>>("11.65");
        // 35 x 52 / 12 heures, comme la fiche compte le SMIC du mois (1 766,92).
        let mois = ligne("2000", "151.6667", true, false, true);
        let prime = ligne("3833.33", "0", false, false, true);
        let absence = ligne("-1000", "-75.83", false, true, true);
        let a = smic_d_une_absence(&[mois.clone(), absence.clone(), prime], smic).unwrap().unwrap();
        assert_eq!((a.percue, a.habituelle), (lue("1000"), lue("2000")));
        assert_eq!((a.heures.unwrap().en_heures() * smic).montant().au_centime(), lue("883.46"));
        let subrogee = ligne("300", "0", false, false, false);
        assert_eq!(smic_d_une_absence(&[mois.clone(), absence.clone(), subrogee], smic).unwrap().unwrap().percue, lue("1000"));
        let maintien = ligne("1000", "0", false, true, true);
        let entier = smic_d_une_absence(&[mois.clone(), absence, maintien], smic).unwrap().unwrap();
        assert_eq!((entier.heures.unwrap().en_heures() * smic).montant().au_centime(), lue("1766.92"));
        assert!(smic_d_une_absence(&[mois], smic).unwrap().is_none());
    }
}
