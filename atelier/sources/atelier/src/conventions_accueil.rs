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
/// `aria-labelledby`), puis la liste ; une convention prise porte la phrase de la route en `title` de son nom.
pub fn bloc(c: &ConventionsPrises) -> String {
    let mut b = format!("    <h2 id=\"t-conventions\">{}</h2>\n    <ul class=\"conventions\">\n", html_echapper(c.titre));
    for l in &c.conventions {
        let (classe, aria, case) = if l.prise { (" class=\"prise\"", "prise en charge", "☑") } else { ("", "pas encore", "☐") };
        let titre = match &l.phrase {
            Some(p) => format!(" title=\"{}\"", html_echapper(&p.to_string())),
            None => String::new(),
        };
        b.push_str(&format!(
            "      <li{}><span class=\"case\" aria-label=\"{}\">{}</span><span class=\"idcc\">{}</span><span class=\"nom\"{}>{}</span></li>\n",
            classe,
            aria,
            case,
            html_echapper(&l.idcc.to_string()),
            titre,
            html_echapper(&l.nom)
        ));
    }
    b.push_str("    </ul>\n");
    b
}

/// Ecrit dans `sortie` le bloc de ce que rend `conventions-prises` avec les donnees livrees.
pub fn ecrire(sortie: &Path) -> R<()> {
    let b = bloc(&conventions_prises()?);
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
