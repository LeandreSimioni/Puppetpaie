//! LES COMMANDES DE `textes`, chacune lancee par son nom.

pub mod sources;

use std::process::ExitCode;

const USAGE: &str = "\
usage : textes sources [--verifier] [--relever]   (d'ou viennent les donnees livrees, et leur veille en ligne)
        textes releve-codes ... | textes releve-conventions ...   (les textes LEGI et KALI de la DILA : --aide)
        textes releve-missions SOURCES DONNEES   (les tables des missions a l'etranger de la DGFiP, avant de publier)
        textes reduire-tables SOURCES DONNEES   (le versement mobilite et les communes livres, depuis leurs textes deposes)
        textes empreintes   (l'empreinte de chaque texte depose, dans le LISEZ-MOI de son dossier)
        textes verifier-avant-commit [--indexes]   (le garde avant commit : rien de reel dans ce que git emporterait)";

/// Lance la commande que nomme le premier des arguments : son code de sortie.
pub fn lancer(args: &[socle::ligne::Argument]) -> ExitCode {
    let Some((nom, args)) = args.split_first() else {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    };
    match nom.texte() {
        "sources" => sources::commande(args),
        "releve-codes" => crate::releve::codes::commande(args),
        "releve-conventions" => crate::releve::conventions::commande(args),
        "releve-missions" => crate::releve::missions::commande(args),
        "reduire-tables" => crate::releve::tables_livrees::commande(args),
        "empreintes" => crate::empreintes::commande(args),
        "verifier-avant-commit" => crate::verifier_avant_commit::commande(args),
        _ => {
            eprintln!("{}", USAGE);
            ExitCode::from(2)
        }
    }
}
