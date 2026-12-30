//! UN AVIS DE LA PAIE : une phrase courte, et le texte qui la fonde, avec ses mots et son lien (Leandre, 26/12/2026 :
//! « Chaque explication, elle doit être basée sur un texte, avec les mots du texte et avec un lien », « Tout doit être
//! prouvé, vérifié, vérifiable. Et contestable aussi »).
//!
//! LE VERROU EST DANS LES TYPES. Un avis ne se fabrique que de deux pieces :
//! - sa phrase (`PhraseCourte`), que seule `dit!` ecrit : trop longue, ou qui nomme un texte au lieu de le lier, elle ne
//!   se compile pas ;
//! - ce qui la fonde (`Selon`), jamais vide : un fondement d'une donnee livree, dont l'essai des sources verifie que les
//!   mots sont dans le texte depose, et qui ne se lit pas sans la page ou il s'ouvre (`source::Source`).
//!
//! Le detail d'un calcul, et les mots du texte, vont dans le « i » (`Avis::detail`).

use crate::source::{Fondement, PassagesLus, Source, TexteALire};
use socle::echec::R;
use socle::texte::nomme_un_texte;
use std::sync::{Arc, OnceLock};

/// Ce qu'une phrase ecrite dans le code compte au plus, ses valeurs non comprises.
const PHRASE_AU_PLUS: usize = 150;
/// Ce qu'elle compte au plus une fois ses valeurs mises : elle tient en deux lignes de la carte.
const DITE_AU_PLUS: usize = 260;

/// LE VERROU D'UN DETAIL, joue par le compilateur (`detail!`) : il se dit long, mais ne nomme pas de texte ; ce qu'une
/// main ecrirait la ne serait relie a rien, et ne sonnerait pas le jour ou le texte change.
#[doc(hidden)]
pub const fn verifier_le_detail(detail: &str) {
    if nomme_un_texte(detail) {
        panic!("{}", NOMME);
    }
    socle::texte::exiger_des_nombres_pris_a_leur_regle(detail);
}

/// LE VERROU DES ENDROITS QU'UN AVIS NOMME (`dit!`, `detail!`) : chacun s'ouvre d'un clic.
#[doc(hidden)]
pub const fn verifier_les_liens(dit: &str) {
    socle::texte::exiger_un_lien(dit);
    socle::texte::exiger_ou_est_la_fiche(dit);
}

const NOMME: &str = "un avis ne nomme pas un texte, il le lie : `Selon`";

/// LE VERROU D'UNE PHRASE, joue par le compilateur (`dit!`) : courte, et sans le nom d'un texte (« L. 1234 », « art. »,
/// « BOSS », « § »...), qui se lie (`Selon`) au lieu de se nommer.
#[doc(hidden)]
pub const fn verifier(phrase: &str) {
    if let Some(faute) = faute(phrase) {
        panic!("{}", faute);
    }
    socle::texte::exiger_des_nombres_pris_a_leur_regle(phrase);
}

/// Ce qu'une phrase a de trop pour etre celle d'un avis ; rien, si elle est courte et ne nomme aucun texte.
const fn faute(phrase: &str) -> Option<&'static str> {
    let b = phrase.as_bytes();
    let (mut i, mut lettres, mut valeur) = (0, 0, false);
    while i < b.len() {
        if b[i] == b'{' {
            valeur = true;
        }
        // Une lettre accentuee compte pour une : ses octets de suite ne se comptent pas.
        if !valeur && b[i] & 0xC0 != 0x80 {
            lettres += 1;
        }
        if b[i] == b'}' {
            valeur = false;
        }
        i += 1;
    }
    if lettres > PHRASE_AU_PLUS {
        return Some("un avis est une phrase courte : le détail va dans le « i » (`Avis::en_detail`)");
    }
    if nomme_un_texte(phrase) {
        return Some(NOMME);
    }
    None
}

/// LA PHRASE D'UN AVIS, courte : ce qui se passe, ou ce que la personne a a faire. Seule `dit!` l'ecrit.
#[derive(Debug, Clone, PartialEq)]
pub struct PhraseCourte(String);

impl PhraseCourte {
    /// Ce que `dit!` a compose. Des valeurs trop longues (une liste entiere) font echouer l'essai qui les joue.
    #[doc(hidden)]
    pub fn composee(texte: String) -> PhraseCourte {
        debug_assert!(texte.chars().count() <= DITE_AU_PLUS, "avis trop long, le détail va dans le « i » : {}", texte);
        debug_assert!(!socle::texte::nomme_un_article(&texte), "{} : {}", NOMME, texte);
        PhraseCourte(texte)
    }
}

/// CE QUE LE « i » D'UN AVIS DIT DU CALCUL, avant les mots des textes : aussi long qu'il faut, et sans en nommer un
/// lui-meme. Seule `detail!` l'ecrit.
#[derive(Debug, Clone, PartialEq)]
pub struct Detail(String);

impl Detail {
    /// Ce que `detail!` a compose. Une valeur qui nomme un article de loi fait echouer l'essai qui la joue.
    #[doc(hidden)]
    pub fn compose(texte: String) -> Detail {
        debug_assert!(!socle::texte::nomme_un_article(&texte), "{} : {}", NOMME, texte);
        Detail(texte)
    }
}

impl std::fmt::Display for Detail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// UN DETAIL DU « i » : comme `format!`, d'un litteral que le compilateur verifie (`avis::verifier_le_detail`).
#[macro_export]
macro_rules! detail {
    ($detail:literal $($valeurs:tt)*) => {{
        const _: () = $crate::avis::verifier_le_detail($detail);
        const _: () = $crate::avis::verifier_les_liens($detail);
        $crate::avis::Detail::compose(format!($detail $($valeurs)*))
    }};
}

/// UNE PHRASE D'AVIS : comme `format!`, d'un litteral que le compilateur verifie (`avis::verifier`).
#[macro_export]
macro_rules! dit {
    ($phrase:literal $($valeurs:tt)*) => {{
        const _: () = $crate::avis::verifier($phrase);
        const _: () = $crate::avis::verifier_les_liens($phrase);
        $crate::avis::PhraseCourte::composee(format!($phrase $($valeurs)*))
    }};
}

/// CE QUI FONDE UN AVIS : les passages de texte qui le disent, au moins un ; et ce que le « i » en dit avant leurs mots
/// (le detail d'une `Raison`).
#[derive(Debug, Clone, PartialEq)]
pub struct Selon {
    detail: String,
    sources: Vec<Source>,
}

impl Selon {
    pub fn precise(mut self, Detail(detail): Detail) -> Selon {
        self.detail = detail;
        self
    }

    /// Ses mots tels qu'un « i » les montre : le detail, puis ce que dit chaque texte.
    pub fn mots(&self) -> String {
        Some(self.detail.clone()).into_iter().filter(|d| !d.is_empty()).chain(self.sources.iter().map(Source::recopie)).collect::<Vec<_>>().join("\n")
    }

    pub fn citations(&self) -> Vec<&str> {
        self.sources.iter().map(|s| &*s.citation).collect()
    }

    /// Ses textes, chacun nomme une fois et ouvert sur son passage (`TexteALire::meme_page`).
    pub fn liens(&self) -> Vec<TexteALire> {
        self.sources.iter().map(TexteALire::nomme).fold(Vec::new(), |mut vus, lien| {
            if !vus.iter().any(|l: &TexteALire| l.meme_page(&lien)) {
                vus.push(lien);
            }
            vus
        })
    }

    /// Ses textes tels qu'un papier les imprime : leurs mots, leur nom et l'adresse publique ou les lire.
    pub fn ecrits(&self) -> Vec<String> {
        self.sources.iter().map(Source::imprimee).collect()
    }

    pub fn joint(mut self, autre: impl Into<Selon>) -> Selon {
        for s in autre.into().sources {
            if !self.sources.contains(&s) {
                self.sources.push(s);
            }
        }
        self
    }

    /// Le meme, et les passages d'un autre texte a la suite.
    pub fn avec(mut self, autre: impl Into<Selon>) -> Selon {
        self.sources.extend(autre.into().sources);
        self
    }
}

impl From<Selon> for socle::echec::TexteDuRefus {
    fn from(s: Selon) -> socle::echec::TexteDuRefus {
        socle::echec::TexteDuRefus { detail: s.mots(), lire: s.liens().into_iter().map(Into::into).collect() }
    }
}

impl From<&TexteDAvis> for socle::echec::TexteDuRefus {
    fn from(t: &TexteDAvis) -> socle::echec::TexteDuRefus {
        Selon::from(t).into()
    }
}

impl From<&Fondement> for socle::echec::TexteDuRefus {
    fn from(f: &Fondement) -> socle::echec::TexteDuRefus {
        Selon::from(f).into()
    }
}

impl From<&Selon> for Selon {
    fn from(s: &Selon) -> Selon {
        s.clone()
    }
}

impl From<&Fondement> for Selon {
    fn from(f: &Fondement) -> Selon {
        Selon { detail: String::new(), sources: f.sources().into_iter().cloned().collect() }
    }
}

impl From<&Source> for Selon {
    fn from(s: &Source) -> Selon {
        Selon { detail: String::new(), sources: vec![s.clone()] }
    }
}

impl From<&PassagesLus<'_>> for Selon {
    fn from(p: &PassagesLus<'_>) -> Selon {
        Selon { detail: String::new(), sources: p.sources().iter().map(|s| (*s).clone()).collect() }
    }
}

impl From<&Raison> for Selon {
    fn from(r: &Raison) -> Selon {
        r.selon.clone()
    }
}

/// POURQUOI UNE CHOSE N'EST PAS DUE, ou l'est par un autre texte : quelques mots, que la phrase d'un avis reprend, et ce
/// qui les fonde. Une donnee livree l'ecrit `{dit, detail, source}`, sous le meme verrou que `dit!`.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(try_from = "RaisonEcrite")]
pub struct Raison {
    dit: String,
    selon: Selon,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RaisonEcrite {
    dit: String,
    detail: Option<String>,
    source: Fondement,
}

impl socle::valeur_de_texte::Regle for Raison {}

impl socle::valeur_de_texte::Regle for CeQueDitLeI {}

impl TryFrom<RaisonEcrite> for Raison {
    type Error = String;
    fn try_from(r: RaisonEcrite) -> Result<Raison, String> {
        if let Some(faute) = faute(&r.dit) {
            return Err(format!("{} : {}", r.dit, faute));
        }
        if r.detail.as_ref().is_some_and(|d| nomme_un_texte(d)) {
            return Err(format!("{} : {}", r.dit, NOMME));
        }
        let selon = Selon { detail: r.detail.into_iter().collect(), ..Selon::from(&r.source) };
        Ok(Raison { dit: r.dit, selon })
    }
}

impl Raison {
    pub fn de(PhraseCourte(dit): PhraseCourte, selon: impl Into<Selon>) -> Raison {
        Raison { dit, selon: selon.into() }
    }

    /// La meme, avec ce que le « i » en dit de plus.
    pub fn en_detail(mut self, Detail(detail): Detail) -> Raison {
        self.selon.detail = detail;
        self
    }

    /// Le texte qui la fonde.
    pub fn selon(&self) -> &Selon {
        &self.selon
    }

    /// Ses mots, sans majuscule ni point : la phrase qui les reprend les a.
    pub fn dit(&self) -> &str {
        &self.dit
    }
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(try_from = "IEcrit")]
pub struct CeQueDitLeI {
    dits: Vec<String>,
    selon: Option<Selon>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct IEcrit {
    comment: Option<String>,
    regle: Option<String>,
    source: Option<Fondement>,
}

impl TryFrom<IEcrit> for CeQueDitLeI {
    type Error = String;
    fn try_from(i: IEcrit) -> Result<CeQueDitLeI, String> {
        let textes: Vec<&str> = i.source.iter().flat_map(|s| s.citations()).collect();
        if let Some((c, n)) = i.comment.as_ref().and_then(|c| socle::valeur_de_texte::grandeur_non_dite(c, &textes).map(|n| (c, n))) {
            return Err(format!("{} : aucune `source` ne dit « {} »", c, n));
        }
        let dits: Vec<String> = i.comment.into_iter().chain(i.regle.clone()).collect();
        if let Some(d) = dits.iter().find(|d| nomme_un_texte(d)) {
            return Err(format!("{} : {}", d, NOMME));
        }
        if let (Some(regle), Some(source)) = (&i.regle, &i.source) {
            if let Some(nombre) = source.nombre_non_dit(regle) {
                return Err(format!("{} : « {} » n'est dans aucun de ses textes", regle, nombre));
            }
        }
        match (dits.is_empty(), i.regle, i.source) {
            (true, _, _) => Err("un « i » dit quelque chose : `comment`, ou `regle` et sa `source`".to_string()),
            (_, Some(_), Some(source)) => Ok(CeQueDitLeI { dits, selon: Some(Selon::from(&source)) }),
            (_, None, None) => Ok(CeQueDitLeI { dits, selon: None }),
            (_, Some(regle), None) => Err(format!("{} : une règle sans sa `source`", regle)),
            (_, None, Some(_)) => Err("une `source` sans la `regle` qu'elle fonde".to_string()),
        }
    }
}

impl CeQueDitLeI {
    /// La regle qu'une case suit, et son texte.
    pub fn regle(Detail(regle): Detail, selon: impl Into<Selon>) -> CeQueDitLeI {
        CeQueDitLeI { dits: vec![regle], selon: Some(selon.into()) }
    }

    /// Comment la remplir, quand aucune regle ne s'y joue.
    pub fn comment(Detail(comment): Detail) -> CeQueDitLeI {
        CeQueDitLeI { dits: vec![comment], selon: None }
    }

    /// Ce qu'il dit, un paragraphe par ligne, sans les mots des textes.
    pub fn dits(&self) -> &[String] {
        &self.dits
    }

    /// Le texte de sa regle, s'il en dit une.
    pub fn selon(&self) -> Option<&Selon> {
        self.selon.as_ref()
    }
}

/// L'AIDE D'UNE CASE, une phrase courte sous elle ou au survol, ne nomme aucun texte : c'est son « i » qui le lie. Celle qui
/// en nomme un rend sa faute.
pub fn aide_sans_texte(aide: &str) -> Result<(), String> {
    match nomme_un_texte(aide) {
        true => Err(format!("{} : {}", aide, NOMME)),
        false => Ok(()),
    }
}

/// Le fondement d'une section livree (`source`) : celle qui n'en a pas ne fonde aucun avis, c'est une faute du logiciel.
#[track_caller]
pub fn texte_de<'a>(source: &'a Option<Fondement>, fichier: &socle::fichiers::CheminRelatif, section: &str) -> R<&'a Fondement> {
    source.as_ref().ok_or_else(|| socle::echec::livree_dite(fichier, "source", section))
}

/// UN AVIS POSE SUR LA PAIE ; `info` : il renseigne sans rien demander, ou vient de la convention (un minimum), en gris
/// sur la carte ; sinon il demande de verifier ou de corriger. Il s'ecrit dans la paie et dans son compteur de conges,
/// `detail` et `liens` quand il en a : ce qui s'y relit est ce que la personne a vu.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "AvisEcrit")]
pub struct Avis {
    texte: String,
    info: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    detail: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    liens: Vec<TexteALire>,
}

impl Avis {
    /// Un avis qui renseigne.
    pub fn info(phrase: PhraseCourte, selon: impl Into<Selon>) -> Avis {
        Avis::nouveau(phrase, true, selon.into())
    }

    /// Un avis qui demande de verifier ou de corriger.
    pub fn avertir(phrase: PhraseCourte, selon: impl Into<Selon>) -> Avis {
        Avis::nouveau(phrase, false, selon.into())
    }

    fn nouveau(PhraseCourte(texte): PhraseCourte, info: bool, selon: Selon) -> Avis {
        Avis { texte, info, detail: String::new(), liens: Vec::new() }.et_selon(selon)
    }

    /// Le meme, fonde aussi sur `selon` : ses mots a la suite dans le « i », son lien a la suite des autres.
    pub fn et_selon(mut self, selon: impl Into<Selon>) -> Avis {
        let selon = selon.into();
        if !selon.detail.is_empty() && !self.detail.contains(&selon.detail) {
            self.detail.push_str(if self.detail.is_empty() { "" } else { "\n" });
            self.detail.push_str(&selon.detail);
        }
        for s in selon.sources {
            let cite = s.recopie();
            if !self.detail.contains(&cite) {
                self.detail.push_str(if self.detail.is_empty() { "" } else { "\n" });
                self.detail.push_str(&cite);
            }
            let lien = TexteALire::nomme(&s);
            if !self.liens.iter().any(|l| l.meme_page(&lien)) {
                self.liens.push(lien);
            }
        }
        self
    }

    /// Le meme, son detail en tete du « i », avant les mots des textes : le calcul, un cas de plus.
    pub fn en_detail(mut self, Detail(detail): Detail) -> Avis {
        self.detail = if self.detail.is_empty() { detail } else { format!("{}\n{}", detail, self.detail) };
        self
    }

    pub fn texte(&self) -> &str {
        &self.texte
    }

    pub fn est_une_info(&self) -> bool {
        self.info
    }

    /// Ce que dit son « i » : le detail du calcul, et les mots de chaque texte. Vide pour un avis ecrit avant lui.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Les textes qui le fondent, chacun nomme et ouvert sur son passage. Vide pour un avis ecrit sans.
    pub fn liens(&self) -> &[TexteALire] {
        &self.liens
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct TexteDAvis {
        pub quoi: String,
        pub source: Fondement,
    }
}

impl From<&TexteDAvis> for Selon {
    fn from(t: &TexteDAvis) -> Selon {
        Selon::from(&t.source)
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct TextesDesAvis {
        pub quoi: String,
        pub versement_trop_tard: TexteDAvis,
        pub metiers_de_l_usage: TexteDAvis,
        pub emplois_de_l_usage_1285: TexteDAvis,
        pub conges_d_un_cdd: TexteDAvis,
        pub au_dela_du_contingent: TexteDAvis,
        pub indemnites_deduites: TexteDAvis,
        pub maintien_des_intermittents: TexteDAvis,
        pub anciennete_du_maintien: TexteDAvis,
        pub clauses_de_la_convention: TexteDAvis,
        pub stage_en_jours: TexteDAvis,
        pub heures_a_temps_partiel: TexteDAvis,
        pub mois_incomplet: TexteDAvis,
        pub mois_incomplet_d_un_artiste_1285: TexteDAvis,
        pub feries_payes: TexteDAvis,
        pub jours_feries: TexteDAvis,
        pub conges_pendant_un_arret: TexteDAvis,
        pub conges_non_pris: TexteDAvis,
        pub conges_par_anticipation: TexteDAvis,
        pub deduction_par_annee: TexteDAvis,
        pub deduction_et_smic: TexteDAvis,
        pub activite_partielle_autorisation: TexteDAvis,
        pub activite_partielle_et_complement: TexteDAvis,
        pub maladie_hors_de_france: TexteDAvis,
        pub regime_local_et_remplacement: TexteDAvis,
        pub cotisation_precomptee: TexteDAvis,
        pub un_contrat_un_numero: TexteDAvis,
        pub code_emploi_du_spectacle: TexteDAvis,
        pub cadre_ou_non_cadre: TexteDAvis,
        pub rupture_notifiee_pendant_le_contrat: TexteDAvis,
        pub liste_de_l_annexe_8: TexteDAvis,
        pub heures_d_un_technicien: TexteDAvis,
        pub minimum_d_un_temps_plein: TexteDAvis,
        pub arret_de_travail: TexteDAvis,
        pub suspension_du_contrat: TexteDAvis,
        pub activite_pendant_un_arret: TexteDAvis,
        pub salaire_perdu_aux_conges: TexteDAvis,
        pub le_smic_vaut_pour_tous: TexteDAvis,
        pub conges_d_un_cdd_suivi_d_un_cdi: TexteDAvis,
        pub conges_par_la_caisse: TexteDAvis,
        pub preavis_et_fin_du_contrat: TexteDAvis,
        pub mise_a_la_retraite_sans_l_age: TexteDAvis,
        pub indemnite_speciale_d_inaptitude: TexteDAvis,
        pub type_de_preavis: TexteDAvis,
        pub csg_d_une_rupture_conventionnelle: TexteDAvis,
        pub annule_et_remplace: TexteDAvis,
        pub une_dsn_par_mois: TexteDAvis,
        pub dsn_sans_salarie: TexteDAvis,
        pub contrat_sans_versement: TexteDAvis,
        pub cloture_d_un_exercice: TexteDAvis,
        pub taux_par_defaut: TexteDAvis,
        pub taux_recu_apres: TexteDAvis,
        pub taux_atmp_d_avant: TexteDAvis,
        pub fin_d_un_contrat: TexteDAvis,
        pub lieu_dit_au_salarie: TexteDAvis,
        pub anciennete_dans_l_entreprise: TexteDAvis,
        pub delai_d_un_signalement: TexteDAvis,
        pub fin_d_un_stage: TexteDAvis,
        pub taxe_d_apprentissage_et_apprenti: TexteDAvis,
        pub emploi_des_travailleurs_handicapes: TexteDAvis,
        pub dsn_a_l_image_de_la_paie: TexteDAvis,
        pub ordre_d_une_dsn: TexteDAvis,
        pub ordre_d_un_signalement: TexteDAvis,
        pub embauche_deja_declaree: TexteDAvis,
        pub essai_d_une_declaration: TexteDAvis,
        pub somme_versee_a_tort: TexteDAvis,
        pub motif_de_la_rupture: TexteDAvis,
        pub notification_de_la_rupture: TexteDAvis,
        pub dernier_jour_paye: TexteDAvis,
        pub taux_du_prelevement: TexteDAvis,
        pub retenue_des_non_residents: TexteDAvis,
        pub paiement_dit_par_la_dsn: TexteDAvis,
        pub paiement_a_l_urssaf: TexteDAvis,
        pub paiement_de_l_impot: TexteDAvis,
        pub paiement_a_audiens: TexteDAvis,
        pub paiement_a_l_agirc: TexteDAvis,
        pub correction_dans_la_dsn_suivante: TexteDAvis,
        pub cdd_par_ecrit: TexteDAvis,
        pub signature: TexteDAvis,
        pub contrat_d_apprentissage_transmis: TexteDAvis,
        pub declaration_remplacee: TexteDAvis,
        pub effectif_annuel: TexteDAvis,
        pub sante_obligatoire: TexteDAvis,
        pub intermittent_ou_permanent: TexteDAvis,
        pub code_insee_le_plus_proche: TexteDAvis,
        pub un_seul_repas_exonere: TexteDAvis,
        pub un_forfait_par_jour: TexteDAvis,
        pub double_residence_au_logement: TexteDAvis,
        pub installation_en_mobilite: TexteDAvis,
        pub repas_au_restaurant: TexteDAvis,
        pub nuit_a_paris: TexteDAvis,
        pub loge_a_l_etranger: TexteDAvis,
        pub nourri_a_l_etranger: TexteDAvis,
        pub journee_a_l_etranger: TexteDAvis,
        pub facture_au_dela: TexteDAvis,
        pub avantage_en_nature: TexteDAvis,
        pub indemnite_kilometrique: TexteDAvis,
        pub apprentissage_en_un_an: TexteDAvis,
        pub professionnalisation_en_cdi: TexteDAvis,
        pub contrat_a_temps_partiel: TexteDAvis,
        pub salaire_d_avant_une_absence: TexteDAvis,
        pub conge_parental_a_temps_partiel: TexteDAvis,
        pub precarite_non_due: TexteDAvis,
        pub apprentissage_en_cdi: TexteDAvis,
        pub amorcage_sans_remplacement: TexteDAvis,
        pub dernier_envoi_valide: TexteDAvis,
        pub arret_signale_a_tort: TexteDAvis,
        pub temps_partiel_therapeutique: TexteDAvis,
        pub reprise_therapeutique: TexteDAvis,
        pub debut_d_un_arret: TexteDAvis,
        pub fin_d_un_arret: TexteDAvis,
        pub arret_apres_le_dernier_jour: TexteDAvis,
        pub arret_pendant_le_contrat: TexteDAvis,
        pub date_d_un_accident: TexteDAvis,
        pub accident_pendant_le_contrat: TexteDAvis,
        pub subrogation: TexteDAvis,
        pub dates_de_la_subrogation: TexteDAvis,
        pub compte_de_la_subrogation: TexteDAvis,
        pub date_de_la_reprise: TexteDAvis,
        pub reprise_anticipee: TexteDAvis,
        pub fait_deja_survenu: TexteDAvis,
        pub dernier_jour_paye_du_contrat: TexteDAvis,
        pub dernier_jour_avant_le_preavis: TexteDAvis,
        pub dates_d_un_preavis: TexteDAvis,
        pub fin_d_un_preavis: TexteDAvis,
        pub preavis_pendant_le_contrat: TexteDAvis,
        pub preavis_apres_la_notification: TexteDAvis,
        pub preavis_d_un_essai: TexteDAvis,
        pub preavis_d_une_rupture_conventionnelle: TexteDAvis,
        pub notification_obligatoire: TexteDAvis,
        pub motif_selon_le_contrat: TexteDAvis,
        pub prevoyance_hors_du_signalement: TexteDAvis,
        pub remunerations_du_signalement: TexteDAvis,
        pub chauffeurs_et_coursiers: TexteDAvis,
        pub versements_d_un_salarie: TexteDAvis,
        pub contrat_de_prevoyance_declare: TexteDAvis,
        pub compte_preleve: TexteDAvis,
        pub part_patronale_de_la_retraite: TexteDAvis,
        pub motif_d_un_cdd: TexteDAvis,
        pub fin_d_un_cdd_declaree: TexteDAvis,
        pub civilite_du_contact: TexteDAvis,
        pub personne_sans_numero: TexteDAvis,
        pub numero_provisoire: TexteDAvis,
        pub numero_d_une_seule_personne: TexteDAvis,
        pub numero_d_attente: TexteDAvis,
        pub numero_de_remplissage: TexteDAvis,
        pub numero_deja_declare: TexteDAvis,
        pub changement_d_identite: TexteDAvis,
        pub changement_du_contrat: TexteDAvis,
        pub changement_du_mois_declare: TexteDAvis,
        pub changement_d_etablissement: TexteDAvis,
        pub ecriture_d_un_nom: TexteDAvis,
        pub civilite_dans_un_nom: TexteDAvis,
        pub associations_redevables: TexteDAvis,
        pub taxe_sur_les_salaires_outre_mer: TexteDAvis,
        pub chiffres_du_handicap: TexteDAvis,
        pub nombre_de_beneficiaires: TexteDAvis,
        pub delai_de_l_obligation: TexteDAvis,
        pub heure_de_la_dsn: TexteDAvis,
        pub conge_paye_non_declare: TexteDAvis,
        pub echeance_reportee: TexteDAvis,
        pub dpae_avant_l_embauche: TexteDAvis,
        pub avenant_a_temps: TexteDAvis,
        pub contribution_d_un_cdd: TexteDAvis,
        pub plafond_de_chaque_paie: TexteDAvis,
        pub plafond_d_un_mois_commence: TexteDAvis,
        pub nationalite_declaree: TexteDAvis,
        pub compte_rendu_de_france_travail: TexteDAvis,
        pub deduction_d_une_profession: TexteDAvis,
        pub deduction_choisie: TexteDAvis,
        pub heures_en_plus_sans_impot: TexteDAvis,
        pub apprenti_sans_impot: TexteDAvis,
        pub plafond_sur_l_annee: TexteDAvis,
        pub plafond_d_un_temps_partiel: TexteDAvis,
        pub limite_de_la_prevoyance: TexteDAvis,
        pub salaire_mensuel: TexteDAvis,
        pub heures_d_un_bulletin: TexteDAvis,
        pub indemnite_de_fin_de_cdd: TexteDAvis,
        pub mois_en_plusieurs_periodes: TexteDAvis,
        pub transport_dans_l_assiette: TexteDAvis,
        pub fichier_des_ecritures: TexteDAvis,
        pub ecritures_pour_sage_50: TexteDAvis,
        pub ecritures_pour_oxygene: TexteDAvis,
        pub ecritures_pour_sage_100: TexteDAvis,
        pub ecritures_pour_quadra: TexteDAvis,
        pub ecritures_pour_ebp: TexteDAvis,
        pub ecritures_pour_pennylane: TexteDAvis,
        pub registre_du_personnel: TexteDAvis,
        pub mentions_d_un_bulletin: TexteDAvis,
        pub indemnite_de_conges: TexteDAvis,
        pub signalement_d_une_fin: TexteDAvis,
        pub estimation_comptable: TexteDAvis,
        pub franchise_de_tva: TexteDAvis,
        pub abattement_des_associations: TexteDAvis,
        pub prelevement_a_la_source: TexteDAvis,
        pub reduction_generale: TexteDAvis,
        pub heures_d_un_cachet: TexteDAvis,
        pub versement_d_un_salaire: TexteDAvis,
        pub prestation_d_un_volontaire: TexteDAvis,
        pub versement_a_un_organisme: TexteDAvis,
        pub terme_d_un_cdd: TexteDAvis,
        pub personne_remplacee: TexteDAvis,
        pub caisses_dites_au_contrat: TexteDAvis,
        pub emploi_dit_au_salarie: TexteDAvis,
        pub contrat_en_francais: TexteDAvis,
        pub certificat_de_travail: TexteDAvis,
        pub maintien_des_garanties: TexteDAvis,
        pub duree_des_garanties: TexteDAvis,
        pub double_du_recu: TexteDAvis,
        pub recu_denonce: TexteDAvis,
        pub comptes_de_la_paie: TexteDAvis,
        pub cotisations_dues: TexteDAvis,
        pub codes_types_de_personnel: TexteDAvis,
        pub deuil_hors_dsn: TexteDAvis,
        pub fin_dite_par_la_dsn_du_mois: TexteDAvis,
        pub fin_signalee_en_cinq_jours: TexteDAvis,
        pub prolongation_d_un_arret: TexteDAvis,
        pub format_d_une_rubrique: TexteDAvis,
        pub credit_de_l_urssaf: TexteDAvis,
        pub versement_jamais_negatif: TexteDAvis,
        pub credit_d_une_complementaire: TexteDAvis,
        pub credit_du_prelevement: TexteDAvis,
        pub quotite_plafonnee: TexteDAvis,
        pub retours_de_la_dsn_gardes: TexteDAvis,
        pub retours_de_la_dpae_gardes: TexteDAvis,
        pub deux_contrats_pendant_un_arret: TexteDAvis,
        pub embauche_avancee: TexteDAvis,
        pub cdd_rompu_avant_terme: TexteDAvis,
        pub registre_des_stagiaires: TexteDAvis,
        pub base_de_la_casc: TexteDAvis,
    }
}

/// LA SEULE LECTURE DE `avis-base.json` : sa forme.
pub fn textes() -> R<Arc<TextesDesAvis>> {
    static CACHE: OnceLock<Arc<TextesDesAvis>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/avis-base.json"), socle::du_logiciel!("Les textes des avis livrés avec le logiciel ne se lisent pas."), Ok)
}

/// UN AVIS TEL QU'IL S'ECRIT dans une paie ou un compteur. Ecrit avant, il se lit tel qu'il etait, et le premier
/// enregistrement le reecrit : sans `detail` ; sans lien ; avec un lien sans adresse (`LienEcrit`) ; ou avec
/// `convention`, l'adresse de sa seule convention (`TexteALire::la_convention_gardee`). L'avis du minimum conventionnel
/// s'est ecrit d'abord avec cette adresse collee au bout de sa phrase (« … vérifiez-le sur le texte de la convention :
/// https://… . ») : la phrase et l'adresse se separent. `convention` et `liens` ensemble se refusent : aucune ecriture ne
/// les a jamais portes ensemble.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AvisEcrit {
    texte: String,
    info: bool,
    detail: Option<String>,
    convention: Option<socle::adresse::Url>,
    liens: Option<Vec<LienEcrit>>,
}

/// Un lien tel qu'il s'ecrit ; sans adresse, un passage recopie avant que chacun ait la sienne : ses mots vont au detail.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LienEcrit {
    libelle: String,
    adresse: Option<String>,
}

impl TryFrom<AvisEcrit> for Avis {
    type Error = String;
    fn try_from(a: AvisEcrit) -> Result<Avis, String> {
        const AVANT: &str = " vérifiez-le sur le texte de la convention : ";
        let (texte, info) = (a.texte, a.info);
        let mut dits: Vec<String> = a.detail.into_iter().collect();
        match (a.convention, a.liens) {
            (None, Some(ecrits)) => {
                let mut liens = Vec::new();
                for l in ecrits {
                    match l.adresse {
                        Some(adresse) => liens.push(TexteALire::garde(l.libelle, adresse)),
                        None => dits.push(l.libelle),
                    }
                }
                Ok(Avis { texte, info, detail: dits.join("\n"), liens })
            }
            (Some(adresse), None) => Ok(Avis { texte, info, detail: dits.join("\n"), liens: vec![TexteALire::la_convention_gardee(&adresse)] }),
            (Some(_), Some(_)) => Err("un avis dit ses liens (`liens`) ou l'adresse de sa convention (`convention`), pas les deux".to_string()),
            (None, None) => {
                // L'ancienne phrase ecrivait « {phrase}{AVANT}{adresse}. » : seul ce dernier point se retire, et une
                // adresse qui finit elle-meme par un point le garde. Une adresse qui ne se lit pas laisse l'avis tel qu'il
                // s'ecrivait, la phrase entiere : le meme texte qu'avant, rien de perdu.
                let ancienne = || {
                    let (phrase, adresse) = texte.rsplit_once(AVANT)?;
                    let adresse = socle::adresse::Url::lire(adresse.strip_suffix('.')?).ok()?;
                    Some((format!("{} vérifiez-le sur le texte de la convention.", phrase), adresse))
                };
                let detail = dits.join("\n");
                Ok(match ancienne() {
                    Some((phrase, adresse)) => Avis { texte: phrase, info, detail, liens: vec![TexteALire::la_convention_gardee(&adresse)] },
                    None => Avis { texte, info, detail, liens: Vec::new() },
                })
            }
        }
    }
}
