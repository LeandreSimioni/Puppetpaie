//! Le verrou des compteurs : le fichier `config/.compteurs.verrou` qui exclut deux attributions de numeros
//! simultanees ; son contenu dit qui le tient (`QUI pid N poste NOM JJ/MM/AAAA HH:MM:SS`).
//!
//! Un verrou est un fichier cree en exclusif ; passe `delai` secondes, ou des que le noyau de CE poste dit que le
//! processus de sa marque est parti, le detenteur est tenu pour mort et on reprend la main ; le sortant ne retire que SA
//! marque. Un numero de processus ne designe un processus que sur son poste : le dossier peut etre partage entre deux
//! postes (un partage reseau, un dossier synchronise), et la marque d'un autre poste, ou sans poste, attend son delai.

use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::echec::R;

/// Au-dela, un verrou est tenu pour abandonne (10 minutes) : une duree mesuree.
pub const DELAI_VERROU: Duration = Duration::from_secs(600);

/// Le verrou est tenu par un autre : sa marque, son age, et le delai au bout duquel il passe pour abandonne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verrouille {
    pub chemin: PathBuf,
    pub detenteur: String,
    age: AgeDuVerrou,
    delai: Duration,
}

/// L'AGE D'UN VERROU, une duree mesuree depuis la date de son fichier (`SystemTime::duration_since`) : ecoulee, ou, pour
/// un fichier date du futur (une horloge reculee), l'avance de sa date sur la montre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgeDuVerrou {
    Ecoule(Duration),
    DateDuFutur(Duration),
}

impl AgeDuVerrou {
    /// Le verrou tient-il encore, a ce `delai` ? Compte en secondes entieres, tronquees : un fichier date du futur d'une
    /// seconde au moins tient toujours ; de moins d'une seconde, il a zero seconde.
    fn tient(self, delai: Duration) -> bool {
        match self {
            AgeDuVerrou::Ecoule(d) => d.as_secs() < delai.as_secs(),
            AgeDuVerrou::DateDuFutur(d) => d.as_secs() > 0 || delai.as_secs() > 0,
        }
    }
}

/// En secondes entieres, tronquees, precedees de `-` pour une date du futur (« 12 », « -3 »).
/// Une duree en secondes : en clair.
impl crate::forme::Citable for AgeDuVerrou {
    fn citation(&self) -> crate::forme::Citation {
        crate::forme::Citation::en_clair(self)
    }
}

impl std::fmt::Display for AgeDuVerrou {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgeDuVerrou::Ecoule(d) => write!(f, "{}", d.as_secs()),
            AgeDuVerrou::DateDuFutur(d) if d.as_secs() == 0 => f.write_str("0"),
            AgeDuVerrou::DateDuFutur(d) => write!(f, "-{}", d.as_secs()),
        }
    }
}

impl Verrouille {
    /// LA PHRASE D'UN VERROU TENU, ce que fait le geste qui le tient dit par `fait` (« numérote les documents »,
    /// « restaure ce dossier depuis le Drive ») : un geste de ce poste qui tient le verrou vit (parti, son verrou se
    /// serait leve) ; celui d'un autre poste, ou d'une marque sans poste (un dossier partage), vit peut-etre, et son
    /// verrou se leve a son delai. La phrase ne nomme ni le poste (le nom d'une machine part avec un refus, dans un
    /// incident) ni le nom interne de la marque (`marque`, « restauration du Drive ») : elle dit ce que fait le geste.
    pub fn message(&self, fait: &'static str) -> crate::forme::PhraseQuiCite {
        use crate::forme::PhraseQuiCite;
        let d = detenteur_lu(&self.detenteur);
        if d.de_ce_poste() {
            return PhraseQuiCite::mots("Un autre geste ")
                .puis_mots(fait)
                .puis(crate::cite!(" sur ce poste, depuis {} s. Attendez qu'il finisse, puis refaites ce geste.", self.age));
        }
        let reste = match self.age {
            AgeDuVerrou::Ecoule(e) => self.delai.saturating_sub(e),
            AgeDuVerrou::DateDuFutur(f) => self.delai + f,
        };
        let minutes = reste.as_secs().div_ceil(60).max(1);
        let ou = match d.poste {
            Some(_) => " sur un autre poste",
            None => "",
        };
        PhraseQuiCite::mots("Un autre geste ").puis_mots(fait).puis_mots(ou).puis(crate::cite!(
            ", depuis {} s. Attendez qu'il finisse, puis refaites ce geste. S'il a été interrompu, refaites-le dans {} min : la place sera libre.",
            self.age,
            minutes
        ))
    }
}

/// Le verrou des compteurs, sous la racine de donnees.
pub const COMPTEURS: crate::fichiers::CheminRelatif = crate::fichiers::CheminRelatif::du_moteur("config/.compteurs.verrou");

/// `config/.compteurs.verrou` d'une racine de donnees.
pub fn chemin_compteurs(racine: &Path) -> PathBuf {
    COMPTEURS.dans(racine)
}

/// LA MARQUE QUE CE PROCESSUS ECRIT : `QUI pid N poste NOM JJ/MM/AAAA HH:MM:SS`, son numero (`processus::numero`) et
/// son poste (`processus::poste`) ; sans `poste NOM` si ce poste n'a pas de nom, et elle attend alors son delai partout.
pub fn marque(qui: &str, maintenant: &str) -> String {
    let pid = crate::processus::numero();
    match crate::processus::poste() {
        Some(p) => format!("{} pid {} poste {} {}", qui, pid, p, maintenant),
        None => format!("{} pid {} {}", qui, pid, maintenant),
    }
}

/// QUI TIENT LE VERROU, lu dans sa marque (`marque`) : le numero de son processus et son poste, quand elle les porte.
/// Une marque d'avant le poste (`QUI pid N JJ/MM/AAAA HH:MM:SS`) se lit sans poste ; une marque sans numero, sans l'un
/// ni l'autre.
struct Detenteur<'a> {
    pid: Option<u32>,
    poste: Option<&'a str>,
}

impl Detenteur<'_> {
    /// La marque est-elle de CE poste ? Seul alors son numero de processus designe un processus que le noyau d'ici
    /// connait.
    fn de_ce_poste(&self) -> bool {
        self.poste.is_some() && self.poste == crate::processus::poste()
    }

    /// Le noyau de ce poste dit-il que le processus de la marque est parti ? Jamais pour une marque d'un autre poste,
    /// ou sans poste, ou sans numero.
    fn parti(&self) -> bool {
        self.de_ce_poste() && self.pid.is_some_and(crate::systeme::processus_parti)
    }
}

fn detenteur_lu(marque: &str) -> Detenteur<'_> {
    let entier = Detenteur { pid: None, poste: None };
    let Some((_, apres)) = marque.rsplit_once(" pid ") else { return entier };
    let mut mots = apres.split(' ');
    let Some(pid) = mots.next().and_then(|n| n.parse().ok()) else { return entier };
    let poste = match mots.next() {
        Some("poste") => mots.next(),
        _ => None,
    };
    Detenteur { pid: Some(pid), poste }
}

fn age_du_verrou(chemin: &Path) -> std::io::Result<AgeDuVerrou> {
    let modifie = std::fs::metadata(chemin)?.modified()?;
    Ok(match SystemTime::now().duration_since(modifie) {
        Ok(d) => AgeDuVerrou::Ecoule(d),
        Err(e) => AgeDuVerrou::DateDuFutur(e.duration()),
    })
}

/// Le verrou tel que le disque le dit : son age et sa marque ; aucun s'il n'est pas sur le disque.
fn lu(chemin: &Path) -> std::io::Result<Option<(AgeDuVerrou, String)>> {
    match age_du_verrou(chemin).and_then(|age| crate::fichiers::octets(chemin).map(|b| (age, String::from_utf8_lossy(&b).trim().to_string()))) {
        Ok(l) => Ok(Some(l)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// UN VERROU ABANDONNE : plus vieux que `delai`, ou tenu par un processus de ce poste dont le noyau dit qu'il est
/// parti (`Detenteur::parti`) ; un detenteur mort ne rend jamais son verrou, on ne l'attend pas.
fn abandonne(age: AgeDuVerrou, detenteur: &str, delai: Duration) -> bool {
    !age.tient(delai) || detenteur_lu(detenteur).parti()
}

/// Prend le verrou, ou rend qui le tient. Un verrou abandonne (`abandonne` : trop vieux, ou son processus parti)
/// est leve, une fois (`lever`), puis on retente. Une erreur d'ecriture (dossier
/// absent...) est une erreur, pas un verrou tenu.
pub fn prendre(chemin: &Path, marque: &str, delai: Duration) -> R<Result<(), Verrouille>> {
    let disque = |e: std::io::Error| crate::echec::du_disque(&chemin, &e);
    let mut leve = false;
    loop {
        match OpenOptions::new().write(true).create_new(true).open(chemin) {
            Ok(mut f) => {
                f.write_all(marque.as_bytes()).map_err(disque)?;
                return Ok(Ok(()));
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                let (age, detenteur) = match lu(chemin).map_err(disque)? {
                    Some(l) => l,
                    // Disparu entre-temps : on retente.
                    None => continue,
                };
                if !abandonne(age, &detenteur, delai) || leve {
                    return Ok(Err(Verrouille { chemin: chemin.to_path_buf(), detenteur, age, delai }));
                }
                lever(chemin, &detenteur)?;
                leve = true;
            }
            Err(e) => return Err(disque(e)),
        }
    }
}

/// Le detenteur d'un verrou qui n'est plus sur le disque quand son preneur le rafraichit (`Verrou::rafraichir`).
const LEVE_PAR_UN_AUTRE: &str = "un autre preneur, qui le lève";

/// Le numero de la prochaine levee dans ce processus : il entre dans le nom ou le verrou leve est mis a part.
static LEVEES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// LEVER LE VERROU ABANDONNE QUI PORTE `abandonne`, et lui seul : deux preneurs qui l'ont juge abandonne ensemble ne le
/// levent pas deux fois. Le verrou est d'abord mis a part sous un nom a ce preneur (un renommage : un seul preneur
/// emporte un meme fichier), puis relu : c'est celui qu'on a juge abandonne, il s'efface ; c'en est un autre (un
/// preneur l'a leve et repris juste avant), il retrouve sa place, et ce preneur-ci n'a rien leve. Disparu avant d'etre
/// mis a part : un autre l'a leve.
fn lever(chemin: &Path, abandonne: &str) -> R<()> {
    let mut nom = chemin.as_os_str().to_os_string();
    nom.push(format!(".leve-{}-{}", crate::processus::numero(), LEVEES.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let a_part = PathBuf::from(nom);
    match std::fs::rename(chemin, &a_part) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(crate::echec::du_disque(chemin, &e)),
    }
    let relu = crate::fichiers::octets(&a_part).map_err(|e| crate::echec::du_disque(&a_part, &e))?;
    if String::from_utf8_lossy(&relu).trim() == abandonne {
        return crate::fichiers::effacer(&a_part);
    }
    std::fs::rename(&a_part, chemin).map_err(|e| crate::echec::du_disque(chemin, &e))
}

/// LE VERROU EST-IL TENU, sans le prendre : par qui, s'il est sur le disque et ne passe pas pour abandonne a ce `delai` ;
/// aucun sinon (un verrou abandonne se levera a la prochaine prise).
pub fn tenu(chemin: &Path, delai: Duration) -> R<Option<Verrouille>> {
    Ok(lu(chemin).map_err(|e| crate::echec::du_disque(chemin, &e))?.filter(|(age, detenteur)| !abandonne(*age, detenteur, delai)).map(|(age, detenteur)| Verrouille { chemin: chemin.to_path_buf(), detenteur, age, delai }))
}

/// Retire le verrou s'il porte encore NOTRE marque : si le delai a joue, un
/// autre l'a peut-etre repris entre-temps (ou deja retire).
pub fn rendre(chemin: &Path, marque: &str) -> R<()> {
    rendre_au_disque(chemin, marque).map_err(|e| crate::echec::du_disque(&chemin, &e))
}

/// `rendre`, tel que le disque le dit.
fn rendre_au_disque(chemin: &Path, marque: &str) -> std::io::Result<()> {
    match crate::fichiers::octets(chemin) {
        Ok(b) if String::from_utf8_lossy(&b).trim() == marque => crate::fichiers::effacer_du_disque(chemin),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Un verrou tenu : rendu a la sortie de la portee.
pub struct Verrou {
    chemin: PathBuf,
    marque: String,
    delai: Duration,
}

impl Verrou {
    pub fn prendre(chemin: &Path, marque: &str, delai: Duration) -> R<Result<Verrou, Verrouille>> {
        Ok(prendre(chemin, marque, delai)?.map(|_| Verrou { chemin: chemin.to_path_buf(), marque: marque.to_string(), delai }))
    }

    /// UN LONG PASSAGE DIT QU'IL VIT : la date du fichier redevient maintenant, et son age repart de zero ; un passage
    /// plus long que le delai ne passe donc pas pour abandonne tant qu'il se rafraichit. Un verrou qui ne porte plus
    /// notre marque (le delai a joue, un autre l'a repris) le dit, tenu par l'autre (`Verrouille`) : le passage s'arrete,
    /// l'autre le fait. Un verrou qui n'est plus sur le disque est en train d'etre leve par un autre preneur (`lever`) :
    /// il n'est plus le notre non plus.
    pub fn rafraichir(&self) -> R<Result<(), Verrouille>> {
        let disque = |e: std::io::Error| crate::echec::du_disque(&self.chemin, &e);
        let (age, detenteur) = match lu(&self.chemin).map_err(disque)? {
            Some(l) => l,
            None => (AgeDuVerrou::Ecoule(Duration::ZERO), LEVE_PAR_UN_AUTRE.to_string()),
        };
        if detenteur != self.marque {
            return Ok(Err(Verrouille { chemin: self.chemin.clone(), detenteur, age, delai: self.delai }));
        }
        OpenOptions::new().write(true).open(&self.chemin).and_then(|f| f.set_modified(SystemTime::now())).map_err(disque)?;
        Ok(Ok(()))
    }
}

impl Drop for Verrou {
    fn drop(&mut self) {
        // A la sortie de sa portee, rien ne remonte : un verrou qui ne se retire pas se note (`echec::noter_echec`, que les
        // incidents lisent), et le delai le levera.
        if let Err(e) = rendre_au_disque(&self.chemin, &self.marque) {
            crate::echec::noter_echec(Some(crate::echec::Classe::du_disque(&e)), &crate::cite!("Un verrou ne se retire pas ({}) : {}", self.chemin.display(), e));
        }
    }
}

