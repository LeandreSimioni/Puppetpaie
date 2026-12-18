//! LA SIGNATURE DES COURRIELS.
//!
//! Une seule signature pour tous les courriels du logiciel (documents, contrats, avenants, demandes de fiche, CASC),
//! et un nom affiche devant l'adresse de la boite (vide : le nom de la compagnie). Les deux se posent dans la fiche Employeur :
//! `courriel_nom` (« Compagnie du Fil ») et `courriel_signature` (du HTML colle depuis une messagerie).
//!
//! Elle s'applique a UN endroit, `envoi::envoyer_suivi`, que tout courriel traverse : la boite (`Courriel::racine`)
//! dit ou lire la fiche. La formule finale du modele (« Bien a toi, ») reste ; ce qui la suivait (le prenom du
//! signataire et le nom de la compagnie) est remplace par la signature, en texte et en HTML. Sans signature posee,
//! rien ne change.
//!
//! Le HTML colle est nettoye (scripts, formulaires, cadres, gestionnaires d'evenements retires) et pese 150 Ko au
//! plus, images comprises : une image collee dans la signature pese tout son poids, un lien vers une image en ligne
//! presque rien. Au-dela, la fiche le signale et l'envoi refuse plutot que de partir sans signature.

use droit::fiche::Lue as _;
use std::path::Path;
use socle::echec::R;

use regex::Regex;

use declarations::champs::trop_lourde;
use crate::envoi::Message;

/// Les formules qui closent nos modeles : ce qui les suit est la signature.
const FORMULES: [&str; 2] = ["Bien à toi,", "Bien cordialement,"];

/// Les balises retirees avec ce qu'elles contiennent.
const BALISES_ET_CONTENU: [&str; 12] = ["script", "style", "iframe", "object", "embed", "form", "noscript", "template", "head", "title", "svg", "math"];

/// Les balises retirees, leur contenu garde.
const BALISES_SEULES: [&str; 10] = ["html", "body", "meta", "link", "base", "input", "button", "textarea", "select", "option"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Signature {
    /// Le nom affiche devant l'adresse (vide : l'adresse seule).
    pub nom: Option<String>,
    /// La signature posee (vide : la signature des modeles).
    pub corps: Option<CorpsDeSignature>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CorpsDeSignature {
    /// La signature en HTML, nettoyee.
    pub html: String,
    /// La meme en texte, pour les messageries sans HTML.
    pub texte: String,
}

/// La signature d'une fiche Employeur. `Err` : elle est posee mais trop lourde.
pub fn de_la_fiche(ent: &droit::fiche::ChampsEntreprise) -> R<Option<Signature>> {
    // Le nom affiche est celui de la case ; vide, celui de la compagnie (Léandre, 24/11/2026, #685).
    let nom = ent.courriel_nom.portee().map(|n| nom_sur(n.trim())).or_else(|| ent.nommee().map(|n| nom_sur(n.dit().trim())));
    let brut = ent.courriel_signature.portee().map(str::trim);
    if nom.is_none() && brut.is_none() {
        return Ok(None);
    }
    let mut corps = None;
    if let Some(brut) = brut {
        if let Some(m) = trop_lourde(brut) {
            return Err(socle::refus!("Rien n'est parti : {}. Allegez-la dans la fiche Employeur.", m));
        }
        let html = nettoyer(brut);
        corps = Some(CorpsDeSignature { texte: en_texte(&html), html });
    }
    Ok(Some(Signature { nom, corps }))
}

/// La signature de la compagnie de `racine` (`config/entreprise.json`).
pub fn du_poste(racine: &Path) -> R<Option<Signature>> {
    let p = droit::contexte::ENTREPRISE.dans(racine);
    if !p.exists() {
        return Ok(None);
    }
    // La fiche telle qu'elle vaut aujourd'hui, lue par sa forme : le fichier est date.
    let ent = mur::lire_fiche_posee::<droit::fiche::FicheEntrepriseDatee>(&p, droit::fiche::NomDeFiche::Entreprise)?.au(&droit::contexte::jour_reel());
    de_la_fiche(&ent)
}

/// Un nom affiche ne porte ni saut de ligne ni chevron : il part dans un en-tete.
fn nom_sur(nom: &str) -> String {
    nom.chars().filter(|c| !c.is_control() && *c != '<' && *c != '>').collect::<String>().trim().to_string()
}

fn re(motif: &str) -> Regex {
    Regex::new(motif).expect("motif de la signature")
}

/// Le HTML colle, sans ce qui n'a rien a faire dans une signature : scripts, styles de page, cadres, objets,
/// formulaires, en-tete de document, commentaires, gestionnaires d'evenements et liens `javascript:`.
pub fn nettoyer(html: &str) -> String {
    let mut h = html.to_string();
    h = re(r"(?s)<!--.*?-->").replace_all(&h, "").into_owned();
    for balise in BALISES_ET_CONTENU {
        h = re(&format!(r"(?is)<{b}\b[^>]*>.*?</{b}\s*>", b = balise)).replace_all(&h, "").into_owned();
        h = re(&format!(r"(?is)</?{b}\b[^>]*>", b = balise)).replace_all(&h, "").into_owned();
    }
    for balise in BALISES_SEULES {
        h = re(&format!(r"(?is)</?{b}\b[^>]*>", b = balise)).replace_all(&h, "").into_owned();
    }
    h = re(r#"(?is)\s+on[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).replace_all(&h, "").into_owned();
    h = re(r"(?i)(java|vb)script\s*:").replace_all(&h, "").into_owned();
    h.trim().to_string()
}

/// La signature en texte : les lignes du HTML, sans balises, entites decodees.
pub fn en_texte(html: &str) -> String {
    let mut t = re(r"(?i)<br\s*/?>").replace_all(html, "\n").into_owned();
    t = re(r"(?i)</(p|div|tr|li|h[1-6]|table|blockquote)\s*>").replace_all(&t, "\n").into_owned();
    t = re(r"(?i)</t[dh]\s*>").replace_all(&t, " ").into_owned();
    t = re(r"(?s)<[^>]*>").replace_all(&t, "").into_owned();
    let t = decoder_entites(&t);
    let mut lignes: Vec<String> = Vec::new();
    for l in t.split('\n') {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if l.is_empty() && lignes.last().is_none_or(|d: &String| d.is_empty()) {
            continue;
        }
        lignes.push(l);
    }
    while lignes.last().is_some_and(|l| l.is_empty()) {
        lignes.pop();
    }
    lignes.join("\n")
}

fn decoder_entites(t: &str) -> String {
    let nommees = [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&eacute;", "é"), ("&egrave;", "è"), ("&agrave;", "à"), ("&ccedil;", "ç")];
    let mut o = t.to_string();
    for (e, c) in nommees {
        o = o.replace(e, c);
    }
    let num = re(r"&#(x[0-9a-fA-F]+|[0-9]+);");
    o = num
        .replace_all(&o, |c: &regex::Captures| {
            let v = &c[1];
            let n = if let Some(h) = v.strip_prefix('x').or_else(|| v.strip_prefix('X')) { u32::from_str_radix(h, 16) } else { v.parse::<u32>() };
            // Une entite qui ne nomme aucun caractere (hors d'Unicode, ou trop longue pour un code) s'efface.
            n.into_iter().filter_map(char::from_u32).collect::<String>()
        })
        .into_owned();
    // `&amp;` en dernier : `&amp;lt;` reste `&lt;`.
    o.replace("&amp;", "&")
}

/// Le texte du message jusqu'a sa formule finale comprise (et son saut de ligne) ; sans formule, tout le texte
/// suivi d'une ligne vide.
fn tete_du_texte(corps: &str) -> String {
    let fin = FORMULES.iter().filter_map(|f| corps.rfind(&format!("{}\n", f)).map(|i| i + f.len() + 1)).max();
    match fin {
        Some(i) => corps[..i].to_string(),
        None => format!("{}\n\n", corps.trim_end()),
    }
}

/// Le bloc HTML de la signature.
fn bloc(s: &CorpsDeSignature) -> String {
    format!("<div class=\"signature\">{}</div>", s.html)
}

/// Le HTML du message, la signature a la place de celle du modele.
fn html_signe(html: &str, s: &CorpsDeSignature) -> String {
    // « Bien a toi,<br>Prenom<br>Compagnie</p> » : la formule reste, la suite part.
    for f in FORMULES {
        let cle = format!("{}<br>", f);
        if let Some(i) = html.rfind(&cle) {
            let debut = i + f.len();
            if let Some(j) = html[debut..].find("</p>") {
                let apres = debut + j + "</p>".len();
                return format!("{}</p>\n{}{}", &html[..debut], bloc(s), &html[apres..]);
            }
        }
    }
    // « <p>Bien cordialement,</p><p>...</p></div> » (le HTML tire du texte) : tout ce qui suit la formule part,
    // le cadre se referme.
    for f in FORMULES {
        let cle = format!("<p>{}</p>", f);
        if let Some(i) = html.rfind(&cle) {
            let apres = i + cle.len();
            let ferme = if html.trim_end().ends_with("</div>") { "</div>" } else { "" };
            return format!("{}{}{}", &html[..apres], bloc(s), ferme);
        }
    }
    // Ni l'un ni l'autre : la signature se pose a la fin, dans le cadre s'il y en a un.
    let t = html.trim_end();
    match t.strip_suffix("</div>") {
        Some(sans) => format!("{}{}</div>", sans, bloc(s)),
        None => format!("{}{}", t, bloc(s)),
    }
}

/// Le message signe. Sans signature HTML posee (le nom affiche seul), il reste tel quel.
pub fn signer<Pour: Clone>(message: &Message<Pour>, s: &Signature) -> Message<Pour> {
    let mut m = message.clone();
    let Some(s) = &s.corps else {
        return m;
    };
    let tete = tete_du_texte(&m.corps);
    m.corps = format!("{}{}\n", tete, s.texte);
    m.html = Some(match &m.html {
        None => html_signe(&socle::html::courriel_en_html(tete.trim_end()), s),
        Some(html) => html_signe(html, s),
    });
    m
}
