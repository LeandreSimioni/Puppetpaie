//! `textes sources [--verifier] [--relever]` : d'ou viennent les donnees livrees, de quand elles datent, et -- avec
//! `--verifier` -- si la source en ligne a bouge depuis qu'on l'a lue (le travail est dans
//! `sources.rs` et `kali.rs`).
//!
//! UN OUTIL DE L'ATELIER, lance avant chaque publication ; rien pour une compagnie, qui ne fait que recevoir la mise a
//! jour signee.
//!
//! ATTENTION : `--verifier` va au RESEAU (chaque source « telechargement », et l'index KALI de la DILA). Lecture seule,
//! hors `atelier/reference/sources/` de l'installation (le depot ; `sources::COPIES`) : le
//! resume des livraisons KALI (`veille-kali.json`), et avec `--relever`, la nouvelle version d'une source a cote de
//! l'ancienne et le XML des textes KALI touches (`kali/`).

use crate::sources::{EnLigne, EtatSource};

use socle::echec::R;
use std::process::ExitCode;

/// `textes sources [--verifier] [--relever]`.
pub fn commande(args: &[socle::ligne::Argument]) -> ExitCode {
    let args = socle::ligne::textes(args);
    if args.iter().any(|a| !["--verifier", "--relever"].contains(&a.as_str())) {
        eprintln!("usage : textes sources [--verifier] [--relever]");
        return ExitCode::from(2);
    }
    // `--relever` ne se fait qu'en retournant voir : il emporte `--verifier`.
    let relever = args.iter().any(|a| a == "--relever");
    let verifier = relever || args.iter().any(|a| a == "--verifier");
    match lues(verifier, relever) {
        Ok(liste) => {
            montrer(&liste, verifier);
            ExitCode::SUCCESS
        }
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            ExitCode::FAILURE
        }
    }
}

/// L'etat de chaque source du depot ou l'on est ; en ligne aussi avec `verifier`.
fn lues(verifier: bool, relever: bool) -> R<Vec<EtatSource>> {
    let ici = std::env::current_dir().map_err(|e| refus!("le dossier courant : {}", e))?;
    let depot = crate::verifier_avant_commit::racine_du_depot(&ici)?;
    let manifeste = crate::sources::manifeste(&disque::fichiers::dossier_du_code())?;
    let aujourdhui = droit::contexte::aujourdhui()?;
    if !verifier {
        return crate::sources::etats(&depot, &manifeste, &aujourdhui);
    }
    let mut tele = |u: &socle::adresse::Url| crate::sources::telecharger(u, 30);
    let mut kali = |u: &str| socle::adresse::Url::lire(u).and_then(|u| crate::sources::telecharger(&u, 60)).map(|(o, _)| o);
    crate::sources::verifier(&depot, &manifeste, &aujourdhui, &[], relever, &mut tele, &mut kali)
}

/// Une source par bloc, au terminal.
fn montrer(liste: &[EtatSource], verifier: bool) {
    dire!();
    for e in liste {
        dire!("{}", e.ident);
        dire!("   {}", e.titre);
        dire!("   {} -- version {}, relevee le {} (il y a {})", e.editeur, e.version, e.releve_le.iso(), e.age_jours.dite_en_abrege());
        dire!("   {}", e.contenu);
        let copie = match (e.copie_conforme, e.copie_presente, e.transcription_presente, &e.transcription) {
            (Some(true), _, _, _) => "copie conforme".to_string(),
            (_, true, _, _) => "COPIE DIFFERENTE du manifeste".to_string(),
            (_, _, Some(true), Some(t)) => format!("original hors du depot public, transcription : {}/{}", crate::sources::COPIES, t),
            _ => format!("copie absente ({}/{})", crate::sources::COPIES, e.fichier),
        };
        dire!("   {} ; nourrit : {}", copie, if e.nourrit.is_empty() { "rien (verification)".to_string() } else { e.nourrit.join(", ") });
        if let Some(en_ligne) = e.en_ligne {
            let marque = match en_ligne {
                EnLigne::Inchangee => "OK",
                EnLigne::Changee => "A RELIRE",
                EnLigne::Injoignable => "??",
                EnLigne::Manuelle => "A LA MAIN",
            };
            let detail = e.detail.as_ref().map(|d| format!(" {}", d)).into_iter().collect::<String>();
            dire!("   en ligne : {}{}", marque, detail);
            if let (EnLigne::Manuelle | EnLigne::Changee, Some(page)) = (en_ligne, &e.page_de_veille) {
                dire!("   ouvrir : {}", page);
            }
        }
        dire!();
    }
    if !verifier {
        dire!("`--verifier` retelecharge chaque source et compare ; `--relever` pose la nouvelle version a cote de l'ancienne quand elle a change.");
    }
}
