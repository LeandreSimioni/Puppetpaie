use droit::{detail, dit};
use droit::fiche::Lue;
use crate::imprevus::{ArretSaisi, Imprevu};
use crate::ligne::{IndemniteJournaliere, LignePaie, Maintien, PaiementDeLigne};
use crate::Avis;
use crate::variables::VariablesDeLaCompagnie;
use droit::contexte::Contexte;
use droit::maintien::{self as dm, Base, Droit, DureeDUneTranche, JoursDejaIndemnises, MaintienDeSalaire, Origine};
use socle::conditions::PlafondNet;
use socle::date::{Duree, EnJours};
use droit::natures::Nature;

use droit::grammaire::mesures::{IndemnitesDeLaCaisse, Principe};
use droit::grammaire::{RetenuesDUnRevenuDeRemplacement, RevenuDeRemplacement};
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::mois::{Graphie, Mois};
use socle::grandeurs::{Brut, Coefficient, Heures, Jours, Montant, NonNul, Par, PlafondDeLaSecuriteSociale, Smic, nulle, sans_zero};
use droit::catalogue::CodeDeRubrique;

/// La rubrique des indemnites journalieres brutes que la compagnie subrogee deduit ; les nettes qu'elle reverse sont de la
/// piece d'un salarie au mois (`droit::catalogue::RubriqueDuMois::IjssNettes`).
pub const IJ_BRUTES: CodeDeRubrique = CodeDeRubrique::du_moteur("ijss_brutes");
/// La rubrique du maintien de salaire pendant l'arret.
pub(crate) const MAINTIEN_SALAIRE: CodeDeRubrique = CodeDeRubrique::du_moteur("maintien_salaire");

/// Les deux textes qu'un arret met en jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texte {
    Loi,
    Convention,
}

impl Texte {
    /// « Maintien de salaire de la loi », « de la convention ».
    fn dit(self) -> &'static str {
        match self {
            Texte::Loi => "de la loi",
            Texte::Convention => "de la convention",
        }
    }
}

/// Ce que la loi et la convention donnent pour un arret.
#[derive(Debug, Clone)]
pub struct Droits {
    pub loi: Droit,
    pub convention: Option<Droit>,
    pub origine: Origine,
    /// Ce que les suspensions retirent de l'anciennete (L1225-54), dit.
    pub sur_l_anciennete: Vec<Avis>,
}

impl Droits {
    /// Le maintien qu'un texte garantit, quand le salarie y a droit.
    pub fn regime(&self, t: Texte) -> Option<&MaintienDeSalaire> {
        match (t, &self.loi, &self.convention) {
            (Texte::Loi, Droit::Du(r), _) => Some(r),
            (Texte::Convention, _, Some(Droit::Du(r))) => Some(r),
            _ => None,
        }
    }

    /// Le salarie a-t-il droit au maintien, par l'un ou l'autre texte ?
    pub fn du(&self) -> bool {
        self.regime(Texte::Loi).is_some() || self.regime(Texte::Convention).is_some()
    }
}

pub fn origine(imp: &ArretSaisi) -> R<Option<Origine>> {
    Origine::du_motif(imp.motif)
}

/// LES DROITS D'UN ARRET : a l'anciennete au premier jour de l'absence (D1226-8), comptee depuis la date d'anciennete de la
/// fiche ou l'embauche que ce contrat est (`calcul::DebutDeLAnciennete`), moins les suspensions qui ne comptent pas (`imprevus::anciennete_depuis`). La convention
/// ne se lit que pour un contrat paye au mois : ses clauses de maintien sont celles des permanents (3252 : « ces clauses
/// sont celles des PERMANENTS », `clauses-conventionnelles-base.json`) ; la loi exclut les intermittents (L1226-1).
pub fn droits(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, imp: &ArretSaisi, nat: &Nature) -> R<Option<Droits>> {
    let Some(origine) = origine(imp)? else { return Ok(None) };
    let premier = crate::imprevus::premier_jour_d_arret(imp)?;
    let fiche = ctx.fiche_de(&imp.salarie)?;
    let depuis = crate::calcul::DebutDeLAnciennete::de(&fiche, imp.contrat_debut, compagnie.premier_engagement(&imp.salarie))?.jour(&fiche)?;
    let (depuis, sur_l_anciennete) = crate::imprevus::anciennete_depuis(compagnie, &fiche.id, &depuis, &premier)?;
    let anciennete = socle::date::Anciennete::entre(&depuis, &premier);
    let loi = dm::legal(nat, anciennete, origine)?;
    let convention = if nat.mensuelle() { dm::conventionnel(ctx.entreprise.idcc.dite(), anciennete, origine)? } else { None };
    Ok(Some(Droits { loi, convention, origine, sur_l_anciennete }))
}

// ------------------------------------------------------------------ les jours

fn capacites(r: &MaintienDeSalaire, debut: &Jour) -> R<Vec<Option<Duree<EnJours>>>> {
    let mut out = Vec::new();
    let mut d0 = debut.clone();
    for t in &r.tranches {
        let c = match t.duree {
            DureeDUneTranche::Jours(d) => Some(d),
            DureeDUneTranche::Mois(d) => Some(d.en_jours_depuis(&d0)?),
            DureeDUneTranche::PendantLesIndemnites | DureeDUneTranche::PendantLeConge => None,
        };
        if let Some(c) = c {
            d0 = d0.apres(c)?;
        }
        out.push(c);
    }
    Ok(out)
}

pub fn taux_des_jours(r: &MaintienDeSalaire, arret: &Periode, deja: Duree<EnJours>) -> R<Vec<Coefficient>> {
    let apres_carence = arret.debut().apres(r.carence)?;
    // Le premier jour qui suit chaque tranche, comptee de la fin de la carence ; `None` : elle ne finit pas.
    let mut fins = Vec::new();
    let mut d0 = apres_carence.clone();
    for c in capacites(r, &apres_carence)? {
        fins.push(match c {
            Some(c) => {
                d0 = d0.apres(c)?;
                Some(d0.clone())
            }
            None => None,
        });
    }
    let mut out = Vec::new();
    for j in arret.jours() {
        let tranche = if j < apres_carence {
            None
        } else {
            let rang = j.apres(deja)?;
            fins.iter().position(|f| f.as_ref().is_none_or(|f| rang < *f))
        };
        out.push(match tranche {
            Some(k) => r.tranches[k].taux.en_coefficient(),
            None => Coefficient::ZERO,
        });
    }
    Ok(out)
}

/// Le dernier jour que le texte peut indemniser pour cet arret, d'un seul tenant depuis son premier jour : la duree
/// maximale du maintien, que la subrogation declare (ameli, fiche 3028) ; la fin de l'arret pour une tranche qui dure
/// tant que la caisse indemnise.
pub fn fin_possible(r: &MaintienDeSalaire, arret: &Periode) -> R<Jour> {
    let debut = arret.debut().apres(r.carence)?;
    let mut total = Duree::NULLE;
    for c in capacites(r, &debut)? {
        match c {
            Some(x) => total = total.plus(x),
            None => return Ok(arret.fin()),
        }
    }
    debut.apres(total)?.veille()
}

struct ArretIndemnise {
    premier: Jour,
    jours: Vec<Jour>,
}

fn arrets_indemnises(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, imp: &ArretSaisi, nat: &Nature, t: Texte) -> R<Vec<ArretIndemnise>> {
    let premier = crate::imprevus::premier_jour_d_arret(imp)?;
    let mut avant = Vec::new();
    for autre in compagnie.imprevus_du_salarie(&imp.salarie)? {
        let Imprevu::Arret(autre) = autre else { continue };
        // Un arret sans jour d'absence n'en a indemnise aucun.
        let Some(arret) = crate::imprevus::absence_d_arret(&autre)? else { continue };
        if autre.salarie != imp.salarie || arret.debut() >= premier {
            continue;
        }
        let Some(dr) = droits(ctx, compagnie, &autre, nat)? else { continue };
        let Some(sien) = dr.regime(t).filter(|x| x.deja_indemnises.is_some()) else { continue };
        avant.push((autre, arret, sien.clone()));
    }
    avant.sort_by_key(|(_, arret, _)| arret.debut());
    let mut indemnises: Vec<ArretIndemnise> = Vec::new();
    for (autre, arret, sien) in avant {
        let mut jours = Vec::new();
        for mois in arret.mois() {
            let du_mois = Periode::du_mois(mois);
            let taux = taux_des_jours(&sien, &arret, deja_indemnises(&sien, arret.debut(), autre.jours_deja_indemnises, &indemnises, mois)?)?;
            jours.extend(arret.jours().zip(&taux).filter(|(j, x)| **x > Coefficient::ZERO && du_mois.contient(j)).map(|(j, _)| j));
        }
        if !jours.is_empty() {
            indemnises.push(ArretIndemnise { premier: arret.debut(), jours });
        }
    }
    Ok(indemnises)
}

fn deja_indemnises(r: &MaintienDeSalaire, premier: Jour, saisis: Option<Duree<EnJours>>, avant: &[ArretIndemnise], paie: Mois) -> R<Duree<EnJours>> {
    let mut total = Duree::NULLE;
    let Some(compte) = r.deja_indemnises else { return Ok(total) };
    if let Some(saisis) = saisis {
        total = total.plus(saisis);
    }
    if let Some(periode) = periode_du_compte(compte, premier, avant, paie)? {
        for _ in avant.iter().flat_map(|a| &a.jours).filter(|j| periode.contient(j)) {
            total = total.plus(Duree::UN_JOUR);
        }
    }
    Ok(total)
}

fn periode_du_compte(compte: JoursDejaIndemnises, premier: Jour, avant: &[ArretIndemnise], paie: Mois) -> R<Option<Periode>> {
    let debut = match compte {
        JoursDejaIndemnises::AnneeCivile => premier.annee().premier_jour(),
        JoursDejaIndemnises::AvantLaPaie(mois) => paie.premier_jour().avant(mois)?,
        JoursDejaIndemnises::AvantLArret(mois) => premier.avant(mois)?,
        JoursDejaIndemnises::DepuisLePremierArret(mois) => {
            let mut ouverte = premier;
            for (rang, d) in avant.iter().map(|a| a.premier).chain([premier]).enumerate() {
                if rang == 0 || d >= ouverte.apres(mois)? {
                    ouverte = d;
                }
            }
            ouverte
        }
    };
    let veille = premier.veille()?;
    if debut > veille {
        return Ok(None);
    }
    Ok(Some(Periode::du_au(debut, veille)?))
}

// ------------------------------------------------------------------ la subrogation

/// La periode de la subrogation d'un arret, ou `None`. Elle vient avec le maintien : la convention qui la donne a tout
/// salarie (1285, X.4.6 : « tout salarie beneficie de la subrogation et du maintien de son salaire brut »), sinon le choix
/// de la compagnie (fiche Employeur, `subrogation_ij`) ; ses dates vont du premier jour de l'arret a la fin de la duree
/// maximale du maintien (« Il ne faut surtout pas se limiter a la date de fin de l'arret », ameli).
pub fn subrogation(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, imp: &ArretSaisi, nat: &Nature) -> R<Option<Periode>> {
    let Some(dr) = droits(ctx, compagnie, imp, nat)? else { return Ok(None) };
    let regimes: Vec<&MaintienDeSalaire> = [Texte::Loi, Texte::Convention].iter().filter_map(|t| dr.regime(*t)).collect();
    if regimes.is_empty() {
        return Ok(None);
    }
    // Le choix de la compagnie est une case des permanents : seul un contrat paye au mois le lit.
    let choisie = nat.au_mois().is_some_and(|au_mois| ctx.entreprise.permanent.ouvrir(&au_mois).subrogation_ij.dite() == Some(&droit::fiche::Subrogation::Oui));
    let donnee = regimes.iter().any(|r| r.subrogation.vraie());
    if !choisie && !donnee {
        return Ok(None);
    }
    // Un arret sans jour d'absence n'a rien a subroger.
    let Some(arret) = crate::imprevus::absence_d_arret(imp)? else { return Ok(None) };
    let mut fin = arret.debut();
    for r in regimes {
        fin = fin.max(fin_possible(r, &arret)?);
    }
    Ok(Some(Periode::du_au(arret.debut(), fin)?))
}

// ------------------------------------------------------------------ le mois

/// Ce que les arrets d'un permanent donnent a son mois, tous arrets du mois ensemble.
#[derive(Debug, Clone)]
pub struct DuMois {
    pub en_brut: Vec<ComplementsDUnArret>,
    pub loi: Montant,
    /// La convention garantit un pourcentage du net, ou plafonne au net : le complement se reconstitue (`au_net`).
    pub au_net: Option<AuNet>,
    pub hors_du_net: HorsDuNet,
    /// Les indemnites journalieres de la periode subrogee : brutes, nettes, leurs jours, l'assiette du PAS.
    pub ij_subrogees_brutes: Montant,
    pub ij_subrogees_nettes: Montant,
    pub ij_subrogees_jours: Jours,
    pub assiette_pas: Montant,
    /// Les heures d'absence que le maintien couvre (la quantite de sa ligne).
    pub heures: Heures,
    /// LES JOURS D'ABSENCE OU L'EMPLOYEUR VERSE UN COMPLEMENT (`ajouter`) : ceux d'une suite de jours dont le complement,
    /// la garantie moins les indemnites journalieres brutes, est positif. Ce sont les seuls jours d'un arret qui ne
    /// reduisent pas le plafond de la paie (`imprevus::lignes_du_mois`) : BOSS, assiette generale, § 820
    /// (`boss/boss-assiette-generale-20260801.txt`, l. 1142-1144), une absence « partiellement ou totalement remuneree par
    /// l'employeur, sous forme de versement visant au maintien de salaire [...] et soumis a cotisations » ne le reduit
    /// pas ; § 850 (l. 1163-1165), il se reduit « lorsque l'employeur ne verse au salarie, par subrogation, que les
    /// indemnites journalieres de securite sociale non soumises a cotisations » : un complement nul est ce cas, comme la
    /// carence, les jours au-dela des tranches et l'arret sans droit au maintien. Ceux d'un texte en net n'y sont pas : son
    /// complement ne se connait qu'au calcul de la paie (`AuNet::jours`).
    pub jours_maintenus: std::collections::BTreeSet<Jour>,
    pub avis: Vec<Avis>,
}

impl DuMois {
    pub fn garder_le_plus_favorable(&mut self, du_mois: &[DuMois]) {
        for a in &mut self.en_brut {
            let sien = || du_mois.iter().flat_map(|d| &d.en_brut).filter(|x| x.premier == a.premier);
            let (loi, convention): (Montant, Montant) = (sien().map(|x| x.loi).sum(), sien().map(|x| x.convention).sum());
            if convention >= loi {
                a.loi = nulle();
            } else {
                a.convention = nulle();
            }
        }
    }

    /// Les sommes d'un mois, a zero avant son premier arret.
    pub fn vide() -> DuMois {
        DuMois {
            en_brut: Vec::new(),
            loi: nulle(),
            au_net: None,
            hors_du_net: HorsDuNet { retire: nulle(), ij_nettes: nulle(), ij_nettes_hors_bulletin: nulle() },
            ij_subrogees_brutes: nulle(),
            ij_subrogees_nettes: nulle(),
            ij_subrogees_jours: nulle(),
            assiette_pas: nulle(),
            heures: Heures::ZERO,
            jours_maintenus: std::collections::BTreeSet::new(),
            avis: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ComplementsDUnArret {
    pub premier: Jour,
    pub loi: Montant,
    pub convention: Montant,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HorsDuNet {
    pub retire: Montant,
    pub ij_nettes: Montant,
    pub ij_nettes_hors_bulletin: Montant,
}

/// Ce qu'il faut pour reconstituer une garantie nette : la part du salaire retiree et son pourcentage, suite par suite
/// de jours ; les indemnites nettes que le salarie percoit hors du bulletin (sans subrogation) et celles des jours que le
/// texte n'indemnise pas.
#[derive(Debug, Clone, PartialEq)]
pub struct AuNet {
    pub texte: String,
    pub selon: droit::avis::Selon,
    pub net: bool,
    pub plafond_net: PlafondNet,
    pub parts: Vec<(Montant, Coefficient)>,
    pub ij_nettes_hors_bulletin: Montant,
    pub ij_nettes_hors_garantie: Montant,
    pub complement_brut: Montant,
    /// Les jours des suites d'un texte en net dont la garantie brute depasse les indemnites brutes, hors des jours que la
    /// loi maintient deja (`lignes`). Hors de `DuMois::jours_maintenus`, ils reduisent le plafond de la paie ; ils sont
    /// maintenus quand le complement net que le calcul reconstitue est positif (`au_net`, `Reconstitue::maintenus` ;
    /// BOSS, assiette generale, § 820 et 850).
    pub jours: std::collections::BTreeSet<Jour>,
}

/// Les indemnites d'un jour d'un arret, lues sur l'arret (`ij_brute`, `ij_nette`, et pour un accident du travail au-dela
/// du vingt-huitieme jour, `ij_brute_majoree`, `ij_nette_majoree`) : un jour a son montant par jour, brut et net.
fn ij_du_jour(imp: &ArretSaisi, majoree: bool) -> Option<(Par<Montant, Jours>, Par<Montant, Jours>)> {
    let (b, n) = if majoree { (&imp.ij_brute_majoree, &imp.ij_nette_majoree) } else { (&imp.ij_brute, &imp.ij_nette) };
    match (b.filter(|x| !x.est_nul()), n.filter(|y| !y.est_nul())) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => None,
    }
}

/// CE QUI SE RETIENT DES INDEMNITES D'UN ARRET, du premier de ses jours au dernier.
struct RetenuesDUnArret {
    revenu: RevenuDeRemplacement,
    au_debut: RetenuesDUnRevenuDeRemplacement,
    a_la_fin: RetenuesDUnRevenuDeRemplacement,
}

impl RetenuesDUnArret {
    fn de(origine: Origine, arret: &Periode) -> R<RetenuesDUnArret> {
        let revenu = RevenuDeRemplacement::d_un_arret(origine);
        let au = |j: Jour| droit::grammaire::calculs()?.retenues_d_un_revenu_de_remplacement(revenu, j);
        Ok(RetenuesDUnArret { revenu, au_debut: au(arret.debut())?, a_la_fin: au(arret.fin())? })
    }

    /// Le net d'un jour : celui de la case, au taux de ce jour-la quand la loi le change pendant l'arret.
    fn nette(&self, brute: Par<Montant, Jours>, dite: Par<Montant, Jours>, jour: Jour) -> R<Par<Montant, Jours>> {
        let un_seul_taux = self.au_debut.total() == self.a_la_fin.total();
        if un_seul_taux || ![&self.au_debut, &self.a_la_fin].iter().any(|r| r.nette(brute) == dite) {
            return Ok(dite);
        }
        Ok(droit::grammaire::calculs()?.retenues_d_un_revenu_de_remplacement(self.revenu, jour)?.nette(brute))
    }
}

fn jours_de_la_caisse(origine: Origine) -> R<(Duree<EnJours>, Option<Duree<EnJours>>)> {
    let ij = &droit::grammaire::calculs()?.mesures.indemnites_journalieres;
    let d_un_accident = ij.debut_accident.rang.duree();
    Ok(match origine {
        Origine::AccidentDuTravail | Origine::MaladieProfessionnelle | Origine::Trajet => (d_un_accident, Some(ij.majoration_d_un_accident.rang.duree())),
        Origine::Maladie => (ij.debut_maladie.rang.duree(), None),
        Origine::Maternite | Origine::Adoption | Origine::DeuilDEnfant => (Duree::UN_JOUR, None),
    })
}

/// Le rang du jour `j` dans l'`arret`, son premier jour etant le premier.
fn rang(arret: &Periode, j: &Jour) -> Duree<EnJours> {
    Duree::du_au(&arret.debut(), j)
}

/// Une suite de jours d'absence du mois au meme pourcentage : sa periode et son pourcentage.
fn suites(taux: &[Coefficient], arret: &Periode, absence: &Periode) -> R<Vec<(Periode, Coefficient)>> {
    let mut out: Vec<(Periode, Coefficient)> = Vec::new();
    for (j, x) in arret.jours().zip(taux) {
        if !absence.contient(&j) {
            continue;
        }
        match out.last_mut() {
            Some((s, f)) if *f == *x && s.fin().lendemain()? == j => *s = Periode::du_au(s.debut(), j)?,
            _ => out.push((Periode::du_jour(j), *x)),
        }
    }
    Ok(out)
}

/// La part du salaire du mois que les jours `absents` retirent : les heures et le taux de la retenue du bulletin
/// (`imprevus::MoisDuContrat::heures_d_absence`, `taux_de_l_heure`), la garantie part de ce que le bulletin retire. Les
/// suites d'un arret dans le mois se suivent depuis le jour `depuis` : les heures d'une suite sont celles de ce jour a sa
/// fin, moins `deja`, celles des suites d'avant ; arrondies ainsi, elles font ensemble les heures de la retenue du bulletin.
fn retenue(m: &crate::imprevus::MoisDuContrat, taux_horaire: Par<Montant, Heures>, depuis: Jour, suite: &Periode, deja: &mut Heures) -> R<(Montant, Heures)> {
    let jusque_la = m.heures_d_absence(&Periode::du_au(depuis, suite.fin())?)?;
    let heures = jusque_la - *deja;
    *deja = jusque_la;
    Ok((heures * taux_horaire, heures))
}

/// Ce que la suite de jours `suite` retire a la periode `m`, et a toutes les `periodes` du mois, chacune a son taux.
fn retenues_de_la_suite(m: &crate::imprevus::MoisDuContrat, periodes: &[crate::imprevus::MoisDuContrat], suite: &Periode) -> R<(Montant, Montant)> {
    let (mut sienne, mut tout) = (nulle::<Montant>(), nulle::<Montant>());
    for p in periodes {
        let (Some(jours), Some(taux)) = (suite.croise(&p.presence), p.taux_de_l_heure()) else { continue };
        let retiree = p.heures_d_absence(&jours)? * taux;
        tout += retiree;
        if p.presence == m.presence {
            sienne += retiree;
        }
    }
    Ok((sienne, tout))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn ajouter(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, imp: &ArretSaisi, nat: &Nature, mois: Mois, m: &crate::imprevus::MoisDuContrat, periodes: &[crate::imprevus::MoisDuContrat], verse_le: &dyn Fn() -> R<Jour>, out: &mut DuMois) -> R<()> {
    let Some(dr) = droits(ctx, compagnie, imp, nat)? else { return Ok(()) };
    out.avis.extend(dr.sur_l_anciennete.iter().cloned());
    let arret = crate::imprevus::absence_d_arret(imp)?;
    let absence = arret.as_ref().and_then(|a| a.croise(&m.presence));
    let retire = match (&absence, m.taux_de_l_heure()) {
        (Some(absence), Some(taux)) => m.heures_d_absence(absence)? * taux,
        _ => nulle(),
    };
    if !dr.du() {
        out.hors_du_net.retire += retire;
        for d in std::iter::once(&dr.loi).chain(&dr.convention) {
            if let Droit::PasDu(r) = d {
                out.avis.push(Avis::info(dit!("Pas de maintien de salaire pour cet arrêt : {}.", r.dit()), r));
            }
        }
        return Ok(());
    }
    let (Some(arret), Some(absence)) = (arret, absence) else { return Ok(()) };
    // L'arret dans le mois entier : lui-meme, quand rien ne coupe le mois.
    let toute = match (periodes.first(), periodes.last()) {
        (Some(p), Some(d)) => arret.croise(&Periode::du_au(p.presence.debut(), d.presence.fin())?),
        _ => None,
    };
    let Some(toute) = toute else { return Ok(()) };
    let subroge = imp.subrogation == Some(droit::arrets::SubrogationDeLArret::Oui);
    let calculs = droit::grammaire::calculs()?;
    let rij = &calculs.mesures.indemnites_journalieres;
    let (pas_jours, pas_accident) = (rij.pas_maladie.jours, &rij.pas_accident);

    let mut garanties = Vec::new();
    for t in [Texte::Loi, Texte::Convention] {
        let Some(r) = dr.regime(t) else { continue };
        let deja = deja_indemnises(r, arret.debut(), imp.jours_deja_indemnises, &arrets_indemnises(ctx, compagnie, imp, nat, t)?, mois)?;
        garanties.push((t, r, deja, taux_des_jours(r, &arret, deja)?));
    }
    let garanti = garanties.iter().any(|(.., taux)| arret.jours().zip(taux).any(|(j, f)| absence.contient(&j) && *f > Coefficient::ZERO));

    // Les indemnites de la caisse, jour par jour du mois (rang depuis le premier jour d'absence).
    let ij = match indemnites_des_jours(imp, dr.origine, &arret, &toute)? {
        Ok(ij) => ij,
        Err(_) if !garanti && !subroge => arret.jours().map(|_| None).collect(),
        Err(majoree) => {
            out.hors_du_net.retire += retire;
            let lesquelles = if majoree { " majorées" } else { "" };
            let selon = match (dr.origine, garanties.first()) {
                (Origine::Maternite | Origine::Adoption | Origine::DeuilDEnfant, Some((_, r, ..))) => droit::avis::Selon::from(&r.selon),
                _ => droit::avis::Selon::from(&droit::avis::textes()?.indemnites_deduites),
            };
            let detail = match subroge || garanties.iter().any(|(_, r, ..)| r.subrogation.vraie()) {
                true => detail!("Sans leur montant, cette paie retire l'absence. Le salaire maintenu, et les indemnités que la caisse verse à la compagnie, restent dus au salarié."),
                false => detail!("Le complément se calcule après elles : sans leur montant, cette paie retire l'absence et ne verse pas de complément."),
            };
            out.avis.push(
                Avis::avertir(
                    dit!("Pas de maintien de salaire pour l'arrêt du {} au {} : dites ses indemnités journalières{}.", arret.debut().jj_mm_aaaa(), arret.fin().jj_mm_aaaa(), lesquelles),
                    selon,
                )
                .en_detail(detail),
            );
            return Ok(());
        }
    };
    let ij_de = |p: &Periode| -> (Montant, Montant) {
        let (mut sb, mut sn) = (nulle::<Montant>(), nulle::<Montant>());
        for (j, v) in arret.jours().zip(&ij) {
            if let (true, Some((x, y))) = (p.contient(&j), v) {
                sb += *x;
                sn += *y;
            }
        }
        (sb, sn)
    };

    // La subrogation : les indemnites des jours qu'elle couvre passent par le bulletin.
    let (mut sb, mut sn) = (nulle::<Montant>(), nulle::<Montant>());
    if subroge {
        if let Some(sub) = &imp.periode_de_subrogation {
            for (j, v) in arret.jours().zip(&ij) {
                if !sub.contient(&j) || !absence.contient(&j) {
                    continue;
                }
                if let Some((x, y)) = *v {
                    sb += x;
                    sn += y;
                    out.ij_subrogees_jours += Jours::UN;
                    let deductible = calculs.retenues_d_un_revenu_de_remplacement(RevenuDeRemplacement::d_un_arret(dr.origine), j)?.csg_deductible;
                    let imposable = x * (Coefficient::UN - deductible.en_coefficient());
                    out.assiette_pas += match dr.origine {
                        Origine::Maladie if rang(&arret, &j) <= pas_jours => imposable,
                        Origine::Maladie => nulle(),
                        Origine::Maternite | Origine::Adoption | Origine::DeuilDEnfant => imposable,
                        Origine::AccidentDuTravail | Origine::MaladieProfessionnelle | Origine::Trajet => pas_accident.de(imposable, verse_le()?),
                    };
                }
            }
        }
    }
    out.ij_subrogees_brutes += sb;
    out.ij_subrogees_nettes += sn;

    // Chaque texte, suite par suite : la garantie, et le complement apres deduction des indemnites.
    let mut heures_max = Heures::ZERO;
    let vers_le_net = dr.regime(Texte::Convention).is_some_and(|r| r.base == Base::Net || r.plafond_net.vraie());
    let mut en_brut = ComplementsDUnArret { premier: arret.debut(), loi: nulle(), convention: nulle() };
    for (t, r, deja, taux) in garanties {
        let (mut complement, mut garantie, mut deduit) = (nulle::<Montant>(), nulle::<Montant>(), nulle::<Montant>());
        let mut parts = Vec::new();
        let mut hors_garantie = nulle::<Montant>();
        // Les indemnites nettes que la periode compte pour une autre (positives), ou qu'une autre compte pour elle.
        let mut nettes_reportees = nulle::<Montant>();
        let mut heures = Heures::ZERO;
        // Une garantie en net se reconstitue sur le mois, par le calcul de la paie (`au_net`) : les jours de ses suites ne
        // sont maintenus que si le complement net qu'elle y verse est positif (`AuNet::jours`).
        let en_net = matches!(t, Texte::Convention) && r.base == Base::Net;
        let mut jours_au_net = std::collections::BTreeSet::new();
        // L'absence du mois est d'un seul tenant (`arret.croise`), et ses suites la couvrent jour apres jour (`suites`).
        let mut heures_d_avant = Heures::ZERO;
        let entieres = suites(&taux, &arret, &toute)?;
        for (s, f) in suites(&taux, &arret, &absence)? {
            // Une periode sans aucune heure de travail n'a rien a garantir ; ses indemnites, elles, comptent.
            let (x, h) = match m.taux_de_l_heure() {
                Some(t) => retenue(m, t, absence.debut(), &s, &mut heures_d_avant)?,
                None => (nulle(), Heures::ZERO),
            };
            let (ib_des_jours, inet) = ij_de(&s);
            // La suite entiere, dans tout le mois : ses indemnites se partagent comme ce que ses periodes retirent.
            let (mut ib, mut inet_partagee) = (ib_des_jours, inet);
            let mut maintenue = x * f > ib;
            if let Some((entiere, _)) = entieres.iter().find(|(e, _)| m.une_periode && e.contient(&s.debut())) {
                let (sienne, tout) = retenues_de_la_suite(m, periodes, entiere)?;
                if let Some(en_tout) = NonNul::de(tout) {
                    let (b, n) = ij_de(entiere);
                    let partage = droit::grammaire::calculs()?.mesures.decisions.somme_partagee.prorata;
                    (ib, inet_partagee) = (partage.de(b, sienne, en_tout), partage.de(n, sienne, en_tout));
                    maintenue = tout * f > b;
                }
            }
            parts.push((x, f));
            if f > Coefficient::ZERO {
                let gs = x * f;
                garantie += gs;
                deduit += ib;
                // Les jours d'une suite dont le complement brut est positif sont maintenus (`DuMois::jours_maintenus`) ;
                // d'un texte en net, ils le sont si le complement net du mois l'est aussi (`au_net`).
                if maintenue {
                    if en_net {
                        jours_au_net.extend(s.jours());
                    } else {
                        out.jours_maintenus.extend(s.jours());
                    }
                }
                complement += (gs - ib).max(nulle());
                nettes_reportees += inet_partagee - inet;
                heures += h;
            } else {
                hors_garantie += inet;
            }
        }
        let complement = complement.au_centime();
        heures_max = heures_max.max(heures);
        let deja_dit = match deja {
            d if d.nulle() => String::new(),
            d if d > Duree::UN_JOUR => format!(" ({} déjà indemnisés)", d),
            d => format!(" ({} déjà indemnisé)", d),
        };
        let calcul = if r.base == Base::Net {
            detail!("{}{}. Le net garanti se reconstitue à la paie.", dm::phrase(r), deja_dit)
        } else {
            detail!(
                "{}{}. Garanti ce mois : {}, moins {} d'indemnités journalières.",
                dm::phrase(r),
                deja_dit,
                socle::texte::euros(garantie),
                socle::texte::euros(deduit)
            )
        };
        let subrogee = if subroge { ", la compagnie subrogée" } else { "" };
        out.avis.push(
            Avis::info(dit!("Maintien de salaire {} pour l'arrêt du {} au {}{}.", t.dit(), arret.debut().jj_mm_aaaa(), arret.fin().jj_mm_aaaa(), subrogee), &r.selon)
                .en_detail(calcul),
        );
        match t {
            Texte::Loi if vers_le_net => out.loi += complement,
            Texte::Loi => en_brut.loi = complement,
            Texte::Convention if vers_le_net => {
                // Les sommes de la garantie nette, a zero avant sa premiere suite de jours.
                let a = out.au_net.get_or_insert_with(|| AuNet {
                    texte: r.texte.clone(),
                    selon: r.selon.clone(),
                    net: false,
                    plafond_net: PlafondNet::si(false),
                    parts: Vec::new(),
                    ij_nettes_hors_bulletin: nulle(),
                    ij_nettes_hors_garantie: nulle(),
                    complement_brut: nulle(),
                    jours: std::collections::BTreeSet::new(),
                });
                a.jours.extend(jours_au_net);
                a.texte = r.texte.clone();
                a.net |= r.base == Base::Net;
                a.plafond_net = PlafondNet::si(a.plafond_net.vraie() || r.plafond_net.vraie());
                a.parts.extend(parts);
                a.ij_nettes_hors_garantie += hors_garantie;
                a.ij_nettes_hors_bulletin += nettes_reportees;
                a.complement_brut += if r.base == Base::Brut { complement } else { nulle() };
            }
            Texte::Convention => en_brut.convention = complement,
        }
    }
    out.heures += heures_max;
    let (_, toutes) = ij_de(&absence);
    match out.au_net.as_mut().filter(|_| vers_le_net) {
        Some(a) => a.ij_nettes_hors_bulletin += toutes - sn,
        None => {
            out.hors_du_net.retire += retire;
            out.hors_du_net.ij_nettes += toutes;
            out.hors_du_net.ij_nettes_hors_bulletin += toutes - sn;
            out.en_brut.push(en_brut);
        }
    }
    Ok(())
}

/// Les indemnites de chaque jour de l'`arret` (ses jours d'absence) dans `absence` (ses jours dans le mois), en rang
/// depuis son premier jour (`None` : un jour que la caisse n'indemnise pas, ou hors du mois) ; `Err(majoree)` quand
/// l'arret ne dit pas celles d'un jour indemnise (`majoree` : seulement celles d'un accident du travail au-dela du
/// vingt-huitieme jour).
fn indemnites_des_jours(imp: &ArretSaisi, origine: Origine, arret: &Periode, absence: &Periode) -> R<Result<Vec<Option<(Montant, Montant)>>, bool>> {
    let (rang_caisse, rang_majore) = jours_de_la_caisse(origine)?;
    let retenues = RetenuesDUnArret::de(origine, arret)?;
    let (mut ij, mut manque, mut manque_majoree) = (Vec::new(), false, false);
    for j in arret.jours() {
        let i = rang(arret, &j);
        if !absence.contient(&j) || i < rang_caisse {
            ij.push(None);
            continue;
        }
        let majoree = rang_majore.is_some_and(|r| i >= r);
        let x = match ij_du_jour(imp, majoree) {
            Some((brute, dite)) => Some((Jours::UN * brute, Jours::UN * retenues.nette(brute, dite, j)?)),
            None => None,
        };
        if x.is_none() {
            if majoree {
                manque_majoree = true;
            } else {
                manque = true;
            }
        }
        ij.push(x);
    }
    Ok(if manque || manque_majoree { Err(manque_majoree && !manque) } else { Ok(ij) })
}

/// LE MONTANT DE PRINCIPE DES INDEMNITES D'UN ARRET, propose avant le releve de la caisse : par jour, brut et net de CSG et
/// CRDS (et, pour un accident du travail, de trajet ou une maladie professionnelle, le taux majore des le 29e jour), et la phrase qui le dit.
pub struct IjCalculee {
    pub brute: Par<Montant, Jours>,
    pub nette: Par<Montant, Jours>,
    pub majorees: Option<(Par<Montant, Jours>, Par<Montant, Jours>)>,
    pub phrase: String,
}

/// Ce que l'arret propose : le montant de principe calcule, ou la phrase qui dit de le lire sur le releve de la CPAM.
pub enum IjDePrincipe {
    Calculee(IjCalculee),
    AuReleve(String),
}

const IJ_AU_RELEVE: &str = "Le montant d'un jour se lit sur le relevé de la CPAM.";
const IJ_A_VERIFIER: &str = "quand le relevé CPAM arrive, vérifiez le montant et corrigez-le s'il diffère.";

pub fn ij_de_principe(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, imp: &ArretSaisi) -> R<IjDePrincipe> {
    use IjDePrincipe::AuReleve;
    let calculs = droit::grammaire::calculs()?;
    let regles = &calculs.mesures.indemnites_journalieres;
    let premier = crate::imprevus::premier_jour_d_arret(imp)?;
    let Some(origine) = origine(imp)? else { return Ok(AuReleve(IJ_AU_RELEVE.to_string())) };
    let retenues = calculs.retenues_d_un_revenu_de_remplacement(RevenuDeRemplacement::d_un_arret(origine), premier)?;
    let veille = premier.mois_civil().premier_jour().veille()?;
    let salarie = imp.salarie.clone();
    // Le brut que l'employeur a verse au salarie un mois, ses paies validees et importees (`conges::brut_verse`) ; sans
    // paie, ou d'une paie reprise qui ne dit pas son brut, rien ne se propose. Le panier de l'arret porte les mois que
    // chaque montant nomme (`variables::panier`).
    let panier = |lus: std::collections::BTreeSet<Mois>| -> R<crate::variables::VariablesDUnePaie> { Ok(crate::variables::panier(ctx, compagnie, &ctx.fiche_de(&salarie)?.id, lus)) };
    let paie = |v: &crate::variables::VariablesDUnePaie, mois: Mois| -> R<Result<Montant, IjDePrincipe>> {
        Ok(match crate::conges::brut_verse(v, mois)? {
            Some(brut) if brut > Brut::ZERO => Ok(brut.montant()),
            Some(_) => Err(AuReleve(format!("Le montant d'un jour se lit sur le relevé de la CPAM : aucune paie en {}.", mois.libelle(Graphie::Accentuee)))),
            None => Err(AuReleve(format!("Le montant d'un jour se lit sur le relevé de la CPAM : {}.", crate::conges::brut_non_dit(mois)))),
        })
    };
    let trois_paies = |veille: &Jour, p: &Principe| -> R<Result<Vec<Montant>, IjDePrincipe>> {
        let (mut lus, mut jour) = (Vec::new(), veille.clone());
        for _ in 0..p.salaire_journalier.paies.combien() {
            let mois = jour.mois_civil();
            lus.push(mois);
            jour = mois.premier_jour().veille()?;
        }
        let v = panier(lus.iter().copied().collect())?;
        let mut bruts = Vec::new();
        for mois in lus {
            match paie(&v, mois)? {
                Ok(b) => bruts.push(b),
                Err(au_releve) => return Ok(Err(au_releve)),
            }
        }
        Ok(Ok(bruts))
    };
    match origine {
        Origine::Maladie => {
            let p = &regles.principe;
            // Le SMIC du plafond, au bareme de son annee : sans lui, rien ne se propose.
            let smic = match droit::contexte::smic(&veille) {
                Ok(s) => s,
                Err(pourquoi) => return Ok(AuReleve(format!("Le montant d'un jour se lit sur le relevé de la CPAM : {}", pourquoi.phrase))),
            };
            let bruts = match trois_paies(&veille, p)? {
                Ok(b) => b,
                Err(au_releve) => return Ok(au_releve),
            };
            let brute = montant_de_principe(&bruts, smic, p)?;
            Ok(IjDePrincipe::Calculee(IjCalculee {
                brute,
                nette: retenues.nette(brute),
                majorees: None,
                phrase: format!("Montant de principe ({} du salaire journalier des {} derniers mois) : {}", p.indemnite.part, p.salaire_journalier.paies.combien(), IJ_A_VERIFIER),
            }))
        }
        Origine::AccidentDuTravail | Origine::Trajet | Origine::MaladieProfessionnelle => {
            let p = &regles.principe_accident;
            let accident = match imp.date_accident {
                Some(x) => x,
                None => return Ok(AuReleve(IJ_AU_RELEVE.to_string())),
            };
            if accident < p.plafond.depuis {
                return Ok(AuReleve(IJ_AU_RELEVE.to_string()));
            }
            let annuel = match ctx.plafond_securite_sociale(premier.annee()) {
                Ok(pss) => pss.annuel(),
                Err(pourquoi) => return Ok(AuReleve(format!("Le montant d'un jour se lit sur le relevé de la CPAM : {}", pourquoi.phrase))),
            };
            let mois = veille.mois_civil();
            let brut = match paie(&panier(std::iter::once(mois).collect())?, mois)? {
                Ok(b) => b,
                Err(au_releve) => return Ok(au_releve),
            };
            let (brute, majoree) = montants_d_accident(brut, annuel, regles)?;
            Ok(IjDePrincipe::Calculee(IjCalculee {
                brute,
                nette: retenues.nette(brute),
                majorees: Some((majoree, retenues.nette(majoree))),
                phrase: format!(
                    "Montant de principe ({} % du salaire journalier du mois précédent, {} % dès le {} jour) : {}",
                    socle::texte::virgule(p.indemnite.part), socle::texte::virgule(regles.majoration_d_un_accident.part), regles.majoration_d_un_accident.rang, IJ_A_VERIFIER
                ),
            }))
        }
        Origine::Maternite | Origine::Adoption | Origine::DeuilDEnfant => {
            let p = &regles.principe;
            let plafond = match ctx.plafond_securite_sociale(veille.annee()) {
                Ok(pss) => pss.mensuel(),
                Err(pourquoi) => return Ok(AuReleve(format!("Le montant d'un jour se lit sur le relevé de la CPAM : {}", pourquoi.phrase))),
            };
            let bruts = match trois_paies(&veille, p)? {
                Ok(b) => b,
                Err(au_releve) => return Ok(au_releve),
            };
            let journalier = au_plafond(&bruts, plafond.montant(), p);
            let brute = (journalier - journalier.fois_taux(regles.principe_accident.taux_forfaitaire.taux)).au_centime();
            Ok(IjDePrincipe::Calculee(IjCalculee {
                brute,
                nette: retenues.nette(brute),
                majorees: None,
                phrase: format!("Montant de principe (le salaire journalier des {} derniers mois, moins {} %) : {}", p.salaire_journalier.paies.combien(), socle::texte::virgule(regles.principe_accident.taux_forfaitaire.taux), IJ_A_VERIFIER),
            }))
        }
    }
}

/// L'indemnite brute d'un jour de maladie, des paies `bruts`, au SMIC horaire du plafond.
fn montant_de_principe(bruts: &[Montant], smic: Par<Smic, Heures>, p: &Principe) -> R<Par<Montant, Jours>> {
    let plafond = p.plafond_du_mois(smic)?;
    Ok(p.indemnite_d_un_jour(au_plafond(bruts, plafond, p), plafond))
}

fn au_plafond(bruts: &[Montant], plafond: Montant, p: &Principe) -> Par<Montant, Jours> {
    let total = bruts.iter().fold(Montant::ZERO, |t, b| t + (*b).min(plafond));
    total.par(p.salaire_journalier.diviseur.nombre())
}

fn montants_d_accident(brut: Montant, pass: PlafondDeLaSecuriteSociale, ij: &IndemnitesDeLaCaisse) -> R<(Par<Montant, Jours>, Par<Montant, Jours>)> {
    let p = &ij.principe_accident;
    let journalier = brut.par(p.salaire_journalier.diviseur.nombre());
    let base = journalier.dans(pass.montant().fois_taux(p.plafond.part_du_plafond_annuel).au_centime());
    let gain_net = journalier - journalier.fois_taux(p.taux_forfaitaire.taux);
    let au_taux = |part: socle::grandeurs::Taux| base.fois_taux(part).min(gain_net).au_centime();
    Ok((au_taux(p.indemnite.part), au_taux(ij.majoration_d_un_accident.part)))
}

pub fn lignes(dmois: &DuMois, arrets: &std::collections::BTreeSet<Jour>, mois: Mois, au: &droit::natures::AuMois) -> R<Vec<LignePaie>> {
    let mut out = Vec::new();
    let plancher = dmois.ij_subrogees_brutes.au_centime();
    let en_brut: Montant = dmois.en_brut.iter().map(|a| a.loi.max(a.convention)).sum();
    let (direct, en_brut) = (dmois.loi.au_centime(), en_brut.au_centime());
    let montant = direct + en_brut + plancher;
    if montant > nulle() || dmois.au_net.is_some() {
        let mut maintenus = dmois.jours_maintenus.clone();
        maintenus.extend(dmois.au_net.iter().flat_map(|a| a.jours.iter().copied()));
        let paiement = du_maintien(montant, dmois.heures.au_centieme(), dmois.ij_subrogees_jours, if maintenus.is_empty() { arrets } else { &maintenus })?;
        // Une somme, pas des heures de travail : les heures de l'absence restent celles de sa retenue (S21.G00.53).
        let reconstitution = dmois.au_net.as_ref().map(|a| {
            Box::new(Reconstitution {
                mois,
                au_net: AuNet {
                    ij_nettes_hors_bulletin: a.ij_nettes_hors_bulletin.au_centime(),
                    ij_nettes_hors_garantie: a.ij_nettes_hors_garantie.au_centime(),
                    complement_brut: a.complement_brut.au_centime(),
                    jours: a.jours.difference(&dmois.jours_maintenus).copied().collect(),
                    ..a.clone()
                },
                complement_direct: direct,
                en_brut,
                hors_du_net: HorsDuNet {
                    retire: dmois.hors_du_net.retire,
                    ij_nettes: dmois.hors_du_net.ij_nettes.au_centime(),
                    ij_nettes_hors_bulletin: dmois.hors_du_net.ij_nettes_hors_bulletin.au_centime(),
                },
                plancher,
                arrets: arrets.clone(),
            })
        });
        out.push(LignePaie::Maintien(Maintien { rubrique: MAINTIEN_SALAIRE, paiement, reconstitution }));
    }
    // Le montant d'un jour des indemnites subrogees : leur somme sur leurs jours ; aucune ligne sans jour subroge.
    let nettes = dmois.ij_subrogees_nettes.au_centime();
    if let Some(n) = NonNul::de(dmois.ij_subrogees_jours) {
        let (jours, brute, nette) = (n.grandeur(), plancher.par(n), nettes.par(n));
        out.push(LignePaie::IndemniteJournaliere(IndemniteJournaliere { rubrique: IJ_BRUTES, jours, taux: sans_zero(brute), assiette_pas: None }));
        out.push(LignePaie::ij_nettes(au, jours, sans_zero(nette), dmois.assiette_pas.au_centime()));
    }
    Ok(out)
}

fn du_maintien(montant: Montant, heures: Heures, indemnises: Jours, jours: &std::collections::BTreeSet<Jour>) -> R<PaiementDeLigne> {
    en_heures(montant, heures)
        .or_else(|| en_jours(montant, indemnises))
        .or_else(|| en_jours(montant, Jours::du_compte(socle::compte::Compte::de(jours))))
        .ok_or_else(|| socle::refus!(socle::du_logiciel!("Un maintien de salaire se paie sans aucun jour d'arrêt.")))
}

fn en_heures(montant: Montant, heures: Heures) -> Option<PaiementDeLigne> {
    NonNul::de(heures).filter(|_| heures > Heures::ZERO).map(|h| PaiementDeLigne::Heures(heures, sans_zero(montant.par(h))))
}

fn en_jours(montant: Montant, jours: Jours) -> Option<PaiementDeLigne> {
    NonNul::de(jours).map(|j| PaiementDeLigne::Jours(jours, sans_zero(montant.par(j))))
}

/// LA LIGNE DU MAINTIEN GARANTI EN NET : ce qu'il faut pour le reconstituer (`au_net`) -- le mois, la garantie, le
/// complement de la loi en brut et les indemnites subrogees qu'il avance ; les jours d'arret du mois.
#[derive(Debug, Clone, PartialEq)]
pub struct Reconstitution {
    pub mois: Mois,
    pub au_net: AuNet,
    pub complement_direct: Montant,
    pub en_brut: Montant,
    pub hors_du_net: HorsDuNet,
    pub plancher: Montant,
    /// Les jours d'arret du mois : le net de reference, celui du mois « s'il avait continue de travailler » (3090, 11.2),
    /// se calcule sans eux parmi les jours sans remuneration (`au_net`), donc sur le plafond entier qu'ils auraient
    /// laisse ; il ne depend pas de ce que la reconstitution decide de leur maintien.
    pub arrets: std::collections::BTreeSet<Jour>,
}

// ------------------------------------------------------------------ le net reconstitue

/// CE QU'UNE RECONSTITUTION DONNE A LA PAIE (`au_net`) : le montant de la ligne du maintien, l'avis qui le dit, et les
/// jours d'un texte en net que son complement maintient (`AuNet::jours`, quand il est positif ; aucun sinon).
#[derive(Debug, Clone)]
pub struct Reconstitue {
    pub montant: Montant,
    pub avis: Avis,
    pub maintenus: std::collections::BTreeSet<Jour>,
}

/// Le nombre de calculs de la paie qu'une reconstitution s'autorise.
const ESSAIS: usize = 40;

pub fn au_net(
    lignes: &[LignePaie],
    paie: &mut dyn FnMut(Vec<LignePaie>, &std::collections::BTreeSet<Jour>) -> R<crate::calcul::Paie>,
) -> R<Option<Reconstitue>> {
    let Some((i, spec)) = lignes.iter().enumerate().find_map(|(i, l)| l.reconstitution().map(|s| (i, s.clone()))) else { return Ok(None) };
    let (plancher, direct, complement_brut) = (spec.plancher, spec.complement_direct, spec.au_net.complement_brut);
    let (hors_bulletin, hors_garantie) = (spec.au_net.ij_nettes_hors_bulletin, spec.au_net.ij_nettes_hors_garantie);
    let parts = spec.au_net.parts.clone();
    let avec = |montant: Option<Montant>| -> R<Vec<LignePaie>> {
        let mut out = Vec::new();
        for (k, l) in lignes.iter().enumerate() {
            if k == i {
                if let Some(m) = montant {
                    out.extend(avec_le_montant(std::slice::from_ref(l), m)?);
                }
                continue;
            }
            if montant.is_none() && l.est_indemnite_journaliere() {
                continue;
            }
            out.push(l.clone());
        }
        Ok(out)
    };
    let sans_absence: Vec<LignePaie> = avec(None)?.into_iter().filter(|l| !l.est_retenue_arret()).collect();
    let net0 = paie(sans_absence, &spec.arrets)?.net_a_payer.montant();
    let net_abs = paie(avec(None)?, &spec.arrets)?.net_a_payer.montant();
    let aucun = std::collections::BTreeSet::new();
    let autres = spec.hors_du_net;
    let retire = parts.iter().map(|p| p.0).sum::<Montant>() + autres.retire;
    let perdu = net0 - net_abs;
    let (calculs, en_tout) = (droit::grammaire::calculs()?, NonNul::de(retire).filter(|_| retire > nulle()));
    let du_net_perdu = |brut: Montant, en_tout: NonNul<Montant>| calculs.mesures.decisions.somme_partagee.prorata.de(perdu, brut, en_tout);
    let net_plein = match en_tout.filter(|_| autres.retire > nulle()) {
        Some(en_tout) => net0 - du_net_perdu(autres.retire, en_tout) + autres.ij_nettes,
        None => net0 + autres.ij_nettes,
    };
    let cible = if spec.au_net.net {
        let mut c = net_abs + hors_garantie + autres.ij_nettes;
        if let Some(en_tout) = en_tout {
            for (x, f) in &parts {
                c += du_net_perdu(*x, en_tout) * *f;
            }
        }
        Some(c.au_centime())
    } else {
        None
    };
    let mut calculs = 2usize;
    let mut recu = |a: Montant, calculs: &mut usize| -> R<Montant> {
        *calculs += 1;
        Ok(paie(avec(Some(a))?, &aucun)?.net_a_payer.montant() + hors_bulletin + autres.ij_nettes_hors_bulletin)
    };
    let resoudre = |cible: Montant, recu: &mut dyn FnMut(Montant, &mut usize) -> R<Montant>, calculs: &mut usize| -> R<Option<Montant>> {
        let (mut lo, mut flo) = (plancher, recu(plancher, calculs)? - cible);
        if flo >= -Montant::UN_CENTIME {
            return Ok(Some(plancher));
        }
        let mut hi = plancher + (cible - (flo + cible)).max(Montant::UN_EURO);
        hi += hi - plancher;
        let mut fhi = recu(hi, calculs)? - cible;
        while fhi < nulle() && *calculs < ESSAIS {
            lo = hi;
            flo = fhi;
            hi += hi;
            fhi = recu(hi, calculs)? - cible;
        }
        while *calculs < ESSAIS {
            let a = Montant::prochain_essai((lo, flo), (hi, fhi));
            let fa = recu(a, calculs)? - cible;
            if fa.abs() <= Montant::UN_CENTIME {
                return Ok(Some(a));
            }
            if fa < nulle() {
                lo = a;
                flo = fa;
            } else {
                hi = a;
                fhi = fa;
            }
            if hi - lo <= Montant::UN_CENTIME {
                return Ok(Some(if fhi.abs() <= flo.abs() { hi } else { lo }));
            }
        }
        Ok(None)
    };
    let texte = spec.au_net.texte.clone();
    let mois = spec.mois.libelle(Graphie::Accentuee);
    let echec = || {
        socle::refus!(
            socle::du_logiciel!("Le maintien de {} ({}) ne se reconstitue pas au centime en {} calculs de la paie : la garantie en net n'est pas \
atteinte. Rien n'est calculé."),
            mois,
            texte,
            ESSAIS
        )
    };
    let (convention, phrase) = match cible {
        Some(c) => {
            let a = resoudre(c, &mut recu, &mut calculs)?.ok_or_else(echec)?;
            (a, format!("garantit {} net ce mois", socle::texte::euros(c)))
        }
        None => {
            let a = complement_brut + plancher;
            let r = recu(a, &mut calculs)?;
            if r > net_plein {
                let a = resoudre(net_plein, &mut recu, &mut calculs)?.ok_or_else(echec)?;
                (a, format!("ne dépasse pas le net qu'il aurait perçu, {}", socle::texte::euros(net_plein)))
            } else {
                (a, format!("garantit {} brut, sous le net qu'il aurait perçu", socle::texte::euros(complement_brut)))
            }
        }
    };
    let loi = direct + plancher;
    let retenu = convention.max(loi);
    // Les jours d'un texte en net sont maintenus quand il verse plus que les indemnites subrogees qu'il avance.
    let maintenus = if spec.au_net.net && convention > plancher { spec.au_net.jours.clone() } else { std::collections::BTreeSet::new() };
    let plus = if retenu > convention { " La loi donne plus : c'est elle qui est payée." } else { "" };
    let reste = if spec.en_brut > nulle() { format!(" S'y ajoutent {} brut pour ses autres arrêts.", socle::texte::euros(spec.en_brut)) } else { String::new() };
    let avis = Avis::info(dit!("Maintien de {} : {} {}.", mois, texte, phrase), &spec.au_net.selon)
        .en_detail(detail!("Reconstitué au centime en {} calculs de la paie.{}{}", calculs, plus, reste));
    Ok(Some(Reconstitue { montant: retenu + spec.en_brut, avis, maintenus }))
}

/// Les lignes d'un engagement, la ligne du maintien portee a `montant` (le resultat de `au_net`).
pub fn avec_le_montant(lignes: &[LignePaie], montant: Montant) -> R<Vec<LignePaie>> {
    lignes
        .iter()
        .map(|l| Ok(match l {
            LignePaie::Maintien(Maintien { rubrique, paiement, reconstitution: Some(_) }) => {
                let paiement = match *paiement {
                    PaiementDeLigne::Heures(q, _) => en_heures(montant, q),
                    PaiementDeLigne::Jours(q, _) => en_jours(montant, q),
                    _ => None,
                };
                let paiement = paiement.ok_or_else(|| socle::refus!(socle::du_logiciel!("La ligne du maintien de salaire ne se paie ni en heures ni en jours.")))?;
                LignePaie::Maintien(Maintien { rubrique: rubrique.clone(), paiement, reconstitution: None })
            }
            autre => autre.clone(),
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CSS R323-5 : « la moitié du revenu d'activité antérieur » ; R323-4, 1° : « 1/91,25 du montant des trois dernières
    /// paies », chacune « dans la limite d'un plafond égal à 1,4 fois le salaire minimum de croissance [...] calculé pour un
    /// mois » ; net de la CSG à 6,2 % (L136-8, II, 1°, b) et de la CRDS à 0,5 % (ordonnance n° 96-50, art. 14, I, et 19)
    /// (`atelier/reference/sources/code-de-la-securite-sociale/articles-20261103.md`, `ordonnance-96-50-crds/`).
    /// L'accident du travail : R433-1 et R433-3, 60 % puis 80 % du salaire journalier ; R433-4, 1°, « 1/30,42 du montant
    /// de la paye du mois civil antérieur », l'indemnité au plus le gain journalier net du taux forfaitaire de R331-5, fixé
    /// « à 21 % » (`arrete-2013-taux-forfaitaire-r331-5/`) ; R433-2, le salaire journalier pris au plus à 0,226 % du
    /// plafond annuel, soit 65,17 et 86,90 € au plus en 2026 (`accident-du-travail/ameli-reglementation-atmp-1er-novembre-2026-20261030.md`).
    #[test]
    fn l_indemnite_de_principe_est_la_fraction_du_salaire_journalier_plafonne() {
        let calculs = droit::grammaire::calculs().unwrap();
        let ij = &calculs.mesures.indemnites_journalieres;
        let p = &ij.principe;
        let m = |t: &str| socle::grandeurs::lu::en_texte::<Montant>(t).unwrap();
        let j = |t: &str| socle::grandeurs::lu::en_texte::<Par<Montant, Jours>>(t).unwrap();
        let smic = socle::grandeurs::lu::en_texte::<Par<Smic, Heures>>("12.02").unwrap();
        let sous = montant_de_principe(&[m("2487.39"); 3], smic, p).unwrap();
        assert_eq!((sous, calculs.retenues_d_un_revenu_de_remplacement(RevenuDeRemplacement::Accident, ij.principe_accident.plafond.depuis).unwrap().nette(sous)), (j("40.89"), j("38.15")));
        // 4 000 par mois : chaque paie retenue au plafond.
        assert_eq!(montant_de_principe(&[m("4000"); 3], smic, p).unwrap(), j("41.95"));
        let pass = m("48060");
        // 2 487,39 : 81,77 par jour ; 60 % = 49,06 ; 80 % = 65,41, ramené au gain net de 79 % = 64,60.
        assert_eq!(montants_d_accident(m("2487.39"), pass, ij).unwrap(), (j("49.06"), j("64.60")));
        // 5 000 : le salaire journalier pris au plafond, 108,62.
        assert_eq!(montants_d_accident(m("5000"), pass, ij).unwrap(), (j("65.17"), j("86.90")));
    }

    #[test]
    fn le_mois_paie_le_plus_favorable_de_la_loi_et_de_la_convention() {
        let j = |t: &str| socle::grandeurs::lu::en_texte::<Montant>(t).unwrap();
        let montant = |loi: u32, conv: u32, ij: u32| {
            let premier: Jour = socle::forme::lire_texte("\"2026-03-02\"", "le jour du test").unwrap();
            let m = DuMois {
                en_brut: vec![ComplementsDUnArret { premier, loi: j(&loi.to_string()), convention: j(&conv.to_string()) }],
                ij_subrogees_brutes: j(&ij.to_string()),
                ij_subrogees_jours: if ij > 0 { socle::grandeurs::lu::en_texte::<Jours>("10").unwrap() } else { Jours::ZERO },
                ..DuMois::vide()
            };
            let au = droit::natures::NatureDeContrat::Cdi.proprietes().unwrap().au_mois().unwrap();
            let l = lignes(&m, &std::collections::BTreeSet::from([premier]), socle::forme::lire_texte("\"2026-03\"", "le mois du test").unwrap(), &au).unwrap();
            l[0].paiement(droit::catalogue::Unite::Forfait).unwrap().montant()
        };
        let par_unite = |euros: u32| j(&euros.to_string());
        assert_eq!(montant(500, 300, 0), par_unite(500));
        assert_eq!(montant(300, 500, 0), par_unite(500));
        assert_eq!(montant(300, 500, 200), par_unite(700));
    }

    /// CSS R323-1, 1° : « le point de depart de l'indemnite journaliere [...] est le quatrieme jour de l'incapacite de
    /// travail » (`atelier/reference/sources/code-de-la-securite-sociale/articles-20261102.md`), et l'incapacite commence au
    /// jour que l'avis prescrit : travaille jusqu'au vendredi 06/03, arrete a partir du lundi 09/03, indemnise des le
    /// 12/03. Un accident du travail l'est des le premier jour qui suit l'arret du travail (L433-1).
    #[test]
    fn la_caisse_indemnise_des_le_quatrieme_jour_de_l_incapacite_prescrite() {
        let imp: ArretSaisi = socle::forme::lire_texte(r#"{"salarie": "X", "contrat_debut": "2026-01-01", "contrat_numero": null,
            "motif": "01", "dernier_jour_travaille": "2026-03-06", "debut": "2026-03-09", "fin_previsionnelle": "2026-03-20",
            "subrogation": null, "periode_de_subrogation": null, "reprise": null, "reprise_motif": null,
            "date_accident": null, "jours_deja_indemnises": null, "ij_brute": 40.89, "ij_nette": 38.15, "ij_brute_majoree": null,
            "ij_nette_majoree": null, "prolongations": [], "reprises": [], "saisi_le": "2026-03-09 10:00", "qui": "interface", "note": ""}"#,
            crate::imprevus::ILLISIBLE).unwrap();
        let arret = crate::imprevus::absence_d_arret(&imp).unwrap().unwrap();
        let premier_indemnise = |o: Origine| {
            let ij = indemnites_des_jours(&imp, o, &arret, &arret).unwrap().unwrap();
            arret.jours().nth(ij.iter().position(Option::is_some).unwrap()).unwrap().iso()
        };
        assert_eq!(premier_indemnise(Origine::Maladie), "2026-03-12");
        assert_eq!(premier_indemnise(Origine::AccidentDuTravail), "2026-03-09");
    }
}
