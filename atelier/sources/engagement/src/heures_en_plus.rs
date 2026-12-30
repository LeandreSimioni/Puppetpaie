//! LES HEURES EN PLUS D'UN SALARIE PAYE AU MOIS : ses heures supplementaires (temps plein) ou complementaires (temps
//! partiel) du mois, des faits de sa carte (`heures_supplementaires`, `heures_supplementaires_a_50`,
//! `heures_complementaires`), dont le moteur fait les lignes du bulletin (`lignes`, une par majoration :
//! `droit::heures_en_plus`) et ce qui les suit au calcul (`apres_les_cotisations`) : la reduction de cotisations
//! salariales (CSS L241-17, D241-21), la deduction forfaitaire patronale des heures supplementaires (L241-18, L241-18-1,
//! D241-24) et l'exoneration d'impot sur le revenu (CGI 81 quater) qui sort leur montant net de la remuneration nette
//! fiscale. Textes : `logiciel/donnees/permanents-base.json`, `heures_en_plus`, qui les cite.
//!
//! LES HEURES SUPPLEMENTAIRES DE LA SEMAINE d'un salarie dont les heures sont ses lignes (un contrat d'usage, paye a l'heure ou
//! au service : `droit::semaine::RegleDeLaSemaine`) : ses heures de la
//! semaine civile, au-dela de la duree legale, deja payees par ses lignes d'heures, dont le moteur pose la majoration
//! (`de_la_semaine`), moins celle des journees de grande amplitude de la meme semaine (`amplitude`) ; leur remuneration
//! entiere suit le meme chemin (`apres_les_cotisations`).

use droit::fiche::Lue;

pub use ::calcul::heures_en_plus::{DEDUCTION, REDUCTION};
use ::calcul::entrees::HeuresEnPlus;

use crate::calcul::LigneBrut;
use crate::conges::qui;
use crate::ligne::QuantiteDeLigne;
use crate::saisie::{Carte, RangDansLeMois};
use droit::avis::{textes, Avis, Selon};
use droit::fonde::Fonde;
use droit::mots::Defini;
use droit::{detail, dit};
use droit::heures_en_plus::{PrimesDuTravail, RemunerationHoraire, Reparties};
use droit::semaine::{Apport, CeQuiEstDu, Due, RegleDeLaSemaine};
use droit::contexte::IdSalarie;
use socle::date::Jour;
use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Regles};
use droit::contexte::Contexte;
use socle::texte::euros;
use socle::echec::R;
use socle::mois::Mois;
use socle::grandeurs::{courte, Heures, HeuresComplementaires, HeuresSupplementaires, Montant, NombreDeMois, SorteDHeures};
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
    // Les heures ecrites au contrat ou a l'avenant que la periode suit (L3123-29 : « prévues au contrat de travail »).
    let du_contrat = |t: &crate::periodes::TermesDUnePeriode| t.quotite * NombreDeMois::UN;
    let mut out = Vec::new();
    let mut avis = Vec::new();
    let mut deja_ce_mois = HeuresFaites { sup: HeuresSupplementaires::ZERO, a_50: HeuresSupplementaires::ZERO, comp: HeuresComplementaires::ZERO };
    if d_avant.is_empty() && (e.heures_en_plus_avant.is_some_and(|h| !h.est_nul()) || e.heures_en_plus_avant_a_50.is_some_and(|h| !h.est_nul())) {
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
        let (sup, comp) = socle::grandeurs::au_dela_du_contrat(en_plus, partiel(avant));
        let siennes = HeuresFaites { sup, a_50, comp };
        let (l, a) = d_une_periode(ctx, compagnie, au, e, mois, &siennes, avant, &primes, du_contrat(avant), partiel(avant), &deja_ce_mois)?;
        out.extend(l.into_iter().map(|l| (avant.periode, l)));
        avis.extend(a);
        deja_ce_mois = siennes;
    }
    let (l, a) = d_une_periode(ctx, compagnie, au, e, mois, &faites, dernier, &primes, du_contrat(dernier), partiel(dernier), &deja_ce_mois)?;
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
/// `heures`, celles du contrat dans le mois.
struct PrimesDuMois {
    primes: PrimesDuTravail,
    heures: Heures,
}

/// Les primes du travail de la carte `e` (`PrimesDuMois`) : ses lignes (`ligne::primes_du_travail`), et les primes qu'elle ecrivait avant d'en avoir,
/// d'une rubrique qui entre dans le taux horaire (`droit::heures_en_plus::PrimesDuTravail`). Un mois que le contrat
/// coupe, commence ou finit n'a que les heures de ses periodes (`TermesDUnePeriode::part`), et une carte ne dit pas de
/// laquelle est une prime : elle se rapporte a toutes.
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
    Ok(PrimesDuMois { primes, heures: termes.iter().map(|t| t.quotite.au_centieme() * t.part.fraction).sum() })
}

/// Les lignes des heures en plus `faites` d'une periode, aux termes `t` de son contrat et avec les `primes` du travail du
/// mois, a temps `partiel` ou non :
/// `du_contrat`, les heures par mois de son contrat (les paliers des complementaires s'y comptent) ; `deja_ce_mois`,
/// celles des periodes d'avant dans le mois.
#[allow(clippy::too_many_arguments)]
fn d_une_periode(
    ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, au: &droit::natures::AuMois, e: &Carte, mois: Mois, faites: &HeuresFaites,
    t: &crate::periodes::TermesDUnePeriode, primes: &PrimesDuMois, du_contrat: Heures, partiel: bool, deja_ce_mois: &HeuresFaites,
) -> R<(Vec<crate::LignePaie>, Vec<Avis>)> {
    if faites.rien() {
        return Ok((Vec::new(), Vec::new()));
    }
    // LES HEURES AU-DELA DU CONTRAT SONT CE QUE LA LOI EN FAIT, quelle que soit la case ou elles se disent : complementaires a
    // temps partiel, supplementaires a temps plein. La paie les range, et le dit. Celles a 50 % sont deja dans les
    // supplementaires (`HeuresFaites`).
    let en_tout = faites.sup.en_heures() + faites.comp.en_heures();
    let mut ailleurs = None;
    let (toutes_sup, toutes_comp) = socle::grandeurs::au_dela_du_contrat(en_tout, partiel);
    let (sup, a_50, comp) = match partiel {
        true if !(faites.sup.est_nul() && faites.a_50.est_nul()) => {
            ailleurs = Some(Avis::avertir(dit!("À temps partiel, ses heures au-delà du contrat sont payées en heures complémentaires."), &textes()?.heures_a_temps_partiel));
            (toutes_sup, HeuresSupplementaires::ZERO, toutes_comp)
        }
        false if !faites.comp.est_nul() => {
            ailleurs = Some(Avis::avertir(dit!("À temps plein, ses heures au-delà de la durée légale sont payées en heures supplémentaires."), HeuresSupplementaires::definition()?));
            (toutes_sup, faites.a_50, toutes_comp)
        }
        _ => (faites.sup, faites.a_50, faites.comp),
    };
    let (salaire, quotite) = (t.salaire, t.quotite);
    let Some(horaire) = droit::heures_en_plus::remuneration_horaire(salaire, quotite, &primes.primes, primes.heures)? else {
        return Err(socle::refus!("{} : ses heures par mois sont nulles ; le taux horaire de ses heures en plus ne se calcule pas.", qui(ctx, e)));
    };
    let idcc = ctx.entreprise.idcc.dite();
    let paye = if partiel {
        lignes_payees(&HEURE_COMPLEMENTAIRE, droit::heures_en_plus::complementaires(idcc, comp, du_contrat, deja_ce_mois.comp)?, &horaire)?
    } else {
        let salarie = crate::conges::salarie_de(e)?;
        let deja = if droit::heures_en_plus::paliers_conventionnels(idcc)? || droit::clauses::releve(idcc)?.is_some_and(|c| c.heures_supplementaires.is_some()) {
            let debut = ctx.entreprise.permanent.ouvrir(au).debut_annee_heures_supplementaires.dite().map(|d| d.mois());
            supplementaires_de_l_annee(ctx, compagnie, &salarie, debut, mois)?
        } else {
            HeuresSupplementaires::ZERO
        };
        lignes_payees(&HEURE_SUPPLEMENTAIRE, droit::heures_en_plus::supplementaires(idcc, sup, a_50, deja + deja_ce_mois.sup)?, &horaire)?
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
            a_son_taux: None,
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

/// LA REGLE DES HEURES SUPPLEMENTAIRES DE LA SEMAINE QUI VISE LA CARTE `carte` (`droit::semaine::RegleDeLaSemaine`),
/// d'un salarie dont elle dit le statut, comme la majoration d'amplitude (`amplitude::regle`). Une carte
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

/// Une ligne des heures supplementaires de la semaine : ce qui est du, et sous quelle ligne d'heures, et la ligne de paie.
pub struct LigneDeLaSemaine {
    pub due: Due,
    pub ligne: crate::LignePaie,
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
///   commence d'abord, puis l'ordre de l'ecran du mois : ses heures y ont toutes le meme prix ; le rang ne depend jamais de
///   l'ordre de validation.
///   Chaque paie ne prend que les heures supplementaires de ses propres heures, au rang qu'elles ont : deux paies de la
///   semaine n'en prennent jamais deux fois la meme.
/// - LEUR MAJORATION : chaque heure de rang au-dela de la duree legale prend celle de son palier
///   (`RegleDeLaSemaine::majorees`), au prix du jour ou elle est faite : ce que tous ses engagements y paient, sur
///   leurs heures (`droit::manieres::HeureSupplementaire`) ; une ligne `MAJORATION_SUPPLEMENTAIRE` par prix et par palier.
/// - QUAND LES PALIERS COMPTENT L'ANNEE (1285, VI.12 : les 80 premieres heures, puis les suivantes), le rang d'une heure
///   supplementaire suit celles des mois d'avant (`supplementaires_de_l_annee`), puis celles du mois, dans le meme ordre.
/// - LA MAJORATION D'AMPLITUDE DE LA SEMAINE S'EN DEDUIT quand l'annexe le dit, dans sa limite (annexe IV, art. 3.3.1 : « ces majorations
///   seront déduites des éventuelles majorations pour heures supplémentaires hebdomadaires » ; note [1] de l'avenant du
///   21/07/2025) : les majorations d'amplitude de toute la semaine du salarie, celles des jours de la carte et celles
///   des autres cartes (jours coches ou au-dela du seuil, lus dans leur saisie), se deduisent des majorations des heures
///   supplementaires de la semaine. Les paies de la semaine les deduisent l'une apres l'autre, dans l'ordre de leurs
///   heures (le rang de leur premiere heure) : chacune au plus la majoration de ses propres heures supplementaires, moins
///   ce qu'une paie d'avant a deja deduit (`droit::semaine::dues`). La semaine paie ainsi la plus grande des deux majorations, jamais
///   les deux. Une ligne `AMPLITUDE_DEDUITE`, sous la premiere ligne des heures supplementaires.
/// - LES PRIMES DU TRAVAIL ENTRENT DANS LEUR PRIX (`ligne::primes_du_travail` ; BOSS, heures supplementaires, § 310) : celles
///   de la semaine sur ses heures legales, « sans tenir compte des heures supplémentaires ». L'heure supplementaire vaut son
///   taux et cette part, majores : la ligne de majoration les prend tous deux, et une ligne `PRIMES_DES_HEURES` paie la
///   part elle-meme, que la ligne d'heures ne paie pas. Une carte ne dit pas toujours le jour d'une prime : elle
///   se rapporte aux heures legales de la carte (celles de chaque semaine jusqu'a la duree legale), et la semaine en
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
    let siennes = primes_de_la_semaine(lignes)?;
    let mut apports = droit::semaine::apports(&s, sienne, &siens, a.as_ref(), &siennes)?;
    let mut lundis: std::collections::BTreeSet<Jour> = apports.iter().map(Apport::lundi).collect();
    // Les paliers de l'annee rangent une heure apres toutes celles du mois : ses semaines d'avant comptent aussi.
    if let Some(dernier) = lundis.last().copied().filter(|_| s.par_annee()) {
        for d in socle::date::Periode::du_mois(mois).jours() {
            let lundi = droit::mots::semaine_du(d)?.debut();
            if lundi < dernier {
                lundis.insert(lundi);
            }
        }
    }
    for x in des_autres(ctx, compagnie, cartes, rang, salarie, mois, &lundis, &s)? {
        if lundis.contains(&x.lundi()) {
            apports.push(x);
        }
    }
    let dues = droit::semaine::dues(&s, sienne, &siennes, &apports, &|p| p.mois == mois, &|| supplementaires_de_l_annee(ctx, compagnie, salarie, None, mois))?;
    Ok(Some(match dues {
        Some(d) => DeLaSemaine { seuil: s.seuil, lignes: d.valeur().iter().map(ligne_due).collect(), selon: Some(d.selon().clone()) },
        None => DeLaSemaine { seuil: s.seuil, lignes: Vec::new(), selon: None },
    }))
}

/// LES HEURES SUPPLEMENTAIRES DU SALARIE `salarie` DEJA PAYEES DANS L'ANNEE, avant `mois` : l'annee civile, ou celle qui
/// commence en `debut`, qu'un accord fixe et que la compagnie dit dans une case de ses permanents. Les paliers annuels
/// d'une convention et son contingent les comptent.
fn supplementaires_de_l_annee(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, salarie: &IdSalarie, debut: Option<socle::mois::MoisDeLAnnee>, mois: Mois) -> R<HeuresSupplementaires> {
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

/// LES APPORTS DES AUTRES ENGAGEMENTS VALIDES du salarie `salarie` aux semaines de lundis `lundis`, a cote de la carte
/// de rang `rang` parmi `cartes` (de `mois`). Ils se lisent dans ce que chaque autre carte a SAISI, ses lignes d'heures
/// jour par jour, au tarif que son calcul leur donne (`lignes_au_tarif`), sans calculer aucune paie : les autres cartes
/// de son mois dans `cartes` (le calcul du mois les tient, et l'empreinte de sa paie note leur saisie), et celles des
/// autres mois que ces semaines touchent (`etats::cartes_validees`, qui note la lecture). Quand la majoration
/// d'amplitude de la semaine se deduit (`regle`), chaque carte apporte la sienne (`amplitude::regle`). Ce qui n'est pas valide
/// n'est pas compte.
fn des_autres(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cartes: &[Carte], rang: RangDansLeMois, salarie: &IdSalarie, mois: Mois, lundis: &std::collections::BTreeSet<Jour>, regle: &RegleDeLaSemaine) -> R<Vec<Apport<PaieDeLaSemaine>>> {
    let mut out = Vec::new();
    for (i, c) in RangDansLeMois::de_chacun(cartes) {
        if i == rang || c.valide.is_none() || c.salarie.as_ref() != Some(salarie) {
            continue;
        }
        out.extend(apports_saisis(ctx, c, PaieDeLaSemaine { debut: c.debut, mois, rang: i }, regle)?);
    }
    let mut les_mois = std::collections::BTreeSet::new();
    for l in lundis {
        les_mois.extend(droit::mots::semaine_du(*l)?.mois());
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
fn apports_saisis(ctx: &Contexte, c: &Carte, paie: PaieDeLaSemaine, regle: &RegleDeLaSemaine) -> R<Vec<Apport<PaieDeLaSemaine>>> {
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
    let a = if regle.amplitude_deduite.is_some() { crate::amplitude::regle(ctx, c)? } else { None };
    droit::semaine::apports(regle, paie, &crate::amplitude::par_jour(&avec)?, a.as_ref(), &primes_de_la_semaine(&avec)?)
}

/// LES PRIMES DU TRAVAIL DES LIGNES `lignes` d'une carte payee a l'heure ou au service (`ligne::primes_du_travail`) : ses heures et ses
/// services sont le salaire que la semaine compte deja (`amplitude::par_jour`), pas une ligne a part.
fn primes_de_la_semaine(lignes: &[(&crate::LignePaie, &droit::catalogue::Rubrique)]) -> R<PrimesDuTravail> {
    let a_part: Vec<_> = lignes.iter().copied().filter(|(_, r)| crate::ligne::paie_des_heures_de_travail(r) || !crate::ligne::compte_dans_la_semaine(r)).collect();
    crate::ligne::primes_du_travail(&a_part)
}

/// La ligne de paie de ce qui est du des heures supplementaires de la semaine.
fn ligne_due(d: &Due) -> LigneDeLaSemaine {
    use crate::ligne::PaiementDeLigne;
    let ligne = match d.quoi {
        CeQuiEstDu::Majoration { heures, prix, a_son_taux, majoration } => crate::LignePaie::Composee(crate::ligne::Composee {
            rubrique: MAJORATION_SUPPLEMENTAIRE.code().clone(),
            paiement: PaiementDeLigne::HeuresMajorees(courte(heures.en_heures()), courte(prix), majoration.taux().en_coefficient()),
            heures: None,
            a_son_taux: (a_son_taux != prix).then(|| courte(a_son_taux)),
            precision: Some(crate::calcul::majorees_de(majoration.taux())),
            libelle: None,
            dates: Vec::new(),
        }),
        CeQuiEstDu::Primes { heures, part } => crate::LignePaie::composee(PRIMES_DES_HEURES, PaiementDeLigne::Heures(courte(heures.en_heures()), courte(part))),
        CeQuiEstDu::AmplitudeDeduite(m) => crate::LignePaie::composee(AMPLITUDE_DEDUITE, PaiementDeLigne::une_fois(droit::catalogue::Unite::Forfait, m)),
    };
    LigneDeLaSemaine { due: d.clone(), ligne }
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
    Ok(HeuresSupplementaires::d_une_ligne(de(&HEURE_SUPPLEMENTAIRE)? + de(&MAJORATION_SUPPLEMENTAIRE)?, droit::regles::regles()?.ce_que_comptent_les_lignes.heures_supplementaires.compte))
}

/// LA REMUNERATION DES HEURES EN PLUS QUE PAIE LA LIGNE `l`, de regle `regle` : son montant ; pour la majoration des heures
/// de la semaine (`MAJORATION_SUPPLEMENTAIRE`), ses heures a leur taux horaire, que les lignes d'heures et celle de leurs
/// primes (`PRIMES_DES_HEURES`) paient deja, plus sa majoration (BOSS § 280 : « La rémunération des heures supplémentaires est égale au nombre de ces heures multiplié
/// par leur rémunération horaire, tenant compte de la majoration à laquelle elles donnent lieu »). La majoration
/// d'amplitude qui s'en deduit en est payee par sa propre ligne : elle en reste une part.
/// `lignes` : celles de l'engagement qu'aucune ligne n'a encore prises ; deux lignes pareilles se suivent dans le meme ordre.
fn remuneration_de(l: &LigneBrut, regle: RegleDeRubrique, lignes: &mut Vec<&crate::LignePaie>) -> R<Montant> {
    if regle != MAJORATION_SUPPLEMENTAIRE {
        return Ok(l.montant);
    }
    let refus = || socle::refus!(socle::du_logiciel!("La ligne {} des heures supplémentaires ne paie pas des heures majorées."), l.code);
    let crate::ligne::PaiementDeLigne::HeuresMajorees(h, prix, _) = l.paiement else { return Err(refus()) };
    // La ligne de l'engagement qui l'a faite : elle dit le taux que cette paie donne a ses heures, quand le jour en a un autre.
    let sienne = lignes.iter().position(|x| matches!(x, crate::LignePaie::Composee(c) if c.rubrique == l.code && c.paiement.sans_zero() == l.paiement.sans_zero()));
    let taux = match lignes.remove(sienne.ok_or_else(refus)?) {
        crate::LignePaie::Composee(crate::ligne::Composee { a_son_taux: Some(t), .. }) => *t,
        _ => prix,
    };
    Ok(l.montant + crate::ligne::PaiementDeLigne::Heures(h, taux).montant().au_centime())
}

/// Les heures complementaires que paient les lignes de remuneration `lb` d'une paie (`HEURE_COMPLEMENTAIRE`).
fn complementaires_payees(lb: &[LigneBrut], regles: &Regles) -> R<Heures> {
    payees(&HEURE_COMPLEMENTAIRE, regles, lb.iter().map(|l| (&l.code, l.paiement.quantite())))
}

/// LES HEURES EN PLUS QUE PAIENT LES LIGNES `lb` d'une paie de `brut` (`lignes`, celles de son engagement), telles que son calcul les prend
/// (`calcul::heures_en_plus::apres_les_cotisations`) ; `deja` : ce que l'annee a exonere d'impot avant ce mois. `None` :
/// elles n'en paient pas.
pub(crate) fn de_la_paie(ctx: &Contexte, lignes: &[crate::LignePaie], lb: &[LigneBrut], brut: Montant, deja: impl FnOnce() -> R<Montant>) -> R<Option<HeuresEnPlus>> {
    let regles = ctx.lu.regles()?;
    let mut remuneration = Montant::ZERO;
    let mut lignes: Vec<&crate::LignePaie> = lignes.iter().collect();
    for l in lb {
        let regle = regles.de(&l.code);
        if [HEURE_SUPPLEMENTAIRE, HEURE_COMPLEMENTAIRE, MAJORATION_SUPPLEMENTAIRE].contains(&regle) {
            remuneration += remuneration_de(l, regle, &mut lignes)?;
        }
    }
    if remuneration <= Montant::ZERO || brut <= Montant::ZERO {
        return Ok(None);
    }
    let supplementaires = supplementaires_payees(lb, &regles)?;
    // Le seuil ne sert qu'a la deduction patronale, des heures supplementaires seules.
    let au_moins_vingt = !supplementaires.est_nul() && ctx.effectif()?.atteint(droit::regles::regles()?.effectifs.deduction_des_heures_supplementaires.effectif, ctx.lue_au.annee())?;
    Ok(Some(HeuresEnPlus { remuneration, heures: supplementaires.en_heures() + complementaires_payees(lb, &regles)?, supplementaires, au_moins_vingt, deja: deja()? }))
}
