//! OU EST LE LOGICIEL, ET LE DEPLACER, A L'ACCUEIL (`compagnie::deplacement`) : la boite « Le logiciel sur ce
//! poste », au pied (`logiciel-ou`, `Place::AccueilLogiciel`), dit ou sont le logiciel et ses compagnies, avec le geste qui
//! les deplace (`logiciel-deplacer`, sa charge : le dossier) ; l'accueil ne dit que ce qui demande quelque chose (`a_dire`). Rien ne se deplace d'office. Une ancienne installation, cachee dans le
//! dossier de l'utilisateur, voit en plus ce qu'il en est et le geste « Ranger dans Documents ». Ce que le dernier
//! deplacement est devenu (ou ce qui l'a empeche) se redit en encart ; illisible, l'encart le dit, et la lecture repond
//! quand meme. Les dossiers se disent dans les lignes du rang, jamais dans une phrase (un nom de dossier n'est pas fait
//! pour une phrase : `affiche::defaut`). Un deplacement EN COURS : la lecture repond pendant qu'il dure (la porte des
//! routes la laisse passer, `commande_et_route`) et dit ou il en est, sans offrir de geste. Un deplacement DEMANDE qui
//! attend (pose en ligne de commande, il part au prochain lancement) se dit, et s'annule par le meme geste, vers le
//! dossier ou le logiciel est deja (« deja la » efface la demande, sans rien exiger). A cote, sans mot de passe :
//! ajouter les systemes qui manquent (`portable-completer`, `compagnie::maj::completer_le_portable`).
//!
//! LE MEME DISQUE SEULEMENT ; POUR UNE CLE USB, RENDRE PORTABLE (Leandre, 25/11/2026). Le deplacement ne va que sur le
//! disque ou est le logiciel ; a cote, le geste « Rendre portable » (`logiciel-rendre-portable`) pose le marqueur dans
//! le dossier du logiciel (`compagnie::coffre::rendre_portable`) : la personne copie ensuite elle-meme
//! le dossier sur la cle, et n'efface l'ancien qu'une fois la copie reussie. Deja portable, le geste n'est pas offert.
//!
//! DEPLACER SE PROUVE COMME UN ACTE REEL : le mot de passe du logiciel, tape par une personne au moment du geste (dans
//! la page, la boite du mot de passe ; par `moteur route`, le moteur le demande lui-meme a un humain, ou refuse). Celui
//! d'une compagnie reelle du poste, la premiere des tuiles qui en a un (`qui_prouve`) : il n'y a pas de mot de passe de
//! l'installation ; un coffre illisible passe la main a la suivante. Aucune n'en a : rien ne le prouve, le geste n'est
//! pas offert et la route refuse. LA DEMANDE DU MOT DE PASSE NOMME LE DOSSIER, en mots, et dit, sous OneDrive, ce qui
//! partirait dans le nuage (`geste_vers`) : celle de « Ranger dans Documents », et celle que le moteur pose lui-meme
//! (`moteur route`) ; celle de « Changer de dossier », rendue avant que le dossier soit saisi, renvoie a la boite.
//!
//! ONEDRIVE se dit AVANT de partir (la fenetre se ferme des que le deplacement part) : un dossier qu'il synchronise est
//! refuse tant que la charge ne dit pas qu'on le sait (`onedrive`, une case que la boite ne montre que si OneDrive
//! synchronise un dossier du poste). « Ranger dans Documents » le dit dans sa boite, et sa charge le porte.

use std::path::{Path, PathBuf};

use serde::Serialize;

use compagnie::coffre::Coffre;
use compagnie::deplacement::{dernier_ici, dit, racines_onedrive, ranger_dans_les_documents, synchronise_par_onedrive, Dernier, Issue, Verdict, AVERTIR_ONEDRIVE};
use compagnie::installation::IdDeCompagnie;
use socle::echec::{erreur, refus, Classe, R};
use socle::ecran::EtatDEcran;
use socle::secret::Secret;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Refus, Route, OPERATION};
use crate::declaration::{charge, dit as legende};
use crate::ecran::{DossierDuRang, EcranEnBoite, EcranRendu, OuEstLeDossier, RangDeLEcran};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::imprevus::{GesteDeRoute, QuestionDuDossier};
use crate::{Encart, SansCharge};

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::LogicielOu,
        geste: "Dire où sont le logiciel et ses compagnies, et le geste qui les déplace.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase, encarts (un déplacement en cours ou demandé ; le dernier ; une ancienne installation, cachée), la boîte (titre, fermer), rangs : où il est (le dossier du rang, et le bouton qui l'ouvre ; les dossiers que OneDrive synchronise), puis un par geste : le déplacer, annuler la demande, le rendre portable, lui ajouter les systèmes qui manquent",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 200,
        ecran: Ecran::Boite(Place::AccueilLogiciel),
    },
    Fiche {
        route: Route::LogicielDeplacer,
        geste: "Déplacer le logiciel et ses compagnies, avec le mot de passe du logiciel.",
        charge: &ChargeDeplacer::CHARGE,
        exemple: r#"{"dossier":"D:\\PuppetPaie"}"#,
        rend: "phrase, dossier (où il est), vers (où il va) ; la fenêtre ouverte se ferme, et se rouvre au nouvel endroit",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel d'une compagnie de ce poste, tapé par un humain ; rien n'a changé" },
            Refus { classe: Classe::Refuse, corriger: "un dossier neuf ou vide, dit en entier, sur le même disque, où l'on écrit, hors de OneDrive ou en le sachant ; pour une clé USB, rendre le logiciel portable puis copier son dossier soi-même ; rien n'a changé" },
        ],
        acte: Acte::Engage,
        phrase: 400,
        ecran: Ecran::Geste(Place::AccueilLogiciel),
    },
    Fiche {
        route: Route::LogicielRendrePortable,
        geste: "Rendre le logiciel portable, pour le copier sur une clé USB.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase (ce qu'il reste à faire : copier soi-même le dossier sur une clé USB), dossier",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel d'une compagnie de ce poste, tapé par un humain ; rien n'a changé" },
            Refus { classe: Classe::Refuse, corriger: "le dossier du logiciel ne s'écrit pas ; rien n'a changé" },
        ],
        acte: Acte::Engage,
        phrase: 400,
        ecran: Ecran::Geste(Place::AccueilLogiciel),
    },
    Fiche {
        route: Route::PortableCompleter,
        geste: "Ajouter au dossier les systèmes qui lui manquent (Windows, Linux, macOS).",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ajoutes, absents (les systèmes que la version n'a pas), version, portable, phrase",
        refus: &[Refus { classe: Classe::Refuse, corriger: "le réseau, la mise à jour en attente, ou ce que la phrase dit ; rien n'est posé" }],
        acte: Acte::Ecrit,
        phrase: 140,
        // Un geste de « Le logiciel sur ce poste », a cote de « Rendre portable » (`deplacement`, `logiciel-ou`).
        ecran: Ecran::Geste(Place::AccueilLogiciel),
    },
    Fiche {
        route: Route::PortableRetirer,
        geste: "Retirer du dossier les systèmes autres que celui de cet ordinateur.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "retires, reste (le système de cet ordinateur), phrase",
        refus: &[Refus { classe: Classe::Refuse, corriger: "ce dossier n'est pas une installation, le programme de cet ordinateur n'y est pas, ou une mise à jour attend : redémarrer, puis recommencer ; rien n'est retiré" }, OPERATION],
        acte: Acte::Ecrit,
        phrase: 140,
        // Un geste de « Le logiciel sur ce poste », a la place de celui qui ajoute les systemes quand aucun ne manque.
        ecran: Ecran::Geste(Place::AccueilLogiciel),
    },
];

/// La boite, et ce qui l'ouvre au pied de l'accueil.
pub(super) const TITRE: &str = "Le logiciel sur ce poste";
const CHANGER: Affiche = Affiche::new("Changer de dossier");
/// Le rang qui sort le logiciel d'un dossier cache de Windows.
const HORS_DU_DOSSIER_CACHE: &str = "Le sortir de son dossier caché";
const RANGER: Affiche = Affiche::new("Ranger dans Documents");
const ANNULER: Affiche = Affiche::new("Annuler le déplacement demandé");
const PORTABLE: Affiche = Affiche::new("Rendre portable");
/// Le geste qui ajoute les systemes qui manquent, et le bouton de la boite qui le confirme.
const AJOUTER: Affiche = Affiche::new("Ajouter");
/// Ce que la boite de ce geste dit avant de partir.
const COMPLETER_DIT: &str = "Le logiciel télécharge les programmes des systèmes qui manquent, pour la version installée : ce dossier s'ouvre alors aussi sous Windows, Linux et macOS. Rien d'autre ne change.";
/// Le geste qui retire les systemes autres que celui de cet ordinateur, quand aucun ne manque, et le bouton de la boite qui
/// le confirme.
const RETIRER: Affiche = Affiche::new("Retirer");
/// Le bouton de la boite qui confirme « Changer de dossier ».
const DEPLACER: Affiche = Affiche::new("Déplacer");
/// La question qui confirme le dossier choisi pour « Changer de dossier ».
const DEPLACER_DANS: QuestionDuDossier = QuestionDuDossier::de("Déplacer PuppetPaie dans {} ?");
/// Le bouton qui ouvre le dossier du logiciel dans l'explorateur.
const OUVRIR_LE_DOSSIER: &str = "Ouvrir le dossier";
/// Le geste, tel que la demande du mot de passe le dit.
const GESTE_PORTABLE: &str = "rendre le logiciel portable";
/// Ce qu'il reste a faire une fois le logiciel portable : la copie, a la main.
const COPIER_SOI_MEME: &str = "Copiez son dossier sur une clé USB, vérifiez que la copie a réussi, et seulement alors supprimez l'ancien.";
/// Le geste, tel que la demande du mot de passe le dit, quand le dossier se saisit dans la meme boite.
const GESTE_DEPLACER: &str = "déplacer le logiciel et ses compagnies dans le dossier saisi dans la boîte";
/// Aucune compagnie du poste n'a de mot de passe du logiciel.
const SANS_MOT_DE_PASSE: &str = "Aucune compagnie de ce poste n'a de mot de passe du logiciel : rien ne prouve qu'une personne fait ce geste. Rien n'a changé.";

charge! {
    motdepasse = legende("Mot de passe du logiciel", "celui d'une compagnie de ce poste, tapé dans la page ; par moteur route, le moteur le demande lui-même à un humain");
    /// La charge de `logiciel-deplacer` : le dossier ou le logiciel va, et, sous OneDrive, qu'on le sait.
    #[derive(Debug, Clone, Serialize)]
    pub struct ChargeDeplacer {
        pub dossier: PathBuf = legende("Nouveau dossier", "le dossier où le logiciel et ses compagnies vont, dit en entier depuis son disque : neuf, ou vide").dossier(),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub onedrive: Option<bool> = legende("Je sais que OneDrive le synchronise", "vrai : le dossier est synchronisé par OneDrive, et on l'y met en le sachant ; sans cela, un tel dossier est refusé"),
    }
}

/// CE QU'UN GESTE DE CET ECRAN PORTE : rien (les cases se saisissent dans sa boite), ou le dossier des Documents ou
/// ranger une ancienne installation ; et ce que ses cases montrent d'abord : rien, ou le dossier ou est le logiciel.
///
/// Geste de la boîte « Le logiciel sur ce poste » : la charge de sa route : le dossier à saisir, ou celui des Documents.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum VersLeDossier {
    ASaisir(SansCharge),
    Dit(ChargeDeplacer),
}

/// Ce que rend `logiciel-ou`.
#[derive(Debug, Serialize)]
struct OuEstLeLogiciel {
    phrase: Phrase,
    #[serde(flatten)]
    boite: EcranEnBoite<EcranDuLogiciel>,
}

type EcranDuLogiciel = EcranRendu<VersLeDossier, droit::fiche::CaseDeFiche, VersLeDossier>;
type GesteDuLogiciel = GesteDeRoute<VersLeDossier, VersLeDossier, SansCharge>;
type RangDuLogiciel = RangDeLEcran<VersLeDossier, VersLeDossier, SansCharge>;

impl OuEstLeLogiciel {
    fn de(phrase: Phrase, ecran: EcranDuLogiciel) -> OuEstLeLogiciel {
        OuEstLeLogiciel { phrase, boite: EcranEnBoite { titre: TITRE.to_string(), fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran } }
    }
}

/// Ce que rend `logiciel-deplacer`.
#[derive(Debug, Serialize)]
struct Deplacement {
    phrase: Phrase,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: PathBuf,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin", skip_serializing_if = "Option::is_none")]
    vers: Option<PathBuf>,
}

/// Ce que rend `logiciel-rendre-portable`.
///
/// Ce que rend « rendre le logiciel portable » : sa phrase : ce qu'il reste à faire, copier soi-même le dossier ; le
/// dossier.
#[derive(Debug, Serialize)]
struct LogicielPortable {
    phrase: Phrase,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: PathBuf,
}

impl Dite for LogicielPortable {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for OuEstLeLogiciel {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Deplacement {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Une route de ce module, sur l'installation `inst`.
pub fn route(inst: &Path, nom: Route, charge: &Charge) -> R<Rendu> {
    match nom {
        Route::LogicielOu => {
            let SansCharge {} = charge.lire()?;
            // Tant que les conditions d'utilisation attendent, l'accueil ne montre qu'elles (`super::conditions`).
            if !super::conditions::acceptees(inst) {
                return en_json(OuEstLeLogiciel::de(Phrase::fixe("Les conditions d'utilisation s'acceptent d'abord."), EcranRendu::vide()));
            }
            en_json(ou_est(inst))
        }
        Route::LogicielDeplacer => deplacer(inst, charge.lire()?, charge.mot_de_passe()),
        Route::LogicielRendrePortable => {
            let SansCharge {} = charge.lire()?;
            rendre_portable(inst, charge.mot_de_passe())
        }
        Route::PortableCompleter => {
            let SansCharge {} = charge.lire()?;
            let cles = compagnie::maj::cles_de_l_editeur();
            let complete: compagnie::maj::PortableComplete = compagnie::maj::completer_le_portable(&inst, &cles).map_err(|e| e.reclasser(Classe::Refuse))?;
            en_json(complete)
        }
        Route::PortableRetirer => {
            let SansCharge {} = charge.lire()?;
            let retires: compagnie::maj::AutresSystemesRetires = compagnie::maj::retirer_les_autres_systemes(&inst)?;
            en_json(retires)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// LA COMPAGNIE DONT LE MOT DE PASSE PROUVE qu'une personne deplace le logiciel : la premiere compagnie reelle de
/// l'installation `inst`, dans l'ordre des tuiles, dont le coffre a un mot de passe du logiciel ; aucune : `None`.
fn qui_prouve(inst: &Path) -> R<Option<PathBuf>> {
    // Un coffre qui ne se lit pas ne fait pas disparaitre le geste : la compagnie suivante sert. Aucune ne sert, et un
    // coffre ne se lisait pas : son refus.
    let mut illisible = None;
    for (id, r) in compagnie::installation::compagnies(inst, |_| true)? {
        let reelle = match id {
            IdDeCompagnie::Fictive(_) => false,
            IdDeCompagnie::Reelle => r.join(socle::fichiers::CONFIG).is_dir(),
            IdDeCompagnie::Cie(_) => true,
        };
        if !reelle {
            continue;
        }
        match Coffre::du_poste(&r).ouverture_exigee() {
            Ok(true) => return Ok(Some(r)),
            Ok(false) => {}
            Err(e) => {
                illisible.get_or_insert(e);
            }
        }
    }
    match illisible {
        Some(e) => Err(e),
        None => Ok(None),
    }
}

/// LE GESTE, tel que la demande du mot de passe le dit : le dossier ou le logiciel va (en mots), et, sous OneDrive, ce
/// qui partirait dans le nuage. Un dossier encore a saisir : le geste seul.
fn geste_vers(vers: Option<&Path>) -> String {
    match vers {
        None => GESTE_DEPLACER.to_string(),
        Some(v) => {
            let mut g = format!("déplacer le logiciel et ses compagnies dans : {}", dit(v));
            if synchronise_par_onedrive(v).is_some() {
                g.push_str(". OneDrive synchronise ce dossier : le coffre du logiciel, les paies et les numéros de sécurité sociale partiront dans le nuage de Microsoft");
            }
            g
        }
    }
}

/// LA PREUVE du `geste` (le deplacer vers un dossier, `geste_vers` ; le rendre portable) : le mot de passe que la page a
/// fait taper (`mdp`), sinon le moteur le demande lui-meme a un humain, en disant le geste ; verifie sur le coffre de la
/// compagnie qui prouve (`qui_prouve`).
fn prouver(inst: &Path, geste: &str, mdp: Option<&Secret>) -> R<()> {
    let Some(racine) = qui_prouve(inst)? else { return Err(erreur(Classe::PreuveInsuffisante, SANS_MOT_DE_PASSE)) };
    let demande = crate::coffre::demande(&racine, geste)?;
    let tape = match mdp.filter(|m| !m.devoiler().is_empty()) {
        Some(m) => m.clone(),
        None => compagnie::demande::mot_de_passe_de_l_acte(&racine, &demande)
            .map_err(|e| e.reformuler(|p| format!("{} Rien n'a changé.", p)).reclasser(Classe::PreuveInsuffisante))?,
    };
    if !Coffre::du_poste(&racine).verifier_ouverture(&tape)? {
        return Err(erreur(Classe::PreuveInsuffisante, demande.refus("Rien n'a changé.")));
    }
    Ok(())
}

/// `logiciel-ou` : ou est le logiciel, ce que le dernier deplacement est devenu, et ses gestes (le deplacer, le rendre
/// portable, lui ajouter les systemes qui manquent). Ce qui
/// ne se lit pas se dit en encart : regarder n'est jamais refuse.
fn ou_est(inst: &Path) -> OuEstLeLogiciel {
    // DANS LE NAVIGATEUR (la demo), le logiciel n'a ni dossier sur un poste, ni cle USB, ni systemes a ajouter : l'ecran
    // ne montre rien (Leandre, 17/12/2026 : « retire-les de la démo »).
    if cfg!(target_os = "wasi") {
        return OuEstLeLogiciel::de(Phrase::fixe("Dans la démo, le logiciel vit dans le navigateur."), EcranRendu::vide());
    }
    let mut encarts = Vec::new();
    let mut dit_du_rang = Vec::new();
    match dernier_ici(inst) {
        Ok(Some(d)) => {
            encarts.push(encart_du_dernier(&d));
            dit_du_rang.push(d.phrase);
        }
        Ok(None) => {}
        Err(e) => encarts.push(Encart::de(EtatDEcran::Refuse, "Le dernier déplacement", e.phrase)),
    }
    // UN RANG PAR GESTE : ce qu'il fait, et son bouton.
    let mut rangs: Vec<RangDuLogiciel> = Vec::new();
    let rang = |titre: &str, dit: String, geste: GesteDuLogiciel| RangDeLEcran { gestes: vec![geste], ..RangDeLEcran::dit(titre.to_string(), vec![dit]) };
    // UN DEPLACEMENT EN COURS : la lecture repond, dit ou il en est et quoi faire ; aucun geste ne s'offre avant sa fin.
    let en_cours = compagnie::deplacement::en_cours_dit(inst);
    if let Some((phrase, lignes)) = &en_cours {
        encarts.push(encart_en_cours(phrase));
        dit_du_rang.extend(lignes.iter().cloned());
    }
    // UNE DEMANDE QUI ATTEND (posee en ligne de commande) : elle partira au prochain lancement ; elle s'annule (le meme
    // geste, vers le dossier ou le logiciel est deja : rien n'est exige).
    let attend = en_cours.is_none() && compagnie::deplacement::une_demande_attend(inst);
    if attend {
        let vers = match compagnie::deplacement::demande_posee(inst) {
            Ok(Some(vers)) => format!("Il va dans : {}.", dit(&vers)),
            Ok(None) => "Son dossier n'est pas dit.".to_string(),
            Err(e) => format!("Sa demande ne se lit pas : {}", e.phrase),
        };
        encarts.push(encart_de_la_demande());
        let annuler = ChargeDeplacer { dossier: inst.to_path_buf(), onedrive: None };
        let annuler = GesteDeRoute::avec_cases(Route::LogicielDeplacer, VersLeDossier::Dit(annuler), ANNULER, Vec::new(), VersLeDossier::ASaisir(SansCharge {}), SansCharge {}).principal();
        rangs.push(rang("Le déplacement demandé", vers, annuler));
    }
    // LES SYSTEMES, a cote de « Rendre portable », sans mot de passe : quand il en manque, les ajouter
    // (`portable-completer`, il ne fait que recevoir les programmes de la version installee) ; quand aucun ne manque, le
    // meme bouton retire les autres que celui de cet ordinateur (`portable-retirer`). Aucun geste ne s'offre pendant un
    // deplacement.
    let completer = en_cours.is_none().then(|| match compagnie::maj::systemes_manquants(inst).is_empty() {
        false => rang(
            "L'ouvrir aussi sous Windows, Linux et macOS",
            "Ajoute dans son dossier les systèmes qui manquent.".to_string(),
            GesteDeRoute::avec_cases(Route::PortableCompleter, VersLeDossier::ASaisir(SansCharge {}), AJOUTER, Vec::new(), VersLeDossier::ASaisir(SansCharge {}), SansCharge {}).disant(vec![COMPLETER_DIT.to_string()]).secondaire(),
        ),
        true => rang(
            "Retirer les autres systèmes",
            format!("Son dossier ne garde que {}.", compagnie::maj::Systeme::DE_CE_PROGRAMME.lu()),
            GesteDeRoute::avec_cases(Route::PortableRetirer, VersLeDossier::ASaisir(SansCharge {}), RETIRER, Vec::new(), VersLeDossier::ASaisir(SansCharge {}), SansCharge {}).disant(vec![format!("Le logiciel retire les programmes des autres systèmes : ce dossier ne s'ouvrira plus que sous {}. Rien d'autre ne change.", compagnie::maj::Systeme::DE_CE_PROGRAMME.lu())]).secondaire(),
        ),
    });
    let portable = inst.join(compagnie::coffre::MARQUEUR_PORTABLE).is_file();
    if portable {
        dit_du_rang.push(format!("Il est portable. {}", COPIER_SOI_MEME));
    }
    if en_cours.is_none() {
        let onedrive = racines_onedrive();
        dit_du_rang.extend(onedrive.iter().map(|r| format!("OneDrive synchronise : {}.", dit(r))));
        match qui_prouve(inst) {
            Ok(Some(qui)) => {
                let demande = match crate::coffre::demande(&qui, &geste_vers(None)) {
                    Ok(d) => d,
                    Err(e) => {
                        encarts.push(Encart::de(EtatDEcran::Refuse, "Le déplacer", e.phrase));
                        rangs.extend(completer);
                        return rendre(inst, encarts, dit_du_rang, rangs);
                    }
                };
                // Ce que la boite dit avant de partir : ce qui se passe, et ce que OneDrive ferait du dossier.
                let mut phrases = vec!["Le logiciel se ferme, s'y déplace avec ses compagnies, puis se rouvre là.".to_string()];
                let mut cases = vec!["dossier"];
                // La case montre d'abord le dossier ou il est : le selecteur du systeme s'y ouvre.
                let ici = VersLeDossier::Dit(ChargeDeplacer { dossier: inst.to_path_buf(), onedrive: None });
                if !onedrive.is_empty() {
                    phrases.push(format!("{} Un tel dossier ne se choisit qu'en le sachant.", AVERTIR_ONEDRIVE));
                    cases.push("onedrive");
                }
                let changer = GesteDeRoute::avec_cases(Route::LogicielDeplacer, VersLeDossier::ASaisir(SansCharge {}), CHANGER, cases, ici, SansCharge {})
                    .disant(phrases)
                    .exigeant(Some(demande.clone()))
                    .confirmant_le_dossier(DEPLACER_DANS)
                    .parti_par(DEPLACER);
                let documents = ranger_dans_les_documents(inst);
                // Le geste principal, un seul : annuler la demande qui attend, sinon sortir d'un dossier cache, sinon le deplacer.
                let changer = if attend || matches!(documents, Ok(Some(_))) { changer.secondaire() } else { changer.principal() };
                rangs.push(rang("Le changer d'endroit", "Il s'y déplace avec toutes ses compagnies, puis se rouvre.".to_string(), changer));
                // RENDRE PORTABLE, a cote : pour emporter le logiciel sur une cle USB, que la personne copie elle-meme.
                // Deja portable : le geste n'est pas offert.
                if !portable {
                    match crate::coffre::demande(&qui, GESTE_PORTABLE) {
                        Ok(d) => {
                            let phrases = vec![format!("Le dossier du logiciel s'ouvre alors aussi sur un autre ordinateur, chaque compagnie avec son mot de passe. Ensuite : {}", COPIER_SOI_MEME)];
                            let geste = GesteDeRoute::avec_cases(Route::LogicielRendrePortable, VersLeDossier::ASaisir(SansCharge {}), PORTABLE, Vec::new(), VersLeDossier::ASaisir(SansCharge {}), SansCharge {}).disant(phrases).exigeant(Some(d)).secondaire();
                            rangs.push(rang("L'emporter sur une clé USB", "Il s'ouvre alors aussi sur un autre ordinateur.".to_string(), geste));
                        }
                        Err(e) => encarts.push(Encart::de(EtatDEcran::Refuse, "Le rendre portable", e.phrase)),
                    }
                }
                match documents {
                    Ok(Some(documents)) => {
                        encarts.push(encart_du_dossier_cache());
                        let ou = format!("Il va dans : {}, avec toutes ses compagnies.", dit(&documents));
                        let sous_onedrive = synchronise_par_onedrive(&documents).is_some();
                        let mut phrases = vec!["Le logiciel se ferme, va dans le dossier Documents avec ses compagnies, puis se rouvre là.".to_string()];
                        if sous_onedrive {
                            phrases.push(format!("{} Le dossier Documents de ce poste en est un.", AVERTIR_ONEDRIVE));
                        }
                        // La demande du mot de passe nomme les Documents, et ce que OneDrive en ferait.
                        let demande = crate::coffre::demande(&qui, &geste_vers(Some(&documents)));
                        let charge = ChargeDeplacer { dossier: documents, onedrive: sous_onedrive.then_some(true) };
                        match demande {
                            Ok(demande) => {
                                let ranger = GesteDeRoute::avec_cases(Route::LogicielDeplacer, VersLeDossier::Dit(charge), RANGER, Vec::new(), VersLeDossier::ASaisir(SansCharge {}), SansCharge {}).disant(phrases).exigeant(Some(demande));
                                match attend {
                                    true => rangs.push(rang(HORS_DU_DOSSIER_CACHE, ou, ranger.secondaire())),
                                    false => rangs.insert(0, rang(HORS_DU_DOSSIER_CACHE, ou, ranger.principal())),
                                }
                            }
                            Err(e) => encarts.push(Encart::de(EtatDEcran::Refuse, "Ranger dans Documents", e.phrase)),
                        }
                    }
                    Ok(None) => {}
                    Err(e) => encarts.push(Encart::de(EtatDEcran::Refuse, "Un dossier caché", format!("Le logiciel est dans un dossier caché, et le dossier Documents ne se lit pas : {}", e.phrase))),
                }
            }
            Ok(None) => dit_du_rang.push("Le déplacer ou le rendre portable demande le mot de passe du logiciel d'une compagnie de ce poste : aucune n'en a encore.".to_string()),
            Err(e) => encarts.push(Encart::de(EtatDEcran::Refuse, "Le déplacer", e.phrase)),
        }
    }
    rangs.extend(completer);
    rendre(inst, encarts, dit_du_rang, rangs)
}

fn encart_du_dernier(d: &Dernier) -> Encart {
    let (etat, phrase) = match d.issue {
        Issue::Deplace => (EtatDEcran::Fait, "Le logiciel est arrivé ici, avec ses compagnies."),
        Issue::Reste => (EtatDEcran::Refuse, "Le logiciel n'a pas été déplacé : il est resté entier à son ancien endroit."),
        Issue::Coupe => (EtatDEcran::Refuse, "Le déplacement s'est arrêté en route, et tout n'est pas revenu."),
    };
    Encart::de(etat, format!("Le dernier déplacement, le {}", socle::paris::ecrit::saisie::texte(d.quand)), phrase)
}

fn encart_en_cours(phrase: &str) -> Encart {
    Encart::de(EtatDEcran::AFaire, "Un déplacement en cours", phrase.to_string())
}

fn encart_de_la_demande() -> Encart {
    Encart::de(EtatDEcran::AFaire, "Un déplacement du logiciel est demandé", "Il partira au prochain lancement du logiciel.")
}

fn encart_du_dossier_cache() -> Encart {
    Encart::de(EtatDEcran::AFaire, "Un dossier caché", "Le logiciel est dans un dossier caché de Windows, que l'on ne retrouve pas dans l'explorateur. Il peut aller dans Documents, avec ses compagnies.")
}

/// CE QUE LE DOSSIER DU LOGICIEL DEMANDE, dit sur l'accueil meme, sa boite a un clic : un deplacement en cours ou demande,
/// un deplacement arrete en route, un dossier cache qu'une compagnie peut faire quitter. Un deplacement manque, le logiciel
/// reste entier, ne se dit que le jour meme : rien n'est a faire. Le reste, et ce qui ne se lit pas, est dans la boite.
pub(super) fn a_dire(inst: &Path) -> Vec<Encart> {
    if cfg!(target_os = "wasi") {
        return Vec::new();
    }
    let mut encarts = Vec::new();
    if let Ok(Some(d)) = dernier_ici(inst) {
        let aujourd_hui = crate::fiches::aujourd_hui();
        if d.issue == Issue::Coupe || (d.issue == Issue::Reste && d.quand.jour_de_paris() == aujourd_hui) {
            encarts.push(encart_du_dernier(&d));
        }
    }
    if let Some((phrase, _)) = compagnie::deplacement::en_cours_dit(inst) {
        encarts.push(encart_en_cours(&phrase));
        return encarts;
    }
    if compagnie::deplacement::une_demande_attend(inst) {
        encarts.push(encart_de_la_demande());
    } else if matches!(ranger_dans_les_documents(inst), Ok(Some(_))) && matches!(qui_prouve(inst), Ok(Some(_))) {
        encarts.push(encart_du_dossier_cache());
    }
    encarts
}

/// La reponse de `logiciel-ou` : ses encarts, le rang qui dit ou il est, avec le bouton qui ouvre son dossier, puis ceux de
/// ses gestes.
fn rendre(inst: &Path, encarts: Vec<Encart>, dit_du_rang: Vec<String>, gestes: Vec<RangDuLogiciel>) -> OuEstLeLogiciel {
    let dossier = DossierDuRang { dit: dit(inst), ou: OuEstLeDossier::Poste { chemin: inst.to_path_buf() }, ouvrir: OUVRIR_LE_DOSSIER };
    let mut rangs = vec![RangDeLEcran { dossiers: vec![dossier], ..RangDeLEcran::dit("Où il est".to_string(), dit_du_rang) }];
    rangs.extend(gestes);
    OuEstLeLogiciel::de(Phrase::fixe("Le logiciel et ses compagnies : leur dossier sur ce poste, et le geste qui les déplace."), EcranRendu { encarts, rangs, ..EcranRendu::vide() })
}

/// `logiciel-deplacer` sur l'installation `inst` : verifie ; possible, un dossier sous OneDrive se refuse tant que la
/// charge ne dit pas qu'on le sait, puis le mot de passe se prouve, et la demande se pose
/// (`compagnie::deplacement::demander`). Deja la : rien ne change, rien n'est exige.
fn deplacer(inst: &Path, c: ChargeDeplacer, mdp: Option<&Secret>) -> R<Rendu> {
    let avant = |vers: &Path| -> R<()> {
        if synchronise_par_onedrive(vers).is_some() && c.onedrive != Some(true) {
            return Err(refus(format!("{} Pour l'y mettre quand même, dire « Je sais que OneDrive le synchronise ». Rien n'a changé.", AVERTIR_ONEDRIVE)));
        }
        prouver(inst, &geste_vers(Some(vers)), mdp)
    };
    let demandee = compagnie::deplacement::une_demande_attend(inst);
    let verdict = compagnie::deplacement::demander(inst, &c.dossier, avant).map_err(|e| match e.classe {
        Some(Classe::PreuveInsuffisante) => e,
        _ => e.reclasser(Classe::Refuse),
    })?;
    match verdict {
        Verdict::DejaLa => en_json(Deplacement {
            phrase: Phrase::fixe(match demandee {
                true => "Le déplacement demandé est annulé : le logiciel reste dans son dossier.",
                false => "Le logiciel est déjà dans ce dossier. Rien ne change.",
            }),
            dossier: inst.to_path_buf(),
            vers: None,
        }),
        Verdict::Possible(v) => en_json(Deplacement {
            phrase: Phrase::fixe("Le logiciel va dans le dossier demandé. Il se ferme, s'y déplace avec ses compagnies, puis se rouvre là ; s'il n'est pas ouvert, ce sera à son prochain lancement."),
            dossier: inst.to_path_buf(),
            vers: Some(v),
        }),
    }
}

/// `logiciel-rendre-portable` sur l'installation `inst` : deja portable, rien ne change et rien n'est exige ; sinon le
/// mot de passe se prouve, puis le marqueur se pose
/// (`compagnie::coffre::rendre_portable`). La phrase dit ce qu'il reste a faire a la main : la copie.
fn rendre_portable(inst: &Path, mdp: Option<&Secret>) -> R<Rendu> {
    let deja = inst.join(compagnie::coffre::MARQUEUR_PORTABLE).is_file();
    if !deja {
        prouver(inst, GESTE_PORTABLE, mdp)?;
    }
    let rendu = compagnie::coffre::rendre_portable(inst).map_err(|e| match e.classe {
        Some(Classe::PreuveInsuffisante) => e,
        _ => e.reclasser(Classe::Refuse),
    })?;
    let phrase = match rendu {
        true => socle::phrase!(
            "Le logiciel est portable. {} Sur un autre ordinateur, chaque compagnie s'y ouvre avec son mot de passe.",
            COPIER_SOI_MEME
        ),
        false => socle::phrase!("Le logiciel est déjà portable : rien ne change. {}", COPIER_SOI_MEME),
    };
    en_json(LogicielPortable { phrase, dossier: inst.to_path_buf() })
}
