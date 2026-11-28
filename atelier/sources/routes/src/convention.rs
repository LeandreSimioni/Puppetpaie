//! LIRE SA CONVENTION COLLECTIVE (`convention`) : le texte que la compagnie garde dans son dossier
//! (`droit::texte_de_convention`, `config/conventions/<IDCC>.json`), mis en page, sans Internet. Une lecture : elle repond
//! toujours. Une convention absente du dossier, un article qu'elle ne porte pas, un passage introuvable se disent par une
//! phrase ; le reste se montre. Le passage a surligner, c'est la route qui le trouve (`texte_de_convention::surligner`) :
//! la page ne cherche rien, elle marque les endroits que la reponse nomme.
//!
//! Elle ne lit qu'un fichier et rend du texte : rien que le moteur du navigateur (la cible `wasm32-wasip1`) n'ait.

use serde::Serialize;
use socle::date::Jour;
use socle::echec::{Classe, R};
use socle::forme::TexteDit;

use crate::catalogue::{Acte, Ecran, Fiche, Refus, Route, FORME};
use crate::declaration::{charge, dit};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use droit::contexte::Contexte;
use droit::dila::IdDila;
use droit::fiche::Idcc;
use droit::texte_de_convention::{fichier_de, nombres, surligner,ArticleDeLaConvention, BlocDuTexte, ElementDuPlan, EndroitDansLArticle, TexteDeLaConvention, TexteDuPlan};

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::Convention,
    geste: "Lire la convention collective, un article, un passage surligné.",
    charge: &ChargeDeLaConvention::CHARGE,
    exemple: r#"{"idcc":"3090"}"#,
    rend: "phrase (l'article ouvert, ou ce qui manque) ; phrases (l'article ou le passage introuvables) ; convention : titre, source, route, plan (rubriques, textes, sections, articles : chacun son libellé, ouvert (ici, autour), la charge qui l'ouvre et l'adresse de sa page), article (texte, titre, chemin, etat, blocs, nota, surligne : les endroits du passage, nombres : les cases d'un nombre, legifrance, precedent, suivant)",
    refus: &[
        FORME,
        Refus { classe: Classe::Disque, corriger: "le fichier de la convention que la phrase dit illisible" },
    ],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 90,
    // UNE PAGE A ELLE, ouverte a cote du logiciel par son adresse (`adresse`) : aucune place ne l'appelle.
    ecran: Ecran::Lecture,
}];

/// L'ADRESSE OU LA FENETRE SERT LA CONVENTION A LIRE (`moteur::interface`, la page `convention.html`) : la convention,
/// l'article et le passage de la charge de la route, chacun sous sa cle. La meme dans la fenetre du poste et dans un
/// navigateur ; la fenetre en refait la charge, que la route lit comme toute charge.
pub fn adresse(idcc: &Idcc, article: Option<&IdDila>, passage: Option<&TexteDit>) -> String {
    let mut a = format!("/convention?idcc={}", socle::html::pourcent(&idcc.to_string(), ""));
    if let Some(x) = article {
        a += &format!("&article={}", socle::html::pourcent(&x.to_string(), ""));
    }
    if let Some(p) = passage {
        a += &format!("&passage={}", socle::html::pourcent(&p.to_string(), ""));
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

/// Ce qu'un article s'appelle dans le plan : son numero, sinon son titre ; une version finie dit jusqu'a quand elle a
/// valu.
fn libelle(a: &ArticleDeLaConvention) -> String {
    let nom = match (&a.num, &a.titre) {
        (Some(_), _) | (None, None) => nom_court(a),
        (None, Some(t)) => t.clone(),
    };
    jusqu_a(a, nom)
}

/// Son nom court, celui de la phrase : son numero, sans son titre ; sans numero (les articles d'un avenant de salaires,
/// un par annexe), la section qui le porte, telle que la DILA la nomme (« Annexe 4 »).
fn nom_court(a: &ArticleDeLaConvention) -> String {
    match (&a.num, a.chemin.last()) {
        (Some(n), _) => format!("Article {}", n),
        (None, Some(section)) => section.clone(),
        (None, None) => "Article".to_string(),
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
        ElementDuPlan::Article(a) => a == id,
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

    fn elements(&self, contenu: &[ElementDuPlan]) -> Vec<ElementMontre> {
        let mut out = Vec::new();
        for e in contenu {
            match e {
                ElementDuPlan::Section(s) => out.push(ElementMontre::Section(SectionMontree {
                    titre: s.titre.clone(),
                    ouvert: self.autour(porte(e, self.ouvert)),
                    contenu: self.elements(&s.contenu),
                })),
                ElementDuPlan::Article(id) => {
                    // Un article du plan est dans le fichier (`releve-conventions fichier` les range ensemble) ; un fichier
                    // qui ne le porte pas ne le montre pas.
                    if let Some(a) = self.texte.articles.iter().find(|a| &a.id == id) {
                        out.push(ElementMontre::Article(ArticleDuPlan {
                            libelle: libelle(a),
                            ouvert: if id == self.ouvert { Some(Ouvert::Ici) } else { None },
                            charge: self.vers(id),
                            adresse: self.adresse_de(id),
                        }));
                    }
                }
            }
        }
        out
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
                        contenu: self.elements(&t.contenu),
                    })
                    .collect(),
            })
            .collect()
    }
}

/// `convention` : la convention du dossier, l'article demande (le premier du plan sans lui), le passage surligne.
fn convention(ctx: &Contexte, c: ChargeDeLaConvention) -> R<LaConvention> {
    let chemin = fichier_de(&ctx.racine, &c.idcc)?;
    if !chemin.is_file() {
        return Ok(LaConvention { phrase: socle::phrase!("La convention {} n'est pas dans le dossier de la compagnie.", c.idcc), phrases: Vec::new(), convention: None });
    }
    let texte: TexteDeLaConvention = socle::forme::lire_fichier(&chemin, "Le texte de la convention ne se lit pas")?;
    let mut phrases = Vec::new();
    let rang = match &c.article {
        None => 0,
        Some(id) => match texte.articles.iter().position(|a| &a.id == id) {
            Some(i) => i,
            None => {
                phrases.push(socle::phrase!("L'article {} n'est pas dans le texte de la convention : voici le premier.", id));
                0
            }
        },
    };
    let Some(a) = texte.articles.get(rang) else {
        return Ok(LaConvention { phrase: socle::phrase!("Le texte de la convention {} ne porte aucun article.", c.idcc), phrases, convention: None });
    };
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
        i.and_then(|i| texte.articles.get(i)).map(|v| LienDArticle { libelle: mot.to_string(), charge: montrer.vers(&v.id), adresse: montrer.adresse_de(&v.id) })
    };
    let du_texte = texte.plan.iter().flat_map(|r| r.textes.iter()).find(|t| t.id == a.texte);
    let titre = match &a.titre {
        Some(t) => format!("{} · {}", jusqu_a(a, nom_court(a)), t),
        None => jusqu_a(a, nom_court(a)),
    };
    let article = ArticleMontre {
        texte: match du_texte {
            Some(t) => t.titre.clone(),
            None => a.texte.to_string(),
        },
        titre,
        chemin: a.chemin.clone(),
        etat: etat_dit(a),
        blocs: a.blocs.clone(),
        nota: a.nota.clone(),
        surligne,
        nombres: nombres(&a.blocs),
        legifrance: LienMontre { libelle: "Voir sur Légifrance ↗", adresse: format!("https://www.legifrance.gouv.fr/conv_coll/id/{}", a.id) },
        precedent: voisin(rang.checked_sub(1), "← article précédent"),
        suivant: voisin(Some(rang + 1), "article suivant →"),
    };
    let phrase = socle::phrase!("{} · convention {}.", jusqu_a(a, nom_court(a)), texte.idcc);
    let source = socle::phrase!(
        "{} Articles en vigueur, et ceux qui l'ont été depuis le {} ; texte posé le {}.",
        texte.source,
        texte.depuis.jj_mm_aaaa(),
        texte.fabrique_le.jj_mm_aaaa()
    );
    let montree = ConventionMontree { titre: texte.titre.clone(), source, route: Route::Convention, plan: montrer.plan(), article };
    Ok(LaConvention { phrase, phrases, convention: Some(montree) })
}
