//! CE QUE LE MOTEUR LIVRE ET COMPILE EST CE QUE LES TEXTES DEPOSES DONNENT. Chaque referentiel de `logiciel/donnees/`
//! releve par `moteur-atelier extraire` (`src/extraire/`) est ce que son texte depose dans `atelier/reference/` donne, a
//! l'octet, hors la `note` (la date du releve et la commande) ; les tables Unicode du moteur (`socle/src/tables_nfkc.rs`,
//! `socle/src/nfkd_ascii.rs`, `envois/src/tables_retours.rs`, `envois/src/tables_journal.rs`) sont celles que
//! `moteur-atelier generer-tables` (`src/generer_tables.rs`) ecrit depuis `atelier/reference/sources/` (`unicode/`, `python/`,
//! `w3c/` : chaque `LISEZ-MOI.md` dit ce qu'on en lit). Un texte qui change sans que ce qui en vient suive, ou un
//! referentiel edite a la main, fait echouer le test.
//!
//! Le cahier technique 2026.1 en PDF (382 pages) ne se relit pas : ses releves lisent ses transcriptions, dont l'empreinte
//! est verifiee contre celle du PDF depose. Pour regenerer les tables : `moteur-atelier generer-tables
//! atelier/reference/sources atelier/sources` (ou `PUPPETPAIE_REECRIRE_ORACLES=1` sur ce test), puis lire le `git diff`.

use std::path::{Path, PathBuf};

use atelier::extraire::{self, Releve};
use atelier::generer_tables::generer;
use serde_json::Value;
use socle::date::Jour;

use crate::outils::{code_livre, reecrire_oracles};

fn reference(chemin: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference").join(chemin)
}

/// Le releve redonne le fichier livre `nom`, octet pour octet, une fois sa `note` remplacee par celle du livre ; et sa
/// `note` nomme la commande et chaque fichier depose qu'il a lu.
fn redonne_le_livre(releve: Releve, nom: &str, commande: &str, deposes: &[&str]) {
    let source = &releve.note;
    assert!(source.contains(commande), "la note de {} ne nomme pas `{}` : {}", nom, commande, source);
    for d in deposes {
        assert!(source.contains(d), "la note de {} ne nomme pas {} : {}", nom, d, source);
    }
    let livre = std::fs::read(code_livre().join(nom)).unwrap();
    let lu: Value = serde_json::from_slice(&livre).unwrap();
    let refait = releve.octets_avec_note(lu["note"].as_str().unwrap());
    if refait != livre {
        let (a, b) = (String::from_utf8_lossy(&refait), String::from_utf8_lossy(&livre));
        let ligne =
            a.lines().zip(b.lines()).position(|(x, y)| x != y).unwrap_or(a.lines().count().min(b.lines().count()));
        panic!(
            "{} : le releve differe du livre a la ligne {} :\n  releve : {:?}\n  livre  : {:?}",
            nom,
            ligne + 1,
            a.lines().nth(ligne),
            b.lines().nth(ligne)
        );
    }
}

/// Une transcription du cahier 2026.1, deposee a cote de lui (`moteur extraire transcrire`) : elle porte l'empreinte du
/// PDF dont elle vient, et c'est celle du PDF depose.
fn transcription_du_cahier_2026_1(quoi: &str) -> PathBuf {
    let pdf = reference("norme-dsn/dsn-cahier-technique-2026.1.pdf");
    let chemin = reference(&format!("norme-dsn/dsn-cahier-technique-2026.1-{}.txt", quoi));
    let t = extraire::Transcription::lire(&chemin).unwrap();
    let octets = std::fs::read(&pdf).unwrap();
    assert_eq!(t.sha256, socle::fichiers::Empreinte::des_octets(&octets), "{} : le PDF depose a change, la transcription se refait", chemin.display());
    chemin
}

#[test]
fn chaque_referentiel_livre_et_chaque_table_sont_ce_que_les_textes_deposes_donnent() {
    let jour: Jour = socle::forme::lire_texte("\"2026-10-15\"", "le jour du test").unwrap();

    // La NAF : les deux classeurs de l'Insee.
    let (s, c) = ("insee-naf-2025-structure-20241004.xlsx", "insee-naf-2025-correspondances-naf-rev2-vers-naf-2025-20260107.xlsx");
    let r = extraire::naf::relever(&reference(&format!("sources/insee-naf-2025/{}", s)), &reference(&format!("sources/insee-naf-2025/{}", c)), &jour);
    redonne_le_livre(r.unwrap(), "naf-base.json", "moteur extraire naf", &[s, c]);

    // Les usages et les formats de la norme P27V01 : les classeurs 2027.1.2.
    let x = "dsn-tableau-des-usages-2027.1.2-20251224.xlsx";
    let r = extraire::usages::relever(&reference(&format!("norme-dsn/{}", x)), &jour);
    redonne_le_livre(r.unwrap(), "usages-dsn-p27v01-base.json", "moteur extraire usages", &[x]);
    let x = "dsn-tableaux-categories-controles-datatypes-usages-2027.1.2-20251224.xlsx";
    let r = extraire::formats::relever(&reference(&format!("norme-dsn/{}", x)), &jour);
    redonne_le_livre(r.unwrap(), "formats-dsn-p27v01-base.json", "moteur extraire formats", &[x]);

    // Les usages et les formats de la norme P26V01 : le cahier 2026.1. Le tableau des usages par rubrique occupe les
    // pages 363 a 371 ; celui des usages des controles qui le suit (p. 372-382) n'a aucune ligne de rubrique.
    let r = extraire::usages::relever(&transcription_du_cahier_2026_1("usages"), &jour).unwrap();
    assert!(r.note.contains("(p. 363-371)"), "{}", r.note);
    redonne_le_livre(r, "usages-dsn-base.json", "moteur extraire usages", &["dsn-cahier-technique-2026.1.pdf"]);
    let r = extraire::formats::relever(&transcription_du_cahier_2026_1("formats"), &jour);
    redonne_le_livre(r.unwrap(), "formats-dsn-base.json", "moteur extraire formats", &["dsn-cahier-technique-2026.1.pdf"]);

    // Les organismes Urssaf de la DPAE : les trois tables.
    let (table, sites, cog) =
        ("urssaf-table-des-urssaf-20260618.csv", "urssaf-liste-des-sites-et-des-activites.csv", "insee-cog-2015-departements.zip");
    let r = extraire::urssaf::relever(&reference(&format!("sources/{}", table)), &reference(&format!("sources/{}", sites)), &reference(&format!("sources/{}", cog)), &jour);
    redonne_le_livre(r.unwrap(), "urssaf-dpae-base.json", "moteur extraire urssaf", &[table, sites, cog]);

    // Les codes des emplois du spectacle : la table ART de la DSN, la liste France Travail de 2016, l'annexe VIII.
    let (art, liste, annexe8) = ("table-ART-20260924.txt", "francetravail-nomenclature-emplois-spectacle-20161212.txt", "unedic-annexe8-convention-20241115.txt");
    let r = extraire::emplois::relever(
        &reference(&format!("sources/dsn-nomenclatures/{}", art)),
        &reference(&format!("sources/{}", liste)),
        &reference(&format!("sources/plafond-intermittents/{}", annexe8)),
        &code_livre().join("emplois-base.json"),
        &jour,
    );
    redonne_le_livre(r.unwrap(), "nomenclature-emplois-ft.json", "moteur-atelier extraire emplois", &[art, liste, annexe8, "emplois-base.json"]);

    // Les services de sante au travail : le referentiel « sst_dpae » de l'Urssaf.
    let x = "urssaf-sst-dpae-20261121.csv";
    let r = extraire::spst::relever(&reference(&format!("sources/urssaf-sst-dpae/{}", x)), &jour);
    redonne_le_livre(r.unwrap(), "spst-base.json", "moteur extraire spst", &[x]);

    // Le versement mobilite et les communes livres : ce que le moteur lit des tables de l'Urssaf et de La Poste deposees.
    for (nom, contenu) in atelier::releve::tables_livrees::reduire(&reference("sources"), &jour).unwrap() {
        let chemin = code_livre().join(nom);
        if std::fs::read_to_string(&chemin).unwrap() != contenu {
            assert!(reecrire_oracles(), "{} n'est pas ce que son texte depose donne : moteur-atelier reduire-tables atelier/reference/sources logiciel/donnees", nom);
            std::fs::write(&chemin, contenu).unwrap();
        }
    }

    // Les tables Unicode compilees dans le socle et les envois.
    let fichiers = generer(&reference("sources")).unwrap();
    let mut ecarts = Vec::new();
    for (nom, contenu) in fichiers {
        let chemin = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(nom);
        if std::fs::read_to_string(&chemin).unwrap() != contenu {
            if reecrire_oracles() {
                std::fs::write(&chemin, contenu).unwrap();
            } else {
                ecarts.push(nom);
            }
        }
    }
    assert!(ecarts.is_empty(), "{:?} ne sont pas ce que les textes deposes donnent : moteur-atelier generer-tables atelier/reference/sources atelier/sources", ecarts);
}
