//! LE CUMUL ANNUEL D'UN BULLETIN : le net imposable, le net des heures exonerees et l'impot retenu, sur les bulletins de l'annee.

use crate::calcul::{BaseDeCotisation, Paie};
use crate::etats::IdentiteDePaie;
use crate::rappel::RappelCotise;
use crate::variables::VariablesDeLaCompagnie;
use droit::assiette::Assiette;
use droit::contexte::{Contexte, IdSalarie};
use droit::fiche::Lue;
use droit::pas::Versement;
use socle::date::Jour;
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

/// UN BULLETIN DU MOIS QUI N'EST PAS CELUI D'UNE PAIE VALIDEE : la fin et le debut de sa periode (vide : elle ne se lit pas), et ce qu'il dit.
type AutreBulletin = (Option<(Jour, Jour)>, DitALImpot);

/// LES AUTRES BULLETINS DE `mois` de `salarie` : un engagement rouvert, tel que sa DSN l'a declare ; une paie reprise que rien d'ici
/// ne paie.
fn autres_bulletins(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie, departs: &crate::departs::Departs) -> R<Vec<AutreBulletin>> {
    let (mut ici, mut out) = (Vec::new(), Vec::new());
    for e in crate::etats::tels_qu_ecrits(ctx, mois, departs)? {
        let o = e.objet();
        if o.carte().salarie.as_ref() != Some(salarie) {
            continue;
        }
        if e.valide().is_some() {
            ici.extend(IdentiteDePaie::d_un_engagement(o, mois, &ctx.lu.catalogues)?);
        } else if let Some(p) = crate::etats::paie_de_sa_dsn(ctx, compagnie, o, departs, mois)? {
            ici.push(IdentiteDePaie::d_une_paie(&p));
            let periode = p.engagement.periode_payee()?;
            out.push((Some((periode.fin(), periode.debut())), DitALImpot::du_bulletin(&p, p.pas.as_ref())?));
        }
    }
    for r in compagnie.reprises_du_salarie(mois, salarie)? {
        let piece = IdentiteDePaie::d_une_piece(salarie.clone(), r.numero.clone(), r.paie.periode);
        if !ici.iter().any(|i| piece.payee_par(i)) {
            let dit = DitALImpot { net_imposable: r.paie.nets.net_imposable, heures_exonerees: None, impot: r.paie.nets.pas };
            out.push((r.paie.periode.and_then(|p| Some((p.fin()?, p.debut()))), dit));
        }
    }
    Ok(out)
}

/// CE QUE LES BULLETINS DE `mois` DEJA EMIS DISENT de `salarie`. Un engagement retire n'y est plus.
fn du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, salarie: &IdSalarie, departs: &crate::departs::Departs) -> R<DitALImpot> {
    crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.les_validees_de_se_lisent(&ctx.lu, mois, Some(salarie))?;
    if crate::paies::sans_apports(&ctx.racine, mois)? {
        return Err(crate::etats::page_a_recalculer(mois));
    }
    let mut dit = autres_bulletins(ctx, compagnie, mois, salarie, departs)?.into_iter().fold(DitALImpot::RIEN, |dit, (_, autre)| dit.plus(autre));
    for e in crate::etats::tels_qu_ecrits(ctx, mois, departs)? {
        let o = e.objet();
        if o.carte().salarie.as_ref() != Some(salarie) || !o.couvre(mois)? {
            continue;
        }
        if let Some(v) = e.valide() {
            let x = v.page_ecrite(&ctx.racine, mois)?;
            // Le bulletin d'une paie corrigee porte l'impot que la DSN de son mois a declare.
            let declare = crate::etats::paie_de_sa_dsn(ctx, compagnie, o, departs, mois)?.and_then(|p| p.pas.clone());
            dit = dit.plus(DitALImpot::d_une_paie(x.paie.net_imposable, &x.paie.bases, &x.paie.rappels, declare.as_ref().or(x.pas.as_ref()))?);
        }
    }
    for (_, v) in crate::paies::versements_du_salarie(&ctx.racine, mois, salarie)? {
        if let Some(fait) = v.valide {
            dit = dit.plus(DitALImpot::d_une_paie(Montant::ZERO, &BTreeMap::new(), &fait.rappels, Some(&fait.pas))?);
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
fn rang(p: &Paie) -> R<(Jour, Jour, Option<&crate::numeros::NumeroContrat>)> {
    let periode = p.engagement.periode_payee()?;
    Ok((periode.fin(), periode.debut(), p.engagement.numero.as_ref()))
}

/// LE CUMUL ANNUEL DE CHAQUE BULLETIN DE `paies`, lui compris, au meme rang ; `du_mois_meme` : toutes les paies du mois, chacune
/// avec son prelevement. Un mois qui ne se lit pas laisse le cumul vide, et le bulletin sort.
pub fn cumuls(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paies: &[Paie], pas: &[Option<Versement>], du_mois_meme: &[Paie], departs: &crate::departs::Departs) -> R<Vec<DitALImpot>> {
    let depuis = droit::regles::regles()?.lignes_du_bulletin.cumul_annuel.depuis;
    let mut avant: BTreeMap<(IdSalarie, Mois), DitALImpot> = BTreeMap::new();
    let mut autres: BTreeMap<(IdSalarie, Mois), Vec<AutreBulletin>> = BTreeMap::new();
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
                        // La reprise dit leur total ; une paie d'ici qui en a deja la contredit.
                        du_mois.heures_exonerees = Some(Montant::ZERO).filter(|_| du_mois.heures_exonerees.is_none_or(Montant::est_nul));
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
        let cle = (salarie.clone(), mois);
        if !autres.contains_key(&cle) {
            // Ce qui ne s'y lit pas vaut un bulletin qui ne dit rien.
            let lus = match socle::echec::de_cote(autres_bulletins(ctx, compagnie, mois, salarie, departs))? {
                Some(lus) => lus,
                None => vec![(None, DitALImpot::ILLISIBLE)],
            };
            autres.insert(cle.clone(), lus);
        }
        let (fin, debut, _) = rang(p)?;
        for (periode, autre) in autres.get(&cle).into_iter().flatten() {
            match periode {
                Some(periode) if *periode < (fin, debut) => dit = dit.plus(*autre),
                Some(_) => {}
                // Avant ou apres lui : rien ne le dit.
                None => dit = DitALImpot::ILLISIBLE,
            }
        }
        out.push(dit);
    }
    Ok(out)
}
