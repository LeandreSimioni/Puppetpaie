//! LE SCENARIO D'UNE COMPAGNIE : ce qu'on a fait dans l'interface, geste par geste, et son rejeu sans
//! navigateur.
//!
//! UN SCENARIO EST UN DOSSIER :
//! - `gestes.jsonl` : un geste par ligne, dans l'ordre ou ils ont lieu. Les gestes :
//!   - `{"geste": "debut", "jour", "logiciel"}` : le banc commence (rien a rejouer) ;
//!   - `{"geste": "ajouter", "nom", "venue"}` : le « + » de l'accueil d'un logiciel bride (`compagnies::ajouter_venant` ;
//!     `venue` : `logiciel_precedent` quand la compagnie vient d'un logiciel precedent, absente sinon), le decor
//!     de depart ; le banc y note `compagnie`, le dossier qu'il a cree, relatif a l'installation (`fictives/ajoutee-…`),
//!     et le rejeu verifie qu'il cree le meme ;
//!   - `{"geste": "simuler"}` : le geste d'atelier qui fait d'une fictive ajoutee une fictive aux envois simules
//!     (`rendre_simulee`) -- sans lui, ses envois sont refuses et elle ne peut pas vivre sa vie ;
//!   - `{"geste": "annoncer", "annonce"}` : ce que les organismes de la fictive repondront a partir de ce jour (un taux de
//!     PAS, un taux AT/MP, un refus : `organismes_simules::annoncer`) ;
//!   - `{"geste": "jour", "jour", "veille"}` : le calendrier avance, et chaque compagnie du scenario s'ouvre ce jour-la :
//!     son horloge joue ce qui etait du (`horloge::rattraper`, comme a l'ouverture). `veille` (le banc, quand une
//!     compagnie est ouverte) : sa veille passe, et son horloge joue dans la route `ouverture` qui suit, pas ici ;
//!   - `{"geste": "etat", "cle"}` : d'anciens scenarios l'ecrivent, quand la fenetre refaisait en fond l'etat d'un mois
//!     (`CleDUnEtat`) ; il se lit et ne dit rien : chaque geste qui ecrit refait ce qui en depend, et le rejeu le rejoue ;
//!   - `{"route", "charge"}` : une route du moteur, telle que la fenetre l'a servie (la page, la veille :
//!     `interface::api::route`), avec la charge que le moteur a recue. `ecrit` (vrai par defaut) : la route a change un
//!     fichier de la compagnie -- le banc le note, et le rejeu ecarte les routes qui n'ont rien ecrit ; `ok` (vrai par
//!     defaut) : elle a reussi, et le rejeu le verifie. `pieces` : ce qu'on avait depose dans un dossier que la route lit
//!     (l'import), par cle de la charge : `{"chemin"}` (un fichier ou un dossier du scenario, nomme relativement a lui),
//!     ou `{"fichiers": {rel: empreinte}}` (ce que le banc a recopie dans `pieces/`) ; `dans_la_compagnie` pose la piece
//!     a cet endroit de la compagnie au lieu d'un dossier de travail.
//!   Chaque geste a son instant : `quand` (secondes UTC, ce que le banc ecrit), ou `heure`, a Paris (`AAAA-MM-JJ`, a 9 h,
//!   ou `AAAA-MM-JJTHH:MM[:SS]`) ; un geste `jour` sans l'un ni l'autre a lieu ce jour-la a 9 h, et tout autre geste sans
//!   date, une seconde apres celui qui le precede. Les instants ne reculent jamais. `compagnie` (le dossier relatif a
//!   l'installation) se tait quand le scenario n'en ajoute qu'une : c'est la derniere ajoutee. `n`, le rang que le banc
//!   ecrit, ne sert qu'a le relire.
//! - `pieces/` : le contenu de chaque fichier depose -- par empreinte (`pieces/<sha256>`, le banc : un PDF de bulletins,
//!   une DSN, un contrat...), ou sous le nom qu'un scenario ecrit a la main lui donne. Le scenario se rejoue ainsi sans
//!   rien d'exterieur : ni `/tmp`, ni le poste ou on l'a enregistre.
//!
//! L'ENREGISTREUR (`Enregistreur`) n'existe que dans le binaire de l'atelier (`moteur-atelier`, la feature `atelier`) :
//! `moteur-atelier interface --enregistrer <dossier> [--lectures] --jour J` (le banc, `atelier/outils/banc/`). Il garde
//! les routes dont la fiche ecrit ou engage (`routes::est_une_ecriture`) ; une lecture n'y entre qu'avec `--lectures`,
//! et sans lui elle est servie sans attendre le tour des autres. Le binaire livre n'en a pas une ligne.
//!
//! LE REJEU (`rejouer`) est dans le moteur ordinaire : les essais (`tests/outils/rejeu.rs`) et l'exemple `vie_fictive`
//! l'appellent dans leur processus. Chaque geste se rejoue a son instant, fige (`temps::figer`), les aleas en suite fixe
//! (`temps::aleas_fixes`) : deux rejeux ecrivent les memes octets. Les routes qui n'ont rien ecrit s'ecartent par defaut
//! (une lecture ne change pas la compagnie ; les garder coute le temps de les recalculer) ; `OptionsRejeu::lectures` les
//! rejoue aussi. `rejouer_et_lire` s'arrete a des jours choisis pour qu'on lise la compagnie telle qu'elle est ce
//! soir-la, puis reprend : un seul rejeu pour plusieurs dates.
//!
//! LES FICTIVES DE REFERENCE (`DOSSIER_REFERENCE`) sont des scenarios ecrits, non enregistres : leur rejeu est la preuve
//! commune, et `livrer` pose la compagnie qui en sort dans `fictives/`, ce que « Publier » livre.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use socle::date::Jour;
use socle::echec::{au_chemin, du_disque, refus, R};
use socle::fichiers::{CheminRelatif, NomDeFichier};
use socle::paris::{ecrit, InstantOuJour, Moment};
use socle::refus;

use compagnie::installation::{IdDeCompagnie, Venue};
use crate::catalogue::Route;
use crate::enveloppe::{Charge, Options, Refus, Reponse};

/// Le fichier des gestes, dans le dossier du scenario.
pub const GESTES: &str = "gestes.jsonl";
/// Le dossier des pieces deposees, par empreinte.
pub const PIECES: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("pieces");
/// La version du format.
pub const FORMAT: u64 = 1;

/// UN GESTE, une ligne de `gestes.jsonl` : une route servie a la porte (`route`, sa `charge`), ou un geste du banc
/// (`geste`). Ce qu'un geste ne porte pas ne s'ecrit pas.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geste {
    /// Le rang que le banc ecrit, pour relire le scenario.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n: Option<u64>,
    /// L'instant, en secondes UTC (le banc).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quand: Option<Moment>,
    /// L'instant a Paris, ecrit a la main ou par le banc pour qui le relit : un jour (`AAAA-MM-JJ`, a 9 h) ou une seconde
    /// (`AAAA-MM-JJTHH:MM:SS`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heure: Option<InstantOuJour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geste: Option<Genre>,
    /// La route, par son nom : un nom qu'aucune route ne porte se rejoue comme le moteur le refuse.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// Le nom de la compagnie que le « + » ajoute (`ajouter`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nom: Option<String>,
    /// D'ou vient la compagnie ajoutee (`ajouter`, qui l'exige).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub venue: Option<Venue>,
    /// La compagnie, ecrite par son dossier relatif a l'installation ; absente, la derniere ajoutee.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "compagnie::installation::en_dossier")]
    pub compagnie: Option<IdDeCompagnie>,
    /// L'etat qu'un ancien scenario dit refait en fond (`etat`) : il se lit et ne dit rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cle: Option<CleDUnEtat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charge: Option<Charge>,
    /// Ce qu'on avait depose dans un dossier que la route lit, par cle de la charge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pieces: Option<BTreeMap<CleDeDepot, Piece>>,
    /// La route a-t-elle change un fichier de la compagnie ? Absent : oui.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ecrit: Option<bool>,
    /// A-t-elle reussi (une route, un etat) ? Absent : oui.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    /// La phrase de son refus, pour qui relit le scenario (le rejeu ne compare que `ok`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refus: Option<String>,
    /// Le jour (`debut`, `jour`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jour: Option<Jour>,
    /// La version du logiciel qui a commence le banc (`debut`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logiciel: Option<String>,
    /// Le format du scenario (`debut`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<u64>,
    /// Ce que les organismes de la fictive repondront (`annoncer`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annonce: Option<envois::organismes_simules::Annonce>,
    /// La compagnie ouverte a passe sa veille ce jour-la (`jour`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub veille: Option<bool>,
    /// Ce qu'est le geste, pour qui lit le scenario.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quoi: Option<String>,
}

/// LES GESTES DU BANC, qui ne sont pas des routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Debut,
    Ajouter,
    Simuler,
    Annoncer,
    Jour,
    Etat,
}

/// LA CLE D'UN ETAT QUE LA FENETRE REFAISAIT EN FOND, telle que d'anciens scenarios l'ecrivent (`etat`) : un mois
/// (AAAA-MM), `ouverture` ou `tableau`. Elle se lit et ne dit rien : la fenetre ne refait plus rien en fond.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(untagged, expecting = "le mois de l'état (AAAA-MM), « ouverture » ou « tableau »")]
pub enum CleDUnEtat {
    Nommee(NomDUnEtat),
    Mois(socle::mois::Mois),
}

/// Un etat refait en fond qui n'etait pas un mois (`CleDUnEtat`).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NomDUnEtat {
    Ouverture,
    Tableau,
}

impl Geste {
    /// Le geste du banc `genre`, sans rien d'autre.
    pub fn du_banc(genre: Genre) -> Geste {
        Geste { geste: Some(genre), ..Geste::default() }
    }

    /// Le geste a-t-il ecrit (absent : oui) ?
    fn a_ecrit(&self) -> bool {
        self.ecrit != Some(false)
    }

    /// A-t-il reussi (absent : oui) ?
    fn a_reussi(&self) -> bool {
        self.ok != Some(false)
    }
}

socle::noms_fermes! {
    /// LA CLE D'UNE CHARGE QUI NOMME CE QUE LA ROUTE LIT HORS DU MOTEUR (une boite aux lettres d'import, un export d'un
    /// autre logiciel) : ce qu'elle nomme entre dans le scenario, sous cette cle.
    CleDeDepot, "Clé de dépôt" {
        Dossier = "dossier",
        Export = "export",
        Fichier = "fichier",
        Chemin = "chemin",
    }
}

/// UNE PIECE DEPOSEE : un fichier ou un dossier du scenario (`chemin`, relatif a lui), ou ce que le banc a recopie dans
/// `pieces/` (`fichiers` : chaque fichier de la piece -> empreinte ; `nom` le nom d'un fichier seul). `dans_la_compagnie`
/// la pose a cet endroit de la compagnie au lieu d'un dossier de travail. Un scenario s'ecrit a la main ou sur un autre
/// systeme : ses chemins et son nom se lisent comme un chemin ecrit ailleurs (`CheminRelatif::ecrit_ailleurs`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "socle::fichiers::ecrit_ailleurs::chemin_facultatif")]
    pub chemin: Option<CheminRelatif>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fichier: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "socle::fichiers::ecrit_ailleurs::nom_facultatif")]
    pub nom: Option<NomDeFichier>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "socle::fichiers::ecrit_ailleurs::chemin_facultatif")]
    pub dans_la_compagnie: Option<CheminRelatif>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fichiers: Option<BTreeMap<FichierDeLaPiece, socle::fichiers::Empreinte>>,
}

/// UN FICHIER D'UNE PIECE DEPOSEE, relatif a elle : la piece elle-meme, quand elle est un fichier seul (ecrite `.`), ou un
/// chemin sous le dossier qu'elle est.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum FichierDeLaPiece {
    Elle,
    Sous(CheminRelatif),
}

/// L'ecriture de la piece elle-meme.
const LA_PIECE: &str = ".";

impl FichierDeLaPiece {
    /// Ou il se pose, la piece posee en `piece`.
    fn dans(&self, piece: &Path) -> PathBuf {
        match self {
            FichierDeLaPiece::Elle => piece.to_path_buf(),
            FichierDeLaPiece::Sous(c) => c.dans(piece),
        }
    }
}

impl TryFrom<String> for FichierDeLaPiece {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<FichierDeLaPiece> {
        if s == LA_PIECE {
            return Ok(FichierDeLaPiece::Elle);
        }
        CheminRelatif::ecrit_ailleurs(&s).map(FichierDeLaPiece::Sous)
    }
}

impl From<FichierDeLaPiece> for String {
    fn from(f: FichierDeLaPiece) -> String {
        match f {
            FichierDeLaPiece::Elle => LA_PIECE.to_string(),
            FichierDeLaPiece::Sous(c) => c.into(),
        }
    }
}

/// Ce que rend `horloge-rattraper`, pour le rejeu : les pas joues, une phrase chacun.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasDeLHorloge {
    phrases: Vec<String>,
}

/// Ce que rend `ouverture`, pour le rejeu : ce que l'horloge de la fictive a joue, une phrase par pas.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HorlogeDeLOuverture {
    horloge: Vec<String>,
}


/// Les routes qui lisent `import/` de la compagnie (`crate::import::boite_d_import`) : la piece du scenario, sous la cle `dossier`.
#[cfg(feature = "atelier")]
fn lit_la_boite_aux_lettres(route: Route) -> bool {
    route == Route::Importer || route.nom().starts_with("importation")
}

/// LE MARQUEUR D'UNE FICTIVE AUX ENVOIS SIMULES, pose sur une fictive ajoutee (le geste `simuler`) : `copie_de` dit
/// « compagnie fictive … » (`compagnies::est_fictive`) sans la marque `ajoutee` -- ses envois sont joues
/// (`bridage::branchement`) et son horloge joue ce qui etait du (`horloge`). Le nom (« … sur le banc
/// d'essai ») n'est celui d'aucune fictive livree : la livraison des fictives (`compagnie::maj`) ne la prend jamais pour une
/// des siennes. Refuse hors d'une fictive ajoutee.
pub fn rendre_simulee(racine: &Path) -> R<()> {
    if !compagnie::installation::est_ajoutee(racine)? {
        return Err(au_chemin("Ce dossier n'est pas une compagnie ajoutée par le « + » : rien à changer.", racine));
    }
    let nom = racine.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| au_chemin("Un dossier est attendu.", racine))?;
    let marqueur = compagnie::installation::Marqueur {
        copie_de: format!("{} {} sur le banc d'essai", compagnie::installation::MARQUE_FICTIVE, nom),
        fictive: None,
        ajoutee: None,
        quand: Some(socle::temps::secondes().a_la_seconde()),
        quoi: "Une compagnie ajoutee par le « + », devenue fictive aux envois SIMULES sur le banc d'essai de l'atelier (scenario.rs, geste `simuler`) : ses DPAE, DSN et courriels sont joues, rien ne part.".to_string(),
    };
    socle::ecriture::ecrire_json(&racine.join(compagnie::installation::MARQUEUR), &marqueur, 2)
}

/// L'heure lisible d'un instant, a Paris.
fn heure(t: Moment) -> String {
    ecrit::seconde::texte(t)
}

/// L'instant que dit l'heure d'un geste ; un jour seul, a 9 h.
fn instant_de_l_heure(h: InstantOuJour) -> Option<Moment> {
    match h {
        InstantOuJour::Instant(m) => Some(m),
        InstantOuJour::Jour(j) => Moment::a_paris(j, const { socle::paris::HeureDuJour::a(9, 0) }),
    }
}

/// Les fichiers d'un dossier, relatifs a lui, dans l'ordre des noms ; un chemin se lit comme l'ecrit son systeme
/// (`CheminRelatif::ecrit_ailleurs`).
fn fichiers_de(dossier: &Path) -> R<Vec<(CheminRelatif, PathBuf)>> {
    fn parcourir(base: &Path, d: &Path, out: &mut Vec<(CheminRelatif, PathBuf)>) -> R<()> {
        for e in std::fs::read_dir(d).map_err(|e| du_disque(d, &e))? {
            let p = e.map_err(|e| du_disque(d, &e))?.path();
            if p.is_dir() {
                parcourir(base, &p, out)?;
            } else {
                let r = p.strip_prefix(base).map_err(|e| du_disque(&p, &e))?;
                out.push((CheminRelatif::ecrit_ailleurs(&r.to_string_lossy())?, p.clone()));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    parcourir(dossier, dossier, &mut out)?;
    out.sort();
    Ok(out)
}

// ------------------------------------------------------------------ le rejeu

/// Ce qu'on demande au rejeu.
#[derive(Debug, Clone)]
pub struct OptionsRejeu {
    /// Rejouer aussi les routes qui n'avaient rien ecrit.
    pub lectures: bool,
    /// Jouer jusqu'a la fin de ce jour (a Paris) ; des gestes d'apres, seule la saisie s'ecrit (`saisie_d_un_geste`).
    pub jusqu_au: Option<Jour>,
}

impl OptionsRejeu {
    /// Le rejeu entier, des seules routes qui ont ecrit.
    pub fn entier() -> OptionsRejeu {
        OptionsRejeu { lectures: false, jusqu_au: None }
    }
}

/// Ce que le rejeu a fait.
#[derive(Debug, Clone)]
pub struct Rejeu {
    /// Les compagnies rejouees, dans l'ordre de leur « + » : (dossier relatif a l'installation, racine).
    pub compagnies: Vec<(IdDeCompagnie, PathBuf)>,
    pub routes_rejouees: usize,
    pub lectures_ecartees: usize,
    /// Les gestes sur une compagnie que le scenario n'a pas ajoutee (une fictive livree ouverte pour voir) : ecartes.
    pub autres_compagnies: usize,
    /// Les gestes d'apres le jour dit (`OptionsRejeu::jusqu_au`) qui ne sont pas une saisie : laisses a l'horloge ou a la personne.
    pub laisses: usize,
    /// Ce que l'horloge des fictives a joue pendant le rejeu, en phrases, precedees de l'heure du geste.
    pub horloge: Vec<String>,
    /// L'instant du dernier geste rejoue (secondes UTC) : le jour ou l'on lit la compagnie qui en sort.
    pub fin: Option<Moment>,
    /// Ce qui ne s'est pas passe comme a l'enregistrement : une route reussie qui refuse au rejeu, ou l'inverse.
    pub ecarts: Vec<String>,
    /// Chaque geste joue, dans l'ordre, avec sa duree (le plafond de temps d'un geste, `moteur/tests/rejeu.rs`).
    pub gestes: Vec<GesteRejoue>,
}

/// UN GESTE JOUE PAR LE REJEU ET CE QU'IL A PRIS : son numero dans le scenario, sa route (ou son genre), sa duree, et,
/// pour une route, les compteurs de son geste (`socle::compteurs`) ; l'horloge et un etat garde en ouvrent plusieurs.
#[derive(Debug, Clone)]
pub struct GesteRejoue {
    pub n: usize,
    pub quoi: CeQueJoueLeGeste,
    pub duree: std::time::Duration,
    pub compteurs: Option<socle::compteurs::Compteurs>,
}

/// LE TEMPS D'UNE SORTE DE GESTE AU REJEU (`Rejeu::chronometre`) : sa route (ou son genre), combien de fois le rejeu
/// l'a jouee, son temps en tout et son geste le plus long.
#[derive(Debug, Clone)]
pub struct TempsDUneSorte {
    pub quoi: String,
    pub nombre: usize,
    pub total: std::time::Duration,
    pub plus_long: std::time::Duration,
}

impl Rejeu {
    /// LE CHRONOMETRE DU REJEU : le temps de chaque sorte de geste, de la plus couteuse a la moins couteuse. C'est la
    /// mesure d'un lot (`docs/ARCHITECTURE.md`, « On ne calcule que ce qu'on montre ») : le rejeu la dit a chaque fois.
    pub fn chronometre(&self) -> Vec<TempsDUneSorte> {
        let mut par: std::collections::BTreeMap<String, TempsDUneSorte> = std::collections::BTreeMap::new();
        for g in &self.gestes {
            let quoi = g.quoi.to_string();
            let t = par.entry(quoi.clone()).or_insert(TempsDUneSorte { quoi, nombre: 0, total: std::time::Duration::ZERO, plus_long: std::time::Duration::ZERO });
            t.nombre += 1;
            t.total += g.duree;
            t.plus_long = t.plus_long.max(g.duree);
        }
        let mut v: Vec<TempsDUneSorte> = par.into_values().collect();
        v.sort_by(|a, b| b.total.cmp(&a.total));
        v
    }

    /// Le temps de tous les gestes joues.
    pub fn temps_des_gestes(&self) -> std::time::Duration {
        self.gestes.iter().map(|g| g.duree).sum()
    }
}

/// CE QUE JOUE UN GESTE DU SCENARIO : un geste du banc (`Genre`), une route, ou un nom qui n'est celui d'aucune route
/// (une route d'avant, retiree), que le rejeu joue comme le moteur le refuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CeQueJoueLeGeste {
    DuBanc(Genre),
    Route(Route),
    RouteInconnue(String),
}

impl CeQueJoueLeGeste {
    /// La route qu'il joue, s'il en joue une qui existe.
    fn route(&self) -> Option<Route> {
        match self {
            CeQueJoueLeGeste::Route(r) => Some(*r),
            CeQueJoueLeGeste::DuBanc(_) | CeQueJoueLeGeste::RouteInconnue(_) => None,
        }
    }
}

impl std::fmt::Display for CeQueJoueLeGeste {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CeQueJoueLeGeste::DuBanc(g) => write!(f, "{:?}", g),
            CeQueJoueLeGeste::Route(r) => f.write_str(r.nom()),
            CeQueJoueLeGeste::RouteInconnue(nom) => f.write_str(nom),
        }
    }
}

/// Les gestes d'un scenario, lus tels qu'ils sont ecrits.
pub fn lire(scenario: &Path) -> R<Vec<Geste>> {
    let f = scenario.join(GESTES);
    let texte = socle::fichiers::texte(&f).map_err(|e| du_disque(&f, &e))?;
    texte
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| socle::forme::lire_texte(l, "Un geste du scenario ne se lit pas.").map_err(|e| au_chemin(format!("Ligne {} : {}", i + 1, e.phrase), &f)))
        .collect()
}

/// L'instant qu'un geste ecrit : `quand`, sinon `heure` a Paris (`AAAA-MM-JJ` a 9 h, `AAAA-MM-JJTHH:MM[:SS]`), sinon le
/// jour d'un geste `jour`, a 9 h. `None` : le geste n'en ecrit pas.
fn instant_ecrit(g: &Geste) -> R<Option<Moment>> {
    if let Some(t) = g.quand {
        return Ok(Some(t));
    }
    let h = match (g.heure, g.geste) {
        (Some(h), _) => h,
        (None, Some(Genre::Jour)) => InstantOuJour::Jour(g.jour.ok_or_else(|| refus("Un geste qui change de jour ne dit pas lequel."))?),
        _ => return Ok(None),
    };
    Ok(Some(instant_de_l_heure(h).ok_or_else(|| refus(socle::date::HORS_CALENDRIER))?))
}

/// L'instant d'une seconde apres `t`.
fn seconde_apres(t: Moment) -> R<Moment> {
    t.plus_duree(std::time::Duration::from_secs(1)).ok_or_else(|| refus(socle::date::HORS_CALENDRIER))
}

/// Les instants de chaque geste, dans l'ordre du fichier : celui qu'il ecrit, ou une seconde apres le precedent. Un
/// instant ecrit qui recule refuse le scenario ; un instant egal au precedent passe une seconde apres lui (deux gestes ne
/// partagent jamais un instant : chacun tire ses aleas depuis le sien).
fn instants(gestes: &[Geste]) -> R<Vec<Moment>> {
    let mut out: Vec<Moment> = Vec::with_capacity(gestes.len());
    let mut ecrit_avant: Option<Moment> = None;
    for (i, g) in gestes.iter().enumerate() {
        let geste = |m: String| refus!("geste {} : {}", i + 1, m);
        let precedent = out.last().copied();
        let t = match instant_ecrit(g).map_err(|e| e.reformuler(|p| format!("geste {} : {}", i + 1, p)))? {
            Some(t) => {
                if ecrit_avant.is_some_and(|a| t < a) {
                    return Err(geste(format!("{} vient avant le geste qui le precede : les gestes vont dans l'ordre du temps", heure(t))));
                }
                ecrit_avant = Some(t);
                match precedent {
                    Some(p) if t <= p => seconde_apres(p)?,
                    _ => t,
                }
            }
            None => seconde_apres(precedent.ok_or_else(|| geste("le premier geste ne dit pas quand il a lieu".to_string()))?)?,
        };
        out.push(t);
    }
    Ok(out)
}

/// Le contenu d'une piece : `chemin` (relatif au scenario) ou l'empreinte `sha` (dans `pieces/`).
fn source_de_piece(scenario: &Path, sha: &socle::fichiers::Empreinte) -> PathBuf {
    scenario.join(PIECES).join(sha.texte())
}

/// Pose, avant la route, ce qu'on avait depose : un dossier de la compagnie se remet tel qu'il etait ; un dossier
/// hors d'elle se recree dans `travail/<rang>/<cle>` et la charge le nomme. Rend la charge a donner au moteur.
fn poser_les_pieces(scenario: &Path, racine: &Path, travail: &Path, rang: usize, geste: &Geste) -> R<Charge> {
    let mut charge = geste.charge.clone().ok_or_else(|| refus!("Geste {} : une route sans charge, même vide pour une route qui ne prend rien.", rang))?;
    let Some(pieces) = &geste.pieces else { return Ok(charge) };
    for (cle, p) in pieces {
        // Les fichiers de la piece : (relatif a la piece, source).
        let fichiers: Vec<(FichierDeLaPiece, PathBuf)> = match (&p.chemin, &p.fichiers) {
            (Some(c), _) => {
                let source = c.dans(scenario);
                if source.is_dir() {
                    fichiers_de(&source)?.into_iter().map(|(r, s)| (FichierDeLaPiece::Sous(r), s)).collect()
                } else if source.is_file() {
                    vec![(FichierDeLaPiece::Elle, source)]
                } else {
                    return Err(au_chemin(format!("Pièce {} : elle n'existe pas dans le scénario.", cle), &source));
                }
            }
            (None, Some(f)) => f.iter().map(|(rel, sha)| (rel.clone(), source_de_piece(scenario, sha))).collect(),
            (None, None) => return Err(refus!("Pièce {} : elle ne dit ni son chemin ni ses fichiers.", cle)),
        };
        let nom = p.nom.clone().or_else(|| p.chemin.as_ref().map(|c| c.nom()));
        let est_fichier = p.fichier == Some(true) || (fichiers.len() == 1 && fichiers[0].0 == FichierDeLaPiece::Elle);
        let dans = p.dans_la_compagnie.as_ref();
        let cible = match dans {
            Some(rel) => rel.dans(racine),
            None => travail.join(rang.to_string()).join(cle.nom()),
        };
        if est_fichier {
            let (_, source) = fichiers.first().ok_or_else(|| refus("piece sans contenu"))?;
            let dest = match (dans, &nom) {
                (Some(_), _) => cible.clone(),
                (None, Some(n)) => cible.join(n),
                (None, None) => return Err(refus!("piece {} : un fichier sans nom", cle)),
            };
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d).map_err(|e| du_disque(d, &e))?;
            }
            std::fs::copy(source, &dest).map_err(|e| du_disque(source, &e))?;
            if dans.is_none() {
                charge.poser_texte(cle.nom(), dest.display().to_string());
            }
            continue;
        }
        socle::fichiers::effacer(&cible)?;
        std::fs::create_dir_all(&cible).map_err(|e| du_disque(&cible, &e))?;
        for (rel, source) in &fichiers {
            let dest = rel.dans(&cible);
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d).map_err(|e| du_disque(d, &e))?;
            }
            std::fs::copy(source, &dest).map_err(|e| du_disque(source, &e))?;
        }
        if dans.is_none() {
            charge.poser_texte(cle.nom(), cible.display().to_string());
        }
    }
    Ok(charge)
}

/// REJOUE le scenario `scenario` dans l'installation `inst` (un dossier vide, ou qui ne porte pas encore les compagnies
/// du scenario) : le decor du « + », chaque geste a son instant, et rien d'autre. Le temps du moteur est simule le temps
/// du rejeu, puis rendu a la montre. `travail` recoit les dossiers deposes hors de la compagnie.
pub fn rejouer(scenario: &Path, inst: &Path, options: &OptionsRejeu) -> R<Rejeu> {
    rejouer_et_lire(scenario, inst, options, &[], &mut |_, _| {})
}

/// `rejouer`, qui s'arrete le soir de chacun des jours `arrets` (dans l'ordre) -- apres le dernier geste de ce jour-la,
/// avant le premier du lendemain -- pour que `lire` regarde la compagnie telle qu'elle est (le jour, et ce que le rejeu a
/// fait jusque-la), puis reprend. Un jour d'arret apres le dernier geste se lit a la fin. Le temps du moteur reste
/// celui du dernier geste joue : `lire` lit comme un poste, par une route ou les fichiers, a la date qu'il dit.
pub fn rejouer_et_lire(scenario: &Path, inst: &Path, options: &OptionsRejeu, arrets: &[Jour], lire_au: &mut dyn FnMut(Jour, &Rejeu)) -> R<Rejeu> {
    let gestes = lire(scenario)?;
    let instants = instants(&gestes)?;
    std::fs::create_dir_all(inst).map_err(|e| du_disque(inst, &e))?;
    // L'INSTALLATION DU REJEU, BRIDEE EN TOUTES LETTRES (le geste de l'accueil, `bridage.rs`) : comme celle du banc, et le
    // moteur ne lit qu'elle (`compagnies::base`) -- rien du depot ni du poste ou l'on rejoue.
    compagnie::bridage::brider(inst)?;
    let inst = socle::fichiers::resolu(inst).map_err(|e| du_disque(inst, &e))?;
    let travail = inst.join("pieces-deposees");
    socle::temps::liberer();
    socle::temps::aleas_fixes();
    compagnie::installation::poser_l_installation_du_rejeu(Some(inst.clone()));
    let rendu = rejouer_les_gestes(scenario, &inst, &travail, &gestes, &instants, options, arrets, lire_au);
    compagnie::installation::poser_l_installation_du_rejeu(None);
    socle::temps::liberer();
    rendu
}

/// LA TRADUCTION D'UN GESTE AU MOMENT DE SON REJEU (l'atelier seulement : `moteur-atelier convertir-adresses`) : sur la
/// racine de sa compagnie telle qu'elle est juste avant lui, et son rang dans le scenario, le geste a jouer a sa place ;
/// `None` : lui-meme.
#[cfg(feature = "atelier")]
pub type Traduire = dyn FnMut(&Path, usize, &Geste) -> R<Option<Geste>>;

#[cfg(feature = "atelier")]
thread_local! {
    static TRADUIRE: std::cell::RefCell<Option<Box<Traduire>>> = const { std::cell::RefCell::new(None) };
}

/// `rejouer`, chaque route passee d'abord par `traduire`, qui dit le geste a jouer a sa place (`Traduire`).
#[cfg(feature = "atelier")]
pub fn rejouer_en_traduisant(scenario: &Path, inst: &Path, options: &OptionsRejeu, traduire: Box<Traduire>) -> R<Rejeu> {
    TRADUIRE.with(|t| *t.borrow_mut() = Some(traduire));
    let r = rejouer(scenario, inst, options);
    TRADUIRE.with(|t| *t.borrow_mut() = None);
    r
}

/// La racine du rejeu de la compagnie `c` ; sans nom, la derniere ajoutee.
fn racine_nommee(racines: &std::collections::HashMap<IdDeCompagnie, PathBuf>, derniere: &Option<PathBuf>, c: Option<&IdDeCompagnie>) -> Option<PathBuf> {
    match c {
        Some(c) => racines.get(c).cloned(),
        None => derniere.clone(),
    }
}

/// Le jour a Paris d'un instant.
fn jour_de(t: Moment) -> Jour {
    t.a_la_seconde().jour_de_paris()
}

fn rejouer_les_gestes(
    scenario: &Path,
    inst: &Path,
    travail: &Path,
    gestes: &[Geste],
    instants: &[Moment],
    options: &OptionsRejeu,
    arrets: &[Jour],
    lire_au: &mut dyn FnMut(Jour, &Rejeu),
) -> R<Rejeu> {
    // Avant le premier geste : rien de rejoue.
    let mut r = Rejeu {
        compagnies: Vec::new(),
        routes_rejouees: 0,
        lectures_ecartees: 0,
        autres_compagnies: 0,
        laisses: 0,
        horloge: Vec::new(),
        fin: None,
        ecarts: Vec::new(),
        gestes: Vec::new(),
    };
    let mut arrets = arrets.iter().copied().peekable();
    // LA LECTURE D'UN SOIR, avant le premier geste du lendemain. Ce qu'elle tire d'aleas ne change rien : chaque geste
    // repart des siens a son instant (`temps::figer`).
    let mut lire_les_soirs = |avant: Jour, r: &Rejeu| {
        while let Some(j) = arrets.next_if(|j| *j < avant) {
            lire_au(j, r);
        }
    };
    // Le dossier enregistre -> la racine du rejeu ; un geste qui ne nomme pas sa compagnie vise la derniere ajoutee.
    let mut racines: std::collections::HashMap<IdDeCompagnie, PathBuf> = std::collections::HashMap::new();
    let mut derniere: Option<PathBuf> = None;
    for (i, (g, &t)) in gestes.iter().zip(instants).enumerate() {
        let n = match g.n {
            Some(n) => n as usize,
            None => i + 1,
        };
        // APRES LE JOUR DIT, la saisie seule, ce jour-la (a 9 h, ou a la suite du dernier geste joue) : la carte s'ecrit,
        // le reste est a l'horloge ou a la personne.
        let (g, t) = match options.jusqu_au.filter(|j| jour_de(t) > *j) {
            None => (g.clone(), t),
            Some(j) => match saisie_d_un_geste(g) {
                Some(s) => {
                    let neuf_heures = Moment::a_paris(j, const { socle::paris::HeureDuJour::a(9, 0) }).ok_or_else(|| refus(socle::date::HORS_CALENDRIER))?;
                    (s, match r.fin {
                        Some(f) => {
                            let apres = seconde_apres(f)?;
                            if apres > neuf_heures { apres } else { neuf_heures }
                        }
                        None => neuf_heures,
                    })
                }
                None => {
                    r.laisses += 1;
                    continue;
                }
            },
        };
        let g = &g;
        let jour = jour_de(t);
        lire_les_soirs(jour, &r);
        socle::temps::figer(t);
        r.fin = Some(t);
        let compagnie = g.compagnie.as_ref();
        let quoi = match (g.geste, g.route.as_deref()) {
            (Some(genre), _) => CeQueJoueLeGeste::DuBanc(genre),
            // Un nom qui n'est celui d'aucune route (une route d'avant, retiree) se rejoue comme le moteur le refuse.
            (None, Some(nom)) => match Route::lire(nom) {
                Some(route) => CeQueJoueLeGeste::Route(route),
                None => CeQueJoueLeGeste::RouteInconnue(nom.to_string()),
            },
            (None, None) => return Err(refus!("Geste {} : il ne dit ni son geste ni sa route.", n)),
        };
        let debut = std::time::Instant::now();
        let mut compteurs = None;
        match &quoi {
            CeQueJoueLeGeste::DuBanc(Genre::Ajouter) => {
                let nom = g.nom.as_deref().ok_or_else(|| refus!("Geste {} : une compagnie s'ajoute avec son nom.", n))?;
                let venue = g.venue.ok_or_else(|| refus!("Geste {} : une compagnie s'ajoute avec sa venue (« neuve » ou « logiciel_precedent »).", n))?;
                let c = crate::accueil::ajouter_venant(inst, nom, venue).map_err(|m| m.reformuler(|p| format!("geste {} : « + » refuse : {}", n, p)))?;
                let id = IdDeCompagnie::de_la_racine(inst, &c.racine).map_err(|m| m.reformuler(|p| format!("geste {} : {}", n, p)))?;
                let nomme = match compagnie {
                    Some(c) if *c != id => {
                        r.ecarts.push(format!("geste {} : le « + » a cree {} (enregistre : {})", n, id.dossier(), c.dossier()));
                        c.clone()
                    }
                    Some(_) | None => id,
                };
                racines.insert(nomme.clone(), c.racine.clone());
                derniere = Some(c.racine.clone());
                r.compagnies.push((nomme, c.racine));
            }
            CeQueJoueLeGeste::DuBanc(Genre::Simuler) => {
                let racine = racine_nommee(&racines, &derniere, compagnie).ok_or_else(|| refus!("Geste {} : on ne simule qu'une compagnie que le scénario a ajoutée.", n))?;
                rendre_simulee(&racine).map_err(|m| m.reformuler(|p| format!("geste {} : {}", n, p)))?;
            }
            CeQueJoueLeGeste::DuBanc(Genre::Annoncer) => {
                let racine = racine_nommee(&racines, &derniere, compagnie).ok_or_else(|| refus!("Geste {} : on n'annonce qu'à une compagnie que le scénario a ajoutée.", n))?;
                let annonce = g.annonce.as_ref().ok_or_else(|| refus!("Geste {} : une annonce sans ce qu'elle annonce.", n))?;
                let b = compagnie::bridage::branchement(&racine).map_err(|m| m.reformuler(|p| format!("geste {} : {}", n, p)))?;
                envois::organismes_simules::annoncer(&racine, b, annonce).map_err(|e| e.reformuler(|p| format!("geste {} : {}", n, p)))?;
            }
            // L'etat qu'un ancien scenario dit refait en fond : chaque geste qui ecrit refait ce qui en depend, et ce geste
            // l'a deja fait au rejeu.
            CeQueJoueLeGeste::DuBanc(Genre::Etat) => {}
            // Au banc, la compagnie ouverte joue son horloge dans sa veille, la route `ouverture` qui suit (`veille`) : le
            // jour ne la joue pas une fois de plus, ce qu'un pas refuse se rejouant a chaque passage.
            CeQueJoueLeGeste::DuBanc(Genre::Jour) if g.veille == Some(true) => {}
            CeQueJoueLeGeste::DuBanc(Genre::Jour) => {
                for (_, racine) in &r.compagnies {
                    match crate::horloge::rattraper(racine, Some(jour), true) {
                        Ok(fait) => r.horloge.extend(fait.iter().map(|p| format!("{} {}", heure(t), p))),
                        Err(e) => r.ecarts.push(format!("geste {} ({}) : l'horloge refuse : {}", n, heure(t), e.phrase)),
                    }
                }
            }
            CeQueJoueLeGeste::DuBanc(Genre::Debut) => {}
            CeQueJoueLeGeste::Route(_) | CeQueJoueLeGeste::RouteInconnue(_) => {
                let (route, nom) = (quoi.route(), quoi.to_string());
                let Some(racine) = racine_nommee(&racines, &derniere, compagnie) else {
                    r.autres_compagnies += 1;
                    continue;
                };
                if !g.a_ecrit() && !options.lectures {
                    r.lectures_ecartees += 1;
                    continue;
                }
                #[cfg(feature = "atelier")]
                let traduit = TRADUIRE.with(|f| match f.borrow_mut().as_mut() {
                    Some(traduire) => traduire(&racine, i, g),
                    None => Ok(None),
                })?;
                #[cfg(feature = "atelier")]
                let g = traduit.as_ref().unwrap_or(g);
                let charge = poser_les_pieces(scenario, &racine, travail, n, g)?;
                let rep = match route {
                    Some(route) => {
                        let rep = crate::dans_la_fenetre(&Options::de_la_compagnie(&racine), route, &charge);
                        compteurs = Some(socle::compteurs::du_dernier_geste());
                        rep
                    }
                    None => Reponse::refusee(Refus::de(None, crate::enveloppe::route_inconnue(&nom))),
                };
                r.routes_rejouees += 1;
                let ok = rep.est_rendue();
                // Ce que l'horloge de la fictive a joue (la route `horloge-rattraper`, ou la veille par `ouverture`), date du geste.
                // Ces deux routes seules font jouer l'horloge ; une autre n'en dit rien, un refus non plus.
                let jouees: Vec<String> = match (route, ok) {
                    (Some(Route::HorlogeRattraper), true) => rep.lire_cles::<PasDeLHorloge>(&["phrases"]).map_err(|e| refus(e.phrase))?.phrases,
                    (Some(Route::Ouverture), true) => rep.lire_cles::<HorlogeDeLOuverture>(&["horloge"]).map_err(|e| refus(e.phrase))?.horloge,
                    (Some(_) | None, _) => Vec::new(),
                };
                r.horloge.extend(jouees.into_iter().map(|p| format!("{} {}", heure(t), p)));
                let attendu = g.a_reussi();
                if ok != attendu {
                    let refus: String = rep.refus().map(|e| format!(" : {}", e.phrase)).into_iter().collect();
                    r.ecarts.push(format!(
                        "geste {} ({} {}) : {} au rejeu, {} a l'enregistrement{}",
                        n,
                        heure(t),
                        nom,
                        if ok { "reussit" } else { "refuse" },
                        if attendu { "reussi" } else { "refuse" },
                        refus
                    ));
                }
            }
        }
        r.gestes.push(GesteRejoue { n, quoi, duree: debut.elapsed(), compteurs });
    }
    for j in arrets {
        lire_au(j, &r);
    }
    Ok(r)
}

/// CE QUI SE SAISIT D'UN GESTE : une case d'une carte (`enregistrer-saisie`), une fiche (`enregistrer-fiche`), reussies
/// a l'enregistrement. Tout autre geste valide, envoie, depose, coche ou avance le calendrier : `None`.
fn saisie_d_un_geste(g: &Geste) -> Option<Geste> {
    if !matches!(g.route.as_deref().and_then(Route::lire)?, Route::EnregistrerSaisie | Route::EnregistrerFiche) {
        return None;
    }
    if !g.a_reussi() || !g.a_ecrit() {
        return None;
    }
    Some(Geste { quand: None, heure: None, ..g.clone() })
}

// ------------------------------------------------------------------ elaguer, verifier, la ligne de commande

/// ELAGUER un scenario pour le figer (phase 4) : `vers` recoit les memes gestes sans les routes qui n'ont rien ecrit (le
/// rejeu les ecarte deja), et les seules pieces que les gestes gardes nomment. Rend (gestes gardes, lectures otees).
pub fn elaguer(scenario: &Path, vers: &Path) -> R<(usize, usize)> {
    let gestes = lire(scenario)?;
    std::fs::create_dir_all(vers.join(PIECES)).map_err(|e| du_disque(vers, &e))?;
    let copier = |rel: &CheminRelatif| -> R<()> {
        let dest = rel.dans(vers);
        if let Some(d) = dest.parent() {
            std::fs::create_dir_all(d).map_err(|e| du_disque(d, &e))?;
        }
        let source = rel.dans(scenario);
        std::fs::copy(&source, &dest).map(|_| ()).map_err(|e| du_disque(&source, &e))
    };
    let (mut gardes, mut otees) = (Vec::new(), 0);
    for g in gestes {
        if g.route.is_some() && !g.a_ecrit() {
            otees += 1;
            continue;
        }
        for p in g.pieces.iter().flat_map(BTreeMap::values) {
            for sha in p.fichiers.iter().flat_map(BTreeMap::values) {
                copier(&CheminRelatif::from(PIECES).joint(&NomDeFichier::lire(sha.texte())?))?;
            }
            if let Some(c) = &p.chemin {
                let source = c.dans(scenario);
                if source.is_dir() {
                    for (rel, _) in fichiers_de(&source)? {
                        copier(&c.suivi(&rel))?;
                    }
                } else {
                    copier(c)?;
                }
            }
        }
        gardes.push(socle::ecriture::json_en_ligne(&g));
    }
    let n = gardes.len();
    std::fs::write(vers.join(GESTES), gardes.join("\n") + "\n").map_err(|e| du_disque(vers, &e))?;
    Ok((n, otees))
}

/// Ce qu'une comparaison de deux compagnies ne regarde pas : les caches que la fenetre refait en fond, son journal, l'etape
/// en cours d'un passage de la veille, et le journal des incidents (chaque incident porte le fil de la fenetre, ce que la
/// page a fait avant lui, et la fenetre y note les refus que la page a recus : `compagnie::incidents::noter`).
fn hors_comparaison(rel: &CheminRelatif) -> bool {
    let rel = rel.texte();
    rel == compagnie::installation::JOURNAL_INTERFACE.texte()
        || rel == compagnie::incidents::INCIDENTS.texte()
        || rel == socle::fichiers::ETAT_DE_L_OUVERTURE.texte()
        || rel.ends_with(socle::fichiers::ETAPE_DE_L_OUVERTURE.nom().texte())
}

/// Les fichiers d'une compagnie, relatifs, hors caches. Une compagnie que le banc n'a pas n'a aucun
/// fichier ; un dossier qui ne se lit pas se dit.
fn fichiers_compares(racine: &Path) -> R<BTreeMap<CheminRelatif, PathBuf>> {
    if !socle::fichiers::present(racine)? {
        return Ok(BTreeMap::new());
    }
    Ok(fichiers_de(racine)?.into_iter().filter(|(r, _)| !hors_comparaison(r)).collect())
}

/// Le contenu d'un fichier, le chemin de sa compagnie remplace par `<racine>` (un journal note des chemins).
fn contenu(p: &Path, racine: &Path) -> R<Vec<u8>> {
    let o = socle::fichiers::octets(p).map_err(|e| du_disque(p, &e))?;
    Ok(match String::from_utf8(o) {
        Ok(t) => t.replace(&racine.to_string_lossy().into_owned(), "<racine>").into_bytes(),
        Err(e) => e.into_bytes(),
    })
}

/// VERIFIER UN BANC : rejoue son scenario dans `travail` (vide d'abord) et compare, fichier par fichier, chaque
/// compagnie que le scenario a ajoutee a celle du banc (`inst`). Le banc tire les memes aleas que le rejeu
/// (`temps::aleas`) : toute difference est un geste qui a ecrit sans etre enregistre (un fichier touche hors de la page, une
/// ecriture de fond), ou un ecart du rejeu. Rend les differences, en phrases (vide : le scenario suffit).
pub fn verifier(scenario: &Path, inst: &Path, travail: &Path) -> R<Vec<String>> {
    socle::fichiers::effacer(travail)?;
    let r = rejouer(scenario, travail, &OptionsRejeu::entier())?;
    let mut ecarts: Vec<String> = r.ecarts.iter().map(|e| format!("au rejeu, {}", e)).collect();
    for (id, rejouee) in &r.compagnies {
        let rel = id.dossier();
        let banc = rel.dans(inst);
        let (a, b) = (fichiers_compares(&banc)?, fichiers_compares(rejouee)?);
        for (f, p) in &a {
            let Some(q) = b.get(f) else {
                ecarts.push(format!("{}/{} : au banc, pas au rejeu (ecrit sans etre enregistre ?)", rel, f));
                continue;
            };
            let (x, y) = (contenu(p, &banc)?, contenu(q, rejouee)?);
            if x != y {
                let ligne = String::from_utf8_lossy(&x).lines().zip(String::from_utf8_lossy(&y).lines()).position(|(u, v)| u != v);
                let ou: String = ligne.map(|l| format!(" (des la ligne {})", l + 1)).into_iter().collect();
                ecarts.push(format!("{}/{} : differe du rejeu{}", rel, f, ou));
            }
        }
        for f in b.keys().filter(|f| !a.contains_key(*f)) {
            ecarts.push(format!("{}/{} : au rejeu, pas au banc", rel, f));
        }
    }
    Ok(ecarts)
}

// ------------------------------------------------------------------ comparer deux installations

/// COMPARER DEUX INSTALLATIONS ou les memes fictives ont ete rejouees (`rejouer`), l'une par l'etalon, l'autre par le code
/// neuf : compagnie par compagnie, chaque paie ecrite (ses lignes, ses totaux, tout ce qu'elle ecrit ; l'`empreinte` que
/// l'etalon ecrit se lit et ne dit rien, `paie_ecrite::PaieEcrite`), chaque versement de rappels, et, octet par octet, chaque DSN et chaque bulletin des sorties de chaque
/// mois. Le reste d'une compagnie n'est pas compare : ce sont ses saisies et ses journaux, que le rejeu de chaque cote ecrit
/// des memes gestes. Rend les ecarts, en phrases (vide : les memes resultats).
pub fn comparer(a: &Path, b: &Path) -> R<Vec<String>> {
    let _geste = socle::forme::geste();
    let compagnies_de = |inst: &Path| -> R<BTreeMap<CheminRelatif, PathBuf>> {
        let mut out = BTreeMap::new();
        for (id, racine) in compagnie::installation::compagnies(inst, |_| true)? {
            if socle::fichiers::present(&racine)? {
                out.insert(id.dossier(), racine);
            }
        }
        Ok(out)
    };
    let (ca, cb) = (compagnies_de(a)?, compagnies_de(b)?);
    let mut ecarts: Vec<String> = Vec::new();
    for rel in ca.keys().filter(|r| !cb.contains_key(*r)) {
        ecarts.push(format!("{} : dans {}, pas dans {}", rel, a.display(), b.display()));
    }
    for rel in cb.keys().filter(|r| !ca.contains_key(*r)) {
        ecarts.push(format!("{} : dans {}, pas dans {}", rel, b.display(), a.display()));
    }
    for (rel, ra) in &ca {
        let Some(rb) = cb.get(rel) else { continue };
        comparer_les_paies(rel, ra, rb, &mut ecarts)?;
        comparer_les_pieces(rel, ra, rb, &mut ecarts)?;
    }
    Ok(ecarts)
}

/// Ce qu'une difference de deux formes ecrites dit : son chemin, puis chaque cote (`absente` : la valeur n'y est pas).
fn difference_dite(d: &socle::ecriture::Difference) -> String {
    let cote = |v: &Option<String>| match v {
        Some(t) => t.clone(),
        None => "absente".to_string(),
    };
    format!("{} : {} / {}", d.chemin, cote(&d.a), cote(&d.b))
}

/// Les paies ecrites et les versements de rappels de la compagnie `rel`, mois par mois, des deux cotes (`comparer`).
fn comparer_les_paies(rel: &CheminRelatif, ra: &Path, rb: &Path, ecarts: &mut Vec<String>) -> R<()> {
    let mois: std::collections::BTreeSet<socle::mois::Mois> = engagement::paies::mois_payes(ra)?.into_iter().chain(engagement::paies::mois_payes(rb)?).collect();
    for m in mois {
        let (pa, pb) = (engagement::paies::ecrites_du_mois(ra, m)?, engagement::paies::ecrites_du_mois(rb, m)?);
        let cles: std::collections::BTreeSet<_> = pa.keys().chain(pb.keys()).collect();
        for cle in cles {
            let (salarie, numero, version) = cle;
            let quelle: String = version.iter().map(|v| format!(" (version passee {})", v)).collect();
            let dite = format!("{} paies {} {} {}{}", rel, m, salarie, numero, quelle);
            match (pa.get(cle), pb.get(cle)) {
                (Some(x), Some(y)) => ecarts.extend(socle::ecriture::differences(x, y).iter().map(|d| format!("{} : {}", dite, difference_dite(d)))),
                (Some(_), None) => ecarts.push(format!("{} : d'un cote seulement (le premier)", dite)),
                (None, Some(_)) => ecarts.push(format!("{} : d'un cote seulement (le second)", dite)),
                (None, None) => {}
            }
        }
        let (va, vb) = (engagement::paies::versements_du_mois(ra, m)?, engagement::paies::versements_du_mois(rb, m)?);
        ecarts.extend(socle::ecriture::differences(&va, &vb).iter().map(|d| format!("{} versements {} : {}", rel, m, difference_dite(d))));
    }
    Ok(())
}

/// Les DSN et les bulletins des sorties de la compagnie `rel`, mois par mois et dossier par dossier, octet par octet
/// (`comparer`). Une DSN se reconnait a ses octets (`dsn_lue::est_une_dsn`), un bulletin a son nom (la sorte
/// `Bulletin`, ou `Bulletins` : celui du mois entier).
fn comparer_les_pieces(rel: &CheminRelatif, ra: &Path, rb: &Path, ecarts: &mut Vec<String>) -> R<()> {
    use documents::sorties_du_mois::{mois_des_sorties, SortiesDuMois};
    let est_un_bulletin = |nom: &NomDeFichier| {
        matches!(documents::SorteDePieceProduite::du_nom(nom.texte()), Some((documents::SorteDePieceProduite::Bulletin | documents::SorteDePieceProduite::Bulletins, _)))
    };
    let mois: std::collections::BTreeSet<socle::mois::Mois> = mois_des_sorties(ra)?.into_iter().chain(mois_des_sorties(rb)?).collect();
    for m in mois {
        let (sa, sb) = (SortiesDuMois::du_mois(ra, m)?, SortiesDuMois::du_mois(rb, m)?);
        for d in documents::DossierDuMois::TOUS {
            let (na, nb) = (sa.noms(d)?, sb.noms(d)?);
            let noms: std::collections::BTreeSet<&NomDeFichier> = na.iter().chain(&nb).collect();
            for nom in noms {
                let lire = |s: &SortiesDuMois, ses_noms: &[NomDeFichier]| -> R<Option<Vec<u8>>> {
                    if ses_noms.contains(nom) {
                        return s.octets_listes(d, nom).map(Some);
                    }
                    Ok(None)
                };
                let (oa, ob) = (lire(&sa, &na)?, lire(&sb, &nb)?);
                let comparee = |o: &Option<Vec<u8>>| o.as_deref().is_some_and(declarations::dsn_lue::est_une_dsn) || est_un_bulletin(nom);
                if !comparee(&oa) && !comparee(&ob) {
                    continue;
                }
                let dite = format!("{} sorties {} {:?} {}", rel, m, d, nom);
                match (oa, ob) {
                    (Some(x), Some(y)) if x == y => {}
                    (Some(x), Some(y)) => {
                        let ou = x.iter().zip(&y).position(|(u, v)| u != v);
                        let ou: String = match ou {
                            Some(i) => format!("des l'octet {}", i),
                            None => format!("longueurs {} / {}", x.len(), y.len()),
                        };
                        ecarts.push(format!("{} : differe ({})", dite, ou));
                    }
                    (Some(_), None) => ecarts.push(format!("{} : d'un cote seulement (le premier)", dite)),
                    (None, Some(_)) => ecarts.push(format!("{} : d'un cote seulement (le second)", dite)),
                    (None, None) => {}
                }
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ les fictives de reference

/// LES FICTIVES DE REFERENCE, a cote du logiciel (`<depot>/atelier/fictives/<nom>/`) : chacune est un scenario ecrit
/// comme la personne qui administre la compagnie l'aurait joue, par les routes seulement, avec les papiers qu'elle
/// importe. Le meme scenario est la preuve commune en ligne de commande (son rejeu, `tests/rejeu.rs`) et la fictive que
/// les installations recoivent (`livrer`, que « Publier » appelle par `publier::marquer_les_fictives`).
pub const DOSSIER_REFERENCE: &str = "atelier/fictives";

/// Les scenarios des fictives de reference d'un depot (`depot/atelier/fictives/<nom>/`, ceux qui ont des gestes), par
/// nom, dans l'ordre des noms. Un dossier qui ne se lit pas (ou manque) refuse : une publication sans ses fictives n'en
/// est pas une.
pub fn fictives_de_reference(depot: &Path) -> R<Vec<(String, PathBuf)>> {
    let dossier = depot.join(DOSSIER_REFERENCE);
    let Some(entrees) = socle::fichiers::entrees(&dossier)? else {
        return Err(au_chemin("Les fictives de référence manquent : leur dossier n'existe pas.", &dossier));
    };
    entrees.into_iter().filter(|p| p.join(GESTES).is_file()).map(|p| Ok((socle::fichiers::NomDeFichier::du(&p)?.into(), p))).collect()
}

/// Ce qu'une fictive livree ne porte pas de son rejeu : le marqueur (reecrit), les incidents du rejeu, les caches.
fn hors_livraison(rel: &CheminRelatif) -> bool {
    rel.texte() == compagnie::installation::MARQUEUR.texte() || *rel == compagnie::incidents::INCIDENTS || hors_comparaison(rel)
}

/// LES COURRIELS JOUES QU'UNE FICTIVE LIVREE GARDE : ceux d'une demande encore attendue (une signature, une fiche), ou
/// la boite qui repond retrouve le bouton ou le lien que la personne fictive suit (`gestes::releve_signatures::
/// boite_des_signatures`, `fiches::boite_des_fiches`). Par leur nom sous `courriels-simules/`.
/// Une signature est attendue quand la seule decision sur les papiers de son contrat le dit
/// (`etapes::papiers_qui_attendent`), au jour du dernier geste rejoue (`fin`).
fn courriels_gardes(racine: &Path, fin: Option<Moment>) -> R<std::collections::HashSet<String>> {
    let ctx = mur::contexte(racine, fin.map(|m| m.jour_de_paris()))?;
    let journal = envois::journal::lu(racine)?;
    let (attendent, illisibles) = crate::etapes::papiers_qui_attendent(&ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), &journal.departs)?;
    if !illisibles.is_empty() {
        return Err(au_chemin(format!("Les signatures attendues ne se lisent pas : {}", illisibles.join(" ; ")), racine));
    }
    let signatures = envois::etats::signatures_attendues(|_| None, &journal.lignes, &attendent, None).into_iter().flat_map(|a| a.envoyes);
    let fiches = crate::fiches::fiches_attendues(racine)?.into_iter().flat_map(|a| a.envoyes);
    let attendus: std::collections::HashSet<String> = signatures.chain(fiches).map(|i| i.texte().to_string()).collect();
    Ok(envois::simulation_courriels::noms_des_courriels(racine, |id| attendus.contains(id))?.into_iter().collect())
}

/// LIVRER UNE FICTIVE DE REFERENCE : rejoue `scenario` (jusqu'au jour `jusqu_au`, ou entier) dans une installation de
/// travail, et pose la compagnie qui en sort dans `dest` (`poser_livree`). Les mois d'avant le jour sont faits ; ceux
/// d'apres portent deja leurs cartes, non validees : sur le poste, seul le temps passe, et l'horloge de la fictive
/// valide, envoie et depose a leur date (`horloge`). Le texte de sa convention, elle le prend a son ouverture, comme
/// toute compagnie (`convention::poser_le_texte_envoye`). Un ecart du rejeu (une route qui refuse) refuse la livraison,
/// et `dest` reste tel qu'il etait.
pub fn livrer(scenario: &Path, dest: &Path, jusqu_au: Option<Jour>) -> R<Rejeu> {
    let nom = dest.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| au_chemin("Un dossier est attendu.", dest))?;
    let travail = socle::fichiers::dossier_temporaire().join(format!("puppetpaie-livrer-{}-{}", nom, socle::processus::numero()));
    socle::fichiers::effacer(&travail)?;
    let rendu = rejouer(scenario, &travail, &OptionsRejeu { lectures: false, jusqu_au }).and_then(|r| {
        if !r.ecarts.is_empty() {
            return Err(au_chemin(format!("Le scénario s'écarte au rejeu :\n{}", r.ecarts.join("\n")), scenario));
        }
        let (_, racine) = r.compagnies.first().ok_or_else(|| au_chemin("Le scénario n'ajoute aucune compagnie.", scenario))?;
        poser_livree(racine, dest, r.fin)?;
        Ok(r)
    });
    match rendu {
        Ok(r) => socle::fichiers::effacer(&travail).map(|()| r),
        Err(e) => Err(socle::fichiers::effacer_apres(e, &travail)),
    }
}

/// POSE LA COMPAGNIE REJOUEE `racine` dans `dest` (remplace), marquee fictive livree (`compagnies::MARQUE_FICTIVE` suivie
/// du nom du dossier, sans la marque `ajoutee`) : ses envois sont joues, son horloge joue ce qui vient apres `fin`, le
/// dernier geste rejoue.
fn poser_livree(racine: &Path, dest: &Path, fin: Option<Moment>) -> R<()> {
    let nom = dest.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or_else(|| au_chemin("Un dossier est attendu.", dest))?;
    socle::fichiers::effacer(dest)?;
    let gardes = courriels_gardes(racine, fin)?;
    // `courriels-simules/` montre au visiteur ce que SES gestes envoient : ceux du scenario ne se livrent pas, sauf ceux
    // qu'une demande encore attendue relit.
    let courriel_laisse = |rel: &CheminRelatif| {
        rel.texte().strip_prefix(envois::courriel::DOSSIER_COURRIELS).and_then(|r| r.strip_prefix('/')).is_some_and(|nom| !gardes.contains(nom))
    };
    for (rel, source) in fichiers_de(racine)?.into_iter().filter(|(rel, _)| !hors_livraison(rel) && !courriel_laisse(rel)) {
        let cible = rel.dans(dest);
        if let Some(d) = cible.parent() {
            std::fs::create_dir_all(d).map_err(|e| du_disque(d, &e))?;
        }
        std::fs::copy(&source, &cible).map_err(|e| du_disque(&cible, &e))?;
    }
    let marqueur = compagnie::installation::Marqueur {
        copie_de: format!("{} {}", compagnie::installation::MARQUE_FICTIVE, nom),
        fictive: None,
        ajoutee: None,
        quand: fin.map(Moment::a_la_seconde),
        quoi: "Compagnie FICTIVE de reference, livree avec le logiciel : le rejeu de son scenario (atelier/fictives/). Ses envois sont joues, rien n'en part.".to_string(),
    };
    socle::ecriture::ecrire_json(&dest.join(compagnie::installation::MARQUEUR), &marqueur, 2)
}

const USAGE: &str = "scenario rejouer <scenario> <installation neuve> [--lectures] [--jusqu-au AAAA-MM-JJ]\n\
                     scenario verifier <scenario> <installation du banc> <dossier de travail>\n\
                     scenario elaguer <scenario> <scenario sans lectures>\n\
                     scenario livrer <scenario> <dossier de la fictive> [--jusqu-au AAAA-MM-JJ]\n\
                     scenario comparer <installation A> <installation B>   (les paies, DSN et bulletins de deux rejeux)";

/// LA LIGNE DE COMMANDE DES SCENARIOS : `moteur-atelier scenario ...` (le banc) et l'exemple `vie_fictive` (sans le binaire
/// de l'atelier). `rejouer`, `verifier`, `elaguer`, `livrer`, `comparer`. Rend le code de sortie : 1 a la moindre difference.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let mut options = OptionsRejeu::entier();
    let mut a: Vec<&str> = Vec::new();
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.texte() {
            "--lectures" => options.lectures = true,
            "--jusqu-au" => match it.next().map(socle::ligne::Argument::jour) {
                Some(Ok(j)) => options.jusqu_au = Some(j),
                _ => {
                    eprintln!("--jusqu-au attend un jour, AAAA-MM-JJ.\n{}", USAGE);
                    return ExitCode::from(2);
                }
            },
            t => a.push(t),
        }
    }
    // Rien ne sort de la machine (`garde_reseau`) : lancee a la main, la commande pose la variable, avant tout fil.
    if std::env::var_os(socle::garde_reseau::VARIABLE).is_none() {
        std::env::set_var(socle::garde_reseau::VARIABLE, "1");
    }
    let debut = std::time::Instant::now();
    match a.as_slice() {
        ["rejouer", sc, inst] => {
            let inst = Path::new(inst);
            let pleine = match std::fs::read_dir(inst) {
                Ok(mut d) => d.next().is_some(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(e) => {
                    eprintln!("{} : {}", inst.display(), e);
                    return ExitCode::from(2);
                }
            };
            if pleine {
                eprintln!("{} n'est pas vide : le rejeu part d'une installation neuve.", inst.display());
                return ExitCode::from(2);
            }
            match rejouer(Path::new(sc), inst, &options) {
                Ok(r) => {
                    for p in &r.horloge {
                        dire!("      {}", p);
                    }
                    for (id, racine) in &r.compagnies {
                        dire!("{} -> {}", id.dossier(), racine.display());
                    }
                    dire!(
                        "{} route(s) rejouee(s), {} lecture(s) ecartee(s), {} geste(s) sur une autre compagnie, en {} s.",
                        r.routes_rejouees,
                        r.lectures_ecartees,
                        r.autres_compagnies,
                        socle::temps::ecrit::secondes_au_dixieme_dites(debut.elapsed())
                    );
                    dire!("Le temps des gestes : {} s.", socle::temps::ecrit::secondes_au_dixieme_dites(r.temps_des_gestes()));
                    for t in r.chronometre() {
                        dire!(
                            "  {:<28} {:>4} geste(s)  {:>9} ms en tout  {:>7} ms le plus long",
                            t.quoi,
                            t.nombre,
                            socle::temps::ecrit::millisecondes_dites(t.total),
                            socle::temps::ecrit::millisecondes_dites(t.plus_long)
                        );
                    }
                    for e in &r.ecarts {
                        dire!("ECART  {}", e);
                    }
                    if r.ecarts.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                }
                Err(m) => {
                    eprintln!("{}", m.en_lignes());
                    ExitCode::FAILURE
                }
            }
        }
        ["verifier", sc, inst, travail] => match verifier(Path::new(sc), Path::new(inst), Path::new(travail)) {
            Ok(e) if e.is_empty() => {
                dire!("Le rejeu refait la compagnie du banc, fichier pour fichier ({} s).", socle::temps::ecrit::secondes_au_dixieme_dites(debut.elapsed()));
                ExitCode::SUCCESS
            }
            Ok(e) => {
                for x in &e {
                    dire!("DIFFERENCE  {}", x);
                }
                ExitCode::FAILURE
            }
            Err(m) => {
                eprintln!("{}", m.en_lignes());
                ExitCode::FAILURE
            }
        },
        ["livrer", sc, dest] => match livrer(Path::new(sc), Path::new(dest), options.jusqu_au) {
            Ok(r) => {
                dire!("{} : {} route(s) rejouee(s), {} geste(s) d'apres le jour laisse(s) a l'horloge, en {} s.", dest, r.routes_rejouees, r.laisses, socle::temps::ecrit::secondes_au_dixieme_dites(debut.elapsed()));
                ExitCode::SUCCESS
            }
            Err(m) => {
                eprintln!("{}", m.en_lignes());
                ExitCode::FAILURE
            }
        },
        ["comparer", ia, ib] => match comparer(Path::new(ia), Path::new(ib)) {
            Ok(e) if e.is_empty() => {
                dire!("Les deux installations ont les memes paies, DSN et bulletins ({} s).", socle::temps::ecrit::secondes_au_dixieme_dites(debut.elapsed()));
                ExitCode::SUCCESS
            }
            Ok(e) => {
                for x in &e {
                    dire!("ECART  {}", x);
                }
                dire!("{} ecart(s).", e.len());
                ExitCode::FAILURE
            }
            Err(m) => {
                eprintln!("{}", m.en_lignes());
                ExitCode::FAILURE
            }
        },
        ["elaguer", sc, vers] => match elaguer(Path::new(sc), Path::new(vers)) {
            Ok((n, o)) => {
                dire!("{} geste(s) garde(s), {} lecture(s) otee(s) : {}", n, o, vers);
                ExitCode::SUCCESS
            }
            Err(m) => {
                eprintln!("{}", m.en_lignes());
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{}", USAGE);
            ExitCode::from(2)
        }
    }
}

// ------------------------------------------------------------------ l'enregistreur (l'atelier seulement)

#[cfg(feature = "atelier")]
pub use enregistreur::Enregistreur;

#[cfg(feature = "atelier")]
mod enregistreur {
    use super::*;
    use std::io::Write;
    use std::sync::{Mutex, OnceLock};

    /// Un chemin POSIX normalisé : les `//` et les `.` intermédiaires s'en vont, un `/`
    /// de tete reste (deux, s'il y en a exactement deux).
    fn normaliser(t: &str) -> String {
        let tete = if t.starts_with("//") && !t.starts_with("///") {
            "//"
        } else if t.starts_with('/') {
            "/"
        } else {
            ""
        };
        let morceaux: Vec<&str> = t.split('/').filter(|m| !m.is_empty() && *m != ".").collect();
        let corps = morceaux.join("/");
        if tete.is_empty() && corps.is_empty() {
            return ".".to_string();
        }
        format!("{}{}", tete, corps)
    }

    /// L'enregistreur de la fenetre de l'atelier : un seul par processus, pose au lancement (`demarrer`).
    pub struct Enregistreur {
        dossier: PathBuf,
        /// L'installation : les compagnies se nomment relativement a elle.
        inst: PathBuf,
        /// Un geste a la fois, de bout en bout : la route, son empreinte avant et apres, sa ligne. Le temps est fige
        /// pendant ce temps-la (`temps::figer`) ; l'ordre du fichier est celui ou les gestes ont eu lieu.
        tour: Mutex<u64>,
        /// Vrai : les lectures entrent aussi dans le scenario. Faux (le banc, les preuves) : seules les routes dont la
        /// fiche ecrit ou engage (`routes::est_une_ecriture`) ; une lecture est servie telle quelle, sans tour ni
        /// empreinte, en meme temps que les autres -- le rejeu les ecarte de toute facon.
        lectures: bool,
    }

    static ENREGISTREUR: OnceLock<Enregistreur> = OnceLock::new();

    /// L'enregistreur de ce processus, s'il y en a un.
    pub fn actif() -> Option<&'static Enregistreur> {
        ENREGISTREUR.get()
    }

    /// Ce qu'une empreinte de la compagnie ne regarde pas : les caches que la fenetre refait en fond, et son journal.
    fn hors_empreinte(rel: &CheminRelatif) -> bool {
        let rel = rel.texte();
        rel == compagnie::installation::JOURNAL_INTERFACE.texte()
            || rel == socle::fichiers::ETAT_DE_L_OUVERTURE.texte()
            || rel.ends_with(socle::fichiers::ETAPE_DE_L_OUVERTURE.nom().texte())
            || rel.ends_with(".verrou")
    }

    /// L'empreinte d'une compagnie : chaque fichier, sa taille et sa date (hors caches ; `None` : datee hors du calendrier,
    /// ce qui se compare comme une date), ou ce que le disque en refuse ; ou, quand ses fichiers ne se listent pas, le
    /// refus tel que la route le rendrait.
    enum Empreinte {
        Lue(BTreeMap<CheminRelatif, Result<(u64, Option<Moment>), std::io::ErrorKind>>),
        Refusee(crate::enveloppe::Refus),
    }

    impl PartialEq for Empreinte {
        fn eq(&self, autre: &Empreinte) -> bool {
            match (self, autre) {
                (Empreinte::Lue(a), Empreinte::Lue(b)) => a == b,
                // Deux refus sont les memes quand la porte les ecrit pareil.
                (Empreinte::Refusee(a), Empreinte::Refusee(b)) => socle::ecriture::json_en_ligne(a) == socle::ecriture::json_en_ligne(b),
                (Empreinte::Lue(_), Empreinte::Refusee(_)) | (Empreinte::Refusee(_), Empreinte::Lue(_)) => false,
            }
        }
    }

    fn empreinte(racine: &Path) -> Empreinte {
        match fichiers_de(racine) {
            Ok(f) => Empreinte::Lue(
                f.into_iter()
                    .filter(|(r, _)| !hors_empreinte(r))
                    .map(|(r, p)| (r, std::fs::metadata(&p).map(|m| (m.len(), socle::paris::mtime(&m))).map_err(|e| e.kind())))
                    .collect(),
            ),
            Err(e) => Empreinte::Refusee(crate::enveloppe::Refus::de(None, e)),
        }
    }

    impl Enregistreur {
        /// Pose l'enregistreur de ce processus : `dossier` (cree s'il n'existe pas ; un scenario commence s'y poursuit),
        /// `inst` l'installation, `lectures` : les lectures aussi.
        pub fn demarrer(dossier: &Path, inst: &Path, lectures: bool) -> R<&'static Enregistreur> {
            std::fs::create_dir_all(dossier.join(PIECES)).map_err(|e| du_disque(&dossier, &e))?;
            // Un scenario commence se poursuit apres son dernier rang ; un neuf n'a pas encore de gestes.
            let deja = if dossier.join(GESTES).is_file() { lire(dossier)?.iter().filter_map(|g| g.n).fold(0, u64::max) } else { 0 };
            let e = Enregistreur { dossier: dossier.to_path_buf(), inst: inst.to_path_buf(), tour: Mutex::new(deja), lectures };
            ENREGISTREUR.set(e).map_err(|_| refus("Un enregistreur est deja pose dans ce processus."))?;
            Ok(ENREGISTREUR.get().expect("pose"))
        }

        pub fn dossier(&self) -> &Path {
            &self.dossier
        }

        /// Le dernier instant enregistre (le banc reprend apres lui).
        pub fn dernier_instant(&self) -> R<Option<Moment>> {
            if !self.dossier.join(GESTES).is_file() {
                return Ok(None);
            }
            Ok(lire(&self.dossier)?.iter().filter_map(|g| g.quand).reduce(|a, b| if b > a { b } else { a }))
        }

        /// Ecrit la ligne du geste `g`, au rang suivant et a son instant.
        fn ecrire(&self, n: &mut u64, g: Geste, quand: Moment) -> R<()> {
            *n += 1;
            let ligne = Geste { n: Some(*n), quand: Some(quand), heure: Some(InstantOuJour::Instant(quand.a_la_seconde())), ..g };
            let f = self.dossier.join(GESTES);
            let mut fichier = std::fs::OpenOptions::new().create(true).append(true).open(&f).map_err(|e| du_disque(&f, &e))?;
            writeln!(fichier, "{}", socle::ecriture::json_en_ligne(&ligne)).map_err(|e| du_disque(&f, &e))
        }

        /// Un geste qui n'est pas une route (`debut`, `ajouter`, `simuler`, `jour`), fait par `f` sous le meme tour et au
        /// meme instant fige ; `f` rend sa ligne (`Geste::du_banc`), ou son refus (rien n'est alors enregistre).
        pub fn geste<T>(&self, f: impl FnOnce() -> R<(T, Geste)>) -> R<T> {
            let mut n = socle::memoire::tenu(&self.tour);
            let quand = socle::temps::secondes();
            socle::temps::figer(quand);
            let rendu = f();
            socle::temps::defiger();
            let (t, ligne) = rendu?;
            self.ecrire(&mut n, ligne, quand)?;
            Ok(t)
        }

        /// La compagnie de `racine` dans l'installation du banc, telle que le scenario la nomme ; une compagnie hors de
        /// l'installation ne s'enregistre pas.
        pub fn compagnie(&self, racine: &Path) -> R<IdDeCompagnie> {
            IdDeCompagnie::de_la_racine(&self.inst, racine)
        }

        /// UNE ROUTE, servie par `servir` sous l'enregistreur : le temps fige a son debut, ce qu'on avait depose recopie,
        /// l'empreinte de la compagnie avant et apres, puis sa ligne. Une lecture, quand on ne les enregistre pas, est
        /// seulement servie.
        pub fn route(&self, racine: &Path, nom: Route, charge: &Charge, servir: impl FnOnce() -> Reponse) -> Reponse {
            if !self.lectures && !crate::est_une_ecriture(nom) {
                return servir();
            }
            let mut n = socle::memoire::tenu(&self.tour);
            // Ce que la route va lire, recopie avant elle : une piece qui ne se recopie pas refuse la route, que le
            // scenario ne saurait pas rejouer.
            let pieces = match self.recopier_les_pieces(racine, nom, charge) {
                Ok(p) => p,
                Err(m) => return Reponse::refusee_par(nom, Refus::nouveau(socle::echec::Classe::Disque, format!("Le banc d'essai ne recopie pas ce que la route lit : {}", m.phrase))),
            };
            let quand = socle::temps::secondes();
            socle::temps::figer(quand);
            let avant = empreinte(racine);
            let rep = servir();
            let ecrit = empreinte(racine) != avant;
            socle::temps::defiger();
            let ligne = |compagnie: IdDeCompagnie| Geste {
                route: Some(nom.nom().to_string()),
                compagnie: Some(compagnie),
                charge: Some(charge.sans_les_mots_de_passe(nom)),
                pieces: Some(pieces).filter(|p| !p.is_empty()),
                ecrit: Some(ecrit),
                ok: Some(rep.est_rendue()),
                // Le refus se garde, pour qui relit le scenario (le rejeu ne compare que `ok`).
                refus: rep.refus().map(|r| r.phrase.clone()),
                ..Geste::default()
            };
            non_enregistre(self.compagnie(racine).and_then(|c| self.ecrire(&mut n, ligne(c), quand)));
            rep
        }

        /// Recopie un fichier dans `pieces/` (une fois par contenu) ; rend son empreinte.
        fn recopier(&self, p: &Path) -> R<socle::fichiers::Empreinte> {
            let octets = socle::fichiers::octets(p).map_err(|e| du_disque(p, &e))?;
            let sha = socle::fichiers::Empreinte::des_octets(&octets);
            let dest = self.dossier.join(PIECES).join(sha.texte());
            if !dest.exists() {
                std::fs::write(&dest, &octets).map_err(|e| du_disque(&dest, &e))?;
            }
            Ok(sha)
        }

        /// Ce que la route lit hors du moteur : un dossier ou un fichier nomme par la charge (a une `CleDeDepot`, un chemin
        /// chacune, ou rien), ou la boite aux lettres `import/` de la compagnie. Chaque fichier entre dans `pieces/`.
        fn recopier_les_pieces(&self, racine: &Path, route: Route, charge: &Charge) -> R<BTreeMap<CleDeDepot, Piece>> {
            let mut out = BTreeMap::new();
            let noms: Vec<&str> = CleDeDepot::TOUTES.iter().map(|c| c.nom()).collect();
            let depots: BTreeMap<CleDeDepot, Option<PathBuf>> = charge.lire_cles(&noms)?;
            for &cle in CleDeDepot::TOUTES {
                let chemin = match depots.get(&cle).and_then(Option::as_deref).map(Path::to_string_lossy) {
                    Some(s) if !s.trim().is_empty() => {
                        let p = PathBuf::from(normaliser(s.trim()));
                        if p.is_absolute() {
                            p
                        } else {
                            continue;
                        }
                    }
                    _ if cle == CleDeDepot::Dossier && lit_la_boite_aux_lettres(route) => racine.join(import::BOITE_AUX_LETTRES),
                    _ => continue,
                };
                // Son chemin dans la compagnie ; aucun, hors d'elle.
                let dans = if chemin.starts_with(racine) {
                    Some(CheminRelatif::sous(racine, &chemin)?)
                } else {
                    None
                };
                let mut fichiers = BTreeMap::new();
                let piece = if chemin.is_file() {
                    // Un fichier de la compagnie que le moteur a ecrit lui-meme (une DSN de `sorties/` a deposer) n'est
                    // pas une piece : le rejeu le refait.
                    if dans.is_some() {
                        continue;
                    }
                    fichiers.insert(FichierDeLaPiece::Elle, self.recopier(&chemin)?);
                    Piece { fichier: Some(true), nom: Some(NomDeFichier::du(&chemin)?), ..Piece::default() }
                } else if chemin.is_dir() {
                    for (rel, p) in fichiers_de(&chemin)? {
                        fichiers.insert(FichierDeLaPiece::Sous(rel), self.recopier(&p)?);
                    }
                    Piece::default()
                } else {
                    continue;
                };
                out.insert(cle, Piece { dans_la_compagnie: dans, fichiers: Some(fichiers), ..piece });
            }
            Ok(out)
        }
    }

    /// Une ligne du scenario qui ne s'ecrit pas : la route a ete servie, le banc le dit sur sa console.
    fn non_enregistre(ecrite: R<()>) {
        if let Err(m) = ecrite {
            eprintln!("Banc d'essai : un geste ne s'enregistre pas dans le scenario : {}", m.en_lignes());
        }
    }
}

#[cfg(feature = "atelier")]
pub use enregistreur::actif as enregistreur_actif;
