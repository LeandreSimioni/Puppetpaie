//! `releve-codes verifier` : UN ARTICLE DE LOI QUI CHANGE FAIT SONNER CHAQUE CALCUL QUI S'EN SERT (Léandre, 26/12/2026 :
//! « Une sources doit être liée a tous ces calculs si elle change tous ces calculs doivent "sonner" pour être mise a
//! jour »). Les livraisons LEGI parues depuis le releve depose s'appliquent en memoire ; tout article releve dont la
//! version qui vaut n'est plus la meme, dont le texte se corrige, qui n'en a plus, ou dont une version a venir est parue,
//! finit la commande en echec, avec chaque endroit du depot qui le cite. Rien ne s'ecrit : `moissonner` depose le texte
//! neuf et eteint la sonnerie ; une citation qui ne s'y lit plus rougit alors son test (`moteur/tests/fichiers/sources.rs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{passer, re_fin, re_texte, groupe, jour_du_xml, voulu, ArticleLegi, EntrepotLegi, TrouAvantLesServies, BASE, ENTREPOT, TEXTES};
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

/// Ce que le depot a d'ecrit et qui peut citer un article : les donnees livrees, le code, les pages du site.
const CE_QUI_CITE: [&str; 3] = ["logiciel/donnees", "atelier/sources", "atelier/site"];

/// Les fichiers ou un article se cite, sous la racine `depot`, avec leur texte ; la liste de ce que le releve suit
/// (`releve/codes`) ne s'en sert pas.
fn textes_du_depot(depot: &Path) -> R<Vec<(String, String)>> {
    fn sous(dossier: &Path, out: &mut Vec<PathBuf>) -> R<()> {
        for e in std::fs::read_dir(dossier).map_err(|e| socle::echec::du_disque(dossier, &e))? {
            let p = e.map_err(|e| socle::echec::du_disque(dossier, &e))?.path();
            match p.is_dir() {
                true if p.file_name().is_some_and(|n| n == "target" || n == "bin" || n == "tests" || n == "codes") => {}
                true => sous(&p, out)?,
                false if p.extension().is_some_and(|e| ["json", "rs", "js", "html"].iter().any(|x| e == *x)) => out.push(p),
                false => {}
            }
        }
        Ok(())
    }
    let mut chemins = Vec::new();
    for d in CE_QUI_CITE {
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

/// CHAQUE ENDROIT QUI CITE L'ARTICLE `num` du texte que depose `dossier` : d'une donnee, la valeur que sa source fonde ;
/// d'un autre fichier, son nom. Un numero sans lettre (« 81 ») ne se cherche qu'a cote du nom de son texte.
fn cite_par(num: &str, dossier: &str, textes: &[(String, String)]) -> R<Vec<String>> {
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
    let mut out: Vec<String> = Vec::new();
    for (nom, texte) in textes.iter().filter(|(_, t)| nomme(t) && (lettre || du_texte(t))) {
        if !nom.ends_with(".json") {
            out.push(format!("`{}`", nom));
            continue;
        }
        let lues = valeurs(texte, nom)?;
        // Ce que dit l'objet qui porte la valeur, et celui qui porte cet objet (l'`article` d'un `legifrance`).
        let a_cote = |p: &str| {
            p.rmatch_indices('/').take(2).any(|(i, _)| lues.range(format!("{}/", &p[..i])..).take_while(|(k, _)| k.starts_with(&format!("{}/", &p[..i]))).any(|(k, t)| !k[i + 1..].contains('/') && du_texte(t)))
        };
        for (p, t) in &lues {
            if nomme(t) && (lettre || a_cote(p)) {
                let valeur = p.split("/source").next().filter(|v| !v.is_empty());
                let dit = match valeur {
                    Some(v) => format!("`{}` {}", nom, v),
                    None => format!("`{}` (en tête)", nom),
                };
                if !out.contains(&dit) {
                    out.push(dit);
                }
            }
        }
    }
    Ok(out)
}

/// LA VERIFICATION, depuis le dossier des sources `racine` : `Err` nomme chaque article qui sonne, et ce qui le cite ; ou dit
/// pourquoi elle n'a pas pu se faire.
pub fn verifier(racine: &Path, source: &dyn Source, aujourdhui: &Jour) -> R<String> {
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
    // Les seuls articles releves, tels que le releve depose les tient, puis tels que les livraisons neuves les laissent.
    let avant: Vec<(String, ArticleLegi)> = releve.articles.0.into_iter().filter(|(_, a)| voulu(&a.cle[0], &a.cle[1])).collect();
    // Un article suivi que le releve n'a pas ne sonnerait jamais.
    let absents: Vec<String> = TEXTES
        .iter()
        .flat_map(|t| t.domaines.iter().flat_map(|d| d.numeros.iter()).map(move |n| (t, *n)))
        .filter(|(t, n)| !avant.iter().any(|(_, a)| a.cle[0] == t.cle && a.cle[1] == *n))
        .map(|(t, n)| format!("{} {}", t.cle, n))
        .collect();
    if !absents.is_empty() {
        return Err(refus!("Le relevé déposé n'a pas ces articles, que le logiciel cite : {}. `releve-codes moissonner --reconstruire`.", absents.join(", ")));
    }
    let mut apres = EnOrdre(avant.clone());
    let (mut journal, mut panne): (Vec<String>, Option<Echec>) = (Vec::new(), None);
    let urls: Vec<String> = neuves.iter().map(|n| format!("{}LEGI_{}.tar.gz", BASE, n)).collect();
    dila::en_ordre(source, &urls, 8, |i, octets| {
        let lu = octets.and_then(|o| passer(&mut dila::archive(&o), &mut apres, &mut journal, None, Some(&neuves[i]), false, None));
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
    let fait = format!("{} articles de loi vérifiés, {} livraison(s) depuis le relevé", avant.len(), neuves.len());
    if changes.is_empty() {
        return Ok(format!("{} : aucun n'a changé.", fait));
    }
    let depot = racine.join("../../..");
    let textes = textes_du_depot(&depot)?;
    let mut dit = Vec::new();
    for (a, s) in &changes {
        let t = TEXTES.iter().find(|t| t.cle == a.cle[0]).ok_or_else(|| refus!("texte inconnu : {}", a.cle[0]))?;
        let ou = cite_par(&a.cle[1], t.dossier, &textes)?;
        let ou = if ou.is_empty() { "rien ne le cite par son numéro : voir le LISEZ-MOI de son dossier".to_string() } else { ou.join(" ; ") };
        dit.push(format!("- {}, {} : {}. À revoir : {}", t.nom, a.cle[1], s, ou));
    }
    Err(refus!("{} ; {} à revoir :\n{}\n\nLe relevé neuf : `releve-codes moissonner atelier/reference/sources`.", fait, changes.len(), dit.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(t: &str) -> Jour {
        socle::forme::lire_texte(&format!("\"{}\"", t), "le jour").unwrap()
    }

    /// Un article qui change, se corrige, s'abroge ou va changer sonne ; une version mort-nee, ou deja relevee, non.
    #[test]
    fn un_article_qui_change_sonne() {
        // Une version : son identifiant, son debut, sa fin et son texte.
        let version = |(id, debut, fin, texte): (u8, &str, &str, &str)| format!(r#""id": "LEGIARTI00000000000{}", "debut": "{}", "xml": "<DATE_FIN>{}</DATE_FIN><BLOC_TEXTUEL><CONTENU>{}</CONTENU></BLOC_TEXTUEL>""#, id, debut, fin, texte);
        let article = |v: &[(u8, &str, &str, &str)]| -> ArticleLegi {
            let autres: Vec<String> = v[1..].iter().map(|x| format!(r#"{{{}, "fin": "{}"}}"#, version(*x), x.2)).collect();
            socle::forme::lire_texte(&format!(r#"{{"cle": ["travail", "L1"], {}, "en_vigueur": true, "versions": [{}]}}"#, version(v[0]), autres.join(", ")), "l'article").unwrap()
        };
        const TOUJOURS: &str = "2999-01-01";
        let (tenue, releve_le, ce_jour) = ((1, "2025-02-22", TOUJOURS, "un"), jour("2026-12-20"), jour("2026-12-26"));
        let dit = |avant: &[(u8, &str, &str, &str)], apres: &[(u8, &str, &str, &str)], le: &Jour| sort(&article(avant), &releve_le, Some(&article(apres)), le).unwrap();
        let (a_venir, mort_nee) = ((2, "2027-01-01", TOUJOURS, "deux"), (3, "2026-01-01", "2025-12-31", "trois"));
        assert_eq!(dit(&[tenue], &[tenue], &ce_jour), None);
        assert_eq!(dit(&[tenue], &[tenue, mort_nee], &ce_jour), None);
        assert_eq!(dit(&[tenue], &[(2, "2026-12-23", TOUJOURS, "deux"), tenue], &ce_jour), Some(SortDUnArticle::Change(Some(jour("2026-12-23")))));
        assert_eq!(dit(&[tenue], &[(1, "2025-02-22", TOUJOURS, "un, corrigé")], &ce_jour), Some(SortDUnArticle::Corrige));
        assert_eq!(dit(&[tenue], &[(1, "2025-02-22", "2026-12-23", "un")], &ce_jour), Some(SortDUnArticle::Cesse(Some(jour("2026-12-23")))));
        assert_eq!(dit(&[tenue], &[tenue, a_venir], &ce_jour), Some(SortDUnArticle::Changera(jour("2027-01-01"))));
        assert_eq!(dit(&[tenue, a_venir], &[tenue, a_venir], &ce_jour), None);
        assert_eq!(dit(&[tenue, a_venir], &[tenue, a_venir], &jour("2027-01-03")), Some(SortDUnArticle::Change(Some(jour("2027-01-01")))));
        assert_eq!(sort(&article(&[tenue]), &releve_le, None, &ce_jour).unwrap(), Some(SortDUnArticle::Retire));
        // Une livraison qui abroge redit la version tenue, avec sa fin : l'entrepot la garde.
        let mut tenus = EnOrdre(vec![("k".to_string(), article(&[tenue]))]);
        let abrogee = article(&[(1, "2025-02-22", "2026-12-23", "un")]);
        super::super::garder_la_version(&mut tenus, "k", super::super::VersionLegi { debut: abrogee.debut, fin: Some(jour("2026-12-23")), id: abrogee.id, xml: abrogee.xml }, true);
        assert_eq!(sort(&article(&[tenue]), &releve_le, tenus.valeur("k"), &ce_jour).unwrap(), Some(SortDUnArticle::Cesse(Some(jour("2026-12-23")))));
    }

    /// Un article nomme chaque valeur, chaque calcul et chaque page qui le cite, et pas son voisin.
    #[test]
    fn un_article_nomme_ce_qui_le_cite() {
        let textes = textes_du_depot(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")).unwrap();
        let (secu, impots) = (droit::dila::CodeDeLoi::SecuriteSociale.dossier(), droit::dila::CodeDeLoi::Impots.dossier());
        for (num, dossier, attendus) in [
            ("R323-4", secu, ["permanents-base.json` /indemnites_journalieres/principe", "maternite-intermittents.json` /gain", "droit/src/maladie.rs"]),
            ("80 duodecies", impots, ["permanents-base.json` /regime_des_indemnites_de_rupture", "calcul/src/net.rs", "engagement/src/solde.rs"]),
            ("81 quater", impots, ["permanents-base.json` /heures_en_plus/exoneration_impot", "calcul/src/heures_en_plus.rs", "/heures_en_plus"]),
        ] {
            let ou = cite_par(num, dossier, &textes).unwrap().join(" ; ");
            for x in attendus {
                assert!(ou.contains(x), "{} : {} : {}", num, x, ou);
            }
        }
        let voisin = format!("R323-4{}", 1);
        assert_eq!(cite_par(&voisin, secu, &textes).unwrap(), Vec::<String>::new());
        let ligne = |t: &str| vec![("a.rs".to_string(), format!("// CGI, {}", t))];
        assert_eq!(cite_par("81", impots, &ligne("81 quater")).unwrap(), Vec::<String>::new());
        assert_eq!(cite_par("204 H", impots, &ligne("204 H, III, 1")).unwrap(), ["`a.rs`"]);
    }
}
