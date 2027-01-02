//! L'INDEMNITE JOURNALIERE DE MALADIE D'UN INTERMITTENT, estimee depuis ses paies.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::cumul::{Declare, NatureDeLaPeriode, PeriodeIndemnisee};
use crate::maternite::{ConditionDOuverture, JoursDuGain, LongueurDOuverture, ManqueDuGain};
use crate::source::{regles, Fondement};
use socle::date::{Duree, EnJours, EnMois, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Jours, Montant, NonNul, Par, Taux};
use socle::mois::Mois;
use socle::valeur_de_texte::{Borne, Fois, IndemnitesJournalieres};

regles! {
    /// Les textes de `maladie-intermittents.json`.
    pub struct TextesDeLaMaladie {
        pub apres_la_courte: Fondement,
        pub au_plus: Fondement,
    }
}

/// CE QUE SES TEXTES DISENT DES JOURS PAYES D'UN ARRET.
#[derive(Debug, Clone)]
pub struct Maladie {
    /// L'affiliation exigee pour les jours qui suivent les premiers mois de l'arret (`Maternite::mois_d_arret`).
    pub affiliation_apres: Duree<EnMois>,
    pub au_plus: IndemnitesAuPlus,
}

#[derive(Debug, Clone, Copy)]
pub struct IndemnitesAuPlus {
    pub indemnites: Borne<IndemnitesJournalieres>,
    pub sur: Duree<EnMois>,
    /// L'arret que ce nombre ne borne pas.
    pub sauf: NatureDeLaPeriode,
}

/// LES TEXTES DE L'INDEMNITE DE MALADIE, lus une fois par processus.
pub(crate) fn textes_livres() -> R<Arc<TextesDeLaMaladie>> {
    static CACHE: OnceLock<Arc<TextesDeLaMaladie>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("maladie-intermittents.json"), socle::du_logiciel!("La table livrée de l'indemnité de maladie ne se lit pas."), Ok)
}

/// L'INDEMNITE DE MALADIE QUE LA GRAMMAIRE A LUE.
pub fn maladie() -> R<Arc<Maladie>> {
    Ok(crate::grammaire::calculs()?.mesures.maladie.clone())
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
    /// L'affiliation qu'exigent les jours payes apres les premiers mois, quand il y en a.
    pub affiliation: Option<(Duree<EnMois>, Duree<EnMois>)>,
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
    let (o, t) = (crate::maternite::textes_livres()?, textes_livres()?);
    let calculs = crate::grammaire::calculs()?;
    let principe = &calculs.mesures.indemnites_journalieres.principe;
    let du_montant = [&principe.salaire_journalier.source, &principe.plafond.source, &principe.indemnite.source, &principe.maximum.source, &t.apres_la_courte, &t.au_plus];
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
    let premiers_mois = crate::maternite::maternite()?.mois_d_arret;
    let premier_paye = crate::grammaire::calculs()?.mesures.indemnites_journalieres.debut_maladie.rang.duree();
    let carence = premier_paye.avant_ce_rang();
    let (mut fin, mut borne) = (arret.periode.fin(), None);
    let longue = conditions.iter().any(|c| c.longueur == LongueurDOuverture::Longue && c.remplie());
    let apres = debut.apres(premiers_mois)?;
    if !longue && fin >= apres {
        fin = apres.veille()?;
        borne = Some(BorneDesJours::SansLaLongue { mois: premiers_mois });
    }
    let mut payes = Duree::du_au(&debut.apres(carence)?, &fin);
    let au_plus = t.au_plus.indemnites.reportee(IndemnitesJournalieres::en_jours);
    if arret.nature != t.au_plus.sauf && !au_plus.retient(payes) {
        payes = au_plus.nombre();
        borne = Some(BorneDesJours::AuPlus { jours: payes, sur: t.au_plus.sur });
    }
    let affiliation = (longue && fin >= apres).then_some((premiers_mois, t.affiliation_apres));
    Ok(JoursDeLArret { carence, payes, borne, affiliation })
}

/// LE GAIN JOURNALIER (voir `GainDeMaladie`) ; `Err` : le SMIC du plafond n'est pas livre.
fn gain(debut: &Jour, paies: &[Declare], periodes: &[PeriodeIndemnisee], jft: Jours) -> R<Result<GainDeMaladie, ManqueDuGain>> {
    let t = crate::maternite::maternite()?;
    let calculs = crate::grammaire::calculs()?;
    let p = &calculs.mesures.indemnites_journalieres.principe;
    let retenues = calculs.retenues_d_un_revenu_de_remplacement(crate::grammaire::RevenuDeRemplacement::Maladie, *debut)?;
    let reference = crate::maternite::mois_du_gain(debut)?;
    // Le SMIC en vigueur le dernier jour du mois civil qui precede l'arret (R. 323-4, al. 5).
    let veille = reference.fin();
    let Some(smic) = crate::contexte::smic_au(&veille)? else { return Ok(Err(ManqueDuGain::Smic(veille))) };
    let plafond = p.plafond_du_mois(smic)?;
    let mut par_mois: BTreeMap<Mois, Montant> = BTreeMap::new();
    let (mut combien, mut sans_brut, mut bruts) = (0, 0, Montant::ZERO);
    for d in crate::maternite::dans(paies, &reference) {
        match d.brut {
            Some(brut) => {
                combien += 1;
                bruts += brut.montant();
                *par_mois.entry(Mois::du_jour(&d.fin)).or_insert(Montant::ZERO) += brut.montant();
            }
            None => sans_brut += 1,
        }
    }
    let total: Montant = par_mois.values().map(|m| (*m).min(plafond)).sum();
    let jours = crate::maternite::jours_du_gain(&t, periodes, &reference, jft);
    let par_jour = NonNul::de(jours.diviseur).filter(|_| jours.diviseur > Jours::ZERO).map(|n| total.par(n));
    let maximum = p.maximum_d_un_jour(plafond);
    let retenue = retenues.total();
    let indemnite = par_jour.map(|g| {
        let brute = p.indemnite_d_un_jour(g, plafond);
        (brute, retenues.nette(brute))
    });
    Ok(Ok(GainDeMaladie { reference, plafond, fois_le_smic: p.plafond.fois, paies: combien, sans_brut, bruts, total, jours, par_jour, maximum, retenue, indemnite }))
}
