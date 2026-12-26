//! La pile de bareme, de `bareme_du_statut` a `bareme_vm` : statut, nature du contrat, convention, sante, retraite,
//! categorie, prevoyance, regime local, versement mobilite, forfait social.
//!
//! Un bareme est une `forme_bareme::Pile` : chaque etage prend la pile et en rend une nouvelle. Un refus est une `String`.
//!
//! Avec elle, parce que la pile les appelle : la lecture du catalogue de prevoyance de branche (module `prevoyance`
//! ci-dessous) et l'etablissement du salarie (`etablissement_de`, `surcharger`).

use crate::forme_bareme::{
    Contribution, CotisationDsn, CotisationModifiee, CotisationSupplementaire, FamilleDeCotisation, IdDeCotisation, ParametresDeLaReduction, Part, Pile, Rubrique, RubriqueModifiee,
    TauxDate, VersementMobiliteEcrit, CADRE, CADRE_PERMANENT, CCN, FORFAIT_SOCIAL, MALADIE, MUTUELLE, PREVOYANCE, PREVOYANCE_T2, REGIME_LOCAL, RETRAITE_T1, VERSEMENT_MOBILITE,
};
use crate::assiette::Assiette;
use crate::base_assujettie::BaseAssujettie;
use crate::code_cotisation::CodeCotisation81;
use crate::natures::{AuMois, Nature};
use crate::avis::{texte_de, Avis};
use crate::dit;
use crate::source::Fondement;
use crate::fiche::{CaseARemplir, CaseEntreprise, ChampsEntreprise, Lue, ChampsSalarie, Etablissement, Nic, SalarieDuContrat, Siret, Statut, StatutCategorielRc, IDCC_3090};
use socle::date::{Duree, EnMois, Jour};
use socle::mois::Annee;
use socle::echec::{Lieu, Echec, R};
use socle::grandeurs::{courte, Coefficient, Taux};
use std::collections::BTreeMap;
use std::num::NonZeroU32;

// ------------------------------------------------------------ les petits outils

/// L'annee d'un bareme, pour un message.
fn annee(bar: &Pile) -> String {
    bar.annee.to_string()
}

/// Un refus en mots, son detail a part.
#[track_caller]
fn refus(phrase: impl Into<String>, detail: String) -> Echec {
    socle::echec::refus_avec(phrase, Lieu { detail: Some(detail), ..Lieu::default() })
}

/// L'indice de la rubrique d'identifiant `id`.
fn rang(rubriques: &[Rubrique], id: &IdDeCotisation) -> Option<usize> {
    rubriques.iter().position(|r| r.id == *id)
}

/// `v` range apres l'element `i`, a la fin sans lui.
fn insere<T>(v: &mut Vec<T>, i: Option<usize>, x: T) {
    match i {
        None => v.push(x),
        Some(i) => v.insert(i + 1, x),
    }
}

/// Un texte dit : ni absent, ni vide.
fn dit(t: &Option<String>) -> Option<&str> {
    t.as_deref().filter(|s| !s.is_empty())
}

/// La nature, quand elle est un permanent (`nat and nat.mensuelle`).
fn mensuelle(nat: Option<&Nature>) -> bool {
    nat.is_some_and(|n| n.mensuelle())
}

/// Le salarie tel qu'un message le nomme : son nom, sinon sa cle.
fn nom_du_salarie(sal: &SalarieDuContrat) -> String {
    match sal.nomme() {
        Some(nom) => nom,
        None => sal.id.to_string(),
    }
}

/// Ce qu'une couche ecrit d'une rubrique remplace ce que la rubrique portait. UN TAUX VIENT AVEC SON TEXTE : la couche qui
/// change une part porte la source du nouveau taux, ou n'en a pas ; celle du taux d'avant ne le fonde pas.
pub(crate) fn modifier(r: &mut Rubrique, m: &RubriqueModifiee) {
    if change_un_taux(m) {
        r.source = None;
    }
    macro_rules! si {
        ($($c:ident),*) => { $( if let Some(x) = &m.$c { r.$c = Some(x.clone()); } )* };
    }
    si!(famille, libelle, base, cet_si_depasse, composant_79, rempli_par, a_confirmer, source, note);
    // Un autre taux patronal remplace celui que les composants encaisses faisaient : ils ne disent plus la part.
    if let Some(t) = m.taux_pat {
        r.taux_pat = Some(t);
        r.composants_encaisses = None;
    }
    if let Some(t) = m.taux_sal {
        r.taux_sal = Some(t);
    }
    // Une part effacee : la rubrique n'a plus de part de ce cote (`Rubrique::taux_pat`, nul).
    for p in m.efface.iter().flatten() {
        match p {
            Part::TauxPat => {
                r.taux_pat = None;
                r.composants_encaisses = None;
            }
            Part::TauxSal => r.taux_sal = None,
        }
    }
    if let Some(c) = &m.composants {
        r.composants = Some(c.0.clone());
    }
    for (de, vers) in [(&m.composants_pat, &mut r.composants_pat), (&m.composants_sal, &mut r.composants_sal)] {
        if let Some(c) = de {
            *vers = Some(c.clone());
        }
    }
}

/// La couche change-t-elle une part de la rubrique : un taux, ses composants, ou une part effacee ?
fn change_un_taux(m: &RubriqueModifiee) -> bool {
    m.taux_pat.is_some() || m.taux_sal.is_some() || m.composants.is_some() || m.composants_pat.is_some() || m.composants_sal.is_some() || m.efface.iter().flatten().next().is_some()
}

/// Ce qu'une couche ecrit d'une modification s'ajoute a ce qu'une autre en ecrit (une couche de statut sur celle de sa
/// categorie).
pub(crate) fn par_dessus(base: &mut RubriqueModifiee, m: &RubriqueModifiee) {
    if change_un_taux(m) {
        base.source = None;
    }
    macro_rules! si {
        ($($c:ident),*) => { $( if m.$c.is_some() { base.$c = m.$c.clone(); } )* };
    }
    si!(famille, libelle, base, taux_pat, taux_sal, composants, composants_pat, composants_sal, cet_si_depasse, composant_79, rempli_par, a_confirmer, source, note);
    // La derniere couche dit chaque part : celle qu'elle pose n'est plus effacee, celle qu'elle efface n'est plus posee.
    let mut efface: Vec<Part> = base.efface.take().into_iter().flatten().collect();
    efface.retain(|p| !matches!((p, m.taux_pat.is_some(), m.taux_sal.is_some()), (Part::TauxPat, true, _) | (Part::TauxSal, _, true)));
    for p in m.efface.iter().flatten() {
        match p {
            Part::TauxPat => base.taux_pat = None,
            Part::TauxSal => base.taux_sal = None,
        }
        if !efface.contains(p) {
            efface.push(*p);
        }
    }
    base.efface = Some(efface).filter(|e| !e.is_empty());
}

/// Ce qu'une couche ecrit d'une cotisation de la DSN remplace ce qu'elle portait.
pub(crate) fn modifier_cotisation(c: &mut CotisationDsn, m: &CotisationModifiee) {
    if change_le_taux(m) {
        c.source = None;
    }
    if let Some(b) = &m.bloc78 {
        c.bloc78 = b.clone();
    }
    if let Some(t) = m.taux {
        c.taux = Some(crate::forme_bareme::TauxDate(t));
    }
    if m.efface.iter().flatten().any(|e| *e == crate::forme_bareme::CaseCotisation::Taux) {
        c.taux = None;
    }
    if let Some(x) = &m.composants {
        c.composants = Some(x.clone());
    }
    if let Some(x) = &m.base {
        c.base = Some(x.clone());
    }
    if let Some(x) = &m.base78 {
        c.base78 = x.clone();
    }
    if let Some(x) = &m.lignes {
        c.lignes = Some(x.clone());
    }
    if let Some(x) = &m.source {
        c.source = Some(x.clone());
    }
    if let Some(x) = &m.note {
        c.note = Some(x.clone());
    }
}

/// `change_un_taux`, pour une cotisation.
fn change_le_taux(m: &CotisationModifiee) -> bool {
    m.taux.is_some() || m.composants.is_some() || m.efface.iter().flatten().next().is_some()
}

/// `par_dessus`, pour une cotisation.
pub(crate) fn cotisation_par_dessus(base: &mut CotisationModifiee, m: &CotisationModifiee) {
    if change_le_taux(m) {
        base.source = None;
    }
    macro_rules! si {
        ($($c:ident),*) => { $( if m.$c.is_some() { base.$c = m.$c.clone(); } )* };
    }
    si!(bloc78, composants, base, base78, lignes, source, note);
    // La derniere couche dit le taux : celui qu'elle pose n'est plus efface, celui qu'elle efface n'est plus pose.
    if m.taux.is_some() {
        base.taux = m.taux;
        base.efface = None;
    }
    if m.efface.as_ref().is_some_and(|e| !e.is_empty()) {
        base.taux = None;
        base.efface = m.efface.clone();
    }
}

// ---------------------------------------------------------------- le statut

/// Le bareme applicable a ce statut, ou une erreur qui dit ce qui manque.
/// Trois issues : le statut du corps (on rend le bareme), une section
/// `par_statut` sans trou (ses sections remplacent celles du
/// corps), sinon un refus qui nomme tout ce qui bloque.
pub fn bareme_du_statut(mut bar: Pile, statut: Statut) -> R<Pile> {
    let statuts = bar.statuts.clone();
    if statuts.contains(&statut) {
        return Ok(bar);
    }

    let Some(section) = bar.par_statut.get(&statut).cloned() else {
        return Err(refus(
            format!(socle::du_logiciel!("Le barème {} ne sait pas payer ce statut."), annee(&bar)),
            format!(
                "Statut '{}' : le barème {} ne sait pas le calculer.\n  \
Il décrit les statuts {}. L'abattement de 30 % sur les taux \
(arrêté du 24/01/1975) ne vaut que pour les artistes, et il est \
cuit dans ces taux : s'en servir pour un autre statut donnerait \
des cotisations d'artiste à quelqu'un qui n'en est pas, sans que \
rien ne le signale.\n  \
Ajouter une section par_statut['{}'] au barème.",
                statut,
                annee(&bar),
                statuts.iter().map(Statut::as_str).collect::<Vec<_>>().join(", "),
                statut
            ),
        ));
    };

    let mut trous: Vec<String> = Vec::new();
    for r in section.rubriques_bulletin.iter().flatten() {
        if dit(&r.rempli_par).is_some() {
            continue;
        }
        if r.taux_pat.is_none() && r.taux_sal.is_none() && r.composants.as_deref().is_none_or(<[Taux]>::is_empty) {
            let pourquoi = match dit(&r.a_confirmer) {
                Some(a) => a,
                None => "taux absent",
            };
            trous.push(format!("{} ({})", r.id, pourquoi));
        }
    }
    if !trous.is_empty() {
        return Err(refus(
            format!("Le barème {} ne paie pas encore ce statut : des taux lui manquent.", annee(&bar)),
            format!(
                "Statut '{}', barème {} : refus de payer.\n  {} rubrique(s) sans taux :\n    - {}\n  \
Rien de tout cela ne se devine : un taux se relève dans un texte déposé, et entre avec sa source.",
                statut,
                annee(&bar),
                trous.len(),
                trous.join("\n    - ")
            ),
        ));
    }

    if let Some(r) = section.rubriques_bulletin {
        bar.rubriques_bulletin = r;
    }
    if let Some(c) = section.cotisations_dsn {
        bar.cotisations_dsn = c;
    }
    if section.reduction_generale.is_some() {
        bar.reduction_generale = section.reduction_generale;
    }
    bar.regime_local_alsace_moselle = Some(section.regime_local_alsace_moselle);
    Ok(bar)
}

// --------------------------------------------------- la nature du contrat

/// Le bareme du statut, avec la surcouche de la NATURE DU CONTRAT
/// (`par_nature`). Sans section, ou avec un taux qui manque, on REFUSE.
pub fn bareme_de_la_nature(bar: Pile, nat: &Nature) -> R<Pile> {
    let Some(section) = nat.bareme() else { return Ok(bar) };
    let nom = section.population();
    let Some(sec) = bar.par_nature.get(&section).cloned() else {
        return Err(refus(
            format!(socle::du_logiciel!("Le barème {} ne sait pas payer cette nature de contrat."), annee(&bar)),
            format!(
                "Contrat de nature '{}' : le barème {} n'a pas de section \
par_nature['{}'].\n  \
Le corps de ce barème décrit un INTERMITTENT : Congés \
Spectacles, chômage majoré, formation à 2 %, assiettes majorées \
pour congés. Un permanent n'a rien de tout cela, et il a en plus \
une mutuelle santé obligatoire. Le payer avec ce barème-là \
donnerait des cotisations fausses sans que rien ne le signale.",
                nat.cle,
                annee(&bar),
                nom
            ),
        ));
    };
    let mut trous: Vec<String> = sec
        .rubriques_ajoutees
        .iter()
        .flatten()
        .filter(|r| r.taux_pat.is_none() && r.taux_sal.is_none() && r.composants.as_deref().is_none_or(<[Taux]>::is_empty) && dit(&r.rempli_par).is_none())
        .map(|r| format!("rubriques_ajoutees[{}]", r.id))
        .collect();
    // Ce que la section dit encore « a confirmer ».
    trous.extend(sec.rubriques.iter().flatten().filter(|(_, m)| dit(&m.a_confirmer).is_some()).map(|(id, _)| format!("rubriques.{}", id)));
    trous.extend(sec.rubriques_ajoutees.iter().flatten().filter(|r| dit(&r.a_confirmer).is_some()).map(|r| format!("rubriques_ajoutees[{}]", r.id)));
    let mut uniques: Vec<String> = Vec::new();
    for t in trous {
        if !t.is_empty() && !uniques.contains(&t) {
            uniques.push(t);
        }
    }
    if !uniques.is_empty() {
        return Err(refus(
            format!("Le barème {} ne paie pas encore cette nature de contrat : des taux lui manquent.", annee(&bar)),
            format!(
                "Contrat de nature '{}', barème {}, section par_nature['{}'] : refus de payer.\n  À remplir : {}\n  \
Un taux se relève dans un texte déposé et entre avec sa source ; il ne se devine pas.",
                nat.cle,
                annee(&bar),
                nom,
                uniques.join(", ")
            ),
        ));
    }
    Ok(empiler(
        bar,
        Couche {
            retirees: sec.rubriques_retirees.as_deref(),
            rubriques: sec.rubriques.as_ref(),
            ajoutees: sec.rubriques_ajoutees.as_deref(),
            cotisations_dsn: sec.cotisations_dsn.as_ref(),
            prevoyance_retraite_supp: sec.cotisation_prevoyance_retraite_supp.as_ref(),
            sante_patronale: sec.cotisation_sante_patronale.as_ref(),
            majoration_conges_115: sec.majoration_conges_115,
            majoration_conges_110: sec.majoration_conges_110,
            reduction_generale: sec.reduction_generale.as_ref(),
        },
    ))
}

/// Le bareme de la nature, avec ce qu'elle change pour le seul statut du salarie (`par_nature.<nature>.par_statut`,
/// `forme_bareme::CoucheStatutDeLaNature`) : ses rubriques et ses cotisations de la DSN modifiees par-dessus la nature.
/// L'artiste en CDI cotise aux taux abattus de 30 % que la nature, ecrite pour tous, remplacerait (arrete du 24/01/1975,
/// art. 1 ; « Les taux reduits s'appliquent sur l'ensemble des remunerations »,
/// `atelier/reference/sources/urssaf-taux-reduits-artistes/`). Sans section pour ce statut, la nature seule. Chaque
/// cotisation qu'elle modifie est une de la nature, verifie a la lecture du socle (`modifications_qui_nomment`).
pub fn bareme_du_statut_dans_la_nature(mut bar: Pile, nat: &Nature, statut: Statut) -> Pile {
    let Some(sec) = nat.bareme().and_then(|n| bar.par_nature.get(&n)).and_then(|n| n.par_statut.as_ref()).and_then(|p| p.get(&statut)).cloned() else {
        return bar;
    };
    for r in &mut bar.rubriques_bulletin {
        if let Some(m) = sec.rubriques.as_ref().and_then(|mods| mods.get(&r.id)) {
            modifier(r, m);
        }
    }
    for c in &mut bar.cotisations_dsn {
        let mods: Vec<&CotisationModifiee> = sec.cotisations_dsn.iter().flatten().filter(|(cle, _)| cle.nomme(c)).map(|(_, m)| m).collect();
        for m in mods {
            modifier_cotisation(c, m);
        }
    }
    bar
}

/// LA CONTRIBUTION CPF-CDD d'un contrat qui l'ouvre (`cpf_cdd::ouvre_cpf_cdd` :
/// un CDD de droit commun, ni saisonnier, ni CDDU, ni contrat aide) : la section `cpf_cdd` de la nature du contrat
/// (`par_nature.<nature>.cpf_cdd`) ajoute son taux comme un composant de la rubrique qu'elle nomme (« Formation
/// professionnelle ») et sa cotisation au nominatif (129). Le
/// taux vient du texte (C. trav. L. 6331-6, 1 %), cite par la section. Une nature sans section, pour un contrat qui
/// ouvre la contribution : refus (regle 1).
pub fn bareme_cpf_cdd(mut bar: Pile, nat: &Nature, cpf_cdd: bool) -> R<Pile> {
    if !cpf_cdd {
        return Ok(bar);
    }
    // Une nature sans section de bareme n'en a pas non plus pour la contribution.
    let nom = match nat.bareme() {
        Some(n) => n.population(),
        None => "(sans section de barème)",
    };
    let Some(sec) = nat.bareme().and_then(|n| bar.par_nature.get(&n)).and_then(|n| n.cpf_cdd.clone()) else {
        return Err(refus(
            format!(socle::du_logiciel!("Le barème {} ne porte pas la contribution formation d'un CDD."), annee(&bar)),
            format!(
                "Contrat de nature '{}' : il ouvre la contribution CPF-CDD (code du travail L. 6331-6), et le barème {} n'a pas de \
section par_nature['{}'].cpf_cdd qui dise son taux et sa cotisation. Rien n'est calculé.",
                nat.cle,
                annee(&bar),
                nom
            ),
        ));
    };
    let incomplet = |cle: &str, lu: &str| socle::echec::a_la_cle(socle::du_logiciel!("Le barème de l'année est incomplet."), cle, lu);
    let r = bar
        .rubriques_bulletin
        .iter_mut()
        .find(|r| r.id == sec.rubrique)
        .ok_or_else(|| incomplet(&format!("par_nature.{}.cpf_cdd.rubrique", nom), sec.rubrique.as_str()))?;
    if r.composants.as_deref().is_none_or(<[Taux]>::is_empty) {
        let premier = r.taux_pat.ok_or_else(|| incomplet(&format!("rubriques_bulletin[{}].taux_pat", sec.rubrique), ""))?.0;
        r.composants = Some(vec![premier]);
    }
    let composants = r.composants.get_or_insert_with(Vec::new);
    composants.push(sec.taux);
    let total: Taux = composants.iter().copied().sum();
    // La somme affichee, au millieme comme les composants du bareme (0,30 + 0,016 + 0,55 + 1,0 = 1,866), la moitie
    // loin de zero.
    r.taux_pat = Some(TauxDate(total.loin_de_zero(3)));
    bar.cotisations_dsn.push(sec.cotisation_dsn);
    Ok(bar)
}

/// LA MAJORATION DU CHOMAGE QUE LE CONTRAT NE DOIT PAS (`majoration_chomage::due` : un CDD d'usage de plus de trois mois).
/// Le bareme la porte sur le corps (`majoration_chomage_cddu` : la ligne du bulletin, son taux, sa cotisation 041) ; un
/// contrat qui ne la doit pas paie la ligne sans elle et ne declare pas la cotisation. Une pile qui ne la porte pas (un
/// permanent) n'a rien a retirer.
pub fn bareme_majoration_chomage(mut bar: Pile, due: bool) -> R<Pile> {
    let Some(sec) = bar.majoration_chomage_cddu.clone() else { return Ok(bar) };
    let porte = bar.cotisations_dsn.iter().any(|c| c.code81 == Some(sec.code81));
    if due || !porte {
        return Ok(bar);
    }
    let r = bar.rubriques_bulletin.iter_mut().find(|r| r.id == sec.rubrique).ok_or_else(|| {
        socle::echec::a_la_cle(socle::du_logiciel!("Le barème de l'année est incomplet."), "majoration_chomage_cddu.rubrique", &sec.rubrique)
    })?;
    let avant = r.taux_pat.ok_or_else(|| socle::fichiers::absent("taux_pat"))?.0;
    r.taux_pat = Some(TauxDate(courte(avant - sec.taux)));
    bar.cotisations_dsn.retain(|c| c.code81 != Some(sec.code81));
    Ok(bar)
}

/// LE CHOMAGE DU CDD D'USAGE HORS DES ANNEXES (`caisse_conges::cddu_hors_des_annexes` : le technicien en CDDU que la
/// liste de l'annexe 8 de la convention ne nomme pas). Le corps paie le chomage des annexes 8 et 10 (4 % + 5 % patronal,
/// 2,40 % salarial, la majoration du CDDU court, a France Travail) ; ce contrat paie celui du reglement general, a
/// l'Urssaf (`chomage_hors_des_annexes` du bareme : la ligne du chomage, les cotisations 040, 048 et 041 des annexes
/// retirees, 040 et 048 de l'Urssaf ajoutees, la part chomage de la reduction generale a l'Urssaf et ses CTP 668 et
/// 669). Les textes : `atelier/reference/sources/cddu-hors-annexe8/LISEZ-MOI.md`. Sans section : refus, pour ce
/// contrat seul.
pub fn bareme_chomage_hors_des_annexes(mut bar: Pile, hors_des_annexes: bool) -> R<Pile> {
    if !hors_des_annexes {
        return Ok(bar);
    }
    let Some(sec) = bar.chomage_hors_des_annexes.clone() else {
        return Err(refus(
            format!(
                socle::du_logiciel!("Le barème {} ne sait pas payer le CDD d'usage d'un technicien que la liste de l'annexe 8 de la convention ne nomme pas."),
                annee(&bar)
            ),
            format!(
                "Barème {} : pas de section chomage_hors_des_annexes. Ce contrat n'est pas \
de l'annexe 8 (art. 1er, § 2) : son chômage est celui du règlement général (4 %, à l'Urssaf), pas celui des annexes \
(9 % patronal, 2,40 % salarial, à France Travail). Le payer comme le corps le décrit donnerait un chômage faux. Refus.",
                annee(&bar)
            ),
        ));
    };
    bar = empiler(
        bar,
        Couche {
            retirees: None,
            rubriques: Some(&sec.rubriques),
            ajoutees: None,
            cotisations_dsn: None,
            prevoyance_retraite_supp: None,
            sante_patronale: None,
            majoration_conges_115: None,
            majoration_conges_110: None,
            reduction_generale: Some(&sec.reduction_generale),
        },
    );
    bar.cotisations_dsn.retain(|c| !c.code81.is_some_and(|code| sec.cotisations_dsn_retirees.contains(&code)));
    for c in &sec.cotisations_dsn_ajoutees {
        // Dans l'ordre des blocs 78 : avant le premier bloc de type superieur.
        match bar.cotisations_dsn.iter().position(|x| x.bloc78 > c.bloc78) {
            Some(i) => bar.cotisations_dsn.insert(i, c.clone()),
            None => bar.cotisations_dsn.push(c.clone()),
        }
    }
    Ok(bar)
}

/// LA TAXE D'APPRENTISSAGE NON DUE. Quand la fiche Employeur dit un motif de non-assujettissement
/// (table MNATA, `taxe_apprentissage_motif_non_assujettissement`) qui vaut pour la periode d'emploi `fin`
/// (`apprentissage::taxe_apprentissage_non_due_au_mois`), la taxe n'est pas due : C. trav. L. 6241-1, I et III, dit
/// qui la doit et qui n'en est « pas redevable ». Une taxe que l'employeur ne doit pas ne se calcule pas : la ligne du
/// bulletin qui la porte (`"taxe_apprentissage": true` dans le bareme, part principale et solde) et sa cotisation
/// individuelle (81.001 = 130, « Part principale de la taxe d'apprentissage », norme DSN, bloc 81) sortent de la pile ;
/// le bordereau retire ses CTP 992 et 993 par la meme decision (`dsn::lignes_bordereau`) : le bulletin, le nominatif
/// et le bordereau disent la meme taxe. Un motif qui
/// vaut, et une pile sans ligne marquee : refus (regle 1), plutot qu'une taxe qu'on garderait sans le dire.
pub fn bareme_taxe_apprentissage(mut bar: Pile, ent: &ChampsEntreprise, fin: Option<&Jour>) -> R<Pile> {
    let Some(fin) = fin else { return Ok(bar) };
    if !crate::apprentissage::taxe_apprentissage_non_due_au_mois(ent, fin.mois_civil())? {
        return Ok(bar);
    }
    let avant = bar.rubriques_bulletin.len();
    bar.rubriques_bulletin.retain(|r| r.taxe_apprentissage != Some(true));
    if bar.rubriques_bulletin.len() == avant {
        return Err(refus(
            format!(socle::du_logiciel!("Le barème {} ne sait pas retirer la taxe d'apprentissage du bulletin."), annee(&bar)),
            format!(
                "La fiche Employeur dit la compagnie non assujettie à la taxe d'apprentissage pour {} (motif MNATA), et le barème {} n'a aucune ligne marquée \"taxe_apprentissage\": true : le moteur ne sait pas quelle ligne retirer du bulletin. Marquer la ligne de la taxe dans le barème. Rien n'est calculé.",
                fin.mois_civil().mm_aaaa(),
                annee(&bar)
            ),
        ));
    }
    bar.cotisations_dsn.retain(|c| c.code81 != Some(CodeCotisation81::TaxeDApprentissage));
    Ok(bar)
}

/// LA PAIE D'UN APPRENTI SOUS ONZE SALARIES : ni contribution a la formation professionnelle (« Les rémunérations versées
/// aux apprentis sont exonérées de cette contribution. », C. trav. L. 6331-1, al. 1), ni taxe d'apprentissage (« les
/// rémunérations dues aux apprentis par les employeurs de moins de onze salariés [...] sont exonérées de la taxe
/// d'apprentissage. », L. 6241-1-1, I ;
/// `atelier/reference/sources/apprentissage-et-stages/legi-apprentissage-et-professionnalisation-20261222.txt`) : leurs lignes
/// du bulletin et leurs cotisations individuelles (128, 130) sortent de la pile, et le bordereau les suit. A partir de
/// onze, les deux sont dues.
fn bareme_apprenti(mut bar: Pile, ent: &EntrepriseLue, apprenti: bool) -> Pile {
    if !apprenti || ent.effectifs.onze(bar.annee) {
        return bar;
    }
    bar.rubriques_bulletin.retain(|r| r.taxe_apprentissage != Some(true) && r.id != crate::forme_bareme::AUTRES_4);
    bar.cotisations_dsn.retain(|c| !matches!(c.code81, Some(CodeCotisation81::TaxeDApprentissage | CodeCotisation81::FormationProfessionnelle)));
    bar
}

/// LA PAIE D'UN STAGIAIRE, sur ce qui depasse la franchise de sa gratification : la maladie, les allocations familiales, la
/// vieillesse, l'AT/MP, la solidarite pour l'autonomie, le FNAL, la CSG et la CRDS, aux taux du cas general (« les cotisations
/// et contributions sont calculées sur la différence entre ces 2 montants » ; « Les cotisations de retraite complémentaire […] ne
/// sont pas dues » : Urssaf, « Accueillir un stagiaire étudiant »,
/// `atelier/reference/sources/apprentissage-et-stages/urssaf-accueillir-un-stagiaire-etudiant-20260612.txt`). Ni reduction
/// generale ni taux reduit : un stagiaire n'est pas un salarie de L. 241-13. La CSG se calcule sur 98,25 % de l'excedent, comme
/// tout revenu d'activite (CSS L. 136-2, I, 1° : « une réduction représentative de frais professionnels fixée à 1,75 % »,
/// `code-de-la-securite-sociale/articles-20261102.md`) ; la meme page de l'Urssaf dit « 97% » pour le CTP 260, et la loi l'emporte. Tout le reste sort de la pile : retraite
/// complementaire, chomage, AGS, dialogue social, formation, taxe d'apprentissage, prevoyance, sante, convention.
fn bareme_du_stage(mut bar: Pile) -> R<Pile> {
    use crate::forme_bareme as f;
    use CodeCotisation81 as C;
    let gardees = [&f::MALADIE, &f::ATMP, &f::VIEIL_PLAF, &f::VIEIL_DEPLAF, &f::ALLOCATIONS_FAMILIALES, &f::AUTRES_1, &f::AUTRES_2, &f::CSG_DED, &f::CSG_CRDS_ND];
    bar.rubriques_bulletin.retain(|r| gardees.contains(&&r.id));
    for r in bar.rubriques_bulletin.iter_mut() {
        // Le taux plein : son complement s'ajoute toujours.
        if let Some(c) = r.complement.as_mut() {
            c.seuil_smic = None;
        }
        // La solidarite pour l'autonomie, sans le dialogue social : le premier des deux composants de la ligne.
        if r.id == f::AUTRES_1 {
            let Some([autonomie, _]) = r.composants.as_deref() else {
                return Err(socle::echec::livree(&crate::contexte::BAREME, "par_nature.permanent.rubriques.autres_1.composants"));
            };
            let autonomie = *autonomie;
            r.libelle = Some("Autonomie".to_string());
            r.taux_pat = Some(TauxDate(autonomie));
            r.composants = Some(vec![autonomie]);
            r.codes81 = Some(vec![C::SolidariteAutonomie]);
        }
    }
    bar.cotisations_dsn.retain(|c| {
        matches!(
            c.code81,
            Some(C::Fnal | C::AllocationsFamiliales | C::AssuranceMaladie | C::ComplementAllocationsFamiliales | C::ComplementAssuranceMaladie | C::Csg | C::Crds)
        )
    });
    for c in bar.cotisations_dsn.iter_mut() {
        c.seuil_smic = None;
    }
    bar.contributions_conventionnelles = None;
    bar.reduction_generale = None;
    Ok(bar)
}

/// LA TAXE D'APPRENTISSAGE EN ALSACE-MOSELLE : « ce taux est fixé à 0,44 % pour les établissements situés dans les
/// départements du Bas-Rhin, du Haut-Rhin et de la Moselle » (C. trav. L. 6241-1-1, II, al. 2,
/// atelier/reference/sources/code-du-travail/articles-20261110.md l. 675), et « Le solde de la taxe d’apprentissage
/// n’est pas dû dans ces départements » (guide Urssaf du 12/03/2026, l. 276). Pour un salarie de l'etablissement de la
/// zone (`alsace_moselle`), la ligne du bulletin qui porte la taxe (`"taxe_apprentissage": true`, part principale et
/// solde) et sa cotisation individuelle (81.001 = 130, que le CTP 993 reprend : table d'equivalence Urssaf, l. 1756)
/// prennent le taux unique du bareme (`taxe_apprentissage_alsace_moselle`). Une pile sans la taxe (non due :
/// `bareme_taxe_apprentissage`) n'a rien a changer ; une taxe en zone sans taux du bareme refuse (regle 1).
pub fn bareme_taxe_apprentissage_en_zone(mut bar: Pile, ent: &ChampsEntreprise, sal: &SalarieDuContrat) -> R<Pile> {
    if !alsace_moselle(ent, sal) {
        return Ok(bar);
    }
    let est_la_taxe = |c: &CotisationDsn| c.code81 == Some(CodeCotisation81::TaxeDApprentissage);
    let portee = bar.rubriques_bulletin.iter().any(|r| r.taxe_apprentissage == Some(true)) || bar.cotisations_dsn.iter().any(est_la_taxe);
    if !portee {
        return Ok(bar);
    }
    let Some(zone) = bar.taxe_apprentissage_alsace_moselle.clone() else {
        return Err(refus(
            socle::du_logiciel!("Le barème de l'année ne porte pas le taux de la taxe d'apprentissage d'Alsace-Moselle."),
            format!(
                "Barème {} : le salarié travaille dans un établissement du Bas-Rhin, du Haut-Rhin ou de la Moselle, et le \
barème ne porte pas le taux de la taxe d'apprentissage de ces départements (`taxe_apprentissage_alsace_moselle`, C. trav. \
L. 6241-1-1, II). Rien n'est calculé.",
                annee(&bar)
            ),
        ));
    };
    // La ligne prend le taux de la zone avec son texte : la citation du taux hors zone ne la fonde plus.
    for r in bar.rubriques_bulletin.iter_mut().filter(|r| r.taxe_apprentissage == Some(true)) {
        r.taux_pat = Some(TauxDate(zone.taux));
        r.composants = None;
        r.source = zone.source.clone();
        r.note = zone.note.clone();
    }
    for c in bar.cotisations_dsn.iter_mut().filter(|c| est_la_taxe(c)) {
        c.taux = Some(TauxDate(zone.taux));
        c.composants = None;
        c.source = zone.source.clone();
        c.note = zone.note.clone();
    }
    Ok(bar)
}

/// Ce qu'une section de surcouche change aux rubriques du bulletin et au reste de la pile (`empiler`).
struct Couche<'a> {
    retirees: Option<&'a [IdDeCotisation]>,
    rubriques: Option<&'a BTreeMap<IdDeCotisation, RubriqueModifiee>>,
    ajoutees: Option<&'a [Rubrique]>,
    cotisations_dsn: Option<&'a Vec<CotisationDsn>>,
    prevoyance_retraite_supp: Option<&'a CotisationSupplementaire>,
    sante_patronale: Option<&'a CotisationSupplementaire>,
    majoration_conges_115: Option<socle::grandeurs::Coefficient>,
    majoration_conges_110: Option<socle::grandeurs::Coefficient>,
    reduction_generale: Option<&'a ParametresDeLaReduction>,
}

/// Applique une section de surcouche sur les rubriques du bulletin :
/// remplacer par identifiant, retirer, ajouter apres une rubrique nommee.
fn empiler(mut bar: Pile, sec: Couche) -> Pile {
    if let Some(retirees) = sec.retirees {
        bar.rubriques_bulletin.retain(|r| !retirees.contains(&r.id));
    }
    for r in &mut bar.rubriques_bulletin {
        if let Some(m) = sec.rubriques.and_then(|mods| mods.get(&r.id)) {
            modifier(r, m);
        }
    }
    for a in sec.ajoutees.into_iter().flatten() {
        let mut a = a.clone();
        let i = a.apres.take().and_then(|apres| rang(&bar.rubriques_bulletin, &apres));
        insere(&mut bar.rubriques_bulletin, i, a);
    }
    if let Some(c) = sec.cotisations_dsn {
        bar.cotisations_dsn = c.clone();
    }
    if let Some(c) = sec.prevoyance_retraite_supp {
        bar.cotisation_prevoyance_retraite_supp = Some(c.clone());
    }
    if let Some(c) = sec.sante_patronale {
        bar.cotisation_sante_patronale = Some(c.clone());
    }
    if let Some(m) = sec.majoration_conges_115 {
        bar.majoration_conges_115 = m;
    }
    if let Some(m) = sec.majoration_conges_110 {
        bar.majoration_conges_110 = m;
    }
    if let Some(s) = sec.reduction_generale {
        reduction_par_dessus(bar.reduction_generale.get_or_insert_with(ParametresDeLaReduction::default), s);
    }
    bar
}

/// Ce qu'une couche ecrit de la reduction generale complete ce qu'elle portait, champ par champ, sa section `dsn`
/// comprise : elle ne la remplace pas.
pub(crate) fn reduction_par_dessus(rg: &mut ParametresDeLaReduction, s: &ParametresDeLaReduction) {
    macro_rules! si {
        ($($c:ident),*) => { $( if s.$c.is_some() { rg.$c = s.$c.clone(); } )* };
    }
    si!(verifie, formule, tmin, tdelta, puissance, t, plafond_smic, smic_horaire_reference, imputation, majoration_caisse_conges, statuts, source, note);
    if let Some(d) = &s.dsn {
        let r = rg.dsn.get_or_insert_with(Default::default);
        macro_rules! si_dsn {
            ($($c:ident),*) => { $( if d.$c.is_some() { r.$c = d.$c.clone(); } )* };
        }
        si_dsn!(code81_urssaf, code81_chomage, code81_retraite, ctp, ctp_regularisation, qualifiant, cle_total_chomage, cle_total_urssaf, source, note);
    }
}

// ------------------------------------------------------------ les cadres

/// S21.G00.40.003 = 01 : cadre au sens de la retraite complementaire.
pub fn est_cadre(sal: &ChampsSalarie) -> bool {
    sal.statut_categoriel_rc.dite() == Some(&StatutCategorielRc::Cadre)
}

/// Le salarie travaille-t-il dans le Bas-Rhin, le Haut-Rhin ou la Moselle ?
/// Le code postal de SON etablissement, sinon celui de l'entreprise.
pub fn alsace_moselle(ent: &ChampsEntreprise, sal: &SalarieDuContrat) -> bool {
    etablissement_en_alsace_moselle(ent, sal.etablissement.as_ref())
}

/// L'etablissement `nic` est-il dans le Bas-Rhin, le Haut-Rhin ou la Moselle ? Le siege (`nic` vide, ou celui du siege)
/// se lit a l'adresse de la fiche, meme si la liste des etablissements le porte aussi ; un autre etablissement
/// (`ChampsEntreprise::etablissement`) a son code postal, sinon celui de l'entreprise.
pub fn etablissement_en_alsace_moselle(ent: &ChampsEntreprise, nic: Option<&Nic>) -> bool {
    let autre = nic.and_then(|n| ent.etablissement(n)).and_then(|e| e.code_postal.remplie());
    en_alsace_moselle(autre.or(ent.code_postal.portee()))
}

/// La ligne mutuelle retiree du bulletin.
fn sans_mutuelle(mut bar: Pile) -> Pile {
    bar.rubriques_bulletin.retain(|r| r.id != MUTUELLE);
    bar
}

/// Pose la cotisation de la mutuelle sur sa rubrique ; `source` : le texte qui fixe son taux, aucun quand c'est celui du
/// contrat de la compagnie.
fn poser_mutuelle(mut bar: Pile, base: Option<Assiette>, total: Taux, pat: Coefficient, libelle: Option<&str>, source: Option<Fondement>) -> Pile {
    for r in bar.rubriques_bulletin.iter_mut().filter(|r| r.id == MUTUELLE) {
        if let Some(b) = base {
            r.base = Some(b);
        }
        r.taux_pat = Some(TauxDate((total * pat).au_pair(4)));
        r.taux_sal = Some((total - total * pat).au_pair(4));
        r.source = source.clone();
        if let Some(l) = libelle {
            r.libelle = Some(l.to_string());
        }
    }
    bar
}

/// Ce que la convention fait de la ligne mutuelle.
pub(crate) enum Mutuelle {
    Sans,
    /// `total` : la cotisation, en % du plafond mensuel ; `pat` : la part de l'employeur ; `source` : le texte du taux.
    Pose { base: Assiette, total: Taux, pat: Coefficient, source: Option<Fondement>, sous_un_minimum: Option<Avis> },
}

/// Le champ de la fiche Employeur qui dit ce que le contrat de sante de la compagnie fait d'un mois entierement suspendu
/// sans indemnisation, hors de la 3090 (`logiciel/donnees/champs-base.json`, `atelier/docs/ARCHITECTURE.md`) : « suspendue » (les
/// garanties sont suspendues, rien sur la paie), « maintenue » (garanties et cotisations maintenues sur la paie).
pub const SANTE_SUSPENSION: crate::fiche::CasePieceEntreprise = crate::fiche::CasePieceEntreprise::SanteSuspensionNonIndemnisee;
pub const SANTE_SUSPENSION_SUSPENDUE: &str = "suspendue";

/// La garantie sante est-elle sans objet ce mois-la pour la fiche `sal` que la paie lit : une dispense
/// (`sante_dispense`), ou un mois entierement suspendu sans indemnisation (`SalarieDuContrat::sante_suspendue`) : le bareme pose alors la
/// paie sans mutuelle (`bareme_sante`), et la DSN ne rattache pas le salarie a l'adhesion sante ce mois-la
/// (`dsn::affiliations_du_permanent`), comme pour une dispense.
pub fn sans_sante(sal: &SalarieDuContrat, au_mois: &AuMois) -> bool {
    sal.permanent.ouvrir(au_mois).sante_dispense.remplie().is_some() || sal.sante_suspendue.as_deref().is_some_and(|s| !s.is_empty())
}

/// La cotisation globale minimale des frais de sante d'un permanent (% du
/// PMSS, salarie seul) que la convention impose a cette date, et d'ou elle
/// vient -- ou `(None, "")` quand la convention n'en fixe pas.
pub fn minimum_sante(ent: &ChampsEntreprise, jour: Option<&Jour>) -> R<Option<prevoyance::MinimumDeSante>> {
    prevoyance::minimum_sante(ent, jour)
}

/// Le niveau souscrit cotise sous le minimum de la convention (accord du 19/07/2024, art. 13) : ce que la paie en dit ;
/// `None` : il l'atteint, ou elle n'en fixe pas.
fn niveau_sous_le_minimum(ent: &ChampsEntreprise, niveau: &crate::forme_bareme::NiveauDeGarantie, assure: Taux, fin: Option<&Jour>) -> R<Option<Avis>> {
    let Some(m) = minimum_sante(ent, fin)?.filter(|m| assure < m.taux) else { return Ok(None) };
    let avis = Avis::avertir(
        dit!("Complémentaire santé au niveau {} : {} du plafond, votre convention en veut au moins {}.", niveau, socle::texte::pourcent(assure), socle::texte::pourcent(m.taux)),
        &m.source,
    );
    Ok(Some(avis.en_detail(crate::detail!("Le bon niveau est sur son bulletin d'adhésion. Ce minimum : {}.", m.origine))))
}

/// D'OU VIENT LA COMPLEMENTAIRE SANTE D'UN SALARIE AU MOIS sous la convention de la fiche Employeur `ent`, quand ce
/// n'est pas un niveau dit sur sa fiche, dans l'ordre ou `bareme_sante` les lit : le regime de la branche
/// (`sante_conventionnelle`) ou le contrat de la compagnie. `None` : la 3090, dont le niveau se lit sur le bulletin
/// d'adhesion du salarie (`sante_svp`), ou une compagnie qui n'a pas dit sa convention.
pub fn sante_hors_fiche(ent: &ChampsEntreprise) -> R<Option<String>> {
    let Some(idcc) = ent.idcc.dite() else {
        return Ok(None);
    };
    if prevoyance::a_un_regime_de_sante(ent)? {
        return Ok(Some(format!(
            concat!("Sa complémentaire santé est le régime de la convention {} : le taux est celui de la branche, et la part de l'employeur se dit dans ", crate::page!(Employeur), ", « Santé des permanents ». Une dispense se dit ci-dessous."),
            idcc
        )));
    }
    if *idcc == IDCC_3090 {
        return Ok(None);
    }
    Ok(Some(format!(
        concat!("Sa complémentaire santé est le contrat de la compagnie (la convention {} n'a pas de régime de santé à elle) : son taux et la part de l'employeur se disent dans ", crate::page!(Employeur), ", « Santé des permanents ». Une dispense se dit ci-dessous."),
        idcc
    )))
}

/// LES AYANTS DROIT D'UNE AFFILIATION A LA SANTE, que son niveau couvre avec le salarie : son conjoint, ou non, et le
/// nombre de ses enfants. La cotisation les compte (`bareme_sante` : le taux de l'assure, plus celui du conjoint, plus
/// celui d'un enfant par enfant), et la DSN les declare quand ils y entrent : 70.008 « Nombre d'ayants-droit conjoint /
/// concubin », 70.011 « Nombre d'enfants ayants-droit » (`atelier/reference/norme-dsn/texte/bloc-S21.G00.70.txt`
/// l. 31-36, 68-73 ; `declarations::dsn::option_retenue`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AyantsDroit {
    pub conjoint: bool,
    pub enfants: usize,
}

impl AyantsDroit {
    /// Le niveau couvre-t-il quelqu'un avec le salarie : son conjoint, ou un enfant au moins ?
    pub fn famille(&self) -> bool {
        self.conjoint || self.enfants > 0
    }
}

/// LES AYANTS DROIT QUE DIT LA COMPLEMENTAIRE SANTE `choix` DE LA FICHE DU SALARIE `sal` (`sante_svp`), lus une fois pour
/// la cotisation et la DSN : seule sa fiche sait qui le contrat couvre avec lui, et elle le dit meme a non ou a zero ; une
/// case qu'elle ne dit pas refuse en la nommant.
pub fn ayants_droit(sal: &SalarieDuContrat, choix: &crate::fiche::SanteSvp) -> R<AyantsDroit> {
    let a_dire = |case: crate::fiche::CaseSanteSvp, quoi: &str| {
        let nom = nom_du_salarie(sal);
        CaseARemplir::du_salarie(&sal.id, &nom, crate::fiche::CasePieceSalarie::SanteSvp).a_la_case(case).refus(
            socle::echec::Classe::Manque,
            format!("{} : sa complémentaire santé ne dit pas {} (même à non ou à zéro) : son bulletin d'adhésion le dit.", nom, quoi),
        )
    };
    let conjoint = *choix.conjoint.dite().ok_or_else(|| a_dire(crate::fiche::CaseSanteSvp::Conjoint, "si son conjoint est couvert"))?;
    let enfants = *choix.enfants.dite().ok_or_else(|| a_dire(crate::fiche::CaseSanteSvp::Enfants, "combien d'enfants sont couverts"))?;
    Ok(AyantsDroit { conjoint, enfants })
}

/// La complementaire sante d'un permanent, selon SON contrat a lui.
pub fn bareme_sante(mut bar: Pile, ent: &ChampsEntreprise, sal: &SalarieDuContrat, nat: Option<&Nature>, fin: Option<&Jour>) -> R<Pile> {
    let Some(au_mois) = nat.and_then(|n| n.au_mois()) else {
        return Ok(bar);
    };
    let au_mois = &au_mois;
    match prevoyance::sante_conventionnelle(ent, sal, au_mois, fin)? {
        Some(Mutuelle::Sans) => return Ok(sans_mutuelle(bar)),
        Some(Mutuelle::Pose { base, total, pat, source, sous_un_minimum }) => {
            bar.sous_un_minimum.extend(sous_un_minimum);
            return Ok(poser_mutuelle(bar, Some(base), total, pat, Some("Complémentaire santé conventionnelle"), source))
        }
        None => {}
    }
    if let Some(idcc) = ent.idcc.dite().filter(|i| **i != IDCC_3090) {
        // Une convention sans regime de sante a elle : le contrat de l'entreprise.
        let choix = ent.permanent.ouvrir(au_mois).sante_permanents.dite();
        let Some(taux_contrat) = choix.and_then(|c| c.taux_contrat.dite()) else {
            return Err(CaseARemplir::de_l_entreprise(crate::fiche::CasePieceEntreprise::SantePermanents).refus(
                socle::echec::Classe::Manque,
                format!(
                    "{} : sa complémentaire santé ne se calcule pas encore. Un salarié au mois y est affilié \
d'office (article L911-7 du code de la sécurité sociale), et la convention {} n'a pas de régime de santé à elle : \
c'est le contrat de la compagnie qui fixe la cotisation. Il manque le taux du contrat (en % du plafond mensuel, pour le \
salarié seul) et la part de l'employeur.",
                    nom_du_salarie(sal),
                    idcc
                ),
            ));
        };
        if sans_sante(sal, au_mois) {
            return Ok(sans_mutuelle(bar));
        }
        let total: Taux = *taux_contrat;
        let pp = choix.and_then(|c| c.part_patronale.dite());
        let legale = bar.sante_obligatoire.as_ref().ok_or_else(|| socle::fichiers::absent("sante_obligatoire"))?;
        let (minimum, source) = (legale.part_employeur_minimum, &legale.source.clone());
        let Some(pp) = pp else {
            return Err(socle::refus!(
                "Fiche Employeur, « Santé des permanents », part employeur : à remplir (au moins {} %, art. L911-7 du \
code de la Sécurité sociale) ; elle est sur le contrat de complémentaire santé de la compagnie.",
                socle::grandeurs::ecrit::texte::dit(minimum)
            ));
        };
        let part: Taux = *pp;
        if part > Taux::CENT_POUR_CENT {
            return Err(socle::refus!("Fiche Employeur, « Santé des permanents », part employeur {} % : pas plus de 100.", socle::texte::virgule(part)));
        }
        if part < minimum {
            bar.sous_un_minimum.push(Avis::avertir(
                dit!("La compagnie paie {} % de la complémentaire santé, la loi lui en demande au moins {} % (fiche Employeur).", socle::texte::virgule(part), socle::texte::virgule(minimum)),
                texte_de(source, &socle::fichiers::CheminRelatif::du_moteur("bareme.json"), "sante_obligatoire")?,
            ));
        }
        return Ok(poser_mutuelle(bar, Some(Assiette::PssPeriode), total, part.en_coefficient(), Some("Complémentaire santé (contrat de l'entreprise)"), None));
    }
    // La dispense d'un permanent 3090 : l'accord du 19/07/2024 (art. 9.1, 9.2,
    // `atelier/reference/sources/kali-3090-accord-sante-permanents-20240719-20261011.md`) rend l'adhesion obligatoire
    // « sous reserve des cas de dispenses facultatives visees a l'article 9.2.1 et des cas de dispenses de droit visees
    // a l'article 9.2.2 » ; le salarie dispense n'adhere pas au contrat collectif : pas de mutuelle, et la DSN ne le
    // rattache pas a la sante (`dsn::affiliations_du_permanent`). Ses bornes sont deja lues
    // (`calcul::dispense_de_la_periode`). Un mois entierement suspendu sans indemnisation suspend les garanties (art. 4.2 :
    // `calcul::sante_de_la_suspension`) : pas de mutuelle non plus (`calcul::sans_sante`).
    if sans_sante(sal, au_mois) {
        return Ok(sans_mutuelle(bar));
    }
    let releve = nat
        .and_then(|n| n.bareme())
        .and_then(|b| bar.par_nature.get(&b))
        .and_then(|s| s.rubriques_ajoutees.as_ref()?.iter().find(|r| r.id == MUTUELLE))
        .and_then(|r| r.releve_svp_sante.clone());
    let Some(releve) = releve.filter(|r| !r.niveaux.is_empty()) else {
        return Ok(bar);
    };
    let choix = sal.permanent.ouvrir(au_mois).sante_svp.dite();
    let Some((choix, niveau, taux)) = choix.and_then(|c| {
        let niveau = c.niveau.dite()?;
        releve.niveaux.get(niveau).map(|t| (c, niveau, t))
    }) else {
        let nom = nom_du_salarie(sal);
        return Err(CaseARemplir::du_salarie(&sal.id, &nom, crate::fiche::CasePieceSalarie::SanteSvp).refus(
            socle::echec::Classe::Manque,
            format!(
                "{} : sa complémentaire santé n'est pas encore dite. Un salarié au mois y est affilié \
d'office (article L911-7 du code de la sécurité sociale), et son niveau se lit sur son bulletin d'adhésion : le niveau, \
ou sa dispense s'il en a une.",
                nom
            ),
        ));
    };
    bar.sous_un_minimum.extend(niveau_sous_le_minimum(ent, niveau, taux.assure, fin)?);
    let ayants = ayants_droit(sal, choix)?;
    let mut total = taux.assure;
    if ayants.conjoint {
        total = total + taux.conjoint;
    }
    total = total + taux.enfant.fois(ayants.enfants);
    // Au moins la moitie a la charge de l'employeur (L911-7) : le releve du bareme dit la part.
    let part_pat = releve.part_employeur.en_coefficient();
    Ok(poser_mutuelle(bar, None, total, part_pat, None, releve.source))
}

/// Le taux AT/MP : un seul endroit ou l'ecrire, les rubriques s'en deduisent. Le taux que la case de la configuration
/// dit pour la periode (`taux_atmp.valeur`, celui de la compagnie ou de l'etablissement : `surcharger`), que la DSN declare
/// (S21.G00.40.043).
pub fn bareme_atmp(mut bar: Pile, _ent: &ChampsEntreprise) -> R<Pile> {
    if !bar.rubriques_bulletin.iter().any(|r| r.facteur_atmp.is_some()) {
        return Ok(bar);
    }
    // Le taux d'un etablissement que sa ligne ne donne pas pour l'annee (`surcharger`).
    if let Some(pourquoi) = bar.taux_atmp_manque.clone() {
        return Err(pourquoi);
    }
    let Some(taux) = bar.taux_atmp.as_ref().and_then(|t| t.valeur) else {
        let a = annee(&bar);
        let t = bar.taux_atmp.as_ref();
        return Err(if t.and_then(|t| t.code_risque.as_ref()) == Some(&SANS_NOTIFICATION) {
            CaseARemplir::de_l_entreprise(CaseEntreprise::TauxAtmp).refus(
                socle::echec::Classe::TauxAtmpAbsent,
                format!("Le taux AT/MP {} manque : le code 999ZZ dit que la CARSAT ne l'a pas encore notifié, et aucune paie ne se calcule sans lui. Il se lit, avec son code risque, dans le compte AT/MP sur net-entreprises.",
                a
            ))
        } else {
            CaseARemplir::de_l_entreprise(CaseEntreprise::TauxAtmp).refus(
                socle::echec::Classe::TauxAtmpAbsent,
                format!("Le taux AT/MP {} manque. Il se lit sur la notification de la CARSAT (compte AT/MP sur net-entreprises) et se saisit avec le code risque. Il est propre à l’établissement : le moteur ne le devine pas.",
                a
            ))
        });
    };
    for r in &mut bar.rubriques_bulletin {
        if let Some(f) = r.facteur_atmp {
            r.taux_pat = Some(TauxDate((taux * f).au_pair(3)));
        }
    }
    Ok(bar)
}

/// La prevoyance d'un permanent : la CONVENTION la fixe, pas le bareme.
pub fn bareme_prevoyance(mut bar: Pile, ent: &ChampsEntreprise, sal: &SalarieDuContrat, nat: Option<&Nature>, fin: Option<&Jour>) -> R<Pile> {
    let Some(au_mois) = nat.and_then(|n| n.au_mois()) else {
        return Ok(bar);
    };
    let cot = prevoyance::cotisation(sal, &au_mois, est_cadre(sal), fin, ent)?;
    let mut rubriques: Vec<Rubrique> = Vec::new();
    let mut posee = false;
    for r in std::mem::take(&mut bar.rubriques_bulletin) {
        if r.id != PREVOYANCE {
            rubriques.push(r);
            continue;
        }
        // La tranche 2 se range dans la famille de la ligne de la prevoyance.
        let famille = r.famille.clone();
        posee = true;
        let mut rr = r;
        match &cot {
            // Une convention sans regime pour ses non cadres : pas de ligne.
            prevoyance::Cotisation::SansRegime => {}
            // Pas encore due : la ligne reste, a taux nul, sur l'assiette du bareme.
            prevoyance::Cotisation::PasDue { source } => {
                rr.source = source.clone();
                rr.taux_pat = Some(TauxDate(Taux::points(0)));
                rr.taux_sal = Some(Taux::points(0));
                rubriques.push(rr);
            }
            prevoyance::Cotisation::Due { t1, t2, sous_un_minimum } => {
                bar.sous_un_minimum.extend(sous_un_minimum.iter().cloned());
                rr.taux_pat = Some(TauxDate(t1.taux_pat));
                rr.taux_sal = Some(t1.taux_sal);
                rr.base = Some(t1.base.clone());
                rr.source = t1.source.clone();
                rubriques.push(rr);
                if let Some((t2, composant)) = t2 {
                    rubriques.push(Rubrique {
                        famille: famille.clone(),
                        libelle: Some(if t2.obligatoire { "Prévoyance Tranche 2" } else { "Prévoyance Tranche 2 (extension conventionnelle)" }.into()),
                        base: Some(t2.base.clone()),
                        taux_pat: Some(TauxDate(t2.taux_pat)),
                        taux_sal: Some(t2.taux_sal),
                        // Le composant que le regime de la convention dit de sa tranche 2 (`Tranche2::composant_79`, ou
                        // celui de l'extension), avec sa source.
                        composant_79: Some(composant.clone()),
                        source: t2.source.clone(),
                        ..Rubrique::nommee(PREVOYANCE_T2)
                    });
                }
            }
        }
    }
    if !posee {
        return Err(refus(
            format!(socle::du_logiciel!("Le barème {} ne porte pas la prévoyance d'un permanent."), annee(&bar)),
            format!(
                "Le barème {} n'a pas de rubrique `prevoyance` pour un permanent. \
Elle doit exister, même sans taux : c'est elle que la convention \
remplit (voir par_nature.permanent.rubriques.prevoyance).",
                annee(&bar)
            ),
        ));
    }
    bar.rubriques_bulletin = rubriques;
    Ok(bar)
}

/// L'entreprise est-elle hors du dispositif CASC-SVP ? (CCN 3090, 4.22 B : « Les entreprises d'au moins 50 salariés qui
/// disposent d'un comité social et économique ne sont pas soumises à ce dispositif »,
/// `atelier/reference/sources/kali-3090-titres-iv-v-sante-20260923.md`.) L'exemption ne se lit qu'avec sa cle : sans
/// cinquante salaries ni comite (`fiche::ChampsEntreprise::exemption_casc`), elle n'a pas de sens et la contribution
/// est due.
pub fn casc_exemptee(ent: &ChampsEntreprise, cinquante: Option<&crate::contexte::CinquanteSalaries>, cse: Option<&crate::contexte::UnCsePossible>) -> bool {
    cinquante.zip(cse).and_then(|(cinquante, cse)| ent.exemption_casc(cinquante, cse)).is_some_and(|cle| ent.casc.ouvrir(&cle).casc_svp_exemptee.oui())
}

/// Retire la CASC-SVP (rubrique `ccn` de la 3090) d'une entreprise exemptee.
pub fn bareme_casc(mut bar: Pile, ent: &EntrepriseLue) -> Pile {
    if ent.fiche.idcc.dite() != Some(&IDCC_3090) || !casc_exemptee(&ent.fiche, ent.cinquante.as_ref(), ent.cse.as_ref()) {
        return bar;
    }
    bar.rubriques_bulletin.retain(|r| r.id != CCN);
    bar
}

/// LA REPRESENTATION DU PERSONNEL QUE LE FNAS DE LA CCNEAC LIT (article III.3.1,
/// `atelier/reference/sources/kali-1285-titres-ii-iii-x-xi-xii-20260923.md`) : sous onze salaries, 1,45 % quel que soit
/// le comite (III.3.1.b : « Dans les entreprises de moins de 11 salariés, l'entreprise verse au FNAS une contribution
/// égale à 1,45 % » ; un comite peut y durer jusqu'au terme de son mandat, C. trav. L2313-10) ; a partir de onze, celle
/// que la fiche dit (III.3.1.a et c), lue avec la cle de l'effectif. Un effectif inconnu compte sous onze (Léandre,
/// 20/12/2026 : « Je voulais que l'on suppose de base moins de 11 », « Pour justement éviter de bloquer ») : sans la cle
/// d'un comite possible (`contexte::EffectifsParAnnee::cse`), 1,45 %.
pub fn representation_du_personnel(ent: &EntrepriseLue) -> R<String> {
    match (ent.effectif, ent.cse.as_ref()) {
        (Some(e), Some(cle)) if e >= socle::grandeurs::Effectif::personnes(11) => match ent.fiche.cse.ouvrir(cle).representation_personnel.code() {
            Some(v) => Ok(v.to_string()),
            None => Err(CaseARemplir::de_l_entreprise(crate::fiche::CasePieceEntreprise::RepresentationPersonnel).refus(socle::echec::Classe::CaseExigee,
            "Comité social et économique (CSE) : la compagnie compte au moins onze salariés, et la CCNEAC fait dépendre de son CSE \
la contribution au FNAS (article III.3.1). Le dire : pas de CSE (carence constatée), un CSE \
conventionnel (11 à 49 salariés), ou un CSE de 50 salariés et plus, adhérent au FNAS ou non. Il ne se devine pas : le CSE \
conventionnel est la règle « sauf carence »."
                    .to_string(),
            )),
        },
        // III.3.1.b : moins de onze salaries, ou un effectif qui n'est pas connu, 1,45 %.
        _ => Ok("aucune".to_string()),
    }
}

/// Ce qu'etait la pile avant la nature du contrat : ce que la caisse des Conges Spectacles en reprend
/// (`bareme_caisse_conges`).
pub struct AvantLaNature {
    rubriques: Vec<Rubrique>,
    cotisations: Vec<CotisationDsn>,
}

/// LA CAISSE DES CONGES SPECTACLES (`par_caisse_conges`), quand le contrat n'est pas ce que sa nature decrit : un
/// CDDU de douze mois ou plus n'y est pas declare (`non_affilie` : ni la ligne de la caisse, ni le 066, ni les
/// majorations d'assiette) ; un CDD de droit commun de moins de douze mois d'un artiste l'est
/// (`affilie` : la ligne et le 066 reprises du statut tel qu'il etait avant la nature -- `avant_la_nature` --, et les
/// majorations). Qui est declare : `caisse_conges::affilie` ; les textes : la section du bareme et
/// `atelier/reference/sources/caisse-conges-affiliation/LISEZ-MOI.md`. Sans section : refus.
pub fn bareme_caisse_conges(bar: Pile, avant_la_nature: Option<&AvantLaNature>, nat: &Nature, affilie: bool) -> R<Pile> {
    if affilie == crate::caisse_conges::par_defaut(nat) {
        return Ok(bar);
    }
    let cle = if affilie { "affilie" } else { "non_affilie" };
    let sec = bar.par_caisse_conges.as_ref().map(|p| if affilie { p.affilie.clone() } else { p.non_affilie.clone() });
    let Some(sec) = sec else {
        return Err(refus(
            format!(socle::du_logiciel!("Le barème {} ne sait pas payer ce contrat avec les Congés Spectacles."), annee(&bar)),
            format!(
                "Contrat de nature '{}' {} la caisse des Congés Spectacles, et le barème {} n'a pas de section \
par_caisse_conges['{}']. Le payer comme sa nature le décrit donnerait {}. Refus.",
                nat.cle,
                if affilie { "déclaré à" } else { "non déclaré à" },
                annee(&bar),
                cle,
                if affilie {
                    "un bulletin sans cotisation à la caisse ni majoration d'assiette"
                } else {
                    "une cotisation à la caisse et des assiettes majorées que l'employeur ne doit pas"
                }
            ),
        ));
    };
    let mut out = empiler(
        bar,
        Couche {
            retirees: sec.rubriques_retirees.as_deref(),
            rubriques: None,
            ajoutees: None,
            cotisations_dsn: None,
            prevoyance_retraite_supp: None,
            sante_patronale: None,
            majoration_conges_115: sec.majoration_conges_115,
            majoration_conges_110: sec.majoration_conges_110,
            reduction_generale: None,
        },
    );
    // Ce que la section reprend du corps (rien sans `du_corps`), lu dans le statut tel qu'avant la nature : sans lui, rien
    // ne s'y reprend.
    let (r_corps, c_corps): (&[IdDeCotisation], &[CodeCotisation81]) = match &sec.du_corps {
        Some(c) => (&c.rubriques_bulletin, &c.cotisations_dsn),
        None => (&[], &[]),
    };
    let (d_avant, c_avant): (&[Rubrique], &[CotisationDsn]) = match avant_la_nature {
        Some(a) => (&a.rubriques, &a.cotisations),
        None => (&[], &[]),
    };
    for id in r_corps {
        if rang(&out.rubriques_bulletin, id).is_some() {
            continue;
        }
        let i = rang(d_avant, id).ok_or_else(|| {
            socle::echec::a_la_cle(
                socle::du_logiciel!("Le barème de l'année est incomplet."),
                &format!("par_caisse_conges.{}", cle),
                format!("reprend la rubrique {} du corps du barème {}, qui ne la porte pas", id, annee(&out)),
            )
        })?;
        // A sa place : apres la rubrique qui la precede dans le corps, si elle est la ; sinon a la fin.
        let apres = d_avant[..i].iter().rev().find_map(|r| rang(&out.rubriques_bulletin, &r.id));
        insere(&mut out.rubriques_bulletin, apres, d_avant[i].clone());
    }
    out.cotisations_dsn.retain(|c| !sec.cotisations_dsn_retirees.iter().flatten().any(|r| Some(*r) == c.code81));
    for code in c_corps {
        if out.cotisations_dsn.iter().any(|c| c.code81 == Some(*code)) {
            continue;
        }
        let reprises: Vec<&CotisationDsn> = c_avant.iter().filter(|c| c.code81 == Some(*code)).collect();
        if reprises.is_empty() {
            return Err(refus(
                socle::du_logiciel!("Le barème de l'année est incomplet."),
                format!(
                    "par_caisse_conges['{}'] reprend la cotisation DSN {} du corps du barème {}, qui ne la porte pas.",
                    cle,
                    code,
                    annee(&out)
                ),
            ));
        }
        for c in reprises {
            // Dans l'ordre des blocs 78 : avant le premier bloc de type superieur.
            match out.cotisations_dsn.iter().position(|x| x.bloc78 > c.bloc78) {
                Some(i) => out.cotisations_dsn.insert(i, c.clone()),
                None => out.cotisations_dsn.push(c.clone()),
            }
        }
    }
    Ok(out)
}

/// Le libellé d'une convention collective au catalogue : `par_convention.<idcc>.libelle` du barème livré en vigueur
/// au jour `jour` (`donnees/bareme.json`), celui que la fiche Employeur propose au choix de l'IDCC. Le bulletin et le
/// contrat l'impriment d'ici, à la date de leur période ; une convention que le barème ne porte pas n'a pas de
/// libellé, et le refus le dit (règle 1).
pub fn libelle_convention(idcc: &crate::fiche::Idcc, jour: &Jour) -> R<String> {
    let pile = crate::contexte::socle_livre_au(jour)??;
    match pile.par_convention.get(idcc).map(|c| c.libelle.clone()).filter(|l| !l.trim().is_empty()) {
        Some(l) => Ok(l),
        None => Err(socle::echec::a_la_cle(&format!(socle::du_logiciel!("La convention collective « {} » n'est pas au catalogue du barème."), idcc), "par_convention", "")),
    }
}

/// LA PART PATRONALE D'UNE CONTRIBUTION CONVENTIONNELLE pour la population `permanent` (`mensuelle`) : le taux pose, si
/// la part est effacee, et si la contribution est sans taux. Les taux d'une paie importee se lisent sur ses pieces
/// (`EntrepriseLue::taux_lus`) : la contribution qui depend de la representation du personnel garde sa rubrique et sa
/// base, sans taux, et la representation ne se demande pas. `representation` garde celle qu'une contribution a deja lue.
fn part_patronale_de_la_contribution(c: &Contribution, ent: &EntrepriseLue, permanent: bool, representation: &mut Option<String>) -> R<(Option<Taux>, bool, bool)> {
    use crate::forme_bareme::TauxParPopulation;
    let par_representation = c.par_representation.as_ref().is_some_and(|p| !p.is_empty());
    if ent.taux_lus && par_representation {
        return Ok((None, true, true));
    }
    if !par_representation {
        return Ok((c.taux_pat, c.efface.iter().flatten().any(|e| *e == Part::TauxPat), false));
    }
    let rep = match representation {
        Some(r) => r.clone(),
        None => representation_du_personnel(ent)?,
    };
    *representation = Some(rep.clone());
    let t = c.par_representation.as_ref().and_then(|p| p.get(&rep)).ok_or_else(|| socle::fichiers::absent(&rep))?;
    let t = match t {
        TauxParPopulation::Un(x) => *x,
        TauxParPopulation::Par { intermittent, permanent: p } => if permanent { *p } else { *intermittent },
    };
    Ok((Some(t), false, false))
}

/// La contribution n'a aucune part : ni taux patronal ni taux salarial non nul, et elle n'est pas sans taux (une paie
/// importee). Sa ligne n'est pas au bulletin (`bareme_convention`).
fn contribution_sans_part(c: &Contribution, taux_pat: Option<Taux>, sans_taux: bool) -> bool {
    let vaut = |t: Option<Taux>| t.is_some_and(|x| !x.est_nul());
    !sans_taux && !vaut(taux_pat) && !vaut(c.taux_sal)
}

/// LA CONTRIBUTION CONVENTIONNELLE `c` N'A AUCUNE PART POUR CETTE COMPAGNIE, ni pour ses intermittents ni pour ses
/// permanents (`contribution_sans_part`) : aucune paie ne porte sa ligne. Seule une contribution qui depend de la
/// representation du personnel lit la compagnie (`ent`) : sans elle, sa part ne se sait pas, et ce qui l'empeche remonte.
fn sans_part_pour_la_compagnie(c: &Contribution, ent: Result<&EntrepriseLue, &socle::echec::Echec>) -> R<bool> {
    if !c.par_representation.as_ref().is_some_and(|p| !p.is_empty()) {
        return Ok(contribution_sans_part(c, c.taux_pat, false));
    }
    let ent = ent.map_err(Clone::clone)?;
    let mut representation = None;
    for permanent in [false, true] {
        let (taux_pat, _, sans_taux) = part_patronale_de_la_contribution(c, ent, permanent, &mut representation)?;
        if !contribution_sans_part(c, taux_pat, sans_taux) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// LES CONTRIBUTIONS DE BRANCHE QUE LA COMPAGNIE DOIT EN DSN : celles que la couche de sa convention y met (`dsn`), sauf
/// celle dont aucune ligne n'a de part pour elle parmi ses contributions conventionnelles (`conventionnelles`,
/// `sans_part_pour_la_compagnie`). Le FNAS d'une compagnie de la CCNEAC d'au moins 50 salaries dont le CSE n'adhere pas
/// au FNAS (III.2.1, `kali-1285-titres-ii-iii-x-xi-xii-20260923.md` l. 383 : « Un comité social et économique peut, s'il
/// le souhaite, adhérer volontairement au FNAS ») : la compagnie ne verse rien au FNAS et n'y a pas d'adhesion, ni contrat
/// attendu (`organismes::attendus`), ni bloc de la DSN (`dsn::contributions_dsn`). Une ligne qui n'est pas une
/// contribution conventionnelle a sa part. Chacune avec ce qui empeche de savoir si elle est due (l'effectif, le CSE) :
/// la lecture la montre avec cette demande, la DSN et l'enregistrement la refusent.
pub fn contributions_dues(
    dsn: &[crate::forme_bareme::ContributionDsn],
    conventionnelles: &[Contribution],
    ent: Result<&EntrepriseLue, &socle::echec::Echec>,
) -> Vec<(crate::forme_bareme::ContributionDsn, Option<socle::echec::Echec>)> {
    let mut out = Vec::new();
    'contributions: for spec in dsn {
        let mut inconnue = None;
        for id in &spec.lignes {
            let Some(c) = conventionnelles.iter().find(|c| c.id == *id) else {
                out.push((spec.clone(), None));
                continue 'contributions;
            };
            match sans_part_pour_la_compagnie(c, ent) {
                Ok(true) => {}
                Ok(false) => {
                    out.push((spec.clone(), None));
                    continue 'contributions;
                }
                Err(e) => inconnue = inconnue.or(Some(e)),
            }
        }
        if let Some(e) = inconnue {
            out.push((spec.clone(), Some(e)));
        }
    }
    out
}

/// Les contributions de la convention collective, posees sur les rubriques
/// que le statut et la nature ont laissees.
pub fn bareme_convention(mut bar: Pile, ent: &EntrepriseLue, nat: Option<&Nature>) -> R<Pile> {
    use crate::forme_bareme::BaseParPopulation;
    let Some(contributions) = bar.contributions_conventionnelles.take().filter(|l| !l.is_empty()) else {
        return Ok(bar);
    };
    let permanent = mensuelle(nat);
    let mut representation: Option<String> = None;
    let mut rubriques = std::mem::take(&mut bar.rubriques_bulletin);
    for c in &contributions {
        let efface = |p: Part| c.efface.iter().flatten().any(|e| *e == p);
        let (taux_pat, efface_pat, sans_taux) = part_patronale_de_la_contribution(c, ent, permanent, &mut representation)?;
        let base = c.base.as_ref().map(|b| match b {
            BaseParPopulation::Une(x) => x.clone(),
            BaseParPopulation::Par { intermittent, permanent: p } => if permanent { p.clone() } else { intermittent.clone() },
        });
        let i = rang(&rubriques, &c.id);
        if contribution_sans_part(c, taux_pat, sans_taux) {
            if let Some(i) = i {
                rubriques.remove(i);
            }
            continue;
        }
        if let Some(i) = i {
            let r = &mut rubriques[i];
            macro_rules! si {
                ($($ch:ident),*) => { $( if c.$ch.is_some() { r.$ch = c.$ch.clone(); } )* };
            }
            si!(famille, libelle, composant_79, source, note);
            if base.is_some() {
                r.base = base;
            }
            if taux_pat.is_some() || efface_pat {
                r.taux_pat = taux_pat.map(TauxDate);
            }
            if c.taux_sal.is_some() || efface(Part::TauxSal) {
                r.taux_sal = c.taux_sal;
            }
            if c.masquer_base_et_taux.is_some() {
                r.masquer_base_et_taux = c.masquer_base_et_taux;
            }
            continue;
        }
        let j = c.apres.as_ref().and_then(|a| rang(&rubriques, a));
        let nouvelle = Rubrique {
            famille: c.famille.clone(),
            libelle: c.libelle.clone(),
            base,
            taux_pat: taux_pat.map(TauxDate),
            taux_sal: c.taux_sal,
            masquer_base_et_taux: c.masquer_base_et_taux,
            composant_79: c.composant_79.clone(),
            source: c.source.clone(),
            note: c.note.clone(),
            ..Rubrique::nommee(c.id.clone())
        };
        insere(&mut rubriques, j, nouvelle);
    }
    bar.rubriques_bulletin = rubriques;
    bar.contributions_conventionnelles = Some(contributions);
    Ok(bar)
}

/// LA PILE ENTIERE, ET LE SEUL ENDROIT OU ELLE S'ECRIT : l'etablissement du
/// salarie, le statut, le taux AT/MP, la nature, la convention, la CASC, la
/// sante, la retraite en tranche 1, la categorie, la
/// prevoyance, le regime local, le versement mobilite, le forfait social, le detail Urssaf -- dans cet ordre. Un stage n'en garde que ce que
/// l'Urssaf recouvre de la part de sa gratification au-dela de la franchise (`bareme_du_stage`).
///
/// Le contrat dit s'il est declare a la caisse des Conges Spectacles (`caisse_conges::affilie`) : la caisse est un
/// etage, pose juste apres la nature (`bareme_caisse_conges`).
///
/// `ent` : la compagnie telle que la pile la lit, au jour du bareme `partage` (`Contexte::entreprise_lue`).
/// `embauche` : le premier jour du contrat, dont la liste de l'annexe 8 se lit (`caisse_conges::cddu_hors_des_annexes`).
pub fn bareme_applique(
    partage: &Pile, ent: &EntrepriseLue, sal: &SalarieDuContrat, nat: &Nature, embauche: &Jour, fin_periode: &Jour, caisse_conges: bool,
    cpf_cdd: bool, majoration_chomage: bool, apprenti: bool,
) -> R<Pile> {
    let fiche = &ent.fiche;
    let mut bar = if fiche.secondaires().is_empty() {
        partage.clone()
    } else {
        surcharger(partage.clone(), fiche, &etablissement_de(fiche, sal)?)?
    };
    let statut = *sal.statut.exigee(&sal, crate::fiche::CaseSalarie::Statut)?;
    bar = bareme_du_statut(bar, statut)?;
    // Une paie importee a cotise le taux AT/MP que l'ancien logiciel a applique (`EntrepriseLue::taux_lus`) : sa pile ne
    // le pose pas, et la compagnie n'a pas a le dire pour qu'on lise ce qu'elle a paye.
    if !ent.taux_lus {
        bar = bareme_atmp(bar, fiche)?;
    }
    // Ce que la caisse reprend du statut tel qu'avant la nature : ses rubriques et ses cotisations (`bareme_caisse_conges`).
    let avant_la_nature = (caisse_conges != crate::caisse_conges::par_defaut(nat))
        .then(|| AvantLaNature { rubriques: bar.rubriques_bulletin.clone(), cotisations: bar.cotisations_dsn.clone() });
    bar = bareme_de_la_nature(bar, nat)?;
    bar = bareme_du_statut_dans_la_nature(bar, nat, statut);
    bar = bareme_caisse_conges(bar, avant_la_nature.as_ref(), nat, caisse_conges)?;
    if nat.stage() {
        bar = bareme_du_stage(bar)?;
        bar = bareme_regime_local(bar, fiche, sal)?;
        bar = bareme_non_resident(bar, sal)?;
        bar = bareme_vm(bar, sal, fin_periode)?;
        bar = bareme_du_detail_urssaf(bar)?;
        return Ok(bareme_taux_appliques(bar, &ent.taux_appliques));
    }
    bar = bareme_cpf_cdd(bar, nat, cpf_cdd)?;
    bar = bareme_majoration_chomage(bar, majoration_chomage)?;
    // Une paie importee a ete payee et declaree par l'ancien logiciel : ses taux se lisent sur ses pieces
    // (`EntrepriseLue::taux_lus`), son chomage ne se rejoue pas.
    bar = bareme_chomage_hors_des_annexes(bar, !ent.taux_lus && crate::caisse_conges::cddu_hors_des_annexes(nat, sal, embauche)?)?;
    bar = bareme_taxe_apprentissage(bar, fiche, Some(fin_periode))?;
    bar = bareme_taxe_apprentissage_en_zone(bar, fiche, sal)?;
    bar = bareme_apprenti(bar, ent, apprenti);
    bar = bareme_convention(bar, ent, Some(nat))?;
    bar = bareme_casc(bar, ent);
    bar = bareme_sante(bar, fiche, sal, Some(nat), Some(fin_periode))?;
    bar = bareme_retraite_t1(bar, fiche, sal, Some(nat))?;
    bar = bareme_cadre(bar, sal, Some(nat))?;
    bar = bareme_prevoyance(bar, fiche, sal, Some(nat), Some(fin_periode))?;
    bar = bareme_regime_local(bar, fiche, sal)?;
    bar = bareme_non_resident(bar, sal)?;
    bar = bareme_vm(bar, sal, fin_periode)?;
    bar = bareme_forfait_social(bar)?;
    bar = bareme_du_detail_urssaf(bar)?;
    Ok(bareme_taux_appliques(bar, &ent.taux_appliques))
}

/// LA MAJORATION D'ASSIETTE DES CONGES DE LA TAXE D'APPRENTISSAGE D'UN CONTRAT (`majoration_conges_110` : CSS L. 243-1-3
/// et D. 243-0-2, `atelier/reference/sources/majoration-caisses-conges/`), sur le socle de l'annee `socle` : celle que les
/// memes couches que la pile du contrat posent (`bareme_applique` : sa nature, `bareme_de_la_nature`, puis la caisse des
/// Conges Spectacles, `bareme_caisse_conges`, `affilie` : `caisse_conges::affilie`). Aucune autre couche ne la change :
/// ni le statut, ni la convention, ni la compagnie. Ce que lit l'assiette de la taxe d'apprentissage d'une paie reprise
/// dont la DSN ne la declare pas (`declarations::dsn::assiettes_de_l_annee`).
pub fn majoration_conges_110(socle: &Pile, nat: &Nature, affilie: bool) -> R<socle::grandeurs::Coefficient> {
    let avant_la_nature = (affilie != crate::caisse_conges::par_defaut(nat))
        .then(|| AvantLaNature { rubriques: socle.rubriques_bulletin.clone(), cotisations: socle.cotisations_dsn.clone() });
    let bar = bareme_de_la_nature(socle.clone(), nat)?;
    Ok(bareme_caisse_conges(bar, avant_la_nature.as_ref(), nat, affilie)?.majoration_conges_110)
}

/// LA COMPAGNIE QUE LA PILE LIT : sa fiche au jour du bareme, et son effectif de l'annee (`contexte::EffectifsParAnnee::des_effectifs`), que
/// la representation du personnel confronte (CCNEAC, III.3.1 : `representation_du_personnel`).
#[derive(Debug, Clone, PartialEq)]
pub struct EntrepriseLue {
    pub fiche: ChampsEntreprise,
    /// L'effectif connu le plus recent avant l'annee (`contexte::EffectifsParAnnee::valeur`) : la CCNEAC fixe le FNAS par lui
    /// (III.3.1.a et b).
    pub effectif: Option<socle::grandeurs::Effectif>,
    /// La cle de la representation du personnel (`contexte::EffectifsParAnnee::cse`) : sans elle, aucun comite ne peut exister.
    pub cse: Option<crate::contexte::UnCsePossible>,
    /// Les effectifs de ses annees : la paie d'un apprenti lit si onze salaries sont franchis (`bareme_apprenti`), et sa DSN
    /// l'annee ou son contrat a commence (`contrat_d_apprentissage::dispositif`).
    pub effectifs: crate::contexte::EffectifsParAnnee,
    /// La cle de cinquante salaries (`contexte::EffectifsParAnnee::cinquante`) : l'exemption de la CASC-SVP la demande.
    pub cinquante: Option<crate::contexte::CinquanteSalaries>,
    /// La pile d'une paie IMPORTEE : ses taux se lisent sur ses pieces, la pile ne fait que ranger ses bases
    /// (`engagement::importe`). Ce qui ne decide qu'un taux ne se demande pas : la representation du personnel, et
    /// l'effectif qui la remplace (`bareme_convention`). Une annee que l'ancien logiciel a payee n'a pas a dire
    /// l'effectif de l'annee d'avant.
    pub taux_lus: bool,
    /// Les taux qu'un ancien logiciel a appliques autrement que le texte, pour la seule comparaison d'une paie importee
    /// (`contexte::Contexte::avec_les_taux_appliques`) ; vide : la pile du texte.
    pub taux_appliques: Vec<crate::contexte::TauxApplique>,
}

/// LES TAUX APPLIQUES PAR UN ANCIEN LOGICIEL (`EntrepriseLue::taux_appliques`) : chaque rubrique d'une cotisation qu'un
/// taux applique nomme porte, sur sa part, le taux applique au lieu de celui du texte ; une rubrique dont la part ne
/// porte pas le taux du texte reste telle quelle. Sans taux applique, la pile meme.
fn bareme_taux_appliques(mut bar: Pile, taux: &[crate::contexte::TauxApplique]) -> Pile {
    use crate::forme_bareme::TauxDate;
    for t in taux {
        for r in bar.rubriques_bulletin.iter_mut().filter(|r| r.id == t.cotisation) {
            match t.part {
                Part::TauxPat if r.taux_pat == Some(TauxDate(t.texte)) => r.taux_pat = Some(TauxDate(t.applique)),
                Part::TauxSal if r.taux_sal == Some(t.texte) => r.taux_sal = Some(t.applique),
                Part::TauxPat | Part::TauxSal => {}
            }
        }
    }
    bar
}

// ---------------------------------------------------- les etablissements

/// Le NIC de l'etablissement du salarie, de la fiche Employeur.
pub fn etablissement_de(fiche: &ChampsEntreprise, sal: &SalarieDuContrat) -> R<Nic> {
    rattachement(&fiche.nics()?, sal.etablissement.as_ref(), sal.nom.remplie())
}

/// Le salarie du contrat `sal` est-il de l'etablissement `nic` (`est_de_l_etablissement`) ?
pub fn salarie_de_l_etablissement(fiche: &ChampsEntreprise, sal: &SalarieDuContrat, nic: &Nic) -> R<bool> {
    est_de_l_etablissement(fiche, sal.etablissement.as_ref(), sal.nom.remplie(), nic)
}

/// LE CONTRAT QUI DIT L'ETABLISSEMENT `dit` (`None` : il n'en dit pas, le siege) EST-IL DE L'ETABLISSEMENT `nic` ? Ce
/// que lisent les paies d'un etablissement (`engagement::etats::paies_du_mois_de`). Un contrat qui dit un etablissement
/// que la fiche Employeur ne porte pas ne peut etre que celui-la : il n'est d'aucun autre, et ne refuse que la lecture
/// de cet etablissement-la (`rattachement`). `nom` : le salarie, tel qu'un refus le nomme.
pub fn est_de_l_etablissement(fiche: &ChampsEntreprise, dit: Option<&Nic>, nom: Option<&str>, nic: &Nic) -> R<bool> {
    let nics = fiche.nics()?;
    match dit {
        Some(n) if *n != nics[0] && n != nic => Ok(false),
        _ => Ok(rattachement(&nics, dit, nom)? == *nic),
    }
}

/// `nics` : le siege, puis les autres etablissements.
fn rattachement(nics: &[Nic], dit: Option<&Nic>, nom: Option<&str>) -> R<Nic> {
    // Un engagement qui ne dit pas d'etablissement est rattache au siege.
    let nic = match dit {
        Some(n) if *n != nics[0] => n.clone(),
        _ => return Ok(nics[0].clone()),
    };
    if !nics[1..].contains(&nic) {
        let suite = format!(
            "'engagement le rattache à l'établissement {}, que la \
fiche Employeur ne porte pas à cette date (son ouverture ; connus : {}).",
            nic,
            nics.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ")
        );
        // Un salarie sans nom : la phrase se tourne sans lui. La fiche Employeur ne porte pas l'etablissement : un manque.
        return Err(CaseARemplir::de_l_entreprise(CaseEntreprise::Etablissements).refus(socle::echec::Classe::Manque, match nom {
            Some(n) => format!("{} : l{}", n, suite),
            None => format!("L{}", suite),
        }));
    }
    Ok(nic)
}

/// L'entreprise vue depuis l'etablissement `nic`.
/// Un autre etablissement que le siege : son NIC, son SIRET (celui du SIREN et de ce NIC), et son adresse quand il la dit.
pub fn fiche_de_l_etablissement(fiche: &ChampsEntreprise, nic: &Nic) -> R<ChampsEntreprise> {
    if Some(nic) == fiche.nic_principal() {
        return Ok(fiche.clone());
    }
    let e = fiche.etablissement(nic).ok_or_else(|| socle::echec::erreur(socle::echec::Classe::Manque, format!("Etablissement inconnu : {}.", nic)))?;
    let mut vue = fiche.clone();
    let nic_e = e.nic.exigee(e, crate::fiche::CaseEtablissement::Nic)?;
    vue.siret = Some(Siret::de(fiche.siren.exigee(&fiche, crate::fiche::CaseEntreprise::Siret)?, nic_e));
    vue.nic = Some(nic_e.clone());
    // L'adresse de l'etablissement vient avec son complement, vide ou non : celui du siege n'est pas le sien.
    if e.adresse.remplie().is_some() {
        vue.adresse = e.adresse.clone();
        vue.complement_adresse = e.complement_adresse.clone();
        vue.complement_adresse_affichage = e.complement_adresse_affichage.clone();
    }
    if e.code_postal.remplie().is_some() {
        vue.code_postal = e.code_postal.clone();
    }
    if e.commune.remplie().is_some() {
        vue.commune = e.commune.clone();
    }
    for (case, de) in [
        (&mut vue.adresse_affichage, &e.adresse_affichage),
        (&mut vue.commune_affichage, &e.commune_affichage),
    ] {
        if de.remplie().is_some() {
            *case = de.clone();
        }
    }
    Ok(vue)
}

/// L'etablissement sous lequel un salarie se declare : la fiche Employeur vue depuis l'etablissement de rattachement
/// que dit SA fiche (`etablissement`, sinon le principal ; un NIC que la fiche Employeur ne porte pas refuse).
///
/// « Dans le cadre d'un contrat de travail, il s'agit de l'etablissement de rattachement administratif du salarie »
/// (S21.G00.11.001, cahier technique DSN 2026.1, p. 144, `atelier/reference/norme-dsn/texte/bloc-S21.G00.11.txt`). Le
/// NIC est une donnee identifiante : un signalement porte « les memes valeurs que celles portees dans la derniere DSN
/// mensuelle deposee » (§ 2.1.1, p. 18 ; § 2.5.1, p. 67, `chapitre-2-principes-de-constitution.txt`). La mensuelle
/// (une DSN par etablissement, qui refuse un salarie d'un autre, `generer`) et les signalements (arret, reprise, FCTU,
/// amorcage) le lisent donc au meme endroit, comme le bulletin (« la designation de l'etablissement dont depend le salarie »,
/// code du travail, R. 3243-1, 1°, `atelier/reference/sources/code-du-travail/xml/R3243-1.xml`) : `etablissement_de`,
/// puis `fiche_de_l_etablissement`.
pub fn entreprise_du_salarie(ent: &ChampsEntreprise, salarie: &SalarieDuContrat) -> R<ChampsEntreprise> {
    fiche_de_l_etablissement(ent, &etablissement_de(ent, salarie)?)
}

/// Le taux AT/MP et le versement mobilite de l'etablissement `nic` remplacent ceux du siege ; le siege garde la pile.
/// Un NIC que la fiche `fiche` ne porte pas refuse en le nommant : la pile du siege n'est pas la sienne.
pub fn surcharger(mut bar: Pile, fiche: &ChampsEntreprise, nic: &Nic) -> R<Pile> {
    if Some(nic) == fiche.nic_principal() {
        return Ok(bar);
    }
    let Some(e) = fiche.etablissement(nic) else {
        return Err(CaseARemplir::de_l_entreprise(CaseEntreprise::Etablissements).refus(
            socle::echec::Classe::Manque,
            format!(
                "L'établissement {} n'est pas dans la fiche Employeur à cette date (son ouverture).",
                nic
            ),
        ));
    };
    // Le taux de l'etablissement, lu par la meme regle que celui de la compagnie (`taux_atmp_applique`), en
    // Alsace-Moselle d'apres SON code postal ; ce qui manque, `bareme_atmp` le refuse en le disant (la pile d'une paie
    // importee, qui ne le pose pas, ne le demande pas : `EntrepriseLue::taux_lus`).
    let nom = match e.libelle.remplie().filter(|l| !l.trim().is_empty()) {
        Some(libelle) => libelle,
        None => e.nic.ecrite(e, crate::fiche::CaseEtablissement::Nic)?,
    };
    (bar.taux_atmp, bar.taux_atmp_manque) = match e.taux_atmp.as_ref().filter(|t| !t.est_vide()) {
        None => (None, Some(
            CaseARemplir::de_l_entreprise(CaseEntreprise::Etablissements)
                .refus(socle::echec::Classe::TauxAtmpAbsent, format!("Il manque le taux AT/MP de l'établissement {}, dans ses autres établissements.", nom)),
        )),
        Some(dit) => match taux_atmp_applique(dit, bar.annee, Some(&bar), en_alsace_moselle(e.code_postal.portee())) {
            Some(Ok(t)) => (Some(t), None),
            Some(Err(m)) => (
                Some(crate::fiche::TauxAtmp { code_risque: dit.code_risque.clone(), ..crate::fiche::TauxAtmp::default() }),
                Some(m.reformuler(|p| format!("Établissement « {} » : {}", nom, p))),
            ),
            None => (None, None),
        },
    };
    // LE VERSEMENT MOBILITE DE L'ETABLISSEMENT, quand la compagnie en paie un (`verse_un_versement_mobilite` : elle a au
    // moins onze salaries) : celui de la commune de SON adresse (`Etablissement::commune_du_versement_mobilite`), dont les
    // taux se lisent dans la table de l'Urssaf au jour de la paie, comme au siege. Il n'en paie pas s'il emploie moins de
    // onze salaries dans la zone de sa commune (CGCT, L. 2333-64, I, l'effectif « employe dans chacune des zones »), ce
    // que seule la compagnie sait : sa coche le dit, ou l'ancien zero quand sa commune a un versement mobilite au jour de
    // la paie (`Etablissement::ancien_zero`).
    if crate::fiche::cochee(e.moins_de_onze_salaries) || !verse_un_versement_mobilite(&bar) {
        bar.versement_mobilite = None;
    } else {
        let Some(commune) = e.commune_du_versement_mobilite()? else {
            let que_faire = match e.code_postal.portee() {
                None => "écrivez son code postal".to_string(),
                Some(cp) => match crate::communes::du_code_postal(cp.as_ref())?.as_slice() {
                    [] => "son code postal n'est pas dans la base de La Poste (un CEDEX) : écrivez celui de sa commune".to_string(),
                    communes => format!(
                        "sa commune n'est pas l'une de celles de son code postal : choisissez-la ({})",
                        communes.iter().map(|c| c.libelle()).collect::<Vec<_>>().join(", ")
                    ),
                },
            };
            return Err(CaseARemplir::de_l_entreprise(CaseEntreprise::Etablissements).refus(
                socle::echec::Classe::Manque,
                format!(
                    concat!("Établissement « {} » : {}, ou cochez « Moins de 11 salariés dans sa zone » s'il n'y emploie pas plus (", crate::page!(Employeur), " › Avancé, « Autres établissements »)."),
                    nom, que_faire
                ),
            ));
        };
        bar.versement_mobilite = Some(match e.ancien_zero() {
            true => VersementMobiliteDit::DeLaCommuneSaufMoinsDeOnze(commune),
            false => VersementMobiliteDit::DeLaCommune(commune),
        });
    }
    bar.etablissement = Some(e.nic.exigee(e, crate::fiche::CaseEtablissement::Nic)?.clone());
    Ok(bar)
}

// ------------------------------------------- le versement mobilite, le local

/// LA PART DES TAUX QU'UN ARTISTE PAIE : l'abattement de 30 % sur les taux de l'arrete du 24/01/1975, que le bareme cuit
/// dans ses taux (`bareme_du_statut`) et que le moteur applique aux taux qu'il ne lit pas d'un bareme d'artiste : le
/// versement mobilite (`bareme_vm`) et le taux AT/MP d'une ligne du bordereau Urssaf (`dsn::taux_at_du_ctp`).
pub const PART_DES_TAUX_D_UN_ARTISTE: Taux = Taux::points(70);

/// LE VERSEMENT MOBILITE D'UNE PAIE : son taux, la commune (code INSEE) de l'etablissement, l'autorite organisatrice qui
/// l'a institue quand la surcouche la nomme.
///
/// Versement mobilité : son taux, la commune de l'établissement, l'autorité qui l'institue ; ses formes : la case d'une
/// fiche, `droit::fiche::VersementMobilite`, ce que la surcouche du barème écrit,
/// `forme_bareme::VersementMobiliteEcrit`, `VersementMobiliteTaux`.
#[derive(Debug, Clone, PartialEq)]
pub struct VersementMobilite {
    pub taux: Taux,
    pub code_insee: crate::fiche::CodeInsee,
    /// L'autorite organisatrice qui l'a institue, quand la surcouche la nomme.
    pub autorite: Option<String>,
}

/// CE QUE LA COMPAGNIE DIT DE SON VERSEMENT MOBILITE, lu une fois : dans sa surcouche (`VersementMobiliteDit::lu`, a
/// l'empilement, `contexte::fondre_la_surcouche`), ou dans la fiche de l'etablissement du salarie, qui le remplace
/// (`surcharger`). Le versement qu'elle doit, ou la reponse qui dit qu'elle n'en doit pas (« aucun »).
#[derive(Debug, Clone, PartialEq)]
pub enum VersementMobiliteDit {
    Du(VersementMobilite),
    Reponse(crate::forme_bareme::ReponseAuVersementMobilite),
    /// La commune du siege que la fiche Employeur dit (`contexte::versement_mobilite_du_siege`) : ses taux se lisent dans
    /// la table de l'Urssaf au jour de la paie (`versements_mobilite`).
    DeLaCommune(crate::fiche::CodeInsee),
    /// La commune d'un etablissement dont l'ancienne forme ecrivait un taux de zero (`fiche::Etablissement::ancien_zero`) :
    /// si elle a un versement mobilite au jour de la paie, le zero disait qu'il y emploie moins de onze salaries, et il n'en
    /// paie aucun ; sinon, il ne disait que l'absence de ce versement, et l'etablissement paie ceux que sa commune a.
    DeLaCommuneSaufMoinsDeOnze(crate::fiche::CodeInsee),
}

impl VersementMobiliteDit {
    /// CE QUE LA SURCOUCHE DE L'ANNEE `an` ECRIT (`forme_bareme::VersementMobiliteEcrit`), lu : la porte de sa lecture. Un
    /// taux sans le code INSEE de la commune (`fiche::CodeInsee`), ou l'inverse : refus.
    pub fn lu(ecrit: VersementMobiliteEcrit, an: socle::mois::Annee) -> R<VersementMobiliteDit> {
        match ecrit {
            VersementMobiliteEcrit::Dit(r) => Ok(VersementMobiliteDit::Reponse(r)),
            VersementMobiliteEcrit::Ecrit(crate::forme_bareme::VersementMobiliteTaux { taux: Some(taux), code_insee: Some(code_insee), autorite, .. }) => {
                Ok(VersementMobiliteDit::Du(VersementMobilite { taux, code_insee, autorite }))
            }
            VersementMobiliteEcrit::Ecrit(_) => Err(refus(
                "Le versement mobilité est écrit sans son taux ou sans le code de la commune de l'établissement : les lire sur le bordereau Urssaf.",
                format!(
                    "Barème {} : le versement mobilité est écrit sans son taux ou sans \
le code INSEE (cinq caractères) de la commune de l'établissement. \
Les deux se lisent sur la délibération de l'autorité \
organisatrice ou sur le bordereau Urssaf :\n    \
\"versement_mobilite\": {{\"taux\": 1.75, \"code_insee\": \"37261\", \
\"autorite\": \"...\", \"source\": \"...\"}}",
                    an
                ),
            )),
        }
    }
}

/// LES TROIS VERSEMENTS QU'UNE AUTORITE DE LA MOBILITE PEUT INSTITUER : le versement mobilite (CGCT L2333-64, L2531-2),
/// l'additionnel d'un syndicat mixte et le regional et rural, chacun sa colonne dans la table de l'Urssaf (`mobilite`),
/// sa ligne au bulletin, son code au bloc 81 (fiche net-entreprises 1265, base 57 : « 081 - Versement mobilité »,
/// « 082 - Versement mobilité additionnel », « 918 - Versement mobilité régional et rural ») et ses CTP (table des CTP de
/// l'Urssaf : 900 et 921 « MOBILITE ARTISTES TX MINORE 30% », 901 et 927 « MOBILITE ADD ARTISTES TX MINO 30% », 820 et
/// 822 « VM REGIONAL ET RURAL-TX MINO »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SorteDeMobilite {
    Mobilite,
    Additionnel,
    RegionalEtRural,
}

impl SorteDeMobilite {
    /// La ligne du bulletin.
    pub fn rubrique(self) -> IdDeCotisation {
        match self {
            SorteDeMobilite::Mobilite => VERSEMENT_MOBILITE,
            SorteDeMobilite::Additionnel => crate::forme_bareme::VERSEMENT_MOBILITE_ADDITIONNEL,
            SorteDeMobilite::RegionalEtRural => crate::forme_bareme::VERSEMENT_MOBILITE_REGIONAL,
        }
    }

    /// Son libelle au bulletin.
    pub fn libelle(self) -> &'static str {
        match self {
            SorteDeMobilite::Mobilite => "Versement mobilité",
            SorteDeMobilite::Additionnel => "Versement mobilité additionnel",
            SorteDeMobilite::RegionalEtRural => "Versement mobilité régional et rural",
        }
    }

    /// Son code au bloc 81 de la DSN.
    pub fn code81(self) -> CodeCotisation81 {
        match self {
            SorteDeMobilite::Mobilite => CodeCotisation81::VersementMobilite,
            SorteDeMobilite::Additionnel => CodeCotisation81::VersementMobiliteAdditionnel,
            SorteDeMobilite::RegionalEtRural => CodeCotisation81::VersementMobiliteRegional,
        }
    }

    /// La sorte dont `code81` est le code de cotisation (le bloc 81 d'une paie, `dsn::lignes_bordereau`).
    pub fn du_code81(code81: CodeCotisation81) -> Option<SorteDeMobilite> {
        [SorteDeMobilite::Mobilite, SorteDeMobilite::Additionnel, SorteDeMobilite::RegionalEtRural].into_iter().find(|s| s.code81() == code81)
    }

    /// Son CTP au bordereau Urssaf : celui des artistes, a taux minore (leur taux abattu de 30 %,
    /// `PART_DES_TAUX_D_UN_ARTISTE`), ou celui des autres (la table des CTP : 921 et 927 « MOBILITE ARTISTES TX MINORE
    /// 30% », 822 « VM REGIONAL ET RURAL-TX MINO », `logiciel/donnees/urssaf-codes-types-personnel.csv`). Le 822 aux
    /// artistes : l'Urssaf range le versement mobilite parmi leurs « taux réduits » (« La réduction de taux est de 30 % »,
    /// `urssaf-taux-reduits-artistes/urssaf-taux-reduits-cas-particuliers-20261123.txt`, l. 40-53), et Bercy infos dit « En
    /// cas d'application de taux réduits, c'est le CTP 822 qui doit être utilisé pour déclarer le VMRR »
    /// (`versement-mobilite/economie-gouv-versement-mobilite-20260622.txt`, l. 172-173). Que ces « taux réduits » soient
    /// ceux des artistes, et non le taux qu'une region baisse sur certains EPCI (qui est le taux de la commune dans la
    /// table de l'Urssaf, sous le 820), est une INFERENCE : la convergence des deux textes, et le « TX MINO » du libelle,
    /// comme au 921.
    pub fn ctp(self, artistes: bool) -> crate::organismes::CodeCtp {
        use crate::organismes::CodeCtp;
        match (self, artistes) {
            (SorteDeMobilite::Mobilite, false) => CodeCtp::du_moteur("900"),
            (SorteDeMobilite::Mobilite, true) => CodeCtp::du_moteur("921"),
            (SorteDeMobilite::Additionnel, false) => CodeCtp::du_moteur("901"),
            (SorteDeMobilite::Additionnel, true) => CodeCtp::du_moteur("927"),
            (SorteDeMobilite::RegionalEtRural, false) => CodeCtp::du_moteur("820"),
            (SorteDeMobilite::RegionalEtRural, true) => CodeCtp::du_moteur("822"),
        }
    }
}

/// UN VERSEMENT DE MOBILITE QUE LA PAIE DOIT : sa sorte, son taux (non abattu) et la commune ou il est du.
#[derive(Debug, Clone, PartialEq)]
pub struct VersementDeMobilite {
    pub sorte: SorteDeMobilite,
    pub taux: Taux,
    pub code_insee: crate::fiche::CodeInsee,
}

/// LES VERSEMENTS DE MOBILITE QUE DOIT UNE PAIE DONT LA PERIODE FINIT LE `jour` : celui qu'une surcouche ou la ligne de
/// l'etablissement ecrit (`Du`), ou ceux de la commune du siege, lus dans la table de l'Urssaf a ce jour (un taux nul n'en
/// fait pas). Rien de dit, ou « aucun » : aucun. Les taux de la table changent au premier jour d'un mois : le dernier
/// jour de la periode d'une paie du mois, ou le dernier jour du mois, lisent le meme.
pub fn versements_mobilite(bar: &Pile, jour: &Jour) -> R<Vec<VersementDeMobilite>> {
    Ok(match &bar.versement_mobilite {
        Some(VersementMobiliteDit::Du(v)) => vec![VersementDeMobilite { sorte: SorteDeMobilite::Mobilite, taux: v.taux, code_insee: v.code_insee.clone() }],
        Some(VersementMobiliteDit::DeLaCommune(c) | VersementMobiliteDit::DeLaCommuneSaufMoinsDeOnze(c)) => {
            let t = crate::mobilite::de_la_commune(c, jour)?;
            if matches!(bar.versement_mobilite, Some(VersementMobiliteDit::DeLaCommuneSaufMoinsDeOnze(_))) && t.vm.is_some() {
                return Ok(Vec::new());
            }
            [(SorteDeMobilite::Mobilite, t.vm), (SorteDeMobilite::Additionnel, t.vma), (SorteDeMobilite::RegionalEtRural, t.vmr)]
                .into_iter()
                .filter_map(|(sorte, taux)| taux.filter(|t| !t.est_nul()).map(|taux| VersementDeMobilite { sorte, taux, code_insee: c.clone() }))
                .collect()
        }
        Some(VersementMobiliteDit::Reponse(_)) | None => Vec::new(),
    })
}

/// La paie doit-elle un versement mobilite (`Du`, ou la commune du siege) : les autres etablissements disent alors le leur
/// (`contexte::controler_etablissements`).
pub fn verse_un_versement_mobilite(bar: &Pile) -> bool {
    matches!(bar.versement_mobilite, Some(VersementMobiliteDit::Du(_) | VersementMobiliteDit::DeLaCommune(_) | VersementMobiliteDit::DeLaCommuneSaufMoinsDeOnze(_)))
}

/// L'organisme du premier 075 de la DSN : l'Urssaf, que le bareme dit.
fn org_urssaf(bar: &Pile) -> R<crate::organismes::IdentifiantDOrganisme> {
    bar.cotisations_dsn
        .iter()
        .find_map(|c| c.org.clone().filter(|_| c.code81 == Some(CodeCotisation81::AssuranceMaladie)))
        .ok_or_else(|| socle::fichiers::absent("cotisations_dsn[075].org"))
}

/// LES LIGNES DU VERSEMENT MOBILITE (`versements_mobilite`, a la fin de la periode `fin_periode`), au bulletin et dans la
/// DSN : chacune sous la base 57, « Assiette du versement mobilité » (fiche net-entreprises 1265, onglet URSSAF CN :
/// 081, 082 et 918 n'y sont que sous elle).
pub fn bareme_vm(mut bar: Pile, sal: &SalarieDuContrat, fin_periode: &Jour) -> R<Pile> {
    if !verse_un_versement_mobilite(&bar) {
        return Ok(bar);
    }
    let versements = versements_mobilite(&bar, fin_periode)?;
    let artiste = *sal.statut.exigee(&sal, crate::fiche::CaseSalarie::Statut)? == Statut::Artiste;
    let facteur = if artiste { PART_DES_TAUX_D_UN_ARTISTE.en_coefficient() } else { Coefficient::UN };
    let org = org_urssaf(&bar)?;
    for v in versements {
        let taux = (v.taux * facteur).au_pair(3);
        // L'ASSIETTE MAJOREE (CSS L. 243-1-3, 1° ; D. 243-0-2, 1° : 11,5 %) : l'employeur affilie a une caisse de conges
        // acquitte le versement mobilite du sur les indemnites de conges par une majoration de son assiette (lettre
        // circulaire Acoss 2013-019, § 1.3) -- celle du FNAL, `majoration_conges_115`, qui vaut 1 pour un permanent.
        // Le 78.004 reste le brut. Textes : atelier/reference/sources/majoration-caisses-conges/LISEZ-MOI.md.
        bar.rubriques_bulletin.push(Rubrique {
            famille: Some(crate::forme_bareme::FAMILLE_DE_L_EMPLOYEUR),
            libelle: Some(v.sorte.libelle().into()),
            base: Some(Assiette::BrutX115),
            taux_pat: Some(TauxDate(taux)),
            ..Rubrique::nommee(v.sorte.rubrique())
        });
        bar.cotisations_dsn.push(CotisationDsn {
            code_insee: Some(v.code_insee),
            paie_la_ligne: Some(v.sorte.rubrique()),
            ..CotisationDsn::sur_le_brut(BaseAssujettie::VersementMobilite, v.sorte.code81(), org.clone(), Assiette::BrutX115, taux)
        });
    }
    Ok(bar)
}

/// LE FORFAIT SOCIAL, au bulletin quand la compagnie le doit (`Pile::forfait_social_est_du`), et dans la DSN (base 05,
/// cotisation 071) quand la paie le porte : la cotisation est sur la pile de tout contrat des annees ou le bareme le date,
/// et la DSN ne declare que ce que la paie a calcule (`dsn::cotisations`), quel que soit l'effectif du jour ou elle se fait.
/// Il est « à la charge de l’employeur » (BOSS, assiette generale, § 430) et porte sur les contributions de l'employeur
/// aux garanties de prevoyance et de sante de la paie (`Assiette::ForfaitSocial`, que le calcul pose : BOSS, protection
/// sociale complementaire, § 50).
pub fn bareme_forfait_social(mut bar: Pile) -> R<Pile> {
    let Some(fs) = bar.forfait_social.clone() else { return Ok(bar) };
    let org = org_urssaf(&bar)?;
    if bar.forfait_social_est_du()? {
        bar.rubriques_bulletin.push(Rubrique {
            famille: Some(crate::forme_bareme::FAMILLE_DE_L_EMPLOYEUR),
            libelle: Some("Forfait social".into()),
            base: Some(Assiette::ForfaitSocial),
            taux_pat: Some(TauxDate(fs.taux_pat)),
            ..Rubrique::nommee(FORFAIT_SOCIAL)
        });
    }
    bar.cotisations_dsn.push(CotisationDsn {
        base78: Assiette::ForfaitSocial,
        paie_la_ligne: Some(FORFAIT_SOCIAL),
        ..CotisationDsn::sur_le_brut(fs.bloc78, fs.code81, org, Assiette::ForfaitSocial, fs.taux_pat)
    });
    Ok(bar)
}

/// LE DETAIL, PAR SALARIE, DE CE QUE LE BORDEREAU DE L'URSSAF FOND DANS UN CTP : l'accident du travail (045), la
/// solidarite pour l'autonomie (068), la vieillesse (076), le dialogue social (100). « Les rubriques "Code de cotisation -
/// S21.G00.81.001" contenant les valeurs 045, 068, 074, 075 et 076 sont rattachées à un bloc "Base assujettie -
/// S21.G00.78" de type "03 - Assiette brute déplafonnée" », et la vieillesse aussi sous la base 02, plafonnee (guide
/// Urssaf, § 1.1, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 199-254) ; de
/// meme sous le CTP 312 des artistes, et le 100 sous le CTP 027 (table d'equivalence de l'Urssaf,
/// `atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`).
///
/// Chacune se tire de sa ligne du bulletin (`Rubrique::codes81`), telle que toutes les couches l'ont laissee : son taux
/// ne s'ecrit pas une seconde fois. L'AT/MP y a deux decimales, comme sur la ligne 23 qui le paie. Une ligne sans taux ne
/// se declare pas : l'AT/MP d'une paie importee, que sa pile ne pose pas (`EntrepriseLue::taux_lus`).
fn bareme_du_detail_urssaf(mut bar: Pile) -> R<Pile> {
    let livree = |cle: &str| socle::echec::livree(&crate::contexte::BAREME, cle);
    let org = org_urssaf(&bar)?;
    for r in bar.rubriques_bulletin.clone() {
        let Some(codes) = &r.codes81 else { continue };
        let taux: Vec<Taux> = match (&r.composants_encaisses, &r.composants) {
            (Some(encaisses), _) => encaisses.iter().map(|c| c.taux).collect(),
            (None, Some(composants)) => composants.clone(),
            (None, None) => match (r.taux_pat.map(|t| t.0), r.taux_sal) {
                (Some(pat), Some(sal)) => vec![pat + sal],
                (Some(t), None) | (None, Some(t)) => vec![t],
                (None, None) => continue,
            },
        };
        let base = r.base.ok_or_else(|| livree("rubriques_bulletin.base"))?;
        let bloc78 = match base {
            Assiette::Brut => BaseAssujettie::BruteDeplafonnee,
            Assiette::BrutPlafonne | Assiette::T1Mensuelle => BaseAssujettie::BrutePlafonnee,
            _ => return Err(livree("rubriques_bulletin.codes81")),
        };
        // Un composant sans code a sa propre cotisation au bareme (la formation) ; un code sans taux est un defaut.
        if taux.len() < codes.len() {
            return Err(livree("rubriques_bulletin.codes81"));
        }
        for (code, taux) in codes.iter().zip(taux) {
            let taux = if r.facteur_atmp.is_some() { taux.au_pair(2) } else { taux };
            // Dans le bloc 78 de sa base, une base ne se declarant qu'une fois ; elle l'ouvre, en tete, quand rien d'autre
            // ne la porte (la plafonnee, une fois le FNAL passe a la deplafonnee : `seuils_effectif`).
            let rang = match bar.cotisations_dsn.iter().position(|c| c.bloc78 == bloc78 && c.adhesion.is_none()) {
                Some(rang) => rang,
                None => 0,
            };
            bar.cotisations_dsn.insert(rang, CotisationDsn { base78: base, ..CotisationDsn::sur_le_brut(bloc78, *code, org.clone(), base, taux) });
        }
    }
    Ok(bar)
}

/// La cotisation salariale maladie du regime local d'Alsace-Moselle (CSS
/// L242-13), au bulletin et dans la DSN (bloc 81, code 115).
pub fn bareme_regime_local(mut bar: Pile, ent: &ChampsEntreprise, sal: &SalarieDuContrat) -> R<Pile> {
    if !alsace_moselle(ent, sal) {
        return Ok(bar);
    }
    let Some(rl) = bar.regime_local_alsace_moselle.clone() else {
        return Err(refus(
            socle::du_logiciel!("Le barème de l'année ne porte pas le taux du régime local d'Alsace-Moselle."),
            format!(
                "Barème {} : le salarié travaille en Alsace-Moselle, et le barème \
ne porte pas le taux du régime local (`regime_local_alsace_moselle`).",
                annee(&bar)
            ),
        ));
    };
    let org = org_urssaf(&bar)?;
    bar.rubriques_bulletin.push(Rubrique {
        famille: Some(FamilleDeCotisation::du_moteur("SANTÉ")),
        libelle: Some("Régime local Alsace-Moselle — maladie".into()),
        base: Some(Assiette::Brut),
        taux_sal: Some(rl.taux_sal),
        ..Rubrique::nommee(REGIME_LOCAL)
    });
    bar.cotisations_dsn.push(CotisationDsn {
        paie_la_ligne: Some(REGIME_LOCAL),
        ..CotisationDsn::sur_le_brut(BaseAssujettie::BruteDeplafonnee, rl.code81, org, Assiette::Brut, rl.taux_sal)
    });
    Ok(bar)
}

/// LE SALARIE DOMICILIE HORS DE FRANCE (`fiche::DomicileFiscal::HorsDeFrance`) : ni CSG ni CRDS, que la loi ne doit que
/// par une personne domiciliee en France pour l'impot (CSS L136-1, `atelier/reference/sources/code-de-la-securite-sociale/`),
/// et a leur place la part du salarie de la cotisation maladie, au taux de son statut (CSS L131-9 et D242-3 ; un artiste,
/// 70 % des taux : arrete du 24/01/1975), sur la ligne maladie du bulletin. Elle vaut aussi pour celui dont une
/// convention reserve l'impot a son pays : L131-9 le dit.
pub fn bareme_non_resident(mut bar: Pile, sal: &SalarieDuContrat) -> R<Pile> {
    if sal.champs.domicile_fiscal().assujetti_a_la_csg() {
        return Ok(bar);
    }
    let statut = *sal.statut.exigee(&sal, crate::fiche::CaseSalarie::Statut)?;
    let Some(taux) = bar.non_residents.as_ref().and_then(|nr| nr.maladie.get(&statut).copied()) else {
        return Err(refus(
            socle::du_logiciel!("Le barème de l'année ne porte pas la cotisation maladie d'un salarié domicilié hors de France."),
            format!("Barème {} : pas de taux `non_residents.maladie` pour le statut {statut:?}.", annee(&bar)),
        ));
    };
    bar.rubriques_bulletin.retain(|r| r.base != Some(Assiette::Csg));
    bar.cotisations_dsn.retain(|c| c.base != Some(Assiette::Csg));
    let Some(maladie) = bar.rubriques_bulletin.iter_mut().find(|r| r.id == MALADIE) else {
        return Err(refus(
            socle::du_logiciel!("Le barème de l'année ne porte pas la ligne maladie."),
            format!("Barème {} : pas de rubrique `maladie` où poser la part du salarié non résident.", annee(&bar)),
        ));
    };
    maladie.taux_sal = Some(taux);
    Ok(bar)
}

// ------------------------------------------- la retraite en tranche 1

/// LA REPARTITION DE LA RETRAITE COMPLEMENTAIRE EN TRANCHE 1 d'une branche (tableau n 3 de la fiche Audiens « Taux et
/// repartitions », `retraite_t1_repartition` du socle) : la part employeur, puis la part salariee. Deux ecritures,
/// gardees telles que lues et reecrites ainsi (`Display`) : en pourcentages (« 60/40 »), en fractions (« 2/3-1/3 »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepartitionDeLaTrancheUne {
    /// « 60/40 » : les deux parts en pourcentages.
    EnPourcentages { employeur: u32, salarie: u32 },
    /// « 2/3-1/3 » : les deux parts en fractions (numerateur, denominateur), telles qu'ecrites.
    EnFractions { employeur: (u32, NonZeroU32), salarie: (u32, NonZeroU32) },
}

impl RepartitionDeLaTrancheUne {
    /// La repartition ecrite `texte` : « a/b » (des pourcentages) ou « a/b-c/d » (des fractions), en nombres entiers.
    pub fn lire(texte: &str) -> R<RepartitionDeLaTrancheUne> {
        let faute = || socle::refus!("répartition de la tranche 1 illisible : {}", socle::fichiers::repr(texte));
        let entier = |s: &str| -> R<u32> {
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                return Err(faute());
            }
            s.parse::<u32>().map_err(|_| faute())
        };
        let fraction = |s: &str| -> R<(u32, NonZeroU32)> {
            let (n, d) = s.split_once('/').ok_or_else(faute)?;
            let n = entier(n)?;
            let Some(d) = NonZeroU32::new(entier(d)?) else {
                return Err(socle::refus!("fraction de dénominateur nul : {}", socle::fichiers::repr(s)));
            };
            Ok((n, d))
        };
        match texte.split_once('-') {
            Some((a, b)) => Ok(RepartitionDeLaTrancheUne::EnFractions { employeur: fraction(a)?, salarie: fraction(b)? }),
            None => {
                let (a, b) = texte.split_once('/').ok_or_else(faute)?;
                Ok(RepartitionDeLaTrancheUne::EnPourcentages { employeur: entier(a)?, salarie: entier(b)? })
            }
        }
    }

    /// (part employeur, part salariee) : la part du taux que chacun paie, un coefficient (« 60/40 » : 0,60 et 0,40 ;
    /// « 2/3-1/3 » : deux tiers et un tiers).
    pub fn parts(self) -> (Coefficient, Coefficient) {
        match self {
            RepartitionDeLaTrancheUne::EnPourcentages { employeur, salarie } => (Coefficient::centiemes(employeur), Coefficient::centiemes(salarie)),
            RepartitionDeLaTrancheUne::EnFractions { employeur: (a, b), salarie: (c, d) } => (Coefficient::fraction(a, b), Coefficient::fraction(c, d)),
        }
    }
}

impl std::fmt::Display for RepartitionDeLaTrancheUne {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RepartitionDeLaTrancheUne::EnPourcentages { employeur, salarie } => write!(f, "{}/{}", employeur, salarie),
            RepartitionDeLaTrancheUne::EnFractions { employeur: (a, b), salarie: (c, d) } => write!(f, "{}/{}-{}/{}", a, b, c, d),
        }
    }
}

impl<'de> serde::Deserialize<'de> for RepartitionDeLaTrancheUne {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        RepartitionDeLaTrancheUne::lire(&<String as serde::Deserialize>::deserialize(d)?).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

/// LA COLONNE DE LA REPARTITION DE BRANCHE de la retraite complementaire en tranche 1 (tableau n 3 de la fiche Audiens
/// « Taux et repartitions », `retraite_t1_repartition.par_idcc` du socle) : le permanent, ou l'intermittent de tel statut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColonneDeRepartition {
    Permanent,
    Intermittent(Statut),
}

impl ColonneDeRepartition {
    /// Ce que la branche `b` dit dans cette colonne.
    fn de(self, b: &crate::forme_bareme::RepartitionDeBranche) -> Option<&RepartitionDeLaTrancheUne> {
        match self {
            ColonneDeRepartition::Permanent => b.permanent.as_ref(),
            ColonneDeRepartition::Intermittent(Statut::Artiste) => b.artiste.as_ref(),
            ColonneDeRepartition::Intermittent(Statut::Technicien) => b.technicien.as_ref(),
        }
    }
}

impl std::fmt::Display for ColonneDeRepartition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ColonneDeRepartition::Permanent => f.write_str("permanent"),
            ColonneDeRepartition::Intermittent(s) => f.write_str(s.as_str()),
        }
    }
}

/// Le premier jour ou la repartition d'avant 1999 ne vaut plus.
const PREMIER_JANVIER_1999: Jour = socle::annee!("1999").premier_jour();

/// LA CONVENTION COLLECTIVE DE LA COMPAGNIE, que la retraite complementaire et la prevoyance d'un salarie au mois lisent :
/// vide, elle se demande.
pub fn la_convention(ent: &ChampsEntreprise) -> R<&crate::fiche::Idcc> {
    ent.idcc.dite().ok_or_else(|| {
        CaseARemplir::de_l_entreprise(CaseEntreprise::Idcc).refus(
            socle::echec::Classe::Manque,
            "La convention collective de la compagnie n'est pas dite : la retraite complémentaire et la prévoyance de ce salarié en dépendent.",
        )
    })
}

/// (part patronale, part salariale) de la tranche 1, pour la convention de l'entreprise et la colonne `colonne` de sa
/// branche.
pub fn repartition_t1(bar: &Pile, ent: &ChampsEntreprise, colonne: ColonneDeRepartition) -> R<(Coefficient, Coefficient)> {
    let rep = bar.retraite_t1_repartition.as_ref();
    // La repartition d'avant 1999 vaut pour la compagnie dont la fiche dit une premiere embauche d'avant 1999.
    let embauche_avant_1999 = ent.premiere_embauche.dite().is_some_and(|j| *j < PREMIER_JANVIER_1999);
    let avant_1999 = rep.map(|r| r.avant_1999);
    let repartition = match avant_1999 {
        Some(a) if embauche_avant_1999 => a,
        _ => {
            let idcc = la_convention(ent)?;
            let branche = rep.and_then(|r| r.par_idcc.get(idcc));
            let t = branche.and_then(|b| colonne.de(b));
            match t {
                Some(t) => *t,
                None => {
                    return Err(refus(
                        socle::du_logiciel!("Le barème de l'année ne porte pas la répartition de la retraite complémentaire de cette convention."),
                        format!(
                            "Barème {} : la répartition de la retraite complémentaire en \
tranche 1 n'est pas relevée pour la convention {} ({}). Elle \
se lit dans le tableau n 3 de la fiche Audiens << Taux et \
répartitions >>, puis s'écrit dans `retraite_t1_repartition` \
du socle.",
                            annee(bar),
                            idcc.as_ref(),
                            colonne
                        ),
                    ))
                }
            }
        }
    };
    Ok(repartition.parts())
}

/// Un TAUX global partage (pas un montant) : (part patronale, part salariale). La salariale est arrondie au centieme,
/// la demie vers le bas, la patronale en est le reste. Aucun texte ne dit la regle ; elle est celle que donnent les taux
/// publies par Audiens (`atelier/reference/sources/audiens-parametres-2026/Audiens-Parametres-2026.txt`, p. 3 : 7,87 en
/// 50/50 donne 3,94 a l'employeur et 3,93 au salarie), relevee dans la note de `retraite_t1_repartition` du bareme
/// livre : un constat, pas un fondement.
pub fn parts_t1(total: Taux, sal: Coefficient) -> (Taux, Taux) {
    let part_sal = (total * sal).au_centieme_la_moitie_vers_zero();
    (total - part_sal, part_sal)
}

/// Remplace la retraite de la ligne `retraite_t1` (CEG inchangee). Le 131 de la DSN la suit : il est la somme de ses
/// lignes (`cotisations_dsn`, `lignes`).
fn poser_t1(mut bar: Pile, retraite_pat: Taux, retraite_sal: Taux) -> R<Pile> {
    let ceg = bar.retraite_t1_repartition.as_ref().map(|r| r.ceg.clone()).ok_or_else(|| socle::fichiers::absent("retraite_t1_repartition"))?;
    let (ceg_pat, ceg_sal) = (ceg.pat, ceg.sal);
    let pat = retraite_pat + ceg_pat;
    let sal = retraite_sal + ceg_sal;
    let taux = socle::grandeurs::courte::<Taux>;
    for r in bar.rubriques_bulletin.iter_mut().filter(|r| r.id == RETRAITE_T1) {
        r.taux_pat = Some(TauxDate(taux(pat)));
        r.taux_sal = Some(taux(sal));
        if r.composants_pat.as_deref().is_some_and(|l| !l.is_empty()) {
            r.composants_pat = Some(vec![taux(retraite_pat), taux(ceg_pat)]);
            r.composants_sal = Some(vec![taux(retraite_sal), taux(ceg_sal)]);
        }
    }
    Ok(bar)
}

/// La retraite complementaire en tranche 1, quand elle n'est pas celle du
/// corps du bareme : la repartition de la branche pour un permanent, le taux
/// d'une organisation patronale pour un intermittent non cadre.
pub fn bareme_retraite_t1(bar: Pile, ent: &ChampsEntreprise, sal: &SalarieDuContrat, nat: Option<&Nature>) -> R<Pile> {
    let Some(rep) = bar.retraite_t1_repartition.clone() else { return Ok(bar) };
    if nat.is_some_and(|n| n.mensuelle()) {
        match bar.rubrique(&RETRAITE_T1) {
            Some(l) if matches!(l.base, Some(Assiette::T1Mensuelle | Assiette::T1MensuelleX115)) => {}
            _ => return Ok(bar),
        }
        let (_, part_sal) = repartition_t1(&bar, ent, ColonneDeRepartition::Permanent)?;
        let (p, s) = parts_t1(rep.taux_droit_commun, part_sal);
        return poser_t1(bar, p, s);
    }
    let couche = match ent.organisation_patronale.dite().and_then(|o| bar.organisation(o)) {
        Some((_, c)) if c.applicable => c.clone(),
        _ => return Ok(bar),
    };
    let statut = *sal.statut.exigee(&sal, crate::fiche::CaseSalarie::Statut)?;
    let taux = couche.retraite_t1.as_ref().and_then(|t| match statut {
        Statut::Artiste => t.artiste,
        Statut::Technicien => t.technicien,
    });
    let Some(taux) = taux else { return Ok(bar) };
    if let Some(avant) = couche.adhesion_avant {
        let Some(depuis) = ent.organisation_patronale_depuis.dite().copied() else {
            return Err(socle::refus!(
                "Fiche Employeur : l'adhésion à {} ne donne son taux de \
retraite ({} %) qu'aux adhérents d'avant le {}. Renseigner \
« Adhérente depuis le » : le logiciel ne le devine pas.",
                couche.libelle,
                socle::grandeurs::ecrit::texte::dit(courte(taux)),
                avant.jj_mm_aaaa()
            ));
        };
        if depuis >= avant {
            return Ok(bar);
        }
    }
    if est_cadre(sal) {
        return Err(refus(
            "La retraite complémentaire d'un cadre intermittent ne se lit pas pour cette adhésion : la demander à Audiens.",
            format!(
                "{}cadre : l'adhésion de la compagnie a {} porte la retraite \
complémentaire des {}s intermittents à {} % en tranche 1, et la \
source (Audiens, tableau n 2) ne dit pas si elle vaut pour un \
cadre, dont le taux n'est déjà pas celui d'un non cadre. À \
demander à Audiens, puis à écrire dans la couche de \
`par_organisation_patronale` du socle.",
                // Un salarie sans nom : la phrase commence au statut.
                sal.nom.remplie().iter().map(|n| format!("{}, ", n)).collect::<String>(),
                couche.libelle,
                statut,
                socle::grandeurs::ecrit::texte::dit(courte(taux))
            ),
        ));
    }
    let (_, part_sal) = repartition_t1(&bar, ent, ColonneDeRepartition::Intermittent(statut))?;
    let (p, s) = parts_t1(taux, part_sal);
    poser_t1(bar, p, s)
}

/// Les cotisations DSN qu'une section de categorie AJOUTE (`cotisations_ajoutees`) : l'Apec d'un cadre, qui se declare
/// a part depuis la norme 2026.1 (« 132 - Cotisation Apec », a cote de « 131 - Cotisation regime unifie Agirc-Arrco »,
/// cahier technique 2026.1 p. 302 et 305). Chacune se place juste apres la derniere cotisation de code `apres` sur la
/// meme base 78 : elle partage son bloc 78 (`dsn::bases_et_cotisations` ouvre un bloc par base). Sans elle, refus : une
/// cotisation posee ailleurs que sous la base qu'elle suit changerait les blocs 78 sans que rien ne le dise.
fn ajouter_cotisations(cots: &mut Vec<CotisationDsn>, ajouts: &[CotisationDsn], nom: &crate::forme_bareme::CategorieDuBareme, an: &str) -> R<()> {
    for a in ajouts {
        let mut x = a.clone();
        // Le code de la cotisation ajoutee, tel que le refus le cite.
        let cite = match a.code81 {
            Some(c) => c.code(),
            None => "(sans code 81)",
        };
        let apres = x.apres.take().ok_or_else(|| {
            socle::echec::a_la_cle(
                socle::du_logiciel!("Le barème de l'année est incomplet."),
                &format!("par_categorie.{}.cotisations_ajoutees.apres", nom),
                cite,
            )
        })?;
        let i = cots.iter().rposition(|c| c.code81 == Some(apres) && c.base78 == a.base78).ok_or_else(|| {
            socle::echec::a_la_cle(
                socle::du_logiciel!("Le barème de l'année est incomplet : une cotisation ajoutée ne se place pas au hasard."),
                &format!("par_categorie.{}.cotisations_ajoutees", nom),
                format!(
                    "barème {} : la cotisation {} se place après une cotisation {} sur la base {}, que la pile de barème de ce contrat ne déclare pas",
                    an, cite, apres, a.base78
                ),
            )
        })?;
        cots.insert(i + 1, x);
    }
    Ok(())
}

/// Le bareme du statut, avec la surcouche cadre si la fiche le dit : la
/// section `par_categorie.cadre` (un intermittent) ou `cadre_permanent`.
pub fn bareme_cadre(mut bar: Pile, sal: &SalarieDuContrat, nat: Option<&Nature>) -> R<Pile> {
    if !est_cadre(sal) {
        return Ok(bar);
    }
    let mensuelle = mensuelle(nat);
    let nom = if mensuelle { CADRE_PERMANENT } else { CADRE };
    let Some(mut sec) = bar.par_categorie.get(&nom).cloned() else {
        return Err(refus(
            socle::du_logiciel!("Le barème de l'année ne sait pas payer un cadre."),
            format!(
                "Cadre (statut catégoriel 01){} : le barème {} n'a pas de section \
par_categorie['{}']. Prévoyance, retraite et Apec d'un \
cadre ne sont pas celles d'un non-cadre{}.",
                if mensuelle { " en contrat permanent" } else { "" },
                annee(&bar),
                nom,
                if mensuelle {
                    ", et celles d'un cadre permanent ne sont pas celles d'un cadre \
intermittent : ses tranches sont mensuelles"
                } else {
                    ""
                }
            ),
        ));
    };
    // Un cadre d'un statut donne, quand la convention le distingue.
    let st = *sal.statut.exigee(&sal, crate::fiche::CaseSalarie::Statut)?;
    if let Some(sous) = sec.par_statut.as_ref().and_then(|p| p.get(&st)).cloned() {
        for (rid, champs) in sous.rubriques.iter().flatten() {
            par_dessus(sec.rubriques.get_or_insert_with(BTreeMap::new).entry(rid.clone()).or_default(), champs);
        }
        if let Some(l) = sous.rubriques_retirees {
            sec.rubriques_retirees.get_or_insert_with(Vec::new).extend(l);
        }
        if let Some(l) = sous.rubriques_ajoutees {
            sec.rubriques_ajoutees.get_or_insert_with(Vec::new).extend(l);
        }
        if let Some(l) = sous.cotisations_ajoutees {
            sec.cotisations_ajoutees.get_or_insert_with(Vec::new).extend(l);
        }
        for (cle, champs) in sous.cotisations_dsn.iter().flatten() {
            cotisation_par_dessus(sec.cotisations_dsn.get_or_insert_with(BTreeMap::new).entry(cle.clone()).or_default(), champs);
        }
    }
    // Les rubriques du corps que la categorie remplace par les siennes (la tranche 2 et la CET de l'annee d'un non-cadre,
    // pour un cadre intermittent) se retirent d'abord.
    if let Some(retirees) = &sec.rubriques_retirees {
        bar.rubriques_bulletin.retain(|r| !retirees.contains(&r.id));
    }
    for r in &mut bar.rubriques_bulletin {
        if let Some(m) = sec.rubriques.as_ref().and_then(|mods| mods.get(&r.id)) {
            modifier(r, m);
        }
    }
    // Les ajouts se placent « apres » une rubrique -- existante ou ajoutee
    // juste avant --, dans l'ordre du bareme.
    for a in sec.rubriques_ajoutees.iter().flatten() {
        let mut x = a.clone();
        let apres = x.apres.take();
        let i = apres.and_then(|p| rang(&bar.rubriques_bulletin, &p));
        insere(&mut bar.rubriques_bulletin, i, x);
    }
    if sec.cotisation_prevoyance_retraite_supp.is_some() {
        bar.cotisation_prevoyance_retraite_supp = sec.cotisation_prevoyance_retraite_supp.clone();
    }
    let an = annee(&bar);
    // Chaque modification nomme une cotisation du bareme : le socle le verifie a sa lecture (`modifications_qui_nomment`).
    for c in &mut bar.cotisations_dsn {
        let mods: Vec<&CotisationModifiee> = sec.cotisations_dsn.iter().flatten().filter(|(cle, _)| cle.nomme(c)).map(|(_, m)| m).collect();
        for m in mods {
            modifier_cotisation(c, m);
        }
    }
    if let Some(ajouts) = &sec.cotisations_ajoutees {
        ajouter_cotisations(&mut bar.cotisations_dsn, ajouts, &nom, &an)?;
    }
    Ok(bar)
}

/// CHAQUE MODIFICATION D'UNE COTISATION DE LA DSN QUE LE SOCLE LIVRE ECRIT DANS UNE CATEGORIE NOMME UNE COTISATION QU'IL
/// DECLARE, verifie a sa lecture (`forme_bareme::lire_le_socle`), comme la surcouche de la compagnie a sa
/// fusion (`contexte::modifier_cotisations`) : une modification qui ne nomme rien ne s'appliquerait a rien, sans rien dire
/// (`bareme_cadre`). Les sections lues : `par_categorie` (la categorie, et chacun de ses statuts) et la couche de chaque
/// convention (`par_convention.<idcc>.bareme.par_categorie`, ses statuts). La pile d'un statut : le corps (un statut du
/// corps, `statuts`) ou la section du statut (`bareme_du_statut`), et les cotisations des natures que la pile empile ;
/// celle d'une categorie entiere, les piles de tous les statuts.
pub(crate) fn modifications_qui_nomment(pile: &Pile) -> R<()> {
    let natures: Vec<&CotisationDsn> = pile.par_nature.values().filter_map(|n| n.cotisations_dsn.as_ref()).flatten().collect();
    let du_statut = |s: &Statut| -> Vec<&CotisationDsn> {
        let propres = match pile.par_statut.get(s).and_then(|c| c.cotisations_dsn.as_ref()) {
            Some(l) if !pile.statuts.contains(s) => l,
            _ => &pile.cotisations_dsn,
        };
        propres.iter().chain(natures.iter().copied()).collect()
    };
    let tous: Vec<&CotisationDsn> =
        pile.cotisations_dsn.iter().chain(pile.par_statut.values().filter_map(|c| c.cotisations_dsn.as_ref()).flatten()).chain(natures.iter().copied()).collect();
    let verifier = |mods: Option<&BTreeMap<crate::code_cotisation::CleDeCotisationDsn, CotisationModifiee>>, cotisations: &[&CotisationDsn], ou: String| -> R<()> {
        match mods.into_iter().flatten().find(|(cle, _)| !cotisations.iter().any(|c| cle.nomme(c))) {
            Some((cle, _)) => Err(socle::echec::a_la_cle(
                socle::du_logiciel!("Le barème de l'année modifie une cotisation de la DSN qu'il ne déclare pas."),
                &ou,
                format!("barème {} : la cotisation {} ne nomme aucune cotisation de la DSN du barème", pile.annee, cle),
            )),
            None => Ok(()),
        }
    };
    let par_statut = |statuts: Option<&BTreeMap<Statut, crate::forme_bareme::CoucheCategorie>>, ou: &str| -> R<()> {
        for (s, sous) in statuts.into_iter().flatten() {
            verifier(sous.cotisations_dsn.as_ref(), &du_statut(s), format!("{}.par_statut.{}.cotisations_dsn", ou, s))?;
        }
        Ok(())
    };
    for (cat, sec) in &pile.par_categorie {
        verifier(sec.cotisations_dsn.as_ref(), &tous, format!("par_categorie.{}.cotisations_dsn", cat))?;
        par_statut(sec.par_statut.as_ref(), &format!("par_categorie.{}", cat))?;
    }
    for (idcc, conv) in &pile.par_convention {
        for (cat, m) in conv.bareme.iter().flat_map(|b| b.par_categorie.iter().flatten()) {
            par_statut(m.par_statut.as_ref(), &format!("par_convention.{}.bareme.par_categorie.{}", idcc, cat))?;
        }
    }
    // Le statut dans une nature modifie les cotisations que la pile porte apres la nature : les siennes, ou, quand elle
    // n'en ecrit pas, celles du statut (`bareme_du_statut_dans_la_nature`).
    for (n, sec) in &pile.par_nature {
        for (s, sous) in sec.par_statut.iter().flatten() {
            let apres_la_nature: Vec<&CotisationDsn> = match &sec.cotisations_dsn {
                Some(l) => l.iter().collect(),
                None => du_statut(s),
            };
            verifier(sous.cotisations_dsn.as_ref(), &apres_la_nature, format!("par_nature.{}.par_statut.{}.cotisations_dsn", n.population(), s))?;
        }
    }
    Ok(())
}

/// LE TAUX PATRONAL D'UNE RUBRIQUE QUE PLUSIEURS ORGANISMES ENCAISSENT EST LA SOMME DE SES COMPOSANTS
/// (`Rubrique::composants_encaisses`), pose a la lecture du socle (`forme_bareme::decoder_le_socle`) : un taux ne s'ecrit
/// qu'une fois. Une rubrique qui ecrit aussi son taux patronal : un defaut du bareme livre.
pub(crate) fn taux_des_composants(pile: &mut Pile) -> R<()> {
    fn poser(rubriques: &mut [Rubrique], ou: &str, annee: Annee) -> R<()> {
        for r in rubriques.iter_mut() {
            let Some(composants) = &r.composants_encaisses else { continue };
            if r.taux_pat.is_some() {
                return Err(socle::echec::a_la_cle(
                    socle::du_logiciel!("Le barème livré compose mal une ligne."),
                    &format!("{}.{}", ou, r.id),
                    format!("barème {} : la ligne écrit son taux patronal et ses composants encaissés", annee),
                ));
            }
            let mut somme = Taux::ZERO;
            for c in composants {
                somme += c.taux;
            }
            r.taux_pat = Some(crate::forme_bareme::TauxDate(somme));
        }
        Ok(())
    }
    let annee = pile.annee;
    poser(&mut pile.rubriques_bulletin, "rubriques_bulletin", annee)?;
    for (s, couche) in pile.par_statut.iter_mut() {
        if let Some(rubriques) = couche.rubriques_bulletin.as_mut() {
            poser(rubriques, &format!("par_statut.{}.rubriques_bulletin", s), annee)?;
        }
    }
    Ok(())
}

// ------------------------------------------------ la prevoyance de branche

pub mod prevoyance;

/// L'affiliation d'un permanent a la prevoyance de sa convention collective, un mois donne (`affiliation_prevoyance`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AffiliationPrevoyance {
    /// Pas affilie : la convention n'a pas de regime pour lui (non cadre sans regime de branche), ou l'anciennete qui
    /// l'ouvre n'est pas atteinte -- sa cotisation est nulle (`prevoyance::Cotisation::SansRegime`, `PasDue`).
    NonAffilie,
    /// Affilie des l'embauche.
    DesLEmbauche,
    /// Affilie depuis ce jour : l'anciennete dans la branche que la fiche date (`prevoyance_branche_depuis`) l'a ouverte.
    Le(Jour),
    /// Affilie, au plus tard depuis ce jour : la fiche ne date pas l'entree dans la branche, seulement l'anciennete dans
    /// l'entreprise -- assez pour la cotisation, pas pour dire quand l'affiliation a commence.
    AuPlusTardLe(Jour),
}

/// L'affiliation d'un permanent a la prevoyance de sa convention au `fin` de la periode, selon la regle de sa
/// cotisation : le meme regime, la meme anciennete (`bareme_prevoyance`).
pub fn affiliation_prevoyance(ent: &ChampsEntreprise, sal: &SalarieDuContrat, au_mois: &AuMois, fin: &Jour) -> R<AffiliationPrevoyance> {
    prevoyance::affiliation(sal, au_mois, est_cadre(sal), fin, ent)
}

/// La somme des parts d'une base `a` a chacun des taux `taux` (en pourcent), chacune arrondie au centime : une ligne
/// dont la part se compose de plusieurs taux.
pub fn somme_pct(a: socle::grandeurs::Montant, taux: &[Taux]) -> socle::grandeurs::Montant {
    taux.iter().fold(socle::grandeurs::Montant::ZERO, |m, t| m + a.fois_taux(*t).au_centime())
}

// ------------------------------------------------------------ les risques AT/MP de l'arrete de l'annee



/// UN RISQUE AT/MP QUE LE SOCLE DE L'ANNEE CONNAIT (`risques_atmp.codes`), tel que l'annexe 1 de l'arrete de tarification
/// de l'annee l'ecrit (`atelier/reference/sources/tarification-atmp/`, transcription des annexes l. 497-561).
#[derive(Debug, Clone, PartialEq)]
pub struct RisqueAtmp {
    /// Le code, dans la forme de la DSN (S21.G00.40.040), sans point : `923AD`.
    pub code: CodeRisqueAt,
    /// Le code tel que l'arrete le nomme (`92.3AD`, `CodeRisqueAt::a_l_arrete`) ; rien pour 999ZZ.
    pub code_arrete: Option<CodeRisqueAt>,
    pub libelle: String,
    pub precisions: Option<String>,
    /// Le taux net collectif de l'annexe 1, en pourcentage ; rien pour 999ZZ.
    pub taux: Option<Taux>,
    /// « TC » : le taux reste collectif quel que soit l'effectif (D. 242-6-14, I ; art. 5 de l'arrete).
    pub tc: bool,
    /// Le groupe et le taux de l'annexe 3, en Alsace-Moselle (art. 4 de l'arrete ; D. 242-35, non releve).
    pub alsace_moselle: Option<(GroupeAlsaceMoselle, Taux)>,
}

/// LE GROUPE D'UN RISQUE EN ALSACE-MOSELLE : le numero du groupe de l'annexe 3 de l'arrete de tarification de l'annee
/// (`atelier/reference/sources/tarification-atmp/`), auquel l'annexe donne son taux collectif. Un numero, pas une
/// quantite : il ne se compte pas, il se lit tel que le bareme livre l'ecrit (`risques_atmp.codes`, `alsace_moselle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupeAlsaceMoselle(u32);

impl GroupeAlsaceMoselle {
    /// Le groupe que le moteur nomme, ecrit en Rust (un exemple d'un test).
    pub const fn du_moteur(numero: u32) -> GroupeAlsaceMoselle {
        GroupeAlsaceMoselle(numero)
    }
}

impl<'de> serde::Deserialize<'de> for GroupeAlsaceMoselle {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(GroupeAlsaceMoselle)
    }
}

/// LE CODE RISQUE AT/MP (S21.G00.40.040, `X [5,6]`, « Table RAT - Codes risque ATMP ») : trois chiffres et deux
/// caracteres, suivis du « B » du taux bureau s'il est sur la notification (`norme-dsn/texte/bloc-S21.G00.40.txt`
/// l. 1229-1240) ; 999ZZ sans notification. Il s'ecrit comme la DSN l'ecrit (`923AD`) ; l'arrete de tarification
/// l'ecrit avec un point apres ses deux premiers chiffres (`92.3AD`, `de_l_arrete`, `a_l_arrete`). Une saisie se range
/// d'abord sans blancs de bord, sans point ni espace, en capitales (`rangee`). Que portent la case du taux AT/MP de la
/// fiche, un risque de l'arrete, le taux AT/MP du bareme, ce que la lecture d'une DSN garde, la notification de la
/// CARSAT et ce que le simulateur annonce.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct CodeRisqueAt(std::borrow::Cow<'static, str>);

impl CodeRisqueAt {
    /// Le code ecrit `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<CodeRisqueAt> {
        if !code_risque_valide(texte) {
            return Err(socle::refus!(
                "Code risque « {} » : trois chiffres et deux lettres ou chiffres, suivis du « B » du taux bureau s'il est sur la notification (923AD, 602MDB). Il se lit à côté du taux, dans le compte AT/MP sur net-entreprises.",
                texte
            ));
        }
        Ok(CodeRisqueAt(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// Le code tel que l'arrete l'ecrit, un point apres ses deux premiers chiffres (`92.3AD`).
    pub fn de_l_arrete(texte: &str) -> R<CodeRisqueAt> {
        match (texte.get(..2), texte.get(2..3), texte.get(3..)) {
            (Some(a), Some("."), Some(b)) => CodeRisqueAt::lire(&format!("{}{}", a, b)),
            _ => Err(socle::refus!("Code risque de l'arrêté « {} » : deux chiffres, un point, puis la suite du code (92.3AD).", texte)),
        }
    }

    /// LE CODE QUE LE MOTEUR NOMME, ecrit en Rust.
    pub const fn du_moteur(code: &'static str) -> CodeRisqueAt {
        CodeRisqueAt(std::borrow::Cow::Borrowed(code))
    }

    /// Le texte saisi `texte` dans sa forme, avant d'etre lu : sans blancs de bord, sans point ni espace, en capitales.
    pub fn rangee(texte: &str) -> String {
        texte.trim_matches(socle::texte::blanc).replace(['.', ' '], "").to_uppercase()
    }

    /// Ce qui refuse `texte` a la saisie ; rien pour un texte vide (la case vide s'ecrit nulle).
    pub fn faute(texte: &str) -> Option<String> {
        if texte.is_empty() {
            return None;
        }
        CodeRisqueAt::lire(texte).err().map(|e| e.phrase)
    }

    /// Le code de cinq signes que la notification de la CARSAT ecrit, suivi du « B » du taux bureau.
    pub fn avec_bureau(&self) -> R<CodeRisqueAt> {
        CodeRisqueAt::lire(&format!("{}B", self.0))
    }

    /// Le code tel que l'arrete l'ecrit (`92.3AD`).
    pub fn a_l_arrete(&self) -> String {
        format!("{}.{}", &self.0[..2], &self.0[2..])
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CodeRisqueAt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> serde::Deserialize<'de> for CodeRisqueAt {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = <String as serde::Deserialize>::deserialize(d)?;
        CodeRisqueAt::lire(&socle::forme::range_si_saisi(texte, CodeRisqueAt::rangee)).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

/// L'ECRITURE DE L'ARRETE d'un code risque (`92.3AD`), la ou un fichier livre la porte (`risques_atmp.codes`,
/// `code_arrete`) : lue par `CodeRisqueAt::de_l_arrete` ; absente ou nulle, aucune.
pub mod ecrit_a_l_arrete {
    use serde::Deserialize;

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<super::CodeRisqueAt>, D::Error> {
        match Option::<String>::deserialize(d)? {
            Some(t) => super::CodeRisqueAt::de_l_arrete(&t).map(Some).map_err(|e| serde::de::Error::custom(e.phrase)),
            None => Ok(None),
        }
    }
}

/// Le code sans notification de la CARSAT (S21.G00.40.040, `norme-dsn/texte/bloc-S21.G00.40.txt` l. 1236-1252) : la DSN
/// interdit alors le taux (SIG-11, l. 1311-1313).
pub const SANS_NOTIFICATION: CodeRisqueAt = CodeRisqueAt::du_moteur("999ZZ");

/// LE TAUX QUE L'ARRETE FIXE pour ce risque : le taux net collectif de l'annexe 1 quand il s'applique, c'est-a-dire pour
/// un risque « TC » quel que soit l'effectif (D. 242-6-14, I), et pour un autre quand le taux collectif lui vaut
/// (`collectif` : un etablissement nouvellement cree, `etablissement_neuf`). Rien quand le taux est celui que la CARSAT
/// notifie, ou qu'il n'y en a pas (999ZZ). Rien en Alsace-Moselle (`alsace_moselle`) : l'annexe 3 y fixe d'autres taux
/// collectifs, sans lettres TC, en application de D. 242-35, qui n'est pas releve : le taux se saisit.
pub fn taux_de_l_arrete(r: &RisqueAtmp, collectif: bool, alsace_moselle: bool) -> Option<Taux> {
    if alsace_moselle {
        None
    } else if r.tc || collectif {
        r.taux
    } else {
        None
    }
}

/// Les risques que la pile `bar` connait (`risques_atmp` de son socle).
pub fn risques_de(bar: &Pile) -> Vec<RisqueAtmp> {
    let deux = |t: &Taux| t.a_deux_decimales();
    let texte = |t: &Option<String>| dit(t).map(|s| s.trim()).filter(|s| !s.is_empty()).map(String::from);
    bar.risques_atmp
        .iter()
        .flat_map(|r| &r.codes)
        .map(|r| RisqueAtmp {
            code: r.code.clone(),
            code_arrete: r.code_arrete.clone(),
            libelle: r.libelle.trim().to_string(),
            precisions: texte(&r.precisions),
            taux: r.taux.as_ref().map(deux),
            tc: r.tc,
            alsace_moselle: r.alsace_moselle.as_ref().map(|a| (a.groupe, deux(&a.taux))),
        })
        .collect()
}

/// La derniere annee de cotisations a laquelle s'applique D. 242-6-17 dans sa version LEGIARTI000022446511 : la version
/// issue du decret n° 2026-951 s'applique aux cotisations dues a compter de 2027 (sa note,
/// `code-de-la-securite-sociale/xml/D242-6-17.xml`).
const DERNIERE_ANNEE_D242_6_17_DE_2012: Annee = socle::annee!("2026");

/// « Les deux annees civiles suivantes » l'annee de la creation (D. 242-6-17).
const ANNEES_D_UN_ETABLISSEMENT_NEUF: Duree<EnMois> =Duree::annees(2);

/// UN ETABLISSEMENT NOUVELLEMENT CREE EN `an` : « les taux nets collectifs sont applicables aux etablissements nouvellement
/// crees durant l'annee de leur creation et les deux annees civiles suivantes, quel que soit leur effectif ou celui de
/// l'entreprise dont ils relevent » (D. 242-6-17, version applicable aux cotisations jusqu'a 2026,
/// `code-de-la-securite-sociale/xml-anterieur/D242-6-17.xml`) : l'annee de son ouverture et les deux suivantes, le taux de
/// l'arrete pour son risque, TC ou non (`routes::atmp`, qui l'inscrit). Ce que cet article excepte (un
/// etablissement issu d'un precedent, le taux unique d'une entreprise qui l'a choisi) se dit par le taux notifie. A compter
/// de 2027, la version du decret n° 2026-951 ne se lit pas ici.
pub fn etablissement_neuf(e: &Etablissement, an: Annee) -> bool {
    e.ouverture.dite().is_some_and(|o| an <= DERNIERE_ANNEE_D242_6_17_DE_2012 && (o.annee() == an || an.les_precedentes(ANNEES_D_UN_ETABLISSEMENT_NEUF).contains(&o.annee())))
}

/// L'etablissement est-il dans le Haut-Rhin, le Bas-Rhin ou la Moselle (art. 4 de l'arrete) ? Lu dans les deux premiers
/// chiffres de son code postal (68, 67, 57) : une inference, le code postal suivant le numero du departement dans ces trois
/// departements.
pub fn en_alsace_moselle(code_postal: Option<&str>) -> bool {
    matches!(code_postal.and_then(|c| c.trim().get(..2)), Some("57" | "67" | "68"))
}

#[cfg(test)]
mod tests_risques_atmp {
    use super::*;

    /// L'annee que le test ecrit (`AAAA`), lue par sa forme.
    fn an(ecrit: &str) -> Annee {
        socle::forme::lire_texte(ecrit, "l'annee du test").unwrap()
    }

    /// 92.3AD est « TC » a 1,50 % en 2026 (`tarification-atmp/legifrance-arrete-tarification-atmp-2026-complet-20261029.txt`,
    /// annexe 1, l. 496-498) : son taux est celui de l'arrete quel que soit l'effectif
    /// (D. 242-6-14, I) ; 92.1CC, sans TC (l. 489-493), ne l'a que pour un etablissement nouvellement cree, l'annee de son
    /// ouverture et les deux suivantes (D. 242-6-17, version applicable aux cotisations de 2026,
    /// `code-de-la-securite-sociale/xml-anterieur/D242-6-17.xml`) ; en Alsace-Moselle, l'annexe 3 vaut et le taux se saisit
    /// (art. 4).
    #[test]
    fn le_taux_d_un_risque_tc_est_celui_de_l_arrete_quel_que_soit_l_effectif() {
        let socle = crate::contexte::socle_livre_au(&an("2026").premier_jour()).unwrap().unwrap();
        let r = risques_de(&socle).into_iter().find(|r| r.code.as_str() == "923AD").unwrap();
        assert_eq!((r.code.as_str(), r.code_arrete.as_ref().map(CodeRisqueAt::a_l_arrete).as_deref(), r.tc), ("923AD", Some("92.3AD"), true));
        let taux = |t: &str| socle::grandeurs::lu::tapee::<Taux>(t).unwrap();
        assert_eq!(taux_de_l_arrete(&r, false, false), Some(taux("1,50")));
        assert_eq!(taux_de_l_arrete(&r, true, true), None);
        assert_eq!(r.alsace_moselle, Some((GroupeAlsaceMoselle::du_moteur(3), taux("3,34"))));
        let gestion = risques_de(&socle).into_iter().find(|r| r.code.as_str() == "921CC").unwrap();
        assert_eq!(taux_de_l_arrete(&gestion, true, false), Some(taux("1,07")));
        assert_eq!(taux_de_l_arrete(&gestion, false, false), None);
        let sans = risques_de(&socle).into_iter().find(|r| r.code == SANS_NOTIFICATION).unwrap();
        assert_eq!(taux_de_l_arrete(&sans, true, false), None);
        let ouvert = |le: &str| Etablissement { ouverture: Some(socle::forme::lire_texte(&format!("\"{}\"", le), "le jour du test").unwrap()), ..Etablissement::default() };
        assert!(etablissement_neuf(&ouvert("2024-06-01"), an("2026")));
        assert!(!etablissement_neuf(&ouvert("2023-12-01"), an("2026")));
    }

    /// Un taux vaut a partir de sa date ; celui d'un risque sans TC ne vaut que pour l'annee de cette date (inference : la
    /// CARSAT le notifie chaque annee, l'arrete est « pour l'annee », et D. 242-6-15 borne sa variation « d'une annee sur
    /// l'autre », `code-de-la-securite-sociale/xml-anterieur/D242-6-15.xml`) : l'annee suivante, il se demande. Celui d'un
    /// risque « TC » vaut jusqu'a la ligne suivante, celle que l'arrete de l'annee inscrit (D. 242-6-14, I).
    #[test]
    fn un_taux_notifie_sans_tc_ne_vaut_pas_au_dela_de_son_annee() {
        let (a25, a26) = (an("2025"), an("2026"));
        let s26 = crate::contexte::socle_livre_au(&a26.premier_jour()).unwrap().unwrap();
        let ligne = |code: &str, t: Taux| crate::fiche::TauxAtmp {
            code_risque: Some(CodeRisqueAt::lire(code).unwrap()),
            valeur: Some(t),
            depuis: Some(a25.premier_jour()),
            ..Default::default()
        };
        let (t210, t165) = (socle::grandeurs::lu::tapee::<Taux>("2,1").unwrap(), socle::grandeurs::lu::tapee::<Taux>("1,65").unwrap());
        let t = taux_atmp_de_l_annee(&ligne("921CC", t210), a25, Some(&s26), false).unwrap().unwrap();
        assert_eq!(t.valeur.map(socle::texte::pourcent).as_deref(), Some("2,10 %"));
        assert!(taux_atmp_de_l_annee(&ligne("921CC", t210), a26, Some(&s26), false).unwrap().is_err());
        // Pas encore notifie, il continue l'annee suivante (fiche 863), pas celle d'apres.
        assert_eq!(taux_atmp_applique(&ligne("921CC", t210), a26, Some(&s26), false).unwrap().unwrap().valeur, Some(t210));
        assert!(taux_atmp_applique(&ligne("921CC", t210), an("2027"), Some(&s26), false).unwrap().is_err());
        assert_eq!(taux_atmp_de_l_annee(&ligne("923AD", t165), a26, Some(&s26), false).unwrap().unwrap().valeur.map(socle::texte::pourcent).as_deref(), Some("1,65 %"));
        assert!(taux_atmp_de_l_annee(&ligne("923AD", t165), a26, Some(&s26), true).unwrap().is_err());
        assert!(taux_atmp_de_l_annee(&crate::fiche::TauxAtmp { valeur: Some(t165), ..Default::default() }, a26, Some(&s26), false).is_none());
    }
}

#[cfg(test)]
mod tests_detail_urssaf {
    use super::*;

    /// L'EQUIVALENCE DU BORDEREAU ET DU DETAIL PAR SALARIE (guide Urssaf, § 1.1.1, `atelier/reference/sources/editeur-dsn/
    /// guide-urssaf-regularisation-v5.2-20261019.txt` l. 219-254) : sous la base 03, les taux 068, 074, 075 et 076 font le
    /// taux deplafonne du CTP ; sous la base 02, le 076 son taux plafonne. Le CTP est le 100, ou le 312 d'un artiste ; ses
    /// taux sont ceux de la table livree.
    #[test]
    fn le_detail_par_salarie_fait_le_taux_du_ctp() {
        use CodeCotisation81 as C;
        let table = include_str!("../../../../logiciel/donnees/urssaf-codes-types-personnel.csv");
        for (jour, debut) in [("2025-12-31", "2024-01-01"), ("2026-12-31", "2026-01-01")] {
            let jour: Jour = socle::forme::lire_texte(&format!("\"{}\"", jour), "le jour du test").unwrap();
            let socle = crate::contexte::socle_livre_au(&jour).unwrap().unwrap();
            for (statut, ctp) in [(Statut::Artiste, "312"), (Statut::Technicien, "100")] {
                let ligne = table.lines().find(|l| l.starts_with(&format!("'{}';", ctp)) && l.split(';').nth(7) == Some(debut)).unwrap();
                let taux = |i: usize| socle::grandeurs::lu::norme::<Taux>(ligne.split(';').nth(i).unwrap()).unwrap();
                let du_statut = bareme_du_statut((*socle).clone(), statut).unwrap();
                let cdi = crate::natures::natures().unwrap().iter().find(|n| n.bareme().is_some() && !n.stage()).cloned().unwrap();
                let permanent = bareme_du_statut_dans_la_nature(bareme_de_la_nature(du_statut.clone(), &cdi).unwrap(), &cdi, statut);
                let mut piles = vec![du_statut, permanent.clone()];
                if statut == Statut::Technicien {
                    // Le stagiaire d'une compagnie de cinquante salaries : son FNAL n'est plus sur la base plafonnee, que la
                    // vieillesse ouvre alors seule.
                    let mut stage = bareme_du_stage(permanent).unwrap();
                    stage.cotisations_dsn.retain(|c| c.bloc78 != BaseAssujettie::BrutePlafonnee);
                    piles.push(stage);
                }
                for pile in piles {
                    let pile = bareme_du_detail_urssaf(pile).unwrap();
                    let somme = |bloc: BaseAssujettie, codes: &[C]| {
                        let siennes = pile.cotisations_dsn.iter().filter(|c| c.bloc78 == bloc && c.code81.is_some_and(|x| codes.contains(&x)));
                        siennes.fold(Taux::points(0), |s, c| s + c.taux.unwrap().0)
                    };
                    assert_eq!(somme(BaseAssujettie::BruteDeplafonnee, &[C::SolidariteAutonomie, C::AllocationsFamiliales, C::AssuranceMaladie, C::AssuranceVieillesse]), taux(5), "{} {} deplafonne", ctp, debut);
                    assert_eq!(somme(BaseAssujettie::BrutePlafonnee, &[C::AssuranceVieillesse]), taux(4), "{} {} plafonne", ctp, debut);
                }
            }
        }
    }
}

/// LE TAUX AT/MP DE L'ANNEE `an`, d'apres la ligne de la case en vigueur (`dit`, `fiche::TauxAtmp`, celle du siege ou
/// d'un etablissement) : la paie ne lit que la case, que l'import, la notification recue, la saisie et le taux collectif
/// de l'arrete ecrivent (`routes::atmp`). Le taux vaut a partir de sa date (`depuis`). Celui d'un risque sans
/// « TC » (ou en Alsace-Moselle, art. 4 de l'arrete : l'annexe 3 n'a pas de TC) ne vaut pas au-dela du 31 decembre de
/// l'annee de cette date : la CARSAT le notifie chaque annee (inference ; l'arrete est « pour l'annee », et D. 242-6-15 borne
/// la variation du taux notifie « d'une annee sur l'autre », `code-de-la-securite-sociale/xml-anterieur/D242-6-15.xml`).
/// Celui d'un risque « TC » (D. 242-6-14, I, `socle_an`) vaut jusqu'a la ligne suivante. 999ZZ (pas encore de
/// notification) n'a pas de taux (`bareme_atmp` dit pourquoi). Sinon `Err` : le taux de l'annee manque et se demande.
/// `None` : la case ne dit aucun code.
pub fn taux_atmp_de_l_annee(dit: &crate::fiche::TauxAtmp, an: Annee, socle_an: Option<&Pile>, alsace_moselle: bool) -> Option<R<crate::fiche::TauxAtmp>> {
    let code = dit.code_risque.clone()?;
    let risque = socle_an.and_then(|s| risques_de(s).into_iter().find(|r| r.code == code));
    let nom = match risque.as_ref().and_then(|r| r.code_arrete.as_ref()) {
        Some(c) => c.a_l_arrete(),
        None => code.to_string(),
    };
    let manque = |pourquoi: String| {
        Some(Err(CaseARemplir::de_l_entreprise(CaseEntreprise::TauxAtmp).refus(
            socle::echec::Classe::TauxAtmpAbsent,
            format!("Le taux AT/MP de {} manque (code risque {}). {} Il est sur la notification de la CARSAT (compte AT/MP sur net-entreprises).",
            an, nom, pourquoi),
        )))
    };
    match (dit.valeur, dit.depuis) {
        (None, _) if code == SANS_NOTIFICATION => Some(Ok(crate::fiche::TauxAtmp { code_risque: Some(code), depuis: dit.depuis, provenance: dit.provenance, ..crate::fiche::TauxAtmp::default() })),
        (None, _) => manque("La configuration ne dit que le code risque.".to_string()),
        (Some(_), None) => manque("La ligne inscrite ne dit pas à partir de quand son taux vaut.".to_string()),
        (Some(_), Some(d)) if d.annee() > an => manque(format!("Le taux inscrit ne vaut qu'à partir du {}.", d.jj_mm_aaaa())),
        (Some(v), Some(d)) => {
            let collectif = risque.as_ref().is_some_and(|r| r.tc) && !alsace_moselle;
            if d.annee() < an && !collectif {
                let ou = if alsace_moselle { " (l'établissement est en Alsace-Moselle)" } else { "" };
                return manque(format!("Celui de {} ({}) ne vaut que pour son année{}.", d.annee(), socle::texte::pourcent(v), ou));
            }
            // La ligne telle que la case la dit : elle vaut pour l'annee.
            Some(Ok(dit.clone()))
        }
    }
}

/// LE TAUX AT/MP QU'UNE PAIE DE L'ANNEE `an` APPLIQUE : celui de l'annee (`taux_atmp_de_l_annee`) ; tant que la CARSAT ne
/// l'a pas notifie, celui de l'annee d'avant continue. C'est l'exemple de net-entreprises (fiche 863, l. 46-66,
/// `atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche863-code-risque-taux-atmp-20250409.txt`) :
/// un taux declare depuis janvier, un nouveau « notifie en novembre [...] avec effet au 1er janvier », et les mois deja
/// deposes a regulariser (`routes::atmp::recalculer_au_nouveau_taux`). INFERENCE : qu'il continue d'une annee
/// sur la suivante, et pas au-dela ; apres, le taux manque et se demande.
pub fn taux_atmp_applique(dit: &crate::fiche::TauxAtmp, an: Annee, socle_an: Option<&Pile>, alsace_moselle: bool) -> Option<R<crate::fiche::TauxAtmp>> {
    match taux_atmp_de_l_annee(dit, an, socle_an, alsace_moselle)? {
        Err(e) if e.classe == Some(socle::echec::Classe::TauxAtmpAbsent) => {
            let d_avant = dit.valeur.is_some() && dit.depuis.is_some_and(|d| d.annee().suivante().ok() == Some(an));
            Some(if d_avant { Ok(dit.clone()) } else { Err(e) })
        }
        lu => Some(lu),
    }
}

/// LE TAUX AT/MP DU BORDEREAU ET DE LA PAIE D'UN STATUT, du taux notifie `taux` : celui d'un artiste est abattu (« il convient
/// de renseigner le taux abattu », fiche net-entreprises 863, `net-entreprises-base-connaissances/net-entreprises-fiche863-
/// code-risque-taux-atmp-20250409.txt`, l. 121-133), celui des autres est le taux notifie. Sans arrondi : la paie l'ecrit a
/// trois decimales (`bareme_atmp`), le bordereau a deux.
pub fn taux_atmp_du_statut(taux: Taux, statut: Option<Statut>) -> Taux {
    match statut {
        Some(Statut::Artiste) => taux * PART_DES_TAUX_D_UN_ARTISTE.en_coefficient(),
        _ => taux,
    }
}

/// LA FORME D'UN CODE RISQUE (S21.G00.40.040, `X [5,6]`) : trois chiffres et deux caracteres, suivis du « B » du taux
/// bureau s'il est sur la notification (`norme-dsn/texte/bloc-S21.G00.40.txt` l. 1229-1240) ; 999ZZ sans notification.
fn code_risque_valide(code: &str) -> bool {
    let c: Vec<char> = code.chars().collect();
    (c.len() == 5 || (c.len() == 6 && c[5] == 'B'))
        && c[..3].iter().all(|x| x.is_ascii_digit())
        && c[3..5].iter().all(|x| x.is_ascii_digit() || x.is_ascii_uppercase())
}

/// CE QUE LA CASE DU TAUX AT/MP REFUSE, quoi qu'on force (un code risque hors de sa forme se refuse a sa lecture,
/// `CodeRisqueAt`) : un taux avec 999ZZ (la DSN n'en declare aucun, S21.G00.40.043, SIG-11), un taux hors de (0 ; 20) %,
/// un taux sans la date a partir de laquelle il vaut (celle de la notification). `None` : rien a redire.
pub fn taux_atmp_refuse(t: &crate::fiche::TauxAtmp) -> R<Option<String>> {
    let code = t.code_risque.as_ref();
    Ok(match (code, t.valeur) {
        (None, Some(_)) => Some("Le taux AT/MP se dit avec son code risque, tel que la notification de la CARSAT les écrit.".to_string()),
        (Some(c), Some(_)) if *c == SANS_NOTIFICATION => Some("999ZZ dit que la CARSAT n'a pas encore notifié le taux. Avec un taux, saisissez le code risque écrit à côté de lui, 923AD par exemple (compte AT/MP sur net-entreprises).".to_string()),
        (_, Some(v)) if v <= Taux::ZERO || v >= Taux::points(20) => Some(format!("Taux AT/MP de {} % : il se donne en pourcentage, par exemple 1,50 pour 1,50 %.", socle::grandeurs::ecrit::sans_zero::dit(v))),
        (_, Some(_)) if t.depuis.is_none() => Some("Le taux AT/MP se dit avec la date à partir de laquelle il vaut, celle de la notification de la CARSAT.".to_string()),
        _ => None,
    })
}

/// Les deux lignes du taux AT/MP disent-elles le meme code, le meme taux (en nombre : 2 et 2,0 sont le meme) et la meme
/// date, d'ou qu'elles viennent ?
pub fn meme_taux_atmp(a: &crate::fiche::TauxAtmp, b: &crate::fiche::TauxAtmp) -> bool {
    let taux = |t: &crate::fiche::TauxAtmp| t.valeur.map(socle::grandeurs::sans_zero);
    a.code_risque == b.code_risque && a.depuis == b.depuis && taux(a) == taux(b)
}

/// LE TAUX RECU QU'UNE SAISIE CHANGE : la ligne en vigueur a la date saisie (`recue`) vient d'une notification de la
/// CARSAT, et la saisie (`apres`) en dit un autre code ou un autre taux. La phrase a confirmer avant d'ecrire
/// (`routes::fiches`, `usage`).
pub fn taux_atmp_a_confirmer(recue: Option<&crate::fiche::TauxAtmp>, apres: &crate::fiche::TauxAtmp) -> R<Option<String>> {
    let a = match recue.filter(|a| a.provenance == Some(crate::fiche::ProvenanceAtmp::Notification)) {
        Some(a) => a,
        None => return Ok(None),
    };
    let taux = |t: &crate::fiche::TauxAtmp| t.valeur.map(socle::grandeurs::sans_zero);
    if a.code_risque == apres.code_risque && taux(a) == taux(apres) {
        return Ok(None);
    }
    let dit: String = taux(a).map(socle::texte::pourcent).into_iter().collect();
    let code: String = a.code_risque.iter().map(|c| format!(" (code risque {})", c)).collect();
    let depuis: String = a.depuis.iter().map(|j| format!(" à partir du {}", j.jj_mm_aaaa())).collect();
    Ok(Some(format!("Le taux reçu par la DSN est {}{}{}. Êtes-vous sûr de vouloir le modifier ?", dit, code, depuis)))
}

/// Le nom de l'arrete qui fixe les taux du socle (`risques_atmp.arrete`), pour le dire a l'ecran.
pub fn arrete_atmp(socle: &Pile) -> Option<String> {
    socle.risques_atmp.as_ref().map(|r| r.arrete.clone())
}

/// L'ARRETE DU SOCLE TARIFIE-T-IL L'ANNEE `an` (`risques_atmp.annee`) ? Il est « pour l'année » qu'il nomme : le socle
/// livre d'une annee dont l'arrete n'est pas encore releve porte encore celui d'une autre, qui ne vaut pas pour elle.
pub fn arrete_de_l_annee(socle: &Pile, an: Annee) -> bool {
    socle.risques_atmp.as_ref().is_some_and(|r| r.annee == an)
}
