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
use std::sync::{Arc, OnceLock};

/// Ce qu'une phrase ecrite dans le code compte au plus, ses valeurs non comprises.
const PHRASE_AU_PLUS: usize = 150;
/// Ce qu'elle compte au plus une fois ses valeurs mises : elle tient en deux lignes de la carte.
const DITE_AU_PLUS: usize = 260;

/// LE VERROU D'UN DETAIL, joue par le compilateur (`detail!`) : il se dit long, mais ne nomme pas de texte ; ce qu'une
/// main ecrirait la ne serait relie a rien, et ne sonnerait pas le jour ou le texte change.
#[doc(hidden)]
pub const fn verifier_le_detail(detail: &str) {
    if nomme_un_texte(detail.as_bytes()) {
        panic!("{}", NOMME);
    }
}

const NOMME: &str = "un avis ne nomme pas un texte, il le lie : `Selon`";

/// Un texte nomme a la main : « L. 1234-5 », « L1234-5 », « art. », « BOSS », « § »...
const fn nomme_un_texte(b: &[u8]) -> bool {
    article_de_code(b) || porte(b, b"art. ") || porte(b, b"article ") || porte(b, b"BOSS") || porte(b, b"BOFiP") || porte(b, b"CCH") || porte(b, b"CCN") || porte(b, b"ANI ") || porte(b, b"Cass.") || porte(b, "§".as_bytes()) || porte(b, b"ode du travail") || porte(b, b"CSS") || porte(b, b"CGI")
}

/// Un article d'un code : une lettre L, R ou D qui n'est pas dans un mot, puis « . » ou au moins trois chiffres.
const fn article_de_code(b: &[u8]) -> bool {
    let mut i = 0;
    while i + 3 < b.len() {
        let seule = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] >= 0x80);
        if seule && matches!(b[i], b'L' | b'R' | b'D') {
            let mut j = i + 1;
            while j < b.len() && matches!(b[j], b'.' | b' ') {
                j += 1;
            }
            if j + 2 < b.len() && b[j].is_ascii_digit() && b[j + 1].is_ascii_digit() && b[j + 2].is_ascii_digit() {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// LE VERROU D'UNE PHRASE, joue par le compilateur (`dit!`) : courte, et sans le nom d'un texte (« L. 1234 », « art. »,
/// « BOSS », « § »...), qui se lie (`Selon`) au lieu de se nommer.
#[doc(hidden)]
pub const fn verifier(phrase: &str) {
    if let Some(faute) = faute(phrase) {
        panic!("{}", faute);
    }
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
    if nomme_un_texte(b) {
        return Some(NOMME);
    }
    None
}

/// `mot` est-il dans `phrase` ?
const fn porte(phrase: &[u8], mot: &[u8]) -> bool {
    let mut i = 0;
    while i + mot.len() <= phrase.len() {
        let mut j = 0;
        while j < mot.len() && phrase[i + j] == mot[j] {
            j += 1;
        }
        if j == mot.len() {
            return true;
        }
        i += 1;
    }
    false
}

/// LA PHRASE D'UN AVIS, courte : ce qui se passe, ou ce que la personne a a faire. Seule `dit!` l'ecrit.
#[derive(Debug, Clone, PartialEq)]
pub struct PhraseCourte(String);

impl PhraseCourte {
    /// Ce que `dit!` a compose. Des valeurs trop longues (une liste entiere) font echouer l'essai qui les joue.
    #[doc(hidden)]
    pub fn composee(texte: String) -> PhraseCourte {
        debug_assert!(texte.chars().count() <= DITE_AU_PLUS, "avis trop long, le détail va dans le « i » : {}", texte);
        debug_assert!(!article_de_code(texte.as_bytes()), "{} : {}", NOMME, texte);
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
        debug_assert!(!article_de_code(texte.as_bytes()), "{} : {}", NOMME, texte);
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
        $crate::avis::Detail::compose(format!($detail $($valeurs)*))
    }};
}

/// UNE PHRASE D'AVIS : comme `format!`, d'un litteral que le compilateur verifie (`avis::verifier`).
#[macro_export]
macro_rules! dit {
    ($phrase:literal $($valeurs:tt)*) => {{
        const _: () = $crate::avis::verifier($phrase);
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
    /// Ses mots tels qu'un « i » les montre : le detail, puis ce que dit chaque texte.
    pub fn mots(&self) -> String {
        Some(self.detail.clone()).into_iter().filter(|d| !d.is_empty()).chain(self.sources.iter().map(Source::recopie)).collect::<Vec<_>>().join("\n")
    }

    /// Ses textes, chacun nomme et ouvert sur son passage.
    pub fn liens(&self) -> Vec<TexteALire> {
        self.sources.iter().map(TexteALire::nomme).collect()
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

impl TryFrom<RaisonEcrite> for Raison {
    type Error = String;
    fn try_from(r: RaisonEcrite) -> Result<Raison, String> {
        if let Some(faute) = faute(&r.dit) {
            return Err(format!("{} : {}", r.dit, faute));
        }
        if r.detail.as_ref().is_some_and(|d| nomme_un_texte(d.as_bytes())) {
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

    /// Ses mots, sans majuscule ni point : la phrase qui les reprend les a.
    pub fn dit(&self) -> &str {
        &self.dit
    }
}

/// CE QUE LE « i » D'UNE CASE DIT : comment la remplir, qui n'enonce aucune regle ; et la regle qu'elle suit, avec le texte
/// qui la dit. L'un des deux au moins. Une donnee livree l'ecrit `{comment, regle, source}` : une regle sans texte, un
/// texte nomme au lieu d'etre lie, ou un taux glisse dans `comment`, et la table ne se lit pas.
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
        if let Some(c) = i.comment.iter().find(|c| c.contains(['%', '€'])) {
            return Err(format!("{} : un taux ou un montant est une règle (`regle`), et sa `source` le dit", c));
        }
        let dits: Vec<String> = i.comment.into_iter().chain(i.regle.clone()).collect();
        if let Some(d) = dits.iter().find(|d| nomme_un_texte(d.as_bytes())) {
            return Err(format!("{} : {}", d, NOMME));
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
    match nomme_un_texte(aide.as_bytes()) {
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
            if !self.liens.contains(&lien) {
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

/// UN TEXTE QU'UN AVIS CITE, quand nulle autre donnee ne le porte (`avis-base.json`) : ce qu'il dit, et sa source.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TexteDAvis {
    pub quoi: String,
    pub source: Fondement,
}

impl From<&TexteDAvis> for Selon {
    fn from(t: &TexteDAvis) -> Selon {
        Selon::from(&t.source)
    }
}

/// LES TEXTES DES AVIS QUE NULLE AUTRE DONNEE NE PORTE (`avis-base.json`), un par champ : un avis dont la regle a deja sa
/// `source` la prend la, et ne la recopie pas ici.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextesDesAvis {
    pub quoi: String,
//DEBUT
    /// Le dernier jour de versement que la DSN d'un mois déclare.
    pub versement_trop_tard: TexteDAvis,
    /// Quand se règle le salaire d'un artiste de cirque en CDD.
    pub salaire_du_cirque: TexteDAvis,
    /// La période d'essai d'un CDD.
    pub essai_d_un_cdd: TexteDAvis,
    /// La période d'essai d'un CDI.
    pub essai_d_un_cdi: TexteDAvis,
    /// La période d'essai d'un artiste en CDI, convention 3090.
    pub essai_d_un_artiste_3090: TexteDAvis,
    /// Les métiers du CDD d'usage.
    pub metiers_de_l_usage: TexteDAvis,
    /// Les congés d'un CDD que la caisse des congés ne couvre pas.
    pub conges_d_un_cdd: TexteDAvis,
    /// Le repos des heures supplémentaires au-delà du contingent.
    pub au_dela_du_contingent: TexteDAvis,
    /// La part de l'employeur à la complémentaire santé, convention 1285.
    pub sante_part_de_l_employeur_1285: TexteDAvis,
    /// Qui n'a pas le maintien de salaire de la loi.
    pub maintien_des_intermittents: TexteDAvis,
    /// Le jour où s'apprécie l'ancienneté du maintien de salaire.
    pub anciennete_du_maintien: TexteDAvis,
    /// Les clauses de la convention s'appliquent, sauf mieux au contrat.
    pub clauses_de_la_convention: TexteDAvis,
    /// La durée de travail d'une journée, au plus.
    pub journee_de_dix_heures: TexteDAvis,
    /// La journée qu'un accord porte jusqu'à douze heures.
    pub journee_de_douze_heures: TexteDAvis,
    /// La durée de travail d'une semaine, au plus, et son dépassement autorisé.
    pub semaine_de_48_heures: TexteDAvis,
    /// La durée moyenne sur douze semaines, au plus, et son dépassement autorisé.
    pub douze_semaines_a_44_heures: TexteDAvis,
    /// Ce que compte la présence d'un stagiaire.
    pub stage_en_jours: TexteDAvis,
    /// Les heures au-delà du contrat à temps partiel.
    pub heures_a_temps_partiel: TexteDAvis,
    /// Le salaire d'un mois et ce qui s'en retient.
    pub salaire_du_mois: TexteDAvis,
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
    /// L'autorisation d'activité partielle, avant, et sa demande de remboursement, après.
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
    pub suspension_et_anciennete: TexteDAvis,
    /// Pendant un arrêt, le salarié ne travaille pas.
    pub activite_pendant_un_arret: TexteDAvis,
    /// Le SMIC est dû à tous les salariés.
    pub le_smic_vaut_pour_tous: TexteDAvis,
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
    /// Quand la DSN d'un mois se dépose, au plus tôt et au plus tard.
    pub depot_de_la_dsn: TexteDAvis,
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
    /// Ce que l'employeur remet et signale à la fin d'un contrat.
    pub fin_d_un_contrat: TexteDAvis,
    /// Le délai d'un signalement.
    pub delai_d_un_signalement: TexteDAvis,
    /// Ce qu'un stagiaire reçoit à la fin.
    pub fin_d_un_stage: TexteDAvis,
    /// Qui forme un apprenti ne doit pas la taxe d'apprentissage sous six SMIC.
    pub taxe_d_apprentissage_et_apprenti: TexteDAvis,
    /// La contribution annuelle de qui n'emploie pas assez de travailleurs handicapés.
    pub emploi_des_travailleurs_handicapes: TexteDAvis,
    /// La contribution des entreprises d'au moins 250 salariés qui ont peu d'alternants.
    pub contribution_supplementaire_a_l_apprentissage: TexteDAvis,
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
    /// L'employeur garde un double des bulletins.
    pub double_des_bulletins: TexteDAvis,
    /// Comment se compte l'effectif d'une année.
    pub effectif_annuel: TexteDAvis,
    /// La complémentaire santé d'un salarié.
    pub sante_obligatoire: TexteDAvis,
    /// Ce qui range un métier chez les intermittents.
    pub intermittent_ou_permanent: TexteDAvis,
    /// Deux indemnités de nourriture pour une même période de travail.
    pub un_seul_repas_exonere: TexteDAvis,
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
    /// La limite d'un grand déplacement de plus de trois mois au même endroit.
    pub trois_mois_sur_un_lieu: TexteDAvis,
    /// Ce qui s'exonère d'une indemnité kilométrique.
    pub indemnite_kilometrique: TexteDAvis,
    /// L'année d'apprentissage d'une licence professionnelle.
    pub apprentissage_en_un_an: TexteDAvis,
    /// Un CDI qui commence par une professionnalisation.
    pub professionnalisation_en_cdi: TexteDAvis,
    /// Ce que dit un contrat à temps partiel.
    pub contrat_a_temps_partiel: TexteDAvis,
    /// L'indemnité d'un salarié en congé parental à temps partiel.
    pub conge_parental_a_temps_partiel: TexteDAvis,
    /// Les cas où l'indemnité de fin de contrat n'est pas due.
    pub precarite_non_due: TexteDAvis,
    /// Un CDI qui commence par un apprentissage.
    pub apprentissage_en_cdi: TexteDAvis,
//FIN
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
