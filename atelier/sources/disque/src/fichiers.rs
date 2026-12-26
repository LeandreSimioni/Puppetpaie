//! Lire les fichiers et les effacer, et dire ou est le dossier du code (ce que le programme ne range pas : les modeles, les
//! gabarits).

use socle::echec::R;
use socle::fichiers::{Empreinte, NomDeFichier, MARQUEUR_COPIE};
use socle::paris::Moment;
use std::path::{Path, PathBuf};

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
        Ok(_) => socle::compteurs::fichier_ouvert(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => socle::compteurs::fichier_absent(),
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
        socle::compteurs::fichier_absent();
    }
    v
}

/// `existe`, sans avaler le disque : seule l'absence vraie (un lien cassé compris) est `false` ; le disque qui refuse de
/// le dire se dit.
pub fn existe_lu(chemin: &Path) -> R<bool> {
    match std::fs::metadata(chemin) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            socle::compteurs::fichier_absent();
            Ok(false)
        }
        Err(e) => Err(socle::echec::du_disque(chemin, &e)),
    }
}

/// `chemin` est-il sur le disque (un lien compte, sans le suivre) ? Le disque qui refuse de le dire se dit.
pub fn present(chemin: &Path) -> R<bool> {
    match std::fs::symlink_metadata(chemin) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(socle::echec::du_disque(chemin, &e)),
    }
}

/// EFFACE `chemin`, un fichier ou un dossier entier : un chemin qui n'existe pas est deja efface ; le disque qui refuse
/// se dit (`echec::du_disque`).
pub fn effacer(chemin: &Path) -> R<()> {
    effacer_du_disque(chemin).map_err(|e| socle::echec::du_disque(chemin, &e))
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
        socle::echec::noter_echec(Some(socle::echec::Classe::du_disque(&e)), &format!("Un reste ne s'efface pas ({}) : {}", chemin.display(), e));
    }
}

/// UN NETTOYAGE APRES UN ECHEC : `effacer(chemin)`, et l'echec `premier` rendu ; si le nettoyage lui-meme echoue, sa
/// phrase suit celle du premier, qui garde sa classe.
pub fn effacer_apres(premier: socle::echec::Echec, chemin: &Path) -> socle::echec::Echec {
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
        Err(e) => Err(socle::echec::du_disque(dossier, &e)),
    }
}

/// Ce que porte un dossier (fichiers et dossiers), trie par chemin ; `None` s'il n'existe pas ; le disque qui refuse
/// de le lire se dit (`echec::du_disque`).
pub fn entrees(dossier: &Path) -> R<Option<Vec<PathBuf>>> {
    let lus = match std::fs::read_dir(dossier) {
        Ok(lus) => lus,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(socle::echec::du_disque(dossier, &e)),
    };
    let mut v = Vec::new();
    for e in lus {
        v.push(e.map_err(|e| socle::echec::du_disque(dossier, &e))?.path());
    }
    v.sort();
    Ok(Some(v))
}

/// Un fichier ou un dossier qu'un dossier du disque porte sous le nom d'un mois : c'est la porte par laquelle le nom lu
/// sur le disque devient un mois (`Mois::du_nom`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NommeDUnMois {
    pub mois: socle::mois::Mois,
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
                Some(x) => chemin.extension().filter(|e| *e == x).and(chemin.file_stem()).and_then(socle::mois::Mois::du_nom),
                None => chemin.file_name().and_then(socle::mois::Mois::du_nom).filter(|_| chemin.is_dir()),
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
    socle::compteurs::compter(socle::compteurs::Compteur::Signatures);
    if !chemin.is_file() {
        socle::compteurs::fichier_absent();
        return Ok(None);
    }
    let a_part = |detail: String| socle::echec::Lieu { chemin: Some(chemin.to_string_lossy().into_owned()), detail: Some(detail), ..Default::default() };
    let illisible = |e: std::io::Error| socle::echec::refus_avec(socle::mots!("Un fichier ne dit pas sa date."), a_part(e.to_string()));
    let m = std::fs::metadata(chemin).map_err(illisible)?;
    let d = m.modified().map_err(illisible)?.duration_since(std::time::UNIX_EPOCH).map_err(|e| {
        socle::echec::refus_avec(socle::mots!("Un fichier est daté d'avant 1970 : régler la date du fichier."), a_part(format!("{} s avant 1970", e.duration().as_secs())))
    })?;
    Ok(Some((d.as_nanos(), m.len())))
}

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

/// L'EMPREINTE DU CONTENU DU FICHIER `chemin`, ou la panne qui empeche de le lire.
pub fn empreinte(chemin: &Path) -> R<Empreinte> {
    let o = octets(chemin).map_err(|e| socle::echec::du_disque(chemin, &e))?;
    Ok(Empreinte::des_octets(&o))
}

/// LA DATE DE MODIFICATION D'UN FICHIER, une donnee du dehors, lue contre le calendrier ; `None` : le systeme date le
/// fichier hors du calendrier. Son lecteur dit ce que l'absence veut dire pour lui.
pub fn mtime(m: &std::fs::Metadata) -> Option<Moment> {
    // Unix (`mtime`), Windows (`ftLastWriteTime`) et WASI (le `mtim` de chaque `filestat`) datent tout fichier.
    match m.modified() {
        Ok(t) => Moment::du_systeme(t),
        Err(e) => unreachable!("Unix, Windows et WASI datent tout fichier : {}", e),
    }
}

/// LA TAILLE D'UN FICHIER, que le systeme dit (`std::fs::metadata`).
pub fn taille(m: &std::fs::Metadata) -> socle::grandeurs::Octets {
    socle::grandeurs::Octets::lue(m.len())
}
