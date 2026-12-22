//! La paie d'un mois decoupee en periodes elementaires (`droit::periodes`, qui cite les textes) : chaque periode est une
//! paie calculee par `calcul::calculer_periode`, sur un engagement borne (`Engagement::periode`) ; elle lit sa fiche sur
//! ses bornes, sa pile de bareme (rien n'est empile ailleurs que dans `bareme_applique`), son plafond
//! (`plafond::plafond_de_la_periode` : le prorata calendaire de R. 242-2, sur les bornes de la periode), son salaire (la part
//! du mois de ses heures, `droit::periodes::part_du_mois`). La paie du mois est leur somme (`assembler`).

use std::collections::BTreeMap;

use droit::assiette::Assiette;
use droit::fiche::Lue;


use crate::calcul::{ligne_de_reduction, pile_de_la_paie, BaseDeCotisation, LigneCotisation, Paie, ReductionGenerale};
use droit::reduction::{reduction_au_coefficient, reduction_generale};
use droit::contexte::Contexte;
use socle::date::{Jour, Periode};
use crate::{Engagement, LignePaie};
use socle::echec::{refus, R};
use socle::grandeurs::{Heures, Montant};


/// Le jour ou l'avenant de la saisie du mois decoupe la paie (`droit::periodes::jour_de_l_avenant`).
fn jour_de_l_avenant(eng: &Engagement) -> R<Option<Jour>> {
    let avant = eng.avant.as_ref().map(|a| droit::periodes::TermesDAvant { salaire_mensuel: a.salaire_mensuel.is_some(), quotite_contrat: a.quotite_contrat.is_some() });
    droit::periodes::jour_de_l_avenant(avant, eng.date_modification, &eng.periode_payee()?, &eng.qui())
}

/// Les bornes des periodes elementaires de la paie de `eng` : une seule (la periode payee) pour un mois d'un seul
/// tenant, un contrat d'usage, un stage (rien de sa fiche ne choisit sa pile), ou un calcul qui est deja une periode elementaire. Un contrat paye au mois se coupe aux
/// jours ou sa fiche change une valeur qui choisit la pile ou que le bloc 40 porte avec une rubrique en bloc 41
/// (`emplois::jours_de_changement`), et au jour de l'avenant que la saisie date en cours de mois avec ses termes
/// d'avant (`jour_de_l_avenant`), et au lendemain de l'apprentissage par lequel commence un CDI (une
/// professionnalisation cotise comme un autre contrat : sa fin ne coupe rien).
pub(crate) fn bornes(ctx: &Contexte, eng: &Engagement) -> R<Vec<Periode>> {
    let payee = eng.periode_payee()?;
    let nat = eng.nat()?;
    if eng.periode.is_some() || !nat.mensuelle() || nat.stage() {
        return Ok(vec![payee]);
    }
    let mut jours = jours_de_la_fiche(ctx, &eng.salarie, &payee)?;
    jours.extend(jour_de_l_avenant(eng)?);
    // La fin de l'apprentissage d'un CDI (C. trav. L. 6222-7) : le lendemain, il cotise comme un autre.
    if let Some(droit::alternance::Alternance { contrat: droit::alternance::ContratDAlternance::Apprentissage(_), jusqu_au: Some(fin) }) = eng.alternance {
        jours.push(fin.apres(socle::date::Duree::jours(1))?);
    }
    droit::periodes::decouper(payee, jours)
}

/// LES JOURS OU LA FICHE DU SALARIE `salarie` CHANGE, dans la periode `payee` d'un contrat paye au mois, une valeur qui
/// choisit la pile ou que le bloc 40 porte (`emplois::jours_de_changement`) : la paie s'y coupe (`bornes`), et sa fiche
/// se lit au debut de chaque periode, qu'on la calcule ou qu'on en lise le statut d'avance
/// (`etats::se_regularise_d_avance`).
pub(crate) fn jours_de_la_fiche(ctx: &Contexte, salarie: &droit::contexte::IdSalarie, payee: &Periode) -> R<Vec<Jour>> {
    crate::fiche_du_salarie(ctx, salarie)?;
    droit::emplois::jours_de_changement(ctx, salarie, payee)
}

/// Les engagements des periodes elementaires `bornes` de `eng` : chacun borne a sa periode, sur les termes du contrat
/// de la periode (ceux d'`avant` jusqu'a la veille de l'avenant, ceux de la saisie ensuite), avec sa ligne de salaire :
/// le salaire mensuel de la periode a la part du mois de ses heures (`droit::periodes::part_du_mois`, la regle de la
/// ligne « mois » de `conges::lignes_du_mois`), pour la duree du travail de la periode ; le plafond, lui, se coupe aux
/// jours calendaires (FAQ Agirc-Arrco, exemples 1 et 2 ; CSS R. 242-2, I).
///
/// Refus : une paie qui porte autre chose que son salaire mensuel. Une prime, un conge, une absence, une prime
/// d'anciennete ou un solde de tout compte se rattachent a une periode, ou a l'autre, ou aux deux, et rien ne le dit
/// encore ; le logiciel ne choisit pas.
pub(crate) fn engagements_des_periodes(ctx: &Contexte, eng: &Engagement, bornes: &[Periode], premier: R<Option<socle::date::Jour>>) -> R<Vec<Engagement>> {
    // Le salaire mensuel, seule ligne de la paie : la part du mois, a son salaire (`conges::lignes_du_mois`).
    let regles = ctx.lu.regles()?;
    let salaire_apres = match eng.lignes.as_slice() {
        [LignePaie::Composee(crate::ligne::Composee { rubrique, paiement: crate::ligne::PaiementDeLigne::PartDuMois(_, salaire), .. })] if regles.de(rubrique) == crate::conges::MOIS_PAYE => *salaire,
        _ => {
            let autres: Vec<String> = eng.lignes.iter().filter(|l| regles.de(l.rubrique()) != crate::conges::MOIS_PAYE).map(|l| l.rubrique().to_string()).collect();
            return Err(socle::refus!(
                "{} : la paie de ce mois se decoupe en periodes elementaires (un changement de statut, de categorie ou de \
duree du travail, ou la fin d'un apprentissage, le {}), et elle porte {} en plus du salaire mensuel. A quelle periode une telle ligne se rattache (avant \
le changement, apres, ou les deux) ne se lit nulle part dans la saisie, et le logiciel ne decoupe encore que le salaire \
mensuel. Refus : la reporter sur le mois suivant, ou dater le changement au premier jour d'un mois.",
                eng.qui(),
                bornes.iter().skip(1).map(|b| b.debut().jj_mm_aaaa()).collect::<Vec<_>>().join(", "),
                if autres.is_empty() { "des lignes saisies a la main".to_string() } else { format!("les lignes {}", autres.join(", ")) }
            ));
        }
    };
    let quotite_apres = eng.quotite()?.heures("La durée du contrat d'un salarié au mois")?;
    let avenant = jour_de_l_avenant(eng)?;
    fn terme<G: Copy>(x: &Option<G>, cle: &str) -> R<G> {
        x.ok_or_else(|| socle::fichiers::absent(cle))
    }
    let (salaire_avant, quotite_avant) = match &eng.avant {
        // Les termes d'avant l'avenant : le salaire ; la duree, en heures.
        Some(a) => (terme(&a.salaire_mensuel, "salaire_mensuel")?, terme(&a.quotite_contrat, "quotite_contrat")?),
        None => (salaire_apres, quotite_apres),
    };
    let mois = eng.mois;
    // Le contrat borne au mois : la regle d'un premier ou d'un dernier mois incomplet le regarde, pas la coupure.
    let regle = crate::conges::regle_du_mois_incomplet(ctx, &eng.salarie, &eng.periode_payee()?, mois)?;
    let au = eng.nat()?.au_mois().ok_or_else(|| socle::refus!(socle::du_logiciel!("{} : ses periodes elementaires sont celles d'un contrat paye au mois, et le sien ne l'est pas."), eng.qui()))?;
    let horaire = crate::conges::horaire_du_mois(ctx, &au, &eng.salarie, &eng.contrat().debut(), premier, mois)?;
    let mut out = Vec::new();
    for p in bornes {
        let (salaire, quotite) = if avenant.is_some_and(|a| p.debut() < a) { (salaire_avant, quotite_avant) } else { (salaire_apres, quotite_apres) };
        // Chaque periode, au salaire de ses termes, par la regle d'un mois incomplet (`droit::periodes::part_du_mois`).
        let part = droit::periodes::part_du_mois(p, mois, regle, &horaire)?;
        let mut e = eng.clone();
        e.periode = Some(*p);
        e.quotite_contrat = Some(socle::grandeurs::courte(quotite));
        let q = socle::grandeurs::courte(part.fraction);
        let h = quotite.par_mois();
        e.lignes = vec![LignePaie::Composee(crate::ligne::Composee {
            rubrique: crate::conges::MOIS_PAYE.code().clone(),
            paiement: crate::ligne::PaiementDeLigne::PartDuMois(q, socle::grandeurs::courte(salaire)),
            heures: Some(h),
            precision: part.sur_le_bulletin(droit::conges::heures_par_jour(quotite, &horaire.jours)),
            libelle: None,
            dates: Vec::new(),
        })];
        // Les heures que la DSN mesure (S21.G00.53, « heures » d'un contrat paye au mois) : celles de la ligne de la
        // periode, comme `Engagement::nouveau` les tire des lignes du mois (`cachets_et_heures`).
        let par_unite = ctx.lu.catalogues()?.rubrique(crate::conges::MOIS_PAYE.code(), &ctx.lue_au)?.heures_par_unite(Some(h));
        let quantite = crate::ligne::QuantiteDeLigne::PartDuMois(q);
        (_, e.heures) = crate::cachets_et_heures([(Some(quantite), quantite.heures(par_unite))], true);
        out.push(e);
    }
    Ok(out)
}

/// Ajoute `x` a l'assiette `a` de `m` (`BaseDeCotisation::plus`).
fn cumuler(m: &mut BTreeMap<Assiette, BaseDeCotisation>, a: Assiette, x: BaseDeCotisation) -> R<()> {
    let somme = match m.get(&a) {
        Some(b) => b.plus(x)?,
        None => x,
    };
    m.insert(a, somme);
    Ok(())
}

/// Remplace la reduction generale de la periode `p` par `rg` : sa ligne, le total patronal et le cout employeur.
fn poser_reduction(p: &mut Paie, rg: Option<ReductionGenerale>) {
    let p = p.ecrire();
    if let Some(i) = p.lignes.iter().position(|l| l.est(&droit::forme_bareme::REDUCTION_GENERALE)) {
        let l = p.lignes.remove(i);
        p.total_pat -= l.montant_pat;
    }
    if let Some(r) = rg.as_ref().filter(|r| !r.montant.est_nul()) {
        p.lignes.push(ligne_de_reduction(r, p.brut));
        p.total_pat -= r.montant;
    }
    p.cout_employeur = p.brut + p.total_pat;
    p.reduction_generale = rg;
}

/// Le statut (artiste, technicien) d'une periode, tel que la fiche le dit ; `None` : la fiche n'en dit pas (le bareme
/// lit alors sa section de base, `droit::bareme::bareme_du_statut`).
fn statut(p: &Paie) -> Option<droit::fiche::Statut> {
    p.salarie.statut.dite().copied()
}

/// Le statut d'une periode, tel qu'un refus le nomme.
fn statut_dit(s: Option<droit::fiche::Statut>) -> &'static str {
    match s {
        Some(s) => s.as_str(),
        None => "sans statut",
    }
}

/// La paie du mois de `eng`, somme de ses periodes elementaires `parts` (dans l'ordre des jours), qu'elle garde
/// (`Paie::periodes`) pour la DSN.
///
/// LA REDUCTION GENERALE : une par mois, comme pour toute paie du moteur -- son coefficient se determine sur le brut et
/// les heures du mois entier (`reduction_generale`) ; chaque periode en recoit la part de son brut, a ce coefficient
/// (`reduction_au_coefficient`), et sa base 03 porte le SMIC de reference de ses heures (S21.G00.79.004). INFERENCE :
/// aucun texte depose ne dit comment repartir la reduction d'un mois decoupe entre ses periodes elementaires ; le
/// coefficient du mois garde la regle mensuelle du moteur, et la somme des parts est la reduction du mois au centime pres
/// de l'arrondi par periode.
///
/// Refus : un statut artiste / technicien qui change en cours de mois (deux regimes d'assiette, L. 242-10 ; pas un cas
/// que le lot porte).
pub(crate) fn assembler(ctx: &Contexte, eng: &Engagement, mut parts: Vec<Paie>) -> R<Paie> {
    let derniere = parts.last().ok_or_else(|| refus("assembler : aucune periode"))?;
    let statut_du_mois = statut(derniere);
    if let Some(p) = parts.iter().find(|p| statut(p) != statut_du_mois) {
        return Err(socle::refus!(
            "{} : le statut du salarie passe de << {} >> a << {} >> en cours de mois. Artiste et technicien n'ont pas les \
memes assiettes (taux reduits, plafond, CSS L. 242-10) : la paie d'un tel mois n'est pas decoupee par le logiciel. \
Dater le changement au premier jour d'un mois sur la fiche.",
            eng.qui(),
            statut_dit(statut(p)),
            statut_dit(statut_du_mois)
        ));
    }
    // Sous deduction forfaitaire specifique, la reduction se calcule sur le brut abattu et se borne a 130 % de
    // celle du brut entier, et le plafond de 7 600 EUR se suit contrat par contrat : le partage d'un tel mois entre
    // periodes n'est porte par aucun texte depose. `calcul::dfs_applicable` refuse deja la DFS d'un contrat paye au
    // mois ; ce refus-ci la garde si cela changeait.
    if let Some(p) = parts.iter().find(|p| p.deduction_forfaitaire.is_some()) {
        return Err(socle::refus!(
            "{} : la paie de ce mois se decoupe en periodes elementaires, et la periode du {} porte une deduction \
forfaitaire specifique. Ni la reduction generale sous deduction (bornee a 130 %), ni le plafond annuel de 7 600 EUR ne se \
partagent entre periodes d'apres un texte depose. Rien n'est calcule.",
            eng.qui(),
            p.engagement.periode_payee()?.debut().jj_mm_aaaa()
        ));
    }
    // La reduction generale du mois, puis sa part dans chaque periode.
    let brut_mois = parts.iter().fold(Montant::ZERO, |a, p| a + p.brut);
    let heures_mois = parts.iter().fold(Heures::ZERO, |a, p| a + p.heures_travaillees);
    let brut_cs = parts.iter().filter_map(|p| p.bases.get(&Assiette::BrutCs)).map(|b| b.en_euros(Assiette::BrutCs)).collect::<R<Vec<Montant>>>()?;
    let caisse = brut_cs.iter().any(|b| *b > Montant::ZERO);
    // La remuneration de la reduction est la base de calcul des cotisations de chaque periode, comme celle d'une paie
    // d'un seul tenant (`calcul`, 7.9 ; `Paie::base_des_cotisations`) : ce qu'elle reintegre de la prevoyance compris.
    let mut base_mois = Montant::ZERO;
    for p in &parts {
        base_mois += p.base_des_cotisations()?;
    }
    let pile = pile_de_la_paie(ctx, derniere)?;
    let du_mois = reduction_generale(pile.reduction_generale.as_ref(), statut_du_mois, base_mois, heures_mois, caisse)?;
    for p in parts.iter_mut() {
        let base = p.base_des_cotisations()?;
        let rg = match &du_mois {
            Some(m) if base > Montant::ZERO && p.heures_travaillees > Heures::ZERO => {
                Some(reduction_au_coefficient(pile_de_la_paie(ctx, p)?.reduction_generale.as_ref(), m.coefficient, base, p.heures_travaillees)?)
            }
            _ => None,
        };
        poser_reduction(p, rg);
    }

    let derniere = parts.last().ok_or_else(|| refus("assembler : aucune periode"))?;
    let mut e = eng.clone();
    e.lignes = parts.iter().flat_map(|p| p.engagement.lignes.iter().cloned()).collect();
    // Les heures du mois, celles de ses periodes (`cachets_et_heures`).
    (_, e.heures) = crate::cachets_et_heures(parts.iter().filter_map(|p| p.engagement.heures).map(|h| (None, h)), true);
    let mut paie = Paie::nouveau(
        e,
        derniere.salarie.clone(),
        derniere.spectacle.clone(),
        brut_mois,
        parts.iter().fold(Montant::ZERO, |a, p| a + p.base_csg),
        parts.iter().fold(Montant::ZERO, |a, p| a + p.plafond),
        // Un mois decoupe : la somme des plafonds de ses periodes (BOSS, assiette generale, § 730 : « les differentes
        // regles d'ajustement du plafond sont cumulables »).
        parts.iter().fold(Montant::ZERO, |a, p| a + p.plafond_urssaf),
        parts.iter().fold(Montant::ZERO, |a, p| a + p.part_abattue_csg),
        derniere.smic,
        parts.iter().fold(Heures::ZERO, |a, p| a + p.heures),
        derniere.plafond_temps_partiel,
    );
    let m = paie.ecrire();
    // Les lignes de cotisation : une par identifiant et par taux, dans l'ordre ou elles paraissent ; deux periodes au
    // meme taux font une ligne (base et montants ajoutes), un taux qui change en fait deux (le bulletin dit les deux).
    // Une ligne qu'une periode est seule a porter se range apres celle de meme identifiant, sinon apres celle qui la
    // precede dans cette periode ; la reduction
    // generale reste la derniere, comme dans toute paie.
    let mut lignes: Vec<LigneCotisation> = Vec::new();
    for p in &parts {
        let mut precedente: Option<usize> = None;
        for l in &p.lignes {
            let meme = |x: &LigneCotisation| {
                x.id == l.id && x.taux_pat == l.taux_pat && x.taux_sal == l.taux_sal && x.masquer_base_et_taux == l.masquer_base_et_taux
            };
            match lignes.iter().position(meme) {
                Some(i) => {
                    let x = &mut lignes[i];
                    x.base = x.base.plus(l.base)?;
                    x.montant_pat += l.montant_pat;
                    x.montant_sal += l.montant_sal;
                    precedente = Some(i);
                }
                None => {
                    // Apres la ligne de meme identifiant a un autre taux s'il y en a une, sinon apres la precedente.
                    let i: usize = lignes.iter().rposition(|x| x.id == l.id).or(precedente).into_iter().map(|i| i + 1).sum();
                    lignes.insert(i, l.clone());
                    precedente = Some(i);
                }
            }
        }
    }
    if let Some(i) = lignes.iter().position(|l| l.est(&droit::forme_bareme::REDUCTION_GENERALE)) {
        let l = lignes.remove(i);
        lignes.push(l);
    }
    m.lignes = lignes;
    let montants = |f: &dyn Fn(&Paie) -> Montant| parts.iter().fold(Montant::ZERO, |a, p| a + f(p));
    m.total_pat = montants(&|p| p.total_pat);
    m.total_sal = montants(&|p| p.total_sal);
    m.net_a_payer = montants(&|p| p.net_a_payer);
    m.net_social = montants(&|p| p.net_social);
    m.net_imposable = montants(&|p| p.net_imposable);
    m.cout_employeur = montants(&|p| p.cout_employeur);
    let mut bases = BTreeMap::new();
    for p in &parts {
        for (k, v) in &p.bases {
            cumuler(&mut bases, *k, *v)?;
        }
    }
    m.bases = bases;
    m.remuneration = parts.iter().flat_map(|p| p.remuneration.iter().cloned()).collect();
    m.reduction_generale = du_mois.map(|d| {
        let rgs: Vec<&ReductionGenerale> = parts.iter().filter_map(|p| p.reduction_generale.as_ref()).collect();
        let somme = |f: &dyn Fn(&ReductionGenerale) -> Montant| rgs.iter().fold(Montant::ZERO, |a, r| a + f(r));
        ReductionGenerale {
            coefficient: d.coefficient,
            montant: somme(&|r| r.montant),
            smic_reference: somme(&|r| r.smic_reference),
            heures: rgs.iter().fold(Heures::ZERO, |a, r| a + r.heures),
            urssaf: somme(&|r| r.urssaf),
            chomage: somme(&|r| r.chomage),
            agirc_arrco: somme(&|r| r.agirc_arrco),
        }
    });
    m.deduction_forfaitaire = derniere.deduction_forfaitaire.clone();
    m.salaire_de_base = montants(&|p| p.salaire_de_base);
    m.salaire_retabli = montants(&|p| p.salaire_retabli);
    m.assiette_chomage = montants(&|p| p.assiette_chomage);
    m.prevoyance_reintegree = montants(&|p| p.prevoyance_reintegree);
    m.heures_travaillees = heures_mois;
    m.heures_absence = parts.iter().fold(Heures::ZERO, |a, p| a + p.heures_absence);
    m.periodes = parts;
    Ok(paie)
}

/// CE QUE LA LIGNE DU CONTRAT DIT D'UNE PAIE DECOUPEE (`Paie::periodes`) : le contrat change en cours de mois, et chaque
/// periode elementaire est payee pour ses heures (Cass. soc., 20/01/1999, n° 96-45.042), sur ses cotisations et sa part
/// du plafond ; la DSN declare les remunerations et les bases de chacune (norme DSN, § 2.1.3.2). `None` pour un mois
/// d'un seul tenant.
pub fn decoupage_dit(paie: &Paie) -> R<Option<String>> {
    if paie.periodes.is_empty() {
        return Ok(None);
    }
    let decrites: Vec<String> = paie
        .periodes
        .iter()
        .filter_map(|p| p.engagement.periode.map(|b| (p, b)))
        .map(|(p, b)| {
            let cadre = if droit::bareme::est_cadre(&p.salarie) { "cadre" } else { "non cadre" };
            Ok(format!(
                "du {} au {} ({}, {} h, brut {})",
                b.debut().jj_mm_aaaa(),
                b.fin().jj_mm_aaaa(),
                cadre,
                socle::grandeurs::ecrit::sans_zero::dit(p.engagement.quotite()?.heures("La durée d'une période élémentaire")?),
                socle::grandeurs::ecrit::texte::dit(p.brut)
            ))
        })
        .collect::<R<_>>()?;
    Ok(Some(format!(
        "le contrat (statut, catégorie, durée du travail, salaire) change en cours de mois : la paie se découpe en {} périodes \
         élémentaires, chacune payée pour ses heures (Cass. soc., 20/01/1999, n° 96-45.042), sur ses cotisations et sa part \
         du plafond : {} ; la DSN déclare les rémunérations et les bases de chacune (norme DSN, § 2.1.3.2)",
        paie.periodes.len(),
        decrites.join(" ; ")
    )))
}
