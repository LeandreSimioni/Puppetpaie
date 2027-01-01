use std::sync::{Arc, OnceLock};

use crate::contexte::IdSalarie;
use crate::cumul::{derniere_fin, fenetre_des_droits, jours_qui_allongent, position, Constantes, Declare, PeriodeIndemnisee, Position};
use crate::emplois::AnnexeChomage;
use crate::plafond::Pss;
use crate::permanents::Fondee;
use crate::source::{regles, Fondement};
use socle::conditions::DroitOuvert;
use socle::date::{Duree, EnJours, EnMois, Jour, Periode};
use socle::mois::Annee;
use socle::arrondi::Arrondi;
use socle::echec::R;
use socle::valeur_de_texte::{Borne, Diviseur, Fois, FractionDeTexte};
use socle::grandeurs::{Cachets, Coefficient, Heures, Jours, Montant, NonNul, Par, PlafondDeLaSecuriteSociale, SalaireDeReferenceDuChomage, Semaines, Smic, Taux};

#[derive(Debug, Clone)]
pub struct Allocation {
    pub affiliation: HeuresQuiOuvrentLeDroit,
    pub periode_de_reference: PeriodeDeReference,
    pub formation: HeuresDeFormation,
    pub enseignement: HeuresDEnseignement,
    pub cachet: CachetEnHeures,
    pub limite_mensuelle: LimiteMensuelle,
    pub jour_indemnise: JourIndemnise,
    pub arrets_qui_allongent: RegleDesAnnexes,
    pub annexe_appliquee: RegleDesAnnexes,
    pub au_dela_des_limites: RegleDesAnnexes,
    pub date_anniversaire: DateAnniversaire,
    pub aj_minimale: AjMinimale,
    pub viii: Formule,
    pub x: Formule,
    pub readmission: Readmission,
    pub limite_du_salaire: LimiteDuSalaire,
    pub plafond: PlafondDeLAllocation,
    pub activite_reprise: ActivitesReprises,
    pub participation: Participation,
    pub delai_d_attente: DelaiDAttente,
    pub arrondi: ArrondiDeLAllocation,
    pub franchise_conges: FranchiseDeConges,
    pub franchise_salaires: FranchiseDeSalaires,
    pub contributions: ContributionsSurLAllocation,
    pub indemnite_conges: IndemniteDeConges,
    pub paiement: PaiementDeLAllocation,
}

#[derive(Debug, Clone)]
pub struct ActivitesReprises {
    pub cumul: CumulDuSalaireEtDeLAllocation,
    pub viii: ActiviteReprise,
    pub x: ActiviteReprise,
}

regles! {
    /// Les textes de `allocation-intermittents.json`.
    pub struct TextesDeLAllocation {
        pub affiliation: Fondee,
        pub periode_de_reference: Fondee,
        pub formation: Fondee,
        pub enseignement: Fondee,
        pub cachet: Fondee,
        pub limite_mensuelle: Fondee,
        pub jour_indemnise: Fondee,
        pub arrets_qui_allongent: Fondee,
        pub annexe_appliquee: Fondee,
        pub au_dela_des_limites: Fondee,
        pub date_anniversaire: Fondee,
        pub aj_minimale: Fondee,
        #[serde(rename = "VIII")]
        pub viii: Fondee,
        #[serde(rename = "X")]
        pub x: Fondee,
        pub readmission: Fondee,
        pub limite_du_salaire: Fondee,
        pub plafond: Fondee,
        pub activite_reprise: TextesDesActivites,
        pub participation: Fondee,
        pub delai_d_attente: Fondee,
        pub arrondi: Fondee,
        pub franchise_conges: Fondee,
        pub franchise_salaires: Fondee,
        pub contributions: Fondee,
        pub indemnite_conges: Fondee,
        pub paiement: Fondee,
    }
}

regles! {
    pub struct TextesDesActivites {
        pub cumul: Fondee,
        #[serde(rename = "VIII")]
        pub viii: Fondee,
        #[serde(rename = "X")]
        pub x: Fondee,
    }
}

crate::grammaire::mesures::mesures! {
    /// Une regle que le calcul suit sans y lire de valeur.
    pub struct RegleDesAnnexes {}
    pub struct HeuresQuiOuvrentLeDroit {
        pub heures: Borne<Heures>,
    }
    pub struct PeriodeDeReference {
        pub duree: Duree<EnJours>,
    }
    pub struct HeuresDeFormation {
        pub part: FractionDeTexte,
    }
    pub struct HeuresDEnseignement {
        pub limite: Heures,
        pub limite_des_plus_ages: Heures,
        pub age: Borne<Duree<EnMois>>,
    }
    pub struct CachetEnHeures {
        pub heures: Par<Heures, Cachets>,
        pub par_mois: Cachets,
    }
    pub struct LimiteMensuelle {
        pub heures: Heures,
        pub heures_plusieurs_employeurs: Heures,
        pub heures_sur_derogation: Heures,
        pub jours_du_prorata: Diviseur<Jours>,
    }
    pub struct JourIndemnise {
        pub heures: Par<Heures, Jours>,
    }
    pub struct DateAnniversaire {
        pub apres: Duree<EnMois>,
    }
    /// L'indemnite que la caisse des Conges Spectacles verse.
    pub struct IndemniteDeConges {
        pub part_de_la_base: Taux,
    }
    /// L'activite reprise sous une annexe.
    pub struct ActiviteReprise {
        pub heures_par_jour: Par<Heures, Jours>,
        pub coefficient: Fois,
        pub jours_sans_allocation: Borne<Jours>,
    }
    pub struct CumulDuSalaireEtDeLAllocation {
        pub plafonds_mensuels: Fois,
        pub arrondi: Arrondi,
    }
    /// La participation au financement des retraites complementaires, sur le salaire journalier moyen.
    pub struct Participation {
        pub taux: Taux,
    }
    pub struct DelaiDAttente {
        pub jours: Jours,
        pub sur: Duree<EnMois>,
    }
    /// La franchise de conges payes.
    pub struct FranchiseDeConges {
        pub jours_de_conges: Jours,
        pub par_jours_travailles: Jours,
        pub plafond: Jours,
        pub forfait: Jours,
        pub forfait_au_dela: Jours,
        pub arrondi: Arrondi,
        pub seuil_du_forfait: Borne<Jours>,
    }
    pub struct ArrondiDeLAllocation {
        pub de_chaque_partie: Arrondi,
    }
    pub struct FranchiseDeSalaires {
        pub jours_deduits: Jours,
        pub heures_par_semaine: Par<Heures, Semaines>,
        pub smic_journaliers: Fois,
        pub mois_de_repartition: Duree<EnMois>,
        pub arrondi: Arrondi,
        pub arrondi_du_mois: Arrondi,
    }
    /// La CSG et la CRDS sur l'allocation.
    pub struct ContributionsSurLAllocation {
        pub abattement: Taux,
        pub csg_reduite: Taux,
        pub plancher: Montant,
    }
    /// Quand un mois se paie : une fois fini.
    pub struct PaiementDeLAllocation {
        pub terme_echu: TermeEchu,
    }
    /// L'allocation journaliere minimale des annexes.
    pub struct AjMinimale {
        pub montant: Montant,
    }
    /// La formule d'une annexe.
    pub struct Formule {
        pub seuil_du_salaire: Montant,
        pub part_du_salaire: Fois,
        pub part_du_salaire_au_dela: Fois,
        pub diviseur_du_salaire: Diviseur<Montant>,
        pub seuil_des_heures: Heures,
        pub part_des_heures: Fois,
        pub part_des_heures_au_dela: Fois,
        pub diviseur_des_heures: Diviseur<Heures>,
        pub part_fixe: Fois,
        pub plancher: Montant,
    }
    /// Les heures de plus, par periode de jours au-dela de la fenetre.
    pub struct Readmission {
        pub heures_par_periode: Heures,
        pub jours_par_periode: Duree<EnJours>,
    }
    pub struct LimiteDuSalaire {
        pub plafonds_par_paie: Fois,
        pub jours_de_l_annee: Diviseur<Jours>,
    }
    pub struct PlafondDeLAllocation {
        pub part: Taux,
        pub plafonds_de_la_securite_sociale: Fois,
        pub par_jour: FractionDeTexte,
    }
}

/// CE QUI SE PAIE A TERME ECHU.
#[derive(Debug, Clone, Copy)]
pub struct TermeEchu;

impl TermeEchu {
    /// Le jour a compter duquel ce mois se paie.
    pub fn d_un_mois(self, mois: socle::mois::Mois) -> socle::date::Jour {
        mois.suivant().premier_jour()
    }
}

impl ContributionsSurLAllocation {
    /// Si elles peuvent prendre quelque chose a l'allocation brute d'un jour.
    pub fn jouent(&self, brute: Montant) -> bool {
        brute > self.plancher
    }
}

/// LES TEXTES DE L'ALLOCATION, lus une fois par processus.
pub(crate) fn textes() -> R<Arc<TextesDeLAllocation>> {
    static CACHE: OnceLock<Arc<TextesDeLAllocation>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("allocation-intermittents.json"), socle::du_logiciel!("La table livrée de l'allocation des intermittents ne se lit pas."), Ok)
}

/// L'ALLOCATION QUE LA GRAMMAIRE A LUE.
pub fn allocation() -> R<Arc<Allocation>> {
    Ok(crate::grammaire::calculs()?.mesures.allocation.clone())
}

impl Allocation {
    /// LES PASSAGES QUI FONDENT LE CALCUL d'une personne.
    pub fn passages(&self, annexe: Option<AnnexeChomage>, montant: bool) -> Vec<crate::source::PassageALire> {
        let des_heures: [&Fondement; 12] = [
            &self.affiliation.source,
            &self.periode_de_reference.source,
            &self.cachet.source,
            &self.limite_mensuelle.source,
            &self.enseignement.source,
            &self.formation.source,
            &self.jour_indemnise.source,
            &self.arrets_qui_allongent.source,
            &self.date_anniversaire.source,
            &self.readmission.source,
            &self.annexe_appliquee.source,
            &self.au_dela_des_limites.source,
        ];
        let de_l_annexe = annexe.filter(|_| montant).map(|a| [&self.formule(a).source, &self.activite(a).source]);
        let du_montant = montant.then(|| {
            [
                &self.aj_minimale.source,
                &self.limite_du_salaire.source,
                &self.plafond.source,
                &self.participation.source,
                &self.activite_reprise.cumul.source,
                &self.delai_d_attente.source,
                &self.franchise_conges.source,
                &self.franchise_salaires.source,
                &self.contributions.source,
                &self.indemnite_conges.source,
            ]
        });
        let fondements = des_heures.into_iter().chain(de_l_annexe.into_iter().flatten()).chain(du_montant.into_iter().flatten());
        crate::source::passages_a_lire(fondements.flat_map(|f| {
            let passages = f.sources();
            let dite = annexe.is_some() && passages.iter().any(|s| s.annexe == annexe);
            passages.into_iter().filter(move |s| !dite || s.annexe.is_none() || s.annexe == annexe)
        }))
    }

    /// La formule de l'annexe `annexe`.
    pub fn formule(&self, annexe: AnnexeChomage) -> &Formule {
        match annexe {
            AnnexeChomage::Viii => &self.viii,
            AnnexeChomage::X => &self.x,
        }
    }

    /// L'activite reprise sous l'annexe `annexe`.
    pub fn activite(&self, annexe: AnnexeChomage) -> &ActiviteReprise {
        match annexe {
            AnnexeChomage::Viii => &self.activite_reprise.viii,
            AnnexeChomage::X => &self.activite_reprise.x,
        }
    }

    /// Le plafond de l'allocation, sous le plafond annuel de la Securite sociale `pss_annuel`, au centime.
    pub fn plafond(&self, pss_annuel: PlafondDeLaSecuriteSociale) -> Montant {
        let p = &self.plafond;
        p.par_jour.de(p.plafonds_de_la_securite_sociale.le_montant(pss_annuel.montant()).fois_taux(p.part)).au_centime()
    }

    pub fn sur_douze_mois(&self, annexe: AnnexeChomage) -> FormuleAppliquee {
        let f = self.formule(annexe);
        FormuleAppliquee { annexe, diviseur_du_salaire: f.diviseur_du_salaire.nombre(), diviseur_des_heures: f.diviseur_des_heures.nombre() }
    }

    pub fn a_l_affiliation(&self, annexe: AnnexeChomage, a: &Affiliation, smic: Option<Par<Smic, Heures>>) -> Option<FormuleAppliquee> {
        let douze_mois = self.sur_douze_mois(annexe);
        if a.periodes_en_plus.est_nul() {
            return Some(douze_mois);
        }
        Some(FormuleAppliquee { diviseur_du_salaire: NonNul::de(a.heures_exigees * smic?.montant())?, diviseur_des_heures: NonNul::de(a.heures_exigees)?, ..douze_mois })
    }

    fn partie_a(&self, applique: &FormuleAppliquee, sr: SalaireDeReferenceDuChomage) -> Montant {
        let sr = sr.montant();
        let (f, diviseur) = (self.formule(applique.annexe), applique.diviseur_du_salaire);
        let (bas, haut) = (sr.min(f.seuil_du_salaire), (sr - f.seuil_du_salaire).max(Montant::ZERO));
        self.arrondi.de_chaque_partie.de(self.aj_minimale.montant.par(diviseur) * (f.part_du_salaire.le_montant(bas) + f.part_du_salaire_au_dela.le_montant(haut)))
    }

    fn partie_b(&self, applique: &FormuleAppliquee, nht: Heures) -> Montant {
        let (f, diviseur) = (self.formule(applique.annexe), applique.diviseur_des_heures);
        let (bas, haut) = (nht.min(f.seuil_des_heures), (nht - f.seuil_des_heures).max(Heures::ZERO));
        self.arrondi.de_chaque_partie.de(self.aj_minimale.montant.par(diviseur) * (bas.fois_taux(f.part_des_heures.nombre().en_taux()) + haut.fois_taux(f.part_des_heures_au_dela.nombre().en_taux())))
    }

    /// LA PARTIE C de l'allocation.
    fn partie_c(&self, f: &Formule) -> Montant {
        self.arrondi.de_chaque_partie.de(f.part_fixe.le_montant(self.aj_minimale.montant))
    }

    pub fn estimer(&self, applique: &FormuleAppliquee, sr: SalaireDeReferenceDuChomage, nht: Heures, plafond: Montant) -> Estimation {
        let f = self.formule(applique.annexe);
        let (a, b) = (self.partie_a(applique, sr), self.partie_b(applique, nht));
        let c = self.partie_c(f);
        let calculee = a + b + c;
        let (retenue, borne) = if calculee < f.plancher {
            (f.plancher, Some(BorneDeLAllocation::Plancher))
        } else if calculee > plafond {
            (plafond, Some(BorneDeLAllocation::Plafond))
        } else {
            (calculee, None)
        };
        Estimation { annexe: applique.annexe, a, b, c, calculee, plancher: f.plancher, plafond, retenue, borne }
    }

    pub fn salaire_vise(&self, applique: &FormuleAppliquee, visee: Montant, nht: Heures, plafond: Montant) -> R<Visee> {
        let f = self.formule(applique.annexe);
        if visee > plafond {
            return Ok(Visee::AuDelaDuPlafond);
        }
        if visee <= f.plancher {
            return Ok(Visee::DesLePlancher);
        }
        let b = self.partie_b(applique, nht);
        let c = self.partie_c(f);
        let a = visee - b - c;
        if a <= Montant::ZERO {
            return Ok(Visee::SansSalaire);
        }
        let aj = self.aj_minimale.montant;
        let du_seuil = self.partie_a(applique, SalaireDeReferenceDuChomage::dit(f.seuil_du_salaire));
        // Le salaire qu'une partie A demande, a la part `p` du salaire.
        let salaire = |reste: Montant, p: Fois| -> R<Montant> {
            aj.par(applique.diviseur_du_salaire).fois_part(p.nombre()).combien_font(reste).ok_or_else(|| socle::fichiers::absent("part_du_salaire"))
        };
        let sr = if a <= du_seuil { salaire(a, f.part_du_salaire)? } else { f.seuil_du_salaire + salaire(a - du_seuil, f.part_du_salaire_au_dela)? };
        Ok(Visee::Salaire(SalaireDeReferenceDuChomage::dit(sr).au_centime()))
    }

    pub fn limite_des_paies(&self, periodes: &[Periode], pss: &dyn Fn(Annee) -> R<Option<Pss>>) -> R<Result<Montant, Annee>> {
        let regle = &self.limite_du_salaire;
        let mut par_mois: std::collections::BTreeMap<socle::mois::Mois, std::collections::BTreeSet<Jour>> = std::collections::BTreeMap::new();
        for j in periodes.iter().flat_map(Periode::jours) {
            par_mois.entry(j.mois_civil()).or_default().insert(j);
        }
        let mut limite = Montant::ZERO;
        for (mois, jours) in par_mois {
            let Some(pss) = pss(mois.annee())? else { return Ok(Err(mois.annee())) };
            let mensuel = regle.plafonds_par_paie.le_montant(pss.mensuel().montant());
            limite += match Periode::du_mois(mois).jours().all(|j| jours.contains(&j)) {
                true => mensuel,
                false => regle.plafonds_par_paie.le_montant(pss.annuel().montant()).par(regle.jours_de_l_annee.nombre()) * Jours::du_compte(socle::compte::Compte::de(jours)),
            };
        }
        Ok(Ok(limite.au_centime()))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FormuleAppliquee {
    pub annexe: AnnexeChomage,
    pub diviseur_du_salaire: NonNul<Montant>,
    pub diviseur_des_heures: NonNul<Heures>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Estimation {
    pub annexe: AnnexeChomage,
    pub a: Montant,
    pub b: Montant,
    pub c: Montant,
    /// A + B + C.
    pub calculee: Montant,
    pub plancher: Montant,
    pub plafond: Montant,
    /// La calculee, ramenee au plancher ou au plafond.
    pub retenue: Montant,
    /// Ce qui l'a ramenee, s'il y a lieu.
    pub borne: Option<BorneDeLAllocation>,
}

/// La borne qui fixe l'allocation retenue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorneDeLAllocation {
    Plancher,
    Plafond,
}

/// CE QU'UNE ALLOCATION VISEE DEMANDE.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Visee {
    Salaire(SalaireDeReferenceDuChomage),
    DesLePlancher,
    SansSalaire,
    AuDelaDuPlafond,
}

// ------------------------------------------------------------------ la limite du salaire de reference

pub fn salaire_limite(paies: &[(Montant, Option<Montant>)], k: Coefficient) -> Montant {
    paies
        .iter()
        .map(|(brut, limite)| {
            let b = *brut * k;
            match limite {
                Some(l) => b.min(*l),
                None => b,
            }
        })
        .fold(Montant::ZERO, |a, b| a + b)
}

/// LE PLUS HAUT SALAIRE DE REFERENCE QUE LES PAIES PEUVENT COMPTER.
pub fn salaire_au_plus(paies: &[(Montant, Option<Montant>)]) -> Option<Montant> {
    let mut total = Montant::ZERO;
    for (_, limite) in paies.iter().filter(|(b, _)| *b > Montant::ZERO) {
        match limite {
            Some(l) => total += *l,
            None => return None,
        }
    }
    Some(total)
}

/// LE FACTEUR qui porte le salaire de reference des paies `paies` a `cible`, chaque paie sous sa limite.
pub fn facteur_vise(paies: &[(Montant, Option<Montant>)], cible: Montant) -> Option<Coefficient> {
    if salaire_au_plus(paies).is_some_and(|m| m < cible) {
        return None;
    }
    // Le facteur ou chaque paie touche sa limite, du plus bas au plus haut.
    let coude = |b: &Montant, l: &Option<Montant>| l.and_then(|l| l.rapportee_a(*b)).map(Par::en_coefficient);
    let mut coudes: Vec<Coefficient> = paies.iter().filter_map(|(b, l)| coude(b, l)).collect();
    coudes.sort();
    let mut bas = Coefficient::ZERO;
    for haut in coudes.into_iter().map(Some).chain(std::iter::once(None)) {
        // Sur le morceau de `bas` a `haut`, une paie dont le coude est passe compte sa limite.
        let (mut fixe, mut pente) = (Montant::ZERO, Montant::ZERO);
        for (b, l) in paies {
            match (coude(b, l), l) {
                (Some(t), Some(limite)) if t <= bas => fixe += *limite,
                _ => pente += *b,
            }
        }
        if let Some(k) = (cible - fixe).rapportee_a(pente).map(Par::en_coefficient) {
            if k >= bas && haut.is_none_or(|h| k <= h) {
                return Some(k);
            }
        }
        if let Some(h) = haut {
            bas = h;
        }
    }
    None
}

// ------------------------------------------------------------------ le salaire annuel de reference

#[derive(Debug, Clone, Copy)]
pub struct SalaireAnnuel {
    de_la_periode: NonNul<Jours>,
    hors_conges: NonNul<Jours>,
    arrondi: Arrondi,
}

impl SalaireAnnuel {
    /// Celui d'une periode de reference de `periode` jours dont `conges` sont de ces conges.
    pub fn de(t: &Allocation, periode: Duree<EnJours>, conges: Duree<EnJours>) -> Option<SalaireAnnuel> {
        if conges.nulle() || conges >= periode {
            return None;
        }
        let (de_la_periode, hors_conges) = (NonNul::de(periode.en_jours_comptes())?, NonNul::de(periode.sans(conges).en_jours_comptes())?);
        Some(SalaireAnnuel { de_la_periode, hors_conges, arrondi: t.arrondi.de_chaque_partie })
    }

    /// Le salaire de reference `sr` ramene a l'annee.
    pub fn du_salaire(&self, sr: SalaireDeReferenceDuChomage) -> SalaireDeReferenceDuChomage {
        self.arrondi.de(sr.par(self.hors_conges) * self.de_la_periode.grandeur())
    }

    /// LE SALAIRE DE REFERENCE QUE DEMANDE le salaire annuel `sar`.
    pub fn salaire_pour(&self, sar: SalaireDeReferenceDuChomage) -> SalaireDeReferenceDuChomage {
        (sar.par(self.de_la_periode) * self.hors_conges.grandeur()).au_centime()
    }

    pub fn jours(&self) -> (Jours, Jours) {
        (self.de_la_periode.grandeur(), self.hors_conges.grandeur())
    }
}

// ------------------------------------------------------------------ l'affiliation

/// L'AFFILIATION D'UNE PERSONNE A UNE FIN DE CONTRAT.
#[derive(Debug, Clone)]
pub struct Affiliation {
    pub position: Position,
    pub periodes_en_plus: socle::compte::Compte,
    pub heures_exigees: Heures,
    pub manque: Heures,
    /// A la readmission, la fin de contrat qui a ouvert le droit precedent.
    pub precedente: Option<Jour>,
}

#[allow(clippy::too_many_arguments)]
pub fn affiliation_des_droits(c: &Constantes, r: &Readmission, lignes: &[Declare], periodes: &[PeriodeIndemnisee], salarie: &IdSalarie, anniversaire: Option<Jour>, jusqu_au: Option<Jour>, naissance: Option<Jour>) -> R<Affiliation> {
    let siennes: Vec<Declare> = lignes.iter().filter(|l| l.salarie == *salarie && jusqu_au.is_none_or(|j| l.fin <= j)).cloned().collect();
    let fin = match (derniere_fin(&siennes, salarie), jusqu_au) {
        (Some(j), _) | (None, Some(j)) => j,
        (None, None) => crate::contexte::aujourdhui()?,
    };
    let precedente = match anniversaire {
        Some(a) => Some(fin_qui_a_ouvert(a)?),
        None => None,
    };
    affiliation(c, r, &siennes, periodes, salarie, fin, precedente, naissance)
}

pub fn fin_qui_a_ouvert(anniversaire: Jour) -> R<Jour> {
    anniversaire.avant(allocation()?.date_anniversaire.apres)
}

/// L'AFFILIATION A LA FIN DE CONTRAT `fin`.
#[allow(clippy::too_many_arguments)]
pub fn affiliation(c: &Constantes, r: &Readmission, lignes: &[Declare], periodes: &[PeriodeIndemnisee], salarie: &IdSalarie, fin: Jour, precedente: Option<Jour>, naissance: Option<Jour>) -> R<Affiliation> {
    let siennes: Vec<Declare> = match precedente {
        Some(p) => lignes.iter().filter(|l| l.fin > p).cloned().collect(),
        None => lignes.to_vec(),
    };
    let droit_ouvert = DroitOuvert::si(precedente.is_some());
    let heures_par_jour = NonNul::de(r.jours_par_periode.en_jours_comptes()).map(|jours| r.heures_par_periode.par(jours)).ok_or_else(|| socle::fichiers::absent("jours_par_periode"))?;
    let mut meilleure: Option<Affiliation> = None;
    let mut k = socle::compte::Compte::AUCUN;
    loop {
        let en_plus = r.jours_par_periode.fois(k);
        let fenetre = fenetre_des_droits(c, fin, en_plus, periodes, droit_ouvert)?;
        if !k.est_nul() && !precedente.is_some_and(|p| fenetre.0.debut() > p) {
            break;
        }
        let exigees = c.seuil_heures.nombre() + heures_par_jour * en_plus.en_jours_comptes();
        let p = position(c, &siennes, salarie, &fenetre, naissance).avec_les_periodes(periodes, droit_ouvert);
        let manque = (exigees - p.heures_ouverture()).max(Heures::ZERO);
        let atteinte = manque.est_nul();
        if meilleure.as_ref().is_none_or(|m| manque < m.manque) {
            meilleure = Some(Affiliation { position: p, periodes_en_plus: k, heures_exigees: exigees, manque, precedente });
        }
        if atteinte {
            break;
        }
        k = k.et(socle::compte::Compte::UN);
    }
    meilleure.ok_or_else(|| socle::fichiers::absent("la fenêtre de l'affiliation"))
}

/// LE JOUR BUTOIR.
#[derive(Debug, Clone)]
pub struct Butoir {
    pub jour: Jour,
    pub lendemain: Affiliation,
}

/// Le jour butoir apres la fin de `a_la_fin`, compte comme `a_la_fin`.
#[allow(clippy::too_many_arguments)]
pub fn butoir(c: &Constantes, r: &Readmission, lignes: &[Declare], periodes: &[PeriodeIndemnisee], salarie: &IdSalarie, naissance: Option<Jour>, a_la_fin: &Affiliation) -> R<Option<Butoir>> {
    let fin = a_la_fin.position.periode.fin();
    let precedente = a_la_fin.precedente;
    let droit_ouvert = DroitOuvert::si(precedente.is_some());
    // Les jours qui sortent de la fenetre.
    let premiers = lignes.iter().map(|l| l.fin).chain(
        periodes
            .iter()
            .filter(|p| matches!(p.nature.regle(droit_ouvert), crate::cumul::RegleDeLaPeriode::CinqHeuresParJour { .. }))
            .flat_map(|p| p.periode.jours().collect::<Vec<_>>()),
    );
    let premiers = premiers.filter(|j| precedente.is_none_or(|p| *j > p));
    let mut jours: Vec<Jour> = Vec::new();
    for premier in premiers.collect::<Vec<_>>() {
        let depuis = precedente.map(|p| Duree::ecoulee(&p, &premier));
        let mut allonge = Some(Duree::NULLE);
        while let Some(en_plus) = allonge {
            allonge = depuis.filter(|d| en_plus <= *d).map(|_| en_plus.plus(r.jours_par_periode));
            let fenetre = c.fenetre_jours.plus(en_plus);
            let sortie = premier.apres(fenetre)?;
            jours.push(sortie);
            // La fenetre allongee par les arrets.
            let mut j = sortie;
            for _ in 0..periodes.len() + 1 {
                let suivant = sortie.apres(jours_qui_allongent(j, fenetre, periodes, droit_ouvert)?)?;
                if suivant == j {
                    break;
                }
                j = suivant;
                jours.push(j);
            }
        }
    }
    jours.retain(|j| *j > fin);
    jours.sort();
    jours.dedup();
    for j in jours {
        let a = affiliation(c, r, lignes, periodes, salarie, j, precedente, naissance)?;
        if a.manque > a_la_fin.manque {
            return Ok(Some(Butoir { jour: j.veille()?, lendemain: a }));
        }
    }
    Ok(None)
}
