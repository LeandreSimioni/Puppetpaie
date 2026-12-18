//! Ce qui est du, et quand : `echeances` est la seule fonction qui compose les echeances de la compagnie (les DPAE, les
//! obligations de `obligations.rs`, la DSN de chaque mois, les echeances annuelles de `donnees/echeancier-base.json` --
//! la cloture de l'exercice apres la DSN de decembre, l'export compta, les contributions de branche). Chacune porte sa date et dit si elle est due maintenant (`due`). Les deux routes la lisent :
//! `echeancier` (tout, date, ce mois-ci et l'annee qui vient) et `rappels` (ce qui est du maintenant, avec son geste).
//! Le panneau et l'horloge lisent les mois dont la DSN est due (`mois_a_declarer`, `mois_a_parcourir`), qu'elle compose.
//! Aucun calcul de paie : les engagements se lisent sans chiffrer, et leur etat (`engagement::etats`), le journal par
//! `etats`.
//!
//! Chaque charge, chaque reponse, l'echeancier livre (`donnees/echeancier-base.json`) et ce que la compagnie a coche
//! (`config/echeancier.json`) sont une forme declaree ici, lue une fois (`socle::forme::lire`). Un refus porte sa `classe`.

use droit::fiche::Lue as _;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use droit::contexte::{Contexte, RienNAttend};
use engagement::variables::{variables_de_la_compagnie, VariablesDeLaCompagnie};
use socle::date::Jour;
use socle::mois::{Annee, Graphie, Mois};
use engagement;
use compagnie::etat_dsn;
use crate::catalogue::{Acte, Forme, Fiche, Refus as RefusFiche, FORME, OPERATION};
use crate::catalogue::Route;
use crate::declaration::{charge, cle, dit, ParSaForme, ValeurDeLaCharge};
use crate::enveloppe::{en_json, route_inconnue, Charge, Dite, Phrase, Porte, Rendu};
use crate::imprevus::{FinASignaler, FinLue, ResumeDArret};
use crate::SansCharge;
use socle::ecran::Pastille;
use declarations::demarrage::{Manque, Pose};
use declarations::champs::FicheAJuger;
use droit::fiche::{CaseARemplir, OuRemplir};
use socle::echec::{de_cote, erreur, Classe};
use crate::catalogue::{Affiche, Ecran, Place};
use crate::ecran::{EcranEnBoite, EcranRendu, RangDeLEcran};
use crate::etapes::ChargeDuGeste;
use crate::imprevus::GesteDeRoute;

// ------------------------------------------------------------------ les refus

use socle::echec::R;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Rappels,
        geste: "Dire ce que la compagnie a à faire ce jour : DSN, fins de contrat, DPAE…",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "rappels : les échéances dues maintenant (chacune : quoi, titre, question, mois ou année, état et sa pastille, sa date ; action : la route que son geste ouvre, sa charge, puis la route de l'acte, le mot du bouton ; gestes : ceux que sa boîte fait, chacun sa route, sa charge, son libellé et ses cases : « C'est fait ») ; ouvrir_a_l_ouverture : vrai quand il y a quelque chose à montrer (un rappel, une échéance du mois à faire, une ligne de « Pour démarrer » ou son refus, ce qu'une DSN donnerait) ; la boîte de l'ouverture : titre (la bienvenue et le jour), fermer, rangs (les messages de l'éditeur et leur geste « Lu », ce qui est dû et son geste, ce qui tombe ce mois-ci), replis (l'année qui vient, mois par mois), dessous (« Pour démarrer », sa route, en tête)",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::Echeancier,
        geste: "Lire les échéances du mois et de l'année.",
        charge: &SansCharge::CHARGE,
        exemple: "{}",
        rend: "ce_mois et a_venir : les échéances, chacune avec sa date, son état, si un rappel la dit et ses gestes ; a_faire, aujourdhui, date, compagnie, idcc",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::PourDemarrer,
        geste: "Dire ce que la compagnie peut remplir d'avance pour ses premiers actes.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "manques (ce qui se saisit : chacun son libellé, où il se remplit, qui il vise, à quoi il sert, la valeur que le moteur propose), dsn (après un import sans DSN, ce qu'une DSN pourrait donner), poses (ce que le moteur a posé) ; l'écran : encarts (le titre et la note, ce qu'une DSN donnerait), rangs (une ligne par chose à remplir, rangée sous qui elle vise, qui dit à quoi elle sert et, quand elle ne se remplit pas ici, où elle se remplit et où trouver la valeur ; l'effectif d'une année, son geste et sa case pré-remplie de ce que les paies reprises en donnent ; ce qu'une DSN donnerait ; ce que le moteur a posé, en information), gestes (« Remplir » : les cases des fiches qui se remplissent ici, une écriture par fiche)",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::EcheanceFaite,
        geste: "Cocher une échéance annuelle que seule la compagnie peut dire faite.",
        charge: &ChargeFaite::CHARGE,
        exemple: r#"{"cle":"fcap-svp:2026"}"#,
        rend: "cle, fait",
        refus: &[RefusFiche { classe: Classe::Refuse, corriger: "une échéance qui se coche, avec son année" }, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::MessageLu,
        geste: "Noter lu un message de l'éditeur : il ne revient plus à l'ouverture.",
        charge: &crate::messages::ChargeMessageLu::CHARGE,
        exemple: r#"{"id":"exemple"}"#,
        rend: "id, phrase",
        refus: &[RefusFiche { classe: Classe::Refuse, corriger: "un message que rappels rend, par son identifiant" }, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Paie),
    },
];

// ------------------------------------------------------------------ les charges

charge! {
    /// La charge de `echeance-faite` : l'echeance « quoi:AAAA », cochee sauf `fait: false`. Le geste « C'est fait » d'une
    /// echeance l'ecrit aussi (`Echeance::gestes`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeFaite {
        cle: CleDEcheance = dit("Échéance", "l'échéance et son année, « quoi:AAAA » (celle que rappels ou echeancier rendent)"),
        fait: Option<bool> = dit("Faite", "faux : la décocher"),
    }
}

/// Dans une charge, la cle d'une echeance se dit en texte (« quoi:AAAA »).
impl ValeurDeLaCharge<ParSaForme> for CleDEcheance {
    const FORME: Forme = Forme::Texte;
    /// En clair quand son type la lit et qu'elle ne nomme personne (l'echeance d'une annee, d'un mois, d'un jour) ; celle
    /// d'un salarie (`DuSalarie`) porte sa cle, que son nom fait : entiere.
    const MASQUE: crate::declaration::MasqueDuType = crate::declaration::MasqueDuType::LuPar(|v| {
        v.as_str().is_some_and(|t| {
            matches!(
                CleDEcheance::try_from(t.to_string()),
                Ok(CleDEcheance::DeLAnnee { .. } | CleDEcheance::Dsn(_) | CleDEcheance::Dpae(_))
            )
        })
    });
}

/// LA CLE D'UNE ECHEANCE : ce qui la nomme d'un rappel a l'autre, que la page renvoie pour la cocher
/// (`echeance-faite`). Elle s'ecrit par son texte, se lit strictement par lui,
/// et se trie comme lui.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) enum CleDEcheance {
    /// `quoi:AAAA` : une echeance de l'annee (celles de l'echeancier livre, l'export comptable).
    DeLAnnee { quoi: CleDAnnuelle, annee: Annee },
    /// `dsn:AAAA-MM` : la DSN du mois.
    Dsn(Mois),
    /// `dpae:AAAA-MM-JJ` : les DPAE des embauches du jour.
    Dpae(Jour),
    /// `<quoi>:<salarie>:<jour>` : une obligation qui vise un salarie, nee le jour dit (la fin d'un contrat, ce qu'un
    /// arret fait naitre).
    DuSalarie { quoi: QuoiDuSalarie, salarie: droit::contexte::IdSalarie, jour: Jour },
}

impl CleDEcheance {
    /// La cle d'une echeance de l'annee `annee`.
    fn de_l_annee(quoi: &CleDAnnuelle, annee: Annee) -> CleDEcheance {
        CleDEcheance::DeLAnnee { quoi: quoi.clone(), annee }
    }
}

impl std::fmt::Display for CleDEcheance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CleDEcheance::DeLAnnee { quoi, annee } => write!(f, "{}:{}", quoi, annee),
            CleDEcheance::Dsn(mois) => write!(f, "{}:{}", DSN, mois),
            CleDEcheance::Dpae(jour) => write!(f, "{}:{}", DPAE, jour.iso()),
            CleDEcheance::DuSalarie { quoi, salarie, jour } => write!(f, "{}:{}:{}", quoi, salarie, jour.iso()),
        }
    }
}

impl From<CleDEcheance> for String {
    fn from(c: CleDEcheance) -> String {
        c.to_string()
    }
}

impl TryFrom<String> for CleDEcheance {
    type Error = socle::echec::Echec;
    /// `quoi` va jusqu'au premier deux-points, le jour d'une obligation apres le dernier ; le salarie est entre les deux.
    fn try_from(texte: String) -> R<CleDEcheance> {
        use serde::de::IntoDeserializer;
        let inconnue = || erreur(Classe::Refuse, socle::cite!("Echeance inconnue : {}.", socle::fichiers::repr(&texte)));
        let (quoi, reste) = texte.split_once(':').ok_or_else(inconnue)?;
        fn lu<'de, T: Deserialize<'de>>(t: &'de str) -> Option<T> {
            T::deserialize(IntoDeserializer::<serde::de::value::Error>::into_deserializer(t)).ok()
        }
        let cle = match (quoi, reste.rsplit_once(':')) {
            (DSN, None) => lu::<Mois>(reste).map(CleDEcheance::Dsn),
            (DPAE, None) => lu::<Jour>(reste).map(CleDEcheance::Dpae),
            (_, None) => match (CleDAnnuelle::lire(quoi).ok(), socle::forme::lire_texte::<Annee>(reste, "").ok()) {
                (Some(quoi), Some(annee)) => Some(CleDEcheance::DeLAnnee { quoi, annee }),
                _ => None,
            },
            (_, Some((salarie, jour))) => match (QuoiDuSalarie::lire(quoi), droit::contexte::IdSalarie::lire(salarie).ok(), lu::<Jour>(jour)) {
                (Some(quoi), Some(salarie), Some(jour)) => Some(CleDEcheance::DuSalarie { quoi, salarie, jour }),
                _ => None,
            },
        };
        match cle {
            Some(c) if !quoi.is_empty() => Ok(c),
            _ => Err(inconnue()),
        }
    }
}

impl PartialOrd for CleDEcheance {
    fn partial_cmp(&self, autre: &CleDEcheance) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl Ord for CleDEcheance {
    fn cmp(&self, autre: &CleDEcheance) -> std::cmp::Ordering {
        self.to_string().cmp(&autre.to_string())
    }
}

// ------------------------------------------------------------------ les reponses

/// Ce que rend `rappels`.
#[derive(Debug, Serialize)]
pub(crate) struct Rappels {
    phrase: Phrase,
    rappels: Vec<EcheanceDite>,
    /// LA BOITE DE L'OUVERTURE S'OUVRE-T-ELLE : quand il y a quelque chose a montrer, et seulement alors (un rappel du, une
    /// echeance du mois a faire, une ligne de « Pour démarrer », ce qu'une DSN pourrait donner). « Pour démarrer » refuse :
    /// la boite s'ouvre aussi, et son refus se dit a sa place.
    ouvrir_a_l_ouverture: bool,
    phrases: Vec<String>,
    /// LA BOITE DE L'OUVERTURE, telle qu'elle se montre : la bienvenue et le jour ; les messages de l'editeur, chacun son
    /// geste « Lu » ; ce qui est du, chacun son geste ; ce qui tombe ce mois-ci ; l'annee qui vient, repliee ; et dessous,
    /// « Pour démarrer » (sa route). Elle se ferme « Plus tard » quand il y a quelque chose a faire.
    #[serde(flatten)]
    boite: EcranEnBoite<EcranDeLOuverture>,
}

/// L'ecran de la boite de l'ouverture : les gestes de ses rangs sont ceux des echeances et des messages.
type EcranDeLOuverture = EcranRendu<ChargeDuGeste, droit::fiche::CaseDeFiche, ValeursDeLEcheance, ChoixDeLEcheance>;

/// Ce que rend `echeancier`.
#[derive(Debug, Serialize)]
struct Echeancier {
    phrase: Phrase,
    aujourdhui: Jour,
    /// Aujourd'hui en clair, « lundi 2 novembre 2026 ».
    #[serde(rename = "date")]
    date_dite: String,
    /// Le nom de la compagnie ; `null` : la fiche ne le dit pas encore.
    compagnie: Option<String>,
    /// La convention de la fiche de l'employeur ; `null` : la fiche ne la dit pas.
    idcc: Option<droit::fiche::Idcc>,
    ce_mois: Vec<EcheanceDite>,
    a_venir: Vec<EcheanceDite>,
    a_faire: usize,
    phrases: Vec<String>,
}

/// Une echeance en rang de l'echeancier : son titre, ce qu'elle dit, sa pastille et ses gestes.
type RangDEcheance = RangDeLEcran<ChargeDuGeste, ValeursDeLEcheance, ChoixDeLEcheance>;

/// Un geste d'une echeance (`Echeance::gestes`) : la charge de sa route, ce que ses cases montrent d'abord, ce qu'elles
/// offrent. Une obligation due d'un arret ou d'une fin de contrat a les memes (`obligations::Obligation::geste_qui_la_dit_faite`,
/// `imprevus::geste_du_signalement`, `imprevus::gestes_d_une_fin`).
pub(crate) type GesteDEcheance = GesteDeRoute<ChargeDuGeste, ValeursDeLEcheance, ChoixDeLEcheance>;

/// Ce que les cases d'un geste d'une echeance montrent d'abord : une obligation hors DSN deja dite faite, ce qui en est
/// dit (le jour, le lieu, la reference) ; la connaissance d'un arret ou d'un accident deja dite, son jour et son heure.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ValeursDeLEcheance {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) le: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) depot: Option<declarations::obligations::LieuHorsDsn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) jour: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) heure: Option<socle::paris::HeureDuJour>,
}

/// Ce qu'offrent les cases d'un geste d'une echeance : les lieux ou une obligation hors DSN se fait, chacun dit en court.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ChoixDeLEcheance {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) depot: Option<Vec<crate::ouverture::Choix>>,
}

/// Le titre de l'echeancier du mois, ce qu'il dit quand il n'a rien, et celui de l'annee qui vient.
const CE_MOIS: &str = "Ce mois-ci";
const RIEN_A_FAIRE: &str = "Rien à faire";
const L_ANNEE_QUI_VIENT: &str = "L'année qui vient";

/// Les libelles du geste « C'est fait » d'une echeance que seule la compagnie peut dire faite, et de celui qui le defait.
const C_EST_FAIT: Affiche = Affiche::new("C'est fait");
const PAS_ENCORE_FAIT: Affiche = Affiche::new("Pas encore fait");

/// Ce que rend `echeance-faite`.
#[derive(Debug, Serialize)]
struct Faite {
    phrase: Phrase,
    cle: CleDEcheance,
    fait: bool,
}

/// Ce que chaque route de ce module rend porte sa phrase.
macro_rules! dites {
    ($($t:ty),*) => {$(
        impl Dite for $t {
            fn phrase(&self) -> &Phrase {
                &self.phrase
            }
        }
    )*};
}
dites!(Rappels, Echeancier, PourDemarrerVu);

impl Dite for Faite {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// CE QUE LA COMPAGNIE PEUT REMPLIR D'AVANCE (`declarations::demarrage::route`), avec les acces aux organismes et le
/// Drive qui se proposent (`acces_proposes`), et la pastille de ce qui est simule quand rien ne part de la compagnie. Ce
/// qu'une DSN pourrait donner se range a part quand l'import n'en a repris aucune.
fn pour_demarrer(ctx: &Contexte, rien_n_attend: droit::contexte::RienNAttend) -> DemarrageLu {
    let (proposes, simules) = acces_proposes(ctx)?;
    let (simule, pastille_simulee) = match simules {
        Some((pose, pastille)) => (Some(pose), Some(pastille)),
        None => (None, None),
    };
    // « Pour démarrer » est une lecture : des engagements repris qui ne se lisent pas ne la ferment pas, tout s'y saisit
    // (`demarrage::route`) ; seul le disque qui refuse remonte.
    let repris = de_cote(crate::importation::parametrage::ce_que_l_import_a_repris(ctx))?;
    Ok((declarations::demarrage::route(ctx, proposes, simule, repris, rien_n_attend)?, pastille_simulee))
}

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    let compagnie = || variables_de_la_compagnie(&ctx.lu);
    match porte.route {
        Route::Rappels => {
            let SansCharge {} = charge.lire()?;
            let rien_n_attend = crate::redire::preuve(ctx)?;
            en_json(rappels(ctx, &compagnie(), &pour_demarrer(ctx, rien_n_attend), rien_n_attend)?)
        }
        Route::Echeancier => {
            let SansCharge {} = charge.lire()?;
            en_json(echeancier(ctx, &compagnie(), crate::redire::preuve(ctx)?)?)
        }
        Route::EcheanceFaite => en_json(echeance_faite(ctx, charge.lire()?)?),
        Route::MessageLu => en_json(crate::messages::noter_lu(ctx, charge.lire()?)?),
        Route::PourDemarrer => {
            let SansCharge {} = charge.lire()?;
            en_json(pour_demarrer_vu(ctx, pour_demarrer(ctx, crate::redire::preuve(ctx)?)?)?)
        }
        autre => Err(route_inconnue(autre.nom())),
    }
}

/// LES DEUX LECTURES DE L'OUVERTURE QUI DISENT « POUR DÉMARRER » (`etat_garde`), d'un seul calcul de sa liste : `rappels`
/// (qu'elle ouvre la boite, ou son refus) et `pour-demarrer`. `rien_n_attend` : la preuve qu'aucune valeur d'une fiche
/// n'attend d'etre saisie de nouveau, que « Pour démarrer » exige (`declarations::demarrage::route`).
pub(crate) fn rappels_et_pour_demarrer(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, rien_n_attend: droit::contexte::RienNAttend) -> (R<Rendu>, R<Rendu>) {
    let demarrage = pour_demarrer(ctx, rien_n_attend);
    let rappels = rappels(ctx, compagnie, &demarrage, rien_n_attend).and_then(en_json);
    (rappels, demarrage.and_then(|d| pour_demarrer_vu(ctx, d)).and_then(en_json))
}

/// CE QUE « POUR DÉMARRER » FAIT REMPLIR, MONTRE PAR UN AUTRE ECRAN (celui de l'import, l'historique repris) : les cases
/// qui se remplissent la ou l'on est (`redire::CaseDUneFiche`), et chaque ligne en mots, celle qui se remplit ailleurs
/// avec l'endroit ou (« Effectif moyen 2025 : Configuration › Employeur »).
pub(crate) fn a_remplir(ctx: &Contexte, rien_n_attend: droit::contexte::RienNAttend) -> R<(Vec<crate::redire::CaseDUneFiche>, Vec<String>)> {
    let (d, _) = pour_demarrer(ctx, rien_n_attend)?;
    let listes = std::cell::OnceCell::new();
    let (mut ici, mut dits) = (Vec::new(), Vec::new());
    for m in d.manques {
        let vu = ManqueVu::de(ctx, &listes, m)?;
        match vu.ici {
            Some(c) => {
                dits.push(vu.libelle);
                ici.push(c);
            }
            None => dits.push(format!("{} : {}", vu.libelle, vu.remplir.ou.endroit())),
        }
    }
    Ok((ici, dits))
}

/// `pour-demarrer` : ce que la compagnie peut remplir d'avance, d'un coup ; ce que le moteur a pose de lui-meme se dit en
/// information (gris) ; les acces aux organismes et le Drive se proposent (`acces_proposes`).
fn pour_demarrer_vu(ctx: &Contexte, (d, pastille_simulee): (declarations::demarrage::PourDemarrer, Option<Pastille>)) -> R<PourDemarrerVu> {
    // Chaque pose a sa pastille : celle de la compagnie dont rien ne part (la derniere), « posé pour vous » sinon.
    let n = d.poses.len();
    let poses: Vec<PoseVue> = d
        .poses
        .into_iter()
        .enumerate()
        .map(|(i, pose)| {
            let pastille = match (&pastille_simulee, i + 1 == n) {
                (Some(p), true) => p.clone(),
                _ => Pastille::de(socle::ecran::EtatDEcran::Information, "posé pour vous"),
            };
            PoseVue { pose, pastille }
        })
        .collect();
    // Les listes de la fiche d'un salarie se lisent une fois pour toutes les lignes.
    let listes = std::cell::OnceCell::new();
    let mut manques: Vec<ManqueVu> = d.manques.into_iter().map(|m| ManqueVu::de(ctx, &listes, m)).collect::<socle::echec::R<Vec<_>>>()?;
    let ecran = ecran_pour_demarrer(&d.titre, &d.note, &mut manques, d.dsn.as_ref(), &poses);
    Ok(PourDemarrerVu { phrase: socle::phrase!("{}", d.phrase), phrases: d.phrases, manques, dsn: d.dsn, poses, ecran })
}

/// L'ecran de « Pour démarrer » : ses gestes sont « Remplir » (les cases de fiche) et l'effectif d'une annee.
type EcranPourDemarrer = EcranRendu<ChargeDeDemarrage, droit::fiche::CaseDeFiche, ValeursDeDemarrage, ChoixDeDemarrage>;
type RangPourDemarrer = RangDeLEcran<ChargeDeDemarrage, ValeursDeDemarrage, ChoixDeDemarrage>;

/// La charge d'un geste de « Pour démarrer » : aucune (« Remplir », qui ecrit chaque fiche), ou l'effectif d'une annee.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ChargeDeDemarrage {
    Sans(SansCharge),
    Effectif(crate::fiches::ChargeEffectif),
}

/// Ce que les cases d'un geste de « Pour démarrer » montrent d'abord.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ValeursDeDemarrage {
    Fiches(crate::imprevus::ValeursDeDepart),
    Effectif(EffectifDeDepart),
}

/// Ce qu'offrent les cases d'un geste de « Pour démarrer ».
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ChoixDeDemarrage {
    Fiches(crate::imprevus::ChoixDesCases),
    Aucun(SansChoix),
}

/// Les mots de l'ecran de « Pour démarrer ».
const REMPLIR: Affiche = Affiche::new("Remplir");
const A_REMPLIR: &str = "à remplir";
const POSE_POUR_VOUS: &str = "Posé pour vous";
const PAR_UNE_DSN: &str = "Ce qu'une DSN donnerait";

/// L'ECRAN DE « POUR DÉMARRER », le meme sous la boite de l'ouverture et en tete de Configuration › Employeur : en tete,
/// son titre et sa note ; une ligne par chose a remplir, rangee sous qui elle vise (un salarie, un spectacle), qui dit a
/// quoi elle sert, et, quand elle ne se remplit pas ici, ou elle se remplit et ou trouver la valeur ; l'effectif d'une
/// annee y a son geste. Les cases des fiches qui se remplissent ici partent ensemble par « Remplir » (une ecriture par
/// fiche, `GesteDeRoute::corrigeant`). Puis ce qu'une DSN donnerait, et ce que le moteur a pose de lui-meme.
fn ecran_pour_demarrer(titre: &str, note: &str, manques: &mut [ManqueVu], dsn: Option<&declarations::demarrage::ParUneDsn>, poses: &[PoseVue]) -> EcranPourDemarrer {
    use socle::ecran::EtatDEcran;
    let mut encarts = Vec::new();
    if !manques.is_empty() {
        encarts.push(crate::Encart::de(EtatDEcran::Information, titre, note));
    }
    if let Some(d) = dsn {
        encarts.push(crate::Encart::de(EtatDEcran::AFaire, "", d.phrase.clone()));
    }
    let mut cases = Vec::new();
    let mut rangs: Vec<RangPourDemarrer> = Vec::new();
    for m in manques.iter_mut() {
        let ici = m.ici.take();
        let mut dit: Vec<String> = m.pour.iter().cloned().collect();
        if ici.is_none() {
            dit.push(m.remplir.ou.endroit());
            dit.extend(m.trouver.iter().cloned());
        }
        cases.extend(ici);
        let gestes = std::mem::take(&mut m.a_enregistrer).into_iter().map(|g| g.parmi(ChargeDeDemarrage::Effectif, ValeursDeDemarrage::Effectif, ChoixDeDemarrage::Aucun)).collect();
        let rang = RangDeLEcran { pastille: Some(Pastille::de(EtatDEcran::AFaire, A_REMPLIR)), gestes, ..RangDeLEcran::dit(m.libelle.clone(), dit) };
        rangs.push(match &m.qui {
            Some(q) => rang.dans(q),
            None => rang,
        });
    }
    for m in dsn.iter().flat_map(|d| &d.manques) {
        let dit = m.qui.iter().cloned().chain(std::iter::once(m.endroit())).collect();
        rangs.push(RangDeLEcran::dit(m.libelle.clone(), dit).dans(PAR_UNE_DSN));
    }
    for p in poses {
        let rang = RangDeLEcran { pastille: Some(p.pastille.clone()), ..RangDeLEcran::dit(p.pose.libelle.clone(), vec![p.pose.texte.clone(), p.pose.remplir.ou.endroit()]) };
        rangs.push(rang.dans(POSE_POUR_VOUS));
    }
    let gestes = (!cases.is_empty())
        .then(|| {
            crate::imprevus::GesteDeRoute::corrigeant(REMPLIR, cases)
                .principal()
                .parmi(ChargeDeDemarrage::Sans, ValeursDeDemarrage::Fiches, ChoixDeDemarrage::Fiches)
        })
        .into_iter()
        .collect();
    EcranRendu { encarts, gestes, rangs, ..EcranRendu::vide() }
}

/// `echeance-faite` : coche (`fait`) ou decoche l'echeance `cle`, au nom de la fenetre (`compagnie::INTERFACE`).
fn echeance_faite(ctx: &Contexte, charge: ChargeFaite) -> socle::echec::R<Faite> {
    let ChargeFaite { cle, fait } = charge;
    let fait = fait != Some(false);
    marquer_echeance(ctx, &cle, fait, compagnie::INTERFACE)?;
    Ok(Faite { phrase: Phrase::fixe(if fait { "Échéance cochée : faite." } else { "Échéance décochée." }), cle, fait })
}



// ============================================================ les echeances

/// Les mots de la DSN et de la DPAE, dans une cle d'echeance et comme genre d'une echeance.
const DSN: &str = "dsn";
const DPAE: &str = "dpae";
/// Les echeances de l'annee que le moteur nomme : la cloture, de l'echeancier livre, et l'export comptable, une cle du
/// logiciel qui n'y est pas (le test `les_echeances_du_moteur_sont_celles_de_l_echeancier` le tient).
const CLOTURE: CleDAnnuelle = CleDAnnuelle::du_moteur("cloture");
const EXPORT_COMPTA: CleDAnnuelle = CleDAnnuelle::du_moteur("export-compta");

/// UNE ECHEANCE DE L'ANNEE : la `cle` d'une echeance d'`echeancier-base.json`, ou l'export comptable. INFERENCE (aucun
/// texte n'en fixe la forme : c'est une cle du logiciel) : jamais vide, sans deux-points (elle est le `quoi` d'une cle
/// d'echeance `quoi:AAAA`). Celles que le moteur lit sont des constantes ; celle de l'echeancier se lit. Elle s'ecrit
/// comme son texte.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub(crate) struct CleDAnnuelle(std::borrow::Cow<'static, str>);

impl CleDAnnuelle {
    /// La cle ecrite `texte` ; vide, ou avec un deux-points, elle se refuse.
    fn lire(texte: &str) -> R<CleDAnnuelle> {
        if texte.is_empty() || texte.contains(':') {
            return Err(erreur(Classe::Refuse, socle::cite!("Echeance inconnue : {}.", socle::fichiers::repr(texte))));
        }
        Ok(CleDAnnuelle(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// LA CLE QUE LE MOTEUR NOMME, ecrite en Rust : une constante, dont le compilateur refuse une cle vide ou a
    /// deux-points.
    const fn du_moteur(cle: &'static str) -> CleDAnnuelle {
        assert!(!cle.is_empty(), "echeance de l'annee vide");
        let octets = cle.as_bytes();
        let mut i = 0;
        while i < octets.len() {
            assert!(octets[i] != b':', "echeance de l'annee a deux-points");
            i += 1;
        }
        CleDAnnuelle(std::borrow::Cow::Borrowed(cle))
    }
}

impl std::fmt::Display for CleDAnnuelle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CleDAnnuelle {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<CleDAnnuelle> {
        CleDAnnuelle::lire(&s)
    }
}

/// LE GENRE D'UNE ECHEANCE DES RAPPELS : la DSN d'un mois, les DPAE d'un jour, une obligation due (`obligations.rs` : la
/// fin d'un contrat qui se signale, ce qu'un arret fait naitre), une echeance de l'annee. Il s'ecrit `dsn`, `dpae`,
/// `obligation`, ou la cle de l'echeance de l'annee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GenreDEcheance {
    Dsn,
    Dpae,
    Obligation,
    DeLAnnee(CleDAnnuelle),
}

impl std::fmt::Display for GenreDEcheance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenreDEcheance::Dsn => f.write_str(DSN),
            GenreDEcheance::Dpae => f.write_str(DPAE),
            GenreDEcheance::Obligation => f.write_str("obligation"),
            GenreDEcheance::DeLAnnee(cle) => cle.fmt(f),
        }
    }
}

impl Serialize for GenreDEcheance {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
/// Ce que nomme la cle du rappel d'une fin de contrat a signaler.
const FIN_CONTRAT: &str = "fin-contrat";

/// CE QUE VISE UNE ECHEANCE D'UN SALARIE : la fin de son contrat, a signaler (`fin-contrat`), ou une obligation qu'un
/// arret fait naitre (son nom, `CleDObligation`). C'est le `quoi` d'une cle `<quoi>:<salarie>:<jour>`, ecrit ainsi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum QuoiDuSalarie {
    FinContrat,
    Obligation(crate::obligations::CleDObligation),
    /// Ce qui est parti d'un arret ne se lit pas : on ne sait pas si ses signalements sont dus.
    PartiIllisible,
}

impl QuoiDuSalarie {
    /// Ce que `texte` nomme ; `None` s'il ne nomme ni la fin d'un contrat, ni une obligation, ni un arret dont ce qui
    /// est parti ne se lit pas.
    fn lire(texte: &str) -> Option<QuoiDuSalarie> {
        if texte == FIN_CONTRAT {
            return Some(QuoiDuSalarie::FinContrat);
        }
        if texte == PARTI_ILLISIBLE {
            return Some(QuoiDuSalarie::PartiIllisible);
        }
        crate::obligations::CleDObligation::de_son_nom(texte).map(QuoiDuSalarie::Obligation)
    }
}

impl std::fmt::Display for QuoiDuSalarie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QuoiDuSalarie::FinContrat => f.write_str(FIN_CONTRAT),
            QuoiDuSalarie::Obligation(c) => c.fmt(f),
            QuoiDuSalarie::PartiIllisible => f.write_str(PARTI_ILLISIBLE),
        }
    }
}

/// Ce que nomme la cle du rappel d'un arret dont ce qui est parti ne se lit pas.
const PARTI_ILLISIBLE: &str = "parti-illisible";
/// Le titre de ce rappel, avant le nom du salarie.
const PARTI_ILLISIBLE_TITRE: &str = "Ce qui est parti de l'arrêt ne se lit pas";

/// L'ETAT D'UNE ECHEANCE. « À faire » ne se dit que de ce qui est du ; ce qui ne l'est pas encore (la DSN d'un mois qui
/// n'est pas fini, une echeance de l'annee dont le premier mois n'est pas venu, une DPAE plus de huit jours avant
/// l'embauche) est « à venir » (Léandre, ticket #621 : « on peut donner les échéances, par exemple des DSN tous les mois,
/// mais pas en orange à faire alors que l'on est qu'en janvier »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EtatEcheance {
    AVenir,
    AFaire,
    Fait,
    EnRetard,
}
use EtatEcheance::{AFaire, AVenir, EnRetard, Fait};

impl EtatEcheance {
    /// L'etat que la couleur lit (`socle::ecran::couleur_de_l_etat`) : ce qui est a venir n'est qu'une information.
    fn a_l_ecran(self) -> socle::ecran::EtatDEcran {
        match self {
            AVenir => socle::ecran::EtatDEcran::Information,
            AFaire => socle::ecran::EtatDEcran::AFaire,
            Fait => socle::ecran::EtatDEcran::Fait,
            EnRetard => socle::ecran::EtatDEcran::EnRetard,
        }
    }

    /// Ses mots, sur sa pastille.
    fn mots(self) -> &'static str {
        match self {
            EnRetard => "en retard",
            AFaire => "à faire",
            AVenir => "à venir",
            Fait => "fait",
        }
    }
}

/// OU EN EST LA CHOSE QU'UNE ECHEANCE RAPPELLE : le mois dont on rappelle la DSN (un mois sans saisie se cree, un mois
/// saisi se produit, un mois produit se depose, une DSN refusee se corrige), ou l'etat d'une obligation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EtapeDEcheance {
    ASaisir,
    AProduire,
    ADeposer,
    ACorriger,
    DUneObligation(crate::obligations::EtatDObligation),
}

impl EtapeDEcheance {
    /// Son nom, tel que la reponse l'ecrit (`a_saisir`… ; celui de l'etat d'une obligation).
    fn nom(self) -> &'static str {
        match self {
            EtapeDEcheance::ASaisir => "a_saisir",
            EtapeDEcheance::AProduire => "a_produire",
            EtapeDEcheance::ADeposer => "a_deposer",
            EtapeDEcheance::ACorriger => "a_corriger",
            EtapeDEcheance::DUneObligation(e) => e.nom(),
        }
    }
}

/// L'etape d'une echeance, ecrite par son nom ; une echeance sans etape (une DPAE, une echeance de l'annee) l'ecrit `null`.
fn etape_ecrite<S: serde::Serializer>(etape: &Option<EtapeDEcheance>, s: S) -> Result<S::Ok, S::Error> {
    match etape {
        Some(e) => s.serialize_str(e.nom()),
        None => s.serialize_none(),
    }
}

/// L'echeancier va jusqu'a douze mois devant.
const MOIS_A_VENIR: socle::date::Duree<socle::date::EnMois> =socle::date::Duree::mois(12);

/// UNE ECHEANCE est une DONNEE : quoi, quand, ou en est-on, et ce qu'il y a a faire. Elle ne fait rien : « verifier et
/// envoyer » passe par les operations existantes, avec leurs garde-fous et leur mot de passe.
pub(crate) struct Echeance {
    quoi: GenreDEcheance,
    cle: CleDEcheance,
    titre: String,
    question: String,
    detail: String,
    source: String,
    /// Le mois ou elle tombe : l'echeancier la range sous ce mois (aucun : une obligation sans date butoir).
    tombe: Option<Mois>,
    /// Son dernier jour, quand elle en a un.
    date: Option<Jour>,
    /// Quand, en clair (« vendredi 15/01/2027 à midi », « après la DSN de décembre… »).
    quand_dit: String,
    etat: EtatEcheance,
    /// DUE MAINTENANT : son moment est venu et elle n'est pas faite. Les rappels sont exactement celles-ci.
    due: bool,
    /// Ou en est la chose : le mois d'une DSN, l'etat d'une obligation ; aucune pour les autres.
    etape: Option<EtapeDEcheance>,
    /// Seule la compagnie peut la dire faite (`echeance-faite`).
    cochable: bool,
    /// Le mois sur lequel elle porte (la DSN de ce mois, la DPAE d'un engagement de ce mois).
    mois: Option<Mois>,
    annee: Option<Annee>,
    fichier: Option<std::path::PathBuf>,
    engagements: usize,
    validees: usize,
    salarie: Option<droit::contexte::IdSalarie>,
    a_saisir: Vec<String>,
    /// Une DSN : son echeance de depot (`echeance_dsn::Echeance::dite`).
    echeance_depot: Option<declarations::echeance_dsn::EcheanceDite>,
    /// Une obligation due : l'obligation telle que `obligations.rs` l'a calculee.
    obligation: Option<crate::obligations::Obligation>,
    /// Ce sur quoi elle porte (la fin de contrat, l'arret resume), que la page repasse au geste qui la fait.
    objet: Option<Objet>,
}

/// CE SUR QUOI PORTE UNE OBLIGATION DUE : la fin de contrat telle que la route `fins-de-contrat` la rend, ou l'arret
/// resume tel que la route `imprevus` le rend.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum Objet {
    Fin(Box<FinLue>),
    Arret(Box<ResumeDArret>),
}

impl Echeance {
    fn nouveau(quoi: GenreDEcheance, cle: CleDEcheance, titre: String, question: String, tombe: Option<Mois>) -> Echeance {
        Echeance {
            quoi,
            cle,
            titre,
            question,
            detail: String::new(),
            source: String::new(),
            tombe,
            date: None,
            quand_dit: String::new(),
            etat: AFaire,
            due: true,
            etape: None,
            cochable: false,
            mois: None,
            annee: None,
            fichier: None,
            engagements: 0,
            validees: 0,
            salarie: None,
            a_saisir: Vec::new(),
            echeance_depot: None,
            obligation: None,
            objet: None,
        }
    }

    /// Son dernier jour, et ce jour en clair.
    fn le(&mut self, jour: &Jour) {
        self.date = Some(*jour);
        self.quand_dit = format!("le {}", jour.jj_mm_aaaa());
    }

    /// A FAIRE CE MOIS-CI, SANS QU'UN RAPPEL LA DISE : elle tombe ce mois (`courant`), n'est pas due, et n'est pas faite.
    /// L'echeancier les compte (`a_faire`) ; elles ouvrent la boite de l'ouverture (`rappels`).
    fn a_faire_dans(&self, courant: Mois) -> bool {
        !self.due && self.tombe == Some(courant) && matches!(self.etat, AFaire | EnRetard)
    }

    /// Ce sur quoi l'echeancier la range : son dernier jour, ou le mois ou elle tombe (en texte : « 2026-11-05 » se range
    /// apres « 2026-11 »).
    fn rang(&self) -> Option<String> {
        match (self.date, self.tombe) {
            (Some(j), _) => Some(j.iso()),
            (None, t) => t.map(String::from),
        }
    }

    /// LE GESTE QUI LA FAIT, en routes du catalogue (`etapes::action` : la route qu'il ouvre, sa charge, la route de
    /// l'acte qui suit, le mot du bouton), celles qu'on appelle. Une obligation, lue sur ses champs : la
    /// fin d'un contrat a qui il manque une case se complete dans sa carte (la saisie du mois, puis l'engagement
    /// modifie) ; un signalement, une obligation hors DSN qu'une route dit faite, se font par un des `gestes` de
    /// l'echeance, et n'ont pas d'action ; le reste s'ouvre dans son mois. Une DSN, une DPAE : l'apercu de son depot, puis
    /// le depot. La cloture, l'export compta : leur route.
    fn action(&self) -> R<Option<crate::etapes::Action>> {
        use crate::etapes::{action, deposer_dsn, ChargeAnnee, ChargeMois};
        Ok(Some(match &self.quoi {
            GenreDEcheance::Obligation => {
                let Some(o) = self.obligation.as_ref() else { return Ok(None) };
                let hors_dsn = matches!(o.ou, Some(crate::obligations::Ou::Lieux(_)));
                use crate::obligations::CleDObligation as C;
                let (Some(mois), cle) = (self.mois, o.cle) else { return Ok(None) };
                match cle {
                    // La fin a qui il manque une case : son geste mene a la premiere (`FinLue::vers_la_premiere_case`).
                    C::SignalementFinContrat if !self.a_saisir.is_empty() => {
                        let vers = match &self.objet {
                            Some(Objet::Fin(f)) => f.vers_la_premiere_case(),
                            Some(Objet::Arret(_)) | None => None,
                        };
                        let Some(vers) = vers else { return Ok(None) };
                        vers.nommee("Compléter le contrat")
                    }
                    // Un signalement, une obligation hors DSN : un des `gestes` de l'echeance (`Echeance::gestes`).
                    C::SignalementFinContrat | C::SignalementArret | C::SignalementArretRectificatif | C::SignalementReprise => return Ok(None),
                    C::DeclarationAccident | C::AttestationSalaire if hors_dsn => return Ok(None),
                    _ => action(Route::EtatDuMois, ChargeMois { mois }, None, "Ouvrir le mois".into()),
                }
            }
            GenreDEcheance::Dsn => {
                let Some(mois) = self.mois else { return Ok(None) };
                deposer_dsn(mois, None, "Vérifier et envoyer".into())
            }
            GenreDEcheance::Dpae => {
                let Some(mois) = self.mois else { return Ok(None) };
                crate::etapes::les_dpae(mois, "Préparer la DPAE")
            }
            GenreDEcheance::DeLAnnee(cle) if *cle == CLOTURE || *cle == EXPORT_COMPTA => {
                let Some(annee) = self.annee else { return Ok(None) };
                if *cle == CLOTURE {
                    action(Route::Cloture, ChargeAnnee { annee }, None, format!("Clôturer {}", annee))
                } else {
                    action(Route::ExportCompta, ChargeAnnee { annee }, None, "Exporter pour la compta".into())
                }
            }
            GenreDEcheance::DeLAnnee(_) => return Ok(None),
        }))
    }

    /// L'échéance telle que les routes la rendent.
    fn dite(&self) -> R<EcheanceDite> {
        Ok(EcheanceDite {
            quoi: self.quoi.clone(),
            cle: self.cle.clone(),
            titre: self.titre.clone(),
            question: self.question.clone(),
            detail: self.detail.clone(),
            source: self.source.clone(),
            tombe: self.tombe,
            date: self.date,
            quand_dit: self.quand_dit.clone(),
            etat: self.etat,
            en_retard: self.etat == EnRetard,
            rappel: self.due,
            etape: self.etape,
            pastille: self.pastille(),
            mois: self.mois,
            annee: self.annee,
            fichier: self.fichier.clone(),
            engagements: self.engagements,
            validees: self.validees,
            salarie: self.salarie.clone(),
            a_saisir: self.a_saisir.clone(),
            echeance_depot: self.echeance_depot.clone(),
            fin: match &self.objet {
                Some(Objet::Fin(f)) => Some(f.clone()),
                Some(Objet::Arret(_)) | None => None,
            },
            // Le geste qui fait l'echeance est le principal de sa boite.
            action: self.action()?.map(crate::etapes::Action::principale),
            gestes: self.gestes()?,
        })
    }

    /// LES GESTES QUE SA BOITE FAIT, tels que la page les dessine en boutons (`js/avance.js`, `brancherLesGestes`) : une
    /// echeance que seule la compagnie peut dire faite se coche (« C'est fait », `echeance-faite`), et se decoche une fois
    /// faite (« Pas encore fait »). Une obligation due se fait par le geste que son objet rend : le signalement d'un arret, de sa reprise ou d'une fin de contrat ; une obligation hors DSN se dit faite.
    fn gestes(&self) -> R<Vec<GesteDEcheance>> {
        let mut gestes = Vec::new();
        if let (true, Some(o), Some(objet)) = (self.due, self.obligation.as_ref(), self.objet.as_ref()) {
            let geste = match objet {
                Objet::Arret(a) => crate::imprevus::geste_qui_fait(a, o)?,
                Objet::Fin(f) => crate::imprevus::geste_du_signalement_de_fin(f)?,
            };
            gestes.extend(geste);
        }
        if self.cochable {
            let fait = self.etat != Fait;
            let charge = ChargeFaite { cle: self.cle.clone(), fait: Some(fait) };
            let libelle = if fait { C_EST_FAIT } else { PAS_ENCORE_FAIT };
            gestes.push(GesteDeRoute::avec_cases(Route::EcheanceFaite, charge.into(), libelle, Vec::new(), ValeursDeLEcheance::default(), ChoixDeLEcheance::default()));
        }
        Ok(gestes)
    }

    /// Sa pastille : la couleur et les mots de son etat.
    fn pastille(&self) -> Pastille {
        Pastille::de(self.etat.a_l_ecran(), self.etat.mots())
    }

    /// L'echeance en rang de l'echeancier, disant `dit`.
    fn en_rang(&self, dit: Vec<String>) -> R<RangDEcheance> {
        Ok(RangDeLEcran { bloc: None, titre: self.titre.clone(), dit, pastille: Some(self.pastille()), etat: None, montre: None, dossiers: Vec::new(), gestes: self.gestes()?, deplie: None, ouvre: None, actions: Vec::new(), coche: None, redire: None })
    }
}

/// UNE ECHEANCE TELLE QUE LES ROUTES LA RENDENT (`rappels`, `echeancier`), champ par champ.
#[derive(Debug, Serialize)]
pub(crate) struct EcheanceDite {
    pub(crate) quoi: GenreDEcheance,
    pub(crate) cle: CleDEcheance,
    pub(crate) titre: String,
    pub(crate) question: String,
    pub(crate) detail: String,
    pub(crate) source: String,
    /// Le mois ou elle tombe ; `null` sans date butoir.
    pub(crate) tombe: Option<Mois>,
    pub(crate) date: Option<Jour>,
    /// Quand, en clair.
    #[serde(rename = "quand")]
    pub(crate) quand_dit: String,
    pub(crate) etat: EtatEcheance,
    pub(crate) en_retard: bool,
    /// Due maintenant : un rappel la dit.
    pub(crate) rappel: bool,
    #[serde(serialize_with = "etape_ecrite")]
    pub(crate) etape: Option<EtapeDEcheance>,
    /// Sa pastille : la couleur et les mots de son etat.
    pub(crate) pastille: Pastille,
    pub(crate) mois: Option<Mois>,
    pub(crate) annee: Option<Annee>,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub(crate) fichier: Option<std::path::PathBuf>,
    pub(crate) engagements: usize,
    pub(crate) validees: usize,
    pub(crate) salarie: Option<droit::contexte::IdSalarie>,
    pub(crate) a_saisir: Vec<String>,
    /// Une DSN : son echeance de depot, telle que `declarations::echeance_dsn` l'ecrit.
    pub(crate) echeance_depot: Option<declarations::echeance_dsn::EcheanceDite>,
    /// La fin de contrat qu'elle fait saisir (`fins-de-contrat`) : son geste mene a la premiere case qui manque
    /// (`a_saisir`). Ce que dit une obligation due est dans sa question, son detail et son echeance.
    pub(crate) fin: Option<Box<FinLue>>,
    /// Le geste qui la fait (`etapes::action` : une route du catalogue et son bouton).
    pub(crate) action: Option<crate::etapes::Action>,
    /// Les gestes que sa boite fait (`Echeance::gestes`).
    pub(crate) gestes: Vec<GesteDEcheance>,
}

/// Ce qu'une echeance lit : la compagnie, le jour, et le journal des depots (lu une fois).
pub(crate) struct Etat<'a> {
    pub(crate) ctx: &'a Contexte,
    pub(crate) compagnie: &'a VariablesDeLaCompagnie,
    pub(crate) aujourdhui: Jour,
    pub(crate) journal: std::sync::Arc<Vec<envois::journal::Ligne>>,
}

impl<'a> Etat<'a> {
    fn racine(&self) -> &Path {
        &self.ctx.racine
    }

    fn de(ctx: &'a Contexte, compagnie: &'a VariablesDeLaCompagnie) -> socle::echec::R<Etat<'a>> {
        Ok(Etat { ctx, compagnie, aujourdhui: ctx.aujourdhui, journal: envois::journal::lu(&ctx.racine).map(|j| j.lignes)? })
    }
}

/// Les echeances dues maintenant (`due`), dites, dans l'ordre ou elles se font : les rappels.
fn dues(tout: &[Echeance]) -> R<Vec<EcheanceDite>> {
    tout.iter().filter(|e| e.due).map(Echeance::dite).collect()
}

/// Ce que « Pour démarrer » a dit (`pour_demarrer`), ou son refus.
type DemarrageLu = R<(declarations::demarrage::PourDemarrer, Option<Pastille>)>;

/// `rappels` : les echeances dues maintenant (`echeances`, `due`), dans l'ordre ou elles se font, au jour de la compagnie,
/// et si la boite de l'ouverture s'ouvre, d'apres elles, ce qui est a faire ce mois-ci et ce que « Pour démarrer » a dit
/// (`demarrage` : son refus ne ferme rien, il ouvre la boite, ou il se dit).
fn rappels(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, demarrage: &DemarrageLu, rien_n_attend: RienNAttend) -> socle::echec::R<Rappels> {
    let st = Etat::de(ctx, compagnie)?;
    let tout = echeances(&st, rien_n_attend)?;
    let rappels = dues(&tout)?;
    let courant = st.aujourdhui.mois_civil();
    let demarrage_a_quelque_chose = match demarrage {
        Ok((d, _)) => !d.manques.is_empty() || d.dsn.is_some(),
        Err(_) => true,
    };
    // « Pour démarrer » se pose sous la boite quand il a quelque chose a montrer (ce que le moteur a pose compris), ou
    // pour dire son refus.
    let demarrage_se_montre = match demarrage {
        Ok((d, _)) => !d.manques.is_empty() || d.dsn.is_some() || !d.poses.is_empty(),
        Err(_) => true,
    };
    // LES MESSAGES DE L'EDITEUR que la compagnie n'a pas lus : ils ouvrent la boite. Illisibles, ils se disent et ne
    // ferment pas le reste.
    let (messages, messages_illisibles) = match crate::messages::non_lus(ctx) {
        Ok(m) => (m, None),
        Err(e) => (Vec::new(), Some(e.phrase.dite())),
    };
    let ouvrir_a_l_ouverture = !rappels.is_empty() || tout.iter().any(|e| e.a_faire_dans(courant)) || demarrage_a_quelque_chose || !messages.is_empty() || messages_illisibles.is_some();
    let ecran = ecran_de_l_ouverture(courant, tout, &rappels, &messages, messages_illisibles.as_deref(), demarrage_se_montre)?;
    let mut phrases: Vec<String> = messages_illisibles.iter().cloned().collect();
    phrases.extend(messages.iter().map(crate::messages::MessageDit::en_phrase));
    phrases.extend(rappels.iter().map(|r| {
        let quand = if r.quand_dit.is_empty() { String::new() } else { format!(" Échéance : {}.", r.quand_dit) };
        format!("{} ({}) : {} {}{}", r.titre, r.pastille.mots, r.question, r.detail, quand).replace("  ", " ")
    }));
    phrases.extend(sans_numero_conges_spectacles(ctx));
    Ok(Rappels {
        phrase: socle::phrase!("Rappels : {}.", rappels.len()),
        boite: EcranEnBoite {
            titre: format!("{} — {}", BIENVENUE, st.aujourdhui.en_clair()),
            fermer: if rappels.is_empty() { "Fermer" } else { "Plus tard" },
            se_ferme_apres_un_geste: false,
            ecran,
        },
        rappels,
        ouvrir_a_l_ouverture,
        phrases,
    })
}

/// Ce que la boite de l'ouverture dit en titre, avant le jour.
const BIENVENUE: &str = "Bienvenue sur PuppetPaie";

/// LES ECHEANCES RANGEES : « ce mois-ci », celles qui sont dues (un rappel les dit) et celles qui tombent ce mois
/// (`courant`), les plus pressees d'abord ; « a venir », les autres, sur douze mois, dans l'ordre ou elles tombent.
fn rangees(courant: Mois, tout: Vec<Echeance>) -> R<(Vec<Echeance>, Vec<Echeance>)> {
    let fin = courant.apres(MOIS_A_VENIR)?;
    let (mut ce_mois, mut a_venir) = (Vec::new(), Vec::new());
    for e in tout {
        if e.due || e.tombe == Some(courant) {
            ce_mois.push(e);
        } else if e.tombe.is_some_and(|t| courant < t && t <= fin) {
            a_venir.push(e);
        }
    }
    let ordre = |etat: EtatEcheance| match etat {
        EnRetard => 0,
        AFaire => 1,
        AVenir => 2,
        Fait => 3,
    };
    ce_mois.sort_by_cached_key(|e| (ordre(e.etat), e.rang()));
    a_venir.sort_by_key(|e| (e.tombe, e.date));
    Ok((ce_mois, a_venir))
}

/// L'ECRAN DE LA BOITE DE L'OUVERTURE, dans cet ordre : les messages de l'editeur (illisibles, ils se disent en tete) ;
/// ce qui est du (`rappels`), chacun ce qu'il demande, son geste et ceux de sa boite ; « Ce mois-ci » : ce qui y tombe
/// sans qu'un rappel le dise, ou « Rien à faire » (aucun titre quand tout ce qui est du ce mois, un rappel le dit) ;
/// « L'année qui vient », repliee, mois par mois ; et dessous, « Pour démarrer » (`demarrage` : il a quelque chose a
/// montrer). CE QUI EST FAIT NE SE RAPPELLE PAS : une echeance faite se tait, sauf celle qui se coche, qui reste pour se
/// decocher ; faite, elle ne dit plus ni quand ni quoi. UNE CHOSE SE DIT UNE FOIS : celle qu'un rappel dit n'est pas un rang
/// du mois.
fn ecran_de_l_ouverture(
    courant: Mois,
    tout: Vec<Echeance>,
    rappels: &[EcheanceDite],
    messages: &[crate::messages::MessageDit],
    messages_illisibles: Option<&str>,
    demarrage: bool,
) -> R<EcranDeLOuverture> {
    let encarts = messages_illisibles.map(|m| crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "", m)).into_iter().collect();
    let mut rangs: Vec<RangDEcheance> = messages.iter().map(crate::messages::MessageDit::en_rang).collect();
    for r in rappels {
        let dit = [&r.quand_dit, &r.question, &r.detail].into_iter().filter(|l| !l.is_empty()).cloned().collect();
        rangs.push(RangDeLEcran { actions: r.action.clone().into_iter().collect(), gestes: r.gestes.clone(), pastille: Some(r.pastille.clone()), ..RangDeLEcran::dit(r.titre.clone(), dit) });
    }
    let (ce_mois, a_venir) = rangees(courant, tout)?;
    let du_mois: Vec<RangDEcheance> = ce_mois
        .iter()
        .filter(|e| (e.etat != Fait || e.cochable) && !e.due)
        .map(|e| {
            let dit = if e.etat == Fait { Vec::new() } else { [&e.quand_dit, &e.detail].into_iter().filter(|l| !l.is_empty()).cloned().collect() };
            Ok(e.en_rang(dit)?.dans(CE_MOIS))
        })
        .collect::<R<_>>()?;
    if du_mois.is_empty() && !ce_mois.iter().any(|e| e.due) {
        rangs.push(RangDeLEcran::dit(RIEN_A_FAIRE.to_string(), Vec::new()).dans(CE_MOIS));
    }
    rangs.extend(du_mois);
    // L'annee qui vient, mois par mois, dans l'ordre ou ils viennent : ce qui tombe dans chacun (« ✓ » apres une faite).
    let mut annee: Vec<(Option<Mois>, Vec<String>)> = Vec::new();
    for e in &a_venir {
        let titre = if e.etat == Fait { format!("{} ✓", e.titre) } else { e.titre.clone() };
        match annee.iter_mut().find(|(m, _)| *m == e.tombe) {
            Some((_, t)) => t.push(titre),
            None => annee.push((e.tombe, vec![titre])),
        }
    }
    annee.sort_by_key(|(m, _)| *m);
    let replis = (!annee.is_empty())
        .then(|| crate::ecran::Depliant::de(L_ANNEE_QUI_VIENT.to_string(), annee.into_iter().map(|(m, dit)| crate::ecran::LigneDuDepliant { titre: m.map(|m| m.libelle(Graphie::Accentuee)), dit }).collect()))
        .into_iter()
        .collect();
    let dessous = demarrage.then(|| crate::ecran::LectureDessous { route: Route::PourDemarrer, charge: ChargeDuGeste::Sans(SansCharge {}), en_tete: true }).into_iter().collect();
    Ok(EcranRendu { encarts, rangs, replis, dessous, ..EcranRendu::vide() })
}

/// LES SALARIES ACTIFS DONT LA FICHE DIT QU'ILS N'ONT PAS DE NUMERO CONGES SPECTACLES (`NumeroCongesSpectacles::SansNumero`)
/// : une phrase chacun, qui dit la demarche sans rien promettre. « Tout salarié doit […] effectuer une demande
/// d'immatriculation en ligne » ; « Si le salarié est de nationalité étrangère, l'employeur doit procéder à son
/// immatriculation » (Audiens, mode d'emploi employeur :
/// `atelier/reference/sources/audiens-dsn/audiens-conges-spectacles-mode-emploi-employeur-20261030.txt`, l. 168-180).
fn sans_numero_conges_spectacles(ctx: &Contexte) -> Vec<String> {
    use droit::fiche::Lue as _;
    ctx.salaries
        .values()
        .filter(|s| !s.archivee() && s.num_conges_spectacles.dite().is_some_and(droit::fiche::NumeroCongesSpectacles::sans_numero))
        .map(|s| {
            let nom = [s.prenom_affichage.remplie(), s.nom_affichage.remplie()].into_iter().flatten().collect::<Vec<_>>().join(" ");
            format!(
                "{} n'a pas de numéro Congés Spectacles : la demande d'immatriculation à la caisse (Audiens) est à faire, en ligne par le salarié, ou par l'employeur pour un salarié de nationalité étrangère.",
                nom
            )
        })
        .collect()
}

/// `echeancier` : les memes echeances, rangees. « Ce mois-ci » : celles qui sont dues (un rappel les dit, avec leur
/// geste) et celles qui tombent ce mois ; « a venir » : les autres, sur douze mois.
fn echeancier(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, rien_n_attend: RienNAttend) -> socle::echec::R<Echeancier> {
    let st = Etat::de(ctx, compagnie)?;
    let courant = st.aujourdhui.mois_civil();
    let (ce_mois, a_venir) = rangees(courant, echeances(&st, rien_n_attend)?)?;
    let compagnie = ctx.entreprise.nommee().map(|n| n.dit().to_string());
    let (ce_mois_dit, a_venir_dit) = (socle::ecran::compte(ce_mois.len(), "échéance", "échéances"), a_venir.len());
    let phrase = match &compagnie {
        Some(c) => socle::phrase!("{} : {} ce mois-ci, {} à venir.", c, ce_mois_dit, a_venir_dit),
        None => socle::phrase!("{} ce mois-ci, {} à venir.", ce_mois_dit, a_venir_dit),
    };
    let a_faire = ce_mois.iter().filter(|x| x.a_faire_dans(courant)).count();
    let ce_mois: Vec<EcheanceDite> = ce_mois.iter().map(Echeance::dite).collect::<R<_>>()?;
    let a_venir: Vec<EcheanceDite> = a_venir.iter().map(Echeance::dite).collect::<R<_>>()?;
    let ligne = |x: &EcheanceDite| format!("{} ({}{})", x.titre, x.pastille.mots, if x.quand_dit.is_empty() { String::new() } else { format!(", {}", x.quand_dit) });
    let phrases: Vec<String> = ce_mois.iter().chain(&a_venir).map(ligne).collect();
    Ok(Echeancier {
        phrase,
        aujourdhui: st.aujourdhui,
        date_dite: st.aujourdhui.en_clair(),
        compagnie,
        idcc: ctx.entreprise.idcc.dite().cloned(),
        ce_mois,
        a_venir,
        a_faire,
        phrases,
    })
}

/// TOUT CE QUI EST DU, ET QUAND : la seule fonction qui compose les echeances, dans l'ordre ou elles se font. D'abord
/// les DPAE (elles se comptent en heures, avant la premiere heure de travail), puis les obligations nees d'un evenement
/// (quarante-huit heures pour un accident, cinq jours ouvres pour un signalement), la DSN des mois passes qui n'en ont
/// pas, les echeances annuelles (la cloture apres la DSN de decembre, l'export compta, les contributions de branche), et la DSN des douze mois qui viennent. Une echeance se tait des qu'elle est
/// faite ; aucune ne se tait parce qu'on a clique « plus tard ». `rien_n_attend` : les DPAE dues et ce que la DSN d'un
/// mois declare pour l'ancien logiciel se calculent sur les fiches, aucune valeur n'y attend d'etre saisie de nouveau.
pub(crate) fn echeances(st: &Etat, rien_n_attend: RienNAttend) -> R<Vec<Echeance>> {
    let base = echeancier_base()?;
    // Une echeance qui ne se lit pas refuse la liste, en nommant le fichier : un rappel tu serait un rappel faux (le
    // logiciel ecrit ses fichiers d'un seul coup, `socle::ecriture` ; un fichier abime l'a ete du dehors, il se refait).
    let mut out = rappels_dpae(st, rien_n_attend)?;
    out.extend(rappels_obligations(st)?);
    let reclames = mois_a_declarer(st)?;
    for m in &reclames {
        out.push(rappel_dsn(st, *m, &base.dsn, rien_n_attend)?);
    }
    out.extend(annuelles(st, &base)?);
    // La DSN du mois passe (quand elle n'est plus reclamee) et des douze qui viennent ; rien avant la premiere embauche.
    let premier = premier_mois(st.ctx)?;
    let courant = st.aujourdhui.mois_civil();
    for m in courant.precedent().jusqu_a(courant.apres(MOIS_A_VENIR)?.precedent()) {
        if reclames.contains(&m) || premier.is_some_and(|p| m < p) {
            continue;
        }
        out.push(dsn_a_venir(st, m, &base.dsn)?);
    }
    Ok(out)
}

/// Le premier mois de la compagnie (`etat_dsn::premier_mois_du`), s'il y en a un.
fn premier_mois(ctx: &Contexte) -> R<Option<Mois>> {
    etat_dsn::premier_mois_du(ctx)
}

/// La DSN d'un mois que les rappels ne reclament pas : faite, ou a venir. LA DSN D'UN MOIS SE FAIT UNE FOIS LE MOIS FINI :
/// elle declare les paies du mois et part le 5 ou le 15 du mois suivant (R. 243-6 CSS, `echeance_dsn`) ; tant que le mois
/// court ou n'est pas venu, elle est a venir.
fn dsn_a_venir(st: &Etat, mois: Mois, modele: &ModeleDsn) -> R<Echeance> {
    let echeance = declarations::echeance_dsn::de_la_compagnie(st.ctx, mois)?;
    let titre = formater(&modele.titre, &[("de_mois", socle::texte::de(&mois.libelle(Graphie::Accentuee)))])?;
    let mut e = Echeance::nouveau(GenreDEcheance::Dsn, CleDEcheance::Dsn(mois), titre, String::new(), Some(mois.suivant()));
    e.etat = if !etat_dsn::due(st.ctx, mois, None)? {
        Fait
    } else if st.aujourdhui.mois_civil() <= mois {
        AVenir
    } else if echeance.passee_au(&st.aujourdhui) {
        EnRetard
    } else {
        AFaire
    };
    e.due = false;
    e.mois = Some(mois);
    e.detail = dsn_detail(modele, &echeance)?;
    e.source = formater(&modele.source, &[])?;
    let dite = echeance.dite()?;
    e.date = Some(dite.limite.jour_de_paris());
    e.quand_dit = echeance.phrase();
    e.echeance_depot = Some(dite);
    Ok(e)
}

fn dsn_detail(modele: &ModeleDsn, echeance: &declarations::echeance_dsn::Echeance) -> R<String> {
    formater(
        &modele.detail,
        &[
            ("jour", echeance.jour.quantieme_ecrit()),
            ("mois_suivant", echeance.jour.mois_civil().libelle(Graphie::Accentuee)),
            // Une echeance qui n'est pas reportee n'a rien a dire de son report.
            ("report", echeance.pourquoi().map(|p| format!(" {}", p)).into_iter().collect()),
        ],
    )
}

/// LES ECHEANCES ANNUELLES (`echeancier-base.json`, celles de la convention de la fiche), de l'annee en cours et de la
/// suivante. La cloture de l'annee passee vient APRES sa DSN de decembre, et l'export compta avec elle.
fn annuelles(st: &Etat, base: &EcheancierBase) -> R<Vec<Echeance>> {
    let ctx = st.ctx;
    let faites = cochees(ctx)?;
    let derniere = st.aujourdhui.mois_civil().apres(MOIS_A_VENIR)?.annee();
    let premier = premier_mois(ctx)?;
    let mut out = Vec::new();
    for annee in st.aujourdhui.annee().jusqu_a(derniere) {
        for e in annuelles_de(base, ctx.entreprise.idcc.dite()) {
            if let Some(x) = annuelle(st, e, annee, &faites, premier)? {
                let export = x.quoi == GenreDEcheance::DeLAnnee(CLOTURE) && x.etat != Fait;
                out.push(x);
                if export {
                    out.extend(export_compta(st, annee.precedente()?)?);
                }
            }
        }
    }
    Ok(out)
}

/// L'export compta de l'annee passee : du des janvier, tant que l'annee n'est pas close et que l'export n'est pas a jour.
fn export_compta(st: &Etat, annee: Annee) -> R<Option<Echeance>> {
    if annee != st.aujourdhui.annee().precedente()? || crate::gestes::exercice_ecrit::export_compta_a_jour(&st.ctx.lu, Mois::du_jour(&st.ctx.aujourdhui), annee)? {
        return Ok(None);
    }
    let mut r = Echeance::nouveau(
        GenreDEcheance::DeLAnnee(EXPORT_COMPTA),
        CleDEcheance::de_l_annee(&EXPORT_COMPTA, annee),
        format!("Exporter les chiffres de {} pour la comptabilité", annee),
        "Le journal de paie de l'année, pour le logiciel de compta.".into(),
        Some(annee.suivante()?.janvier()),
    );
    r.annee = Some(annee);
    r.detail = "Une écriture par mois, équilibrée : salaires bruts et charges au débit, organismes et net à payer au crédit.".into();
    Ok(Some(r))
}

/// Une echeance annuelle de l'annee `annee` ; `None` quand elle ne concerne pas ce dossier.
fn annuelle(st: &Etat, e: &Annuelle, annee: Annee, faites: &Cochees, premier: Option<Mois>) -> R<Option<Echeance>> {
    let ctx = st.ctx;
    let cle = &e.cle;
    let precedente = annee.precedente()?;
    // La cloture d'une annee dont aucun mois n'est dans PuppetPaie (tenue ailleurs) ne concerne pas ce dossier.
    if e.fait_par == FaitPar::ExerciceClos && mois_de_l_annee(ctx, precedente)?.is_empty() {
        return Ok(None);
    }
    let trop_courte = || erreur(Classe::Manque, socle::fichiers::trop_courte("les mois de l'échéance"));
    let debut = annee.mois(*e.mois.first().ok_or_else(trop_courte)?);
    let dernier = annee.mois(*e.mois.last().ok_or_else(trop_courte)?);
    // Ce qui tombait avant l'arrivee de la compagnie ne la concerne pas.
    if premier.is_some_and(|b| dernier < b) {
        return Ok(None);
    }
    // `{jour_dsn}` : le jour de janvier ou la DSN de decembre de l'annee d'avant est due, reporte (`echeance_dsn`).
    let decembre = precedente.decembre();
    let dsn_decembre = declarations::echeance_dsn::de_la_compagnie(ctx, decembre)?;
    let valeurs = [("annee", annee.to_string()), ("annee_precedente", precedente.to_string()), ("jour_dsn", dsn_decembre.jour.quantieme_ecrit())];
    let courant = st.aujourdhui.mois_civil();
    let mut x = Echeance::nouveau(GenreDEcheance::DeLAnnee(cle.clone()), CleDEcheance::de_l_annee(cle, annee), formater(&e.titre, &valeurs)?, String::new(), Some(debut));
    x.detail = formater(&e.detail, &valeurs)?;
    x.source = e.source.clone();
    x.cochable = e.fait_par == FaitPar::Coche;
    x.annee = Some(annee);
    // Due a partir de son premier mois, en retard apres son dernier ; avant son premier mois, a venir.
    x.etat = if fait_annuel(ctx, e, annee, faites)? {
        Fait
    } else if courant < debut {
        AVenir
    } else if courant > dernier {
        EnRetard
    } else {
        AFaire
    };
    x.due = matches!(x.etat, AFaire | EnRetard);
    if *cle == CLOTURE {
        x.annee = Some(precedente);
        x.cle = CleDEcheance::de_l_annee(&CLOTURE, precedente);
        // LA CLOTURE VIENT APRES LA DSN DE DECEMBRE : tant qu'elle n'est pas partie, c'est son rappel qui parle, et la
        // cloture est a venir.
        x.quand_dit = format!("après la DSN de décembre, due {}", dsn_decembre.phrase());
        let partie = etat_dsn::du_mois(ctx, decembre, None)?;
        x.due = x.due && (partie.partie() || partie.refusee());
        x.etat = if x.etat != Fait && !x.due { AVenir } else { x.etat };
        if x.due {
            x.titre = format!("Clôturer l'exercice {}", precedente);
            x.question = format!("La DSN de décembre est passée. Figer l'année {} ?", precedente);
        }
    }
    Ok(Some(x))
}

/// Les echeances annuelles de la convention de la fiche (`idcc`) : celles qui n'en nomment aucune, et celles qui la
/// nomment.
fn annuelles_de<'a>(base: &'a EcheancierBase, idcc: Option<&'a droit::fiche::Idcc>) -> impl Iterator<Item = &'a Annuelle> {
    base.annuelles.iter().filter(move |e| e.idcc.as_ref().is_none_or(|l| idcc.is_some_and(|i| l.iter().any(|x| x == i))))
}

/// L'echeance annuelle `e` de l'annee est-elle faite : l'exercice d'avant clos, ou la compagnie l'a cochee.
fn fait_annuel(ctx: &Contexte, e: &Annuelle, annee: Annee, faites: &Cochees) -> R<bool> {
    Ok(match e.fait_par {
        FaitPar::ExerciceClos => exercice_clos(ctx, annee.precedente()?)?.is_some(),
        FaitPar::Coche => faites.fait.contains_key(&CleDEcheance::de_l_annee(&e.cle, annee)),
    })
}

// ------------------------------------------------------ l'echeancier livre

/// L'ECHEANCIER LIVRE (`donnees/echeancier-base.json`) : les phrases de la DSN mensuelle, et les echeances de
/// calendrier, chacune avec son texte. La seule lecture du fichier.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EcheancierBase {
    /// Ce qu'est le fichier.
    #[serde(deserialize_with = "socle::forme::non_lue")]
    quoi: socle::forme::NonLue,
    dsn: ModeleDsn,
    annuelles: Vec<Annuelle>,
}

/// La DSN mensuelle : son titre (`{de_mois}`), son detail (`{jour}`, `{mois_suivant}`, `{report}`), ses textes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModeleDsn {
    titre: String,
    detail: String,
    source: String,
}

/// Une echeance de calendrier : ses mois (le premier ou elle est due, le dernier apres lequel elle est en retard), son
/// titre et son detail (`{annee}`, `{annee_precedente}`, `{jour_dsn}`), son texte, qui la dit faite ; les conventions
/// qu'elle concerne (aucune : toutes).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Annuelle {
    cle: CleDAnnuelle,
    idcc: Option<Vec<droit::fiche::Idcc>>,
    mois: Vec<socle::mois::MoisDeLAnnee>,
    titre: String,
    detail: String,
    source: String,
    fait_par: FaitPar,
}

/// Qui dit une echeance annuelle faite : la cloture de l'exercice, ou la compagnie qui la coche. Une echeance n'existe
/// que s'il y a quelque chose a faire : ce qui n'est qu'une information n'en est pas une.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum FaitPar {
    ExerciceClos,
    Coche,
}

/// L'échéancier livré, rangé dans le programme, lu une fois par processus.
fn echeancier_base() -> socle::echec::R<std::sync::Arc<EcheancierBase>> {
    static CACHE: std::sync::OnceLock<std::sync::Arc<EcheancierBase>> = std::sync::OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/echeancier-base.json"), "L'échéancier livré avec le logiciel ne se lit pas : le signaler au développeur.", Ok)
        .map_err(|m| m.reclasser(Classe::Illisible))
}

// ------------------------------------------------------ ce que la compagnie a coche

/// Ce que l'utilisateur a coche dans l'echeancier, sous la racine de la compagnie.
pub(crate) const ECHEANCIER: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/echeancier.json");

/// `config/echeancier.json` : les echeances que la compagnie a dites faites (« quoi:AAAA »), quand et par qui.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cochees {
    quoi: String,
    fait: BTreeMap<CleDEcheance, Coche>,
}

/// Ce qu'est `config/echeancier.json`.
const QUOI_COCHEES: &str = "Les echeances que l'utilisateur a dites faites.";

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Coche {
    le: Jour,
    qui: String,
}

/// `config/echeancier.json`, lu : rien de coche s'il n'existe pas. La seule lecture du fichier ; `marquer_echeance` est
/// la seule ecriture.
fn cochees(ctx: &Contexte) -> socle::echec::R<Cochees> {
    let p = ECHEANCIER.dans(&ctx.racine);
    if !p.exists() {
        return Ok(Cochees { quoi: QUOI_COCHEES.to_string(), fait: BTreeMap::new() });
    }
    socle::forme::lire_fichier(&p, "Les échéances cochées de la compagnie ne se lisent pas.").map_err(|m| m.reclasser(Classe::Illisible))
}

/// Coche (ou decoche) une echeance que seule la compagnie peut dire faite : « quoi:AAAA », `quoi` une echeance annuelle
/// cochable de l'echeancier livre.
fn marquer_echeance(ctx: &Contexte, cle: &CleDEcheance, fait: bool, qui: &str) -> socle::echec::R<()> {
    let inconnue = || erreur(Classe::Refuse, socle::cite!("Echeance inconnue : {}.", socle::fichiers::repr(&cle.to_string())));
    let CleDEcheance::DeLAnnee { quoi, annee } = cle else { return Err(inconnue()) };
    let base = echeancier_base()?;
    let Some(e) = base.annuelles.iter().find(|x| x.cle == *quoi) else {
        return Err(inconnue());
    };
    if e.fait_par != FaitPar::Coche {
        let titre = formater(&e.titre, &[("annee", annee.to_string()), ("annee_precedente", annee.precedente()?.to_string()), ("jour_dsn", String::new())])?;
        return Err(erreur(Classe::Refuse, socle::cite!("« {} » ne se coche pas : le logiciel le voit fait quand c'est fait.", titre)));
    }
    let mut c = cochees(ctx)?;
    if fait {
        c.fait.insert(cle.clone(), Coche { le: ctx.aujourdhui, qui: qui.to_string() });
    } else {
        c.fait.remove(cle);
    }
    c.quoi = QUOI_COCHEES.to_string();
    let p = ECHEANCIER.dans(&ctx.racine);
    if let Some(parent) = p.parent() {
        crate::fiches::creer_dossier(parent)?;
    }
    socle::ecriture::ecrire_json(&p, &c, 2).map_err(|e| e.reclasser(Classe::Disque))
}

/// `{nom}` remplace, `{{` et `}}` s'ecrivent `{` et `}`.
fn formater(modele: &str, valeurs: &[(&str, String)]) -> R<String> {
    let mut out = String::new();
    let mut it = modele.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' if it.peek() == Some(&'{') => {
                it.next();
                out.push('{');
            }
            '}' if it.peek() == Some(&'}') => {
                it.next();
                out.push('}');
            }
            '{' => {
                let mut nom = String::new();
                loop {
                    match it.next() {
                        Some('}') => break,
                        Some(x) => nom.push(x),
                        None => return Err(erreur(Classe::Illisible, "une accolade ouverte n'est pas fermée avant la fin du texte")),
                    }
                }
                let v = valeurs.iter().find(|(k, _)| *k == nom).ok_or_else(|| socle::fichiers::manque(&nom))?;
                out.push_str(&v.1);
            }
            '}' => return Err(erreur(Classe::Illisible, "une accolade fermée n'a pas été ouverte")),
            c => out.push(c),
        }
    }
    Ok(out)
}

// -------------------------------------------------------------- l'exercice

/// La cloture de l'annee (ou `None`).
pub(crate) fn exercice_clos(ctx: &Contexte, annee: Annee) -> R<Option<documents::sorties_du_mois::ExerciceNote>> {
    Ok(documents::sorties_du_mois::lire_exercices(&ctx.racine)?.de(annee).cloned())
}

/// Les mois de l'annee connus du dossier.
pub(crate) fn mois_de_l_annee(ctx: &Contexte, annee: Annee) -> R<Vec<Mois>> {
    let mut v: Vec<Mois> = super::ouverture::mois_connus(&ctx.lu, Mois::du_jour(&ctx.aujourdhui))?.into_iter().map(|m| m.0).filter(|m| m.annee() == annee).collect();
    v.sort();
    Ok(v)
}

// ------------------------------------------------------- la DSN des mois

/// Le mois le plus recent dont la DSN reelle est partie et n'a pas ete
/// refusee -- passee, ou en attente de son bilan.
fn derniere_dsn_passee(st: &Etat) -> R<Option<Mois>> {
    let mois: BTreeSet<Mois> = envois::journal::filtrer(&st.journal, Some(documents::Acte::Dsn), None, Some(socle::mode::Mode::Reel)).filter(|l| l.accepte() && !l.signalement()).filter_map(|l| l.mois()).collect();
    let mut passes = Vec::new();
    for m in mois {
        if !etat_dsn::du_mois(st.ctx, m, None)?.a_faire() {
            passes.push(m);
        }
    }
    Ok(passes.into_iter().max())
}

/// Les mois dont la DSN manque -- ou a ete refusee --, du plus ancien au plus
/// recent : depuis le mois qui suit la derniere DSN passee jusqu'au mois d'avant
/// aujourd'hui. Sans aucune DSN au journal : le seul mois d'avant -- on ne va pas
/// reclamer cinq ans d'histoire a une compagnie qui commence.
fn mois_a_declarer(st: &Etat) -> R<Vec<Mois>> {
    let dernier = st.aujourdhui.mois_civil().precedent();
    let depuis = derniere_dsn_passee(st)?;
    let mut premier = match depuis {
        Some(d) => d.suivant(),
        None => dernier,
    };
    if let (Some(borne), None) = (premier_mois(st.ctx)?, &depuis) {
        premier = premier.max(borne);
    }
    let mut out = Vec::new();
    for m in premier.jusqu_a(dernier) {
        if etat_dsn::due(st.ctx, m, None)? {
            out.push(m);
        }
    }
    Ok(out)
}

/// LES MOIS QUI ONT QUELQUE CHOSE A FAIRE au jour `aujourdhui`, du plus ancien au plus recent : ceux que la saisie
/// touche (`Stock::mois_saisis`), et ceux dont la DSN est reclamee sans engagement (`mois_a_declarer` : une DSN sans
/// individu, cahier technique DSN 2026.1, § 2.4). Le mois a ouvrir et l'horloge de la compagnie fictive les parcourent.
pub(crate) fn mois_a_parcourir(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, aujourdhui: Jour) -> socle::echec::R<Vec<Mois>> {
    let mut mois = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(Mois::du_jour(&ctx.aujourdhui))?;
    let st = Etat { ctx, compagnie, aujourdhui, journal: envois::journal::lu(&ctx.racine)?.lignes };
    mois.extend(mois_a_declarer(&st)?);
    mois.sort();
    mois.dedup();
    Ok(mois)
}

/// `(nom, chemin)` de la DSN mensuelle du dossier du mois, la premiere dans l'ordre de
/// `crate::etapes::ordre_de_depot` ; une DSN qui ne se lit pas se refuse.
fn dsn_deposable(st: &Etat, mois: Mois) -> R<Option<(String, std::path::PathBuf)>> {
    // Le mois n'est ecrit que si le moteur a note sa DSN mensuelle (`depart::mois_ecrit`, le critere de l'horloge
    // et de l'accueil) : un fichier DSN qu'il n'a pas note ne fait pas « le mois est ecrit ».
    if !crate::gestes::depart::mois_ecrit(st.racine(), mois)? {
        return Ok(None);
    }
    let (sorties, dossier) = (documents::sorties_du_mois::SortiesDuMois::du_mois(st.racine(), mois)?, documents::PieceDuMois::Dsn.dossier());
    let mut fichiers = Vec::new();
    for n in sorties.noms(dossier)? {
        let nom = n.texte().to_string();
        if !nom.to_lowercase().ends_with(".dsn") {
            continue;
        }
        let c = sorties.fichier_liste(dossier, &n)?;
        // LA MENSUELLE, PAS UN SIGNALEMENT : un signalement d'arret ou de fin ecrit apres la DSN du mois, dans le meme
        // dossier, n'est pas « la DSN a deposer » du rappel ; une DSN dont l'en-tete ne dit pas tout non plus : elle ne
        // part pas.
        let ordre = crate::etapes::ordre_de_depot(st.racine(), &nom, &c)?;
        if ordre.0 == crate::etapes::RangDeDepot::Mensuelle {
            fichiers.push((ordre, nom, c));
        }
    }
    fichiers.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(fichiers.into_iter().next().map(|(_, nom, c)| (nom, c)))
}

/// Combien d'engagements le mois montre, et combien sont valides.
fn engagements_valides(ctx: &Contexte, mois: Mois) -> R<(usize, usize)> {
    let valides = engagement::etats::valides_du_mois(ctx, mois)?;
    Ok((valides.len(), valides.iter().filter(|v| **v).count()))
}

fn rappel_dsn(st: &Etat, le_mois: Mois, modele: &ModeleDsn, rien_n_attend: RienNAttend) -> R<Echeance> {
    let mois = le_mois;
    let lib = le_mois.libelle(Graphie::Accentuee);
    let mut r = Echeance::nouveau(
        GenreDEcheance::Dsn,
        CleDEcheance::Dsn(mois),
        format!("Il est temps d'envoyer la DSN {}", socle::texte::de(&lib)),
        format!("Avez-vous bien fini les paies {} ?", socle::texte::de(&lib)),
        Some(le_mois.suivant()),
    );
    r.mois = Some(le_mois);
    // L'echeance : `echeance_dsn`, le 5 ou le 15 du mois suivant selon l'effectif, reporte au jour ouvre suivant un
    // samedi, un dimanche ou un jour ferie (R. 133-14, I), a midi. Passee, ce n'est plus un rappel, c'est un retard --
    // et on le dit.
    let echeance = declarations::echeance_dsn::de_la_compagnie(st.ctx, le_mois)?;
    r.etat = if echeance.passee_au(&st.aujourdhui) { EnRetard } else { AFaire };
    let dite = echeance.dite()?;
    r.date = Some(dite.limite.jour_de_paris());
    r.quand_dit = echeance.phrase();
    r.source = formater(&modele.source, &[])?;
    r.echeance_depot = Some(dite);

    if !engagement::stock::Stock::du_dossier(&st.ctx.racine, &st.ctx.lu.catalogues)?.a_une_saisie(mois)? {
        r.etape = Some(EtapeDEcheance::ASaisir);
        r.detail = format!(
            "Aucun engagement saisi pour {}. S'il n'y a eu aucun cachet, une DSN « néant » se dépose quand même : le mois s'écrit vide, puis se dépose.",
            lib
        );
        return Ok(r);
    }
    let (engagements, validees) = engagements_valides(st.ctx, mois)?;
    r.engagements = engagements;
    r.validees = validees;

    let etat = etat_dsn::du_mois(st.ctx, mois, None)?;
    if etat.refusee() {
        r.etape = Some(EtapeDEcheance::ACorriger);
        let motif = match etat.anomalies.as_deref() {
            Some(a) if !a.is_empty() => a.join(" ; "),
            _ => "motif non lu".to_string(),
        };
        r.detail = format!("La DSN de {} a été REFUSÉE : {}. À corriger et à renvoyer.", lib, motif);
        return Ok(r);
    }

    let s = |n: usize| if n == 1 { "" } else { "s" };
    if let Some((nom, chemin)) = dsn_deposable(st, mois)? {
        r.etape = Some(EtapeDEcheance::ADeposer);
        r.detail = format!(
            "{} engagement{}, {} validé{}. Le mois est écrit ({}) ; la DSN n'est pas partie.",
            r.engagements,
            s(r.engagements),
            r.validees,
            s(r.validees),
            nom
        );
        r.fichier = Some(chemin);
    } else {
        r.etape = Some(EtapeDEcheance::AProduire);
        r.detail = format!(
            "{} engagement{} saisi{}, {} validé{}. Le mois n'est pas encore écrit : bulletins, DSN et le reste s'écrivent d'abord, puis la DSN se dépose.",
            r.engagements,
            s(r.engagements),
            s(r.engagements),
            r.validees,
            s(r.validees)
        );
    }
    if r.engagements != 0 && r.validees < r.engagements {
        let reste = r.engagements - r.validees;
        r.detail.push_str(&format!(" Il reste {} engagement{} non validé{}.", reste, s(reste), s(reste)));
    }
    ajouter_les_mois_de_l_ancien_logiciel(st, mois, &mut r, rien_n_attend)?;
    Ok(r)
}

/// Ce que la DSN de `mois` declare en plus pour les mois dont l'ancien logiciel a depose la DSN, dit comme la page Paie
/// le dit (`import::mois::dsn_de_l_ancien_logiciel`).
fn ajouter_les_mois_de_l_ancien_logiciel(st: &Etat, mois: Mois, r: &mut Echeance, rien_n_attend: RienNAttend) -> R<()> {
    for m in engagement::stock::Stock::du_dossier(&st.ctx.racine, &st.ctx.lu.catalogues)?.mois_saisis(Mois::du_jour(&st.ctx.aujourdhui))?.into_iter().filter(|&m| m < mois) {
        let Some(d) = import::mois::dsn_de_l_ancien_logiciel(st.ctx, st.compagnie, m, rien_n_attend)? else { continue };
        if mois == d.porteur && d.engagements > 0 {
            let lib = m.libelle(Graphie::Accentuee);
            r.detail.push_str(&format!(" {} : {}", socle::texte::capitaliser(&lib), d.phrase.dite()));
        }
    }
    Ok(())
}

// ------------------------------------------------------ les obligations dues

/// CE QUI EST DU, A L'OUVERTURE : toute obligation que `obligations.rs` dit a faire ou en retard -- la
/// fin d'un contrat qui se signale, et ce qu'un arret fait naitre (le signalement d'arret ou de reprise anticipee, la
/// declaration d'accident du travail ou de trajet sous quarante-huit heures, l'attestation de salaire du deuil d'enfant).
/// UN SEUL MECANISME : chaque obligation devient un rappel par `rappel_d_obligation`, qui porte l'obligation telle que le
/// moteur l'a calculee (sa date butoir, son etat, sa phrase, ses textes) et ce sur quoi elle porte (`objet` : la fin de
/// contrat de la route `fins-de-contrat`, ou l'arret resume comme la route `imprevus` le resume) -- la page en tire le meme
/// geste que dans la colonne du mois. Le plus presse d'abord : en retard, puis par date butoir.
///
/// Ils se taisent des que la chose est faite -- le depot REEL du signalement note au journal, la declaration ou
/// l'attestation dite faite (`accident-declare`, `attestation-declare`) --, jamais parce qu'on a clique « plus tard ».
/// Ce qui n'est pas encore du (`a_venir`), ce qui est a la charge du salarie (la maladie professionnelle) et ce dont le
/// delai ne se compte pas (`indetermine` : il n'a pas de date butoir ; la colonne du mois le montre) ne s'y rappellent pas.
fn rappels_obligations(st: &Etat) -> R<Vec<Echeance>> {
    let mut out = Vec::new();

    // LES FINS DE CONTRAT : celles du mois passe et du mois en cours, deja finies (`crate::imprevus::fins_a_signaler`, la
    // meme liste que la colonne du mois), et celles d'avant dont le signalement est en retard (`fins_en_retard_avant`). Un CDD
    // d'usage infra DSN mensuelle arrive a son terme (031) n'en fait pas partie. Une carte a corriger n'a rien a rappeler :
    // la colonne du mois la montre.
    let mois = st.aujourdhui.mois_civil();
    let precedent = mois.precedent();
    let mut fins = crate::imprevus::fins_en_retard_avant(st.ctx, precedent, st.aujourdhui)?;
    for m in [precedent, mois] {
        fins.extend(crate::imprevus::fins_a_signaler(st.ctx, m, st.aujourdhui)?);
    }
    for f in fins.into_iter().filter_map(FinASignaler::lue) {
        if f.contrat.fin() > st.aujourdhui {
            continue; // il n'a pas encore pris fin
        }
        if !du(&f.obligation) {
            continue;
        }
        let salarie = f.salarie.to_string();
        let numero = match &f.numero {
            Some(n) => format!("Le contrat {}", n),
            None => "Le contrat sans numéro".to_string(),
        };
        let a_saisir: Vec<String> = f.a_saisir.iter().map(crate::imprevus::phrase_du_manque).collect();
        let mut r = rappel_d_obligation(
            &f.obligation,
            CleDEcheance::DuSalarie { quoi: QuoiDuSalarie::FinContrat, salarie: f.salarie.clone(), jour: f.contrat.fin() },
            format!("Signaler la fin du contrat de {}", salarie),
            format!("{} s'est terminé le {}.", numero, f.contrat.fin().jj_mm_aaaa()),
            Objet::Fin(Box::new(f.clone())),
        )?;
        r.mois = Some(f.mois);
        r.salarie = Some(f.salarie.clone());
        r.etape = Some(if a_saisir.is_empty() { EtapeDEcheance::AProduire } else { EtapeDEcheance::ASaisir });
        if !a_saisir.is_empty() {
            r.detail.push_str(&format!(" À saisir d'abord, dans la carte du contrat : {}", a_saisir.join(" ")));
        }
        r.a_saisir = a_saisir;
        out.push(r);
    }

    // CE QU'UN ARRET FAIT NAITRE : tous les arrets du magasin des imprevus (`crate::metier::imprevus::tous_les_arrets`), leurs
    // obligations comptees par `obligations::de_l_arret` au jour du rappel, ce qui en est parti lu une fois
    // (`obligations::ce_qui_est_parti`). Un arret dont ce qui est parti ne se lit pas a un rappel qui dit pourquoi, a la
    // place de ses signalements, qu'on ne sait pas dus ; il ne ferme pas les rappels des autres.
    let arrets = crate::metier::imprevus::tous_les_arrets(st.ctx)?;
    if !arrets.is_empty() {
        let n = crate::metier::imprevus::nomenclatures()?;
        let suivi = crate::obligations::Suivi::lire(st.ctx)?;
        for a in &arrets {
            let envois = crate::obligations::ce_qui_est_parti(st.ctx, &engagement::imprevus::Imprevu::Arret(a.clone()))?;
            let obligations = crate::obligations::de_l_arret(st.ctx, a, envois.as_deref(), &suivi, st.aujourdhui)?;
            let illisible = envois.as_ref().err().map(|e| e.phrase.dite());
            if illisible.is_none() && !obligations.iter().any(du) {
                continue;
            }
            let resume = crate::imprevus::resume_d_arret_complet(st.ctx, st.compagnie, &n, a, envois, obligations)?;
            let nom = st.ctx.nomme(&a.salarie).dit().to_string();
            let dernier = a.dernier_jour_travaille;
            if let Some(pourquoi) = illisible {
                let mut r = Echeance::nouveau(
                    GenreDEcheance::Obligation,
                    CleDEcheance::DuSalarie { quoi: QuoiDuSalarie::PartiIllisible, salarie: a.salarie.clone(), jour: dernier },
                    format!("{} — {}", PARTI_ILLISIBLE_TITRE, nom),
                    format!("{}.", resume.en_clair()),
                    None,
                );
                r.detail = pourquoi;
                r.mois = Some(dernier.mois_civil());
                r.salarie = Some(a.salarie.clone());
                r.objet = Some(Objet::Arret(Box::new(resume.clone())));
                out.push(r);
            }
            for o in resume.obligations().iter().filter(|o| du(o)) {
                let mut r = rappel_d_obligation(
                    o,
                    CleDEcheance::DuSalarie { quoi: QuoiDuSalarie::Obligation(o.cle), salarie: a.salarie.clone(), jour: dernier },
                    format!("{} — {}", o.libelle, nom),
                    format!("{}.", resume.en_clair()),
                    Objet::Arret(Box::new(resume.clone())),
                )?;
                r.mois = Some(dernier.mois_civil());
                r.salarie = Some(a.salarie.clone());
                out.push(r);
            }
        }
    }

    // Le plus presse d'abord : ce qui est en retard, puis par date butoir (le tri est stable : a butoir egale, l'ordre
    // de lecture reste).
    out.sort_by_key(|r| (r.etat != EnRetard, r.date));
    Ok(out)
}

/// Une obligation due : a faire, ou en retard.
fn du(o: &crate::obligations::Obligation) -> bool {
    o.etat.du()
}

/// Le rappel d'une obligation : son titre, sa question, et ce que le moteur en a calcule -- la date butoir (`jour`), le
/// retard, la phrase -- ; `objet` : ce sur quoi elle porte, que la page repasse au geste qui la fait.
fn rappel_d_obligation(o: &crate::obligations::Obligation, cle: CleDEcheance, titre: String, question: String, objet: Objet) -> R<Echeance> {
    // La date butoir, quand le delai se compte ; une obligation sans date butoir ne tombe dans aucun mois.
    let butoir = o.jour_butoir();
    let mut r = Echeance::nouveau(GenreDEcheance::Obligation, cle, titre, question, butoir.map(|j| j.mois_civil()));
    r.etat = if o.etat == crate::obligations::EtatDObligation::EnRetard { EnRetard } else { AFaire };
    r.etape = Some(EtapeDEcheance::DUneObligation(o.etat));
    if let Some(j) = butoir {
        r.le(&j);
    }
    r.detail = match o.delai.as_deref() {
        Some(delai) if !delai.is_empty() => format!("Délai : {}. {}", delai, o.phrase),
        _ => o.phrase.clone(),
    };
    r.obligation = Some(o.clone());
    r.objet = Some(objet);
    Ok(r)
}

// ------------------------------------------------------------- les DPAE


/// Les DPAE a envoyer : celles des engagements valides (`etapes::Moteur::embauches_a_declarer`), dues huit jours avant
/// l'embauche et a venir avant, celles en retard comprises. Une par jour d'embauche, avec la charge de
/// son depot si elle est testee -- le bouton ouvre alors directement ce depot. Se tait
/// des que la DPAE reelle est au journal.
fn rappels_dpae(st: &Etat, rien_n_attend: RienNAttend) -> R<Vec<Echeance>> {
    let aujourdhui = st.aujourdhui;
    let mut jours: BTreeMap<(Mois, Jour), Vec<crate::etapes::DpaeDue>> = BTreeMap::new();
    for e in crate::etapes::Moteur::nouveau(st.ctx, st.compagnie).embauches_a_declarer(None, rien_n_attend)? {
        jours.entry((e.mois, e.contrat.debut())).or_default().push(e);
    }

    let mut out = Vec::new();
    for ((mois, jour), groupe) in jours {
        let retard = jour < aujourdhui;
        // LA DPAE PART « AU PLUS TOT DANS LES HUIT JOURS PRECEDANT LA DATE PREVISIBLE DE L'EMBAUCHE » (code du travail
        // R1221-4, `atelier/reference/sources/code-du-travail/xml/R1221-4.xml`) : avant, elle est a venir.
        let au_plus_tot = jour.avant(socle::date::Duree::jours(8))?;
        let a_venir = aujourdhui < au_plus_tot;
        let noms = groupe
            .iter()
            .map(|e| match &e.spectacle {
                Some(s) => format!("{} ({})", e.nom, s),
                None => e.nom.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ");
        let quand = if retard {
            format!("L'embauche a commencé le {} : la DPAE est EN RETARD, à envoyer tout de suite.", jour.jj_mm_aaaa())
        } else if jour == aujourdhui {
            "L'embauche est aujourd'hui : la DPAE doit partir avant la première heure de travail.".to_string()
        } else if a_venir {
            format!("Elle part au plus tôt le {}, huit jours avant l'embauche, et avant la première heure de travail.", au_plus_tot.jj_mm_aaaa())
        } else {
            format!("Elle doit partir avant la première heure de travail — il reste {}.", socle::date::Duree::ecoulee(&aujourdhui, &jour))
        };
        let mut r = Echeance::nouveau(
            GenreDEcheance::Dpae,
            CleDEcheance::Dpae(jour),
            format!("DPAE à envoyer — embauche du {}", jour.jj_mm_aaaa()),
            format!("Pas de trace d'envoi pour : {}.", noms),
            Some(jour.mois_civil()),
        );
        r.mois = Some(mois);
        r.le(&jour);
        r.quand_dit = format!("avant la première heure de travail, le {}", jour.jj_mm_aaaa());
        r.detail = quand;
        r.etat = if retard {
            EnRetard
        } else if a_venir {
            AVenir
        } else {
            AFaire
        };
        r.due = !a_venir;
        r.engagements = groupe.len();
        out.push(r);
    }
    Ok(out)
}

/// LES ACCES AUX ORGANISMES (les mots de passe et les comptes du coffre, `coffre::coffre_etat_de_la_fiche`) : aucun ne bloque.
/// On configure, on saisit, on fabrique la DPAE et la DSN sans eux ; ils servent a envoyer depuis le logiciel, et chacun
/// est un choix. « Pour demarrer » propose ceux qui ne sont pas poses, avec ce qu'ils permettent (`sinon` : ce qui se
/// fait sans eux) ; une compagnie dont rien ne part (envois simules, ou la demo : `bridage::branchement`) n'en propose
/// aucun et le dit, une fois.
fn acces_proposes(ctx: &Contexte) -> socle::echec::R<(Vec<Manque>, Option<(Pose, Pastille)>)> {
    use envois::branchement::Branchement;
    let (texte, mots) = match compagnie::bridage::branchement(&ctx.racine)? {
        Branchement::Monde => ("", ""),
        Branchement::Simulateur => ("Les envois de cette compagnie sont simulés : rien ne part, ses mots de passe et ses comptes ne se demandent pas.", "simulé"),
        Branchement::Message(_) => ("Dans la démo, rien ne part de cette compagnie : ses mots de passe et ses comptes ne se demandent pas.", "démo"),
    };
    if !mots.is_empty() {
        let sans_objet = Pose { cle: "acces".into(), libelle: "Les accès aux organismes".into(), texte: texte.into(), remplir: CaseARemplir::page(OuRemplir::Coffre) };
        return Ok((Vec::new(), Some((sans_objet, Pastille::de(socle::ecran::EtatDEcran::Information, mots)))));
    }
    let etat = super::coffre::coffre_etat_de_la_fiche(&ctx.racine, &ctx.entreprise)?;
    let mut out = Vec::new();
    for s in etat.services {
        if (s.pose || s.environnement) && s.identifiant.manque.is_empty() {
            continue;
        }
        out.push(acces_propose(format!("acces.{}", s.service), s.libelle.to_string(), format!("{} depuis le logiciel", s.sert_a), "vous le faites vous-même, hors du logiciel"));
    }
    // Le Drive de la sauvegarde : se lie au meme endroit (« Lier le Drive »), sans reseau pour le savoir. Le jeton
    // scelle existe ou non, sans l'ouvrir.
    if super::coffre::lie_le(&ctx.racine)?.is_none() {
        out.push(acces_propose("acces.google".into(), "Google Drive".into(), "sauvegarder la compagnie dans votre Drive".into(), "rien ne se sauvegarde hors de ce poste"));
    }
    Ok((out, None))
}

/// UN ACCES PROPOSE, une ligne de « Pour demarrer » (`declarations::demarrage::route`, qui y ajoute sa phrase) : ce qu'il
/// permet (`utile`), ce qui se fait sans lui (`sinon`), ou il se pose (l'onglet du coffre, aucune case).
fn acces_propose(cle: String, libelle: String, utile: String, sinon: &str) -> Manque {
    Manque::utile(cle, libelle, utile, sinon, CaseARemplir::page(OuRemplir::Coffre), String::new())
}

/// Une pose de « Pour demarrer » et sa pastille.
#[derive(Debug, Serialize)]
struct PoseVue {
    #[serde(flatten)]
    pose: Pose,
    pastille: Pastille,
}

/// UNE LIGNE DE « POUR DEMARRER », AVEC LES GESTES QUE SON « ENREGISTRER » JOUE (`a_enregistrer`) : l'effectif de
/// chaque annee qu'elle demande (`Manque::effectifs`), une case chacune, que la page dessine sur la ligne depuis la fiche
/// de la route (`js/avance.js`, `casesDuGeste`) et que « Enregistrer » envoie avec les cases des fiches, comme si elle
/// avait ete tapee (Léandre, 21/11/2026 : « il faut que ça se valide automatiquement quand on met Enregistrer »).
///
/// La ligne ne porte que ce que la page en montre : son libelle, l'endroit de sa case et son lien (`remplir`), le
/// salarie ou le spectacle sous lequel elle se range (`qui`), ce qu'elle sert (`pour`), la valeur que le moteur
/// propose, et ou trouver la valeur (`trouver`) quand elle mene a sa place : une case rendue le dit dans son aide.
#[derive(Debug, Serialize)]
struct ManqueVu {
    libelle: String,
    #[serde(flatten, serialize_with = "declarations::demarrage::remplir_ecrite")]
    remplir: CaseARemplir,
    #[serde(skip_serializing_if = "Option::is_none")]
    qui: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pour: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    propose: Option<declarations::demarrage::ValeurProposee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trouver: Option<String>,
    /// Les gestes de l'effectif, et la case a remplir ici : l'ecran les prend (`ecran_pour_demarrer`).
    #[serde(skip)]
    a_enregistrer: Vec<crate::imprevus::GesteDeRoute<crate::fiches::ChargeEffectif, EffectifDeDepart, SansChoix>>,
    /// LA CASE A REMPLIR ICI D'UNE LIGNE QUI NOMME UN SPECTACLE OU UN SALARIE, OU UNE CASE DE L'ENTREPRISE, et ce qui
    /// l'enregistre (`redire::CaseDUneFiche` : `case`, `enregistrer`) : sa valeur est celle que le moteur propose
    /// (`propose`), sinon celle de la fiche ; une ecriture par fiche.
    #[serde(skip)]
    ici: Option<crate::redire::CaseDUneFiche>,
}

/// Ce que la case de l'effectif montre d'abord : l'effectif que les paies reprises donnent, s'il se propose.
#[derive(Debug, Serialize)]
struct EffectifDeDepart {
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    valeur: Option<socle::grandeurs::Effectif>,
}

/// Aucune case de l'effectif ne se choisit dans une liste.
#[derive(Debug, Serialize)]
struct SansChoix {}

impl ManqueVu {
    /// Chaque annee que la ligne demande (`Manque::effectifs`, un par annee) : sa case, pre-remplie de ce que les paies
    /// reprises donnent, et sa phrase. `listes` : celles de la fiche d'un salarie, lues une fois pour toutes les lignes.
    fn de(ctx: &Contexte, listes: &std::cell::OnceCell<crate::fiches::ListesDuSalarie>, mut manque: Manque) -> socle::echec::R<ManqueVu> {
        // Ce que la case montre d'abord : ce que le moteur propose, sinon ce que la ligne ouvre (`Manque::depart`), sinon
        // ce que la fiche ecrit.
        let proposee = manque.propose.as_ref().and_then(droit::fiche::ValeurDeCase::de).or_else(|| manque.depart.clone());
        let fiche = manque.fiche();
        let case_rendue = match (&manque.remplir.ou, &manque.case) {
            (OuRemplir::Spectacle { cle: s, .. }, Some(chemin)) => match ctx.spectacles.get(s) {
                Some(f) => {
                    let valeur = proposee.or_else(|| f.valeur_ecrite(chemin.champ));
                    crate::fiches::case_a_remplir(ctx, listes, FicheAJuger::Spectacle(f), chemin, valeur, &|k, ch| f.ecrite_au_chemin(k, ch))?
                }
                None => None,
            },
            (OuRemplir::Salarie { cle: s, .. }, Some(chemin)) => match ctx.salaries.get(s) {
                Some(f) => {
                    let f = &f.champs;
                    let valeur = proposee.or_else(|| f.valeur_ecrite(chemin.champ));
                    crate::fiches::case_a_remplir(ctx, listes, FicheAJuger::Salarie(f), chemin, valeur, &|k, ch| f.ecrite_au_chemin(k, ch))?
                }
                None => None,
            },
            (OuRemplir::Entreprise, Some(chemin)) => {
                let e = &ctx.entreprise;
                let valeur = proposee.or_else(|| e.valeur_ecrite(chemin.champ));
                crate::fiches::case_a_remplir(ctx, listes, FicheAJuger::Entreprise(e), chemin, valeur, &|k, ch| e.ecrite_au_chemin(k, ch))?
            }
            (
                OuRemplir::Spectacle { .. }
                | OuRemplir::Salarie { .. }
                | OuRemplir::Entreprise
                | OuRemplir::Metiers
                | OuRemplir::Organismes
                | OuRemplir::ModelesContrat
                | OuRemplir::Rubriques
                | OuRemplir::Identite
                | OuRemplir::Coffre
                | OuRemplir::Import
                | OuRemplir::PlanComptable,
                _,
            ) => None,
        };
        let a_enregistrer = std::mem::take(&mut manque.effectifs)
            .into_iter()
            // L'EFFECTIF D'UNE ANNEE, en geste que « Enregistrer » joue : sa case (la valeur), ce qu'elle montre d'abord
            // (ce que les paies reprises donnent ; vide sinon) et sa phrase (d'ou vient la valeur, ou pourquoi aucune ne se
            // propose). Une case vide n'envoie rien.
            .map(|e| {
                crate::imprevus::GesteDeRoute::avec_cases(
                    Route::Effectif,
                    crate::fiches::ChargeEffectif { annee: Some(e.annee), valeur: None },
                    EFFECTIF_DE_L_ANNEE,
                    vec![cle!(crate::fiches::ChargeEffectif, valeur)],
                    EffectifDeDepart { valeur: e.valeur },
                    SansChoix {},
                )
                .disant(vec![e.phrase])
            })
            .collect();
        let ici = match (case_rendue, fiche) {
            (Some(c), Some(f)) => Some(crate::redire::CaseDUneFiche::de(&f, c)),
            _ => None,
        };
        Ok(ManqueVu {
            trouver: ici.is_none().then_some(manque.trouver),
            libelle: manque.libelle,
            remplir: manque.remplir,
            qui: manque.qui,
            pour: manque.pour,
            propose: manque.propose,
            a_enregistrer,
            ici,
        })
    }
}

/// `pour-demarrer` (`declarations::demarrage::PourDemarrer`), chaque ligne avec ses gestes, chaque pose avec sa
/// pastille.
#[derive(Debug, Serialize)]
struct PourDemarrerVu {
    phrase: Phrase,
    phrases: Vec<String>,
    manques: Vec<ManqueVu>,
    /// Ce qu'une DSN pourrait donner, quand l'import n'en a repris aucune (`declarations::demarrage::ParUneDsn`).
    #[serde(skip_serializing_if = "Option::is_none")]
    dsn: Option<declarations::demarrage::ParUneDsn>,
    poses: Vec<PoseVue>,
    /// Ce que l'ecran en montre (`ecran_pour_demarrer`).
    #[serde(flatten)]
    ecran: EcranPourDemarrer,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les echeances de l'annee que le moteur nomme : la cloture est une echeance de l'echeancier livre ; l'export
    /// comptable n'en est pas une (deux echeances porteraient sa cle).
    #[test]
    fn les_echeances_du_moteur_sont_celles_de_l_echeancier() -> R<()> {
        let base = echeancier_base()?;
        let livree = |c: &CleDAnnuelle| base.annuelles.iter().any(|e| e.cle == *c);
        assert!(livree(&CLOTURE));
        assert!(!livree(&EXPORT_COMPTA));
        Ok(())
    }
}

/// Le libelle du geste qui enregistre l'effectif d'une annee (son annee est dans sa charge, et dans sa phrase).
const EFFECTIF_DE_L_ANNEE: crate::affiche::Affiche = crate::affiche::Affiche::new("L'effectif");
