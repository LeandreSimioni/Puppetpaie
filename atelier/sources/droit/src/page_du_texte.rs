//! LA PAGE D'UN TEXTE CITE, OUVERTE SUR LE PASSAGE. Son lien est ecrit dans la source elle-meme, a cote de la phrase
//! (`source::Source`) : une source sans lien ne se lit pas.

use socle::adresse::Url;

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
