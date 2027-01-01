//! LES MESURES : ce qu'un texte dit durer, ne pas depasser, ou valoir en part d'autre chose.

use super::{Calculs, Cas, Lecteur, Lu, Regle};
use crate::mots::NomDeNotion;
use crate::source::Fondement;
use socle::date::{DelaiEnJoursOuvrables, Duree, EnJours, EnMois, JoursOuvres};
use socle::echec::R;
use socle::grandeurs::{Effectif, Heures, Montant, Taux};
use socle::mois::{Annee, Graphie, Mois, MoisDeLAnnee};
use socle::paris::HeureDuJour;
use socle::valeur_de_texte::{Borne, Fois, FractionDeTexte, JourDUneAnnee, Rang, RangDit, TempsDit};

macro_rules! mesures {
    ($($(#[$m:meta])* pub struct $nom:ident { $(pub $champ:ident: $sorte:ty,)* })*) => {
        $($(#[$m])*
        #[derive(Debug, Clone)]
        pub struct $nom {
            $(pub $champ: $sorte,)*
            pub source: Fondement,
        })*
    };
}
pub(crate) use mesures;

mod preavis;
pub use preavis::*;
mod fin_de_contrat;
pub use fin_de_contrat::*;
use fin_de_contrat::Fautes;
mod paquet;
mod regles_generales;
mod bulletin;
mod revenus_de_remplacement;
pub use relevements::{RetenueDesArtistes, RetenueDesNonResidents, TarifDeLaRetenue, TrancheDeLaRetenue};
pub(super) use relevements::PremiereTranche;
pub use revenus_de_remplacement::*;
mod indemnites_journalieres;
pub use indemnites_journalieres::*;
mod conges;
pub use conges::*;
mod alternance;
pub use alternance::*;
mod heures_en_plus;
pub use heures_en_plus::*;
mod maintien;
pub use maintien::*;
mod precarite;
pub use precarite::*;
mod suspensions;
pub use suspensions::*;
mod loi;
pub use loi::*;
mod bordereau;
pub use bordereau::*;
mod activite_partielle;
pub use activite_partielle::*;
mod hors_metropole;
pub use hors_metropole::*;
mod franchise;
pub use franchise::*;
mod valeurs_datees;
pub use valeurs_datees::*;
mod prelevement;
pub use prelevement::*;
mod deduction_forfaitaire;
pub use deduction_forfaitaire::*;
mod risques;
pub use risques::ArreteDeTarification;
mod sante_des_permanents;
pub use sante_des_permanents::*;
mod repartition_de_la_retraite;
pub use repartition_de_la_retraite::*;
mod formation_des_permanents;
pub use formation_des_permanents::*;
mod paiement_a_audiens;
pub use paiement_a_audiens::*;
mod transports;
pub use transports::*;
mod parts;
pub use parts::*;
mod plafond;
pub use plafond::*;
mod proratas;
pub use proratas::*;
mod decisions;
pub use decisions::*;
mod manieres;
pub use manieres::*;
mod allocation;
mod trop_percu;
mod indemnites_des_intermittents;
mod delais;
mod relevements;
mod operations;
pub use operations::*;

mesures! {
    pub struct HeuresAuPlus {
        pub heures: Borne<Heures>,
    }
    pub struct MoyenneAuPlus {
        pub heures: Borne<Heures>,
        pub sur: Duree<EnJours>,
    }
    pub struct EssaiDUnCdi {
        pub duree: Duree<EnMois>,
    }
    pub struct PlafondDUnArtiste {
        pub engagement: Borne<Duree<EnJours>>,
        pub fois_le_plafond_horaire: Fois,
    }
    pub struct DeclarationAvantLEmbauche {
        pub au_plus_tot: Duree<EnJours>,
    }
    pub struct RemiseDuContrat {
        pub delai: DelaiEnJoursOuvrables,
    }
    pub struct CongesALaCaisse {
        pub emploi_continu: Duree<EnMois>,
    }
    /// CE QUE PERD L'INDEMNITE D'UN JOUR A L'ETRANGER, quand on est loge ou nourri.
    pub struct MissionALEtranger {
        pub loge: Taux,
        pub un_repas: Taux,
        pub deux_repas: Taux,
    }
    pub struct RetoursGardes {
        pub pendant: Duree<EnMois>,
    }
    pub struct IndemnitesDejaPercues {
        pub durant: Duree<EnMois>,
    }
    pub struct AbonnementDeTransport {
        pub part: Taux,
    }
    /// LES ECHELONS DE LA GRILLE ADMINISTRATIVE 3090 : chacun a partir d'une anciennete.
    pub struct EchelonsDAnciennete {
        pub depuis: Vec<Borne<Duree<EnMois>>>,
    }
    pub struct FerieChome {
        pub anciennete: Borne<Duree<EnMois>>,
    }
    pub struct RecuPourSoldeDeToutCompte {
        pub denonce_dans: Duree<EnMois>,
    }
    pub struct DemandeDuRemboursement {
        pub dans: Duree<EnMois>,
    }
    pub struct Conservation {
        pub pendant: Duree<EnMois>,
    }
    pub struct ReponseDeLaDgfip {
        pub delai: JoursOuvres,
    }
    /// LA PART DE L'EFFECTIF QUE LES TRAVAILLEURS HANDICAPES DOIVENT FAIRE.
    pub struct PartDeLEffectif {
        pub taux: Taux,
    }
    pub struct LimiteDesDepenses {
        pub limite: Taux,
    }
}

#[derive(Debug, Clone)]
pub struct DureeMaximaleDuTravail {
    pub journee: HeuresAuPlus,
    pub journee_convenue: HeuresAuPlus,
    pub semaine: HeuresAuPlus,
    pub moyenne: MoyenneAuPlus,
}

#[derive(Debug, Clone)]
pub struct EssaisDUnContrat {
    pub cdd: EssaiDUnCdd,
    pub ouvriers_et_employes: EssaiDUnCdi,
    pub maitrise_et_techniciens: EssaiDUnCdi,
    pub cadres: EssaiDUnCdi,
    pub artistes_3090: EssaiDUnCdi,
}

/// TOUTES LES MESURES QUE LEURS PHRASES DISENT.
#[derive(Debug, Clone)]
pub struct Mesures {
    pub duree_maximale_du_travail: DureeMaximaleDuTravail,
    pub essai: EssaisDUnContrat,
    pub autres_plafonds: AutresPlafonds,
    pub limite_de_la_prevoyance: LimiteDeLaPrevoyance,
    pub plafond_d_un_artiste: PlafondDUnArtiste,
    pub declaration_avant_l_embauche: DeclarationAvantLEmbauche,
    pub remise_du_contrat: RemiseDuContrat,
    pub conges_a_la_caisse: CongesALaCaisse,
    pub mission_a_l_etranger: MissionALEtranger,
    pub retours_gardes: RetoursGardes,
    pub indemnites_deja_percues: IndemnitesDejaPercues,
    pub abonnement_de_transport: AbonnementDeTransport,
    pub echelons_3090: EchelonsDAnciennete,
    pub ferie_chome: FerieChome,
    pub preavis: Preavis,
    pub fin_de_contrat: std::sync::Arc<FinDeContrat>,
    pub conges: std::sync::Arc<CongesDeLaLoi>,
    pub heures_en_plus: std::sync::Arc<HeuresEnPlusDeLaLoi>,
    pub maintien_de_salaire: std::sync::Arc<MaintienDeLaLoi>,
    pub precarite: std::sync::Arc<PrecariteDeLaLoi>,
    pub indemnites_journalieres: std::sync::Arc<IndemnitesDeLaCaisse>,
    pub suspensions: std::sync::Arc<Vec<ProprietesDeSuspension>>,
    pub recu_pour_solde_de_tout_compte: RecuPourSoldeDeToutCompte,
    pub demande_du_remboursement_de_l_activite_partielle: DemandeDuRemboursement,
    pub conservation_des_bulletins: Conservation,
    pub conservation_du_registre: Conservation,
    pub reponse_de_la_dgfip: ReponseDeLaDgfip,
    pub obligation_d_emploi: PartDeLEffectif,
    pub depenses_deductibles: LimiteDesDepenses,
    pub travailleurs_handicapes: ContributionDesHandicapes,
    pub contribution_supplementaire_a_l_apprentissage: ContributionSupplementaire,
    pub suite_d_un_cdd: SuiteDUnCdd,
    pub taux_de_prelevement_transmis: TauxDePrelevementTransmis,
    pub depot_de_la_dsn: DepotDeLaDsn,
    pub salaire_du_cirque: SalaireDuCirque,
    pub mensualisation: Mensualisation,
    pub abonnement_exonere: AbonnementExonere,
    pub mois_incomplet_d_un_artiste_1285: MoisIncompletDUnArtiste,
    pub exoneration_de_la_taxe_d_apprentissage: ExonerationDeLaTaxeDApprentissage,
    pub affectation_sur_un_lieu: AffectationSurUnLieu,
    pub cddu_audiovisuel_2642: CdduAudiovisuel,
    pub declarations_de_l_annee: DeclarationsDeLAnnee,
    pub majoration_du_chomage: MajorationDuChomage,
    pub contrat_court: ContratCourt,
    pub proratas: Proratas,
    pub versements_de_la_taxe_sur_les_salaires: VersementsDeLaTaxe,
    pub etablissement_neuf: EtablissementNeuf,
    pub codes_du_bordereau: CodesDuBordereau,
    pub cessation_d_activite: CessationDActivite,
    pub decisions: Decisions,
    pub manieres: Manieres,
    pub parts: Parts,
    pub transports: Transports,
    pub activite_partielle: ActivitePartielle,
    pub franchise_de_tva: FranchiseDeTva,
    pub relevements: Relevements,
    pub prelevement_sans_taux_transmis: std::sync::Arc<PrelevementSansTauxTransmis>,
    pub deduction_des_professions: DeductionDesProfessions,
    pub arretes_de_tarification: ValeursDatees<ArreteDeTarification>,
    pub sante_des_permanents: SanteDesPermanents,
    pub repartition_de_la_retraite: RepartitionDeLaRetraite,
    pub formation_des_permanents: FormationDesPermanents,
    pub paiement_a_audiens: PaiementAAudiens,
    pub majorations_des_conges: MajorationsDesConges,
    pub frais_hors_metropole: FraisHorsMetropole,
    pub apprentissage: std::sync::Arc<ApprentissageDeLaLoi>,
    pub professionnalisation: ProfessionnalisationDeLaLoi,
    pub stage: StageDeLaLoi,
    pub service_civique: ServiceCiviqueDeLAgence,
    pub allocation: std::sync::Arc<crate::allocation::Allocation>,
    pub trop_percu: std::sync::Arc<crate::trop_percu::LimitesDuTropPercu>,
    pub maternite: std::sync::Arc<crate::maternite::Maternite>,
    pub maladie: std::sync::Arc<crate::maladie::Maladie>,
    pub fetes: std::sync::Arc<Vec<crate::feries::Fete>>,
    pub echeancier: std::sync::Arc<crate::echeancier::Echeancier>,
    pub obligations: std::sync::Arc<crate::obligations::BaseDesObligations>,
    pub plafonds_de_la_quotite: Vec<crate::natures::PlafondDUneUnite>,
    pub regles: std::sync::Arc<crate::regles::Regles>,
    formules: Vec<String>,
}

impl Calculs {
    /// LES MESURES QUE LA GRAMMAIRE A LUES.
    pub fn formules_des_mesures(&self) -> &[String] {
        &self.mesures.formules
    }
}

/// COMMENT UN TEXTE POSE UNE VALEUR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rapport {
    Vaut,
    InferieurA,
    AuPlus,
    AuMoins,
    AuDela,
    Sur,
}

impl Rapport {
    /// Le mot qui le pose, quand la limite n'est pas chiffree.
    fn mot(self) -> Option<Lu> {
        Some(Lu::Regle(match self {
            Rapport::InferieurA => Regle::InferieurA,
            Rapport::AuPlus => Regle::DansLaLimiteDe,
            Rapport::AuMoins => Regle::AuMoins,
            Rapport::AuDela => Regle::AuDelaDe,
            Rapport::Vaut | Rapport::Sur => return None,
        }))
    }

    fn dit(self) -> &'static str {
        match self {
            Rapport::Vaut => "=",
            Rapport::InferieurA => "<",
            Rapport::AuPlus => "≤",
            Rapport::AuMoins => "≥",
            Rapport::AuDela => ">",
            Rapport::Sur => "sur",
        }
    }
}

/// Le mois ou une somme doit etre payee.
#[derive(Debug, Clone, Copy)]
struct Exigible(MoisDeLAnnee);

/// UNE VALEUR QU'UN TEXTE PEUT DIRE D'UNE MESURE.
trait ValeurLue: Sized + Copy {
    fn de(lu: &Lu) -> Option<Self>;
}

impl ValeurLue for Heures {
    fn de(lu: &Lu) -> Option<Heures> {
        if let Lu::Temps(TempsDit::Heures(h)) = lu { Some(*h) } else { None }
    }
}

impl ValeurLue for Duree<EnJours> {
    fn de(lu: &Lu) -> Option<Duree<EnJours>> {
        if let Lu::Temps(TempsDit::Jours(d)) = lu { Some(*d) } else { None }
    }
}

impl ValeurLue for Duree<EnMois> {
    fn de(lu: &Lu) -> Option<Duree<EnMois>> {
        match lu {
            Lu::Temps(TempsDit::Mois(d)) | Lu::Pendant(d) => Some(*d),
            Lu::Mois(n) => n.en_mois_entiers().ok(),
            _ => None,
        }
    }
}

impl ValeurLue for DelaiEnJoursOuvrables {
    fn de(lu: &Lu) -> Option<DelaiEnJoursOuvrables> {
        if let Lu::Temps(TempsDit::JoursOuvrables(d)) = lu { Some(*d) } else { None }
    }
}

impl ValeurLue for JoursOuvres {
    fn de(lu: &Lu) -> Option<JoursOuvres> {
        if let Lu::Temps(TempsDit::JoursOuvres(d)) = lu { Some(*d) } else { None }
    }
}

impl ValeurLue for Taux {
    fn de(lu: &Lu) -> Option<Taux> {
        if let Lu::Taux(t) = lu { Some(*t) } else { None }
    }
}

impl ValeurLue for Rang<EnMois> {
    fn de(lu: &Lu) -> Option<Rang<EnMois>> {
        if let Lu::Rang(RangDit::Mois(r)) = lu { Some(*r) } else { None }
    }
}

impl ValeurLue for Rang<EnJours> {
    fn de(lu: &Lu) -> Option<Rang<EnJours>> {
        if let Lu::Rang(RangDit::Jours(r)) = lu { Some(*r) } else { None }
    }
}

impl ValeurLue for FractionDeTexte {
    fn de(lu: &Lu) -> Option<FractionDeTexte> {
        if let Lu::Fraction(f) = lu { Some(*f) } else { None }
    }
}

impl ValeurLue for HeureDuJour {
    fn de(lu: &Lu) -> Option<HeureDuJour> {
        if let Lu::Heure(h) = lu { Some(*h) } else { None }
    }
}

impl ValeurLue for Mois {
    fn de(lu: &Lu) -> Option<Mois> {
        if let Lu::MoisCivil(m) = lu { Some(*m) } else { None }
    }
}

impl ValeurLue for MoisDeLAnnee {
    fn de(lu: &Lu) -> Option<MoisDeLAnnee> {
        if let Lu::MoisDeLAnnee(m) = lu { Some(*m) } else { None }
    }
}

impl ValeurLue for Exigible {
    fn de(lu: &Lu) -> Option<Exigible> {
        if let Lu::Exigible(m) = lu { Some(Exigible(*m)) } else { None }
    }
}

impl ValeurLue for (Annee, Annee) {
    fn de(lu: &Lu) -> Option<(Annee, Annee)> {
        if let Lu::Periode(debut, fin) = lu { Some((debut.annee(), fin.annee())) } else { None }
    }
}

impl ValeurLue for Effectif {
    fn de(lu: &Lu) -> Option<Effectif> {
        if let Lu::Cas(Cas::MoinsDe(n), _) | Lu::PlusDeSalaries(n) = lu { Some(*n) } else { None }
    }
}

impl ValeurLue for Montant {
    fn de(lu: &Lu) -> Option<Montant> {
        if let Lu::Montant(m) = lu { Some(*m) } else { None }
    }
}

impl ValeurLue for Annee {
    fn de(lu: &Lu) -> Option<Annee> {
        if let Lu::Annee(a) = lu { Some(*a) } else { None }
    }
}

impl ValeurLue for JourDUneAnnee {
    fn de(lu: &Lu) -> Option<JourDUneAnnee> {
        if let Lu::JourDeLAnnee(j) = lu { Some(*j) } else { None }
    }
}

impl ValeurLue for Fois {
    fn de(lu: &Lu) -> Option<Fois> {
        if let Lu::Nombre(n) = lu { Some(Fois::dit(*n)) } else { None }
    }
}

fn en_mots_du_calcul(lu: &Lu) -> Option<String> {
    use socle::texte::virgule;
    Some(match lu {
        Lu::Temps(t) => t.to_string(),
        Lu::Pendant(d) => d.to_string(),
        Lu::Mois(n) => n.en_mois_entiers().ok()?.to_string(),
        Lu::Taux(t) => format!("{} %", virgule(*t)),
        Lu::Montant(m) => format!("{} €", virgule(*m)),
        Lu::Kilometres(k) => format!("{} km", virgule(*k)),
        Lu::Annee(a) => a.to_string(),
        Lu::JourDeLAnnee(j) => j.to_string(),
        Lu::Nombre(n) => format!("{} fois", virgule(*n)),
        Lu::Rang(RangDit::Mois(r)) => format!("{} mois", r),
        Lu::Rang(RangDit::Jours(r)) => format!("{} jour", r),
        Lu::Rang(RangDit::Annees(r)) => format!("année qui finit au {} mois", r),
        Lu::Ages(a) => a.to_string(),
        Lu::Points(p) => format!("{} points", socle::texte::virgule(*p)),
        Lu::JourDuMois(j) => format!("le {} du mois", j.a_ecrire()),
        Lu::Fraction(f) => f.to_string(),
        Lu::Diviseur(d) => format!("1/{}", virgule(*d)),
        Lu::JoursOuvrables(j) => format!("{} jours ouvrables", virgule(*j)),
        Lu::DernieresPaies(p) => format!("{} dernières paies", p.combien()),
        Lu::Jour(j) => j.jj_mm_aaaa(),
        Lu::PartDeMois(f) => format!("{} de mois", f),
        Lu::Heure(h) => h.to_string(),
        Lu::MoisCivil(m) => m.to_string(),
        Lu::MoisDeLAnnee(m) => m.nom(Graphie::Accentuee).to_string(),
        Lu::Exigible(m) => format!("exigible en {}", m.nom(Graphie::Accentuee)),
        Lu::Periode(debut, fin) => format!("de {} à {}", debut.annee(), fin.annee()),
        Lu::Cas(Cas::MoinsDe(n), _) | Lu::PlusDeSalaries(n) => format!("{} salariés", virgule(*n)),
        _ => return None,
    })
}

/// CE QU'UN TEXTE DIT D'UNE MESURE : ses valeurs, dans l'ordre, chacune avec ce qui la suit.
struct Dite<'l, 'a> {
    lecteur: &'l Lecteur<'a>,
    textes: &'l Fondement,
    valeurs: std::vec::IntoIter<(Rapport, Lu, Vec<Lu>)>,
    nie: bool,
}

impl Dite<'_, '_> {
    fn faute(&self, quoi: &str) -> socle::echec::Echec {
        match self.textes.sources().first() {
            Some(s) => self.lecteur.faute(s, quoi),
            None => socle::fichiers::absent("le texte d'une mesure"),
        }
    }

    fn suivante<V: ValeurLue>(&mut self) -> R<(Rapport, V)> {
        let dite = self.valeurs.next().and_then(|(r, lu, _)| Some((r, V::de(&lu)?)));
        dite.ok_or_else(|| self.faute("elle ne dit pas la valeur qu'on y cherche"))
    }

    fn posee<V: ValeurLue>(&mut self, attendu: Rapport) -> R<V> {
        match self.suivante()? {
            (r, v) if r == attendu => Ok(v),
            _ => Err(self.faute("elle pose sa valeur autrement que le calcul l'attend")),
        }
    }

    fn borne<V: ValeurLue + PartialOrd>(&mut self) -> R<Borne<V>> {
        match self.suivante()? {
            (Rapport::InferieurA, v) => Ok(Borne::moins_de(v)),
            (Rapport::AuPlus, v) => Ok(Borne::au_plus(v)),
            (Rapport::AuMoins, v) => Ok(Borne::au_moins(v)),
            (Rapport::AuDela, v) => Ok(Borne::au_dela(v)),
            (Rapport::Vaut | Rapport::Sur, _) => Err(self.faute("elle ne dit ni un minimum, ni un maximum")),
        }
    }

    /// Toutes ses valeurs sont prises.
    fn finie(mut self) -> R<()> {
        match self.valeurs.next() {
            None => Ok(()),
            Some(_) => Err(self.faute("elle dit une valeur que le calcul ne prend pas")),
        }
    }
}

pub(super) fn notion(nom: &'static str) -> Lu {
    Lu::Notion(NomDeNotion::du_moteur(nom))
}

/// Ce que le texte nie.
const NIE: Lu = Lu::Regle(Regle::Nie);

/// Le texte affirme ou nie, et le calcul prend sa reponse.
const OUI_OU_NON: Lu = Lu::Regle(Regle::Ne);

/// Une limite que le texte nomme sans la chiffrer ; une indemnite en est une quand aucune valeur ne la suit.
fn limite_nommee(lu: &Lu, suite: impl Iterator<Item = Lu>) -> bool {
    let mut suite = suite.peekable();
    // « supérieure à un plafond de 33,78 € ».
    if *lu == Lu::Mot(super::MotDeLaPaie::Plafond) && matches!(suite.peek(), Some(Lu::Montant(_))) {
        return false;
    }
    *lu == notion("indemnite") && !suite.into_iter().any(|l| en_mots_du_calcul(&l).is_some())
        || [Lu::Mot(super::MotDeLaPaie::Plafond), Lu::Regle(Regle::AuProrata), Lu::Regle(Regle::Divise)].contains(lu)
        || ["accord_collectif", "collectif", "duree_legale", "realite", "plus_petit_des_montants", "plus_grand_des_montants", "montants_prevus", "gain_net", "dernier", "saisissable", "forfaitaire", "obligation", "chiffre_determine"].iter().any(|nom| *lu == notion(nom))
}

impl<'a> Lecteur<'a> {
    /// CE QUE CES TEXTES DISENT, s'ils parlent de `sujets`, de tous et de rien d'autre.
    fn mesure<'l>(&'l self, textes: &'l Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<Dite<'l, 'a>> {
        let mut valeurs: Vec<(Rapport, Lu, Vec<Lu>)> = Vec::new();
        let mut nie_une_fois = false;
        for s in textes.sources() {
            let (mut dits, mut posees) = (Vec::new(), Vec::new());
            let (mut nies, mut rapport) = (0_usize, None::<Rapport>);
            // Les valeurs dites avant la derniere negation : une valeur entre elle et une limite les separe.
            let combien = |posees: &[(Rapport, Option<Lu>, Vec<Lu>)]| posees.iter().filter(|(r, ..)| *r != Rapport::Sur).count();
            let mut avant_de_nier = 0;
            let (mut suit_un_et, mut entre) = (false, false);
            let mut de_trop: Vec<String> = Vec::new();
            let mut lus = self.lire(s)?.into_iter().peekable();
            while let Some(lu) = lus.next() {
                // « dans la limite de A et de B » borne A et B.
                let et_aussi = std::mem::replace(&mut suit_un_et, lu == Lu::Regle(Regle::Et));
                let pose = match lu {
                    // « ni être inférieure à A, ni être supérieure à B » : chaque « ni » nie.
                    Lu::Regle(Regle::Ni) if matches!(lus.peek(), Some(Lu::Regle(Regle::InferieurA | Regle::AuDelaDe))) => {
                        if !posees.is_empty() {
                            nies += 1;
                            avant_de_nier = combien(&posees);
                            dits.push(notion("pouvoir"));
                        }
                        continue;
                    }
                    Lu::Regle(Regle::Nie) => {
                        nies += 1;
                        avant_de_nier = combien(&posees);
                        continue;
                    }
                    Lu::Regle(Regle::AuDelaDe | Regle::Depasse) => match nies.checked_sub(1).filter(|_| avant_de_nier == combien(&posees)) {
                        Some(reste) => {
                            nies = reste;
                            Rapport::AuPlus
                        }
                        None => Rapport::AuDela,
                    },
                    Lu::Regle(Regle::DansLaLimiteDe | Regle::Maximale | Regle::Jusqu) => Rapport::AuPlus,
                    Lu::Regle(Regle::AuMoins | Regle::Minimale) => Rapport::AuMoins,
                    Lu::Regle(Regle::AuMoinsEgale) if lus.peek().is_some_and(|l| en_mots_du_calcul(l).is_some()) => Rapport::AuMoins,
                    // « entre A et moins de B ».
                    Lu::Regle(Regle::InferieurA) if std::mem::take(&mut entre) => Rapport::InferieurA,
                    // « ne peut être inférieur à ».
                    Lu::Regle(Regle::InferieurA) if nies == 0 || dits.iter().rev().find(|d| **d != notion("respectivement")) == Some(&notion("pouvoir")) && lus.peek().is_some_and(|l| en_mots_du_calcul(l).is_some()) => match nies.checked_sub(1) {
                        Some(reste) => {
                            nies = reste;
                            Rapport::AuMoins
                        }
                        None => Rapport::InferieurA,
                    },
                    // « entre A et B » : au moins A, au plus B.
                    Lu::Regle(Regle::Entre) => {
                        entre = true;
                        Rapport::AuMoins
                    }
                    // « dès que le temps de travail atteint six heures ».
                    Lu::Regle(Regle::Atteint) if lus.peek().is_some_and(|l| en_mots_du_calcul(l).is_some()) => Rapport::AuMoins,
                    // « il compte huit mois d'ancienneté ».
                    lu if lu == notion("compter") && lus.peek().is_some_and(|l| matches!(l, Lu::Temps(_) | Lu::Mois(_))) => {
                        dits.push(lu);
                        Rapport::AuMoins
                    }
                    // « un mois après trois mois ».
                    lu if lu == notion("apres") && lus.peek().is_some_and(|l| matches!(l, Lu::Temps(_) | Lu::Mois(_))) => Rapport::AuDela,
                    Lu::Regle(Regle::SurUnePeriodeDe) => {
                        posees.push((Rapport::Sur, None, Vec::new()));
                        continue;
                    }
                    // Un effectif porte son sens avec lui.
                    Lu::Cas(Cas::MoinsDe(_), _) | Lu::PlusDeSalaries(_) => {
                        if rapport.is_some() {
                            return Err(self.faute(s, "elle borne deux fois le même effectif"));
                        }
                        let sens = match lu {
                            Lu::Cas(_, true) => Rapport::InferieurA,
                            Lu::Cas(_, false) => Rapport::AuMoins,
                            _ => Rapport::AuDela,
                        };
                        posees.push((sens, Some(lu), Vec::new()));
                        continue;
                    }
                    // « ne dépasse pas celle applicable en application de l'article » : la limite est dans un autre texte.
                    Lu::Article(_) if rapport == Some(Rapport::AuPlus) && !lus.clone().any(|l| en_mots_du_calcul(&l).is_some()) => {
                        dits.extend(rapport.take().and_then(Rapport::mot));
                        continue;
                    }
                    // De qui elle parle, ou a quel texte elle renvoie.
                    Lu::Qui(_) | Lu::Article(_) | Lu::PrevuPar(_) | Lu::Rubrique(_) | Lu::Regle(Regle::Et | Regle::Ou | Regle::Fois | Regle::Plus | Regle::EgaleAu | Regle::Pendant | Regle::LeSien | Regle::En) => continue,
                    lu if en_mots_du_calcul(&lu).is_some() => {
                        match posees.last_mut() {
                            Some((Rapport::Sur, sur @ None, _)) => *sur = Some(lu),
                            avant => {
                                let limite = avant.filter(|(r, avant, _)| et_aussi && (*r == Rapport::AuPlus || *r == Rapport::AuMoins && matches!(lu, Lu::Taux(_))) && avant.as_ref().is_some_and(|a| matches!(a, Lu::Taux(_)) == matches!(lu, Lu::Taux(_)))).map(|(r, ..)| *r);
                                let limite = (et_aussi && std::mem::take(&mut entre)).then_some(Rapport::AuPlus).or(limite);
                                // « sur 90 % au moins ».
                                let au_moins = rapport.is_none() && limite.is_none() && matches!(lu, Lu::Taux(_) | Lu::Mois(_)) && lus.peek() == Some(&Lu::Regle(Regle::AuMoins)) && !lus.clone().nth(1).is_some_and(|l| en_mots_du_calcul(&l).is_some());
                                // « 300 € au maximum ».
                                let au_plus = rapport.is_none() && limite.is_none() && matches!(lu, Lu::Montant(_)) && lus.peek() == Some(&Lu::Regle(Regle::Maximale)) && !lus.clone().nth(1).is_some_and(|l| en_mots_du_calcul(&l).is_some());
                                let limite = limite.or(au_moins.then_some(Rapport::AuMoins)).or(au_plus.then_some(Rapport::AuPlus));
                                if au_moins || au_plus {
                                    lus.next();
                                }
                                let pose = match rapport.take().or(limite) {
                                    Some(r) => r,
                                    None => Rapport::Vaut,
                                };
                                posees.push((pose, Some(lu), Vec::new()));
                            }
                        }
                        continue;
                    }
                    lu => {
                        // « ne peut excéder celui fixé par la convention » : la limite est dans un autre texte.
                        if limite_nommee(&lu, lus.clone()) {
                            dits.extend(rapport.take().and_then(Rapport::mot));
                        }
                        if !sujets.contains(&lu) {
                            de_trop.push(self.nom_de(&lu));
                        }
                        if let Some((_, _, apres)) = posees.last_mut() {
                            apres.push(lu.clone());
                        }
                        dits.push(lu);
                        continue;
                    }
                };
                if rapport.replace(pose).is_some_and(|avant| avant != pose) {
                    return Err(self.faute(s, "elle dit à la fois un minimum et un maximum"));
                }
            }
            dits.extend(std::iter::repeat_n(NIE, nies));
            nie_une_fois |= nies == 1;
            if rapport.is_some() {
                return Err(self.faute(s, "elle dit une limite, et pas sa valeur"));
            }
            let tus: Vec<String> = sujets.iter().filter(|x| **x != OUI_OU_NON && !dits.contains(x)).map(|x| self.nom_de(x)).collect();
            if !de_trop.is_empty() || !tus.is_empty() {
                let dites = [("elle parle aussi de", de_trop), ("elle ne parle pas de", tus)].into_iter().filter(|(_, mots)| !mots.is_empty()).map(|(quoi, mots)| format!("{} « {} »", quoi, mots.join(" », « ")));
                return Err(self.faute(s, &dites.collect::<Vec<_>>().join(", et ")));
            }
            let attendus = sujets.iter().filter(|x| **x == NIE).count();
            if nies != attendus && !(sujets.contains(&OUI_OU_NON) && nies < 2) {
                return Err(self.faute(s, "elle dit le contraire de ce que le calcul attend"));
            }
            let lues = posees.into_iter().map(|(r, lu, apres)| lu.map(|lu| (r, lu, apres))).collect::<Option<Vec<_>>>().ok_or_else(|| self.faute(s, "elle ne dit pas sur combien de temps"))?;
            let nommes: Vec<String> = dits.iter().map(|l| self.nom_de(l)).collect();
            let mut formule = format!("[{}]", nommes.join(", "));
            for (r, lu, _) in &lues {
                formule.extend([" ", r.dit(), " "].map(str::to_string).into_iter().chain(en_mots_du_calcul(lu)));
            }
            formules.push(formule);
            valeurs.extend(lues);
        }
        Ok(Dite { lecteur: self, textes, valeurs: valeurs.into_iter(), nie: nie_une_fois })
    }

    /// Ce mot, comme sa facon la plus courte l'ecrit.
    fn nom_de(&self, lu: &Lu) -> String {
        match self.facons.iter().filter(|(_, l)| l == lu).min_by_key(|(f, _)| f.len()) {
            Some((f, _)) => f.join(" "),
            None => format!("{:?}", lu),
        }
    }

    pub(super) fn mesures(&self) -> R<Mesures> {
        let t = &self.mots.mesures;
        let mut formules = Vec::new();
        macro_rules! lire {
            ($textes:expr, [$($sujet:expr),* $(,)?], |$d:ident| $prise:expr) => {{
                let mut $d = self.mesure($textes, &[$($sujet),*], &mut formules)?;
                let prise = $prise;
                $d.finie()?;
                prise
            }};
        }
        let n = notion;
        let d = &t.duree_du_travail;
        let par_semaine = || n("hebdomadaire");
        let ensemble = |textes: &[&Fondement]| Fondement::reunis(textes.to_vec()).ok_or_else(|| socle::fichiers::absent("le texte d'une mesure"));
        let journee = HeuresAuPlus { heures: lire!(&d.journee, [n("quotidienne"), n("travail_effectif"), n("pouvoir"), Lu::Regle(Regle::Sauf), Lu::Regle(Regle::Lorsque), n("derogation"), n("inspecteur_du_travail"), n("urgence")], |x| x.borne()?), source: d.journee.clone() };
        let journee_convenue = HeuresAuPlus { heures: lire!(&d.journee_convenue, [n("accord_collectif"), n("defaut"), n("pouvoir"), n("depassement"), n("quotidienne"), n("travail_effectif"), Lu::Regle(Regle::Lorsque), n("activite_accrue"), n("organisation_de_l_entreprise"), Lu::Regle(Regle::SousReserveQue)], |x| x.borne()?), source: d.journee_convenue.clone() };
        let au_plus_par_semaine = lire!(&d.semaine, [par_semaine()], |x| x.borne()?);
        lire!(&d.semaine_autorisee, [Lu::Regle(Regle::Lorsque), n("circonstances_exceptionnelles"), n("depassement"), n("pouvoir"), n("autorise"), n("autorite_administrative"), par_semaine()], |x| x.posee::<Heures>(Rapport::AuPlus)?);
        let (heures, sur) = lire!(&d.moyenne, [n("pouvoir"), par_semaine(), Lu::Regle(Regle::Sauf)], |x| {
            let sur = x.posee(Rapport::Sur)?;
            (x.borne::<Heures>()?, sur)
        });
        lire!(&d.moyenne_convenue, [n("accord_collectif"), n("defaut"), n("pouvoir"), n("depassement"), Lu::Regle(Regle::SousReserveQue), par_semaine()], |x| {
            let depasse: Heures = x.posee(Rapport::Vaut)?;
            let periodes: [Duree<EnJours>; 2] = [x.posee(Rapport::Sur)?, x.posee(Rapport::Sur)?];
            if depasse != heures.nombre() || periodes != [sur, sur] {
                return Err(x.faute("elle dépasse une autre durée que celle de la loi"));
            }
            x.posee::<Heures>(Rapport::AuPlus)?
        });
        lire!(&d.moyenne_autorisee, [n("defaut"), n("depassement"), n("autorise"), n("autorite_administrative"), par_semaine()], |x| x.posee::<Heures>(Rapport::AuPlus)?);
        let duree_maximale_du_travail = DureeMaximaleDuTravail {
            journee,
            journee_convenue,
            semaine: HeuresAuPlus { heures: au_plus_par_semaine, source: ensemble(&[&d.semaine, &d.semaine_autorisee])? },
            moyenne: MoyenneAuPlus { heures, sur, source: ensemble(&[&d.moyenne, &d.moyenne_convenue, &d.moyenne_autorisee])? },
        };

        let e = &t.essai;
        let (contrat, cdi, peut, essai) = (n("contrat_de_travail"), n("duree_indeterminee"), n("pouvoir"), n("periode_d_essai"));
        let essai_d = |textes: &Fondement, duree| EssaiDUnCdi { duree, source: textes.clone() };
        let essai = EssaisDUnContrat {
            cdd: self.essai_d_un_cdd(&e.cdd, &mut formules)?,
            ouvriers_et_employes: essai_d(&e.ouvriers_et_employes, lire!(&e.ouvriers_et_employes, [contrat.clone(), cdi.clone(), peut.clone(), essai.clone(), n("ouvriers"), n("employes")], |x| x.posee(Rapport::AuPlus)?)),
            maitrise_et_techniciens: essai_d(&e.maitrise_et_techniciens, lire!(&e.maitrise_et_techniciens, [contrat.clone(), cdi.clone(), peut.clone(), essai.clone(), n("agents_de_maitrise"), Lu::Cas(super::Cas::Technicien, true)], |x| x.posee(Rapport::AuPlus)?)),
            cadres: essai_d(&e.cadres, lire!(&e.cadres, [contrat, cdi, peut, essai.clone(), Lu::Pour(super::Pour::Cadre)], |x| x.posee(Rapport::AuPlus)?)),
            artistes_3090: essai_d(&e.artistes_3090, lire!(&e.artistes_3090, [Lu::Regle(Regle::Sauf), n("annexes_par_secteur"), essai, Lu::Cas(super::Cas::Artiste, true), n("travail_effectif")], |x| x.posee(Rapport::Vaut)?)),
        };

        let (engagement, fois_le_plafond_horaire) = lire!(&t.plafond_d_un_artiste, [n("engagement"), n("continu"), Lu::Mot(super::MotDeLaPaie::Plafond), n("journee"), Lu::Cas(super::Cas::Artiste, true), n("horaire"), Lu::Regle(Regle::QuelQueSoit), n("heure"), Lu::Regle(Regle::Effectue)], |x| (x.borne()?, x.posee(Rapport::Vaut)?));

        let embauche = &t.declaration_avant_l_embauche;
        lire!(&embauche.principe, [n("embauche"), NIE, n("pouvoir"), n("seulement_apres"), n("declaration"), n("protection_sociale")], |_x| ());
        let au_plus_tot = lire!(&embauche.au_plus_tot, [n("declaration"), n("au_plus_tot"), n("avant"), n("embauche")], |x| x.posee(Rapport::Vaut)?);

        let mission_a_l_etranger = {
            let textes = &t.mission_a_l_etranger;
            let (loge, nourri, un, deux, midi, soir) = (n("loge"), n("nourri"), n("un_des_repas"), n("les_repas"), n("midi"), n("soir"));
            let (reduits, quand) = (Lu::Regle(Regle::ReduitDe), Lu::Regle(Regle::Lorsque));
            let d = self.mesure(textes, &[n("etranger"), n("mission"), reduits, quand.clone(), loge.clone(), nourri.clone(), un.clone(), deux.clone(), midi.clone(), soir.clone()], &mut formules)?;
            let faute = d.faute("elle ne dit pas ce que perd l'indemnité quand on est logé ou nourri");
            match &d.valeurs.collect::<Vec<_>>()[..] {
                [(Rapport::Vaut, Lu::Taux(loge_de), a), (Rapport::Vaut, Lu::Taux(un_repas), b), (Rapport::Vaut, Lu::Taux(deux_repas), c)] if *a == [quand.clone(), loge] && *b == [quand.clone(), nourri.clone(), un, midi.clone(), soir.clone()] && *c == [quand, nourri, deux, midi, soir] => {
                    MissionALEtranger { loge: *loge_de, un_repas: *un_repas, deux_repas: *deux_repas, source: textes.clone() }
                }
                _ => return Err(faute),
            }
        };

        let remise_du_contrat = RemiseDuContrat { delai: lire!(&t.remise_du_contrat, [n("contrat_de_travail"), Lu::Regle(Regle::AuPlusTard), n("embauche")], |x| x.posee(Rapport::Vaut)?), source: t.remise_du_contrat.clone() };
        let conges_a_la_caisse = CongesALaCaisse { emploi_continu: lire!(&t.conges_a_la_caisse, [n("caisse_de_conges_payes"), n("personnel_artistique_et_technique"), NIE, n("employe"), n("continu"), n("avant"), n("demande"), n("conge")], |x| x.posee(Rapport::Vaut)?), source: t.conges_a_la_caisse.clone() };
        let retours_gardes = RetoursGardes { pendant: lire!(&t.retours_gardes, [n("retours"), n("retention"), n("plate_forme_de_la_dsn")], |x| x.posee(Rapport::Vaut)?), source: t.retours_gardes.clone() };
        let indemnites_deja_percues = IndemnitesDejaPercues { durant: self.durant_les_mois_d_avant(&t.indemnites_deja_percues, &mut formules)?, source: t.indemnites_deja_percues.clone() };
        let abonnement_de_transport = AbonnementDeTransport { part: lire!(&t.abonnement_de_transport, [n("prise_en_charge"), n("titre_d_abonnement"), n("cout")], |x| x.posee(Rapport::Vaut)?), source: t.abonnement_de_transport.clone() };
        let echelons_3090 = EchelonsDAnciennete { depuis: lire!(&t.echelons_3090, [n("present"), n("fonction")], |x| [x.borne()?, x.borne()?, x.borne()?, x.borne()?].to_vec()), source: t.echelons_3090.clone() };
        let ferie_chome = FerieChome { anciennete: lire!(&t.ferie_chome, [n("chomage"), n("jour_ferie"), NIE, n("pouvoir"), n("perte"), Lu::Mot(super::MotDeLaPaie::Remuneration), n("anciennete")], |x| x.borne()?), source: t.ferie_chome.clone() };
        let recu_pour_solde_de_tout_compte = RecuPourSoldeDeToutCompte { denonce_dans: lire!(&t.recu_pour_solde_de_tout_compte, [n("recu_pour_solde_de_tout_compte"), n("pouvoir"), n("denonciation"), n("apres"), n("au_dela_duquel"), n("liberatoire")], |x| x.posee(Rapport::Vaut)?), source: t.recu_pour_solde_de_tout_compte.clone() };
        let demande = &t.demande_du_remboursement_de_l_activite_partielle;
        let demande_du_remboursement_de_l_activite_partielle = DemandeDuRemboursement {
            dans: lire!(demande, [n("prescription"), n("creancier"), n("organisme_de_l_assurance_chomage"), n("creance"), n("allocation"), NIE, n("demande"), n("autorite_administrative"), n("terme"), n("autorise"), n("activite_partielle")], |x| x.posee(Rapport::Vaut)?),
            source: demande.clone(),
        };
        let conservation_des_bulletins = Conservation { pendant: lire!(&t.conservation_des_bulletins, [n("conservation"), n("bulletin_de_paie")], |x| x.posee(Rapport::Vaut)?), source: t.conservation_des_bulletins.clone() };
        let conservation_du_registre = Conservation { pendant: lire!(&t.conservation_du_registre, [n("registre_du_personnel"), n("conservation"), n("depart")], |x| x.posee(Rapport::Vaut)?), source: t.conservation_du_registre.clone() };
        let reponse_de_la_dgfip = ReponseDeLaDgfip { delai: lire!(&t.reponse_de_la_dgfip, [n("compte_rendu"), n("mois_du_depot"), n("dsn"), n("declaration"), n("apres"), n("reception"), n("autorite_administrative")], |x| x.posee(Rapport::AuPlus)?), source: t.reponse_de_la_dgfip.clone() };
        let handicapes = &t.travailleurs_handicapes;
        let obligation_d_emploi = PartDeLEffectif { taux: lire!(&handicapes.obligation, [Lu::DesSeuils(super::seuils::MotDesSeuils::EmploiDesTravailleursHandicapes), Lu::Effectif], |x| x.posee(Rapport::AuMoins)?), source: handicapes.obligation.clone() };
        let depenses_deductibles = LimiteDesDepenses { limite: lire!(&handicapes.depenses, [n("pouvoir"), n("deduction"), n("contribution_annuelle"), n("frais"), n("hors_taxes")], |x| x.posee(Rapport::AuPlus)?), source: handicapes.depenses.clone() };

        let du_depot = &t.depot_de_la_dsn;
        let du_cdd = &t.suite_d_un_cdd;
        let (du_versement, d_un_neuf, cesse) = (&t.versements_de_la_taxe_sur_les_salaires, &t.etablissement_neuf, &t.cessation_d_activite);
        let permanents = crate::permanents::regles()?;
        let mut f = Fautes::default();
        let travailleurs_handicapes = f.note(self.contribution_des_handicapes(handicapes, &mut formules));
        let contribution_supplementaire_a_l_apprentissage = f.note(self.contribution_supplementaire(&t.contribution_supplementaire_a_l_apprentissage, &mut formules));
        let suite_d_un_cdd = f.note(self.suite_d_un_cdd(du_cdd, ensemble(&[&du_cdd.reprise, &du_cdd.principe])?, &mut formules));
        let taux_de_prelevement_transmis = f.note(self.taux_de_prelevement_transmis(&t.taux_de_prelevement_transmis, &mut formules));
        let depot_de_la_dsn = f.note(self.depot_de_la_dsn(du_depot, ensemble(&[&du_depot.heure_limite, &du_depot.avance_et_retard])?, &mut formules));
        let salaire_du_cirque = f.note(self.salaire_du_cirque(&t.salaire_du_cirque, &mut formules));
        let (horaire, prevoyance) = (&t.autres_plafonds, &t.limite_de_la_prevoyance);
        let autres_plafonds = f.note(self.autres_plafonds(horaire, ensemble(&[&horaire.annuel, &horaire.horaire, &horaire.heures_de_l_annee, &horaire.arrondi])?, &mut formules));
        let limite_de_la_prevoyance = f.note(self.limite_de_la_prevoyance(prevoyance, ensemble(&[&prevoyance.parts, &prevoyance.au_plus, &prevoyance.plafond_de_l_exemple, &prevoyance.exemple_des_remunerations, &prevoyance.exemple_des_parts, &prevoyance.exemple_du_maximum])?, &mut formules));
        let mensualisation = f.note(self.mensualisation(&t.mensualisation, &mut formules));
        let abonnement_exonere = f.note(self.abonnement_exonere(&t.abonnement_exonere, &mut formules));
        let mois_incomplet_d_un_artiste_1285 = f.note(self.mois_incomplet_d_un_artiste(&t.mois_incomplet_d_un_artiste_1285, &mut formules));
        let exoneration_de_la_taxe_d_apprentissage = f.note(self.exoneration_de_la_taxe_d_apprentissage(&t.exoneration_de_la_taxe_d_apprentissage, &mut formules));
        let affectation_sur_un_lieu = f.note(self.affectation_sur_un_lieu(&t.affectation_sur_un_lieu, ensemble(&[&t.affectation_sur_un_lieu.seconde_baisse, &t.affectation_sur_un_lieu.fin])?, &mut formules));
        let cddu_audiovisuel_2642 = f.note(self.cddu_audiovisuel(&t.cddu_audiovisuel_2642, &mut formules));
        let declarations_de_l_annee = f.note(self.declarations_de_l_annee(&t.declarations_de_l_annee, &mut formules));
        let majoration_du_chomage = f.note(self.majoration_du_chomage(&mut formules));
        let contrat_court = f.note(self.contrat_court(&t.contrat_court, &mut formules));
        let proratas = f.note(self.proratas(&t.proratas, &mut formules));
        let versements_de_la_taxe_sur_les_salaires = f.note(self.versements_de_la_taxe(du_versement, ensemble(&[&du_versement.annuel, &du_versement.mensuel])?, &mut formules));
        let etablissement_neuf = f.note(self.etablissement_neuf(d_un_neuf, ensemble(&[&d_un_neuf.annees, &d_un_neuf.fin])?, &mut formules));
        let codes_du_bordereau = f.note(self.codes_du_bordereau(&t.codes_du_bordereau, &t.mobilite_des_artistes, &mut formules));
        let cessation_d_activite = f.note(self.cessation_d_activite(cesse, ensemble(&[&cesse.assujettissement, &cesse.taxe_d_apprentissage, &cesse.contribution_supplementaire, &cesse.contributions, &cesse.taxe_sur_les_salaires])?, &mut formules));
        let preavis = f.note(self.preavis(&t.preavis, &permanents.preavis, &mut formules));
        let loi_de_finances = f.note(self.entree_en_vigueur(&permanents.loi_de_finances, &mut formules));
        let fin_de_contrat = f.note(self.fin_de_contrat(&permanents, loi_de_finances.as_ref(), &mut formules));
        let conges = f.note(self.conges(&permanents.conges_payes, &mut formules));
        let heures_en_plus = f.note(self.heures_en_plus(&permanents.heures_en_plus, &mut formules));
        let maintien_de_salaire = f.note(self.maintien_de_salaire(&permanents.maintien_de_salaire, &mut formules));
        let precarite = f.note(self.precarite(&permanents.indemnite_precarite, &mut formules));
        let indemnites_journalieres = f.note(self.indemnites_journalieres(&permanents.indemnites_journalieres, loi_de_finances.as_ref(), &mut formules));
        let suspensions = f.note(self.suspensions(&permanents.suspensions, &mut formules));
        let decisions = f.note(self.decisions(&t.decisions, &mut formules));
        let manieres = f.note(self.manieres(&t.manieres, heures_en_plus.as_ref(), &mut formules));
        let parts = f.note(self.parts(&t.parts, &mut formules));
        let transports = f.note(self.transports(&t.transports, &mut formules));
        let activite_partielle = f.note(self.activite_partielle(&t.activite_partielle, &mut formules));
        let frais_hors_metropole = f.note(self.frais_hors_metropole(&t.frais_hors_metropole, &mut formules));
        let franchise_de_tva = f.note(self.franchise_de_tva(&t.franchise_de_tva, &mut formules));
        let releves = f.note(self.relevements(&t.valeurs_datees, &mut formules));
        let prelevement_sans_taux_transmis = f.note(self.prelevement_sans_taux_transmis(&t.prelevement_sans_taux_transmis, &mut formules));
        let deduction_des_professions = f.note(self.deduction_des_professions(&t.deduction_des_professions, &mut formules));
        let arretes_de_tarification = f.note(self.arretes_de_tarification(&t.arretes_de_tarification, &mut formules));
        let sante_des_permanents = f.note(self.sante_des_permanents(&t.sante_des_permanents, &mut formules));
        let repartition_de_la_retraite = f.note(self.repartition_de_la_retraite(&t.repartition_de_la_retraite, &mut formules));
        let formation_des_permanents = f.note(self.formation_des_permanents(&t.formation_des_permanents, &mut formules));
        let paiement_a_audiens = f.note(self.paiement_a_audiens(&t.paiement_a_audiens, &mut formules));
        let majorations_des_conges = f.note(self.majorations_des_conges(&t.majorations_des_conges, &mut formules));
        let allocation = f.note(self.allocation(&*crate::allocation::textes()?, &mut formules));
        let trop_percu = f.note(self.trop_percu(&*crate::trop_percu::textes_livres()?, &mut formules));
        let fetes = f.note(self.fetes(&*crate::feries::textes_livres()?, &mut formules));
        let echeancier = f.note(self.echeancier(&*crate::echeancier::textes_livres()?, &mut formules));
        let obligations = f.note(self.obligations(&*crate::obligations::textes_livres()?, &mut formules));
        let plafonds_de_la_quotite = f.note(self.plafonds_de_la_quotite(&t.plafonds_de_la_quotite, &mut formules));
        let maternite = f.note(self.maternite(&*crate::maternite::textes_livres()?, &mut formules));
        let maladie = maternite.as_ref().and_then(|m| Some((crate::maladie::textes_livres(), m.mois_d_arret))).map(|(t, ouverts)| t.and_then(|t| self.maladie(&t, ouverts, &mut formules))).and_then(|lue| f.note(lue));
        let regles = f.note(self.regles_generales(&*crate::regles::textes()?, &mut formules));
        let apprentissage = f.note(self.apprentissage(&*crate::contrat_d_apprentissage::regles()?, &mut formules));
        let professionnalisation = f.note(self.professionnalisation(&*crate::alternance::regles()?, &mut formules));
        let stage = f.note(self.stage(&*crate::stage::regles()?, &mut formules));
        let service_civique = f.note(self.service_civique(&*crate::service_civique::regles()?, &mut formules));
        let source_de_l_embauche = ensemble(&[&embauche.principe, &embauche.au_plus_tot])?;
        f.sinon((|| {
            Some(Mesures {
                travailleurs_handicapes: travailleurs_handicapes?,
                contribution_supplementaire_a_l_apprentissage: contribution_supplementaire_a_l_apprentissage?,
                suite_d_un_cdd: suite_d_un_cdd?,
                taux_de_prelevement_transmis: taux_de_prelevement_transmis?,
                depot_de_la_dsn: depot_de_la_dsn?,
                salaire_du_cirque: salaire_du_cirque?,
                autres_plafonds: autres_plafonds?,
                limite_de_la_prevoyance: limite_de_la_prevoyance?,
                mensualisation: mensualisation?,
                abonnement_exonere: abonnement_exonere?,
                mois_incomplet_d_un_artiste_1285: mois_incomplet_d_un_artiste_1285?,
                exoneration_de_la_taxe_d_apprentissage: exoneration_de_la_taxe_d_apprentissage?,
                affectation_sur_un_lieu: affectation_sur_un_lieu?,
                cddu_audiovisuel_2642: cddu_audiovisuel_2642?,
                declarations_de_l_annee: declarations_de_l_annee?,
                majoration_du_chomage: majoration_du_chomage?,
                contrat_court: contrat_court?,
                proratas: proratas?,
                versements_de_la_taxe_sur_les_salaires: versements_de_la_taxe_sur_les_salaires?,
                etablissement_neuf: etablissement_neuf?,
                codes_du_bordereau: codes_du_bordereau?,
                cessation_d_activite: cessation_d_activite?,
                preavis: preavis?,
                fin_de_contrat: fin_de_contrat?.into(),
                conges: conges?.into(),
                heures_en_plus: heures_en_plus?.into(),
                maintien_de_salaire: maintien_de_salaire?.into(),
                precarite: precarite?.into(),
                indemnites_journalieres: indemnites_journalieres?.into(),
                suspensions: suspensions?.into(),
                decisions: decisions?,
                manieres: manieres?,
                parts: parts?,
                transports: transports?,
                activite_partielle: activite_partielle?,
                franchise_de_tva: franchise_de_tva?,
                relevements: releves?,
                prelevement_sans_taux_transmis: prelevement_sans_taux_transmis?.into(),
                deduction_des_professions: deduction_des_professions?,
                arretes_de_tarification: arretes_de_tarification?,
                sante_des_permanents: sante_des_permanents?,
                repartition_de_la_retraite: repartition_de_la_retraite?,
                formation_des_permanents: formation_des_permanents?,
                paiement_a_audiens: paiement_a_audiens?,
                majorations_des_conges: majorations_des_conges?,
                frais_hors_metropole: frais_hors_metropole?,
                apprentissage: apprentissage?.into(),
                professionnalisation: professionnalisation?,
                stage: stage?,
                service_civique: service_civique?,
                allocation: allocation?.into(),
                trop_percu: trop_percu?.into(),
                maternite: maternite?.into(),
                maladie: maladie?.into(),
                fetes: fetes?.into(),
                echeancier: echeancier?.into(),
                obligations: obligations?.into(),
                plafonds_de_la_quotite: plafonds_de_la_quotite?,
                regles: regles?.into(),
                duree_maximale_du_travail,
                essai,
                plafond_d_un_artiste: PlafondDUnArtiste { engagement, fois_le_plafond_horaire, source: t.plafond_d_un_artiste.clone() },
                declaration_avant_l_embauche: DeclarationAvantLEmbauche { au_plus_tot, source: source_de_l_embauche },
                remise_du_contrat,
                conges_a_la_caisse,
                mission_a_l_etranger,
                retours_gardes,
                indemnites_deja_percues,
                abonnement_de_transport,
                echelons_3090,
                ferie_chome,
                recu_pour_solde_de_tout_compte,
                demande_du_remboursement_de_l_activite_partielle,
                conservation_des_bulletins,
                conservation_du_registre,
                reponse_de_la_dgfip,
                obligation_d_emploi,
                depenses_deductibles,
                formules,
            })
        })())
    }
}
