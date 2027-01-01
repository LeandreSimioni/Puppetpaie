use crate::fiche::Statut;
use socle::date::{Duree, EnJours, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::ecrit::texte::dit;
use socle::grandeurs::{nulle, Coefficient, Heures, Jours, Montant, NonNul, Par, PlafondDeLaSecuriteSociale};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pss {
    mensuel: PlafondDeLaSecuriteSociale,
    annuel: PlafondDeLaSecuriteSociale,
    horaire: Par<PlafondDeLaSecuriteSociale, Heures>,
}

impl Pss {
    pub fn de(mensuel: PlafondDeLaSecuriteSociale, autres: &crate::grammaire::mesures::AutresPlafonds) -> Pss {
        Pss { mensuel, annuel: autres.d_une_annee(mensuel), horaire: autres.d_une_heure(mensuel) }
    }

    pub fn mensuel(self) -> PlafondDeLaSecuriteSociale {
        self.mensuel
    }

    pub fn annuel(self) -> PlafondDeLaSecuriteSociale {
        self.annuel
    }

    pub fn horaire(self) -> Par<PlafondDeLaSecuriteSociale, Heures> {
        self.horaire
    }
}

use socle::mois::Annee;

pub fn engagement_court(contrat: &Periode, statut: Statut) -> R<bool> {
    Ok(statut == Statut::Artiste && duree_courte(contrat.duree())?)
}

fn duree_courte(duree: Duree<EnJours>) -> R<bool> {
    Ok(crate::grammaire::calculs()?.mesures.plafond_d_un_artiste.engagement.retient(duree))
}

pub fn plafond_journees(dates: &[Jour], pss: &dyn Fn(Annee) -> R<Pss>) -> R<PlafondDeLaSecuriteSociale> {
    let journees: BTreeSet<Jour> = dates.iter().copied().collect();
    let fois = crate::grammaire::calculs()?.mesures.plafond_d_un_artiste.fois_le_plafond_horaire;
    let mut total: PlafondDeLaSecuriteSociale = nulle();
    for j in journees {
        total += fois.le_prix(pss(j.annee())?.horaire);
    }
    Ok(total)
}

#[track_caller]
fn journees_illisibles(contrat: &Periode, dites: Jours, datees: socle::compte::Compte) -> R<socle::echec::Echec> {
    let calculs = crate::grammaire::calculs()?;
    let regle = &calculs.mesures.plafond_d_un_artiste;
    Ok(socle::refus!(
        "Contrat du {} au {} : le plafond d'un artiste engagé moins de {} se compte par journée de travail, \
         répétitions comprises, et la saisie dit {} jour(s) \
         travaillé(s) pour {} date(s). Datez chaque journée de travail sur les lignes de paie.",
        contrat.debut().jj_mm_aaaa(), contrat.fin().jj_mm_aaaa(), regle.engagement.nombre(), dit(dites), datees)
    .selon(&regle.source))
}

pub fn plafond_urssaf(contrat: &Periode, statut: Statut, pss: &dyn Fn(Annee) -> R<Pss>, dates: &[Jour]) -> R<PlafondDeLaSecuriteSociale> {
    if !engagement_court(contrat, statut)? {
        return plafond_de_la_periode(contrat, &JoursSansRemuneration::aucun(), None, pss);
    }
    if dates.is_empty() {
        return Err(journees_illisibles(contrat, nulle(), socle::compte::Compte::AUCUN)?);
    }
    if let Some(j) = dates.iter().find(|j| !contrat.contient(j)) {
        return Err(socle::refus!("La journée de travail du {} est hors du contrat du {} au {}.", j.jj_mm_aaaa(), contrat.debut().jj_mm_aaaa(), contrat.fin().jj_mm_aaaa()));
    }
    Ok(plafond_journees(dates, pss)?.au_centime())
}

pub fn plafond_de_la_periode(
    periode: &Periode, sans_remuneration: &JoursSansRemuneration, temps_partiel: Option<(Heures, Heures)>, pss: &dyn Fn(Annee) -> R<Pss>,
) -> R<PlafondDeLaSecuriteSociale> {
    let prorata = prorata_calendaire(periode, sans_remuneration, pss)?;
    match temps_partiel {
        Some((contrat, reference)) if contrat < reference => {
            let Some(entiere) = NonNul::de(reference).filter(|_| reference > Heures::ZERO) else {
                return Err(socle::refus!("durée de référence du temps partiel nulle ou négative : {}", dit(reference)));
            };
            Ok(crate::grammaire::calculs()?.mesures.proratas.plafond_d_un_temps_partiel.prorata.de(prorata, contrat, entiere).au_centime())
        }
        _ => Ok(prorata.au_centime()),
    }
}

fn prorata_calendaire(periode: &Periode, sans_remuneration: &JoursSansRemuneration, pss: &dyn Fn(Annee) -> R<Pss>) -> R<PlafondDeLaSecuriteSociale> {
    let proratas = &crate::grammaire::calculs()?.mesures.proratas;
    let reduit = match sans_remuneration.jours.is_empty() {
        true => proratas.plafond_d_un_mois_commence.prorata,
        false => proratas.plafond_d_une_absence.prorata,
    };
    let mut prorata: PlafondDeLaSecuriteSociale = nulle();
    for mois in periode.mois() {
        let Some(commun) = periode.croise(&Periode::du_mois(mois)) else { continue };
        let entiers = commun.jours().filter(|j| !sans_remuneration.jours.contains(j) && !sans_remuneration.reduits.contains_key(j));
        let (mensuel, du_mois) = (pss(mois.annee())?.mensuel(), Jours::d_un_mois(mois));
        prorata += reduit.de(mensuel, Jours::du_compte(socle::compte::Compte::de(entiers)), du_mois);
        for (_, part) in sans_remuneration.reduits.iter().filter(|(j, _)| commun.contient(j) && !sans_remuneration.jours.contains(j)) {
            prorata += PlafondDeLaSecuriteSociale::dit(proratas.plafond_d_une_activite_partielle.prorata.de(mensuel, Jours::UN, du_mois).montant() * *part);
        }
    }
    Ok(prorata)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct JoursSansRemuneration {
    jours: BTreeSet<Jour>,
    reduits: BTreeMap<Jour, Coefficient>,
}

impl JoursSansRemuneration {
    pub fn aucun() -> JoursSansRemuneration {
        JoursSansRemuneration::default()
    }

    pub fn de(jours: BTreeSet<Jour>) -> JoursSansRemuneration {
        JoursSansRemuneration { jours, reduits: BTreeMap::new() }
    }

    pub fn avec_les_reduits(self, reduits: BTreeMap<Jour, Coefficient>) -> JoursSansRemuneration {
        JoursSansRemuneration { reduits, ..self }
    }

    pub fn hors(&self, jours: &BTreeSet<Jour>) -> JoursSansRemuneration {
        JoursSansRemuneration {
            jours: self.jours.difference(jours).copied().collect(),
            reduits: self.reduits.iter().filter(|(j, _)| !jours.contains(j)).map(|(j, p)| (*j, *p)).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Regularisees {
    pub t1: Montant,
    pub t2: Montant,
    pub t2_conventionnelle: Montant,
    pub t1_t2: Montant,
    pub cet: Montant,
    pub abattue_csg: Montant,
}

impl Regularisees {
    pub const ZERO: Regularisees = Regularisees {
        t1: Montant::ZERO,
        t2: Montant::ZERO,
        t2_conventionnelle: Montant::ZERO,
        t1_t2: Montant::ZERO,
        cet: Montant::ZERO,
        abattue_csg: Montant::ZERO,
    };

    pub fn d_un_ancien_logiciel(r: RemunerationsRegularisees, t1: Montant) -> Regularisees {
        let au_dela = r.cotisations - t1;
        Regularisees {
            t1,
            t2: au_dela,
            t2_conventionnelle: au_dela,
            t1_t2: r.cotisations,
            cet: if t1 < r.cotisations { r.cotisations } else { Montant::ZERO },
            abattue_csg: r.qui_s_abat,
        }
    }

}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemunerationsRegularisees {
    pub cotisations: Montant,
    /// Ce que l'abattement de la CSG compte.
    pub qui_s_abat: Montant,
}

impl RemunerationsRegularisees {
    pub fn la_meme(remuneration: Montant) -> RemunerationsRegularisees {
        RemunerationsRegularisees { cotisations: remuneration, qui_s_abat: remuneration }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PorteesParLaPaie {
    Toutes,
    SecuriteSociale,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CumulDeLAssiette {
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    remunerations: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    plafonds: PlafondDeLaSecuriteSociale,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    appliquee: Montant,
}

impl CumulDeLAssiette {
    const RIEN: CumulDeLAssiette = CumulDeLAssiette { remunerations: Montant::ZERO, plafonds: PlafondDeLaSecuriteSociale::ZERO, appliquee: Montant::ZERO };

    fn sous_le_plafond(plafond: PlafondDeLaSecuriteSociale) -> CumulDeLAssiette {
        CumulDeLAssiette { plafonds: plafond, ..CumulDeLAssiette::RIEN }
    }

    fn ajouter(&mut self, remuneration: Montant, plafond: PlafondDeLaSecuriteSociale, appliquee: Montant) {
        self.remunerations += remuneration;
        self.plafonds += plafond;
        self.appliquee += appliquee;
    }

    fn a_appliquer(&self, calcul: &Calcul, remuneration: Montant, plafond: PlafondDeLaSecuriteSociale) -> Montant {
        calcul.sous(self.remunerations + remuneration, self.plafonds + plafond) - self.appliquee
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnneeAnterieure {
    t1: CumulDeLAssiette,
    t2: CumulDeLAssiette,
    t2_conventionnelle: CumulDeLAssiette,
    t1_t2: CumulDeLAssiette,
    cet: CumulDeLAssiette,
    abattue_csg: CumulDeLAssiette,
}

impl AnneeAnterieure {
    pub fn debut() -> AnneeAnterieure {
        AnneeAnterieure::sous_le_plafond_annuel(PlafondDeLaSecuriteSociale::ZERO)
    }

    pub fn sous_le_plafond_annuel(plafond_annuel: PlafondDeLaSecuriteSociale) -> AnneeAnterieure {
        let c = CumulDeLAssiette::sous_le_plafond(plafond_annuel);
        AnneeAnterieure { t1: c, t2: c, t2_conventionnelle: c, t1_t2: c, cet: c, abattue_csg: c }
    }

    pub fn ajouter(&mut self, portees: PorteesParLaPaie, remunerations: RemunerationsRegularisees, plafond: PlafondDeLaSecuriteSociale, appliquees: Regularisees) {
        let (c, b) = (remunerations.cotisations, remunerations.qui_s_abat);
        self.t1.ajouter(c, plafond, appliquees.t1);
        self.abattue_csg.ajouter(b, plafond, appliquees.abattue_csg);
        if portees == PorteesParLaPaie::Toutes {
            self.t2.ajouter(c, plafond, appliquees.t2);
            self.t2_conventionnelle.ajouter(c, plafond, appliquees.t2_conventionnelle);
            self.t1_t2.ajouter(c, plafond, appliquees.t1_t2);
            self.cet.ajouter(c, plafond, appliquees.cet);
        }
    }

    pub fn joindre(&mut self, apport: &AnneeAnterieure) {
        for (c, a) in [
            (&mut self.t1, apport.t1),
            (&mut self.t2, apport.t2),
            (&mut self.t2_conventionnelle, apport.t2_conventionnelle),
            (&mut self.t1_t2, apport.t1_t2),
            (&mut self.cet, apport.cet),
            (&mut self.abattue_csg, apport.abattue_csg),
        ] {
            c.ajouter(a.remunerations, a.plafonds, a.appliquee);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plafonnement {
    ParPaie,
    Regularise(AnneeAnterieure),
}

pub fn se_regularise(statut: Statut) -> R<bool> {
    if statut != Statut::Artiste {
        return Ok(true);
    }
    Ok(crate::grammaire::calculs()?.mesures.decisions.artiste_et_technicien.se_regularise)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssiettesPlafonnees {
    pub regularisees: Regularisees,
    pub apec: Montant,
}

pub fn chomage(remuneration: Montant, plafond: PlafondDeLaSecuriteSociale) -> R<Montant> {
    Ok(calculs()?.assiette_du_chomage.sous(remuneration, plafond))
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CumulDeLaPrevoyance {
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub contributions: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub remunerations: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub reintegree: Montant,
}

impl CumulDeLaPrevoyance {
    pub const RIEN: CumulDeLaPrevoyance = CumulDeLaPrevoyance { contributions: Montant::ZERO, remunerations: Montant::ZERO, reintegree: Montant::ZERO };

    pub fn joindre(&mut self, apport: &CumulDeLaPrevoyance) {
        self.contributions += apport.contributions;
        self.remunerations += apport.remunerations;
        self.reintegree += apport.reintegree;
    }
}

pub fn prevoyance_a_reintegrer(
    plafond_annuel: PlafondDeLaSecuriteSociale, avant: &CumulDeLaPrevoyance, contributions: Montant, remuneration: Montant,
) -> R<Montant> {
    let a_ce_jour = crate::grammaire::calculs()?.mesures.limite_de_la_prevoyance.de(plafond_annuel, avant.remunerations + remuneration);
    Ok(Montant::ZERO.max(avant.contributions + contributions - a_ce_jour) - avant.reintegree)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BasculeDeLaCet {
    Due,
    Rendue,
}

impl BasculeDeLaCet {
    pub fn entre(avant: &AnneeAnterieure, apres: &AnneeAnterieure) -> Option<BasculeDeLaCet> {
        let (avant, apres) = (&avant.cet, &apres.cet);
        match (avant.remunerations > avant.plafonds.montant(), apres.remunerations > apres.plafonds.montant()) {
            (false, true) => Some(BasculeDeLaCet::Due),
            (true, false) => Some(BasculeDeLaCet::Rendue),
            _ => None,
        }
    }
}

pub fn assiettes_plafonnees(remunerations: RemunerationsRegularisees, plafond: PlafondDeLaSecuriteSociale, plafonnement: &Plafonnement) -> R<AssiettesPlafonnees> {
    let (c, b) = (remunerations.cotisations, remunerations.qui_s_abat);
    let calculs = calculs()?;
    let de = |calcul: &Calcul, r: Montant, cumul: fn(&AnneeAnterieure) -> &CumulDeLAssiette| match plafonnement {
        Plafonnement::ParPaie => calcul.sous(r, plafond),
        Plafonnement::Regularise(a) => cumul(a).a_appliquer(calcul, r, plafond),
    };
    let regularisees = Regularisees {
        t1: de(&calculs.tranche_1, c, |a| &a.t1),
        t2: de(&calculs.tranche_2, c, |a| &a.t2),
        t2_conventionnelle: de(&calculs.tranche_2_de_la_prevoyance, c, |a| &a.t2_conventionnelle),
        t1_t2: de(&calculs.tranches_1_et_2, c, |a| &a.t1_t2),
        cet: de(&calculs.contribution_d_equilibre_technique, c, |a| &a.cet),
        abattue_csg: de(&calculs.abattement_de_la_csg.assiette, b, |a| &a.abattue_csg),
    };
    Ok(AssiettesPlafonnees { regularisees, apec: calculs.apec.sous(c, plafond) })
}

pub fn tranches_sous_le_plafond_annuel(remuneration: Montant, annee: &AnneeAnterieure) -> R<Regularisees> {
    let a = assiettes_plafonnees(RemunerationsRegularisees::la_meme(remuneration), PlafondDeLaSecuriteSociale::ZERO, &Plafonnement::Regularise(*annee))?;
    Ok(Regularisees { abattue_csg: Montant::ZERO, ..a.regularisees })
}

use crate::grammaire::{calculs, Calcul};

#[derive(Debug, Clone)]
pub struct EngagementPlafond {
    pub statut: Statut,
    pub periode: Periode,
    pub contrat: Periode,
    pub dates_travail: Vec<Jour>,
    pub jours: Jours,
    pub seuls_jours_payes: socle::conditions::PlafondArtisteJoursPayes,
}

pub fn pour_paie(e: &EngagementPlafond, pss: &dyn Fn(Annee) -> R<Pss>) -> R<PlafondDeLaSecuriteSociale> {
    if !engagement_court(&e.contrat, e.statut)? {
        let couverte = e.periode.croise(&e.contrat).ok_or_else(|| {
            socle::refus!(
                "la période de paie du {} au {} ne touche pas le contrat du {} au {}",
                e.periode.debut().iso(), e.periode.fin().iso(), e.contrat.debut().iso(), e.contrat.fin().iso())
        })?;
        if e.statut == Statut::Artiste && e.seuls_jours_payes.vraie() {
            let couverts = Jours::du_compte(socle::compte::Compte::de(couverte.jours()));
            let entier = prorata_calendaire(&couverte, &JoursSansRemuneration::aucun(), pss)?;
            let tous = NonNul::de(couverts).ok_or_else(|| socle::fichiers::absent("les jours du contrat"))?;
            return Ok(crate::grammaire::calculs()?.mesures.proratas.plafond_des_jours_payes.prorata.de(entier, e.jours.min(couverts), tous).au_centime());
        }
        return plafond_de_la_periode(&couverte, &JoursSansRemuneration::aucun(), None, pss);
    }
    let datees = socle::compte::Compte::de(e.dates_travail.iter().collect::<BTreeSet<_>>());
    if e.jours != Jours::du_compte(datees) {
        return Err(journees_illisibles(&e.contrat, e.jours, datees)?);
    }
    if datees.est_nul() {
        return Ok(PlafondDeLaSecuriteSociale::ZERO);
    }
    if let Some(j) = e.dates_travail.iter().find(|j| !e.periode.contient(j)) {
        return Err(socle::refus!(
            "La journée de travail du {} est hors de la période de paie du {} au {}, dont le plafond se calcule sur ses jours.",
            j.jj_mm_aaaa(), e.periode.debut().jj_mm_aaaa(), e.periode.fin().jj_mm_aaaa())
        .selon(&crate::avis::textes()?.plafond_de_chaque_paie));
    }
    plafond_urssaf(&e.contrat, e.statut, pss, &e.dates_travail)
}
