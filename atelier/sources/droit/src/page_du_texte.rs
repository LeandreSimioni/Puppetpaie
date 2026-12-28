//! OU S'OUVRE UN TEXTE CITE (`logiciel/donnees/pages-des-textes.json`). Léandre, 26/12/2026 : « Tous les textes qu'on
//! cite, ils doivent avoir des liens. S'il n'y a pas de lien, c'est pas une vraie source. » Chaque texte depose y dit sa
//! page officielle, ou celle de chacun de ses articles, ou, quand aucune page publique n'est connue, qu'on ouvre la copie
//! que le depot publie, et pourquoi. Une source la lit a sa porte (`source::Source`) : un texte sans page ne se cite pas,
//! la donnee qui le cite ne se lit pas.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::Deserialize;
use socle::adresse::Url;
use socle::echec::R;

use crate::source::CheminDepose;

/// Ou le depot publie les textes qu'il depose.
const DEPOT_PUBLIC: Url = Url::du_moteur("https://github.com/LeandreSimioni/PuppetPaie/blob/main/");

/// LA PAGE D'UN TEXTE DEPOSE, telle que la table la dit.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum PageDuTexte {
    /// Le texte entier, a sa page.
    Page(Url),
    Articles(PagesDesArticles),
    /// Aucune page publique connue : on ouvre la copie du depot, et pourquoi.
    Copie { #[serde(rename = "copie")] _pourquoi: String },
}

socle::designations!(PageDuTexte);

socle::donnee_livree! {
    /// Un releve de plusieurs articles : la page de chacun, sous l'article tel que la source l'ecrit.
    #[derive(Debug, Clone, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct PagesDesArticles {
        articles: BTreeMap<String, Url>,
    }
}

/// OU SE LIT UN TEXTE CITE : sa page officielle, ou la copie que le depot en publie, qui se dit telle.
#[derive(Debug, Clone, PartialEq)]
pub enum OuLire {
    EnLigne(Url),
    NotreCopie(Url),
}

fn table() -> R<Arc<BTreeMap<String, PageDuTexte>>> {
    static CACHE: OnceLock<Arc<BTreeMap<String, PageDuTexte>>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/pages-des-textes.json"), socle::du_logiciel!("La table livrée des pages des textes cités ne se lit pas."), Ok)
}

/// Ou se lit `article` du texte depose `fichier` ; `None` : la table ne le dit pas.
pub fn ou_lire(fichier: &CheminDepose, article: Option<&str>) -> R<Option<OuLire>> {
    Ok(match table()?.get(fichier.texte()) {
        None => None,
        Some(PageDuTexte::Page(u)) => Some(OuLire::EnLigne(u.clone())),
        Some(PageDuTexte::Articles(p)) => article.and_then(|a| p.articles.get(a)).map(|u| OuLire::EnLigne(u.clone())),
        Some(PageDuTexte::Copie { .. }) => Some(OuLire::NotreCopie(DEPOT_PUBLIC.joindre(fichier.fichier()))),
    })
}

/// Chaque texte de la table, et sa page quand il en a une a lui seul : ce que la veille relit
/// (`textes::veille`).
pub fn pages() -> R<Vec<(String, Option<Url>)>> {
    Ok(table()?.iter().map(|(f, p)| (f.clone(), match p { PageDuTexte::Page(u) => Some(u.clone()), PageDuTexte::Articles(_) | PageDuTexte::Copie { .. } => None })).collect())
}

/// Combien de mots de chaque bout d'une citation la page cherche : assez pour ne trouver qu'elle.
const MOTS_D_UN_BOUT: usize = 5;

/// LA PAGE `page`, OUVERTE SUR LE PASSAGE `citation`, surligne par le navigateur (« Text Fragments », WICG : `#:~:text=`) :
/// son debut et sa fin, qui peuvent tomber dans deux paragraphes. Un document qui n'est pas une page (un PDF, un
/// tableur) ne sait pas le faire ; un navigateur qui ne trouve pas le passage ouvre la page telle quelle.
pub fn au_passage(page: &Url, citation: &str) -> String {
    let nu = page.texte().split(['?', '#']).next().into_iter().collect::<String>().to_lowercase();
    let sans_passage = [".pdf", ".csv", ".xlsx", ".xls", ".zip", ".taz", ".xml"].iter().any(|x| nu.ends_with(x)) || page.texte().contains('#');
    // Une citation coupee (« […] ») se cherche par son premier morceau ; une cellule de tableau (« | »), par sa premiere.
    let morceau = citation.split(['…', '|']).map(|m| m.trim_matches(|c: char| c.is_whitespace() || "[]«».".contains(c))).find(|m| !m.is_empty());
    let (false, Some(morceau)) = (sans_passage, morceau) else { return page.texte().to_string() };
    let mots: Vec<&str> = morceau.split_whitespace().collect();
    // Le tiret, la virgule et l'esperluette separent les parts du fragment : ils s'encodent.
    let encode = |m: &[&str]| socle::html::pourcent(&m.join(" "), "").replace('-', "%2D");
    let texte = if mots.len() <= 2 * MOTS_D_UN_BOUT {
        encode(&mots)
    } else {
        format!("{},{}", encode(&mots[..MOTS_D_UN_BOUT]), encode(&mots[mots.len() - MOTS_D_UN_BOUT..]))
    };
    format!("{}#:~:text={}", page.texte(), texte)
}
