//! LE CUMUL ANNUEL D'UN BULLETIN : le net imposable, le net des heures exonerees et l'impot retenu, sur les bulletins de l'annee.

use crate::calcul::{BaseDeCotisation, Paie};
use crate::etats::{Etat, IdentiteDePaie};
use crate::rappel::RappelCotise;
use crate::variables::VariablesDeLaCompagnie;
use droit::assiette::Assiette;
use droit::contexte::{Contexte, IdSalarie};
use droit::fiche::Lue;
use droit::pas::Versement;
use socle::echec::R;
use socle::grandeurs::Montant;
use socle::mois::Mois;
use std::collections::BTreeMap;

/// CE QU'UN BULLETIN, OU PLUSIEURS, DISENT A L'IMPOT ; vide : l'un d'eux ne le dit pas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DitALImpot {
    pub net_imposable: Option<Montant>,
    pub heures_exonerees: Option<Montant>,
    pub impot: Option<Montant>,
}

/// Le net des heures en plus qu'une paie, rappels compris, exonere d'impot.
pub fn heures_exonerees(bases: &BTreeMap<Assiette, BaseDeCotisation>, rappels: &[RappelCotise]) -> R<Montant> {
    let a = Assiette::HeuresEnPlusExonere;
    std::iter::once(bases).chain(rappels.iter().map(|r| &r.bases)).filter_map(|b| b.get(&a)).map(|b| b.en_euros(a)).sum()
}

impl DitALImpot {
    const RIEN: DitALImpot = DitALImpot { net_imposable: Some(Montant::ZERO), heures_exonerees: Some(Montant::ZERO), impot: Some(Montant::ZERO) };
    const ILLISIBLE: DitALImpot = DitALImpot { net_imposable: None, heures_exonerees: None, impot: None };

    fn plus(self, autre: DitALImpot) -> DitALImpot {
        let somme = |a: Option<Montant>, b: Option<Montant>| Some(a? + b?);
        DitALImpot {
            net_imposable: somme(self.net_imposable, autre.net_imposable),
            heures_exonerees: somme(self.heures_exonerees, autre.heures_exonerees),
            impot: somme(self.impot, autre.impot),
        }
    }

    fn d_une_paie(net_imposable: Montant, bases: &BTreeMap<Assiette, BaseDeCotisation>, rappels: &[RappelCotise], pas: Option<&Versement>) -> R<DitALImpot> {
        let net_imposable = net_imposable + RappelCotise::net_imposable_de(rappels);
        let impot = match pas {
            Some(v) => Some(v.impot_retenu()),
            // Un mois sans paie n'a pas de prelevement.
            None => net_imposable.est_nul().then_some(Montant::ZERO),
        };
        Ok(DitALImpot { net_imposable: Some(net_imposable), heures_exonerees: Some(heures_exonerees(bases, rappels)?), impot })
    }

    fn du_bulletin(p: &Paie, pas: Option<&Versement>) -> R<DitALImpot> {
        DitALImpot::d_une_paie(p.net_imposable, &p.bases, &p.rappels, pas)
    }
}

/// CE QUE LES BULLETINS DE `mois` DEJA EMIS DISENT de `salarie` : ses paies ecrites, ses versements de rappels, ses paies reprises.
fn du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie, departs: &crate::departs::Departs) -> R<DitALImpot> {
    let mut dit = DitALImpot::RIEN;
    let mut ici = Vec::new();
    for e in crate::etats::tels_qu_ecrits(ctx, mois, departs)? {
        let o = e.objet();
        if o.carte().salarie.as_ref() != Some(salarie) {
            continue;
        }
        match &e {
            // Rouvert, il garde ce que sa DSN a declare.
            Etat::EnSaisie(_) => {
                if let Some(p) = crate::etats::paie_de_sa_dsn(ctx, compagnie, o, departs, mois)? {
                    ici.push(IdentiteDePaie::d_une_paie(&p));
                    dit = dit.plus(DitALImpot::du_bulletin(&p, p.pas.as_ref())?);
                }
            }
            Etat::Valide(_) | Etat::Partis(_) => {
                ici.extend(IdentiteDePaie::d_un_engagement(o, mois, &ctx.lu.catalogues)?);
                if let (true, Some(v)) = (o.couvre(mois)?, e.valide()) {
                    let x = v.page_ecrite(&ctx.racine, mois)?;
                    dit = dit.plus(DitALImpot::d_une_paie(x.paie.net_imposable, &x.paie.bases, &x.paie.rappels, x.pas.as_ref())?);
                }
            }
        }
    }
    // Un engagement retire garde ce que sa DSN a declare.
    for n in crate::etats::non_actifs_du_mois(ctx, mois)? {
        if n.objet().carte().salarie.as_ref() != Some(salarie) {
            continue;
        }
        if let Some(p) = crate::etats::paie_de_sa_dsn(ctx, compagnie, n.objet(), departs, mois)? {
            ici.push(IdentiteDePaie::d_une_paie(&p));
            dit = dit.plus(DitALImpot::du_bulletin(&p, p.pas.as_ref())?);
        }
    }
    for (_, v) in crate::paies::versements_du_salarie(&ctx.racine, mois, salarie)? {
        if let Some(fait) = v.valide {
            dit = dit.plus(DitALImpot::d_une_paie(Montant::ZERO, &BTreeMap::new(), &fait.rappels, Some(&fait.pas))?);
        }
    }
    for r in compagnie.reprises_du_salarie(mois, salarie)? {
        let piece = IdentiteDePaie::d_une_piece(salarie.clone(), r.numero.clone(), r.paie.periode);
        if !ici.iter().any(|i| piece.payee_par(i)) {
            dit = dit.plus(DitALImpot { net_imposable: r.paie.nets.net_imposable, heures_exonerees: None, impot: r.paie.nets.pas });
        }
    }
    Ok(dit)
}

/// Ce que la reprise des cumuls de la fiche dit des heures exonerees de l'annee, et le mois ou PuppetPaie prend la suite.
fn heures_reprises(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, depuis: socle::mois::MoisDeLAnnee, salarie: &IdSalarie) -> R<Option<(Mois, Montant)>> {
    for m in mois.annee().mois(depuis).jusqu_a(mois) {
        let Some(reprises) = socle::echec::de_cote(compagnie.reprises_du_salarie(m, salarie))? else { continue };
        if let Some(r) = reprises.first() {
            let fiche = ctx.fiche_de(salarie)?;
            let Some(c) = fiche.reprise.ouvrir(&r.paie.reprise_des_cumuls()).cumuls_reprise.dite() else { return Ok(None) };
            let date = c.date.dite().map(|d| d.mois_civil()).filter(|d| d.annee() == mois.annee() && *d <= mois);
            return Ok(date.zip(c.heures_en_plus_exonerees.dite().copied()));
        }
    }
    Ok(None)
}

/// L'ordre des bulletins d'un meme mois : celui des periodes qu'ils paient.
fn rang(p: &Paie) -> R<(socle::date::Jour, socle::date::Jour, Option<&crate::numeros::NumeroContrat>)> {
    let periode = p.engagement.periode_payee()?;
    Ok((periode.fin(), periode.debut(), p.engagement.numero.as_ref()))
}

/// LE CUMUL ANNUEL DE CHAQUE BULLETIN DE `paies`, lui compris, au meme rang ; `du_mois_meme` : toutes les paies du mois, chacune
/// avec son prelevement. Un mois qui ne se lit pas laisse le cumul vide, et le bulletin sort.
pub fn cumuls(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paies: &[Paie], pas: &[Option<Versement>], du_mois_meme: &[Paie], departs: &crate::departs::Departs) -> R<Vec<DitALImpot>> {
    let depuis = droit::regles::regles()?.lignes_du_bulletin.cumul_annuel.depuis;
    let mut avant: BTreeMap<(IdSalarie, Mois), DitALImpot> = BTreeMap::new();
    let mut out = Vec::new();
    for (p, pas) in paies.iter().zip(pas) {
        let (salarie, mois) = (&p.salarie.id, p.engagement.mois);
        let cle = (salarie.clone(), mois);
        let des_mois_d_avant = match avant.get(&cle) {
            Some(d) => *d,
            None => {
                let mut dit = DitALImpot::RIEN;
                let reprises = heures_reprises(ctx, compagnie, mois, depuis, salarie)?;
                for m in mois.annee().mois(depuis).jusqu_a(mois).into_iter().filter(|m| *m < mois) {
                    let mut du_mois = match socle::echec::de_cote(du_mois(ctx, compagnie, m, salarie, departs))? {
                        Some(d) => d,
                        None => DitALImpot::ILLISIBLE,
                    };
                    if reprises.is_some_and(|(date, _)| m < date) {
                        du_mois.heures_exonerees = Some(Montant::ZERO);
                    }
                    dit = dit.plus(du_mois);
                }
                if let Some((_, heures)) = reprises {
                    dit.heures_exonerees = dit.heures_exonerees.map(|h| h + heures);
                }
                avant.insert(cle, dit);
                dit
            }
        };
        let mut dit = des_mois_d_avant.plus(DitALImpot::du_bulletin(p, pas.as_ref())?);
        for autre in du_mois_meme.iter().filter(|a| a.salarie.id == *salarie && a.engagement.mois == mois) {
            if rang(autre)? < rang(p)? {
                dit = dit.plus(DitALImpot::du_bulletin(autre, autre.pas.as_ref())?);
            }
        }
        out.push(dit);
    }
    Ok(out)
}
