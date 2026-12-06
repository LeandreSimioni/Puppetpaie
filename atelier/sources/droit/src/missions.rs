//! L'INDEMNITE JOURNALIERE DE MISSION A L'ETRANGER, limite d'exoneration des frais de repas et de logement d'un salarie
//! en grand deplacement a l'etranger : « la fraction qui n'excède pas le taux de l'indemnité journalière pour les
//! déplacements temporaires à l'étranger des personnels civils de l'État », fixe par l'annexe de l'arrete du 3 juillet
//! 2006 (BOSS, Frais professionnels, § 1380-1390,
//! `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt` l. 1620-1645 ; l'arrete :
//! `atelier/reference/sources/arrete-2006-indemnites-de-mission/legifrance-arrete-20060703-indemnites-de-mission-20261103.txt`).
//!
//! LES VALEURS DANS LE TEMPS se lisent dans les deux tables que la DGFiP publie (data.economie.gouv.fr,
//! `atelier/reference/sources/dgfip-frais-de-mission/`, livrees dans `logiciel/donnees/missions/`) :
//! - `indemnites.csv` : par pays (ou ville, `villes.json`), le montant journalier en monnaie locale (`groupe_1`) et la
//!   date d'effet (`date`) ; le montant d'un jour est celui de la ligne la plus recente dont la date ne le passe pas
//!   (une periode saisonniere, New York ou l'Afrique du Sud, est une suite de lignes datees) ;
//! - `change.csv` : le taux de chancellerie d'une monnaie pour un pays (`taux`, en euros pour une unite), date de meme.
//!   INFERENCE : la conversion en euros se fait au taux de chancellerie en vigueur le jour de la mission (aucun texte
//!   depose ne dit le taux : le decret n° 2006-781, `atelier/reference/sources/decret-2006-781-deplacements/`, renvoie les
//!   taux a un arrete et ne dit ni la monnaie ni le change ; la page Urssaf renvoie au site des taux de chancellerie de la DGFiP,
//!   `atelier/reference/sources/urssaf-frais-professionnels/urssaf-frais-professionnels-20261030.txt` l. 913-914, que le
//!   conteneur n'atteint pas ; seul un guide d'etablissement public dit la meme chose, « taux de chancellerie en
//!   application au moment de la mission »,
//!   `atelier/reference/sources/frais-de-mission-fonction-publique/ubfc-procedures-frais-de-mission-20261201.txt`
//!   l. 357-358 : un emetteur, pas un fondement).
//!
//! LE SALARIE LOGE OU NOURRI GRATUITEMENT : la limite du jour est reduite de 65 % quand il est loge, de 17,5 % quand il est
//! nourri a l'un des repas du midi ou du soir, de 35 % aux deux (arrete du 3 juillet 2006, art. 2, l. 41 du texte depose ;
//! BOSS § 1390, l. 1637-1645 : « il doit être tenu compte de ces réductions pour la détermination de la limite »).
//! INFERENCE, ecrite comme telle : l'art. 2 ne dit pas comment les reductions se combinent ; le moteur les ajoute, chacune
//! une part de l'indemnite du pays, parce que ses propres taux font le tout (65 % + 17,5 % + 17,5 % = 100 %) : loge et
//! nourri aux deux repas, il ne reste rien (`reduite`). Un seul emetteur le dit de l'etranger, un guide d'etablissement
//! public : « une nuitée (65 % IJM) et deux repas (35 % IJM) »
//! (`atelier/reference/sources/frais-de-mission-fonction-publique/ubfc-procedures-frais-de-mission-20261201.txt` l. 356) ;
//! la DGFiP dit le meme decoupage, mais de l'indemnite des DOM, pas de celle de l'etranger (« recouvrent les frais
//! d'hébergement et de restauration, à raison respectivement de 65 et 35 % du montant »,
//! `atelier/reference/sources/dgfip-frais-de-mission/dgfip-frais-deplacement-temporaire-etranger-outre-mer-20261201.txt`).
//!
//! UNE PAIE NE DEPEND QUE DE LA VALEUR DE SES JOURS (`Indemnite::empreinte`) : une table qui grossit de lignes nouvelles
//! ne change rien a une paie passee. Les tables se lisent hors du registre du calcul, et l'engagement note la valeur
//! prise (`engagement::empreinte`, l'entree `mission <code> <jour>`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use socle::date::Jour;
use socle::fichiers::{dossier_du_code, CheminRelatif};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant, MontantEnDevise, TauxDeChange};
use socle::piece::format::JourEcrit;
use socle::piece::Zone;

use crate::source::forme_notee;

/// Le dossier des tables, sous les donnees livrees.
const DOSSIER: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("missions");

/// UN LIEU DE LA TABLE DES INDEMNITES DE MISSION A L'ETRANGER : un pays, ou une ville que la table distingue de son pays,
/// par son code (`code_pays` de `indemnites.csv` et de `change.csv`, les clés de `villes.json`) : deux lettres capitales,
/// le code ISO d'un pays (« AO »), ou un code propre a une ville (« NY », New York : `villes.json`, « quoi »). Il s'ecrit
/// et se trie comme son texte (la cle `mission <lieu> <jour>` d'une empreinte de paie, le pays d'une journee a l'etranger).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct LieuDeMission(String);

impl From<LieuDeMission> for String {
    fn from(l: LieuDeMission) -> String {
        l.0
    }
}

impl LieuDeMission {
    /// Le code `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<LieuDeMission> {
        if texte.len() == 2 && texte.bytes().all(|b| b.is_ascii_uppercase()) {
            Ok(LieuDeMission(texte.to_string()))
        } else {
            Err(socle::refus!("« {} » n'est pas un lieu de la table des indemnités de mission : deux lettres capitales (code_pays).", texte))
        }
    }

    /// Son code, tel que la table l'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for LieuDeMission {
    type Error = socle::echec::Echec;
    fn try_from(texte: String) -> R<LieuDeMission> {
        LieuDeMission::lire(&texte)
    }
}

impl std::fmt::Display for LieuDeMission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// LA MONNAIE D'UNE INDEMNITE DE MISSION, par son code (`code_monnaie` de `indemnites.csv`, `monnaie_source` de
/// `change.csv`) : trois lettres capitales (« EUR », « USD », « XOF »). Il s'ecrit comme son texte.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CodeMonnaie(String);

impl CodeMonnaie {
    /// Le code `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<CodeMonnaie> {
        if texte.len() == 3 && texte.bytes().all(|b| b.is_ascii_uppercase()) {
            Ok(CodeMonnaie(texte.to_string()))
        } else {
            Err(socle::refus!("« {} » n'est pas un code de monnaie : trois lettres capitales (code_monnaie).", texte))
        }
    }

    /// L'euro : son montant se prend tel quel, sans taux de chancellerie.
    pub fn est_l_euro(&self) -> bool {
        self.0 == "EUR"
    }
}

impl std::fmt::Display for CodeMonnaie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

forme_notee! {
    /// `missions/villes.json` : les villes que la table des indemnites distingue de leur pays, par leur code.
    pub struct Villes {
        pub villes: std::collections::BTreeMap<LieuDeMission, Ville>,
    }
}

/// Une ville de la table : son nom et le code de son pays.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ville {
    pub nom: String,
    pub pays: socle::pays::CodePays,
}

/// Une ligne datee d'une table : sa date d'effet, et ce qu'elle dit.
#[derive(Debug, Clone)]
struct Datee<T> {
    depuis: Jour,
    valeur: T,
}

/// Les deux tables lues, et les noms des lieux.
#[derive(Debug, Default)]
struct Tables {
    /// code -> (nom de la table, lignes datees (monnaie, montant)), du plus ancien au plus recent.
    indemnites: HashMap<LieuDeMission, (String, Vec<Datee<(CodeMonnaie, MontantEnDevise)>>)>,
    /// (monnaie, code) -> taux de chancellerie dates.
    change: HashMap<(CodeMonnaie, LieuDeMission), Vec<Datee<TauxDeChange>>>,
    /// code de ville -> (nom, pays).
    villes: HashMap<LieuDeMission, (String, socle::pays::CodePays)>,
}

/// L'indemnite d'un jour, en euros (au centime), et d'ou elle vient : son montant dans sa monnaie, et le taux de change
/// de cette monnaie.
#[derive(Debug, Clone, PartialEq)]
pub struct Indemnite {
    pub euros: Montant,
    pub montant: MontantEnDevise,
    pub monnaie: CodeMonnaie,
    pub change: TauxDeChange,
}

impl Indemnite {
    /// Ce que l'empreinte d'une paie retient de l'indemnite d'un jour : ses nombres en texte, leur echelle gardee.
    pub fn empreinte(&self) -> socle::fichiers::ValeurLue {
        use socle::grandeurs::ecrit::texte::dit;
        socle::fichiers::ValeurLue::Composee(format!("{} {} {} {}", dit(self.euros), dit(self.montant), self.monnaie, dit(self.change)))
    }
}

fn champs(ligne: &str) -> Vec<&str> {
    ligne.trim_end_matches(['\r', '\n']).trim_start_matches('\u{feff}').split(';').map(str::trim).collect()
}

/// Les tables livrees des indemnites et du change, sous `donnees/`.
const INDEMNITES: CheminRelatif = CheminRelatif::du_moteur("missions/indemnites.csv");
const CHANGE: CheminRelatif = CheminRelatif::du_moteur("missions/change.csv");

/// La premiere ligne d'une table, son en-tete ; une table vide se refuse.
fn en_tete<'a>(lignes: &mut impl Iterator<Item = &'a str>, fichier: &CheminRelatif) -> R<&'a str> {
    lignes.next().ok_or_else(|| socle::echec::livree(fichier, "en-tête"))
}

/// L'en-tete d'une table relevee, un texte et non un fichier livre : la table se dit a part (`detail`).
fn en_tete_relevee<'a>(lignes: &mut impl Iterator<Item = &'a str>) -> R<&'a str> {
    let lieu = socle::echec::Lieu { cle: Some("en-tête".to_string()), detail: Some("table des missions".to_string()), ..Default::default() };
    lignes.next().ok_or_else(|| socle::echec::refus_avec(socle::echec::LIVREE, lieu))
}

/// Le cache des tables, meme si un fil s'est arrete en le tenant : il ne garde qu'une lecture entiere.
fn verrou<T>(m: &Mutex<T>) -> R<std::sync::MutexGuard<'_, T>> {
    m.lock().map_err(|_| socle::echec::refus("Le cache des tables des missions est empoisonné : relancer le logiciel."))
}

fn lire_texte(nom: &str) -> R<String> {
    let p = dossier_du_code().join(DOSSIER).join(nom);
    let t = std::fs::read_to_string(&p).map_err(|e| socle::echec::du_disque(&p, &e))?;
    socle::compteurs::fichier_ouvert();
    Ok(t)
}

fn construire() -> R<Tables> {
    construire_de(&lire_texte("indemnites.csv")?, &lire_texte("change.csv")?, &lire_texte("villes.json")?)
}

/// Les tables, depuis leurs textes.
fn construire_de(indemnites: &str, change: &str, villes: &str) -> R<Tables> {
    let mut t = Tables::default();
    let texte = indemnites;
    let mut lignes = texte.lines();
    let tete = champs(en_tete(&mut lignes, &INDEMNITES)?);
    let col = |nom: &str| tete.iter().position(|c| *c == nom).ok_or_else(|| socle::echec::livree(&INDEMNITES, nom));
    let (c_code, c_nom, c_monnaie, c_date, c_montant) = (col("code_pays")?, col("nom_pays")?, col("code_monnaie")?, col("date")?, col("groupe_1")?);
    for (n, l) in lignes.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let c = champs(l);
        let ou = |quoi: &str| socle::echec::livree(&INDEMNITES, &format!("ligne {} : {}", n + 2, quoi));
        let cellule = |i: usize, nom: &str| c.get(i).copied().ok_or_else(|| ou(nom));
        let (code, nom, monnaie) = (cellule(c_code, "code_pays")?, cellule(c_nom, "nom_pays")?, cellule(c_monnaie, "code_monnaie")?);
        let code = LieuDeMission::lire(code).map_err(|e| ou(&format!("code_pays ({})", e.phrase)))?;
        let monnaie = CodeMonnaie::lire(monnaie).map_err(|e| ou(&format!("code_monnaie ({})", e.phrase)))?;
        let date = Zone::lue(cellule(c_date, "date")?, JourEcrit).valeur().ok_or_else(|| ou("date"))?;
        let montant: MontantEnDevise = socle::grandeurs::lu::texte(cellule(c_montant, "groupe_1")?).ok_or_else(|| ou("groupe_1"))?;
        let e = t.indemnites.entry(code).or_insert_with(|| (String::new(), Vec::new()));
        e.1.push(Datee { depuis: date, valeur: (monnaie, montant) });
        e.1.sort_by_key(|d| d.depuis);
        if e.1.last().is_some_and(|d| d.depuis == date) {
            e.0 = nom.to_string();
        }
    }
    let texte = change;
    let mut lignes = texte.lines();
    let tete = champs(en_tete(&mut lignes, &CHANGE)?);
    let col = |nom: &str| tete.iter().position(|c| *c == nom).ok_or_else(|| socle::echec::livree(&CHANGE, nom));
    let (c_monnaie, c_code, c_date, c_taux) = (col("monnaie_source")?, col("code_pays")?, col("date")?, col("taux")?);
    for (n, l) in lignes.enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let c = champs(l);
        let ou = |quoi: &str| socle::echec::livree(&CHANGE, &format!("ligne {} : {}", n + 2, quoi));
        let cellule = |i: usize, nom: &str| c.get(i).copied().ok_or_else(|| ou(nom));
        let (m, code) = (cellule(c_monnaie, "monnaie_source")?, cellule(c_code, "code_pays")?);
        let m = CodeMonnaie::lire(m).map_err(|e| ou(&format!("monnaie_source ({})", e.phrase)))?;
        let code = LieuDeMission::lire(code).map_err(|e| ou(&format!("code_pays ({})", e.phrase)))?;
        let date = Zone::lue(cellule(c_date, "date")?, JourEcrit).valeur().ok_or_else(|| ou("date"))?;
        let taux: TauxDeChange = socle::grandeurs::lu::texte(cellule(c_taux, "taux")?).ok_or_else(|| ou("taux"))?;
        let e = t.change.entry((m, code)).or_default();
        e.push(Datee { depuis: date, valeur: taux });
        e.sort_by_key(|d| d.depuis);
    }
    let villes: Villes = socle::forme::lire_texte(villes, "Les villes livrées des indemnités de mission (missions/villes.json) ne se lisent pas : le signaler au développeur.")?;
    for (code, v) in villes.villes {
        t.villes.insert(code, (v.nom, v.pays));
    }
    Ok(t)
}

/// Les tables, lues une fois tant que leurs fichiers ne changent pas. Leur lecture ne se note pas au registre du calcul.
fn tables() -> R<Arc<Tables>> {
    type Garde = Mutex<Option<(PathBuf, Vec<Option<(u128, u64)>>, Arc<Tables>)>>;
    static CACHE: OnceLock<Garde> = OnceLock::new();
    let dossier = dossier_du_code().join(DOSSIER);
    let sig: Vec<_> = ["indemnites.csv", "change.csv", "villes.json"].iter().map(|f| socle::fichiers::signature(&dossier.join(f))).collect::<R<_>>()?;
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    if let Some((d, s, t)) = verrou(cache)?.as_ref() {
        if *d == dossier && *s == sig && sig.iter().all(Option::is_some) {
            return Ok(t.clone());
        }
    }
    let t = Arc::new(construire()?);
    *verrou(cache)? = Some((dossier, sig, t.clone()));
    Ok(t)
}

fn en_vigueur<T: Clone>(lignes: &[Datee<T>], jour: &Jour) -> Option<T> {
    lignes.iter().rev().find(|d| d.depuis <= *jour).map(|d| d.valeur.clone())
}

/// L'indemnite journaliere du lieu `code` (un pays, ou une ville que la table distingue) le jour `jour`, en euros
/// (arrondie au centime). Refus : un lieu que la table ne connait pas, un jour qu'elle ne couvre pas, une monnaie sans
/// taux de chancellerie a ce jour (rien ne se devine).
pub fn du_jour(code: &LieuDeMission, jour: &Jour) -> R<Indemnite> {
    let t = tables()?;
    let (nom, lignes) = t.indemnites.get(code).ok_or_else(|| pas_un_lieu(code.texte()))?;
    let (monnaie, montant) = en_vigueur(lignes, jour).ok_or_else(|| socle::refus!("La table des indemnités de mission ne dit rien pour {} au {}.", nom, jour.jj_mm_aaaa()))?;
    let change = if monnaie.est_l_euro() {
        TauxDeChange::UN
    } else {
        t.change
            .get(&(monnaie.clone(), code.clone()))
            .and_then(|l| en_vigueur(l, jour))
            .ok_or_else(|| socle::refus!("La table des taux de chancellerie ne dit pas le taux de {} pour {} au {} : la limite ne se calcule pas.", monnaie, nom, jour.jj_mm_aaaa()))?
    };
    Ok(Indemnite { euros: (montant * change).au_centime(), montant, monnaie, change })
}

/// LES REPAS DU MIDI ET DU SOIR QUE LE SALARIE A EU GRATUITEMENT un jour a l'etranger (arrete du 3 juillet 2006, art. 2 :
/// « nourri à l'un des repas du midi ou du soir », « nourri gratuitement aux repas du midi et du soir ») : aucun, un, ou
/// les deux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepasOfferts {
    Aucun,
    Un,
    Deux,
}

impl RepasOfferts {
    /// Ceux d'un jour dont le repas du midi (`midi`) et celui du soir (`soir`) sont dits offerts ou non.
    pub fn de(midi: bool, soir: bool) -> RepasOfferts {
        match (midi, soir) {
            (false, false) => RepasOfferts::Aucun,
            (true, true) => RepasOfferts::Deux,
            (true, false) | (false, true) => RepasOfferts::Un,
        }
    }

    /// La part de l'indemnite du pays qu'ils retirent : 17,5 % pour un repas, 35 % pour les deux (art. 2).
    pub fn reduction(self) -> Coefficient {
        match self {
            RepasOfferts::Aucun => Coefficient::ZERO,
            RepasOfferts::Un => Coefficient::dix_milliemes(1750),
            RepasOfferts::Deux => Coefficient::centiemes(35),
        }
    }
}

/// CE QUE LE SALARIE A EU GRATUITEMENT un jour a l'etranger, et qui reduit l'indemnite de mission (arrete du 3 juillet
/// 2006, art. 2) : chaque fait une fois, le logement et les repas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gratuites {
    /// « logé gratuitement » : l'employeur fournit le logement ou regle directement l'hotelier (BOSS § 1390).
    pub loge: bool,
    pub repas: RepasOfferts,
}

impl Gratuites {
    /// La part de l'indemnite du pays qu'elles retirent : 65 % pour le logement (art. 2), plus celle des repas
    /// (le decoupage 65 % / 35 %, voir le module) ; au plus 65 % et 35 %, l'indemnite entiere.
    fn reduction(self) -> Coefficient {
        let logement = if self.loge { Coefficient::centiemes(65) } else { Coefficient::ZERO };
        logement + self.repas.reduction()
    }
}

/// La limite d'un jour a l'etranger `limite`, reduite de ce que le salarie a eu gratuitement ce jour-la (`gratuites`), au
/// centime (« les taux des indemnités de mission sont réduits de 65 % […], de 17,5 % […] et de 35 % […] ») ; les
/// reductions s'ajoutent (le decoupage 65 % / 35 %, voir le module) : loge et nourri aux deux repas, il ne reste rien.
pub fn reduite(limite: Montant, gratuites: Gratuites) -> Montant {
    (limite * (Coefficient::UN - gratuites.reduction())).au_centime()
}

fn pas_un_lieu(code: &str) -> socle::echec::Echec {
    socle::refus!("« {} » n'est pas un lieu de la table des indemnités de mission à l'étranger.", code)
}

/// Les lieux a l'etranger que le choix « Lieu » d'une ligne de frais propose : `(code, nom)`, par nom. Un pays se nomme
/// comme la liste des pays du logiciel (`socle::pays`) ; une ville, par `villes.json`, suivie de son pays. Un code que ni
/// l'une ni l'autre ne nomme (un Etat disparu, une ligne d'avant 2006) n'est pas propose.
pub fn lieux() -> R<Vec<(LieuDeMission, String)>> {
    let t = tables()?;
    let mut out = Vec::new();
    for code in t.indemnites.keys() {
        let nom = match t.villes.get(code) {
            Some((ville, pays)) => socle::pays::du_code(pays)?.map(|p| format!("{} ({})", ville, p.nom)),
            None => socle::pays::du_code(code.texte())?.map(|p| p.nom),
        };
        if let Some(n) = nom {
            out.push((code.clone(), n));
        }
    }
    out.sort_by_key(|(_, n)| socle::texte::sans_accent(n).to_lowercase());
    Ok(out)
}

/// Le nom d'un lieu de la table, tel que `lieux` le propose.
pub fn nom(code: &LieuDeMission) -> R<Option<String>> {
    Ok(lieux()?.into_iter().find(|(c, _)| c == code).map(|(_, n)| n))
}

/// DEUX TABLES RELEVEES, relues comme le moteur les lit (`moteur-atelier releve-missions`) : le nombre de lieux de la table des
/// indemnites et de taux de chancellerie, ou ce qui ne se lit pas. Une table vide refuse.
pub fn verifier(indemnites: &str, change: &str) -> R<(usize, usize)> {
    let t = construire_de(indemnites, change, &lire_texte("villes.json")?)?;
    let taux: usize = t.change.values().map(Vec::len).sum();
    if t.indemnites.is_empty() || taux == 0 {
        return Err(socle::echec::refus("Une table relevée n'a aucune ligne lisible : rien n'est remplacé."));
    }
    Ok((t.indemnites.len(), taux))
}

/// CE QU'UNE PAIE PEUT LIRE D'UNE TABLE DATEE (`indemnites.csv`, `change.csv`) : pour chaque lieu (`cles` : les colonnes
/// qui le designent), les lignes en vigueur a partir de `depuis` -- celles qui prennent effet ce jour ou apres, et la plus
/// recente d'avant, qui vaut encore ce jour-la (`en_vigueur`) ; une ligne sans date lisible, que `construire_de` ne lit
/// pas, non plus. Le reste ne se lit plus et ne se livre pas ; la table
/// relevee entiere se depose dans les sources (`moteur-atelier releve-missions`). L'en-tete et l'ordre des lignes restent.
pub fn pour_les_paies(texte: &str, cles: &[&str], depuis: &Jour) -> R<String> {
    let mut lignes = texte.split_inclusive('\n');
    let tete_brute = en_tete_relevee(&mut lignes)?;
    let tete = champs(tete_brute);
    let col = |nom: &str| tete.iter().position(|c| *c == nom).ok_or_else(|| socle::refus!("table des missions : la colonne « {} » manque.", nom));
    let c_cles: Vec<usize> = cles.iter().map(|c| col(c)).collect::<R<_>>()?;
    let c_date = col("date")?;
    // Chaque ligne, avec son lieu et sa date quand elle les ecrit (une ligne a qui il en manque ne se lit pas).
    let lues: Vec<(&str, Option<(String, Jour)>)> = lignes
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let c = champs(l);
            let lieu = c_cles.iter().map(|i| c.get(*i).copied()).collect::<Option<Vec<_>>>().map(|v| v.join(";"));
            (l, lieu.zip(c.get(c_date).and_then(|d| Zone::lue(d, JourEcrit).valeur())))
        })
        .collect();
    // Pour chaque lieu, la date de la ligne qui vaut le jour `depuis`.
    let mut au_depart: HashMap<&str, Jour> = HashMap::new();
    for (cle, d) in lues.iter().filter_map(|(_, lue)| lue.as_ref()) {
        if d <= depuis {
            let e = au_depart.entry(cle.as_str()).or_insert(*d);
            if *d > *e {
                *e = *d;
            }
        }
    }
    let mut out = String::from(tete_brute);
    for (l, lue) in &lues {
        if lue.as_ref().is_some_and(|(cle, d)| d >= depuis || au_depart.get(cle.as_str()) == Some(d)) {
            out.push_str(l);
        }
    }
    Ok(out)
}

