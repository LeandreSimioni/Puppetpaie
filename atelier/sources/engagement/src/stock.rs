//! OU VIVENT LES ENGAGEMENTS : `engagements/AAAA-MM.json`, le fichier du mois ou chaque engagement commence. Un
//! engagement est UN objet, qu'il dure un jour ou six mois ; il n'est ecrit que la. Ses paies n'y sont pas : chacune vit dans le
//! fichier de son mois (`paies`).
//!
//! Le fichier d'un mois (`FichierDuMois`) : le mois, le cachet par defaut du mois, que le calcul lit pour chaque
//! engagement du mois, et ses engagements ; le mois ne porte rien d'autre.
//!
//! UN ENGAGEMENT ECRIT (`Ecrit`) porte sa saisie (`Saisie`) et ce que le moteur tient seul : sa validation, celle
//! qu'une modification va remplacer, ses versions passees (`etats`), pour qui son numero de contrat a ete donne
//! (`numeros`), qu'il n'est plus actif, ce que l'import a lu de lui (`importe`). SA SAISIE est la carte de son premier
//! mois, telle que l'ecran l'ecrit ; ses avenants : ce qui definit le contrat (ses termes, `saisie::Groupe::Terme`) vaut
//! jusqu'a ce qu'il change, et un changement s'ecrit date (`Avenant`), valant de son jour au changement suivant ; et les
//! faits de chaque mois d'apres le premier (ses lignes, ses conges pris, ses primes). Ce que l'engagement dit d'un mois,
//! sa VUE (`Objet::vue`), se lit a la date : chaque terme a la fin du mois, les faits du mois ; un mois sans faits d'un
//! contrat d'usage prend les jours que son planning y met. Le salarie, les bornes et le numero du contrat sont ceux de
//! l'engagement (`saisie::Groupe::Partage`), dans tous ses mois.
//!
//! LE MOIS DE L'ECRAN (`vue_du_mois`) montre les engagements qui le touchent : ceux de son fichier, et ceux des fichiers
//! d'avant qui courent encore : ce que les calculs lisent. Une carte de l'ecran ecrit son engagement, et lui seul
//! (`ecrire_la_carte`).
//!
//! L'identite d'un engagement : son salarie et son premier jour, et son rang
//! parmi ceux du meme salarie et du meme jour (`identites`) : deux contrats d'usage du meme jour. Un contrat au mois
//! n'en a qu'un par salarie et par jour (`refuser_un_second_contrat_au_mois`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use socle::grandeurs::{Jours, MontantUnitaire};
use socle::fichiers::{EmpreinteDeSaisie, NomDeFichier};

use droit::contexte::{Contexte, IdSalarie};
use crate::saisie::{Avant, Carte, Champ, Groupe, RangDansLeMois, VueDuMois};
use socle::date::Jour;
use socle::mois::{Graphie, Mois};
use socle::paris::Moment;
use socle::echec::{refus, R};

/// Le dossier des engagements, sous les donnees de la compagnie : seul le stock le nomme.
pub(crate) const DOSSIER: NomDeFichier = NomDeFichier::du_moteur("engagements");

/// La phrase d'un fichier d'engagements qui n'a pas sa forme.
const ABIME: &str = "Un mois d'engagements ne se relit pas : il est abîmé.";

/// Les trois dossiers que le stock tient, un fichier par mois : les engagements (`DOSSIER`), les paies du mois
/// (`paies::DOSSIER`) et ce qu'elles apportent a l'annee (`paies::APPORTS`), que seul `paies` lit et ecrit. Un brouillon
/// (`Brouillon`) les tient tous les trois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Dossier {
    Engagements,
    Paies,
    Apports,
}

impl Dossier {
    pub(crate) fn nom(self) -> NomDeFichier {
        match self {
            Dossier::Engagements => DOSSIER,
            Dossier::Paies => crate::paies::DOSSIER,
            Dossier::Apports => crate::paies::APPORTS,
        }
    }
}

// ------------------------------------------------------------------ les formes

/// LE FICHIER D'ENGAGEMENTS D'UN MOIS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FichierDuMois {
    pub mois: Mois,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub taux_cachet: Option<MontantUnitaire>,
    pub engagements: Vec<Ecrit>,
}

/// UN ENGAGEMENT ECRIT : sa saisie, et ce que le moteur tient seul.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ecrit {
    pub saisie: Saisie,
    /// Sa validation (`etats`).
    pub valide: Option<Validation>,
    /// La validation qu'une modification va remplacer (`etats::modifier`).
    pub precedente: Option<Validation>,
    /// Ses versions passees, de la plus ancienne a la plus recente (`etats`).
    pub versions: Vec<VersionPassee>,
    /// Pour qui son numero de contrat a ete donne (`numeros`).
    pub numero_pour: Option<crate::numeros::NumeroPour>,
    /// Il n'est plus actif (`etats::desactiver`) : il ne touche plus aucun mois (`Objet::couvre`), ne se calcule plus,
    /// n'entre dans aucun document ni aucune declaration ; il se lit (`non_actifs_du_mois`).
    pub non_actif: Option<NonActif>,
    /// Ce que l'import a lu de lui (`importe::Pieces`).
    pub importe: Option<crate::importe::Pieces>,
    /// VALIDE, LA CARTE QU'ON MODIFIE, PAS ENCORE ECRITE (Leandre, 11/12/2026 : « Quand une carte elle est déjà validée,
    /// elle reste validée. Le brouillon, il se rajoute par-dessus. De toute façon, il compte pour rien, à part pour ce
    /// qui est affiché ») : un brouillon comme un autre, que `enregistrer-saisie` ecrit, que l'ecran montre a la place de
    /// la carte validee, et qu'aucun calcul ne lit. « Modifier l'engagement » le pose sur la saisie et le revalide
    /// (`etats::modifier` le retire), « Annuler » l'efface. Absent : rien ne se modifie.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brouillon: Option<CarteEnBrouillon>,
}

/// LE BROUILLON D'UNE CARTE VALIDEE (`Ecrit::brouillon`, `rappel::Versement::brouillon`) : la carte de l'ecran de `mois`,
/// telle qu'on l'a changee, case par case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarteEnBrouillon {
    pub mois: Mois,
    pub carte: Carte,
}

/// LA SAISIE D'UN ENGAGEMENT : la carte de son premier mois, ses avenants dates, les faits de ses mois d'apres. C'est
/// aussi ce qu'une validation garde (`Validation::saisie`). Elle se lit par sa forme ecrite (`SaisieEcrite`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "SaisieEcrite")]
pub struct Saisie {
    pub carte: Carte,
    /// Les termes qui changent apres le premier mois, du plus ancien au plus recent.
    pub avenants: Vec<Avenant>,
    /// Ce que chaque mois d'apres le premier dit de lui seul (`Groupe::Fait`, `Groupe::Fin`).
    pub faits: BTreeMap<Mois, Carte>,
    /// LES METIERS CREES QUE SES CARTES CHOISISSENT, TELS QU'ELLES LES ONT CHOISIS (Leandre, 01/12/2026 : « le métier
    /// appartient à l'engagement ») : la ligne de Configuration › Métiers de chaque code cree que nomment sa carte et
    /// ses avenants, prise quand sa carte choisit le code (`figer_les_metiers`), et gardee tant qu'elle le nomme ; une
    /// ligne modifiee dans la liste ne change que les cartes qui la choisissent ensuite. Une validation garde la saisie
    /// telle qu'elle est, ses lignes comprises, et rien ne les reecrit ensuite. Vide, il ne s'ecrit pas : une saisie
    /// ecrite avant lit la liste telle qu'elle est pour un code qu'elle nommait deja.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub metiers_crees: Vec<droit::emplois::MetierCree>,
}

/// LA FORME ECRITE D'UNE SAISIE, telle qu'une installation l'a ecrite : une case qu'aucune nature de l'engagement n'a
/// plus (le lieu, les primes, la faute grave d'un CDDU ecrit avant que sa carte les perde) se lit et ne dit rien
/// (`carte::sans_les_cases_retirees`), dans sa carte, ses avenants et ses faits ; la saisie se reecrit sans elle au
/// premier enregistrement. Ce qu'une carte d'aujourd'hui ecrit se refuse toujours (`Brouillon::de_la_carte`,
/// `CarteValide::depuis`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaisieEcrite {
    carte: Carte,
    avenants: Vec<Avenant>,
    faits: BTreeMap<Mois, Carte>,
    #[serde(default)]
    metiers_crees: Vec<droit::emplois::MetierCree>,
}

impl From<SaisieEcrite> for Saisie {
    fn from(e: SaisieEcrite) -> Saisie {
        let natures: Vec<droit::natures::NatureDeContrat> = std::iter::once(&e.carte).chain(e.avenants.iter().map(|a| &a.termes)).filter_map(|c| c.nature).collect();
        let mut s = Saisie { carte: e.carte, avenants: e.avenants, faits: e.faits, metiers_crees: e.metiers_crees };
        for c in std::iter::once(&mut s.carte).chain(s.avenants.iter_mut().map(|a| &mut a.termes)).chain(s.faits.values_mut()) {
            crate::carte::sans_les_cases_retirees(c, &natures);
        }
        s
    }
}

impl Saisie {
    /// LA LIGNE CHOISIE DU METIER `code`, s'il est un metier cree que cette saisie porte.
    pub fn ligne_choisie(&self, code: &droit::emplois::CodeEmploi) -> Option<&droit::emplois::MetierCree> {
        self.metiers_crees.iter().find(|m| m.code == *code)
    }

    /// Les codes des metiers crees que nomment sa carte et ses avenants, chacun une fois, dans leur ordre.
    fn codes_crees(&self) -> Vec<droit::emplois::CodeEmploi> {
        let mut codes: Vec<droit::emplois::CodeEmploi> = Vec::new();
        for c in std::iter::once(&self.carte).chain(self.avenants.iter().map(|a| &a.termes)).filter_map(|c| c.metier.as_ref()) {
            if c.numero_cree().is_some() && !codes.contains(c) {
                codes.push(c.clone());
            }
        }
        codes
    }
}

/// LA LIGNE D'UN METIER CREE SE PREND QUAND LA CARTE LE CHOISIT, ET SE GARDE TANT QU'ELLE LE NOMME (`Saisie::metiers_crees`) :
/// a l'ecriture de sa carte (`poser_sur`, `ecrire_la_carte`), la saisie `s` de l'engagement qui etait `avant` garde la
/// ligne de chaque code cree qu'elle nomme encore ; un code qu'elle nomme et que l'engagement nomme deja (sa saisie
/// d'avant, sa validation mise de cote `precedente`, sa validation `valide`) reprend la ligne de la premiere qui le nomme :
/// revenir au metier signe ne change rien ; seul un code que rien de l'engagement ne nomme prend la ligne de la liste
/// telle qu'elle est ; une ligne qu'elle ne nomme plus s'en va. Rien d'autre ne touche ces lignes : ni l'ecriture d'un
/// autre engagement du fichier, ni une validation, qui garde la saisie telle qu'elle est, ni une version passee. Un code
/// que l'engagement nommait sans sa ligne (une carte ecrite avant qu'elles s'ecrivent) n'est pas choisi a l'instant : il
/// reste sans ligne et se lit dans la liste (`CodeEmploi::metier_tel_que_choisi`) ; de meme un code que la liste n'a pas,
/// que sa lecture refuse en disant ou le creer. La liste ne se lit que pour un code choisi a l'instant : si elle ne se
/// lit pas, c'est cette carte seule qui ne s'ecrit pas.
fn figer_les_metiers(s: &mut Saisie, avant: &Ecrit, lu: &droit::contexte::LuDeLaCompagnie) -> R<()> {
    let nommees: Vec<&Saisie> = std::iter::once(&avant.saisie)
        .chain([&avant.precedente, &avant.valide].into_iter().flatten().filter_map(|v| v.saisie.as_ref()))
        .collect();
    let mut liste: Option<&[droit::emplois::MetierCree]> = None;
    let mut figes = Vec::new();
    for code in s.codes_crees() {
        if let Some(m) = s.ligne_choisie(&code) {
            figes.push(m.clone());
            continue;
        }
        if let Some(n) = nommees.iter().find(|n| n.codes_crees().contains(&code)) {
            figes.extend(n.ligne_choisie(&code).cloned());
            continue;
        }
        if liste.is_none() {
            liste = Some(lu.metiers_crees()?);
        }
        if let Some(m) = liste.into_iter().flatten().find(|m| m.code == code) {
            figes.push(m.clone());
        }
    }
    s.metiers_crees = figes;
    Ok(())
}

/// UN AVENANT : les termes qui changent a partir du jour `depuis`, et ceux qui se retirent. Ecrit par sa forme
/// (`AvenantEcrit`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "AvenantEcrit", into = "AvenantEcrit")]
pub struct Avenant {
    pub depuis: Jour,
    pub termes: Carte,
    pub retires: Vec<Champ>,
    /// La cle gardee `cadre` (`saisie::Carte.cadre`) retiree ce jour-la : par l'avenant qui change le metier (`dater`), ou
    /// par un avenant ecrit quand elle etait une case, qui se relit tel qu'il est ecrit.
    pub retire_le_cadre: bool,
}

/// LA FORME ECRITE D'UN AVENANT : ses retires, chacun un champ de la carte ou la cle gardee `cadre`, dans l'ordre des
/// champs ou elle etait une case (apres le metier).
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AvenantEcrit {
    depuis: Jour,
    termes: Carte,
    retires: Vec<Retire>,
}

/// Un retire tel qu'ecrit : un champ de la carte, ou la cle gardee `cadre`.
#[derive(Clone, Copy, PartialEq)]
enum Retire {
    Champ(Champ),
    Cadre,
}

/// Le nom ecrit de la cle gardee `cadre`.
const CADRE: &str = "cadre";

impl Serialize for Retire {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Retire::Champ(c) => c.serialize(s),
            Retire::Cadre => s.serialize_str(CADRE),
        }
    }
}

impl<'de> Deserialize<'de> for Retire {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Retire, D::Error> {
        let nom = String::deserialize(d)?;
        if nom == CADRE {
            return Ok(Retire::Cadre);
        }
        Champ::TOUS.iter().copied().find(|c| c.nom() == nom).map(Retire::Champ).ok_or_else(|| serde::de::Error::custom(format!("« {} » n'est pas un champ d'une carte", nom)))
    }
}

impl From<AvenantEcrit> for Avenant {
    fn from(a: AvenantEcrit) -> Avenant {
        let retires = a
            .retires
            .iter()
            .filter_map(|r| match r {
                Retire::Champ(c) => Some(*c),
                Retire::Cadre => None,
            })
            .collect();
        Avenant { depuis: a.depuis, termes: a.termes, retires, retire_le_cadre: a.retires.contains(&Retire::Cadre) }
    }
}

impl From<Avenant> for AvenantEcrit {
    fn from(a: Avenant) -> AvenantEcrit {
        let mut retires: Vec<Retire> = a.retires.iter().copied().map(Retire::Champ).collect();
        if a.retire_le_cadre {
            let ou = match a.retires.iter().position(|c| *c > Champ::Metier) {
                Some(i) => i,
                None => a.retires.len(),
            };
            retires.insert(ou, Retire::Cadre);
        }
        AvenantEcrit { depuis: a.depuis, termes: a.termes, retires }
    }
}

impl Avenant {
    /// Il ne change rien.
    fn vide(&self) -> bool {
        self.retires.is_empty() && !self.retire_le_cadre && self.termes.muette()
    }
}

/// LA VERSION D'UN ENGAGEMENT : la premiere a sa premiere validation, la suivante quand une validation change ce qu'un
/// envoi a emporte (`etats::nouvelle_version`) ou qu'il cesse d'etre actif (`etats::desactiver`). Ecrite et lue comme un
/// nombre (l'engagement, ses paies gardees, le journal des envois) ; elle se compare, se dit (`Display`), et ne s'ouvre
/// pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VersionDeLEngagement(u64);

impl VersionDeLEngagement {
    /// La version de la premiere validation.
    pub fn premiere() -> VersionDeLEngagement {
        VersionDeLEngagement(1)
    }

    /// La version qui la suit.
    pub fn suivante(self) -> VersionDeLEngagement {
        VersionDeLEngagement(self.0 + 1)
    }
}

impl std::fmt::Display for VersionDeLEngagement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// UNE VALIDATION : quand, sa version, la saisie validee (`None` : comptee comme valide par le calcul qui l'ecrit,
/// `etats::calculer_les_rangs`), et le dernier mois qui a son chapitre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Validation {
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub le: Moment,
    pub version: Option<VersionDeLEngagement>,
    pub saisie: Option<Saisie>,
    /// LE DERNIER MOIS QUI A SON CHAPITRE (Leandre, 08/12/2026 : « quand on fabrique un bulletin, on écrit les 12 mois
    /// suivants s'ils ne sont pas écrits ») : douze mois apres le mois valide (`etats::valider`), prolonge a douze mois
    /// apres chaque mois dont les bulletins se fabriquent (`etats::prolonger_les_chapitres`). Au-dela, l'engagement ne
    /// touche aucun mois (`Objet::couvre`). Absent : une validation ecrite avant que ses chapitres aient une limite ; elle
    /// couvrait tous les mois de l'engagement, et se lit ainsi, jusqu'a la validation suivante, qui l'ecrit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapitres_jusqu_a: Option<Mois>,
}

/// UNE VERSION PASSEE : son numero, quand elle avait ete validee et quand elle a ete remplacee, sa saisie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionPassee {
    pub version: VersionDeLEngagement,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub valide_le: Moment,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub remplacee_le: Moment,
    pub saisie: Option<Saisie>,
}

/// UNE VERSION DE L'ENGAGEMENT, telle qu'il l'ecrit : la presente (sa validation, ou celle qu'une modification va
/// remplacer) ou une passee.
#[derive(Debug, Clone, Copy)]
pub enum Version<'a> {
    Presente(&'a Validation),
    Passee(&'a VersionPassee),
}

impl<'a> Version<'a> {
    /// Son numero ; `None` pour une validation qui ne le porte pas (`etats::a_revalider`).
    pub fn numero(&self) -> Option<VersionDeLEngagement> {
        match self {
            Version::Presente(v) => v.version,
            Version::Passee(v) => Some(v.version),
        }
    }

    /// Quand elle a ete validee.
    pub fn valide_le(&self) -> Option<Moment> {
        match self {
            Version::Presente(v) => Some(v.le),
            Version::Passee(v) => Some(v.valide_le),
        }
    }

    /// La saisie qu'elle a validee.
    pub fn saisie(&self) -> Option<&'a Saisie> {
        match self {
            Version::Presente(v) => v.saisie.as_ref(),
            Version::Passee(v) => v.saisie.as_ref(),
        }
    }
}

impl Ecrit {
    /// Toutes ses versions ecrites : la validation, celle qu'une modification va remplacer, puis les passees.
    pub fn toutes_les_versions(&self) -> impl Iterator<Item = Version<'_>> {
        self.valide.iter().chain(self.precedente.iter()).map(Version::Presente).chain(self.versions.iter().map(Version::Passee))
    }

    /// La version `n`, presente ou passee.
    pub fn version(&self, n: VersionDeLEngagement) -> Option<Version<'_>> {
        self.toutes_les_versions().find(|v| v.numero() == Some(n))
    }
}

/// UN ENGAGEMENT QUI N'EST PLUS ACTIF : quand, et sa version (celle qui suit la derniere validee : rien de paye).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonActif {
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub le: Moment,
    pub version: VersionDeLEngagement,
}

// ------------------------------------------------------------------ les fichiers

/// Le fichier des engagements qui commencent en `mois`.
fn chemin(racine: &Path, mois: Mois) -> PathBuf {
    chemin_dans(racine, Dossier::Engagements, mois)
}

/// Le fichier de `mois` dans le dossier `d`.
pub(crate) fn chemin_dans(racine: &Path, d: Dossier, mois: Mois) -> PathBuf {
    racine.join(d.nom()).join(format!("{}.json", mois))
}

/// LES DOSSIERS QUE LE STOCK TIENT, sous la racine, pour qui signe leur etat sur le disque sans les lire
/// (`routes::etat_garde`) : on n'y lit et n'y ecrit que par le stock.
pub fn dossiers_tenus() -> [NomDeFichier; 3] {
    [Dossier::Engagements.nom(), Dossier::Paies.nom(), Dossier::Apports.nom()]
}

/// UN FICHIER DU STOCK TEL QU'IL EST SUR LE DISQUE, pour qui le garde sans le lire (l'archive de l'exercice) : son nom
/// sous la racine, ses octets et ce que le disque en dit.
pub struct TelQuel {
    pub nom: String,
    pub octets: Vec<u8>,
    pub meta: std::fs::Metadata,
}

/// Le fichier des engagements qui commencent en `mois`, tel quel ; `None` s'il n'est pas sur le disque.
pub fn tel_quel(racine: &Path, mois: Mois) -> R<Option<TelQuel>> {
    tel_quel_dans(racine, Dossier::Engagements, mois)
}

/// Le fichier de `mois` dans le dossier `d`, tel quel ; `None` s'il n'est pas sur le disque.
pub(crate) fn tel_quel_dans(racine: &Path, d: Dossier, mois: Mois) -> R<Option<TelQuel>> {
    let p = chemin_dans(racine, d, mois);
    let disque = |e: &std::io::Error| socle::echec::du_disque(&p, e).reclasser(socle::echec::Classe::Disque);
    let octets = match socle::fichiers::octets(&p) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(disque(&e)),
    };
    let meta = std::fs::metadata(&p).map_err(|e| disque(&e))?;
    Ok(Some(TelQuel { nom: format!("{}/{}.json", d.nom(), mois), octets, meta }))
}

/// Les mois qui ont un fichier d'engagements, du plus ancien au plus recent, ceux du brouillon ouvert compris.
pub fn fichiers(racine: &Path) -> R<Vec<Mois>> {
    fichiers_dans(racine, Dossier::Engagements)
}

/// Les mois qui ont un fichier dans le dossier `d`, du plus ancien au plus recent, ceux du brouillon ouvert compris. Un
/// dossier absent n'en a aucun ; un disque qui refuse de le lire se dit (`socle::fichiers::nommes_d_un_mois`). Le dossier
/// se liste une fois par geste (`socle::forme::une_fois_par_geste` : ce que le geste y ecrit ou efface le fait relister).
pub(crate) fn fichiers_dans(racine: &Path, d: Dossier) -> R<Vec<Mois>> {
    let dossier = racine.join(d.nom());
    let listes = socle::forme::une_fois_par_geste(&dossier, || socle::fichiers::nommes_d_un_mois(&dossier, Some("json")))?;
    let mut v: Vec<Mois> = listes.iter().map(|n| n.mois).collect();
    BROUILLON.with(|b| v.extend(b.borrow().iter().filter(|(r, _)| r == racine).flat_map(|(_, f)| f.keys().filter(|(x, _)| *x == d).map(|(_, m)| *m))));
    v.sort();
    v.dedup();
    Ok(v)
}

/// LA SEULE LECTURE D'UN FICHIER D'ENGAGEMENTS, par sa forme ; `None` s'il n'existe pas.
pub fn lire_fichier(racine: &Path, mois: Mois) -> R<Option<FichierDuMois>> {
    Ok(lire_partage(racine, mois)?.map(|f| (*f).clone()))
}

/// UN FICHIER DU STOCK, l'un des deux dossiers qu'il tient (`Dossier`) : sa forme, que le brouillon tient telle quelle
/// (`Tenu`), et la phrase du refus d'un fichier qui ne l'a pas.
pub(crate) trait FichierDuStock: Clone + Serialize + serde::de::DeserializeOwned + Send + Sync + 'static {
    const DOSSIER: Dossier;
    const ILLISIBLE: &'static str;
    fn tenu(f: std::sync::Arc<Self>) -> Tenu;
    fn de(t: &Tenu) -> Option<std::sync::Arc<Self>>;
}

/// Un fichier que le brouillon tient, en sa forme.
#[derive(Clone)]
pub(crate) enum Tenu {
    Engagements(std::sync::Arc<FichierDuMois>),
    Paies(std::sync::Arc<crate::paies::FichierDesPaies>),
    Apports(std::sync::Arc<crate::paies::FichierDesApports>),
}

impl FichierDuStock for FichierDuMois {
    const DOSSIER: Dossier = Dossier::Engagements;
    const ILLISIBLE: &'static str = ABIME;
    fn tenu(f: std::sync::Arc<Self>) -> Tenu {
        Tenu::Engagements(f)
    }
    fn de(t: &Tenu) -> Option<std::sync::Arc<Self>> {
        match t {
            Tenu::Engagements(f) => Some(f.clone()),
            Tenu::Paies(_) | Tenu::Apports(_) => None,
        }
    }
}

thread_local! {
    /// Les fichiers ecrits dans le brouillon ouvert (`Brouillon`), pour sa racine : chacun par son dossier et son mois.
    static BROUILLON: std::cell::RefCell<Option<(PathBuf, BTreeMap<(Dossier, Mois), Tenu>)>> = const { std::cell::RefCell::new(None) };
}

/// UN BROUILLON : tant qu'il est ouvert, ce qui s'ecrit dans les engagements de `racine` et dans leurs paies
/// (`ecrire_a_sa_place`, `paies`) reste en memoire, et toute lecture le voit. `ecrire` le pose sur le disque ; tombe sans, il n'a rien ecrit.
/// Comme une ecriture sur le disque, ce qu'il tient de plus ou de moins defait ce que le geste avait lu de ce fichier
/// (`socle::forme::change_pendant_le_geste`) : une lecture faite avant ne se sert pas apres.
pub struct Brouillon(PathBuf);

/// Le brouillon ouvert devient `neuf` : ce que l'ancien tenait ne se lit plus, et ce que le geste en avait lu se defait.
fn changer_de_brouillon(neuf: Option<(PathBuf, BTreeMap<(Dossier, Mois), Tenu>)>) -> Option<(PathBuf, BTreeMap<(Dossier, Mois), Tenu>)> {
    let ancien = BROUILLON.with(|b| std::mem::replace(&mut *b.borrow_mut(), neuf));
    if let Some((racine, f)) = &ancien {
        for (d, mois) in f.keys() {
            socle::forme::change_pendant_le_geste(&chemin_dans(racine, *d, *mois));
        }
    }
    ancien
}

impl Brouillon {
    pub fn ouvrir(racine: &Path) -> Brouillon {
        changer_de_brouillon(Some((racine.to_path_buf(), BTreeMap::new())));
        Brouillon(racine.to_path_buf())
    }

    /// Un brouillon pour `racine`, s'il n'y en a pas deja un d'ouvert pour elle : `None`, celui qui l'a ouvert l'ecrit ou
    /// le laisse tomber.
    pub fn au_besoin(racine: &Path) -> Option<Brouillon> {
        let ouvert = BROUILLON.with(|b| b.borrow().as_ref().is_some_and(|(r, _)| r == racine));
        (!ouvert).then(|| Brouillon::ouvrir(racine))
    }

    /// Ce que le brouillon tient s'ecrit sur le disque.
    pub fn ecrire(self) -> R<()> {
        // Un brouillon deja ecrit ne tient plus rien.
        let fichiers = changer_de_brouillon(None).into_iter().flat_map(|(_, f)| f);
        for ((_, mois), contenu) in fichiers {
            match contenu {
                Tenu::Engagements(f) => poser_dans(&self.0, mois, &*f)?,
                Tenu::Paies(f) => poser_dans(&self.0, mois, &*f)?,
                Tenu::Apports(f) => poser_dans(&self.0, mois, &*f)?,
            };
        }
        Ok(())
    }

    /// Le fichier de `mois` de la forme `T` tel que le brouillon ouvert pour `racine` le tient.
    fn lu<T: FichierDuStock>(racine: &Path, mois: Mois) -> Option<std::sync::Arc<T>> {
        BROUILLON.with(|b| b.borrow().as_ref().filter(|(r, _)| r == racine).and_then(|(_, f)| f.get(&(T::DOSSIER, mois)).and_then(T::de)))
    }

    /// Ecrit `contenu` comme fichier de `mois` dans le brouillon ouvert pour `racine`, tel que le disque le relirait (ce
    /// que sa forme n'ecrit pas, il ne le tient pas) ; faux : aucun ne l'est.
    fn tient<T: FichierDuStock>(racine: &Path, mois: Mois, contenu: &T) -> R<bool> {
        if !BROUILLON.with(|b| b.borrow().as_ref().is_some_and(|(r, _)| r == racine)) {
            return Ok(false);
        }
        let relu: T = socle::forme::lire_texte(&socle::ecriture::json_en_ligne(contenu), T::ILLISIBLE)?;
        BROUILLON.with(|b| {
            if let Some((_, f)) = b.borrow_mut().as_mut() {
                f.insert((T::DOSSIER, mois), T::tenu(std::sync::Arc::new(relu)));
            }
        });
        socle::forme::change_pendant_le_geste(&chemin_dans(racine, T::DOSSIER, mois));
        Ok(true)
    }
}

impl Drop for Brouillon {
    fn drop(&mut self) {
        changer_de_brouillon(None);
    }
}

/// LA SEULE ECRITURE D'UN FICHIER D'ENGAGEMENTS : `contenu` devient le fichier de son mois (`poser_dans`), tel qu'il
/// est.
pub(crate) fn poser(racine: &Path, contenu: &FichierDuMois) -> R<PathBuf> {
    poser_dans(racine, contenu.mois, contenu)
}

/// LE SEUL ENDROIT QUI ECRIT UN FICHIER D'ENGAGEMENTS OU DE PAIES : `contenu` devient le fichier de `mois` de son dossier,
/// dans le brouillon ouvert pour `racine` s'il y en a un (`Brouillon`), sinon sur le disque. Rend son chemin.
pub(crate) fn poser_dans<T: FichierDuStock>(racine: &Path, mois: Mois, contenu: &T) -> R<PathBuf> {
    let p = chemin_dans(racine, T::DOSSIER, mois);
    if Brouillon::tient(racine, mois, contenu)? {
        return Ok(p);
    }
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| socle::fichiers::panne(&e, dir))?;
    }
    socle::ecriture::ecrire_forme(&p, std::sync::Arc::new(contenu.clone()), 2)?;
    Ok(p)
}

/// LE FICHIER D'ENGAGEMENTS DE `mois` QUI N'A PLUS RIEN (un fichier que l'import avait pose) s'en va : un mois sans
/// fichier ni engagement n'a pas de saisie. Dans un brouillon, il s'ecrit vide.
pub(crate) fn retirer(racine: &Path, mois: Mois) -> R<PathBuf> {
    let vide = FichierDuMois { mois, taux_cachet: None, engagements: Vec::new() };
    if Brouillon::tient(racine, mois, &vide)? {
        return Ok(chemin(racine, mois));
    }
    let p = chemin(racine, mois);
    socle::ecriture::effacer(&p)?;
    Ok(p)
}

/// Le fichier d'engagements d'un mois (`lire_dans`) ; un refus dit son chemin.
fn lire_partage(racine: &Path, mois: Mois) -> R<Option<std::sync::Arc<FichierDuMois>>> {
    lire_dans(racine, mois).map_err(|m| m.au_fichier(Path::new(&format!("{}/{}.json", DOSSIER, mois))))
}

/// Le fichier de `mois` de la forme `T` tel que le geste l'a lu ou ecrit (`socle::forme::partagee`), ou tel que le
/// brouillon ouvert le tient : chaque lecture des engagements et des paies passe par lui. `None` s'il n'existe pas.
pub(crate) fn lire_dans<T: FichierDuStock>(racine: &Path, mois: Mois) -> R<Option<std::sync::Arc<T>>> {
    if let Some(f) = Brouillon::lu::<T>(racine, mois) {
        return Ok(Some(f));
    }
    socle::forme::partagee(&chemin_dans(racine, T::DOSSIER, mois), T::ILLISIBLE)
}

// ------------------------------------------------------------------ l'objet

/// LA PLACE OU UN ENGAGEMENT EST ECRIT : le mois du fichier qui le porte, et son rang dans ce fichier. Elle le designe le
/// temps d'un geste. C'est le fichier de son premier mois (`Objet::fichier`), sauf pour l'engagement qu'un moteur d'avant
/// laissait dans le fichier de son ancien mois quand ses dates le faisaient commencer plus tard : il se lit au mois de
/// ses dates (`tous`), et y passe a sa premiere ecriture (`ecrire_a_sa_place`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceEcrite {
    pub fichier: Mois,
    pub rang: usize,
}

/// Un engagement tel qu'il est ecrit : son premier mois, la place ou il est ecrit, et l'engagement lui-meme, partage :
/// le copier ne recopie pas ce qu'il porte (ses versions) ; on ne recopie que ce qu'on change (`brut_mut`).
#[derive(Debug, Clone)]
pub struct Objet {
    /// Son premier mois, celui de ses dates : le mois du fichier qui le porte (`place`), ou celui ou il se lit
    /// (`PlaceEcrite`).
    pub fichier: Mois,
    pub place: PlaceEcrite,
    /// L'engagement ecrit. TRAVAIL A FAIRE (chaine A) : il se nomme `ecrit` quand `conges.rs` (l. 468-469) ne le lit
    /// plus sous ce nom.
    pub brut: std::sync::Arc<Ecrit>,
    /// L'engagement tel que sa place le porte, lu : ce qu'un retrait de cette place verifie (`effacer`,
    /// `ecrire_a_sa_place`).
    lu: std::sync::Arc<Ecrit>,
    /// La compagnie qui l'ecrit : sa carte validee ecrite avant que son emploi s'ecrive le lit a sa paie ecrite
    /// (`emploi_de_sa_paie`).
    racine: std::sync::Arc<Path>,
}

impl Objet {
    /// La carte de son premier mois.
    pub fn carte(&self) -> &Carte {
        &self.brut.saisie.carte
    }

    /// L'engagement a changer : recopie s'il est partage.
    pub fn brut_mut(&mut self) -> &mut Ecrit {
        std::sync::Arc::make_mut(&mut self.brut)
    }

    /// LE METIER `code` QUE CET ENGAGEMENT CHOISIT, lu tel qu'il l'a choisi (`CodeEmploi::metier_tel_que_choisi`,
    /// `Saisie::metiers_crees`).
    pub fn metier_choisi(&self, code: &droit::emplois::CodeEmploi, lu: &droit::contexte::LuDeLaCompagnie) -> R<droit::emplois::Metier> {
        code.metier_tel_que_choisi(self.brut.saisie.ligne_choisie(code), lu)
    }

    /// Ce que l'import a lu de lui, s'il est importe.
    pub fn pieces(&self) -> Option<&crate::importe::Pieces> {
        self.brut.importe.as_ref()
    }

    /// Le premier mois de l'engagement : celui de son fichier.
    pub fn premier_mois(&self) -> Mois {
        self.fichier
    }

    /// Le dernier mois d'un engagement borne (celui de sa fin) ; `None` pour un contrat sans terme.
    pub fn dernier_mois(&self) -> R<Option<Mois>> {
        let mensuel = self.mensuel()?;
        // La fin de son contrat (`Carte::fin_lue` : un contrat d'usage sans fin dite finit a son dernier jour joue ou
        // planifie) ; sans jour encore, son premier mois : seul un contrat paye au mois court sans terme.
        match self.carte().fin_lue() {
            Some(f) => Ok(Some(f.mois_civil().max(self.fichier))),
            None if !mensuel => Ok(Some(self.fichier)),
            None => Ok(None),
        }
    }

    /// Un contrat paye au mois ?
    pub fn mensuel(&self) -> R<bool> {
        Ok(self.carte().mensuelle()?)
    }

    /// Les mois que la saisie a touches : le premier, ceux qui ont des faits, et ceux ou un terme change.
    pub fn mois_saisis(&self) -> Vec<Mois> {
        let premier = self.fichier;
        let mut v = vec![premier];
        v.extend(self.brut.saisie.faits.keys().copied().filter(|m| *m > premier));
        v.extend(self.avenants().iter().map(|a| Mois::du_jour(&a.depuis)).filter(|m| *m > premier));
        v.sort();
        v.dedup();
        v
    }

    /// L'engagement touche-t-il `mois` ? Du premier mois a celui de sa fin ; sans terme, de son premier mois a toujours.
    /// Valide, il ne touche que ses chapitres (`a_son_chapitre`). Un engagement non actif ne touche plus aucun mois ; un
    /// engagement importe seul (`importe_seul`) n'en touche aucun de la saisie : il se lit (`importe`), rien ne le calcule.
    pub fn couvre(&self, mois: Mois) -> R<bool> {
        Ok(!self.est_non_actif() && !self.importe_seul() && self.a_son_chapitre(mois) && self.dans_ses_bornes(mois)?)
    }

    /// `mois` est-il avant la fin de ses chapitres (`Validation::chapitres_jusqu_a`) ? Vrai pour un engagement qui n'est
    /// pas valide, et pour une validation ecrite sans cette limite.
    pub(crate) fn a_son_chapitre(&self, mois: Mois) -> bool {
        match self.brut.valide.as_ref().and_then(|v| v.chapitres_jusqu_a) {
            Some(dernier) => mois <= dernier,
            None => true,
        }
    }

    /// SA VALIDATION EST-ELLE DE LA FORME NEUVE, celle qui ecrit la page de chacun de ses chapitres : elle porte la fin de
    /// ses chapitres (`Validation::chapitres_jusqu_a`) ; une validation ecrite sans elle est de l'ancienne forme, qui
    /// n'ecrivait ses pages que jusqu'au present. Faux en saisie.
    pub(crate) fn valide_par_chapitres(&self) -> bool {
        self.brut.valide.as_ref().is_some_and(|v| v.chapitres_jusqu_a.is_some())
    }

    /// Est-il importe ? Ses mois repris le sont ; il peut continuer ici (`importe_seul`).
    pub fn est_importe(&self) -> bool {
        self.brut.importe.is_some()
    }

    /// N'est-il qu'importe : tous ses mois sont repris d'un ancien logiciel, et il ne touche aucun mois d'ici. Un contrat
    /// de permanent qui continue ici vit dans le fichier de son premier mois neuf, apres tous ses mois verses
    /// (`importe::ecrire_tous`) : ce mois et les suivants sont de la saisie.
    pub fn importe_seul(&self) -> bool {
        self.pieces().is_some_and(|p| p.paies.keys().max().is_none_or(|m| *m >= self.fichier))
    }

    /// N'est-il plus actif ?
    pub fn est_non_actif(&self) -> bool {
        self.brut.non_actif.is_some()
    }

    /// `mois` est-il entre son premier mois et celui de sa fin, qu'il soit actif ou non ?
    pub(crate) fn dans_ses_bornes(&self, mois: Mois) -> R<bool> {
        if mois < self.fichier {
            return Ok(false);
        }
        Ok(self.dernier_mois()?.is_none_or(|d| mois <= d))
    }

    /// Les mois de l'engagement jusqu'a `jusqu_a` : un engagement borne les a tous ; un contrat sans terme, ceux que la
    /// saisie a touches et ceux qui vont jusqu'a `jusqu_a`.
    pub fn mois_couverts(&self, jusqu_a: Mois) -> R<Vec<Mois>> {
        let fin = match self.dernier_mois()? {
            Some(d) => d,
            None => self.mois_saisis().last().copied().into_iter().fold(jusqu_a.max(self.fichier), Mois::max),
        };
        Ok(self.fichier.jusqu_a(fin))
    }

    /// Valide ?
    pub fn est_valide(&self) -> bool {
        self.brut.valide.is_some()
    }

    /// LA CARTE DE SA DERNIERE VALIDATION : la sienne s'il est valide ; celle que sa modification va remplacer s'il est
    /// rouvert (`etats::modifier`) ; `None` s'il n'a jamais ete valide. Ce qui n'est pas valide n'existe pas : c'est ce
    /// que les autres engagements lisent de lui. Une validation qui ne garde pas sa saisie (`Validation::saisie`) est
    /// comptee comme valide telle que l'engagement est ecrit.
    pub(crate) fn carte_validee(&self) -> Option<&Carte> {
        let v = self.brut.valide.as_ref().or(self.brut.precedente.as_ref())?;
        Some(match &v.saisie {
            Some(s) => &s.carte,
            None => &self.brut.saisie.carte,
        })
    }

    /// Ce que l'engagement dit de `mois` : la saisie de ce mois-la, telle que l'ecran la montre et que le calcul la lit
    /// (`None` s'il ne le touche pas). Un engagement non actif dit encore ce qu'il etait, pour qu'il se lise. Elle se lit a
    /// la date, sans relire les mois d'entre-deux : la carte du premier mois, ou, apres lui, ses termes et les faits du
    /// mois ; chaque terme y prend sa valeur au dernier jour du mois (`termes_au`).
    ///
    /// Un contrat paye au mois dont un terme change dans `mois` y porte la date de l'avenant (`date_modification`) : le
    /// document qui dit la modification la date de sa prise d'effet (code du travail R1221-40,
    /// `atelier/reference/sources/code-du-travail/articles-20261029.md`, l. 856), et la DSN date de meme le bloc
    /// S21.G00.41 (41.001). Un changement en cours de mois y porte aussi les termes de la veille (`avant` : le salaire et
    /// la duree du travail, `saisie::Avant`), qui paient ses jours d'avant (`periodes::bornes`, chaque part par
    /// `droit::periodes::part_du_mois`).
    ///
    /// `catalogues` : le catalogue des rubriques de la compagnie, tel que le mur l'a lu (`LuDeLaCompagnie::catalogues`) ;
    /// seule une ligne qui a besoin de sa rubrique le lit, et son refus ne ferme qu'elle.
    ///
    /// C'est la porte de la carte d'un engagement : une carte validee ecrite avant que son emploi s'ecrive y lit celui de
    /// sa paie ecrite (`emploi_de_sa_paie`), et tout ce qui lit la carte (l'ecran, « Modifier l'engagement », la
    /// revalidation, le solde, la prime, le preavis, la regularisation, la version gardee qu'un avenant compare) voit le
    /// meme emploi.
    pub fn vue(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Option<Carte>> {
        let Some(mut v) = self.vue_ecrite(mois, catalogues)? else { return Ok(None) };
        self.emploi_de_sa_paie(&mut v, mois)?;
        Ok(Some(v))
    }

    /// L'EMPLOI D'UNE CARTE VALIDEE ECRITE AVANT QU'« Enregistrer » ECRIVE CE QUE SA CASE « Métier » MONTRE (Leandre,
    /// 16/12/2026 : « ce qu'on voit dans la case est ce qui est enregistré » ; `engagement::emploi_montre`) : une carte
    /// sans metier choisi ni emploi ecrit, d'un engagement valide ou rouvert (`lu`, tel que sa place le porte), lit
    /// l'emploi que sa paie ecrite a declare (`relire::FichesDuCalcul::paie`, la fiche de la paie sous l'emploi de
    /// l'engagement) : celle du mois `mois`, sinon la derniere d'avant lui ; jamais la fiche du jour. Le premier
    /// enregistrement de la carte l'ecrit dans sa forme neuve (`Carte::emploi`, `Carte::emploi_affichage`) ; une version
    /// gardee se lit de meme et ne se reecrit jamais. Sans paie ecrite (elle se calcule encore), la carte reste telle
    /// qu'elle est ecrite, et sa paie lit la fiche, comme elle l'a toujours fait. Une paie ecrite qui ne se relit pas, ou
    /// qui ne dit pas de code emploi : le metier de cet engagement ne se lit nulle part, et le calcul qui en a besoin
    /// refuse en le nommant (`Carte::metier_a_dire`, `engagement::emploi_de_la_carte`). Le disque qui refuse remonte.
    fn emploi_de_sa_paie(&self, v: &mut Carte, mois: Mois) -> R<()> {
        let validee = self.lu.valide.is_some() || self.lu.precedente.is_some();
        if !validee || self.est_importe() || v.importe == Some(true) || v.salarie.is_none() || v.metier.is_some() || v.emploi_affichage.is_some() {
            return Ok(());
        }
        const ILLISIBLE: &str = "le métier de cet engagement ne se lit pas dans sa paie validée ; le choisir sur la carte, puis « Modifier l'engagement ».";
        let page = match socle::echec::ou_son_refus(crate::paies::presente(&self.racine, self, mois))? {
            Ok(Some(p)) => Ok(p),
            Ok(None) => match crate::paies::presentes(&self.racine, self)?.range(..mois).next_back() {
                Some((_, c)) => c.page().map(|p| std::sync::Arc::new(p.clone())),
                None => return Ok(()),
            },
            Err(e) => Err(e),
        };
        let Ok(page) = page else {
            v.metier_a_dire = Some(ILLISIBLE.to_string());
            return Ok(());
        };
        let s = &page.fiches.paie;
        let dit = |t: &Option<String>| t.as_ref().filter(|x| !x.trim().is_empty()).cloned();
        let du_metier = match socle::echec::de_cote(s.metier_de_la_paie())? {
            Some(Some(m)) => Some(m.libelle()),
            _ => None,
        };
        let libelle = dit(&s.fiche.emploi_affichage).or(du_metier).or_else(|| dit(&s.fiche.emploi));
        match (s.fiche.code_emploi_ft.clone(), libelle) {
            (Some(code), Some(libelle)) => {
                v.emploi = Some(droit::emplois::EmploiEcrit {
                    emploi: s.fiche.emploi.clone(),
                    pcs_ese: s.fiche.pcs_ese.clone(),
                    code_emploi_ft: Some(code),
                    statut: s.fiche.statut,
                    statut_conventionnel: s.fiche.statut_conventionnel,
                    statut_categoriel_rc: s.fiche.statut_categoriel_rc,
                });
                v.emploi_affichage = Some(libelle);
            }
            _ => v.metier_a_dire = Some(ILLISIBLE.to_string()),
        }
        Ok(())
    }

    /// LA SAISIE GARDEE `s` DE CET ENGAGEMENT (sa validation, la version qu'un papier a emportee), LUE COMME SA CARTE SE
    /// LIT A LA PORTE (`vue`) : sa carte ecrite avant que son emploi s'ecrive lit celui de la paie ecrite de son premier
    /// mois (`emploi_de_sa_paie`). Elle ne se reecrit pas : ce qui compare deux versions (les clauses d'un avenant, ses
    /// termes changes) voit le meme emploi des deux cotes.
    pub fn saisie_lue(&self, s: &Saisie) -> R<Saisie> {
        let elle = self.d_apres_la_saisie(s);
        let mut out = s.clone();
        elle.emploi_de_sa_paie(&mut out.carte, elle.fichier)?;
        Ok(out)
    }

    /// Ce que l'engagement ecrit dit de `mois`, sans rien lire d'autre que lui (`vue`) : ce qu'un demenagement prend pour
    /// sa carte (`demenager`), qui ne recopie rien d'une paie.
    fn vue_ecrite(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Option<Carte>> {
        if !self.dans_ses_bornes(mois)? {
            return Ok(None);
        }
        let premiere = self.carte();
        let mensuel = self.mensuel()?;
        let mut v = if mois == self.fichier {
            premiere.clone()
        } else {
            let mut v = premiere.du_groupe(&[Groupe::Terme, Groupe::Partage]);
            if mensuel {
                v.recouvrir(&self.lignes_qui_reviennent(mois, catalogues)?);
            }
            match self.faits_de(mois) {
                Some(f) => v.recouvrir(f),
                None if !mensuel => v.lignes = Some(self.lignes_du_planning(mois, catalogues)?),
                None => {}
            }
            v
        };
        self.termes_au(&mut v, &mois.dernier_jour());
        v.cadre = self.cadre_garde(&mois.dernier_jour());
        v.metier_cree = v.metier.as_ref().and_then(|c| self.brut.saisie.ligne_choisie(c)).cloned();
        v.place = Some(self.place);
        if mois > self.fichier && mensuel {
            self.avenant_du_mois(&mut v, mois)?;
        }
        for k in Champ::des(&[Groupe::Partage]) {
            v.prendre(premiere, k);
        }
        if mois > self.fichier && !mensuel {
            // Un contrat d'usage qui ne dit pas son debut commence a son premier jour joue, celui de son premier mois :
            // les mois suivants le declarent (S21.G00.40.001) et ne le prennent pas pour une embauche.
            if v.debut.is_none() {
                v.debut = crate::debut_brut(&self.brut);
            }
            v.jours_contrat = Some(Jours::de_dates(premiere.jours_du_contrat()));
        }
        if let Some(lignes) = v.lignes.take() {
            // Seule une ligne d'unites et d'heures lit sa rubrique.
            v.lignes = Some(lignes.into_iter().map(|l| Self::heures_lues(catalogues, l, mois)).collect::<R<Vec<_>>>()?);
        }
        Ok(Some(v))
    }

    /// LES RAPPELS DE SALAIRE QUI CORRIGENT `mois` ET SONT VERSES AVANT `verse` (`ligne::RappelDeSalaire`) : les lignes de
    /// rappel que les cartes des mois d'entre les deux disent pour lui, dans l'ordre de ces mois et de leurs lignes. Le
    /// rappel verse en `verse` se cotise sur la paie de `mois` qui les compte deja (`etats::rappels_verses`). Seules
    /// comptent les cartes d'un mois que l'engagement touche (`dans_ses_bornes`) : un contrat raccourci apres la saisie
    /// garde dans son fichier les faits des mois qu'il a quittes, qu'aucune carte ne montre plus, et ce qui n'est sur
    /// aucune carte ne s'est pas verse.
    pub fn rappels_verses_avant(&self, mois: Mois, verse: Mois) -> R<Vec<crate::LignePaie>> {
        let s = &self.brut.saisie;
        let mut out = Vec::new();
        for (v, carte) in std::iter::once((self.fichier, &s.carte)).chain(s.faits.iter().map(|(m, f)| (*m, f))) {
            if v <= mois || v >= verse || !self.dans_ses_bornes(v)? {
                continue;
            }
            out.extend(carte.lignes().iter().filter(|l| self.rappelle(l, mois)).cloned());
        }
        Ok(out)
    }

    /// LA LIGNE `l` EST-ELLE UN RAPPEL DE SALAIRE DE `mois` DE CE CONTRAT : son mois rappele est `mois`, et son contrat est
    /// le sien, qu'elle le nomme ou non (`ligne::MoisRappele::contrat_vise`, sur une carte de ce contrat).
    pub fn rappelle(&self, l: &crate::LignePaie, mois: Mois) -> bool {
        let numero = self.carte().numero.as_ref();
        l.rappel().and_then(|r| r.mois_rappele.as_ref()).is_some_and(|m| m.mois == mois && m.contrat_vise(numero) == numero)
    }

    /// LA LIGNE `l` DE `mois`, SES HEURES LUES A LEUR PLACE (`LignePaie::heures_tenues`, dans l'unite de sa rubrique) : une
    /// ligne ecrite avant que ses jours disent leurs heures les porte sur ses jours du mois, la ou la route les montre et
    /// ou la page les renvoie, et le calcul les lit de meme. Seule sa rubrique dit ou elles vont : une ligne dont la
    /// rubrique ne se lit pas (absente du catalogue, ou un catalogue de la compagnie mal decrit) reste telle qu'elle est
    /// ecrite, et la carte qui en a besoin dit pourquoi, elle seule : son calcul et le Detail de la route du mois lisent
    /// la meme rubrique (`Catalogues::rubrique`) et refusent avec sa phrase. La vue du mois ne ferme rien
    /// pour elle (« Le logiciel est doux ») ; seul le disque qui refuse remonte (`socle::echec::de_cote`). `catalogues` :
    /// celui de la compagnie, que seule une ligne d'unites et d'heures lit.
    pub(crate) fn heures_lues(catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>, l: crate::LignePaie, mois: Mois) -> R<crate::LignePaie> {
        let crate::LignePaie::UnitesEtHeures(_) = &l else {
            return Ok(l);
        };
        let lue = socle::echec::de_cote(catalogues.clone().and_then(|c| c.rubrique_du_code(l.rubrique(), &l.jour_de_sa_rubrique(mois))))?;
        Ok(match lue.flatten() {
            Some(r) => l.heures_tenues(&r),
            None => l,
        })
    }

    /// LES JOURS JOUES QU'IL ECRIT APRES `mois` : ceux du premier mois d'apres dont les faits ont des lignes qui en ont
    /// (des jours payes ce mois-la, que `garder_les_bornes` garde), et ce mois ; `None` : apres `mois`, il n'a que son
    /// planning.
    pub fn joue_apres(&self, mois: Mois) -> Option<(Mois, Vec<Jour>)> {
        self.brut.saisie.faits.range(mois.suivant()..).find_map(|(m, f)| {
            let jours: Vec<Jour> = f.dates().iter().map(crate::DateDeLigne::jour).collect();
            (!jours.is_empty()).then_some((*m, jours))
        })
    }

    /// SON DERNIER JOUR JOUE, tous mois compris (sa premiere carte et les faits de chaque mois d'apres) ; `None` : aucun.
    pub fn dernier_jour_joue(&self) -> Option<Jour> {
        std::iter::once(self.carte()).chain(self.brut.saisie.faits.values()).flat_map(|c| c.dates()).map(|d| d.jour()).max()
    }

    /// Les faits que `mois` (apres le premier) dit de lui seul, s'il en dit.
    fn faits_de(&self, mois: Mois) -> Option<&Carte> {
        self.brut.saisie.faits.get(&mois)
    }

    /// Ses avenants, du plus ancien au plus recent.
    pub fn avenants(&self) -> &[Avenant] {
        &self.brut.saisie.avenants
    }

    /// Pose dans `v` chaque avenant venu au plus tard le `jour`.
    fn termes_au(&self, v: &mut Carte, jour: &Jour) {
        for a in self.avenants().iter().filter(|a| a.depuis <= *jour) {
            v.recouvrir(&a.termes);
            for c in &a.retires {
                v.ote(*c);
            }
        }
    }

    /// LA CLE GARDEE `cadre` AU `jour` (`saisie::Carte.cadre`) : celle du premier mois, puis chaque avenant venu qui la
    /// redit ou la retire, comme un terme (`termes_au`), quel que soit le metier : une carte ecrite quand elle etait une
    /// case se calcule comme alors. Un avenant neuf qui change le metier la retire (`dater`).
    fn cadre_garde(&self, jour: &Jour) -> Option<bool> {
        let mut cadre = self.carte().cadre;
        for a in self.avenants().iter().filter(|a| a.depuis <= *jour) {
            if a.retire_le_cadre {
                cadre = None;
            } else if a.termes.cadre.is_some() {
                cadre = a.termes.cadre;
            }
        }
        cadre
    }

    /// LES TERMES DU CONTRAT A SON DERNIER AVENANT : ceux du premier mois, et chacun de ses avenants, du plus ancien au plus
    /// recent. Un contrat sans avenant a les termes de son premier mois.
    pub fn derniers_termes(&self) -> Carte {
        let mut v = self.carte().du_groupe(&[Groupe::Terme]);
        for a in self.avenants() {
            v.recouvrir(&a.termes);
            for c in &a.retires {
                v.ote(*c);
            }
        }
        v
    }

    /// Les termes du contrat au `jour` : ceux du premier mois, et chaque avenant venu jusqu'a lui.
    fn termes_a(&self, jour: &Jour) -> Carte {
        let mut v = self.carte().du_groupe(&[Groupe::Terme]);
        self.termes_au(&mut v, jour);
        v
    }

    /// L'avenant de `mois` dans sa vue `v` (voir `vue`) : le dernier jour du mois ou un terme change, et, s'il n'est pas
    /// le 1er, les termes de la veille quand le salaire ou la duree du travail changent (l'avenant change autre chose :
    /// il se date, rien ne se coupe).
    fn avenant_du_mois(&self, v: &mut Carte, mois: Mois) -> R<()> {
        let Some(j) = self.avenants().iter().map(|a| a.depuis).filter(|j| mois.contient(j)).max() else { return Ok(()) };
        v.date_modification = Some(j);
        if j.premier_du_mois() {
            return Ok(());
        }
        let a = self.termes_a(&j.avant(socle::date::Duree::jours(1))?);
        let quotite = |x: &Carte| -> R<Option<socle::grandeurs::Heures>> {
            Ok(match x.quotite_contrat {
                Some(q) => Some(q),
                None => x.nature_lue()?.quotite_reference_defaut().map(socle::grandeurs::courte),
            })
        };
        let avant = Avant { salaire_mensuel: a.salaire_mensuel.clone(), quotite_contrat: quotite(&a)? };
        let apres = Avant { salaire_mensuel: v.salaire_mensuel.clone(), quotite_contrat: quotite(v)? };
        if socle::ecriture::canonique(&avant) != socle::ecriture::canonique(&apres) {
            v.avant = Some(avant);
        }
        Ok(())
    }

    /// LES LIGNES D'UN MOIS SANS FAITS d'un contrat d'usage : les jours que les lignes du dernier mois qui en dit (le
    /// premier, ou un mois qui a ses faits) ont mis au planning de `mois` ; une ligne par ligne qui en a, a la meme
    /// rubrique, au meme taux et au meme lieu, ses jours de `mois` en dates et ceux d'apres au planning ; une par date
    /// quand l'unite se compte ainsi (`QuantiteDeLigne::par_dates` : un cachet, une journee, un service, une nuitee...) ;
    /// une autre (des heures, des repas) ne se deduit pas d'un nombre de jours : quantite 0, a completer. Sans planning, aucune ligne.
    fn lignes_du_planning(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Vec<crate::LignePaie>> {
        let faits = &self.brut.saisie.faits;
        let dit = faits.keys().filter(|m| **m < mois && **m > self.fichier).max();
        let source = match dit {
            Some(m) => faits[m].lignes(),
            None => self.carte().lignes(),
        };
        crate::lignes_du_planning(catalogues, source, mois)
    }

    /// LES LIGNES QUI REVIENNENT CHAQUE MOIS D'UN CONTRAT PAYE AU MOIS, telles que `mois` les tient sans rien dire (Leandre,
    /// 02/12/2026 : « ça se reproduit tous les mois, c'est toujours le même remboursement, à moins qu'on change le
    /// truc ») : celles de l'abonnement de transport (`crate::ABONNEMENT_TRANSPORT`, une ligne pour le mois, sans jour :
    /// `ligne::FormeSaisie::Abonnement`) et celles d'un avantage en nature qui vaut pour le mois (un logement, un vehicule :
    /// `crate::avantage_du_mois`) du dernier mois avant lui qui dit ses lignes (un mois qui a ses faits, ou le premier),
    /// telles qu'il les dit. Un mois qui dit ses lignes sans elles les arrete, un mois qui les change les change pour la
    /// suite. Les autres lignes d'un mois (un repas, fourni ou de frais, une nuitee) sont ses faits : elles ne reviennent
    /// pas. Rendues en carte (`Carte::default()` quand aucune ne revient), ce que le mois tient seul (`vue`,
    /// `poser_le_mois`). Seul un mois qui a des lignes lit le catalogue.
    fn lignes_qui_reviennent(&self, mois: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<Carte> {
        let dites = self.brut.saisie.faits.range(..mois).rev().find_map(|(_, f)| f.lignes.as_deref());
        let source = match dites {
            Some(l) => l,
            None => self.carte().lignes(),
        };
        if source.is_empty() {
            return Ok(Carte::default());
        }
        let catalogues = catalogues.as_deref().map_err(Clone::clone)?;
        let regles = catalogues.regles();
        let mut reviennent: Vec<crate::LignePaie> = Vec::new();
        for l in source {
            let revient = regles.de(l.rubrique()) == crate::ABONNEMENT_TRANSPORT
                || crate::avantage_du_mois(&catalogues.rubrique(l.rubrique(), &mois.dernier_jour())?, l);
            if revient {
                reviennent.push(l.clone());
            }
        }
        if reviennent.is_empty() {
            return Ok(Carte::default());
        }
        Ok(Carte { lignes: Some(reviennent), ..Carte::default() })
    }
}

/// LE DERNIER JOUR OU UN SPECTACLE EST ENGAGE : la fin la plus tardive de ses engagements (`Le`), ou un engagement
/// paye au mois qui n'a pas encore de fin et le tient en cours (`SansFin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DernierJourEngage {
    Le(Jour),
    SansFin,
}

/// Les fichiers des engagements d'une compagnie tels qu'ils viennent d'etre lus : chaque mois, et ce que son fichier
/// contient (`socle::forme::partagee` : la meme forme tant que les octets sont les memes).
type Lus = Vec<(Mois, std::sync::Arc<FichierDuMois>)>;

/// Le stock qu'un geste a deja tire (`Stock::du_dossier`) : un geste demande le stock des milliers de fois, et ne
/// relit ses fichiers qu'apres y avoir ecrit.
#[derive(Default)]
struct StockDuGeste(std::sync::Mutex<Option<std::sync::Arc<Stock>>>);

/// Deux lectures ont-elles trouve exactement les memes fichiers, aux memes octets ?
fn memes(a: &Lus, b: &Lus) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((m, x), (n, y))| m == n && std::sync::Arc::ptr_eq(x, y))
}

fn lus(racine: &Path) -> R<Lus> {
    let mut out = Vec::new();
    for f in fichiers(racine)? {
        if let Some(v) = lire_partage(racine, f)? {
            out.push((f, v));
        }
    }
    Ok(out)
}

/// LE STOCK DES ENGAGEMENTS D'UNE COMPAGNIE : ses fichiers d'engagements tels qu'ils sont lus, les engagements qu'on en
/// tire (chacun au mois de ses dates, `au_mois_de_ses_dates`) et les bornes de chacun (son dernier mois), tirees avec
/// lui, et le catalogue des rubriques avec lequel ils se lisent (`Objet::vue`). Une valeur, tiree purement de ses
/// fichiers et du catalogue (`Stock::tirer`) ; tout ce qu'on lit des engagements se lit sur elle. Ce qu'on en a deja vu
/// (la saisie d'un mois, l'historique d'un salarie) se garde avec elle : un autre stock, d'autres fichiers ou un autre
/// catalogue, le refait.
pub struct Stock {
    fichiers: Lus,
    objets: Vec<Objet>,
    derniers: Vec<R<Option<Mois>>>,
    catalogues: R<std::sync::Arc<droit::catalogue::Catalogues>>,
    /// La saisie de chaque mois deja vu (`vue_lue`).
    vues: std::sync::Mutex<BTreeMap<Mois, Option<std::sync::Arc<VueDuMois>>>>,
    /// L'historique des engagements valides d'un salarie jusqu'a un mois, deja tire (`mois_valides`).
    historiques: std::sync::Mutex<BTreeMap<(IdSalarie, Mois), std::sync::Arc<Vec<MoisValide>>>>,
}

impl Stock {
    /// LE STOCK TIRE DES FICHIERS `fichiers` ET DU CATALOGUE `catalogues` : chaque engagement de chaque fichier, au mois
    /// de ses dates. Les engagements d'un fichier que le stock `avant` a tires des memes octets (`Arc::ptr_eq`) avec le
    /// meme catalogue sont ceux qu'il a tires. Il ne lit rien.
    fn tirer(racine: &Path, fichiers: Lus, catalogues: R<std::sync::Arc<droit::catalogue::Catalogues>>, avant: Option<&Stock>) -> Stock {
        let racine: std::sync::Arc<Path> = std::sync::Arc::from(racine);
        let mut tires: Vec<(Objet, R<Option<Mois>>)> = Vec::new();
        for (f, m) in &fichiers {
            let inchange = avant.filter(|v| v.fichiers.iter().any(|(n, y)| n == f && std::sync::Arc::ptr_eq(m, y)));
            if let Some(v) = inchange {
                tires.extend(v.objets.iter().zip(&v.derniers).filter(|(o, _)| o.place.fichier == *f).map(|(o, d)| (o.clone(), d.clone())));
                continue;
            }
            for (rang, e) in m.engagements.iter().enumerate() {
                let e = std::sync::Arc::new(e.clone());
                let mut o = Objet { fichier: *f, place: PlaceEcrite { fichier: *f, rang }, brut: e.clone(), lu: e, racine: racine.clone() };
                au_mois_de_ses_dates(&mut o, &catalogues);
                let dernier = o.dernier_mois();
                tires.push((o, dernier));
            }
        }
        tires.sort_by_key(|(o, _)| (o.fichier, o.place));
        let (objets, derniers) = tires.into_iter().unzip();
        Stock { fichiers, objets, derniers, catalogues, vues: Default::default(), historiques: Default::default() }
    }

    /// LE STOCK DE LA COMPAGNIE `racine`, tire de ses fichiers d'engagements tels que le geste les lit (`lus`), ceux du
    /// brouillon ouvert compris, et du catalogue des rubriques `catalogues` tel que le mur l'a lu (`mur::catalogues`) ;
    /// un catalogue illisible ne refuse que ce qui lit une ligne par lui (`Objet::vue`). Il ne se retire que si ses
    /// fichiers ont change depuis le dernier tire (`memes`), ou si `catalogues` ne dit pas les memes rubriques que celui
    /// du dernier tire (`Catalogues::dit_les_memes`) ; sinon c'est le meme. Partage : on n'y touche pas.
    pub fn du_dossier(racine: &Path, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<std::sync::Arc<Stock>> {
        type Gardes = std::sync::Mutex<std::collections::HashMap<PathBuf, std::sync::Arc<Stock>>>;
        static GARDES: std::sync::OnceLock<Gardes> = std::sync::OnceLock::new();
        let meme_catalogue = |s: &Stock| matches!((&s.catalogues, catalogues), (Ok(a), Ok(b)) if a.dit_les_memes(b));
        // Le stock du geste : ce que le geste ecrit sous le dossier des engagements le defait (`une_fois_par_geste`).
        let du_geste = socle::forme::une_fois_par_geste(&racine.join(Dossier::Engagements.nom()), || Ok(StockDuGeste::default()))?;
        if let Some(s) = verrouille(&du_geste.0).as_ref().filter(|s| meme_catalogue(s)) {
            return Ok(s.clone());
        }
        let gardes = GARDES.get_or_init(Default::default);
        let fichiers = lus(racine)?;
        let avant = verrouille(gardes).get(racine).cloned().filter(|s| meme_catalogue(s));
        let out = match avant.as_ref().filter(|s| memes(&s.fichiers, &fichiers)) {
            Some(s) => s.clone(),
            None => {
                let out = std::sync::Arc::new(Stock::tirer(racine, fichiers, catalogues.clone(), avant.as_deref()));
                socle::fichiers::ranger(gardes, racine.to_path_buf(), out.clone());
                out
            }
        };
        *verrouille(&du_geste.0) = Some(out.clone());
        Ok(out)
    }

    /// Tous les engagements, fichier par fichier, du plus ancien au plus recent, dans l'ordre de chaque fichier.
    pub fn objets(&self) -> Vec<Objet> {
        self.objets.clone()
    }

    /// LE DERNIER JOUR OU CHAQUE SPECTACLE EST ENGAGE, par les engagements actifs qui le nomment (leur carte, leurs
    /// avenants), importes compris. La fin d'un engagement est celle de son contrat (`Carte::fin_lue` : un contrat
    /// d'usage sans fin dite finit a son dernier jour joue ou planifie) ; un contrat paye au mois sans fin le tient en
    /// cours ; une carte qui n'a encore aucun jour n'engage pas le spectacle. Un spectacle absent n'est engage par rien.
    pub fn derniers_jours_engages(&self) -> R<BTreeMap<droit::contexte::IdSpectacle, DernierJourEngage>> {
        let mut out: BTreeMap<droit::contexte::IdSpectacle, DernierJourEngage> = BTreeMap::new();
        for o in self.objets.iter().filter(|o| !o.est_non_actif()) {
            // Sans fin lue : un contrat au mois qui court tient le spectacle ; une carte sans jour, ou dont la nature
            // n'est pas encore dite (une saisie commencee), ne l'engage pas encore.
            let dernier = match (o.carte().fin_lue(), o.carte().nature) {
                (Some(f), _) => DernierJourEngage::Le(f),
                (None, Some(n)) if n.proprietes()?.mensuelle() => DernierJourEngage::SansFin,
                (None, _) => continue,
            };
            let nommes = std::iter::once(&o.carte().spectacle).chain(o.avenants().iter().map(|a| &a.termes.spectacle)).flatten();
            for s in nommes {
                let plus_tard = match (out.get(s), dernier) {
                    (None, d) => d,
                    (Some(DernierJourEngage::SansFin), _) | (_, DernierJourEngage::SansFin) => DernierJourEngage::SansFin,
                    (Some(DernierJourEngage::Le(a)), DernierJourEngage::Le(b)) => DernierJourEngage::Le((*a).max(b)),
                };
                out.insert(s.clone(), plus_tard);
            }
        }
        Ok(out)
    }

    /// `mois` est-il entre le premier et le dernier mois de l'objet de rang `i` ?
    fn dans_ses_bornes(&self, i: usize, mois: Mois) -> R<bool> {
        let o = &self.objets[i];
        if mois < o.fichier {
            return Ok(false);
        }
        Ok(match &self.derniers[i] {
            Ok(Some(d)) => mois <= *d,
            Ok(None) => true,
            Err(e) => return Err(e.clone()),
        })
    }

    /// L'objet de rang `i` touche-t-il `mois` (`Objet::couvre`) ?
    fn couvre(&self, i: usize, mois: Mois) -> R<bool> {
        let o = &self.objets[i];
        Ok(!o.est_non_actif() && !o.importe_seul() && o.a_son_chapitre(mois) && self.dans_ses_bornes(i, mois)?)
    }

    /// Les engagements qui touchent `mois`, dans l'ordre de l'ecran : ceux des fichiers d'avant qui courent encore, puis
    /// ceux du mois.
    fn touchent(&self, mois: Mois) -> R<Vec<&Objet>> {
        let mut out = Vec::new();
        for (i, o) in self.objets.iter().enumerate() {
            if o.fichier <= mois && self.couvre(i, mois)? {
                out.push(o);
            }
        }
        Ok(out)
    }

    /// Les engagements qui touchent `mois`, dans l'ordre de l'ecran : ceux des fichiers d'avant qui courent encore, puis
    /// ceux du mois.
    pub fn du_mois(&self, mois: Mois) -> R<Vec<Objet>> {
        Ok(self.touchent(mois)?.into_iter().cloned().collect())
    }

    /// L'engagement que designe, dans le mois `mois`, le rang `rang` de son ecran.
    pub fn objet_du_mois(&self, mois: Mois, rang: RangDansLeMois) -> R<Option<Objet>> {
        Ok(rang.pris(self.du_mois(mois)?))
    }

    /// L'ENGAGEMENT QUE DESIGNE L'IDENTITE `id` (`identites`) dans l'ecran de `mois`, et sa place dans cet ecran (l'ordre
    /// de `vue_du_mois`). Refus : une identite qu'aucun engagement du mois ne porte (`hors_du_mois`).
    pub fn designe(&self, mois: Mois, id: &Identite) -> R<(RangDansLeMois, Objet)> {
        let objets = self.du_mois(mois)?;
        let absent = || hors_du_mois(mois, id);
        let k = RangDansLeMois::du_premier(&identites(&objets), |x| x == id).ok_or_else(absent)?;
        Ok((k, k.pris(objets).ok_or_else(absent)?))
    }

    /// L'ENGAGEMENT QUE DESIGNE `id` DANS L'ECRAN DE `mois` (`designe`) ECRIT-IL DES JOURS JOUES APRES CE MOIS
    /// (`Objet::joue_apres`) ?
    pub fn joue_apres_le_mois(&self, mois: Mois, id: &Identite) -> R<bool> {
        Ok(self.designe(mois, id)?.1.joue_apres(mois).is_some())
    }

    /// Les engagements non actifs qui toucheraient `mois` s'ils l'etaient encore : ce qui se lit d'eux.
    pub fn non_actifs_du_mois(&self, mois: Mois) -> R<Vec<Objet>> {
        let mut out = Vec::new();
        for (i, o) in self.objets.iter().enumerate() {
            if o.est_non_actif() && o.fichier <= mois && self.dans_ses_bornes(i, mois)? {
                out.push(o.clone());
            }
        }
        Ok(out)
    }

    /// L'ENGAGEMENT DU CONTRAT `numero` DE `salarie`, actif ou non, ou qu'il soit ecrit maintenant : ce qui est parti (une
    /// DSN, un contrat, un avenant, un bulletin) le nomme par ce numero (regle 4 : un numero de contrat ne se recalcule
    /// pas, il se lit), et ses dates ont pu le faire passer depuis dans le fichier d'un autre mois (`ou_s_ecrit`). Seul un
    /// engagement qui a une version (valide, en modification, ou non actif) a pu partir : une copie en saisie qui porte
    /// encore le numero de son original n'est pas ce contrat (`numeros::a_la_validation`), un contrat seulement importe
    /// non plus (rien n'en part d'ici). `None` : aucun.
    pub fn du_contrat(&self, salarie: &IdSalarie, numero: &crate::numeros::NumeroContrat) -> Option<Objet> {
        self.objets.iter().find(|o| o.carte().salarie.as_ref() == Some(salarie) && o.carte().numero.as_ref() == Some(numero) && !o.importe_seul() && o.porte_son_numero()).cloned()
    }

    /// LES CONTRATS DU SALARIE `salarie` qui ont pu partir, chacun tel que `du_contrat` le trouve par son numero.
    pub fn contrats_du_salarie(&self, salarie: &IdSalarie) -> Vec<Objet> {
        self.objets.iter().filter(|o| o.carte().salarie.as_ref() == Some(salarie) && o.carte().numero.is_some() && !o.importe_seul() && o.porte_son_numero()).cloned().collect()
    }

    /// Le fichier de `mois` ne porte-t-il que des engagements importes seuls (`Objet::importe_seul`) ? Un tel mois n'a
    /// pas de saisie : il se lit. Un fichier sans engagement n'est pas de l'import.
    fn importes_seuls(&self, mois: Mois) -> bool {
        let mut es = self.objets.iter().filter(|o| o.place.fichier == mois).peekable();
        es.peek().is_some() && es.all(Objet::importe_seul)
    }

    /// Le mois a-t-il une saisie : un fichier, ou un engagement qui le touche ?
    pub fn a_une_saisie(&self, mois: Mois) -> R<bool> {
        if self.fichiers.iter().any(|(m, _)| *m == mois) && !self.importes_seuls(mois) {
            return Ok(true);
        }
        for (i, o) in self.objets.iter().enumerate() {
            if o.fichier <= mois && self.couvre(i, mois)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// LES MOIS QUE LA SAISIE A TOUCHES : les fichiers, et les mois que chaque engagement a saisis ou couvre jusqu'a sa
    /// fin (valide, jusqu'a la fin de ses chapitres) ; un contrat sans terme, jusqu'au dernier mois ecrit ou jusqu'au mois `courant` (celui du jour du contexte)
    /// s'il est plus loin : un CDI de janvier que rien n'a saisi depuis a une paie, une DSN et des documents chaque mois
    /// qu'il court.
    pub fn mois_saisis(&self, courant: Mois) -> R<Vec<Mois>> {
        let mut v: Vec<Mois> = self.fichiers.iter().map(|(m, _)| *m).filter(|m| !self.importes_seuls(*m)).collect();
        let horizon = v.iter().max().copied().map(|h| h.max(courant));
        for o in self.objets.iter().filter(|o| !o.importe_seul()) {
            v.extend(o.mois_saisis());
            let premier = o.fichier;
            let fin = o.dernier_mois()?.or(horizon.filter(|h| *h >= premier));
            // Un engagement valide ne couvre que ses chapitres (`Objet::a_son_chapitre`).
            let fin = match (fin, o.brut.valide.as_ref().and_then(|v| v.chapitres_jusqu_a)) {
                (Some(d), Some(c)) => Some(d.min(c)),
                (fin, _) => fin,
            };
            if let Some(d) = fin {
                v.extend(premier.jusqu_a(d));
            }
        }
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// LES MOIS QUE TOUCHENT LES ENGAGEMENTS QUI EXISTENT (`existe`) : ceux que chacun a saisis ou couvre jusqu'a sa fin
    /// (valide, jusqu'a la fin de ses chapitres) ; un contrat sans terme, jusqu'au plus loin de ces mois ou jusqu'au mois
    /// `courant`. Ce qui n'est pas valide n'existe pas : une carte en saisie d'un autre engagement n'y ajoute rien.
    pub(crate) fn mois_des_existants(&self, courant: Mois, existe: impl Fn(&Objet) -> bool) -> R<Vec<Mois>> {
        let existants: Vec<&Objet> = self.objets.iter().filter(|o| !o.importe_seul() && existe(o)).collect();
        let mut v: Vec<Mois> = existants.iter().flat_map(|o| o.mois_saisis()).collect();
        let horizon = v.iter().max().copied().map(|h| h.max(courant));
        for o in existants {
            let premier = o.fichier;
            let fin = o.dernier_mois()?.or(horizon.filter(|h| *h >= premier));
            // Un engagement valide ne couvre que ses chapitres (`Objet::a_son_chapitre`).
            let fin = match (fin, o.brut.valide.as_ref().and_then(|v| v.chapitres_jusqu_a)) {
                (Some(d), Some(c)) => Some(d.min(c)),
                (fin, _) => fin,
            };
            if let Some(d) = fin {
                v.extend(premier.jusqu_a(d));
            }
        }
        v.sort();
        v.dedup();
        Ok(v)
    }

    /// LE MOIS D'ENTREE DE LA COMPAGNIE DANS LE LOGICIEL : le premier mois qu'elle y paie, celui du plus ancien fichier
    /// qui porte un engagement d'ici (qui n'est pas qu'importe, ni plus actif), ou `mois` s'il vient avant (la carte d'un
    /// premier mois, pas encore ecrite). Les mois repris d'un ancien logiciel (`importe`) sont d'avant lui.
    pub fn mois_d_entree(&self, mois: Mois) -> Mois {
        let premier = self.objets.iter().find(|o| !o.importe_seul() && !o.est_non_actif()).map(|o| o.fichier);
        premier.into_iter().fold(mois, Mois::min)
    }

    /// UN CONTRAT COMMENCE AVANT LE LOGICIEL : son debut (`AAAA-MM-JJ`) precede le mois d'entree de la compagnie
    /// (`mois_d_entree`, vu du mois `mois`). Il a commence ailleurs : sa DPAE et son contrat se sont faits avant (rien a
    /// declarer ni a signer ici), son numero se dit s'il a deja ete declare en DSN, et ses conges acquis avant se
    /// reprennent de l'ancien bulletin (la fiche, `conges_reprise`).
    /// Sa date de debut se declare telle quelle : S21.G00.40.001 est « la date du premier jour d'applicabilité du
    /// contrat », identifiante, sans autre borne que le dernier jour du mois declare (cahier technique DSN 2026.1,
    /// § 4.4.12, `atelier/reference/norme-dsn/texte/chapitre-4-controles.txt` ; bloc S21.G00.40,
    /// `texte-2027/bloc-S21.G00.40.txt`) ; son numero, identifiant aussi, se reporte a l'identique d'une DSN a la suivante
    /// (§ 2.1.2, `chapitre-2-principes-de-constitution.txt`).
    pub fn commence_avant_le_logiciel(&self, debut: Jour, mois: Mois) -> bool {
        debut.mois_civil() < self.mois_d_entree(mois)
    }

    /// LE MOIS DE L'ECRAN (`VueDuMois`) : le mois, ce que son fichier dit par defaut, et la vue de chaque engagement qui
    /// le touche ; `None` quand aucun engagement ne le touche et qu'il n'a pas de fichier. Un engagement valide y dit quand
    /// (`valide` : `{"le"}`).
    pub fn vue_du_mois(&self, mois: Mois) -> R<Option<VueDuMois>> {
        Ok(self.vue_lue(mois)?.map(|s| (*s).clone()))
    }

    /// L'empreinte de la saisie de `mois` (`empreinte_de_saisie`), faite a la demande ; `None` sans saisie.
    pub fn empreinte_de_la_saisie_du_mois(&self, mois: Mois) -> R<Option<EmpreinteDeSaisie>> {
        Ok(self.vue_lue(mois)?.map(|s| empreinte_de_saisie(&s)))
    }

    /// La vue de `mois`, faite une fois pour ce stock.
    pub(crate) fn vue_lue(&self, mois: Mois) -> R<Option<std::sync::Arc<VueDuMois>>> {
        if let Some(s) = verrouille(&self.vues).get(&mois) {
            return Ok(s.clone());
        }
        // Ce que le fichier du mois pose pour tous ; ses engagements, la vue les refait (ceux des mois d'avant qui courent).
        let fichier = self.fichiers.iter().find(|(m, _)| *m == mois).map(|(_, f)| f);
        let objets = self.touchent(mois)?;
        let saisie = if (fichier.is_none() || self.importes_seuls(mois)) && objets.is_empty() {
            None
        } else {
            let mut vue = VueDuMois { mois, taux_cachet: fichier.and_then(|f| f.taux_cachet.clone()), engagements: Vec::new() };
            for o in &objets {
                let Some(mut v) = o.vue(mois, &self.catalogues)? else { continue };
                if let Some(x) = &o.brut.valide {
                    v.valide = Some(crate::saisie::Validee { le: Some(x.le.clone()), paie_ecrite: None });
                }
                vue.engagements.push(v);
            }
            Some(std::sync::Arc::new(vue))
        };
        verrouille(&self.vues).insert(mois, saisie.clone());
        Ok(saisie)
    }

    /// L'HISTORIQUE DES ENGAGEMENTS VALIDES DE `salarie` JUSQU'AU MOIS `jusqu_a`, mois par mois : ceux qui touchent un
    /// mois de la saisie (`Objet::couvre`), comme la vue du mois les montre. Il se tire une fois pour ce stock : une autre
    /// carte du meme salarie le reprend sans relire ses mois.
    pub(crate) fn mois_valides(&self, salarie: &IdSalarie, jusqu_a: Mois) -> R<std::sync::Arc<Vec<MoisValide>>> {
        let cle = (salarie.clone(), jusqu_a);
        if let Some(h) = verrouille(&self.historiques).get(&cle) {
            return Ok(h.clone());
        }
        let mut out = Vec::new();
        for (i, o) in self.objets.iter().enumerate() {
            if !o.est_valide() || o.carte().salarie.as_ref() != Some(salarie) || o.fichier > jusqu_a {
                continue;
            }
            for m in o.mois_couverts(jusqu_a)?.into_iter().filter(|m| *m <= jusqu_a) {
                if !self.couvre(i, m)? {
                    continue;
                }
                if let Some(carte) = o.vue(m, &self.catalogues)? {
                    out.push(MoisValide { numero: o.carte().numero.clone(), mois: m, carte });
                }
            }
        }
        let out = std::sync::Arc::new(out);
        verrouille(&self.historiques).insert(cle, out.clone());
        Ok(out)
    }

    /// LE MOIS QUE DISENT SES DATES : un engagement vit au mois de son debut (`Carte::debut_lu`), brouillon ou valide.
    /// Reste au mois `sinon` (le fichier ou il est ; pour une carte neuve, le mois de l'ecran) : un engagement sans debut ;
    /// un contrat commence avant le logiciel (`commence_avant_le_logiciel`), qui vit au premier mois ou il est saisi ; un
    /// contrat importe (`importe`), qui vit apres ses mois verses (`Objet::importe_seul`).
    fn mois_de_ses_dates(&self, debut: Option<Jour>, importe: bool, sinon: Mois) -> Mois {
        match debut {
            Some(d) if !importe && !self.commence_avant_le_logiciel(d, sinon) => d.mois_civil(),
            _ => sinon,
        }
    }

    /// LE MOIS OU SE RANGENT LES JOURS DES LIGNES `lignes` D'UNE CARTE DE L'ECRAN DE `mois` (`ligne::ranger_a_leur_mois`),
    /// qui dit `debut` : ceux de ce mois et d'avant sont ses jours joues, ceux d'apres son planning
    /// (`LignePaie::jours_ranges`). C'est `mois`, sauf quand ses dates la font vivre plus tard (`mois_de_ses_dates`, du
    /// debut qu'elle dit, sinon du premier de tous ses jours, joues ou au planning) : une carte qui n'a aucun jour dans ce
    /// mois ni avant, et des jours dans un mois suivant, commence au premier de ces jours (ce sont des jours que la
    /// personne a coches, rien n'est devine) ; elle vit dans ce mois-la, ou ces jours sont ses jours joues. Les dates
    /// rangees la, son debut (`Carte::debut_lu`) dit ce meme mois.
    pub(crate) fn mois_des_jours(&self, mois: Mois, debut: Option<Jour>, lignes: &[crate::LignePaie]) -> Mois {
        let tous = || crate::jours_des_lignes(lignes, false).into_iter().chain(crate::jours_des_lignes(lignes, true)).map(|d| d.jour()).min();
        let premier = debut.or_else(tous);
        self.mois_de_ses_dates(premier, false, mois).max(mois)
    }

    /// LE MOIS OU VIT LA CARTE `carte` QUE MONTRE L'ECRAN DE `mois` (`mois_des_jours`, du debut qu'elle dit) : celui ou
    /// ses heures se tiennent et ou la route montre leur place (`LignePaie::heures_au_detail`), quel que soit l'ecran.
    pub fn mois_ou_vit(&self, mois: Mois, carte: &Carte) -> Mois {
        self.mois_des_jours(mois, carte.debut, carte.lignes())
    }

    /// LE MOIS DU FICHIER OU S'ECRIT LA CARTE `saisie` de l'ecran de `mois` : celui que ses dates disent
    /// (`mois_de_ses_dates`), pour un engagement neuf (`id` absent) comme pour celui que la carte designe, brouillon ou
    /// valide.
    pub fn ou_s_ecrit(&self, mois: Mois, id: Option<&Identite>, saisie: &Carte) -> R<Mois> {
        match id {
            None => Ok(self.mois_de_ses_dates(saisie.debut_lu(), false, mois)),
            Some(id) => {
                let (_, o) = self.designe(mois, id)?;
                Ok(self.ou_vit(&o, mois, saisie))
            }
        }
    }

    /// Le mois que disent les dates de l'engagement `o` quand la carte de `mois` lui pose `saisie` (`mois_de_ses_dates`) :
    /// son debut est celui de la carte (le debut et la fin vont a l'engagement, `Groupe::Partage`), ou, sans debut dit,
    /// son premier jour joue, sur la carte de son premier mois.
    pub fn ou_vit(&self, o: &Objet, mois: Mois, saisie: &Carte) -> Mois {
        let debut = if mois == o.fichier { saisie.debut_lu() } else { crate::debut_de(saisie.debut, o.carte().lignes()) };
        self.mois_de_ses_dates(debut, o.est_importe(), o.fichier)
    }

    /// L'ECRAN QUI MONTRE L'ENGAGEMENT ECRIT a la place `place` : celui de `mois` s'il le montre encore, sinon celui de
    /// son fichier, ou ses dates l'ont place (`ou_s_ecrit`). Rend ce mois, son rang dans cet ecran, et les engagements que
    /// cet ecran montre.
    pub fn ecran_qui_le_montre(&self, mois: Mois, place: PlaceEcrite) -> R<(Mois, RangDansLeMois, Vec<Objet>)> {
        for ecran in [mois, place.fichier] {
            let objets = self.du_mois(ecran)?;
            if let Some(k) = RangDansLeMois::du_premier(&objets, |o| o.place == place) {
                return Ok((ecran, k, objets));
            }
        }
        Err(socle::refus!("{} : l'engagement écrit ne s'y lit pas.", place.fichier.libelle(Graphie::Accentuee)))
    }

    /// UN CONTRAT AU MOIS DU SALARIE `cle` COMMENCE LE `debut`, actif et pas seulement importe, autre que `soi` (sa place) :
    /// celui que `refuser_un_second_contrat_au_mois` nomme.
    fn contrat_au_mois_du_meme_jour(&self, cle: &IdSalarie, debut: Jour, soi: Option<PlaceEcrite>) -> R<Option<&Objet>> {
        for o in &self.objets {
            if soi != Some(o.place) && !o.est_non_actif() && !o.importe_seul() && o.mensuel()? && crate::debut_brut(&o.brut) == Some(debut) && o.carte().salarie.as_ref() == Some(cle) {
                return Ok(Some(o));
            }
        }
        Ok(None)
    }
}

/// Un verrou qu'un fil a lache en tombant se reprend tel qu'il est : ce qu'il garde n'est qu'une lecture deja faite.
fn verrouille<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    }
}

/// UN ENGAGEMENT SE LIT AU MOIS DE SES DATES (`ou_s_ecrit`) : celui qu'un moteur d'avant laissait dans le fichier de son
/// ancien mois quand ses dates le faisaient commencer plus tard (un engagement valide ne quittait pas son fichier) se lit
/// comme s'il etait passe au mois de son debut (`demenager`), et garde sa place (`PlaceEcrite`) : sa premiere ecriture
/// l'ecrit au fichier de ce mois (`ecrire_a_sa_place`). Les saisies que ses versions gardent (`Validation::saisie`,
/// `VersionPassee::saisie`) etaient ecrites comme lui, au fichier ou il est : chacune dont le debut tombe apres ce fichier
/// passe de meme au mois du sien, pour se lire comme il la lit (`Objet::d_apres_la_saisie`). Seul un debut plus tard se
/// regarde ; un engagement importe vit apres ses mois verses (`Objet::importe_seul`) et ne bouge pas.
///
/// Seul un engagement ecrit avant que l'ecriture ne le mette au mois de ses dates se lit ainsi (son debut tombe apres
/// son fichier) : une version gardee d'un engagement ecrit a sa place est deja ecrite au mois de ses propres dates.
///
/// Des dates qui ne le placent dans aucun mois (`demenager` refuse) : il se lit tel qu'il s'ecrivait, ou il est ecrit,
/// et les autres engagements et les autres mois se lisent ; le refus est celui du geste qui ecrit sa carte, a lui seul
/// (`ou_vit`, `poser_a_sa_place`).
fn au_mois_de_ses_dates(o: &mut Objet, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) {
    if o.est_importe() {
        return;
    }
    let ecrit_a = o.place.fichier;
    let Some(d) = o.carte().debut_lu().map(|j| j.mois_civil()).filter(|d| *d > ecrit_a) else { return };
    let mut lu = o.clone();
    let racine = o.racine.clone();
    let gardees = {
        let e = lu.brut_mut();
        e.valide.iter_mut().chain(e.precedente.iter_mut()).filter_map(|v| v.saisie.as_mut()).chain(e.versions.iter_mut().filter_map(|v| v.saisie.as_mut())).try_for_each(|s| saisie_au_mois_de_ses_dates(&racine, ecrit_a, s, catalogues))
    };
    if gardees.is_ok() && demenager(&mut lu, d, catalogues).is_ok() {
        *o = lu;
    }
}

/// La saisie gardee `s` d'un engagement ecrit au fichier de `ecrit_a`, passee au mois de son debut s'il tombe apres
/// (`au_mois_de_ses_dates`).
fn saisie_au_mois_de_ses_dates(racine: &std::sync::Arc<Path>, ecrit_a: Mois, s: &mut Saisie, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    let Some(d) = s.carte.debut_lu().map(|j| j.mois_civil()).filter(|d| *d > ecrit_a) else { return Ok(()) };
    let e = std::sync::Arc::new(Ecrit { saisie: s.clone(), ..Ecrit::default() });
    let mut x = Objet { fichier: ecrit_a, place: PlaceEcrite { fichier: ecrit_a, rang: 0 }, brut: e.clone(), lu: e, racine: racine.clone() };
    demenager(&mut x, d, catalogues)?;
    *s = x.brut.saisie.clone();
    Ok(())
}

/// Ce que fait qui designe un engagement que le mois n'a pas (ou plus) : le geste qui reprend ses engagements tels
/// qu'ils sont.
pub const RELIRE_LE_MOIS: &str = "relire le mois pour reprendre ses engagements tels qu'ils sont. Rien n'est écrit.";

/// LE REFUS D'UNE IDENTITE `id` QU'AUCUN ENGAGEMENT DE `mois` NE PORTE (une carte relue avant un autre geste) : ce qu'elle
/// designait (le salarie, le debut), et le geste qui reprend le mois.
pub fn hors_du_mois(mois: Mois, id: &Identite) -> socle::echec::Echec {
    let qui = match &id.salarie {
        Some(s) => format!("de {}", s),
        None => "neuf".to_string(),
    };
    let debut = match id.debut {
        Some(j) => format!(" du {}", j.jj_mm_aaaa()),
        None => String::new(),
    };
    socle::refus!("{} : aucun engagement {}{} dans ce mois ; {}", mois.libelle(Graphie::Accentuee), qui, debut, RELIRE_LE_MOIS)
}

/// LE REFUS D'UN ENGAGEMENT `qui` (`etats::qui_de`) QUI NE TOUCHE PAS CE MOIS : le geste qui reprend le mois.
pub fn hors_de_ce_mois(qui: &str) -> socle::echec::Echec {
    socle::refus!("{} : cet engagement ne touche pas ce mois ; {}", qui, RELIRE_LE_MOIS)
}

/// L'IDENTITE D'UN ENGAGEMENT A L'ECRAN, ce par quoi sa carte le designe : son salarie et son premier jour tels que
/// l'engagement les ecrit (le debut est vide tant qu'il n'a aucun jour : `debut_brut`), et son rang parmi ceux du meme
/// salarie qui commencent le meme jour (l'ordre de leur fichier, qui est le meme pour tous : le fichier de leur premier
/// mois). Le moteur la rend a la page (`identites`), la page la renvoie telle quelle.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identite {
    /// `None` : une carte neuve, qui ne nomme pas encore son salarie.
    pub salarie: Option<droit::contexte::IdSalarie>,
    /// `None` : une carte qui ne dit pas encore son debut ni aucun jour.
    pub debut: Option<Jour>,
    pub rang: usize,
}

/// L'IDENTITE DE CHAQUE ENGAGEMENT D'UNE LISTE (le plan, `Stock::du_mois`), dans son ordre : celle de sa carte ecrite,
/// son debut celui qu'elle dit, sinon son premier jour joue (`Carte::debut_lu`, comme `debut_brut`). C'est ce par quoi la
/// page designe un engagement ; le calcul d'une saisie, lui, lit l'engagement de chaque carte a sa place portee
/// (`Carte::place`).
pub fn identites(objets: &[Objet]) -> Vec<Identite> {
    identites_des(objets.iter().map(Objet::carte).map(|c| (c.salarie.clone(), c.debut_lu())).collect())
}

/// L'IDENTITE DE CHAQUE CARTE D'UN ECRAN, de son salarie et de son debut, dans son ordre : son rang compte les cartes
/// d'avant qui ont les memes (`identites` ; les versements de rappels d'un contrat fini y suivent les engagements,
/// `etats::cartes_de_l_ecran`).
pub fn identites_des(paires: Vec<(Option<droit::contexte::IdSalarie>, Option<Jour>)>) -> Vec<Identite> {
    paires
        .iter()
        .enumerate()
        .map(|(i, (s, d))| Identite { salarie: s.clone(), debut: *d, rang: paires[..i].iter().filter(|(s2, d2)| s2 == s && d2 == d).count() })
        .collect()
}

impl Objet {
    /// PORTE-T-IL SON NUMERO DE CONTRAT EN PROPRE : il a une version (valide, en modification, ou passee), ou n'est plus
    /// actif. Une copie en saisie qui porte encore le numero de son original ne le porte pas (`numeros::a_la_validation`).
    pub fn porte_son_numero(&self) -> bool {
        self.est_non_actif() || self.brut.toutes_les_versions().next().is_some()
    }
}

/// Le fichier ou l'objet `o` est ecrit (`PlaceEcrite`), relu ; refus s'il a disparu.
fn fichier_de(racine: &Path, o: &Objet) -> R<FichierDuMois> {
    lire_fichier(racine, o.place.fichier)?.ok_or_else(|| socle::refus!("{} : le fichier de l'engagement a disparu", o.place.fichier))
}

/// LE FICHIER OU L'OBJET `o` EST ECRIT, ET SON RANG DANS CE FICHIER : celui de sa place s'il y est tel qu'il a ete lu ;
/// sinon le seul rang de ce fichier qui le porte tel qu'il a ete lu (un engagement ecrit avant lui dans le meme geste a
/// quitte ce fichier, `ecrire_a_sa_place`). Refus : le fichier ne le porte plus tel qu'il a ete lu (un autre geste l'a
/// change), ou le porte deux fois.
fn sa_place(racine: &Path, o: &Objet) -> R<(FichierDuMois, usize)> {
    let contenu = fichier_de(racine, o)?;
    let rang = if contenu.engagements.get(o.place.rang) == Some(&*o.lu) {
        Some(o.place.rang)
    } else {
        let mut tels = contenu.engagements.iter().enumerate().filter(|(_, e)| **e == *o.lu).map(|(i, _)| i);
        match (tels.next(), tels.next()) {
            (Some(i), None) => Some(i),
            _ => None,
        }
    };
    let rang = rang.ok_or_else(|| socle::refus!("{} : l'engagement {} a change sur le disque ; rien n'est ecrit", o.place.fichier, o.place.rang + 1))?;
    Ok((contenu, rang))
}

/// LE FICHIER OU L'OBJET `o` EST ECRIT, SANS LUI, en memoire (`sa_place`).
fn sans_lui(racine: &Path, o: &Objet) -> R<FichierDuMois> {
    let (mut contenu, rang) = sa_place(racine, o)?;
    contenu.engagements.remove(rang);
    Ok(contenu)
}

/// Efface l'objet `o` de sa place (`sans_lui`).
pub fn effacer(racine: &Path, o: &Objet) -> R<()> {
    poser(racine, &sans_lui(racine, o)?)?;
    Ok(())
}

/// UN MOIS D'UN ENGAGEMENT VALIDE : le numero de son contrat (`numeros`, ecrit a la validation), le mois, et sa carte de
/// ce mois (`Objet::vue`).
#[derive(Debug, Clone)]
pub(crate) struct MoisValide {
    pub numero: Option<crate::numeros::NumeroContrat>,
    pub mois: Mois,
    pub carte: Carte,
}

/// L'empreinte de la saisie d'un mois : ce qu'elle dit, sans ce que le moteur tient seul (la validation) ni le numero du
/// contrat (pose a l'envoi, il ne change aucun montant), sous sa forme canonique (`socle::ecriture::canonique`). Deux
/// parts, `<le mois>:<ses engagements>` : ce que le mois pose pour tous (le taux du cachet), et ses
/// engagements. Seuls les engagements valides comptent : une paie ecrite ne lit que ceux-la
/// (`etats::calculer_les_rangs`).
fn empreinte_de_saisie(vue: &VueDuMois) -> EmpreinteDeSaisie {
    #[derive(Serialize)]
    struct Tete<'a> {
        mois: &'a Mois,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        taux_cachet: &'a Option<MontantUnitaire>,
    }
    /// Une carte telle que l'empreinte la lit : ce qu'elle ecrit, et la ligne du metier cree qu'elle porte
    /// (`Carte::metier_cree`, une cle portee qui ne s'ecrit pas avec elle), que le calcul lit ; sans ligne, rien de plus :
    /// une carte sans metier cree se lit de meme empreinte.
    #[derive(Serialize)]
    struct Lue {
        #[serde(flatten)]
        carte: Carte,
        #[serde(skip_serializing_if = "Option::is_none")]
        metier_cree: Option<droit::emplois::MetierCree>,
    }
    let engagements: Vec<Lue> = vue
        .engagements
        .iter()
        .filter(|e| e.valide.is_some())
        .map(|e| Lue { metier_cree: e.metier_cree.clone(), carte: Carte { valide: None, numero: None, ..e.clone() } })
        .collect();
    let tete = Tete { mois: &vue.mois, taux_cachet: &vue.taux_cachet };
    let h = |x: String| socle::fichiers::Empreinte::des_octets(x.as_bytes());
    EmpreinteDeSaisie { mois: h(socle::ecriture::canonique(&tete)), engagements: h(socle::ecriture::canonique(&engagements)) }
}

/// CE QU'UN MOIS NEUF DIT PAR DEFAUT : il s'ouvre VIDE, avec le dernier taux saisi (`dernier_taux`) -- `null` quand le
/// dossier n'a encore aucun cachet (R12 : aucun texte ne fixe un taux de cachet, la compagnie le saisit). Le fichier d'un
/// mois se cree avec lui (`ecrire_la_carte`, `ecrire_a_sa_place`).
pub fn squelette(ctx: &Contexte, mois: Mois) -> R<VueDuMois> {
    Ok(VueDuMois { taux_cachet: dernier_taux(ctx)?.map(socle::grandeurs::courte), ..VueDuMois::vide(mois) })
}

/// Le taux du cachet le plus recemment saisi : une ligne de cachet d'abord, le `taux_cachet` du mois a defaut ; `None` si
/// aucun mois n'en dit rien -- aucun texte ne fixe un taux de cachet (regle 1, R12), la compagnie saisit le sien.
/// Il se lit une fois par geste, dans la lecture du geste (`socle::forme::une_fois_par_geste`, sur le dossier de la
/// compagnie) : le geste qui ecrit une carte le refait.
pub fn dernier_taux(ctx: &Contexte) -> R<Option<MontantUnitaire>> {
    /// Le dernier taux de cachet du dossier, tel que le geste l'a lu.
    struct DernierTaux(Option<MontantUnitaire>);
    let lu = socle::forme::une_fois_par_geste(&ctx.racine, || -> R<DernierTaux> {
        let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let mut mois = stock.mois_saisis(Mois::du_jour(&ctx.aujourdhui))?;
        mois.reverse();
        for m in mois {
            let Some(data) = stock.vue_du_mois(m)? else { continue };
            if let Some(t) = taux_du_mois(ctx, &data)? {
                return Ok(DernierTaux(Some(t)));
            }
        }
        Ok(DernierTaux(None))
    })?;
    Ok(lu.0)
}

/// Le taux du dernier cachet de la saisie `data`, sinon son `taux_cachet` (un taux nul ne dit rien).
pub fn taux_du_mois(ctx: &Contexte, data: &VueDuMois) -> R<Option<MontantUnitaire>> {
    for e in data.engagements.iter().rev() {
        for l in e.lignes().iter().rev() {
            if let Some(t) = taux_d_une_ligne(ctx, l)? {
                return Ok(Some(t));
            }
        }
    }
    Ok(data.taux_cachet.filter(|t| !t.est_nul()))
}

/// Le taux d'une ligne de cachet ; rien pour une autre ligne, ou un cachet sans taux.
fn taux_d_une_ligne(ctx: &Contexte, l: &crate::LignePaie) -> R<Option<MontantUnitaire>> {
    if ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?.unite != droit::catalogue::Unite::Cachet {
        return Ok(None);
    }
    Ok(l.taux().and_then(crate::ligne::TauxDeLigne::par_unite).filter(|t| !t.est_nul()))
}

// ------------------------------------------------------------------ l'ecriture

/// L'ECRITURE D'UNE CARTE : l'engagement en saisie que designe l'identite `id` dans l'ecran de `mois` (`designe`)
/// prend `saisie`, ce que sa carte ecrit pour `mois` ; sans identite, l'engagement est neuf et s'ajoute au fichier du
/// mois que ses dates disent (le fichier se cree avec ce que ce mois dit par defaut, `squelette`). C'est la seule ecriture qui cree un
/// engagement. Rend l'identite de l'engagement ecrit (`identites`).
///
/// Ce que le moteur tient seul ne se prend pas de la saisie ; le numero du contrat ecrit se garde (`poser_sur`). Refus, et rien n'est ecrit : un engagement valide (il se modifie d'un geste,
/// `etats::modifier`), une identite que l'ecran ne montre pas, un engagement du salarie et du premier jour d'un engagement
/// importe, des bornes qui laisseraient hors du contrat un mois ou il a des jours payes.
///
/// L'engagement s'ecrit au mois que ses dates disent (`ou_s_ecrit`) et y passe quand elles changent. Rend aussi l'ecran
/// qui le montre (`ecran_qui_le_montre`) : celui de `mois`, ou celui de son mois quand ses dates l'en ont fait sortir.
pub fn ecrire_la_carte(ctx: &Contexte, mois: Mois, id: Option<&Identite>, saisie: &Carte) -> R<(Mois, Identite)> {
    let racine = &ctx.racine;
    if let Some(cle) = &saisie.salarie {
        if let Some(debut) = saisie.debut_lu() {
            if crate::importe::celui_de(&ctx.lu, mois, cle, debut)?.is_some() {
                return Err(refus(crate::importe::refus(cle.as_str(), debut)));
            }
        }
    }
    // Un engagement vit au mois que ses dates disent (`ou_s_ecrit`) : il s'y ecrit, et y passe quand ses dates changent.
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // Le palier d'affectation de chaque jour d'un grand deplacement se compte ici, sur le stock deja lu
    // (`crate::proposer_les_paliers`), et s'ecrit avec la carte.
    let saisie = &crate::proposer_les_paliers(&stock, &ctx.lu.regles()?, saisie, mois)?;
    let designe_ici = id.map(|id| stock.designe(mois, id)).transpose()?;
    let place = match designe_ici {
        Some((_, mut o)) => {
            if o.est_valide() {
                return Err(socle::refus!("{} : cet engagement est validé, il se modifie d'un geste. Rien n'est écrit.", mois.libelle(Graphie::Accentuee)));
            }
            // Un mois rappele ne se rappelle qu'une fois dans le mois (`paies::refuser_un_mois_rappele_deux_fois`).
            let avant: Vec<crate::LignePaie> = o.vue(mois, &ctx.lu.catalogues)?.into_iter().flat_map(|c| c.lignes().to_vec()).collect();
            let numero = saisie.numero.as_ref().or(o.carte().numero.as_ref());
            let ici = crate::paies::PorteurDeRappels::Engagement(Some(o.place));
            crate::paies::refuser_un_mois_rappele_deux_fois(&ctx.lu, saisie.salarie.as_ref(), numero, mois, saisie.lignes(), &avant, ici)?;
            let vers = stock.ou_vit(&o, mois, saisie);
            if mois == o.fichier || vers != o.fichier {
                refuser_un_second_contrat_au_mois(ctx, &stock, saisie, Some(&o))?;
            }
            poser_a_sa_place(&mut o, mois, saisie, None, vers, &ctx.lu)?;
            ecrire_a_sa_place(ctx, &mut o)?;
            o.place
        }
        None => {
            crate::paies::refuser_un_mois_rappele_deux_fois(
                &ctx.lu,
                saisie.salarie.as_ref(),
                saisie.numero.as_ref(),
                mois,
                saisie.lignes(),
                &[],
                crate::paies::PorteurDeRappels::Engagement(None),
            )?;
            refuser_un_second_contrat_au_mois(ctx, &stock, saisie, None)?;
            let fichier = stock.ou_s_ecrit(mois, None, saisie)?;
            let avant = std::sync::Arc::new(Ecrit::default());
            let mut saisie = Saisie { carte: en_forme(saisie)?, ..Saisie::default() };
            figer_les_metiers(&mut saisie, &avant, &ctx.lu)?;
            let neuf = Ecrit { saisie, ..Ecrit::default() };
            let mut contenu = match lire_fichier(racine, fichier)? {
                Some(c) => c,
                None => FichierDuMois { mois: fichier, taux_cachet: squelette(ctx, fichier)?.taux_cachet, engagements: Vec::new() },
            };
            let rang = contenu.engagements.len();
            contenu.engagements.push(neuf);
            poser(racine, &contenu)?;
            PlaceEcrite { fichier, rang }
        }
    };
    let (ecran, k, objets) = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.ecran_qui_le_montre(mois, place)?;
    let id = k.pris(identites(&objets)).ok_or_else(|| socle::refus!("{} : l'engagement écrit ne s'y lit pas.", ecran.libelle(Graphie::Accentuee)))?;
    Ok((ecran, id))
}

/// LE BROUILLON DE L'ENGAGEMENT VALIDE `id` DE L'ECRAN DE `mois` (`Ecrit::brouillon`) devient `brouillon` (`None` :
/// il s'efface) ; rien d'autre de l'engagement ne change. Refus : un engagement qui n'est pas valide (sa carte est
/// deja un brouillon, `ecrire_la_carte`).
pub fn poser_le_brouillon(ctx: &Contexte, mois: Mois, id: &Identite, brouillon: Option<CarteEnBrouillon>) -> R<()> {
    let (_, mut o) = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.designe(mois, id)?;
    if !o.est_valide() {
        return Err(socle::refus!("{} : cet engagement n'est pas validé ; sa carte s'écrit telle qu'elle est. Rien n'est écrit.", mois.libelle(Graphie::Accentuee)));
    }
    if o.brut.brouillon == brouillon {
        return Ok(());
    }
    o.brut_mut().brouillon = brouillon;
    ecrire_a_sa_place(ctx, &mut o)
}

/// LA CARTE DE `mois` POSEE SUR L'ENGAGEMENT `o`, QUI VIT AU MOIS `vers` QUE SES DATES DISENT (`ou_vit`), en memoire : la
/// carte se pose sur lui, quel que soit son mois, puis il passe a ce mois (`demenager`). Les bornes ne laissent pas hors
/// du contrat un mois ou il a des jours payes.
fn poser_a_sa_place(o: &mut Objet, mois: Mois, saisie: &Carte, le: Option<Jour>, vers: Mois, lu: &droit::contexte::LuDeLaCompagnie) -> R<()> {
    poser_sur(o, mois, saisie, le, lu)?;
    if vers == o.fichier {
        return Ok(());
    }
    demenager(o, vers, &lu.catalogues)
}

/// L'ENGAGEMENT `o` PASSE AU MOIS `vers`, en memoire. Plus tard : ce mois devient son premier, sa carte est ce que ce mois
/// disait de lui (`Objet::vue`), ou sa carte elle-meme quand ses jours joues y sont deja ranges. Plus tot : son ancien premier mois devient un mois d'apres, et ce que sa carte en disait
/// d'un seul mois (`Groupe::Fait`, `Groupe::Fin`) devient le fait de ce mois.
fn demenager(o: &mut Objet, vers: Mois, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    let ancien = o.fichier;
    if vers > ancien {
        // Une carte dont les jours se sont ranges au mois ou elle vit (`mois_des_jours`) porte deja ses jours joues de ce
        // mois : quand ce mois n'a pas de faits a lui, elle est sa carte.
        let deja = !o.brut.saisie.faits.contains_key(&vers) && o.carte().dates().iter().any(|d| d.jour().mois_civil() == vers);
        let carte = if deja {
            o.carte().clone()
        } else {
            let vue = o.vue_ecrite(vers, catalogues)?.ok_or_else(|| {
                socle::refus!(
                    "Le contrat commencerait en {} et finirait avant : corriger sa fin. Rien n'est écrit.",
                    vers.libelle(Graphie::Accentuee)
                )
            })?;
            let mut carte = en_forme(&vue)?;
            carte.reprendre_le_cadre(o.carte());
            carte
        };
        o.fichier = vers;
        let s = &mut o.brut_mut().saisie;
        s.faits.remove(&vers);
        s.carte = carte;
    } else {
        let carte = o.carte().clone();
        let faits = carte.du_groupe(&[Groupe::Fait, Groupe::Fin]);
        o.fichier = vers;
        let s = &mut o.brut_mut().saisie;
        s.carte = carte.sans(&[Groupe::Fait, Groupe::Fin]);
        if socle::ecriture::comparable(&faits) != socle::ecriture::comparable(&Carte::default()) {
            s.faits.insert(ancien, faits);
        }
    }
    garder_les_bornes(o)
}

/// LA SEULE ECRITURE D'UN ENGAGEMENT QUI EXISTE : `o`, tel qu'il est maintenant, s'ecrit a sa place, celle du fichier de
/// son premier mois (`o.fichier`) : a la meme place s'il y est ecrit (`sa_place` : refus s'il y a change) ; sinon il
/// quitte sa place et s'ajoute au fichier de son mois, qui se cree avec ce que ce mois dit par defaut (`squelette`).
/// Son numero, sa validation, ses versions le suivent : ce qui est parti se lit par son numero (`departs`, `paies`).
/// `o` prend la place ou il est ecrit, et s'y lit tel qu'il est.
pub fn ecrire_a_sa_place(ctx: &Contexte, o: &mut Objet) -> R<()> {
    let racine = &ctx.racine;
    let (mut ici, rang) = sa_place(racine, o)?;
    if o.fichier == o.place.fichier {
        ici.engagements[rang] = (*o.brut).clone();
        poser(racine, &ici)?;
        o.place.rang = rang;
    } else {
        ici.engagements.remove(rang);
        let mut contenu = match lire_fichier(racine, o.fichier)? {
            Some(c) => c,
            None => FichierDuMois { mois: o.fichier, taux_cachet: squelette(ctx, o.fichier)?.taux_cachet, engagements: Vec::new() },
        };
        o.place = PlaceEcrite { fichier: o.fichier, rang: contenu.engagements.len() };
        contenu.engagements.push((*o.brut).clone());
        poser(racine, &ici)?;
        poser(racine, &contenu)?;
    }
    o.lu = o.brut.clone();
    Ok(())
}

/// UNE RUPTURE NE FINIT PAS UN CONTRAT AUX CACHETS OU A L'HEURE AVANT LES JOURS JOUES D'UN AUTRE MOIS : la carte `saisie`
/// de `mois` qui dit un motif de rupture et une fin, sur l'engagement `o` qui ecrit apres ce mois des jours joues
/// (`Objet::joue_apres`) posterieurs a cette fin, se refuse en les nommant, et rien n'est ecrit. Sa rupture se dit le
/// mois de ces jours, le dernier ou il est joue (`carte::la_rupture_se_dit_le_mois_de_sa_fin`). Le seul chemin qui
/// l'appelle est celui de toute carte qui change (`carte::Changements::appliquer`) : l'ecriture et l'apercu des
/// modifications en cours refusent de meme.
pub(crate) fn refuser_une_rupture_avant_des_jours_joues(ctx: &Contexte, o: &Objet, mois: Mois, saisie: &Carte) -> R<()> {
    if o.mensuel()? {
        return Ok(());
    }
    let (Some(_), Some(fin)) = (saisie.motif_rupture, saisie.fin) else { return Ok(()) };
    let Some((apres, jours)) = o.joue_apres(mois) else { return Ok(()) };
    let jours: Vec<String> = jours.iter().filter(|j| **j > fin).map(Jour::jj_mm_aaaa).collect();
    if jours.is_empty() {
        return Ok(());
    }
    let apres = apres.libelle(Graphie::Accentuee);
    Err(socle::refus!(
        "{} : la fin au {} tombe avant des jours joués en {} (le {}) : dire la rupture sur la carte de {}, ou retirer d'abord ces jours. Rien n'est écrit.",
        crate::salarie_nomme(ctx, o.carte().salarie.as_ref()),
        fin.jj_mm_aaaa(),
        apres,
        jours.join(", le "),
        apres
    ))
}

/// UN CONTRAT AU MOIS N'A QU'UN ENGAGEMENT : la carte d'un contrat paye au mois (CDI, CDD), neuve ou en saisie dans son
/// premier mois (`soi`, l'engagement qu'elle ecrit), dont le salarie a deja un autre contrat au mois commence le meme jour
/// (actif, et qui n'est pas qu'importe : `importe::refus` dit le sien) ne le refait pas, elle refuse et n'ecrit rien ;
/// cet engagement se designe et se modifie depuis sa carte. Le rang de l'identite (`identites`) ne distingue que des
/// contrats d'usage du meme jour (deux spectacles) ; deux contrats au mois du meme salarie commencent deux jours
/// differents (ils se suivent).
fn refuser_un_second_contrat_au_mois(ctx: &Contexte, stock: &Stock, e: &Carte, soi: Option<&Objet>) -> R<()> {
    if !e.mensuelle()? {
        return Ok(());
    }
    let (Some(cle), Some(debut)) = (&e.salarie, e.debut_lu()) else { return Ok(()) };
    let Some(o) = stock.contrat_au_mois_du_meme_jour(cle, debut, soi.map(|s| s.place))? else {
        return Ok(());
    };
    let nature = o.carte().nature_lue()?;
    let numero = crate::numeros::numero_dit(o.carte().numero.as_ref(), " (n° ", ")", "");
    let debut_dit = debut.jj_mm_aaaa();
    Err(socle::refus!(
        "{} : son {} commencé le {}{} a déjà son engagement ; une carte neuve ne le refait pas, il se modifie depuis sa \
         carte. Un nouveau contrat commence un autre jour. Rien n'est écrit.",
        ctx.nomme(cle),
        nature.libelle,
        debut_dit,
        numero
    ))
}

/// LA SAISIE D'UN ENGAGEMENT VALIDE ROUVERT, POSEE SUR SON MOIS : l'engagement de rang `rang` de `mois`
/// (`Stock::objet_du_mois`), remis en saisie (`etats::modifier`), prend `saisie` (`poser_sur`) ; un terme qui y change vaut a
/// partir du `jour` de ce mois quand il est dit, du 1er sinon. Refus : un engagement valide, un jour qui n'est pas un
/// jour du contrat dans ce mois, ou des bornes qui laisseraient hors du contrat un mois ou il a des jours payes ; rien
/// n'est ecrit. L'engagement vit au mois que ses dates disent, et y passe quand elles changent (`poser_a_sa_place`) : rend
/// l'ecran qui le montre et son rang (`ecran_qui_le_montre`).
pub fn poser_la_saisie(ctx: &Contexte, mois: Mois, rang: RangDansLeMois, saisie: &Carte, jour: Option<socle::date::Jour>) -> R<(Mois, RangDansLeMois)> {
    let stock = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // Le palier d'affectation de chaque jour d'un grand deplacement (`crate::proposer_les_paliers`), comme
    // `ecrire_la_carte`.
    let saisie = &crate::proposer_les_paliers(&stock, &ctx.lu.regles()?, saisie, mois)?;
    let mut o = stock.objet_du_mois(mois, rang)?.ok_or_else(|| socle::refus!("{} : pas d'engagement de rang {}", mois, rang))?;
    if o.est_valide() {
        return Err(socle::refus!("{} : l'engagement de rang {} est valide, il ne prend pas de saisie", mois, rang));
    }
    // Un mois rappele ne se rappelle qu'une fois dans le mois (`paies::refuser_un_mois_rappele_deux_fois`).
    let numero = saisie.numero.as_ref().or(o.carte().numero.as_ref());
    let avant: Vec<crate::LignePaie> = o.vue(mois, &ctx.lu.catalogues)?.into_iter().flat_map(|c| c.lignes().to_vec()).collect();
    crate::paies::refuser_un_mois_rappele_deux_fois(
        &ctx.lu,
        saisie.salarie.as_ref(),
        numero,
        mois,
        saisie.lignes(),
        &avant,
        crate::paies::PorteurDeRappels::Engagement(Some(o.place)),
    )?;
    let le = match jour {
        None => None,
        Some(j) => {
            let qui = crate::salarie_nomme(ctx, o.carte().salarie.as_ref());
            // AU PREMIER MOIS DE L'ENGAGEMENT, ses termes valent de son debut : un jour n'a rien a dater.
            if mois == o.fichier {
                return Err(socle::refus!(
                    "{} : {} est le premier mois de cet engagement, ce qu'il dit vaut depuis le début du contrat ; un jour \
                     n'y date rien. Pour que le contrat commence un autre jour, changez son début (« Début du contrat »). Rien n'est écrit.",
                    qui,
                    mois.libelle(Graphie::Accentuee)
                ));
            }
            let debut = o.carte().debut.ok_or_else(|| socle::fichiers::absent("debut"))?;
            let fin = o.carte().fin;
            if j < debut || fin.is_some_and(|f| j > f) {
                return Err(socle::refus!(
                    "{} : le contrat court du {}{} ; un changement au {} n'en est pas un jour. Rien n'est écrit.",
                    qui,
                    debut.jj_mm_aaaa(),
                    fin.map(|f| format!(" au {}", f.jj_mm_aaaa())).into_iter().collect::<String>(),
                    j.jj_mm_aaaa()
                ));
            }
            // Le premier jour du contrat dans le mois : le changement couvre tout ce que le mois en paie.
            (j > debut).then_some(j)
        }
    };
    let vers = stock.ou_vit(&o, mois, saisie);
    poser_a_sa_place(&mut o, mois, saisie, le, vers, &ctx.lu)?;
    // UN AVENANT QUI FAIT PASSER LE CONTRAT AU MOIS est un contrat paye au mois qui commence ce jour-la : il se refuse
    // quand la compagnie ne dit pas employer des permanents ce jour-la, comme une premiere carte (`engagements`).
    if !o.mensuel()? {
        if let Some((depuis, nature)) = o.au_mois_depuis()? {
            if !ctx.emploie_des_permanents_pendant(&socle::date::Periode::du_jour(depuis)) {
                return Err(socle::refus!(
                    "{} : à partir du {}, ce contrat deviendrait un contrat payé au mois ({}), et la compagnie ne dit pas \
                     qu'elle emploie des salariés au mois ce jour-là. À faire : cocher « La compagnie emploie aussi des \
                     salariés au mois » dans Configuration › Employeur, à cette date ; sinon garder sa nature. Rien n'est écrit.",
                    crate::salarie_nomme(ctx, o.carte().salarie.as_ref()),
                    depuis.jj_mm_aaaa(),
                    nature.libelle
                ));
            }
        }
    }
    ecrire_a_sa_place(ctx, &mut o)?;
    let (ecran, k, _) = Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.ecran_qui_le_montre(mois, o.place)?;
    Ok((ecran, k))
}

/// Ce que la carte ecrit pour `mois`, pose sur l'objet `o` : ce que le moteur tient seul ne se prend pas de la saisie,
/// le numero du contrat ecrit se garde.
fn poser_sur(o: &mut Objet, mois: Mois, saisie: &Carte, le: Option<Jour>, lu: &droit::contexte::LuDeLaCompagnie) -> R<()> {
    let mut saisie = en_forme(saisie)?;
    if saisie.numero.is_none() {
        saisie.numero = o.carte().numero.clone();
    }
    let vue = o.vue(mois, &lu.catalogues)?;
    // Le debut qu'un mois suivant d'un contrat d'usage deduit de son premier jour (`Objet::vue`) n'est pas une saisie.
    if mois != o.fichier && o.carte().debut.is_none() && saisie.debut.is_some() && vue.as_ref().is_some_and(|v| v.debut == saisie.debut) {
        saisie.debut = None;
    }
    let avant = o.brut.clone();
    poser_le_mois(o, mois, &saisie, le, &lu.catalogues)?;
    figer_les_metiers(&mut o.brut_mut().saisie, &avant, lu)
}

/// CE QU'UNE CARTE ECRIT, DANS LA FORME ECRITE : ni ce que le moteur tient seul ni ce qu'il deduit ; sa nature, toujours.
/// Une carte ecrite deux fois a l'identique s'ecrit donc de meme, et sa relecture ne voit aucun changement.
/// L'apercu lit chaque carte dans cette forme aussi.
pub fn en_forme(saisie: &Carte) -> R<Carte> {
    // Ce que le moteur deduit, ou tient seul.
    let mut saisie = saisie.sans(&[Groupe::Deduit, Groupe::Vue]);
    // Ses cles portees non plus : la ligne du metier cree s'ecrit dans la saisie (`Saisie::metiers_crees`) ; la place
    // est celle de l'engagement ecrit.
    saisie.metier_cree = None;
    saisie.place = None;
    if !saisie.nature_lue()?.mensuelle() && saisie.lignes.is_none() && saisie.debut.is_some() && saisie.fin.is_some() {
        // UN MOIS DU CONTRAT SANS CACHET : un contrat aux bornes dites, sans ligne, s'ecrit `lignes: []` -- la DSN porte
        // le contrat avec un versement a zero, sans bulletin.
        saisie.lignes = Some(Vec::new());
    }
    Ok(saisie)
}

/// Pose la saisie que l'ecran montre pour `mois` sur l'objet `o` : son premier mois s'il commence en `mois` ; sinon,
/// LE MOIS DE LA CARTE EST LE « A PARTIR DE » : chaque terme qu'elle dit autrement que l'engagement a la fin du mois
/// change a partir du `le` dit, du 1er du mois sinon (`dater`), et vaut jusqu'au changement suivant ; ce qu'elle dit
/// d'autre (ses lignes, ses conges, ses primes, sa rupture) est le fait du mois, qui ne s'ecrit que s'il dit autre chose
/// que ce que le mois tient seul (les jours que le planning y met). Ce que tous les mois partagent (`Groupe::Partage`)
/// va a l'engagement. Les bornes ne laissent pas hors du contrat un mois ou il a des jours payes.
fn poser_le_mois(o: &mut Objet, mois: Mois, saisie: &Carte, le: Option<Jour>, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    let fin_du_mois = mois.dernier_jour();
    let actuels = o.termes_a(&fin_du_mois);
    {
        let carte = &mut o.brut_mut().saisie.carte;
        for k in Champ::des(&[Groupe::Partage]) {
            if saisie.dit(k) || k != Champ::Numero {
                carte.prendre(saisie, k);
            }
        }
    }
    // La fin que la carte dit d'un autre mois que le sien va au mois ou le contrat finit (`Groupe::Fin`).
    let dernier = o.dernier_mois()?.filter(|d| *d != mois);
    let (reste, de_la_fin) = match &dernier {
        Some(_) => (saisie.sans(&[Groupe::Fin]), saisie.du_groupe(&[Groupe::Fin])),
        None => (saisie.clone(), Carte::default()),
    };
    if mois == o.fichier {
        let mut neuf = reste.clone();
        for k in Champ::des(&[Groupe::Partage]) {
            neuf.prendre(o.carte(), k);
        }
        neuf.reprendre_le_cadre(o.carte());
        o.brut_mut().saisie.carte = neuf;
    } else {
        let depuis = match le {
            Some(j) => j,
            None => mois.premier_jour(),
        };
        for k in Champ::des(&[Groupe::Terme]) {
            if actuels.comparable_du(k) != reste.comparable_du(k) {
                dater(o, k, mois, depuis, &reste)?;
            }
        }
        let faits = reste.du_groupe(&[Groupe::Fait, Groupe::Fin]);
        let seul = if o.mensuel()? { o.lignes_qui_reviennent(mois, catalogues)? } else { Carte { lignes: Some(o.lignes_du_planning(mois, catalogues)?), ..Carte::default() } };
        if socle::ecriture::comparable(&faits) == socle::ecriture::comparable(&seul) {
            o.brut_mut().saisie.faits.remove(&mois);
        } else {
            o.brut_mut().saisie.faits.insert(mois, faits);
        }
    }
    if let Some(d) = dernier.filter(|_| Champ::des(&[Groupe::Fin]).any(|c| de_la_fin.dit(c))) {
        poser_la_fin(o, d, &de_la_fin, catalogues)?;
    }
    garder_les_bornes(o)
}

/// LES BORNES NE LAISSENT PAS HORS DU CONTRAT UN MOIS OU IL A DES JOURS PAYES : refus, et rien n'est ecrit ; le fait d'un
/// mois hors des bornes qui n'en paie aucun s'efface.
fn garder_les_bornes(o: &mut Objet) -> R<()> {
    let mois_des_faits: Vec<Mois> = o.brut.saisie.faits.keys().copied().collect();
    for m in mois_des_faits {
        if o.dans_ses_bornes(m)? {
            continue;
        }
        if o.brut.saisie.faits.get(&m).is_some_and(|f| !f.lignes().is_empty()) {
            let bornes = match (o.carte().debut.map(|j| j.iso()), o.carte().fin.map(|j| j.iso())) {
                (Some(d), Some(f)) => format!("du {} au {}", d, f),
                (Some(d), None) => format!("du {}, sans fin", d),
                (None, Some(f)) => format!("jusqu'au {}, sans début", f),
                (None, None) => "sans début ni fin".to_string(),
            };
            return Err(socle::refus!(
                "Le contrat irait {}, et {} y porte des jours payes : un mois de paie ne tient pas un contrat \
                 qui ne le couvre pas. Rien n'est ecrit. Retirer d'abord les lignes de {}, ou garder des bornes qui le \
                 couvrent.",
                bornes,
                m.libelle(Graphie::Accentuee),
                m.libelle(Graphie::Accentuee)
            ));
        }
        o.brut_mut().saisie.faits.remove(&m);
    }
    Ok(())
}

/// LA FIN DITE SUR LA CARTE D'UN AUTRE MOIS s'ecrit au mois `dernier`, celui ou le contrat finit (`Groupe::Fin`) : au
/// premier mois s'il finit dans celui-ci, sinon parmi ses faits ; un contrat d'usage dont ce mois n'avait pas de faits
/// y garde les jours que son planning y met.
fn poser_la_fin(o: &mut Objet, dernier: Mois, de_la_fin: &Carte, catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>) -> R<()> {
    if dernier == o.fichier {
        o.brut_mut().saisie.carte.recouvrir(de_la_fin);
        return Ok(());
    }
    let mensuel = o.mensuel()?;
    let mut faits = match o.faits_de(dernier) {
        Some(f) => f.clone(),
        None if mensuel => Carte::default(),
        None => Carte { lignes: Some(o.lignes_du_planning(dernier, catalogues)?), ..Carte::default() },
    };
    faits.recouvrir(de_la_fin);
    o.brut_mut().saisie.faits.insert(dernier, faits);
    Ok(())
}

/// UN TERME CHANGE A PARTIR DU `depuis` de `mois` : ce que les avenants du mois disaient de lui s'efface (la carte du
/// mois le redit), et sa nouvelle valeur, celle que dit `saisie` (rien : il se retire), s'ecrit a ce jour, sauf si c'est
/// deja la sienne la veille. Ce qui precede et les avenants des mois d'apres restent ce qu'ils sont.
fn dater(o: &mut Objet, terme: Champ, mois: Mois, depuis: Jour, saisie: &Carte) -> R<()> {
    {
        let s = &mut o.brut_mut().saisie;
        for a in s.avenants.iter_mut().filter(|a| mois.contient(&a.depuis)) {
            a.termes.ote(terme);
            a.retires.retain(|c| *c != terme);
            if terme == Champ::Metier {
                a.retire_le_cadre = false;
            }
        }
        s.avenants.retain(|a| !a.vide());
    }
    let la_veille = depuis.avant(socle::date::Duree::jours(1))?;
    let veille = o.termes_a(&la_veille);
    if veille.comparable_du(terme) == saisie.comparable_du(terme) {
        return Ok(());
    }
    // La cle gardee `cadre` disait le cadre du metier qu'elle accompagnait : sous un autre metier, le cadre se lit de lui
    // seul, et l'avenant qui change le metier la retire (`Objet::cadre_garde`).
    let retire_le_cadre = terme == Champ::Metier && o.cadre_garde(&la_veille).is_some();
    let s = &mut o.brut_mut().saisie;
    let i = match s.avenants.iter().position(|a| a.depuis == depuis) {
        Some(i) => i,
        None => {
            s.avenants.push(Avenant { depuis, termes: Carte::default(), retires: Vec::new(), retire_le_cadre: false });
            s.avenants.sort_by_key(|a| a.depuis);
            s.avenants.iter().position(|a| a.depuis == depuis).expect("l'avenant vient d'etre pose")
        }
    };
    let a = &mut s.avenants[i];
    a.retire_le_cadre |= retire_le_cadre;
    if saisie.dit(terme) {
        a.termes.prendre(saisie, terme);
    } else {
        a.retires.push(terme);
        a.retires.sort();
    }
    Ok(())
}

impl Objet {
    /// L'engagement tel qu'une saisie gardee (`saisie`, celle d'une validation) le disait, au meme rang. Un engagement
    /// qui vit au mois de son debut (`ou_s_ecrit`) vivait alors au mois du debut que cette saisie disait ; sinon (un
    /// contrat commence avant le logiciel, ou importe), au meme fichier.
    pub fn d_apres_la_saisie(&self, saisie: &Saisie) -> Objet {
        let a_ses_dates = !self.est_importe() && crate::debut_brut(&self.brut).map(|d| d.mois_civil()) == Some(self.fichier);
        let fichier = match saisie.carte.debut_lu() {
            Some(d) if a_ses_dates => d.mois_civil(),
            _ => self.fichier,
        };
        Objet {
            fichier,
            place: self.place,
            brut: std::sync::Arc::new(Ecrit { saisie: saisie.clone(), ..Ecrit::default() }),
            lu: self.lu.clone(),
            racine: self.racine.clone(),
        }
    }
}

