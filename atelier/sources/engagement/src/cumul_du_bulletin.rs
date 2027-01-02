//! LE CUMUL ANNUEL D'UN BULLETIN : la somme de ce que chaque mois a apporte a l'annee (`annee::ApportsDUnMois`) et des paies du mois.

use crate::annee::{heures_exonerees, Impose};
use crate::calcul::Paie;
use crate::variables::VariablesDeLaCompagnie;
use droit::bulletins::TotalDuBulletin;
use droit::contexte::{Contexte, IdSalarie};
use droit::pas::Versement;
use socle::date::Jour;
use socle::echec::{de_cote, R};
use socle::grandeurs::{ImpotPreleve, Montant, NetImposable};
use socle::mois::Mois;
use std::collections::BTreeMap;

/// CE QU'UN BULLETIN, OU PLUSIEURS, DISENT A L'IMPOT ; vide : l'un d'eux ne le dit pas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DitALImpot {
    pub impose: Impose,
    pub heures_exonerees: Option<Montant>,
}

impl DitALImpot {
    fn plus(self, autre: DitALImpot) -> DitALImpot {
        let heures_exonerees = self.heures_exonerees.zip(autre.heures_exonerees).map(|(a, b)| a + b);
        DitALImpot { impose: self.impose.plus(autre.impose), heures_exonerees }
    }

    /// Le cumul de ce total ; vide : il ne se connait pas, ou le bulletin n'en a pas.
    pub fn du_total(&self, t: TotalDuBulletin) -> Option<Montant> {
        match t {
            TotalDuBulletin::NetImposable => self.impose.net_imposable.map(NetImposable::montant),
            TotalDuBulletin::NetDesHeuresExonerees => self.heures_exonerees,
            TotalDuBulletin::Impot => self.impose.impot.map(ImpotPreleve::montant),
            TotalDuBulletin::CotisationsSalariales | TotalDuBulletin::CotisationsPatronales | TotalDuBulletin::Brut | TotalDuBulletin::NetSocial => None,
            TotalDuBulletin::NetAvantImpot | TotalDuBulletin::NetAPayer | TotalDuBulletin::CoutEmployeur => None,
        }
    }

    fn du_bulletin(p: &Paie, pas: Option<&Versement>) -> R<DitALImpot> {
        Ok(DitALImpot { impose: Impose::d_une_paie(p.net_imposable, &p.rappels, pas), heures_exonerees: Some(heures_exonerees(&p.bases, &p.rappels)?) })
    }

    /// Ce que disent les mois de l'annee avant `mois`, lus une fois par le chemin de tous les cumuls de l'annee. Ce qui ne s'y lit
    /// pas laisse le cumul vide, et le bulletin sort.
    fn des_mois_d_avant(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie) -> R<DitALImpot> {
        let depuis = droit::regles::regles()?.lignes_du_bulletin.cumul_annuel.depuis;
        let mut impose = Impose::RIEN;
        for m in mois.annee().mois(depuis).jusqu_a(mois).into_iter().filter(|m| *m < mois) {
            impose = match de_cote(crate::etats::apports_du_mois(ctx, compagnie, m, salarie).and_then(|a| a.impose()))? {
                Some(du_mois) => impose.plus(du_mois),
                None => Impose::NON_DIT,
            };
        }
        let panier = crate::variables::panier_de_l_annee(ctx, compagnie, salarie, mois);
        Ok(DitALImpot { impose, heures_exonerees: de_cote(crate::conges::exonere_des_mois_anterieurs(ctx, &panier, mois))? })
    }
}

/// L'ordre des bulletins d'un meme mois : celui des periodes qu'ils paient.
fn rang(p: &Paie) -> R<(Jour, Jour, Option<&crate::numeros::NumeroContrat>)> {
    let periode = p.engagement.periode_payee()?;
    Ok((periode.fin(), periode.debut(), p.engagement.numero.as_ref()))
}

/// LE CUMUL ANNUEL DE CHAQUE BULLETIN DE `paies`, lui compris, au meme rang ; `du_mois_meme` : toutes les paies du mois, chacune
/// avec son prelevement.
pub fn cumuls(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paies: &[Paie], pas: &[Option<Versement>], du_mois_meme: &[Paie]) -> R<Vec<DitALImpot>> {
    let mut avant: BTreeMap<(IdSalarie, Mois), DitALImpot> = BTreeMap::new();
    let mut out = Vec::new();
    for (p, pas) in paies.iter().zip(pas) {
        let (salarie, mois) = (&p.salarie.id, p.engagement.mois);
        let cle = (salarie.clone(), mois);
        let des_mois_d_avant = match avant.get(&cle) {
            Some(d) => *d,
            None => {
                let dit = DitALImpot::des_mois_d_avant(ctx, compagnie, mois, salarie)?;
                avant.insert(cle, dit);
                dit
            }
        };
        let mut dit = des_mois_d_avant.plus(DitALImpot::du_bulletin(p, pas.as_ref())?);
        let son_rang = rang(p)?;
        for autre in du_mois_meme.iter().filter(|a| a.salarie.id == *salarie && a.engagement.mois == mois) {
            if rang(autre)? < son_rang {
                dit = dit.plus(DitALImpot::du_bulletin(autre, autre.pas.as_ref())?);
            }
        }
        // Une paie reprise d'un ancien logiciel, le meme mois, avant lui.
        let du_mois = crate::etats::apports_du_mois(ctx, compagnie, mois, salarie).and_then(|a| a.reprises.clone());
        for reprise in de_cote(du_mois)?.into_iter().flatten() {
            let periode = reprise.paie.periode.and_then(|x| Some((x.fin()?, x.debut())));
            if periode.is_none_or(|x| x < (son_rang.0, son_rang.1)) {
                dit = dit.plus(DitALImpot { impose: Impose::d_une_reprise(&reprise), heures_exonerees: None });
            }
        }
        out.push(dit);
    }
    Ok(out)
}
