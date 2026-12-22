//! LES COTISATIONS D'UNE PAIE (7.7) : une ligne par rubrique du bareme, sur son assiette, a ses taux.

use alloc::format;
use alloc::vec;
use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::bareme::somme_pct;
use droit::forme_bareme::Rubrique;
use droit::reduction::au_dela_du_seuil;
use socle::echec::{refus, R};
use socle::grandeurs::{courte, Heures, Montant, Taux};

use crate::assiettes::{retraite_sur_l_annee, Rubriques};
use crate::bases::Bases;
use crate::cotisation::{BaseDeCotisation, LigneCotisation};
use crate::deduction::DeductionForfaitaire;
use crate::entrees::Entrees;
use crate::{base_de, part_patronale};

/// Un taux de cotisation qu'une addition compose (le taux reduit et son complement, une part et la CET) : a trois
/// decimales, la moitie au pair, dans sa forme la plus courte. Aucun texte ne fixe cet arrondi ; les taux additionnes
/// n'ont pas plus de trois decimales.
fn taux_compose(x: Taux) -> Taux {
    x.au_pair(3)
}

/// L'ASSIETTE SUR LAQUELLE UNE LIGNE SE COTISE : celle de sa rubrique `r`, ou, quand la deduction forfaitaire specifique
/// `dfs` abat la ligne, sa forme abattue, si la paie l'a (`a_la_base`). Une rubrique abattue s'assoit sur le brut abattu ;
/// ses assiettes majorees aussi (Acoss 2013-019, R6) ; une assiette plafonnee n'a de forme abattue que sous le plafond d'un
/// intermittent.
pub fn assiette_de_la_ligne(r: &Rubrique, dfs: Option<&DeductionForfaitaire>, a_la_base: impl Fn(Assiette) -> bool) -> R<Assiette> {
    let base = base_de(r)?;
    if dfs.is_some_and(|d| d.rubriques.contains(&r.id)) {
        if let Some(abattue) = base.abattue().filter(|a| a_la_base(*a)) {
            return Ok(abattue);
        }
    }
    Ok(base)
}

/// Les cotisations d'une paie, et leur somme de part et d'autre.
pub(crate) struct Cotisations {
    pub lignes: Vec<LigneCotisation>,
    pub patronales: Montant,
    pub salariales: Montant,
}

/// 7.7 : LA BOUCLE DES COTISATIONS de la paie `e` sur ses `bases`, les `garanties` posees telles quelles. `cotise` est la
/// base de calcul des cotisations, `dfs` la deduction qui les abat.
pub(crate) fn cotisations(e: &Entrees, rubriques: &Rubriques, bases: &Bases, mut lignes_des_garanties: Vec<LigneCotisation>, cotise: Montant, dfs: Option<&DeductionForfaitaire>) -> R<Cotisations> {
    let (bar, heures_annexes) = (e.bareme, e.heures());
    let mut lignes: Vec<LigneCotisation> = Vec::new();
    let (mut tot_pat, mut tot_sal) = (Montant::ZERO, Montant::ZERO);
    for r in &bar.rubriques_bulletin {
        let id = r.id.clone();
        // Une garantie collective a sa ligne, posee en 7.3 : celle que la limite de la prevoyance a comptee.
        if let Some(i) = lignes_des_garanties.iter().position(|l| l.est(&id)) {
            let l = lignes_des_garanties.remove(i);
            tot_pat += l.montant_pat;
            tot_sal += l.montant_sal;
            lignes.push(l);
            continue;
        }
        let cle_base = assiette_de_la_ligne(r, dfs, |a| bases.contains_key(&a))?;
        // Une cotisation du bareme se paie sur des euros : une assiette en heures (`Assiette::en_heures`), d'ou que vienne
        // la ligne (bareme livre, prevoyance conventionnelle, surcouche de la compagnie), ne se cotise pas, et une paie
        // validee relit la base de chacune de ses lignes en euros (`BaseDeCotisation::relue`).
        if cle_base.en_heures() {
            return Err(refus(format!(
                "La cotisation « {} » du barème a pour assiette « {} », qui compte des heures : une cotisation se paie sur des euros. Corriger le barème.",
                id.as_str(),
                cle_base.nom()
            )));
        }
        let base = *bases.get(&cle_base).ok_or_else(|| socle::fichiers::absent(cle_base.nom()))?;
        let assiettes_r: Vec<Montant> = if cle_base.par_rubrique() {
            rubriques
                .parts
                .iter()
                .map(|b| b.de(cle_base).ok_or_else(|| socle::fichiers::absent(cle_base.nom())))
                .collect::<R<_>>()?
        } else {
            vec![base]
        };
        let (mut m_pat, mut m_sal) = (Montant::ZERO, Montant::ZERO);
        let (mut taux_pat, mut taux_sal) = (part_patronale(r), r.taux_sal);
        let non_vide = |c: &Option<Vec<Taux>>| c.clone().filter(|c| !c.is_empty());
        let (mut comp_pat, mut comp_sal) = (non_vide(&r.composants_pat), non_vide(&r.composants_sal));
        let manque = || socle::echec::cle("Le barème ne donne pas le taux de cette ligne : le complément ne s'ajoute à rien.", id.as_str());
        // Le complement au-dela d'un seuil : le taux reduit, plus le complement.
        if let Some(compl) = &r.complement {
            // Sans seuil, le complement s'ajoute toujours ; avec, les revenus de la paie, frais reintegres compris et
            // deduction forfaitaire specifique deduite (`au_dela_du_seuil`).
            let deduction = dfs.map(|d| d.montant);
            let depasse = compl.seuil_smic.map(|n| au_dela_du_seuil(bar.reduction_generale.as_ref(), cotise + e.frais_reintegres(), deduction, Heures::ZERO.max(heures_annexes), n)).transpose()?;
            if depasse.is_none_or(|d| d) {
                taux_pat = Some(taux_compose(taux_pat.ok_or_else(manque)? + compl.taux));
            }
        }
        // La CET d'un cadre intermittent, fondue dans T1 et T2 : l'arrondi se fait en deux parts.
        if let Some(cet) = &r.cet_si_depasse {
            if bases.get(&Assiette::Cet).is_some_and(|c| !c.est_nul()) {
                let (cet_pat, cet_sal) = (cet.pat, cet.sal);
                let mut cp = match comp_pat.take() {
                    Some(c) => c,
                    None => vec![taux_pat.ok_or_else(manque)?],
                };
                // Le dernier composant prend la CET, sans arrondi : chaque composant s'arrondit au centime (`somme_pct`).
                if let Some(d) = cp.last_mut() {
                    *d = courte(*d + cet_pat);
                }
                let mut cs = match comp_sal.take() {
                    Some(c) => c,
                    None => vec![taux_sal.ok_or_else(manque)?],
                };
                if let Some(d) = cs.last_mut() {
                    *d = courte(*d + cet_sal);
                }
                comp_pat = Some(cp);
                comp_sal = Some(cs);
                taux_pat = Some(taux_compose(taux_pat.ok_or_else(manque)? + cet_pat));
                taux_sal = Some(taux_compose(taux_sal.ok_or_else(manque)? + cet_sal));
            }
        }
        let composants = non_vide(&r.composants);
        for a in &assiettes_r {
            if let Some(c) = &composants {
                m_pat += somme_pct(*a, c);
            } else if let Some(c) = &comp_pat {
                m_pat += somme_pct(*a, c);
            } else if let Some(t) = taux_pat {
                m_pat += a.fois_taux(t).au_centime();
            }
            if let Some(c) = &comp_sal {
                m_sal += somme_pct(*a, c);
            } else if let Some(t) = taux_sal {
                m_sal += a.fois_taux(t).au_centime();
            }
        }
        lignes.push(LigneCotisation {
            id: id.into(),
            famille: r.famille.clone().ok_or_else(|| socle::fichiers::absent("famille"))?,
            libelle: r.libelle.clone().ok_or_else(|| socle::fichiers::absent("libelle"))?,
            base: BaseDeCotisation::Montant(base),
            taux_pat,
            montant_pat: m_pat,
            taux_sal,
            montant_sal: m_sal,
            masquer_base_et_taux: r.masquer_base_et_taux == Some(true),
        });
        tot_pat += m_pat;
        tot_sal += m_sal;
    }
    // Une tranche au-dela du plafond, et la CET qui n'est pas due (la remuneration sous le plafond), ne sont pas au
    // bulletin quand elles sont nulles : le bareme les porte pour tout permanent, la paie seulement pour qui les doit. De
    // meme la tranche 1 de l'annee d'un intermittent (`t1_annuelle`) quand l'annee a deja passe le plafond annuel : la
    // paie est toute en tranche 2. La tranche B de Thalie Santé, nulle sous le plafond journalier : la DSN la declare a
    // 0 depuis les lignes de sa cotisation, sans la lire au bulletin. La tranche 1 d'un mois sans brut d'un permanent
    // (`t1_mensuelle`) reste. Le forfait social d'une paie sans contribution de l'employeur aux garanties collectives non
    // plus, ni sa base (`calculer`).
    let sur_l_annee = retraite_sur_l_annee(bar);
    lignes.retain(|l| {
        let sans_t1 = sur_l_annee && l.est(&droit::forme_bareme::RETRAITE_T1);
        !(l.base.est_nulle()
            && l.montant_pat.est_nul()
            && l.montant_sal.est_nul()
            && (sans_t1
                || [droit::forme_bareme::RETRAITE_T2, droit::forme_bareme::APEC_T2, droit::forme_bareme::CET, droit::forme_bareme::THALIE_TB, droit::forme_bareme::FORFAIT_SOCIAL]
                    .iter()
                    .any(|id| l.est(id))))
    });
    Ok(Cotisations { lignes, patronales: tot_pat, salariales: tot_sal })
}
