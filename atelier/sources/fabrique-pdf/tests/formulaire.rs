//! Tests de `--champs` et `--remplir` (FORMAT.md, « Remplir un formulaire ») sur un petit
//! formulaire AcroForm FICTIF, écrit à la main ici (comme un outil tiers l'écrirait) : champs texte
//! simples, lecture seule, peigne, multiligne, centré, hiérarchie parent/enfant avec un widget
//! séparé, case à cocher. Les images (PNG, JPEG) sont fabriquées par la crate `image`.

use std::path::Path;

use lopdf::{Document, Object, ObjectId};
use serde_json::{json, Value};

pub mod commun;
use commun::{chemin, dossier_temp, flux, pdf_a_la_main, textes};

// Les numéros d'objets du formulaire d'essai.
const PAGE1: ObjectId = (3, 0);
const PAGE2: ObjectId = (4, 0);
const CENTRE: ObjectId = (13, 0);
const CONTENU_PAGE1: &str = "q 1 0 0 1 0 0 cm\nBT /F1 12 Tf 50 780 Td (Page un) Tj ET\n";
const CONTENU_PAGE2: &str = "BT /F1 12 Tf 50 780 Td (Page deux) Tj ET\n";

/// Le formulaire d'essai : deux pages 595 × 842 (`rotation` : le `/Rotate` de la page 2).
///
/// | champ | page | rect | particularité |
/// |---|---|---|---|
/// | NOM | 1 | 100 700 300 716 | texte, `/DA` à lui |
/// | CODE | 1 | 100 680 200 696 | lecture seule, `/V (Été)` |
/// | PEIGNE | 1 | 100 650 140 666 | peigne, `/MaxLen 2` |
/// | NOTE | 1 | 100 500 200 560 | multiligne |
/// | CENTRE | 2 | 100 700 200 716 | `/Q 1`, `/V` en UTF-16BE « Łuca » |
/// | PARENT.ENFANT | 2 | 100 600 300 620 | widget séparé du champ |
/// | CASE | 2 | 100 500 112 512 | case à cocher cochée |
fn formulaire(rotation: Option<i64>) -> Vec<u8> {
    let rotate = rotation.map(|r| format!(" /Rotate {}", r)).unwrap_or_default();
    let widget = |ft: &str, ff: &str, rect: &str, extra: &str| -> String {
        format!("<< /Type /Annot /Subtype /Widget /F 4 /FT /{} {} /Rect [{}] {} >>", ft, ff, rect, extra)
    };
    let objets = vec![
        // 1
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 8 0 R >>".to_string(),
        // 2 : la police et le cadre sont hérités par les pages
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 595 842] \
         /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>"
            .to_string(),
        // 3
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Annots [9 0 R 10 0 R 11 0 R 12 0 R] >>".to_string(),
        // 4
        format!("<< /Type /Page /Parent 2 0 R /Contents 6 0 R /Annots [13 0 R 16 0 R 17 0 R]{} >>", rotate),
        // 5, 6
        flux("", CONTENU_PAGE1),
        flux("", CONTENU_PAGE2),
        // 7
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        // 8
        "<< /Fields [9 0 R 10 0 R 11 0 R 12 0 R 13 0 R 14 0 R 17 0 R] /DA (/Helv 7 Tf 0 g) \
         /DR << /Font << /Helv 7 0 R >> >> >>"
            .to_string(),
        // 9 NOM
        widget("Tx", "/T (NOM) /DA (/Helv 7 Tf 0 g)", "100 700 300 716", ""),
        // 10 CODE (lecture seule)
        widget("Tx", "/T (CODE) /Ff 1", "100 680 200 696", "/V (\\311t\\351)"),
        // 11 PEIGNE (bit 25)
        widget("Tx", "/T (PEIGNE) /Ff 16777216 /MaxLen 2", "100 650 140 666", ""),
        // 12 NOTE (multiligne, bit 13)
        widget("Tx", "/T (NOTE) /Ff 4096", "100 500 200 560", ""),
        // 13 CENTRE
        widget("Tx", "/T (CENTRE) /Q 1", "100 700 200 716", "/V <FEFF0141007500630061>"),
        // 14 PARENT
        "<< /T (PARENT) /FT /Tx /Kids [15 0 R] >>".to_string(),
        // 15 ENFANT
        "<< /T (ENFANT) /Parent 14 0 R /Kids [16 0 R] >>".to_string(),
        // 16 le widget d'ENFANT : sans nom
        "<< /Type /Annot /Subtype /Widget /F 4 /Parent 15 0 R /Rect [100 600 300 620] >>".to_string(),
        // 17 CASE
        widget("Btn", "/T (CASE)", "100 500 112 512", "/V /Oui /AS /Oui"),
    ];
    pdf_a_la_main(&objets)
}

fn charge(o: &[u8]) -> Document {
    Document::load_mem(o).unwrap()
}

/// Les champs, tels que `--champs` les écrit.
fn champs(o: &[u8]) -> Value {
    serde_json::from_str(&fabrique_pdf::formulaire::champs_json(o).unwrap_or_else(|e| panic!("{}", e.phrase))).unwrap()
}

/// Le remplissage en texte, lu par la porte (`--remplir`).
fn remplir(o: &[u8], d: Value) -> Result<Vec<u8>, String> {
    fabrique_pdf::forme::Remplissage::lire(&d.to_string())
        .and_then(|r| fabrique_pdf::formulaire::remplir(o, &r))
        .map_err(|e| e.phrase)
}

fn remplir_ok(o: &[u8], d: Value) -> Vec<u8> {
    remplir(o, d).unwrap_or_else(|e| panic!("refus inattendu : {}", e))
}

fn valeur_pdf(doc: &Document, id: ObjectId) -> Vec<u8> {
    match doc.get_dictionary(id).unwrap().get(b"V").unwrap() {
        Object::String(s, _) => s.clone(),
        autre => panic!("/V n'est pas une chaîne : {:?}", autre),
    }
}

#[test]
fn remplir_le_texte_s_extrait_du_resultat() {
    let d = dossier_temp("formulaire-texte");
    let entree = formulaire(None);
    let sortie = remplir_ok(&entree, json!({"format": 3, "champs": {"NOM": "Dupont Élodie", "CENTRE": "Łukasz"}}));
    let p = d.join("rempli.pdf");
    std::fs::write(&p, &sortie).unwrap();
    let t = textes(&chemin(&p));
    assert_eq!(t.len(), 2);
    assert!(t[0].contains("Dupont Élodie"), "{:?}", t[0]);
    assert!(t[1].contains("Łukasz"), "{:?}", t[1]);
    // la bibliothèque dit la même chose
    let (pages, _) = fabrique_pdf::lecture::texte(&p).unwrap();
    assert!(pages[0].lu().unwrap().contains("Dupont Élodie"));
    // Łukasz s'écrit en PDFDocEncoding (Ł = 0x95) ; un caractère hors de PDFDocEncoding passe en UTF-16BE
    assert_eq!(valeur_pdf(&charge(&sortie), CENTRE), b"\x95ukasz");
    assert_eq!(champs(&sortie)["CENTRE"]["valeur"], json!("Łukasz"));
    let hongrois = remplir_ok(&formulaire(None), json!({"format": 3, "champs": {"CENTRE": "Őrs"}}));
    let v = valeur_pdf(&charge(&hongrois), CENTRE);
    assert_eq!(&v[..2], &[0xFE, 0xFF]);
    assert_eq!(champs(&hongrois)["CENTRE"]["valeur"], json!("Őrs"));
}

const SVG_TEXTE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"40\" viewBox=\"0 0 100 40\">\
    <rect x=\"1\" y=\"1\" width=\"98\" height=\"38\" fill=\"none\" stroke=\"#0000ff\"/>\
    <text x=\"8\" y=\"26\" font-family=\"Helvetica\" font-size=\"18\" fill=\"#0000ff\">Cachet</text></svg>";

fn png(d: &Path, nom: &str, l: u32, h: u32, transparent: bool) -> String {
    let p = d.join(nom);
    if transparent {
        let img = image::RgbaImage::from_fn(l, h, |x, y| {
            image::Rgba([(x * 5) as u8, (y * 9) as u8, 128, if x < 4 { 0 } else { 255 }])
        });
        img.save(&p).unwrap();
    } else {
        let img = image::RgbImage::from_fn(l, h, |x, y| image::Rgb([(x * 5) as u8, (y * 9) as u8, 128]));
        img.save(&p).unwrap();
    }
    chemin(&p)
}

/// Les identifiants du `/Contents` d'une page (toujours un tableau après une pose d'image).
fn contenus(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    match doc.get_dictionary(page).unwrap().get(b"Contents").unwrap() {
        Object::Array(v) => v.iter().map(|o| o.as_reference().unwrap()).collect(),
        Object::Reference(id) => vec![*id],
        _ => panic!("contenu inattendu"),
    }
}

fn texte_flux(doc: &Document, id: ObjectId) -> String {
    let s = doc.get_object(id).unwrap().as_stream().unwrap();
    String::from_utf8(s.decompressed_content().unwrap_or_else(|_| s.content.clone())).unwrap()
}

#[test]
fn remplir_garde_le_formulaire_recu_et_n_ajoute_qu_une_police_par_fichier() {
    // Les valeurs et le texte d'un SVG (un cachet) s'écrivent avec un seul sous-ensemble de Liberation Sans ; le
    // formulaire reçu reste en tête, octet pour octet (une mise à jour incrémentale, ISO 32000-1, 7.5.6).
    let recu = formulaire(None);
    let sortie = remplir_ok(
        &recu,
        json!({"format": 3, "champs": {"NOM": "Dupont"}, "images": [{"page": 1, "rect": [300, 100, 400, 160], "marge": 0, "svg": SVG_TEXTE}]}),
    );
    assert!(sortie.starts_with(&recu), "le formulaire reçu reste en tête");
    let doc = charge(&sortie);
    let polices: Vec<String> = doc
        .objects
        .values()
        .filter_map(|o| o.as_dict().ok())
        .filter(|d| d.get(b"Subtype").and_then(|s| s.as_name()).ok() == Some(&b"Type0"[..]))
        .map(|d| String::from_utf8_lossy(d.get(b"BaseFont").unwrap().as_name().unwrap()).into_owned())
        .collect();
    assert_eq!(polices.iter().filter(|p| p.ends_with("+LiberationSans")).count(), 1, "{:?}", polices);
}

#[test]
fn image_le_contenu_ancien_est_intact_et_les_images_viennent_par_dessus() {
    let d = dossier_temp("formulaire-ordre");
    let f = png(&d, "a.png", 10, 10, true);
    let e = formulaire(None);
    let avant = charge(&e);
    let sortie = remplir_ok(
        &e,
        json!({"format": 3, "champs": {"NOM": "Bonjour"}, "images": [
            {"page": 1, "rect": [10, 10, 60, 60], "marge": 0, "fichier": f},
            {"page": 1, "rect": [70, 10, 120, 60], "marge": 0, "svg": SVG_TEXTE}]}),
    );
    let doc = charge(&sortie);
    let ids = contenus(&doc, PAGE1);
    // q, le flux d'origine (le même objet), les Q qui referment (celui de la page + 1 resté ouvert),
    // puis les images
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[1], (5, 0), "le flux ancien est le même objet");
    assert_eq!(texte_flux(&doc, ids[0]).trim(), "q");
    assert_eq!(texte_flux(&doc, ids[1]), CONTENU_PAGE1);
    assert_eq!(texte_flux(&doc, ids[2]).trim(), "Q\nQ");
    let origine = avant.get_object((5, 0)).unwrap().as_stream().unwrap();
    assert_eq!(doc.get_object((5, 0)).unwrap().as_stream().unwrap().content, origine.content);
    let images = texte_flux(&doc, ids[3]);
    assert!(images.matches(" cm\n").count() == 2 && images.contains("/PPImage1 Do") && images.contains("/PPImage2 Do"), "{}", images);
    assert!(images.starts_with("q\n") && images.trim_end().ends_with('Q'), "{}", images);
    // les ressources héritées (la police F1) sont recopiées dans la page avec les images en plus
    let res = doc.get_dictionary(PAGE1).unwrap().get(b"Resources").unwrap().as_dict().unwrap();
    assert!(res.get(b"Font").unwrap().as_dict().unwrap().has(b"F1"));
    let xo = res.get(b"XObject").unwrap().as_dict().unwrap();
    assert!(xo.has(b"PPImage1") && xo.has(b"PPImage2"));
    // la page 2 n'a pas bougé
    assert!(matches!(doc.get_dictionary(PAGE2).unwrap().get(b"Contents").unwrap(), Object::Reference((6, 0))));
    // le texte de la page et le champ rempli s'extraient toujours
    let p = d.join("sortie.pdf");
    std::fs::write(&p, &sortie).unwrap();
    let t = textes(&chemin(&p));
    assert!(t[0].contains("Page un") && t[0].contains("Bonjour"), "{:?}", t[0]);
    assert!(t[1].contains("Page deux"));
}
