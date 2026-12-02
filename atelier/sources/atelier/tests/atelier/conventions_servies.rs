//! LE DEPOT SERT LE TEXTE DE CHAQUE CONVENTION SUIVIE, dans la forme que lit le logiciel : pour chaque convention que
//! `sources.json` suit, `conventions/<FORME_SERVIE>/<IDCC>.json` existe, se lit dans sa forme stricte, porte cette
//! convention et au moins un article ; et CHAQUE ARTICLE QUE CITENT NOS DONNEES (`logiciel/donnees/`) est dans le texte
//! servi de sa convention. Une compagnie prend son texte a cette adresse, au tag de sa version, a l'ouverture
//! (`routes::convention::tenir_a_jour`), et un 404 s'y tait : sans ce test, une forme qui change sans son dossier neuf,
//! une convention suivie sans son fichier, ou une PR qui casserait le lien d'une donnee vers son article laisseraient
//! les compagnies sans texte sans que personne le sache.

use std::path::Path;

use atelier::releve::texte_kali::{articles_cites, lien_casse, texte_servi};
use droit::fiche::Idcc;
use droit::texte_de_convention::{servi_sous, TexteDeLaConvention, DOSSIER_DU_DEPOT};

use crate::outils::code_livre;

#[test]
fn le_depot_sert_le_texte_de_chaque_convention_suivie() {
    let manifeste = atelier::sources::manifeste(&code_livre()).unwrap();
    let depot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(DOSSIER_DU_DEPOT);
    let mut fautes = Vec::new();
    let mut vues: Vec<Idcc> = Vec::new();
    for (_, i) in &atelier::releve::conventions::suivies(&manifeste).0 {
        let idcc = Idcc::lire(i).unwrap();
        if vues.contains(&idcc) {
            continue;
        }
        let chemin = depot.join(servi_sous(&idcc));
        let texte = match std::fs::read_to_string(&chemin) {
            Ok(t) => t,
            Err(e) => {
                fautes.push(format!("{} : {}", chemin.display(), e));
                vues.push(idcc);
                continue;
            }
        };
        match socle::forme::lire_texte::<TexteDeLaConvention>(&texte, "ne se lit pas") {
            Ok(lu) if lu.idcc != idcc => fautes.push(format!("{} porte la convention {}", chemin.display(), lu.idcc)),
            Ok(lu) if !lu.porte_un_article() => fautes.push(format!("{} ne porte aucun article", chemin.display())),
            Ok(_) => {}
            Err(e) => fautes.push(format!("{} : {}", chemin.display(), e.phrase)),
        }
        vues.push(idcc);
    }
    // Chaque article cite, dans le texte servi de sa convention (celle que l'entrepot KALI lui donne).
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/sources");
    let mut servis: Vec<(Idcc, Option<TexteDeLaConvention>)> = Vec::new();
    for cite in articles_cites(&code_livre(), &sources).unwrap() {
        let servi = match &cite.convention {
            None => None,
            Some(idcc) => {
                if !servis.iter().any(|(i, _)| i == idcc) {
                    let lu = texte_servi(&depot, idcc).unwrap_or_else(|e| panic!("{}", e.phrase));
                    servis.push((idcc.clone(), lu));
                }
                servis.iter().find(|(i, _)| i == idcc).and_then(|(_, t)| t.as_ref())
            }
        };
        if let Some(pourquoi) = lien_casse(&cite, servi) {
            fautes.push(format!("{} ; cité par {}", pourquoi, cite.cite_par()));
        }
    }
    assert!(fautes.is_empty(), "Le dépôt ne sert pas le texte de chaque convention suivie (moteur-atelier releve-conventions fichier conventions) :\n{}", fautes.join("\n"));
}
