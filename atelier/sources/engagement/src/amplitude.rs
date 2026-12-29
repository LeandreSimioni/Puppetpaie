//! LES HEURES D'UNE JOURNEE DE GRANDE AMPLITUDE : un jour dont l'amplitude de travail passe celle que la convention fixe,
//! les heures de travail effectif effectuees ce jour-la au-dela de celles qu'elle fixe sont majorees (3090 : annexe IV,
//! titre III, art. 3.3.1, « Pour une amplitude de travail supérieure à 10 heures, les heures effectuées au-delà de 8
//! heures seront majorées de 25 % », `atelier/reference/sources/kali-3090-annexe-iv-titre-iii/` ; avenant de salaires du
//! 21/07/2025, note [1] : « les heures de travail effectif au-delà de 8 heures effectuées au cours d'une même journée »,
//! `atelier/reference/sources/legifrance-3090-avenant-salaires-20250721.md`, l. 447 et 753 ;
//! `droit::clauses::AmplitudeJournaliere`).
//!
//! LA JOURNEE, TOUTES LIGNES COMPRISES : « La journée de travail s'écoule de 0 heure à 24 heures » (annexe IV, art.
//! 3.2.5) ; les heures d'un jour sont la somme de ses heures sur toutes les lignes d'heures de travail de la carte
//! (`ligne::paie_des_heures_de_travail`), chacune celles de son detail (`ligne::LignePaie::quantites_des_jours`). Un jour
//! se majore quand une de ses lignes le coche (« Amplitude de plus de 10 heures », `ligne::CaseCochee::Amplitude`),
//! ou quand ses heures et la pause qu'elles imposent passent l'amplitude (`AmplitudeJournaliere::passe_forcement` : au-dela
//! de 9 h 40, coche sans qu'on l'ecrive). Ses heures majorees se paient au taux le plus haut des lignes qui y ont des
//! heures (le texte ne dit pas lequel : `droit::en_attente::LongueJournee`). Le moteur pose seul la ligne de la
//! majoration (`MAJORATION_AMPLITUDE`), une par taux : heures majorees x taux horaire x pourcentage.

use std::collections::{BTreeMap, BTreeSet};

use droit::catalogue::{CodeDeRubrique, Rubrique};
use droit::clauses::AmplitudeJournaliere;
use droit::contexte::Contexte;
use droit::fiche::Lue;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, NonNul, Par};
use socle::mois::Mois;

use crate::ligne::{CaseCochee, LignePaie, PaiementDeLigne, QuantiteDeLigne};
use crate::saisie::{Carte, RangDansLeMois};

/// La rubrique que le moteur compose (`rubriques-base.json`).
pub const MAJORATION_AMPLITUDE: CodeDeRubrique = CodeDeRubrique::du_moteur("majoration_amplitude");

/// LA MAJORATION QUI VISE LA CARTE `carte` (`droit::clauses::amplitude_journaliere`) : celle de l'annexe de la fiche
/// Employeur, pour un salarie que sa carte dit technicien ou administratif, comme la paie le lira
/// (`proposees::lu_sur_la_carte` : son statut ecrit, sinon celui de son metier, sinon celui de sa fiche). `None` : aucune.
pub fn regle(ctx: &Contexte, carte: &Carte) -> R<Option<AmplitudeJournaliere>> {
    let (mensuelle, statut, _) = crate::proposees::lu_sur_la_carte(ctx, carte)?;
    // Une carte payee au mois ne prend pas la majoration (`crate::engagements` ne la compose que sur une carte qui ne l'est
    // pas) : la route ne la montre pas non plus.
    if mensuelle == Some(true) {
        return Ok(None);
    }
    droit::clauses::amplitude_journaliere(ctx.entreprise.idcc.dite(), ctx.entreprise.annexe_convention.dite().copied(), statut)
}

/// LES JOURS DES LIGNES `lignes` (chacune avec sa rubrique), par jour : ses heures sommees sur toutes les lignes d'heures
/// de travail, s'il est coche sur l'une d'elles, et le taux le plus haut des lignes qui y ont des heures, avec le rang
/// (dans `lignes`) de la premiere qui le porte. Une ligne qui ne dit pas encore son taux ne le donne pas (elle le demande
/// elle-meme, `LignePaie::paiement`). Les heures supplementaires de la semaine les lisent aussi
/// (`heures_en_plus::de_la_semaine`).
pub(crate) fn par_jour(lignes: &[(&LignePaie, &Rubrique)]) -> R<BTreeMap<Jour, JourDeTravail>> {
    let droit::en_attente::TauxDUneLongueJournee::LePlusHaut = droit::regles::regles()?.en_attente.longue_journee.taux.choix();
    let mut jours: BTreeMap<Jour, JourDeTravail> = BTreeMap::new();
    for (k, (l, r)) in lignes.iter().enumerate() {
        if !crate::ligne::paie_des_heures_de_travail(r) {
            continue;
        }
        let Some(quantites) = l.quantites_des_jours(r.unite) else { continue };
        let taux = l.taux_saisi().flatten().map(socle::grandeurs::MontantUnitaire::par_chaque::<Heures>);
        for (d, q) in l.dates().iter().zip(quantites) {
            let h = match q {
                Some(QuantiteDeLigne::Heures(h)) => h,
                _ => Heures::ZERO,
            };
            let jour = jours.entry(d.jour()).or_insert(JourDeTravail { heures: Heures::ZERO, coche: false, taux: None, paye: Montant::ZERO, payees: Heures::ZERO });
            jour.heures += h;
            jour.coche |= d.coche(CaseCochee::Amplitude);
            if let Some(t) = taux.filter(|_| h > Heures::ZERO) {
                jour.paye += h * t;
                jour.payees += h;
                if jour.taux.is_none_or(|(haut, _)| t > haut) {
                    jour.taux = Some((t, k));
                }
            }
        }
    }
    Ok(jours)
}

/// UN JOUR DES LIGNES D'UNE CARTE (`par_jour`) : ses heures sur toutes ses lignes d'heures de travail, s'il est coche
/// « Amplitude de plus de 10 heures » sur l'une d'elles, le taux le plus haut des lignes qui y ont des heures, avec
/// le rang (dans les lignes) de la premiere qui le porte (`None` : aucune ne dit encore son taux), et ce que paient ses heures
/// dont la ligne dit le taux, avec leur nombre (`taux_moyen`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct JourDeTravail {
    pub heures: Heures,
    pub coche: bool,
    pub taux: Option<(Par<Montant, Heures>, usize)>,
    paye: Montant,
    payees: Heures,
}

impl JourDeTravail {
    /// CE QUE VAUT UNE HEURE DU JOUR, quand ses lignes ont plusieurs taux : « l'ensemble de la rémunération [...] rapportée au nombre
    /// d'heures » (BOSS, heures supplementaires, § 310), ici celles du jour (`heures_en_plus`). `None` : aucune ligne ne dit encore son taux.
    pub(crate) fn taux_moyen(&self) -> Option<Par<Montant, Heures>> {
        NonNul::de(self.payees).map(|h| self.paye.par(h).a_quatre_decimales())
    }

    /// Ses heures majorees sous la regle `a` : celles au-dela de `a.au_dela` d'un jour coche ou qui passe forcement
    /// l'amplitude (`AmplitudeJournaliere::passe_forcement`) ; `None` quand il n'en a pas.
    pub(crate) fn majorees(&self, a: &AmplitudeJournaliere) -> R<Option<Heures>> {
        Ok(if self.coche || a.passe_forcement(self.heures)? { a.majorees(self.heures) } else { None })
    }
}

/// LES JOURS QUE LA MAJORATION `a` COMPTE COCHES SANS QU'ON L'ECRIVE : ceux dont les heures, sur toutes les lignes
/// d'heures de travail `lignes`, passent forcement l'amplitude (`AmplitudeJournaliere::passe_forcement`). La case de ces
/// jours est cochee de base et obligatoire.
pub fn jours_au_dela(lignes: &[(&LignePaie, &Rubrique)], a: &AmplitudeJournaliere) -> R<BTreeSet<Jour>> {
    let mut jours = BTreeSet::new();
    for (d, j) in par_jour(lignes)? {
        if a.passe_forcement(j.heures)? {
            jours.insert(d);
        }
    }
    Ok(jours)
}

/// LES LIGNES DE LA MAJORATION DES LIGNES `lignes` (chacune avec sa rubrique) sous la regle `a`, une par taux, chacune
/// avec le rang (dans `lignes`) de la premiere ligne qui porte ce taux, celle sous laquelle elle se pose : pour chaque
/// jour coche ou qui passe forcement l'amplitude, ses heures au-dela de `a.au_dela`, au taux le plus haut de ses lignes,
/// au pourcentage de la regle (`PaiementDeLigne::HeuresMajorees`). Dans l'ordre de leur rang ; aucune quand aucun jour
/// n'a d'heure majoree.
pub fn lignes_majorees(lignes: &[(&LignePaie, &Rubrique)], a: &AmplitudeJournaliere) -> R<Vec<(usize, LignePaie)>> {
    let mut par_taux: BTreeMap<Par<Montant, Heures>, (Heures, usize)> = BTreeMap::new();
    for j in par_jour(lignes)?.into_values() {
        let (Some((t, k)), Some(h)) = (j.taux, j.majorees(a)?) else { continue };
        let m = par_taux.entry(t).or_insert((Heures::ZERO, k));
        m.0 += h;
        m.1 = m.1.min(k);
    }
    let mut out: Vec<(usize, LignePaie)> = par_taux
        .into_iter()
        .map(|(t, (h, k))| (k, LignePaie::composee(MAJORATION_AMPLITUDE, PaiementDeLigne::HeuresMajorees(h, t, a.majoration.en_coefficient()))))
        .collect();
    out.sort_by_key(|(k, _)| *k);
    Ok(out)
}

/// LES LIGNES `lignes` DE LA CARTE DE RANG `rang` PARMI LES CARTES `cartes` DE `mois`, et apres elles les lignes de la
/// majoration (`lignes_majorees`), sous la regle qui vise la carte (`regle`), puis celles des heures supplementaires de
/// la semaine (`heures_en_plus::de_la_semaine`). Sans ligne d'heures de travail ou sans regle, rien de plus : une case
/// cochee qu'aucune regle ne lit ne paie rien. `validation` : celle sous laquelle la carte se calcule
/// (`etats::EnValidation`).
pub(crate) fn avec_les_majorations(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, cartes: &[Carte], rang: RangDansLeMois, mut lignes: Vec<LignePaie>, mois: Mois) -> R<Vec<LignePaie>> {
    let carte = rang.dans(cartes).ok_or_else(|| socle::refus!(socle::du_logiciel!("La carte {} n'est pas dans son mois."), rang))?;
    let mut rubriques = Vec::with_capacity(lignes.len());
    for l in &lignes {
        rubriques.push(ctx.lu.catalogues()?.rubrique(l.rubrique(), &l.jour_de_sa_rubrique(mois))?);
    }
    if !rubriques.iter().any(crate::ligne::paie_des_heures_de_travail) {
        return Ok(lignes);
    }
    let avec: Vec<(&LignePaie, &Rubrique)> = lignes.iter().zip(&rubriques).collect();
    let mut plus: Vec<LignePaie> = match regle(ctx, carte)? {
        Some(a) => lignes_majorees(&avec, &a)?.into_iter().map(|(_, m)| m).collect(),
        None => Vec::new(),
    };
    if let Some(s) = crate::heures_en_plus::de_la_semaine(ctx, compagnie, cartes, rang, &avec, mois)? {
        plus.extend(s.lignes.into_iter().map(|l| l.ligne));
    }
    lignes.extend(plus);
    Ok(lignes)
}
