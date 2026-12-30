//! LES IMPREVUS D'UN SALARIE : ce qui arrive a un contrat en cours et le suspend -- un ARRET de travail
//! (bloc S21.G00.60, son signalement 04/05) ou une SUSPENSION d'une autre sorte (bloc S21.G00.65 : conge parental,
//! sabbatique, sans solde...). Un imprevu se saisit UNE FOIS, sur le salarie et le contrat qu'il suspend, avec ses dates ;
//! le moteur en tire tout le reste, mois par mois :
//!
//! - la ligne de paie d'un permanent (`lignes_du_mois`) : le salaire des jours couverts retire, le maintien de salaire
//!   saisi sur l'arret verse ; la saisie du mois n'a plus d'absence a taper ;
//! - le bloc 65 de chaque DSN dont le mois croise la suspension (`suspensions_du_mois`), comme le bloc 60 l'est deja
//!   pour l'arret (`arrets_du_mois`) : « en cas de suspension supra-mensuelle, la suspension doit etre declaree dans
//!   toutes les DSN mensuelles dont le Mois Principal declare presente une periode commune avec la suspension »
//!   (cahier technique DSN 2026.1, bloc S21.G00.60 p. 265 et bloc S21.G00.65 p. 281,
//!   `atelier/reference/norme-dsn/texte/bloc-S21.G00.60.txt` et `bloc-S21.G00.65.txt`) ; un imprevu saisi apres le
//!   depart de la DSN de ses mois se declare dans la DSN suivante (`declarations::dsn::a_reporter`) ;
//! - les cachets et services d'un intermittent qui tombent dans l'imprevu (`cachets_dans`, `avertir_les_jours_payes`) :
//!   le moteur les montre et avertit, il ne les retire pas (regle 1).
//!
//! UN SEUL MAGASIN : `imprevus/AAAA-MM.json` sous les donnees de la compagnie, au mois ou l'imprevu se range (le dernier
//! jour travaille d'un arret, le premier jour d'une suspension) : `{"quoi", "mois", "imprevus": [...]}`. Chaque
//! imprevu dit son `genre` en tete (`arret` ou `suspension`, l'etiquette de `Imprevu`) ; sa forme est `ArretSaisi` ou
//! `SuspensionSaisie`, et tout autre champ refuse.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use droit::arrets::{MotifDArret, MotifDeReprise, SubrogationDeLArret};
use droit::permanents::{AncienneteDeSuspension, MotifDeSuspension, ProprietesDeSuspension};
use droit::contexte::{Contexte, IdSalarie};
use droit::avis::{textes, Selon};
use droit::fiche::SalarieDuContrat;
use droit::{detail, dit};
use socle::date::{Duree, EnJours, Jour, Periode};
use socle::mois::Mois;
use crate::Avis;
use crate::numeros::NumeroContrat;
use crate::variables::VariablesDeLaCompagnie;
use socle::fichiers::repr;
use socle::echec::R;
use socle::grandeurs::ecrit::sans_zero;
use socle::grandeurs::{Heures, Jours, Montant, NonNul, Par};

/// Le dossier du magasin, sous les donnees de la compagnie.
pub const DOSSIER: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("imprevus");

/// La phrase du refus d'un imprevu qui n'a pas sa forme.
pub const ILLISIBLE: &str = socle::du_logiciel!("Un imprévu ne se lit pas.");

/// La phrase du refus d'un fichier du magasin qui n'a pas sa forme.
const ABIME: &str = "Un mois du magasin des imprévus ne se relit pas : il est abîmé.";

/// La rubrique de la retenue d'une absence non remuneree.
const ABSENCE_NON_REMUNEREE: droit::catalogue::CodeDeRubrique = droit::catalogue::CodeDeRubrique::du_moteur("absence_non_remuneree");

/// UN ARRET DE TRAVAIL, dans l'ordre ou il s'ecrit ; chaque cle est ecrite, nulle quand elle n'a pas de valeur, et sa
/// lecture refuse celle qui manque. Ses champs de la norme (motif, dernier
/// jour travaille, fin previsionnelle, subrogation, reprise, accident) sont ceux du bloc 60 et du signalement
/// (`signalement::verifier`) ; `debut` est le premier jour que l'avis d'arret prescrit, d'ou se comptent l'incapacite (CSS
/// R323-1, 1°) et ce que la DSN declare (`dernier_jour_declare`) ; `jours_deja_indemnises` et les indemnites journalieres
/// par jour, brutes et nettes de CSG et CRDS (`ij_brute`, `ij_nette`, et `_majoree` au-dela du vingt-huitieme jour d'un
/// accident du travail) sont ceux du maintien de salaire d'un permanent (`maintien`) ; `prolongations` garde chaque avis de
/// prolongation saisi (`routes::imprevus::arret_prolonger`), dont le moteur tire le signalement rectificatif
/// qu'une subrogation prolongee appelle (`obligations::de_l_arret`) ; `reprises` garde chaque reprise notee ou effacee
/// (`arret_reprise`). Par ces deux traces, l'arret se relit tel qu'il etait a un instant passe
/// (`routes::imprevus::arret_a_l_instant`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArretSaisi {
    pub salarie: droit::contexte::IdSalarie,
    pub contrat_debut: Jour,
    pub contrat_numero: Option<crate::numeros::NumeroContrat>,
    pub motif: MotifDArret,
    pub dernier_jour_travaille: Jour,
    pub debut: Jour,
    pub fin_previsionnelle: Jour,
    pub subrogation: Option<SubrogationDeLArret>,
    /// Les dates de la subrogation (S21.G00.60.005 et .006).
    pub periode_de_subrogation: Option<Periode>,
    pub reprise: Option<Jour>,
    pub reprise_motif: Option<MotifDeReprise>,
    pub date_accident: Option<Jour>,
    #[serde(serialize_with = "socle::date::Duree::ecrite_en_jours_opt", deserialize_with = "socle::date::Duree::en_jours_opt")]
    pub jours_deja_indemnises: Option<socle::date::Duree<socle::date::EnJours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub ij_brute: Option<Par<Montant, Jours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub ij_nette: Option<Par<Montant, Jours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub ij_brute_majoree: Option<Par<Montant, Jours>>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub ij_nette_majoree: Option<Par<Montant, Jours>>,
    pub prolongations: Vec<Prolongation>,
    pub reprises: Vec<RepriseNotee>,
    #[serde(with = "socle::paris::ecrit::saisie")]
    pub saisi_le: socle::paris::Moment,
    pub qui: String,
    pub note: Option<String>,
}

/// UN AVIS DE PROLONGATION SAISI : quand (le jour du moteur, l'heure de la saisie, qui), la fin et la fin de
/// subrogation d'avant et d'apres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prolongation {
    pub le: Jour,
    #[serde(with = "socle::paris::ecrit::saisie")]
    pub saisi_le: socle::paris::Moment,
    pub qui: String,
    pub fin_avant: Jour,
    pub fin: Jour,
    pub periode_de_subrogation_avant: Option<Periode>,
    pub periode_de_subrogation: Option<Periode>,
}

/// UNE REPRISE NOTEE OU EFFACEE : quand, et la reprise et son motif d'avant et d'apres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepriseNotee {
    pub le: Jour,
    #[serde(with = "socle::paris::ecrit::saisie")]
    pub saisi_le: socle::paris::Moment,
    pub qui: String,
    pub reprise_avant: Option<Jour>,
    pub reprise_motif_avant: Option<MotifDeReprise>,
    pub reprise: Option<Jour>,
    pub reprise_motif: Option<MotifDeReprise>,
}

/// UNE SUSPENSION DU CONTRAT saisie (bloc 65 : motif, debut, fin), dans l'ordre ou elle s'ecrit ; chaque cle est ecrite
/// (le numero du contrat, nul quand il n'en a pas encore).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuspensionSaisie {
    pub salarie: droit::contexte::IdSalarie,
    pub contrat_debut: Jour,
    pub contrat_numero: Option<crate::numeros::NumeroContrat>,
    pub motif: MotifDeSuspension,
    pub debut: Jour,
    pub fin: Jour,
    /// L'activite partielle (602) : les heures chomees, quand l'horaire baisse sans que l'etablissement ferme (vide : toutes
    /// celles de la periode), et le taux de l'heure que la compagnie dit elle-meme (vide : le moteur le compte).
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
    pub heures: Option<Heures>,
    /// Celles d'entre elles d'avant le jour ou le contrat change, quand il change pendant l'absence (`AbsenceCoupee`).
    #[serde(default, serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
    pub heures_avant: Option<Heures>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize", skip_serializing_if = "Option::is_none")]
    pub taux: Option<Par<Montant, Heures>>,
    #[serde(with = "socle::paris::ecrit::saisie")]
    pub saisi_le: socle::paris::Moment,
    pub qui: String,
    pub note: Option<String>,
}

/// Les imprevus et leur genre, declares ensemble : le nom d'un genre ne s'ecrit qu'a leur appel.
macro_rules! imprevus {
    ($( $(#[$va:meta])* $v:ident($t:ty) = $n:literal, )*) => {
        socle::noms_fermes! {
            /// LE GENRE D'UN IMPREVU, tel que le magasin l'ecrit.
            //
            // Genre d'un imprévu : un arrêt de travail (bloc 60) ou une autre suspension du contrat (bloc 65), écrit
            // `arret`, `suspension` en tête de chaque imprévu du magasin (`genre`, l'étiquette de
            // `engagement::imprevus::Imprevu`, qui dit sa forme : `ArretSaisi` ou `SuspensionSaisie`, qui ne le
            // portent pas) ; une liste du logiciel (`socle::noms_fermes!`), déclarée avec `Imprevu` par un seul appel
            // (`imprevus!`), où chaque nom s'écrit une fois pour le genre et pour l'étiquette ; par elle une lecture
            // du magasin choisit les uns ou les autres (`Imprevu::genre`). Que portent le résumé d'un arrêt et celui
            // d'une suspension.
            GenreDImprevu, "Genre d'imprévu" { $( $(#[$va])* $v = $n, )* }
        }

        /// UN IMPREVU DU MAGASIN : un arret de travail ou une suspension, que son genre distingue ; le genre s'ecrit en
        /// tete de l'imprevu, `genre`, par son nom (`GenreDImprevu`).
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(tag = "genre")]
        pub enum Imprevu {
            $( #[serde(rename = $n)] $v($t), )*
        }

        impl Imprevu {
            /// Son genre.
            pub fn genre(&self) -> GenreDImprevu {
                match self {
                    $( Imprevu::$v(_) => GenreDImprevu::$v, )*
                }
            }
        }
    };
}

imprevus! {
    /// Un arret de travail (bloc S21.G00.60).
    Arret(ArretSaisi) = "arret",
    /// Une autre suspension du contrat (bloc S21.G00.65).
    Suspension(SuspensionSaisie) = "suspension",
}

/// LE FICHIER D'UN MOIS DU MAGASIN : ce qu'il range, son mois, ses imprevus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FichierDesImprevus {
    quoi: String,
    mois: Mois,
    imprevus: Vec<Imprevu>,
}

/// CE QUI DESIGNE LE CONTRAT QU'UN IMPREVU SUSPEND : le salarie (la cle de sa fiche), la date de debut du contrat
/// (S21.G00.40.001) et son numero (40.009), tels que l'imprevu les ecrit.
pub trait Suspend {
    fn salarie(&self) -> &IdSalarie;
    fn contrat_debut(&self) -> Jour;
    fn contrat_numero(&self) -> Option<&NumeroContrat>;
}

impl Suspend for ArretSaisi {
    fn salarie(&self) -> &IdSalarie {
        &self.salarie
    }
    fn contrat_debut(&self) -> Jour {
        self.contrat_debut
    }
    fn contrat_numero(&self) -> Option<&NumeroContrat> {
        self.contrat_numero.as_ref()
    }
}

impl Suspend for SuspensionSaisie {
    fn salarie(&self) -> &IdSalarie {
        &self.salarie
    }
    fn contrat_debut(&self) -> Jour {
        self.contrat_debut
    }
    fn contrat_numero(&self) -> Option<&NumeroContrat> {
        self.contrat_numero.as_ref()
    }
}

impl Suspend for Imprevu {
    fn salarie(&self) -> &IdSalarie {
        match self {
            Imprevu::Arret(a) => a.salarie(),
            Imprevu::Suspension(s) => s.salarie(),
        }
    }
    fn contrat_debut(&self) -> Jour {
        match self {
            Imprevu::Arret(a) => a.contrat_debut(),
            Imprevu::Suspension(s) => s.contrat_debut(),
        }
    }
    fn contrat_numero(&self) -> Option<&NumeroContrat> {
        match self {
            Imprevu::Arret(a) => a.contrat_numero(),
            Imprevu::Suspension(s) => s.contrat_numero(),
        }
    }
}


impl Imprevu {
    /// L'arret qu'il est, s'il en est un.
    pub fn arret(&self) -> Option<&ArretSaisi> {
        match self {
            Imprevu::Arret(a) => Some(a),
            Imprevu::Suspension(_) => None,
        }
    }

    /// La suspension qu'il est, s'il en est une.
    pub fn suspension(&self) -> Option<&SuspensionSaisie> {
        match self {
            Imprevu::Arret(_) => None,
            Imprevu::Suspension(s) => Some(s),
        }
    }

    /// Son debut (le debut prescrit d'un arret, le premier jour d'une suspension).
    pub fn debut(&self) -> Jour {
        match self {
            Imprevu::Arret(a) => a.debut,
            Imprevu::Suspension(s) => s.debut,
        }
    }

    /// Le moment de sa saisie.
    pub fn saisi_le(&self) -> socle::paris::Moment {
        match self {
            Imprevu::Arret(a) => a.saisi_le,
            Imprevu::Suspension(s) => s.saisi_le,
        }
    }
}

pub fn est_un_arret(imp: &Imprevu) -> bool {
    matches!(imp, Imprevu::Arret(_))
}

/// CE QU'UN IMPREVU DOIT TENIR AU-DELA DE SA FORME : les indemnites journalieres d'un arret, par jour, sont positives.
pub fn verifier(imp: &Imprevu) -> R<()> {
    let Imprevu::Arret(a) = imp else { return Ok(()) };
    for (k, x) in [("ij_brute", &a.ij_brute), ("ij_nette", &a.ij_nette), ("ij_brute_majoree", &a.ij_brute_majoree), ("ij_nette_majoree", &a.ij_nette_majoree)] {
        if let Some(x) = x.filter(|x| !x.est_nul()) {
            if x <= Par::zero() {
                return Err(socle::echec::a_la_cle("Un montant par jour de l'arrêt doit être positif.", k, sans_zero::dit(x)));
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ le magasin

/// `imprevus/` sous les donnees de la compagnie.
pub fn dossier(racine: &Path) -> PathBuf {
    racine.join(DOSSIER)
}

fn chemin(racine: &Path, mois: Mois) -> PathBuf {
    dossier(racine).join(format!("{}.json", mois))
}

/// Les imprevus d'un fichier deja lu, verifies (`verifier`).
fn du_contenu(contenu: &FichierDesImprevus, chemin: &Path) -> R<Vec<Imprevu>> {
    for imp in &contenu.imprevus {
        verifier(imp).map_err(|e| e.au_fichier(chemin))?;
    }
    Ok(contenu.imprevus.clone())
}

/// Le fichier `f` du magasin, lu en sa forme (`disque::forme::lire_fichier`).
fn lu(f: &Path) -> R<Vec<Imprevu>> {
    du_contenu(&disque::forme::lire_fichier(f, ABIME)?, f)
}

/// Tous les imprevus de la compagnie, dans l'ordre des mois du magasin puis de leur saisie, verifies.
pub fn tous(racine: &Path) -> R<Vec<Imprevu>> {
    let mut out = Vec::new();
    for f in disque::fichiers::nommes_d_un_mois(&dossier(racine), Some("json"))? {
        out.extend(lu(&f.chemin)?);
    }
    Ok(out)
}

/// LES IMPREVUS D'UN SALARIE (`cle`, la cle de sa fiche), dans l'ordre du magasin : ce que le calcul de ses paies lit,
/// et rien d'autre.
pub fn du_salarie(racine: &Path, cle: &IdSalarie) -> R<Vec<Imprevu>> {
    Ok(lus_du_salarie(racine, cle).lus()?.to_vec())
}

/// Les imprevus du salarie `cle` (`du_salarie`), leur refus garde (`ImprevusLus`) : lus une fois par geste
/// (`disque::forme::une_fois_par_geste`, sur le magasin : ce que le geste y ecrit les fait relire), quel que soit le
/// calcul qui les demande.
pub fn lus_du_salarie(racine: &Path, cle: &IdSalarie) -> ImprevusLus {
    let lire = || ImprevusLus(siens(racine, cle).map(std::sync::Arc::new));
    match disque::forme::une_fois_par_geste(&dossier(racine), || Ok(std::sync::Mutex::new(std::collections::HashMap::<IdSalarie, ImprevusLus>::new()))) {
        Ok(geste) => socle::memoire::tenu(&geste).entry(cle.clone()).or_insert_with(lire).clone(),
        Err(e) => ImprevusLus::refus(e),
    }
}

/// LES IMPREVUS D'UN SALARIE TELS QU'UN CALCUL LES RECOIT (le panier d'une paie, `variables::VariablesDUnePaie::imprevus`,
/// ou qui construit sa fiche, `calcul::fiche_de_l_engagement`) : lus d'avance, ils ne refusent que quand le calcul s'en
/// sert (`lus`). Partages (`Arc`) : chaque periode d'un mois recoit le panier (`calcul::calculer_du_mois`) sans les
/// recopier.
#[derive(Clone, Debug)]
pub struct ImprevusLus(R<std::sync::Arc<Vec<Imprevu>>>);

impl ImprevusLus {
    /// Les imprevus, dans l'ordre du magasin.
    pub fn lus(&self) -> R<&[Imprevu]> {
        Ok(self.0.as_ref().map_err(Clone::clone)?)
    }

    /// Des imprevus qui ne se lisent pas : `refus`, dit a qui s'en sert.
    pub(crate) fn refus(refus: socle::echec::Echec) -> ImprevusLus {
        ImprevusLus(Err(refus))
    }
}

/// Les imprevus de `cle`, lus mois par mois du magasin (`disque::forme::partagee`).
fn siens(racine: &Path, cle: &IdSalarie) -> R<Vec<Imprevu>> {
    // Un magasin sans dossier n'a aucun imprevu.
    let mut out = Vec::new();
    for f in disque::fichiers::nommes_d_un_mois(&dossier(racine), Some("json"))? {
        let Some(contenu) = disque::forme::partagee::<FichierDesImprevus>(&f.chemin, ABIME)? else { continue };
        out.extend(du_contenu(&contenu, &f.chemin)?.into_iter().filter(|imp| imp.salarie() == cle));
    }
    Ok(out)
}

/// Les imprevus d'un genre (ou de tous les genres) d'un salarie (`du_salarie`) qui croisent le mois `AAAA-MM`.
pub fn du_mois_du_salarie(compagnie: &VariablesDeLaCompagnie, mois: Mois, genre_voulu: Option<GenreDImprevu>, cle: &IdSalarie) -> R<Vec<Imprevu>> {
    croisant(compagnie.imprevus_du_salarie(cle)?, mois, genre_voulu)
}

/// Les imprevus que le fichier d'un mois du magasin range, verifies ; vide s'il n'existe pas.
pub fn du_fichier(racine: &Path, mois: Mois) -> R<Vec<Imprevu>> {
    let p = chemin(racine, mois);
    if !disque::fichiers::existe(&p) {
        return Ok(Vec::new());
    }
    lu(&p)
}

/// Ecrit le fichier d'un mois du magasin.
pub fn ecrire(racine: &Path, mois: Mois, imprevus: Vec<Imprevu>) -> R<()> {
    let quoi = format!(
        "Les imprévus ranges en {} : arrêts de travail (au mois du dernier jour travaillé) et suspensions (au mois \
de leur premier jour). Chacun se saisit une fois ; le moteur en tire la ligne de paie d'un permanent, le bloc 60 ou 65 \
de chaque DSN mensuelle dont le mois le croise, et, pour un arrêt, son signalement (nature 04, 05).",
        mois
    );
    disque::ecriture::ecrire_json(&chemin(racine, mois), &FichierDesImprevus { quoi, mois, imprevus }, 2)
}

/// Le jour qui range un imprevu dans le magasin : le dernier jour travaille d'un arret, le premier jour d'une suspension.
pub fn jour_de_rangement(imp: &Imprevu) -> R<Jour> {
    match imp {
        Imprevu::Arret(a) => Ok(a.dernier_jour_travaille),
        Imprevu::Suspension(s) => Ok(s.debut),
    }
}

// ------------------------------------------------------------------ les jours

/// LE DERNIER JOUR TRAVAILLE QUE LA DSN DECLARE D'UN ARRET (S21.G00.60.002) : « la veille de la date de debut de la
/// prescription de l'arret de travail, sauf [...] arret prescrit lors d'un jour travaille : le dernier jour travaille
/// correspond alors a la date de l'arret » (cahier technique DSN 2026.1, p. 266-267,
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.60.txt`). Un arret prescrit un jour travaille a son debut egal au
/// dernier jour travaille saisi ; sinon la DSN declare la veille de son debut, meme un dimanche : les organismes en lisent
/// le debut de l'arret, « Date du dernier jour travaille S21.G00.60.002 + 1 [...] Aucune autre donnee ne permet d'avoir la
/// date de debut de l'arret reelle en DSN » (fiche consigne 568, `atelier/reference/sources/net-entreprises-base-connaissances/
/// net-entreprises-de-la-dsn-a-l-attestation-employeur-v3-2-20230328.txt`, l. 1683).
pub fn dernier_jour_declare(arret: &ArretSaisi) -> R<Jour> {
    let (travaille, debut) = (arret.dernier_jour_travaille, arret.debut);
    Ok(if debut <= travaille { travaille } else { debut.veille()? })
}

/// Le premier jour d'absence d'un arret (`premier_jour`).
pub(crate) fn premier_jour_d_arret(arret: &ArretSaisi) -> R<Jour> {
    dernier_jour_declare(arret)?.lendemain()
}

/// Le dernier jour d'absence d'un arret : la veille de sa reprise, sinon sa fin previsionnelle (`dernier_jour`).
pub(crate) fn dernier_jour_d_arret(arret: &ArretSaisi) -> R<Jour> {
    match arret.reprise {
        Some(r) => r.veille(),
        None => Ok(arret.fin_previsionnelle),
    }
}

/// Le premier jour d'absence : le lendemain du dernier jour que la DSN declare d'un arret (`dernier_jour_declare`) -- le
/// debut que l'avis prescrit, ou son lendemain quand il est prescrit un jour travaille --, d'ou se compte « le quatrieme
/// jour de l'incapacite de travail » (CSS R323-1, 1°) ; le debut d'une suspension (S21.G00.65.002).
pub fn premier_jour(imp: &Imprevu) -> R<Jour> {
    match imp {
        Imprevu::Arret(a) => premier_jour_d_arret(a),
        Imprevu::Suspension(s) => Ok(s.debut),
    }
}

/// Les imprevus `v`, dans l'ordre de leur premier jour (celui de leur saisie a premier jour egal).
fn par_premier_jour(v: Vec<Imprevu>) -> R<Vec<Imprevu>> {
    let mut dates = v.into_iter().map(|i| Ok((premier_jour(&i)?, i))).collect::<R<Vec<(Jour, Imprevu)>>>()?;
    dates.sort_by_key(|(j, _)| j.iso());
    Ok(dates.into_iter().map(|(_, i)| i).collect())
}

/// Le dernier jour d'absence : la veille de la reprise d'un arret, « premier jour travaille et paye suite a l'arret »
/// (S21.G00.60.010, p. 269), sinon sa fin previsionnelle (60.003) ; la fin d'une suspension (65.003).
pub fn dernier_jour(imp: &Imprevu) -> R<Jour> {
    match imp {
        Imprevu::Arret(a) => dernier_jour_d_arret(a),
        Imprevu::Suspension(s) => Ok(s.fin),
    }
}

/// Une periode commune avec [debut, fin] : ce qui fait reporter l'imprevu dans la DSN de ce mois. « En cas de suspension
/// supra-mensuelle, la suspension doit etre declaree dans toutes les DSN mensuelles dont le Mois Principal declare
/// presente une periode commune avec la suspension » (bloc S21.G00.60, cahier technique DSN 2026.1, p. 265). Un arret
/// court du dernier jour travaille qu'il declare (S21.G00.60.002, `dernier_jour_declare`) a son dernier jour d'absence (`dernier_jour`) : la veille de la
/// reprise, qui est le « premier jour travaille et paye suite a l'arret de travail » (S21.G00.60.010, p. 269), sinon la
/// fin previsionnelle (S21.G00.60.003, p. 267). Un arret repris le 1er du mois n'a donc aucun jour commun avec ce mois.
pub fn croise(imp: &Imprevu, periode: &Periode) -> R<bool> {
    if let Imprevu::Arret(a) = imp {
        return arret_croise(a, periode);
    }
    Ok(absence(imp)?.is_some_and(|a| a.croise(periode).is_some()))
}

/// La meme regle pour un arret de travail (un arret de la DSN, `dsn::Arret`).
pub fn arret_croise(arret: &ArretSaisi, periode: &Periode) -> R<bool> {
    Ok(jours_declares(arret)?.is_some_and(|p| p.croise(periode).is_some()))
}

/// LES JOURS QUE LA DSN PORTE D'UN ARRET : du dernier jour travaille qu'elle declare (`dernier_jour_declare`) a son
/// dernier jour d'absence (`dernier_jour_d_arret`) ; aucun pour un arret repris avant son jour declare.
pub fn jours_declares(arret: &ArretSaisi) -> R<Option<Periode>> {
    let (declare, dernier) = (dernier_jour_declare(arret)?, dernier_jour_d_arret(arret)?);
    match declare <= dernier {
        true => Periode::du_au(declare, dernier).map(Some),
        false => Ok(None),
    }
}

/// LES JOURS D'ABSENCE D'UN IMPREVU, du `premier_jour` au `dernier_jour` ; aucun quand le dernier precede le premier (un
/// arret repris le lendemain de son dernier jour declare n'absente aucun jour).
pub fn absence(imp: &Imprevu) -> R<Option<Periode>> {
    match imp {
        Imprevu::Arret(a) => absence_d_arret(a),
        Imprevu::Suspension(s) => Periode::du_au(s.debut, s.fin).map(Some),
    }
}

/// Les jours d'absence d'un arret (`absence`).
pub(crate) fn absence_d_arret(arret: &ArretSaisi) -> R<Option<Periode>> {
    let (premier, dernier) = (premier_jour_d_arret(arret)?, dernier_jour_d_arret(arret)?);
    match premier <= dernier {
        true => Periode::du_au(premier, dernier).map(Some),
        false => Ok(None),
    }
}

/// Les imprevus d'un genre (ou de tous les genres) qui croisent le mois `AAAA-MM`.
pub fn du_mois(racine: &Path, mois: Mois, genre_voulu: Option<GenreDImprevu>) -> R<Vec<Imprevu>> {
    croisant(tous(racine)?, mois, genre_voulu)
}

fn croisant(imprevus: Vec<Imprevu>, mois: Mois, genre_voulu: Option<GenreDImprevu>) -> R<Vec<Imprevu>> {
    let periode = Periode::du_mois(mois);
    let mut out = Vec::new();
    for imp in imprevus {
        if genre_voulu.is_some_and(|gv| gv != imp.genre()) {
            continue;
        }
        if croise(&imp, &periode)? {
            out.push(imp);
        }
    }
    Ok(out)
}

/// L'imprevu suspend-il CE contrat ? Le meme salarie (la cle de sa fiche), la meme date de debut du contrat
/// (S21.G00.40.001), et le meme numero (40.009) quand l'un et l'autre en ont un : un contrat saisi avant sa premiere
/// production n'a pas encore de numero (il se fige a la production), et c'est sa date de debut qui le designe.
pub fn du_contrat<I: Suspend>(imp: &I, cle: &IdSalarie, numero: Option<&NumeroContrat>, debut: &Jour) -> R<bool> {
    if imp.salarie() != cle || imp.contrat_debut() != *debut {
        return Ok(false);
    }
    Ok(numeros_compatibles(imp.contrat_numero(), numero))
}

/// Deux numeros de contrat se contredisent quand l'un et l'autre en ont un, et qu'ils different.
fn numeros_compatibles(a: Option<&NumeroContrat>, b: Option<&NumeroContrat>) -> bool {
    a.zip(b).is_none_or(|(a, b)| a == b)
}

// ------------------------------------------------------------- les motifs de suspension

/// Le motif de suspension (`permanents-base.json`, section `suspensions`), s'il existe.
pub fn motif_de_suspension(code: MotifDeSuspension) -> R<Option<ProprietesDeSuspension>> {
    droit::permanents::motif_de_suspension(code)
}

/// LE SALARIE SUSPENDU POUR `code` EST-IL INDEMNISE : son salaire est maintenu, ou l'activite partielle le remplace. Sa sante et
/// sa prevoyance continuent alors comme un mois travaille (`calcul::sante_de_la_suspension`).
pub fn indemnisee(code: droit::permanents::MotifDeSuspension, qui: &str) -> R<bool> {
    Ok(code == droit::permanents::MotifDeSuspension::ChomageSansRupture || proprietes_du_motif(code, qui)?.remunere)
}

/// Les proprietes du motif d'une suspension de `qui` ; un motif que `permanents-base.json` ne dit pas se refuse, en
/// nommant la cle `motif`.
pub fn proprietes_du_motif(code: MotifDeSuspension, qui: &str) -> R<ProprietesDeSuspension> {
    match motif_de_suspension(code)? {
        Some(m) => Ok(m),
        None => Err(socle::echec::cle(
            socle::mots!(
                "{} : motif de suspension inconnu ({}), que le logiciel ne connaît pas : le choisir dans la liste des motifs.",
                qui,
                repr(code.code())
            ),
            "motif",
        )),
    }
}

/// Ce que le motif d'une suspension interdit de declarer : un motif que `permanents-base.json` ne dit pas, ou le 200
/// (conges payes).
pub fn verifier_motif_de_suspension(code: MotifDeSuspension, qui: &str) -> R<ProprietesDeSuspension> {
    let m = proprietes_du_motif(code, qui)?;
    if let Some(pourquoi) = &m.ne_se_declare_pas {
        return Err(socle::refus!(
            "Motif de suspension {} ({}) : {} Les congés payés pris se saisissent dans le mois (« congés pris »).",
            code, m.libelle.as_str(), pourquoi.as_str()
        ));
    }
    Ok(m)
}

/// Les textes d'une suspension : celui de son motif quand il en a un a lui, et celui de sa declaration.
fn selon_du_motif(motif: &ProprietesDeSuspension) -> R<Selon> {
    let declaree = &textes()?.suspension_du_contrat;
    Ok(Selon::from(&motif.source).avec(declaree))
}

// ------------------------------------------------------------ le bloc 65 d'une paie

/// UNE SUSPENSION DU CONTRAT QUE LA DSN DECLARE (bloc S21.G00.65) : son motif et ses deux dates entieres. L'engagement
/// la porte (`Engagement::suspensions`), sa forme ecrite aussi.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suspension {
    pub motif: MotifDeSuspension,
    pub debut: Jour,
    pub fin: Jour,
}

/// Les blocs S21.G00.65 d'une paie : chaque suspension du magasin qui suspend CE contrat et croise le mois que la DSN
/// declare, avec son motif et ses DEUX dates entieres (65.002 et 65.003) -- la meme dans chaque mois qu'elle traverse,
/// sans recopie (cahier technique DSN 2026.1, bloc S21.G00.65 p. 281, `atelier/reference/norme-dsn/texte/bloc-S21.G00.65.txt`).
pub fn suspensions_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paie: &crate::calcul::Paie, mois: Mois) -> R<Vec<Suspension>> {
    let cle = &paie.salarie.id;
    let e = &paie.engagement;
    let qui = ctx.nomme(cle);
    let mut out = Vec::new();
    let mut siennes = Vec::new();
    for imp in du_mois_du_salarie(compagnie, mois, Some(GenreDImprevu::Suspension), cle)? {
        if let Some(code) = imp.suspension().map(|s| s.motif) {
            if du_contrat(&imp, cle, e.numero.as_ref(), &e.contrat().debut())? {
                siennes.push((code, imp));
            }
        }
    }
    siennes.sort_by_key(|(_, imp)| imp.debut());
    for (code, imp) in siennes {
        let motif = verifier_motif_de_suspension(code, &qui)?;
        let Some(absence) = absence(&imp).map_err(|e| {
            socle::refus!("{} : corrigez les dates de son absence « {} », dans « Les imprévus » : {}.", qui, motif.libelle.as_str(), e.phrase)
        })?
        else {
            continue;
        };
        // La forme ecrite du bloc 65 porte ses deux dates (65.002, 65.003).
        out.push(Suspension { motif: code, debut: absence.debut(), fin: absence.fin() });
    }
    Ok(out)
}

/// LA PERIODE ENTIERE SUSPENDUE SANS REMUNERATION : les suspensions du magasin (bloc 65, pas les arrets) qui suspendent
/// ce contrat -- la fiche `cle`, le contrat commence le `contrat_debut`, de numero `numero` -- dont le motif n'est pas
/// remunere (`permanents-base.json`, `suspensions.motifs`, `remunere`), quand elles couvrent a elles toutes chaque jour de
/// [debut, fin] ; vide sinon. Un mois traverse en partie n'est pas entierement suspendu.
pub fn suspendu_sans_remuneration(
    imprevus: &ImprevusLus,
    cle: &IdSalarie,
    numero: Option<&NumeroContrat>,
    contrat_debut: &Jour,
    periode: &Periode,
) -> R<Vec<Imprevu>> {
    let mut siennes = Vec::new();
    for imp in imprevus.lus()?.iter().cloned() {
        let Some(code) = imp.suspension().map(|s| s.motif) else { continue };
        if !du_contrat(&imp, cle, numero, contrat_debut)? || !croise(&imp, periode)? {
            continue;
        }
        // L'activite partielle est indemnisee : elle suspend le contrat, pas la sante.
        let remunere = indemnisee(code, &cle.to_string())?;
        if !remunere {
            siennes.push(imp);
        }
    }
    let siennes = par_premier_jour(siennes)?;
    let mut couvert_jusqu_a = periode.debut().veille()?;
    for imp in &siennes {
        if premier_jour(imp)? > couvert_jusqu_a.lendemain()? {
            return Ok(Vec::new());
        }
        couvert_jusqu_a = couvert_jusqu_a.max(dernier_jour(imp)?);
    }
    Ok(if !siennes.is_empty() && couvert_jusqu_a >= periode.fin() { siennes } else { Vec::new() })
}

/// LES JOURS DE CONGES QU'UNE SUSPENSION N'ACQUIERT PAS sur la presence [debut, fin] du contrat (`cle`, `numero`,
/// `contrat_debut`) : ceux des jours de ses suspensions dont le motif n'acquiert pas (`permanents-base.json`,
/// `suspensions.motifs`, `acquiert_conges`), au meme prorata des jours calendaires que l'acquisition
/// (`permanents::jours_acquis`). L3141-3 : 2,5 jours « par mois de travail effectif » ; L3141-5 et la CCN 3090, art.
/// 10.1.1, listent les periodes assimilees, et ni le conge parental, ni le sabbatique, ni le conge sans solde n'y sont
/// (`atelier/reference/sources/code-du-travail/articles-20261015.md`, `kali-3090-titres-vii-x-xi-annexes-20260924.md` ;
/// `suspension-non-remuneree/RAPPORT-20261015.md`, point 5). Au mois, celui qui est entierement suspendu n'acquiert rien ; un mois
/// suspendu en partie perd la part calendaire de la suspension. Rend aussi ces jours de calendrier, que la periode retire de son
/// service (L3141-4, `permanents::jours_par_quatre_semaines`). Les arrets de travail ne sont pas comptes ici.
pub fn jours_de_conges_non_acquis(
    imprevus: &ImprevusLus,
    cle: &IdSalarie,
    numero: Option<&NumeroContrat>,
    contrat_debut: &Jour,
    presence: &Periode,
) -> R<(socle::grandeurs::JoursOuvrables, Duree<EnJours>)> {
    let (mut total, mut suspendus) = (socle::grandeurs::JoursOuvrables::ZERO, Duree::NULLE);
    for imp in imprevus.lus()?.iter().cloned() {
        let Some(code) = imp.suspension().map(|s| s.motif) else { continue };
        if !du_contrat(&imp, cle, numero, contrat_debut)? {
            continue;
        }
        let acquiert = proprietes_du_motif(code, &cle.to_string())?.acquiert()?;
        if acquiert {
            continue;
        }
        if let Some(commune) = absence(&imp)?.and_then(|a| a.croise(presence)) {
            total += droit::permanents::jours_acquis(&commune)?;
            suspendus = suspendus.plus(commune.duree());
        }
    }
    Ok((total, suspendus))
}

/// L'ANCIENNETE QUE LES SUSPENSIONS LAISSENT : le jour d'ou se compte l'anciennete du salarie `cle` au
/// `a`, `depuis` recule des jours de suspension qui n'y comptent pas, et ce qu'il y a a en dire. Pour les droits que le
/// salarie tient de son anciennete (le maintien de salaire, L1226-1 ; la prime d'anciennete de la 3090) :
///
/// - le conge parental d'education a temps plein (632) « est prise en compte pour moitie pour la determination des droits
///   que le salarie tient de son anciennete » (C. trav. L1225-54, `atelier/reference/sources/suspension-non-remuneree/
///   legi-extrait-code-du-travail-20261015.md`) : la moitie de ses jours ne compte pas (arrondie au jour, au profit du
///   salarie) ;
/// - un conge que la loi compte en entier (la presence parentale, L1225-65 ; la solidarite familiale, L3142-12 ; la
///   transition professionnelle, L6323-17-4) n'en retranche rien ;
/// - une autre suspension non remuneree (sabbatique 639, sans solde 501...) : sa periode « n'entre pas en compte pour la
///   determination de la duree d'anciennete exigee » (L1234-11) ; le moteur ne la compte pas et l'avertit, une convention
///   ou un accord pouvant la compter ;
/// - une suspension remuneree (637, 618) compte entiere ; un arret de travail n'est pas touche ici.
///
/// Tous les contrats du salarie comptent : l'anciennete est celle de l'entreprise (`date_anciennete`).
pub fn anciennete_depuis(compagnie: &VariablesDeLaCompagnie, cle: &IdSalarie, depuis: &Jour, a: &Jour) -> R<(Jour, Vec<Avis>)> {
    let mut retranches = socle::date::Duree::NULLE;
    let mut dit = Vec::new();
    // Avant `depuis`, l'anciennete ne court pas : aucune suspension ne s'en retranche.
    if a < depuis {
        return Ok((*depuis, dit));
    }
    let fenetre = Periode::du_au(*depuis, *a)?;
    for imp in compagnie.imprevus_du_salarie(cle)? {
        let Some(code) = imp.suspension().map(|s| s.motif) else { continue };
        if imp.salarie() != cle {
            continue;
        }
        let motif = proprietes_du_motif(code, &cle.to_string())?;
        // Un horaire reduit par l'activite partielle ne suspend aucun jour entier.
        if motif.remunere || imp.suspension().is_some_and(|s| s.heures.is_some()) {
            continue;
        }
        let Some(suspendus) = absence(&imp)?.and_then(|x| x.croise(&fenetre)) else { continue };
        let (d, f) = (suspendus.debut(), suspendus.fin());
        let jours = suspendus.duree();
        let libelle = motif.libelle.as_str();
        let (compte, selon) = motif.compte_dans_l_anciennete()?;
        match compte {
            AncienneteDeSuspension::Entiere => {}
            AncienneteDeSuspension::Moitie => {
                retranches = retranches.plus(jours.moitie());
                dit.push(Avis::info(dit!("{} du {} au {} : {} comptés pour moitié dans l'ancienneté.", libelle, d.jj_mm_aaaa(), f.jj_mm_aaaa(), jours), selon));
            }
            AncienneteDeSuspension::Aucune => {
                retranches = droit::regles::regles()?.decisions.absence_dans_l_anciennete.compte.fait(|c| match c {
                    droit::decisions::CompteDUneAbsence::NonComptee => retranches.plus(jours),
                });
                dit.push(
                    Avis::avertir(dit!("{} du {} au {} : {} non comptés dans l'ancienneté.", libelle, d.jj_mm_aaaa(), f.jj_mm_aaaa(), jours), selon)
                        .en_detail(detail!("Si votre convention ou un accord les compte, corrigez la date d'ancienneté sur sa fiche ({}).", droit::page!(Salaries))),
                );
            }
        }
    }
    Ok((depuis.apres(retranches)?, dit))
}

/// LE PREMIER JOUR DE L'ABSENCE QUI DURE JUSQU'A LA FIN `fin` DU CONTRAT du salarie `cle` ET DEPLACE SON SALAIRE DE
/// REFERENCE, ou `None` s'il n'est pas absent ainsi a la fin : l'arret d'une maladie ou d'un accident
/// (`Origine::d_une_incapacite`), un temps partiel therapeutique (`temps_partiel_therapeutique`) ou un conge parental
/// d'education a temps plein (la suspension 632), dont le dernier jour d'absence mene jusqu'a la fin sans reprise ; et,
/// quand d'autres de ces absences le precedent sans reprise entre elles, le premier jour de la premiere. Le salaire de
/// reference se prend avant lui (`droit::permanents::mois_du_salaire_de_reference`, qui en dit les raisons).
///
/// SANS REPRISE : aucun jour que le salarie travaille entre les deux (`sans_reprise`). La reprise est le « premier jour
/// travaille et paye suite a l'arret de travail » (S21.G00.60.010, cahier technique DSN 2026.1, p. 269) : un
/// jour que son horaire ne travaille pas (un jour de la semaine hors de `jours`, un ferie que l'entreprise chome,
/// `chomes`) n'en est pas une. Un arret du lundi au vendredi suivi d'un autre le
/// lundi ne fait qu'un arret.
pub fn debut_de_l_absence_qui_deplace_la_reference(
    compagnie: &VariablesDeLaCompagnie,
    cle: &IdSalarie,
    fin: &Jour,
    jours: &droit::conges::JoursTravailles,
    chomes: Option<droit::fiche::JoursFeriesChomes>,
) -> R<Option<Jour>> {
    let mut absences = Vec::new();
    for imp in compagnie.imprevus_du_salarie(cle)? {
        let a = match imp {
            Imprevu::Arret(a) => a,
            Imprevu::Suspension(s) => {
                if s.motif == MotifDeSuspension::ParentalDEducation {
                    absences.push(Periode::du_au(s.debut, s.fin)?);
                }
                continue;
            }
        };
        let Some(motif) = droit::arrets::motif_d_arret(a.motif)? else {
            return Err(socle::echec::cle(
                socle::mots!(
                    "{} : l'arrêt du {} a pour motif {}, que la norme ne connaît pas : le salaire de référence de la fin du contrat ne se calcule pas.",
                    cle,
                    premier_jour_d_arret(&a)?.jj_mm_aaaa(),
                    a.motif
                ),
                "arrets-base.json",
            ));
        };
        if !motif.origine.is_some_and(droit::maintien::Origine::d_une_incapacite) && motif.temps_partiel_therapeutique != Some(true) {
            continue;
        }
        if let Some(p) = absence_d_arret(&a)? {
            absences.push(p);
        }
    }
    let mut debut: Option<Jour> = None;
    loop {
        // L'arret doit mener sans reprise a ce qu'il precede (la fin, puis le debut de l'arret qu'il prolonge), et
        // commencer avant lui (au plus tard le jour de la fin).
        let cible = match debut {
            None => *fin,
            Some(d) => d,
        };
        let mut plus_tot: Option<Jour> = None;
        for p in &absences {
            let commence_avant = match debut {
                None => p.debut() <= cible,
                Some(_) => p.debut() < cible,
            };
            if commence_avant && plus_tot.is_none_or(|j| p.debut() < j) && sans_reprise(&p.fin(), &cible, jours, chomes)? {
                plus_tot = Some(p.debut());
            }
        }
        match plus_tot {
            Some(j) if debut.is_none_or(|d| j < d) => debut = Some(j),
            Some(_) | None => return Ok(debut),
        }
    }
}

/// Aucun jour travaille entre le dernier jour d'absence `dernier` et le jour `cible`, l'un et l'autre exclus : chaque
/// jour entre eux est un jour que l'horaire `jours` ne travaille pas, ou un ferie que l'entreprise chome (`chomes`).
fn sans_reprise(dernier: &Jour, cible: &Jour, jours: &droit::conges::JoursTravailles, chomes: Option<droit::fiche::JoursFeriesChomes>) -> R<bool> {
    let (premier, veille) = (dernier.lendemain()?, cible.veille()?);
    if premier > veille {
        return Ok(true);
    }
    let entre = Periode::du_au(premier, veille)?;
    let feries = droit::feries::chomes_entre(&entre, chomes)?;
    Ok(entre.jours().all(|j| !jours.travaille(&j) || feries.iter().any(|(f, _)| *f == j)))
}

/// Les arrets du magasin qui suspendent ce contrat et croisent [debut, fin] (le FCTU les reporte, bloc 60).
pub fn arrets_du_contrat(ctx: &Contexte, paie: &crate::calcul::Paie, periode: &Periode) -> R<Vec<ArretSaisi>> {
    let cle = &paie.salarie.id;
    let mut out = Vec::new();
    for imp in du_salarie(&ctx.racine, cle)? {
        let Imprevu::Arret(a) = imp else { continue };
        if du_contrat(&a, cle, paie.engagement.numero.as_ref(), &paie.engagement.contrat().debut())? && arret_croise(&a, periode)? {
            out.push(a);
        }
    }
    Ok(out)
}

// ------------------------------------------------------ les lignes d'un permanent

/// Ce que le mois d'un contrat paye au mois, ou une de ses periodes elementaires, donne pour mesurer une absence
/// (`conges::lignes_du_mois`) : les bornes du
/// contrat dans le mois, le salaire que la ligne « mois » paie et les jours travailles payes qu'elle porte
/// (`droit::periodes::part_du_mois`), l'horaire du salarie qui les compte et les heures d'un jour
/// (`droit::conges::heures_par_jour`).
pub(crate) struct MoisDuContrat<'a> {
    /// Le contrat borne au mois.
    pub presence: Periode,
    pub mois: Mois,
    pub salaire_du_mois: Montant,
    pub heures_par_jour: Par<Heures, socle::grandeurs::Jours>,
    pub jours_payes: Jours,
    pub horaire: &'a droit::periodes::Horaire,
    /// Ce que vaut une heure chomee en activite partielle.
    pub heure: crate::activite_partielle::TermesDeLHeure,
    /// Une periode elementaire d'un mois que le contrat coupe, pas le mois entier : `presence` en a les jours, et les
    /// autres valeurs sont celles de ses termes (`periodes::TermesDUnePeriode`).
    pub une_periode: bool,
}

impl MoisDuContrat<'_> {
    /// LES HEURES DE TRAVAIL DU MOIS, au centieme, telles que le bulletin les ecrit.
    pub fn heures_du_mois(&self) -> Heures {
        (self.heures_par_jour * self.jours_payes).au_centieme()
    }

    /// LE TAUX DE L'HEURE D'ABSENCE : le salaire du mois sur ses heures de travail (Cass. soc. 11/02/1982). `None` : aucune
    /// heure.
    pub fn taux_de_l_heure(&self) -> Option<Par<Montant, Heures>> {
        let h = self.heures_du_mois();
        taux_exact(self.salaire_du_mois, h).filter(|_| h > Heures::ZERO)
    }

    /// LES HEURES QU'UNE ABSENCE RETIRE AU MOIS, au centieme, telles que le bulletin les ecrit : la retenue du bulletin et
    /// la garantie du maintien partent d'elles (`maintien::ajouter`).
    pub fn heures_d_absence(&self, absence: &Periode) -> R<Heures> {
        heures_d_absence(self.heures_par_jour, absence, self.mois, self.horaire)
    }

    /// CE QU'UN ELEMENT DU SALAIRE DU MOIS `montant` PAIE ENCORE quand les jours `sans_remuneration` ne le sont pas : il
    /// perd ce que perd le salaire, les heures de ces jours a son taux de l'heure (`heures_d_absence`, `taux_exact`), au
    /// centime ; rien, quand aucun jour du mois n'est remunere.
    pub fn part_remuneree(&self, montant: Montant, sans_remuneration: &std::collections::BTreeSet<Jour>) -> R<Montant> {
        let h = self.heures_du_mois();
        let Some(taux) = taux_exact(montant, h).filter(|_| h > Heures::ZERO) else { return Ok(montant) };
        // Les jours sans remuneration, en periodes d'un seul tenant.
        let mut suites: Vec<Periode> = Vec::new();
        for j in sans_remuneration.iter().copied().filter(|j| self.presence.contient(j)) {
            match suites.last_mut() {
                Some(s) if s.fin().lendemain()? == j => *s = Periode::du_au(s.debut(), j)?,
                _ => suites.push(Periode::du_jour(j)),
            }
        }
        let mut absentes = Heures::ZERO;
        for s in &suites {
            absentes += self.heures_d_absence(s)?;
        }
        Ok((montant - (absentes.min(h) * taux).au_centime()).max(Montant::ZERO))
    }
}

/// Les heures de travail que l'`absence` retire au `mois`, au centieme : les jours travailles de `horaire`, a `heures_par_jour`.
fn heures_d_absence(heures_par_jour: Par<Heures, Jours>, absence: &Periode, mois: Mois, horaire: &droit::periodes::Horaire) -> R<Heures> {
    let jours = droit::periodes::part_du_mois(absence, mois, droit::periodes::RegleDuMoisIncomplet::HoraireReel, horaire)?.jours;
    Ok((heures_par_jour * jours).au_centieme())
}

/// UN TAUX SANS ARRONDI : le quotient tel quel, sans zero inutile, pour que la quantite fois le taux, arrondi une fois
/// au centime par la ligne (`calcul::lignes_brut`), donne le montant du quotient -- et le salaire entier quand les
/// heures sont toutes celles du mois. Un taux arrondi au centime AVANT de multiplier laissait 0,07 EUR de salaire sur un
/// mois entier d'absence (2 310 / 151,67 = 15,23, x 151,67 = 2 309,93) : aucun texte ne l'arrondit (Cass. soc.
/// 11/02/1982, ci-dessous, est un quotient). `None` : aucune heure.
fn taux_exact(montant: Montant, heures: Heures) -> Option<Par<Montant, Heures>> {
    NonNul::de(heures).map(|h| socle::grandeurs::sans_zero(montant.par(h)))
}

/// LA FICHE DU SALARIE D'UN IMPREVU, rattachee a l'etablissement du contrat qu'il suspend (`calcul::etablissement_du_contrat`) :
/// un signalement d'arret porte l'etablissement de la derniere DSN mensuelle du contrat (cahier technique DSN 2026.1,
/// § 2.5.1, p. 67). Le contrat se lit dans la saisie du mois ou il commence ; introuvable, la fiche telle quelle.
pub fn fiche_du_salarie<I: Suspend>(ctx: &Contexte, imp: &I) -> R<SalarieDuContrat> {
    // Un imprevu ne lit du contrat que l'identite du salarie et l'etablissement : le metier de la carte n'y compte pas.
    let fiche = SalarieDuContrat::sans_carte(ctx.fiche_de(imp.salarie())?);
    let debut = imp.contrat_debut();
    let Some(data) = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.vue_du_mois(debut.mois_civil())? else { return Ok(fiche) };
    for e in &data.engagements {
        if e.debut != Some(debut) || e.salarie.as_ref() != Some(&fiche.id) {
            continue;
        }
        if !numeros_compatibles(imp.contrat_numero(), e.numero.as_ref()) {
            continue;
        }
        let mut f = fiche;
        f.etablissement = e.etablissement.clone();
        return Ok(f);
    }
    Ok(fiche)
}

/// Les imprevus du contrat qui croisent le mois, du premier au dernier jour : le contrat de `salarie` (la cle que la carte
/// ecrit) commence le `debut`, de numero `numero` (vide avant la validation).
pub fn du_contrat_dans_le_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, salarie: &IdSalarie, debut: &Jour, numero: Option<&NumeroContrat>, mois: Mois) -> R<Vec<Imprevu>> {
    crate::fiche_du_salarie(ctx, salarie)?;
    let mut out = Vec::new();
    for imp in du_mois_du_salarie(compagnie, mois, None, salarie)? {
        if du_contrat(&imp, salarie, numero, debut)? {
            out.push(imp);
        }
    }
    par_premier_jour(out)
}

/// LE SALAIRE QU'UN ARRET FAIT PERDRE A UN CONTRAT D'USAGE CE MOIS-CI. Ses jours perdus n'ont pas de ligne (un cachet qui ne se
/// joue pas ne se paie ni ne se declare) : la personne dit ce qu'ils auraient paye (`saisie::Carte::salaire_perdu`). La
/// caisse des Conges Spectacles le compte comme elle compte l'absence d'un contrat paye au mois, dont la rubrique est celle du
/// motif de l'arret (`Rubrique::part_perdue_aux_conges` : une part pour une maladie ordinaire, le tout pour les autres).
pub(crate) struct SalairePerdu {
    /// Ce que la caisse en compte.
    pub aux_conges: Option<Montant>,
    /// Ce qui reste a dire, ou ce qui n'en est pas compte.
    pub avis: Option<Avis>,
}

/// CE QUE LA CAISSE COMPTE DU SALAIRE PERDU, d'apres les arrets du mois.
#[derive(Clone, Copy, PartialEq)]
enum CompteDuSalairePerdu {
    Entier,
    Part(socle::grandeurs::Coefficient),
    /// Un motif que le logiciel ne paie pas : rien ne dit ce qu'elle en compte.
    Inconnu,
}

pub(crate) fn salaire_perdu(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &crate::saisie::Carte, mois: Mois) -> R<SalairePerdu> {
    let rien = SalairePerdu { aux_conges: None, avis: None };
    let (false, Some(cle)) = (e.nature_lue()?.mensuelle(), e.salarie.as_ref()) else { return Ok(rien) };
    let arrets = arrets_pendant_le_contrat(du_mois_du_salarie(compagnie, mois, None, cle)?, e, cle)?;
    let mut comptes = Vec::new();
    for a in &arrets {
        let compte = match droit::arrets::motif_d_arret(a.motif)?.and_then(|m| m.rubrique) {
            None => CompteDuSalairePerdu::Inconnu,
            Some(r) => match ctx.lu.catalogues()?.rubrique(&r, &ctx.lue_au)?.part_perdue_aux_conges {
                Some(part) => CompteDuSalairePerdu::Part(part),
                None => CompteDuSalairePerdu::Entier,
            },
        };
        if !comptes.contains(&compte) {
            comptes.push(compte);
        }
    }
    let texte = &textes()?.salaire_perdu_aux_conges;
    Ok(match (e.salaire_perdu, comptes.as_slice()) {
        (None, [] | [CompteDuSalairePerdu::Inconnu]) => rien,
        (Some(_), [CompteDuSalairePerdu::Inconnu]) => SalairePerdu {
            aux_conges: None,
            avis: Some(Avis::avertir(dit!("Salaire perdu non compté : la caisse ne dit pas ce qu'elle compte pour le motif de cet arrêt."), texte)),
        },
        (None, _) => SalairePerdu { aux_conges: None, avis: Some(Avis::avertir(dit!("Arrêt de travail : dites le salaire perdu, sinon ses congés payés seront plus bas."), texte)) },
        (Some(m), [CompteDuSalairePerdu::Entier]) => SalairePerdu { aux_conges: Some(m), avis: None },
        (Some(m), [CompteDuSalairePerdu::Part(part)]) => SalairePerdu { aux_conges: Some((m * *part).au_centime()), avis: None },
        (Some(_), []) => SalairePerdu { aux_conges: None, avis: Some(Avis::avertir(dit!("Salaire perdu non compté : aucun arrêt n'est saisi pendant ce contrat ce mois-ci."), texte)) },
        (Some(_), _) => SalairePerdu {
            aux_conges: None,
            avis: Some(Avis::avertir(dit!("Salaire perdu non compté : la caisse ne compte pas tous les arrêts de ce mois de la même façon."), texte)),
        },
    })
}

/// Les arrets, parmi les imprevus `imprevus` d'un mois du salarie `cle`, qui tombent pendant le contrat d'usage que dit la
/// carte `e` : ceux saisis sur lui, et ceux saisis sur un autre de ses contrats qui croisent ses dates. Un arret empeche le
/// salarie d'exercer, quel que soit le contrat ou il est ecrit (`cachets_dans`).
fn arrets_pendant_le_contrat(imprevus: Vec<Imprevu>, e: &crate::saisie::Carte, cle: &IdSalarie) -> R<Vec<ArretSaisi>> {
    let Some(debut) = e.debut_lu() else { return Ok(Vec::new()) };
    let dates = e.fin_lue().filter(|f| *f >= debut).map(|f| Periode::du_au(debut, f)).transpose()?;
    let mut out = Vec::new();
    for imp in imprevus {
        let pendant = match &dates {
            Some(p) => croise(&imp, p)?,
            None => false,
        };
        if pendant || du_contrat(&imp, cle, e.numero.as_ref(), &debut)? {
            if let Imprevu::Arret(a) = imp {
                out.push(a);
            }
        }
    }
    Ok(out)
}

/// Un arret traverse-t-il ce mois du contrat d'usage de la carte `e` ? Sa case du salaire perdu s'ouvre alors.
pub fn perd_du_salaire(racine: &Path, e: &crate::saisie::Carte, mois: Mois) -> R<bool> {
    let Some(cle) = e.salarie.as_ref() else { return Ok(false) };
    Ok(!arrets_pendant_le_contrat(croisant(du_salarie(racine, cle)?, mois, None)?, e, cle)?.is_empty())
}

/// LES LIGNES QU'UN IMPREVU DONNE AU MOIS D'UN PERMANENT -- le seul endroit qui les tire. Chaque imprevu du contrat
/// retire le salaire de ses heures d'absence dans le mois (bornees par le contrat) ; un arret le retire sous
/// la rubrique de son motif (`arrets-base.json`, `rubrique` ; le catalogue la marque `arret_de_travail`), une suspension non remuneree sous
/// `absence_non_remuneree`. Une suspension que `permanents-base.json` dit remuneree (637 : C. trav. L3142-2, « n'entrainent
/// pas de reduction de la remuneration ») ne retire rien. Le maintien de salaire d'un arret est celui SAISI SUR L'ARRET
/// pour ce mois (`maintien`) : la loi le dit (`droit::maintien::legal`), elle ne le verse pas -- les indemnites journalieres a
/// deduire (D1226-5) ne se devinent pas.
///
/// LA RETENUE AU REEL DU MOIS. « La retenue par heure d'absence d'un salarie paye au mois doit etre en
/// principe egale au quotient du salaire mensuel par le nombre d'heures de travail dans l'entreprise pour le mois
/// considere », et non sur un horaire moyen (Cass. soc. 11/02/1982, n° 80-40.359 ; 14/05/1987, n° 84-43.854 :
/// `atelier/reference/sources/suspension-non-remuneree/cass-soc-19820211-80-40359-JURITEXT000007009242.xml` et
/// `cass-soc-19870514-84-43854-JURITEXT000007018764.xml` ; la DDETS en tire « salaire mensualise / heures programmees sur
/// le mois », `dreets-limousin-qr-assmat-retenues-absence-20150101.txt`). Les heures d'absence se comptent au reel
/// (fiche DSN 2640, « sans application d'une regle de trois visant a rapprocher le volume d'absence a la quotite de
/// travail mensualisee » ; fiche 2693, exemple 10 : septembre 2026 entier, 154 h = 22 x 7 h ; exemple 4 : les jours
/// feries comptent parmi les heures du mois ; meme dossier) : les jours travailles de l'absence, comptes comme ceux du
/// salaire du mois (`droit::periodes::part_du_mois`, sur l'horaire du salarie : ses jours travailles, les feries qu'il ne
/// voit pas payes deja hors de son salaire), fois les heures d'un jour (`droit::conges::heures_par_jour`). La retenue est
/// le salaire du mois fois ces heures sur les heures payees du mois, au taux exact (`taux_exact`) : un mois entier
/// d'absence retire exactement le salaire du mois.
///
/// Rend aussi les jours travailles que les absences retirees ote du mois (un arret, une suspension non remuneree) :
/// `conges::lignes_du_mois` en tire les jours travailles du mois.
///
/// Et les jours d'absence que l'employeur ne remunere pas (CSS R. 242-2, I, al. 4, dernier tiret : le plafond est reduit
/// « pour tenir compte de periodes d'absence n'ayant pas donne lieu a remuneration » ; BOSS, assiette generale, § 840,
/// `boss/boss-assiette-generale-20260801.txt` l. 1160-1161), de date a date (§ 900) : chaque jour d'une suspension que
/// `permanents-base.json` ne dit pas remuneree (fiche DSN 3272 : « l'absence totale du salarie sans maintien de sa
/// remuneration normale par son employeur ») ; chaque jour d'un arret ou le maintien ne verse aucun complement
/// (`maintien::DuMois::jours_maintenus`, ce que `maintien::ajouter` a verse). Une suspension remuneree (637, L3142-2)
/// n'en donne aucun (§ 820). Ce que la paie verse d'autre pendant ces jours, `conges::lignes_du_mois` le regarde.
///
/// `m` : le mois, ou celle des `periodes` d'un mois que le contrat coupe ; elle ne porte que ses jours.
pub(crate) fn lignes_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &crate::saisie::Carte, mois: Mois, m: &MoisDuContrat, periodes: &[MoisDuContrat], au: &droit::natures::AuMois) -> R<LignesDesImprevus> {
    let qui = crate::conges::qui(ctx, e);
    let (mut lignes, mut avert, mut absents) = (Vec::new(), Vec::new(), Jours::ZERO);
    // Les jours d'absence sans remuneration : ceux des suspensions non remunerees, puis ceux des arrets (`arrets`), dont
    // les jours maintenus sortent une fois tous les arrets du mois passes.
    let (mut sans_remuneration, mut arrets) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let nat = e.nature_lue()?;
    let mut reduits = std::collections::BTreeMap::new();
    // Les sommes du mois, a zero avant le premier arret.
    let mut maintien = crate::maintien::DuMois::vide();
    let heures_du_mois = m.heures_du_mois();
    let taux_horaire = m.taux_de_l_heure();
    // Un contrat sans date de debut ecrite ne se designe pas : aucun imprevu ne peut le nommer (S21.G00.40.001).
    let imprevus: Vec<_> = e
        .debut
        .map(|debut| du_contrat_dans_le_mois(ctx, compagnie, crate::conges::salarie_de(e)?, &debut, e.numero.as_ref(), mois))
        .transpose()?
        .into_iter()
        .flatten()
        .collect();
    for imp in &imprevus {
        // Une periode du mois ne porte que les imprevus qui la traversent.
        if m.une_periode && !croise(imp, &m.presence)? {
            continue;
        }
        let (premier, dernier) = (premier_jour(imp)?, dernier_jour(imp)?);
        let dans_le_mois = absence(imp)?.and_then(|a| a.croise(&m.presence));
        let jours = match &dans_le_mois {
            Some(absence) => droit::periodes::part_du_mois(absence, m.mois, droit::periodes::RegleDuMoisIncomplet::HoraireReel, m.horaire)?.jours,
            None => Jours::ZERO,
        };
        let jours_d_absence = dans_le_mois.iter().flat_map(|a| a.jours()).collect::<Vec<Jour>>();
        let heures = match &dans_le_mois {
            Some(absence) => m.heures_d_absence(absence)?,
            None => Heures::ZERO,
        };
        // Les heures retirees et leur taux, quand le mois en retire.
        let retenue = || -> R<Option<(Heures, Par<Montant, Heures>)>> {
            match taux_horaire {
                Some(t) if heures > Heures::ZERO => Ok(Some((socle::grandeurs::courte(heures), t))),
                _ => Ok(None),
            }
        };
        let en_mots = socle::texte::virgule::<Heures>;
        let au_reel = format!(
            "{} d'absence {}, {} h sur les {} h de travail {}",
            if jours > Jours::UN { format!("{} jours travaillés", socle::texte::virgule(jours)) } else { format!("{} jour travaillé", socle::texte::virgule(jours)) },
            if m.une_periode { format!("entre le {} et le {}", m.presence.debut().jj_mm_aaaa(), m.presence.fin().jj_mm_aaaa()) } else { "ce mois-ci".to_string() },
            en_mots(heures),
            en_mots(heures_du_mois),
            if m.une_periode { "de ces jours-là, retirées au prorata de leur salaire" } else { "du mois, retirées au prorata du salaire du mois" }
        );
        if let Imprevu::Arret(arret) = imp {
            let code = arret.motif;
            let motif = droit::arrets::motif_d_arret(code)?;
            // Le bulletin nomme l'absence d'apres le motif de l'arret (S21.G00.60.001) : sa rubrique est celle du motif
            // (`arrets-base.json`, `rubrique`).
            let Some(rubrique) = motif.as_ref().and_then(|m| m.rubrique.clone()) else {
                return Err(socle::echec::cle(socle::mots!(
                    "{} : l'arrêt du {} au {} a pour motif {} ({}), que le logiciel ne paie pas : aucune ligne de bulletin ne \
nomme cette absence. Rien n'est calculé.",
                    qui,
                    premier.jj_mm_aaaa(),
                    dernier.jj_mm_aaaa(),
                    code,
                    libelle_du_motif(&motif)
                ), "arrets-base.json"));
            };
            if let Some((quantite, taux)) = retenue()? {
                let paiement = crate::ligne::PaiementDeLigne::Heures(quantite, taux);
                lignes.push(crate::LignePaie::RetenueArret(crate::ligne::RetenueArret { rubrique, paiement }));
            }
            absents += jours;
            arrets.extend(jours_d_absence);
            avert.push(
                Avis::info(dit!("Arrêt de travail ({}) du {} au {}.", libelle_du_motif(&motif), premier.jj_mm_aaaa(), dernier.jj_mm_aaaa()), &textes()?.arret_de_travail)
                    .et_selon(&textes()?.mois_incomplet)
                    .en_detail(detail!("{}. La DSN de chaque mois qu'il traverse le déclare.", au_reel)),
            );
            if motif.as_ref().is_some_and(|m| m.origine.is_some()) {
                crate::maintien::ajouter(ctx, compagnie, arret, &nat, mois, m, periodes, &mut maintien)?;
            }
        } else if let Imprevu::Suspension(s) = imp {
            let motif = verifier_motif_de_suspension(s.motif, &qui)?;
            let libelle = motif.libelle.as_str();
            if motif.remunere {
                avert.push(Avis::info(dit!("{} du {} au {} : rien n'est retiré du salaire.", libelle, premier.jj_mm_aaaa(), dernier.jj_mm_aaaa()), selon_du_motif(&motif)?));
            } else if s.motif == MotifDeSuspension::ChomageSansRupture && heures > Heures::ZERO {
                let chomage = HeuresChomees::de(s, m, periodes, heures)?;
                if let Some((_, taux)) = retenue()? {
                    let paiement = crate::ligne::PaiementDeLigne::Heures(socle::grandeurs::courte(chomage.heures), taux);
                    lignes.push(crate::LignePaie::composee(ABSENCE_NON_REMUNEREE, paiement));
                }
                if chomage.heures == heures {
                    absents += jours;
                    sans_remuneration.extend(jours_d_absence);
                } else if let Some(part) = crate::activite_partielle::part_travaillee(heures, chomage.heures) {
                    reduits.extend(jours_d_absence.into_iter().map(|j| (j, part)));
                }
                let (ligne, dits) = indemnite_d_activite_partielle(ctx, e, s, m, chomage.heures)?;
                lignes.extend(ligne);
                avert.extend(dits);
                if chomage.au_dela {
                    avert.push(Avis::avertir(
                        dit!("Son horaire n'a que {} h du {} au {} : corrigez les heures d'activité partielle, ou les dates.", en_mots(heures), premier.jj_mm_aaaa(), dernier.jj_mm_aaaa()),
                        selon_du_motif(&motif)?,
                    ));
                }
            } else {
                if let Some((quantite, taux)) = retenue()? {
                    let paiement = crate::ligne::PaiementDeLigne::Heures(quantite, taux);
                    lignes.push(crate::LignePaie::composee(ABSENCE_NON_REMUNEREE, paiement));
                }
                absents += jours;
                sans_remuneration.extend(jours_d_absence);
                avert.push(
                    Avis::info(dit!("{} du {} au {}, sans salaire.", libelle, premier.jj_mm_aaaa(), dernier.jj_mm_aaaa()), selon_du_motif(&motif)?)
                        .et_selon(&textes()?.mois_incomplet)
                        .en_detail(detail!("{}. La DSN de chaque mois qu'elle traverse la déclare.", au_reel)),
                );
            }
        }
    }
    if m.une_periode && !maintien.en_brut.is_empty() {
        // Le plus favorable des deux textes se juge, arret par arret, sur le mois entier, pas periode par periode.
        let mut du_mois = Vec::new();
        for p in periodes {
            let mut sien = crate::maintien::DuMois::vide();
            for imp in &imprevus {
                let Imprevu::Arret(arret) = imp else { continue };
                if droit::arrets::motif_d_arret(arret.motif)?.is_some_and(|x| x.origine.is_some()) {
                    crate::maintien::ajouter(ctx, compagnie, arret, &nat, mois, p, periodes, &mut sien)?;
                }
            }
            du_mois.push(sien);
        }
        maintien.garder_le_plus_favorable(&du_mois);
    }
    lignes.extend(crate::maintien::lignes(&maintien, &arrets, mois, au)?);
    sans_remuneration.extend(arrets.into_iter().filter(|j| !maintien.jours_maintenus.contains(j)));
    avert.extend(maintien.avis);
    Ok(LignesDesImprevus { lignes, avis: avert, absents, sans_remuneration, reduits })
}

/// CE QUE LES IMPREVUS DONNENT AU MOIS (`lignes_du_mois`) : leurs lignes, leurs avis, les jours travailles qu'ils otent, les
/// jours sans remuneration, et ceux que l'activite partielle reduit, avec la part de leur horaire qui se travaille.
pub(crate) struct LignesDesImprevus {
    pub lignes: Vec<crate::LignePaie>,
    pub avis: Vec<Avis>,
    pub absents: Jours,
    pub sans_remuneration: std::collections::BTreeSet<Jour>,
    pub reduits: std::collections::BTreeMap<Jour, socle::grandeurs::Coefficient>,
}

/// Les heures chomees d'une activite partielle dans une periode ; `au_dela` : la compagnie en a saisi plus que l'horaire.
struct HeuresChomees {
    heures: Heures,
    au_dela: bool,
}

impl HeuresChomees {
    /// CELLES DE `s` DANS `m`, dont l'horaire en programme `programmees` : toutes quand la compagnie n'en dit pas ; sinon
    /// les siennes. Quand le contrat change pendant l'absence, la compagnie dit celles d'avant et celles d'apres
    /// (`SuspensionSaisie::heures_avant`) ; entre les `periodes` qu'elle ne distingue pas, elles se proposent a proportion
    /// de l'horaire (`AbsenceCoupee::partagees`).
    fn de(s: &SuspensionSaisie, m: &MoisDuContrat, periodes: &[MoisDuContrat], programmees: Heures) -> R<HeuresChomees> {
        let Some(en_tout) = s.heures else { return Ok(HeuresChomees { heures: programmees, au_dela: false }) };
        let siennes = match periodes {
            [premiere, ..] if m.une_periode => {
                let avant = |p: &MoisDuContrat| p.presence == premiere.presence;
                let (dites, avec): (Heures, Vec<&MoisDuContrat>) = match s.heures_avant {
                    Some(h) if avant(m) => (h, vec![m]),
                    Some(h) => (en_tout - h, periodes.iter().filter(|p| !avant(p)).collect()),
                    None => (en_tout, periodes.iter().collect()),
                };
                let absence = Periode::du_au(s.debut, s.fin)?;
                let mut toutes = Heures::ZERO;
                for p in avec {
                    if let Some(commune) = absence.croise(&p.presence) {
                        toutes += p.heures_d_absence(&commune)?;
                    }
                }
                a_proportion(dites, programmees, toutes)
            }
            _ => en_tout,
        };
        Ok(HeuresChomees { heures: siennes.min(programmees), au_dela: siennes > programmees })
    }
}

/// Les heures `dites` que l'horaire `siennes` prend, sur `toutes` : une proposition, que la personne voit et change.
fn a_proportion(dites: Heures, siennes: Heures, toutes: Heures) -> Heures {
    match NonNul::de(toutes).filter(|_| toutes != siennes) {
        Some(toutes) => (dites.par(toutes) * siennes).au_centieme(),
        None => dites,
    }
}

/// UNE ABSENCE QUE LE CONTRAT TRAVERSE EN CHANGEANT : le jour ou il change, et les heures de travail que son horaire
/// programme pendant elle, avant ce jour et depuis. La compagnie dit les heures chomees de chaque cote.
#[derive(Debug, Clone, Copy)]
pub struct AbsenceCoupee {
    pub change_le: Jour,
    pub avant: Heures,
    pub apres: Heures,
}

impl AbsenceCoupee {
    /// L'`absence` du contrat de la carte `e`, telle qu'elle se lit au `mois` ; `None` : le contrat ne change pas pendant elle.
    pub fn de(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, e: &crate::saisie::Carte, mois: Mois, absence: &Periode) -> R<Option<AbsenceCoupee>> {
        let nat = e.nature_lue()?;
        let Some(au) = nat.au_mois().filter(|_| !nat.stage()) else { return Ok(None) };
        let contrat = crate::conges::mois_au_contrat(ctx, compagnie, e, &nat, &au, mois)?;
        let [premiere, seconde, ..] = contrat.termes.as_slice() else { return Ok(None) };
        let change_le = seconde.periode.debut();
        if absence.debut() >= change_le || absence.fin() < change_le {
            return Ok(None);
        }
        let mut coupee = AbsenceCoupee { change_le, avant: Heures::ZERO, apres: Heures::ZERO };
        for t in &contrat.termes {
            let Some(commune) = absence.croise(&t.periode) else { continue };
            let h = heures_d_absence(t.heures_par_jour, &commune, mois, &contrat.horaire)?;
            if t.periode == premiere.periode {
                coupee.avant += h;
            } else {
                coupee.apres += h;
            }
        }
        Ok(Some(coupee))
    }

    /// Les heures chomees `dites` pour toute l'absence, avant le changement et depuis, a proportion de l'horaire.
    pub fn partagees(&self, dites: Heures) -> (Heures, Heures) {
        let avant = a_proportion(dites, self.avant, self.avant + self.apres);
        (avant, dites - avant)
    }
}

/// L'INDEMNITE D'ACTIVITE PARTIELLE de l'absence `s` dans `m`, dont `heures` ne se
/// travaillent pas : sa ligne, et ce que la paie en dit.
fn indemnite_d_activite_partielle(ctx: &Contexte, e: &crate::saisie::Carte, s: &SuspensionSaisie, m: &MoisDuContrat, heures: Heures) -> R<(Option<crate::LignePaie>, Vec<Avis>)> {
    use crate::activite_partielle as ap;
    let jour = s.debut.max(m.presence.debut());
    let bareme = ctx.bareme(&jour)?;
    let regle = &bareme.activite_partielle;
    let Some(h) = ap::heure_chomee(regle, ctx.smic(&jour)?, &m.heure).filter(|_| !heures.est_nul()) else { return Ok((None, Vec::new())) };
    let taux = match s.taux {
        Some(dit) => dit,
        None => h.indemnite,
    };
    let paiement = crate::ligne::PaiementDeLigne::Heures(socle::grandeurs::courte(heures), socle::grandeurs::courte(taux));
    let mut avis = ap::avis(regle, &h, s.taux, heures)?;
    let fiche = fiche_du_salarie(ctx, s)?;
    let hors_de_france = !fiche.domicile_fiscal().assujetti_a_la_csg();
    avis.extend(ap::avis_des_cotisations(droit::bareme::etablissement_en_alsace_moselle(&ctx.entreprise, e.etablissement.as_ref()), hors_de_france)?);
    Ok((Some(crate::LignePaie::composee(ap::INDEMNITE.code(), paiement)), avis))
}

// ------------------------------------------------------------- les jours payes

/// Le libelle d'un motif d'arret, tel que la norme le nomme ; un code qu'elle ne connait pas se dit tel.
fn libelle_du_motif(motif: &Option<droit::arrets::CodeDuBloc60<MotifDArret>>) -> &str {
    match motif {
        Some(m) => &m.libelle,
        None => "inconnu de la norme",
    }
}

/// LES CACHETS ET SERVICES DE LA SAISIE QUI TOMBENT DANS UN IMPREVU : pour chaque mois saisi qu'il croise, les lignes des
/// engagements du MEME salarie (tout contrat : un arret de travail est une suspension « durant laquelle le salarie ne
/// peut exercer son activite », bloc S21.G00.60 p. 265) dont une date tombe entre son premier et son dernier jour
/// d'absence. Une ligne par ligne de saisie, avec les seules dates qui tombent dedans, pour qu'on les retire une a une,
/// et la carte ou elles se retirent (`CarteDuRetrait` ; `None` : elle porte deja une modification, qui s'ecrit ou
/// s'annule d'abord). Le moteur ne retire rien (regle 1).
pub fn cachets_dans(ctx: &Contexte, imp: &Imprevu) -> R<Vec<(CachetPaye, Option<CarteDuRetrait>)>> {
    let mut out = Vec::new();
    let Some(absence) = absence(imp)? else { return Ok(out) };
    let stock = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    for mois in absence.mois() {
        let Some(data) = stock.vue_du_mois(mois)? else { continue };
        // L'adresse de chaque carte, telle que l'ecran du mois la rend (`stock::AdresseDeLaCarte`).
        let adresses = stock.adresses_du_mois(mois)?;
        let modifiees = stock.du_mois(mois)?.iter().map(|o| o.brut.brouillon.is_some()).collect();
        out.extend(cachets_de_la_saisie(ctx, &data, adresses, modifiees, imp, &absence)?);
    }
    Ok(out)
}

/// LA CARTE D'OU SE RETIRENT LES JOURS PAYES PENDANT UN IMPREVU : son adresse, si elle est validee (le retrait s'ecrit
/// alors dans son brouillon), et la periode de son contrat quand elle ne tient qu'a ses jours joues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarteDuRetrait {
    pub adresse: crate::stock::AdresseDeLaCarte,
    pub validee: bool,
    periode: (Option<Jour>, Option<Jour>),
    /// D'un arret, sur un contrat d'usage : le salaire que la carte dit deja perdu.
    deja_perdu: Option<Montant>,
    /// Et ce que chaque jour retirable paie, ligne par ligne, que la caisse des Conges Spectacles compte ; `None` : sa ligne
    /// ne le dit pas.
    salaires: Vec<(crate::ligne::RangDeLigne, Jour, Option<Montant>)>,
}

impl CarteDuRetrait {
    /// CE QUI RETIRE `jours` DE LA CARTE (chacun avec la ligne qui le paie), sans raccourcir le contrat : ses dates
    /// s'ecrivent quand elles se deduisaient des jours retires. Un arret suspend le contrat, il n'en change pas le terme
    /// (code du travail, L1243-6 : `atelier/reference/sources/legifrance-20261105/`). Ce qu'ils payaient s'ajoute au salaire
    /// perdu de la carte, que la personne voit et change (`saisie::Carte::salaire_perdu`) ; quand l'un d'eux ne dit pas ce
    /// qu'il payait, la somme serait trop basse : la case se vide, et la paie la demande (`salaire_perdu`).
    pub fn retirer(&self, mut jours: Vec<(crate::ligne::RangDeLigne, Jour)>) -> crate::carte::Changements {
        use crate::carte::{Changement, Changements, GesteDeLigne};
        // Du bas de la carte vers le haut, le plus tardif d'abord : une ligne que son dernier jour vide ne decale pas
        // celles dont on retire ensuite un jour.
        jours.sort_by(|a, b| b.cmp(a));
        jours.dedup();
        let (debut, fin) = self.periode;
        let dates = debut.map(|d| Changement::Debut(Some(d))).into_iter().chain(fin.map(|f| Changement::Fin(Some(f))));
        let retires: Vec<Option<Montant>> = self.salaires.iter().filter(|(l, j, _)| jours.contains(&(*l, *j))).map(|(_, _, m)| *m).collect();
        let perdu = (!retires.is_empty()).then(|| Changement::SalairePerdu(retires.into_iter().chain(self.deja_perdu.map(Some)).sum::<Option<Montant>>()));
        Changements::de(dates.chain(perdu).chain(jours.into_iter().map(|(ligne, jour)| Changement::Ligne(GesteDeLigne::RetirerUnJour { ligne, jour }))).collect())
    }
}

/// UNE LIGNE DE LA SAISIE PAYEE PENDANT UN IMPREVU (`cachets_dans`) : son mois, l'engagement de la saisie et sa ligne
/// (leur rang), son contrat et son spectacle, sa rubrique et son libelle, ses seules dates qui tombent dans l'imprevu
/// (AAAA-MM-JJ), sa quantite et son taux.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CachetPaye {
    pub mois: Mois,
    pub engagement: crate::saisie::RangDansLeMois,
    pub numero: Option<crate::numeros::NumeroContrat>,
    pub spectacle: Option<droit::contexte::IdSpectacle>,
    pub ligne: crate::ligne::RangDeLigne,
    pub rubrique: droit::catalogue::CodeDeRubrique,
    pub libelle: String,
    pub dates: Vec<Jour>,
    pub quantite: Option<crate::ligne::QuantiteDeLigne>,
    #[serde(serialize_with = "crate::ligne::en_texte::option::taux")]
    pub taux: Option<crate::ligne::TauxDeLigne>,
}

fn cachets_de_la_saisie(ctx: &Contexte, data: &crate::saisie::VueDuMois, adresses: Vec<crate::stock::AdresseDeLaCarte>, modifiees: Vec<bool>, imp: &Imprevu, absence: &Periode) -> R<Vec<(CachetPaye, Option<CarteDuRetrait>)>> {
    let mut out = Vec::new();
    if adresses.len() != data.engagements.len() || modifiees.len() != adresses.len() {
        return Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Les cartes {} ne s'alignent pas sur ses engagements."), socle::texte::de(&data.mois.libelle(socle::mois::Graphie::Accentuee)))));
    }
    for ((i, e), (adresse, modifiee)) in crate::saisie::RangDansLeMois::de_chacun(&data.engagements).zip(adresses.into_iter().zip(modifiees)) {
        if e.salarie.as_ref() != Some(imp.salarie()) {
            continue;
        }
        // Un contrat sans terme n'a pas de fin deduite, et une fin ecrite ne se reecrit pas.
        let nat = e.nature_lue()?;
        let au_terme = !nat.duree_indeterminee;
        let salaires = match est_un_arret(imp) && !nat.mensuelle() {
            true => salaires_des_jours(ctx, e, data.mois, absence)?,
            false => Vec::new(),
        };
        let periode = (e.debut.is_none().then(|| e.debut_lu()).flatten(), (au_terme && e.fin.is_none()).then(|| e.fin_lue()).flatten());
        let carte = (!modifiee).then(|| CarteDuRetrait { adresse, validee: e.est_validee(), periode, deja_perdu: e.salaire_perdu, salaires });
        out.extend(cachets_de_l_engagement(ctx, data.mois, i, e, absence)?.into_iter().map(|c| (c, carte.clone())));
    }
    Ok(out)
}

/// CE QUE PAIE CHAQUE JOUR DE L'`absence` sur les lignes de la carte `e` que la caisse des Conges Spectacles compte : la
/// quantite que le jour porte (`LignePaie::quantites_des_jours`), au prix de sa ligne ou au tarif que la paie lui donne
/// (`lignes_au_tarif`) ; le montant d'une ligne qui n'a que ce jour. `None` : la ligne ne le dit pas.
fn salaires_des_jours(ctx: &Contexte, e: &crate::saisie::Carte, mois: Mois, absence: &Periode) -> R<Vec<(crate::ligne::RangDeLigne, Jour, Option<Montant>)>> {
    let au_tarif = crate::lignes_au_tarif(ctx, e.lignes(), mois)?;
    let lignes = match &au_tarif {
        Some(l) => l.as_slice(),
        None => e.lignes(),
    };
    let mut out = Vec::new();
    for (j, l) in crate::ligne::RangDeLigne::de_chacun(lignes) {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        if !r.conges_spectacles || !l.paie() {
            continue;
        }
        let jours = l.jours();
        let salaires: Vec<Option<Montant>> = match (l.quantites_des_jours(r.unite), jours.as_slice()) {
            (Some(quantites), _) => quantites
                .into_iter()
                .map(|q| match q {
                    Some(q) => l.prix_dit().map(|prix| crate::ligne::PaiementDeLigne::de(q, prix).montant().au_centime()),
                    // Un jour qui ne dit pas sa quantite n'est pas paye.
                    None => Some(Montant::ZERO),
                })
                .collect(),
            (None, [_]) => vec![l.montant_dit()],
            (None, _) => vec![None; jours.len()],
        };
        out.extend(jours.into_iter().zip(salaires).filter(|(jour, _)| absence.contient(jour)).map(|(jour, s)| (j, jour, s)));
    }
    Ok(out)
}

/// Les lignes de l'engagement `e` (de rang `i` dans `mois`) datees d'un jour de l'`absence`.
fn cachets_de_l_engagement(ctx: &Contexte, mois: Mois, i: crate::saisie::RangDansLeMois, e: &crate::saisie::Carte, absence: &Periode) -> R<Vec<CachetPaye>> {
    let mut out = Vec::new();
    for (j, l) in crate::ligne::RangDeLigne::de_chacun(e.lignes()) {
        // Une ligne qui ne paie rien n'est pas un jour paye (`LignePaie::paie`).
        if !l.paie() {
            continue;
        }
        let dedans: Vec<Jour> = l.jours().into_iter().filter(|x| absence.contient(x)).collect();
        if dedans.is_empty() {
            continue;
        }
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        out.push(CachetPaye {
            mois,
            engagement: i,
            numero: e.numero.clone(),
            spectacle: e.spectacle.clone(),
            ligne: j,
            libelle: r.libelle,
            rubrique: l.rubrique().clone(),
            dates: dedans,
            quantite: l.quantite(r.unite),
            taux: l.taux(r.unite),
        });
    }
    Ok(out)
}

/// UN JOUR PAYE PENDANT UN IMPREVU EST NOMME (regle 1 : le moteur montre, il ne retire rien). Pour chaque engagement de
/// la saisie (dans l'ordre de `engagements`), l'avertissement de chaque imprevu qui nomme ses lignes datees d'un jour d'absence :
/// un arret de travail est une suspension « durant laquelle le salarie ne peut exercer son activite » (bloc S21.G00.60,
/// cahier technique DSN 2026.1 p. 265), une autre suspension, une raison « pour laquelle le contrat est suspendu »
/// (bloc S21.G00.65, p. 281).
pub fn avertir_les_jours_payes(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, data: &crate::saisie::VueDuMois) -> R<Vec<Vec<Avis>>> {
    let engagements = &data.engagements;
    // Les imprevus des seuls salaries de la saisie (`du_salarie`).
    let mut salaries: Vec<IdSalarie> = Vec::new();
    for cle in engagements.iter().filter_map(|e| e.salarie.clone()) {
        if !salaries.contains(&cle) {
            salaries.push(cle);
        }
    }
    let mut siens = Vec::new();
    for cle in &salaries {
        siens.extend(compagnie.imprevus_du_salarie(cle)?);
    }
    // Les avertissements de chaque engagement, l'un apres l'autre : ceux de ses lignes, imprevu par imprevu.
    let mut out: Vec<Vec<Avis>> = Vec::new();
    for (i, e) in crate::saisie::RangDansLeMois::de_chacun(engagements) {
        let mut siens_avis = Vec::new();
        for imp in siens.iter().filter(|imp| e.salarie.as_ref() == Some(imp.salarie())) {
            let Some(absence) = absence(imp)? else { continue };
            let payes = cachets_de_l_engagement(ctx, data.mois, i, e, &absence)?;
            if !payes.is_empty() {
                siens_avis.push(avertir_ce_qui_est_paye(imp, &payes, &absence)?);
            }
        }
        out.push(siens_avis);
    }
    Ok(out)
}

/// L'avertissement des lignes `payes` d'un engagement, datees d'un jour de l'`absence` de l'imprevu `imp`.
fn avertir_ce_qui_est_paye(imp: &Imprevu, payes: &[CachetPaye], absence: &Periode) -> R<Avis> {
    let (premier, dernier) = (absence.debut(), absence.fin());
    let lignes: Vec<String> = payes.iter().map(|c| format!("{} le {}", c.libelle, c.dates.iter().map(Jour::jj_mm_aaaa).collect::<Vec<_>>().join(", "))).collect();
    let (quoi, selon) = match imp {
        Imprevu::Arret(_) => ("l'arrêt", Selon::from(&textes()?.activite_pendant_un_arret)),
        Imprevu::Suspension(s) => ("l'absence", selon_du_motif(&proprietes_du_motif(s.motif, &imp.salarie().to_string())?)?),
    };
    Ok(Avis::avertir(
        dit!("Des jours sont payés pendant {} du {} au {} : retirez-les, ou corrigez les dates.", quoi, premier.jj_mm_aaaa(), dernier.jj_mm_aaaa()),
        selon,
    )
    .en_detail(detail!("{}.", lignes.join(" ; "))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un fichier d'imprevu, ses cles dans l'ordre et chaque valeur ecrite en JSON.
    type Cles = Vec<(&'static str, String)>;

    fn texte(cles: &Cles) -> String {
        format!("{{{}}}", cles.iter().map(|(k, v)| format!(r#""{}":{}"#, k, v)).collect::<Vec<_>>().join(","))
    }

    fn lu(cles: &Cles) -> R<Imprevu> {
        socle::forme::lire_texte(&texte(cles), ILLISIBLE)
    }

    fn pose(cles: &mut Cles, cle: &str, valeur: &str) {
        cles.iter_mut().find(|(k, _)| *k == cle).unwrap().1 = valeur.to_string();
    }

    fn cles(paires: &[(&'static str, &str)]) -> Cles {
        paires.iter().map(|(k, v)| (*k, v.to_string())).collect()
    }

    /// Un arret tel que le moteur l'ecrit : chaque cle y est, nulle quand elle n'a pas de valeur.
    fn arret_entier() -> Cles {
        cles(&[("genre", r#""arret""#), ("salarie", r#""X""#), ("contrat_debut", r#""2026-01-01""#), ("contrat_numero", r#""XX1.26.01""#),
            ("motif", r#""01""#), ("dernier_jour_travaille", r#""2026-02-02""#), ("debut", r#""2026-02-03""#), ("fin_previsionnelle", r#""2026-02-10""#),
            ("subrogation", "null"), ("periode_de_subrogation", "null"), ("reprise", "null"), ("reprise_motif", "null"),
            ("date_accident", "null"), ("jours_deja_indemnises", "null"), ("ij_brute", "null"), ("ij_nette", "null"), ("ij_brute_majoree", "null"),
            ("ij_nette_majoree", "null"), ("prolongations", "[]"), ("reprises", "[]"), ("saisi_le", r#""2026-02-03 10:00""#), ("qui", r#""interface""#), ("note", "null")])
    }

    /// S21.G00.60.002 : « la veille de la date de debut de la prescription de l'arret de travail, sauf [...] arret prescrit
    /// lors d'un jour travaille : le dernier jour travaille correspond alors a la date de l'arret » (bloc-S21.G00.60.txt,
    /// p. 266-267) ; l'absence va du lendemain a la veille de la reprise (S21.G00.60.010).
    #[test]
    fn la_dsn_declare_la_veille_du_debut_prescrit_et_l_absence_court_de_ce_debut() {
        let mut v = arret_entier();
        pose(&mut v, "dernier_jour_travaille", r#""2026-03-06""#);
        pose(&mut v, "debut", r#""2026-03-09""#);
        pose(&mut v, "fin_previsionnelle", r#""2026-03-20""#);
        let a = lu(&v).unwrap();
        assert_eq!((dernier_jour_declare(a.arret().unwrap()).unwrap().iso(), premier_jour(&a).unwrap().iso()), ("2026-03-08".into(), "2026-03-09".into()));
        pose(&mut v, "debut", r#""2026-03-06""#);
        let a = lu(&v).unwrap();
        assert_eq!((dernier_jour_declare(a.arret().unwrap()).unwrap().iso(), premier_jour(&a).unwrap().iso()), ("2026-03-06".into(), "2026-03-07".into()));
        assert_eq!(dernier_jour(&a).unwrap().iso(), "2026-03-20");
        pose(&mut v, "reprise", r#""2026-03-15""#);
        assert_eq!(dernier_jour(&lu(&v).unwrap()).unwrap().iso(), "2026-03-14");
    }
}
