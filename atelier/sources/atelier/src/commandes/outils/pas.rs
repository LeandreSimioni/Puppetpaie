//! `moteur-atelier pas [--amorcer] [--demander [--motif 07] [--salaries A,B] [--mois AAAA-MM] [--test] [--forcer]]` : les
//! taux de prelevement a la source recus (la fiche de chaque salarie, `droit::pas`), l'amorcage depuis les DSN deposees
//! (`taux_pas::derniers_taux_des_dsn`), et les signalements d'amorcage a ecrire (`amorcage_demande::produire`, nature 08 :
//! ecrits, jamais deposes ici).

use super::dit;
use moteur::commandes::analyse::{Args, Opt, Spec};
use moteur::commandes::Cadre;
use socle::echec::Echec;
use std::process::ExitCode;

pub static SPEC: Spec = Spec {
    commande: "pas",
    positionnels: &[],
    options: &[
        Opt::drapeau("amorcer"),
        Opt::drapeau("demander"),
        Opt::avec_defaut("motif", "07"),
        Opt::valeur("salaries"),
        Opt::valeur("mois"),
        Opt::drapeau("test"),
        Opt::drapeau("forcer"),
    ],
};

pub fn executer(cadre: &Cadre, args: &Args) -> ExitCode {
    super::code(if args.drapeau("demander") {
        demander(cadre, args)
    } else if args.drapeau("amorcer") {
        amorcer(cadre)
    } else {
        lire(cadre)
    })
}

/// `--amorcer` : l'etat courant pose depuis la derniere DSN deposee de chaque salarie (celles de l'import).
fn amorcer(cadre: &Cadre) -> Result<ExitCode, Echec> {
    let ctx = &cadre.ctx;
    let export = routes::fiches::pieces_importees(ctx);
    if !export.exists() {
        dire!("Dossier introuvable : {}", export.display());
        return Ok(ExitCode::FAILURE);
    }
    let lus = compagnie::taux_pas::derniers_taux_des_dsn(ctx, &export)?;
    let chgts = routes::gestes::taux_pas::enregistrer(ctx, &compagnie::taux_pas::TauxDUneDsn::transmis(&lus),&format!("amorcage depuis les DSN deposees ({})", super::nom(&export)))?;
    dire!("Amorcage depuis les DSN deposees ({}) :", export.display());
    for c in &chgts {
        dire!("  {}", c);
    }
    for l in &lus {
        if let compagnie::taux_pas::TauxDUneDsn::Illisible { salarie, verse_le } = l {
            dire!("  {} : le taux du versement du {} ne s'ecrit pas comme la norme (S21.G00.50.006), rien de pose", salarie, verse_le.jj_mm_aaaa());
        }
    }
    if chgts.is_empty() {
        dire!("  rien a changer.");
    }
    dire!("\nCes valeurs sont celles REELLEMENT DECLAREES dans les dernieres DSN, pas des valeurs calculees. Elles tiennent jusqu'au\nprochain compte-rendu DGFiP (la releve des retours, route `ouverture`).");
    Ok(ExitCode::SUCCESS)
}

/// Les taux recus (la fiche de chaque salarie, `droit::pas::recus`), et ce qu'il faudrait demander a la DGFiP.
fn lire(cadre: &Cadre) -> Result<ExitCode, Echec> {
    let ctx = &cadre.ctx;
    let diag = droit::pas::diagnostic(ctx, None, None, None)?;
    dire!("Taux de prelevement a la source recus\n{}", "-".repeat(62));
    for s in &diag {
        let cle = &s.salarie;
        let recus = droit::pas::recus(ctx, cle)?;
        let Some(e) = recus.last() else {
            dire!("  {:<12} aucun taux recu", cle);
            continue;
        };
        let ecrit = |t: Option<String>| dit(t.as_deref()).to_string();
        let libelle = match e.r#type {
            Some(t) => t.libelle(),
            None => "None",
        };
        dire!("  {:<12} taux {:<6} type {} ({})", cle, e.taux.to_string(), ecrit(e.r#type.map(|t| t.to_string())), libelle);
        dire!("  {:<12} identifiant {}, mis a disposition {}", "", e.identifiant.as_str(), socle::paris::ecrit::compacte::texte(e.mis_a_disposition));
        match s.valable_jusqu_a {
            Some(j) => dire!("  {:<12} {}, jusqu'au {}\n", "", s.libelle, j.jj_mm_aaaa()),
            None => dire!("  {:<12} {}\n", "", s.libelle),
        }
    }
    let a_demander: Vec<&droit::pas::Situation> = diag.iter().filter(|s| s.a_demander).collect();
    if !a_demander.is_empty() {
        dire!("A demander a la DGFiP (signalement d'amorcage, nature 08)\n{}", "-".repeat(62));
        for s in a_demander {
            match compagnie::amorcage_demande::en_cours(ctx, &s.salarie)? {
                Some(d) => dire!("  {:<12} {}  -- demande partie le {}, reponse attendue avant le {}", s.salarie, s.libelle, d.quand.jj_mm_aaaa(), d.avant.jj_mm_aaaa()),
                None => dire!("  {:<12} {}", s.salarie, s.libelle),
            }
        }
        dire!("\nLes signalements s'ecrivent par `pas --demander` ; la DPAE les fait partir avec elle.");
    }
    for s in diag.iter().filter(|s| s.situation == droit::pas::SituationDuTaux::SansNir) {
        dire!("  {:<12} {} -- rien a demander, c'est le bareme.", s.salarie, s.libelle);
    }
    Ok(ExitCode::SUCCESS)
}

/// `--demander` : ecrire les signalements d'amorcage (nature 08), un fichier par individu. RIEN N'EST DEPOSE : le depot est la
/// route `deposer` (avec `fichier`), sa preuve et son mot de passe.
fn demander(cadre: &Cadre, args: &Args) -> Result<ExitCode, Echec> {
    use compagnie::amorcage_demande::{produire, Demande};
    let ctx = &cadre.ctx;
    let mois = match args.tape("mois") {
        Some(m) => match m.mois() {
            Ok(m) => m,
            Err(e) => {
                dire!("--mois attend AAAA-MM, recu {} : {}", socle::fichiers::repr(m.texte()), e.phrase.dite_ici());
                return Ok(ExitCode::FAILURE);
            }
        },
        None => match engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))?.into_iter().last() {
            Some(m) => m,
            None => {
                dire!("Aucun mois saisi : un signalement d'amorcage declare un contrat (bloc 40), et il n'y en a aucun.");
                return Ok(ExitCode::FAILURE);
            }
        },
    };
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let paies = declarations::dsn::contrats_du_mois(ctx, compagnie, mois, &departs)?;
    if paies.is_empty() {
        dire!("Aucun engagement valide ne touche {} : rien n'est ecrit.", mois);
        return Ok(ExitCode::FAILURE);
    }
    let salaries: Vec<droit::contexte::IdSalarie> =
        args.texte("salaries").into_iter().flat_map(|t| t.split(',')).map(str::trim).filter(|s| !s.is_empty()).map(droit::contexte::IdSalarie::lire).collect::<Result<_, Echec>>()?;
    let motif = super::avec_defaut(args, "motif")?;
    let Some(motif) = droit::nature_declaration::NatureDEvenementDeclencheur::du_code(motif) else {
        dire!("--motif attend une nature d'evenement declencheur (S20.G00.05.011, de 01 a 07), recu {}", socle::fichiers::repr(motif));
        return Ok(ExitCode::FAILURE);
    };
    // `--test` : les fichiers d'essai (S10.G00.00.005 = 01).
    let mode = match args.drapeau("test") {
        true => socle::mode::Mode::Test,
        false => socle::mode::Mode::Reel,
    };
    let demande = Demande {
        motif,
        mois,
        salaries: if salaries.is_empty() { None } else { Some(&salaries) },
        mode,
        forcer: args.drapeau("forcer"),
        constitution: cadre.aujourdhui,
    };
    let mut ecrits = Vec::new();
    let lot = produire(ctx, compagnie, &paies, &demande, &mut ecrits)?;
    let nom = super::nom;
    dire!("Signalements d'amorcage des donnees variables (nature 08)");
    dire!("Motif {} - {}\n{}", lot.motif, declarations::amorcage::libelle_motif(lot.motif)?, "-".repeat(62));
    for (ligne, f) in lot.lignes.iter().zip(&lot.fichiers) {
        dire!("  {:<12} {:<24} {}", ligne.salarie, ligne.libelle, nom(f));
    }
    for ligne in &lot.ecartes {
        dire!("  {:<12} ecarte : {}", ligne.salarie, ligne.pourquoi_pas);
    }
    dire!("\n  recapitulatif : {}", nom(&lot.recapitulatif));
    dire!("\nUN SIGNALEMENT, UN INDIVIDU : chaque fichier se depose separement, par la route `deposer` (avec `fichier`).");
    if mode == socle::mode::Mode::Test {
        dire!("Ces fichiers sont des ESSAIS (S10.G00.00.005 = 01) : ils ne demandent rien.");
    }
    Ok(ExitCode::SUCCESS)
}
