//! LE REJEU D'UN SCENARIO ET SES SORTIES.
//!
//! Un scenario enregistre au banc d'essai (`routes/src/scenario.rs`, `atelier/outils/banc/`) est fige dans
//! `tests/donnees/scenarios/<nom>/` (`gestes.jsonl`, `pieces/`) ; `rejouer` le rejoue dans un `dossier_de_test`, dans le
//! processus du test, et `sorties` releve ce que la compagnie en a tire. `rejouer_et_comparer` compare ce releve a
//! l'oracle `tests/donnees/scenarios/<nom>/sorties.json` (reecrit par `PUPPETPAIE_REECRIRE_ORACLES=1`).
//! `rejouer_et_lire` rejoue une fois et lit la compagnie le soir de jours choisis (`Soir` : une ligne de bulletin, un bloc
//! de DSN, une case de l'ecran des etapes), sans rejouer pour chaque date.
//!
//! CE QUE LE RELEVE GARDE, fichier par fichier, sous la compagnie :
//! - les paies de chaque mois saisi, CALCULEES au dernier jour du scenario (`engagement::charger`, rien
//!   d'ecrit) : brut, net, cout, chaque ligne de cotisation, telles que le moteur les rend ;
//! - chaque `.dsn` (les mensuelles, les signalements), ligne par ligne ;
//! - chaque `.txt`, `.csv` et `.eml` (la DPAE a largeur fixe, les recapitulatifs, les traces de depot), ligne par ligne ;
//! - le texte de chaque PDF (bulletins, certificats Conges Spectacles, contrats : `fabrique_pdf::lecture::texte`), ligne par ligne ;
//! - chaque `.json` (les fiches, les compteurs, les saisies, le journal des depots, l'echeancier, la memoire de
//!   l'horloge...), tel quel ;
//! - de tout autre fichier (une archive), son empreinte.
//!
//! RIEN N'Y EST ECARTE POUR CAUSE DE HASARD : le rejeu est deterministe (le temps du moteur est fige a l'instant de
//! chaque geste et les aleas suivent une suite fixe, `socle/src/temps.rs`), deux rejeux ecrivent les memes octets. Ce
//! qui est ecarte, et pourquoi :
//! - le chemin du dossier de test, s'il apparait (un texte qui cite un chemin) : remplace par `<racine>` ;
//! - les fichiers caches (`.ouverture.json`, la
//!   trace du dernier passage de la veille) : ce ne sont pas des sorties ;
//! - les copies d'avant une ecriture (`avant/`) : seulement leur nom ;
//! - le texte d'une convention (`config/conventions/`) : s'il est, a l'octet, le texte servi ; ce texte change quand la
//!   convention change, et l'oracle n'a pas a le suivre.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{json, Map, Value};

/// Un rejeu a la fois par processus : le temps du moteur est celui du processus (`temps.rs`).
static UN_A_LA_FOIS: Mutex<()> = Mutex::new(());

/// Le dossier d'un scenario fige : `tests/donnees/scenarios/<nom>`.
pub fn scenario(nom: &str) -> PathBuf {
    super::chemin_oracle(&format!("scenarios/{}", nom))
}

/// Le scenario d'une fictive de reference : `<depot>/atelier/fictives/<nom>` (`scenario::DOSSIER_REFERENCE`).
pub fn reference(nom: &str) -> PathBuf {
    depot().join(routes::scenario::DOSSIER_REFERENCE).join(nom)
}

/// Le depot de ce checkout : ses fictives de reference, et les textes de conventions qu'il sert.
pub fn depot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Rejoue le scenario `nom` dans `dossier` (une installation neuve) ; rend le compte rendu et la racine de la compagnie
/// qu'il a ajoutee (la premiere). Un ecart avec l'enregistrement fait echouer le test.
pub fn rejouer(nom: &str, dossier: &Path) -> (routes::scenario::Rejeu, PathBuf) {
    rejouer_dossier(&scenario(nom), dossier)
}

/// `rejouer`, pour un scenario pris ailleurs que dans `tests/donnees/scenarios/` (un scenario elague par le test).
pub fn rejouer_dossier(sc: &Path, dossier: &Path) -> (routes::scenario::Rejeu, PathBuf) {
    let nom = sc.display();
    let r = un_rejeu(sc, || routes::scenario::rejouer(sc, &dossier.join("installation"), &routes::scenario::OptionsRejeu::entier()));
    assert!(r.ecarts.is_empty(), "le rejeu de {} s'ecarte de l'enregistrement :\n{}", nom, r.ecarts.join("\n"));
    let racine = r.compagnies.first().map(|(_, p)| p.clone()).unwrap_or_else(|| panic!("le scenario {} n'ajoute aucune compagnie", nom));
    (r, racine)
}

/// LIVRE le scenario `sc` tel qu'il est le soir de `jour` (`scenario::livrer`, ce que « Publier » pose) dans
/// `dossier/installation/fictives/<nom du scenario>` ; rend la racine de la fictive livree.
pub fn livrer(sc: &Path, dossier: &Path, jour: socle::date::Jour) -> PathBuf {
    let dest = dossier.join("installation").join("fictives").join(sc.file_name().unwrap());
    un_rejeu(sc, || routes::scenario::livrer(sc, &dest, Some(jour)));
    dest
}

/// UN REJEU DU SCENARIO `sc`, par `faire`, le seul chemin de tout rejeu de ce fichier (`rejouer`, `rejouer_dossier`,
/// `rejouer_et_lire`, `rejouer_et_comparer`, `livrer`) : un a la fois dans le processus ; un refus fait echouer le test ;
/// le plafond de temps d'un geste est tenu (`tenir_le_plafond`).
fn un_rejeu(sc: &Path, faire: impl FnOnce() -> socle::echec::R<routes::scenario::Rejeu>) -> routes::scenario::Rejeu {
    let _un = UN_A_LA_FOIS.lock().unwrap_or_else(|p| p.into_inner());
    let r = faire().unwrap_or_else(|m| panic!("le scenario {} ne se rejoue pas : {}", sc.display(), m.en_lignes()));
    tenir_le_plafond(sc, &r);
    // Un rejeu dont un geste s'arrete en fait moins : ce n'est pas une meilleure fois.
    if r.ecarts.is_empty() {
        tenir_le_compte(sc, &r);
    }
    r
}

/// CE QUE LE REJEU FAIT, tenu d'un lot a l'autre : la somme, sur les gestes qui ont leurs compteurs, des paies calculees,
/// des fichiers ecrits et des pieces relues (`socle::compteurs`) ; pas les baremes decodes, qu'un cache du
/// processus garde d'un test a l'autre. Le plus petit compte de ce scenario, dans ce test, est garde dans la cible (`<cible>/compte-rejeu/`) ; un rejeu qui en fait davantage echoue, avec le compte
/// de chaque sorte de geste. Un compte ne depend que du code, pas de la charge de la machine ; le temps, lui, a son
/// plafond, large (`tenir_le_plafond`).
fn tenir_le_compte(sc: &Path, r: &routes::scenario::Rejeu) {
    use socle::compteurs::Compteur as C;
    const COMPTES: [C; 3] = [C::PaiesCalculees, C::FichiersEcrits, C::PiecesDeposeesRelues];
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let dossier = tmp.join("..").join("compte-rejeu");
    // Un scenario se nomme par son chemin sous les dossiers de test et par le test qui le joue : deux tests qui rejouent
    // le meme debut ne se comparent pas l'un a l'autre.
    let chemin = sc.strip_prefix(tmp).unwrap_or(sc).components().filter_map(|c| match c { std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()), _ => None }).collect::<Vec<_>>().join("-");
    let test = std::thread::current().name().map(|n| n.replace("::", "-")).unwrap_or_default();
    let garde = dossier.join(format!("{}-{}-{}.txt", test, chemin, r.gestes.len()));
    let compte: Vec<u64> = COMPTES.iter().map(|c| r.gestes.iter().filter_map(|g| g.compteurs.as_ref()).map(|k| k.de(*c)).sum()).collect();
    // Le plus petit compte d'avant : une ligne « nom, nombre » par compteur.
    let avant: std::collections::BTreeMap<String, u64> = match std::fs::read_to_string(&garde) {
        Ok(t) => t.lines().filter_map(|l| l.split_once('\t').and_then(|(n, v)| Some((n.to_string(), v.parse().ok()?)))).collect(),
        Err(_) => std::collections::BTreeMap::new(),
    };
    let ms = |d: std::time::Duration| d.as_millis();
    let mut dit = vec![format!("compte du rejeu de {} ({} ms de gestes, pour information)", sc.display(), ms(r.temps_des_gestes()))];
    for (c, n) in COMPTES.iter().zip(&compte) {
        let a = avant.get(c.nom()).map(|a| format!("  ({} au mieux)", a)).unwrap_or_default();
        dit.push(format!("  {:<24} {:>8}{}", c.nom(), n, a));
    }
    for t in r.chronometre() {
        dit.push(format!("  {:<28} {:>4} x  {:>8} ms  (le plus long {} ms)", t.quoi, t.nombre, ms(t.total), ms(t.plus_long)));
    }
    let dit = dit.join("\n");
    eprintln!("{}", dit);
    let montes: Vec<&str> = COMPTES.iter().zip(&compte).filter(|(c, n)| avant.get(c.nom()).is_some_and(|a| **n > *a)).map(|(c, _)| c.nom()).collect();
    assert!(
        montes.is_empty(),
        "le rejeu fait davantage que sa meilleure fois ({}) ; si ce lot doit en faire davantage, effacer {} :\n{}",
        montes.join(", "),
        garde.display(),
        dit
    );
    let ecrit: String = COMPTES.iter().zip(&compte).map(|(c, n)| format!("{}\t{}\n", c.nom(), n)).collect();
    std::fs::create_dir_all(&dossier).unwrap_or_else(|e| panic!("{} : {}", dossier.display(), e));
    std::fs::write(&garde, ecrit).unwrap_or_else(|e| panic!("{} : {}", garde.display(), e));
}

/// LE PLAFOND DE TEMPS D'UN GESTE (`docs/ARCHITECTURE.md`, « On ne calcule que ce qu'on montre ») : chaque geste d'un
/// rejeu tient en 2 secondes ; un geste qui le depasse fait echouer le rejeu, nomme, avec sa duree et ses compteurs.
fn tenir_le_plafond(sc: &Path, r: &routes::scenario::Rejeu) {
    let plafond = std::time::Duration::from_secs(2);
    let lents: Vec<String> = r
        .gestes
        .iter()
        .filter(|g| g.duree > plafond)
        .map(|g| {
            let compteurs = match &g.compteurs {
                Some(c) => c.en_lignes(),
                None => "(ses compteurs : plusieurs gestes)".to_string(),
            };
            format!("geste {} ({}) : {} ms\n{}", g.n, g.quoi, socle::temps::ecrit::millisecondes_dites(g.duree), compteurs)
        })
        .collect();
    assert!(lents.is_empty(), "le rejeu de {} depasse le plafond de 2 s par geste :\n{}", sc.display(), lents.join("\n"));
}

/// UN SOIR DU REJEU : la compagnie telle qu'elle est a la fin du jour `jour`, avant le premier geste du lendemain
/// (`rejouer_et_lire`). Ce qu'un test y lit, il le lit comme l'ecran ou un salarie le lirait.
pub struct Soir<'a> {
    pub jour: String,
    pub racine: &'a Path,
}

impl Soir<'_> {
    /// Le texte du bulletin de `salarie` pour `mois` (`sorties/<mois>/envoi/Bulletin_<SALARIE>_…`), ligne a ligne ; vide
    /// s'il n'est pas encore fait.
    pub fn bulletin(&self, mois: &str, salarie: &str) -> Vec<String> {
        let envoi = self.racine.join("sorties").join(mois).join("envoi");
        let prefixe = format!("Bulletin_{}_", salarie);
        let mut noms: Vec<String> = std::fs::read_dir(&envoi)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(&prefixe) && n.ends_with(".pdf"))
            .collect();
        noms.sort();
        let Some(nom) = noms.last() else { return Vec::new() };
        let (pages, _) = fabrique_pdf::lecture::texte(&envoi.join(nom)).unwrap_or_else(|m| panic!("{} : {}", nom, m.phrase));
        let pages: Vec<String> = pages.iter().map(|t| t.lu().unwrap_or_else(|m| panic!("{} : {}", nom, m.phrase))).collect();
        pages.join("\n").lines().map(|l| l.trim_end().to_string()).collect()
    }

    /// La premiere ligne du bulletin de `salarie` pour `mois` qui contient `libelle`.
    pub fn ligne_de_bulletin(&self, mois: &str, salarie: &str, libelle: &str) -> Option<String> {
        self.bulletin(mois, salarie).into_iter().find(|l| l.contains(libelle))
    }

    /// Le bloc de l'individu `nom` dans la DSN mensuelle de `mois` (`DSN_<Mois><Annee>.dsn`, lue par les sorties du mois :
    /// en vrac, ou dans l'archive de l'exercice d'une annee close) : (rubrique, valeur), dans l'ordre ; vide si elle n'est
    /// pas encore fabriquee.
    pub fn bloc_dsn(&self, mois: socle::mois::Mois, nom: &str) -> Vec<(String, String)> {
        let f = socle::fichiers::NomDeFichier::lire(&format!("DSN_{}.dsn", mois.etiquette())).unwrap();
        let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(self.racine, mois).unwrap_or_else(|m| panic!("{} : {}", mois, m.phrase));
        let Some(octets) = sorties.octets(documents::PieceDuMois::Dsn.dossier(), &f).unwrap_or_else(|m| panic!("{} : {}", f, m.phrase)) else {
            return Vec::new();
        };
        super::individu(&octets.iter().map(|&o| o as char).collect::<String>(), nom)
    }

    /// L'etat de chaque groupe de la case `cle` du mois `mois`, tel que l'ecran des etapes le montre ce soir-la
    /// (`etat-du-mois`).
    pub fn case(&self, mois: &str, cle: &str) -> Vec<String> {
        let r = super::route(self.racine, "etat-du-mois", json!({"mois": mois}), &self.jour);
        let etapes = super::reussi(&r)["etapes"].as_array().cloned().unwrap_or_default();
        let e = etapes.iter().find(|e| e["cle"] == json!(cle)).unwrap_or_else(|| panic!("la case {} de {} manque", cle, mois)).clone();
        e["groupes"].as_array().into_iter().flatten().map(|g| g["etat"].as_str().unwrap_or_default().to_string()).collect()
    }
}

/// REJOUE le scenario `nom` UNE FOIS, et le lit le soir de chacun des `jours` (dans l'ordre) : `lire` recoit la compagnie
/// telle qu'elle est ce soir-la, puis le rejeu reprend. Un ecart avec l'enregistrement fait echouer le test.
pub fn rejouer_et_lire(nom: &str, dossier: &Path, jours: &[socle::date::Jour], mut lire: impl FnMut(&Soir)) -> (routes::scenario::Rejeu, PathBuf) {
    let mut lus = 0;
    let sc = scenario(nom);
    let r = un_rejeu(&sc, || {
        routes::scenario::rejouer_et_lire(&sc, &dossier.join("installation"), &routes::scenario::OptionsRejeu::entier(), jours, &mut |jour, r| {
            let (_, racine) = r.compagnies.first().unwrap_or_else(|| panic!("le scenario {} n'a pas encore de compagnie le {}", nom, jour.iso()));
            lire(&Soir { jour: jour.iso(), racine });
            lus += 1;
        })
    });
    assert_eq!(lus, jours.len(), "des soirs n'ont pas ete lus");
    assert!(r.ecarts.is_empty(), "le rejeu de {} s'ecarte de l'enregistrement :\n{}", nom, r.ecarts.join("\n"));
    let racine = r.compagnies.first().map(|(_, p)| p.clone()).unwrap_or_else(|| panic!("le scenario {} n'ajoute aucune compagnie", nom));
    (r, racine)
}

fn masquer(v: Value, racine: &str) -> Value {
    match v {
        Value::String(s) => Value::String(s.replace(racine, "<racine>")),
        Value::Array(a) => Value::Array(a.into_iter().map(|x| masquer(x, racine)).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, x)| (k, masquer(x, racine))).collect()),
        x => x,
    }
}

fn lignes(texte: &str, racine: &str) -> Value {
    Value::Array(texte.replace(racine, "<racine>").lines().map(|l| json!(l.trim_end())).collect())
}

/// Les fichiers d'un dossier, relatifs (barres droites), dans l'ordre des noms.
fn fichiers(base: &Path) -> Vec<String> {
    fn parcourir(base: &Path, d: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() {
                parcourir(base, &p, out);
            } else {
                out.push(p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    parcourir(base, base, &mut out);
    out.sort();
    out
}

/// LE RELEVE des sorties de la compagnie `racine`, lue au jour `jour` (le dernier du scenario).
pub fn sorties(racine: &Path, jour: socle::date::Jour) -> Value {
    let r = racine.to_string_lossy().into_owned();
    let mut par_fichier = Map::new();
    let mut avant = Vec::new();
    for rel in fichiers(racine) {
        if rel.contains("/avant/") || rel.starts_with("avant/") {
            avant.push(json!(rel));
            continue;
        }
        let p = racine.join(&rel);
        let ext = Path::new(&rel).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let octets = std::fs::read(&p).unwrap();
        let texte_de_convention = rel.starts_with(&format!("{}/", droit::texte_de_convention::CONVENTIONS));
        let v = match ext.as_str() {
            _ if texte_de_convention => {
                use droit::texte_de_convention::{DOSSIER_DU_DEPOT, FORME_SERVIE};
                let servis = super::code_livre().join("../..").join(DOSSIER_DU_DEPOT).join(FORME_SERVIE.to_string());
                let servi = std::fs::read(servis.join(p.file_name().unwrap())).unwrap();
                json!({"est_le_texte_servi": octets == servi})
            }
            // Le journal des envois : ce qu'il dit, ses lignes telles que le moteur les lit.
            "jsonl" if p == envois::journal::chemin(racine) => masquer(super::journal(racine), &r),
            "json" => masquer(serde_json::from_slice(&octets).unwrap_or_else(|e| panic!("{} illisible : {}", rel, e)), &r),
            // Les fichiers a largeur fixe sont en latin-1 : un octet, un caractere.
            "dsn" | "txt" | "csv" | "eml" => lignes(&octets.iter().map(|&o| o as char).collect::<String>(), &r),
            "pdf" => {
                let (pages, _) = fabrique_pdf::lecture::texte(&p).unwrap_or_else(|m| panic!("{} : {}", rel, m.phrase));
                let pages: Vec<String> = pages.iter().map(|t| t.lu().unwrap_or_else(|m| panic!("{} : {}", rel, m.phrase))).collect();
                lignes(&documents::avenant::normaliser(&pages.join("\n")), &r)
            }
            _ => json!({"empreinte": socle::fichiers::Empreinte::des_octets(&octets).texte()}),
        };
        par_fichier.insert(rel, v);
    }
    // Les paies de chaque mois saisi, calculees au dernier jour du scenario.
    let mut paies = Map::new();
    let ctx = mur::contexte(&racine, Some(jour)).unwrap();
    let compagnie = engagement::variables::variables_de_la_compagnie(&ctx.lu);
    assert!(ctx.a_redire().is_empty(), "une valeur attend d'etre saisie de nouveau");
    for mois in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).unwrap().mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui)).unwrap() {
        let calcul = engagement::vue_requise(&ctx.lu, mois)
            .and_then(|d| engagement::paies_de_la_saisie(&ctx, &compagnie, &d, &[]))
            .and_then(|s| s.paies.iter().map(|p| p.canon()).collect::<Result<Vec<_>, _>>())
            .map_or_else(|m| json!({"refus": m.phrase}), |v| json!({"paies": v}));
        paies.insert(mois.to_string(), masquer(calcul, &r));
    }
    json!({"paies": paies, "fichiers": par_fichier, "copies_avant": avant})
}

/// LE TEST D'UNE FICTIVE (le modele des tests de la phase 4) : rejoue le scenario `nom` dans `dossier`, releve ses
/// sorties, et les compare a l'oracle `scenarios/<nom>/sorties.json`. Rend le releve.
pub fn rejouer_et_comparer(nom: &str, dossier: &Path) -> Value {
    let (r, racine) = rejouer(nom, dossier);
    let releve = sorties(&racine, r.fin.expect("un scenario sans geste").jour_de_paris());
    super::oracle(&format!("scenarios/{}/sorties.json", nom), "", &releve);
    releve
}
