//! L'ACCUEIL DES COMPAGNIES : les routes de l'installation (le dossier qui porte `logiciel/`, `prive/`, `compagnies/`,
//! `fictives/` : `compagnie/installation.rs`), et non d'une compagnie. Les lister, en ajouter une, choisir sa couleur, remettre
//! une fictive livree a zero, garder au deblocage les compagnies creees en demo, completer un dossier portable des systemes
//! qui lui manquent (`maj::completer_le_portable`) ; dire ou est le logiciel et le deplacer (`deplacement`).
//!
//! L'INSTALLATION D'UNE ROUTE : celle de la compagnie nommee (`--racine`), sinon celle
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
use crate::catalogue::{Acte, Ecran, Fiche, Place, Refus, FORME, ILLISIBLE, MANQUE, OPERATION};
use crate::catalogue::Route;
use crate::catalogue::Affiche;
use crate::ecran::{AOuvrir, ApresLeGeste, ClicDeLaTuile, EcranRendu, LectureDessous, TeteDeLaTuile, TuileDeLEcran};
use crate::imprevus::GesteDeRoute;
use crate::Encart;
use socle::ecran::EtatDEcran;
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
        rend: "compagnies (id, nom, lieu, chemin — le --racine de ses routes —, reelle, remise_a_zero, a_telecharger — une fictive livrée pas encore là : fictives-telecharger la pose —, couleur), bride, a_garder (au déblocage), phrase, phrases (une par compagnie), auteur (phrase, nom, adresse), et l'écran : ses tuiles (chacune son nom, son lieu, sa tête, le geste de son clic, ses gestes : couleur, remettre à zéro ; le « + », qui ouvre compagnie-a-ajouter)",
        refus: &[FORME, OPERATION, ILLISIBLE, DISQUE, ABSENT],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 80,
        ecran: Ecran::Rendu(Place::Accueil),
    },
    Fiche {
        route: Route::CompagnieAAjouter,
        geste: "Dire d'où vient la compagnie qu'on ajoute, et ce qui suit : son nom, ou le Drive.",
        charge: &ChargeAAjouter::CHARGE,
        exemple: r#"{"provenance":"neuve"}"#,
        rend: "apres (poser_l_ecran), phrase, et l'écran : la liste « D'où vient-elle ? » ; neuve ou d'un logiciel précédent, la case du nom et le geste compagnie-ajouter ; de son Drive, dessous : l'écran que rend drive-compagnies",
        refus: &[FORME, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 80,
        ecran: Ecran::Rendu(Place::AccueilAjouter),
    },
    Fiche {
        route: Route::CompagnieAjouter,
        geste: "Ajouter une compagnie : neuve, ou venant d'un logiciel précédent.",
        charge: &ChargeAjouter::CHARGE,
        exemple: r#"{"nom":"Les Tréteaux d'essai","venue":"neuve"}"#,
        rend: "apres (ouvrir), ouvrir (la compagnie, que la fenêtre ouvre), id, nom, chemin (le --racine de ses routes), phrase ; logiciel bridé : une compagnie fictive ajoutée",
        refus: &[MANQUE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 120,
        ecran: Ecran::Geste(Place::AccueilAjouter),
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
        ecran: Ecran::Geste(Place::Accueil),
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
        ecran: Ecran::Geste(Place::Accueil),
    },
    Fiche {
        route: Route::FictivesTelecharger,
        geste: "Télécharger une fictive livrée qui manque, et la poser.",
        charge: &ChargeFictive::CHARGE,
        exemple: r#"{"compagnie":"fictive:fictive-essai"}"#,
        rend: "phrase, fini (faux : elle se télécharge, relire la route dans relire_ms ; moteur route attend la fin), recus, attendus, progression ; finie, apres (ouvrir) et ouvrir (la compagnie, que la fenêtre ouvre)",
        refus: DE_LA_FICTIVE,
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 140,
        ecran: Ecran::Geste(Place::Accueil),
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
        ecran: Ecran::Geste(Place::AccueilLogiciel),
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
        ecran: Ecran::Geste(Place::AccueilLogiciel),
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
    /// L.ecran de l.accueil : ses tuiles.
    #[serde(flatten)]
    ecran: EcranDesTuiles,
}

/// Ce que rend `fictives-telecharger` : ou en est la fictive, et, finie, la compagnie que la fenetre ouvre.
#[derive(Debug, Serialize)]
struct Telechargee {
    #[serde(skip_serializing_if = "Option::is_none")]
    apres: Option<ApresLeGeste>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ouvrir: Option<IdDeCompagnie>,
    #[serde(flatten)]
    avancement: compagnie::maj::AvancementDesFictives,
}

impl Dite for Telechargee {
    fn phrase(&self) -> &Phrase {
        &self.avancement.phrase
    }
}

/// Ce que rend `compagnie-ajouter` : la compagnie, et le chemin que la fenetre ouvre.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ajoutee {
    phrase: Phrase,
    apres: ApresLeGeste,
    /// La compagnie, que la fenetre ouvre.
    ouvrir: IdDeCompagnie,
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

/// `compagnies-garder` sur l'installation `inst` : chaque compagnie nommee est gardee ou supprimee
/// (`suppression::repondre`) ; `lacher`, ce que la fenetre tient de chacune, une fois decide qu'elle s'en va, et un
/// echec a la lacher se dit pour elle seule. La fenetre la sert avec son `lacher`, `moteur route` sans rien a lacher.
pub fn garder_ou_supprimer(inst: &Path, c: ChargeGarder, lacher: &dyn Fn(&Path) -> R<()>) -> R<Rendu> {
    let poste = crate::coffre::Poste::de_ce_poste();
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

pub fn route(o: &Options, nom: Route, charge: &Charge) -> R<Rendu> {
    let inst = installation_nommee(o)?;
    match nom {
        Route::Compagnies => {
            let super::SansCharge {} = charge.lire()?;
            let compagnies: Liste = liste(&inst)?;
            en_json(compagnies)
        }
        Route::CompagnieAAjouter => {
            let c: ChargeAAjouter = charge.lire()?;
            en_json(a_ajouter(&inst, c.provenance)?)
        }
        Route::CompagnieAjouter => {
            let a: ChargeAjouter = charge.lire()?;
            let c = ajouter_venant(&inst, &a.nom, a.venue).map_err(|e| e.reclasser(Classe::Refuse))?;
            let phrase = if c.reelle {
                socle::phrase!("{} est ajoutée.", c.nom)
            } else {
                socle::phrase!("{} est ajoutée, en compagnie fictive : rien n'en part.", c.nom)
            };
            en_json(Ajoutee { phrase, apres: ApresLeGeste::Ouvrir, ouvrir: c.id.clone(), id: c.id, nom: c.nom, chemin: c.racine })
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
            // Finie, elle s'ouvre, comme une tuile.
            let ouvrir = a.fini.then(|| c.compagnie.clone());
            en_json(Telechargee { apres: ouvrir.is_some().then_some(ApresLeGeste::Ouvrir), ouvrir, avancement: a })
        }
        Route::CompagniesGarder => garder_ou_supprimer(&inst, charge.lire()?, &|_| Ok(())),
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
    let phrase = match &sans_catalogue {
        Some(quoi_faire) => socle::phrase!("{}", quoi_faire),
        None => socle::phrase!("{} compagnie(s), dont {} fictive(s).", cies.len(), cies.len() - reelles),
    };
    let phrases: Vec<Phrase> = cies
        .iter()
        .map(|c| socle::phrase!("{}{}", c.nom, if c.reelle { "" } else if c.a_telecharger { ", fictive, à télécharger" } else { ", fictive" }))
        .collect();
    let bride = compagnie::bridage::est_bride_de(inst);
    let ecran = ecran_des_tuiles(&cies, bride, sans_catalogue.as_deref());
    Ok(Liste { phrase, compagnies: cies, bride, a_garder, phrases, auteur: compagnie::auteur::auteur(), ecran })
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

// ------------------------------------------------------------------------------------------- les tuiles de l'accueil

/// CE QUE DESIGNE UN GESTE DE L'ACCUEIL : la compagnie d'une tuile, d'ou vient celle qu'on ajoute, ou rien.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLAccueil {
    Compagnie { compagnie: IdDeCompagnie },
    Provenance(ProvenanceChoisie),
    Venue { venue: Venue },
    Rien(crate::SansCharge),
}

/// Ce que la couleur d'une tuile montre d'abord : celle de sa compagnie (aucune : un autre geste).
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct CouleurMontree {
    #[serde(skip_serializing_if = "Option::is_none")]
    couleur: Option<CouleurDeCompagnie>,
}

/// L'ecran des tuiles, tel que `compagnies` le rend.
type EcranDesTuiles = EcranRendu<ChargeDeLAccueil, droit::fiche::CaseDeFiche, CouleurMontree, crate::SansCharge>;
type GesteDeLaTuile = GesteDeRoute<ChargeDeLAccueil, CouleurMontree, crate::SansCharge>;

const OUVRIR: Affiche = Affiche::new("Ouvrir");
const COULEUR: Affiche = Affiche::new("Couleur");
const REMETTRE_A_ZERO: Affiche = Affiche::new("Remettre à zéro");
const AJOUTER: Affiche = Affiche::new("Ajouter une compagnie");
/// Le bloc des compagnies fictives d'un logiciel debloque.
const FICTIVES: &str = "Compagnies fictives — pour essayer, rien ne part";

/// LA TUILE D'UNE COMPAGNIE `c` : son nom, son lieu, sa tete (sa couleur, ou rayee si elle est fictive ; son logo ou son
/// initiale), le geste de son clic (l'ouvrir ; une fictive livree pas encore la : la telecharger, puis l'ouvrir), et ce
/// que le moteur ouvre sur elle (la couleur d'une compagnie reelle ; remettre a zero une fictive livree), dans le bloc
/// `bloc`.
fn tuile_de(c: &Tuile, bloc: Option<&str>) -> TuileDeLEcran<ChargeDeLAccueil, CouleurMontree, crate::SansCharge> {
    let designe = || ChargeDeLAccueil::Compagnie { compagnie: c.id.clone() };
    let geste = |route: Route, libelle: Affiche| -> GesteDeLaTuile { GesteDeRoute::avec_cases(route, designe(), libelle, Vec::new(), CouleurMontree::default(), crate::SansCharge {}) };
    let clic = geste(if c.a_telecharger { Route::FictivesTelecharger } else { Route::CompagnieOuvrir }, OUVRIR);
    let mut gestes = Vec::new();
    if c.reelle {
        gestes.push(GesteDeRoute::avec_cases(Route::CompagnieCouleur, designe(), COULEUR, Vec::new(), CouleurMontree { couleur: Some(c.couleur.clone()) }, crate::SansCharge {}).en_couleur("couleur"));
    }
    if c.remise_a_zero {
        gestes.push(geste(Route::CompagnieRemettreAZero, REMETTRE_A_ZERO).disant(vec!["Tout ce qui a été fait dans cette compagnie fictive sera effacé : elle revient telle qu'elle est livrée.".to_string()]));
    }
    TuileDeLEcran {
        bloc: bloc.map(str::to_string),
        titre: c.nom.clone(),
        dit: [c.lieu.clone()].into_iter().filter(|l| !l.is_empty()).collect(),
        tete: TeteDeLaTuile::Compagnie {
            couleur: c.reelle.then(|| c.couleur.clone()),
            initiale: c.nom.chars().take(1).collect(),
            logo: c.logo.as_ref().map(|l| l.to_string_lossy().into_owned()),
        },
        clic: ClicDeLaTuile::Geste(clic),
        gestes,
    }
}

/// LA TUILE DU « + » : son clic ouvre « Ajouter une compagnie » (`compagnie-a-ajouter`).
fn tuile_ajouter() -> TuileDeLEcran<ChargeDeLAccueil, CouleurMontree, crate::SansCharge> {
    TuileDeLEcran {
        bloc: None,
        titre: AJOUTER.texte().to_string(),
        dit: Vec::new(),
        tete: TeteDeLaTuile::Ajouter,
        clic: ClicDeLaTuile::Ouvre(AOuvrir { dit: AJOUTER.texte().to_string(), route: Route::CompagnieAAjouter, charge: ChargeDeLAccueil::Rien(crate::SansCharge {}) }),
        gestes: Vec::new(),
    }
}

/// LES TUILES DE L'ACCUEIL, dans l'ordre ou il les montre : bride, toutes les compagnies, puis le « + » ; debloque, les
/// compagnies reelles, le « + », puis les fictives, repliees dans leur bloc.
fn ecran_des_tuiles(cies: &[Tuile], bride: bool, sans_catalogue: Option<&str>) -> EcranDesTuiles {
    let mut tuiles: Vec<_> = if bride { cies.iter().map(|c| tuile_de(c, None)).collect() } else { cies.iter().filter(|c| c.reelle).map(|c| tuile_de(c, None)).collect() };
    tuiles.push(tuile_ajouter());
    if !bride {
        tuiles.extend(cies.iter().filter(|c| !c.reelle).map(|c| tuile_de(c, Some(FICTIVES))));
    }
    // Un catalogue des fictives qui ne se lit pas ne ferme pas l'accueil : il le dit, et ce qu'il faut faire.
    let encarts = sans_catalogue.map(|p| Encart::de(EtatDEcran::AFaire, "Les compagnies fictives de cette version ne se lisent pas", p.to_string())).into_iter().collect();
    EcranRendu { encarts, tuiles, ..EcranRendu::vide() }
}

// ------------------------------------------------------------------------- ajouter une compagnie (le « + »)

/// D'OU VIENT LA COMPAGNIE QU'ON AJOUTE (« D'où vient-elle ? ») : creee ici, neuve ou d'un logiciel precedent (sa
/// `Venue`, que la compagnie garde), ou reprise de son Drive (`drive`), ou elle a sa venue a elle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Neuve,
    LogicielPrecedent,
    Drive,
}

impl socle::liste::ListeFermee for Provenance {
    const TOUTES: &'static [Provenance] = &[Provenance::Neuve, Provenance::LogicielPrecedent, Provenance::Drive];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            Provenance::Neuve => "Une compagnie neuve",
            Provenance::LogicielPrecedent => "D'un logiciel précédent",
            Provenance::Drive => "De mon Drive",
        })
    }
}

impl Provenance {
    /// La venue d'une compagnie creee ici ; reprise de son Drive, aucune : elle a la sienne.
    fn venue(self) -> Option<Venue> {
        match self {
            Provenance::Neuve => Some(Venue::Neuve),
            Provenance::LogicielPrecedent => Some(Venue::LogicielPrecedent),
            Provenance::Drive => None,
        }
    }
}

/// Ce que chaque provenance veut dire, dans le « i » de la liste.
const PROVENANCES_DITES: &str = "Une compagnie neuve : elle commence ses paies ici ; vous la configurez, puis vous engagez vos salariés. D'un logiciel précédent : vous faisiez vos paies ailleurs ; vous mettez dans un dossier ce que votre ancien logiciel vous a laissé (bulletins, déclarations), et PuppetPaie se paramètre avec. De mon Drive : PuppetPaie l'a sauvegardée dans votre Drive ; elle revient sur ce poste, telle qu'elle y est.";

charge! {
    /// La charge de `compagnie-a-ajouter` : d'ou vient la compagnie, pas encore dit.
    #[derive(Debug)]
    struct ChargeAAjouter {
        provenance: Option<Provenance> = dit("D'où vient-elle ?", "neuve, d'un logiciel précédent, ou de son Drive ; absente : pas encore dite"),
    }
}

/// Ce que la liste « D'où vient-elle ? » montre d'abord : la provenance dite (aucune : pas encore).
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ProvenanceChoisie {
    #[serde(skip_serializing_if = "Option::is_none")]
    provenance: Option<Provenance>,
}

/// Ce que la liste « D'où vient-elle ? » offre.
#[derive(Debug, Clone, Serialize)]
struct ChoixDeLaProvenance {
    provenance: Vec<crate::ouverture::Choix>,
}

/// Ce que rend `compagnie-a-ajouter` : l'ecran « Ajouter une compagnie », qui se pose.
#[derive(Debug, Serialize)]
struct AAjouter {
    phrase: Phrase,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLAccueil, &'static str, ProvenanceChoisie, ChoixDeLaProvenance>,
}

impl Dite for AAjouter {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

const D_OU_VIENT_ELLE: Affiche = Affiche::new("D'où vient-elle ?");
const CREER_ET_OUVRIR: Affiche = Affiche::new("Créer et ouvrir");

/// « AJOUTER UNE COMPAGNIE » (`compagnie-a-ajouter`) dans l'installation `inst` : la liste « D'où vient-elle ? », que
/// choisir relit ; dite neuve ou d'un logiciel precedent, son nom et le geste qui la cree et l'ouvre ; de son Drive,
/// l'ecran du Drive pose dessous (`drive-compagnies`). Logiciel bride, ce qu'on y ajoute est une compagnie de la demo.
fn a_ajouter(inst: &Path, provenance: Option<Provenance>) -> R<AAjouter> {
    use socle::liste::ListeFermee;
    let choix = Provenance::TOUTES.iter().map(|p| Ok(crate::ouverture::Choix::de(p.code()?, p.libelle()?))).collect::<R<Vec<_>>>()?;
    let liste = GesteDeRoute::avec_cases(Route::CompagnieAAjouter, ChargeDeLAccueil::Provenance(ProvenanceChoisie::default()), D_OU_VIENT_ELLE, Vec::new(), ProvenanceChoisie { provenance }, ChoixDeLaProvenance { provenance: choix })
        .en_liste("provenance")
        .disant_de("provenance", PROVENANCES_DITES.to_string());
    let mut encarts = Vec::new();
    if compagnie::bridage::est_bride_de(inst) {
        encarts.push(Encart::de(EtatDEcran::Information, "Logiciel en démo", "Vous pouvez ajouter votre compagnie et regarder le logiciel avec vos vraies données : c'est la démo, rien ne part vers les organismes."));
    }
    let mut ecran = EcranRendu { encarts, gestes: vec![liste], ..EcranRendu::vide() };
    match provenance.map(|p| (p, p.venue())) {
        None => {}
        Some((_, Some(venue))) => {
            ecran.cases = vec![crate::fiches::CaseDeLaFiche::de_son_libelle("nom", "Nom de la compagnie".to_string(), crate::catalogue::Forme::Texte, None)];
            ecran.enregistrer = Some(crate::ecran::EnregistrerLEcran::a_plat(Route::CompagnieAjouter, ChargeDeLAccueil::Venue { venue }, CREER_ET_OUVRIR));
        }
        Some((_, None)) => ecran.dessous = Some(LectureDessous { route: Route::DriveCompagnies, charge: ChargeDeLAccueil::Rien(crate::SansCharge {}) }),
    }
    let phrase = match provenance {
        None => socle::phrase!("D'où vient la compagnie ?"),
        Some(Provenance::Drive) => socle::phrase!("Reprendre une compagnie de votre Drive."),
        Some(_) => socle::phrase!("Son nom, puis « Créer et ouvrir »."),
    };
    Ok(AAjouter { phrase, apres: ApresLeGeste::PoserLEcran, ecran })
}
