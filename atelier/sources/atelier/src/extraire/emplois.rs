//! `moteur-atelier extraire emplois <table-ART-AAAAMMJJ.txt> <francetravail-nomenclature-emplois-spectacle-20161212.txt>
//! <unedic-annexe8-convention-AAAAMMJJ.txt> <sortie.json>` : la nomenclature des emplois du spectacle, pour
//! `logiciel/donnees/nomenclature-emplois-ft.json` (que lit `droit::emplois::nomenclature`).
//!
//! LES CODES : ceux de la table ART du cahier DSN (« Code détaillé des professions du spectacle (complément PCS-ESE) »,
//! S21.G00.40.005, CCH-18 : « une valeur présente dans la table de nomenclature des emplois du spectacle »), transcrite
//! en UTF-8 du fichier cumulé des nomenclatures NEODeS (`atelier/reference/sources/dsn-nomenclatures/`, son
//! `LISEZ-MOI.md`) : chaque code, son libellé et sa date de fin de validité, tels que la table les écrit. « 999SPT »,
//! que la table porte aussi, n'est pas un métier : il dit un emploi permanent (CCH-18, `droit::fiche::CodeEmploiFt`),
//! et n'entre pas dans la nomenclature des métiers.
//!
//! L'ANNEXE (8 ou 10) DE CHAQUE CODE, que la table ART ne dit pas :
//! - un code que la liste de France Travail du 12/12/2016 porte (`francetravail-nomenclature-emplois-spectacle-20161212.txt`,
//!   « CODE PE LIBELLE DE L'EMPLOI ANNEXE EVO ») garde l'annexe qu'elle lui donne, et sa marque d'évolution ;
//! - un code qu'elle ne porte pas relève de l'annexe 8 quand son libellé est une fonction des listes de l'annexe VIII
//!   du 15/11/2024 (`plafond-intermittents/unedic-annexe8-convention-20241115.txt` : « L'activité du salarié doit
//!   correspondre à une des fonctions suivantes ») ; ou, les listes 6 et 7 le disant de leurs emplois de base (« la
//!   fonction de chef, d'assistant ou d'adjoint peut être appliquée à l'ensemble des emplois de base désignés
//!   ci-dessous »), quand son libellé est celui d'une fonction des listes précédé de CHEF ou d'ASSISTANT, ou suivi
//!   d'ADJOINT (inférence pour les autres listes : la liste de 2016 donne la même annexe à chaque emploi et à son
//!   chef, son assistant et son adjoint). Un libellé et une fonction se comparent sans accents, sans casse, sans
//!   ponctuation ni petits mots (de, du, et...), au singulier, les abréviations de la table dépliées (ASSIST,
//!   OPE, TECH SUP...) ; une fonction qui en nomme plusieurs (« Chapelier/modiste », « Métallier-serrurier-mécanicien
//!   de décor », « Monteur d'image/son/animatique ») vaut pour chacune ; un libellé que la table coupe à 40 caractères
//!   se compare au début de la fonction. Le bilan de la commande dit, pour chaque code, la fonction qui le range.
//! - Un code qu'aucun de ces deux textes ne range n'entre pas : la commande le nomme, il attend un texte.
//!
//! La sortie se nomme.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use super::{date_du_releve, Releve};
use droit::emplois::{AnnexeChomage, EmploiFt};
use socle::date::Jour;
use socle::echec::R;
use socle::fichiers::{repr, NomDeFichier};
use socle::piece::format::JourEcrit;
use socle::piece::Zone;

/// Le referentiel `nomenclature-emplois-ft.json`, apres `quoi` et `note`.
#[derive(Serialize)]
struct Nomenclature {
    emplois: BTreeMap<String, EmploiFt>,
}

/// Le code de la table ART qui n'est pas un metier : l'emploi permanent du spectacle (CCH-18).
const EMPLOI_PERMANENT: &str = "999SPT";

/// La longueur ou la table ART coupe un libelle.
const LIBELLE_COUPE: usize = 40;

/// Une ligne de la table ART : son code, son libelle, sa date de fin de validite.
struct CodeArt {
    code: String,
    libelle: String,
    fin: Option<Jour>,
}

/// La table ART transcrite : `ART;code;libelle;trigramme;debut;fin`, apres la ligne d'en-tete.
fn table_art(chemin: &Path) -> R<Vec<CodeArt>> {
    let fichier = NomDeFichier::du(chemin)?.to_string();
    let texte = std::fs::read_to_string(chemin).map_err(|e| refus!("{} illisible ({})", chemin.display(), e))?;
    let mut codes = Vec::new();
    for (i, l) in texte.lines().enumerate().skip(1) {
        let cases: Vec<&str> = l.split(';').collect();
        let [table, code, libelle, _trigramme, debut, fin] = cases[..] else {
            return Err(refus!("{}, ligne {} : six cases attendues, {} lues ; relire la source.", fichier, i + 1, cases.len()));
        };
        if table != "ART" {
            return Err(refus!("{}, ligne {} : une ligne de la table {} ; la transcription ne porte que la table ART.", fichier, i + 1, repr(table)));
        }
        let jour = |t: &str| -> R<Option<Jour>> {
            if t.is_empty() {
                return Ok(None);
            }
            Zone::lue(t, JourEcrit).valeur().map(Some).ok_or_else(|| refus!("{}, ligne {} : date {} illisible.", fichier, i + 1, repr(t)))
        };
        if jour(debut)?.is_none() {
            return Err(refus!("{}, ligne {} : le code {} n'a pas de date de debut.", fichier, i + 1, code));
        }
        codes.push(CodeArt { code: code.to_string(), libelle: libelle.trim().to_string(), fin: jour(fin)? });
    }
    Ok(codes)
}

/// La liste de France Travail du 12/12/2016 transcrite : une ligne par code, `CODE LIBELLE annexe N [C|M]` (la
/// transcription coupe parfois le mot, « annex e ») ; les en-tetes de page et la legende ne commencent pas par un code.
/// Le code -> son annexe et sa marque d'evolution.
fn liste_2016(chemin: &Path) -> R<BTreeMap<String, (AnnexeChomage, Option<String>)>> {
    let fichier = NomDeFichier::du(chemin)?.to_string();
    let texte = std::fs::read_to_string(chemin).map_err(|e| refus!("{} illisible ({})", chemin.display(), e))?;
    let un_code = regex::Regex::new(r"\A[A-Z0-9]{6} ").expect("motif");
    let ligne = regex::Regex::new(r"\A([A-Z0-9]{6}) .*\S\s+annex ?e\s+(8|10)\s*([CM])?\s*\z").expect("motif");
    let mut codes = BTreeMap::new();
    for (i, l) in texte.lines().enumerate() {
        if !un_code.is_match(l) {
            continue;
        }
        let c = ligne.captures(l).ok_or_else(|| refus!("{}, ligne {} : ni annexe 8 ni annexe 10 ; relire la source.", fichier, i + 1))?;
        let annexe = if &c[2] == "8" { AnnexeChomage::Viii } else { AnnexeChomage::X };
        let evolution = c.get(3).map(|e| e.as_str().to_string());
        if codes.insert(c[1].to_string(), (annexe, evolution)).is_some() {
            return Err(refus!("{}, ligne {} : le code {} est deja lu.", fichier, i + 1, &c[1]));
        }
    }
    Ok(codes)
}

/// Les fonctions des listes de l'annexe VIII (le texte de l'Unedic), chacune sous ses formes comparables
/// (`formes_d_une_fonction`) : la forme -> la fonction telle que la liste l'ecrit, et sa liste (« liste 6 et 7 :
/// Sculpteur »). Une liste commence a son titre (« 1. Production audiovisuelle (IDCC 2642) », « 6 et 7. Spectacle
/// vivant... ») ; une fonction est une ligne « numero fonction » ; les listes finissent a celle des entreprises.
fn fonctions_de_l_annexe_8(chemin: &Path) -> R<BTreeMap<String, String>> {
    let texte = std::fs::read_to_string(chemin).map_err(|e| refus!("{} illisible ({})", chemin.display(), e))?;
    let titre = regex::Regex::new(r"\A(\d+(?: et \d+)?)\. \S").expect("motif");
    let fonction = regex::Regex::new(r"\A\s*\d+\s+(\S.*?)\s*\z").expect("motif");
    let mut fonctions = BTreeMap::new();
    let mut liste: Option<String> = None;
    for l in texte.lines() {
        if l.starts_with("Liste des entreprises et établissements publics") {
            break;
        }
        if let Some(c) = titre.captures(l) {
            liste = Some(c[1].to_string());
            continue;
        }
        let (Some(n), Some(c)) = (&liste, fonction.captures(l)) else { continue };
        for f in formes_d_une_fonction(&c[1]) {
            fonctions.entry(f).or_insert_with(|| format!("liste {} : {}", n, &c[1]));
        }
    }
    if fonctions.is_empty() {
        return Err(refus!("{} : aucune fonction lue dans les listes de l'annexe VIII ; relire la source.", chemin.display()));
    }
    Ok(fonctions)
}

/// Les abreviations de la table ART, depliees.
const ABREVIATIONS: [(&str, &str); 9] = [
    ("ASSIST", "ASSISTANT"),
    ("OPE", "OPERATEUR"),
    ("TECH", "TECHNICIEN"),
    ("SUP", "SUPERIEUR"),
    ("ADJT", "ADJOINT"),
    ("INFOGRAPH", "INFOGRAPHISTE"),
    ("DYNAMIQ", "DYNAMIQUE"),
    ("SYNTH", "SYNTHESE"),
    ("2ND", "2E"),
];

/// Les petits mots qu'une comparaison ne lit pas.
const PETITS_MOTS: [&str; 12] = ["A", "AU", "AUX", "D", "DE", "DES", "DU", "ET", "EN", "L", "LA", "LE"];

/// Les mots comparables d'un texte : sans accents, en capitales, sans ponctuation ni petits mots, abreviations depliees,
/// au singulier (un S final retire d'un mot de plus de trois lettres).
fn mots(texte: &str) -> Vec<String> {
    let net: String = socle::texte::sans_accent(texte).chars().flat_map(char::to_uppercase).map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    net.split_whitespace()
        .filter(|m| !PETITS_MOTS.contains(m))
        .map(|m| match ABREVIATIONS.iter().find(|(a, _)| *a == m) {
            Some((_, d)) => *d,
            None => m,
        })
        .map(|m| match m.strip_suffix('S') {
            Some(s) if m.len() > 3 => s.to_string(),
            _ => m.to_string(),
        })
        .collect()
}

/// Les formes comparables d'une fonction de la liste : elle entiere, et chacun des emplois qu'elle nomme quand elle en
/// nomme plusieurs, separes par une barre ou un tiret. Un emploi d'un seul mot prend la fin du dernier quand il le
/// precede (« Sur/ sous titreur » : sur titreur, sous titreur ; « Menuisier-traceur-toupilleur de décor » : traceur de
/// decor), le debut du premier quand il le suit (« Monteur d'image/son/animatique » : monteur son, monteur
/// animatique). Un complement (« /du directeur musical ») ne nomme pas d'emploi.
fn formes_d_une_fonction(f: &str) -> Vec<String> {
    let mut formes = vec![mots(f).join(" ")];
    for sep in ['/', '-'] {
        let bruts: Vec<&str> = f.split(sep).map(str::trim).filter(|p| !p.is_empty()).collect();
        if bruts.len() < 2 {
            continue;
        }
        let complement = |p: &str| {
            p.split(|c: char| c.is_whitespace() || c == '\'' || c == '’')
                .next()
                .is_some_and(|premier| matches!(socle::texte::sans_accent(premier).to_uppercase().as_str(), "DU" | "DE" | "DES" | "D" | "LA" | "LE" | "AU" | "AUX"))
        };
        let parts: Vec<Vec<String>> = bruts.iter().filter(|p| !complement(p)).map(|p| mots(p)).filter(|p| !p.is_empty()).collect();
        let (Some(premier), Some(dernier)) = (parts.first(), parts.last()) else { continue };
        let (debut, fin) = (&premier[..premier.len() - 1], &dernier[1..]);
        for (i, p) in parts.iter().enumerate() {
            formes.push(p.join(" "));
            if p.len() == 1 && i + 1 < parts.len() && !fin.is_empty() {
                formes.push(format!("{} {}", p[0], fin.join(" ")));
            }
            if p.len() == 1 && i > 0 && !debut.is_empty() {
                formes.push(format!("{} {}", debut.join(" "), p[0]));
            }
        }
    }
    formes.retain(|f| !f.is_empty());
    formes
}

/// La fonction des listes que nomme `forme`, celle du libelle `libelle` de la table ART, ou `None` ; un libelle coupe a
/// 40 caracteres se compare au debut d'une fonction.
fn nomme<'a>(libelle: &str, forme: &str, fonctions: &'a BTreeMap<String, String>) -> Option<&'a String> {
    if forme.is_empty() {
        return None;
    }
    if let Some(f) = fonctions.get(forme) {
        return Some(f);
    }
    (libelle.chars().count() >= LIBELLE_COUPE).then(|| fonctions.iter().find(|(f, _)| f.starts_with(forme)).map(|(_, t)| t)).flatten()
}

/// La fonction des listes de l'annexe VIII qui range le libelle `libelle` en annexe 8 : celle qu'il nomme, ou l'emploi
/// de base dont il est le chef, l'assistant ou l'adjoint ; `None` sinon.
fn de_l_annexe_8<'a>(libelle: &str, fonctions: &'a BTreeMap<String, String>) -> Option<&'a String> {
    let m = mots(libelle);
    if let Some(f) = nomme(libelle, &m.join(" "), fonctions) {
        return Some(f);
    }
    let base = match (m.first().map(String::as_str), m.last().map(String::as_str)) {
        (Some("CHEF" | "ASSISTANT"), _) => &m[1..],
        (_, Some("ADJOINT")) => &m[..m.len() - 1],
        _ => return None,
    };
    nomme(libelle, &base.join(" "), fonctions)
}

/// Le releve : chaque code de la table ART, son libelle, sa fin, son annexe ; les codes sans annexe, nommes au bilan.
pub fn relever(art: &Path, liste: &Path, annexe8: &Path, jour: &Jour) -> R<Releve> {
    let codes = table_art(art)?;
    let anciens = liste_2016(liste)?;
    let fonctions = fonctions_de_l_annexe_8(annexe8)?;
    let mut emplois = BTreeMap::new();
    let (mut de_2016, mut par_la_liste, mut sans_annexe) = (0, Vec::new(), Vec::new());
    for c in codes {
        if c.code == EMPLOI_PERMANENT {
            continue;
        }
        let (annexe, evolution_2016) = match anciens.get(&c.code) {
            Some((a, e)) => {
                de_2016 += 1;
                (*a, e.clone())
            }
            None => match de_l_annexe_8(&c.libelle, &fonctions) {
                Some(f) => {
                    par_la_liste.push(format!("{} {} <- {}", c.code, c.libelle, f));
                    (AnnexeChomage::Viii, None)
                }
                None => {
                    sans_annexe.push(format!("{} {}", c.code, c.libelle));
                    continue;
                }
            },
        };
        emplois.insert(c.code, EmploiFt { libelle: c.libelle, annexe, fin: c.fin, evolution_2016 });
    }
    if let Some(perdu) = anciens.keys().find(|k| !emplois.contains_key(*k)) {
        return Err(refus!("Le code {} de la liste de 2016 n'est pas dans la table ART : relire la source.", perdu));
    }
    let fermes = emplois.values().filter(|e| e.fin.is_some()).count();
    let mut bilan = vec![
        format!("{} codes : {} de la liste de 2016, {} rangés en annexe 8 par les listes de l'Unédic ; {} fermés", emplois.len(), de_2016, par_la_liste.len(), fermes),
        format!("Annexe 8 par les listes de l'Unédic : {}", par_la_liste.join(" | ")),
    ];
    if !sans_annexe.is_empty() {
        bilan.push(format!("{} codes de la table ART sans annexe dans un texte déposé, laissés hors de la nomenclature : {}", sans_annexe.len(), sans_annexe.join(" | ")));
    }
    let quoi = "La nomenclature des emplois du spectacle : les codes de la table ART du cahier DSN (« Code détaillé des \
                professions du spectacle (complément PCS-ESE) »), que la DSN porte en S21.G00.40.005 pour un \
                intermittent, avec leur libellé, l'annexe de l'assurance chômage dont relève l'emploi -- 8 (ouvriers et \
                techniciens) ou 10 (artistes) -- et, pour un code fermé, sa date de fin de validité (`fin`), après \
                laquelle il ne se déclare plus. Fichier GÉNÉRÉ par `moteur-atelier extraire emplois`, ne pas corriger à \
                la main.";
    let note = format!(
        "Sources : la table ART ({}, transcrite du fichier cumulé NEODeS P27V01 du 24/09/2026, \
         atelier/reference/sources/dsn-nomenclatures/) pour les codes, les libellés et les fins ; l'annexe d'un code \
         de la liste France Travail du 12/12/2016 ({}, sources.json, francetravail-nomenclature-emplois-2016), qui \
         marque aussi evolution_2016 (C : créé au 12/12/2016, M : intitulé modifié à cette date) ; l'annexe 8 d'un code \
         plus récent, par les listes de l'annexe VIII du 15/11/2024 ({}). Extrait par `moteur-atelier extraire emplois` \
         le {}.",
        NomDeFichier::du(art)?,
        NomDeFichier::du(liste)?,
        NomDeFichier::du(annexe8)?,
        date_du_releve(jour)
    );
    Ok(Releve::nouveau(quoi, note, Nomenclature { emplois }, 1, false, bilan))
}
