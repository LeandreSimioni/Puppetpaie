use alloc::string::ToString;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::forme_bareme::{Pile, Rubrique, MUTUELLE, PREVOYANCE};
use droit::plafond::Regularisees;
use socle::echec::R;
use socle::grandeurs::{Brut, Montant};

use crate::cotisation::{BaseDeCotisation, LigneCotisation};
use crate::entrees::Entrees;
use crate::plafonds::Journalier;
use crate::{base_de, part_patronale, refus_detaille};

pub fn garanties_collectives(bar: &Pile) -> Vec<droit::forme_bareme::IdDeCotisation> {
    let mut ids = bar.garanties_de_prevoyance();
    ids.push(MUTUELLE);
    ids
}

pub fn contributions_aux_garanties(lignes: &[LigneCotisation], garanties: &[droit::forme_bareme::IdDeCotisation]) -> R<Montant> {
    let de = |l: &LigneCotisation| match (l.base.montant(), l.taux_pat) {
        (Some(b), Some(t)) if l.est(&MUTUELLE) => droit::regles::cotisation(b, t),
        (Some(b), Some(t)) => Ok(b.fois_taux(t)),
        _ => Ok(l.montant_pat),
    };
    lignes.iter().filter(|l| garanties.iter().any(|g| l.est(g))).try_fold(Montant::ZERO, |a, l| Ok(a + de(l)?))
}

fn ligne_de_garantie(r: &Rubrique, base: Montant) -> R<LigneCotisation> {
    if r.complement.is_some() || r.cet_si_depasse.is_some() {
        return Err(socle::refus!(
            socle::du_logiciel!("La garantie « {} » du barème a un taux qui dépend de la rémunération : le calcul ne sait pas la poser."),
            r.id.as_str()
        ));
    }
    let montant = |t: &Option<droit::forme_bareme::TauxDeCotisation>| t.iter().map(|t| t.montant(base)).sum::<R<Montant>>();
    Ok(LigneCotisation {
        id: r.id.clone(),
        famille: r.famille.clone().ok_or_else(|| socle::fichiers::absent("famille"))?,
        libelle: r.libelle.clone().ok_or_else(|| socle::fichiers::absent("libelle"))?.to_string(),
        base: BaseDeCotisation::Montant(base),
        taux_pat: part_patronale(r),
        montant_pat: montant(&r.taux_pat)?,
        taux_sal: r.taux_sal.as_ref().map(|t| t.taux()),
        montant_sal: montant(&r.taux_sal)?,
        masquer_base_et_taux: r.masquer_base_et_taux == Some(true),
    })
}

pub(crate) struct Garanties {
    pub lignes: Vec<LigneCotisation>,
    pub contributions: Montant,
}

pub(crate) fn garanties(e: &Entrees, brut: Brut, regularisees: &Regularisees, journalier: &Journalier) -> R<Garanties> {
    let (nat, bar) = (e.nature, e.bareme);
    let pj = bar.plafond_journalier;
    let calculs = droit::grammaire::calculs()?;
    let prev = match bar.rubrique(&PREVOYANCE) {
        _ if nat.stage() => None,
        Some(p @ Rubrique { taux_pat: Some(_), .. }) => Some(p),
        _ => {
            return Err(refus_detaille(socle::du_logiciel!("Le barème de l'année n'a pas de prévoyance avec un taux patronal."), None, format!(
                "Barème {}{} : aucune rubrique `prevoyance` avec un taux \
                 patronal. Elle entre dans l'assiette CSG (le brut abattu + \
                 part patronale de prévoyance) : sans elle la CSG serait \
                 sous-déclarée sans que rien ne le signale.",
                bar.annee,
                if nat.bareme().is_some() { format!(", nature '{}'", nat.cle) } else { String::new() }
            )))
        }
    };
    let base_prevoyance = match prev.map(|p| p.base) {
        None => Montant::ZERO,
        Some(Some(Assiette::T1Journaliere)) if !nat.mensuelle() => journalier.part(&calculs.tranche_1, brut.montant(), pj, |d| d.t1),
        Some(Some(Assiette::T1Mensuelle)) if nat.mensuelle() => regularisees.t1,
        Some(Some(Assiette::Brut)) => brut.montant(),
        Some(autre) => {
            return Err(refus_detaille(socle::du_logiciel!("Le barème de l'année porte une prévoyance que le calcul de la CSG ne sait pas lire."), None, format!(
                "Barème {} : la ligne `prevoyance` porte l'assiette {:?}, que le calcul de l'assiette CSG ne sait pas lire pour ce contrat.",
                bar.annee,
                autre.map(|a| a.nom())
            )));
        }
    };
    let mut lignes_des_garanties = prev.iter().map(|p| ligne_de_garantie(p, base_prevoyance)).collect::<R<Vec<_>>>()?;
    let garanties = bar.garanties_de_prevoyance();
    for r in bar.rubriques_bulletin.iter().filter(|r| r.id != PREVOYANCE && garanties.contains(&r.id)) {
        let (id, Some(_)) = (&r.id, part_patronale(r)) else { continue };
        let base = base_de(r)?;
        let base_t2 = if base == Assiette::T2PrevoyanceJournaliere && !nat.mensuelle() {
            Some(journalier.part(&calculs.tranche_2_de_la_prevoyance, brut.montant(), pj, |d| d.t1_et_tranche_b))
        } else if base == Assiette::T2Conventionnelle && nat.mensuelle() {
            Some(regularisees.t2_conventionnelle)
        } else {
            None
        };
        let Some(base_t2) = base_t2 else {
            return Err(refus_detaille(socle::du_logiciel!("Le barème de l'année porte une prévoyance que le calcul de la CSG ne sait pas lire."), None, format!(
                "Barème {} : la ligne de prévoyance `{}` porte l'assiette \
                 `{}`, que le calcul de l'assiette CSG ne sait pas lire. Sa \
                 part patronale doit y entrer : sans elle la CSG serait \
                 sous-déclarée.",
                bar.annee, id, base
            )));
        };
        lignes_des_garanties.push(ligne_de_garantie(r, base_t2)?);
    }
    let mutuelle = bar.rubrique(&MUTUELLE).filter(|r| part_patronale(r).is_some());
    if let (Some(r), Some(pss)) = (mutuelle, e.plafond_sante) {
        lignes_des_garanties.push(ligne_de_garantie(r, pss.montant())?);
    }
    let garanties = garanties_collectives(bar);
    let contributions = contributions_aux_garanties(&lignes_des_garanties, &garanties)?;
    Ok(Garanties { lignes: lignes_des_garanties, contributions })
}
