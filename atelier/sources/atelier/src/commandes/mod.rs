//! LES COMMANDES DE L'ATELIER : celles qui passent par le cadre des commandes du moteur (`moteur::commandes::executer` :
//! `sources`, et les outils sur une compagnie, `outils`), et celles que `main` lance par leur nom (`lancer` : le releve
//! des textes, les referentiels, les tables Unicode, le guet, le garde avant commit, les bulletins fictifs, les
//! scenarios du banc).

pub mod outils;
pub mod sources;

use moteur::commandes::Commande;

/// Les commandes de l'atelier qui passent par le cadre des commandes, dans l'ordre de l'aide.
pub fn commandes() -> Vec<Commande> {
    use outils::{aer, depot_dsn, journal, pas, retours};
    vec![
        // Avant chaque publication.
        Commande { nom: "sources", aide: "les sources des donnees livrees, et leur veille", cachee: false, spec: &sources::SPEC, executer: sources::executer },
        // LES OUTILS DE L'ATELIER sur une compagnie (`outils`).
        Commande { nom: "pas", aide: "les taux de PAS connus ; --amorcer, --demander (atelier)", cachee: false, spec: &pas::SPEC, executer: pas::executer },
        Commande { nom: "aer", aide: "ranger de nouveau les AER recues ; --forcer (atelier)", cachee: false, spec: &aer::SPEC, executer: aer::executer },
        Commande { nom: "journal", aide: "--dpae : reprendre au journal les DPAE attestees (atelier)", cachee: false, spec: &journal::SPEC, executer: journal::executer },
        Commande { nom: "retours", aide: "l'enquete des retours : plage, flux, plate-forme (atelier)", cachee: false, spec: &retours::SPEC, executer: retours::executer },
        Commande { nom: "depot-dsn", aide: "un depot de test, en production ou chez l'editeur (atelier)", cachee: false, spec: &depot_dsn::SPEC, executer: depot_dsn::executer },
    ]
}

/// La commande de l'atelier `nom`, lancee sur `args` : son code de sortie ; `None` si `nom` n'en est pas une.
pub fn lancer(nom: &str, args: &[socle::ligne::Argument]) -> Option<std::process::ExitCode> {
    Some(match nom {
        // Les bulletins fictifs d'un logiciel precedent, pour une compagnie qui s'importe.
        "fabriquer-bulletins" => super::fabriquer_bulletins::commande(args),
        // La paie de ces bulletins, telle que ce moteur la calcule, ecrite dans leur description.
        "remplir-bulletins" => super::fabriquer_bulletins::commande_remplir(args),
        "generer-tables" => super::generer_tables::commande(args),
        "extraire" => super::extraire::commande(args),
        // Les codes (LEGI) et les conventions collectives (KALI) releves chez la DILA, dans `atelier/reference/sources`.
        // Les tables des missions a l'etranger de la DGFiP, relevees avant chaque publication.
        "releve-missions" => super::releve::missions::commande(args),
        // Les tables livrees tirees d'un texte depose entier (le versement mobilite, les communes), reduites a ce qu'on en lit.
        "reduire-tables" => super::releve::tables_livrees::commande(args),
        "releve-codes" => super::releve::codes::commande(args),
        "releve-conventions" => super::releve::conventions::commande(args),
        // Outil d'atelier : la veille du contexte d'un sous-agent (`guet.rs`).
        "guet" => super::guet::commande(args),
        // Le garde avant commit (le crochet `atelier/.githooks/pre-commit`) : les donnees reelles dans ce que git emporterait.
        "verifier-avant-commit" => super::verifier_avant_commit::commande(args),
        // Les empreintes des textes deposes, que le garde lit (`empreintes`).
        "empreintes" => super::empreintes::commande(args),
        // Le formulaire publie de « Remplir ma fiche », depuis la declaration du moteur (`formulaire_fiche`).
        "formulaire-fiche" => super::formulaire_fiche::commande(args),
        // Le tableau des conventions de l'accueil de puppetpaie.fr, que « Publier » joint a la Release (`conventions_accueil`).
        "conventions-accueil" => super::conventions_accueil::commande(args),
        // Les scenarios du banc d'essai : rejouer, verifier un banc, elaguer, livrer, comparer deux installations.
        "scenario" => routes::scenario::commande(args),
        _ => return None,
    })
}
