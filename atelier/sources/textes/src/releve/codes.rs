//! `textes releve-codes moissonner|rapport|comparer|verifier <sources> [code] [--reconstruire]` : les articles de loi dont la paie a
//! besoin, releves chez la DILA. Un outil de l'atelier : `<sources>` est `atelier/reference/sources` du depot.
//!
//! POURQUOI. Legifrance refuse les robots (403) : un releve A LA MAIN, article par article,
//! marche une fois et se perime en silence. La base LEGI est publique en open data (`echanges.dila.gouv.fr/OPENDATA/LEGI/`),
//! exactement comme KALI pour les conventions collectives : une archive globale et une livraison par soir. Le releve
//! devient donc RE-VERIFIABLE automatiquement, comme la table des parametres du BOSS et celle des CTP de l'Urssaf.
//!
//! PLUSIEURS TEXTES, UN SEUL PASSAGE. Le code du travail dit ce qu'une indemnite de rupture VAUT ; le code de
//! la securite sociale dit ce qu'elle SUPPORTE, et le code general des impots ce qu'elle coute a celui qui la recoit. Tous
//! se lisent dans la meme archive : ce qui coute, c'est de faire defiler 1,1 Go, pas de reconnaitre un article de plus au
//! passage. Le dossier donne en argument est celui des SOURCES ; chaque texte y ecrit dans le sien (`textes::TEXTES`).
//!
//! `moissonner` TIENT UN ENTREPOT A JOUR : `legi-entrepot/` dans le dossier des sources garde TOUS les
//! articles en vigueur des textes suivis et la liste des livraisons deja appliquees (`entrepot_dila`). La premiere fois
//! (ou avec `--reconstruire`), l'archive globale defile -- 1,1 Go, un quart d'heure --, puis les livraisons depuis sa date ;
//! ensuite, seules les livraisons nouvelles se telechargent (quelques secondes pour une semaine). Citer un
//! article de plus ne demande aucun telechargement : il est deja dans l'entrepot. `rapport` ecrit le document lisible a
//! partir de ce qui a ete moissonne.
//!
//! `comparer` REPOND A LA QUESTION QUE `moissonner` POSE. « Huit articles ont change de version » ne dit pas
//! si le DROIT a change : un article dont un alinea etranger a la paie est reecrit recoit un identifiant neuf sans que rien
//! de ce qui nous concerne bouge. Il faut donc relire chaque article contre sa version d'AVANT, que `comparer` va chercher
//! dans l'archive globale. Comptez un quart d'heure : `comparer` s'arrete des qu'il les a toutes.
//!
//! LES VERSIONS DATEES D'UN ARTICLE RELEVE. Un bareme d'une annee se fonde sur la version de son annee, et `xml/<numero>.xml`
//! porte toujours la derniere (au 02/12/2026, D. 241-7 y porte deja celle de 2027). L'entrepot garde donc, pour chaque
//! article suivi (`ArticlesSuivis`), toutes les versions que LEGI porte (`ArticleLegi::versions`), et `moissonner` les
//! ecrit chacune dans `<texte>/xml-versions/<numero>-<AAAAMMJJ>.xml` (`VERSIONS`), sous le jour ou elle commence : un
//! nom qui ne bouge plus. L'archive globale les porte toutes (piege 1) : un entrepot construit avant qu'il les garde, ou
//! un article cite apres la construction, ne les a qu'apres `moissonner --reconstruire`.
//!
//! LE PIEGE PROPRE A `comparer` : on cherche par IDENTIFIANT, jamais par numero. L'archive globale porte plusieurs
//! versions du meme article ; demander « L242-1 » y rapporte un paquet de redactions dont on ne saurait laquelle etait en
//! vigueur. Ce qu'on veut n'est pas « une vieille version », c'est CELLE que le releve precedent tenait pour en vigueur --
//! celle que le releve precedent nomme sous `avant` (`avant`, plus bas).
//!
//! TROIS PIEGES, payes tous les trois (chacun est rappele la ou le code l'evite, dans `passer`) :
//!
//!   1. le dossier du dump s'appelle `code_en_vigueur`, mais il porte AUSSI les versions anterieures de chaque article.
//!      La version qui vaut est celle dont `<ETAT>` est VIGUEUR et `<DATE_FIN>` 2999-01-01 -- et `etat` existe aussi
//!      comme ATTRIBUT, sur d'autres balises, ce qui fait attraper n'importe quoi. Premiere version du moissonneur : sept
//!      articles sur cinquante-cinq gardes dans une version perimee, dont L3141-3 (les 2,5 jours de conges) et R1234-2
//!      (l'indemnite de licenciement) ;
//!   2. un article modifie recoit un NOUVEL identifiant de version. On range donc l'entrepot par NUMERO d'article, pas
//!      par identifiant ;
//!   3. un numero d'article n'appartient a aucun code par lui-meme. `L242-1` est un article du code de la securite
//!      sociale, et rien n'interdit a un autre code d'en porter un du meme nom. Ce qui tranche, c'est le LEGITEXT dans le
//!      chemin du fichier -- pas le numero.
//!
//! Les documents ecrits nomment la commande (`textes releve-codes`) ; l'entrepot est une archive compressee
//! (`entrepot_dila`) ; la date du jour se prend dans
//! `PUPPETPAIE_AUJOURDHUI` quand elle est posee (`contexte::aujourdhui`, en temps universel sinon).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::releve::entrepot_dila::{self as dila, dire, Entrepot, LecteurTar, LivraisonDila, Source};
use droit::dila::IdDila;
use crate::EnOrdre;
use socle::date::Jour;

mod difflib;
mod sonnerie;
pub mod textes;

pub use sonnerie::valeurs;
pub use textes::{Texte, TEXTES};

use socle::echec::{Echec, R};
use socle::temps::ecrit::secondes_dites;

pub const BASE: &str = "https://echanges.dila.gouv.fr/OPENDATA/LEGI/";
/// L'archive globale que le serveur sert (il n'en garde qu'une : la precedente, du 13/07/2025, rend 404 depuis), et son
/// estampille : les livraisons qui la suivent sont celles qu'on applique par-dessus.
pub const GLOBAL: &str = "Freemium_legi_global_20261108-140000.tar.gz";
pub const DEPUIS: &str = "20261108-140000";
/// Le sous-dossier des pieces justificatives.
pub const XML: &str = "xml";
/// Les versions d'avant, a cote des pieces (`comparer`).
pub const ANTERIEUR: &str = "xml-anterieur";
/// Chaque version datee d'un article releve, en vigueur ou non, a cote des pieces : `<numero>-<AAAAMMJJ>.xml`, du jour
/// ou elle commence (`fichier_de_la_version`). Le nom ne change pas quand une version neuve paraît : un bareme d'une
/// annee cite celle de son annee.
pub const VERSIONS: &str = "xml-versions";
/// L'entrepot des textes suivis, a cote des releves.
pub const ENTREPOT: &str = "legi-entrepot";

const USAGE: &str = "usage : textes releve-codes moissonner <sources> [--reconstruire]
       textes releve-codes rapport <sources> [code]
       textes releve-codes comparer <sources>
       textes releve-codes verifier <sources>
       textes releve-codes jour <sources>

Les articles de loi dont la paie a besoin, releves dans la base LEGI de la DILA (open data). <sources> est le dossier des
sources du depot (atelier/reference/sources) ; chaque texte y ecrit dans le sien. `moissonner` tient `legi-entrepot/` a
jour (seules les livraisons nouvelles se telechargent ; `--reconstruire` refait defiler l'archive globale, 1,1 Go) puis
ecrit `releve.json` et `xml/` ; `rapport` ecrit `articles-<date>.md` ; `comparer` relit chaque article change contre sa
version d'avant, dans l'archive globale ; `verifier`, chaque semaine (`.github/workflows/textes.yml`), n'ecrit rien et finit en
echec si un article releve a change depuis, avec chaque valeur, calcul ou page qui le cite ; `jour` dit le jour ou les codes sont a jour.";

/// UN ARTICLE DE LOI, tel que l'entrepot le garde (une ligne de `articles.jsonl.gz`) : sa cle (texte, numero), son
/// identifiant de version, le jour depuis lequel elle vaut (quand le XML le dit), si elle est en vigueur, et son XML ;
/// pour un article suivi (`ArticlesSuivis`), ses autres versions datees (`versions`, absent : aucune autre n'est connue).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleLegi {
    cle: Vec<String>,
    id: IdDila,
    #[serde(skip_serializing_if = "Option::is_none")]
    debut: Option<Jour>,
    en_vigueur: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    versions: Option<Vec<VersionLegi>>,
    xml: String,
}

/// UNE AUTRE VERSION DATEE D'UN ARTICLE RELEVE, que LEGI porte a cote de celle que l'entrepot tient pour la sienne : son
/// identifiant, le jour depuis lequel elle vaut et celui ou elle cesse (`<DATE_DEBUT>`, `<DATE_FIN>`, quand le XML les
/// dit), et son XML. Un bareme d'une annee passee se fonde sur la version de cette annee-la (`ecrire`, `VERSIONS`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionLegi {
    #[serde(skip_serializing_if = "Option::is_none")]
    debut: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fin: Option<Jour>,
    id: IdDila,
    xml: String,
}

/// Pose la version `v` parmi les autres versions de l'article `k`. `remplacer` : un fichier de la version elle-meme la
/// remplace (une livraison redit une version qui cesse, avec sa fin) ; la version que l'entrepot tenait pour la sienne,
/// deplacee par une neuve, ne s'y pose que si elle n'y est pas deja.
fn garder_la_version(articles: &mut EnOrdre<ArticleLegi>, k: &str, v: VersionLegi, remplacer: bool) {
    let Some((_, a)) = articles.0.iter_mut().find(|(c, _)| c == k) else { return };
    if a.id == v.id {
        // Une livraison qui l'abroge redit la version tenue, avec sa fin (`<DATE_FIN>`).
        if remplacer {
            a.xml = v.xml;
        }
        return;
    }
    let versions = a.versions.get_or_insert_with(Vec::new);
    match versions.iter_mut().find(|x| x.id == v.id) {
        Some(deja) if remplacer => *deja = v,
        Some(_) => {}
        None => versions.push(v),
    }
}

impl dila::Article for ArticleLegi {
    fn cle(&self) -> &[String] {
        &self.cle
    }
}

/// L'ETAT DE L'ENTREPOT LEGI (`etat.json`, cles triees) : les changements de version notes par les livraisons, le jour
/// de sa construction, l'archive globale lue, les livraisons appliquees, le jour de la derniere sauvegarde, et celles que
/// le serveur servait a la derniere moisson (absent : aucune moisson ne l'a encore note).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EtatLegi {
    changes: Vec<ChangeLegi>,
    construit_le: Jour,
    global: String,
    lues: Vec<LivraisonDila>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mis_a_jour_le: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    servies: Option<Vec<LivraisonDila>>,
}

impl dila::Etat for EtatLegi {
    fn lues(&self) -> &[LivraisonDila] {
        &self.lues
    }
    fn lues_mut(&mut self) -> &mut Vec<LivraisonDila> {
        &mut self.lues
    }
    fn dater(&mut self, aujourdhui: Jour) {
        self.mis_a_jour_le = Some(aujourdhui);
    }
}

/// Une livraison qui remplace la version d'un article : laquelle (`avant` -> `apres`), depuis quand, et quand (champs
/// dans l'ordre alphabetique : `etat.json` et `releve.json` les ecrivent ainsi).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeLegi {
    apres: IdDila,
    article: String,
    avant: IdDila,
    #[serde(skip_serializing_if = "Option::is_none")]
    depuis: Option<Jour>,
    livraison: LivraisonDila,
    texte: String,
}

type EntrepotLegi = Entrepot<ArticleLegi, EtatLegi>;

/// LE JOUR OU LES CODES SONT A JOUR : celui de la derniere livraison LEGI que l'entrepot du dossier des sources `sources`
/// a appliquee, comme le texte d'une convention dit la derniere livraison KALI qu'il a lue
/// (`droit::texte_de_convention::SourceDuTexte::mis_a_jour_le`). L'accueil de puppetpaie.fr le dit sous les conventions
/// (`moteur maj --conventions-accueil`). Un entrepot sans livraison lue se refuse.
pub fn mis_a_jour_le(sources: &Path) -> R<Jour> {
    let p = sources.join(ENTREPOT).join(dila::ETAT);
    let etat: EtatLegi = disque::forme::lire_fichier(&p, &format!("{} ne se lit pas.", p.display()))?;
    etat.lues.iter().map(LivraisonDila::jour).max().ok_or_else(|| refus!("{} : aucune livraison LEGI n'est appliquée.", p.display()))
}

/// LE RELEVE D'UN TEXTE (`<texte>/releve.json`) : d'ou il vient, ou en est la lecture des livraisons, ce qui a change
/// depuis l'archive globale, et ses articles voulus.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleveDUnTexte {
    source: String,
    global: String,
    texte: String,
    legitext: IdDila,
    livraisons_lues: usize,
    livraisons_totales: usize,
    /// Ce qui reste a lire quand un passage s'interrompt : le document le dira, plutot que de se donner pour complet.
    complet: bool,
    /// Les livraisons qu'on sait parues et que l'entrepot n'a pas lues, alors que le serveur ne les sert plus : elles ne
    /// se lisent plus nulle part, et le releve n'est pas complet. Absent : pas de trou.
    #[serde(skip_serializing_if = "Option::is_none")]
    trou: Option<TrouAvantLesServies>,
    derniere_livraison: Option<LivraisonDila>,
    changes_depuis_le_global: Vec<ChangeLegi>,
    releve_le: Jour,
    articles: EnOrdre<ArticleReleve>,
}

/// LE TROU AVANT LES LIVRAISONS SERVIES : le serveur ne garde que ses dernieres livraisons, et la DILA ne publie pas tous
/// les jours. Un ecart de dates entre deux livraisons lues ne dit donc rien ; un trou, c'est une livraison qu'on SAIT
/// parue -- le serveur la servait a la moisson precedente -- que l'entrepot n'a pas lue, et que le serveur ne sert plus.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrouAvantLesServies {
    manquees: Vec<LivraisonDila>,
}

impl TrouAvantLesServies {
    /// Le trou entre `servies_avant` (ce que le serveur servait a la moisson precedente, que l'entrepot a garde),
    /// `lues` (les livraisons que l'entrepot a appliquees) et `servies` (celles que le serveur sert aujourd'hui) : les
    /// livraisons d'avant, plus recentes que l'archive globale, absentes des lues et qui ne se servent plus. Aucun si
    /// l'entrepot n'a rien garde d'une moisson precedente : on ne sait alors d'aucune livraison qu'elle est parue. Une
    /// livraison encore servie et pas lue n'est pas un trou : elle reste a lire.
    fn entre(servies_avant: Option<&[LivraisonDila]>, lues: &HashSet<LivraisonDila>, servies: &[LivraisonDila]) -> Option<TrouAvantLesServies> {
        let mut manquees: Vec<LivraisonDila> = servies_avant?
            .iter()
            .filter(|l| l.texte() > DEPUIS && !lues.contains(*l) && !servies.contains(*l))
            .cloned()
            .collect();
        manquees.sort();
        manquees.dedup();
        (!manquees.is_empty()).then_some(TrouAvantLesServies { manquees })
    }

    /// Les livraisons manquees, telles que le document les nomme.
    fn dites(&self) -> String {
        self.manquees.iter().map(|l| format!("`{}`", l)).collect::<Vec<_>>().join(", ")
    }
}

/// Un article d'un releve : sa version, le jour depuis lequel elle vaut, si elle est en vigueur (son XML est a cote) ;
/// et chacune de ses versions datees, celle-ci comprise, avec son fichier dans `VERSIONS` (absent : un releve d'avant
/// qu'il les garde).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArticleReleve {
    #[serde(skip_serializing_if = "Option::is_none")]
    debut: Option<Jour>,
    en_vigueur: bool,
    id: IdDila,
    #[serde(skip_serializing_if = "Option::is_none")]
    versions: Option<Vec<VersionReleve>>,
}

/// Une version datee d'un article d'un releve : son identifiant, ses jours de debut et de fin quand le XML les dit, et
/// le nom de son fichier dans `<texte>/VERSIONS/`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionReleve {
    #[serde(skip_serializing_if = "Option::is_none")]
    debut: Option<Jour>,
    fichier: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    fin: Option<Jour>,
    id: IdDila,
}

fn texte_de(cle: &str) -> Option<&'static Texte> {
    TEXTES.iter().find(|t| t.cle == cle)
}

/// LEGITEXT -> cle du texte.
fn par_legitext() -> Vec<(&'static str, &'static str)> {
    TEXTES.iter().map(|t| (t.legitext.texte(), t.cle)).collect()
}

/// LES ARTICLES DE LOI SUIVIS, que personne ne liste : ceux que garde le releve depose de chaque texte (`releve.json`), et
/// ceux que cite une donnee ou une page du site (`veille::articles_suivis`), avec chaque endroit qui les cite. Citer un
/// article suffit a le suivre ; un article releve le reste.
pub struct ArticlesSuivis {
    /// Par texte (sa cle), chaque numero, et les versions que le depot en garde.
    articles: BTreeMap<&'static str, BTreeMap<String, BTreeSet<IdDila>>>,
    /// Chaque endroit qui cite un texte de loi, et l'article s'il le dit : un arrete cite sans son numero se suit en entier.
    citations: Vec<(ArticleDeLoi, String)>,
}

/// L'ARTICLE DE LOI QUE CITE UNE SOURCE : son texte (sa cle), et son numero ; aucun, c'est le texte entier (un arrete).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleDeLoi {
    texte: &'static str,
    numero: Option<String>,
}

impl ArticlesSuivis {
    /// Ceux que gardent les releves deposes sous `racine`.
    pub fn releves(racine: &Path) -> R<ArticlesSuivis> {
        let mut articles: BTreeMap<&'static str, BTreeMap<String, BTreeSet<IdDila>>> = BTreeMap::new();
        for t in TEXTES {
            let siens = articles.entry(t.cle).or_default();
            let p = racine.join(t.dossier).join("releve.json");
            // Un texte neuf n'a pas encore de releve : `moissonner` l'ecrit.
            if p.exists() {
                for (num, a) in lire_releve(&p)?.articles.0 {
                    siens.insert(num, a.versions.into_iter().flatten().map(|v| v.id).chain([a.id]).collect());
                }
            }
        }
        Ok(ArticlesSuivis { articles, citations: Vec::new() })
    }

    /// L'ARTICLE QUE CITE UNE SOURCE, du fichier depose `fichier` (sous `sources/`) : celui qu'elle nomme (`nomme` : la cle de
    /// son texte et son numero), celui dont son lien ouvre une `version` relevee, celui dont le fichier est le releve ; ou un
    /// texte qui n'est pas un code (un arrete, une ordonnance), en entier. Aucun : ce n'est pas un article de loi suivi.
    pub fn cite(&self, fichier: &str, nomme: Option<(&str, &str)>, version: Option<&str>) -> R<Option<ArticleDeLoi>> {
        if let Some((cle, num)) = nomme {
            let texte = texte_de(cle).ok_or_else(|| refus!("« {} », où se cite {}, n'est dans aucun relevé (`releve::codes::TEXTES`).", cle, num))?;
            return Ok(Some(ArticleDeLoi { texte: texte.cle, numero: Some(num.to_string()) }));
        }
        let celui = |texte: &'static str, dit: &dyn Fn(&str, &BTreeSet<IdDila>) -> bool| {
            self.articles.get(texte).and_then(|n| n.iter().find(|(num, ids)| dit(num, ids))).map(|(num, _)| ArticleDeLoi { texte, numero: Some(num.clone()) })
        };
        if let Some(a) = version.and_then(|v| TEXTES.iter().find_map(|t| celui(t.cle, &|_, ids| ids.iter().any(|id| id.texte() == v)))) {
            return Ok(Some(a));
        }
        Ok(TEXTES.iter().find_map(|t| {
            let sous = fichier.strip_prefix(t.dossier).and_then(|r| r.strip_prefix('/'))?;
            let nom = |dossier: &str| sous.strip_prefix(dossier).and_then(|f| f.strip_suffix(".xml"));
            match nom("xml-versions/").and_then(|n| n.rsplit_once('-')).map(|(n, _)| n).or(nom("xml/")) {
                Some(n) => celui(t.cle, &|num, _| self::fichier(num) == n),
                None => t.legitext.texte().starts_with("JORFTEXT").then_some(ArticleDeLoi { texte: t.cle, numero: None }),
            }
        }))
    }

    /// `article` se cite `ou` : il se suit.
    pub fn citer(&mut self, article: ArticleDeLoi, ou: String) {
        if let Some(num) = &article.numero {
            self.articles.entry(article.texte).or_default().entry(num.clone()).or_default();
        }
        self.citations.push((article, ou));
    }

    fn contient(&self, texte: &str, num: &str) -> bool {
        self.articles.get(texte).is_some_and(|n| n.contains_key(num)) || self.entiers().contains(texte)
    }

    /// Chacun, avec son texte.
    fn chacun(&self) -> impl Iterator<Item = (&'static str, &String)> {
        self.articles.iter().flat_map(|(cle, n)| n.keys().map(move |num| (*cle, num)))
    }

    /// Les textes cites en entier, sans le numero de leur article.
    fn entiers(&self) -> BTreeSet<&'static str> {
        self.citations.iter().filter(|(a, _)| a.numero.is_none()).map(|(a, _)| a.texte).collect()
    }

    /// Les endroits qui citent cet article, et ceux qui citent son texte entier, dits tels.
    fn cite_par(&self, texte: &str, num: &str) -> BTreeSet<String> {
        let dit = |(a, ou): &(ArticleDeLoi, String)| match &a.numero {
            _ if a.texte != texte => None,
            Some(n) => (n == num).then(|| ou.clone()),
            None => Some(format!("{} (cite le texte entier)", ou)),
        };
        self.citations.iter().filter_map(dit).collect()
    }
}

fn motif(m: &'static OnceLock<Regex>, s: &str) -> &'static Regex {
    m.get_or_init(|| Regex::new(s).expect("motif"))
}

fn re_num() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    motif(&M, r"<NUM>([^<]*)</NUM>")
}
fn re_etat() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    motif(&M, r"<ETAT>([^<]*)</ETAT>")
}
fn re_debut() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    motif(&M, r"<DATE_DEBUT>([^<]*)</DATE_DEBUT>")
}
fn re_fin() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    motif(&M, r"<DATE_FIN>([^<]*)</DATE_FIN>")
}
fn re_id() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    motif(&M, r"(LEGIARTI\d+)\.xml$")
}
fn re_texte() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    motif(&M, r"(?s)<BLOC_TEXTUEL>(.*?)</BLOC_TEXTUEL>")
}

fn groupe<'a>(m: &Regex, t: &'a str) -> Option<&'a str> {
    m.captures(t).and_then(|c| c.get(1)).map(|g| g.as_str())
}

/// Le jour qu'une balise de date (`re` : `<DATE_DEBUT>`, `<DATE_FIN>`) de l'article `xml` dit, s'il la porte ; une date
/// qui n'est pas un jour AAAA-MM-JJ refuse, en nommant l'article (`ou`).
fn jour_du_xml(xml: &str, re: &Regex, balise: &str, ou: &str) -> R<Option<Jour>> {
    match groupe(re, xml) {
        Some(d) => Ok(Some(socle::piece::Zone::lue(d, socle::piece::format::JourIso).valeur().ok_or_else(|| refus!("{} : {} « {} » n'est pas un jour AAAA-MM-JJ", ou, balise, d))?)),
        None => Ok(None),
    }
}

// ------------------------------------------------------------------ la ligne de commande

/// LA VERIFICATION DE LA SEMAINE : les articles de loi (`sonnerie`), puis les autres textes cites (`veille`) ; l'une qui
/// sonne n'arrete pas l'autre.
fn tout_verifier(racine: &Path, aujourdhui: &Jour) -> R<()> {
    let depot = racine.join("../../..");
    let lois = crate::veille::articles_suivis(&depot).and_then(|suivis| sonnerie::verifier(racine, &suivis, &dila::Reseau, aujourdhui));
    // Un serveur qui rate une fois se relit deux fois.
    let lire = |u: &socle::adresse::Url| {
        let mut essai = 1;
        loop {
            match crate::sources::telecharger(u, 60) {
                Err(_) if essai < 3 => essai += 1,
                r => return r.map(|(o, _)| o),
            }
        }
    };
    let textes = crate::sources::manifeste(&depot.join("logiciel/donnees")).and_then(|m| crate::veille::verifier(&depot, &m, aujourdhui, &lire));
    let dits: Vec<Echec> = [lois, textes]
        .into_iter()
        .filter_map(|r| match r {
            Ok(dit) => {
                dire(&dit);
                None
            }
            Err(e) => Some(e),
        })
        .collect();
    if dits.is_empty() {
        return Ok(());
    }
    Err(refus!("{}", dits.iter().map(|e| e.en_lignes().to_string()).collect::<Vec<_>>().join("\n\n")))
}

/// `textes releve-codes ...` : rend le code de sortie.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: &[String] = &socle::ligne::textes(args);
    if args.len() < 2 || args.iter().any(|a| a == "-h" || a == "--help" || a == "--aide") {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    }
    let racine = Path::new(&args[1]);
    let aujourdhui = match droit::contexte::aujourdhui() {
        Ok(j) => j,
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            return ExitCode::FAILURE;
        }
    };
    let r = match args[0].as_str() {
        "moissonner" => crate::veille::articles_suivis(&racine.join("../../..")).and_then(|suivis| moissonner(racine, &suivis, args.iter().any(|a| a == "--reconstruire"), &dila::Reseau, &aujourdhui)),
        "rapport" => rapport(racine, args.get(2).map(String::as_str), &aujourdhui),
        "comparer" => comparer(racine, &dila::Reseau, &aujourdhui),
        "verifier" => tout_verifier(racine, &aujourdhui),
        "jour" => mis_a_jour_le(racine).map(|j| println!("{}", j.iso())),
        v => {
            eprintln!("Verbe inconnu : {}\n\n{}", v, USAGE);
            return ExitCode::from(2);
        }
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            ExitCode::FAILURE
        }
    }
}

// ------------------------------------------------------------------ moissonner

/// Fait defiler une archive et garde les articles en vigueur ; rend (fichiers d'article des textes suivis, duree).
///
/// `tar` : une archive ouverte (en flux pour la globale, en memoire pour une livraison). `tous` : garder TOUS les articles
/// des textes -- c'est ce que fait l'entrepot --, et non les seuls `suivis`.
///
/// `changes` : chaque fois qu'une livraison remplace la version d'un article, on note laquelle et quand. C'est la seule
/// chose qui compte au deuxieme passage -- « aucun des articles n'a bouge » est une phrase qui doit se prouver, pas se
/// supposer.
///
/// `seuls` : ne regarder que ces textes-la (des cles de `TEXTES`) -- c'est ce que fait `completer` pour un texte ajoute
/// apres la construction de l'entrepot.
fn passer<L: Read>(
    tar: &mut LecteurTar<L>,
    articles: &mut EnOrdre<ArticleLegi>,
    journal: &mut Vec<String>,
    mut changes: Option<&mut Vec<ChangeLegi>>,
    livraison: Option<&LivraisonDila>,
    tous_les_articles: bool,
    seuls: Option<&[&str]>,
    suivis: &ArticlesSuivis,
) -> R<(usize, std::time::Duration)> {
    let textes: Vec<(&str, &str)> = par_legitext().into_iter().filter(|(_, cle)| seuls.is_none_or(|s| s.contains(cle))).collect();
    let (mut vus, t0) = (0usize, Instant::now());
    while let Some(m) = tar.suivant()? {
        if !m.fichier {
            continue;
        }
        if m.nom.ends_with(".dat") && m.nom.contains("suppression") {
            // CE QUE LA LIVRAISON RETIRE : un article dont la version gardee est dans la liste sort de l'entrepot.
            let liste = String::from_utf8_lossy(&tar.lire()?).into_owned();
            let retires: HashSet<&str> = socle::texte::lignes_du_texte(&liste)
                .into_iter()
                .map(dila::sans_blancs)
                .filter(|l| !l.is_empty())
                .map(|l| match l.rsplit_once('/') {
                    Some((_, fin)) => fin,
                    None => l,
                })
                .collect();
            // L'archive globale n'a pas d'estampille : le journal n'en nomme aucune.
            let par = match livraison {
                Some(l) => l.texte(),
                None => "",
            };
            for (_, a) in articles.0.iter().filter(|(_, a)| retires.contains(a.id.texte())) {
                journal.push(format!("retire par {} : {}", par, a.cle.join(" ")));
            }
            articles.0.retain(|(_, a)| !retires.contains(a.id.texte()));
            for (_, a) in articles.0.iter_mut() {
                if let Some(v) = a.versions.as_mut() {
                    v.retain(|x| !retires.contains(x.id.texte()));
                }
                a.versions = a.versions.take().filter(|v| !v.is_empty());
            }
            continue;
        }
        if !m.nom.contains("/article/") {
            continue;
        }
        // LE NUMERO NE SUFFIT PAS A DIRE DE QUEL CODE IL EST (piege 3) : "L242-1" existe au code de la securite sociale, et
        // rien n'interdit qu'il existe ailleurs. C'est le chemin du fichier, qui porte le LEGITEXT, qui tranche -- et il
        // tranche AVANT qu'on lise le contenu.
        let Some(texte) = textes.iter().find(|(lt, _)| m.nom.contains(lt)).map(|(_, cle)| *cle) else {
            continue;
        };
        vus += 1;
        let txt = String::from_utf8_lossy(&tar.lire()?).into_owned();
        let Some(num) = groupe(re_num(), &txt).map(|n| dila::sans_blancs(n).to_string()) else {
            continue;
        };
        if !(tous_les_articles || suivis.contient(texte, &num)) {
            continue;
        }
        // PIEGE 1 : `code_en_vigueur` porte aussi les versions anterieures. La version qui vaut a `<ETAT>` VIGUEUR et
        // `<DATE_FIN>` 2999-01-01 -- la BALISE, pas l'attribut `etat` d'autres balises.
        let en_vigueur = groupe(re_etat(), &txt) == Some("VIGUEUR") && groupe(re_fin(), &txt) == Some("2999-01-01");
        let debut = jour_du_xml(&txt, re_debut(), "DATE_DEBUT", &m.nom)?;
        let id = IdDila::lire(groupe(re_id(), &m.nom).ok_or_else(|| refus!("{} : un article dont le nom ne porte pas son identifiant LEGIARTI", m.nom))?)?;
        // UN ARTICLE RELEVE GARDE SES VERSIONS DATEES : un bareme d'une annee passee se fonde sur celle de son annee.
        let releve = suivis.contient(texte, &num);
        let fin = match releve {
            true => jour_du_xml(&txt, re_fin(), "DATE_FIN", &m.nom)?,
            false => None,
        };
        // PIEGE 2 : l'entrepot range par (texte, NUMERO) ; une version neuve remplace l'ancienne sous la meme cle.
        let k = dila::cle(&[texte, &num]);
        let ancien = articles.valeur(&k);
        if ancien.is_some_and(|a| a.en_vigueur) && !en_vigueur {
            if releve {
                garder_la_version(articles, &k, VersionLegi { debut, fin, id, xml: txt }, true);
            }
            continue;
        }
        // La version que l'entrepot tenait pour la sienne, si une autre la remplace, et les autres qu'il gardait.
        let mut versions = ancien.and_then(|a| a.versions.clone());
        let deplacee = match ancien.filter(|a| releve && a.id != id) {
            Some(a) => Some(VersionLegi { debut: a.debut, fin: jour_du_xml(&a.xml, re_fin(), "DATE_FIN", &a.cle.join(" "))?, id: a.id.clone(), xml: a.xml.clone() }),
            None => None,
        };
        if let (Some(ch), Some(a)) = (changes.as_deref_mut(), ancien) {
            if a.id != id {
                let Some(livraison) = livraison else {
                    return Err(refus!("{} : un changement de version note hors d'une livraison", m.nom));
                };
                ch.push(ChangeLegi { texte: texte.to_string(), article: num.clone(), avant: a.id.clone(), apres: id.clone(), depuis: debut, livraison: livraison.clone() });
            }
        }
        if let Some(d) = deplacee {
            let v = versions.get_or_insert_with(Vec::new);
            if !v.iter().any(|x| x.id == d.id) {
                v.push(d);
            }
        }
        if let Some(v) = versions.as_mut() {
            v.retain(|x| x.id != id);
        }
        let versions = versions.filter(|v| releve && !v.is_empty());
        articles.poser(k, ArticleLegi { cle: vec![texte.to_string(), num], id, debut, en_vigueur, versions, xml: txt });
    }
    Ok((vus, t0.elapsed()))
}

/// Les livraisons de l'index posterieures a l'archive globale. Un index qui n'en liste aucune n'est plus celui qu'on
/// lit : la page a change.
fn livraisons(source: &dyn Source) -> R<Vec<LivraisonDila>> {
    let page = dila::page(source, BASE)?;
    let toutes = dila::livraisons(&page, "LEGI")?;
    if toutes.is_empty() {
        return Err(refus!("l'index LEGI ({}) ne liste aucune livraison : la page a change ?", BASE));
    }
    Ok(toutes.into_iter().filter(|n| n.texte() > DEPUIS).collect())
}

/// L'archive globale en flux, rejouee trois fois : elle fait 1,1 Go, et une coupure de transport n'est pas une reponse.
fn passer_le_global(
    ent: &mut EntrepotLegi,
    journal: &mut Vec<String>,
    source: &dyn Source,
    seuls: Option<&[&str]>,
    suivis: &ArticlesSuivis,
) -> R<(usize, std::time::Duration)> {
    let mut essai = 1;
    loop {
        let r = source.flux(&format!("{}{}", BASE, GLOBAL)).and_then(|f| passer(&mut dila::tar_gz(f), &mut ent.articles, journal, None, None, true, seuls, suivis));
        match r {
            Ok(v) => return Ok(v),
            Err(e) => {
                dire(&format!("  archive globale, essai {} : {}", essai, e.phrase));
                if essai == 3 {
                    return Err(e);
                }
                // Ce qui a ete garde de ce passage-la ne vaut rien : on le retire avant de rejouer.
                match seuls {
                    None => ent.articles.0.clear(),
                    Some(s) => ent.articles.0.retain(|(_, a)| !s.contains(&a.cle[0].as_str())),
                }
                source.pause(10 * essai);
                essai += 1;
            }
        }
    }
}

/// Tenir l'entrepot a jour, puis en tirer les articles `suivis`. `racine` est le dossier des sources ; chaque texte y ecrit
/// dans le sien.
///
/// LA PREMIERE FOIS SEULEMENT (ou avec `reconstruire`), l'archive globale defile -- 1,1 Go, un quart d'heure -- et
/// l'entrepot garde TOUS les articles en vigueur des textes suivis, pas seulement ceux-la. Ensuite, seules les
/// livraisons pas encore appliquees se telechargent, plusieurs a la fois, et s'appliquent dans l'ordre. Citer un article
/// de plus ne coute rien : il est deja dans l'entrepot.
pub fn moissonner(racine: &Path, suivis: &ArticlesSuivis, reconstruire: bool, source: &dyn Source, aujourdhui: &Jour) -> R<()> {
    let jour = *aujourdhui;
    std::fs::create_dir_all(racine).map_err(|e| refus!("{} : {}", racine.display(), e))?;
    let dossier = racine.join(ENTREPOT);
    let mut journal: Vec<String> = Vec::new();
    let mut ent: EntrepotLegi = if dila::existe(&dossier) && !reconstruire {
        let mut ent: EntrepotLegi = Entrepot::charger(&dossier)?;
        dire(&format!("== entrepot : {} articles, {} livraisons deja appliquees ==", ent.articles.len(), ent.lues().len()));
        // UN TEXTE AJOUTE A `TEXTES` APRES LA CONSTRUCTION (l'arrete du 4 septembre 2025 sur les frais
        // professionnels) n'a aucun article dans l'entrepot : l'archive globale ne l'a pas garde. On la refait defiler pour
        // lui seul, puis les livraisons deja lues.
        let presents: HashSet<String> = ent.articles.0.iter().map(|(_, a)| a.cle[0].clone()).collect();
        let absents: Vec<&str> = TEXTES.iter().map(|t| t.cle).filter(|c| !presents.contains(*c)).collect();
        if !absents.is_empty() {
            completer(&mut ent, &absents, &mut journal, source, jour, suivis)?;
        }
        ent
    } else {
        dire("== archive globale (construction de l'entrepot) ==");
        // L'ARCHIVE GLOBALE EST LE SOCLE : sans elle il n'y a rien a comparer.
        let etat = EtatLegi { changes: Vec::new(), construit_le: jour, global: GLOBAL.to_string(), lues: Vec::new(), mis_a_jour_le: None, servies: None };
        let mut ent: EntrepotLegi = Entrepot::neuf(&dossier, etat);
        let (vus, sec) = passer_le_global(&mut ent, &mut journal, source, None, suivis)?;
        dire(&format!("  {} fichiers d'article lus en {}s ; {} articles gardes", vus, secondes_dites(sec), ent.articles.len()));
        ent.sauver(jour)?;
        ent
    };
    let toutes = livraisons(source)?;
    let lues = ent.lues();
    let neuves: Vec<LivraisonDila> = toutes.iter().filter(|n| !lues.contains(*n)).cloned().collect();
    dire(&format!("== {} livraison(s) nouvelle(s) sur {} ==", neuves.len(), toutes.len()));
    let urls: Vec<String> = neuves.iter().map(|n| format!("{}LEGI_{}.tar.gz", BASE, n)).collect();
    let mut changes: Vec<ChangeLegi> = Vec::new();
    let mut panne: Option<Echec> = None;
    dila::en_ordre(source, &urls, 8, |i, octets| {
        let nom = &neuves[i];
        let octets = match octets {
            Ok(o) => o,
            Err(e) => {
                // UNE LIVRAISON MANQUEE ARRETE LA SUITE : appliquer celle du lendemain par-dessus un trou ferait un
                // entrepot faux sans le dire. La prochaine moisson reprendra ici.
                journal.push(format!("livraison {} : {} -- arret, reprise au prochain passage", nom, e.phrase));
                return false;
            }
        };
        if let Err(e) = passer(&mut dila::archive(&octets), &mut ent.articles, &mut journal, Some(&mut changes), Some(nom), true, None, suivis) {
            panne = Some(e.reformuler(|p| format!("livraison {} : {}", nom, p)));
            return false;
        }
        ent.noter_lue(nom);
        // ON ECRIT EN CHEMIN, toutes les vingt-cinq. Un releve qui ne dit pas ou il s'est arrete est un releve qu'on croit
        // complet.
        if (i + 1) % 25 == 0 {
            ent.etat.changes.append(&mut changes);
            if let Err(e) = ent.sauver(jour) {
                panne = Some(e);
                return false;
            }
            dire(&format!("  [{}/{}] {}", i + 1, neuves.len(), nom));
        }
        true
    });
    if let Some(e) = panne {
        return Err(e);
    }
    ent.etat.changes.append(&mut changes);
    // CE QUE LE SERVEUR SERVAIT A LA MOISSON PRECEDENTE dit les livraisons qu'on sait parues ; celles d'aujourd'hui le
    // diront a la suivante.
    let trou = TrouAvantLesServies::entre(ent.etat.servies.as_deref(), &ent.lues(), &toutes);
    ent.etat.servies = Some(toutes.clone());
    ent.sauver(jour)?;
    let articles: Vec<&ArticleLegi> = ent.articles.0.iter().map(|(_, a)| a).filter(|a| suivis.contient(&a.cle[0], &a.cle[1])).collect();
    let changes_suivis: Vec<&ChangeLegi> = ent.etat.changes.iter().filter(|c| suivis.contient(&c.texte, &c.article)).collect();
    let mut lues: Vec<LivraisonDila> = ent.lues().into_iter().collect();
    lues.sort();
    // Le serveur ne garde que ses dernieres livraisons : ce qui est lu se compte parmi celles qu'il sert, et l'entrepot
    // en a applique bien d'autres avant elles.
    let servies: HashSet<&LivraisonDila> = toutes.iter().collect();
    let lues_servies = lues.iter().filter(|l| servies.contains(l)).count();
    ecrire(racine, &articles, &lues, lues_servies, toutes.len(), trou.as_ref(), &changes_suivis, jour)?;
    let gardes: HashSet<(&str, &str)> = articles.iter().map(|a| (a.cle[0].as_str(), a.cle[1].as_str())).collect();
    let manque: Vec<String> = suivis.chacun().filter(|(c, n)| !gardes.contains(&(*c, n.as_str()))).map(|(c, n)| format!("{} {}", c, n)).collect();
    let mut perimes: Vec<String> = Vec::new();
    for a in &articles {
        if sonnerie::qui_vaut(&sonnerie::versions(a)?, &jour).is_none() {
            perimes.push(a.cle.join(" "));
        }
    }
    perimes.sort();
    let mut vus_changes: Vec<String> = changes_suivis.iter().map(|c| format!("{} ({})", c.article, c.livraison)).collect::<HashSet<_>>().into_iter().collect();
    vus_changes.sort();
    dire("== fini ==");
    dire(&format!("  livraisons : {} appliquees sur {}", lues_servies, toutes.len()));
    if let Some(t) = &trou {
        dire(&format!("  trou      : {} -- parues, pas lues, plus servies : releve incomplet", t.dites()));
    }
    dire(&format!("  manquants : {}", if manque.is_empty() { "aucun".to_string() } else { manque.join(" ") }));
    // LE GARDE-FOU : un article garde dans une version perimee ferait appliquer un droit abroge sans que rien ne le signale.
    dire(&format!("  perimes   : {}", if perimes.is_empty() { "aucun".to_string() } else { perimes.join(" ") }));
    dire(&format!("  changes   : {}", if vus_changes.is_empty() { "aucun".to_string() } else { vus_changes.join(" ") }));
    for l in journal.iter().take(20) {
        dire(&format!("  ! {}", l));
    }
    Ok(())
}

/// Les textes de `absents`, lus dans l'archive globale puis dans chaque livraison deja appliquee a l'entrepot, dans
/// l'ordre : l'entrepot les tient ensuite comme s'il les avait gardes des le depart. Le cout est celui d'une construction
/// (l'archive globale en flux, puis les livraisons), mais une fois par texte ajoute.
fn completer(ent: &mut EntrepotLegi, absents: &[&str], journal: &mut Vec<String>, source: &dyn Source, jour: Jour, suivis: &ArticlesSuivis) -> R<()> {
    dire(&format!("== textes ajoutes depuis la construction : {} ==", absents.join(", ")));
    let (vus, sec) = passer_le_global(ent, journal, source, Some(absents), suivis)?;
    dire(&format!("  {} fichiers d'article de ces textes lus en {}s", vus, secondes_dites(sec)));
    // Seules les livraisons qui suivent l'archive globale : celles d'avant y sont deja.
    let mut lues: Vec<LivraisonDila> = ent.lues().into_iter().filter(|l| l.texte() > DEPUIS).collect();
    lues.sort();
    let urls: Vec<String> = lues.iter().map(|n| format!("{}LEGI_{}.tar.gz", BASE, n)).collect();
    let mut panne: Option<Echec> = None;
    dila::en_ordre(source, &urls, 8, |i, octets| {
        let r = octets.and_then(|o| passer(&mut dila::archive(&o), &mut ent.articles, journal, None, Some(&lues[i]), true, Some(absents), suivis));
        if let Err(e) = r {
            // Une livraison manquee laisserait ces textes dans une version ancienne sans le dire : on s'arrete, et on
            // n'ecrit rien.
            panne = Some(e.reformuler(|p| format!("livraison {} : {} -- les textes {} ne sont pas completes", lues[i], p, absents.join(", "))));
            return false;
        }
        true
    });
    if let Some(e) = panne {
        return Err(e);
    }
    ent.sauver(jour)?;
    dire(&format!("  {} livraisons rejouees pour ces textes", lues.len()));
    Ok(())
}

/// Un releve par texte, chacun dans son dossier.
///
/// CHAQUE DOSSIER SE LIT SEUL : son `releve.json` ne parle que de ses articles, et le nombre de livraisons lues y est
/// repete. Un texte dont le releve ne dirait ou il en est que par le dossier d'a cote serait un releve qu'on croit complet.
/// `lues_servies` : combien des `totales` livraisons que le serveur sert sont appliquees ; `lues`, toutes celles que
/// l'entrepot a appliquees, la derniere dite ; `trou`, ce que l'entrepot n'a pas lu avant la premiere servie. Le releve
/// n'est complet que s'il a lu toutes les servies, sans trou avant elles.
#[allow(clippy::too_many_arguments)]
fn ecrire(
    racine: &Path,
    articles: &[&ArticleLegi],
    lues: &[LivraisonDila],
    lues_servies: usize,
    totales: usize,
    trou: Option<&TrouAvantLesServies>,
    changes: &[&ChangeLegi],
    jour: Jour,
) -> R<()> {
    // Le plus ancien jour d'une valeur du bareme livre : une version finie avant, aucune paie ne la lit.
    let depuis = crate::releve::plus_ancien_jour_du_bareme(&jour)?;
    for texte in TEXTES {
        let dossier = racine.join(texte.dossier);
        // Le XML de chaque article dans `xml/`, le releve a cote : c'est la piece justificative qui reste a cote du compte
        // rendu.
        let px = dossier.join(XML);
        std::fs::create_dir_all(&px).map_err(|e| refus!("{} : {}", px.display(), e))?;
        let pv = dossier.join(VERSIONS);
        let mut siens = EnOrdre::new();
        for a in articles.iter().filter(|a| a.cle[0] == texte.cle) {
            let num = &a.cle[1];
            let f = px.join(format!("{}.xml", fichier(num)));
            // Celle qui vaut ce jour : l'entrepot tient pour la sienne la derniere que la base dit sans fin, qui peut etre a
            // venir, ou une version que la base a depuis bornee. Aucune ne vaut (abroge) : la sienne, dite perimee.
            let datees = sonnerie::versions(a)?;
            let vaut = sonnerie::qui_vaut(&datees, &jour);
            let (id, debut, xml) = match vaut {
                Some(v) => (v.id, v.debut, v.xml),
                None => (&a.id, a.debut, a.xml.as_str()),
            };
            std::fs::write(&f, xml).map_err(|e| refus!("{} : {}", f.display(), e))?;
            // Chaque version datee, celle-ci comprise, sous le nom du jour ou elle commence.
            let celle_ci = VersionLegi { debut: a.debut, fin: jour_du_xml(&a.xml, re_fin(), "DATE_FIN", &a.cle.join(" "))?, id: a.id.clone(), xml: a.xml.clone() };
            // Seules les versions que le bareme livre peut citer : en vigueur un jour depuis sa plus ancienne valeur (une
            // version finie avant ne se cite pas, et ne s'ecrit pas dans `VERSIONS`).
            let mut toutes: Vec<&VersionLegi> =
                std::iter::once(&celle_ci).chain(a.versions.iter().flatten().filter(|v| match v.fin {
                    // Une version sans fin dite vaut encore.
                    Some(f) => f > depuis,
                    None => true,
                })).collect();
            toutes.sort_by(|x, y| (x.debut, &x.id).cmp(&(y.debut, &y.id)));
            std::fs::create_dir_all(&pv).map_err(|e| refus!("{} : {}", pv.display(), e))?;
            let mut versions = Vec::new();
            for v in &toutes {
                let nom = fichier_de_la_version(num, v, &toutes);
                let f = pv.join(&nom);
                std::fs::write(&f, &v.xml).map_err(|e| refus!("{} : {}", f.display(), e))?;
                versions.push(VersionReleve { debut: v.debut, fichier: nom, fin: v.fin, id: v.id.clone() });
            }
            siens.poser(num.clone(), ArticleReleve { debut, en_vigueur: vaut.is_some(), id: id.clone(), versions: Some(versions) });
        }
        let releve = ReleveDUnTexte {
            source: BASE.to_string(),
            global: GLOBAL.to_string(),
            texte: texte.nom.to_string(),
            legitext: texte.legitext.clone(),
            livraisons_lues: lues_servies,
            livraisons_totales: totales,
            complet: lues_servies == totales && trou.is_none(),
            trou: trou.cloned(),
            derniere_livraison: lues.last().cloned(),
            changes_depuis_le_global: changes.iter().filter(|c| c.texte == texte.cle).map(|c| (*c).clone()).collect(),
            releve_le: jour,
            articles: siens,
        };
        let p = dossier.join("releve.json");
        std::fs::write(&p, socle::ecriture::json_indente(&releve, 1)).map_err(|e| refus!("{} : {}", p.display(), e))?;
    }
    Ok(())
}

/// Le nom de fichier d'un article. « 80 duodecies » en est un aussi.
pub fn fichier(num: &str) -> String {
    num.replace(' ', "_").replace('/', "-")
}

/// Le nom de fichier de la version `v` de l'article `num`, parmi `toutes` ses versions (`VERSIONS`) :
/// `<numero>-<AAAAMMJJ>.xml`, du jour ou elle commence. Une version qui ne dit pas ce jour, ou qui le partage avec une
/// autre version du meme article, se nomme par son identifiant : `<numero>-LEGIARTI....xml`.
fn fichier_de_la_version(num: &str, v: &VersionLegi, toutes: &[&VersionLegi]) -> String {
    let seule_ce_jour = |d: Jour| toutes.iter().filter(|x| x.debut == Some(d)).count() == 1;
    match v.debut.filter(|d| seule_ce_jour(*d)) {
        Some(d) => format!("{}-{}.xml", fichier(num), d.aaaammjj()),
        None => format!("{}-{}.xml", fichier(num), v.id),
    }
}

// ------------------------------------------------------------------ rapport

/// Le texte d'un article (son `BLOC_TEXTUEL`, s'il en a un), balises en sauts de ligne, entites decodees, lignes vides
/// retirees.
fn contenu(xml: &str) -> Option<String> {
    static BALISE: OnceLock<Regex> = OnceLock::new();
    static VIDES: OnceLock<Regex> = OnceLock::new();
    let t = groupe(re_texte(), xml)?;
    let t = motif(&BALISE, r"<[^>]+>").replace_all(t, "\n");
    let t = dila::unescape_html(&t);
    // Une ligne vide : rien que des blancs d'Unicode et des caracteres \x1c a \x1f.
    let t = motif(&VIDES, r"\n[\s\x1C-\x1F]*\n+").replace_all(&t, "\n");
    Some(dila::sans_blancs(&t).to_string())
}

/// 20250713 -> 13/07/2025. Une date se lit, elle ne se dechiffre pas.
fn jour_lisible(aaaammjj: &str) -> String {
    let c: Vec<char> = aaaammjj.chars().collect();
    if c.len() < 8 || !c[..8].iter().all(|x| x.is_ascii_digit()) {
        return aaaammjj.to_string(); // pas une date : on la rend telle quelle
    }
    let s = |a: usize, b: usize| c[a..b].iter().collect::<String>();
    format!("{}/{}/{}", s(6, 8), s(4, 6), s(0, 4))
}

/// La seule phrase qui compte au deuxieme passage.
///
/// « Aucun n'a change » n'a de valeur que dit par une machine qui a reellement passe les livraisons -- et il faut alors
/// dire combien.
fn ce_qui_a_change(meta: &ReleveDUnTexte) -> String {
    if meta.changes_depuis_le_global.is_empty() {
        return format!("**aucun de ces {} articles n'a change de version** depuis l'archive globale", meta.articles.len());
    }
    format!(
        "**{} article(s) ont change de version** : {}",
        meta.changes_depuis_le_global.len(),
        meta.changes_depuis_le_global
            .iter()
            .map(|c| format!("{} ({} -> {}, livraison du {})", c.article, c.avant, c.apres, c.livraison.jour().jj_mm_aaaa()))
            .collect::<Vec<_>>()
            .join(" ; ")
    )
}

/// Le document lisible de chaque texte : ses articles, un par entree. `quel` limite a un seul texte.
pub fn rapport(racine: &Path, quel: Option<&str>, aujourdhui: &Jour) -> R<()> {
    for texte in TEXTES {
        if quel.is_some_and(|q| texte.cle != q) {
            continue;
        }
        let dossier = racine.join(texte.dossier);
        let cible = dossier.join(format!("articles-{}.md", aujourdhui.aaaammjj()));
        rapport_d_un_texte(&dossier, &cible, texte)?;
    }
    Ok(())
}

/// Un fichier texte en UTF-8, fins de ligne universelles (`\r\n` et `\r` deviennent `\n`).
fn lire_texte(p: &Path) -> R<String> {
    let t = std::fs::read_to_string(p).map_err(|e| refus!("{} : {}", p.display(), e))?;
    Ok(if t.contains('\r') { t.replace("\r\n", "\n").replace('\r', "\n") } else { t })
}

/// Le releve d'un texte (`releve.json`), en sa forme.
fn lire_releve(p: &Path) -> R<ReleveDUnTexte> {
    socle::forme::lire_texte(&lire_texte(p)?, &format!("{} ne se lit pas.", p.display()))
}

fn rapport_d_un_texte(dossier: &Path, cible: &Path, texte: &Texte) -> R<()> {
    let meta = lire_releve(&dossier.join("releve.json"))?;
    let n_articles = meta.articles.len();
    let (lues, totales) = (meta.livraisons_lues, meta.livraisons_totales);
    let mut lignes: Vec<String> = vec![
        format!("# {} -- {}", texte.nom, texte.quoi),
        String::new(),
        "**Releve automatiquement**, et c'est l'interet : un article lu a la main sur Legifrance -- qui refuse les robots \
         (403) -- se perime en silence. Ceux-ci viennent de la base **LEGI** de la DILA, en open data, par \
         `textes releve-codes` -- la meme voie que KALI pour les conventions collectives (§29). Le releve se REFAIT, et \
         c'est tout le sujet : il dit ce qui a bouge depuis la derniere fois."
            .to_string(),
        String::new(),
        "| | |".into(),
        "|---|---|".into(),
        format!("| source | `{}` |", meta.source),
        format!("| archive globale | `{}` |", meta.global),
        format!("| code | {} (`{}`) |", texte.nom, texte.legitext),
        format!("| livraisons lues | **{} sur {}**, dans l'ordre depuis le {} |", lues, totales, jour_lisible(DEPUIS)),
        format!("| ce qu'elles disent | {} |", ce_qui_a_change(&meta)),
        format!("| releve le | {} |", meta.releve_le.iso()),
        format!("| articles | {} |", n_articles),
        String::new(),
    ];
    // CE QUI RESTE A LIRE, quand un passage s'est interrompu. Un releve qui tairait la difference se donnerait pour
    // complet, et c'est precisement ce qu'on ne veut pas d'une source.
    if let Some(trou) = &meta.trou {
        lignes.push(format!(
            "**PASSAGE INCOMPLET.** Ces livraisons sont parues, l'entrepot ne les a pas lues, et le serveur ne les sert \
             plus : {}. Ce qui suit peut donc manquer un changement qu'elles portaient.",
            trou.dites()
        ));
        lignes.push(String::new());
    }
    if lues < totales {
        let reste = totales - lues;
        let au = match &meta.derniere_livraison {
            Some(l) => format!("au {}", l.jour().jj_mm_aaaa()),
            None => "avant toute livraison".to_string(),
        };
        lignes.push(format!(
            "**PASSAGE INCOMPLET.** Il reste **{} livraisons** a passer -- les plus recentes. Ce qui suit est donc vrai {} \
             pour les {} premieres ; `textes releve-codes moissonner` le refait en entier, et c'est tout l'interet : un \
             releve a la main ne se refait pas.",
            reste, au, lues
        ));
        lignes.push(String::new());
    }
    lignes.push(
        "**ET LA VERSION EST VERIFIEE.** Le dossier du dump s'appelle `code_en_vigueur`, mais il porte AUSSI les versions \
         anterieures de chaque article : la premiere version du moissonneur en a garde sept sur cinquante-cinq dans une \
         version PERIMEE, dont L3141-3 du code du travail (les 2,5 jours de conges) et R1234-2 (l'indemnite de \
         licenciement). Chaque article ci-dessous est verifie en vigueur le jour du releve, par ses dates, et celui qui ne \
         le serait pas est signale a sa ligne."
            .into(),
    );
    lignes.push(String::new());
    lignes.push(
        "Chaque article porte l'identifiant de SA VERSION (`LEGIARTI...`) et la date depuis laquelle elle est en vigueur : \
         c'est ce qui permet de dire, au prochain relevé, si quelque chose a bouge."
            .into(),
    );
    lignes.push(String::new());
    for (num, a) in &meta.articles.0 {
        let xml = lire_texte(&dossier.join(XML).join(format!("{}.xml", fichier(num))))?;
        let etat = if a.en_vigueur { "" } else { "  **VERSION PERIMEE**" };
        match &a.debut {
            Some(d) => lignes.push(format!("### {} (`{}`, en vigueur depuis le {}){}", num, a.id, d.iso(), etat)),
            None => lignes.push(format!("### {} (`{}`){}", num, a.id, etat)),
        }
        lignes.push(String::new());
        match contenu(&xml) {
            Some(t) => lignes.push(format!("> {}", t.replace('\n', "\n> "))),
            None => lignes.push("> (l'article n'a pas de bloc textuel)".to_string()),
        }
        lignes.push(String::new());
    }
    let mut t = lignes.join("\n");
    t.push('\n');
    std::fs::write(cible, t).map_err(|e| refus!("{} : {}", cible.display(), e))?;
    dire(&format!("{} articles -> {}", n_articles, cible.display()));
    Ok(())
}

// ------------------------------------------------------------------ comparer

/// Tous les changements de version notes par le dernier `moissonner`, tous textes confondus. C'est le releve qui dit ce
/// qu'il y a a comparer : on ne redecide pas ici quels articles ont bouge.
fn changements(racine: &Path) -> R<Vec<ChangeLegi>> {
    let mut tout = Vec::new();
    for texte in TEXTES {
        let p = racine.join(texte.dossier).join("releve.json");
        if !p.exists() {
            continue;
        }
        tout.extend(lire_releve(&p)?.changes_depuis_le_global);
    }
    Ok(tout)
}

/// Va chercher dans l'archive globale les versions d'AVANT, par leur IDENTIFIANT (le piege propre a `comparer`). Rend
/// {(texte, article): xml} et ecrit chaque piece a cote des autres, dans `<texte>/xml-anterieur/`.
///
/// ON S'ARRETE DES QU'ON LES A TOUTES. L'archive porte 1,75 million d'articles et les versions cherchees ne sont qu'une
/// poignee : sortir au dernier trouve economise un cinquieme du defilement.
fn avant(racine: &Path, changements: &[ChangeLegi], source: &dyn Source) -> R<HashMap<(String, String), String>> {
    let mut vise: HashMap<String, (String, String)> = HashMap::new();
    for c in changements {
        vise.insert(c.avant.texte().to_string(), (c.texte.clone(), c.article.clone()));
    }
    let (mut trouves, mut vus, t0) = (HashMap::new(), 0usize, Instant::now());
    let mut tar = dila::tar_gz(source.flux(&format!("{}{}", BASE, GLOBAL))?);
    while let Some(m) = tar.suivant()? {
        if !m.fichier || !m.nom.contains("/article/") {
            continue;
        }
        vus += 1;
        let Some(id) = groupe(re_id(), &m.nom).map(String::from) else {
            continue;
        };
        let Some((cle, num)) = vise.get(&id).cloned() else {
            continue;
        };
        let xml = String::from_utf8_lossy(&tar.lire()?).into_owned();
        let dossier = racine.join(texte_de(&cle).map(|t| t.dossier).ok_or_else(|| refus!("texte inconnu : {}", cle))?).join(ANTERIEUR);
        std::fs::create_dir_all(&dossier).map_err(|e| refus!("{} : {}", dossier.display(), e))?;
        let f = dossier.join(format!("{}.xml", fichier(&num)));
        std::fs::write(&f, &xml).map_err(|e| refus!("{} : {}", f.display(), e))?;
        trouves.insert((cle, num.clone()), xml);
        dire(&format!("  {} {} ({}/{})", num, id, trouves.len(), vise.len()));
        if trouves.len() == vise.len() {
            break;
        }
    }
    dire(&format!(
        "  {} fichiers parcourus en {}s ; {}/{} versions anterieures retrouvees",
        vus,
        secondes_dites(t0.elapsed()),
        trouves.len(),
        vise.len()
    ));
    Ok(trouves)
}

/// Le texte d'un article, alinea par alinea, espaces normalises.
///
/// On compare le BLOC_TEXTUEL et lui seul : ni les visas, ni les liens, ni les notes. Un changement qui n'y figurerait pas
/// ECHAPPE a cette lecture, et le document le dit plutot que de le taire.
fn alineas(xml: &str) -> Vec<String> {
    static ESPACES: OnceLock<Regex> = OnceLock::new();
    contenu(xml)
        .iter()
        .flat_map(|t| t.split('\n'))
        .filter(|l| !dila::sans_blancs(l).is_empty())
        .map(|l| dila::sans_blancs(&motif(&ESPACES, r"[\s\x1C-\x1F]+").replace_all(l, " ")).to_string())
        .collect()
}

/// Relit chaque article qui a change contre sa version d'avant, et ecrit le document des differences.
pub fn comparer(racine: &Path, source: &dyn Source, aujourdhui: &Jour) -> R<()> {
    let changements = changements(racine)?;
    let cible = racine.join(format!("changements-de-version-{}.md", aujourdhui.aaaammjj()));
    if changements.is_empty() {
        // RIEN A COMPARER N'EST PAS RIEN A DIRE : le document existe quand meme, et il date le passage qui n'a rien trouve.
        let t = format!(
            "# Les changements de version : aucun\n\nLe dernier `moissonner` n'a note **aucun** changement de version depuis \
             l'archive globale `{}`. Il n'y a donc rien a relire.\n\n*Etabli le {}.*\n",
            GLOBAL,
            aujourdhui.jj_mm_aaaa()
        );
        std::fs::write(&cible, t).map_err(|e| refus!("{} : {}", cible.display(), e))?;
        dire(&format!("aucun changement -> {}", cible.display()));
        return Ok(());
    }
    dire(&format!("== {} article(s) a relire contre leur version d'avant ==", changements.len()));
    let mut essai = 1;
    let anterieures = loop {
        match avant(racine, &changements, source) {
            Ok(a) => break a,
            Err(e) => {
                dire(&format!("  archive globale, essai {} : {}", essai, e.phrase));
                if essai == 3 {
                    return Err(e);
                }
                source.pause(10 * essai);
                essai += 1;
            }
        }
    };
    ecrire_comparaison(racine, &cible, &changements, &anterieures, aujourdhui)
}

fn ecrire_comparaison(
    racine: &Path,
    cible: &Path,
    changements: &[ChangeLegi],
    anterieures: &HashMap<(String, String), String>,
    aujourdhui: &Jour,
) -> R<()> {
    let mut lignes: Vec<String> = vec![
        "# Ce qui a change DANS LE TEXTE des articles qui ont change de version".into(),
        String::new(),
        format!("*Etabli le {} par `textes releve-codes comparer`.*", aujourdhui.jj_mm_aaaa()),
        String::new(),
        "Changer de version n'est pas changer de sens : un article dont un alinea etranger a la paie est reecrit recoit un \
         identifiant neuf sans que rien de ce qui nous concerne bouge. Ce document montre, article par article, **ce qui a \
         reellement change dans le texte** -- il ne dit pas ce qu'il faut en faire, ce qui demande une lecture."
            .into(),
        String::new(),
        format!(
            "Les versions d'avant viennent de l'archive globale `{}`, cherchees **par leur identifiant** et non par leur \
             numero : on ne voulait pas une vieille version, on voulait celle que le relevé precedent tenait pour en \
             vigueur. Elles sont gardees dans `<code>/{}/`, a cote des pieces justificatives.",
            GLOBAL, ANTERIEUR
        ),
        String::new(),
        "La comparaison porte sur le `BLOC_TEXTUEL` seul -- ni visas, ni liens, ni notes. **Un changement qui n'y \
         figurerait pas echappe a cette lecture.**"
            .into(),
        String::new(),
    ];
    let mut tries: Vec<&ChangeLegi> = changements.iter().collect();
    tries.sort_by(|a, b| (&a.texte, &a.article).cmp(&(&b.texte, &b.article)));
    for c in tries {
        let (cle, article) = (c.texte.clone(), c.article.clone());
        let texte = texte_de(&cle).ok_or_else(|| refus!("texte inconnu : {}", cle))?;
        let livraison = c.livraison.jour().jj_mm_aaaa();
        let quand = match &c.depuis {
            Some(depuis) => format!("en vigueur depuis le {}, livraison du {}", depuis.jj_mm_aaaa(), livraison),
            None => format!("livraison du {}", livraison),
        };
        lignes.extend(["---".to_string(), String::new(), format!("## {} ({})", article, texte.nom), String::new(), format!("`{}` -> `{}`, {}.", c.avant, c.apres, quand), String::new()]);
        let Some(xml_a) = anterieures.get(&(cle.clone(), article.clone())) else {
            // UNE VERSION INTROUVABLE SE DIT. La taire laisserait croire que l'article a ete relu, alors qu'il ne l'a pas ete.
            lignes.extend([
                "**Version anterieure INTROUVABLE dans l'archive globale.** Cet article n'a donc PAS ete relu contre son passe."
                    .to_string(),
                String::new(),
            ]);
            continue;
        };
        let xml_b = lire_texte(&racine.join(texte.dossier).join(XML).join(format!("{}.xml", fichier(&article))))?;
        let (a, b) = (alineas(xml_a), alineas(&xml_b));
        if a == b {
            lignes.extend([format!("**Texte identique** : {} alineas de part et d'autre. Seule la version a change.", a.len()), String::new()]);
            continue;
        }
        lignes.extend([format!("{} alineas -> {}. Ce qui differe :", a.len(), b.len()), String::new(), "```diff".into()]);
        for l in difflib::unifie(&a, &b, "avant", "apres", 1) {
            if !(l.starts_with("---") || l.starts_with("+++") || l.starts_with("@@")) {
                lignes.push(l);
            }
        }
        lignes.extend(["```".to_string(), String::new()]);
    }
    let mut t = lignes.join("\n");
    t.push('\n');
    std::fs::write(cible, t).map_err(|e| refus!("{} : {}", cible.display(), e))?;
    dire(&format!("{} article(s) -> {}", changements.len(), cible.display()));
    Ok(())
}
