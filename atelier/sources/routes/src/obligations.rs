//! LES OBLIGATIONS QU'UN ARRET ET UNE FIN DE CONTRAT FONT NAITRE : ce qu'il faut faire, ou, dans quel delai,
//! a compter de quoi, jusqu'a quand, et ou on en est. UN SEUL ENDROIT les calcule ; les routes `imprevus` et
//! `fins-de-contrat` (`routes::imprevus`) et le rappel de l'accueil (`routes::rappels`) ne font que les rendre, l'ecran ne
//! fait que les afficher (regle 2).
//!
//! Les regles sont des donnees : `logiciel/donnees/obligations-base.json` dit chaque obligation, son delai, son point de
//! depart et le texte qui la fonde -- tous deposes (sa `note`) :
//!
//! - le signalement d'arret (04) et de reprise anticipee (05) : CSS R. 133-14, II
//!   (`atelier/reference/sources/code-de-la-securite-sociale/xml/R133-14.xml`) et l'arrete du 2 juillet 2013, art. 1er
//!   (`atelier/reference/sources/arrete-2013-delai-evenements-dsn/xml/1.xml`) : cinq jours ouvres quand l'employeur
//!   n'est pas subroge ; avec la DSN mensuelle du mois quand il l'est. SAUF pour les motifs que la DSN ne couvre pas
//!   (`sauf_motifs` : le deuil d'enfant, 19 ; le temps partiel therapeutique, 15 a 18, non saisissable) : la page du compte
//!   entreprise de net-entreprises (`atelier/reference/sources/accident-du-travail/net-entreprises-compte-entreprise-dat-20260331.txt`)
//!   dit que l'Assurance Maladie n'en tire rien. La norme admet pourtant le motif 19 dans un signalement : `arret-signaler`
//!   ne le refuse pas, il avertit (`signalement::avertissement_hors_dsn`, appele par `signalement::verifier`) ;
//! - l'attestation de salaire pour les indemnites journalieres (DSIJ), HORS DSN, pour le deuil d'enfant (motif 19) : la
//!   meme page, « obligatoire pour tout arret de travail, quel qu'en soit le motif », « des reception de l'avis d'arret de
//!   travail », sur net-entreprises (ecran ou EDI) ; CSS L. 331-9 (`.../code-de-la-securite-sociale/xml/L331-9.xml`) pour les
//!   indemnites du conge de deuil de C. trav. L. 3142-1-1. « Des reception » n'est pas un delai chiffre : la date butoir est
//!   le jour meme de la connaissance de l'arret, et l'obligation le dit (`inferences`) ;
//! - le signalement de fin de contrat (07) : les memes textes, cinq jours ouvres apres la fin ;
//! - la declaration d'accident du travail ou de trajet (motifs 04 et 06), HORS DSN : CSS L. 441-2 et R. 441-3
//!   (`.../code-de-la-securite-sociale/xml/R441-3.xml`) : quarante-huit heures, dimanches et jours feries non compris, a
//!   compter de la connaissance de l'accident ; les reserves motivees, dix jours francs apres (R. 441-6) ;
//! - la maladie professionnelle (motif 05) n'est PAS declaree par l'employeur : par la victime, quinze jours apres la
//!   cessation du travail (L. 461-5, R. 461-5). Le moteur le dit, il n'en fait pas une obligation de la compagnie.
//!
//! CE QUI SE SAISIT, ET SE GARDE A COTE DES IMPREVUS (`imprevus/obligations.json`) : le jour (et l'heure) ou la compagnie a
//! connu l'arret ou l'accident, la declaration d'accident faite et l'attestation de salaire faite -- le jour, ou, la
//! reference. Rien de
//! cela ne se devine : sans connaissance saisie, le moteur prend le point de depart le plus exigeant et dit lequel
//! (`depart.presume`) ; sans declaration dite, l'accident n'est pas declare. Le fichier des arrets eux-memes
//! (`imprevus/AAAA-MM.json`, les imprevus de genre arret) n'est pas touche : ce module le lit par `crate::metier::imprevus::tous_les_arrets`.

use socle::echec::Classe;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use droit::arrets::MotifDArret;
use droit::contexte::{Contexte, IdSalarie, SalarieDesigne};
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::natures::NumeroDOrdre;
use droit::type_declaration::TypeDeLaDeclaration;
use engagement::imprevus::{ArretSaisi, Imprevu, Prolongation};
use socle::date::Jour;
use socle::ecran::Pastille;
use socle::forme::TexteDit;
use socle::paris::ecrit::jour_et_heure;
use socle::paris::{HeureDuJour, InstantOuJour, Moment};
use crate::enveloppe::{en_json, route_inconnue, Charge, Dite, Phrase, Porte, Rendu};
use socle::echec::R;
pub use declarations::obligations::{CleDObligation, Ou, TexteDepose};
use declarations::obligations::{BaseDesObligations, DeBase, Delai, LieuHorsDsn};
use socle::echec::erreur;
use socle::fichiers::{repr, CheminRelatif, NomDeFichier};
use socle::mois::Mois;

use crate::catalogue::{Acte, Fiche, Refus, MANQUE, OPERATION};
use crate::declaration::{charge, cle, dit, Legende};
use crate::catalogue::Affiche;
use crate::imprevus::GesteDeRoute;
use crate::rappels::{ChoixDeLEcheance, GesteDEcheance, ValeursDeLEcheance};

/// Les libelles des gestes d'une obligation due : la dire faite, dire le jour ou on l'a su.
const NOTER_FAITE: Affiche = Affiche::new("Noter faite");
const CONNU_LE: Affiche = Affiche::new("Connu le");
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};

const SALARIE_ARRETE: Legende = dit("Salarié", "la clé de la fiche du salarié arrêté");
const DERNIER_JOUR: Legende = dit("Dernier jour travaillé", "le dernier jour travaillé de l'arrêt, AAAA-MM-JJ (il désigne l'arrêt)");
const OBLIGATIONS_REND: &str = "obligations (chacune son échéance, son état et ce qui reste à faire, pourquoi : le mot qui déplie sa raison, et presume : le point de départ présumé, son titre et sa phrase)";
/// Ce que rend `arret-obligations` : les obligations, et la boite qui saisit l'arret (`imprevus::SAISIE_REND`).
const ARRET_A_SAISIR_REND: &str = "obligations (chacune son échéance, son état et ce qui reste à faire) ; la boîte qui saisit l'arrêt, un écran qui s'ouvre en boîte : titre, fermer (annuler), se_relit_a_chaque_case, cases (chacune sa clé, celle d'un champ d'arret-enregistrer, son libellé, sa forme, ses choix, sa valeur, ce que le moteur propose, prerempli, et ce qu'il dit sous elle), encarts (ce que la boîte dit), enregistrer (arret-enregistrer : sa charge déjà remplie, où chaque case va sous sa clé, et son libellé)";
const NON_ECRIT: Refus = Refus { classe: Classe::Refuse, corriger: "ce que la phrase dit (l'arrêt, le jour, le lieu) ; rien n'est écrit" };

/// Les routes qu'une obligation due offre en gestes (`Obligation::geste_qui_la_dit_faite`, `geste_de_la_connaissance`).
const GESTE: Ecran = Ecran::Geste(Place::Paie);

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::ArretObligations,
        geste: "Lire la boîte qui saisit un arrêt, et ce qu'il fera naître (signalement…).",
        charge: &ChargeArretObligations::CHARGE,
        exemple: r#"{"motif":"01","dernier_jour":"2026-11-02","debut":"2026-11-03","fin":"2026-11-10","salarie":"SVOBODA"}"#,
        rend: ARRET_A_SAISIR_REND,
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::ArretConnaissance,
        geste: "Dire le jour où la compagnie a connu un arrêt ou un accident.",
        charge: &ChargeConnaissance::CHARGE,
        exemple: r#"{"salarie":"SVOBODA","dernier_jour":"2026-11-02","de":"arret","jour":"2026-11-02"}"#,
        rend: OBLIGATIONS_REND,
        refus: &[NON_ECRIT, MANQUE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: GESTE,
    },
    Fiche {
        route: Route::AccidentDeclare,
        geste: "Dire faite la déclaration d'un accident du travail ou de trajet.",
        charge: &ChargeFaite::CHARGE,
        exemple: r#"{"salarie":"SVOBODA","dernier_jour":"2026-11-02","le":"2026-11-02","depot":"net-entreprises"}"#,
        rend: OBLIGATIONS_REND,
        refus: &[NON_ECRIT, MANQUE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: GESTE,
    },
    Fiche {
        route: Route::AttestationDeclare,
        geste: "Dire faite l'attestation de salaire d'un arrêt que la DSN ne porte pas.",
        charge: &ChargeFaite::CHARGE,
        exemple: r#"{"salarie":"SVOBODA","dernier_jour":"2026-11-16","le":null}"#,
        rend: OBLIGATIONS_REND,
        refus: &[NON_ECRIT, MANQUE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::AccidentRecapitulatif,
        geste: "Écrire le récapitulatif d'un accident, à recopier dans sa déclaration.",
        charge: &ChargeRecapitulatif::CHARGE,
        exemple: r#"{"salarie":"SVOBODA","dernier_jour":"2026-11-02"}"#,
        rend: "chemin (le PDF, dans sorties/<mois>/, relatif à la compagnie)",
        refus: &[NON_ECRIT, MANQUE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // `imprevus` la rend en geste, sur un arrêt pour accident du travail ou de trajet.
        ecran: GESTE,
    },
];

/// OU EN EST UNE OBLIGATION : due par la compagnie (a faire, en retard, un delai qui ne se compte pas encore), faite, a
/// venir, ou a la charge du salarie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatDObligation {
    AFaire,
    EnRetard,
    Fait,
    AVenir,
    Indetermine,
    ALaChargeDuSalarie,
}

impl EtatDObligation {
    /// Le nom de l'etat, tel que la reponse l'ecrit.
    pub fn nom(self) -> &'static str {
        match self {
            EtatDObligation::AFaire => "a_faire",
            EtatDObligation::EnRetard => "en_retard",
            EtatDObligation::Fait => "fait",
            EtatDObligation::AVenir => "a_venir",
            EtatDObligation::Indetermine => "indetermine",
            EtatDObligation::ALaChargeDuSalarie => "a_la_charge_du_salarie",
        }
    }

    /// Due par la compagnie : a faire, ou en retard.
    pub fn du(self) -> bool {
        match self {
            EtatDObligation::AFaire | EtatDObligation::EnRetard => true,
            EtatDObligation::Fait | EtatDObligation::AVenir | EtatDObligation::Indetermine | EtatDObligation::ALaChargeDuSalarie => false,
        }
    }
}

/// Minuit, le debut d'un jour : l'heure de connaissance de l'accident que la compagnie ne dit pas. Un choix de l'editeur,
/// pas un texte -- pre-remplie a minuit du jour de connaissance, l'heure la plus tot, donc l'echeance la plus tot, a
/// verifier ; les 48 heures (CSS R. 441-3) se comptent depuis elle. Elle ne sert qu'a l'echeance : aucune declaration ne
/// la porte.
const HEURE_DE_CONNAISSANCE_PRESUMEE: HeureDuJour = HeureDuJour::MINUIT;

/// Ce que la saisie dit de l'heure de connaissance de l'accident tant qu'elle n'est pas dite (minuit,
/// `HEURE_DE_CONNAISSANCE_PRESUMEE`).
const HEURE_A_VERIFIER: &str = "Minuit par défaut : si vous connaissez l'heure, la corriger donne plus de temps.";

// ------------------------------------------------------------------ les donnees

/// `obligations-base.json`, lu par sa forme (`declarations::obligations::base`, son seul lecteur).
fn base() -> R<BaseDesObligations> {
    declarations::obligations::base().map_err(|m| m.reclasser(Classe::Illisible))
}

/// Le motif d'arret appelle-t-il l'obligation `cle` (ses `motifs`) ?
fn motif_appelle(cle: CleDObligation, motif: MotifDArret) -> R<bool> {
    Ok(base()?.obligations.de(cle).motifs.contains(&motif))
}

/// Le motif d'arret appelle-t-il la declaration d'accident (`declaration_accident.motifs`) ?
pub fn motif_appelle_la_declaration(motif: MotifDArret) -> R<bool> {
    motif_appelle(CleDObligation::DeclarationAccident, motif)
}

/// Un signalement d'arret (04) est-il du pour ce motif ? Non pour ceux que la DSN ne couvre pas
/// (`signalement_arret.sauf_motifs`). La liste des arrets s'en sert pour ne pas dire « a signaler » ce qui ne se signale pas.
pub fn signalement_du(motif: MotifDArret) -> R<bool> {
    Ok(!base()?.obligations.signalement_arret.sauf().contains(&motif))
}

// --------------------------------------------------------------- le calendrier

fn plus(j: Jour, d: socle::date::Duree<socle::date::EnJours>) -> R<Jour> {
    j.apres(d).map_err(|m| m.reclasser(Classe::CalculImpossible))
}

fn lendemain(j: Jour) -> R<Jour> {
    j.apres(socle::date::Duree::jours(1)).map_err(|m| m.reclasser(Classe::CalculImpossible))
}


/// LA FIN D'UN DELAI qui court de `depart` (`quoi` : sa cle dans la base) : en jours ouvres, sur les feries que la
/// compagnie chome (sa fiche, `feries::chomes`) ; en jours ; en heures, dimanches et onze fetes legales non compris
/// (R. 441-3), depuis l'heure du depart -- sans heure dite, minuit (`HEURE_DE_CONNAISSANCE_PRESUMEE`, l'echeance la plus
/// tot).
fn fin_du_delai(ctx: &Contexte, delai: &Delai, depart: InstantOuJour) -> R<InstantOuJour> {
    match delai {
        Delai::JoursOuvres { jours, .. } => {
            let dits = ctx.entreprise.feries_chomes();
            let jour = socle::feries::compte_du_calendrier(|a| droit::feries::chomes(a, dits), |f| jours.apres(depart.jour(), f))?;
            Ok(InstantOuJour::Jour(jour))
        }
        Delai::Jours { jours, .. } => Ok(InstantOuJour::Jour(plus(depart.jour(), *jours)?)),
        Delai::HeuresHorsDimanchesEtFeries { heures, .. } => {
            let a = match jour_et_heure::heure(depart) {
                Some(h) => h,
                None => HEURE_DE_CONNAISSANCE_PRESUMEE,
            };
            let (jour, heure) = socle::feries::compte_du_calendrier(droit::feries::feries, |f| heures.heures_apres(depart.jour(), a, f))?;
            jour_et_heure::a_la_minute(jour, heure)
                .ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::cite!("Défaut du logiciel : {} n'est pas une heure de Paris le {}.", heure, jour.jj_mm_aaaa())))
        }
    }
}

// ---------------------------------------------------------------- les phrases

fn lisible(j: &Jour) -> String {
    format!("{} {}", j.jour_de_la_semaine(), j.jj_mm_aaaa())
}

/// LE BUTOIR ECRIT EN DEUX CHAMPS : `butoir`, le jour butoir (`AAAA-MM-JJ`, `jour_et_heure::jour_limite` : un instant a
/// minuit est la fin du jour d'avant), et `butoir_heure`, son heure `HH:MM` (`24:00` : jusqu'a minuit) ; `null` l'un et
/// l'autre quand ils manquent.
fn butoir_ecrit<S: serde::Serializer>(fin: &Option<InstantOuJour>, s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap as _;
    let (jour, heure) = match fin {
        Some(f) => {
            let j = jour_et_heure::jour_limite(*f);
            let heure = match jour_et_heure::heure(*f) {
                None => None,
                Some(HeureDuJour::MINUIT) => Some("24:00".to_string()),
                Some(h) => Some(h.to_string()),
            };
            (Some(j), heure)
        }
        None => (None, None),
    };
    let mut map = s.serialize_map(Some(2))?;
    map.serialize_entry("butoir", &jour)?;
    map.serialize_entry("butoir_heure", &heure)?;
    map.end()
}

// ------------------------------------------------------------ ce qui est saisi

/// Ce que la compagnie a dit des obligations de ses arrets : `imprevus/obligations.json`, a cote du magasin des imprevus.
fn chemin(ctx: &Contexte) -> PathBuf {
    engagement::imprevus::dossier(&ctx.racine).join("obligations.json")
}

/// Ce que le fichier de suivi dit de lui-meme.
const QUOI_DU_SUIVI: &str = "Ce que la compagnie a dit des obligations de ses arrets de travail : le jour ou elle a connu l'arret ou l'accident, la declaration d'accident du travail faite et l'attestation de salaire faite (hors DSN, le deuil d'enfant). Ecrit par les routes `arret-enregistrer` (avec `connu`), `arret-connaissance`, `accident-declare` et `attestation-declare` (`atelier/sources/moteur/src/obligations.rs`) ; les arrets eux-memes sont dans `AAAA-MM.json`.";

/// `imprevus/obligations.json` : ce qu'il est, et une fiche par arret dont la compagnie a dit quelque chose.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FichierDuSuivi {
    #[serde(rename = "quoi")]
    _quoi: String,
    arrets: Vec<FicheDeSuivi>,
}

/// La fiche de suivi d'un arret (la cle du salarie et le dernier jour travaille le designent) : le jour ou la compagnie a
/// connu l'arret, l'accident, et les obligations hors DSN qu'elle dit faites.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FicheDeSuivi {
    salarie: IdSalarie,
    dernier_jour_travaille: Jour,
    #[serde(skip_serializing_if = "Option::is_none")]
    connaissance_arret: Option<ConnaissanceSaisie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    connaissance_accident: Option<ConnaissanceSaisie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accident_declare: Option<ObligationFaite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attestation_salaire: Option<ObligationFaite>,
}

impl FicheDeSuivi {
    /// Une fiche qui ne dit plus rien s'en va.
    fn dit_quelque_chose(&self) -> bool {
        self.connaissance_arret.is_some() || self.connaissance_accident.is_some() || self.accident_declare.is_some() || self.attestation_salaire.is_some()
    }

    /// Ce qu'elle dit.
    fn dit(&self) -> CeQueDitLaCompagnie<'_> {
        CeQueDitLaCompagnie {
            connaissance_arret: self.connaissance_arret.as_ref(),
            connaissance_accident: self.connaissance_accident.as_ref(),
            accident_declare: self.accident_declare.as_ref(),
            attestation_salaire: self.attestation_salaire.as_ref(),
        }
    }
}

/// CE QUE LA COMPAGNIE A DIT D'UN ARRET : sa fiche de suivi, ou ce que la boite de saisie tape avant qu'il s'ecrive
/// (`arret_obligations`). Rien de dit : tout est vide.
#[derive(Clone, Copy)]
struct CeQueDitLaCompagnie<'a> {
    connaissance_arret: Option<&'a ConnaissanceSaisie>,
    connaissance_accident: Option<&'a ConnaissanceSaisie>,
    accident_declare: Option<&'a ObligationFaite>,
    attestation_salaire: Option<&'a ObligationFaite>,
}

impl CeQueDitLaCompagnie<'_> {
    /// La compagnie n'a rien dit de l'arret.
    fn rien() -> CeQueDitLaCompagnie<'static> {
        CeQueDitLaCompagnie { connaissance_arret: None, connaissance_accident: None, accident_declare: None, attestation_salaire: None }
    }

    fn connaissance(&self, de: DeQuoi) -> Option<&ConnaissanceSaisie> {
        match de {
            DeQuoi::Arret => self.connaissance_arret,
            DeQuoi::Accident => self.connaissance_accident,
        }
    }
}

/// Le jour (et l'heure) ou la compagnie a connu l'arret ou l'accident, et quand elle l'a dit.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(try_from = "ConnaissanceEcrite", into = "ConnaissanceEcrite")]
pub(crate) struct ConnaissanceSaisie {
    quand: InstantOuJour,
    saisi_le: Moment,
}

/// `ConnaissanceSaisie` telle que la fiche de suivi l'ecrit : le jour et l'heure en deux champs
/// (`socle::paris::ecrit::jour_et_heure`).
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ConnaissanceEcrite {
    jour: Jour,
    heure: Option<HeureDuJour>,
    #[serde(with = "socle::paris::ecrit::saisie")]
    saisi_le: Moment,
}

impl TryFrom<ConnaissanceEcrite> for ConnaissanceSaisie {
    type Error = String;
    fn try_from(c: ConnaissanceEcrite) -> Result<ConnaissanceSaisie, String> {
        Ok(ConnaissanceSaisie { quand: quand_ecrit(c.jour, c.heure)?, saisi_le: c.saisi_le })
    }
}

impl From<ConnaissanceSaisie> for ConnaissanceEcrite {
    fn from(c: ConnaissanceSaisie) -> ConnaissanceEcrite {
        let (jour, heure) = jour_et_heure::champs(c.quand);
        ConnaissanceEcrite { jour, heure, saisi_le: c.saisi_le }
    }
}

/// Le jour et l'heure que la fiche de suivi ecrit, ensemble ; une heure qui n'existe pas a Paris ce jour-la ne se lit pas.
fn quand_ecrit(jour: Jour, heure: Option<HeureDuJour>) -> Result<InstantOuJour, String> {
    jour_et_heure::quand(jour, heure).ok_or_else(|| format!("le {}, cette heure n'existe pas à Paris (le passage à l'heure d'été la saute)", jour.jj_mm_aaaa()))
}

/// Ce que la compagnie a connu : l'arret, ou l'accident.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DeQuoi {
    Arret,
    Accident,
}

impl socle::liste::ListeFermee for DeQuoi {
    const TOUTES: &'static [DeQuoi] = &[DeQuoi::Arret, DeQuoi::Accident];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            DeQuoi::Arret => "L'arrêt",
            DeQuoi::Accident => "L'accident",
        })
    }
}

/// Les fiches de suivi, par (cle du salarie, dernier jour travaille).
pub struct Suivi {
    fiches: Vec<FicheDeSuivi>,
}

impl Suivi {
    /// `imprevus/obligations.json`, lu par sa forme ; aucune fiche s'il n'existe pas.
    pub fn lire(ctx: &Contexte) -> R<Suivi> {
        let p = chemin(ctx);
        if !p.exists() {
            return Ok(Suivi { fiches: Vec::new() });
        }
        let f: FichierDuSuivi = socle::forme::lire_fichier(&p, "Le fichier des obligations des imprévus (imprevus/obligations.json) ne se lit pas.").map_err(|m| m.reclasser(Classe::Illisible))?;
        Ok(Suivi { fiches: f.arrets })
    }

    /// La fiche de l'arret, si la compagnie en a dit quelque chose.
    fn de(&self, salarie: &IdSalarie, dernier_jour: Jour) -> CeQueDitLaCompagnie<'_> {
        match self.fiches.iter().find(|f| f.salarie == *salarie && f.dernier_jour_travaille == dernier_jour) {
            Some(f) => f.dit(),
            None => CeQueDitLaCompagnie::rien(),
        }
    }

    /// Change la fiche de l'arret (`changer`), puis ecrit le fichier ; une fiche qui ne dit plus rien s'en va.
    fn ecrire(&mut self, ctx: &Contexte, salarie: &IdSalarie, dernier_jour: Jour, changer: impl FnOnce(&mut FicheDeSuivi)) -> R<()> {
        let i = match self.fiches.iter().position(|f| f.salarie == *salarie && f.dernier_jour_travaille == dernier_jour) {
            Some(i) => i,
            None => {
                self.fiches.push(FicheDeSuivi {
                    salarie: salarie.clone(),
                    dernier_jour_travaille: dernier_jour,
                    connaissance_arret: None,
                    connaissance_accident: None,
                    accident_declare: None,
                    attestation_salaire: None,
                });
                self.fiches.len() - 1
            }
        };
        changer(&mut self.fiches[i]);
        self.fiches.retain(FicheDeSuivi::dit_quelque_chose);
        let doc = FichierDuSuivi { _quoi: QUOI_DU_SUIVI.to_string(), arrets: std::mem::take(&mut self.fiches) };
        let ecrit = socle::ecriture::ecrire_json(&chemin(ctx), &doc, 2).map_err(|m| m.reclasser(Classe::Disque));
        self.fiches = doc.arrets;
        ecrit
    }
}

// ---------------------------------------------------------- une obligation

/// Le point de depart d'un delai : le jour, l'heure s'il y en a une, ce que c'est, et s'il est saisi ou presume.
struct Depart {
    /// Le jour, a l'heure dite s'il y en a une.
    quand: InstantOuJour,
    quoi: String,
    presume: Option<String>,
}

/// Le point de depart d'un delai, tel que l'obligation le rend : le jour et l'heure en deux champs
/// (`socle::paris::ecrit::jour_et_heure`).
#[derive(Debug, Clone, Serialize)]
#[serde(into = "DepartEcrit")]
pub struct DepartDit {
    quand: InstantOuJour,
    quoi: String,
    saisi: bool,
    presume: Option<String>,
}

/// `DepartDit` tel qu'il s'ecrit.
#[derive(Serialize)]
struct DepartEcrit {
    jour: Jour,
    heure: Option<HeureDuJour>,
    quoi: String,
    saisi: bool,
    presume: Option<String>,
}

impl From<DepartDit> for DepartEcrit {
    fn from(d: DepartDit) -> DepartEcrit {
        let (jour, heure) = jour_et_heure::champs(d.quand);
        DepartEcrit { jour, heure, quoi: d.quoi, saisi: d.saisi, presume: d.presume }
    }
}

impl Depart {
    /// Un depart d'un jour, sans heure.
    fn du_jour(jour: Jour, quoi: &str, presume: Option<String>) -> Depart {
        Depart { quand: InstantOuJour::Jour(jour), quoi: quoi.into(), presume }
    }

    fn jour(&self) -> Jour {
        self.quand.jour()
    }

    fn dit(&self) -> DepartDit {
        DepartDit { quand: self.quand, quoi: self.quoi.clone(), saisi: self.presume.is_none(), presume: self.presume.clone() }
    }
}

/// Ce qui est fait : le jour, comment, et ce que l'obligation en rend.
struct Fait {
    le: Jour,
    comment: String,
    dit: FaitDit,
}

/// Ce qui est fait, tel que l'obligation le rend : un depot que le journal porte, ou ce que la compagnie a dit fait (la
/// fiche de suivi).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum FaitDit {
    Depose(DepotFait),
    Dit(ObligationFaite),
}

/// Un depot du journal qui fait une obligation : quand, son fichier, son ordre ou son flux, et le jour.
#[derive(Debug, Clone, Serialize)]
pub struct DepotFait {
    quand: InstantOuJour,
    #[serde(skip_serializing_if = "Option::is_none")]
    fichier: Option<NomDeFichier>,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "droit::natures::en_nombre::option::serialize")]
    ordre: Option<NumeroDOrdre>,
    #[serde(skip_serializing_if = "Option::is_none")]
    flux: Option<envois::retours::IdDeFlux>,
    comment: &'static str,
    le: Jour,
}

impl FaitDit {
    pub fn le(&self) -> Jour {
        match self {
            FaitDit::Depose(d) => d.le,
            FaitDit::Dit(o) => o.quand.jour(),
        }
    }
}

/// Le jour ou la compagnie l'a su, la ou le delai en court : ce que la page demande (`arret-connaissance`, `de`), et le
/// jour et l'heure que la page met dans ses cases sans ecraser une saisie : ceux qui sont dits ; pour l'accident, ceux
/// dont les 48 heures partent -- le jour de l'accident tant que la connaissance n'est pas dite, minuit (`HEURE_DE_CONNAISSANCE_PRESUMEE`)
/// tant que l'heure ne l'est pas, et alors la phrase qui dit de la verifier (`heure_dite`).
#[derive(Debug, Clone, Serialize)]
#[serde(into = "ConnaissanceDemandeeEcrite")]
pub struct ConnaissanceDemandee {
    pub de: &'static str,
    titre: &'static str,
    /// Le jour, et l'heure ; ecrits en deux champs (`socle::paris::ecrit::jour_et_heure`).
    quand: Option<InstantOuJour>,
    heure_dite: Option<&'static str>,
}

/// `ConnaissanceDemandee` telle qu'elle s'ecrit.
#[derive(Serialize)]
struct ConnaissanceDemandeeEcrite {
    de: &'static str,
    titre: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    jour: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    heure: Option<HeureDuJour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    heure_dite: Option<&'static str>,
}

impl From<ConnaissanceDemandee> for ConnaissanceDemandeeEcrite {
    fn from(c: ConnaissanceDemandee) -> ConnaissanceDemandeeEcrite {
        let (jour, heure) = match c.quand.map(jour_et_heure::champs) {
            Some((j, h)) => (Some(j), h),
            None => (None, None),
        };
        ConnaissanceDemandeeEcrite { de: c.de, titre: c.titre, jour, heure, heure_dite: c.heure_dite }
    }
}

/// Une suite de la declaration d'accident (les reserves, la feuille d'accident) : ce qu'elle est, son texte, jusqu'a
/// quand, et sa phrase.
#[derive(Debug, Clone, Serialize)]
pub struct Suite {
    cle: &'static str,
    libelle: String,
    texte: TexteDepose,
    #[serde(skip_serializing_if = "Option::is_none")]
    inference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jusqu_au: Option<Jour>,
    phrase: String,
}

/// UNE OBLIGATION, comptee au jour dit : ce qu'elle est (libelle, d'ou elle nait, qui, ou, a qui, ses textes, ses
/// exceptions, ses inferences, ce qu'il faut avoir), son delai et son point de depart, sa date butoir, ou on en est (etat,
/// si elle est due, sa pastille, ce qui est fait), sa phrase, et ce que l'ecran en dit (`butoir_dit`, `delai_dit`,
/// `connaissance`).
#[derive(Debug, Clone, Serialize)]
pub struct Obligation {
    pub cle: CleDObligation,
    pub libelle: String,
    nait_de: String,
    qui: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ou: Option<Ou>,
    destinataire: String,
    textes: Vec<TexteDepose>,
    exceptions: Vec<String>,
    inferences: Vec<String>,
    a_avoir: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subrogation: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    echeance_dsn: Option<declarations::echeance_dsn::EcheanceDite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suites: Option<Vec<Suite>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delai: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    depart: Option<DepartDit>,
    /// L'instant ou le delai expire, ou le jour butoir seul ; ecrit en deux champs, `butoir` et `butoir_heure`
    /// (`butoir_ecrit`).
    #[serde(flatten, serialize_with = "butoir_ecrit")]
    pub butoir: Option<InstantOuJour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dans_les_temps: Option<bool>,
    pub etat: EtatDObligation,
    pub du: bool,
    pub pastille: Pastille,
    priorite: u8,
    pub fait: Option<FaitDit>,
    pub phrase: String,
    pub butoir_dit: Option<String>,
    delai_dit: Option<String>,
    pub connaissance: Option<ConnaissanceDemandee>,
}

/// UNE OBLIGATION TELLE QUE SA LIGNE LA MONTRE, dans « Ce qui est dû » ou un rappel : ce qu'il faut faire (`libelle`),
/// sa pastille, sa date butoir (`butoir`, `butoir_dit`), et son « pourquoi » (le mot qui le deplie, `phrase`, `delai_dit`,
/// le point de depart presume, a qui, les textes). Le reste de ce que le calcul en sait (d'ou elle nait, ses exceptions, ses inferences, ce
/// qu'il faut avoir, ses suites) ne se montre pas sur la ligne : `arret-obligations` le rend, a qui le demande.
#[derive(Serialize)]
struct LigneDObligation<'a> {
    cle: CleDObligation,
    libelle: &'a str,
    pastille: &'a Pastille,
    butoir: Option<Jour>,
    butoir_dit: Option<&'a str>,
    pourquoi: &'static str,
    phrase: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    delai_dit: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presume: Option<PresumeDit<'a>>,
    destinataire: &'a str,
    textes: &'a [TexteDepose],
}

/// LE POINT DE DEPART PRESUME D'UN DELAI, tel que le « pourquoi » d'une obligation le montre : son titre, et ce qu'il est.
#[derive(Serialize)]
struct PresumeDit<'a> {
    titre: &'static str,
    phrase: &'a str,
}

/// Une obligation ecrite telle que sa ligne la montre (`LigneDObligation`).
pub(crate) fn ecrite_en_ligne<S: serde::Serializer>(o: &Obligation, s: S) -> Result<S::Ok, S::Error> {
    o.en_ligne().serialize(s)
}

impl Obligation {
    /// SON « POURQUOI », replie sous ce qui est du (`de` : ce qu'elle est, et pour qui) : sa phrase et son delai, son point
    /// de depart presume, a qui, les textes qui la fondent.
    pub(crate) fn pourquoi_replie(&self, de: &str) -> crate::ecran::Depliant {
        use crate::ecran::{Depliant, LigneDuDepliant};
        let l = self.en_ligne();
        let mut lignes = vec![LigneDuDepliant { titre: None, dit: std::iter::once(l.phrase.to_string()).chain(l.delai_dit.map(str::to_string)).collect() }];
        if let Some(p) = l.presume {
            lignes.push(LigneDuDepliant { titre: Some(p.titre.to_string()), dit: vec![p.phrase.to_string()] });
        }
        if !self.destinataire.is_empty() {
            lignes.push(LigneDuDepliant { titre: None, dit: vec![self.destinataire.clone()] });
        }
        if !self.textes.is_empty() {
            lignes.push(LigneDuDepliant { titre: None, dit: self.textes.iter().map(|t| t.en_ligne()).collect() });
        }
        Depliant::de(format!("Pourquoi : {}", de), lignes)
    }

    /// Elle, telle que sa ligne la montre.
    fn en_ligne(&self) -> LigneDObligation<'_> {
        LigneDObligation {
            cle: self.cle,
            libelle: &self.libelle,
            pastille: &self.pastille,
            butoir: self.jour_butoir(),
            butoir_dit: self.butoir_dit.as_deref(),
            pourquoi: "pourquoi",
            phrase: &self.phrase,
            delai_dit: self.delai_dit.as_deref(),
            presume: self.depart.as_ref().and_then(|d| d.presume.as_deref()).map(|phrase| PresumeDit { titre: "Point de départ présumé", phrase }),
            destinataire: &self.destinataire,
            textes: &self.textes,
        }
    }

    /// L'obligation `cle` telle que la base la dit, avant d'etre comptee : son delai ne se compte pas encore.
    fn squelette(cle: CleDObligation, o: &DeBase) -> Obligation {
        let mut ob = Obligation {
            cle,
            libelle: o.libelle.clone(),
            nait_de: o.nait_de.clone(),
            qui: o.qui.clone(),
            ou: o.ou.clone(),
            destinataire: o.destinataire.clone(),
            textes: o.textes.clone(),
            exceptions: o.exceptions.clone(),
            inferences: o.inferences.clone(),
            a_avoir: o.a_avoir.clone(),
            subrogation: None,
            echeance_dsn: None,
            suites: None,
            delai: None,
            depart: None,
            butoir: None,
            dans_les_temps: None,
            etat: EtatDObligation::Indetermine,
            du: false,
            pastille: Pastille::de(socle::ecran::EtatDEcran::AFaire, ""),
            priorite: 1,
            fait: None,
            phrase: String::new(),
            butoir_dit: None,
            delai_dit: None,
            connaissance: None,
        };
        ob.poser_l_etat(EtatDObligation::Indetermine);
        ob
    }

    /// Ce que l'ecran dit d'une obligation dans l'etat `etat` : est-elle DUE par la compagnie (en retard, a faire, un
    /// delai qui ne se compte pas encore faute d'un fait), et sa pastille (`routes::pastille`).
    fn poser_l_etat(&mut self, etat: EtatDObligation) {
        use socle::ecran::EtatDEcran;
        let (du, couleur, mots) = match etat {
            EtatDObligation::EnRetard => (true, EtatDEcran::EnRetard, "en retard"),
            EtatDObligation::AFaire => (true, EtatDEcran::AFaire, "à faire"),
            EtatDObligation::Indetermine => (true, EtatDEcran::AFaire, "délai à préciser"),
            EtatDObligation::Fait => (false, EtatDEcran::Fait, "fait"),
            EtatDObligation::AVenir => (false, EtatDEcran::Information, "à venir"),
            EtatDObligation::ALaChargeDuSalarie => (false, EtatDEcran::Information, "à la charge du salarié"),
        };
        self.etat = etat;
        self.du = du;
        self.pastille = Pastille::de(couleur, mots);
        // Le plus presse d'abord, la ou on le montre : ce qui est en retard, puis le reste (par date butoir).
        self.priorite = if etat == EtatDObligation::EnRetard { 0 } else { 1 };
    }

    /// Une obligation dont le delai ne se compte pas : pourquoi.
    fn indeterminee(mut self, pourquoi: &str) -> Obligation {
        self.poser_l_etat(EtatDObligation::Indetermine);
        self.phrase = pourquoi.to_string();
        self
    }

    /// Pose l'etat, la date butoir et la phrase d'une obligation dont on connait le depart et la butoir.
    fn conclure(&mut self, aujourdhui: Jour, depart: Option<&Depart>, fin: InstantOuJour, delai: &str, fait: Option<Fait>) -> R<()> {
        let butoir = jour_et_heure::jour_limite(fin);
        let quand_butoir = match jour_et_heure::heure(fin) {
            Some(HeureDuJour::MINUIT) => format!("le {}, jusqu'à minuit", lisible(&butoir)),
            Some(h) => format!("le {} {}", lisible(&butoir), h.dite()),
            None => format!("le {}", lisible(&butoir)),
        };
        self.delai = Some(delai.to_string());
        if let Some(d) = depart {
            self.depart = Some(d.dit());
        }
        self.butoir = Some(fin);
        let (etat, phrase) = match &fait {
            Some(f) => {
                let dans_les_temps = f.le <= butoir;
                self.dans_les_temps = Some(dans_les_temps);
                (
                    EtatDObligation::Fait,
                    format!(
                        "Fait le {} ({}){}.",
                        f.le.jj_mm_aaaa(),
                        f.comment,
                        if dans_les_temps { String::new() } else { format!(", après la date butoir du {}", butoir.jj_mm_aaaa()) }
                    ),
                )
            }
            None if depart.is_some_and(|d| d.jour() > aujourdhui) => (EtatDObligation::AVenir, format!("À venir : {}, soit au plus tard {}.", delai, quand_butoir)),
            None if butoir == aujourdhui => (EtatDObligation::AFaire, format!("À faire au plus tard {} : c'est aujourd'hui.", quand_butoir)),
            None if butoir > aujourdhui => (
                EtatDObligation::AFaire,
                format!("À faire au plus tard {} : il reste {}.", quand_butoir, socle::date::Duree::ecoulee(&aujourdhui, &butoir)),
            ),
            None => (
                EtatDObligation::EnRetard,
                format!("En retard de {} : c'était à faire au plus tard {}.", socle::date::Duree::ecoulee(&butoir, &aujourdhui), quand_butoir),
            ),
        };
        self.poser_l_etat(etat);
        self.fait = fait.map(|f| f.dit);
        self.phrase = phrase;
        Ok(())
    }

    /// La date butoir telle que l'ecran la lit (`butoir_dit`, `butoir_en_clair`) ; absente sans butoir. Et le delai et
    /// son point de depart, en une phrase (`delai_dit`).
    fn dire_le_butoir(mut self) -> R<Obligation> {
        self.butoir_dit = self.butoir_en_clair();
        self.delai_dit = self.delai_en_clair();
        // LE JOUR OU LA COMPAGNIE L'A SU se dit la ou le delai en court (`arret-connaissance`) : l'accident, et le
        // signalement d'un arret sans subrogation -- subroge, il court du mois de l'arret.
        let connaissance = match self.cle {
            CleDObligation::SignalementArret => Some(("arret", "Connaissance de l'arrêt")),
            CleDObligation::DeclarationAccident => Some(("accident", "Connaissance de l'accident")),
            _ => None,
        };
        self.connaissance = match (connaissance, &self.depart) {
            (Some((de, titre)), Some(depart)) if self.subrogation != Some(true) => {
                let accident = self.cle == CleDObligation::DeclarationAccident;
                let sans_heure = matches!(depart.quand, InstantOuJour::Jour(_));
                let quand = match (accident, depart.quand) {
                    // L'heure que la compagnie n'a pas dite se pre-remplit a minuit (`HEURE_DE_CONNAISSANCE_PRESUMEE`), a verifier.
                    (true, InstantOuJour::Jour(j)) => Some(jour_et_heure::a_la_minute(j, HEURE_DE_CONNAISSANCE_PRESUMEE).ok_or_else(|| {
                        erreur(Classe::DefautDuLogiciel, socle::cite!("Défaut du logiciel : minuit du {} n'est pas une heure de Paris.", j.jj_mm_aaaa()))
                    })?),
                    (true, q) => Some(q),
                    (false, q) => depart.saisi.then_some(q),
                };
                let heure_dite = (accident && sans_heure).then_some(HEURE_A_VERIFIER);
                Some(ConnaissanceDemandee { de, titre, quand, heure_dite })
            }
            _ => None,
        };
        Ok(self)
    }

    /// « au plus tard le 16/10/2026 à 10:00 » : la date butoir (`butoir`, `butoir_heure`), telle que l'ecran la dit ;
    /// `None` sans butoir.
    pub(crate) fn butoir_en_clair(&self) -> Option<String> {
        let fin = self.butoir?;
        let jour = jour_et_heure::jour_limite(fin);
        // Jusqu'a minuit, le jour se dit seul ; une heure s'ecrit `HH:MM`.
        let heure = match jour_et_heure::heure(fin) {
            Some(HeureDuJour::MINUIT) | None => String::new(),
            Some(h) => format!(" à {}", h),
        };
        Some(format!("au plus tard le {}{}", jour.jj_mm_aaaa(), heure))
    }

    /// Le jour butoir : le dernier jour ou elle se fait (`jour_et_heure::jour_limite`) ; aucun sans butoir.
    pub(crate) fn jour_butoir(&self) -> Option<Jour> {
        self.butoir.map(jour_et_heure::jour_limite)
    }

    /// SON RANG PARMI CE QUI EST DU, en texte qui se range : le plus presse d'abord (`priorite` : en retard, puis le
    /// reste), puis par date butoir ; une obligation sans butoir apres celles qui en ont une. Une carte a corriger passe
    /// devant (`imprevus::RANG_D_UNE_CARTE_A_CORRIGER`).
    pub(crate) fn rang(&self) -> String {
        let butoir = match self.jour_butoir() {
            Some(j) => j.iso(),
            None => "9".to_string(),
        };
        format!("1{}{}", self.priorite, butoir)
    }

    /// LE GESTE QUI LA DIT FAITE, pour une obligation HORS DSN qu'une route retient faite (la declaration d'accident,
    /// `accident-declare` ; l'attestation de salaire, `attestation-declare`) : ou la faire, ce qu'il faut avoir, et ses
    /// cases (le jour, le lieu parmi les siens, la reference), remplies de ce qui en est deja dit. Aucun pour une autre.
    pub(crate) fn geste_qui_la_dit_faite(&self, salarie: &IdSalarie, dernier_jour: Jour) -> R<Option<GesteDEcheance>> {
        let route = match self.cle {
            CleDObligation::DeclarationAccident => Route::AccidentDeclare,
            CleDObligation::AttestationSalaire => Route::AttestationDeclare,
            _ => return Ok(None),
        };
        let Some(Ou::Lieux(lieux)) = &self.ou else { return Ok(None) };
        let fait = match &self.fait {
            Some(FaitDit::Dit(f)) => Some(f),
            _ => None,
        };
        let valeurs = ValeursDeLEcheance {
            le: fait.map(|f| f.quand.jour()),
            depot: fait.map(|f| f.depot),
            reference: fait.and_then(|f| f.reference.clone()),
            ..ValeursDeLEcheance::default()
        };
        let choix = ChoixDeLEcheance { depot: Some(lieux.iter().map(|l| crate::ouverture::Choix::de(l.code, &l.court).disant(Some(l.libelle.clone()))).collect()), ..ChoixDeLEcheance::default() };
        let mut phrases = Vec::new();
        let quand = [self.butoir_dit.clone(), Some(self.destinataire.clone()).filter(|d| !d.is_empty())].into_iter().flatten().collect::<Vec<_>>();
        if !quand.is_empty() {
            phrases.push(quand.join(" — "));
        }
        phrases.push(crate::ouverture::aide("hors_dsn")?.to_string());
        if !self.a_avoir.is_empty() {
            phrases.push(format!("Pièces à avoir : {}.", self.a_avoir.join(" ; ")));
        }
        let charge = crate::etapes::ChargeObligationDArret { salarie: salarie.clone(), dernier_jour };
        let cases = vec![cle!(ChargeFaite, le), cle!(ChargeFaite, depot), cle!(ChargeFaite, reference)];
        Ok(Some(GesteDeRoute::avec_cases(route, charge.into(), NOTER_FAITE, cases, valeurs, choix).disant(phrases)))
    }

    /// LE GESTE QUI DIT LE JOUR OU LA COMPAGNIE L'A SU, la ou le delai en court (`connaissance`) : sa boite dit le point
    /// de depart presume et l'heure a verifier ; ses cases (le jour, l'heure) ne montrent que ce qui est deja dit (une
    /// case laissee vide ne part pas : le moteur garde sa presomption). Aucun la ou rien ne se demande.
    pub(crate) fn geste_de_la_connaissance(&self, salarie: &IdSalarie, dernier_jour: Jour) -> Option<GesteDEcheance> {
        let c = self.connaissance.as_ref()?;
        let de = match self.cle {
            CleDObligation::DeclarationAccident => DeQuoi::Accident,
            _ => DeQuoi::Arret,
        };
        let dit = self.depart.as_ref().filter(|d| d.saisi).map(|d| jour_et_heure::champs(d.quand));
        let valeurs = ValeursDeLEcheance { jour: dit.map(|(j, _)| j), heure: dit.and_then(|(_, h)| h), ..ValeursDeLEcheance::default() };
        let charge = ChargeConnaissance { salarie: salarie.clone().into(), dernier_jour, de, jour: None, heure: None };
        let cases = vec![cle!(ChargeConnaissance, jour), cle!(ChargeConnaissance, heure)];
        let mut geste = GesteDeRoute::avec_cases(Route::ArretConnaissance, charge.into(), CONNU_LE, cases, valeurs, ChoixDeLEcheance::default()).disant(vec![c.titre.to_string()]);
        // Ce que le moteur presume du jour, et l'heure a verifier : dans le « i » de leur case.
        if let Some(presume) = self.depart.as_ref().and_then(|d| d.presume.as_ref()) {
            geste = geste.disant_de(cle!(ChargeConnaissance, jour), format!("Point de départ présumé : {}", presume));
        }
        if let Some(h) = c.heure_dite {
            geste = geste.disant_de(cle!(ChargeConnaissance, heure), h.to_string());
        }
        Some(geste)
    }

    /// « Dans les 48 heures — à compter de la connaissance de l'arrêt, le 02/11/2026. » : le delai et son point de
    /// depart, tels que l'ecran les dit ; `None` sans delai.
    fn delai_en_clair(&self) -> Option<String> {
        let d = self.delai.as_deref().map(str::trim).filter(|d| !d.is_empty())?;
        let mut p: String = d.chars().take(1).flat_map(char::to_uppercase).chain(d.chars().skip(1)).collect();
        if let Some(dep) = self.depart.as_ref().filter(|dep| !dep.quoi.is_empty()) {
            // « à compter du jour », « de la reprise » : la preposition prend l'article du point de depart.
            let quoi = match dep.quoi.strip_prefix("le ") {
                Some(r) => format!("du {}", r),
                None => format!("de {}", dep.quoi),
            };
            p.push_str(&format!(" — à compter {}", quoi));
            p.push_str(&format!(", le {}", dep.quand.jour().jj_mm_aaaa()));
        }
        p.push('.');
        Some(p)
    }
}


/// CE QUI EST PARTI D'UN ARRET, tel que le journal des envois le porte : un signalement (04, 05) ou une DSN mensuelle
/// (01) qui l'a reporte -- sa nature, son type, son ordre, le mois de la DSN, son fichier, quand.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct EnvoiDeLArret {
    #[serde(rename = "nature")]
    pub nature_declaration: NatureDeLaDeclaration,
    #[serde(rename = "type")]
    pub type_declaration: Option<TypeDeLaDeclaration>,
    #[serde(serialize_with = "droit::natures::en_nombre::option::serialize")]
    ordre: Option<NumeroDOrdre>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mois: Option<socle::mois::Mois>,
    fichier: Option<CheminRelatif>,
    pub quand: InstantOuJour,
}

/// L'ordre d'une heure du journal et d'une heure de saisie, toutes deux l'heure de Paris (`socle::paris`) : un instant
/// du journal se compare a la seconde ; un jour seul (un bilan repris qui ne dit pas son heure) ne vient apres la saisie
/// que s'il est d'un jour suivant.
fn ordre(quand: InstantOuJour, saisi: Moment) -> std::cmp::Ordering {
    match quand {
        InstantOuJour::Instant(i) => i.cmp(&saisi),
        InstantOuJour::Jour(j) if j > saisi.jour_de_paris() => std::cmp::Ordering::Greater,
        InstantOuJour::Jour(_) => std::cmp::Ordering::Less,
    }
}

/// Le premier envoi de cette nature parti pour l'arret (`ce_qui_est_parti`).
fn envoi(envois: &[EnvoiDeLArret], nature: NatureDeLaDeclaration) -> Option<Fait> {
    let e = envois.iter().filter(|e| e.nature_declaration == nature).min_by(|a, b| a.quand.cmp(&b.quand))?;
    let le = e.quand.jour();
    Some(Fait {
        le,
        comment: "déposé sur net-entreprises ; le bilan dit s'il est accepté".into(),
        dit: FaitDit::Depose(DepotFait { quand: e.quand, fichier: e.fichier.as_ref().map(CheminRelatif::nom), ordre: e.ordre, flux: None, comment: "depot", le }),
    })
}

/// LE SIGNALEMENT RECTIFICATIF EST-IL DU ? Quand un avis de prolongation (`prolongations`, `crate::imprevus::arret_prolonger`)
/// a change la fin de subrogation APRES le premier depot du signalement d'arret (04) : la subrogation partie etait
/// « insuffisante », et « l'employeur doit alors transmettre un nouveau signalement de nature " arret de travail " de type
/// annule et remplace, dans lequel une nouvelle date de fin de subrogation sera renseignee » (fiche net-entreprises 1983,
/// `atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche1983-prolongation-arret-dates-de-subrogation-20250322.txt`,
/// l. 37). Le depart : le jour ou la derniere de ces prolongations a ete sue (`le`). Fait : un signalement d'arret de type
/// 03 (annule et remplace) depose apres sa saisie. L'ordre se lit sur les heures de saisie et de depot, toutes deux a
/// l'horloge (`saisi_le`, `quand`).
fn rectificatif_du(prolongations: &[Prolongation], envois: &[EnvoiDeLArret]) -> Option<(Depart, Option<Fait>)> {
    let signalements: Vec<&EnvoiDeLArret> = envois.iter().filter(|e| e.nature_declaration == NatureDeLaDeclaration::SignalementArret).collect();
    let premier = signalements.iter().map(|e| e.quand).min()?;
    let p = prolongations.iter().filter(|p| p.periode_de_subrogation != p.periode_de_subrogation_avant && ordre(premier, p.saisi_le).is_lt()).last()?;
    let depart = Depart::du_jour(p.le, "le jour où la prolongation de la subrogation a été saisie", None);
    let rectificatif = signalements
        .iter()
        .filter(|e| e.type_declaration == Some(TypeDeLaDeclaration::AnnuleEtRemplace) && ordre(e.quand, p.saisi_le).is_ge())
        .map(|e| e.quand)
        .min();
    let fait = match rectificatif {
        Some(quand) => {
            let le = quand.jour();
            Some(Fait {
                le,
                comment: "annule et remplace déposé sur net-entreprises ; le bilan dit s'il est accepté".into(),
                dit: FaitDit::Depose(DepotFait { quand, fichier: None, ordre: None, flux: None, comment: "depot", le }),
            })
        }
        None => None,
    };
    Some((depart, fait))
}

/// Ce que la compagnie a dit fait d'une obligation hors DSN (`accident_declare`, `attestation_salaire` de sa fiche de
/// suivi) : le jour, et ou (le libelle court du code de `o.ou` ; un code que la base ne nomme plus, tel quel).
fn dit_fait(faite: Option<&ObligationFaite>, o: &DeBase) -> Option<Fait> {
    let f = faite?;
    let libelle = match o.lieux().iter().find(|x| x.code == f.depot) {
        Some(x) => x.court.clone(),
        None => f.depot.texte().to_string(),
    };
    Some(Fait { le: f.quand.jour(), comment: format!("dit par la compagnie : {}", libelle), dit: FaitDit::Dit(f.clone()) })
}

/// Un signalement DSN (04 ou 05) : cinq jours ouvres sans subrogation, avec la mensuelle du mois avec.
fn signalement_dsn(
    ctx: &Contexte,
    aujourdhui: Jour,
    cle: CleDObligation,
    o: &DeBase,
    subrogation: Option<droit::arrets::SubrogationDeLArret>,
    depart: Depart,
    evenement: Jour,
    fait: Option<Fait>,
) -> R<Obligation> {
    let mut m = Obligation::squelette(cle, o);
    let Some(subrogation) = subrogation else {
        return Ok(m.indeterminee(
            "La subrogation de cet arrêt n'est pas dite : c'est elle qui fixe le délai (cinq jours ouvrés sans subrogation, avec la DSN du mois avec ; CSS R. 133-14, II).",
        ));
    };
    m.subrogation = Some(subrogation == droit::arrets::SubrogationDeLArret::Oui);
    match subrogation {
        droit::arrets::SubrogationDeLArret::Oui => {
            let dit = &o.delai_de(&o.delai_avec_subrogation, "delai_avec_subrogation")?.dit;
            // AVEC LA MENSUELLE, la date butoir est l'echeance de la DSN mensuelle du mois de l'evenement (R. 133-14, II,
            // premier alinea), telle que `echeance_dsn` la donne : reportee au jour ouvre suivant un samedi, un dimanche ou
            // un ferie (R. 133-14, I), a midi (cahier technique § 1.4.2). INFERENCE : le report de la mensuelle vaut pour le
            // signalement qui part avec elle (le texte du report parle de « la declaration sociale nominative » sans
            // distinguer).
            let echeance = declarations::echeance_dsn::de_la_compagnie(ctx, evenement.mois_civil())?;
            m.echeance_dsn = Some(echeance.dite()?);
            // La connaissance ne compte pas : le delai court du mois de l'evenement.
            let ev = Depart::du_jour(evenement, "le jour de l'événement (sa DSN mensuelle est celle de son mois)", None);
            m.conclure(aujourdhui, Some(&ev), InstantOuJour::Instant(echeance.limite()?), dit, fait)?;
        }
        droit::arrets::SubrogationDeLArret::Non => {
            let d = o.delai_de(&o.delai_sans_subrogation, "delai_sans_subrogation")?;
            let fin = fin_du_delai(ctx, d, depart.quand)?;
            m.conclure(aujourdhui, Some(&depart), fin, d.dit(), fait)?;
        }
    }
    Ok(m)
}

/// La connaissance saisie de l'arret ou de l'accident, si la compagnie l'a dite.
fn connaissance(dit: CeQueDitLaCompagnie, de: DeQuoi, quoi: &str) -> Option<Depart> {
    dit.connaissance(de).map(|c| Depart { quand: c.quand, quoi: quoi.into(), presume: None })
}

// ------------------------------------------------------------- les arrets

/// CE QUI EST PARTI DE L'IMPREVU `a`, lu au journal des envois : les signalements de l'arret (une ligne `dsn` de nature
/// 04 ou 05 dont l'evenement, `mois`, est le dernier jour travaille que l'arret declare, S21.G00.60.002, et qui couvre un
/// engagement du salarie, `versions`) et les DSN mensuelles des mois qu'il traverse deposees apres sa saisie (elles le
/// reportent). Seul compte un depot reel accepte : un signalement refuse au bilan n'est pas recu (cahier technique DSN,
/// `norme-dsn/texte/chapitre-4-controles.txt` §4.2) et reste du.
///
/// Ce qui empeche de le lire (le rattachement du salarie a un etablissement que la fiche Employeur ne porte pas, un jour
/// de l'imprevu illisible...) est rendu entier (`Err`), pour se dire sur cet imprevu sans fermer la lecture des autres
/// (« Le logiciel est doux ») ; seul le disque qui refuse remonte (`socle::echec::ou_son_refus`). Une route qui ecrit et
/// en a besoin refuse de ce refus, avant d'ecrire.
pub(crate) fn ce_qui_est_parti(ctx: &Contexte, lu: &Imprevu) -> R<Result<Vec<EnvoiDeLArret>, socle::echec::Echec>> {
    socle::echec::ou_son_refus(lire_ce_qui_est_parti(ctx, lu))
}

/// Ce qui est parti de l'imprevu `lu` (`ce_qui_est_parti`), ou le premier refus de sa lecture.
fn lire_ce_qui_est_parti(ctx: &Contexte, lu: &Imprevu) -> R<Vec<EnvoiDeLArret>> {
    use engagement::imprevus::Suspend;
    let journal = envois::journal::lu(&ctx.racine).map_err(|m| m.reclasser(Classe::Disque))?;
    let (lignes, departs) = (journal.lignes, journal.departs);
    let salarie = lu.salarie();
    // Seul un arret a un dernier jour travaille et un jour declare (ses signalements).
    let dj = lu.arret().map(|a| a.dernier_jour_travaille);
    let declare_lu = lu.arret().map(engagement::imprevus::dernier_jour_declare).transpose().map_err(|m| m.reclasser(Classe::Illisible))?;
    // Les jours que la DSN porte de l'imprevu : d'un arret, ses jours declares (un arret repris avant son jour declare n'en
    // a aucun) ; d'une suspension, ses jours d'absence (bloc 65, du debut a la fin).
    let declares = match lu {
        Imprevu::Arret(a) => engagement::imprevus::jours_declares(a),
        Imprevu::Suspension(_) => engagement::imprevus::absence(lu),
    }
    .map_err(|m| m.reclasser(Classe::Illisible))?;
    let traverses: Vec<socle::mois::Mois> = match declares {
        Some(p) => p.mois(),
        None => Vec::new(),
    };
    let saisi = lu.saisi_le();
    // Le salarie, rattache a l'etablissement du contrat que l'imprevu suspend : seule la DSN mensuelle de cet
    // etablissement le declare (une DSN par etablissement, `gestes::depart`). Sa fiche ne se lit que pour une ligne
    // mensuelle qui reporte l'imprevu, d'une compagnie qui a plusieurs etablissements ce mois-la.
    // Une fiche du salarie qui ne se lit pas, ou un rattachement que la fiche Employeur ne porte pas (ce que la DSN du mois
    // refuse elle-meme), remonte avec sa classe, comme `reporte` ci-dessous.
    let mut du_contrat: Option<droit::fiche::SalarieDuContrat> = None;
    let mut de_son_etablissement = |mois: socle::mois::Mois, nic: Option<&droit::fiche::Nic>| -> R<bool> {
        let fiche = ctx.entreprise_du_mois(mois);
        if fiche.secondaires().is_empty() {
            return Ok(true);
        }
        // Une ligne qui ne nomme pas l'etablissement est celle du principal (`envois::journal::Ligne::etablissement`).
        let nic = nic.or(fiche.nic_principal()).cloned();
        let sal = match du_contrat.take() {
            Some(s) => s,
            None => engagement::imprevus::fiche_du_salarie(ctx, lu)?,
        };
        let oui = crate::gestes::depart::de_l_etablissement(&fiche, nic.as_ref(), &sal);
        du_contrat = Some(sal);
        oui
    };
    // Une DSN mensuelle a reporte l'imprevu : celle d'un mois qu'il traverse, partie apres sa saisie (a la minute ; une DSN
    // datee d'un jour seul, avant toute saisie de ce jour) ; ou la DSN suivante qui reporte l'imprevu saisi apres le depart
    // de celles de ses mois (`declarations::dsn::a_reporter`).
    let reporte = |mois: socle::mois::Mois, quand: InstantOuJour| -> R<bool> {
        if traverses.contains(&mois) {
            return Ok(match quand {
                InstantOuJour::Instant(i) => i.a_la_minute() >= saisi,
                InstantOuJour::Jour(j) => j > saisi.jour_de_paris(),
            });
        }
        declarations::dsn::a_reporter(lu, mois, &departs).map_err(|m| m.reclasser(Classe::Illisible))
    };
    let mut partis = Vec::new();
    for e in envois::journal::filtrer(&lignes, Some(documents::Acte::Dsn), None, Some(socle::mode::Mode::Reel)).filter(|l| l.accepte() && !envois::etats::refuse_par_un_retour(l)).filter_map(envois::journal::Ligne::dsn) {
        let (mois, quand) = (e.mois, e.quand());
        let d = &e.detail;
        let Some(nature) = d.nature_declaration else { continue };
        let type_declaration = d.type_declaration;
        let ordre = d.ordre;
        let du_salarie = e.versions.iter().flatten().any(|x| x.salarie == *salarie);
        let dans = |m: Mois| e.fichier.as_ref().map(|nom| documents::DossierDuMois::Sorties.chemin(m).joint(nom));
        use NatureDeLaDeclaration as N;
        match (nature, dj, mois) {
            (N::SignalementArret | N::SignalementReprise, Some(dj), _) if declare_lu.is_some() && d.evenement == declare_lu && du_salarie => {
                partis.push(EnvoiDeLArret { fichier: dans(dj.mois_civil()), nature_declaration: nature, type_declaration, ordre, mois: None, quand });
            }
            (N::Mensuelle, _, Some(mois)) if reporte(mois, quand)? && de_son_etablissement(mois, d.etablissement.as_ref())? => {
                partis.push(EnvoiDeLArret { fichier: dans(mois), nature_declaration: nature, type_declaration, ordre, mois: Some(mois), quand });
            }
            _ => {}
        }
    }
    Ok(partis)
}

/// Les obligations d'un arret (`a` : l'arret tel que `imprevus/AAAA-MM.json` le porte), dans l'ordre ou elles se font,
/// comptees au jour `aujourdhui` d'apres ce qui en est parti (`parti`, lu une fois par qui le demande :
/// `ce_qui_est_parti`).
pub(crate) fn de_l_arret(ctx: &Contexte, a: &ArretSaisi, parti: Result<&[EnvoiDeLArret], &socle::echec::Echec>, suivi: &Suivi, aujourdhui: Jour) -> R<Vec<Obligation>> {
    obligations_de(ctx, &ArretLu::de(a)?, parti, suivi.de(&a.salarie, a.dernier_jour_travaille), aujourdhui)
}

/// Les obligations de l'arret `a`, comptees aujourd'hui, ce qui en est parti lu ici (`ce_qui_est_parti`) : celles des
/// routes qui ne l'ont pas deja lu.
pub(crate) fn de_l_arret_aujourdhui(ctx: &Contexte, a: &ArretSaisi, suivi: &Suivi) -> R<Vec<Obligation>> {
    let parti = ce_qui_est_parti(ctx, &Imprevu::Arret(a.clone()))?;
    de_l_arret(ctx, a, parti.as_deref(), suivi, ctx.aujourdhui)
}

/// CE QUE LES OBLIGATIONS LISENT D'UN ARRET : chaque fait, s'il est dit. Un arret du magasin les dit tous (`de`) ; un
/// arret en cours de saisie (`arret-obligations`) seulement ceux qu'on a tapes, lisibles.
struct ArretLu<'a> {
    motif: Option<MotifDArret>,
    /// Le dernier jour travaille.
    dernier: Option<Jour>,
    /// Le premier jour d'absence (`imprevus::premier_jour`).
    debut: Option<Jour>,
    fin: Option<Jour>,
    reprise: Option<Jour>,
    subrogation: Option<droit::arrets::SubrogationDeLArret>,
    date_accident: Option<Jour>,
    prolongations: &'a [Prolongation],
}

impl<'a> ArretLu<'a> {
    /// L'arret du magasin `a`, lu ; une date qui ne se lit pas refuse (le magasin est abime).
    fn de(a: &'a ArretSaisi) -> R<ArretLu<'a>> {
        let premier = engagement::imprevus::premier_jour(&Imprevu::Arret(a.clone())).map_err(|m| m.reclasser(Classe::Illisible))?;
        Ok(ArretLu {
            motif: Some(a.motif),
            dernier: Some(a.dernier_jour_travaille),
            debut: Some(premier),
            fin: Some(a.fin_previsionnelle),
            reprise: a.reprise,
            subrogation: a.subrogation,
            date_accident: a.date_accident,
            prolongations: &a.prolongations,
        })
    }
}

/// Les obligations de l'arret `a`, sachant ce qui en est parti (`parti`) et ce que la compagnie en a dit (`fiche`). Quand
/// ce qui est parti ne se lit pas (`Err`), les signalements (d'arret, rectificatif, de reprise), dont on ne sait pas
/// s'ils sont partis, ne se disent pas : ni a faire, ni faits ; l'imprevu dit une fois pourquoi
/// (`imprevus::CeQuiEnEstParti`). Les autres se comptent.
fn obligations_de(ctx: &Contexte, a: &ArretLu, parti: Result<&[EnvoiDeLArret], &socle::echec::Echec>, fiche: CeQueDitLaCompagnie, aujourdhui: Jour) -> R<Vec<Obligation>> {
    let n = base()?.obligations;
    let mut out = Vec::new();
    // Le motif est-il de cette liste ? Un motif pas encore dit n'est d'aucune.
    let parmi = |l: &[MotifDArret]| a.motif.is_some_and(|m| l.contains(&m));
    let subrogation = a.subrogation;
    // L'evenement que le signalement declare est « le debut [...] de l'arret de travail » (CSS R. 133-13, I, 1°) : le
    // premier jour que l'avis prescrit (`imprevus::premier_jour`). La maladie professionnelle compte depuis « la
    // cessation du travail » (L. 461-5) : le lendemain du dernier jour travaille.
    let debut = a.debut;
    let cessation = match a.dernier {
        Some(j) => Some(lendemain(j)?),
        None => None,
    };
    let connu_de_l_arret = |o: &DeBase| -> R<Option<Depart>> {
        Ok(match (connaissance(fiche, DeQuoi::Arret, "le jour où la compagnie a connu l'arrêt"), debut) {
            (Some(c), _) => Some(c),
            (None, Some(debut)) => Some(Depart::du_jour(debut, "le jour où la compagnie a connu l'arrêt", Some(o.presume()?))),
            (None, None) => None,
        })
    };

    // LE SIGNALEMENT D'ARRET (04) : pas pour un motif que la DSN ne couvre pas (`sauf_motifs`).
    let o = &n.signalement_arret;
    if let (Ok(envois), false) = (parti, parmi(o.sauf())) {
        match (debut, connu_de_l_arret(o)?) {
            (Some(debut), Some(depart)) => out.push(signalement_dsn(ctx, aujourdhui, CleDObligation::SignalementArret, o, subrogation, depart, debut, envoi(envois, NatureDeLaDeclaration::SignalementArret))?),
            _ => out.push(Obligation::squelette(CleDObligation::SignalementArret, o).indeterminee("Le début de cet arrêt est illisible : le délai ne se compte pas.")),
        }
    }

    // LE SIGNALEMENT D'ARRET RECTIFICATIF (04, annule et remplace) : une fin de subrogation prolongee APRES le depot du
    // signalement d'arret, qui la portait plus courte (fiche net-entreprises 1983 ; `rectificatif_du`).
    let o = &n.signalement_arret_rectificatif;
    if let Some((depart, fait)) = parti.ok().and_then(|envois| rectificatif_du(a.prolongations, envois)) {
        let mut m = Obligation::squelette(CleDObligation::SignalementArretRectificatif, o);
        let d = o.delai_de(&o.delai, "delai")?;
        let fin = fin_du_delai(ctx, d, depart.quand)?;
        m.conclure(aujourdhui, Some(&depart), fin, d.dit(), fait)?;
        out.push(m);
    }

    // L'ATTESTATION DE SALAIRE HORS DSN (le deuil d'enfant) : des reception de l'avis d'arret, soit -- inference dite --
    // le jour meme ou la compagnie connait l'arret.
    let o = &n.attestation_salaire;
    if parmi(&o.motifs) {
        let mut m = Obligation::squelette(CleDObligation::AttestationSalaire, o);
        match (debut, connu_de_l_arret(o)?) {
            (Some(_), Some(depart)) => {
                let d = o.delai_de(&o.delai, "delai")?;
                let fin = fin_du_delai(ctx, d, depart.quand)?;
                let fait = dit_fait(fiche.attestation_salaire, o);
                m.conclure(aujourdhui, Some(&depart), fin, d.dit(), fait)?;
                out.push(m);
            }
            _ => out.push(m.indeterminee("Le début de cet arrêt est illisible : le jour de l'attestation ne se compte pas.")),
        }
    }

    // LA DECLARATION D'ACCIDENT DU TRAVAIL OU DE TRAJET (hors DSN).
    let o = &n.declaration_accident;
    if parmi(&o.motifs) {
        let mut m = Obligation::squelette(CleDObligation::DeclarationAccident, o);
        let d = o.delai_de(&o.delai, "delai")?;
        let quoi = "la connaissance de l'accident par la compagnie";
        let depart = match (connaissance(fiche, DeQuoi::Accident, quoi), a.date_accident) {
            (Some(c), _) => Some(c),
            (None, Some(j)) => Some(Depart::du_jour(j, quoi, Some(o.presume()?))),
            (None, None) => None,
        };
        match depart {
            None => out.push(m.indeterminee("La date de l'accident n'est pas saisie : les quarante-huit heures ne se comptent pas.")),
            Some(depart) => {
                let fin = fin_du_delai(ctx, d, depart.quand)?;
                let fait = dit_fait(fiche.accident_declare, o);
                // LES SUITES : une fois declaree, les reserves motivees (R. 441-6) ; la feuille d'accident (L. 441-5).
                let mut suites = Vec::new();
                if let Some(r) = o.suites.as_ref().and_then(|s| s.reserves.as_ref()) {
                    let (jusqu_au, phrase) = match &fait {
                        Some(f) => {
                            let jusqu = plus(f.le, r.jours_francs)?;
                            let phrase = if jusqu >= aujourdhui { format!("possibles jusqu'au {}.", lisible(&jusqu)) } else { format!("le délai est passé (le {}).", jusqu.jj_mm_aaaa()) };
                            (Some(jusqu), phrase)
                        }
                        None => (None, format!("dans les {} francs qui suivent la déclaration.", r.jours_francs)),
                    };
                    suites.push(Suite { cle: "reserves", libelle: r.libelle.clone(), texte: r.texte.clone(), inference: Some(r.inference.clone()), jusqu_au, phrase });
                }
                if let Some(f) = o.suites.as_ref().and_then(|s| s.feuille_accident.as_ref()) {
                    suites.push(Suite { cle: "feuille_accident", libelle: f.libelle.clone(), texte: f.texte.clone(), inference: None, jusqu_au: None, phrase: f.libelle.clone() });
                }
                m.suites = Some(suites);
                m.conclure(aujourdhui, Some(&depart), fin, d.dit(), fait)?;
                out.push(m);
            }
        }
    }

    // LA MALADIE PROFESSIONNELLE : la victime la declare, pas la compagnie.
    let o = &n.declaration_maladie_professionnelle;
    if parmi(&o.motifs) {
        let m = Obligation::squelette(CleDObligation::DeclarationMaladieProfessionnelle, o);
        match cessation {
            None => out.push(m.indeterminee("Le dernier jour travaillé de cet arrêt est illisible.")),
            Some(debut) => {
                let d = o.delai_de(&o.delai, "delai")?;
                let fin = fin_du_delai(ctx, d, InstantOuJour::Jour(debut))?;
                let butoir = jour_et_heure::jour_limite(fin);
                let mut m = m;
                m.delai = Some(d.dit().to_string());
                m.depart = Some(Depart::du_jour(debut, "la cessation du travail", None).dit());
                m.butoir = Some(fin);
                m.poser_l_etat(EtatDObligation::ALaChargeDuSalarie);
                m.phrase = format!(
                    "La maladie professionnelle se déclare par le salarié lui-même à sa caisse, au plus tard le {} (CSS L. 461-5 et R. 461-5) : la compagnie n'a pas de déclaration d'accident à faire.",
                    lisible(&butoir)
                );
                out.push(m);
            }
        }
    }

    // LE SIGNALEMENT DE REPRISE ANTICIPEE (05) : seulement une reprise avant la fin previsionnelle, et pas pour un motif que
    // la DSN ne couvre pas (`sauf_motifs`).
    let o = &n.signalement_reprise;
    if let (Some(rep), Some(fin), Ok(envois)) = (a.reprise, a.fin, parti) {
        if rep < fin && !parmi(o.sauf()) {
            let depart = Depart::du_jour(rep, "la reprise", None);
            out.push(signalement_dsn(ctx, aujourdhui, CleDObligation::SignalementReprise, o, subrogation, depart, rep, envoi(envois, NatureDeLaDeclaration::SignalementReprise))?);
        }
    }
    out.into_iter().map(Obligation::dire_le_butoir).collect()
}

// -------------------------------------------------------- les fins de contrat

/// Le signalement de fin de contrat (07) d'un contrat qui finit le `fin`. `cle` : la cle de la fiche du salarie (le nom
/// du fichier que `fin-contrat-signaler` ecrit) ; `journal` : les lignes du journal des depots. Le delai est le meme pour
/// toute fin qui se signale, celle d'un contrat d'usage comprise : cinq jours ouvres (`delai`, et l'inference que la
/// donnee dit dans `inferences`).
pub fn de_la_fin(ctx: &Contexte, cle: Option<&IdSalarie>, fin: Jour, journal: &[envois::journal::Ligne], aujourdhui: Jour) -> R<Obligation> {
    let n = base()?.obligations;
    let o = &n.signalement_fin_contrat;
    let mut m = Obligation::squelette(CleDObligation::SignalementFinContrat, o);
    let d = o.delai_de(&o.delai, "delai")?;
    let butoir = fin_du_delai(ctx, d, InstantOuJour::Jour(fin))?;
    let fait = match cle {
        Some(c) => fctu_depose(journal, c, &fin)?,
        None => None,
    };
    let depart = Depart::du_jour(fin, "la fin du contrat", None);
    m.conclure(aujourdhui, Some(&depart), butoir, d.dit(), fait)?;
    m.dire_le_butoir()
}

/// Le jour ou le signalement de fin de ce contrat est parti (`fctu_depose`), s'il l'est.
pub(crate) fn fin_signalee_le(journal: &[envois::journal::Ligne], cle: &IdSalarie, fin: &Jour) -> R<Option<Jour>> {
    Ok(fctu_depose(journal, cle, fin)?.map(|f| f.le))
}

/// Le premier depot REEL, non refuse au bilan, du signalement de fin de ce contrat : une ligne `dsn` du journal, au jour de la fin
/// (`DsnLue::evenement`), dont le fichier est celui que `fin-contrat-signaler` ecrit pour ce salarie.
fn fctu_depose(journal: &[envois::journal::Ligne], cle: &IdSalarie, fin: &Jour) -> R<Option<Fait>> {
    let nom = format!("{}{}_{}.dsn", documents::SorteDePieceProduite::SignalementFinContrat.prefixe(), cle.as_str().to_uppercase(), fin.aaaammjj()).to_uppercase();
    let premier = envois::journal::filtrer(journal, Some(documents::Acte::Dsn), None, Some(socle::mode::Mode::Reel))
        .filter(|l| l.accepte())
        // Un signalement refuse au bilan n'est pas recu (cahier technique DSN, `norme-dsn/texte/chapitre-4-controles.txt` §4.2) : il reste du.
        .filter(|l| !envois::etats::refuse_par_un_retour(l))
        .filter(|l| evenement_de(l) == Some(*fin) && l.fichier().is_some_and(|f| f.texte().to_uppercase() == nom))
        .min_by_key(|l| l.quand());
    let Some(l) = premier else { return Ok(None) };
    let le = l.quand().jour();
    Ok(Some(Fait {
        le,
        comment: "déposé sur net-entreprises ; le bilan dit s'il est accepté".into(),
        dit: FaitDit::Depose(DepotFait { quand: l.quand(), fichier: l.fichier().cloned(), ordre: None, flux: l.flux().cloned(), comment: "depot", le }),
    }))
}

/// Le jour de l'evenement qu'un signalement declare, s'il en declare un.
fn evenement_de(l: &envois::journal::Ligne) -> Option<Jour> {
    l.dsn().and_then(|e| e.detail.evenement)
}

// ------------------------------------------------------------------ les routes

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::ArretConnaissance => en_json(arret_connaissance(ctx, charge.lire()?)?),
        Route::AccidentDeclare => en_json(accident_declare(ctx, charge.lire()?)?),
        Route::AccidentRecapitulatif => en_json(accident_recapitulatif(ctx, charge.lire()?)?),
        Route::AttestationDeclare => en_json(attestation_declare(ctx, charge.lire()?)?),
        Route::ArretObligations => en_json(arret_obligations(ctx, charge.lire()?)?),
        autre => Err(route_inconnue(autre.nom())),
    }
}

impl Dite for ObligationsDeLArret {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// CE QUE RENDENT LES ROUTES DE CE MODULE : leur phrase, les obligations de l'arret, une ligne par obligation et par
/// suite (`phrases`, `en_phrases`).
#[derive(Debug, Serialize)]
pub(crate) struct ObligationsDeLArret {
    phrase: Phrase,
    obligations: Vec<Obligation>,
    phrases: Vec<String>,
}

impl ObligationsDeLArret {
    /// Les obligations, et leur phrase (`phrase(n)`, `n` : combien il y en a).
    fn de(obligations: Vec<Obligation>, phrase: impl FnOnce(usize) -> Phrase) -> ObligationsDeLArret {
        ObligationsDeLArret { phrase: phrase(obligations.len()), phrases: en_phrases(&obligations), obligations }
    }
}

/// LES OBLIGATIONS D'UN ARRET EN PHRASES, telles que l'ecran les dit : chacune, son libelle et ce qu'elle dit d'elle-meme,
/// puis ses suites (les reserves, la feuille d'accident). Ce que les routes qui en rendent mettent dans `phrases`.
pub(crate) fn en_phrases(obligations: &[Obligation]) -> Vec<String> {
    let mut out = Vec::new();
    for o in obligations {
        out.push(format!("{} : {}", o.libelle, o.phrase));
        for s in o.suites.iter().flatten() {
            out.push(if s.libelle.is_empty() || s.libelle == s.phrase { s.phrase.clone() } else { format!("{} : {}", s.libelle, s.phrase) });
        }
    }
    out
}

fn refus(m: impl Into<socle::forme::PhraseQuiCite>) -> socle::echec::Echec {
    erreur(Classe::Refuse, m)
}

/// L'arret du salarie designe (sa cle, ou son nom) dont le dernier jour travaille est `dernier` : (sa cle, l'arret).
fn l_arret_de(ctx: &Contexte, salarie: &SalarieDesigne, dernier: &Jour) -> R<(IdSalarie, ArretSaisi)> {
    let cle = ctx.cle_du_salarie(salarie).map_err(|m| m.reclasser(Classe::Manque))?;
    for imp in crate::metier::imprevus::magasin(engagement::imprevus::tous(&ctx.racine))? {
        if let Imprevu::Arret(a) = imp {
            if a.salarie == cle && a.dernier_jour_travaille == *dernier {
                return Ok((cle, a));
            }
        }
    }
    Err(refus(socle::cite!("Aucun arret de {} dont le dernier jour travaille soit le {}. Rien n'est ecrit.", cle, dernier.iso())))
}

/// Un jour saisi : vide pour effacer, sinon une date qui n'est pas dans le futur.
fn jour_saisi(ctx: &Contexte, j: Option<Jour>, quoi: &str) -> R<Option<Jour>> {
    let Some(j) = j else { return Ok(None) };
    if j > ctx.aujourdhui {
        return Err(refus(socle::cite!(
            "{} au {} : c'est apres aujourd'hui ({}). Un fait deja survenu ne se date pas dans le futur. Rien n'est ecrit.",
            quoi,
            j.jj_mm_aaaa(),
            ctx.aujourdhui.jj_mm_aaaa()
        )));
    }
    Ok(Some(j))
}

/// Le jour saisi, a l'heure saisie s'il y en a une (lue a la porte de la charge, `jour_et_heure::saisie`) ; une heure qui
/// n'existe pas a Paris ce jour-la se refuse.
fn quand_saisi(jour: Jour, heure: Option<HeureDuJour>) -> R<InstantOuJour> {
    jour_et_heure::quand(jour, heure).ok_or_else(|| {
        let h: String = heure.iter().map(HeureDuJour::to_string).collect();
        refus(socle::cite!("Le {} à {}, cette heure n'existe pas à Paris (le passage à l'heure d'été la saute). Rien n'est ecrit.", jour.jj_mm_aaaa(), h))
    })
}

/// Les obligations de l'arret `a`, comptees aujourd'hui, et leur phrase.
fn reponse(ctx: &Contexte, a: &ArretSaisi, phrase: impl FnOnce(usize) -> Phrase) -> R<ObligationsDeLArret> {
    let suivi = Suivi::lire(ctx)?;
    Ok(ObligationsDeLArret::de(de_l_arret_aujourdhui(ctx, a, &suivi)?, phrase))
}

charge! {
    /// La charge de `arret-connaissance` : l'arret (le salarie et son dernier jour travaille), ce que la compagnie a
    /// connu (`de`), le jour (vide : le moteur reprend sa presomption) et l'heure. Le geste « Connu le » d'une obligation
    /// l'ecrit aussi (`Obligation::geste_de_la_connaissance`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeConnaissance {
        salarie: SalarieDesigne = SALARIE_ARRETE,
        dernier_jour: Jour = DERNIER_JOUR,
        de: DeQuoi = dit("De", "ce que la compagnie a connu"),
        #[serde(skip_serializing_if = "Option::is_none")]
        jour: Option<Jour> = dit("Jour", "le jour ; vide : le moteur reprend sa présomption (avec une heure, pour l'accident : le jour de l'accident)"),
        #[serde(default, deserialize_with = "jour_et_heure::saisie", skip_serializing_if = "Option::is_none")]
        heure: Option<HeureDuJour> = dit("Heure", "l'heure, HH:MM"),
    }
}

/// Le jour (et l'heure) ou la compagnie a connu l'arret ou l'accident, tel qu'on le dit : `arret-connaissance`, et
/// `connu` de `arret-enregistrer` (la case de la boite d'un arret le montre tel qu'il est dit).
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConnaissanceDite {
    #[serde(skip_serializing_if = "Option::is_none")]
    jour: Option<Jour>,
    #[serde(default, deserialize_with = "jour_et_heure::saisie", skip_serializing_if = "Option::is_none")]
    heure: Option<HeureDuJour>,
}

/// Dans une charge, elle se dit d'un objet (`{jour, heure}`).
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for ConnaissanceDite {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::Objet;
    /// Un jour et une heure, en clair, chacun par son type.
    const MASQUE: crate::declaration::MasqueDuType = crate::declaration::MasqueDuType::ParCle(&[
        ("jour", crate::declaration::masque_de::<_, Option<Jour>>()),
        ("heure", crate::declaration::masque_de::<_, Option<HeureDuJour>>()),
    ]);
}

/// `arret-connaissance` : le jour (et l'heure) ou la compagnie a connu l'arret ou l'accident ; un `jour` vide efface ce
/// qui etait dit (le moteur reprend sa presomption), sauf pour l'accident avec une heure : c'est le jour de l'accident.
fn arret_connaissance(ctx: &Contexte, c: ChargeConnaissance) -> R<ObligationsDeLArret> {
    let (_, a) = l_arret_de(ctx, &c.salarie, &c.dernier_jour)?;
    let saisie = connaissance_saisie(ctx, &a, c.de, &ConnaissanceDite { jour: c.jour, heure: c.heure })?;
    connaissance_ecrire(ctx, &a, c.de, saisie)?;
    reponse(ctx, &a, |n| socle::phrase!("Jour de connaissance noté. Obligations de l'arrêt : {}.", n))
}

/// Ce que la compagnie dit avoir connu de l'arret `a` (`de`), d'apres le jour et l'heure dits : la connaissance a
/// ecrire dans la fiche de suivi, controlee sans rien ecrire (`None` : un jour vide efface).
pub(crate) fn connaissance_saisie(ctx: &Contexte, a: &ArretSaisi, de: DeQuoi, dite: &ConnaissanceDite) -> R<Option<ConnaissanceSaisie>> {
    if de == DeQuoi::Accident && !motif_appelle_la_declaration(a.motif)? {
        return Err(refus(socle::cite!(
            "L'arret de {} (motif {}) n'est pas un accident du travail ou de trajet : il n'y a pas de declaration d'accident, ni de connaissance de l'accident a dire. Rien n'est ecrit.",
            a.salarie, a.motif
        )));
    }
    let heure = dite.heure;
    // Une heure dite sans jour : le jour de l'accident, celui que la saisie pre-remplit (`ConnaissanceDemandee`).
    let j = match (jour_saisi(ctx, dite.jour, "La connaissance")?, &heure, de) {
        (None, Some(_), DeQuoi::Accident) => a.date_accident,
        (j, _, _) => j,
    };
    if let (Some(j), DeQuoi::Accident, Some(acc)) = (j, de, a.date_accident) {
        if j < acc {
            return Err(refus(socle::cite!(
                "Connu le {}, avant l'accident lui-meme (le {}) : ce n'est pas possible. Rien n'est ecrit.",
                j.jj_mm_aaaa(),
                acc.jj_mm_aaaa()
            )));
        }
    }
    match j {
        None => Ok(None),
        Some(j) => Ok(Some(ConnaissanceSaisie { quand: quand_saisi(j, heure)?, saisi_le: compagnie::maintenant() })),
    }
}

/// Ecrit dans la fiche de suivi de l'arret `a` ce que `connaissance_saisie` a controle.
pub(crate) fn connaissance_ecrire(ctx: &Contexte, a: &ArretSaisi, de: DeQuoi, saisie: Option<ConnaissanceSaisie>) -> R<()> {
    Suivi::lire(ctx)?.ecrire(ctx, &a.salarie, a.dernier_jour_travaille, |f| match de {
        DeQuoi::Arret => f.connaissance_arret = saisie,
        DeQuoi::Accident => f.connaissance_accident = saisie,
    })
}

/// `accident-declare` : la declaration d'accident du travail faite, dite par la compagnie : le jour, ou (un code de
/// `declaration_accident.ou`), et la reference qu'elle en a (le numero de l'accuse de net-entreprises, celui du
/// recommande). Un `le` vide la retire.
fn accident_declare(ctx: &Contexte, charge: ChargeFaite) -> R<ObligationsDeLArret> {
    dire_faite(ctx, &charge, &Faite {
        obligation: CleDObligation::DeclarationAccident,
        connaissance: DeQuoi::Accident,
        hors_motif: "n'est pas un accident du travail ou de trajet : il n'y a pas de declaration d'accident a dire faite",
        quoi: "La declaration",
        dite: "Déclaration d'accident",
        avant: "que la compagnie ait connu l'accident",
        accident: true,
    })
}

/// `attestation-declare` : l'attestation de salaire pour les indemnites journalieres faite hors DSN (le deuil d'enfant,
/// `attestation_salaire`), dite par la compagnie : le jour, ou (un code de `attestation_salaire.ou` :
/// `net-entreprises-ecran`, `net-entreprises-edi`), et la reference de l'accuse. Un `le` vide la retire. Refuse un arret
/// dont le motif ne l'appelle pas, un jour futur, un lieu inconnu, un jour avant la connaissance de l'arret saisie : rien
/// n'est alors ecrit.
fn attestation_declare(ctx: &Contexte, charge: ChargeFaite) -> R<ObligationsDeLArret> {
    dire_faite(ctx, &charge, &Faite {
        obligation: CleDObligation::AttestationSalaire,
        connaissance: DeQuoi::Arret,
        hors_motif: "est couvert par la DSN : l'attestation de salaire passe par le signalement d'arret, il n'y a pas d'attestation hors DSN a dire faite",
        quoi: "L'attestation",
        dite: "Attestation de salaire",
        avant: "que la compagnie ait connu l'arret",
        accident: false,
    })
}

charge! {
    /// La charge de `accident-recapitulatif` : l'arret (le salarie et son dernier jour travaille).
    #[derive(Debug)]
    pub(crate) struct ChargeRecapitulatif {
        salarie: SalarieDesigne = SALARIE_ARRETE,
        dernier_jour: Jour = DERNIER_JOUR,
    }
}

/// Ce que rend `accident-recapitulatif` : sa phrase, et le PDF ecrit, relatif a la compagnie (il s'ouvre par la porte des
/// sorties du mois).
#[derive(Debug, Serialize)]
pub(crate) struct RecapitulatifEcrit {
    phrase: Phrase,
    chemin: CheminRelatif,
}

impl Dite for RecapitulatifEcrit {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `accident-recapitulatif` : LE RECAPITULATIF D'UN ACCIDENT DU TRAVAIL OU DE TRAJET (`documents::recapitulatif_accident`),
/// a recopier dans la declaration d'accident que la compagnie saisit sur net-entreprises : ce que les fiches, la paie
/// validee de l'engagement que l'arret suspend et l'arret lui-meme disent, et le delai de la declaration tel que son
/// obligation le compte (`de_l_arret`). Ecrit dans les sorties du mois du dernier jour travaille. Un arret qui n'est pas
/// un accident (motifs 04 et 06) se refuse, et rien n'est ecrit.
fn accident_recapitulatif(ctx: &Contexte, c: ChargeRecapitulatif) -> R<RecapitulatifEcrit> {
    let (cle, a) = l_arret_de(ctx, &c.salarie, &c.dernier_jour)?;
    if !motif_appelle_la_declaration(a.motif)? {
        return Err(refus(socle::cite!("L'arrêt de {} (motif {}) n'est pas un accident du travail ou de trajet : il n'a pas de récapitulatif d'accident. Rien n'est écrit.", ctx.nomme(&cle), a.motif)));
    }
    let mois = a.dernier_jour_travaille.mois_civil();
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    // Un mois sans paie validee n'a pas celle du contrat suspendu : le refus plus bas le dit.
    // Ses seules paies : le chapitre refuse d'un autre salarie ne ferme pas son recapitulatif.
    let sien = |v: &engagement::etats::Valide| v.objet().carte().salarie.as_ref() == Some(&cle);
    let paies = match engagement::etats::validees_du_mois_parmi(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), mois, &departs, &sien)? {
        Some((_, p)) => p,
        None => Vec::new(),
    };
    let du_contrat = |p: &&engagement::calcul::Paie| match &a.contrat_numero {
        Some(n) => p.engagement.numero.as_ref() == Some(n),
        None => p.engagement.contrat().debut() == a.contrat_debut,
    };
    let Some(p) = paies.iter().filter(|p| p.salarie.id == cle).find(du_contrat) else {
        return Err(refus(socle::cite!(
            "Aucune paie validée de {} en {} pour le contrat que l'arrêt suspend : valider son engagement de ce mois. Rien n'est écrit.",
            ctx.nomme(&cle),
            mois.libelle(socle::mois::Graphie::Accentuee)
        )));
    };
    let obligations = de_l_arret_aujourdhui(ctx, &a, &Suivi::lire(ctx)?)?;
    let declaration = obligations.iter().find(|o| o.cle == CleDObligation::DeclarationAccident);
    let lieux = base()?.obligations.de(CleDObligation::DeclarationAccident).lieux().to_vec();
    let declaree = match declaration.and_then(|o| o.fait.as_ref()) {
        Some(FaitDit::Dit(f)) => {
            let (jour, heure) = jour_et_heure::champs(f.quand);
            let a_l_heure: String = heure.iter().map(|h| format!(" à {}", h)).collect();
            let ou: String = lieux.iter().filter(|l| l.code == f.depot).map(|l| format!(", {}", l.court)).collect();
            let reference: String = f.reference.iter().map(|r| format!(", référence {}", r)).collect();
            Some(format!("Déclaration notée faite le {}{}{}{}.", jour.jj_mm_aaaa(), a_l_heure, ou, reference))
        }
        Some(FaitDit::Depose(d)) => Some(format!("Déclaration notée faite le {}.", d.le.jj_mm_aaaa())),
        None => None,
    };
    // LE JOUR OU LA COMPAGNIE A CONNU L'ACCIDENT ne s'ecrit au recapitulatif que si elle l'a saisi : celui que le delai
    // presume (le point de depart du delai a l'ecran) n'est pas un fait a recopier dans la declaration.
    let connu = declaration.and_then(|o| o.depart.as_ref()).filter(|d| d.saisi).map(|d| {
        let (jour, heure) = jour_et_heure::champs(d.quand);
        let a_l_heure: String = heure.iter().map(|h| format!(" à {}", h)).collect();
        format!("le {}{}", jour.jj_mm_aaaa(), a_l_heure)
    });
    let dit = documents::recapitulatif_accident::AccidentDit {
        motif: crate::imprevus::libelle_motif(&crate::metier::imprevus::nomenclatures()?, &a)?,
        date_accident: a.date_accident,
        connu,
        dernier_jour: a.dernier_jour_travaille,
        debut: a.debut,
        fin_prescrite: a.fin_previsionnelle,
        delai: declaration.and_then(Obligation::delai_en_clair),
        butoir: declaration.and_then(|o| o.butoir_dit.clone()),
        declaree,
    };
    let ecrit = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.ecrire(|d| documents::recapitulatif_accident::ecrire(ctx, p, &dit, d))?;
    Ok(RecapitulatifEcrit {
        phrase: socle::phrase!("Récapitulatif de l'accident de {} écrit : à recopier dans la déclaration d'accident sur net-entreprises.", ctx.nomme(&cle).dit()),
        chemin: documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, &ecrit)?,
    })
}

/// Une obligation hors DSN que la compagnie dit faite : laquelle (sa cle, qui est aussi celle de sa fiche de suivi), ce
/// qui la borne, et comment les phrases la nomment.
struct Faite {
    obligation: CleDObligation,
    connaissance: DeQuoi,
    hors_motif: &'static str,
    quoi: &'static str,
    dite: &'static str,
    avant: &'static str,
    /// Bornee aussi par la date de l'accident (la declaration d'accident).
    accident: bool,
}

charge! {
    /// La charge de `accident-declare` et de `attestation-declare` : l'arret (le salarie et son dernier jour travaille,
    /// comme `etapes::ChargeObligationDArret` les ecrit), le jour ou l'obligation a ete faite (vide : la note se retire),
    /// ou, a quelle heure, et la reference de l'accuse.
    #[derive(Debug)]
    pub(crate) struct ChargeFaite {
        salarie: SalarieDesigne = SALARIE_ARRETE,
        dernier_jour: Jour = DERNIER_JOUR,
        le: Option<Jour> = dit("Fait le", "le jour où elle a été faite ; vide : la retirer"),
        depot: Option<LieuHorsDsn> = dit("Où", "où elle a été faite : un des lieux que l'obligation propose (ou, dans ce que rend obligations)"),
        #[serde(default, deserialize_with = "jour_et_heure::saisie")]
        heure: Option<HeureDuJour> = dit("Heure", "l'heure, HH:MM"),
        reference: Option<TexteDit> = dit("Référence de l'accusé", "la référence de l'accusé"),
    }
}

/// Une obligation hors DSN dite faite, telle que la fiche de suivi de l'arret la garde.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(try_from = "ObligationFaiteEcrite", into = "ObligationFaiteEcrite")]
pub struct ObligationFaite {
    quand: InstantOuJour,
    depot: LieuHorsDsn,
    reference: Option<String>,
    saisi_le: Moment,
}

/// `ObligationFaite` telle que la fiche de suivi l'ecrit, et que l'obligation la rend : le jour et l'heure en deux champs
/// (`le`, `heure` : `socle::paris::ecrit::jour_et_heure`).
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ObligationFaiteEcrite {
    le: Jour,
    heure: Option<HeureDuJour>,
    depot: LieuHorsDsn,
    reference: Option<String>,
    #[serde(with = "socle::paris::ecrit::saisie")]
    saisi_le: Moment,
}

impl TryFrom<ObligationFaiteEcrite> for ObligationFaite {
    type Error = String;
    fn try_from(o: ObligationFaiteEcrite) -> Result<ObligationFaite, String> {
        Ok(ObligationFaite { quand: quand_ecrit(o.le, o.heure)?, depot: o.depot, reference: o.reference, saisi_le: o.saisi_le })
    }
}

impl From<ObligationFaite> for ObligationFaiteEcrite {
    fn from(o: ObligationFaite) -> ObligationFaiteEcrite {
        let (le, heure) = jour_et_heure::champs(o.quand);
        ObligationFaiteEcrite { le, heure, depot: o.depot, reference: o.reference, saisi_le: o.saisi_le }
    }
}

fn dire_faite(ctx: &Contexte, charge: &ChargeFaite, f: &Faite) -> R<ObligationsDeLArret> {
    let (cle, a) = l_arret_de(ctx, &charge.salarie, &charge.dernier_jour)?;
    if !motif_appelle(f.obligation, a.motif)? {
        return Err(refus(socle::cite!("L'arret de {} (motif {}) {}. Rien n'est ecrit.", cle, a.motif, f.hors_motif)));
    }
    let dernier = a.dernier_jour_travaille;
    let le = jour_saisi(ctx, charge.le, f.quoi)?;
    let faite = match le {
        None => None,
        Some(le) => {
            let depot = charge.depot.ok_or_else(|| socle::fichiers::manque("depot"))?;
            let codes: Vec<LieuHorsDsn> = base()?.obligations.de(f.obligation).lieux().iter().map(|x| x.code).collect();
            if !codes.contains(&depot) {
                let dits: Vec<&str> = codes.iter().map(|c| c.texte()).collect();
                return Err(refus(socle::cite!("Ou {} a-t-elle ete faite ? {} n'est pas connu ; les lieux sont : {}. Rien n'est ecrit.", f.quoi.to_lowercase(), repr(depot.texte()), dits.join(", "))));
            }
            let suivi = Suivi::lire(ctx)?;
            if let Some(c) = connaissance(suivi.de(&cle, dernier), f.connaissance, "") {
                if le < c.jour() {
                    return Err(refus(socle::cite!(
                        "{} faite le {}, avant {} (le {}, saisi) : ce n'est pas possible. Rien n'est ecrit.",
                        f.quoi,
                        le.jj_mm_aaaa(),
                        f.avant,
                        c.jour().jj_mm_aaaa()
                    )));
                }
            }
            if f.accident {
                if let Some(acc) = a.date_accident {
                    if le < acc {
                        return Err(refus(socle::cite!(
                            "Declaree le {}, avant l'accident lui-meme (le {}) : ce n'est pas possible. Rien n'est ecrit.",
                            le.jj_mm_aaaa(),
                            acc.jj_mm_aaaa()
                        )));
                    }
                }
            }
            Some(ObligationFaite {
                quand: quand_saisi(le, charge.heure)?,
                depot,
                reference: charge.reference.as_deref().map(str::to_string),
                saisi_le: compagnie::maintenant(),
            })
        }
    };
    let accident = f.accident;
    Suivi::lire(ctx)?.ecrire(ctx, &cle, dernier, |fiche| {
        if accident {
            fiche.accident_declare = faite;
        } else {
            fiche.attestation_salaire = faite;
        }
    })?;
    let quoi = f.dite;
    reponse(ctx, &a, |n| match charge.le {
        None => socle::phrase!("{} : la note « faite » est retirée. Obligations de l'arrêt : {}.", quoi, n),
        Some(le) => socle::phrase!("{} notée faite le {}. Obligations de l'arrêt : {}.", quoi, le.jj_mm_aaaa(), n),
    })
}

charge! {
    /// La charge de `arret-obligations` : l'arret tel qu'il se saisit, chaque champ vide tant qu'il n'est pas dit -- les
    /// champs d'`arret-enregistrer`, que les cases de sa boite portent (le salarie, le dernier jour travaille, le debut,
    /// la fin prescrite, le motif, le jour de l'accident, ce que la compagnie a connu de l'accident, `{jour, heure}`, le
    /// contrat suspendu, la note) ; la carte d'ou l'on vient (le numero et le debut de son contrat : c'est le sien que
    /// l'arret suspend) ; et, pour qui lit sans la boite, la reprise et le jour ou la compagnie a connu l'arret. Un champ
    /// absent ou nul n'est pas encore dit ; un jour s'ecrit AAAA-MM-JJ.
    #[derive(Debug)]
    pub(crate) struct ChargeArretObligations {
        salarie: Option<SalarieDesigne> = dit("Salarié", "le salarié : sa subrogation se tire de son contrat"),
        dernier_jour: Option<Jour> = dit("Dernier jour travaillé", "le dernier jour travaillé"),
        debut: Option<Jour> = dit("Début de l'arrêt", "le premier jour que l'avis prescrit"),
        fin: Option<Jour> = dit("Fin prescrite", "la fin prescrite"),
        motif: Option<MotifDArret> = dit("Motif", "le motif de l'arrêt (les choix de sa case)"),
        date_accident: Option<Jour> = dit("Jour de l'accident", "le jour de l'accident"),
        connu: Option<ConnaissanceDite> = dit("Su le", "{jour, heure} où la compagnie a su l'accident ; vide : le jour de l'accident, à minuit"),
        contrat: Option<engagement::numeros::NumeroContrat> = dit("Contrat", "le contrat suspendu, quand plusieurs couvrent le jour"),
        note: Option<String> = dit("Note", "une note libre").longue(),
        carte_numero: Option<engagement::numeros::NumeroContrat> = crate::imprevus::CARTE_NUMERO,
        carte_debut: Option<Jour> = crate::imprevus::CARTE_DEBUT,
        reprise: Option<Jour> = dit("Reprise", "le jour de la reprise, s'il est connu"),
        connaissance_arret: Option<Jour> = dit("Arrêt connu le", "le jour où la compagnie a connu l'arrêt"),
    }
}

/// L'arret tel qu'il s'ecrirait (`imprevus::arret_a_ecrire`), sa subrogation tiree du contrat suspendu (`voulu` : le
/// sien, ou celui qu'on a choisi ; aucun : le seul qui couvre le jour) et du droit (`imprevus::subrogation_de`), comme a
/// l'enregistrement ; ou ce qui l'empeche encore de s'ecrire (le salarie, son contrat), en phrase : c'est
/// `arret-enregistrer` qui le refusera.
fn arret_tel_qu_il_s_ecrirait(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, c: &ChargeArretObligations, salarie: &SalarieDesigne, voulu: Option<&engagement::numeros::NumeroContrat>, dernier: Jour, debut: Jour, fin: Jour) -> R<ArretEcrit> {
    let cle = match ctx.cle_du_salarie(salarie) {
        Ok(cle) => cle,
        Err(m) => return Ok(ArretEcrit::PasEncore(m.phrase.dite())),
    };
    let contrat = match crate::imprevus::contrat_suspendu(ctx, &cle, &dernier, voulu) {
        Ok(contrat) => contrat,
        Err(e) => return Ok(ArretEcrit::PasEncore(e.phrase.dite())),
    };
    let Some(motif) = c.motif else { return Ok(ArretEcrit::PasEncore("le motif n'est pas encore dit.".to_string())) };
    let mut arret = crate::metier::imprevus::arret_a_ecrire(crate::metier::imprevus::ArretDit {
        cle: &cle,
        contrat: &contrat,
        motif,
        dernier_jour: dernier,
        debut,
        fin,
        date_accident: c.date_accident,
        jours_deja_indemnises: None,
        note: None,
    });
    crate::imprevus::poser_la_subrogation(ctx, compagnie, &mut arret)?;
    Ok(ArretEcrit::Saisi(arret))
}

/// L'arret tel qu'il s'ecrirait, ou la phrase qui dit ce qui l'empeche encore de s'ecrire.
enum ArretEcrit {
    Saisi(ArretSaisi),
    PasEncore(String),
}

/// CE QUE REND `arret-obligations` : les obligations de l'arret ainsi saisi, et la boite qui le saisit.
#[derive(Debug, Serialize)]
pub(crate) struct ArretASaisir {
    #[serde(flatten)]
    obligations: ObligationsDeLArret,
    #[serde(flatten)]
    boite: crate::imprevus::SaisieDUnImprevu,
}

impl Dite for ArretASaisir {
    fn phrase(&self) -> &Phrase {
        &self.obligations.phrase
    }
}

// Les libelles et les aides des cases de la boite d'un arret.
const DERNIER_JOUR_TRAVAILLE: Affiche = Affiche::new("Dernier jour travaillé");
const PRESCRIT_DES: Affiche = Affiche::new("Arrêt prescrit dès le");
const PRESCRIT_JUSQU_AU: Affiche = Affiche::new("Arrêt prescrit jusqu'au");
const MOTIF: Affiche = Affiche::new("Motif");
const DATE_DE_L_ACCIDENT: Affiche = Affiche::new("Date de l'accident");
const CONNU_LE_JOUR: Affiche = Affiche::new("Connu le");
const AIDE_DEBUT: &str = "Le premier jour que l'avis prescrit ; prescrit un jour travaillé, ce jour-là, aussi le dernier jour travaillé.";
const AIDE_DATE_ACCIDENT: &str = "La date de l'accident, ou de sa première constatation.";

/// LA BOITE QUI SAISIT UN ARRET, pour les faits deja dits (`c`) et les obligations qu'ils font naitre : toujours le
/// dernier jour travaille, le debut et la fin que l'avis prescrit, le motif (ceux qui se saisissent, `motifs_arret`) et la
/// note ; le contrat quand plusieurs couvrent le dernier jour (`contrat`) ; la date de l'accident quand le motif en porte
/// une (`date_accident` du motif) ; le jour et l'heure ou la compagnie l'a su quand la declaration d'accident nait (le
/// point de depart des quarante-huit heures, ceux dont elles partent proposes, `prerempli`, et la phrase de l'heure).
/// Elle dit qu'aucun contrat ne couvre le jour, et, le motif et le dernier jour dits, ce que l'arret fera naitre
/// (`ensuite`).
fn boite_de_l_arret(ctx: &Contexte, c: &ChargeArretObligations, cle: Option<&IdSalarie>, illisible: Option<String>, contrat: &crate::imprevus::ContratDeLaSaisie, obligations: &[Obligation], ensuite: Option<String>) -> R<crate::imprevus::SaisieDUnImprevu> {
    use crate::declaration::forme_du_type;
    use crate::fiches::{CaseDeLaFiche, PartieDeLaFiche};
    use crate::imprevus::ChargeArretEnregistrer as E;
    use droit::fiche::ValeurDeCase;
    let valeur = |v: Option<&Jour>| v.and_then(ValeurDeCase::de);
    let jour = |cle, libelle, aide, v: Option<Jour>| CaseDeLaFiche::de_la_boite(cle, libelle, forme_du_type::<_, Jour>(), aide, valeur(v.as_ref()));
    let mut cases = vec![
        jour(cle!(E, dernier_jour), DERNIER_JOUR_TRAVAILLE, "", c.dernier_jour),
        jour(cle!(E, debut), PRESCRIT_DES, AIDE_DEBUT, c.debut),
        jour(cle!(E, fin), PRESCRIT_JUSQU_AU, "", c.fin),
    ];
    cases.extend(contrat.case(cle!(E, contrat), c.contrat.as_ref()));
    // Les motifs qui se saisissent, chacun son libelle, une capitale d'abord.
    let motifs = crate::metier::imprevus::nomenclatures()?.motifs_arret.saisissables();
    let choix = motifs
        .iter()
        .map(|m| crate::ouverture::Choix::de(socle::personnel::DonneePersonnelle::dit(&m.code), m.libelle.chars().take(1).flat_map(char::to_uppercase).chain(m.libelle.chars().skip(1)).collect::<String>()))
        .collect();
    cases.push(CaseDeLaFiche::de_la_boite(cle!(E, motif), MOTIF, forme_du_type::<_, MotifDArret>(), "", c.motif.as_ref().and_then(ValeurDeCase::de)).offrant(choix));
    let accident = c.motif.and_then(|m| motifs.iter().find(|x| x.code == m)).is_some_and(|m| m.date_accident == Some(true));
    if accident {
        cases.push(jour(cle!(E, date_accident), DATE_DE_L_ACCIDENT, AIDE_DATE_ACCIDENT, c.date_accident));
    }
    // LA CONNAISSANCE DE L'ACCIDENT, quand la declaration d'accident nait : ce qui est dit, et ce dont les quarante-huit
    // heures partent, propose dans chaque partie.
    let demandee = obligations.iter().find(|o| o.cle == CleDObligation::DeclarationAccident).map(|o| o.connaissance.as_ref());
    if let Some(demandee) = demandee {
        let (propose_jour, propose_heure) = match demandee.and_then(|d| d.quand) {
            Some(q) => {
                let (j, h) = jour_et_heure::champs(q);
                (Some(j), h)
            }
            None => (None, None),
        };
        let dit = c.connu.as_ref();
        let parties = vec![
            PartieDeLaFiche::ouverte("jour".to_string(), String::new(), forme_du_type::<_, Jour>(), valeur(propose_jour.as_ref())),
            PartieDeLaFiche::ouverte("heure".to_string(), "à".to_string(), forme_du_type::<_, HeureDuJour>(), propose_heure.as_ref().and_then(ValeurDeCase::de)),
        ];
        let heure_dite = demandee.and_then(|d| d.heure_dite).map(str::to_string);
        cases.push(CaseDeLaFiche::de_parties(cle!(E, connu), CONNU_LE_JOUR.texte().to_string(), dit.and_then(ValeurDeCase::de), parties, heure_dite.into_iter().collect(), None));
    }
    cases.push(crate::imprevus::case_de_la_note(cle!(E, note), c.note.as_ref()));
    let salarie_illisible = illisible.is_some();
    let dit: Vec<String> = [illisible, contrat.dit(), ensuite].into_iter().flatten().collect();
    let titre = crate::imprevus::titre_de_la_saisie(ctx, "Un arrêt de travail", cle);
    Ok(crate::imprevus::SaisieDUnImprevu::de(titre, cases, dit, Route::ArretEnregistrer, c.salarie.clone(), salarie_illisible, contrat))
}

/// `arret-obligations` : les obligations qu'un arret AINSI SAISI ferait naitre, avant d'etre enregistre, et la boite qui
/// le saisit (`boite_de_l_arret`). Rien n'est ecrit, rien n'est verifie de l'arret lui-meme (c'est `arret-enregistrer`
/// qui refuse) : un champ vide donne une obligation `indetermine`, qui dit pourquoi (un jour mal ecrit se refuse a la
/// porte de la charge). Rien n'en est parti. Le contrat suspendu : celui de la carte d'ou l'on vient, sinon celui
/// qu'on a choisi quand plusieurs couvrent le dernier jour (`imprevus::contrat_de_la_saisie`).
fn arret_obligations(ctx: &Contexte, c: ChargeArretObligations) -> R<ArretASaisir> {
    let (dernier, debut, fin) = (c.dernier_jour, c.debut, c.fin);
    let (cle, illisible) = crate::imprevus::salarie_de_la_saisie(ctx, c.salarie.as_ref());
    let contrat = crate::imprevus::contrat_de_la_saisie(ctx, cle.as_ref(), dernier, c.carte_numero.as_ref(), c.carte_debut)?;
    let voulu = contrat.voulu(c.contrat.as_ref());
    // L'ARRET TEL QU'IL S'ECRIRAIT, quand le salarie, son contrat et les trois jours le permettent : d'ou la subrogation
    // et le premier jour d'absence. Sinon, ce qui est tape seulement ; ce qui l'empeche se dit.
    let ecrit = match (c.salarie.as_ref(), dernier, debut, fin) {
        (Some(s), Some(dj), Some(d), Some(f)) => Some(arret_tel_qu_il_s_ecrirait(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), &c, s, voulu.as_ref(), dj, d, f)?),
        _ => None,
    };
    let (saisi, pas_encore) = match ecrit {
        Some(ArretEcrit::Saisi(a)) => (Some(a), None),
        Some(ArretEcrit::PasEncore(m)) => (None, Some(m)),
        None => (None, None),
    };
    let a = match &saisi {
        Some(s) => ArretLu { reprise: c.reprise, date_accident: c.date_accident, ..ArretLu::de(s)? },
        None => ArretLu { motif: c.motif, dernier, debut: None, fin, reprise: c.reprise, subrogation: None, date_accident: c.date_accident, prolongations: &[] },
    };
    // Ce que la compagnie dit avoir connu, tape et lisible ; une heure de l'accident dite sans jour est celle du jour de
    // l'accident, comme a l'enregistrement (`connaissance_saisie`).
    // Une heure illisible se refuse a la porte de la charge (`jour_et_heure::saisie`) ; une heure qui n'existe pas a
    // Paris ce jour-la se refuse en le disant, comme a l'enregistrement (`quand_saisi`).
    let connue = |jour: Option<Jour>, heure: Option<HeureDuJour>| -> R<Option<ConnaissanceSaisie>> {
        match jour {
            Some(j) => Ok(Some(ConnaissanceSaisie { quand: quand_saisi(j, heure)?, saisi_le: compagnie::maintenant() })),
            None => Ok(None),
        }
    };
    let heure_accident = c.connu.as_ref().and_then(|d| d.heure);
    let jour_accident = c.connu.as_ref().and_then(|d| d.jour).or_else(|| heure_accident.and(c.date_accident));
    let (arret_connu, accident_connu) = (connue(c.connaissance_arret, None)?, connue(jour_accident, heure_accident)?);
    let dit = CeQueDitLaCompagnie { connaissance_arret: arret_connu.as_ref(), connaissance_accident: accident_connu.as_ref(), ..CeQueDitLaCompagnie::rien() };
    let obligations = obligations_de(ctx, &a, Ok(&[]), dit, ctx.aujourdhui)?;
    // Ce que la boite d'un arret pas encore ecrit dit de ce qu'il fera naitre, en une ligne, le motif et le dernier jour
    // dits.
    let suites: Vec<String> = obligations
        .iter()
        .map(|o| {
            let libelle: String = o.libelle.chars().take(1).flat_map(char::to_lowercase).chain(o.libelle.chars().skip(1)).collect();
            let quand = match (o.etat == EtatDObligation::ALaChargeDuSalarie, o.butoir_en_clair()) {
                (true, _) => " (par le salarié)".to_string(),
                (false, Some(b)) => format!(" ({})", b),
                (false, None) => String::new(),
            };
            Ok(libelle + &quand)
        })
        .collect::<R<_>>()?;
    let ensuite = (c.motif.is_some() && dernier.is_some() && !suites.is_empty()).then(|| format!("Il faudra ensuite : {}.", suites.join(" ; ")));
    let boite = boite_de_l_arret(ctx, &c, cle.as_ref(), illisible, &contrat, &obligations, ensuite)?;
    let mut r = ObligationsDeLArret::de(obligations, |n| socle::phrase!("Obligations de l'arrêt : {}.", n));
    if let Some(m) = pas_encore {
        r.phrases.push(format!("La subrogation ne se tire pas encore : {}", m));
    }
    Ok(ArretASaisir { obligations: r, boite })
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Bug reel : un signalement de fin de contrat accepte au transport puis refuse au bilan se disait fait. Le bilan
    /// tranche (cahier technique DSN, `norme-dsn/texte/chapitre-4-controles.txt` §4.2) : refuse, il reste du.
    #[test]
    fn un_signalement_de_fin_refuse_au_bilan_reste_du() {
        let fin: Jour = socle::forme::lire_texte("\"2026-03-13\"", "le jour du test").unwrap();
        let ligne = |verdict: &str| -> Vec<envois::journal::Ligne> {
            let texte = format!(
                r#"{{"quoi": "dsn", "mode": "reel", "accepte": true, "mois": "2026-03", "quand": "2026-03-14T10:00:00", "origine": "",
                    "fichier": "SignalementFinContrat_FANCHON_20260313.dsn", "empreinte": null, "qui": "t", "destinataire": "", "flux": null, "reponse": "", "trace": null,
                    "detail": {{"nature": "07", "evenement": "2026-03-13", "reconstruit": false, "repetition": null, "ordre_test": null}},
                    "retours": [{{"nature": "11", "verdict": "{}", "libelle": "", "statut": null, "publication": null}}]}}"#,
                verdict
            );
            vec![socle::forme::lire_texte(&texte, "une ligne du journal").unwrap()]
        };
        let fanchon = IdSalarie::lire("fanchon").unwrap();
        assert!(fctu_depose(&ligne("KO"), &fanchon, &fin).unwrap().is_none());
        assert!(fctu_depose(&ligne("OK"), &fanchon, &fin).unwrap().is_some());
    }

    /// Bug reel : un annule-et-remplace depose a 9 h comptait comme fait pour une prolongation saisie a 15 h le meme
    /// jour (l'ordre se lisait sur les textes, `T` apres l'espace). Fiche net-entreprises 1983 : le rectificatif suit la
    /// prolongation ; depose avant elle, il ne porte pas la fin de subrogation nouvelle, et reste du.
    #[test]
    fn un_rectificatif_depose_avant_la_prolongation_ne_la_fait_pas() {
        let jour = |ecrit: &str| -> Jour { socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap() };
        let a = |ecrit: &str| -> Moment { socle::piece::Zone::lue(ecrit, socle::piece::format::InstantIso).valeur().unwrap() };
        let signalement = |type_declaration: TypeDeLaDeclaration, le: &str| EnvoiDeLArret {
            nature_declaration: NatureDeLaDeclaration::SignalementArret,
            type_declaration: Some(type_declaration),
            ordre: None,
            mois: None,
            fichier: None,
            quand: InstantOuJour::from(a(le)),
        };
        let prolongation = Prolongation {
            le: jour("2026-11-03"),
            saisi_le: a("2026-11-03T15:00:00"),
            qui: "t".into(),
            fin_avant: jour("2026-11-06"),
            fin: jour("2026-11-13"),
            periode_de_subrogation_avant: Some(socle::date::Periode::du_au(jour("2026-11-03"), jour("2026-11-06")).unwrap()),
            periode_de_subrogation: Some(socle::date::Periode::du_au(jour("2026-11-03"), jour("2026-11-13")).unwrap()),
        };
        use TypeDeLaDeclaration::{AnnuleEtRemplace, Normale};
        let avant = [signalement(Normale, "2026-11-02T10:00:00"), signalement(AnnuleEtRemplace, "2026-11-03T09:00:00")];
        assert!(rectificatif_du(std::slice::from_ref(&prolongation), &avant).unwrap().1.is_none());
        let apres = [signalement(Normale, "2026-11-02T10:00:00"), signalement(AnnuleEtRemplace, "2026-11-03T16:00:00")];
        assert!(rectificatif_du(std::slice::from_ref(&prolongation), &apres).unwrap().1.is_some());
    }
}
