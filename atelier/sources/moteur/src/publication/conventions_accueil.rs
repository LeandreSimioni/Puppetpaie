//! LE TABLEAU DES CONVENTIONS DE L'ACCUEIL DE PUPPETPAIE.FR : `moteur maj --conventions-accueil SORTIE --codes-au JOUR`
//! ecrit, depuis ce que rend la route `conventions-prises` (`routes::accueil::conventions_prises`), le bloc HTML de la section des
//! conventions (son titre et sa liste, une ligne par convention visee, cochee quand le logiciel envoie son texte).
//! « Publier » le lance avec le logiciel qu'il publie et joint le fichier a la Release (`conventions-accueil.html`) ; la
//! mise en ligne du site le pose a la place de la marque `<!--CONVENTIONS-->` d'`atelier/site/index.html`. L'accueil dit
//! ainsi ce que la derniere version publiee prend en charge, sans que personne ne l'ecrive.

use std::path::Path;

use routes::accueil::conventions_prises::{conventions_prises, ConventionsPrises};
use socle::echec::R;
use socle::html::html_echapper;

/// Le bloc HTML du tableau, tel que la page le montre : le titre de la section (`t-conventions`, que nomme son
/// `aria-labelledby`), puis la liste ; une convention prise porte, sous son nom, la phrase de la route. Sous la
/// liste, le jour ou les codes sont a jour (`codes` : `textes releve-codes jour`, que le flux lit dans le releve depose) :
/// Léandre, 12/12/2026, « comme les conventions, qu'il y ait une date où on puisse voir quand est-ce qu'elle a été faite la dernière mise à jour des
/// textes ».
pub fn bloc(c: &ConventionsPrises, codes: socle::date::Jour) -> String {
    let mut b = format!("    <h2 id=\"t-conventions\">{}</h2>\n    <ul class=\"conventions\">\n", html_echapper(c.titre));
    for l in &c.conventions {
        let (classe, aria, case) = if l.prise { (" class=\"prise\"", "prise en charge", "☑") } else { ("", "pas encore", "☐") };
        let jour = match &l.phrase {
            Some(p) => format!("<span class=\"jour\">{}</span>", html_echapper(&p.to_string())),
            None => String::new(),
        };
        b.push_str(&format!(
            "      <li{}><span class=\"case\" aria-label=\"{}\">{}</span><span class=\"idcc\">{}</span><span class=\"nom\">{}{}</span></li>\n",
            classe,
            aria,
            case,
            html_echapper(&l.idcc.to_string()),
            html_echapper(&l.nom),
            jour
        ));
    }
    b.push_str("    </ul>\n");
    b.push_str(&format!(
        "    <p class=\"textes-de-loi\">Textes de loi (codes du travail, de la sécurité sociale, des impôts) : mis à jour le {}</p>\n",
        codes.jj_mm_aaaa()
    ));
    b
}

/// Ecrit dans `sortie` le bloc de ce que rend `conventions-prises` avec les donnees livrees, et le jour des codes.
pub fn ecrire(sortie: &Path, codes: socle::date::Jour) -> R<()> {
    std::fs::write(sortie, bloc(&conventions_prises()?, codes)).map_err(|e| socle::echec::du_disque(sortie, &e))
}

/// Le tableau porte chaque convention que rend la route `conventions-prises`, dans son ordre, cochee comme elle le dit, avec
/// sa phrase quand elle est prise, puis le jour des codes.
#[test]
fn le_tableau_de_l_accueil_porte_les_conventions_de_la_route() {
    let c = conventions_prises().unwrap_or_else(|e| panic!("{}", e.en_lignes()));
    let b = bloc(&c, socle::forme::lire_texte("\"2026-12-27\"", "le jour").unwrap());
    assert!(b.contains(&format!("<h2 id=\"t-conventions\">{}</h2>", c.titre)), "le titre :\n{}", b);
    let lignes: Vec<&str> = b.lines().filter(|l| l.trim_start().starts_with("<li")).collect();
    assert_eq!(lignes.len(), c.conventions.len(), "le tableau n'a pas une ligne par convention de la route :\n{}", b);
    for (ligne, c) in lignes.iter().zip(&c.conventions) {
        assert!(ligne.contains(&format!("<span class=\"idcc\">{}</span>", c.idcc)), "{} n'est pas à sa place :\n{}", c.idcc, b);
        assert!(ligne.contains(&html_echapper(&c.nom)), "{} n'a pas son nom :\n{}", c.idcc, ligne);
        assert_eq!(ligne.contains("class=\"prise\"") && ligne.contains('☑'), c.prise, "{} n'est pas cochée comme la route le dit :\n{}", c.idcc, ligne);
        let jour = c.phrase.as_ref().map(|p| format!("<span class=\"jour\">{}</span>", html_echapper(&p.to_string())));
        assert_eq!(ligne.contains("class=\"jour\""), jour.is_some(), "{} :\n{}", c.idcc, ligne);
        assert!(jour.is_none_or(|j| ligne.contains(&j)), "{} n'a pas sa phrase :\n{}", c.idcc, ligne);
    }
    assert!(b.contains(" : mis à jour le 27/12/2026</p>"), "le jour des codes :\n{}", b);
}
