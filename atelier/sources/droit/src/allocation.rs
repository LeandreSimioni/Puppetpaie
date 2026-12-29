//! LES DROITS D'UN INTERMITTENT, SANS COMPAGNIE (annexes VIII et X au reglement d'assurance chomage ;
//! `atelier/reference/sources/plafond-intermittents/unedic-annexe8-convention-20241115.txt`, `…annexe10…`) :
//!
//! - L'AFFILIATION (art. 3, art. 9 §1 a et b) : 507 heures sur les 365 jours qui precedent la fin de contrat ; a la
//!   readmission, 42 heures de plus par periode de 30 jours au-dela du 365e jour, jamais avant la fin de contrat qui a
//!   ouvert le droit precedent (`affiliation`) ; et le jour ou, sans contrat de plus, une ligne sort de la fenetre et il
//!   en faudra davantage (`butoir`).
//! - L'ALLOCATION JOURNALIERE, ESTIMEE (art. 14 et 16) : AJ = A + B + C, A du salaire de reference, B des heures
//!   travaillees, C de l'allocation journaliere minimale ; pas moins que le plancher de l'annexe, pas plus que le plafond ;
//!   a la readmission, une periode allongee change les diviseurs de A et de B (`Allocation::a_l_affiliation`).
//! - LA LIMITE DU SALAIRE DE REFERENCE (art. 11 §3) : chaque paie n'y compte qu'a la limite de ses dates
//!   (`Allocation::limite_des_paies`, `salaire_limite`, `facteur_vise`).
//!
//! - LE SALAIRE ANNUEL DE REFERENCE (art. 11 §2) : le salaire de reference ramene a l'annee, quand des periodes de
//!   maternite, d'adoption ou d'affection de longue duree comptent dans les heures (`SalaireAnnuel`).
//!
//! Les valeurs et leurs textes sont dans `allocation-intermittents.json` ; ce module n'a que les formules, et les formes
//! de ce que l'annee d'indemnisation lit (art. 19 a 30 : `droit::annee_de_chomage`). Pas la clause de rattrapage. Chaque partie
//! se tronque au centime, puis s'ajoute : c'est ce qu'ecrit l'exemple 6 du guide de France Travail
//! (`chomage-intermittents/francetravail-guide-intermittents-20261020.txt` : un technicien, 800 heures, 18 000 € ; la
//! partie A, 31,96 x 6 228 / 5 000 = 39,809…, s'y ecrit 39,80 € ; « 39,80 + 12,20 + 12,78 = 64,78 € ») ; aucun article
//! des annexes ne dit l'arrondi.

use std::sync::{Arc, OnceLock};

use crate::contexte::IdSalarie;
use crate::cumul::{derniere_fin, fenetre_des_droits, jours_qui_allongent, position, Constantes, Declare, PeriodeIndemnisee, Position};
use crate::emplois::AnnexeChomage;
use crate::plafond::Pss;
use crate::source::{regle, regles, Fondement};
use socle::date::{Duree, EnJours, EnMois, Jour, Periode};
use socle::mois::Annee;
use socle::arrondi::{Arrondi, ArrondiMontre};
use socle::echec::R;
use socle::valeur_de_texte::{Borne, Diviseur, Fois, FractionDeTexte};
use socle::grandeurs::{Cachets, Coefficient, Heures, Jours, Montant, NombreDeMois, NonNul, Par, Semaines, Taux};

regles! {
    /// `allocation-intermittents.json`, entier. Le compte des heures en prend ses valeurs (`cumul::Constantes`).
    pub struct Allocation {
        pub affiliation: HeuresQuiOuvrentLeDroit,
        pub periode_de_reference: PeriodeDeReference,
        pub formation: HeuresDeFormation,
        pub enseignement: HeuresDEnseignement,
        pub cachet: CachetEnHeures,
        pub limite_mensuelle: LimiteMensuelle,
        pub jour_indemnise: JourIndemnise,
        /// Les arrets qui allongent la periode (art. 3 §4), l'annexe qui s'applique (art. 65 §9), et la paie au-dela des
        /// limites d'un mois (art. 12 §2) : le calcul les suit, aucune n'a de valeur.
        pub arrets_qui_allongent: RegleDesAnnexes,
        pub annexe_appliquee: RegleDesAnnexes,
        pub au_dela_des_limites: RegleDesAnnexes,
        pub date_anniversaire: DateAnniversaire,
        pub aj_minimale: AjMinimale,
        #[serde(rename = "VIII")]
        pub viii: Formule,
        #[serde(rename = "X")]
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
    }
}

regle! {
    /// Une regle des annexes VIII et X que le calcul suit sans y lire de valeur : son texte (`source`).
    pub struct RegleDesAnnexes {}
}

regle! {
    /// LES HEURES QUI OUVRENT LE DROIT (art. 3 §1).
    pub struct HeuresQuiOuvrentLeDroit {
        pub heures: Borne<Heures>,
    }
}

regle! {
    /// LA PERIODE OU ELLES SE CHERCHENT, avant la fin du contrat (art. 3 §1 ; en jours, le guide de France Travail).
    pub struct PeriodeDeReference {
        pub duree: Duree<EnJours>,
    }
}

regle! {
    /// LES HEURES DE FORMATION QUI S'ASSIMILENT A DU TRAVAIL, au plus : une part de celles qui ouvrent le droit,
    /// l'enseignement retenu s'y imputant (art. 3 §1).
    pub struct HeuresDeFormation {
        pub part: FractionDeTexte,
    }
}

regle! {
    /// LES HEURES D'ENSEIGNEMENT RETENUES au plus, et l'age d'ou elles le sont davantage (art. 3 §1).
    pub struct HeuresDEnseignement {
        pub limite: Heures,
        pub limite_des_plus_ages: Heures,
        pub age: Borne<Duree<EnMois>>,
    }
}

regle! {
    /// LE CACHET : les heures qu'il vaut, et combien un mois en retient (annexe X, art. 3 §1).
    pub struct CachetEnHeures {
        pub heures: Par<Heures, Cachets>,
        pub par_mois: Cachets,
    }
}

regle! {
    /// LA LIMITE MENSUELLE DES HEURES DE TRAVAIL (annexe VIII, art. 3 §1 ; circulaire Unedic 2018-04), celle d'un mois a
    /// plusieurs employeurs, et le diviseur d'un mois que la periode de reference ne couvre qu'en partie, pour les heures
    /// comme pour les cachets.
    pub struct LimiteMensuelle {
        pub heures: Heures,
        pub heures_plusieurs_employeurs: Heures,
        pub jours_du_prorata: Diviseur<Jours>,
    }
}

regle! {
    /// LES HEURES QU'UN JOUR D'UNE PERIODE INDEMNISEE PAR LA SECURITE SOCIALE FAIT COMPTER (art. 3 §3), quand la nature de
    /// la periode le veut (`cumul::NatureDeLaPeriode`).
    pub struct JourIndemnise {
        pub heures: Par<Heures, Jours>,
    }
}

regle! {
    /// DE LA FIN DU CONTRAT QUI OUVRE LES DROITS A LEUR DATE ANNIVERSAIRE (art. 9 §1 c).
    pub struct DateAnniversaire {
        pub apres: Duree<EnMois>,
    }
}

regle! {
    /// L'indemnite de conges que la caisse des Conges Spectacles verse au salarie (Audiens, mode d'emploi de l'employeur) :
    /// `part_de_la_base` de la base conge declaree, en points, brute.
    ///
    /// Indemnité de congés que la caisse des Congés Spectacles verse au salarié : la part de la base congé déclarée,
    /// brute (Audiens, mode d'emploi de l'employeur) ; une forme de `allocation-intermittents.json`, que lit ce que
    /// coûte le travail à l'employeur.
    pub struct IndemniteDeConges {
        pub part_de_la_base: Taux,
    }
}

regles! {
    /// Un mois travaille pendant l'indemnisation (art. 30) : le plafond du cumul du salaire et de l'allocation (en
    /// plafonds mensuels de la Securite sociale), et ce que dit chaque annexe. Les heures d'un cachet sont celles du
    /// catalogue des rubriques (`droit::cumul::Constantes::heures_par_cachet`).
    ///
    /// Activité reprise pendant l'indemnisation : art. 30) : les heures d'un cachet, le plafond du cumul, et par annexe
    /// les heures d'un jour de travail (aussi celles du salaire journalier moyen, art. 19), le coefficient, le seuil ;
    /// la participation de 0,93 % (art. 19) ; le délai d'attente (art. 22) ; la franchise de congés payés et celle de
    /// salaires (art. 21, 23 §2) ; la CSG et la CRDS sur l'allocation (circulaire Unédic 2026-06) : des formes de
    /// `allocation-intermittents.json`, que lit l'année de chômage ; `Participation` ;
    /// `DelaiDAttente` ; `FranchiseDeConges`, `FranchiseDeSalaires` ; `ContributionsSurLAllocation`.
    pub struct ActivitesReprises {
        pub cumul: CumulDuSalaireEtDeLAllocation,
        #[serde(rename = "VIII")]
        pub viii: ActiviteReprise,
        #[serde(rename = "X")]
        pub x: ActiviteReprise,
    }
}

regle! {
    /// L'activite reprise sous une annexe (art. 30, et art. 19 pour les heures d'un jour) : les heures qui font un jour de
    /// travail, les jours indemnisables qu'un jour de travail retire, et les jours de travail a partir desquels rien n'est
    /// verse dans le mois.
    pub struct ActiviteReprise {
        pub heures_par_jour: Par<Heures, Jours>,
        pub coefficient: Fois,
        pub jours_sans_allocation: Borne<Jours>,
    }
}

regle! {
    /// Le salaire et l'allocation d'un meme mois, au plus : des plafonds mensuels de la Securite sociale (art. 30).
    pub struct CumulDuSalaireEtDeLAllocation {
        pub plafonds_mensuels: Fois,
        /// Des jours que l'allocation reduite paie.
        pub arrondi: Arrondi,
    }
}

regle! {
    /// La participation au financement des retraites complementaires (art. 19), en points du salaire journalier moyen.
    pub struct Participation {
        pub taux: Taux,
    }
}

regle! {
    /// Le delai d'attente (art. 22) : `jours` au plus `sur` une meme periode.
    pub struct DelaiDAttente {
        pub jours: Jours,
        pub sur: Duree<EnMois>,
    }
}

regle! {
    /// La franchise de conges payes (art. 21 §1 a, art. 23 §2) : `jours_de_conges` par `par_jours_travailles`, au plus
    /// `plafond` ; `forfait` jours par mois jusqu'a `seuil_du_forfait` jours de franchise, `forfait_au_dela` au-dessus.
    pub struct FranchiseDeConges {
        pub jours_de_conges: Jours,
        pub par_jours_travailles: Jours,
        pub plafond: Jours,
        pub forfait: Jours,
        pub forfait_au_dela: Jours,
        pub arrondi: Arrondi,
        pub seuil_du_forfait: Borne<Jours>,
    }
}

regle! {
    /// Le centime que gardent les parties de l'allocation, et le salaire de reference ramene a l'annee.
    pub struct ArrondiDeLAllocation {
        pub de_chaque_partie: ArrondiMontre,
    }
}

regle! {
    /// La franchise de salaires (art. 21 §1 b, art. 23 §2) : les jours deduits, les heures par semaine du SMIC
    /// (mensuel : `Regles::mensualisation`), les SMIC journaliers du diviseur, et les premiers mois sur lesquels elle se
    /// repartit.
    pub struct FranchiseDeSalaires {
        pub jours_deduits: Jours,
        pub heures_par_semaine: Par<Heures, Semaines>,
        pub smic_journaliers: Fois,
        pub mois_de_repartition: Duree<EnMois>,
        pub arrondi: Arrondi,
        pub arrondi_du_mois: Arrondi,
    }
}

regle! {
    /// La CSG et la CRDS sur l'allocation (circulaire Unedic 2026-06, fiche 2, § 7) : l'abattement de l'assiette, les
    /// taux, en points, et l'allocation brute sous laquelle elles ne la font pas passer.
    pub struct ContributionsSurLAllocation {
        pub abattement: Taux,
        pub csg: Taux,
        pub csg_reduite: Taux,
        pub crds: Taux,
        pub plancher: Montant,
    }
}

impl ContributionsSurLAllocation {
    /// Si la CSG et la CRDS peuvent prendre quelque chose a l'allocation brute `brute` d'un jour : seulement quand elle
    /// passe le plancher (circulaire Unedic 2026-06, fiche 2, § 7, exemple 20).
    pub fn jouent(&self, brute: Montant) -> bool {
        brute > self.plancher
    }
}

regle! {
    /// L'allocation journaliere minimale des annexes (art. 14).
    pub struct AjMinimale {
        pub montant: Montant,
    }
}

regle! {
    /// La formule d'une annexe (art. 14) : ses seuils, ses parts, ses diviseurs, et son plancher.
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
}

regle! {
    /// La readmission (art. 9 §1 b) : les heures de plus par periode de jours au-dela de la fenetre.
    pub struct Readmission {
        pub heures_par_periode: Heures,
        pub jours_par_periode: Duree<EnJours>,
    }
}

regle! {
    /// La limite du salaire de reference (art. 11 §3, art. 49) : les plafonds de la Securite sociale qu'un mois compte au plus, et les
    /// jours entre lesquels ceux d'une annee se partagent, pour un mois incomplet.
    pub struct LimiteDuSalaire {
        pub plafonds_par_paie: Fois,
        pub jours_de_l_annee: Diviseur<Jours>,
    }
}

regle! {
    /// Le plafond de l'allocation (art. 16) : `part` d'un jour (`par_jour`) de `plafonds_de_la_securite_sociale` plafonds annuels.
    pub struct PlafondDeLAllocation {
        pub part: Taux,
        pub plafonds_de_la_securite_sociale: Fois,
        pub par_jour: FractionDeTexte,
    }
}

/// LA LECTURE DE `allocation-intermittents.json`, rangé dans le programme, la seule, une fois par processus.
pub fn allocation() -> R<Arc<Allocation>> {
    static CACHE: OnceLock<Arc<Allocation>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/allocation-intermittents.json"), socle::du_logiciel!("La table livrée de l'allocation des intermittents ne se lit pas."), Ok)
}

impl Allocation {
    /// LES PASSAGES QUI FONDENT LE CALCUL d'une personne : ceux de ses heures, puis, `montant`, ceux de son allocation ; de
    /// deux annexes qui disent la meme regle, celle qui s'applique (`annexe`).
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

    /// L'activite reprise sous l'annexe `annexe` (art. 30).
    pub fn activite(&self, annexe: AnnexeChomage) -> &ActiviteReprise {
        match annexe {
            AnnexeChomage::Viii => &self.activite_reprise.viii,
            AnnexeChomage::X => &self.activite_reprise.x,
        }
    }

    /// Le plafond de l'allocation (art. 16), sous le plafond annuel de la Securite sociale `pss_annuel`, au centime.
    pub fn plafond(&self, pss_annuel: Montant) -> Montant {
        let p = &self.plafond;
        p.par_jour.de(p.plafonds_de_la_securite_sociale.le_montant(pss_annuel).fois_taux(p.part)).au_centime()
    }

    /// LA FORMULE DE L'ANNEXE `annexe` SUR LES DOUZE MOIS : ses diviseurs sont ceux que l'annexe ecrit.
    pub fn sur_douze_mois(&self, annexe: AnnexeChomage) -> FormuleAppliquee {
        let f = self.formule(annexe);
        FormuleAppliquee { annexe, diviseur_du_salaire: f.diviseur_du_salaire.nombre(), diviseur_des_heures: f.diviseur_des_heures.nombre() }
    }

    /// LA FORMULE DE L'ANNEXE `annexe` A L'AFFILIATION `a`, sous le SMIC horaire `smic` du dernier jour de la periode : a la
    /// readmission, une periode allongee change les diviseurs (art. 14 : « le diviseur de la branche "A" est égal au nombre
    /// d'heures exigé sur la période de référence multiplié par le SMIC horaire », celui de B « au nombre d'heures
    /// exigées » ; le SMIC « au dernier jour de la période de référence », circulaire Unedic 2018-04). `None` : la periode est allongee, et le SMIC de ce jour manque.
    pub fn a_l_affiliation(&self, annexe: AnnexeChomage, a: &Affiliation, smic: Option<Par<Montant, Heures>>) -> Option<FormuleAppliquee> {
        let douze_mois = self.sur_douze_mois(annexe);
        if a.periodes_en_plus.est_nul() {
            return Some(douze_mois);
        }
        Some(FormuleAppliquee { diviseur_du_salaire: NonNul::de(a.heures_exigees * smic?)?, diviseur_des_heures: NonNul::de(a.heures_exigees)?, ..douze_mois })
    }

    /// LA PARTIE A : l'allocation minimale fois la part du salaire de reference `sr`, jusqu'au seuil puis au-dela, sur le
    /// diviseur du salaire.
    fn partie_a(&self, applique: &FormuleAppliquee, sr: Montant) -> Montant {
        let (f, diviseur) = (self.formule(applique.annexe), applique.diviseur_du_salaire);
        let (bas, haut) = (sr.min(f.seuil_du_salaire), (sr - f.seuil_du_salaire).max(Montant::ZERO));
        self.arrondi.de_chaque_partie.de(self.aj_minimale.montant.par(diviseur) * (f.part_du_salaire.le_montant(bas) + f.part_du_salaire_au_dela.le_montant(haut)))
    }

    /// LA PARTIE B : l'allocation minimale fois la part des heures travaillees `nht`, jusqu'au seuil puis au-dela, sur le
    /// diviseur des heures.
    fn partie_b(&self, applique: &FormuleAppliquee, nht: Heures) -> Montant {
        let (f, diviseur) = (self.formule(applique.annexe), applique.diviseur_des_heures);
        let (bas, haut) = (nht.min(f.seuil_des_heures), (nht - f.seuil_des_heures).max(Heures::ZERO));
        self.arrondi.de_chaque_partie.de(self.aj_minimale.montant.par(diviseur) * (bas.fois_taux(f.part_des_heures.nombre().en_taux()) + haut.fois_taux(f.part_des_heures_au_dela.nombre().en_taux())))
    }

    /// LA PARTIE C : l'allocation minimale fois la part fixe.
    fn partie_c(&self, f: &Formule) -> Montant {
        self.arrondi.de_chaque_partie.de(f.part_fixe.le_montant(self.aj_minimale.montant))
    }

    /// L'ALLOCATION QUE DONNE `applique` pour le salaire de reference `sr` et les heures travaillees `nht`, sous le plafond
    /// `plafond` (`Allocation::plafond`).
    pub fn estimer(&self, applique: &FormuleAppliquee, sr: Montant, nht: Heures, plafond: Montant) -> Estimation {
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

    /// LE SALAIRE DE REFERENCE QU'UNE ALLOCATION VISEE `visee` DEMANDE, sous `applique`, les heures `nht` restant
    /// ce qu'elles sont : la partie A qu'il faut (`visee` moins B et C), ramenee a son salaire, la formule lue a l'envers.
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
        let du_seuil = self.partie_a(applique, f.seuil_du_salaire);
        // Le salaire qu'une partie A demande, a la part `p` du salaire.
        let salaire = |reste: Montant, p: Fois| -> R<Montant> {
            aj.par(applique.diviseur_du_salaire).fois_part(p.nombre()).combien_font(reste).ok_or_else(|| socle::fichiers::absent("part_du_salaire"))
        };
        let sr = if a <= du_seuil { salaire(a, f.part_du_salaire)? } else { f.seuil_du_salaire + salaire(a - du_seuil, f.part_du_salaire_au_dela)? };
        Ok(Visee::Salaire(sr.au_centime()))
    }

    /// LA LIMITE DES PAIES D'UN EMPLOYEUR dans le salaire de reference (art. 11 §3 ; la circulaire les limite « employeur par
    /// employeur »), sur les jours de leurs `periodes`, chacun une fois : pour un mois entier, le plafond mensuel des
    /// contributions ; pour chaque jour d'un mois incomplet, le plafond d'un jour (`LimiteDuSalaire::jours_de_l_annee`). `Err` :
    /// l'annee dont `pss` ne connait pas le plafond.
    pub fn limite_des_paies(&self, periodes: &[Periode], pss: &dyn Fn(Annee) -> R<Option<Pss>>) -> R<Result<Montant, Annee>> {
        let regle = &self.limite_du_salaire;
        let mut par_mois: std::collections::BTreeMap<socle::mois::Mois, std::collections::BTreeSet<Jour>> = std::collections::BTreeMap::new();
        for j in periodes.iter().flat_map(Periode::jours) {
            par_mois.entry(j.mois_civil()).or_default().insert(j);
        }
        let mut limite = Montant::ZERO;
        for (mois, jours) in par_mois {
            let Some(pss) = pss(mois.annee())? else { return Ok(Err(mois.annee())) };
            let mensuel = regle.plafonds_par_paie.le_montant(pss.mensuel());
            limite += match Periode::du_mois(mois).jours().all(|j| jours.contains(&j)) {
                true => mensuel,
                false => (mensuel.par(NonNul::<NombreDeMois>::une()) * NombreDeMois::D_UNE_ANNEE).par(regle.jours_de_l_annee.nombre()) * Jours::du_compte(socle::compte::Compte::de(jours)),
            };
        }
        Ok(Ok(limite.au_centime()))
    }
}

/// LA FORMULE D'UNE ANNEXE, AVEC LES DIVISEURS QUI S'APPLIQUENT : ceux de l'annexe sur douze mois
/// (`Allocation::sur_douze_mois`), ou ceux d'une periode allongee a la readmission (`Allocation::a_l_affiliation`).
#[derive(Debug, Clone, Copy)]
pub struct FormuleAppliquee {
    pub annexe: AnnexeChomage,
    pub diviseur_du_salaire: NonNul<Montant>,
    pub diviseur_des_heures: NonNul<Heures>,
}

/// CE QU'UNE ANNEXE DONNE : ses trois parties, leur somme, et l'allocation retenue entre son plancher et le plafond.
///
/// Allocation journalière estimée d'un intermittent : annexes VIII et X, art. 14 et 16 : ses parties A, B et C, son
/// plancher, le plafond, la borne qui la ramène, `BorneDeLAllocation`) ; et ce qu'une allocation visée demande au salaire de
/// référence.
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

/// CE QU'UNE ALLOCATION VISEE DEMANDE : un salaire de reference ; ou rien, le plancher la donne deja, ou les parties B et
/// C a elles seules ; ou elle passe le plafond, qu'aucun salaire n'atteint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Visee {
    Salaire(Montant),
    DesLePlancher,
    SansSalaire,
    AuDelaDuPlafond,
}

// ------------------------------------------------------------------ la limite du salaire de reference

/// LE SALAIRE DE REFERENCE QUE COMPTENT LES PAIES `paies` (chacune son brut, et sa limite, `Allocation::limite_des_paies` ;
/// aucune : ses dates ne la disent pas, et elle compte entiere, l'appelant disant ce qu'il suppose), chacune augmentee
/// du facteur `k` : la somme, chaque paie sous sa limite (art. 11 §3).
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

/// LE PLUS HAUT SALAIRE DE REFERENCE QUE LES PAIES PEUVENT COMPTER : la somme de leurs limites ; aucun quand une paie qui a
/// un brut n'a pas de limite connue (elle monte sans fin).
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

/// LE FACTEUR qui porte le salaire de reference des paies `paies` a `cible`, chaque paie sous sa limite
/// (`salaire_limite`) ; aucun quand les limites l'arretent avant (`salaire_au_plus`), ou qu'aucune paie n'a de brut. La
/// somme croit par morceaux droits : chaque paie monte jusqu'a sa limite, puis s'arrete ; on cherche le morceau ou elle
/// passe la cible.
pub fn facteur_vise(paies: &[(Montant, Option<Montant>)], cible: Montant) -> Option<Coefficient> {
    if salaire_au_plus(paies).is_some_and(|m| m < cible) {
        return None;
    }
    // Le facteur ou chaque paie touche sa limite (son coude), du plus bas au plus haut ; apres le dernier, plus rien
    // n'arrete les paies sans limite.
    let coude = |b: &Montant, l: &Option<Montant>| l.and_then(|l| l.rapportee_a(*b)).map(Par::en_coefficient);
    let mut coudes: Vec<Coefficient> = paies.iter().filter_map(|(b, l)| coude(b, l)).collect();
    coudes.sort();
    let mut bas = Coefficient::ZERO;
    for haut in coudes.into_iter().map(Some).chain(std::iter::once(None)) {
        // Sur le morceau de `bas` a `haut`, une paie dont le coude est passe compte sa limite ; les autres, leur brut fois
        // le facteur.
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

/// LE SALAIRE ANNUEL DE REFERENCE (annexes VIII et X, art. 11 §2, `plafond-intermittents/unedic-annexe8-convention-20241115.txt`
/// l. 503-509, `…annexe10…` l. 483-490 : « Salaire annuel de référence = [salaire de référence / (jours calendaires de la
/// période de référence - nombre de jours correspondant à la période de congé maternité, d'adoption ou d'arrêt maladie
/// au titre d'une affection de longue durée)] x jours calendaires de la période de référence ») : les jours de la periode
/// de reference, et ceux de ces conges (`cumul::Position::jours_du_salaire_annuel`). Il s'arrondit comme l'exemple 7
/// du guide de France Travail (`ArrondiDeLAllocation`).
#[derive(Debug, Clone, Copy)]
pub struct SalaireAnnuel {
    de_la_periode: NonNul<Jours>,
    hors_conges: NonNul<Jours>,
    arrondi: Arrondi,
}

impl SalaireAnnuel {
    /// Celui d'une periode de reference de `periode` jours dont `conges` sont de ces conges ; aucun quand il n'y en a pas
    /// (le salaire de reference reste le sien), ou qu'ils prennent toute la periode (rien ne se ramene).
    pub fn de(t: &Allocation, periode: Duree<EnJours>, conges: Duree<EnJours>) -> Option<SalaireAnnuel> {
        if conges.nulle() || conges >= periode {
            return None;
        }
        let (de_la_periode, hors_conges) = (NonNul::de(periode.en_jours_comptes())?, NonNul::de(periode.sans(conges).en_jours_comptes())?);
        Some(SalaireAnnuel { de_la_periode, hors_conges, arrondi: t.arrondi.de_chaque_partie.arrondi() })
    }

    /// Le salaire de reference `sr` ramene a l'annee.
    pub fn du_salaire(&self, sr: Montant) -> Montant {
        self.arrondi.de(sr.par(self.hors_conges) * self.de_la_periode.grandeur())
    }

    /// LE SALAIRE DE REFERENCE QUE DEMANDE le salaire annuel `sar` : la formule lue a l'envers, au centime.
    pub fn salaire_pour(&self, sar: Montant) -> Montant {
        (sar.par(self.de_la_periode) * self.hors_conges.grandeur()).au_centime()
    }

    /// Les jours de la periode, et ceux qui restent hors des conges.
    pub fn jours(&self) -> (Jours, Jours) {
        (self.de_la_periode.grandeur(), self.hors_conges.grandeur())
    }
}

// ------------------------------------------------------------------ l'affiliation

/// L'AFFILIATION D'UNE PERSONNE A UNE FIN DE CONTRAT : sa position dans la fenetre retenue (365 jours, ou allongee), les
/// periodes de 30 jours de plus, les heures exigees, et ce qui manque.
///
/// Affiliation d'un intermittent à une fin de contrat : art. 3, art. 9 §1 a et b : sa position dans la fenêtre de 365
/// jours, allongée de 30 jours en 30 jours à la réadmission, les heures exigées, ce qui manque ; les valeurs de la
/// réadmission, `Readmission`, et la limite du salaire de référence, `LimiteDuSalaire`, sont des formes de
/// `allocation-intermittents.json`) ; et le jour butoir, le dernier où, sans contrat de plus, aucune ligne ne sort de
/// la fenêtre (allongée comme à la fin de contrat, à la réadmission.
#[derive(Debug, Clone)]
pub struct Affiliation {
    pub position: Position,
    pub periodes_en_plus: socle::compte::Compte,
    pub heures_exigees: Heures,
    pub manque: Heures,
    /// A la readmission, la fin de contrat qui a ouvert le droit precedent ; aucune : une premiere ouverture.
    pub precedente: Option<Jour>,
}

/// L'AFFILIATION DES DROITS D'UN INTERMITTENT, le seul compte (la route `droits` d'une compagnie, la colonne
/// « Droits » du bulletin, et `droits-des-pieces`) : `affiliation` a la derniere fin des lignes `lignes` de `salarie`
/// (art. 3 : « au cours des douze mois qui précèdent la fin du contrat de travail »), celles qui finissent au plus tard
/// `jusqu_au` quand il est dit ; aucune ligne, a `jusqu_au`, sinon aujourd'hui. Une date anniversaire `anniversaire`
/// (notifiee par France Travail) dit la readmission : la fin de contrat qui a ouvert le droit precedent est douze mois
/// avant (art. 9 §1 c : « la date anniversaire correspondant au terme des douze mois suivant la fin du contrat de travail
/// retenue pour l'ouverture »). Les periodes indemnisees `periodes` de la personne (aucune pour une compagnie, qui ne
/// les connait pas) comptent comme
/// `affiliation` le dit.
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

/// LA FIN DE CONTRAT QUI A OUVERT LE DROIT PRECEDENT, que dit la date anniversaire `anniversaire` : douze mois avant
/// (art. 9 §1 c : « la date anniversaire correspondant au terme des douze mois suivant la fin du contrat de travail
/// retenue pour l'ouverture »). Aucune ligne qui finit ce jour ou
/// avant ne compte a la readmission (art. 9 §1 a, `affiliation`). Apres une clause de rattrapage, la date anniversaire est
/// fixee « par dérogation, au terme des douze mois suivant la précédente date anniversaire » (art. 9 §1 e) : cette fin en est
/// alors douze mois avant aussi, et non la fin d'un contrat.
pub fn fin_qui_a_ouvert(anniversaire: Jour) -> R<Jour> {
    anniversaire.avant(allocation()?.date_anniversaire.apres)
}

/// L'AFFILIATION A LA FIN DE CONTRAT `fin` (art. 3 ; art. 9 §1 a et b) : les lignes `lignes` de `salarie` dont la fin
/// est dans les 365 jours qui la precedent, 507 heures exigees ; a la readmission (`precedente` : la fin de contrat qui a
/// ouvert le droit precedent), seules comptent les lignes qui finissent apres elle, et, faute des 507 heures, la fenetre
/// s'allonge de 30 jours en 30 jours (42 heures de plus chaque fois) tant qu'elle ne remonte pas a `precedente`. Rendue :
/// la fenetre ou il manque le moins, la plus courte a egalite.
/// LES PERIODES INDEMNISEES `periodes` (annexes VIII et X, art. 3 §3 et §4 ; `cumul::NatureDeLaPeriode`) : celles qui
/// comptent des heures y ajoutent cinq heures par jour de la fenetre ; celles qui l'allongent l'allongent d'autant
/// (`cumul::fenetre_des_droits`). Un droit deja ouvert, que demande une affection de longue duree (art. 3 §3 c), se
/// dit par la readmission (`precedente`).
#[allow(clippy::too_many_arguments)]
pub fn affiliation(c: &Constantes, r: &Readmission, lignes: &[Declare], periodes: &[PeriodeIndemnisee], salarie: &IdSalarie, fin: Jour, precedente: Option<Jour>, naissance: Option<Jour>) -> R<Affiliation> {
    let siennes: Vec<Declare> = match precedente {
        Some(p) => lignes.iter().filter(|l| l.fin > p).cloned().collect(),
        None => lignes.to_vec(),
    };
    let droit_ouvert = precedente.is_some();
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

/// LE JOUR BUTOIR : le dernier jour ou, sans contrat de plus, l'affiliation a une fin de contrat demande ce qu'elle
/// demande a `fin` ; le lendemain, une ligne sort de la fenetre (art. 3 ; allongee a la readmission, art. 9 §1 b) et il
/// en faut davantage. Ce n'est pas une
/// echeance de France Travail. Rendu : ce jour, et l'affiliation du lendemain ; aucun quand il ne manque jamais davantage
/// (rien ne se compte : il manque deja toutes les heures).
#[derive(Debug, Clone)]
pub struct Butoir {
    pub jour: Jour,
    pub lendemain: Affiliation,
}

/// Le jour butoir apres la fin de `a_la_fin` (voir `Butoir`), compte comme `a_la_fin` (a la readmission, sa
/// `precedente` : la fenetre s'allonge, `affiliation`) : les jours ou une ligne sort d'une fenetre, du plus proche au
/// plus lointain, jusqu'au premier ou il manque davantage qu'a cette fin. Une ligne qui finit le jour L est dans la
/// fenetre des 365 jours jusqu'a L + 364 (`cumul::fenetre_douze_mois`), dans celle allongee de k periodes de 30 jours
/// jusqu'a L + 364 + 30 k ; a la readmission, aucune fenetre ne remonte a la fin de contrat precedente (art. 9 §1 a) :
/// passe la periode qui l'atteindrait, la ligne ne compte plus.
/// Les periodes indemnisees `periodes` (art. 3 §3 et §4) se comptent comme a cette fin : chaque jour d'une periode qui
/// compte des heures sort de la fenetre comme une ligne qui finirait ce jour-la, et les jours qui l'allongent la
/// prolongent d'autant (`cumul::jours_qui_allongent`).
#[allow(clippy::too_many_arguments)]
pub fn butoir(c: &Constantes, r: &Readmission, lignes: &[Declare], periodes: &[PeriodeIndemnisee], salarie: &IdSalarie, naissance: Option<Jour>, a_la_fin: &Affiliation) -> R<Option<Butoir>> {
    let fin = a_la_fin.position.periode.fin();
    let precedente = a_la_fin.precedente;
    let droit_ouvert = precedente.is_some();
    // Les jours qui sortent : la fin de chaque ligne, et chaque jour d'une periode qui compte des heures (cinq heures par
    // jour de la fenetre, art. 3 §3 : ses jours en sortent l'un apres l'autre, celui qui deborde deja le debut de la
    // fenetre compris).
    let premiers = lignes.iter().map(|l| l.fin).chain(
        periodes
            .iter()
            .filter(|p| matches!(p.nature.regle(droit_ouvert), crate::cumul::RegleDeLaPeriode::CinqHeuresParJour { .. }))
            .flat_map(|p| p.periode.jours().collect::<Vec<_>>()),
    );
    let premiers = premiers.filter(|j| precedente.is_none_or(|p| *j > p));
    let mut jours: Vec<Jour> = Vec::new();
    for premier in premiers.collect::<Vec<_>>() {
        // A la readmission, la fenetre s'allonge periode apres periode, jusqu'a la premiere qui passe la fin de contrat
        // precedente.
        let depuis = precedente.map(|p| Duree::ecoulee(&p, &premier));
        let mut allonge = Some(Duree::NULLE);
        while let Some(en_plus) = allonge {
            allonge = depuis.filter(|d| en_plus <= *d).map(|_| en_plus.plus(r.jours_par_periode));
            let fenetre = c.fenetre_jours.plus(en_plus);
            let sortie = premier.apres(fenetre)?;
            jours.push(sortie);
            // Allongee par les arrets (art. 3 §4) : le jour ou elle sort de la fenetre allongee a ce jour-la, jusqu'a
            // ce qu'il ne bouge plus.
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
