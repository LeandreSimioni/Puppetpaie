//! `textes reduire-tables <sources> <donnees>` : les tables livrees que le moteur tire d'un texte depose entier,
//! reduites a ce qu'il en lit :
//! - `versement-mobilite.csv`, de la table des taux de versement mobilite de l'Urssaf : les periodes encore en vigueur
//!   depuis la plus ancienne valeur du bareme livre (`droit::mobilite::pour_les_paies`) ;
//! - `communes.csv`, de la base officielle des codes postaux de La Poste : chaque commune d'un code postal, sans ses
//!   lieux-dits (`droit::communes::pour_le_logiciel`) ;
//! - `communes-de-naissance.csv`, du code officiel geographique de l'INSEE (les communes depuis 1943, et celles de
//!   l'outre-mer) : chaque couple code-libelle et sa periode (`droit::communes_de_naissance::pour_le_logiciel`) ;
//! - `missions/indemnites.csv` et `missions/change.csv`, des deux jeux de la DGFiP (`releve::missions::du_dernier_releve`).
//!
//! Le texte depose reste entier dans `<sources>` ; le test `referentiels` verifie que les tables livrees sont ce qu'il
//! donne. Une table republiee se depose datee, son nom ci-dessous change, puis la commande refait la table livree.

use std::path::Path;

use socle::echec::R;

/// La table de l'Urssaf deposee, relative a `atelier/reference/sources/`.
pub const VERSEMENT_MOBILITE: &str = "versement-mobilite/urssaf-table-taux-vm-vma-vmrr-20261211.csv";
/// La base de La Poste deposee, relative a `atelier/reference/sources/`.
pub const COMMUNES: &str = "laposte-codes-postaux/laposte-hexasmal-20261221.csv";
/// Les codes extension de l'INSEE (un NIR peut porter l'un d'eux), deposes, relatifs a `atelier/reference/sources/`.
pub const CODES_EXTENSION: &str = "insee-cog-communes/insee-cog-codes-extension-20260101.csv";
/// Les communes depuis 1943 de l'INSEE, puis celles de l'outre-mer, deposees, relatives a `atelier/reference/sources/`.
pub const COMMUNES_DE_NAISSANCE: [&str; 2] = [
    "insee-cog-communes/insee-cog-communes-depuis-1943-20260101.csv",
    "insee-cog-communes/insee-cog-communes-outremer-depuis-1943-20260101.csv",
];

/// Les tables livrees, chacune avec son nom dans `logiciel/donnees/`, tirees des textes deposes dans `sources`, lues a
/// `jour` (la plus ancienne valeur du bareme livre a ce jour : `releve::plus_ancien_jour_du_bareme`).
pub fn reduire(sources: &Path, jour: &socle::date::Jour) -> R<Vec<(&'static str, String)>> {
    let lu = |chemin: &str| std::fs::read(sources.join(chemin)).map_err(|e| socle::echec::du_disque(&sources.join(chemin), &e));
    let vm = String::from_utf8(lu(VERSEMENT_MOBILITE)?).map_err(|_| socle::refus!("{} : le CSV n'est pas en UTF-8.", VERSEMENT_MOBILITE))?;
    let depuis = super::plus_ancien_jour_du_bareme(jour)?;
    // L'en-tete de la base de La Poste est en Latin-1, ses lignes en ASCII : chaque octet est son caractere.
    let communes: String = lu(COMMUNES)?.iter().map(|&o| o as char).collect();
    let naissance = COMMUNES_DE_NAISSANCE
        .iter()
        .map(|c| String::from_utf8(lu(c)?).map_err(|_| socle::refus!("{} : le CSV n'est pas en UTF-8.", c)))
        .collect::<R<Vec<String>>>()?;
    let extensions = String::from_utf8(lu(CODES_EXTENSION)?).map_err(|_| socle::refus!("{} : le CSV n'est pas en UTF-8.", CODES_EXTENSION))?;
    let mut tables = vec![
        ("versement-mobilite.csv", droit::mobilite::pour_les_paies(&vm, &depuis)?),
        ("communes.csv", droit::communes::pour_le_logiciel(&communes)?),
        ("communes-de-naissance.csv", droit::communes_de_naissance::pour_le_logiciel(&naissance.iter().map(String::as_str).collect::<Vec<_>>(), &extensions)?),
    ];
    tables.extend(super::missions::du_dernier_releve(sources, &depuis)?);
    Ok(tables)
}

const USAGE: &str = "usage : textes reduire-tables <sources> <donnees>

Refait les tables livrees que le moteur tire d'un texte depose entier (le versement mobilite de l'Urssaf, les communes
de La Poste, les communes de naissance de l'INSEE, les missions a l'etranger de la DGFiP), reduites a ce qu'il en lit. <sources> : atelier/reference/sources ; <donnees> : logiciel/donnees.";

/// La commande.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: &[String] = &socle::ligne::textes(args);
    if args.len() != 2 || args.iter().any(|a| a == "-h" || a == "--help" || a == "--aide") {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    }
    let ecrire = || -> R<()> {
        for (nom, contenu) in reduire(Path::new(&args[0]), &droit::contexte::aujourdhui()?)? {
            let p = Path::new(&args[1]).join(nom);
            std::fs::write(&p, contenu).map_err(|e| socle::echec::du_disque(&p, &e))?;
            dire!("{}", p.display());
        }
        Ok(())
    };
    match ecrire() {
        Ok(()) => ExitCode::SUCCESS,
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            ExitCode::FAILURE
        }
    }
}
