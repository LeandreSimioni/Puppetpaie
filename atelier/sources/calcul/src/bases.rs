use alloc::collections::BTreeMap;
use droit::assiette::Assiette;
use droit::plafond::Regularisees;
use socle::echec::{refus, R};
use socle::grandeurs::Montant;

use crate::assiettes::{majoree, Assiettes, Reintegree};
use crate::entrees::Entrees;
use crate::plafonds::{plafonnees, Journalier};

pub(crate) type Bases = BTreeMap<Assiette, Montant>;

pub(crate) fn bases(e: &Entrees, a: &Assiettes, base_csg: Montant, r: &Reintegree, retraite: Option<&Regularisees>, brut_abattu: Option<Montant>, journalier: &Journalier) -> R<Bases> {
    let (nat, bar) = (e.nature, e.bareme);
    let (brut, brut_csg, cotise, plafond_urssaf) = (a.brut, a.brut_csg, r.cotise, e.plafond_urssaf);
    let regularisees = r.plafonnees.regularisees;
    let (pj, maj115, maj110) = (bar.plafond_journalier.montant, bar.majoration_des_contributions(), bar.majoration_de_l_apprentissage());
    let brut_chomage = droit::plafond::chomage(cotise + e.frais_reintegres(), plafond_urssaf)?;
    let calculs = droit::grammaire::calculs()?;
    let mut bases = Bases::new();
    bases.insert(Assiette::Brut, cotise);
    bases.insert(Assiette::BrutCs, a.brut_cs);
    bases.insert(Assiette::Csg, base_csg);
    bases.insert(Assiette::BrutX115, majoree(cotise, maj115)?);
    bases.insert(Assiette::BrutX110, majoree(cotise, maj110)?);
    if bar.forfait_social_est_du()? {
        let assiette = match e.salarie.domicile.assujetti_a_la_csg() {
            true => Montant::ZERO.max(r.contribue - r.montant),
            false => Montant::ZERO,
        };
        bases.insert(Assiette::ForfaitSocial, assiette);
    }
    if !nat.mensuelle() {
        let t1 = journalier.part(&calculs.tranche_1, brut, pj, |d| d.t1);
        bases.insert(Assiette::T1Journaliere, t1);
        bases.insert(Assiette::T2PrevoyanceJournaliere, journalier.part(&calculs.tranche_2_de_la_prevoyance, brut, pj, |d| d.t1_et_tranche_b));
        if calculs.apec.vaut_pour(e.salarie.cadre) {
            let apec = journalier.part(&calculs.apec, brut, pj, |d| d.apec);
            bases.insert(Assiette::T2Journaliere, journalier.part(&calculs.tranche_2, brut, pj, |d| d.t1_et_t2));
            bases.insert(Assiette::Apec, apec);
            bases.insert(Assiette::ApecT2Journaliere, Montant::ZERO.max(apec - t1));
            bases.insert(Assiette::Cet, journalier.part(&calculs.contribution_d_equilibre_technique, brut, pj, |d| d.t1_et_t2));
        }
    }
    if nat.mensuelle() {
        bases.insert(Assiette::PssPeriode, e.plafond_sante.ok_or_else(|| refus(socle::du_logiciel!("Le plafond de la santé d'un contrat payé au mois manque.")))?);
        bases.insert(Assiette::T1Mensuelle, regularisees.t1);
        bases.insert(Assiette::T1MensuelleX115, majoree(regularisees.t1, maj115)?);
        bases.insert(Assiette::T2Mensuelle, regularisees.t2);
        if calculs.apec.vaut_pour(e.salarie.cadre) {
            bases.insert(Assiette::ApecMensuelle, r.plafonnees.apec);
        }
        bases.insert(Assiette::BrutChomage, brut_chomage);
        bases.insert(Assiette::T2Conventionnelle, regularisees.t2_conventionnelle);
        bases.insert(Assiette::CetMensuelle, regularisees.cet);
        bases.insert(Assiette::T1T2Mensuelle, regularisees.t1_t2);
    } else {
        let t1 = if brut_abattu.is_some() { brut.min(plafond_urssaf) } else { regularisees.t1 };
        bases.insert(Assiette::BrutPlafonne, t1);
        bases.insert(Assiette::BrutX115Plafonne, majoree(t1, maj115)?);
        bases.insert(Assiette::BrutChomage, brut_chomage);
        if let Some(t) = retraite {
            bases.insert(Assiette::T1Annuelle, t.t1);
            bases.insert(Assiette::T2Annuelle, t.t2);
            bases.insert(Assiette::CetAnnuelle, t.cet);
        }
    }
    if let Some(s) = brut_abattu {
        bases.insert(Assiette::BrutDfs, s);
        bases.insert(Assiette::BrutX115Dfs, majoree(s, maj115)?);
        bases.insert(Assiette::BrutX110Dfs, majoree(s, maj110)?);
        if !nat.mensuelle() {
            let t1 = plafonnees(e, s, brut_csg)?.regularisees.t1;
            bases.insert(Assiette::BrutPlafonneDfs, t1);
            bases.insert(Assiette::BrutX115PlafonneDfs, majoree(t1, maj115)?);
        }
    }
    Ok(bases)
}
