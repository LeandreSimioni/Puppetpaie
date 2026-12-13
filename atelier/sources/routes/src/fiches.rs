//! Configuration › Employeur, Salariés, Spectacles : les fiches des salaries, des spectacles et de l'entreprise
//! (`fiche`, la fiche rendue telle qu'on la saisit : `rendue` ; `activer-fiche`, `enregistrer-fiche`, leur avertissement ; `supprimer-salarie`), leur demande par courriel
//! (`fiche-demander`, `fiches-relever`, `fiche-oublier-demande`), le taux AT/MP (`taux-atmp`), le regime de la taxe sur
//! les salaires, le cout de l'annee (`couts`), la sauvegarde et la suppression de la compagnie.
//!
//! Les refus portent leur classe (`Manque`, `MalFormee`, `Refuse`...), que la page releve.

use droit::fiche::Lue as _;
use std::path::Path;

use compagnie::preuve::{verifier_preuve, Preuve};
use crate::catalogue::{Acte, Affiche, Forme, Fiche, Refus, FORME, ILLISIBLE, MANQUE, OPERATION};
use crate::declaration::{charge, dit, ChampDuType, ChargeDuType, Legende, ParSaForme, ValeurDeLaCharge};
use crate::catalogue::Route;
use crate::documents::client_courriel;
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use compagnie::INTERFACE;
use declarations::champs::{self, FicheAJuger};
use droit::fiche::ChampsEntreprise;
use documents::fiche_questionnaire as fq;
use documents::fiche_questionnaire::CodeDeDemande;
use droit::contexte::{Contexte, IdSalarie, IdSpectacle};
use droit::fiche::{CodeEmploiFt, ChangementEntreprise, ChangementSalarie, ChangementSpectacle, FicheEntrepriseDatee, FicheSalarieDatee, FicheSpectacleDatee, CaseDeFiche, NomDeFiche, Piece};
use envois::courriel::Courriel;
use envois::courriel_lecture as lecture;
use envois::envoi::{self, Message};
use envois::journal;
use envois::ligne_d_envoi::{noter, par_courriel};
use envois::simulation_courriels::BoiteQuiRepond;
use socle::date::Jour;
use socle::mois::Annee;
use socle::echec::{erreur, Classe, Echec, R};
use socle::grandeurs::{Effectif, Montant};
use socle::ecriture::ecrire_json;
use socle::paris::{InstantOuJour, Moment};
use socle::html::html_echapper;
use socle::texte::{capitaliser, strip};

mod ecriture;
mod rendue;
pub(crate) use rendue::{case_a_redire, case_a_remplir, CaseARemplirVue, CaseDeLaFiche, HistoireDUneCase, ListesDuSalarie, PartieDeLaFiche};
pub(crate) use rendue::{valeur_en_mots, choix_de_la_case, metiers_d_une_fiche, pays_de_naissance, pays_de_nationalite};
pub(crate) use ecriture::{anomalies_enregistrees, avec_libelles, case_vide, comblee, ecrire_fiche, ecrire_fichier, inscrire_etablissements, inscrire_taux_atmp, lire_fichier, poser, poser_au, preparer, ChangementDit, Forcer, SorteDeFiche};

const NOM_FICHE: Legende = dit("Fiche", "la fiche ; seuls un salarié et un spectacle s'archivent");
const CLE_FICHE: Legende = dit("Clé", "la clé d'un salarié ou d'un spectacle ; absente pour une fiche neuve ou celle de l'employeur");

// Les charges de `fiche`, `enregistrer-fiche` et `activer-fiche`, champ par champ : chacune est une enumeration etiquetee
// par `nom` (`FicheARendre`, `ecriture::ChargeEnregistrer`, `ChargeActiver`), que `charge!` ne declare pas. La cle d'un
// salarie et celle d'un spectacle ont la meme forme : `IdSalarie` les dit.
const CHARGE_FICHE: ChargeDuType = ChargeDuType {
    champs: &[
        ChampDuType::du_type::<_, NomDeFiche>("nom", NOM_FICHE),
        ChampDuType::du_type::<_, Option<IdSalarie>>("cle", dit("Clé", "la clé d'un salarié ou d'un spectacle enregistré ; absente pour une fiche neuve ou celle de l'employeur")),
        ChampDuType::du_type::<_, Option<socle::forme::Liste>>("changements", dit("Cases saisies", "[{case, valeur}, …] : ce qui est saisi, posé sur la fiche enregistrée comme à l'écriture (une case non nommée garde sa valeur, null la vide) ; absents : la fiche telle qu'elle est enregistrée")),
        ChampDuType::du_type::<_, Option<Vec<CaseDeFiche>>>("changees", dit("Cases qui viennent de changer", "[case, …], de la plus ancienne à la plus récente : le métier qu'on vient de choisir remplit les cases qu'il décide, sauf celles changées après lui ; absentes : aucune").avancee()),
    ],
};
const CHARGE_ENREGISTRER: ChargeDuType = ChargeDuType {
    champs: &[
        ChampDuType::du_type::<_, NomDeFiche>("nom", NOM_FICHE),
        ChampDuType::du_type::<_, Option<IdSalarie>>("cle", CLE_FICHE),
        ChampDuType::du_type::<_, socle::forme::Liste>("changements", dit("Cases qui changent", "[{case, valeur}, …], au moins un, dans l'ordre, tout ou rien : chacun une case de la fiche (les cases que la route fiche rend : clé, forme, choix ; une case inconnue se refuse), null pour la vider (\"\" se refuse) ; une structure se donne entière ; une case non nommée garde sa valeur")),
        ChampDuType::du_type::<_, Option<bool>>("confirme", dit("Avertissement lu", "vrai : l'avertissement rendu (ce qui change) a été lu ; la fiche s'écrit")),
        ChampDuType::du_type::<_, Option<Jour>>("depuis", dit("Depuis le", "la date d'effet de ce qui change, AAAA-MM-JJ ; la date proposée sinon")),
        ChampDuType::du_type::<_, Option<String>>("note", dit("Pourquoi", "pourquoi cela change (correction, déménagement…)").avancee()),
        ChampDuType::du_type::<_, Option<bool>>("forcer", dit("Écrire malgré une erreur de forme", "vrai : écrire malgré une erreur de forme").avancee()),
    ],
};
const CHARGE_ACTIVER: ChargeDuType = ChargeDuType {
    champs: &[
        ChampDuType::du_type::<_, NomDeFiche>("nom", NOM_FICHE),
        ChampDuType::du_type::<_, IdSalarie>("cle", CLE_FICHE),
        ChampDuType::du_type::<_, bool>("actif", dit("Active", "vrai : réactiver ; faux : archiver")),
    ],
};
const LIE: Refus = Refus { classe: Classe::Refuse, corriger: "un salarié qu'un engagement, un imprévu, une pièce partie ou un contrat déposé lie ne se supprime pas : l'archiver, dans Configuration › Salariés ; rien n'est supprimé" };
pub(crate) const REFUSEE: Refus = Refus { classe: Classe::FicheRefusee, corriger: "les cases que les anomalies nomment ; forcer passe outre une erreur de forme seulement" };
const PREUVE: Refus = Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel, tapé par un humain ; rien n'est envoyé" };
const BOITE: Refus = Refus { classe: Classe::BoiteAbsente, corriger: "poser la boîte courriel (Configuration, Mots de passe)" };
const ETAT_REND: &str = "etat : ce que la page lit de la compagnie (la route etat), relu après l'écriture";

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Fiche,
        geste: "Dire une fiche telle qu'on la saisit : ses cases ouvertes et leurs fautes.",
        charge: &CHARGE_FICHE,
        exemple: r#"{"nom":"spectacle","changements":[{"case":"titre","valeur":"Les Bancs publics"}],"changees":["titre"]}"#,
        rend: "titre et sous_titre de l'en-tête, annuler (« Annuler » ramène à la liste), exporter (d'un salarié enregistré : où mènent ses documents), entete (l'écran de l'en-tête : encarts — une note ; d'un salarié neuf, la demande qui fait remplir sa fiche, ou ce qui lui manque, ou les demandes en cours d'envoi —, gestes — supprimer un salarié que rien ne lie, envoyer la demande, sous « Avancé » demander le taux, sauvegarder et supprimer la compagnie —, dessous — le coût de l'année et de la précédente, les droits d'un salarié) ; enregistrer (la route enregistrer-fiche et sa charge) ; erreurs_titre et erreurs_note (l'encart ; erreurs_titre null sans erreur) ; cases (les cases ouvertes, dans l'ordre : cle, bloc, libelle, forme, place, aide, valeur, prerempli, choix, parties, dit, renvoi, temps, anomalie) ; avance_ouvert (une case sous « Avancé » s'écarte du cas ordinaire) ; reecrites (les cases dont la route a récrit la saisie) ; historique (chaque case datée : libelle, valeurs en mots) ; phrase",
        refus: &[MANQUE, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        // Une liste de fiches l'ouvre a cote d'elle (`liste_des_fiches`, `ouvrir`) ; la page de sa place la pose.
        ecran: Ecran::Piece(Place::Fiches),
    },
    Fiche {
        route: Route::TaxeSurLesSalairesRegime,
        geste: "Dire le régime de la taxe sur les salaires d'après les réponses de la fiche.",
        charge: &ChargeTaxeSurLesSalaires::CHARGE,
        exemple: r#"{}"#,
        rend: "franchise (la question et ses plafonds), champs à montrer, consequence en clair, complet, due, part_taxee",
        refus: &[FORME, ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        // Aucun ecran ne l'appelle : la fiche de l'employeur pose ses cases, la ligne de commande lit le regime.
        ecran: Ecran::LectureAvancee,
    },
    Fiche {
        route: Route::EnregistrerFiche,
        geste: "Écrire une fiche (employeur, salarié, spectacle) ; ce qui change se date.",
        charge: &CHARGE_ENREGISTRER,
        exemple: r#"{"nom":"spectacle","changements":[{"case":"titre","valeur":"Les Bancs publics"},{"case":"numero_objet","valeur":"266Z00952012"}]}"#,
        rend: "une valeur existante change, ou un choix se confirme : avertissement (changements, metier : une case que le métier décide ; depuis proposé, pourquoi ; usage, la phrase à confirmer) et ses phrases, rien n'est écrit ; sinon : cle, ecrits (les champs changés), enregistre_a (vide si rien n'a changé), enregistre_dit (la note à montrer : l'heure de l'enregistrement, ou que rien n'a changé), phrase",
        refus: &[REFUSEE, OPERATION, MANQUE, FORME, ILLISIBLE],
        // La reponse a la demande d'une valeur qui ne se lit plus (`crate::redire`).
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Ecrit,
        phrase: 120,
        // La fiche rendue la nomme (`enregistrer`) : son « Enregistrer ».
        ecran: Ecran::Geste(Place::Fiches),
    },
    Fiche {
        route: Route::ActiverFiche,
        geste: "Archiver une fiche de salarié ou de spectacle, ou la réactiver.",
        charge: &CHARGE_ACTIVER,
        exemple: r#"{"nom":"spectacle","cle":"le-banc-des-menteurs","actif":true}"#,
        rend: ETAT_REND,
        refus: &[OPERATION, MANQUE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // Archiver ou reactiver une fiche : un geste de chaque ligne des listes de fiches (`liste_des_fiches`).
        ecran: Ecran::Geste(Place::Fiches),
    },
    Fiche {
        route: Route::SupprimerSalarie,
        geste: "Supprimer la fiche d'un salarié que rien ne lie encore à la compagnie.",
        charge: &ChargeSupprimerSalarie::CHARGE,
        exemple: r#"{"cle":"DUNCAN"}"#,
        rend: "phrase (le salarié supprimé, et la demande de fiche abandonnée avec lui s'il en attendait une), etat : ce que la page lit de la compagnie (la route etat), relu après l'écriture",
        refus: &[LIE, MANQUE, FORME, ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // La fiche d'un salarie que rien ne lie la rend en geste, dans son en-tete (`rendue::entete_du_salarie`).
        ecran: Ecran::Geste(Place::Fiches),
    },
    Fiche {
        route: Route::DemanderTaux,
        geste: "Demander le taux de PAS d'un salarié, quand il n'est pas parti avec sa DPAE.",
        charge: &ChargeDemanderTaux::CHARGE,
        exemple: r#"{"salarie":"FULLER","mode":"test"}"#,
        rend: "phrase : ce qu'est devenue la demande (partie, en test ou en réel ; non demandée, et pourquoi ; restée à faire, et pourquoi)",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel, tapé par un humain ; rien n'est parti" },
            MANQUE,
            FORME,
        ],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Engage,
        // Elle reprend le refus du depot et ce que le releve a a dire, tels qu'ils sont.
        phrase: 800,
        // La fiche d'un salarie enregistre la rend en geste, sous « Avancé » de son en-tete (`rendue::entete_du_salarie`).
        ecran: Ecran::GesteAvance(Place::Fiches),
    },
    Fiche {
        route: Route::FicheDemander,
        geste: "Demander à une personne, par courriel, de remplir sa fiche.",
        charge: &ChargeFicheDemander::CHARGE,
        exemple: r#"{"adresse":"isadora@exemple.invalid","prenom":"Isadora"}"#,
        rend: "code (celui de la demande), adresse",
        refus: &[PREUVE, BOITE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Engage,
        phrase: 0,
        // L'en-tete de la fiche d'un salarie neuf la rend en geste (`rendue::entete_du_salarie`).
        ecran: Ecran::Geste(Place::Fiches),
    },
    Fiche {
        route: Route::FichesRelever,
        geste: "Relever dans la boîte les fiches que les personnes ont remplies.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "attendues, recues (les fiches écrites), incidents",
        refus: &[BOITE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // Relever les fiches attendues : un geste de la liste des salaries (`liste_des_fiches`).
        ecran: Ecran::Geste(Place::Fiches),
    },
    Fiche {
        route: Route::FicheOublierDemande,
        geste: "Renoncer aux demandes de fiche restées sans réponse d'une personne.",
        charge: &ChargeOublier::CHARGE,
        exemple: r#"{"adresse":"isadora@exemple.invalid"}"#,
        rend: "phrase, adresse",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 360,
        // Ne plus attendre une fiche demandee : un geste de sa ligne, dans la liste des salaries (`liste_des_fiches`).
        ecran: Ecran::Geste(Place::Fiches),
    },
    Fiche {
        route: Route::TauxAtmp,
        geste: "Dire le taux AT/MP d'avant, en vigueur et à venir, et d'où ils viennent.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase du taux de l’année et, quand il manque, explication (ce qui manque et où le lire), avant, maintenant et a_venir (code, taux, date, provenance, phrase), le risque tel que l'arrêté l'écrit, la date proposée pour une ligne neuve, les codes que le socle connaît, les mêmes choses pour chaque autre établissement",
        refus: &[FORME, ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 60,
        // Aucun ecran ne l'appelle : la fiche de l'employeur dit le taux en une ligne, la ligne de commande lit le detail.
        ecran: Ecran::LectureAvancee,
    },
    Fiche {
        route: Route::Effectif,
        geste: "Dire l'effectif d'une année ; le poser quand l'Urssaf ne l'a pas renvoyé.",
        charge: &ChargeEffectif::CHARGE,
        exemple: r#"{"annee":2024,"valeur":6.5}"#,
        rend: "annee, valeur et d'où elle vient (l'Urssaf, la compagnie, la première embauche), a_dire (les années qui manquent pour payer cette année), phrase",
        refus: &[OPERATION, FORME, ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 300,
        // Sous « Avancé », d'ou l'effectif d'une annee se dit et se corrige toujours ; « Pour démarrer » (`pour-demarrer`,
        // `routes::rappels::ManqueVu`) la rend aussi, une case par annee sur la ligne qui demande l'effectif, que son
        // « Enregistrer » joue.
        ecran: Ecran::Auto(Place::Fiches, Affiche::new("Dire ou poser l'effectif")),
    },
    Fiche {
        route: Route::Couts,
        geste: "Dire le coût de l'année, spectacle par spectacle.",
        charge: &ChargeCouts::CHARGE,
        exemple: r#"{"annee":2026}"#,
        rend: "le coût de l'année, spectacle par spectacle et salarié par salarié, le total en tête ; pour un seul spectacle ou un seul salarié, l'écran que l'en-tête de sa fiche pose dessous : sa ligne de l'année, en encart (aucun : rien à dire)",
        refus: &[MANQUE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        // L'en-tete d'une fiche la pose dessous, pour sa seule ligne (`rendue::EnteteDeLaFiche`).
        ecran: Ecran::Piece(Place::Fiches),
    },
    Fiche {
        route: Route::SauvegardeMaintenant,
        geste: "Sauvegarder maintenant le dossier de la compagnie dans le Drive.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "apres (garder), sauvegarde (la dernière : quand, ce qui est parti), erreur (ce qui l'a empêchée), phrase ; ne refuse jamais",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // La fiche de l'employeur la rend en geste, sous « Avancé » de son en-tete, quand un Drive est lie.
        ecran: Ecran::GesteAvance(Place::Fiches),
    },
    Fiche {
        route: Route::CompagnieSupprimer,
        geste: "Supprimer la compagnie de ce poste : avertir, puis effacer tout son dossier.",
        charge: &crate::accueil::suppression::ChargeSupprimer::CHARGE,
        exemple: r#"{"confirme": true}"#,
        rend: "sans confirme : nom, genre (ajoutee ou reelle), avertissement, conservation et sauvegarde à proposer, ou la phrase qui dit pourquoi elle ne se supprime pas ; avec : supprimee, phrase, apres (rouvrir : la fenêtre revient à l'accueil)",
        refus: &[Refus { classe: Classe::Refuse, corriger: "ce que la phrase dit (une fictive livrée se remet à zéro, le mot de passe du logiciel refusé, un dossier tenu ouvert) ; rien n'est effacé" }],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // La fiche de l'employeur la rend en geste, sous « Avancé » de son en-tete, quand la compagnie se supprime.
        ecran: Ecran::GesteAvance(Place::Fiches),
    },
];
/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::Fiche => en_json(rendue::fiche(ctx, charge.lire()?)?),
        Route::TaxeSurLesSalairesRegime => en_json(taxe_sur_les_salaires_regime(ctx, charge.lire()?)?),
        Route::TauxAtmp => {
            let super::SansCharge {} = charge.lire()?;
            en_json(crate::atmp::route(ctx)?)
        }
        Route::FicheDemander => en_json(fiche_demander(ctx, charge.lire()?, charge.mot_de_passe())?),
        Route::FicheOublierDemande => en_json(oublier_demande(ctx, charge.lire()?)?),
        Route::Effectif => en_json(effectif(ctx, charge.lire()?)?),
        Route::Couts => {
            let c: ChargeCouts = charge.lire()?;
            match (&c.spectacle, &c.salarie) {
                (None, None) => en_json(couts(ctx, c)?),
                _ => en_json(cout_d_une_fiche(ctx, c)?),
            }
        }
        Route::ActiverFiche => en_json(activer_fiche_route(ctx, charge.lire()?)?),
        Route::SupprimerSalarie => en_json(supprimer_salarie(ctx, charge.lire()?)?),
        Route::SauvegardeMaintenant => {
            let super::SansCharge {} = charge.lire()?;
            let faite: SauvegardeFaite = sauvegarde_maintenant(ctx)?;
            en_json(faite)
        }
        Route::FichesRelever => {
            let super::SansCharge {} = charge.lire()?;
            let r = relever_fiches(ctx, None, "interface")?;
            let phrase = match (r.recues.is_empty(), r.incidents.first()) {
                (false, _) => socle::phrase!("{}.", r.resume()),
                (true, Some(i)) => socle::phrase!("{}", i),
                (true, None) => socle::phrase!("Aucune réponse pour l'instant ; fiches attendues : {}.", r.attendues),
            };
            en_json(FichesRelevees { phrase, attendues: r.attendues, recues: r.recues, incidents: r.incidents })
        }
        Route::EnregistrerFiche => ecriture::enregistrer_fiche(ctx, charge.lire()?),
        // Supprimer la compagnie : avertir, puis effacer. Par `moteur route`, rien a lacher ; la fenetre sert elle-meme la
        // suppression confirmee, pour lacher d'abord ce qu'elle tient de la compagnie (`interface::Fenetre`).
        Route::CompagnieSupprimer => {
            let r: crate::accueil::suppression::Suppression =
                crate::accueil::suppression::route(&ctx.racine, charge.lire()?, charge.mot_de_passe(), &|_| Ok(())).map_err(|m| m.reclasser(Classe::Refuse))?;
            en_json(r)
        }
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

/// Ce que rend `activer-fiche` : la phrase, et ce que la page relit de la compagnie.
#[derive(Debug, serde::Serialize)]
struct FicheActivee {
    phrase: Phrase,
    etat: crate::ouverture::EtatDeLaPage,
}

/// Ce que rend `sauvegarde-maintenant` : la derniere sauvegarde (`compagnie::sauvegarde`), et ce qui l'a empechee.
#[derive(Debug, serde::Serialize)]
struct SauvegardeFaite {
    phrase: Phrase,
    /// L'ecran ou elle s'est faite reste : sa phrase se dit.
    apres: crate::ecran::ApresLeGeste,
    sauvegarde: Option<compagnie::sauvegarde::Derniere>,
    erreur: Option<String>,
}

/// Ce que rend `fiches-relever` : les fiches attendues, celles recues (`ReleveFiches`), et ce qui a manque.
#[derive(Debug, serde::Serialize)]
struct FichesRelevees {
    phrase: Phrase,
    attendues: usize,
    recues: Vec<FicheRecue>,
    incidents: Vec<String>,
}

/// La charge de `activer-fiche` : la fiche (`salarie` ou `spectacle`) et sa cle, active ou archivee.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(tag = "nom", deny_unknown_fields)]
pub(crate) enum ChargeActiver {
    #[serde(rename = "salarie")]
    Salarie { cle: IdSalarie, actif: bool },
    #[serde(rename = "spectacle")]
    Spectacle { cle: IdSpectacle, actif: bool },
}

macro_rules! dites {
    ($($t:ty),*) => {
        $(impl Dite for $t {
            fn phrase(&self) -> &Phrase {
                &self.phrase
            }
        })*
    };
}
dites!(FicheActivee, SalarieSupprime, SauvegardeFaite, FichesRelevees, RegimeDeLaTaxe, DemandeDeFiche, TauxDemande);

/// La sauvegarde seule, comme la seconde moitie d'un passage de la veille (`gestes::ouverture`).
fn sauvegarde_maintenant(ctx: &Contexte) -> R<SauvegardeFaite> {
    use crate::gestes::ouverture::{ouverture, Clients, Options};
    let opt = Options { sauvegarde_seule: true, incidents_editeur: false, ..Options::entiere() };
    let r = ouverture(ctx, &opt, Clients::default(), None, std::time::Instant::now())?;
    // Sans la main sur le Drive, rien n'est parti : la phrase le dit (`SansLaMain`).
    let sans_la_main = r.sauvegarde.as_ref().and_then(|s| s.sans_la_main.as_ref()).map(|s| s.phrase());
    let erreurs: Vec<String> = sans_la_main.into_iter().chain(r.manquants).chain(r.incidents).collect();
    let s = compagnie::sauvegarde::derniere(&ctx.racine).map_err(|e| e.echec)?;
    let phrase = match (erreurs.is_empty(), &s) {
        (false, _) => socle::phrase!("Sauvegarde : {}", erreurs.join(" ")),
        (true, None) => Phrase::fixe("Aucune sauvegarde faite."),
        (true, Some(d)) => socle::phrase!("Dernière sauvegarde : {}, {} fichiers.", socle::paris::ecrit::saisie::texte(d.quand), d.fichiers),
    };
    Ok(SauvegardeFaite { phrase, apres: crate::ecran::ApresLeGeste::Garder, sauvegarde: s, erreur: (!erreurs.is_empty()).then(|| erreurs.join(" ")) })
}

// ------------------------------------------------------------------ l'effectif

/// Ou une compagnie trouve l'effectif d'une annee : la moyenne de ses effectifs mensuels (L. 130-1, I), chaque salarie a due
/// proportion de ses jours et de son temps partiel (R. 130-1, II), que l'Urssaf renvoie en compte rendu de nature 118.
const OU_TROUVER_L_EFFECTIF: &str =
    "C'est la moyenne de ses effectifs mensuels, chaque salarié compté au prorata de ses jours sous contrat et de son temps partiel (R. 130-1 CSS) ; l'Urssaf la renvoie en compte rendu « Effectifs » (nature 118) : `annee` et `valeur`.";

/// L'EFFECTIF D'UNE ANNEE (`config/effectifs.json`, A01) : le dire, et le poser quand la compagnie le donne pour une annee
/// que l'Urssaf n'a pas renvoyee en compte rendu de nature 118 (`envois::releve_retours::poser_effectif`). L'effectif
/// annuel est la moyenne des mois de l'annee civile, tronquee au centieme (CSS, L. 130-1, I, et R. 130-1, I :
/// `atelier/reference/sources/code-de-la-securite-sociale/LISEZ-MOI.md`) ; il ne se dit qu'une annee finie. Sans
/// `annee` : les annees qui manquent pour payer cette annee (`EffectifsParAnnee::a_dire`).
fn effectif(ctx: &Contexte, charge: ChargeEffectif) -> R<EffectifDit> {
    let an_paie = ctx.aujourdhui.annee();
    // Les annees qui manquent : celles des seuils (`EffectifsParAnnee::a_dire`), et celle d'avant quand la paie la lit elle-meme et
    // ne la connait pas (le FNAS de la CCNEAC sans CSE dit) : ce que « Pour démarrer » demande (`demarrage::manques`).
    let a_dire = |ctx: &Contexte| -> R<Vec<Annee>> {
        let e = ctx.effectif()?;
        let mut v = e.a_dire(an_paie);
        let demande = declarations::demarrage::effectif_a_dire(ctx)?;
        let avant = an_paie.precedente()?;
        if demande && e.valeur(an_paie).is_none() && !v.contains(&avant) {
            v.push(avant);
            v.sort();
        }
        Ok(v)
    };
    let Some(an) = charge.annee else {
        let manquent = a_dire(ctx)?;
        let phrase = if manquent.is_empty() {
            socle::phrase!("L'effectif de la paie de {} est connu.", an_paie)
        } else {
            socle::phrase!(
                "Pour payer en {}, il manque l'effectif de {}. {}",
                an_paie,
                manquent.iter().map(Annee::to_string).collect::<Vec<_>>().join(", "),
                OU_TROUVER_L_EFFECTIF
            )
        };
        return Ok(EffectifDit { phrase, annee: None, valeur: None, source: None, a_dire: manquent });
    };
    let en_clair = |x: Effectif| socle::texte::virgule(x.a_deux_decimales());
    let mut pose = None;
    if let Some(x) = charge.valeur {
        if an >= an_paie {
            return Err(erreur(Classe::Refuse, format!("L'effectif de {} se calcule sur l'année entière : il se dit une fois l'année finie. Rien n'est écrit.", an)));
        }
        if x < Effectif::ZERO {
            return Err(erreur(Classe::Illisible, format!("Effectif illisible : {}.", socle::grandeurs::ecrit::sans_zero::dit(x))));
        }
        // Un effectif, pas un montant : tronque au centieme, CSS R. 130-1, I
        // (`atelier/reference/sources/code-de-la-securite-sociale/xml/R130-1.xml` : « il n'est pas tenu compte de la
        // fraction d'effectif au-delà de la deuxième décimale »).
        let x = x.tronque_au_centieme();
        if !envois::releve_retours::poser_effectif(&ctx.racine, ctx.effectifs_ecrits()?, an, x, ctx.aujourdhui)? {
            return Err(erreur(Classe::Refuse, format!("L'Urssaf a renvoyé l'effectif de {} : c'est le sien qui vaut. Rien n'est écrit.", an)));
        }
        pose = Some(socle::phrase!("Effectif de {} : {}.", an, en_clair(x)));
    }
    // Ce qui vient de s'ecrire dans `config/effectifs.json` se lit.
    let relu;
    let ctx = if pose.is_some() {
        relu = mur::relu(ctx)?;
        &relu
    } else {
        ctx
    };
    let e = ctx.effectif()?;
    let dit = envois::releve_retours::effectif_dit_par_la_compagnie(ctx, an)?;
    let (valeur, source) = match e.annees.get(&an) {
        Some(v) => (Some(*v), Some(if dit { "la compagnie" } else { "l'Urssaf" })),
        None => match e.annee(an) {
            Some(v) => (Some(v), Some("la première embauche")),
            None => (None, None),
        },
    };
    let phrase = match (pose, valeur, source) {
        (Some(p), _, _) => p,
        (None, Some(v), Some(s)) => socle::phrase!("Effectif de {} : {}, d'après {}.", an, en_clair(v), s),
        (None, _, _) => socle::phrase!("L'effectif de {} n'est pas connu. {}", an, OU_TROUVER_L_EFFECTIF),
    };
    Ok(EffectifDit { phrase, annee: Some(an), valeur, source, a_dire: a_dire(ctx)? })
}

/// Un effectif, dans une charge : un nombre (au centieme).
impl ValeurDeLaCharge<ParSaForme> for Effectif {
    const FORME: Forme = Forme::Nombre;
}

charge! {
    /// La charge de `effectif` : l'annee mesuree (absente : celles qui manquent), et l'effectif que la compagnie en dit.
    /// « Pour démarrer » l'ecrit aussi (`routes::rappels::ManqueVu`) : sans valeur, sa case la fait saisir.
    #[derive(Debug, Clone, serde::Serialize)]
    pub(crate) struct ChargeEffectif {
        #[serde(default)]
        pub(crate) annee: Option<Annee> = dit("Année", "l'année civile mesurée, AAAA ; absente : celles qui manquent pour payer cette année"),
        #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pub(crate) valeur: Option<Effectif> = dit("Effectif annuel moyen", "son effectif annuel moyen, tel que l'Urssaf l'a calculé (au centième)"),
    }
}

/// Ce que rend `effectif` : l'annee, son effectif et d'ou il vient (l'Urssaf, la compagnie, la premiere embauche), les
/// annees qui manquent pour payer cette annee.
#[derive(Debug, serde::Serialize)]
struct EffectifDit {
    phrase: Phrase,
    annee: Option<Annee>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    valeur: Option<Effectif>,
    source: Option<&'static str>,
    a_dire: Vec<Annee>,
}

// ------------------------------------------------------------------ ce que la fiche montre

/// CE QUE LA FICHE MONTRE (`montres`) : ses cases.
pub(crate) struct Montres {
    pub(crate) cases: Vec<CaseDeFiche>,
}

/// La case des permanents de la fiche Employeur telle que l'ecran la saisit.
fn permanents_de(entreprise: &ChampsEntreprise) -> bool {
    entreprise.emploie_des_permanents.oui()
}

/// CE QUE LA FICHE `nom` (de cle `cle` pour un salarie enregistre) MONTRE pour `donnees` : chaque case que
/// `champs::Champ::montre` dit a l'ecran, d'apres la fiche, l'entreprise `entreprise` (ses conditions), les
/// etablissements de la compagnie, et la piece de la case (`droit::fiche::Piece`) : elle ne se montre que si la fiche
/// peut avoir un calcul qui l'ouvre. La piece d'un permanent s'ouvre par la nature d'un engagement paye au mois : sur la
/// fiche d'un salarie, un des siens (`engagement::permanents::cle_du_salarie`) ; sur celle de l'entreprise, quand elle
/// dit employer des permanents (telle qu'elle est saisie : un CDI ou un CDD neuf se propose) ou qu'un engagement paye au
/// mois est du (`dus` : les permanents du jour de l'ecran en doivent un, `engagement::permanents::Permanents`, lus
/// seulement pour l'entreprise, qui seule en a l'usage). Celle d'une compagnie qui emploie des permanents, par sa case
/// telle qu'elle est saisie. Celles du metier, par la grille du metier de ses engagements (la jauge de la salle, par un
/// engagement paye au mois : `cases_des_metiers`). Celles que l'effectif ouvre, par lui (`pieces_de_l_effectif`). La
/// reprise des cumuls de l'annee, sur la fiche d'un salarie enregistre, par une paie reprise de lui d'une annee qu'un
/// engagement d'ici touche (`engagement::importe::reprise_des_cumuls_de`). La page ne montre que ces cases-la.
pub(crate) fn montres(ctx: &Contexte, donnees: FicheAJuger<'_>, cle: Option<&IdSalarie>, entreprise: &ChampsEntreprise, dus: &dyn Fn() -> R<bool>) -> R<Montres> {
    let nom = donnees.nom();
    let au_mois = match nom {
        NomDeFiche::Entreprise => permanents_de(entreprise) || dus()?,
        // Un salarie pas encore enregistre n'a aucun engagement.
        NomDeFiche::Salarie => cle.map(|c| engagement::permanents::cle_du_salarie(ctx, c)).transpose()?.flatten().is_some(),
        // Un spectacle n'a pas la piece d'un permanent.
        NomDeFiche::Spectacle => false,
    };
    let avec_permanents = nom == NomDeFiche::Entreprise && permanents_de(entreprise);
    let code_emploi = match donnees {
        FicheAJuger::Salarie(s) => s.code_emploi_ft.clone(),
        FicheAJuger::Entreprise(_) | FicheAJuger::Spectacle(_) => None,
    };
    let du_metier = cases_des_metiers(ctx, nom, cle, code_emploi)?;
    let (cse, casc) = if nom == NomDeFiche::Entreprise { pieces_de_l_effectif(ctx, entreprise)? } else { (false, false) };
    let reprise = match (nom, cle) {
        (NomDeFiche::Salarie, Some(c)) => engagement::importe::reprise_des_cumuls_de(&ctx.lu, c)?.is_some(),
        _ => false,
    };
    let ouverte = |piece: Piece, case: CaseDeFiche| match piece {
        Piece::Permanent => au_mois,
        Piece::EmploieDesPermanents => avec_permanents,
        Piece::Metier | Piece::MetierAuMois => du_metier.contains(&case),
        Piece::Cse => cse,
        Piece::Casc => casc,
        Piece::Reprise => reprise,
    };
    let etablissements = super::ouverture::choix_d_etablissement(ctx)?.is_some();
    let autre = (nom != NomDeFiche::Entreprise).then_some(entreprise);
    let cases = champs::fiche(nom)?.iter().filter(|c| donnees.montre(c, autre, &ouverte, etablissements)).map(|c| c.cle).collect();
    Ok(Montres { cases })
}

/// LES PIECES DE L'ENTREPRISE QUE SON EFFECTIF OUVRE, au jour de l'ecran (`droit::contexte::EffectifsParAnnee`) : la
/// representation du personnel quand un comite peut exister (`EffectifsParAnnee::cse`) et qu'un calcul la lit (une contribution
/// de la convention qui en depend, ou l'exemption de la CASC-SVP, que cinquante salaries rendent possible) ; l'exemption
/// de la CASC-SVP quand la compagnie compte cinquante salaries et que la fiche `entreprise`, telle qu'elle est saisie, dit
/// un CSE (`droit::fiche::ChampsEntreprise::exemption_casc`), sur la fiche typee. Un effectif inconnu n'ouvre rien : c'est
/// lui que « Pour démarrer » demande (`EffectifsParAnnee::a_dire`).
fn pieces_de_l_effectif(ctx: &Contexte, entreprise: &ChampsEntreprise) -> R<(bool, bool)> {
    let (jour, eff) = (ctx.aujourdhui, ctx.effectif()?);
    let (cse, cinquante) = (eff.cse(jour.annee()), eff.cinquante(jour.annee()));
    let Some(cse) = cse else { return Ok((false, false)) };
    let lue = cinquante.is_some() || ctx.contribution_par_representation(&jour)?;
    let Some(cinquante) = cinquante else { return Ok((lue, false)) };
    Ok((lue, entreprise.exemption_casc(&cinquante, &cse).is_some()))
}

/// LES CASES DU METIER (`droit::fiche::Piece::Metier`) QUE LA FICHE `nom` MONTRE : celles que la grille du metier de
/// chaque engagement actif lit. Sur la fiche du salarie `cle`, les cases que son metier demande
/// (`engagement::minima::cases_du_metier`), au premier jour de chacun de ses engagements : le metier de la carte ou
/// d'un avenant, sinon l'emploi de la fiche en cours de saisie (`donnees`), comme la paie le lit. Sur la fiche de
/// l'entreprise, la jauge de la salle quand un engagement paye au mois (`paye_au_mois`) est celui d'un technicien de
/// l'annexe I, que sa prime
/// d'anciennete peut viser (`droit::clauses::prime_anciennete_possible`, le metier de la carte ou de la fiche de son
/// salarie). Un engagement qui n'est plus actif ne demande rien ; une fiche sans engagement, rien.
fn cases_des_metiers(ctx: &Contexte, nom: NomDeFiche, cle: Option<&IdSalarie>, de_la_fiche: Option<CodeEmploiFt>) -> R<std::collections::BTreeSet<CaseDeFiche>> {
    let mut cases = std::collections::BTreeSet::new();
    // Le code emploi de la fiche en cours de saisie, type a sa porte ; hors de sa forme, sa faute le dit.
    // (code du metier de la paie, statut dit par la carte, jour, salarie) : ce metier, lu.
    type Cle = (droit::emplois::CodeEmploi, Option<droit::fiche::Statut>, Jour, IdSalarie);
    let mut metiers: std::collections::BTreeMap<Cle, droit::emplois::Metier> = std::collections::BTreeMap::new();
    for f in engagement::stock::fichiers(&ctx.racine)? {
        let Some(lu) = engagement::stock::lire_fichier(&ctx.racine, f)? else { continue };
        for e in lu.engagements.iter().filter(|e| e.non_actif.is_none()) {
            let s = &e.saisie;
            let Some(salarie) = s.carte.salarie.as_ref() else { continue };
            let du_salarie = match (nom, cle) {
                (NomDeFiche::Salarie, Some(c)) if c == salarie => de_la_fiche.clone(),
                (NomDeFiche::Entreprise, _) if paye_au_mois(s)? => ctx.fiche_de(salarie)?.code_emploi_ft.dite().cloned(),
                _ => continue,
            };
            // La carte au premier jour de son mois, chaque avenant au jour ou il vaut.
            let termes = std::iter::once((&s.carte, lu.mois.premier_jour())).chain(s.avenants.iter().map(|a| (&a.termes, a.depuis)));
            for (t, jour) in termes {
                let emploi = t.emploi.as_ref();
                // Une carte dont le metier ne se lit pas (un metier cree absent, son fichier illisible) ne demande rien a
                // la fiche : sa faute reste sur elle, que son calcul dit ; la fiche se lit (« le logiciel est doux »).
                // Le metier tel que l'engagement l'a choisi (`Saisie::metiers_crees`), comme la paie le lit.
                let du_metier = match &t.metier {
                    Some(m) => match m.metier_tel_que_choisi(s.ligne_choisie(m), &ctx.lu) {
                        Ok(lu) => Some(lu),
                        // Un metier cree absent (`Manque`), ou le fichier des metiers crees illisible (`Illisible`) ; une
                        // autre panne (le disque, une donnee livree) remonte.
                        Err(e) if matches!(e.classe, Some(socle::echec::Classe::Manque | socle::echec::Classe::Illisible)) => continue,
                        Err(e) => return Err(e),
                    },
                    None => None,
                };
                // Le metier de la paie : celui de la carte, sinon celui du code declare, l'emploi ecrit sur la carte puis
                // la fiche (`droit::emplois::metier_paye`).
                let declare = emploi.and_then(|e| e.code_emploi_ft.clone()).or_else(|| du_salarie.clone());
                if let Some(m) = droit::emplois::metier_paye(du_metier.as_ref(), declare.as_ref())? {
                    metiers.insert((m.code.clone(), emploi.and_then(|e| e.statut), jour.clone(), salarie.clone()), m);
                }
            }
        }
    }
    for ((code, statut, jour, salarie), m) in &metiers {
        if nom == NomDeFiche::Salarie {
            // Un metier cree n'a pas de minimum releve (`engagement::minima`) : aucune grille ne lit les cases de son
            // metier.
            if code.numero_cree().is_some() {
                continue;
            }
            cases.extend(engagement::minima::cases_du_metier(ctx, m, jour)?.into_iter().map(CaseDeFiche::from));
            continue;
        }
        let ent = &ctx.entreprise;
        let statut = match statut {
            Some(s) => Some(*s),
            None => ctx.fiche_de(salarie)?.statut.dite().copied(),
        };
        if droit::clauses::prime_anciennete_possible(ent.idcc.dite(), ent.annexe_convention.dite().copied(), Some(m), statut)? {
            cases.insert(droit::fiche::CasePieceEntreprise::JaugeAnnexe1.into());
        }
    }
    Ok(cases)
}

/// L'ENGAGEMENT `s` EST-IL PAYE AU MOIS, par sa carte ou un avenant (`droit::natures::Nature::au_mois`) : seul son calcul
/// lit la jauge de la salle de l'annexe I (`droit::fiche::Piece::MetierAuMois`).
fn paye_au_mois(s: &engagement::stock::Saisie) -> R<bool> {
    for t in std::iter::once(&s.carte).chain(s.avenants.iter().map(|a| &a.termes)) {
        if let Some(n) = t.nature {
            if n.proprietes()?.au_mois().is_some() {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// ------------------------------------------------------- taxe-sur-les-salaires-regime

/// Les reponses de la taxe sur les salaires, dans une charge : un objet, tel que la fiche Employeur l'ecrit.
impl ValeurDeLaCharge<ParSaForme> for droit::fiche::AssujettissementALaTaxe {
    const FORME: Forme = Forme::Objet;
}

charge! {
    /// La charge de `taxe-sur-les-salaires-regime` : les reponses en cours de saisie (absentes ou nulles : celles de la
    /// compagnie ; `{}` : aucune), et l'annee des salaires (absente : l'annee en cours).
    #[derive(Debug, Default)]
    pub(crate) struct ChargeTaxeSurLesSalaires {
        taxe_sur_les_salaires: Option<droit::fiche::AssujettissementALaTaxe> = dit("Réponses", "les réponses en cours de saisie ; sans elles, celles de la compagnie"),
        #[serde(default)]
        annee: Option<Annee> = dit("Année", "l'année des salaires (ses plafonds) ; l'année en cours sinon").avancee(),
    }
}

/// Les plafonds de la franchise en base de TVA, au bareme de l'annee.
#[derive(Debug, Clone, serde::Serialize)]
struct PlafondsDeLaFranchise {
    #[serde(serialize_with = "socle::grandeurs::ecrit::sans_zero::serialize")]
    prestations_de_services: Montant,
    #[serde(serialize_with = "socle::grandeurs::ecrit::sans_zero::serialize")]
    total: Montant,
}

/// Les deux reponses a la question de la franchise : sous les plafonds (`true`), au-dessus (`false`).
#[derive(Debug, Clone, serde::Serialize)]
struct ChoixDeLaFranchise {
    #[serde(rename = "true")]
    sous: String,
    #[serde(rename = "false")]
    dessus: String,
}

/// La question de la franchise : son aide, ses reponses, ses plafonds et l'annee.
#[derive(Debug, Clone, serde::Serialize)]
struct Franchise {
    aide: String,
    choix: ChoixDeLaFranchise,
    plafonds: Option<PlafondsDeLaFranchise>,
    annee: Annee,
}

/// Ce que rend `taxe-sur-les-salaires-regime` : la phrase (la consequence), la question de la franchise, les cases a
/// montrer, la consequence, si la reponse est complete, si la taxe est due et sur quelle part.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct RegimeDeLaTaxe {
    phrase: Phrase,
    franchise: Franchise,
    champs: Vec<&'static str>,
    consequence: Phrase,
    complet: bool,
    due: bool,
    #[serde(serialize_with = "socle::grandeurs::ecrit::sans_zero::option::serialize")]
    part_taxee: Option<socle::grandeurs::Taux>,
}

/// `taxe-sur-les-salaires-regime` : ce que la fiche en cours de saisie dit -- sans lui, celle de la compagnie. Rend la
/// conclusion du moteur (`taxe_sur_les_salaires::regime_taxe_sur_les_salaires`, CGI art. 231, 1) : les cases a montrer,
/// la consequence en clair, et si la reponse est complete. La page n'en decide rien.
fn taxe_sur_les_salaires_regime(ctx: &Contexte, charge: ChargeTaxeSurLesSalaires) -> R<RegimeDeLaTaxe> {
    let ent = match charge.taxe_sur_les_salaires {
        Some(t) => droit::fiche::ChampsEntreprise { taxe_sur_les_salaires: Some(t), ..Default::default() },
        None => ctx.entreprise.clone(),
    };
    // LES PLAFONDS DE LA FRANCHISE, CHIFFRES : ceux du bareme de l'annee des salaires -- `annee` dans la
    // charge, sinon l'annee en cours. Une annee sans socle livre ne fait pas refuser : la question se pose sans montants ;
    // de meme tant que le bareme attend ce que la compagnie n'a pas encore dit (son effectif, son taux AT/MP).
    let annee = match charge.annee {
        None => ctx.aujourdhui.annee(),
        Some(a) if (socle::annee!("1900")..=socle::annee!("2999")).contains(&a) => a,
        Some(a) => return Err(erreur(Classe::Illisible, socle::date::annee_impossible(a))),
    };
    let (q, r) = regime_de_la_taxe(ctx, &ent, annee)?;
    use documents::taxe_sur_les_salaires::Decision;
    Ok(RegimeDeLaTaxe {
        phrase: r.consequence.clone(),
        franchise: Franchise {
            aide: q.aide,
            choix: ChoixDeLaFranchise { sous: q.sous, dessus: q.dessus },
            plafonds: q.plafonds.map(|(prestations_de_services, total)| PlafondsDeLaFranchise { prestations_de_services, total }),
            annee,
        },
        champs: r.champs,
        consequence: r.consequence,
        complet: !matches!(r.decision, Decision::ADire(_)),
        due: matches!(r.decision, Decision::DueSur(_)),
        part_taxee: match r.decision {
            Decision::DueSur(p) => Some(p),
            _ => None,
        },
    })
}

/// LA QUESTION DE LA FRANCHISE ET LA CONCLUSION DU MOTEUR pour la fiche `ent` (CGI art. 231, 1), les salaires de
/// `annee` : `taxe-sur-les-salaires-regime`, et la case de la taxe que rend la route `fiche`.
pub(crate) fn regime_de_la_taxe(ctx: &Contexte, ent: &ChampsEntreprise, annee: Annee) -> R<(documents::taxe_sur_les_salaires::QuestionFranchise, documents::taxe_sur_les_salaires::RegimeTaxeSalaires)> {
    let jour = annee.premier_jour();
    // Le bareme avant son controle : les plafonds de la franchise n'attendent pas l'effectif. Un bareme sans valeur au
    // 1er janvier n'en dit aucun.
    let bar = match ctx.bareme_fondu(&jour) {
        Ok(Ok(b)) => Some(b),
        Ok(Err(_sans_valeur)) => None,
        Err(e) if e.dit_un_manque() => None,
        Err(e) => return Err(e),
    };
    let q = documents::taxe_sur_les_salaires::question_franchise(bar.as_ref(), annee).map_err(|m| m.reclasser(Classe::Illisible))?;
    // La conclusion nomme les deux plafonds.
    let r = documents::taxe_sur_les_salaires::regime_taxe_sur_les_salaires(ent, q.plafonds);
    Ok((q, r))
}

// ------------------------------------------------------------------ outils


// ------------------------------------------------------ l'avertissement d'une fiche

/// Ou l'import copie les pieces qu'il reprend de l'ancien logiciel, les DSN deposees comprises (`historique/bulletins/`).
pub fn pieces_importees(ctx: &Contexte) -> std::path::PathBuf {
    import::mois::dossier_des_bulletins(&ctx.racine)
}

/// `usages_declares` : combien de DSN deja deposees declarent cette valeur dans la rubrique de la case (`rubrique`, de la
/// table des champs), telle qu'une DSN l'ecrit, et sur quels mois (`AAAA-MM`). Une case sans rubrique n'est dans aucune
/// DSN.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct DejaDeclare {
    pub(crate) declarations: usize,
    pub(crate) du: Option<socle::mois::Mois>,
    pub(crate) au: Option<socle::mois::Mois>,
}

fn usages_declares(ctx: &Contexte, rubrique: Option<droit::natures::RubriqueDeLaNorme>, valeur: Option<&str>) -> R<DejaDeclare> {
    let (mut n, mut mois) = (0usize, Vec::<socle::mois::Mois>::new());
    if let (Some(rubrique), Some(valeur)) = (rubrique, valeur) {
        // Les DSN de l'import, puis celles des sorties de chaque mois, en vrac ou dans l'archive de son exercice.
        let mut lues = Vec::new();
        for f in declarations::dsn_lue::fichiers(&pieces_importees(ctx))? {
            lues.extend(declarations::dsn_lue::lire_une_dsn(&f)?);
        }
        for m in documents::sorties_du_mois::mois_des_sorties(&ctx.racine)? {
            let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, m)?;
            for d in documents::DossierDuMois::TOUS {
                for nom in sorties.noms(d)? {
                    let o = sorties.octets_listes(d, &nom)?;
                    if declarations::dsn_lue::est_une_dsn(&o) {
                        lues.push(declarations::dsn_lue::relire(&o, &nom)?);
                    }
                }
            }
        }
        for d in lues {
            if d.declare(rubrique, &valeur) {
                // Un signalement declare la valeur sans mois principal (S20.G00.05.005).
                n += 1;
                mois.extend(d.mois);
            }
        }
    }
    Ok(DejaDeclare { declarations: n, du: mois.iter().min().cloned(), au: mois.iter().max().cloned() })
}


#[track_caller]
pub(crate) fn plain(m: impl Into<String>) -> Echec {
    socle::echec::noter_et(None, m)
}

#[track_caller]
pub(super) fn refus(m: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, m)
}


pub(crate) fn creer_dossier(d: &Path) -> R<()> {
    std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e).reclasser(Classe::Disque))
}

/// Une forme ecrite dans le fichier `chemin` (`socle::ecriture::ecrire_json`).
pub(crate) fn ecrire<T: serde::Serialize + ?Sized>(chemin: &Path, v: &T) -> R<()> {
    ecrire_json(chemin, v, 2).map_err(|e| e.reclasser(Classe::Disque))
}

/// La configuration, relue apres l'ecriture (`web._configuration(Contexte(racine))`).
/// Ce que la page lit de la compagnie (la route `etat`), relu apres une ecriture : la page n'a rien d'autre a relire.
pub(crate) fn etat_relu(ctx: &Contexte) -> R<crate::ouverture::EtatDeLaPage> {
    let neuf = mur::contexte(&ctx.racine, None)?;
    crate::ouverture::etat(&neuf)
}

/// Aujourd'hui, a Paris (`date.today()`).
pub(crate) fn aujourd_hui() -> Jour {
    socle::temps::secondes().a_la_seconde().jour_de_paris()
}

// --------------------------------------------------------------- activer-fiche

/// Seul `actif` change, a partir d'aujourd'hui (archiver, c'est ne plus proposer a partir de ce jour ; ce qui precede
/// reste ce qu'il etait), par l'ecrivain de la fiche (`poser`). Un spectacle s'archive date du jour meme quand sa case
/// etait vide (`premiere_datee`) : le jour ou il se reactive est celui ou `actif` passe a vrai, que lit
/// `ranger_les_spectacles_endormis`. Reactiver un spectacle qui n'est pas archive ne change rien.
pub(crate) fn activer_fiche(ctx: &Contexte, c: &ChargeActiver) -> R<()> {
    let jour = Some(ctx.aujourdhui);
    match c {
        ChargeActiver::Salarie { cle, actif } => poser::<FicheSalarieDatee>(ctx, Some(cle), vec![ChangementSalarie::Actif(Some(*actif))], jour, None),
        ChargeActiver::Spectacle { cle, actif: true } if ctx.spectacles.get(cle).is_some_and(|s| !s.archivee()) => Ok(()),
        ChargeActiver::Spectacle { cle, actif } => poser_au::<FicheSpectacleDatee>(ctx, Some(cle), vec![ChangementSpectacle::Actif(Some(*actif))], true, jour, None, &ctx.lue_au),
    }
}

/// Le temps sans engagement apres lequel un spectacle se range dans les archives : le meme seuil que l'import
/// (`import::derniere_piece::RECENTE`), une seule duree.
const SANS_ENGAGEMENT: socle::date::Duree<socle::date::EnMois> = import::derniere_piece::RECENTE;

/// LES SPECTACLES QUE LE TEMPS RANGE (Léandre, ticket #621 : « si jamais on n'a pas fait un spectacle dans les 12 mois,
/// ils s'archivent automatiquement. Mais si on continue de les jouer, ils continuent d'exister et on peut toujours les
/// désarchiver. On peut dire 24 mois. » ; réactivé, les 24 mois repartent du jour de la réactivation) : chaque spectacle
/// actif dont le dernier jour engage (`engagement::stock::Stock::derniers_jours_engages`) et le jour ou il a ete reactive, s'il
/// l'a ete, sont tous deux plus de 24 mois avant aujourd'hui, s'archive comme a la main (`activer_fiche`). Un spectacle
/// qu'aucun engagement n'engage, ou qu'un contrat sans fin tient en cours, reste. Le geste `ouverture` est le seul qui
/// l'appelle. Rend le nom de chaque spectacle range.
pub(crate) fn ranger_les_spectacles_endormis(ctx: &Contexte) -> R<Vec<String>> {
    use engagement::stock::DernierJourEngage;
    let jour = ctx.aujourdhui;
    let du_jour = ctx.au(&jour)?;
    let engages = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.derniers_jours_engages()?;
    let mut ranges = Vec::new();
    for (cle, s) in du_jour.spectacles.iter().filter(|(_, s)| !s.archivee()) {
        let Some(DernierJourEngage::Le(fin)) = engages.get(cle) else { continue };
        let depuis = match reactive_le(&du_jour, cle, &jour) {
            Some(r) => r.max(*fin),
            None => *fin,
        };
        if jour <= depuis.apres(SANS_ENGAGEMENT)? {
            continue;
        }
        activer_fiche(&du_jour, &ChargeActiver::Spectacle { cle: cle.clone(), actif: false })?;
        ranges.push(match s.titre.portee().filter(|t| !t.trim().is_empty()) {
            Some(t) => t.to_string(),
            None => cle.to_string(),
        });
    }
    Ok(ranges)
}

/// Le jour ou le spectacle `cle` a ete reactive : celui ou sa case `actif`, telle qu'elle vaut a `jour`, est passee a
/// vrai ; aucun s'il ne l'a jamais ete.
fn reactive_le(ctx: &Contexte, cle: &IdSpectacle, jour: &Jour) -> Option<Jour> {
    let brute = ctx.spectacle_brut(cle.as_str())?;
    let depuis = brute.depuis(droit::fiche::CaseSpectacle::Actif.into()).into_iter().filter(|d| d.is_none_or(|d| d <= *jour)).last()??;
    (brute.au(&depuis).actif == Some(true)).then_some(depuis)
}

fn activer_fiche_route(ctx: &Contexte, c: ChargeActiver) -> R<FicheActivee> {
    activer_fiche(ctx, &c)?;
    // Le nom que la liste montre : le salarie par son nom, le spectacle par son titre ; la cle seule si la fiche n'en a pas.
    let phrase = match &c {
        ChargeActiver::Salarie { cle, actif } => {
            let qui = match ctx.fiche_de(cle)?.nomme() {
                Some(n) => n,
                None => cle.to_string(),
            };
            if *actif { socle::phrase!("{} : fiche réactivée.", qui) } else { socle::phrase!("{} : fiche archivée.", qui) }
        }
        ChargeActiver::Spectacle { cle, actif } => {
            let fiche = ctx.spectacles.get(cle).ok_or_else(|| refus(format!("Spectacle inconnu : {}.", socle::fichiers::repr(cle.as_str()))))?;
            let qui = match fiche.titre.portee().filter(|t| !t.trim().is_empty()) {
                Some(t) => t.to_string(),
                None => cle.to_string(),
            };
            if *actif { socle::phrase!("Spectacle « {} » réactivé.", qui) } else { socle::phrase!("Spectacle « {} » archivé.", qui) }
        }
    };
    Ok(FicheActivee { phrase, etat: etat_relu(ctx)? })
}

// ---------------------------------------------------------- supprimer-salarie

charge! {
    /// La charge de `supprimer-salarie` : la cle du salarie, telle que sa fiche la rend.
    #[derive(Debug, Clone, serde::Serialize)]
    pub(crate) struct ChargeSupprimerSalarie {
        cle: IdSalarie = dit("Salarié", "la clé du salarié à supprimer"),
    }
}

/// Ce que rend `supprimer-salarie` : la phrase, et ce que la page relit de la compagnie.
#[derive(Debug, serde::Serialize)]
struct SalarieSupprime {
    phrase: Phrase,
    etat: crate::ouverture::EtatDeLaPage,
}

/// CE QUI LIE LE SALARIE `cle` A LA COMPAGNIE, le premier trouve, tel que le refus le dit : un engagement (une carte,
/// validee ou non, retiree, ou un contrat repris de l'import : `engagement::stock::Stock::objets`, ou vivent aussi les
/// engagements importes ; ses paies n'existent que par lui, et `engagement::etats::supprimer` les efface avec lui), un
/// imprevu saisi (`engagement::imprevus`), une piece partie qui le nomme (`lignes`, le journal deja lu : `Ligne::nomme`,
/// DPAE, DSN, contrat, documents, dossier), un fichier depose dans son dossier (un contrat signe hors du logiciel,
/// `gestes::signature::dossier_du_salarie` : un salarie recree sous la meme cle en heriterait). Aucun : sa fiche peut se
/// supprimer, rien ne la lit plus. Une demande de fiche en attente ne le lie pas : elle s'abandonne avec lui
/// (`supprimer_salarie`).
fn ce_qui_lie(ctx: &Contexte, cle: &IdSalarie, lignes: &[journal::Ligne]) -> R<Option<&'static str>> {
    if engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets().iter().any(|o| o.carte().salarie.as_ref() == Some(cle)) {
        return Ok(Some("un engagement le lie (une carte, validée ou non, ou un contrat repris de l'import)"));
    }
    if !engagement::imprevus::du_salarie(&ctx.racine, cle)?.is_empty() {
        return Ok(Some("un arrêt ou une absence saisi le lie"));
    }
    if lignes.iter().any(|l| l.nomme(cle)) {
        return Ok(Some("une pièce partie le lie (DPAE, DSN, contrat, bulletin ou dossier)"));
    }
    let dossier = crate::gestes::signature::dossier_du_salarie(&ctx.racine, cle);
    if socle::fichiers::entrees(&dossier)?.is_some_and(|v| !v.is_empty()) {
        return Ok(Some("un contrat déposé dans son dossier le lie"));
    }
    Ok(None)
}

/// LES DEMANDES DE FICHE QUI ATTENDENT LA REPONSE DU SALARIE `fiche`, parmi les `lignes` du journal : celles parties a
/// son courriel d'aujourd'hui, que sa reponse viendrait remplir (`relever_fiches` retrouve le salarie par l'adresse de
/// la demande). Aucun courriel : aucune.
fn demandes_du_salarie(lignes: &[journal::Ligne], fiche: &droit::fiche::ChampsSalarie) -> Vec<CodeDeDemande> {
    let Some(adresse) = fiche.email.portee().map(|e| strip(e).to_lowercase()) else { return Vec::new() };
    attendues_des_lignes(lignes).into_iter().filter(|a| *a.adresse == *adresse).map(|a| a.code).collect()
}

/// CE QUE LA BOITE DE « Supprimer ce salarié » DIT avant qu'on supprime `qui` (`cle`, `fiche`), quand rien ne le lie
/// (`ce_qui_lie`) : sa fiche s'efface, et la demande de fiche qui attend sa reponse s'abandonne avec lui. Aucune phrase :
/// un lien le retient, le geste n'est pas offert.
pub(crate) fn suppression_offerte(ctx: &Contexte, cle: &IdSalarie, qui: &str, fiche: &droit::fiche::ChampsSalarie) -> R<Option<Vec<String>>> {
    let lignes = journal::lu(&ctx.racine)?.lignes;
    if ce_qui_lie(ctx, cle, &lignes)?.is_some() {
        return Ok(None);
    }
    let mut v = vec![format!("La fiche de {} s'efface : rien ne le lie encore à la compagnie (aucun engagement, aucune pièce partie).", qui)];
    if !demandes_du_salarie(&lignes, fiche).is_empty() {
        v.push("La demande de fiche qui attend sa réponse est abandonnée avec elle.".to_string());
    }
    Ok(Some(v))
}

/// SUPPRIMER UN SALARIE QUE RIEN NE LIE (`ce_qui_lie`) : sa fiche quitte `config/salaries.json`, et les demandes de fiche
/// qui attendent sa reponse s'abandonnent (sa reponse recreerait la fiche qu'on vient de supprimer). Un lien refuse, et
/// rien n'est ecrit : on l'archive alors.
fn supprimer_salarie(ctx: &Contexte, c: ChargeSupprimerSalarie) -> R<SalarieSupprime> {
    let fiche = ctx.fiche_de(&c.cle)?;
    let qui = match fiche.nomme() {
        Some(n) => n,
        None => c.cle.to_string(),
    };
    let lignes = journal::lu(&ctx.racine)?.lignes;
    if let Some(lien) = ce_qui_lie(ctx, &c.cle, &lignes)? {
        return Err(refus(format!("{} ne se supprime pas : {}. L'archiver plutôt, dans Configuration › Salariés : ce qui est fait pour lui se garde.", qui, lien)));
    }
    let demandes = demandes_du_salarie(&lignes, &fiche);
    let mut contenu = lire_fichier::<FicheSalarieDatee>(ctx)?;
    contenu.fiches.shift_remove(&c.cle);
    // La demande s'abandonne d'abord : une ecriture qui tombe ensuite laisse la fiche, sans demande qui la remplisse.
    abandonner_demandes(ctx, &demandes)?;
    ecrire_fichier::<FicheSalarieDatee>(ctx, &contenu)?;
    let phrase = match demandes.is_empty() {
        true => socle::phrase!("{} : fiche supprimée.", qui),
        false => socle::phrase!("{} : fiche supprimée, et la demande de fiche abandonnée.", qui),
    };
    Ok(SalarieSupprime { phrase, etat: etat_relu(ctx)? })
}

// ---------------------------------------------------------- demander-taux

charge! {
    motdepasse = dit("Mot de passe du logiciel", "pour un dépôt réel : le mot de passe du logiciel ; sans lui, le moteur le demande à un humain");
    /// La charge de `demander-taux` : le salarie, et le mode ; le mot de passe du logiciel tape pour le reel, l'enveloppe le
    /// prend (`Charge::mot_de_passe`).
    #[derive(Debug, Clone, serde::Serialize)]
    pub(crate) struct ChargeDemanderTaux {
        pub(crate) salarie: IdSalarie = dit("Salarié", "la clé du salarié dont on demande le taux"),
        pub(crate) mode: socle::mode::Mode = dit("Test ou réel", "le réel demande le mot de passe du logiciel, tapé par un humain au moment de l'acte"),
    }
}

/// Le geste de `demander-taux`, tel que la demande du mot de passe le dit (la fiche du salarie la rend a la page).
pub(crate) const GESTE_DEMANDER_TAUX: &str = "déposer en réel la demande de taux de prélèvement à la source";

/// Ce que rend `demander-taux`.
#[derive(Debug, serde::Serialize)]
struct TauxDemande {
    phrase: Phrase,
    /// La fiche du salarie reste : la phrase dit ce qu'est devenue la demande.
    apres: crate::ecran::ApresLeGeste,
}

/// `demander-taux` : LE CHEMIN DE LA DPAE, pour un salarie dont la demande de taux n'est pas partie avec elle (ou dont la
/// DPAE est partie ailleurs : le site de l'Urssaf, une compagnie importee). Ses paies a venir
/// (`depot_acte::paies_a_venir_du_salarie`) reprennent `depot_acte::preparer_les_demandes` et `deposer_les_demandes`,
/// tels que le depot de la DPAE les appelle : celles qui attendent un taux (`amorcage_demande::a_combler`), la demande
/// ecrite, son test, puis le reel. Le reel se fait sous la preuve du mot de passe du logiciel, verifiee ici une fois, comme
/// `deposer` ; ce qui est ecarte se dit par sa raison et ne depose rien. Un salarie inconnu se refuse.
///
/// Marche : le salarie, la preuve verifiee et les demandes ecrites ; un reel dont le mot de passe n'est pas dans la charge
/// s'arrete avant d'ecrire : le mot de passe se tape, hors de toute marche, puis la marche se refait avec lui. Puis les
/// demandes partent, l'une apres l'autre.
pub(crate) fn demander_taux(escalier: &crate::guichet::Escalier, charge: &Charge) -> R<Rendu> {
    let ChargeDemanderTaux { salarie, mode } = charge.lire()?;
    let dans_la_charge = Preuve::du_mot_de_passe(charge.mot_de_passe().cloned());
    // La marche qui ecrit les demandes, sous la preuve `tapee` ; `Err` : le mot de passe d'un reel est a taper d'abord.
    let ecrire = |ctx: &Contexte, tapee: &Preuve| -> R<Result<(String, crate::gestes::depot_acte::Demandes), (std::path::PathBuf, compagnie::demande::DemandeDuMotDePasse)>> {
        ctx.fiche_de(&salarie)?;
        let preuve = match mode {
            socle::mode::Mode::Reel => {
                let demande = crate::coffre::demande(&ctx.racine, GESTE_DEMANDER_TAUX)?;
                if compagnie::preuve::a_taper(ctx, Some(tapee))? {
                    return Ok(Err((ctx.racine.clone(), demande)));
                }
                let forme = verifier_preuve(ctx, Some(tapee), &demande)?;
                Some(Preuve { donnee: Some(forme), motdepasse: tapee.motdepasse.clone() })
            }
            socle::mode::Mode::Test => None,
        };
        let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
        let paies = crate::gestes::depot_acte::paies_a_venir_du_salarie(ctx, compagnie, &salarie);
        let mois = engagement::etats::mois_present(ctx);
        Ok(Ok((ctx.nomme(&salarie), crate::gestes::depot_acte::preparer_les_demandes(ctx, mois, paies, mode, preuve, INTERFACE.to_string(), String::new(), ""))))
    };
    let (qui, demandes) = match escalier.marche(|ctx| ecrire(ctx, &dans_la_charge))? {
        Ok(ecrites) => ecrites,
        Err((racine, demande)) => {
            let tapee = crate::guichet::taper(&racine, &demande)?;
            escalier.marche(|ctx| ecrire(ctx, &tapee))?.map_err(|_| erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : le mot de passe tapé ne prouve pas l'acte."))?
        }
    };
    let dit = crate::gestes::depot_acte::deposer_les_demandes(escalier, demandes);
    let phrase = match dit.is_empty() {
        true => socle::phrase!("Taux de PAS non demandé pour {} : aucune de ses paies n'attend de taux.", qui),
        false => socle::phrase!("{}", dit.join(" ")),
    };
    en_json(TauxDemande { phrase, apres: crate::ecran::ApresLeGeste::Garder })
}

// ----------------------------------------------------- fiche-oublier-demande

/// `fiche-oublier-demande` : `{"adresse"}`, la personne a qui la fiche a ete demandee ; ses demandes en attente sont
/// abandonnees. Une demande a cette adresse qui n'attend deja plus rien (sa reponse est arrivee, ou on y a deja renonce :
/// la liste vue avant une releve, un second clic) ne se refuse pas : rien ne change, et la phrase dit ce qui l'a close.
fn oublier_demande(ctx: &Contexte, c: ChargeOublier) -> R<DemandeOubliee> {
    let adresse = strip(&c.adresse).to_lowercase();
    let lignes = envois::journal::lu(&ctx.racine)?.lignes;
    let codes: Vec<CodeDeDemande> = attendues_des_lignes(&lignes).into_iter().filter(|a| *a.adresse == *adresse).map(|a| a.code).collect();
    if codes.is_empty() {
        let close = lignes.iter().filter_map(journal::Ligne::fiche).filter(|e| e.accepte && *e.detail.adresse == *adresse).filter_map(|e| e.retours.last()).max_by_key(|r| r.quand);
        let phrase = match close {
            None => return Err(refus(format!("Aucune demande de fiche n'a été envoyée à {}.", adresse))),
            Some(r) if r.abandon => socle::phrase!("Plus rien n'attend de {} : la demande a déjà été abandonnée.", adresse),
            Some(r) => socle::phrase!(
                "Plus rien n'attend de {} : sa réponse est arrivée le {} ; sa fiche est dans Configuration › Salariés.",
                adresse,
                r.quand.jour_de_paris().jj_mm_aaaa()
            ),
        };
        return Ok(DemandeOubliee { phrase, adresse });
    }
    abandonner_demandes(ctx, &codes)?;
    // Ni NIR ni IBAN dans la reponse : la page relit la liste des salaries (`liste_des_fiches`).
    Ok(DemandeOubliee { phrase: socle::phrase!("Demande à {} abandonnée.", adresse), adresse })
}

/// Les demandes de fiche `codes` abandonnees, sans reponse. CE QUI REVIENT SE RANGE SUR LA LIGNE DE LA DEMANDE : ici,
/// qu'on y renonce.
fn abandonner_demandes(ctx: &Contexte, codes: &[CodeDeDemande]) -> R<()> {
    for code in codes {
        let retour = journal::RetourFiche {
            code: code.clone(),
            abandon: true,
            salarie: None,
            illisible: None,
            erreurs: None,
            quand: socle::temps::secondes().a_la_seconde(),
            qui: "interface".into(),
            de: None,
            message: None,
            reponse: "demande abandonnee, sans reponse".into(),
        };
        journal::rattacher(&ctx.racine, |l| demande_de(l, code), journal::Revenu::Fiche(retour))?;
    }
    Ok(())
}

charge! {
    /// La charge de `fiche-oublier-demande` : le courriel a qui la fiche a ete demandee.
    #[derive(Debug)]
    struct ChargeOublier {
        adresse: String = dit("Courriel", "le courriel à qui la fiche a été demandée"),
    }
}

/// Ce que rend `fiche-oublier-demande` : l'adresse, en minuscules.
#[derive(Debug, serde::Serialize)]
struct DemandeOubliee {
    phrase: Phrase,
    adresse: String,
}

use crate::catalogue::{Ecran, Place};


/// LE DERNIER MOIS PARTI pour la fiche `nom` (`cle` pour un salarie) : le dernier dont les documents ou la DSN sont
/// partis (`engagement::departs`), ou que l'ancien logiciel a verse et declare (un engagement importe), pour ce salarie,
/// ou pour quiconque quand c'est la fiche de l'employeur. `None` : aucun ; une fiche de spectacle n'en a pas.
pub(crate) fn dernier_mois_parti(ctx: &Contexte, nom: NomDeFiche, cle: Option<&IdSalarie>) -> R<Option<socle::mois::Mois>> {
    use engagement::departs::Envoi;
    if nom == NomDeFiche::Spectacle {
        return Ok(None);
    }
    let sien = |c: &IdSalarie| nom == NomDeFiche::Entreprise || Some(c) == cle;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let partis = departs
        .engagements()
        .filter(|(c, _)| sien(c))
        .flat_map(|(c, n)| departs.de(c, n))
        .filter(|d| matches!(d.envoi, Envoi::Documents | Envoi::Dsn))
        .filter_map(|d| d.mois.clone());
    let mut importes = Vec::new();
    for i in engagement::importe::tous(&ctx.lu)? {
        if i.objet().brut.saisie.carte.salarie.as_ref().is_some_and(sien) {
            importes.extend(i.paies().keys().cloned());
        }
    }
    Ok(partis.chain(importes).max())
}

/// LA DATE QU'UN CHANGEMENT DE FICHE PROPOSE, et pourquoi : le premier jour du mois qui suit le dernier mois parti
/// (`dernier_mois_parti`) : ce qui est parti garde ce qu'il a dit, le reste prend la valeur nouvelle. Aucun mois parti :
/// le premier jour du mois en cours. Une autre date se choisit, dans le passe aussi : ce qui est parti se corrige alors.
pub(crate) fn date_proposee(ctx: &Contexte, nom: NomDeFiche, cle: Option<&IdSalarie>) -> R<(Jour, String)> {
    // Un salarie : ce qui est parti pour lui ; l'entreprise, ce qui est parti pour quiconque ; un spectacle n'en a pas
    // (`dernier_mois_parti`).
    let qui = match nom {
        NomDeFiche::Salarie => " pour ce salarié",
        NomDeFiche::Entreprise | NomDeFiche::Spectacle => "",
    };
    Ok(match dernier_mois_parti(ctx, nom, cle)? {
        Some(m) => {
            let phrase = format!(
                "Proposé : le premier mois dont rien n'est parti{}. Jusqu'à {} compris, ce qui est parti garde l'ancienne valeur.",
                qui,
                m.libelle(socle::mois::Graphie::Accentuee)
            );
            (m.suivant().premier_jour(), phrase)
        }
        None => {
            let mois = ctx.aujourdhui.mois_civil();
            // Un spectacle n'a pas de mois parti a lui (`dernier_mois_parti`) : ce qui l'a deja declare se compte a part
            // (`deja_declare`), et la phrase ne dit pas que rien n'est parti.
            let parti = match nom {
                NomDeFiche::Spectacle => String::new(),
                NomDeFiche::Salarie | NomDeFiche::Entreprise => format!(", rien n'étant encore parti{}", qui),
            };
            let phrase = format!("Proposé : le premier jour de {}{}.", mois.libelle(socle::mois::Graphie::Accentuee), parti);
            (mois.premier_jour(), phrase)
        }
    })
}

/// UN TAUX DE PAS RECU S'ECRIT DANS LA FICHE DE SON SALARIE (`taux_pas`), date du jour ou il commence de valoir
/// `depuis` : avant ce jour, la fiche ne le disait pas (la case vide). `note` dit d'ou il vient.
pub(crate) fn poser_taux_recu(ctx: &Contexte, salarie: &IdSalarie, valeur: droit::pas::TauxRecu, depuis: Jour, note: &str) -> R<()> {
    ecriture::poser_au::<FicheSalarieDatee>(ctx, Some(salarie), vec![ChangementSalarie::TauxPas(Some(valeur))], true, Some(depuis), Some(note), &depuis)
}

/// Une case de la fiche Employeur (`poser`).
pub(crate) fn poser_entreprise(ctx: &Contexte, case: ChangementEntreprise, depuis: Option<Jour>) -> R<()> {
    poser::<FicheEntrepriseDatee>(ctx, None, vec![case], depuis, None)
}

/// L'ANCIENNETE D'UN SALARIE PART DE SON EMBAUCHE (`engagement::calcul::DebutDeLAnciennete`, le chemin du calcul) : la validation
/// d'un engagement qui est son embauche (aucun engagement anterieur ne le nomme) la pose sur sa fiche, au premier jour de
/// ce contrat (`debut`), par l'ecrivain de la fiche (`poser`) ; elle se change ensuite dans « Avancé » de la fiche. Une
/// fiche qui la dit la garde ; une anciennete ni dite ni lue ne se pose pas : ce qui la lit refuse en la nommant.
pub(crate) fn poser_anciennete_a_l_embauche(ctx: &Contexte, salarie: &IdSalarie, debut: Option<Jour>) -> R<()> {
    let Some(fiche) = ctx.salaries.get(salarie) else { return Ok(()) };
    let debut = debut.ok_or_else(|| socle::fichiers::absent("debut"))?;
    match engagement::calcul::DebutDeLAnciennete::de(fiche, debut, engagement::variables::variables_de_la_compagnie(&ctx.lu).premier_engagement(salarie))? {
        engagement::calcul::DebutDeLAnciennete::Embauche(j) => poser::<FicheSalarieDatee>(ctx, Some(salarie), vec![ChangementSalarie::DateAnciennete(Some(j))], None, None),
        engagement::calcul::DebutDeLAnciennete::Dite(_) | engagement::calcul::DebutDeLAnciennete::NonDite => Ok(()),
    }
}

/// L'ANCIENNETE D'UN SALARIE REPRIS QUE SON CONTRAT FAIT REMONTER : l'import la pose au premier bulletin lu
/// (`import::bulletins`) ; un contrat repris qui a commence avant (`debut`, celui que la DSN de l'ancien logiciel
/// declare, S21.G00.40.001) dit qu'il etait dans l'entreprise des ce jour-la (S21.G00.86.003, l'anciennete dans
/// l'entreprise : `norme-dsn/texte/bloc-S21.G00.86.txt` ; inference : un contrat en cours dans l'entreprise y compte).
/// Seule la valeur que l'import a posee, `pose_le`, se remplace : l'anciennete est un fait du passe (`FAITS_SANS_DATE`),
/// elle se corrige. Une date saisie depuis reste la sienne. Rend vrai si elle a ete remplacee.
pub(crate) fn reprendre_anciennete(ctx: &Contexte, salarie: &IdSalarie, pose_le: Jour, debut: Jour) -> R<bool> {
    let contenu = lire_fichier::<FicheSalarieDatee>(ctx)?;
    // La seule valeur de la fiche, celle que l'import a posee, quand le contrat commence avant elle.
    let posee = contenu.fiches.get(salarie).and_then(|f| f.date_anciennete.as_deref()).filter(|v| v.len() == 1).and_then(|v| v.first());
    let a_remplacer = posee.filter(|seule| seule.valeur.dite() == Some(&pose_le) && debut < pose_le);
    // La note de l'import (d'ou vient la valeur) reste : la valeur vient toujours des pieces importees.
    let remplacer = |seule: &droit::fiche::Datee<Jour>| poser::<FicheSalarieDatee>(ctx, Some(salarie), vec![ChangementSalarie::DateAnciennete(Some(debut))], None, seule.note.as_deref());
    Ok(a_remplacer.map(remplacer).transpose()?.is_some())
}



/// LES LICENCES QUI SUIVENT LA PREMIERE (`routes::import::poser_licence`) : chacune vaut a partir du premier jour du mois
/// ou les pieces importees la portent, comme un numero renouvele saisi « a partir du » (`poser`). Seulement quand la
/// fiche, sur le disque, porte pour seule licence la premiere que les pieces donnent : une licence saisie autrement reste
/// ce qu'elle est.
pub(crate) fn dater_licences_suivantes(ctx: &Contexte, licences: &[(socle::mois::Mois, String)], note: Option<&str>) -> R<()> {
    let Some(((_, premiere), suivantes)) = licences.split_first().filter(|(_, s)| !s.is_empty()) else { return Ok(()) };
    let fiche = lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    if !matches!(fiche.licence_spectacle.as_deref(), Some([seule]) if seule.depuis.is_none() && seule.valeur.dite() == Some(premiere)) {
        return Ok(());
    }
    let note = note.filter(|n| !n.trim().is_empty());
    for (mois, numero) in suivantes {
        poser_entreprise_note(ctx, ChangementEntreprise::LicenceSpectacle(Some(numero.clone())), mois.premier_jour(), note)?;
    }
    Ok(())
}

/// Une case de la fiche Employeur, a partir de `jour`, avec sa note.
fn poser_entreprise_note(ctx: &Contexte, case: ChangementEntreprise, jour: Jour, note: Option<&str>) -> R<()> {
    poser::<FicheEntrepriseDatee>(ctx, None, vec![case], Some(jour), note)
}

// ------------------------------------------------------------------ la fiche demandee par courriel

/// Le temps entre une demande de fiche et la reponse de la personne fictive de la compagnie fictive.
pub(crate) const DELAI_FICTIVE: std::time::Duration = std::time::Duration::from_secs(20);

/// Une adresse courriel de forme `x@y.z`, sans blanc ni second `@`.
fn adresse_valide(adresse: &str) -> bool {
    let blanc = socle::texte::blanc;
    if adresse.chars().any(blanc) || adresse.matches('@').count() != 1 {
        return false;
    }
    adresse.split_once('@').is_some_and(|(local, domaine)| {
        let d: Vec<char> = domaine.chars().collect();
        !local.is_empty() && d.len() >= 3 && (1..d.len() - 1).any(|i| d[i] == '.')
    })
}

/// Ce que `demander_fiche` rend : le code, l'adresse (en minuscules), la ligne du journal.
pub struct FicheDemandee {
    pub code: CodeDeDemande,
    pub adresse: droit::fiche::Courriel,
    pub ligne: envois::journal::Ligne,
}

/// Envoie a `adresse` le courriel « Remplir ma fiche ». Le journal garde
/// le code : c'est par lui que la releve reconnaitra la reponse. `client` : la boite, ouverte ici (boite simulee dans une

/// LES QUESTIONS A POSER A UNE PERSONNE dont la fiche est `fiche` (une fiche vide pour qui n'en a pas) : ce qui y manque
/// et que seul le salarie connait, selon son cas (`fq::a_poser`). La demande les pose ; la releve ne lit qu'elles.
fn questions_pour(ctx: &Contexte, fiche: &droit::fiche::ChampsSalarie) -> R<Vec<fq::Question>> {
    let cases: Vec<CaseDeFiche> = fq::Question::TOUTES.iter().map(|q| q.declaree().case.into()).collect();
    let manquent = champs::a_demander_au_salarie(fiche, &ctx.entreprise, &cases)?;
    Ok(fq::a_poser(&|c| manquent.contains(&c.into()), &|c| droit::fiche::FicheSaisie::dite(fiche, c.into())))
}

/// Le gabarit de l'exemple de la deduction forfaitaire, dans la compagnie fictive de l'apercu (`bulletin::dossier_apercu`).
const EXEMPLE_DFS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("apercu-bulletin/exemple-deduction.json");

/// LE GABARIT DE L'EXEMPLE (`apercu-bulletin/exemple-deduction.json`) : ce qu'il est, et ses cartes, sans leur jour.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct GabaritDeLExemple {
    #[serde(deserialize_with = "socle::forme::non_lue")]
    source: socle::forme::NonLue,
    engagements: Vec<engagement::saisie::Carte>,
}

/// L'EXEMPLE CHIFFRE DE LA DEDUCTION FORFAITAIRE (`fq::ExempleDfs`), calcule par le calcul des vrais bulletins
/// (`engagement::pour_l_ecran`, comme le bulletin d'exemple) dans la compagnie fictive de l'apercu : un cachet de 150 EUR
/// brut, le 1er decembre de l'annee du dernier changement du bareme livre deja en vigueur (une valeur a venir n'est pas
/// encore celle qu'on explique), d'une meme artiste sans la deduction (EXEMPLE-SANS) et avec
/// (EXEMPLE-AVEC, artiste dramatique ; la compagnie fictive l'exerce par accord collectif). Le meme pour toutes les
/// compagnies et toutes les demandes : il entre dans le formulaire publie (`fq::formulaire_publie`, que le lien de la
/// demande nomme et que `moteur-atelier formulaire-fiche` ecrit) et dans le courriel (`fq::a_recopier`). `None` quand le calcul
/// n'abat rien (une annee ou le taux de la deduction est nul) : rien ne se montre.
pub fn exemple_dfs() -> R<Option<fq::ExempleDfs>> {
    let aujourdhui = droit::contexte::aujourdhui()?;
    let Some(dernier) = droit::forme_bareme::jours_du_bareme(&aujourdhui)??.into_iter().filter(|j| *j <= aujourdhui).max() else {
        return Err(socle::refus!("Le barème livré n'a aucune valeur : le signaler au développeur."));
    };
    let mois = dernier.annee().decembre();
    let jour = mois.jour_exige(1)?;
    let racine = crate::bulletin::dossier_apercu();
    let gabarit: GabaritDeLExemple = socle::forme::lire_fichier(&racine.join("exemple-deduction.json"), "L'exemple de la déduction forfaitaire ne se lit pas.")?;
    let mut engagements = gabarit.engagements;
    for carte in engagements.iter_mut() {
        carte.debut = Some(jour);
        carte.fin = Some(jour);
        carte.date_paiement = Some(jour);
        for ligne in carte.lignes.iter_mut().flatten() {
            if let engagement::LignePaie::Unites(u) = ligne {
                u.dates = vec![engagement::DateDeLigne::Nue(jour)];
            }
        }
    }
    let saisie = engagement::saisie::VueDuMois { mois, taux_cachet: None, engagements };
    let ctx = mur::contexte(&racine, Some(jour))?;
    let paies = engagement::pour_l_ecran(&ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), &saisie, &[])?.paies;
    let (avec, sans): (Vec<_>, Vec<_>) = paies.iter().partition(|p| p.deduction_forfaitaire.is_some());
    // Deux paies du meme cachet, l'une sans la deduction, l'autre avec : le gabarit ne dit rien d'autre.
    let ([sans], [avec]) = (sans.as_slice(), avec.as_slice()) else {
        return Err(socle::echec::livree(&EXEMPLE_DFS, "engagements"));
    };
    if sans.brut != avec.brut {
        return Err(socle::echec::livree(&EXEMPLE_DFS, "engagements"));
    }
    let Some(d) = avec.deduction_forfaitaire.as_ref().filter(|d| d.montant > Montant::ZERO) else {
        return Ok(None);
    };
    let profession = ctx
        .bareme(&jour)?
        .deduction_forfaitaire
        .as_ref()
        .and_then(|b| b.professions.get(&d.profession))
        .map(|p| p.libelle.clone())
        .ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME,"deduction_forfaitaire.professions"))?;
    // Ce qui reste compte sur le brut entier : la base que le calcul a posee sur la ligne, sous la deduction.
    let au_brut = |id: &droit::forme_bareme::IdDeCotisation| {
        avec.lignes.iter().any(|l| l.est(id) && l.base == engagement::calcul::BaseDeCotisation::Montant(avec.brut))
    };
    Ok(Some(fq::ExempleDfs {
        annee: mois.annee(),
        profession,
        taux: d.taux,
        brut: avec.brut,
        net_sans: sans.net_a_payer,
        net_avec: avec.net_a_payer,
        cout_sans: sans.cout_employeur,
        cout_avec: avec.cout_employeur,
        base_abattue: avec.brut - d.montant,
        chomage_au_brut: au_brut(&droit::forme_bareme::CHOMAGE),
        conges_spectacles_au_brut: au_brut(&droit::forme_bareme::CONGES_SPEC),
    }))
}

charge! {
    motdepasse = dit("Mot de passe du logiciel", "le mot de passe du logiciel, s'il est posé ; sans lui, le moteur le demande à un humain");
    /// La charge de `fiche-demander` : l'adresse, le prenom (pour lui ecrire) ; le mot de passe du logiciel tape pour
    /// l'envoi, l'enveloppe le prend (`Charge::mot_de_passe`).
    #[derive(Debug)]
    struct ChargeFicheDemander {
        /// Lue a la porte dans son type (sans blancs de bord, de 6 a 100 caracteres).
        adresse: droit::fiche::Courriel = dit("Courriel", "son courriel"),
        prenom: Option<socle::forme::TexteDit> = dit("Prénom, pour dire bonjour", "son prénom, pour lui dire bonjour dans le courriel ; absent : « Bonjour, »"),
    }
}

/// Ce que rend `fiche-demander`.
#[derive(Debug, serde::Serialize)]
struct DemandeDeFiche {
    phrase: Phrase,
    code: CodeDeDemande,
    adresse: droit::fiche::Courriel,
}

/// Le geste de `fiche-demander`, tel que la demande du mot de passe le dit (la configuration la rend a la page).
pub(crate) const GESTE_DEMANDER_FICHE: &str = "envoyer par courriel à la personne la demande de remplir sa fiche";

/// L'ADRESSE A LAQUELLE UNE DEMANDE DE FICHE PART : celle qu'on donne, en minuscules, comme toute adresse que le moteur
/// ecrit.
fn adresse_de_la_demande(adresse: &droit::fiche::Courriel) -> R<droit::fiche::Courriel> {
    droit::fiche::Courriel::lire(&adresse.to_lowercase())
}

/// `fiche-demander` : le courriel « Remplir ma fiche » part (`demander_fiche`), sous la preuve que la charge porte.
fn fiche_demander(ctx: &Contexte, c: ChargeFicheDemander, motdepasse: Option<&socle::secret::Secret>) -> R<DemandeDeFiche> {
    let preuve = Preuve::du_mot_de_passe(motdepasse.cloned());
    let d = demander_fiche(ctx, &c.adresse, c.prenom.as_deref(), &preuve, INTERFACE, None)?;
    Ok(DemandeDeFiche { phrase: socle::phrase!("Demande de fiche envoyée à {} (code {}) : sa fiche se crée à l'arrivée de sa réponse.", d.adresse, d.code), code: d.code, adresse: d.adresse })
}
/// compagnie fictive, sinon refus « boite absente ») quand l'appelant n'en donne pas.
pub(crate) fn demander_fiche(ctx: &Contexte, adresse: &droit::fiche::Courriel, prenom: Option<&str>, preuve: &Preuve, qui: &str, client: Option<&mut dyn Courriel>) -> R<FicheDemandee> {
    let adresse = adresse_de_la_demande(adresse)?;
    if !adresse_valide(&adresse) {
        return Err(refus(format!("« {} » n'est pas une adresse de courriel.", adresse)));
    }
    let mut ouverte: Option<Box<dyn Courriel>> = None;
    let client: &mut dyn Courriel = match client {
        Some(c) => c,
        None => ouverte.insert(client_courriel(ctx)?).as_mut(),
    };
    verifier_preuve(ctx, Some(preuve), &crate::coffre::demande(&ctx.racine, GESTE_DEMANDER_FICHE)?)?;

    let compagnie = ctx.entreprise.nommee().ok_or_else(|| socle::fichiers::manque("raison_sociale"))?.to_string();
    let sg = ctx.entreprise.signataire.exigee("signataire")?;
    let signataire = match sg.prenom_affichage.remplie() {
        Some(p) => p.to_string(),
        None => capitaliser(sg.prenom.ecrite("prenom")?),
    };
    let expediteur = droit::fiche::Courriel::lire(&client.compte().to_lowercase())?;
    // LES QUESTIONS A POSER : ce qui manque a la fiche de cette personne, si elle en a une (par son adresse, comme la
    // releve la retrouve), selon son cas ; toutes celles qui se demandent au salarie, sinon.
    let connue = ctx.salaries.iter().find(|(_, s)| s.email.portee().is_some_and(|e| strip(e).to_lowercase() == *adresse)).map(|(cle, s)| (cle.clone(), s.champs.clone()));
    // LA FICHE D'OU LA DEMANDE PART : celle de ce salarie, s'il en a une ; celle d'un salarie neuf, sinon (`envois_en_fond`).
    let (de_la_fiche, fiche) = match connue {
        Some((cle, f)) => (Some(cle), f),
        None => (None, droit::fiche::ChampsSalarie::default()),
    };
    let questions = questions_pour(ctx, &fiche)?;
    if questions.is_empty() {
        return Err(refus(format!(
            "La fiche de {} a déjà tout ce que la personne peut dire : rien à lui demander. Pour la relire ou la corriger, ouvre-la dans Configuration › Salariés.",
            adresse
        )));
    }
    let envoyees = questions.clone();
    let code = fq::code_au_hasard(fq::SorteDeDemande::Fiche).map_err(|e| e.reclasser(Classe::Disque))?;
    // L'exemple de la deduction forfaitaire : le meme dans le courriel date et dans le formulaire publie que le lien nomme.
    let exemple = exemple_dfs()?;
    let q = fq::a_recopier(&code, &questions, exemple.as_ref());
    let sujet = envoi::formater(fq::SUJET, &[("compagnie", compagnie.clone())]);
    let prenom: Option<String> = prenom.map(|p| strip(p).to_string());
    // « Bonjour Claire, » : le prenom, quand il est dit ; « Bonjour, » sinon.
    let virgule_prenom: String = prenom.iter().map(|p| format!(" {}", p)).collect();
    let champs = |echappe: bool| -> Vec<(&'static str, String)> {
        let e = |s: &str| if echappe { html_echapper(s) } else { s.to_string() };
        vec![("virgule_prenom", e(&virgule_prenom)), ("compagnie", e(&compagnie)), ("signataire", e(&signataire))]
    };
    let lien = fq::LienDeFiche { formulaire: fq::formulaire_publie(exemple.as_ref())?.empreinte, questions, code: code.clone(), adresse: expediteur.clone(), objet: format!("Re: {}", sujet) }.ecrit();
    let mut texte = champs(false);
    texte.push(("questionnaire", q.clone()));
    texte.push(("lien", lien.clone()));
    let mut html = champs(true);
    html.push(("questionnaire", html_echapper(&q)));
    html.push(("lien", html_echapper(&lien)));
    let message = Message {
        // Celui a qui sa fiche est demandee n'en a pas encore : la demande se retrouve par son code, au journal.
        pour: (),
        nom: match &prenom {
            Some(p) => p.clone(),
            None => adresse.to_string(),
        },
        destinataire: adresse.to_string(),
        sujet,
        corps: envoi::formater(fq::CORPS, &texte),
        html: Some(envoi::formater(fq::HTML, &html)),
        pieces: Vec::new(),
    };
    let mut identifiants: Vec<envoi::IdDeCourriel> = Vec::new();
    let demande = |message: Option<envoi::IdDeCourriel>, expediteur: Option<droit::fiche::Courriel>| journal::DetailFiche { code: code.clone(), adresse: adresse.clone(), prenom: prenom.clone(), message, expediteur, questions: Some(envoyees.clone()) };
    // Sa demande se refait depuis la fiche, d'ou elle est partie.
    crate::envois_en_fond::partir(ctx, || Ok(crate::envois_en_fond::EnvoiQuiPart { quoi: format!("Demande de fiche à {}", adresse), place: crate::envois_en_fond::PlaceDeLEnvoi::Fiche { salarie: de_la_fiche.clone(), adresse: adresse.clone() }, refaire: None, avertissements: Vec::new() }))?;
    if let Err(e) = envoi::envoyer(&[message], &expediteur, client, Some(&mut identifiants), None) {
        noter(ctx, journal::Ligne::FicheDemande(par_courriel(None, qui, false, &adresse, &e.phrase, demande(None, None), None)))?;
        return Err(e);
    }
    let detail = demande(identifiants.first().cloned(), Some(expediteur.clone()));
    let ligne = noter(ctx, journal::Ligne::FicheDemande(par_courriel(None, qui, true, &adresse, &format!("fiche demandee a {}", adresse), detail, None)))?;
    Ok(FicheDemandee { code, adresse, ligne })
}

// ------------------------------------------------------------------ les demandes attendues

/// Une demande partie et pas encore revenue.
#[derive(Debug, Clone)]
pub(crate) struct Attendue {
    pub code: CodeDeDemande,
    pub adresse: droit::fiche::Courriel,
    pub prenom: Option<String>,
    /// L'heure de la demande, celle de la ligne du journal.
    pub quand: InstantOuJour,
    /// Les identifiants de NOS envois (le `Message-ID` gardé avec la demande) : jamais pris pour une reponse.
    pub envoyes: Vec<envoi::IdDeCourriel>,
    /// Les questions que le courriel portait ; aucune liste pour une demande d'avant que le journal les garde.
    pub questions: Option<Vec<fq::Question>>,
}

impl Attendue {
    /// Ce texte, recu de la boite, est-il l'identifiant d'un de NOS envois ?
    fn est_a_nous(&self, recu: &str) -> bool {
        self.envoyes.iter().any(|i| i.texte() == recu)
    }
}

/// La ligne `l` est-elle la demande de fiche partie sous le code `code` ? Ce qui en revient se range sur elle.
fn demande_de(l: &journal::Ligne, code: &CodeDeDemande) -> bool {
    l.fiche().is_some_and(|e| e.accepte && e.detail.code == *code)
}

/// `fiches_attendues` : les demandes parties et pas encore revenues, les plus anciennes d'abord. Une demande a
/// laquelle on renonce se retire (`fiche-oublier-demande`, `fiches`).
pub(crate) fn fiches_attendues(racine: &Path) -> R<Vec<Attendue>> {
    Ok(attendues_des_lignes(&envois::journal::lu(racine)?.lignes))
}

/// Les demandes de fiche parties et pas encore revenues parmi les `lignes` du journal deja lu (`fiches_attendues`).
fn attendues_des_lignes(lignes: &[journal::Ligne]) -> Vec<Attendue> {
    let mut sortie = Vec::new();
    for e in lignes.iter().filter_map(journal::Ligne::fiche) {
        if !e.accepte || !e.retours.is_empty() {
            continue;
        }
        sortie.push(Attendue {
            code: e.detail.code.clone(),
            adresse: e.detail.adresse.clone(),
            prenom: e.detail.prenom.clone(),
            quand: e.quand(),
            envoyes: e.detail.message.clone().into_iter().collect(),
            questions: e.detail.questions.clone(),
        });
    }
    sortie
}

// ------------------------------------------------------------------ la releve

/// Ce que la releve a fait : combien de demandes attendaient, les fiches creees, ce qui l'a empechee.
#[derive(Debug)]
pub struct ReleveFiches {
    pub attendues: usize,
    /// Chaque fiche creee ou completee.
    pub recues: Vec<FicheRecue>,
    pub incidents: Vec<String>,
}

/// Une fiche recue : le code de sa demande, sa cle, le nom de la personne, ce qui ne s'est pas lu, ses erreurs.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FicheRecue {
    code: CodeDeDemande,
    cle: Option<IdSalarie>,
    nom: String,
    illisible: Vec<String>,
    erreurs: usize,
}

impl ReleveFiches {
    /// `ReleveFiches.resume` : la phrase de la veille, vide quand rien n'est arrive.
    pub fn resume(&self) -> String {
        if self.recues.is_empty() {
            return String::new();
        }
        let noms: Vec<String> = self.recues.iter().map(|r| r.nom.clone()).collect();
        format!("{} : {}", socle::ecran::compte(self.recues.len(), "fiche de salarié reçue", "fiches de salarié reçues"), noms.join(", "))
    }
}

/// L'avertissement d'une reponse venue d'une autre adresse que celle de la demande, retenue comme si elle venait de
/// celle-ci : les deux adresses, pour que l'administrateur verifie que c'est bien la personne.
fn d_une_autre_adresse(venue_de: &droit::fiche::Courriel, demande_a: &droit::fiche::Courriel) -> String {
    format!(
        "Attention : la réponse est arrivée de {} et non de {}, l'adresse de la demande ; elle est retenue comme si elle venait de {} : vérifier que c'est bien la personne.",
        venue_de, demande_a, demande_a
    )
}

/// UNE REPONSE ARRIVEE pour une demande de fiche, avant que la releve n'en retienne une : son identifiant dans la boite,
/// le message tel qu'il est arrive, son texte, sa date et l'adresse d'ou elle vient.
struct ReponseArrivee {
    ident: String,
    brut: Vec<u8>,
    texte: String,
    quand: Moment,
    venue_de: droit::fiche::Courriel,
}

/// Cherche les reponses aux demandes de fiche et cree chaque fiche.
///
/// `client` : la boite, ouverte ici quand l'appelant n'en donne pas -- la personne fictive de la compagnie fictive, ou la
/// vraie boite ; sans boite, un incident et rien d'autre. `qui` : `interface`, ou `veille`.
pub(crate) fn relever_fiches(ctx: &Contexte, client: Option<&mut dyn Courriel>, qui: &str) -> R<ReleveFiches> {
    let attendues = fiches_attendues(&ctx.racine)?;
    let mut r = ReleveFiches { attendues: attendues.len(), recues: Vec::new(), incidents: Vec::new() };
    if attendues.is_empty() {
        return Ok(r);
    }
    let mut ouverte: Option<Box<dyn Courriel>> = None;
    let branchement = compagnie::bridage::branchement(&ctx.racine)?;
    let client: &mut dyn Courriel = match client {
        Some(c) => c,
        None if branchement.joue() => {
            // LA COMPAGNIE FICTIVE : la personne fictive repond, et c'est la vraie lecture qui suit.
            ouverte.insert(Box::new(boite_des_fiches(ctx, &attendues, DELAI_FICTIVE)?)).as_mut()
        }
        None => {
            // Le message : rien n'est parti, rien ne revient.
            if let Some(refus) = branchement.refus() {
                r.incidents.push(refus.phrase.to_string());
                return Ok(r);
            }
            if !compagnie::boite::disponible(&ctx.racine)? {
                r.incidents.push("Aucune boite courriel : les fiches demandees ne peuvent pas etre relevees.".to_string());
                return Ok(r);
            }
            let vrai_client = compagnie::boite::client_du_contexte(ctx)?;
            ouverte.insert(Box::new(vrai_client)).as_mut()
        }
    };
    let expediteur = client.compte().to_lowercase();

    for a in &attendues {
        let code = &a.code;
        let identifiants = match client.rechercher(&format!("\"{}\"", code), 10) {
            Ok(i) => i,
            Err(e) => {
                r.incidents.push(format!("Recherche de {} : {}", code, e.phrase));
                break;
            }
        };
        // UNE REPONSE D'UNE AUTRE ADRESSE (un alias, une autre boite de la personne) porte le code de la demande : elle est
        // retenue comme si elle venait de l'adresse de la demande, et la note de la fiche dit les deux adresses. Une
        // reponse de l'adresse de la demande passe avant elle. Une seule reponse est retenue par demande ; chacune des
        // autres le dit dans un incident.
        let mut de_la_demande: Vec<ReponseArrivee> = Vec::new();
        let mut d_ailleurs: Vec<ReponseArrivee> = Vec::new();
        for ident in identifiants {
            if a.est_a_nous(&ident) {
                continue;
            }
            let brut = match client.message_brut(&ident) {
                Ok(b) => b,
                Err(e) => {
                    r.incidents.push(format!("Lecture du message {} : {}", ident, e.phrase));
                    continue;
                }
            };
            let m = match mailparse::parse_mail(&brut) {
                Ok(m) => m,
                Err(e) => {
                    r.incidents.push(format!("Lecture du message {} : message illisible ({}).", ident, e));
                    continue;
                }
            };
            if lecture::identifiant_de(&m).is_some_and(|i| a.est_a_nous(&i)) {
                continue;
            }
            let texte = lecture::texte_propre(&m);
            if !texte.to_uppercase().contains(code.texte()) || texte.contains("Remplir ma fiche") {
                continue;
            }
            let de = match lecture::adresse_de(&m) {
                lecture::Expediteur::Adresse(de) => de,
                sans_adresse => {
                    r.incidents.push(format!("Fiche {} : une réponse ne dit pas d'où elle vient ({}) ; elle n'est pas retenue.", code, sans_adresse.pourquoi_aucune_adresse()));
                    continue;
                }
            };
            if de == expediteur && de != *a.adresse {
                continue;
            }
            let quand = lecture::date_de(&m, socle::temps::secondes().a_la_seconde());
            // L'adresse d'ou elle vient, telle que le journal la garde (`RetourFiche::de`).
            let venue_de = match droit::fiche::Courriel::lire(&de) {
                Ok(c) => c,
                Err(_) => {
                    let (min, max) = droit::fiche::Courriel::LONGUEUR;
                    r.incidents.push(format!(
                        "Fiche {} : la réponse arrivée de « {} » le {} n'est pas retenue : cette adresse a {} caractères, une adresse de courriel en a de {} à {}.",
                        code,
                        de,
                        quand.jour_de_paris().jj_mm_aaaa(),
                        de.chars().count(),
                        min,
                        max
                    ));
                    continue;
                }
            };
            let arrivee = ReponseArrivee { ident, brut, texte, quand, venue_de };
            // Elle vient de l'adresse de la demande, a la lettre pres, ou d'ailleurs.
            if de == *a.adresse {
                de_la_demande.push(arrivee);
            } else {
                d_ailleurs.push(arrivee);
            }
        }
        let mut arrivees = de_la_demande.into_iter().chain(d_ailleurs);
        let Some(ReponseArrivee { ident, brut, texte, quand, venue_de }) = arrivees.next() else {
            continue;
        };
        for autre in arrivees {
            r.incidents.push(format!(
                "Fiche {} (demandée à {}) : la réponse arrivée de {} le {} n'est pas retenue : une autre réponse à cette demande l'a été, celle de {}.",
                code,
                a.adresse,
                autre.venue_de,
                autre.quand.jour_de_paris().jj_mm_aaaa(),
                venue_de
            ));
        }
        let venue_d_ailleurs = venue_de != a.adresse;
        // Le salarie se retrouve par l'adresse de la demande, d'ou qu'elle vienne.
        let de = a.adresse.clone();
        let trouvee = ctx.salaries.iter().find(|(_, s)| s.email.portee().is_some_and(|e| strip(e).to_lowercase() == *de));
        // UNE REPONSE NE REMPLIT QUE CE QUI A ETE DEMANDE ET MANQUE ENCORE : les questions que le courriel portait (le
        // journal les garde), parmi celles que sa fiche, telle qu'elle est (vide si elle n'en a pas), laisse a poser ;
        // une ligne qui repond a une autre question ne s'ecrit pas, et la note le dit. Une demande d'avant que le
        // journal garde ses questions n'a que les secondes.
        let vide = droit::fiche::ChampsSalarie::default();
        let mut posees = questions_pour(
            ctx,
            match trouvee {
                Some((_, s)) => &s.champs,
                None => &vide,
            },
        )?;
        if let Some(envoyees) = &a.questions {
            posees.retain(|q| envoyees.contains(q));
        }
        let mut reponse = fq::lire_reponse(&texte);
        let non_demandees = reponse.ne_garder_que(&posees);
        let mut lue = fq::fiche_depuis_reponses(&reponse).map_err(|m| m.reclasser(Classe::Illisible))?;
        // L'ACCORD PAR SILENCE : la question de la deduction forfaitaire lui a ete posee (le courriel date de la demande
        // portait son information, `fq::a_recopier`) et sa reponse revient sans cette ligne : « Lorsque le travailleur
        // salarié ou assimilé ne répond pas à cette consultation, son silence vaut accord » (BOSS, frais professionnels,
        // § 2190 : `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`, l. 2737). L'accord s'ecrit, le
        // consentement de l'annee, et la note dit d'ou il vient. Sans reponse du tout, rien ne s'ecrit ; sans la preuve
        // que le courriel portait la question (§ 2200 : l'employeur ne se prevaut pas d'un accord, meme tacite, sans
        // prouver l'information), non plus.
        let par_silence = a.questions.is_some() && posees.contains(&fq::Question::AccordDfs) && reponse.sans_ligne(fq::Question::AccordDfs);
        if par_silence {
            lue.fiche.deduction_forfaitaire_accord = Some(droit::fiche::AccordDfs::ConsentementAnnuel);
        }
        let mut illisible = lue.illisible;
        // La reponse se lit par la porte d'une fiche saisie : une case hors de son type reste vide, et se dit a completer
        // dans la note, avec ce que la reponse n'a pas dit lisiblement.
        let (mut recue, fautes) = import::proposee::de::<droit::fiche::ChampsSalarie, _>(&lue.fiche).map_err(|m| m.reclasser(Classe::Illisible))?;
        illisible.extend(fautes.into_iter().map(|f| format!("{} : {}", f.case.nom(), f.phrase)));
        recue.email = Some(de.clone());
        // Le nom de la personne : celui de la reponse, ou celui de sa fiche, si elle en a une (on ne lui a demande que ce
        // qui y manquait).
        let nom_de = |f: &droit::fiche::ChampsSalarie| [f.prenom_affichage.remplie(), f.nom_affichage.remplie()].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let nom = match (nom_de(&recue), trouvee) {
            (n, Some((_, s))) if n.trim().is_empty() => nom_de(&s.champs),
            (n, _) => n,
        };
        // La reponse, le courriel tel qu'il est arrive : une piece produite, rangee hors d'un mois.
        let sorte = documents::SorteDePieceProduite::FicheDeSalarie;
        let dossier = documents::DossierHorsDuMois::FichesDeSalaries.sous(&ctx.racine);
        std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
        let eml = dossier.join(format!("{}{}.eml", sorte.prefixe(), code));
        std::fs::write(&eml, &brut).map_err(|e| socle::echec::du_disque(&eml, &e).reclasser(Classe::Disque))?;
        // UNE REPONSE SANS NOM LISIBLE (celle d'une demande d'une version d'avant, que la releve ne lit plus) : rien ne se
        // cree, mais elle est arrivee : la demande se ferme sur elle, gardee comme piece, et l'incident ne revient pas a
        // chaque releve. Une nouvelle demande se fait si besoin.
        if nom.trim().is_empty() {
            r.incidents.push(format!("Fiche {} : la réponse de {} ne porte ni nom ni prénom lisible ; rien n'est créé, la demande est close : en refaire une si besoin.", code, venue_de));
            if venue_d_ailleurs {
                r.incidents.push(format!("Fiche {} : {}", code, d_une_autre_adresse(&venue_de, &de)));
            }
            let retour = journal::RetourFiche {
                code: code.clone(),
                abandon: false,
                salarie: None,
                illisible: Some(illisible.clone()),
                erreurs: None,
                quand,
                qui: qui.to_string(),
                de: Some(venue_de.clone()),
                message: Some(ident.clone()),
                reponse: "reponse sans nom lisible : rien n'est cree".to_string(),
            };
            journal::rattacher(&ctx.racine, |l| demande_de(l, code), journal::Revenu::Fiche(retour)).map_err(|e| e.reclasser(Classe::Disque))?;
            continue;
        }
        let mut note = format!("Fiche remplie par la personne, par courriel, le {}. Reste à choisir l'emploi.", quand.jour_de_paris().jj_mm_aaaa());
        if venue_d_ailleurs {
            note.push_str(&format!(" {}", d_une_autre_adresse(&venue_de, &de)));
        }
        if !illisible.is_empty() {
            note.push_str(&format!(" Non lu, à compléter : {}.", illisible.join(" ; ")));
        }
        if par_silence {
            note.push_str(&format!(
                " Accord à la déduction forfaitaire par son silence : la question et son information lui ont été envoyées par le courriel du {}, et sa réponse n'en dit rien (BOSS, § 2190).",
                a.quand.jour().jj_mm_aaaa()
            ));
        }
        if !non_demandees.is_empty() {
            let dites: Vec<String> = non_demandees.iter().map(|q| fq::en_minuscule(q.declaree().libelle)).collect();
            note.push_str(&format!(" Non demandé, non écrit : {}.", dites.join(", ")));
        }
        let existante: Option<IdSalarie> = trouvee.map(|(k, _)| k.clone());
        // Une fiche qui existe deja : on ne complete que ses cases VIDES (ce qu'elle porte a peut-etre deja ete declare) ;
        // une fiche neuve prend toutes celles de la reponse, active. La note dit d'ou viennent les valeurs.
        let deja = trouvee.map(|(_, s)| s.champs.clone());
        let dites = droit::fiche::ChampsSalarie::default().cases_differentes(&recue);
        let p = preparer::<FicheSalarieDatee>(ctx, existante.as_ref(), |plate| {
            let mut nommees = Vec::new();
            for k in dites {
                let a_remplir = deja.as_ref().is_none_or(|v| case_vide(v.valeur_ecrite(k).as_ref()));
                if let (true, Some(ch)) = (a_remplir, <FicheSalarieDatee as droit::fiche::FicheDatee>::changement(&recue, k)) {
                    <FicheSalarieDatee as droit::fiche::FicheDatee>::appliquer(plate, ch);
                    nommees.push(k);
                }
            }
            if deja.is_none() {
                plate.actif = Some(true);
                nommees.push(droit::fiche::CaseSalarie::Actif.into());
            }
            nommees
        })?;
        // Les cases vides qu'elle remplit valent de tout temps ; ce qu'elle change d'une fiche qui existe se date comme un
        // changement de l'ecran (`date_proposee`).
        let depuis = match &existante {
            Some(k) => Some(date_proposee(ctx, NomDeFiche::Salarie, Some(k))?.0),
            None => None,
        };
        let f = ecrire_fiche::<FicheSalarieDatee>(ctx, p, Forcer::Tout, depuis, Some(&note))?;
        let erreurs = f.anomalies.iter().filter(|a| a.gravite == champs::Gravite::Erreur).count();
        let retour = journal::RetourFiche {
            code: code.clone(),
            abandon: false,
            salarie: f.cle.clone(),
            illisible: Some(illisible.clone()),
            erreurs: Some(erreurs),
            quand,
            qui: qui.to_string(),
            de: Some(venue_de.clone()),
            message: Some(ident.clone()),
            reponse: format!("fiche {} par courriel", if existante.is_some() { "completee" } else { "creee" }),
        };
        journal::rattacher(&ctx.racine, |l| demande_de(l, &code), journal::Revenu::Fiche(retour)).map_err(|e| e.reclasser(Classe::Disque))?;
        r.recues.push(FicheRecue { code: code.clone(), cle: f.cle, nom: strip(&nom).to_string(), illisible, erreurs });
    }
    client.fermer()?;
    Ok(r)
}

// ------------------------------------------------------------------ la compagnie fictive

/// Des personnes inventees, comme celles des compagnies fictives : (prenom, nom, sexe INSEE). Le NIR se
/// fabrique a la demande, cle comprise.
const PERSONNES: [(&str, &str, &str); 4] = [("Marie", "Dorval", "2"), ("Pierre", "Bocage", "1"), ("Rose", "Cheri", "2"), ("Frederick", "Lemaitre", "1")];

/// La reponse que la personne fictive renvoie, dans la forme meme de la page (`fq::reponse`) : les questions que le lien
/// du courriel de la demande nomme, quand on l'a (toutes, sinon), « aucun » compris (nom d'usage, nom de scene, numero
/// Congés Spectacles, modele de bulletin) ; une question qu'elle ne sait pas, elle la laisse sans reponse.
fn reponse_de_fiche(demande: &Attendue, compte: &str, lien: Option<&fq::LienDeFiche>) -> R<Vec<u8>> {
    let code = demande.code.texte();
    let somme: u32 = code.chars().map(|c| c as u32).sum();
    let (prenom, nom, sexe) = PERSONNES[somme as usize % PERSONNES.len()];
    let prenom = match &demande.prenom {
        Some(p) => p.clone(),
        None => prenom.to_string(),
    };
    let an = 80 + code.chars().count() % 15;
    let mois = 1 + somme % 12;
    let treize = format!("{}{:02}{:02}75056{:03}", sexe, an, mois, 1 + somme % 900);
    let cle = 97 - treize.parse::<u64>().map_err(|e| erreur(Classe::Illisible, e.to_string()))? % 97;
    use fq::{Question as Q, Reponse};
    let dite = |t: String| Some(Reponse::Dite(t));
    let sait = |q: Q| -> Option<Reponse> {
        match q {
            Q::Prenom => dite(prenom.clone()),
            Q::Nom => dite(nom.to_string()),
            Q::NomUsage | Q::Pseudonyme | Q::CongesSpectacles | Q::ModeleBulletin => Some(Reponse::Aucun),
            Q::Naissance => dite(format!("12/{:02}/19{:02}", mois, an)),
            Q::LieuNaissance | Q::Commune => dite("Paris".to_string()),
            // Les pays, choisis dans leur liste : la page ecrit leur code.
            Q::PaysNaissance | Q::Nationalite => dite(socle::pays::CodePays::france().to_string()),
            Q::Nir => dite(format!("{}{:02}", treize, cle)),
            Q::Adresse => dite("12 rue du Temple".to_string()),
            Q::CodePostal => dite("75003".to_string()),
            // Le compte fabrique des fictives, a la cle juste (`socle::iban::faute_iban`).
            Q::Iban => dite("FR7630001007941234567890185".to_string()),
            Q::AccordDfs => dite("oui".to_string()),
            // Avec un NIR, le sexe et le departement ne se demandent pas ; le BIC et la date anniversaire, elle ne les
            // sait pas.
            Q::Sexe | Q::DepartementNaissance | Q::Bic | Q::Anniversaire => None,
        }
    };
    let questions = match lien {
        Some(l) => l.questions.clone(),
        None => fq::a_poser(&|_| true, &|_| true),
    };
    let dites: Vec<(Q, Reponse)> = questions.into_iter().filter_map(|q| sait(q).map(|r| (q, r))).collect();
    let rempli = fq::reponse(&demande.code, &dites);
    let sujet = match lien {
        Some(l) => l.objet.clone(),
        None => "Re: fiche".to_string(),
    };
    envois::simulation_courriels::reponse_jouee(&demande.adresse, compte, &sujet, &rempli, &format!("fiche-{}", code))
}

/// La boite de la compagnie fictive, vue par la releve. Chaque demande de fiche partie
/// depuis `delai` y trouve sa reponse remplie ; la vraie releve la lit et cree la fiche. Ce qu'on y envoie
/// s'ecrit comme tout courriel joue (`BoiteQuiRepond`, partagee avec `BoiteDesSignatures`).
pub(crate) fn boite_des_fiches(ctx: &Contexte, attendues: &[Attendue], delai: std::time::Duration) -> R<BoiteQuiRepond> {
    let mut boite = BoiteQuiRepond::nouvelle(ctx)?;
    let maintenant = socle::temps::secondes();
    // Les courriels joues, par leur `Message-ID` : la demande retrouve ainsi son bouton.
    let envoyes = envois::simulation_courriels::courriels_par_identifiant(&ctx.racine)?;
    for a in attendues {
        // Une demande datee d'un jour seul est partie a minuit de ce jour.
        let partie = match a.quand {
            InstantOuJour::Instant(i) => Some(i),
            InstantOuJour::Jour(j) => Moment::a_paris(j, socle::paris::HeureDuJour::MINUIT),
        };
        let Some(partie) = partie else { continue };
        if !maintenant.depuis(partie).is_some_and(|d| d >= delai) {
            continue;
        }
        let lien = envois::simulation_courriels::lien_de_la_demande(&envoyes, &a.envoyes, fq::PAGE)?.map(|l| fq::LienDeFiche::lire(&l)).transpose().map_err(|m| m.reclasser(Classe::Illisible))?;
        let brut = reponse_de_fiche(a, Courriel::compte(&boite), lien.as_ref()).map_err(|m| m.reclasser(Classe::Illisible))?;
        boite.repondre(a.code.texte(), brut);
    }
    Ok(boite)
}

charge! {
    /// La charge de `couts` : l'annee ; et, pour la ligne d'une seule fiche (sous son en-tete), son spectacle ou son salarie.
    #[derive(Debug, Clone, serde::Serialize)]
    pub(crate) struct ChargeCouts {
        annee: Annee = dit("Année", "l'année, AAAA"),
        spectacle: Option<String> = dit("Spectacle", "le titre d'un spectacle : sa seule ligne, comme sa fiche la montre"),
        salarie: Option<IdSalarie> = dit("Salarié", "la clé d'un salarié : sa seule ligne, comme sa fiche la montre"),
    }
}

/// Le cout d'un spectacle ou d'un salarie (`documents::fiche_recapitulative::Cout`), et sa ligne telle que sa fiche la
/// montre.
#[derive(Debug, serde::Serialize)]
struct CoutDit {
    #[serde(flatten)]
    cout: documents::fiche_recapitulative::Cout,
    phrase: Phrase,
}

/// Ce que rend `couts` : le cout de l'annee, spectacle par spectacle et salarie par salarie, le total en tete.
#[derive(Debug, serde::Serialize)]
struct CoutsDits {
    phrase: Phrase,
    phrases: Vec<String>,
    annee: socle::mois::Annee,
    jusqu_a: String,
    #[serde(serialize_with = "socle::ecriture::en_ordre")]
    spectacles: Vec<(String, CoutDit)>,
    #[serde(serialize_with = "socle::ecriture::en_ordre")]
    salaries: Vec<(String, CoutDit)>,
}

/// CE QUE REND `couts` POUR UNE SEULE FICHE (son spectacle ou son salarie) : la ligne de son annee, telle que l'en-tete de
/// la fiche la montre (un encart titre de l'annee) ; une fiche dont l'annee n'a rien a dire n'en montre rien.
#[derive(Debug, serde::Serialize)]
struct CoutDUneFiche {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: crate::ecran::EcranRendu<super::SansCharge>,
}

dites!(EffectifDit, CoutsDits, DemandeOubliee);
dites!(CoutDUneFiche);

/// `couts` d'une seule fiche (`CoutDUneFiche`) : l'annee entiere se compte (`couts`), et seule sa ligne se dit.
fn cout_d_une_fiche(ctx: &Contexte, c: ChargeCouts) -> R<CoutDUneFiche> {
    let annee = c.annee;
    let (cote, de) = match (&c.spectacle, &c.salarie) {
        (Some(t), _) => (true, t.clone()),
        (None, Some(s)) => (false, s.to_string()),
        (None, None) => return Err(socle::echec::erreur(Classe::MalFormee, "Un spectacle ou un salarié : la ligne de quelle fiche ?".to_string())),
    };
    let tous = couts(ctx, ChargeCouts { spectacle: None, salarie: None, ..c })?;
    let lignes = if cote { tous.spectacles } else { tous.salaries };
    let ligne = lignes.into_iter().find(|(k, _)| *k == de).map(|(_, l)| l.phrase);
    let phrase = match &ligne {
        Some(p) => socle::phrase!("{} : {}", annee, p),
        None => socle::phrase!("{} : rien à dire.", annee),
    };
    let encarts = ligne.map(|p| crate::Encart::de(socle::ecran::EtatDEcran::Information, &annee.to_string(), p.to_string())).into_iter().collect();
    Ok(CoutDUneFiche { phrase, ecran: crate::ecran::EcranRendu { encarts, ..crate::ecran::EcranRendu::vide() } })
}

/// `couts` : le cout de l'annee, au jour du contexte (`documents::fiche_recapitulative::Recapitulatifs::couts_de_l_annee`).
fn couts(ctx: &Contexte, c: ChargeCouts) -> R<CoutsDits> {
    use socle::texte::euros;
    let mut r = documents::fiche_recapitulative::Recapitulatifs::nouveau(ctx, socle::mois::PeriodeDemandee::Annee(c.annee), envois::journal::lu(&ctx.racine).map(|j| j.departs)?);
    let couts = r.couts_de_l_annee()?;
    let bulletins = |x: &documents::fiche_recapitulative::Cout| socle::ecran::compte(x.bulletins, "bulletin", "bulletins");
    // La ligne de chaque spectacle et de chaque salarie, telle que sa fiche la montre.
    // Une ligne qui n'aurait rien a dire (ni bulletin, ni rien de prevu, ni paie mise de cote) n'est pas rendue.
    let dit = |liste: Vec<(String, documents::fiche_recapitulative::Cout)>| -> R<Vec<(String, CoutDit)>> {
        liste
            .into_iter()
            .filter(|(_, x)| x.bulletins > 0 || !x.prevu.est_nul() || !x.de_cote.is_empty())
            .map(|(k, x)| {
                // Rien de saisi pour la suite de l'annee : la phrase n'en dit rien.
                let prevu: String = (!x.prevu.est_nul()).then(|| format!(" · + {} déjà saisis pour la suite de l'année", euros(x.prevu))).into_iter().collect();
                // Les paies de ce salarie que le cout ne compte pas, et ce qu'il faut dire pour qu'elles comptent.
                let de_cote: String = (!x.de_cote.is_empty()).then(|| format!(" · {}", engagement::etats::PaieDeCote::non_comptees(&x.de_cote))).into_iter().collect();
                let phrase = match x.bulletins == 0 && x.prevu.est_nul() {
                    true => socle::phrase!("aucune paie comptée{}", de_cote),
                    false => socle::phrase!(
                        "coût employeur {} — brut {}, charges {}, {}{}{}{}",
                        euros(x.cout), euros(x.brut), euros(x.charges), bulletins(&x),
                        if x.incomplet { ", coût incomplet avant PuppetPaie" } else { "" },
                        prevu,
                        de_cote
                    ),
                };
                Ok((k, CoutDit { cout: x, phrase }))
            })
            .collect()
    };
    let mut total = socle::grandeurs::Montant::ZERO;
    let mut phrases = Vec::new();
    for (nom, x) in &couts.spectacles {
        total += x.cout;
        phrases.push(format!("{} : {} ({}, brut {})", nom, euros(x.cout), bulletins(x), euros(x.brut)));
    }
    // Ce que le cout ne compte pas (`engagement::etats::PaieDeCote`) se dit a sa suite, court : leur nombre et les
    // contrats ; la ligne de chaque salarie dit les siennes et ce qui leur manque. Une paie dont l'engagement ne dit pas
    // le salarie n'a pas de ligne : elle se dit ici, entiere.
    let mut contrats: Vec<&str> = Vec::new();
    for n in &couts.non_comptees {
        if !contrats.contains(&n.qui.as_str()) {
            contrats.push(n.qui.as_str());
        }
    }
    let sans_salarie: String = couts.non_comptees.iter().filter(|n| n.salarie.is_none()).map(|n| format!(" {}", n.phrase())).collect();
    let non_comptees: String = match couts.non_comptees.len() {
        0 => String::new(),
        n => format!(
            " {} non comptée{} : {}.{}",
            socle::ecran::compte(n, "paie", "paies"),
            if n > 1 { "s" } else { "" },
            contrats.join(", "),
            sans_salarie
        ),
    };
    let phrase = socle::phrase!(
        "Coût de {}, jusqu'à {} : {} pour {}.{}",
        couts.annee,
        couts.jusqu_a.libelle(socle::mois::Graphie::Accentuee),
        socle::texte::euros(total),
        socle::ecran::compte(couts.spectacles.len(), "spectacle", "spectacles"),
        non_comptees
    );
    Ok(CoutsDits { phrase, phrases, annee: couts.annee, jusqu_a: couts.jusqu_a.to_string(), spectacles: dit(couts.spectacles)?, salaries: dit(couts.salaries)? })
}

