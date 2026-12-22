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
//! semaine civile, au-dela de la duree legale, deja payees par ses lignes d'heures, dont le moteur pose la majoration
//! (`de_la_semaine`), moins celle des journees de grande amplitude de la meme semaine (`amplitude`) ; leur remuneration
//! entiere suit le meme chemin (`apres_les_cotisations`).

use droit::fiche::Lue;

use crate::calcul::{BaseDeCotisation, LigneBrut, LigneCotisation};
use crate::conges::{avertir, info, qui};
use crate::ligne::QuantiteDeLigne;
use crate::amplitude::JourDeTravail;
use crate::saisie::{Carte, RangDansLeMois};
use crate::Avis;
use droit::contexte::IdSalarie;
use socle::date::Jour;
use std::collections::BTreeMap;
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
pub(crate) fn lignes(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, au: &droit::natures::AuMois, e: &Carte, mois: Mois, salaire: MontantUnitaire, quotite: Heures, partiel: bool) -> R<(Vec<crate::LignePaie>, Vec<Avis>)> {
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
            {
                // L'annee des heures supplementaires : l'annee civile, ou celle qu'un accord fixe
                // (`ChampsEntreprise::debut_annee_heures_supplementaires`, une case des permanents).
                let debut = ctx.entreprise.permanent.ouvrir(au).debut_annee_heures_supplementaires.dite().map(|d| d.mois());
                let avant = crate::variables::mois_de_l_annee_des_heures(mois, debut)?;
                crate::conges::heures_supplementaires_des_mois_anterieurs(ctx, &crate::variables::panier_des_mois(ctx, compagnie, &salarie, avant.clone()), &avant, mois)?
            }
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
/// celles de l'annexe de la fiche Employeur, pour un salarie que sa carte dit technicien ou administratif, comme la
/// majoration d'amplitude (`amplitude::regle`). Une carte payee au mois a les siennes (`lignes`). `None` : aucune.
fn regle_de_la_semaine(ctx: &Contexte, carte: &Carte) -> R<Option<droit::clauses::HeuresSupplementairesDeLaSemaine>> {
    let (mensuelle, statut, _) = crate::proposees::lu_sur_la_carte(ctx, carte)?;
    if mensuelle == Some(true) {
        return Ok(None);
    }
    droit::clauses::heures_supplementaires_de_la_semaine(ctx.entreprise.idcc.dite(), ctx.entreprise.annexe_convention.dite().copied(), statut)
}

/// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE D'UNE CARTE (`de_la_semaine`) : la loi qui les majore (son seuil et ses
/// paliers, que la route dit sous chaque ligne), et les lignes de leur majoration, chacune avec le rang (dans les lignes
/// de la carte) de la premiere ligne qui porte son taux, sous laquelle elle se pose.
///
/// Heures supplémentaires de la semaine d'une carte, telles que le moteur les pose : la loi qui les majore, et les
/// lignes de leur majoration et de l'amplitude déduite, chacune sous la ligne d'heures qui porte son taux ; chaque
/// heure a son rang dans la semaine du salarié, par son jour, puis par l'engagement (le premier commencé, puis l'ordre
/// de l'écran), lu dans la saisie des autres cartes valides, jamais en calculant leur paie ; la majoration d'amplitude
/// de toute la semaine se déduit, paie après paie dans l'ordre de leur première heure, chacune au plus sa majoration
/// d'heures supplémentaires.
pub struct DeLaSemaine {
    pub loi: droit::permanents::HeuresSupplementaires,
    pub lignes: Vec<(usize, crate::LignePaie)>,
}

/// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE de la carte de rang `rang` parmi les cartes `cartes` de l'ecran de `mois`,
/// dont les lignes `lignes` (chacune avec sa rubrique) disent les heures jour par jour. `None` sans regle
/// (`regle_de_la_semaine`), ou pour une carte qui ne dit pas encore son salarie (sa semaine n'a pas d'autres heures a
/// lire : rien ne s'y majore).
///
/// - LA SEMAINE : la semaine civile, du lundi au dimanche (3090, annexe IV, art. 3.2.5 ; annexe II, III.3, art. 10 :
///   « La semaine est, en principe, le cadre de référence [...] du déclenchement des heures supplémentaires » ; C.
///   trav. L3121-29 : « Les heures supplémentaires se décomptent par semaine »). Ses heures sont celles du salarie, pas
///   celles d'un contrat ni d'un mois : celles de ses autres engagements valides comptent aussi (`des_autres`), lues
///   dans leur saisie, jamais en calculant leur paie.
/// - LE RANG D'UNE HEURE dans la semaine se fixe par son jour ; un meme jour, par l'engagement qui la paie, le premier
///   commence d'abord, puis l'ordre de l'ecran du mois. INFERENCE, ecrite comme telle : les textes comptent les heures de
///   la semaine sans dire laquelle d'un meme jour vient avant l'autre ; le rang ne depend jamais de l'ordre de validation.
///   Chaque paie ne prend que les heures supplementaires de ses propres heures, au rang qu'elles ont : deux paies de la
///   semaine n'en prennent jamais deux fois la meme.
/// - LEUR MAJORATION : chaque heure de rang au-dela de la duree legale prend celle de son palier
///   (`droit::heures_en_plus::de_la_semaine`), au taux le plus haut des lignes du jour ou elle est faite
///   (`amplitude::par_jour`) : une ligne `MAJORATION_SUPPLEMENTAIRE` par taux et par palier. INFERENCE, ecrite comme
///   telle : les textes ne disent pas quel taux horaire majorer quand les lignes d'un jour en ont plusieurs ; le moteur
///   prend celui que la majoration d'amplitude prend (Leandre, 02/12/2026 : l'interet du salarie).
/// - LA MAJORATION D'AMPLITUDE DE LA SEMAINE S'EN DEDUIT, dans sa limite (annexe IV, art. 3.3.1 : « ces majorations
///   seront déduites des éventuelles majorations pour heures supplémentaires hebdomadaires » ; note [1] de l'avenant du
///   21/07/2025) : les majorations d'amplitude de toute la semaine du salarie, celles des jours de la carte et celles
///   des autres cartes (jours coches ou au-dela du seuil, lus dans leur saisie), se deduisent des majorations des heures
///   supplementaires de la semaine. Les paies de la semaine les deduisent l'une apres l'autre, dans l'ordre de leurs
///   heures (le rang de leur premiere heure) : chacune au plus la majoration de ses propres heures supplementaires, moins
///   ce qu'une paie d'avant a deja deduit (`majorees`). La semaine paie ainsi la plus grande des deux majorations, jamais
///   les deux. Une ligne `AMPLITUDE_DEDUITE`, sous la premiere ligne des heures supplementaires.
///
/// `validation` : celle sous laquelle la carte se calcule (`etats::EnValidation`) ; son engagement compte valide dans les
/// autres mois (`etats::cartes_validees`).
pub fn de_la_semaine(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cartes: &[Carte], rang: RangDansLeMois, lignes: &[(&crate::LignePaie, &droit::catalogue::Rubrique)], mois: Mois) -> R<Option<DeLaSemaine>> {
    let carte = rang.dans(cartes).ok_or_else(|| socle::refus!(socle::du_logiciel!("La carte {} n'est pas dans son mois."), rang))?;
    let Some(s) = regle_de_la_semaine(ctx, carte)? else { return Ok(None) };
    let Some(salarie) = carte.salarie.as_ref() else { return Ok(None) };
    let loi = droit::heures_en_plus::loi_de_la_semaine()?;
    let siens = crate::amplitude::par_jour(lignes);
    if siens.is_empty() {
        return Ok(Some(DeLaSemaine { loi, lignes: Vec::new() }));
    }
    let deduite = s.amplitude_deduite;
    let sienne = PaieDeLaSemaine { debut: carte.debut, mois, rang };
    let a = if deduite { crate::amplitude::regle(ctx, carte)? } else { None };
    let mut apports = apports_des_jours(sienne, &siens, a.as_ref())?;
    let lundis: std::collections::BTreeSet<Jour> = apports.iter().map(|x| x.lundi).collect();
    for x in des_autres(ctx, compagnie, cartes, rang, salarie, mois, &lundis, deduite)? {
        if lundis.contains(&x.lundi) {
            apports.push(x);
        }
    }
    let lignes = majorees(&loi, sienne, &apports)?;
    Ok(Some(DeLaSemaine { loi, lignes }))
}

/// UNE PAIE DE LA SEMAINE DU SALARIE, ce qui la designe et range ses heures un meme jour (`de_la_semaine`) : le debut de
/// son engagement, puis son mois et son rang dans l'ecran de ce mois.
///
/// Paie de la semaine d'un salarié, telle que le décompte de ses heures supplémentaires la désigne et range ses heures
/// un même jour : le début de son engagement, son mois, son rang dans l'écran de ce mois) ; et ce qu'un de ses jours
/// apporte à la semaine (ses heures, son taux, la majoration d'amplitude qu'il paie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PaieDeLaSemaine {
    debut: Option<Jour>,
    mois: Mois,
    rang: RangDansLeMois,
}

/// CE QU'UN JOUR D'UNE PAIE APPORTE A LA SEMAINE : la paie, le lundi de sa semaine, le jour, ce qu'il a saisi
/// (`amplitude::JourDeTravail`), et la majoration d'amplitude qu'il paie.
struct Apport {
    paie: PaieDeLaSemaine,
    lundi: Jour,
    jour: Jour,
    travail: JourDeTravail,
    amplitude: Montant,
}

/// Les apports des jours `jours` de la paie `paie`, sous la majoration d'amplitude `a` qui la vise (`None` : aucune, ou
/// elle ne se deduit pas). Un jour sans majoration d'amplitude n'en paie aucune ; un jour dont aucune ligne ne dit son
/// taux n'en paie pas encore (sa ligne le demande, et sa paie ne se calcule pas sans lui).
fn apports_des_jours(paie: PaieDeLaSemaine, jours: &BTreeMap<Jour, JourDeTravail>, a: Option<&droit::clauses::AmplitudeJournaliere>) -> R<Vec<Apport>> {
    use crate::ligne::PaiementDeLigne;
    let mut out = Vec::with_capacity(jours.len());
    for (d, j) in jours {
        let amplitude = match (a, j.taux) {
            // Un jour sans heure au-dela du seuil n'a pas de majoration d'amplitude.
            (Some(a), Some((t, _))) => match j.majorees(a) {
                Some(h) => PaiementDeLigne::HeuresMajorees(h, t, a.majoration.en_coefficient()).montant(),
                None => Montant::ZERO,
            },
            _ => Montant::ZERO,
        };
        out.push(Apport { paie, lundi: socle::date::Periode::semaine_civile(*d)?.debut(), jour: *d, travail: *j, amplitude });
    }
    Ok(out)
}

/// LES APPORTS DES AUTRES ENGAGEMENTS VALIDES du salarie `salarie` aux semaines de lundis `lundis`, a cote de la carte
/// de rang `rang` parmi `cartes` (de `mois`). Ils se lisent dans ce que chaque autre carte a SAISI, ses lignes d'heures
/// jour par jour, au tarif que son calcul leur donne (`lignes_au_tarif`), sans calculer aucune paie : les autres cartes
/// de son mois dans `cartes` (le calcul du mois les tient, et l'empreinte de sa paie note leur saisie), et celles des
/// autres mois que ces semaines touchent (`etats::cartes_validees`, qui note la lecture). `deduite` : la majoration
/// d'amplitude de la semaine se deduit, et chaque carte apporte la sienne (`amplitude::regle`). Ce qui n'est pas valide
/// n'est pas compte.
fn des_autres(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cartes: &[Carte], rang: RangDansLeMois, salarie: &IdSalarie, mois: Mois, lundis: &std::collections::BTreeSet<Jour>, deduite: bool) -> R<Vec<Apport>> {
    let mut out = Vec::new();
    for (i, c) in RangDansLeMois::de_chacun(cartes) {
        if i == rang || c.valide.is_none() || c.salarie.as_ref() != Some(salarie) {
            continue;
        }
        out.extend(apports_saisis(ctx, c, PaieDeLaSemaine { debut: c.debut, mois, rang: i }, deduite)?);
    }
    let mut les_mois = std::collections::BTreeSet::new();
    for l in lundis {
        les_mois.extend(socle::date::Periode::semaine_civile(*l)?.mois());
    }
    les_mois.remove(&mois);
    for m in les_mois {
        for (i, c) in RangDansLeMois::de_chacun(compagnie.cartes_validees(m, salarie)?) {
            out.extend(apports_saisis(ctx, &c, PaieDeLaSemaine { debut: c.debut, mois: m, rang: i }, deduite)?);
        }
    }
    Ok(out)
}

/// Les apports de la carte `c`, celle de la paie `paie`, de ses lignes telles qu'elle les saisit, au tarif que son calcul
/// leur donne (`lignes_au_tarif`), chacune a sa rubrique du jour ou elle l'ecrit (`amplitude::par_jour`).
fn apports_saisis(ctx: &Contexte, c: &Carte, paie: PaieDeLaSemaine, deduite: bool) -> R<Vec<Apport>> {
    let au_tarif = crate::lignes_au_tarif(ctx, c.lignes(), paie.mois)?;
    // Aucune ligne qui prenne le tarif de la convention : les lignes telles que la carte les saisit.
    let lignes = match au_tarif.as_deref() {
        Some(l) => l,
        None => c.lignes(),
    };
    let mut rubriques = Vec::with_capacity(lignes.len());
    for l in lignes {
        rubriques.push(ctx.lu.catalogues()?.rubrique(l.rubrique(), &l.jour_de_sa_rubrique(paie.mois))?);
    }
    let avec: Vec<(&crate::LignePaie, &droit::catalogue::Rubrique)> = lignes.iter().zip(&rubriques).collect();
    let a = if deduite { crate::amplitude::regle(ctx, c)? } else { None };
    apports_des_jours(paie, &crate::amplitude::par_jour(&avec), a.as_ref())
}

/// LES LIGNES DES HEURES SUPPLEMENTAIRES DE LA PAIE `sienne` sous la loi `loi`, des apports `apports` de ses semaines
/// (les siens et ceux des autres paies du salarie, `de_la_semaine`) : chaque semaine, les heures prennent rang par leur
/// jour puis par leur paie ; chaque paie a la majoration de ses heures de rang au-dela de la duree legale ; puis les
/// paies, dans l'ordre de leur premiere heure, deduisent la majoration d'amplitude de la semaine, chacune au plus la
/// sienne, moins ce que les precedentes ont deduit. Dans l'ordre de leur rang.
fn majorees(loi: &droit::permanents::HeuresSupplementaires, sienne: PaieDeLaSemaine, apports: &[Apport]) -> R<Vec<(usize, crate::LignePaie)>> {
    use crate::ligne::PaiementDeLigne;
    let mut semaines: BTreeMap<Jour, Vec<&Apport>> = BTreeMap::new();
    for x in apports {
        semaines.entry(x.lundi).or_default().push(x);
    }
    // Par taux et par majoration : leurs heures, et le rang de la premiere ligne qui porte le taux.
    let mut par_palier: Vec<(MontantUnitaire, Taux, Heures, usize)> = Vec::new();
    let mut deduite = Montant::ZERO;
    for jours in semaines.values_mut() {
        jours.sort_by_key(|x| (x.jour, x.paie));
        let mut faites = Heures::ZERO;
        let mut amplitude = Montant::ZERO;
        // Les paies dans l'ordre de leur premiere heure, et la majoration des heures supplementaires de chacune.
        let mut paies: Vec<(PaieDeLaSemaine, Montant)> = Vec::new();
        for x in jours.iter() {
            let paliers = droit::heures_en_plus::de_la_semaine(loi, faites, x.travail.heures);
            faites += x.travail.heures;
            amplitude += x.amplitude;
            if !paies.iter().any(|(p, _)| *p == x.paie) {
                paies.push((x.paie, Montant::ZERO));
            }
            // Un jour dont aucune ligne ne dit encore son taux : ses heures comptent, sa ligne demande son taux.
            let Some((t, k)) = x.travail.taux else { continue };
            for p in paliers {
                let m = PaiementDeLigne::HeuresMajorees(p.heures, t, p.majoration.en_coefficient()).montant();
                if let Some(s) = paies.iter_mut().find(|(q, _)| *q == x.paie) {
                    s.1 += m;
                }
                if x.paie != sienne {
                    continue;
                }
                match par_palier.iter_mut().find(|(tx, m, _, _)| *tx == t && *m == p.majoration) {
                    Some(y) => {
                        y.2 += p.heures;
                        y.3 = y.3.min(k);
                    }
                    None => par_palier.push((t, p.majoration, p.heures, k)),
                }
            }
        }
        let mut reste = amplitude;
        for (p, des_heures) in paies {
            let d = des_heures.min(reste);
            reste -= d;
            if p == sienne {
                deduite += d;
            }
        }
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
    Ok(out)
}

/// LES HEURES QUE PAIENT, parmi `lignes` d'une paie (chacune sa rubrique et sa quantite), celles de la rubrique des
/// heures en plus `rubrique` : leurs rubriques comptent des heures (`rubriques-base.json`) ; une autre grandeur se
/// refuse. Le seul chemin : la deduction patronale, la base des heures, le cumul de l'annee
/// (`conges::heures_supplementaires_des_mois_anterieurs`) et la duree d'un temps partiel (`calcul::duree_du_temps_partiel`).
/// Chaque ligne se reconnait par sa regle (`regles`).
pub(crate) fn payees<'a>(rubrique: &RegleDeRubrique, regles: &Regles, lignes: impl IntoIterator<Item = (&'a CodeDeRubrique, Option<QuantiteDeLigne>)>) -> R<Heures> {
    lignes.into_iter().filter(|(code, _)| regles.de(code) == *rubrique).try_fold(Heures::ZERO, |a, (code, q)| match q {
        Some(QuantiteDeLigne::Heures(h)) => Ok(a + h),
        _ => Err(socle::refus!(socle::du_logiciel!("La ligne {} des heures en plus ne compte pas des heures."), code)),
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
        _ => Err(socle::refus!(socle::du_logiciel!("La ligne {} des heures supplémentaires ne paie pas des heures majorées."), l.code)),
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
///   vieillesse salariale de base (L241-3) et dans sa limite (L241-17, II ; BOSS § 450-480). Un apprenti (`apprenti`), que
///   son contrat exonere deja sous un plafond, n'en a que pour la part de ces heures qui le depasse (BOSS, exoneration
///   contrat d'apprentissage, § 140), et sa CSG de meme.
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
    ctx: &Contexte, bar: &droit::forme_bareme::Pile, lb: &[LigneBrut], lignes: &[LigneCotisation], brut: Montant, abattue_csg: Montant, apprenti: Option<&droit::contrat_d_apprentissage::Exoneration>, tot_pat: Montant, deja: impl FnOnce() -> R<Montant>,
) -> R<Option<Suites>> {
    let regles = ctx.lu.regles()?;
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
    let (cotisee, de_base) = match apprenti {
        Some(e) => (e.au_dela(remuneration, brut).au_centime(), e.au_dela(de_base, brut).au_centime()),
        None => (remuneration, de_base),
    };
    let reduction = cotisee.fois_taux(taux).au_centime().min(de_base).max(Montant::ZERO);
    let genre = if supplementaires.est_nul() { "complémentaires" } else { "supplémentaires" };
    let mut out = Vec::new();
    let de_la_reduction = LigneCotisation {
        id: REDUCTION,
        famille: droit::forme_bareme::FAMILLE_ALLEGEMENTS,
        libelle: format!("Réduction de cotisations salariales sur heures {}", genre),
        base: BaseDeCotisation::Montant(cotisee),
        taux_pat: None,
        montant_pat: Montant::ZERO,
        taux_sal: Some(socle::grandeurs::courte(taux)),
        montant_sal: -reduction,
        masquer_base_et_taux: false,
    };
    if !cotisee.est_nul() {
        out.push(de_la_reduction);
    }

    // La deduction patronale, des heures supplementaires seules.
    let mut deduction = Montant::ZERO;
    if !supplementaires.est_nul() {
        let annee = ctx.lue_au.annee();
        let au_moins_20 = ctx.effectif()?.atteint(socle::grandeurs::Effectif::personnes(20), annee);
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
    let assiette_csg = match apprenti {
        Some(e) if e.csg_due(brut) => bar.assiette_csg(e.au_dela(remuneration, brut), e.au_dela(brut, brut), abattue_csg),
        Some(_) => Montant::ZERO,
        None => bar.assiette_csg(remuneration, brut, abattue_csg),
    };
    let csg_deductible = assiette_csg.fois_taux(taux_csg).au_centime();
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
