//! La nationalité d'un salarié : le pays se choisit dans une liste, la codification UE (S21.G00.30.013) s'en déduit, un
//! pays hors de la liste laisse l'administrateur choisir la zone, le pays de naissance (30.015) se lit dans la table « Pays »
//! de la DSN ; à la fiche, au questionnaire, dans la DSN et au registre du personnel.
//!
//! Les textes : cahier technique DSN 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt` (30.013, p. 173,
//! l. 267-277 : « 01 - France / 02 - UE / 03 - EEE / 04 - Reste du Monde », « le code le plus précis applicable » ; 30.015,
//! p. 174, l. 297-303, CRE-11) ; les Etats : `atelier/reference/sources/union-europeenne/LISEZ-MOI.md` ; la liste :
//! `logiciel/donnees/pays-base.json` (COG de l'INSEE 2026, `atelier/reference/sources/insee-cog-pays/`) ; la table « Pays » :
//! `logiciel/donnees/pays-dsn-base.json` (`atelier/reference/sources/dsn-nomenclatures/tables-PAYS-et-PAY-20260924.txt`) ;
//! le pays hors liste : une décision d'éditeur ; le registre : C. trav., D1221-23
//! (`atelier/reference/sources/code-du-travail/xml/D1221-23.xml`).

use crate::outils::anomalies;
use declarations::champs::{Anomalie, Gravite};

#[test]
fn la_fiche_dit_l_ancien_03_avant_la_dsn() {
    let erreurs = |a: Vec<Anomalie>| -> Vec<Anomalie> {
        a.into_iter().filter(|a| a.champ == droit::fiche::CaseSalarie::PaysNationalite.into() && a.gravite == Gravite::Erreur).collect()
    };
    let avec = |k: &[(&str, &str)]| {
        let mut cases = vec![("nom", "ANDERSEN"), ("prenom", "INGRID"), ("sexe", "2")];
        cases.extend_from_slice(k);
        anomalies(droit::fiche::NomDeFiche::Salarie, &cases)
    };
    assert_eq!(erreurs(avec(&[("code_nationalite_dsn", "03")])).len(), 1, "un 03 sans pays se dit dans la fiche");
    assert!(erreurs(avec(&[("code_nationalite_dsn", "03"), ("pays_nationalite", "NO")])).is_empty());
    assert!(erreurs(avec(&[("code_nationalite_dsn", "04")])).is_empty(), "04 est un choix de la fiche");
}

// ------------------------------------------------------------------ la liste des pays

// ------------------------------------------------------------------ un pays hors de la liste
