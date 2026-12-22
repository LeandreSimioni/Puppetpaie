//! LES COMMUNES DE NAISSANCE, lues dans le code officiel geographique de l'INSEE livre avec le logiciel
//! (`logiciel/donnees/communes-de-naissance.csv` : ce que le logiciel lit des fichiers « Communes depuis 1943 » et
//! « Communes des collectivités et territoires français d'outre-mer depuis 1943 », deposes entiers dans
//! `atelier/reference/sources/insee-cog-communes/` et reduits par `pour_le_logiciel`) : chaque couple code-libelle de
//! commune ou d'arrondissement municipal ayant existe depuis 1943, avec la periode ou le code portait ce libelle.
//!
//! Le numero de securite sociale porte le code de la commune de naissance (ses caracteres 6 a 10 : INSEE, schema NIR,
//! `atelier/reference/sources/insee-nir-siret/`) ; la DSN attend son nom « tel qu'enregistré à l'état civil »
//! (S21.G00.30.007, `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.30.txt`), c'est-a-dire celui que la commune
//! portait le jour de la naissance : le meme code a pu nommer une autre commune (75001, Alfortville jusqu'en 1968), et
//! une commune a pu changer de nom depuis.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use socle::date::Jour;
use socle::echec::R;

/// UN COUPLE CODE-LIBELLE DU CODE OFFICIEL GEOGRAPHIQUE (INSEE, « Communes depuis 1943 ») : le libelle, avec son article
/// (la colonne LIBELLE : « L'Abergement-Clémenciat »), que le code portait du jour `debut` compris au jour `fin` exclu
/// (« La commune 01004 a eu pour libellé Ambérieu jusqu'au 31/03/1955 et Ambérieu-en-Bugey à partir du 31/03/1955 ») ;
/// sans fin, il le porte encore.
///
/// Nom daté d'une commune : son nom, du jour où il commence au jour où le suivant commence) dans le code officiel
/// géographique depuis 1943, codes extension compris : le lieu de naissance que dit le numéro de sécurité sociale,
/// nommé au jour de la naissance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoupleDeCommune {
    pub libelle: String,
    pub debut: Jour,
    pub fin: Option<Jour>,
}

impl CoupleDeCommune {
    /// Le code portait-il ce libelle le jour `jour` ?
    pub fn couvre(&self, jour: &Jour) -> bool {
        self.debut <= *jour && self.fin.is_none_or(|f| *jour < f)
    }
}

type Table = HashMap<String, Vec<CoupleDeCommune>>;

/// La faute d'une table livree qui ne se lit pas : un defaut du logiciel.
fn fautive(detail: &str) -> socle::echec::Echec {
    socle::echec::a_la_cle(socle::du_logiciel!("La table des communes de naissance livrée avec le logiciel ne se lit pas."), "ligne", detail)
}

/// L'en-tete de la table livree.
const ENTETE: &str = "code;libelle;debut;fin";

/// Une date de la table livree (AAAAMMJJ), ou d'un fichier de l'INSEE (AAAA-MM-JJ) ; vide, aucune.
fn date(texte: &str) -> R<Option<Jour>> {
    let chiffres: String = texte.trim().chars().filter(|c| *c != '-').collect();
    if chiffres.is_empty() {
        return Ok(None);
    }
    use socle::piece::{format, Zone};
    match Zone::lue(&chiffres, format::Aaaammjj).valeur() {
        Some(jour) => Ok(Some(jour)),
        None => Err(fautive(&format!("date « {} »", texte))),
    }
}

/// La table livree, lue d'un texte a point-virgule (`pour_le_logiciel` l'ecrit) : par code, ses couples, dans l'ordre
/// de leurs debuts.
fn lire(texte: &str) -> R<Table> {
    let mut lignes = texte.lines();
    if lignes.next() != Some(ENTETE) {
        return Err(fautive("l'en-tête"));
    }
    let mut table = Table::new();
    for ligne in lignes.filter(|l| !l.trim().is_empty()) {
        let [code, libelle, debut, fin] = ligne.split(';').collect::<Vec<_>>()[..] else { return Err(fautive(ligne)) };
        let debut = date(debut)?.ok_or_else(|| fautive(ligne))?;
        table.entry(code.to_string()).or_default().push(CoupleDeCommune { libelle: libelle.to_string(), debut, fin: date(fin)? });
    }
    for couples in table.values_mut() {
        couples.sort_by_key(|c| c.debut);
    }
    Ok(table)
}

/// CE QUE LE LOGICIEL LIT DU CODE OFFICIEL GEOGRAPHIQUE (`moteur-atelier reduire-tables`) : de chaque fichier depose
/// (`textes`, « Communes depuis 1943 » puis celui de l'outre-mer, en CSV entre guillemets), le code, le libelle avec son
/// article et la periode de chaque couple ; par code, puis debut.
///
/// LES CODES EXTENSION (`extensions`, « Codes extension et territoire de rattachement ») : « des codes extension ont été
/// créés pour enregistrer plus de 1 000 naissances sur un mois dans un territoire donné », et un NIR peut porter l'un
/// d'eux (INSEE, schema NIR, l. 125). Chacun prend, sous son code, les couples de son territoire qui portent le libelle
/// du fichier (97609 : ceux de Fort-de-France, 97209) ; le fichier ne les date pas. Un code qui nomme aussi une commune
/// (97609, Kani-Kéli a Mayotte) cesse d'etre une extension le jour ou la commune le prend : un code ne nomme qu'un lieu
/// a la fois (inference : le RNIPP ne peut lire deux lieux sous un meme code le meme jour). Un territoire hors de la table (un pays, 99352) n'en donne aucun.
pub fn pour_le_logiciel(textes: &[&str], extensions: &str) -> R<String> {
    let mut couples = std::collections::BTreeSet::new();
    for texte in textes {
        let mut lignes = texte.trim_start_matches('\u{feff}').lines();
        let entete: Vec<String> = champs(lignes.next().ok_or_else(|| fautive("un fichier est vide"))?);
        let col = |noms: &[&str]| entete.iter().position(|c| noms.contains(&c.as_str())).ok_or_else(|| fautive(&noms.join(" ou ")));
        let (c_code, c_libelle, c_debut, c_fin) = (col(&["COM", "COM_COMER"])?, col(&["LIBELLE"])?, col(&["DATE_DEBUT"])?, col(&["DATE_FIN"])?);
        for ligne in lignes.filter(|l| !l.trim().is_empty()) {
            let r = champs(ligne);
            let v = |c: usize| r.get(c).cloned().ok_or_else(|| fautive(ligne));
            let (code, libelle) = (v(c_code)?, v(c_libelle)?);
            if code.chars().count() != 5 || libelle.is_empty() || libelle.contains(';') {
                return Err(fautive(ligne));
            }
            let debut = date(&v(c_debut)?)?.ok_or_else(|| fautive(ligne))?;
            couples.insert((code, debut, libelle, date(&v(c_fin)?)?));
        }
    }
    let mut lignes = extensions.trim_start_matches('\u{feff}').lines();
    let entete = champs(lignes.next().ok_or_else(|| fautive("les codes extension sont vides"))?);
    let col = |nom: &str| entete.iter().position(|c| c == nom).ok_or_else(|| fautive(nom));
    let (c_ext, c_geo, c_lib) = (col("CODE_EXT")?, col("CODE_GEO")?, col("LIBGEO")?);
    let mut venues = Vec::new();
    for ligne in lignes.filter(|l| !l.trim().is_empty()) {
        let r = champs(ligne);
        let v = |c: usize| r.get(c).cloned().ok_or_else(|| fautive(ligne));
        let (ext, geo, lib) = (v(c_ext)?, v(c_geo)?, v(c_lib)?);
        if ext.chars().count() != 5 {
            return Err(fautive(ligne));
        }
        // Le jour ou le code devient celui d'une commune, il cesse d'etre une extension : un code ne nomme qu'un lieu a
        // la fois.
        let propre = couples.iter().filter(|(code, ..)| *code == ext).map(|(_, debut, ..)| *debut).min();
        for (_, debut, l, fin) in couples.iter().filter(|(code, _, l, _)| *code == geo && *l == lib) {
            let fin = match (propre, *fin) {
                (Some(p), Some(f)) => Some(if p < f { p } else { f }),
                (Some(p), None) => Some(p),
                (None, f) => f,
            };
            if fin.is_none_or(|f| *debut < f) {
                venues.push((ext.clone(), *debut, l.clone(), fin));
            }
        }
    }
    couples.extend(venues);
    let mut out = format!("{}\n", ENTETE);
    for (code, debut, libelle, fin) in couples {
        let fin = match fin {
            Some(f) => f.aaaammjj(),
            None => String::new(),
        };
        out.push_str(&format!("{};{};{};{}\n", code, libelle, debut.aaaammjj(), fin));
    }
    lire(&out)?;
    Ok(out)
}

/// Les champs d'une ligne CSV de l'INSEE : separes par des virgules, chacun entre guillemets (un guillemet double dans
/// un champ s'ecrit deux fois).
fn champs(ligne: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut champ = String::new();
    let mut dedans = false;
    let mut car = ligne.trim_end_matches('\r').chars().peekable();
    while let Some(c) = car.next() {
        match (c, dedans) {
            ('"', true) if car.peek() == Some(&'"') => {
                champ.push('"');
                car.next();
            }
            ('"', _) => dedans = !dedans,
            (',', false) => out.push(std::mem::take(&mut champ)),
            (c, _) => champ.push(c),
        }
    }
    out.push(champ);
    out
}

/// La table, donnee livree rangee dans le programme, lue une fois par processus, quand une commune de naissance se lit.
fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree_en_texte(&CACHE, include_str!("../../../../logiciel/donnees/communes-de-naissance.csv"), lire)
}

/// LE NOM DE LA COMMUNE DE CODE `code` LE JOUR `jour` (une naissance) : le libelle du couple qui le couvre. Aucun : le
/// code ne nommait aucune commune ce jour-la (un code de pays, 99…, ou une date d'avant 1943), ou deux couples le
/// couvrent (la table ne tranche pas : rien ne se devine).
pub fn au_jour(code: &str, jour: &Jour) -> R<Option<String>> {
    let t = table()?;
    let mut couvrent = t.get(code).into_iter().flatten().filter(|c| c.couvre(jour));
    Ok(match (couvrent.next(), couvrent.next()) {
        (Some(c), None) => Some(c.libelle.clone()),
        _ => None,
    })
}

/// LE NOM DE LA COMMUNE DE CODE `code`, sans date de naissance : le seul libelle que le code a porte depuis 1943. Aucun
/// : le code n'est pas dans la table, ou il a porte plusieurs libelles (seule la date les departage).
pub fn seul_nom(code: &str) -> R<Option<String>> {
    let t = table()?;
    Ok(match t.get(code).map(Vec::as_slice) {
        None | Some([]) => None,
        Some([premier, reste @ ..]) => reste.iter().all(|c| c.libelle == premier.libelle).then(|| premier.libelle.clone()),
    })
}

/// TOUS LES CODES DE LA TABLE, chacun avec ses couples, dans l'ordre des codes : la page « Remplir ma fiche » les publie
/// par departement (`documents::fiche_questionnaire::communes_de_naissance_publiees`).
pub fn par_code() -> R<Vec<(String, Vec<CoupleDeCommune>)>> {
    let mut tous: Vec<(String, Vec<CoupleDeCommune>)> = table()?.iter().map(|(code, c)| (code.clone(), c.clone())).collect();
    tous.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(tous)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(t: &str) -> Jour {
        date(t).unwrap().unwrap()
    }

    /// Le dessin du fichier « Communes depuis 1943 » (INSEE, COG 2026, `insee-cog-pays/insee-cog-2026-page-telechargement-
    /// 20260101.txt`, exemple 1) : 01004 s'appelait Ambérieu jusqu'au 31/03/1955, Ambérieu-en-Bugey a partir de ce jour.
    #[test]
    fn le_nom_d_une_commune_est_celui_du_jour_de_la_naissance() {
        let depose = "\"TYPECOM\",\"COM\",\"TNCC\",\"NCC\",\"NCCENR\",\"LIBELLE\",\"DATE_DEBUT\",\"DATE_FIN\"\r\n\
                      \"COM\",\"01004\",\"0\",\"AMBERIEU EN BUGEY\",\"Ambérieu-en-Bugey\",\"Ambérieu-en-Bugey\",\"1955-03-31\",\"\"\r\n\
                      \"COM\",\"01004\",\"0\",\"AMBERIEU\",\"Ambérieu\",\"Ambérieu\",\"1943-01-01\",\"1955-03-31\"\r\n";
        let t = lire(&pour_le_logiciel(&[depose], "\"CODE_EXT\",\"CODE_GEO\",\"LIBGEO\"\r\n").unwrap()).unwrap();
        let nom = |j: &str| t["01004"].iter().find(|c| c.couvre(&jour(j))).map(|c| c.libelle.clone());
        assert_eq!(nom("1955-03-30").as_deref(), Some("Ambérieu"));
        assert_eq!(nom("1955-03-31").as_deref(), Some("Ambérieu-en-Bugey"));
        assert_eq!(nom("1942-12-31"), None);
    }
}
