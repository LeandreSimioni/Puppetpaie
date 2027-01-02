//! Tests de `--marquer` : un texte en pied de chaque page d'un PDF existant (6 pt, gris 0,45, à
//! 34 pt du bord gauche, ligne de base à 12 pt du bas), en Liberation Sans sous-ensemble avec sa table `ToUnicode`, sans toucher aux flux existants.

use lopdf::content::Content;
use lopdf::{Document, Object, ObjectId};

pub mod commun;
use commun::{chemin, dossier_temp, flux, lancer, pdf_a_la_main, textes};

fn marquer(entree: &str, sortie: &str, texte: &str) -> std::process::Output {
    lancer(&["--marquer", entree, sortie, texte])
}

/// Les identifiants des flux de `/Contents` d'une page.
fn contenus(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    let c = doc.get_dictionary(page).unwrap().get(b"Contents").unwrap();
    match c {
        Object::Array(v) => v.iter().map(|o| o.as_reference().unwrap()).collect(),
        Object::Reference(id) => match doc.get_object(*id).unwrap() {
            Object::Array(v) => v.iter().map(|o| o.as_reference().unwrap()).collect(),
            _ => vec![*id],
        },
        _ => panic!("contenu inattendu"),
    }
}

fn flux_decode(doc: &Document, id: ObjectId) -> String {
    let s = doc.get_object(id).unwrap().as_stream().unwrap();
    String::from_utf8(s.decompressed_content().unwrap_or_else(|_| s.content.clone())).unwrap()
}

#[test]
fn position_pied_a_34_et_12_du_bas_selon_le_cadre_et_la_rotation() {
    let d = dossier_temp("marquage-position");
    let page = "BT /F1 12 Tf 50 700 Td (Texte) Tj ET\n";
    let ressources = "/Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >>";
    let cas = [
        // (attributs de la page, la matrice et la position attendues)
        ("/MediaBox [0 0 595 842]", "1 0 0 1 34 12 Tm"),
        ("/MediaBox [0 0 595 842] /CropBox [10 20 310 420]", "1 0 0 1 44 32 Tm"),
        ("/MediaBox [0 0 300 400] /Rotate 90", "0 1 -1 0 288 34 Tm"),
        ("/MediaBox [0 0 300 400] /Rotate 180", "-1 0 0 -1 266 388 Tm"),
        ("/MediaBox [0 0 300 400] /Rotate 270", "0 -1 1 0 12 366 Tm"),
    ];
    for (k, (attributs, attendu)) in cas.iter().enumerate() {
        let objets = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            format!("<< /Type /Page /Parent 2 0 R /Contents 4 0 R {} {} >>", attributs, ressources),
            flux("", page),
        ];
        let entree = d.join(format!("p{}.pdf", k));
        std::fs::write(&entree, pdf_a_la_main(&objets)).unwrap();
        let sortie = d.join(format!("m{}.pdf", k));
        let r = marquer(&chemin(&entree), &chemin(&sortie), "Pied");
        assert_eq!(r.status.code(), Some(0), "{}", String::from_utf8_lossy(&r.stderr));
        let doc = Document::load(&sortie).unwrap();
        let id = *doc.get_pages().values().next().unwrap();
        let marque = flux_decode(&doc, *contenus(&doc, id).last().unwrap());
        assert!(marque.contains(attendu), "{} : {:?} ne contient pas {}", attributs, marque, attendu);
    }
}

#[test]
fn les_flux_existants_ne_sont_pas_touches_et_l_etat_graphique_est_rendu() {
    // Un contenu qui change la matrice et laisse un `q` ouvert : la marque doit tout de même
    // partir d'un état neuf.
    let d = dossier_temp("marquage-etat");
    let page = "q 2 0 0 2 0 0 cm\nBT /F1 12 Tf 10 100 Td (Dessus) Tj ET\n";
    let objets = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 595 842] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>".to_string(),
        flux("", page),
    ];
    let entree = d.join("ouvert.pdf");
    std::fs::write(&entree, pdf_a_la_main(&objets)).unwrap();
    let sortie = d.join("ouvert-marque.pdf");
    assert_eq!(marquer(&chemin(&entree), &chemin(&sortie), "Pied").status.code(), Some(0));

    let avant = Document::load(&entree).unwrap();
    let apres = Document::load(&sortie).unwrap();
    let id_avant = *avant.get_pages().values().next().unwrap();
    let id_apres = *apres.get_pages().values().next().unwrap();
    let anciens = contenus(&avant, id_avant);
    let nouveaux = contenus(&apres, id_apres);
    // q, l'ancien flux (même objet, mêmes octets), les Q, la marque
    assert_eq!(nouveaux.len(), anciens.len() + 3, "{:?}", nouveaux);
    assert_eq!(flux_decode(&apres, nouveaux[0]).trim(), "q");
    assert_eq!(nouveaux[1], anciens[0]);
    assert_eq!(flux_decode(&apres, nouveaux[1]), flux_decode(&avant, anciens[0]));
    assert_eq!(flux_decode(&apres, nouveaux[2]), "Q\nQ\n", "un q resté ouvert, plus le nôtre");
    // le contenu entier est équilibré : autant de q que de Q
    let tout: String = nouveaux.iter().map(|i| flux_decode(&apres, *i)).collect::<Vec<_>>().join("\n");
    let ops = Content::decode(tout.as_bytes()).unwrap().operations;
    let q = ops.iter().filter(|o| o.operator == "q").count();
    let grand_q = ops.iter().filter(|o| o.operator == "Q").count();
    assert_eq!(q, grand_q, "{}", tout);
    // l'extraction : le texte d'origine puis la marque
    assert_eq!(textes(&chemin(&sortie)), vec!["Dessus\nPied\n"]);
}

#[test]
fn les_ressources_partagees_par_un_noeud_pages_ne_sont_pas_modifiees() {
    let d = dossier_temp("marquage-ressources");
    let objets = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 595 842] \
         /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>"
            .to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>".to_string(),
        flux("", "BT /F1 12 Tf 10 100 Td (Un) Tj ET"),
        flux("", "BT /F1 12 Tf 10 100 Td (Deux) Tj ET"),
    ];
    let entree = d.join("partage.pdf");
    std::fs::write(&entree, pdf_a_la_main(&objets)).unwrap();
    let sortie = d.join("partage-marque.pdf");
    assert_eq!(marquer(&chemin(&entree), &chemin(&sortie), "Pied").status.code(), Some(0));
    assert_eq!(textes(&chemin(&sortie)), vec!["Un\nPied\n", "Deux\nPied\n"]);
    let doc = Document::load(&sortie).unwrap();
    // le nœud Pages garde ses ressources d'origine : pas de police de marque
    let racine = doc.catalog().unwrap().get(b"Pages").unwrap().as_reference().unwrap();
    let pages = doc.get_dictionary(racine).unwrap();
    let polices = pages.get(b"Resources").unwrap().as_dict().unwrap().get(b"Font").unwrap().as_dict().unwrap();
    assert_eq!(polices.len(), 1);
    // chaque page a les siennes, avec la police d'origine et celle de la marque
    for (_, id) in doc.get_pages() {
        let p = doc.get_dictionary(id).unwrap().get(b"Resources").unwrap().as_dict().unwrap();
        let f = p.get(b"Font").unwrap().as_dict().unwrap();
        assert!(f.has(b"F1") && f.has(b"PPMarque"), "{:?}", f);
    }
}
