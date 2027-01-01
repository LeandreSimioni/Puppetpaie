use std::collections::BTreeMap;

use droit::avis::Avis;
use droit::{detail, dit};

use crate::saisie::{Carte, VueDuMois};
use crate::LignePaie;

use droit::contexte::{Contexte, IdSalarie};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Heures, NonNul, Semaines};
use socle::texte::virgule;
use socle::valeur_de_texte::Borne;

/// Les heures de travail de chaque jour des lignes `lignes` d'un engagement.
fn heures_par_jour(ctx: &Contexte, lignes: &[LignePaie]) -> R<BTreeMap<Jour, Heures>> {
    let mut jours: BTreeMap<Jour, Heures> = BTreeMap::new();
    for l in lignes {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        let travail = r.nature == droit::catalogue::NatureDeRubrique::Salaire
            && matches!(r.unite, droit::catalogue::Unite::Heure | droit::catalogue::Unite::Jour | droit::catalogue::Unite::Service)
            && r.heures_forfait.is_none()
            && !(r.arret_de_travail.vraie() || r.conges_pris.vraie() || r.suspension.vraie());
        if !travail {
            continue;
        }
        // Une ligne de travail se compte jour par jour ; un jour vide ne compte rien.
        let Some(quantites) = l.quantites_des_jours(r.unite) else { continue };
        let par_unite = r.heures_par_unite(l.heures());
        for (d, q) in l.dates().iter().zip(quantites) {
            if let Some(q) = q {
                *jours.entry(d.jour()).or_insert(Heures::ZERO) += q.heures(par_unite);
            }
        }
    }
    Ok(jours)
}

/// LE REFUS : un jour de plus de 24 heures dans l'engagement `e` de `qui`. `None` quand il n'y en a pas.
pub fn plus_d_une_journee(ctx: &Contexte, lignes: &[LignePaie], qui: &str) -> R<Option<String>> {
    let trop: Vec<(Jour, Heures)> = heures_par_jour(ctx, lignes)?.into_iter().filter(|(_, h)| *h > Heures::D_UN_JOUR).collect();
    let Some((j, h)) = trop.first() else { return Ok(None) };
    Ok(Some(format!(
        "{} : {} de travail le {}{} : saisissez les heures de ce jour-là, ou répartissez-les sur plus de jours.",
        qui,
        socle::texte::heures(*h),
        j.jj_mm_aaaa(),
        crate::JOURNEE_DE_PLUS_DE_24
    )))
}

/// Ajoute a `a` les heures de chaque jour de `b`.
fn ajouter(a: &mut BTreeMap<Jour, Heures>, b: BTreeMap<Jour, Heures>) {
    for (j, h) in b {
        *a.entry(j).or_insert(Heures::ZERO) += h;
    }
}

fn cumul(jours: &BTreeMap<Jour, Heures>, debut: Jour, fin: Jour, seuil: Borne<Heures>, sur: NonNul<Semaines>) -> (Heures, Option<Jour>) {
    let mut total = Heures::ZERO;
    let mut passe = None;
    for (j, h) in jours.range(debut..=fin) {
        total += *h;
        if passe.is_none() && !seuil.retient(total.par(sur) * Semaines::UNE) {
            passe = Some(*j);
        }
    }
    (total.par(sur) * Semaines::UNE, passe)
}

pub(crate) fn au_dela_des_maximums(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, vue: &VueDuMois, carte: &Carte, salarie: &IdSalarie) -> R<Vec<Avis>> {
    let siens: BTreeMap<Jour, Heures> = heures_par_jour(ctx, carte.lignes())?.into_iter().filter(|(_, h)| *h > Heures::ZERO).collect();
    let (Some(premier), Some(dernier)) = (siens.keys().next().copied(), siens.keys().next_back().copied()) else {
        return Ok(Vec::new());
    };
    let calculs = droit::grammaire::calculs()?;
    let maximums = &calculs.mesures.duree_maximale_du_travail;
    let sur = maximums.moyenne.sur;
    let semaines = NonNul::de(Semaines::du_compte(sur.en_semaines())).ok_or_else(|| socle::fichiers::absent("duree_maximale_du_travail.moyenne.sur"))?;
    let depuis = premier.lundi()?.avant(sur)?.semaine_suivante()?;
    let jusqu_a = dernier.lundi()?.apres(sur)?.veille()?;
    let mut tous = siens.clone();
    // Les autres cartes du mois ne comptent que validees : ce qui n'est pas valide n'existe pas (`atelier/AGENTS.md`).
    for c in vue.engagements.iter().filter(|c| !std::ptr::eq(*c, carte) && c.est_validee() && c.salarie.as_ref() == Some(salarie)) {
        ajouter(&mut tous, heures_par_jour(ctx, c.lignes())?);
    }
    for m in compagnie.mois_valides(salarie, jusqu_a.mois_civil())?.iter() {
        if m.mois != vue.mois && m.mois >= depuis.mois_civil() {
            ajouter(&mut tous, heures_par_jour(ctx, m.carte.lignes())?);
        }
    }

    let mut dits = Vec::new();
    // Les jours : un jour que la carte seule porte au-dela de 24 heures se refuse (`plus_d_une_journee`), il ne se dit
    // pas.
    let longs: Vec<(Jour, Heures)> = siens.iter().filter(|(_, h)| **h <= Heures::D_UN_JOUR).map(|(j, _)| (*j, tous[j])).filter(|(_, h)| !maximums.journee.heures.retient(*h)).collect();
    let (tres_longs, longs): (Vec<(Jour, Heures)>, Vec<(Jour, Heures)>) = longs.into_iter().partition(|(_, h)| !maximums.journee_convenue.heures.retient(*h));
    let jours = |l: &[(Jour, Heures)]| l.iter().map(|(j, h)| format!("{} le {}", socle::texte::heures(*h), j.jj_mm())).collect::<Vec<String>>().join(", ");
    if !longs.is_empty() {
        dits.push(
            Avis::avertir(dit!("Plus de {} heures dans une journée : vérifiez que votre accord, l'inspection du travail ou l'urgence le permet.", virgule(maximums.journee.heures.nombre())), &maximums.journee.source)
                .et_selon(&maximums.journee_convenue.source)
                .en_detail(detail!("{}.", jours(&longs))),
        );
    }
    if !tres_longs.is_empty() {
        dits.push(
            Avis::avertir(dit!("Plus de {} heures dans une journée : il faut l'accord de l'inspection du travail, sauf urgence.", virgule(maximums.journee_convenue.heures.nombre())), &maximums.journee_convenue.source)
                .et_selon(&maximums.journee.source)
                .en_detail(detail!("{}.", jours(&tres_longs))),
        );
    }

    // Les semaines civiles qui touchent la carte.
    let mut hebdomadaires = Vec::new();
    let mut s = premier.lundi()?;
    while s <= dernier {
        let (total, passe) = cumul(&tous, s, s.dimanche()?, maximums.semaine.heures, NonNul::une());
        if passe.is_some_and(|j| siens.contains_key(&j)) {
            hebdomadaires.push(format!("{} dans la semaine du {}", socle::texte::heures(total), s.jj_mm()));
        }
        s = s.semaine_suivante()?;
    }
    if !hebdomadaires.is_empty() {
        dits.push(
            Avis::avertir(dit!("Plus de {} heures dans une semaine : il faut l'autorisation de l'administration.", virgule(maximums.semaine.heures.nombre())), &maximums.semaine.source)
                .en_detail(detail!("{}.", hebdomadaires.join(", "))),
        );
    }

    let mut s = depuis;
    while s <= dernier {
        let fin = s.apres(sur)?.veille()?;
        let (total, passe) = cumul(&tous, s, fin, maximums.moyenne.heures, semaines);
        if passe.is_some_and(|j| siens.contains_key(&j)) {
            dits.push(
                Avis::avertir(dit!("Plus de {} heures par semaine en moyenne sur {} semaines : vérifiez que votre accord le permet.", virgule(maximums.moyenne.heures.nombre()), virgule(semaines.grandeur())), &maximums.moyenne.source)
                    .en_detail(detail!("{} par semaine en moyenne, du {} au {}.", socle::texte::heures(total), s.jj_mm(), fin.jj_mm())),
            );
            break;
        }
        s = s.semaine_suivante()?;
    }
    Ok(dits)
}
