//! LE DEPOT SERT LE TEXTE DE CHAQUE CONVENTION SUIVIE, dans la forme que lit le logiciel : pour chaque convention que
//! `sources.json` suit, `conventions/<FORME_SERVIE>/<IDCC>.json` existe, se lit dans sa forme stricte, porte cette
//! convention et au moins un article ; et CHAQUE ARTICLE QUE CITENT NOS DONNEES (`logiciel/donnees/`) est dans le texte
//! servi de sa convention. Une compagnie prend son texte a cette adresse, au tag de sa version, a l'ouverture
//! (`routes::convention::tenir_a_jour`), et un 404 s'y tait : sans ce test, une forme qui change sans son dossier neuf,
//! une convention suivie sans son fichier, ou une PR qui casserait le lien d'une donnee vers son article laisseraient
//! les compagnies sans texte sans que personne le sache.

use std::path::Path;

use atelier::releve::texte_kali::{articles_cites, comparer, lien_casse, textes_de_salaires_a_porter, textes_servis};
use droit::fiche::Idcc;
use droit::texte_de_convention::{servi_sous, TexteDeLaConvention, DOSSIER_DU_DEPOT};

use crate::outils::{code_livre, dossier_de_test};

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
    // Chaque article cite, dans le texte servi d'une convention.
    let servis = textes_servis(&depot).unwrap_or_else(|e| panic!("{}", e.phrase));
    let tous: Vec<&TexteDeLaConvention> = servis.iter().collect();
    for cite in articles_cites(&code_livre(), &tous).unwrap() {
        let servi = cite.convention.as_ref().and_then(|idcc| servis.iter().find(|t| &t.idcc == idcc));
        if let Some(pourquoi) = lien_casse(&cite, servi) {
            fautes.push(format!("{} ; cité par {}", pourquoi, cite.cite_par()));
        }
    }
    assert!(fautes.is_empty(), "Le dépôt ne sert pas le texte de chaque convention suivie (moteur-atelier releve-conventions fichier conventions) :\n{}", fautes.join("\n"));
}

/// NOS MINIMA NOMMENT CHAQUE TEXTE DE SALAIRES EN VIGUEUR. L'avenant de la 3090 du 23/07/2026 etait dans le texte que
/// nous envoyons, et pas dans nos grilles : le passage de la semaine ne regardait que les articles deja cites, et un
/// avenant neuf n'en change aucun. Avec les donnees d'alors, il se nomme, sous n'importe quel titre ; porte sans son
/// extension, il se nomme encore ; avec les donnees du depot, rien ne manque.
#[test]
fn un_avenant_de_salaires_en_vigueur_ne_passe_pas_inapercu() {
    const AVENANT: &str = "KALITEXT000055221771";
    let depot = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(DOSSIER_DU_DEPOT);
    let servis = textes_servis(&depot).unwrap();
    // Les donnees d'alors : la grille du 1er septembre 2025, et rien de plus recent.
    let essai = dossier_de_test("conventions_servies", "avenant");
    let (code, ancien, neuf) = (essai.join("code"), essai.join("ancien"), essai.join("neuf"));
    std::fs::create_dir_all(&code).unwrap();
    std::fs::write(code.join("minima-conventionnels.json"), r#"{"conventions": {"3090": {"en_vigueur": "2025-09-01", "source": {"article": "KALIARTI000053721755"}}}}"#).unwrap();
    // Le texte d'avant l'avenant, puis celui qui l'apporte.
    let idcc = Idcc::lire("3090").unwrap();
    let avec = servis.iter().find(|t| t.idcc == idcc).unwrap();
    let mut sans = avec.clone();
    for r in &mut sans.plan {
        r.textes.retain(|t| t.id.texte() != AVENANT);
    }
    for (dossier, t) in [(&ancien, &sans), (&neuf, avec)] {
        let chemin = dossier.join(servi_sous(&idcc));
        std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        std::fs::write(chemin, serde_json::to_string(t).unwrap()).unwrap();
    }
    let c = comparer(&code, &ancien, &neuf).unwrap();
    assert!(c.changent.is_empty(), "aucun article cité ne change : c'est ainsi qu'on l'avait manqué\n{}", c.changent.join("\n"));
    assert!(c.salaires.len() == 1 && c.salaires[0].contains(AVENANT), "{:?}", c.salaires);
    assert!(c.neufs.len() == 1 && c.neufs[0].contains(AVENANT), "{:?}", c.neufs);
    // Le meme avenant, sous un titre qui ne parle pas de salaires.
    let mut autrement = avec.clone();
    for r in &mut autrement.plan {
        for t in r.textes.iter_mut().filter(|t| t.id.texte() == AVENANT) {
            t.titre = "Avenant de mise en conformité".to_string();
        }
        r.titre = "Textes Attachés".to_string();
    }
    let vus = textes_de_salaires_a_porter(&code, &[autrement]).unwrap();
    assert!(vus.iter().any(|v| v.contains(AVENANT)), "{:?}", vus);
    // L'avenant porte avant son extension : une fois etendu, il lie toute compagnie, et notre grille doit le dire.
    std::fs::write(code.join("minima-conventionnels.json"), format!(r#"{{"conventions": {{"3090": {{"en_vigueur": "2025-09-01", "source": {{"article": "KALIARTI000053721755"}}, "accords": [{{"texte": "{}"}}]}}}}}}"#, AVENANT)).unwrap();
    let vus = textes_de_salaires_a_porter(&code, &[avec.clone()]).unwrap();
    assert!(vus.len() == 1 && vus[0].contains("etendu_le"), "{:?}", vus);
    // Nos donnees d'aujourd'hui.
    let manquent = textes_de_salaires_a_porter(&code_livre(), &servis).unwrap();
    assert!(manquent.is_empty(), "Des textes de salaires en vigueur que minima-conventionnels.json ne nomme pas : porter leur grille (et leurs tarifs au barème), ou les nommer dans la note de la convention, qui dit pourquoi ils ne se portent pas :\n{}", manquent.join("\n"));
}
