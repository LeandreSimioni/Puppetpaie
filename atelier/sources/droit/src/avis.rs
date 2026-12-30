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
    /// Le meme, ce que dit `detail` en tete du « i ».
    pub fn precise(mut self, Detail(detail): Detail) -> Selon {
        self.detail = detail;
        self
    }

    /// Ses mots tels qu'un « i » les montre : le detail, puis ce que dit chaque texte.
    pub fn mots(&self) -> String {
        Some(self.detail.clone()).into_iter().filter(|d| !d.is_empty()).chain(self.sources.iter().map(Source::recopie)).collect::<Vec<_>>().join("\n")
    }

    /// Les passages de ses textes, sans le detail.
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

    /// Le meme, et ceux des passages de `autre` qu'il n'a pas encore.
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

/// Un refus cite la source de la regle qu'il applique.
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

/// Une raison livree est une regle : elle ne se lit pas sans son texte.
impl socle::valeur_de_texte::Regle for Raison {}

/// Le « i » d'une case aussi : un nombre que ses textes ne disent pas refuse sa lecture (`IEcrit`).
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

/// CE QUE LE « i » D'UNE CASE DIT : comment la remplir, qui n'enonce aucune regle ; et la regle qu'elle suit, avec le texte
/// qui la dit. L'un des deux au moins. Une donnee livree l'ecrit `{comment, regle, source}` : une regle sans texte, un
/// nombre ou une grandeur que ses textes ne disent pas, un texte nomme au lieu d'etre lie, et la table ne se lit pas.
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
    /// UN TEXTE QU'UN AVIS CITE, quand nulle autre donnee ne le porte (`avis-base.json`) : ce qu'il dit, et sa source.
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
    /// LES TEXTES DES AVIS QUE NULLE AUTRE DONNEE NE PORTE (`avis-base.json`), un par champ : un avis dont la regle a deja sa
    /// `source` la prend la, et ne la recopie pas ici.
    #[derive(Debug, Clone, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct TextesDesAvis {
        pub quoi: String,
        /// Le dernier jour de versement que la DSN d'un mois déclare.
        pub versement_trop_tard: TexteDAvis,
        /// Les métiers du CDD d'usage.
        pub metiers_de_l_usage: TexteDAvis,
        pub emplois_de_l_usage_1285: TexteDAvis,
        /// Les congés d'un CDD que la caisse des congés ne couvre pas.
        pub conges_d_un_cdd: TexteDAvis,
        /// Le repos des heures supplémentaires au-delà du contingent.
        pub au_dela_du_contingent: TexteDAvis,
        /// Le maintien de salaire se verse après déduction des indemnités journalières.
        pub indemnites_deduites: TexteDAvis,
        /// Qui n'a pas le maintien de salaire de la loi.
        pub maintien_des_intermittents: TexteDAvis,
        /// Le jour où s'apprécie l'ancienneté du maintien de salaire.
        pub anciennete_du_maintien: TexteDAvis,
        /// Les clauses de la convention s'appliquent, sauf mieux au contrat.
        pub clauses_de_la_convention: TexteDAvis,
        /// Ce que compte la présence d'un stagiaire.
        pub stage_en_jours: TexteDAvis,
        /// Les heures au-delà du contrat à temps partiel.
        pub heures_a_temps_partiel: TexteDAvis,
        /// Le salaire d'un mois incomplet.
        pub mois_incomplet: TexteDAvis,
        /// Le salaire du mois incomplet d'un artiste, convention 1285.
        pub mois_incomplet_d_un_artiste_1285: TexteDAvis,
        /// Le jour férié chômé se paie dès trois mois d'ancienneté.
        pub feries_payes: TexteDAvis,
        /// Les jours fériés.
        pub jours_feries: TexteDAvis,
        /// Les congés qu'un arrêt de travail acquiert.
        pub conges_pendant_un_arret: TexteDAvis,
        /// La période où les congés se prennent, et leur report après une maladie.
        pub conges_non_pris: TexteDAvis,
        /// Des congés pris avant d'être acquis.
        pub conges_par_anticipation: TexteDAvis,
        /// Ce qu'une déduction pour frais professionnels abat dans l'année, au plus.
        pub deduction_par_annee: TexteDAvis,
        /// Une déduction pour frais professionnels ne descend pas l'assiette sous le SMIC.
        pub deduction_et_smic: TexteDAvis,
        /// L'autorisation d'activité partielle, avant.
        pub activite_partielle_autorisation: TexteDAvis,
        /// Ce que l'employeur verse au-delà de l'indemnité d'activité partielle.
        pub activite_partielle_et_complement: TexteDAvis,
        /// La cotisation maladie d'un salarié qui habite hors de France.
        pub maladie_hors_de_france: TexteDAvis,
        /// La cotisation du régime local d'Alsace-Moselle sur un revenu de remplacement.
        pub regime_local_et_remplacement: TexteDAvis,
        /// Les cotisations du salarié se retirent de sa paie.
        pub cotisation_precomptee: TexteDAvis,
        /// Deux contrats d'un même salarié se déclarent sous deux numéros.
        pub un_contrat_un_numero: TexteDAvis,
        /// Le code qui déclare un métier du spectacle.
        pub code_emploi_du_spectacle: TexteDAvis,
        /// Ce que la DSN déclare d'un cadre ou d'un non-cadre.
        pub cadre_ou_non_cadre: TexteDAvis,
        /// Quand une rupture se notifie.
        pub rupture_notifiee_pendant_le_contrat: TexteDAvis,
        /// Les techniciens que l'annexe 8 du chômage range.
        pub liste_de_l_annexe_8: TexteDAvis,
        /// Le chômage d'un technicien se compte en heures.
        pub heures_d_un_technicien: TexteDAvis,
        /// Ce que touche au moins un salarié à temps plein, un mois sans tout son travail.
        pub minimum_d_un_temps_plein: TexteDAvis,
        /// Un arrêt de travail suspend le contrat.
        pub arret_de_travail: TexteDAvis,
        /// Une absence qui suspend le contrat se déclare chaque mois qu'elle traverse.
        pub suspension_du_contrat: TexteDAvis,
        /// Une absence non payée ne compte pas dans l'ancienneté exigée.
        /// Pendant un arrêt, le salarié ne travaille pas.
        pub activite_pendant_un_arret: TexteDAvis,
        /// La caisse des Congés Spectacles compte le salaire qu'un arrêt a fait perdre.
        pub salaire_perdu_aux_conges: TexteDAvis,
        /// Le SMIC est dû à tous les salariés.
        pub le_smic_vaut_pour_tous: TexteDAvis,
        /// Un CDI poursuit un CDD : ses congés non pris ne se paient pas, ils continuent.
        pub conges_d_un_cdd_suivi_d_un_cdi: TexteDAvis,
        /// Une caisse paie les congés : l'employeur n'en doit pas l'indemnité.
        pub conges_par_la_caisse: TexteDAvis,
        /// Un préavis non effectué ne finit pas le contrat plus tôt.
        pub preavis_et_fin_du_contrat: TexteDAvis,
        /// Une mise à la retraite sans ses conditions est un licenciement.
        pub mise_a_la_retraite_sans_l_age: TexteDAvis,
        /// L'indemnité d'un licenciement pour inaptitude d'origine professionnelle.
        pub indemnite_speciale_d_inaptitude: TexteDAvis,
        /// Ce que la DSN déclare d'un préavis, effectué et payé ou non.
        pub type_de_preavis: TexteDAvis,
        /// Ce que la CSG laisse d'une indemnité de rupture conventionnelle.
        pub csg_d_une_rupture_conventionnelle: TexteDAvis,
        /// Jusqu'à quand une DSN partie se remplace.
        pub annule_et_remplace: TexteDAvis,
        /// Un mois n'a qu'une DSN normale.
        pub une_dsn_par_mois: TexteDAvis,
        /// Un mois sans salarié a sa DSN.
        pub dsn_sans_salarie: TexteDAvis,
        /// Un contrat en cours que le mois ne paie pas se déclare.
        pub contrat_sans_versement: TexteDAvis,
        /// Ce qu'une clôture fige.
        pub cloture_d_un_exercice: TexteDAvis,
        /// Le taux de l'impôt quand la DGFiP n'en a pas transmis.
        pub taux_par_defaut: TexteDAvis,
        /// Un taux arrivé après la paie vaut pour les suivantes.
        pub taux_recu_apres: TexteDAvis,
        /// Le taux AT/MP de l'année d'avant sert tant que le nouveau n'est pas notifié ; il se régularise ensuite.
        pub taux_atmp_d_avant: TexteDAvis,
        /// Ce que l'employeur remet et signale à la fin d'un contrat.
        pub fin_d_un_contrat: TexteDAvis,
        /// Le contrat dit où le salarié travaille.
        pub lieu_dit_au_salarie: TexteDAvis,
        /// L'ancienneté dans l'entreprise se déclare.
        pub anciennete_dans_l_entreprise: TexteDAvis,
        /// Le délai d'un signalement.
        pub delai_d_un_signalement: TexteDAvis,
        /// Ce qu'un stagiaire reçoit à la fin.
        pub fin_d_un_stage: TexteDAvis,
        /// Qui forme un apprenti ne doit pas la taxe d'apprentissage sous six SMIC.
        pub taxe_d_apprentissage_et_apprenti: TexteDAvis,
        /// La contribution annuelle de qui n'emploie pas assez de travailleurs handicapés.
        pub emploi_des_travailleurs_handicapes: TexteDAvis,
        /// La DSN déclare la paie telle qu'elle est.
        pub dsn_a_l_image_de_la_paie: TexteDAvis,
        /// Une DSN qui en remplace une autre porte un ordre plus grand.
        pub ordre_d_une_dsn: TexteDAvis,
        /// Un ordre ne sert qu'à un signalement.
        pub ordre_d_un_signalement: TexteDAvis,
        /// Une embauche ne se déclare qu'une fois.
        pub embauche_deja_declaree: TexteDAvis,
        /// Une déclaration part en essai ou en réel.
        pub essai_d_une_declaration: TexteDAvis,
        /// Un net versé de trop se rend.
        pub somme_versee_a_tort: TexteDAvis,
        /// Un contrat rompu déclare son motif.
        pub motif_de_la_rupture: TexteDAvis,
        /// Une rupture déclare le jour où elle a été notifiée.
        pub notification_de_la_rupture: TexteDAvis,
        /// Ce que la DSN appelle le dernier jour payé.
        pub dernier_jour_paye: TexteDAvis,
        /// D'où vient le taux du prélèvement à la source.
        pub taux_du_prelevement: TexteDAvis,
        /// La retenue d'un salarié domicilié hors de France.
        pub retenue_des_non_residents: TexteDAvis,
        /// Le jour de paiement que la DSN écrit.
        pub paiement_dit_par_la_dsn: TexteDAvis,
        /// Le jour où les cotisations se versent à l'Urssaf.
        pub paiement_a_l_urssaf: TexteDAvis,
        /// Le jour où l'impôt prélevé se reverse.
        pub paiement_de_l_impot: TexteDAvis,
        /// Le jour où Audiens prélève.
        pub paiement_a_audiens: TexteDAvis,
        /// Le jour où l'Agirc-Arrco prélève.
        pub paiement_a_l_agirc: TexteDAvis,
        /// Ce qui change après la DSN d'un mois se déclare dans une DSN suivante.
        pub correction_dans_la_dsn_suivante: TexteDAvis,
        /// Un CDD s'écrit.
        pub cdd_par_ecrit: TexteDAvis,
        /// Ce que vaut une signature.
        pub signature: TexteDAvis,
        /// Le contrat d'apprentissage part à l'Opco.
        pub contrat_d_apprentissage_transmis: TexteDAvis,
        /// Ce qu'une déclaration normale ne dit pas : celle qu'elle remplacerait.
        pub declaration_remplacee: TexteDAvis,
        /// L'employeur garde un double des bulletins.
        /// Comment se compte l'effectif d'une année.
        pub effectif_annuel: TexteDAvis,
        /// La complémentaire santé d'un salarié.
        pub sante_obligatoire: TexteDAvis,
        /// Ce qui range un métier chez les intermittents.
        pub intermittent_ou_permanent: TexteDAvis,
        /// Le code Insee d'un métier que l'Insee ne nomme pas.
        pub code_insee_le_plus_proche: TexteDAvis,
        /// Deux indemnités de nourriture pour une même période de travail.
        pub un_seul_repas_exonere: TexteDAvis,
        /// Un forfait de logement par jour.
        pub un_forfait_par_jour: TexteDAvis,
        /// La limite d'une indemnité de double résidence.
        pub double_residence_au_logement: TexteDAvis,
        /// La limite d'une indemnité d'installation.
        pub installation_en_mobilite: TexteDAvis,
        /// Le repas pris au restaurant.
        pub repas_au_restaurant: TexteDAvis,
        /// Le logement à Paris et en petite couronne.
        pub nuit_a_paris: TexteDAvis,
        /// Le salarié logé gratuitement à l'étranger.
        pub loge_a_l_etranger: TexteDAvis,
        /// Le salarié nourri gratuitement à l'étranger.
        pub nourri_a_l_etranger: TexteDAvis,
        /// L'indemnité d'une journée à l'étranger.
        pub journee_a_l_etranger: TexteDAvis,
        /// Ce qui dépasse la limite d'un frais, facture à l'appui.
        pub facture_au_dela: TexteDAvis,
        /// Ce qu'est un avantage en nature.
        pub avantage_en_nature: TexteDAvis,
        /// Ce qui s'exonère d'une indemnité kilométrique.
        pub indemnite_kilometrique: TexteDAvis,
        /// L'année d'apprentissage d'une licence professionnelle.
        pub apprentissage_en_un_an: TexteDAvis,
        /// Un CDI qui commence par une professionnalisation.
        pub professionnalisation_en_cdi: TexteDAvis,
        /// Ce que dit un contrat à temps partiel.
        pub contrat_a_temps_partiel: TexteDAvis,
        /// Le salaire de référence d'un salarié absent quand son contrat finit.
        pub salaire_d_avant_une_absence: TexteDAvis,
        /// L'indemnité d'un salarié en congé parental à temps partiel.
        pub conge_parental_a_temps_partiel: TexteDAvis,
        /// Les cas où l'indemnité de fin de contrat n'est pas due.
        pub precarite_non_due: TexteDAvis,
        /// Un CDI qui commence par un apprentissage.
        pub apprentissage_en_cdi: TexteDAvis,
        /// Une demande de taux s'annule, puis se refait.
        pub amorcage_sans_remplacement: TexteDAvis,
        /// Ce qu'un remplacement ou une annulation vise.
        pub dernier_envoi_valide: TexteDAvis,
        /// Un arrêt signalé à tort se remplace, il ne s'annule pas.
        pub arret_signale_a_tort: TexteDAvis,
        /// Un temps partiel thérapeutique ne se signale pas : la DSN du mois le déclare.
        pub temps_partiel_therapeutique: TexteDAvis,
        /// Une reprise à temps partiel thérapeutique ne se signale pas.
        pub reprise_therapeutique: TexteDAvis,
        /// Le dernier jour travaillé avant un arrêt.
        pub debut_d_un_arret: TexteDAvis,
        /// La fin d'un arrêt, celle que le médecin prescrit.
        pub fin_d_un_arret: TexteDAvis,
        /// Le dernier jour travaillé précède la fin de l'arrêt.
        pub arret_apres_le_dernier_jour: TexteDAvis,
        /// Le dernier jour travaillé tombe dans le contrat que l'arrêt suspend.
        pub arret_pendant_le_contrat: TexteDAvis,
        /// La date d'un accident du travail ou de trajet, ou d'une maladie professionnelle.
        pub date_d_un_accident: TexteDAvis,
        /// Un accident du travail arrive pendant le contrat.
        pub accident_pendant_le_contrat: TexteDAvis,
        /// Ce que la compagnie accepte en touchant les indemnités à la place du salarié.
        pub subrogation: TexteDAvis,
        /// Une subrogation a un début et une fin.
        pub dates_de_la_subrogation: TexteDAvis,
        /// Le compte où l'Assurance Maladie verse les indemnités.
        pub compte_de_la_subrogation: TexteDAvis,
        /// Une reprise vient après le dernier jour travaillé.
        pub date_de_la_reprise: TexteDAvis,
        /// Seule une reprise avant la date prévue se signale.
        pub reprise_anticipee: TexteDAvis,
        /// Un fait qui se signale est déjà arrivé.
        pub fait_deja_survenu: TexteDAvis,
        /// Le dernier jour payé tombe dans le contrat.
        pub dernier_jour_paye_du_contrat: TexteDAvis,
        /// Un préavis qui n'est pas travaillé commence après le dernier jour payé.
        pub dernier_jour_avant_le_preavis: TexteDAvis,
        /// Un préavis a un début et une fin ; sans préavis, aucune des deux.
        pub dates_d_un_preavis: TexteDAvis,
        /// Un préavis finit après avoir commencé.
        pub fin_d_un_preavis: TexteDAvis,
        /// Un préavis commence pendant le contrat.
        pub preavis_pendant_le_contrat: TexteDAvis,
        /// Un préavis commence quand la rupture a été notifiée.
        pub preavis_apres_la_notification: TexteDAvis,
        /// Une fin de période d'essai a un délai de prévenance, pas de préavis.
        pub preavis_d_un_essai: TexteDAvis,
        /// Une rupture conventionnelle n'a pas de préavis : sa convention fixe la date.
        pub preavis_d_une_rupture_conventionnelle: TexteDAvis,
        /// Les ruptures dont le jour de notification se déclare.
        pub notification_obligatoire: TexteDAvis,
        /// Les motifs de rupture que chaque sorte de contrat admet.
        pub motif_selon_le_contrat: TexteDAvis,
        /// La prévoyance ne se déclare pas dans une fin de contrat.
        pub prevoyance_hors_du_signalement: TexteDAvis,
        /// Les trois rémunérations qu'une fin de contrat déclare.
        pub remunerations_du_signalement: TexteDAvis,
        /// Le complément de code des chauffeurs et des coursiers.
        pub chauffeurs_et_coursiers: TexteDAvis,
        /// Chaque versement d'un salarié a son numéro.
        pub versements_d_un_salarie: TexteDAvis,
        /// Une cotisation de prévoyance va à un contrat que la DSN déclare.
        pub contrat_de_prevoyance_declare: TexteDAvis,
        /// Un prélèvement demande le compte de la compagnie.
        pub compte_preleve: TexteDAvis,
        /// La part de l'employeur se déclare avec la cotisation de retraite.
        pub part_patronale_de_la_retraite: TexteDAvis,
        /// Un CDD n'est permis que pour certains motifs, et la DSN le déclare.
        pub motif_d_un_cdd: TexteDAvis,
        /// Un contrat à durée déterminée déclare sa fin.
        pub fin_d_un_cdd_declaree: TexteDAvis,
        /// La civilité de la personne que les organismes contactent.
        pub civilite_du_contact: TexteDAvis,
        /// Sans numéro de sécurité sociale, un numéro provisoire.
        pub personne_sans_numero: TexteDAvis,
        /// Ce qui compose un numéro provisoire.
        pub numero_provisoire: TexteDAvis,
        /// Un numéro est celui d'une seule personne.
        pub numero_d_une_seule_personne: TexteDAvis,
        /// Un numéro qui commence par 7 ou 8 ne se déclare pas.
        pub numero_d_attente: TexteDAvis,
        /// Un numéro de sécurité sociale ne se remplit pas de 9.
        pub numero_de_remplissage: TexteDAvis,
        /// Un numéro déjà déclaré se reporte d'une DSN à la suivante.
        pub numero_deja_declare: TexteDAvis,
        /// Un changement de nom ou de numéro se déclare, daté, dès la première DSN qui le porte.
        pub changement_d_identite: TexteDAvis,
        /// Un changement du contrat se déclare avec sa date.
        pub changement_du_contrat: TexteDAvis,
        /// Un changement se déclare quand il est arrivé.
        pub changement_du_mois_declare: TexteDAvis,
        /// Un changement d'établissement se déclare au jour exact.
        pub changement_d_etablissement: TexteDAvis,
        /// Comment s'écrit un nom dans la DSN.
        pub ecriture_d_un_nom: TexteDAvis,
        /// Un nom ne porte pas « Monsieur » ni « Madame ».
        pub civilite_dans_un_nom: TexteDAvis,
        /// Les associations doivent la taxe d'apprentissage.
        pub associations_redevables: TexteDAvis,
        /// Outre-mer, la taxe sur les salaires a son propre taux.
        pub taxe_sur_les_salaires_outre_mer: TexteDAvis,
        /// Les chiffres que l'Urssaf transmet chaque année.
        pub chiffres_du_handicap: TexteDAvis,
        /// Combien de travailleurs handicapés la compagnie doit employer.
        pub nombre_de_beneficiaires: TexteDAvis,
        /// Une entreprise de vingt salariés a cinq ans pour se mettre en règle.
        pub delai_de_l_obligation: TexteDAvis,
        /// L'heure où la DSN d'un mois est due.
        pub heure_de_la_dsn: TexteDAvis,
        /// Une suspension payée ne se déclare pas, à partir de la norme 2027.
        pub conge_paye_non_declare: TexteDAvis,
        /// Une échéance qui tombe un jour non ouvré est reportée.
        pub echeance_reportee: TexteDAvis,
        /// Une embauche se déclare avant qu'elle commence.
        pub dpae_avant_l_embauche: TexteDAvis,
        /// Quand une modification du contrat s'écrit.
        pub avenant_a_temps: TexteDAvis,
        /// Quel CDD doit la contribution au compte personnel de formation.
        pub contribution_d_un_cdd: TexteDAvis,
        /// Le salaire dont l'indemnité de licenciement se calcule.
        /// Le plafond se retient pour chaque paie.
        pub plafond_de_chaque_paie: TexteDAvis,
        /// Le plafond d'un contrat qui ne couvre pas le mois se réduit à ses jours.
        pub plafond_d_un_mois_commence: TexteDAvis,
        /// Ce que la DSN déclare de la nationalité.
        pub nationalite_declaree: TexteDAvis,
        /// Ce que vaut le statut d'un compte rendu de France Travail.
        pub compte_rendu_de_france_travail: TexteDAvis,
        /// Une déduction pour frais professionnels tient à une profession.
        pub deduction_d_une_profession: TexteDAvis,
        /// Qui choisit la déduction pour frais professionnels.
        pub deduction_choisie: TexteDAvis,
        /// Combien d'heures en plus échappent à l'impôt dans l'année.
        pub heures_en_plus_sans_impot: TexteDAvis,
        /// Combien du salaire d'un apprenti, ou de la gratification d'un stagiaire, échappe à l'impôt dans l'année.
        pub apprenti_sans_impot: TexteDAvis,
        /// Le plafond se régularise sur l'année.
        pub plafond_sur_l_annee: TexteDAvis,
        /// Le plafond d'un temps partiel compte ses heures complémentaires.
        pub plafond_d_un_temps_partiel: TexteDAvis,
        /// La part de l'employeur à la prévoyance échappe aux cotisations jusqu'à une limite.
        pub limite_de_la_prevoyance: TexteDAvis,
        /// Un salaire au mois se paie mois après mois.
        pub salaire_mensuel: TexteDAvis,
        /// Un bulletin dit les heures que son salaire paie.
        pub heures_d_un_bulletin: TexteDAvis,
        /// L'indemnité de fin d'un CDD se calcule sur tout ce qu'il a payé.
        pub indemnite_de_fin_de_cdd: TexteDAvis,
        /// Un contrat qui change en cours de mois se déclare par périodes.
        pub mois_en_plusieurs_periodes: TexteDAvis,
        /// Une indemnité entre dans l'assiette d'une déduction pour frais professionnels.
        pub transport_dans_l_assiette: TexteDAvis,
        /// Ce que le fichier des écritures comptables contient.
        pub fichier_des_ecritures: TexteDAvis,
        /// Le fichier que Sage 50 importe.
        pub ecritures_pour_sage_50: TexteDAvis,
        /// Le fichier qu'Oxygène importe.
        pub ecritures_pour_oxygene: TexteDAvis,
        /// Le fichier que Sage 100 importe.
        pub ecritures_pour_sage_100: TexteDAvis,
        /// Le fichier que Quadra importe.
        pub ecritures_pour_quadra: TexteDAvis,
        /// Le fichier qu'EBP importe.
        pub ecritures_pour_ebp: TexteDAvis,
        /// Le fichier que Pennylane importe.
        pub ecritures_pour_pennylane: TexteDAvis,
        /// Ce que le registre du personnel porte.
        pub registre_du_personnel: TexteDAvis,
        /// Ce qu'un bulletin de paie dit.
        pub mentions_d_un_bulletin: TexteDAvis,
        /// Combien valent les congés.
        pub indemnite_de_conges: TexteDAvis,
        /// Ce que l'employeur transmet a France Travail a la fin d'un contrat.
        pub signalement_d_une_fin: TexteDAvis,
        /// Qui estime ce qu'un compte ne sait pas encore.
        pub estimation_comptable: TexteDAvis,
        /// Les recettes sous lesquelles la TVA, et la taxe sur les salaires, ne sont pas dues.
        pub franchise_de_tva: TexteDAvis,
        /// Ce qu'une association retire de sa taxe sur les salaires.
        pub abattement_des_associations: TexteDAvis,
        /// Le prélèvement à la source que l'employeur retient.
        pub prelevement_a_la_source: TexteDAvis,
        /// La réduction des cotisations de l'employeur sur les bas salaires.
        pub reduction_generale: TexteDAvis,
        /// Un cachet compte douze heures.
        pub heures_d_un_cachet: TexteDAvis,
        /// Le jour de versement que la DSN écrit.
        pub versement_d_un_salaire: TexteDAvis,
        /// Ce que la compagnie verse à un volontaire en service civique.
        pub prestation_d_un_volontaire: TexteDAvis,
        /// Ce que la DSN paie à chaque organisme.
        pub versement_a_un_organisme: TexteDAvis,
        /// Un CDD dit quand il finit.
        pub terme_d_un_cdd: TexteDAvis,
        /// Un CDD de remplacement nomme la personne remplacée.
        pub personne_remplacee: TexteDAvis,
        /// Un CDD nomme la caisse de retraite et la prévoyance.
        pub caisses_dites_au_contrat: TexteDAvis,
        /// L'employeur dit au salarié son emploi et sa catégorie.
        pub emploi_dit_au_salarie: TexteDAvis,
        /// Un contrat de travail s'écrit en français.
        pub contrat_en_francais: TexteDAvis,
        /// Le certificat remis à la fin du contrat.
        pub certificat_de_travail: TexteDAvis,
        /// Les garanties collectives continuent après le contrat, et le certificat le dit.
        pub maintien_des_garanties: TexteDAvis,
        /// Combien de temps elles continuent : le certificat en cite les mots.
        pub duree_des_garanties: TexteDAvis,
        /// Le reçu pour solde de tout compte s'établit en double.
        pub double_du_recu: TexteDAvis,
        /// Comment le salarié revient sur le reçu.
        pub recu_denonce: TexteDAvis,
        /// Les comptes où une paie s'écrit.
        pub comptes_de_la_paie: TexteDAvis,
        /// Ce que la compagnie doit à l'Urssaf dans la DSN.
        pub cotisations_dues: TexteDAvis,
        /// Les codes des cotisations de l'Urssaf.
        pub codes_types_de_personnel: TexteDAvis,
        /// Un congé de deuil ne passe pas par la DSN pour l'Assurance Maladie.
        pub deuil_hors_dsn: TexteDAvis,
        /// La fin d'un court contrat d'usage part dans la DSN du mois.
        pub fin_dite_par_la_dsn_du_mois: TexteDAvis,
        /// Une fin de contrat se signale dans les cinq jours.
        pub fin_signalee_en_cinq_jours: TexteDAvis,
        /// Un arrêt prolongé ne se signale pas de nouveau.
        pub prolongation_d_un_arret: TexteDAvis,
        /// Ce qu'une déclaration écrit suit le format de la norme.
        pub format_d_une_rubrique: TexteDAvis,
        /// Un trop versé à l'Urssaf se déduit du versement courant.
        pub credit_de_l_urssaf: TexteDAvis,
        /// Un versement ne se déclare pas négatif.
        pub versement_jamais_negatif: TexteDAvis,
        /// Une somme de cotisations négative se déclare à zéro.
        pub credit_d_une_complementaire: TexteDAvis,
        /// Un prélèvement à la source en trop se redemande aux impôts.
        pub credit_du_prelevement: TexteDAvis,
        /// La durée d'un contrat que la DSN admet.
        pub quotite_plafonnee: TexteDAvis,
        /// Combien de temps un retour de DSN se télécharge.
        pub retours_de_la_dsn_gardes: TexteDAvis,
        /// Combien de temps un retour de DPAE se télécharge.
        pub retours_de_la_dpae_gardes: TexteDAvis,
        /// Un arrêt se signale sur un contrat, au choix de l'employeur.
        pub deux_contrats_pendant_un_arret: TexteDAvis,
        /// Une embauche avancée se déclare de nouveau.
        pub embauche_avancee: TexteDAvis,
        /// Ce que doit l'employeur qui rompt un CDD avant son terme.
        pub cdd_rompu_avant_terme: TexteDAvis,
        /// Ce que le registre dit d'un stagiaire.
        pub registre_des_stagiaires: TexteDAvis,
        /// La CASC-SVP se calcule dans la limite du plafond.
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
