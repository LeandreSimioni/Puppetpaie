//! LE TABLEAU DES CONVENTIONS DE L'ACCUEIL DE PUPPETPAIE.FR : `moteur-atelier conventions-accueil SORTIE` ecrit, depuis
//! ce que rend la route `conventions-prises` (`routes::accueil::conventions_prises`), le bloc HTML de la section des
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
/// liste, le jour ou les codes sont a jour (`codes`, `releve::codes::mis_a_jour_le`) : Léandre, 12/12/2026, « comme les
/// conventions, qu'il y ait une date où on puisse voir quand est-ce qu'elle a été faite la dernière mise à jour des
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

/// Ecrit dans `sortie` le bloc de ce que rend `conventions-prises` avec les donnees livrees, et le jour des codes que
/// l'entrepot LEGI du depot ou l'on est a lus.
pub fn ecrire(sortie: &Path) -> R<()> {
    let ici = std::env::current_dir().map_err(|e| socle::refus!("le dossier courant : {}", e))?;
    let sources = crate::verifier_avant_commit::racine_du_depot(&ici)?.join("atelier/reference/sources");
    let b = bloc(&conventions_prises()?, crate::releve::codes::mis_a_jour_le(&sources)?);
    std::fs::write(sortie, b.as_bytes()).map_err(|e| socle::echec::du_disque(sortie, &e))
}

/// `moteur-atelier conventions-accueil SORTIE`.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let [sortie] = args else {
        eprintln!("usage : moteur-atelier conventions-accueil SORTIE   (le tableau des conventions de l'accueil de puppetpaie.fr)");
        return ExitCode::from(2);
    };
    let sortie = Path::new(sortie.texte());
    match compagnie::installation::fixer_le_code().and_then(|()| ecrire(sortie)) {
        Ok(()) => {
            println!("Tableau des conventions écrit : {}", sortie.display());
            ExitCode::SUCCESS
        }
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            ExitCode::FAILURE
        }
    }
}
