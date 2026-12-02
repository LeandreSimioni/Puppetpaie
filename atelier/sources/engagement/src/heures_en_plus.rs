//! LES HEURES EN PLUS D'UN SALARIE PAYE AU MOIS : ses heures supplementaires (temps plein) ou complementaires (temps
//! partiel) du mois, des faits de sa carte (`heures_supplementaires`, `heures_supplementaires_a_50`,
//! `heures_complementaires`), dont le moteur fait les lignes du bulletin (`lignes`, une par majoration :
//! `droit::heures_en_plus`) et ce qui les suit au calcul (`apres_les_cotisations`) : la reduction de cotisations
//! salariales (CSS L241-17, D241-21), la deduction forfaitaire patronale des heures supplementaires (L241-18, L241-18-1,
//! D241-24) et l'exoneration d'impot sur le revenu (CGI 81 quater) qui sort leur montant net de la remuneration nette
//! fiscale. Textes : `logiciel/donnees/permanents-base.json`, `heures_en_plus`, qui les cite.
//!
//! LES HEURES SUPPLEMENTAIRES DE LA SEMAINE d'un salarie dont les heures sont ses lignes (un contrat d'usage, un
//! technicien des annexes II et IV de la 3090 : `droit::clauses::HeuresSupplementairesDeLaSemaine`) : ses heures de la
//! semaine civile, au-dela de 35, deja payees par ses lignes d'heures, dont le moteur pose la majoration
//! (`de_la_semaine`), moins celle des journees de grande amplitude de la meme semaine (`amplitude`) ; leur remuneration
//! entiere suit le meme chemin (`apres_les_cotisations`).

use droit::fiche::Lue;

use crate::calcul::{BaseDeCotisation, LigneBrut, LigneCotisation};
use crate::conges::{avertir, info, qui};
use crate::ligne::QuantiteDeLigne;
use crate::saisie::Carte;
use crate::Avis;
use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Regles};
use droit::contexte::Contexte;
use droit::forme_bareme::{IdDeCotisation, CSG_CRDS_ND, CSG_DED, MUTUELLE, VIEIL_DEPLAF, VIEIL_PLAF};
use socle::texte::euros;
use socle::echec::{refus, R};
use socle::mois::Mois;
use socle::grandeurs::{courte, Heures, Montant, MontantUnitaire, Taux};
use socle::texte::virgule;

/// Les rubriques que le moteur compose (`rubriques-base.json`).
pub const HEURE_SUPPLEMENTAIRE: RegleDeRubrique = RegleDeRubrique::du_moteur("heure_supplementaire");
pub const HEURE_COMPLEMENTAIRE: RegleDeRubrique = RegleDeRubrique::du_moteur("heure_complementaire");

/// La majoration des heures supplementaires de la semaine d'un salarie dont les heures sont ses lignes (`de_la_semaine`),
/// et la majoration d'amplitude de la semaine qui s'en deduit (`rubriques-base.json`).
pub const MAJORATION_SUPPLEMENTAIRE: RegleDeRubrique = RegleDeRubrique::du_moteur("majoration_heures_supplementaires");
pub const AMPLITUDE_DEDUITE: CodeDeRubrique = CodeDeRubrique::du_moteur("majoration_amplitude_deduite");

/// Les lignes du bulletin qui portent la reduction salariale et la deduction patronale.
pub const REDUCTION: IdDeCotisation = IdDeCotisation::du_moteur("reduction_heures_en_plus");
pub const DEDUCTION: IdDeCotisation = IdDeCotisation::du_moteur("deduction_heures_supplementaires");

/// LES HEURES SUPPLEMENTAIRES SE DECOMPTENT-ELLES PAR SEMAINE pour la compagnie : quand sa convention ne fixe pas leurs
/// paliers, la loi les decompte par semaine (C. trav. L3121-29 et L3121-36), et celles qui passent la huitieme d'une
/// semaine se disent a part (`carte::FaitQuiOuvre::HeuresDecompteesParSemaine`).
pub fn decomptees_par_semaine(ctx: &Contexte) -> R<bool> {
    Ok(!droit::heures_en_plus::paliers_conventionnels(ctx.entreprise.idcc.dite())?)
}


/// LES LIGNES DES HEURES EN PLUS DU MOIS de la saisie `e` d'un contrat paye au mois de `salaire` pour `quotite` heures
/// par mois, a temps `partiel` ou non : une ligne par majoration, au taux horaire du contrat majore. INFERENCE, ecrite
/// comme telle : le taux horaire est le salaire mensuel du contrat sur ses heures par mois ; le BOSS (§ 310) y ajoute les
/// primes qui sont la contrepartie du travail, que la carte ne distingue pas des autres.
pub(crate) fn lignes(ctx: &Contexte, e: &Carte, mois: Mois, salaire: MontantUnitaire, quotite: Heures, partiel: bool) -> R<(Vec<crate::LignePaie>, Vec<Avis>)> {
    let heures = |x: &Option<Heures>, nom: &str| crate::conges::heures_dites(ctx, e, x, nom);
    let (sup, a_50, comp) = (
        heures(&e.heures_supplementaires, "Heures supplémentaires")?,
        heures(&e.heures_supplementaires_a_50, "Heures supplémentaires à 50 %")?,
        heures(&e.heures_complementaires, "Heures complémentaires")?,
    );
    if sup.est_nul() && comp.est_nul() && a_50.est_nul() {
        return Ok((Vec::new(), Vec::new()));
    }
    if partiel && !(sup.est_nul() && a_50.est_nul()) {
        return Err(socle::refus!(
            "{} : son contrat est à temps partiel ({} h par mois) ; les heures au-delà de son contrat sont des heures \
             complémentaires (C. trav. L3123-20). Les dire dans « Heures complémentaires ». Rien n'est calculé.",
            qui(ctx, e),
            virgule(quotite.a_deux_decimales())
        ));
    }
    if !partiel && !comp.est_nul() {
        return Err(socle::refus!(
            "{} : son contrat est à temps plein ; les heures au-delà de la durée légale sont des heures supplémentaires (C. trav. \
             L3121-28). Les dire dans « Heures supplémentaires ». Rien n'est calculé.",
            qui(ctx, e)
        ));
    }
    let Some(horaire) = salaire.par_heure(quotite) else {
        return Err(socle::refus!("{} : ses heures par mois sont nulles ; le taux horaire de ses heures en plus ne se calcule pas.", qui(ctx, e)));
    };
    let idcc = ctx.entreprise.idcc.dite();
    let (rubrique, reparties) = if partiel {
        (HEURE_COMPLEMENTAIRE, droit::heures_en_plus::complementaires(idcc, comp, quotite)?)
    } else {
        let salarie = crate::conges::salarie_de(e)?;
        let deja = if droit::heures_en_plus::paliers_conventionnels(idcc)? || droit::clauses::releve(idcc)?.is_some_and(|c| c.heures_supplementaires.is_some()) {
            crate::conges::heures_supplementaires_des_mois_anterieurs(ctx, mois, &salarie)?
        } else {
            Heures::ZERO
        };
        (HEURE_SUPPLEMENTAIRE, droit::heures_en_plus::supplementaires(idcc, sup, a_50, deja)?)
    };
    let mut out = Vec::new();
    for p in &reparties.paliers {
        // Le taux horaire majore : le taux horaire fois cent pour cent plus la majoration.
        let taux = horaire.fois_taux(Taux::CENT_POUR_CENT + p.majoration).a_quatre_decimales();
        out.push(crate::LignePaie::Composee(crate::ligne::Composee {
            rubrique: rubrique.code().clone(),
            paiement: crate::ligne::PaiementDeLigne::Heures(courte(p.heures), courte(taux)),
            heures: None,
            precision: Some(format!("majorées de {} %", virgule(p.majoration))),
            libelle: None,
            dates: Vec::new(),
        }));
    }
    let mut avis = vec![info(format!(
        "{} : {} heures {} au taux horaire de son contrat ({}, le salaire mensuel sur ses {} h), {}.",
        qui(ctx, e),
        virgule(reparties.paliers.iter().map(|p| p.heures).sum::<Heures>()),
        if partiel { "complémentaires" } else { "supplémentaires" },
        euros(horaire),
        virgule(quotite.a_deux_decimales()),
        reparties
            .paliers
            .iter()
            .map(|p| format!("{} h majorées de {} %", virgule(p.heures), virgule(p.majoration)))
            .collect::<Vec<_>>()
            .join(", ")
    ))];
    avis.extend(reparties.avis.into_iter().map(avertir));
    Ok((out, avis))
}

/// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE QUI VISENT LA CARTE `carte` (`droit::clauses::heures_supplementaires_de_la_semaine`) :
/// celles de l'annexe de la fiche Entreprise, pour un salarie que sa carte dit technicien ou administratif, comme la
/// majoration d'amplitude (`amplitude::regle`). Une carte payee au mois a les siennes (`lignes`). `None` : aucune.
pub fn regle_de_la_semaine(ctx: &Contexte, carte: &Carte) -> R<Option<droit::clauses::HeuresSupplementairesDeLaSemaine>> {
    let (mensuelle, statut, _) = crate::proposees::lu_sur_la_carte(ctx, carte)?;
    if mensuelle == Some(true) {
        return Ok(None);
    }
    droit::clauses::heures_supplementaires_de_la_semaine(ctx.entreprise.idcc.dite(), ctx.entreprise.annexe_convention.dite().copied(), statut)
}

/// LES LIGNES DES HEURES SUPPLEMENTAIRES DE LA SEMAINE de la carte `carte` de `mois`, dont les lignes `lignes` (chacune
/// avec sa rubrique) disent les heures jour par jour, chacune avec le rang (dans `lignes`) de la premiere ligne qui porte
/// son taux, sous laquelle elle se pose. Aucune sans regle (`regle_de_la_semaine`).
///
/// - LA SEMAINE : la semaine civile, du lundi au dimanche (3090, annexe IV, art. 3.2.5 ; annexe II, III.3, art. 10 :
///   « La semaine est, en principe, le cadre de référence [...] du déclenchement des heures supplémentaires » ; C.
///   trav. L3121-29 : « Les heures supplémentaires se décomptent par semaine »). Ses heures sont celles du salarie, pas
///   celles d'un contrat ni d'un mois : celles que ses paies validees chez la compagnie ont deja payees dans la semaine
///   (un autre contrat, le mois d'avant d'une semaine a cheval) comptent d'abord (`deja_faites`) ; ce qui n'est pas
///   valide n'est pas compte.
/// - LEUR MAJORATION : chaque heure de rang au-dela de 35 prend celle de son palier (`droit::heures_en_plus::de_la_semaine`),
///   au taux le plus haut des lignes du jour ou elle est faite (`amplitude::par_jour`), les jours dans leur ordre : une
///   ligne `MAJORATION_SUPPLEMENTAIRE` par taux et par palier. INFERENCE, ecrite comme telle : les textes ne disent pas
///   quel taux horaire majorer quand les lignes d'un jour en ont plusieurs ; le moteur prend celui que la majoration
///   d'amplitude prend (Leandre, 02/12/2026 : l'interet du salarie).
/// - LA MAJORATION D'AMPLITUDE DE LA SEMAINE S'EN DEDUIT, dans sa limite (annexe IV, art. 3.3.1 : « ces majorations
///   seront déduites des éventuelles majorations pour heures supplémentaires hebdomadaires » ; note [1] de l'avenant du
///   21/07/2025) : une ligne `AMPLITUDE_DEDUITE`, sous la premiere ligne des heures supplementaires.
pub fn de_la_semaine(ctx: &Contexte, carte: &Carte, lignes: &[(&crate::LignePaie, &droit::catalogue::Rubrique)], mois: Mois) -> R<Vec<(usize, crate::LignePaie)>> {
    let Some(s) = regle_de_la_semaine(ctx, carte)? else { return Ok(Vec::new()) };
    let a = if s.amplitude_deduite { crate::amplitude::regle(ctx, carte)? } else { None };
    let mut semaines: std::collections::BTreeMap<socle::date::Jour, Vec<JourDeTravail>> = std::collections::BTreeMap::new();
    for (jour, (heures, coche, taux)) in crate::amplitude::par_jour(lignes) {
        let lundi = socle::date::Periode::semaine_civile(jour)?.debut();
        semaines.entry(lundi).or_default().push(JourDeTravail { heures, coche, taux });
    }
    if semaines.is_empty() {
        return Ok(Vec::new());
    }
    Ok(majorees(&s, a.as_ref(), &deja_faites(ctx, carte, mois, semaines)?))
}

/// Un jour des lignes d'une carte (`amplitude::par_jour`) : ses heures sur toutes ses lignes d'heures, s'il est coche
/// « Amplitude de plus de 10 heures », et le taux le plus haut de ses lignes avec le rang de la premiere qui le porte.
struct JourDeTravail {
    heures: Heures,
    coche: bool,
    taux: Option<(MontantUnitaire, usize)>,
}

/// LES HEURES QUE LES PAIES VALIDEES DU SALARIE de la carte `carte` ont deja payees dans chacune des semaines civiles
/// (par leur lundi, `semaines`, avec les jours de la carte) : les heures de leurs lignes d'heures (`amplitude::par_jour`),
/// jour par jour, dans tous les mois que ces semaines touchent ; la paie de cette carte a `mois`, quand elle est validee,
/// n'en est pas. Chaque semaine rendue avec ses jours, dans l'ordre.
fn deja_faites(ctx: &Contexte, carte: &Carte, mois: Mois, semaines: std::collections::BTreeMap<socle::date::Jour, Vec<JourDeTravail>>) -> R<Vec<(Heures, Vec<JourDeTravail>)>> {
    let mut out: Vec<(socle::date::Periode, Heures, Vec<JourDeTravail>)> = Vec::with_capacity(semaines.len());
    let mut les_mois = std::collections::BTreeSet::new();
    for (lundi, jours) in semaines {
        let s = socle::date::Periode::semaine_civile(lundi)?;
        les_mois.extend(s.mois());
        out.push((s, Heures::ZERO, jours));
    }
    // Une carte qui ne dit pas encore son salarie n'a aucune autre paie (la route la rend ; le calcul la refuse ailleurs).
    let Some(salarie) = carte.salarie.as_ref() else { return Ok(out.into_iter().map(|(_, h, jours)| (h, jours)).collect()) };
    for m in les_mois {
        for p in crate::etats::paies_validees(ctx, m, salarie)? {
            let e = &p.engagement;
            if carte.numero.is_some() && e.numero == carte.numero && e.mois == mois {
                continue;
            }
            let mut rubriques = Vec::with_capacity(e.lignes.len());
            for l in &e.lignes {
                rubriques.push(droit::catalogue::rubrique(&ctx.racine, l.rubrique(), &l.jour_de_sa_rubrique(e.mois))?);
            }
            let avec: Vec<(&crate::LignePaie, &droit::catalogue::Rubrique)> = e.lignes.iter().zip(&rubriques).collect();
            for (jour, (heures, _, _)) in crate::amplitude::par_jour(&avec) {
                if let Some((_, h, _)) = out.iter_mut().find(|(s, _, _)| s.contient(&jour)) {
                    *h += heures;
                }
            }
        }
    }
    Ok(out.into_iter().map(|(_, h, jours)| (h, jours)).collect())
}

/// LES LIGNES DES HEURES SUPPLEMENTAIRES des semaines `semaines` (chacune les heures deja faites, puis ses jours dans
/// l'ordre) sous la regle `s`, moins la majoration d'amplitude `a` de chacune (`de_la_semaine`). Dans l'ordre de leur
/// rang.
fn majorees(s: &droit::clauses::HeuresSupplementairesDeLaSemaine, a: Option<&droit::clauses::AmplitudeJournaliere>, semaines: &[(Heures, Vec<JourDeTravail>)]) -> Vec<(usize, crate::LignePaie)> {
    use crate::ligne::PaiementDeLigne;
    // Par taux et par majoration : leurs heures, et le rang de la premiere ligne qui porte le taux.
    let mut par_palier: Vec<(MontantUnitaire, Taux, Heures, usize)> = Vec::new();
    let mut deduite = Montant::ZERO;
    for (deja, jours) in semaines {
        let mut faites = *deja;
        let (mut des_heures, mut de_l_amplitude) = (Montant::ZERO, Montant::ZERO);
        for j in jours {
            let paliers = droit::heures_en_plus::de_la_semaine(s, faites, j.heures);
            faites += j.heures;
            // Un jour dont aucune ligne ne dit encore son taux : ses heures comptent, sa ligne demande son taux.
            let Some((t, k)) = j.taux else { continue };
            for p in paliers {
                des_heures += PaiementDeLigne::HeuresMajorees(p.heures, t, p.majoration.en_coefficient()).montant();
                match par_palier.iter_mut().find(|(tx, m, _, _)| *tx == t && *m == p.majoration) {
                    Some(x) => {
                        x.2 += p.heures;
                        x.3 = x.3.min(k);
                    }
                    None => par_palier.push((t, p.majoration, p.heures, k)),
                }
            }
            if let Some(a) = a {
                if (j.coche || a.passe_forcement(j.heures)) && j.heures > a.au_dela {
                    de_l_amplitude += PaiementDeLigne::HeuresMajorees(j.heures - a.au_dela, t, a.majoration.en_coefficient()).montant();
                }
            }
        }
        deduite += des_heures.min(de_l_amplitude);
    }
    let mut out: Vec<(usize, crate::LignePaie)> = par_palier
        .iter()
        .map(|(t, m, h, k)| {
            (
                *k,
                crate::LignePaie::Composee(crate::ligne::Composee {
                    rubrique: MAJORATION_SUPPLEMENTAIRE.code().clone(),
                    paiement: PaiementDeLigne::HeuresMajorees(courte(*h), courte(*t), m.en_coefficient()),
                    heures: None,
                    precision: Some(format!("majorées de {} %", virgule(*m))),
                    libelle: None,
                    dates: Vec::new(),
                }),
            )
        })
        .collect();
    let deduite = deduite.au_centime();
    if let Some(k) = par_palier.iter().map(|x| x.3).min().filter(|_| deduite > Montant::ZERO) {
        out.push((k, crate::LignePaie::composee(AMPLITUDE_DEDUITE, PaiementDeLigne::une_fois(droit::catalogue::Unite::Forfait, deduite))));
    }
    out.sort_by_key(|(k, _)| *k);
    out
}

/// LES HEURES QUE PAIENT, parmi `lignes` d'une paie (chacune sa rubrique et sa quantite), celles de la rubrique des
/// heures en plus `rubrique` : leurs rubriques comptent des heures (`rubriques-base.json`) ; une autre grandeur se
/// refuse. Le seul chemin : la deduction patronale, la base des heures, le cumul de l'annee
/// (`conges::heures_supplementaires_des_mois_anterieurs`) et la duree d'un temps partiel (`calcul::duree_du_temps_partiel`).
/// Chaque ligne se reconnait par sa regle (`regles`).
pub(crate) fn payees<'a>(rubrique: &RegleDeRubrique, regles: &Regles, lignes: impl IntoIterator<Item = (&'a CodeDeRubrique, Option<QuantiteDeLigne>)>) -> R<Heures> {
    lignes.into_iter().filter(|(code, _)| regles.de(code) == *rubrique).try_fold(Heures::ZERO, |a, (code, q)| match q {
        Some(QuantiteDeLigne::Heures(h)) => Ok(a + h),
        _ => Err(socle::refus!("La ligne {} des heures en plus ne compte pas des heures : le signaler au développeur.", code)),
    })
}

/// LES HEURES SUPPLEMENTAIRES QUE PAIENT les lignes de remuneration `lb` d'une paie (`HEURE_SUPPLEMENTAIRE`, et la
/// majoration de celles de la semaine, `MAJORATION_SUPPLEMENTAIRE`).
pub(crate) fn supplementaires_payees(lb: &[LigneBrut], regles: &Regles) -> R<Heures> {
    let de = |r: &RegleDeRubrique| payees(r, regles, lb.iter().map(|l| (&l.code, l.paiement.quantite())));
    Ok(de(&HEURE_SUPPLEMENTAIRE)? + de(&MAJORATION_SUPPLEMENTAIRE)?)
}

/// LA REMUNERATION DES HEURES EN PLUS QUE PAIE LA LIGNE `l`, de regle `regle` : son montant ; pour la majoration des heures
/// de la semaine (`MAJORATION_SUPPLEMENTAIRE`), ses heures a leur taux horaire, que les lignes d'heures paient deja, plus
/// sa majoration (BOSS § 280 : « La rémunération des heures supplémentaires est égale au nombre de ces heures multiplié
/// par leur rémunération horaire, tenant compte de la majoration à laquelle elles donnent lieu »). La majoration
/// d'amplitude qui s'en deduit en est payee par sa propre ligne : elle en reste une part.
fn remuneration_de(l: &LigneBrut, regle: RegleDeRubrique) -> R<Montant> {
    if regle != MAJORATION_SUPPLEMENTAIRE {
        return Ok(l.montant);
    }
    match l.paiement {
        crate::ligne::PaiementDeLigne::HeuresMajorees(h, t, _) => Ok(l.montant + crate::ligne::PaiementDeLigne::Heures(h, t).montant().au_centime()),
        _ => Err(socle::refus!("La ligne {} des heures supplémentaires ne paie pas des heures majorées : le signaler au développeur.", l.code)),
    }
}

/// Les heures complementaires que paient les lignes de remuneration `lb` d'une paie (`HEURE_COMPLEMENTAIRE`).
fn complementaires_payees(lb: &[LigneBrut], regles: &Regles) -> R<Heures> {
    payees(&HEURE_COMPLEMENTAIRE, regles, lb.iter().map(|l| (&l.code, l.paiement.quantite())))
}

/// Ce que les heures en plus d'une paie font apres ses cotisations.
pub(crate) struct Suites {
    pub lignes: Vec<LigneCotisation>,
    pub reduction: Montant,
    pub deduction: Montant,
    pub remuneration: Montant,
    pub heures: Heures,
    pub exonere: Montant,
    pub avis: Vec<String>,
}

/// LES SUITES DES HEURES EN PLUS d'une paie de `brut`, ses lignes de remuneration `lb` et ses cotisations `lignes` (la
/// reduction generale comprise), `tot_pat` ses cotisations patronales, `abattue_csg` la part de son brut que l'abattement
/// de la CSG abat ; `None` sans heure en plus.
/// - LA REDUCTION DE COTISATIONS SALARIALES (L241-17, II ; D241-21 ; BOSS § 350-370) : la remuneration des heures,
///   majorations comprises, fois le taux moyen des cotisations salariales d'assurance vieillesse (la famille RETRAITE du
///   bulletin : vieillesse, Agirc-Arrco, CET ; pas l'Apec) sur le brut, dans la limite de 11,31 % ; imputee sur la
///   vieillesse salariale de base (L241-3) et dans sa limite (L241-17, II ; BOSS § 450-480).
/// - LA DEDUCTION PATRONALE (L241-18 et L241-18-1 ; D241-24) : par heure supplementaire (pas complementaire, BOSS § 570),
///   1,50 EUR sous vingt salaries, 0,50 EUR a partir de vingt (l'effectif de L130-1), dans la limite des cotisations
///   patronales du salarie.
/// - L'EXONERATION D'IMPOT (CGI 81 quater) : le montant net des heures sort de la remuneration nette fiscale et se declare
///   a part (fiche net-entreprises 2066, S21.G00.58.003 = 01). La limite annuelle de 7 500 EUR se compte sur ce net,
///   dans l'annee civile, chez l'employeur (`deja`) : le cas d'exemple 1c de la fiche 2066
///   (`atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche2066-heures-supplementaires-exonerees-20251021.txt`)
///   ecrit « le plafond annuel d'exoneration de 8 037 euros brut est atteint » et « 100 euros brut (soit 93.32 euros
///   net) » : les 7 500 EUR de l'article 81 quater sont un net. Le net est la remuneration des heures moins la CSG
///   deductible qui la frappe (l'exemple 1a de la fiche : 400 EUR, 373,28 EUR, soit 400 moins 6,8 % de 98,25 %) ;
///   INFERENCE, ecrite comme telle, ce qu'on en retire de plus : ce que ses autres cotisations salariales, a leur taux
///   moyen sur le brut, laissent apres la reduction (la fiche n'en montre aucune).
pub(crate) fn apres_les_cotisations(
    ctx: &Contexte, bar: &droit::forme_bareme::Pile, lb: &[LigneBrut], lignes: &[LigneCotisation], brut: Montant, abattue_csg: Montant, tot_pat: Montant, deja: impl FnOnce() -> R<Montant>,
) -> R<Option<Suites>> {
    let regles = Regles::lire(&ctx.racine)?;
    let mut remuneration = Montant::ZERO;
    for l in lb {
        let regle = regles.de(&l.code);
        if [HEURE_SUPPLEMENTAIRE, HEURE_COMPLEMENTAIRE, MAJORATION_SUPPLEMENTAIRE].contains(&regle) {
            remuneration += remuneration_de(l, regle)?;
        }
    }
    if remuneration <= Montant::ZERO || brut <= Montant::ZERO {
        return Ok(None);
    }
    let supplementaires = supplementaires_payees(lb, &regles)?;
    let heures = supplementaires + complementaires_payees(lb, &regles)?;
    let sal = |f: &dyn Fn(&LigneCotisation) -> bool| lignes.iter().filter(|l| f(l)).fold(Montant::ZERO, |a, l| a + l.montant_sal);
    let mut avis = Vec::new();

    // La reduction salariale.
    let vieillesse = sal(&|l| l.famille == droit::forme_bareme::FAMILLE_RETRAITE);
    // Le brut n'est pas nul (plus haut).
    let moyen = vieillesse.rapport(brut).ok_or_else(|| refus("le brut d'une paie aux heures en plus est nul"))?.en_taux();
    let taux = moyen.min(droit::heures_en_plus::taux_maximum_de_reduction()?).a_deux_decimales();
    let de_base = sal(&|l| l.est(&VIEIL_PLAF) || l.est(&VIEIL_DEPLAF));
    let reduction = remuneration.fois_taux(taux).au_centime().min(de_base).max(Montant::ZERO);
    let genre = if supplementaires.est_nul() { "complémentaires" } else { "supplémentaires" };
    let mut out = vec![LigneCotisation {
        id: REDUCTION,
        famille: droit::forme_bareme::FAMILLE_ALLEGEMENTS,
        libelle: format!("Réduction de cotisations salariales sur heures {}", genre),
        base: BaseDeCotisation::Montant(remuneration),
        taux_pat: None,
        montant_pat: Montant::ZERO,
        taux_sal: Some(socle::grandeurs::courte(taux)),
        montant_sal: -reduction,
        masquer_base_et_taux: false,
    }];

    // La deduction patronale, des heures supplementaires seules.
    let mut deduction = Montant::ZERO;
    if !supplementaires.est_nul() {
        let annee = ctx.lue_au.annee();
        let au_moins_20 = ctx.effectif()?.atteint(socle::grandeurs::Effectif::personnes(20), annee).map_err(|e| {
            e.reformuler(|p| format!("La déduction patronale des heures supplémentaires dépend de l'effectif (CSS L241-18, L241-18-1 : moins de vingt salariés ou au moins vingt). {}", p))
        })?;
        let par_heure = droit::heures_en_plus::deduction_par_heure(au_moins_20)?;
        deduction = (supplementaires * par_heure).au_centime().min(tot_pat.max(Montant::ZERO));
        if !deduction.est_nul() {
            out.push(LigneCotisation {
                id: DEDUCTION,
                famille: droit::forme_bareme::FAMILLE_ALLEGEMENTS,
                libelle: "Déduction patronale sur heures supplémentaires".into(),
                // Sa base compte des heures : la liste des bases en heures le dit (`calcul::BASES_EN_HEURES`).
                base: BaseDeCotisation::Heures(supplementaires),
                taux_pat: None,
                montant_pat: -deduction,
                taux_sal: None,
                montant_sal: Montant::ZERO,
                masquer_base_et_taux: true,
            });
        }
    }

    // L'exoneration d'impot : le net des heures.
    // La CSG deductible que la paie retient (une paie sans CSG n'en deduit rien) ; sa ligne porte son taux. Les heures y
    // entrent pour leur part de l'assiette de la paie (`Pile::assiette_csg`, dont l'abattement abat `abattue_csg`).
    let taux_csg = lignes
        .iter()
        .filter(|l| l.est(&CSG_DED))
        .take(1)
        .map(|l| l.taux_sal.ok_or_else(|| refus("la ligne de CSG déductible n'a pas de taux salarial")))
        .sum::<R<Taux>>()?;
    let csg_deductible = bar.assiette_csg(remuneration, brut, abattue_csg).fois_taux(taux_csg).au_centime();
    let autres = sal(&|l| !(l.est(&CSG_DED) || l.est(&CSG_CRDS_ND) || l.est(&MUTUELLE)));
    let leurs_cotisations = autres.prorata(remuneration, brut).au_centime();
    let net = (remuneration - csg_deductible - (leurs_cotisations - reduction).max(Montant::ZERO)).max(Montant::ZERO);
    let deja = deja()?;
    let limite = droit::heures_en_plus::limite_de_l_exoneration()?;
    let reste = (limite - deja).max(Montant::ZERO);
    let exonere = net.min(reste);
    if exonere < net {
        avis.push(format!(
            "Heures en plus : {} nets exonérés d'impôt cette année avant ce mois ; la limite de {} (CGI 81 quater) laisse {} \
             exonérés ce mois, le reste ({}) est imposable.",
            euros(deja),
            euros(limite),
            euros(exonere),
            euros(net - exonere)
        ));
    }
    Ok(Some(Suites { lignes: out, reduction, deduction, remuneration, heures, exonere, avis }))
}
