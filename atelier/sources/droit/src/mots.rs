use crate::avis::Selon;
use crate::source::{regle, regles, Fondement};
use socle::forme::AuMoinsUn;
use socle::echec::R;
use socle::grandeurs::{Heures, HeuresComplementaires, HeuresSupplementaires, Par, Semaines};
use socle::date::{Jour, Periode};
use socle::valeur_de_texte::{Choisi, MajorationDeSalaire, MotsDuTexte};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

regles! {
    pub struct Vocabulaire {
        /// CE QUE LE LOGICIEL A CHOISI DE COMPRENDRE : les mots courants qui ne changent pas le calcul, par leur sens.
        pub choix_de_sens: BTreeMap<SensDUnMot, MotsSeuls>,
        /// Des mots courants qui n'ont leur sens qu'ensemble.
        pub locutions: Facons,
        /// Le nom d'une loi, d'un code, d'un alinea.
        pub noms_des_textes: Facons,
        pub duree_legale: DureeLegale,
        pub heure_supplementaire: DefinitionAuxAutresNoms,
        pub decompte_par_semaine: Definition,
        pub semaine: UneSemaine,
        pub heure_complementaire: Definition,
        pub primes_hors_du_temps_de_travail: PrimesHorsDuTemps,
        pub majorations_a_deduire: MotDeRubriques,
        pub remuneration_horaire: RemunerationHoraire,
        pub majoration_de_salaire: Definition,
        pub remuneration_des_heures_en_plus: Definition,
        pub remuneration: UnMot,
        pub plafond: UnMot,
        pub cadre: UnMot,
        pub intermittent: UnMot,
        pub tranche_1: UnMot,
        pub tranche_2: LaTranche2,
        pub tranches_1_et_2: UnMot,
        pub assiette_du_chomage: UnMot,
        pub abattement_de_la_csg: UnMot,
        pub effectif: UnMot,
        pub employeur: UnMot,
        /// Ceux dont les textes parlent a part.
        pub publics: BTreeMap<NomDePublic, UnMot>,
        /// La decision qui dit lesquels le logiciel ecarte.
        pub publics_ecartes: Fondement,
        pub valeurs_du_plafond: Fondement,
        pub smic_de_la_reduction: Fondement,
        pub salarie: UnMot,
        pub artiste_du_spectacle: UnMot,
        pub repas: UnMot,
        pub logement: UnMot,
        pub hebergement_provisoire: UnMot,
        pub restaurant: UnMot,
        pub lieu_de_travail: UnMot,
        pub deplacement: UnMot,
        pub hors_des_locaux: UnMot,
        pub grand_deplacement: UnMot,
        pub metropole: UnMot,
        pub a_paris: UnMot,
        pub autres_departements: UnMot,
        pub attente_d_un_logement: UnMot,
        pub mobilite_professionnelle: UnMot,
        pub residence: UnMot,
        pub horaires_particuliers: UnMot,
        pub indemnite_de_frais: UnMot,
        pub frais_professionnels: UnMot,
        pub exoneration: UnMot,
        pub limites_des_frais: Fondement,
        pub apprenti: UnMot,
        /// Meme exonere pour sa TVA.
        pub assujetti_a_la_taxe_sur_les_salaires: UnMot,
        pub effort_de_construction: UnMot,
        pub franchissement: UnMot,
        pub seuil_d_effectif: UnMot,
        pub comite_social_et_economique: UnMot,
        pub membres_du_comite: UnMot,
        pub deduction_des_heures_supplementaires: UnMot,
        pub emploi_des_travailleurs_handicapes: UnMot,
        pub prevoyance_complementaire: UnMot,
        pub dispositif_d_activites_sociales: UnMot,
        pub paie: UnMot,
        pub periode_de_travail: UnMot,
        pub echeances: UnMot,
        pub seuils_d_effectif: TextesDesSeuils,
        /// Ce dont les textes disent la mesure.
        pub notions: BTreeMap<NomDeNotion, UneNotion>,
        pub mesures: TextesDesMesures,
        pub arrondis: TextesDesArrondis,
        pub taxe_sur_les_salaires: TextesDeLaTaxe,
        pub premieres_tranches: BTreeMap<NomDeDefinition, TextesDUneTranche>,
        pub retenue_des_non_residents: TextesDeLaRetenue,
        /// Ses redactions, de la plus ancienne a la plus recente.
        pub reduction_de_la_loi: AuMoinsUn<RedactionDeLaReduction>,
        pub revenus_de_remplacement: TextesDesRevenusDeRemplacement,
        pub tarif_des_artistes: Fondement,
        pub cotisations: BTreeMap<NomDeCotisation, UneCotisation>,
        pub tableaux_de_la_retraite: BTreeMap<NomDeTableau, Fondement>,
    } designe {
        /// CE QU'EST CHAQUE LIGNE DE LA PAIE, dit avec ces mots.
        pub lignes_de_la_paie: BTreeMap<crate::forme_bareme::IdDeCotisation, Facons>,
        /// Ce qu'est chaque total de la paie, dit avec ces mots.
        pub totaux_de_la_paie: BTreeMap<crate::bulletins::TotalDuBulletin, Facons>,
    }
}

regle! {
    pub struct DureeLegale {
        pub par_semaine: Par<Heures, Semaines>,
    }
}

regle! {
    pub struct UneSemaine {
        pub va: Choisi<JoursDeLaSemaine>,
    }
}

socle::choix_dits! {
    pub enum JoursDeLaSemaine {
        DuLundiAuDimanche = "la semaine débute le lundi à 0 heure et se termine le dimanche à 24 heures",
    }
}

regle! {
    /// UN MOT QUI NOMME DES RUBRIQUES.
    pub struct MotDeRubriques {
        pub mot: MotsDuTexte,
        pub rubriques: crate::catalogue::RubriquesDites,
    }
}

/// CE QU'UNE LIGNE EST, quand ce n'est pas sa rubrique qui le dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteDeLigne {
    Indemnite,
    /// Une ligne de salaire dont les heures ne sont pas deja comptees.
    SalaireAPart,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SorteDite {
    sorte: SorteDeLigne,
    mots: String,
}

#[derive(Debug, Clone)]
pub struct SortesDites(Vec<SorteDite>);

impl SortesDites {
    pub fn nomme(&self, sorte: SorteDeLigne) -> bool {
        self.0.iter().any(|x| x.sorte == sorte)
    }
}

impl socle::valeur_de_texte::ValeurDeTexte for SortesDites {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SortesDites, D::Error> {
        <Vec<SorteDite> as serde::Deserialize>::deserialize(d).map(SortesDites)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.0.iter().all(|x| socle::valeur_de_texte::mots_dits_dans(texte, &x.mots))
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        self.0.iter().all(|x| textes.iter().any(|t| socle::valeur_de_texte::mots_dits_dans(t, &x.mots)))
    }
}

regle! {
    pub struct PrimesHorsDuTemps {
        pub mot: MotsDuTexte,
        pub sortes: SortesDites,
        pub rubriques: crate::catalogue::RubriquesDites,
    }
}

regle! {
    pub struct RemunerationHoraire {
        pub mot: MotsDuTexte,
        pub hors: crate::catalogue::RubriquesDites,
    }
}

regle! {
    pub struct Definition {
        pub mot: MotsDuTexte,
    }
}

regle! {
    /// Un mot que son texte definit, et que d'autres textes disent autrement.
    pub struct DefinitionAuxAutresNoms {
        pub mot: MotsDuTexte,
    } designe {
        pub autrement: Facons,
    }
}

/// LES FACONS DONT LES TEXTES DISENT UN MOT.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(transparent)]
pub struct Facons(Vec<String>);

impl Facons {
    pub(crate) fn toutes(&self) -> &[String] {
        &self.0
    }

    /// Le mot tel que son premier texte l'ecrit.
    pub fn premiere(&self) -> R<&str> {
        self.0.first().map(String::as_str).ok_or_else(|| socle::fichiers::absent("la façon d'un mot"))
    }
}

impl socle::valeur_de_texte::Designation for Facons {}

/// DES MOTS SEULS : un bout de phrase n'en est pas un.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct MotsSeuls(Vec<String>);

impl TryFrom<Vec<String>> for MotsSeuls {
    type Error = String;

    fn try_from(mots: Vec<String>) -> Result<MotsSeuls, String> {
        match mots.iter().find(|m| crate::grammaire::en_mots(m).len() != 1) {
            Some(m) => Err(format!("« {} » n'est pas un mot seul", m)),
            None => Ok(MotsSeuls(mots)),
        }
    }
}

impl MotsSeuls {
    pub(crate) fn tous(&self) -> &[String] {
        &self.0
    }
}

impl socle::valeur_de_texte::Designation for MotsSeuls {}

crate::cle_opaque! {
    pub struct SensDUnMot, "sens d'un mot courant";
}

regle! {
    /// UN MOT, ET LE TEXTE QUI LE DEFINIT.
    pub struct UnMot {} designe {
        pub facons: Facons,
    }
}

regles! {
    /// LES TEXTES DES SEUILS D'EFFECTIF.
    pub struct TextesDesSeuils {
        pub franchissement: Fondement,
        pub paie_d_un_apprenti: Fondement,
        pub forfait_social: Fondement,
        pub comite: TextesDuComite,
        pub deduction_des_heures_supplementaires: Fondement,
        pub travailleurs_handicapes: Fondement,
        pub echeance_de_la_dsn: Fondement,
        pub hors_de_la_casc: Fondement,
        pub effort_de_construction: Fondement,
    }
}

regles! {
    /// LES TEXTES DE LA CSG D'UN REVENU DE REMPLACEMENT.
    pub struct TextesDesRevenusDeRemplacement {
        pub contribution: Fondement,
        pub activite_partielle: Fondement,
    }
}

regles! {
    /// LES TEXTES DE LA TAXE SUR LES SALAIRES.
    pub struct TextesDeLaTaxe {
        pub taux: Fondement,
        pub taux_majores: BTreeMap<NomDeDefinition, Fondement>,
        pub limites: TextesDUnReleve,
        pub allegements: Fondement,
        pub abattement: TextesDeLAbattement,
    }
}

regles! {
    /// UN MONTANT QUI SE RELEVE CHAQUE ANNEE : le montant, la proportion et l'arrondi.
    pub struct TextesDUnReleve {
        pub montant: Fondement,
        pub proportion: Fondement,
        pub arrondi: Fondement,
    }
}

regles! {
    pub struct TextesDeLAbattement {
        pub de_l_annee: BTreeMap<NomDeDefinition, Fondement>,
        pub releve: TextesDUnReleve,
    }
}

regles! {
    /// LA PREMIERE TRANCHE DE L'IMPOT, telle qu'une loi de finances la releve.
    pub struct TextesDUneTranche {
        pub loi: Fondement,
        pub bareme: Fondement,
    }
}

regles! {
    /// LES TEXTES DU TARIF DE LA RETENUE A LA SOURCE d'un salarie domicilie hors de France.
    pub struct TextesDeLaRetenue {
        pub tarif: TextesDUnReleve,
        pub par_mois: Fondement,
        pub de_l_annee: BTreeMap<NomDeDefinition, TextesDUnTarif>,
        pub abattement_des_salaires: Fondement,
        pub des_artistes: TextesDeLaRetenueDesArtistes,
        pub sans_retenue: Fondement,
    }
}

regles! {
    pub struct TextesDeLaRetenueDesArtistes {
        pub base: Fondement,
        pub sans_les_cotisations: Fondement,
        pub taux: Fondement,
    }
}

regles! {
    /// LE TARIF D'UNE ANNEE, publie : depuis quand, et ses limites d'un an et d'un mois.
    pub struct TextesDUnTarif {
        pub a_compter_du: Fondement,
        pub d_un_an: Fondement,
        pub d_un_mois: Fondement,
    }
}

regles! {
    /// LES TEXTES DE LA REDUCTION GENERALE a compter d'un jour : ceux qui changent, les autres restant.
    pub struct RedactionDeLaReduction {
        pub a_compter_du: Fondement,
        pub formule: Option<Fondement>,
        pub valeurs: Option<Fondement>,
        /// Les deux taux de la contribution au logement, que les valeurs nomment par leur numero.
        pub logement: Option<Fondement>,
        pub puissance: Option<Fondement>,
        pub plafond: Option<Fondement>,
        pub smic: Option<Fondement>,
        /// Pour un salarie dont une caisse paie les conges : la formule, et ses valeurs.
        pub caisse: Option<Fondement>,
        pub retraite: Option<Fondement>,
        /// Ce que chaque organisme en recoit.
        pub partage: Option<Fondement>,
    }
}

impl RedactionDeLaReduction {
    pub(crate) fn par_dessus(&self, avant: &RedactionDeLaReduction) -> RedactionDeLaReduction {
        let sur = |neuf: &Option<Fondement>, ancien: &Option<Fondement>| neuf.as_ref().or(ancien.as_ref()).cloned();
        RedactionDeLaReduction {
            a_compter_du: self.a_compter_du.clone(),
            formule: sur(&self.formule, &avant.formule),
            valeurs: sur(&self.valeurs, &avant.valeurs),
            logement: sur(&self.logement, &avant.logement),
            puissance: sur(&self.puissance, &avant.puissance),
            plafond: sur(&self.plafond, &avant.plafond),
            smic: sur(&self.smic, &avant.smic),
            caisse: sur(&self.caisse, &avant.caisse),
            retraite: sur(&self.retraite, &avant.retraite),
            partage: sur(&self.partage, &avant.partage),
            _quoi: self._quoi.clone(),
        }
    }
}

regles! {
    /// LES TEXTES DES ARRONDIS.
    pub struct TextesDesArrondis {
        pub cotisations: Fondement,
        pub declares: Fondement,
        pub dus_au_fisc: Fondement,
        pub effectif: Fondement,
        pub travailleurs_handicapes: Fondement,
        pub grand_deplacement: Fondement,
        pub certificat_conges_spectacles: Fondement,
        pub liste_du_casc: Fondement,
        pub cout_vise: Fondement,
        pub tarif_d_un_artiste: Fondement,
        pub reduction_generale: Fondement,
    }
}

regles! {
    pub struct TextesDuComite {
        pub mise_en_place: Fondement,
        pub mandat: Fondement,
    }
}

regles! {
    /// LA TRANCHE 2 : un mot, deux definitions.
    pub struct LaTranche2 {
        pub retraite_complementaire: Fondement,
        pub prevoyance: Fondement,
    } designe {
        pub facons: Facons,
    }
}

crate::cle_opaque! {
    pub struct NomDeCotisation, "nom d'une cotisation";
}

crate::cle_opaque! {
    pub struct NomDeDefinition, "nom d'une définition";
}

regles! {
    pub struct TextesDesAutresPlafonds {
        pub annuel: Fondement,
        pub horaire: Fondement,
        pub heures_de_l_annee: Fondement,
        pub arrondi: Fondement,
    }
}

regles! {
    pub struct TextesDeLaPrevoyance {
        pub parts: Fondement,
        pub au_plus: Fondement,
        pub plafond_de_l_exemple: Fondement,
        pub exemple_des_remunerations: Fondement,
        pub exemple_des_parts: Fondement,
        pub exemple_du_maximum: Fondement,
    }
}

regles! {
    /// LES TEXTES DES MESURES : une duree, une limite, une part.
    pub struct TextesDesMesures {
        pub duree_du_travail: TextesDeLaDureeDuTravail,
        pub essai: TextesDeLEssai,
        pub declaration_avant_l_embauche: TextesDeLaDeclaration,
        pub autres_plafonds: TextesDesAutresPlafonds,
        pub limite_de_la_prevoyance: TextesDeLaPrevoyance,
        pub plafond_d_un_artiste: Fondement,
        pub remise_du_contrat: Fondement,
        pub conges_a_la_caisse: Fondement,
        pub mission_a_l_etranger: Fondement,
        pub retours_gardes: Fondement,
        pub indemnites_deja_percues: Fondement,
        pub abonnement_de_transport: Fondement,
        pub echelons_3090: Fondement,
        pub ferie_chome: Fondement,
        pub recu_pour_solde_de_tout_compte: Fondement,
        pub demande_du_remboursement_de_l_activite_partielle: Fondement,
        pub conservation_des_bulletins: Fondement,
        pub conservation_du_registre: Fondement,
        pub reponse_de_la_dgfip: Fondement,
        pub travailleurs_handicapes: TextesDesTravailleursHandicapes,
        pub contribution_supplementaire_a_l_apprentissage: TextesDeLaContributionSupplementaire,
        pub suite_d_un_cdd: TextesDeLaSuiteDUnCdd,
        pub taux_de_prelevement_transmis: Fondement,
        pub depot_de_la_dsn: TextesDuDepotDeLaDsn,
        pub salaire_du_cirque: Fondement,
        pub mensualisation: Fondement,
        pub abonnement_exonere: Fondement,
        pub mois_incomplet_d_un_artiste_1285: Fondement,
        pub exoneration_de_la_taxe_d_apprentissage: Fondement,
        pub affectation_sur_un_lieu: TextesDeLAffectation,
        pub cddu_audiovisuel_2642: TextesDuCdduAudiovisuel,
        pub declarations_de_l_annee: TextesDesDeclarationsDeLAnnee,
        pub plafonds_de_la_quotite: Fondement,
        pub contrat_court: Fondement,
        pub proratas: TextesDesProratas,
        pub versements_de_la_taxe_sur_les_salaires: TextesDesVersementsDeLaTaxe,
        pub etablissement_neuf: TextesDeLEtablissementNeuf,
        pub codes_du_bordereau: TextesDesCodesDuBordereau,
        pub mobilite_des_artistes: Fondement,
        pub cessation_d_activite: TextesDeLaCessation,
        pub preavis: TextesDuPreavis,
        pub decisions: TextesDesDecisions,
        pub manieres: TextesDesManieres,
        pub parts: TextesDesParts,
        pub transports: TextesDesTransports,
        pub activite_partielle: TextesDeLActivitePartielle,
        pub franchise_de_tva: TextesDeLaFranchise,
        pub valeurs_datees: TextesDesValeursDatees,
        pub prelevement_sans_taux_transmis: TextesDuPrelevement,
        pub deduction_des_professions: TextesDeLaDeduction,
        pub arretes_de_tarification: Vec<TextesDUnArrete>,
        pub sante_des_permanents: BTreeMap<crate::forme_bareme::NiveauDeGarantie, TextesDUnNiveauDeSante>,
        pub repartition_de_la_retraite: BTreeMap<crate::fiche::Idcc, Fondement>,
        pub formation_des_permanents: TextesDeLaFormation,
        pub paiement_a_audiens: Fondement,
        pub majorations_des_conges: TextesDesMajorationsDesConges,
        pub frais_hors_metropole: TextesDesFraisHorsMetropole,
    }
}

regles! {
    /// Le SMIC et les plafonds : la ligne d'une table, puis chaque texte qui les releve.
    pub struct TextesDesValeursDatees {
        pub smic_du_boss: Fondement,
        pub smic: Vec<Fondement>,
        pub plafond_du_boss: Fondement,
        pub plafond_journalier_d_audiens: Fondement,
        pub plafonds: Vec<TextesDUnPlafond>,
    }
}

regles! {
    pub struct TextesDUnPlafond {
        pub mensuel: Fondement,
        pub journalier: Fondement,
    }
}

regles! {
    /// Le prelevement a la source sans taux transmis : les grilles de chaque zone, et l'abattement d'un contrat court.
    pub struct TextesDuPrelevement {
        pub metropole: Vec<TextesDUneGrille>,
        pub guadeloupe_reunion_martinique: Vec<TextesDUneGrille>,
        pub guyane_mayotte: Vec<TextesDUneGrille>,
        pub abattement_d_un_contrat_court: Vec<Fondement>,
    }
}

regles! {
    /// La deduction forfaitaire specifique : les professions d'un meme taux, et ses deux limites.
    pub struct TextesDeLaDeduction {
        pub categories: BTreeMap<crate::forme_bareme::CategorieDfs, TextesDUneCategorie>,
        pub annee_par_annee: Fondement,
        pub par_annee: Fondement,
        pub de_la_reduction: Fondement,
    }
}

regles! {
    /// La contribution conventionnelle a la formation des permanents : les lignes du tableau de chaque champ.
    pub struct TextesDeLaFormation {
        pub audiovisuel_et_cinema: Fondement,
        pub espaces_de_loisirs: Fondement,
    }
}

regles! {
    /// Un niveau de complementaire sante : les fiches de l'organisme pour chaque personne, et la clause que ce niveau suit.
    pub struct TextesDUnNiveauDeSante {
        pub assure: Fondement,
        pub conjoint: Fondement,
        pub enfant: Fondement,
        pub de_la_convention: Option<Fondement>,
    }
}

regles! {
    /// L'arrete de tarification d'une annee : son titre, la colonne qu'il ajoute au taux national, ses rangees et leurs notes.
    pub struct TextesDUnArrete {
        pub titre: Fondement,
        pub seconde_colonne: Option<Fondement>,
        pub risques: Fondement,
        pub notes: Fondement,
    }
}

regles! {
    pub struct TextesDUneCategorie {
        pub professions: Fondement,
        pub suppression: Fondement,
    }
}

regles! {
    pub struct TextesDUneGrille {
        pub a_compter_du: Fondement,
        pub tableau: Fondement,
    }
}

regles! {
    pub struct TextesDesMajorationsDesConges {
        pub droit_commun: Fondement,
        pub apprentissage_d_un_intermittent: Fondement,
    }
}

regles! {
    pub struct TextesDesParts {
        pub jour_sans_horaire: Fondement,
        pub sante: Fondement,
        pub apprentissage_en_alsace_moselle: Fondement,
        pub sans_solde_en_alsace_moselle: Fondement,
        pub prevoyance_des_cadres: Fondement,
        pub salaire_perdu: Fondement,
    }
}

regles! {
    pub struct TextesDesTransports {
        pub forfait_mobilites: Fondement,
        pub forfait_et_abonnement: Fondement,
        pub bareme_kilometrique: TextesDuBaremeKilometrique,
    }
}

regles! {
    pub struct TextesDuBaremeKilometrique {
        pub tarifs: Fondement,
        pub distance: Fondement,
        pub electriques: Fondement,
    }
}

regles! {
    pub struct TextesDeLActivitePartielle {
        pub indemnite: Fondement,
        pub plafond: Fondement,
        pub duree_du_contrat: Fondement,
        pub moyenne_des_primes: Fondement,
        pub remboursement: Fondement,
        pub minimum_au_tableau: Fondement,
        pub minimum_releve: Fondement,
        pub jour_du_minimum_releve: Fondement,
        pub minimum_du_remboursement_au_tableau: Fondement,
        pub minimum_du_remboursement: Fondement,
        pub jour_du_minimum_du_remboursement: Fondement,
        pub spectacle_annule: Fondement,
        pub rupture_anticipee: Fondement,
    }
}

regles! {
    pub struct TextesDesFraisHorsMetropole {
        pub par_jour: Fondement,
        pub dom: Fondement,
        pub pacifique: Fondement,
        pub monaco: Fondement,
        pub exoneration_a_monaco: Fondement,
        pub terres_australes: Fondement,
    }
}

regles! {
    pub struct TextesDeLaFranchise {
        pub exoneration: Fondement,
        pub plafonds: Fondement,
        pub exoneration_de_2027: Fondement,
        pub total_de_2027: Fondement,
        pub services_de_2027: Fondement,
        pub entree_en_vigueur: Fondement,
    }
}

regles! {
    pub struct TextesDuPreavis {
        pub apres_six_mois: Fondement,
        pub apres_deux_ans: Fondement,
        pub fin_d_essai: Fondement,
    }
}

regles! {
    pub struct TextesDesDecisions {
        pub fiche_archivee: Fondement,
        pub absence_du_lieu: Fondement,
        pub chapitres_d_avance: Fondement,
        pub agenda: Fondement,
        pub article_abroge: Fondement,
        pub artiste_et_technicien: Fondement,
        pub annee_des_heures: Fondement,
        pub indemnite_a_l_etranger: Fondement,
        pub personnel_du_spectacle: Fondement,
        pub emplois_du_mois: Fondement,
        pub taux_lu_dans_une_dsn: Fondement,
        pub periode_finie: Fondement,
        pub absence_dans_l_anciennete: Fondement,
        pub mois_commence: Fondement,
        pub somme_partagee: Fondement,
    }
}

regles! {
    pub struct TextesDesManieres {
        pub conge_d_un_mois_coupe: Fondement,
        pub indemnites_d_un_mois_coupe: Fondement,
        pub net_d_un_arret: Fondement,
        pub reduction_d_un_mois_coupe: Fondement,
        pub au_dela_du_dernier_palier: Fondement,
        pub plafond_du_mois_d_un_intermittent: Fondement,
        pub commune_sans_taux: Fondement,
        pub nationalite_d_un_territoire: Fondement,
        pub lieu_d_un_permanent: Fondement,
        pub fin_d_un_contrat_a_cheval: Fondement,
        pub historique_d_un_contrat: Fondement,
        pub credit_d_un_organisme: Fondement,
        pub heures_majorees: Fondement,
        pub prix_d_une_heure: Fondement,
        pub deduction_de_la_prevoyance_reintegree: Fondement,
        pub majoration_de_la_prevoyance_reintegree: Fondement,
        pub conges_a_la_fin: Fondement,
        pub arrondi_des_conges: Fondement,
        pub jours_de_conge: Fondement,
        pub heures_supplementaires: Fondement,
        pub artiste_a_la_semaine_3097: Fondement,
    }
}

regles! {
    pub struct TextesDeLAffectation {
        pub premiere_baisse: Fondement,
        pub seconde_baisse: Fondement,
        pub fin: Fondement,
    }
}

regles! {
    pub struct TextesDuCdduAudiovisuel {
        pub court: Fondement,
        pub au_mois: Fondement,
    }
}

regles! {
    pub struct TextesDesDeclarationsDeLAnnee {
        pub solde_de_la_taxe_d_apprentissage: Fondement,
        pub assujettissement_fiscal: Fondement,
    }
}

regles! {
    pub struct TextesDesProratas {
        pub plafond_d_un_mois_commence: Fondement,
        pub effectif_d_un_mois_commence: Fondement,
        pub plafond_d_une_absence: Fondement,
        pub plafond_d_une_activite_partielle: Fondement,
        pub plafond_des_jours_payes: Fondement,
        pub plafond_d_un_temps_partiel: Fondement,
        pub salaire_d_un_temps_partiel: Fondement,
        pub heures_d_un_jour: Fondement,
        pub smic_d_un_mois_d_absence: Fondement,
    }
}

regles! {
    pub struct TextesDesVersementsDeLaTaxe {
        pub annuel: Fondement,
        pub mensuel: Fondement,
    }
}

regles! {
    pub struct TextesDeLEtablissementNeuf {
        pub annees: Fondement,
        pub fin: Fondement,
    }
}

regles! {
    pub struct TextesDesCodesDuBordereau {
        pub taxe_d_apprentissage: Fondement,
        pub taxe_d_apprentissage_en_alsace_moselle: Fondement,
        pub solde_de_la_taxe_d_apprentissage: Fondement,
        pub contribution_supplementaire_a_l_apprentissage: Fondement,
        pub formation_des_intermittents: Fondement,
        pub formation_d_une_petite_entreprise: Fondement,
        pub formation_d_une_grande_entreprise: Fondement,
        pub contribution_pour_l_emploi_des_handicapes: Fondement,
        pub depenses_non_engagees_d_un_accord: Fondement,
        pub versement_mobilite: Fondement,
        pub versement_mobilite_des_artistes: Fondement,
        pub versement_mobilite_additionnel: Fondement,
        pub versement_mobilite_additionnel_des_artistes: Fondement,
        pub versement_mobilite_regional_et_rural: Fondement,
        pub versement_mobilite_regional_et_rural_des_artistes: Fondement,
    }
}

regles! {
    pub struct TextesDeLaCessation {
        pub assujettissement: Fondement,
        pub taxe_d_apprentissage: Fondement,
        pub contribution_supplementaire: Fondement,
        pub contributions: Fondement,
        pub taxe_sur_les_salaires: Fondement,
    }
}

regles! {
    pub struct TextesDeLaDureeDuTravail {
        pub journee: Fondement,
        pub journee_convenue: Fondement,
        pub semaine: Fondement,
        pub semaine_autorisee: Fondement,
        pub moyenne: Fondement,
        pub moyenne_convenue: Fondement,
        pub moyenne_autorisee: Fondement,
    }
}

regles! {
    pub struct TextesDeLEssai {
        pub cdd: Fondement,
        pub ouvriers_et_employes: Fondement,
        pub maitrise_et_techniciens: Fondement,
        pub cadres: Fondement,
        pub artistes_3090: Fondement,
    }
}

regles! {
    pub struct TextesDeLaDeclaration {
        pub principe: Fondement,
        pub au_plus_tot: Fondement,
    }
}

regles! {
    pub struct TextesDesTravailleursHandicapes {
        pub obligation: Fondement,
        pub depenses: Fondement,
        pub montants: Fondement,
        pub sans_action: Fondement,
        pub aptitude_particuliere: Fondement,
        pub sous_traitance: Fondement,
    }
}

regles! {
    pub struct TextesDeLaContributionSupplementaire {
        pub redevables: Fondement,
        pub taux: Fondement,
        pub progression: Fondement,
        pub alsace_moselle: Fondement,
        pub declaration: Fondement,
        pub assiette: Fondement,
    }
}

regles! {
    pub struct TextesDeLaSuiteDUnCdd {
        pub reprise: Fondement,
        pub principe: Fondement,
    }
}

regles! {
    pub struct TextesDuDepotDeLaDsn {
        pub heure_limite: Fondement,
        pub avance_et_retard: Fondement,
    }
}

crate::cle_opaque! {
    pub struct NomDeNotion, "nom d'une notion";
}

regles! {
    /// UNE NOTION, par les facons dont les textes la disent.
    pub struct UneNotion {} designe {
        pub facons: Facons,
    }
}

crate::cle_opaque! {
    pub struct NomDePublic, "nom d'un public";
}

crate::cle_opaque! {
    pub struct NomDeTableau, "nom d'un tableau";
}

regles! {
    /// UNE COTISATION : ses facons, le texte qui la definit, et ceux qui disent ses taux.
    pub struct UneCotisation {
        pub source: Option<Fondement>,
        /// Sur quoi elle porte.
        pub assiette: Option<Fondement>,
        #[serde(default)]
        pub taux: BTreeMap<NomDeDefinition, Fondement>,
    } designe {
        pub facons: Facons,
        pub tranche_2: Option<QuelleTranche2>,
    }
}

/// Laquelle des deux tranches 2 ses textes nomment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuelleTranche2 {
    RetraiteComplementaire,
    Prevoyance,
}

impl socle::valeur_de_texte::Designation for QuelleTranche2 {}

impl Definition {
    pub fn texte(&self) -> &Fondement {
        &self.source
    }
}

pub const MOTS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("vocabulaire.json");
const ILLISIBLE: &str = socle::du_logiciel!("Le vocabulaire livré avec le logiciel ne se lit pas.");

pub fn mots() -> R<Arc<Vocabulaire>> {
    static CACHE: OnceLock<Arc<Vocabulaire>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("vocabulaire.json"), ILLISIBLE, Ok)
}

pub fn duree_legale() -> R<Par<Heures, Semaines>> {
    Ok(mots()?.duree_legale.par_semaine)
}

#[track_caller]
pub fn semaine_du(j: Jour) -> R<Periode> {
    mots()?.semaine.va.fait(|c| match c {
        JoursDeLaSemaine::DuLundiAuDimanche => Periode::semaine_civile(j),
    })
}

#[diagnostic::on_unimplemented(message = "« {Self} » n'a pas de définition : un mot en a une, dans `vocabulaire.json`")]
pub trait Defini {
    fn definition() -> R<Selon>;
}

impl Defini for HeuresSupplementaires {
    fn definition() -> R<Selon> {
        let m = mots()?;
        Ok(Selon::from(&m.heure_supplementaire.source).joint(&m.duree_legale.source).joint(m.decompte_par_semaine.texte()).joint(&m.semaine.source))
    }
}

impl Defini for HeuresComplementaires {
    fn definition() -> R<Selon> {
        Ok(mots()?.heure_complementaire.texte().into())
    }
}

impl Defini for MajorationDeSalaire {
    fn definition() -> R<Selon> {
        Ok(mots()?.majoration_de_salaire.texte().into())
    }
}
