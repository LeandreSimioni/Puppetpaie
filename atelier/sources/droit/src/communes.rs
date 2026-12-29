//! LES COMMUNES D'UN CODE POSTAL, lues dans la base officielle des codes postaux de La Poste livree avec le logiciel
//! (`logiciel/donnees/communes.csv` : ce que le logiciel lit de « laposte-hexasmal », data.laposte.fr, deposee entiere
//! dans `atelier/reference/sources/laposte-codes-postaux/` et reduite par `pour_le_logiciel`) : par code postal, chaque
//! commune, son code INSEE, son nom et son libelle d'acheminement.
//!
//! L'adresse d'une fiche choisit sa commune parmi celles de son code postal ; le code INSEE s'en deduit (le versement
//! mobilite : `contexte::versement_mobilite_du_siege`). Un code postal que la table n'a pas (un CEDEX, une adresse a
//! l'etranger) laisse la commune s'ecrire telle quelle.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use socle::echec::R;

use crate::fiche::CodeInsee;

/// UNE COMMUNE D'UN CODE POSTAL : son code INSEE, son nom (« MARSEILLE 01 », « FLEURY ») et son libelle d'acheminement
/// (« MARSEILLE », « FLEURY D AUDE »), tels que La Poste les ecrit. L'adresse ecrit l'acheminement : c'est lui que La Poste
/// met apres le code postal (la colonne « Libellé_d_acheminement » de sa base). Dans un code postal, il ne designe qu'une
/// commune, sauf a Saint-Pierre-et-Miquelon (97500), ou deux communes ont le meme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommuneDeLaPoste {
    pub code_insee: CodeInsee,
    pub nom: String,
    pub acheminement: String,
}

impl CommuneDeLaPoste {
    /// Ce que la liste d'un code postal en montre : l'acheminement, et le nom de la commune quand il en differe
    /// (« MARSEILLE (MARSEILLE 01) »).
    pub fn libelle(&self) -> String {
        if self.nom == self.acheminement {
            self.acheminement.clone()
        } else {
            format!("{} ({})", self.acheminement, self.nom)
        }
    }
}

type Table = HashMap<String, Vec<CommuneDeLaPoste>>;

/// La faute d'une table livree qui ne se lit pas : un defaut du logiciel.
fn fautive(detail: &str) -> socle::echec::Echec {
    socle::echec::a_la_cle(socle::du_logiciel!("La table des codes postaux livrée avec le logiciel ne se lit pas."), "ligne", detail)
}

/// La table livree, lue d'un texte a point-virgule (`pour_le_logiciel` l'ecrit) : par code postal, ses communes, dans
/// l'ordre de leurs acheminements, puis de leurs noms. Un acheminement vide est le nom de la commune.
fn lire(texte: &str) -> R<Table> {
    let mut lignes = texte.lines();
    if lignes.next() != Some(ENTETE) {
        return Err(fautive("l'en-tête"));
    }
    let mut table = Table::new();
    for ligne in lignes.filter(|l| !l.trim().is_empty()) {
        let [cp, insee, nom, acheminement] = ligne.split(';').collect::<Vec<_>>()[..] else { return Err(fautive(ligne)) };
        let acheminement = if acheminement.is_empty() { nom } else { acheminement };
        let commune = CommuneDeLaPoste { code_insee: CodeInsee::lire(insee).map_err(|_| fautive(ligne))?, nom: nom.to_string(), acheminement: acheminement.to_string() };
        table.entry(cp.to_string()).or_default().push(commune);
    }
    Ok(table)
}

/// L'en-tete de la table livree.
const ENTETE: &str = "code_postal;code_insee;nom;acheminement";

/// CE QUE LE LOGICIEL LIT DE LA BASE DE LA POSTE (`textes reduire-tables`) : chaque commune d'un code postal une
/// fois (la base a une ligne de plus par lieu-dit, que le logiciel ne lit pas), son code INSEE, son nom et son
/// acheminement, ecrit vide quand c'est son nom ; par code postal, puis acheminement, puis nom. `texte` est la base
/// deposee (`atelier/reference/sources/laposte-codes-postaux/`), son en-tete en Latin-1 lu octet pour caractere.
pub fn pour_le_logiciel(texte: &str) -> R<String> {
    let mut lignes = texte.lines();
    let entete: Vec<&str> = lignes.next().ok_or_else(|| fautive("la table est vide"))?.trim_start_matches('#').split(';').map(str::trim).collect();
    let col = |nom: &str| entete.iter().position(|c| *c == nom).ok_or_else(|| fautive(nom));
    let (c_insee, c_nom, c_cp, c_ach) = (col("Code_commune_INSEE")?, col("Nom_de_la_commune")?, col("Code_postal")?, col("Libellé_d_acheminement")?);
    let mut communes = std::collections::BTreeSet::new();
    for ligne in lignes.filter(|l| !l.trim().is_empty()) {
        let r: Vec<&str> = ligne.split(';').collect();
        let v = |c: usize| r.get(c).map(|x| x.trim()).ok_or_else(|| fautive(ligne));
        let (insee, nom, ach) = (v(c_insee)?, v(c_nom)?, v(c_ach)?);
        CodeInsee::lire(insee).map_err(|_| fautive(ligne))?;
        if [insee, nom, ach].iter().any(|x| x.contains(';') || !x.is_ascii()) {
            return Err(fautive(ligne));
        }
        communes.insert((v(c_cp)?, ach, nom, insee));
    }
    let mut out = format!("{}\n", ENTETE);
    for (cp, ach, nom, insee) in communes {
        out.push_str(&format!("{};{};{};{}\n", cp, insee, nom, if ach == nom { "" } else { ach }));
    }
    lire(&out)?;
    Ok(out)
}

/// La table, donnee livree rangee dans le programme, lue une fois par processus.
fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree_en_texte(&CACHE, include_str!("../../../../logiciel/donnees/communes.csv"), lire)
}

/// Deux ecritures du meme nom de commune (« Lyon » et « LYON », `compare`).
pub fn meme_nom(a: &str, b: &str) -> bool {
    compare(a) == compare(b)
}

/// LES COMMUNES DU CODE POSTAL `code_postal` (ses blancs retires), dans l'ordre de leurs acheminements ; aucune pour un
/// code que La Poste n'a pas (un CEDEX, une adresse a l'etranger).
pub fn du_code_postal(code_postal: &str) -> R<Vec<CommuneDeLaPoste>> {
    let cp: String = code_postal.chars().filter(|c| !c.is_whitespace()).collect();
    Ok(match table()?.get(&cp) {
        Some(communes) => communes.clone(),
        None => Vec::new(),
    })
}

/// LE NOM D'UNE COMMUNE TEL QU'ON LE COMPARE A CELUI DE LA POSTE : en capitales, sans accents, un blanc a la place de ce
/// qui n'est ni une lettre ni un chiffre, les blancs reduits a un, et « SAINT », « SAINTE » abreges comme la table les
/// ecrit (« ST ELOI », « STE MARIE ») : « Saint-Éloi » se compare « ST ELOI ».
fn compare(nom: &str) -> String {
    socle::texte::sans_accent(&nom.to_uppercase())
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(|mot| match mot {
            "SAINT" => "ST",
            "SAINTE" => "STE",
            autre => autre,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// LA COMMUNE DU CODE POSTAL `code_postal` DONT LE NOM EST `nom`, son acheminement ou son nom (mis en forme : `compare` ;
/// « Marseille » est l'acheminement de MARSEILLE 01, « Fleury » le nom de FLEURY D AUDE). Aucune : aucune ne l'est, ou
/// plus d'une (les deux communes de Saint-Pierre-et-Miquelon ont le meme acheminement : leur nom les distingue).
pub fn du_nom(code_postal: &str, nom: &str) -> R<Option<CommuneDeLaPoste>> {
    let n = compare(nom);
    if n.is_empty() {
        return Ok(None);
    }
    let communes = du_code_postal(code_postal)?;
    let par_le_nom: Vec<&CommuneDeLaPoste> = communes.iter().filter(|c| compare(&c.nom) == n).collect();
    let par_l_acheminement: Vec<&CommuneDeLaPoste> = communes.iter().filter(|c| compare(&c.acheminement) == n).collect();
    Ok(match (par_le_nom.as_slice(), par_l_acheminement.as_slice()) {
        ([seule], _) | ([], [seule]) => Some((*seule).clone()),
        _ => None,
    })
}

/// LA COMMUNE QU'UNE ADRESSE DIT, par son code postal et le nom ecrit : la seule commune du code postal, ou celle dont le
/// nom ecrit est l'acheminement ou le nom (`du_nom`). Aucune : le code postal n'est pas dans la table, ou il a plusieurs
/// communes et le nom ecrit n'est aucune d'elles (il se choisit dans leur liste).
pub fn de_l_adresse(code_postal: &str, nom: Option<&str>) -> R<Option<CommuneDeLaPoste>> {
    let communes = du_code_postal(code_postal)?;
    if let [seule] = communes.as_slice() {
        return Ok(Some(seule.clone()));
    }
    match nom {
        Some(nom) => du_nom(code_postal, nom),
        None => Ok(None),
    }
}

/// La commune du code INSEE `code` ; `None` : La Poste ne la porte pas.
pub fn du_code_insee(code: &CodeInsee) -> R<Option<CommuneDeLaPoste>> {
    Ok(table()?.values().flatten().find(|c| c.code_insee == *code).cloned())
}

/// TOUS LES CODES POSTAUX DE LA TABLE, chacun avec ses communes, dans l'ordre des codes : la page « Remplir ma fiche »
/// les publie (`documents::fiche_questionnaire::communes_publiees`).
pub fn par_code_postal() -> R<Vec<(String, Vec<CommuneDeLaPoste>)>> {
    let mut tous: Vec<(String, Vec<CommuneDeLaPoste>)> = table()?.iter().map(|(cp, c)| (cp.clone(), c.clone())).collect();
    tous.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(tous)
}
