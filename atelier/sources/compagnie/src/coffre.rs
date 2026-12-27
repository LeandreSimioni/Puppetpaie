//! Le coffre (`moteur coffre`) : les mots de passe des organismes, scelles par
//! AES-256-GCM. Le fichier `coffre.bin` porte sa forme (`VERSION = 2`).
//!
//! Une cle maitresse de 32 octets scelle les secrets et le jeton de Google. Elle est scellee par le mot de passe du
//! logiciel (scrypt, parametres ecrits dans le fichier), et par lui seul : sans lui, on ne relit rien (Leandre,
//! 05/12/2026 : « Évidemment qu'il faut l'ouvrir quand on ouvre le logiciel »). La fenetre le tient pour la compagnie
//! ouverte (`tenir_ouvert`) ; en ligne de commande, la seance le garde 12 h (`garder_ouverture`). Les fiches (ce qui est
//! pose, depuis quand) sont en clair et scellent les secrets avec elles.
//!
//! UN COFFRE D'AVANT porte encore une enveloppe scellee par la cle du poste (`cle-poste.bin`) : elle se lit, l'ouvre, et
//! disparait a sa premiere reecriture ; aucune ne se pose plus.
//!
//! Les secrets ne passent que par l'entree et la sortie standard.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use serde::{Deserialize, Serialize};

use socle::base64::ecrire as base64_ecrire;
use socle::echec::Classe;
use socle::json_ascii::dumps;
use socle::paris::Moment;
use socle::secret::Secret;

pub const FICHIER: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("coffre.bin");
/// L'ANCIENNE CLE DU POSTE : elle ne se pose plus ; elle se lit pour rouvrir un coffre ou un jeton d'avant, et donner au
/// poste son identite d'avant (`empreinte_du_poste`).
pub const FICHIER_CLE: &str = "cle-poste.bin";
/// LA CLE DES SEANCES de ce poste : elle ne scelle que la seance gardee (`garder_ouverture`), jamais le coffre.
pub const FICHIER_CLE_SEANCE: &str = "cle-seance.bin";
/// L'IDENTITE DE CE POSTE sur le Drive d'une compagnie (`empreinte_du_poste`), en clair : elle ne scelle rien.
pub const FICHIER_POSTE: &str = "poste.txt";
/// Le nom de la seance gardee, que `Coffre::chemin_gardee` complete de l'empreinte du coffre (un fichier par coffre).
pub const GARDEE: &str = "ouverture-gardee.bin";
pub const VERSION: VersionDuCoffre = VersionDuCoffre(2);

/// LA VERSION DE LA FORME DU COFFRE, que `coffre.bin` ecrit en nombre (`version`) : seule celle de ce logiciel
/// (`VERSION`) se lit ; une autre se refuse, sans conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VersionDuCoffre(u8);

impl std::fmt::Display for VersionDuCoffre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}
pub const CONSULTATION: &str = "consultation";
pub const DEPOT: &str = "depot";
pub const DESCRIPTION: &str = "PuppetPaie - mots de passe des organismes";

const SCRYPT_N: u64 = 32768;
const SCRYPT_R: u64 = 8;
const SCRYPT_P: u64 = 1;
const SCRYPT_MAXMEM: u64 = 96 * 1024 * 1024;
pub const LONGUEUR_MINIMALE: usize = 6;
pub const LONGUEUR_MINIMALE_LOGICIEL: usize = 6;

const AAD_POSTE: &[u8] = b"puppetpaie/enveloppe/poste";
const AAD_MOTDEPASSE: &[u8] = b"puppetpaie/enveloppe/motdepasse";
const AAD_GARDEE: &[u8] = b"puppetpaie/ouverture-gardee";

#[derive(Debug)]
pub struct Service {
    pub nom: &'static str,
    pub libelle: &'static str,
    /// La variable d'environnement qui passe devant le coffre.
    pub variable: &'static str,
    pub sert_a: &'static str,
    pub avec_compte: bool,
}

pub const SERVICES: [Service; 3] = [
    Service {
        nom: "net-entreprises",
        libelle: "net-entreprises (DSN)",
        variable: "NET_ENTREPRISES_MOTDEPASSE",
        sert_a: "relever les retours, lister les dépôts, déposer une DSN",
        avec_compte: false,
    },
    Service {
        nom: "urssaf",
        libelle: "Urssaf (DPAE)",
        variable: "URSSAF_MOTDEPASSE",
        sert_a: "vérifier les identifiants et déposer une DPAE",
        avec_compte: false,
    },
    Service {
        nom: "courriel",
        libelle: "Boîte courriel",
        variable: "COURRIEL_MOTDEPASSE",
        sert_a: "envoyer les documents et les contrats, relever les signatures",
        avec_compte: true,
    },
];

/// LE CHOIX DE NE PLUS DEMANDER LE MOT DE PASSE DU LOGICIEL AUX ACTES REELS, parmi les secrets scelles (sa cle, sa valeur) :
/// ce n'est pas un service, aucune fiche ne le dit en clair (`Coffre::actes_sans_mot_de_passe`).
const ACTES_SANS_MOT_DE_PASSE: &str = "actes-sans-mot-de-passe";
const OUI: &str = "oui";

/// LA CLE D'API DE L'ASSISTANT (Configuration › Assistant), parmi les secrets scelles : elle ne sert a aucun organisme, et
/// son ecran n'est pas celui des mots de passe. Sa fiche dit en clair chez qui elle vaut (`FichePosee::compte`).
const CLE_DE_L_ASSISTANT: &str = "assistant";

/// Ce que le coffre garde est-il encore lu : un service, le choix des actes, ou la cle de l'assistant. Un coffre d'avant qui garde un secret
/// retire (la cle d'un agent) le lit et n'en dit rien ; sa premiere ecriture le laisse.
fn encore_lu(nom: &str) -> bool {
    nom == ACTES_SANS_MOT_DE_PASSE || nom == CLE_DE_L_ASSISTANT || SERVICES.iter().any(|s| s.nom == nom)
}

/// LES SERVICES DU COFFRE SONT UNE LISTE QU'UNE CHARGE NOMME (`service`), par leur nom.
impl socle::liste::ListeFermee for Service {
    const TOUTES: &'static [Service] = &SERVICES;

    fn code(&self) -> R<String> {
        Ok(self.nom.to_string())
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(self.libelle)
    }
}

impl<'de> Deserialize<'de> for &'static Service {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let nom = String::deserialize(d)?;
        SERVICES.iter().find(|s| s.nom == nom).ok_or_else(|| serde::de::Error::custom(socle::liste::pas_de_la_liste("Service", &nom, &SERVICES.each_ref().map(|s| s.nom))))
    }
}

// ------------------------------------------------------------------ les formes

/// LE COFFRE TEL QU'IL S'ECRIT (`coffre.bin`, format `VERSION`) : les parametres de la derivation du mot de passe du
/// logiciel, les enveloppes de la cle maitresse, les fiches en clair (ce qui est pose, depuis quand) et les secrets
/// scelles avec elles. Un coffre neuf n'a pas encore de secrets : il les recoit a sa premiere ecriture.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Contenu {
    version: VersionDuCoffre,
    kdf: Kdf,
    enveloppes: Enveloppes,
    fiches: BTreeMap<String, FichePosee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    secrets: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::paris::ecrit::saisie::option")]
    logiciel_pose_le: Option<Moment>,
}

/// LES PARAMETRES DE LA DERIVATION DU MOT DE PASSE DU LOGICIEL (scrypt) : ecrits dans le coffre, verifies avant de
/// deriver (`deriver`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kdf {
    pub algo: String,
    pub n: u64,
    pub r: u64,
    pub p: u64,
    pub sel: String,
}

/// LES ENVELOPPES DE LA CLE MAITRESSE, en base64 : scellee par le mot de passe du logiciel ; `poste`, celle d'un coffre
/// d'avant, scellee par l'ancienne cle du poste, se lit et ne se recrit pas.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Enveloppes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    poste: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    motdepasse: Option<String>,
}

/// CE QUE LE COFFRE DIT EN CLAIR D'UN SECRET POSE : depuis quand, son libelle, et l'adresse de la boite pour un service
/// qui se pose avec elle.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FichePosee {
    #[serde(with = "socle::paris::ecrit::saisie")]
    pose_le: Moment,
    libelle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    compte: Option<String>,
}

/// LA SEANCE GARDEE TELLE QU'ELLE SE SCELLE (`garder_ouverture`) : le mot de passe du logiciel, jusqu'a quand, et le
/// coffre qu'il ouvre.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gardee {
    #[serde(serialize_with = "socle::secret::ecrit")]
    motdepasse: Secret,
    #[serde(with = "socle::paris::ecrit::minute")]
    fin: Moment,
    coffre: String,
}

/// CE QUE LE COFFRE DIT D'UN SERVICE (`services`) : s'il est pose, depuis quand, par l'environnement, avec quel
/// compte ; jamais sa valeur.
#[derive(Debug, Clone, Serialize)]
pub struct EtatService {
    pub service: &'static str,
    pub libelle: &'static str,
    pub sert_a: &'static str,
    pub pose: bool,
    #[serde(with = "socle::paris::ecrit::saisie::option")]
    pub pose_le: Option<Moment>,
    pub variable: &'static str,
    pub dans_environnement: bool,
    pub compte: Option<String>,
    pub avec_compte: bool,
}

/// POURQUOI UN SECRET SE LIT (`Coffre::lire`) : une consultation (relever, verifier, envoyer), ou un depot, qu'un
/// humain a confirme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Usage {
    Consultation,
    Depot,
}

impl Usage {
    fn lu(usage: &str) -> R<Usage> {
        match usage {
            CONSULTATION => Ok(Usage::Consultation),
            DEPOT => Ok(Usage::Depot),
            _ => Err(refus(socle::mots!(
                "usage doit valoir {} ou {}. Lire un secret sans dire pourquoi n'est pas permis.",
                repr_chaine(CONSULTATION),
                repr_chaine(DEPOT)
            ))),
        }
    }
}

// ------------------------------------------------------------------ les refus

use socle::echec::{erreur as echec, Lieu, Echec, R};

/// `Coffre` : le coffre refuse, la phrase est ecrite pour etre lue.
#[track_caller]
fn refus(message: impl Into<String>) -> Echec {
    echec(Classe::Coffre, message)
}

/// Le refus du coffre, son chemin a part.
#[track_caller]
fn refus_a(message: impl Into<String>, p: &Path) -> Echec {
    Echec { a_part: Some(Lieu { chemin: Some(affiche(p)), ..Lieu::default() }.into()), ..refus(message) }
}

#[track_caller]
fn oserr(e: &std::io::Error, p: &Path) -> Echec {
    echec(Classe::Disque, socle::fichiers::panne_fichier(e, p))
}

// ------------------------------------------------- les lectures de valeurs

fn affiche(p: &Path) -> String {
    p.display().to_string()
}

/// Le chemin tel que `pathlib` l'ecrit : sans `.` ni separateur double.
fn normal(p: PathBuf) -> PathBuf {
    let mut sortie = PathBuf::new();
    for c in p.components() {
        if c != Component::CurDir {
            sortie.push(c.as_os_str());
        }
    }
    if sortie.as_os_str().is_empty() {
        sortie.push(".");
    }
    sortie
}

/// Le chemin absolu, liens suivis aussi loin que le chemin existe.
fn resoudre(p: &Path) -> R<PathBuf> {
    let absolu = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().map_err(|e| oserr(&e, p))?.join(p) };
    let mut reste: Vec<std::ffi::OsString> = Vec::new();
    let mut tete = absolu;
    loop {
        let c = match disque::fichiers::resolu(&tete) {
            Ok(c) => Some(c),
            // Ce qui n'existe pas encore se resout par son parent.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(oserr(&e, &tete)),
        };
        if let Some(c) = c {
            let mut sortie = c;
            for r in reste.iter().rev() {
                if r == ".." {
                    sortie.pop();
                } else if r != "." {
                    sortie.push(r);
                }
            }
            let t = sortie.to_string_lossy().to_string();
            return Ok(match t.strip_prefix(r"\\?\") {
                Some(s) if cfg!(windows) => PathBuf::from(s),
                _ => sortie,
            });
        }
        match (tete.file_name().map(|n| n.to_os_string()), tete.parent().map(Path::to_path_buf)) {
            (Some(n), Some(parent)) => {
                reste.push(n);
                tete = parent;
            }
            _ => return Ok(tete),
        }
    }
}

use socle::texte::blanc as espace;

fn strip(s: &str) -> &str {
    s.trim_matches(espace)
}

use socle::fichiers::imprimable;

/// Une chaine entre apostrophes, echappee, telle qu'une phrase de refus la cite.
fn repr_chaine(s: &str) -> String {
    let guillemet = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut t = String::new();
    t.push(guillemet);
    for c in s.chars() {
        match c {
            '\\' => t.push_str("\\\\"),
            '\n' => t.push_str("\\n"),
            '\r' => t.push_str("\\r"),
            '\t' => t.push_str("\\t"),
            c if c == guillemet => {
                t.push('\\');
                t.push(c);
            }
            c if !imprimable(c) => {
                let n = c as u32;
                if n < 0x100 {
                    t.push_str(&format!("\\x{:02x}", n));
                } else if n < 0x10000 {
                    t.push_str(&format!("\\u{:04x}", n));
                } else {
                    t.push_str(&format!("\\U{:08x}", n));
                }
            }
            c => t.push(c),
        }
    }
    t.push(guillemet);
    t
}

/// Le base64 lu avec indulgence : ce qui n'est pas de l'alphabet est
/// ignore, le remplissage s'arrete la ou il est complet.
pub fn d64(t: &str) -> R<Vec<u8>> {
    if !t.is_ascii() {
        return Err(echec(Classe::Illisible, "du base64 ne porte que des caractères ASCII"));
    }
    let (mut sortie, mut quad, mut reste, mut bourrage) = (Vec::new(), 0u8, 0u8, 0u8);
    for c in t.bytes() {
        if c == b'=' {
            if quad >= 2 {
                bourrage += 1;
                if quad + bourrage >= 4 {
                    return Ok(sortie);
                }
            }
            continue;
        }
        let Some(x) = ALPHABET.iter().position(|a| *a == c) else { continue };
        let x = x as u8;
        bourrage = 0;
        match quad {
            0 => {
                quad = 1;
                reste = x;
            }
            1 => {
                quad = 2;
                sortie.push(reste << 2 | x >> 4);
                reste = x & 0x0f;
            }
            2 => {
                quad = 3;
                sortie.push(reste << 4 | x >> 2);
                reste = x & 0x03;
            }
            _ => {
                quad = 0;
                sortie.push(reste << 6 | x);
                reste = 0;
            }
        }
    }
    match quad {
        0 => Ok(sortie),
        1 => Err(echec(
            Classe::Illisible,
            format!(
                "base64 illisible : {} caractères utiles, un de plus qu'un multiple de 4",
                sortie.len() / 3 * 4 + 1
            ),
        )),
        _ => Err(echec(Classe::Illisible, "base64 illisible : le remplissage est incomplet")),
    }
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64(o: &[u8]) -> String {
    base64_ecrire(o)
}

fn existe(p: &Path) -> R<bool> {
    match std::fs::metadata(p) {
        Ok(_) => Ok(true),
        Err(e) => match e.raw_os_error() {
            Some(2 | 20 | 9 | 40) => Ok(false),
            _ if e.kind() == std::io::ErrorKind::NotFound || cfg!(windows) => Ok(false),
            _ => Err(oserr(&e, p)),
        },
    }
}

fn lire_octets(p: &Path) -> R<Vec<u8>> {
    disque::fichiers::octets(p).map_err(|e| oserr(&e, p))
}

/// La cle du poste telle qu'elle est posee. Une cle plus courte que 32 octets peut etre celle qu'une autre commande
/// est en train d'ecrire (creee, pas encore remplie : reste 158) : on la relit un instant avant de la dire abimee.
fn lire_cle_posee(p: &Path) -> R<Vec<u8>> {
    let mut cle = lire_octets(p)?;
    for _ in 0..50 {
        if cle.len() >= 32 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        cle = lire_octets(p)?;
    }
    Ok(cle)
}

fn effacer(p: &Path) -> R<()> {
    match std::fs::remove_file(p) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(oserr(&e, p)),
    }
}

fn dossier_de(p: &Path) -> R<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| oserr(&e, d))?;
    }
    Ok(())
}

#[cfg(unix)]
fn permissions(p: &Path, mode: u32) -> R<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).map_err(|e| oserr(&e, p))
}

#[cfg(not(unix))]
fn permissions(_: &Path, _: u32) -> R<()> {
    Ok(())
}

fn aleas(n: usize) -> R<Vec<u8>> {
    let mut o = vec![0u8; n];
    getrandom::fill(&mut o).map_err(|e| echec(Classe::Disque, format!("pas d'aléa du système : {}", e)))?;
    Ok(o)
}

// ---------------------------------------------------------------- le scellage

fn boite(cle: &[u8]) -> R<Aes256Gcm> {
    Aes256Gcm::new_from_slice(cle).map_err(|_| echec(Classe::Illisible, "une clé AES-GCM fait 32 octets"))
}

/// nonce (12 octets) suivi du scelle.
pub fn sceller(cle: &[u8], clair: &[u8], aad: &[u8]) -> R<Vec<u8>> {
    let b = boite(cle)?;
    let nonce = aleas(12)?;
    let mut sortie = nonce.clone();
    let scelle = b
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: clair, aad })
        .map_err(|_| echec(Classe::Illisible, "chiffrement impossible"))?;
    sortie.extend(scelle);
    Ok(sortie)
}

pub fn desceller(cle: &[u8], scelle: &[u8], aad: &[u8]) -> R<Vec<u8>> {
    let b = boite(cle)?;
    if scelle.len() < 13 {
        return Err(refus(socle::mots!("Scellé tronqué : {} octets.", scelle.len())));
    }
    b.decrypt(Nonce::from_slice(&scelle[..12]), Payload { msg: &scelle[12..], aad }).map_err(|_| {
        refus(
            socle::mots!("Le scellé refuse de s'ouvrir : ce n'est pas la bonne clé, ou le \
             contenu a été modifié."),
        )
    })
}

/// Ce que les secrets scelles portent avec eux : les fiches, ecrites serrees et triees (le scelle refuse des fiches
/// changees).
fn aad_fiches(fiches: &BTreeMap<String, FichePosee>) -> Vec<u8> {
    dumps(fiches, None, true, true).into_bytes()
}

/// La cle scrypt de 32 octets. Les parametres sont ceux du fichier : ils sont
/// verifies avant la derivation, memoire comprise (`SCRYPT_MAXMEM`).
pub fn deriver(motdepasse: &Secret, kdf: &Kdf) -> R<Vec<u8>> {
    if kdf.algo != "scrypt" {
        return Err(refus(socle::mots!("Ce coffre dit avoir été fermé par {}, que cette version ne sait pas ouvrir.", repr_chaine(&kdf.algo))));
    }
    let sel = d64(&kdf.sel)?;
    let parametres = ParametresDuCoffre::lus(kdf)?;
    let mut sortie = vec![0u8; 32];
    scrypt::scrypt(motdepasse.devoiler().as_bytes(), &sel, &parametres.0, &mut sortie).map_err(|_| parametres_incompatibles())?;
    Ok(sortie)
}

/// LES PARAMETRES DE LA DERIVATION D'UN COFFRE, BORNES A LEUR LECTURE (`Kdf` les ecrit en nombres : `n`, `r`, `p`) :
/// ceux de la bibliotheque (`scrypt::Params`), que seuls des parametres que la derivation accepte font. Les bornes sont
/// celles de la derivation que le coffre a toujours suivie (`EVP_PBE_scrypt` d'OpenSSL) : `n` une puissance de 2,
/// `r` et `p` non nuls et sur 32 bits, `p x r` sous 2^30, `n` sous 2^(16 r), la memoire sous `SCRYPT_MAXMEM`. Le bloc de
/// 128 x p x r octets, qu'OpenSSL borne aussi (`Blen > INT_MAX` refuse), fait partie de la memoire : sous
/// `SCRYPT_MAXMEM` (96 Mio), il est sous cette borne.
struct ParametresDuCoffre(scrypt::Params);

/// Le plus grand produit `p x r` que la derivation d'OpenSSL accepte (`SCRYPT_PR_MAX`, `(1 << 30) - 1`).
const PR_MAXIMAL: u128 = (1 << 30) - 1;

/// Le refus de parametres que la derivation n'accepte pas.
fn parametres_incompatibles() -> Echec {
    echec(Classe::Illisible, "paramètres scrypt incompatibles (n, r, p)")
}

impl ParametresDuCoffre {
    /// Les parametres que `kdf` ecrit, ou le refus de ce qui les rend inacceptables, dans cet ordre.
    fn lus(kdf: &Kdf) -> R<ParametresDuCoffre> {
        let memoire_max = || echec(Classe::Illisible, "paramètres scrypt : la mémoire demandée dépasse la borne");
        let (n, r, p) = (u128::from(kdf.n), u128::from(kdf.r), u128::from(kdf.p));
        if n < 2 || !n.is_power_of_two() {
            return Err(echec(Classe::Illisible, "le paramètre scrypt n est une puissance de 2"));
        }
        if r == 0 || p == 0 {
            return Err(parametres_incompatibles());
        }
        let (Ok(r32), Ok(p32)) = (u32::try_from(kdf.r), u32::try_from(kdf.p)) else {
            return Err(echec(Classe::Illisible, "paramètres scrypt : r ou p trop grand"));
        };
        if p > PR_MAXIMAL / r {
            return Err(memoire_max());
        }
        if 16 * r <= 63 && n >= 1 << (16 * r) {
            return Err(memoire_max());
        }
        let memoire = 128 * p * r + 128 * r * (n + 2);
        if memoire > u128::from(SCRYPT_MAXMEM) {
            return Err(memoire_max());
        }
        // `n` est une puissance de 2 sous 2^64 : son logarithme, sous 64, tient dans un octet.
        let Ok(log_n) = u8::try_from(kdf.n.trailing_zeros()) else { return Err(parametres_incompatibles()) };
        scrypt::Params::new(log_n, r32, p32, 32).map(ParametresDuCoffre).map_err(|_| parametres_incompatibles())
    }
}

// ------------------------------------------------------------- le poste et ses chemins

// LE MOT DE PASSE TAPE OUVRE TOUT.
// La ou la cle du poste n'ouvre pas le coffre -- un autre compte, un AppData virtuel --, le mot de passe
// du logiciel tape par un humain pour CETTE commande l'ouvre, pour tout ce qu'elle lit : consultation, envois,
// verification des comptes, releves, depots. Il arrive par la demande (`motdepasse` d'une route) ou par
// `PUPPETPAIE_MOTDEPASSE`, la variable que les fenetres posent apres l'avoir fait taper. Il ne change rien au poste
// et ne s'ecrit nulle part. Par fil, et le temps d'une route : la fenetre sert ses routes dans son
// processus, une par fil a la fois, et `routes::commande` remet en sortant ce qu'il a trouve, quoi qu'il arrive ;
// les tests, chacun sur son fil, ne se le transmettent pas.
thread_local! {
    static TAPE: std::cell::RefCell<Option<Secret>> = const { std::cell::RefCell::new(None) };
}

/// Retient, pour cette commande, le mot de passe du logiciel qu'un humain vient de taper.
pub fn retenir_mot_de_passe_tape(motdepasse: &Secret) {
    if !motdepasse.devoiler().is_empty() {
        TAPE.with(|t| *t.borrow_mut() = Some(motdepasse.clone()));
    }
}

/// Oublie le mot de passe retenu pour ce fil (la fin d'une commande, ou d'un test).
pub fn oublier_mot_de_passe_tape() {
    TAPE.with(|t| *t.borrow_mut() = None);
}

/// Le mot de passe du logiciel qu'un humain a tape pour cette route (`demande::autoriser_acte` le retient), et rien
/// d'autre : ni la variable, ni la seance. Le geste qui a besoin de l'actuel (le changer, le retirer) le prend ici quand la
/// charge ne le porte pas.
pub fn mot_de_passe_retenu() -> Option<Secret> {
    TAPE.with(|t| t.borrow().clone())
}

/// LES COFFRES QUE LA FENETRE TIENT OUVERTS : le mot de passe du logiciel tape a l'ouverture d'une compagnie, par le
/// chemin de son coffre, pour tout ce processus (ses routes et sa veille), jusqu'a ce qu'elle la lache (`lacher_ouvert`).
/// En memoire seulement : rien ne s'en ecrit.
static TENUS: std::sync::Mutex<BTreeMap<String, Secret>> = std::sync::Mutex::new(BTreeMap::new());

fn tenus() -> std::sync::MutexGuard<'static, BTreeMap<String, Secret>> {
    // Un fil tombe en tenant le verrou ne change rien a ce qui est tenu : la table se relit telle quelle.
    match TENUS.lock() {
        Ok(t) => t,
        Err(e) => e.into_inner(),
    }
}

/// Le mot de passe tape pour cette commande : celui de la demande, sinon `PUPPETPAIE_MOTDEPASSE`.
fn mot_de_passe_tape() -> Option<Secret> {
    TAPE.with(|t| t.borrow().clone()).or_else(|| env_non_vide("PUPPETPAIE_MOTDEPASSE").map(Secret::nouveau))
}

/// Le marqueur d'un dossier PORTABLE, a cote de `logiciel/` :
/// le logiciel et ses donnees voyagent ensemble -- une cle USB -- et s'ouvrent sur n'importe quel ordinateur, quel que
/// soit le systeme ; le coffre de chaque compagnie, par son mot de passe. Une installation d'avant y garde l'ancienne cle
/// du poste, qui se lit encore (`chemins_de_l_ancienne_cle`).
pub const MARQUEUR_PORTABLE: &str = "PORTABLE.json";
/// Ce que porte le marqueur : sa presence seule compte, la phrase le dit a qui ouvre le fichier. L'archive d'installation
/// de tous les systemes le porte (`moteur::publication`, l'archive d'installation), `marquer_portable` le pose (la route
/// `logiciel-rendre-portable`) ;
/// l'installeur Windows ecrit la meme phrase (`atelier/installeur/puppetpaie.nsi`).
pub const CONTENU_PORTABLE: &str = "{\"_quoi\": \"Ce dossier est une installation PORTABLE de PuppetPaie : le logiciel et ses donnees vivent ici, ensemble, et s'ouvrent sur n'importe quel ordinateur ; chaque compagnie s'y ouvre avec son mot de passe du logiciel.\"}\n";

/// Pose le marqueur portable dans l'installation `inst` (rien s'il y est) : ce que l'installeur portable y ecrit.
pub fn marquer_portable(inst: &Path) -> R<()> {
    let p = inst.join(MARQUEUR_PORTABLE);
    if p.is_file() {
        return Ok(());
    }
    // A moitie ecrit, il s'efface : sa seule presence rend l'installation portable.
    std::fs::write(&p, CONTENU_PORTABLE).map_err(|e| disque::fichiers::effacer_apres(socle::echec::du_disque(&p, &e), &p))
}

/// RENDRE PORTABLE l'installation `inst` (Leandre, 25/11/2026 : « que l'on puisse rendre portable dans le logiciel,
/// comme ça on garde le coffre, et après copier coller à la main ») : le marqueur se pose (`marquer_portable`). Le coffre
/// de chaque compagnie voyage avec elle, et ne s'ouvre que par son mot de passe du logiciel : rien d'autre a emporter.
/// Rend `false` si l'installation etait deja portable (rien ne change).
pub fn rendre_portable(inst: &Path) -> R<bool> {
    if inst.join(MARQUEUR_PORTABLE).is_file() {
        return Ok(false);
    }
    if cfg!(target_os = "wasi") {
        return Err(refus(socle::mots!("Dans le navigateur, le logiciel ne se rend pas portable. Rien n'a changé.")));
    }
    marquer_portable(inst)?;
    Ok(true)
}

/// Le dossier portable, s'il y en a un : ce qui est a cote de `logiciel/` quand il porte `PORTABLE.json`.
pub fn dossier_portable() -> Option<PathBuf> {
    let base = crate::installation::base();
    base.join(MARQUEUR_PORTABLE).is_file().then_some(base)
}

/// L'identifiant du paquet de la fenetre (`identifier` de `fenetre/tauri.conf.json`) : il nomme son dossier sous macOS.
pub const IDENTIFIANT_DU_PAQUET: &str = "fr.puppetpaie.fenetre";

/// Ou vit la cle du poste : `PUPPETPAIE_CLE` la deplace ; sinon le dossier portable (`dossier_portable`), s'il y en a
/// un ; sinon la machine, `%APPDATA%\PuppetPaie` (Windows), `~/Library/Application Support/fr.puppetpaie.fenetre`
/// (macOS) ou `$XDG_CONFIG_HOME/puppetpaie` (`~/.config/puppetpaie`).
/// Le dossier de la personne : `HOME` (vide, la racine), sinon `USERPROFILE` sous Windows, sinon ce que le systeme en dit,
/// sinon la racine.
pub fn maison_de(env: &dyn Fn(&str) -> Option<String>) -> PathBuf {
    let dit = match env("HOME") {
        Some(h) if h.is_empty() => Some("/".to_string()),
        Some(h) => Some(h),
        None if cfg!(windows) => env("USERPROFILE"),
        None => None,
    };
    match (dit, std::env::home_dir()) {
        (Some(h), _) => PathBuf::from(h),
        (None, Some(h)) => h,
        (None, None) => PathBuf::from("/"),
    }
}

/// La variable `nom` telle que le moteur la lit pour situer un dossier de la personne : `HOME` telle quelle (vide, elle
/// dit la racine), les autres si elles disent quelque chose.
pub fn env_du_poste(nom: &str) -> Option<String> {
    if nom == "HOME" {
        env_tel_quel(nom)
    } else {
        env_non_vide(nom)
    }
}

pub fn dossier_cle_de(env: &dyn Fn(&str) -> Option<String>, portable: Option<&Path>) -> PathBuf {
    let maison = || maison_de(env);
    if let Some(force) = env("PUPPETPAIE_CLE") {
        let p = match force.strip_prefix('~') {
            Some(suite) if suite.is_empty() || suite.starts_with('/') || (cfg!(windows) && suite.starts_with('\\')) => {
                PathBuf::from(format!("{}{}", affiche(&maison()), suite))
            }
            _ => PathBuf::from(force),
        };
        return normal(p);
    }
    if let Some(dossier) = portable {
        return normal(dossier.to_path_buf());
    }
    // LE DOSSIER DE CONFIGURATION DU SYSTEME, et quand la variable ne le dit pas, celui que le systeme lui donne par
    // defaut (`atelier/reference/sources/dossiers-de-configuration/`) :
    // - Windows, `APPDATA` : FOLDERID_RoamingAppData, « Default Path %APPDATA% (%USERPROFILE%\AppData\Roaming) »
    //   (Microsoft, KNOWNFOLDERID) ;
    // - macOS, `~/Library/Application Support/<identifiant du paquet>` : « Contains all app-specific data and support
    //   files » ; « all of these items should be put in a subdirectory whose name matches the bundle identifier of the
    //   app » (Apple, macOS Library Directory Details) ;
    // - ailleurs, `XDG_CONFIG_HOME` : « If $XDG_CONFIG_HOME is either not set or empty, a default equal to $HOME/.config
    //   should be used » ; un chemin relatif ne vaut rien (« If an implementation encounters a relative path in any of
    //   these variables it should consider the path invalid and ignore it ») (XDG Base Directory Specification 0.8).
    if cfg!(windows) {
        let base = match env("APPDATA") {
            Some(b) if !b.is_empty() => PathBuf::from(b),
            Some(_) | None => maison().join("AppData").join("Roaming"),
        };
        return normal(base.join("PuppetPaie"));
    }
    if cfg!(target_os = "macos") {
        return normal(maison().join("Library").join("Application Support").join(IDENTIFIANT_DU_PAQUET));
    }
    let base = match env("XDG_CONFIG_HOME") {
        Some(b) if Path::new(&b).is_absolute() => PathBuf::from(b),
        Some(_) | None => maison().join(".config"),
    };
    normal(base.join("puppetpaie"))
}

/// La variable `nom` telle que l'environnement la porte, si elle est posee et se lit.
fn env_tel_quel(nom: &str) -> Option<String> {
    match std::env::var(nom) {
        Ok(v) => Some(v),
        Err(std::env::VarError::NotPresent | std::env::VarError::NotUnicode(_)) => None,
    }
}

/// La variable `nom`, si elle dit quelque chose.
fn env_non_vide(nom: &str) -> Option<String> {
    env_tel_quel(nom).filter(|v| !v.is_empty())
}

/// Le coffre d'une compagnie, vu depuis un poste.
pub struct Coffre {
    pub racine: PathBuf,
    pub dossier_cle: PathBuf,
    /// L'instant a la minute : celui de l'horloge du moteur (`socle::temps`) quand le coffre se fait.
    pub maintenant: Moment,
    /// Les variables d'environnement des services (elles passent devant le coffre).
    pub variables: BTreeMap<String, String>,
}

impl Coffre {
    /// Le coffre de `racine` avec l'environnement de ce processus.
    pub fn du_poste(racine: impl Into<PathBuf>) -> Coffre {
        Coffre {
            racine: racine.into(),
            dossier_cle: Coffre::dossier_cle_du_poste(),
            maintenant: socle::temps::secondes().a_la_minute(),
            variables: SERVICES.iter().map(|s| s.variable).filter_map(|var| env_non_vide(var).map(|v| (var.to_string(), v))).collect(),
        }
    }

    /// Le coffre de `racine` avec la cle du poste dans `dossier_cle`, sans variable de service : celui d'une compagnie
    /// de l'installation (`routes::coffre::Poste`), et que les essais montent sans toucher a l'environnement du processus.
    pub fn sur(racine: impl Into<PathBuf>, dossier_cle: impl Into<PathBuf>, maintenant: Moment) -> Coffre {
        Coffre { racine: racine.into(), dossier_cle: dossier_cle.into(), maintenant, variables: BTreeMap::new() }
    }

    /// Le dossier de ce poste (sa cle des seances, son identite, l'ancienne cle du poste), tel que `du_poste` le trouve :
    /// sur la machine, jamais dans le dossier d'une installation portable (une seance ne voyage pas).
    pub fn dossier_cle_du_poste() -> PathBuf {
        dossier_cle_de(&env_du_poste, None)
    }

    /// L'heure de ce coffre, a laquelle la seance gardee expire.
    fn heure(&self) -> Moment {
        self.maintenant
    }

    pub fn chemin(&self) -> PathBuf {
        self.racine.join(socle::fichiers::CONFIG).join(FICHIER)
    }

    /// Ou l'ancienne cle du poste peut se trouver : le dossier portable d'abord, ou elle vivait quand l'installation
    /// l'etait (c'est elle qui scellait ses coffres, sur n'importe quel ordinateur), puis le dossier de ce poste.
    fn chemins_de_l_ancienne_cle(&self) -> Vec<PathBuf> {
        let mut chemins: Vec<PathBuf> = dossier_portable().map(|d| d.join(FICHIER_CLE)).into_iter().collect();
        let du_poste = self.dossier_cle.join(FICHIER_CLE);
        if !chemins.contains(&du_poste) {
            chemins.push(du_poste);
        }
        chemins
    }

    /// LA SEANCE GARDEE DE CE COFFRE (`ouverture-gardee-<empreinte>.bin`, a cote de la cle des seances). Une par coffre :
    /// la cle des seances sert a toutes les compagnies et a toutes les installations d'une machine ; avec une seule
    /// seance pour toutes, celle qu'on ouvrait pour l'une effacait celle de l'autre. Le nom porte l'empreinte du chemin du
    /// coffre : deux coffres ne se marchent jamais dessus ; la seance garde en plus ce chemin, et ne sert qu'a lui.
    pub fn chemin_gardee(&self) -> R<PathBuf> {
        use sha2::{Digest, Sha256};
        let h = Sha256::digest(affiche(&resoudre(&self.chemin())?).as_bytes());
        let court: String = h.iter().take(6).map(|o| format!("{:02x}", o)).collect();
        Ok(self.dossier_cle.join(format!("{}-{}.bin", GARDEE.trim_end_matches(".bin"), court)))
    }

    /// L'IDENTITE DE CE POSTE sur le Drive d'une compagnie (`FICHIER_POSTE`) : 32 chiffres hexadecimaux, les memes pour
    /// toutes les compagnies et toutes les installations du poste, et qui ne changent pas. Un poste qui avait l'ancienne
    /// cle garde l'identite qu'elle lui donnait (16 octets du SHA-256 de la cle, precedee d'un libelle propre a cet
    /// usage) : le Drive le reconnait ; un poste neuf en tire une. Elle ne livre rien et ne scelle rien.
    pub fn empreinte_du_poste(&self) -> R<String> {
        use sha2::{Digest, Sha256};
        // Une installation portable emporte son identite avec elle, comme elle emportait sa cle : sur chaque ordinateur
        // ou on la branche, elle reste le meme poste pour le Drive.
        let p = match dossier_portable() {
            Some(d) => d.join(FICHIER_POSTE),
            None => self.dossier_cle.join(FICHIER_POSTE),
        };
        let lue = |p: &Path| -> R<String> {
            let t = String::from_utf8(lire_octets(p)?).map_err(|e| socle::echec::abime(p, e))?;
            let t = t.trim().to_string();
            match t.len() == 32 && t.bytes().all(|o| o.is_ascii_hexdigit()) {
                true => Ok(t),
                false => Err(refus_a("L'identité de ce poste ne se lit pas : effacer ce fichier, il se refait (le Drive verra un poste neuf).", p)),
            }
        };
        if existe(&p)? {
            return lue(&p);
        }
        let empreinte: String = match self.anciennes_cles()?.into_iter().next() {
            Some(cle) => {
                let mut h = Sha256::new();
                h.update(b"PuppetPaie : le poste qui tient le Drive d'une compagnie\0");
                h.update(&cle);
                h.finalize().iter().take(16).map(|o| format!("{:02x}", o)).collect()
            }
            None => aleas(16)?.iter().map(|o| format!("{:02x}", o)).collect(),
        };
        dossier_de(&p)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        match options.open(&p) {
            Ok(mut f) => f.write_all(format!("{}\n", empreinte).as_bytes()).map_err(|e| disque::fichiers::effacer_apres(oserr(&e, &p), &p))?,
            // Une autre commande l'a posee entre `existe` et ici : c'est la sienne qui vaut.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return lue(&p),
            Err(e) => return Err(oserr(&e, &p)),
        }
        Ok(empreinte)
    }

    /// LES ANCIENNES CLES DU POSTE, la ou elles sont (`chemins_de_l_ancienne_cle`, dans cet ordre) : elles ne se posent
    /// plus. Une cle qui n'a pas ses 32 octets n'ouvre rien : elle ne compte pas (elle ne bloque pas ce que la cle
    /// maitresse a deja rescelle) ; un disque qui refuse de la lire remonte.
    fn anciennes_cles(&self) -> R<Vec<Vec<u8>>> {
        let mut cles = Vec::new();
        for p in self.chemins_de_l_ancienne_cle() {
            if existe(&p)? {
                let cle = lire_cle_posee(&p)?;
                if cle.len() == 32 {
                    cles.push(cle);
                }
            }
        }
        Ok(cles)
    }

    /// LA CLE DES SEANCES de ce poste, ou None ; `creer` en tire une neuve.
    fn cle_des_seances(&self, creer: bool) -> R<Option<Vec<u8>>> {
        cle_dans(&self.dossier_cle.join(FICHIER_CLE_SEANCE), creer)
    }

    // -------------------------------------------- proteger / deproteger

    /// Scelle `donnees` (le jeton de Google) par la cle maitresse : il ne se relit qu'avec le coffre ouvert.
    pub fn proteger(&self, donnees: &[u8], description: &str) -> R<Vec<u8>> {
        let (maitresse, _) = self.ouvrir_ou_lever(None)?;
        sceller(&maitresse, donnees, description.as_bytes())
    }

    /// Relit ce que `proteger` a scelle. Scelle autrefois par l'ancienne cle du poste, il se relit encore, et revient
    /// rescelle par la cle maitresse (`Deprotege::rescelle`), que l'appelant ecrit a sa place ; coffre ferme, il se
    /// rescellera a la lecture suivante.
    pub fn deproteger(&self, donnees: &[u8], description: &str) -> R<Deprotege> {
        for cle in self.anciennes_cles()? {
            match desceller(&cle, donnees, description.as_bytes()) {
                Ok(clair) => {
                    let rescelle = match self.proteger(&clair, description) {
                        Ok(o) => Some(o),
                        Err(x) if x.classe == Some(Classe::Coffre) => None,
                        Err(x) => return Err(x),
                    };
                    return Ok(Deprotege { clair, rescelle });
                }
                Err(x) if x.classe == Some(Classe::Coffre) => {}
                Err(x) => return Err(x),
            }
        }
        let (maitresse, _) = self.ouvrir_ou_lever(None)?;
        let clair = desceller(&maitresse, donnees, description.as_bytes())
            .map_err(|e| e.reformuler(|m| format!("{} Ce fichier a été scellé par un autre coffre : il faut reposer ce qu'il contenait.", m)))?;
        Ok(Deprotege { clair, rescelle: None })
    }

    // ------------------------------------------------------------ les tenus

    /// LA FENETRE TIENT CE COFFRE OUVERT avec `motdepasse`, qui l'ouvre (verifie ici), pour tout le processus. Un coffre
    /// d'avant se recrit au passage sans l'enveloppe de l'ancienne cle du poste : seul le mot de passe l'ouvre ensuite.
    pub fn tenir_ouvert(&self, motdepasse: &Secret) -> R<()> {
        if !self.verifier_ouverture(motdepasse)? {
            return Err(refus(socle::mots!("Mot de passe refusé.")));
        }
        tenus().insert(affiche(&resoudre(&self.chemin())?), motdepasse.clone());
        if let Some(contenu) = self.lire_fichier()?.filter(|c| c.enveloppes.poste.is_some()) {
            let Some(maitresse) = self.ouvrir_par(&contenu, motdepasse)? else { return Err(self.refus_ferme()) };
            let secrets = self.secrets(&contenu, &maitresse)?;
            self.enregistrer(contenu, &maitresse, &secrets)?;
        }
        Ok(())
    }

    /// La fenetre lache ce coffre : il ne s'ouvre plus sans qu'on retape le mot de passe.
    pub fn lacher_ouvert(&self) -> R<()> {
        tenus().remove(&affiche(&resoudre(&self.chemin())?));
        Ok(())
    }

    fn tenu(&self) -> R<Option<Secret>> {
        Ok(tenus().get(&affiche(&resoudre(&self.chemin())?)).cloned())
    }
}

/// Ce que `deproteger` relit, et ce qu'il faut ecrire a sa place quand il etait scelle a l'ancienne.
///
/// Ce qu'un fichier scellé par le coffre : le jeton de Google) relit, et ce qui s'écrit à sa place quand il l'était par
/// l'ancienne clé du poste.
pub struct Deprotege {
    pub clair: Vec<u8>,
    pub rescelle: Option<Vec<u8>>,
}

/// Les 32 octets de la cle `p`, ou None ; `creer` en tire de neufs.
fn cle_dans(p: &Path, creer: bool) -> R<Option<Vec<u8>>> {
        let p = p.to_path_buf();
        if existe(&p)? {
            let cle = lire_cle_posee(&p)?;
            if cle.len() != 32 {
                return Err(refus(socle::mots!(
                    "La clé {} fait {} octets au lieu de 32 : elle est abîmée. La \
                     supprimer, puis retaper le mot de passe du logiciel.",
                    affiche(&p),
                    cle.len()
                )));
            }
            return Ok(Some(cle));
        }
        if !creer {
            return Ok(None);
        }
        dossier_de(&p)?;
        if let Some(d) = p.parent() {
            permissions(d, 0o700)?;
        }
        let cle = aleas(32)?;
        // 0600 des l'ouverture, et O_EXCL : pas d'instant ou la cle se lit.
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = match options.open(&p) {
            Ok(f) => f,
            // Une autre commande l'a posee entre `existe` et ici : c'est la sienne qui vaut, sinon le
            // coffre se scellerait avec deux cles. On la relit, elle et elle seule.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return cle_dans(&p, false),
            Err(e) => return Err(oserr(&e, &p)),
        };
        f.write_all(&cle).map_err(|e| oserr(&e, &p))?;
        Ok(Some(cle))
}

impl Coffre {
    // ------------------------------------------------------------ le fichier

    /// Le coffre tel qu'il est sur le disque ; `None` s'il n'y en a pas. Un coffre d'une autre forme ou d'une autre
    /// version se refuse : il ne se convertit pas.
    fn lire_fichier(&self) -> R<Option<Contenu>> {
        let p = self.chemin();
        if !existe(&p)? {
            return Ok(None);
        }
        let brut = lire_octets(&p)?;
        let lu = match std::str::from_utf8(&brut) {
            Ok(t) => socle::forme::lire_texte::<Contenu>(t, "Le coffre ne se lit pas.").map_err(|m| m.phrase),
            Err(e) => Err(e.to_string()),
        };
        match lu {
            Ok(c) if c.version == VERSION => Ok(Some(c)),
            Ok(c) => Err(self.refus_de_format(format!("version {}", c.version))),
            Err(detail) => Err(self.refus_de_format(detail)),
        }
    }

    /// Le refus d'un coffre qui n'est pas au format de cette version : ce qu'il faut reposer ; le chemin et ce qui ne va
    /// pas a part.
    #[track_caller]
    fn refus_de_format(&self, detail: String) -> Echec {
        let a_part = Lieu { chemin: Some(affiche(&self.chemin())), detail: Some(detail), ..Lieu::default() };
        Echec { a_part: Some(a_part.into()), ..refus(
            concat!("Le coffre des mots de passe n'est pas au format de cette version : il est plus ancien, ou abîmé, et ne se \
             convertit pas. Supprimer ce fichier, avec le jeton Google et la clé de signature, fermés de la même façon ; \
             puis, dans ", droit::page!(MotsDePasse), ", reposer le mot de passe du logiciel, ceux de net-entreprises, de \
             l'Urssaf et de la boîte courriel, et relier le compte Google. Si ce poste publie les mises à jour, refaire \
             sa clé de signature."),
        ) }
    }

    /// Un coffre neuf, ferme par `motdepasse` : (cle maitresse, le contenu a ecrire).
    fn creer(&self, motdepasse: &Secret) -> R<(Vec<u8>, Contenu)> {
        let maitresse = aleas(32)?;
        let kdf = Kdf { algo: "scrypt".into(), n: SCRYPT_N, r: SCRYPT_R, p: SCRYPT_P, sel: b64(&aleas(16)?) };
        let enveloppes = Enveloppes { poste: None, motdepasse: Some(b64(&sceller(&deriver(motdepasse, &kdf)?, &maitresse, AAD_MOTDEPASSE)?)) };
        Ok((maitresse, Contenu { version: VERSION, kdf, enveloppes, fiches: BTreeMap::new(), secrets: None, logiciel_pose_le: Some(self.pose_le()) }))
    }

    /// La cle maitresse, ou None si rien ne l'ouvre ici. Le mot de passe du logiciel l'ouvre : celui qu'on donne, sinon
    /// celui qu'un humain a tape pour cette commande (`mot_de_passe_tape`) ; sinon celui que la fenetre tient pour cette
    /// compagnie ouverte (`tenir_ouvert`) ; sinon celui que la seance garde 12 h (`garder_ouverture`). La seance ouvre le
    /// coffre ; elle n'AUTORISE aucun acte reel (cela, seule `demande::autoriser_acte` le fait). Un coffre d'avant
    /// s'ouvre aussi par l'ancienne cle du poste, jusqu'a sa premiere reecriture.
    fn ouvrir(&self, contenu: &Contenu, motdepasse: Option<&Secret>) -> R<Option<Vec<u8>>> {
        if let Some(m) = self.ouvrir_a_l_ancienne(contenu)? {
            return Ok(Some(m));
        }
        let tape = mot_de_passe_tape();
        if let Some(donne) = motdepasse.filter(|m| !m.devoiler().is_empty()).or(tape.as_ref()) {
            // Un mot de passe donne qui n'ouvre pas : ni la fenetre ni la seance ne le reparent, ni ne le contredisent.
            return self.ouvrir_par(contenu, donne);
        }
        if let Some(tenu) = self.tenu()? {
            if let Some(m) = self.ouvrir_par(contenu, &tenu)? {
                return Ok(Some(m));
            }
        }
        match self.ouverture_gardee()? {
            Some(garde) => self.ouvrir_par(contenu, &garde),
            None => Ok(None),
        }
    }

    /// Le mot de passe du logiciel `motdepasse` ouvre-t-il le coffre : sa cle maitresse, ou None.
    fn ouvrir_par(&self, contenu: &Contenu, motdepasse: &Secret) -> R<Option<Vec<u8>>> {
        let (false, Some(e)) = (motdepasse.devoiler().is_empty(), &contenu.enveloppes.motdepasse) else { return Ok(None) };
        match deriver(motdepasse, &contenu.kdf).and_then(|k| desceller(&k, &d64(e)?, AAD_MOTDEPASSE)) {
            Ok(m) => Ok(Some(m)),
            Err(x) if x.classe == Some(Classe::Coffre) => Ok(None),
            Err(x) => Err(x),
        }
    }

    /// Un coffre d'avant, par l'enveloppe de l'ancienne cle du poste : sa cle maitresse, ou None.
    fn ouvrir_a_l_ancienne(&self, contenu: &Contenu) -> R<Option<Vec<u8>>> {
        let Some(e) = &contenu.enveloppes.poste else { return Ok(None) };
        for cle in self.anciennes_cles()? {
            match desceller(&cle, &d64(e)?, AAD_POSTE) {
                Ok(m) => return Ok(Some(m)),
                Err(x) if x.classe == Some(Classe::Coffre) => {}
                Err(x) => return Err(x),
            }
        }
        Ok(None)
    }

    /// Le coffre ouvert : sa cle maitresse et son contenu. Sans coffre, rien ne s'y pose avant le mot de passe du
    /// logiciel, qui le cree (`poser_ouverture`).
    fn ouvrir_ou_lever(&self, motdepasse: Option<&Secret>) -> R<(Vec<u8>, Contenu)> {
        let Some(contenu) = self.lire_fichier()? else {
            return Err(refus_a(
                "Aucun mot de passe du logiciel n'est posé : c'est lui qui ferme le coffre. Le poser d'abord (la fenêtre PuppetPaie le demande à sa première ouverture), puis recommencer. Rien n'a été posé.",
                &self.chemin(),
            ));
        };
        match self.ouvrir(&contenu, motdepasse)? {
            Some(m) => Ok((m, contenu)),
            None => Err(self.refus_ferme()),
        }
    }

    /// Le refus d'un coffre ferme : seul le mot de passe du logiciel l'ouvre.
    fn refus_ferme(&self) -> Echec {
        refus_a(
            "Le coffre est fermé : seul le mot de passe du logiciel l'ouvre. Ouvrir la compagnie dans la fenêtre PuppetPaie, \
             ou relancer la route : elle le demande dans une boîte.",
            &self.chemin(),
        )
    }

    /// LE COFFRE S'OUVRE-T-IL MAINTENANT, sans rien demander (l'ancienne cle, le mot de passe tenu par la fenetre, la
    /// seance) ? Faux sans coffre. Ce qui lit le jeton de Google dit ainsi « coffre ferme » plutot qu'« illisible ».
    pub fn est_ouvert(&self) -> R<bool> {
        match self.lire_fichier()? {
            Some(contenu) => Ok(self.ouvrir(&contenu, None)?.is_some()),
            None => Ok(false),
        }
    }

    /// Un coffre d'avant, que l'ancienne cle de ce poste ouvre encore sans mot de passe ? Vrai aussi sans coffre : il n'y
    /// a rien qui resiste.
    pub fn ouvre_a_ce_poste(&self) -> R<bool> {
        let ouvert = match self.lire_fichier()? {
            Some(contenu) => Some(self.ouvrir_a_l_ancienne(&contenu)?.is_some()),
            None => None,
        };
        Ok(ouvert.is_none_or(|o| o))
    }

    /// Les secrets du coffre, descelles : un coffre neuf n'en scelle aucun, et l'absence se parcourt.
    fn secrets(&self, contenu: &Contenu, maitresse: &[u8]) -> R<BTreeMap<String, String>> {
        let lus: Option<BTreeMap<String, String>> = contenu
            .secrets
            .as_ref()
            .map(|scelles| {
                let clair = desceller(maitresse, &d64(scelles)?, &aad_fiches(&contenu.fiches))?;
                let t = String::from_utf8(clair).map_err(|_| echec(Classe::Illisible, "Les secrets du coffre ne se lisent pas."))?;
                socle::forme::lire_texte(&t, "Les secrets du coffre ne se lisent pas.").map_err(|m| m.reclasser(Classe::Illisible))
            })
            .transpose()?;
        Ok(lus.into_iter().flatten().collect())
    }

    /// Reecrit le coffre (0600) : les fiches en clair, les secrets scelles avec elles.
    fn enregistrer(&self, contenu: Contenu, maitresse: &[u8], secrets: &BTreeMap<String, String>) -> R<PathBuf> {
        let mut c = contenu;
        c.version = VERSION;
        c.fiches.retain(|nom, _| encore_lu(nom));
        let secrets: BTreeMap<&String, &String> = secrets.iter().filter(|(nom, _)| encore_lu(nom)).collect();
        let clair = dumps(&secrets, None, false, true);
        c.secrets = Some(b64(&sceller(maitresse, clair.as_bytes(), &aad_fiches(&c.fiches))?));
        // L'enveloppe de l'ancienne cle du poste ne se recrit pas : le mot de passe du logiciel seul ouvre le coffre. Un
        // coffre d'avant qui n'a pas de mot de passe la garde, sinon plus rien ne l'ouvrirait.
        if c.enveloppes.motdepasse.is_some() {
            c.enveloppes.poste = None;
        }
        let p = self.chemin();
        dossier_de(&p)?;
        // D'un coup : une coupure au milieu laisse l'ancien coffre entier.
        disque::ecriture::ecrire_octets_sur_le_disque(&p, dumps(&c, Some(2), false, true).as_bytes())?;
        permissions(&p, 0o600)?;
        Ok(p)
    }

    // ------------------------------------------------------------- l'usage

    pub fn poser(&self, service: &str, motdepasse: &Secret, compte: Option<&str>) -> R<PathBuf> {
        let fiche = service_connu(service)?;
        let motdepasse = motdepasse.devoiler();
        if strip(motdepasse).is_empty() {
            return Err(refus(concat!("Le mot de passe est vide : rien n'a été posé. Le saisir dans ", droit::page!(MotsDePasse), ".")));
        }
        let longueur = motdepasse.chars().count();
        if longueur < LONGUEUR_MINIMALE {
            return Err(refus(format!(
                concat!("Le mot de passe « {} » n'a que {} caractère{} : c'est trop court pour un compte d'organisme. Rien n'a été \
                 posé. Le saisir de nouveau, en entier, dans ", droit::page!(MotsDePasse), "."),
                fiche.libelle,
                longueur,
                if longueur > 1 { "s" } else { "" }
            )));
        }
        // L'adresse de la boite, en minuscules ; une adresse qui ne dit rien n'en est pas une.
        let compte = compte.map(|c| strip(c).to_lowercase()).filter(|c| !c.is_empty());
        if fiche.avec_compte {
            let manque = match &compte {
                None => Some("elle manque".to_string()),
                Some(c) if !c.contains('@') || c.contains(' ') => Some(format!("{} n'en est pas une", repr_chaine(c))),
                Some(_) => None,
            };
            if let Some(manque) = manque {
                return Err(refus(socle::mots!(
                    "La boîte courriel se pose avec son adresse (compte@domaine) : {}. Rien n'a été posé.",
                    manque
                )));
            }
        }
        let (maitresse, mut contenu) = self.ouvrir_ou_lever(None)?;
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        secrets.insert(service.into(), motdepasse.into());
        contenu.fiches.insert(service.into(), FichePosee { pose_le: self.pose_le(), libelle: fiche.libelle.into(), compte });
        self.enregistrer(contenu, &maitresse, &secrets)
    }

    /// LE COFFRE EST-IL PRET A GARDER UN SECRET ? Le refus d'un coffre absent ou ferme (`ouvrir_ou_lever`), avant de demander
    /// quoi que ce soit a la personne.
    pub fn exiger_ouvert(&self) -> R<()> {
        self.ouvrir_ou_lever(None).map(|_| ())
    }

    /// REMPLACE LE SECRET `ancien` DU SERVICE PAR `nouveau`, son compte garde, quand il est pose depuis `age` au moins (le
    /// jeton d'une boite chez Microsoft). Un secret qui n'est plus `ancien` (la personne vient d'en poser un autre) reste.
    pub fn renouveler(&self, service: &str, ancien: &Secret, nouveau: &Secret, age: std::time::Duration) -> R<()> {
        service_connu(service)?;
        if !self.fiches()?.get(service).and_then(|f| self.maintenant.depuis(f.pose_le)).is_some_and(|d| d >= age) {
            return Ok(());
        }
        let (maitresse, mut contenu) = self.ouvrir_ou_lever(None)?;
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        if secrets.get(service).map(String::as_str) != Some(ancien.devoiler()) {
            return Ok(());
        }
        secrets.insert(service.into(), nouveau.devoiler().into());
        if let Some(f) = contenu.fiches.get_mut(service) {
            f.pose_le = self.pose_le();
        }
        self.enregistrer(contenu, &maitresse, &secrets).map(|_| ())
    }

    /// L'heure ou un secret se pose (`AAAA-MM-JJ HH:MM`).
    fn pose_le(&self) -> Moment {
        self.maintenant
    }

    pub fn oublier(&self, service: &str) -> R<bool> {
        service_connu(service)?;
        // Un service que le coffre ne pose pas (ou pas de coffre) : rien a oublier.
        if !self.lire_fichier()?.is_some_and(|c| c.fiches.contains_key(service)) {
            return Ok(false);
        }
        let (maitresse, mut contenu) = self.ouvrir_ou_lever(None)?;
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        contenu.fiches.remove(service);
        secrets.remove(service);
        // Un coffre d'avant sans mot de passe qui n'a plus rien s'efface ; pas s'il scelle encore le jeton de Google.
        if contenu.fiches.is_empty() && contenu.enveloppes.motdepasse.is_none() && !existe(&socle::fichiers::JETON_GOOGLE.dans(&self.racine))? {
            effacer(&self.chemin())?;
            return Ok(true);
        }
        self.enregistrer(contenu, &maitresse, &secrets)?;
        Ok(true)
    }

    /// Les fiches EN CLAIR. N'ouvre rien, ne derive rien ; un coffre d'un autre format n'en a pas.
    fn fiches(&self) -> R<BTreeMap<String, FichePosee>> {
        match self.lire_fichier() {
            Ok(Some(c)) => Ok(c.fiches),
            Ok(None) => Ok(BTreeMap::new()),
            Err(x) if x.classe == Some(Classe::Coffre) => Ok(BTreeMap::new()),
            Err(x) => Err(x),
        }
    }

    pub fn pose(&self, service: &str) -> R<bool> {
        Ok(self.fiches()?.contains_key(service))
    }

    /// Ce qui est pose, depuis quand, pour chaque service : jamais une valeur.
    pub fn services(&self) -> R<Vec<EtatService>> {
        let fiches = self.fiches()?;
        Ok(SERVICES
            .iter()
            .map(|s| {
                let f = fiches.get(s.nom);
                EtatService {
                    service: s.nom,
                    libelle: s.libelle,
                    sert_a: s.sert_a,
                    pose: f.is_some(),
                    pose_le: f.map(|f| f.pose_le.clone()),
                    variable: s.variable,
                    dans_environnement: self.variables.contains_key(s.variable),
                    compte: f.and_then(|f| f.compte.clone()),
                    avec_compte: s.avec_compte,
                }
            })
            .collect())
    }

    /// L'adresse posee avec le secret, s'il y en a une.
    pub fn compte_pose(&self, service: &str) -> R<Option<String>> {
        service_connu(service)?;
        Ok(self.fiches()?.remove(service).and_then(|f| f.compte))
    }

    /// Le mot de passe du service, ou None. L'environnement l'emporte sur le
    /// coffre. `usage` dit pourquoi il se lit : `CONSULTATION` ou `DEPOT`. `ouverture` : le mot de passe du logiciel,
    /// quand l'appelant l'a fait taper ; ce module ne le demande jamais.
    pub fn lire(&self, service: &str, usage: &str, confirme: bool, ouverture: Option<&Secret>) -> R<Option<Secret>> {
        let fiche = service_connu(service)?;
        let nom = fiche.nom;
        let usage = Usage::lu(usage)?;
        if usage == Usage::Depot && !confirme {
            return Err(socle::echec::cle(
                "Un dépôt ne puise dans le coffre qu'après confirmation d'un humain : le mois recopié, ou la réponse de la fenêtre.",
                "confirme",
            ));
        }
        if let Some(v) = self.variables.get(fiche.variable) {
            return Ok(Some(Secret::nouveau(v.clone())));
        }
        let Some(contenu) = self.lire_fichier()? else { return Ok(None) };
        if !contenu.fiches.contains_key(nom) {
            return Ok(None);
        }
        let Some(maitresse) = self.ouvrir(&contenu, ouverture)? else {
            if ouverture.is_some_and(|o| !o.devoiler().is_empty()) || mot_de_passe_tape().is_some() {
                return Err(refus_a(format!("Le secret {} est dans le coffre, mais le mot de passe du logiciel donné ne l'ouvre pas.", nom), &self.chemin()));
            }
            return Err(self.refus_ferme());
        };
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        Ok(secrets.remove(nom).filter(|s| !s.is_empty()).map(Secret::nouveau))
    }

    pub fn disponible(&self, service: &str) -> R<bool> {
        let fiche = service_connu(service)?;
        Ok(self.variables.contains_key(fiche.variable) || self.pose(service)?)
    }

    /// LES ACTES REELS PARTENT-ILS SANS LE MOT DE PASSE DU LOGICIEL ? La personne l'a choisi (`demander_aux_actes`). Le
    /// choix est scelle avec les secrets : seul qui ouvre le coffre le lit ou le change, et un fichier retouche a la main ne
    /// le pose pas. Un coffre ferme ne dit pas ce choix : le mot de passe se demande.
    pub fn actes_sans_mot_de_passe(&self) -> R<bool> {
        let Some(contenu) = self.lire_fichier()? else { return Ok(false) };
        let Some(maitresse) = self.ouvrir(&contenu, None)? else { return Ok(false) };
        Ok(self.secrets(&contenu, &maitresse)?.contains_key(ACTES_SANS_MOT_DE_PASSE))
    }

    /// DEMANDER LE MOT DE PASSE DU LOGICIEL AUX ACTES REELS (`demander`), ou ne plus le demander. `motdepasse` ouvre le
    /// coffre quand ni la fenetre ni la seance ne le tiennent ouvert.
    pub fn demander_aux_actes(&self, demander: bool, motdepasse: Option<&Secret>) -> R<PathBuf> {
        let (maitresse, contenu) = self.ouvrir_ou_lever(motdepasse)?;
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        if demander {
            secrets.remove(ACTES_SANS_MOT_DE_PASSE);
        } else {
            secrets.insert(ACTES_SANS_MOT_DE_PASSE.into(), OUI.into());
        }
        self.enregistrer(contenu, &maitresse, &secrets)
    }

    /// POSE LA CLE DE L'ASSISTANT, qui vaut chez `chez` (l'adresse de son fournisseur) et nulle part ailleurs.
    pub fn poser_la_cle_de_l_assistant(&self, cle: &Secret, chez: &str) -> R<PathBuf> {
        let (maitresse, mut contenu) = self.ouvrir_ou_lever(None)?;
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        secrets.insert(CLE_DE_L_ASSISTANT.into(), strip(cle.devoiler()).into());
        contenu.fiches.insert(CLE_DE_L_ASSISTANT.into(), FichePosee { pose_le: self.pose_le(), libelle: "Assistant".into(), compte: Some(chez.into()) });
        self.enregistrer(contenu, &maitresse, &secrets)
    }

    /// Retire la cle de l'assistant ; faux : aucune n'etait posee.
    pub fn retirer_la_cle_de_l_assistant(&self) -> R<bool> {
        if !self.fiches()?.contains_key(CLE_DE_L_ASSISTANT) {
            return Ok(false);
        }
        let (maitresse, mut contenu) = self.ouvrir_ou_lever(None)?;
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        contenu.fiches.remove(CLE_DE_L_ASSISTANT);
        secrets.remove(CLE_DE_L_ASSISTANT);
        self.enregistrer(contenu, &maitresse, &secrets)?;
        Ok(true)
    }

    /// Une cle de l'assistant est-elle posee pour `chez` ? N'ouvre rien.
    pub fn cle_de_l_assistant_posee(&self, chez: &str) -> R<bool> {
        Ok(self.fiches()?.get(CLE_DE_L_ASSISTANT).is_some_and(|f| f.compte.as_deref() == Some(chez)))
    }

    /// LA CLE DE L'ASSISTANT, si elle vaut chez `chez` ; un coffre ferme se refuse.
    pub fn cle_de_l_assistant(&self, chez: &str) -> R<Option<Secret>> {
        let Some(contenu) = self.lire_fichier()? else { return Ok(None) };
        if !contenu.fiches.get(CLE_DE_L_ASSISTANT).is_some_and(|f| f.compte.as_deref() == Some(chez)) {
            return Ok(None);
        }
        let Some(maitresse) = self.ouvrir(&contenu, None)? else { return Err(self.refus_ferme()) };
        let mut secrets = self.secrets(&contenu, &maitresse)?;
        Ok(secrets.remove(CLE_DE_L_ASSISTANT).map(Secret::nouveau))
    }

    // ------------------------------------------- le mot de passe du logiciel

    /// Pose (ou change) le mot de passe du logiciel. `ancien` ouvre le coffre qui est la, quand ni la fenetre ni la
    /// seance ne le tiennent ouvert ; sans coffre, le mot de passe le cree.
    pub fn poser_ouverture(&self, motdepasse: &Secret, ancien: Option<&Secret>) -> R<PathBuf> {
        if strip(motdepasse.devoiler()).chars().count() < LONGUEUR_MINIMALE_LOGICIEL {
            return Err(refus(socle::mots!(
                "Mot de passe du logiciel trop court : {} caractères au moins. \
                 Il n'est plus seulement un oui ou non depuis le 20/09/2026 -- il \
                 ouvre le coffre sur une machine qui n'a pas sa clé, donc qui \
                 volé le fichier peut l'essayer hors ligne. Rien n'a été posé.",
                LONGUEUR_MINIMALE_LOGICIEL
            )));
        }
        let (maitresse, mut c) = match self.lire_fichier()? {
            None => self.creer(motdepasse)?,
            Some(_) => self.ouvrir_ou_lever(ancien)?,
        };
        c.enveloppes.motdepasse = Some(b64(&sceller(&deriver(motdepasse, &c.kdf)?, &maitresse, AAD_MOTDEPASSE)?));
        c.logiciel_pose_le = Some(self.pose_le());
        let secrets = self.secrets(&c, &maitresse)?;
        self.enregistrer(c, &maitresse, &secrets)
    }

    /// Un mot de passe du logiciel a-t-il ete pose ?
    pub fn ouverture_exigee(&self) -> R<bool> {
        match self.lire_fichier() {
            Ok(c) => Ok(c.is_some_and(|c| c.enveloppes.motdepasse.is_some())),
            Err(x) if x.classe == Some(Classe::Coffre) => Ok(false),
            Err(x) => Err(x),
        }
    }

    /// Retire le mot de passe du logiciel : le coffre, qu'il ferme seul, s'efface avec lui. Tant que le coffre garde un
    /// mot de passe d'organisme ou le jeton de Google, il ne se retire pas : il se change.
    pub fn oublier_ouverture(&self, ancien: Option<&Secret>) -> R<bool> {
        if !self.lire_fichier()?.is_some_and(|c| c.enveloppes.motdepasse.is_some()) {
            return Ok(false);
        }
        let (_, c) = self.ouvrir_ou_lever(ancien)?;
        if c.fiches.keys().any(|nom| encore_lu(nom)) || existe(&socle::fichiers::JETON_GOOGLE.dans(&self.racine))? {
            return Err(refus(
                socle::mots!("Le mot de passe du logiciel ferme le coffre, qui garde les mots de passe des organismes, le lien au Drive ou la clé de l'assistant : il se change, il ne se retire pas. Rien n'a été modifié."),
            ));
        }
        effacer(&self.chemin())?;
        Ok(true)
    }

    /// Le mot de passe du logiciel est-il le bon ? L'enveloppe le dit en
    /// s'ouvrant : GCM ne connait pas le « presque ».
    pub fn verifier_ouverture(&self, motdepasse: &Secret) -> R<bool> {
        let contenu = match self.lire_fichier() {
            Ok(Some(c)) => c,
            Ok(None) => return Ok(false),
            Err(x) if x.classe == Some(Classe::Coffre) => return Ok(false),
            Err(x) => return Err(x),
        };
        // Sans enveloppe du mot de passe, aucun mot de passe n'ouvre le coffre.
        let ouvre = contenu
            .enveloppes
            .motdepasse
            .as_ref()
            .map(|e| match deriver(motdepasse, &contenu.kdf).and_then(|k| desceller(&k, &d64(e)?, AAD_MOTDEPASSE)) {
                Ok(_) => Ok(true),
                Err(x) if x.classe == Some(Classe::Coffre) => Ok(false),
                Err(x) => Err(x),
            })
            .transpose()?;
        Ok(ouvre.is_some_and(|o| o))
    }

    // -------------------------------------------- l'ouverture gardee

    /// Garde le mot de passe du logiciel jusqu'a `fin` (`AAAA-MM-JJTHH:MM`).
    /// Refuse un mot de passe qui n'ouvre pas le coffre.
    pub fn garder_ouverture(&self, motdepasse: &Secret, fin: Moment) -> R<Moment> {
        if !self.verifier_ouverture(motdepasse)? {
            return Err(refus(socle::mots!("Mot de passe du logiciel refusé : rien n'est gardé.")));
        }
        let d = Gardee { motdepasse: motdepasse.clone(), fin, coffre: affiche(&resoudre(&self.chemin())?) };
        let clair = dumps(&d, None, false, false);
        let p = self.chemin_gardee()?;
        dossier_de(&p)?;
        let cle = self.cle_des_seances(true)?.ok_or_else(|| echec(Classe::Disque, "la clé des séances de ce poste n'a pas pu être posée"))?;
        std::fs::write(&p, sceller(&cle, clair.as_bytes(), AAD_GARDEE)?).map_err(|e| oserr(&e, &p))?;
        Ok(fin)
    }

    /// La gardee dechiffree, s'il y en a une ; `CoffreIllisible` si elle ne s'ouvre pas ou ne se lit pas.
    fn gardee(&self) -> R<Option<Gardee>> {
        let p = self.chemin_gardee()?;
        let Some(cle) = self.cle_des_seances(false)? else { return Ok(None) };
        if !existe(&p)? {
            return Ok(None);
        }
        let illisible = |detail: String| Echec {
            a_part: Some(Lieu { detail: Some(detail), ..Lieu::default() }.into()),
            ..echec(Classe::CoffreIllisible, "La séance gardée ne se lit pas.")
        };
        let clair = match lire_octets(&p).and_then(|o| desceller(&cle, &o, AAD_GARDEE)) {
            Ok(c) => c,
            Err(x) if x.classe == Some(Classe::Coffre) => return Err(illisible(x.phrase)),
            Err(x) => return Err(x),
        };
        let texte = String::from_utf8(clair).map_err(|e| illisible(e.to_string()))?;
        socle::forme::lire_texte(&texte, "La séance gardée ne se lit pas.")
            .map(Some)
            .map_err(|e| e.reclasser(Classe::CoffreIllisible))
    }

    /// Le mot de passe garde, s'il y en a un, pas expire, pour CE coffre, et
    /// qu'il l'ouvre encore. Une gardee expiree ou perimee s'efface.
    pub fn ouverture_gardee(&self) -> R<Option<Secret>> {
        let d = match self.gardee() {
            Ok(Some(d)) => d,
            Ok(None) => return Ok(None),
            Err(x) if x.classe == Some(Classe::CoffreIllisible) => {
                self.oublier_ouverture_gardee()?;
                return Ok(None);
            }
            Err(x) => return Err(x),
        };
        if d.fin < self.heure() {
            self.oublier_ouverture_gardee()?;
            return Ok(None);
        }
        if d.coffre != affiche(&resoudre(&self.chemin())?) {
            return Ok(None);
        }
        if !self.verifier_ouverture(&d.motdepasse)? {
            self.oublier_ouverture_gardee()?;
            return Ok(None);
        }
        Ok(Some(d.motdepasse))
    }

    /// L'heure de fin de la gardee en cours, sans rien verifier d'autre.
    pub fn fin_ouverture_gardee(&self) -> R<Option<Moment>> {
        let d = match self.gardee() {
            Ok(Some(d)) => d,
            Ok(None) => return Ok(None),
            Err(x) if x.classe == Some(Classe::CoffreIllisible) => return Ok(None),
            Err(x) => return Err(x),
        };
        Ok(Some(d.fin).filter(|f| *f >= self.heure()))
    }

    pub fn oublier_ouverture_gardee(&self) -> R<bool> {
        let p = self.chemin_gardee()?;
        if existe(&p)? {
            std::fs::remove_file(&p).map_err(|e| oserr(&e, &p))?;
            return Ok(true);
        }
        Ok(false)
    }

    /// LE MOT DE PASSE DU LOGICIEL OUBLIE : rien ne rouvre le coffre sans lui. Le coffre s'efface, avec ce qu'il scelle
    /// (le jeton de Google) et sa seance gardee ; la compagnie se rouvre ensuite sur le choix d'un mot de passe neuf. Ses
    /// paies, ses fiches et ses declarations ne sont pas scellees : elles restent. Un coffre qu'une voie ouvre encore (la
    /// fenetre qui le tient, la seance gardee, le mot de passe tape, l'ancienne cle du poste) n'a rien d'oublie : il ne
    /// s'efface pas. Chaque voie s'essaie seule : un mot de passe tape qui n'ouvre pas ne cache pas une seance qui ouvre.
    pub fn effacer_oublie(&self) -> R<()> {
        if let Some(contenu) = self.lire_fichier()? {
            let mut voies: Vec<Secret> = Vec::new();
            voies.extend(self.tenu()?);
            voies.extend(self.ouverture_gardee()?);
            voies.extend(mot_de_passe_tape());
            let mut ouvre = self.ouvrir_a_l_ancienne(&contenu)?.is_some();
            for v in &voies {
                ouvre = ouvre || self.ouvrir_par(&contenu, v)?.is_some();
            }
            if ouvre {
                return Err(echec(Classe::Refuse, "Le mot de passe du logiciel ouvre déjà cette compagnie : rien n'est oublié, rien n'a été effacé."));
            }
        }
        effacer(&self.chemin_gardee()?)?;
        effacer(&socle::fichiers::JETON_GOOGLE.dans(&self.racine))?;
        effacer(&self.chemin())
    }
}

/// Le service du coffre nomme `service`, ou le refus d'un nom qu'aucun ne porte.
pub fn service_connu(service: &str) -> R<&'static Service> {
    if let Some(s) = SERVICES.iter().find(|s| s.nom == service) {
        return Ok(s);
    }
    let mut noms: Vec<&str> = SERVICES.iter().map(|s| s.nom).collect();
    noms.sort_unstable();
    Err(refus(socle::mots!("Service inconnu : {}. Connus : {}.", repr_chaine(service), noms.join(", "))))
}
