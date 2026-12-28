//! Les formulaires AcroForm d'un PDF existant (FORMAT.md, « Remplir un formulaire ») :
//!
//! - `champs` (`fabrique-pdf --champs a.pdf`) : chaque champ, son nom complet, sa valeur, sa page
//!   et son rectangle — ce que `PdfReader(...).get_fields()` de PyPDF et `page.widgets()` de PyMuPDF
//!   rendaient ;
//! - `remplir` (`fabrique-pdf --remplir entree.pdf sortie.pdf`, JSON sur l'entrée standard) :
//!   écrit des champs texte avec une apparence (`/AP`) **régénérée** — le PDF se lit pareil dans
//!   tous les lecteurs, même ceux qui ne refont pas les apparences — et pose des images (SVG, PNG,
//!   JPEG) dans des rectangles de pages existantes, marges et proportions gardées.
//!
//! C'est ce que faisait PyMuPDF pour l'attestation employeur rematérialisée (AER) de France
//! Travail : remplir le cadre 5, poser la signature dans la case signature et le cachet dans la
//! case cachet.
//!
//! L'apparence d'un champ texte suit celle que MuPDF écrivait (mesurée sur les AER) : découpe à
//! 1 pt du bord, texte à 2 pt du bord, ligne de base à `(h − corps) / 2 + 0,2 corps` du bas pour
//! une ligne, cases en peigne (`Comb`) d'un caractère centré chacune, lignes de `1,116 corps` en
//! multiligne en partant du haut. La police est Liberation Sans (les métriques d'Helvetica)
//! embarquée en sous-ensemble : tout caractère qu'elle a s'écrit, et le texte se lit pareil
//! partout ; `/DA` n'est pas touché (un lecteur qui refait l'apparence garde la police du
//! formulaire).
//!
//! Les flux de contenu des pages ne sont pas touchés : une page qui reçoit une image voit son
//! contenu devenir `q`, les anciens flux, les `Q` qui les referment, puis le flux des images
//! (comme `--marquer`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use serde::Serialize;

use crate::description::{defaut, illisible, refus, Refus};
use crate::forme::{AjoutDeChamps, Alignement, Remplissage};
use crate::lecture;
use crate::marquage::{flux_existants, q_ouverts};
use crate::marquage::nb;
use crate::mesure;
use crate::mesure::Mesure;
use std::num::NonZeroI64;


/// Arrondi à deux décimales, pour le JSON rendu.
fn r2(v: Mesure) -> Mesure {
    v.arrondie(2)
}

const Z: Mesure = Mesure::ZERO;

/// Les drapeaux d'un champ qui n'en dit pas (ISO 32000-1, table 220 : `Ff`, « Default value: 0 »).
const FF_PAR_DEFAUT: i64 = 0;
/// La justification d'un champ qui n'en dit pas (table 222 : `Q`, « Default value: 0 (left-justified) »).
const Q_PAR_DEFAUT: i64 = 0;
/// Le corps d'un champ qu'on ajoute sans en dire : 0, le corps automatique (12.7.3.3 : « A zero value for size means
/// that the font shall be auto-sized »).
const CORPS_AUTOMATIQUE: Mesure = Mesure::ZERO;

// ------------------------------------------------------------------ l'arbre des champs

/// Un champ terminal du formulaire, avec ce qu'il hérite de ses parents.
#[derive(Clone)]
struct Champ {
    /// Le nœud qui porte `/V` (le champ lui-même).
    id: ObjectId,
    nom: String,
    ft: Option<Vec<u8>>,
    ff: i64,
    v: Option<Object>,
    da: Option<Vec<u8>>,
    q: i64,
    maxlen: Option<i64>,
    /// Ses annotations (widgets) : lui-même s'il est fusionné avec son widget.
    widgets: Vec<ObjectId>,
}

#[derive(Clone, Default)]
struct Herite {
    ft: Option<Vec<u8>>,
    ff: Option<i64>,
    v: Option<Object>,
    da: Option<Vec<u8>>,
    q: Option<i64>,
    maxlen: Option<i64>,
}

/// Au-delà, un arbre des champs qui ne finit pas (un fichier abîmé) se refuse.
const PROFONDEUR_MAX: usize = 32;

/// Le catalogue du document.
fn catalogue(doc: &Document) -> Result<&Dictionary, Refus> {
    match lecture::directe(&doc.trailer, b"Root") {
        Some(Object::Reference(id)) => lecture::dictionnaire_de(doc, *id),
        Some(_) => illisible("/Root n'est pas une référence"),
        None => illisible("le PDF n'a pas de catalogue (/Root)"),
    }
}

/// Le dictionnaire de l'objet `id`, à changer.
fn dictionnaire_a_changer(doc: &mut Document, id: ObjectId) -> Result<&mut Dictionary, Refus> {
    match doc.objects.get_mut(&id) {
        Some(Object::Dictionary(d)) => Ok(d),
        Some(Object::Stream(s)) => Ok(&mut s.dict),
        Some(_) => illisible(format!("l'objet {} {} n'est pas un dictionnaire", id.0, id.1)),
        None => illisible(format!("l'objet {} {} manque", id.0, id.1)),
    }
}

/// `elements` ajoutés au tableau `cle` de l'objet `id` (`/Annots` d'une page, `/Fields` du formulaire) : le tableau
/// en ligne, ou celui que sa référence désigne ; créé s'il n'existe pas.
fn ajouter_au_tableau(doc: &mut Document, id: ObjectId, cle: &[u8], elements: Vec<Object>) -> Result<(), Refus> {
    match lecture::directe(lecture::dictionnaire_de(doc, id)?, cle).cloned() {
        Some(Object::Reference(tab)) => match doc.objects.get_mut(&tab) {
            Some(Object::Array(v)) => v.extend(elements),
            Some(_) | None => return illisible(format!("{} ne désigne pas un tableau", lecture::nom_de(cle))),
        },
        Some(Object::Array(mut v)) => {
            v.extend(elements);
            dictionnaire_a_changer(doc, id)?.set(cle.to_vec(), Object::Array(v));
        }
        Some(_) => return illisible(format!("{} n'est pas un tableau", lecture::nom_de(cle))),
        None => dictionnaire_a_changer(doc, id)?.set(cle.to_vec(), Object::Array(elements)),
    }
    Ok(())
}

/// Le numéro de l'objet que `o` désigne, exigé indirect (`quoi` le nomme dans un refus).
fn reference(o: &Object, quoi: &str) -> Result<ObjectId, Refus> {
    match o {
        Object::Reference(id) => Ok(*id),
        _ => illisible(format!("{} n'est pas une référence", quoi)),
    }
}

/// Les champs terminaux du formulaire, dans l'ordre de `/Fields`. Un PDF sans formulaire n'en a
/// aucun. `Fields` est exigé dans `/AcroForm`, un tableau de références (ISO 32000-1, table 218).
fn lister(doc: &Document) -> Result<(Vec<Champ>, Option<Vec<u8>>), Refus> {
    let Some(acro) = lecture::lue(doc, catalogue(doc)?, b"AcroForm", lecture::dictionnaire)? else {
        return Ok((Vec::new(), None));
    };
    let da_formulaire = lecture::lue(doc, acro, b"DA", lecture::chaine)?.map(<[u8]>::to_vec);
    let Some(racines) = lecture::lue(doc, acro, b"Fields", lecture::tableau)? else {
        return illisible("/AcroForm n'a pas de /Fields, que la norme exige (ISO 32000-1, table 218)");
    };
    let mut out = Vec::new();
    let mut vus = BTreeSet::new();
    let base = Herite { da: da_formulaire.clone(), ..Herite::default() };
    for r in racines {
        parcourir(doc, reference(r, "un élément de /Fields")?, "", &base, &mut out, &mut vus, 0)?;
    }
    Ok((out, da_formulaire))
}

fn parcourir(
    doc: &Document,
    id: ObjectId,
    parent: &str,
    herite: &Herite,
    out: &mut Vec<Champ>,
    vus: &mut BTreeSet<ObjectId>,
    prof: usize,
) -> Result<(), Refus> {
    if prof > PROFONDEUR_MAX {
        return illisible(format!("l'arbre des champs descend au-delà de {} niveaux", PROFONDEUR_MAX));
    }
    // Un nœud déjà parcouru (cité deux fois) ne donne pas un second champ.
    if !vus.insert(id) {
        return Ok(());
    }
    let d = lecture::dictionnaire_de(doc, id)?;
    let partiel = match lecture::lue(doc, d, b"T", lecture::chaine)? {
        Some(t) => Some(crate::encodages::chaine_de_texte(t)?),
        None => None,
    };
    let nom = match (&partiel, parent.is_empty()) {
        (Some(t), true) => t.clone(),
        (Some(t), false) => format!("{}.{}", parent, t),
        (None, _) => parent.to_string(),
    };
    // ISO 32000-1, tables 220, 222 et 229 : `FT`, `Ff`, `V`, `DA`, `Q` et `MaxLen` s'héritent.
    let mut h = herite.clone();
    if let Some(n) = lecture::lue(doc, d, b"FT", lecture::nom)? {
        h.ft = Some(n.to_vec());
    }
    if let Some(f) = lecture::lue(doc, d, b"Ff", lecture::entier)? {
        h.ff = Some(f);
    }
    if let Some(v) = lecture::valeur(doc, d, b"V")? {
        h.v = Some(v.clone());
    }
    if let Some(da) = lecture::lue(doc, d, b"DA", lecture::chaine)? {
        h.da = Some(da.to_vec());
    }
    if let Some(q) = lecture::lue(doc, d, b"Q", lecture::entier)? {
        h.q = Some(q);
    }
    if let Some(m) = lecture::lue(doc, d, b"MaxLen", lecture::entier)? {
        h.maxlen = Some(m);
    }
    let mut enfants: Vec<ObjectId> = Vec::new();
    if let Some(v) = lecture::lue(doc, d, b"Kids", lecture::tableau)? {
        for o in v {
            enfants.push(reference(o, "un élément de /Kids")?);
        }
    }
    // Les enfants qui ont un nom sont des champs ; les autres sont les widgets de celui-ci.
    let mut champs_enfants = Vec::new();
    let mut widgets = Vec::new();
    for k in enfants {
        match lecture::dictionnaire_de(doc, k)?.has(b"T") {
            true => champs_enfants.push(k),
            false => widgets.push(k),
        }
    }
    for k in &champs_enfants {
        parcourir(doc, *k, &nom, &h, out, vus, prof + 1)?;
    }
    if champs_enfants.is_empty() && widgets.is_empty() {
        widgets.push(id); // champ et widget fusionnés
    }
    if !champs_enfants.is_empty() && widgets.is_empty() {
        return Ok(()); // un nœud intermédiaire, pas un champ
    }
    out.push(Champ {
        id,
        nom,
        ft: h.ft,
        ff: match h.ff {
            Some(f) => f,
            None => FF_PAR_DEFAUT,
        },
        v: h.v,
        da: h.da,
        q: match h.q {
            Some(q) => q,
            None => Q_PAR_DEFAUT,
        },
        maxlen: h.maxlen,
        widgets,
    });
    Ok(())
}

/// L'annotation → (numéro de page à partir de 1, page).
fn pages_des_annotations(doc: &Document) -> Result<HashMap<ObjectId, (usize, ObjectId)>, Refus> {
    let mut m = HashMap::new();
    for (n, id) in doc.get_pages() {
        if let Some(v) = lecture::lue(doc, lecture::dictionnaire_de(doc, id)?, b"Annots", lecture::tableau)? {
            for a in v {
                // Une annotation écrite en ligne n'a pas de numéro : aucun champ ne la nomme.
                if let Object::Reference(r) = a {
                    m.entry(*r).or_insert((n as usize, id));
                }
            }
        }
    }
    Ok(m)
}

/// Le rectangle d'un widget dans le repère de PyMuPDF : en points, origine en haut à gauche de la
/// page visible, y vers le bas. `Rect` est exigé (ISO 32000-1, table 164).
fn rect_vu(doc: &Document, widget: ObjectId, page: ObjectId) -> Result<[Mesure; 4], Refus> {
    let Some([x0, y0, x1, y1]) = lecture::rectangle(doc, lecture::dictionnaire_de(doc, widget)?, b"Rect")? else {
        return illisible("un widget n'a pas de /Rect, que la norme exige (ISO 32000-1, table 164)");
    };
    let c = lecture::cadre_de(doc, page)?;
    Ok([r2(x0 - c[0]), r2(c[3] - y1), r2(x1 - c[0]), r2(c[3] - y0)])
}

fn type_de(ft: &Option<Vec<u8>>) -> &'static str {
    match ft.as_deref() {
        Some(b"Tx") => "texte",
        Some(b"Btn") => "bouton",
        Some(b"Ch") => "choix",
        Some(b"Sig") => "signature",
        _ => "inconnu",
    }
}

/// La valeur d'un champ (`/V`), telle que le PDF la porte.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ValeurDUnChamp {
    /// Pas de `/V` (ou un objet qu'on ne lit pas).
    Rien,
    Texte(String),
    /// Un entier ou un réel du PDF, en mesure (`12`, `0.5`).
    Nombre(Mesure),
    Booleen(bool),
    Liste(Vec<ValeurDUnChamp>),
}

impl ValeurDUnChamp {
    /// Le texte du champ, s'il en porte un.
    pub fn texte(&self) -> Option<&str> {
        match self {
            ValeurDUnChamp::Texte(t) => Some(t),
            _ => None,
        }
    }
}

/// Un champ du formulaire, tel que `--champs` le rend.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChampLu {
    /// Le nom complet (`parent.enfant`) : la clé de l'objet que rend `--champs`.
    #[serde(skip)]
    pub nom: String,
    pub valeur: ValeurDUnChamp,
    /// texte, bouton, choix, signature ou inconnu.
    #[serde(rename = "type")]
    pub genre: &'static str,
    pub lecture_seule: bool,
    /// La page de son premier widget (à partir de 1) ; aucune si aucune page ne le porte.
    pub page: Option<usize>,
    /// [x0, y0, x1, y1], origine en haut à gauche de la page visible.
    pub rect: Option<[Mesure; 4]>,
}

fn valeur_lue(doc: &Document, v: Option<&Object>) -> Result<ValeurDUnChamp, Refus> {
    let v = match v {
        Some(o) => lecture::designe(doc, o)?,
        None => None,
    };
    Ok(match v {
        None => ValeurDUnChamp::Rien,
        Some(Object::String(s, _)) => ValeurDUnChamp::Texte(crate::encodages::chaine_de_texte(s)?),
        Some(Object::Name(n)) => ValeurDUnChamp::Texte(String::from_utf8_lossy(n).into_owned()),
        Some(o @ (Object::Integer(_) | Object::Real(_))) => match Mesure::de_l_objet(o) {
            Some(r) => ValeurDUnChamp::Nombre(r),
            None => return illisible("/V d'un champ est un nombre que la fabrique ne lit pas"),
        },
        Some(Object::Boolean(b)) => ValeurDUnChamp::Booleen(*b),
        Some(Object::Array(a)) => ValeurDUnChamp::Liste(a.iter().map(|x| valeur_lue(doc, Some(x))).collect::<Result<_, _>>()?),
        // Un dictionnaire ou un flux (le texte riche d'un champ, 12.7.3.4) : rien qui se dise en une valeur.
        Some(Object::Dictionary(_) | Object::Stream(_) | Object::Reference(_) | Object::Null) => ValeurDUnChamp::Rien,
    })
}

/// La sortie de `--champs` : une ligne de JSON, `{"NOM": {"valeur", "type", "lecture_seule", "page", "rect"}}`,
/// les champs **dans l'ordre de `/AcroForm /Fields`**. Un PDF sans formulaire rend `{}`.
pub fn champs_json(octets: &[u8]) -> Result<String, Refus> {
    let mut morceaux: Vec<String> = Vec::new();
    for c in champs(octets)? {
        let nom = serde_json::to_string(&c.nom).map_err(|e| Refus::defaut(e.to_string()))?;
        let champ = serde_json::to_string(&c).map_err(|e| Refus::defaut(e.to_string()))?;
        morceaux.push(format!("{}:{}", nom, champ));
    }
    Ok(format!("{{{}}}", morceaux.join(",")))
}

/// Les champs, dans l'ordre de `/AcroForm /Fields` ; un nom porté par deux champs : le premier.
pub fn champs(octets: &[u8]) -> Result<Vec<ChampLu>, Refus> {
    let doc = crate::lecture::charger(octets)?;
    let doc = if doc.is_encrypted() {
        let mut d = doc;
        d.decrypt("").map_err(|e| Refus::illisible(format!("le PDF ne s'ouvre pas sans mot de passe ({})", e)))?;
        d
    } else {
        doc
    };
    let (liste, _) = lister(&doc)?;
    let pages = pages_des_annotations(&doc)?;
    let mut out: Vec<ChampLu> = Vec::new();
    let mut vus = BTreeSet::new();
    for c in liste {
        let premier = c.widgets.iter().find_map(|w| pages.get(w).map(|p| (*w, *p)));
        let (page, rect) = match premier {
            Some((w, (n, page))) => (Some(n), Some(rect_vu(&doc, w, page)?)),
            None => (None, None),
        };
        // Un nom porté par deux champs : le premier, comme PyPDF.
        if vus.insert(c.nom.clone()) {
            out.push(ChampLu {
                valeur: valeur_lue(&doc, c.v.as_ref())?,
                genre: type_de(&c.ft),
                lecture_seule: c.ff & 1 != 0,
                page,
                rect,
                nom: c.nom,
            });
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ l'apparence d'un champ texte

/// La couleur d'un `/DA` qui n'en dit pas : celle de l'état graphique initial, « Initial value: black » (ISO 32000-1,
/// table 52).
const NOIR: &str = "0 g";

/// Ce que `/DA` dit : le corps (0 = automatique) et l'opérateur de couleur (`0 g`). Un opérateur sans ses nombres se
/// refuse.
fn lire_da(da: &[u8]) -> Result<(Mesure, String), Refus> {
    let texte = String::from_utf8_lossy(da);
    let jetons: Vec<&str> = texte.split_whitespace().collect();
    let mut corps = Z;
    let mut couleur = NOIR.to_string();
    for (i, j) in jetons.iter().enumerate() {
        let operandes = |n: usize| -> Result<Vec<Mesure>, Refus> {
            let lus = match i.checked_sub(n) {
                Some(debut) => jetons[debut..i].iter().map(|x| Mesure::lue(x)).collect::<Option<Vec<Mesure>>>(),
                None => None,
            };
            match lus {
                Some(v) => Ok(v),
                None => illisible(format!("/DA « {} » : {} n'a pas ses {} nombres", texte, j, n)),
            }
        };
        let n = match *j {
            "Tf" => {
                corps = operandes(1)?[0];
                continue;
            }
            "g" => 1,
            "rg" => 3,
            "k" => 4,
            _ => continue,
        };
        couleur = format!("{} {}", operandes(n)?.iter().map(|x| nb(*x)).collect::<Vec<_>>().join(" "), j);
    }
    Ok((corps, couleur))
}

const COMB: i64 = 1 << 24;
const MULTILIGNE: i64 = 1 << 12;
const MOT_DE_PASSE: i64 = 1 << 13;
/// L'interligne des champs multilignes, en corps (celui de MuPDF).
const INTERLIGNE: Mesure = mesure!("1.116");
const INTERLIGNE_NON_NULLE: NonZeroI64 = match NonZeroI64::new(INTERLIGNE.en_millioniemes()) {
    Some(n) => n,
    None => panic!("l'interligne n'est pas nul"),
};

struct Metriques<'a> {
    face: ttf_parser::Face<'a>,
    /// L'avance de chaque glyphe, par son numéro (`hmtx`), lue une fois : le glyphe 0 est `.notdef`.
    avances: Vec<i64>,
}

/// Le glyphe `.notdef` d'une police TrueType : le premier.
const NOTDEF: usize = 0;

impl<'a> Metriques<'a> {
    fn de(face: ttf_parser::Face<'a>) -> Result<Metriques<'a>, Refus> {
        let avances = (0..face.number_of_glyphs())
            .map(|g| match face.glyph_hor_advance(ttf_parser::GlyphId(g)) {
                Some(a) => Ok(a as i64),
                None => defaut(format!("police interne illisible : le glyphe {} n'a pas d'avance", g)),
            })
            .collect::<Result<Vec<i64>, Refus>>()?;
        if avances.is_empty() {
            return defaut("police interne illisible : sans glyphe");
        }
        Ok(Metriques { face, avances })
    }

    /// L'avance du caractère, en unités de la police ; un caractère qu'elle n'a pas (le remplissage les remplace
    /// avant : `polices::ecrivable`) aurait celle de `.notdef`.
    fn unites(&self, c: char) -> i64 {
        let numero = match self.face.glyph_index(c) {
            Some(g) => g.0 as usize,
            None => NOTDEF,
        };
        self.avances[numero]
    }
    fn largeur(&self, c: char, corps: Mesure) -> Mesure {
        corps.fois_entier(self.unites(c)).divisee_par(self.face.units_per_em() as i64)
    }
    fn largeur_texte(&self, t: &str, corps: Mesure) -> Mesure {
        t.chars().map(|c| self.largeur(c, corps)).sum()
    }
    /// L'encre de `t`, sur la ligne de base `base` (depuis le bas), est dans la découpe d'un champ de hauteur `h`, à 1 pt
    /// du bord.
    fn dans_la_hauteur(&self, t: &str, corps: Mesure, base: Mesure, h: Mesure) -> bool {
        let em = self.face.units_per_em() as i64;
        t.chars().filter_map(|c| self.face.glyph_index(c)).filter_map(|g| self.face.glyph_bounding_box(g)).all(|b| {
            let (bas, haut) = (corps.fois_entier(b.y_min as i64).divisee_par(em), corps.fois_entier(b.y_max as i64).divisee_par(em));
            base + bas >= Mesure::UN && base + haut <= h - Mesure::UN
        })
    }
}

fn hex(t: &str) -> String {
    t.chars().map(|c| format!("{:04X}", c as u32)).collect()
}

/// Les lignes d'un champ multiligne : les sauts de ligne du texte, puis des coupures aux espaces
/// pour tenir dans `large` (un mot plus long que la case se coupe où il déborde).
fn couper(m: &Metriques, texte: &str, corps: Mesure, large: Mesure) -> Vec<String> {
    let mut lignes = Vec::new();
    for paragraphe in texte.split('\n') {
        let mut courante = String::new();
        for mot in paragraphe.split(' ') {
            let essai = if courante.is_empty() { mot.to_string() } else { format!("{} {}", courante, mot) };
            if m.largeur_texte(&essai, corps) <= large || courante.is_empty() {
                courante = essai;
            } else {
                lignes.push(std::mem::take(&mut courante));
                courante = mot.to_string();
            }
            // Un mot seul trop large : coupé au caractère.
            while m.largeur_texte(&courante, corps) > large && courante.chars().count() > 1 {
                let mut tete = String::new();
                for c in courante.chars() {
                    if m.largeur_texte(&format!("{}{}", tete, c), corps) > large && !tete.is_empty() {
                        break;
                    }
                    tete.push(c);
                }
                let reste: String = courante.chars().skip(tete.chars().count()).collect();
                lignes.push(tete);
                courante = reste;
            }
        }
        lignes.push(courante);
    }
    lignes
}

/// LE CORPS OU `texte` SE VOIT EN ENTIER DANS SON CHAMP : `corps`, ou celui qu'il faut, aussi petit soit-il. La découpe du
/// champ (à 1 pt du bord) cacherait le reste.
fn corps_visible(m: &Metriques, c: &Champ, texte: &str, corps: Mesure, (l, h): (Mesure, Mesure), peigne: Option<i64>) -> Mesure {
    let (deux, quatre) = (Mesure::entier(2), Mesure::entier(4));
    let tient = |corps: Mesure| match peigne {
        Some(n) => {
            let case = l.divisee_par(n);
            // La première et la dernière case perdent le point de la découpe.
            texte.chars().all(|ch| m.largeur(ch, corps) <= case - deux) && m.dans_la_hauteur(texte, corps, base_une_ligne(h, corps), h)
        }
        None if c.ff & MULTILIGNE != 0 => {
            let lignes = couper(m, texte, corps, l - quatre);
            lignes.iter().enumerate().all(|(i, ligne)| {
                m.largeur_texte(ligne, corps) <= l - quatre && m.dans_la_hauteur(ligne, corps, h - deux - (i + 1) * (INTERLIGNE * corps), h)
            })
        }
        // Il commence à 2 pt du bord (`aligner`), et finit à 2 pt de l'autre.
        None => m.largeur_texte(texte, corps) <= l - quatre && m.dans_la_hauteur(texte, corps, base_une_ligne(h, corps), h),
    };
    let mut essaye = corps;
    while !tient(essaye) && !essaye.est_nulle() {
        let moindre = essaye * mesure!("0.98");
        // Un corps si petit que l'arrondi le garde : le champ n'a pas de place.
        essaye = if moindre < essaye { moindre } else { Mesure::ZERO };
    }
    essaye
}

/// La ligne de base d'un champ d'une ligne, au milieu de sa hauteur `h`.
fn base_une_ligne(h: Mesure, corps: Mesure) -> Mesure {
    (h - corps) * mesure!("0.5") + corps * mesure!("0.2")
}

/// Le flux de l'apparence d'un champ texte de `l` × `h` points.
fn flux_apparence(m: &Metriques, c: &Champ, texte: &str, l: Mesure, h: Mesure, police: &str) -> Result<Vec<u8>, Refus> {
    // ISO 32000-1, table 222 : `DA` est exigé (héritable) d'un champ de texte variable.
    let Some(da) = c.da.as_deref() else {
        return illisible(format!("le champ « {} » n'a pas de /DA, que la norme exige (ISO 32000-1, table 222)", c.nom));
    };
    let (mut corps, couleur) = lire_da(da)?;
    let multiligne = c.ff & MULTILIGNE != 0;
    // Un champ d'une ligne : un retour y est une espace.
    let d_une_ligne = texte.replace('\n', " ");
    let texte = if multiligne { texte } else { &d_une_ligne };
    // Un champ en peigne (`Comb`) a ses `MaxLen` cases (table 229).
    let peigne = match c.maxlen {
        Some(n) if c.ff & COMB != 0 && n > 0 && !multiligne => Some(n),
        Some(_) | None => None,
    };
    let comb = peigne.is_some();
    let (deux, quatre) = (Mesure::entier(2), Mesure::entier(4));
    if corps <= Z {
        // Corps automatique : ce qui tient en hauteur (12 au plus), puis en largeur sur une ligne.
        corps = (h - quatre).fois(Mesure::UN.en_millioniemes(), INTERLIGNE_NON_NULLE).clamp(quatre, Mesure::entier(12));
        if !multiligne && !comb {
            let lt = m.largeur_texte(texte, corps);
            if let (Some(large), true) = (NonZeroI64::new(lt.en_millioniemes()), lt > l - quatre && lt > Z) {
                corps = corps.fois((l - quatre).en_millioniemes(), large);
            }
        }
    }
    let corps = corps_visible(m, c, texte, corps, (l, h), peigne);
    if corps.est_nulle() && !texte.is_empty() {
        crate::corrections::noter(format!("le champ « {} » est trop petit pour montrer son texte", c.nom));
    }
    let mut s = String::new();
    s.push_str("/Tx BMC\nq\n");
    s.push_str(&format!("1 1 {} {} re\nW\nn\nBT\n{}\n/{} {} Tf\n", nb(l - deux), nb(h - deux), couleur, police, nb(corps)));
    let base_une_ligne = base_une_ligne(h, corps);
    if let Some(n) = peigne {
        let case = l.divisee_par(n);
        for (i, ch) in texte.chars().enumerate() {
            let x = i * case + (case - m.largeur(ch, corps)) * mesure!("0.5");
            s.push_str(&format!("1 0 0 1 {} {} Tm\n<{}> Tj\n", nb(x), nb(base_une_ligne), hex(&ch.to_string())));
        }
    } else if multiligne {
        let lignes = couper(m, texte, corps, l - quatre);
        for (i, ligne) in lignes.iter().enumerate() {
            let y = h - deux - (i + 1) * (INTERLIGNE * corps);
            let x = aligner(c.q, m.largeur_texte(ligne, corps), l)?;
            s.push_str(&format!("1 0 0 1 {} {} Tm\n<{}> Tj\n", nb(x), nb(y), hex(ligne)));
        }
    } else {
        let x = aligner(c.q, m.largeur_texte(texte, corps), l)?;
        s.push_str(&format!("1 0 0 1 {} {} Tm\n<{}> Tj\n", nb(x), nb(base_une_ligne), hex(texte)));
    }
    s.push_str("ET\nQ\nEMC\n");
    Ok(s.into_bytes())
}

/// L'abscisse du texte selon `/Q` : 0 à gauche, 1 centré, 2 à droite (à 2 pt du bord) ; ISO 32000-1, table 222 n'en
/// connaît pas d'autre.
fn aligner(q: i64, largeur: Mesure, l: Mesure) -> Result<Mesure, Refus> {
    match q {
        0 => Ok(Mesure::entier(2)),
        1 => Ok((l - largeur) * mesure!("0.5")),
        2 => Ok(l - Mesure::entier(2) - largeur),
        autre => illisible(format!("/Q vaut {}, la norme ne connaît que 0, 1 et 2", autre)),
    }
}

// ------------------------------------------------------------------ les images

/// Une image prête à poser : son XObject (dessiné dans le carré unité, comme une image PDF) et sa
/// taille naturelle (pixels, ou points du SVG), qui en donne les proportions.
struct Image {
    xobjet: ObjectId,
    largeur: Mesure,
    hauteur: Mesure,
}

/// Ce qu'est le fichier, d'après ses premiers octets (pas son extension).
fn sorte(octets: &[u8]) -> Option<&'static str> {
    if octets.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if octets.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpeg");
    }
    let tete = &octets[..octets.len().min(4096)];
    let tete = String::from_utf8_lossy(tete).to_ascii_lowercase();
    if tete.contains("<svg") {
        return Some("svg");
    }
    None
}

fn flux_image(largeur: u32, hauteur: u32, espace: &str, filtre: &str, donnees: Vec<u8>) -> Stream {
    let mut d = Dictionary::new();
    d.set("Type", Object::Name(b"XObject".to_vec()));
    d.set("Subtype", Object::Name(b"Image".to_vec()));
    d.set("Width", Object::Integer(largeur as i64));
    d.set("Height", Object::Integer(hauteur as i64));
    d.set("ColorSpace", Object::Name(espace.as_bytes().to_vec()));
    d.set("BitsPerComponent", Object::Integer(8));
    d.set("Filter", Object::Name(filtre.as_bytes().to_vec()));
    Stream::new(d, donnees).with_compression(false)
}

/// Des pixels bruts (8 bits), comprimés avec les prédicteurs PNG (`ecriture::predire_image`).
fn flux_pixels(largeur: u32, hauteur: u32, espace: &str, pixels: Vec<u8>) -> Result<Stream, Refus> {
    let mut d = Dictionary::new();
    d.set("Type", Object::Name(b"XObject".to_vec()));
    d.set("Subtype", Object::Name(b"Image".to_vec()));
    d.set("Width", Object::Integer(largeur as i64));
    d.set("Height", Object::Integer(hauteur as i64));
    d.set("ColorSpace", Object::Name(espace.as_bytes().to_vec()));
    d.set("BitsPerComponent", Object::Integer(8));
    let mut s = Stream::new(d, pixels).with_compression(false);
    crate::ecriture::predire_image(&mut s)?;
    if !s.dict.has(b"Filter") {
        let brut = std::mem::take(&mut s.content);
        s.dict.set("Filter", Object::Name(b"FlateDecode".to_vec()));
        s.set_content(crate::ecriture::comprimer(&brut)?);
    }
    Ok(s)
}

/// Les composantes et la taille d'un JPEG, lues dans son en-tête de trame (SOFn).
fn entete_jpeg(o: &[u8]) -> Option<(u32, u32, u8)> {
    let mut i = 2;
    while i + 9 < o.len() {
        if o[i] != 0xFF {
            return None;
        }
        let marque = o[i + 1];
        if marque == 0xD8 || (0xD0..=0xD7).contains(&marque) || marque == 0x01 || marque == 0xFF {
            i += if marque == 0xFF { 1 } else { 2 };
            continue;
        }
        let longueur = u16::from_be_bytes([o[i + 2], o[i + 3]]) as usize;
        if matches!(marque, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let h = u16::from_be_bytes([o[i + 5], o[i + 6]]) as u32;
            let l = u16::from_be_bytes([o[i + 7], o[i + 8]]) as u32;
            return Some((l, h, o[i + 9]));
        }
        i += 2 + longueur;
    }
    None
}

fn image_matricielle(doc: &mut Document, octets: &[u8], sorte: &str, nom: &str) -> Result<Image, Refus> {
    // Un JPEG en niveaux de gris ou en RVB part tel quel (DCTDecode) : pas de recompression.
    if sorte == "jpeg" {
        if let Some((l, h, n)) = entete_jpeg(octets) {
            if (n == 1 || n == 3) && l > 0 && h > 0 {
                let espace = if n == 1 { "DeviceGray" } else { "DeviceRGB" };
                let id = doc.add_object(Object::Stream(flux_image(l, h, espace, "DCTDecode", octets.to_vec())));
                return Ok(Image { xobjet: id, largeur: Mesure::entier(l as i64), hauteur: Mesure::entier(h as i64) });
            }
        }
    }
    let format = if sorte == "png" { image::ImageFormat::Png } else { image::ImageFormat::Jpeg };
    let img = image::load_from_memory_with_format(octets, format)
        .map_err(|e| Refus::illisible(format!("l'image {} est illisible ({})", nom, e)))?;
    let (l, h) = (img.width(), img.height());
    if l == 0 || h == 0 {
        return illisible(format!("l'image {} est vide", nom));
    }
    let rgba = img.to_rgba8();
    let opaque = rgba.pixels().all(|p| p[3] == 255);
    let gris = img.color().channel_count() <= 2;
    let couleurs: Vec<u8> = if gris {
        rgba.pixels().map(|p| p[0]).collect()
    } else {
        rgba.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect()
    };
    let espace = if gris { "DeviceGray" } else { "DeviceRGB" };
    let mut flux = flux_pixels(l, h, espace, couleurs)?;
    if !opaque {
        let alpha: Vec<u8> = rgba.pixels().map(|p| p[3]).collect();
        let masque = doc.add_object(Object::Stream(flux_pixels(l, h, "DeviceGray", alpha)?));
        flux.dict.set("SMask", Object::Reference(masque));
    }
    let id = doc.add_object(Object::Stream(flux));
    Ok(Image { xobjet: id, largeur: Mesure::entier(l as i64), hauteur: Mesure::entier(h as i64) })
}

/// Un morceau de texte d'un SVG, posé tel quel en texte PDF : sa police (gras ou non), son corps, sa couleur et
/// ses caractères.
struct Morceau {
    gras: bool,
    corps: Mesure,
    couleur: [u8; 3],
    texte: String,
}

/// Un nombre que le dessin du SVG (`usvg`) rend, lu par son texte.
fn lu(x: impl std::fmt::Display) -> Option<Mesure> {
    Mesure::par_son_texte(x)
}

/// Une ligne de texte d'un SVG (un « chunk » d'usvg) : son point d'ancrage, son alignement et ses morceaux.
struct LigneSvg {
    matrice: [Mesure; 6],
    x: Mesure,
    y: Mesure,
    ancre: usvg::TextAnchor,
    morceaux: Vec<Morceau>,
}

/// Le texte d'un SVG, s'il s'écrit en texte PDF sans rien changer au dessin : Liberation Sans romain ou gras,
/// droit, sans contour, décoration, espacement, décalage ni position par caractère, d'une couleur pleine, et
/// la boîte de vue du SVG à sa taille. `None` dès qu'un texte ne s'y prête pas (il devient alors des tracés,
/// comme le reste du dessin).
fn textes_simples(arbre: &usvg::Tree) -> Option<Vec<(usvg::Node, Vec<LigneSvg>)>> {
    use usvg::NodeExt;
    let vb = arbre.view_box.rect;
    if lu(vb.x()) != Some(Z) || lu(vb.y()) != Some(Z) || lu(vb.width()) != lu(arbre.size.width()) || lu(vb.height()) != lu(arbre.size.height()) {
        return None;
    }
    let mut textes = Vec::new();
    for noeud in arbre.root.descendants() {
        let usvg::NodeKind::Text(ref t) = *noeud.borrow() else { continue };
        if t.writing_mode != usvg::WritingMode::LeftToRight
            || t.rotate.iter().any(|r| lu(r) != Some(Z))
            || t.positions.iter().any(|p| p.dx.is_some() || p.dy.is_some())
            || t.positions.iter().filter(|p| p.x.is_some() || p.y.is_some()).count() > t.chunks.len()
        {
            return None;
        }
        let m = noeud.abs_transform();
        let matrice = [lu(m.sx)?, lu(m.ky)?, lu(m.kx)?, lu(m.sy)?, lu(m.tx)?, lu(m.ty)?];
        let mut lignes = Vec::new();
        for c in &t.chunks {
            if !matches!(c.text_flow, usvg::TextFlow::Linear) {
                return None;
            }
            let mut morceaux = Vec::new();
            for s in &c.spans {
                let couleur = match &s.fill {
                    Some(usvg::Fill { paint: usvg::Paint::Color(c), opacity, .. }) if lu(opacity.get()) == Some(Mesure::UN) => [c.red, c.green, c.blue],
                    _ => return None,
                };
                let d = &s.decoration;
                if s.stroke.is_some()
                    || d.underline.is_some()
                    || d.overline.is_some()
                    || d.line_through.is_some()
                    || s.small_caps
                    || lu(s.letter_spacing) != Some(Z)
                    || lu(s.word_spacing) != Some(Z)
                    || s.text_length.is_some()
                    || !s.baseline_shift.is_empty()
                    || s.dominant_baseline != usvg::DominantBaseline::Auto
                    || s.alignment_baseline != usvg::AlignmentBaseline::Auto
                    || s.visibility != usvg::Visibility::Visible
                    || s.font.style != usvg::FontStyle::Normal
                {
                    return None;
                }
                // La famille que la base de polices retiendrait : la première qu'elle connaît (Liberation Sans
                // et `sans-serif` ici ; une autre famille de Liberation se dessine en tracés), Liberation Sans
                // sinon.
                for f in &s.font.families {
                    let f = f.to_ascii_lowercase();
                    if f == "liberation sans" || f == "sans-serif" {
                        break;
                    }
                    if f.starts_with("liberation") || matches!(f.as_str(), "serif" | "monospace" | "cursive" | "fantasy") {
                        return None;
                    }
                }
                let texte = c.text.get(s.start..s.end)?.to_string();
                if texte.chars().any(|ch| ch.is_control() || ch as u32 > 0xFFFF) {
                    return None;
                }
                morceaux.push(Morceau { gras: s.font.weight > 500, corps: lu(s.font_size.get())?, couleur, texte });
            }
            let x = match c.x {
                Some(x) => lu(x)?,
                None => Z,
            };
            let y = match c.y {
                Some(y) => lu(y)?,
                None => Z,
            };
            lignes.push(LigneSvg { matrice, x, y, ancre: c.anchor, morceaux });
        }
        textes.push((noeud.clone(), lignes));
    }
    Some(textes)
}

/// Le texte `lignes` d'un SVG ajouté à son objet formulaire `forme` (écrit par svg2pdf, dans le repère du SVG
/// retourné, `hauteur` sa hauteur), en texte PDF avec les sous-ensembles de Liberation Sans de `doc`
/// (`police_pour`).
fn ecrire_textes(doc: &mut Document, forme: ObjectId, mut lignes: Vec<LigneSvg>, hauteur: Mesure, avant: Option<&Document>) -> Result<(), Refus> {
    let romain = crate::polices::sans_regulier()?;
    let gras = crate::polices::sans_gras()?;
    let faces = [
        Metriques::de(ttf_parser::Face::parse(romain, 0).map_err(|e| Refus::defaut(format!("police interne illisible : {:?}", e)))?)?,
        Metriques::de(ttf_parser::Face::parse(gras, 0).map_err(|e| Refus::defaut(format!("police interne illisible : {:?}", e)))?)?,
    ];
    let mut caracteres = [BTreeSet::new(), BTreeSet::new()];
    for m in lignes.iter_mut().flat_map(|l| &mut l.morceaux) {
        m.texte = crate::polices::ecrivable(&m.texte, |c| faces[m.gras as usize].face.glyph_index(c).is_some());
        caracteres[m.gras as usize].extend(m.texte.chars());
    }
    let mut polices = Dictionary::new();
    let mut noms = ["", ""];
    for (i, (donnees, nom)) in [(&romain, "PPTexte"), (&gras, "PPTexteGras")].into_iter().enumerate() {
        if !caracteres[i].is_empty() {
            polices.set(nom, Object::Reference(police_pour(doc, donnees, &caracteres[i], avant)?));
            noms[i] = nom;
        }
    }
    // Chaque caractère est dans sa police (plus haut).
    let avance = |m: &Morceau| -> Mesure { faces[m.gras as usize].largeur_texte(&m.texte, m.corps) };
    let mut flux = match doc.get_object(forme) {
        Ok(Object::Stream(f)) => f.clone(),
        Ok(_) => return defaut("le SVG converti n'a pas d'objet formulaire"),
        Err(e) => return defaut(format!("le SVG converti n'a pas d'objet formulaire ({})", e)),
    };
    let ressources_lues = lecture::lue(doc, &flux.dict, b"Resources", lecture::dictionnaire)?;
    let espaces = match ressources_lues {
        Some(r) => lecture::lue(doc, r, b"ColorSpace", lecture::dictionnaire)?,
        None => None,
    };
    let srgb = espaces.is_some_and(|c| c.has(b"srgb"));
    let mut ressources = Dictionary::new();
    if let Some(r) = ressources_lues {
        ressources.extend(r);
    }
    // Le repère du SVG (y vers le bas) comme svg2pdf le pose, puis chaque ligne dans le sien.
    let mut s = format!("q\n1 0 0 -1 0 {} cm\n", nb(hauteur));
    for l in lignes {
        let largeur: Mesure = l.morceaux.iter().map(|m| avance(m)).sum();
        let mut x = match l.ancre {
            usvg::TextAnchor::Start => l.x,
            usvg::TextAnchor::Middle => l.x - largeur * mesure!("0.5"),
            usvg::TextAnchor::End => l.x - largeur,
        };
        let m = l.matrice;
        s.push_str(&format!("q\n{} {} {} {} {} {} cm\nBT\n", nb(m[0]), nb(m[1]), nb(m[2]), nb(m[3]), nb(m[4]), nb(m[5])));
        for mo in &l.morceaux {
            let [r, v, b] = mo.couleur.map(|c| nb(Mesure::entier(c as i64).divisee_par(255)));
            if srgb {
                s.push_str(&format!("/srgb cs {} {} {} scn\n", r, v, b));
            } else {
                s.push_str(&format!("{} {} {} rg\n", r, v, b));
            }
            // Les glyphes debout dans le repère retourné : la matrice de texte retourne aussi.
            s.push_str(&format!("/{} {} Tf\n1 0 0 -1 {} {} Tm\n<{}> Tj\n", noms[mo.gras as usize], nb(mo.corps), nb(x), nb(l.y), hex(&mo.texte)));
            x += avance(mo);
        }
        s.push_str("ET\nQ\n");
    }
    s.push_str("Q\n");
    ressources.set("Font", Object::Dictionary(polices));
    let mut contenu = lecture::contenu(doc, &flux)?;
    contenu.push(b'\n');
    contenu.extend_from_slice(s.as_bytes());
    flux.dict.set("Resources", Object::Dictionary(ressources));
    flux.dict.remove(b"Filter");
    flux.dict.remove(b"DecodeParms");
    flux.set_content(crate::ecriture::comprimer(&contenu)?);
    flux.dict.set("Filter", Object::Name(b"FlateDecode".to_vec()));
    doc.objects.insert(forme, Object::Stream(flux));
    Ok(())
}

/// Un SVG en objet formulaire PDF, **vectoriel** : usvg le lit (aucune police du système : même dessin partout ;
/// `Helvetica`, `Arial` et `sans-serif` sont Liberation Sans), svg2pdf l'écrit, et les objets écrits sont recopiés
/// dans le document. Son texte s'écrit en texte PDF quand il le peut (`textes_simples` : un sous-ensemble de
/// police par document, `police_pour`, quelques octets par caractère, et le texte se lit) ; sinon, il devient des
/// tracés (chaque lettre dessinée, des milliers de nombres). `avant` : voir `police_pour`.
fn image_svg(doc: &mut Document, octets: &[u8], nom: &str, avant: Option<&Document>) -> Result<Image, Refus> {
    use usvg::{TreeParsing, TreeTextToPath};
    let mut polices = usvg::fontdb::Database::new();
    for donnees in crate::polices::toutes()? {
        polices.load_font_data(donnees.to_vec());
    }
    polices.set_sans_serif_family("Liberation Sans");
    polices.set_serif_family("Liberation Serif");
    polices.set_monospace_family("Liberation Mono");
    // Le SVG seul fait foi : une image qu'il citerait par un chemin n'est pas lue (une image
    // `data:` dans le SVG l'est).
    let options = usvg::Options {
        font_family: "Liberation Sans".to_string(),
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _| None),
            ..usvg::ImageHrefResolver::default()
        },
        ..usvg::Options::default()
    };
    let mut arbre = usvg::Tree::from_data(octets, &options)
        .map_err(|e| Refus::illisible(format!("le SVG {} est illisible ({})", nom, e)))?;
    let textes = match textes_simples(&arbre) {
        Some(t) => {
            for (noeud, _) in &t {
                noeud.clone().detach();
            }
            t.into_iter().flat_map(|(_, l)| l).collect()
        }
        None => {
            arbre.convert_text(&polices);
            Vec::new()
        }
    };
    let (l, h) = match (lu(arbre.size.width()), lu(arbre.size.height())) {
        (Some(l), Some(h)) if l > Z && h > Z => (l, h),
        _ => return illisible(format!("le SVG {} n'a pas de taille", nom)),
    };

    // svg2pdf écrit dans un PDF minimal, que lopdf relit ; on en garde l'objet formulaire et ce
    // qu'il cite.
    let mut pdf = pdf_writer::Pdf::new();
    let catalogue = pdf_writer::Ref::new(1);
    let arbre_pages = pdf_writer::Ref::new(2);
    pdf.catalog(catalogue).pages(arbre_pages);
    pdf.pages(arbre_pages).count(0);
    // L'objet formulaire est écrit au numéro de départ ; `convert_tree_into` rend le numéro libre
    // qui suit ses objets, pas le sien.
    let depart = pdf_writer::Ref::new(3);
    let mut morceau = pdf_writer::Chunk::new();
    svg2pdf::convert_tree_into(&arbre, svg2pdf::Options::default(), &mut morceau, depart);
    pdf.extend(&morceau);
    let source = Document::load_mem(&pdf.finish()).map_err(|e| Refus::defaut(format!("le SVG {} n'a pas pu être converti ({})", nom, e)))?;
    let id = importer(doc, &source, (depart.get() as u32, 0))?;
    if !textes.is_empty() {
        ecrire_textes(doc, id, textes, h, avant)?;
    }
    Ok(Image { xobjet: id, largeur: l, hauteur: h })
}

/// Recopie dans `doc` l'objet `racine` de `source` et tout ce qu'il cite, sous de nouveaux
/// numéros ; rend le numéro de la racine.
fn importer(doc: &mut Document, source: &Document, racine: ObjectId) -> Result<ObjectId, Refus> {
    let mut nouveaux: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    let mut a_faire = vec![racine];
    while let Some(id) = a_faire.pop() {
        if nouveaux.contains_key(&id) {
            continue;
        }
        let o = source.get_object(id).map_err(|e| Refus::defaut(format!("objet manquant dans le SVG converti ({})", e)))?;
        nouveaux.insert(id, doc.new_object_id());
        references(o, &mut a_faire);
    }
    for (ancien, nouveau) in &nouveaux {
        let mut o = source.get_object(*ancien).map_err(|e| Refus::defaut(format!("objet manquant dans le SVG converti ({})", e)))?.clone();
        renumeroter(&mut o, &nouveaux);
        doc.objects.insert(*nouveau, o);
    }
    Ok(nouveaux[&racine])
}

fn references(o: &Object, sortie: &mut Vec<ObjectId>) {
    match o {
        Object::Reference(r) => sortie.push(*r),
        Object::Array(v) => v.iter().for_each(|x| references(x, sortie)),
        Object::Dictionary(d) => d.iter().for_each(|(_, x)| references(x, sortie)),
        Object::Stream(s) => s.dict.iter().for_each(|(_, x)| references(x, sortie)),
        _ => {}
    }
}

fn renumeroter(o: &mut Object, table: &BTreeMap<ObjectId, ObjectId>) {
    match o {
        Object::Reference(r) => {
            if let Some(n) = table.get(r) {
                *r = *n;
            }
        }
        Object::Array(v) => v.iter_mut().for_each(|x| renumeroter(x, table)),
        Object::Dictionary(d) => d.iter_mut().for_each(|(_, x)| renumeroter(x, table)),
        Object::Stream(s) => s.dict.iter_mut().for_each(|(_, x)| renumeroter(x, table)),
        _ => {}
    }
}

// ------------------------------------------------------------------ remplir

/// Un rectangle [x0, y0, x1, y1] de nombres finis, x1 > x0 et y1 > y0.
fn rect_valide(r: &[Mesure; 4]) -> bool {
    r[2] > r[0] && r[3] > r[1]
}

struct Pose {
    page: usize,
    rect: [Mesure; 4],
    marge: Mesure,
    octets: Vec<u8>,
    nom: String,
}

/// `--remplir` : le remplissage (FORMAT.md, « Remplir un formulaire ») appliqué au PDF
/// `octets`. Rend les octets du PDF rempli. Tout est vérifié avant d'écrire : un champ inconnu
/// ou en lecture seule, une page qui n'existe pas refusent l'ensemble. Un texte trop long se réduit, une image
/// illisible s'omet, et l'alerte part.
pub fn remplir(octets: &[u8], d: &Remplissage) -> Result<Vec<u8>, Refus> {
    if d.format != crate::FORMAT {
        return refus(format!("format {} : cette fabrique lit le format {}", d.format, crate::FORMAT));
    }
    let valeurs: Vec<(String, String)> =
        d.champs.iter().flatten().map(|(nom, texte)| (nom.clone(), texte.clone())).collect();
    let mut poses = Vec::new();
    for (i, im) in d.images.iter().flatten().enumerate() {
        poses.extend(lire_pose(im, i + 1)?);
    }

    // Le formulaire reçu reste tel quel, octet pour octet : ce qu'on y écrit (les valeurs, leur apparence,
    // la police, les images) s'ajoute à la fin, en mise à jour incrémentale (ISO 32000-1, 7.5.6).
    let (avant, lus) = crate::lecture::charger_avec_octets(octets)?;
    if avant.trailer.has(b"Encrypt") {
        return illisible("le PDF est chiffré : on ne le remplit pas");
    }
    let mut doc = avant.clone();
    if !valeurs.is_empty() {
        ecrire_champs(&mut doc, &valeurs, Some(&avant))?;
    }
    if !poses.is_empty() {
        poser_images(&mut doc, &poses, Some(&avant))?;
    }
    doc.prune_objects();
    crate::ecriture::ajouter(&lus, &avant, &doc)
}

/// L'image à poser ; aucune si son fichier ne s'ouvre pas : le formulaire sort sans elle, et l'alerte part.
fn lire_pose(im: &crate::forme::ImagePosee, rang: usize) -> Result<Option<Pose>, Refus> {
    if im.page < 1 {
        return refus(format!("image {} : « page » doit être un entier à partir de 1", rang));
    }
    if !rect_valide(&im.rect) {
        return refus(format!("image {} : « rect » doit être [x0, y0, x1, y1] avec x1 > x0 et y1 > y0", rang));
    }
    if im.marge < Z {
        return refus(format!("image {} : « marge » doit être un nombre positif", rang));
    }
    let marge = im.marge;
    let (octets, nom) = match (&im.fichier, &im.svg) {
        (Some(f), None) => match std::fs::read(f) {
            Ok(octets) => (octets, f.to_string_lossy().into_owned()),
            Err(e) => {
                crate::corrections::noter(format!("page {} : une image qui ne s'ouvre pas ({:?})", im.page, e.kind()));
                return Ok(None);
            }
        },
        (None, Some(s)) => (s.as_bytes().to_vec(), format!("de l'image {}", rang)),
        (Some(_), Some(_)) | (None, None) => return refus(format!("image {} : il faut « fichier » ou « svg », l'un des deux", rang)),
    };
    Ok(Some(Pose { page: im.page, rect: im.rect, marge, octets, nom }))
}

/// La police (sous-ensemble de `donnees`) qui écrit `caracteres` dans `doc` : une seule par document et par
/// fichier de police. Une de celles que la fabrique y a déjà mises, si elle porte ces caractères ; sinon une
/// qu'on peut élargir à ce qui lui manque : toute police quand le document se réécrit en entier (`avant` vide),
/// une police ajoutée par cette écriture-ci quand il s'écrit en mise à jour incrémentale (`avant` : le document
/// reçu, dont les objets restent tels quels) ; sinon, un sous-ensemble neuf de ces seuls caractères.
pub(crate) fn police_pour(doc: &mut Document, donnees: &[u8], caracteres: &BTreeSet<char>, avant: Option<&Document>) -> Result<ObjectId, Refus> {
    let echec = |e: Refus| e.reformuler(|p| format!("police impossible à embarquer : {}", p));
    let candidates = crate::sous_ensemble::polices_de_la_fabrique(doc, donnees)?;
    if let Some((id, _)) = candidates.iter().find(|(_, portes)| caracteres.is_subset(portes)) {
        return Ok(*id);
    }
    if let Some((id, portes)) = candidates.into_iter().find(|(id, _)| avant.is_none_or(|a| !a.objects.contains_key(id))) {
        let tous: BTreeSet<char> = portes.union(caracteres).copied().collect();
        crate::sous_ensemble::elargir(doc, id, donnees, &tous).map_err(echec)?;
        return Ok(id);
    }
    crate::sous_ensemble::embarquer(doc, donnees, caracteres).map_err(echec)
}

/// Les polices qui écrivent `caracteres` dans une mise à jour incrémentale de `avant` (le document reçu, qui reste
/// tel quel), chacune avec les caractères qu'elle écrit : celle que la fabrique y a déjà mise et qui en porte le plus,
/// puis, pour ce qui lui manque, un sous-ensemble neuf de ces seuls caractères (`police_pour`). Un texte qui passe de
/// l'une à l'autre change de police entre deux `Tj`, sans changer de place.
pub(crate) fn polices_pour_ajout(doc: &mut Document, donnees: &[u8], caracteres: &BTreeSet<char>, avant: &Document) -> Result<Vec<(ObjectId, BTreeSet<char>)>, Refus> {
    let meilleure = crate::sous_ensemble::polices_de_la_fabrique(doc, donnees)?
        .into_iter()
        .filter(|(id, _)| avant.objects.contains_key(id))
        .map(|(id, portes)| (id, caracteres.intersection(&portes).copied().collect::<BTreeSet<char>>()))
        .max_by_key(|(_, communs)| communs.len());
    let mut polices = Vec::new();
    let mut reste = caracteres.clone();
    if let Some((id, communs)) = meilleure.filter(|(_, c)| !c.is_empty()) {
        reste = caracteres.difference(&communs).copied().collect();
        polices.push((id, communs));
    }
    if !reste.is_empty() {
        polices.push((police_pour(doc, donnees, &reste, Some(avant))?, reste));
    }
    Ok(polices)
}

/// Les valeurs écrites dans leurs champs, l'apparence régénérée ; `avant` : voir `police_pour`.
fn ecrire_champs(doc: &mut Document, valeurs: &[(String, String)], avant: Option<&Document>) -> Result<(), Refus> {
    let (liste, _) = lister(doc)?;
    let mut par_nom: HashMap<&str, &Champ> = HashMap::new();
    for c in &liste {
        par_nom.entry(c.nom.as_str()).or_insert(c);
    }
    // Tout se vérifie avant d'écrire quoi que ce soit.
    let donnees = crate::polices::sans_regulier()?;
    let metriques = Metriques::de(ttf_parser::Face::parse(donnees, 0).map_err(|e| Refus::defaut(format!("police interne illisible : {:?}", e)))?)?;
    let face = &metriques.face;
    // Ce que le champ montre : le texte, tel que la police peut l'écrire.
    let montre = |texte: &str| crate::polices::ecrivable(&texte.replace("\r\n", "\n").replace('\r', "\n"), |ch| face.glyph_index(ch).is_some());
    let mut caracteres = BTreeSet::new();
    for (nom, texte) in valeurs {
        let c = match par_nom.get(nom.as_str()) {
            Some(c) => *c,
            None => return refus(format!("le formulaire n'a pas de champ « {} »", nom)),
        };
        if c.ft.as_deref() != Some(b"Tx") {
            return refus(format!("le champ « {} » n'est pas un champ texte ({})", nom, type_de(&c.ft)));
        }
        if c.ff & 1 != 0 {
            return refus(format!("le champ « {} » est en lecture seule : on n'y écrit pas", nom));
        }
        if c.ff & MOT_DE_PASSE != 0 {
            return refus(format!("le champ « {} » est un champ de mot de passe : on n'y écrit pas", nom));
        }
        caracteres.extend(montre(texte).chars().filter(|ch| *ch != '\n'));
    }
    let police = if caracteres.is_empty() { None } else { Some(police_pour(doc, donnees, &caracteres, avant)?) };
    for (nom, texte) in valeurs {
        let texte = texte.replace("\r\n", "\n").replace('\r', "\n");
        let c = par_nom[nom.as_str()];
        // Un champ borné (`MaxLen`) qui reçoit plus de caractères que sa borne la repousse, et n'est plus un peigne, dont les
        // cases seraient trop étroites : il les montre tous.
        let nombre = texte.chars().count() as i64;
        let trop_court = c.maxlen.is_some_and(|m| m > 0 && nombre > m);
        let elargi = Champ { maxlen: Some(nombre), ff: c.ff & !COMB, ..(*c).clone() };
        let c = if trop_court { &elargi } else { c };
        let mut apparences = Vec::new();
        for w in &c.widgets {
            let Some(r) = lecture::rectangle(doc, lecture::dictionnaire_de(doc, *w)?, b"Rect")? else {
                return illisible(format!("un widget du champ « {} » n'a pas de /Rect, que la norme exige (ISO 32000-1, table 164)", nom));
            };
            let (l, h) = (r[2] - r[0], r[3] - r[1]);
            let flux = flux_apparence(&metriques, c, &montre(&texte), l, h, "PPChamp")?;
            let mut dict = Dictionary::new();
            dict.set("Type", Object::Name(b"XObject".to_vec()));
            dict.set("Subtype", Object::Name(b"Form".to_vec()));
            dict.set("BBox", Object::Array(vec![0.into(), 0.into(), l.en_objet()?, h.en_objet()?]));
            let mut ressources = Dictionary::new();
            if let Some(p) = police {
                let mut polices = Dictionary::new();
                polices.set("PPChamp", Object::Reference(p));
                ressources.set("Font", Object::Dictionary(polices));
            }
            dict.set("Resources", Object::Dictionary(ressources));
            let mut s = Stream::new(dict, flux);
            s.compress().map_err(|e| Refus::defaut(format!("l'apparence du champ « {} » ne se comprime pas ({})", nom, e)))?;
            apparences.push((*w, doc.add_object(Object::Stream(s))));
        }
        dictionnaire_a_changer(doc, c.id)?.set("V", Object::String(crate::encodages::vers_chaine_de_texte(&texte)?, lopdf::StringFormat::Literal));
        if trop_court {
            let champ = dictionnaire_a_changer(doc, c.id)?;
            champ.set("MaxLen", Object::Integer(nombre));
            champ.set("Ff", Object::Integer(c.ff));
            crate::corrections::noter(format!("le champ « {} » reçoit {} caractères, plus que sa borne", nom, nombre));
        }
        for (w, ap) in apparences {
            let mut a = Dictionary::new();
            a.set("N", Object::Reference(ap));
            dictionnaire_a_changer(doc, w)?.set("AP", Object::Dictionary(a));
        }
    }
    Ok(())
}

fn poser_images(doc: &mut Document, poses: &[Pose], avant: Option<&Document>) -> Result<(), Refus> {
    let pages: BTreeMap<u32, ObjectId> = doc.get_pages();
    let mut par_page: BTreeMap<usize, Vec<(ObjectId, [Mesure; 6])>> = BTreeMap::new();
    for p in poses {
        let page = match pages.get(&(p.page as u32)) {
            Some(id) => *id,
            None => return refus(format!("pas de page {} : le PDF en a {}", p.page, pages.len())),
        };
        let rotation = lecture::rotation_de(doc, page)?;
        if rotation != 0 {
            return refus(format!("la page {} est tournée ({}°) : on n'y pose pas d'image", p.page, rotation));
        }
        let c = lecture::cadre_de(doc, page)?;
        let dedans = [p.rect[0] + p.marge, p.rect[1] + p.marge, p.rect[2] - p.marge, p.rect[3] - p.marge];
        let (cl, ch) = (dedans[2] - dedans[0], dedans[3] - dedans[1]);
        if cl <= Z || ch <= Z {
            return refus(format!("image {} : la marge ne laisse rien du rectangle", p.nom));
        }
        let lue = match sorte(&p.octets) {
            Some("svg") => image_svg(doc, &p.octets, &p.nom, avant),
            Some(s) => image_matricielle(doc, &p.octets, s, &p.nom),
            None => illisible(format!("l'image {} n'est ni un SVG, ni un PNG, ni un JPEG", p.nom)),
        };
        // Une image qui ne se lit pas ne retient pas le formulaire : il sort sans elle, et l'alerte part.
        let image = match lue {
            Ok(image) => image,
            Err(e) => {
                crate::corrections::noter(format!("page {} : une image qui ne se lit pas ({})", p.page, e.phrase.replace(&p.nom, "le fichier")));
                continue;
            }
        };
        // Le plus grand rectangle aux proportions de l'image qui tient dans la case, centré.
        // La largeur remplit la case si cl / l ≤ ch / h, c'est-à-dire cl × h ≤ ch × l ; sinon la hauteur.
        let (l, h) = (image.largeur, image.hauteur);
        let largeur_d_abord = cl.en_millioniemes() as i128 * h.en_millioniemes() as i128 <= ch.en_millioniemes() as i128 * l.en_millioniemes() as i128;
        let (dl, dh) = match (largeur_d_abord, ch.fois_rapport(l, h), cl.fois_rapport(h, l)) {
            (true, _, Some(dh)) => (cl, dh),
            (false, Some(dl), _) => (dl, ch),
            _ => return illisible(format!("l'image {} n'a pas de taille", p.nom)),
        };
        let x = c[0] + dedans[0] + (cl - dl) * mesure!("0.5");
        let haut = dedans[1] + (ch - dh) * mesure!("0.5");
        let y = c[3] - haut - dh;
        par_page.entry(p.page).or_default().push((image.xobjet, [dl, Z, Z, dh, x, y]));
    }
    for (n, liste) in par_page {
        let id = pages[&(n as u32)];
        let (mut ressources, mut xobjets) = lecture::ressources_et(doc, id, b"XObject")?;
        let mut flux = String::new();
        let mut rang = 1;
        for (objet, m) in liste {
            let mut nom = format!("PPImage{}", rang);
            while xobjets.has(nom.as_bytes()) {
                rang += 1;
                nom = format!("PPImage{}", rang);
            }
            rang += 1;
            xobjets.set(nom.as_str(), Object::Reference(objet));
            flux.push_str(&format!(
                "q\n{} {} {} {} {} {} cm\n/{} Do\nQ\n",
                nb(m[0]), nb(m[1]), nb(m[2]), nb(m[3]), nb(m[4]), nb(m[5]), nom
            ));
        }
        ressources.set("XObject", Object::Dictionary(xobjets));
        let anciens = flux_existants(doc, id)?;
        let ouverts = q_ouverts(doc, id)?;
        let avant = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), b"q\n".to_vec())));
        let apres = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), "Q\n".repeat(ouverts + 1).into_bytes())));
        let images = doc.add_object(Object::Stream(Stream::new(Dictionary::new(), flux.into_bytes())));
        let mut contenu = vec![Object::Reference(avant)];
        contenu.extend(anciens);
        contenu.push(Object::Reference(apres));
        contenu.push(Object::Reference(images));
        let page = doc
            .get_object_mut(id)
            .and_then(Object::as_dict_mut)
            .map_err(|e| Refus::illisible(format!("page illisible ({})", e)))?;
        page.set("Resources", Object::Dictionary(ressources));
        page.set("Contents", Object::Array(contenu));
    }
    Ok(())
}

// ------------------------------------------------------------------ ajouter des champs

/// Un champ à ajouter (`ajouter_champs`).
struct Ajout {
    nom: String,
    page: usize,
    rect: [Mesure; 4],
    valeur: Option<String>,
    lecture_seule: bool,
    taille: Mesure,
    q: i64,
}

fn lire_ajout(c: &crate::forme::ChampAjoute, rang: usize) -> Result<Ajout, Refus> {
    if c.nom.is_empty() || c.nom.contains('.') {
        return refus(format!("champ {} : « nom » doit être un texte non vide, sans point", rang));
    }
    let nom = c.nom.clone();
    if c.page < 1 {
        return refus(format!("champ « {} » : « page » doit être un entier à partir de 1", nom));
    }
    if !rect_valide(&c.rect) {
        return refus(format!("champ « {} » : « rect » doit être [x0, y0, x1, y1] avec x1 > x0 et y1 > y0", nom));
    }
    let lecture_seule = c.lecture_seule;
    let taille = match c.taille {
        None => CORPS_AUTOMATIQUE,
        Some(t) if t >= Z => t,
        Some(_) => return refus(format!("champ « {} » : « taille » doit être un nombre positif ou nul", nom)),
    };
    let q = match c.alignement {
        Alignement::Gauche => 0,
        Alignement::Centre => 1,
        Alignement::Droite => 2,
        Alignement::Justifie => {
            return refus(format!("champ « {} » : alignement « justifie » inconnu (gauche, centre, droite)", nom))
        }
    };
    if c.valeur.is_none() && lecture_seule {
        return refus(format!("champ « {} » : un champ en lecture seule sans valeur ne servirait à rien", nom));
    }
    Ok(Ajout { nom, page: c.page, rect: c.rect, valeur: c.valeur.clone(), lecture_seule, taille, q })
}

/// `ajouter_champs` : des champs texte AcroForm ajoutés à un PDF existant (le plus souvent un document de la fabrique,
/// dessiné en blocs fixes), chacun à sa page et dans son rectangle (origine en haut à gauche, comme `--champs`). Un champ
/// qui a une valeur la reçoit avec son apparence régénérée (celle de `remplir`) ; `lecture_seule` pose ensuite le bit 1
/// de `/Ff`, que `remplir` refuse de franchir ; sans `taille`, le corps qui tient. Tout se vérifie avant d'écrire :
/// un nom déjà porté par le formulaire, une page qui n'existe pas, et rien n'est rendu.
pub fn ajouter_champs(octets: &[u8], d: &AjoutDeChamps) -> Result<Vec<u8>, Refus> {
    if d.format != crate::FORMAT {
        return refus(format!("format {} : cette fabrique lit le format {}", d.format, crate::FORMAT));
    }
    if d.champs.is_empty() {
        return refus("« champs » doit être une liste non vide");
    }
    let mut ajouts = Vec::new();
    for (i, c) in d.champs.iter().enumerate() {
        ajouts.push(lire_ajout(c, i + 1)?);
    }
    let mut doc = crate::lecture::charger(octets)?;
    if doc.trailer.has(b"Encrypt") {
        return illisible("le PDF est chiffré : on n'y ajoute rien");
    }
    let (existants, _) = lister(&doc)?;
    let mut noms: BTreeSet<String> = existants.into_iter().map(|c| c.nom).collect();
    for a in &ajouts {
        if !noms.insert(a.nom.clone()) {
            return refus(format!("le formulaire a déjà un champ « {} »", a.nom));
        }
    }
    let pages: BTreeMap<u32, ObjectId> = doc.get_pages();
    for a in &ajouts {
        if !pages.contains_key(&(a.page as u32)) {
            return refus(format!("champ « {} » : pas de page {} (le PDF en a {})", a.nom, a.page, pages.len()));
        }
    }

    // Le formulaire du catalogue : créé s'il n'existe pas, avec Helvetica comme police par défaut (`/DR`).
    let helv = doc.add_object(Object::Dictionary({
        let mut f = Dictionary::new();
        f.set("Type", Object::Name(b"Font".to_vec()));
        f.set("Subtype", Object::Name(b"Type1".to_vec()));
        f.set("BaseFont", Object::Name(b"Helvetica".to_vec()));
        f.set("Encoding", Object::Name(b"WinAnsiEncoding".to_vec()));
        f
    }));
    let racine = doc.trailer.get(b"Root").and_then(Object::as_reference).map_err(|e| Refus::illisible(format!("PDF sans catalogue ({})", e)))?;
    let acro_existant: Option<Object> = lecture::directe(lecture::dictionnaire_de(&doc, racine)?, b"AcroForm").cloned();
    let acro_id = match acro_existant {
        Some(Object::Reference(id)) => id,
        Some(Object::Dictionary(dico_inline)) => doc.add_object(Object::Dictionary(dico_inline)),
        Some(_) => return illisible("/AcroForm du catalogue n'est pas un dictionnaire"),
        None => doc.add_object(Object::Dictionary(Dictionary::new())),
    };
    {
        let acro = doc.get_object_mut(acro_id).and_then(Object::as_dict_mut).map_err(|e| Refus::illisible(format!("formulaire illisible ({})", e)))?;
        if !acro.has(b"DA") {
            acro.set("DA", Object::String(b"/Helv 0 Tf 0 g".to_vec(), lopdf::StringFormat::Literal));
        }
        if !acro.has(b"DR") {
            let mut polices = Dictionary::new();
            polices.set("Helv", Object::Reference(helv));
            let mut dr = Dictionary::new();
            dr.set("Font", Object::Dictionary(polices));
            acro.set("DR", Object::Dictionary(dr));
        }
    }
    dictionnaire_a_changer(&mut doc, racine)?.set("AcroForm", Object::Reference(acro_id));

    // Les widgets (champ et widget fusionnés), dans `/Annots` de leur page et dans `/Fields`.
    let mut nouveaux: Vec<ObjectId> = Vec::new();
    for a in &ajouts {
        let page = pages[&(a.page as u32)];
        let c = lecture::cadre_de(&doc, page)?;
        let r = [c[0] + a.rect[0], c[3] - a.rect[3], c[0] + a.rect[2], c[3] - a.rect[1]];
        let mut w = Dictionary::new();
        w.set("Type", Object::Name(b"Annot".to_vec()));
        w.set("Subtype", Object::Name(b"Widget".to_vec()));
        w.set("FT", Object::Name(b"Tx".to_vec()));
        w.set("T", Object::String(crate::encodages::vers_chaine_de_texte(&a.nom)?, lopdf::StringFormat::Literal));
        w.set("Rect", Object::Array(r.iter().map(|x| x.en_objet()).collect::<Result<_, _>>()?));
        w.set("P", Object::Reference(page));
        w.set("F", Object::Integer(4));
        w.set("Ff", Object::Integer(0));
        w.set("Q", Object::Integer(a.q));
        w.set("DA", Object::String(format!("/Helv {} Tf 0 g", nb(a.taille)).into_bytes(), lopdf::StringFormat::Literal));
        let id = doc.add_object(Object::Dictionary(w));
        nouveaux.push(id);
        ajouter_au_tableau(&mut doc, page, b"Annots", vec![Object::Reference(id)])?;
    }
    let refs: Vec<Object> = nouveaux.iter().map(|id| Object::Reference(*id)).collect();
    ajouter_au_tableau(&mut doc, acro_id, b"Fields", refs)?;

    // Les valeurs, avec leur apparence (le même chemin que `remplir`), puis la lecture seule.
    let valeurs: Vec<(String, String)> = ajouts.iter().filter_map(|a| a.valeur.clone().map(|v| (a.nom.clone(), v))).collect();
    if !valeurs.is_empty() {
        ecrire_champs(&mut doc, &valeurs, None)?;
    }
    for (a, id) in ajouts.iter().zip(&nouveaux) {
        if a.lecture_seule {
            dictionnaire_a_changer(&mut doc, *id)?.set("Ff", Object::Integer(1));
        }
    }
    doc.prune_objects();
    crate::ecriture::compact(&doc)
}
