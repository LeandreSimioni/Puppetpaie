//! `moteur-atelier releve-conventions fichier <dossier> [<IDCC>...]` : LE TEXTE D'UNE CONVENTION, tel que la base KALI de la
//! DILA le livre, dans le fichier que la compagnie garde (`droit::texte_de_convention`) : `<dossier>/<IDCC>.json` ; sans
//! IDCC, celui de chaque convention suivie, la base lue une fois (le dossier `conventions/` du depot public, que GitHub
//! sert : `conventions/LISEZ-MOI.md`).
//!
//! C'est le seul texte d'une convention : nos donnees le citent (`droit::source::TexteCite::Convention`), l'atelier y lit
//! un article (`conventions.rs`). Il garde la forme recue : le plan dans l'ordre du conteneur, des textes et de leurs
//! sections (les fichiers de structure de la base), et le contenu de chaque article en blocs
//! (`droit::texte_de_convention::BlocDuTexte`), un tableau en rangees et en cases. Il se fabrique donc depuis les archives
//! de la base, la globale puis les livraisons parues depuis : le XML de chaque fichier, tel que servi.
//!
//! LA PERIODE : un mois ferme n'a plus besoin de la convention ; le fichier ne garde que les articles sans fin, ou dont la
//! fin tombe dans les douze mois avant le jour de sa fabrication, et les textes et sections qui en portent ; une version
//! d'une section finie avant ne se garde pas non plus (`Assemblage::de_la_periode`). SAUF UN ARTICLE QUE CITENT NOS
//! DONNEES (`citations`) : il se garde, quelle que soit sa fin, a sa place, avec les sections qui le portent
//! (`assembler`) ; un lien de nos donnees vers le texte ne casse jamais.
//!
//! LE PASSAGE DE LA SEMAINE DIT CE QU'IL FAUT TRAITER (`comparer`) : pour chaque article cite, le fichier servi sur `main`
//! et celui qui vient de se refaire ; un lien casse fait echouer le flux, un article cite qui change se nomme dans la PR.
//!
//! RIEN NE SE PERD EN SILENCE : une section ou un article que la structure range dans la periode et que la base ne porte
//! pas, un article dont le texte n'est pas dans le conteneur refusent la commande en les nommant. Une section sans titre
//! n'en perd rien : elle garde sa place et ses articles, sans titre.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use roxmltree::Node;

use crate::releve::entrepot_dila::{self as dila, dire, LecteurTar, LivraisonDila, Source};
use droit::dila::{EtatDuTexteDila, IdDila};
use droit::fiche::Idcc;
use droit::texte_de_convention::{
    AlignementDeConvention, AlignementVerticalDeConvention, AlineaDeConvention, ArticleDeLaConvention, BlocDuTexte, CaseDeConvention, ContenuDeCaseDeConvention,
    DivisionDeConvention, ElementDuPlan, MorceauDeConvention, RangeeDeConvention, RubriqueDuPlan, SectionDuPlan, StyleDeConvention, TableauDeConvention,
    TexteDeLaConvention, TexteDuPlan,
};
use socle::date::{Duree, Jour};
use socle::echec::R;

/// LA FIN QUE LA BASE ECRIT POUR « SANS FIN » : un article en vigueur porte `DATE_FIN` 2999-01-01 (releve le 28/11/2026
/// dans l'archive globale du 08/11/2026 : 706 des 871 articles de la 3090). Le fichier n'ecrit pas de fin pour lui.
const SANS_FIN: &str = "2999-01-01";

// ------------------------------------------------------------------ les fichiers de la base, au fil des archives

/// LES FICHIERS DE LA BASE QUI PORTENT UNE CONVENTION, tels que la derniere archive les a servis : le conteneur, la
/// structure et la version de chacun de ses textes, leurs sections, et ses articles (le XML de chacun, par identifiant).
struct FichiersDeLaConvention {
    conteneur: IdDila,
    /// Le XML du conteneur.
    fiche: Option<String>,
    /// Les textes que le conteneur a cites, dans une de ses versions lues : leurs fichiers se gardent.
    textes: HashSet<String>,
    structures: HashMap<String, String>,
    versions: HashMap<String, String>,
    sections: HashMap<String, String>,
    articles: HashMap<String, String>,
}

/// L'identifiant au bout du chemin d'un membre (`…/KALITEXT000028157267.xml`).
fn id_du_membre(nom: &str) -> &str {
    let fin = match nom.rsplit_once('/') {
        Some((_, f)) => f,
        None => nom,
    };
    match fin.strip_suffix(".xml") {
        Some(id) => id,
        None => fin,
    }
}

/// Le texte (KALITEXT) auquel une section ou un article appartient : le premier `cid` d'un texte de son XML, celui de son
/// contexte (`CONTEXTE/TEXTE cid` ; ses metadonnees, avant, n'en portent aucun).
fn texte_du_contexte(xml: &str) -> Option<&str> {
    static M: OnceLock<Regex> = OnceLock::new();
    M.get_or_init(|| Regex::new(r#"cid="(KALITEXT[0-9]{12})""#).expect("motif")).captures(xml).and_then(|c| c.get(1)).map(|m| m.as_str())
}

impl FichiersDeLaConvention {
    /// Les textes que le XML du conteneur cite (`LIEN_TXT idtxt`).
    fn noter_les_textes(&mut self, xml: &str) {
        static M: OnceLock<Regex> = OnceLock::new();
        for c in M.get_or_init(|| Regex::new(r#"idtxt="(KALITEXT[0-9]{12})""#).expect("motif")).captures_iter(xml) {
            self.textes.insert(c[1].to_string());
        }
    }

}

/// Fait defiler une archive et garde, de chaque fichier de chacune des conventions `toutes`, la version qu'elle sert : la
/// base ne se lit qu'une fois pour toutes. Le conteneur vient en tete de chaque archive (puis les sections, les textes,
/// les articles : l'ordre de la base, releve le 28/11/2026 dans la globale et une livraison) : les textes qu'il cite sont
/// connus quand leurs fichiers passent. Une liste des suppressions retire ce qu'elle nomme.
///
/// UN ARTICLE EST A LA CONVENTION dont le conteneur cite son texte (`CONTEXTE/TEXTE cid`), ou que son contexte nomme. Un
/// texte que deux conteneurs citent (`LIEN_TXT`) n'a qu'un fichier par article, et le contexte de chacun n'y nomme qu'un
/// conteneur : l'accord du 01/07/2019 sur la CPPNI (KALITEXT000039332783), cite par le conteneur de la 2121
/// (KALICONT000005635096) et par celui de la 2770 (KALICONT000023974024), a des articles dont le contexte ne nomme que
/// celui de la 2770 (releve le 02/12/2026 dans l'archive globale du 08/11/2026 : KALIARTI000039332810, 039332787,
/// 039332807). Inference des pieces : la documentation de la DILA n'est pas deposee.
fn passer<L: Read>(toutes: &mut [FichiersDeLaConvention], tar: &mut LecteurTar<L>) -> R<()> {
    let conteneurs: Vec<String> = toutes.iter().map(|f| f.conteneur.texte().to_string()).collect();
    while let Some(m) = tar.suivant()? {
        if !m.fichier {
            continue;
        }
        if m.nom.ends_with(".dat") && m.nom.contains("suppression") {
            let liste = String::from_utf8_lossy(&tar.lire()?).into_owned();
            for l in socle::texte::lignes_du_texte(&liste).into_iter().map(dila::sans_blancs).filter(|l| !l.is_empty()) {
                let id = id_du_membre(l);
                for f in toutes.iter_mut() {
                    f.structures.remove(id);
                    f.versions.remove(id);
                    f.sections.remove(id);
                    f.articles.remove(id);
                }
            }
            continue;
        }
        if !m.nom.ends_with(".xml") {
            continue;
        }
        let id = id_du_membre(&m.nom).to_string();
        if m.nom.contains("/conteneur/") {
            if conteneurs.contains(&id) {
                let xml = String::from_utf8_lossy(&tar.lire()?).into_owned();
                for f in toutes.iter_mut().filter(|f| f.conteneur.texte() == id) {
                    f.noter_les_textes(&xml);
                    f.fiche = Some(xml.clone());
                }
            }
        } else if m.nom.contains("/texte/struct/") || m.nom.contains("/texte/version/") {
            if toutes.iter().any(|f| f.textes.contains(&id)) {
                let xml = String::from_utf8_lossy(&tar.lire()?).into_owned();
                let structure = m.nom.contains("/texte/struct/");
                for f in toutes.iter_mut().filter(|f| f.textes.contains(&id)) {
                    let ou = if structure { &mut f.structures } else { &mut f.versions };
                    ou.insert(id.clone(), xml.clone());
                }
            }
        } else if m.nom.contains("/section_ta/") {
            let xml = String::from_utf8_lossy(&tar.lire()?).into_owned();
            if let Some(t) = texte_du_contexte(&xml) {
                for f in toutes.iter_mut().filter(|f| f.textes.contains(t)) {
                    f.sections.insert(id.clone(), xml.clone());
                }
            }
        } else if m.nom.contains("/article/") {
            let xml = String::from_utf8_lossy(&tar.lire()?).into_owned();
            let texte = texte_du_contexte(&xml);
            for (f, cont) in toutes.iter_mut().zip(&conteneurs) {
                if texte.is_some_and(|t| f.textes.contains(t)) || xml.contains(cont.as_str()) {
                    f.articles.insert(id.clone(), xml.clone());
                }
            }
        }
    }
    Ok(())
}

/// Le conteneur KALI de la convention `idcc`, tel que `sources.json` le cite.
fn conteneur_de(manifeste: &crate::sources::Manifeste, idcc: &Idcc) -> R<IdDila> {
    let suivies = crate::releve::conventions::suivies(manifeste);
    match suivies.0.iter().find(|(_, i)| i.as_str() == &**idcc) {
        Some((c, _)) => IdDila::lire(c),
        None => Err(refus!("La convention {} n'est pas suivie : sources.json ne cite aucun de ses textes.", idcc)),
    }
}

/// Lit la base KALI (l'archive globale la plus recente, puis les livraisons parues depuis, dans l'ordre) une fois, et rend
/// les fichiers de chaque convention de `conteneurs`, dans leur ordre, et ce qui a ete lu (la note `source` du fichier).
fn lire_la_base(source: &dyn Source, conteneurs: Vec<IdDila>) -> R<(Vec<FichiersDeLaConvention>, String)> {
    let mut f: Vec<FichiersDeLaConvention> = conteneurs
        .into_iter()
        .map(|conteneur| FichiersDeLaConvention {
            conteneur,
            fiche: None,
            textes: HashSet::new(),
            structures: HashMap::new(),
            versions: HashMap::new(),
            sections: HashMap::new(),
            articles: HashMap::new(),
        })
        .collect();
    let glob = crate::releve::conventions::globale(source)?;
    dire(&format!("== base KALI entiere : {} ==", glob));
    passer(&mut f, &mut dila::tar_gz(source.flux(&format!("{}{}", crate::releve::conventions::BASE, glob))?))?;
    let date_globale = Regex::new(r"(\d{8})").expect("motif").captures(&glob).map(|c| c[1].to_string()).ok_or_else(|| refus!("« {} » : une archive globale sans date", glob))?;
    let livraisons: Vec<LivraisonDila> =
        dila::livraisons(&dila::page(source, crate::releve::conventions::BASE)?, "KALI")?.into_iter().filter(|l| l.jour().aaaammjj() >= date_globale).collect();
    dire(&format!("== {} livraison(s) depuis ==", livraisons.len()));
    let urls: Vec<String> = livraisons.iter().map(|l| format!("{}KALI_{}.tar.gz", crate::releve::conventions::BASE, l)).collect();
    let mut panne = None;
    dila::en_ordre(source, &urls, 8, |i, octets| {
        // Une livraison manquee arrete tout : la suivante ne s'applique pas par-dessus un trou.
        let r = octets.and_then(|o| passer(&mut f, &mut dila::archive(&o)));
        match r {
            Ok(()) => true,
            Err(e) => {
                panne = Some(e.reformuler(|p| format!("livraison {} : {}", livraisons[i], p)));
                false
            }
        }
    });
    if let Some(e) = panne {
        return Err(e);
    }
    let source = match livraisons.last() {
        Some(l) => format!("Base KALI de la DILA (open data) : l'archive {}, puis {} livraison(s) jusqu'à celle du {}.", glob, livraisons.len(), l.jour().jj_mm_aaaa()),
        None => format!("Base KALI de la DILA (open data) : l'archive {}.", glob),
    };
    Ok((f, source))
}

// ------------------------------------------------------------------ le XML d'un fichier de la base

/// Le premier enfant de `n` nomme `nom`.
fn enfant<'a, 'i>(n: Node<'a, 'i>, nom: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == nom)
}

/// L'element au bout de `chemin` sous `n`.
fn au_bout<'a, 'i>(n: Node<'a, 'i>, chemin: &[&str]) -> Option<Node<'a, 'i>> {
    let mut courant = n;
    for nom in chemin {
        courant = enfant(courant, nom)?;
    }
    Some(courant)
}

/// Le texte d'un element, ses blancs ramenes a un (comme une page les montre), s'il dit quelque chose.
fn texte_simple(n: Node) -> Option<String> {
    let t: String = n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect();
    let t = blancs_ramenes(&t);
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

/// Le texte au bout de `chemin`, s'il y est et dit quelque chose.
fn texte_au_bout(n: Node, chemin: &[&str]) -> Option<String> {
    au_bout(n, chemin).and_then(texte_simple)
}

/// Un jour ecrit `AAAA-MM-JJ` par la base ; un element absent ou vide n'en dit aucun.
fn jour_lu(t: Option<String>, ou: &str) -> R<Option<Jour>> {
    match t {
        Some(d) => match socle::piece::Zone::lue(&d, socle::piece::format::JourIso).valeur() {
            Some(j) => Ok(Some(j)),
            None => Err(refus!("{} : « {} » n'est pas un jour AAAA-MM-JJ", ou, d)),
        },
        None => Ok(None),
    }
}

/// La fin d'un texte ou d'un article : aucune quand la base ecrit `SANS_FIN`.
fn fin_lue(t: Option<String>, ou: &str) -> R<Option<Jour>> {
    jour_lu(t.filter(|d| d != SANS_FIN), ou)
}

/// Un etat ecrit par la base ; un element absent ou vide n'en dit aucun.
fn etat_lu(t: Option<String>) -> R<Option<EtatDuTexteDila>> {
    t.map(|e| EtatDuTexteDila::lire(&e)).transpose()
}

fn document<'i>(xml: &'i str, ou: &str) -> R<roxmltree::Document<'i>> {
    roxmltree::Document::parse(xml).map_err(|e| refus!("{} : XML illisible ({})", ou, e))
}

// ------------------------------------------------------------------ le contenu d'un article, en blocs

/// Les blancs qu'une page ramene a un seul : ceux de HTML (l'espace, la tabulation, les sauts de ligne et de page).
/// L'espace insecable n'en est pas un : il se garde.
fn blanc_html(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

/// `t`, chaque suite de blancs ramenee a un blanc, sans blanc de tete ni de queue.
fn blancs_ramenes(t: &str) -> String {
    t.split(blanc_html).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Refuse un attribut que l'element `n` porte et que sa forme ne lit pas : un attribut neuf de la DILA se dit, il ne se
/// perd pas en silence. `ignores` : ceux que la forme ne garde pas, sachant ce qu'ils sont (la largeur d'une case en
/// pixels, la bordure d'un tableau, toujours 1).
fn attributs_connus(n: Node, lus: &[&str], ignores: &[&str], ou: &str) -> R<()> {
    match n.attributes().find(|a| !lus.contains(&a.name()) && !ignores.contains(&a.name())) {
        Some(a) => Err(refus!("{} : l'élément <{}> porte l'attribut {}=\"{}\", que la lecture ne connaît pas", ou, n.tag_name().name(), a.name(), a.value())),
        None => Ok(()),
    }
}

fn alignement(n: Node, ou: &str) -> R<Option<AlignementDeConvention>> {
    match n.attribute("align") {
        None => Ok(None),
        Some("left") => Ok(Some(AlignementDeConvention::Gauche)),
        Some("center") => Ok(Some(AlignementDeConvention::Centre)),
        Some("right") => Ok(Some(AlignementDeConvention::Droite)),
        Some(a) => Err(refus!("{} : align=\"{}\" sur <{}>, que la lecture ne connaît pas", ou, a, n.tag_name().name())),
    }
}

fn alignement_vertical(n: Node, ou: &str) -> R<Option<AlignementVerticalDeConvention>> {
    match n.attribute("valign") {
        None => Ok(None),
        Some("top") => Ok(Some(AlignementVerticalDeConvention::Haut)),
        Some("bottom") => Ok(Some(AlignementVerticalDeConvention::Bas)),
        Some(a) => Err(refus!("{} : valign=\"{}\" sur <{}>, que la lecture ne connaît pas", ou, a, n.tag_name().name())),
    }
}

fn etendue(n: Node, nom: &str, ou: &str) -> R<Option<usize>> {
    match n.attribute(nom) {
        None => Ok(None),
        Some(v) => v.trim().parse::<usize>().map(Some).map_err(|_| refus!("{} : {}=\"{}\" n'est pas un nombre de cases", ou, nom, v)),
    }
}

/// Un element de texte (et non de bloc) : ce qui se lit dans une ligne.
fn en_ligne(n: Node) -> bool {
    n.is_text() || (n.is_element() && matches!(n.tag_name().name(), "br" | "strong" | "b" | "em" | "i" | "u" | "sup" | "font"))
}

/// Les styles `styles` et `s` en plus, ranges, chacun une fois.
fn avec(styles: &[StyleDeConvention], s: StyleDeConvention) -> Vec<StyleDeConvention> {
    let mut v = styles.to_vec();
    if !v.contains(&s) {
        v.push(s);
        v.sort();
    }
    v
}

/// Ajoute a `lignes` ce que porte l'element de texte `n` (un texte, un saut de ligne, un style et ce qu'il entoure).
fn lire_en_ligne(n: Node, styles: &[StyleDeConvention], lignes: &mut Vec<Vec<MorceauDeConvention>>, ou: &str) -> R<()> {
    if n.is_text() {
        let t = n.text().ok_or_else(|| refus!("{} : un texte vide", ou))?;
        let ligne = lignes.last_mut().ok_or_else(|| refus!("{} : une ligne sans debut", ou))?;
        ligne.push(MorceauDeConvention { texte: t.to_string(), styles: styles.to_vec() });
        return Ok(());
    }
    if !n.is_element() {
        return Ok(());
    }
    let nom = n.tag_name().name();
    let style = match nom {
        "br" => {
            attributs_connus(n, &[], &["clear"], ou)?;
            lignes.push(Vec::new());
            return Ok(());
        }
        "strong" | "b" => Some(StyleDeConvention::Gras),
        "em" | "i" => Some(StyleDeConvention::Italique),
        "u" => Some(StyleDeConvention::Souligne),
        "sup" => Some(StyleDeConvention::Exposant),
        "font" => None,
        _ => return Err(refus!("{} : un élément <{}> au milieu du texte, que la lecture ne connaît pas", ou, nom)),
    };
    let styles = match style {
        Some(s) => {
            attributs_connus(n, &[], &[], ou)?;
            avec(styles, s)
        }
        None => {
            attributs_connus(n, &["color", "size"], &[], ou)?;
            // Le gris des notes de la DILA (« (1) Avenant… ») ; le noir est la couleur du texte, il ne change rien.
            let mut v = match n.attribute("color").map(|c| c.trim_start_matches('#')) {
                None | Some("000000") => styles.to_vec(),
                Some("808080") | Some("999999") => avec(styles, StyleDeConvention::Gris),
                Some(c) => return Err(refus!("{} : <font color=\"{}\">, une couleur que la lecture ne connaît pas", ou, c)),
            };
            match n.attribute("size") {
                None => {}
                Some("1") => v = avec(&v, StyleDeConvention::Petit),
                Some(s) => return Err(refus!("{} : <font size=\"{}\">, une taille que la lecture ne connaît pas", ou, s)),
            }
            v
        }
    };
    for c in n.children() {
        lire_en_ligne(c, &styles, lignes, ou)?;
    }
    Ok(())
}

/// Les lignes d'un alinea telles qu'une page les montre : dans chaque ligne, une suite de blancs est un blanc, qu'elle
/// passe d'un morceau a l'autre ou non, et la ligne n'en a ni en tete ni en queue ; deux morceaux voisins de memes
/// styles n'en font qu'un, un morceau vide s'en va.
fn lignes_montrees(lignes: Vec<Vec<MorceauDeConvention>>) -> Vec<Vec<MorceauDeConvention>> {
    lignes
        .into_iter()
        .map(|ligne| {
            let mut out: Vec<MorceauDeConvention> = Vec::new();
            // Vrai : ce qui precede est un blanc, ou le debut de la ligne.
            let mut apres_un_blanc = true;
            for m in ligne {
                let mut t = String::new();
                for c in m.texte.chars() {
                    if blanc_html(c) {
                        if !apres_un_blanc {
                            t.push(' ');
                            apres_un_blanc = true;
                        }
                    } else {
                        t.push(c);
                        apres_un_blanc = false;
                    }
                }
                if t.is_empty() {
                    continue;
                }
                match out.last_mut() {
                    Some(d) if d.styles == m.styles => d.texte.push_str(&t),
                    _ => out.push(MorceauDeConvention { texte: t, styles: m.styles }),
                }
            }
            // Le blanc de queue : celui du dernier morceau, et le morceau s'il n'etait que lui.
            if let Some(d) = out.last_mut() {
                if d.texte.ends_with(' ') {
                    d.texte.pop();
                }
            }
            out.retain(|m| !m.texte.is_empty());
            out
        })
        .collect()
}

/// L'alinea que forment les elements de texte `noeuds`, avec son alignement.
fn alinea(noeuds: &[Node], alignement: Option<AlignementDeConvention>, ou: &str) -> R<AlineaDeConvention> {
    let mut lignes: Vec<Vec<MorceauDeConvention>> = vec![Vec::new()];
    for n in noeuds {
        lire_en_ligne(*n, &[], &mut lignes, ou)?;
    }
    Ok(AlineaDeConvention { alignement, lignes: lignes_montrees(lignes) })
}

/// LES BLOCS QUE PORTE `n` (le contenu d'un article, d'une case, d'une division), dans l'ordre : chaque paragraphe,
/// tableau ou division, et entre eux le texte hors de tout paragraphe, s'il dit quelque chose ou saute une ligne (les
/// seuls blancs entre deux blocs ne sont que la mise en page du XML).
fn blocs(n: Node, ou: &str) -> R<Vec<BlocDuTexte>> {
    /// Le texte hors de tout paragraphe qui attend, pose en bloc s'il dit quelque chose ou saute une ligne.
    fn poser(texte: &mut Vec<Node>, out: &mut Vec<BlocDuTexte>, ou: &str) -> R<()> {
        let dit = texte.iter().any(|t| !(t.is_text() && t.text().is_some_and(|x| x.chars().all(blanc_html))));
        if dit {
            out.push(BlocDuTexte::Texte(alinea(texte, None, ou)?));
        }
        texte.clear();
        Ok(())
    }
    let mut out = Vec::new();
    let mut texte: Vec<Node> = Vec::new();
    for c in n.children() {
        if c.is_comment() || c.is_pi() {
            continue;
        }
        if en_ligne(c) {
            texte.push(c);
            continue;
        }
        poser(&mut texte, &mut out, ou)?;
        match c.tag_name().name() {
            "p" => {
                attributs_connus(c, &["align"], &[], ou)?;
                let enfants: Vec<Node> = c.children().filter(|x| !x.is_comment()).collect();
                if let Some(x) = enfants.iter().find(|x| !en_ligne(**x)) {
                    return Err(refus!("{} : un élément <{}> dans un paragraphe, que la lecture ne connaît pas", ou, x.tag_name().name()));
                }
                out.push(BlocDuTexte::Paragraphe(alinea(&enfants, alignement(c, ou)?, ou)?));
            }
            "div" => {
                attributs_connus(c, &["align"], &[], ou)?;
                out.push(BlocDuTexte::Division(DivisionDeConvention { alignement: alignement(c, ou)?, blocs: blocs(c, ou)? }));
            }
            "table" => out.push(BlocDuTexte::Tableau(tableau(c, ou)?)),
            autre => return Err(refus!("{} : un élément <{}>, que la lecture ne connaît pas", ou, autre)),
        }
    }
    poser(&mut texte, &mut out, ou)?;
    Ok(out)
}

/// Refuse un texte pose directement dans `n` (un tableau, son corps, une rangee), ou seules des cases en portent : il ne
/// se perd pas en silence. Les blancs n'y sont que la mise en page du XML.
fn sans_texte(n: Node, ou: &str) -> R<()> {
    match n.children().filter(|c| c.is_text()).filter_map(|c| c.text()).find(|t| !t.chars().all(blanc_html)) {
        Some(t) => Err(refus!("{} : du texte (« {} ») directement dans <{}>, hors de toute case", ou, blancs_ramenes(t), n.tag_name().name())),
        None => Ok(()),
    }
}

/// Une rangee (`<tr>`) et ses cases.
fn rangee(tr: Node, ou: &str) -> R<RangeeDeConvention> {
    attributs_connus(tr, &["align"], &[], ou)?;
    sans_texte(tr, ou)?;
    let mut cases = Vec::new();
    for td in tr.children().filter(|x| x.is_element()) {
        attributs_connus(td, &["align", "valign", "colspan", "rowspan"], &["width", "height"], ou)?;
        let contenu = ContenuDeCaseDeConvention {
            colonnes: etendue(td, "colspan", ou)?,
            rangees: etendue(td, "rowspan", ou)?,
            alignement: alignement(td, ou)?,
            alignement_vertical: alignement_vertical(td, ou)?,
            blocs: blocs(td, ou)?,
        };
        cases.push(match td.tag_name().name() {
            "th" => CaseDeConvention::Entete(contenu),
            "td" => CaseDeConvention::Donnee(contenu),
            autre => return Err(refus!("{} : un élément <{}> dans une rangée, que la lecture ne connaît pas", ou, autre)),
        });
    }
    Ok(RangeeDeConvention { alignement: alignement(tr, ou)?, cases })
}

/// Les rangees que porte `n`, l'en-tete ou le corps d'un tableau.
fn rangees(n: Node, ou: &str) -> R<Vec<RangeeDeConvention>> {
    attributs_connus(n, &[], &[], ou)?;
    sans_texte(n, ou)?;
    let mut out = Vec::new();
    for tr in n.children().filter(|x| x.is_element()) {
        if tr.tag_name().name() != "tr" {
            return Err(refus!("{} : un élément <{}> parmi les rangées d'un tableau, que la lecture ne connaît pas", ou, tr.tag_name().name()));
        }
        out.push(rangee(tr, ou)?);
    }
    Ok(out)
}

/// Un tableau : son en-tete (`<thead>`), puis ses rangees (`<tbody>`, ou posees sous le tableau meme).
fn tableau(n: Node, ou: &str) -> R<TableauDeConvention> {
    attributs_connus(n, &[], &["border", "cellpadding", "cellspacing", "width", "align"], ou)?;
    sans_texte(n, ou)?;
    let mut t = TableauDeConvention { entete: Vec::new(), rangees: Vec::new() };
    for c in n.children().filter(|x| x.is_element()) {
        match c.tag_name().name() {
            "thead" => t.entete.extend(rangees(c, ou)?),
            "tbody" => t.rangees.extend(rangees(c, ou)?),
            "tr" => t.rangees.push(rangee(c, ou)?),
            autre => return Err(refus!("{} : un élément <{}> dans un tableau, que la lecture ne connaît pas", ou, autre)),
        }
    }
    Ok(t)
}

// ------------------------------------------------------------------ un article, un texte, le plan

/// L'ARTICLE DE XML `xml`, tel que le fichier le garde (ses metadonnees, son contenu et sa note en blocs), et le texte
/// auquel il appartient (`CONTEXTE/TEXTE cid`), qui le range quand le plan ne l'atteint pas.
fn article(xml: &str, id: &str) -> R<(ArticleDeLaConvention, IdDila)> {
    let doc = document(xml, id)?;
    let racine = doc.root_element();
    let meta = |c: &str| texte_au_bout(racine, &["META", "META_SPEC", "META_ARTICLE", c]);
    let contexte = enfant(racine, "CONTEXTE").ok_or_else(|| refus!("{} : un article sans CONTEXTE", id))?;
    let texte = enfant(contexte, "TEXTE").and_then(|t| t.attribute("cid")).ok_or_else(|| refus!("{} : un article sans son texte (CONTEXTE/TEXTE cid)", id))?;
    let contenu = |bloc: &str| -> R<Vec<BlocDuTexte>> {
        match au_bout(racine, &[bloc, "CONTENU"]) {
            Some(c) => blocs(c, id),
            None => Ok(Vec::new()),
        }
    };
    let a = ArticleDeLaConvention {
        id: droit::dila::Kaliarti::lire(id)?,
        num: meta("NUM"),
        titre: meta("TITRE"),
        etat: etat_lu(meta("ETAT"))?,
        debut: jour_lu(meta("DATE_DEBUT"), id)?,
        fin: fin_lue(meta("DATE_FIN"), id)?,
        blocs: contenu("BLOC_TEXTUEL")?,
        nota: contenu("NOTA")?,
    };
    Ok((a, IdDila::lire(texte)?))
}

/// Le nombre d'articles que porte `contenu`, ses sections comprises.
fn articles_portes(contenu: &[ElementDuPlan]) -> usize {
    contenu
        .iter()
        .map(|e| match e {
            ElementDuPlan::Article(_) => 1,
            ElementDuPlan::Section(s) => articles_portes(&s.contenu),
        })
        .sum()
}

/// CE QUE LE PLAN GARDE : la periode, les articles cites que la periode ecarterait (`cites`), et les articles deja ranges
/// (chacun n'a qu'une place).
struct Assemblage<'f> {
    fichiers: &'f FichiersDeLaConvention,
    depuis: Jour,
    /// LES ARTICLES QUE CITENT NOS DONNEES ET QUE LA PERIODE ECARTERAIT : ils se gardent, quelle que soit leur fin, a
    /// leur place dans le plan, et les sections qui les portent avec eux, meme finies. Vide, l'assemblage ne garde que
    /// la periode.
    cites: &'f HashSet<String>,
    vus: HashSet<String>,
}

impl Assemblage<'_> {
    /// LE LIEN `lien` D'UNE STRUCTURE EST-IL DE LA PERIODE ? Une structure range chaque version d'une section ou d'un
    /// article, chacune ses dates (`debut`, `fin`) : la 3090 range ainsi, dans son texte de base, le « Titre Ier » fini le
    /// 01/01/2024 puis celui qui l'a remplace, et les memes articles sous l'un et l'autre (releve le 28/11/2026 dans
    /// l'archive globale du 08/11/2026). Une version finie avant `depuis` ne se garde pas, comme un article fini.
    fn de_la_periode(&self, lien: Node, ou: &str) -> R<bool> {
        Ok(fin_lue(lien.attribute("fin").map(str::to_string), ou)?.is_none_or(|f| f >= self.depuis))
    }

    /// L'article `id`, qu'un lien range ici : lu, s'il est de la periode (ou cite, `cites`) et n'est pas deja range plus
    /// haut (deux versions d'une section, toutes deux de la periode, portent les memes articles : le premier lien les
    /// range). Un article que la base ne porte pas refuse la commande : son texte serait perdu.
    fn article(&mut self, id: &str, ou: &str) -> R<Option<ArticleDeLaConvention>> {
        if self.vus.contains(id) {
            return Ok(None);
        }
        let Some(xml) = self.fichiers.articles.get(id) else {
            return Err(refus!("{} : l'article {} que la structure range n'est pas dans la base lue", ou, id));
        };
        let (a, _) = article(xml, id)?;
        if a.fin.is_some_and(|f| f < self.depuis) && !self.cites.contains(id) {
            return Ok(None);
        }
        self.vus.insert(id.to_string());
        Ok(Some(a))
    }

    /// Ce que porte la structure `n` (celle d'un texte, `STRUCT`, ou d'une section, `STRUCTURE_TA`), dans son ordre : ses
    /// sections et ses articles, ceux de la periode ; une section qui n'en porte aucun ne se garde pas. Une section de la
    /// periode que la base ne porte pas refuse la commande : ses articles seraient perdus.
    ///
    /// UN LIEN HORS DE LA PERIODE (ou sous une section qui l'est : `hors`) ne garde que les articles cites (`cites`), et
    /// les sections qui les portent : sans article cite, il ne se lit meme pas, comme avant qu'un article soit cite. Une
    /// section ou un article qu'il range et que la base ne porte pas n'y sont pas cherches : un article cite qu'aucun
    /// lien n'atteint se range a la fin de son texte (`assembler`).
    fn contenu(&mut self, n: Node, ou: &str, hors: bool) -> R<Vec<ElementDuPlan>> {
        let mut out = Vec::new();
        for c in n.children().filter(|x| x.is_element()) {
            let id = c.attribute("id").ok_or_else(|| refus!("{} : un lien <{}> sans identifiant", ou, c.tag_name().name()))?;
            if !matches!(c.tag_name().name(), "LIEN_ART" | "LIEN_SECTION_TA") {
                return Err(refus!("{} : un lien <{}> dans une structure, que la lecture ne connaît pas", ou, c.tag_name().name()));
            }
            let seulement_les_cites = hors || !self.de_la_periode(c, id)?;
            if seulement_les_cites && self.cites.is_empty() {
                continue;
            }
            match c.tag_name().name() {
                "LIEN_ART" => {
                    if seulement_les_cites && !self.cites.contains(id) {
                        continue;
                    }
                    if let Some(a) = self.article(id, ou)? {
                        out.push(ElementDuPlan::Article(a));
                    }
                }
                _ => {
                    let Some(xml) = self.fichiers.sections.get(id) else {
                        if seulement_les_cites {
                            continue;
                        }
                        return Err(refus!("{} : la section {} que la structure range n'est pas dans la base lue", ou, id));
                    };
                    let doc = document(xml, id)?;
                    let racine = doc.root_element();
                    // Une section sans titre se garde telle quelle, a sa place, avec ses articles : la base en livre
                    // (`<TITRE_TA/>`, un lien sans texte), dans la 1922 (KALISCTA000018121818, qui porte les annexes I
                    // et II de l'avenant n° 10 du 05/07/2007) comme dans la 2642 (KALISCTA000049812223, vide).
                    let titre = texte_au_bout(racine, &["TITRE_TA"]).or_else(|| texte_simple(c));
                    let contenu = match enfant(racine, "STRUCTURE_TA") {
                        Some(s) => self.contenu(s, id, seulement_les_cites)?,
                        None => Vec::new(),
                    };
                    if !contenu.is_empty() {
                        out.push(ElementDuPlan::Section(SectionDuPlan { id: IdDila::lire(id)?, titre, contenu }));
                    }
                }
            }
        }
        Ok(out)
    }

    /// Le texte `id` du plan, tel que sa version le dit, et ce que porte sa structure ; `titre_du_lien` : le titre que le
    /// conteneur lui donne, s'il n'a pas de version lue. Sans structure lue, il ne porte rien de lui-meme, et ses articles
    /// s'y rangent a la fin (`assembler`) ; un texte qui ne porte aucun article de la periode quitte le plan, a la fin.
    fn texte(&mut self, id: &str, titre_du_lien: Option<&str>) -> R<TexteDuPlan> {
        let contenu = match self.fichiers.structures.get(id) {
            Some(xml) => {
                let doc = document(xml, id)?;
                match enfant(doc.root_element(), "STRUCT") {
                    Some(s) => self.contenu(s, id, false)?,
                    None => Vec::new(),
                }
            }
            None => {
                dire(&format!("  le texte {} n'a pas de structure dans la base lue : ses articles se rangent dans l'ordre de leur numéro", id));
                Vec::new()
            }
        };
        let du_lien = || -> R<String> { Ok(titre_du_lien.ok_or_else(|| refus!("{} : un texte sans titre", id))?.to_string()) };
        let Some(xml) = self.fichiers.versions.get(id) else {
            dire(&format!("  ! le texte {} n'a pas de version dans la base lue : son titre est celui du conteneur", id));
            return Ok(TexteDuPlan {
                id: IdDila::lire(id)?,
                titre: du_lien()?,
                titre_court: None,
                nature: None,
                signe_le: None,
                etat: None,
                debut: None,
                fin: None,
                extension: None,
                contenu,
            });
        };
        let doc = document(xml, id)?;
        let r = doc.root_element();
        let v = |c: &str| texte_au_bout(r, &["META", "META_SPEC", "META_TEXTE_VERSION", c]);
        let titre_court = v("TITRE");
        let titre = match v("TITREFULL").or_else(|| titre_court.clone()) {
            Some(x) => x,
            None => du_lien()?,
        };
        Ok(TexteDuPlan {
            id: IdDila::lire(id)?,
            titre,
            titre_court,
            nature: texte_au_bout(r, &["META", "META_COMMUN", "NATURE"]),
            signe_le: jour_lu(texte_au_bout(r, &["META", "META_SPEC", "META_TEXTE_CHRONICLE", "DATE_TEXTE"]).filter(|d| d != SANS_FIN), id)?,
            etat: etat_lu(v("ETAT"))?,
            debut: jour_lu(v("DATE_DEBUT"), id)?,
            fin: fin_lue(v("DATE_FIN"), id)?,
            extension: v("LIBELLE_EXTENSION"),
            contenu,
        })
    }
}

/// LE PLAN DU CONTENEUR `racine` : ses rubriques, leurs textes, ce qu'ils portent, assembles par `a`.
fn plan_du_conteneur(a: &mut Assemblage, racine: Node, ou: &str) -> R<Vec<RubriqueDuPlan>> {
    let mut plan = Vec::new();
    let structure = enfant(racine, "STRUCTURE_TXT").ok_or_else(|| refus!("{} : un conteneur sans STRUCTURE_TXT", ou))?;
    for tm in structure.children().filter(|x| x.is_element()) {
        if tm.tag_name().name() != "TM" {
            return Err(refus!("{} : un élément <{}> dans la structure du conteneur, que la lecture ne connaît pas", ou, tm.tag_name().name()));
        }
        let titre_tm = texte_au_bout(tm, &["TITRE_TM"]).ok_or_else(|| refus!("{} : une rubrique sans titre", ou))?;
        let mut textes = Vec::new();
        for l in tm.children().filter(|x| x.is_element()) {
            match l.tag_name().name() {
                "TITRE_TM" => {}
                "LIEN_TXT" => {
                    let id = l.attribute("idtxt").ok_or_else(|| refus!("{} : un lien vers un texte sans identifiant", ou))?;
                    textes.push(a.texte(id, l.attribute("titretxt").map(str::trim))?);
                }
                autre => return Err(refus!("{} : un élément <{}> dans une rubrique du conteneur, que la lecture ne connaît pas", ou, autre)),
            }
        }
        plan.push(RubriqueDuPlan { titre: titre_tm, textes });
    }
    Ok(plan)
}

/// LE TEXTE DE LA CONVENTION, assemble depuis les fichiers lus : le plan du conteneur (ses rubriques, leurs textes, leurs
/// sections, leurs articles de la periode, chacun a sa place). Un article de la convention que le plan n'atteint pas se
/// range a la fin de son texte (le dire le compte) ; un article dont le texte n'est pas dans le conteneur n'a pas de
/// place : la commande refuse en le nommant, son texte serait perdu.
///
/// UN ARTICLE QUE CITENT NOS DONNEES (`cites`, `citations`) NE QUITTE JAMAIS LE FICHIER : une donnee d'une annee passee
/// cite legitimement un article fini (la 1285 en porte un fini le 01/07/2025, la 3090 deux finis en 2021 et 2023, releve
/// du 02/12/2026), et son lien vers le texte ne doit pas casser. Le plan s'assemble d'abord sur la periode seule ; les
/// articles cites de la convention qu'il n'a pas gardes s'y ajoutent ensuite, a leur place, en le refaisant avec eux
/// (`Assemblage::cites`) : un article cite qu'il garde deja reste la ou la periode le range.
fn assembler(idcc: &Idcc, f: &FichiersDeLaConvention, source: String, aujourdhui: Jour, cites: &HashSet<String>) -> R<TexteDeLaConvention> {
    let ou = f.conteneur.texte();
    let fiche = f.fiche.as_deref().ok_or_else(|| refus!("{} : le conteneur n'est pas dans la base lue", ou))?;
    let doc = document(fiche, ou)?;
    let racine = doc.root_element();
    let titre = texte_au_bout(racine, &["META", "META_SPEC", "META_CONTENEUR", "TITRE"]).ok_or_else(|| refus!("{} : un conteneur sans titre", ou))?;
    let depuis = aujourdhui.avant(Duree::mois(12))?;
    let aucun = HashSet::new();
    let mut a = Assemblage { fichiers: f, depuis, cites: &aucun, vus: HashSet::new() };
    let mut plan = plan_du_conteneur(&mut a, racine, ou)?;
    // Seuls les articles cites que la periode ecarte (finis avant `depuis`) : un article cite de la periode que le plan
    // n'atteint pas va aux restes, comme tout article de la periode.
    let mut a_garder: HashSet<String> = HashSet::new();
    for (id, xml) in &f.articles {
        if cites.contains(id) && !a.vus.contains(id) && article(xml, id)?.0.fin.is_some_and(|fin| fin < depuis) {
            a_garder.insert(id.clone());
        }
    }
    if !a_garder.is_empty() {
        dire(&format!("  {} article(s) cité(s) par nos données que la période écarterait : gardé(s) à leur place", a_garder.len()));
        a = Assemblage { fichiers: f, depuis, cites: &a_garder, vus: HashSet::new() };
        plan = plan_du_conteneur(&mut a, racine, ou)?;
    }
    // Les articles de la convention que le plan n'a pas atteints : a la fin de leur texte, dans l'ordre de leur numero.
    let mut restes: Vec<(&String, ArticleDeLaConvention, IdDila)> = Vec::new();
    for (id, xml) in &f.articles {
        if !a.vus.contains(id) {
            let (x, texte) = article(xml, id)?;
            if x.fin.is_none_or(|fin| fin >= depuis) || a.cites.contains(id) {
                restes.push((id, x, texte));
            }
        }
    }
    restes.sort_by(|(i, x, t), (j, y, u)| (t, &x.num, *i).cmp(&(u, &y.num, *j)));
    let mut ranges_hors = 0usize;
    let mut sans_place: Vec<String> = Vec::new();
    for (id, x, texte) in restes {
        match plan.iter_mut().flat_map(|r| r.textes.iter_mut()).find(|t| t.id == texte) {
            Some(t) => {
                t.contenu.push(ElementDuPlan::Article(x));
                ranges_hors += 1;
            }
            None => sans_place.push(format!("{} (du texte {})", id, texte)),
        }
    }
    if !sans_place.is_empty() {
        return Err(refus!(
            "{} : {} article(s) de la convention dont le texte n'est pas dans le conteneur, sans place dans le plan : {}",
            ou,
            sans_place.len(),
            sans_place.join(", ")
        ));
    }
    if ranges_hors > 0 {
        dire(&format!("  {} article(s) que le plan n'atteint pas, rangés à la fin de leur texte", ranges_hors));
    }
    // Un texte ou une rubrique qui ne porte aucun article de la periode quitte le plan.
    for r in &mut plan {
        r.textes.retain(|t| !t.contenu.is_empty());
    }
    plan.retain(|r| !r.textes.is_empty());
    Ok(TexteDeLaConvention { idcc: idcc.clone(), titre, source, fabrique_le: aujourdhui, depuis, plan })
}

/// LE FICHIER DEJA ECRIT A `chemin` PORTE-T-IL LE MEME TEXTE QUE `texte` : la meme convention, le meme titre, le meme
/// plan (ses textes, sections et articles, chacun avec ce qu'il dit). Ce qui depend du jour de la fabrication et non du
/// texte (`source`, les archives lues ; `fabrique_le` ; `depuis`, douze mois avant) ne compte pas : un fichier servi ne
/// change que si son texte change, et ces trois notes gardent le jour ou il a change pour la derniere fois. Le meme plan
/// sous un `depuis` plus ancien dit vrai : aucun article n'a fini entre les deux. Absent, ou d'une autre forme que
/// celle de cette version (`FORME_SERVIE`), il n'est pas le meme : il se reecrit.
fn deja_ecrit(chemin: &Path, texte: &TexteDeLaConvention) -> R<bool> {
    let garde = match socle::fichiers::lire_texte(chemin) {
        Ok(t) => t,
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidData) => return Ok(false),
        Err(e) => return Err(socle::echec::du_disque(chemin, &e)),
    };
    let ancien: TexteDeLaConvention = match socle::forme::lire_texte(&garde, "Le texte de la convention ne se lit pas.") {
        Ok(a) => a,
        Err(_autre_forme) => return Ok(false),
    };
    // CHAQUE CHAMP NOMME, compare ou ecarte avec sa raison : un champ neuf du texte ne compile pas sans sa decision.
    let ce_qu_il_dit = |t: &TexteDeLaConvention| {
        let TexteDeLaConvention {
            idcc,
            titre,
            plan,
            // L'archive globale et la derniere livraison lue : elles changent presque chaque jour ouvre, meme pour une
            // autre convention.
            source: _,
            // Le jour de la fabrication.
            fabrique_le: _,
            // Douze mois avant le jour : le meme plan sous un `depuis` plus ancien dit vrai.
            depuis: _,
        } = t;
        socle::ecriture::json_en_ligne(&(idcc, titre, plan))
    };
    Ok(ce_qu_il_dit(&ancien) == ce_qu_il_dit(texte))
}

/// LE TEXTE ENVOYE AVEC LE LOGICIEL d'une convention qu'il envoie (`texte_de_convention::ENVOYEES`) : le fichier servi
/// `servi`, octet pour octet, compresse dans les donnees livrees `code` (`envoye_sous`), recrit s'il ne dit pas deja ces
/// octets ; a une meme version, le texte envoye et le texte servi sont donc le meme. Rend ce que la commande dit, rien
/// pour une convention que le logiciel n'envoie pas ou un texte envoye deja le meme.
fn envoyer(code: &Path, idcc: &Idcc, servi: &Path) -> R<Option<String>> {
    use std::io::Write as _;
    if !droit::texte_de_convention::ENVOYEES.contains(idcc) {
        return Ok(None);
    }
    let octets = std::fs::read(servi).map_err(|e| socle::echec::du_disque(servi, &e))?;
    let envoye = droit::texte_de_convention::envoye_sous(code, idcc);
    match std::fs::read(&envoye) {
        Ok(c) => {
            let mut deja = Vec::new();
            if flate2::read::GzDecoder::new(c.as_slice()).read_to_end(&mut deja).is_ok() && deja == octets {
                return Ok(None);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(socle::echec::du_disque(&envoye, &e)),
    }
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(&octets).map_err(|e| socle::echec::du_disque(&envoye, &e))?;
    let compresse = gz.finish().map_err(|e| socle::echec::du_disque(&envoye, &e))?;
    socle::ecriture::ecrire_octets_sur_le_disque(&envoye, &compresse)?;
    Ok(Some(format!("{} : le texte envoyé avec le logiciel, {} octets.\n", envoye.display(), compresse.len())))
}

/// `fichier <dossier> [<IDCC>...]` : lit la base une fois, assemble le texte de chaque convention nommee (sans IDCC, de
/// chaque convention suivie : celles que sert le depot public, `conventions/`), et l'ecrit dans le chemin ou il est servi,
/// sous `<dossier>` (`texte_de_convention::servi_sous` : `<FORME_SERVIE>/<IDCC>.json`), chacun d'un coup et sur le disque
/// (`socle::ecriture::ecrire_octets_sur_le_disque`) ; rend ce que la commande dit. Une convention qui n'est pas suivie,
/// qui ne s'assemble pas ou ne s'ecrit pas n'arrete pas les autres : chacune est dite, et la commande refuse a la fin en
/// les nommant. `code` : le dossier des donnees livrees, dont chaque article cite se garde (`citations`).
pub fn fabriquer(dossier: &Path, idccs: &[Idcc], manifeste: &crate::sources::Manifeste, code: &Path, source: &dyn Source, aujourdhui: Jour) -> R<String> {
    let cites: HashSet<String> = citations(code)?.into_iter().map(|c| c.article.texte().to_string()).collect();
    let idccs: Vec<Idcc> = if idccs.is_empty() {
        let mut toutes: Vec<Idcc> = Vec::new();
        for (_, i) in &crate::releve::conventions::suivies(manifeste).0 {
            let i = Idcc::lire(i)?;
            if !toutes.contains(&i) {
                toutes.push(i);
            }
        }
        toutes
    } else {
        idccs.to_vec()
    };
    let mut rates = Vec::new();
    let mut suivies: Vec<Idcc> = Vec::new();
    let mut conteneurs: Vec<IdDila> = Vec::new();
    for idcc in idccs {
        match conteneur_de(manifeste, &idcc) {
            Ok(c) => {
                suivies.push(idcc);
                conteneurs.push(c);
            }
            Err(e) => rates.push(format!("{} : {}", idcc, e.en_lignes())),
        }
    }
    let (fichiers, lu) = lire_la_base(source, conteneurs)?;
    let mut dit = String::new();
    for (idcc, f) in suivies.iter().zip(&fichiers) {
        let texte = match assembler(idcc, f, lu.clone(), aujourdhui, &cites) {
            Ok(t) => t,
            Err(e) => {
                rates.push(format!("{} : {}", idcc, e.en_lignes()));
                continue;
            }
        };
        let chemin = dossier.join(droit::texte_de_convention::servi_sous(idcc));
        match deja_ecrit(&chemin, &texte) {
            Ok(true) => {
                dit += &format!("{} : le même texte, laissé tel qu'il est.\n", chemin.display());
                match envoyer(code, idcc, &chemin) {
                    Ok(Some(d)) => dit += &d,
                    Ok(None) => {}
                    Err(e) => rates.push(format!("{} : {}", idcc, e.en_lignes())),
                }
                continue;
            }
            Ok(false) => {}
            Err(e) => {
                rates.push(format!("{} : {}", idcc, e.en_lignes()));
                continue;
            }
        }
        let ecrit = format!("{}\n", socle::ecriture::json_en_ligne(&texte));
        if let Err(e) = socle::ecriture::ecrire_octets_sur_le_disque(&chemin, ecrit.as_bytes()) {
            rates.push(format!("{} : {}", idcc, e.en_lignes()));
            continue;
        }
        dit += &format!(
            "{} : {} articles ({} textes) en vigueur ou depuis le {}, {} octets.\n",
            chemin.display(),
            texte.plan.iter().flat_map(|r| r.textes.iter()).map(|t| articles_portes(&t.contenu)).sum::<usize>(),
            texte.plan.iter().map(|r| r.textes.len()).sum::<usize>(),
            texte.depuis.jj_mm_aaaa(),
            ecrit.len()
        );
        match envoyer(code, idcc, &chemin) {
            Ok(Some(d)) => dit += &d,
            Ok(None) => {}
            Err(e) => rates.push(format!("{} : {}", idcc, e.en_lignes())),
        }
    }
    if !rates.is_empty() {
        return Err(refus!("{}Ces conventions ne se sont pas assemblées :\n{}", dit, rates.join("\n")));
    }
    Ok(dit)
}

// ------------------------------------------------------------------ les articles que citent nos donnees

/// L'identifiant d'un article de KALI, tel qu'une donnee l'ecrit.
fn motif_kaliarti() -> &'static regex::bytes::Regex {
    static M: OnceLock<regex::bytes::Regex> = OnceLock::new();
    M.get_or_init(|| regex::bytes::Regex::new(r"KALIARTI[0-9]{12}").expect("motif"))
}

/// UN ENDROIT D'UNE DONNEE LIVREE QUI CITE UN ARTICLE DE CONVENTION : l'article, le fichier (relatif au dossier des
/// donnees), l'endroit dans le fichier (le pointeur JSON de la valeur qui le porte ; hors JSON, la ligne), et ce que dit
/// l'entree qui le porte (la rubrique, le metier, le minimum : l'objet d'une liste le plus proche), quand il y en a une.
#[derive(Debug, Clone)]
pub struct CitationDeConvention {
    pub article: droit::dila::Kaliarti,
    pub fichier: String,
    pub endroit: String,
    pub entree: Option<String>,
}

impl std::fmt::Display for CitationDeConvention {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "`{}` {}", self.fichier, self.endroit)?;
        match &self.entree {
            Some(e) => write!(f, " ({})", e),
            None => Ok(()),
        }
    }
}

/// Les fichiers sous `dossier`, dans l'ordre de leur chemin.
fn tous_les_fichiers(dossier: &Path, out: &mut Vec<std::path::PathBuf>) -> R<()> {
    let mut entrees: Vec<std::path::PathBuf> = std::fs::read_dir(dossier)
        .map_err(|e| socle::echec::du_disque(dossier, &e))?
        .map(|e| e.map(|e| e.path()).map_err(|e| socle::echec::du_disque(dossier, &e)))
        .collect::<R<_>>()?;
    entrees.sort();
    for p in entrees {
        if p.is_dir() {
            tous_les_fichiers(&p, out)?;
        } else {
            out.push(p);
        }
    }
    Ok(())
}

/// Ce que dit une entree : ses valeurs simples (`socle::forme::TexteDuJson::entree`, `clé : valeur`), sans ses notes
/// (un texte de plus de 80 caracteres, ou qui cite lui-meme un article). Rien a dire : aucune entree.
fn dire_l_entree(entree: &[(String, String)]) -> Option<String> {
    let v: Vec<String> =
        entree.iter().filter(|(_, x)| x.chars().count() <= 80 && !motif_kaliarti().is_match(x.as_bytes())).map(|(k, x)| format!("{} : {}", k, x)).collect();
    if v.is_empty() {
        None
    } else {
        Some(v.join(" · "))
    }
}

/// LES ARTICLES DE CONVENTION QUE CITENT NOS DONNEES : chaque identifiant KALIARTI qu'ecrit un fichier du dossier des
/// donnees livrees `code` (`logiciel/donnees/`), a son endroit, dans l'ordre des fichiers.
///
/// POURQUOI UNE LECTURE A PLAT, et non par les formes declarees : une donnee cite un article dans sa `source` (que
/// `droit::source::lus` lit), mais aussi dans ses notes (`note`, `quoi`, le texte d'une rubrique ou d'un champ : « annexe
/// 4, art. 2.2.1, KALIARTI000028157829 »), qu'aucune forme ne declare comme une citation, et chaque fichier a sa forme.
/// Le chemin le plus simple qui n'en rate aucun : chaque fichier du dossier, octet par octet ; un JSON se lit en arbre
/// pour dire l'endroit et l'entree, un autre fichier par ligne. Un fichier compresse (le modele `.xlsx` d'Audiens) ne
/// se lit pas ainsi : aucun de ceux du dossier ne cite d'article. Le texte envoye d'une convention (`.json.gz`,
/// `texte_de_convention::envoye_sous`) est le texte cite, pas une donnee qui le cite : il ne se lit pas.
pub fn citations(code: &Path) -> R<Vec<CitationDeConvention>> {
    let mut fichiers = Vec::new();
    tous_les_fichiers(code, &mut fichiers)?;
    let mut out = Vec::new();
    for chemin in fichiers.into_iter().filter(|c| !c.extension().is_some_and(|e| e == "gz")) {
        let octets = std::fs::read(&chemin).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
        if !motif_kaliarti().is_match(&octets) {
            continue;
        }
        let rel = chemin
            .strip_prefix(code)
            .map_err(|_| socle::echec::au_chemin("Ce fichier n'est pas sous le dossier des données.", &chemin))?
            .to_string_lossy()
            .replace('\\', "/");
        if chemin.extension().is_some_and(|e| e == "json") {
            let texte = std::str::from_utf8(&octets).map_err(|e| socle::echec::au_chemin(format!("Ce n'est pas du texte ({}).", e), &chemin))?;
            let textes = socle::forme::textes_du_json(texte, &format!("{} n'est pas du JSON.", rel))?;
            for t in textes {
                for m in motif_kaliarti().find_iter(t.texte.as_bytes()) {
                    out.push(CitationDeConvention {
                        article: droit::dila::Kaliarti::lire(&String::from_utf8_lossy(m.as_bytes()))?,
                        fichier: rel.clone(),
                        endroit: if t.pointeur.is_empty() { "/".to_string() } else { t.pointeur.clone() },
                        entree: dire_l_entree(&t.entree),
                    });
                }
            }
        } else {
            for (n, ligne) in socle::texte::lignes_du_texte(&String::from_utf8_lossy(&octets)).into_iter().enumerate() {
                for m in motif_kaliarti().find_iter(ligne.as_bytes()) {
                    out.push(CitationDeConvention {
                        article: droit::dila::Kaliarti::lire(&String::from_utf8_lossy(m.as_bytes()))?,
                        fichier: rel.clone(),
                        endroit: format!("ligne {}", n + 1),
                        entree: None,
                    });
                }
            }
        }
    }
    Ok(out)
}

/// UN ARTICLE DE CONVENTION QUE CITENT NOS DONNEES : l'article, sa convention (celle dont un texte servi le porte ; aucune
/// si aucun ne le porte), et chaque endroit d'une donnee qui le cite.
#[derive(Debug, Clone)]
pub struct ArticleCiteParNosDonnees {
    pub article: droit::dila::Kaliarti,
    pub convention: Option<Idcc>,
    pub citations: Vec<CitationDeConvention>,
}

impl ArticleCiteParNosDonnees {
    /// Les endroits qui le citent, en une ligne.
    pub fn cite_par(&self) -> String {
        self.citations.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ; ")
    }
}

/// LES TEXTES SERVIS SOUS `dossier` (`<dossier>/<FORME_SERVIE>/<IDCC>.json`, comme `conventions/`), chacun lu dans sa
/// forme stricte, dans l'ordre de leur IDCC ; aucun si le dossier de la forme n'existe pas.
pub fn textes_servis(dossier: &Path) -> R<Vec<TexteDeLaConvention>> {
    let forme = dossier.join(droit::texte_de_convention::FORME_SERVIE.to_string());
    let lus = match std::fs::read_dir(&forme) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(socle::echec::du_disque(&forme, &e)),
    };
    let mut idccs = Vec::new();
    for e in lus {
        let p = e.map_err(|e| socle::echec::du_disque(&forme, &e))?.path();
        if let Some(nom) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")) {
            idccs.push(Idcc::lire(nom)?);
        }
    }
    idccs.sort();
    let mut out = Vec::new();
    for idcc in idccs {
        if let Some(t) = droit::texte_de_convention::servi(dossier, &idcc)? {
            out.push(t);
        }
    }
    Ok(out)
}

/// LES ARTICLES QUE CITENT LES DONNEES LIVREES `code`, chacun une fois, avec sa convention : celle du premier texte servi
/// de `servis` qui le porte. Dans l'ordre de leur convention, puis de leur identifiant.
pub fn articles_cites(code: &Path, servis: &[&TexteDeLaConvention]) -> R<Vec<ArticleCiteParNosDonnees>> {
    let mut out: Vec<ArticleCiteParNosDonnees> = Vec::new();
    for c in citations(code)? {
        match out.iter_mut().find(|a| a.article == c.article) {
            Some(a) => a.citations.push(c),
            None => {
                let convention = servis.iter().find(|t| t.article(&c.article).is_some()).map(|t| t.idcc.clone());
                out.push(ArticleCiteParNosDonnees { article: c.article.clone(), convention, citations: vec![c] })
            }
        }
    }
    out.sort_by(|a, b| (&a.convention, a.article.texte()).cmp(&(&b.convention, b.article.texte())));
    Ok(out)
}

/// POURQUOI LE LIEN DE `cite` VERS LE TEXTE SERVI EST CASSE, s'il l'est : aucun texte servi ne le porte, le texte de sa
/// convention n'est pas servi, ou il ne porte pas l'article. `servi` : le texte servi de sa convention, s'il l'est.
pub fn lien_casse(cite: &ArticleCiteParNosDonnees, servi: Option<&TexteDeLaConvention>) -> Option<String> {
    let Some(idcc) = &cite.convention else {
        return Some(format!("`{}` : aucun texte servi ne le porte, sa convention ne se sait pas", cite.article));
    };
    match servi {
        None => Some(format!("`{}` (convention {}) : le texte de la convention n'est pas servi", cite.article, idcc)),
        Some(t) if !t.articles().iter().any(|a| a.id == cite.article) => {
            Some(format!("`{}` (convention {}) : absent du texte servi", cite.article, idcc))
        }
        Some(_) => None,
    }
}

/// L'article `id` de `t`, et le texte du plan qui le porte.
fn trouver<'t>(t: &'t TexteDeLaConvention, id: &droit::dila::Kaliarti) -> Option<(&'t TexteDuPlan, &'t ArticleDeLaConvention)> {
    t.plan.iter().flat_map(|r| r.textes.iter()).find_map(|x| x.articles().into_iter().find(|a| &a.id == id).map(|a| (x, a)))
}

/// CE QUI CHANGE D'UN ARTICLE CITE entre l'ancien texte servi et le neuf : sa fin, son etat, son contenu (ses blocs, sa
/// note), ce qu'il dit de lui (son numero, son titre, son debut) ; rien, s'il ne change pas.
fn ce_qui_change(ancien: &ArticleDeLaConvention, neuf: &ArticleDeLaConvention) -> Vec<String> {
    let mut v = Vec::new();
    match (ancien.fin, neuf.fin) {
        (None, Some(f)) => v.push(format!("fini le {}", f.jj_mm_aaaa())),
        (Some(a), Some(n)) if a != n => v.push(format!("sa fin passe du {} au {}", a.jj_mm_aaaa(), n.jj_mm_aaaa())),
        (Some(_), None) => v.push("il n'a plus de fin".to_string()),
        _ => {}
    }
    if ancien.etat != neuf.etat {
        let dit = |e: Option<EtatDuTexteDila>| match e {
            Some(e) => e.to_string(),
            None => "sans état".to_string(),
        };
        v.push(format!("état {} → {}", dit(ancien.etat), dit(neuf.etat)));
    }
    let contenu = |a: &ArticleDeLaConvention| socle::ecriture::json_en_ligne(&(&a.blocs, &a.nota));
    if contenu(ancien) != contenu(neuf) {
        v.push("son contenu change".to_string());
    }
    if (&ancien.num, &ancien.titre, ancien.debut) != (&neuf.num, &neuf.titre, neuf.debut) {
        v.push("son numéro, son titre ou son début change".to_string());
    }
    v
}

/// LES ARTICLES QUI REMPLACENT `a` DANS `texte`, tels que la base le dit par ses dates : ceux du meme texte, du meme
/// numero, dont la version commence le jour ou la sienne finit. Aucun sans fin ou sans numero.
fn remplacants<'t>(texte: &'t TexteDuPlan, a: &ArticleDeLaConvention) -> Vec<&'t ArticleDeLaConvention> {
    let (Some(fin), Some(num)) = (a.fin, &a.num) else {
        return Vec::new();
    };
    texte.articles().into_iter().filter(|x| x.id != a.id && x.num.as_ref() == Some(num) && x.debut == Some(fin)).collect()
}

/// CE QUE LE PASSAGE DE LA SEMAINE A A TRAITER : les liens casses (un article cite absent du texte neuf de sa
/// convention), puis les articles cites qui changent, chacun en une ligne.
pub struct ComparaisonDesArticlesCites {
    pub casses: Vec<String>,
    pub changent: Vec<String>,
}

impl ComparaisonDesArticlesCites {
    /// Les deux listes, telles que le corps de la PR les porte.
    pub fn en_markdown(&self) -> String {
        let liste = |v: &[String], rien: &str| if v.is_empty() { format!("{}\n", rien) } else { v.iter().map(|l| format!("- {}\n", l)).collect() };
        format!(
            "**Liens cassés** : un article cité par nos données (`logiciel/donnees/`) absent du texte neuf de sa convention ; le flux finit en échec.\n\n{}\n**Articles cités qui changent : à traiter avant de fusionner.**\n\n{}",
            liste(&self.casses, "Aucun : chaque article cité est dans le texte neuf de sa convention."),
            liste(&self.changent, "Aucun article cité ne change.")
        )
    }
}

/// `comparer <ancien> <neuf>` : POUR CHAQUE ARTICLE QUE CITENT LES DONNEES LIVREES `code`, le texte servi de
/// sa convention sous `ancien` (celui de `main`, avant le passage) et sous `neuf` (celui qui vient de se refaire).
/// Un lien casse : cite, absent du neuf. Un article cite qui change : dans l'ancien et le neuf, et il a fini, change
/// d'etat ou de contenu ; avec la donnee qui le cite et, si la base le dit, l'article qui le remplace. Une donnee d'une
/// annee passee cite legitimement un article fini : un changement se traite avant de fusionner, il ne fait pas echouer
/// le flux.
pub fn comparer(code: &Path, ancien: &Path, neuf: &Path) -> R<ComparaisonDesArticlesCites> {
    let mut c = ComparaisonDesArticlesCites { casses: Vec::new(), changent: Vec::new() };
    let anciens = textes_servis(ancien)?;
    let neufs = textes_servis(neuf)?;
    // La convention d'un article : celle du texte neuf qui le porte, sinon de l'ancien (un lien que le passage casse).
    let servis: Vec<&TexteDeLaConvention> = neufs.iter().chain(anciens.iter()).collect();
    for cite in articles_cites(code, &servis)? {
        let Some(idcc) = &cite.convention else {
            if let Some(pourquoi) = lien_casse(&cite, None) {
                c.casses.push(format!("{} ; cité par {}", pourquoi, cite.cite_par()));
            }
            continue;
        };
        let vieux = anciens.iter().find(|t| &t.idcc == idcc);
        let frais = neufs.iter().find(|t| &t.idcc == idcc);
        if let Some(pourquoi) = lien_casse(&cite, frais) {
            c.casses.push(format!("{} ; cité par {}", pourquoi, cite.cite_par()));
            continue;
        }
        // Un article absent de l'ancien texte (une convention neuve, un lien que le passage repare) n'a rien qui change.
        let (Some(vieux), Some(frais)) = (vieux, frais) else {
            continue;
        };
        let (Some((_, a)), Some((texte, n))) = (trouver(vieux, &cite.article), trouver(frais, &cite.article)) else {
            continue;
        };
        let change = ce_qui_change(a, n);
        if change.is_empty() {
            continue;
        }
        let remplace: Vec<String> = remplacants(texte, n).iter().map(|r| format!("`{}`", r.id)).collect();
        let par = if remplace.is_empty() { String::new() } else { format!(" ; remplacé par {}", remplace.join(", ")) };
        let nom = match &n.num {
            Some(x) => format!(", article {}", x),
            None => String::new(),
        };
        c.changent.push(format!("`{}` (convention {}{}) : {}{} ; cité par {}", cite.article, idcc, nom, change.join(", "), par, cite.cite_par()));
    }
    Ok(c)
}
