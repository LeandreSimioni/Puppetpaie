//! UN LOGICIEL = UN ADMINISTRATEUR. Une installation de PuppetPaie
//! (le dossier qui porte `logiciel/`, et a cote `prive/`, `compagnies/*`, `fictives/*` : `compagnie/installation.rs`)
//! appartient a une personne qui gere une ou plusieurs compagnies ; qui veut deux administrateurs installe un second
//! logiciel. Les compagnies fictives restent hors de tout cela.
//!
//! CE QUI EST SCELLE PAR QUOI. Rien de neuf : chaque compagnie garde SON coffre (`config/coffre.bin`, `coffre.rs`), sa
//! cle maitresse scellee deux fois, par la cle du poste et par le mot de passe du logiciel. RATTACHER une compagnie, c'est
//! sceller son enveloppe « mot de passe » par le mot de passe de l'administrateur (`Coffre::preparer_ouverture`) ; le
//! detacher, la resceller par un mot de passe a elle. Chaque coffre reste propre a sa compagnie : sa cle maitresse ne
//! sert qu'a lui ; seul le mot de passe qui en ouvre l'enveloppe est le meme.
//!
//! LE REGISTRE : `administrateur.json`, a la racine de l'installation (a cote de `compagnies/` : il voyage avec elle, une
//! cle USB porte tout), en sa forme (`Registre`). AUCUN SECRET : la liste des dossiers rattaches, relatifs a
//! l'installation, et depuis quand. Il dit quelles compagnies s'ouvrent ensemble ; ce qui le prouve, c'est que le mot de
//! passe ouvre chacun des coffres (`verifier_ouverture`), verifie a chaque geste.
//!
//! LES GESTES. `rattacher` (le mot de passe de l'administrateur, verifie sur une compagnie deja rattachee -- ou, quand il n'y
//! a pas encore d'administrateur, sur les compagnies deja la : toutes celles qu'il ouvre deviennent les siennes),
//! `detacher` (un mot de passe propre, tape deux fois), `changer` (le mot de passe de l'administrateur rescelle toutes ses
//! compagnies : tout se prepare, puis tout se remplace ; un echec au milieu remet en etat, aucune ne change). Rien de cela
//! n'est un acte qui engage : un acte reel (depot, envoi, signature) redemande toujours le mot de passe au moment de l'acte.
//!
//! LE TABLEAU DE BORD : pour chaque compagnie rattachee, les declarations obligatoires, triees par
//! urgence avec leur date limite -- la DSN mensuelle, les signalements (arret, reprise anticipee, fin de contrat) et ce que
//! `obligations.rs` fait naitre, les DPAE. Tout vient des RAPPELS de la compagnie (`routes::rappels`, route `rappels` :
//! les mois a declarer et leur echeance, `obligations::de_l_arret` et `de_la_fin` pour les delais et leur etat) : ce module
//! n'en recalcule aucun. Il y ajoute, pour ce qui part par la DSN, ou en est le fichier ecrit (a tester, en test, teste,
//! refuse) : la meme lecture du journal que l'etape de depot du mois (`etats::repetition`, `etats::deja_depose`). Le
//! tableau d'une compagnie se garde dans `config/.tableau.json` (`TableauCompagnie`) : l'accueil le lit tel quel, sans
//! calcul (`tableau_garde`) ; il se refait par la route `administrateur-tableau`, que la fenetre lance en fond.
//!
//! LE DEPOT GROUPE (`deposer`, route `administrateur-deposer`) : ce qui part par la DSN et qui est PRET (le moteur le
//! decide ici : en test, un fichier ecrit qui n'a pas encore ete essaye ; en reel, un fichier dont le test est revenu
//! conforme) se depose compagnie par compagnie, par la route `deposer` de chacune -- la meme que la page d'une compagnie,
//! avec tous ses controles et son bilan. Une compagnie qui refuse n'arrete pas les autres. En reel, UN mot de passe tape
//! au moment de l'acte (dans la charge, par la fenetre ; sinon le moteur le demande lui-meme a un humain,
//! `demande::mot_de_passe_de_l_acte`) sert de preuve a chaque depot, qui le reverifie sur son propre coffre.
//! Ce qui est hors DSN (la declaration d'accident, l'attestation de salaire) s'affiche avec son echeance et la marche a
//! suivre : rien ne le depose.

use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use socle::date::Jour;
use socle::echec::Classe;
use crate::enveloppe::{Options, Phrase};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use compagnie::coffre::Coffre;
use socle::paris::Moment;
use compagnie::installation::{self as compagnies, Compagnie, DossierRattache};
use crate::catalogue::Route;
use crate::depots::{ChargeDeposer, Designation, Quoi};
use crate::enveloppe::Dite;
use crate::rappels::{EcheanceDite, EtapeDEcheance, GenreDEcheance};
use droit::contexte::Contexte;
use envois::etats;
use socle::mode::Mode;
use envois::retours::IdDeFlux;
use socle::echec::erreur;
use socle::echec::Echec;
use socle::echec::R;
use socle::mois::Mois;

/// Le registre de l'administrateur, a la racine de l'installation.
pub const FICHIER: &str = "administrateur.json";

/// Ce que le registre dit de lui-meme, a qui l'ouvre.
const QUOI_DU_REGISTRE: &str = "Les compagnies que gere l'administrateur de ce logiciel : un seul mot de passe les ouvre toutes. Aucun secret ici.";

// ------------------------------------------------------------------ le poste

/// Ou est la cle du poste, et quelle heure il est : ce qu'il faut pour monter le coffre d'une compagnie.
#[derive(Clone, Debug)]
pub struct Poste {
    pub dossier_cle: PathBuf,
    /// L'instant a la minute : le coffre note quand un mot de passe est pose.
    pub maintenant: Moment,
}

impl Poste {
    /// Ce poste-ci : la cle la ou `Coffre::du_poste` la trouve, l'heure de l'horloge du moteur.
    pub fn de_ce_poste() -> Poste {
        Poste { dossier_cle: Coffre::dossier_cle_du_poste(), maintenant: socle::temps::secondes().a_la_minute() }
    }

    pub fn coffre(&self, racine: &Path) -> Coffre {
        Coffre::sur(racine, &self.dossier_cle, self.maintenant)
    }
}

// ------------------------------------------------------------------ le registre

/// LE REGISTRE TEL QU'IL S'ECRIT (`administrateur.json`) : ce qu'il est, et les compagnies rattachees.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Registre {
    quoi: String,
    compagnies: Vec<EntreeRegistre>,
}

/// Une compagnie rattachee : son dossier relatif a l'installation (`DossierRattache`), et depuis quand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntreeRegistre {
    dossier: DossierRattache,
    #[serde(with = "socle::paris::ecrit::minute")]
    depuis: Moment,
}

/// Les compagnies du registre : aucune sans registre ; un registre qui ne se lit pas se refuse.
fn lire_registre(inst: &Path) -> R<Vec<EntreeRegistre>> {
    let p = inst.join(FICHIER);
    if !p.is_file() {
        return Ok(Vec::new());
    }
    let r: Registre = socle::forme::lire_fichier(&p, "Le registre de l'administrateur ne se lit pas.")?;
    Ok(r.compagnies)
}

fn ecrire_registre(inst: &Path, entrees: &[EntreeRegistre]) -> R<()> {
    let p = inst.join(FICHIER);
    if entrees.is_empty() {
        return socle::ecriture::effacer(&p);
    }
    socle::ecriture::ecrire_json(&p, &Registre { quoi: QUOI_DU_REGISTRE.into(), compagnies: entrees.to_vec() }, 2)
}

/// Les compagnies rattachees a l'administrateur, telles qu'elles sont sur le disque (un dossier parti n'y est plus). Une
/// compagnie fictive n'y entre pas : `rattacher` la refuse.
pub fn rattachees(inst: &Path) -> R<Vec<PathBuf>> {
    Ok(lire_registre(inst)?.into_iter().map(|e| e.dossier.racine(inst)).filter(|racine| droit::contexte::ENTREPRISE.dans(racine).is_file()).collect())
}

/// UNE COMPAGNIE SUPPRIMEE (`accueil::suppression`) sort du registre : une compagnie creee plus tard sous
/// le meme dossier n'en herite pas. Rien a faire si elle n'y est pas.
pub fn oublier(inst: &Path, racine: &Path) -> R<()> {
    let Some(rel) = DossierRattache::de(inst, racine)? else { return Ok(()) };
    let avant = lire_registre(inst)?;
    let apres: Vec<EntreeRegistre> = avant.iter().filter(|e| e.dossier != rel).cloned().collect();
    if apres.len() == avant.len() {
        return Ok(());
    }
    ecrire_registre(inst, &apres)
}

/// QUI OUVRE LE COFFRE DE `racine` (`compagnie::demande::QuiOuvre`) : rattachee, l'administrateur, avec les compagnies que
/// son mot de passe ouvre ; sinon elle, par son nom. Une compagnie fictive n'est jamais rattachee.
pub fn qui_ouvre(inst: &Path, racine: &Path) -> R<compagnie::demande::QuiOuvre> {
    if !compagnies::est_fictive(racine)? && est_rattachee(inst, racine)? {
        return Ok(compagnie::demande::QuiOuvre::Administrateur(en_liste(&noms_de(inst, &rattachees(inst)?)?)));
    }
    // Son nom se lit dans sa seule fiche (une fiche qui ne se lit pas la nomme par son dossier) : rien des autres
    // compagnies de l'installation ne peut fermer une route qui dit cette demande.
    Ok(compagnie::demande::QuiOuvre::Compagnie(compagnies::nom_de(racine)?))
}

/// La compagnie `racine` est-elle rattachee a l'administrateur de son installation ?
pub fn est_rattachee(inst: &Path, racine: &Path) -> R<bool> {
    let parmi_les_rattachees = |rel: DossierRattache| -> R<bool> {
        for r in rattachees(inst)? {
            if DossierRattache::de(inst, &r)? == Some(rel.clone()) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    // Une compagnie hors de l'installation n'y est pas rattachee.
    Ok(DossierRattache::de(inst, racine)?.map(parmi_les_rattachees).transpose()?.is_some_and(|oui| oui))
}

/// `liste` sans la compagnie `racine`.
fn sans(liste: Vec<PathBuf>, inst: &Path, racine: &Path) -> R<Vec<PathBuf>> {
    let rel = DossierRattache::de(inst, racine)?;
    let mut out = Vec::new();
    for r in liste {
        if DossierRattache::de(inst, &r)? != rel {
            out.push(r);
        }
    }
    Ok(out)
}

/// Les compagnies reelles de l'installation (ni fictive, ni copie), avec leur fiche d'accueil.
fn reelles(inst: &Path) -> R<Vec<Compagnie>> {
    let mut v = Vec::new();
    for c in compagnies::liste_de(inst)? {
        if c.reelle && !compagnies::est_fictive(&c.racine)? {
            v.push(c);
        }
    }
    Ok(v)
}

/// La fiche d'accueil de la compagnie `racine`, si l'installation la liste.
fn fiche_de(inst: &Path, racine: &Path) -> R<Option<Compagnie>> {
    let rel = DossierRattache::de(inst, racine)?;
    for c in compagnies::liste_de(inst)? {
        if DossierRattache::de(inst, &c.racine)? == rel {
            return Ok(Some(c));
        }
    }
    Ok(None)
}

/// Le nom de la compagnie `racine` : celui de sa fiche d'accueil, sinon celui de son dossier.
fn nom_de(inst: &Path, racine: &Path) -> R<String> {
    Ok(match (fiche_de(inst, racine)?, racine.file_name()) {
        (Some(c), _) => c.nom,
        (None, Some(n)) => n.to_string_lossy().into_owned(),
        (None, None) => racine.to_string_lossy().into_owned(),
    })
}

/// Les noms des compagnies `racines`.
fn noms_de(inst: &Path, racines: &[PathBuf]) -> R<Vec<String>> {
    racines.iter().map(|r| nom_de(inst, r)).collect()
}

fn en_liste(noms: &[String]) -> String {
    match noms {
        [] => String::new(),
        [un] => un.clone(),
        [tete @ .., dernier] => format!("{} et {}", tete.join(", "), dernier),
    }
}

/// Le coffre de la compagnie `racine` exige-t-il un mot de passe ?
fn exigee(poste: &Poste, racine: &Path) -> R<bool> {
    poste.coffre(racine).ouverture_exigee()
}

/// Le mot de passe ouvre-t-il le coffre de la compagnie `racine` ?
fn ouvre(poste: &Poste, racine: &Path, motdepasse: &socle::secret::Secret) -> R<bool> {
    if motdepasse.devoiler().is_empty() {
        return Ok(false);
    }
    poste.coffre(racine).verifier_ouverture(motdepasse)
}

/// Le mot de passe ouvre-t-il le coffre de cette compagnie ?
pub fn mot_de_passe_ouvre(poste: &Poste, racine: &Path, motdepasse: &socle::secret::Secret) -> R<bool> {
    ouvre(poste, racine, motdepasse)
}

/// Une des compagnies `racines` s'ouvre-t-elle par `motdepasse` ?
fn ouvre_une(poste: &Poste, racines: &[PathBuf], motdepasse: &socle::secret::Secret) -> R<bool> {
    for r in racines {
        if ouvre(poste, r, motdepasse)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// L'administrateur de l'installation, tel que l'ecran le dit : les compagnies qu'il gere, et ce que la compagnie
/// `racine` est pour lui. `question` : les compagnies dont le mot de passe ouvrirait aussi `racine`, quand il y a lieu de
/// demander « meme administrateur ? » (une compagnie reelle sans mot de passe, et au moins une autre qui en a un).
pub(crate) fn etat(inst: &Path, racine: &Path, poste: &Poste) -> R<EtatAdministrateur> {
    let groupe = rattachees(inst)?;
    let compagnies = noms_de(inst, &groupe)?;
    let fictive = compagnies::est_fictive(racine)?;
    let rattachee = !fictive && est_rattachee(inst, racine)?;
    // Les autres compagnies que le mot de passe de l'administrateur ouvre : celles du registre, sinon celles qui ont deja
    // un mot de passe (il n'y a pas encore d'administrateur : l'une d'elles le devient).
    let autres: Vec<String> = if !groupe.is_empty() {
        noms_de(inst, &sans(groupe.clone(), inst, racine)?)?
    } else {
        let ici = DossierRattache::de(inst, racine)?;
        let mut a = Vec::new();
        for c in reelles(inst)? {
            if DossierRattache::de(inst, &c.racine)? != ici && exigee(poste, &c.racine)? {
                a.push(c.nom);
            }
        }
        a
    };
    // Les autres, en liste lisible (« A, B et C »), et ce que le titre du mot de passe en dit.
    let autres_dit = en_liste(&autres);
    let bridee = compagnie::bridage::est_bride_de(inst);
    let pose = exigee(poste, racine)?;
    Ok(EtatAdministrateur {
        administrateur: !groupe.is_empty(),
        compagnies,
        rattachee,
        fictive,
        ouvre_aussi_dit: (!autres_dit.is_empty()).then(|| format!("il ouvre aussi {}", autres_dit)),
        peut_rattacher: !fictive && !rattachee && !autres.is_empty() && !bridee,
        question: !fictive && !rattachee && !autres.is_empty() && !pose && !bridee,
        mot_de_passe_pose: pose,
        // La pastille de la compagnie pour l'administrateur : rattachee, faite ; son propre mot de passe, une information.
        pastille: if rattachee { socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Fait, "rattachée") } else { socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Information, "son propre mot de passe") },
        autres,
        autres_dit,
    })
}

/// Ce que l'administrateur est pour une compagnie (`etat`), ce que l'ecran des mots de passe et la page du mot de passe
/// lisent.
#[derive(Debug, serde::Serialize)]
pub struct EtatAdministrateur {
    /// Les compagnies qu'il gere.
    pub(crate) compagnies: Vec<String>,
    /// Vrai : l'installation a un administrateur.
    pub(crate) administrateur: bool,
    pub(crate) rattachee: bool,
    pub(crate) fictive: bool,
    /// Les autres compagnies que son mot de passe ouvre, et en liste lisible.
    pub(crate) autres: Vec<String>,
    pub(crate) autres_dit: String,
    pub(crate) ouvre_aussi_dit: Option<String>,
    pub(crate) peut_rattacher: bool,
    pub(crate) question: bool,
    pub(crate) mot_de_passe_pose: bool,
    pub(crate) pastille: socle::ecran::Pastille,
}

/// Remplace `chemin` par `octets`, d'un coup (a cote puis a la place) ; 0600 sous Unix.
fn remplacer(chemin: &Path, octets: &[u8]) -> R<()> {
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e))?;
    }
    let tmp = chemin.with_extension("bin.administrateur");
    std::fs::write(&tmp, octets).map_err(|e| socle::echec::du_disque(&tmp, &e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)).map_err(|e| socle::echec::du_disque(&tmp, &e))?;
    }
    std::fs::rename(&tmp, chemin).map_err(|e| socle::fichiers::effacer_apres(socle::echec::du_disque(&chemin, &e), &tmp))
}

/// Le fichier `chemin` tel qu'il est, pour le remettre (`None` : il n'existe pas).
fn tel_qu_il_est(chemin: &Path) -> R<Option<Vec<u8>>> {
    match socle::fichiers::octets(chemin) {
        Ok(o) => Ok(Some(o)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(socle::echec::du_disque(chemin, &e)),
    }
}

/// Remet un fichier dans l'etat d'avant (`None` : il n'existait pas). Ce qui ne se remet pas se dit.
fn remettre(chemin: &Path, avant: &Option<Vec<u8>>) -> R<()> {
    match avant {
        Some(o) => remplacer(chemin, o),
        None => socle::ecriture::effacer(chemin),
    }
}

/// Le refus `phrase`, et le refus de remise en etat qu'il a demandee, ajoute a sa phrase.
#[track_caller]
fn et_la_remise(phrase: String, remise: R<()>) -> Echec {
    match remise {
        Ok(()) => socle::echec::refus(phrase),
        Err(m) => socle::refus!("{} Et un fichier n'est pas revenu en arrière : {}", phrase, m.phrase),
    }
}

/// RATTACHER `racine` a l'administrateur : son coffre se rescelle par `admin` (le mot de passe de l'administrateur). `admin`
/// est verifie d'abord sur une compagnie deja rattachee ; sans administrateur encore, il doit ouvrir au moins une des
/// compagnies qui ont deja un mot de passe, et toutes celles qu'il ouvre deviennent les siennes. Une compagnie qui a deja
/// son mot de passe donne aussi `actuel` (c'est lui que le rattachement remplace). Un refus n'ecrit rien. Rend les noms des
/// compagnies de l'administrateur.
pub fn rattacher(inst: &Path, racine: &Path, admin: &socle::secret::Secret, actuel: Option<&socle::secret::Secret>, poste: &Poste) -> R<Vec<String>> {
    if compagnie::bridage::est_bride_de(inst) {
        return Err(socle::echec::refus("Le logiciel est bridé : il ne gère que des compagnies fictives."));
    }
    if compagnies::est_fictive(racine)? {
        return Err(socle::echec::refus("Une compagnie fictive s'ouvre sans mot de passe : elle n'a pas d'administrateur."));
    }
    let Some(rel) = DossierRattache::de(inst, racine)? else {
        let a_part = HorsDeLInstallation { chemin: racine.to_string_lossy().into_owned(), installation: inst.to_string_lossy().into_owned() };
        return Err(socle::echec::refus_avec("Ce dossier n'est pas une compagnie de cette installation.", socle::echec::APart::forme(a_part)));
    };
    if est_rattachee(inst, racine)? {
        return Err(socle::echec::refus("Cette compagnie est déjà gérée par l'administrateur."));
    }
    if admin.devoiler().is_empty() {
        return Err(socle::echec::refus("Tapez le mot de passe de l'administrateur. Rien n'a changé."));
    }
    let groupe = rattachees(inst)?;
    let mut nouvelles: Vec<PathBuf> = Vec::new();
    if groupe.is_empty() {
        let mut candidates: Vec<Compagnie> = Vec::new();
        for c in reelles(inst)? {
            if DossierRattache::de(inst, &c.racine)?.as_ref() != Some(&rel) && exigee(poste, &c.racine)? {
                candidates.push(c);
            }
        }
        if candidates.is_empty() {
            return Err(socle::echec::refus("Aucune autre compagnie n'a encore de mot de passe : choisissez celui de cette compagnie."));
        }
        for c in &candidates {
            if ouvre(poste, &c.racine, admin)? {
                nouvelles.push(c.racine.clone());
            }
        }
        if nouvelles.is_empty() {
            let noms: Vec<String> = candidates.iter().map(|c| c.nom.clone()).collect();
            return Err(socle::refus!("Ce mot de passe n'ouvre pas {} : ce n'est pas celui de l'administrateur. Rien n'a changé.", en_liste(&noms)));
        }
    } else if !ouvre_une(poste, &groupe, admin)? {
        return Err(socle::echec::refus("Ce n'est pas le mot de passe de l'administrateur. Rien n'a changé."));
    }
    let coffre = poste.coffre(racine);
    let deja = coffre.ouverture_exigee()?;
    let actuel = actuel.filter(|a| !a.devoiler().is_empty());
    if deja {
        match actuel {
            None => return Err(socle::echec::refus("Tapez aussi le mot de passe actuel de cette compagnie : c'est lui que celui de l'administrateur remplace. Rien n'a changé.")),
            Some(a) if !ouvre(poste, racine, a)? => return Err(socle::echec::refus("Le mot de passe actuel de cette compagnie est refusé. Rien n'a changé.")),
            Some(_) => {}
        }
    }
    let octets = coffre.preparer_ouverture(admin, actuel).map_err(|e| e.reformuler(|m| format!("{} Rien n'a changé.", m.trim_end_matches(" Rien n'a ete pose."))))?;
    let chemin = coffre.chemin();
    let avant = tel_qu_il_est(&chemin)?;
    remplacer(&chemin, &octets).map_err(|m| socle::refus!("Le coffre de cette compagnie ne s'écrit pas ({}). Rien n'a changé.", m.phrase))?;
    let mut entrees = lire_registre(inst)?;
    for r in nouvelles.iter().chain(std::iter::once(&racine.to_path_buf())) {
        if let Some(dossier) = DossierRattache::de(inst, r)? {
            if !entrees.iter().any(|x| x.dossier == dossier) {
                entrees.push(EntreeRegistre { dossier, depuis: poste.maintenant });
            }
        }
    }
    if let Err(m) = ecrire_registre(inst, &entrees) {
        let phrase = format!("Le registre de l'administrateur ne s'écrit pas ({}). Rien n'a changé.", m.phrase);
        return Err(et_la_remise(phrase, remettre(&chemin, &avant)));
    }
    noms_de(inst, &rattachees(inst)?)
}

/// Ce que le refus d'un dossier hors de l'installation porte a part : le dossier, et l'installation.
#[derive(Serialize)]
struct HorsDeLInstallation {
    chemin: String,
    installation: String,
}

/// DETACHER `racine` : elle recoit son propre mot de passe (`nouveau`, tape deux fois), et celui de l'administrateur
/// (`admin`, verifie) ne l'ouvre plus. Un refus n'ecrit rien.
pub fn detacher(inst: &Path, racine: &Path, admin: &socle::secret::Secret, nouveau: &socle::secret::Secret, confirmation: &socle::secret::Secret, poste: &Poste) -> R<()> {
    if !est_rattachee(inst, racine)? {
        return Err(socle::echec::refus("Cette compagnie n'est pas gérée par l'administrateur : elle a déjà son propre mot de passe."));
    }
    if !ouvre(poste, racine, admin)? {
        return Err(socle::echec::refus("Ce n'est pas le mot de passe de l'administrateur. Rien n'a changé."));
    }
    if !nouveau.egal_a(confirmation.devoiler()) {
        return Err(socle::echec::refus("Les deux saisies du nouveau mot de passe diffèrent. Rien n'a changé."));
    }
    if nouveau.egal_a(admin.devoiler()) {
        return Err(socle::echec::refus("Choisissez un mot de passe différent de celui de l'administrateur : c'est lui qui la sépare des autres. Rien n'a changé."));
    }
    let coffre = poste.coffre(racine);
    let octets = coffre.preparer_ouverture(nouveau, Some(admin)).map_err(|e| e.reformuler(|m| format!("{} Rien n'a changé.", m.trim_end_matches(" Rien n'a ete pose."))))?;
    let rel = DossierRattache::de(inst, racine)?;
    let avant_registre = lire_registre(inst)?;
    let reste: Vec<EntreeRegistre> = avant_registre.iter().filter(|e| Some(&e.dossier) != rel.as_ref()).cloned().collect();
    ecrire_registre(inst, &reste).map_err(|m| socle::refus!("Le registre de l'administrateur ne s'écrit pas ({}). Rien n'a changé.", m.phrase))?;
    if let Err(m) = remplacer(&coffre.chemin(), &octets) {
        let phrase = format!("Le coffre de cette compagnie ne s'écrit pas ({}). Rien n'a changé.", m.phrase);
        return Err(et_la_remise(phrase, ecrire_registre(inst, &avant_registre)));
    }
    Ok(())
}

/// CHANGER le mot de passe de l'administrateur : toutes ses compagnies se rescellent d'un coup. `actuel` doit ouvrir
/// chacune ; tout se prepare d'abord (si une seule refuse, rien ne s'ecrit) ; puis chaque coffre est remplace, et si un
/// remplacement echoue, ceux deja faits reviennent a leur etat d'avant. Rend les noms des compagnies rescellees.
pub fn changer(inst: &Path, actuel: &socle::secret::Secret, nouveau: &socle::secret::Secret, confirmation: &socle::secret::Secret, poste: &Poste) -> R<Vec<String>> {
    let groupe = rattachees(inst)?;
    if groupe.is_empty() {
        return Err(socle::echec::refus("Ce logiciel n'a pas d'administrateur : chaque compagnie a son propre mot de passe."));
    }
    if !nouveau.egal_a(confirmation.devoiler()) {
        return Err(socle::echec::refus("Les deux saisies du nouveau mot de passe diffèrent. Rien n'a changé."));
    }
    let mut prets: Vec<(PathBuf, Vec<u8>, Option<Vec<u8>>)> = Vec::new();
    for r in &groupe {
        let nom = nom_de(inst, r)?;
        if !ouvre(poste, r, actuel)? {
            return Err(socle::refus!("Le mot de passe actuel n'ouvre pas {} : rien n'a changé, dans aucune compagnie.", nom));
        }
        let coffre = poste.coffre(r);
        let octets = coffre
            .preparer_ouverture(nouveau, Some(actuel))
            .map_err(|e| e.reformuler(|m| format!("{} : {} Rien n'a changé, dans aucune compagnie.", nom, m.trim_end_matches(" Rien n'a ete pose."))))?;
        let chemin = coffre.chemin();
        let avant = tel_qu_il_est(&chemin)?;
        prets.push((chemin, octets, avant));
    }
    for (i, (chemin, octets, _)) in prets.iter().enumerate() {
        if let Err(m) = remplacer(chemin, octets) {
            let phrase = format!("Un coffre ne s'écrit pas ({}) : tous sont revenus à l'ancien mot de passe.", m.phrase);
            let remise = prets[..i].iter().map(|(c, _, avant)| remettre(c, avant)).collect::<R<Vec<()>>>().map(|_| ());
            return Err(et_la_remise(phrase, remise));
        }
    }
    noms_de(inst, &groupe)
}

// ------------------------------------------------------------------ le tableau d'une compagnie

/// CE QU'EST UNE DECLARATION DU TABLEAU : la DSN d'un mois, un signalement, une declaration hors DSN (a faire sur le
/// service de l'organisme), une DPAE.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Dsn,
    Signalement,
    HorsDsn,
    Dpae,
}

/// OU EN EST UN FICHIER DSN ECRIT (mensuelle ou signalement), lu du journal : a tester (ecrit, pas encore essaye), en
/// test (parti, bilan attendu), teste (conforme), test refuse, ou la paie changee depuis l'ecriture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Etape {
    ATester,
    EnTest,
    Testee,
    TestRefuse,
    PaieChangee,
}

impl Etape {
    /// Ce qu'on dit d'un fichier a cette etape.
    fn marche(self) -> &'static str {
        match self {
            Etape::ATester => "Écrite : prête pour le dépôt de test.",
            Etape::EnTest => "Partie en test, compte rendu attendu : le dépôt réel se fait une fois le test revenu conforme.",
            Etape::Testee => "Testée, conforme : prête à envoyer pour de vrai.",
            Etape::TestRefuse => "Le test a été refusé : à corriger dans la compagnie, puis à retester.",
            Etape::PaieChangee => "La paie a changé depuis l'écriture : réécrire le mois, le tester, puis l'envoyer.",
        }
    }
}

/// CE QUI EST PRET A PARTIR : rien (aucun fichier ecrit a deposer), en test (ecrit, pas encore essaye), en reel (teste,
/// conforme, et le fichier est reel). Il s'ecrit `null`, ou par son mode (`test`, `reel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Pret {
    Rien,
    Pour(Mode),
}

/// UNE DECLARATION DU TABLEAU D'UNE COMPAGNIE, telle qu'elle se garde (`TableauCompagnie`) : sa cle (celle du rappel),
/// ce qu'elle est, son titre, son mois (une DSN), sa date limite et comment la dire, son detail, la marche a suivre, les
/// lieux ou la faire (hors DSN), le fichier ecrit et ou il en est, et ce qui est pret a partir.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub(crate) cle: crate::rappels::CleDEcheance,
    pub en_retard: bool,
    pub genre: Genre,
    pub titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mois: Option<Mois>,
    pub butoir: Option<Jour>,
    /// Quand, en une phrase (« le 05/12/2026 à 12:00 »).
    #[serde(rename = "quand")]
    pub quand_dit: Option<String>,
    pub detail: String,
    pub marche: Option<String>,
    /// Les services ou elle se fait (une declaration hors DSN qui les nomme) ; aucun pour les autres.
    pub ou: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::fichiers::ecrire_chemin")]
    pub fichier: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etape: Option<Etape>,
    pub pret: Pret,
}

/// LE TABLEAU D'UNE COMPAGNIE tel qu'il se garde (`config/.tableau.json`) : son jour, ses declarations, l'empreinte de la
/// compagnie qu'il a lue (`etat_garde::empreinte_de`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableauCompagnie {
    pub le: Jour,
    pub declarations: Vec<Declaration>,
    pub empreinte: socle::fichiers::Empreinte,
}

/// Ou en est un fichier DSN ecrit (mensuelle ou signalement), lu du journal : `None` quand un depot reel accepte de ce
/// contenu est note. Les memes lectures que l'etape de depot du mois (`crate::etapes`, la route `etat-du-mois`).
fn etape_du_fichier(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, lignes: &[envois::journal::Ligne], chemin: &Path, mensuelle: Option<Mois>) -> R<Option<Etape>> {
    let octets = socle::fichiers::octets(chemin).map_err(|e| socle::echec::du_disque(&chemin, &e).reclasser(Classe::Disque))?;
    let empreinte = socle::fichiers::Empreinte::des_octets(&octets).courte();
    if etats::deja_depose(lignes, documents::Acte::Dsn, &empreinte).is_some() {
        return Ok(None);
    }
    if let Some(m) = mensuelle {
        if crate::etapes::Moteur::nouveau(ctx, compagnie).paie_changee_depuis_l_ecriture(m, chemin)?.is_some() {
            return Ok(Some(Etape::PaieChangee));
        }
    }
    let nom = socle::fichiers::NomDeFichier::du(chemin)?;
    let r = etats::repetition(lignes, documents::Acte::Dsn, &empreinte, &nom);
    Ok(Some(match r.etat {
        etats::EtatDuTest::Ecrite => Etape::ATester,
        etats::EtatDuTest::EnTest => Etape::EnTest,
        etats::EtatDuTest::Testee => Etape::Testee,
        etats::EtatDuTest::TestRefuse => Etape::TestRefuse,
    }))
}

/// Le fichier d'un signalement ecrit, s'il y en a un, dans le dossier du mois ou il se range (le nom compare sans casse).
fn fichier_ecrit(racine: &Path, mois: socle::mois::Mois, piece: documents::PieceDuMois, nom: &str) -> R<Option<PathBuf>> {
    Ok(fichiers_de(racine, mois, piece)?.into_iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(nom))))
}

/// Les fichiers du dossier du mois `mois` ou se range le signalement `piece` (`PieceDuMois::dossier`), lus par les
/// sorties du mois : aucun s'il n'en a pas.
fn fichiers_de(racine: &Path, mois: socle::mois::Mois, piece: documents::PieceDuMois) -> R<Vec<PathBuf>> {
    let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(racine, mois)?;
    let mut out = Vec::new();
    for n in sorties.noms(piece.dossier())? {
        out.push(sorties.fichier_liste(piece.dossier(), &n)?);
    }
    Ok(out)
}

/// Le fichier que l'ecriture d'un signalement pose pour cette obligation (`routes::imprevus` : `arret-signaler`,
/// `fin-contrat-signaler`), d'apres la cle du rappel (`<obligation>:<salarie>:<jour>`, `fin-contrat:<salarie>:<fin>`).
fn fichier_du_signalement(ctx: &Contexte, cle: &crate::rappels::CleDEcheance) -> R<Option<PathBuf>> {
    let crate::rappels::CleDEcheance::DuSalarie { quoi: genre, salarie, jour } = cle else { return Ok(None) };
    let mois = jour.mois_civil();
    let compact = jour.aaaammjj();
    use crate::obligations::CleDObligation as C;
    use crate::rappels::QuoiDuSalarie as Q;
    use documents::PieceDuMois as P;
    // Le nom d'un signalement : le prefixe de sa sorte, le salarie, le jour (`imprevus`).
    let nom = |piece: P| format!("{}{}_{}.dsn", piece.sorte().prefixe(), salarie, compact);
    let piece = match genre {
        Q::Obligation(C::SignalementArret) => P::SignalementArret,
        // L'annule-et-remplace s'ecrit a cote du signalement parti, sous `_AR<ordre>` : le dernier ecrit.
        Q::Obligation(C::SignalementArretRectificatif) => {
            let piece = P::SignalementArret;
            let tete = format!("{}{}_{}_ar", piece.sorte().prefixe(), salarie, compact).to_lowercase();
            let rang = |p: &PathBuf| -> Option<droit::natures::NumeroDOrdre> {
                let n = p.file_name()?.to_string_lossy().to_lowercase();
                // Un nom qui ne finit pas par un numero d'ordre n'est pas un annule-et-remplace.
                droit::natures::NumeroDOrdre::lu(n.strip_prefix(&tete)?.strip_suffix(".dsn")?)
            };
            return Ok(fichiers_de(&ctx.racine, mois, piece)?.into_iter().filter_map(|p| rang(&p).map(|r| (r, p))).max_by_key(|(r, _)| *r).map(|(_, p)| p));
        }
        Q::Obligation(C::SignalementReprise) => P::SignalementReprise,
        Q::FinContrat => P::SignalementFinContrat,
        Q::Obligation(C::SignalementFinContrat | C::DeclarationAccident | C::DeclarationMaladieProfessionnelle | C::AttestationSalaire) | Q::PartiIllisible => return Ok(None),
    };
    fichier_ecrit(&ctx.racine, mois, piece, &nom(piece))
}

/// Le defaut d'un rappel qui ne porte pas ce que son genre exige.
fn rappel_incomplet(quoi: &str) -> Echec {
    erreur(Classe::DefautDuLogiciel, format!("Défaut du logiciel : un rappel {} ne porte pas ce qu'il faut pour le tableau.", quoi))
}

/// Une declaration du tableau, a partir d'un rappel de la compagnie ; `None` pour un rappel qui n'en est pas une, ou une
/// declaration deja deposee.
fn declaration(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, lignes: &[envois::journal::Ligne], r: &EcheanceDite) -> R<Option<Declaration>> {
    let mut fichier: Option<PathBuf> = None;
    let mut mensuelle: Option<Mois> = None;
    let mut d = match r.quoi {
        GenreDEcheance::Dsn => {
            let mois = r.mois.ok_or_else(|| rappel_incomplet("de DSN"))?;
            let e = r.echeance_depot.as_ref().ok_or_else(|| rappel_incomplet("de DSN"))?;
            let marche = match r.etape {
                Some(EtapeDEcheance::ASaisir) => Some("Saisir le mois dans la compagnie (vide s'il n'y a pas eu de paie : une DSN « néant » se dépose aussi)."),
                Some(EtapeDEcheance::AProduire) => Some("Écrire le mois dans la compagnie : la DSN s'écrit avec les bulletins, puis se teste."),
                Some(EtapeDEcheance::ACorriger) => Some("Corriger dans la compagnie, réécrire le mois, puis retester."),
                Some(EtapeDEcheance::ADeposer | EtapeDEcheance::DUneObligation(_)) | None => None,
            };
            if r.etape == Some(EtapeDEcheance::ADeposer) {
                fichier = r.fichier.clone();
                mensuelle = Some(mois);
            }
            Declaration {
                cle: r.cle.clone(),
                en_retard: r.en_retard,
                genre: Genre::Dsn,
                titre: format!("DSN de {}", mois.libelle(socle::mois::Graphie::Accentuee)),
                mois: Some(mois),
                butoir: Some(e.limite.jour_de_paris()),
                quand_dit: Some(e.phrase.clone()),
                detail: r.detail.clone(),
                marche: marche.map(String::from),
                ou: Vec::new(),
                fichier: None,
                etape: None,
                pret: Pret::Rien,
            }
        }
        // Un arret dont ce qui est parti ne se lit pas n'est pas une declaration : son rappel dit quoi corriger dans la
        // compagnie.
        GenreDEcheance::Obligation if matches!(r.cle, crate::rappels::CleDEcheance::DuSalarie { quoi: crate::rappels::QuoiDuSalarie::PartiIllisible, .. }) => return Ok(None),
        GenreDEcheance::Obligation => {
            let ob = r.obligation.as_ref().ok_or_else(|| rappel_incomplet("d'obligation"))?;
            let butoir = ob.jour_butoir();
            let quand_dit = ob.quand_dit();
            let detail = if ob.phrase.is_empty() { r.detail.clone() } else { ob.phrase.clone() };
            let (genre, marche, ou) = if ob.cle.est_un_signalement() {
                fichier = fichier_du_signalement(ctx, &r.cle)?;
                let marche = if r.a_saisir.is_empty() {
                    "Écrire le signalement dans la compagnie (Imprévus, ou la colonne du mois), puis le tester."
                } else {
                    "Compléter le contrat dans la compagnie, puis écrire le signalement."
                };
                (Genre::Signalement, marche, Vec::new())
            } else {
                // HORS DSN : la declaration d'accident, l'attestation de salaire. Le logiciel ne la fait pas : ou la faire.
                // Seule une obligation qui nomme ses lieux en a ; une phrase n'en nomme aucun.
                let lieux: Vec<String> = if let Some(declarations::obligations::Ou::Lieux(l)) = &ob.ou {
                    l.iter().map(|x| x.libelle.clone()).collect()
                } else {
                    Vec::new()
                };
                (Genre::HorsDsn, "Elle ne part pas avec la DSN : à faire sur le service de l'organisme, puis à dire faite dans la compagnie.", lieux)
            };
            Declaration { cle: r.cle.clone(), en_retard: r.en_retard, genre, titre: r.titre.clone(), mois: None, butoir, quand_dit, detail, marche: Some(marche.into()), ou, fichier: None, etape: None, pret: Pret::Rien }
        }
        GenreDEcheance::Dpae => {
            let jour = r.date;
            Declaration {
                cle: r.cle.clone(),
                en_retard: r.en_retard,
                genre: Genre::Dpae,
                titre: r.titre.clone(),
                mois: None,
                quand_dit: jour.map(|j| format!("le {}", j.jj_mm_aaaa())),
                butoir: jour,
                detail: r.detail.clone(),
                marche: Some("La DPAE se dépose dans la compagnie, avant la première heure de travail.".into()),
                ou: Vec::new(),
                fichier: None,
                etape: None,
                pret: Pret::Rien,
            }
        }
        GenreDEcheance::DeLAnnee(_) => return Ok(None),
    };
    if let Some(f) = fichier.filter(|f| f.is_file()) {
        // Le depot reel de ce contenu est deja note : le rappel se taira au prochain releve.
        let Some(etape) = etape_du_fichier(ctx, compagnie, lignes, &f, mensuelle)? else { return Ok(None) };
        // Le mode que le fichier dit (S10.G00.00.005), tel que sa fabrication l'a note : seul un fichier reel teste part
        // en reel.
        let mode_du_fichier = compagnie::pieces_ecrites::trace_de_la_dsn(&ctx.racine, &f)?.map(|t| t.envoi);
        d.pret = match (etape, mode_du_fichier) {
            (Etape::ATester, _) => Pret::Pour(Mode::Test),
            (Etape::Testee, Some(Mode::Reel)) => Pret::Pour(Mode::Reel),
            (Etape::Testee, Some(Mode::Test) | None) | (Etape::EnTest | Etape::TestRefuse | Etape::PaieChangee, _) => Pret::Rien,
        };
        d.fichier = Some(f);
        d.etape = Some(etape);
        d.marche = Some(etape.marche().into());
    }
    Ok(Some(d))
}

/// Le plus presse d'abord : en retard, puis par date limite ; sans date, a la fin.
fn cle_d_urgence(en_retard: bool, butoir: &Option<Jour>) -> (bool, bool, Option<Jour>) {
    (!en_retard, butoir.is_none(), *butoir)
}

/// LE TABLEAU DE LA COMPAGNIE `ctx` : ses declarations obligatoires, du plus presse au moins presse, chacune avec sa date
/// limite et, pour ce qui part par la DSN, ou en est son fichier. Ecrit dans `config/.tableau.json` (ce que l'accueil lit).
pub(crate) fn tableau_compagnie(ctx: &Contexte) -> R<TableauCompagnie> {
    // L'EMPREINTE DE TOUTE LA COMPAGNIE, prise avant (celle de l'etat d'ouverture, `etat_garde::empreinte_de`) : le fil de
    // la fenetre ne le refait pas tant qu'elle n'a pas bouge (`FileDesEtats::faire_le_tableau`).
    let empreinte = crate::etat_garde::empreinte_de(&ctx.racine, None, ctx.aujourdhui);
    let compagnie = &variables_de_la_compagnie(&ctx.racine);
    let rappels = crate::rappels::rappels_dus(ctx, compagnie).map_err(|e| e.reclasser(Classe::Refuse))?;
    let lignes = envois::journal::lu(&ctx.racine).map(|j| j.lignes)?;
    let mut declarations = Vec::new();
    for r in &rappels {
        if let Some(d) = declaration(ctx, compagnie, &lignes, r)? {
            declarations.push(d);
        }
    }
    declarations.sort_by_key(|d| cle_d_urgence(d.en_retard, &d.butoir));
    let t = TableauCompagnie { le: ctx.aujourdhui, declarations, empreinte };
    socle::ecriture::ecrire_json(&socle::fichiers::TABLEAU_GARDE.dans(&ctx.racine), &t, 2)?;
    Ok(t)
}

fn o_de(o: &Options, racine: &Path) -> Options {
    Options { date: o.date, ..Options::de_la_compagnie(racine) }
}

/// Le tableau d'une compagnie, refait (sa propre compagnie de routes, sa racine en argument) ; son refus en phrase.
fn refaire_compagnie(o: &Options, racine: &Path) -> R<TableauCompagnie> {
    let oc = o_de(o, racine);
    let ctx = crate::service::contexte(&oc)?;
    tableau_compagnie(&ctx)
}

/// UNE COMPAGNIE DU TABLEAU DE L'ADMINISTRATEUR : son identifiant et sa couleur a l'accueil, son nom, le jour de son
/// tableau, ce qui l'empeche de se faire, combien de declarations, et combien sont pretes.
#[derive(Debug, Serialize)]
pub struct CompagnieDuTableau {
    pub id: Option<compagnie::installation::IdDeCompagnie>,
    pub nom: String,
    pub couleur: Option<compagnie::installation::CouleurDeCompagnie>,
    pub le: Option<Jour>,
    pub erreur: Option<String>,
    pub declarations: usize,
    pub pretes_test: usize,
    pub pretes_reel: usize,
}

/// UNE DECLARATION DU TABLEAU DE L'ADMINISTRATEUR : celle de sa compagnie, la compagnie qui la porte, et sa date limite
/// telle que la ligne la dit.
#[derive(Debug, Serialize)]
pub struct DeclarationDuTableau {
    #[serde(flatten)]
    pub declaration: Declaration,
    pub compagnie: String,
    pub id: Option<compagnie::installation::IdDeCompagnie>,
    pub couleur: Option<compagnie::installation::CouleurDeCompagnie>,
    pub limite_dit: Option<String>,
}

/// Ce que le depot groupe propose, en test ou en reel : combien de declarations, de compagnies, s'il se propose (au
/// moins deux compagnies), son bouton, et la demande du mot de passe (en reel).
#[derive(Debug, Serialize)]
pub struct Propose {
    pub declarations: usize,
    pub compagnies: usize,
    pub propose: bool,
    pub bouton: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demande: Option<compagnie::demande::DemandeDuMotDePasse>,
}

/// LA DEMANDE DU MOT DE PASSE DU DEPOT GROUPE REEL : celui de l'administrateur, pour `declarations` DSN dans `compagnies`
/// compagnies. Le tableau la rend a l'accueil, le depot la pose lui-meme sans elle (`deposer`) : les memes mots.
fn demande_du_depot_groupe(inst: &Path, declarations: usize, compagnies: usize) -> R<compagnie::demande::DemandeDuMotDePasse> {
    let qui = compagnie::demande::QuiOuvre::Administrateur(en_liste(&noms_de(inst, &rattachees(inst)?)?));
    let geste = format!(
        "déposer en réel {}, dans {}",
        socle::ecran::compte(declarations, "DSN prête", "DSN prêtes"),
        socle::ecran::compte(compagnies, "compagnie", "compagnies")
    );
    Ok(compagnie::demande::DemandeDuMotDePasse::de(&qui, &geste))
}

/// Le depot groupe, en test et en reel.
#[derive(Debug, Serialize)]
pub struct Groupe {
    pub test: Propose,
    pub reel: Propose,
}

/// LE TABLEAU DE L'ADMINISTRATEUR : sa phrase et ses lignes, ses compagnies, les declarations de toutes du plus presse au
/// moins presse, ce que le depot groupe propose, et s'il est le garde (sans calcul) ou refait.
#[derive(Debug, Serialize)]
pub struct TableauAdministrateur {
    pub phrase: Phrase,
    pub phrases: Vec<String>,
    pub compagnies: Vec<CompagnieDuTableau>,
    pub declarations: Vec<DeclarationDuTableau>,
    pub groupe: Groupe,
    pub garde: bool,
}

impl Dite for TableauAdministrateur {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LE TABLEAU DE L'ADMINISTRATEUR, a partir du tableau de chaque compagnie (`garde` : celui qui est garde, sans calcul ;
/// sinon refait). Les declarations de toutes, du plus presse au moins presse, ce que le depot groupe propose, et ses
/// phrases : combien de declarations, puis chacune (sa compagnie, ce qu'elle est, quand).
fn assembler(inst: &Path, par_compagnie: Vec<(PathBuf, R<TableauCompagnie>)>, garde: bool) -> R<TableauAdministrateur> {
    let mut cies = Vec::new();
    let mut toutes: Vec<DeclarationDuTableau> = Vec::new();
    let (mut test_n, mut test_k, mut reel_n, mut reel_k) = (0, 0, 0, 0);
    for (racine, t) in par_compagnie {
        let fiche = fiche_de(inst, &racine)?;
        let nom = match &fiche {
            Some(c) => c.nom.clone(),
            None => nom_de(inst, &racine)?,
        };
        let id = fiche.as_ref().map(|c| c.id.clone());
        let couleur = fiche.as_ref().map(|c| c.couleur.clone());
        let (decl, le, erreur) = match t {
            Ok(t) => (t.declarations, Some(t.le), None),
            Err(m) => (Vec::new(), None, Some(m.phrase)),
        };
        let pt = decl.iter().filter(|d| d.pret == Pret::Pour(Mode::Test)).count();
        let pr = decl.iter().filter(|d| d.pret == Pret::Pour(Mode::Reel)).count();
        test_n += pt;
        reel_n += pr;
        test_k += usize::from(pt > 0);
        reel_k += usize::from(pr > 0);
        cies.push(CompagnieDuTableau { id: id.clone(), nom: nom.clone(), couleur: couleur.clone(), le, erreur, declarations: decl.len(), pretes_test: pt, pretes_reel: pr });
        for d in decl {
            // Sa date limite, telle que la ligne la dit.
            let limite_dit = d.quand_dit.as_ref().map(|q| if d.en_retard { format!("en retard — c'était {}", q) } else { format!("au plus tard {}", q) });
            toutes.push(DeclarationDuTableau { declaration: d, compagnie: nom.clone(), id: id.clone(), couleur: couleur.clone(), limite_dit });
        }
    }
    toutes.sort_by_key(|d| cle_d_urgence(d.declaration.en_retard, &d.declaration.butoir));
    let phrases: Vec<String> = toutes
        .iter()
        .map(|d| {
            let quand: String = d.declaration.quand_dit.iter().map(String::as_str).collect();
            format!("{} : {}, {}{}", d.compagnie, d.declaration.titre, if d.declaration.en_retard { "en retard, c'était " } else { "au plus tard " }, quand)
        })
        .collect();
    let phrase = socle::phrase!("Déclarations à faire : {} ; compagnies : {}.", phrases.len(), cies.len());
    Ok(TableauAdministrateur {
        phrase,
        phrases,
        compagnies: cies,
        declarations: toutes,
        // RIEN DE GROUPE tant qu'il n'y a pas au moins deux compagnies avec quelque chose de pret : sinon le depot se fait
        // comme d'habitude, dans la compagnie.
        groupe: Groupe {
            test: Propose { declarations: test_n, compagnies: test_k, propose: test_k >= 2, bouton: format!("Tester les {} DSN écrites", test_n), demande: None },
            reel: Propose { declarations: reel_n, compagnies: reel_k, propose: reel_k >= 2, bouton: format!("Déposer les {} DSN prêtes", reel_n), demande: Some(demande_du_depot_groupe(inst, reel_n, reel_k)?) },
        },
        garde,
    })
}

/// Le tableau de l'administrateur a partir du tableau de chaque compagnie, deja fait ailleurs (le fil de la fenetre) : celui de chacune, ou son refus en phrase.
pub fn tableau_de(inst: &Path, par_compagnie: Vec<(PathBuf, R<TableauCompagnie>)>) -> R<TableauAdministrateur> {
    assembler(inst, par_compagnie, false)
}

/// Le tableau tel qu'il est garde : AUCUN CALCUL, la lecture de `config/.tableau.json` de chaque compagnie rattachee.
/// L'accueil le montre tout de suite ; la fenetre le refait ensuite en fond (`tableau`).
pub(crate) fn tableau_garde(inst: &Path) -> R<TableauAdministrateur> {
    let par = rattachees(inst)?
        .into_iter()
        .map(|r| {
            let f = socle::fichiers::TABLEAU_GARDE.dans(&r);
            let t = if f.is_file() { socle::forme::lire_fichier(&f, "Le tableau gardé de la compagnie ne se lit pas.") } else { Err(socle::echec::refus("Pas encore lu : le tableau se fait.")) };
            (r, t)
        })
        .collect();
    assembler(inst, par, true)
}

/// Le tableau refait, compagnie par compagnie. `relever` : avant, pour ce qui est parti en test et attend son compte rendu,
/// aller le chercher (la route `bilan-repetition` de la compagnie, comme la page d'une compagnie le fait).
pub fn tableau(o: &Options, inst: &Path, relever: bool) -> R<TableauAdministrateur> {
    let mut par = Vec::new();
    for r in rattachees(inst)? {
        if relever {
            // Ce qui est parti en test et attend son compte rendu se releve ; ce qui en revient se voit dans le tableau
            // refait juste apres. Un releve refuse se dit a la ligne de sa compagnie, a la place de son tableau.
            match refaire_compagnie(o, &r) {
                Ok(t) => {
                    let mut refuse = None;
                    for d in t.declarations.iter().filter(|d| d.etape == Some(Etape::EnTest)) {
                        let charge = en_charge(designation(d)?)?;
                        if let Some(x) = crate::servir_la_route(&o_de(o, &r), Route::BilanRepetition, &charge).refus() {
                            refuse = Some(Echec { classe: x.classe, phrase: x.phrase.clone(), a_part: None });
                            break;
                        }
                    }
                    if let Some(e) = refuse {
                        par.push((r, Err(e)));
                        continue;
                    }
                }
                // La compagnie ne se refait pas : sa ligne le dit.
                Err(e) => {
                    par.push((r, Err(e)));
                    continue;
                }
            }
        }
        let t = refaire_compagnie(o, &r);
        par.push((r, t));
    }
    assembler(inst, par, false)
}

// ------------------------------------------------------------------ le depot groupe

/// CE QU'UNE DECLARATION DU DEPOT GROUPE A DONNE : sa compagnie, ce qu'elle est, son fichier, si elle est partie (et la
/// phrase qui le dit), ou son refus et sa classe.
#[derive(Debug, Serialize)]
pub struct Resultat {
    pub compagnie: String,
    pub titre: Option<String>,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub fichier: Option<PathBuf>,
    pub genre: Option<Genre>,
    pub parti: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phrase: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refus: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classe: Option<Classe>,
    /// Le flux de ce qui est parti (ce que `suivre-depot` prend pour suivre ses retours).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flux: Option<IdDeFlux>,
    /// Une declaration partie en reel, dont les retours se suivent (`administrateur-suivre`) : sa compagnie et ce que
    /// `suivre-depot` prend.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suivre: Option<ASuivre>,
}

/// CE QUI SE SUIT APRES UN DEPOT REEL DU GROUPE : la compagnie (son dossier rattache, tel que le registre le nomme) et la
/// charge de sa route `suivre-depot`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ASuivre {
    pub dossier: DossierRattache,
    #[serde(flatten)]
    pub(crate) depot: crate::depots::ChargeSuivre,
}

/// Dans une charge (`administrateur-suivre`), elle se dit d'un objet.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for ASuivre {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::Objet;
}

/// Ou en est une declaration suivie : sa compagnie, et ce que sa route `suivre-depot` rend.
#[derive(Debug, Serialize)]
pub struct Suivie {
    pub compagnie: String,
    #[serde(flatten)]
    pub(crate) suivi: crate::depots::Suivi,
}

/// CE QUE REND LE SUIVI DU DEPOT GROUPE : chaque declaration suivie, et si toutes sont tranchees (`fini`).
#[derive(Debug, Serialize)]
pub struct SuivisDuGroupe {
    pub phrase: Phrase,
    pub fini: bool,
    pub suivies: Vec<Suivie>,
}

impl Dite for SuivisDuGroupe {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LE SUIVI DU DEPOT GROUPE, juste apres un depot reel : chaque declaration partie se suit dans sa compagnie, par la meme
/// lecture que la page d'une compagnie (`routes::depots::suivre_depot`, son escalier : ses retours se cherchent hors de
/// toute marche). Une compagnie que le registre ne nomme pas se refuse. Rien ne part.
pub fn suivre(o: &Options, inst: &Path, a_suivre: Vec<ASuivre>) -> R<SuivisDuGroupe> {
    // Le groupe, et le nom de chaque compagnie a suivre, lus en une marche.
    let a_suivre = crate::marche(|| -> R<Vec<(PathBuf, String, crate::depots::ChargeSuivre)>> {
        let groupe = rattachees(inst)?;
        let mut lues = Vec::new();
        for s in a_suivre {
            let racine = s.dossier.racine(inst);
            if !groupe.contains(&racine) {
                return Err(erreur(Classe::Refuse, format!("La compagnie « {} » n'est pas rattachée à l'administrateur : rien n'est suivi.", s.dossier)));
            }
            let nom = nom_de(inst, &racine)?;
            lues.push((racine, nom, s.depot));
        }
        Ok(lues)
    })?;
    let mut suivies = Vec::new();
    let (mut tranches, mut attendent, mut fermees) = (0, 0, 0);
    for (racine, compagnie, depot) in a_suivre {
        let options = o_de(o, &racine);
        // Une compagnie qui ne s'ouvre pas (une valeur a redire) le dit sur sa ligne, et n'attend aucun retour : rien ne
        // la suit tant qu'elle ne s'ouvre pas. Tout autre echec refuse le suivi.
        let suivi = match crate::depots::suivre_depot(&crate::guichet::Escalier::Route { options: &options, route: crate::catalogue::Route::SuivreDepot, mois: None }, depot) {
            Ok(suivi) => {
                if suivi.fini { tranches += 1 } else { attendent += 1 }
                suivi
            }
            Err(e) if e.classe == Some(Classe::ValeurARedire) => {
                fermees += 1;
                crate::depots::Suivi::ne_s_ouvre_pas(&e)
            }
            Err(e) => return Err(e),
        };
        suivies.push(Suivie { compagnie, suivi });
    }
    let fini = attendent == 0;
    // Une compagnie qui ne s'ouvre pas n'est ni tranchee ni en attente : elle se compte a part.
    let fermees = if fermees == 0 { String::new() } else { format!(" {}.", socle::ecran::compte(fermees, "compagnie ne s'ouvre pas", "compagnies ne s'ouvrent pas")) };
    let phrase = if fini {
        socle::phrase!("{} : retours reçus.{}", socle::ecran::compte(tranches, "déclaration tranchée", "déclarations tranchées"), fermees)
    } else {
        socle::phrase!("{} attendent encore le retour de l'organisme.{}", socle::ecran::compte(attendent, "déclaration", "déclarations"), fermees)
    };
    Ok(SuivisDuGroupe { phrase, fini, suivies })
}

/// CE QUE REND LE DEPOT GROUPE : reel ou de test, combien sont partis et refuses, sa phrase, chaque declaration, et le
/// tableau refait.
#[derive(Debug, Serialize)]
pub struct DepotGroupe {
    pub phrase: Phrase,
    pub mode: Mode,
    pub partis: usize,
    pub refuses: usize,
    pub resultats: Vec<Resultat>,
    pub tableau: TableauAdministrateur,
}

impl Dite for DepotGroupe {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LE DEPOT GROUPE : ce qui est pret dans `mode` (en reel : teste et conforme ; en test : ecrit et pas encore essaye) dans les compagnies
/// de l'administrateur part, compagnie par compagnie, par la route `deposer` de chacune. `motdepasse` (reel) : celui que la
/// fenetre a fait taper au moment de l'acte ; sans lui, le moteur le demande a un humain. Rend, declaration par
/// declaration, ce qui est parti et ce qui a refuse, et le tableau refait.
///
/// UN DEPOT QUI POSTE (`guichet`) : il se sert hors de toute marche ; ce qu'il lit et ecrit prend chaque fois la sienne
/// (`crate::marche`), le mot de passe se tape entre deux, et chaque declaration part par la route `deposer` de sa
/// compagnie, qui prend ses marches elle-meme.
pub fn deposer(o: &Options, inst: &Path, mode: Mode, motdepasse: Option<socle::secret::Secret>) -> R<DepotGroupe> {
    // Ce qui est pret, decide maintenant, sur l'etat d'aujourd'hui (pas sur le tableau garde) : en une marche.
    let (groupe, a_faire, mut resultats) = crate::marche(|| -> R<_> {
        let groupe = rattachees(inst)?;
        if groupe.is_empty() {
            return Err(erreur(Classe::Refuse, "Ce logiciel n'a pas d'administrateur : chaque compagnie dépose depuis sa page. Rien n'est parti."));
        }
        let mut a_faire: Vec<(PathBuf, String, Declaration)> = Vec::new();
        let mut resultats: Vec<Resultat> = Vec::new();
        for r in &groupe {
            let nom = nom_de(inst, r)?;
            match refaire_compagnie(o, r) {
                Ok(t) => {
                    for d in t.declarations {
                        if d.pret == Pret::Pour(mode) {
                            a_faire.push((r.clone(), nom.clone(), d));
                        }
                    }
                }
                Err(m) => resultats.push(Resultat { compagnie: nom, titre: None, fichier: None, genre: None, parti: false, phrase: None, refus: Some(m.phrase), classe: None, flux: None, suivre: None }),
            }
        }
        Ok((groupe, a_faire, resultats))
    })?;
    // RIEN DE PRET : rien ne part, et la phrase dit pourquoi (ce n'est pas un refus : il n'y a rien a corriger).
    if a_faire.is_empty() {
        let phrase = match mode {
            Mode::Reel => "Aucune déclaration n'est prête à partir pour de vrai : une déclaration part en réel après un test revenu conforme.",
            Mode::Test => "Aucune déclaration écrite n'attend son dépôt de test.",
        };
        let refuses = resultats.len();
        return Ok(DepotGroupe { phrase: Phrase::fixe(phrase), mode, partis: 0, refuses, resultats, tableau: crate::marche(|| tableau(o, inst, false))? });
    }
    let mut mdp: Option<socle::secret::Secret> = None;
    if mode == Mode::Reel {
        let mut compagnies_pretes: Vec<&PathBuf> = a_faire.iter().map(|(r, _, _)| r).collect();
        compagnies_pretes.dedup();
        let demande = demande_du_depot_groupe(inst, a_faire.len(), compagnies_pretes.len())?;
        let m = match motdepasse.filter(|m| !m.devoiler().is_empty()) {
            Some(m) => m,
            None => compagnie::demande::mot_de_passe_de_l_acte(&a_faire[0].0, &demande).map_err(|e| e.reclasser(Classe::PreuveInsuffisante))?,
        };
        if !ouvre_une(&Poste::de_ce_poste(), &groupe, &m)? {
            return Err(erreur(Classe::PreuveInsuffisante, demande.refus("Rien n'est parti.")));
        }
        mdp = Some(m);
    }
    for (racine, nom, d) in &a_faire {
        let charge = en_charge(ChargeDeposer::de(designation(d)?, mode, mdp.clone()))?;
        // La route `deposer` de la compagnie, hors de toute marche : elle prend les siennes.
        let rep = crate::servir_la_route(&o_de(o, racine), Route::Deposer, &charge);
        compagnie::coffre::oublier_mot_de_passe_tape();
        let (parti, phrase, refus, classe, flux) = match rep.lire_cles::<FluxDuDepot>(&["flux"]) {
            Ok(FluxDuDepot { flux }) => {
                let phrase = match mode {
                    Mode::Reel => "Partie pour de vrai : son bilan arrive avec les retours.",
                    Mode::Test => "Partie en test, compte rendu attendu : le dépôt réel se fait une fois le test revenu conforme.",
                };
                // Le flux de ce qui est parti : celui que la route `deposer` rend (`depots::Deposee`, son depot fait).
                (true, Some(phrase), None, None, flux)
            }
            Err(r) => (false, None, Some(r.phrase), r.classe, None),
        };
        // Une declaration partie en reel se suit : la DPAE, la DSN et ses signalements (un depot hors DSN n'a pas de retour
        // a suivre ici).
        let quoi = match d.genre {
            Genre::Dpae => Some(Quoi::Dpae),
            Genre::Dsn | Genre::Signalement => Some(Quoi::Dsn),
            Genre::HorsDsn => None,
        };
        let suivre = match (mode, parti, quoi) {
            (Mode::Reel, true, Some(quoi)) => crate::marche(|| DossierRattache::de(inst, racine))?.map(|dossier| ASuivre {
                dossier,
                depot: crate::depots::ChargeSuivre { quoi, flux: flux.clone(), mois: d.mois },
            }),
            _ => None,
        };
        resultats.push(Resultat { compagnie: nom.clone(), titre: Some(d.titre.clone()), fichier: d.fichier.clone(), genre: Some(d.genre), parti, phrase, refus, classe, flux, suivre });
    }
    let partis = resultats.iter().filter(|r| r.parti).count();
    let refuses = resultats.len() - partis;
    let refuses_dit: String = (refuses > 0).then(|| format!(", {}", socle::ecran::compte(refuses, "refusée", "refusées"))).into_iter().collect();
    let phrase = socle::phrase!("{}{}.", socle::ecran::compte(partis, "déclaration partie", "déclarations parties"), refuses_dit);
    Ok(DepotGroupe { phrase, mode, partis, refuses, resultats, tableau: crate::marche(|| tableau(o, inst, false))? })
}

/// CE QUE LE DEPOT GROUPE LIT DE LA REPONSE DE `deposer` : le flux de ce qui est parti (`envois::depot_acte::DepotFait`,
/// que `depots::Deposee` rend a plat).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FluxDuDepot {
    flux: Option<envois::retours::IdDeFlux>,
}

/// La designation de la declaration `d` du tableau : la DSN de son mois, ou le signalement ecrit.
fn designation(d: &Declaration) -> R<Designation> {
    match (d.genre, d.mois, &d.fichier) {
        (Genre::Dsn, Some(m), _) => Ok(Designation::du_mois(Quoi::Dsn, m)),
        // Le chemin du signalement porte deja la racine de la compagnie : absolu, `depots::resoudre` le lit tel quel,
        // quel que soit le dossier d'ou l'on a ouvert l'installation.
        (_, _, Some(f)) => Ok(Designation::du_fichier(compagnie::installation::absolu(f)?)),
        _ => Err(erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : une déclaration prête sans mois ni fichier.")),
    }
}

/// Une charge de route, telle que `servir_la_route` la lit.
fn en_charge(c: impl serde::Serialize) -> R<crate::enveloppe::Charge> {
    crate::enveloppe::Charge::de_forme(&c)
}
