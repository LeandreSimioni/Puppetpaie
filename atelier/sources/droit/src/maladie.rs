//! L'INDEMNITE JOURNALIERE DE MALADIE D'UN INTERMITTENT, estimee depuis ses paies (ticket #843 ; les textes :
//! `atelier/reference/sources/ij-maternite-intermittents/LISEZ-MOI.md`, « La maladie ») :
//!
//! - L'OUVERTURE : celle de la maternite (`maternite::conditions`), que R. 313-3 et R. 313-7 fixent pour les deux.
//! - LE GAIN JOURNALIER : les paies des douze mois civils avant l'arret (R. 323-4, 3°), le total de chaque mois dans la
//!   limite de 1,4 SMIC (R. 323-4, al. 5 : « calculé pour un mois sur l'ensemble des revenus »), divisees par les memes
//!   jours que la maternite (`maternite::jours_du_gain`). Le plafond et la fraction sont ceux d'un salarie au mois
//!   (`permanents::Principe`).
//! - L'INDEMNITE : la moitie du gain (R. 323-5), au plus 1/730 du plafond annuel (R. 323-9), nette de la CSG et de la CRDS.
//! - LES JOURS PAYES : du quatrieme jour de l'arret (R. 323-1, 1°) a son dernier, ouvrables ou non (L. 323-1) ; au plus six
//!   mois d'arret quand seule la courte periode ouvre le droit (R. 313-3, 2°) ; au plus 360, hors affection de longue duree
//!   (R. 323-1, 3°).
//!
//! `maladie-intermittents.json` n'a que les bornes de la duree. Le minimum de l'arrete du 22 decembre 1955 ne vaut qu'apres
//! le sixieme mois : il ne se compte pas ici.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::cumul::{Declare, NatureDeLaPeriode, PeriodeIndemnisee};
use crate::maternite::{ConditionDOuverture, JoursDuGain, LongueurDOuverture, ManqueDuGain};
use crate::source::{regle, regles, Fondement};
use socle::date::{Duree, EnJours, EnMois, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Jours, Montant, NombreDeMois, NonNul, Par, Taux};
use socle::mois::Mois;
use socle::valeur_de_texte::{Borne, Fois, IndemnitesJournalieres};

regles! {
    /// `maladie-intermittents.json`, entier.
    pub struct Maladie {
        pub sans_la_longue: ArretSansLaLongue,
        pub au_plus: IndemnitesAuPlus,
    }
}

regle! {
    /// Les mois d'arret payes quand seule la courte periode d'ouverture est remplie (R. 313-3, 1° et 2°).
    pub struct ArretSansLaLongue {
        pub pendant: Duree<EnMois>,
    }
}

regle! {
    /// Les indemnites qu'une maladie, hors affection de longue duree, donne au plus `sur` cette duree (R. 323-1, 3°).
    pub struct IndemnitesAuPlus {
        pub indemnites: Borne<IndemnitesJournalieres>,
        pub sur: Duree<EnMois>,
    }
}

/// LA SEULE LECTURE DE `maladie-intermittents.json` : sa forme.
pub fn maladie() -> R<Arc<Maladie>> {
    static CACHE: OnceLock<Arc<Maladie>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/maladie-intermittents.json"), socle::du_logiciel!("La table livrée de l'indemnité de maladie ne se lit pas."), Ok)
}

/// CE QUI BORNE LES JOURS PAYES avant la fin de l'arret : la longue periode d'ouverture qui manque, ou le nombre
/// d'indemnites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorneDesJours {
    SansLaLongue { mois: Duree<EnMois> },
    AuPlus { jours: Duree<EnJours>, sur: Duree<EnMois> },
}

/// LES JOURS D'UN ARRET : ceux de carence, ceux que la caisse paie, et ce qui les borne.
#[derive(Debug, Clone, Copy)]
pub struct JoursDeLArret {
    pub carence: Duree<EnJours>,
    pub payes: Duree<EnJours>,
    pub borne: Option<BorneDesJours>,
}

/// LE GAIN JOURNALIER ET L'INDEMNITE D'UNE MALADIE : les paies de la reference (leur nombre, celles sans brut, leur brut) et
/// ce qui en compte sous le plafond du mois ; les jours qui le divisent ; le gain d'un jour ; le maximum ; l'indemnite
/// brute et nette, au centime (vides : aucun jour ne divise).
#[derive(Debug, Clone)]
pub struct GainDeMaladie {
    pub reference: Periode,
    pub plafond: Montant,
    pub fois_le_smic: Fois,
    pub paies: usize,
    pub sans_brut: usize,
    pub bruts: Montant,
    pub total: Montant,
    pub jours: JoursDuGain,
    pub par_jour: Option<Par<Montant, Jours>>,
    pub maximum: Par<Montant, Jours>,
    pub retenue: Taux,
    pub indemnite: Option<(Par<Montant, Jours>, Par<Montant, Jours>)>,
}

/// CE QUE LE CALCUL DIT D'UN ARRET : les conditions d'ouverture, le gain (ou ce qui lui manque), les jours payes.
#[derive(Debug, Clone)]
pub struct IndemniteDeMaladie {
    pub conditions: Vec<ConditionDOuverture>,
    pub gain: Result<GainDeMaladie, ManqueDuGain>,
    pub jours: JoursDeLArret,
}

/// L'ARRET ENTIER dont `dernier` est la suite : une prolongation, dite a part, continue le meme arret (le quatrieme jour et
/// les six mois se comptent de son debut, R. 323-1, 1°, et R. 313-3), qu'il ait commence pendant un contrat ou hors de lui.
pub fn arret_entier(dernier: &PeriodeIndemnisee, periodes: &[PeriodeIndemnisee]) -> R<PeriodeIndemnisee> {
    let mut entier = *dernier;
    loop {
        let veille = entier.periode.debut().veille()?;
        let avant = periodes.iter().filter(|p| est_une_maladie(p.nature)).find(|p| p.periode.debut() < entier.periode.debut() && p.periode.fin() >= veille);
        match avant {
            Some(p) => entier.periode = p.periode.avec(&entier.periode),
            None => return Ok(entier),
        }
    }
}

/// Une periode dont l'indemnite est celle d'une maladie.
pub fn est_une_maladie(n: NatureDeLaPeriode) -> bool {
    matches!(n, NatureDeLaPeriode::Maladie | NatureDeLaPeriode::AffectionDeLongueDuree | NatureDeLaPeriode::ArretPendantUnContrat)
}

/// LES TEXTES DU CALCUL : les sources des donnees qu'il lit, l'ouverture, le montant, les jours.
pub fn textes() -> R<Vec<crate::source::PassageALire>> {
    let (o, t) = (crate::maternite::maternite()?, maladie()?);
    let regles = crate::permanents::regles()?;
    let principe = &regles.indemnites_journalieres.principe;
    let du_montant = [&principe.salaire_journalier.source, &principe.plafond.source, &principe.indemnite.source, &t.sans_la_longue.source, &t.au_plus.source];
    Ok(crate::source::passages_a_lire(crate::maternite::textes_de_l_ouverture(&o).chain(du_montant.into_iter().flat_map(Fondement::sources))))
}

/// L'INDEMNITE DE MALADIE de l'arret `arret`, depuis les paies `paies` de la personne, ses periodes indemnisees `periodes`
/// et les jours payes par France Travail dans l'annee avant (`None` : pas dits).
pub fn indemnite(arret: &PeriodeIndemnisee, paies: &[Declare], periodes: &[PeriodeIndemnisee], jours_france_travail: Option<Jours>) -> R<IndemniteDeMaladie> {
    let debut = arret.periode.debut();
    let conditions = crate::maternite::conditions(&debut, paies)?;
    let gain = match jours_france_travail {
        None => Err(ManqueDuGain::JoursFranceTravail),
        Some(jft) => gain(&debut, paies, periodes, jft)?,
    };
    let jours = jours_de_l_arret(arret, &conditions)?;
    Ok(IndemniteDeMaladie { conditions, gain, jours })
}

/// Les jours de l'arret (voir `JoursDeLArret`) : `debut_maladie` est le rang du premier jour paye.
fn jours_de_l_arret(arret: &PeriodeIndemnisee, conditions: &[ConditionDOuverture]) -> R<JoursDeLArret> {
    let t = maladie()?;
    let debut = arret.periode.debut();
    let premier_paye = crate::permanents::regles()?.indemnites_journalieres.debut_maladie.rang.duree();
    let carence = premier_paye.avant_ce_rang();
    let (mut fin, mut borne) = (arret.periode.fin(), None);
    let longue = conditions.iter().any(|c| c.longueur == LongueurDOuverture::Longue && c.remplie());
    let apres = debut.apres(t.sans_la_longue.pendant)?;
    if !longue && fin >= apres {
        fin = apres.veille()?;
        borne = Some(BorneDesJours::SansLaLongue { mois: t.sans_la_longue.pendant });
    }
    let mut payes = Duree::du_au(&debut.apres(carence)?, &fin);
    let au_plus = t.au_plus.indemnites.reportee(IndemnitesJournalieres::en_jours);
    if arret.nature != NatureDeLaPeriode::AffectionDeLongueDuree && !au_plus.retient(payes) {
        payes = au_plus.nombre();
        borne = Some(BorneDesJours::AuPlus { jours: payes, sur: t.au_plus.sur });
    }
    Ok(JoursDeLArret { carence, payes, borne })
}

/// LE GAIN JOURNALIER (voir `GainDeMaladie`) ; `Err` : le SMIC du plafond n'est pas livre.
fn gain(debut: &Jour, paies: &[Declare], periodes: &[PeriodeIndemnisee], jft: Jours) -> R<Result<GainDeMaladie, ManqueDuGain>> {
    let t = crate::maternite::maternite()?;
    let regles = crate::permanents::regles()?;
    let ij = &regles.indemnites_journalieres;
    let p = &ij.principe;
    let reference = crate::maternite::mois_du_gain(debut)?;
    // Le SMIC en vigueur le dernier jour du mois civil qui precede l'arret (R. 323-4, al. 5).
    let veille = reference.fin();
    let Some(smic) = crate::contexte::smic_livre_au(&veille)? else { return Ok(Err(ManqueDuGain::Smic(veille))) };
    let plafond = p.plafond_du_mois(smic)?;
    let mut par_mois: BTreeMap<Mois, Montant> = BTreeMap::new();
    let (mut combien, mut sans_brut, mut bruts) = (0, 0, Montant::ZERO);
    for d in crate::maternite::dans(paies, &reference) {
        match d.brut {
            Some(brut) => {
                combien += 1;
                bruts += brut;
                *par_mois.entry(Mois::du_jour(&d.fin)).or_insert(Montant::ZERO) += brut;
            }
            None => sans_brut += 1,
        }
    }
    let total: Montant = par_mois.values().map(|m| (*m).min(plafond)).sum();
    let jours = crate::maternite::jours_du_gain(&t, periodes, &reference, jft)?;
    let par_jour = NonNul::de(jours.diviseur).filter(|_| jours.diviseur > Jours::ZERO).map(|n| total.par(n));
    let annuel = plafond.par(NonNul::<NombreDeMois>::une()) * NombreDeMois::D_UNE_ANNEE;
    let maximum = p.indemnite.part.de(annuel.par(t.diviseur.jours.nombre())).au_centime();
    let retenue = ij.retenue();
    let indemnite = par_jour.map(|g| {
        let brute = p.indemnite.part.de(g).min(maximum).au_centime();
        (brute, ij.nette(brute))
    });
    Ok(Ok(GainDeMaladie { reference, plafond, fois_le_smic: p.plafond.smic, paies: combien, sans_brut, bruts, total, jours, par_jour, maximum, retenue, indemnite }))
}
