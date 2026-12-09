//! UNE PAIE ECRITE SE RELIT, ELLE NE SE RECALCULE PAS. La validation ecrit chaque paie d'un engagement (`etats`) sous
//! sa forme ecrite (`paie_ecrite::FormeDePaie`, que `calcul::Paie::forme` donne) ; ce qui fabrique un document la relit
//! ici, telle qu'elle a ete calculee : l'engagement de la saisie du mois, la fiche et le spectacle comme le calcul les lit
//! (`calcul::fiche_de_l_engagement`), les montants ecrits, et les periodes elementaires d'un mois decoupe.

use std::cell::Cell;

use crate::calcul::{fiche_de_l_engagement, Paie};
use crate::paie_ecrite::FormeDePaie;
use crate::variables::VariablesDeLaCompagnie;
use crate::{Avis, Engagement, LignePaie};
use droit::contexte::Contexte;
use socle::echec::R;

/// La forme ecrite d'une paie : sa forme canonique, ses avertissements (`{"texte", "info"}`), les lignes de son
/// engagement telles quelles (celles d'un permanent, deduites) et le plafond d'un temps partiel.
pub fn ecrire(p: &Paie) -> R<FormeDePaie<Avis>> {
    p.forme(&Avis::clone, true)
}


/// Les engagements de la saisie `data`, construits sans rien chiffrer, puis ce que le calcul a pose dessus : le numero
/// (quand l'engagement n'en porte pas),
/// les jours du contrat, les suspensions, et, pour un permanent, les lignes et les jours que le moteur a deduits. `paies` : la forme
/// ecrite de chaque paie, dans l'ordre de la saisie.
pub fn engagements_ecrits(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, data: &crate::saisie::VueDuMois, paies: &[&FormeDePaie<Avis>]) -> R<Vec<Engagement>> {
    let mut mensuels: Vec<usize> = Vec::new();
    for (i, e) in data.engagements.iter().enumerate() {
        if e.mensuelle()? {
            mensuels.push(i);
        }
    }
    let appel = Cell::new(0usize);
    // Le plafond d'une paie ecrite se lit (`paie_lue`) : ses jours sans remuneration ne se deduisent pas.
    let lignes = |_: &Contexte,
                  _: &crate::variables::VariablesDeLaCompagnie,
                  _: &crate::saisie::Carte,
                  _: socle::mois::Mois|
     -> R<(Vec<LignePaie>, Vec<Avis>, Option<socle::grandeurs::Jours>, Option<droit::plafond::JoursSansRemuneration>)> {
        let rang = *mensuels.get(appel.get()).ok_or_else(|| socle::echec::refus("rang d'engagement inconnu"))?;
        appel.set(appel.get() + 1);
        let ecrit = &paies.get(rang).ok_or_else(|| socle::echec::paie_illisible("lignes"))?.engagement;
        Ok((ecrit.lignes.clone(), Vec::new(), Some(ecrit.jours), None))
    };
    let (mut engs, _) = crate::engagements(ctx, compagnie, data, &crate::etats::CommeLeurValidation::aucun(), &lignes, crate::LectureDesCartes::Relecture)?;
    if engs.len() != paies.len() {
        return Err(socle::echec::paie_illisible("paies"));
    }
    let regles = ctx.lu.regles()?;
    for (e, p) in engs.iter_mut().zip(paies) {
        // Le numero est celui de l'engagement, pose quand le contrat part ; une paie validee avant ne le porte pas.
        if e.numero.is_none() {
            e.numero = p.engagement.numero.clone();
        }
        e.jours_contrat = p.engagement.jours_contrat;
        e.suspensions = p.engagement.suspensions.clone();
        // L'indemnite kilometrique se lit telle que la paie l'a payee, sans se recalculer au bareme d'aujourd'hui.
        e.kilometres_ecrits(&p.engagement.lignes, &regles)?;
    }
    Ok(engs)
}

/// Une `Paie` du moteur, sur l'engagement `eng`, depuis sa forme ecrite `v`.
pub fn paie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, eng: Engagement, v: &FormeDePaie<Avis>) -> R<Paie> {
    paie_lue(ctx, compagnie, eng, v, None, &[])
}

/// LES FICHES DU SALARIE TELLES QUE LE CALCUL D'UNE PAIE LES A LUES : celle de la paie, et celle de chaque periode
/// elementaire d'un mois decoupe, sans les taux recus (`droit::pas::sans_taux_recus` : le taux de la paie est son `pas`).
/// Elles s'ecrivent a cote de la paie, et ce qui relit ce qui a ete declare les relit (`lire`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FichesDuCalcul {
    pub paie: droit::fiche::SalarieDuContrat,
    pub periodes: Vec<droit::fiche::SalarieDuContrat>,
}

impl FichesDuCalcul {
    /// Celles que le calcul de `p` a lues, figees telles qu'elles s'ecrivent (`SalarieDuContrat::fige` : le metier de
    /// la paie, celui de la carte ou celui que nomme le code declare).
    pub fn de(p: &Paie) -> R<FichesDuCalcul> {
        let sans = |s: &droit::fiche::SalarieDuContrat| {
            let mut s = s.clone();
            s.fiche.champs = droit::pas::sans_taux_recus(&s.fiche.champs);
            s.fige()
        };
        Ok(FichesDuCalcul { paie: sans(&p.salarie)?, periodes: p.periodes.iter().map(|q| sans(&q.salarie)).collect::<R<_>>()? })
    }

    /// Disent-elles la meme chose que `autre` (`SalarieDuContrat::lit_comme`) ? Une fiche ecrite avant que le metier
    /// s'ecrive se compare sans lui.
    pub fn memes_que(&self, autre: &FichesDuCalcul) -> bool {
        let memes = |a: &droit::fiche::SalarieDuContrat, b: &droit::fiche::SalarieDuContrat| a.lit_comme(b);
        self.periodes.len() == autre.periodes.len() && memes(&self.paie, &autre.paie) && self.periodes.iter().zip(&autre.periodes).all(|(a, b)| memes(a, b))
    }
}

/// Une `Paie` du moteur, sur l'engagement `eng`, depuis sa forme ecrite `v`, sur les fiches du salarie telles que son
/// calcul les a lues plutot que sur la fiche d'aujourd'hui.
pub fn paie_sur_ses_fiches(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, eng: Engagement, v: &FormeDePaie<Avis>, fiches: &FichesDuCalcul) -> R<Paie> {
    paie_lue(ctx, compagnie, eng, v, Some(&fiches.paie), &fiches.periodes)
}

fn paie_lue(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, eng: Engagement, v: &FormeDePaie<Avis>, fiche: Option<&droit::fiche::SalarieDuContrat>, periodes: &[droit::fiche::SalarieDuContrat]) -> R<Paie> {
    let sal = match fiche {
        // La fiche ecrite porte le metier de la paie tel que le calcul l'a lu ; ecrite avant qu'il s'ecrive (ou sans
        // metier), elle ne le porte pas, et il se relit de la carte de l'engagement (`Engagement::metier`).
        Some(f) if f.porte_son_metier() => f.clone(),
        Some(f) => f.clone().avec_le_metier_de_la_carte(eng.metier.clone()),
        None => fiche_de_l_engagement(ctx, &compagnie.imprevus_lus(ctx.fiche_de(&eng.salarie).map(|f| f.id)), compagnie.premier_engagement(&eng.salarie), &eng)?,
    };
    let spectacle = if eng.nat()?.mensuelle() {
        None
    } else {
        Some(crate::fiche_du_spectacle(ctx, eng.spectacle.as_ref().ok_or_else(|| socle::fichiers::absent("spectacle"))?)?)
    };
    let tp = v.plafond_temps_partiel.ok_or_else(|| socle::echec::paie_illisible("plafond_temps_partiel"))?;
    let mut paie = Paie::nouveau(eng.clone(), sal, spectacle, v.brut, v.base_csg, v.plafond, v.plafond_urssaf, v.part_abattue_csg(), socle::grandeurs::courte(v.smic), v.heures, tp);
    // Les periodes elementaires d'un mois decoupe : chacune sur l'engagement borne a sa periode, aux termes qu'elle porte.
    let mut periodes_lues = Vec::new();
    for (n, x) in v.periodes.iter().enumerate() {
        let e = &x.engagement;
        let mut sub = eng.clone();
        sub.periode = Some(e.periode);
        sub.lignes = e.lignes.clone();
        // Une periode elementaire est celle d'un salarie au mois : sa quotite compte des heures.
        sub.quotite_contrat = Some(socle::grandeurs::courte(e.quotite.heures("La quotité d'une période élémentaire")?));
        sub.heures = e.heures.map(socle::grandeurs::courte);
        periodes_lues.push(paie_lue(ctx, compagnie, sub, x, periodes.get(n), &[])?);
    }
    let p = paie.ecrire();
    p.total_pat = v.total_pat;
    p.total_sal = v.total_sal;
    p.net_a_payer = v.net_a_payer;
    p.net_social = v.net_social;
    p.net_imposable = v.net_imposable;
    p.cout_employeur = v.cout_employeur;
    p.salaire_de_base = v.salaire_de_base;
    p.salaire_retabli = v.salaire_retabli;
    p.assiette_chomage = v.assiette_chomage;
    p.heures_travaillees = v.heures_travaillees;
    p.heures_absence = v.heures_absence;
    p.numero_bulletin = v.numero_bulletin.clone();
    p.lignes = v.lignes.clone();
    p.remuneration = v.remuneration.clone();
    p.bases = v.bases.clone();
    p.reduction_generale = v.reduction_generale.clone();
    p.deduction_forfaitaire = v.deduction_forfaitaire.clone();
    p.avertissements = v.avertissements.clone();
    p.periodes = periodes_lues;
    p.rappels = v.rappels.clone();
    Ok(paie)
}

/// Les paies ecrites d'une saisie de mois, dans son ordre : `ecrites[i]` est la forme ecrite de l'engagement `i`.
pub fn paies(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, data: &crate::saisie::VueDuMois, ecrites: &[&FormeDePaie<Avis>]) -> R<Vec<Paie>> {
    let engs = engagements_ecrits(ctx, compagnie, data, ecrites)?;
    engs.into_iter().zip(ecrites).map(|(e, v)| paie(ctx, compagnie, e, v)).collect()
}

/// La saisie `data` reduite a son engagement `i` : ce que la relecture d'une seule paie lit.
pub fn saisie_d_un_engagement(data: &crate::saisie::VueDuMois, i: crate::saisie::RangDansLeMois) -> R<crate::saisie::VueDuMois> {
    let e = i.dans(&data.engagements).cloned().ok_or_else(|| socle::echec::paie_illisible("engagements"))?;
    Ok(crate::saisie::VueDuMois { mois: data.mois, taux_cachet: data.taux_cachet.clone(), engagements: vec![e] })
}
