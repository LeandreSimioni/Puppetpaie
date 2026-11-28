//! LIRE SA CONVENTION COLLECTIVE (`convention`) : le texte que la compagnie garde dans son dossier
//! (`droit::texte_de_convention`, `config/conventions/<IDCC>.json`), mis en page, sans Internet. Une lecture : elle repond
//! toujours. Une convention absente du dossier, un fichier qui ne se lit pas, un article qu'elle ne porte pas, un passage
//! introuvable se disent par une phrase ; le reste se montre. Le passage a surligner, c'est la route qui le trouve
//! (`texte_de_convention::surligner`) : la page ne cherche rien, elle marque les endroits que la reponse nomme.
//!
//! Elle ne lit qu'un fichier et rend du texte : rien que le moteur du navigateur (la cible `wasm32-wasip1`) n'ait.

use serde::Serialize;
use socle::date::Jour;
use socle::echec::R;
use socle::forme::TexteDit;

use crate::catalogue::{Acte, Ecran, Fiche, Route, FORME};
use crate::declaration::{charge, cle, dit};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use droit::contexte::Contexte;
use droit::dila::IdDila;
use droit::fiche::Idcc;
use droit::texte_de_convention::{
    fichier_de, nombres, surligner, ArticleDeLaConvention, BlocDuTexte, ElementDuPlan, EndroitDansLArticle, SectionDuPlan, TexteDeLaConvention, TexteDuPlan,
    CONVENTIONS,
};

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::Convention,
    geste: "Lire la convention collective, un article, un passage surligné.",
    charge: &ChargeDeLaConvention::CHARGE,
    exemple: r#"{"idcc":"3090"}"#,
    rend: "phrase (l'article ouvert, ou ce qui manque) ; phrases (le fichier illisible, l'article ou le passage introuvables) ; convention : titre, source, route, plan (rubriques, textes, sections, articles : chacun son libellé, ouvert (ici, autour), la charge qui l'ouvre et l'adresse de sa page), article (texte, titre, chemin, etat, blocs, nota, surligne : les endroits du passage, nombres : les cases d'un nombre, legifrance, precedent, suivant)",
    refus: &[FORME],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 90,
    // UNE PAGE A ELLE, ouverte a cote du logiciel par son adresse (`adresse`) : aucune place ne l'appelle.
    ecran: Ecran::Lecture,
}];

/// LE CHEMIN DE LA PAGE DE LA CONVENTION : celui que la fenetre sert (`moteur::interface`, la page `convention.html`),
/// et que la fenetre du poste ouvre a cote du logiciel (`fenetre/src/main.rs`). Ses parametres sont les cles de la charge
/// de la route (`adresse`), que la fenetre lit comme toute charge.
pub const CHEMIN: &str = "/convention";

/// L'ADRESSE OU LA FENETRE SERT LA CONVENTION A LIRE : le chemin de sa page (`CHEMIN`), puis la convention, l'article et le
/// passage, chacun sous la cle de sa case dans la charge (`cle!`). La meme dans la fenetre du poste et dans un navigateur.
pub fn adresse(idcc: &Idcc, article: Option<&IdDila>, passage: Option<&TexteDit>) -> String {
    let parametre = |cle: &str, valeur: String| format!("{}={}", cle, socle::html::pourcent(&valeur, ""));
    let mut a = format!("{}?{}", CHEMIN, parametre(cle!(ChargeDeLaConvention, idcc), idcc.to_string()));
    if let Some(x) = article {
        a += &format!("&{}", parametre(cle!(ChargeDeLaConvention, article), x.to_string()));
    }
    if let Some(p) = passage {
        a += &format!("&{}", parametre(cle!(ChargeDeLaConvention, passage), p.to_string()));
    }
    a
}

charge! {
    /// La charge : la convention, et, s'il le faut, l'article a ouvrir et le passage a surligner.
    #[derive(Debug)]
    struct ChargeDeLaConvention {
        idcc: Idcc = dit("Convention (IDCC)", "l'IDCC de la convention, 3090 par exemple"),
        article: Option<IdDila> = dit("Article", "l'identifiant KALIARTI de l'article à ouvrir ; sans lui, le premier du plan"),
        passage: Option<TexteDit> = dit("Passage", "un texte exact de l'article, à surligner"),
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
}

/// Ce qui ouvre un article : la charge de la route `convention`.
#[derive(Debug, Clone, Serialize)]
struct VersLArticle {
    idcc: Idcc,
    article: IdDila,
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

/// UN ARTICLE A SA PLACE DANS LE PLAN : le texte et les sections qui le portent, du plus large au plus proche.
struct ALaPlace<'t> {
    texte: &'t TexteDuPlan,
    sections: Vec<&'t SectionDuPlan>,
    article: &'t ArticleDeLaConvention,
}

impl ALaPlace<'_> {
    /// Ce qui le porte au plus pres : sa section, sinon son texte (`nom_du_texte`).
    fn porte_par(&self) -> String {
        match self.sections.last() {
            Some(s) => s.titre.clone(),
            None => nom_du_texte(self.texte),
        }
    }
}

/// Les articles du texte de la convention, chacun a sa place, dans l'ordre du plan lu de haut en bas : l'ordre des liens
/// precedent et suivant.
fn a_leur_place(t: &TexteDeLaConvention) -> Vec<ALaPlace<'_>> {
    fn dans<'t>(texte: &'t TexteDuPlan, sections: &mut Vec<&'t SectionDuPlan>, contenu: &'t [ElementDuPlan], out: &mut Vec<ALaPlace<'t>>) {
        for e in contenu {
            match e {
                ElementDuPlan::Article(article) => out.push(ALaPlace { texte, sections: sections.clone(), article }),
                ElementDuPlan::Section(s) => {
                    sections.push(s);
                    dans(texte, sections, &s.contenu, out);
                    sections.pop();
                }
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
fn porte(e: &ElementDuPlan, id: &IdDila) -> bool {
    match e {
        ElementDuPlan::Article(a) => &a.id == id,
        ElementDuPlan::Section(s) => s.contenu.iter().any(|x| porte(x, id)),
    }
}

/// Le plan tel qu'on le montre : chaque article, son libelle et sa charge ; l'article ouvert et ce qui le porte, marques.
struct Montrer<'t> {
    texte: &'t TexteDeLaConvention,
    ouvert: &'t IdDila,
}

impl Montrer<'_> {
    fn vers(&self, id: &IdDila) -> VersLArticle {
        VersLArticle { idcc: self.texte.idcc.clone(), article: id.clone() }
    }

    fn adresse_de(&self, id: &IdDila) -> String {
        adresse(&self.texte.idcc, Some(id), None)
    }

    fn autour(&self, oui: bool) -> Option<Ouvert> {
        if oui {
            Some(Ouvert::Autour)
        } else {
            None
        }
    }

    /// Ce que porte un texte ou une section ; `porte_par` : son titre, qui nomme un article sans numero ni titre.
    fn elements(&self, contenu: &[ElementDuPlan], porte_par: &str) -> Vec<ElementMontre> {
        contenu
            .iter()
            .map(|e| match e {
                ElementDuPlan::Section(s) => ElementMontre::Section(SectionMontree {
                    titre: s.titre.clone(),
                    ouvert: self.autour(porte(e, self.ouvert)),
                    contenu: self.elements(&s.contenu, &s.titre),
                }),
                ElementDuPlan::Article(a) => ElementMontre::Article(ArticleDuPlan {
                    libelle: libelle(a, porte_par.to_string()),
                    ouvert: if &a.id == self.ouvert { Some(Ouvert::Ici) } else { None },
                    charge: self.vers(&a.id),
                    adresse: self.adresse_de(&a.id),
                }),
            })
            .collect()
    }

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
                    .collect(),
            })
            .collect()
    }
}

/// `convention` : la convention du dossier, l'article demande (le premier du plan sans lui), le passage surligne.
fn convention(ctx: &Contexte, c: ChargeDeLaConvention) -> R<LaConvention> {
    let sans_texte = |phrase: Phrase, phrases: Vec<Phrase>| Ok(LaConvention { phrase, phrases, convention: None });
    let chemin = fichier_de(&ctx.racine, &c.idcc)?;
    if !chemin.is_file() {
        return sans_texte(socle::phrase!("La convention {} n'est pas dans le dossier de la compagnie.", c.idcc), Vec::new());
    }
    // UN FICHIER QUI NE SE LIT PAS se dit, comme un fichier absent : c'est une lecture, elle repond toujours. Il est a
    // reposer ; ce qui ne se lit pas, et ou, suit la phrase.
    let texte: TexteDeLaConvention = match socle::forme::lire_fichier(&chemin, "Le texte de la convention ne se lit pas") {
        Ok(t) => t,
        Err(e) => {
            return sans_texte(
                socle::phrase!("Le texte de la convention {} ne se lit pas : il est à reposer dans le dossier.", c.idcc),
                vec![socle::phrase!("{}/{}.json : {}", CONVENTIONS, c.idcc, e.en_lignes())],
            )
        }
    };
    let places = a_leur_place(&texte);
    let mut phrases = Vec::new();
    let rang = match &c.article {
        None => 0,
        Some(id) => match places.iter().position(|p| &p.article.id == id) {
            Some(i) => i,
            None => {
                phrases.push(socle::phrase!("L'article {} n'est pas dans le texte de la convention : voici le premier.", id));
                0
            }
        },
    };
    let Some(ici) = places.get(rang) else {
        return sans_texte(socle::phrase!("Le texte de la convention {} ne porte aucun article.", c.idcc), phrases);
    };
    let a = ici.article;
    let surligne = match &c.passage {
        None => Vec::new(),
        Some(p) => {
            let s = surligner(&a.blocs, p);
            if s.is_empty() {
                phrases.push(Phrase::fixe("Ce passage n'est pas dans l'article : rien n'est surligné."));
            }
            s
        }
    };
    let montrer = Montrer { texte: &texte, ouvert: &a.id };
    let voisin = |i: Option<usize>, mot: &str| {
        i.and_then(|i| places.get(i)).map(|v| LienDArticle { libelle: mot.to_string(), charge: montrer.vers(&v.article.id), adresse: montrer.adresse_de(&v.article.id) })
    };
    let nom = jusqu_a(a, nom_court(a, ici.porte_par()));
    let article = ArticleMontre {
        texte: ici.texte.titre.clone(),
        titre: match &a.titre {
            Some(t) => format!("{} · {}", nom, t),
            None => nom.clone(),
        },
        chemin: ici.sections.iter().map(|s| s.titre.clone()).collect(),
        etat: etat_dit(a),
        blocs: a.blocs.clone(),
        nota: a.nota.clone(),
        surligne,
        nombres: nombres(&a.blocs),
        legifrance: LienMontre { libelle: "Voir sur Légifrance ↗", adresse: format!("https://www.legifrance.gouv.fr/conv_coll/id/{}", a.id) },
        precedent: voisin(rang.checked_sub(1), "← article précédent"),
        suivant: voisin(Some(rang + 1), "article suivant →"),
    };
    let phrase = socle::phrase!("{} · convention {}.", nom, texte.idcc);
    let source = socle::phrase!(
        "{} Articles en vigueur, et ceux qui l'ont été depuis le {} ; texte posé le {}.",
        texte.source,
        texte.depuis.jj_mm_aaaa(),
        texte.fabrique_le.jj_mm_aaaa()
    );
    let montree = ConventionMontree { titre: texte.titre.clone(), source, route: Route::Convention, plan: montrer.plan(), article };
    Ok(LaConvention { phrase, phrases, convention: Some(montree) })
}
