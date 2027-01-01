//! SUPPRIMER UNE COMPAGNIE, ET GARDER AU DEBLOCAGE CELLES QU'ON A AJOUTEES EN DEMO. Tout se decide ici ; la fenetre (`interface/mod.rs`) passe la saisie de la page et lache ce qu'elle tient
//! de la compagnie (sa veille, sa file sur le fil des calculs, son journal) au moment ou on le lui dit.
//!
//! SUPPRIMER (`supprimer`). Une FICTIVE LIVREE ne se supprime pas : elle se remet a zero (`maj::fictive_au_clic`),
//! et la route le refuse (`genre`). Une FICTIVE AJOUTEE (`installation::est_ajoutee`) se supprime sur une confirmation simple
//! de la page. Une COMPAGNIE REELLE (`prive/`, `compagnies/<nom>`) porte des documents qu'un employeur conserve (le double
//! des bulletins, cinq ans : code du travail, article L3243-4, `atelier/reference/sources/code-du-travail/
//! articles-20261021.md`) : la supprimer est irreversible, et se confirme PAR LE MOT DE PASSE DU LOGICIEL, tape par un
//! humain, comme un acte reel -- le popup de la page (`demanderMotDePasse`, `js/boites.js`) le met dans la charge ;
//! sans lui, le moteur le demande lui-meme (`demande::mot_de_passe_de_l_acte` : fenetre, terminal, ou refus). Il est
//! verifie sur le coffre de la compagnie ; un refus n'efface rien.
//!
//! EFFACER SUREMENT (`effacer`). Sous Windows, un dossier dont un fichier est ouvert s'efface a moitie. Le dossier est
//! d'abord RENOMME en dossier cache a cote (`.supprimee-<nom>-<instant>`) -- d'un coup : la tuile disparait --, puis
//! efface ; ce qui ne s'efface pas reste cache (l'accueil et la mise a jour ignorent un dossier qui
//! commence par un point) et s'efface au lancement suivant (`effacer_les_restes`). Avec la compagnie part sa seance
//! gardee a cote de la cle des seances (`Coffre::oublier_ouverture_gardee`). La derniere ouverte (la date de son `journal/interface.log`) se lit
//! sur le disque : rien a defaire.
//!
//! LES COMPAGNIES CREEES EN DEMO (`a_garder`, `repondre`). Un poste qui porte des fictives ajoutees demande, a l'accueil,
//! lesquelles garder ; tant qu'il en reste, la question revient. Celle qu'on GARDE devient une compagnie reelle
//! (`garder`) : elle passe sous `compagnies/`, perd son marqueur de fictive (`COPIE-DE-DEVELOPPEMENT.json`) et recoit sa
//! MENTION DE DEMO (`config/demo.json` : quand elle a ete creee, quand elle a ete gardee, les mois saisis jusque-la). Celle
//! qu'on ne garde pas est supprimee, par `supprimer` (une fictive ajoutee : sans mot de passe).
//!
//! CE QUI SUIT UNE COMPAGNIE GARDEE, tel quel : ses saisies, ses mois importes, ses journaux, ses fichiers ecrits. SON
//! COFFRE AUSSI : seul le mot de passe du logiciel l'ouvre (une fictive ajoutee d'avant, scellee par l'ancienne cle
//! du poste, s'ouvre encore par elle) ; une compagnie reelle sans mot de passe du logiciel le fait choisir a sa premiere
//! ouverture (`Phase::MotDePasse`, premiere), et `Coffre::poser_ouverture` rescelle alors ce coffre -- ce qui y a ete pose
//! en demo (un mot de passe d'organisme) est garde, scelle comme celui de toute compagnie reelle. Rien n'est a reposer.
//! Son tableau garde se refait seul : son empreinte porte le chemin de la compagnie (`etat_garde::empreinte_de`).
//!
//! LES PAIES FAITES EN DEMO n'ont ete ni declarees ni envoyees : en demo, tout envoi est refuse avant d'ecrire au journal
//! des depots (`demo::branchement`). La page d'un mois les montre donc a faire (une DPAE « rien n'est parti », meme
//! pour une embauche passee : `routes::etapes`, `etats.dpae.fait` nul) ; la mention de demo le dit en plus, sur chaque mois
//! saisi en demo (`mention`, lue par la route `etat`). ELLES COMPTENT au nombre de paies annuel (`nombre_de_paies`) si
//! elles sont validees : ce sont des paies que le logiciel a faites, la regle du compte (une paie validee) ne regarde pas
//! si elle est partie ; une paie non validee ne compte pas, en demo comme ailleurs.

use std::path::{Path, PathBuf};

use compagnie::installation::{self, Compagnie};
use droit::avis::Avis;
use droit::dit;
use crate::mois::AvisVu;
use crate::coffre::Poste;
use socle::echec::{refus, refus_avec, Lieu, R};
use socle::mois::Mois;
use socle::texte::Phrase;

/// La mention de demo d'une compagnie gardee.
pub(crate) const FICHIER_DEMO: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/demo.json");
/// Le debut du nom d'un dossier en cours d'effacement.
pub(crate) const PREFIXE_RESTE: &str = ".supprimee-";

/// Ce que la boite d'une compagnie reelle rappelle avant de la supprimer.
fn conservation() -> R<AvisVu> {
    let calculs = droit::grammaire::calculs()?;
    let regle = &calculs.mesures.conservation_des_bulletins;
    let avis = Avis::info(dit!("L'employeur doit garder un double des bulletins de paie pendant {} ans.", socle::date::Anciennete::from(regle.pendant).ans_revolus_dits()), &regle.source);
    Ok(AvisVu::de(&avis))
}

/// Ce qu'est une compagnie pour sa suppression.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genre {
    /// Une fictive ajoutee : une confirmation simple.
    Ajoutee,
    /// Une compagnie reelle : le mot de passe du logiciel.
    Reelle,
}

/// La compagnie `racine` est-elle une compagnie de l'installation `inst` qui se supprime -- `prive/`, `compagnies/<nom>`,
/// `fictives/<nom>` (`IdDeCompagnie::dans`), avec sa fiche Employeur, et rien d'autre : ni le logiciel lui-meme (le
/// supprimer effacerait le programme), ni la copie de developpement (regle 11 : la ligne de commande seulement), ni un
/// dossier cache ?
fn de_l_installation(inst: &Path, racine: &Path) -> R<bool> {
    if installation::est_cache(racine) || !droit::contexte::ENTREPRISE.dans(racine).is_file() {
        return Ok(false);
    }
    Ok(match installation::IdDeCompagnie::dans(inst, racine)? {
        Some(installation::IdDeCompagnie::Reelle) => !installation::est_le_logiciel(racine)?,
        Some(installation::IdDeCompagnie::Cie(_) | installation::IdDeCompagnie::Fictive(_)) => true,
        None => false,
    })
}

/// Ce qu'est `racine` pour sa suppression : son genre, ou le refus qui dit pourquoi elle ne se supprime pas. Un disque
/// qui ne laisse pas le savoir est une autre erreur : elle remonte seule.
pub fn sorte(inst: &Path, racine: &Path) -> R<R<Genre>> {
    if !de_l_installation(inst, racine)? {
        return Ok(Err(refus_avec(
            socle::mots!("Ce dossier n'est pas une compagnie de ce logiciel : rien n'a été supprimé."),
            Lieu { chemin: Some(racine.to_string_lossy().into_owned()), ..Default::default() },
        )));
    }
    if installation::est_ajoutee(racine)? {
        return Ok(Ok(Genre::Ajoutee));
    }
    if installation::est_fictive(racine)? {
        return Ok(Err(socle::refus!("Une compagnie fictive livrée ne se supprime pas : elle se remet à zéro, depuis sa tuile de l'accueil.")));
    }
    if installation::est_copie(racine) {
        return Ok(Err(socle::refus!("Une copie de test ne se supprime pas depuis le logiciel.")));
    }
    Ok(Ok(Genre::Reelle))
}

/// Ce qu'est `racine` pour sa suppression, ou pourquoi elle ne se supprime pas (`sorte`).
pub fn genre(inst: &Path, racine: &Path) -> R<Genre> {
    sorte(inst, racine)?
}

/// LA QUESTION de la suppression, telle que la page la pose (route `compagnie-supprimer`, sans `confirme`) : le nom, le genre, et pour
/// une compagnie reelle le rappel de la conservation et la sauvegarde a proposer (un Drive lie : la date du dernier
/// passage). Une compagnie qui ne se supprime pas rend, sans genre, la phrase qui dit pourquoi.
pub fn question(racine: &Path) -> R<Suppression> {
    let inst = installation::IdDeCompagnie::installation_de(racine);
    let nom = installation::nom_de(racine)?;
    let g = match sorte(&inst, racine)? {
        Ok(g) => g,
        Err(e) => return Ok(Suppression { phrase: socle::phrase!("{}", e.phrase), ..Suppression::de(nom) }),
    };
    let sauvegarde = match g {
        Genre::Reelle => {
            let liee = socle::fichiers::JETON_GOOGLE.dans(racine).is_file();
            let derniere = compagnie::sauvegarde::derniere(racine).map_err(|e| e.echec)?.map(|d| d.quand);
            let phrase = match &derniere {
                Some(q) => format!("Dernière sauvegarde dans le Drive : {}.", q.dit()),
                None => "Aucune sauvegarde n'est encore partie dans le Drive.".to_string(),
            };
            Some(SauvegardeAProposer { liee, derniere, phrase })
        }
        Genre::Ajoutee => None,
    };
    Ok(Suppression {
        phrase: socle::phrase!("Supprimer {} ?", nom),
        titre_dit: Some(format!("Supprimer {} ?", nom)),
        genre: Some(if g == Genre::Ajoutee { "ajoutee" } else { "reelle" }),
        demande: if g == Genre::Reelle { Some(crate::coffre::demande(racine, &geste_supprimer(&nom))?) } else { None },
        conservation: (g == Genre::Reelle).then(conservation).transpose()?,
        sauvegarde,
        avertissement: Some(format!("Tout le dossier de {} sera effacé de ce poste : fiches, paies, documents, journaux. Cela ne se défait pas.", nom)),
        ..Suppression::de(nom)
    })
}

crate::declaration::charge! {
    motdepasse = crate::declaration::dit("Mot de passe du logiciel", "une compagnie réelle : le mot de passe du logiciel, tapé dans la page ; par moteur route, le moteur le demande lui-même à un humain");
    /// La charge de `compagnie-supprimer` : effacer (`confirme`), ou seulement dire ce qui sera efface.
    #[derive(Debug, Clone, serde::Serialize)]
    pub struct ChargeSupprimer {
        pub confirme: Option<bool> = crate::declaration::dit("Effacer", "vrai : effacer ; sans lui, la route dit seulement ce qui sera effacé et ce qu'elle demande"),
    }
}

/// La sauvegarde a proposer avant de supprimer une compagnie reelle : un Drive lie, la date du dernier passage, la phrase.
#[derive(Debug, serde::Serialize)]
pub(crate) struct SauvegardeAProposer {
    liee: bool,
    #[serde(with = "socle::paris::ecrit::saisie::option")]
    derniere: Option<socle::paris::Moment>,
    phrase: String,
}

/// CE QUE REND `compagnie-supprimer` : sans `confirme`, la question (le nom, le genre, ce qui sera efface, la
/// conservation et la sauvegarde d'une compagnie reelle) -- sans genre, la phrase qui dit pourquoi elle ne se supprime
/// pas ; avec, la compagnie supprimee.
#[derive(Debug, serde::Serialize)]
pub struct Suppression {
    phrase: Phrase,
    nom: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    titre_dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    genre: Option<&'static str>,
    /// Une compagnie reelle : la demande du mot de passe du logiciel avant de la supprimer.
    #[serde(skip_serializing_if = "Option::is_none")]
    demande: Option<compagnie::demande::DemandeDuMotDePasse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    conservation: Option<AvisVu>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sauvegarde: Option<SauvegardeAProposer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    avertissement: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    supprimee: Option<String>,
    /// Supprimee : la fenetre revient a l'accueil (`rouvrir`).
    #[serde(skip_serializing_if = "Option::is_none")]
    page_ensuite: Option<crate::ecran::ApresLeGeste>,
}

impl Suppression {
    fn de(nom: String) -> Suppression {
        Suppression { phrase: Phrase::fixe(""), nom, titre_dit: None, genre: None, demande: None, conservation: None, sauvegarde: None, avertissement: None, supprimee: None, page_ensuite: None }
    }
}

impl crate::enveloppe::Dite for Suppression {
    fn phrase(&self) -> Option<&socle::texte::Phrase> {
        Some(&self.phrase)
    }
}

/// LA ROUTE `compagnie-supprimer` : avertir, puis effacer. Sans `confirme` : la question (`question`) et l'avertissement,
/// qui dit ce qui sera efface ; rien ne bouge. Avec `confirme` : la suppression (`supprimer`), la preuve d'une compagnie
/// reelle comprise (`motdepasse`, que la page a fait taper ; sinon le moteur le demande lui-meme a un humain). `avant` :
/// ce que la fenetre lache de la compagnie avant qu'elle parte (rien, par `moteur route`).
pub fn route(racine: &Path, charge: ChargeSupprimer, motdepasse: Option<&socle::secret::Secret>, avant: &dyn Fn(&Path) -> R<()>) -> R<Suppression> {
    if charge.confirme != Some(true) {
        return question(racine);
    }
    let inst = installation::IdDeCompagnie::installation_de(racine);
    let nom = supprimer(&inst, racine, motdepasse, &Poste::de_ce_poste(), avant)?;
    Ok(Suppression { phrase: socle::phrase!("{} est supprimée de ce poste.", nom), supprimee: Some(nom.clone()), page_ensuite: Some(crate::ecran::ApresLeGeste::Rouvrir), ..Suppression::de(nom) })
}

/// La preuve d'une suppression reelle : le mot de passe du logiciel, verifie sur le coffre de la compagnie. Vide : le
/// moteur le demande lui-meme (`demande::mot_de_passe_de_l_acte`). Un coffre sans mot de passe du logiciel ne prouve rien.
fn prouver(racine: &Path, nom: &str, motdepasse: Option<&socle::secret::Secret>, poste: &Poste) -> R<()> {
    let coffre = poste.coffre(racine);
    if !coffre.ouverture_exigee()? {
        return Err(socle::refus!("Aucun mot de passe du logiciel n'est posé pour cette compagnie : rien ne prouve qui la supprime. Rien n'a été supprimé."));
    }
    let demande = crate::coffre::demande(racine, &geste_supprimer(nom))?;
    let tape = match motdepasse.filter(|m| !m.devoiler().is_empty()) {
        Some(m) => m.clone(),
        None => compagnie::demande::mot_de_passe_de_l_acte(racine, &demande).map_err(|m| m.reformuler(|p| format!("{} Rien n'a été supprimé.", p)))?,
    };
    if !coffre.verifier_ouverture(&tape)? {
        return Err(refus(demande.refus(&socle::mots!("Rien n'a été supprimé."))));
    }
    Ok(())
}

/// Le geste de la suppression, tel que la demande du mot de passe le dit.
fn geste_supprimer(nom: &str) -> String {
    format!("supprimer définitivement la compagnie {} de ce poste", nom)
}

/// SUPPRIMER `racine`, compagnie de l'installation `inst` : la preuve d'abord (une compagnie reelle), puis `avant` (la
/// fenetre lache ce qu'elle tient de la compagnie), puis l'effacement (`effacer`). Rend le nom de la compagnie. Un refus
/// n'efface rien et n'appelle pas `avant`.
pub fn supprimer(inst: &Path, racine: &Path, motdepasse: Option<&socle::secret::Secret>, poste: &Poste, avant: &dyn Fn(&Path) -> R<()>) -> R<String> {
    let g = genre(inst, racine)?;
    let nom = installation::nom_de(racine)?;
    if g == Genre::Reelle {
        prouver(racine, &nom, motdepasse, poste)?;
    }
    avant(racine)?;
    // L'ouverture gardee de son coffre part avec elle ; qu'il y en ait eu une ou non ne change rien.
    poste.coffre(racine).oublier_ouverture_gardee()?;
    effacer(racine, "La compagnie ne se supprime pas : fermez ce qui l'utilise, puis recommencez. Rien n'a été supprimé.")?;
    Ok(nom)
}

/// Ce que l'effacement d'un dossier a fait (`effacer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Efface {
    /// Le dossier est parti.
    Tout,
    /// Une partie resiste : elle reste cachee (aucune liste ne la voit), et part au lancement suivant.
    ResteCache,
}

/// LE DOSSIER `racine` renomme d'abord en dossier cache a cote (que `installation::est_cache` ecarte de toute liste : un
/// effacement coupe ne laisse jamais une moitie de compagnie qui deviendrait une tuile), puis efface ; ce qui resiste
/// reste cache, et s'efface au lancement suivant (`effacer_les_restes`). Echoue seulement si le renommage echoue (le refus
/// dit `si_rien`) : alors rien n'a bouge. Le seul effacement d'un dossier de compagnie : la suppression d'une compagnie,
/// l'abandon d'une reprise du Drive et la sortie d'une reprise neuve refusee (`accueil::drive`) le prennent.
pub(crate) fn effacer(racine: &Path, si_rien: &str) -> R<Efface> {
    let parent = racine.parent().ok_or_else(|| socle::refus!("Un dossier sans parent ne se supprime pas."))?;
    let nom = racine.file_name().ok_or_else(|| socle::refus!("Un dossier sans nom ne se supprime pas."))?.to_string_lossy().into_owned();
    let instant = socle::temps::maintenant_ms();
    let cache = parent.join(format!("{}{}-{}", PREFIXE_RESTE, nom, instant));
    std::fs::rename(racine, &cache).map_err(|e| refus_avec(si_rien, Lieu { chemin: Some(racine.to_string_lossy().into_owned()), detail: Some(e.to_string()), ..Default::default() }))?;
    // Ce qui resiste reste cache, et part au lancement suivant (`effacer_les_restes`).
    match std::fs::remove_dir_all(&cache) {
        Ok(()) => Ok(Efface::Tout),
        Err(e) => {
            eprintln!("{}", socle::echec::du_disque(&cache, &e).en_lignes());
            Ok(Efface::ResteCache)
        }
    }
}

/// Les restes d'une suppression, au lancement : ceux qui sont partis, et la phrase de chacun qui resiste encore (il reste
/// cache, et s'efface au lancement suivant).
pub struct Restes {
    pub partis: Vec<PathBuf>,
    pub resistent: Vec<String>,
}

/// AU LANCEMENT : les restes d'une suppression qui ne s'etaient pas effaces, et un echange de « Prendre la main » coupe
/// (`compagnie::recuperation::reparer_un_echange_coupe` : ce qu'il remet se note au journal de l'installation, ce qui
/// resiste avec les restes). Un dossier de l'installation qui ne se lit pas se dit.
pub fn effacer_les_restes(inst: &Path) -> R<Restes> {
    let mut r = Restes { partis: Vec::new(), resistent: Vec::new() };
    for d in installation::porteurs(inst) {
        if !disque::fichiers::present(&d)? {
            continue;
        }
        let (remis, resistent) = compagnie::recuperation::reparer_un_echange_coupe(&d)?;
        for phrase in &remis {
            compagnie::maj::noter(inst, phrase);
        }
        r.resistent.extend(resistent);
        for e in std::fs::read_dir(&d).map_err(|e| socle::echec::du_disque(&d, &e))? {
            let e = e.map_err(|e| socle::echec::du_disque(&d, &e))?;
            if !e.file_name().to_string_lossy().starts_with(PREFIXE_RESTE) {
                continue;
            }
            match disque::fichiers::effacer(&e.path()) {
                Ok(()) => r.partis.push(e.path()),
                Err(resiste) => r.resistent.push(resiste.phrase),
            }
        }
    }
    Ok(r)
}

// ------------------------------------------------------------------ les compagnies creees en demo

/// LES FICTIVES AJOUTEES A GARDER OU NON : sur un poste, celles qui sont la ; dans la demo en ligne ou a la fabrique des
/// fictives (`compagnie::demo::lieu_de`), aucune : une fictive ajoutee y reste fictive.
pub fn a_garder(inst: &Path) -> R<Vec<Compagnie>> {
    if compagnie::demo::lieu_de(inst)? != compagnie::demo::LieuDuLogiciel::Poste {
        return Ok(Vec::new());
    }
    let mut ajoutees = Vec::new();
    for c in installation::liste_de(inst)? {
        if !c.reelle && installation::est_ajoutee(&c.racine)? {
            ajoutees.push(c);
        }
    }
    Ok(ajoutees)
}

/// GARDER la fictive ajoutee `racine` : elle devient une compagnie reelle, sous `compagnies/` (un nom de dossier tire du
/// sien, jamais celui d'une compagnie deja la), sans marqueur de fictive, avec sa mention de demo. Rend la compagnie.
fn garder(inst: &Path, racine: &Path) -> R<Compagnie> {
    let nom = installation::nom_de(racine)?;
    let creee_le = installation::marqueur(racine)?
        .and_then(|m| m.quand)
        .ok_or_else(|| socle::refus!("Le marqueur de la compagnie créée en démo ne dit pas quand elle a été créée : rien n'a changé."))?;
    let (id, cible) = installation::IdDeCompagnie::libre(inst, installation::IdDeCompagnie::Cie, &socle::fichiers::NomDeFichier::lire(&installation::nom_de_dossier(&nom))?)?;
    let parent = installation::dessus(&cible);
    std::fs::create_dir_all(&parent).map_err(|e| socle::echec::du_disque(&parent, &e))?;
    let mention = FichierDemo {
        creee_le,
        gardee_le: socle::temps::secondes().a_la_seconde(),
        mois: engagement::stock::Stock::du_dossier(racine, &mur::catalogues(racine))?.mois_saisis(socle::mois::Mois::du_jour(&droit::contexte::aujourdhui()?))?,
        quoi: QUOI_DEMO.to_string(),
    };
    disque::ecriture::ecrire_json(&FICHIER_DEMO.dans(racine), &mention, 2)?;
    if let Err(e) = std::fs::rename(racine, &cible) {
        return Err(disque::fichiers::effacer_apres(socle::refus!("{} ne se garde pas ({}) : rien n'a changé.", nom, e), &FICHIER_DEMO.dans(racine)));
    }
    // Sans marqueur : une compagnie reelle. S'il ne s'efface pas, elle resterait une fictive ajoutee hors de `fictives/` :
    // le dire, plutot que la laisser envoyer sans le savoir... ou ne jamais envoyer.
    let a_part = || Lieu { chemin: Some(cible.to_string_lossy().into_owned()), ..Default::default() };
    std::fs::remove_file(cible.join(installation::MARQUEUR))
        .map_err(|e| refus_avec(socle::mots!("Le marqueur de la fictive ne s'efface pas."), Lieu { detail: Some(e.to_string()), ..a_part() }))?;
    for c in installation::liste_de(inst)? {
        if c.id == id {
            return Ok(c);
        }
    }
    Err(refus_avec(socle::mots!("{} a été gardée, mais l'accueil ne la trouve pas.", nom), a_part()))
}

/// LA REPONSE A LA QUESTION DU DEBLOCAGE : `garder`, des identifiants de tuile (`fictive:<dossier>`) parmi `a_garder`.
/// Chacune de `a_garder` est gardee si elle y est, supprimee sinon. `lacher` : ce que la fenetre tient de chacune (sa file sur le fil des calculs), avant qu'elle
/// bouge. Rend ce qui est garde, supprime, et chaque echec : un echec sur l'une n'arrete pas les autres.
pub fn repondre(inst: &Path, garder_ids: &[installation::IdDeCompagnie], poste: &Poste, lacher: &dyn Fn(&Path) -> R<()>) -> R<Reponse> {
    if compagnie::demo::lieu_de(inst)? != compagnie::demo::LieuDuLogiciel::Poste {
        return Err(socle::refus!("Une compagnie ajoutée ici reste une compagnie fictive."));
    }
    let proposees = a_garder(inst)?;
    let inconnue = garder_ids.iter().find(|id| !proposees.iter().any(|c| &c.id == *id));
    if let Some(id) = inconnue {
        return Err(socle::refus!("{} n'est pas une compagnie créée en démo : rien n'a changé.", id));
    }
    let (mut gardees, mut supprimees, mut erreurs) = (Vec::new(), Vec::new(), Vec::new());
    for c in proposees {
        if garder_ids.contains(&c.id) {
            match lacher(&c.racine).and_then(|()| garder(inst, &c.racine)) {
                Ok(r) => gardees.push(Gardee { id: r.id, nom: r.nom }),
                Err(m) => erreurs.push(m.phrase),
            }
        } else {
            match supprimer(inst, &c.racine, None, poste, lacher) {
                Ok(nom) => supprimees.push(nom),
                Err(m) => erreurs.push(m.phrase),
            }
        }
    }
    Ok(Reponse { gardees, supprimees, erreurs })
}

/// Une compagnie gardee : son identifiant de tuile, son nom.
#[derive(Debug, serde::Serialize)]
pub struct Gardee {
    pub id: installation::IdDeCompagnie,
    pub nom: String,
}

/// LA REPONSE AU DEBLOCAGE (`repondre`) : les compagnies gardees, les noms des supprimees, et chaque echec en phrase.
#[derive(Debug, serde::Serialize)]
pub struct Reponse {
    pub gardees: Vec<Gardee>,
    pub supprimees: Vec<String>,
    pub erreurs: Vec<String>,
}

// --------------------------------------------------------- la mention de demo

/// `config/demo.json` : quand la compagnie a ete creee en demo et gardee, et les mois saisis en demo qu'elle n'a pas
/// retravailles depuis. `garder` l'ecrit, `sortir_de_la_demo` le reecrit, `lire_la_demo` seule le lit.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct FichierDemo {
    #[serde(with = "socle::paris::ecrit::seconde")]
    creee_le: socle::paris::Moment,
    #[serde(with = "socle::paris::ecrit::seconde")]
    gardee_le: socle::paris::Moment,
    mois: Vec<Mois>,
    quoi: String,
}

const QUOI_DEMO: &str = "Cette compagnie a été créée dans la version démo de PuppetPaie, puis gardée comme compagnie réelle : rien de ce qui y a été fait avant n'est parti (ni DPAE, ni contrat à la signature, ni DSN, ni document).";

/// `config/demo.json`, lu par sa forme ; `None` pour une compagnie qui n'a pas ete creee en demo.
fn lire_la_demo(racine: &Path) -> R<Option<FichierDemo>> {
    let p = FICHIER_DEMO.dans(racine);
    if !p.is_file() {
        return Ok(None);
    }
    disque::forme::lire_fichier(&p, "La mention de démo de la compagnie (config/demo.json) ne se lit pas.").map(Some)
}

/// LA MENTION DE DEMO d'une compagnie gardee, telle que la page la montre : quand elle a ete creee et gardee, les mois
/// saisis en demo, et la phrase.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct MentionDemo {
    #[serde(with = "socle::paris::ecrit::seconde")]
    creee_le: socle::paris::Moment,
    #[serde(with = "socle::paris::ecrit::seconde")]
    gardee_le: socle::paris::Moment,
    mois: Vec<Mois>,
    phrase: String,
}

impl MentionDemo {
    /// Sa phrase, quand `mois` a ete saisi en demo ; aucune sinon.
    pub(crate) fn du_mois(&self, mois: Mois) -> Option<&str> {
        self.mois.contains(&mois).then_some(self.phrase.as_str())
    }
}

/// La mention de demo de la compagnie ; `None` : une compagnie qui n'a pas ete creee en demo.
pub(crate) fn mention(racine: &Path) -> R<Option<MentionDemo>> {
    let Some(d) = lire_la_demo(racine)? else { return Ok(None) };
    Ok(Some(MentionDemo {
        phrase: format!(
            "Compagnie créée en démo le {}, gardée le {}. Les paies faites en démo n'ont été ni déclarées ni envoyées par PuppetPaie : aucune DPAE, aucun contrat envoyé à la signature, aucune DSN déposée, aucun document envoyé.",
            d.creee_le.jour_de_paris().jj_mm_aaaa(),
            d.gardee_le.jour_de_paris().jj_mm_aaaa()
        ),
        creee_le: d.creee_le,
        gardee_le: d.gardee_le,
        mois: d.mois,
    }))
}

/// UN MOIS DE DEMO RETRAVAILLE apres que la compagnie a ete gardee (sa saisie enregistree, une paie validee ou modifiee :
/// `engagement::stock::poser_la_saisie`, `ecrire_la_carte`) est un mois qu'on entend
/// declarer : il sort de la mention (`config/demo.json`, `mois`), et la page ne le dit plus « fait en demo ». Rien a faire
/// pour une compagnie sans mention, ni pour un mois qui n'y est pas.
pub(crate) fn sortir_de_la_demo(racine: &Path, mois: Mois) -> R<()> {
    let Some(mut d) = lire_la_demo(racine)? else { return Ok(()) };
    let avant = d.mois.len();
    d.mois.retain(|&m| m != mois);
    if d.mois.len() == avant {
        return Ok(());
    }
    disque::ecriture::ecrire_json(&FICHIER_DEMO.dans(racine), &d, 2)
}

/// CE QUE DIT LE GESTE « Supprimer la compagnie » de l'en-tete de la fiche de l'employeur, tire de la question
/// (`question`) : ce que sa boite dit (ce qui sera efface ; une compagnie reelle, la conservation des bulletins
/// et sa derniere sauvegarde quand un Drive est lie), et le mot de passe qu'elle demande. Une compagnie qui ne se
/// supprime pas (une fictive livree) : rien.
pub(crate) struct CeQuOnSupprime {
    pub(crate) dit: Vec<String>,
    /// Ce que la loi demande avant (`conservation`).
    pub(crate) avis: Vec<AvisVu>,
    pub(crate) demande: Option<compagnie::demande::DemandeDuMotDePasse>,
}

/// `CeQuOnSupprime` de la compagnie `racine`.
pub(crate) fn ce_qu_on_supprime(racine: &Path) -> R<Option<CeQuOnSupprime>> {
    let q = question(racine)?;
    if q.genre.is_none() {
        return Ok(None);
    }
    let mut dit: Vec<String> = q.avertissement.into_iter().collect();
    dit.extend(q.sauvegarde.filter(|s| s.liee).map(|s| s.phrase));
    Ok(Some(CeQuOnSupprime { dit, avis: q.conservation.into_iter().collect(), demande: q.demande }))
}
