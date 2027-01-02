//! UN ARTICLE, TEL QUE SON FICHIER LE PORTE : le texte d'ou il vient, son numero, l'adresse de cette version, ses dates, ses notes et ses
//! alineas. Tout s'y recopie, rien ne s'y interprete.

use crate::dila::Kaliarti;
use crate::page::{sans_balises, sans_entites, BORD, FIN_DE_RANGEE, RANGEE};
use crate::texte_de_convention::{BlocDuTexte, TexteDeLaConvention};
use socle::date::Jour;
use socle::echec::R;

/// Le jour que la DILA ecrit quand il n'y en a pas.
const SANS_JOUR: &str = "2999-01-01";

/// L'adresse d'un article sur Legifrance : chaque fonds a la sienne, et les codes la leur dans celui des lois.
fn adresse(id: &str, d_un_code: bool) -> R<String> {
    let ou = match id.get(..8) {
        Some("KALIARTI") => return Ok(Kaliarti::lire(id)?.adresse().texte().to_string()),
        Some("LEGIARTI") if d_un_code => "codes/article_lc",
        Some("LEGIARTI") => "loda/article_lc",
        Some("JORFARTI") => "jorf/article_jo",
        _ => return Err(socle::refus!("« {} » n'est pas l'identifiant d'un article", id)),
    };
    Ok(format!("https://www.legifrance.gouv.fr/{}/{}", ou, id))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Article {
    /// « code général des impôts ».
    pub texte: String,
    /// « 1679 A », « L. 1243-8 » ; rien, quand la convention ne lui en donne pas.
    pub numero: Option<String>,
    /// L'adresse de cette version.
    pub lien: String,
    /// Le premier jour ou elle vaut ; rien, quand son fichier ne le dit pas encore.
    pub depuis: Option<Jour>,
    /// Le premier jour ou elle ne vaut plus.
    pub fin: Option<Jour>,
    pub notes: Vec<String>,
    pub alineas: Vec<String>,
}

fn balise<'a>(xml: &'a str, nom: &str) -> Option<&'a str> {
    let (_, suite) = xml.split_once(&format!("<{}", nom))?;
    let (_, dedans) = suite.split_once('>')?;
    dedans.split_once(&format!("</{}>", nom)).map(|(d, _)| d)
}

/// Un texte balise, alinea par alinea ; une rangee d'un tableau en est un.
fn alineas(xml: &str) -> Vec<String> {
    let blancs = |l: &str| l.split_whitespace().collect::<Vec<_>>().join(" ");
    sans_entites(&sans_balises(xml)).split([BORD, RANGEE, FIN_DE_RANGEE]).map(blancs).filter(|l| l.chars().any(char::is_alphanumeric)).fold(Vec::new(), |mut out: Vec<String>, l| {
        // La case d'un tableau suit celle d'avant sur sa rangee.
        match out.last_mut().filter(|_| l.starts_with('|')) {
            Some(rangee) if rangee.starts_with('|') => *rangee += &format!(" {}", l),
            _ => out.push(l),
        }
        out
    })
}

fn lignes(blocs: &[BlocDuTexte], out: &mut Vec<String>) {
    for b in blocs {
        match b {
            BlocDuTexte::Paragraphe(a) | BlocDuTexte::Texte(a) => out.extend(a.lignes.iter().map(|l| l.iter().map(|m| m.texte.as_str()).collect::<String>().trim().to_string()).filter(|l| !l.is_empty())),
            BlocDuTexte::Division(d) => lignes(&d.blocs, out),
            BlocDuTexte::Tableau(t) => out.extend(t.toutes().map(|r| {
                let cases = r.cases.iter().map(|c| {
                    let mut dites = Vec::new();
                    lignes(&c.contenu().blocs, &mut dites);
                    dites.join(" ")
                });
                format!("| {} |", cases.collect::<Vec<_>>().join(" | "))
            })),
        }
    }
}

impl Article {
    /// Celui d'un code ou d'une loi, du fichier que la DILA sert.
    pub fn de_la_dila(xml: &str) -> R<Article> {
        let dit = |nom: &str| balise(xml, nom).map(|t| sans_entites(t.trim())).filter(|t| !t.is_empty()).ok_or_else(|| socle::refus!("cet article ne porte pas <{}>", nom));
        let jour = |nom: &str| {
            let j = dit(nom)?;
            if j == SANS_JOUR {
                return Ok(None);
            }
            socle::piece::Zone::lue(&j, socle::piece::format::JourIso).valeur().map(Some).ok_or_else(|| socle::refus!("<{}> « {} » n'est pas un jour", nom, j))
        };
        // « L1243-8 » se lit « L. 1243-8 ».
        let numero = dit("NUM").ok().map(|n| match n.strip_prefix(['L', 'R', 'D']) {
            Some(suite) if suite.starts_with(|c: char| c.is_ascii_digit()) => format!("{}. {}", &n[..1], suite),
            _ => n,
        });
        // « Code general des impots » est un nom commun ; « LOI n° 2026-1330 » garde sa capitale.
        let titre = dit("TITRE_TXT")?;
        let mut lettres = titre.chars();
        let texte = match (lettres.next(), lettres.next()) {
            (Some(a), Some(b)) if b.is_lowercase() => a.to_lowercase().chain([b]).chain(lettres).collect(),
            _ => titre,
        };
        let contenu = |nom: &str| balise(xml, nom).map(alineas).into_iter().flatten().collect();
        Ok(Article {
            texte,
            numero,
            lien: adresse(&dit("ID")?, xml.contains(" nature=\"CODE\""))?,
            depuis: jour("DATE_DEBUT")?,
            fin: jour("DATE_FIN")?,
            notes: contenu("NOTA"),
            alineas: contenu("BLOC_TEXTUEL"),
        })
    }

    /// Celui d'une convention.
    pub fn de_la_convention(texte: &TexteDeLaConvention, id: &Kaliarti) -> R<Article> {
        let (a, porte) = texte.article(id).zip(texte.texte_qui_porte(id)).ok_or_else(|| socle::refus!("« {} » n'est pas dans cette convention", id))?;
        let (mut notes, mut alineas) = (Vec::new(), Vec::new());
        lignes(&a.nota, &mut notes);
        lignes(&a.blocs, &mut alineas);
        Ok(Article { texte: porte.titre.to_string(), numero: a.num.clone(), lien: id.adresse().texte().to_string(), depuis: a.debut, fin: a.fin, notes, alineas })
    }
}
