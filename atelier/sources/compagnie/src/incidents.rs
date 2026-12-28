//! Le journal des incidents : ce que le logiciel n'a pas su faire.
//!
//! Le journal des envois (`envois::journal`) note ce qu'un fichier produit est DEVENU ; celui-ci note les
//! moments ou le logiciel s'est arrete, a refuse, ou s'est fait rejeter. Il
//! porte le diagnostic a distance : tout s'ecrit ICI, toujours, et une ligne
//! porte son etat d'envoi (`en-attente`, `depose`, `sans-objet`), c'est tout
//! ce que l'envoi ajoute. `journal/incidents.json` : une liste de lignes (`Ligne`), on
//! n'ajoute qu'a la fin.
//!
//! Quatre natures (`Nature`) ; les deux premieres se
//! regroupent par empreinte, et le meme incident revu dans les dix minutes se
//! compte dans sa ligne (`fois`, `derniere`). UNE LIGNE PORTE DE QUOI DEBOGUER :
//! le detail (la charge de la route, l'etat du mois : une trace, ecrite en texte par la frontiere au moment ou l'incident
//! se note, que le moteur ne relit jamais), la trace, le fil des trois minutes d'avant, les ecritures et la machine
//! (`diagnostic`). RIEN QUI DESIGNE UNE PERSONNE : `noter` passe tout par la frontiere de
//! `diagnostic` (une personne devient sa forme, « salarie n°2 ») puis CAVIARDE
//! ce qui a la forme d'un NIR, d'un IBAN, d'un BIC ou du jeton de session.
//!
//! Ce journal est appele depuis le gestionnaire de plantage : `noter` rend son refus (un disque qui refuse, un journal
//! illisible) a l'appelant, qui le dit sans remplacer l'erreur qu'on cherche a comprendre ; `envoyer` ne leve jamais, son
//! bilan dit ce qui n'a pas marche.
//!
//! Le format sur le disque : `disque::ecriture::ecrire_json`, indent 2.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::diagnostic::{Ecriture, Machine};
use crate::editeur::{Client, ErreurFilet, OrigineDeLIdentite};
use disque::ecriture::ecrire_json;
use socle::echec::R;
use socle::echec::Classe;
use disque::fichiers::dossier_du_code;
use socle::fichiers::CheminRelatif;
use socle::paris::Moment;
use socle::adresse::Url;
use regex::Regex;
use disque::verrou::Verrou;

/// La nature d'un incident.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Nature {
    /// Un defaut du logiciel.
    Logiciel,
    /// Un refus d'usage.
    Refus,
    /// Une DPAE rejetee.
    Dpae,
    /// Une DSN rejetee.
    Dsn,
}

pub const LOGICIEL: Nature = Nature::Logiciel;
pub const REFUS: Nature = Nature::Refus;
pub const DPAE: Nature = Nature::Dpae;
pub const DSN: Nature = Nature::Dsn;

impl socle::liste::ListeFermee for Nature {
    const TOUTES: &'static [Nature] = &[Nature::Logiciel, Nature::Refus, Nature::Dpae, Nature::Dsn];

    fn code(&self) -> socle::echec::R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> socle::echec::R<&'static str> {
        Ok(match self {
            Nature::Logiciel => "Défaut du logiciel",
            Nature::Refus => "Refus",
            Nature::Dpae => "DPAE rejetée",
            Nature::Dsn => "DSN rejetée",
        })
    }
}

impl Nature {
    /// Le nom de la nature, tel qu'il s'ecrit.
    pub fn nom(self) -> &'static str {
        match self {
            Nature::Logiciel => "logiciel",
            Nature::Refus => "refus",
            Nature::Dpae => "dpae",
            Nature::Dsn => "dsn",
        }
    }

    /// Un defaut et un refus se regroupent par empreinte ; un rejet de declaration fait une ligne a lui.
    pub fn se_regroupe(self) -> bool {
        matches!(self, Nature::Logiciel | Nature::Refus)
    }
}

/// Ou en est l'envoi d'une ligne chez l'editeur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EtatEnvoi {
    EnAttente,
    Depose,
    SansObjet,
}

pub const EN_ATTENTE: EtatEnvoi = EtatEnvoi::EnAttente;
pub const DEPOSE: EtatEnvoi = EtatEnvoi::Depose;
pub const SANS_OBJET: EtatEnvoi = EtatEnvoi::SansObjet;

/// L'envoi d'une ligne : son etat, et quand elle est partie.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envoi {
    pub etat: EtatEnvoi,
    #[serde(with = "socle::paris::ecrit::seconde::option")]
    pub quand: Option<Moment>,
}

/// UNE LIGNE DU JOURNAL DES INCIDENTS, telle qu'elle s'ecrit.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ligne {
    pub quoi: Nature,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: Moment,
    /// La version du logiciel ; vide quand `VERSION` ne se lisait pas (`version`).
    pub version: Option<crate::maj::VersionDuLogiciel>,
    pub empreinte: CleDIncident,
    pub ou: String,
    pub genre: String,
    pub resume: String,
    /// La trace de ce que l'incident portait (la charge de la route, l'etat du mois), ecrite par la frontiere.
    pub detail: String,
    pub trace: Option<String>,
    pub caviarde: Vec<EtiquetteDeCaviardage>,
    /// Combien de fois il a ete vu, et la derniere.
    pub fois: u64,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub derniere: Moment,
    pub fil: Vec<String>,
    pub ecritures: Vec<Ecriture>,
    pub machine_detail: Machine,
    pub envoi: Envoi,
    /// Revu apres son depart, dans le delai d'un doublon compte depuis ce depart (`noter`) : ce que le poste a compte
    /// depuis. `fois` et `derniere` restent ce qui est parti. Absent tant qu'il n'a pas ete revu, et sur une ligne ecrite
    /// avant que cette case existe (ses `fois` disent alors tout ce qui a ete compte, parti ou non).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depuis_le_depart: Option<DepuisLeDepart>,
}

/// CE QU'UN INCIDENT DEJA PARTI A ETE REVU SUR LE POSTE (`Ligne::depuis_le_depart`) : combien de fois, et la derniere.
/// Cela ne part pas : l'editeur a recu la ligne telle qu'elle etait a son depart.
///
/// Ce qu'un incident déjà parti a été revu sur le poste depuis son départ, dans le délai d'un doublon compté depuis ce
/// départ : combien de fois, la dernière) : cela ne part pas, la ligne garde ce qui est parti ; ce que `noter` a fait
/// d'un incident (sa ligne, neuve ou comptée sur une ligne déjà là : seule une ligne neuve fait partir quelque chose.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepuisLeDepart {
    pub fois: u64,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub derniere: Moment,
}

/// CE QUE `noter` A FAIT D'UN INCIDENT : sa ligne, et si elle est neuve (`neuve`) ou s'il s'est compte sur une ligne
/// deja la (un doublon, `DOUBLON`). Seule une ligne neuve a quelque chose a faire partir.
#[derive(Debug, Clone)]
pub struct Notee {
    pub ligne: Ligne,
    pub neuve: bool,
}

/// Au-dela, on tronque : une trace d'exception peut faire des pages.
const TRACE_MAX: usize = 4000;
const TEXTE_MAX: usize = 600;
const JS_PILE_MAX: usize = 2000;

/// La borne du serveur ; `MAX_PAR_PASSAGE` : au-dela, le
/// passage suivant reprend.
const LOT: usize = 20;
const MAX_PAR_PASSAGE: usize = 200;
/// Un lot, en octets de JSON : le serveur doit en admettre davantage (la limite du corps d'un rapport, 1 Mio, `infra/filet/`
/// du site).
const LOT_OCTETS: usize = 400_000;

/// L'identite du poste chez l'editeur, sous la racine de la compagnie.
pub const DIAGNOSTIC: CheminRelatif = CheminRelatif::du_moteur("config/diagnostic.json");
/// Le journal des incidents, sous la racine de la compagnie.
pub const INCIDENTS: CheminRelatif = CheminRelatif::du_moteur("journal/incidents.json");
const FICHIER_EDITEUR: &str = "EDITEUR.json";

// ------------------------------------------------------------------- les motifs

/// CE QUE LE CAVIARDAGE A RETIRE d'un texte : son etiquette (`[NIR]` ici, `<NIR>` dans le texte d'un bulletin que
/// l'import caviarde, `import::caviardage`), jamais ce que c'etait. Une liste du logiciel : les dix de l'import (le nom,
/// le prenom, le NIR, la date de naissance, l'adresse, le numero Conges Spectacles, le courriel, le telephone, l'IBAN, le
/// code salarie) et, pour les incidents, le BIC et le jeton de session. Ecrite par son mot en capitales (le journal des
/// incidents, ce qui part chez l'editeur) ; un autre mot se refuse a la lecture. Elle se trie comme son mot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum EtiquetteDeCaviardage {
    Nom,
    Prenom,
    Nir,
    Naissance,
    Adresse,
    Cs,
    Courriel,
    Tel,
    Iban,
    Code,
    Bic,
    Jeton,
}

impl EtiquetteDeCaviardage {
    /// Toutes, dans l'ordre du resume d'un caviardage (`import::caviardage::Caviarde::resume`).
    pub const TOUTES: [EtiquetteDeCaviardage; 12] = [
        EtiquetteDeCaviardage::Nom,
        EtiquetteDeCaviardage::Prenom,
        EtiquetteDeCaviardage::Nir,
        EtiquetteDeCaviardage::Naissance,
        EtiquetteDeCaviardage::Adresse,
        EtiquetteDeCaviardage::Cs,
        EtiquetteDeCaviardage::Courriel,
        EtiquetteDeCaviardage::Tel,
        EtiquetteDeCaviardage::Iban,
        EtiquetteDeCaviardage::Code,
        EtiquetteDeCaviardage::Bic,
        EtiquetteDeCaviardage::Jeton,
    ];

    /// Son mot, tel que le marqueur et le journal l'ecrivent.
    pub fn texte(self) -> &'static str {
        match self {
            EtiquetteDeCaviardage::Nom => "NOM",
            EtiquetteDeCaviardage::Prenom => "PRENOM",
            EtiquetteDeCaviardage::Nir => "NIR",
            EtiquetteDeCaviardage::Naissance => "NAISSANCE",
            EtiquetteDeCaviardage::Adresse => "ADRESSE",
            EtiquetteDeCaviardage::Cs => "CS",
            EtiquetteDeCaviardage::Courriel => "COURRIEL",
            EtiquetteDeCaviardage::Tel => "TEL",
            EtiquetteDeCaviardage::Iban => "IBAN",
            EtiquetteDeCaviardage::Code => "CODE",
            EtiquetteDeCaviardage::Bic => "BIC",
            EtiquetteDeCaviardage::Jeton => "JETON",
        }
    }

    /// Ce qu'elle dit a la personne, au singulier et au pluriel (« 1 nom », « 3 noms enlevés »).
    pub fn dit(self) -> (&'static str, &'static str) {
        match self {
            EtiquetteDeCaviardage::Nom => ("nom", "noms"),
            EtiquetteDeCaviardage::Prenom => ("prénom", "prénoms"),
            EtiquetteDeCaviardage::Nir => ("NIR", "NIR"),
            EtiquetteDeCaviardage::Naissance => ("date de naissance", "dates de naissance"),
            EtiquetteDeCaviardage::Adresse => ("adresse", "adresses"),
            EtiquetteDeCaviardage::Cs => ("numéro Congés Spectacles", "numéros Congés Spectacles"),
            EtiquetteDeCaviardage::Courriel => ("courriel", "courriels"),
            EtiquetteDeCaviardage::Tel => ("téléphone", "téléphones"),
            EtiquetteDeCaviardage::Iban => ("IBAN", "IBAN"),
            EtiquetteDeCaviardage::Code => ("code salarié", "codes salarié"),
            EtiquetteDeCaviardage::Bic => ("BIC", "BIC"),
            EtiquetteDeCaviardage::Jeton => ("jeton de session", "jetons de session"),
        }
    }
}

impl std::fmt::Display for EtiquetteDeCaviardage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.texte())
    }
}

impl PartialOrd for EtiquetteDeCaviardage {
    fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl Ord for EtiquetteDeCaviardage {
    fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
        self.texte().cmp(autre.texte())
    }
}

impl<'de> Deserialize<'de> for EtiquetteDeCaviardage {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mot = String::deserialize(d)?;
        match EtiquetteDeCaviardage::TOUTES.into_iter().find(|e| e.texte() == mot) {
            Some(e) => Ok(e),
            None => Err(serde::de::Error::custom(format!(
                "Étiquette de caviardage inconnue : {}. Les étiquettes sont {}.",
                socle::fichiers::repr(&mot),
                EtiquetteDeCaviardage::TOUTES.map(EtiquetteDeCaviardage::texte).join(", ")
            ))),
        }
    }
}

/// UN NUMERO DE SECURITE SOCIALE DANS UN TEXTE LIBRE, ce qui part a l'editeur comme ce qui s'importe : 13 chiffres et la
/// cle de deux, avec ou sans espaces ; un mois de naissance inconnu (20 et plus : S21.G00.30.001) ; un departement corse
/// (2A, 2B) ; l'outre-mer (departement a trois chiffres), dont les six chiffres qui suivent les deux premiers se lisent
/// quel que soit leur decoupage. Un Siret colle (14 chiffres) n'y entre pas : la cle est de deux chiffres ou absente.
pub const MOTIF_DU_NIR: &str = r"\b[12][ \u{a0}]?\d{2}[ \u{a0}]?(?:0[1-9]|1[0-2]|[2-9]\d)[ \u{a0}]?(?:\d{2}|2[ABab])(?:[ \u{a0}]?\d){6}(?:[ \u{a0}]?\d{2})?\b";

/// UN IBAN DANS UN TEXTE LIBRE, de tout pays : deux lettres, deux chiffres, puis des groupes de quatre.
pub const MOTIF_DE_L_IBAN: &str = r"\b[A-Z]{2}\d{2}(?:[ \u{a0}]?[A-Z0-9]{4}){2,7}(?:[ \u{a0}]?[A-Z0-9]{1,3})?\b";

fn motifs_a_caviarder() -> &'static [(Regex, EtiquetteDeCaviardage)] {
    static M: OnceLock<Vec<(Regex, EtiquetteDeCaviardage)>> = OnceLock::new();
    M.get_or_init(|| {
        vec![
            (motif(MOTIF_DU_NIR), EtiquetteDeCaviardage::Nir),
            (motif(MOTIF_DE_L_IBAN), EtiquetteDeCaviardage::Iban),
            (motif(r"\b[A-Z]{4}FR[A-Z0-9]{2}[0-9][A-Z0-9]{0,2}\b"), EtiquetteDeCaviardage::Bic),
            // Le jeton de session de l'interface : le secret du serveur local.
            (motif(r#"(?i)(jeton=)[^&\s\"'\\]+"#), EtiquetteDeCaviardage::Jeton),
        ]
    })
}

/// Les motifs sont ecrits ici, une fois : un motif faux est un defaut du programme.
fn motif(source: &str) -> Regex {
    Regex::new(source).expect("motif du journal des incidents")
}

/// Le chemin jusqu'au dossier du logiciel . `regex` ne
/// connait pas `(?=...)` : le dossier qui suit est capture (groupe 1), et la
/// recherche suivante repart de lui, comme apres une anticipation.
fn motif_chemin() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    M.get_or_init(|| {
        motif(r#"(?:\b[A-Za-z]:)?[\\/][^"'\n<>|;]*?[\\/]((?:logiciel|atelier|moteur|prive|prive-dev|fictives|demo|Lib|lib|site-packages)[\\/])"#)
    })
}

fn motif_adresse() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    M.get_or_init(|| motif(r#"[^\s<>()\[\]"',;:]+@[^\s<>()\[\]"',;:]+\.[A-Za-z]{2,}"#))
}

pub(crate) fn motif_maison() -> &'static Regex {
    static M: OnceLock<Regex> = OnceLock::new();
    M.get_or_init(|| motif(r#"(?i)([A-Z]:\\+Users\\+|/home/|/Users/)[^\\/"'\s]+"#))
}

/// Chaque chemin jusqu'au dossier du logiciel devient `…/` ; le dossier lui-meme reste et la recherche repart de lui.
fn sans_chemin(s: &str) -> String {
    let re = motif_chemin();
    let (mut out, mut dernier, mut pos) = (String::new(), 0, 0);
    while let Some(c) = re.captures_at(s, pos) {
        let debut = c.get(0).expect("une capture a toujours son groupe 0").start();
        let suite = c.get(1).expect("le groupe 1 du motif n'est pas facultatif").start();
        out.push_str(&s[dernier..debut]);
        out.push_str("…/");
        dernier = suite;
        pos = suite;
    }
    out.push_str(&s[dernier..]);
    out
}

// ---------------------------------------------------------------------- le chemin

/// Ou vit le journal. `PUPPETPAIE_INCIDENTS` le deplace
/// (les essais).
pub fn chemin(racine: &Path) -> PathBuf {
    match std::env::var_os("PUPPETPAIE_INCIDENTS") {
        Some(autre) if !autre.is_empty() => PathBuf::from(autre).join("incidents.json"),
        Some(_) | None => INCIDENTS.dans(racine),
    }
}

/// `s[:n]` sur des points de code.
fn tete(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

// -------------------------------------------------------------------- caviardage

/// Le texte nettoye, et ce qui a ete trouve. Le
/// marqueur dit CE QUI a ete retire (`[NIR]`), pas ce que c'etait.
pub fn caviarder(texte: &str) -> (String, Vec<EtiquetteDeCaviardage>) {
    let mut s = texte.to_string();
    let mut trouve = Vec::new();
    for (motif, quoi) in motifs_a_caviarder() {
        let n = motif.find_iter(&s).count();
        if n > 0 {
            s = motif.replace_all(&s, format!("[{}]", quoi).as_str()).into_owned();
        }
        for _ in 0..n {
            trouve.push(*quoi);
        }
    }
    (s, trouve)
}

/// Un texte caviarde puis coupe a `limite` points de code ; ce que le caviardage a trouve s'ajoute a `trouve`.
fn nettoyer(s: &str, trouve: &mut Vec<EtiquetteDeCaviardage>, limite: usize) -> String {
    let (propre, vus) = caviarder(s);
    trouve.extend(vus);
    tete(&propre, limite)
}

/// LA CLE D'UN INCIDENT : ce qui fait que deux incidents sont le meme (la nature, l'endroit, le genre), les douze
/// premiers hexadecimaux minuscules du SHA-256 de `nature|ou|quoi`. Ce n'est pas une empreinte d'un contenu
/// (`socle::fichiers::Empreinte`) : la forme que son seul ecrivain fait (`empreinte`), lue strictement ; elle s'ecrit
/// et se lit par son texte.
///
/// Clé d'incident : ce qui fait que deux incidents sont le même : la nature, l'endroit, le genre. Les douze premiers
/// hexadécimaux minuscules du SHA-256 de `nature|ou|quoi`, que seul `incidents::empreinte` fait, lue strictement ; pas
/// une `Empreinte`. Que portent une ligne du journal des incidents, un paquet, ce qui part chez l'éditeur, les clés
/// reçues et écartées que le serveur du filet rend.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CleDIncident(String);

impl CleDIncident {
    /// La cle ecrite `texte` ; refus si elle n'en a pas la forme.
    pub fn lire(texte: &str) -> R<CleDIncident> {
        let forme = texte.len() == 12 && texte.bytes().all(|o| o.is_ascii_digit() || (b'a'..=b'f').contains(&o));
        if !forme {
            return Err(socle::refus!("Clé d'incident {} : elle s'écrit en douze chiffres hexadécimaux minuscules.", socle::fichiers::repr(texte)));
        }
        Ok(CleDIncident(texte.to_string()))
    }

    /// La cle telle qu'ecrite.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CleDIncident {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CleDIncident {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<CleDIncident> {
        CleDIncident::lire(&s)
    }
}

impl From<CleDIncident> for String {
    fn from(c: CleDIncident) -> String {
        c.0
    }
}

/// Ce qui fait que deux incidents sont LE MEME -- la
/// nature, l'endroit et le genre, pas le message.
pub fn empreinte(nature: Nature, ou: &str, quoi: &str) -> CleDIncident {
    use sha2::{Digest, Sha256};
    let graine = format!("{}|{}|{}", nature.nom(), ou, quoi);
    let h = Sha256::digest(graine.as_bytes());
    CleDIncident(h.iter().take(6).map(|o| format!("{:02x}", o)).collect())
}

// ------------------------------------------------------------------------ ecrire

/// La version du logiciel que porte un incident (`maj::courante`, a cote du code) ; vide quand elle ne se lit pas : un
/// incident se note toujours, et la raison va au fil du moteur.
pub fn version() -> Option<crate::maj::VersionDuLogiciel> {
    match crate::maj::courante(&dossier_du_code().join("..")) {
        Ok(v) => Some(v),
        Err(e) => {
            crate::diagnostic::noter_moteur(&format!("VERSION ne se lit pas : {}", e.phrase));
            None
        }
    }
}

/// Ce que `noter` recoit. `detail` est la forme de ce que l'incident porte (la charge de la route, l'etat du mois) : il
/// s'ecrit en texte, a travers la frontiere (`diagnostic::en_forme`).
pub struct Note<'a, D: Serialize> {
    pub nature: Nature,
    pub resume: &'a str,
    /// L'endroit : « calcul.rs:614 », « depot-dsn », « fiche/nir ».
    pub ou: &'a str,
    /// Le genre : le type d'exception, le code de controle, le motif du refus.
    pub quoi: &'a str,
    pub detail: D,
    pub trace: Option<&'a str>,
    /// Sans le fil des trois minutes d'avant ni les ecritures : un rapport qui ne vient d'aucun geste a deboguer, et dont
    /// les charges de routes (des saisies, leurs montants) n'ont rien a faire chez l'editeur.
    pub sans_contexte: bool,
}

/// Les lignes du journal : aucune sans journal ; un journal qui ne se lit pas se refuse.
fn lignes(p: &Path) -> R<Vec<Ligne>> {
    if !p.is_file() {
        return Ok(Vec::new());
    }
    Ok(disque::forme::lire_fichier(p, "Le journal des incidents ne se lit pas.")?)
}

fn ecrire_lignes(p: &Path, toutes: &[Ligne]) -> R<()> {
    ecrire_json(p, toutes, 2).map_err(|e| e.reclasser(Classe::Disque))
}

/// `noter` : ajoute une ligne, ou compte un doublon sur la sienne, et dit laquelle (`Notee`) ; `None` quand rien n'est a
/// noter (les faux envois d'une fictive).
pub fn noter<D: Serialize>(racine: &Path, n: &Note<D>) -> R<Option<Notee>> {
    if (n.nature == DPAE || n.nature == DSN) && crate::demo::branchement(racine)?.joue() {
        // LES FAUX ENVOIS NE SONT PAS DES INCIDENTS : une fictive joue ses depots.
        return Ok(None);
    }
    let mut trouve = Vec::new();
    // LA FRONTIERE (`diagnostic`) : un message peut nommer un salarie ; il devient son numero, puis le caviardage. L'alarme
    // (`caviarde`) se leve sur ce qui est ARRIVE : ce que la frontiere a deja remplace se dit quand meme.
    // Ce qui dit a la personne qu'elle n'a rien a corriger ne dit rien a l'editeur, et l'ecran des incidents montre ces lignes :
    // il ne montre pas une faute de plus (`routes::faute`).
    let texte = |s: &str, limite: usize, trouve: &mut Vec<EtiquetteDeCaviardage>| {
        let s = &socle::echec::sans_la_fin_du_logiciel(s);
        nettoyer(s, trouve, limite);
        nettoyer(&crate::diagnostic::texte_en_forme(Some(racine), s, limite), trouve, limite + 40)
    };
    let ou = texte(n.ou, 200, &mut trouve);
    let genre = texte(n.quoi, 200, &mut trouve);
    let resume = texte(n.resume, TEXTE_MAX, &mut trouve);
    nettoyer(&socle::ecriture::json_en_ligne(&n.detail), &mut trouve, usize::MAX);
    let detail = nettoyer(&socle::echec::sans_la_fin_du_logiciel(&crate::diagnostic::en_forme(Some(racine), &n.detail)), &mut trouve, usize::MAX);
    let trace = match n.trace {
        Some(t) if !t.is_empty() => Some(texte(t, TRACE_MAX, &mut trouve)),
        Some(_) | None => None,
    };
    trouve.sort_unstable();
    trouve.dedup();
    let quand = socle::temps::secondes().a_la_seconde();
    let empreinte = empreinte(n.nature, n.ou, n.quoi);
    // Lire, ajouter, reecrire : une marche (`socle::marche::faire`, qui s'imbrique dans celle d'une route), pour que deux
    // fils de ce processus qui notent en meme temps ne perdent pas une ligne.
    socle::marche::faire(|| ajouter(racine, n, quand, empreinte, ou, genre, resume, detail, trace, trouve))
}

/// La part de `noter` qui lit et reecrit le journal, sous la marche.
#[allow(clippy::too_many_arguments)]
fn ajouter<D: Serialize>(
    racine: &Path,
    n: &Note<D>,
    quand: Moment,
    empreinte: CleDIncident,
    ou: String,
    genre: String,
    resume: String,
    detail: String,
    trace: Option<String>,
    trouve: Vec<EtiquetteDeCaviardage>,
) -> R<Option<Notee>> {
    let p = chemin(racine);
    let mut toutes = lignes(&p)?;
    // LES DOUBLONS : le meme incident (meme empreinte, meme resume) ne fait pas une ligne de plus dans le delai d'un
    // doublon : un incident part des qu'il se note (`routes::filet::faire_partir_les_incidents`), et dix clics sur un geste
    // refuse ne font pas dix envois. Sur une ligne qui attend, il se compte (`fois`, `derniere`), et le delai court depuis
    // la derniere fois. Sur une ligne partie, ce qui est parti ne change plus : il se compte a part
    // (`depuis_le_depart`), et le delai court depuis son depart ; passe ce delai, il ouvre une ligne neuve, qui partira.
    // La ligne garde le fil et la machine de la premiere fois : ce qui a mene au refus.
    let debut = toutes.len().saturating_sub(50);
    let mut doublon = None;
    for (i, l) in toutes.iter().enumerate().skip(debut).rev() {
        // Une ligne partie qui ne dit pas quand (l'ancienne forme de l'envoi) compte depuis le jour ou elle s'est notee,
        // qui precede son depart.
        let depuis = match (l.envoi.etat == DEPOSE, l.envoi.quand) {
            (true, Some(parti)) => parti,
            (true, None) => l.quand,
            (false, _) => l.derniere,
        };
        if l.empreinte == empreinte && l.resume == resume && quand.depuis(depuis).is_some_and(|d| d < DOUBLON) {
            doublon = Some(i);
            break;
        }
    }
    if let Some(i) = doublon {
        let l = &mut toutes[i];
        if l.envoi.etat == DEPOSE {
            let fois = match &l.depuis_le_depart {
                Some(d) => d.fois + 1,
                None => 1,
            };
            l.depuis_le_depart = Some(DepuisLeDepart { fois, derniere: quand });
        } else {
            l.fois += 1;
            l.derniere = quand;
        }
        let ligne = l.clone();
        ecrire_lignes(&p, &toutes)?;
        return Ok(Some(Notee { ligne, neuve: false }));
    }
    let maintenant = socle::temps::maintenant_ms();
    let (fil, ecritures) = if n.sans_contexte {
        (Vec::new(), Vec::new())
    } else {
        let fil = crate::diagnostic::fil(maintenant);
        (fil[fil.len().saturating_sub(FIL_PAR_INCIDENT)..].to_vec(), crate::diagnostic::ecritures(maintenant, ECRITURES_PAR_INCIDENT))
    };
    let ligne = Ligne {
        quoi: n.nature,
        quand: quand.clone(),
        version: version(),
        empreinte,
        ou,
        genre,
        resume,
        detail,
        trace,
        caviarde: trouve,
        fois: 1,
        derniere: quand,
        fil,
        ecritures,
        machine_detail: crate::diagnostic::machine(racine),
        envoi: Envoi { etat: EN_ATTENTE, quand: None },
        depuis_le_depart: None,
    };
    toutes.push(ligne.clone());
    ecrire_lignes(&p, &toutes)?;
    Ok(Some(Notee { ligne, neuve: true }))
}

/// Note les incidents qu'un rattachement des retours a releves (`envois::etats::AvecIncidents`), meme quand il s'est
/// arrete sur une erreur, et les pieces qu'il n'a pas lues (`noter_retour_illisible`), puis rend son resultat. Un incident
/// qui ne s'ecrit pas se refuse.
pub fn noter_ceux_des_retours<T>(racine: &Path, r: envois::etats::AvecIncidents<T>) -> R<T> {
    for i in &r.incidents {
        let canal = match i.canal {
            envois::releve_retours::CanalDesRetours::Dsn => DSN,
            envois::releve_retours::CanalDesRetours::Dpae => DPAE,
        };
        noter(racine, &Note { nature: canal, ou: &i.ou, quoi: &i.quoi, resume: &i.resume, detail: &i.detail, trace: None, sans_contexte: false })?;
    }
    for p in &r.illisibles {
        noter_retour_illisible(racine, p)?;
    }
    r.resultat
}

/// UN RETOUR D'ORGANISME QUE SON LECTEUR NE LIT PAS : une piece de la norme qui n'est pas celle que ses textes decrivent
/// (le guide de l'API DSN, la specification des retours). L'editeur le sait par le journal des incidents, a l'endroit
/// `retour-<nature>/<archive>`, avec ce que le lecteur en a dit (le resume), pour lui apprendre a la lire ; la compagnie
/// n'en voit rien. La piece reste a sa place et se relit a chaque releve : elle se note UNE FOIS PAR ARCHIVE (l'endroit
/// la nomme, l'empreinte la reconnait dans le journal, envoye ou non). La seule facon de le noter, quelle que soit la
/// nature.
pub fn noter_retour_illisible(racine: &Path, p: &envois::retours::PieceIllisible) -> R<()> {
    let ou = format!("retour-{}/{}", p.nature, p.archive);
    let quoi = p.echec.classe_notee();
    if lignes(&chemin(racine))?.iter().any(|l| l.empreinte == empreinte(LOGICIEL, &ou, quoi)) {
        return Ok(());
    }
    noter(racine, &Note { nature: LOGICIEL, ou: &ou, quoi, resume: &p.echec.phrase, detail: &p.echec.a_part, trace: None, sans_contexte: true }).map(|_| ())
}

/// UN RETOUR QUE L'ORGANISME A RETIRE : son telechargement a rendu HTTP 410 (guide de l'API DSN v6.9, § 9.1.7 « Codes
/// HTTP standard », `atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.9-20260904.txt`,
/// l. 5413-5416 : « 410 : Gone. Ce cas de figure peut concerner le téléchargement des certains CRM afin d'indiquer que la
/// ressource n'est plus disponible »), ou un retour a reprendre que le SI DSN ne sert plus (publie depuis plus de trois
/// mois, § 8.2, `envois::releve_retours::hors_de_l_horizon`). Le releve le note vu ; l'editeur le sait par le journal des incidents, a l'endroit
/// `retour-<nature>/<url>`, une fois (l'empreinte le reconnait). L'adresse de telechargement est ce qui identifie le
/// retour (§ 3.4.4, l. 1756-1771 : l'identifiant n'est la « que pour rétrocompatibilité ») ; il n'a pas d'archive. La
/// compagnie n'en voit rien.
pub fn noter_retour_retire(racine: &Path, nature: envois::retours::NatureDuRetour, url: &socle::adresse::Url, echec: &socle::echec::Echec) -> R<()> {
    let ou = format!("retour-{}/{}", nature, url.texte());
    let quoi = echec.classe_notee();
    if lignes(&chemin(racine))?.iter().any(|l| l.empreinte == empreinte(LOGICIEL, &ou, quoi)) {
        return Ok(());
    }
    noter(racine, &Note { nature: LOGICIEL, ou: &ou, quoi, resume: &echec.phrase, detail: &echec.a_part, trace: None, sans_contexte: true }).map(|_| ())
}

/// Le meme incident revu dans ce delai se compte dans sa ligne (`noter`).
const DOUBLON: std::time::Duration = std::time::Duration::from_secs(600);
/// Les dernieres lignes du fil qu'un incident emporte.
const FIL_PAR_INCIDENT: usize = 100;
/// Les dernieres ecritures (charges entieres) de la page qu'un incident emporte : de quoi le rejouer.
const ECRITURES_PAR_INCIDENT: usize = 3;

/// LA NATURE D'UN REFUS D'APRES SA CLASSE. Seul ce qui dit un defaut part comme une panne (`LOGICIEL`) : le logiciel
/// arrete sur la route, le disque, un fichier ou une reponse que le moteur ne sait pas lire, un calcul ou une forme qu'il
/// ne sait pas faire, un organisme ou le filet qui refusent ce qu'il a fabrique. Tout le reste est un refus d'usage
/// (`REFUS`) : ce que la compagnie n'a pas dit ou ne peut pas faire ici, un coffre ferme, le reseau coupe ; un refus sans
/// classe aussi, le refus ordinaire du metier (une carte sans metier). Chaque classe est rangee ici, sans cas par
/// defaut : une classe neuve ne compile pas tant qu'elle ne l'est pas.
pub fn nature_de(classe: Option<Classe>) -> Nature {
    let Some(classe) = classe else { return REFUS };
    match classe {
        Classe::Refuse
        | Classe::Manque
        | Classe::TauxAtmpAbsent
        | Classe::EffectifAbsent
        | Classe::Illisible
        | Classe::FichierAbsent
        | Classe::Reseau
        | Classe::DelaiDepasse
        | Classe::Coffre
        | Classe::Google
        | Classe::PreuveInsuffisante
        | Classe::SaisieIncomplete
        | Classe::CaseExigee
        | Classe::AucunDocument
        | Classe::FicheRefusee
        | Classe::ValeurARedire
        | Classe::DsnDejaDeposee
        | Classe::RepetitionManquante
        | Classe::ModificationNonDeclarable
        | Classe::MoisNonRegularisable
        | Classe::FabriqueRefus
        | Classe::VersionExigee
        | Classe::DsnDeLAncienLogiciel
        | Classe::CompteursVerrouilles
        | Classe::AmorcageImpossible
        | Classe::ActeReelRefuse
        | Classe::ModeleIncomplet
        | Classe::EnvoiDeDemo
        | Classe::CopieDeDeveloppement
        | Classe::AbsentDuNavigateur
        | Classe::BoiteAbsente
        | Classe::SortieAbsente
        | Classe::OrdreTropPetit
        | Classe::AnnuleRemplaceHorsDelai
        | Classe::ExerciceClos
        | Classe::SauvegardeAmbigue
        | Classe::SauvegardeAbsente
        | Classe::DossierNonVide
        | Classe::EngagementEnSaisie
        | Classe::NonAutorise => REFUS,
        Classe::BaremeSansValeur
        | Classe::ChapitreARecalculer
        | Classe::PaiePartieIllisible
        | Classe::MalFormee
        | Classe::FormeNonPortee
        | Classe::CalculImpossible
        | Classe::Disque
        | Classe::Abime
        | Classe::XmlIllisible
        | Classe::ArchiveIllisible
        | Classe::ArchiveNonLue
        | Classe::CoffreIllisible
        | Classe::Organisme
        | Classe::DepotRefuse
        | Classe::Courriel
        | Classe::CourrielAvecAvertissement
        | Classe::Filet
        | Classe::HorsDeLaVersion
        | Classe::DefautDuLogiciel
        | Classe::RouteInconnue
        | Classe::DemandeIllisible
        | Classe::RequeteRefusee => LOGICIEL,
    }
}

/// `depuis_exception` : note un refus (sa classe, l'endroit, sa trace).
/// `nature` absente : elle se deduit de la classe. Les copies de developpement ne
/// notent rien (« rien ne part d'ici », le moteur tient sa porte).
pub fn depuis_exception<D: Serialize>(racine: &Path, classe: Option<Classe>, message: &str, nature: Option<Nature>, ou: &str, detail: D, trace: Option<&str>) -> R<Option<Notee>> {
    if matches!(classe, Some(Classe::CopieDeDeveloppement | Classe::AbsentDuNavigateur | Classe::EnvoiDeDemo)) {
        return Ok(None);
    }
    let nature = match nature {
        Some(n) => n,
        None => nature_de(classe),
    };
    let classe = socle::echec::classe_notee(classe);
    noter(
        racine,
        &Note {
            nature,
            ou: if ou.is_empty() { "(endroit inconnu)" } else { ou },
            quoi: classe,
            resume: &format!("{}: {}", classe, message),
            detail,
            trace,
            sans_contexte: false,
        },
    )
}

/// « http://hote:7331/interface.js?v=3 » -> « interface.js ».
/// L'hote et le port varient ; la requete porte le jeton, elle ne se garde jamais.
fn fichier_court(source: &str) -> String {
    let s = match source.split_once('?') {
        Some((avant, _)) => avant,
        None => source,
    };
    let s = match s.split_once('#') {
        Some((avant, _)) => avant,
        None => s,
    };
    let s = s.trim_end_matches('/');
    let s = match s.rsplit_once('/') {
        Some((_, nom)) => nom,
        None => s,
    };
    tete(s, 80)
}

/// CE QUE LA PAGE A VU CASSER (`noterIncident`, js/tuyau.js) : ce qu'une erreur, un rejet ou une ressource absente de la
/// page dit. La page dit toujours le genre, le message, le canal et l'ecran ; le fichier et la ligne, quand elle les
/// sait ; une ressource absente n'a ni pile ni colonne.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RapportNavigateur {
    pub genre: String,
    pub message: String,
    pub fichier: Option<String>,
    pub ligne: Option<u64>,
    pub colonne: Option<u64>,
    pub pile: Option<String>,
    pub canal: CanalDeLaPage,
    pub ou_dans_la_page: String,
}

/// LE CANAL D'UN INCIDENT DE LA PAGE : par ou la page l'a vu casser (`noterIncident`, js/tuyau.js) -- une erreur, une
/// promesse rejetee, une ressource absente. Il s'ecrit par son nom, en minuscules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CanalDeLaPage {
    Erreur,
    Promesse,
    Ressource,
}

/// LES CANAUX SONT UNE LISTE QU'UNE CHARGE NOMME (`canal`), par leur nom.
impl socle::liste::ListeFermee for CanalDeLaPage {
    const TOUTES: &'static [CanalDeLaPage] = &[CanalDeLaPage::Erreur, CanalDeLaPage::Promesse, CanalDeLaPage::Ressource];

    fn code(&self) -> socle::echec::R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> socle::echec::R<&'static str> {
        Ok(match self {
            CanalDeLaPage::Erreur => "Une erreur",
            CanalDeLaPage::Promesse => "Une promesse rejetée",
            CanalDeLaPage::Ressource => "Une ressource absente",
        })
    }
}

/// Ce que porte un incident de la page.
#[derive(Serialize)]
struct DetailDeLaPage {
    face: &'static str,
    canal: CanalDeLaPage,
    #[serde(skip_serializing_if = "Option::is_none")]
    colonne: Option<u64>,
    ou_dans_la_page: String,
}

/// `depuis_navigateur` : note ce qui a casse dans l'interface. La page n'envoie
/// que ce qu'elle a vu ; la nature, l'endroit qui regroupe et le caviardage se
/// decident ICI. La nature est TOUJOURS `logiciel`. Un endroit que la page ne sait pas (sans fichier, sans ligne)
/// s'ecrit « interface » ; un fichier sans ligne, son seul nom.
pub fn depuis_navigateur(racine: &Path, rapport: &RapportNavigateur) -> R<Option<Notee>> {
    let genre = tete(&rapport.genre, 80);
    let fichier = match rapport.fichier.as_deref().map(fichier_court) {
        Some(f) if !f.is_empty() => f,
        _ => "interface".to_string(),
    };
    let ou = match rapport.ligne {
        Some(l) => format!("{}:{}", fichier, l),
        None => fichier,
    };
    let detail = DetailDeLaPage { face: "interface", canal: rapport.canal, colonne: rapport.colonne, ou_dans_la_page: tete(&rapport.ou_dans_la_page, 120) };
    let resume = format!("{}: {}", genre, rapport.message);
    let trace = rapport.pile.as_deref().filter(|p| !p.is_empty()).map(|p| tete(p, JS_PILE_MAX));
    noter(racine, &Note { nature: LOGICIEL, ou: &ou, quoi: &genre, resume: &resume, detail, trace: trace.as_deref(), sans_contexte: false })
}

// ------------------------------------------------------------------------- lire

/// `lire` : les lignes, les plus recentes en dernier.
pub fn lire(racine: &Path) -> R<Vec<Ligne>> {
    lignes(&chemin(racine))
}

/// Les lignes qui attendent de partir chez l'editeur.
fn en_attente(racine: &Path) -> R<Vec<Ligne>> {
    Ok(lire(racine)?.into_iter().filter(|l| l.envoi.etat == EN_ATTENTE).collect())
}

/// Le genre de l'incident d'une fenêtre qui s'est arrêtée sans se fermer (`crate::fermeture`).
pub const FERMETURE_INATTENDUE: &str = "FermetureInattendue";

/// Un incident GRAVE : le logiciel s'est fermé tout seul, ou un calcul y tournait en rond (`socle::pile`).
fn est_grave(l: &Ligne) -> bool {
    l.genre == FERMETURE_INATTENDUE || socle::pile::dit_une_ronde(&l.resume)
}

/// DES INCIDENTS GRAVES ATTENDENT-ILS UN OUI ? Quand l'envoi est coupé, rien ne part sans un clic : l'accueil le demande
/// (`routes::accueil`), une fois par incident. Envoi coché, ils partent seuls ; illisible, l'écran « Ce qui part » le dit.
pub fn graves_a_proposer(racine: &Path) -> R<bool> {
    if !chemin(racine).is_file() || lire_config(racine)?.envoi_lu() != Some(false) {
        return Ok(false);
    }
    Ok(en_attente(racine)?.iter().any(est_grave))
}

/// La personne ne veut pas envoyer les incidents graves qui attendent : ils restent sur le poste, et ne se proposent plus.
pub fn garder_les_graves(racine: &Path) -> R<()> {
    socle::marche::faire(|| {
        let p = chemin(racine);
        let mut toutes = lignes(&p)?;
        for l in toutes.iter_mut().filter(|l| l.envoi.etat == EN_ATTENTE && est_grave(l)) {
            l.envoi = Envoi { etat: SANS_OBJET, quand: None };
        }
        ecrire_lignes(&p, &toutes)
    })
}

/// `oublier` : vide le journal. Rend le nombre retire.
/// Un journal qui ne se lit pas s'efface aussi : c'est le journal des incidents du poste, pas une donnee de la compagnie,
/// et tant qu'il ne se lit pas, aucun incident ne s'y note. Le nombre retire est alors inconnu (`None`).
pub fn oublier(racine: &Path) -> R<Option<usize>> {
    let p = chemin(racine);
    let n = match lignes(&p) {
        Ok(l) => Some(l.len()),
        Err(e) if e.classe == Some(Classe::Abime) => None,
        Err(e) => return Err(e),
    };
    ecrire_lignes(&p, &[])?;
    Ok(n)
}

// -------------------------------------------------------- ce qui part chez l'editeur

/// Ni le chemin du dossier de l'utilisateur (qui porte son nom de session), ni une adresse courriel ; puis la frontiere
/// encore, au depart (`diagnostic::texte_repasse`) : une ligne notee avant qu'un salarie entre dans les fiches ne part
/// pas avec son nom.
fn pour_texte(racine: &Path, s: &str) -> String {
    let s = sans_chemin(s);
    let s = motif_maison().replace_all(&s, "${1}[session]");
    let s = motif_adresse().replace_all(&s, "[adresse]");
    crate::diagnostic::texte_repasse(Some(racine), &s)
}

/// UN INCIDENT TEL QU'IL PART CHEZ L'EDITEUR (`POST /rapport`, `_ligne_de_rapport` du serveur) : la ligne moins son etat
/// d'envoi, plus la machine qui l'envoie en une ligne ; chaque texte repasse (`pour_texte`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PourLEditeur {
    pub quoi: Nature,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: Moment,
    pub version: Option<crate::maj::VersionDuLogiciel>,
    pub empreinte: CleDIncident,
    pub ou: String,
    pub genre: String,
    pub resume: String,
    pub detail: String,
    pub trace: Option<String>,
    pub caviarde: Vec<EtiquetteDeCaviardage>,
    pub machine: String,
    pub fois: u64,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub derniere: Moment,
    pub fil: Vec<String>,
    pub ecritures: Vec<Ecriture>,
    pub machine_detail: Machine,
}

/// `pour_l_editeur` : ce qui part d'une ligne.
pub fn pour_l_editeur(racine: &Path, l: &Ligne) -> PourLEditeur {
    let t = |s: &str| pour_texte(racine, s);
    let m = &l.machine_detail;
    let page = m.page.clone().map(|p| crate::diagnostic::PageDite {
        ecran: t(&p.ecran),
        fenetre: t(&p.fenetre),
        langue: t(&p.langue),
        langues: t(&p.langues),
        fuseau: t(&p.fuseau),
        agent: t(&p.agent),
        ..p
    });
    PourLEditeur {
        quoi: l.quoi,
        quand: l.quand,
        version: l.version.clone(),
        empreinte: l.empreinte.clone(),
        ou: t(&l.ou),
        genre: t(&l.genre),
        resume: t(&l.resume),
        detail: t(&l.detail),
        trace: l.trace.as_deref().map(t),
        caviarde: l.caviarde.clone(),
        machine: machine(),
        fois: l.fois,
        derniere: l.derniere,
        fil: l.fil.iter().map(|x| t(x)).collect(),
        ecritures: l.ecritures.iter().map(|e| Ecriture { il_y_a: e.il_y_a.clone(), route: e.route.clone(), charge: t(&e.charge), issue: t(&e.issue) }).collect(),
        machine_detail: Machine {
            systeme: t(&m.systeme),
            chemin: t(&m.chemin),
            mises_a_jour: m.mises_a_jour.iter().map(|x| t(x)).collect(),
            langue_systeme: m.langue_systeme.as_deref().map(t),
            page,
            ..m.clone()
        },
    }
}

/// Un incident qui pese plus qu'un lot entier (une saisie de cent engagements dans ses ecritures) ne resterait jamais
/// sans partir : ses ecritures gardent les 2 000 premiers caracteres de leur charge, puis son fil ses quarante dernieres
/// lignes. Rend sa taille.
fn alleger(c: &mut PourLEditeur) -> usize {
    let taille = |c: &PourLEditeur| socle::ecriture::json_en_ligne(c).len();
    let mut n = taille(c);
    if n > LOT_OCTETS {
        for e in c.ecritures.iter_mut() {
            e.charge = crate::diagnostic::compact(&e.charge, 2_000);
        }
        n = taille(c);
    }
    if n > LOT_OCTETS {
        let debut = c.fil.len().saturating_sub(40);
        c.fil.drain(..debut);
        n = taille(c);
    }
    n
}

/// La machine, en une ligne -- « Linux Ubuntu 24.04 ·
/// x86_64 · moteur Rust » : le systeme, l'architecture et le moteur. Rien qui
/// designe la personne. Pas de virgule : le serveur les
/// regroupe par elle.
pub fn machine() -> String {
    static M: OnceLock<String> = OnceLock::new();
    M.get_or_init(|| {
        let morceaux = [systeme(), architecture(), "moteur Rust".to_string()];
        let m: Vec<String> = morceaux.iter().filter(|m| !m.is_empty()).map(|m| m.replace(',', " ")).collect();
        tete(&m.join(" · "), 120)
    })
    .clone()
}

fn architecture() -> String {
    let a = std::env::consts::ARCH;
    let nom = match (std::env::consts::OS, a) {
        ("windows", "x86_64") => "AMD64",
        ("windows", "aarch64") => "ARM64",
        ("macos", "aarch64") => "arm64",
        (_, a) => a,
    };
    nom.to_string()
}

#[cfg(unix)]
fn systeme() -> String {
    match std::env::consts::OS {
        "macos" => match std::process::Command::new("sw_vers").arg("-productVersion").output() {
            Ok(o) => format!("macOS {}", String::from_utf8_lossy(&o.stdout).trim()),
            Err(e) => format!("macOS (version illisible : {})", e),
        },
        _ => {
            let nomme = match disque::fichiers::texte("/etc/os-release") {
                Ok(t) => t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim().trim_matches('"').to_string())),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => Some(format!("Linux (os-release illisible : {})", e)),
            };
            if let Some(nom) = nomme {
                return nom;
            }
            match disque::fichiers::texte("/proc/sys/kernel/osrelease") {
                Ok(t) => format!("Linux {}", t.trim()),
                Err(e) => format!("Linux (version illisible : {})", e),
            }
        }
    }
}

/// Dans le navigateur (la cible WASI), le systeme est l'onglet : le moteur ne voit ni le systeme du poste ni le
/// navigateur qui le porte.
#[cfg(target_os = "wasi")]
fn systeme() -> String {
    "Navigateur".to_string()
}

#[cfg(windows)]
fn systeme() -> String {
    use std::os::windows::process::CommandExt;
    // Sans console (CREATE_NO_WINDOW) : la route tourne sans console (`api::route`), et `cmd` en ouvrirait une, le temps
    // de dire sa version -- la boite noire qui clignote a l'envoi d'un message.
    match std::process::Command::new("cmd").args(["/C", "ver"]).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).output() {
        Ok(o) => windows_de_ver(&String::from_utf8_lossy(&o.stdout)),
        Err(e) => format!("Windows (version illisible : {})", e),
    }
}

/// Ce que `cmd /C ver` dit du systeme, en « Windows 11 (10.0.22631.4317) ». Le numero est entre crochets, et le mot qui
/// le precede depend de la langue : « [Version 10.0.22631.4317] » en anglais, « [version 10.0.19045.5011] » en
/// francais. On prend
/// donc le nombre pointe entre les crochets, sans lire le mot. Windows 11 garde le « 10.0 » de Windows 10 : c'est le build
/// (le troisieme nombre) qui les distingue, 22000 et plus pour Windows 11. Sans numero lisible, « Windows » seul : le
/// moteur ne devine pas lequel (regle 1).
#[cfg(windows)]
fn windows_de_ver(sortie: &str) -> String {
    let Some((entre, _)) = sortie.split_once('[').and_then(|(_, r)| r.split_once(']')) else { return "Windows".to_string() };
    let numero = |m: &&str| m.contains('.') && m.chars().all(|c| c.is_ascii_digit() || c == '.');
    let Some(version) = entre.split_whitespace().find(numero) else { return "Windows".to_string() };
    match version.split('.').nth(2).map(str::parse::<u32>) {
        Some(Ok(build)) => format!("Windows {} ({})", if build >= 22000 { "11" } else { "10" }, version),
        Some(Err(e)) => format!("Windows ({}, build illisible : {})", version, e),
        None => format!("Windows ({})", version),
    }
}

// -------------------------------------------------------- l'identite du poste et l'interrupteur

/// UNE ANNEE DONT LE NOMBRE DE PAIES EST PARTI (`nombre_de_paies`) : combien, depuis quel poste, quand.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnneeRetenue {
    pub paies: u64,
    pub poste: NumeroDePoste,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub parti_le: Moment,
}

/// `config/diagnostic.json`, TEL QU'IL S'ECRIT : l'interrupteur de l'envoi (`envoi` : absent ou vrai, les incidents
/// partent), l'identite du poste chez l'editeur (`poste`, `cle`, et le `serveur` qui l'a donnee, ou que la compagnie a
/// pose), et les annees dont le nombre de paies est parti (`nombre_de_paies::CLE`). UNE CASE QUI NE SE LIT PLUS (une
/// main, une version d'avant) se garde telle qu'ecrite (`illisibles`) et se reecrit telle quelle : elle ne rend pas les
/// autres illisibles, et l'identite du poste ne se perd jamais. Elle ne dit rien : sa case typee est vide.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ConfigDiagnostic {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envoi: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poste: Option<NumeroDePoste>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "socle::secret::ecrit_option")]
    pub cle: Option<socle::secret::Secret>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serveur: Option<Url>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paies_annuelles: Option<BTreeMap<socle::mois::Annee, AnneeRetenue>>,
    /// Les cases ecrites que leur type ne lit pas, par leur cle, telles qu'ecrites ; leur case typee est vide.
    #[serde(flatten)]
    pub illisibles: BTreeMap<&'static str, socle::forme::ValeurIllisible>,
}

/// Les cles de `config/diagnostic.json`.
const ENVOI: &str = "envoi";
const POSTE: &str = "poste";
const CLE: &str = "cle";
const SERVEUR: &str = "serveur";
const PAIES_ANNUELLES: &str = "paies_annuelles";

/// `config/diagnostic.json` TEL QU'IL SE LIT, case par case (`LueOuIllisible`) : la forme de `ConfigDiagnostic`, chaque
/// case lue ou gardee telle qu'ecrite. Un fichier ecrit avant (sans case illisible) se lit tel quel.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigLue {
    #[serde(default)]
    envoi: socle::forme::LueOuIllisible<Option<bool>>,
    #[serde(default)]
    poste: socle::forme::LueOuIllisible<Option<NumeroDePoste>>,
    #[serde(default)]
    cle: socle::forme::LueOuIllisible<Option<socle::secret::Secret>>,
    #[serde(default)]
    serveur: socle::forme::LueOuIllisible<Option<Url>>,
    #[serde(default)]
    paies_annuelles: socle::forme::LueOuIllisible<Option<BTreeMap<socle::mois::Annee, AnneeRetenue>>>,
}

/// La valeur lue d'une case, ou rien, sa valeur ecrite gardee sous sa cle (`ConfigDiagnostic::illisibles`).
fn case_de<T: Clone>(cle: &'static str, lue: &socle::forme::LueOuIllisible<Option<T>>, illisibles: &mut BTreeMap<&'static str, socle::forme::ValeurIllisible>) -> Option<T> {
    match lue {
        socle::forme::LueOuIllisible::Lue(v) => v.clone(),
        socle::forme::LueOuIllisible::Illisible(v) => {
            illisibles.insert(cle, v.clone());
            None
        }
    }
}

impl ConfigDiagnostic {
    /// L'interrupteur, tel qu'on le lit : `None` quand sa case ne se lit pas ; absent, les incidents partent.
    pub fn envoi_lu(&self) -> Option<bool> {
        (!self.illisibles.contains_key(ENVOI)).then_some(self.envoi != Some(false))
    }

    /// L'identite du poste (`poste`, `cle`, `serveur`) a-t-elle une case qui ne se lit pas ? Alors elle ne se redemande
    /// pas : la nouvelle ecraserait celle que l'editeur connait.
    pub fn identite_illisible(&self) -> bool {
        [POSTE, CLE, SERVEUR].iter().any(|k| self.illisibles.contains_key(k))
    }

    /// Le numero du poste ne se lit-il pas ?
    pub fn poste_illisible(&self) -> bool {
        self.illisibles.contains_key(POSTE)
    }

    /// Les annees parties ne se lisent-elles pas ? Alors aucune ne s'y ajoute : elle remplacerait celles d'avant.
    pub fn paies_annuelles_illisibles(&self) -> bool {
        self.illisibles.contains_key(PAIES_ANNUELLES)
    }
}

/// `config/diagnostic.json` de `racine`, lu une fois par geste par qui en a besoin : rien n'est pose sans le fichier ;
/// une case qui ne se lit pas se garde (`ConfigDiagnostic::illisibles`) ; un fichier qui n'a pas cette forme d'ensemble
/// (pas du JSON, une cle inconnue) est abime (`Classe::Abime`).
pub fn lire_config(racine: &Path) -> R<ConfigDiagnostic> {
    let p = DIAGNOSTIC.dans(racine);
    if !p.is_file() {
        return Ok(ConfigDiagnostic::default());
    }
    let lue = disque::forme::lire_fichier_pose_en_phrase::<ConfigLue>(&p, |_, _| "La configuration du signalement des dysfonctionnements ne se lit pas.".to_string(), |_| None)
        .map_err(|e| if e.classe.is_none() { e.reclasser(Classe::Abime) } else { e })?;
    let mut illisibles = BTreeMap::new();
    Ok(ConfigDiagnostic {
        envoi: case_de(ENVOI, &lue.envoi, &mut illisibles),
        poste: case_de(POSTE, &lue.poste, &mut illisibles),
        cle: case_de(CLE, &lue.cle, &mut illisibles),
        serveur: case_de(SERVEUR, &lue.serveur, &mut illisibles),
        paies_annuelles: case_de(PAIES_ANNUELLES, &lue.paies_annuelles, &mut illisibles),
        illisibles,
    })
}

/// LE NUMERO DE CE POSTE chez l'editeur, tel que `config/diagnostic.json` le garde, dans la compagnie qui porte
/// l'identite du poste (`configuration_de`) ; `c` est celui de `racine`, deja lu. Aucun tant que l'editeur ne l'a pas
/// donne.
pub fn numero_du_poste(racine: &Path, c: &ConfigDiagnostic) -> R<Option<NumeroDePoste>> {
    let Some(reel) = porteur(racine, c)?.2 else { return Ok(c.poste.clone()) };
    if reel.poste_illisible() {
        return Err(socle::echec::erreur(Classe::Abime, socle::mots!("Le numéro de ce poste ne se lit pas dans la configuration du signalement de la vraie compagnie du poste.")));
    }
    Ok(reel.poste)
}

/// Ecrit `config/diagnostic.json` de `racine`.
pub fn ecrire_config(racine: &Path, c: &ConfigDiagnostic) -> R<()> {
    ecrire_json(&DIAGNOSTIC.dans(racine), c, 2).map_err(|e| e.reclasser(Classe::Disque))
}

/// L'ENVOI A L'EDITEUR SE COUPE (une condition de SignPath). `config/diagnostic.json`, cle `envoi` : absente ou vraie,
/// les incidents partent ; `false`, ils restent notes sur le poste et rien ne part sans un clic (`graves_a_proposer`). Une case qui ne se lit pas n'est ni
/// l'un ni l'autre (`ConfigDiagnostic::envoi_lu`) : rien ne part tant que la compagnie ne l'a pas dit de nouveau.
pub const ENVOI_ILLISIBLE: &str = "Le réglage de l'envoi des incidents ne se lit pas : rien ne part chez l'éditeur tant qu'il n'est pas réécrit.";

/// L'envoi, pour ce qui note des incidents sans rien pouvoir refuser (l'import, `import::incident`) : partent-ils ?
/// Un reglage ou une configuration qui ne se lit pas : rien ne part, et le fil le dit.
pub fn envoi_actif(racine: &Path) -> bool {
    match lire_config(racine).map(|c| c.envoi_lu()) {
        Ok(Some(actif)) => actif,
        Ok(None) => {
            crate::diagnostic::noter_moteur(ENVOI_ILLISIBLE);
            false
        }
        Err(e) => {
            crate::diagnostic::noter_moteur(&format!("Rien ne part chez l'éditeur : {}", e.phrase));
            false
        }
    }
}

/// Active ou coupe l'envoi a l'editeur : seule la case `envoi` se reecrit, meme illisible ; le reste reste tel qu'ecrit,
/// une case illisible comprise. Un fichier abime en entier ne se reecrit pas : l'identite du poste s'y perdrait.
pub fn regler_envoi(racine: &Path, actif: bool) -> R<()> {
    let mut c = lire_config(racine)?;
    c.envoi = Some(actif);
    c.illisibles.remove(ENVOI);
    ecrire_config(racine, &c)
}

/// LE NUMERO DE CE POSTE CHEZ L'EDITEUR, tel que le serveur du filet le donne (`POST /poste`) : 32 hexadecimaux
/// minuscules (`RE_POSTE` de `infra/filet/filet_serveur.py`). Il s'ecrit et se lit par son texte ; une autre forme se
/// refuse.
///
/// Numéro de poste : le numéro que le serveur du filet donne à ce poste (`POST /poste`) ; 32 hexadécimaux minuscules
/// (`RE_POSTE` du serveur). Que portent `config/diagnostic.json`, l'identité rendue par le serveur, le client du filet,
/// ce qui part (`poste`) et une année de paies partie. La clé du poste, à côté, est un secret.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NumeroDePoste(String);

impl NumeroDePoste {
    /// Le numero ecrit `texte` ; refus s'il n'en a pas la forme.
    pub fn lire(texte: &str) -> R<NumeroDePoste> {
        let forme = texte.len() == 32 && texte.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !forme {
            return Err(socle::refus!("Numéro de poste {} : il s'écrit en 32 chiffres hexadécimaux minuscules.", socle::fichiers::repr(texte)));
        }
        Ok(NumeroDePoste(texte.to_string()))
    }

    /// Le numero tel qu'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for NumeroDePoste {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for NumeroDePoste {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<NumeroDePoste> {
        NumeroDePoste::lire(&s)
    }
}

impl From<NumeroDePoste> for String {
    fn from(n: NumeroDePoste) -> String {
        n.0
    }
}

/// Une cle de poste telle que le serveur les donne : 64 hexadecimaux.
fn cle_de_poste(cle: &socle::secret::Secret) -> bool {
    let s = cle.devoiler();
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// LE NUMERO DU POSTE DE L'EDITEUR, que lit le binaire de l'atelier (`identite_de_l_atelier`).
#[cfg(feature = "atelier")]
pub(crate) const VARIABLE_POSTE: &str = "PUPPETPAIE_ATELIER_POSTE";
/// LA CLE DU POSTE DE L'EDITEUR, que lit le binaire de l'atelier (`identite_de_l_atelier`). Un secret : elle ne se
/// montre ni ne s'ecrit nulle part.
#[cfg(feature = "atelier")]
pub(crate) const VARIABLE_CLE_POSTE: &str = "PUPPETPAIE_ATELIER_CLE_POSTE";

/// Ce que dit le binaire de l'atelier quand le serveur ne reconnait pas l'identite de l'environnement (un 401).
#[cfg(feature = "atelier")]
pub(crate) fn identite_de_l_atelier_refusee() -> String {
    format!(
        "Le serveur ne reconnaît pas le poste de {} et {} : les reposer dans les réglages de l'environnement, tels que config/diagnostic.json du poste de l'éditeur les porte.",
        VARIABLE_POSTE, VARIABLE_CLE_POSTE
    )
}

/// L'IDENTITE DU POSTE DE L'EDITEUR, dans le binaire de l'atelier (le nuage, jamais livre) : le numero et la cle de ce
/// poste, poses par l'editeur dans l'environnement (`VARIABLE_POSTE`, `VARIABLE_CLE_POSTE`). Le serveur ne plafonne pas
/// ce poste (`FILET_POSTE_EDITEUR` du serveur) : une fictive rejouee dans le nuage parle au filet sans demander une
/// identite neuve (`POST /poste`, au plus 50 par jour pour tous). `None` : aucune des deux n'est posee. Une seule
/// posee, ou l'une mal formee : refus, qui nomme la variable et jamais sa valeur -- jamais `POST /poste` a la place.
#[cfg(feature = "atelier")]
fn identite_de_l_atelier() -> R<Option<(NumeroDePoste, socle::secret::Secret)>> {
    let lue = |variable: &str| -> R<Option<String>> {
        match std::env::var_os(variable) {
            None => Ok(None),
            Some(v) => v.into_string().map(Some).map_err(|_| socle::refus!("{} n'est pas écrite en texte : la reposer dans les réglages de l'environnement.", variable)),
        }
    };
    let (numero, cle) = match (lue(VARIABLE_POSTE)?, lue(VARIABLE_CLE_POSTE)?) {
        (None, None) => return Ok(None),
        (Some(n), Some(k)) => (n, socle::secret::Secret::nouveau(k)),
        (Some(_), None) => return Err(socle::refus!("{} est posée sans {} : poser les deux, ou aucune.", VARIABLE_POSTE, VARIABLE_CLE_POSTE)),
        (None, Some(_)) => return Err(socle::refus!("{} est posée sans {} : poser les deux, ou aucune.", VARIABLE_CLE_POSTE, VARIABLE_POSTE)),
    };
    let numero = NumeroDePoste::lire(&numero).map_err(|_| socle::refus!("{} n'est pas un numéro de poste : il s'écrit en 32 chiffres hexadécimaux minuscules.", VARIABLE_POSTE))?;
    if !cle_de_poste(&cle) {
        return Err(socle::refus!("{} n'est pas une clé de poste : elle s'écrit en 64 chiffres hexadécimaux minuscules.", VARIABLE_CLE_POSTE));
    }
    Ok(Some((numero, cle)))
}

/// `client_du_poste` : le client des actions de l'editeur chez `serveur`, avec
/// l'identite de ce poste. Dans le binaire de l'atelier, l'identite de l'environnement (`identite_de_l_atelier`)
/// vaut pour le seul serveur de l'editeur (`editeur::SERVEUR_PAR_DEFAUT`), et ne s'ecrit nulle part ; un autre
/// serveur (le faux serveur local d'un essai) ne la recoit jamais. Sinon elle se lit dans `config/diagnostic.json` de `ou`
/// (`poste`, `cle`, `serveur`) ; absente, incomplete, ou donnee par un autre
/// serveur, elle se DEMANDE au serveur (`POST /poste`) et s'ecrit, une fois pour
/// toutes. Une panne du serveur (reseau, 429) se rend
/// telle quelle : l'appelant laisse tout en attente. `c` : `config/diagnostic.json` de `ou`, deja lu.
fn client_du_poste(ou: &Path, serveur: &Url, c: &ConfigDiagnostic) -> R<Result<Client, ErreurFilet>> {
    let serveur = Url::lire(serveur.texte().trim_end_matches('/'))?;
    #[cfg(feature = "atelier")]
    if let Some((numero, cle)) = identite_de_l_atelier()? {
        if serveur == crate::editeur::SERVEUR_PAR_DEFAUT {
            return Ok(Ok(Client::du_poste(&serveur, &numero, &cle, OrigineDeLIdentite::Atelier)));
        }
    }
    let (numero, cle) = match identite_connue(c, &serveur) {
        Ok(Some(id)) => id,
        Err(e) => return Ok(Err(e)),
        Ok(None) => {
            // Le reseau se fait hors de la marche (`envois::transport::envoyer`) : le fichier a pu changer pendant ce
            // temps (l'envoi regle, une identite posee par un autre passage). Il se relit donc sous la marche, et seule
            // l'identite s'y ecrit ; une identite posee entre-temps reste, et la neuve ne sert pas.
            let r = match Client::demander_poste(&serveur) {
                Ok(r) => r,
                Err(e) => return Ok(Err(e)),
            };
            if !cle_de_poste(&r.cle) {
                return Ok(Err(ErreurFilet::filet(format!("le serveur de l'éditeur a répondu : {}/poste n'a pas rendu une identité de poste.", serveur), None)));
            }
            let posee = socle::marche::faire(|| -> R<Result<(NumeroDePoste, socle::secret::Secret), ErreurFilet>> {
                let mut c = lire_config(ou)?;
                match identite_connue(&c, &serveur) {
                    Ok(Some(id)) => return Ok(Ok(id)),
                    Err(e) => return Ok(Err(e)),
                    Ok(None) => {}
                }
                c.poste = Some(r.poste.clone());
                c.cle = Some(r.cle.clone());
                c.serveur = Some(serveur.clone());
                ecrire_config(ou, &c)?;
                Ok(Ok((r.poste.clone(), r.cle.clone())))
            })?;
            match posee {
                Ok(id) => id,
                Err(e) => return Ok(Err(e)),
            }
        }
    };
    Ok(Ok(Client::du_poste(&serveur, &numero, &cle, OrigineDeLIdentite::Diagnostic)))
}

/// L'identite du poste que `c` porte pour `serveur`, ou aucune. Une identite dont une case ne se lit pas ne se redemande
/// pas : la neuve ecraserait celle que l'editeur connait.
fn identite_connue(c: &ConfigDiagnostic, serveur: &Url) -> Result<Option<(NumeroDePoste, socle::secret::Secret)>, ErreurFilet> {
    match (&c.poste, &c.cle, &c.serveur) {
        (Some(n), Some(k), Some(s)) if cle_de_poste(k) && s.texte().trim_end_matches('/') == serveur.texte() => Ok(Some((n.clone(), k.clone()))),
        _ if c.identite_illisible() => Err(ErreurFilet::filet("l'identité de ce poste ne se lit pas dans sa configuration : rien ne part tant qu'elle n'est pas corrigée.".to_string(), None)),
        _ => Ok(None),
    }
}

/// `EDITEUR.json`, que le paquet livre a cote du code : le serveur de l'editeur.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Editeur {
    serveur: Url,
}

/// Le serveur de l'editeur, pour les incidents, les
/// retours et leurs reponses, et la compagnie qui porte l'identite du poste
/// (son `config/diagnostic.json`) -- celui de la compagnie ouverte ; sinon celui
/// de la vraie compagnie du poste (depuis une FICTIVE seulement : un poste, une
/// identite) ; sinon celui que le paquet livre (`EDITEUR.json`), l'identite
/// restant dans la compagnie ouverte ; sinon celui du moteur
/// (`editeur::SERVEUR_PAR_DEFAUT`, que `EDITEUR.json` remplace quand le paquet le livre).
pub fn configuration(racine: &Path) -> R<(Url, PathBuf)> {
    configuration_de(racine, &lire_config(racine)?)
}

/// `configuration`, `c` etant le `config/diagnostic.json` de `racine`, deja lu.
pub fn configuration_de(racine: &Path, c: &ConfigDiagnostic) -> R<(Url, PathBuf)> {
    porteur(racine, c).map(|(s, ou, _)| (s, ou))
}

/// `configuration_de`, et `config/diagnostic.json` de la vraie compagnie quand c'est elle qui porte l'identite (lu ici,
/// une fois). Un `serveur` qui ne se lit pas, ici ou dans la vraie compagnie, refuse en le nommant : il ne retombe ni
/// sur `EDITEUR.json` ni sur une identite neuve, qui ecraserait celle que l'editeur connait.
fn porteur(racine: &Path, c: &ConfigDiagnostic) -> R<(Url, PathBuf, Option<ConfigDiagnostic>)> {
    if c.illisibles.contains_key(SERVEUR) {
        return Err(socle::echec::erreur(Classe::Abime, socle::mots!("Le serveur de l'éditeur ne se lit pas dans la configuration du signalement de ce poste.")));
    }
    if let Some(s) = c.serveur.clone() {
        return Ok((s, racine.to_path_buf(), None));
    }
    let reel = crate::installation::dossier_reel();
    if crate::installation::est_fictive(racine)? && reel != racine && reel.join(socle::fichiers::CONFIG).is_dir() {
        let r = lire_config(&reel)?;
        if r.illisibles.contains_key(SERVEUR) {
            return Err(socle::echec::erreur(Classe::Abime, socle::mots!("Le serveur de l'éditeur ne se lit pas dans la configuration du signalement de la vraie compagnie du poste.")));
        }
        if let Some(s) = r.serveur.clone() {
            return Ok((s, reel, Some(r)));
        }
    }
    let editeur = crate::installation::logiciel().join(FICHIER_EDITEUR);
    if editeur.is_file() {
        let e: Editeur = disque::forme::lire_fichier(&editeur, "Le serveur de l'éditeur livré avec le logiciel ne se lit pas.")?;
        return Ok((e.serveur, racine.to_path_buf(), None));
    }
    Ok((crate::editeur::SERVEUR_PAR_DEFAUT, racine.to_path_buf(), None))
}

/// Le canal vers l'editeur, pret a envoyer.
pub enum Canal {
    /// Le client, avec l'identite du poste.
    Pret(Client),
    /// L'identite n'a pas pu etre obtenue (reseau, 429).
    Panne(ErreurFilet),
}

/// LE CLIENT DE L'IDENTITE QUE CE POSTE A DEJA, pour `racine` (`c` : son `config/diagnostic.json`, deja lu), le meme
/// porteur que `canal_de` ; sans identite, aucun : rien ne la demande au serveur. Une identite dont une case ne se lit pas
/// refuse.
pub fn client_connu(racine: &Path, c: &ConfigDiagnostic) -> R<Option<Client>> {
    let (serveur, _, reel) = porteur(racine, c)?;
    let porte = match &reel {
        Some(r) => r,
        None => c,
    };
    let serveur = Url::lire(serveur.texte().trim_end_matches('/'))?;
    match identite_connue(porte, &serveur) {
        Ok(Some((numero, cle))) => Ok(Some(Client::du_poste(&serveur, &numero, &cle, OrigineDeLIdentite::Diagnostic))),
        Ok(None) => Ok(None),
        Err(e) => Err(e.en_echec()),
    }
}

/// `canal` : le client des actions de l'editeur pour cette compagnie.
pub fn canal(racine: &Path) -> R<Canal> {
    canal_de(racine, &lire_config(racine)?)
}

/// `canal`, `c` etant le `config/diagnostic.json` de `racine`, deja lu.
pub fn canal_de(racine: &Path, c: &ConfigDiagnostic) -> R<Canal> {
    let (serveur, ou, reel) = porteur(racine, c)?;
    // La configuration qui porte l'identite : celle de la vraie compagnie pour une fictive, sinon celle d'ici.
    let porte = match &reel {
        Some(r) => r,
        None => c,
    };
    Ok(match client_du_poste(&ou, &serveur, porte)? {
        Ok(c) => Canal::Pret(c),
        Err(e) => Canal::Panne(e),
    })
}

/// Passe a `depose` les lignes nommees par (empreinte, quand), le journal relu sous la marche. `parties` : les lignes
/// telles qu'elles sont parties. Revue pendant qu'elle etait sur le reseau (un doublon note entre-temps), une ligne garde
/// `fois` et `derniere` tels qu'ils sont partis, et ce qui s'y est ajoute se compte depuis son depart
/// (`depuis_le_depart`) : l'ecran montre exactement ce que l'editeur a recu.
fn marquer(racine: &Path, cles: &[(CleDIncident, Moment)], parties: &[Ligne]) -> R<usize> {
    if cles.is_empty() {
        return Ok(0);
    }
    let p = chemin(racine);
    let mut toutes = lignes(&p)?;
    let quand = socle::temps::secondes().a_la_seconde();
    let mut n = 0;
    for l in toutes.iter_mut() {
        if l.envoi.etat == EN_ATTENTE && cles.iter().any(|(e, w)| *e == l.empreinte && *w == l.quand) {
            if let Some(partie) = parties.iter().find(|x| x.empreinte == l.empreinte && x.quand == l.quand) {
                if l.fois > partie.fois {
                    l.depuis_le_depart = Some(DepuisLeDepart { fois: l.fois - partie.fois, derniere: l.derniere });
                    l.fois = partie.fois;
                    l.derniere = partie.derniere;
                }
            }
            l.envoi = Envoi { etat: DEPOSE, quand: Some(quand) };
            n += 1;
        }
    }
    if n > 0 {
        ecrire_lignes(&p, &toutes)?;
    }
    Ok(n)
}

/// LE BILAN D'UN PASSAGE D'ENVOI DES INCIDENTS : combien sont partis, combien attendent, ce qui n'a pas marche, et si un
/// autre passage tenait deja le journal.
#[derive(Debug, Serialize)]
pub struct BilanIncidents {
    pub envoyes: usize,
    pub reste: usize,
    pub erreur: Option<String>,
    pub occupe: bool,
}

/// CE QU'UN PASSAGE EMPORTE : tout ce qui attend, si l'envoi est coché ; ou les seuls incidents graves, sur le clic de la
/// personne (`graves_a_proposer`), l'envoi restant coupé.
///
/// Incidents qu'un envoi emporte : tous, ou les seuls graves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Emporte {
    Tout,
    LesGraves,
}

/// Les lignes qui attendent et que ce passage n'a pas encore tentees (`tentes`, par (empreinte, quand)).
fn pas_encore_tentees(racine: &Path, emporte: Emporte, tentes: &[(CleDIncident, Moment)]) -> R<Vec<Ligne>> {
    Ok(en_attente(racine)?.into_iter().filter(|l| emporte == Emporte::Tout || est_grave(l)).filter(|l| !tentes.iter().any(|(e, w)| *e == l.empreinte && *w == l.quand)).collect())
}

/// UN TOUR D'ENVOI, le verrou de l'envoi tenu (`envoyer`). Le reseau se fait hors de la marche
/// (`envois::transport::envoyer` la laisse aux autres) : pendant qu'un lot est en route, un autre geste du meme processus
/// peut noter un incident, et son envoi trouve le verrou pris (`occupe`). Ce tour relit donc l'attente apres chaque lot,
/// et emporte ce qui s'est note entre-temps ; il s'arrete quand l'attente n'a plus rien qu'il n'ait tente, ou a
/// `MAX_PAR_PASSAGE`. Les lignes parties s'ecrivent sous la marche (`marquer`) ; le client, avec l'identite du poste,
/// est fait une fois par `envoyer`.
fn passage(racine: &Path, client: &Client, emporte: Emporte, bilan: &mut BilanIncidents, tentes: &mut Vec<(CleDIncident, Moment)>) -> R<()> {
    loop {
        let neufs = pas_encore_tentees(racine, emporte, tentes)?;
        let place = MAX_PAR_PASSAGE.saturating_sub(tentes.len());
        if neufs.is_empty() || place == 0 {
            break;
        }
        let a_faire = &neufs[..neufs.len().min(place)];
        tentes.extend(a_faire.iter().map(|l| (l.empreinte.clone(), l.quand.clone())));
        // Des lots de `LOT` incidents au plus, et de `LOT_OCTETS` : un incident porte son fil et sa machine.
        let mut lots: Vec<Vec<PourLEditeur>> = Vec::new();
        let mut taille = 0;
        for l in a_faire {
            let mut c = pour_l_editeur(racine, l);
            let n = alleger(&mut c);
            match lots.last_mut() {
                Some(lot) if lot.len() < LOT && taille + n <= LOT_OCTETS => {
                    lot.push(c);
                    taille += n;
                }
                _ => {
                    lots.push(vec![c]);
                    taille = n;
                }
            }
        }
        for contenu in lots {
            let r = match client.rapporter(&contenu) {
                Ok(r) => r,
                Err(e) => {
                    bilan.erreur = Some(e.dite());
                    break;
                }
            };
            let cles: Vec<(CleDIncident, Moment)> = r.recus.into_iter().chain(r.ecartes).collect();
            bilan.envoyes += socle::marche::faire(|| marquer(racine, &cles, a_faire))?;
        }
        if bilan.erreur.is_some() {
            break;
        }
    }
    Ok(())
}

/// `envoyer` : depose chez l'editeur ce qui attend. Rend un bilan ; ne leve
/// jamais. Une panne laisse les lignes `en-attente` : le passage suivant reessaie. Il se lance hors de toute marche ou
/// dans celle d'une route : le reseau la laisse aux autres, et ce qui s'ecrit la prend (`passage`).
pub fn envoyer(racine: &Path) -> BilanIncidents {
    emporter(racine, Emporte::Tout)
}

/// La personne a cliqué « Prévenir l'éditeur » : les incidents graves qui attendent partent, et eux seuls.
pub fn envoyer_les_graves(racine: &Path) -> BilanIncidents {
    emporter(racine, Emporte::LesGraves)
}

fn emporter(racine: &Path, emporte: Emporte) -> BilanIncidents {
    // Avant le passage : rien d'envoye, rien qui attende, aucun autre passage vu.
    let mut bilan = BilanIncidents { envoyes: 0, reste: 0, erreur: None, occupe: false };
    let p = chemin(racine);
    if !p.exists() {
        return bilan;
    }
    // LA CONFIGURATION DU SIGNALEMENT, lue une fois : l'envoi, puis le client (`canal_de`), fait une fois, des qu'une
    // ligne attend.
    let c = match lire_config(racine) {
        Ok(c) => c,
        Err(e) => {
            bilan.erreur = Some(e.phrase);
            return bilan;
        }
    };
    match c.envoi_lu() {
        Some(true) => {}
        Some(false) if emporte == Emporte::LesGraves => {}
        Some(false) => return bilan,
        None => {
            bilan.erreur = Some(ENVOI_ILLISIBLE.to_string());
            return bilan;
        }
    }
    match en_attente(racine) {
        Ok(v) if v.is_empty() => return bilan,
        Ok(_) => {}
        Err(e) => {
            bilan.erreur = Some(e.phrase);
            return bilan;
        }
    }
    let client = match canal_de(racine, &c) {
        Ok(Canal::Pret(client)) => client,
        Ok(Canal::Panne(e)) => {
            bilan.erreur = Some(e.dite());
            return bilan;
        }
        Err(e) => {
            bilan.erreur = Some(e.phrase);
            return bilan;
        }
    };
    // Un autre passage tient le verrou : il relit l'attente apres chaque lot (`passage`), et emporte ce qui vient de se
    // noter. Note juste apres sa derniere lecture, une ligne n'y serait plus : il relit donc l'attente une fois le verrou
    // rendu, et refait un tour s'il y trouve une ligne qu'il n'a pas tentee. Aucune ne reste ainsi en attente faute de
    // passage ; une panne la laisse attendre, et l'ouverture suivante (ou le prochain incident) la refait partir.
    let marque = disque::verrou::marque("incidents", socle::processus::numero(), &socle::paris::ecrit::seconde::texte(socle::temps::secondes()));
    let mut tentes: Vec<(CleDIncident, Moment)> = Vec::new();
    loop {
        match Verrou::prendre(&p.with_file_name(".envoi.verrou"), &marque, disque::verrou::DELAI_VERROU) {
            Ok(Ok(_verrou)) => {
                if let Err(e) = passage(racine, &client, emporte, &mut bilan, &mut tentes) {
                    bilan.erreur = Some(e.phrase);
                }
            }
            Ok(Err(disque::verrou::Verrouille { .. })) => bilan.occupe = true,
            Err(m) => bilan.erreur = Some(m.phrase),
        }
        if bilan.occupe || bilan.erreur.is_some() || tentes.len() >= MAX_PAR_PASSAGE {
            break;
        }
        match pas_encore_tentees(racine, emporte, &tentes) {
            Ok(v) if v.is_empty() => break,
            Ok(_) => {}
            Err(e) => {
                bilan.erreur = Some(e.phrase);
                break;
            }
        }
    }
    match en_attente(racine) {
        Ok(v) => bilan.reste = v.len(),
        Err(e) if bilan.erreur.is_none() => bilan.erreur = Some(e.phrase),
        Err(_) => {}
    }
    bilan
}
