//! LES FICHIERS LUS EN LEUR FORME, une fois par contenu et une fois par geste : le disque rend les octets, le bord
//! (`socle::forme`) en fait la forme ou la refuse.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde::de::DeserializeOwned;
use socle::echec::R;
use socle::forme::ValeurIllisible;

/// LE FICHIER D'UNE INSTALLATION POSEE (les fiches de la compagnie : `mur::lire_fiche_posee`), lu comme
/// `lire_fichier_en_phrase`, a ceci pres : la valeur d'une case qui n'a plus la forme de son type se garde telle
/// quelle et ne dit rien (`LueOuIllisible`), une cle que la forme ne connait pas se garde et ne dit rien
/// (`ClesInconnues`). Le logiciel est doux : une valeur qu'une version precedente ou une main a ecrite ne ferme pas la
/// compagnie. Un fichier qui n'est pas du JSON, ou dont la structure d'ensemble est fausse, se refuse comme ailleurs. Les
/// donnees livrees et les charges des routes ne passent jamais par ici : elles restent strictes.
/// UNE FOIS PAR CONTENU, comme `partagee` : la forme qu'on en avait tiree sert tant que ses octets sont ceux d'alors.
/// `sauver` garde ce qui se lit encore d'un fichier dont une partie n'a plus sa forme, comme `partagee_ou_sauvee`.
#[track_caller]
pub fn lire_fichier_pose_en_phrase<T: DeserializeOwned + Send + Sync + 'static>(fichier: &Path, phrase: impl Fn(&str, &str) -> String, sauver: fn(&ValeurIllisible) -> Option<T>) -> R<Arc<T>> {
    let cle = (fichier.to_path_buf(), TypeId::of::<T>());
    let octets = crate::fichiers::octets(fichier).map_err(|e| socle::echec::du_disque(fichier, &e))?;
    // Les siennes, a part : une forme lue posee ne sert jamais a une lecture stricte du meme fichier (`partagee`).
    static POSEES: OnceLock<CacheDesFormes> = OnceLock::new();
    let cache = POSEES.get_or_init(|| Mutex::new(HashMap::new()));
    let deja = socle::memoire::tenu(cache).get(&cle).filter(|(vus, _)| **vus == octets).map(|(_, f)| f.clone());
    let f: Forme = match deja {
        Some(f) => f,
        None => {
            let texte = std::str::from_utf8(&octets).map_err(|_| socle::echec::du_disque(fichier, &std::io::Error::new(std::io::ErrorKind::InvalidData, "stream did not contain valid UTF-8")))?;
            let t: T = match socle::forme::lire_texte_pose_en_phrase(texte, phrase) {
                Ok(t) => t,
                Err(e) => match ValeurIllisible::des_octets(&octets).and_then(|v| sauver(&v)) {
                    Some(t) => t,
                    None => return Err(e),
                },
            };
            let f: Forme = Arc::new(t);
            socle::fichiers::ranger(cache, cle, (Arc::new(octets), f.clone()));
            f
        }
    };
    f.downcast::<T>().map_err(|_| socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::du_logiciel!("Une forme partagée n'a pas le type de sa lecture.")))
}

/// Le fichier JSON `fichier` lu en `T` (`lire_texte`, du texte que rend `fichiers::texte`). Le disque qui refuse se dit par `echec::du_disque` ; une forme fausse par `phrase`, le
/// chemin du fichier, la cle et le detail a part.
#[track_caller]
pub fn lire_fichier<T: DeserializeOwned>(fichier: &Path, phrase: &str) -> R<T> {
    let texte = match crate::fichiers::texte(fichier) { Ok(t) => t, Err(e) => return Err(socle::echec::du_disque(fichier, &e)) };
    socle::forme::lire_texte_du_fichier(fichier, &texte, phrase)
}

/// `lire_en_phrase`, du fichier JSON `fichier` (`fichiers::texte`) ;
/// le disque qui refuse se dit par `echec::du_disque`.
#[track_caller]
pub fn lire_fichier_en_phrase<T: DeserializeOwned>(fichier: &Path, phrase: impl Fn(&str, &str) -> String) -> R<T> {
    let texte = match crate::fichiers::texte(fichier) { Ok(t) => t, Err(e) => return Err(socle::echec::du_disque(fichier, &e)) };
    socle::forme::lire_texte_en_phrase(&texte, phrase)
}

/// Une forme lue, rangee par son type.
type Forme = Arc<dyn Any + Send + Sync>;

/// Ce que chaque fichier lu a donne, par son chemin et le type de sa forme : ses octets d'alors, et sa forme.
type CacheDesFormes = Mutex<HashMap<(PathBuf, TypeId), (Arc<Vec<u8>>, Forme)>>;

/// Les formes lues ou ecrites (`partagee`, `ecrite`), par contenu.
fn formes() -> &'static CacheDesFormes {
    static CACHE: OnceLock<CacheDesFormes> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// LE FICHIER `chemin` VIENT D'ETRE ECRIT DES OCTETS `octets`, TIRES DE `forme` (`ecriture::ecrire_forme`) : sa lecture
/// (`partagee`) la rend sans relire le fichier, pendant le geste comme apres, tant que ses octets sont ceux-la.
pub(crate) fn ecrite<T: Send + Sync + 'static>(chemin: &Path, octets: Vec<u8>, forme: Arc<T>) {
    let cle = (chemin.to_path_buf(), TypeId::of::<T>());
    socle::fichiers::ranger(formes(), cle.clone(), (Arc::new(octets), forme.clone() as Forme));
    change_pendant_le_geste(chemin);
    garder_dans_le_geste(cle, Some(forme));
}

/// UN FICHIER LU EN SA FORME `T`, UNE FOIS PAR CONTENU : hors d'un geste, le fichier se relit a chaque fois (ses octets),
/// et la forme qu'on en avait tiree ne sert que si ses octets sont exactement ceux d'alors. Rien ne se lit perime, quel
/// que soit qui l'a ecrit et quand (une autre fenetre, une restauration, une cle USB aux dates a deux secondes pres) :
/// seule la lecture s'epargne. PENDANT UN GESTE (`geste`), il se lit une fois : la lecture du geste le garde, et ce que
/// le geste ecrit ou efface (`ecriture::ecrire_json`, `ecriture::effacer`) se relit. `None` s'il n'existe pas.
/// Partage : on ne la modifie pas ; deux lectures du meme contenu rendent la meme forme (`Arc::ptr_eq`). Le disque qui
/// refuse le fichier est une panne, de sa classe (`fichiers::panne`) ; un JSON illisible se dit par `echec::du_disque`,
/// une forme fausse par `phrase`, la cle et le detail a part (`lire`) : le fichier est abime (`Classe::Abime`).
#[track_caller]
pub fn partagee<T: DeserializeOwned + Send + Sync + 'static>(chemin: &Path, phrase: &str) -> R<Option<Arc<T>>> {
    partagee_ou_sauvee(chemin, phrase, |_| None)
}

/// `partagee`, d'un fichier dont la forme sait garder ce qui se lit encore quand une de ses parties ne se lit plus
/// (`sauver`) ; `None` : elle ne le sait pas, et le fichier se refuse.
#[track_caller]
pub fn partagee_ou_sauvee<T: DeserializeOwned + Send + Sync + 'static>(chemin: &Path, phrase: &str, sauver: fn(&ValeurIllisible) -> Option<T>) -> R<Option<Arc<T>>> {
    let cle = (chemin.to_path_buf(), TypeId::of::<T>());
    let en_t = |f: Forme| f.downcast::<T>().map_err(|_| socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::du_logiciel!("Une forme partagée n'a pas le type de sa lecture.")));
    if let Some(lu) = GESTE.with(|g| g.borrow().as_ref().and_then(|l| l.get(&cle).cloned())) {
        return lu.map(en_t).transpose();
    }
    let cache = formes();
    let octets = match crate::fichiers::octets(chemin) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            garder_dans_le_geste(cle, None);
            return Ok(None);
        }
        Err(e) => return Err(socle::fichiers::panne(&e, chemin)),
    };
    let deja = socle::memoire::tenu(cache).get(&cle).filter(|(vus, _)| **vus == octets).map(|(_, f)| f.clone());
    let f = match deja {
        Some(f) => f,
        None => {
            socle::compteurs::compter(socle::compteurs::Compteur::FeuillesLues);
            let f: Forme = Arc::new(match socle::forme::lire_octets_du_fichier::<T>(chemin, &octets, phrase) {
                Ok(t) => t,
                Err(e) => match ValeurIllisible::des_octets(&octets).and_then(|v| sauver(&v)) {
                    Some(t) => t,
                    None => return Err(e),
                },
            });
            socle::fichiers::ranger(cache, cle.clone(), (Arc::new(octets), f.clone()));
            f
        }
    };
    garder_dans_le_geste(cle, Some(f.clone()));
    en_t(f).map(Some)
}

thread_local! {
    /// LA LECTURE DU GESTE EN COURS (`geste`) : chaque forme que `partagee` a servie, par son chemin et son type (`None` :
    /// absent).
    static GESTE: RefCell<Option<HashMap<(PathBuf, TypeId), Option<Forme>>>> = const { RefCell::new(None) };
}

fn garder_dans_le_geste(cle: (PathBuf, TypeId), f: Option<Forme>) {
    GESTE.with(|g| {
        if let Some(l) = g.borrow_mut().as_mut() {
            l.insert(cle, f);
        }
    });
}

/// Le geste vient d'ecrire ou d'effacer `chemin` (`ecriture::ecrire_json`, `ecriture::effacer`), ou de l'ecrire dans un
/// brouillon que ses lectures voient, ou de laisser tomber ce brouillon (`engagement::stock::Brouillon`) : ce qu'il en
/// avait lu ne vaut plus, il le relit ; un calcul sur un dossier qui le contient (`une_fois_par_geste`) se refait.
pub fn change_pendant_le_geste(chemin: &Path) {
    GESTE.with(|g| {
        if let Some(l) = g.borrow_mut().as_mut() {
            l.retain(|(p, _), _| p != chemin && !chemin.starts_with(p));
        }
    });
}

/// UN CALCUL SUR CE QUE PORTE LE DOSSIER `dossier`, FAIT UNE FOIS PAR GESTE (`geste`), rangé par son type `T` : le
/// premier appel du geste le fait, les suivants rendent le meme ; ce que le geste ecrit ou efface sous `dossier` le
/// defait (`change_pendant_le_geste`). Hors d'un geste, il se fait a chaque appel. Un calcul qui echoue ne se garde pas.
pub fn une_fois_par_geste<T: Send + Sync + 'static>(dossier: &Path, calcul: impl FnOnce() -> R<T>) -> R<Arc<T>> {
    let cle = (dossier.to_path_buf(), TypeId::of::<T>());
    if let Some(Some(f)) = GESTE.with(|g| g.borrow().as_ref().and_then(|l| l.get(&cle).cloned())) {
        return f.downcast::<T>().map_err(|_| socle::echec::refus(socle::du_logiciel!("Un calcul du geste n'a pas le type de sa lecture.")));
    }
    let t = Arc::new(calcul()?);
    garder_dans_le_geste(cle, Some(t.clone()));
    Ok(t)
}

/// UN GESTE (une route, l'etat d'un mois refait) LIT UNE FOIS ce que la compagnie porte et que `partagee` sert (les
/// engagements, leurs paies, les imprevus) : rendu par `geste`, la lecture vit tant que son garde vit, et tombe avec
/// lui ; un geste ouvert depuis un autre lit dans la lecture de celui-ci. Le geste le plus exterieur est aussi la
/// frontiere des compteurs (`compteurs`) : il les remet a zero en s'ouvrant, et fixe sa duree en se fermant.
pub struct Geste(bool);

#[must_use = "la lecture du geste ne vit que tant que son garde vit"]
pub fn geste() -> Geste {
    let exterieur = GESTE.with(|g| {
        let mut g = g.borrow_mut();
        if g.is_some() {
            return false;
        }
        *g = Some(HashMap::new());
        true
    });
    if exterieur {
        socle::compteurs::ouvrir_le_geste();
    }
    Geste(exterieur)
}

impl Drop for Geste {
    fn drop(&mut self) {
        if self.0 {
            GESTE.with(|g| *g.borrow_mut() = None);
            socle::compteurs::fermer_le_geste();
        }
    }
}
