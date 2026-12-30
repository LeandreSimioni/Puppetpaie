//! Les routes des IMPREVUS d'un salarie : la liste (`imprevus`, `fins-de-contrat`), l'arret saisi, repris,
//! prolonge, signale ou oublie (`arret-enregistrer`, `arret-reprise`, `arret-prolonger`, `arret-signaler`,
//! `arret-oublier`), ses indemnites journalieres (`arret-indemnites`), la suspension du bloc 65 (sa boite,
//! `suspension-saisie` ; `suspension-enregistrer`, `-modifier`, `-oublier`), et la fin d'un contrat signalee, avec ses
//! documents (`fin-contrat-signaler`, `fin-contrat-documents`). La boite qui saisit un imprevu
//! (`SaisieDUnImprevu`) est rendue par une lecture : `suspension-saisie` ici, `arret-obligations` pour un arret.
//!
//! RIEN NE PART D'ICI : un imprevu s'ecrit dans `imprevus/AAAA-MM.json`, et c'est la production du mois qui en tire la
//! ligne de paie et le bloc de la DSN ; un signalement s'ecrit en fichier, il ne s'envoie pas. Les refus sont des
//! `Refuse` (la page les montre tels quels) ; un refus n'ecrit rien.
//!
//! CE QUI S'Y SAISIT, ET CE QUI L'APPELLE (rien de remplissable s'il n'y a pas a le remplir). Le moteur dit, sur chaque
//! imprevu resume (`resume`), le rang qui le montre (`RangDeLEcran`) et ce que ses faits ouvrent : ses `gestes` (`GesteDeRoute<Designe>`), ceux seulement que l'imprevu
//! ouvre, chacun sa route, sa charge, son libelle et les cases que sa boite fait saisir ; et `a_dire`, ce qu'un arret
//! ecrit appelle encore (ses indemnites journalieres, quand il ouvre le maintien de salaire, par la loi ou la
//! convention). La page les dessine et les branche, sans choisir ni nommer de route.
//!
//! LES FORMES. Chaque charge est une structure lue une fois a la porte (`enveloppe::Charge::lire`) ; chaque reponse, une
//! structure qui porte sa phrase. Ce que ce module lit d'un autre domaine se lit en sa forme : l'imprevu ecrit
//! (`engagement::imprevus` : `ArretSaisi`, `SuspensionSaisie`, `Imprevu`), la saisie des engagements
//! (`engagement::saisie::Carte`), le journal des envois (`envois::journal`), les obligations d'un arret
//! (`crate::obligations`), les nomenclatures livrees du bloc 60 (`droit::arrets::Bloc60`) et des suspensions
//! (`droit::permanents`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::enveloppe::{en_json, route_inconnue, Charge, Dite, Phrase, Porte, Rendu};
use compagnie::{maintenant, INTERFACE};
use socle::ecran::Pastille;
use declarations::signalement;
use droit::contexte::{Contexte, IdSalarie, SalarieDesigne};
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::natures::{IdentifiantDeDeclaration, NumeroDOrdre};
use droit::type_declaration::TypeDeLaDeclaration;
use engagement::calcul::Paie;
use droit::arrets::{Bloc60, MotifDArret, MotifDeReprise, SubrogationDeLArret};
use droit::permanents::MotifDeSuspension;
use droit::avis::Selon;
use droit::{detail, dit};
use engagement::Avis;
use crate::mois::AvisVu;
use engagement::imprevus::{self, ArretSaisi, Imprevu, Prolongation, RepriseNotee, Suspend, SuspensionSaisie, GenreDImprevu};
use engagement::numeros::{numero_dit, NumeroContrat};
use engagement::saisie::{Carte, Preavis, RangDansLeMois, VueDuMois};
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use socle::date::{Duree, EnJours, Jour, Periode};
use socle::echec::{erreur, Classe, Echec, R};
use socle::fichiers::NomDeFichier;
use socle::mode::Mode;
use socle::grandeurs::{Heures, Jours, Montant, Par};
use socle::mois::{Graphie, Mois};

use crate::catalogue::{Acte, Affiche, Fiche};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::guichet::Escalier;
use crate::declaration::{case, charge, cle, dit, forme_du_type, legendes, ChargeDuType, Legende};
use crate::ecran::{Bouton, EnregistrerLEcran, RangDeLEcran, RangDuGeste};
use crate::fiches::CaseDeLaFiche;
use crate::ouverture::Choix;
use droit::fiche::ValeurDeCase;
use crate::rappels::GesteDEcheance;
use crate::metier::imprevus::{arret_a_ecrire, magasin, nomenclatures, tous_les_arrets, ArretDit, ContratAuJour};

/// Le dernier jour travaille avant l'arret, qui le designe.
const DERNIER_JOUR_TRAVAILLE: Legende = dit("Dernier jour travaillé", "le dernier jour travaillé avant l'arrêt, qui le désigne");
/// Le premier jour d'une absence, qui la designe.
const DEBUT: Legende = dit("Premier jour d'absence", "le premier jour de l'absence, qui la désigne");
const UN_ARRET: &str = r#"{"salarie":"FULLER","dernier_jour":"2026-11-27"}"#;

/// Une fiche de ce module : `rend` et les refus que toutes partagent.
const fn fiche(route: Route, geste: &'static str, charge: &'static ChargeDuType, exemple: &'static str, rend: &'static str, acte: Acte, ecran: Ecran) -> Fiche {
    Fiche { route, geste, charge, exemple, rend, acte, phrase: 0, ecran }
}

const ORDRE: Legende = dit("Numéro d'ordre", "son numéro d'ordre ; sinon le suivant de ceux déjà partis");
const REMPLACE: Legende = dit("Remplace", "le signalement qu'il remplace");
/// LE MODE QU'UN SIGNALEMENT ECRIT (S10.G00.00.005) : le reel, toujours ; son depot de test le bascule en memoire
/// (`envois::depot::basculer_dsn`), comme la demande de taux (`depot_acte::preparer_les_demandes`).
const MODE_DU_FICHIER: Mode = Mode::Reel;
const CONSTITUE_LE: Legende = dit("Constitué le", "le jour de constitution ; sinon aujourd'hui");

/// La nature d'un signalement d'arret (`declarations::signalement::NatureSignalement`) : 04 l'arret, 05 la reprise.

/// Ou ces routes se voient a l'ecran (une place par module) : sur le chemin simple, ou hors de lui.
const ECRAN: Ecran = Ecran::Piece(Place::Paie);
/// Les routes qu'un imprevu offre en gestes (`GesteDeRoute<Designe>`) : la page les atteint par le geste, dans une boite tiree
/// de leur fiche.
const GESTE: Ecran = Ecran::Geste(Place::Paie);

/// Les routes de ce module, et leurs fiches, dans l'ordre d'un arrêt : il s'enregistre, se suit, se signale, s'oublie.
pub const ROUTES: &[Fiche] = &[
    fiche(Route::Imprevus, "Lire les imprévus d'un mois, d'un salarié ou tous, et ce qu'on peut en saisir.",
        &ChargeImprevus::CHARGE,
        r#"{"mois":"2026-11"}"#, "imprevus, un rang chacun, le plus récent d'abord : qui, dates, motif, et pour un arrêt l'état de son \
            signalement et sa subrogation ; gestes : en saisir un de plus ; d'un mois, les seuls jours payés de ce \
            mois, et cartes : l'engagement sous lequel chacun se montre", Acte::Lit, ECRAN),
    fiche(Route::FinsDeContrat, "Lire ce qui est dû ce mois : fins de contrat, obligations des arrêts.", &ChargeMois::CHARGE,
        r#"{"mois":"2026-11"}"#, "un écran, un rang par chose due ce mois, la plus pressée d'abord : une carte à corriger, une obligation \
            d'un arrêt, une fin de contrat qui se signale ; sa date butoir, ses gestes, ce qui lui manque et la case \
            qui y mène ; replis : pourquoi", Acte::Lit, ECRAN),
    fiche(Route::SuspensionSaisie, "Lire la boîte qui saisit une absence, pour ce qui est déjà dit.",
        &ChargeSuspensionSaisie::CHARGE,
        r#"{"salarie":"FULLER","debut":"2026-11-27"}"#, SAISIE_REND, Acte::Lit, Ecran::Boite(Place::Paie)),
    Fiche { phrase: 400, ..fiche(Route::ArretEnregistrer, "Enregistrer un arrêt de travail.",
        &ChargeArretEnregistrer::CHARGE,
        r#"{"salarie":"FULLER","dernier_jour":"2026-11-27","debut":"2026-11-30","fin":"2026-11-30","motif":"01"}"#,
        "arret (l'arrêt résumé), phrase ; appelle_encore, quand il appelle encore quelque chose : le geste qui dit ses indemnités et retire, cochés, les jours payés pendant lui (arret-indemnites)", Acte::Ecrit, GESTE) },
    Fiche { phrase: 700, ..fiche(Route::ArretProlonger, "Prolonger un arrêt : sa nouvelle fin.",
        &ChargeArretProlonger::CHARGE,
        r#"{"salarie":"FULLER","dernier_jour":"2026-11-27","fin":"2026-12-04"}"#,
        "arret (l'arrêt résumé), phrase", Acte::Ecrit, GESTE) },
    Fiche { phrase: 400, ..fiche(Route::ArretReprise, "Poser ou effacer la reprise d'un arrêt.",
        &ChargeArretReprise::CHARGE,
        r#"{"salarie":"FULLER","dernier_jour":"2026-11-27","reprise":"2026-12-03"}"#, "arret (l'arrêt résumé), phrase", Acte::Ecrit, GESTE) },
    Fiche { phrase: 400, ..fiche(Route::ArretIndemnites, "Dire les indemnités d'un arrêt, et retirer les jours payés pendant lui.",
        &ChargeArretIndemnites::CHARGE,
        r#"{"salarie":"SVOBODA","dernier_jour":"2026-11-02","ij_brute":"40.89","ij_nette":"38.15"}"#, "arret (l'arrêt résumé), phrase", Acte::Ecrit, GESTE) },
    Fiche { phrase: 600, ..fiche(Route::ArretSignaler, "Fabriquer le signalement d'un arrêt, sans le déposer.",
        &ChargeArretSignaler::CHARGE,
        r#"{"salarie":"FULLER","dernier_jour":"2026-11-27","nature":"04"}"#, "fichier (écrit dans sorties/AAAA-MM/), phrase, nature, type, ordre, avertissements, suite (le geste qui le dépose)", Acte::Ecrit, GESTE) },
    Fiche { phrase: 400, ..fiche(Route::ArretOublier, "Retirer un arrêt qui n'a pas été déclaré.", &ChargeArretOublier::CHARGE,
        UN_ARRET, "arret (l'arrêt retiré, résumé), phrase", Acte::Ecrit, GESTE) },
    Fiche { phrase: 400, ..fiche(Route::SuspensionEnregistrer, "Enregistrer une absence qui suspend un contrat.",
        &ChargeSuspensionEnregistrer::CHARGE,
        r#"{"salarie":"FULLER","debut":"2026-11-27","fin":"2026-11-27","motif":"501"}"#, "suspension (l'absence résumée), phrase ; appelle_encore, quand des jours sont payés pendant elle : le geste qui retire ceux qu'on coche (suspension-modifier)", Acte::Ecrit, GESTE) },
    Fiche { phrase: 400, ..fiche(Route::SuspensionModifier, "Changer la fin ou le motif d'une absence, et retirer des jours payés.",
        &ChargeSuspensionModifier::CHARGE,
        r#"{"salarie":"FULLER","debut":"2026-11-27","fin":"2026-11-27"}"#, "suspension (l'absence résumée), phrase", Acte::Ecrit, GESTE) },
    Fiche { phrase: 400, ..fiche(Route::SuspensionOublier, "Retirer une absence qui n'a pas été déclarée.", &ChargeSuspensionOublier::CHARGE,
        r#"{"salarie":"FULLER","debut":"2026-11-27"}"#, "suspension (l'absence retirée, résumée), phrase", Acte::Ecrit, GESTE) },
    Fiche { phrase: 600, ..fiche(Route::FinContratSignaler, "Fabriquer le signalement d'une fin de contrat, sans le déposer.",
        &ChargeFinContratSignaler::CHARGE,
        r#"{"mois":"2026-11","salarie":"FULLER"}"#, "fichier (écrit dans sorties/AAAA-MM/), phrase, type, ordre, preavis, avertissements, suite (le geste qui le dépose)", Acte::Ecrit, GESTE) },
    Fiche { phrase: 160, ..fiche(Route::FinContratDocuments, "Fabriquer le certificat de travail et le reçu, ou l'attestation d'un stage.",
        &ChargeFinContratDocuments::CHARGE,
        r#"{"mois":"2026-11","salarie":"FULLER"}"#, "phrase, papiers (leurs chemins), a_regarder (leur dossier, qui s'ouvre aussitôt), avertissements (ce qu'il faut savoir en les remettant)", Acte::Ecrit, GESTE) },
];

// ------------------------------------------------------------------ les charges
//
// `salarie` y est toujours ce que la personne en dit, un `SalarieDesigne` : la cle de la fiche, ou son nom, resolu a
// l'entree de la route en `IdSalarie` (`Contexte::cle_du_salarie`). Ce qu'elles ecrivent, la fenetre l'ecrit (`compagnie::INTERFACE`).

charge! {
    /// La charge de `imprevus` : les imprevus d'un mois, ou d'un salarie ; tous, sans l'un ni l'autre.
    #[derive(Debug)]
    struct ChargeImprevus {
        mois: Option<Mois> = legendes::MOIS,
        salarie: Option<SalarieDesigne> = dit("Salarié", "à la place du mois : les imprévus de ce salarié"),
    }
}

/// LA CHARGE QUI LIT LES IMPREVUS D'UN SALARIE (`imprevus`), telle que sa fiche la rend (`fiches::rendue`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ImprevusDUnSalarie {
    pub(crate) salarie: IdSalarie,
}

charge! {
    /// La charge de `fins-de-contrat` : le mois.
    #[derive(Debug)]
    struct ChargeMois {
        mois: Mois = legendes::MOIS,
    }
}

charge! {
    /// La charge de `arret-enregistrer`. `connu` est la connaissance de l'accident, en la forme que lit
    /// `obligations::connaissance_saisie` (`{jour, heure}`, celle de la route `arret-connaissance`). La boite qui saisit
    /// un arret (`arret-obligations`) nomme ses cases par ses champs (`cle!`).
    #[derive(Debug)]
    pub(crate) struct ChargeArretEnregistrer {
        pub(crate) salarie: SalarieDesigne = legendes::SALARIE,
        pub(crate) dernier_jour: Jour = DERNIER_JOUR_TRAVAILLE,
        pub(crate) debut: Jour = dit("Début de l'arrêt", "le premier jour que l'avis prescrit ; le dernier jour travaillé s'il a été prescrit ce jour-là"),
        pub(crate) fin: Jour = dit("Fin prescrite", "la fin prescrite"),
        pub(crate) motif: MotifDArret = dit("Motif", "le motif d'arrêt"),
        pub(crate) date_accident: Option<Jour> = dit("Jour de l'accident", "le jour de l'accident, quand le motif l'appelle"),
        pub(crate) connu: Option<crate::obligations::ConnaissanceDite> = dit("Su le", "{jour, heure} où la compagnie a su l'accident, quand le motif l'appelle"),
        pub(crate) contrat: Option<NumeroContrat> = dit("Contrat", "le contrat suspendu, quand plusieurs couvrent le jour"),
        #[serde(default, deserialize_with = "socle::date::Duree::en_jours_opt")]
        pub(crate) jours_deja_indemnises: Option<Duree<EnJours>> = dit("Jours déjà indemnisés", "pour le maintien d'un permanent"),
        pub(crate) note: Option<String> = dit("Note", "une note libre"),
    }
}

charge! {
    /// La charge de `arret-prolonger` : l'arret (son salarie, son dernier jour travaille) et sa nouvelle fin prescrite.
    #[derive(Debug)]
    struct ChargeArretProlonger {
        salarie: SalarieDesigne = legendes::SALARIE,
        dernier_jour: Jour = DERNIER_JOUR_TRAVAILLE,
        fin: Jour = dit("Nouvelle fin prescrite", "celle de l'avis de prolongation"),
    }
}

charge! {
    /// La charge de `arret-reprise` : la reprise (nulle ou absente, elle s'efface) et son motif.
    #[derive(Debug)]
    struct ChargeArretReprise {
        salarie: SalarieDesigne = legendes::SALARIE,
        dernier_jour: Jour = DERNIER_JOUR_TRAVAILLE,
        reprise: Option<Jour> = dit("Reprise le", "le jour de la reprise ; nul l'efface"),
        motif_reprise: Option<MotifDeReprise> = dit("Motif de la reprise", "le motif de la reprise"),
    }
}

charge! {
    /// La charge de `arret-indemnites` : chaque montant par jour (40.89 en nombre, ou « 40,89 » tel que le releve l'ecrit,
    /// converti a la porte : `Charge::lire` ; l'arret le garde au centime), et les jours deja indemnises ; absent, rien
    /// ne change.
    #[derive(Debug)]
    struct ChargeArretIndemnites {
        salarie: SalarieDesigne = legendes::SALARIE,
        dernier_jour: Jour = DERNIER_JOUR_TRAVAILLE,
        ij_brute: Option<Par<Montant, Jours>> = dit("Indemnité brute d'un jour", "l'indemnité d'un jour, avant CSG et CRDS, sur le relevé de la CPAM ou son bordereau de paiement : le maintien de salaire s'en déduit ; absente, elle ne change pas"),
        ij_nette: Option<Par<Montant, Jours>> = dit("Indemnité nette d'un jour", "la même, nette de CSG et CRDS"),
        ij_brute_majoree: Option<Par<Montant, Jours>> = dit("Indemnité brute majorée", "accident ou maladie du travail, trajet compris : celle des jours où l'indemnité augmente, sur le même relevé ; brute"),
        ij_nette_majoree: Option<Par<Montant, Jours>> = dit("Indemnité nette majorée", "la même, nette"),
        #[serde(default, deserialize_with = "socle::date::Duree::en_jours_opt")]
        jours_deja_indemnises: Option<Duree<EnJours>> = dit("Jours déjà indemnisés", "les jours indemnisés avant l'arrêt qu'aucun arrêt saisi ne porte : ils réduisent la durée du maintien"),
        retirer: Option<Vec<JourARetirer>> = JOURS_A_RETIRER,
    }
}

pub(crate) use declarations::signalement::NatureSignalement;

charge! {
    /// La charge de `arret-signaler`. `remplace` : l'identifiant du signalement qu'il annule et remplace ; `ordre` : son
    /// numero d'ordre (absent : le suivant) ; `le` : son jour de constitution (absent : aujourd'hui). Le geste qu'offre le
    /// rappel d'un signalement l'ecrit aussi (`ChargeArretSignaler::de`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeArretSignaler {
        salarie: SalarieDesigne = legendes::SALARIE,
        dernier_jour: Jour = DERNIER_JOUR_TRAVAILLE,
        nature: NatureSignalement = dit("Nature", "ce que le signalement déclare"),
        #[serde(skip_serializing_if = "Option::is_none")]
        remplace: Option<IdentifiantDeDeclaration> = REMPLACE,
        #[serde(default, skip_serializing_if = "Option::is_none", with = "droit::natures::en_nombre::option")]
        ordre: Option<NumeroDOrdre> = ORDRE,
        #[serde(skip_serializing_if = "Option::is_none")]
        le: Option<Jour> = CONSTITUE_LE,
    }
}

impl ChargeArretSignaler {
    /// Le signalement de l'arret de `salarie` qui suit `dernier_jour`, de sa `nature` : le suivant, constitue aujourd'hui.
    pub(crate) fn de(salarie: IdSalarie, dernier_jour: Jour, nature: NatureSignalement) -> ChargeArretSignaler {
        ChargeArretSignaler { salarie: salarie.into(), dernier_jour, nature, remplace: None, ordre: None, le: None }
    }

    /// Le signalement parti, refait pour se lire (`gestes::depart::refaire_le_signalement`) : son numero d'ordre et son
    /// jour de constitution, tels que le journal les dit.
    pub(crate) fn refait(salarie: IdSalarie, dernier_jour: Jour, nature: NatureSignalement, ordre: NumeroDOrdre, le: Jour) -> ChargeArretSignaler {
        ChargeArretSignaler { ordre: Some(ordre), le: Some(le), ..ChargeArretSignaler::de(salarie, dernier_jour, nature) }
    }
}

charge! {
    /// La charge de `arret-oublier`.
    #[derive(Debug)]
    struct ChargeArretOublier {
        salarie: SalarieDesigne = legendes::SALARIE,
        dernier_jour: Jour = DERNIER_JOUR_TRAVAILLE,
    }
}

charge! {
    /// La charge de `suspension-enregistrer`.
    #[derive(Debug)]
    struct ChargeSuspensionEnregistrer {
        salarie: SalarieDesigne = legendes::SALARIE,
        debut: Jour = DEBUT,
        fin: Jour = dit("Dernier jour", "son dernier jour"),
        motif: MotifDeSuspension = dit("Motif", "le code du motif"),
        contrat: Option<NumeroContrat> = dit("Contrat", "le contrat, quand plusieurs couvrent le jour"),
        heures: Option<Heures> = HEURES_CHOMEES,
        heures_avant: Option<Heures> = HEURES_AVANT,
        heures_apres: Option<Heures> = HEURES_APRES,
        taux: Option<Par<Montant, Heures>> = TAUX_DE_L_HEURE,
        note: Option<String> = dit("Note", "une note libre"),
    }
}

charge! {
    /// La charge de `suspension-saisie` : l'absence telle qu'elle se saisit, chaque champ vide tant qu'il n'est pas dit
    /// (les champs de `suspension-enregistrer`, que ses cases portent), et la carte d'ou l'on vient (le numero et le debut
    /// de son contrat : c'est le sien qu'elle suspend).
    #[derive(Debug)]
    struct ChargeSuspensionSaisie {
        salarie: Option<SalarieDesigne> = dit("Salarié", "le salarié absent"),
        debut: Option<Jour> = dit("Premier jour d'absence", "le premier jour de l'absence"),
        fin: Option<Jour> = dit("Dernier jour", "son dernier jour"),
        motif: Option<MotifDeSuspension> = dit("Motif", "le code du motif"),
        contrat: Option<NumeroContrat> = dit("Contrat", "le contrat, quand plusieurs couvrent le jour"),
        heures: Option<Heures> = HEURES_CHOMEES,
        heures_avant: Option<Heures> = HEURES_AVANT,
        heures_apres: Option<Heures> = HEURES_APRES,
        taux: Option<Par<Montant, Heures>> = TAUX_DE_L_HEURE,
        note: Option<String> = dit("Note", "une note libre"),
        carte_numero: Option<NumeroContrat> = CARTE_NUMERO,
    }
}

/// Ce qu'une activite partielle dit de plus (`SuspensionSaisie::heures`, `taux`).
const HEURES_CHOMEES: Legende = dit("Heures chômées", "activité partielle : les heures non travaillées de la période, quand l'horaire baisse ; absentes, l'établissement ferme et toutes le sont");
const HEURES_AVANT: Legende = dit("Heures chômées avant le changement", "activité partielle : les heures non travaillées avant le jour où le contrat change, quand il change pendant l'absence ; absentes, toutes le sont");
const HEURES_APRES: Legende = dit("Heures chômées après le changement", "activité partielle : les heures non travaillées depuis le jour où le contrat change ; absentes, toutes le sont");
const TAUX_DE_L_HEURE: Legende = dit("Indemnité de l'heure", "activité partielle : ce que la compagnie verse par heure ; absente, le logiciel la calcule");

/// La carte d'ou l'on vient, quand une boite de saisie s'ouvre depuis elle : le numero de son contrat.
pub(crate) const CARTE_NUMERO: Legende = dit("Contrat de la carte", "le numéro du contrat de la carte d'où l'on vient");

charge! {
    /// La charge de `suspension-modifier` : le debut la designe ; la fin et le motif, s'ils se disent, changent.
    #[derive(Debug)]
    struct ChargeSuspensionModifier {
        salarie: SalarieDesigne = legendes::SALARIE,
        debut: Jour = DEBUT,
        fin: Option<Jour> = dit("Nouvelle fin", "sa nouvelle fin"),
        motif: Option<MotifDeSuspension> = dit("Nouveau motif", "son nouveau motif"),
        heures: Option<Heures> = HEURES_CHOMEES,
        #[serde(default, deserialize_with = "crate::declaration::ou_videe")]
        heures_avant: Option<Option<Heures>> = HEURES_AVANT,
        #[serde(default, deserialize_with = "crate::declaration::ou_videe")]
        heures_apres: Option<Option<Heures>> = HEURES_APRES,
        taux: Option<Par<Montant, Heures>> = TAUX_DE_L_HEURE,
        retirer: Option<Vec<JourARetirer>> = JOURS_A_RETIRER,
    }
}

/// Les jours payes pendant un imprevu a retirer de leur ligne : ceux que la route offre, coches.
const JOURS_A_RETIRER: Legende = dit("Jours à retirer", "les jours payés pendant l'imprévu à retirer de leur ligne, parmi ceux que la route offre (choix)");

/// UN JOUR PAYE PENDANT UN IMPREVU, A RETIRER DE SA LIGNE (`retirer` de `arret-indemnites` et de `suspension-modifier`) :
/// l'un de ceux que la route offre (la case `retirer`), paye sur une carte en saisie.
///
/// Jour payé pendant un imprévu, à retirer de sa ligne : l'un de ceux que la route offre, coché dans ce que l'imprévu
/// enregistré appelle encore.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(transparent)]
struct JourARetirer(Jour);

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for JourARetirer {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::ChoixRendu;
}

charge! {
    /// La charge de `suspension-oublier`.
    #[derive(Debug)]
    struct ChargeSuspensionOublier {
        salarie: SalarieDesigne = legendes::SALARIE,
        debut: Jour = DEBUT,
    }
}

charge! {
    /// La charge de `fin-contrat-signaler` (`remplace`, `ordre`, `le` : comme `arret-signaler`). Le geste
    /// qu'offre le rappel d'une fin de contrat l'ecrit aussi (`ChargeFinContratSignaler::de`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeFinContratSignaler {
        mois: Mois = legendes::MOIS,
        salarie: SalarieDesigne = legendes::SALARIE,
        #[serde(skip_serializing_if = "Option::is_none")]
        remplace: Option<IdentifiantDeDeclaration> = REMPLACE,
        #[serde(default, skip_serializing_if = "Option::is_none", with = "droit::natures::en_nombre::option")]
        ordre: Option<NumeroDOrdre> = ORDRE,
        #[serde(skip_serializing_if = "Option::is_none")]
        le: Option<Jour> = CONSTITUE_LE,
    }
}

impl ChargeFinContratSignaler {
    /// Le signalement de la fin du contrat de `salarie` en `mois` : le suivant, constitue aujourd'hui.
    pub(crate) fn de(mois: Mois, salarie: IdSalarie) -> ChargeFinContratSignaler {
        ChargeFinContratSignaler { mois, salarie: salarie.into(), remplace: None, ordre: None, le: None }
    }

    /// Le signalement parti, refait pour se lire (`gestes::depart::refaire_le_signalement`).
    pub(crate) fn refait(mois: Mois, salarie: IdSalarie, ordre: NumeroDOrdre, le: Jour) -> ChargeFinContratSignaler {
        ChargeFinContratSignaler { ordre: Some(ordre), le: Some(le), ..ChargeFinContratSignaler::de(mois, salarie) }
    }
}

charge! {
    /// La charge de `fin-contrat-documents`. Le geste « Papiers de fin » d'une fin due l'ecrit aussi (`gestes_d_une_fin`), et
    /// le geste « Attestation de stage » de la carte d'un stage (`GestesDeLaCarte`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeFinContratDocuments {
        mois: Mois = legendes::MOIS,
        salarie: SalarieDesigne = legendes::SALARIE,
        #[serde(skip_serializing_if = "Option::is_none")]
        contrat: Option<NumeroContrat> = dit("Contrat", "le numéro du contrat, quand plusieurs contrats du salarié se terminent ce mois ; sinon celui qui se termine"),
        #[serde(skip_serializing_if = "Option::is_none")]
        le: Option<Jour> = dit("Établis le", "le jour où ils s'établissent ; sinon aujourd'hui"),
    }
}

impl ChargeFinContratDocuments {
    /// Les papiers de la fin en `mois` du contrat `numero` de `salarie`, etablis aujourd'hui.
    pub(crate) fn de(mois: Mois, salarie: IdSalarie, contrat: Option<NumeroContrat>) -> ChargeFinContratDocuments {
        ChargeFinContratDocuments { mois, salarie: salarie.into(), contrat, le: None }
    }
}

/// Le jour de constitution d'un signalement ou d'un document : celui que la charge dit ; absent, aujourd'hui (la fiche de
/// la route le dit).
fn constitue_le(ctx: &Contexte, le: Option<Jour>) -> Jour {
    match le {
        Some(j) => j,
        None => ctx.aujourdhui,
    }
}

/// LE NUMERO D'ORDRE D'UN SIGNALEMENT, tel qu'il arrive a la marche qui l'ecrit : dit (la charge, la piece partie qu'on
/// refait), ou le prochain, sur ce que les bilans ranges disent (`gestes::releve::plateforme_lue`).
pub(crate) enum OrdreDuSignalement {
    Dit(NumeroDOrdre),
    Prochain { pas_lue: Option<String>, dit: Vec<String> },
}

/// Le numero d'ordre (`S20.G00.05.004`) d'un signalement : celui qui est dit ; sinon un de plus que le plus grand de tous
/// ceux que la compagnie a deja envoyes, arrets, reprises, fins de contrat et amorcages confondus (cahier technique DSN,
/// p. 136 : « Pour un signalement, ce numero ne doit pas etre remis a zero afin qu'il soit unique quel que soit le mois
/// d'emission ») ; LA PLATE-FORME FAIT FOI, et ce qu'il faut en dire part avec les avertissements.
fn ordre_du_signalement(ctx: &Contexte, ordre: OrdreDuSignalement) -> R<(NumeroDOrdre, Vec<crate::mois::AvisVu>)> {
    match ordre {
        OrdreDuSignalement::Dit(n) => Ok((n, Vec::new())),
        OrdreDuSignalement::Prochain { pas_lue, dit } => {
            let connu = envois::ordre_signalements::dernier_ordre_connu(ctx, pas_lue)?;
            Ok((NumeroDOrdre::suivant(connu.dernier)?, connu.avertissements.iter().map(crate::mois::AvisVu::de).chain(dit.into_iter().map(crate::mois::AvisVu::constat)).collect()))
        }
    }
}

/// LA ROUTE D'UN SIGNALEMENT, en deux temps (`Escalier::par_la_boite`) : l'ordre dit s'ecrit aussitot ; sinon la saisie se
/// verifie (`verifier`, sans les paies : pas de plate-forme pour un refus), puis les bilans des trois mois que la
/// plate-forme garde se cherchent, le journal lu ; la marche qui les range ecrit le signalement (`signaler`), qui
/// verifie tout.
fn signaler_en_escalier<T: Dite>(escalier: &Escalier, dit: Option<NumeroDOrdre>, verifier: impl FnOnce(&Contexte) -> R<()>, signaler: impl FnOnce(&Contexte, OrdreDuSignalement) -> R<T>) -> R<Rendu> {
    escalier.par_la_boite(
        |ctx| {
            if let Some(n) = dit {
                return Ok((Some(OrdreDuSignalement::Dit(n)), None));
            }
            verifier(ctx)?;
            let debut = match envois::ordre_signalements::depuis_trois_mois() {
                Ok(d) => d,
                Err(e) => return Ok((Some(OrdreDuSignalement::Prochain { pas_lue: Some(e.phrase), dit: Vec::new() }), None)),
            };
            let boite = crate::gestes::releve::bilans_a_chercher(ctx, envois::releve_retours::EnvironnementNetEntreprises::Production, debut)?;
            if boite.is_some() {
                envois::journal::dernier_ordre_des_signalements(&ctx.racine).map_err(|m| m.reclasser(Classe::Refuse))?;
            }
            Ok((None, boite))
        },
        |ctx, ordre, range| {
            let ordre = match ordre {
                Some(o) => o,
                None => crate::gestes::releve::plateforme_lue(ctx, range).map(|(pas_lue, dit)| OrdreDuSignalement::Prochain { pas_lue, dit })?,
            };
            en_json(signaler(ctx, ordre)?)
        },
    )
}

/// LA ROUTE `arret-signaler`, en escalier (`signaler_en_escalier`).
pub(crate) fn route_arret_signaler(escalier: &Escalier, charge: &Charge) -> R<Rendu> {
    let c: ChargeArretSignaler = charge.lire()?;
    signaler_en_escalier(escalier, c.ordre, |ctx| arret_a_signaler(ctx, &c, None).map(|_| ()), |ctx, ordre| signaler_l_arret(ctx, &variables_de_la_compagnie(&ctx.lu), &c, None, ordre))
}

/// LA ROUTE `fin-contrat-signaler`, en escalier (`signaler_en_escalier`).
pub(crate) fn route_fin_contrat_signaler(escalier: &Escalier, charge: &Charge) -> R<Rendu> {
    let c: ChargeFinContratSignaler = charge.lire()?;
    signaler_en_escalier(escalier, c.ordre, |ctx| fin_a_signaler(ctx, &c), |ctx, ordre| signaler_la_fin(ctx, &variables_de_la_compagnie(&ctx.lu), &c, false, ordre))
}

// ------------------------------------------------------------------ les reponses

/// `imprevus` : les imprevus resumes, et ce que l'ecran lit de chacun ; les motifs se lisent quand leur case s'ouvre.
#[derive(Debug, Serialize)]
struct ReponseImprevus {
    imprevus: Vec<Resume>,
    /// Pour un mois, la carte de l'écran sous laquelle chaque imprévu se montre, dans leur ordre (`cartes_des_imprevus`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cartes: Vec<Option<engagement::stock::AdresseDeLaCarte>>,
    /// Pour un salarie, ce qui saisit un imprevu de plus (`saisir_un_imprevu`) ; pour un mois, la carte de chaque
    /// engagement le porte.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    gestes: Vec<crate::etapes::Action>,
    /// Le titre des imprevus d'un salarie (son dossier), quand il en a.
    #[serde(skip_serializing_if = "Option::is_none")]
    titre: Option<&'static str>,
}

/// Le titre des imprevus d'un salarie.
const SES_IMPREVUS: &str = "Ses imprévus";

/// CE QUE LA BOITE D'UN IMPREVU RECOIT D'OU ELLE S'OUVRE : son salarie, et, depuis la carte d'un engagement, le numero de
/// son contrat, qui est le contrat que l'imprevu touche quand plusieurs couvrent son jour (`contrat_de_la_saisie`). Une
/// carte validee porte toujours son numero (`engagement::numeros::a_la_validation`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChargeDeLaPorte {
    #[serde(skip_serializing_if = "Option::is_none")]
    salarie: Option<IdSalarie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    carte_numero: Option<NumeroContrat>,
}

/// LES GESTES QUI SAISISSENT UN IMPREVU, sur la carte d'un engagement valide et dans le dossier d'un salarie : un arret, une
/// absence, chacun la lecture qui rend sa boite de saisie (`SaisieDUnImprevu`), et ce qu'il couvre au survol.
pub(crate) fn saisir_un_imprevu(salarie: Option<IdSalarie>, carte_numero: Option<NumeroContrat>) -> Vec<crate::etapes::Action> {
    let charge = ChargeDeLaPorte { salarie, carte_numero };
    vec![
        crate::etapes::action(Route::ArretObligations, charge.clone(), None, "Un arrêt de travail".to_string()).expliquee("maladie, accident, maternité"),
        crate::etapes::action(Route::SuspensionSaisie, charge, None, "Une absence".to_string()).expliquee("congé parental, sans solde"),
    ]
}

/// `fins-de-contrat` : l'ecran de CE QUI EST DU (`EcranDesDus`) ; le pourquoi de chaque fin se lit sous son rang, quand
/// on le deplie.
#[derive(Debug, Serialize)]
struct ReponseFins {
    mois: Mois,
    #[serde(flatten)]
    ecran: EcranDesDus,
}

/// L'ECRAN DE CE QUI EST DU dans un mois (la colonne du mois) : un rang par chose due, sous son titre, dans son rang (une
/// carte a corriger, puis le plus presse) ; une obligation d'un arret, une fin de contrat qui se signale, une carte a
/// corriger, chacune sa pastille, pour qui et sa date butoir, ses gestes, et ce qui lui manque, chaque case qui manque
/// un geste qui y mene (`CaseDUneCarte`) ; le « pourquoi » de chacune, replie dessous. Rien de du : rien.
type EcranDesDus = crate::ecran::EcranRendu<crate::etapes::ChargeDuGeste, droit::fiche::CaseDeFiche>;
/// Obligation due d'un arrêt, dans ce qui est dû du mois : `imprevus`, `dus` : pour qui, son rang parmi ce qui est dû,
/// qui se range en texte avec celui des fins de contrat dues de `fins-de-contrat`, `Obligation::rang`, l'obligation,
/// ses gestes.
type RangDu = crate::ecran::RangDeLEcran<crate::etapes::ChargeDuGeste>;

/// Le titre de ce qui est du, au-dessus des obligations dues des arrets et des fins de contrat.
const CE_QUI_EST_DU: &str = "Ce qui est dû";

/// Le rang d'une carte a corriger parmi ce qui est du : devant toute obligation (`Obligation::rang`).
const RANG_D_UNE_CARTE_A_CORRIGER: &str = "0";

/// Les libelles des gestes qui signalent.
const SIGNALER_L_ARRET: Affiche = Affiche::new("Signaler l'arrêt");
const SIGNALER_LA_REPRISE: Affiche = Affiche::new("Signaler la reprise");
const SIGNALER_LA_FIN: Affiche = Affiche::new("Signaler la fin");
const PAPIERS_DE_FIN: Affiche = Affiche::new("Papiers de fin");

/// LE GESTE QUI FAIT UNE OBLIGATION DUE D'UN ARRET : le signalement de l'arret (ou son rectificatif), de sa reprise, qui
/// s'ecrit puis se depose (sa reponse dit la `suite`) ; une obligation hors DSN, qui se dit faite
/// (`Obligation::geste_qui_la_dit_faite`). Aucun pour une autre. Un signalement deja parti fait saisir celui qu'il
/// remplace.
pub(crate) fn geste_qui_fait(a: &ResumeDArret, o: &crate::obligations::Obligation) -> R<Option<GesteDEcheance>> {
    use crate::obligations::CleDObligation as C;
    let (nature, libelle) = match o.cle {
        C::SignalementArret | C::SignalementArretRectificatif => (NatureSignalement::Arret, SIGNALER_L_ARRET),
        C::SignalementReprise => (NatureSignalement::Reprise, SIGNALER_LA_REPRISE),
        _ => return o.geste_qui_la_dit_faite(a.salarie(), a.dernier_jour_travaille()),
    };
    // Un signalement ne se doit que d'un arret dont ce qui est parti se lit (`obligations::de_l_arret`).
    let CeQuiEnEstParti::Lu { deja_signale, .. } = &a.base.ce_qui_en_est_parti else { return Ok(None) };
    let mut ce_que_c_est = vec![a.dit.quoi.clone(), a.dit.periode.clone()];
    if nature == NatureSignalement::Reprise {
        ce_que_c_est.extend(a.dit.reprise_dit.clone());
    }
    let phrases = vec![ce_que_c_est.join(", "), crate::ouverture::phrases::SIGNALEMENT_DSN.to_string()];
    let charge = ChargeArretSignaler::de(a.salarie().clone(), a.dernier_jour_travaille(), nature);
    let geste = GesteDeRoute::de(Route::ArretSignaler, charge.into(), libelle).disant(phrases);
    Ok(Some(match deja_signale.get(&nature) {
        // Deja parti : sa case « remplace » dit, dans son aide, ce qu'il remplacerait.
        Some(deja) => geste.saisissant(vec![case!(ChargeArretSignaler, remplace).aidant(format!("{}. {}", deja, crate::ouverture::phrases::DEJA_SIGNALE))]),
        None => geste,
    }))
}

/// LE SIGNALEMENT D'UNE FIN DUE, qui s'ecrit puis se depose (sa reponse dit la `suite`), en bouton : c'est le chemin de
/// tous, avant celui de la dire declaree ailleurs, en lien (`rappels::geste_deja_declaree`) ; aucun tant qu'il lui manque une
/// case (`a_saisir`) : elle se dit d'abord dans la carte.
pub(crate) fn geste_du_signalement_de_fin(f: &FinLue) -> R<Option<GesteDEcheance>> {
    if !f.a_saisir.is_empty() {
        return Ok(None);
    }
    let charge = ChargeFinContratSignaler::de(f.mois, f.salarie.clone());
    let phrases = vec![format!("{} — {}", f.libelle_nature, f.contrat_dit), crate::ouverture::phrases::SIGNALEMENT_FIN.to_string()];
    Ok(Some(GesteDeRoute::de(Route::FinContratSignaler, charge.into(), SIGNALER_LA_FIN).saisissant(vec![case!(ChargeFinContratSignaler, remplace)]).disant(phrases).secondaire()))
}

/// LES GESTES D'UNE FIN DUE : la signaler (`geste_du_signalement_de_fin`), ecrire les deux papiers qu'on remet au
/// salarie qui part (sa boite dit d'abord ce qu'il faut savoir en les remettant), et la dire deja declaree ailleurs.
fn gestes_d_une_fin(f: &FinLue) -> R<Vec<GesteDEcheance>> {
    let mut gestes: Vec<GesteDEcheance> = geste_du_signalement_de_fin(f)?.into_iter().collect();
    let papiers = ChargeFinContratDocuments::de(f.mois, f.salarie.clone(), f.numero.clone());
    let avis = documents::fin_de_contrat::avis_de_remise()?.iter().map(crate::mois::AvisVu::de).collect();
    gestes.push(GesteDeRoute::de(Route::FinContratDocuments, papiers.into(), PAPIERS_DE_FIN).avisant(avis));
    gestes.push(crate::rappels::geste_deja_declaree(f)?);
    Ok(gestes)
}

/// Ce que rend une boite de saisie (`suspension-saisie`, `arret-obligations`).
pub(crate) const SAISIE_REND: &str = "une boîte : cases, encarts, enregistrer (absent quand il ne pourrait que refuser : un encart dit pourquoi) ; \
    se_relit_a_chaque_case : la rappeler avec les cases remplies";

/// LA BOITE QUI SAISIT UN IMPREVU, telle qu'une lecture la rend pour les faits deja dits (`suspension-saisie` pour une
/// absence, `arret-obligations` pour un arret) : son titre, ses cases ouvertes dans l'ordre ou elle les montre (chacune
/// sous la cle du champ de la charge du geste qui l'enregistre, avec sa forme, son libelle, son aide, ses choix, sa
/// valeur, ce que le moteur propose et ce qu'il dit sous elle), ce qu'elle dit sous ses cases (`dit`), et le geste qui
/// l'enregistre (sa route, sa charge deja remplie de ce qui est sur, son libelle ; les cases y vont chacune sous sa cle).
/// La page la redemande a chaque case changee, avec ce qui est saisi, et la redessine (`js/imprevus.js`).
#[derive(Debug, Serialize)]
pub(crate) struct SaisieDUnImprevu {
    /// Son geste, aucun quand il ne pourrait que refuser : aucun contrat ne couvre le jour, ou le salarie ne se lit pas
    /// (un encart dit pourquoi, et la boite n'a qu'« Annuler »).
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<crate::ecran::EcranRendu<ChargeDeLaSaisie, &'static str>>,
}

impl Dite for SaisieDUnImprevu {}

impl SaisieDUnImprevu {
    /// La boite titree `titre`, de ces cases, disant `dit`, enregistree par `route` avec la charge que `salarie` et `contrat`
    /// remplissent deja, et qui exige les siennes ; sans geste quand le salarie ne se lit pas (`salarie_illisible`) ou qu'aucun contrat ne couvre
    /// le jour.
    pub(crate) fn de(titre: String, cases: Vec<CaseDeLaFiche<&'static str>>, dit: Vec<String>, route: Route, salarie: Option<SalarieDesigne>, salarie_illisible: bool, contrat: &ContratDeLaSaisie) -> SaisieDUnImprevu {
        let ne_peut_que_refuser = salarie_illisible || matches!(contrat, ContratDeLaSaisie::Aucun(_));
        let charge = ChargeDeLaSaisie { salarie, contrat: contrat.porte() };
        let enregistrer = (!ne_peut_que_refuser).then(|| EnregistrerLEcran::a_plat(route, charge, crate::ENREGISTRER));
        let encarts = dit.into_iter().map(|x| crate::Encart::de(socle::ecran::EtatDEcran::Information, "", x)).collect();
        let cases = cases.into_iter().map(|c| c.exigee_par(route)).collect();
        let ecran = crate::ecran::EcranRendu { cases, encarts, enregistrer, se_relit_a_chaque_case: true, ..crate::ecran::EcranRendu::vide() };
        SaisieDUnImprevu { boite: crate::ecran::EcranEnBoite { titre, fermer: "Annuler", se_ferme_apres_un_geste: false, ecran } }
    }
}

/// Ce que le geste qui enregistre un imprevu porte deja : le salarie, et le contrat suspendu quand la boite ne le demande
/// pas et qu'il se sait (celui de la carte d'ou l'on vient).
#[derive(Debug, Serialize)]
pub(crate) struct ChargeDeLaSaisie {
    #[serde(skip_serializing_if = "Option::is_none")]
    salarie: Option<SalarieDesigne>,
    #[serde(skip_serializing_if = "Option::is_none")]
    contrat: Option<NumeroContrat>,
}

/// LE CONTRAT QU'UN IMPREVU EN SAISIE SUSPEND, tel que sa boite le traite (`contrat_de_la_saisie`).
pub(crate) enum ContratDeLaSaisie {
    /// Le jour n'est pas encore dit, ou un seul contrat le couvre : rien ne se demande, et le geste n'en porte pas (la
    /// route qui enregistre prend le seul, `contrat_suspendu`).
    RienADemander,
    /// Le contrat de la carte d'ou l'on vient, parmi ceux qui couvrent le jour : rien ne se demande, le geste le porte.
    LeSien(NumeroContrat),
    /// Plusieurs contrats couvrent le jour : la case qui le fait choisir, chacun son numero et ce qu'il dit (aucune case
    /// quand aucun n'a de numero) ; et, pour chaque contrat qui n'a pas encore de numero, la phrase qui le dit.
    AChoisir { choix: Vec<Choix>, sans_numero: Vec<String> },
    /// Aucun contrat ne couvre le jour : la phrase qui le dit (il n'y a rien a suspendre).
    Aucun(String),
}

/// La case qui fait choisir le contrat, son libelle.
const QUEL_CONTRAT: Affiche = Affiche::new("Quel contrat");

impl ContratDeLaSaisie {
    /// Ce que le geste qui enregistre porte deja : le sien.
    fn porte(&self) -> Option<NumeroContrat> {
        match self {
            ContratDeLaSaisie::LeSien(n) => Some(n.clone()),
            ContratDeLaSaisie::RienADemander | ContratDeLaSaisie::AChoisir { .. } | ContratDeLaSaisie::Aucun(_) => None,
        }
    }

    /// Le contrat que l'imprevu suspendrait, pour ce qui se lit avant l'enregistrement : le sien, ou celui qu'on a choisi
    /// (`choisi`) quand la boite le demande ; aucun sinon.
    pub(crate) fn voulu(&self, choisi: Option<&NumeroContrat>) -> Option<NumeroContrat> {
        match self {
            ContratDeLaSaisie::LeSien(n) => Some(n.clone()),
            ContratDeLaSaisie::AChoisir { .. } => choisi.cloned(),
            ContratDeLaSaisie::RienADemander | ContratDeLaSaisie::Aucun(_) => None,
        }
    }

    /// La case qui le fait choisir (sous la cle `cle`, montrant `choisi`), quand la boite le demande et qu'un contrat a
    /// de quoi se choisir (son numero).
    pub(crate) fn case(&self, cle: &'static str, choisi: Option<&NumeroContrat>) -> Option<CaseDeLaFiche<&'static str>> {
        match self {
            ContratDeLaSaisie::AChoisir { choix, .. } if !choix.is_empty() => {
                Some(CaseDeLaFiche::de_la_boite(cle, QUEL_CONTRAT, crate::catalogue::Forme::ChoixRendu, "", choisi.and_then(ValeurDeCase::de)).offrant(choix.clone()))
            }
            ContratDeLaSaisie::AChoisir { .. } | ContratDeLaSaisie::RienADemander | ContratDeLaSaisie::LeSien(_) | ContratDeLaSaisie::Aucun(_) => None,
        }
    }

    /// Ce que la boite en dit : qu'aucun contrat ne couvre le jour ; qu'un contrat a choisir n'a pas encore de numero.
    pub(crate) fn dit(&self) -> Option<String> {
        match self {
            ContratDeLaSaisie::Aucun(p) => Some(p.clone()),
            ContratDeLaSaisie::AChoisir { sans_numero, .. } if !sans_numero.is_empty() => Some(sans_numero.join(" ")),
            ContratDeLaSaisie::AChoisir { .. } | ContratDeLaSaisie::RienADemander | ContratDeLaSaisie::LeSien(_) => None,
        }
    }
}

/// LE CONTRAT QUE SUSPENDRAIT L'IMPREVU DU SALARIE `cle` QUI COMMENCE (ou dont le dernier jour travaille est) `jour`,
/// parmi ceux qui couvrent ce jour (`contrats_au`) : un seul, rien a demander ; celui de la carte d'ou l'on vient
/// (`carte_numero`, le numero de son contrat), le sien ; plusieurs, a choisir ; aucun, la phrase qui le dit. Sans
/// salarie ni jour, rien a demander encore.
pub(crate) fn contrat_de_la_saisie(ctx: &Contexte, cle: Option<&IdSalarie>, jour: Option<Jour>, carte_numero: Option<&NumeroContrat>) -> R<ContratDeLaSaisie> {
    let (Some(cle), Some(jour)) = (cle, jour) else { return Ok(ContratDeLaSaisie::RienADemander) };
    let contrats = contrats_au(ctx, cle, jour)?;
    if contrats.is_empty() {
        return Ok(ContratDeLaSaisie::Aucun(format!("Aucun contrat de {} ne couvre le {} : il n'y a rien à suspendre. L'absence d'un stagiaire se dit dans « Heures de présence ce mois », sur sa carte.", ctx.nomme(cle), jour.jj_mm_aaaa())));
    }
    if contrats.len() == 1 {
        return Ok(ContratDeLaSaisie::RienADemander);
    }
    if let Some(n) = carte_numero.filter(|n| contrats.iter().any(|c| c.numero.as_ref() == Some(*n))) {
        return Ok(ContratDeLaSaisie::LeSien(n.clone()));
    }
    // Chaque contrat se dit en une ligne : son numero et sa periode ; un contrat sans numero ne se designe pas (la charge
    // le nomme par son numero), il ne s'offre pas : la boite dit qu'il recoit son numero a la validation de son
    // engagement (`engagement::numeros::a_la_validation`).
    let (mut choix, mut sans_numero) = (Vec::new(), Vec::new());
    for k in &contrats {
        let periode = match k.periode.fin() {
            Some(f) => format!("du {} au {}", k.periode.debut().jj_mm_aaaa(), f.jj_mm_aaaa()),
            None => format!("depuis le {}", k.periode.debut().jj_mm_aaaa()),
        };
        match &k.numero {
            Some(numero) => choix.push(Choix::de(numero, format!("{}, {}", numero, periode))),
            None => sans_numero.push(format!(
                "Le contrat de {} {} n'a pas encore de numéro : il le reçoit à la validation de son engagement. Validez-le, puis choisissez-le ici.",
                ctx.nomme(cle),
                periode
            )),
        }
    }
    Ok(ContratDeLaSaisie::AChoisir { choix, sans_numero })
}

/// Le titre d'une boite de saisie : ce qu'elle saisit, et pour qui (le nom du salarie, quand il se lit).
pub(crate) fn titre_de_la_saisie(ctx: &Contexte, quoi: &str, cle: Option<&IdSalarie>) -> String {
    match cle {
        Some(c) => format!("{} — {}", quoi, ctx.nomme(c)),
        None => quoi.to_string(),
    }
}

/// Le salarie d'une boite de saisie, lu : sa cle, ou la phrase qui dit pourquoi il ne se lit pas (la boite la dit, et
/// c'est la route qui enregistre qui le refusera).
pub(crate) fn salarie_de_la_saisie(ctx: &Contexte, salarie: Option<&SalarieDesigne>) -> (Option<IdSalarie>, Option<String>) {
    match salarie.map(|s| ctx.cle_du_salarie(s)) {
        Some(Ok(cle)) => (Some(cle), None),
        Some(Err(m)) => (None, Some(m.phrase)),
        None => (None, None),
    }
}

/// La note d'une boite de saisie : une case de texte, sous « Avancé », qui dit ce qu'elle est.
pub(crate) fn case_de_la_note(cle: &'static str, note: Option<&String>) -> CaseDeLaFiche<&'static str> {
    CaseDeLaFiche::de_la_boite(cle, NOTE, forme_du_type::<_, String>(), "", note.and_then(ValeurDeCase::de))
        .avancee()
        .disant(vec!["Une note pour vous : elle ne part nulle part.".to_string()])
}

const NOTE: Affiche = Affiche::new("Note");

/// `suspension-saisie` : la boite qui saisit une absence.
#[derive(Debug, Serialize)]
struct ReponseSaisieDUneAbsence {
    #[serde(flatten)]
    boite: SaisieDUnImprevu,
}

/// `suspension-saisie` : la boite qui saisit une absence, pour ce qui est deja dit. Ses cases : du, au, le contrat quand
/// plusieurs couvrent le premier jour (`contrat_de_la_saisie`), le motif (ceux qui se declarent, `motifs_de_suspension`),
/// les heures et l'indemnite d'une activite partielle, la note ; ce qu'elle dit : qu'aucun contrat ne couvre le jour, et ce que fait une absence saisie. Rien n'est ecrit,
/// rien ne se refuse de l'absence elle-meme (c'est `suspension-enregistrer` qui refuse).
fn suspension_saisie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeSuspensionSaisie) -> R<ReponseSaisieDUneAbsence> {
    let (cle, illisible) = salarie_de_la_saisie(ctx, c.salarie.as_ref());
    let contrat = contrat_de_la_saisie(ctx, cle.as_ref(), c.debut, c.carte_numero.as_ref())?;
    let motifs = motifs_de_suspension()?.into_iter().map(|m| Choix::de(m.code, m.libelle_dit)).collect();
    let jour = |cle, libelle, v: Option<Jour>| CaseDeLaFiche::de_la_boite(cle, libelle, forme_du_type::<_, Jour>(), "", v.as_ref().and_then(ValeurDeCase::de));
    let mut cases = vec![
        jour(cle!(ChargeSuspensionEnregistrer, debut), Affiche::new("Du"), c.debut),
        jour(cle!(ChargeSuspensionEnregistrer, fin), Affiche::new("Au"), c.fin),
    ];
    cases.extend(contrat.case(cle!(ChargeSuspensionEnregistrer, contrat), c.contrat.as_ref()));
    cases.push(
        CaseDeLaFiche::de_la_boite(cle!(ChargeSuspensionEnregistrer, motif), Affiche::new("Motif"), forme_du_type::<_, MotifDeSuspension>(), "", c.motif.as_ref().and_then(ValeurDeCase::de))
            .offrant(motifs),
    );
    if c.motif == Some(MotifDeSuspension::ChomageSansRupture) {
        let coupee = match (cle.as_ref(), c.debut, c.fin) {
            (Some(cle), Some(debut), Some(fin)) => absence_coupee(ctx, compagnie, cle, c.contrat.as_ref().or(c.carte_numero.as_ref()), debut, fin),
            _ => Ok(None),
        };
        let dites = HeuresDites { heures: c.heures, avant: c.heures_avant, apres: c.heures_apres };
        cases.extend(dites.cases(coupee, "Vide", [case!(ChargeSuspensionEnregistrer, heures), case!(ChargeSuspensionEnregistrer, heures_avant), case!(ChargeSuspensionEnregistrer, heures_apres)]));
        cases.push(
            case!(ChargeSuspensionEnregistrer, taux).chiffree(c.taux)
                .avancee()
                .disant(vec!["Vide : le logiciel la calcule. À remplir si des primes ou un salaire variable comptent aussi (leur moyenne). Ce que vous donnez en plus de l'indemnité légale est un salaire : une ligne de prime sur la carte.".to_string()]),
        );
    }
    cases.push(case_de_la_note(cle!(ChargeSuspensionEnregistrer, note), c.note.as_ref()));
    let salarie_illisible = illisible.is_some();
    let dit: Vec<String> = illisible.into_iter().chain(contrat.dit()).collect();
    let titre = titre_de_la_saisie(ctx, "Une absence", cle.as_ref());
    Ok(ReponseSaisieDUneAbsence { boite: SaisieDUnImprevu::de(titre, cases, dit, Route::SuspensionEnregistrer, c.salarie, salarie_illisible, &contrat) })
}

/// Ce que rend un geste sur un arret : l'arret resume, et ce qui se lit du geste ; un arret qu'on vient d'enregistrer, ce
/// qu'il appelle encore (`appelle_encore`).
#[derive(Debug, Serialize)]
struct ReponseArret {
    arret: Resume,
    phrase: Phrase,
    #[serde(skip_serializing_if = "Option::is_none")]
    appelle_encore: Option<GesteDeRoute<Designe>>,
}

/// Ce que rend un geste sur une absence ; une absence qu'on vient d'enregistrer, ce qu'elle appelle encore.
#[derive(Debug, Serialize)]
struct ReponseSuspension {
    suspension: Resume,
    phrase: Phrase,
    #[serde(skip_serializing_if = "Option::is_none")]
    appelle_encore: Option<GesteDeRoute<Designe>>,
}

/// CE QU'UN IMPREVU QU'ON VIENT D'ENREGISTRER APPELLE ENCORE, quand il appelle quelque chose : un geste, et sa boite. Un
/// arret qui ouvre le maintien de salaire, ses indemnites journalieres (les cases de son geste `a_dire`) ; un arret ou
/// une absence pendant lesquels une carte paie des jours, ces jours, a cocher pour les retirer de leur ligne (`retirer`),
/// et ceux d'une carte deja modifiee, dits avec ce qu'elle demande (`MODIFIEE_DIT`). Rien n'y est obligatoire : les indemnites
/// se connaissent au releve de la caisse, et se reprennent sous la carte ; « Plus tard » la referme. Un seul
/// « Enregistrer » fait tout, en une marche (`arret-indemnites`, `suspension-modifier`). Rien d'appele : aucun.
fn appelle_encore(r: &Resume) -> Option<GesteDeRoute<Designe>> {
    let (geste, cachets, retirer) = match r {
        Resume::Arret(a) => {
            let d = Designe::Arret { salarie: a.salarie().clone(), dernier_jour: a.dernier_jour_travaille() };
            // Un arret qui ouvre le maintien de salaire appelle le geste de ses indemnites, ses cases comprises (`a_dire`) ;
            // un autre, celui qui les reprend sous la carte.
            let geste = match &a.a_dire {
                Some(g) => g.clone(),
                None => d.geste(Route::ArretIndemnites, JOURS_PAYES),
            };
            (geste, &a.cachets, case!(ChargeArretIndemnites, retirer))
        }
        Resume::Suspension(s) => {
            let d = Designe::Absence { salarie: s.salarie.clone(), debut: s.debut };
            (d.geste(Route::SuspensionModifier, JOURS_PAYES), &s.cachets, case!(ChargeSuspensionModifier, retirer))
        }
    };
    // Sans case a remplir ni jour a cocher, la boite n'aurait rien a enregistrer : sous l'imprevu, ses jours le disent.
    if geste.cases.is_empty() && cachets.iter().all(|c| c.carte.is_none()) {
        return None;
    }
    // Chaque jour paye s'offre une fois, quelles que soient les lignes qui le paient.
    let mut offerts: Vec<(Jour, Vec<&str>)> = Vec::new();
    for j in cachets.iter().filter(|c| c.carte.is_some()).flat_map(|c| &c.jours) {
        match offerts.iter_mut().find(|(x, _)| *x == j.iso) {
            Some((_, dits)) => dits.push(&j.phrase_du_mois),
            None => offerts.push((j.iso, vec![&j.phrase_du_mois])),
        }
    }
    let mut phrases = geste.phrases.clone();
    let mut cases = geste.cases.clone();
    if !offerts.is_empty() {
        phrases.push(JOURS_DIT.to_string());
        cases.push(retirer.offrant(offerts.into_iter().map(|(j, dits)| crate::ouverture::Choix::de(j.iso(), dits.join(" ; "))).collect()));
    }
    for c in cachets.iter().filter(|c| c.carte.is_none()) {
        let jours: Vec<&str> = c.jours.iter().map(|j| j.phrase_du_mois.as_str()).collect();
        phrases.push(format!("{}. {}", jours.join(" ; "), MODIFIEE_DIT));
    }
    Some(GesteDeRoute { clic: Bouton { rang: RangDuGeste::Principal, ..geste.clic }, cases, phrases, ..geste }.parti_par(crate::ENREGISTRER).ferme_par(PLUS_TARD))
}

/// Le titre de la boite des jours payes pendant un imprevu, ce qu'elle en dit, et le mot qui la laisse pour plus tard.
const JOURS_PAYES: Affiche = Affiche::new("Jours payés");
const JOURS_DIT: &str = "Des jours sont payés pendant l'imprévu : cocher ceux à retirer de l'engagement.";
const PLUS_TARD: Affiche = Affiche::new("Plus tard");

/// LES JOURS A RETIRER (`retirer`), CARTE PAR CARTE, verifies avant que rien ne s'ecrive : chacun est paye pendant
/// l'imprevu `imp` sur une carte (ceux que la route offre), et se retire de chaque ligne qui le paie. Chaque
/// carte s'ecrit ensuite une fois, avec tous ses jours, par le chemin de `enregistrer-saisie` (`retirer_les_jours`).
fn jours_a_retirer(ctx: &Contexte, imp: &Imprevu, jours: Option<&[JourARetirer]>) -> R<JoursARetirer> {
    let Some(jours) = jours.filter(|j| !j.is_empty()) else { return Ok(JoursARetirer { cartes: Vec::new(), nombre: 0, validee: false }) };
    let nombre = jours.iter().collect::<BTreeSet<_>>().len();
    let payes = magasin(imprevus::cachets_dans(ctx, imp))?;
    let mut par_carte: Vec<(Mois, imprevus::CarteDuRetrait, Vec<(engagement::ligne::RangDeLigne, Jour)>)> = Vec::new();
    for &JourARetirer(j) in jours {
        let ou: Vec<_> = payes.iter().filter_map(|(c, id)| id.as_ref().filter(|_| c.dates.contains(&j)).map(|id| (c, id))).collect();
        if ou.is_empty() {
            let pourquoi = match payes.iter().any(|(c, _)| c.dates.contains(&j)) {
                true => MODIFIEE_DIT,
                false => "Ce jour n'est pas payé pendant l'imprévu.",
            };
            return Err(refus(socle::mots!("Le {} ne se retire pas d'ici. {} Rien n'est changé.", j.jj_mm_aaaa(), pourquoi)));
        }
        for (c, id) in ou {
            match par_carte.iter_mut().find(|(m, i, _)| *m == c.mois && i == id) {
                Some((_, _, l)) => l.push((c.ligne, j)),
                None => par_carte.push((c.mois, id.clone(), vec![(c.ligne, j)])),
            }
        }
    }
    let validee = par_carte.iter().any(|(_, c, _)| c.validee);
    let cartes = par_carte
        .into_iter()
        .map(|(mois, c, l)| charge_du_retrait(mois, &c, l))
        .collect();
    Ok(JoursARetirer { cartes, nombre, validee })
}

/// La charge qui retire de la carte `c` de `mois` ces jours, chacun avec la ligne qui le paie (`enregistrer-saisie`).
fn charge_du_retrait(mois: Mois, c: &imprevus::CarteDuRetrait, lignes: Vec<(engagement::ligne::RangDeLigne, Jour)>) -> crate::mois::ChargeCase {
    crate::mois::ChargeCase { mois, changements: c.retirer(lignes), carte: crate::mois::CarteVisee::Ecrite(c.adresse.clone()), details: None }
}

/// Les cartes a ecrire pour retirer des jours payes pendant un imprevu, le nombre de jours retires, et si l'une est
/// validee : son retrait attend alors « Modifier l'engagement ».
struct JoursARetirer {
    cartes: Vec<crate::mois::ChargeCase>,
    nombre: usize,
    validee: bool,
}

/// Retire les jours, carte par carte (`jours_a_retirer`) ; rend ce qui s'en dit, rien s'il n'y en a pas.
fn retirer_les_jours(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, j: JoursARetirer) -> R<Option<String>> {
    let (n, validee) = (j.nombre, j.validee);
    for c in j.cartes {
        crate::mois::enregistrer_les_changements(ctx, compagnie, c)?;
    }
    Ok((n > 0).then(|| {
        let jours = if n == 1 { "Un jour retiré".to_string() } else { format!("{} jours retirés", n) };
        match validee {
            true => format!("{} sur la carte ; « Modifier l'engagement » l'écrit.", jours),
            false => format!("{} de l'engagement.", jours),
        }
    }))
}

/// `arret-signaler` : le fichier ecrit, et son depot (`suite`).
#[derive(Debug, Serialize)]
pub(crate) struct ReponseSignalement {
    /// Relatif a la compagnie : il s'ouvre et se depose par la porte des sorties du mois.
    fichier: socle::fichiers::CheminRelatif,
    phrase: Phrase,
    nature: NatureSignalement,
    #[serde(rename = "type")]
    type_declaration: TypeDeLaDeclaration,
    #[serde(with = "droit::natures::en_nombre")]
    ordre: NumeroDOrdre,
    avertissements: Vec<crate::mois::AvisVu>,
    suite: crate::etapes::Action,
}

/// CE QUI SUIT L'ECRITURE D'UN SIGNALEMENT : son depot (l'apercu du depot du fichier ecrit, puis le depot), le geste que
/// la reponse rend en `suite`. Ecrire un fichier n'engage rien ; le deposer engage tout : deux gestes.
/// Le fichier est relatif a la compagnie : le depot le trouve par la porte des sorties du mois (`depots::DeclarationEcrite`).
fn le_depot(fichier: &socle::fichiers::CheminRelatif) -> crate::etapes::Action {
    crate::etapes::action(Route::DepotApercu, crate::depots::DsnDesignee::du_fichier(fichier.clone()), Some(Route::Deposer), "Déposer".into())
}

/// `fin-contrat-signaler` : le fichier ecrit, et son depot (`suite`).
#[derive(Debug, Serialize)]
pub(crate) struct ReponseSignalementFin {
    suite: crate::etapes::Action,
    /// Relatif a la compagnie : il s'ouvre et se depose par la porte des sorties du mois.
    fichier: socle::fichiers::CheminRelatif,
    phrase: Phrase,
    #[serde(rename = "type")]
    type_declaration: TypeDeLaDeclaration,
    #[serde(with = "droit::natures::en_nombre")]
    ordre: NumeroDOrdre,
    preavis: String,
    avertissements: Vec<crate::mois::AvisVu>,
}

/// `fin-contrat-documents` : les papiers ecrits.
#[derive(Debug, Serialize)]
struct ReponsePapiers {
    phrase: Phrase,
    /// Les chemins sont relatifs a la compagnie : ils s'ouvrent par la porte des sorties du mois.
    papiers: Vec<socle::fichiers::CheminRelatif>,
    /// Leur dossier, qui s'ouvre aussitot : ils se remettent en main propre.
    a_regarder: socle::fichiers::CheminRelatif,
    avertissements: Vec<crate::mois::AvisVu>,
}

/// Ce que chaque route de ce module rend porte sa phrase.
macro_rules! dites {
    ($($t:ty),*) => {$(
        impl Dite for $t {
            fn phrase(&self) -> Option<&Phrase> {
                Some(&self.phrase)
            }
        }
    )*};
}
dites!(ReponseArret, ReponseSuspension, ReponseSignalement, ReponseSignalementFin, ReponsePapiers);
impl Dite for ReponseSaisieDUneAbsence {}
impl Dite for ReponseFins {}
impl Dite for ReponseImprevus {}

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    let compagnie = &variables_de_la_compagnie(&ctx.lu);
    match porte.route {
        Route::SuspensionSaisie => en_json(suspension_saisie(ctx, compagnie, charge.lire()?)?),
        Route::Imprevus => en_json(imprevus(ctx, compagnie, charge.lire()?)?),
        Route::FinsDeContrat => en_json(fins_de_contrat(ctx, compagnie, charge.lire()?)?),
        Route::ArretEnregistrer => {
            let c: ChargeArretEnregistrer = charge.lire()?;
            let mut r = arret_enregistrer(ctx, compagnie, &c)?;
            r.appelle_encore = appelle_encore(&r.arret);
            regulariser(ctx, compagnie, &c.salarie, c.dernier_jour, &mut r.phrase)?;
            en_json(r)
        }
        Route::ArretReprise => {
            let c: ChargeArretReprise = charge.lire()?;
            let mut r = arret_reprise(ctx, compagnie, &c)?;
            regulariser(ctx, compagnie, &c.salarie, c.dernier_jour, &mut r.phrase)?;
            en_json(r)
        }
        Route::ArretOublier => {
            let c: ChargeArretOublier = charge.lire()?;
            let mut r = arret_oublier(ctx, compagnie, &c)?;
            regulariser(ctx, compagnie, &c.salarie, c.dernier_jour, &mut r.phrase)?;
            en_json(r)
        }
        Route::ArretIndemnites => {
            let c: ChargeArretIndemnites = charge.lire()?;
            let mut r = arret_indemnites(ctx, compagnie, &c)?;
            regulariser(ctx, compagnie, &c.salarie, c.dernier_jour, &mut r.phrase)?;
            en_json(r)
        }
        Route::ArretProlonger => {
            let c: ChargeArretProlonger = charge.lire()?;
            let mut r = arret_prolonger(ctx, compagnie, &c)?;
            regulariser(ctx, compagnie, &c.salarie, c.dernier_jour, &mut r.phrase)?;
            en_json(r)
        }
        Route::SuspensionEnregistrer => {
            let c: ChargeSuspensionEnregistrer = charge.lire()?;
            let mut r = suspension_enregistrer(ctx, compagnie, &c)?;
            r.appelle_encore = appelle_encore(&r.suspension);
            regulariser(ctx, compagnie, &c.salarie, c.debut, &mut r.phrase)?;
            en_json(r)
        }
        Route::SuspensionModifier => {
            let c: ChargeSuspensionModifier = charge.lire()?;
            let mut r = suspension_modifier(ctx, compagnie, &c)?;
            regulariser(ctx, compagnie, &c.salarie, c.debut, &mut r.phrase)?;
            en_json(r)
        }
        Route::SuspensionOublier => {
            let c: ChargeSuspensionOublier = charge.lire()?;
            let mut r = suspension_oublier(ctx, compagnie, &c)?;
            regulariser(ctx, compagnie, &c.salarie, c.debut, &mut r.phrase)?;
            en_json(r)
        }
        Route::FinContratDocuments => en_json(fin_contrat_documents(ctx, compagnie, charge.lire()?)?),
        autre => Err(route_inconnue(autre.nom())),
    }
}

/// APRES L'ECRITURE D'UN IMPREVU : les engagements du salarie qui ont une paie ecrite d'un mois que l'imprevu touche
/// (`range_le` : le jour qui le range dans le magasin, `imprevus::jour_de_rangement`, que la charge dit ; ce mois-la et
/// les suivants) se revalident (`engagement::etats::rouvrir`) ; une paie partie qui change suit le chemin de toute
/// correction d'un mois parti, et la phrase dit ce qu'il entraine, avec les mots de « Modifier l'engagement »
/// (`crate::engagement::ce_que_le_changement_entraine`). Un chapitre qui ne se calcule pas s'ecrit refuse, et la carte de
/// son mois le dit ; la phrase en dit le premier, une fois par engagement.
fn regulariser(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &SalarieDesigne, range_le: Jour, phrase: &mut Phrase) -> R<()> {
    let cle = cle_du_nom(ctx, salarie)?;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let mut dit = Vec::new();
    for v in engagement::etats::rouvrir(ctx, compagnie, &cle, Mois::du_jour(&range_le), &departs)? {
        let lignes = crate::engagement::ce_que_le_changement_entraine(ctx, compagnie, &v, &departs)?;
        if !lignes.is_empty() {
            dit.push(format!("La paie partie change. {}", lignes.iter().map(|a| a.texte()).collect::<Vec<_>>().join(" ")));
        }
        let presentes = engagement::paies::presentes(&ctx.racine, v.objet())?;
        if let Some(refus) = presentes.range(Mois::du_jour(&range_le)..).find_map(|(_, c)| c.page().err()) {
            dit.push(format!("La paie attend : {}", refus.phrase));
        }
    }
    if !dit.is_empty() {
        *phrase = socle::phrase!("{} {}", phrase, dit.join(" "));
    }
    Ok(())
}

// ------------------------------------------------------------------ outils

#[track_caller]
fn refus(m: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, m)
}

/// Ce qu'une phrase dit d'un contrat qui n'a pas de numero (`engagement::numeros::numero_dit`).
const SANS_NUMERO: &str = "sans numéro";

/// La cle de la fiche que `salarie` designe, comme partout dans le moteur (`Contexte::cle_du_salarie` : la casse, les
/// accents, le prenom, le NIR ne comptent pas). Un nom qui ne designe personne se refuse avec sa phrase.
fn cle_du_nom(ctx: &Contexte, salarie: &SalarieDesigne) -> R<IdSalarie> {
    ctx.cle_du_salarie(salarie).map_err(|m| m.reclasser(Classe::Manque))
}

/// LE CONTRAT QU'UN IMPREVU SUSPEND : parmi ceux du salarie qui couvrent `jour` (`contrats_au`), celui que la charge
/// nomme (`voulu`, son numero), sinon le seul. Un imprevu designe son contrat par son numero et sa date de debut
/// (S21.G00.40.009 et .001) ; sans contrat, il n'y a rien a suspendre, et a deux, le cahier technique laisse le choix au
/// declarant : on le lui demande.
/// UN IMPREVU NE SE POSE QUE SUR UN ENGAGEMENT VALIDE (Leandre, 01/12/2026 : « ça n'a pas de sens, puisqu'on ne peut pas
/// faire de DPAE ni de contrat ») : un engagement en saisie n'a encore ni contrat ni declaration a suspendre.
pub(crate) fn contrat_suspendu(ctx: &Contexte, cle: &IdSalarie, jour: &Jour, voulu: Option<&NumeroContrat>) -> R<ContratAuJour> {
    let c = contrat_du_jour(ctx, cle, jour, voulu)?;
    if !c.validee {
        let quand = match c.periode.fin() {
            Some(f) => format!("du {} au {}", c.periode.debut().jj_mm_aaaa(), f.jj_mm_aaaa()),
            None => format!("depuis le {}", c.periode.debut().jj_mm_aaaa()),
        };
        return Err(refus(socle::mots!("L'engagement {} n'est pas validé : validez-le d'abord.", quand)));
    }
    Ok(c)
}

/// Le contrat que la charge nomme parmi ceux qui couvrent `jour`, sinon le seul (`contrat_suspendu`).
fn contrat_du_jour(ctx: &Contexte, cle: &IdSalarie, jour: &Jour, voulu: Option<&NumeroContrat>) -> R<ContratAuJour> {
    let candidats = contrats_au(ctx, cle, *jour)?;
    if let Some(voulu) = voulu {
        return match candidats.iter().find(|c| c.numero.as_ref() == Some(voulu)) {
            Some(c) => Ok(c.clone()),
            None => {
                let liste: Vec<String> = candidats.iter().map(|c| numero_dit(c.numero.as_ref(), "", "", SANS_NUMERO)).collect();
                Err(refus(socle::mots!(
                    "Contrat {} introuvable parmi ceux de {} qui couvrent le {} : {}",
                    voulu,
                    cle,
                    jour.jj_mm_aaaa(),
                    if liste.is_empty() { "aucun".to_string() } else { liste.join(", ") }
                )))
            }
        };
    }
    match candidats.len() {
        1 => Ok(candidats[0].clone()),
        0 => Err(refus(socle::mots!(
            "Aucun contrat de {} ne couvre le {} : il n'y a rien à suspendre. Vérifier la date, ou saisir le contrat. L'absence d'un \
stagiaire se dit dans « Heures de présence ce mois », sur sa carte.",
            cle,
            jour.jj_mm_aaaa()
        ))),
        _ => {
            let liste: Vec<String> = candidats
                .iter()
                .map(|c| match c.periode.fin() {
                    Some(f) => format!("{} du {} au {}", numero_dit(c.numero.as_ref(), "", "", SANS_NUMERO), c.periode.debut().iso(), f.iso()),
                    None => format!("{} depuis le {}", numero_dit(c.numero.as_ref(), "", "", SANS_NUMERO), c.periode.debut().iso()),
                })
                .collect();
            Err(refus(socle::mots!(
                "Plusieurs contrats de {} couvrent le {} ({}). Le choix est à vous : dire lequel.",
                cle,
                jour.jj_mm_aaaa(),
                liste.join(", ")
            ))
            .selon(&droit::avis::textes()?.deux_contrats_pendant_un_arret))
        }
    }
}

/// UN IMPREVU NE CHEVAUCHE PAS UN AUTRE IMPREVU DU MEME CONTRAT : un jour d'absence ne se retire qu'une fois du salaire,
/// et deux periodes qui se recouvrent sur le meme contrat sont deux declarations qui se contredisent (un salarie ne
/// travaille pas le dernier jour travaille d'un arret qui court deja). `sauf` : l'imprevu lui-meme, quand il change.
fn sans_chevauchement(ctx: &Contexte, nouveau: &Imprevu, sauf: Option<&Imprevu>) -> R<()> {
    // Un imprevu sans jour d'absence n'en retire aucun.
    let Some(le_sien) = magasin(imprevus::absence(nouveau))? else { return Ok(()) };
    let cle = nouveau.salarie();
    let debut = nouveau.contrat_debut();
    let numero = nouveau.contrat_numero();
    for autre in magasin(imprevus::tous(&ctx.racine))? {
        let lui_meme = sauf.map(|s| meme_imprevu(s, &autre)).transpose()?.is_some_and(|m| m);
        if lui_meme || meme_imprevu(nouveau, &autre)? {
            continue;
        }
        if !magasin(imprevus::du_contrat(&autre, cle, numero, &debut))? {
            continue;
        }
        let Some(l_autre) = magasin(imprevus::absence(&autre))? else { continue };
        if le_sien.croise(&l_autre).is_some() {
            return Err(refus(socle::mots!(
                "{} : du {} au {}, cet imprévu chevauche {} du {} au {} sur le même contrat ({}). Un jour d'absence ne se \
déclare et ne se retire qu'une fois : corrigez les dates, ou reprenez l'autre imprévu.",
                cle,
                le_sien.debut().jj_mm_aaaa(),
                le_sien.fin().jj_mm_aaaa(),
                if imprevus::est_un_arret(&autre) { "l'arrêt de travail" } else { "la suspension" },
                l_autre.debut().jj_mm_aaaa(),
                l_autre.fin().jj_mm_aaaa(),
                match numero {
                    Some(n) => n.to_string(),
                    None => debut.jj_mm_aaaa(),
                }
            )));
        }
    }
    Ok(())
}

/// Le meme imprevu : meme genre, meme salarie, meme jour de rangement.
fn meme_imprevu(a: &Imprevu, b: &Imprevu) -> R<bool> {
    Ok(a.genre() == b.genre() && a.salarie() == b.salarie() && magasin(imprevus::jour_de_rangement(a))? == magasin(imprevus::jour_de_rangement(b))?)
}

/// Le fichier du magasin du mois de `jour` : tous les imprevus qu'il range.
fn le_fichier(ctx: &Contexte, jour: &Jour) -> R<Vec<Imprevu>> {
    magasin(imprevus::du_fichier(&ctx.racine, jour.mois_civil()))
}

/// L'arret de ce salarie a ce dernier jour travaille : son indice, le fichier de son mois (tous imprevus compris), et
/// l'arret.
fn trouver_arret(ctx: &Contexte, cle: &IdSalarie, dernier: &Jour) -> R<Option<(usize, Vec<Imprevu>, ArretSaisi)>> {
    let liste = le_fichier(ctx, dernier)?;
    let mut trouve = None;
    for (i, x) in liste.iter().enumerate() {
        if let Imprevu::Arret(a) = x {
            if a.salarie == *cle && a.dernier_jour_travaille == *dernier {
                trouve = Some((i, a.clone()));
                break;
            }
        }
    }
    Ok(trouve.map(|(i, a)| (i, liste, a)))
}

/// La suspension de ce salarie qui commence ce jour : son indice, le fichier de son mois, et la suspension.
fn trouver_suspension(ctx: &Contexte, cle: &IdSalarie, debut: &Jour) -> R<Option<(usize, Vec<Imprevu>, SuspensionSaisie)>> {
    let liste = le_fichier(ctx, debut)?;
    let mut trouve = None;
    for (i, x) in liste.iter().enumerate() {
        if let Imprevu::Suspension(s) = x {
            if s.salarie == *cle && s.debut == *debut {
                trouve = Some((i, s.clone()));
                break;
            }
        }
    }
    Ok(trouve.map(|(i, s)| (i, liste, s)))
}

/// L'arret de ce salarie a ce dernier jour travaille, ou le refus qui dit ou les lire.
fn l_arret(ctx: &Contexte, cle: &IdSalarie, dernier: &Jour) -> R<(usize, Vec<Imprevu>, ArretSaisi)> {
    trouver_arret(ctx, cle, dernier)?.ok_or_else(|| {
        refus(socle::mots!("Aucun arrêt de {} dont le dernier jour travaillé soit le {} : choisissez un arrêt de la liste.", cle, dernier.jj_mm_aaaa()))
    })
}

/// La suspension de ce salarie qui commence ce jour, ou le refus.
fn la_suspension(ctx: &Contexte, cle: &IdSalarie, debut: &Jour) -> R<(usize, Vec<Imprevu>, SuspensionSaisie)> {
    trouver_suspension(ctx, cle, debut)?.ok_or_else(|| refus(socle::mots!("Aucune suspension de {} qui commence le {}.", cle, debut.jj_mm_aaaa())))
}

/// Ecrit le fichier du mois de `jour` du magasin des imprevus (`imprevus/AAAA-MM.json`) : les arrets ET les suspensions
/// qu'il range, tels que la liste les donne.
fn ecrire(ctx: &Contexte, jour: &Jour, liste: Vec<Imprevu>) -> R<()> {
    imprevus::ecrire(&ctx.racine, jour.mois_civil(), liste).map_err(|m| m.reclasser(Classe::Disque))
}

/// CE QUI EST PARTI D'UN IMPREVU, pour une route qui en a besoin pour ecrire (`obligations::ce_qui_est_parti`) : ce qui
/// ne se lit pas la refuse, avant qu'elle n'ecrive.
fn ses_envois(ctx: &Contexte, imp: &Imprevu) -> R<Vec<crate::obligations::EnvoiDeLArret>> {
    crate::obligations::ce_qui_est_parti(ctx, imp)?
}

/// Les mois des DSN mensuelles qui ont reporte l'imprevu (nature 01).
fn reporte_par(envois: &[crate::obligations::EnvoiDeLArret]) -> Vec<Mois> {
    envois.iter().filter(|x| x.nature_declaration == NatureDeLaDeclaration::Mensuelle).filter_map(|x| x.mois).collect()
}

/// Les signalements de cette nature (04, 05) partis, parmi ce qui est parti de l'arret.
fn partis(envois: &[crate::obligations::EnvoiDeLArret], nature: NatureSignalement) -> impl Iterator<Item = &crate::obligations::EnvoiDeLArret> {
    envois.iter().filter(move |x| x.nature_declaration == nature.nature())
}

/// Le nom d'un signalement : `<base>.dsn` ; un annule-et-remplace, `<base>_AR<ordre>.dsn`, a cote du signalement parti
/// qu'il remplace, qui reste tel qu'il est parti (regle 4).
fn nom_du_signalement(base: &str, annule_et_remplace: bool, ordre: NumeroDOrdre) -> R<NomDeFichier> {
    NomDeFichier::lire(&if annule_et_remplace { format!("{}_AR{}.dsn", base, ordre) } else { format!("{}.dsn", base) })
}

/// UN ARRET EN COURS : celui dont on peut encore apprendre qu'il se prolonge ou que le salarie a repris plus
/// tot. Aucune reprise n'est saisie, et :
///
/// - sa fin previsionnelle n'est pas passee : le salarie est arrete aujourd'hui ;
/// - ou elle est passee, mais la DSN mensuelle du mois ou elle tombe n'est pas encore partie : l'avis de prolongation peut
///   arriver apres la fin prescrite, et une reprise anticipee se signale encore. Une fois cette DSN partie, ou la DSN
///   suivante qui reporte un arret saisi apres elle (`reporte_par`),
///   l'arret y est declare fini a sa fin previsionnelle -- « la reprise du travail de votre salarie a la date prevue doit
///   etre signalee dans la DSN mensuelle » (ameli, `atelier/reference/sources/ameli-arret-de-travail/`) --, et il n'est
///   plus en cours.
///
/// Les routes elles-memes ne s'en servent pas pour refuser : une prolongation se saisit tant qu'aucune reprise ne l'est
/// (`arret_prolonger`). C'est ce que la page offre, pas ce que le moteur admet. Un arret dont ce qui est parti ne se lit
/// pas (`CeQuiEnEstParti::NeSeLitPas`) ne l'offre pas : la prolongation le lit, et refuserait.
fn en_cours(ctx: &Contexte, a: &ArretSaisi, parti: &CeQuiEnEstParti) -> bool {
    if a.reprise.is_some() {
        return false;
    }
    let fin = a.fin_previsionnelle;
    fin >= ctx.aujourdhui || matches!(parti, CeQuiEnEstParti::Lu { reporte_par, .. } if !reporte_par.iter().any(|m| *m >= fin.mois_civil()))
}

// ------------------------------------------------------------------ le resume

/// UN IMPREVU TEL QUE LA PAGE LE LIT : un arret (`ResumeDArret`) ou une absence (`ResumeDeSuspension`).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum Resume {
    Arret(Box<ResumeDArret>),
    Suspension(Box<ResumeDeSuspension>),
}

/// UN ARRET RESUME, le socle de ce que la page en lit (`ResumeDArret`) : ses champs tels que l'arret les ecrit, si un
/// signalement en est du, et ce qui en est parti (`CeQuiEnEstParti`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ArretResume {
    salarie: IdSalarie,
    contrat: Option<engagement::numeros::NumeroContrat>,
    contrat_debut: Jour,
    motif: MotifDArret,
    pub motif_libelle: String,
    dernier_jour_travaille: Jour,
    debut: Jour,
    fin_previsionnelle: Jour,
    subrogation: Option<SubrogationDeLArret>,
    /// Le libelle de sa subrogation (S21.G00.60.004, `arrets-base.json`), quand elle est dite.
    subrogation_libelle: Option<String>,
    periode_de_subrogation: Option<Periode>,
    date_accident: Option<Jour>,
    reprise: Option<Jour>,
    reprise_motif: Option<MotifDeReprise>,
    note: Option<String>,
    #[serde(with = "socle::paris::ecrit::saisie")]
    saisi_le: socle::paris::Moment,
    signalement_du: bool,
    #[serde(flatten)]
    ce_qui_en_est_parti: CeQuiEnEstParti,
}

/// CE QUI EST PARTI D'UN IMPREVU, lu une fois au journal des envois pour tout son resume (`obligations::ce_qui_est_parti`) :
/// les mois des DSN mensuelles qui l'ont reporte (`reporte_par_dit`), combien de fois chaque signalement est deja parti
/// (`deja_signale`), et d'un arret ses signalements (04, 05) et l'etat du sien ; ou le refus qui empeche de le lire (le
/// rattachement du salarie a un etablissement que la fiche Employeur ne porte pas...), que l'imprevu dit une fois, dans
/// ce qui en est parti (`Parti`), sans fermer la lecture des autres (« Le logiciel est doux »). Ce qui en depend ne se
/// dit pas : ni l'etat de son signalement, ni ses signalements dus (`obligations::de_l_arret`), ni les gestes qui le
/// lisent (signaler, retirer, prolonger, corriger la reprise).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum CeQuiEnEstParti {
    Lu {
        /// D'un arret, ses signalements et l'etat du sien ; une absence n'en a pas.
        #[serde(flatten)]
        signalements: Option<SignalementsDUnArret>,
        reporte_par_dit: Vec<String>,
        /// Les mois des DSN qui l'ont reporte : `reporte_par_dit` les dit a la page.
        #[serde(skip)]
        reporte_par: Vec<Mois>,
        /// Combien de fois chaque nature est deja partie, pour celles qui le sont.
        deja_signale: BTreeMap<NatureSignalement, String>,
    },
    NeSeLitPas {
        /// Le refus de la lecture, entier ; sa phrase se dit sur l'imprevu.
        #[serde(skip)]
        refus: Echec,
    },
}

/// Les signalements (04, 05) partis d'un arret, et l'etat du sien.
#[derive(Debug, Clone, Serialize)]
struct SignalementsDUnArret {
    signalements: Vec<crate::obligations::EnvoiDeLArret>,
    etat: EtatDuSignalement,
}

impl CeQuiEnEstParti {
    /// Ce qui est parti d'un imprevu (`envois`, `obligations::ce_qui_est_parti`) ; `arret` en tire, d'un arret, ses
    /// signalements et l'etat du sien.
    fn de(envois: Result<Vec<crate::obligations::EnvoiDeLArret>, Echec>, arret: impl FnOnce(Vec<crate::obligations::EnvoiDeLArret>) -> Option<SignalementsDUnArret>) -> CeQuiEnEstParti {
        let envois = match envois {
            Ok(e) => e,
            Err(refus) => return CeQuiEnEstParti::NeSeLitPas { refus },
        };
        let reporte_par = reporte_par(&envois);
        let signalements: Vec<_> = envois.into_iter().filter(|e| NatureSignalement::de(e.nature_declaration).is_some()).collect();
        let deja_signale = NatureSignalement::TOUS
            .into_iter()
            .filter_map(|n| {
                let fois = partis(&signalements, n).count();
                (fois > 0).then(|| (n, format!("Déjà signalé {} fois", fois)))
            })
            .collect();
        CeQuiEnEstParti::Lu { signalements: arret(signalements), reporte_par_dit: mois_de_la_dsn(&reporte_par), reporte_par, deja_signale }
    }

    /// Ce qui est parti d'un arret (`envois`), dont le signalement est du ou non (`signalement_du`).
    fn d_un_arret(envois: Result<Vec<crate::obligations::EnvoiDeLArret>, Echec>, signalement_du: bool) -> CeQuiEnEstParti {
        CeQuiEnEstParti::de(envois, |signalements| {
            let etat = if !signalements.is_empty() {
                EtatDuSignalement::Signale
            } else if signalement_du {
                EtatDuSignalement::ASignaler
            } else {
                EtatDuSignalement::SansSignalement
            };
            Some(SignalementsDUnArret { signalements, etat })
        })
    }

    /// Rien n'en est parti, ni signalement, ni DSN qui l'a reporte ; faux quand on ne le sait pas.
    fn rien(&self) -> bool {
        match self {
            CeQuiEnEstParti::Lu { signalements, reporte_par, .. } => reporte_par.is_empty() && signalements.as_ref().is_none_or(|s| s.signalements.is_empty()),
            CeQuiEnEstParti::NeSeLitPas { .. } => false,
        }
    }

    /// Ses signalements partis de cette nature, quand ils se lisent.
    fn partis(&self, nature: NatureSignalement) -> Option<Vec<&crate::obligations::EnvoiDeLArret>> {
        match self {
            CeQuiEnEstParti::Lu { signalements, .. } => Some(signalements.iter().flat_map(|s| partis(&s.signalements, nature)).collect()),
            CeQuiEnEstParti::NeSeLitPas { .. } => None,
        }
    }
}

/// Ou en est le signalement d'un arret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
enum EtatDuSignalement {
    #[serde(rename = "signale")]
    Signale,
    #[serde(rename = "a signaler")]
    ASignaler,
    #[serde(rename = "sans signalement")]
    SansSignalement,
}

/// UN ARRET TEL QUE LA PAGE LE LIT : le resume de toujours (`ArretResume`), plus le nom de son salarie (`qui`), `genre`,
/// `premier_jour`, `dernier_jour`, `jours_deja_indemnises`, les indemnites par jour (`ij_brute`, `ij_nette`,
/// `ij_brute_majoree`, `ij_nette_majoree`), `origine`, `cachets`, et le
/// rang qui le montre (`RangDeLEcran`) : ce qu'il est, sa periode, ce qui en est parti, ses gestes.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ResumeDArret {
    #[serde(flatten)]
    base: ArretResume,
    qui: String,
    genre: GenreDImprevu,
    premier_jour: Jour,
    dernier_jour: Jour,
    #[serde(serialize_with = "socle::date::Duree::ecrite_en_jours_opt")]
    jours_deja_indemnises: Option<Duree<EnJours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    ij_brute: Option<Par<Montant, Jours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    ij_nette: Option<Par<Montant, Jours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    ij_brute_majoree: Option<Par<Montant, Jours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    ij_nette_majoree: Option<Par<Montant, Jours>>,
    origine: Option<droit::maintien::Origine>,
    cachets: Vec<Cachet>,
    prolongations: Vec<Prolongation>,
    /// Ce que l'arret ecrit appelle encore : ses indemnites journalieres, quand il ouvre le maintien (le meme geste que
    /// dans les `gestes` de son rang).
    #[serde(skip)]
    a_dire: Option<GesteDeRoute<Designe>>,
    #[serde(skip)]
    dit: Dit,
    #[serde(flatten)]
    rang: RangDeLEcran<Designe>,
    /// Ses obligations, une fois posees (`resume_d_arret_complet`) ; aucune avant. Elles ne se montrent pas sur sa ligne :
    /// celles qui sont dues sont dans « Ce qui est dû » (`dus`), ce qui en est parti sur son rang.
    #[serde(skip)]
    obligations: Vec<crate::obligations::Obligation>,
}

impl ResumeDArret {
    /// Le salarie de l'arret (la cle de sa fiche).
    pub(crate) fn salarie(&self) -> &IdSalarie {
        &self.base.salarie
    }

    /// Le dernier jour travaille saisi, qui designe l'arret aux routes.
    pub(crate) fn dernier_jour_travaille(&self) -> Jour {
        self.base.dernier_jour_travaille
    }

    /// « Arrêt de travail (accident du travail), du 02/11/2026 au 13/11/2026 » : ce qu'est l'arret, avec le libelle de son
    /// motif, et sa periode.
    pub(crate) fn en_clair(&self) -> String {
        format!("Arrêt de travail ({}), {}", self.base.motif_libelle.to_lowercase(), self.dit.periode)
    }

    /// Ce qui est parti de l'arret (`parti_dit`), sur son rang, une fois ses obligations posees (un arret sans obligations
    /// posees n'en dit aucune).
    fn dire_ce_qui_est_parti(&mut self) -> R<()> {
        parti_dit(&mut self.rang, &self.prolongations, &self.base.ce_qui_en_est_parti, &self.obligations)
    }

    /// Ses obligations, une fois posees (`resume_d_arret_complet`).
    pub(crate) fn obligations(&self) -> &[crate::obligations::Obligation] {
        &self.obligations
    }
}

/// UNE ABSENCE TELLE QUE LA PAGE LA LIT : `genre`, `salarie` et son nom (`qui`), `contrat`, `contrat_debut`, `motif`,
/// `motif_libelle`, `remunere`, `debut`, `fin`, `premier_jour`, `dernier_jour`, `note`, `heures` et `taux` d'une activite partielle, `saisi_le`, ce qui en est
/// parti (`CeQuiEnEstParti`), `cachets`, et le rang qui la montre, comme celui d'un arret.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ResumeDeSuspension {
    genre: GenreDImprevu,
    salarie: IdSalarie,
    qui: String,
    contrat: Option<engagement::numeros::NumeroContrat>,
    contrat_debut: Jour,
    motif: MotifDeSuspension,
    motif_libelle: String,
    remunere: bool,
    debut: Jour,
    fin: Jour,
    premier_jour: Jour,
    dernier_jour: Jour,
    note: Option<String>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
    heures: Option<Heures>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
    taux: Option<Par<Montant, Heures>>,
    #[serde(with = "socle::paris::ecrit::saisie")]
    saisi_le: socle::paris::Moment,
    #[serde(flatten)]
    ce_qui_en_est_parti: CeQuiEnEstParti,
    cachets: Vec<Cachet>,
    #[serde(skip)]
    dit: Dit,
    #[serde(flatten)]
    rang: RangDeLEcran<Designe>,
}

/// UN GESTE QU'UNE ROUTE REND (`js/avance.js`, `brancherLesGestes`) : son bouton (`Bouton` : son libelle, sa route, sa charge
/// deja remplie, `C`, son rang), et ce que sa boite fait saisir, des cases entieres (`cases`). Il part avec
/// sa charge, a laquelle s'ajoute, sous leur cle, ce que disent ses cases, les rangs coches (`coches`) ou les cases de son
/// ecran (`de_l_ecran`). Sans case ni phrase, il part au clic ; une phrase sans case ouvre sa boite, une confirmation.
/// `demande` : le mot de passe du logiciel qu'il exige. Le moteur ne rend que ceux qu'il ouvre.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct GesteDeRoute<C> {
    #[serde(flatten)]
    clic: Bouton<C>,
    /// CE QUE SA BOITE FAIT SAISIR : ses cases, entieres, chacune la clé d'un champ de la charge de sa route
    /// (`declaration::case`) ; aucune : il part avec sa charge.
    cases: Vec<CaseDuGeste>,
    /// SUR DES RANGS QUI SE COCHENT : les champs de sa charge que donne ce qui est coche (`ecran::Coche::part`), chacun avec ce
    /// que donnent les rangs coches a l'ouverture. Aucun : il ne lit pas les coches.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    coches: BTreeMap<&'static str, Option<ValeurDeCase>>,
    /// LES CASES DE SON ECRAN QU'IL PREND (`ecran::EcranRendu::cases`), par leur cle : il part avec ce qu'elles disent, sans
    /// boite. Aucune : il ne lit pas l'ecran.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    de_l_ecran: Vec<&'static str>,
    phrases: Vec<String>,
    /// Ce que sa boite dit encore, chacun avec son « i » et ses textes a lire.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    avis: Vec<crate::mois::AvisVu>,
    #[serde(skip_serializing_if = "Option::is_none")]
    demande: Option<compagnie::demande::DemandeDuMotDePasse>,
    /// LA LECTURE QUI MONTRE CE QUE LE GESTE FERAIT, tant que ses cases se saisissent (sa fiche : `Ecran::Lecture`) :
    /// elle recoit la charge en cours, celle que le geste enverrait, et rend sa phrase et l'image qu'elle montre ; la
    /// boite la pose sous les cases a chaque case changee (`js/avance.js`, `montrerLApercu`). Aucune : rien a montrer.
    #[serde(skip_serializing_if = "Option::is_none")]
    apercu: Option<Route>,
    /// CE QUE LA BOITE DEMANDE D'UN DOSSIER CHOISI, quand une case du geste est un dossier (`catalogue::Forme::Dossier`)
    /// et que la fenetre sait faire choisir un dossier : la boite s'ouvre une fois le dossier choisi, et le confirme
    /// (`QuestionDuDossier`). Aucune : la boite s'ouvre comme une autre.
    #[serde(skip_serializing_if = "Option::is_none")]
    dossier: Option<QuestionDuDossier>,
    /// LE BOUTON DE SA BOITE qui le fait partir (« Ajouter », « Déplacer ») ; aucun : son libelle.
    #[serde(skip_serializing_if = "Option::is_none")]
    bouton: Option<&'static str>,
    /// LE BOUTON DE SA BOITE QUI LA REFERME SANS RIEN FAIRE (« Plus tard ») ; aucun : celui de toute boite.
    #[serde(skip_serializing_if = "Option::is_none")]
    fermer: Option<&'static str>,
    /// UN GESTE QUI SE DESSINE EN SA CASE (`GesteEnCase`), que changer fait partir ; aucune : un bouton, et sa boite.
    #[serde(skip_serializing_if = "Option::is_none")]
    en_case: Option<GesteEnCase>,
    /// LES CASES DE FICHES QUE SA BOITE FAIT REMPLIR OU CORRIGER, sans quitter l'ecran (`GesteDeRoute::corrigeant`) :
    /// chacune dessinee comme dans sa fiche, remplie de ce qu'elle ecrit, et enregistree dans sa fiche
    /// (`redire::CaseDUneFiche`), une ecriture par fiche. Aucune : sa boite fait saisir des champs de sa charge (`cases`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cases_de_fiche: Vec<crate::redire::CaseDUneFiche>,
    /// LES PIECES EN IMAGE QUE LA PAGE LIT AVANT DE FAIRE PARTIR LE GESTE, une fois sa boite confirmee
    /// (`crate::import::LectureDesImages`) ; aucune : il part tel quel.
    #[serde(skip_serializing_if = "Option::is_none")]
    lire: Option<crate::import::LectureDesImages>,
    /// UN GESTE QUI PREND DES FICHIERS DU POSTE (sa seule case : `catalogue::Forme::Fichiers`) : son bouton fait choisir
    /// les fichiers et le fait partir, sans boite, et ce qu'on lache sur son ecran part par lui ; `lacher` est ce que
    /// l'ecran dit pendant qu'on y glisse des fichiers. Aucun : un geste comme un autre.
    #[serde(skip_serializing_if = "Option::is_none")]
    lacher: Option<&'static str>,
    /// LES COURRIELS QU'UNE COMPAGNIE FICTIVE MONTRE APRES LE GESTE, s'il en a envoye : ceux du circuit de ce genre
    /// (`courriels-fictifs`, `circuits`) ; aucun : rien a montrer.
    #[serde(skip_serializing_if = "Option::is_none")]
    courriels: Option<CircuitDesCourriels>,
    /// SON BOUTON EST UNE ICONE, son libelle au survol ; aucune : son libelle.
    #[serde(skip_serializing_if = "Option::is_none")]
    icone: Option<IconeDuGeste>,
}

/// L'ICONE D'UN GESTE : ranger une fiche dans les archives (la carte s'y glisse aussi, `ecran::Archives`), ou l'en sortir.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum IconeDuGeste {
    Archiver,
    Desarchiver,
}

/// LE CIRCUIT DES COURRIELS QU'UN GESTE ENVOIE, tel qu'une compagnie fictive le montre (`courriels-fictifs`,
/// `circuits`) : la demande de signature, les documents de salaries, un courriel a des organismes, la demande de fiche.
///
/// Courriels qu'un geste envoie, et qu'une compagnie fictive montre après lui : les documents du dossier d'un salarié,
/// ou le courriel de la régularisation CASC-SVP.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CircuitDesCourriels {
    Signature,
    Documents,
    Courriel,
    /// La demande de fiche qu'une personne recoit.
    Fiche,
}

/// UN GESTE DESSINE EN SA CASE, dans son rang, que changer fait partir sans boite : une case a cocher, cochee ou non,
/// son libelle a cote (« Le demander à chaque dépôt réel, envoi ou signature ») ; ou la liste de sa seule case, son
/// libelle celui de la case (« Pour » : [Tous les salariés ▾]). Ce qu'elle dit ensuite, c'est la reponse du geste. Ou la
/// case ou l'on tape ce qu'on cherche : chaque mot tape fait partir la lecture, qui rend l'ecran trouve, sans phrase.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GesteEnCase {
    Coche(bool),
    Liste,
    Recherche,
    /// LA COULEUR QU.ON CHOISIT (celle d.une compagnie, sur sa tuile) : le choix fait partir le geste, sa seule case.
    Couleur,
}

/// LA QUESTION QUI CONFIRME UN DOSSIER CHOISI dans la fenetre du systeme : une phrase dont le trou `{}` recoit le chemin
/// choisi (« Déplacer PuppetPaie dans {} ? »), que la page ne fait que remplir. Sans fenetre qui fasse choisir (la ligne
/// de commande, le navigateur), le dossier se tape dans sa case.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(transparent)]
pub(crate) struct QuestionDuDossier(&'static str);

impl QuestionDuDossier {
    /// La question `phrase`, qui porte son trou `{}` une fois : sinon la constante ne se compile pas.
    pub(crate) const fn de(phrase: &'static str) -> QuestionDuDossier {
        let o = phrase.as_bytes();
        let mut trous = 0;
        let mut i = 0;
        while i + 1 < o.len() {
            if o[i] == b'{' && o[i + 1] == b'}' {
                trous += 1;
            }
            i += 1;
        }
        assert!(trous == 1, "la question d'un dossier choisi porte son trou {{}} une fois");
        QuestionDuDossier(phrase)
    }
}

/// Une case qu'un geste fait saisir : sa cle est celle d'un champ de la charge de sa route.
pub(crate) type CaseDuGeste = crate::fiches::CaseDeLaFiche<&'static str>;

impl<C> GesteDeRoute<C> {
    /// Le geste, sans case a saisir : il part avec sa charge.
    pub(crate) fn de(route: Route, charge: C, libelle: Affiche) -> GesteDeRoute<C> {
        GesteDeRoute { clic: Bouton::de(libelle.texte(), route, charge), cases: Vec::new(), coches: BTreeMap::new(), de_l_ecran: Vec::new(), phrases: Vec::new(), avis: Vec::new(), demande: None, apercu: None, dossier: None, bouton: None, fermer: None, en_case: None, cases_de_fiche: Vec::new(), lire: None, lacher: None, courriels: None, icone: None }
    }

    /// Le meme geste, sa boite faisant saisir aussi `cases` (`declaration::case`), chacune avec l'exemple que la fiche de sa
    /// route en donne.
    pub(crate) fn saisissant(mut self, cases: Vec<CaseDuGeste>) -> GesteDeRoute<C> {
        let exemples = crate::catalogue::exemples_de(self.clic.route);
        self.cases.extend(cases.into_iter().map(|c| c.exemplifiee(&exemples)));
        self
    }

    /// LE MEME GESTE PARMI D'AUTRES SORTES DE GESTES (un ecran rendu dont les rangs ont des gestes de plusieurs routes) :
    /// sa charge rangee dans la sorte de l'ecran (`c`), rien d'autre ne change.
    pub(crate) fn parmi<C2>(self, c: impl FnOnce(C) -> C2) -> GesteDeRoute<C2> {
        let GesteDeRoute { clic: Bouton { libelle, route, charge, rang, titre }, cases, coches, de_l_ecran, phrases, avis, demande, apercu, dossier, bouton, fermer, en_case, cases_de_fiche, lire, lacher, courriels, icone } = self;
        GesteDeRoute { clic: Bouton { libelle, route, charge: c(charge), rang, titre }, cases, coches, de_l_ecran, phrases, avis, demande, apercu, dossier, bouton, fermer, en_case, cases_de_fiche, lire, lacher, courriels, icone }
    }

    /// LE MEME GESTE SUR LES RANGS COCHES : les champs `cles` de sa charge recoivent ce qui est coche, `part` a l'ouverture.
    pub(crate) fn sur_les_coches<P: Serialize>(self, cles: &[&'static str], part: &P) -> GesteDeRoute<C> {
        let donnees: BTreeMap<String, Option<ValeurDeCase>> = ValeurDeCase::de(part).and_then(|p| p.cases()).into_iter().flatten().collect();
        GesteDeRoute { coches: cles.iter().map(|c| (*c, donnees.get(*c).cloned().flatten())).collect(), ..self }
    }

    /// Le meme geste, qui part avec ce que disent les cases `cles` de son ecran.
    pub(crate) fn prenant_de_l_ecran(self, cles: Vec<&'static str>) -> GesteDeRoute<C> {
        GesteDeRoute { de_l_ecran: cles, ..self }
    }

    /// Le meme geste, sa case de dossier choisie d'abord dans la fenetre du systeme, puis confirmee par `question`.
    pub(crate) fn confirmant_le_dossier(self, question: QuestionDuDossier) -> GesteDeRoute<C> {
        GesteDeRoute { dossier: Some(question), ..self }
    }

    /// Le meme geste, la page lisant d'abord les pieces en image `lecture`, les mots reconnus partant dans sa charge.
    pub(crate) fn lisant(self, lecture: crate::import::LectureDesImages) -> GesteDeRoute<C> {
        GesteDeRoute { lire: Some(lecture), ..self }
    }

    /// Le meme geste, qui prend des fichiers du poste choisis ou laches sur son ecran, qui dit `lacher` pendant qu'on les
    /// y glisse.
    pub(crate) fn prenant_les_fichiers(self, lacher: &'static str) -> GesteDeRoute<C> {
        GesteDeRoute { lacher: Some(lacher), ..self }
    }

    /// Le meme geste, son bouton une icone.
    pub(crate) fn en_icone(self, icone: IconeDuGeste) -> GesteDeRoute<C> {
        GesteDeRoute { icone: Some(icone), ..self }
    }

    /// Le meme geste, dessine en case a cocher, cochee si `cochee`.
    pub(crate) fn en_coche(self, cochee: bool) -> GesteDeRoute<C> {
        GesteDeRoute { en_case: Some(GesteEnCase::Coche(cochee)), ..self }
    }

    /// Le meme geste, dessine en la liste de sa seule case `case` : choisir le fait partir.
    pub(crate) fn en_liste(self, case: CaseDuGeste) -> GesteDeRoute<C> {
        GesteDeRoute { en_case: Some(GesteEnCase::Liste), ..self.saisissant(vec![case]) }
    }

    /// Le geste devient la case ou l'on tape ce qu'on cherche, sa seule case `case` : taper fait partir la lecture.
    pub(crate) fn en_recherche(self, case: CaseDuGeste) -> GesteDeRoute<C> {
        GesteDeRoute { en_case: Some(GesteEnCase::Recherche), ..self.saisissant(vec![case]) }
    }

    /// Le geste devient la couleur qu.on choisit, sa seule case `case` : choisir le fait partir.
    pub(crate) fn en_couleur(self, case: CaseDuGeste) -> GesteDeRoute<C> {
        GesteDeRoute { en_case: Some(GesteEnCase::Couleur), ..self.saisissant(vec![case]) }
    }

    /// Le meme geste, sa boite le faisant partir par le bouton `bouton`.
    pub(crate) fn parti_par(self, bouton: Affiche) -> GesteDeRoute<C> {
        GesteDeRoute { bouton: Some(bouton.texte()), ..self }
    }

    /// Le meme geste, sa boite se refermant sans rien faire par `fermer` (« Plus tard »).
    pub(crate) fn ferme_par(self, fermer: Affiche) -> GesteDeRoute<C> {
        GesteDeRoute { fermer: Some(fermer.texte()), ..self }
    }

    /// Le meme geste, sa boite montrant sous ses cases ce que la lecture `apercu` rend de la charge en cours.
    pub(crate) fn montrant(self, apercu: Route) -> GesteDeRoute<C> {
        GesteDeRoute { apercu: Some(apercu), ..self }
    }

    /// Le meme geste, le geste principal de son ecran (« Importer »).
    pub(crate) fn principal(self) -> GesteDeRoute<C> {
        GesteDeRoute { clic: self.clic.au_rang(RangDuGeste::Principal), ..self }
    }

    /// Le meme geste, en bouton secondaire.
    pub(crate) fn secondaire(self) -> GesteDeRoute<C> {
        GesteDeRoute { clic: self.clic.au_rang(RangDuGeste::Secondaire), ..self }
    }

    /// Le meme geste, sa boite disant `phrases` au-dessus de ses cases.
    pub(crate) fn disant(self, phrases: Vec<String>) -> GesteDeRoute<C> {
        GesteDeRoute { phrases, ..self }
    }

    /// Le meme geste, sa boite disant aussi `avis`, chacun avec son « i » et ses textes.
    pub(crate) fn avisant(self, avis: Vec<crate::mois::AvisVu>) -> GesteDeRoute<C> {
        GesteDeRoute { avis, ..self }
    }

    /// Le meme geste, qui montre ensuite, dans une compagnie fictive, les courriels qu'il a envoyes (`circuit`).
    pub(crate) fn montrant_les_courriels(self, circuit: CircuitDesCourriels) -> GesteDeRoute<C> {
        GesteDeRoute { courriels: Some(circuit), ..self }
    }

    /// Le meme geste, exigeant le mot de passe du logiciel que `demande` dit (aucune : il n'en exige pas).
    pub(crate) fn exigeant(self, demande: Option<compagnie::demande::DemandeDuMotDePasse>) -> GesteDeRoute<C> {
        GesteDeRoute { demande, ..self }
    }
}

impl GesteDeRoute<crate::SansCharge> {
    /// LE GESTE QUI FAIT REMPLIR OU CORRIGER LES CASES DE FICHES `cases` dans sa boite, sans quitter l'ecran : sa route,
    /// `enregistrer-fiche`, que chaque case appelle avec sa fiche (`redire::CaseDUneFiche`).
    pub(crate) fn corrigeant(libelle: Affiche, cases: Vec<crate::redire::CaseDUneFiche>) -> Self {
        GesteDeRoute { cases_de_fiche: cases, ..GesteDeRoute::de(Route::EnregistrerFiche, crate::SansCharge {}, libelle) }.parti_par(crate::ENREGISTRER)
    }
}

/// Ce qui designe un imprevu aux routes : un arret, son salarie et son dernier jour travaille ; une absence, son salarie
/// et son premier jour.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum Designe {
    Arret { salarie: IdSalarie, dernier_jour: Jour },
    Absence { salarie: IdSalarie, debut: Jour },
}

// Les libelles des gestes, en constantes : un texte fautif ne compile pas (`Affiche::new`).
const PROLONGER: Affiche = Affiche::new("Prolonger l'arrêt");
const REPRISE_PLUS_TOT: Affiche = Affiche::new("Reprise plus tôt");
const CORRIGER_LA_REPRISE: Affiche = Affiche::new("Corriger la reprise");
const INDEMNITES_DITES: Affiche = Affiche::new("Indemnités journalières");
const INDEMNITES_A_DIRE: Affiche = Affiche::new("Indemnités journalières…");
const CHANGER_LA_FIN: Affiche = Affiche::new("Changer la fin");
const CHANGER: Affiche = Affiche::new("Changer");
const RETIRER: Affiche = Affiche::new("Retirer");
const RECAPITULATIF: Affiche = Affiche::new("Récapitulatif de l'accident");

impl Designe {
    /// Le geste, sans case a saisir : il part avec sa charge.
    fn geste(&self, route: Route, libelle: Affiche) -> GesteDeRoute<Designe> {
        GesteDeRoute::de(route, self.clone(), libelle)
    }
}

/// La reprise d'un arret, a saisir : son jour et son motif, ceux que l'arret dit deja.
fn geste_de_reprise(d: &Designe, a: &ArretSaisi, n: &Bloc60, libelle: Affiche) -> GesteDeRoute<Designe> {
    let motifs = n.motifs_reprise.saisissables().into_iter().map(|m| crate::ouverture::Choix::de(m.code, m.libelle)).collect();
    d.geste(Route::ArretReprise, libelle).parti_par(crate::ENREGISTRER).saisissant(vec![
        case!(ChargeArretReprise, reprise).valant(&a.reprise),
        case!(ChargeArretReprise, motif_reprise).valant(&a.reprise_motif).offrant(motifs),
    ])
}

/// LES INDEMNITES JOURNALIERES D'UN ARRET QUI OUVRE LE MAINTIEN, a dire : les cases que le moteur attend (les majorees,
/// pour un accident du travail au-dela du vingt-huitieme jour, CSS R433-3), remplies de ce que l'arret dit, sinon du montant de principe
/// (`engagement::maintien::ij_de_principe`), que la personne garde ou corrige ; sinon, la phrase dit ou le lire.
fn geste_des_indemnites(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, d: &Designe, a: &ArretSaisi, majoree: bool) -> R<GesteDeRoute<Designe>> {
    let mut principe = None;
    let mut dit = None;
    if !a.ij_brute.is_some_and(|x| !x.est_nul()) {
        use engagement::maintien::IjDePrincipe;
        match magasin(engagement::maintien::ij_de_principe(ctx, compagnie, a))? {
            IjDePrincipe::Calculee(ij) => {
                principe = Some((ij.brute, ij.nette, ij.majorees));
                dit = Some(ij.phrase);
            }
            IjDePrincipe::AuReleve(phrase) => dit = Some(phrase),
        }
    }
    let majorees = principe.and_then(|(_, _, m)| m);
    let mut cases = vec![
        case!(ChargeArretIndemnites, ij_brute).chiffree(a.ij_brute.or(principe.map(|(b, _, _)| b))),
        case!(ChargeArretIndemnites, ij_nette).chiffree(a.ij_nette.or(principe.map(|(_, n, _)| n))),
    ];
    if majoree {
        cases.push(case!(ChargeArretIndemnites, ij_brute_majoree).chiffree(a.ij_brute_majoree.or(majorees.map(|(b, _)| b))));
        cases.push(case!(ChargeArretIndemnites, ij_nette_majoree).chiffree(a.ij_nette_majoree.or(majorees.map(|(_, n)| n))));
    }
    if let Some(compte) = compte_des_jours(ctx, compagnie, a)? {
        cases.push(case!(ChargeArretIndemnites, jours_deja_indemnises).chiffree(a.jours_deja_indemnises).disant(vec![format!("Seulement ceux {}.", compte)]));
    }
    // Des indemnites deja dites se reprennent ; pas encore dites, elles sont a dire.
    let libelle = if a.ij_brute.is_some() { INDEMNITES_DITES } else { INDEMNITES_A_DIRE };
    Ok(d.geste(Route::ArretIndemnites, libelle).parti_par(crate::ENREGISTRER).saisissant(cases).disant(dit.into_iter().collect()))
}

/// CE QU'UN ARRET OUVRE (rien de remplissable s'il n'y a pas a le remplir) : en cours, il se prolonge ou se reprend plus
/// tot ; une reprise saisie se corrige tant que son signalement n'est pas parti ; ses indemnites journalieres se disent
/// s'il ouvre le maintien (`indemnites`) ; il se retire tant que rien n'en est parti (ni signalement, ni DSN qui le
/// reporte). Une reprise a la date prevue ne se saisit pas : la DSN la porte.
fn gestes_d_un_arret(n: &Bloc60, a: &ArretSaisi, base: &ArretResume, cours: bool, reprise_corrigeable: bool, indemnites: Option<&GesteDeRoute<Designe>>) -> R<Vec<GesteDeRoute<Designe>>> {
    let d = Designe::Arret { salarie: a.salarie.clone(), dernier_jour: a.dernier_jour_travaille.clone() };
    let mut g = Vec::new();
    // Prolonger lit ce qui est parti de l'arret ; reprendre plus tot ne le lit pas.
    if cours && matches!(base.ce_qui_en_est_parti, CeQuiEnEstParti::Lu { .. }) {
        g.push(d.geste(Route::ArretProlonger, PROLONGER).saisissant(vec![case!(ChargeArretProlonger, fin)]));
    }
    if cours {
        g.push(geste_de_reprise(&d, a, n, REPRISE_PLUS_TOT));
    }
    if reprise_corrigeable {
        g.push(geste_de_reprise(&d, a, n, CORRIGER_LA_REPRISE));
    }
    g.extend(indemnites.cloned());
    // Un accident du travail ou de trajet : son recapitulatif, a recopier dans la declaration d'accident.
    if crate::obligations::motif_appelle_la_declaration(a.motif)? {
        g.push(d.geste(Route::AccidentRecapitulatif, RECAPITULATIF));
    }
    if base.ce_qui_en_est_parti.rien() {
        g.push(d.geste(Route::ArretOublier, RETIRER));
    }
    Ok(g)
}

/// Ce qu'une absence ouvre : sa fin change (et les heures et l'indemnite d'une activite partielle) ; elle se retire tant qu'aucune DSN ne l'a reportee (et pas quand ce qui en
/// est parti ne se lit pas : son retrait le lit, et refuserait).
fn gestes_d_une_absence(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, s: &SuspensionSaisie, parti: &CeQuiEnEstParti) -> Vec<GesteDeRoute<Designe>> {
    let d = Designe::Absence { salarie: s.salarie.clone(), debut: s.debut.clone() };
    let mut cases = vec![case!(ChargeSuspensionModifier, fin).valant(&s.fin)];
    let partielle = s.motif == MotifDeSuspension::ChomageSansRupture;
    if partielle {
        let coupee = absence_coupee(ctx, compagnie, &s.salarie, s.contrat_numero.as_ref(), s.debut, s.fin);
        cases.extend(HeuresDites::de(s).cases(coupee, "0", [case!(ChargeSuspensionModifier, heures), case!(ChargeSuspensionModifier, heures_avant), case!(ChargeSuspensionModifier, heures_apres)]));
        cases.push(case!(ChargeSuspensionModifier, taux).chiffree(s.taux).disant(vec!["0 : le logiciel la calcule.".to_string()]));
    }
    let mut g = vec![d.geste(Route::SuspensionModifier, if partielle { CHANGER } else { CHANGER_LA_FIN }).saisissant(cases)];
    if parti.rien() {
        g.push(d.geste(Route::SuspensionOublier, RETIRER));
    }
    g
}

/// Un jour paye pendant l'imprevu (`imprevus::cachets_dans`, tel qu'il le rend), et chacun de ses jours en phrases, que la
/// boite de l'imprevu offre a retirer (`appelle_encore`).
#[derive(Debug, Clone, Serialize)]
struct Cachet {
    #[serde(flatten)]
    lu: imprevus::CachetPaye,
    #[serde(skip)]
    jours: Vec<JourPaye>,
    /// La carte d'ou ses jours se retirent ; aucune : elle est modifiee, et s'ecrit ou s'annule d'abord (`MODIFIEE_DIT`).
    #[serde(skip)]
    carte: Option<imprevus::CarteDuRetrait>,
}

/// Un jour paye pendant l'imprevu, dit avec son mois.
#[derive(Debug, Clone)]
struct JourPaye {
    iso: Jour,
    phrase: String,
    phrase_du_mois: String,
}

/// Ce que demande une carte dont une modification attend deja, pour qu'un jour paye pendant l'imprevu s'en retire.
const MODIFIEE_DIT: &str = "Sa carte est modifiée sans être écrite : « Modifier l'engagement » ou « Annuler » d'abord sur elle.";

/// CE QUI SE DIT D'UN IMPREVU, sur son rang et dans ses gestes : ce qu'il est (`quoi`), sa periode
/// (`periode` ; un arret sans reprise dit sa fin prescrite), son contrat (`contrat_dit`), sa reprise (`reprise_dit`), ce
/// qui est paye pendant (`paye_pendant`).
#[derive(Debug, Clone)]
struct Dit {
    quoi: String,
    periode: String,
    contrat_dit: Option<String>,
    reprise_dit: Option<String>,
    paye_pendant: &'static str,
}

/// Ce que `Dit` lit d'un imprevu.
struct ADire<'a> {
    arret: bool,
    libelle: &'a str,
    reprise: Option<Jour>,
    premier: Jour,
    dernier: Jour,
    contrat: Option<&'a NumeroContrat>,
}

impl Dit {
    fn de(x: ADire) -> R<Dit> {
        Ok(Dit {
            quoi: if x.arret { format!("Arrêt de travail ({})", x.libelle) } else { x.libelle.to_string() },
            periode: if x.arret && x.reprise.is_none() {
                format!("depuis le {}, prescrit jusqu'au {}", x.premier.jj_mm_aaaa(), x.dernier.jj_mm_aaaa())
            } else {
                format!("du {} au {}", x.premier.jj_mm_aaaa(), x.dernier.jj_mm_aaaa())
            },
            contrat_dit: x.contrat.map(|c| format!("contrat {}", c)),
            reprise_dit: x.reprise.map(|r| format!("reprise le {}", r.jj_mm_aaaa())),
            paye_pendant: if x.arret { "Payé pendant l'arrêt" } else { "Payé pendant l'absence" },
        })
    }

    /// Le rang qui montre l'imprevu : ce qu'il est, sa periode et son contrat, ses gestes.
    fn rang(&self, gestes: Vec<GesteDeRoute<Designe>>) -> RangDeLEcran<Designe> {
        let quand = std::iter::once(&self.periode).chain(&self.contrat_dit).map(String::as_str).collect::<Vec<_>>().join(" · ");
        RangDeLEcran { gestes, ..RangDeLEcran::dit(self.quoi.clone(), vec![quand]) }
    }
}

/// Un cachet paye pendant l'imprevu, et chacun de ses jours, dit dans son mois (« de novembre 2026 »).
fn cachet_dit((c, carte): (imprevus::CachetPaye, Option<imprevus::CarteDuRetrait>)) -> R<Cachet> {
    let mois_dit = crate::regularisation::de_mois_en_clair(c.mois);
    let jours = c
        .dates
        .iter()
        .map(|j| {
            let phrase = format!("{} le {}", c.libelle, j.jj_mm_aaaa());
            JourPaye { iso: *j, phrase_du_mois: format!("{}, {}", phrase, mois_dit), phrase }
        })
        .collect();
    Ok(Cachet { lu: c, jours, carte })
}

/// CE QUI EST PARTI D'UN IMPREVU, ET CE QUI EN RESTE DU : sur son rang : une ligne --
/// les prolongations, les signalements, la DSN qui l'a declare (`envois` ; quand ils ne se lisent pas, ce qui dit
/// pourquoi, une fois, a leur place), les obligations faites ; « Rien n'est encore parti » sinon --, puis chaque obligation
/// due, un papier avec sa pastille.
fn parti_dit(rang: &mut RangDeLEcran<Designe>, prolongations: &[Prolongation], envois: &CeQuiEnEstParti, obligations: &[crate::obligations::Obligation]) -> R<()> {
    let minuscule = |t: String| -> String { t.chars().take(1).flat_map(char::to_lowercase).chain(t.chars().skip(1)).collect() };
    let mut parti: Vec<String> = Vec::new();
    for p in prolongations.iter().filter(|p| p.fin != p.fin_avant) {
        parti.push(format!("prolongé jusqu'au {} (avis du {})", p.fin.jj_mm_aaaa(), p.le.jj_mm_aaaa()));
    }
    match envois {
        CeQuiEnEstParti::Lu { signalements, reporte_par_dit, .. } => {
            for s in signalements.iter().flat_map(|s| &s.signalements) {
                let quoi = if s.nature_declaration == NatureDeLaDeclaration::SignalementReprise { "reprise signalée" } else if s.type_declaration == Some(TypeDeLaDeclaration::AnnuleEtRemplace) { "signalement rectifié" } else { "signalé" };
                parti.push(format!("{} le {}", quoi, s.quand.dit()));
            }
            if !reporte_par_dit.is_empty() {
                // Sans accord : la phrase dit un arret comme une absence.
                parti.push(format!("dans la DSN {}", reporte_par_dit.join(", ")));
            }
        }
        CeQuiEnEstParti::NeSeLitPas { refus } => parti.push(format!("ce qui en est parti ne se lit pas : {}", refus.phrase)),
    }
    for o in obligations {
        let libelle = minuscule(o.libelle.clone());
        match &o.fait {
            Some(f) if o.hors_dsn() => {
                parti.push(format!("{}, faite le {}", libelle, f.le().jj_mm_aaaa()));
            }
            // Une obligation due sans date butoir (son delai ne se compte pas) dit son etat, pas une butoir absente.
            _ if o.du => {
                let quand = match &o.butoir_dit {
                    Some(b) => b.clone(),
                    None => o.pastille.mots.clone(),
                };
                rang.papiers.push(crate::ecran::PapierDuRang { dit: format!("{}, {}", o.libelle, quand), ouvre: None, i: None, pastille: Some(o.pastille.clone()), etat: None, change: None, coche: None });
            }
            _ => {}
        }
    }
    if !parti.is_empty() {
        rang.dit.push(crate::redire::capitale(&parti.join(" · ")));
    } else if rang.papiers.is_empty() {
        rang.dit.push("Rien n'est encore parti".to_string());
    }
    Ok(())
}

impl Resume {
    /// Le contrat que touche l'imprevu : son salarie, et le debut de son contrat.
    fn contrat_touche(&self) -> (&IdSalarie, Jour) {
        match self {
            Resume::Arret(a) => (&a.base.salarie, a.base.contrat_debut),
            Resume::Suspension(s) => (&s.salarie, s.contrat_debut),
        }
    }

    /// Ce qui est parti de l'imprevu (`parti_dit`), une fois ses obligations posees (un arret sans obligations posees
    /// n'en dit aucune).
    fn dire_ce_qui_est_parti(&mut self) -> R<()> {
        match self {
            Resume::Arret(a) => a.dire_ce_qui_est_parti(),
            Resume::Suspension(s) => parti_dit(&mut s.rang, &[], &s.ce_qui_en_est_parti, &[]),
        }
    }

    /// SOUS LA CARTE DE `mois`, qui dit deja son contrat : sa periode, ce que les cartes du salarie paient ce mois-ci
    /// pendant lui, et un geste par jour, qui le retire de chaque ligne de sa carte (`enregistrer-saisie`, `retirer_un_jour`) ; ce qui en est parti se lit dans le dossier du salarie.
    fn sous_la_carte_de(&mut self, mois: Mois) {
        let (cachets, dit, rang) = match self {
            Resume::Arret(a) => (&mut a.cachets, &a.dit, &mut a.rang),
            Resume::Suspension(s) => (&mut s.cachets, &s.dit, &mut s.rang),
        };
        cachets.retain(|c| c.lu.mois == mois);
        rang.dit = vec![dit.periode.clone()];
        rang.papiers.clear();
        let jours: Vec<&str> = cachets.iter().flat_map(|c| &c.jours).map(|j| j.phrase.as_str()).collect();
        if !jours.is_empty() {
            rang.dit.push(format!("{} : {}", dit.paye_pendant, jours.join(" · ")));
        }
        rang.dit.extend(cachets.iter().any(|c| c.carte.is_none()).then(|| MODIFIEE_DIT.to_string()));
        let mut a_retirer: Vec<(&imprevus::CarteDuRetrait, Jour, Vec<(engagement::ligne::RangDeLigne, Jour)>)> = Vec::new();
        for (c, carte) in cachets.iter().filter_map(|c| c.carte.as_ref().map(|r| (c, r))) {
            for j in &c.jours {
                match a_retirer.iter_mut().find(|(r, le, _)| *r == carte && *le == j.iso) {
                    Some((_, _, lignes)) => lignes.push((c.lu.ligne, j.iso)),
                    None => a_retirer.push((carte, j.iso, vec![(c.lu.ligne, j.iso)])),
                }
            }
        }
        rang.actions = a_retirer
            .into_iter()
            .map(|(r, le, lignes)| {
                crate::etapes::action(Route::EnregistrerSaisie, charge_du_retrait(mois, r, lignes), None, format!("Retirer le {}", le.jj_mm_aaaa()))
            })
            .collect();
    }

    /// Son premier jour.
    fn premier_jour(&self) -> Jour {
        match self {
            Resume::Arret(a) => a.premier_jour,
            Resume::Suspension(s) => s.premier_jour,
        }
    }
}

/// UN IMPREVU TEL QUE LA PAGE LE LIT (`Resume`), avec les cachets qui tombent dedans.
pub(crate) fn resume(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, n: &Bloc60, imp: &Imprevu) -> R<Resume> {
    match imp {
        Imprevu::Arret(a) => Ok(Resume::Arret(Box::new(resume_d_arret(ctx, compagnie, n, a, crate::obligations::ce_qui_est_parti(ctx, imp)?)?))),
        Imprevu::Suspension(s) => {
            let cachets = cachets_de(ctx, imp)?;
            Ok(Resume::Suspension(Box::new(resume_de_suspension(ctx, compagnie, s, cachets, magasin(imprevus::premier_jour(imp))?, magasin(imprevus::dernier_jour(imp))?)?)))
        }
    }
}

/// Les jours payes pendant l'imprevu (`imprevus::cachets_dans`), dits.
fn cachets_de(ctx: &Contexte, imp: &Imprevu) -> R<Vec<Cachet>> {
    magasin(imprevus::cachets_dans(ctx, imp))?.into_iter().map(cachet_dit).collect()
}

/// Un arret tel que la page le lit (`ResumeDArret`), sachant ce qui en est parti (`envois`,
/// `obligations::ce_qui_est_parti`).
fn resume_d_arret(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, n: &Bloc60, a: &ArretSaisi, envois: Result<Vec<crate::obligations::EnvoiDeLArret>, Echec>) -> R<ResumeDArret> {
    let imp = Imprevu::Arret(a.clone());
    let cachets = cachets_de(ctx, &imp)?;
    let premier = magasin(imprevus::premier_jour(&imp))?;
    let dernier = magasin(imprevus::dernier_jour(&imp))?;
    let base = resume_arret(n, a, envois)?;
    let motif = magasin(droit::arrets::motif_d_arret(a.motif))?;
    let origine = motif.and_then(|m| m.origine);
    let ouvert = ouvre_le_maintien(ctx, compagnie, a)?;
    // L'indemnite d'un accident du travail se majore a partir de son rang (R433-3, `permanents-base.json`, lu aussi par
    // `engagement::maintien`) : l'arret le demande quand son dernier jour l'atteint.
    let majoree_des = droit::permanents::regles()?.indemnites_journalieres.majoration_d_un_accident.rang.duree();
    let majoree = ouvert && origine.is_some_and(|o| o.professionnelle() || o == droit::maintien::Origine::Trajet) && socle::date::Duree::du_au(&premier, &dernier) >= majoree_des;
    let designe = Designe::Arret { salarie: a.salarie.clone(), dernier_jour: a.dernier_jour_travaille };
    let a_dire = if ouvert { Some(geste_des_indemnites(ctx, compagnie, &designe, a, majoree)?) } else { None };
    let cours = en_cours(ctx, a, &base.ce_qui_en_est_parti);
    // Une reprise saisie se corrige tant que son signalement n'est pas parti ; on ne la propose pas sans le savoir.
    let reprise_corrigeable = a.reprise.is_some() && base.ce_qui_en_est_parti.partis(NatureSignalement::Reprise).is_some_and(|p| p.is_empty());
    let gestes = gestes_d_un_arret(n, a, &base, cours, reprise_corrigeable, a_dire.as_ref())?;
    let dit = Dit::de(ADire {
        arret: true,
        libelle: &base.motif_libelle,
        reprise: a.reprise,
        premier,
        dernier,
        contrat: a.contrat_numero.as_ref(),
    })?;
    Ok(ResumeDArret {
        qui: ctx.nomme(&a.salarie),
        base,
        genre: GenreDImprevu::Arret,
        premier_jour: premier,
        dernier_jour: dernier,
        jours_deja_indemnises: a.jours_deja_indemnises.clone(),
        ij_brute: a.ij_brute.clone(),
        ij_nette: a.ij_nette.clone(),
        ij_brute_majoree: a.ij_brute_majoree.clone(),
        ij_nette_majoree: a.ij_nette_majoree.clone(),
        origine,
        cachets,
        prolongations: a.prolongations.clone(),
        a_dire,
        rang: dit.rang(gestes),
        dit,
        obligations: Vec::new(),
    })
}

/// Une absence telle que la page la lit (`ResumeDeSuspension`). Son motif est connu de la norme : un motif inconnu ne
/// s'enregistre pas (`verifier_suspension`), il se refuse s'il est dans le magasin.
fn resume_de_suspension(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, s: &SuspensionSaisie, cachets: Vec<Cachet>, premier: Jour, dernier: Jour) -> R<ResumeDeSuspension> {
    let parti = CeQuiEnEstParti::de(crate::obligations::ce_qui_est_parti(ctx, &Imprevu::Suspension(s.clone()))?, |_| None);
    let motif = magasin(imprevus::motif_de_suspension(s.motif))?.ok_or_else(|| {
        erreur(Classe::Illisible, socle::mots!("La suspension de {} du {} a un motif que la norme ne connaît pas ({}) : la corriger.", s.salarie, s.debut.iso(), s.motif))
    })?;
    let libelle = match s.heures {
        Some(h) => format!("{} ({})", motif.libelle.as_str(), socle::texte::heures(h)),
        None => motif.libelle.as_str().to_string(),
    };
    let dit = Dit::de(ADire {
        arret: false,
        libelle: &libelle,
        reprise: None,
        premier,
        dernier,
        contrat: s.contrat_numero.as_ref(),
    })?;
    Ok(ResumeDeSuspension {
        genre: GenreDImprevu::Suspension,
        qui: ctx.nomme(&s.salarie),
        salarie: s.salarie.clone(),
        contrat: s.contrat_numero.clone(),
        contrat_debut: s.contrat_debut,
        motif: s.motif,
        motif_libelle: motif.libelle.as_str().to_string(),
        remunere: motif.remunere,
        debut: s.debut,
        fin: s.fin,
        premier_jour: premier,
        dernier_jour: dernier,
        note: s.note.clone(),
        heures: s.heures,
        taux: s.taux,
        saisi_le: s.saisi_le,
        rang: dit.rang(gestes_d_une_absence(ctx, compagnie, s, &parti)),
        ce_qui_en_est_parti: parti,
        cachets,
        dit,
    })
}

/// Un motif d'absence qui se declare, tel que la page le propose.
#[derive(Debug, Serialize)]
struct MotifSuspension {
    code: MotifDeSuspension,
    libelle: String,
    libelle_dit: String,
    remunere: bool,
}

/// Les motifs d'une suspension qui se DECLARENT (`permanents-base.json`, section `suspensions`, sans le 200).
fn motifs_de_suspension() -> R<Vec<MotifSuspension>> {
    let regles = magasin(droit::permanents::regles())?;
    Ok(regles
        .suspensions
        .motifs
        .iter()
        .filter(|m| m.ne_se_declare_pas.is_none())
        .map(|m| {
            let libelle_dit = format!("{}{}", m.libelle.as_str(), if m.remunere { " (payé)" } else { "" });
            MotifSuspension { code: m.code, libelle: m.libelle.as_str().to_string(), libelle_dit, remunere: m.remunere }
        })
        .collect())
}

// ------------------------------------------------------------------ imprevus

/// La route `imprevus` : les imprevus (d'un salarie, qui croisent un mois), resumes -- un arret avec ses `obligations` --,
/// et la porte de ce qu'on peut en saisir.
fn imprevus(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeImprevus) -> R<ReponseImprevus> {
    let n = nomenclatures()?;
    let mut out = resumes(ctx, compagnie, &n, &c)?;
    // LES IMPREVUS D'UN SALARIE, son dossier : le plus recent d'abord, sous leur titre.
    let (titre, gestes) = match &c.salarie {
        Some(s) => {
            out.sort_by(|x, y| y.premier_jour().cmp(&x.premier_jour()));
            ((!out.is_empty()).then_some(SES_IMPREVUS), saisir_un_imprevu(Some(cle_du_nom(ctx, s)?), None))
        }
        None => (None, Vec::new()),
    };
    let cartes = match c.mois {
        Some(mois) => cartes_des_imprevus(ctx, mois, &out)?,
        None => Vec::new(),
    };
    Ok(ReponseImprevus {
        cartes,
        imprevus: out,
        gestes,
        titre,
    })
}

/// LA CARTE DE L'ECRAN DE `mois` SOUS LAQUELLE SE MONTRE CHAQUE IMPREVU de `imprevus` : celle de son salarie dont le
/// contrat commence le jour du sien (`Imprevu::contrat_debut`, le contrat qu'il touche) ; aucune quand l'ecran n'a pas
/// cette carte.
fn cartes_des_imprevus(ctx: &Contexte, mois: Mois, imprevus: &[Resume]) -> R<Vec<Option<engagement::stock::AdresseDeLaCarte>>> {
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let objets = stock.du_mois(mois)?;
    let adresses = stock.adresses_du_mois(mois)?;
    Ok(imprevus
        .iter()
        .map(|r| {
            let (salarie, debut) = r.contrat_touche();
            objets.iter().zip(&adresses).find(|(o, _)| o.carte().salarie.as_ref() == Some(salarie) && o.carte().debut_lu() == Some(debut)).map(|(_, a)| a.clone())
        })
        .collect())
}

/// LES IMPREVUS RESUMES de la charge `c` (d'un salarie, qui croisent un mois ; tous) : un arret avec ses obligations,
/// une absence avec ce qui en est parti ; ceux d'un mois ne disent que les jours payes de ce mois.
fn resumes(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, n: &Bloc60, c: &ChargeImprevus) -> R<Vec<Resume>> {
    let cle = c.salarie.as_ref().map(|s| cle_du_nom(ctx, s)).transpose()?;
    let bornes = c.mois.map(Periode::du_mois);
    let suivi = crate::obligations::Suivi::lire(ctx)?;
    let mut out = Vec::new();
    for lu in magasin(imprevus::tous(&ctx.racine))? {
        if cle.as_ref().is_some_and(|c| lu.salarie() != c) {
            continue;
        }
        if let Some(mois) = &bornes {
            if !magasin(imprevus::croise(&lu, mois))? {
                continue;
            }
        }
        // CE QU'UN ARRET FAIT NAITRE, SUR L'ARRET LUI-MEME : la page des imprevus (la carte d'un salarie, la
        // colonne du mois, son dossier) lit une seule liste, et chaque arret y porte ses obligations (`arret_complet`).
        let mut r = match &lu {
            Imprevu::Arret(a) => Resume::Arret(Box::new(arret_complet(ctx, compagnie, n, a, &suivi)?)),
            Imprevu::Suspension(_) => {
                let mut r = resume(ctx, compagnie, n, &lu)?;
                r.dire_ce_qui_est_parti()?;
                r
            }
        };
        // Les imprevus d'un mois disent les jours payes de ce mois (la carte les retire un par un).
        if let Some(mois) = c.mois {
            r.sous_la_carte_de(mois);
        }
        out.push(r);
    }
    Ok(out)
}

// ------------------------------------------------------------------ le maintien

/// `arret-indemnites`. Les indemnites journalieres d'un arret, par jour, telles que les ecrit le releve de la caisse ou
/// son bordereau de paiement (BPIJ : le prix unitaire de l'« I.J. normale » ou « majoree », puis les retenues CSG et RDS,
/// `atelier/reference/sources/subrogation-indemnites-journalieres/bpij-edi/`) : brutes, et nettes de CSG et CRDS. Le
/// maintien de salaire s'en deduit (`engagement::maintien`) ; avant le releve, le resume en propose le montant de principe
/// (`geste_des_indemnites`), qui remplit les cases du geste. Un champ absent ne change pas. Le geste ne s'offre que pour
/// un arret qui ouvre le maintien ; ailleurs, elles ne se deduisent de rien.
fn arret_indemnites(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeArretIndemnites) -> R<ReponseArret> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let dernier = c.dernier_jour;
    let (i, mut liste, mut a) = l_arret(ctx, &cle, &dernier)?;
    // Les jours a retirer se verifient avant que rien ne s'ecrive.
    let jours = jours_a_retirer(ctx, &liste[i], c.retirer.as_deref())?;
    let avant = a.clone();
    // L'arret garde chaque montant au centime.
    let montant = |t: Option<Par<Montant, Jours>>| -> R<Option<Par<Montant, Jours>>> {
        let Some(x) = t else { return Ok(None) };
        if x <= Par::zero() {
            return Err(refus(socle::mots!("Une indemnité journalière est un montant par jour, positif : rien n'est changé.")));
        }
        Ok(Some(x.au_centime()))
    };
    if let Some(x) = montant(c.ij_brute)? {
        a.ij_brute = Some(x);
    }
    if let Some(x) = montant(c.ij_nette)? {
        a.ij_nette = Some(x);
    }
    if let Some(x) = montant(c.ij_brute_majoree)? {
        a.ij_brute_majoree = Some(x);
    }
    if let Some(x) = montant(c.ij_nette_majoree)? {
        a.ij_nette_majoree = Some(x);
    }
    if let Some(j) = c.jours_deja_indemnises {
        a.jours_deja_indemnises = Some(j);
    }
    // Enregistrer sans rien changer n'ecrit rien, et ne se refuse pas. Ce qui refuse se dit avant que rien ne s'ecrive :
    // l'arret se verifie, puis les jours se retirent, puis l'arret s'ecrit.
    let change = a != avant;
    let nouveau = Imprevu::Arret(a.clone());
    if change {
        imprevus::verifier(&nouveau).map_err(|e| e.reclasser(Classe::Refuse))?;
    }
    let retires = retirer_les_jours(ctx, compagnie, jours)?;
    let mut dit = Vec::new();
    if change {
        liste[i] = nouveau;
        ecrire(ctx, &dernier, liste)?;
        dit.push("Indemnités journalières notées.".to_string());
    }
    dit.extend(retires);
    let phrase = if dit.is_empty() { Phrase::fixe(crate::enveloppe::RIEN_N_A_CHANGE) } else { socle::phrase!("{}", dit.join(" ")) };
    reponse_arret(ctx, compagnie, &a, phrase)
}

/// Le contrat qu'un imprevu suspend, lu dans la saisie qui le porte ; `None` s'il n'y est plus.
fn contrat_de(ctx: &Contexte, imp: &impl Suspend) -> R<Option<ContratAuJour>> {
    let contrats = contrats_au(ctx, imp.salarie(), imp.contrat_debut())?;

    Ok(contrats.into_iter().find(|c| c.periode.debut() == imp.contrat_debut()))
}

/// La nature du contrat qu'un arret suspend ; `None` s'il n'y est plus.
fn nature_du_contrat(ctx: &Contexte, a: &ArretSaisi) -> R<Option<std::sync::Arc<droit::natures::Nature>>> {
    let Some(c) = contrat_de(ctx, a)? else { return Ok(None) };
    // Une nature se dit, elle ne se devine pas (regle 6) : celle d'un contrat repris se dit apres l'import (`import::nature`).
    let Some(n) = c.nature else {
        return Err(refus(socle::mots!("{} : la nature de son contrat du {} n'est pas encore dite.", c.nom, c.periode.debut().iso())));
    };
    Ok(Some(n.proprietes().map_err(|e| e.reclasser(Classe::Refuse))?))
}

/// L'arret ouvre-t-il le maintien de salaire, par la loi ou la convention (`engagement::maintien::droits`) ? Un arret dont
/// le contrat n'est plus dans la saisie n'en ouvre pas.
fn ouvre_le_maintien(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, a: &ArretSaisi) -> R<bool> {
    let ouvre = |nat: std::sync::Arc<droit::natures::Nature>| -> R<bool> { Ok(magasin(engagement::maintien::droits(ctx, compagnie, a, &nat))?.is_some_and(|d| d.du())) };
    Ok(nature_du_contrat(ctx, a)?.map(ouvre).transpose()?.is_some_and(|oui| oui))
}

/// La periode dont le maintien de cet arret compte les jours deja indemnises : celle de la convention, sinon de la loi ;
/// aucune, quand rien ne s'en retire.
fn compte_des_jours(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, a: &ArretSaisi) -> R<Option<droit::maintien::JoursDejaIndemnises>> {
    use engagement::maintien::Texte;
    let Some(nat) = nature_du_contrat(ctx, a)? else { return Ok(None) };
    let Some(droits) = magasin(engagement::maintien::droits(ctx, compagnie, a, &nat))? else { return Ok(None) };
    Ok([Texte::Convention, Texte::Loi].into_iter().find_map(|t| droits.regime(t)).and_then(|r| r.deja_indemnises))
}

/// LA SUBROGATION D'UN ARRET, telle que le moteur la tire de la convention et du choix de la compagnie
/// (`engagement::maintien::subrogation`) : ses dates, ou rien (pas de subrogation).
fn subrogation_tiree(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, a: &ArretSaisi) -> R<Option<socle::date::Periode>> {
    match nature_du_contrat(ctx, a)? {
        Some(nat) => magasin(engagement::maintien::subrogation(ctx, compagnie, a, &nat)),
        None => Ok(None),
    }
}

/// La subrogation tiree du droit (`subrogation_tiree`), posee sur l'arret : `01` et ses dates, ou `02`.
pub(crate) fn poser_la_subrogation(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, a: &mut ArretSaisi) -> R<()> {
    match subrogation_tiree(ctx, compagnie, a)? {
        Some(p) => {
            a.subrogation = Some(SubrogationDeLArret::Oui);
            a.periode_de_subrogation = Some(p);
        }
        None => {
            a.subrogation = Some(SubrogationDeLArret::Non);
            a.periode_de_subrogation = None;
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ la prolongation

/// `arret-prolonger` : L'AVIS DE PROLONGATION D'UN ARRET EN COURS.
///
/// CE QUI PART, ET CE QUI NE PART PAS. « En cas de prolongation d'arret, il ne faut pas envoyer de nouveau signalement de
/// nature " arret de travail ". Il suffit de declarer la nouvelle date de fin de l'arret en DSN mensuelle, au niveau de la
/// rubrique " Date de fin previsionnelle - S21.G00.60.003 " » (fiche net-entreprises 1983, `atelier/reference/sources/
/// net-entreprises-base-connaissances/net-entreprises-fiche1983-prolongation-arret-dates-de-subrogation-20250322.txt`, l.
/// 13) ; ameli dit de meme a l'employeur en DSN : « modifier la date de fin previsionnelle de l'arret de travail dans votre
/// logiciel de paie » (`atelier/reference/sources/ameli-arret-de-travail/`). La route ne change donc que
/// `fin_previsionnelle` : le bloc S21.G00.60 de chaque DSN mensuelle que l'arret traverse la porte (`dsn::bloc_60`,
/// `imprevus::du_mois`, qui suit la nouvelle fin), la paie d'un permanent retire les jours ajoutes et le maintien s'ouvre
/// aux mois ajoutes (`imprevus::lignes_du_mois`, `maintien`), les cachets payes dans la prolongation s'avertissent
/// (`imprevus::cachets_dans`) -- par le mecanisme de toujours, sans second. Un signalement d'arret pas encore parti partira
/// avec la nouvelle fin.
///
/// LA SUBROGATION. Elle n'est portee que par le signalement d'arret (60.004 a 60.008 : C en 01, mais le moteur ne l'ecrit
/// qu'en 04 -- `dsn::bloc_60`, tableau des usages) ; sa fin « maximale prevue dans le cadre de la convention collective ou
/// de l'accord de branche » se declare d'emblee (fiche 1983, l. 25). Si elle est « insuffisante ou erronee », un nouveau
/// signalement d'arret de type annule et remplace la porte (l. 37), « le plus rapidement possible des connaissance de la
/// prolongation » (l. 66) ; si elle « court toujours », rien (l. 110). Le moteur tire ce maximum du droit
/// (`engagement::maintien::subrogation`) : il ne bouge qu'avec une subrogation qui dure tant que la caisse indemnise (1285,
/// X.4.7), et suit alors la nouvelle fin. Une fin de subrogation changee apres le
/// depot du signalement d'arret fait naitre le signalement rectificatif (`obligations::de_l_arret`,
/// `signalement_arret_rectificatif`), d'ou la trace de chaque avis dans `prolongations`.
///
/// CE QUI REFUSE, sans rien ecrire : un arret deja repris (« se prolonge sans interruption », ameli : un arret apres la
/// reprise est un nouvel arret) ; une fin qui n'est pas apres la fin prescrite (une fin plus tot est une reprise
/// anticipee, qui se signale : `arret-reprise`) ; ce que la norme refuse au signalement d'arret (`verifier`) ; un
/// chevauchement.
fn arret_prolonger(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeArretProlonger) -> R<ReponseArret> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let dernier = c.dernier_jour;
    let (i, mut liste, avant) = l_arret(ctx, &cle, &dernier)?;
    if let Some(reprise) = &avant.reprise {
        return Err(refus(socle::mots!(
            "L'arrêt de {} a pris fin : le salarié a repris le {}. Une prolongation continue un arrêt en cours, sans \
interruption ; un arrêt qui commence après la reprise est un nouvel arrêt, qui se saisit et se signale comme tel. Rien \
n'est changé.",
            cle,
            reprise.jj_mm_aaaa()
        )));
    }
    let f = c.fin;
    let fin_avant = avant.fin_previsionnelle;
    if f < fin_avant {
        return Err(refus(socle::mots!(
            "Le {} est avant la fin prescrite de l'arrêt (le {}) : ce n'est pas une prolongation. Si le salarié a repris \
plus tôt, c'est une reprise anticipée, qui se saisit comme telle et se signale (nature 05). Rien n'est changé.",
            f.jj_mm_aaaa(),
            fin_avant.jj_mm_aaaa()
        )));
    }
    if f == fin_avant {
        return Err(refus(socle::mots!("L'arrêt est déjà prescrit jusqu'au {} : rien n'est changé.", f.jj_mm_aaaa())));
    }
    let mut a = avant.clone();
    a.fin_previsionnelle = f;
    // La subrogation se tire de nouveau du droit, comme a l'enregistrement (`poser_la_subrogation`) : une subrogation
    // qui dure tant que la caisse indemnise (1285, X.4.7) suit la fin de l'arret, et un arret sans jour d'absence (prescrit
    // le jour meme d'un jour travaille, sans subrogation faute de jour a indemniser) la prend des que ses jours s'ajoutent.
    poser_la_subrogation(ctx, compagnie, &mut a)?;
    verifier(&a)?;
    sans_chevauchement(ctx, &Imprevu::Arret(a.clone()), Some(&Imprevu::Arret(avant.clone())))?;
    // Ce qui est parti de l'arret, que les avertissements disent : lu avant d'ecrire (ce qui ne se lit pas refuse).
    let envois = ses_envois(ctx, &Imprevu::Arret(avant.clone()))?;

    // La trace de l'avis : le jour ou la compagnie l'a su (le jour du moteur), l'heure de la saisie, et ce qui a change.
    a.prolongations.push(Prolongation {
        le: ctx.aujourdhui,
        saisi_le: maintenant(),
        qui: INTERFACE.to_string(),
        fin_avant: avant.fin_previsionnelle,
        fin: a.fin_previsionnelle,
        periode_de_subrogation_avant: avant.periode_de_subrogation,
        periode_de_subrogation: a.periode_de_subrogation,
    });
    liste[i] = Imprevu::Arret(a.clone());
    ecrire(ctx, &dernier, liste)?;

    let mut avertissements: Vec<Phrase> = Vec::new();
    avertissements.push(socle::phrase!(
        "Prolongé jusqu'au {}. Rien ne part : pas de nouveau signalement d'arrêt ; la DSN mensuelle de chaque mois que \
l'arrêt traverse porte la nouvelle fin.",
        f.jj_mm_aaaa()
    ));
    // Les jours ajoutes qui tombent dans un mois dont la DSN reelle est deja partie : elle portait l'ancienne fin.
    let declares = reporte_par(&envois);
    // Apres la fin d'avant : la prolongation la recule (refus plus haut sinon).
    let ajoutes = Periode::du_au(fin_avant.lendemain().map_err(|e| e.reclasser(Classe::Illisible))?, f)?;
    for m in ajoutes.mois() {
        if declares.contains(&m) {
            avertissements.push(socle::phrase!(
                "La DSN {} est déjà partie avec l'ancienne fin (le {}) : la paie de ce mois, où les jours ajoutés \
tombent, est à corriger.",
                socle::texte::de(&m.libelle(Graphie::Accentuee)),
                fin_avant.jj_mm_aaaa()
            ));
        }
    }
    if (a.subrogation, a.periode_de_subrogation) != (avant.subrogation, avant.periode_de_subrogation) && partis(&envois, NatureSignalement::Arret).next().is_some() {
        avertissements.push(Phrase::fixe(
            "Le signalement d'arrêt est déjà parti avec l'ancienne subrogation : un signalement d'arrêt annule et \
remplace porte la nouvelle, le plus vite possible. Il paraît dans ce qui est dû.",
        ));
    }
    reponse_arret(ctx, compagnie, &a, Phrase::jointes(avertissements, "  ·  "))
}

// ------------------------------------------------------------------ les suspensions

/// Ce qu'une suspension doit tenir avant de s'ecrire : son motif se declare (`imprevus::verifier_motif_de_suspension` :
/// connu, pas le 200), elle finit apres avoir commence, et ne deborde pas de son contrat.
fn verifier_suspension(s: &SuspensionSaisie, contrat_fin: Option<Jour>) -> R<()> {
    imprevus::verifier_motif_de_suspension(s.motif, s.salarie.as_str()).map_err(|e| e.reclasser(Classe::Refuse))?;
    let (debut, fin) = (s.debut, s.fin);
    if fin < debut {
        return Err(refus(socle::mots!(
            "Suspension du {} au {} : elle finit avant de commencer (S21.G00.65.002 et .003).",
            debut.jj_mm_aaaa(),
            fin.jj_mm_aaaa()
        )));
    }
    if let Some(contrat_fin) = contrat_fin.filter(|f| fin > *f) {
        return Err(refus(socle::mots!(
            "Suspension jusqu'au {}, mais le contrat {} finit le {} : une suspension ne survit pas à son contrat.",
            fin.jj_mm_aaaa(),
            numero_dit(s.contrat_numero.as_ref(), "", "", SANS_NUMERO),
            contrat_fin.jj_mm_aaaa()
        )));
    }
    if (s.heures.is_some() || s.taux.is_some()) && s.motif != MotifDeSuspension::ChomageSansRupture {
        return Err(refus("Les heures chômées et l'indemnité de l'heure ne se disent que d'une activité partielle.".to_string()));
    }
    if s.heures.is_some() && Mois::du_jour(&debut) != Mois::du_jour(&fin) {
        return Err(refus(socle::mots!(
            "Activité partielle du {} au {} : ses heures chômées se paient mois par mois. Enregistrer une absence par mois, chacune avec ses heures.",
            debut.jj_mm_aaaa(),
            fin.jj_mm_aaaa()
        )));
    }
    Ok(())
}

/// LES HEURES CHOMEES D'UNE ACTIVITE PARTIELLE, TELLES QUE LA BOITE LES DIT : `heures`, celles de l'absence ; ou, quand le
/// contrat change pendant elle (`imprevus::AbsenceCoupee`), `avant` ce jour et `apres`.
struct HeuresDites {
    heures: Option<Heures>,
    avant: Option<Heures>,
    apres: Option<Heures>,
}

impl HeuresDites {
    /// Celles d'une absence enregistree.
    fn de(s: &SuspensionSaisie) -> HeuresDites {
        let apres = match (s.heures, s.heures_avant) {
            (Some(h), Some(a)) => Some(h - a),
            _ => None,
        };
        HeuresDites { heures: s.heures, avant: s.heures_avant, apres }
    }

    /// CE QUI S'ENREGISTRE : toutes les heures chomees, et celles d'avant le changement du contrat (`coupee`). Une case vide
    /// a cote d'une case remplie : toutes les heures de son cote. `None` : toutes celles de l'absence.
    fn a_enregistrer(&self, coupee: Option<imprevus::AbsenceCoupee>) -> R<(Option<Heures>, Option<Heures>)> {
        let (Some(x), true) = (coupee, self.avant.is_some() || self.apres.is_some()) else {
            // Le contrat ne change pas, ou plus, pendant l'absence : ses heures n'ont qu'une case.
            let dites = self.heures.or_else(|| match (self.avant, self.apres) {
                (None, None) => None,
                (a, b) => Some(a.into_iter().chain(b).sum()),
            });
            return Ok((dites.filter(|h| !h.est_nul()), None));
        };
        let avant = match self.avant {
            Some(h) => h,
            None => x.avant,
        };
        let apres = match self.apres {
            Some(h) => h,
            None => x.apres,
        };
        if (avant + apres).est_nul() {
            return Err(refus("Aucune heure n'est chômée : retirez cette absence, ou dites ses heures.".to_string()));
        }
        Ok((Some(avant + apres), Some(avant)))
    }

    /// LEURS CASES : une, `une` ; deux quand le contrat change pendant l'absence, remplies d'avance a proportion de l'horaire
    /// des heures deja dites pour l'absence entiere. `toutes` : ce qu'on y met pour dire que tout est chome. Un contrat qui ne se
    /// lit pas le dit sous la case.
    fn cases<K>(&self, coupee: R<Option<imprevus::AbsenceCoupee>>, toutes: &str, [une, d_avant, d_apres]: [CaseDeLaFiche<K>; 3]) -> Vec<CaseDeLaFiche<K>> {
        let ferme = format!("{} : l'établissement ferme, toutes les heures de la période sont chômées. Si l'horaire baisse seulement, les heures non travaillées ; une absence par mois.", toutes);
        let coupee = match coupee {
            Ok(Some(x)) => x,
            autre => {
                let dit = std::iter::once(ferme).chain(autre.err().map(|e| e.phrase)).collect();
                let heures = self.heures.or_else(|| self.avant.into_iter().chain(self.apres).reduce(|a, b| a + b));
                return vec![une.chiffree(heures).disant(dit)];
            }
        };
        let (avant, apres) = match (self.avant, self.apres, self.heures) {
            (None, None, Some(h)) => {
                let (a, b) = coupee.partagees(h);
                (Some(a), Some(b))
            }
            (a, b, _) => (a, b),
        };
        let le = coupee.change_le.jj_mm_aaaa();
        vec![
            d_avant.chiffree(avant).qui_se_vide().disant(vec![format!("Le contrat change le {} : les heures non travaillées avant ce jour. Son horaire en compte {}. Vide : toutes.", le, socle::texte::heures(coupee.avant))]),
            d_apres.chiffree(apres).qui_se_vide().disant(vec![format!("Les heures non travaillées à partir du {}. Son horaire en compte {}. Vide : toutes.", le, socle::texte::heures(coupee.apres))]),
        ]
    }
}

/// LE CONTRAT DE `cle` CHANGE-T-IL PENDANT L'ABSENCE du `debut` au `fin` (`imprevus::AbsenceCoupee`) ? `numero` : le contrat,
/// quand plusieurs couvrent son premier jour. Les heures chomees se disent mois par mois : une absence de plusieurs mois n'en a pas.
fn absence_coupee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, cle: &IdSalarie, numero: Option<&NumeroContrat>, debut: Jour, fin: Jour) -> R<Option<imprevus::AbsenceCoupee>> {
    let mois = debut.mois_civil();
    if fin < debut || mois != fin.mois_civil() {
        return Ok(None);
    }
    for o in engagements_de(ctx, cle)? {
        let e = o.carte();
        let sien = numero.is_none_or(|n| e.numero.as_ref() == Some(n)) && e.contrat()?.is_some_and(|c| c.contient(&debut));
        if let Some(vue) = if sien { o.vue(mois, &ctx.lu.catalogues)? } else { None } {
            return magasin(imprevus::AbsenceCoupee::de(ctx, compagnie, &vue, mois, &Periode::du_au(debut, fin)?));
        }
    }
    Ok(None)
}

/// `suspension-enregistrer`.
fn suspension_enregistrer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeSuspensionEnregistrer) -> R<ReponseSuspension> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let debut = c.debut;
    let contrat = contrat_suspendu(ctx, &cle, &debut, c.contrat.as_ref())?;
    let coupee = if c.motif == MotifDeSuspension::ChomageSansRupture { absence_coupee(ctx, compagnie, &cle, contrat.numero.as_ref(), debut, c.fin)? } else { None };
    let (heures, heures_avant) = HeuresDites { heures: c.heures, avant: c.heures_avant, apres: c.heures_apres }.a_enregistrer(coupee)?;
    let s = SuspensionSaisie {
        salarie: cle.clone(),
        contrat_debut: contrat.periode.debut(),
        contrat_numero: contrat.numero.clone(),
        motif: c.motif,
        debut,
        fin: c.fin,
        saisi_le: maintenant(),
        qui: INTERFACE.to_string(),
        note: c.note.clone(),
        heures,
        heures_avant,
        taux: c.taux.filter(|t| !t.est_nul()),
    };
    verifier_suspension(&s, contrat.periode.fin())?;
    if let Some((_, _, deja)) = trouver_suspension(ctx, &cle, &debut)? {
        // La meme, enregistree de nouveau : rien ne change.
        if (SuspensionSaisie { saisi_le: deja.saisi_le, qui: deja.qui.clone(), ..s }) == deja {
            return reponse_suspension(ctx, compagnie, &deja, Phrase::fixe("Absence enregistrée."));
        }
        return Err(refus(socle::mots!(
            "Une absence de {} qui commence le {} est déjà enregistrée : ouvrez-la dans les imprévus du mois pour la changer.",
            cle,
            debut.jj_mm_aaaa()
        )));
    }
    sans_chevauchement(ctx, &Imprevu::Suspension(s.clone()), None)?;
    let mut liste = le_fichier(ctx, &debut)?;
    liste.push(Imprevu::Suspension(s.clone()));
    ecrire(ctx, &debut, liste)?;
    reponse_suspension(ctx, compagnie, &s, Phrase::fixe("Absence enregistrée."))
}

/// `suspension-modifier`. Le debut designe la suspension et ne change pas : une suspension qui commence un autre jour
/// s'oublie et se saisit de nouveau.
fn suspension_modifier(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeSuspensionModifier) -> R<ReponseSuspension> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let debut = c.debut;
    let (i, mut liste, avant) = la_suspension(ctx, &cle, &debut)?;
    // Les jours a retirer se verifient avant que rien ne s'ecrive.
    let jours = jours_a_retirer(ctx, &liste[i], c.retirer.as_deref())?;
    let mut s = avant.clone();
    if let Some(f) = c.fin {
        s.fin = f;
    }
    if let Some(m) = c.motif {
        s.motif = m;
    }
    if c.heures.is_some() || c.heures_avant.is_some() || c.heures_apres.is_some() {
        let coupee = absence_coupee(ctx, compagnie, &cle, s.contrat_numero.as_ref(), s.debut, s.fin)?;
        (s.heures, s.heures_avant) = HeuresDites { heures: c.heures, avant: c.heures_avant.flatten(), apres: c.heures_apres.flatten() }.a_enregistrer(coupee)?;
    }
    if c.taux.is_some() {
        s.taux = c.taux.filter(|t| !t.est_nul());
    }
    // Enregistrer sans rien changer n'ecrit rien, et ne se refuse pas ; ce qui refuse se dit avant que rien ne s'ecrive.
    let change = s != avant;
    if change {
        let fin_du_contrat = contrat_de(ctx, &s)?.and_then(|c| c.periode.fin());
        verifier_suspension(&s, fin_du_contrat)?;
        sans_chevauchement(ctx, &Imprevu::Suspension(s.clone()), Some(&Imprevu::Suspension(avant)))?;
    }
    let retires = retirer_les_jours(ctx, compagnie, jours)?;
    if change {
        liste[i] = Imprevu::Suspension(s.clone());
        ecrire(ctx, &debut, liste)?;
    }
    let phrase = match (change, retires) {
        (true, Some(r)) => socle::phrase!("Absence changée. {}", r),
        (true, None) => Phrase::fixe("Absence changée."),
        (false, Some(r)) => socle::phrase!("{}", r),
        (false, None) => Phrase::fixe(crate::enveloppe::RIEN_N_A_CHANGE),
    };
    reponse_suspension(ctx, compagnie, &s, phrase)
}

/// `suspension-oublier`. Une suspension qu'une DSN reelle a deja declaree ne se retire pas : le magasin garderait moins
/// que ce qui est parti.
fn suspension_oublier(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeSuspensionOublier) -> R<ReponseSuspension> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let debut = c.debut;
    let (i, mut liste, s) = la_suspension(ctx, &cle, &debut)?;
    let envois = ses_envois(ctx, &liste[i])?.len();
    if envois > 0 {
        return Err(refus(socle::mots!(
            "Cette absence est déjà déclarée ({} DSN) : la retirer ici n'annulerait rien auprès des organismes. Changez sa \
fin, ou corrigez les DSN déposées. Rien n'est écrit.",
            envois
        )));
    }
    liste.remove(i);
    ecrire(ctx, &debut, liste)?;
    reponse_suspension(ctx, compagnie, &s, Phrase::fixe("Absence retirée : aucune déclaration ne l'avait portée."))
}

/// Ce que la norme refuse (`SignalementImpossible`, une valeur `Illisible`) ; les avertissements ne servent pas ici.
fn verifier(arret: &ArretSaisi) -> R<()> {
    match signalement::verifier(&declarations::dsn::Arret { saisi: arret.clone() }, NatureSignalement::Arret, None) {
        Ok(_) => Ok(()),
        Err(signalement::Echec::Impossible(m)) => Err(m.reclasser(Classe::Illisible)),
        Err(signalement::Echec::Autre(e)) => Err(e),
    }
}

/// Le dernier jour travaille saisi de l'arret de ce salarie dont un signalement a declare `declare` (S21.G00.60.002,
/// `imprevus::dernier_jour_declare`) : ce qui designe l'arret aux routes ; `declare` lui-meme si aucun arret ne le porte.
pub(crate) fn dernier_jour_saisi(ctx: &Contexte, salarie: &IdSalarie, declare: Jour) -> R<Jour> {
    for a in tous_les_arrets(ctx)? {
        if a.salarie == *salarie && magasin(imprevus::dernier_jour_declare(&a))? == declare {
            return Ok(a.dernier_jour_travaille);
        }
    }
    Ok(declare)
}

/// `{"arret": resume, "phrase"}` : l'arret tel que la page le lit (`resume`, avec les cachets qui tombent dedans), et ce
/// qui se lit du geste.
fn reponse_arret(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, arret: &ArretSaisi, phrase: Phrase) -> R<ReponseArret> {
    Ok(ReponseArret { arret: resume(ctx, compagnie, &nomenclatures()?, &Imprevu::Arret(arret.clone()))?, phrase, appelle_encore: None })
}

/// `{"suspension": resume, "phrase"}`.
fn reponse_suspension(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, s: &SuspensionSaisie, phrase: Phrase) -> R<ReponseSuspension> {
    Ok(ReponseSuspension { suspension: resume(ctx, compagnie, &nomenclatures()?, &Imprevu::Suspension(s.clone()))?, phrase, appelle_encore: None })
}

/// `arret-enregistrer`. Les controles de la norme sont ceux du signalement (`signalement::verifier`, nature 04), avant
/// toute ecriture ; un arret ne chevauche pas un autre imprevu du meme contrat (`sans_chevauchement`).
fn arret_enregistrer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeArretEnregistrer) -> R<ReponseArret> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let dernier = c.dernier_jour;
    let choisi = contrat_suspendu(ctx, &cle, &dernier, c.contrat.as_ref())?;
    let mut arret = arret_a_ecrire(ArretDit {
        cle: &cle,
        contrat: &choisi,
        motif: c.motif,
        dernier_jour: dernier,
        debut: c.debut,
        fin: c.fin,
        date_accident: c.date_accident,
        jours_deja_indemnises: c.jours_deja_indemnises,
        note: c.note.clone(),
    });
    // Les jours deja indemnises (D1226-4) ne se disent que pour un arret dont le maintien les compte.
    if c.jours_deja_indemnises.is_some() && compte_des_jours(ctx, compagnie, &arret)?.is_none() {
        return Err(refus(
            socle::mots!("Les jours déjà indemnisés ne changent rien à cet arrêt : laissez la case vide. Rien n'est écrit."),
        )
        .selon(&droit::regles::regles()?.indemnites_deja_percues.source));
    }
    // LA SUBROGATION SE TIRE DU DROIT : la convention qui la donne, ou le choix de la compagnie, et la duree maximale du
    // maintien pour ses dates (`engagement::maintien::subrogation`).
    poser_la_subrogation(ctx, compagnie, &mut arret)?;
    // On verifie AVANT d'ecrire, avec les regles de la nature 04 -- celles qui partiront.
    verifier(&arret)?;
    // Le jour où la compagnie a su l'accident, point de départ des 48 heures de la déclaration (R441-3) : contrôlé ici,
    // écrit avec l'arrêt.
    let connu = match &c.connu {
        Some(dite) => Some(crate::obligations::connaissance_saisie(ctx, &arret, crate::obligations::DeQuoi::Accident, dite)?),
        None => None,
    };
    if let Some((_, _, deja)) = trouver_arret(ctx, &cle, &dernier)? {
        // Le meme, enregistre de nouveau : rien ne change, que le jour ou la compagnie a su l'accident s'il est dit.
        if (ArretSaisi { saisi_le: deja.saisi_le, qui: deja.qui.clone(), ..arret }) == deja {
            if let Some(saisie) = connu {
                crate::obligations::connaissance_ecrire(ctx, &deja, crate::obligations::DeQuoi::Accident, saisie)?;
            }
            return reponse_arret(ctx, compagnie, &deja, Phrase::fixe("Arrêt enregistré."));
        }
        return Err(refus(socle::mots!(
            "Un arrêt de {} dont le dernier jour travaillé est le {} est déjà enregistré : ouvrez-le dans les imprévus du mois pour le prolonger ou le retirer.",
            cle,
            dernier.jj_mm_aaaa()
        )));
    }
    sans_chevauchement(ctx, &Imprevu::Arret(arret.clone()), None)?;
    let mut liste = le_fichier(ctx, &dernier)?;
    liste.push(Imprevu::Arret(arret.clone()));
    ecrire(ctx, &dernier, liste)?;
    if let Some(saisie) = connu {
        crate::obligations::connaissance_ecrire(ctx, &arret, crate::obligations::DeQuoi::Accident, saisie)?;
    }
    reponse_arret(ctx, compagnie, &arret, Phrase::fixe("Arrêt enregistré."))
}

/// `arret-reprise` : une reprise nulle l'efface, et son motif avec elle.
fn arret_reprise(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeArretReprise) -> R<ReponseArret> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let (i, mut liste, mut a) = l_arret(ctx, &cle, &c.dernier_jour)?;
    let reprise = c.reprise;
    let motif = match reprise {
        Some(_) => c.motif_reprise.clone(),
        None => None,
    };
    // La trace de la saisie : quand, et la reprise d'avant et d'apres (`etats_d_alors` la defait).
    a.reprises.push(RepriseNotee {
        le: ctx.aujourdhui,
        saisi_le: maintenant(),
        qui: INTERFACE.to_string(),
        reprise_avant: a.reprise,
        reprise_motif_avant: a.reprise_motif.clone(),
        reprise,
        reprise_motif: motif.clone(),
    });
    a.reprise = reprise;
    a.reprise_motif = motif;
    verifier(&a)?;
    liste[i] = Imprevu::Arret(a.clone());
    ecrire(ctx, &c.dernier_jour, liste)?;
    reponse_arret(ctx, compagnie, &a, Phrase::fixe(if c.reprise.is_some() { "Reprise notée." } else { "Reprise effacée." }))
}

/// `arret-oublier`. Un arret deja declare ne se retire pas.
fn arret_oublier(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeArretOublier) -> R<ReponseArret> {
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let (i, mut liste, a) = l_arret(ctx, &cle, &c.dernier_jour)?;
    let envois = ses_envois(ctx, &Imprevu::Arret(a.clone()))?.len();
    if envois > 0 {
        return Err(refus(socle::mots!(
            "Cet arrêt a déjà été déclaré ({}) : le retirer ici n'annulerait rien auprès des organismes et ferait disparaître la trace de ce qui est parti. Envoyez un annule-et-remplace.",
            socle::ecran::compte(envois, "envoi", "envois")
        )));
    }
    liste.remove(i);
    ecrire(ctx, &c.dernier_jour, liste)?;
    reponse_arret(ctx, compagnie, &a, Phrase::fixe("Arrêt retiré : aucune déclaration ne l'avait porté."))
}

// ------------------------------------------------------------------ la fin d'un contrat

/// Ce qui peut partir du mois pour le salarie `cle` : la saisie de ses engagements valides
/// (`engagement::etats::validees_du_mois_parmi`), et leurs paies ecrites ; le refus du chapitre d'un autre salarie ne le
/// ferme pas. Refus si aucun engagement ne le touche.
fn validees(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, cle: &IdSalarie) -> R<(VueDuMois, Vec<Paie>)> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    engagement::etats::validees_du_mois_parmi(ctx, compagnie, mois, &departs, &|v| v.objet().carte().salarie.as_ref() == Some(cle))?
        .ok_or_else(|| refus(socle::mots!("Aucune saisie pour {}.", mois)))
}

/// La periode du contrat d'une carte quand sa fin se lit (`Carte::contrat` : un contrat aux cachets ne l'ecrit pas, il
/// finit son dernier jour).
fn contrat_fini(e: &Carte) -> R<Option<Periode>> {
    Ok(e.contrat()?.and_then(|c| c.fermee()))
}

/// L'engagement de ce salarie (sa cle) qui se termine ce mois, la periode de son contrat (`contrat_fini`), et son rang
/// dans la saisie. `nom` : comme on l'a dit, pour la phrase. Un contrat qui a un motif de rupture passe avant les
/// autres ; `numero`, quand il est dit, ne retient que son contrat. Un salarie sans engagement ce mois-la n'a pas de paie : la phrase le dit, avec le mois en toutes lettres.
fn engagement_qui_finit(saisie: &VueDuMois, cle: &IdSalarie, nom: &str, mois: Mois, numero: Option<&NumeroContrat>) -> R<(RangDansLeMois, Carte, Periode)> {
    let siens: Vec<(RangDansLeMois, &Carte)> = RangDansLeMois::de_chacun(&saisie.engagements)
        .filter(|(_, x)| x.salarie.as_ref() == Some(cle) && numero.is_none_or(|n| x.numero.as_ref() == Some(n)))
        .collect();
    if siens.is_empty() {
        return Err(refus(socle::mots!("{} n'a aucun engagement en {} : aucun contrat ne s'y termine.", nom, mois.libelle(Graphie::Accentuee))));
    }
    let mut finissent: Vec<(RangDansLeMois, Carte, Periode)> = Vec::new();
    for (i, x) in siens {
        if let Some(contrat) = contrat_fini(x)?.filter(|c| c.fin().mois_civil() == mois) {
            finissent.push((i, x.clone(), contrat));
        }
    }
    // Un tri stable : les rompus d'abord, chacun a son rang.
    finissent.sort_by_key(|(_, x, _)| x.motif_rupture.is_none());
    finissent.into_iter().next().ok_or_else(|| refus(socle::mots!("{} n'a aucun contrat qui se termine en {}.", nom, mois.libelle(Graphie::Accentuee))))
}

/// La paie validee de l'engagement de rang `rang` (`paies` : celles de `validees`, au meme rang que sa saisie).
fn paie_de_l_engagement(paies: &[Paie], rang: RangDansLeMois, cle: &IdSalarie, nom: &str, mois: Mois) -> R<Paie> {
    rang.dans(paies)
        .filter(|p| p.salarie.id == *cle)
        .cloned()
        .ok_or_else(|| refus(socle::mots!("{} n'a aucune paie validée en {} pour ce contrat.", nom, mois.libelle(Graphie::Accentuee))))
}

/// `fin-contrat-documents` : le certificat de travail et le recu pour solde de tout compte (`documents::fin_de_contrat`)
/// de l'engagement du salarie qui finit ce mois, depuis sa paie ecrite ; d'un stage, son attestation, depuis les paies de
/// tous ses mois. Un refus n'ecrit rien.
fn fin_contrat_documents(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeFinContratDocuments) -> R<ReponsePapiers> {
    let mois = c.mois;
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
    let (saisie, paies) = validees(ctx, compagnie, mois, &cle)?;
    let (rang, _, _) = engagement_qui_finit(&saisie, &cle, c.salarie.as_str(), mois, c.contrat.as_ref())?;
    let p = paie_de_l_engagement(&paies, rang, &cle, c.salarie.as_str(), mois)?;
    let date = constitue_le(ctx, c.le);
    // Un stage n'a ni certificat de travail ni reçu pour solde de tout compte.
    let stage = if p.engagement.nat()?.stage() { Some(engagement::stage::total_du_stage(ctx, compagnie, &p)?) } else { None };
    // Les sorties du mois, par leur porte : chaque papier s'y range dans le dossier de sa sorte (`fin_de_contrat::ecrire`).
    let (dossier, papiers) = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.ecrire(|d| {
        let papiers = match &stage {
            Some(total) => vec![documents::fin_de_contrat::ecrire_l_attestation_de_stage(ctx, &p, total, date, d)?],
            None => documents::fin_de_contrat::ecrire(ctx, &p, date, d)?.to_vec(),
        };
        Ok((d.to_path_buf(), papiers))
    })?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    let rendu = |f: &std::path::Path| documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, f);
    Ok(ReponsePapiers {
        phrase: match &stage {
            Some(_) => socle::phrase!("Écrite pour {} : l'attestation de stage, à lui remettre signée.", crate::nom_a_l_ecran(&p.salarie, &cle)),
            None => socle::phrase!("Écrits pour {} : le certificat de travail et le reçu pour solde de tout compte.", crate::nom_a_l_ecran(&p.salarie, &cle)),
        },
        papiers: papiers.iter().map(|f| rendu(f)).collect::<R<_>>()?,
        a_regarder: rendu(&dossier)?,
        avertissements: if stage.is_some() { Vec::new() } else { documents::fin_de_contrat::avis_de_remise()?.iter().map(crate::mois::AvisVu::de).collect() },
    })
}

/// `fctu.FinDeContrat` que le signalement declarera, batie sur la saisie (`fin-contrat-signaler`).
fn fin_de_contrat_declaree(ctx: &Contexte, e: &Carte, contrat: &Periode, mois: Mois) -> R<declarations::fctu::FinDeContrat> {
    let manque = ce_qui_manque(ctx, e, contrat)?;
    let e = &fin_au_terme(e)?;
    if !manque.is_empty() {
        let liste: Vec<String> = manque.iter().map(phrase_du_manque).collect();
        return Err(refus(socle::mots!(
            "Contrat {} : le signalement de fin de contrat ne s'écrit pas encore ; il manque, dans la carte de l'engagement, sous « Contrat » :\n  {}",
            numero_dit(e.numero.as_ref(), "", "", SANS_NUMERO),
            liste.join("\n  ")
        )));
    }
    let preavis = e.preavis.as_ref().ok_or_else(|| socle::fichiers::absent("preavis"))?;
    Ok(declarations::fctu::FinDeContrat {
        fin: contrat.fin(),
        motif: e.motif_rupture.ok_or_else(|| socle::fichiers::absent("motif_rupture"))?,
        mois_rattachement: mois,
        type_preavis: preavis.genre,
        preavis_debut: preavis.debut,
        preavis_fin: preavis.fin,
        notification: e.notification_rupture,
        signature_convention: e.signature_convention,
        engagement_licenciement: e.engagement_licenciement,
        transaction: e.transaction,
    })
}

/// L'echec d'un signalement (fin de contrat, arret, reprise) : une regle de la norme qui s'oppose
/// (`FctuImpossible`, `SignalementImpossible`, une valeur `Illisible`) ou autre chose.
fn echec_fctu(e: declarations::fctu::Echec) -> Echec {
    e.en_classe(Classe::Illisible)
}

/// LE SIGNALEMENT DE FIN DE CONTRAT, ecrit dans `sorties/AAAA-MM/`. Rien n'est depose : le depot est un acte a part. Un
/// signalement normal deja parti pour ce contrat ne se refait pas : toute modification posterieure « doit faire l'objet
/// d'un signalement « Annule et remplace » ou « Annule » » (cahier technique DSN, `norme-dsn/texte/chapitre-5-modeles.txt`,
/// 5.2) ; la route le dit et n'ecrit rien. `refaire` : la piece partie, refaite pour se lire
/// (`gestes::depart::refaire_le_signalement`). L'annule-et-remplace a son nom (`_AR<ordre>`) : le fichier parti reste
/// tel qu'il est parti.
pub(crate) fn signaler_la_fin(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeFinContratSignaler, refaire: bool, ordre: OrdreDuSignalement) -> R<ReponseSignalementFin> {
    let mois = c.mois;
    let salarie = c.salarie.as_str();
    let remplace = c.remplace;
    let mode = MODE_DU_FICHIER;

    let cle = cle_du_nom(ctx, &c.salarie)?;
    // Il se fabrique depuis la paie ecrite.
    let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
    let (saisie, paies) = validees(ctx, compagnie, mois, &cle)?;
    let (rang, e, contrat) = engagement_qui_finit(&saisie, &cle, salarie, mois, None)?;
    let fin = fin_de_contrat_declaree(ctx, &e, &contrat, mois)?;
    if remplace.is_none() && !refaire {
        refuser_si_fin_signalee(&envois::journal::lu(&ctx.racine)?.lignes, &cle, &fin.fin)?;
    }
    let paie = paie_de_l_engagement(&paies, rang, &cle, salarie, mois)?;
    let type_declaration = if remplace.is_some() { TypeDeLaDeclaration::AnnuleEtRemplace } else { TypeDeLaDeclaration::Normale };
    let mut avertissements: Vec<crate::mois::AvisVu> =
        declarations::fctu::verifier(&fin, &paie.engagement, type_declaration).map_err(echec_fctu)?.iter().map(crate::mois::AvisVu::de).collect();
    // LE NUMERO D'ORDRE : celui qu'on donne, sinon le suivant de tous les signalements deja partis (p. 136), sur les
    // bilans deja ranges (`ordre`), lu une fois la saisie verifiee.
    let (ordre, plate_forme) = ordre_du_signalement(ctx, ordre)?;
    avertissements.extend(plate_forme);
    let nom = nom_du_signalement(&format!("{}{}_{}", documents::SorteDePieceProduite::SignalementFinContrat.prefixe(), cle, fin.fin.aaaammjj()), remplace.is_some(), ordre)?;
    // Il s'ecrit dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de l'exercice d'une annee close).
    let (cible, trace) = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.ecrire(|sorties| {
    let cible = documents::PieceDuMois::SignalementFinContrat.dossier().sous(sorties).join(&nom);
    compagnie::pieces_ecrites::refuser_si_partie(&ctx.racine, &cible)?;
    let options = declarations::fctu::Options {
        type_declaration,
        ordre,
        remplace,
        mode,
        date_constitution: c.le,
    };
    // Les arrets du contrat qui croisent la periode du signalement : le FCTU les reporte (bloc 60), comme la mensuelle,
    // tires du magasin des imprevus ; ses suspensions (bloc 65) en viennent deja (`imprevus::suspensions_du_mois`).
    let payee = paie.engagement.periode_payee()?;
    let arrets: Vec<declarations::dsn::Arret> = magasin(imprevus::arrets_du_contrat(ctx, &paie, &payee))?
        .into_iter()
        .map(|saisi| declarations::dsn::Arret { saisi })
        .collect();
    let (texte, trace) = declarations::fctu::generer(ctx, compagnie, &paie, &fin, &options, &arrets, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?).map_err(echec_fctu)?;
    declarations::dsn::ecrire(&texte, &cible)?;
    Ok((cible, trace))
    })?;
    // Il se note au journal des pieces ecrites une fois range (en vrac, ou dans l'archive de l'exercice), avec ce que son
    // en-tete porte.
    compagnie::pieces_ecrites::noter_piece_ecrite(&ctx.racine, &compagnie::pieces_ecrites::cle_de_piece(&cible), None, None, Some(trace))?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    let cible = documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, &cible)?;
    let preavis = declarations::fctu::libelle_preavis(fin.type_preavis)?;
    Ok(ReponseSignalementFin {
        suite: le_depot(&cible),
        fichier: cible,
        phrase: phrase_du_signalement(&format!("Signalement de fin de contrat écrit (préavis : {}). Rien n'est parti.", preavis), &avertissements),
        type_declaration,
        ordre,
        preavis,
        avertissements,
    })
}

/// Un signalement normal de fin de contrat deja parti pour cette fin ne se refait pas (`signaler_la_fin`).
fn refuser_si_fin_signalee(lignes: &[envois::journal::Ligne], cle: &IdSalarie, fin: &Jour) -> R<()> {
    match crate::obligations::fin_signalee_le(lignes, cle, fin)? {
        Some(le) => Err(refus(socle::mots!("Le signalement de fin de contrat de {} est parti le {} : il ne se refait pas. Le corriger : un annule et remplace (champ « remplace »). Rien n'est écrit.", cle, le.jj_mm_aaaa()))),
        None => Ok(()),
    }
}

/// LA SAISIE D'UNE FIN A SIGNALER, verifiee sans calculer les paies du mois (`signaler_en_escalier`) : ce que
/// `signaler_la_fin` en verifie avant ses paies, sur la saisie du mois reduite a ses engagements valides (ce qui n'est pas
/// valide n'existe pas) : l'engagement qui finit et sa fin declaree, et le signalement normal qui n'est pas deja parti.
fn fin_a_signaler(ctx: &Contexte, c: &ChargeFinContratSignaler) -> R<()> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let etats = engagement::etats::tels_qu_ecrits(ctx, c.mois, &journal.departs)?;
    let saisie = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(c.mois)?.ok_or_else(|| refus(socle::mots!("Aucune saisie pour {}.", c.mois)))?;
    let valides = RangDansLeMois::de_chacun(&etats)
        .filter(|(_, e)| e.valide().is_some())
        .map(|(i, _)| i.dans(&saisie.engagements).cloned().ok_or_else(|| socle::echec::paie_illisible("engagements")))
        .collect::<R<Vec<Carte>>>()?;
    let saisie = VueDuMois { engagements: valides, ..saisie };
    let cle = cle_du_nom(ctx, &c.salarie)?;
    let (_, e, contrat) = engagement_qui_finit(&saisie, &cle, c.salarie.as_str(), c.mois, None)?;
    let fin = fin_de_contrat_declaree(ctx, &e, &contrat, c.mois)?;
    if c.remplace.is_some() { Ok(()) } else { refuser_si_fin_signalee(&journal.lignes, &cle, &fin.fin) }
}

/// Ce qui se lit d'un signalement écrit : ce qui est fait, puis ses avis, sur la même ligne.
fn phrase_du_signalement(fait: &str, avertissements: &[crate::mois::AvisVu]) -> Phrase {
    socle::phrase!("{}", std::iter::once(fait.to_string()).chain(avertissements.iter().map(|a| a.texte().to_string())).collect::<Vec<_>>().join("  ·  "))
}

/// Une saisie d'un arret qui se defait : un avis de prolongation, ou une reprise notee.
enum Trace<'a> {
    Prolongation(&'a Prolongation),
    Reprise(&'a RepriseNotee),
}

impl Trace<'_> {
    fn quand(&self) -> socle::paris::Moment {
        match self {
            Trace::Prolongation(p) => p.saisi_le,
            Trace::Reprise(r) => r.saisi_le,
        }
    }

    /// L'arret tel qu'il etait avant cette saisie.
    fn defaire(&self, a: &mut ArretSaisi) {
        match self {
            Trace::Prolongation(p) => {
                a.fin_previsionnelle = p.fin_avant.clone();
                a.periode_de_subrogation = p.periode_de_subrogation_avant;
            }
            Trace::Reprise(r) => {
                a.reprise = r.reprise_avant.clone();
                a.reprise_motif = r.reprise_motif_avant.clone();
            }
        }
    }
}

/// CE QU'ETAIT L'ARRET A L'INSTANT `instant` (« AAAA-MM-JJ HH:MM », `compagnie::maintenant`) : chaque saisie d'apres se
/// defait par la trace qu'elle a laissee, de la plus recente a la plus ancienne -- une prolongation (`prolongations`) rend
/// la fin prescrite et la fin de subrogation d'avant, une reprise (`reprises`) la reprise et son motif d'avant. Une saisie
/// de la minute meme a pu preceder l'instant ou le suivre : chacun de ces etats est rendu, du plus recent au plus ancien ;
/// l'empreinte de ce qui est parti dit lequel c'etait (`gestes::depart::refaire_le_signalement`).
pub(crate) fn etats_d_alors(ctx: &Contexte, salarie: &IdSalarie, dernier_jour: &Jour, instant: socle::paris::Moment) -> R<Vec<ArretSaisi>> {
    let (_, _, lu) = l_arret(ctx, salarie, dernier_jour)?;
    let mut traces: Vec<Trace> = lu.prolongations.iter().map(Trace::Prolongation).chain(lu.reprises.iter().map(Trace::Reprise)).collect();
    traces.sort_by_key(|t| t.quand());
    let apres = traces.iter().filter(|t| t.quand() > instant).count();
    let memes = traces.iter().filter(|t| t.quand() == instant).count();
    let mut a = lu.clone();
    let mut etats = Vec::new();
    if apres == 0 {
        etats.push(a.clone());
    }
    for (n, t) in traces.iter().rev().take(apres + memes).enumerate() {
        t.defaire(&mut a);
        if n + 1 >= apres {
            etats.push(a.clone());
        }
    }
    Ok(etats)
}

/// LE SIGNALEMENT D'ARRET (04) OU DE REPRISE (05), ecrit dans `sorties/AAAA-MM/`. Rien n'est depose : le depot est un
/// acte a part. Un signalement normal de cette nature deja parti pour cet arret ne se refait pas : une prolongation n'en
/// appelle pas de nouveau, « il suffit de declarer la nouvelle date de fin de l'arret en DSN mensuelle » (fiche
/// net-entreprises 1983, `atelier/reference/sources/net-entreprises-base-connaissances/
/// net-entreprises-fiche1983-prolongation-arret-dates-de-subrogation-20250322.txt`, l. 13) ; ce qui le corrige est un
/// annule et remplace (l. 37). La route le dit et n'ecrit rien. `alors` : la piece partie, refaite pour se lire
/// (`gestes::depart::refaire_le_signalement`) depuis l'arret tel qu'il etait a son ecriture (`etats_d_alors`) : une
/// prolongation ou une reprise saisie depuis ne la change pas. L'annule-et-remplace a son nom (`_AR<ordre>`) : le
/// fichier parti reste tel qu'il est parti.
pub(crate) fn signaler_l_arret(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: &ChargeArretSignaler, alors: Option<&ArretSaisi>, ordre: OrdreDuSignalement) -> R<ReponseSignalement> {
    let nature = c.nature;
    let (dsn_arret, constitution, mut avertissements) = arret_a_signaler(ctx, c, alors)?;
    let arret = &dsn_arret.saisi;
    let type_declaration = if c.remplace.is_some() { TypeDeLaDeclaration::AnnuleEtRemplace } else { TypeDeLaDeclaration::Normale };
    // L'ordre, sur les bilans deja ranges (`ordre`), lu une fois la saisie verifiee.
    let (ordre, plate_forme) = ordre_du_signalement(ctx, ordre)?;
    avertissements.extend(plate_forme);

    let dernier = arret.dernier_jour_travaille;
    let piece = match c.nature {
        NatureSignalement::Arret => documents::PieceDuMois::SignalementArret,
        NatureSignalement::Reprise => documents::PieceDuMois::SignalementReprise,
    };
    let nom = nom_du_signalement(
        &format!("{}{}_{}", piece.sorte().prefixe(), arret.salarie, dernier.aaaammjj()),
        type_declaration == TypeDeLaDeclaration::AnnuleEtRemplace,
        ordre,
    )?;
    // Arret et reprise : deux pieces du mois, la sienne dit son dossier ; il s'ecrit dans les sorties du mois, par leur
    // porte (en vrac, ou dans l'archive de l'exercice d'une annee close).
    let (cible, trace) = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, dernier.mois_civil())?.ecrire(|sorties| {
    let cible = piece.dossier().sous(sorties).join(&nom);
    compagnie::pieces_ecrites::refuser_si_partie(&ctx.racine, &cible)?;
    let options = signalement::Options {
        nature_declaration: nature,
        type_declaration,
        ordre,
        remplace: c.remplace,
        mode: MODE_DU_FICHIER,
        date_constitution: Some(constitution),
    };
    let (texte, trace) = signalement::generer(ctx, compagnie, &dsn_arret, &options, &envois::journal::lu(&ctx.racine).map(|j| j.departs)?).map_err(echec_fctu)?;
    declarations::dsn::ecrire(&texte, &cible)?;
    Ok((cible, trace))
    })?;
    // Il se note au journal des pieces ecrites une fois range (en vrac, ou dans l'archive de l'exercice), avec ce que son
    // en-tete porte.
    compagnie::pieces_ecrites::noter_piece_ecrite(&ctx.racine, &compagnie::pieces_ecrites::cle_de_piece(&cible), None, None, Some(trace))?;
    let cible = documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, &cible)?;
    let fait = match c.nature {
        NatureSignalement::Arret => "Signalement d'arrêt écrit. Rien n'est parti.",
        NatureSignalement::Reprise => "Signalement de reprise écrit. Rien n'est parti.",
    };
    Ok(ReponseSignalement {
        suite: le_depot(&cible),
        fichier: cible,
        phrase: phrase_du_signalement(fait, &avertissements),
        nature: c.nature,
        type_declaration,
        ordre,
        avertissements,
    })
}

/// LA SAISIE D'UN ARRET A SIGNALER, verifiee : l'arret, dont le signalement normal n'est pas deja parti, constitue le
/// jour dit, et ses avis.
fn arret_a_signaler(ctx: &Contexte, c: &ChargeArretSignaler, alors: Option<&ArretSaisi>) -> R<(declarations::dsn::Arret, Jour, Vec<crate::mois::AvisVu>)> {
    let nature = c.nature;
    let arret = match alors {
        Some(a) => a.clone(),
        None => l_arret(ctx, &cle_du_nom(ctx, &c.salarie)?, &c.dernier_jour)?.2,
    };
    if c.remplace.is_none() && alors.is_none() {
        // Le jour ou le signalement NORMAL (type 01) de cette nature est parti, s'il l'est (`obligations::ce_qui_est_parti` :
        // un depot reel accepte, que le bilan n'a pas refuse).
        let envois = ses_envois(ctx, &Imprevu::Arret(arret.clone()))?;
        let parti_le = partis(&envois, nature).filter(|x| x.type_declaration == Some(TypeDeLaDeclaration::Normale)).map(|x| x.quand).min().map(|q| q.jour());
        if let Some(le) = parti_le {
            let quoi = match c.nature {
                NatureSignalement::Arret => ("d'arrêt", " ; une prolongation ne se signale pas, la DSN mensuelle porte la nouvelle fin"),
                NatureSignalement::Reprise => ("de reprise", ""),
            };
            return Err(refus(socle::mots!("Le signalement {} de {} est parti le {} : il ne se refait pas{}. Le corriger : un annule et remplace (champ « remplace »). Rien n'est écrit.", quoi.0, arret.salarie, le.jj_mm_aaaa(), quoi.1)));
        }
    }
    let (dsn_arret, constitution) = (declarations::dsn::Arret { saisi: arret }, constitue_le(ctx, c.le));
    let avertissements = signalement::verifier(&dsn_arret, nature, Some(&constitution)).map_err(echec_fctu)?.iter().map(crate::mois::AvisVu::de).collect();
    Ok((dsn_arret, constitution, avertissements))
}

// -------------------------------------------------------------------- arrets

/// Le libelle du motif d'arret dans les codes de la norme. Un motif inconnu ne s'enregistre pas (`verifier`) : dans le
/// magasin, il se refuse.
pub(crate) fn libelle_motif(n: &Bloc60, a: &ArretSaisi) -> R<String> {
    match n.motifs_arret.code(a.motif) {
        Some(c) => Ok(c.libelle.clone()),
        None => Err(erreur(
            Classe::Illisible,
            socle::mots!("L'arrêt de {} au {} a un motif que la norme ne connaît pas ({}) : le corriger.", a.salarie, a.dernier_jour_travaille.iso(), a.motif),
        )),
    }
}

/// Un arret resume (`ArretResume`), sachant ce qui en est parti (`envois`, `obligations::ce_qui_est_parti`).
fn resume_arret(n: &Bloc60, a: &ArretSaisi, envois: Result<Vec<crate::obligations::EnvoiDeLArret>, Echec>) -> R<ArretResume> {
    // UN SIGNALEMENT EST-IL DU ? Pas pour un motif que la DSN ne couvre pas (le deuil d'enfant : `obligations-base.json`,
    // `signalement_arret.sauf_motifs`) ; son obligation est alors l'attestation de salaire hors DSN.
    let signalement_du = crate::obligations::signalement_du(a.motif)?;
    let motif_libelle = libelle_motif(n, a)?;
    let subrogation_libelle = a
        .subrogation
        .map(|s| {
            n.subrogation
                .code(s)
                .map(|c| c.libelle.clone())
                .ok_or_else(|| socle::refus!(socle::du_logiciel!("Le code de subrogation {} n'est pas dans les codes du bloc arrêt de travail livrés avec le logiciel."), s))
        })
        .transpose()?;
    Ok(ArretResume {
        salarie: a.salarie.clone(),
        contrat: a.contrat_numero.clone(),
        contrat_debut: a.contrat_debut,
        motif: a.motif,
        motif_libelle,
        dernier_jour_travaille: a.dernier_jour_travaille,
        debut: a.debut,
        fin_previsionnelle: a.fin_previsionnelle,
        subrogation: a.subrogation,
        subrogation_libelle,
        periode_de_subrogation: a.periode_de_subrogation,
        date_accident: a.date_accident,
        reprise: a.reprise,
        reprise_motif: a.reprise_motif,
        note: a.note.clone(),
        saisi_le: a.saisi_le,
        signalement_du,
        ce_qui_en_est_parti: CeQuiEnEstParti::d_un_arret(envois, signalement_du),
    })
}

/// UN ARRET RESUME AVEC SES OBLIGATIONS (`obligations`, comptees par `obligations::de_l_arret`) et ce qui en est parti
/// (`envois`, lu une fois par qui les a comptees : `obligations::ce_qui_est_parti`) : ce que la route `imprevus` et les
/// rappels lisent.
pub(crate) fn resume_d_arret_complet(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, n: &Bloc60, a: &ArretSaisi, envois: Result<Vec<crate::obligations::EnvoiDeLArret>, Echec>, obligations: Vec<crate::obligations::Obligation>) -> R<ResumeDArret> {
    let mut r = resume_d_arret(ctx, compagnie, n, a, envois)?;
    r.obligations = obligations;
    r.dire_ce_qui_est_parti()?;
    Ok(r)
}

/// L'arret `a` resume avec ses obligations comptees aujourd'hui (`resume_d_arret_complet`), ce qui en est parti lu une
/// fois.
fn arret_complet(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, n: &Bloc60, a: &ArretSaisi, suivi: &crate::obligations::Suivi) -> R<ResumeDArret> {
    let envois = crate::obligations::ce_qui_est_parti(ctx, &Imprevu::Arret(a.clone()))?;
    let obligations = crate::obligations::de_l_arret(ctx, a, envois.as_deref(), suivi, ctx.aujourdhui)?;
    resume_d_arret_complet(ctx, compagnie, n, a, envois, obligations)
}

// ----------------------------------------------------------- fins de contrat

/// La nature d'un engagement : dite (regle 6) ; sinon `Manque`.
fn nature_de(e: &Carte) -> R<std::sync::Arc<droit::natures::Nature>> {
    let Some(n) = e.nature else {
        return Err(socle::echec::erreur(socle::echec::Classe::Manque, socle::mots!("Il manque la nature du contrat {} : dites-la sur sa carte.", numero_dit(e.numero.as_ref(), "", "", SANS_NUMERO))));
    };
    // Une nature dite qui ne se lit pas (les donnees livrees) est une panne : elle remonte telle quelle.
    n.proprietes()
}

/// CE QUI MANQUE A UN SIGNALEMENT, tel que l'ecran le dit : `champ` (la donnee de l'engagement, `data-fait` de sa carte),
/// `case` (le nom de la case, sous « Contrat ») et `dire`, ce qu'on y met, avec le texte qui l'exige.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Manque {
    champ: &'static str,
    case: &'static str,
    dire: AvisVu,
}

impl Manque {
    /// Ce qu'on met dans la case, son nom devant.
    fn dit(&self) -> AvisVu {
        self.dire.sous(self.case)
    }
}

fn manque(champ: &'static str, case: &'static str, dire: AvisVu) -> Manque {
    Manque { champ, case, dire }
}

/// Le type de preavis « 90 - pas de clause de preavis applicable » (`fctu-base.json`, S21.G00.63.001).
const SANS_PREAVIS: droit::preavis::TypeDePreavis = droit::preavis::TypeDePreavis::SansClause;

/// UN CONTRAT A DUREE DETERMINEE QUI VA A SON TERME n'a rien a dire de sa fin : son motif est celui de sa nature
/// (`contrats-base.json`, `motif_par_defaut` : 031, « la fin normale d'un CDD arrive a son terme »), et il n'a pas de
/// preavis -- il « cesse de plein droit a l'echeance du terme » (L1243-5, `permanents-base.json`, `motifs_sans_preavis`,
/// 031) --, ce que le bloc S21.G00.63 declare en type 90. L'engagement tel que le signalement le lit : sans motif de
/// rupture saisi, ces deux faits ; avec un motif saisi, tel quel.
fn fin_au_terme(e: &Carte) -> R<Carte> {
    let mut e = e.clone();
    if e.motif_rupture.is_some() {
        return Ok(e);
    }
    if let Some(m) = nature_de(&e)?.motif_rupture_par_defaut() {
        e.motif_rupture = Some(m);
        if e.preavis.is_none() {
            e.preavis = Some(Preavis { genre: SANS_PREAVIS, debut: None, fin: None });
        }
    }
    Ok(e)
}

/// La phrase d'un manque (`ce_qui_manque`) : sa case, son nom dans la saisie de la carte, et ce qu'on y met.
pub(crate) fn phrase_du_manque(m: &Manque) -> String {
    format!("« {} » (`{}`) : {}", m.case, m.champ, m.dire.texte())
}

/// Ce que dit la loi du preavis d'une rupture, et la convention a cote (`moteur preavis`), pour la case « Préavis », avec
/// leurs textes.
fn preavis_dit(ctx: &Contexte, e: &Carte, contrat: &Periode) -> R<(String, Selon)> {
    let motif = e.motif_rupture;
    let cdd = !nature_de(e)?.duree_indeterminee;
    let duree = droit::permanents::preavis_mois(contrat.anciennete(), motif, cdd)?;
    if let Some(r) = droit::permanents::regle_du_preavis(motif, cdd)?.filter(|_| duree.is_none()) {
        return Ok((format!("La loi en donne un, à compter vous-même : {}.", r.dit()), Selon::from(&r)));
    }
    if let Some(r) = droit::permanents::raison_sans_preavis(motif, cdd)?.filter(|_| duree.is_some_and(|m| m.est_nul())) {
        return Ok((format!("La loi n'en donne aucun pour ce motif : {}.", r.dit()), Selon::from(&r)));
    }
    // Ce que dit la convention, a cote, par le moteur (le calcul de `moteur preavis`).
    let tout = engagement::preavis(ctx, e, contrat, motif)?;
    let mut dit = match duree {
        Some(m) if m.est_nul() => "La loi n'en donne aucun pour ce motif.".to_string(),
        Some(m) => format!("La loi en donne {} mois.", socle::grandeurs::ecrit::texte::dit(m)),
        None => format!("Sous {} mois d'ancienneté, la loi renvoie à la convention ou aux usages.", droit::permanents::anciennete_du_premier_preavis()?.mois_dits()),
    };
    let hors_la_loi = tout.duree.as_ref().filter(|d| d.source != engagement::solde::SourceDuPreavis::Loi);
    if let (Some(conv), Some(d)) = (tout.convention, hors_la_loi) {
        dit.push_str(&format!(" {} en donne {} : c'est elle qui s'applique.", socle::texte::capitaliser(d.qui()), conv));
    }
    // Une duree que la convention ne laisse pas compter : ce qu'il faut regarder, a cote de ce que dit la loi.
    if let Some(pourquoi) = tout.pourquoi.filter(|_| tout.duree.is_none()) {
        dit.push_str(&format!(" Votre convention peut en donner plus : {}", pourquoi));
    }
    Ok((dit, tout.selon))
}

/// Ce qu'un signalement exige et que la saisie ne dit pas encore, un manque par case de la carte (`Manque`).
fn ce_qui_manque(ctx: &Contexte, e: &Carte, contrat: &Periode) -> R<Vec<Manque>> {
    let e = &fin_au_terme(e)?;
    let mut manques = Vec::new();
    let textes = droit::avis::textes()?;
    match e.motif_rupture {
        None => manques.push(manque("motif_rupture", "Motif de la rupture", AvisVu::de(&Avis::avertir(dit!("pourquoi le contrat a pris fin."), &textes.motif_de_la_rupture)))),
        // CCH-12 de S21.G00.62.003 : la date de notification, obligatoire pour ces motifs (`preavis::notification_exigee`).
        Some(motif) if e.notification_rupture.is_none() && droit::preavis::notification_exigee(motif)? => manques.push(manque(
            "notification_rupture",
            "Notifiée le",
            AvisVu::de(&Avis::avertir(
                dit!("le jour où la démission a été remise, la lettre de rupture envoyée, ou la fin de la période d'essai annoncée."),
                &textes.notification_de_la_rupture,
            )),
        )),
        Some(_) => {}
    }
    match &e.preavis {
        None => {
            let (loi, selon) = preavis_dit(ctx, e, contrat)?;
            let avis = Avis::avertir(dit!("ses dates s'il y en a un, ou « pas de clause de préavis »."), &textes.type_de_preavis).et_selon(selon).en_detail(detail!("{}", loi));
            manques.push(manque("preavis", "Préavis", AvisVu::de(&avis)));
        }
        Some(p) if declarations::fctu::preavis_non_effectue(p.genre)? && e.dernier_jour_paye.is_none() => manques.push(manque(
            "dernier_jour_paye",
            "Dernier jour payé",
            AvisVu::de(&Avis::avertir(dit!("le dernier jour travaillé et payé, avant le préavis qui n'est pas effectué."), &textes.dernier_jour_paye)),
        )),
        Some(_) => {
            // Hors preavis non effectue, aucun jour de la paie ne vient apres le dernier jour paye.
            if let Some(dernier) = e.dernier_jour_paye {
                let apres: Vec<Jour> = e.dates().iter().map(|j| j.jour()).filter(|j| *j > dernier).collect();
                if !apres.is_empty() {
                    let dits: Vec<String> = apres.iter().map(|j| format!("le {}", j.jj_mm())).collect();
                    manques.push(manque(
                        "dernier_jour_paye",
                        "Dernier jour payé",
                        AvisVu::de(&Avis::avertir(
                            dit!(
                                "{} {} après le dernier jour payé, le {} : retirez-le de la paie, ou dites un autre dernier jour payé.",
                                dits.join(", "),
                                if apres.len() > 1 { "sont" } else { "est" },
                                dernier.jj_mm()
                            ),
                            &textes.dernier_jour_paye,
                        )),
                    ));
                }
            }
        }
    }
    Ok(manques)
}

/// UNE FIN DE CONTRAT QUI SE SIGNALE, telle que la colonne du mois et les rappels la lisent : l'engagement (`salarie`,
/// `numero`, tels que la saisie les ecrit, et la periode de son contrat, `contrat_fini`), sa
/// nature, ce qui manque pour la signaler (`a_saisir`, et ce que l'ecran en dit : `avant_signaler` ; le geste qui mene a chaque case : `FinLue::la_dire`), son
/// obligation (`obligations::de_la_fin`), sa pastille, son contrat en clair (`contrat_dit`), son rang parmi ce qui est
/// du (`rang`) et ses gestes ; la route
/// `fins-de-contrat` y ajoute qui, quoi et quand (`qui_dit`).
#[derive(Debug, Clone)]
pub(crate) struct FinLue {
    pub salarie: IdSalarie,
    pub mois: Mois,
    pub contrat: Periode,
    /// La carte du contrat dans l'ecran de son mois, ou mene le geste d'une case qui manque (`la_dire`).
    carte: engagement::stock::AdresseDeLaCarte,
    pub en_retard: bool,
    pub numero: Option<NumeroContrat>,
    /// Le libelle de sa nature de contrat.
    libelle_nature: String,
    pub a_saisir: Vec<Manque>,
    pub du: bool,
    /// La compagnie l'a dite deja declaree ailleurs (`rappels::FinsDitesDeclarees`), et aucun depot d'ici ne la porte.
    pub dite_ailleurs: bool,
    pastille: Pastille,
    pub obligation: crate::obligations::Obligation,
    qui_dit: Option<String>,
    contrat_dit: String,
    avant_signaler: Option<&'static str>,
    rang: String,
    gestes: Vec<GesteDEcheance>,
}

impl FinLue {
    /// LE GESTE QUI MENE A LA CASE QUI MANQUE `m` (`a_saisir`), dans la carte de son contrat : « La dire », qui ouvre la
    /// carte, a modifier si elle est validee (`CaseDUneCarte`).
    fn la_dire(&self, m: &Manque) -> crate::etapes::Action {
        let case = crate::etapes::CaseDUneCarte {
            mois: self.mois,
            engagement: self.carte.clone(),
            champ: m.champ,
            dit: m.dit().texte().to_string(),
        };
        crate::etapes::action(Route::Saisie, crate::etapes::ChargeMois { mois: self.mois }, Some(Route::ModifierEngagement), "La dire".into()).vers(case)
    }

    /// Le geste qui mene a la premiere case qui lui manque ; aucune : aucun.
    pub(crate) fn vers_la_premiere_case(&self) -> Option<crate::etapes::Action> {
        self.a_saisir.first().map(|m| self.la_dire(m))
    }
}

/// LA FIN D'UNE CARTE VALIDEE QUI NE SE LIT PLUS (son contrat finit avant de commencer, son salarie n'est plus dit) : on
/// ne sait ni si elle finit ce mois-ci, ni si elle se signale. Elle ne porte que ce qu'il faut corriger (`a_corriger`)
/// et ou (la carte de son `mois`, son `numero`) ; aucun acte ne se propose sur elle. La route `fins-de-contrat` y ajoute
/// sa phrase (`qui_dit`).
#[derive(Debug, Clone)]
pub(crate) struct FinACorriger {
    pub mois: Mois,
    salarie: Option<IdSalarie>,
    numero: Option<NumeroContrat>,
    a_corriger: Manque,
    pastille: Pastille,
    qui_dit: Option<String>,
    rang: &'static str,
}

/// UNE FIN DE LA LISTE DES FINS A SIGNALER : lue (`FinLue`, son salarie et son contrat dits), ou sur une carte a corriger
/// (`FinACorriger`), qui reste listee, seule, et ne ferme ni la liste, ni les rappels, ni l'horloge.
#[derive(Debug, Clone)]
pub(crate) enum FinASignaler {
    Lue(FinLue),
    ACorriger(FinACorriger),
}

impl FinASignaler {
    /// La fin lue ; `None` : une carte a corriger, sur qui rien ne se fait.
    pub(crate) fn lue(self) -> Option<FinLue> {
        match self {
            FinASignaler::Lue(f) => Some(f),
            FinASignaler::ACorriger(_) => None,
        }
    }

    /// La colonne « Ce qui est dû » la montre-t-elle : une carte a corriger, une fin due, ou une fin dite declaree ailleurs,
    /// sur qui l'on peut revenir.
    fn se_montre(&self) -> bool {
        match self {
            FinASignaler::Lue(f) => f.du || f.dite_ailleurs,
            FinASignaler::ACorriger(_) => true,
        }
    }
}

/// Les contrats qui finissent dans `mois` et dont la fin SE SIGNALE, chacun avec
/// son obligation (`obligations::de_la_fin`) comptee au jour `aujourdhui`. UN SEUL ENDROIT : la route `fins-de-contrat` (la
/// colonne du mois) et les rappels de l'ouverture (`rappels`) la lisent.
pub(crate) fn fins_a_signaler(ctx: &Contexte, mois: Mois, aujourdhui: Jour) -> R<Vec<FinASignaler>> {
    // Un signalement de fin ne se doit que pour un engagement valide, lu tel qu'il est ecrit (`tels_qu_ecrits`) : un
    // brouillon ne part pas, et ce qui ne fait que lire ne recalcule rien. Un mois sans saisie n'a aucune fin.
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let saisie = stock.vue_du_mois(mois)?;
    let cartes: Vec<&engagement::saisie::Carte> = saisie.iter().flat_map(|s| s.engagements.iter()).collect();
    if cartes.is_empty() {
        return Ok(Vec::new());
    }
    // L'adresse de chaque carte dans l'ecran du mois (`stock::AdresseDeLaCarte`), ou mene le geste d'une case qui manque.
    let adresses = stock.adresses_du_mois(mois)?;
    if adresses.len() != cartes.len() {
        return Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Les cartes {} ne s'alignent pas sur ses engagements."), socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)))));
    }
    let journal = envois::journal::lu(&ctx.racine)?;
    let etats = engagement::etats::tels_qu_ecrits(ctx, mois, &journal.departs)?;
    let dites = crate::rappels::FinsDitesDeclarees::de(ctx)?;
    let mut out = Vec::new();
    for (i, carte) in cartes.into_iter().enumerate() {
        if etats.get(i).and_then(|x| x.valide()).is_none() {
            continue;
        }
        let e = carte;
        // UNE CARTE VALIDEE QUI NE SE LIT PLUS (son contrat finit avant de commencer, son salarie n'est plus dit) reste
        // dans la liste, seule, avec ce qu'il faut corriger (`FinACorriger`). Une nature qui manque est un manque : la fin
        // reste dans la liste, sur elle seule, avec ce qui lui manque. Une panne (le disque, une nature que les donnees
        // livrees ne lisent pas) remonte.
        let contrat = match contrat_fini(e) {
            Ok(c) => c,
            Err(err) if err.dit_un_manque() => {
                out.push(fin_a_corriger(e, mois, manque("debut", "Contrat", AvisVu::constat(format!("{} D'ici là, on ne sait pas si sa fin se signale.", socle::texte::avec_son_point(&err.phrase))))));
                continue;
            }
            Err(err) => return Err(err),
        };
        let Some(contrat) = contrat.filter(|c| c.fin().mois_civil() == mois) else { continue };
        let Some(salarie) = e.salarie.clone() else {
            out.push(fin_a_corriger(e, mois, manque("salarie", "Salarié", AvisVu::constat("le salarié de cette carte. Sans lui, sa fin ne se signale pas.".to_string()))));
            continue;
        };
        let Some(n) = e.nature else {
            out.push(fin_a_corriger(
                e,
                mois,
                manque("nature", "Nature", AvisVu::constat("la nature du contrat : elle dit si sa fin se signale.".to_string())),
            ));
            continue;
        };
        let nat = n.proprietes()?;
        if !se_signale(e, &contrat, &nat) {
            continue;
        }
        let a_saisir = ce_qui_manque(ctx, e, &contrat)?;
        // LE DELAI ET OU ON EN EST (`obligations::de_la_fin`).
        let obligation = crate::obligations::de_la_fin(ctx, &salarie, contrat.fin(), &journal.lignes, dites.le(&salarie, contrat.fin()), aujourdhui)?;
        let dite_ailleurs = matches!(obligation.fait, Some(crate::obligations::FaitDit::Ailleurs(_)));
        // Due : il manque de quoi signaler, ou le delai court. Sa pastille : celle du delai passe
        // (« en retard » l'emporte : la date butoir ne se tait pas parce qu'une case manque), sinon ce qui manque, sinon
        // celle du delai.
        let incomplet = !a_saisir.is_empty();
        let du = !dite_ailleurs && (incomplet || obligation.du);
        let en_retard = obligation.etat == crate::obligations::EtatDObligation::EnRetard;
        let pastille = if incomplet && !en_retard && !dite_ailleurs { Pastille::de(socle::ecran::EtatDEcran::AFaire, "à compléter") } else { obligation.pastille.clone() };
        let contrat_dit = format!("contrat {}, fin le {}", numero_dit(e.numero.as_ref(), "", "", SANS_NUMERO), contrat.fin().jj_mm_aaaa());
        let avant_signaler = if incomplet && du { Some(crate::ouverture::phrases::A_DIRE_AVANT_SIGNALER) } else { None };
        let mut fin = FinLue {
            carte: adresses[i].clone(),
            salarie,
            mois,
            contrat,
            en_retard,
            numero: e.numero.clone(),
            libelle_nature: nat.libelle.clone(),
            a_saisir,
            du,
            dite_ailleurs,
            pastille,
            rang: obligation.rang(),
            obligation,
            qui_dit: None,
            contrat_dit,
            avant_signaler,
            gestes: Vec::new(),
        };
        // Une fin dite declaree ailleurs n'offre que d'y revenir ; une autre qui n'est pas due, aucun geste.
        if du {
            fin.gestes = gestes_d_une_fin(&fin)?;
        } else if dite_ailleurs {
            fin.gestes = vec![crate::rappels::geste_deja_declaree(&fin)?];
        }
        out.push(FinASignaler::Lue(fin));
    }
    Ok(out)
}

/// La fin d'une carte validee qui ne se lit plus (`fins_a_signaler`) : ce qu'il faut corriger, et ou.
fn fin_a_corriger(e: &Carte, mois: Mois, a_corriger: Manque) -> FinASignaler {
    FinASignaler::ACorriger(FinACorriger {
        mois,
        salarie: e.salarie.clone(),
        numero: e.numero.clone(),
        a_corriger,
        pastille: Pastille::de(socle::ecran::EtatDEcran::Refuse, "à corriger"),
        qui_dit: None,
        rang: RANG_D_UNE_CARTE_A_CORRIGER,
    })
}

/// La route `fins-de-contrat`.
fn fins_de_contrat(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeMois) -> R<ReponseFins> {
    let mut fins = fins_en_retard_avant(ctx, c.mois, ctx.aujourdhui)?;
    fins.extend(fins_a_signaler(ctx, c.mois, ctx.aujourdhui)?);
    for f in &mut fins {
        let dit = qui_dit(ctx, f, c.mois);
        match f {
            FinASignaler::Lue(f) => f.qui_dit = Some(dit),
            FinASignaler::ACorriger(f) => f.qui_dit = Some(dit),
        }
    }
    let ecran = ecran_des_dus(ctx, compagnie, c.mois, &fins)?;
    Ok(ReponseFins { mois: c.mois, ecran })
}

/// CE QUE L'ECRAN DIT D'UNE FIN, vue de l'ecran de `mois` : qui, quelle nature, quel jour (et le mois d'une fin d'un
/// mois passe) ; d'une carte a corriger, qui, quel contrat et ou.
fn qui_dit(ctx: &Contexte, f: &FinASignaler, mois: Mois) -> String {
    match f {
        FinASignaler::Lue(f) => {
            let fin = f.contrat.fin().jj_mm_aaaa();
            let ailleurs = if f.mois != mois { format!(" ({})", f.mois.libelle(Graphie::Accentuee)) } else { String::new() };
            format!("{}, {}, fin le {}{}", ctx.nomme(&f.salarie), f.libelle_nature, fin, ailleurs)
        }
        FinASignaler::ACorriger(f) => {
            let qui = match f.salarie.as_ref() {
                Some(s) => ctx.nomme(s),
                None => "Une carte sans salarié".to_string(),
            };
            format!("{}, contrat {} : à corriger dans la carte {}", qui, numero_dit(f.numero.as_ref(), "", "", SANS_NUMERO), socle::texte::de(&f.mois.libelle(Graphie::Accentuee)))
        }
    }
}

/// L'ECRAN DE CE QUI EST DU dans `mois` (`EcranDesDus`) : les obligations dues des arrets du mois, chacune ses gestes
/// (signaler, la dire faite, dire le jour ou on l'a su) ; les fins dues de `fins` ; tout dans son rang.
fn ecran_des_dus(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, fins: &[FinASignaler]) -> R<EcranDesDus> {
    let mut dus: Vec<(String, RangDu, Option<crate::ecran::Depliant>)> = Vec::new();
    let n = nomenclatures()?;
    for r in resumes(ctx, compagnie, &n, &ChargeImprevus { mois: Some(mois), salarie: None })? {
        let Resume::Arret(a) = &r else { continue };
        for o in a.obligations.iter().filter(|o| o.du) {
            let mut gestes: Vec<GesteDEcheance> = geste_qui_fait(a, o)?.into_iter().collect();
            gestes.extend(o.geste_de_la_connaissance(a.salarie(), a.dernier_jour_travaille()));
            let qui = ctx.nomme(a.salarie());
            let pourquoi = o.pourquoi_replie(&format!("{} — {}", o.libelle, qui));
            let dit = std::iter::once(qui).chain(o.butoir_dit.clone()).collect();
            let rang = RangDu { pastille: Some(o.pastille.clone()), gestes, ..RangDu::dit(o.libelle.clone(), dit) };
            dus.push((o.rang(), rang, Some(pourquoi)));
        }
    }
    for f in fins.iter().filter(|f| f.se_montre()) {
        let qui = qui_dit(ctx, f, mois);
        dus.push(match f {
            FinASignaler::Lue(f) => {
                let o = &f.obligation;
                let pourquoi = o.pourquoi_replie(&format!("{} — {}", o.libelle, qui));
                let quand = if f.dite_ailleurs { Some(o.phrase.clone()) } else { o.butoir_dit.clone() };
                let mut dit: Vec<String> = std::iter::once(qui).chain(quand).collect();
                dit.extend(f.avant_signaler.map(str::to_string));
                let manques = || f.a_saisir.iter().filter(|_| f.du);
                let avis = manques().map(Manque::dit).collect();
                let actions = manques().map(|m| f.la_dire(m)).collect();
                (f.rang.clone(), RangDu { pastille: Some(f.pastille.clone()), gestes: f.gestes.clone(), actions, avis, ..RangDu::dit(o.libelle.clone(), dit) }, Some(pourquoi))
            }
            FinASignaler::ACorriger(f) => {
                (f.rang.to_string(), RangDu { pastille: Some(f.pastille.clone()), avis: vec![f.a_corriger.dit()], ..RangDu::dit(qui, Vec::new()) }, None)
            }
        });
    }
    dus.sort_by(|x, y| x.0.cmp(&y.0));
    let mut ecran = EcranDesDus::vide();
    // Le pourquoi de chacune se lit sous elle.
    for (_, rang, pourquoi) in dus {
        ecran.replis.extend(pourquoi.map(|d| d.sous_le_rang(ecran.rangs.len())));
        ecran.rangs.push(rang.dans(CE_QUI_EST_DU));
    }
    Ok(ecran)
}

/// La fin de la carte `e`, de nature `nat`, dont le contrat court sur `contrat`, se signale-t-elle ? La regle est celle de la
/// nature, du motif et de ce que la DSN sait du contrat, au calendrier (`Nature::signalement_fctu`,
/// `ConnuDeLaDsn::du_contrat`) : un CDDU rompu avant son terme, ou deja declare par la DSN d'un mois precedent, se signale.
fn se_signale(e: &Carte, contrat: &Periode, nat: &droit::natures::Nature) -> bool {
    nat.signalement_fctu(e.motif_rupture, droit::natures::ConnuDeLaDsn::du_contrat(contrat.debut(), contrat.fin().mois_civil()))
}

/// LES MOIS D'AVANT `mois` OU LA FIN D'UN CONTRAT VALIDE RESTE A SIGNALER : les seuls que `fins_en_retard_avant` ouvre. Une
/// fin deposee ici, ou dite declaree ailleurs, n'en ouvre aucun. Une carte qui ne se lit pas non plus :
/// elle se corrige dans son mois (`fins_a_signaler`).
fn mois_des_fins_avant(ctx: &Contexte, mois: Mois) -> R<BTreeSet<Mois>> {
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let journal = envois::journal::lu(&ctx.racine)?;
    let dites = crate::rappels::FinsDitesDeclarees::de(ctx)?;
    let mut out = BTreeSet::new();
    for o in stock.objets_des_fichiers_lus().iter().filter(|o| o.est_valide() && !o.est_non_actif()) {
        let e = o.carte();
        let contrat = match contrat_fini(e) {
            Ok(c) => c,
            Err(err) if err.dit_un_manque() => continue,
            Err(err) => return Err(err),
        };
        let (Some(contrat), Some(n)) = (contrat.filter(|c| c.fin().mois_civil() < mois), e.nature) else { continue };
        let faite = match &e.salarie {
            Some(s) => dites.le(s, contrat.fin()).is_some() || crate::obligations::fin_signalee_le(&journal.lignes, s, &contrat.fin())?.is_some(),
            None => false,
        };
        if !faite && se_signale(e, &contrat, n.proprietes()?.as_ref()) {
            out.insert(contrat.fin().mois_civil());
        }
    }
    Ok(out)
}

/// LES FINS D'AVANT, EN RETARD : celles de tous les mois qui precedent `mois` (Leandre, 27/12/2026 : « il faut que ça soit
/// sans fin »), dont le signalement est du et sa date butoir passee. Une echeance manquee reste due -- le
/// signalement se fait « dans les cinq jours ouvres qui
/// suivent la survenance de la fin du contrat » (`obligations::de_la_fin`, `obligations-base.json`) -- et elle se dit sur
/// le mois qu'on regarde, pas seulement sur celui ou le contrat a fini.
pub(crate) fn fins_en_retard_avant(ctx: &Contexte, mois: Mois, aujourdhui: Jour) -> R<Vec<FinASignaler>> {
    let mut out = Vec::new();
    // Du plus ancien au plus recent.
    for m in mois_des_fins_avant(ctx, mois)? {
        out.extend(fins_a_signaler(ctx, m, aujourdhui)?.into_iter().filter(|f| matches!(f, FinASignaler::Lue(l) if l.du && l.en_retard)));
    }
    Ok(out)
}

// ------------------------------------------------------------ les contrats d'un jour

/// Les engagements de `cle` dont un contrat peut etre suspendu : ni en saisie abandonnee, ni seulement importes.
fn engagements_de(ctx: &Contexte, cle: &IdSalarie) -> R<Vec<engagement::stock::Objet>> {
    let mut siens = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()?;
    siens.retain(|o| o.carte().salarie.as_ref() == Some(cle) && !o.est_non_actif() && !o.importe_seul());
    Ok(siens)
}

/// Les contrats de la fiche `cle` qui couvrent `jour`, du plus ancien debut au plus recent : ceux de ses seuls
/// engagements, chacun tel qu'il est ecrit (son engagement est un seul objet, qui dit sa fin la plus recente) ; ni ceux
/// d'un autre salarie, ni un engagement retire ou tout entier repris d'un ancien logiciel. Un imprevu pose d'avance
/// trouve le contrat d'un mois a venir : aucun fichier n'est ecarte par son mois (un contrat commence avant le logiciel
/// vit au premier mois ou il est saisi, `Stock::ou_vit`). La fin d'un contrat est une case partagee de sa carte
/// (`Groupe::Partage`), qu'aucun avenant ne porte : `contrat()` dit deja la plus recente.
fn contrats_au(ctx: &Contexte, cle: &IdSalarie, jour: Jour) -> R<Vec<ContratAuJour>> {
    let mut sorties: Vec<ContratAuJour> = Vec::new();
    for o in engagements_de(ctx, cle)? {
        let e = o.carte();
        let Some(contrat) = e.contrat()? else { continue };
        // L'absence d'un stagiaire se dit en heures de presence, sur sa carte : la gratification se paie par « le nombre
        // d'heures de présence effective » (Urssaf, « Accueillir un stagiaire étudiant »), et il n'a pas de salaire a maintenir.
        if e.nature == Some(droit::natures::NatureDeContrat::Stage) {
            continue;
        }
        // Un contrat paye au mois sans fin ecrite (un CDI qui court) couvre tout jour depuis son debut : c'est sur lui
        // qu'un arret ou une suspension se pose. Un contrat dont la nature n'est pas encore dite n'est pas tenu pour
        // paye au mois : il ne couvre que ses bornes.
        let mensuel = e.nature.map(droit::natures::NatureDeContrat::proprietes).transpose().map_err(|e| e.reclasser(Classe::Refuse))?.is_some_and(|n| n.mensuelle());
        if contrat.fin().is_none() && !mensuel {
            continue;
        }
        if !contrat.contient(&jour) {
            continue;
        }
        sorties.push(ContratAuJour { nom: ctx.nomme(cle), numero: e.numero.clone(), periode: contrat, nature: e.nature, validee: o.est_valide() });
    }
    sorties.sort_by(|a, b| a.periode.debut().cmp(&b.periode.debut()));
    Ok(sorties)
}

/// Les mois des DSN qui ont porte un imprevu, tels que l'ecran les lit (« de novembre 2026 »).
fn mois_de_la_dsn(mois: &[Mois]) -> Vec<String> {
    mois.iter().map(|&m| crate::regularisation::de_mois_en_clair(m)).collect()
}
