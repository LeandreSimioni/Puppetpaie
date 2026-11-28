//! LE TEXTE D'UNE CONVENTION COLLECTIVE, TEL QUE LA DILA LE LIVRE (la base KALI), que la compagnie garde dans son dossier
//! pour le lire sans Internet (`config/conventions/<IDCC>.json`). L'atelier le fabrique (`moteur-atelier
//! releve-conventions fichier`) ; la route `convention` le montre ; plus tard, puppetpaie.fr servira le meme fichier,
//! tel quel. Il porte le plan dans l'ordre du texte recu (les rubriques du conteneur, ses textes, leurs sections, leurs
//! articles), puis chaque article et son contenu en blocs : ce que le XML de la DILA contient vraiment, et rien d'autre
//! (`Bloc`). Un mois ferme n'a plus besoin de la convention : le fichier ne porte que les articles en vigueur et ceux qui
//! l'ont ete depuis `depuis` (douze mois avant sa fabrication).

use serde::{Deserialize, Serialize};
use socle::date::Jour;
use socle::fichiers::{CheminRelatif, NomDeFichier};

use crate::dila::{EtatDuTexteDila, IdDila};
use crate::fiche::Idcc;

/// Le dossier des textes des conventions, dans celui de la compagnie : un fichier par convention, nomme par son IDCC.
pub const CONVENTIONS: CheminRelatif = CheminRelatif::du_moteur("config/conventions");

/// Le fichier du texte de la convention `idcc` dans la compagnie de racine `racine`.
pub fn fichier_de(racine: &std::path::Path, idcc: &Idcc) -> socle::echec::R<std::path::PathBuf> {
    Ok(CONVENTIONS.joint(&NomDeFichier::lire(&format!("{}.json", idcc))?).dans(racine))
}

/// LE TEXTE D'UNE CONVENTION : son IDCC, son titre (celui du conteneur KALI), d'ou il vient (`source` : les archives de la
/// base KALI lues), le jour ou il a ete fabrique et celui depuis lequel il garde les articles, son plan et ses articles,
/// dans l'ordre du plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TexteDeLaConvention {
    pub idcc: Idcc,
    pub titre: String,
    pub source: String,
    pub fabrique_le: Jour,
    pub depuis: Jour,
    pub plan: Vec<RubriqueDuPlan>,
    pub articles: Vec<ArticleDeLaConvention>,
}

/// UNE RUBRIQUE DU PLAN, telle que le conteneur KALI les range (« Texte de base », « Textes Attachés », « Textes
/// Salaires ») : son titre et ses textes, dans l'ordre du conteneur.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubriqueDuPlan {
    pub titre: String,
    pub textes: Vec<TexteDuPlan>,
}

/// UN TEXTE DE LA CONVENTION (le texte de base, une annexe, un avenant, un accord : un KALITEXT), tel que sa version le
/// dit : son titre entier et son titre court, sa nature (« Avenant »), le jour de sa signature, son etat et ses dates,
/// ce qui l'etend (« Etendu par arrêté du … »), et son contenu (sections et articles, dans l'ordre de sa structure).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TexteDuPlan {
    pub id: IdDila,
    pub titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titre_court: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signe_le: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etat: Option<EtatDuTexteDila>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debut: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fin: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    pub contenu: Vec<ElementDuPlan>,
}

/// CE QUE PORTE UN TEXTE OU UNE SECTION, dans l'ordre de sa structure : une section (son titre et ce qu'elle porte), ou
/// un article (son identifiant ; ce qu'il dit est dans `TexteDeLaConvention::articles`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElementDuPlan {
    Section(SectionDuPlan),
    Article(IdDila),
}

/// Une section d'un texte (un KALISCTA) : son titre et ce qu'elle porte.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionDuPlan {
    pub id: IdDila,
    pub titre: String,
    pub contenu: Vec<ElementDuPlan>,
}

/// UN ARTICLE (un KALIARTI, une version), tel que son XML le dit : son identifiant, son numero et son titre s'il en a,
/// son etat, ses dates (aucune fin : la base n'en dit pas, elle ecrit 2999-01-01), le texte auquel il appartient, ses
/// titres de sections (`chemin`), son contenu et sa note (`nota`) en blocs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleDeLaConvention {
    pub id: IdDila,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etat: Option<EtatDuTexteDila>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debut: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fin: Option<Jour>,
    pub texte: IdDila,
    pub chemin: Vec<String>,
    pub blocs: Vec<Bloc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nota: Vec<Bloc>,
}

/// UN BLOC DU CONTENU D'UN ARTICLE, tel que le XML de la DILA le porte : un paragraphe (`<p>`), du texte hors de tout
/// paragraphe (dans une case, une division, ou entre deux blocs : ses sauts de ligne compris), un tableau (`<table>`), une
/// division (`<div>`) et les blocs qu'elle porte.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bloc {
    Paragraphe(Alinea),
    Texte(Alinea),
    Tableau(Tableau),
    Division(Division),
}

/// UN ALINEA : son alignement s'il en a un, et ses lignes (un saut de ligne, `<br/>`, en commence une), chacune ses
/// morceaux de texte. Les blancs s'y lisent comme une page les montre : une suite de blancs est un blanc, et une ligne
/// n'en a ni en tete ni en queue.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alinea {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<Alignement>,
    pub lignes: Vec<Vec<Morceau>>,
}

/// UN MORCEAU DE TEXTE ET SES STYLES (gras, italique… : ceux des elements qui l'entourent), aucun s'il est droit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Morceau {
    pub texte: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<StyleDuTexte>,
}

/// LE STYLE D'UN MORCEAU DE TEXTE, tel qu'un element du XML le pose : gras (`strong`, `b`), italique (`em`, `i`),
/// souligne (`u`), en exposant (`sup`), gris (`font color` 808080 ou 999999 : les notes de la DILA, « (1) Avenant… »),
/// petit (`font size="1"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleDuTexte {
    Gras,
    Italique,
    Souligne,
    Exposant,
    Gris,
    Petit,
}

/// L'ALIGNEMENT D'UN ALINEA, D'UNE CASE, D'UNE RANGEE OU D'UNE DIVISION (`align`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alignement {
    Gauche,
    Centre,
    Droite,
}

/// L'ALIGNEMENT VERTICAL D'UNE CASE (`valign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignementVertical {
    Haut,
    Bas,
}

/// UN TABLEAU : ses rangees d'en-tete (`<thead>`), aucune s'il n'en a pas, puis ses rangees.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tableau {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entete: Vec<Rangee>,
    pub rangees: Vec<Rangee>,
}

impl Tableau {
    /// Toutes ses rangees, celles de l'en-tete d'abord : l'ordre ou un endroit les compte (`EndroitDansLArticle`).
    pub fn toutes(&self) -> impl Iterator<Item = &Rangee> {
        self.entete.iter().chain(self.rangees.iter())
    }
}

/// UNE RANGEE D'UN TABLEAU : son alignement s'il en a un, et ses cases.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rangee {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<Alignement>,
    pub cases: Vec<Case>,
}

/// UNE CASE D'UN TABLEAU : une case d'en-tete (`<th>`) ou de donnee (`<td>`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Case {
    Entete(ContenuDeCase),
    Donnee(ContenuDeCase),
}

impl Case {
    /// Ce qu'elle porte.
    pub fn contenu(&self) -> &ContenuDeCase {
        match self {
            Case::Entete(c) | Case::Donnee(c) => c,
        }
    }
}

/// CE QUE PORTE UNE CASE : les colonnes et les rangees qu'elle couvre quand elle en couvre plusieurs (`colspan`,
/// `rowspan`, tels qu'ecrits), ses alignements, et ses blocs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContenuDeCase {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colonnes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rangees: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<Alignement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement_vertical: Option<AlignementVertical>,
    pub blocs: Vec<Bloc>,
}

/// UNE DIVISION (`<div>`) : son alignement s'il en a un, et ses blocs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Division {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<Alignement>,
    pub blocs: Vec<Bloc>,
}

impl Alinea {
    /// Son texte a plat : ses lignes jointes d'un blanc.
    pub fn a_plat(&self) -> String {
        self.lignes.iter().map(|l| l.iter().map(|m| m.texte.as_str()).collect::<String>()).collect::<Vec<_>>().join(" ")
    }
}

impl Rangee {
    /// Son texte a plat : celui de ses cases, joint d'un blanc.
    pub fn a_plat(&self) -> String {
        self.cases.iter().map(|c| a_plat(&c.contenu().blocs)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

impl Bloc {
    /// Son texte a plat : ses lignes, ses rangees ou ses blocs, joints d'un blanc.
    pub fn a_plat(&self) -> String {
        match self {
            Bloc::Paragraphe(a) | Bloc::Texte(a) => a.a_plat(),
            Bloc::Tableau(t) => t.toutes().map(Rangee::a_plat).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "),
            Bloc::Division(d) => a_plat(&d.blocs),
        }
    }
}

/// Le texte a plat de blocs, joints d'un blanc.
pub fn a_plat(blocs: &[Bloc]) -> String {
    blocs.iter().map(Bloc::a_plat).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
}
