//! `moteur-atelier releve-conventions fichier|article|chercher|comparer` : le texte des conventions collectives suivies,
//! tel que le logiciel l'envoie (`conventions/<forme>/<IDCC>.json`, `droit::texte_de_convention`). Un outil de l'atelier.
//!
//! UN SEUL TEXTE DE CHAQUE CONVENTION : celui que `fichier` fabrique depuis la base KALI de la DILA (`texte_kali.rs`), que
//! le depot sert et que la compagnie garde. On y lit un article (`article`), on y cherche un mot (`chercher`), et le
//! passage de la semaine y compare les articles que citent nos donnees (`comparer`). Un tableau s'y lit en colonnes,
//! comme la page le montre (Leandre, 03/12/2026 : « Toutes les références, elles doivent être faites à la nouvelle
//! version ») : un releve fait dans un texte a plat, une case par ligne, a deja ete mal lu (#517 du prive).

use std::path::Path;

use crate::releve::entrepot_dila::Source;
use crate::sources::Manifeste;
use crate::EnOrdre;
use droit::dila::EtatDuTexteDila;
use droit::fiche::Idcc;
use droit::texte_de_convention::{a_plat, ArticleDeLaConvention, BlocDuTexte, ElementDuPlan, TexteDeLaConvention, TexteDuPlan};
use socle::date::Jour;

use socle::echec::R;

pub const BASE: &str = crate::releve::kali::INDEX;

const USAGE: &str = "usage : moteur-atelier releve-conventions fichier <conventions> [<IDCC>...]
       moteur-atelier releve-conventions article <conventions> <IDCC> <numero> [...]
       moteur-atelier releve-conventions chercher <conventions> <IDCC> <mot>
       moteur-atelier releve-conventions comparer <ancien> <neuf>

Le texte des conventions collectives suivies (celles que cite logiciel/donnees/sources.json), tel que le logiciel
l'envoie : <conventions>/<forme>/<IDCC>.json (le dossier conventions/ du depot, que GitHub sert). `fichier` l'ecrit
depuis la base KALI de la DILA (open data) : le plan, et chaque article en blocs, toutes ses versions, finies comprises ;
sans IDCC, de chaque convention suivie ; il relit une fois la base entiere (180 Mo) et les livraisons. `article` rend
chaque version des articles d'un numero, avec son etat et ses dates, ses tableaux en colonnes ; `chercher` liste les
articles dont le texte porte le mot. `comparer` dit, pour chaque article que citent les donnees livrees, ce qui change
entre le texte servi sous <ancien> et celui sous <neuf> (les dossiers des formes, comme conventions/) : les liens
casses (cite, absent du neuf), les textes de salaires en vigueur que nos minima ne nomment pas (l'un ou l'autre fait
finir la commande en echec), les articles cites qui changent et les textes nouveaux, en Markdown sur la sortie.";

/// `{conteneur KALICONT: IDCC}` -- les conventions que `sources.json` cite, et celles qu'il met de cote a relever. Dans
/// l'ordre du manifeste.
pub fn suivies(manifeste: &Manifeste) -> EnOrdre<String> {
    let mut out = EnOrdre::new();
    for (_, s) in &manifeste.sources.0 {
        if let Some(k) = &s.kali {
            out.poser(k.conteneur.texte().to_string(), k.idcc.to_string());
        }
    }
    // Les conventions que le moteur ne porte pas encore, gardees pour etre relues avant d'ecrire leur couche.
    for (idcc, c) in &manifeste.conventions_a_relever.0 {
        out.poser(c.conteneur.texte().to_string(), idcc.clone());
    }
    out
}

/// L'archive globale la plus recente de l'index.
pub(crate) fn globale(source: &dyn Source) -> R<String> {
    let page = crate::releve::entrepot_dila::page(source, BASE)?;
    let m = regex::Regex::new(r"(Freemium_kali_global_\d{8}-\d{6}\.tar\.gz)").expect("motif");
    let mut noms: Vec<String> = m.captures_iter(&page).map(|c| c[1].to_string()).collect();
    noms.sort();
    noms.dedup();
    noms.pop().ok_or_else(|| refus!("aucune archive globale KALI a {}", BASE))
}

/// Le texte servi de la convention `idcc` sous `conventions`, qui doit y etre.
fn texte(conventions: &Path, idcc: &Idcc) -> R<TexteDeLaConvention> {
    mur::texte_servi(conventions, idcc)?.ok_or_else(|| {
        refus!(
            "Le texte de la convention {} n'est pas sous {} : `moteur-atelier releve-conventions fichier {} {}` le fabrique.",
            idcc,
            conventions.display(),
            conventions.display(),
            idcc
        )
    })
}

/// Chaque article du texte, avec le texte du plan qui le porte et les titres de ses sections, dans l'ordre du plan.
fn a_leur_place(t: &TexteDeLaConvention) -> Vec<(&TexteDuPlan, Vec<&str>, &ArticleDeLaConvention)> {
    fn dans<'t>(texte: &'t TexteDuPlan, sections: &mut Vec<&'t str>, contenu: &'t [ElementDuPlan], out: &mut Vec<(&'t TexteDuPlan, Vec<&'t str>, &'t ArticleDeLaConvention)>) {
        for e in contenu {
            match e {
                ElementDuPlan::Article(a) => out.push((texte, sections.clone(), a)),
                ElementDuPlan::Section(s) => {
                    if let Some(t) = &s.titre {
                        sections.push(t);
                    }
                    dans(texte, sections, &s.contenu, out);
                    if s.titre.is_some() {
                        sections.pop();
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for t in t.plan.iter().flat_map(|r| r.textes.iter()) {
        dans(t, &mut Vec::new(), &t.contenu, &mut out);
    }
    out
}

/// Un element de l'article tel qu'on le recopie ; « (non dit) » quand la base ne le dit pas.
fn dit(t: Option<&str>) -> &str {
    match t {
        Some(t) => t,
        None => "(non dit)",
    }
}

fn etat_dit(e: Option<EtatDuTexteDila>) -> &'static str {
    match e {
        Some(e) => e.nom(),
        None => "(non dit)",
    }
}

fn debut_dit(j: Option<Jour>) -> String {
    match j {
        Some(j) => j.iso(),
        None => "(non dit)".to_string(),
    }
}

fn jour_dit(j: Option<Jour>) -> String {
    match j {
        Some(j) => j.iso(),
        None => "(sans fin)".to_string(),
    }
}

/// LES BLOCS D'UN ARTICLE EN TEXTE, comme la page les montre : chaque paragraphe sur ses lignes, chaque tableau en
/// colonnes (une rangee par ligne, chaque case a la largeur de sa colonne, `|` entre deux cases), une division a sa
/// place. Une case qui couvre plusieurs colonnes se pose dans la premiere ; ses lignes se joignent d'un blanc.
pub fn en_colonnes(blocs: &[BlocDuTexte]) -> String {
    let mut out = String::new();
    for b in blocs {
        match b {
            BlocDuTexte::Paragraphe(a) | BlocDuTexte::Texte(a) => {
                for l in &a.lignes {
                    let ligne: String = l.iter().map(|m| m.texte.as_str()).collect();
                    out.push_str(&ligne);
                    out.push('\n');
                }
            }
            BlocDuTexte::Division(d) => out.push_str(&en_colonnes(&d.blocs)),
            BlocDuTexte::Tableau(t) => {
                let rangees: Vec<Vec<String>> = t.toutes().map(|r| r.cases.iter().map(|c| a_plat(&c.contenu().blocs)).collect()).collect();
                let colonnes = rangees.iter().map(Vec::len).fold(0, usize::max);
                let largeurs: Vec<usize> =
                    (0..colonnes).map(|k| rangees.iter().filter_map(|r| r.get(k)).map(|c| c.chars().count()).fold(0, usize::max)).collect();
                for r in &rangees {
                    let cases: Vec<String> = r.iter().enumerate().map(|(k, c)| format!("{:<1$}", c, largeurs[k])).collect();
                    out.push_str(cases.join(" | ").trim_end());
                    out.push('\n');
                }
            }
        }
    }
    out
}

/// UN ARTICLE COMME UNE TRANSCRIPTION LE RECOPIE : ce qui le porte, son numero, son identifiant, son etat et ses dates, le
/// texte auquel il appartient, puis son contenu et sa note, les tableaux en colonnes.
fn transcrire(texte: &TexteDuPlan, sections: &[&str], a: &ArticleDeLaConvention) -> String {
    let nota = if a.nota.is_empty() { String::new() } else { format!("{}\nnota :\n{}", "-".repeat(78), en_colonnes(&a.nota)) };
    format!(
        "{}\n{} -- article {}\n{} -- {} du {} au {}\ntexte : {} ({})\n{}\n{}{}\n",
        "=".repeat(78),
        crate::releve::entrepot_dila::premiers_caracteres(&sections.join(" > "), 120),
        dit(a.num.as_deref()),
        a.id,
        etat_dit(a.etat),
        debut_dit(a.debut),
        jour_dit(a.fin),
        texte.titre,
        texte.id,
        "-".repeat(78),
        en_colonnes(&a.blocs),
        nota
    )
}

/// `article <conventions> <IDCC> <numero>...` : chaque version de chaque article de ce numero, dans l'ordre du plan.
pub fn rendre_articles(t: &TexteDeLaConvention, nums: &[String]) -> String {
    let places = a_leur_place(t);
    let mut out = String::new();
    for num in nums {
        let trouves: Vec<_> = places.iter().filter(|(_, _, a)| a.num.as_deref() == Some(num.as_str())).collect();
        if trouves.is_empty() {
            out.push_str(&format!("(aucun article {} dans le texte de la convention {})\n", num, t.idcc));
        }
        for (texte, sections, a) in trouves {
            out.push_str(&transcrire(texte, sections, a));
            out.push('\n');
        }
    }
    out
}

/// `chercher <conventions> <IDCC> <mot>` : une ligne par article dont le texte porte le mot (sans egard a la casse), avec
/// son etat et ses dates.
pub fn rendre_recherche(t: &TexteDeLaConvention, mot: &str) -> String {
    let mot = mot.to_lowercase();
    let mut out = String::new();
    for (_, sections, a) in a_leur_place(t) {
        if a_plat(&a.blocs).to_lowercase().contains(&mot) {
            out.push_str(&format!(
                "{}  {:<8} {:<22} {} -> {}  {}\n",
                a.id,
                dit(a.num.as_deref()),
                etat_dit(a.etat),
                debut_dit(a.debut),
                jour_dit(a.fin),
                crate::releve::entrepot_dila::premiers_caracteres(&sections.join(" > "), 90)
            ));
        }
    }
    out
}

/// `moteur-atelier releve-conventions ...` : rend le code de sortie.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: &[String] = &socle::ligne::textes(args);
    if args.len() < 2 || args.iter().any(|a| a == "-h" || a == "--help" || a == "--aide") {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    }
    let racine = Path::new(&args[1]);
    let sortie = |r: R<String>| match r {
        Ok(t) => {
            use std::io::Write;
            let mut o = std::io::stdout().lock();
            // Un tuyau ferme n'est pas une erreur : le lecteur a pris ce qu'il voulait.
            if let Err(e) = o.write_all(t.as_bytes()).and_then(|_| o.flush()) {
                if e.kind() != std::io::ErrorKind::BrokenPipe {
                    eprintln!("{}", e);
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            ExitCode::FAILURE
        }
    };
    match args[0].as_str() {
        "article" if args.len() >= 4 => sortie(Idcc::lire(&args[2]).and_then(|i| texte(racine, &i)).map(|t| rendre_articles(&t, &args[3..]))),
        "chercher" if args.len() >= 4 => sortie(Idcc::lire(&args[2]).and_then(|i| texte(racine, &i)).map(|t| rendre_recherche(&t, &args[3]))),
        "fichier" => {
            let r = args[2..].iter().map(|a| Idcc::lire(a)).collect::<R<Vec<Idcc>>>().and_then(|idccs| {
                compagnie::installation::fixer_le_code()?;
                let m = crate::sources::manifeste(&disque::fichiers::dossier_du_code())?;
                let jour = droit::contexte::aujourdhui()?;
                crate::releve::texte_kali::fabriquer(racine, &idccs, &m, &disque::fichiers::dossier_du_code(), &crate::releve::entrepot_dila::Reseau, jour)
            });
            sortie(r)
        }
        // Les listes vont sur la sortie dans tous les cas (le corps de la PR) ; un lien casse, ou un texte de salaires
        // que nos minima ne nomment pas, fait finir en echec.
        "comparer" if args.len() == 3 => {
            let r = compagnie::installation::fixer_le_code()
                .and_then(|()| crate::releve::texte_kali::comparer(&disque::fichiers::dossier_du_code(), racine, Path::new(&args[2])));
            match r {
                Ok(c) => {
                    let dite = sortie(Ok(c.en_markdown()));
                    if c.casses.is_empty() && c.salaires.is_empty() {
                        return dite;
                    }
                    if !c.casses.is_empty() {
                        eprintln!("{} lien(s) cassé(s) : un article cité par nos données manque au texte neuf de sa convention.", c.casses.len());
                    }
                    for s in &c.salaires {
                        eprintln!("Texte de salaires à porter : {}", s);
                    }
                    ExitCode::FAILURE
                }
                Err(e) => sortie(Err(e)),
            }
        }
        _ => {
            eprintln!("{}", USAGE);
            ExitCode::from(2)
        }
    }
}
