use std::sync::{Arc, OnceLock};

use crate::source::{regle, regles, Fondement};
use crate::organismes::CodeCtp;
use socle::echec::R;
use socle::date::{Duree, EnJours, EnMois, DelaiEnJoursOuvrables, JoursOuvres};
use socle::grandeurs::{Cachets, Effectif, Heures, HeuresSupplementaires, Jours, JoursOuvrables, Montant, NombreDeMois, NonNul, Semaines, Taux};
use socle::mois::{Annee, JourDUnMois, Mois, MoisDeLAnnee};
use socle::arrondi::Arrondi;
use socle::valeur_de_texte::{AuProrata, Borne, Choisi, CompteDe, Diviseur, Fois, FractionDeTexte, FractionPar, JourDUneAnnee, Rang};

regles! {
    pub struct Regles {
        pub contribution_supplementaire_a_l_apprentissage: ContributionSupplementaire,
        pub duree_maximale_du_travail: DureeMaximaleDuTravail,
        pub periode_d_essai: PeriodeDEssai,
        pub effectifs: SeuilsDEffectif,
        pub emploi_des_travailleurs_handicapes: EmploiDesTravailleursHandicapes,
        pub contrat_court: ContratCourt,
        pub suite_d_un_cdd: SuiteDUnCdd,
        pub taux_de_prelevement_transmis: TauxDePrelevementTransmis,
        pub plafond_d_un_artiste: PlafondDUnArtiste,
        pub majoration_du_chomage: MajorationDuChomage,
        pub declaration_avant_l_embauche: DeclarationAvantLEmbauche,
        pub remise_du_contrat: RemiseDuContrat,
        pub depot_de_la_dsn: DepotDeLaDsn,
        pub salaire_du_cirque: SalaireDuCirque,
        pub conges_a_la_caisse: CongesALaCaisse,
        pub mission_a_l_etranger: MissionALEtranger,
        pub mensualisation: Mensualisation,
        pub plafond_d_un_mois_commence: PlafondDUnMoisCommence,
        pub effectif_d_un_mois_commence: EffectifDUnMoisCommence,
        pub plafond_d_une_absence: PlafondDUneAbsence,
        pub plafond_d_une_activite_partielle: PlafondDUneActivitePartielle,
        pub plafond_des_jours_payes: PlafondDesJoursPayes,
        pub plafond_d_un_temps_partiel: PlafondDUnTempsPartiel,
        pub salaire_d_un_temps_partiel: SalaireDUnTempsPartiel,
        pub smic_d_un_mois_d_absence: SmicDUnMoisDAbsence,
        pub heures_d_un_jour: HeuresDUnJour,
        pub taxe_sur_les_salaires: TaxeSurLesSalaires,
        pub etablissement_neuf: EtablissementNeuf,
        pub declarations_de_l_annee: DeclarationsDeLAnnee,
        pub retours_gardes: RetoursGardes,
        pub nationalites: Nationalites,
        pub codes_du_bordereau: CodesDuBordereau,
        pub arrondis: Arrondis,
        pub affectation_sur_un_lieu: AffectationSurUnLieu,
        pub indemnites_deja_percues: IndemnitesDejaPercues,
        pub abonnement_de_transport: AbonnementDeTransport,
        pub abonnement_exonere: AbonnementExonere,
        pub mois_incomplet_d_un_artiste_1285: MoisIncompletDUnArtiste,
        pub cddu_audiovisuel_2642: CdduAudiovisuel,
        pub artiste_a_la_semaine_3097: ArtisteALaSemaine,
        pub echelons_3090: EchelonsDAnciennete,
        pub ferie_chome: FerieChome,
        pub exoneration_de_la_taxe_d_apprentissage: ExonerationDeLaTaxeDApprentissage,
        pub taxe_d_apprentissage_des_associations: TaxeDApprentissageDesAssociations,
        pub garanties_maintenues: GarantiesMaintenues,
        pub indemnite_au_dela_du_du: IndemniteAuDelaDuDu,
        pub lignes_du_bulletin: LignesDuBulletin,
        pub ce_que_comptent_les_lignes: CeQueComptentLesLignes,
        pub reponse_de_la_dgfip: ReponseDeLaDgfip,
        pub recu_pour_solde_de_tout_compte: RecuPourSoldeDeToutCompte,
        pub demande_du_remboursement_de_l_activite_partielle: DemandeDuRemboursement,
        pub conservation_des_bulletins: ConservationDesBulletins,
        pub conservation_du_registre: ConservationDuRegistre,
        pub manieres: crate::manieres::Manieres,
        pub decisions: Decisions,
    }
}

regles! {
    pub struct CeQueComptentLesLignes {
        pub jours_de_conge: JoursDeConge,
        pub heures_supplementaires: HeuresDUneLigneSupplementaire,
    }
}

regle! {
    pub struct JoursDeConge {
        pub compte: CompteDe<JoursOuvrables>,
    }
}

regle! {
    pub struct HeuresDUneLigneSupplementaire {
        pub compte: CompteDe<HeuresSupplementaires>,
    }
}

pub fn regles() -> R<Arc<Regles>> {
    static CACHE: OnceLock<Arc<Regles>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("regles-base.json"), socle::du_logiciel!("Les règles de la loi livrées avec le logiciel ne se lisent pas."), Ok)
}

regles! {
    pub struct ContributionSupplementaire {
        pub redevables: Redevables,
        pub tranches: Vec<TrancheDAlternants>,
        pub grand_effectif: GrandEffectif,
        pub progression: ProgressionDesAlternants,
        pub alsace_moselle: PartEnAlsaceMoselle,
        pub declaration: MoisDUneDeclaration,
        pub assiette: Fondement,
    }
}

regle! {
    pub struct Redevables {
        pub effectif: Borne<Effectif>,
    }
}

regle! {
    pub struct TrancheDAlternants {
        pub part: Borne<Taux>,
        pub taux: Taux,
    }
}

regle! {
    pub struct GrandEffectif {
        pub effectif: Borne<Effectif>,
        pub taux: Taux,
    }
}

regle! {
    pub struct ProgressionDesAlternants {
        pub part: Borne<Taux>,
        pub hausse: Borne<Taux>,
    }
}

regle! {
    pub struct PartEnAlsaceMoselle {
        pub part: Taux,
    }
}

regle! {
    pub struct MoisDUneDeclaration {
        pub mois: MoisDeLAnnee,
    }
}

impl ContributionSupplementaire {
    pub fn taux(&self, alternants: Taux, grand_effectif: bool) -> Option<Taux> {
        let rang = self.tranches.iter().position(|t| t.part.retient(alternants))?;
        Some(if rang == 0 && grand_effectif { self.grand_effectif.taux } else { self.tranches[rang].taux })
    }

    pub fn en_progression(&self, avant: Effectif, alternants: Effectif) -> bool {
        self.progression.hausse.reportee(|hausse| avant + avant.fois_taux(hausse)).retient(alternants)
    }

    pub fn premiere_tranche(&self, alternants: Taux) -> bool {
        self.tranches.first().is_some_and(|t| t.part.retient(alternants))
    }
}

regles! {
    pub struct DureeMaximaleDuTravail {
        pub journee: HeuresAuPlus,
        pub journee_convenue: HeuresAuPlus,
        pub semaine: HeuresAuPlus,
        pub moyenne: MoyenneAuPlus,
    }
}

regle! {
    pub struct HeuresAuPlus {
        pub heures: Borne<Heures>,
    }
}

regle! {
    pub struct MoyenneAuPlus {
        pub heures: Borne<Heures>,
        pub sur: Duree<EnJours>,
    }
}

regles! {
    pub struct PeriodeDEssai {
        pub cdd: EssaiDUnCdd,
        pub ouvriers_et_employes: EssaiDUnCdi,
        pub maitrise_et_techniciens: EssaiDUnCdi,
        pub cadres: EssaiDUnCdi,
        pub artistes_3090: EssaiDUnCdi,
    }
}

regle! {
    pub struct EssaiDUnCdd {
        pub par_semaine: Duree<EnJours>,
        pub contrat: Borne<Duree<EnMois>>,
        pub limite: Duree<EnJours>,
        pub limite_sinon: Duree<EnMois>,
    }
}

regle! {
    pub struct EffectifDUnMoisCommence {
        pub compte: AuProrata<Jours>,
    }
}

regle! {
    pub struct PlafondDUnMoisCommence {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    pub struct PlafondDUneAbsence {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    pub struct PlafondDUneActivitePartielle {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    pub struct PlafondDesJoursPayes {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    pub struct PlafondDUnTempsPartiel {
        pub corrige: AuProrata<Heures>,
    }
}

regle! {
    pub struct SalaireDUnTempsPartiel {
        pub compte: AuProrata<Heures>,
    }
}

regle! {
    pub struct HeuresDUnJour {
        pub reparties: Choisi<HeuresReparties>,
    }
}

socle::choix_dits! {
    pub enum HeuresReparties {
        SurLesJoursOeuvres = "Nb d'heures travaillées/jours œuvrés",
    }
}

regle! {
    pub struct SmicDUnMoisDAbsence {
        pub corrige: AuProrata<Montant>,
    }
}

regle! {
    pub struct EssaiDUnCdi {
        pub duree: Duree<EnMois>,
    }
}

regles! {
    pub struct SeuilsDEffectif {
        pub franchissement: Franchissement,
        pub contrats_exclus: ContratsExclus,
        pub versement_mobilite: SeuilDEffectif,
        pub paie_d_un_apprenti: SeuilDEffectif,
        pub formation_professionnelle: SeuilDEffectif,
        pub fnal: SeuilDEffectif,
        pub forfait_social: SeuilDEffectif,
        pub comite: ComiteSocialEtEconomique,
        pub fnas_par_comite: SeuilDEffectif,
        pub deduction_des_heures_supplementaires: SeuilDEffectif,
        pub travailleurs_handicapes: SeuilDEffectif,
        pub echeance_de_la_dsn: EcheanceDeLaDsn,
        pub effort_de_construction: SeuilDEffectif,
        pub hors_de_la_casc: SeuilDEffectif,
    }
}

impl SeuilsDEffectif {
    pub fn que_la_fiche_dit(&self, seuil: Borne<Effectif>) -> bool {
        seuil.nombre() >= self.echeance_de_la_dsn.effectif.nombre()
    }
}

regle! {
    pub struct SeuilDEffectif {
        pub effectif: Borne<Effectif>,
    }
}

regle! {
    pub struct Franchissement {
        pub annees: Duree<EnMois>,
    }
}

regle! {
    pub struct ComiteSocialEtEconomique {
        pub effectif: Borne<Effectif>,
        pub pendant: Duree<EnMois>,
        pub mandat: Duree<EnMois>,
    }
}

regle! {
    pub struct EcheanceDeLaDsn {
        pub effectif: Borne<Effectif>,
        pub jour: JourDUnMois,
        pub jour_sinon: JourDUnMois,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeuilNomme {
    FormationProfessionnelle,
    Fnal,
}

impl socle::valeur_de_texte::Designation for SeuilNomme {}

impl SeuilNomme {
    pub fn regle(self, regles: &Regles) -> &SeuilDEffectif {
        match self {
            SeuilNomme::FormationProfessionnelle => &regles.effectifs.formation_professionnelle,
            SeuilNomme::Fnal => &regles.effectifs.fnal,
        }
    }
}

regles! {
    pub struct EmploiDesTravailleursHandicapes {
        pub obligation: PartDeLEffectif,
        pub montants: Vec<MontantParManquant>,
        pub montant_au_dela: FoisLeSmic,
        pub sans_action: SansAction,
        pub aptitude_particuliere: FoisLeSmic,
        pub sous_traitance: LimiteDeLaSousTraitance,
        pub depenses: LimiteDesDepenses,
        pub declaration: MoisDUneDeclaration,
    }
}

regle! {
    pub struct PartDeLEffectif {
        pub taux: Taux,
    }
}

regle! {
    pub struct FoisLeSmic {
        pub fois: Fois,
    }
}

regle! {
    pub struct MontantParManquant {
        pub effectif: Borne<Effectif>,
        pub fois: Fois,
    }
}

regle! {
    pub struct SansAction {
        pub depuis: Borne<Duree<EnMois>>,
        pub fois: Fois,
    }
}

regle! {
    pub struct LimiteDeLaSousTraitance {
        pub part: Borne<Taux>,
        pub limite: Taux,
        pub limite_sinon: Taux,
    }
}

regle! {
    pub struct LimiteDesDepenses {
        pub limite: Taux,
    }
}

impl EmploiDesTravailleursHandicapes {
    pub fn fois_le_smic(&self, effectif: Effectif, sans_action: bool) -> Fois {
        if sans_action {
            return self.sans_action.fois;
        }
        match self.montants.iter().find(|m| m.effectif.retient(effectif)) {
            Some(m) => m.fois,
            None => self.montant_au_dela.fois,
        }
    }
}

regle! {
    pub struct ContratCourt {
        pub duree: Borne<Duree<EnMois>>,
    }
}

regle! {
    pub struct TauxDePrelevementTransmis {
        pub jusqu_a_la_fin_du: Rang<EnMois>,
    }
}

regle! {
    pub struct PlafondDUnArtiste {
        pub engagement: Borne<Duree<EnJours>>,
        pub fois_le_plafond_horaire: Fois,
    }
}

regle! {
    pub struct SuiteDUnCdd {
        pub interruption: Borne<Duree<EnMois>>,
    }
}

regle! {
    pub struct MajorationDuChomage {
        pub duree: Borne<Duree<EnMois>>,
    }
}

regle! {
    pub struct DeclarationAvantLEmbauche {
        pub au_plus_tot: Duree<EnJours>,
    }
}

regle! {
    pub struct RemiseDuContrat {
        pub delai: DelaiEnJoursOuvrables,
    }
}

regle! {
    pub struct DepotDeLaDsn {
        pub heure_limite: socle::paris::HeureDuJour,
        pub avance: Duree<EnMois>,
        pub retard: Duree<EnMois>,
    }
}

regle! {
    pub struct SalaireDuCirque {
        pub jusqu_a_la_fin_de: Rang<EnJours>,
    }
}

regle! {
    pub struct CongesALaCaisse {
        pub emploi_continu: Duree<EnMois>,
    }
}

regle! {
    pub struct MissionALEtranger {
        pub loge: Taux,
        pub un_repas: Taux,
        pub deux_repas: Taux,
    }
}

regle! {
    pub struct Mensualisation {
        pub semaines_par_mois: FractionPar<Semaines, NombreDeMois>,
    }
}

regles! {
    pub struct TaxeSurLesSalaires {
        pub hors_de_la_taxe: PartSoumiseALaTva,
        pub rapport_reduit: RapportReduit,
        pub decote: DecoteDeLaTaxe,
        pub versements: VersementsDeLaTaxe,
    }
}

regle! {
    pub struct PartSoumiseALaTva {
        pub part: Borne<Taux>,
    }
}

regle! {
    pub struct RapportReduit {
        pub tableau: TableauDuRapport,
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(transparent)]
pub struct TableauDuRapport(Vec<LigneDuRapport>);

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LigneDuRapport {
    hors_tva: Taux,
    retenue: Taux,
}

impl TableauDuRapport {
    pub fn retenue(&self, rapport: Taux) -> Taux {
        match (self.0.iter().rfind(|l| l.hors_tva <= rapport), self.0.last()) {
            (Some(l), Some(derniere)) if rapport <= derniere.hors_tva => l.retenue,
            _ => rapport,
        }
    }
}

impl socle::valeur_de_texte::ValeurDeTexte for TableauDuRapport {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TableauDuRapport, D::Error> {
        <TableauDuRapport as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let rangee = |part: fn(&LigneDuRapport) -> Taux| {
            let nombres: Vec<String> = self.0.iter().map(|l| socle::texte::virgule(part(l))).collect();
            socle::valeur_de_texte::mots_dits_dans(texte, &nombres.join(" "))
        };
        !self.0.is_empty() && rangee(|l| l.hors_tva) && rangee(|l| l.retenue)
    }
}

regle! {
    pub struct DecoteDeLaTaxe {
        pub fraction: FractionDeTexte,
    }
}

regle! {
    pub struct VersementsDeLaTaxe {
        pub annuel: Borne<Montant>,
        pub echeance: JourDUneAnnee,
        pub mensuel: Borne<Montant>,
    }
}

regle! {
    pub struct EtablissementNeuf {
        pub annees: Duree<EnMois>,
        pub avant: Annee,
    }
}

regles! {
    pub struct DeclarationsDeLAnnee {
        pub solde_de_la_taxe_d_apprentissage: MoisDUneDeclaration,
        pub assujettissement_fiscal: MoisDUneDeclaration,
    }
}

regles! {
    pub struct CodesDuBordereau {
        pub taxe_d_apprentissage: CodeDuBordereau,
        pub taxe_d_apprentissage_en_alsace_moselle: CodeDuBordereau,
        pub solde_de_la_taxe_d_apprentissage: CodeDuBordereau,
        pub contribution_supplementaire_a_l_apprentissage: CodeDuBordereau,
        pub formation_des_intermittents: CodeDuBordereau,
        pub formation_d_une_petite_entreprise: CodeDuBordereau,
        pub formation_d_une_grande_entreprise: CodeDuBordereau,
        pub contribution_pour_l_emploi_des_handicapes: CodeDuBordereau,
        pub depenses_non_engagees_d_un_accord: CodeDuBordereau,
        pub versement_mobilite: CodeDuBordereau,
        pub versement_mobilite_des_artistes: CodeDuBordereau,
        pub versement_mobilite_additionnel: CodeDuBordereau,
        pub versement_mobilite_additionnel_des_artistes: CodeDuBordereau,
        pub versement_mobilite_regional_et_rural: CodeDuBordereau,
        pub versement_mobilite_regional_et_rural_des_artistes: CodeDuBordereau,
    }
}

impl CodesDuBordereau {
    pub fn de_la_taxe_d_apprentissage(&self) -> [CodeCtp; 2] {
        [self.taxe_d_apprentissage.code.clone(), self.taxe_d_apprentissage_en_alsace_moselle.code.clone()]
    }

    pub fn de_la_formation(&self, code: &CodeCtp) -> bool {
        [&self.formation_des_intermittents, &self.formation_d_une_petite_entreprise, &self.formation_d_une_grande_entreprise].iter().any(|c| c.code == *code)
    }
}

regle! {
    pub struct CodeDuBordereau {
        pub code: CodeCtp,
    }
}

regles! {
    pub struct Nationalites {
        pub union_europeenne: ListeDEtats,
        pub hors_des_traites: ListeDEtats,
        pub espace_economique_europeen: ListeDEtats,
    }
}

regle! {
    pub struct ListeDEtats {} designe {
        pub etats: Vec<socle::pays::CodePays>,
    }
}

regle! {
    pub struct RetoursGardes {
        pub pendant: Duree<EnMois>,
    }
}

regles! {
    pub struct Arrondis {
        pub declares: ArrondiDit,
        pub dus_au_fisc: ArrondiDit,
        pub effectif: ArrondiDit,
        pub travailleurs_handicapes_dus: ArrondiDit,
        pub grand_deplacement: ArrondiDit,
        pub certificat_conges_spectacles: ArrondiDit,
        pub liste_du_casc: ArrondiDit,
    }
}

regle! {
    pub struct ArrondiDit {
        pub a: Arrondi,
    }
}

regles! {
    pub struct AffectationSurUnLieu {
        pub premiere_baisse: PremiereBaisse,
        pub seconde_baisse: SecondeBaisse,
    }
}

regle! {
    pub struct PremiereBaisse {
        pub part: Taux,
        pub depuis: Borne<Duree<EnMois>>,
        pub jusqu_a: Borne<Duree<EnMois>>,
    }
}

regle! {
    pub struct SecondeBaisse {
        pub part: Taux,
        pub depuis: Borne<Duree<EnMois>>,
        pub jusqu_au: Rang<EnMois>,
    }
}

impl AffectationSurUnLieu {
    pub fn selon(&self) -> crate::avis::Selon {
        crate::avis::Selon::from(&self.premiere_baisse.source).avec(&self.seconde_baisse.source)
    }
}

regle! {
    pub struct IndemnitesDejaPercues {
        pub durant: Duree<EnMois>,
    }
}

regle! {
    pub struct AbonnementDeTransport {
        pub part: Taux,
    }
}

regle! {
    pub struct AbonnementExonere {
        pub part: Taux,
        pub de: Annee,
        pub a: Annee,
    }
}

impl AbonnementExonere {
    pub fn de_l_annee(&self, annee: Annee) -> Option<Taux> {
        (self.de..=self.a).contains(&annee).then_some(self.part)
    }
}

regle! {
    pub struct MoisIncompletDUnArtiste {
        pub par_jour: FractionDeTexte,
    }
}

regles! {
    pub struct CdduAudiovisuel {
        pub grille: HeuresDeLaGrille,
        pub court: CdduCourt,
        pub au_mois: CdduAuMois,
    }
}

regle! {
    pub struct HeuresDeLaGrille {
        pub semaine: Heures,
        pub journee: Heures,
    }
}

regle! {
    pub struct CdduCourt {
        pub contrat: Borne<Duree<EnJours>>,
        pub diviseur: Diviseur<Jours>,
    }
}

regle! {
    pub struct CdduAuMois {
        pub contrat: Borne<Duree<EnMois>>,
        pub semaines: Fois,
        pub part_du_smic: Taux,
    }
}

regle! {
    pub struct ArtisteALaSemaine {
        pub engagement: Borne<Duree<EnJours>>,
        pub semaine_courte: NonNul<Cachets>,
        pub semaine_longue: NonNul<Cachets>,
    }
}

regle! {
    pub struct EchelonsDAnciennete {
        pub depuis: Vec<Borne<Duree<EnMois>>>,
    }
}

regle! {
    pub struct FerieChome {
        pub anciennete: Borne<Duree<EnMois>>,
    }
}

regle! {
    pub struct ConservationDuRegistre {
        pub pendant: Duree<EnMois>,
    }
}

regle! {
    pub struct ConservationDesBulletins {
        pub pendant: Duree<EnMois>,
    }
}

regle! {
    pub struct ExonerationDeLaTaxeDApprentissage {
        pub smic_mensuels: Borne<Fois>,
    }
}

regle! {
    pub struct TaxeDApprentissageDesAssociations {
        pub depuis: Mois,
    } designe {
        pub motif: crate::fiche::MotifNonAssujettissement,
    }
}

regle! {
    pub struct ContratsExclus {} designe {
        pub dispositifs: Vec<crate::natures::DispositifDePolitiquePublique>,
        pub motifs_de_recours: Vec<crate::natures::MotifDeRecours>,
    }
}

regle! {
    pub struct GarantiesMaintenues {} designe {
        pub sauf: Vec<crate::natures::MotifDeRupture>,
    }
}

regle! {
    pub struct IndemniteAuDelaDuDu {} designe {
        pub tout: crate::type_de_prime::TypeDePrime,
        pub exoneree: crate::type_de_prime::TypeDePrime,
    }
}

regles! {
    pub struct LignesDuBulletin {
        pub autres_charges: LigneDuBulletin,
        pub propres_au_spectacle: LigneDuBulletin,
        pub convention: LigneDuBulletin,
        pub apec: LigneDuBulletin,
    }
}

regle! {
    pub struct LigneDuBulletin {} designe {
        pub cotisations: Vec<crate::forme_bareme::IdDeCotisation>,
    }
}

regle! {
    pub struct ReponseDeLaDgfip {
        pub delai: JoursOuvres,
    }
}

regle! {
    pub struct RecuPourSoldeDeToutCompte {
        pub denonce_dans: Duree<EnMois>,
    }
}

regle! {
    pub struct DemandeDuRemboursement {
        pub dans: Duree<EnMois>,
    }
}

regles! {
    pub struct Decisions {
        pub fiche_archivee: FicheArchivee,
        pub absence_du_lieu: AbsenceDuLieu,
        pub chapitres_d_avance: ChapitresDAvance,
        pub agenda: Agenda,
        pub article_abroge: ArticleAbroge,
        pub arrondi_du_tarif_d_un_artiste: ArrondiDuTarifDUnArtiste,
        pub cout_vise: crate::decisions::CoutVise,
        pub artiste_et_technicien: crate::decisions::ArtisteEtTechnicien,
        pub annee_des_heures: crate::decisions::AnneeDesHeures,
        pub indemnite_a_l_etranger: crate::decisions::IndemniteALEtranger,
        pub personnel_du_spectacle: crate::decisions::PersonnelDuSpectacle,
        pub emplois_du_mois: crate::decisions::EmploisDuMois,
        pub taux_lu_dans_une_dsn: crate::decisions::TauxLuDansUneDsn,
        pub periode_finie: crate::decisions::PeriodeFinie,
        pub absence_dans_l_anciennete: crate::decisions::AbsenceDansLAnciennete,
        pub mois_commence: crate::decisions::UnMoisCommence,
        pub primes_hors_du_taux_horaire: crate::decisions::PrimesHorsDuTauxHoraire,
    }
}

regle! {
    pub struct ArrondiDuTarifDUnArtiste {
        pub a: Arrondi,
    }
}

pub fn declare(m: Montant) -> R<Montant> {
    Ok(regles()?.arrondis.declares.a.de(m))
}

pub fn due_au_fisc(m: Montant) -> R<Montant> {
    Ok(regles()?.arrondis.dus_au_fisc.a.de(m))
}

impl Regles {
    pub fn au_tarif_d_un_artiste(&self, taux: Taux) -> R<(Taux, crate::source::Fondement)> {
        let (tarif, arrondi) = (&crate::grammaire::calculs()?.tarif_des_artistes, &self.decisions.arrondi_du_tarif_d_un_artiste);
        let source = crate::source::Fondement::reunis(vec![tarif.source(), &arrondi.source]).ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?;
        Ok((arrondi.a.de(self.part_d_un_artiste(taux)?), source))
    }

    pub(crate) fn part_d_un_artiste(&self, taux: Taux) -> R<Taux> {
        Ok(taux * crate::grammaire::calculs()?.tarif_des_artistes.taux().en_coefficient())
    }
}

regle! {
    pub struct FicheArchivee {
        pub apres: Duree<EnMois>,
    }
}

regle! {
    pub struct AbsenceDuLieu {
        pub absence: Borne<Duree<EnMois>>,
    }
}

regle! {
    pub struct ChapitresDAvance {
        pub mois: Duree<EnMois>,
    }
}

regle! {
    pub struct Agenda {
        pub a_venir: Duree<EnMois>,
    }
}

regle! {
    pub struct ArticleAbroge {
        pub montre: Duree<EnMois>,
    }
}
