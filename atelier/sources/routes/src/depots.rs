//! Les routes des declarations : ecrire ou reprendre la DSN ou la DPAE du mois et dire ce
//! qu'elle declare (`depot-apercu`), la deposer (`deposer`), suivre un depot (`suivre-depot`), le bilan de son test (`bilan-repetition`).
//!
//! Les formats sont ailleurs (`dpae`, la DSN de `declarations`, la fabrique de PDF) : ce module enchaine -- charger,
//! choisir, refuser, nommer, ecrire, et passer a `envois` ce qui part. Le jour est celui du contexte
//! (`PUPPETPAIE_AUJOURDHUI`) ; l'horodatage d'un fichier partiel de DPAE est la minute de l'horloge, a l'heure de Paris.

use droit::fiche::{Lue as _, Nic};
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use std::collections::{BTreeSet, HashMap};
use std::ops::ControlFlow::Break;
use std::path::{Path, PathBuf};

use compagnie::preuve::Preuve;
use crate::gestes::depot_acte;
use crate::catalogue::{Acte, Forme, Fiche, Refus, CASE_EXIGEE, MANQUE, OPERATION};
use crate::declaration::{charge, dit, legendes, Legende, ParSaForme, ValeurDeLaCharge};
use crate::catalogue::Route;
use declarations::dpae::{Chemins, Embauche, Parametres};
use droit::contexte::{Contexte, IdSalarie};
use engagement::calcul::Paie;
use engagement::numeros::NumeroContrat;
use documents::SorteDePieceProduite;
use envois::etats;
use envois::releve_retours;
use envois::suites::ADire;
use socle::date::{Jour, PeriodeOuverte};
use socle::paris::Moment;
use socle::echec::{erreur, Classe, Echec, R};
use disque::fichiers::dossier_du_code;
use socle::fichiers::{CheminRelatif, NomDeFichier};
use socle::mode::Mode;
use socle::mois::{Graphie, Mois};
use socle::texte::Phrase;
use serde::{Deserialize, Serialize};
use envois::depot_acte::DepotFait;
use envois::etats::Repetition;
use envois::ligne::Ligne;
use crate::apercu_dsn::ApercuDsn;
use super::enveloppe::{en_json, Charge, Dite, Porte, Rendu};
use super::Encart;
use socle::ecran::Pastille;
use crate::catalogue::{Ecran, Place};

// LA DESIGNATION d'une declaration (`designee`) : la DSN ou la DPAE d'un mois, ou un signalement ecrit.
const QUOI: Legende = dit("DPAE ou DSN", "la déclaration (un signalement est une DSN)");
const ETABLISSEMENT: Legende = dit("Établissement", "le NIC de l'établissement (DSN), le principal sinon");
const ENGAGEMENTS: Legende = dit("Embauches", "seulement ces embauches (DPAE) : [{salarie, numero}]");
const SIGNALEMENT: Legende = dit("Signalement", "un signalement écrit, tel que sa route le rend (sorties/<mois>/<nom>), à la place du mois");
/// L'exemple : la DPAE de novembre, que `depot-apercu` ecrit.
const DPAE_DE_L_EXEMPLE: &str = r#"{"quoi":"dpae","mois":"2026-11"}"#;
const ILLISIBLE_FICHIER: Refus = Refus { classe: Classe::FichierAbsent, corriger: "le signalement : le fichier que sa route a rendu" };

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::DepotApercu,
        geste: "Écrire ou reprendre la DSN ou la DPAE du mois ; dire ce qu'elle déclare.",
        charge: &Designation::CHARGE,
        exemple: DPAE_DE_L_EXEMPLE,
        rend: "le fichier (mode, mois, deja_depose, repetition : où en est son test), phrase, demande (du mot de passe, avant le dépôt réel) ; la boîte : titre (la déclaration et son mois), fermer, encarts (d'une DSN, l'encart de son état en tête : prête, à faire, bloquée ou déposée, ce qu'elle est, et chaque chose vraie, la comparaison à la paie, les avertissements de son écriture, le test, ce qui ferme le réel ; d'une DPAE, ce qu'elle déclare, ce que l'écriture a dit, où en est son test, pourquoi le réel n'est pas ouvert), tableaux (d'une DSN, les contrats, puis les prélèvements, organisme, montant et date, ce qu'ils paient et ce qui fixe la date dans le « i », et leur total ; d'une DPAE, les embauches), rangs (les contrats de la paie absents du fichier ; ce que le certificat dit de chaque personne), gestes, à la fin (« Voir le fichier », fichier-de-la-declaration, son mois et son nom ; puis les dépôts ouverts maintenant, chacun un geste de deposer : le principal par son rang, le test, ou le réel une fois le test conforme ; le réel sans test, avec son motif), attendre (un test qui attend son compte rendu : bilan-repetition, sa charge, dans relire_ms ; puis relire)",
        refus: &[ILLISIBLE_FICHIER, MANQUE, OPERATION, CASE_EXIGEE],
        acte: Acte::Ecrit,
        phrase: 300,
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::FichierDeLaDeclaration,
        geste: "Montrer une DSN, une DPAE ou un signalement tel qu'il part.",
        charge: &ChargeDuFichier::CHARGE,
        // La DPAE de novembre, sous le nom que lui donne l'exemple de `depot-apercu` (celui que lit aussi l'exemple de
        // `piece-partie`).
        exemple: r#"{"mois":"2026-11","fichier":"DPAE_Novembre2026.txt"}"#,
        rend: "phrase ; la boîte : titre (le nom du fichier), fermer, rangs (le fichier lui-même, qui s'ouvre avec les outils de l'ordinateur ou se télécharge), tableaux (le fichier en clair, dans son ordre : à gauche, ce que dit chaque morceau, précédé de ce qu'il est ; à droite, le morceau tel qu'il est écrit, en légende et colonne du fichier ; d'une DSN ou d'un signalement, une ligne par rubrique et une partie par bloc ; d'une DPAE, une ligne par zone remplie, les blancs qui la suivent compris, et une partie par embauche quand il y en a plusieurs)",
        refus: &[
            crate::catalogue::FORME,
            Refus { classe: Classe::Refuse, corriger: "le fichier : une DSN, une DPAE ou un signalement des sorties du mois ; rien n'est lu" },
            Refus { classe: Classe::FichierAbsent, corriger: "le fichier et son mois : ceux que rend le geste « Voir le fichier »" },
            Refus { classe: Classe::Illisible, corriger: "l'archive de l'exercice, que la phrase dit illisible" },
            Refus { classe: Classe::Disque, corriger: "le fichier, que la phrase dit illisible" },
        ],
        acte: Acte::Lit,
        phrase: 120,
        // La boîte du dépôt la rend en geste (« Voir le fichier »), et la frise d'un mois en action (le fichier envoyé) :
        // elle s'ouvre en boîte.
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::Deposer,
        geste: "Déposer la DSN ou la DPAE du mois : en test, ou en réel après son test.",
        charge: &ChargeDeposer::CHARGE,
        exemple: DPAE_DE_L_EXEMPLE,
        rend: "le dépôt : accepté ou non, le retour de l'organisme, ses suites (chaque demande de taux), phrase ; ce qui suit se lit dans le cadre du mois (etat-du-mois, ou_en_est)",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel, tapé par un humain ; rien n'est parti" },
            Refus { classe: Classe::RepetitionManquante, corriger: "déposer d'abord ce fichier en test" },
            Refus { classe: Classe::DsnDejaDeposee, corriger: "rien, ou renvoyer avec forcer si l'annule-et-remplace est voulu ; a_part : etat, confirmer (titre, non, oui, la case cle)" },
            ILLISIBLE_FICHIER,
            OPERATION,
            CASE_EXIGEE,
        ],
        acte: Acte::Engage,
        phrase: 400,
        // `depot-apercu` la rend en gestes (`depots_ouverts`).
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::SuivreDepot,
        geste: "Après un dépôt réel, relever les retours et dire s'il est passé ou refusé.",
        charge: &ChargeSuivre::CHARGE,
        exemple: r#"{"quoi":"dpae"}"#,
        rend: "fini, passe, refuse, a_dire (ce que le relevé a à dire : incidents, a_faire), phrase et couleur ; pas tranché, dans les dix minutes du dépôt : apres (attendre), la relire dans relire_ms",
        refus: &[MANQUE],
        acte: Acte::Ecrit,
        phrase: 80,
        // Le bandeau la suit après un dépôt réel parti en fond (`envois_en_fond::a_suivre`).
        ecran: Ecran::SansEcran,
    },
    Fiche {
        route: Route::BilanRepetition,
        geste: "Dire où en est le test de la DSN ou de la DPAE ; chercher son compte rendu.",
        charge: &Designation::CHARGE,
        exemple: DPAE_DE_L_EXEMPLE,
        rend: "etat (testee : le réel peut partir ; en_test ; test_refuse, et son motif ; ecrite), titre et phrase de l'encart, conforme, a_dire (ce que le relevé a à dire : incidents, a_faire) ; en test, dans les cinq minutes du test : apres (attendre), la relire dans relire_ms",
        refus: &[ILLISIBLE_FICHIER, MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 500,
        // La boîte du dépôt l'appelle quand elle attend le compte rendu du test (`attendre`).
        ecran: Ecran::SansEcran,
    },
];

// ------------------------------------------------------------------ les formes

/// CE QUI SE DEPOSE : la DPAE ou la DSN (un signalement est une DSN).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quoi {
    Dpae,
    Dsn,
}

impl socle::liste::ListeFermee for Quoi {
    const TOUTES: &'static [Quoi] = &[Quoi::Dpae, Quoi::Dsn];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            Quoi::Dpae => "DPAE",
            Quoi::Dsn => "DSN",
        })
    }
}

impl Quoi {
    /// Sa sorte au journal des envois.
    pub(crate) fn acte(self) -> documents::Acte {
        match self {
            Quoi::Dpae => documents::Acte::Dpae,
            Quoi::Dsn => documents::Acte::Dsn,
        }
    }
}

/// Une embauche que la charge designe : le salarie et le numero du contrat de son engagement.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmbaucheDesignee {
    pub(crate) salarie: IdSalarie,
    pub(crate) numero: NumeroContrat,
}

/// Dans une charge, elle se dit d'un objet (`{salarie, numero}`).
impl ValeurDeLaCharge<ParSaForme> for EmbaucheDesignee {
    const FORME: Forme = Forme::Objet;
}

charge! {
    /// LA DESIGNATION D'UNE DECLARATION, la charge de `depot-apercu` et de `bilan-repetition` : la DSN ou la DPAE d'un
    /// mois (`mois`, et l'etablissement d'une DSN, les embauches d'une DPAE), ou un signalement ecrit (`fichier`). C'est
    /// aussi la charge du geste qui ouvre la boite du depot (`etapes::Action`).
    #[derive(Debug, Clone, Serialize)]
    pub struct Designation {
        pub(crate) quoi: Quoi = QUOI,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) mois: Option<Mois> = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) etablissement: Option<Nic> = ETABLISSEMENT,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) engagements: Option<Vec<EmbaucheDesignee>> = ENGAGEMENTS,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) fichier: Option<CheminRelatif> = SIGNALEMENT,
    }
}

impl Designation {
    /// La declaration du mois `mois`.
    pub fn du_mois(quoi: Quoi, mois: Mois) -> Designation {
        Designation { quoi, mois: Some(mois), etablissement: None, engagements: None, fichier: None }
    }

    /// Le signalement ecrit `fichier`.
    pub fn du_fichier(fichier: CheminRelatif) -> Designation {
        Designation { quoi: Quoi::Dsn, mois: None, etablissement: None, engagements: None, fichier: Some(fichier) }
    }

    /// L'etablissement nomme (son NIC), s'il l'est.
    fn nic(&self) -> Option<&Nic> {
        self.etablissement.as_ref()
    }
}

charge! {
    motdepasse = crate::declaration::dit("Mot de passe du logiciel", "pour un dépôt réel : le mot de passe du logiciel ; sans lui, le moteur le demande à un humain");
    /// La charge de `deposer` : la designation, et ce que le depot demande (le reel, l'annule-et-remplace voulu, le
    /// motif d'un reel sans test) ; absents, ils ne sont pas demandes. Le mot de passe du logiciel est a l'enveloppe.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDeposer {
        quoi: Quoi = QUOI,
        #[serde(skip_serializing_if = "Option::is_none")]
        mois: Option<Mois> = legendes::MOIS,
        #[serde(skip_serializing_if = "Option::is_none")]
        etablissement: Option<Nic> = ETABLISSEMENT,
        #[serde(skip_serializing_if = "Option::is_none")]
        engagements: Option<Vec<EmbaucheDesignee>> = ENGAGEMENTS,
        #[serde(skip_serializing_if = "Option::is_none")]
        fichier: Option<CheminRelatif> = SIGNALEMENT,
        #[serde(skip_serializing_if = "Option::is_none")]
        mode: Option<Mode> = dit("Test ou réel", "le réel demande le mot de passe du logiciel, tapé par un humain au moment de l'acte"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) forcer: Option<bool> = dit("Annule et remplace", "vrai : l'annule-et-remplace d'une DSN déjà déposée, après l'avertissement"),
        #[serde(skip_serializing_if = "Option::is_none")]
        contournement: Option<String> = dit("Motif d'un dépôt réel sans test", "le motif écrit d'un dépôt réel sans test").longue(),
    }
}

impl ChargeDeposer {
    /// Le depot de la declaration `d` en `mode`, sans rien de plus demande.
    fn du_mode(d: Designation, mode: Mode) -> ChargeDeposer {
        let Designation { quoi, mois, etablissement, engagements, fichier } = d;
        ChargeDeposer { quoi, mois, etablissement, engagements, fichier, mode: Some(mode), forcer: None, contournement: None }
    }
}

/// Un depot que la boite du depot ouvre : un geste de la route `deposer`.
pub(crate) type GesteDuDepot = crate::imprevus::GesteDeRoute<ChargeDeposer>;

// Les libelles des depots, en constantes : un texte fautif ne compile pas (`Affiche::new`).
const ENVOYER_LE_TEST: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Envoyer le test");
const ENVOYER_LE_REEL: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Envoyer le réel");
const SANS_TEST: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Envoyer sans test");

/// LES DEPOTS OUVERTS MAINTENANT pour la declaration `d`, dans l'ordre de la boite : les gestes (le principal par son
/// rang), le reel sans test, et pourquoi le reel n'est pas ouvert quand il ne l'est pas. Le test s'ouvre toujours ; le
/// reel, pour un fichier code reel (`mode`), quand le test de ce contenu est revenu conforme (`testee`) -- c'est ce que
/// `deposer` exige avant tout depot reel (`depot_acte::exiger_repetition`) -- et il devient le principal ; avant, le
/// test est le principal, et le reel part sans test avec un motif ecrit. `demande` : le mot de passe du logiciel que le
/// reel exige.
fn depots_ouverts(
    d: &Designation,
    mode: Option<Mode>,
    testee: bool,
    demande: &Option<compagnie::demande::DemandeDuMotDePasse>,
    embauche_deja_declaree: bool,
) -> (Vec<GesteDuDepot>, Option<GesteDuDepot>, Option<Phrase>) {
    let test = GesteDuDepot::sans_cases(Route::Deposer, ChargeDeposer::du_mode(d.clone(), Mode::Test), ENVOYER_LE_TEST);
    if mode != Some(Mode::Reel) {
        return (vec![test.principal()], None, None);
    }
    // Une embauche deja declaree ne repart pas : `deposer` le refuse (`depot_acte::poster_dpae`), et le reel ne s'offre pas.
    if embauche_deja_declaree {
        return (vec![test.principal()], None, Some(Phrase::fixe("Le réel ne s'ouvre pas : ce fichier porte une embauche déjà déclarée.")));
    }
    let reel = ChargeDeposer::du_mode(d.clone(), Mode::Reel);
    if !testee {
        let sans_test = GesteDuDepot::avec_cases(
            Route::Deposer,
            reel,
            SANS_TEST,
            vec![crate::declaration::cle!(ChargeDeposer, contournement)],
            crate::imprevus::ValeursDeDepart::default(),
            crate::imprevus::ChoixDesCases::default(),
        )
        .disant(vec!["Ce contenu n'est pas revenu conforme d'un test.".to_string()])
        .disant_de(
            crate::declaration::cle!(ChargeDeposer, contournement),
            "Si le service de test est indisponible et que l'échéance ne peut pas attendre, le réel part avec un motif écrit (dix caractères au moins) : ce qui empêchait le test, noté au journal des dépôts.".to_string(),
        )
        .exigeant(demande.clone());
        // Le geste « Envoyer sans test » dit lui-meme quand le reel part sans test : rien ne le redit.
        return (vec![test.principal()], Some(sans_test), None);
    }
    // Une DSN reelle deja partie pour ce mois : c'est `deposer` qui le refuse (`DsnDejaDeposee`), a lui seul ; le renvoi
    // ne s'offre jamais d'avance.
    let principal = GesteDuDepot::sans_cases(Route::Deposer, reel, ENVOYER_LE_REEL).principal();
    (vec![test, principal.exigeant(demande.clone())], None, None)
}

charge! {
    /// La charge de `suivre-depot` : ce qui est parti (`flux`, tel que `deposer` le rend ; absent, tout flux) et son mois.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeSuivre {
        pub(crate) quoi: Quoi = QUOI,
        /// Tel que `deposer` le rend : `null` quand le depot n'a pas de flux.
        pub(crate) flux: Option<envois::retours::IdDeFlux> = dit("Flux", "le flux du dépôt, tel que deposer le rend"),
        pub(crate) mois: Option<Mois> = legendes::MOIS,
    }
}

/// Le depot reel d'une DSN, tel que la demande du mot de passe le dit : sa nature, et son mois, ou le jour de
/// l'evenement d'un signalement. L'apercu et le depot le disent par ici.
pub(crate) fn geste_dsn(nature: droit::nature_declaration::NatureDeLaDeclaration, mois: Mois, evenement: Option<Jour>) -> String {
    match evenement {
        Some(j) => format!("déposer en réel : {} du {}", nature.libelle(), j.jj_mm_aaaa()),
        None => format!("déposer en réel : {} {}", nature.libelle(), socle::texte::de(&mois.libelle(Graphie::Accentuee))),
    }
}

/// Le depot reel d'une DPAE, tel que la demande du mot de passe le dit.
pub(crate) fn geste_dpae(mois: Option<Mois>) -> String {
    match mois {
        Some(m) => format!("déposer en réel la DPAE {}", socle::texte::de(&m.libelle(Graphie::Accentuee))),
        None => "déposer en réel la DPAE".to_string(),
    }
}

/// CE QUE LA BOITE DU DEPOT DIT, autour de ce que le fichier declare (`A`, l'apercu d'une DSN ou d'une DPAE) : sa
/// phrase, la demande du mot de passe du depot reel, les phrases pour `moteur route --texte`, et la boite telle qu'elle
/// se montre (`ecran_du_depot`).
#[derive(Debug, Serialize)]
pub(crate) struct Dit<A> {
    phrase: Phrase,
    #[serde(skip_serializing_if = "Option::is_none")]
    demande: Option<compagnie::demande::DemandeDuMotDePasse>,
    phrases: Vec<Phrase>,
    #[serde(flatten)]
    apercu: A,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranDuDepot>,
}

/// L'ECRAN DE LA BOITE DU DEPOT : ses gestes sont ceux de `deposer` ; ce qu'il attend (le compte rendu du test) se
/// cherche par `bilan-repetition`, sur la designation.
///
/// Boîte du dépôt d'une DSN ou d'une DPAE, rendue par `depot-apercu` : l'écran, sa charge (le dépôt, ou la désignation
/// qu'attend le bilan d'un test) ; ce qu'une DSN déclare, tel que la boîte le montre (l'encart d'état en tête,
/// `ApercuDsn::encart_d_etat` : la comparaison à la paie, les avertissements de l'écriture, le test, ce qui ferme le
/// réel ; puis les contrats, les prélèvements et leur total) ; ce que dit l'encart d'état, une couleur pour un état
/// (prêt, à faire, bloqué) et sa phrase ; la déclaration qu'une charge désigne par son fichier, une DSN, une DPAE ou un
/// signalement des sorties d'un mois (`sorties/<mois>/<nom>`), et rien d'autre ; voir le fichier tel qu'il part, sans
/// rien y changer, par la route `fichier-de-la-declaration` (sa charge, le mois et le nom ; sa réponse, la boîte qui le
/// montre en clair, `declarations::en_clair`, et le fichier qui s'ouvre ou se télécharge) ;
/// `routes::depots::ChargeDuDepot` ; `routes::apercu_dsn::CeQuElleDeclare` ; `routes::depots::DeclarationEcrite` ;
/// `routes::apercu_dsn::CeQueDitLEtat` ; `routes::depots::ChargeDuFichier` ; `routes::depots::FichierDeLaDeclaration`.
pub(crate) type EcranDuDepot = crate::ecran::EcranRendu<ChargeDuDepot, droit::fiche::CaseDeFiche, crate::imprevus::ValeursDeDepart, crate::imprevus::ChoixDesCases>;

/// La charge d'un geste de la boite du depot, ou de ce qu'elle attend.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDuDepot {
    Deposer(ChargeDeposer),
    Designation(Designation),
    Fichier(ChargeDuFichier),
}

charge! {
    /// La charge de `fichier-de-la-declaration` : une declaration des sorties d'un mois, son mois et son nom seul, comme
    /// la piece partie d'un mois (`documents::ChargePiecePartie`) ; un nom ne mene a rien d'autre (`DeclarationEcrite`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDuFichier {
        mois: Mois = legendes::MOIS,
        #[serde(deserialize_with = "socle::fichiers::ecrit_ailleurs::nom")]
        fichier: NomDeFichier = dit("Fichier", "le nom de la DSN, de la DPAE ou du signalement, dans les sorties du mois"),
    }
}

impl ChargeDuFichier {
    /// LA DSN, LA DPAE OU LE SIGNALEMENT `fichier` DES SORTIES DE `mois`, a montrer en clair, quand il y est. Aucun pour un
    /// fichier d'une autre sorte (un document, un courriel), ni pour une declaration dont le fichier manque : ils s'ouvrent
    /// par `piece-partie`, qui refait une piece absente (`depart::piece_partie`) ; le visualiseur ne fait que lire.
    pub(crate) fn d_une_declaration(racine: &Path, mois: Mois, fichier: &NomDeFichier) -> R<Option<ChargeDuFichier>> {
        match SorteDePieceProduite::du_nom(fichier.texte()) {
            Some((s, _)) if s.est_une_declaration() => {
                let la = documents::sorties_du_mois::SortiesDuMois::du_mois(racine, mois)?.existe(documents::DossierDuMois::Sorties, fichier)?;
                Ok(la.then(|| ChargeDuFichier { mois, fichier: fichier.clone() }))
            }
            _ => Ok(None),
        }
    }
}

/// « Voir le fichier » : le geste de la boite du depot qui ouvre le fichier tel qu'il part (`fichier-de-la-declaration`).
const VOIR_LE_FICHIER: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Voir le fichier");

/// Le geste « Voir le fichier » de la declaration `d`, en bouton secondaire : son mois et son nom, jamais un chemin.
fn voir_le_fichier(d: &DeclarationEcrite) -> crate::imprevus::GesteDeRoute<ChargeDuFichier> {
    let charge = ChargeDuFichier { mois: d.mois, fichier: d.nom.clone() };
    crate::imprevus::GesteDeRoute::sans_cases(Route::FichierDeLaDeclaration, charge, VOIR_LE_FICHIER).secondaire()
}

/// La reponse de `fichier-de-la-declaration` : sa phrase, et la boite qui montre le fichier tel qu'il part.
#[derive(Debug, Serialize)]
pub(crate) struct FichierDeLaDeclaration {
    phrase: Phrase,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<crate::ecran::EcranRendu<crate::SansCharge>>,
}

impl Dite for FichierDeLaDeclaration {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `fichier-de-la-declaration` : la declaration, trouvee a la porte des sorties de son mois (`DeclarationEcrite::ouvrir`),
/// lue telle qu'elle est, rien n'y change. Une DSN et une DPAE s'ecrivent en latin-1 (`declarations::dsn`, en tete :
/// « ecrites en latin-1 » ; la DPAE, `latin1`) : chaque octet est son caractere. Elle se montre en clair
/// (`declarations::en_clair`, `en_clair`), et le fichier lui-meme s'ouvre avec les outils de l'ordinateur, ou se
/// telecharge dans un navigateur (Leandre, 19/12/2026 : « un bouton aussi pour télécharger le fichier […] ou pour le
/// voir avec les outils de l'ordinateur ») : le document du mois de son rang (`OuEstLeDossier::document_du_mois`).
fn fichier_de_la_declaration(ctx: &Contexte, c: ChargeDuFichier) -> R<FichierDeLaDeclaration> {
    let d = DeclarationEcrite::de(c.mois, c.fichier)?;
    let texte = socle::texte::texte_latin1(&lire_octets(&d.ouvrir(&ctx.racine)?)?);
    let rangees = if d.sorte == SorteDePieceProduite::Dpae { declarations::en_clair::dpae(&texte) } else { declarations::en_clair::dsn(&texte)? };
    let fichier = crate::ecran::DossierDuRang {
        dit: String::new(),
        ou: crate::ecran::OuEstLeDossier::document_du_mois(d.chemin()),
        ouvrir: "Ouvrir le fichier",
    };
    let ecran = crate::ecran::EcranRendu {
        rangs: vec![crate::ecran::RangDeLEcran { dossiers: vec![fichier], ..crate::ecran::RangDeLEcran::dit(String::new(), Vec::new()) }],
        tableaux: vec![en_clair(rangees)],
        ..crate::ecran::EcranRendu::vide()
    };
    Ok(FichierDeLaDeclaration {
        phrase: socle::phrase!("Le fichier tel qu'il part : rien n'y change."),
        boite: crate::ecran::EcranEnBoite {
            titre: d.nom.texte().to_string(),
            fermer: crate::FERMER,
            se_ferme_apres_un_geste: false,
            ecran,
        },
    })
}

/// LA DECLARATION EN CLAIR (`declarations::en_clair::RangeeEnClair`), dans le tableau de la charte : a gauche, ce que dit
/// chaque morceau du fichier, precede de ce qu'il est ; a droite, le morceau tel qu'il est ecrit ; chaque partie (un
/// bloc, une embauche) sous son titre.
fn en_clair(rangees: Vec<declarations::en_clair::RangeeEnClair>) -> socle::ecran::TableauRendu {
    use declarations::en_clair::RangeeEnClair;
    use socle::ecran::{ColonneRendue, RangeeRendue, SorteDeRangee};
    let colonnes = vec![ColonneRendue::de_texte("Ce que ça veut dire"), ColonneRendue::du_fichier("Le fichier")];
    let rangees = rangees
        .into_iter()
        .map(|r| match r {
            RangeeEnClair::Partie { titre, fichier } => RangeeRendue::de(SorteDeRangee::Partie, vec![titre, fichier]),
            RangeeEnClair::Valeur { nom, dit, fichier } => {
                let rangee = RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(dit), Some(fichier)]);
                match nom {
                    Some(nom) => rangee.avec_la_legende(0, nom),
                    None => rangee,
                }
            }
        })
        .collect();
    socle::ecran::TableauRendu::de(colonnes, rangees)
}

/// LA BOITE DU DEPOT, telle qu'elle se montre : son titre (la declaration et son mois), ce que le fichier declare (ses
/// encarts, ses tableaux, ses rangs), ce que l'ecriture a dit (avertissements, puis informations), les encarts du depot
/// (ou en est le test d'une DPAE), et pourquoi le reel n'est pas ouvert -- d'une DSN, l'encart de son etat dit les
/// avertissements, le test et le reel ferme, et le depot les passe vides ; revenu conforme d'une DPAE, ce que le
/// certificat dit de chaque personne ; et, a la fin, ses gestes : voir le fichier `fichier`, puis les depots ouverts
/// (`depots_ouverts`, le reel sans test en dernier). Un test qui attend son compte
/// rendu le fait chercher (`attendre`, `bilan-repetition`) tant que son suivi n'a pas passe son delai.
#[allow(clippy::too_many_arguments)]
fn ecran_du_depot(
    fichier: &DeclarationEcrite,
    titre: String,
    declare: crate::apercu_dsn::CeQuElleDeclare<ChargeDuDepot, crate::imprevus::ValeursDeDepart, crate::imprevus::ChoixDesCases>,
    avis: (&[crate::mois::AvisVu], &[crate::mois::AvisVu]),
    encarts_du_depot: Vec<Encart>,
    repetition: &Repetition,
    depots: (Vec<GesteDuDepot>, Option<GesteDuDepot>, Option<Phrase>),
    attendre: Option<crate::ecran::AttenteDeLEcran<ChargeDuDepot>>,
) -> crate::ecran::EcranEnBoite<EcranDuDepot> {
    use socle::ecran::EtatDEcran;
    let crate::apercu_dsn::CeQuElleDeclare { mut encarts, tableaux, mut rangs } = declare;
    encarts.extend(avis.0.iter().map(|a| a.en_encart(EtatDEcran::AFaire)));
    encarts.extend(avis.1.iter().map(|a| a.en_encart(EtatDEcran::Information)));
    encarts.extend(encarts_du_depot);
    if let Some(l) = repetition.test_conforme() {
        for x in l.retours_organisme().iter().filter_map(|r| r.dpae.as_ref()).flatten() {
            let nom = [x.nom.as_deref(), x.prenom.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
            rangs.push(crate::ecran::RangDeLEcran { pastille: x.pastille.clone(), ..crate::ecran::RangDeLEcran::dit(nom, Vec::new()) }.dans(&repetition.titre));
        }
    }
    let (gestes, sans_test, reel_ferme) = depots;
    encarts.extend(reel_ferme.map(|p| Encart::de(EtatDEcran::Information, "", p.to_string())));
    // « Voir le fichier » d'abord, puis les depots.
    let gestes = std::iter::once(voir_le_fichier(fichier).parmi(ChargeDuDepot::Fichier, |v| v, |x| x))
        .chain(gestes.into_iter().chain(sans_test).map(|g| g.parmi(ChargeDuDepot::Deposer, |v| v, |x| x)))
        .collect();
    crate::ecran::EcranEnBoite {
        titre,
        fermer: "Annuler",
        se_ferme_apres_un_geste: false,
        // On lit ce qui partirait, puis on agit : les gestes viennent a la fin.
        ecran: crate::ecran::EcranRendu { encarts, gestes, gestes_a_la_fin: true, rangs, tableaux, attendre, ..crate::ecran::EcranRendu::vide() },
    }
}

/// La reponse de `depot-apercu` : ce que la DSN ou la DPAE designee declare.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum DepotApercu {
    Dsn(Dit<ApercuDsn>),
    Dpae(Dit<ApercuDpae>),
}

/// La reponse de `deposer` : le depot fait, et sa phrase.
#[derive(Debug, Serialize)]
pub(crate) struct Deposee {
    phrase: Phrase,
    #[serde(flatten)]
    fait: DepotFait,
}

/// La reponse de `suivre-depot` : le depot tranche ou non, passe ou refuse, ce que le releve a a dire, la phrase et sa
/// couleur, et s'il faut le suivre encore (`attente`).
#[derive(Debug, Serialize)]
pub(crate) struct Suivi {
    pub(crate) fini: bool,
    passe: bool,
    refuse: bool,
    a_dire: ADire,
    phrase: Phrase,
    couleur: &'static str,
    #[serde(flatten)]
    attente: AttenteDuRetour,
}

/// La reponse de `bilan-repetition` : ou en est le test (`etats::Repetition`), ce que son releve a a dire, et s'il faut
/// relire encore son compte rendu (`attente`).
#[derive(Debug, Serialize)]
pub(crate) struct BilanDuTest {
    #[serde(flatten)]
    repetition: Repetition,
    a_dire: ADire,
    #[serde(flatten)]
    attente: AttenteDuRetour,
}

/// CE QU'ON ATTEND D'UN DEPOT QUI N'EST PAS TRANCHE : la route se relit (`ecran::Attente`) tant que
/// le depot (`depuis`, sa ligne du journal) a moins que le delai de son suivi (`SuiviDuRetour`) ; passe ce delai, elle
/// ne le dit plus (chaque relecture va chercher les retours chez l'organisme : rien ne tourne sans fin) et le releve
/// ordinaire rangera le retour. Une compagnie fictive se relit plus vite : ses retours sont joues. Rien quand le depot est
/// tranche, ou quand sa ligne ne dit que son jour.
#[derive(Debug, Default, Serialize)]
pub(crate) struct AttenteDuRetour {
    #[serde(flatten)]
    attente: Option<crate::ecran::Attente>,
}

/// LE SUIVI D'UN RETOUR : apres un depot reel, son bilan (dix minutes, toutes les quinze secondes) ; apres un test, son
/// compte rendu (cinq minutes, toutes les dix secondes).
#[derive(Debug, Clone, Copy)]
enum SuiviDuRetour {
    DuDepotReel,
    DuTest,
}

impl AttenteDuRetour {
    /// Dans combien de temps le retour se cherche encore ; rien : il ne s'attend plus.
    fn relire_ms(&self) -> Option<u64> {
        self.attente.map(|a| a.relire_ms())
    }

    fn de(fictive: bool, suivi: SuiviDuRetour, tranche: bool, depuis: Option<socle::paris::InstantOuJour>) -> AttenteDuRetour {
        let Some(socle::paris::InstantOuJour::Instant(depuis)) = depuis.filter(|_| !tranche) else { return AttenteDuRetour::default() };
        let (delai_s, relire_ms, relire_fictive_ms) = match suivi {
            SuiviDuRetour::DuDepotReel => (600, 15_000, 4_000),
            SuiviDuRetour::DuTest => (300, 10_000, 3_000),
        };
        let maintenant = socle::temps::secondes();
        if maintenant.depuis(depuis).is_some_and(|d| d.as_secs() >= delai_s) {
            return AttenteDuRetour::default();
        }
        AttenteDuRetour { attente: Some(crate::ecran::Attente::dans(if fictive { relire_fictive_ms } else { relire_ms })) }
    }
}

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::DepotApercu => en_json(depot_apercu(ctx, charge.lire()?)?),
        Route::FichierDeLaDeclaration => en_json(fichier_de_la_declaration(ctx, charge.lire()?)?),
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for DepotApercu {
    fn phrase(&self) -> &Phrase {
        match self {
            DepotApercu::Dsn(d) => &d.phrase,
            DepotApercu::Dpae(d) => &d.phrase,
        }
    }
}

impl Dite for Deposee {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Suivi {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for BilanDuTest {
    fn phrase(&self) -> &Phrase {
        &self.repetition.phrase
    }
}

/// CE QUE LA BOITE DU DEPOT D'UNE DPAE DIT DU FICHIER, encart par encart, dans l'ordre ou elle les montre : les
/// embauches deja declarees, le fichier code envoi de test ; deja deposee en reel, cela seul. Celle d'une DSN le dit dans l'encart
/// de son etat (`ApercuDsn::encart_d_etat`).
fn encarts_du_depot(a: &ApercuDpae) -> Vec<Encart> {
    let mut e = Vec::new();
    // Deja deposee en reel, ses embauches sont celles qu'elle a declarees elle-meme : rien n'est a reecrire.
    if let Some(deja) = &a.deja_depose {
        e.push(Encart::de(socle::ecran::EtatDEcran::Fait, crate::apercu_dsn::deja_depose_le(deja, "Déposée"), "La déposer de nouveau ne déclare rien de plus."));
        return e;
    }
    let deja = a.embauches.iter().filter(|x| x.deja_declaree).count();
    if deja > 0 {
        e.push(Encart::de(
            socle::ecran::EtatDEcran::AFaire,
            format!("{} déjà envoyée{}", socle::ecran::compte(deja, "embauche", "embauches"), if deja > 1 { "s" } else { "" }),
            "Une embauche ne se déclare qu'une fois : écrivez les DPAE du mois de nouveau, pour celles qui restent à déclarer.",
        ));
    }
    if a.mode != Some(Mode::Reel) {
        e.push(Encart::de(socle::ecran::EtatDEcran::Information, ENVOI_DE_TEST.0, ENVOI_DE_TEST.1));
    }
    e
}

/// CE QUE DIT UN FICHIER CODE ENVOI DE TEST, son titre et sa phrase : la boite d'une DPAE le dit en encart, celle d'une
/// DSN dans l'encart de son etat.
pub(crate) const ENVOI_DE_TEST: (&str, &str) =
    ("Envoi de test", "Le fichier est codé envoi de test : déposé pour de vrai, il ne déclarerait rien et rien ne serait conservé.");

/// LES PASTILLES DES LIGNES DU JOURNAL QUE CES ROUTES RENDENT (`routes::pastille`) : la ligne d'un certificat de
/// conformite DPAE (`enregistree`) des retours d'un depot, enregistree, faite ; deja existante, une information ;
/// refusee, refusee.
fn poser_les_pastilles(v: &mut Option<Ligne>) {
    v.iter_mut().for_each(etats::poser_les_pastilles);
}

/// Les pastilles des lignes du journal qu'un test porte (`poser_les_pastilles`).
fn pastilles_du_test(r: &mut Repetition) {
    r.lignes_mut().for_each(etats::poser_les_pastilles);
}

// ------------------------------------------------------------------ outils

#[track_caller]
fn refus(m: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, m)
}

fn ecrire_texte(chemin: &Path, texte: &str) -> R<()> {
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e))?;
    }
    std::fs::write(chemin, texte).map_err(|e| socle::echec::du_disque(&chemin, &e))
}

// ------------------------------------------------------------------ dpae

/// Les noms `DPAE_<etiquette>_AAAAMMJJ-HHMM.txt` d'un dossier, du plus grand au plus petit
/// (le plus récent d'abord). Un dossier absent n'en a aucun ; un dossier qui ne se lit pas se refuse.
fn fichiers_partiels(dossier: &Path, etiq: &str) -> R<Vec<PathBuf>> {
    let debut = format!("{}{}_", SorteDePieceProduite::Dpae.prefixe(), etiq);
    let lecture = match std::fs::read_dir(dossier) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(socle::fichiers::panne(&e, dossier)),
    };
    let mut out = Vec::new();
    for e in lecture {
        let e = e.map_err(|x| socle::fichiers::panne(&x, dossier))?;
        let Some(nom) = e.file_name().to_str().map(str::to_string) else { continue };
        let Some(reste) = nom.strip_prefix(&debut) else { continue };
        let Some(reste) = reste.strip_suffix(".txt") else { continue };
        let c: Vec<char> = reste.chars().collect();
        // `AAAAMMJJ-HHMM`, et `AAAAMMJJ-HHMM-N` : le nom que prend un fichier partiel quand un autre porte deja le sien
        // dans la meme minute (`nom_libre_du_partiel`).
        let rang_ok = c.len() == 13 || (c.len() > 14 && c[13] == '-' && c[14..].iter().all(char::is_ascii_digit));
        if c.len() >= 13 && c[8] == '-' && rang_ok {
            out.push(e.path());
        }
    }
    out.sort();
    out.reverse();
    Ok(out)
}

/// La marque `_AAAAMMJJ-HHMM` d'un fichier partiel ecrit maintenant.
fn marque_a_la_minute() -> String {
    let maintenant = socle::temps::secondes().a_la_seconde();
    format!("_{}-{}", maintenant.jour_de_paris().aaaammjj(), socle::paris::ecrit::heure_minute(maintenant, ""))
}

/// La marque `_AAAAMMJJ-HHMM` d'un fichier partiel, suivie de `-2`, `-3`... tant que `DPAE_<etiq><marque>.txt` existe deja.
pub(crate) fn nom_libre_du_partiel(dossier: &Path, etiq: &str, marque: &str) -> String {
    let mut essai = marque.to_string();
    let mut rang = 2;
    while dossier.join(format!("{}{}{}.txt", SorteDePieceProduite::Dpae.prefixe(), etiq, essai)).exists() {
        essai = format!("{}-{}", marque, rang);
        rang += 1;
    }
    essai
}

fn latin1(octets: &[u8]) -> String {
    octets.iter().map(|&o| o as char).collect()
}

/// Le code Urssaf que la DPAE de cette compagnie porte.
fn code_urssaf(ent: &droit::fiche::ChampsEntreprise) -> R<declarations::urssaf::CodeUrssafDpae> {
    if let Some(ecrit) = ent.code_urssaf.portee() {
        return declarations::dpae::code_urssaf_saisi(ecrit);
    }
    let base = declarations::urssaf::base()?;
    let territoire = ent.code_postal.portee().and_then(|cp| base.du_code_postal(cp));
    territoire.ok_or_else(|| {
        droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::CodeUrssaf)
            .refus(Classe::SaisieIncomplete, "L'Urssaf de la compagnie ne se lit pas dans son code postal : il manque son code Urssaf.")
    })
}

/// `Embauche` de la DPAE, lue d'une paie sans montants.
fn embauche_dpae(p: &Paie, spectacle: bool) -> Embauche {
    Embauche {
        salarie: p.salarie.clone(),
        contrat: p.engagement.contrat(),
        nature: p.engagement.nature.clone(),
        spectacle: p.spectacle.clone().filter(|_| spectacle),
        periode_essai: p.engagement.ecrit.periode_essai_jours,
    }
}


/// La DPAE, due AVANT le premier jour travaille : tout le mois `le_mois`, ou les embauches `selection` (le salarie et le
/// numero du contrat de l'engagement) dans un fichier horodate a cote du complet. La phrase rendue dit combien
/// d'embauches elle declare ; la demande de taux de PAS part avec son depot (`depot_acte::deposer_dpae`).
pub(crate) fn dpae(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, le_mois: Mois, selection: Option<&[EmbaucheDesignee]>) -> R<Dpae> {
    let mois = le_mois.to_string();

    // Les engagements valides du mois (rien ne part d'un engagement en saisie), vus comme des embauches, sans relire leur
    // paie.
    let journal = envois::journal::lu(&ctx.racine)?;
    let mut data = engagement::etats::saisie_des_valides(ctx, le_mois, &journal.departs)?
        .ok_or_else(|| erreur(Classe::FichierAbsent, format!("Aucune saisie pour {}.", mois)))?;
    // LES DPAE A FAIRE DU MOIS (`Moteur::embauches_a_declarer`, la seule liste) : une embauche deja partie en DPAE
    // reelle, ou un contrat en cours depuis un mois precedent (sa DPAE part avec son premier mois), n'y est pas ; celle que
    // sa carte ne laisse pas lire y est a part. Seules les embauches a faire se lisent : une autre carte ne les ferme pas.
    let liste = crate::etapes::Moteur::nouveau(ctx, compagnie).embauches_a_declarer(Some(le_mois))?;
    let mut illisibles = liste.refusees;
    let a_faire: BTreeSet<(IdSalarie, NumeroContrat)> = liste.dues.into_iter().map(|e| (e.salarie, e.numero)).collect();
    data.engagements.retain(|c| a_faire.iter().any(|(s, n)| c.salarie.as_ref() == Some(s) && c.numero.as_ref() == Some(n)));
    let paies: Vec<Paie> = {
        let engs = engagement::engagements_de_la_saisie(ctx, compagnie, &data)?;
        engs.iter().map(|e| engagement::embauche(ctx, compagnie, e)).collect::<Result<_, _>>()?
    };
    let etiq = le_mois.etiquette();
    // Elle s'ecrit dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une annee close).
    let mut ecrite: Option<PathBuf> = None;
    let rendue = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, le_mois)?.ecrire(|sorties| {
    let sortie = documents::PieceDuMois::Dpae.dossier().sous(sorties);
    // Une embauche par son salarie et son numero de contrat ; une paie sans numero n'en a pas a declarer.
    let cle_de = |p: &Paie| -> Option<(IdSalarie, NumeroContrat)> { p.engagement.numero.as_ref().map(|n| (p.salarie.id.clone(), n.clone())) };

    let mut retenues: Vec<&Paie> = paies.iter().filter(|p| cle_de(p).is_some_and(|k| a_faire.contains(&k))).collect();
    let mut marque = String::new();
    // Ce que la phrase dit des embauches qui ne partent pas, et leurs refus, chacun avec ses cases.
    let mut attendent = String::new();
    let mut attend: Vec<Echec> = Vec::new();
    let mut illisibles_ailleurs = Vec::new();
    let en_attente = |e: Echec| e.reformuler(|p| format!("En attente : {}", p));
    if let Some(sel) = selection {
        let voulues: BTreeSet<(IdSalarie, NumeroContrat)> = sel.iter().map(|e| (e.salarie.clone(), e.numero.clone())).collect();
        let joint = |s: BTreeSet<&(IdSalarie, NumeroContrat)>| s.into_iter().map(|(a, b)| format!("{} (contrat {})", a, b)).collect::<Vec<_>>().join(", ");
        // Une embauche demandee que sa carte ne laisse pas lire attend, pour ce qu'elle est ; seule, elle refuse.
        (illisibles, illisibles_ailleurs) = illisibles.into_iter().partition(|x| voulues.iter().any(|(s, n)| *s == x.salarie && *n == x.numero));
        // Une embauche deja partie, ou sortie du mois, se dit ; elle ne ferme pas les autres.
        let hors: BTreeSet<&(IdSalarie, NumeroContrat)> =
            voulues.iter().filter(|(s, n)| !illisibles.iter().any(|x| *s == x.salarie && *n == x.numero)).filter(|k| !a_faire.contains(*k)).collect();
        if !hors.is_empty() {
            let toutes = hors.len() == voulues.len();
            let sans_dpae = format!("Aucune DPAE à faire pour : {} (déjà partie, en cours depuis un mois précédent, ou absente de la saisie de {}).", joint(hors), mois);
            if toutes {
                return Ok(Dpae::Rien(format!("{} Rien n'est écrit.", sans_dpae)));
            }
            attendent = format!(" {}", sans_dpae);
        }
        retenues.retain(|p| cle_de(p).is_some_and(|k| voulues.contains(&k)));
        marque = marque_a_la_minute();
    }
    if retenues.is_empty() && !illisibles.is_empty() {
        return Err(en_un_refus(illisibles.into_iter().map(|x| x.refus).collect()));
    }
    if retenues.is_empty() {
        // Ceux dont la DPAE se fera une fois valides : leur contrat commence ce mois-ci, sa nature en a une, et elle n'est
        // pas deja partie.
        let mut en_saisie = 0;
        for o in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_mois(le_mois)? {
            let carte = o.carte();
            let partie = carte.salarie.as_ref().zip(carte.numero.as_ref()).is_some_and(|(s, n)| journal.departs.de(s, n).iter().any(|d| d.envoi == engagement::departs::Envoi::Dpae));
            if !o.est_valide() && !partie && o.premier_mois() == le_mois && !crate::etapes::nature_sans_dpae(carte)? {
                en_saisie += 1;
            }
        }
        let attendent = match en_saisie {
            0 => String::new(),
            1 => " Un engagement attend sa validation : sa DPAE se fait ensuite.".to_string(),
            n => format!(" {} engagements attendent leur validation : leur DPAE se fait ensuite.", n),
        };
        return Ok(Dpae::Rien(format!("Aucune DPAE à faire en {}. Rien n'est écrit.{}", le_mois.libelle(Graphie::Accentuee), attendent)));
    }
    // LA FICHE D'UN SALARIE NE FERME PAS LA DPAE DES AUTRES : la DPAE se fait par personne, avant son embauche (code du
    // travail, L. 1221-10). Cochee ou non, l'embauche d'un salarie dont la fiche n'a pas ce que la DPAE exige attend, et
    // la phrase dit ce qui lui manque ; les autres partent, sous un nom a la minute (ce qui reste partira a cote). Quand
    // aucune ne peut partir, l'ecriture refuse et nomme tout ce qui manque (`dpae::enregistrements`).
    let lisible = |p: &Paie| ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::UnEcrit, Some(p.engagement.contrat().debut()), [&p.salarie.id], None);
    let manque = |p: &Paie| -> R<bool> {
        Ok(lisible(p).is_err() || droit::cases_des_fiches::refus_des_manques(droit::cases_des_fiches::ActeExigeant::Dpae, &[declarations::dpae::fiche_a_juger(&p.salarie)], &[])?.is_some())
    };
    let mut sans: Vec<&Paie> = Vec::new();
    let mut avec: Vec<&Paie> = Vec::new();
    for p in retenues.iter().copied() {
        if manque(p)? {
            sans.push(p);
        } else {
            avec.push(p);
        }
    }
    // Ce qui les retient, dit d'elles toutes : ce qui manque aux fiches, puis chaque valeur a saisir de nouveau.
    let ce_qui_retient = |sans: &[&Paie]| -> R<Vec<Echec>> {
        // Une personne qui a deux embauches se dit une fois.
        let mut dites = BTreeSet::new();
        let fiches: Vec<_> = sans.iter().filter(|p| lisible(p).is_ok() && dites.insert(p.salarie.id.clone())).map(|p| declarations::dpae::fiche_a_juger(&p.salarie)).collect();
        let mut illisibles: Vec<Echec> = sans.iter().filter_map(|p| lisible(p).err()).collect();
        let mut phrases = BTreeSet::new();
        illisibles.retain(|e| phrases.insert(e.phrase.clone()));
        let manques = droit::cases_des_fiches::manques_dits(droit::cases_des_fiches::ActeExigeant::Dpae, &fiches, &[])?;
        let manques = manques.map(|(cases, dit)| cases.refus(Classe::CaseExigee, format!("En attente, il manque {}.", dit)));
        Ok(manques.into_iter().chain(illisibles.into_iter().map(en_attente)).collect())
    };
    // Celles qu'on n'a pas designees et qui attendent se disent aussi : la DPAE deja ecrite des autres se rouvre sans elles
    // (`etapes`), et ne les tait pas.
    let mut non_designees: Vec<&Paie> = Vec::new();
    for p in paies.iter().filter(|p| cle_de(p).is_some_and(|k| a_faire.contains(&k)) && !retenues.iter().any(|r| std::ptr::eq(*r, *p)) && !sans.iter().any(|r| r.salarie.id == p.salarie.id)) {
        if manque(p)? {
            non_designees.push(p);
        }
    }
    let mut attend_ailleurs = ce_qui_retient(&non_designees)?;
    attend_ailleurs.extend(illisibles_ailleurs.into_iter().map(|x| en_attente(x.refus)));
    if !sans.is_empty() && !avec.is_empty() {
        attend.extend(ce_qui_retient(&sans)?);
        retenues = avec;
        marque = marque_a_la_minute();
    }
    if !illisibles.is_empty() {
        attend.extend(illisibles.into_iter().map(|x| en_attente(x.refus)));
        marque = marque_a_la_minute();
    }
    attendent.extend(attend.iter().chain(&attend_ailleurs).map(|e| format!(" {}", e.phrase)));

    // Une valeur a saisir de nouveau que la DPAE porte la refuse (`Contexte::exiger_lisible`).
    for p in &retenues {
        lisible(p)?;
    }

    // RETOURS WINDOWS, D : DEUX LIGNES IDENTIQUES d'une saisie declareraient deux fois la meme embauche : la DPAE ne se
    // produit pas, le refus dit lesquelles (salarie, jour) et qu'il faut corriger la saisie. Ni le numero de contrat ni
    // la validation ne distinguent deux lignes.
    // Chaque carte sans son numero ni sa validation : deux cartes qui ne different que par eux sont la meme embauche.
    let sans_numero: Vec<engagement::saisie::Carte> = data
        .engagements
        .iter()
        .map(|c| engagement::saisie::Carte { numero: None, valide: None, ..c.clone() })
        .collect();
    if sans_numero.len() == paies.len() {
        let retenue = |i: usize| retenues.iter().any(|r| std::ptr::eq(*r, &paies[i]));
        let mut doubles: Vec<String> = Vec::new();
        for i in 1..paies.len() {
            if retenue(i) && (0..i).any(|j| retenue(j) && sans_numero[i] == sans_numero[j]) {
                let texte = format!("{} au {}", paies[i].salarie.id, paies[i].engagement.contrat().debut().iso());
                if !doubles.contains(&texte) {
                    doubles.push(texte);
                }
            }
        }
        if !doubles.is_empty() {
            return Err(refus(format!(
                "Deux lignes identiques dans la saisie de {} déclareraient deux fois la même embauche : {}. Corrigez la saisie (une seule ligne par embauche). Rien n'est écrit.",
                mois,
                doubles.join(", ")
            )));
        }
    }

    // LE MEME CONTENU, LE MEME FICHIER : une DPAE deja ecrite qui dit la meme chose (la selection, ou tout ce qui reste a
    // declarer) se reprend telle quelle : le test qu'elle a passe vaut pour le reel (regle 10).
    let ent = ctx.entreprise_et_gabarits();
    let code = code_urssaf(&ctx.entreprise)?;
    let chemins = Chemins {
        defaut: dossier_du_code().join("modeles").join("due_tel_gabarit.txt"),
        poste: ctx.gabarits(),
    };
    let embauches: Vec<Embauche> = retenues.iter().map(|p| embauche_dpae(p, false)).collect();
    let mut f: Option<PathBuf> = None;
    {
        let parametres = Parametres {
            horodatage: socle::temps::secondes().a_la_minute(),
            code_urssaf: Some(code.clone()),
            ent: Some(&ent),
            chemins: &chemins,
        };
        let voulu = declarations::dpae::contenu(&embauches, &parametres)?;
        let voulu = latin1(&voulu);
        let mut pareils = Vec::new();
        let complet = sortie.join(format!("{}{}.txt", SorteDePieceProduite::Dpae.prefixe(), etiq));
        // LA DPAE DU MOIS DEJA PARTIE ne se recrit pas (regle 4) : ce qui reste a declarer se cherche, et s'ecrit, sous un
        // nom a la minute, a cote.
        let partiel = !marque.is_empty() || compagnie::pieces_ecrites::partie_le(&ctx.racine, &complet)?.is_some();
        let candidats = if !partiel { vec![complet].into_iter().filter(|c| c.is_file()).collect() } else { fichiers_partiels(&sortie, &etiq)? };
        for x in candidats {
            let contenu = disque::fichiers::octets(&x).map_err(|e| socle::echec::du_disque(&x, &e).reclasser(Classe::Disque))?;
            if declarations::dpae::meme_declaration(&latin1(&contenu), &voulu) {
                pareils.push(x);
            }
        }
        let mut repetes = Vec::new();
        for x in &pareils {
            let empreinte = envois::journal::empreinte_fichier(x)?;
            let nom = NomDeFichier::du(x)?;
            if etats::repetition(&journal.lignes, Quoi::Dpae.acte(), &empreinte, &nom).conforme.is_some() {
                repetes.push(x.clone());
            }
        }
        if !pareils.is_empty() {
            // Celle qui a son test conforme, sinon la plus recente.
            let choisi = match repetes.first() {
                Some(r) => r.clone(),
                None => pareils[0].clone(),
            };
            let nom = NomDeFichier::du(&choisi)?;
            marque = nom
                .texte()
                .strip_prefix(&format!("{}{}", SorteDePieceProduite::Dpae.prefixe(), etiq))
                .and_then(|r| r.strip_suffix(".txt"))
                .ok_or_else(|| socle::echec::a_la_cle(socle::du_logiciel!("Une DPAE du mois ne porte pas son nom."), "fichier", &nom).reclasser(Classe::DefautDuLogiciel))?
                .to_string();
            f = Some(choisi);
        } else if partiel && marque.is_empty() {
            marque = marque_a_la_minute();
        }
    }
    // JAMAIS PAR-DESSUS UN AUTRE (deux DPAE jouees dans la meme minute s'ecraseraient) : si le
    // nom a la minute est pris par une declaration DIFFERENTE, le fichier prend `-2`, `-3`... ; le nom ordinaire ne change pas.
    if f.is_none() && !marque.is_empty() {
        marque = nom_libre_du_partiel(&sortie, &etiq, &marque);
    }
    let recap = sortie.join(format!("{}{}{}_recapitulatif.txt", SorteDePieceProduite::Dpae.prefixe(), etiq, marque));
    let f = match f {
        Some(f) => f,
        None => {
            let cible = sortie.join(format!("{}{}{}.txt", SorteDePieceProduite::Dpae.prefixe(), etiq, marque));
            ecrire_la_dpae(ctx, &retenues, &cible, &recap, socle::temps::secondes().a_la_seconde())?;
            ecrite = Some(cible.clone());
            cible
        }
    };

    let n = retenues.len();
    Ok(Dpae::Ecrite(DpaeEcrite {
        chemin: f,
        phrase: socle::phrase!("DPAE {} écrite : {} embauche{}.{}", socle::texte::de(&le_mois.libelle(Graphie::Accentuee)), n, if n > 1 { "s" } else { "" }, attendent),
        attend,
        attend_ailleurs,
    }))
    })?;
    // Elle se note au journal des pieces ecrites une fois rangee.
    if let Some(cible) = ecrite {
        compagnie::pieces_ecrites::noter_piece_ecrite(&ctx.racine, &compagnie::pieces_ecrites::cle_de_piece(&cible), None, None, None, None)?;
    }
    Ok(rendue)
}

/// Plusieurs refus en un seul : leurs phrases a la suite, et toutes leurs cases, chacune avec son lien.
fn en_un_refus(refus: Vec<Echec>) -> Echec {
    let phrase = refus.iter().map(|e| e.phrase.as_str()).collect::<Vec<_>>().join(" ");
    let classe = refus.first().and_then(|e| e.classe);
    let mut cases = refus.iter().filter_map(|e| e.forme_a_part::<droit::fiche::CaseARemplir>().cloned());
    let a_part = cases.next().map(|mut c| {
        c.autres.extend(cases);
        socle::echec::APart::forme(c)
    });
    Echec { classe, phrase, a_part }
}

/// CE QUE `dpae` REND : la DPAE ecrite, ou rien a declarer de ce que la charge designe (tout est parti, ou rien n'est
/// valide), avec la phrase qui le dit. Ce qui manque a une embauche la fait attendre (`DpaeEcrite::attend`) ; quand
/// aucune ne peut partir, et pour deux lignes identiques, c'est un refus, jamais « rien » : celui qui depose doit le lire.
pub(crate) enum Dpae {
    Ecrite(DpaeEcrite),
    Rien(String),
}

/// La DPAE ecrite : le chemin de son fichier (son `.zip` et son recapitulatif en clair sont a cote), et la phrase qui
/// dit combien d'embauches elle declare.
pub(crate) struct DpaeEcrite {
    pub(crate) chemin: PathBuf,
    pub(crate) phrase: Phrase,
    /// Ce qui retient les autres embauches demandees, un refus par raison, avec ses cases.
    pub(crate) attend: Vec<Echec>,
    /// Ce qui retient celles du mois qu'on n'a pas demandees.
    pub(crate) attend_ailleurs: Vec<Echec>,
}

/// LES FICHIERS D'UNE DPAE : l'enregistrement de chaque embauche de `retenues` dans `cible` (et son `.zip`), horodate
/// `quand` (a Paris, a la minute) ; et son recapitulatif en clair dans `recap`.
/// Ce que `dpae` ecrit, et ce que `gestes::depart::piece_partie` refait d'une DPAE partie dont le fichier manque.
pub(crate) fn ecrire_la_dpae(ctx: &Contexte, retenues: &[&Paie], cible: &Path, recap: &Path, quand: Moment) -> R<()> {
    let ent = ctx.entreprise_et_gabarits();
    let code = code_urssaf(&ctx.entreprise)?;
    let chemins = Chemins { defaut: dossier_du_code().join("modeles").join("due_tel_gabarit.txt"), poste: ctx.gabarits() };
    let embauches: Vec<Embauche> = retenues.iter().map(|p| embauche_dpae(p, false)).collect();
    let parametres = Parametres {
        horodatage: quand.a_la_minute(),
        code_urssaf: Some(code),
        ent: Some(&ent),
        chemins: &chemins,
    };
    declarations::dpae::ecrire(&embauches, cible, &parametres, true)?;
    let pour_recap: Vec<Embauche> = retenues.iter().map(|p| embauche_dpae(p, true)).collect();
    ecrire_texte(recap, &declarations::dpae::recapitulatif(&pour_recap)?)
}


#[cfg(test)]
mod tests_dpae_partielles {
    use super::*;

    fn dossier() -> PathBuf {
        let r = documents::DossierDuMois::Sorties.dans(&crate::horloge::racine_d_essai(false), socle::forme::lire_texte("\"2026-10\"", "le mois du test").unwrap());
        std::fs::create_dir_all(&r).unwrap();
        r
    }

    #[test]
    fn deux_dpae_dans_la_meme_minute_ne_s_ecrasent_jamais() {
        // Le nom `DPAE_<mois>_<AAAAMMJJ-HHMM>.txt` est a la minute : la seconde declaration de la minute ecraserait la
        // premiere, et le depot du premier jour ne serait plus relisible tel qu'il a ete depose.
        let d = dossier();
        let marque = "_20261007-1815";
        // Cas ordinaire : le nom ne change pas.
        assert_eq!(nom_libre_du_partiel(&d, "Octobre2026", marque), marque);
        std::fs::write(d.join("DPAE_Octobre2026_20261007-1815.txt"), "premiere").unwrap();
        assert_eq!(nom_libre_du_partiel(&d, "Octobre2026", marque), "_20261007-1815-2");
        std::fs::write(d.join("DPAE_Octobre2026_20261007-1815-2.txt"), "seconde").unwrap();
        assert_eq!(nom_libre_du_partiel(&d, "Octobre2026", marque), "_20261007-1815-3");
        // Une autre minute, ou un autre mois, garde son nom.
        assert_eq!(nom_libre_du_partiel(&d, "Octobre2026", "_20261007-1816"), "_20261007-1816");
        assert_eq!(nom_libre_du_partiel(&d, "Novembre2026", marque), marque);
        // Les fichiers deja ecrits sont intacts.
        assert_eq!(std::fs::read_to_string(d.join("DPAE_Octobre2026_20261007-1815.txt")).unwrap(), "premiere");
    }
}

// ------------------------------------------------------------------------ deposer

/// CE QU'ECRIRE LA DECLARATION A DIT : les avertissements et les informations de la DSN fabriquee (`DsnFabriquee::avis`),
/// ou la phrase de la DPAE ecrite.
#[derive(Debug, Default)]
pub struct DitALEcriture {
    phrase: Option<Phrase>,
    /// Les embauches de la DPAE qui attendent (`DpaeEcrite::attend`).
    attend: Vec<Echec>,
    avertissements: Vec<crate::mois::AvisVu>,
    informations: Vec<crate::mois::AvisVu>,
}

/// LA DECLARATION QUE LA DESIGNATION DESIGNE (son chemin), et ce que son ecriture a dit. La DSN du mois (`quoi` : dsn,
/// `mois`, `etablissement`) : fabriquee depuis les engagements valides (`fabriquer_dsn`, qui reprend tel quel le fichier
/// qui dit la meme chose : le test vaut pour le reel, regle 10) ; partie en reel, celle qui est partie, sauf si elle est
/// a corriger. La DPAE du mois (`quoi` : dpae, `mois`, `engagements`) : celle de ces embauches, ou de celles qui restent
/// a declarer (`dpae`, meme reprise) ; une fois partie, il n'en reste aucune a declarer, et c'est celle qui est partie
/// (`partie`), jamais refaite (regle 4). `fichier` : un signalement ecrit, resolu ici (`DeclarationEcrite`). Le chemin rendu est
/// resolu : ce qui suit le lit tel quel. `pour` : la DSN de son depot, qui fabrique d'abord les bulletins du mois
/// qui manquent, ou de son apercu, qui n'en fabrique aucun (`depart::DsnPour`).
pub fn designee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, d: &Designation, pour: crate::gestes::depart::DsnPour) -> R<(PathBuf, DitALEcriture)> {
    // Un signalement se nomme par son fichier, la declaration du mois par son mois : les deux ne designent pas la meme.
    let (le_mois, fichier) = (d.mois, d.fichier.as_ref());
    let Some(le_mois) = le_mois else {
        let f = fichier.ok_or_else(|| sans_mois_ni_fichier())?;
        return Ok((DeclarationEcrite::du_chemin(f)?.ouvrir(&ctx.racine)?, DitALEcriture::default()));
    };
    if fichier.is_some() {
        return Err(socle::echec::a_la_cle(
            "Le fichier et le mois désignent deux déclarations : le fichier seul pour un signalement écrit, le mois seul pour la \
             déclaration du mois. Rien n'est parti.",
            "fichier",
            "mois",
        )
        .reclasser(Classe::Refuse));
    }
    if d.quoi == Quoi::Dsn {
        // UNE DSN PARTIE EN REEL NE SE REFAIT QUE SI CE QU'ELLE A EMPORTE EST A CORRIGER (regle 4) : un engagement du
        // mois change depuis, ajoute ou retire (`Moteur::etat_remplacement`, `a_envoyer`) ; sinon, c'est celle qui est
        // partie. Une DSN refusee au bilan n'est pas partie (regle 5).
        let nic = d.nic();
        let e = compagnie::etat_dsn::du_mois(ctx, le_mois, nic)?;
        if e.deposee() && !e.refusee() && !crate::etapes::Moteur::nouveau(ctx, compagnie).etat_remplacement(le_mois, nic)?.a_envoyer {
            if let Some(c) = partie(ctx, d, le_mois)? {
                return Ok((c, DitALEcriture::default()));
            }
        }
        let dsn = crate::gestes::depart::fabriquer_dsn(ctx, compagnie, le_mois, "interface", pour)?;
        let deposee = match &d.etablissement {
            Some(n) => dsn.fichiers.iter().find(|(f, _)| f.file_name().is_some_and(|x| x.to_string_lossy().contains(&format!("_{}", n)))),
            None => dsn.fichiers.first(),
        };
        let (chemin, siens) = deposee.ok_or_else(|| refus("Aucune DSN de cet etablissement ce mois-ci. Rien n'est parti."))?;
        // L'avis nomme ce que la DSN de cet etablissement declare, et ce qui vaut pour le mois.
        let (avertissements, informations) = dsn.avis(siens);
        return Ok((chemin.clone(), DitALEcriture { avertissements, informations, ..Default::default() }));
    }
    // Ce qui peut se declarer s'ecrit, le reste attend et se dit ; quand rien ne reste, c'est la DPAE partie.
    match dpae(ctx, compagnie, le_mois, d.engagements.as_deref())? {
        Dpae::Ecrite(w) => Ok((w.chemin, DitALEcriture { phrase: Some(w.phrase), attend: w.attend.into_iter().chain(w.attend_ailleurs).collect(), ..Default::default() })),
        Dpae::Rien(phrase) => partie(ctx, d, le_mois)?.map(|c| (c, DitALEcriture::default())).ok_or_else(|| refus(phrase)),
    }
}

/// CE QUI EST PARTI POUR LA DESIGNATION `d` du mois `mois`, en test ou en reel, lu au journal (`envois::journal::lu`) :
/// le fichier de la derniere ligne du mois, du meme etablissement (DSN mensuelle) ou qui ne declare que des embauches
/// designees (DPAE, quand la designation les nomme : celle qui attendait n'y est pas). Rien ne se fabrique.
fn partie(ctx: &Contexte, d: &Designation, mois: Mois) -> R<Option<PathBuf>> {
    let lignes = envois::journal::lu(&ctx.racine)?.lignes;
    // Une fiche qui ne dit pas encore son NIC n'a que son siege, et aucune DSN n'en est partie.
    let principal = ctx.entreprise.nic_principal();
    let nic = d.etablissement.as_ref().or(principal);
    let voulues: Option<BTreeSet<etats::Paire>> = d.engagements.as_ref().filter(|e| !e.is_empty()).map(|e| e.iter().map(|x| (x.salarie.clone(), Some(x.numero.clone()))).collect());
    let ligne = envois::journal::filtrer(&lignes, Some(d.quoi.acte()), Some(mois), None).rev().find(|l| match l {
        // Une ligne de DSN qui ne nomme pas son etablissement est celle de l'etablissement principal.
        Ligne::Dsn(_) => {
            let de = l.etablissement().or(principal);
            l.fichier().is_some_and(|f| matches!(SorteDePieceProduite::du_nom(f.texte()), Some((SorteDePieceProduite::Dsn, _)))) && de == nic
        }
        Ligne::Dpae(e) => voulues.as_ref().is_none_or(|v| !e.detail.embauches.is_empty() && e.detail.embauches.iter().all(|x| v.contains(&(x.salarie.clone(), x.numero.clone())))),
        // `filtrer` n'a rendu que des lignes de l'acte demande, une DSN ou une DPAE.
        Ligne::Documents(_) | Ligne::ContratSignature(_) | Ligne::ContratContresigne(_) | Ligne::RegularisationCasc(_) | Ligne::DossierSalarie(_) | Ligne::FicheDemande(_) => false,
    });
    match ligne.and_then(Ligne::fichier) {
        Some(f) => documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.fichier(documents::FichierDuJournal::Depose.dossier(), f),
        None => Ok(None),
    }
}

/// `deposer` : `motdepasse` est celui DU LOGICIEL, et il ne sert qu'a prouver la presence. Il arrive par le
/// corps du POST, il n'est ni journalise ni renvoye. `contournement` : le motif ECRIT d'un depot reel sans
/// repetition. `forcer` : l'annule-et-remplace voulu, apres l'avertissement que la page affiche sur
/// `DsnDejaDeposee` -- jamais par defaut.
///
/// Le depot poste sa lettre (`depot_acte::deposer_dsn`, `deposer_dpae`), le fichier designe dans la meme marche ; la
/// phrase se fait apres son recu, dans la marche de sa suite, ou apres ses retours (`deposee`).
pub(crate) fn deposer(escalier: &crate::guichet::Escalier, charge: &Charge) -> R<Rendu> {
    let ChargeDeposer { quoi, mois, etablissement, engagements, fichier, mode, forcer, contournement } = charge.lire()?;
    let motdepasse = charge.mot_de_passe();
    // Un depot que la charge ne demande pas reel est un test (la charge, ci-dessus : « absents, ils ne sont pas demandes »).
    let mode = match mode {
        Some(m) => m,
        None => Mode::Test,
    };
    let forcer = forcer == Some(true);
    let d = Designation { quoi, mois, etablissement, engagements, fichier };
    let pour = match mode {
        Mode::Reel => crate::gestes::depart::DsnPour::DepotReel,
        Mode::Test => crate::gestes::depart::DsnPour::Depot,
    };
    // Les embauches qui attendent se disent avec le depot des autres.
    let attend = std::cell::RefCell::new(Vec::new());
    let designer = |ctx: &Contexte| {
        let (chemin, dit) = designee(ctx, &variables_de_la_compagnie(&ctx.lu), &d, pour)?;
        attend.replace(dit.attend.into_iter().map(|e| e.phrase).collect());
        Ok(chemin)
    };
    let preuve = Preuve::du_mot_de_passe(motdepasse.cloned());
    // Le motif ecrit d'un reel sans test ; aucun motif, aucun contournement (`depot_acte::exiger_repetition`).
    let contournement: String = contournement.iter().map(|c| c.trim()).collect();
    let contournement = contournement.as_str();
    // La phrase du depot se fait dans la marche de sa suite, sur la compagnie de l'escalier.
    let suite = match quoi {
        Quoi::Dsn => depot_acte::deposer_dsn(escalier, designer, mode, Some(&preuve), "interface", releve_retours::EnvironnementNetEntreprises::Production, forcer, contournement, |ctx, fichier, fait| {
            deposee(ctx.ok(), quoi, fichier, mode, fait?, Vec::new())
        }),
        Quoi::Dpae => depot_acte::deposer_dpae(escalier, designer, mode, Some(&preuve), "interface", contournement, |ctx, fichier, fait| deposee(ctx.ok(), quoi, fichier, mode, fait, attend.take())),
    }?;
    // Une compagnie qui ne se rouvre pas pour ranger les retours ne fait pas refuser le depot parti : il se dit.
    en_json(escalier.puis_la_boite(suite, |e, parti| Ok(parti.dit(Some(Err(e)))))?)
}

/// UN DEPOT PARTI, que sa phrase attend (`deposee`) : ce qu'il est, son mode, ce qu'il a fait, et les embauches qui
/// attendent. Ses retours a aller chercher ne le font jamais refuser.
struct Parti {
    quoi: Quoi,
    mode: Mode,
    fait: depot_acte::DepotFait,
    attend: Vec<String>,
}

/// LA PHRASE DU DEPOT : ou en est son test, ou ce qu'ont dit les retours du reel s'il en a deja (ceux de la derniere
/// journee, releves en deux temps : l'aller, puis `retours_du_depot`) ; puis ses suites. Sans la compagnie (`None` : elle ne s'est pas
/// rouverte apres le depot, et ses suites le disent), seules ses suites se lisent. CE QUI EST PARTI SE DIT TOUJOURS : un
/// bilan ou des retours qui ne se lisent pas ne font pas refuser le depot parti, ils se disent a sa suite.
fn deposee(ctx: Option<&Contexte>, quoi: Quoi, fichier: &Path, mode: Mode, fait: depot_acte::DepotFait, attend: Vec<String>) -> R<std::ops::ControlFlow<Deposee, crate::guichet::ApresLaBoite<Parti, R<releve_retours::ALaBoite>, fn(&Contexte, Parti, Option<crate::gestes::releve::RelevePosee>) -> R<Deposee>>>> {
    let parti = Parti { quoi, mode, fait, attend };
    match ctx {
        Some(ctx) if mode == Mode::Test => Ok(Break(parti.dit(Some(bilan_du_fichier(ctx, quoi, fichier).map(|b| socle::phrase!("{} {}", b.titre, b.phrase)))))),
        Some(ctx) if parti.fait.ligne.nombre_de_retours() > 0 => match boite_du_depot(ctx, quoi, parti.fait.flux.clone()) {
            Ok(boite) => crate::guichet::avant_la_boite(ctx, |_| Ok((parti, boite)), retours_du_depot as _),
            Err(e) => Ok(Break(parti.dit(Some(Err(e))))),
        },
        Some(_) | None => Ok(Break(parti.dit(None))),
    }
}

/// LES RETOURS DU DEPOT, ranges (`a_dire_du_releve`) puis juges (`juger`), dans la marche de `ctx`.
fn retours_du_depot(ctx: &Contexte, parti: Parti, range: Option<crate::gestes::releve::RelevePosee>) -> R<Deposee> {
    let a_dire = a_dire_du_releve(ctx, range, "suivre-depot");
    let lu = juger(ctx, ChargeSuivre { quoi: parti.quoi, flux: parti.fait.flux.clone(), mois: Some(parti.fait.mois) }, a_dire).map(|s| s.phrase);
    Ok(parti.dit(Some(lu)))
}

impl Parti {
    /// Ce que le depot dit : ce qui s'en lit (`lu`, rien : il est parti), ou ce qui l'a empeche, puis ses suites.
    fn dit(self, lu: Option<R<Phrase>>) -> Deposee {
        let Parti { quoi, mode, mut fait, attend } = self;
        let parti = match quoi {
            Quoi::Dpae => Phrase::fixe("La DPAE est partie."),
            Quoi::Dsn => Phrase::fixe("La DSN est partie."),
        };
        let tranche = match lu {
            None => parti,
            Some(Ok(p)) => p,
            Some(Err(e)) => socle::phrase!("{} Ses retours ne se lisent pas : {}", parti, e.phrase),
        };
        let phrase = socle::phrase!("{}{}", tranche, fait.suites.iter().chain(&attend).map(|s| format!(" {}", s)).collect::<String>());
        // Ce qui suit la DSN reelle (les documents des salaries) se lit dans le cadre du mois (`etat-du-mois`, `ou_en_est`).
        etats::poser_les_pastilles(&mut fait.ligne);
        poser_les_pastilles(&mut fait.deja);
        // PARTI EN FOND, le depot reel se suit depuis le bandeau, comme la page le suit apres l'avoir attendu (`suivre-depot`).
        if mode == Mode::Reel {
            crate::envois_en_fond::a_suivre(ChargeSuivre { quoi, flux: fait.flux.clone(), mois: Some(fait.mois) });
        }
        Deposee { phrase, fait }
    }
}

// ------------------------------------------------------------------ suivre-depot

/// LA ROUTE `suivre-depot`, en escalier (`suivre_depot`).
pub(crate) fn suivre_depot_route(escalier: &crate::guichet::Escalier, charge: &Charge) -> R<Rendu> {
    en_json(suivre_depot(escalier, charge.lire()?)?)
}

/// CE QU'ON VA CHERCHER A LA BOITE apres un depot (`gestes::releve::a_la_boite`) : les retours de la derniere journee,
/// du canal de `quoi` (par son flux, pour une DPAE qui le dit) ; ce qui empeche de le lire se dit au rangement.
fn boite_du_depot(ctx: &Contexte, quoi: Quoi, flux: Option<envois::retours::IdDeFlux>) -> R<Option<R<releve_retours::ALaBoite>>> {
    let plage = releve_retours::PlageDuReleve::derniere_journee()?;
    let production = releve_retours::EnvironnementNetEntreprises::Production;
    let boite = match quoi {
        Quoi::Dpae => crate::gestes::releve::a_la_boite(ctx, plage, false, production, releve_retours::CanalDesRetours::Dpae, flux),
        Quoi::Dsn => crate::gestes::releve::a_la_boite(ctx, plage, false, production, releve_retours::CanalDesRetours::Dsn, None),
    };
    Ok(boite.transpose())
}

/// CE QUE LA RELEVE A A DIRE (`gestes::releve::rangee`), dans la marche de l'appelant : ce qu'elle laisse a faire, ou ce
/// qui l'a arretee (au nom de `route`).
fn a_dire_du_releve(ctx: &Contexte, range: Option<crate::gestes::releve::RelevePosee>, route: &str) -> ADire {
    match crate::gestes::releve::rangee(ctx, range) {
        Ok((_, dit)) => dit,
        Err(e) => crate::gestes::suites::a_dire_du_releve_arrete(&ctx.racine, route, e),
    }
}

/// `suivre_le_depot` : juste apres un depot REEL, relever ses retours (`boite_du_depot`, en deux temps :
/// `Escalier::par_la_boite`) et dire s'il est tranche (`juger`). Rien ne part.
pub(crate) fn suivre_depot(escalier: &crate::guichet::Escalier, c: ChargeSuivre) -> R<Suivi> {
    escalier.par_la_boite(|ctx| Ok((c.clone(), boite_du_depot(ctx, c.quoi, c.flux.clone())?)), |ctx, c, range| juger(ctx, c, a_dire_du_releve(ctx, range, "suivre-depot")))
}

/// LE DEPOT JUGE sur ce que ce dossier sait, retours ranges : fini quand chaque embauche du depot est passee ou refusee
/// (DPAE), quand le bilan du mois est la (DSN), ou quand rien n'est parti (aucune ligne du journal pour ce flux, ni DSN
/// du mois deposee) : il n'y a rien a attendre. `a_dire` : ce que le rangement a dit.
fn juger(ctx: &Contexte, c: ChargeSuivre, a_dire: ADire) -> R<Suivi> {
    let ChargeSuivre { quoi, flux, mois } = c;
    let dpae = quoi == Quoi::Dpae;
    let lignes = envois::journal::lu(&ctx.racine).map(|j| j.lignes)?;
    // La ligne du journal du depot que le flux nomme ; sans flux, aucune.
    let du_flux = |q: documents::Acte| flux.as_ref().and_then(|f| lignes.iter().rev().find(|l| l.acte() == q && l.flux() == Some(f)));
    let (passe, refuse, parti);
    // L'instant du depot suivi : sa ligne du journal.
    let depuis;
    // UN ENVOI QUI N'EST PAS LA MENSUELLE (un signalement : arret, fin de contrat, demande de taux) se juge sur sa propre
    // ligne et se nomme par sa nature ; la mensuelle, sur l'etat de la DSN du mois.
    let signalement = if dpae { None } else { du_flux(Quoi::Dsn.acte()).filter(|l| l.signalement()).and_then(|l| l.nature_dsn().map(|n| (l, n))) };
    if let Some((ligne, _)) = signalement {
        refuse = !ligne.accepte() || etats::refuse_par_un_retour(ligne);
        passe = !refuse && etats::bilan_conforme(ligne);
        parti = true;
        depuis = Some(ligne.quand());
    } else if dpae {
        let etat = etats::etat_des_embauches(&lignes);
        let ligne = du_flux(Quoi::Dpae.acte());
        parti = ligne.is_some();
        depuis = ligne.map(Ligne::quand);
        // Une embauche que l'etat ne connait pas (une ligne non acceptee) n'est ni passee ni refusee.
        let embauches: Vec<Option<&etats::EtatEmbauche>> = ligne
            .and_then(Ligne::dpae)
            .into_iter()
            .flat_map(|e| e.detail.embauches.iter().map(|x| etat.get(&(x.salarie.clone(), x.numero.clone()))))
            .collect();
        passe = !embauches.is_empty() && embauches.iter().all(|x| x.is_some_and(|x| x.passee));
        refuse = embauches.iter().any(|x| x.is_some_and(|x| x.refusee));
    } else {
        let ligne = du_flux(Quoi::Dsn.acte());
        depuis = ligne.map(Ligne::quand);
        let nic = ligne.and_then(Ligne::etablissement);
        // Sans son mois, rien ne dit ou en est la DSN : elle attend.
        let e = mois.map(|m| compagnie::etat_dsn::du_mois(ctx, m, nic)).transpose()?;
        passe = e.as_ref().is_some_and(|e| e.etat == compagnie::etat_dsn::Etat::Passee);
        refuse = e.as_ref().is_some_and(|e| e.refusee());
        // Partie : sa ligne au journal, ou la DSN du mois que le journal dit deposee.
        use compagnie::etat_dsn::Etat;
        parti = ligne.is_some() || e.as_ref().is_some_and(|e| matches!(e.etat, Etat::Passee | Etat::Attente | Etat::Refusee));
    }
    // Ce que l'ecran en dit, et en quelle couleur, une fois le depot tranche.
    let nom = if dpae { "La DPAE" } else { "La DSN" };
    let (phrase, etat) = if !parti {
        (socle::phrase!("{} n'est pas partie : aucun dépôt à suivre.", nom), socle::ecran::EtatDEcran::Information)
    } else if let Some((_, nature)) = signalement {
        let nom = nature.libelle();
        if passe {
            (socle::phrase!("{} — retour conforme reçu.", nom), socle::ecran::EtatDEcran::Fait)
        } else if refuse {
            (socle::phrase!("{} — refus, voir l'étape.", nom), socle::ecran::EtatDEcran::Refuse)
        } else {
            (socle::phrase!("{} — en attente du retour.", nom), socle::ecran::EtatDEcran::EnAttente)
        }
    } else if passe {
        (socle::phrase!("{} est passée — retour de l'organisme reçu.", nom), socle::ecran::EtatDEcran::Fait)
    } else if refuse {
        (socle::phrase!("{} est refusée — voir le motif dans l'étape.", nom), socle::ecran::EtatDEcran::Refuse)
    } else {
        (socle::phrase!("{} attend le retour de l'organisme.", nom), socle::ecran::EtatDEcran::EnAttente)
    };
    let fini = passe || refuse || !parti;
    let attente = AttenteDuRetour::de(compagnie::installation::est_fictive(&ctx.racine)?, SuiviDuRetour::DuDepotReel, fini, depuis);
    Ok(Suivi { fini, passe, refuse, a_dire, phrase, couleur: socle::ecran::couleur_de_l_etat(etat), attente })
}

// ------------------------------------------------------------------ bilan-repetition

/// LA ROUTE `bilan-repetition` : ou en est le test de CE fichier -- et, s'il attend son compte rendu, aller le chercher
/// maintenant (`boite_du_depot`, en deux temps : `Escalier::par_la_boite`), puis le relire. Rien ne part. Rend
/// `etats::Repetition`, et ce que le releve a a dire (`a_dire` : ce qui n'a pas pu se faire, le test reste ce qu'il est
/// et on le redira au passage suivant ; ce qu'un retour laisse a faire).
pub(crate) fn bilan_repetition_route(escalier: &crate::guichet::Escalier, charge: &Charge) -> R<Rendu> {
    let d: Designation = charge.lire()?;
    let relu = |ctx: &Contexte| -> R<Repetition> { bilan_du_fichier(ctx, d.quoi, &fichier_du_test(ctx, &d)?) };
    let (mut repetition, a_dire, fictive) = escalier.par_la_boite(
        |ctx| {
            let repetition = relu(ctx)?;
            let boite = match repetition.etat {
                etats::EtatDuTest::EnTest => boite_du_depot(ctx, d.quoi, repetition.flux_conforme())?,
                _ => None,
            };
            Ok((repetition, boite))
        },
        |ctx, repetition, range| {
            let fictive = compagnie::installation::est_fictive(&ctx.racine)?;
            match repetition.etat {
                etats::EtatDuTest::EnTest => {
                    let a_dire = a_dire_du_releve(ctx, range, "bilan-repetition");
                    Ok((relu(ctx)?, a_dire, fictive))
                }
                _ => Ok((repetition, ADire::default(), fictive)),
            }
        },
    )?;
    pastilles_du_test(&mut repetition);
    let en_test = repetition.etat == etats::EtatDuTest::EnTest;
    let depuis = repetition.conforme.as_ref().map(Ligne::quand);
    let attente = AttenteDuRetour::de(fictive, SuiviDuRetour::DuTest, !en_test, depuis);
    en_json(BilanDuTest { repetition, a_dire, attente })
}

// ------------------------------------------------------------------ les chemins

/// UNE DECLARATION ECRITE DANS LES SORTIES D'UN MOIS (`sorties/<mois>/<nom>`) : la seule chose qu'une charge designe par
/// son fichier (le signalement de `deposer`, `depot-apercu`, `bilan-repetition` ; le fichier que montre
/// `fichier-de-la-declaration`). Un nom d'une autre sorte (`SorteDePieceProduite::est_une_declaration`), un chemin hors
/// des sorties d'un mois, absolu ou qui remonte, ne designe rien : une charge ne fait lire aucun autre fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeclarationEcrite {
    mois: Mois,
    nom: NomDeFichier,
    /// Sa sorte, que son nom dit (`SorteDePieceProduite::du_nom`) : une DSN, une DPAE, un amorcage, un signalement.
    sorte: SorteDePieceProduite,
}

impl DeclarationEcrite {
    /// La declaration `nom` des sorties du mois `mois` ; un nom qui n'est pas celui d'une declaration se refuse.
    pub(crate) fn de(mois: Mois, nom: NomDeFichier) -> R<DeclarationEcrite> {
        match SorteDePieceProduite::du_nom(nom.texte()) {
            Some((s, _)) if s.est_une_declaration() => Ok(DeclarationEcrite { mois, nom, sorte: s }),
            // Le nom à part : il porte des tirets bas, que l'écran ne montre pas.
            _ => Err(socle::echec::au_chemin("Ce fichier n'est pas une déclaration : une DSN, une DPAE ou un signalement.", Path::new(nom.texte()))),
        }
    }

    /// La declaration du chemin `chemin`, relatif a la compagnie : `sorties/<mois>/<nom>`, et rien d'autre.
    pub(crate) fn du_chemin(chemin: &CheminRelatif) -> R<DeclarationEcrite> {
        let hors = || socle::echec::au_chemin("Ce fichier n'est pas une déclaration d'un mois de la compagnie.", Path::new(&chemin.to_string()));
        let dossier = chemin.parent().ok_or_else(hors)?;
        let mois = Mois::du_nom(std::ffi::OsStr::new(dossier.nom().texte())).ok_or_else(hors)?;
        if dossier != documents::DossierDuMois::Sorties.chemin(mois) {
            return Err(hors());
        }
        DeclarationEcrite::de(mois, chemin.nom())
    }

    /// La declaration du fichier `p` que la porte des sorties d'un mois a donne (`SortiesDuMois::rendu`).
    pub(crate) fn du_fichier(racine: &Path, p: &Path) -> R<DeclarationEcrite> {
        DeclarationEcrite::du_chemin(&documents::sorties_du_mois::SortiesDuMois::rendu(racine, p)?)
    }

    /// Son chemin, relatif a la compagnie.
    pub(crate) fn chemin(&self) -> CheminRelatif {
        documents::DossierDuMois::Sorties.chemin(self.mois).joint(&self.nom)
    }

    /// LE FICHIER A LIRE, et le seul endroit qui le trouve : par la porte des sorties de son mois
    /// (`SortiesDuMois::a_ouvrir` : la piece d'un mois d'une annee close se lit dans l'archive de son exercice), jamais
    /// depuis le dossier ou l'on a lance la commande. Il se resout une fois, a la porte de la route (`designee`,
    /// `fichier_du_test`, `fichier_de_la_declaration`) ; ce qui suit prend le chemin resolu. Un fichier qui n'y est pas
    /// se dit introuvable (`FichierAbsent`).
    pub(crate) fn ouvrir(&self, racine: &Path) -> R<PathBuf> {
        let p = documents::sorties_du_mois::SortiesDuMois::a_ouvrir(racine, &self.chemin())?.map_err(documents::sorties_du_mois::PasDansLArchive::refus)?;
        if p.is_file() {
            return Ok(p);
        }
        // La phrase en mots, le chemin a part : un nom de piece porte des tirets bas, que l'ecran ne montre pas.
        Err(socle::echec::au_chemin("Ce fichier n'est pas dans la compagnie.", &p).reclasser(Classe::FichierAbsent))
    }
}

/// `read_bytes`, l'erreur du disque sous sa classe.
fn empreinte_du_fichier(chemin: &Path) -> R<socle::fichiers::EmpreinteCourte> {
    Ok(socle::fichiers::Empreinte::des_octets(&lire_octets(chemin)?).courte())
}

// ------------------------------------------------------------------ depot-apercu, la DPAE

/// Le contenu d'un fichier, en octets.
pub(crate) fn lire_octets(chemin: &Path) -> R<Vec<u8>> {
    if chemin.as_os_str().as_encoded_bytes().contains(&0) {
        return Err(erreur(Classe::Illisible, "embedded null byte"));
    }
    disque::fichiers::octets(chemin).map_err(|e| socle::fichiers::panne(&e, chemin))
}

/// UNE EMBAUCHE QUE LE FICHIER DPAE DECLARE : le salarie (`?` s'il n'est pas de la configuration), son nom, son contrat
/// (numero, bornes, nature), si elle est deja declaree, et sa pastille.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct EmbaucheDuFichier {
    /// La fiche que l'embauche designe ; `None` : aucune fiche ne porte son identite.
    pub(crate) salarie: Option<IdSalarie>,
    pub(crate) nom: String,
    /// Sa date d'embauche, et la fin prevue d'un CDD, telles que le fichier les ecrit.
    pub(crate) contrat: PeriodeOuverte,
    pub(crate) numero: Option<NumeroContrat>,
    pub(crate) type_contrat: Option<String>,
    pub(crate) deja_declaree: bool,
    pastille: Pastille,
}

/// CE QUE LE FICHIER DPAE DECLARE (`apercu_depot_dpae`) : son nom, sa taille, son indicateur, son mois (celui de sa
/// premiere embauche), ses embauches, s'il est deja depose (`deja_depose` : la ligne du journal) et son test.
#[derive(Debug, Serialize)]
pub(crate) struct ApercuDpae {
    /// Dans l'ecran de la boite du depot.
    #[serde(skip)]
    pub(crate) description: String,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub(crate) fichier: PathBuf,
    pub(crate) nom: NomDeFichier,
    pub(crate) enregistrements: usize,
    pub(crate) octets: socle::grandeurs::Octets,
    /// Le mode que l'indicateur dit (`120` reel, `TST` test), aucun pour un autre.
    pub(crate) mode: Option<Mode>,
    pub(crate) indicateur: String,
    pub(crate) mois: Option<Mois>,
    #[serde(skip)]
    pub(crate) embauches: Vec<EmbaucheDuFichier>,
    /// Ses embauches telles que la boite les montre : une rangee chacune, et sa trace d'envoi en pastille.
    /// Dans l'ecran de la boite du depot.
    #[serde(skip)]
    pub(crate) tableau: socle::ecran::TableauRendu,
    pub(crate) deja_depose: Option<Ligne>,
    pub(crate) repetition: Repetition,
}

/// L'IDENTITE `declaree` PAR UNE DPAE EST-ELLE CELLE DE LA FICHE `c` ? La fiche se compare telle que la DPAE l'ecrit :
/// son NIR, et sans lui son nom et son prenom dans le jeu de leur zone (`dpae::identite_declaree` : « Hélène » y est
/// « HELENE ») et sa date de naissance. L'apercu d'un depot (`apercu_depot_dpae`) et la DPAE partie d'un carre
/// (`contrats::pieces_parties`) la lisent.
pub(crate) fn declare_la_fiche(declaree: &declarations::identite::IdentiteDeclaree, c: &droit::fiche::ChampsSalarie) -> bool {
    fn telle_que_declaree<T: AsRef<str>>(t: &Option<T>) -> Option<String> {
        t.as_ref().and_then(|t| declarations::dpae::identite_declaree(t.as_ref()))
    }
    match &declaree.nir {
        Some(nir) => c.nir.as_ref() == Some(nir),
        None => {
            let meme_naissance = match (c.date_naissance, declaree.naissance) {
                (None, None) => true,
                (Some(j), Some(n)) => n.jour() == Some(j),
                _ => false,
            };
            c.nom.is_some() && telle_que_declaree(&c.nom) == declaree.nom && telle_que_declaree(&c.prenom) == declaree.prenoms && meme_naissance
        }
    }
}

/// `apercu_depot_dpae` : ce que le fichier DPAE declare, enregistrement par enregistrement. `fichier` est deja resolu
/// (`designee`).
pub(crate) fn apercu_depot_dpae(ctx: &Contexte, fichier: &Path) -> R<ApercuDpae> {
    let chemin = fichier.to_path_buf();
    let contenu = lire_octets(&chemin)?;
    let texte: String = contenu.iter().map(|&b| b as char).collect();
    let enrs = declarations::dpae::relire(&texte)?;
    let journal = envois::journal::lu(&ctx.racine)?;
    let lignes_journal = journal.lignes;
    let faites = etats::embauches_par_depot(&lignes_journal);
    // LE NUMERO DU CONTRAT DE CHAQUE EMBAUCHE : celui de l'engagement valide du salarie qui commence ce jour-la. C'est lui
    // qui relie la DPAE, partie ou refusee, a son engagement.
    let departs = journal.departs;
    let mut numeros: HashMap<(IdSalarie, Option<Jour>), NumeroContrat> = HashMap::new();
    // La nature de chaque embauche, par son nom court (« CDDU ») : le fichier ne dit que CDD, CDI ou CTT (Format 120).
    let mut natures: HashMap<(IdSalarie, Option<Jour>), String> = HashMap::new();
    let mut mois_vus: Vec<socle::mois::Mois> = Vec::new();
    let mut lignes = Vec::new();
    let mut jours: Vec<Jour> = Vec::new();
    for e in &enrs {
        let Some(j) = e.date_embauche else { continue };
        let m_e = j.mois_civil();
        if !mois_vus.contains(&m_e) {
            for etat in engagement::etats::tels_qu_ecrits(ctx, m_e, &departs)? {
                let Some(v) = etat.valide() else { continue };
                let brut = &*v.objet().brut;
                let Some(cle) = &brut.saisie.carte.salarie else { continue };
                let id = (cle.clone(), engagement::debut_brut(brut));
                natures.insert(id.clone(), brut.saisie.carte.nature_lue()?.libelle.clone());
                if let Some(n) = &brut.saisie.carte.numero {
                    numeros.insert(id, n.clone());
                }
            }
            mois_vus.push(m_e);
        }
    }
    for e in &enrs {
        // Sans NIR, la DPAE declare un numero temporaire (zone a blanc) : l'embauche se reconnait a l'identite qu'elle
        // porte, nom, prenom et date de naissance (`dpae::enregistrement`).
        let trouve: Option<&IdSalarie> = ctx.salaries.iter().find(|(_, f)| declare_la_fiche(&e.identite, &f.champs)).map(|(k, _)| k);
        let debut = e
            .date_embauche
            .ok_or_else(|| erreur(Classe::Illisible, "Une embauche du fichier DPAE ne porte pas sa date d'embauche (JJMMAAAA)."))?;
        jours.push(debut);
        let id = trouve.map(|k| (k.clone(), Some(debut)));
        let nom = match trouve.and_then(|k| ctx.salaries.get(k)).and_then(|f| f.champs.nomme()) {
            Some(n) => n,
            None => "salarié inconnu de la configuration".to_string(),
        };
        // La nature de l'engagement, par son nom court ; sans engagement, le type que le fichier ecrit (Format 120).
        let type_contrat = match (id.as_ref().and_then(|k| natures.get(k)), e.type_contrat) {
            (Some(n), _) => Some(n.clone()),
            (None, Some(t)) => Some(t.libelle().to_string()),
            (None, None) => None,
        };
        let numero = id.as_ref().and_then(|k| numeros.get(k)).cloned();
        let deja = trouve.zip(numero.as_ref()).is_some_and(|(k, n)| faites.contains_key(&(k.clone(), Some(n.clone()))));
        lignes.push(EmbaucheDuFichier {
            salarie: trouve.cloned(),
            nom,
            contrat: PeriodeOuverte::du(debut, e.date_fin).map_err(|x| x.reclasser(Classe::Illisible))?,
            numero,
            type_contrat,
            deja_declaree: deja,
            // Deja declaree, a voir (elle partirait deux fois) ; a declarer, une information.
            pastille: if deja { Pastille::de(socle::ecran::EtatDEcran::AFaire, "déjà déclarée") } else { Pastille::de(socle::ecran::EtatDEcran::Information, "à déclarer") },
        });
    }
    let mois = jours.iter().map(|j| j.mois_civil()).min();
    let empreinte = socle::fichiers::Empreinte::des_octets(&contenu).courte();
    let nom_fichier = NomDeFichier::du(Path::new(&chemin))?;
    let mut deja_depose = etats::deja_depose(&lignes_journal, Quoi::Dpae.acte(), &empreinte);
    poser_les_pastilles(&mut deja_depose);
    let mut repetition = etats::repetition(&lignes_journal, Quoi::Dpae.acte(), &empreinte, &nom_fichier);
    pastilles_du_test(&mut repetition);
    let octets = socle::grandeurs::Octets::de(&contenu);
    let tableau = tableau_des_embauches(&lignes);
    Ok(ApercuDpae {
        description: format!("{} embauche{}, {}{}.", enrs.len(), if enrs.len() > 1 { "s" } else { "" }, octets, match envois::depot::mode_dpae(&contenu) {
            Some(socle::mode::Mode::Test) => ", fichier de test",
            Some(socle::mode::Mode::Reel) | None => "",
        }),
        fichier: PathBuf::from(chemin),
        nom: nom_fichier,
        enregistrements: enrs.len(),
        octets,
        mode: envois::depot::mode_dpae(&contenu),
        indicateur: envois::depot::indicateur(&contenu),
        mois,
        embauches: lignes,
        tableau,
        deja_depose,
        repetition,
    })
}

/// LES EMBAUCHES DU FICHIER EN TABLEAU (`ApercuDpae::tableau`) : le salarie, la nature de son contrat, ses bornes (un
/// contrat sans terme le dit), et sa trace d'envoi en pastille.
fn tableau_des_embauches(embauches: &[EmbaucheDuFichier]) -> socle::ecran::TableauRendu {
    use socle::ecran::{ColonneRendue, RangeeRendue, SorteDeRangee};
    let rangees = embauches
        .iter()
        .map(|e| RangeeRendue {
            couleur: Some(e.pastille.couleur),
            ..RangeeRendue::de(
                SorteDeRangee::Ligne,
                vec![
                    Some(e.nom.clone()),
                    e.type_contrat.clone(),
                    Some(e.contrat.debut().jj_mm_aaaa()),
                    Some(match e.contrat.fin() {
                        Some(f) => f.jj_mm_aaaa(),
                        None => "sans terme".to_string(),
                    }),
                    Some(e.pastille.mots.clone()),
                ],
            )
        })
        .collect();
    socle::ecran::TableauRendu {
        titre: None,
        colonnes: vec![
            ColonneRendue::de_texte("Salarié"),
            ColonneRendue::de_texte("Contrat"),
            ColonneRendue::de_texte("Du"),
            ColonneRendue::de_texte("Au"),
            ColonneRendue::de_l_etat("Trace d'envoi"),
        ],
        rangees,
        saisie: None,
        replie: None,
    }
}

/// `depot-apercu` : la declaration designee, ecrite ou reprise (`designee`), et ce qu'elle declare, avec ce que son
/// ecriture a dit (ce que deux engagements disent pareil se dit une fois) ; les encarts de la boite et sa phrase.
fn depot_apercu(ctx: &Contexte, d: Designation) -> R<DepotApercu> {
    let compagnie = &variables_de_la_compagnie(&ctx.lu);
    let (fichier, dit) = designee(ctx, compagnie, &d, crate::gestes::depart::DsnPour::Apercu)?;
    // Ce que « Voir le fichier » nomme : son mois et son nom, jamais le chemin resolu.
    let declaration = DeclarationEcrite::du_fichier(&ctx.racine, &fichier)?;
    let une_fois = |l: Vec<crate::mois::AvisVu>| {
        let mut vus: Vec<crate::mois::AvisVu> = Vec::new();
        l.into_iter().filter(|x| if vus.contains(x) { false } else { vus.push(x.clone()); true }).collect::<Vec<_>>()
    };
    let (avertissements, informations) = (une_fois(dit.avertissements), une_fois(dit.informations));
    let ecrite = dit.phrase;
    let fictive = compagnie::installation::est_fictive(&ctx.racine)?;
    // Une compagnie dont rien ne part le dit dans la boite.
    let joue = compagnie::demo::branchement(&ctx.racine)?.joue();
    // UN TEST QUI ATTEND SON COMPTE RENDU le fait chercher (`bilan-repetition`), tant que son suivi n'a pas passe son delai.
    let attendre = |r: &Repetition| {
        let en_test = r.etat == etats::EtatDuTest::EnTest;
        AttenteDuRetour::de(fictive, SuiviDuRetour::DuTest, !en_test, r.conforme.as_ref().map(Ligne::quand))
            .relire_ms()
            .map(|relire_ms| crate::ecran::AttenteDeLEcran { route: Route::BilanRepetition, charge: ChargeDuDepot::Designation(d.clone()), relire_ms })
    };
    // Les phrases de ses parties (le remplacement, le recapitulatif, le test), a la suite de la sienne, puis ses encarts,
    // ses avertissements, et pourquoi le reel n'est pas ouvert.
    let phrases = |parties: Vec<Option<Phrase>>, encarts: &[Encart], avertissements: &[crate::mois::AvisVu], reel_ferme: &Option<Phrase>| {
        let mut lignes: Vec<Phrase> = parties.into_iter().flatten().filter(|p| !p.est_vide()).collect();
        lignes.extend(encarts.iter().map(|e| socle::phrase!("{}", e.en_ligne())));
        lignes.extend(avertissements.iter().map(|x| socle::phrase!("{}", x.texte())));
        lignes.extend(reel_ferme.clone());
        lignes
    };
    Ok(match d.quoi {
        Quoi::Dsn => {
            let mut a = crate::apercu_dsn::apercu_depot_dsn(ctx, compagnie, &fichier)?;
            poser_les_pastilles(&mut a.deja_depose);
            pastilles_du_test(&mut a.repetition);
            // Une DSN se dit par sa nature, son mois et ses salaries quand rien d'autre n'est a dire.
            let phrase = match ecrite {
                Some(p) => p,
                None => socle::phrase!("{} {} : {}.", a.libelle_nature, socle::texte::de(&a.mois.libelle(Graphie::Accentuee)), socle::ecran::compte(a.salaries, "salarié", "salariés")),
            };
            let demande = crate::coffre::demande_d_un_acte(&ctx.racine, &geste_dsn(a.nature_declaration, a.mois, a.evenement))?;
            let (gestes, sans_test, reel_ferme) = depots_ouverts(&d, a.mode, a.repetition.ouvre_le_reel(), &demande, false);
            let mut encarts: Vec<Encart> = joue.then(crate::ouverture::encart_fictive).into_iter().collect();
            // CE QUE LA DSN DU MOIS ATTEND ENCORE SE DIT DES L'OUVERTURE, tant qu'elle n'est pas deposee : ce qu'une fiche doit
            // aux bulletins, qui se fabriquent au depot ; le taux AT/MP de l'annee. Ce qui ne se lit pas se dit aussi, et ne
            // ferme pas la boite.
            if a.nature_declaration == droit::nature_declaration::NatureDeLaDeclaration::Mensuelle && a.deja_depose.is_none() {
                use socle::ecran::EtatDEcran::AFaire;
                use socle::echec::ou_son_refus;
                let manque = match ou_son_refus(crate::gestes::depart::manque_des_bulletins(ctx, compagnie, a.mois))? {
                    Ok(manque) => manque,
                    Err(refus) => Some(refus),
                };
                if let Some(e) = manque {
                    encarts.push(Encart::de(AFaire, "", e.phrase.clone()).a_la_case_de(&e)?);
                }
                let titre = format!("Taux AT/MP {}", a.mois.annee());
                match ou_son_refus(ctx.taux_atmp_attendus(a.mois.annee()))? {
                    Ok(attendus) => {
                        for e in attendus {
                            let phrase = format!("{} Cette DSN déclare celui de l'année d'avant. Si la notification est arrivée, inscrivez-le d'abord.", e.phrase);
                            encarts.push(Encart::de(AFaire, titre.clone(), phrase).a_la_case_de(&e)?);
                        }
                    }
                    Err(e) => encarts.push(Encart::de(AFaire, titre, e.phrase.clone()).a_la_case_de(&e)?),
                }
            }
            // L'encart de son etat dit la comparaison a la paie, le remplacement, les avertissements de son ecriture, le
            // test, ce qui ferme le reel : sa ligne a la suite de la phrase du remplacement, et rien de cela ne se redit
            // a cote.
            let etat = a.encart_d_etat(&avertissements, reel_ferme.as_ref());
            let remplacement = a.remplacement.as_ref().and_then(|r| r.etat.phrase.as_ref()).map(|p| socle::phrase!("{}", p));
            let phrases = phrases(vec![remplacement, Some(socle::phrase!("{}", etat.en_ligne()))], &encarts, &[], &None);
            let titre = format!("Déposer la DSN — {}", a.mois.libelle(Graphie::Accentuee));
            let declare = a.ce_qu_elle_declare(etat);
            let boite = ecran_du_depot(&declaration, titre, declare, (&[], &informations), encarts, &a.repetition, (gestes, sans_test, None), attendre(&a.repetition));
            DepotApercu::Dsn(Dit { phrase, demande, phrases, apercu: a, boite })
        }
        Quoi::Dpae => {
            let a = apercu_depot_dpae(ctx, &fichier)?;
            // Une DPAE se dit par son mois et ses embauches quand rien d'autre n'est a dire.
            let embauches = socle::ecran::compte(a.embauches.len(), "embauche", "embauches");
            let phrase = match (ecrite, a.mois) {
                (Some(p), _) => p,
                (None, Some(m)) => socle::phrase!("DPAE {} : {}.", socle::texte::de(&m.libelle(Graphie::Accentuee)), embauches),
                (None, None) => socle::phrase!("DPAE : {}.", embauches),
            };
            let demande = crate::coffre::demande_d_un_acte(&ctx.racine, &geste_dpae(a.mois))?;
            // Deposee en reel, elle est faite : ni depot de plus, ni test a raconter.
            let faite = a.deja_depose.is_some();
            let depots = match faite {
                true => (Vec::new(), None, None),
                false => depots_ouverts(&d, a.mode, a.repetition.ouvre_le_reel(), &demande, a.embauches.iter().any(|e| e.deja_declaree)),
            };
            let mut encarts = encarts_du_depot(&a);
            for e in &dit.attend {
                encarts.push(Encart::de(socle::ecran::EtatDEcran::AFaire, "", e.phrase.clone()).a_la_case_de(e)?);
            }
            encarts.extend(joue.then(crate::ouverture::encart_fictive));
            let phrases = phrases(vec![(!faite).then(|| a.repetition.phrase.clone())], &encarts, &avertissements, &depots.2);
            // Ou en est son test, de la couleur que le test lui donne (`etats::repetition`), apres les autres encarts du depot.
            if !faite {
                encarts.push(Encart { couleur: a.repetition.couleur.clone().into(), titre: a.repetition.titre.clone(), phrase: a.repetition.phrase.to_string(), lire: Vec::new(), remplir: None });
            }
            let titre = match a.mois {
                Some(m) => format!("Déposer la DPAE — {}", m.libelle(Graphie::Accentuee)),
                None => "Déposer la DPAE".to_string(),
            };
            let declare = crate::apercu_dsn::CeQuElleDeclare {
                encarts: vec![Encart::de(socle::ecran::EtatDEcran::Information, "", a.description.clone())],
                tableaux: vec![a.tableau.clone()],
                rangs: Vec::new(),
            };
            let boite = ecran_du_depot(&declaration, titre, declare, (&avertissements, &informations), encarts, &a.repetition, depots, (!faite).then(|| attendre(&a.repetition)).flatten());
            DepotApercu::Dpae(Dit { phrase, demande, phrases, apercu: a, boite })
        }
    })
}

/// Une designation qui ne dit ni le mois de la declaration, ni le fichier du signalement.
fn sans_mois_ni_fichier() -> Echec {
    socle::forme::refus_a_la_case(Classe::Refuse, "mois", "mois".to_string(), "dites le mois de la déclaration, ou le fichier du signalement".to_string())
}

/// Le fichier dont on suit le test : ce qui est parti pour la designation (`partie`), ou le signalement nomme, resolu
/// ici (`DeclarationEcrite`).
fn fichier_du_test(ctx: &Contexte, d: &Designation) -> R<PathBuf> {
    match d.mois {
        Some(m) => partie(ctx, d, m)?.ok_or_else(|| refus(format!("Rien n'est parti pour {} : le déposer d'abord en test.", m))),
        None => DeclarationEcrite::du_chemin(d.fichier.as_ref().ok_or_else(|| sans_mois_ni_fichier())?)?.ouvrir(&ctx.racine),
    }
}

/// Ou en est le test du fichier `chemin` (resolu), pour `quoi`.
fn bilan_du_fichier(ctx: &Contexte, quoi: Quoi, chemin: &Path) -> R<Repetition> {
    let empreinte = empreinte_du_fichier(chemin)?;
    let nom = NomDeFichier::du(chemin)?;
    let lignes = envois::journal::lu(&ctx.racine)?.lignes;
    Ok(etats::repetition(&lignes, quoi.acte(), &empreinte, &nom))
}
