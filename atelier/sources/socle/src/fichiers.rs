//! Lire et ecrire les fichiers, les nommer, et dire ou est le dossier du code (ce que le programme ne range pas : les
//! modeles, les gabarits).

use crate::echec::{Echec, R};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Au-dela, un cache du processus se vide (`ranger`).
pub const CACHE_MAX: usize = 512;

/// Range `v` sous `cle` dans un cache du processus. La fenetre garde le moteur charge : un cache plein se vide plutot que
/// de grossir tant que la fenetre tourne.
pub fn ranger<K: Eq + std::hash::Hash, V>(cache: &Mutex<HashMap<K, V>>, cle: K, v: V) {
    let mut c = crate::memoire::tenu(cache);
    if c.len() >= CACHE_MAX {
        c.clear();
    }
    c.insert(cle, v);
}

fn noms(chemin: &Path) -> std::io::Result<Vec<String>> {
    let mut n = Vec::new();
    for e in std::fs::read_dir(chemin)? {
        let nom = e?.file_name().to_string_lossy().into_owned();
        if nom.ends_with(".json") {
            n.push(nom);
        }
    }
    n.sort();
    Ok(n)
}

/// LES OCTETS DU FICHIER `chemin`, LUS DU DISQUE : le seul chemin des crates de l'espace vers `std::fs::read`
/// (`fabrique-pdf`, hors de l'espace et sans `socle`, lit les siens sans compter). Chaque lecture compte
/// (`compteurs::fichier_ouvert`, et pendant le calcul d'une paie, ouverte pendant un calcul), chaque fichier cherche et
/// absent aussi (`compteurs::fichier_absent`) : un fichier lu sans lui ne se verrait pas dans les compteurs d'un geste.
pub fn octets(chemin: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
    compte(std::fs::read(chemin.as_ref()))
}

/// Le texte UTF-8 du fichier `chemin`, lu du disque par `octets` (ce que fait `std::fs::read_to_string`).
pub fn texte(chemin: impl AsRef<Path>) -> std::io::Result<String> {
    String::from_utf8(octets(chemin)?).map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "stream did not contain valid UTF-8"))
}

/// LE FICHIER `chemin` OUVERT POUR EN LIRE LES OCTETS PEU A PEU (une archive, un classeur, un envoi par morceaux, une
/// en-tete) : le seul chemin du logiciel vers `std::fs::File::open` pour lire ; il compte comme `octets`.
pub fn ouvrir(chemin: impl AsRef<Path>) -> std::io::Result<std::fs::File> {
    compte(std::fs::File::open(chemin.as_ref()))
}

/// Une lecture du disque comptee : ouverte, ou cherchee et absente.
fn compte<T>(lu: std::io::Result<T>) -> std::io::Result<T> {
    match &lu {
        Ok(_) => crate::compteurs::fichier_ouvert(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => crate::compteurs::fichier_absent(),
        Err(_) => {}
    }
    lu
}

/// LE CHEMIN RESOLU d'un fichier ou d'un dossier qui existe : absolu, au bout de ses liens (`std::fs::canonicalize`) ;
/// l'erreur du systeme s'il n'existe pas. Le seul chemin du logiciel vers `canonicalize`.
#[cfg(not(target_os = "wasi"))]
pub fn resolu(chemin: &Path) -> std::io::Result<PathBuf> {
    std::fs::canonicalize(chemin)
}

/// Dans le navigateur (WASI), le systeme ne resout aucun chemin (`canonicalize` n'y existe pas) : le chemin tel quel,
/// s'il existe ; l'erreur du systeme, sinon.
#[cfg(target_os = "wasi")]
pub fn resolu(chemin: &Path) -> std::io::Result<PathBuf> {
    std::fs::metadata(chemin)?;
    Ok(chemin.to_path_buf())
}

/// LE DOSSIER TEMPORAIRE DU SYSTEME (`std::env::temp_dir`) : le seul chemin du logiciel vers lui.
#[cfg(not(target_os = "wasi"))]
pub fn dossier_temporaire() -> PathBuf {
    std::env::temp_dir()
}

/// Dans le navigateur (WASI), la bibliotheque standard n'en connait pas (`temp_dir` y panique, et la panique abandonne le
/// module) : c'est `/tmp`, que l'hote preouvre (une ecriture dans un dossier qu'il n'ouvre pas se refuse, comme
/// ailleurs un disque qui refuse).
#[cfg(target_os = "wasi")]
pub fn dossier_temporaire() -> PathBuf {
    PathBuf::from("/tmp")
}

/// `Path::exists`, compte quand le chemin manque.
pub fn existe(chemin: &Path) -> bool {
    let v = chemin.exists();
    if !v {
        crate::compteurs::fichier_absent();
    }
    v
}

/// `existe`, sans avaler le disque : seule l'absence vraie (un lien cassé compris) est `false` ; le disque qui refuse de
/// le dire se dit.
pub fn existe_lu(chemin: &Path) -> R<bool> {
    match std::fs::metadata(chemin) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            crate::compteurs::fichier_absent();
            Ok(false)
        }
        Err(e) => Err(crate::echec::du_disque(chemin, &e)),
    }
}

/// Le chemin `chemin` relatif a `base`, s'il est dessous (`Path::strip_prefix`, composant par composant) ; `None` s'il
/// n'y est pas : un etat, pas une erreur.
pub fn sous<'a>(chemin: &'a Path, base: &Path) -> Option<&'a Path> {
    let mut reste = chemin.components();
    base.components().all(|b| reste.next() == Some(b)).then(|| reste.as_path())
}

/// `chemin` est-il sur le disque (un lien compte, sans le suivre) ? Le disque qui refuse de le dire se dit.
pub fn present(chemin: &Path) -> R<bool> {
    match std::fs::symlink_metadata(chemin) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(crate::echec::du_disque(chemin, &e)),
    }
}

/// EFFACE `chemin`, un fichier ou un dossier entier : un chemin qui n'existe pas est deja efface ; le disque qui refuse
/// se dit (`echec::du_disque`).
pub fn effacer(chemin: &Path) -> R<()> {
    effacer_du_disque(chemin).map_err(|e| crate::echec::du_disque(chemin, &e))
}

/// `effacer`, tel que le disque le dit.
pub(crate) fn effacer_du_disque(chemin: &Path) -> std::io::Result<()> {
    let fait = match std::fs::symlink_metadata(chemin) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(chemin),
        Ok(_) => std::fs::remove_file(chemin),
        Err(e) => Err(e),
    };
    match fait {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        autre => autre,
    }
}

/// UN RESTE QU'ON EFFACE APRES COUP, quand ce qu'il fallait faire est fait (ou a la sortie d'une portee, ou rien ne
/// remonte) : un echec n'y defait rien ; il se note (`echec::noter_echec`, que les incidents lisent), et le reste s'efface
/// la fois suivante.
pub fn effacer_apres_coup(chemin: &Path) {
    if let Err(e) = effacer_du_disque(chemin) {
        crate::echec::noter_echec(Some(crate::echec::Classe::du_disque(&e)), &format!("Un reste ne s'efface pas ({}) : {}", chemin.display(), e));
    }
}

/// UN NETTOYAGE APRES UN ECHEC : `effacer(chemin)`, et l'echec `premier` rendu ; si le nettoyage lui-meme echoue, sa
/// phrase suit celle du premier, qui garde sa classe.
pub fn effacer_apres(premier: crate::echec::Echec, chemin: &Path) -> crate::echec::Echec {
    match effacer(chemin) {
        Ok(()) => premier,
        Err(nettoyage) => premier.reformuler(|p| format!("{}\n{}", p, nettoyage.phrase)),
    }
}

/// Les `.json` d'un dossier, tries ; `None` s'il n'existe pas ; le disque qui refuse se dit (`echec::du_disque`).
pub fn lister(dossier: &Path) -> R<Option<Vec<PathBuf>>> {
    match noms(dossier) {
        Ok(n) => Ok(Some(n.into_iter().map(|x| dossier.join(x)).collect())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(crate::echec::du_disque(dossier, &e)),
    }
}

/// Ce que porte un dossier (fichiers et dossiers), trie par chemin ; `None` s'il n'existe pas ; le disque qui refuse
/// de le lire se dit (`echec::du_disque`).
pub fn entrees(dossier: &Path) -> R<Option<Vec<PathBuf>>> {
    let lus = match std::fs::read_dir(dossier) {
        Ok(lus) => lus,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(crate::echec::du_disque(dossier, &e)),
    };
    let mut v = Vec::new();
    for e in lus {
        v.push(e.map_err(|e| crate::echec::du_disque(dossier, &e))?.path());
    }
    v.sort();
    Ok(Some(v))
}

/// Un fichier ou un dossier qu'un dossier du disque porte sous le nom d'un mois : c'est la porte par laquelle le nom lu
/// sur le disque devient un mois (`Mois::du_nom`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NommeDUnMois {
    pub mois: crate::mois::Mois,
    pub chemin: PathBuf,
}

/// Ce que `dossier` porte sous le nom d'un mois, trie par chemin (aucun s'il n'existe pas) : les fichiers
/// `AAAA-MM.<extension>`, ou, sans extension, les dossiers `AAAA-MM`. Le disque qui refuse de le lire se dit.
pub fn nommes_d_un_mois(dossier: &Path, extension: Option<&str>) -> R<Vec<NommeDUnMois>> {
    Ok(entrees(dossier)?
        .into_iter()
        .flatten()
        .filter_map(|chemin| {
            let mois = match extension {
                Some(x) => chemin.extension().filter(|e| *e == x).and(chemin.file_stem()).and_then(crate::mois::Mois::du_nom),
                None => chemin.file_name().and_then(crate::mois::Mois::du_nom).filter(|_| chemin.is_dir()),
            };
            mois.map(|mois| NommeDUnMois { mois, chemin })
        })
        .collect())
}

/// Le dossier des referentiels livres (`donnees/`) : `PUPPETPAIE_CODE`, que tout programme pose au demarrage
/// (`compagnie::installation::fixer_le_code`, qui refuse en la nommant s'il ne trouve aucun dossier). Non posee, c'est un
/// test de `cargo` qui lit le code dans son processus, sans programme : celui du depot qui le compile.
pub fn dossier_du_code() -> PathBuf {
    match std::env::var_os("PUPPETPAIE_CODE") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees"),
    }
}

/// La signature d'un fichier : (date de modification en ns, taille), ou `None` pour un fichier absent (rien ne se garde
/// de lui) ; un fichier qui ne dit pas sa date (illisible, d'avant 1970) se refuse. Les donnees livrees ne se signent
/// pas : elles sont rangees dans le programme (`forme::livree`).
pub fn signature(chemin: &Path) -> R<Option<(u128, u64)>> {
    crate::compteurs::compter(crate::compteurs::Compteur::Signatures);
    if !chemin.is_file() {
        crate::compteurs::fichier_absent();
        return Ok(None);
    }
    let a_part = |detail: String| crate::echec::Lieu { chemin: Some(chemin.to_string_lossy().into_owned()), detail: Some(detail), ..Default::default() };
    let illisible = |e: std::io::Error| crate::echec::refus_avec("Un fichier ne dit pas sa date.", a_part(e.to_string()));
    let m = std::fs::metadata(chemin).map_err(illisible)?;
    let d = m.modified().map_err(illisible)?.duration_since(std::time::UNIX_EPOCH).map_err(|e| {
        crate::echec::refus_avec("Un fichier est daté d'avant 1970 : régler la date du fichier.", a_part(format!("{} s avant 1970", e.duration().as_secs())))
    })?;
    Ok(Some((d.as_nanos(), m.len())))
}

/// Un texte cite dans un message : entre guillemets simples (doubles s'il porte une apostrophe et aucun guillemet),
/// echappe.
pub fn repr(s: &str) -> String {
    let guillemet = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::from(guillemet);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == guillemet => {
                out.push('\\');
                out.push(c);
            }
            c if !imprimable(c) => {
                let n = c as u32;
                if n < 0x100 {
                    out.push_str(&format!("\\x{:02x}", n));
                } else if n < 0x10000 {
                    out.push_str(&format!("\\u{:04x}", n));
                } else {
                    out.push_str(&format!("\\U{:08x}", n));
                }
            }
            c => out.push(c),
        }
    }
    out.push(guillemet);
    out
}

/// Ni controle, ni separateur (hors espace), ni format,
/// ni usage prive. Les points de code non attribues ne sont pas connus ici.
pub fn imprimable(c: char) -> bool {
    let n = c as u32;
    if c == ' ' {
        return true;
    }
    !(c.is_control()
        || c.is_whitespace()
        || matches!(n, 0xad | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x8e2 | 0x180e | 0x200b..=0x200f | 0x202a..=0x202e
            | 0x2060..=0x2064 | 0x2066..=0x206f | 0xfeff | 0xfff9..=0xfffb | 0x110bd | 0x1d173..=0x1d17a | 0xe0001 | 0xe0020..=0xe007f
            | 0xe000..=0xf8ff | 0xf0000..=0x10ffff | 0xfdd0..=0xfdef)
        || n & 0xfffe == 0xfffe)
}

// ------------------------------------------------ les refus d'une donnee lue
//
// Un fichier ou une demande dont un champ manque ou n'a pas la forme attendue :
// la phrase nomme le champ, ce qui etait attendu et ce qui a ete lu.

/// « champ 'prenom' absent » : une cle qu'une donnee du logiciel devait porter (un bareme, une ligne calculee, un
/// fichier qu'il a ecrit). Rien que la compagnie puisse dire : un defaut. Une case qu'elle n'a pas dite : `manque`.
#[track_caller]
pub fn absent(cle: &str) -> Echec {
    crate::echec::cle("Il manque une donnée attendue.", cle)
}

/// UNE CASE QUE LA COMPAGNIE N'A PAS DITE (celle d'une fiche, d'une saisie, d'une demande), et que l'acte exige : un
/// manque (`Classe::Manque`), qui se demande, pas un defaut du logiciel. La cle va a part.
#[track_caller]
pub fn manque(cle: &str) -> Echec {
    crate::echec::cle("Il manque une donnée attendue.", cle).reclasser(crate::echec::Classe::Manque)
}

/// Une valeur dite en francais, depuis son nom de type (`NoneType`, `bool`, `int`, `float`, `str`, `list`, `dict`).
pub fn nature(nom_type: &str) -> &'static str {
    match nom_type {
        "dict" => "un objet",
        "list" | "tuple" => "une liste",
        "str" => "un texte",
        "int" => "un nombre entier",
        "float" => "un nombre",
        "bool" => "un booléen",
        "NoneType" => "null",
        _ => "une valeur d'une autre forme",
    }
}

/// « un objet est attendu, lu : une liste ».
pub fn attendu(quoi: &str, nom_type: &str) -> String {
    let accord = if quoi.starts_with("une ") { "e" } else { "" };
    format!("{} est attendu{}, lu : {}", quoi, accord, nature(nom_type))
}

/// « liste trop courte : <ce qui y etait cherche> ».
pub fn trop_courte(quoi: &str) -> String {
    format!("liste trop courte : {}", quoi)
}

/// Un nombre que l'on voudrait entier et qui ne tient pas : infini, ou hors de ce qu'un entier porte.
pub fn entier_hors_limites(n: &str) -> String {
    format!("nombre entier hors limites : {}", n)
}

/// Le refus du disque : « fichier introuvable : '<chemin>' », « accès refusé : '<chemin>' »,
/// sinon « fichier illisible : '<chemin>' : <cause du systeme> ».
pub fn panne_fichier(e: &std::io::Error, chemin: &Path) -> String {
    let c = repr(&chemin.to_string_lossy());
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("fichier introuvable : {}", c),
        std::io::ErrorKind::PermissionDenied => format!("accès refusé : {}", c),
        _ if chemin.is_dir() => format!("un dossier, pas un fichier : {}", c),
        _ => format!("fichier illisible : {} : {}", c, e),
    }
}

/// LE DISQUE QUI REFUSE `chemin` (`panne_fichier`), une panne de sa classe (`Classe::du_disque` : `FichierAbsent`,
/// `Disque`) : la porte dit ce qui est arrive, et une panne ne se deguise pas en manque (`Echec::dit_un_manque`).
#[track_caller]
pub fn panne(e: &std::io::Error, chemin: &Path) -> crate::echec::Echec {
    crate::echec::erreur(crate::echec::Classe::du_disque(e), panne_fichier(e, chemin))
}

/// « fichier introuvable : '<chemin>' ».
pub fn introuvable(chemin: &Path) -> String {
    format!("fichier introuvable : {}", repr(&chemin.to_string_lossy()))
}

/// « écriture impossible : '<chemin>' : <cause du systeme> ».
pub fn ecriture_impossible(e: &std::io::Error, chemin: &Path) -> String {
    format!("écriture impossible : {} : {}", repr(&chemin.to_string_lossy()), e)
}

/// Le dossier de la configuration d'une compagnie, sous sa racine.
pub const CONFIG: NomDeFichier = NomDeFichier::du_moteur("config");

/// Le marqueur d'une compagnie qui n'est pas la vraie (une compagnie fictive, une copie de developpement).
pub const MARQUEUR_COPIE: NomDeFichier = NomDeFichier::du_moteur("COPIE-DE-DEVELOPPEMENT.json");

/// LES FICHIERS D'ETAT DE LA MACHINE, nommes ici parce que des crates de plusieurs etages les nomment (la sauvegarde
/// ne les monte pas, `compagnie::sauvegarde::ecarte`) : le jeton Google scelle (`routes::coffre`) ; la trace de la
/// derniere ouverture et l'etape en cours d'un passage (`routes::gestes::ouverture`).
pub const JETON_GOOGLE: CheminRelatif = CheminRelatif::du_moteur("config/google-jeton.bin");
pub const TRACE_DE_L_OUVERTURE: CheminRelatif = CheminRelatif::du_moteur("config/.ouverture.json");
pub const ETAPE_DE_L_OUVERTURE: CheminRelatif = CheminRelatif::du_moteur("config/.ouverture-etape.json");
/// L'ancien etat garde de l'ouverture, a la racine de la compagnie : les versions d'avant l'ecrivaient, plus rien ne
/// l'ecrit ni ne le lit. Il porte des chemins absolus du poste : il ne se sauvegarde ni ne se compare.
pub const ETAT_DE_L_OUVERTURE: NomDeFichier = NomDeFichier::du_moteur("ouverture.etat.json");
/// L'ancien tableau garde d'une compagnie : les versions d'avant l'ecrivaient, plus rien ne l'ecrit ni ne le lit. Calcule
/// sur le poste, il ne se sauvegarde pas.
pub const TABLEAU_GARDE: CheminRelatif = CheminRelatif::du_moteur("config/.tableau.json");

/// Le modele `nom` (gabarit de contrat, de DPAE, de certificat) : celui de la compagnie (son dossier `gabarits`),
/// a defaut celui du poste (`poste`), a defaut celui livre avec le logiciel (`donnees/modeles/`). Une compagnie qui
/// ecrit ses propres clauses passe devant ; une copie de la configuration du poste sans son dossier de gabarits reste la
/// meme compagnie et garde ceux du poste (son gabarit DPAE porte son centre de medecine du travail). Une compagnie qui
/// porte `MARQUEUR_COPIE` n'emprunte rien au poste : ses documents ne prennent jamais les clauses de la compagnie reelle.
pub fn modele_de(nom: &NomDeFichier, gabarits: Option<&Path>, poste: &Path) -> PathBuf {
    let propre = match gabarits {
        Some(g) => g.to_path_buf(),
        None => poste.to_path_buf(),
    };
    let copie = propre.parent().is_some_and(|p| p.join(MARQUEUR_COPIE).is_file());
    let dossiers: Vec<&Path> = if copie { vec![&propre] } else { vec![&propre, poste] };
    for dossier in dossiers {
        if dossier.join(nom).exists() {
            return dossier.join(nom);
        }
    }
    dossier_du_code().join("modeles").join(nom)
}

/// LE NOM D'UN FICHIER, seul, sans son dossier : le fichier parti (`Contrat_ALBARET_AL3.26.01_Mai2026.pdf`), le modele
/// d'un contrat (`contrat-cddu.modele`), l'archive d'une version (`puppetpaie-2026.11.12-windows.zip`). Il n'est pas
/// vide, ne porte ni `/`, ni `\`, ni caractere nul, et n'est ni `.` ni `..`. Il peut porter `:`, un caractere permis
/// sous Mac et Linux (le Finder ecrit « Releve 03/2026.pdf » `Releve 03:2026.pdf`) ; sous Windows, un nom lu sur le
/// disque ne le porte jamais, et un nom ecrit ailleurs n'entre que par `CheminRelatif::ecrit_ailleurs`,
/// `ecrit_ailleurs::nom` ou la restauration, qui le refusent : joindre `C:` ou `C:x` y remplacerait tout le chemin. Il s'ecrit tel quel et se trie
/// par son texte.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct NomDeFichier(std::borrow::Cow<'static, str>);

impl NomDeFichier {
    /// Le nom `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<NomDeFichier> {
        if !NomDeFichier::a_sa_forme(texte) {
            return Err(crate::refus!("{} n'est pas un nom de fichier : un nom seul, sans dossier.", repr(texte)));
        }
        Ok(NomDeFichier(std::borrow::Cow::Owned(texte.to_string())))
    }

    const fn a_sa_forme(texte: &str) -> bool {
        let o = texte.as_bytes();
        if o.is_empty() || matches!(o, b"." | b"..") {
            return false;
        }
        let mut i = 0;
        while i < o.len() {
            if matches!(o[i], b'/' | b'\\' | 0) {
                return false;
            }
            i += 1;
        }
        true
    }

    /// LE NOM QUE LE MOTEUR NOMME, ecrit en Rust : une constante, dont le compilateur refuse une forme fausse.
    pub const fn du_moteur(nom: &'static str) -> NomDeFichier {
        assert!(NomDeFichier::a_sa_forme(nom), "nom de fichier mal forme");
        NomDeFichier(std::borrow::Cow::Borrowed(nom))
    }

    /// LE NOM DU FICHIER `chemin` ; un chemin qui ne finit pas par un nom (`/`, `..`) se refuse. Un nom qui n'est pas en
    /// UTF-8 garde son caractere illisible (`to_string_lossy`).
    pub fn du(chemin: &Path) -> R<NomDeFichier> {
        match chemin.file_name() {
            Some(n) => NomDeFichier::lire(&n.to_string_lossy()),
            None => Err(crate::refus!("{} ne nomme pas un fichier.", repr(&chemin.to_string_lossy()))),
        }
    }

    /// LE NOM QU'ECRIT UN AUTRE SYSTEME (un scenario du banc) : lu comme un chemin ecrit ailleurs
    /// (`CheminRelatif::ecrit_ailleurs`, qui refuse `:`), et un nom seul.
    pub fn ecrit_ailleurs(texte: &str) -> R<NomDeFichier> {
        let c = CheminRelatif::ecrit_ailleurs(texte)?;
        match c.parent() {
            None => Ok(c.nom()),
            Some(_) => Err(crate::refus!("{} n'est pas un nom de fichier : un nom seul, sans dossier.", repr(texte))),
        }
    }

    /// Le nom tel qu'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }

    /// CE NOM, SUIVI DU NOM `suite` : deux noms bout a bout en sont un (ni barre, ni caractere nul ; ni vide, ni `.`
    /// ou `..`, puisqu'aucun des deux ne l'est).
    pub fn suivi_de(&self, suite: &NomDeFichier) -> NomDeFichier {
        NomDeFichier(std::borrow::Cow::Owned(format!("{}{}", self.0, suite.0)))
    }

    /// CE NOM, SUIVI DE L'EXTENSION `extension` (`livre-de-paie-2026-mois` et `csv` : `livre-de-paie-2026-mois.csv`) :
    /// un nom, puisqu'aucun des deux n'a de barre ni n'est vide.
    pub fn avec_l_extension(&self, extension: &NomDeFichier) -> NomDeFichier {
        NomDeFichier(std::borrow::Cow::Owned(format!("{}.{}", self.0, extension.0)))
    }
}

/// Le nom d'un fichier d'une annee (`AAAA`) : il a toujours la forme d'un nom.
impl From<crate::mois::Annee> for NomDeFichier {
    fn from(a: crate::mois::Annee) -> NomDeFichier {
        NomDeFichier(std::borrow::Cow::Owned(a.to_string()))
    }
}

/// LES LECTURES D'UN NOM OU D'UN CHEMIN ECRIT AILLEURS, pour le champ d'une forme (`deserialize_with`) : une charge de
/// route qui porte un nom de fichier, un scenario du banc.
pub mod ecrit_ailleurs {
    use super::{repr, CheminRelatif, NomDeFichier};
    use serde::Deserialize;

    /// Le nom de fichier qu'une charge de route porte, lu strict : un nom seul, tel qu'il est (`NomDeFichier::lire` :
    /// ni barre, ni `.`, ni `..`), sans `:` (un prefixe de lecteur sous Windows) ; la phrase du refus dit quoi corriger.
    /// Rien ne s'y retire : `./x.pdf`, `x.pdf/`, `x\` se refusent.
    pub fn nom<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NomDeFichier, D::Error> {
        let texte = String::deserialize(d)?;
        if texte.contains(':') {
            return Err(serde::de::Error::custom(format!("{} porte « : », qu'un nom ne porte pas sous Windows : l'écrire sans.", repr(&texte))));
        }
        match NomDeFichier::lire(&texte) {
            Ok(n) => Ok(n),
            Err(e) => Err(serde::de::Error::custom(e.phrase)),
        }
    }

    /// Un nom de fichier facultatif d'un scenario du banc (`NomDeFichier::ecrit_ailleurs`).
    pub fn nom_facultatif<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<NomDeFichier>, D::Error> {
        match Option::<String>::deserialize(d)? {
            Some(t) => match NomDeFichier::ecrit_ailleurs(&t) {
                Ok(n) => Ok(Some(n)),
                Err(e) => Err(serde::de::Error::custom(e.phrase)),
            },
            None => Ok(None),
        }
    }

    /// Un chemin relatif facultatif (`CheminRelatif::ecrit_ailleurs`).
    pub fn chemin_facultatif<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<CheminRelatif>, D::Error> {
        match Option::<String>::deserialize(d)? {
            Some(t) => match CheminRelatif::ecrit_ailleurs(&t) {
                Ok(c) => Ok(Some(c)),
                Err(e) => Err(serde::de::Error::custom(e.phrase)),
            },
            None => Ok(None),
        }
    }
}

impl std::fmt::Display for NomDeFichier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<Path> for NomDeFichier {
    fn as_ref(&self) -> &Path {
        Path::new(self.texte())
    }
}

impl TryFrom<String> for NomDeFichier {
    type Error = Echec;
    fn try_from(s: String) -> R<NomDeFichier> {
        NomDeFichier::lire(&s)
    }
}

/// Le nom d'un dossier d'un mois (`AAAA-MM`) : il a toujours la forme d'un nom.
impl From<crate::mois::Mois> for NomDeFichier {
    fn from(m: crate::mois::Mois) -> NomDeFichier {
        NomDeFichier(std::borrow::Cow::Owned(m.to_string()))
    }
}

impl From<NomDeFichier> for String {
    fn from(n: NomDeFichier) -> String {
        n.0.into_owned()
    }
}

/// UN CHEMIN RELATIF a une racine que son champ dit (la compagnie, le dossier trie d'un import) :
/// `retours/depots/20260203-100000_depot-dsn_202601.txt`, `sorties/2026-06/DSN_….dsn`. Il n'est pas vide, n'a pas de
/// racine, et chacun de ses noms est un `NomDeFichier` (ni `.` ni `..`) : joint a sa racine, il y reste. IL S'ECRIT AVEC
/// DES BARRES DROITES, sur tous les systemes : Windows accepte la barre droite pour le rejoindre.
/// Il s'ecrit tel quel et se trie par son texte.
///
/// Chemin relatif : un chemin sous une racine que son champ dit (la compagnie, le dossier de la sauvegarde) : la trace
/// d'un dépôt, un fichier de la sauvegarde, une pièce du mois que la fenêtre ouvre, la copie d'un bulletin repris. Des
/// `NomDeFichier` séparés par des barres droites sur tous les systèmes, ni vide ni avec une racine ; il se fait d'un
/// chemin par `CheminRelatif::sous(racine, chemin)`, d'un chemin qu'écrit un autre système (une entrée d'archive, la
/// barre inverse lue droite, les noms vides et `.` retirés, `:` refusé sur tous les systèmes) par
/// `CheminRelatif::ecrit_ailleurs`, ou s'écrit en Rust (`CheminRelatif::du_moteur` : les fichiers que le moteur nomme
/// sous la compagnie, `config/…`, `journal/…`), et se joint à sa racine nom par nom (`dans`, la seule jointure : il
/// n'est pas un `Path`). Un dossier de premier niveau de la compagnie (`config`, `sorties`, `journal`, `historique`,
/// `retours`…) est un `NomDeFichier` : un nom seul sous la racine. Les fichiers que trie un import aussi sont des
/// chemins relatifs, au dossier trié. Le fichier qu'un refus vise (`socle::echec::Lieu::fichier`, `livree`) en est un,
/// relatif à sa racine (une table sous `donnees/`, un fichier de la compagnie) ; ce qui le situe en mots va au détail
/// du refus. Un chemin absolu du disque est un `PathBuf` ; rendu par une route, il s'écrit par
/// `socle::fichiers::ecrire_chemin` ; le fichier qu'une charge nomme (un signalement écrit à déposer, un dépôt du
/// banc), absolu ou relatif, aussi.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CheminRelatif(std::borrow::Cow<'static, str>);

impl CheminRelatif {
    /// Le chemin `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<CheminRelatif> {
        if !CheminRelatif::a_sa_forme(texte) {
            return Err(crate::refus!("{} n'est pas un chemin relatif : des noms separes par des barres droites.", repr(texte)));
        }
        Ok(CheminRelatif(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// Des noms (`NomDeFichier::a_sa_forme`) separes par des barres droites.
    const fn a_sa_forme(texte: &str) -> bool {
        let o = texte.as_bytes();
        let (mut debut, mut i) = (0, 0);
        while i <= o.len() {
            if i == o.len() || o[i] == b'/' {
                let n = i - debut;
                if n == 0 || (n == 1 && o[debut] == b'.') || (n == 2 && o[debut] == b'.' && o[debut + 1] == b'.') {
                    return false;
                }
                debut = i + 1;
            } else if matches!(o[i], b'\\' | 0) {
                return false;
            }
            i += 1;
        }
        true
    }

    /// LE CHEMIN QUE LE MOTEUR NOMME, ecrit en Rust : une constante, dont le compilateur refuse une forme fausse.
    pub const fn du_moteur(chemin: &'static str) -> CheminRelatif {
        assert!(CheminRelatif::a_sa_forme(chemin), "chemin relatif mal forme");
        CheminRelatif(std::borrow::Cow::Borrowed(chemin))
    }

    /// LE CHEMIN DE `chemin` SOUS `racine` ; un chemin qui n'y est pas, ou qui est la racine elle-meme, se refuse.
    pub fn sous(racine: &Path, chemin: &Path) -> R<CheminRelatif> {
        match sous(chemin, racine) {
            Some(rel) => CheminRelatif::du(rel),
            None => Err(crate::refus!("{} n'est pas sous {}.", repr(&chemin.to_string_lossy()), repr(&racine.to_string_lossy()))),
        }
    }

    /// LE CHEMIN RELATIF `rel`, ecrit avec des barres droites ; un chemin qui a une racine, ou qui remonte (`..`), se
    /// refuse.
    pub fn du(rel: &Path) -> R<CheminRelatif> {
        CheminRelatif::lire(&CheminRelatif::en_barres(rel))
    }

    /// LE CHEMIN QU'ECRIT UN AUTRE SYSTEME : le nom d'une entree d'archive (le `Compress-Archive` de Windows ecrit
    /// `sous\paie.dsn`), un chemin relatif lu sur le disque. La barre inverse s'y lit barre droite, et les noms vides ou
    /// `.` se retirent (`./a`, `a//b`, `a/./b` : `a`, `a/b`) ; un chemin absolu, un nom `..`, `:` (un prefixe de lecteur,
    /// `C:` ou `C:x`, que `dans` joindrait sous Windows en remplacant tout le chemin : refuse sur tous les systemes), ou
    /// rien qui reste, se refusent.
    pub fn ecrit_ailleurs(texte: &str) -> R<CheminRelatif> {
        let barres = texte.replace('\\', "/");
        if barres.starts_with('/') {
            return Err(crate::refus!("{} est un chemin absolu.", repr(texte)));
        }
        if barres.contains(':') {
            return Err(crate::refus!("{} porte « : », qu'un nom ne porte pas sous Windows.", repr(texte)));
        }
        CheminRelatif::lire(&barres.split('/').filter(|n| !n.is_empty() && *n != ".").collect::<Vec<_>>().join("/"))
    }

    /// Le chemin relatif `rel`, ecrit avec des barres droites ; un nom qui n'est pas en UTF-8 garde son caractere
    /// illisible (`to_string_lossy`).
    pub(crate) fn en_barres(rel: &Path) -> String {
        rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
    }

    /// Ce chemin, suivi du nom `nom`.
    pub fn joint(&self, nom: &NomDeFichier) -> CheminRelatif {
        CheminRelatif(std::borrow::Cow::Owned(format!("{}/{}", self.0, nom)))
    }

    /// Ce chemin, suivi du chemin `rel` : le chemin de `rel` sous celui-ci.
    pub fn suivi(&self, rel: &CheminRelatif) -> CheminRelatif {
        CheminRelatif(std::borrow::Cow::Owned(format!("{}/{}", self.0, rel.0)))
    }

    /// Le chemin du dossier qui le contient ; `None` pour un nom seul, a la racine.
    pub fn parent(&self) -> Option<CheminRelatif> {
        self.0.rsplit_once('/').map(|(d, _)| CheminRelatif(std::borrow::Cow::Owned(d.to_string())))
    }

    /// Son dernier nom : celui du fichier.
    pub fn nom(&self) -> NomDeFichier {
        let nom = match self.0.rsplit_once('/') {
            Some((_, n)) => n,
            None => &self.0,
        };
        NomDeFichier(std::borrow::Cow::Owned(nom.to_string()))
    }

    /// Le chemin tel qu'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }

    /// Ce chemin sous la racine `racine`, joint nom par nom : le separateur est celui du systeme. Aucun nom n'a de
    /// racine (ni `/`, ni `\`) ; un nom ne porte `:` que lu sur le disque d'un Mac ou d'un Linux, ou ecrit par le moteur,
    /// puisqu'un nom ecrit ailleurs passe par `ecrit_ailleurs` ou la restauration : le chemin reste sous `racine`.
    pub fn dans(&self, racine: &Path) -> PathBuf {
        self.0.split('/').fold(racine.to_path_buf(), |p, n| p.join(n))
    }
}

impl From<NomDeFichier> for CheminRelatif {
    fn from(n: NomDeFichier) -> CheminRelatif {
        CheminRelatif(n.0)
    }
}

impl std::fmt::Display for CheminRelatif {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CheminRelatif {
    type Error = Echec;
    fn try_from(s: String) -> R<CheminRelatif> {
        CheminRelatif::lire(&s)
    }
}

impl From<CheminRelatif> for String {
    fn from(c: CheminRelatif) -> String {
        c.0.into_owned()
    }
}

/// L'EMPREINTE D'UN CONTENU : son SHA-256 entier, 64 caracteres hexadecimaux minuscules (une source deposee, une
/// archive de mise a jour, un exercice clos, un etat garde). Elle ne se fait que par `des_octets` (ou `du_hachage`, pour
/// un contenu hache par morceaux) ; lue, elle refuse une autre forme. Elle s'ecrit telle quelle et se trie par son texte.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Empreinte(String);

impl Empreinte {
    /// L'empreinte des octets `octets`.
    pub fn des_octets(octets: &[u8]) -> Empreinte {
        Empreinte::du_hachage(Sha256::new_with_prefix(octets))
    }

    /// L'empreinte d'un contenu hache par morceaux dans `h`.
    pub fn du_hachage(h: Sha256) -> Empreinte {
        Empreinte(hexa(&h.finalize()))
    }

    /// L'empreinte du contenu du fichier `chemin`, ou la panne qui empeche de le lire.
    pub fn du_fichier(chemin: &Path) -> R<Empreinte> {
        let o = octets(chemin).map_err(|e| crate::echec::du_disque(chemin, &e))?;
        Ok(Empreinte::des_octets(&o))
    }

    /// L'empreinte `texte`, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> R<Empreinte> {
        if !est_hexa(texte, 64) {
            return Err(crate::refus!("{} n'est pas une empreinte : 64 caracteres hexadecimaux minuscules.", repr(texte)));
        }
        Ok(Empreinte(texte.to_string()))
    }

    /// SES 16 PREMIERS CARACTERES : ce que le journal ecrit d'un fichier parti.
    pub fn courte(&self) -> EmpreinteCourte {
        EmpreinteCourte(self.0[..16].to_string())
    }

    /// L'empreinte telle qu'ecrite.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Empreinte {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for Empreinte {
    type Error = Echec;
    fn try_from(s: String) -> R<Empreinte> {
        Empreinte::lire(&s)
    }
}

impl From<Empreinte> for String {
    fn from(e: Empreinte) -> String {
        e.0
    }
}

/// L'EMPREINTE COURTE D'UN CONTENU : les 16 premiers caracteres de son SHA-256, ce que le journal des envois ecrit d'un
/// fichier parti et d'un modele fige, ce qui reconnait une paie importee deja comparee, une DPAE due, l'etat d'un mois.
/// Elle ne se fait que par `Empreinte::courte` ; lue, elle refuse une autre forme ; on n'en retrouve pas l'entiere.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct EmpreinteCourte(String);

impl EmpreinteCourte {
    /// L'empreinte courte `texte`, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> R<EmpreinteCourte> {
        if !est_hexa(texte, 16) {
            return Err(crate::refus!("{} n'est pas une empreinte courte : 16 caracteres hexadecimaux minuscules.", repr(texte)));
        }
        Ok(EmpreinteCourte(texte.to_string()))
    }

    /// L'empreinte courte telle qu'ecrite.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for EmpreinteCourte {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for EmpreinteCourte {
    type Error = Echec;
    fn try_from(s: String) -> R<EmpreinteCourte> {
        EmpreinteCourte::lire(&s)
    }
}

impl From<EmpreinteCourte> for String {
    fn from(e: EmpreinteCourte) -> String {
        e.0
    }
}

/// L'EMPREINTE DE LA SAISIE D'UN MOIS : ce que le mois pose pour tous (`mois`), et ses engagements (`engagements`),
/// deux empreintes ; la raison d'un recalcul dit laquelle a change. Elle s'ecrit `<mois>:<engagements>` (les lectures
/// d'une paie, le journal des ecritures) et se relit strictement.
///
/// Empreinte d'une saisie : ce dont la saisie d'un mois est faite : ce que le mois pose pour tous (le taux du cachet),
/// et ses engagements valides, deux empreintes. `mois`, `engagements`, écrite `<mois>:<engagements>` et relue
/// strictement ; seul `engagement::stock::empreinte_de_saisie` la fait, à la demande
/// (`Stock::empreinte_de_la_saisie_du_mois`). Que portent l'état d'un mois de l'horloge, les empreintes des saisies de
/// l'année qu'un export compta note au journal des écritures (`EmpreinteNotee::Annee`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct EmpreinteDeSaisie {
    pub mois: Empreinte,
    pub engagements: Empreinte,
}

impl EmpreinteDeSaisie {
    /// L'empreinte de saisie `texte`, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> R<EmpreinteDeSaisie> {
        match texte.split_once(':') {
            Some((m, e)) => Ok(EmpreinteDeSaisie { mois: Empreinte::lire(m)?, engagements: Empreinte::lire(e)? }),
            None => Err(crate::refus!("{} n'est pas l'empreinte d'une saisie : deux empreintes separees par « : ».", repr(texte))),
        }
    }
}

impl std::fmt::Display for EmpreinteDeSaisie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.mois, self.engagements)
    }
}

impl TryFrom<String> for EmpreinteDeSaisie {
    type Error = Echec;
    fn try_from(s: String) -> R<EmpreinteDeSaisie> {
        EmpreinteDeSaisie::lire(&s)
    }
}

impl From<EmpreinteDeSaisie> for String {
    fn from(e: EmpreinteDeSaisie) -> String {
        e.to_string()
    }
}

/// Les octets `octets` en hexadecimal minuscule : l'ecriture d'une empreinte.
pub fn hexa(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{:02x}", o)).collect()
}

/// `texte` est-il fait de `longueur` caracteres hexadecimaux minuscules : la forme d'une empreinte ecrite.
pub fn est_hexa(texte: &str, longueur: usize) -> bool {
    texte.len() == longueur && texte.bytes().all(|o| matches!(o, b'0'..=b'9' | b'a'..=b'f'))
}

/// CE QUI S'ECRIT EN CHEMIN dans une reponse : un chemin du disque, absent ou non, seul ou en liste.
pub trait EcritEnChemin {
    fn ecrire<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error>;
}

impl EcritEnChemin for PathBuf {
    fn ecrire<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string_lossy())
    }
}

impl<C: EcritEnChemin> EcritEnChemin for Option<C> {
    fn ecrire<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Some(c) => c.ecrire(s),
            None => s.serialize_none(),
        }
    }
}

impl<C: EcritEnChemin> EcritEnChemin for Vec<C> {
    fn ecrire<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        struct Un<'a, C>(&'a C);
        impl<C: EcritEnChemin> serde::Serialize for Un<'_, C> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                self.0.ecrire(s)
            }
        }
        let mut seq = s.serialize_seq(Some(self.len()))?;
        for c in self {
            seq.serialize_element(&Un(c))?;
        }
        seq.end()
    }
}

/// UN CHEMIN DU DISQUE RENDU PAR UNE ROUTE (`#[serde(serialize_with = "socle::fichiers::ecrire_chemin")]`) : son texte,
/// un nom qui n'est pas en UTF-8 gardant son caractere illisible (`to_string_lossy`), pour que la reponse parte quand
/// meme : la compagnie peut etre rangee dans un tel dossier.
pub fn ecrire_chemin<C: EcritEnChemin, S: serde::Serializer>(c: &C, s: S) -> Result<S::Ok, S::Error> {
    c.ecrire(s)
}
