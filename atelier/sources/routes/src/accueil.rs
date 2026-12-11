//! L'ACCUEIL DES COMPAGNIES : les routes de l'installation (le dossier qui porte `logiciel/`, `prive/`, `compagnies/`,
//! `fictives/` : `compagnie/installation.rs`), et non d'une compagnie. Les lister, en ajouter une, choisir sa couleur, remettre
//! une fictive livree a zero, garder au deblocage les compagnies creees en demo, completer un dossier portable des systemes
//! qui lui manquent (`maj::completer_le_portable`) ; dire ou est le logiciel et le deplacer (`deplacement`) ; et ce que
//! l'administrateur fait sur toutes ses compagnies a la fois (son tableau, son depot groupe).
//!
//! L'INSTALLATION D'UNE ROUTE : celle de la compagnie nommee (`--racine`, `administrateur::installation_de`), sinon celle
//! du programme (`compagnies::base`, a cote de `logiciel/`) : `moteur route` sans `--racine` sert l'installation ou il est
//! pose. La fenetre sert ces routes a l'accueil, avant toute compagnie ouverte (`interface::api::route_de_l_installation`).
//!
//! Ouvrir une compagnie dans la fenetre (sa tuile, son mot de passe) n'est pas une route : la route rend son `chemin`, la
//! fenetre l'ouvre ; en ligne de commande, on la nomme par `--racine`. Le bridage (la demo) est un reglage de
//! l'installation : sa route est `basculer`, que le geste secret de l'accueil appelle.
//!
//! CE QUE L'ACCUEIL FAIT DES COMPAGNIES : en ajouter une (le « + », `ajouter_venant`), en supprimer une, garder au
//! deblocage celles qu'on a ajoutees en demo (`suppression`). Ce qu'est une compagnie sur le poste (sa racine, son
//! marqueur, sa tuile) : `compagnie::installation`. Le dossier portable complete (`compagnie::maj::PortableComplete`, la
//! route `portable-completer`) se dit ici (`Dite`).

pub mod conventions_prises;
pub mod deplacement;
pub mod drive;
pub mod droits_des_pieces;
pub mod relecture_des_contrats;
pub mod suppression;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use compagnie::installation as compagnies;
use compagnie::installation::{entree, nom_de_dossier, Compagnie, CouleurDeCompagnie, Creation, IdDeCompagnie, Marqueur, Venue, FICHIER_CREATION, MARQUEUR, MARQUE_FICTIVE, PREFIXE_AJOUTEE};
use socle::fichiers::NomDeFichier;
use crate::gestes::administrateur;
use crate::catalogue::{Acte, Ecran, Fiche, Place, Refus, FORME, ILLISIBLE, MANQUE, OPERATION};
use crate::catalogue::Route;
use crate::declaration::{charge, dit, Legende};
use crate::enveloppe::{en_json, Charge, Dite, Options, Phrase, Rendu};
use socle::echec::{erreur, Classe, Echec, R};

/// Ou ces routes se voient a l'ecran (une place par module).
const ECRAN: Ecran = Ecran::Dessine(Place::Accueil);

const COMPAGNIE: Legende = dit("Compagnie", "l'identifiant de la compagnie, tel que `compagnies` le rend");

/// Les refus d'une fictive qui se telecharge (`compagnie::maj::fictive_au_clic`).
const RESEAU: Refus = Refus { classe: Classe::Reseau, corriger: "la connexion, puis de nouveau ; rien n'est posé" };
const ABSENTES: Refus = Refus { classe: Classe::FichierAbsent, corriger: "plus tard, ou le signaler ; rien n'est posé" };
const DEFAUT: Refus = Refus { classe: Classe::DefautDuLogiciel, corriger: "de nouveau, puis le signaler ; rien n'est posé" };
const ARCHIVE: Refus = Refus { classe: Classe::ArchiveIllisible, corriger: "de nouveau, puis le signaler : l'archive reçue n'est pas celle de l'éditeur ; rien n'est posé" };
const ARCHIVE_NON_LUE: Refus = Refus { classe: Classe::ArchiveNonLue, corriger: "de nouveau, puis le signaler : l'archive reçue est coupée ; rien n'est posé" };
/// Le disque refuse un fichier ou un dossier de l'installation.
const DISQUE: Refus = Refus { classe: Classe::Disque, corriger: "le fichier ou le dossier que la phrase nomme (droits, place)" };
const ABSENT: Refus = Refus { classe: Classe::FichierAbsent, corriger: "le fichier ou le dossier que la phrase nomme" };
/// Les refus d'une fictive qui se telecharge ou se remet a zero.
const DE_LA_FICTIVE: &[Refus] = &[MANQUE, FORME, OPERATION, ILLISIBLE, RESEAU, ABSENTES, ARCHIVE, ARCHIVE_NON_LUE, DISQUE, DEFAUT];

/// Les routes de l'installation, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Compagnies,
        geste: "Dire les compagnies de cette installation, et où est chacune.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "compagnies (id, nom, lieu, chemin — le --racine de ses routes —, reelle, remise_a_zero, a_telecharger — une fictive livrée pas encore là : fictives-telecharger la pose —, couleur), bride, a_garder (au déblocage), phrase, phrases (une par compagnie), auteur (phrase, nom, adresse)",
        refus: &[FORME, OPERATION, ILLISIBLE, DISQUE, ABSENT],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 80,
        ecran: Ecran::Piece(Place::Accueil),
    },
    Fiche {
        route: Route::CompagnieAjouter,
        geste: "Ajouter une compagnie : neuve, ou venant d'un logiciel précédent.",
        charge: &ChargeAjouter::CHARGE,
        exemple: r#"{"nom":"Les Tréteaux d'essai","venue":"neuve"}"#,
        rend: "id, nom, chemin (le --racine de ses routes), phrase ; logiciel bridé : une compagnie fictive ajoutée",
        refus: &[MANQUE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 120,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::CompagnieCouleur,
        geste: "Choisir la couleur d'une compagnie.",
        charge: &ChargeCouleur::CHARGE,
        exemple: r##"{"compagnie":"cie:la-compagnie","couleur":"#2E5A7D"}"##,
        rend: "couleur, phrase",
        refus: &[MANQUE, Refus { classe: Classe::Refuse, corriger: "une couleur #RRGGBB, une compagnie réelle ; rien n'est écrit" }],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 80,
        ecran: Ecran::DessineAvance(Place::Accueil),
    },
    Fiche {
        route: Route::CompagnieRemettreAZero,
        geste: "Remettre une fictive livrée à zéro : elle se télécharge de nouveau.",
        charge: &ChargeFictive::CHARGE,
        exemple: r#"{"compagnie":"fictive:fictive-essai"}"#,
        rend: "phrase, fini (faux : elle se télécharge, relire la route dans relire_ms ; moteur route attend la fin), recus, attendus, progression",
        refus: DE_LA_FICTIVE,
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 140,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::FictivesTelecharger,
        geste: "Télécharger une fictive livrée qui manque, et la poser.",
        charge: &ChargeFictive::CHARGE,
        exemple: r#"{"compagnie":"fictive:fictive-essai"}"#,
        rend: "phrase, fini (faux : elle se télécharge, relire la route dans relire_ms ; moteur route attend la fin), recus, attendus, progression",
        refus: DE_LA_FICTIVE,
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 140,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::CompagniesGarder,
        geste: "Au déblocage : garder les compagnies créées en démo, ou les supprimer.",
        charge: &ChargeGarder::CHARGE,
        exemple: r#"{"garder":["fictive:ajoutee-demo"],"ne_pas_garder":[]}"#,
        rend: "gardees, supprimees, erreurs, phrase",
        refus: &[Refus { classe: Classe::Refuse, corriger: "une compagnie créée en démo, d'un logiciel débloqué ; rien n'a changé" }],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 200,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::AdministrateurTableau,
        geste: "Dire les déclarations à faire de chaque compagnie de l'administrateur.",
        charge: &ChargeTableau::CHARGE,
        exemple: r#"{}"#,
        rend: "compagnies (chacune ses déclarations triées par urgence, et où en est leur fichier), groupe (ce que le dépôt groupé propose)",
        refus: &[OPERATION],
        // Le tableau d'une compagnie qui attend une valeur a saisir de nouveau ne se calcule pas (`etat_garde::tableau`).
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::DessineAvance(Place::Accueil),
    },
    Fiche {
        route: Route::AdministrateurDeposer,
        geste: "Déposer d'un geste ce qui est prêt dans chaque compagnie de l'administrateur.",
        charge: &ChargeDeposer::CHARGE,
        exemple: r#"{"mode":"test"}"#,
        rend: "partis, refuses, resultats (par dépôt : la compagnie, ce qui est parti ou le refus, et suivre pour un dépôt réel), tableau ; rien de prêt : phrase",
        refus: &[Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe, tapé par un humain ; rien n'est déposé" }, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Engage,
        phrase: 0,
        ecran: Ecran::DessineAvance(Place::Accueil),
    },
    Fiche {
        route: Route::AdministrateurSuivre,
        geste: "Après un dépôt groupé réel, relever les retours de chaque déclaration partie.",
        charge: &ChargeSuivre::CHARGE,
        exemple: r#"{"suivis":[]}"#,
        rend: "fini (toutes tranchées), suivies (par déclaration : la compagnie, passée ou refusée, la phrase et sa couleur), phrase",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::DessineAvance(Place::Accueil),
    },
    Fiche {
        route: Route::PortableCompleter,
        geste: "Ajouter au dossier les systèmes qui lui manquent (Windows, Linux, macOS).",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ajoutes, absents (les systèmes que la version n'a pas), version, portable, phrase",
        refus: &[Refus { classe: Classe::Refuse, corriger: "le réseau, la mise à jour en attente, ou ce que la phrase dit ; rien n'est posé" }],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 140,
        // Un geste de « Où est le logiciel », a cote de « Rendre portable » (`deplacement`, `logiciel-ou`).
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::PortableRetirer,
        geste: "Retirer du dossier les systèmes autres que celui de cet ordinateur.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "retires, reste (le système de cet ordinateur), phrase",
        refus: &[Refus { classe: Classe::Refuse, corriger: "ce dossier n'est pas une installation, le programme de cet ordinateur n'y est pas, ou une mise à jour attend : redémarrer, puis recommencer ; rien n'est retiré" }, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 140,
        // Un geste de « Où est le logiciel », a la place de « Ajouter les systemes qui manquent » quand aucun ne manque.
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::Basculer,
        geste: "Brider le logiciel (la démo) ou le débloquer, sur ce poste.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "bride (vrai : la démo), phrase ; un paquet soudé ne change pas",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 80,
        ecran: ECRAN,
    },
];

/// LES ROUTES DE L'INSTALLATION, chaque module de l'accueil sa liste (sa place) : celles-ci, et reprendre une compagnie de
/// son Drive (`drive::ROUTES`), dire ou est le logiciel et le deplacer (`deplacement::ROUTES`), les droits d'un
/// intermittent depuis ses pieces (`droits_des_pieces::ROUTES`), les conventions prises en charge
/// (`conventions_prises::ROUTES`), relire des contrats (`relecture_des_contrats::ROUTES`). Elles se servent sans
/// compagnie (`route`).
pub const DE_L_INSTALLATION: [&[Fiche]; 6] =
    [ROUTES, drive::ROUTES, deplacement::ROUTES, droits_des_pieces::ROUTES, conventions_prises::ROUTES, relecture_des_contrats::ROUTES];

/// `route` est-elle une route de l'installation (`DE_L_INSTALLATION`) ?
pub fn est_de_l_installation(route: Route) -> bool {
    DE_L_INSTALLATION.iter().any(|l| crate::catalogue::dans(l, route).is_some())
}

/// L'installation de la route : celle de la compagnie nommee (`--racine`), sinon celle du programme.
pub fn installation(o: &Options) -> PathBuf {
    match &o.racine {
        Some(r) => IdDeCompagnie::installation_de(r),
        None => compagnies::base(),
    }
}

charge! {
    /// La charge de `compagnie-ajouter` : son nom, et d'ou elle vient.
    #[derive(Debug)]
    pub struct ChargeAjouter {
        pub nom: String = dit("Nom de la compagnie", "le nom de la compagnie"),
        pub venue: compagnies::Venue = dit("Venue", "d'où elle vient : venue d'un autre logiciel, elle commence par reprendre son passé"),
    }
}

charge! {
    /// La charge de `compagnie-couleur`.
    #[derive(Debug)]
    struct ChargeCouleur {
        compagnie: IdDeCompagnie = COMPAGNIE,
        couleur: CouleurDeCompagnie = dit("Couleur", "#RRGGBB"),
    }
}

charge! {
    /// La charge qui nomme une fictive livree a telecharger ou a remettre a zero.
    #[derive(Debug)]
    struct ChargeFictive {
        compagnie: IdDeCompagnie = COMPAGNIE,
    }
}

charge! {
    /// La charge de `compagnies-garder` : les compagnies a garder, et celles a supprimer.
    #[derive(Debug)]
    pub struct ChargeGarder {
        garder: Vec<IdDeCompagnie> = dit("À garder", "les identifiants des compagnies à garder (elles deviennent réelles)"),
        ne_pas_garder: Vec<IdDeCompagnie> = dit("À supprimer", "les identifiants des compagnies à supprimer"),
    }
}

charge! {
    /// La charge de `administrateur-tableau` : le tableau garde, ou refait (apres un releve, s'il est demande).
    #[derive(Debug, Default, Serialize)]
    pub struct ChargeTableau {
        #[serde(skip_serializing_if = "Option::is_none")]
        pub garde: Option<bool> = dit("Tableau gardé", "vrai : le tableau gardé, sans calcul"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub relever: Option<bool> = dit("Relever d'abord les comptes rendus", "vrai : relever d'abord les comptes rendus attendus"),
    }
}

charge! {
    motdepasse = dit("Mot de passe de l'administrateur", "le mot de passe de l'administrateur ; sans lui, le moteur le demande à un humain");
    /// La charge de `administrateur-deposer` : en reel, ou en test.
    #[derive(Debug)]
    struct ChargeDeposer {
        mode: socle::mode::Mode = dit("Test ou réel", "le réel ne dépose que les fichiers testés conformes"),
    }
}

charge! {
    /// La charge de `administrateur-suivre` : les declarations a suivre, telles que le depot groupe les a rendues
    /// (`suivre` de chaque resultat parti en reel).
    #[derive(Debug)]
    struct ChargeSuivre {
        suivis: Vec<administrateur::ASuivre> = dit("Déclarations à suivre", "la liste des « suivre » des résultats partis en réel, tels qu'administrateur-deposer les rend"),
    }
}

/// Une compagnie de l'accueil, telle qu'une tuile la montre.
#[derive(Debug, Serialize)]
pub struct Tuile {
    pub id: IdDeCompagnie,
    pub nom: String,
    pub lieu: String,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    chemin: PathBuf,
    pub reelle: bool,
    pub remise_a_zero: bool,
    /// Une fictive livree qui n'est pas encore la : `fictives-telecharger` la pose.
    pub a_telecharger: bool,
    pub couleur: CouleurDeCompagnie,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub logo: Option<PathBuf>,
}

/// Ce que rend `compagnies`, et ce que l'accueil de la fenetre dessine (`interface::page_accueil`).
#[derive(Debug, Serialize)]
pub struct Liste {
    phrase: Phrase,
    pub compagnies: Vec<Tuile>,
    pub bride: bool,
    pub a_garder: Vec<suppression::Gardee>,
    phrases: Vec<Phrase>,
    pub auteur: compagnie::auteur::Auteur,
}

/// Ce que rend `compagnie-ajouter` : la compagnie, et le chemin que la fenetre ouvre.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ajoutee {
    phrase: Phrase,
    id: IdDeCompagnie,
    nom: String,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub chemin: PathBuf,
}

/// Ce que rend `compagnie-couleur`.
#[derive(Debug, Serialize)]
struct Couleur {
    phrase: Phrase,
    couleur: CouleurDeCompagnie,
}


/// Ce que rend `basculer` : l'etat du logiciel sur ce poste, et sa phrase.
#[derive(Debug, Serialize)]
struct Bascule {
    bride: bool,
    phrase: Phrase,
}

/// Ce que rend `compagnies-garder`.
#[derive(Debug, Serialize)]
struct Gardees {
    phrase: Phrase,
    #[serde(flatten)]
    reponse: suppression::Reponse,
}

impl Dite for Liste {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Ajoutee {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Couleur {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}


impl Dite for Bascule {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Gardees {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Une route de l'installation, branchee sur l'enveloppe. Le tableau de l'administrateur, son depot groupe et le dossier
/// portable rendent ce que `gestes::administrateur` et `compagnie::maj` ecrivent.
/// `compagnies-garder` sur l'installation `inst` : chaque compagnie nommee est gardee ou supprimee
/// (`suppression::repondre`) ; `lacher`, ce que la fenetre tient de chacune, une fois decide qu'elle s'en va, et un
/// echec a la lacher se dit pour elle seule. La fenetre la sert avec son `lacher`, `moteur route` sans rien a lacher.
pub fn garder_ou_supprimer(inst: &Path, c: ChargeGarder, lacher: &dyn Fn(&Path) -> R<()>) -> R<Rendu> {
    let poste = administrateur::Poste::de_ce_poste();
    let reponse = suppression::repondre(inst, &c.garder, &c.ne_pas_garder, &poste, lacher).map_err(|e| e.reclasser(Classe::Refuse))?;
    let erreurs: String = reponse.erreurs.iter().map(|e| format!(" {}", e)).collect();
    let phrase = socle::phrase!("{} compagnie(s) gardée(s), {} supprimée(s).{}", reponse.gardees.len(), reponse.supprimees.len(), erreurs);
    en_json(Gardees { phrase, reponse })
}

/// L'INSTALLATION DES ROUTES DE L'ACCUEIL. `--racine` nomme une compagnie (son dossier porte sa fiche Employeur) :
/// l'installation est la sienne. Un autre dossier n'en est pas une, et son parent n'est pas une installation : rien ne
/// s'y ecrit.
fn installation_nommee(o: &Options) -> R<PathBuf> {
    if let Some(r) = &o.racine {
        if !droit::contexte::ENTREPRISE.dans(&r).is_file() {
            let lieu = socle::echec::Lieu {
                chemin: Some(r.to_string_lossy().into_owned()),
                detail: Some("--racine nomme une compagnie (le chemin que rend la route compagnies) ; les routes de l'installation se servent sans --racine.".to_string()),
                ..socle::echec::Lieu::default()
            };
            return Err(Echec {
                a_part: Some(lieu.into()),
                ..erreur(Classe::Refuse, "Ce dossier n'est pas celui d'une compagnie. Les routes de l'installation se servent sans lui. Rien n'est écrit.")
            });
        }
    }
    Ok(installation(o))
}

/// LE SUIVI DU DEPOT GROUPE, `administrateur-suivre` : une route en escalier ; chaque compagnie suivie va chercher ses
/// retours hors de toute marche (`administrateur::suivre`).
pub(crate) fn suivre_le_groupe(o: &Options, charge: &Charge) -> R<Rendu> {
    let inst = installation_nommee(o)?;
    let c: ChargeSuivre = charge.lire()?;
    let suivis: administrateur::SuivisDuGroupe = administrateur::suivre(o, &inst, c.suivis)?;
    en_json(suivis)
}

/// LE DEPOT GROUPE de l'administrateur, `administrateur-deposer` : une route en escalier ; elle prend ses marches
/// elle-meme (`administrateur::deposer`).
pub(crate) fn deposer_le_groupe(o: &Options, charge: &Charge) -> R<Rendu> {
    let inst = installation_nommee(o)?;
    let c: ChargeDeposer = charge.lire()?;
    let depot: administrateur::DepotGroupe = administrateur::deposer(o, &inst, c.mode, charge.mot_de_passe().cloned())?;
    en_json(depot)
}

pub fn route(o: &Options, nom: Route, charge: &Charge) -> R<Rendu> {
    let inst = installation_nommee(o)?;
    match nom {
        Route::Compagnies => {
            let super::SansCharge {} = charge.lire()?;
            let compagnies: Liste = liste(&inst)?;
            en_json(compagnies)
        }
        Route::CompagnieAjouter => {
            let a: ChargeAjouter = charge.lire()?;
            let c = ajouter_venant(&inst, &a.nom, a.venue).map_err(|e| e.reclasser(Classe::Refuse))?;
            let phrase = if c.reelle {
                socle::phrase!("{} est ajoutée.", c.nom)
            } else {
                socle::phrase!("{} est ajoutée, en compagnie fictive : rien n'en part.", c.nom)
            };
            en_json(Ajoutee { phrase, id: c.id, nom: c.nom, chemin: c.racine })
        }
        Route::CompagnieCouleur => {
            let c: ChargeCouleur = charge.lire()?;
            let couleur = compagnies::poser_couleur(&inst, &c.compagnie, &c.couleur).map_err(|e| e.reclasser(Classe::Refuse))?;
            en_json(Couleur { phrase: socle::phrase!("Couleur posée : {}.", couleur), couleur })
        }
        Route::CompagnieRemettreAZero => {
            let c: ChargeFictive = charge.lire()?;
            let f = compagnies::fictive_livree(&inst, &c.compagnie)?;
            let demande = compagnie::maj::DemandeDeFictive::RemiseAZero(compagnies::nom_dossier(&f.racine)?);
            let a: compagnie::maj::AvancementDesFictives = compagnie::maj::fictive_au_clic(&inst, demande, &f.nom, compagnie::maj::cles_de_l_editeur(), o.au_terminal)?;
            en_json(a)
        }
        Route::FictivesTelecharger => {
            let c: ChargeFictive = charge.lire()?;
            let (dossier, nom) = fictive_du_catalogue(&inst, &c.compagnie)?;
            let a: compagnie::maj::AvancementDesFictives = compagnie::maj::fictive_au_clic(&inst, compagnie::maj::DemandeDeFictive::Venue(dossier), &nom, compagnie::maj::cles_de_l_editeur(), o.au_terminal)?;
            en_json(a)
        }
        Route::CompagniesGarder => garder_ou_supprimer(&inst, charge.lire()?, &|_| Ok(())),
        Route::AdministrateurTableau => {
            let c: ChargeTableau = charge.lire()?;
            let tableau: administrateur::TableauAdministrateur = match c.garde {
                Some(true) => administrateur::tableau_garde(&inst)?,
                Some(false) | None => administrateur::tableau(o, &inst, c.relever == Some(true))?,
            };
            en_json(tableau)
        }
        _ if crate::catalogue::dans(drive::ROUTES, nom).is_some() => drive::route(&inst, nom, charge),
        _ if crate::catalogue::dans(deplacement::ROUTES, nom).is_some() => deplacement::route(&inst, nom, charge),
        _ if crate::catalogue::dans(droits_des_pieces::ROUTES, nom).is_some() => droits_des_pieces::route(&inst, nom, charge),
        _ if crate::catalogue::dans(conventions_prises::ROUTES, nom).is_some() => conventions_prises::route(&inst, nom, charge),
        _ if crate::catalogue::dans(relecture_des_contrats::ROUTES, nom).is_some() => relecture_des_contrats::route(&inst, nom, charge),
        Route::Basculer => {
            compagnie::bridage::basculer_de(&inst)?;
            let bride = compagnie::bridage::est_bride_de(&inst);
            let phrase = Phrase::fixe(if bride { "Le logiciel est bridé : c'est la démo." } else { "Le logiciel est débloqué." });
            en_json(Bascule { bride, phrase })
        }
        Route::PortableCompleter => {
            let super::SansCharge {} = charge.lire()?;
            let cles = compagnie::maj::cles_de_l_editeur();
            let complete: compagnie::maj::PortableComplete = compagnie::maj::completer_le_portable(&inst, &cles).map_err(|e| e.reclasser(Classe::Refuse))?;
            en_json(complete)
        }
        Route::PortableRetirer => {
            let super::SansCharge {} = charge.lire()?;
            let retires: compagnie::maj::AutresSystemesRetires = compagnie::maj::retirer_les_autres_systemes(&inst)?;
            en_json(retires)
        }
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

/// Les compagnies de l'installation, dans l'ordre des tuiles de l'accueil, et ce que l'accueil en dit.
pub fn liste(inst: &std::path::Path) -> R<Liste> {
    let mut cies: Vec<Tuile> = Vec::new();
    for c in compagnies::liste_de(inst)? {
        cies.push(Tuile {
            chemin: c.racine.clone(),
            remise_a_zero: !c.reelle && compagnies::est_fictive_livree(&c.racine)?,
            a_telecharger: false,
            logo: compagnies::logo(&c.racine),
            id: c.id,
            nom: c.nom,
            lieu: c.lieu,
            reelle: c.reelle,
            couleur: c.couleur,
        });
    }
    // Les fictives du catalogue qui ne sont pas encore la : leur tuile, que le premier clic telecharge. Un catalogue qui
    // manque ou ne se lit pas ne ferme pas l'accueil : les compagnies presentes s'y montrent, il n'y a pas de tuile a
    // telecharger, la phrase est celle du catalogue (elle dit quoi faire ; les tuiles disent combien de compagnies), et
    // l'echec se note pour le diagnostic.
    let fictives = inst.join(compagnies::DOSSIER_FICTIVES);
    let (catalogue, sans_catalogue) = match compagnies::fictives_du_catalogue() {
        Ok(c) => (c, None),
        Err(e) => {
            socle::echec::noter_echec(e.classe, &e.en_lignes());
            (Vec::new(), Some(e.phrase))
        }
    };
    for f in catalogue {
        let chemin = fictives.join(&f.dossier);
        if chemin.exists() {
            continue;
        }
        cies.push(Tuile {
            couleur: compagnies::couleur(&chemin)?,
            id: IdDeCompagnie::Fictive(f.dossier),
            nom: f.nom,
            lieu: f.lieu,
            chemin,
            reelle: false,
            remise_a_zero: false,
            a_telecharger: true,
            logo: None,
        });
    }
    let a_garder: Vec<suppression::Gardee> = suppression::a_garder(inst)?.into_iter().map(|c| suppression::Gardee { id: c.id, nom: c.nom }).collect();
    let reelles = cies.iter().filter(|c| c.reelle).count();
    let phrase = match sans_catalogue {
        Some(quoi_faire) => socle::phrase!("{}", quoi_faire),
        None => socle::phrase!("{} compagnie(s), dont {} fictive(s).", cies.len(), cies.len() - reelles),
    };
    let phrases: Vec<Phrase> = cies
        .iter()
        .map(|c| socle::phrase!("{}{}", c.nom, if c.reelle { "" } else if c.a_telecharger { ", fictive, à télécharger" } else { ", fictive" }))
        .collect();
    Ok(Liste { phrase, compagnies: cies, bride: compagnie::bridage::est_bride_de(inst), a_garder, phrases, auteur: compagnie::auteur::auteur() })
}

/// La fictive livree `id` a telecharger : son dossier, et son nom (celui de sa tuile). Deja la, elle est prise telle
/// quelle ; sinon, le catalogue de la version la nomme.
fn fictive_du_catalogue(inst: &Path, id: &IdDeCompagnie) -> R<(NomDeFichier, String)> {
    let IdDeCompagnie::Fictive(d) = id else {
        return Err(socle::echec::refus("Seule une compagnie fictive livrée se télécharge : choisissez l'une de leurs tuiles."));
    };
    let racine = inst.join(compagnies::DOSSIER_FICTIVES).join(d);
    if racine.is_dir() {
        return Ok((d.clone(), entree(id.clone(), &racine, false)?.nom));
    }
    match compagnies::fictives_du_catalogue()?.into_iter().find(|f| f.dossier == *d) {
        Some(f) => Ok((f.dossier, f.nom)),
        None => Err(socle::echec::refus("Cette compagnie fictive ne vient pas avec cette version : choisissez l'une des tuiles de l'accueil.")),
    }
}

impl Dite for compagnie::maj::AvancementDesFictives {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for compagnie::maj::PortableComplete {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for compagnie::maj::AutresSystemesRetires {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// « Ajouter une compagnie » (la route `compagnie-ajouter`) dans l'installation `inst`, par le chemin `venue` : le
/// dossier et les trois fiches sans lesquelles le contexte ne s'ouvre pas.
///
/// LOGICIEL BRIDE : la compagnie ajoutee est une FICTIVE AJOUTEE (`installation::est_ajoutee`) -- sous `fictives/`, dans
/// un dossier `ajoutee-…`, avec le marqueur d'une fictive et sa marque. Debloque : une compagnie reelle, sous `compagnies/`.
pub fn ajouter_venant(inst: &Path, nom: &str, venue: Venue) -> R<Compagnie> {
    let nom = nom.split_whitespace().collect::<Vec<_>>().join(" ");
    if nom.chars().count() < 2 {
        return Err(socle::echec::refus("Le nom de la compagnie, s'il vous plait."));
    }
    let bride = compagnie::bridage::est_bride_de(inst);
    let (id, dossier) = if bride {
        IdDeCompagnie::libre(inst, IdDeCompagnie::Fictive, &NomDeFichier::lire(&format!("{}{}", PREFIXE_AJOUTEE, nom_de_dossier(&nom)))?)?
    } else {
        IdDeCompagnie::libre(inst, IdDeCompagnie::Cie, &NomDeFichier::lire(&nom_de_dossier(&nom))?)?
    };
    let cfg = dossier.join(socle::fichiers::CONFIG);
    std::fs::create_dir_all(&cfg).map_err(|e| socle::echec::du_disque(&cfg, &e))?;
    // La raison sociale se deduit du nom comme a chaque enregistrement de la fiche (`SorteDeFiche::deriver` : majuscules
    // SANS ACCENTS, la forme declaree) : la fiche neuve nait sans erreur de configuration. Ce que son type refuse se dit.
    let mut plate = droit::fiche::ChampsEntreprise { nom_affichage: Some(nom.clone()), ..Default::default() };
    let fautes = <droit::fiche::FicheEntrepriseDatee as crate::fiches::SorteDeFiche>::deriver(&mut plate, false, &|_| true)?;
    if let Some(f) = fautes.first() {
        return Err(socle::echec::refus(format!("{} : {}", droit::contexte::ENTREPRISE, f.phrase)));
    }
    // Toute la configuration est datee (`droit::fiche::dater`) : la premiere valeur vaut de tout temps.
    // Le jour d'ajout : le plus tot des deux jours (Paris, et celui du moteur, en UTC).
    let creation = socle::temps::jour_de_paris().min(droit::contexte::jour_reel());
    let fiche = <droit::fiche::FicheEntrepriseDatee as droit::fiche::FicheDatee>::neuve(&plate);
    socle::ecriture::ecrire_json(&droit::contexte::ENTREPRISE.dans(&dossier), &fiche, 2)?;
    socle::ecriture::ecrire_json(&droit::contexte::SALARIES.dans(&dossier), &droit::fiche::Salaries::default(), 2)?;
    socle::ecriture::ecrire_json(&droit::contexte::SPECTACLES.dans(&dossier), &droit::fiche::Spectacles::default(), 2)?;
    let quand = Creation {
        le: creation,
        venue,
        quoi: "Le jour ou la compagnie a ete ajoutee a PuppetPaie (« Ajouter une compagnie »). Ce qui tombait avant lui ne la regarde pas (l'horloge d'une fictive ne coche pas une echeance d'avant). `venue` : le chemin du « + », une compagnie neuve ou d'un logiciel precedent (elle commence alors par l'import).".to_string(),
    };
    socle::ecriture::ecrire_json(&cfg.join(FICHIER_CREATION), &quand, 2)?;
    // VENUE D'UN LOGICIEL PRECEDENT, elle commence par reprendre son passe : la boite ou poser ses pieces (`import/`,
    // celle que `importation-etat` nomme) est la des le premier jour.
    if matches!(venue, Venue::LogicielPrecedent) {
        let import = dossier.join(import::BOITE_AUX_LETTRES);
        std::fs::create_dir_all(&import).map_err(|e| socle::echec::du_disque(&import, &e))?;
    }
    if !bride {
        return entree(id, &dossier, true);
    }
    // Le marqueur d'une fictive (`est_fictive`), et la marque qui la dit ajoutee. `copie_de` ne dit pas le nom d'une
    // fictive livree (`maj::marquee_comme_livree` compare « compagnie fictive <nom du dossier> ») : elle n'en est pas une.
    let marqueur = Marqueur {
        copie_de: format!("{} ajoutee sur ce poste", MARQUE_FICTIVE),
        fictive: None,
        ajoutee: Some(true),
        quand: Some(socle::temps::secondes().a_la_seconde()),
        quoi: "Une compagnie fictive ajoutee sur ce poste, le logiciel etant bride : tout s'y fait, rien n'en part vers un organisme ni vers une personne.".to_string(),
    };
    socle::ecriture::ecrire_json(&dossier.join(MARQUEUR), &marqueur, 2)?;
    entree(id, &dossier, false)
}
