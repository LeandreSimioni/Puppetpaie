//! CE QUE LES BASES DE LA DILA NOMMENT (LEGI, KALI, JORF) : l'identifiant d'un texte, d'un article ou d'une convention,
//! et l'etat d'un texte. L'atelier les lit dans les livraisons (`textes::releve`) ; le logiciel les lit dans le texte
//! d'une convention que la compagnie garde (`texte_de_convention`).

use serde::Serialize;
use socle::echec::R;

/// Les familles d'identifiants que nous suivons : un texte de LEGI (`LEGITEXT`), un article de LEGI (`LEGIARTI`), un texte,
/// un article, une section et un conteneur (une convention) de KALI (`KALITEXT`, `KALIARTI`, `KALISCTA`, `KALICONT`), un
/// texte du JORF non codifie (`JORFTEXT`).
const FAMILLES_DILA: [&str; 7] = ["LEGITEXT", "LEGIARTI", "KALITEXT", "KALIARTI", "KALISCTA", "KALICONT", "JORFTEXT"];

/// L'IDENTIFIANT D'UN TEXTE DE LA DILA (LEGI, KALI, JORF) : sa famille (`FAMILLES_DILA`) et douze chiffres
/// (« KALICONT000028157262 », « LEGITEXT000006072050 »), tel que les bases et `sources.json` l'ecrivent. Il s'ecrit et se
/// trie comme son texte ; un identifiant que l'atelier ecrit en Rust est une constante (`du_moteur`).
///
/// Identifiant de la DILA : un texte, un article, une section ou une convention des bases LEGI, KALI, JORF («
/// KALICONT000028157262 », « LEGITEXT000006072050 ») : sa famille (`LEGITEXT`, `LEGIARTI`, `KALITEXT`, `KALIARTI`,
/// `KALISCTA`, `KALICONT`, `JORFTEXT`) et douze chiffres. Il s'écrit et se trie comme son texte ; un identifiant que
/// l'atelier écrit en Rust, `IdDila::du_moteur`. Que portent le suivi KALI d'une source et une convention à relever
/// (`sources.json`), le texte d'un code relevé (`releve::codes::textes`), les articles et les changements des entrepôts
/// (`legi-entrepot/`), un relevé (`releve.json`), les événements de la veille KALI, et le texte d'une convention que la
/// compagnie garde (`droit::texte_de_convention`) avec la charge de la route `convention`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct IdDila(std::borrow::Cow<'static, str>);

impl IdDila {
    /// L'identifiant `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<IdDila> {
        let (famille, chiffres) = match texte.char_indices().nth(8) {
            Some((i, _)) => texte.split_at(i),
            None => (texte, ""),
        };
        if FAMILLES_DILA.contains(&famille) && chiffres.len() == 12 && chiffres.bytes().all(|b| b.is_ascii_digit()) {
            Ok(IdDila(std::borrow::Cow::Owned(texte.to_string())))
        } else {
            Err(socle::refus!(
                "« {} » n'est pas un identifiant de la DILA : {} et douze chiffres.",
                texte,
                FAMILLES_DILA.join(", ")
            ))
        }
    }

    /// UN IDENTIFIANT QUE L'ATELIER NOMME, ecrit en Rust : le compilateur refuse un texte qui n'en a pas la forme.
    pub const fn du_moteur(texte: &'static str) -> IdDila {
        let o = texte.as_bytes();
        assert!(o.len() == 20, "un identifiant de la DILA a vingt signes");
        let mut f = 0;
        let mut connue = false;
        while f < FAMILLES_DILA.len() {
            let p = FAMILLES_DILA[f].as_bytes();
            let mut i = 0;
            let mut pareil = true;
            while i < 8 {
                if p[i] != o[i] {
                    pareil = false;
                }
                i += 1;
            }
            if pareil {
                connue = true;
            }
            f += 1;
        }
        assert!(connue, "un identifiant de la DILA commence par sa famille");
        let mut i = 8;
        while i < 20 {
            assert!(o[i].is_ascii_digit(), "un identifiant de la DILA finit par douze chiffres");
            i += 1;
        }
        IdDila(std::borrow::Cow::Borrowed(texte))
    }

    /// Son texte.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for IdDila {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> serde::Deserialize<'de> for IdDila {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        IdDila::lire(&String::deserialize(d)?).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

/// L'ARTICLE D'UN CODE SUR LEGIFRANCE, que la source d'une valeur cite (`crate::source::Source::legifrance`) : le code qui
/// le porte (`code`), son numero (`article`) et son identifiant dans LEGI (`id`), tel que `textes releve-codes` le
/// releve dans le `releve.json` du code et que le texte depose l'ecrit. Il fait l'adresse de l'article sur Legifrance
/// (`adresse`) et son nom (`nom`).
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleDeLegifrance {
    pub code: CodeDeLoi,
    pub article: ArticleDeCode,
    pub id: Legiarti,
}

impl ArticleDeLegifrance {
    /// L'adresse de l'article sur Legifrance.
    pub fn adresse(&self) -> socle::adresse::Url {
        const LES_ARTICLES: socle::adresse::Url = socle::adresse::Url::du_moteur("https://www.legifrance.gouv.fr/codes/article_lc/");
        LES_ARTICLES.joindre(self.id.texte())
    }

    /// Son nom, tel qu'on le lit : « Code du travail, art. L. 1243-2 ».
    pub fn nom(&self) -> String {
        format!("{}, art. {}", self.code.nom(), self.article)
    }
}

/// LE NUMERO D'UN ARTICLE DE CODE (« L1243-2 ») : la lettre de sa partie (L, R, D...), quand son code en a une (le code
/// general des impots n'en a pas : « 81 »), et son numero, des chiffres que des tirets separent, puis, au code general des
/// impots, sa lettre et son rang (« 204 H », « 182 A bis », « 81 quater »), tel que le releve des codes l'ecrit ; un autre texte se refuse a sa lecture. Il se lit « L. 1243-2 » (`Display`) et s'ecrit comme le
/// releve (`texte`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticleDeCode {
    partie: Option<char>,
    numero: String,
}

impl ArticleDeCode {
    /// Son texte, tel que le releve des codes l'ecrit (« L1243-2 », « 81 »).
    pub fn texte(&self) -> String {
        match self.partie {
            Some(p) => format!("{}{}", p, self.numero),
            None => self.numero.clone(),
        }
    }
}

impl std::fmt::Display for ArticleDeCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.partie {
            Some(p) => write!(f, "{}. {}", p, self.numero),
            None => f.write_str(&self.numero),
        }
    }
}

impl<'de> serde::Deserialize<'de> for ArticleDeCode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        let (partie, numero) = match t.chars().next() {
            Some(p) if p.is_ascii_uppercase() => (Some(p), t[p.len_utf8()..].to_string()),
            _ => (None, t.clone()),
        };
        const RANGS: [&str; 9] = ["bis", "ter", "quater", "quinquies", "sexies", "septies", "octies", "nonies", "duodecies"];
        let mut mots = numero.split(' ');
        let lu = mots.next().is_some_and(|n| n.starts_with(|x: char| x.is_ascii_digit()) && !n.ends_with('-') && !n.contains("--") && n.chars().all(|x| x.is_ascii_digit() || x == '-'))
            && mots.all(|m| RANGS.contains(&m) || (m.len() == 1 && m.chars().all(|x| x.is_ascii_uppercase())));
        if lu {
            Ok(ArticleDeCode { partie, numero })
        } else {
            Err(serde::de::Error::custom(format!(
                "« {} » n'est pas un article de code : la lettre de sa partie s'il en a une, puis des chiffres que des tirets séparent, et au code des impôts sa lettre et son rang (L1243-2, 81, 182 A bis).",
                t
            )))
        }
    }
}

/// UN CODE DE LOI dont une source cite un article, sous le nom que l'entrepot LEGI lui donne (`travail`,
/// `securite-sociale`, `impots`) : son nom et le dossier des sources ou son releve se depose, que l'atelier reprend pour
/// le relever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
pub enum CodeDeLoi {
    #[serde(rename = "travail")]
    Travail,
    #[serde(rename = "securite-sociale")]
    SecuriteSociale,
    #[serde(rename = "impots")]
    Impots,
    #[serde(rename = "collectivites")]
    Collectivites,
    #[serde(rename = "construction")]
    Construction,
    #[serde(rename = "impositions")]
    Impositions,
}

impl CodeDeLoi {
    /// Son nom, tel qu'on le lit (« Code du travail »).
    pub const fn nom(self) -> &'static str {
        match self {
            CodeDeLoi::Travail => "Code du travail",
            CodeDeLoi::SecuriteSociale => "Code de la sécurité sociale",
            CodeDeLoi::Impots => "Code général des impôts",
            CodeDeLoi::Collectivites => "Code général des collectivités territoriales",
            CodeDeLoi::Construction => "Code de la construction et de l'habitation",
            CodeDeLoi::Impositions => "Code des impositions sur les biens et services",
        }
    }

    /// Le dossier des sources ou son releve se depose (`atelier/reference/sources/<dossier>/`).
    pub const fn dossier(self) -> &'static str {
        match self {
            CodeDeLoi::Travail => "code-du-travail",
            CodeDeLoi::SecuriteSociale => "code-de-la-securite-sociale",
            CodeDeLoi::Impots => "code-general-des-impots",
            CodeDeLoi::Collectivites => "code-general-des-collectivites-territoriales",
            CodeDeLoi::Construction => "code-de-la-construction-et-de-l-habitation",
            CodeDeLoi::Impositions => "code-des-impositions-sur-les-biens-et-services",
        }
    }
}

/// L'IDENTIFIANT D'UN ARTICLE DE LEGI (« LEGIARTI000031087476 ») : un `IdDila` de la seule famille `LEGIARTI` ; un autre
/// se refuse a sa lecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legiarti(IdDila);

impl Legiarti {
    /// Son texte.
    pub fn texte(&self) -> &str {
        self.0.texte()
    }
}

impl<'de> serde::Deserialize<'de> for Legiarti {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let id = <IdDila as serde::Deserialize>::deserialize(d)?;
        if id.texte().starts_with("LEGIARTI") {
            Ok(Legiarti(id))
        } else {
            Err(serde::de::Error::custom(format!("« {} » n'est pas un article de LEGI : LEGIARTI et douze chiffres.", id)))
        }
    }
}

/// L'IDENTIFIANT D'UN ARTICLE DE KALI (« KALIARTI000027609780 ») : un `IdDila` de la seule famille `KALIARTI` ; un autre
/// se refuse a sa lecture. Il s'ecrit comme son texte.
///
/// Identifiant d'un article de KALI, un article de convention : un `IdDila` de la seule famille KALIARTI) : celui d'un
/// article du texte d'une convention (`ArticleDeLaConvention`), de l'article que la route `convention` ouvre (sa
/// charge) et de son adresse (`droit::texte_de_convention::adresse`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Kaliarti(IdDila);

impl std::fmt::Display for Kaliarti {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl<'de> serde::Deserialize<'de> for Kaliarti {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Kaliarti::lire(&String::deserialize(d)?).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

impl Kaliarti {
    /// L'identifiant `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<Kaliarti> {
        let id = IdDila::lire(texte)?;
        if id.texte().starts_with("KALIARTI") {
            Ok(Kaliarti(id))
        } else {
            Err(socle::refus!("« {} » n'est pas l'identifiant d'un texte de convention : KALIARTI et douze chiffres.", id))
        }
    }

    /// L'adresse de l'article sur Legifrance.
    pub fn adresse(&self) -> socle::adresse::Url {
        const LES_CONVENTIONS: socle::adresse::Url = socle::adresse::Url::du_moteur("https://www.legifrance.gouv.fr/conv_coll/id/");
        LES_CONVENTIONS.joindre(self.texte())
    }

    /// Son texte.
    pub fn texte(&self) -> &str {
        self.0.texte()
    }
}

/// L'ETAT D'UN TEXTE DE LA DILA (l'element `ETAT` d'un article, d'un texte ou d'une convention des bases LEGI et KALI).
/// La liste est celle que les bases portent, relevee le 13/11/2026 dans les entrepots et les pieces de
/// `atelier/reference/sources/` (`legi-entrepot/`, les `xml/` des codes) et dans le texte des conventions : elle s'ecrit par son nom ; un
/// autre nom se refuse en se citant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EtatDuTexteDila {
    Abroge,
    AbrogeDiff,
    Annule,
    Deplace,
    Disjoint,
    Modifie,
    ModifieMortNe,
    Perime,
    Remplace,
    Transfere,
    Vigueur,
    VigueurDiff,
    VigueurEten,
    VigueurNonEten,
}

impl EtatDuTexteDila {
    const TOUS: [EtatDuTexteDila; 14] = [
        EtatDuTexteDila::Abroge,
        EtatDuTexteDila::AbrogeDiff,
        EtatDuTexteDila::Annule,
        EtatDuTexteDila::Deplace,
        EtatDuTexteDila::Disjoint,
        EtatDuTexteDila::Modifie,
        EtatDuTexteDila::ModifieMortNe,
        EtatDuTexteDila::Perime,
        EtatDuTexteDila::Remplace,
        EtatDuTexteDila::Transfere,
        EtatDuTexteDila::Vigueur,
        EtatDuTexteDila::VigueurDiff,
        EtatDuTexteDila::VigueurEten,
        EtatDuTexteDila::VigueurNonEten,
    ];

    /// Son nom, tel que les bases l'ecrivent.
    pub fn nom(self) -> &'static str {
        match self {
            EtatDuTexteDila::Abroge => "ABROGE",
            EtatDuTexteDila::AbrogeDiff => "ABROGE_DIFF",
            EtatDuTexteDila::Annule => "ANNULE",
            EtatDuTexteDila::Deplace => "DEPLACE",
            EtatDuTexteDila::Disjoint => "DISJOINT",
            EtatDuTexteDila::Modifie => "MODIFIE",
            EtatDuTexteDila::ModifieMortNe => "MODIFIE_MORT_NE",
            EtatDuTexteDila::Perime => "PERIME",
            EtatDuTexteDila::Remplace => "REMPLACE",
            EtatDuTexteDila::Transfere => "TRANSFERE",
            EtatDuTexteDila::Vigueur => "VIGUEUR",
            EtatDuTexteDila::VigueurDiff => "VIGUEUR_DIFF",
            EtatDuTexteDila::VigueurEten => "VIGUEUR_ETEN",
            EtatDuTexteDila::VigueurNonEten => "VIGUEUR_NON_ETEN",
        }
    }

    /// CE QUE L'ON EN DIT A LA PERSONNE QUI LIT LE TEXTE : son nom en mots (« En vigueur, étendu »). INFERENCE : la base
    /// ne livre que le code ; chaque mot dit le code, sans rien y ajouter (« étendu » : l'arrêté d'extension, « différé » :
    /// une date d'effet a venir).
    pub fn libelle(self) -> &'static str {
        match self {
            EtatDuTexteDila::Abroge => "Abrogé",
            EtatDuTexteDila::AbrogeDiff => "Abrogé, à une date à venir",
            EtatDuTexteDila::Annule => "Annulé",
            EtatDuTexteDila::Deplace => "Déplacé",
            EtatDuTexteDila::Disjoint => "Disjoint",
            EtatDuTexteDila::Modifie => "Modifié",
            EtatDuTexteDila::ModifieMortNe => "Modifié, sans être entré en vigueur",
            EtatDuTexteDila::Perime => "Périmé",
            EtatDuTexteDila::Remplace => "Remplacé",
            EtatDuTexteDila::Transfere => "Transféré",
            EtatDuTexteDila::Vigueur => "En vigueur",
            EtatDuTexteDila::VigueurDiff => "En vigueur à une date à venir",
            EtatDuTexteDila::VigueurEten => "En vigueur, étendu",
            EtatDuTexteDila::VigueurNonEten => "En vigueur, non étendu",
        }
    }

    /// L'etat que `texte` nomme, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<EtatDuTexteDila> {
        match EtatDuTexteDila::TOUS.into_iter().find(|e| e.nom() == texte) {
            Some(e) => Ok(e),
            None => Err(socle::refus!("« {} » n'est pas un état d'un texte de la DILA.", texte)),
        }
    }

}

impl std::fmt::Display for EtatDuTexteDila {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

impl Serialize for EtatDuTexteDila {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

impl<'de> serde::Deserialize<'de> for EtatDuTexteDila {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        EtatDuTexteDila::lire(&String::deserialize(d)?).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}
