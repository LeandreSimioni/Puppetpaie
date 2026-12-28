//! `textes releve-missions <sources> <donnees>` : les deux tables de la DGFiP dont le moteur tire la limite des frais
//! d'un deplacement a l'etranger (`droit::missions`), relevees par l'API publique d'opendatasoft de
//! data.economie.gouv.fr (`/api/explore/v2.1/catalog/datasets/<jeu>/exports/csv`, sans cle) :
//! - `dgfip-frais-de-mission-etranger` : les indemnites journalieres de mission, par pays et ville, datees ;
//! - `dgfip-taux-de-change` : les taux de chancellerie, dates.
//!
//! Chaque table relevee se depose entiere et datee dans `<sources>/dgfip-frais-de-mission/` ; la table livree
//! (`<donnees>/missions/`) n'en garde que ce qu'une paie peut lire (`droit::missions::pour_les_paies`, depuis la plus
//! ancienne annee dont un bareme est livre), relue comme le moteur la lit (`droit::missions::verifier`). « Publier » l'appelle avant toute
//! compilation (`.github/workflows/publier.yml`, `relever`), puisque le moteur la range dans le programme : une installation recoit les taux du jour de la publication, et une paie
//! passee ne change pas, son empreinte ne retenant que les valeurs de ses jours.

use std::path::Path;

use socle::echec::R;

/// L'adresse d'un export CSV de data.economie.gouv.fr.
const EXPORT: &str = "https://data.economie.gouv.fr/api/explore/v2.1/catalog/datasets/{}/exports/csv?delimiter=%3B";

/// Les deux jeux : leur identifiant, le nom du depot date, le nom de la table livree, les colonnes qui designent un lieu.
const JEUX: [(&str, &str, &str, &[&str]); 2] = [
    ("dgfip-frais-de-mission-etranger", "dgfip-frais-de-mission-etranger", "missions/indemnites.csv", &["code_pays"]),
    ("dgfip-taux-de-change", "dgfip-taux-de-change", "missions/change.csv", &["monnaie_source", "code_pays"]),
];

const DOSSIER_DES_SOURCES: &str = "dgfip-frais-de-mission";

const USAGE: &str = "usage : textes releve-missions <sources> <donnees>

Releve chez data.economie.gouv.fr les indemnites journalieres de mission a l'etranger et les taux de chancellerie de la
DGFiP, les relit comme le moteur, les depose datees dans <sources>/dgfip-frais-de-mission/ et remplace les tables livrees
de <donnees>/missions/. <sources> : atelier/reference/sources ; <donnees> : logiciel/donnees.";

/// La commande.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: &[String] = &socle::ligne::textes(args);
    if args.len() != 2 || args.iter().any(|a| a == "-h" || a == "--help" || a == "--aide") {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    }
    match relever(Path::new(&args[0]), Path::new(&args[1]), &|url| socle::adresse::Url::lire(url).and_then(|u| crate::sources::telecharger(&u, 120)).map(|(o, _)| o)) {
        Ok(t) => {
            println!("{}", t);
            ExitCode::SUCCESS
        }
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            ExitCode::FAILURE
        }
    }
}

/// LES DEUX TABLES LIVREES, tirees du dernier releve depose dans `<sources>/dgfip-frais-de-mission/` : ce que les paies en lisent
/// depuis `depuis`.
pub fn du_dernier_releve(sources: &Path, depuis: &socle::date::Jour) -> R<Vec<(&'static str, String)>> {
    let depot = sources.join(DOSSIER_DES_SOURCES);
    let mut noms = Vec::new();
    for e in std::fs::read_dir(&depot).map_err(|e| socle::echec::du_disque(&depot, &e))? {
        noms.push(e.map_err(|e| socle::echec::du_disque(&depot, &e))?.file_name().to_string_lossy().into_owned());
    }
    let releve = |nom: &str, fichier: &str| {
        let date = fichier.strip_prefix(nom).and_then(|r| r.strip_prefix('-')).and_then(|r| r.strip_suffix(".csv"));
        date.is_some_and(|d| d.len() == 8 && d.bytes().all(|o| o.is_ascii_digit()))
    };
    JEUX.iter()
        .map(|(_, nom, livre, cles)| {
            let dernier = noms.iter().filter(|f| releve(nom, f)).max().ok_or_else(|| refus!("{} : aucun relevé de {} n'est déposé.", depot.display(), nom))?;
            let p = depot.join(dernier);
            let texte = std::fs::read_to_string(&p).map_err(|e| socle::echec::du_disque(&p, &e))?;
            Ok((*livre, droit::missions::pour_les_paies(&texte, cles, depuis)?))
        })
        .collect()
}

/// Releve, relit et depose les deux tables ; `telecharger` rend les octets d'une adresse. Rien ne s'ecrit si l'une des
/// deux ne se telecharge ou ne se lit pas.
pub fn relever(sources: &Path, donnees: &Path, telecharger: &dyn Fn(&str) -> R<Vec<u8>>) -> R<String> {
    let mut textes = Vec::new();
    for (jeu, _, _, _) in JEUX {
        let url = EXPORT.replace("{}", jeu);
        let o = telecharger(&url).map_err(|e| e.reformuler(|p| format!("{} : {}", url, p)))?;
        textes.push(String::from_utf8(o).map_err(|_| refus!("{} : le CSV n'est pas en UTF-8.", url))?);
    }
    // Ce qui se livre : ce qu'une paie peut lire, depuis la plus ancienne valeur du bareme livre.
    let jour = droit::contexte::aujourdhui()?;
    let depuis = crate::releve::plus_ancien_jour_du_bareme(&jour)?;
    let livres: Vec<String> =
        JEUX.iter().zip(&textes).map(|((_, _, _, cles), t)| droit::missions::pour_les_paies(t, cles, &depuis)).collect::<Result<_, _>>()?;
    let (lieux, taux) = droit::missions::verifier(&livres[0], &livres[1])?;
    let date = jour.iso().replace('-', "");
    let depot = sources.join(DOSSIER_DES_SOURCES);
    std::fs::create_dir_all(&depot).map_err(|e| socle::echec::du_disque(&depot, &e))?;
    std::fs::create_dir_all(donnees.join("missions")).map_err(|e| socle::echec::du_disque(donnees, &e))?;
    for (((_, nom, livre, _), texte), livre_texte) in JEUX.iter().zip(&textes).zip(&livres) {
        let p = depot.join(format!("{}-{}.csv", nom, date));
        std::fs::write(&p, texte).map_err(|e| socle::echec::du_disque(&p, &e))?;
        let p = donnees.join(livre);
        std::fs::write(&p, livre_texte).map_err(|e| socle::echec::du_disque(&p, &e))?;
    }
    Ok(format!("Tables des missions relevées le {} : {} lieux, {} taux de chancellerie.", jour.jj_mm_aaaa(), lieux, taux))
}

