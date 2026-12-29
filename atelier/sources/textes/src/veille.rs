//! LA VEILLE DES TEXTES CITES (Léandre, 26/12/2026 : « Une sources doit être liée a tous ces calculs si elle change tous
//! ces calculs doivent "sonner" pour être mise a jour » ; 27/12/2026 : « on part sur du mécanique pour tout »). CITER UN TEXTE
//! SUFFIT A LE SUIVRE, par ce que dit sa citation (`veilles`) : un article de loi, par le releve LEGI ; un article d'une
//! convention, dans son texte servi ; une page, en la relisant. `sources.json` ne dit que le reste : les fichiers dont
//! l'empreinte se compare (`sources`), et ce que seule une personne sait (`relectures`). Aucun ne se cite sans etre suivi
//! (`sans_suivi`, tenu par un test). `releve-codes verifier`, chaque dimanche (`.github/workflows/textes.yml`), finit en echec et nomme chaque
//! valeur a revoir : une phrase que le texte en ligne ne porte plus, une page qui ne repond plus, un jour de relecture passe.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use droit::dila::{EtatDuTexteDila, Kaliarti, Legiarti};
use droit::texte_de_convention::TexteDeLaConvention;
use serde::Deserialize;
use socle::adresse::Url;
use socle::date::Jour;
use socle::echec::R;
use socle::fichiers::Empreinte;
use socle::refus;

use crate::releve::codes::{ArticleDeLoi, ArticlesSuivis};
use crate::sources::{Manifeste, Verification};
use crate::EnOrdre;

/// CE QU'UNE PERSONNE SAIT D'UN TEXTE, et que sa citation ne dit pas.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Relecture {
    /// Sa page se relit d'office, et une personne la relit avant ce jour : une edition datee, qu'une autre remplace a une
    /// autre adresse.
    Relu { avant: Jour },
    /// Relu par une personne, avant ce jour : la page refuse les robots, ou une edition neuve le remplace.
    ARelire { avant: Jour, ou: String },
    /// Une version datee, qui ne changera plus : pourquoi.
    Fige(String),
}

/// UNE PHRASE CITEE : ou elle fonde une valeur (le fichier et l'endroit), et la phrase.
#[derive(Debug, Clone)]
pub struct Citee {
    pub ou: String,
    /// `None` : le texte est nomme, aucune phrase n'en est recopiee.
    pub phrase: Option<String>,
    pub article: Option<String>,
    /// Le code de loi, quand la source le dit (`legifrance`, ou l'entrepot LEGI).
    pub code: Option<String>,
    /// La page ou la source dit que la phrase se lit.
    pub lien: Option<Url>,
}

/// CE QUI FONDE LES PAGES DU SITE ecrites a la main (`atelier/site/textes.json`) : par page, puis par bloc.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextesDesPages {
    #[serde(rename = "quoi")]
    _quoi: String,
    pages: EnOrdre<EnOrdre<TextesDUnBloc>>,
}

/// CE QUI FONDE UN BLOC D'UNE PAGE (une question, une etape, une limite) : les donnees du moteur dont il dit la regle
/// (`fichier.json/endroit`, ou `fichier.json#identifiant`), et les textes qu'elles ne citent pas. Ni l'un ni l'autre : il ne
/// dit que ce que fait le logiciel.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextesDUnBloc {
    #[serde(default)]
    voir: Vec<String>,
    #[serde(default)]
    source: Vec<droit::source::Source>,
}

const SITE: &str = "atelier/site";

fn lire(p: PathBuf) -> R<String> {
    std::fs::read_to_string(&p).map_err(|e| socle::echec::du_disque(&p, &e))
}

fn textes_des_pages(depot: &Path) -> R<TextesDesPages> {
    socle::forme::lire_texte(&lire(depot.join(SITE).join("textes.json"))?, "Les textes des pages du site ne se lisent pas.")
}

/// Le fichier de donnees et le pointeur que nomme `voir`.
fn endroit(voir: &str) -> R<(String, String)> {
    let (fichier, p) = voir.split_once('/').ok_or_else(|| refus!("« {} » n'est pas l'endroit d'une donnée.", voir))?;
    Ok((fichier.to_string(), format!("/{}", p)))
}

/// Chaque texte que cite une donnee dont un bloc d'une page dit la regle se cite aussi par ce bloc.
fn citer_par_les_pages(depot: &Path, cites: &mut BTreeMap<String, Vec<Citee>>) -> R<()> {
    for (page, blocs) in &textes_des_pages(depot)?.pages.0 {
        for (bloc, t) in &blocs.0 {
            for v in &t.voir {
                let (fichier, pointeur) = endroit(v)?;
                let celle = format!("`logiciel/donnees/{}` {}", fichier, pointeur);
                let dessous = format!("{}/", celle);
                for citees in cites.values_mut() {
                    let siennes: Vec<Citee> = citees.iter().filter(|c| c.ou == celle || c.ou.starts_with(&dessous)).map(|c| Citee { ou: format!("`{}/{}/index.html` #{}", SITE, page, bloc), ..c.clone() }).collect();
                    citees.extend(siennes);
                }
            }
        }
    }
    Ok(())
}

/// Les sources que porte une donnee, dans leur ordre.
fn sources_de(v: &socle::forme::ValeurIllisible, out: &mut Vec<droit::source::Source>) {
    if let Some(s) = v.lue::<droit::source::Source>() {
        out.push(s);
        return;
    }
    v.cases().into_iter().flatten().map(|(_, x)| x).chain(v.liste().into_iter().flatten()).for_each(|x| sources_de(&x, out));
}

/// UNE PAGE DU SITE ecrite a la main : telle qu'elle est, et telle que la font ses textes.
pub struct PageDuSite {
    pub chemin: PathBuf,
    pub ecrite: String,
    pub attendue: String,
}

/// CHAQUE PAGE DU SITE ecrite a la main, SES TEXTES POSES : sous chaque bloc, les mots de chaque texte et le lien qui l'ouvre, a
/// la place que la page leur garde (`<details class="textes" data-de="bloc">`). Refuse un bloc dont rien ne dit ce qui le
/// fonde, un texte sans place, et un texte nomme a la main dans la page.
pub fn pages_du_site(depot: &Path) -> R<Vec<PageDuSite>> {
    const DEBUT: &str = "<details class=\"textes\" data-de=\"";
    const FIN: &str = "</details>";
    let echapper = socle::html::html_echapper;
    let mut out = Vec::new();
    for (page, blocs) in &textes_des_pages(depot)?.pages.0 {
        let chemin = depot.join(SITE).join(page).join("index.html");
        let ecrite = lire(chemin.clone())?;
        let corps = ecrite.split_once("<main>").map(|(_, x)| x).ok_or_else(|| refus!("{} n'a pas de <main>.", chemin.display()))?;
        for debut in corps.split("<h2").skip(1).chain(corps.split("<details").skip(1)).filter(|x| !x.starts_with(" class=\"textes\"")) {
            let bloc = debut.split('>').next().and_then(|x| x.strip_prefix(" id=\"")).and_then(|x| x.split('"').next());
            if bloc.is_none_or(|b| blocs.valeur(b).is_none()) {
                return Err(refus!("{}/textes.json ne dit pas ce qui fonde ce bloc de « {} » : {}", SITE, page, debut.chars().take(80).collect::<String>()));
            }
        }
        let (mut attendue, mut hors) = (ecrite.clone(), ecrite.clone());
        for (bloc, t) in &blocs.0 {
            let mut sources = Vec::new();
            for v in &t.voir {
                let (fichier, pointeur) = endroit(v)?;
                let octets = lire(depot.join("logiciel/donnees").join(&fichier))?;
                let mut ici = socle::forme::ValeurIllisible::des_octets(octets.as_bytes());
                for cle in pointeur.split('/').skip(1) {
                    ici = ici.and_then(|x| x.sous(cle).or_else(|| cle.parse::<usize>().ok().and_then(|i| x.liste()?.into_iter().nth(i))));
                }
                let avant = sources.len();
                sources_de(&ici.ok_or_else(|| refus!("{} : « {} » n'est pas une donnée.", bloc, v))?, &mut sources);
                if sources.len() == avant {
                    return Err(refus!("{} : « {} » ne cite aucun texte.", bloc, v));
                }
            }
            let mut lignes: Vec<String> = Vec::new();
            for s in t.source.iter().chain(&sources) {
                let lien = socle::ecran::LienRendu::from(droit::source::TexteALire::nomme(s));
                let ligne = format!("<p>«&nbsp;{}&nbsp;» <a href=\"{}\">{}</a></p>", echapper(&s.citation), echapper(&lien.adresse), echapper(&lien.libelle));
                if !lignes.contains(&ligne) {
                    lignes.push(ligne);
                }
            }
            let place = format!("{}{}\">", DEBUT, bloc);
            let Some((avant, reste)) = attendue.split_once(&place) else {
                if lignes.is_empty() {
                    continue;
                }
                return Err(refus!("{} n'a pas de place pour les textes de « {} ».", chemin.display(), bloc));
            };
            let (dedans, apres) = reste.split_once(FIN).ok_or_else(|| refus!("Les textes de « {} » ne se ferment pas.", bloc))?;
            hors = hors.replace(dedans, "");
            attendue = format!("{}{}<summary>Textes</summary>{}{}{}", avant, place, lignes.concat(), FIN, apres);
        }
        let nus: String = hors.split_once("<main>").into_iter().flat_map(|(_, x)| x.split('<')).filter_map(|x| x.split_once('>')).map(|(_, t)| t).collect::<Vec<_>>().join(" ");
        if socle::texte::nomme_un_texte(&nus.replace("&nbsp;", " ")) {
            return Err(refus!("{} nomme un texte à la main : il se cite dans {}/textes.json.", chemin.display(), SITE));
        }
        out.push(PageDuSite { chemin, ecrite, attendue });
    }
    Ok(out)
}

/// Ou se citent les textes : les donnees livrees, et les pages du site.
const CE_QUI_CITE: [&str; 2] = ["logiciel/donnees", "atelier/site"];

/// CHAQUE TEXTE DEPOSE CITE, par son chemin sous `atelier/reference/`, et les phrases qu'on en cite.
pub fn textes_cites(depot: &Path) -> R<BTreeMap<String, Vec<Citee>>> {
    fn sous(dossier: &Path, out: &mut Vec<PathBuf>) -> R<()> {
        for e in std::fs::read_dir(dossier).map_err(|e| socle::echec::du_disque(dossier, &e))? {
            let p = e.map_err(|e| socle::echec::du_disque(dossier, &e))?.path();
            if p.is_dir() {
                sous(&p, out)?;
            } else if p.extension().is_some_and(|x| x == "json") {
                out.push(p);
            }
        }
        Ok(())
    }
    let mut fichiers = Vec::new();
    for d in CE_QUI_CITE {
        sous(&depot.join(d), &mut fichiers)?;
    }
    fichiers.sort();
    let mut out: BTreeMap<String, Vec<Citee>> = BTreeMap::new();
    for p in fichiers {
        let nom = p.strip_prefix(depot).map_err(|_| socle::echec::au_chemin("Ce fichier n'est pas dans le dépôt.", &p))?.to_string_lossy().replace('\\', "/");
        let texte = std::fs::read_to_string(&p).map_err(|e| socle::echec::du_disque(&p, &e))?;
        let lues = crate::releve::codes::valeurs(&texte, &nom)?;
        for (p, fichier) in &lues {
            let Some(source) = p.strip_suffix("/fichier") else { continue };
            let champ = |k: &str| lues.get(&format!("{}/{}", source, k)).cloned();
            let Some(sous_la_reference) = fichier.strip_prefix("atelier/reference/") else { continue };
            let (chemin, code) = match sous_la_reference.split_once('#') {
                Some((c, code)) => (c, Some(code.to_string())),
                None => (sous_la_reference, None),
            };
            let article = champ("legifrance/article").or_else(|| champ("article"));
            let code = code.or_else(|| champ("legifrance/code"));
            out.entry(chemin.to_string()).or_default().push(Citee { ou: format!("`{}` {}", nom, source), phrase: champ("citation"), article, code, lien: champ("lien").map(|l| Url::lire(&l)).transpose()? });
        }
    }
    citer_par_les_pages(depot, &mut out)?;
    Ok(out)
}

/// Les phrases d'une citation (« […] » les separe), telles qu'elles se comparent. Un morceau court et sans nombre ne prouve
/// rien, sauf s'il est seul.
fn morceaux(citation: &str) -> Vec<String> {
    let tous: Vec<String> = ["[…]", "[...]", "...", "…"].iter().fold(citation.to_string(), |c, s| c.replace(s, "\u{1}")).split('\u{1}').map(serre).filter(|m| !m.is_empty()).collect();
    let probants: Vec<String> = tous.iter().filter(|m| m.contains('|') || m.chars().count() >= 8).cloned().collect();
    if probants.is_empty() { tous } else { probants }
}

/// UN TEXTE TEL QU'IL SE COMPARE : ses lettres, en minuscules, ligatures ouvertes, et ses nombres, chacun entre deux barres,
/// virgule comprise (« 4 % » n'est pas dans « 4,05 % »). Ni blanc, ni ponctuation : une page et un PDF ne les coupent pas
/// aux memes endroits.
fn serre(t: &str) -> String {
    let lettres: Vec<char> = icu_normalizer::ComposingNormalizerBorrowed::new_nfkc().normalize(t).replace(['œ', 'Œ'], "oe").chars().collect();
    let chiffre = |i: usize| lettres.get(i).is_some_and(char::is_ascii_digit);
    let mut out = String::new();
    for (i, c) in lettres.iter().enumerate() {
        let decimale = matches!(c, ',' | '.') && i > 0 && chiffre(i - 1) && chiffre(i + 1);
        if chiffre(i) && !(i > 0 && (chiffre(i - 1) || (i > 1 && matches!(lettres[i - 1], ',' | '.') && chiffre(i - 2)))) {
            out.push('|');
        }
        if decimale {
            out.push(',');
        } else if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        }
        if chiffre(i) && !(chiffre(i + 1) || (matches!(lettres.get(i + 1), Some(',' | '.')) && chiffre(i + 2))) {
            out.push('|');
        }
    }
    out
}

/// Le texte d'un fichier servi : les mots d'un PDF, ou une page sans ses balises, ses scripts ni ses styles (« < 11 salariés »
/// d'un tableau n'est pas une balise).
fn texte_servi(octets: &[u8]) -> R<(String, Vec<String>)> {
    if octets.starts_with(b"%PDF") {
        let p = std::env::temp_dir().join(format!("veille-{}.pdf", Empreinte::des_octets(octets)));
        std::fs::write(&p, octets).map_err(|e| socle::echec::du_disque(&p, &e))?;
        let lu = fabrique_pdf::lecture::texte(&p).map_err(|r| refus!("{}", r.phrase));
        std::fs::remove_file(&p).map_err(|e| socle::echec::du_disque(&p, &e))?;
        // Un caractere que rien ne dit n'en est pas un : une phrase citee qui le touche ne se retrouve pas, et la veille la nomme.
        let (pages, illisibles) = lu?;
        let texte = pages
            .into_iter()
            .flat_map(|p| p.morceaux)
            .map(|m| match m {
                fabrique_pdf::texte::Morceau::Texte(t) => t,
                fabrique_pdf::texte::Morceau::Inconnu(i) => format!(" {} ", i.code),
            })
            .collect();
        return Ok((texte, illisibles));
    }
    let page = String::from_utf8_lossy(octets);
    let balises = regex::Regex::new(r"(?is)<script.*?</script>|<style.*?</style>|</?[a-z!][^>]*>").map_err(|e| refus!("{}", e))?;
    let sans = balises.replace_all(&page, " ");
    let entite = regex::Regex::new(r"&(?:#(\d+)|#[xX]([0-9a-fA-F]+)|(\w+));").map_err(|e| refus!("{}", e))?;
    let texte = entite
        .replace_all(&sans, |c: &regex::Captures| -> String {
            let numero = c.get(1).map(|d| d.as_str().parse::<u32>()).or_else(|| c.get(2).map(|h| u32::from_str_radix(h.as_str(), 16)));
            match numero {
                Some(n) => n.ok().and_then(char::from_u32).into_iter().collect(),
                None => lettre(&c[3]).to_string(),
            }
        })
        .into_owned();
    Ok((texte, Vec::new()))
}

/// La lettre d'une entite nommee ; une ponctuation ne se compare pas.
fn lettre(nom: &str) -> &'static str {
    match nom {
        "eacute" => "é",
        "Eacute" => "É",
        "egrave" => "è",
        "Egrave" => "È",
        "ecirc" => "ê",
        "euml" => "ë",
        "agrave" => "à",
        "Agrave" => "À",
        "acirc" => "â",
        "ccedil" => "ç",
        "icirc" => "î",
        "iuml" => "ï",
        "ocirc" => "ô",
        "ucirc" => "û",
        "ugrave" => "ù",
        "oelig" => "œ",
        "sup2" => "²",
        "deg" | "ordm" => "º",
        _ => " ",
    }
}

/// Le dossier des textes deposes : `textes_cites` les nomme depuis lui.
const REFERENCE: &str = "atelier/reference/";

/// Legifrance refuse les robots : ce qui s'y cite se suit par les bases de la DILA, ou par une personne.
const LEGIFRANCE: &str = "https://www.legifrance.gouv.fr/";

/// LES ARTICLES DE LOI SUIVIS du depot : ceux de ses releves, et chaque article que cite une donnee ou une page.
pub fn articles_suivis(depot: &Path) -> R<ArticlesSuivis> {
    suivis_par(depot, &textes_cites(depot)?)
}

fn suivis_par(depot: &Path, cites: &BTreeMap<String, Vec<Citee>>) -> R<ArticlesSuivis> {
    let mut suivis = ArticlesSuivis::releves(&depot.join(crate::sources::COPIES))?;
    for (fichier, citees) in cites {
        for c in citees {
            if let Some(a) = article_de_loi(fichier, c, &suivis)? {
                suivis.citer(a, c.ou.clone());
            }
        }
    }
    Ok(suivis)
}

/// L'article de loi que cite `c`, de `fichier` ; aucun : elle cite autre chose.
fn article_de_loi(fichier: &str, c: &Citee, suivis: &ArticlesSuivis) -> R<Option<ArticleDeLoi>> {
    let version = c.lien.as_ref().and_then(Legiarti::de_l_adresse);
    match fichier.strip_prefix("sources/") {
        Some(f) => suivis.cite(f, c.code.as_deref().zip(c.article.as_deref()), version.as_ref().map(Legiarti::texte)),
        None => Ok(None),
    }
}

/// COMMENT SE SUIT CE QUE FONDE UN TEXTE, que ses citations disent seules.
struct Veilles<'a> {
    /// Les phrases d'une convention : elles se lisent dans son texte servi.
    conventions: Vec<(&'a TexteDeLaConvention, Vec<&'a Citee>)>,
    /// Les pages a relire, et les phrases qu'elles en citent.
    pages: Vec<(&'a Url, Vec<&'a Citee>)>,
    /// Ce que rien ne suit, et pourquoi.
    sans: Vec<String>,
}

/// Le texte servi de la convention dont `lien` ouvre un texte ou un article.
fn convention_du_lien<'a>(lien: &Url, conventions: &'a [TexteDeLaConvention]) -> Option<&'a TexteDeLaConvention> {
    let id = lien.texte().strip_prefix(Kaliarti::LES_CONVENTIONS.texte())?.split(['?', '/']).next()?;
    conventions.iter().find(|c| c.plan.iter().flat_map(|r| &r.textes).any(|t| t.id.texte() == id || t.articles().iter().any(|a| a.id.texte() == id)))
}

/// CE QUE DISENT LES CITATIONS DE `fichier` : un article de loi suivi (son code et son numero, son fichier, ou la version
/// qu'ouvre son lien) se suit par la sonnerie des codes ; un article de convention, dans son texte servi ; tout autre lien,
/// en relisant sa page. Une citation sans lien se cherche la ou se lisent les autres du meme texte.
fn veilles<'a>(fichier: &str, citees: &'a [Citee], suivis: &ArticlesSuivis, conventions: &'a [TexteDeLaConvention]) -> R<Veilles<'a>> {
    let mut v = Veilles { conventions: Vec::new(), pages: Vec::new(), sans: Vec::new() };
    let (mut lois, mut sans_lien) = (false, Vec::new());
    for c in citees {
        if article_de_loi(fichier, c, suivis)?.is_some() {
            lois = true;
            continue;
        }
        let Some(lien) = &c.lien else {
            sans_lien.push(c);
            continue;
        };
        if let Some(t) = convention_du_lien(lien, conventions) {
            match v.conventions.iter_mut().find(|(x, _)| x.idcc == t.idcc) {
                Some((_, siennes)) => siennes.push(c),
                None => v.conventions.push((t, vec![c])),
            }
        } else if *lien == droit::source::copie_du_depot(&format!("{}{}", REFERENCE, fichier)) || lien.texte().starts_with(LEGIFRANCE) {
            v.sans.push(format!("{} : {} ne se relit pas seul ({}) : quand une personne le relit-elle ? (`sources.json`, `relectures`)", c.ou, fichier, lien));
        } else {
            match v.pages.iter_mut().find(|(u, _)| *u == lien) {
                Some((_, siennes)) => siennes.push(c),
                None => v.pages.push((lien, vec![c])),
            }
        }
    }
    // Une donnee que nourrit un texte de loi suivi l'est avec lui ; une phrase, elle, se lit quelque part.
    if v.conventions.is_empty() && v.pages.is_empty() && v.sans.is_empty() {
        v.sans.extend(sans_lien.iter().filter(|c| !lois || c.phrase.is_some()).map(|c| format!("{} : {} est cité sans lien, et rien ne dit comment il se suit (`sources.json`, `relectures`)", c.ou, fichier)));
    }
    for siennes in v.conventions.iter_mut().map(|(_, s)| s).chain(v.pages.iter_mut().map(|(_, s)| s)) {
        siennes.extend(sans_lien.iter().copied());
    }
    Ok(v)
}

/// CHAQUE TEXTE QUI FONDE QUELQUE CHOSE, et ce qu'il fonde : les phrases qu'on en cite, et les donnees que nourrit une source
/// du manifeste. Celle dont aucune phrase ne se cite se relit a son adresse ; celle qui porte un bloc `kali` a sa veille
/// (`sources`).
fn ce_qui_se_suit(cites: &BTreeMap<String, Vec<Citee>>, manifeste: &Manifeste) -> BTreeMap<String, Vec<Citee>> {
    let mut out = cites.clone();
    for (_, s) in &manifeste.sources.0 {
        let suivies: Vec<String> = copies(s).filter(|f| cites.contains_key(f) || manifeste.relectures.valeur(f).is_some()).collect();
        let nourries = |lien: Option<&Url>| s.nourrit.iter().map(|n| Citee { ou: format!("`{}`", n), phrase: None, article: None, code: None, lien: lien.cloned() }).collect::<Vec<_>>();
        if suivies.is_empty() {
            if s.verification != Verification::Telechargement && s.kali.is_none() {
                out.insert(sous_la_reference(&s.fichier), nourries(Some(&s.url)));
            }
            continue;
        }
        for f in suivies {
            let lien = (!cites.contains_key(&f)).then_some(&s.url);
            out.entry(f).or_default().extend(nourries(lien));
        }
    }
    out
}

/// Les textes que leurs citations suivent seules : ni une empreinte, ni une personne ne les suit.
fn suivis_d_office<'a>(textes: &'a BTreeMap<String, Vec<Citee>>, manifeste: &'a Manifeste) -> impl Iterator<Item = (&'a String, &'a Vec<Citee>)> {
    let empreintes: BTreeSet<String> = telecharges(manifeste).flat_map(|(_, s)| copies(s)).collect();
    textes.iter().filter(move |(f, _)| manifeste.relectures.valeur(f).is_none() && !empreintes.contains(*f))
}

/// CE QUI SE CITE SANS ETRE SUIVI, et ce qui se suit, ou garde sa page, sans etre cite : vide, chaque texte cite sonne s'il
/// change.
pub fn sans_suivi(depot: &Path, manifeste: &Manifeste) -> R<Vec<String>> {
    let cites = textes_cites(depot)?;
    let suivis = suivis_par(depot, &cites)?;
    let conventions = crate::releve::texte_kali::textes_servis(&depot.join("conventions"))?;
    let textes = ce_qui_se_suit(&cites, manifeste);
    let mut out = Vec::new();
    for (f, citees) in suivis_d_office(&textes, manifeste) {
        out.extend(veilles(f, citees, &suivis, &conventions)?.sans);
    }
    out.extend(manifeste.relectures.0.iter().filter(|(f, _)| !textes.contains_key(f)).map(|(f, _)| format!("{} : une personne le relit, et rien ne le cite plus", f)));
    let decisions = droit::source::DECISIONS.to_string().replace(REFERENCE, "");
    // Un lien n'ouvre notre copie que pour un texte sans page en ligne, qui dit pourquoi.
    let ouvre_notre_copie = |f: &String, c: &Citee| c.lien.as_ref() == Some(&droit::source::copie_du_depot(&format!("{}{}", REFERENCE, f)));
    let sans_page: BTreeSet<&String> = cites.iter().filter(|(f, citees)| **f != decisions && citees.iter().any(|c| ouvre_notre_copie(f, c))).map(|(f, _)| f).collect();
    out.extend(sans_page.iter().filter(|f| manifeste.sans_page.valeur(f).is_none()).map(|f| format!("{} : son lien ouvre notre copie, et `sans_page` ne dit pas pourquoi", f)));
    out.extend(manifeste.sans_page.0.iter().filter(|(f, _)| !sans_page.contains(f)).map(|(f, _)| format!("{} : `sans_page`, et aucun lien n'ouvre notre copie", f)));
    // Relire notre copie ne dit rien du texte : elle ne change jamais ; et Legifrance refuse les robots.
    let sans_robot = |f: &String| textes.get(f).into_iter().flatten().any(|c| ouvre_notre_copie(f, c) || c.lien.as_ref().is_some_and(|l| l.texte().starts_with(LEGIFRANCE)));
    out.extend(manifeste.relectures.0.iter().filter(|(f, r)| matches!(r, Relecture::Relu { .. }) && sans_robot(f)).map(|(f, _)| format!("{} : aucun robot ne lit sa page, une personne le relit (`a_relire`)", f)));
    Ok(out)
}

/// Les sources du manifeste que leur empreinte surveille : celles qui se telechargent, sauf quand une `Relecture` le dit autrement
/// (un fichier que le serveur refait chaque jour, ou dont l'adresse porte l'annee).
fn telecharges(manifeste: &Manifeste) -> impl Iterator<Item = (&String, &crate::sources::Source)> {
    manifeste.sources.0.iter().filter(|(_, s)| s.verification == Verification::Telechargement && !copies(s).any(|f| manifeste.relectures.valeur(&f).is_some())).map(|(k, s)| (k, s))
}

/// Les copies deposees d'une source du manifeste, sous `atelier/reference/`.
fn copies(s: &crate::sources::Source) -> impl Iterator<Item = String> + '_ {
    [Some(&s.fichier), s.transcription.as_ref()].into_iter().flatten().map(|f| sous_la_reference(f))
}

/// Le chemin sous `atelier/reference/` d'un fichier que le manifeste nomme depuis `sources/`.
fn sous_la_reference(fichier: &str) -> String {
    match fichier.strip_prefix("../") {
        Some(f) => f.to_string(),
        None => format!("sources/{}", fichier),
    }
}

/// Chaque endroit une fois.
fn uniques(ou: &[String]) -> BTreeSet<&String> {
    ou.iter().collect()
}

/// UN TEXTE QUI SONNE : pourquoi, et chaque valeur a revoir.
struct Sonne {
    fichier: String,
    pourquoi: String,
    ou: Vec<String>,
}

/// Les endroits dont une phrase ne se lit dans aucun des textes `ou_lire`.
fn perdues<'a>(citees: impl IntoIterator<Item = &'a Citee>, ou_lire: &[String]) -> Vec<String> {
    let dites = citees.into_iter().filter_map(|c| c.phrase.as_ref().map(|p| (&c.ou, p)));
    dites.filter(|(_, p)| !ou_lire.iter().any(|t| morceaux(p).iter().all(|m| t.contains(m.as_str())))).map(|(ou, p)| format!("{} (« {} »)", ou, p)).collect()
}

/// Les phrases citees d'une convention que ne porte plus aucun article en vigueur de son texte servi.
fn perdues_de_la_convention(citees: &[&Citee], texte: &TexteDeLaConvention, aujourdhui: &Jour) -> Vec<String> {
    let en_vigueur: Vec<String> = texte
        .articles()
        .into_iter()
        .filter(|a| matches!(a.etat, Some(EtatDuTexteDila::Vigueur | EtatDuTexteDila::VigueurEten | EtatDuTexteDila::VigueurNonEten)) && a.fin.is_none_or(|f| f > *aujourdhui))
        .map(|a| serre(&droit::texte_de_convention::a_plat(&a.blocs)))
        .collect();
    perdues(citees.iter().copied(), &en_vigueur)
}

/// LES PAGES OU SE RELIT UN TEXTE : chacune de celles que ses sources ouvrent, avec les phrases qu'elles en citent.
fn pages_relues(citees: &[Citee]) -> Vec<(&Url, Vec<&Citee>)> {
    let pages: BTreeSet<&Url> = citees.iter().filter_map(|c| c.lien.as_ref()).collect();
    pages.into_iter().map(|p| (p, citees.iter().filter(|c| c.lien.as_ref().is_none_or(|l| l == p)).collect())).collect()
}

/// Le telechargement d'une adresse.
pub type Lire<'a> = dyn Fn(&Url) -> R<Vec<u8>> + Sync + 'a;

/// Une adresse a lire, et ce qu'on en attend : son empreinte, ou des phrases.
struct ALire<'a> {
    nom: &'a str,
    url: &'a Url,
    empreinte: Option<&'a Empreinte>,
    citees: Vec<&'a Citee>,
    nourrit: &'a [String],
}

/// Ce qui sonne d'une adresse : pourquoi, et chaque valeur a revoir.
fn relire(l: &ALire, lire: &Lire) -> Option<(String, Vec<String>)> {
    let tout = || l.citees.iter().map(|c| c.ou.clone()).chain(l.nourrit.iter().map(|n| format!("`{}`", n))).collect::<Vec<_>>();
    let octets = match lire(l.url) {
        Ok(o) => o,
        Err(e) => return Some((format!("ne se lit plus à son adresse, {} ({})", l.url, e.phrase), tout())),
    };
    if let Some(e) = l.empreinte {
        return (Empreinte::des_octets(&octets) != *e).then(|| (format!("le fichier en ligne n'est plus celui qui a été lu : {}", l.url), tout()));
    }
    match texte_servi(&octets) {
        Err(e) => Some((format!("ne se lit pas : {} ({})", l.url, e.phrase), tout())),
        Ok((t, illisibles)) => Some(perdues(l.citees.iter().copied(), &[serre(&t)])).filter(|p| !p.is_empty()).map(|p| match illisibles.as_slice() {
            [] => (format!("n'est plus écrit pareil : {}", l.url), p),
            pages => (format!("ne se lit pas en entier : {} ({})", l.url, pages.join(" ; ")), p),
        }),
    }
}

/// LA VEILLE : `Err` nomme chaque texte qui sonne, et chaque valeur a revoir.
pub fn verifier(depot: &Path, manifeste: &Manifeste, aujourdhui: &Jour, lire: &Lire) -> R<String> {
    let sans = sans_suivi(depot, manifeste)?;
    if !sans.is_empty() {
        return Err(refus!("Des textes cités ne sont pas suivis :\n{}", sans.join("\n")));
    }
    let cites = textes_cites(depot)?;
    let conventions = crate::releve::texte_kali::textes_servis(&depot.join("conventions"))?;
    let mut sonnent: Vec<Sonne> = Vec::new();
    let mut en_ligne: Vec<ALire> = Vec::new();
    for (nom, s) in telecharges(manifeste) {
        let citees = match cites.get(&sous_la_reference(&s.fichier)) {
            Some(c) => c.iter().collect(),
            None => Vec::new(),
        };
        en_ligne.push(ALire { nom, url: &s.url, empreinte: Some(&s.sha256), citees, nourrit: &s.nourrit });
    }
    let textes = ce_qui_se_suit(&cites, manifeste);
    let suivis = suivis_par(depot, &cites)?;
    for (fichier, relecture) in &manifeste.relectures.0 {
        let Some(citees) = textes.get(fichier) else { continue };
        let mut a_la_main = |avant: &Jour, ou: &str| {
            if avant <= aujourdhui {
                sonnent.push(Sonne { fichier: fichier.clone(), pourquoi: format!("à relire à la main depuis le {} : {}", avant.jj_mm_aaaa(), ou), ou: citees.iter().map(|c| c.ou.clone()).collect() });
            }
        };
        match relecture {
            Relecture::Relu { avant } => {
                let relues = pages_relues(citees);
                a_la_main(avant, &relues.iter().map(|(p, _)| p.texte()).collect::<Vec<_>>().join(", "));
                en_ligne.extend(relues.into_iter().map(|(url, citees)| ALire { nom: fichier, url, empreinte: None, citees, nourrit: &[] }));
            }
            Relecture::ARelire { avant, ou } => a_la_main(avant, ou),
            Relecture::Fige(_) => {}
        }
    }
    for (fichier, citees) in suivis_d_office(&textes, manifeste) {
        let v = veilles(fichier, citees, &suivis, &conventions)?;
        for (texte, siennes) in v.conventions {
            let ou = perdues_de_la_convention(&siennes, texte, aujourdhui);
            if !ou.is_empty() {
                sonnent.push(Sonne { fichier: fichier.clone(), pourquoi: format!("plus dans un article en vigueur de la convention {}", texte.idcc), ou });
            }
        }
        en_ligne.extend(v.pages.into_iter().map(|(url, citees)| ALire { nom: fichier, url, empreinte: None, citees, nourrit: &[] }));
    }
    // Les adresses, huit a la fois.
    for lot in en_ligne.chunks(8) {
        let lus: Vec<Option<(String, Vec<String>)>> = std::thread::scope(|s| {
            let fils: Vec<_> = lot.iter().map(|l| s.spawn(move || relire(l, lire))).collect();
            fils.into_iter().map(|f| match f.join() {
                Ok(r) => r,
                Err(p) => std::panic::resume_unwind(p),
            }).collect()
        });
        sonnent.extend(lot.iter().zip(lus).filter_map(|(l, r)| r.map(|(pourquoi, ou)| Sonne { fichier: l.nom.to_string(), pourquoi, ou })));
    }
    let fait = format!("{} textes cités, dont {} relus en ligne", cites.len(), en_ligne.len());
    if sonnent.is_empty() {
        return Ok(format!("{} : rien n'a changé.", fait));
    }
    let dit: Vec<String> = sonnent.iter().map(|s| format!("- {} : {}. À revoir :\n{}", s.fichier, s.pourquoi, uniques(&s.ou).iter().map(|o| format!("  - {}", o)).collect::<Vec<_>>().join("\n"))).collect();
    Err(refus!("{} ; {} à revoir :\n{}", fait, sonnent.len(), dit.join("\n")))
}
