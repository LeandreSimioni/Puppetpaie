//! L'INSTALLATION : ce qu'est une compagnie sur le poste, et les compagnies que l'accueil propose.
//!
//! A cote du code : `prive/` (la vraie), `compagnies/*` (les autres vraies), `fictives/*` (les compagnies fictives, livrees
//! avec le logiciel). La copie de developpement (`prive-dev/`) n'est jamais proposee. Dans la demo en ligne (`demo.rs`),
//! l'accueil ne montre que les fictives. Une compagnie est une copie, une fictive (livree ou ajoutee) d'apres son
//! marqueur ; ajoutee, elle dit le jour et le chemin de son ajout (`creation.json`). En ajouter une, en supprimer une,
//! garder celles qu'on a ajoutees en demo : `routes::accueil`.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use socle::echec::R;
use disque::fichiers::dossier_du_code;
use socle::fichiers::{CheminRelatif, NomDeFichier};

/// Le journal de la fenetre, sous la racine de la compagnie qu'elle sert.
pub const JOURNAL_INTERFACE: CheminRelatif = CheminRelatif::du_moteur("journal/interface.log");
/// La memoire de l'horloge d'une fictive (`horloge`), sous la racine de la compagnie : la compagnie d'essai ne la copie
/// pas (`essai`).
pub const FICHIER_HORLOGE: CheminRelatif = CheminRelatif::du_moteur("config/horloge.json");

pub const MARQUEUR: NomDeFichier = socle::fichiers::MARQUEUR_COPIE;
/// La couleur d'une compagnie qui n'en a pas choisi : le rouge de la charte de l'accueil.
const COULEUR_DE_LA_CHARTE: CouleurDeCompagnie = CouleurDeCompagnie(std::borrow::Cow::Borrowed("#B22222"));
/// La couleur de la compagnie, sous sa racine.
const AFFICHAGE: CheminRelatif = CheminRelatif::du_moteur("config/affichage.json");
/// Ce qui appartient au poste et survit a une remise a zero.
const PROPRES_AU_POSTE: [CheminRelatif; 4] =
    [crate::incidents::DIAGNOSTIC, crate::problemes::SIGNALEMENTS, crate::incidents::INCIDENTS, JOURNAL_INTERFACE];

/// Le dossier qui porte `p`. La racine d'un disque n'a pas de dossier au-dessus d'elle : elle se porte elle-meme.
pub fn dessus(p: &Path) -> PathBuf {
    match p.parent() {
        Some(d) => d.to_path_buf(),
        None => p.to_path_buf(),
    }
}

/// Le dossier `donnees/` (le code livre : baremes, echeancier...) : `PUPPETPAIE_CODE` si elle est posee, sinon celui que
/// l'on trouve a cote du programme (`logiciel/puppetpaie.exe` -> `logiciel/donnees` ; `atelier/sources/moteur/bin/<systeme>/moteur`
/// -> `logiciel/donnees` en remontant), a defaut celui du depot qui a compile le programme : c'est le cas d'un programme
/// que `cargo` construit dans sa cible, hors du depot (les tests qui lancent `moteur`, `cargo run`).
/// Le chemin est rendu absolu et sans `..` : le moteur remonte de `moteur/` a `logiciel/` puis au depot par `parent()`.
/// Un programme qui ne sait pas ou il est, un dossier du code qui ne se resout pas, ou aucun dossier `donnees/` trouve,
/// refuse : le refus nomme `PUPPETPAIE_CODE`.
pub fn fixer_le_code() -> R<()> {
    let valide = |p: &Path| p.join("echeancier-base.json").is_file();
    let mut candidats: Vec<PathBuf> = Vec::new();
    match std::env::var_os("PUPPETPAIE_CODE").filter(|v| !v.is_empty()) {
        // Posee, elle seule : rendue absolue et sans `..` quand elle nomme un dossier.
        Some(pose) => candidats.push(PathBuf::from(pose)),
        None => {
            let exe = std::env::current_exe().map_err(|e| socle::echec::du_disque(Path::new("le programme"), &e))?;
            for a in exe.ancestors().skip(1) {
                candidats.push(a.join("donnees"));
                candidats.push(a.join(crate::maj::LOGICIEL).join("donnees"));
            }
            candidats.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees"));
        }
    }
    let Some(c) = candidats.into_iter().find(|c| valide(c)) else {
        return Err(socle::echec::refus_avec(
            "Le dossier des données du logiciel (donnees/, celui qui porte echeancier-base.json) ne se trouve ni à côté du \
             programme ni dans le dépôt qui l'a compilé : poser PUPPETPAIE_CODE sur ce dossier.",
            socle::echec::Lieu { cle: Some("PUPPETPAIE_CODE".to_string()), ..socle::echec::Lieu::default() },
        ));
    };
    let abs = disque::fichiers::resolu(&c).map_err(|e| socle::echec::du_disque(&c, &e))?;
    // Sous Windows, `canonicalize` rend un chemin `\\?\C:\...` que le reste du moteur ne compare pas.
    let abs = match abs.to_string_lossy().strip_prefix(r"\\?\") {
        Some(sans) => PathBuf::from(sans),
        None => abs.clone(),
    };
    std::env::set_var("PUPPETPAIE_CODE", abs);
    Ok(())
}

/// Le dossier du logiciel (`logiciel/`) : celui qui porte le dossier du code (`fixer_le_code` l'a rendu absolu et sans
/// `..`).
pub fn logiciel() -> PathBuf {
    dessus(&dossier_du_code())
}

/// Le dossier, sous celui de l'utilisateur (`dossier_de_l_utilisateur`), ou chaque fenetre a le sien (le profil de son
/// navigateur, le jeton de sa page) : `instance::dossier_local`.
pub const DOSSIER_DES_FENETRES: &str = "fenetres";

/// Ce qui appartient a l'utilisateur de ce poste (le profil du navigateur de chaque fenetre, `DOSSIER_DES_FENETRES`) : ni
/// dans les donnees, ni a cote du code. Le dossier des donnees de la personne, et quand la variable ne le dit pas, celui
/// que le systeme lui donne par defaut (`atelier/reference/sources/dossiers-de-configuration/`) :
/// - Windows, `LOCALAPPDATA` : FOLDERID_LocalAppData, « Default Path %LOCALAPPDATA% (%USERPROFILE%\AppData\Local) »
///   (Microsoft, KNOWNFOLDERID) ;
/// - macOS, `~/Library/Application Support/<identifiant du paquet>` : « Contains all app-specific data and support
///   files » ; « all of these items should be put in a subdirectory whose name matches the bundle identifier of the
///   app » (Apple, macOS Library Directory Details) ; l'identifiant est celui de la fenetre (`fenetre/tauri.conf.json`) ;
/// - ailleurs, `XDG_DATA_HOME` : « If $XDG_DATA_HOME is either not set or empty, a default equal to $HOME/.local/share
///   should be used » ; un chemin relatif ne vaut rien (« If an implementation encounters a relative path in any of these
///   variables it should consider the path invalid and ignore it ») (XDG Base Directory Specification 0.8).
///
/// Les installations Windows d'avant l'installeur qui propose les Documents vivaient dans ce dossier meme : c'est ainsi
/// qu'une ancienne installation se reconnait (`deplacement`).
pub fn dossier_de_l_utilisateur() -> PathBuf {
    use crate::coffre::{env_du_poste, maison_de, IDENTIFIANT_DU_PAQUET};
    if cfg!(windows) {
        let base = match env_du_poste("LOCALAPPDATA") {
            Some(b) => PathBuf::from(b),
            None => maison_de(&env_du_poste).join("AppData").join("Local"),
        };
        return base.join("PuppetPaie");
    }
    if cfg!(target_os = "macos") {
        return maison_de(&env_du_poste).join("Library").join("Application Support").join(IDENTIFIANT_DU_PAQUET);
    }
    let base = match env_du_poste("XDG_DATA_HOME") {
        Some(b) if Path::new(&b).is_absolute() => PathBuf::from(b),
        Some(_) | None => maison_de(&env_du_poste).join(".local").join("share"),
    };
    base.join("puppetpaie")
}

/// Ce qui est a cote du logiciel : `prive/`, `fictives/`, `compagnies/`, `maj/`. Le temps d'un rejeu de scenario
/// (`scenario::rejouer`), l'installation que le rejeu a montee, et elle seule.
pub fn base() -> PathBuf {
    // Un fil tombe en tenant le verrou ne change pas ce qu'il garde : la valeur se lit quand meme.
    let rejeu = match BASE_DU_REJEU.read() {
        Ok(b) => b.clone(),
        Err(tombe) => tombe.into_inner().clone(),
    };
    match rejeu {
        Some(b) => b,
        None => dessus(&logiciel()),
    }
}

/// L'INSTALLATION DU REJEU : un rejeu de scenario monte sa propre installation, et le moteur n'en lit pas d'autre -- rien
/// du depot ni du poste ou l'on rejoue. Pose et retiree par `scenario::rejouer` seulement ; un poste n'en a jamais.
static BASE_DU_REJEU: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

pub fn poser_l_installation_du_rejeu(inst: Option<PathBuf>) {
    match BASE_DU_REJEU.write() {
        Ok(mut b) => *b = inst,
        Err(tombe) => *tombe.into_inner() = inst,
    }
}

/// `inst` est l'installation d'un rejeu de scenario en cours (`poser_l_installation_du_rejeu`) : la fabrique des fictives
/// (`demo::LieuDuLogiciel::Fabrique`).
pub fn est_celle_du_rejeu(inst: &Path) -> R<bool> {
    let rejeu = match BASE_DU_REJEU.read() {
        Ok(b) => b.clone(),
        Err(tombe) => tombe.into_inner().clone(),
    };
    match rejeu {
        Some(b) => meme_dossier(&b, inst),
        None => Ok(false),
    }
}

/// `a` et `b` nomment le meme dossier (`absolu` de l'un et de l'autre) ; le disque qui ne repond pas, l'erreur remonte.
pub fn meme_dossier(a: &Path, b: &Path) -> R<bool> {
    Ok(absolu(a)? == absolu(b)?)
}

/// Le fichier `p` lu en sa forme, s'il est la : `None` sans fichier.
fn lire_s_il_est_la<T: DeserializeOwned>(p: &Path, phrase: &str) -> R<Option<T>> {
    if !p.is_file() {
        return Ok(None);
    }
    disque::forme::lire_fichier(p, phrase).map(Some)
}

/// La vraie compagnie : `prive/` a cote du code, sinon le code lui-meme.
pub fn dossier_reel() -> PathBuf {
    let voisin = PRIVE.dans(&base());
    if voisin.join(socle::fichiers::CONFIG).is_dir() {
        voisin
    } else {
        logiciel()
    }
}

/// `racine` est-elle le logiciel lui-meme (`logiciel`) ? Les chemins se comparent absolus (`absolu`).
pub fn est_le_logiciel(racine: &Path) -> R<bool> {
    Ok(absolu(racine)? == absolu(&logiciel())?)
}

pub fn est_copie(racine: &Path) -> bool {
    racine.join(MARQUEUR).is_file()
}

/// Le dossier des COMPAGNIES FICTIVES, a cote du logiciel, livrees
/// avec le logiciel, rien n'en part : leurs envois sont joues.
pub const DOSSIER_FICTIVES: &str = "fictives";
/// Le marqueur d'une compagnie fictive : `COPIE-DE-DEVELOPPEMENT.json`, dont `copie_de` commence par ceci.
pub const MARQUE_FICTIVE: &str = "compagnie fictive";

/// LE MARQUEUR D'UNE COPIE (`COPIE-DE-DEVELOPPEMENT.json`) : ce qu'elle copie (`copie_de`), quand, et ce qu'elle est.
/// Ses ecrivains : la livraison d'une fictive (`scenario::poser_livree` : « compagnie fictive <son dossier> », `quand` le
/// dernier geste rejoue, s'il en a un), le « + » de la demo (`accueil::ajouter_venant`, avec la marque `ajoutee`), le banc
/// d'essai (`scenario::rendre_simulee`), la compagnie d'essai (`essai::monter`, avec la fictive copiee, `fictive`).
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marqueur {
    pub copie_de: String,
    /// La fictive que copie une compagnie d'essai (son nom).
    #[serde(rename = "depuis", skip_serializing_if = "Option::is_none")]
    pub fictive: Option<NomDeFichier>,
    /// LA MARQUE D'UNE FICTIVE AJOUTEE (`est_ajoutee`) : `true`, sur elle seule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ajoutee: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::paris::ecrit::seconde::option")]
    pub quand: Option<socle::paris::Moment>,
    pub quoi: String,
}

/// Le marqueur de `racine` : `None` si elle n'en a pas (elle n'est pas une copie).
pub fn marqueur(racine: &Path) -> R<Option<Marqueur>> {
    lire_s_il_est_la(&racine.join(MARQUEUR), "Le marqueur de la compagnie (COPIE-DE-DEVELOPPEMENT.json) ne se lit pas.")
}

/// CE QU'UNE COPIE EST : une fictive (ses envois sont joues), la compagnie d'essai (ses depots partent en test), ou une copie
/// de developpement (aucune des deux). Le marqueur l'ecrit dans sa phrase, `copie_de`, que le logiciel ecrit lui-meme :
/// elle commence par `MARQUE_FICTIVE` ou par `essai::MARQUE_ESSAI` ; `Marqueur::sorte` est sa seule lecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SorteDeCopie {
    Fictive,
    Essai,
    Developpement,
}

impl Marqueur {
    /// La sorte de la copie, lue au debut de `copie_de`.
    pub fn sorte(&self) -> SorteDeCopie {
        if self.copie_de.starts_with(MARQUE_FICTIVE) {
            SorteDeCopie::Fictive
        } else if self.copie_de.starts_with(crate::essai::MARQUE_ESSAI) {
            SorteDeCopie::Essai
        } else {
            SorteDeCopie::Developpement
        }
    }
}

/// Ce qu'est la copie `racine`, lu de son marqueur ; `None` hors d'une copie.
pub fn sorte_de_copie(racine: &Path) -> R<Option<SorteDeCopie>> {
    Ok(marqueur(racine)?.map(|m| m.sorte()))
}

/// Une COMPAGNIE FICTIVE : son marqueur le dit (ses envois sont joues, rien n'en part).
pub fn est_fictive(racine: &Path) -> R<bool> {
    Ok(sorte_de_copie(racine)? == Some(SorteDeCopie::Fictive))
}

/// LA FICTIVE AJOUTEE : la compagnie que le « + » de la demo ajoute (`demo::le_plus_ajoute_une_fictive`). C'est une
/// fictive (`est_fictive` : elle vit sous `fictives/`, s'ouvre sans mot de passe, ne retient aucune version, rien ne part
/// d'elle a l'editeur qu'un incident ou un message), mais elle porte des donnees qu'on y a mises, pas celles d'une
/// fictive livree : ses envois NE SONT PAS JOUES, ILS SONT REFUSES (`demo::branchement`), elle n'a pas de remise
/// a zero, et la livraison des fictives (`compagnie::maj`) ne la touche jamais. SA MARQUE : le champ
/// `ajoutee` de son marqueur (`Marqueur`, que `accueil::ajouter_venant` ecrit) -- lu ICI et nulle part ailleurs.
///
/// UN DOSSIER DE `fictives/` SANS MARQUEUR DE FICTIVE (un marqueur retire) se lit aussi comme ajoute : l'accueil le
/// propose parmi les fictives, rien ne doit en partir, et rien n'en est joue.
pub fn est_ajoutee(racine: &Path) -> R<bool> {
    let m = marqueur(racine)?;
    let marque = m.as_ref().is_some_and(|m| m.ajoutee == Some(true));
    let fictive = m.as_ref().is_some_and(|m| m.sorte() == SorteDeCopie::Fictive);
    let sous_les_fictives = racine.parent().and_then(Path::file_name).is_some_and(|n| n == DOSSIER_FICTIVES);
    Ok(marque || (sous_les_fictives && !fictive))
}

/// UNE FICTIVE LIVREE : une fictive qui n'est pas ajoutee. Ses envois sont joues ; elle a sa remise a zero, qui la
/// reprend telle que la version installee la livre (`maj::fictive_au_clic`).
pub fn est_fictive_livree(racine: &Path) -> R<bool> {
    Ok(est_fictive(racine)? && !est_ajoutee(racine)?)
}

/// Le prefixe du dossier d'une fictive ajoutee. Les fictives livrees s'appellent `fictive-…` (le
/// dossier `fictives/` du depot) : une fictive ajoutee ne prend jamais le nom d'une livree, et la livraison, qui ne pose
/// pas une fictive dont le nom est pris (`maj::poser_les_fictives_pretes`), n'en est jamais empechee.
pub const PREFIXE_AJOUTEE: &str = "ajoutee-";

/// La fiche Employeur telle qu'elle vaut aujourd'hui.
fn fiche(racine: &Path) -> R<droit::fiche::ChampsEntreprise> {
    let f: droit::fiche::FicheEntrepriseDatee = mur::lire_fiche_posee(&droit::contexte::ENTREPRISE.dans(racine), droit::fiche::NomDeFiche::Entreprise)?;
    Ok(f.au(&droit::contexte::jour_reel()))
}

/// La fiche Employeur de `racine` se lit-elle ? (Absente, elle ne se lit pas.) Une reprise du Drive n'est au bout que
/// si elle se lit (`routes::accueil::drive`).
pub fn fiche_se_lit(racine: &Path) -> bool {
    fiche(racine).is_ok()
}

/// Un texte de la fiche, s'il dit quelque chose.
fn dit(t: Option<&str>) -> Option<String> {
    t.filter(|s| !s.is_empty()).map(String::from)
}

/// Le nom d'une compagnie tel que sa tuile le dit : `nom_affichage`, sinon la raison sociale, sinon son dossier.
/// UNE FICHE QUI NE SE LIT PAS n'enleve pas la compagnie de l'accueil : elle se nomme par son dossier (on peut encore
/// l'ouvrir, qui dit pourquoi, ou la supprimer).
pub fn nom_de(racine: &Path) -> R<String> {
    Ok(nom_et_lieu(racine)?.0)
}

/// Le nom et le lieu de la tuile de `racine` ; une fiche qui ne se lit pas : le nom de son dossier, et pour lieu ce qui
/// ne se lit pas.
fn nom_et_lieu(racine: &Path) -> R<(String, String)> {
    let ent = match fiche(racine) {
        Ok(ent) => ent,
        Err(pourquoi) => return Ok((nom_dossier(racine)?.to_string(), pourquoi.phrase)),
    };
    let nom = match dit(ent.nom_affichage.as_deref()).or_else(|| dit(ent.raison_sociale.as_deref())) {
        Some(n) => n,
        None => nom_dossier(racine)?.to_string(),
    };
    Ok((nom, lieu(&ent)))
}

fn titre(s: &str) -> String {
    let mut sortie = String::new();
    let mut debut = true;
    for c in s.chars() {
        if c.is_alphabetic() {
            if debut {
                sortie.extend(c.to_uppercase());
            } else {
                sortie.extend(c.to_lowercase());
            }
            debut = false;
        } else {
            sortie.push(c);
            debut = true;
        }
    }
    sortie
}

/// Le lieu de la tuile : la commune (`commune_affichage`, sinon la commune declaree, en titre) et la convention.
fn lieu(ent: &droit::fiche::ChampsEntreprise) -> String {
    let commune = dit(ent.commune_affichage.as_deref()).or_else(|| dit(ent.commune.as_deref()).map(|c| titre(&c)));
    let idcc = dit(ent.idcc.as_deref()).map(|i| format!("IDCC {}", i));
    [commune, idcc].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// LA COULEUR D'UNE COMPAGNIE, celle de sa tuile et de sa page : `#RRGGBB`, six chiffres hexadecimaux, gardee telle que
/// lue (minuscules comprises) ; `poser_couleur` l'ecrit en majuscules. Elle s'ecrit et se lit par son texte ; une autre
/// forme se refuse.
///
/// Couleur d'une compagnie : la couleur qu'une compagnie choisit pour sa tuile et sa page. `#RRGGBB`, gardée telle que
/// lue ; `poser_couleur` l'écrit en majuscules ; celle de la charte quand rien n'est posé. Que portent
/// `config/affichage.json`, une tuile, la charge et la réponse de `compagnie-couleur`. La couleur d'une pastille
/// (`socle::ecran`) est une autre notion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CouleurDeCompagnie(std::borrow::Cow<'static, str>);

impl CouleurDeCompagnie {
    /// La couleur ecrite `texte` ; refus si elle n'a pas la forme `#RRGGBB`.
    pub fn lire(texte: &str) -> R<CouleurDeCompagnie> {
        let o = texte.as_bytes();
        if !(o.len() == 7 && o[0] == b'#' && o[1..].iter().all(u8::is_ascii_hexdigit)) {
            return Err(socle::refus!("Couleur attendue sous la forme #RRGGBB : '{}'", texte));
        }
        Ok(CouleurDeCompagnie(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// La couleur telle qu'ecrite.
    pub fn texte(&self) -> &str {
        &self.0
    }

    /// La meme couleur, ecrite en majuscules.
    fn en_majuscules(&self) -> CouleurDeCompagnie {
        CouleurDeCompagnie(std::borrow::Cow::Owned(self.0.to_uppercase()))
    }
}

impl std::fmt::Display for CouleurDeCompagnie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CouleurDeCompagnie {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<CouleurDeCompagnie> {
        CouleurDeCompagnie::lire(&s)
    }
}

impl From<CouleurDeCompagnie> for String {
    fn from(c: CouleurDeCompagnie) -> String {
        c.0.into_owned()
    }
}

/// `config/affichage.json` : la couleur que la compagnie a choisie (`poser_couleur`).
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Affichage {
    couleur: CouleurDeCompagnie,
}

/// La couleur d'une compagnie (`config/affichage.json`) ; celle de la charte tant qu'elle n'en a pas choisi.
pub fn couleur(racine: &Path) -> R<CouleurDeCompagnie> {
    let p = AFFICHAGE.dans(racine);
    match lire_s_il_est_la::<Affichage>(&p, "La couleur de la compagnie (config/affichage.json) ne se lit pas.")? {
        Some(a) => Ok(a.couleur),
        None => Ok(COULEUR_DE_LA_CHARTE),
    }
}

/// Le logo de la compagnie, s'il est pose (svg d'abord).
pub fn logo(racine: &Path) -> Option<PathBuf> {
    ["logo.svg", "logo.png"].iter().map(|n| racine.join(droit::contexte::GABARITS).join("identite").join(n)).find(|p| p.is_file())
}

/// L'IDENTIFIANT D'UNE COMPAGNIE DE L'INSTALLATION, celui d'une tuile de l'accueil : la vraie compagnie du poste
/// (`reelle`, la ou `dossier_reel` la met : `prive/`, sinon le logiciel lui-meme), une compagnie sous `compagnies/`
/// (`cie:<dossier>`), une fictive sous `fictives/` (`fictive:<dossier>`). Il s'ecrit et se lit par son texte ; une
/// autre forme se refuse. Le dossier d'une compagnie relatif a l'installation est une autre notion (`DossierRattache`).
///
/// Compagnie : l'identifiant d'une compagnie de l'installation, celui de sa tuile. `Reelle`, `Cie(NomDeFichier)`,
/// `Fictive(NomDeFichier)`, écrit `reelle`, `cie:<dossier>`, `fictive:<dossier>` ; la vraie compagnie est là où
/// `dossier_reel` la met, `prive/` ou le logiciel lui-même. Que portent une tuile de l'accueil, les charges de
/// l'accueil (couleur, remise à zéro, compagnies à garder), une compagnie gardée, le choix d'une tuile dans la fenêtre.
/// Un scénario du banc l'écrit par son dossier relatif à l'installation (`installation::en_dossier` : `prive`,
/// `compagnies/<dossier>`, `fictives/<dossier>`) ; une compagnie hors de l'installation ne s'y enregistre pas
/// (`IdDeCompagnie::de_la_racine`) ; que portent un geste du scénario et les compagnies d'un rejeu. Sa racine ne se dit
/// que par lui (`racine`, dont `IdDeCompagnie::dans` est l'inverse), le dossier d'une compagnie neuve par
/// `IdDeCompagnie::libre`, l'installation d'une racine par `IdDeCompagnie::installation_de` ; les compagnies de
/// l'installation, une seule liste, par `installation::compagnies`, dont chaque lecteur dit son filtre (`liste_de` :
/// les tuiles). ; l'employeur et son installation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum IdDeCompagnie {
    Reelle,
    Cie(NomDeFichier),
    Fictive(NomDeFichier),
}

impl IdDeCompagnie {
    /// L'identifiant ecrit `texte` ; refus s'il n'en a pas la forme.
    pub fn lire(texte: &str) -> R<IdDeCompagnie> {
        let refus = |pourquoi: &str| socle::refus!("Identifiant de compagnie {} : {}", socle::fichiers::repr(texte), pourquoi);
        match (texte, texte.strip_prefix("cie:"), texte.strip_prefix("fictive:")) {
            ("reelle", _, _) => Ok(IdDeCompagnie::Reelle),
            (_, Some(d), _) => NomDeFichier::lire(d).map(IdDeCompagnie::Cie).map_err(|e| refus(&e.phrase)),
            (_, None, Some(d)) => NomDeFichier::lire(d).map(IdDeCompagnie::Fictive).map_err(|e| refus(&e.phrase)),
            (_, None, None) => Err(refus("reelle, cie:<dossier> ou fictive:<dossier>.")),
        }
    }
}

impl std::fmt::Display for IdDeCompagnie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IdDeCompagnie::Reelle => f.write_str("reelle"),
            IdDeCompagnie::Cie(d) => write!(f, "cie:{}", d),
            IdDeCompagnie::Fictive(d) => write!(f, "fictive:{}", d),
        }
    }
}

impl TryFrom<String> for IdDeCompagnie {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<IdDeCompagnie> {
        IdDeCompagnie::lire(&s)
    }
}

impl From<IdDeCompagnie> for String {
    fn from(i: IdDeCompagnie) -> String {
        i.to_string()
    }
}

/// Le dossier de la vraie compagnie, sous l'installation.
const PRIVE: CheminRelatif = CheminRelatif::du_moteur("prive");
/// Le dossier des compagnies ajoutees, sous l'installation.
const COMPAGNIES: CheminRelatif = CheminRelatif::du_moteur("compagnies");
/// Le dossier des fictives, sous l'installation (`DOSSIER_FICTIVES`).
const FICTIVES: CheminRelatif = CheminRelatif::du_moteur(DOSSIER_FICTIVES);

impl IdDeCompagnie {
    /// SON DOSSIER, RELATIF A L'INSTALLATION, tel qu'il s'ecrit (`en_dossier`) : `prive`, `compagnies/<dossier>`,
    /// `fictives/<dossier>`. Ou elle est, c'est `racine` qui le dit : la vraie compagnie peut etre le logiciel lui-meme.
    pub fn dossier(&self) -> CheminRelatif {
        match self {
            IdDeCompagnie::Reelle => PRIVE,
            IdDeCompagnie::Cie(d) => COMPAGNIES.joint(d),
            IdDeCompagnie::Fictive(d) => FICTIVES.joint(d),
        }
    }

    /// SA RACINE dans l'installation `inst` : son dossier ; la vraie compagnie de l'installation du logiciel, la ou elle
    /// est (`dossier_reel` : `prive/`, sinon le logiciel lui-meme). `dans` en est l'inverse.
    pub fn racine(&self, inst: &Path) -> PathBuf {
        match self {
            IdDeCompagnie::Reelle if inst == base() => dossier_reel(),
            IdDeCompagnie::Reelle | IdDeCompagnie::Cie(_) | IdDeCompagnie::Fictive(_) => self.dossier().dans(inst),
        }
    }

    /// La compagnie de ce dossier relatif a l'installation (`dossier`), ecrit par un scenario du banc ; un autre dossier
    /// se refuse.
    fn du_dossier(rel: &CheminRelatif) -> R<IdDeCompagnie> {
        match (rel.parent(), IdDeCompagnie::d_un_groupe(rel)) {
            (None, _) if *rel == PRIVE => Ok(IdDeCompagnie::Reelle),
            (_, Some(id)) => Ok(id),
            (_, None) => Err(socle::refus!(
                "{} n'est le dossier d'aucune compagnie de l'installation : prive, compagnies/<dossier> ou fictives/<dossier>.",
                socle::fichiers::repr(rel.texte())
            )),
        }
    }

    /// La compagnie de `compagnies/<dossier>` ou de `fictives/<dossier>` ; `None` pour un autre dossier.
    fn d_un_groupe(rel: &CheminRelatif) -> Option<IdDeCompagnie> {
        match rel.parent() {
            Some(p) if p == COMPAGNIES => Some(IdDeCompagnie::Cie(rel.nom())),
            Some(p) if p == FICTIVES => Some(IdDeCompagnie::Fictive(rel.nom())),
            Some(_) | None => None,
        }
    }

    /// LE DOSSIER D'UNE COMPAGNIE NEUVE de l'installation `inst`, dans le groupe que `du_groupe` dit (`Cie`, `Fictive`) :
    /// `nom`, sinon `nom-2`, `nom-3`... le premier qui n'existe pas. Rend son identifiant et sa racine.
    pub fn libre(inst: &Path, du_groupe: fn(NomDeFichier) -> IdDeCompagnie, nom: &NomDeFichier) -> R<(IdDeCompagnie, PathBuf)> {
        let mut id = du_groupe(nom.clone());
        let mut n = 2;
        while id.dossier().dans(inst).exists() {
            id = du_groupe(NomDeFichier::lire(&format!("{}-{}", nom, n))?);
            n += 1;
        }
        let racine = id.dossier().dans(inst);
        Ok((id, racine))
    }

    /// LA COMPAGNIE DE `racine` DANS L'INSTALLATION `inst`, l'inverse de `racine` : la vraie la ou elle est, une compagnie
    /// de `compagnies/` ou de `fictives/` par son dossier ; `None` pour un dossier qui n'est celui d'aucune tuile de
    /// l'installation. Les chemins se comparent absolus (`absolu`).
    pub fn dans(inst: &Path, racine: &Path) -> R<Option<IdDeCompagnie>> {
        let (i, r) = (absolu(inst)?, absolu(racine)?);
        if r == absolu(&IdDeCompagnie::Reelle.racine(inst))? {
            return Ok(Some(IdDeCompagnie::Reelle));
        }
        match socle::fichiers::sous(&r, &i) {
            Some(rel) if rel.as_os_str().is_empty() => Ok(None),
            Some(rel) => Ok(IdDeCompagnie::d_un_groupe(&CheminRelatif::du(rel)?)),
            None => Ok(None),
        }
    }

    /// La compagnie de `racine` dans l'installation `inst` (`dans`) ; un autre dossier se refuse.
    pub fn de_la_racine(inst: &Path, racine: &Path) -> R<IdDeCompagnie> {
        match IdDeCompagnie::dans(inst, racine)? {
            Some(id) => Ok(id),
            None => Err(socle::refus!(
                "{} n'est le dossier d'aucune compagnie de l'installation {}.",
                socle::fichiers::repr(&racine.to_string_lossy()),
                socle::fichiers::repr(&inst.to_string_lossy())
            )),
        }
    }

    /// L'INSTALLATION D'UNE COMPAGNIE dont la racine est `racine` : au-dessus de `compagnies/<nom>` ou de
    /// `fictives/<nom>`, sinon le dossier qui porte la racine (`prive/`, le logiciel).
    pub fn installation_de(racine: &Path) -> PathBuf {
        let parent = match racine.parent() {
            Some(p) => p,
            None => racine,
        };
        match parent.parent() {
            Some(haut) if parent == COMPAGNIES.dans(haut) || parent == FICTIVES.dans(haut) => haut.to_path_buf(),
            Some(_) | None => parent.to_path_buf(),
        }
    }
}

/// Le chemin absolu, liens suivis. UN DOSSIER QUI N'EXISTE PLUS (une compagnie effacee que le registre nomme encore) n'a
/// pas de liens a suivre : il se compare par son chemin absolu tel qu'il s'ecrit, ce que le systeme en dit sans le
/// toucher (`std::path::absolute` : « Makes the path absolute without accessing the filesystem »).
/// Sous Windows, sans le prefixe `\\?\` que `canonicalize` y ajoute.
pub fn absolu(p: &Path) -> R<PathBuf> {
    let c = match disque::fichiers::resolu(p) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::path::absolute(p).map_err(|e| socle::echec::du_disque(p, &e))?,
        Err(e) => return Err(socle::echec::du_disque(p, &e)),
    };
    Ok(match c.to_string_lossy().strip_prefix(r"\\?\") {
        Some(s) => PathBuf::from(s),
        None => c.clone(),
    })
}

/// LE DOSSIER D'UNE COMPAGNIE SOUS SON INSTALLATION, tel que la boite du poste l'ecrit (`problemes::Signalement`) :
/// relatif a l'installation, quel qu'il soit (`prive`, `logiciel`, `compagnies/les-pupazzi`, `prive-dev` sous l'atelier,
/// `ma-cie` d'une compagnie ouverte par son dossier). Ce n'est pas une tuile (`IdDeCompagnie`) : toute compagnie sous
/// l'installation se rattache. Fait par `de` seul, lu tel qu'il s'ecrit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DossierRattache(CheminRelatif);

impl DossierRattache {
    /// Le dossier de `racine` sous l'installation `inst` ; `None` hors de l'installation, ou pour l'installation
    /// elle-meme. Les chemins se comparent absolus (`absolu`).
    pub fn de(inst: &Path, racine: &Path) -> R<Option<DossierRattache>> {
        let (i, r) = (absolu(inst)?, absolu(racine)?);
        match socle::fichiers::sous(&r, &i) {
            Some(rel) if rel.as_os_str().is_empty() => Ok(None),
            Some(rel) => CheminRelatif::du(rel).map(|c| Some(DossierRattache(c))),
            None => Ok(None),
        }
    }

    /// Sa racine dans l'installation `inst`.
    pub fn racine(&self, inst: &Path) -> PathBuf {
        self.0.dans(inst)
    }
}

impl std::fmt::Display for DossierRattache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// L'ECRITURE D'UN IDENTIFIANT DE COMPAGNIE PAR SON DOSSIER RELATIF A L'INSTALLATION (`IdDeCompagnie::dossier`), celle
/// d'un scenario du banc (`fictives/ajoutee-les-treteaux-du-banc`), d'un identifiant que le scenario peut taire.
pub mod en_dossier {
    use super::IdDeCompagnie;
    use socle::fichiers::CheminRelatif;

    pub fn serialize<S: serde::Serializer>(id: &Option<IdDeCompagnie>, s: S) -> Result<S::Ok, S::Error> {
        match id {
            Some(id) => s.serialize_some(&id.dossier()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<IdDeCompagnie>, D::Error> {
        match <Option<CheminRelatif> as serde::Deserialize>::deserialize(d)? {
            Some(rel) => match IdDeCompagnie::du_dossier(&rel) {
                Ok(id) => Ok(Some(id)),
                Err(e) => Err(serde::de::Error::custom(e.phrase)),
            },
            None => Ok(None),
        }
    }
}

/// Compagnie : l'identifiant d'une compagnie de l'installation, celui de sa tuile. `Reelle`, `Cie(NomDeFichier)`,
/// `Fictive(NomDeFichier)`, écrit `reelle`, `cie:<dossier>`, `fictive:<dossier>` ; la vraie compagnie est là où
/// `dossier_reel` la met, `prive/` ou le logiciel lui-même. Que portent une tuile de l'accueil, les charges de
/// l'accueil (couleur, remise à zéro, compagnies à garder), une compagnie gardée, le choix d'une tuile dans la fenêtre.
/// Un scénario du banc l'écrit par son dossier relatif à l'installation (`installation::en_dossier` : `prive`,
/// `compagnies/<dossier>`, `fictives/<dossier>`) ; une compagnie hors de l'installation ne s'y enregistre pas
/// (`IdDeCompagnie::de_la_racine`) ; que portent un geste du scénario et les compagnies d'un rejeu. Sa racine ne se dit
/// que par lui (`racine`, dont `IdDeCompagnie::dans` est l'inverse), le dossier d'une compagnie neuve par
/// `IdDeCompagnie::libre`, l'installation d'une racine par `IdDeCompagnie::installation_de` ; les compagnies de
/// l'installation, une seule liste, par `installation::compagnies`, dont chaque lecteur dit son filtre (`liste_de` :
/// les tuiles). ; l'employeur et son installation.
#[derive(Clone, Debug)]
pub struct Compagnie {
    pub id: IdDeCompagnie,
    pub nom: String,
    pub lieu: String,
    pub racine: PathBuf,
    pub reelle: bool,
    pub couleur: CouleurDeCompagnie,
}

/// La nature d'une fictive que son nom porte parfois, entre parentheses.
const NATURES_DITES: [&str; 3] = [" (fictive)", " (démonstration)", " (demonstration)"];

/// La tuile de la compagnie `racine` (`nom_et_lieu`).
pub fn entree(id: IdDeCompagnie, racine: &Path, reelle: bool) -> R<Compagnie> {
    let (mut n, lieu) = nom_et_lieu(racine)?;
    if !reelle {
        // Le nom d'une fictive porte parfois sa nature, entre parentheses : la tuile la dit deja.
        for suffixe in NATURES_DITES {
            n = n.replace(suffixe, "");
        }
    }
    Ok(Compagnie { id, nom: n, lieu, racine: racine.to_path_buf(), reelle, couleur: couleur(racine)? })
}

/// Un dossier dont le nom commence par un point n'est jamais une compagnie : une fictive qu'on reprend
/// (`.<nom>.ancienne`), ce qu'une version d'avant a laisse (`ANCIENNES_PHOTOS`, jusqu'au lancement), le reste d'une compagnie supprimee qui ne s'est pas efface (`suppression::effacer`).
pub fn est_cache(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// Les dossiers sous `dossier` (sauf les caches) que `garder` retient, par ordre de dossier ; aucun s'il n'existe pas.
fn dossiers_retenus(dossier: &Path, garder: impl Fn(&Path) -> bool) -> R<Vec<PathBuf>> {
    let entrees = match std::fs::read_dir(dossier) {
        Ok(it) => it,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(socle::echec::du_disque(dossier, &e)),
    };
    let mut v = Vec::new();
    for e in entrees {
        let d = e.map_err(|e| socle::echec::du_disque(dossier, &e))?.path();
        if !est_cache(&d) && garder(&d) {
            v.push(d);
        }
    }
    v.sort();
    Ok(v)
}

/// Le dossier `d` porte-t-il la marque d'une reprise du Drive pas finie (`restauration::RepriseEnCours`) ? Lisible ou
/// non : tant qu'elle est la, le dossier n'est pas une compagnie, et aucune route ne s'y sert (`routes::service`).
pub fn en_reprise(d: &Path) -> bool {
    crate::restauration::REPRISE_EN_COURS.dans(d).is_file()
}

/// Les compagnies sous `dossier` (celles qui ont leur fiche Employeur), par ordre de dossier ; aucune s'il n'existe pas.
/// UNE COMPAGNIE QUE SA REPRISE DU DRIVE N'A PAS FINIE N'EN EST PAS ENCORE UNE (`en_reprise`) : ni une tuile, ni ouverte,
/// ni tenue a jour, sinon on y ecrirait en passant et la suite de sa reprise se refuserait (« dossier non vide »).
fn sous_dossiers(dossier: &Path) -> R<Vec<PathBuf>> {
    dossiers_retenus(dossier, |d| droit::contexte::ENTREPRISE.dans(d).is_file() && !en_reprise(d))
}

/// UN DOSSIER QUI NE PORTE PAS DE COMPAGNIE, sous le nom de l'une : ni fiche Employeur, ni reprise du Drive en cours.
/// C'est ce que laisse le desinstalleur d'une version qui posait les fictives (il ne retire que les fichiers qu'il a
/// poses, `atelier/installeur/puppetpaie.nsi`), ou une ecriture venue apres la compagnie. Ce n'est pas une compagnie
/// (`sous_dossiers`) : la fictive du catalogue de ce nom n'est pas la (`fictive_posee`), et la recevoir le met de cote
/// (`maj::mettre_de_cote`).
pub fn reste_sans_compagnie(d: &Path) -> bool {
    d.is_dir() && !droit::contexte::ENTREPRISE.dans(d).is_file() && !en_reprise(d)
}

/// LA FICTIVE DU CATALOGUE DE DOSSIER `d` EST-ELLE SUR LE POSTE ? Son dossier est la, et ce n'est pas un reste
/// (`reste_sans_compagnie`) : la seule reponse que lisent sa tuile (`routes::accueil::liste`), son telechargement
/// (`maj::fictive_au_clic`) et la pose de ce qui est recu (`maj::poser_les_recues`, `maj::poser_les_fictives_pretes`).
pub fn fictive_posee(d: &Path) -> bool {
    d.exists() && !reste_sans_compagnie(d)
}

/// LES DOSSIERS DE L'INSTALLATION `inst` QUE REMPLIT UNE REPRISE DU DRIVE PAS FINIE (`restauration::RepriseEnCours`),
/// cherches par leur marque dans chaque groupe (`GROUPES`), qu'ils aient ou non deja leur fiche Employeur : chacun son
/// identifiant et sa racine, par groupe puis par ordre de dossier.
pub fn reprises_commencees(inst: &Path) -> R<Vec<(IdDeCompagnie, PathBuf)>> {
    let mut v = Vec::new();
    for (groupe, du_groupe) in GROUPES {
        for d in dossiers_retenus(&groupe.dans(inst), en_reprise)? {
            v.push((du_groupe(nom_dossier(&d)?), d));
        }
    }
    Ok(v)
}

/// Le nom du dossier d'une compagnie.
pub fn nom_dossier(p: &Path) -> R<NomDeFichier> {
    match p.file_name() {
        Some(_) => NomDeFichier::du(p),
        None => Err(socle::echec::refus_avec("Ce n'est pas le dossier d'une compagnie.", socle::echec::Lieu { chemin: Some(p.to_string_lossy().into_owned()), ..Default::default() })),
    }
}

/// Les compagnies de l'installation `b` (le dossier qui porte `logiciel/`, `prive/`, `compagnies/`, `fictives/`), dans
/// l'ordre des tuiles.
pub fn liste_de(b: &Path) -> R<Vec<Compagnie>> {
    let en_ligne = crate::demo::dans_le_navigateur();
    let mut out = Vec::new();
    // Dans la demo en ligne, l'accueil ne montre que les fictives, et ne lit pas `compagnies/` ; la vraie, quand elle a sa
    // configuration.
    for (id, r) in compagnies(b, |groupe| !en_ligne || *groupe == FICTIVES)? {
        match id {
            IdDeCompagnie::Reelle if !en_ligne && r.join(socle::fichiers::CONFIG).is_dir() => out.push(entree(id, &r, true)?),
            IdDeCompagnie::Reelle => {}
            IdDeCompagnie::Cie(_) => out.push(entree(id, &r, true)?),
            IdDeCompagnie::Fictive(_) => out.push(entree(id, &r, false)?),
        }
    }
    Ok(out)
}

/// Les groupes de l'installation, sous lesquels chaque dossier est une compagnie : `compagnies/`, `fictives/`.
const GROUPES: [(CheminRelatif, fn(NomDeFichier) -> IdDeCompagnie); 2] = [(COMPAGNIES, IdDeCompagnie::Cie), (FICTIVES, IdDeCompagnie::Fictive)];

/// LES COMPAGNIES DE L'INSTALLATION `inst`, LA SEULE LISTE, dans l'ordre des tuiles : la vraie, la ou
/// `IdDeCompagnie::racine` la met (qu'elle y soit ou non), puis celles de chaque groupe (`GROUPES`) qui ont leur fiche
/// Employeur (`sous_dossiers`), par ordre de dossier. Chaque lecteur dit le filtre qu'il veut ; `lu` dit les groupes
/// qui se lisent (un groupe qu'il ecarte n'est pas lu sur le disque).
pub fn compagnies(inst: &Path, lu: impl Fn(&CheminRelatif) -> bool) -> R<Vec<(IdDeCompagnie, PathBuf)>> {
    let mut v = vec![(IdDeCompagnie::Reelle, IdDeCompagnie::Reelle.racine(inst))];
    for (groupe, du_groupe) in GROUPES.into_iter().filter(|(groupe, _)| lu(groupe)) {
        for d in sous_dossiers(&groupe.dans(inst))? {
            v.push((du_groupe(nom_dossier(&d)?), d));
        }
    }
    Ok(v)
}

/// LES DOSSIERS QUI PORTENT LES COMPAGNIES QUI SE SUPPRIMENT (`routes::accueil::suppression`) : l'installation `inst`
/// (`prive/`), et chaque groupe (`GROUPES`).
pub fn porteurs(inst: &Path) -> Vec<PathBuf> {
    std::iter::once(inst.to_path_buf()).chain(GROUPES.iter().map(|(groupe, _)| groupe.dans(inst))).collect()
}

/// Le dossier d'une tuile -- et seulement d'une tuile : l'identifiant ne designe jamais un chemin qu'on n'a pas propose.
pub fn racine_choisie(inst: &Path, id: &IdDeCompagnie) -> R<PathBuf> {
    liste_de(inst)?
        .into_iter()
        .find(|c| c.id == *id)
        .map(|c| c.racine)
        .ok_or_else(|| socle::refus!("Compagnie inconnue ou absente de cette version : {}", id))
}

pub fn poser_couleur(inst: &Path, id: &IdDeCompagnie, valeur: &CouleurDeCompagnie) -> R<CouleurDeCompagnie> {
    let c = liste_de(inst)?.into_iter().find(|c| c.id == *id && c.reelle).ok_or_else(|| socle::echec::refus("Seule une compagnie reelle a une couleur a choisir."))?;
    let v = valeur.en_majuscules();
    disque::ecriture::ecrire_json(&AFFICHAGE.dans(&c.racine), &Affichage { couleur: v.clone() }, 2)?;
    Ok(v)
}

pub fn nom_de_dossier(nom: &str) -> String {
    let mut s = String::new();
    for c in nom.to_lowercase().chars() {
        let pli = match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => "a",
            'é' | 'è' | 'ê' | 'ë' => "e",
            'î' | 'ï' | 'í' | 'ì' => "i",
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => "o",
            'ù' | 'û' | 'ü' | 'ú' => "u",
            'ç' => "c",
            'ñ' => "n",
            'ÿ' => "y",
            'œ' => "oe",
            'æ' => "ae",
            c if c.is_ascii_alphanumeric() => {
                s.push(c);
                continue;
            }
            c if !c.is_ascii() => "",
            _ => "-",
        };
        s.push_str(pli);
    }
    let mut net = String::new();
    for c in s.chars() {
        if c == '-' && (net.is_empty() || net.ends_with('-')) {
            continue;
        }
        net.push(c);
    }
    let net: String = net.trim_end_matches('-').chars().take(40).collect();
    if net.is_empty() {
        "compagnie".into()
    } else {
        net
    }
}

/// LE JOUR OU UNE COMPAGNIE A ETE AJOUTEE : `config/creation.json`, ecrit par `accueil::ajouter_venant` et nulle part
/// ailleurs ; il suit la compagnie quand elle change de dossier. Une compagnie d'avant (une fictive livree, la vraie
/// compagnie d'une installation) n'en a pas.
pub const FICHIER_CREATION: &str = "creation.json";

/// `config/creation.json` : le jour ou la compagnie a ete ajoutee, et par quel chemin du « + ».
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Creation {
    pub le: socle::date::Jour,
    pub venue: Venue,
    pub quoi: String,
}

fn creation(racine: &Path) -> R<Option<Creation>> {
    lire_s_il_est_la(&racine.join(socle::fichiers::CONFIG).join(FICHIER_CREATION), "Le jour d'ajout de la compagnie (config/creation.json) ne se lit pas.")
}

/// Le jour ou la compagnie a ete ajoutee ; `None` pour une compagnie d'avant.
pub fn cree_le(racine: &Path) -> R<Option<socle::date::Jour>> {
    Ok(creation(racine)?.map(|c| c.le))
}

/// D'OU VIENT UNE COMPAGNIE AJOUTEE : le « + » propose les deux chemins. Une compagnie neuve commence ses paies ici ;
/// une compagnie qui vient d'un logiciel precedent commence par reprendre son passe (`import`), et la page s'ouvre sur
/// l'import tant qu'il n'a rien repris (`routes::ouverture::etat`, `commencer_par_l_import`). `creation.json` le garde
/// (`venue`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Venue {
    Neuve,
    LogicielPrecedent,
}

impl socle::liste::ListeFermee for Venue {
    const TOUTES: &'static [Venue] = &[Venue::Neuve, Venue::LogicielPrecedent];

    fn code(&self) -> socle::echec::R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> socle::echec::R<&'static str> {
        Ok(match self {
            Venue::Neuve => "Une compagnie neuve",
            Venue::LogicielPrecedent => "D'un logiciel précédent",
        })
    }
}

impl Venue {
    /// Le mot du geste de l'accueil et de `creation.json`.
    pub fn mot(self) -> &'static str {
        match self {
            Venue::Neuve => "neuve",
            Venue::LogicielPrecedent => "logiciel_precedent",
        }
    }
}

/// Le chemin du « + » par lequel la compagnie est venue ; `None` pour une compagnie d'avant.
pub fn venue(racine: &Path) -> R<Option<Venue>> {
    Ok(creation(racine)?.map(|c| c.venue))
}

/// Le dossier `d` retire, s'il est la.
pub fn retirer_dossier(d: &Path) -> R<()> {
    match std::fs::remove_dir_all(d) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(socle::echec::du_disque(d, &e)),
    }
}

/// La fictive livree `id` de l'installation `inst` : seule une fictive livree se remet a zero.
pub fn fictive_livree(inst: &Path, id: &IdDeCompagnie) -> R<Compagnie> {
    for c in liste_de(inst)? {
        if c.id == *id && !c.reelle && est_fictive_livree(&c.racine)? {
            return Ok(c);
        }
    }
    Err(socle::echec::refus("Seule une compagnie fictive livrée se remet à zéro : choisissez l'une de leurs tuiles."))
}

/// La fictive `racine` remplacee par `neuve`, telle que la version installee la livre ; ce qui appartient au poste
/// (`PROPRES_AU_POSTE`) passe de l'une a l'autre.
pub fn remplacer_la_fictive(racine: &Path, neuve: &Path) -> R<()> {
    let ancienne = dessus(racine).join(format!(".{}.ancienne", nom_dossier(racine)?));
    retirer_dossier(&ancienne)?;
    for rel in PROPRES_AU_POSTE {
        let source = rel.dans(racine);
        let octets = match disque::fichiers::octets(&source) {
            Ok(o) => o,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(socle::echec::du_disque(&source, &e)),
        };
        let cible = rel.dans(neuve);
        let d = dessus(&cible);
        std::fs::create_dir_all(&d).map_err(|e| socle::echec::du_disque(&d, &e))?;
        std::fs::write(&cible, octets).map_err(|e| socle::echec::du_disque(&cible, &e))?;
    }
    std::fs::rename(racine, &ancienne).map_err(|e| socle::echec::du_disque(racine, &e))?;
    // La neuve qui ne se pose pas : l'ancienne revient a sa place avant que l'erreur remonte (sinon la fictive
    // disparaitrait de l'accueil) ; si elle ne revient pas non plus, c'est cet echec qui remonte, l'autre se note.
    if let Err(e) = std::fs::rename(neuve, racine) {
        let pose = socle::echec::du_disque(neuve, &e);
        return match std::fs::rename(&ancienne, racine) {
            Ok(()) => Err(pose),
            Err(r) => {
                socle::echec::noter_echec(pose.classe, &pose.en_lignes());
                Err(socle::echec::du_disque(&ancienne, &r))
            }
        };
    }
    retirer_dossier(&ancienne)
}

/// LE CATALOGUE DES FICTIVES (`donnees/fictives-livrees.json`) : les compagnies fictives que livre cette version, que
/// la publication ecrit apres les avoir refaites (`publication::marquer_les_fictives`). Les fictives ne voyagent plus
/// avec le logiciel : chacune se telecharge au premier clic sur sa tuile (`maj::fictive_au_clic`), et l'accueil montre
/// d'emblee la tuile de celles qui ne sont pas encore la (`routes::accueil::liste`).
pub const CATALOGUE_DES_FICTIVES: NomDeFichier = NomDeFichier::du_moteur("fictives-livrees.json");

/// Le catalogue des fictives d'une version (`CATALOGUE_DES_FICTIVES`).
///
/// Catalogue des fictives d'une version : `logiciel/donnees/fictives-livrees.json`, que « Publier » écrit : le dossier,
/// le nom et le lieu de chaque fictive livrée, qui fait sa tuile avant qu'elle soit là), une de ses fictives.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogueDesFictives {
    pub quoi: String,
    pub fictives: Vec<FictiveDuCatalogue>,
}

/// L'ARCHIVE D'UNE FICTIVE DANS LA DEMO : `<dossier>.tar.gz`, a cote du module de l'onglet. La publication l'ecrit
/// (`publication::publier::archiver_la_demo`), le moteur de l'onglet la demande (`maj::fictive_au_clic`).
pub fn archive_de_la_fictive(dossier: &NomDeFichier) -> R<NomDeFichier> {
    NomDeFichier::lire(&format!("{}.tar.gz", dossier))
}

/// Une fictive du catalogue : son dossier sous `fictives/` (et le nom de son archive, `archive_de_la_fictive`), le nom
/// et le lieu de sa tuile.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FictiveDuCatalogue {
    pub dossier: NomDeFichier,
    pub nom: String,
    pub lieu: String,
}

/// LES PHOTOS D'ORIGINE qu'une version d'avant prenait de chaque fictive, pour la remettre a zero
/// (`fictives/.origine/`) : la remise a zero retelecharge la fictive, plus rien ne les lit ; elles s'effacent au
/// lancement (`interface::preparer_l_installation`).
const ANCIENNES_PHOTOS: NomDeFichier = NomDeFichier::du_moteur(".origine");

/// Les photos d'origine d'une version d'avant (`ANCIENNES_PHOTOS`), effacees ; rien, s'il n'y en a pas.
pub fn effacer_les_anciennes_photos(inst: &Path) -> R<()> {
    disque::fichiers::effacer(&inst.join(DOSSIER_FICTIVES).join(ANCIENNES_PHOTOS))
}

/// LE DEPOT DE TRAVAIL : le logiciel qui tourne depuis le depot Git (`.git` a cote de `logiciel/`). Il ne recoit jamais
/// de fictive (elles s'y refont de leur scenario) et n'a pas de catalogue tant qu'on ne l'a pas publie.
pub fn est_le_depot_de_travail() -> bool {
    dessus(&logiciel()).join(".git").exists()
}

/// Les fictives que livre la version installee. Le depot de travail sans catalogue n'en livre aucune ; une installation
/// publiee sans catalogue est incomplete.
pub fn fictives_du_catalogue() -> R<Vec<FictiveDuCatalogue>> {
    let p = dossier_du_code().join(CATALOGUE_DES_FICTIVES);
    match lire_s_il_est_la::<CatalogueDesFictives>(&p, "La liste des compagnies fictives ne se lit pas : réinstallez PuppetPaie.")? {
        Some(c) => Ok(c.fictives),
        None if est_le_depot_de_travail() => Ok(Vec::new()),
        None => Err(socle::echec::erreur(socle::echec::Classe::FichierAbsent, "La liste des compagnies fictives manque : réinstallez PuppetPaie.").au_fichier(&p)),
    }
}

/// Le catalogue des fictives livrees sous `fictives/` (`base`, a cote de `logiciel/`), dans l'ordre des dossiers.
pub fn catalogue_de(dossiers: &[PathBuf]) -> R<CatalogueDesFictives> {
    let mut fictives = Vec::new();
    for d in dossiers {
        let (nom, lieu) = nom_et_lieu(d)?;
        let mut nom = nom;
        for suffixe in NATURES_DITES {
            nom = nom.replace(suffixe, "");
        }
        fictives.push(FictiveDuCatalogue { dossier: nom_dossier(d)?, nom, lieu });
    }
    Ok(CatalogueDesFictives { quoi: "Les compagnies fictives que livre cette version : chacune se télécharge au premier clic sur sa tuile.".into(), fictives })
}

/// L'etiquette du bandeau d'une compagnie qui n'est pas reelle (deja en HTML).
pub fn texte_copie(racine: &Path) -> R<String> {
    if est_ajoutee(racine)? {
        return Ok("compagnie fictive &mdash; version d&eacute;mo, rien ne part".into());
    }
    if est_fictive(racine)? {
        return Ok("compagnie fictive &mdash; les envois sont simul&eacute;s".into());
    }
    Ok("copie de test &mdash; rien ne part en r&eacute;el".into())
}
