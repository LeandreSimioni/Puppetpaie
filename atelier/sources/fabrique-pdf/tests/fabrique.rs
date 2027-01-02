//! Ce que la fabrique de PDF ecrit, relu par lopdf et par ttf-parser : ses objets, ses polices, ses caracteres.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fabrique_pdf::mesure;
use lopdf::content::Content;
use lopdf::{Document, Object};
use serde_json::{json, Value};

fn exemples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("exemples")
}

fn dossier_temp(nom: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(nom);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Un chemin en UTF-8 avec des barres obliques (valable aussi sous Windows).
fn chemin(p: &Path) -> String {
    p.to_str().unwrap().replace('\\', "/")
}

/// La description en texte, lue par la porte (`Description::lire`) : ces tests éprouvent FORMAT.md.
fn fabriquer(v: &Value) -> Result<Vec<u8>, String> {
    fabrique_pdf::Description::lire(&v.to_string()).and_then(|d| fabrique_pdf::fabriquer(&d)).map_err(|r| r.phrase)
}

fn ok(v: &Value) -> Vec<u8> {
    fabriquer(v).unwrap_or_else(|e| panic!("refus inattendu : {}", e))
}

/// Une description minimale, marges de 50 sur une page de 400 x 500.
fn base(blocs: Vec<Value>) -> Value {
    json!({
        "format": 1,
        "page": {"largeur": 400, "hauteur": 500,
                 "marges": {"haut": 50, "droite": 50, "bas": 50, "gauche": 50}},
        "police": {"taille": 10, "interligne": mesure!("1.25"), "couleur": "#000000"},
        "documents": [{"blocs": blocs}]
    })
}

/// `objet`, chaque clé de `plus` posée dessus.
fn avec(mut objet: Value, plus: Value) -> Value {
    for (k, v) in plus.as_object().unwrap() {
        objet[k] = v.clone();
    }
    objet
}

/// Un morceau maigre et droit.
fn m(texte: &str) -> Value {
    json!({"texte": texte, "gras": false, "italique": false})
}

/// Un paragraphe à gauche, tel quel, sans espace ni retrait ; `plus` dit le reste.
fn paragraphe(morceaux: Vec<Value>, plus: Value) -> Value {
    avec(json!({"type": "paragraphe", "morceaux": morceaux, "alignement": "gauche", "majuscules": false,
                "espace_avant": 0, "espace_apres": 0, "retrait": 0}), plus)
}

fn para(texte: &str) -> Value {
    paragraphe(vec![m(texte)], json!({}))
}

fn image_bloc(chemin: &str, largeur: i64) -> Value {
    json!({"type": "image", "chemin": chemin, "largeur": largeur, "hauteur": largeur})
}

fn face(nom: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("polices")
            .join(nom),
    )
    .unwrap()
}

/// Les polices du PDF, par nom PostScript sans l'étiquette du sous-ensemble, triées : chacune est
/// embarquée (`FontFile2`) et le fichier ne porte que les glyphes imprimés.
fn noms_de_polices(pdf: &[u8]) -> Vec<String> {
    let doc = Document::load_mem(pdf).unwrap();
    let mut noms: Vec<String> = doc
        .objects
        .values()
        .filter_map(|o| match o {
            Object::Dictionary(d) if d.get(b"Subtype").ok().and_then(|s| s.as_name().ok()) == Some(b"Type0") => {
                let base = d.get(b"BaseFont").unwrap().as_name_str().unwrap();
                let (etiquette, nom) = base.split_once('+').expect("nom de sous-ensemble ABCDEF+Nom");
                assert!(etiquette.len() == 6 && etiquette.chars().all(|c| c.is_ascii_uppercase()), "{}", base);
                Some(nom.to_string())
            }
            _ => None,
        })
        .collect();
    noms.sort();
    noms
}

/// Le texte d'une chaîne du PDF écrite avec une police en sous-ensemble : deux octets par
/// caractère, le point de code Unicode lui-même.
fn caracteres(octets: &[u8]) -> Vec<char> {
    assert_eq!(octets.len() % 2, 0, "codes de deux octets attendus : {:?}", octets);
    octets
        .chunks(2)
        .map(|c| char::from_u32(((c[0] as u32) << 8) | c[1] as u32).unwrap())
        .collect()
}

/// Toutes les lignes de texte du PDF (un bloc BT..ET = une ligne), page par page.
fn lignes(pdf: &[u8]) -> Vec<String> {
    let doc = Document::load_mem(pdf).unwrap();
    let mut out = Vec::new();
    for id in doc.get_pages().values() {
        let contenu = doc.get_page_content(*id).unwrap();
        let mut texte = String::new();
        for op in Content::decode(&contenu).unwrap().operations {
            match op.operator.as_str() {
                "BT" => texte.clear(),
                "Tj" => texte.extend(caracteres(op.operands[0].as_str().unwrap())),
                "TJ" => {
                    for m in op.operands[0].as_array().unwrap() {
                        if let Object::String(b, _) = m {
                            texte.extend(caracteres(b));
                        }
                    }
                }
                "ET" if !texte.is_empty() => out.push(texte.clone()),
                _ => {}
            }
        }
    }
    out
}

/// Le nom des XObjects de la page (1 = première) dont le sous-type est `sous_type`.
fn xobjects(pdf: &[u8], page: usize, sous_type: &str) -> usize {
    let doc = Document::load_mem(pdf).unwrap();
    let (_, id) = doc.get_pages().into_iter().nth(page - 1).unwrap();
    let (res, ids) = doc.get_page_resources(id);
    let res = match res {
        Some(r) => r,
        None => match ids.first().and_then(|i| doc.get_dictionary(*i).ok()) {
            Some(r) => r,
            None => return 0,
        },
    };
    let xo = match res.get(b"XObject").ok().and_then(|o| o.as_dict().ok()) {
        Some(x) => x,
        None => return 0,
    };
    xo.iter()
        .filter(|(_, o)| {
            let obj = match o {
                Object::Reference(r) => doc.get_object(*r).unwrap(),
                o => o,
            };
            match obj {
                Object::Stream(s) => s
                    .dict
                    .get(b"Subtype")
                    .ok()
                    .and_then(|s| s.as_name().ok())
                    .map(|n| n == sous_type.as_bytes())
                    .unwrap_or(false),
                _ => false,
            }
        })
        .count()
}

fn texte_complet(pdf: &[u8]) -> String {
    lignes(pdf).join("\n")
}

/// Le texte de chaque page, extrait par `lecture::texte` de la fabrique (ce que faisait `get_text()`).
fn texte_des_pages(pdf: &[u8], nom: &str) -> Vec<String> {
    let p = ecrire(nom, pdf);
    let (pages, avertissements) =
        fabrique_pdf::lecture::texte(&p).unwrap_or_else(|r| panic!("lecture : {}", r.phrase));
    assert!(avertissements.is_empty(), "{:?}", avertissements);
    pages.iter().map(|t| t.lu().unwrap_or_else(|r| panic!("lecture : {}", r.phrase))).collect()
}

fn ecrire(nom: &str, pdf: &[u8]) -> PathBuf {
    let p = dossier_temp("pdf").join(nom);
    std::fs::write(&p, pdf).unwrap();
    p
}

#[test]
fn une_image_qui_ne_se_lit_pas_laisse_sortir_le_document() {
    let dossier = dossier_temp("illisibles");
    let faux = dossier.join("faux.png");
    std::fs::write(&faux, b"ceci n'est pas une image").unwrap();
    let png = std::fs::read(exemples().join("signature.png")).unwrap();
    let tronque = dossier.join("tronque.png");
    std::fs::write(&tronque, &png[..png.len() / 2]).unwrap();
    for illisible in ["/nulle/part/absente.png".to_string(), chemin(&faux), chemin(&tronque)] {
        let mut v = base(vec![para("avant"), image_bloc(&illisible, 50), para("après")]);
        v["logo"] = json!({"chemin": illisible, "largeur": 50, "marge_haut": 0, "marge_droite": 0});
        let pdf = ok(&v);
        assert_eq!(xobjects(&pdf, 1, "Image"), 0);
        assert_eq!(texte_complet(&pdf).split_whitespace().collect::<Vec<_>>(), ["avant", "après"]);
    }
}

#[test]
fn une_lettre_que_la_police_n_a_pas_se_voit_en_carre() {
    let pdf = ok(&base(vec![para("un idéogramme : 漢, sourire 😀, tab\tici")]));
    assert_eq!(texte_complet(&pdf), "un idéogramme : □, sourire □, tab ici");
    // Et le texte reste intact pour ce qui est permis : l'espace insécable.
    let pdf = ok(&base(vec![para("10\u{a0}000\u{a0}€")]));
    assert_eq!(texte_complet(&pdf), "10\u{a0}000\u{a0}€");
}

fn description_exemple() -> Value {
    let texte = std::fs::read_to_string(exemples().join("contrat.json")).unwrap();
    let texte = texte.replace("@EXEMPLES@", &chemin(&exemples()));
    serde_json::from_str(&texte).unwrap()
}

#[test]
fn les_objets_du_pdf_sont_ordonnes_et_le_fichier_se_relit() {
    // Le fichier passe lopdf sans objet manquant : toute référence pointe un objet existant.
    let pdf = ok(&description_exemple());
    let doc = Document::load_mem(&pdf).unwrap();
    let mut vus: BTreeMap<u32, ()> = BTreeMap::new();
    for ((n, _), _) in doc.objects.iter() {
        vus.insert(*n, ());
    }
    fn refs(o: &Object, out: &mut Vec<u32>) {
        match o {
            Object::Reference((n, _)) => out.push(*n),
            Object::Array(a) => a.iter().for_each(|x| refs(x, out)),
            Object::Dictionary(d) => d.iter().for_each(|(_, x)| refs(x, out)),
            Object::Stream(s) => s.dict.iter().for_each(|(_, x)| refs(x, out)),
            _ => {}
        }
    }
    let mut toutes = Vec::new();
    for o in doc.objects.values() {
        refs(o, &mut toutes);
    }
    for r in doc.trailer.iter().flat_map(|(_, o)| {
        let mut v = Vec::new();
        refs(o, &mut v);
        v
    }) {
        toutes.push(r);
    }
    assert!(!toutes.is_empty());
    for r in toutes {
        assert!(vus.contains_key(&r), "référence pendante vers {}", r);
    }
}

const NOMS: [&str; 3] = ["Łukasz Wójcik", "Zoë", "Ştefan"];

/// Les objets d'une police du PDF (nom PostScript sans l'étiquette) : (dictionnaire de la police
/// composée, octets du fichier de police, `CIDToGIDMap`, table `ToUnicode`).
fn police_embarquee(pdf: &[u8], nom: &str) -> (lopdf::Dictionary, Vec<u8>, Vec<u8>, String) {
    let doc = Document::load_mem(pdf).unwrap();
    let flux = |o: &Object| -> Vec<u8> {
        let id = o.as_reference().unwrap();
        let s = doc.get_object(id).unwrap().as_stream().unwrap();
        s.decompressed_content().unwrap_or_else(|_| s.content.clone())
    };
    for o in doc.objects.values() {
        let Object::Dictionary(d) = o else { continue };
        if d.get(b"Subtype").ok().and_then(|s| s.as_name().ok()) != Some(b"Type0") {
            continue;
        }
        let base = d.get(b"BaseFont").unwrap().as_name_str().unwrap();
        if !base.ends_with(&format!("+{}", nom)) {
            continue;
        }
        let descendante = d.get(b"DescendantFonts").unwrap().as_array().unwrap()[0].as_dict().unwrap();
        let descripteur = doc
            .get_dictionary(descendante.get(b"FontDescriptor").unwrap().as_reference().unwrap())
            .unwrap();
        let fichier = flux(descripteur.get(b"FontFile2").unwrap());
        let cid_gid = flux(descendante.get(b"CIDToGIDMap").unwrap());
        let tounicode = String::from_utf8(flux(d.get(b"ToUnicode").unwrap())).unwrap();
        return (d.clone(), fichier, cid_gid, tounicode);
    }
    panic!("police {} absente", nom);
}

/// Pour chaque caractère de `texte`, le glyphe du sous-ensemble (par `CIDToGIDMap`) a la même
/// largeur et le même dessin que celui de la police d'origine, et la table `ToUnicode` rend le
/// caractère : c'est ce qui fait que le texte extrait est exact.
/// La table `ToUnicode` rend `c` pour le code `c` (une plage `<début> <fin> <début>` qui le contient).
fn rend_lui_meme(tounicode: &str, c: char) -> bool {
    let n = c as u32;
    tounicode.lines().any(|l| {
        let h: Vec<u32> = l.split_whitespace().filter_map(|m| u32::from_str_radix(m.trim_matches(|x| x == '<' || x == '>'), 16).ok()).collect();
        h.len() == 3 && h[0] == h[2] && h[0] <= n && n <= h[1]
    })
}

fn verifier_police(pdf: &[u8], nom: &str, fichier_origine: &str, texte: &str) {
    let (_, sous, cid_gid, tounicode) = police_embarquee(pdf, nom);
    let origine = face(fichier_origine);
    let f0 = ttf_parser::Face::parse(&origine, 0).unwrap();
    let f1 = ttf_parser::Face::parse(&sous, 0).expect("le sous-ensemble est un TTF lisible");
    let distincts: std::collections::BTreeSet<char> = texte.chars().collect();
    // Le sous-ensemble ne porte que les glyphes employés, le .notdef et les composants des lettres
    // accentuées (la police en a 2 600).
    assert!(
        (f1.number_of_glyphs() as usize) < 2 * distincts.len() + 4,
        "{} glyphes pour {} caractères",
        f1.number_of_glyphs(),
        distincts.len()
    );
    assert!(sous.len() < 40_000, "sous-ensemble de {} octets", sous.len());
    for c in distincts {
        let g0 = f0.glyph_index(c).unwrap_or_else(|| panic!("{:?} absent de {}", c, fichier_origine));
        let i = 2 * c as usize;
        let g1 = ttf_parser::GlyphId(((cid_gid[i] as u16) << 8) | cid_gid[i + 1] as u16);
        assert_ne!(g1.0, 0, "{:?} sans glyphe", c);
        assert_eq!(f0.glyph_hor_advance(g0), f1.glyph_hor_advance(g1), "largeur de {:?}", c);
        assert_eq!(f0.glyph_bounding_box(g0), f1.glyph_bounding_box(g1), "dessin de {:?}", c);
        assert!(
            rend_lui_meme(&tounicode, c),
            "ToUnicode ne rend pas {:?}",
            c
        );
    }
}

#[test]
fn les_noms_hors_windows_1252_s_impriment_et_s_extraient_justes() {
    let phrase = format!("Entre la compagnie et {}, {} et {}.", NOMS[0], NOMS[1], NOMS[2]);
    let pdf = ok(&base(vec![
        para(&phrase),
        paragraphe(vec![m("Gras : "), json!({"texte": NOMS[0], "gras": true, "italique": false})], json!({})),
    ]));
    // Le flux : ce que le fichier dit imprimer.
    assert_eq!(texte_complet(&pdf), format!("{}\nGras : {}", phrase, NOMS[0]));
    // Chaque glyphe est le bon, la table ToUnicode rend le caractère.
    verifier_police(&pdf, "LiberationSans", "LiberationSans-Regular.ttf", &format!("{}Gras : ", phrase));
    verifier_police(&pdf, "LiberationSans-Bold", "LiberationSans-Bold.ttf", NOMS[0]);
    // Rien d'autre n'est embarqué (ni l'italique, ni Serif, ni Mono) : un contrat de cette taille
    // pèse quelques dizaines de Ko, pas les 1,6 Mo des fichiers.
    assert_eq!(noms_de_polices(&pdf), ["LiberationSans", "LiberationSans-Bold"]);
    assert!(pdf.len() < 60_000, "{} octets", pdf.len());

    let sortie = texte_des_pages(&pdf, "noms_exotiques.pdf")[0].clone();
    // Le texte extrait par la fabrique est exactement le texte imprimé (les retours à la ligne
    // de la mise en page mis à part).
    let attendu = format!("{} Gras : {}", phrase, NOMS[0]);
    let obtenu = sortie.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(obtenu, attendu);
    for n in NOMS {
        assert!(sortie.contains(n), "la lecture n'a pas extrait {:?} : {}", n, sortie);
    }
}
