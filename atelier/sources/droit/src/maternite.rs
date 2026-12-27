//! L'INDEMNITE JOURNALIERE DE MATERNITE D'UNE INTERMITTENTE, estimee depuis ses paies (ticket #728 ; les textes :
//! `atelier/reference/sources/ij-maternite-intermittents/LISEZ-MOI.md`) :
//!
//! - L'OUVERTURE (`ConditionDOuverture`) : sur la courte periode de R. 313-3, 1° (150 heures sur les trois mois civils ou les 90
//!   jours avant le conge ; 9 cachets, arrete du 4 mai 2017, art. 1, a ; ou le salaire de 1 015 SMIC horaires sur six
//!   mois civils), sinon sur la longue de R. 313-7 (600 heures sur douze mois civils ou 365 jours ; 36 cachets, art. 1,
//!   f ; ou 2 030 SMIC horaires sur douze mois civils). Les jours assimiles de R. 313-8 ne se comptent pas : ceux
//!   qu'indemnise un maintien de droits (L. 161-8, L. 311-5) en sont exclus, et rien ne dit ici lesquels le sont.
//! - LE GAIN JOURNALIER (`GainJournalier`) : les paies des douze mois civils avant le conge (R. 323-4, 3°), chacune dans
//!   la limite du plafond mensuel en vigueur le dernier jour du mois qui precede le conge (R. 331-5, al. 2), diminuees du
//!   taux forfaitaire (21 %, arrete du 28 mars 2013, lu dans `permanents-base.json`), divisees par 365 moins les jours
//!   payes par France Travail et les jours indemnises par la Securite sociale (la circulaire de 2017 et le SNAM-CGT) ;
//!   au plus douze plafonds sur 365 jours (R. 331-5, al. 1, et Ameli) ; au moins 1/365 du minimum annuel de la pension
//!   d'invalidite, sans depasser le salaire journalier moyen du trimestre civil precedent (arrete du 22 decembre 1955).
//! - LA DUREE (L. 331-3) : seize semaines.
//!
//! Les valeurs et leurs textes sont dans `maternite-intermittents.json` ; ce module n'a que les formules. Il rend des
//! grandeurs ; la route `droits-des-pieces` les dit.

use std::sync::{Arc, OnceLock};

use crate::cumul::{Declare, NatureDeLaPeriode, PeriodeIndemnisee};
use crate::source::{forme_notee, Fondement};
use socle::date::{Duree, EnJours, EnMois, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, HeuresParUnite, Jours, Montant, MontantUnitaire, Taux};
use socle::mois::{Annee, Mois};

forme_notee! {
    /// `maternite-intermittents.json`, entier.
    ///
    /// Table livrée de l'indemnité de maternité d'une intermittente, entière : `maternite-intermittents.json`) ; ses
    /// formes : les conditions d'ouverture d'une période (R. 313-3, 1° ; R. 313-7 ; arrêté du 4 mai 2017), les heures
    /// d'un cachet, les mois du gain, son diviseur, son maximum, son minimum et le minimum mensuel de la pension
    /// d'invalidité daté (arrêté du 22 décembre 1955), la durée du congé (L. 331-3 ; `SeuilsDOuverture`,
    /// `HeuresDUnCachet`, `PeriodeDuGain`, `DiviseurDuGain`, `MaximumDuGain`, `MinimumDeLIndemnite`, `PensionMinimale`,
    /// `DureeDuConge`.
    pub struct Maternite {
        pub courte: SeuilsDOuverture,
        pub longue: SeuilsDOuverture,
        pub heures_d_un_cachet: HeuresDUnCachet,
        pub gain: PeriodeDuGain,
        pub diviseur: DiviseurDuGain,
        pub maximum: MaximumDuGain,
        pub minimum: MinimumDeLIndemnite,
        pub duree: DureeDuConge,
    }
}

forme_notee! {
    /// Les conditions d'ouverture d'une periode (R. 313-3, 1° ; R. 313-7) : ses mois civils, ou ses jours ; les heures
    /// et les cachets qu'il y faut ; les mois civils du salaire et le nombre de SMIC horaires qu'il doit atteindre.
    pub struct SeuilsDOuverture {
        #[serde(deserialize_with = "Duree::en_mois")]
        pub mois_civils: Duree<EnMois>,
        #[serde(deserialize_with = "Duree::en_jours")]
        pub jours: Duree<EnJours>,
        pub heures: Heures,
        pub cachets: Cachets,
        #[serde(deserialize_with = "Duree::en_mois")]
        pub mois_du_salaire: Duree<EnMois>,
        pub fois_le_smic: Heures,
    }
}

forme_notee! {
    /// Les heures d'un cachet quand une periode mele cachets et heures (circulaire DSS du 19 avril 2017).
    pub struct HeuresDUnCachet {
        pub heures: HeuresParUnite,
    }
}

forme_notee! {
    /// Les mois civils dont les paies font le gain journalier (R. 323-4, 3°).
    pub struct PeriodeDuGain {
        #[serde(deserialize_with = "Duree::en_mois")]
        pub mois_civils: Duree<EnMois>,
    }
}

forme_notee! {
    /// Les jours que divise le gain, avant d'en retirer ceux de France Travail et de la Securite sociale.
    pub struct DiviseurDuGain {
        pub jours: Jours,
    }
}

forme_notee! {
    /// Le maximum : tant de plafonds mensuels, diminues du taux forfaitaire, sur les jours du diviseur.
    pub struct MaximumDuGain {
        pub plafonds_mensuels: usize,
    }
}

forme_notee! {
    /// Le minimum : le minimum annuel de la pension d'invalidite sur `jours` (arrete du 22 decembre 1955), et ce minimum,
    /// mensuel, date.
    pub struct MinimumDeLIndemnite {
        pub jours: Jours,
        pub pension_minimale: Vec<PensionMinimale>,
    }
}

forme_notee! {
    /// Le minimum mensuel de la pension d'invalidite, depuis `depuis`.
    pub struct PensionMinimale {
        pub depuis: Jour,
        pub mensuelle: Montant,
    }
}

forme_notee! {
    /// La duree du conge pour un enfant, en semaines (L. 331-3).
    pub struct DureeDuConge {
        #[serde(deserialize_with = "Duree::en_semaines_lues")]
        pub semaines: Duree<EnJours>,
    }
}

/// LA SEULE LECTURE DE `maternite-intermittents.json` : sa forme.
pub fn maternite() -> R<Arc<Maternite>> {
    static CACHE: OnceLock<Arc<Maternite>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/maternite-intermittents.json"), socle::du_logiciel!("La table livrée de l'indemnité de maternité ne se lit pas."), Ok)
}

/// LA PERIODE D'OUVERTURE dont une condition se compte : la courte (R. 313-3, 1°) ou la longue (R. 313-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongueurDOuverture {
    Courte,
    Longue,
}

/// CE QU'UNE CONDITION D'OUVERTURE COMPTE, et ce qu'il y faut : des cachets, des heures (chaque cachet pour ses heures),
/// ou le salaire brut.
#[derive(Debug, Clone, Copy)]
pub enum CompteDOuverture {
    Cachets { fait: Cachets, exige: Cachets },
    Heures { fait: Heures, exige: Heures },
    Salaire { fait: Montant, exige: Montant },
}

/// UNE CONDITION D'OUVERTURE, comptee sur sa periode : en mois civils (`en_mois_civils`) ou en jours avant le conge,
/// celle des deux qui compte le plus.
#[derive(Debug, Clone, Copy)]
pub struct ConditionDOuverture {
    pub longueur: LongueurDOuverture,
    pub compte: CompteDOuverture,
    pub sur: Periode,
    pub en_mois_civils: bool,
}

impl ConditionDOuverture {
    /// Est-elle remplie ?
    pub fn remplie(&self) -> bool {
        match self.compte {
            CompteDOuverture::Cachets { fait, exige } => fait >= exige,
            CompteDOuverture::Heures { fait, exige } => fait >= exige,
            CompteDOuverture::Salaire { fait, exige } => fait >= exige,
        }
    }
}

/// UNE PAIE DU GAIN : sa fin, son brut, et ce qui en compte sous le plafond.
#[derive(Debug, Clone, Copy)]
pub struct PaieDuGain {
    pub fin: Jour,
    pub brut: Montant,
    pub retenu: Montant,
}

/// LE MINIMUM DE L'INDEMNITE : 1/365 du minimum annuel de la pension d'invalidite, et le salaire journalier moyen du
/// trimestre civil precedent, qu'il ne depasse pas (aucun : aucun jour dans le trimestre, ce qui n'arrive pas).
#[derive(Debug, Clone, Copy)]
pub struct MinimumRetenu {
    pub pension_mensuelle: Montant,
    pub par_jour: MontantUnitaire,
    pub trimestre: Periode,
    pub moyen_du_trimestre: MontantUnitaire,
    pub retenu: MontantUnitaire,
}

/// LE GAIN JOURNALIER ET L'INDEMNITE : la periode de reference, le plafond du mois, les paies et ce qui en compte, les
/// paies sans brut (qui ne comptent pas), le total, le taux forfaitaire et le total diminue, les jours qui le divisent
/// (`JoursDuGain`), le gain par jour (vide : aucun jour ne divise), le maximum, le minimum (aucun : le minimum de la
/// pension n'est pas livre pour la date), et l'indemnite par jour, au centime.
#[derive(Debug, Clone)]
pub struct GainJournalier {
    pub reference: Periode,
    pub plafond: Montant,
    pub paies: Vec<PaieDuGain>,
    pub sans_brut: usize,
    pub total: Montant,
    pub abattement: Taux,
    pub diminue: Montant,
    pub jours: JoursDuGain,
    /// Les plafonds mensuels du maximum (douze).
    pub plafonds_du_maximum: usize,
    pub par_jour: Option<MontantUnitaire>,
    pub maximum: MontantUnitaire,
    pub minimum: Option<MinimumRetenu>,
    pub indemnite: Option<MontantUnitaire>,
}

/// LES JOURS QUI DIVISENT LE GAIN d'une indemnite journaliere, maladie ou maternite (R. 323-4, 3° ; R. 323-8 ; la circulaire
/// de 2017) : ceux de l'annee (365), ceux qu'on en retire (payes par France Travail, indemnises par la Securite sociale) et
/// ce qui reste, `diviseur` (nul ou negatif : rien ne se divise).
#[derive(Debug, Clone, Copy)]
pub struct JoursDuGain {
    pub annee: Jours,
    pub france_travail: Jours,
    pub securite_sociale: Jours,
    /// Les periodes de maladie, d'affection de longue duree, d'accident du travail ou d'arret pendant un contrat qui
    /// touchent la reference : leurs jours indemnises ne se lisent pas de leurs dates (le delai de carence, R. 323-1).
    pub periodes_non_comptees: usize,
    pub diviseur: Jours,
}

/// CE QUE LE CALCUL DIT, pour un conge qui commence `debut` : les conditions d'ouverture, dans l'ordre ou elles se
/// disent (les cachets, puis les heures, puis le salaire ; la longue periode d'abord) ; le gain, quand les jours payes
/// par France Travail sont dits et le plafond de l'annee livre (`Err` : ce qui manque) ; la duree, en jours et en
/// semaines.
///
/// Indemnité de maternité d'une intermittente, estimée pour un congé : ce que le calcul dit : les conditions
/// d'ouverture, le gain, la durée) ; une condition d'ouverture (sa période, courte ou longue ; ce qu'elle compte et ce
/// qu'il y faut : cachets, heures ou salaire) ; le gain journalier (les paies retenues sous le plafond, le taux
/// forfaitaire, le diviseur, le maximum, le minimum compté sur le trimestre civil précédent, l'indemnité par jour) ; ce
/// qui manque au gain (les jours payés par France Travail, le plafond de l'année ; `ConditionDOuverture`,
/// `LongueurDOuverture`, `CompteDOuverture` ; `GainJournalier`, `PaieDuGain`, `MinimumRetenu` ; `ManqueDuGain`.
#[derive(Debug, Clone)]
pub struct IndemniteDeMaternite {
    pub conditions: Vec<ConditionDOuverture>,
    pub gain: Result<GainJournalier, ManqueDuGain>,
    pub duree: Jours,
    pub semaines: u32,
}

impl IndemniteDeMaternite {
    /// La premiere condition remplie, s'il y en a une.
    pub fn ouvre(&self) -> Option<&ConditionDOuverture> {
        self.conditions.iter().find(|c| c.remplie())
    }
}

/// CE QUI MANQUE AU GAIN : les jours payes par France Travail (une case vide n'est pas zero) ; ou, que le bareme ne livre
/// pas, le plafond de la Securite sociale de l'annee (maternite), le SMIC du jour (maladie).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManqueDuGain {
    JoursFranceTravail,
    Plafond(Annee),
    Smic(Jour),
}

/// LES MOIS CIVILS DONT LES PAIES FONT LE GAIN d'un arret ou d'un conge commence `debut` (R. 323-4, 3°).
pub fn mois_du_gain(debut: &Jour) -> R<Periode> {
    mois_civils_avant(debut, maternite()?.gain.mois_civils)
}

/// LES TEXTES DU DIVISEUR DU GAIN : ceux qui en retirent les jours payes par France Travail, pour la maladie comme pour la
/// maternite.
pub fn texte_du_diviseur() -> R<crate::avis::Selon> {
    let t = maternite()?;
    let fichier = const { socle::fichiers::CheminRelatif::du_moteur("maternite-intermittents.json") };
    Ok(crate::avis::texte_de(&t.diviseur.source, &fichier, "diviseur")?.into())
}

/// LES TEXTES DE L'OUVERTURE DU DROIT, que la maladie et la maternite partagent.
pub(crate) fn textes_de_l_ouverture(t: &Maternite) -> impl Iterator<Item = &crate::source::Source> {
    [&t.courte.source, &t.longue.source, &t.heures_d_un_cachet.source].into_iter().flatten().flat_map(Fondement::sources)
}

/// LES TEXTES DU CALCUL D'UNE INDEMNITE DE MATERNITE, dans son ordre.
pub fn textes() -> R<Vec<crate::source::PassageALire>> {
    let t = maternite()?;
    let net = &crate::permanents::regles()?.indemnites_journalieres.principe_accident.taux_forfaitaire;
    let du_montant = [&t.gain.source, &net.source, &t.diviseur.source, &t.maximum.source, &t.minimum.source, &t.duree.source];
    Ok(crate::source::passages_a_lire(textes_de_l_ouverture(&t).chain(du_montant.into_iter().flatten().flat_map(Fondement::sources))))
}

/// Les mois civils `n` qui precedent le mois du jour `debut`, en une periode.
pub(crate) fn mois_civils_avant(debut: &Jour, n: Duree<EnMois>) -> R<Periode> {
    let m = Mois::du_jour(debut);
    Periode::du_au(m.avant(n)?.premier_jour(), m.precedent().dernier_jour())
}

/// Les `n` jours qui precedent `debut`, en une periode.
fn jours_avant(debut: &Jour, n: Duree<EnJours>) -> R<Periode> {
    Periode::du_au(debut.avant(n)?, debut.veille()?)
}

/// Les paies dont la fin tombe dans `p` (une paie compte dans le mois de sa fin : inference).
pub(crate) fn dans<'a>(paies: &'a [Declare], p: &'a Periode) -> impl Iterator<Item = &'a Declare> + 'a {
    paies.iter().filter(move |d| p.contient(&d.fin))
}

/// Le SMIC horaire en vigueur le jour `j`, du bareme livre ; aucun : le bareme n'a pas encore de valeur ce jour-la.
fn smic(j: &Jour) -> R<Option<MontantUnitaire>> {
    Ok(crate::contexte::socle_livre_au(j)?.ok().and_then(|p| crate::contexte::smic_en_vigueur(&p.smic_horaire, j)).map(|(_, v)| v))
}

/// LES CONDITIONS D'OUVERTURE D'UNE PERIODE `o` : les cachets, les heures, le salaire (quand le SMIC de la date est
/// livre), chacun sur la fenetre, en mois civils ou en jours, qui compte le plus.
fn conditions_de(o: &SeuilsDOuverture, longueur: LongueurDOuverture, debut: &Jour, paies: &[Declare], heures_d_un_cachet: HeuresParUnite) -> R<[Option<ConditionDOuverture>; 3]> {
    let fenetres = [(mois_civils_avant(debut, o.mois_civils)?, true), (jours_avant(debut, o.jours)?, false)];
    let cachets = |p: &Periode| -> Cachets { dans(paies, p).map(|d| d.cachets).sum() };
    let heures = |p: &Periode| -> Heures { dans(paies, p).map(|d| d.heures + d.cachets * heures_d_un_cachet).sum() };
    let (pc, mc) = if cachets(&fenetres[1].0) > cachets(&fenetres[0].0) { (fenetres[1].0, false) } else { (fenetres[0].0, true) };
    let (ph, mh) = if heures(&fenetres[1].0) > heures(&fenetres[0].0) { (fenetres[1].0, false) } else { (fenetres[0].0, true) };
    let c = ConditionDOuverture { longueur, compte: CompteDOuverture::Cachets { fait: cachets(&pc), exige: o.cachets }, sur: pc, en_mois_civils: mc };
    let h = ConditionDOuverture { longueur, compte: CompteDOuverture::Heures { fait: heures(&ph), exige: o.heures }, sur: ph, en_mois_civils: mh };
    // LE SALAIRE : des cotisations aux memes taux se comparent comme les salaires qui les portent (inference) ; le SMIC
    // est celui du premier jour de la periode (R. 313-3, 1°, a), ou du 1er janvier qui precede son debut (R. 313-7, a).
    let ps = mois_civils_avant(debut, o.mois_du_salaire)?;
    let jour_du_smic = match longueur {
        LongueurDOuverture::Courte => ps.debut(),
        LongueurDOuverture::Longue => Annee::du_jour(&ps.debut()).premier_jour(),
    };
    let s = smic(&jour_du_smic)?.map(|smic| {
        let fait: Montant = dans(paies, &ps).filter_map(|d| d.brut).sum();
        ConditionDOuverture { longueur, compte: CompteDOuverture::Salaire { fait, exige: o.fois_le_smic * smic }, sur: ps, en_mois_civils: true }
    });
    Ok([Some(c), Some(h), s])
}

/// LES CONDITIONS D'OUVERTURE au jour `debut` (R. 313-3, 1° ; R. 313-7), celles de la maladie et de la maternite, dans l'ordre
/// ou elles se disent : les cachets, les heures, puis le salaire ; la longue periode d'abord.
pub(crate) fn conditions(debut: &Jour, paies: &[Declare]) -> R<Vec<ConditionDOuverture>> {
    let t = maternite()?;
    let [cl, hl, sl] = conditions_de(&t.longue, LongueurDOuverture::Longue, debut, paies, t.heures_d_un_cachet.heures)?;
    let [cc, hc, sc] = conditions_de(&t.courte, LongueurDOuverture::Courte, debut, paies, t.heures_d_un_cachet.heures)?;
    Ok([cl, cc, hl, hc, sl, sc].into_iter().flatten().collect())
}

/// LES JOURS QUI DIVISENT LE GAIN de la periode `reference` (voir `JoursDuGain`), `jft` ceux que France Travail a payes.
/// Un conge de maternite, de paternite ou d'adoption est indemnise tous ses jours ; ceux d'une maladie ou d'un accident ne
/// se lisent pas de leurs dates.
pub(crate) fn jours_du_gain(t: &Maternite, periodes: &[PeriodeIndemnisee], reference: &Periode, jft: Jours) -> JoursDuGain {
    let (mut securite_sociale, mut periodes_non_comptees) = (Jours::ZERO, 0);
    for p in periodes {
        let Some(commun) = p.periode.croise(reference) else { continue };
        match p.nature {
            NatureDeLaPeriode::Maternite | NatureDeLaPeriode::Paternite | NatureDeLaPeriode::Adoption => securite_sociale += Jours::de_dates(commun.duree().jours_a_ecrire() as usize),
            NatureDeLaPeriode::Maladie | NatureDeLaPeriode::AffectionDeLongueDuree | NatureDeLaPeriode::AccidentDuTravail | NatureDeLaPeriode::ArretPendantUnContrat => periodes_non_comptees += 1,
        }
    }
    let annee = t.diviseur.jours;
    JoursDuGain { annee, france_travail: jft, securite_sociale, periodes_non_comptees, diviseur: annee - jft - securite_sociale }
}

/// L'INDEMNITE DE MATERNITE d'un conge qui commence `debut`, depuis les paies `paies` de la personne, ses periodes
/// indemnisees `periodes` et les jours payes par France Travail dans l'annee avant (`None` : pas dits).
pub fn indemnite(debut: &Jour, paies: &[Declare], periodes: &[PeriodeIndemnisee], jours_france_travail: Option<Jours>) -> R<IndemniteDeMaternite> {
    let t = maternite()?;
    let conditions = conditions(debut, paies)?;
    let duree = t.duree.semaines.en_jours_comptes();
    let gain = match jours_france_travail {
        None => Err(ManqueDuGain::JoursFranceTravail),
        Some(jft) => gain(&t, debut, paies, periodes, jft)?,
    };
    Ok(IndemniteDeMaternite { conditions, gain, duree, semaines: t.duree.semaines.en_semaines() })
}

/// LE GAIN JOURNALIER (voir `GainJournalier`) ; `Err` : le plafond de l'annee n'est pas livre.
fn gain(t: &Maternite, debut: &Jour, paies: &[Declare], periodes: &[PeriodeIndemnisee], jft: Jours) -> R<Result<GainJournalier, ManqueDuGain>> {
    let reference = mois_civils_avant(debut, t.gain.mois_civils)?;
    // Le plafond en vigueur le dernier jour du mois civil qui precede le conge (R. 331-5, al. 2).
    let veille = Mois::du_jour(debut).precedent().dernier_jour();
    let an = Annee::du_jour(&veille);
    let Some(plafond) = crate::contexte::socle_livre_au(&veille)?.ok().and_then(|p| p.plafond_securite_sociale.clone()).map(|p| p.mensuel) else {
        return Ok(Err(ManqueDuGain::Plafond(an)));
    };
    let mut retenues = Vec::new();
    let mut sans_brut = 0;
    for d in dans(paies, &reference) {
        match d.brut {
            Some(brut) => retenues.push(PaieDuGain { fin: d.fin, brut, retenu: brut.min(plafond) }),
            None => sans_brut += 1,
        }
    }
    retenues.sort_by_key(|p| p.fin);
    let total: Montant = retenues.iter().map(|p| p.retenu).sum();
    let abattement = crate::permanents::regles()?.indemnites_journalieres.principe_accident.taux_forfaitaire.taux;
    let diminue = total - total.fois_taux(abattement);
    let jours = jours_du_gain(t, periodes, &reference, jft);
    let par_jour = match jours.diviseur > Jours::ZERO {
        true => diminue.par_jour(jours.diviseur),
        false => None,
    };
    let douze = plafond.fois(t.maximum.plafonds_mensuels);
    let maximum = (douze - douze.fois_taux(abattement)).par_jour(t.diviseur.jours).ok_or_else(|| socle::refus!(socle::du_logiciel!("La table livrée de l'indemnité de maternité dit un diviseur nul.")))?;
    let minimum = minimum(t, debut, paies)?;
    let indemnite = par_jour.map(|g| {
        let borne = g.min(maximum);
        match minimum {
            Some(m) => borne.max(m.retenu),
            None => borne,
        }
        .au_centime()
    });
    Ok(Ok(GainJournalier {
        reference,
        plafond,
        paies: retenues,
        sans_brut,
        total,
        abattement,
        diminue,
        jours,
        plafonds_du_maximum: t.maximum.plafonds_mensuels,
        par_jour,
        maximum,
        minimum,
        indemnite,
    }))
}

/// LE MINIMUM (arrete du 22 decembre 1955, art. 1 et 2) : 1/365 du minimum annuel de la pension d'invalidite en vigueur
/// au debut du conge, sans depasser le salaire journalier moyen du trimestre civil precedent, sur ses jours de
/// calendrier (inference) ; aucun : le minimum de la pension n'est pas livre pour cette date.
fn minimum(t: &Maternite, debut: &Jour, paies: &[Declare]) -> R<Option<MinimumRetenu>> {
    let Some(pension) = t.minimum.pension_minimale.iter().filter(|p| p.depuis <= *debut).max_by_key(|p| p.depuis) else { return Ok(None) };
    let Some(par_jour) = pension.mensuelle.sur_l_annee().par_jour(t.minimum.jours) else { return Ok(None) };
    let m = Mois::du_jour(debut);
    let premier_du_trimestre = m.debut_du_trimestre()?;
    let trimestre = Periode::du_au(premier_du_trimestre.avant(Duree::TRIMESTRE)?.premier_jour(), premier_du_trimestre.precedent().dernier_jour())?;
    let brut: Montant = dans(paies, &trimestre).filter_map(|d| d.brut).sum();
    let Some(moyen_du_trimestre) = brut.par_jour(Jours::de_dates(trimestre.duree().jours_a_ecrire() as usize)) else { return Ok(None) };
    Ok(Some(MinimumRetenu { pension_mensuelle: pension.mensuelle, par_jour, trimestre, moyen_du_trimestre, retenu: par_jour.min(moyen_du_trimestre) }))
}
