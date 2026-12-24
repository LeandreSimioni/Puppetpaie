//! L'ACCUEIL DES COMPAGNIES : les routes de l'installation (le dossier qui porte `logiciel/`, `prive/`, `compagnies/`,
//! `fictives/` : `compagnie/installation.rs`), et non d'une compagnie. Les lister, en ajouter une, choisir sa couleur, remettre
//! une fictive livree a zero, garder ou supprimer les compagnies creees en demo, completer un dossier portable des systemes
//! qui lui manquent (`maj::completer_le_portable`) ; dire ou est le logiciel et le deplacer (`deplacement`).
//!
//! L'INSTALLATION D'UNE ROUTE : celle de la compagnie nommee (`--racine`), sinon celle
//! du programme (`compagnies::base`, a cote de `logiciel/`) : `moteur route` sans `--racine` sert l'installation ou il est
//! pose. La fenetre sert ces routes a l'accueil, avant toute compagnie ouverte (`interface::api::route_de_l_installation`).
//!
//! Ouvrir une compagnie dans la fenetre (sa tuile, son mot de passe) n'est pas une route : la route rend son `chemin`, la
//! fenetre l'ouvre ; en ligne de commande, on la nomme par `--racine`.
//!
//! CE QUE L'ACCUEIL FAIT DES COMPAGNIES : en ajouter une (le « + », `ajouter_venant`), en supprimer une, garder les
//! compagnies creees en demo, ou les supprimer (`suppression`). Ce qu'est une compagnie sur le poste (sa racine, son
//! marqueur, sa tuile) : `compagnie::installation`. Le dossier portable complete (`compagnie::maj::PortableComplete`, la
//! route `portable-completer`) se dit ici (`Dite`).

pub mod ajout;
pub mod conditions;
pub mod conventions_prises;
pub mod deplacement;
pub mod drive;
pub mod droits_des_pieces;
pub mod relecture_des_contrats;
pub mod simulation;
pub mod suppression;

use std::path::{Path, PathBuf};

use serde::Serialize;

use compagnie::installation as compagnies;
use compagnie::installation::{entree, nom_de_dossier, Compagnie, CouleurDeCompagnie, Creation, IdDeCompagnie, Marqueur, Venue, FICHIER_CREATION, MARQUEUR, MARQUE_FICTIVE, PREFIXE_AJOUTEE};
use socle::fichiers::NomDeFichier;
use crate::catalogue::{Acte, Ecran, Fiche, Place, Refus, FORME, ILLISIBLE, MANQUE, OPERATION};
use crate::catalogue::Route;
use crate::catalogue::Affiche;
use ajout::ProvenanceChoisie;
use crate::ecran::{AOuvrir, ApresLeGeste, Attente, ClicDeLaTuile, EcranRendu, TeteDeLaTuile, TuileDeLEcran};
use crate::imprevus::GesteDeRoute;
use crate::Encart;
use socle::ecran::EtatDEcran;
use crate::declaration::{charge, dit, Legende};
use crate::enveloppe::{en_json, Charge, Dite, Options, Phrase, Rendu};
use socle::echec::{erreur, Classe, Echec, R};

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
        rend: "tant que l'installation n'a pas accepté les conditions d'utilisation : elles seules (conditions — leur version —, phrase, et l'écran : un rang par partie, le geste J'accepte, conditions-accepter) ; acceptées : compagnies (id, nom, lieu, chemin — le --racine de ses routes —, reelle, remise_a_zero, a_telecharger — une fictive livrée pas encore là : fictives-telecharger la pose —, couleur), a_garder (les compagnies créées en démo), phrase, phrases (une par compagnie), auteur (phrase, nom, adresse), et l'écran : ses encarts (ce qui est à faire), ses tuiles (chacune son nom, son lieu quand une autre porte le même nom, sa tête, le geste de son clic, ses gestes : couleur, remettre à zéro ; le « + », qui ouvre compagnie-a-ajouter), et au_pied (les boîtes qui s'ouvrent sous les tuiles : logiciel-ou, conditions-lire)",
        refus: &[FORME, OPERATION, ILLISIBLE, DISQUE, ABSENT],
        acte: Acte::Lit,
        phrase: 80,
        ecran: Ecran::Rendu(Place::Accueil),
    },
    Fiche {
        route: Route::ConditionsLire,
        geste: "Lire les conditions d'utilisation.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase, et la boîte : titre, fermer, rangs (un par partie)",
        refus: &[FORME],
        acte: Acte::Lit,
        phrase: 80,
        ecran: Ecran::Boite(Place::AccueilConditions),
    },
    Fiche {
        route: Route::ConditionsAccepter,
        geste: "Accepter, pour cette installation, les conditions d'utilisation.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase, apres (rouvrir : l'accueil se relit, avec ses compagnies)",
        refus: &[DISQUE],
        acte: Acte::Ecrit,
        phrase: 80,
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::CompagnieCouleur,
        geste: "Choisir la couleur d'une compagnie.",
        charge: &ChargeCouleur::CHARGE,
        exemple: r##"{"compagnie":"cie:la-compagnie","couleur":"#2E5A7D"}"##,
        rend: "couleur, phrase",
        refus: &[MANQUE, Refus { classe: Classe::Refuse, corriger: "une couleur #RRGGBB, une compagnie réelle ; rien n'est écrit" }],
        acte: Acte::Ecrit,
        phrase: 80,
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::CompagnieRemettreAZero,
        geste: "Remettre une fictive livrée à zéro : elle se télécharge de nouveau.",
        charge: &ChargeFictive::CHARGE,
        exemple: r#"{"compagnie":"fictive:fictive-essai"}"#,
        rend: "phrase, fini, recus, attendus, progression ; pas finie (elle se télécharge), apres (attendre) : la refaire dans relire_ms ; moteur route attend la fin",
        refus: DE_LA_FICTIVE,
        acte: Acte::Ecrit,
        phrase: 140,
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::FictivesTelecharger,
        geste: "Télécharger une fictive livrée qui manque, et la poser.",
        charge: &ChargeFictive::CHARGE,
        exemple: r#"{"compagnie":"fictive:fictive-essai"}"#,
        rend: "phrase, fini, recus, attendus, progression ; pas finie (elle se télécharge), apres (attendre) : la refaire dans relire_ms ; moteur route attend la fin ; finie, apres (ouvrir) et ouvrir (la compagnie, que la fenêtre ouvre)",
        refus: DE_LA_FICTIVE,
        acte: Acte::Ecrit,
        phrase: 140,
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::CompagniesGarder,
        geste: "Garder les compagnies créées en démo, ou les supprimer.",
        charge: &ChargeGarder::CHARGE,
        exemple: r#"{"garder":["fictive:ajoutee-demo"]}"#,
        rend: "gardees, supprimees, erreurs, phrase",
        refus: &[Refus { classe: Classe::Refuse, corriger: "une compagnie créée en démo ; rien n'a changé" }],
        acte: Acte::Ecrit,
        phrase: 200,
        // L'accueil d'un poste la rend en geste tant qu'il reste des compagnies creees en demo.
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::FermetureSignaler,
        geste: "Prévenir l'éditeur, ou non, que PuppetPaie s'est fermé tout seul.",
        charge: &ChargeFermeture::CHARGE,
        exemple: r#"{"compagnie":"cie:la-compagnie","envoyer":false}"#,
        rend: "phrase, apres (rouvrir : l'accueil se relit)",
        refus: &[MANQUE, ILLISIBLE, Refus { classe: Classe::Reseau, corriger: "la connexion, puis de nouveau ; rien n'est parti" }],
        acte: Acte::Ecrit,
        phrase: 80,
        // L'accueil la rend en deux gestes tant qu'un incident grave attend un oui.
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::MajRecherche,
        geste: "Dire où en est la recherche de la mise à jour.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase, etape, texte, detail, barre, progression, en_cours, relire_ms (la relire dans ce délai ; null : elle se tait), redemarrer (le clic est offert : le geste redemarrer de la fenêtre), version, exigee, installee ; un programme qui ne cherche pas (moteur route) n'a rien à dire",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 80,
        // L'indicateur du pied, a l'accueil comme dans une compagnie (`js/mise-a-jour.js`, par la porte `maj` du plan).
        ecran: Ecran::Lecture,
    },
];

/// LES ROUTES DE L'INSTALLATION, chaque module de l'accueil sa liste (sa place) : celles-ci, ajouter une compagnie (`ajout::ROUTES`), reprendre une compagnie de
/// son Drive (`drive::ROUTES`), dire ou est le logiciel et le deplacer (`deplacement::ROUTES`), les droits d'un
/// intermittent depuis ses pieces (`droits_des_pieces::ROUTES`), les conventions prises en charge
/// (`conventions_prises::ROUTES`), relire des contrats (`relecture_des_contrats::ROUTES`), simuler une paie
/// (`simulation::ROUTES`). Elles se servent sans compagnie (`route`).
pub const DE_L_INSTALLATION: [&[Fiche]; 8] = [
    ROUTES,
    ajout::ROUTES,
    drive::ROUTES,
    deplacement::ROUTES,
    droits_des_pieces::ROUTES,
    conventions_prises::ROUTES,
    relecture_des_contrats::ROUTES,
    simulation::ROUTES,
];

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
    /// La charge de `fermeture-signaler` : la compagnie qui garde l'incident, et le choix de la personne.
    #[derive(Debug)]
    struct ChargeFermeture {
        compagnie: IdDeCompagnie = COMPAGNIE,
        envoyer: bool = dit("Prévenir l'éditeur", "vrai : l'incident part, lui seul ; faux : il reste sur le poste et ne se propose plus"),
    }
}

charge! {
    /// La charge de `compagnies-garder` : les compagnies a garder ; les autres compagnies creees en demo se suppriment.
    #[derive(Debug)]
    pub struct ChargeGarder {
        garder: Vec<IdDeCompagnie> = dit("À garder", "les identifiants des compagnies créées en démo à garder (elles deviennent réelles) ; les autres sont supprimées").rendue(),
    }
}

/// Une compagnie de l'accueil, telle qu'une tuile la montre.
///
/// Une compagnie de l'accueil, telle que sa tuile la montre : la charge d'un geste de l'accueil (une compagnie, une
/// provenance, une venue, rien) ; ce que les cases des gestes de l'accueil montrent d'abord (la couleur d'une
/// compagnie, les compagnies de la démo à garder) et ce qu'elles offrent ; la réponse d'un téléchargement de fictive,
/// qui attend tant qu'il n'a pas fini et l'ouvre ensuite ; `ChargeDeLAccueil` ; `ValeursDeLAccueil` ; `ChoixDeLAccueil`
/// ; `Telechargee`.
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

/// Ce que rend `compagnies` : les compagnies de ce poste, et l'ecran de l'accueil qui les montre en tuiles.
#[derive(Debug, Serialize)]
pub struct Liste {
    phrase: Phrase,
    pub compagnies: Vec<Tuile>,
    pub a_garder: Vec<suppression::Gardee>,
    phrases: Vec<Phrase>,
    pub auteur: compagnie::auteur::Auteur,
    /// L.ecran de l.accueil : ses tuiles.
    #[serde(flatten)]
    ecran: EcranDesTuiles,
}

/// Ce que rend `fictives-telecharger` : ou en est la fictive, et ce qui suit : finie, la compagnie que la fenetre ouvre ;
/// pas finie, le geste se refait.
#[derive(Debug, Serialize)]
struct Telechargee {
    #[serde(flatten)]
    suite: Option<SuiteDuTelechargement>,
    #[serde(flatten)]
    avancement: compagnie::maj::AvancementDesFictives,
}

/// Ce qui suit une fictive demandee : la compagnie s'ouvre, ou le geste se refait (`Attente`).
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum SuiteDuTelechargement {
    Ouvrir { apres: ApresLeGeste, ouvrir: IdDeCompagnie },
    Attendre(Attente),
}

impl SuiteDuTelechargement {
    /// Pas finie : elle se relit au rythme du telechargement.
    fn en_cours() -> SuiteDuTelechargement {
        SuiteDuTelechargement::Attendre(Attente::dans(compagnie::maj::RELIRE_EN_COURS_MS))
    }
}

impl Dite for Telechargee {
    fn phrase(&self) -> &Phrase {
        &self.avancement.phrase
    }
}

/// Ce que rend `compagnie-couleur`.
#[derive(Debug, Serialize)]
struct Couleur {
    phrase: Phrase,
    couleur: CouleurDeCompagnie,
}

/// Ce que rend `maj-recherche` : ou en est la recherche que CE programme mene en fond (`compagnie::maj::RECHERCHE`), telle
/// que l'indicateur du pied la montre, et sa phrase.
#[derive(Debug, Serialize)]
struct RechercheDite {
    phrase: Phrase,
    #[serde(flatten)]
    etat: compagnie::maj::EtatDeLaRecherche,
}

impl RechercheDite {
    /// La phrase est ce que le pied montre : le texte de l'indicateur, sinon ce que la version en place vient de changer
    /// (`installee`) ; un programme qui ne cherche pas (`Etape::Aucune`) et n'a rien a dire le dit.
    fn de(etat: compagnie::maj::EtatDeLaRecherche) -> RechercheDite {
        let phrase = match (etat.texte.is_empty(), &etat.installee) {
            (false, _) => socle::phrase!("{}.", etat.texte.trim_end_matches('…')),
            // « PuppetPaie X est en place. » : ce qu'elle change d'un calcul suit dans `installee`, entier.
            (true, Some(installee)) => {
                let premiere = match installee.split_once(". ") {
                    Some((premiere, _)) => premiere,
                    None => installee.as_str(),
                };
                socle::phrase!("{}.", premiere.trim_end_matches('.'))
            }
            (true, None) => Phrase::fixe("Ce programme ne cherche pas de mise à jour."),
        };
        RechercheDite { phrase, etat }
    }
}

impl Dite for RechercheDite {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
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

impl Dite for Couleur {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Gardees {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `compagnies-garder` sur l'installation `inst` : chaque compagnie nommee est gardee ou supprimee
/// (`suppression::repondre`) ; `lacher`, ce que la fenetre tient de chacune, une fois decide qu'elle s'en va, et un
/// echec a la lacher se dit pour elle seule. La fenetre la sert avec son `lacher`, `moteur route` sans rien a lacher.
pub fn garder_ou_supprimer(inst: &Path, c: ChargeGarder, lacher: &dyn Fn(&Path) -> R<()>) -> R<Rendu> {
    let poste = crate::coffre::Poste::de_ce_poste();
    let reponse = suppression::repondre(inst, &c.garder, &poste, lacher).map_err(|e| e.reclasser(Classe::Refuse))?;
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

pub fn route(o: &Options, nom: Route, charge: &Charge) -> R<Rendu> {
    let inst = installation_nommee(o)?;
    match nom {
        Route::Compagnies => {
            let super::SansCharge {} = charge.lire()?;
            match conditions::a_accepter(&inst)? {
                Some(a_accepter) => en_json(a_accepter),
                None => {
                    let compagnies: Liste = liste(&inst)?;
                    en_json(compagnies)
                }
            }
        }
        Route::ConditionsLire => {
            let super::SansCharge {} = charge.lire()?;
            en_json(conditions::a_lire()?)
        }
        Route::ConditionsAccepter => {
            let super::SansCharge {} = charge.lire()?;
            en_json(conditions::accepter(&inst)?)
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
            en_json(Telechargee { suite: (!a.fini).then(SuiteDuTelechargement::en_cours), avancement: a })
        }
        Route::FictivesTelecharger => {
            let c: ChargeFictive = charge.lire()?;
            let (dossier, nom) = fictive_du_catalogue(&inst, &c.compagnie)?;
            let a: compagnie::maj::AvancementDesFictives = compagnie::maj::fictive_au_clic(&inst, compagnie::maj::DemandeDeFictive::Venue(dossier), &nom, compagnie::maj::cles_de_l_editeur(), o.au_terminal)?;
            // Finie, elle s'ouvre, comme une tuile.
            let suite = if a.fini { SuiteDuTelechargement::Ouvrir { apres: ApresLeGeste::Ouvrir, ouvrir: c.compagnie.clone() } } else { SuiteDuTelechargement::en_cours() };
            en_json(Telechargee { suite: Some(suite), avancement: a })
        }
        Route::FermetureSignaler => {
            let c: ChargeFermeture = charge.lire()?;
            en_json(signaler_la_fermeture(&inst, &c)?)
        }
        Route::CompagniesGarder => garder_ou_supprimer(&inst, charge.lire()?, &|_| Ok(())),
        _ if crate::catalogue::dans(ajout::ROUTES, nom).is_some() => ajout::route(&inst, nom, charge),
        _ if crate::catalogue::dans(drive::ROUTES, nom).is_some() => drive::route(&inst, nom, charge),
        _ if crate::catalogue::dans(deplacement::ROUTES, nom).is_some() => deplacement::route(&inst, nom, charge),
        _ if crate::catalogue::dans(droits_des_pieces::ROUTES, nom).is_some() => droits_des_pieces::route(&inst, nom, charge),
        _ if crate::catalogue::dans(conventions_prises::ROUTES, nom).is_some() => conventions_prises::route(&inst, nom, charge),
        _ if crate::catalogue::dans(relecture_des_contrats::ROUTES, nom).is_some() => relecture_des_contrats::route(&inst, nom, charge),
        _ if crate::catalogue::dans(simulation::ROUTES, nom).is_some() => simulation::route(&inst, nom, charge),
        Route::MajRecherche => {
            let super::SansCharge {} = charge.lire()?;
            en_json(RechercheDite::de(compagnie::maj::RECHERCHE.etat()))
        }
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

/// Ce que rend `fermeture-signaler`.
#[derive(Debug, Serialize)]
struct FermetureSignalee {
    phrase: Phrase,
    apres: ApresLeGeste,
}

impl Dite for FermetureSignalee {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `fermeture-signaler` : les incidents graves de la compagnie partent, eux seuls, ou restent sur le poste et ne se
/// proposent plus. Un envoi qui échoue le dit : l'accueil les propose encore.
fn signaler_la_fermeture(inst: &Path, c: &ChargeFermeture) -> R<FermetureSignalee> {
    let Some(cie) = compagnies::liste_de(inst)?.into_iter().find(|x| x.id == c.compagnie) else {
        return Err(erreur(Classe::Manque, "Cette compagnie n'est pas sur ce poste. Rien n'est parti."));
    };
    let phrase = if c.envoyer {
        if let Some(e) = compagnie::incidents::envoyer_les_graves(&cie.racine).erreur {
            return Err(erreur(Classe::Reseau, format!("L'éditeur n'est pas prévenu : {}", e)));
        }
        Phrase::fixe("Merci, l'éditeur est prévenu.")
    } else {
        compagnie::incidents::garder_les_graves(&cie.racine)?;
        Phrase::fixe("Rien n'est parti.")
    };
    Ok(FermetureSignalee { phrase, apres: ApresLeGeste::Relire })
}

/// Les compagnies de l'installation, dans l'ordre des tuiles de l'accueil, et ce que l'accueil en dit.
pub fn liste(inst: &std::path::Path) -> R<Liste> {
    let mut cies: Vec<Tuile> = Vec::new();
    let mut a_prevenir = Vec::new();
    for c in compagnies::liste_de(inst)? {
        // Un journal ou un réglage qui ne se lit pas ne ferme pas l'accueil : l'écran « Ce qui part » de la compagnie le dit.
        match compagnie::incidents::graves_a_proposer(&c.racine) {
            Ok(true) => a_prevenir.push(c.id.clone()),
            Ok(false) => {}
            Err(e) => socle::echec::noter_echec(e.classe, &e.en_lignes()),
        }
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
        if compagnies::fictive_posee(&chemin) {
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
    let phrase = match &sans_catalogue {
        Some(quoi_faire) => socle::phrase!("{}", quoi_faire),
        None => socle::phrase!("{} compagnie(s), dont {} fictive(s).", cies.len(), cies.len() - reelles),
    };
    let phrases: Vec<Phrase> = cies
        .iter()
        .map(|c| socle::phrase!("{}{}", c.nom, if c.reelle { "" } else if c.a_telecharger { ", fictive, à télécharger" } else { ", fictive" }))
        .collect();
    let ecran = ecran_des_tuiles(&cies, compagnie::demo::dans_le_navigateur(), sans_catalogue.as_deref(), &a_garder, a_prevenir.first(), conditions::nouveautes(inst)?, deplacement::a_dire(inst));
    Ok(Liste { phrase, compagnies: cies, a_garder, phrases, auteur: compagnie::auteur::auteur(), ecran })
}

/// La fictive livree `id` a telecharger : son dossier, et son nom (celui de sa tuile). Deja la, elle est prise telle
/// quelle ; sinon, le catalogue de la version la nomme.
fn fictive_du_catalogue(inst: &Path, id: &IdDeCompagnie) -> R<(NomDeFichier, String)> {
    let IdDeCompagnie::Fictive(d) = id else {
        return Err(socle::echec::refus("Seule une compagnie fictive livrée se télécharge : choisissez l'une de leurs tuiles."));
    };
    let racine = inst.join(compagnies::DOSSIER_FICTIVES).join(d);
    if compagnies::fictive_posee(&racine) {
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
/// DANS LA DEMO EN LIGNE ET A LA FABRIQUE DES FICTIVES (`compagnie::demo::le_plus_ajoute_une_fictive`), la compagnie
/// ajoutee est une FICTIVE AJOUTEE (`installation::est_ajoutee`) -- sous `fictives/`, dans un dossier `ajoutee-…`, avec le
/// marqueur d'une fictive et sa marque. Sur un poste : une compagnie reelle, sous `compagnies/`.
pub fn ajouter_venant(inst: &Path, nom: &str, venue: Venue) -> R<Compagnie> {
    let nom = nom.split_whitespace().collect::<Vec<_>>().join(" ");
    if nom.chars().count() < 2 {
        return Err(socle::echec::refus("Le nom de la compagnie, s'il vous plait."));
    }
    // DANS LA DEMO EN LIGNE, l'import est ferme (`compagnie::demo::import_ferme`) : une compagnie n'y vient pas d'un
    // logiciel precedent.
    if matches!(venue, Venue::LogicielPrecedent) && compagnie::demo::lieu_de(inst)? == compagnie::demo::LieuDuLogiciel::Navigateur {
        return Err(socle::echec::refus(compagnie::demo::REFUS_D_IMPORT_EN_LIGNE));
    }
    let fictive = compagnie::demo::le_plus_ajoute_une_fictive(inst)?;
    let (id, dossier) = if fictive {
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
    disque::ecriture::ecrire_json(&droit::contexte::ENTREPRISE.dans(&dossier), &fiche, 2)?;
    disque::ecriture::ecrire_json(&droit::contexte::SALARIES.dans(&dossier), &droit::fiche::Salaries::default(), 2)?;
    disque::ecriture::ecrire_json(&droit::contexte::SPECTACLES.dans(&dossier), &droit::fiche::Spectacles::default(), 2)?;
    let quand = Creation {
        le: creation,
        venue,
        quoi: "Le jour où la compagnie a été ajoutée à PuppetPaie (« Ajouter une compagnie »). Ce qui tombait avant lui ne la regarde pas (l'horloge d'une fictive ne coche pas une échéance d'avant). `venue` : le chemin du « + », une compagnie neuve ou d'un logiciel précédent (elle commence alors par l'import).".to_string(),
    };
    disque::ecriture::ecrire_json(&cfg.join(FICHIER_CREATION), &quand, 2)?;
    // VENUE D'UN LOGICIEL PRECEDENT, elle commence par reprendre son passe : la boite ou poser ses pieces (`import/`,
    // celle que `importation-etat` nomme) est la des le premier jour.
    if matches!(venue, Venue::LogicielPrecedent) {
        let import = dossier.join(import::BOITE_AUX_LETTRES);
        std::fs::create_dir_all(&import).map_err(|e| socle::echec::du_disque(&import, &e))?;
    }
    if !fictive {
        return entree(id, &dossier, true);
    }
    // Le marqueur d'une fictive (`est_fictive`), et la marque qui la dit ajoutee. `copie_de` ne dit pas le nom d'une
    // fictive livree (`maj::marquee_comme_livree` compare « compagnie fictive <nom du dossier> ») : elle n'en est pas une.
    let marqueur = Marqueur {
        copie_de: format!("{} ajoutée sur ce poste", MARQUE_FICTIVE),
        fictive: None,
        ajoutee: Some(true),
        quand: Some(socle::temps::secondes().a_la_seconde()),
        quoi: "Une compagnie fictive ajoutée dans la démo : tout s'y fait, rien n'en part vers un organisme ni vers une personne.".to_string(),
    };
    disque::ecriture::ecrire_json(&dossier.join(MARQUEUR), &marqueur, 2)?;
    entree(id, &dossier, false)
}

// ------------------------------------------------------------------------------------------- les tuiles de l'accueil

/// CE QUE DESIGNE UN GESTE DE L'ACCUEIL : la compagnie d'une tuile, d'ou vient celle qu'on ajoute, ou rien.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLAccueil {
    Compagnie { compagnie: IdDeCompagnie },
    Fermeture { compagnie: IdDeCompagnie, envoyer: bool },
    Provenance(ProvenanceChoisie),
    Venue { venue: Venue },
    Rien(crate::SansCharge),
}

/// CE QUE LES CASES D'UN GESTE DE L'ACCUEIL MONTRENT D'ABORD : la couleur d'une tuile, celle de sa compagnie ; les
/// compagnies creees en demo a garder, toutes. Ce qu'un geste n'a pas ne s'ecrit pas.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ValeursDeLAccueil {
    #[serde(skip_serializing_if = "Option::is_none")]
    couleur: Option<CouleurDeCompagnie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    garder: Vec<IdDeCompagnie>,
}

/// CE QUE LES CASES D'UN GESTE DE L'ACCUEIL OFFRENT : les compagnies creees en demo, a garder.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ChoixDeLAccueil {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    garder: Vec<crate::ouverture::Choix>,
}

/// L'ecran des tuiles, tel que `compagnies` le rend.
type EcranDesTuiles = EcranRendu<ChargeDeLAccueil, droit::fiche::CaseDeFiche, ValeursDeLAccueil, ChoixDeLAccueil>;
type GesteDeLaTuile = GesteDeRoute<ChargeDeLAccueil, ValeursDeLAccueil, ChoixDeLAccueil>;

const OUVRIR: Affiche = Affiche::new("Ouvrir");
const COULEUR: Affiche = Affiche::new("Couleur");
const REMETTRE_A_ZERO: Affiche = Affiche::new("Remettre à zéro");
const AJOUTER: Affiche = Affiche::new("Ajouter une compagnie");
/// Le bloc des compagnies fictives d'un poste.
const LES_FICTIVES: &str = "Pour essayer, rien ne part";
/// Les mots qui ouvrent le nom d'une compagnie sans la distinguer d'une autre.
const MOTS_COMMUNS: [&str; 13] = ["compagnie", "compagnia", "cie", "association", "la", "le", "les", "l", "de", "du", "des", "d", "et"];

/// L'INITIALE D'UNE COMPAGNIE `nom`, dans son rond : celle du premier mot qui la distingue (« Compagnie du Fil de Fer » :
/// F) ; un nom fait des seuls mots communs, sa premiere lettre.
fn initiale(nom: &str) -> String {
    let distinctif = nom.split(|c: char| !c.is_alphanumeric()).find(|m| !m.is_empty() && !MOTS_COMMUNS.contains(&m.to_lowercase().as_str()));
    let mot = match distinctif {
        Some(m) => m,
        None => nom,
    };
    mot.chars().take(1).flat_map(char::to_uppercase).collect()
}

/// LA TUILE D'UNE COMPAGNIE `c` : son nom, son lieu si une autre porte le meme nom (`homonyme`), sa tete (sa couleur, ou rayee si elle est fictive ; son logo ou son
/// initiale), le geste de son clic (l'ouvrir ; une fictive livree pas encore la : la telecharger, puis l'ouvrir), et ce
/// que le moteur ouvre sur elle (la couleur d'une compagnie reelle ; remettre a zero une fictive livree), dans le bloc
/// `bloc`.
fn tuile_de(c: &Tuile, homonyme: bool, bloc: Option<&str>) -> TuileDeLEcran<ChargeDeLAccueil, ValeursDeLAccueil, ChoixDeLAccueil> {
    let designe = || ChargeDeLAccueil::Compagnie { compagnie: c.id.clone() };
    let geste = |route: Route, libelle: Affiche| -> GesteDeLaTuile { GesteDeRoute::avec_cases(route, designe(), libelle, Vec::new(), ValeursDeLAccueil::default(), ChoixDeLAccueil::default()) };
    let clic = geste(if c.a_telecharger { Route::FictivesTelecharger } else { Route::CompagnieOuvrir }, OUVRIR);
    let mut gestes = Vec::new();
    if c.reelle {
        gestes.push(GesteDeRoute::avec_cases(Route::CompagnieCouleur, designe(), COULEUR, Vec::new(), ValeursDeLAccueil { couleur: Some(c.couleur.clone()), ..ValeursDeLAccueil::default() }, ChoixDeLAccueil::default()).en_couleur("couleur"));
    }
    if c.remise_a_zero {
        gestes.push(geste(Route::CompagnieRemettreAZero, REMETTRE_A_ZERO).disant(vec!["Tout ce qui a été fait dans cette compagnie fictive sera effacé : elle revient telle qu'elle est livrée.".to_string()]));
    }
    TuileDeLEcran {
        bloc: bloc.map(str::to_string),
        titre: c.nom.clone(),
        dit: [c.lieu.clone()].into_iter().filter(|l| homonyme && !l.is_empty()).collect(),
        tete: TeteDeLaTuile::Compagnie {
            couleur: c.reelle.then(|| c.couleur.clone()),
            initiale: initiale(&c.nom),
            logo: c.logo.as_ref().map(|l| l.to_string_lossy().into_owned()),
        },
        clic: ClicDeLaTuile::Geste(clic),
        gestes,
    }
}

/// LA TUILE DU « + » : son clic ouvre « Ajouter une compagnie » (`compagnie-a-ajouter`).
fn tuile_ajouter() -> TuileDeLEcran<ChargeDeLAccueil, ValeursDeLAccueil, ChoixDeLAccueil> {
    TuileDeLEcran {
        bloc: None,
        titre: AJOUTER.texte().to_string(),
        dit: Vec::new(),
        tete: TeteDeLaTuile::Ajouter,
        clic: ClicDeLaTuile::Ouvre(AOuvrir { dit: AJOUTER.texte().to_string(), route: Route::CompagnieAAjouter, charge: ChargeDeLAccueil::Rien(crate::SansCharge {}) }),
        gestes: Vec::new(),
    }
}

const GARDER: Affiche = Affiche::new("Choisir celles à garder");

/// LES COMPAGNIES CREEES EN DEMO SUR UN POSTE (`a_garder`) : ce qu'en dit l'accueil, et le geste qui fait cocher celles
/// qu'on garde (toutes cochees d'abord) ; sa boite dit ce que devient une gardee, et une decochee. Aucune : rien.
fn garder_les_compagnies_de_demo(a_garder: &[suppression::Gardee]) -> Option<(Encart, GesteDeLaTuile)> {
    if a_garder.is_empty() {
        return None;
    }
    let encart = Encart::de(EtatDEcran::AFaire, "Des compagnies créées en démo", "Gardez-les comme compagnies réelles, ou supprimez-les.".to_string());
    let valeurs = ValeursDeLAccueil { garder: a_garder.iter().map(|c| c.id.clone()).collect(), ..ValeursDeLAccueil::default() };
    let choix = ChoixDeLAccueil { garder: a_garder.iter().map(|c| crate::ouverture::Choix::de(c.id.to_string(), c.nom.clone())).collect() };
    let geste = GesteDeRoute::avec_cases(Route::CompagniesGarder, ChargeDeLAccueil::Rien(crate::SansCharge {}), GARDER, vec!["garder"], valeurs, choix)
        .disant(vec!["Une compagnie gardée devient une compagnie réelle : son mot de passe du logiciel se choisit à sa première ouverture. Une compagnie décochée est supprimée, avec tout son dossier.".to_string()]);
    Some((encart, geste))
}

const PREVENIR: Affiche = Affiche::new("Prévenir l'éditeur");
const NE_PAS_PREVENIR: Affiche = Affiche::new("Non merci");

/// PUPPETPAIE S'EST FERME TOUT SEUL, OU UN CALCUL Y TOURNAIT EN ROND, et l'envoi des incidents est coupé : rien ne part sans
/// un oui (Léandre, 23/12/2026 : « une case qui s'affiche et qui propose l'envoi […] pour ceux qui n'ont pas coché »).
fn prevenir_l_editeur(compagnie: &IdDeCompagnie) -> (Encart, [GesteDeLaTuile; 2]) {
    let geste = |envoyer: bool, libelle: Affiche| {
        let charge = ChargeDeLAccueil::Fermeture { compagnie: compagnie.clone(), envoyer };
        GesteDeRoute::avec_cases(Route::FermetureSignaler, charge, libelle, Vec::new(), ValeursDeLAccueil::default(), ChoixDeLAccueil::default())
    };
    let encart = Encart::de(EtatDEcran::Refuse, "PuppetPaie a eu un problème grave", "Le signaler à l'éditeur l'aide à le corriger. Aucune donnée personnelle ne part.");
    (encart, [geste(true, PREVENIR), geste(false, NE_PAS_PREVENIR)])
}

/// LES TUILES DE L'ACCUEIL, dans l'ordre ou il les montre : dans la demo en ligne, toutes les compagnies, puis le « + » ;
/// sur un poste, les compagnies reelles, le « + », puis les fictives, dans leur bloc. En tete, ce qui est a
/// faire : prévenir l'éditeur d'un incident grave (`a_prevenir`), garder les compagnies creees en demo ; puis ce qui est
/// nouveau dans les conditions d'utilisation (`conditions`), et ce que le dossier du logiciel demande (`du_logiciel`), sa
/// boite a un clic. Au pied, sur un poste, les boites qu'on ouvre rarement : le logiciel sur ce poste, et les conditions d'utilisation.
fn ecran_des_tuiles(cies: &[Tuile], en_ligne: bool, sans_catalogue: Option<&str>, a_garder: &[suppression::Gardee], a_prevenir: Option<&IdDeCompagnie>, conditions: Option<GesteDeLaTuile>, du_logiciel: Vec<Encart>) -> EcranDesTuiles {
    let tuile = |c: &Tuile, bloc: Option<&str>| tuile_de(c, cies.iter().filter(|x| x.nom == c.nom).count() > 1, bloc);
    let mut tuiles: Vec<_> = cies.iter().filter(|c| en_ligne || c.reelle).map(|c| tuile(c, None)).collect();
    tuiles.push(tuile_ajouter());
    if !en_ligne {
        tuiles.extend(cies.iter().filter(|c| !c.reelle).map(|c| tuile(c, Some(LES_FICTIVES))));
    }
    // Un catalogue des fictives qui ne se lit pas ne ferme pas l'accueil : il le dit, et ce qu'il faut faire.
    let mut encarts: Vec<Encart> = sans_catalogue.map(|p| Encart::de(EtatDEcran::Refuse, "Les compagnies fictives de cette version ne se lisent pas", p.to_string())).into_iter().collect();
    let mut gestes = Vec::new();
    if let Some(compagnie) = a_prevenir {
        let (encart, siens) = prevenir_l_editeur(compagnie);
        encarts.push(encart);
        gestes.extend(siens);
    }
    if let Some((encart, geste)) = garder_les_compagnies_de_demo(a_garder) {
        encarts.push(encart);
        gestes.push(geste);
    }
    if let Some(geste) = conditions {
        encarts.push(Encart::de(EtatDEcran::Information, "Les conditions d'utilisation ont changé", ""));
        gestes.push(geste);
    }
    let boite = |dit: &str, route: Route| AOuvrir { dit: dit.to_string(), route, charge: ChargeDeLAccueil::Rien(crate::SansCharge {}) };
    let logiciel = || boite(deplacement::TITRE, Route::LogicielOu);
    let ouvrir = if du_logiciel.is_empty() { Vec::new() } else { vec![logiciel()] };
    encarts.extend(du_logiciel);
    // Dans la demo en ligne, le logiciel n'est sur aucun poste, et il n'y a pas de conditions d'utilisation (`conditions`).
    let au_pied = if en_ligne { Vec::new() } else { vec![logiciel(), boite(conditions::TITRE, Route::ConditionsLire)] };
    EcranRendu { encarts, gestes, ouvrir, tuiles, au_pied, ..EcranRendu::vide() }
}
