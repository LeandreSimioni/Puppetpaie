//! `releve-codes verifier` : UN ARTICLE DE LOI QUI CHANGE FAIT SONNER CHAQUE CALCUL QUI S'EN SERT (Léandre, 26/12/2026 :
//! « Une sources doit être liée a tous ces calculs si elle change tous ces calculs doivent "sonner" pour être mise a
//! jour »). Les livraisons LEGI parues depuis le releve depose s'appliquent en memoire ; tout article releve dont la
//! version qui vaut n'est plus la meme, dont le texte se corrige, qui n'en a plus, ou dont une version a venir est parue,
//! finit la commande en echec, avec chaque endroit du depot qui le cite. Rien ne s'ecrit : `moissonner` depose le texte
//! neuf et eteint la sonnerie ; une citation qui ne s'y lit plus empeche alors la fabrication du programme
//! (`moteur/fabrication/sources.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::{passer, re_fin, re_texte, groupe, jour_du_xml, ArticleLegi, ArticlesSuivis, EntrepotLegi, TrouAvantLesServies, BASE, ENTREPOT};
use crate::releve::entrepot_dila::{self as dila, Entrepot, Source};
use crate::EnOrdre;
use droit::dila::IdDila;
use regex::Regex;
use socle::date::Jour;
use socle::echec::{Echec, R};
use socle::refus;

/// CE QUI ARRIVE A UN ARTICLE RELEVE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortDUnArticle {
    /// Une autre version vaut (le jour ou elle commence, quand elle le dit).
    Change(Option<Jour>),
    /// Une autre version est parue, qui vaudra ce jour-la.
    Changera(Jour),
    /// La meme version, dont le texte n'est plus le meme.
    Corrige,
    /// Aucune version ne vaut plus (le jour ou la derniere a cesse).
    Cesse(Option<Jour>),
    /// La livraison l'a retire de la base.
    Retire,
    /// Le texte, suivi en entier, l'a en plus.
    Nouveau,
    /// Le releve n'en tient que des versions passees.
    Inconnu,
}

impl std::fmt::Display for SortDUnArticle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SortDUnArticle::Change(Some(j)) => write!(f, "changé depuis le {}", j.jj_mm_aaaa()),
            SortDUnArticle::Change(None) => f.write_str("changé"),
            SortDUnArticle::Changera(j) => write!(f, "changera le {}", j.jj_mm_aaaa()),
            SortDUnArticle::Corrige => f.write_str("texte corrigé"),
            SortDUnArticle::Cesse(Some(j)) => write!(f, "abrogé depuis le {}", j.jj_mm_aaaa()),
            SortDUnArticle::Cesse(None) => f.write_str("abrogé"),
            SortDUnArticle::Retire => f.write_str("retiré"),
            SortDUnArticle::Nouveau => f.write_str("article nouveau"),
            SortDUnArticle::Inconnu => f.write_str("sa version en vigueur n'est pas dans le relevé (`moissonner --reconstruire`)"),
        }
    }
}

/// UNE VERSION DATEE D'UN ARTICLE : du jour ou elle commence a celui, exclu, ou elle cesse.
pub(super) struct Datee<'a> {
    pub(super) id: &'a IdDila,
    pub(super) debut: Option<Jour>,
    fin: Option<Jour>,
    pub(super) xml: &'a str,
}

/// Les versions de `a`, sauf les mort-nees (elles cessent avant de commencer).
pub(super) fn versions(a: &ArticleLegi) -> R<Vec<Datee<'_>>> {
    let sienne = Datee { id: &a.id, debut: a.debut, fin: jour_du_xml(&a.xml, re_fin(), "DATE_FIN", &a.cle.join(" "))?, xml: &a.xml };
    let autres = a.versions.iter().flatten().map(|v| Datee { id: &v.id, debut: v.debut, fin: v.fin, xml: &v.xml });
    Ok(std::iter::once(sienne).chain(autres).filter(|v| v.fin.is_none_or(|f| v.debut.is_none_or(|d| d < f))).collect())
}

/// Celle qui vaut le `jour` : la derniere commencee qui n'a pas cesse.
pub(super) fn qui_vaut<'v, 'a>(versions: &'v [Datee<'a>], jour: &Jour) -> Option<&'v Datee<'a>> {
    versions.iter().filter(|v| v.debut.is_none_or(|d| d <= *jour) && v.fin.is_none_or(|f| f > *jour)).max_by_key(|v| v.debut)
}

/// Le texte d'une version, tel qu'il se compare : sans ses blancs.
fn texte(v: &Datee) -> Option<String> {
    groupe(re_texte(), v.xml).map(|t| t.split_whitespace().collect())
}

/// Le sort de l'article `avant`, tel que le releve depose le tenait le jour `releve_le` et tel que les livraisons d'apres le
/// laissent aujourd'hui (`apres`).
fn sort(avant: &ArticleLegi, releve_le: &Jour, apres: Option<&ArticleLegi>, aujourdhui: &Jour) -> R<Option<SortDUnArticle>> {
    let Some(apres) = apres else { return Ok(Some(SortDUnArticle::Retire)) };
    let (avant, apres) = (versions(avant)?, versions(apres)?);
    let tenue = qui_vaut(&avant, releve_le);
    let Some(neuve) = qui_vaut(&apres, aujourdhui) else {
        // Abroge des le releve : il ne fonde plus que les annees d'avant. Modifie : une version le suit, que le releve n'a pas.
        if tenue.is_none() {
            let derniere = apres.iter().max_by_key(|v| v.fin);
            return Ok(derniere.filter(|v| v.xml.contains("<ETAT>MODIFIE</ETAT>")).map(|_| SortDUnArticle::Inconnu));
        }
        return Ok(Some(SortDUnArticle::Cesse(apres.iter().filter_map(|v| v.fin).filter(|f| f <= aujourdhui).max())));
    };
    let Some(tenue) = tenue else { return Ok(Some(SortDUnArticle::Change(neuve.debut))) };
    if neuve.id != tenue.id {
        return Ok(Some(SortDUnArticle::Change(neuve.debut)));
    }
    if texte(neuve) != texte(tenue) {
        return Ok(Some(SortDUnArticle::Corrige));
    }
    Ok(apres.iter().filter(|v| !avant.iter().any(|x| x.id == v.id)).filter_map(|v| v.debut).filter(|d| d > aujourdhui).min().map(SortDUnArticle::Changera))
}

/// Ce qui peut nommer un article hors d'une source : la note d'une donnee, un commentaire du code, une page du site. Ce qui
/// le cite, `ArticlesSuivis` le sait.
const CE_QUI_NOMME: [&str; 3] = ["logiciel/donnees", "atelier/sources", "atelier/site"];

/// Les fichiers ou un article se nomme, sous la racine `depot`, avec leur texte ; le dossier `codes`, qui
/// les releve, ne se lit pas.
fn textes_du_depot(depot: &Path) -> R<Vec<(String, String)>> {
    fn sous(dossier: &Path, out: &mut Vec<PathBuf>) -> R<()> {
        for e in std::fs::read_dir(dossier).map_err(|e| socle::echec::du_disque(dossier, &e))? {
            let p = e.map_err(|e| socle::echec::du_disque(dossier, &e))?.path();
            match p.is_dir() {
                true if p.file_name().is_some_and(|n| n == "target" || n == "tests" || n == "codes") => {}
                true => sous(&p, out)?,
                false if p.extension().is_some_and(|e| ["json", "rs", "js", "html"].iter().any(|x| e == *x)) => out.push(p),
                false => {}
            }
        }
        Ok(())
    }
    let mut chemins = Vec::new();
    for d in CE_QUI_NOMME {
        sous(&depot.join(d), &mut chemins)?;
    }
    chemins.sort();
    chemins
        .into_iter()
        .map(|p| {
            let nom = p.strip_prefix(depot).map_err(|_| socle::echec::au_chemin("Ce fichier n'est pas dans le dépôt.", &p))?.to_string_lossy().replace('\\', "/");
            Ok((nom, std::fs::read_to_string(&p).map_err(|e| socle::echec::du_disque(&p, &e))?))
        })
        .collect()
}

/// LES VALEURS TEXTE D'UN JSON, chacune sous son pointeur : la source d'une citation se lit a cote d'elle.
pub fn valeurs(texte: &str, nom: &str) -> R<BTreeMap<String, String>> {
    // Une cle se balaie avant sa valeur, sous le meme pointeur : la valeur reste.
    Ok(socle::forme::textes_du_json(texte, &format!("{} n'est pas du JSON.", nom))?.into_iter().map(|t| (t.pointeur, t.texte)).collect())
}

/// CE QUI SUIT UN NUMERO SANS LETTRE EN FAIT UN AUTRE ARTICLE : « 81 quater », « 204 A », « 182 A bis » ; pas un paragraphe
/// (« 231, 1 », « 204 H, III »).
const AUTRE_ARTICLE: &str = r"^[ _\x{a0}](?:bis|ter|qua|qui|sex|sep|oct|non|dec|und|duo|[A-HJ-UW-Z](?:[^A-Za-z]|$))";

/// CHAQUE ENDROIT QUI NOMME L'ARTICLE `num` du texte que depose `dossier`, hors de ceux qui le citent (`cites`) : d'une donnee,
/// la valeur ; d'un autre fichier, son nom. Un numero sans lettre (« 81 ») ne se cherche qu'a cote du nom de son texte.
fn nomme_par(num: &str, dossier: &str, textes: &[(String, String)], cites: &BTreeSet<String>) -> R<BTreeSet<String>> {
    let regle = |m: &str| Regex::new(m).map_err(|e| refus!("{} : {}", num, e));
    let lettre = num.starts_with(|c: char| c.is_ascii_alphabetic());
    let (tete, reste) = num.split_at(usize::from(lettre));
    let espace = if lettre { r"\.?(?:\s|\x{a0}|&nbsp;)?" } else { "" };
    let motif = regle(&format!(r"(?:^|[^0-9A-Za-z.,-]){}{}{}", tete, espace, regex::escape(reste).replace(' ', r"[ _\x{a0}]")))?;
    let (plus_long, autre) = (regle(r"^-?[0-9]")?, regle(AUTRE_ARTICLE)?);
    let impots = regle(r"\bCGI\b")?;
    let du_texte = |t: &str| t.contains(dossier) || (dossier == droit::dila::CodeDeLoi::Impots.dossier() && impots.is_match(t));
    // Un texte sans ces caracteres ne le nomme pas : la recherche ne lit de pres que les autres.
    let debut = reste.split(' ').next().ok_or_else(|| refus!("L'article n'a pas de numéro."))?;
    let nomme = |t: &str| t.contains(debut) && motif.find_iter(t).any(|m| !plus_long.is_match(&t[m.end()..]) && (lettre || !autre.is_match(&t[m.end()..])));
    let mut out = BTreeSet::new();
    for (nom, t) in textes.iter().filter(|(_, t)| nomme(t) && (lettre || du_texte(t))) {
        if !nom.ends_with(".json") {
            out.insert(format!("`{}`", nom));
            continue;
        }
        let lieux = valeurs(t, nom)?.into_iter().filter(|(_, v)| nomme(v) && (lettre || du_texte(v))).map(|(p, _)| format!("`{}` {}", nom, p));
        out.extend(lieux.filter(|l| !cites.iter().any(|c| l.strip_prefix(c.as_str()).is_some_and(|r| r.starts_with('/')))));
    }
    Ok(out)
}

/// LA VERIFICATION, depuis le dossier des sources `racine` : `Err` nomme chaque article qui sonne, et ce qui le cite ; ou dit
/// pourquoi elle n'a pas pu se faire.
pub fn verifier(racine: &Path, suivis: &ArticlesSuivis, source: &dyn Source, aujourdhui: &Jour) -> R<String> {
    let releve: EntrepotLegi = Entrepot::charger(&racine.join(ENTREPOT))?;
    let servies = super::livraisons(source)?;
    let lues = releve.lues();
    if let Some(t) = TrouAvantLesServies::entre(releve.etat.servies.as_deref(), &lues, &servies) {
        return Err(refus!("Des livraisons LEGI ont disparu du serveur sans être lues ({}) : `releve-codes moissonner --reconstruire`.", t.dites()));
    }
    // Le serveur change d'archive globale et n'en sert que les livraisons d'apres : entre la derniere lue et la plus
    // ancienne servie, rien ne dit ce qui est paru.
    let derniere = lues.iter().max().ok_or_else(|| refus!("Le relevé déposé n'a lu aucune livraison LEGI : `releve-codes moissonner`."))?.clone();
    if servies.iter().min().is_none_or(|l| *l > derniere) {
        return Err(refus!("Le serveur ne sert plus la livraison LEGI {} ni celles d'avant : `releve-codes moissonner --reconstruire`.", derniere));
    }
    let releve_le = derniere.jour();
    let neuves: Vec<_> = servies.into_iter().filter(|l| !lues.contains(l)).collect();
    // Les seuls articles suivis, tels que le releve depose les tient, puis tels que les livraisons neuves les laissent.
    let avant: Vec<(String, ArticleLegi)> = releve.articles.0.into_iter().filter(|(_, a)| suivis.contient(&a.cle[0], &a.cle[1])).collect();
    // Un article suivi que le releve n'a pas, un texte suivi en entier dont il n'a aucun article, ne sonneraient jamais : ils
    // se disent, et les autres se verifient.
    let absents: Vec<(&str, &str)> = suivis.chacun().filter(|(t, n)| !avant.iter().any(|(_, a)| a.cle[0] == *t && a.cle[1] == **n)).map(|(t, n)| (t, n.as_str())).collect();
    let vides: Vec<&str> = suivis.entiers().into_iter().filter(|t| !avant.iter().any(|(_, a)| a.cle[0] == *t)).collect();
    let mut apres = EnOrdre(avant.clone());
    let (mut journal, mut panne): (Vec<String>, Option<Echec>) = (Vec::new(), None);
    let urls: Vec<String> = neuves.iter().map(|n| format!("{}LEGI_{}.tar.gz", BASE, n)).collect();
    dila::en_ordre(source, &urls, 8, |i, octets| {
        let lu = octets.and_then(|o| passer(&mut dila::archive(&o), &mut apres, &mut journal, None, Some(&neuves[i]), false, None, suivis));
        panne = lu.err().map(|e| e.reformuler(|p| format!("livraison {} : {}", neuves[i], p)));
        panne.is_none()
    });
    if let Some(e) = panne {
        return Err(e);
    }
    let mut changes: Vec<(&ArticleLegi, SortDUnArticle)> = Vec::new();
    for (k, a) in &avant {
        if let Some(s) = sort(a, &releve_le, apres.valeur(k), aujourdhui)? {
            changes.push((a, s));
        }
    }
    // Un texte suivi en entier se suit aussi dans l'article qui s'y ajoute.
    let entiers = suivis.entiers();
    changes.extend(apres.0.iter().filter(|(k, a)| entiers.contains(a.cle[0].as_str()) && !avant.iter().any(|(x, _)| x == k)).map(|(_, a)| (a, SortDUnArticle::Nouveau)));
    let fait = format!("{} articles de loi vérifiés, {} livraison(s) depuis le relevé", avant.len(), neuves.len());
    if changes.is_empty() && absents.is_empty() && vides.is_empty() {
        return Ok(format!("{} : aucun n'a changé.", fait));
    }
    let depot = racine.join("../../..");
    let textes = textes_du_depot(&depot)?;
    let texte_de = |cle: &str| super::texte_de(cle).ok_or_else(|| refus!("texte inconnu : {}", cle));
    // Ce qui arrive a un article, et chaque endroit qui le cite ou le nomme.
    let ligne = |cle: &str, num: &str, quoi: &str| -> R<String> {
        let t = texte_de(cle)?;
        let cites = suivis.cite_par(t.cle, num);
        let ou: Vec<String> = cites.iter().cloned().chain(nomme_par(num, t.dossier, &textes, &cites)?).collect();
        let ou = if ou.is_empty() { "rien ne le cite par son numéro : voir le LISEZ-MOI de son dossier".to_string() } else { ou.join(" ; ") };
        Ok(format!("- {}, {} : {}. À revoir : {}", t.nom, num, quoi, ou))
    };
    let mut dit = Vec::new();
    for cle in vides {
        dit.push(format!("- {} : le relevé déposé n'en a aucun article.", texte_de(cle)?.nom));
    }
    for (cle, num) in absents {
        dit.push(ligne(cle, num, "le relevé déposé ne l'a pas")?);
    }
    for (a, s) in &changes {
        dit.push(ligne(&a.cle[0], &a.cle[1], &s.to_string())?);
    }
    Err(refus!("{} ; {} à revoir :\n{}\n\nLe relevé neuf : `releve-codes moissonner atelier/reference/sources`.", fait, dit.len(), dit.join("\n")))
}
