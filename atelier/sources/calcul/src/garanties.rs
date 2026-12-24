//! LES GARANTIES COLLECTIVES DE PREVOYANCE ET DE SANTE d'une paie : leurs lignes, et ce que l'employeur y verse, que
//! l'assiette de la CSG, le forfait social et la limite de la prevoyance comptent.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::bareme::somme_pct;
use droit::forme_bareme::{Pile, Rubrique, MUTUELLE, PREVOYANCE};
use droit::plafond::Regularisees;
use socle::echec::{refus, R};
use socle::grandeurs::{Montant, Taux};

use crate::cotisation::{BaseDeCotisation, LigneCotisation};
use crate::entrees::Entrees;
use crate::plafonds::Journalier;
use crate::{base_de, part_patronale, refus_detaille};

/// LES COTISATIONS DE LA PILE `bar` QUI FINANCENT LES GARANTIES COLLECTIVES DE PREVOYANCE ET DE SANTE : la prevoyance et
/// les garanties que la pile range avec elle (`Pile::garanties_de_prevoyance`), et la mutuelle. Leur part patronale est
/// la contribution de l'employeur que l'assiette de la CSG compte (7.3), que la limite d'exclusion de l'assiette des
/// cotisations compte (CSS D. 242-1 ; BOSS, protection sociale complementaire, § 170 : « contributions des employeurs au
/// financement de prestations de prévoyance complémentaire »), et que le forfait social prend (7.6).
pub fn garanties_collectives(bar: &Pile) -> Vec<droit::forme_bareme::IdDeCotisation> {
    let mut ids = bar.garanties_de_prevoyance();
    ids.push(MUTUELLE);
    ids
}

/// CE QUE L'EMPLOYEUR VERSE AUX GARANTIES COLLECTIVES `garanties` (`garanties_collectives`) PAR LES LIGNES `lignes`, sans
/// arrondi : la base de chaque ligne a son taux patronal, la mutuelle au centime (son forfait, `plafond_de_la_sante`),
/// et la part patronale d'une ligne sans taux (celle d'un rappel dont le taux change, `rappel::lignes_en_difference`).
/// C'est la seule definition des contributions patronales aux garanties : l'assiette de la CSG la prend telle quelle
/// (7.4), le forfait social (7.6) et la limite de la prevoyance (CSS D. 242-1 ; BOSS, protection sociale complementaire,
/// § 170 : « contributions des employeurs au financement de prestations de prévoyance complémentaire » ; 7.5 quater) au
/// centime ; une paie d'avant se compte de meme sur ses lignes ecrites (`annee::EcritALaLimite`).
pub fn contributions_aux_garanties(lignes: &[LigneCotisation], garanties: &[droit::forme_bareme::IdDeCotisation]) -> Montant {
    let de = |l: &LigneCotisation| match (l.base.montant(), l.taux_pat) {
        (Some(b), Some(t)) if l.est(&MUTUELLE) => b.fois_taux(t).au_centime(),
        (Some(b), Some(t)) => b.fois_taux(t),
        _ => l.montant_pat,
    };
    lignes.iter().filter(|l| garanties.iter().any(|g| l.est(g))).fold(Montant::ZERO, |a, l| a + de(l))
}

/// LA LIGNE D'UNE GARANTIE COLLECTIVE `r` (`garanties_collectives`) SUR SA BASE `base` : sa part patronale et sa part
/// salariale, chacune au centime, comme toute ligne de la boucle des cotisations (7.7), qui la pose telle quelle. Elle se
/// pose des 7.3, sur la base que sa contribution prend dans l'assiette de la CSG, avant que la paie reintegre ce qui
/// depasse la limite de la prevoyance (7.5 quater) : la limite compte ce que la ligne verse, et la ligne verse ce que la
/// limite a compte. Une garantie dont le taux depend de ce qui se calcule ensuite (un complement au-dela d'un seuil, la
/// CET d'un cadre) ne se pose pas ici : refus, a signaler.
fn ligne_de_garantie(r: &Rubrique, base: Montant) -> R<LigneCotisation> {
    if r.complement.is_some() || r.cet_si_depasse.is_some() {
        return Err(refus(format!(
            socle::du_logiciel!("La garantie « {} » du barème a un taux qui dépend de la rémunération : le calcul ne sait pas la poser."),
            r.id.as_str()
        )));
    }
    let non_vide = |c: &Option<Vec<Taux>>| c.clone().filter(|c| !c.is_empty());
    let (taux_pat, taux_sal) = (part_patronale(r), r.taux_sal);
    let montant_pat = match (non_vide(&r.composants).or_else(|| non_vide(&r.composants_pat)), taux_pat) {
        (Some(c), _) => somme_pct(base, &c),
        (None, Some(t)) => base.fois_taux(t).au_centime(),
        (None, None) => Montant::ZERO,
    };
    let montant_sal = match (non_vide(&r.composants_sal), taux_sal) {
        (Some(c), _) => somme_pct(base, &c),
        (None, Some(t)) => base.fois_taux(t).au_centime(),
        (None, None) => Montant::ZERO,
    };
    Ok(LigneCotisation {
        id: r.id.clone(),
        famille: r.famille.clone().ok_or_else(|| socle::fichiers::absent("famille"))?,
        libelle: r.libelle.clone().ok_or_else(|| socle::fichiers::absent("libelle"))?,
        base: BaseDeCotisation::Montant(base),
        taux_pat,
        montant_pat,
        taux_sal,
        montant_sal,
        masquer_base_et_taux: r.masquer_base_et_taux == Some(true),
    })
}

/// Les garanties collectives d'une paie (7.3).
pub(crate) struct Garanties {
    /// La base de la prevoyance de la paie.
    pub base_prevoyance: Montant,
    /// Le taux patronal de la prevoyance ; `None` : un stagiaire n'en a pas.
    pub taux_prevoyance: Option<Taux>,
    /// La part patronale des autres garanties, que l'assiette de la CSG prend au prorata.
    pub autres: Montant,
    /// Leurs lignes, posees telles quelles par la boucle des cotisations.
    pub lignes: Vec<LigneCotisation>,
    /// Ce que l'employeur leur verse (`contributions_aux_garanties`).
    pub contributions: Montant,
}

/// 7.3 : LES GARANTIES COLLECTIVES de la paie `e`, sur ses tranches `regularisees`.
pub(crate) fn garanties(e: &Entrees, brut: Montant, regularisees: &Regularisees, journalier: &Journalier) -> R<Garanties> {
    let (nat, bar) = (e.nature, e.bareme);
    let plafond_journalier = bar.plafond_journalier;
    // 7.3 : la prevoyance dans l'assiette CSG ; un stagiaire n'en a pas (`bareme::bareme_du_stage`).
    let prev = match bar.rubrique(&PREVOYANCE) {
        _ if nat.stage() => None,
        Some(p @ Rubrique { taux_pat: Some(t), .. }) => Some((p, t.0)),
        _ => {
            return Err(refus_detaille(socle::du_logiciel!("Le barème de l'année n'a pas de prévoyance avec un taux patronal."), None, format!(
                "Barème {}{} : aucune rubrique `prevoyance` avec un taux \
                 patronal. Elle entre dans l'assiette CSG (98,25 % du brut + \
                 part patronale de prévoyance) : sans elle la CSG serait \
                 sous-déclarée sans que rien ne le signale.",
                bar.annee,
                if nat.bareme().is_some() { format!(", nature '{}'", nat.cle) } else { String::new() }
            )))
        }
    };
    // La base de la prevoyance de la paie : sa tranche 1 quand le bareme l'y pose (sur le plafond journalier d'un
    // intermittent, que le bareme dit alors ; ou celle d'un salarie au mois, `regularisees`, la tranche que sa cotisation
    // prend), ou le brut quand le bareme le dit. Une autre assiette ne se lit pas ici : la ligne de la prevoyance se pose
    // sur cette base (plus bas).
    let base_prevoyance = match prev.map(|(p, _)| p.base) {
        None => Montant::ZERO,
        Some(Some(Assiette::T1Journaliere)) if !nat.mensuelle() => brut.min(journalier.t1(plafond_journalier.ok_or_else(|| socle::fichiers::absent("plafond_journalier"))?)),
        Some(Some(Assiette::T1Mensuelle)) if nat.mensuelle() => regularisees.t1,
        Some(Some(Assiette::Brut)) => brut,
        Some(autre) => {
            return Err(refus_detaille(socle::du_logiciel!("Le barème de l'année porte une prévoyance que le calcul de la CSG ne sait pas lire."), None, format!(
                "Barème {} : la ligne `prevoyance` porte l'assiette {:?}, que le calcul de l'assiette CSG ne sait pas lire pour ce contrat.",
                bar.annee,
                autre.map(|a| a.nom())
            )));
        }
    };
    // Les lignes des garanties collectives de la paie, posees ici, sur les bases que leurs contributions prennent dans
    // l'assiette de la CSG (`ligne_de_garantie`) : la boucle des cotisations (7.7) les pose telles quelles, et la limite de
    // la prevoyance (7.5 quater) compte ce qu'elles versent (`contributions_aux_garanties`).
    let mut lignes_des_garanties = prev.iter().map(|(p, _)| ligne_de_garantie(p, base_prevoyance)).collect::<R<Vec<_>>>()?;
    // Les autres garanties de prevoyance, sur une tranche 2 : leur part patronale entre aussi dans l'assiette (les
    // contributions de l'employeur aux garanties collectives, CSS L136-1-1 : plus bas). Ce sont les lignes que la pile
    // range avec la prevoyance (`Pile::garanties_de_prevoyance`), toutes couches comprises : la tranche B d'un cadre
    // technicien de la CCNEAC aussi, qu'aucune section du S21.G00.54 de type 93 ne nomme.
    let garanties = bar.garanties_de_prevoyance();
    let mut tranches_prev = Montant::ZERO;
    for r in bar.rubriques_bulletin.iter().filter(|r| r.id != PREVOYANCE && garanties.contains(&r.id)) {
        let (id, Some(taux)) = (&r.id, part_patronale(r)) else { continue };
        let base = base_de(r)?;
        let base_t2 = if let (Assiette::T2PrevoyanceJournaliere, Some(pj)) = (base, plafond_journalier.filter(|_| !nat.mensuelle())) {
            let t1 = journalier.t1(pj);
            Some(Montant::ZERO.max(brut.min(journalier.jusqu_a(pj, Some(bar.tranches_du_plafond.t2_conventionnelle), |d| d.t1_et_tranche_b)) - t1))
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
        tranches_prev += base_t2.fois_taux(taux);
        lignes_des_garanties.push(ligne_de_garantie(r, base_t2)?);
    }
    // La part patronale de la mutuelle : un forfait sur le plafond MENSUEL de la periode, sans la correction du temps
    // partiel (`plafond_de_la_sante`).
    let mutuelle = bar.rubrique(&MUTUELLE).and_then(|r| part_patronale(r).map(|t| (r, t)));
    if let (Some((r, m)), Some(pss)) = (mutuelle, e.plafond_sante) {
        tranches_prev += pss.fois_taux(m).au_centime();
        lignes_des_garanties.push(ligne_de_garantie(r, pss)?);
    }
    // Les contributions de l'employeur aux garanties collectives de la paie : la part patronale de la prevoyance, des
    // autres garanties et de la mutuelle, que versent leurs lignes (`contributions_aux_garanties`). Elles entrent dans
    // l'assiette de la CSG (7.4), font celle du forfait social (7.6 : BOSS, protection sociale complementaire, § 50, « Ces
    // contributions sont assujetties à la contribution sociale généralisée (CSG) [...]. Elles sont en outre assujetties au
    // forfait social ») et ce que la limite de la prevoyance compte (7.5 quater), au centime pour ces deux-la.
    let garanties = garanties_collectives(bar);
    let contributions = contributions_aux_garanties(&lignes_des_garanties, &garanties);
    Ok(Garanties { base_prevoyance, taux_prevoyance: prev.map(|(_, t)| t), autres: tranches_prev, lignes: lignes_des_garanties, contributions })
}
