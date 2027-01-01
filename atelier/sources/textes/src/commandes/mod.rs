//! LES COMMANDES DE `textes`, chacune lancee par son nom.

pub mod sources;

use std::process::ExitCode;

const USAGE: &str = "\
usage : textes sources [--verifier] [--relever]   (d'ou viennent les donnees livrees, et leur veille en ligne)
        textes releve-codes ... | textes releve-conventions ...   (les textes LEGI et KALI de la DILA : --aide)
        textes releve-missions SOURCES DONNEES   (les tables des missions a l'etranger de la DGFiP, avant de publier)
        textes reduire-tables SOURCES DONNEES   (le versement mobilite et les communes livres, depuis leurs textes deposes)
        textes lire-pdf FICHIER   (le texte d'un PDF, ses tableaux en rangees de cases)
        textes empreintes   (l'empreinte de chaque texte depose, dans le LISEZ-MOI de son dossier)
        textes phrases   (ce que la grammaire et le bareme refusent des donnees livrees)
        textes comment-se-lit <phrase> [<phrase> …]   (ce que le lecteur en comprend deja, et ce qu'il ne lit pas)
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
        "phrases" => phrases(),
        "comment-se-lit" => comment_se_lit(args),
        "lire-pdf" => lire_pdf(args),
        "empreintes" => crate::empreintes::commande(args),
        "verifier-avant-commit" => crate::verifier_avant_commit::commande(args),
        _ => {
            eprintln!("{}", USAGE);
            ExitCode::from(2)
        }
    }
}

/// Le texte de chaque PDF nomme, ses tableaux en rangees.
fn lire_pdf(args: &[socle::ligne::Argument]) -> ExitCode {
    for a in args {
        match fabrique_pdf::tableaux::en_rangees(std::path::Path::new(a.texte())) {
            Ok(t) => println!("{}", t),
            Err(r) => {
                eprintln!("{} : {}", a.texte(), r.phrase);
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

/// Les formules que la grammaire lit, et ce qu'elle et le bareme refusent des donnees livrees.
/// COMMENT LE LECTEUR LIT DEJA CES PHRASES, avant qu'on y touche : « {mots = sens} », et « ⟦mots⟧ » pour ce qu'il ne lit pas.
fn comment_se_lit(args: &[socle::ligne::Argument]) -> ExitCode {
    let mut tout_lu = !args.is_empty();
    for phrase in args {
        let morceaux = match droit::grammaire::comment_se_lit(phrase.texte()) {
            Ok(m) => m,
            Err(e) => {
                println!("{}", e.en_lignes());
                tout_lu = false;
                continue;
            }
        };
        let inconnus = morceaux.iter().filter(|m| !m.connu).count();
        tout_lu &= inconnus == 0;
        let ecrits = morceaux.iter().map(|m| match &m.sens {
            _ if !m.connu => format!("⟦{}⟧", m.mots),
            Some(sens) => format!("{{{} = {}}}", m.mots, sens),
            None => m.mots.clone(),
        });
        println!("{}\n{} non lus\n", ecrits.collect::<Vec<_>>().join(" "), inconnus);
    }
    ExitCode::from(u8::from(!tout_lu))
}

fn phrases() -> ExitCode {
    let refus = match droit::grammaire::calculs() {
        Ok(c) => {
            c.formules_des_frais().iter().chain(&c.formules_des_cotisations()).chain(c.formules_des_seuils()).chain(&c.formules_des_arrondis()).chain(c.formules_des_mesures()).chain(&c.formules_de_la_taxe_sur_les_salaires()).chain(&c.formules_de_la_retenue_des_non_residents()).chain(&c.formules_de_la_reduction()).chain(&c.formules_des_revenus_de_remplacement()).for_each(|f| println!("{}", f));
            c.buts.iter().for_each(|b| println!("But laissé de côté : {}", b));
            droit::forme_bareme::ce_que_refuse_le_bareme()
        }
        Err(e) => vec![e.en_lignes()],
    };
    refus.iter().for_each(|r| println!("{}", r));
    println!("{} refus", refus.len());
    ExitCode::from(u8::from(!refus.is_empty()))
}
