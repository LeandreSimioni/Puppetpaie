use serde::Deserialize;

/// Le chemin d'un texte depose, depuis la racine du depot : sous `atelier/reference/`, ou le mode d'emploi du logiciel
/// (`atelier/README.md`, ce que le logiciel fait). Un article de l'entrepot des codes de la DILA (`articles.jsonl.gz`) se
/// nomme `<entrepot>#<code>` (`legi-entrepot/articles.jsonl.gz#travail`), et l'article de la source est sa cle dans
/// l'entrepot (`D7121-41`). Un article de convention n'a pas de chemin : il se lit dans le texte de sa convention
/// (`TexteCite::Convention`). Il garde le chemin tel qu'ecrit (`ecrit`), son fichier lu une fois en chemin relatif a sa
/// porte : rien ne le relit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CheminDepose {
    ecrit: String,
}

impl From<CheminDepose> for String {
    fn from(c: CheminDepose) -> String {
        c.ecrit
    }
}

pub use officiel::depot::DECISIONS;
/// La reference de l'atelier, ou se deposent les textes.
const REFERENCE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("atelier/reference");

/// Le chemin `c` est-il sous la reference : un de ses dossiers l'est-il ?
fn sous_la_reference(c: &socle::fichiers::CheminRelatif) -> bool {
    let mut dossier = c.parent();
    while let Some(d) = dossier {
        if d == REFERENCE {
            return true;
        }
        dossier = d.parent();
    }
    false
}

/// Le fichier d'un chemin depose, sans le code d'entrepot qui suit son `#`.
fn sans_code(s: &str) -> &str {
    match s.split_once('#') {
        Some((fichier, _)) => fichier,
        None => s,
    }
}

/// CE QU'UNE SOURCE ECRITE A DE FAUX, a sa lecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FauteDeSource {
    HorsDeLaReference,
    NotreNote,
    /// Un `#` hors d'un entrepot de la DILA, ou un entrepot sans son code.
    CodeDEntrepot,
    SourceIncomplete,
    /// Une convergence qui porte autre chose que ses sources et son raisonnement.
    SourcesMelees,
    /// Un article de code dit dans `legifrance` et encore dans `article`.
    ArticleDitDeuxFois,
    /// Ce qui date un texte ne dit ni le debut de sa vigueur, ni une annee seule.
    DateIllisible,
    ArticleDeConvention,
    /// Un article du texte d'une convention dont l'emetteur n'est pas la convention.
    EmetteurDUnArticleDeConvention,
    /// Un `idcc` sur une source qui n'est pas un texte de convention.
    IdccHorsDeSaPlace,
    LienDUnArticleDeCode,
    CopieDUnAutreTexte,
    ValeurAbsenteDuTexte(&'static str),
    NombreNonDit(String),
}

impl std::fmt::Display for FauteDeSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FauteDeSource::HorsDeLaReference => "ce fichier n'est pas un texte déposé dans la référence de l'atelier",
            FauteDeSource::CodeDEntrepot => "un article d'un entrepôt de la DILA nomme son code après le fichier, et lui seul",
            FauteDeSource::SourceIncomplete => "une source nomme son fichier (ou, pour un article de convention, son `idcc`), son émetteur, sa citation et son lien",
            FauteDeSource::SourcesMelees => "des `sources` ne portent rien d'autre",
            FauteDeSource::ArticleDitDeuxFois => "l'article d'un code se dit dans `legifrance`, et pas encore dans `article`",
            FauteDeSource::DateIllisible => "ce qui date un texte dit le début de sa vigueur, ou une année et une seule",
            FauteDeSource::ArticleDeConvention => {
                "un article de convention, cité sans fichier, se dit par son seul lien : son adresse sur Légifrance, qui finit par KALIARTI et douze chiffres"
            }
            FauteDeSource::EmetteurDUnArticleDeConvention => "un article du texte d'une convention a pour émetteur `convention`",
            FauteDeSource::NotreNote => "un `LISEZ-MOI.md` est une note de l'atelier, pas un texte",
            FauteDeSource::IdccHorsDeSaPlace => "`idcc` ne se dit que d'un texte de convention",
            FauteDeSource::LienDUnArticleDeCode => "le lien d'un article de code est son adresse sur Légifrance, qui finit par LEGIARTI et douze chiffres",
            FauteDeSource::CopieDUnAutreTexte => "un lien vers le dépôt ouvre le texte cité, et aucun autre",
            FauteDeSource::NombreNonDit(n) => return write!(f, "la phrase dit « {} », et sa citation ne le dit pas", n),
            FauteDeSource::ValeurAbsenteDuTexte(champ) => return write!(f, "la citation de cette règle ne dit pas sa valeur « {} »", champ),
        })
    }
}

impl TryFrom<String> for CheminDepose {
    type Error = FauteDeSource;
    fn try_from(s: String) -> Result<Self, FauteDeSource> {
        let fichier = sans_code(&s);
        // La porte : le chemin ecrit dans un fichier se lit en chemin relatif, compare a celui que le moteur nomme.
        let lu = match socle::fichiers::CheminRelatif::lire(fichier) {
            Ok(c) => c,
            Err(_) => return Err(FauteDeSource::HorsDeLaReference),
        };
        // Un chemin relatif ne remonte pas (`CheminRelatif::lire` refuse `..`) : sous la reference, il y reste.
        if !sous_la_reference(&lu) {
            return Err(FauteDeSource::HorsDeLaReference);
        }
        if fichier.ends_with("LISEZ-MOI.md") {
            return Err(FauteDeSource::NotreNote);
        }
        if s.contains('#') != fichier.ends_with(".jsonl.gz") {
            return Err(FauteDeSource::CodeDEntrepot);
        }
        Ok(CheminDepose { ecrit: s })
    }
}

impl CheminDepose {
    /// Le chemin tel qu'ecrit.
    pub fn texte(&self) -> &str {
        &self.ecrit
    }
    /// Le fichier depose, sans le code d'entrepot.
    pub fn fichier(&self) -> &str {
        sans_code(&self.ecrit)
    }
    /// Le code d'un entrepot de la DILA (`travail`), si c'en est un.
    pub fn code(&self) -> Option<&str> {
        self.ecrit.split_once('#').map(|(_, c)| c)
    }
}

/// LE TEXTE OU SE LIT CE QU'UNE SOURCE CITE, lu a sa porte, une fois :
/// - `Depose` : un fichier depose dans la reference de l'atelier (ou le mode d'emploi), l'article qu'elle y nomme tel
///   qu'ecrit (jamais vide : une source qui ne nomme pas d'article n'en ecrit pas), et la convention dont il est le
///   texte quand il en est un (`idcc` : un avenant transcrit a part) ;
/// - `Convention` : un article du texte d'une convention collective, celui que le logiciel envoie
///   (`conventions/<forme>/<IDCC>.json`, `texte_de_convention`), nomme par son identifiant a la DILA. Il n'a pas de chemin :
///   la convention et l'article suffisent a le trouver (`mur::texte_servi`), et ouvrent la convention a cet
///   article (`lus`).
#[derive(Debug, Clone, PartialEq)]
pub enum TexteCite {
    Depose { fichier: CheminDepose, article: Option<socle::forme::TexteDit>, idcc: Option<crate::fiche::Idcc> },
    Convention { idcc: crate::fiche::Idcc, article: crate::dila::Kaliarti },
}

impl TexteCite {
    /// L'article nomme, tel qu'ecrit dans le fichier ; aucun si la source n'en nomme pas.
    pub fn article(&self) -> Option<&str> {
        match self {
            TexteCite::Depose { article, .. } => article.as_deref(),
            TexteCite::Convention { article, .. } => Some(article.texte()),
        }
    }

    /// Ce qui nomme le texte quand rien d'autre ne le nomme : le chemin du fichier depose, ou la convention.
    pub fn nom(&self) -> String {
        match self {
            TexteCite::Depose { fichier, .. } => fichier.texte().to_string(),
            TexteCite::Convention { idcc, .. } => format!("convention collective (IDCC {})", idcc),
        }
    }
}

/// Qui a ecrit le texte : sa force se lit la (la loi l'emporte sur la convention, la convention etendue sur la plaquette
/// de l'organisme qui collecte).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Emetteur {
    /// Codes, lois, decrets, arretes, ordonnances (Legifrance).
    Loi,
    /// La Cour de cassation : ses arrets (Legifrance).
    CourDeCassation,
    /// La convention collective et ses accords (les partenaires sociaux ; KALI, BOCC).
    Convention,
    /// Le Bulletin officiel de la securite sociale.
    Boss,
    /// Le ministere du travail : ses circulaires, au Bulletin officiel du ministere.
    Ministere,
    Culture,
    /// La DGFiP : BOFiP, notices des formulaires.
    Dgfip,
    Urssaf,
    Unedic,
    FranceTravail,
    CourDesComptes,
    /// La caisse du Regime local d'Alsace-Moselle.
    RegimeLocal,
    AgircArrco,
    Audiens,
    Afdas,
    CascSvp,
    /// Le GIP-MDS : la norme DSN et son cahier technique.
    GipMds,
    /// L'Insee : la nomenclature des professions (PCS-ESE).
    Insee,
    Anc,
    NetEntreprises,
    /// L'Assurance maladie : ses pages d'ameli.fr (le minimum de la pension d'invalidite de l'annee).
    AssuranceMaladie,
    /// Service Public, le site de l'administration : ses fiches pratiques.
    ServicePublic,
    /// L'Agence du Service Civique : ses guides.
    ServiceCivique,
    Collectif,
    /// Un syndicat : ses fiches pratiques (le SNAM-CGT, le diviseur du gain journalier d'une intermittente).
    Syndicat,
    Decision,
    EnAttente,
    /// Une messagerie (Google, Orange, Free...) : la page d'aide ou elle dit ses serveurs IMAP et SMTP et le mot de passe
    /// qu'un logiciel de messagerie y prend (`messageries-base.json`).
    Messagerie,
    /// L'editeur d'un logiciel de comptabilite : la notice du fichier d'ecritures que son logiciel importe.
    EditeurDeLogiciel,
}

impl Emetteur {
    pub fn est_l_editeur(self) -> bool {
        matches!(self, Emetteur::Decision | Emetteur::EnAttente)
    }

    /// Son nom, devant le passage qu'il a ecrit ; aucun quand le texte se nomme lui-meme (un code, un arrete, une
    /// convention, la page d'aide d'une messagerie, la notice d'un logiciel).
    fn nom(self) -> Option<&'static str> {
        Some(match self {
            Emetteur::Loi | Emetteur::CourDeCassation | Emetteur::Convention | Emetteur::Syndicat | Emetteur::Collectif | Emetteur::Messagerie | Emetteur::EditeurDeLogiciel => return None,
            Emetteur::Boss => "BOSS",
            Emetteur::Ministere => "Ministère du travail",
            Emetteur::Culture => "Ministère de la Culture",
            Emetteur::Dgfip => "Impôts",
            Emetteur::Urssaf => "Urssaf",
            Emetteur::Unedic => "Unédic",
            Emetteur::FranceTravail => "France Travail",
            Emetteur::CourDesComptes => "Cour des comptes",
            Emetteur::RegimeLocal => "Régime local d'Alsace-Moselle",
            Emetteur::AgircArrco => "Agirc-Arrco",
            Emetteur::Audiens => "Audiens",
            Emetteur::Afdas => "Afdas",
            Emetteur::CascSvp => "CASC-SVP",
            Emetteur::GipMds => "Norme DSN",
            Emetteur::Insee => "Insee",
            Emetteur::Anc => "Autorité des normes comptables",
            Emetteur::NetEntreprises => "Net-entreprises",
            Emetteur::AssuranceMaladie => "Assurance maladie",
            Emetteur::ServicePublic => "Service Public",
            Emetteur::ServiceCivique => "Agence du Service Civique",
            Emetteur::Decision => "Décision de PuppetPaie",
            Emetteur::EnAttente => "En attente de validation",
        })
    }
}

/// Le code de loi dont le fichier `f` porte les articles : celui de l'entrepot de la DILA, ou le dossier de son releve ;
/// aucun pour un autre texte.
fn code_de(f: &CheminDepose) -> Option<&'static str> {
    crate::dila::CodeDeLoi::TOUS.iter().find(|c| f.code() == Some(c.cle()) || (f.code().is_none() && f.fichier().contains(&format!("/{}/", c.dossier())))).map(|c| c.nom())
}

/// Un texte depose, l'endroit, et ce qu'on y lit a l'identique. Son article se dit une fois : dans `legifrance` pour un
/// article de code (son numero y est un `ArticleDeCode`), dans `article` sinon ; les deux ensemble se refusent. Ce qu'elle
/// porte se lit a sa porte, une fois : son texte et son article (`TexteCite`), et sa citation, jamais vide.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "SourceLue")]
pub struct Source {
    pub texte: TexteCite,
    pub emetteur: Emetteur,
    pub citation: socle::forme::TexteDit,
    /// L'annexe du reglement d'assurance chomage qui porte l'article (« X », « VIII »).
    pub annexe: Option<crate::emplois::AnnexeChomage>,
    /// L'article d'un code que la source cite, sur Legifrance : il fait le nom du passage et son adresse.
    pub legifrance: Option<crate::dila::ArticleDeLegifrance>,
    pub date: Option<crate::grammaire::DateDUnTexte>,
    lien: socle::adresse::Url,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceLue {
    fichier: Option<CheminDepose>,
    emetteur: Emetteur,
    article: Option<socle::forme::TexteDit>,
    lien: socle::adresse::Url,
    citation: socle::forme::TexteDit,
    annexe: Option<crate::emplois::AnnexeChomage>,
    legifrance: Option<crate::dila::ArticleDeLegifrance>,
    idcc: Option<crate::fiche::Idcc>,
    date: Option<socle::forme::TexteDit>,
}

impl TryFrom<SourceLue> for Source {
    type Error = FauteDeSource;
    fn try_from(l: SourceLue) -> Result<Self, FauteDeSource> {
        let SourceLue { fichier, emetteur, article, lien, citation, annexe, legifrance, idcc, date } = l;
        let date = date.map(|d| crate::grammaire::date_d_un_texte(&d).ok_or(FauteDeSource::DateIllisible)).transpose()?;
        if article.is_some() && legifrance.is_some() {
            return Err(FauteDeSource::ArticleDitDeuxFois);
        }
        if idcc.is_some() && emetteur != Emetteur::Convention {
            return Err(if fichier.is_some() { FauteDeSource::IdccHorsDeSaPlace } else { FauteDeSource::EmetteurDUnArticleDeConvention });
        }
        if legifrance.is_some() && crate::dila::Legiarti::de_l_adresse(&lien).is_none() {
            return Err(FauteDeSource::LienDUnArticleDeCode);
        }
        let texte = match (fichier, idcc) {
            (Some(fichier), idcc) => TexteCite::Depose { fichier, article, idcc },
            (None, Some(idcc)) => match (article, crate::dila::Kaliarti::de_l_adresse(&lien)) {
                (None, Some(article)) => TexteCite::Convention { idcc, article },
                _ => return Err(FauteDeSource::ArticleDeConvention),
            },
            (None, None) => return Err(FauteDeSource::SourceIncomplete),
        };
        let source = Source { texte, emetteur, citation, annexe, legifrance, date, lien };
        if source.lien.texte().starts_with(DEPOT_PUBLIC.texte()) && source.copie().is_none_or(|c| c != source.lien) {
            return Err(FauteDeSource::CopieDUnAutreTexte);
        }
        Ok(source)
    }
}

const DEPOT_PUBLIC: socle::adresse::Url = socle::adresse::Url::du_moteur("https://github.com/LeandreSimioni/PuppetPaie/blob/main/");

pub fn copie_du_depot(fichier: &str) -> socle::adresse::Url {
    DEPOT_PUBLIC.joindre(fichier)
}

impl Source {
    fn copie(&self) -> Option<socle::adresse::Url> {
        match &self.texte {
            TexteCite::Depose { fichier, .. } => Some(copie_du_depot(fichier.fichier())),
            TexteCite::Convention { .. } => None,
        }
    }

    pub fn ouvre_notre_copie(&self) -> bool {
        !self.emetteur.est_l_editeur() && self.copie().is_some_and(|c| c == self.lien)
    }

    pub(crate) fn est_du_texte_de(&self, autre: &Source) -> bool {
        self.lien == autre.lien
    }

    /// Le meme texte, a l'un des passages de sa citation.
    pub(crate) fn au_passage(&self, passage: &str) -> socle::echec::R<Source> {
        Ok(Source { citation: socle::forme::TexteDit::lire(passage)?, ..self.clone() })
    }

    /// CELLES QUI DISENT LE TAUX DE CE JOUR : les textes que rien ne date, et, des autres, les derniers a valoir.
    pub fn du_jour<'a>(sources: &[&'a Source], jour: socle::date::Jour) -> Vec<&'a Source> {
        let derniere = sources.iter().filter_map(|s| s.date).map(|d| d.jour()).filter(|d| *d <= jour).max();
        sources.iter().copied().filter(|s| s.date.is_none() || s.date.map(|d| d.jour()) == derniere).collect()
    }

    /// La convention dont le texte est (son IDCC), s'il est d'une convention qui en a un : celle d'un article du texte
    /// d'une convention, ou d'un texte de convention depose a part ; aucune pour un texte d'aucune convention, ou d'un
    /// accord qui n'en a pas (un accord national interprofessionnel).
    pub fn convention(&self) -> Option<&crate::fiche::Idcc> {
        match &self.texte {
            TexteCite::Depose { idcc, .. } => idcc.as_ref(),
            TexteCite::Convention { idcc, .. } => Some(idcc),
        }
    }

    /// L'ARTICLE DU TEXTE D'UNE CONVENTION que la source cite (`TexteCite::Convention`), et sa convention : il ouvre la
    /// convention a cet article ; aucun pour une autre source.
    pub fn article_de_convention(&self) -> Option<(&crate::fiche::Idcc, &crate::dila::Kaliarti)> {
        match &self.texte {
            TexteCite::Convention { idcc, article } => Some((idcc, article)),
            TexteCite::Depose { .. } => None,
        }
    }

    /// L'ARTICLE QUE LA SOURCE CITE, ou qu'elle soit dite : celui de Legifrance (« L. 1243-2 ») ou son `article` tel
    /// qu'ecrit ; `None` quand elle n'en dit aucun. La seule reponse a « la source a-t-elle un article ? ».
    pub fn article_dit(&self) -> Option<String> {
        match &self.legifrance {
            Some(l) => Some(l.article.to_string()),
            None => self.texte.article().map(str::to_string),
        }
    }

    /// LE NOM DU PASSAGE CITE : celui d'un article de Legifrance (« Code du travail, art. L. 1243-2 ») ; sinon son article
    /// tel qu'ecrit ; un article du texte d'une convention, par sa convention (son identifiant KALIARTI ne dit rien a
    /// qui lit : le lien vers notre texte l'ouvre) ; `None` quand la source n'en dit aucun.
    pub fn nom_du_passage(&self) -> Option<String> {
        match (&self.legifrance, &self.texte) {
            (Some(l), _) => Some(l.nom()),
            (None, TexteCite::Convention { .. }) => Some(self.texte.nom()),
            (None, TexteCite::Depose { fichier, article, .. }) => article.as_deref().map(|a| match (code_de(fichier), a.chars().next()) {
                (Some(code), Some(p)) if p.is_ascii_digit() => format!("{}, art. {}", code, a),
                (Some(code), Some(p @ ('L' | 'R' | 'D'))) => format!("{}, art. {}. {}", code, p, a[1..].trim_start_matches(['.', ' '])),
                _ => a.to_string(),
            }),
        }
    }

    /// LE NOM DU TEXTE A LIRE : celui du passage (`nom_du_passage`), avec qui l'ecrit quand il ne le dit pas (« BOSS,
    /// Indemnités de rupture, § 410 ») ; sans article, qui l'ecrit.
    pub fn nom_a_lire(&self) -> String {
        match (self.nom_du_passage(), self.emetteur.nom()) {
            (Some(p), Some(e)) if !p.to_lowercase().replace('-', " ").contains(&e.to_lowercase().replace('-', " ")) && self.article_de_convention().is_none() => format!("{}, {}", e, p),
            (Some(p), _) => p,
            (None, Some(e)) => e.to_string(),
            (None, None) => self.texte.nom(),
        }
    }

    /// LE PASSAGE CITE, RECOPIE : « sa citation » (son nom, `nom_a_lire` ; et que le lien ouvre notre copie, quand le
    /// texte n'a pas de page publique connue). La seule redaction d'un passage recopie : l'aide d'une ligne et
    /// l'information d'un jour chome la prennent ici.
    pub fn recopie(&self) -> String {
        let copie = self.ouvre_notre_copie().then(|| "notre copie".to_string());
        let nom: Vec<String> = std::iter::once(self.nom_a_lire()).chain(copie).collect();
        format!("« {} » ({})", self.citation, nom.join(", "))
    }

    /// LE PASSAGE CITE, IMPRIME : lui (`recopie`), puis l'adresse ou le lire hors du logiciel ; un article de convention se
    /// lit sur Legifrance.
    pub fn imprimee(&self) -> String {
        let adresse = match self.article_de_convention() {
            Some(_) => self.lien.texte().to_string(),
            None => self.adresse(),
        };
        format!("{} : {}", self.recopie(), adresse)
    }

    /// L'ADRESSE OU LE PASSAGE SE LIT, ouverte sur lui (`page_du_texte::au_passage`) : la page officielle du texte, celle de
    /// l'article sur Legifrance, ou la copie du depot.
    pub fn adresse(&self) -> String {
        crate::page_du_texte::au_passage(&self.lien, &self.citation)
    }

    pub fn page(&self) -> &socle::adresse::Url {
        &self.lien
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TexteALire {
    libelle: String,
    adresse: String,
}

impl From<TexteALire> for socle::ecran::LienRendu {
    fn from(t: TexteALire) -> socle::ecran::LienRendu {
        socle::ecran::LienRendu { libelle: t.libelle, adresse: t.adresse }
    }
}

impl TexteALire {
    /// Le meme, son passage cite sans le nom du texte, quand ce nom est deja dit au-dessus de lui.
    pub fn sans_son_nom(self, s: &Source) -> TexteALire {
        TexteALire { libelle: format!("« {} »", s.citation), ..self }
    }
}

impl From<(&'static str, &'static str)> for TexteALire {
    /// Le texte d'une regle typee : son nom, son adresse.
    fn from((nom, lien): (&'static str, &'static str)) -> TexteALire {
        TexteALire { libelle: nom.to_string(), adresse: lien.to_string() }
    }
}

/// Le libelle du lien vers le texte de la convention.
const VOIR_LA_CONVENTION: &str = "Voir la convention";

impl TexteALire {
    /// « VOIR LA CONVENTION » : son texte dans le logiciel (`texte_de_convention::adresse`), ouvert a l'article et au
    /// passage que cite le premier des passages `cites` qui est un article du texte de cette convention (l'avenant de
    /// salaires d'un minimum, sa ligne de la grille surlignee) ; sans un tel passage, au texte entier.
    pub fn la_convention(idcc: &crate::fiche::Idcc, cites: &[Source]) -> TexteALire {
        let (adresse, _) = Self::ouverte(idcc, cites);
        TexteALire { libelle: VOIR_LA_CONVENTION.to_string(), adresse }
    }

    /// « L'ARTICLE » : la meme adresse que `la_convention`, dite par ce qu'elle ouvre (la page des droits, sous une paie
    /// d'un bulletin depose sous le minimum de sa convention) : « l'article » quand un passage cite est un article de son
    /// texte, « la convention » sinon.
    pub fn l_article(idcc: &crate::fiche::Idcc, cites: &[Source]) -> TexteALire {
        let (adresse, a_l_article) = Self::ouverte(idcc, cites);
        TexteALire { libelle: if a_l_article { "l'article" } else { "la convention" }.to_string(), adresse }
    }

    /// « LIRE L'ARTICLE » : la meme adresse que `l_article`, dite au bout de la phrase d'une ligne d'un contrat depose
    /// (route `relecture-des-contrats`, la maquette validee du 05/12/2026) : « Lire l'article » quand un passage cite
    /// est un article de son texte, « Lire la convention » sinon.
    pub fn lire_l_article(idcc: &crate::fiche::Idcc, cites: &[Source]) -> TexteALire {
        let (adresse, a_l_article) = Self::ouverte(idcc, cites);
        TexteALire { libelle: if a_l_article { "Lire l'article" } else { "Lire la convention" }.to_string(), adresse }
    }

    /// L'adresse du texte de la convention `idcc`, ouvert a l'article et au passage que cite le premier des passages
    /// `cites` qui en est un article, et s'il l'est ; sans un tel passage, le texte entier.
    fn ouverte(idcc: &crate::fiche::Idcc, cites: &[Source]) -> (String, bool) {
        let article = cites.iter().find_map(|s| match s.article_de_convention() {
            Some((i, a)) if i == idcc => Some((a, &s.citation)),
            _ => None,
        });
        (crate::texte_de_convention::adresse(idcc, article.map(|(a, _)| a), article.map(|(_, c)| c), None), article.is_some())
    }

    /// « Voir la convention » tel qu'un avis ecrit avant l'a garde : l'adresse qu'il porte (`engagement::Avis`), relue
    /// telle qu'elle etait.
    pub fn la_convention_gardee(adresse: &socle::adresse::Url) -> TexteALire {
        TexteALire { libelle: VOIR_LA_CONVENTION.to_string(), adresse: adresse.texte().to_string() }
    }

    /// UN TEXTE PAR SON NOM (« Code du travail, art. L. 1243-8 »), ouvert sur le passage cite : ses mots se lisent dans le
    /// « i » a cote (un avis, `crate::avis::Avis` ; une ligne du bulletin en clair).
    pub fn nomme(s: &Source) -> TexteALire {
        let adresse = match s.article_de_convention() {
            Some((idcc, article)) => crate::texte_de_convention::adresse(idcc, Some(article), Some(&s.citation), None),
            None => s.adresse(),
        };
        let nom = s.nom_a_lire();
        let mut lettres = nom.chars();
        TexteALire { libelle: lettres.next().into_iter().flat_map(char::to_uppercase).chain(lettres).collect(), adresse }
    }

    /// LE MEME TEXTE, OUVERT SUR LA MEME PAGE (deux phrases d'un article) : son nom ne se lit qu'une fois a cote d'un avis ;
    /// les mots des deux passages sont dans son « i ».
    pub fn meme_page(&self, autre: &TexteALire) -> bool {
        let page = |t: &TexteALire| t.adresse.split('#').next().map(str::to_string);
        self.libelle == autre.libelle && page(self) == page(autre)
    }

    /// Un lien tel qu'un avis ecrit l'a garde.
    pub(crate) fn garde(libelle: String, adresse: String) -> TexteALire {
        TexteALire { libelle, adresse }
    }

    pub fn page(libelle: &str, adresse: &socle::adresse::Url) -> TexteALire {
        TexteALire { libelle: libelle.to_string(), adresse: adresse.texte().to_string() }
    }
}

/// LES PASSAGES CITES `cites`, dans leur ordre, chacun avec la convention qui le lit (aucune : la loi seule), tels qu'on
/// les montre : la seule redaction d'un passage cite (l'aide d'une ligne, un avis de la paie). Un article du texte de sa
/// convention ouvre la convention a cet article, le passage surligne (`texte_de_convention::adresse`) ; un passage
/// d'un autre texte se recopie avec son nom (`Source::recopie`), et s'ouvre ou il se lit (`Source::adresse`). Plusieurs passages d'une convention se distinguent par leur rang. Ce qu'elle lit d'une source l'a ete a sa porte.
pub fn lus<'a>(cites: impl IntoIterator<Item = (&'a Source, Option<&'a crate::fiche::Idcc>)>) -> Vec<TexteALire> {
    let cites: Vec<_> = cites.into_iter().collect();
    // La convention dont le passage est, quand il est un article de son texte, et cet article.
    fn de_la_convention<'b>(s: &'b Source, idcc: Option<&'b crate::fiche::Idcc>) -> Option<(&'b crate::fiche::Idcc, &'b crate::dila::Kaliarti)> {
        match (s.article_de_convention(), idcc) {
            (Some((i, article)), Some(voulue)) if i == voulue => Some((i, article)),
            _ => None,
        }
    }
    let combien = cites.iter().filter(|(s, i)| de_la_convention(s, *i).is_some()).count();
    let mut rang = 0;
    let mut lus = Vec::new();
    for (s, idcc) in cites {
        match de_la_convention(s, idcc) {
            Some((idcc, article)) => {
                rang += 1;
                let libelle = if combien == 1 { "lire dans la convention".to_string() } else { format!("lire dans la convention ({})", rang) };
                lus.push(TexteALire { libelle, adresse: crate::texte_de_convention::adresse(idcc, Some(article), Some(&s.citation), None) });
            }
            None => lus.push(TexteALire { libelle: s.recopie(), adresse: s.adresse() }),
        }
    }
    lus
}

/// UN PASSAGE A LIRE sous un calcul (la page des droits) : ses mots, puis le texte qui les porte, ouvert ou ils se lisent.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PassageALire {
    mots: String,
    libelle: String,
    adresse: String,
}

/// LES PASSAGES QUI FONDENT UN CALCUL, tires des sources des donnees qu'il lit, dans leur ordre, chacun une fois.
pub fn passages_a_lire<'a>(cites: impl IntoIterator<Item = &'a Source>) -> Vec<PassageALire> {
    let mut lus: Vec<PassageALire> = Vec::new();
    for s in cites {
        let TexteALire { libelle, adresse } = TexteALire::nomme(s);
        let p = PassageALire { mots: format!("« {} »", s.citation), libelle, adresse };
        if !lus.contains(&p) {
            lus.push(p);
        }
    }
    lus
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "FondementLu")]
pub struct Fondement(std::sync::Arc<[Source]>);

/// La forme ecrite d'un fondement, avant de savoir lequel c'est.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FondementLu {
    fichier: Option<CheminDepose>,
    emetteur: Option<Emetteur>,
    article: Option<socle::forme::TexteDit>,
    lien: Option<socle::adresse::Url>,
    citation: Option<socle::forme::TexteDit>,
    annexe: Option<crate::emplois::AnnexeChomage>,
    legifrance: Option<crate::dila::ArticleDeLegifrance>,
    idcc: Option<crate::fiche::Idcc>,
    date: Option<socle::forme::TexteDit>,
    sources: Option<Vec<Source>>,
}

impl TryFrom<FondementLu> for Fondement {
    type Error = FauteDeSource;
    fn try_from(l: FondementLu) -> Result<Self, FauteDeSource> {
        let a_plat = l.fichier.is_some() || l.emetteur.is_some() || l.article.is_some() || l.lien.is_some() || l.citation.is_some() || l.legifrance.is_some() || l.idcc.is_some() || l.date.is_some();
        match (l.sources, l.emetteur, l.citation, l.lien) {
            (Some(sources), None, None, None) if !a_plat && !sources.is_empty() => Ok(Fondement(sources.into())),
            (Some(_), ..) => Err(FauteDeSource::SourcesMelees),
            (None, Some(emetteur), Some(citation), Some(lien)) => {
                let seule = SourceLue { fichier: l.fichier, emetteur, article: l.article, lien, citation, annexe: l.annexe, legifrance: l.legifrance, idcc: l.idcc, date: l.date };
                Ok(Fondement(std::sync::Arc::from([Source::try_from(seule)?])))
            }
            (None, ..) => Err(FauteDeSource::SourceIncomplete),
        }
    }
}

/// CE QU'UNE COMPAGNIE LIT DU FONDEMENT D'UNE VALEUR (`Fondement::pour_la_convention`) : les passages de sa convention,
/// ou ceux d'aucune convention (`SesTextes`) ; faute d'eux, ceux d'une autre convention (`DUneAutreConvention`), que
/// l'ecran pose en bleu (maquette validee par Leandre le 02/12/2026 : « la couleur suffit »).
#[derive(Debug, Clone, PartialEq)]
pub enum PassagesLus<'a> {
    SesTextes(Vec<&'a Source>),
    DUneAutreConvention(Vec<&'a Source>),
}

impl<'a> PassagesLus<'a> {
    /// Les passages lus, d'ou qu'ils viennent.
    pub fn sources(&self) -> &[&'a Source] {
        match self {
            PassagesLus::SesTextes(s) | PassagesLus::DUneAutreConvention(s) => s,
        }
    }
}

impl Fondement {
    pub(crate) fn de(sources: std::sync::Arc<[Source]>) -> Fondement {
        Fondement(sources)
    }

    /// Les textes qui fondent la valeur.
    pub fn sources(&self) -> Vec<&Source> {
        self.0.iter().collect()
    }

    /// Le jour que dit celui de ses textes qui en porte un.
    pub fn jour(&self) -> Option<socle::date::Jour> {
        self.0.iter().find_map(|s| s.date).map(crate::grammaire::DateDUnTexte::jour)
    }

    pub fn reunis(fondements: Vec<&Fondement>) -> Option<Fondement> {
        let (premier, autres) = fondements.split_first()?;
        if autres.iter().all(|f| f == premier) {
            return Some((*premier).clone());
        }
        let mut sources: Vec<Source> = Vec::new();
        for s in fondements.iter().flat_map(|f| f.sources()) {
            if !sources.contains(s) {
                sources.push(s.clone());
            }
        }
        Some(Fondement(sources.into()))
    }

    pub fn citations(&self) -> Vec<&str> {
        self.sources().into_iter().map(|s| &*s.citation).collect()
    }

    pub fn nombre_non_dit(&self, phrase: &str) -> Option<String> {
        let conventions: Vec<String> = self.sources().into_iter().filter_map(Source::convention).map(ToString::to_string).collect();
        let textes: Vec<&str> = self.citations().into_iter().chain(conventions.iter().map(String::as_str)).collect();
        socle::valeur_de_texte::nombre_non_dit(phrase, &textes)
    }

    /// LES TEXTES QUE LIT UNE COMPAGNIE DE LA CONVENTION `idcc` (aucune : elle n'en dit pas) : les passages de sa
    /// convention, quand le fondement en a ; sinon ceux qui ne sont d'aucune convention (la loi, le BOSS, net-entreprises) ;
    /// sinon ceux d'une autre convention, dits tels (Leandre, 02/12/2026 : « S'il y a de la bonne convention, on prend la
    /// bonne définition. C'est si jamais il n'y en a pas qu'on met du ocre avec l'autre définition pour que aucune
    /// rubrique n'ait pas de définition »). Un passage de convention est a sa convention (`Source::convention`), ou qu'il
    /// soit : un article du texte de la convention, ou un texte depose a part (un avenant). Un fondement a toujours une source : ce
    /// qu'il rend n'est jamais vide.
    pub fn pour_la_convention(&self, idcc: Option<&crate::fiche::Idcc>) -> PassagesLus<'_> {
        let sources = self.sources();
        let de_la_sienne: Vec<&Source> =
            sources.iter().copied().filter(|s| s.emetteur == Emetteur::Convention && idcc.is_some_and(|i| s.convention() == Some(i))).collect();
        if !de_la_sienne.is_empty() {
            return PassagesLus::SesTextes(de_la_sienne);
        }
        let (d_autres, d_aucune): (Vec<&Source>, Vec<&Source>) = sources.into_iter().partition(|s| s.emetteur == Emetteur::Convention);
        if !d_aucune.is_empty() {
            return PassagesLus::SesTextes(d_aucune);
        }
        PassagesLus::DUneAutreConvention(d_autres)
    }

    /// CE QU'UNE RUBRIQUE DIT A UNE COMPAGNIE DE LA CONVENTION `idcc` : les passages de sa convention, puis ceux de la loi ; faute d'eux,
    /// ceux d'une autre convention.
    pub fn de_la_convention_et_de_la_loi(&self, idcc: Option<&crate::fiche::Idcc>) -> PassagesLus<'_> {
        let (des_conventions, de_la_loi): (Vec<&Source>, Vec<&Source>) = self.sources().into_iter().partition(|s| s.emetteur == Emetteur::Convention);
        let (mut siens, autres): (Vec<&Source>, Vec<&Source>) = des_conventions.into_iter().partition(|s| idcc.is_some_and(|i| s.convention() == Some(i)));
        siens.extend(de_la_loi);
        if siens.is_empty() {
            return PassagesLus::DUneAutreConvention(autres);
        }
        PassagesLus::SesTextes(siens)
    }

    pub fn passages_du_montant(&self, montant: socle::grandeurs::MontantUnitaire) -> Vec<&Source> {
        let ecrit = socle::texte::chiffres_en_euros(montant).replace(['\u{a0}', '\u{202f}'], " ");
        let rond = ecrit.strip_suffix(",00").map(str::to_string);
        let aux_dizaines = ecrit.strip_suffix('0').filter(|e| !e.ends_with(",0") && e.len() > 1 && e.as_bytes()[e.len() - 2] == b',').map(str::to_string);
        // Un montant ne prolonge un nombre que s'il commence par un groupe de trois chiffres : « 2 007 » apres le niveau
        // « 3 » d'une ligne de grille (« 3 2 007 € ») n'est pas la fin d'un nombre, que « 3 2 007 » ne peut ecrire.
        let porte = |citation: &str, ecrit: &str| {
            let tete = ecrit.chars().take_while(char::is_ascii_digit).count();
            citation.match_indices(ecrit).any(|(i, _)| {
                let mut avant = citation[..i].chars().rev().peekable();
                let juste_avant = avant.next();
                let apres = citation[i + ecrit.len()..].chars().next();
                let colle = juste_avant.is_some_and(|c| c.is_ascii_digit() || c == ',');
                // Le groupe de chiffres avant l'espace, et ce qui le precede.
                let mut groupe: usize = 0;
                while avant.next_if(char::is_ascii_digit).is_some() {
                    groupe += 1;
                }
                let millier = tete == 3 && juste_avant == Some(' ') && (1..=3).contains(&groupe) && !avant.peek().is_some_and(|c| *c == ',' || *c == '.');
                !colle && !millier && !apres.is_some_and(|c| c.is_ascii_digit())
            })
        };
        self.sources()
            .into_iter()
            .filter(|s| s.article_dit().is_some())
            .filter(|s| {
                let citation = s.citation.replace(['\u{a0}', '\u{202f}'], " ");
                porte(&citation, &ecrit)
                    || rond.as_deref().is_some_and(|r| porte(&citation, r))
                    || aux_dizaines.as_deref().is_some_and(|d| porte(&citation, d))
            })
            .collect()
    }
}

macro_rules! regle {
    ($(#[$m:meta])* pub struct $nom:ident $(<$b:ident: $borne:path>)? { $($(#[$c:meta])* pub $champ:ident: $type:ty,)* } $(designe { $($(#[$n:meta])* pub $nomme:ident: $sorte:ty,)* })?) => {
        $(#[$m])*
        #[derive(Debug, Clone)]
        #[non_exhaustive]
        pub struct $nom $(<$b: $borne>)? {
            $($(#[$c])* pub $champ: $type,)*
            $($(pub $nomme: $sorte,)*)?
            pub source: $crate::source::Fondement,
        }

        impl<'de $(, $b: $borne)?> serde::Deserialize<'de> for $nom $(<$b>)? {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<$nom $(<$b>)?, D::Error> {
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields, bound(deserialize = ""))]
                struct Ecrite $(<$b: $borne>)? {
                    $($champ: socle::valeur_de_texte::Lue<$type>,)*
                    $($($(#[$n])* $nomme: $sorte,)*)?
                    source: $crate::source::Fondement,
                    #[serde(rename = "quoi")]
                    _quoi: Option<String>,
                }
                let e: Ecrite $(<$b>)? = serde::Deserialize::deserialize(d)?;
                $(if !socle::valeur_de_texte::ValeurDeTexte::est_dite_par(&e.$champ.0, &e.source.citations()) {
                    return Err(serde::de::Error::custom($crate::source::FauteDeSource::ValeurAbsenteDuTexte(stringify!($champ))));
                })*
                Ok($nom { $($champ: e.$champ.0,)* $($($nomme: e.$nomme,)*)? source: e.source })
            }
        }

        impl $(<$b: $borne>)? socle::valeur_de_texte::Regle for $nom $(<$b>)? $(where $($sorte: socle::valeur_de_texte::Regle,)*)? {
            fn citations(&self) -> Vec<&str> {
                self.source.citations()
            }
        }
    };
}
pub(crate) use regle;

impl socle::valeur_de_texte::Regle for Fondement {
    fn citations(&self) -> Vec<&str> {
        Fondement::citations(self)
    }
}

macro_rules! regles {
    ($(#[$m:meta])* pub enum $nom:ident { $($(#[$c:meta])* $sorte:ident($type:ty),)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $nom {
            $($(#[$c])* $sorte($type),)*
        }

        impl socle::valeur_de_texte::Regle for $nom where $($type: socle::valeur_de_texte::Regle,)* {}
    };
    ($(#[$m:meta])* pub struct $nom:ident $(<$b:ident: $borne:path>)? { $($(#[$c:meta])* pub $champ:ident: $type:ty,)* } $(designe { $($(#[$n:meta])* pub $nomme:ident: $sorte:ty,)* })?) => {
        $(#[$m])*
        #[derive(Debug, Clone, serde::Deserialize)]
        #[serde(deny_unknown_fields, bound(deserialize = ""))]
        pub struct $nom $(<$b: $borne>)? {
            $($(#[$c])* pub $champ: $type,)*
            $($($(#[$n])* pub $nomme: $sorte,)*)?
            #[serde(default, rename = "quoi", deserialize_with = "socle::forme::non_lue")]
            _quoi: socle::forme::NonLue,
        }

        impl $(<$b: $borne>)? socle::valeur_de_texte::Regle for $nom $(<$b>)? where $($type: socle::valeur_de_texte::Regle,)* $($($sorte: socle::valeur_de_texte::Regle,)*)? {}
    };
}
pub(crate) use regles;

