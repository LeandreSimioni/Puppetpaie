//! LES HEURES EN PLUS D'UN SALARIE PAYE AU MOIS : ses heures supplementaires (temps plein) ou complementaires (temps
//! partiel) du mois, des faits de sa carte (`heures_supplementaires`, `heures_supplementaires_a_50`,
//! `heures_complementaires`), dont le moteur fait les lignes du bulletin (`lignes`, une par majoration :
//! `droit::heures_en_plus`) et ce qui les suit au calcul (`apres_les_cotisations`) : la reduction de cotisations
//! salariales (CSS L241-17, D241-21), la deduction forfaitaire patronale des heures supplementaires (L241-18, L241-18-1,
//! D241-24) et l'exoneration d'impot sur le revenu (CGI 81 quater) qui sort leur montant net de la remuneration nette
//! fiscale. Textes : `logiciel/donnees/permanents-base.json`, `heures_en_plus`, qui les cite.
//!
//! LES HEURES SUPPLEMENTAIRES DE LA SEMAINE d'un salarie dont les heures sont ses lignes et qui n'est pas artiste (un
//! technicien en contrat d'usage : `droit::heures_en_plus::RegleDeLaSemaine`) : ses heures de la
//! semaine civile, au-dela de la duree legale, deja payees par ses lignes d'heures, dont le moteur pose la majoration
//! (`de_la_semaine`), moins celle des journees de grande amplitude de la meme semaine (`amplitude`) ; leur remuneration
//! entiere suit le meme chemin (`apres_les_cotisations`).

use droit::fiche::Lue;

pub use ::calcul::heures_en_plus::{DEDUCTION, REDUCTION};
use ::calcul::entrees::HeuresEnPlus;

use crate::calcul::LigneBrut;
use crate::conges::qui;
use crate::ligne::QuantiteDeLigne;
use crate::amplitude::JourDeTravail;
use crate::saisie::{Carte, RangDansLeMois};
use droit::avis::{textes, Avis, Selon};
use droit::fonde::Fonde;
use droit::mots::Defini;
use droit::{detail, dit};
use droit::heures_en_plus::{CasDeLaSemaine, HeuresDuPartage, PrimesDuTravail, RegleDeLaSemaine, RemunerationHoraire, Reparties};
use droit::contexte::IdSalarie;
use socle::date::Jour;
use std::collections::BTreeMap;
use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Regles};
use droit::contexte::Contexte;
use socle::texte::euros;
use socle::echec::R;
use socle::mois::Mois;
use socle::grandeurs::{courte, Heures, HeuresComplementaires, HeuresSupplementaires, Montant, NonNul, Par, SorteDHeures};
use socle::valeur_de_texte::MajorationDeSalaire;
use socle::texte::virgule;

/// Les rubriques que le moteur compose (`rubriques-base.json`).
pub const HEURE_SUPPLEMENTAIRE: RegleDeRubrique = RegleDeRubrique::du_moteur("heure_supplementaire");
pub const HEURE_COMPLEMENTAIRE: RegleDeRubrique = RegleDeRubrique::du_moteur("heure_complementaire");

/// La majoration des heures supplementaires de la semaine d'un salarie dont les heures sont ses lignes (`de_la_semaine`),
/// et la majoration d'amplitude de la semaine qui s'en deduit (`rubriques-base.json`).
pub const MAJORATION_SUPPLEMENTAIRE: RegleDeRubrique = RegleDeRubrique::du_moteur("majoration_heures_supplementaires");
pub const AMPLITUDE_DEDUITE: CodeDeRubrique = CodeDeRubrique::du_moteur("majoration_amplitude_deduite");

/// Ce que les primes du travail de la semaine ajoutent a l'heure supplementaire elle-meme (`de_la_semaine`).
pub const PRIMES_DES_HEURES: CodeDeRubrique = CodeDeRubrique::du_moteur("primes_des_heures_supplementaires");

/// LES HEURES SUPPLEMENTAIRES SE DECOMPTENT-ELLES PAR SEMAINE pour la compagnie : quand sa convention ne fixe pas leurs
/// paliers, la loi les decompte par semaine (C. trav. L3121-29 et L3121-36), et celles qui passent la huitieme d'une
/// semaine se disent a part (`carte::FaitQuiOuvre::HeuresDecompteesParSemaine`).
pub fn decomptees_par_semaine(ctx: &Contexte) -> R<bool> {
    Ok(!droit::heures_en_plus::paliers_conventionnels(ctx.entreprise.idcc.dite())?)
}

/// LES LIGNES DES HEURES EN PLUS DU MOIS de la saisie `e` d'un contrat paye au mois, aux termes `termes` de ses periodes,
/// a temps `partiel` ou non : une ligne par majoration, au taux horaire du mois majore : le salaire mensuel sur ses heures
/// par mois, et les primes du mois qui paient le travail sur les heures du contrat dans le mois (`primes_du_travail`).
///
/// UN MOIS QUE LE CONTRAT COUPE en a de deux sortes (`termes`, ses periodes) : celles d'avant le changement
/// (`Carte::heures_en_plus_avant`, supplementaires ou complementaires selon le contrat d'alors), et celles d'apres, dans
/// les cases de tout mois. Chacune se paie au taux horaire de sa periode, et cotise avec elle. La carte qui dit des
/// heures sans dire lesquelles sont d'avant refuse en nommant la case (zero s'y ecrit) ; un contrat qui change deux fois
/// dans le mois ne dit pas entre lesquels ses heures d'avant tombent : refus.
pub(crate) fn lignes(
    ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, au: &droit::natures::AuMois, e: &Carte, mois: Mois,
    termes: &[crate::periodes::TermesDUnePeriode], partiel: &dyn Fn(&crate::periodes::TermesDUnePeriode) -> bool,
) -> R<(Vec<(socle::date::Periode, crate::LignePaie)>, Vec<Avis>)> {
    let faites = HeuresFaites {
        sup: crate::conges::heures_dites(ctx, e, &e.heures_supplementaires, "Heures supplémentaires")?,
        a_50: crate::conges::heures_dites(ctx, e, &e.heures_supplementaires_a_50, "Heures supplémentaires à 50 %")?,
        comp: crate::conges::heures_dites(ctx, e, &e.heures_complementaires, "Heures complémentaires")?,
    };
    let Some((dernier, d_avant)) = termes.split_last() else { return Ok((Vec::new(), Vec::new())) };
    let primes = primes_du_travail(ctx, e, mois, termes)?;
    // La part des heures du contrat que la periode porte : tout le mois, quand rien ne le coupe.
    let jours: socle::grandeurs::Jours = termes.iter().map(|t| t.part.jours).sum();
    let du_contrat = |t: &crate::periodes::TermesDUnePeriode| match d_avant.is_empty() || jours.est_nul() {
        true => t.quotite,
        false => t.quotite.prorata(t.part.jours, jours),
    };
    let mut out = Vec::new();
    let mut avis = Vec::new();
    let mut deja_ce_mois = HeuresSupplementaires::ZERO;
    if d_avant.is_empty() && e.heures_en_plus_avant.iter().chain(&e.heures_en_plus_avant_a_50).any(|h| !h.est_nul()) {
        return Err(crate::a_finir(format!(
            "{} : sa carte dit des heures en plus d'avant un changement de contrat, et il ne change pas ce mois-ci. Videz la case « Heures en plus d'avant le changement », et dites-les dans la case du mois.",
            qui(ctx, e)
        )));
    }
    if let Some(avant) = d_avant.last() {
        let en_plus = crate::conges::heures_dites(ctx, e, &e.heures_en_plus_avant, "Heures en plus d'avant le changement")?;
        let a_50 = crate::conges::heures_dites(ctx, e, &e.heures_en_plus_avant_a_50, "Heures en plus d'avant le changement, à 50 %")?;
        if e.heures_en_plus_avant.is_none() && !(faites.rien() && a_50.est_nul()) {
            return Err(crate::a_finir(format!(
                "{} : son contrat change le {}. Dites ses heures faites avant ce jour dans la case « Heures en plus d'avant le changement » (0 s'il n'y en a pas) ; les autres cases sont pour celles d'après.",
                qui(ctx, e),
                dernier.periode.debut().jj_mm_aaaa()
            )));
        }
        if !en_plus.est_nul() && d_avant.len() > 1 {
            return Err(socle::refus!(
                "{} : son contrat change plus d'une fois ce mois-ci, et ses heures en plus d'avant le {} ne disent pas sous lequel. Rien n'est calculé.",
                qui(ctx, e),
                dernier.periode.debut().jj_mm_aaaa()
            ));
        }
        let a_50 = HeuresSupplementaires::d_un_temps_plein(a_50);
        let siennes = match partiel(avant) {
            true => HeuresFaites { sup: HeuresSupplementaires::ZERO, a_50, comp: HeuresComplementaires::d_un_temps_partiel(en_plus) },
            false => HeuresFaites { sup: HeuresSupplementaires::d_un_temps_plein(en_plus), a_50, comp: HeuresComplementaires::ZERO },
        };
        let (l, a) = d_une_periode(ctx, compagnie, au, e, mois, &siennes, avant, &primes, du_contrat(avant), partiel(avant), deja_ce_mois)?;
        out.extend(l.into_iter().map(|l| (avant.periode, l)));
        avis.extend(a);
        deja_ce_mois += siennes.sup;
    }
    let (l, a) = d_une_periode(ctx, compagnie, au, e, mois, &faites, dernier, &primes, du_contrat(dernier), partiel(dernier), deja_ce_mois)?;
    out.extend(l.into_iter().map(|l| (dernier.periode, l)));
    avis.extend(a);
    Ok((out, avis))
}

/// Les heures en plus qu'une carte dit d'une periode : les supplementaires, celles d'entre elles a 50 %, les
/// complementaires.
struct HeuresFaites {
    sup: HeuresSupplementaires,
    a_50: HeuresSupplementaires,
    comp: HeuresComplementaires,
}

impl HeuresFaites {
    fn rien(&self) -> bool {
        self.sup.est_nul() && self.a_50.est_nul() && self.comp.est_nul()
    }
}

/// CE QUE LE TRAVAIL DU MOIS PAIE EN PLUS DU SALAIRE, qui entre dans le taux horaire des heures en plus : `primes`, sur
/// `heures`, celles du contrat dans le mois, que le contrat change (`coupe`) ou non.
struct PrimesDuMois {
    primes: PrimesDuTravail,
    heures: Heures,
    coupe: bool,
}

impl PrimesDuMois {
    /// Les heures sur lesquelles elles se partagent.
    fn sur(&self) -> HeuresDuPartage {
        match self.coupe {
            true => HeuresDuPartage::DUnMoisCoupe(self.heures),
            false => HeuresDuPartage::DuMois(self.heures),
        }
    }
}

/// Les primes du travail de la carte `e` (`PrimesDuMois`) : ses lignes (`ligne::primes_du_travail`), et les primes qu'elle ecrivait avant d'en avoir,
/// d'une rubrique qui entre dans le taux horaire (`droit::heures_en_plus::PrimesDuTravail`). Un mois que le contrat
/// coupe, commence ou finit n'a que les heures de ses periodes (`TermesDUnePeriode::part`), et une carte ne dit pas de
/// laquelle est une prime : elle se partage sur toutes (`droit::en_attente::PrimeSansJour`).
fn primes_du_travail(ctx: &Contexte, e: &Carte, mois: Mois, termes: &[crate::periodes::TermesDUnePeriode]) -> R<PrimesDuMois> {
    let catalogues = ctx.lu.catalogues()?;
    let fin = mois.dernier_jour();
    let mut rubriques = Vec::with_capacity(e.lignes().len());
    for l in e.lignes() {
        rubriques.push(catalogues.rubrique(l.rubrique(), &fin)?);
    }
    let mut primes = crate::ligne::primes_du_travail(&e.lignes().iter().zip(&rubriques).collect::<Vec<_>>())?;
    for p in e.primes.iter().flatten() {
        // Une prime sans rubrique refuse la paie avant d'arriver ici (`conges::lignes_du_mois`).
        if let Some(code) = &p.rubrique {
            primes.ajouter(&catalogues.rubrique(code, &fin)?, || p.montant)?;
        }
    }
    Ok(PrimesDuMois { primes, coupe: termes.len() > 1, heures: termes.iter().map(|t| t.part.fraction * t.quotite.par_mois()).sum() })
}

/// Les lignes des heures en plus `faites` d'une periode, aux termes `t` de son contrat et avec les `primes` du travail du
/// mois, a temps `partiel` ou non :
/// `du_contrat`, les heures de son contrat sur la periode (les paliers des complementaires s'y comptent) ; `deja_ce_mois`,
/// les supplementaires des periodes d'avant dans le mois.
#[allow(clippy::too_many_arguments)]
fn d_une_periode(
    ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, au: &droit::natures::AuMois, e: &Carte, mois: Mois, faites: &HeuresFaites,
    t: &crate::periodes::TermesDUnePeriode, primes: &PrimesDuMois, du_contrat: Heures, partiel: bool, deja_ce_mois: HeuresSupplementaires,
) -> R<(Vec<crate::LignePaie>, Vec<Avis>)> {
    if faites.rien() {
        return Ok((Vec::new(), Vec::new()));
    }
    // LES HEURES AU-DELA DU CONTRAT SONT CE QUE LA LOI EN FAIT, quelle que soit la case ou elles se disent : complementaires a
    // temps partiel, supplementaires a temps plein. La paie les range, et le dit. Celles a 50 % sont deja dans les
    // supplementaires (`HeuresFaites`).
    let en_tout = faites.sup.en_heures() + faites.comp.en_heures();
    let mut ailleurs = None;
    let (sup, a_50, comp) = match partiel {
        true if !(faites.sup.est_nul() && faites.a_50.est_nul()) => {
            ailleurs = Some(Avis::avertir(dit!("À temps partiel, ses heures au-delà du contrat sont payées en heures complémentaires."), &textes()?.heures_a_temps_partiel));
            (HeuresSupplementaires::ZERO, HeuresSupplementaires::ZERO, HeuresComplementaires::d_un_temps_partiel(en_tout))
        }
        false if !faites.comp.est_nul() => {
            ailleurs = Some(Avis::avertir(dit!("À temps plein, ses heures au-delà de la durée légale sont payées en heures supplémentaires."), HeuresSupplementaires::definition()?));
            (HeuresSupplementaires::d_un_temps_plein(en_tout), faites.a_50, HeuresComplementaires::ZERO)
        }
        _ => (faites.sup, faites.a_50, faites.comp),
    };
    let (salaire, quotite) = (t.salaire, t.quotite);
    let Some(horaire) = droit::heures_en_plus::remuneration_horaire(salaire, Par::pose(quotite), &primes.primes, primes.sur())? else {
        return Err(socle::refus!("{} : ses heures par mois sont nulles ; le taux horaire de ses heures en plus ne se calcule pas.", qui(ctx, e)));
    };
    let idcc = ctx.entreprise.idcc.dite();
    let paye = if partiel {
        lignes_payees(&HEURE_COMPLEMENTAIRE, droit::heures_en_plus::complementaires(idcc, comp, du_contrat)?, &horaire)?
    } else {
        let salarie = crate::conges::salarie_de(e)?;
        let deja = if droit::heures_en_plus::paliers_conventionnels(idcc)? || droit::clauses::releve(idcc)?.is_some_and(|c| c.heures_supplementaires.is_some()) {
            let debut = ctx.entreprise.permanent.ouvrir(au).debut_annee_heures_supplementaires.dite().map(|d| d.mois());
            supplementaires_de_l_annee(ctx, compagnie, &salarie, debut, mois)?
        } else {
            HeuresSupplementaires::ZERO
        };
        lignes_payees(&HEURE_SUPPLEMENTAIRE, droit::heures_en_plus::supplementaires(idcc, sup, a_50, deja + deja_ce_mois)?, &horaire)?
    };
    let quoi = if partiel { "complémentaires" } else { "supplémentaires" };
    let avec_les_primes = match primes.primes.montant().est_nul() || primes.heures.est_nul() {
        true => detail!(""),
        false => detail!(", et {} de primes liées au travail sur les {} h du mois", euros(primes.primes.montant()), virgule(primes.heures.a_deux_decimales())),
    };
    let mut avis = Vec::new();
    if let Some(selon) = paye.selon {
        avis.push(
            Avis::info(dit!("Heures {} : {}.", quoi, paye.dites.join(", ")), selon)
                .en_detail(detail!("Une heure vaut {} : le salaire mensuel sur ses {} h{}.", euros(horaire.valeur().prix()), virgule(quotite.a_deux_decimales()), avec_les_primes)),
        );
    }
    avis.extend(paye.avis);
    avis.extend(ailleurs);
    Ok((paye.lignes, avis))
}

/// CE QUE PAIENT DES HEURES EN PLUS : leurs lignes, comment elles se disent (« 2 h majorées de 25 % »), et tous les textes
/// qui les ont faites (`droit::heures_en_plus::payees`) ; `None` : aucune heure. Et ce que leur nombre fait dire (`avis`).
struct LignesPayees {
    lignes: Vec<crate::LignePaie>,
    dites: Vec<String>,
    selon: Option<Selon>,
    avis: Vec<Avis>,
}

/// Les lignes des heures `reparties` en paliers, de la rubrique `rubrique`, au prix de la remuneration `horaire`.
fn lignes_payees<H: SorteDHeures + Defini>(rubrique: &RegleDeRubrique, reparties: Reparties<H>, horaire: &Fonde<RemunerationHoraire>) -> R<LignesPayees> {
    let mut out = LignesPayees { lignes: Vec::new(), dites: Vec::new(), selon: None, avis: reparties.avis };
    for p in &reparties.paliers {
        let payees = droit::heures_en_plus::payees(p, horaire)?;
        let majorees = crate::calcul::majorees_de(p.taux());
        let heures = p.heures.en_heures();
        out.dites.push(format!("{} h {}", virgule(heures), majorees));
        out.lignes.push(crate::LignePaie::Composee(crate::ligne::Composee {
            rubrique: rubrique.code().clone(),
            paiement: crate::ligne::PaiementDeLigne::Heures(courte(heures), courte(payees.valeur().prix.d_une_heure())),
            heures: None,
            precision: Some(majorees),
            libelle: None,
            dates: Vec::new(),
        }));
        out.selon = Some(match out.selon {
            Some(s) => s.joint(payees.selon()),
            None => payees.selon().clone(),
        });
    }
    Ok(out)
}

/// LA REGLE DES HEURES SUPPLEMENTAIRES DE LA SEMAINE QUI VISE LA CARTE `carte` (`droit::heures_en_plus::RegleDeLaSemaine`),
/// d'un salarie qu'elle dit technicien ou administratif, comme la majoration d'amplitude (`amplitude::regle`). Une carte
/// payee au mois a les siennes (`lignes`). `None` : aucune.
fn regle_de_la_semaine(ctx: &Contexte, carte: &Carte) -> R<Option<RegleDeLaSemaine>> {
    let (mensuelle, statut, metier) = crate::proposees::lu_sur_la_carte(ctx, carte)?;
    if mensuelle == Some(true) {
        return Ok(None);
    }
    RegleDeLaSemaine::visant(ctx.entreprise.idcc.dite(), ctx.entreprise.annexe_convention.dite().copied(), statut, metier.as_ref().map(|m| &m.code))
}

/// LES HEURES SUPPLEMENTAIRES DE LA SEMAINE D'UNE CARTE (`de_la_semaine`) : la duree legale au-dela de laquelle elles se
/// comptent (que la route dit sous chaque ligne), et les lignes de leur majoration, chacune avec le rang (dans les lignes
/// de la carte) de la premiere ligne qui porte son taux, sous laquelle elle se pose.
///
/// Heures supplémentaires de la semaine d'une carte, telles que le moteur les pose : la durée légale, et les
/// lignes de leur majoration et de l'amplitude déduite, chacune sous la ligne d'heures qui porte son taux ; chaque
/// heure a son rang dans la semaine du salarié, par son jour, puis par l'engagement (le premier commencé, puis l'ordre
/// de l'écran), lu dans la saisie des autres cartes valides, jamais en calculant leur paie ; la majoration d'amplitude
/// de toute la semaine se déduit, paie après paie dans l'ordre de leur première heure, chacune au plus sa majoration
/// d'heures supplémentaires.
pub struct DeLaSemaine {
    pub seuil: Heures,
    pub lignes: Vec<LigneDeLaSemaine>,
    /// Tous les textes qui les ont faites ; aucun sans ligne.
    pub selon: Option<Selon>,
}

/// Une ligne que les heures supplementaires de la semaine posent sous la ligne de rang `sous`.
///
/// Ligne des heures supplémentaires de la semaine : le rang de la ligne d'heures sous laquelle elle se pose, ce qu'elle
/// paie, et la ligne de paie.
pub struct LigneDeLaSemaine {
    pub sous: usize,
    pub quoi: CeQuAjouteLaSemaine,
    pub ligne: crate::LignePaie,
}

/// CE QU'UNE LIGNE DES HEURES SUPPLEMENTAIRES DE LA SEMAINE PAIE : leur majoration, d'un palier ; la part des primes du
/// travail dans leur prix ; la majoration d'amplitude qui s'en deduit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CeQuAjouteLaSemaine {
    Majoration(Taux),
    Primes,
    AmplitudeDeduite,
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
///   commence d'abord, puis l'ordre de l'ecran du mois. Les textes ne le disent pas
///   (`droit::en_attente::EngagementsDuMemeJour`) ; le rang ne depend jamais de l'ordre de validation.
///   Chaque paie ne prend que les heures supplementaires de ses propres heures, au rang qu'elles ont : deux paies de la
///   semaine n'en prennent jamais deux fois la meme.
/// - LEUR MAJORATION : chaque heure de rang au-dela de la duree legale prend celle de son palier
///   (`RegleDeLaSemaine::majorees`), au taux du jour ou elle est faite, la moyenne de ses heures quand ses lignes en ont
///   plusieurs (`amplitude::JourDeTravail::taux_moyen`) : une ligne `MAJORATION_SUPPLEMENTAIRE` par taux et par palier.
///   Le taux du jour plutot que celui de la semaine : `droit::en_attente::HeureDeLaSemaine`.
/// - QUAND LES PALIERS COMPTENT L'ANNEE (1285, VI.12 : les 80 premieres heures, puis les suivantes), le rang d'une heure
///   supplementaire suit celles des mois d'avant (`supplementaires_de_l_annee`), puis celles du mois, dans le meme ordre.
/// - LA MAJORATION D'AMPLITUDE DE LA SEMAINE S'EN DEDUIT quand l'annexe le dit, dans sa limite (annexe IV, art. 3.3.1 : « ces majorations
///   seront déduites des éventuelles majorations pour heures supplémentaires hebdomadaires » ; note [1] de l'avenant du
///   21/07/2025) : les majorations d'amplitude de toute la semaine du salarie, celles des jours de la carte et celles
///   des autres cartes (jours coches ou au-dela du seuil, lus dans leur saisie), se deduisent des majorations des heures
///   supplementaires de la semaine. Les paies de la semaine les deduisent l'une apres l'autre, dans l'ordre de leurs
///   heures (le rang de leur premiere heure) : chacune au plus la majoration de ses propres heures supplementaires, moins
///   ce qu'une paie d'avant a deja deduit (`majorees`). La semaine paie ainsi la plus grande des deux majorations, jamais
///   les deux. Une ligne `AMPLITUDE_DEDUITE`, sous la premiere ligne des heures supplementaires.
/// - LES PRIMES DU TRAVAIL ENTRENT DANS LEUR PRIX (`ligne::primes_du_travail` ; BOSS, heures supplementaires, § 310) : celles
///   de la semaine sur ses heures legales, « sans tenir compte des heures supplémentaires ». L'heure supplementaire vaut son
///   taux et cette part, majores : la ligne de majoration les prend tous deux, et une ligne `PRIMES_DES_HEURES` paie la
///   part elle-meme, que la ligne d'heures ne paie pas. Une carte ne dit pas toujours le jour d'une prime : elle
///   (`droit::en_attente::PrimeSansJour`) se partage sur les heures legales de la carte (celles de chaque semaine jusqu'a la duree legale), et la semaine en
///   prend la part des siennes.
///
/// `validation` : celle sous laquelle la carte se calcule (`etats::EnValidation`) ; son engagement compte valide dans les
/// autres mois (`etats::cartes_validees`).
pub fn de_la_semaine(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cartes: &[Carte], rang: RangDansLeMois, lignes: &[(&crate::LignePaie, &droit::catalogue::Rubrique)], mois: Mois) -> R<Option<DeLaSemaine>> {
    let carte = rang.dans(cartes).ok_or_else(|| socle::refus!(socle::du_logiciel!("La carte {} n'est pas dans son mois."), rang))?;
    let Some(s) = regle_de_la_semaine(ctx, carte)? else { return Ok(None) };
    let Some(salarie) = carte.salarie.as_ref() else { return Ok(None) };
    let siens = crate::amplitude::par_jour(lignes)?;
    if siens.is_empty() {
        return Ok(Some(DeLaSemaine { seuil: s.seuil, lignes: Vec::new(), selon: None }));
    }
    let sienne = PaieDeLaSemaine { debut: carte.debut, mois, rang };
    let a = if s.amplitude_deduite.is_some() { crate::amplitude::regle(ctx, carte)? } else { None };
    let siennes = crate::ligne::primes_du_travail(lignes)?;
    let mut apports = apports_des_jours(&s, sienne, &siens, a.as_ref(), siennes.montant())?;
    let mut lundis: std::collections::BTreeSet<Jour> = apports.iter().map(|x| x.lundi).collect();
    // Les paliers de l'annee rangent une heure apres toutes celles du mois : ses semaines d'avant comptent aussi.
    if let Some(dernier) = lundis.last().copied().filter(|_| s.par_annee()) {
        for d in socle::date::Periode::du_mois(mois).jours() {
            let lundi = socle::date::Periode::semaine_civile(d)?.debut();
            if lundi < dernier {
                lundis.insert(lundi);
            }
        }
    }
    for x in des_autres(ctx, compagnie, cartes, rang, salarie, mois, &lundis, &s)? {
        if lundis.contains(&x.lundi) {
            apports.push(x);
        }
    }
    let (lignes, selon) = majorees(&s, sienne, &apports, &|| supplementaires_de_l_annee(ctx, compagnie, salarie, None, mois))?;
    let selon = selon.map(|t| match siennes.selon() {
        Some(p) => t.joint(p),
        None => t,
    });
    Ok(Some(DeLaSemaine { seuil: s.seuil, lignes, selon }))
}

/// LES HEURES SUPPLEMENTAIRES DU SALARIE `salarie` DEJA PAYEES DANS L'ANNEE, avant `mois` : l'annee civile, ou celle qui
/// commence en `debut`, qu'un accord fixe et que la compagnie dit dans une case de ses permanents. Les paliers annuels
/// d'une convention et son contingent les comptent.
fn supplementaires_de_l_annee(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, salarie: &IdSalarie, debut: Option<socle::mois::MoisDeLAnnee>, mois: Mois) -> R<Heures> {
    let avant = crate::variables::mois_de_l_annee_des_heures(mois, debut)?;
    crate::conges::heures_supplementaires_des_mois_anterieurs(ctx, &crate::variables::panier_des_mois(ctx, compagnie, salarie, avant.clone()), &avant, mois)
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
/// (`amplitude::JourDeTravail`), la majoration d'amplitude qu'il paie, et sa part des primes du travail de la paie.
struct Apport {
    paie: PaieDeLaSemaine,
    lundi: Jour,
    jour: Jour,
    travail: JourDeTravail,
    amplitude: Montant,
    primes: Montant,
}

/// Les apports des jours `jours` de la paie `paie`, sous la majoration d'amplitude `a` qui la vise (`None` : aucune, ou
/// elle ne se deduit pas), et avec ses `primes` du travail, partagees sur celles de ses heures que la semaine compte dans la
/// duree legale (`regle`). Un jour sans majoration d'amplitude n'en paie aucune ; un jour dont aucune ligne ne dit son
/// taux n'en paie pas encore (sa ligne le demande, et sa paie ne se calcule pas sans lui).
fn apports_des_jours(regle: &RegleDeLaSemaine, paie: PaieDeLaSemaine, jours: &BTreeMap<Jour, JourDeTravail>, a: Option<&droit::clauses::AmplitudeJournaliere>, primes: Montant) -> R<Vec<Apport>> {
    use crate::ligne::PaiementDeLigne;
    let droit::en_attente::PartageDUnePrime::SurToutesLesHeures = droit::regles::regles()?.en_attente.prime_sans_jour.partage.choix();
    let mut out = Vec::with_capacity(jours.len());
    // Le lundi de chaque jour, et ses heures dans la duree legale, apres celles des jours d'avant de sa semaine.
    let mut legales: Vec<(Jour, Heures)> = Vec::with_capacity(jours.len());
    let mut faites = Heures::ZERO;
    for (d, j) in jours {
        let lundi = socle::date::Periode::semaine_civile(*d)?.debut();
        if legales.last().is_none_or(|(l, _)| *l != lundi) {
            faites = Heures::ZERO;
        }
        legales.push((lundi, j.heures - regle.au_dela(faites, j.heures).en_heures()));
        faites += j.heures;
    }
    let en_tout: Heures = legales.iter().map(|(_, h)| *h).sum();
    for ((d, j), (lundi, h)) in jours.iter().zip(legales) {
        let amplitude = match (a, j.taux) {
            // Un jour sans heure au-dela du seuil n'a pas de majoration d'amplitude.
            (Some(a), Some((t, _))) => match j.majorees(a)? {
                Some(h) => PaiementDeLigne::HeuresMajorees(h, t, a.majoration.en_coefficient()).montant(),
                None => Montant::ZERO,
            },
            _ => Montant::ZERO,
        };
        // Des jours sans aucune heure n'ont pas d'heure supplementaire que les primes rencheriraient.
        let primes = if en_tout.est_nul() { Montant::ZERO } else { primes.prorata(h, en_tout) };
        out.push(Apport { paie, lundi, jour: *d, travail: *j, amplitude, primes });
    }
    Ok(out)
}

/// LES APPORTS DES AUTRES ENGAGEMENTS VALIDES du salarie `salarie` aux semaines de lundis `lundis`, a cote de la carte
/// de rang `rang` parmi `cartes` (de `mois`). Ils se lisent dans ce que chaque autre carte a SAISI, ses lignes d'heures
/// jour par jour, au tarif que son calcul leur donne (`lignes_au_tarif`), sans calculer aucune paie : les autres cartes
/// de son mois dans `cartes` (le calcul du mois les tient, et l'empreinte de sa paie note leur saisie), et celles des
/// autres mois que ces semaines touchent (`etats::cartes_validees`, qui note la lecture). Quand la majoration
/// d'amplitude de la semaine se deduit (`regle`), chaque carte apporte la sienne (`amplitude::regle`). Ce qui n'est pas valide
/// n'est pas compte.
fn des_autres(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cartes: &[Carte], rang: RangDansLeMois, salarie: &IdSalarie, mois: Mois, lundis: &std::collections::BTreeSet<Jour>, regle: &RegleDeLaSemaine) -> R<Vec<Apport>> {
    let mut out = Vec::new();
    for (i, c) in RangDansLeMois::de_chacun(cartes) {
        if i == rang || c.valide.is_none() || c.salarie.as_ref() != Some(salarie) {
            continue;
        }
        out.extend(apports_saisis(ctx, c, PaieDeLaSemaine { debut: c.debut, mois, rang: i }, regle)?);
    }
    let mut les_mois = std::collections::BTreeSet::new();
    for l in lundis {
        les_mois.extend(socle::date::Periode::semaine_civile(*l)?.mois());
    }
    les_mois.remove(&mois);
    for m in les_mois {
        for (i, c) in RangDansLeMois::de_chacun(compagnie.cartes_validees(m, salarie)?) {
            out.extend(apports_saisis(ctx, &c, PaieDeLaSemaine { debut: c.debut, mois: m, rang: i }, regle)?);
        }
    }
    Ok(out)
}

/// Les apports de la carte `c`, celle de la paie `paie`, de ses lignes telles qu'elle les saisit, au tarif que son calcul
/// leur donne (`lignes_au_tarif`), chacune a sa rubrique du jour ou elle l'ecrit (`amplitude::par_jour`).
fn apports_saisis(ctx: &Contexte, c: &Carte, paie: PaieDeLaSemaine, regle: &RegleDeLaSemaine) -> R<Vec<Apport>> {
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
    let a = if regle.amplitude_deduite { crate::amplitude::regle(ctx, c)? } else { None };
    apports_des_jours(regle, paie, &crate::amplitude::par_jour(&avec)?, a.as_ref(), crate::ligne::primes_du_travail(&avec)?.montant())
}

/// LES LIGNES DES HEURES SUPPLEMENTAIRES DE LA PAIE `sienne` sous la regle `regle`, des apports `apports` de ses semaines
/// (les siens et ceux des autres paies du salarie, `de_la_semaine`) : chaque semaine, les heures prennent rang par leur
/// jour puis par leur paie ; chaque paie a la majoration de ses heures de rang au-dela de la duree legale ; puis les
/// paies, dans l'ordre de leur premiere heure, deduisent la majoration d'amplitude de la semaine, chacune au plus la
/// sienne, moins ce que les precedentes ont deduit. Dans l'ordre de leur rang. `deja` : celles de l'annee avant le mois,
/// lues seulement si les paliers comptent l'annee et que la paie en a.
fn majorees(regle: &RegleDeLaSemaine, sienne: PaieDeLaSemaine, apports: &[Apport], deja: &dyn Fn() -> R<Heures>) -> R<Vec<LigneDeLaSemaine>> {
    use crate::ligne::PaiementDeLigne;
    let mut semaines: BTreeMap<Jour, Vec<&Apport>> = BTreeMap::new();
    for x in apports {
        semaines.entry(x.lundi).or_default().push(x);
    }
    // Par taux (celui des lignes, la part des primes) et par majoration : leurs heures, et le rang de la ligne la plus
    // chere de leur premier jour.
    let mut par_palier: Vec<((Par<Montant, Heures>, Par<Montant, Heures>), Fonde<MajorationDeSalaire>, HeuresSupplementaires, usize)> = Vec::new();
    let mut deduite = Montant::ZERO;
    let mut cas = CasDeLaSemaine::default();
    let mut avant_le_mois: Option<HeuresSupplementaires> = None;
    let mut du_mois = HeuresSupplementaires::ZERO;
    for jours in semaines.values_mut() {
        jours.sort_by_key(|x| (x.jour, x.paie));
        cas.plusieurs_taux |= jours.iter().filter_map(|x| x.travail.taux_moyen()).collect::<std::collections::BTreeSet<_>>().len() > 1;
        cas.meme_jour |= jours.windows(2).any(|d| d[0].jour == d[1].jour && d[0].paie != d[1].paie);
        let mut faites = Heures::ZERO;
        let mut amplitude = Montant::ZERO;
        let primes: Montant = jours.iter().map(|x| x.primes).sum();
        let des_primes = NonNul::de(regle.seuil).map(|h| primes.par(h)).ok_or_else(|| socle::echec::livree(&droit::mots::MOTS, "duree_legale"))?.a_quatre_decimales();
        // Les paies dans l'ordre de leur premiere heure, et la majoration des heures supplementaires de chacune.
        let mut paies: Vec<(PaieDeLaSemaine, Montant)> = Vec::new();
        for x in jours.iter() {
            let au_dela = regle.au_dela(faites, x.travail.heures);
            // Le rang dans l'annee ne sert qu'aux heures supplementaires de cette paie.
            let deja = if regle.par_annee() && x.paie == sienne && au_dela > HeuresSupplementaires::ZERO {
                let avant = match avant_le_mois {
                    Some(h) => h,
                    None => deja()?,
                };
                avant_le_mois = Some(avant);
                avant + du_mois
            } else {
                HeuresSupplementaires::ZERO
            };
            let paliers = regle.majorees(faites, x.travail.heures, deja)?;
            if x.paie.mois == sienne.mois {
                du_mois += au_dela;
            }
            faites += x.travail.heures;
            amplitude += x.amplitude;
            if !paies.iter().any(|(p, _)| *p == x.paie) {
                paies.push((x.paie, Montant::ZERO));
            }
            // Un jour dont aucune ligne ne dit encore son taux : ses heures comptent, sa ligne demande son taux.
            let (Some((_, k)), Some(t)) = (x.travail.taux, x.travail.taux_moyen()) else { continue };
            let t = (t, des_primes);
            for p in paliers {
                // L'amplitude, une part du taux des lignes, se deduit de la majoration de ce taux.
                let m = PaiementDeLigne::HeuresMajorees(p.heures.en_heures(), t.0, p.taux().en_coefficient()).montant();
                if let Some(s) = paies.iter_mut().find(|(q, _)| *q == x.paie) {
                    s.1 += m;
                }
                if x.paie != sienne {
                    continue;
                }
                match par_palier.iter_mut().find(|(tx, m, _, _)| *tx == t && m.valeur() == p.majoration.valeur()) {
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
    let mut out: Vec<LigneDeLaSemaine> = par_palier
        .iter()
        .map(|(t, m, h, k)| {
            LigneDeLaSemaine {
                sous: *k,
                quoi: CeQuAjouteLaSemaine::Majoration(m.valeur().taux()),
                ligne: crate::LignePaie::Composee(crate::ligne::Composee {
                    rubrique: MAJORATION_SUPPLEMENTAIRE.code().clone(),
                    paiement: PaiementDeLigne::HeuresMajorees(courte(h.en_heures()), courte(t.0 + t.1), m.valeur().taux().en_coefficient()),
                    heures: None,
                    precision: Some(crate::calcul::majorees_de(m.valeur().taux())),
                    libelle: None,
                    dates: Vec::new(),
                }),
            }
        })
        .collect();
    // La part des primes, une ligne par part, sous la premiere ligne des heures supplementaires qui la prend.
    let mut des_primes: Vec<(Par<Montant, Heures>, HeuresSupplementaires, usize)> = Vec::new();
    for ((_, part), _, h, k) in par_palier.iter().filter(|x| !x.0 .1.est_nul()) {
        match des_primes.iter_mut().find(|x| x.0 == *part) {
            Some(x) => {
                x.1 += *h;
                x.2 = x.2.min(*k);
            }
            None => des_primes.push((*part, *h, *k)),
        }
    }
    out.extend(des_primes.into_iter().map(|(part, h, sous)| LigneDeLaSemaine {
        sous,
        quoi: CeQuAjouteLaSemaine::Primes,
        ligne: crate::LignePaie::composee(PRIMES_DES_HEURES, PaiementDeLigne::Heures(courte(h.en_heures()), courte(part))),
    }));
    cas.primes = par_palier.iter().any(|x| !x.0 .1.est_nul());
    let mut selon: Option<Selon> = None;
    for (_, m, _, _) in &par_palier {
        let textes = droit::heures_en_plus::textes_de_la_semaine(m, &cas)?;
        selon = Some(match selon {
            Some(s) => s.joint(textes),
            None => textes,
        });
    }
    let deduite = deduite.au_centime();
    if let Some(k) = par_palier.iter().map(|x| x.3).min().filter(|_| deduite > Montant::ZERO) {
        out.push(LigneDeLaSemaine {
            sous: k,
            quoi: CeQuAjouteLaSemaine::AmplitudeDeduite,
            ligne: crate::LignePaie::composee(AMPLITUDE_DEDUITE, PaiementDeLigne::une_fois(droit::catalogue::Unite::Forfait, deduite)),
        });
        selon = match (selon, &regle.amplitude_deduite) {
            (Some(s), Some(t)) => Some(s.joint(t)),
            (s, _) => s,
        };
    }
    out.sort_by_key(|l| l.sous);
    Ok((out, selon))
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
pub(crate) fn supplementaires_payees(lb: &[LigneBrut], regles: &Regles) -> R<HeuresSupplementaires> {
    let de = |r: &RegleDeRubrique| payees(r, regles, lb.iter().map(|l| (&l.code, l.paiement.quantite())));
    Ok(HeuresSupplementaires::d_une_ligne(de(&HEURE_SUPPLEMENTAIRE)? + de(&MAJORATION_SUPPLEMENTAIRE)?))
}

/// LA REMUNERATION DES HEURES EN PLUS QUE PAIE LA LIGNE `l`, de regle `regle` : son montant ; pour la majoration des heures
/// de la semaine (`MAJORATION_SUPPLEMENTAIRE`), ses heures a leur taux horaire, que les lignes d'heures et celle de leurs
/// primes (`PRIMES_DES_HEURES`) paient deja, plus sa majoration (BOSS § 280 : « La rémunération des heures supplémentaires est égale au nombre de ces heures multiplié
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

/// LES HEURES EN PLUS QUE PAIENT LES LIGNES `lb` d'une paie de `brut`, telles que son calcul les prend
/// (`calcul::heures_en_plus::apres_les_cotisations`) ; `deja` : ce que l'annee a exonere d'impot avant ce mois. `None` :
/// elles n'en paient pas.
pub(crate) fn de_la_paie(ctx: &Contexte, lb: &[LigneBrut], brut: Montant, deja: impl FnOnce() -> R<Montant>) -> R<Option<HeuresEnPlus>> {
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
    let supplementaires = supplementaires_payees(lb, &regles)?.en_heures();
    // Le seuil ne sert qu'a la deduction patronale, des heures supplementaires seules.
    let au_moins_vingt = !supplementaires.est_nul() && ctx.effectif()?.atteint(droit::regles::regles()?.effectifs.deduction_des_heures_supplementaires.effectif, ctx.lue_au.annee())?;
    Ok(Some(HeuresEnPlus { remuneration, heures: supplementaires + complementaires_payees(lb, &regles)?, supplementaires, au_moins_vingt, deja: deja()? }))
}
