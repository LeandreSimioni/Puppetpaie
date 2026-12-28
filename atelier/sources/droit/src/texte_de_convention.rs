//! LE TEXTE D'UNE CONVENTION COLLECTIVE, TEL QUE LA DILA LE LIVRE (la base KALI), que la compagnie garde dans son dossier
//! pour le lire sans Internet (`config/conventions/<IDCC>.json`). Le programme `textes` le fabrique
//! (`textes releve-conventions fichier`) ; le depot public le sert, tel quel, au tag de chaque version publiee
//! (`routes::convention::adresse_servie`), au logiciel qui le prend dans le dossier de la compagnie et a la page de
//! puppetpaie.fr qui le montre ; le logiciel envoie celui de la 1285 et de la 3090 avec ses donnees (`ENVOYEES`) ; la
//! route `convention` le montre. Il porte le
//! plan dans l'ordre du texte recu (les rubriques du conteneur, ses textes, leurs sections), et
//! chaque article a sa place dans le plan, son contenu en blocs : ce que le XML de la DILA contient vraiment, et rien
//! d'autre (`BlocDuTexte`). Le plan et les articles ne font qu'un : un article est la ou le plan le range, si bien qu'un
//! lien du plan vers un article absent, ou un article hors du plan, ne s'ecrivent pas. LE FICHIER PORTE TOUT LE TEXTE,
//! chaque version de chaque article, finies comprises (Leandre, 03/12/2026 : un seul fichier par convention, complet) :
//! un lien de nos donnees vers un article ne casse jamais. Ce que le plan montre, la route `convention` le choisit
//! (`routes::convention`, les articles finis depuis plus de douze mois ne s'y voient que quand on les ouvre).
//!
//! LES NOMS DE SES PIECES portent « de convention » (`TableauDeConvention`, `CaseDeConvention`…) : la fabrique de PDF
//! et les tableaux d'export ont les leurs. Un tableau d'une convention n'est pas un `socle::ecran::TableauRendu` : celui-ci
//! a des colonnes fixes et des cellules deja dites en un texte, quand le tableau recu a des cases qui couvrent plusieurs
//! colonnes ou rangees, des alignements, du texte en gras ou en exposant, et parfois un tableau dans une case.

use serde::{Deserialize, Serialize};
use socle::date::Jour;
use socle::fichiers::{CheminRelatif, NomDeFichier};

use crate::dila::{EtatDuTexteDila, IdDila, Kaliarti};
use crate::fiche::Idcc;

/// Le dossier des textes des conventions, dans celui de la compagnie : un fichier par convention, nomme par son IDCC.
pub const CONVENTIONS: CheminRelatif = CheminRelatif::du_moteur("config/conventions");

/// LE DOSSIER DES TEXTES SERVIS DANS LE DEPOT PUBLIC, relatif a sa racine : celui que GitHub sert au tag de chaque
/// version publiee (`routes::convention::adresse_servie`). L'atelier y ecrit (`textes releve-conventions
/// fichier`).
pub const DOSSIER_DU_DEPOT: &str = "conventions";

/// LES CONVENTIONS DONT LE LOGICIEL ENVOIE LE TEXTE avec ses donnees : celles dont le moteur porte les minima et les
/// clauses (`minima-conventionnels.json`, `clauses-conventionnelles-base.json`), la 1285 et la 3090. Une compagnie de
/// l'une d'elles a son texte des sa premiere ouverture, sans reseau, fictive et demo comprises
/// (`routes::convention::poser_le_texte_envoye`).
pub const ENVOYEES: [Idcc; 2] = [crate::clauses::IDCC_CCNEAC, crate::fiche::IDCC_3090];

/// LE TEXTE ENVOYE DE LA CONVENTION `idcc` dans le dossier des donnees livrees `code` (`logiciel/donnees/`) :
/// `conventions/<IDCC>.json.gz`, le fichier servi (`servi_sous`) tel quel, compresse. L'atelier l'ecrit avec lui
/// (`textes releve-conventions fichier`) : a une meme version, le texte envoye et le texte servi sont le meme.
pub fn envoye_sous(code: &std::path::Path, idcc: &Idcc) -> std::path::PathBuf {
    code.join(DOSSIER_DU_DEPOT).join(format!("{}.json.gz", idcc))
}

/// LA FORME DU FICHIER SERVI (`TexteDeLaConvention`), ecrite dans son adresse : `conventions/<FORME_SERVIE>/<IDCC>.json`.
/// Une installation lit le fichier dans la forme de sa version, en strict : une forme qui change (une cle de plus, une
/// cle retiree, un type autre) prend le numero suivant, et ses fichiers un dossier neuf ; le dossier de l'ancienne forme
/// reste tel quel, servi aux installations qui ne sont pas a jour. Le fichier que la compagnie garde d'une ancienne
/// forme ne se lit plus : l'ouverture le remplace (`routes::convention::tenir_a_jour`).
pub const FORME_SERVIE: u32 = 2;

/// LE CHEMIN DU TEXTE DE LA CONVENTION `idcc` SOUS `DOSSIER_DU_DEPOT` (`<FORME_SERVIE>/<IDCC>.json`) : celui que l'adresse
/// porte (`routes::convention::adresse_servie`) et celui ou l'atelier l'ecrit dans le dossier `conventions/`
/// (`textes releve-conventions fichier`).
pub fn servi_sous(idcc: &Idcc) -> String {
    format!("{}/{}.json", FORME_SERVIE, idcc)
}

/// LE CHEMIN DE LA PAGE DE LA CONVENTION : celui que la fenetre sert (`moteur::interface`, la page `convention.html`),
/// et que la fenetre du poste ouvre a cote du logiciel (`fenetre/src/main.rs`). Ses parametres sont les cles de la charge
/// de la route `convention` (`CLES_DE_L_ADRESSE`), que la fenetre lit comme toute charge.
pub const CHEMIN: &str = "/convention";

/// LES CLES DE L'ADRESSE DE LA PAGE : la convention, l'article a ouvrir, le passage a surligner, les mots cherches. Ce sont celles de la
/// charge de la route `convention`, que `routes::convention` tient egales a ses champs au compilateur.
pub const CLES_DE_L_ADRESSE: [&str; 4] = ["idcc", "article", "passage", "cherche"];

/// L'ADRESSE OU LA FENETRE SERT LA CONVENTION A LIRE : le chemin de sa page (`CHEMIN`), puis la convention, l'article, le
/// passage et les mots cherches, chacun sous sa cle (`CLES_DE_L_ADRESSE`). La meme dans la fenetre du poste et dans un navigateur ; un avis de
/// la paie la garde telle qu'elle se fabrique (`crate::source::TexteALire`).
pub fn adresse(idcc: &Idcc, article: Option<&Kaliarti>, passage: Option<&socle::forme::TexteDit>, cherche: Option<&socle::forme::TexteDit>) -> String {
    let [cle_idcc, cle_article, cle_passage, cle_cherche] = CLES_DE_L_ADRESSE;
    let parametre = |cle: &str, valeur: String| format!("{}={}", cle, socle::html::pourcent(&valeur, ""));
    let mut a = format!("{}?{}", CHEMIN, parametre(cle_idcc, idcc.to_string()));
    if let Some(x) = article {
        a += &format!("&{}", parametre(cle_article, x.to_string()));
    }
    if let Some(p) = passage {
        a += &format!("&{}", parametre(cle_passage, p.to_string()));
    }
    if let Some(m) = cherche {
        a += &format!("&{}", parametre(cle_cherche, m.to_string()));
    }
    a
}

/// Le fichier du texte de la convention `idcc` dans la compagnie de racine `racine`.
pub fn fichier_de(racine: &std::path::Path, idcc: &Idcc) -> socle::echec::R<std::path::PathBuf> {
    Ok(CONVENTIONS.joint(&nom_du_fichier(idcc)?).dans(racine))
}

/// Le nom du fichier du texte de la convention `idcc` dans `CONVENTIONS` : `<IDCC>.json`.
pub fn nom_du_fichier(idcc: &Idcc) -> socle::echec::R<NomDeFichier> {
    NomDeFichier::lire(&format!("{}.json", idcc))
}

/// LE TEXTE D'UNE CONVENTION : son IDCC, son titre (celui du conteneur KALI), d'ou il vient (`source` : les archives de la
/// base KALI lues, et le jour ou le texte est a jour), le jour ou il a ete fabrique, et son plan, qui porte tous ses
/// articles.
///
/// Texte d'une convention, tel que la base KALI de la DILA le livre et que la compagnie le garde :
/// `config/conventions/<IDCC>.json`, que `textes releve-conventions fichier` fabrique et que la route
/// `convention` montre) : son plan dans l'ordre du texte reçu (les rubriques du conteneur, `RubriqueDuPlan` ; leurs
/// textes, `TexteDuPlan` ; ce qu'ils portent, `ElementDuPlan` : une section, `SectionDuPlan`, ou un article), qui porte
/// chacun de ses articles, toutes leurs versions, finies comprises, à sa place (le plan de la route `convention` montre
/// ceux en vigueur, ceux finis dans les douze mois et l'article ouvert) : un lien du plan vers un article absent, un
/// article hors du plan ne s'écrivent pas ; porte-t-il un article (`porte_un_article`, le seul chemin de la question) ;
/// le texte que le logiciel envoie, pour les conventions qu'il envoie (`ENVOYEES` : la 1285 et la 3090), compressé dans
/// ses données (`envoye_sous`, `logiciel/donnees/conventions/<IDCC>.json.gz`, le texte servi de la même version, qu'un
/// test de structure tient égal), et qui se pose chez toute compagnie à chaque ouverture s'il y manque ou en diffère
/// (`routes::convention::poser_le_texte_envoye` ; un article : `ArticleDeLaConvention`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TexteDeLaConvention {
    pub idcc: Idcc,
    pub titre: String,
    pub source: SourceDuTexte,
    pub fabrique_le: Jour,
    pub plan: Vec<RubriqueDuPlan>,
}

/// D'OU VIENT LE TEXTE D'UNE CONVENTION : la base KALI de la DILA, son archive globale, puis les livraisons parues depuis,
/// jusqu'a la derniere (l'atelier les lit, `releve::texte_kali`). Le fichier l'ecrit en une phrase, sa note `source`
/// (« Base KALI de la DILA (open data) : l'archive …, puis 16 livraison(s) jusqu'à celle du 01/12/2026. »), et elle se
/// lit a la porte, en sa forme : une phrase qui ne se recrit pas a l'identique ne passe pas. Le jour de la derniere mise
/// a jour du texte en vient (`mis_a_jour_le`), et non du jour de sa fabrication (`fabrique_le`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceDuTexte {
    archive: ArchiveKali,
    livraisons: Option<LivraisonsLues>,
}

/// L'ARCHIVE GLOBALE DE LA BASE KALI lue en premier : son nom tel que la DILA le sert
/// (`Freemium_kali_global_AAAAMMJJ-HHMMSS.tar.gz`), et le jour qu'il porte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveKali {
    nom: String,
    du: Jour,
}

/// LES LIVRAISONS DE LA BASE KALI lues apres l'archive globale : combien, et le jour de la derniere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LivraisonsLues {
    pub nombre: usize,
    pub derniere: Jour,
}

const ARCHIVE_DEBUT: &str = "Freemium_kali_global_";
const ARCHIVE_FIN: &str = ".tar.gz";
const SOURCE_DEBUT: &str = "Base KALI de la DILA (open data) : l'archive ";
const SOURCE_PUIS: &str = ", puis ";
const SOURCE_LIVRAISONS: &str = " livraison(s) jusqu'à celle du ";

impl ArchiveKali {
    /// L'archive globale nommee `nom` (`Freemium_kali_global_AAAAMMJJ-HHMMSS.tar.gz`), ou la phrase qui la refuse.
    pub fn lire(nom: &str) -> socle::echec::R<ArchiveKali> {
        let refus = || socle::refus!("« {} » n'est pas le nom d'une archive globale de la base KALI ({}AAAAMMJJ-HHMMSS{}).", nom, ARCHIVE_DEBUT, ARCHIVE_FIN);
        let estampille = nom.strip_prefix(ARCHIVE_DEBUT).and_then(|r| r.strip_suffix(ARCHIVE_FIN)).ok_or_else(refus)?;
        let (jour, heure) = estampille.split_once('-').ok_or_else(refus)?;
        if heure.len() != 6 || !heure.bytes().all(|c| c.is_ascii_digit()) {
            return Err(refus());
        }
        let du = socle::piece::Zone::lue(jour, socle::piece::format::Aaaammjj).valeur().ok_or_else(refus)?;
        Ok(ArchiveKali { nom: nom.to_string(), du })
    }

    /// Le jour que porte son nom.
    pub fn du(&self) -> Jour {
        self.du
    }
}

impl SourceDuTexte {
    /// Le texte lu dans l'archive `archive`, puis dans les livraisons `livraisons` (aucune : l'archive seule).
    pub fn de_la_base(archive: ArchiveKali, livraisons: Option<LivraisonsLues>) -> SourceDuTexte {
        SourceDuTexte { archive, livraisons }
    }

    /// LE JOUR DE LA DERNIERE MISE A JOUR DU TEXTE : celui de la derniere livraison lue, sinon celui de l'archive globale.
    /// Le releve ne reecrit un texte que s'il change (`releve::texte_kali`, `deja_ecrit`) : c'est le jour ou il a change
    /// pour la derniere fois, pas celui ou on l'a verifie.
    pub fn mis_a_jour_le(&self) -> Jour {
        match self.livraisons {
            Some(l) => l.derniere,
            None => self.archive.du,
        }
    }

    /// La phrase `texte` (la note `source` du fichier), lue en sa forme, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> socle::echec::R<SourceDuTexte> {
        let refus = || socle::refus!("« {} » ne dit pas d'où vient le texte de la convention (« {}…. »).", texte, SOURCE_DEBUT);
        let reste = texte.strip_prefix(SOURCE_DEBUT).and_then(|r| r.strip_suffix('.')).ok_or_else(refus)?;
        let (nom, livraisons) = match reste.split_once(SOURCE_PUIS) {
            Some((nom, l)) => {
                let (nombre, jour) = l.split_once(SOURCE_LIVRAISONS).ok_or_else(refus)?;
                let nombre: usize = nombre.parse().map_err(|_| refus())?;
                let derniere = match socle::piece::Zone::lue(jour, socle::piece::format::JjMmAaaa).valeur() {
                    Some(Ok(j)) => j,
                    Some(Err(_)) | None => return Err(refus()),
                };
                (nom, Some(LivraisonsLues { nombre, derniere }))
            }
            None => (reste, None),
        };
        let lu = SourceDuTexte { archive: ArchiveKali::lire(nom)?, livraisons };
        if lu.to_string() != texte {
            return Err(refus());
        }
        Ok(lu)
    }
}

impl std::fmt::Display for SourceDuTexte {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.livraisons {
            Some(l) => write!(f, "{}{}{}{}{}{}.", SOURCE_DEBUT, self.archive.nom, SOURCE_PUIS, l.nombre, SOURCE_LIVRAISONS, l.derniere.jj_mm_aaaa()),
            None => write!(f, "{}{}.", SOURCE_DEBUT, self.archive.nom),
        }
    }
}

impl Serialize for SourceDuTexte {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for SourceDuTexte {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<SourceDuTexte, D::Error> {
        let texte = String::deserialize(d)?;
        SourceDuTexte::lire(&texte).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

impl TexteDeLaConvention {
    /// Ses articles, dans l'ordre du plan lu de haut en bas.
    pub fn articles(&self) -> Vec<&ArticleDeLaConvention> {
        self.plan.iter().flat_map(|r| r.textes.iter()).flat_map(TexteDuPlan::articles).collect()
    }

    /// PORTE-T-IL UN ARTICLE ? Le seul chemin de la question : un texte servi qui n'en porte aucun ne remplace rien
    /// (`routes::convention::tenir_a_jour`), le texte envoye non plus (`routes::convention::poser_le_texte_envoye`), et
    /// le depot ne le sert pas (le test `conventions_servies` de l'atelier).
    pub fn porte_un_article(&self) -> bool {
        !self.articles().is_empty()
    }

    /// L'article `id`, s'il le porte.
    pub fn article(&self, id: &Kaliarti) -> Option<&ArticleDeLaConvention> {
        self.articles().into_iter().find(|a| &a.id == id)
    }

    /// L'EN-TETE DE L'ARTICLE `id`, « En vigueur, étendu · depuis le 1er mai 2026 · Etendu par arrêté du 26 mars 2026 JORF 3
    /// avril 2026 » : le sien (`ArticleDeLaConvention::en_tete`) et l'extension du texte qui le porte. La page de la
    /// convention le montre, et une donnee le cite.
    pub fn en_tete(&self, id: &Kaliarti) -> Option<String> {
        let texte = self.texte_qui_porte(id)?;
        let article = texte.articles().into_iter().find(|a| &a.id == id)?;
        Some([Some(article.en_tete()), texte.extension.clone()].into_iter().flatten().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "))
    }

    /// Le texte de son plan (le texte de base, un avenant, un accord) qui porte l'article `id`.
    pub fn texte_qui_porte(&self, id: &Kaliarti) -> Option<&TexteDuPlan> {
        self.plan.iter().flat_map(|r| r.textes.iter()).find(|t| t.articles().into_iter().any(|a| &a.id == id))
    }
}

impl TexteDuPlan {
    /// Les articles qu'il porte, ses sections comprises, dans l'ordre de sa structure.
    pub fn articles(&self) -> Vec<&ArticleDeLaConvention> {
        fn dans<'t>(contenu: &'t [ElementDuPlan], out: &mut Vec<&'t ArticleDeLaConvention>) {
            for e in contenu {
                match e {
                    ElementDuPlan::Article(a) => out.push(a),
                    ElementDuPlan::Section(s) => dans(&s.contenu, out),
                }
            }
        }
        let mut out = Vec::new();
        dans(&self.contenu, &mut out);
        out
    }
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
/// un article.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElementDuPlan {
    Section(SectionDuPlan),
    Article(ArticleDeLaConvention),
}

/// Une section d'un texte (un KALISCTA) : son titre, si la base lui en donne un, et ce qu'elle porte. La base livre des
/// sections sans titre (`<TITRE_TA/>`, et un lien `LIEN_SECTION_TA` sans texte : la 1922, KALISCTA000018121818, qui
/// porte les annexes de salaires de l'avenant n° 10) : elle garde sa place et ses articles.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionDuPlan {
    pub id: IdDila,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titre: Option<String>,
    pub contenu: Vec<ElementDuPlan>,
}

/// UN ARTICLE (un KALIARTI, une version), tel que son XML le dit : son identifiant, son numero et son titre s'il en a,
/// son etat, ses dates (aucune fin : la base n'en dit pas, elle ecrit 2999-01-01), son contenu et sa note (`nota`) en
/// blocs. Son texte et ses sections sont ce qui le porte dans le plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleDeLaConvention {
    pub id: Kaliarti,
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
    pub blocs: Vec<BlocDuTexte>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nota: Vec<BlocDuTexte>,
}

impl ArticleDeLaConvention {
    /// Son etat et ses dates, « En vigueur, étendu · depuis le 1er octobre 2025 », que la base de la DILA donne avec son
    /// texte : le debut de son en-tete (`TexteDeLaConvention::en_tete`).
    fn en_tete(&self) -> String {
        let jour = |j: Option<Jour>, mot: &str| j.map(|j| format!("{} {}", mot, j.dit()));
        [self.etat.map(|e| e.libelle().to_string()), jour(self.debut, "depuis le"), jour(self.fin, "jusqu'au")].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

/// UN BLOC DU CONTENU D'UN ARTICLE, tel que le XML de la DILA le porte : un paragraphe (`<p>`), du texte hors de tout
/// paragraphe (dans une case, une division, ou entre deux blocs : ses sauts de ligne compris), un tableau (`<table>`), une
/// division (`<div>`) et les blocs qu'elle porte.
///
/// Bloc du contenu d'un article d'une convention : ce que le XML de la DILA porte, et rien d'autre : un paragraphe, du
/// texte hors de tout paragraphe, un tableau, une division) ; ses pièces, chacune nommée « de convention » (la fabrique
/// de PDF et les exports ont leur `Alignement`, leur `Tableau`, leur `Morceau`) : un alinéa et ses lignes
/// (`AlineaDeConvention`), un morceau de texte (`MorceauDeConvention`) et ses styles (`StyleDeConvention`), un
/// alignement (`AlignementDeConvention`, `AlignementVerticalDeConvention`), un tableau (`TableauDeConvention`), sa
/// rangée (`RangeeDeConvention`), sa case (`CaseDeConvention`, d'en-tête ou de donnée) et ce qu'elle porte
/// (`ContenuDeCaseDeConvention`), une division (`DivisionDeConvention`). **Un tableau d'une convention n'est pas un
/// `socle::ecran::TableauRendu`** : celui-ci a des colonnes fixes et des cellules déjà dites en un texte, quand le
/// tableau reçu a des cases qui couvrent plusieurs colonnes ou rangées (`colspan`, `rowspan`), ses alignements, du
/// texte en gras ou en exposant, et parfois un tableau dans une case ; le rendre en `TableauRendu` perdrait la forme
/// reçue.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlocDuTexte {
    Paragraphe(AlineaDeConvention),
    Texte(AlineaDeConvention),
    Tableau(TableauDeConvention),
    Division(DivisionDeConvention),
}

/// UN ALINEA : son alignement s'il en a un, et ses lignes (un saut de ligne, `<br/>`, en commence une), chacune ses
/// morceaux de texte. Les blancs s'y lisent comme une page les montre : une suite de blancs est un blanc, et une ligne
/// n'en a ni en tete ni en queue.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlineaDeConvention {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<AlignementDeConvention>,
    pub lignes: Vec<Vec<MorceauDeConvention>>,
}

/// UN MORCEAU DE TEXTE ET SES STYLES (gras, italique… : ceux des elements qui l'entourent), aucun s'il est droit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MorceauDeConvention {
    pub texte: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<StyleDeConvention>,
}

/// LE STYLE D'UN MORCEAU DE TEXTE, tel qu'un element du XML le pose : gras (`strong`, `b`), italique (`em`, `i`),
/// souligne (`u`), en exposant (`sup`), gris (`font color` 808080 ou 999999 : les notes de la DILA, « (1) Avenant… »),
/// petit (`font size="1"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StyleDeConvention {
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
pub enum AlignementDeConvention {
    Gauche,
    Centre,
    Droite,
}

/// L'ALIGNEMENT VERTICAL D'UNE CASE (`valign`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignementVerticalDeConvention {
    Haut,
    Bas,
}

/// UN TABLEAU : ses rangees d'en-tete (`<thead>`), aucune s'il n'en a pas, puis ses rangees.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableauDeConvention {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entete: Vec<RangeeDeConvention>,
    pub rangees: Vec<RangeeDeConvention>,
}

impl TableauDeConvention {
    /// Toutes ses rangees, celles de l'en-tete d'abord : l'ordre ou un endroit les compte (`EndroitDansLArticle`).
    pub fn toutes(&self) -> impl Iterator<Item = &RangeeDeConvention> {
        self.entete.iter().chain(self.rangees.iter())
    }
}

/// UNE RANGEE D'UN TABLEAU : son alignement s'il en a un, et ses cases.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeeDeConvention {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<AlignementDeConvention>,
    pub cases: Vec<CaseDeConvention>,
}

/// UNE CASE D'UN TABLEAU : une case d'en-tete (`<th>`) ou de donnee (`<td>`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseDeConvention {
    Entete(ContenuDeCaseDeConvention),
    Donnee(ContenuDeCaseDeConvention),
}

impl CaseDeConvention {
    /// Ce qu'elle porte.
    pub fn contenu(&self) -> &ContenuDeCaseDeConvention {
        match self {
            CaseDeConvention::Entete(c) | CaseDeConvention::Donnee(c) => c,
        }
    }
}

/// CE QUE PORTE UNE CASE : les colonnes et les rangees qu'elle couvre quand elle en couvre plusieurs (`colspan`,
/// `rowspan`, tels qu'ecrits), ses alignements, et ses blocs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContenuDeCaseDeConvention {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colonnes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rangees: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<AlignementDeConvention>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement_vertical: Option<AlignementVerticalDeConvention>,
    pub blocs: Vec<BlocDuTexte>,
}

/// UNE DIVISION (`<div>`) : son alignement s'il en a un, et ses blocs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DivisionDeConvention {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alignement: Option<AlignementDeConvention>,
    pub blocs: Vec<BlocDuTexte>,
}

impl AlineaDeConvention {
    /// Son texte a plat : ses lignes jointes d'un blanc.
    pub fn a_plat(&self) -> String {
        self.lignes.iter().map(|l| l.iter().map(|m| m.texte.as_str()).collect::<String>()).collect::<Vec<_>>().join(" ")
    }
}

impl RangeeDeConvention {
    /// Son texte a plat : celui de ses cases, joint d'un blanc.
    pub fn a_plat(&self) -> String {
        self.cases.iter().map(|c| a_plat(&c.contenu().blocs)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

impl BlocDuTexte {
    /// Son texte a plat : ses lignes, ses rangees ou ses blocs, joints d'un blanc.
    pub fn a_plat(&self) -> String {
        match self {
            BlocDuTexte::Paragraphe(a) | BlocDuTexte::Texte(a) => a.a_plat(),
            BlocDuTexte::Tableau(t) => t.toutes().map(RangeeDeConvention::a_plat).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "),
            BlocDuTexte::Division(d) => a_plat(&d.blocs),
        }
    }
}

/// Le texte a plat de blocs, joints d'un blanc.
pub fn a_plat(blocs: &[BlocDuTexte]) -> String {
    blocs.iter().map(BlocDuTexte::a_plat).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
}

// ------------------------------------------------------------------ un passage, et l'endroit qui le porte

/// UN ENDROIT DANS LE CONTENU D'UN ARTICLE : le chemin, rang par rang, du bloc, de la rangee ou de la case qu'il designe.
/// Le premier rang est celui d'un bloc de l'article ; sous une division, celui d'un de ses blocs ; sous un tableau, celui
/// d'une de ses rangees (`TableauDeConvention::toutes` : l'en-tete d'abord) ; sous une rangee, celui d'une case ; sous une
/// case, celui d'un de ses blocs (un tableau dans une case). `[2, 5]` : la sixieme rangee du tableau qui est le troisieme
/// bloc ; `[2, 5, 1]`, sa deuxieme case.
///
/// Endroit dans le contenu d'un article d'une convention : le chemin, rang par rang, d'un bloc, d'une rangée ou d'une
/// case : le passage que la route `convention` surligne, `surligner`, les mots qu'elle cherche, `surligner_les_mots`,
/// et les cases d'un nombre, `nombres`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct EndroitDansLArticle(Vec<usize>);

/// Un texte comme le passage se compare : chaque suite de blancs (l'espace insecable comprise) est un blanc, sans blanc de
/// tete ni de queue. Un passage cite d'apres l'entrepot (une case par ligne) se retrouve ainsi dans sa rangee, comme celui
/// qui separe les cases d'une barre (« 1er assistant OPV | 1 | 252,72 » : le niveau 1, puis 252,72 €).
fn compare(t: &str) -> String {
    t.split(|c: char| c.is_whitespace() || c == '|').filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Un bloc ou une rangee, la ou le passage se cherche.
#[derive(Clone, Copy)]
enum Noeud<'a> {
    Bloc(&'a BlocDuTexte),
    Rangee(&'a RangeeDeConvention),
}

impl<'a> Noeud<'a> {
    fn texte(self, comme: fn(&str) -> String) -> String {
        comme(&match self {
            Noeud::Bloc(b) => b.a_plat(),
            Noeud::Rangee(r) => r.a_plat(),
        })
    }

    /// Les suites de noeuds sous celui-ci, chacune avec le chemin de chaque noeud : les blocs d'une division, les rangees
    /// d'un tableau ; sous une rangee, chaque tableau d'une de ses cases (seul : une rangee se surligne entiere, jamais
    /// une case).
    fn dessous(self, chemin: &[usize]) -> Vec<Vec<(Vec<usize>, Noeud<'a>)>> {
        let sous = |k: usize, x: Noeud<'a>| {
            let mut c = chemin.to_vec();
            c.push(k);
            (c, x)
        };
        match self {
            Noeud::Bloc(BlocDuTexte::Paragraphe(_) | BlocDuTexte::Texte(_)) => Vec::new(),
            Noeud::Bloc(BlocDuTexte::Division(d)) => vec![d.blocs.iter().enumerate().map(|(k, b)| sous(k, Noeud::Bloc(b))).collect()],
            Noeud::Bloc(BlocDuTexte::Tableau(t)) => vec![t.toutes().enumerate().map(|(k, r)| sous(k, Noeud::Rangee(r))).collect()],
            Noeud::Rangee(r) => {
                let mut out = Vec::new();
                for (ci, c) in r.cases.iter().enumerate() {
                    for (bi, b) in c.contenu().blocs.iter().enumerate() {
                        if let BlocDuTexte::Tableau(_) = b {
                            let mut p = chemin.to_vec();
                            p.extend([ci, bi]);
                            out.push(vec![(p, Noeud::Bloc(b))]);
                        }
                    }
                }
                out
            }
        }
    }
}

/// Le plus court des endroits trouves : sa longueur, et ce qu'il couvre.
type Meilleur = Option<(usize, Vec<EndroitDansLArticle>)>;

fn retenir(meilleur: &mut Meilleur, longueur: usize, endroits: Vec<EndroitDansLArticle>) {
    let plus_court = match meilleur {
        Some((l, _)) => longueur < *l,
        None => true,
    };
    if plus_court {
        *meilleur = Some((longueur, endroits));
    }
}

/// Cherche `p` dans la suite `noeuds` : chaque noeud qui le porte, puis ce qu'il porte ; et les noeuds voisins qui ne le
/// portent qu'ensemble (un passage sur deux paragraphes).
fn chercher(noeuds: &[(Vec<usize>, Noeud)], p: &str, comme: fn(&str) -> String, meilleur: &mut Meilleur) {
    let textes: Vec<String> = noeuds.iter().map(|(_, n)| n.texte(comme)).collect();
    for (i, (chemin, n)) in noeuds.iter().enumerate() {
        if textes[i].contains(p) {
            retenir(meilleur, textes[i].len(), vec![EndroitDansLArticle(chemin.clone())]);
            for suite in n.dessous(chemin) {
                chercher(&suite, p, comme, meilleur);
            }
        }
    }
    for i in 0..noeuds.len() {
        for j in i + 1..noeuds.len() {
            let ensemble = textes[i..=j].iter().filter(|t| !t.is_empty()).cloned().collect::<Vec<_>>().join(" ");
            if ensemble.contains(p) {
                retenir(meilleur, ensemble.len(), noeuds[i..=j].iter().map(|(c, _)| EndroitDansLArticle(c.clone())).collect());
                break;
            }
        }
    }
}

/// Une case qui ne porte qu'un nombre (un montant, un taux, un compte : « 2 975,50 », « 1,5 % ») : des chiffres, leurs
/// separateurs (l'espace, la virgule, le point) et, au bout, un signe d'unite (« € », « % »).
fn un_nombre(t: &str) -> bool {
    let t = compare(t);
    let sans_unite = t.trim_end_matches(['€', '%']).trim_end();
    sans_unite.chars().any(|c| c.is_ascii_digit()) && sans_unite.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | ',' | '.'))
}

/// Ajoute a `out` les cases des tableaux de `blocs` qui ne portent qu'un nombre, sous `chemin`.
fn cases_de_nombres(blocs: &[BlocDuTexte], chemin: &[usize], out: &mut Vec<EndroitDansLArticle>) {
    for (k, b) in blocs.iter().enumerate() {
        let mut ici = chemin.to_vec();
        ici.push(k);
        match b {
            BlocDuTexte::Paragraphe(_) | BlocDuTexte::Texte(_) => {}
            BlocDuTexte::Division(d) => cases_de_nombres(&d.blocs, &ici, out),
            BlocDuTexte::Tableau(t) => {
                for (r, rangee) in t.toutes().enumerate() {
                    for (c, case) in rangee.cases.iter().enumerate() {
                        let mut la = ici.clone();
                        la.extend([r, c]);
                        if un_nombre(&a_plat(&case.contenu().blocs)) {
                            out.push(EndroitDansLArticle(la.clone()));
                        }
                        cases_de_nombres(&case.contenu().blocs, &la, out);
                    }
                }
            }
        }
    }
}

/// LES CASES DES TABLEAUX DE `blocs` QUI NE PORTENT QU'UN NOMBRE, chacune par son endroit (celui d'une rangee, puis le
/// rang de la case) : la page les aligne a droite, en chiffres de meme largeur, pour qu'une colonne de montants se lise.
pub fn nombres(blocs: &[BlocDuTexte]) -> Vec<EndroitDansLArticle> {
    let mut out = Vec::new();
    cases_de_nombres(blocs, &[], &mut out);
    out
}

/// LE PLUS PETIT ENDROIT DU CONTENU `blocs` QUI PORTE LE PASSAGE `passage` : un paragraphe, la rangee d'un tableau, ou,
/// s'il passe de l'un a l'autre, les blocs (ou les rangees) voisins qui le portent ensemble. Les blancs ne comptent pas
/// (`compare`). D'un passage coupe (« […] »), chaque morceau a son endroit ; celui que l'en-tete de l'article porte n'en a pas.
/// Aucun : le passage n'est pas dans ces blocs.
pub fn surligner(blocs: &[BlocDuTexte], passage: &str) -> Vec<EndroitDansLArticle> {
    let mut endroits: Vec<EndroitDansLArticle> = Vec::new();
    for morceau in passage.split("[…]") {
        for e in surligner_selon(blocs, morceau, compare) {
            if !endroits.contains(&e) {
                endroits.push(e);
            }
        }
    }
    endroits
}

/// LE PLUS PETIT ENDROIT DE `blocs` QUI PORTE LES MOTS CHERCHES `mots`, comme `surligner`, majuscules et minuscules
/// confondues : on cherche des mots, on ne cite pas un passage.
pub fn surligner_les_mots(blocs: &[BlocDuTexte], mots: &str) -> Vec<EndroitDansLArticle> {
    surligner_selon(blocs, mots, sans_casse)
}

/// Un texte comme des mots cherches se comparent : `compare`, en minuscules.
pub fn sans_casse(t: &str) -> String {
    compare(t).to_lowercase()
}

fn surligner_selon(blocs: &[BlocDuTexte], passage: &str, comme: fn(&str) -> String) -> Vec<EndroitDansLArticle> {
    let p = comme(passage);
    if p.is_empty() {
        return Vec::new();
    }
    let noeuds: Vec<(Vec<usize>, Noeud)> = blocs.iter().enumerate().map(|(k, b)| (vec![k], Noeud::Bloc(b))).collect();
    let mut meilleur: Meilleur = None;
    chercher(&noeuds, &p, comme, &mut meilleur);
    match meilleur {
        Some((_, endroits)) => endroits,
        None => Vec::new(),
    }
}
