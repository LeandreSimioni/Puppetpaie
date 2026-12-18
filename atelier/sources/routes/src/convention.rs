//! LIRE SA CONVENTION COLLECTIVE (`convention`) : le texte que la compagnie garde dans son dossier
//! (`droit::texte_de_convention`, `config/conventions/<IDCC>.json`), mis en page, sans Internet. Une lecture : elle repond
//! toujours. Une convention absente du dossier, un fichier qui ne se lit pas, un article qu'elle ne porte pas, un passage
//! introuvable se disent par une phrase ; le reste se montre. Le passage a surligner, c'est la route qui le trouve
//! (`texte_de_convention::surligner`) : la page ne cherche rien, elle marque les endroits que la reponse nomme.
//!
//! Elle ne lit qu'un fichier et rend du texte : rien que le moteur du navigateur (la cible `wasm32-wasip1`) n'ait.
//!
//! LE FICHIER VIENT DE L'ADRESSE OU LE DEPOT PUBLIC LE SERT, au tag de la version publiee de l'installation
//! (`adresse_servie`) : celui de la convention de la fiche Employeur, pris a l'ouverture du logiciel (`tenir_a_jour`). Seule
//! la convention de la compagnie se prend (Leandre, 02/12/2026 : « on prend que la convention de la compagnie, ça sert à
//! rien de livrer plein de conventions »).

use serde::Serialize;
use socle::date::Jour;
use socle::echec::R;
use socle::forme::{PhraseMasquee, TexteDit};

use crate::catalogue::{Acte, Ecran, Fiche, Route, FORME};
use crate::declaration::{charge, cle, dit};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use droit::contexte::Contexte;
use droit::dila::Kaliarti;
use droit::fiche::Idcc;
use droit::texte_de_convention::{
    a_plat, fichier_de, nom_du_fichier, nombres, sans_casse, servi_sous, surligner, surligner_les_mots, ArticleDeLaConvention, BlocDuTexte, ElementDuPlan, EndroitDansLArticle, TexteDeLaConvention, TexteDuPlan,
    CONVENTIONS, DOSSIER_DU_DEPOT,
};

/// LE DEPOT PUBLIC, tel que GitHub le sert brut (Leandre, 02/12/2026 : « c'est mieux de la servir depuis GitHub, parce
/// que mon serveur il est pas très performant »). Il se lit par `adresse_servie` et par le lecteur des pièces scannées
/// (`importation::lecteur`).
pub(crate) const DEPOT_SERVI: socle::garde_reseau::Url = socle::garde_reseau::Url::du_moteur("https://raw.githubusercontent.com/LeandreSimioni/PuppetPaie/");

/// L'ADRESSE OU LE TEXTE DE LA CONVENTION `idcc` EST SERVI A CETTE INSTALLATION : le depot public au tag de sa version
/// publiee (`v<VERSION>`, le nom que le flux « Publier » donne a chaque Release, comme `maj::depot_de_la_version`), sous
/// `DOSSIER_DU_DEPOT` et la forme du fichier (`servi_sous`). Jamais `main` : le texte d'une convention part a « Publier »,
/// avec les donnees de calcul qui le citent, apres qu'on l'a traite (Leandre, 02/12/2026 : « il faut qu'on décide nous
/// quand la version à jour part en production, après traitement »). La compagnie le garde tel quel dans `CONVENTIONS`
/// (`tenir_a_jour`), et la page de puppetpaie.fr qui montre une convention (`atelier/site/convention/`) le prend a la
/// meme adresse, que la route `convention` lui rend : celle de la version de la demo qu'elle fait tourner.
///
/// LA VERSION EST CELLE QUE TOUT LE LOGICIEL LIT (`compagnie::maj::courante`, `logiciel/VERSION`), comme la mise a jour
/// et le filet : une copie de developpement ou un worktree porte le `logiciel/VERSION` du depot (celui de la derniere
/// version qu'on y a ecrite), et prend le texte a ce tag, qui ne le sert pas toujours (un 404 : rien a prendre). Un
/// `VERSION` qui ne se lit pas refuse, comme il refuse la mise a jour : aucune version ne s'invente.
pub(crate) fn adresse_servie(idcc: &Idcc) -> R<socle::garde_reseau::Url> {
    let version = compagnie::maj::courante(&compagnie::maj::dossier_installe()?)?;
    Ok(DEPOT_SERVI.joindre(&format!("v{}/{}/{}", version, DOSSIER_DU_DEPOT, servi_sous(idcc))))
}

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::Convention,
    geste: "Lire la convention collective, un article, un passage surligné.",
    charge: &ChargeDeLaConvention::CHARGE,
    exemple: r#"{"idcc":"3090"}"#,
    rend: "phrase (l'article ouvert, ou ce qui manque) ; phrases (l'article ou le passage introuvables) ; servi (où le texte est servi, toujours : son dossier, son nom, et son adresse quand la version se lit) ; convention : titre, source, route, plan (rubriques, textes, sections, articles : chacun son libellé, ouvert (ici, autour), la charge qui l'ouvre et l'adresse de sa page), article (texte, titre, chemin, etat, blocs, nota, surligne : les endroits du passage, nombres : les cases d'un nombre, legifrance, precedent, suivant), recherche (la case : chemin, garde, cle, libelle, valeur ; trouves, quand des mots sont cherchés : phrase, articles : libelle, dit, ouvert, charge, adresse)",
    refus: &[FORME],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 90,
    // UNE PAGE A ELLE, ouverte a cote du logiciel par son adresse (`adresse`) : aucune place ne l'appelle.
    ecran: Ecran::Lecture,
}];

/// Le chemin de la page de la convention, et son adresse, sont du texte de la convention
/// (`droit::texte_de_convention::adresse`) : un avis de la paie la garde telle qu'elle se fabrique.
pub use droit::texte_de_convention::CHEMIN;

/// LES CLES DE L'ADRESSE SONT CELLES DE LA CHARGE (`cle!`) : une charge qui change ses champs sans elles ne compile pas.
const _: () = {
    const fn egales(a: &str, b: &str) -> bool {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        if a.len() != b.len() {
            return false;
        }
        let mut i = 0;
        while i < a.len() {
            if a[i] != b[i] {
                return false;
            }
            i += 1;
        }
        true
    }
    let [idcc, article, passage, cherche] = droit::texte_de_convention::CLES_DE_L_ADRESSE;
    assert!(egales(cle!(ChargeDeLaConvention, idcc), idcc));
    assert!(egales(cle!(ChargeDeLaConvention, article), article));
    assert!(egales(cle!(ChargeDeLaConvention, passage), passage));
    assert!(egales(cle!(ChargeDeLaConvention, cherche), cherche));
};

charge! {
    /// La charge : la convention, et, s'il le faut, l'article a ouvrir, le passage a surligner et les mots a chercher.
    #[derive(Debug)]
    struct ChargeDeLaConvention {
        idcc: Idcc = dit("Convention (IDCC)", "l'IDCC de la convention, 3090 par exemple"),
        article: Option<Kaliarti> = dit("Article", "l'identifiant KALIARTI de l'article à ouvrir ; sans lui, le premier du plan"),
        passage: Option<TexteDit> = dit("Passage", "un texte exact de l'article, à surligner"),
        cherche: Option<TexteDit> = dit("Chercher", "des mots à chercher dans les articles de la convention, majuscules et minuscules confondues"),
    }
}

/// Ce que la route rend : sa phrase, ce qui ne s'est pas trouve, et la convention montree quand le dossier la porte.
#[derive(Debug, Serialize)]
struct LaConvention {
    phrase: Phrase,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    phrases: Vec<Phrase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    convention: Option<ConventionMontree>,
    /// Ou le texte est servi, et ou il se pose dans la compagnie : rendu a chaque fois.
    servi: TexteServi,
}

/// LE TEXTE D'UNE CONVENTION, LA OU IL EST SERVI (`adresse_servie`) ET LA OU IL SE POSE dans la
/// compagnie : son dossier (`CONVENTIONS`) et son nom. La page de puppetpaie.fr qui montre une convention le prend
/// ainsi, sans ecrire ni l'adresse ni le dossier.
#[derive(Debug, Serialize)]
struct TexteServi {
    /// Vide quand la version installee ne se lit pas (la cause va au diagnostic) : le texte pose se montre quand meme.
    #[serde(skip_serializing_if = "Option::is_none")]
    adresse: Option<String>,
    dossier: String,
    nom: String,
}

impl Dite for LaConvention {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LA CONVENTION TELLE QU'ON LA LIT : son titre, d'ou vient son texte et ce qu'il garde, la route qui ouvre un autre
/// article (chaque lien porte sa charge), le plan et l'article ouvert.
#[derive(Debug, Serialize)]
struct ConventionMontree {
    titre: String,
    source: Phrase,
    route: Route,
    plan: Vec<RubriqueMontree>,
    article: ArticleMontre,
    recherche: Recherche,
}

/// LA RECHERCHE DANS LA CONVENTION : la case ou l'on tape les mots (sa cle dans la charge, `cle`, son libelle, ce qu'on y
/// a tape : `valeur`), ce qu'elle garde de la page en cherchant (`garde` : la convention et l'article ouvert, sous les
/// cles de la charge) et le chemin de la page ou elle les envoie (`chemin`) ; puis ce qu'elle a trouve.
#[derive(Debug, Serialize)]
struct Recherche {
    chemin: &'static str,
    garde: VersLArticle,
    cle: &'static str,
    libelle: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    valeur: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trouves: Option<Trouves>,
}

/// Ce que la recherche a trouve : sa phrase, et les articles que le plan montre qui portent les mots, du plus recent au
/// plus ancien.
#[derive(Debug, Serialize)]
struct Trouves {
    phrase: Phrase,
    articles: Vec<ArticleTrouve>,
}

/// Un article trouve : son libelle (celui du plan), le texte qui le porte et ses dates (`dit`), s'il est ouvert, la charge
/// qui l'ouvre et l'adresse de sa page (la recherche y reste).
#[derive(Debug, Serialize)]
struct ArticleTrouve {
    libelle: String,
    dit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ouvert: Option<Ouvert>,
    charge: VersLArticle,
    adresse: String,
}

/// Ce qui ouvre un article : la charge de la route `convention`.
#[derive(Debug, Clone, Serialize)]
struct VersLArticle {
    idcc: Idcc,
    article: Kaliarti,
}

/// Un lien vers un article : ce qu'il montre, la charge qui l'ouvre, et l'adresse de la page qui le montre (`adresse`).
#[derive(Debug, Serialize)]
struct LienDArticle {
    libelle: String,
    charge: VersLArticle,
    adresse: String,
}

/// OU L'ON EST DANS LE PLAN : l'article ouvert (`ici`), ou ce qui le porte (`autour` : son texte, ses sections).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Ouvert {
    Ici,
    Autour,
}

#[derive(Debug, Serialize)]
struct RubriqueMontree {
    titre: String,
    textes: Vec<TexteMontre>,
}

/// Un texte du plan : son titre, ce qu'il est (sa nature, sa signature, son etat), s'il porte l'article ouvert, et ce
/// qu'il porte.
#[derive(Debug, Serialize)]
struct TexteMontre {
    titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ouvert: Option<Ouvert>,
    contenu: Vec<ElementMontre>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum ElementMontre {
    Section(SectionMontree),
    Article(ArticleDuPlan),
}

#[derive(Debug, Serialize)]
struct SectionMontree {
    titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ouvert: Option<Ouvert>,
    contenu: Vec<ElementMontre>,
}

#[derive(Debug, Serialize)]
struct ArticleDuPlan {
    libelle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    ouvert: Option<Ouvert>,
    charge: VersLArticle,
    adresse: String,
}

/// Un lien hors du logiciel : ce qu'il montre, et son adresse.
#[derive(Debug, Serialize)]
struct LienMontre {
    libelle: &'static str,
    adresse: String,
}

/// L'ARTICLE OUVERT : le titre du texte d'ou il vient, son titre, ses titres de sections, son etat et ses dates en une
/// ligne, son contenu et sa note en blocs, les endroits du passage surligne, et les liens du bas.
#[derive(Debug, Serialize)]
struct ArticleMontre {
    texte: String,
    titre: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    chemin: Vec<String>,
    etat: String,
    blocs: Vec<BlocDuTexte>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    nota: Vec<BlocDuTexte>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    surligne: Vec<EndroitDansLArticle>,
    /// Les cases qui ne portent qu'un nombre : alignees a droite, en chiffres de meme largeur.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    nombres: Vec<EndroitDansLArticle>,
    legifrance: LienMontre,
    #[serde(skip_serializing_if = "Option::is_none")]
    precedent: Option<LienDArticle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suivant: Option<LienDArticle>,
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::Convention => en_json(convention(porte.ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// UN ARTICLE A SA PLACE DANS LE PLAN : le texte qui le porte, et les titres des sections qui le portent, du plus large au
/// plus proche (une section sans titre n'en a pas a dire).
struct ALaPlace<'t> {
    texte: &'t TexteDuPlan,
    sections: Vec<&'t str>,
    article: &'t ArticleDeLaConvention,
}

impl ALaPlace<'_> {
    /// Ce qui le porte au plus pres : sa section titree, sinon son texte (`nom_du_texte`).
    fn porte_par(&self) -> String {
        match self.sections.last() {
            Some(s) => s.to_string(),
            None => nom_du_texte(self.texte),
        }
    }
}

/// Les articles du texte de la convention, chacun a sa place, dans l'ordre du plan lu de haut en bas : l'ordre des liens
/// precedent et suivant.
fn a_leur_place(t: &TexteDeLaConvention) -> Vec<ALaPlace<'_>> {
    fn dans<'t>(texte: &'t TexteDuPlan, sections: &mut Vec<&'t str>, contenu: &'t [ElementDuPlan], out: &mut Vec<ALaPlace<'t>>) {
        for e in contenu {
            match e {
                ElementDuPlan::Article(article) => out.push(ALaPlace { texte, sections: sections.clone(), article }),
                ElementDuPlan::Section(s) => match &s.titre {
                    Some(t) => {
                        sections.push(t);
                        dans(texte, sections, &s.contenu, out);
                        sections.pop();
                    }
                    None => dans(texte, sections, &s.contenu, out),
                },
            }
        }
    }
    let mut out = Vec::new();
    for texte in t.plan.iter().flat_map(|r| r.textes.iter()) {
        dans(texte, &mut Vec::new(), &texte.contenu, &mut out);
    }
    out
}

/// Le nom court d'un texte, tel que sa version le donne, sinon son titre entier.
fn nom_du_texte(t: &TexteDuPlan) -> String {
    match &t.titre_court {
        Some(c) => c.clone(),
        None => t.titre.clone(),
    }
}

/// Ce qu'un article s'appelle dans le plan : son numero, sinon son titre, sinon ce qui le porte (`porte_par`) ; une
/// version finie dit jusqu'a quand elle a valu.
fn libelle(a: &ArticleDeLaConvention, porte_par: String) -> String {
    let nom = match (&a.num, &a.titre) {
        (Some(_), _) | (None, None) => nom_court(a, porte_par),
        (None, Some(t)) => t.clone(),
    };
    jusqu_a(a, nom)
}

/// Son nom court, celui de la phrase : son numero, sans son titre ; sans numero (les articles d'un avenant de salaires,
/// un par annexe), ce qui le porte, tel que la DILA le nomme (« Annexe 4 »).
fn nom_court(a: &ArticleDeLaConvention, porte_par: String) -> String {
    match &a.num {
        Some(n) => format!("Article {}", n),
        None => porte_par,
    }
}

/// `nom`, et la fin d'une version finie.
fn jusqu_a(a: &ArticleDeLaConvention, nom: String) -> String {
    match a.fin {
        Some(f) => format!("{} (jusqu'au {})", nom, f.jj_mm_aaaa()),
        None => nom,
    }
}

/// « En vigueur, étendu · depuis le 01/09/2025 · KALIARTI000053721755 » : l'etat, les dates et l'identifiant, ce que
/// l'article en dit.
fn etat_dit(a: &ArticleDeLaConvention) -> String {
    let jour = |j: Option<Jour>, mot: &str| j.map(|j| format!("{} {}", mot, j.jj_mm_aaaa()));
    [a.etat.map(|e| e.libelle().to_string()), jour(a.debut, "depuis le"), jour(a.fin, "jusqu'au"), Some(a.id.to_string())].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// Ce que le plan dit d'un texte : sa nature, le jour de sa signature, son etat.
fn texte_dit(t: &TexteDuPlan) -> Option<String> {
    let v: Vec<String> = [t.nature.clone(), t.signe_le.map(|j| format!("signé le {}", j.jj_mm_aaaa())), t.etat.map(|e| e.libelle().to_string())].into_iter().flatten().collect();
    if v.is_empty() {
        None
    } else {
        Some(v.join(" · "))
    }
}

/// L'element du plan porte-t-il l'article `id` ?
fn porte(e: &ElementDuPlan, id: &Kaliarti) -> bool {
    match e {
        ElementDuPlan::Article(a) => &a.id == id,
        ElementDuPlan::Section(s) => s.contenu.iter().any(|x| porte(x, id)),
    }
}

/// Le plan tel qu'on le montre : chaque article, son libelle et sa charge ; l'article ouvert et ce qui le porte, marques.
/// Le fichier porte toutes les versions de chaque article ; le plan montre celles en vigueur, celles finies depuis
/// `depuis` (douze mois avant aujourd'hui), et l'article ouvert, quelle que soit sa fin : un lien qui cite un article fini
/// l'ouvre toujours, a sa place.
/// L'article `a` est-il en vigueur, ou fini depuis `depuis` ? Sa fin seule en decide.
fn en_vigueur_depuis(a: &ArticleDeLaConvention, depuis: Jour) -> bool {
    a.fin.is_none_or(|f| f >= depuis)
}

struct Montrer<'t> {
    texte: &'t TexteDeLaConvention,
    ouvert: &'t Kaliarti,
    depuis: Jour,
    /// Les mots cherches : chaque lien les garde, et la recherche reste a l'article qu'il ouvre.
    cherche: Option<&'t TexteDit>,
}

impl Montrer<'_> {
    /// Le plan montre-t-il l'article `a` ? Sa fin seule en decide, pas son etat (la base ecrit « en vigueur » a des
    /// versions finies : KALIARTI000048162263 de la 1285, fini le 01/07/2025).
    fn montre(&self, a: &ArticleDeLaConvention) -> bool {
        en_vigueur_depuis(a, self.depuis) || &a.id == self.ouvert
    }

    fn vers(&self, id: &Kaliarti) -> VersLArticle {
        VersLArticle { idcc: self.texte.idcc.clone(), article: id.clone() }
    }

    fn adresse_de(&self, id: &Kaliarti) -> String {
        droit::texte_de_convention::adresse(&self.texte.idcc, Some(id), None, self.cherche)
    }

    fn autour(&self, oui: bool) -> Option<Ouvert> {
        if oui {
            Some(Ouvert::Autour)
        } else {
            None
        }
    }

    /// Ce que porte un texte ou une section ; `porte_par` : son titre, qui nomme un article sans numero ni titre. Une
    /// section sans titre n'a rien a montrer d'elle-meme : ce qu'elle porte se montre a sa place, nomme par ce qui la porte.
    /// Un article que le plan ne montre pas (`montre`) n'y est pas ; une section qui n'a plus rien a montrer non plus.
    fn elements(&self, contenu: &[ElementDuPlan], porte_par: &str) -> Vec<ElementMontre> {
        contenu
            .iter()
            .flat_map(|e| match e {
                ElementDuPlan::Section(s) => match &s.titre {
                    Some(t) => {
                        let dedans = self.elements(&s.contenu, t);
                        if dedans.is_empty() {
                            Vec::new()
                        } else {
                            vec![ElementMontre::Section(SectionMontree { titre: t.clone(), ouvert: self.autour(porte(e, self.ouvert)), contenu: dedans })]
                        }
                    }
                    None => self.elements(&s.contenu, porte_par),
                },
                ElementDuPlan::Article(a) if !self.montre(a) => Vec::new(),
                ElementDuPlan::Article(a) => vec![ElementMontre::Article(ArticleDuPlan {
                    libelle: libelle(a, porte_par.to_string()),
                    ouvert: if &a.id == self.ouvert { Some(Ouvert::Ici) } else { None },
                    charge: self.vers(&a.id),
                    adresse: self.adresse_de(&a.id),
                })],
            })
            .collect()
    }

    /// LA RECHERCHE : sa case, et, quand des mots sont cherches, les articles que le plan montre qui les portent (dans
    /// leur titre ou leur texte, majuscules et minuscules confondues, les blancs comme `surligner` les compte), du plus
    /// recent au plus ancien.
    fn recherche(&self, places: &[ALaPlace]) -> Recherche {
        let trouves = self.cherche.map(|m| (m, sans_casse(&m.to_string()))).filter(|(_, m)| !m.is_empty()).map(|(dits, m)| {
            let porte = |a: &ArticleDeLaConvention| a.titre.as_deref().is_some_and(|t| sans_casse(t).contains(&m)) || sans_casse(&a_plat(&a.blocs)).contains(&m);
            let mut t: Vec<&ALaPlace> = places.iter().filter(|p| self.montre(p.article) && porte(p.article)).collect();
            t.sort_by(|a, b| b.article.debut.cmp(&a.article.debut));
            let phrase = match t.len() {
                0 => socle::phrase!("Aucun article ne porte « {} ».", dits),
                1 => socle::phrase!("1 article porte « {} ».", dits),
                n => socle::phrase!("{} articles portent « {} ».", n, dits),
            };
            let articles = t
                .iter()
                .map(|p| ArticleTrouve {
                    libelle: libelle(p.article, p.porte_par()),
                    dit: [Some(nom_du_texte(p.texte)), p.article.debut.map(|j| format!("depuis le {}", j.jj_mm_aaaa()))].into_iter().flatten().collect::<Vec<_>>().join(" · "),
                    ouvert: if &p.article.id == self.ouvert { Some(Ouvert::Ici) } else { None },
                    charge: self.vers(&p.article.id),
                    adresse: self.adresse_de(&p.article.id),
                })
                .collect();
            Trouves { phrase, articles }
        });
        Recherche {
            chemin: CHEMIN,
            garde: self.vers(self.ouvert),
            cle: cle!(ChargeDeLaConvention, cherche),
            libelle: "Chercher dans la convention",
            valeur: self.cherche.map(|m| m.to_string()),
            trouves,
        }
    }

    /// Le plan montre : un texte qui n'a rien a montrer n'y est pas, une rubrique sans texte non plus.
    fn plan(&self) -> Vec<RubriqueMontree> {
        self.texte
            .plan
            .iter()
            .map(|r| RubriqueMontree {
                titre: r.titre.clone(),
                textes: r
                    .textes
                    .iter()
                    .map(|t| TexteMontre {
                        titre: t.titre.clone(),
                        dit: texte_dit(t),
                        ouvert: self.autour(t.contenu.iter().any(|e| porte(e, self.ouvert))),
                        contenu: self.elements(&t.contenu, &nom_du_texte(t)),
                    })
                    .filter(|t| !t.contenu.is_empty())
                    .collect(),
            })
            .filter(|r| !r.textes.is_empty())
            .collect()
    }
}

// ------------------------------------------------------------------ le texte servi, tenu a jour

/// L'attente d'une reponse de l'adresse ou le texte est servi : la connexion, et chaque silence de la lecture.
const ATTENTE_DU_TEXTE_SERVI: std::time::Duration = std::time::Duration::from_secs(10);

/// TOUT LE TELECHARGEMENT DU TEXTE SERVI, au plus : l'ouverture l'attend avant de rendre la main. Le texte d'une
/// convention fait quelques centaines de kilo-octets compresses en route : quelques secondes sur une ligne lente ; au-dela
/// de trente, le reseau ne sert pas, et l'ouverture suivante reessaie plutot que de faire attendre la compagnie.
const DUREE_DU_TEXTE_SERVI: std::time::Duration = std::time::Duration::from_secs(30);

/// LE TEXTE DE LA CONVENTION `idcc`, TENU A JOUR dans le dossier de la compagnie de racine `racine` depuis l'adresse ou il
/// est servi (`adresse_servie` : au tag de la version installee). Il ne change donc qu'avec la version : le passage de la
/// semaine (`.github/workflows/conventions.yml`) propose le texte neuf en PR sur `main`, qui part a la publication
/// suivante ; une installation a jour le prend a son ouverture suivante. Le fichier servi se telecharge en entier, compresse en route (`Accept-Encoding: gzip`,
/// que `envois::transport::envoyer` demande et que GitHub honore), une fois par ouverture du logiciel : le comparer sans
/// le telecharger demanderait de garder a cote ce que le serveur en dit (son `ETag`), un fichier de plus dans la
/// compagnie. Il se lit d'abord par sa forme stricte (`TexteDeLaConvention`) et doit porter la convention demandee : un
/// fichier qui ne se lit pas ne remplace rien. Identique a celui du dossier, rien ne s'ecrit ; absent ou different (celui
/// d'une ancienne forme, `FORME_SERVIE`, compris), il prend sa place, tel que servi. Une convention que l'adresse ne sert
/// pas (404 : le depot ne la suit pas) n'a rien a prendre : rien, ni phrase ni incident.
///
/// SEULE UNE COMPAGNIE DU MONDE REEL va au reseau : l'ouverture, son seul appelant, ne l'appelle que pour elle
/// (`bridage::branchement` : `Monde`) ; ni une fictive livree, ni une fictive ajoutee (le « + » d'un logiciel bride, la
/// compagnie d'un scenario rejoue), ni la demo.
///
/// RIEN NE SE REFUSE, RIEN NE BLOQUE : sans le fichier servi (injoignable, delai depasse, tout statut hors 2xx autre que
/// 404, un corps qui n'est pas du JSON), la phrase rendue le dit (« Texte de la convention 3090 : réseau injoignable. »,
/// que l'ouverture range avec ce qui n'a pas repondu, `trier_hors_ligne`, par ses mots « réseau injoignable »), l'adresse
/// et la cause vont au diagnostic, et l'ouverture suivante reessaie ; un JSON recu qui n'est pas le texte de cette
/// convention (une autre forme, une autre convention, aucun article), une version installee qui ne se lit pas
/// (`adresse_servie`) ou le disque qui refuse est un incident silencieux pour l'editeur, et ne rend rien.
pub(crate) fn tenir_a_jour(racine: &std::path::Path, idcc: &Idcc) -> Option<String> {
    match prendre_le_texte_servi(racine, idcc) {
        Ok(()) => None,
        Err(e) if e.classe == Some(socle::echec::Classe::Reseau) => Some(format!("Texte de la convention {} : {}", idcc, e.phrase.dite_ici())),
        Err(e) => {
            noter_le_texte_qui_ne_se_pose_pas(racine, idcc, "servi", &e);
            None
        }
    }
}

/// Le texte `quel` (« servi », « envoyé ») de la convention `idcc` ne se pose pas : un incident silencieux pour l'editeur,
/// rien a l'ecran (la compagnie n'y peut rien) ; un journal qui refuse la note va au diagnostic.
pub(crate) fn noter_le_texte_qui_ne_se_pose_pas(racine: &std::path::Path, idcc: &Idcc, quel: &'static str, e: &socle::echec::Echec) {
    let resume = socle::cite!(
        "Le texte {} de la convention {} ne se pose pas dans le dossier de la compagnie : {}",
        socle::forme::Mot(quel),
        idcc,
        e.phrase.clone()
    )
    .masquee();
    let ou = format!("convention/texte-{}", quel);
    let quoi = format!("texte {} qui ne se pose pas", quel);
    let trace = compagnie::diagnostic::trace_du_refus(racine, Some(&e.ne), None);
    let note = compagnie::incidents::Note {
        nature: compagnie::incidents::LOGICIEL,
        resume: &resume,
        ou: &ou,
        quoi: &quoi,
        detail: socle::masque::DetailMasque::de(idcc),
        charge: None,
        trace: trace.as_deref(),
        sans_contexte: true,
    };
    if let Err(n) = compagnie::incidents::noter(racine, &note) {
        compagnie::diagnostic::noter_moteur(resume.puis_mots(" ; il ne se note pas au journal des incidents : ").puis(n.phrase.masquee()));
    }
}

/// LE TEXTE QUE LE LOGICIEL ENVOIE de la convention `idcc` (`texte_de_convention::ENVOYEES`, `envoye_sous` dans le dossier
/// des donnees livrees), pose dans le dossier de la compagnie de racine `racine` quand il y manque ou qu'il en differe : a
/// chaque ouverture, pour toute compagnie, fictive et demo comprises, sans reseau. Une fictive suit ainsi chaque mise a
/// jour, et un fichier d'une ancienne forme (`FORME_SERVIE`) se remplace des la premiere ouverture qui la suit. Une
/// compagnie du monde reel n'y voit rien : a une meme version, le texte envoye et le texte servi sont le meme (l'atelier
/// les ecrit ensemble, un test de structure le tient), et `tenir_a_jour`, qui suit, n'ecrit rien. Une convention que le
/// logiciel n'envoie pas n'a rien a poser. Le texte envoye se lit d'abord par sa forme stricte et doit porter la
/// convention et un article : sinon, rien ne se pose, et l'erreur remonte (l'ouverture en fait un incident).
pub(crate) fn poser_le_texte_envoye(racine: &std::path::Path, idcc: &Idcc) -> R<()> {
    use droit::texte_de_convention::{envoye_sous, ENVOYEES};
    if !ENVOYEES.contains(idcc) {
        return Ok(());
    }
    let envoye = envoye_sous(&socle::fichiers::dossier_du_code(), idcc);
    let octets = octets_envoyes(&envoye)?.ok_or_else(|| socle::echec::du_disque(&envoye, &std::io::Error::from(std::io::ErrorKind::NotFound)))?;
    let chemin = fichier_de(racine, idcc)?;
    match socle::fichiers::octets(&chemin) {
        Ok(garde) if garde == octets => return Ok(()),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(socle::echec::du_disque(&chemin, &e)),
    }
    texte_envoye_lu(&octets, &envoye, idcc)?;
    socle::ecriture::ecrire_octets_sur_le_disque(&chemin, &octets)
}

/// LE TEXTE QUE LE LOGICIEL ENVOIE de la convention `idcc` (`envoye_sous` dans le dossier des donnees livrees), lu ; aucun
/// quand le logiciel n'envoie pas son texte (`ENVOYEES`, la seule liste qui le dit). Une convention envoyee dont le
/// fichier manque est une installation abimee : l'erreur remonte, comme pour `poser_le_texte_envoye`.
pub(crate) fn texte_envoye(idcc: &Idcc) -> R<Option<TexteDeLaConvention>> {
    use droit::texte_de_convention::{envoye_sous, ENVOYEES};
    if !ENVOYEES.contains(idcc) {
        return Ok(None);
    }
    let envoye = envoye_sous(&socle::fichiers::dossier_du_code(), idcc);
    let octets = octets_envoyes(&envoye)?.ok_or_else(|| socle::echec::du_disque(&envoye, &std::io::Error::from(std::io::ErrorKind::NotFound)))?;
    Ok(Some(texte_envoye_lu(&octets, &envoye, idcc)?))
}

/// Les octets du texte envoye `envoye`, decompresses ; aucun s'il n'est pas la.
fn octets_envoyes(envoye: &std::path::Path) -> R<Option<Vec<u8>>> {
    use std::io::Read as _;
    let compresse = match socle::fichiers::octets(envoye) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(socle::echec::du_disque(envoye, &e)),
    };
    let mut octets = Vec::new();
    flate2::read::GzDecoder::new(compresse.as_slice()).read_to_end(&mut octets).map_err(|e| socle::echec::du_disque(envoye, &e))?;
    Ok(Some(octets))
}

/// Le texte envoye `envoye`, ses octets `octets`, lu par sa forme stricte : il doit porter la convention `idcc` et un
/// article.
fn texte_envoye_lu(octets: &[u8], envoye: &std::path::Path, idcc: &Idcc) -> R<TexteDeLaConvention> {
    let texte = std::str::from_utf8(octets).map_err(|e| socle::echec::au_chemin(socle::cite!("Ce n'est pas du texte ({}).", e), envoye))?;
    let lu: TexteDeLaConvention = socle::forme::lire_texte(texte, "Le texte envoyé de la convention ne se lit pas.")?;
    if lu.idcc != *idcc {
        return Err(socle::echec::au_chemin(socle::cite!("Il porte la convention {}, pas la {}.", lu.idcc, idcc), envoye));
    }
    if !lu.porte_un_article() {
        return Err(socle::echec::au_chemin("Il ne porte aucun article.", envoye));
    }
    Ok(lu)
}

/// Le texte servi de la convention `idcc`, pris et pose (`tenir_a_jour`) ; l'echec du reseau porte la classe `Reseau`.
fn prendre_le_texte_servi(racine: &std::path::Path, idcc: &Idcc) -> R<()> {
    use envois::transport::{envoyer, Panne, Requete};
    use socle::echec::Classe;
    let url = adresse_servie(idcc)?;
    // La phrase dit ce que la compagnie a a savoir ; l'adresse et la cause vont au diagnostic.
    let injoignable = |pourquoi: PhraseMasquee| {
        compagnie::diagnostic::noter_moteur(socle::cite!("Texte de la convention {} : {} ne répond pas (", idcc, &url).masquee().puis(pourquoi).puis_mots(")."));
        socle::echec::erreur(Classe::Reseau, "réseau injoignable.")
    };
    let requete = Requete { total: Some(DUREE_DU_TEXTE_SERVI), ..Requete::get(&url, ATTENTE_DU_TEXTE_SERVI) };
    // CE QUI N'EST PAS LE FICHIER SERVI EST UNE PANNE DU RESEAU, jamais un incident : un statut hors 2xx (un mandataire qui
    // demande a s'identifier, un portail captif, un serveur en panne), une panne du transport, un corps qui n'est pas du
    // JSON (la page HTML d'un portail captif, un corps coupe en route). Seul un 404 dit que le depot ne sert pas cette
    // convention : rien a prendre.
    let octets = match envoyer(&requete) {
        Ok((octets, _)) => octets,
        Err(Panne::Statut { code, .. }) => match code.as_u16() {
            404 => return Ok(()),
            _ => return Err(injoignable(socle::cite!("HTTP {}", code.as_u16()).masquee())),
        },
        Err(Panne::Reseau(r)) => return Err(injoignable(PhraseMasquee::du_texte(&r))),
        Err(Panne::Brute(e)) => return Err(injoignable(e.phrase.masquee())),
    };
    let texte = match std::str::from_utf8(&octets) {
        Ok(t) => t,
        Err(e) => return Err(injoignable(PhraseMasquee::mots("ce n'est pas du texte : ").puis(PhraseMasquee::de_l_erreur(&e)))),
    };
    if let Err(e) = socle::forme::lire_texte::<serde::de::IgnoredAny>(texte, "Ce n'est pas du JSON.") {
        return Err(injoignable(e.phrase.masquee()));
    }
    // UN JSON RECU QUI N'EST PAS LE TEXTE DE CETTE CONVENTION est un incident : une autre forme, une autre convention, un
    // plan sans article. Il ne remplace rien : un fichier vide n'ecrase jamais un bon texte.
    let lu: TexteDeLaConvention = socle::forme::lire_texte(texte, "Le texte servi de la convention ne se lit pas.")?;
    if lu.idcc != *idcc {
        return Err(socle::refus!("{} porte la convention {}, pas la {} : il ne remplace rien.", url, lu.idcc, idcc));
    }
    if !lu.porte_un_article() {
        return Err(socle::refus!("{} ne porte aucun article : il ne remplace rien.", url));
    }
    let chemin = fichier_de(racine, idcc)?;
    match socle::fichiers::texte(&chemin) {
        Ok(garde) if garde == texte => return Ok(()),
        Ok(_) => {}
        // Un fichier garde qui n'est pas du texte (`InvalidData`) est remplace comme un fichier different.
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData) => {}
        Err(e) => return Err(socle::echec::du_disque(&chemin, &e)),
    }
    socle::ecriture::ecrire_octets_sur_le_disque(&chemin, &octets)
}

/// `convention` : la convention du dossier, l'article demande (le premier du plan sans lui), le passage surligne.
fn convention(ctx: &Contexte, c: ChargeDeLaConvention) -> R<LaConvention> {
    // OU LE TEXTE EST SERVI, rendu a chaque fois : la page de puppetpaie.fr montre toujours le texte servi a la version
    // qu'elle fait tourner. C'est une lecture : une adresse qui ne se forme pas ne ferme pas le texte deja pose.
    let adresse = match adresse_servie(&c.idcc) {
        Ok(u) => Some(u.to_string()),
        Err(e) => {
            compagnie::diagnostic::noter_moteur(socle::cite!("L'adresse du texte servi de la convention {} ne se forme pas : ", &c.idcc).masquee().puis(e.en_lignes_masquees()));
            None
        }
    };
    let servi = TexteServi { adresse, dossier: CONVENTIONS.to_string(), nom: nom_du_fichier(&c.idcc)?.to_string() };
    let chemin = fichier_de(&ctx.racine, &c.idcc)?;
    // UN FICHIER ABSENT ET UN FICHIER QUI NE SE LIT PAS SONT DEUX CHOSES, chacune sa phrase : c'est une lecture, elle
    // repond toujours. Celui qui ne se lit pas (une ancienne forme, `FORME_SERVIE`) n'est pas « absent » : la cause va au
    // diagnostic, et l'ouverture du logiciel le remplace par le texte servi (`tenir_a_jour`).
    let texte = if chemin.is_file() {
        match socle::forme::lire_fichier::<TexteDeLaConvention>(&chemin, "Le texte de la convention ne se lit pas") {
            Ok(t) => t,
            Err(e) => {
                compagnie::diagnostic::noter_moteur(socle::cite!("Le texte de la convention {} ne se lit pas : ", &c.idcc).masquee().puis(e.en_lignes_masquees()));
                return Ok(LaConvention {
                    phrase: socle::phrase!("Le texte de la convention {} ne se lit pas dans cette version.", c.idcc),
                    phrases: Vec::new(),
                    convention: None,
                    servi,
                });
            }
        }
    } else {
        return Ok(LaConvention {
            phrase: socle::phrase!("Le texte de la convention {} n'est pas dans le dossier.", c.idcc),
            phrases: Vec::new(),
            convention: None,
            servi,
        });
    };
    let places = a_leur_place(&texte);
    let depuis = ctx.aujourdhui.avant(socle::date::Duree::mois(12))?;
    // Le premier article que le plan montre (`Montrer::montre`) ; un texte dont aucun article n'est en vigueur ni fini
    // depuis douze mois ouvre son premier article.
    let premier = match places.iter().position(|p| en_vigueur_depuis(p.article, depuis)) {
        Some(i) => i,
        None => 0,
    };
    let mut phrases = Vec::new();
    let rang = match &c.article {
        None => premier,
        Some(id) => match places.iter().position(|p| &p.article.id == id) {
            Some(i) => i,
            None => {
                phrases.push(socle::phrase!("L'article {} n'est pas dans le texte de la convention : voici le premier.", id));
                premier
            }
        },
    };
    let Some(ici) = places.get(rang) else {
        return Ok(LaConvention { phrase: socle::phrase!("Le texte de la convention {} ne porte aucun article.", c.idcc), phrases, convention: None, servi });
    };
    let a = ici.article;
    let surligne = match (&c.passage, &c.cherche) {
        (None, None) => Vec::new(),
        // Les mots cherches se marquent la ou l'article les porte ; ailleurs (son titre seul), rien ne se dit.
        (None, Some(m)) => surligner_les_mots(&a.blocs, &m.to_string()),
        (Some(p), _) => {
            let s = surligner(&a.blocs, p);
            if s.is_empty() {
                phrases.push(Phrase::fixe("Ce passage n'est pas dans l'article : rien n'est surligné."));
            }
            s
        }
    };
    let montrer = Montrer { texte: &texte, ouvert: &a.id, depuis, cherche: c.cherche.as_ref() };
    // L'article precedent et le suivant, parmi ceux que le plan montre : l'ouvert y est toujours.
    let montres: Vec<&ALaPlace> = places.iter().filter(|p| montrer.montre(p.article)).collect();
    let ici_parmi = montres.iter().position(|p| p.article.id == a.id);
    let voisin = |i: Option<usize>, mot: &str| {
        i.and_then(|i| montres.get(i)).map(|v| LienDArticle { libelle: mot.to_string(), charge: montrer.vers(&v.article.id), adresse: montrer.adresse_de(&v.article.id) })
    };
    let nom = jusqu_a(a, nom_court(a, ici.porte_par()));
    let article = ArticleMontre {
        texte: ici.texte.titre.clone(),
        titre: match &a.titre {
            Some(t) => format!("{} · {}", nom, t),
            None => nom.clone(),
        },
        chemin: ici.sections.iter().map(|s| s.to_string()).collect(),
        etat: etat_dit(a),
        blocs: a.blocs.clone(),
        nota: a.nota.clone(),
        surligne,
        nombres: nombres(&a.blocs),
        legifrance: LienMontre { libelle: "Voir sur Légifrance ↗", adresse: format!("https://www.legifrance.gouv.fr/conv_coll/id/{}", a.id) },
        precedent: voisin(ici_parmi.and_then(|i| i.checked_sub(1)), "← article précédent"),
        suivant: voisin(ici_parmi.map(|i| i + 1), "article suivant →"),
    };
    let phrase = socle::phrase!("{} · convention {}.", nom, texte.idcc);
    // « depuis le » dit ce que le plan montre : les articles finis dans les douze mois avant aujourd'hui (`Montrer::montre`).
    let source = socle::phrase!(
        "{} Articles en vigueur, et ceux qui l'ont été depuis le {} ; texte posé le {}.",
        texte.source,
        montrer.depuis.jj_mm_aaaa(),
        texte.fabrique_le.jj_mm_aaaa()
    );
    let montree = ConventionMontree { titre: texte.titre.clone(), source, route: Route::Convention, plan: montrer.plan(), article, recherche: montrer.recherche(&places) };
    Ok(LaConvention { phrase, phrases, convention: Some(montree), servi })
}
