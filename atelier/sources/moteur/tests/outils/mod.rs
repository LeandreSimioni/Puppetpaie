//! Les aides des tests, écrites une fois : les dossiers, les oracles, les compagnies, la route en sous-processus et son
//! bac à sable, les lecteurs de DSN, l'AEM, le faux serveur HTTP, le faux mandataire.
//!
//! Déclaré par chaque `main.rs` de groupe (`#[path = "../outils/mod.rs"] mod outils;`) et par les fichiers seuls
//! (`#[path = "outils/mod.rs"] mod outils;`).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

// ------------------------------------------------------------------ les dossiers

/// Les données livrées (`logiciel/donnees`).
pub fn code_livre() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees")
}

pub fn copier(src: &Path, dst: &Path) {
    ::routes::brancher();
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let (s, d) = (e.path(), dst.join(e.file_name()));
        if s.is_dir() {
            copier(&s, &d);
        } else {
            std::fs::copy(&s, &d).unwrap();
        }
    }
}

/// Une INSTALLATION : `<dossier>/logiciel/` avec les données livrées et `VERSION`. La mise à jour est la sienne
/// (`<dossier>/maj/`) ; un `moteur` la trouve par `PUPPETPAIE_CODE` = `code_de(<dossier>)`. Rend `<dossier>`.
pub fn installation(dossier: &Path, version: &str) -> PathBuf {
    copier(&code_livre(), &dossier.join("logiciel").join("donnees"));
    std::fs::write(dossier.join("logiciel").join("VERSION"), format!("{}\n", version)).unwrap();
    dossier.to_path_buf()
}

/// Le `PUPPETPAIE_CODE` d'une installation.
pub fn code_de(installation: &Path) -> String {
    installation.join("logiciel").join("donnees").display().to_string()
}

fn neuf(d: PathBuf) -> PathBuf {
    // Ce que pose toute commande du moteur avant de toucher a un engagement : le lecteur de ce qui est parti.
    ::routes::brancher();
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `CARGO_TARGET_TMPDIR/<fichier>/<test>`, vidé puis créé : le dossier d'un test, à lui seul.
pub fn dossier_de_test(fichier: &str, test: &str) -> PathBuf {
    neuf(Path::new(env!("CARGO_TARGET_TMPDIR")).join(fichier).join(test))
}

/// `CARGO_TARGET_TMPDIR/<nom>-<pid>`, vidé puis créé : un modèle monté une fois par processus (sous un `OnceLock`), puis
/// seulement lu ou recopié.
pub fn dossier_du_processus(nom: &str) -> PathBuf {
    neuf(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{}-{}", nom, std::process::id())))
}

/// `CARGO_TARGET_TMPDIR/uniques/<pid>-<n>-<nom>` : un fichier que nul autre appel, ni autre processus, ne prend.
pub fn chemin_unique(nom: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("uniques");
    std::fs::create_dir_all(&d).unwrap();
    d.join(format!("{}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst), nom))
}

/// Les lignes du journal des envois de la compagnie `racine`, telles que le moteur les lit (`envois::journal::lu`).
pub fn journal(racine: &Path) -> Value {
    serde_json::to_value(envois::journal::lu(racine).unwrap().lignes.as_slice()).unwrap()
}

pub fn lire(racine: &Path, rel: &str) -> Value {
    serde_json::from_slice(&std::fs::read(racine.join(rel)).unwrap()).unwrap_or_else(|e| panic!("{} illisible : {}", rel, e))
}

/// La paie ecrite de `mois` du contrat du salarie `salarie` (le premier qu'il a dans le mois, ou celui du numero
/// `numero`), telle que `paies/<mois>.json` la porte (`presente`) ; `Null` s'il n'en a pas.
pub fn paie_ecrite(racine: &Path, mois: &str, salarie: &str, numero: Option<&str>) -> Value {
    let f = lire(racine, &format!("paies/{}.json", mois));
    f["paies"].as_array().into_iter().flatten().find(|e| e["salarie"] == salarie && numero.is_none_or(|n| e["numero"] == n)).map(|e| e["presente"].clone()).unwrap_or(Value::Null)
}

/// LA CARTE DE `salarie` OUVERTE AU MOIS `mois`, comme d'un clic : l'aperçu de cette carte rend sa paie entière.
pub fn carte_ouverte(racine: &Path, mois: &str, salarie: &str, jour: &str) -> Value {
    let id = serde_json::to_value(adresse(racine, le_mois(mois), salarie, None)).unwrap();
    let a = route(racine, "apercu", serde_json::json!({"mois": mois, "engagement": id}), jour);
    reussi(&a)["paies"][0].clone()
}

/// LA PAIE DE LA CARTE DE `salarie` telle que le calcul de l'ecran la fait (`engagement::paies_de_la_saisie`), dans sa forme
/// canonique : ses lignes, ses taux et ses totaux, que la carte ouverte ne redit pas.
pub fn paie_calculee(racine: &Path, mois: &str, salarie: &str, jour: &str) -> Value {
    let ctx = mur::contexte(racine, Some(le_jour(jour))).unwrap();
    let vue = engagement::vue_requise(&ctx.lu, le_mois(mois)).unwrap();
    let compagnie = engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let s = engagement::paies_de_la_saisie(&ctx, &compagnie, &vue, &[]).unwrap();
    s.paies.iter().map(|p| socle::ecriture::en_valeur(&p.canon().unwrap())).find(|p| p["salarie"]["cle"] == salarie).expect("la paie de la carte")
}

/// La ligne de rubrique `code` d'une paie (`paie_calculee`, `paie_ecrite`).
pub fn ligne_de_paie(p: &Value, code: &str) -> Option<Value> {
    p["remuneration"].as_array()?.iter().find(|l| l["code"] == code).cloned()
}

/// Le taux d'une ligne de paie, en euros par unite.
pub fn taux_de_la_ligne(l: &Value) -> socle::grandeurs::MontantUnitaire {
    grandeur(l["paiement"].as_object().unwrap().values().next().unwrap()[1].as_str().unwrap())
}

pub fn ecrire(racine: &Path, rel: &str, v: &Value) {
    let p = racine.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, serde_json::to_vec_pretty(v).unwrap()).unwrap();
}

/// Une fiche de la configuration datee, lue par sa forme `F` (`droit::fiche::FicheDatee`) au `jour`.
pub fn fiche_au<F: droit::fiche::FicheDatee>(datee: &Value, jour: socle::date::Jour) -> Value {
    socle::ecriture::en_valeur(&socle::forme::lire::<F>(datee, "test").unwrap().au(&jour))
}

/// Le mois que le test ecrit (`AAAA-MM`), lu par sa forme.
pub fn le_mois(ecrit: &str) -> socle::mois::Mois {
    socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le mois du test").unwrap()
}

/// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
pub fn le_jour(ecrit: &str) -> socle::date::Jour {
    socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
}

/// La fiche datee d'une compagnie de test : chaque valeur de `plate` de tout temps (`droit::fiche::dater`), ses notes `_…`
/// telles quelles.
pub fn datee(plate: &Value) -> Value {
    Value::Object(plate.as_object().unwrap().iter().map(|(k, v)| (k.clone(), if k.starts_with('_') { v.clone() } else { serde_json::json!([{"valeur": v}]) })).collect())
}

/// Les noms des fichiers d'un dossier, triés (vide s'il n'existe pas).
pub fn noms(dossier: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dossier).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

// ------------------------------------------------------------------ les compagnies

pub mod compagnie {
    use super::*;

    /// La compagnie réduite aux engagements de `salaries` (leur nom dans la saisie), dans chaque mois : un cas qui ne
    /// regarde qu'eux ne calcule pas les autres.
    pub fn seulement(racine: &Path, salaries: &[&str]) {
        for f in std::fs::read_dir(racine.join("engagements")).unwrap().flatten() {
            let rel = format!("engagements/{}", f.file_name().to_string_lossy());
            let mut mois = super::lire(racine, &rel);
            if let Some(l) = mois["engagements"].as_array_mut() {
                l.retain(|e| salaries.iter().any(|s| e["salarie"] == *s));
            }
            super::ecrire(racine, &rel, &mois);
        }
    }

}

/// La saisie de `mois` telle que ses engagements la montrent (`engagement::vue_requise`).
pub fn saisie(racine: &Path, mois: socle::mois::Mois) -> Value {
    socle::ecriture::en_valeur(&engagement::vue_requise(&mur::lu(racine).unwrap(), mois).unwrap())
}

/// « Valider l'engagement » sur la carte du premier engagement en saisie de `salarie` que l'ecran de `mois` montre,
/// telle qu'elle est enregistree (son adresse).
pub fn valider_la_carte(racine: &Path, mois: socle::mois::Mois, salarie: &str, jour: &str) -> Value {
    let vue = socle::ecriture::en_valeur(&stock(racine).vue_du_mois(mois).unwrap().unwrap());
    let es = vue["engagements"].as_array().unwrap();
    let k = es.iter().position(|e| e["salarie"] == salarie && e["valide"].is_null()).expect("une carte en saisie");
    route(racine, "valider-engagement", json!({"mois": mois, "engagement": adresse_a(racine, mois, k)}), jour)
}

/// La valeur d'une case telle que la porte la prend : une ligne de la vue porte l'etiquette de sa forme (`forme`), que
/// le moteur ecrit lui-meme et que l'appelant ne donne pas (`engagement::ligne::LigneDonnee`).
fn a_la_porte(case: &str, v: &Value) -> Value {
    match (case, v) {
        ("lignes", Value::Array(ls)) => Value::Array(
            ls.iter()
                .map(|l| {
                    let mut l = l.clone();
                    l.as_object_mut().expect("une ligne").remove("forme");
                    l
                })
                .collect(),
        ),
        _ => v.clone(),
    }
}

/// LA CARTE `saisie` ECRITE D'UN APPEL (`enregistrer-saisie`) : sur l'engagement `engagement` (son adresse), ou sur une
/// carte neuve de sa nature ; sa nature, son salarie, chaque case qu'elle dit, puis, d'un second appel, chaque case du
/// brouillon qu'elle ne dit pas, videe. Rend la derniere reponse, ou le premier refus.
pub fn saisir(racine: &Path, mois: &str, engagement: Option<&Value>, saisie: &Value, jour: &str) -> Value {
    let s = saisie.as_object().expect("une carte");
    let carte = match engagement.filter(|e| !e.is_null()) {
        Some(id) => json!({"ecrite": id}),
        None => json!({"neuve": s["nature"]}),
    };
    let mut changements: Vec<Value> = vec![json!({"case": "nature", "valeur": s["nature"]})];
    if let Some(x) = s.get("salarie") {
        changements.push(json!({"case": "salarie", "valeur": x}));
    }
    // Ce que la vue d'un mois deduit, ou dit de l'engagement ecrit, n'est pas une case (`engagement::saisie::Groupe`).
    let pas_une_case = ["nature", "salarie", "jours_contrat", "date_modification", "avant", "valide", "importe"];
    // Une carte de la vue ecrit chacune de ses cases, nulle quand elle ne dit rien (celles d'une autre nature comprises) :
    // une case nulle ne se change pas.
    changements.extend(s.iter().filter(|(k, v)| !pas_une_case.contains(&k.as_str()) && !v.is_null()).map(|(k, v)| json!({"case": k, "valeur": a_la_porte(k, v)})));
    let r = route(racine, "enregistrer-saisie", json!({"mois": mois, "carte": carte, "changements": changements}), jour);
    if r["ok"] != json!(true) {
        return r;
    }
    let restes: Vec<Value> = r["resultat"]["brouillon"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(k, v)| *k != "nature" && !v.is_null() && s.get(k.as_str()).is_none_or(Value::is_null))
        .map(|(k, _)| json!({"case": k, "valeur": null}))
        .collect();
    if restes.is_empty() {
        return r;
    }
    route(racine, "enregistrer-saisie", json!({"mois": mois, "carte": {"ecrite": r["resultat"]["engagement"]}, "changements": restes}), jour)
}

/// « MODIFIER L'ENGAGEMENT » `engagement` (son adresse) de `mois` : chaque case que `cases` dit, posee (`null` la vide),
/// dans son brouillon (`enregistrer-saisie`), puis le brouillon ecrit (`modifier-engagement`), avec `confirme` et `jour` ;
/// rend le premier refus, ou la reponse de `modifier-engagement`. Ce que la vue d'un mois deduit, ou dit de l'engagement
/// ecrit, n'est pas une case : `cases` peut etre une carte de la vue, renvoyee ; elle ecrit chacune de ses cases, nulle
/// quand elle ne dit rien (celles d'une autre nature comprises), et une case nulle ne se change pas.
pub fn modifier(racine: &Path, mois: &str, engagement: &Value, cases: &Value, confirme: bool, jour: Option<u32>, date: &str) -> Value {
    let pas_une_case = ["jours_contrat", "date_modification", "avant", "valide", "importe"];
    let changements: Vec<Value> = cases
        .as_object()
        .expect("des cases")
        .iter()
        .filter(|(k, v)| !pas_une_case.contains(&k.as_str()) && !v.is_null())
        .map(|(k, v)| json!({"case": k, "valeur": a_la_porte(k, v)}))
        .collect();
    let r = route(racine, "enregistrer-saisie", json!({"mois": mois, "carte": {"ecrite": engagement}, "changements": changements}), date);
    if r["ok"] != json!(true) {
        return r;
    }
    route(racine, "modifier-engagement", json!({"mois": mois, "engagement": engagement, "confirme": confirme, "jour": jour}), date)
}

/// LA CARTE `saisie` ECRITE CASE PAR CASE (`saisir`) PUIS VALIDEE (`valider-engagement`) : rend la reponse de la
/// validation, ou le premier refus.
pub fn valider(racine: &Path, mois: &str, engagement: Option<&Value>, saisie: &Value, jour: &str) -> Value {
    let r = saisir(racine, mois, engagement, saisie, jour);
    if r["ok"] != json!(true) {
        return r;
    }
    route(racine, "valider-engagement", json!({"mois": mois, "engagement": r["resultat"]["engagement"]}), jour)
}

/// L'adresse (`engagement::stock::AdresseDeLaCarte`) de la carte du premier engagement de `salarie` dans l'ecran de
/// `mois` (de numero `numero` s'il est dit).
pub fn adresse(racine: &Path, mois: socle::mois::Mois, salarie: &str, numero: Option<&str>) -> engagement::stock::AdresseDeLaCarte {
    let vue = socle::ecriture::en_valeur(&stock(racine).vue_du_mois(mois).unwrap().unwrap());
    let k = vue["engagements"].as_array().unwrap().iter().position(|e| e["salarie"] == salarie && numero.is_none_or(|n| e["numero"] == n)).expect("la carte");
    adresse_a(racine, mois, k)
}

/// CE QUE LE CONTRAT DE `salarie` A A FAIRE dans la boite des contrats (`signature-apercu`) : la part que son
/// papier ajoute, coche, aux boutons qui le font partir (`contrats`, `avenants`), et ce qui le note signe d'un clic sur sa
/// pastille (`recus`) ; aucune, il est a jour : signe, il se renvoie ou se note non signe, et rien n'est a faire. Une boite
/// sans contrat n'a pas de rangs.
pub fn part_du_salarie(boite: &Value, salarie: &str) -> Option<Value> {
    let papiers = boite["rangs"].as_array().into_iter().flatten().flat_map(|r| r["papiers"].as_array().into_iter().flatten());
    papiers
        .map(|p| {
            let part = &p["coche"]["part"];
            let dits = [("contrats", &part["contrats"]), ("avenants", &part["avenants"]), ("recus", &p["change"]["charge"]["recus"])];
            Value::Object(dits.into_iter().filter(|(_, v)| v.is_array()).map(|(k, v)| (k.to_string(), v.clone())).collect())
        })
        .find(|p| p.as_object().into_iter().flat_map(|o| o.values()).flat_map(|v| v.as_array().into_iter().flatten()).any(|x| x["salarie"] == salarie))
}

/// L'adresse de la carte de `salarie` dans l'ecran de `mois` dont le contrat commence le jour `debut` (`Carte::debut_lu`,
/// aucun : une carte sans debut ni jours).
pub fn adresse_du(racine: &Path, mois: socle::mois::Mois, salarie: &str, debut: Option<&str>) -> engagement::stock::AdresseDeLaCarte {
    let objets = stock(racine).du_mois(mois).unwrap();
    let o = objets
        .iter()
        .find(|o| o.carte().salarie.as_ref().is_some_and(|s| s.as_str() == salarie) && o.carte().debut_lu() == debut.map(le_jour))
        .expect("la carte");
    engagement::stock::AdresseDeLaCarte::de_l_engagement(o, mois).expect("son numéro")
}

/// L'adresse de la `k`-ieme carte de l'ecran de `mois`.
pub fn adresse_a(racine: &Path, mois: socle::mois::Mois, k: usize) -> engagement::stock::AdresseDeLaCarte {
    engagement::stock::AdresseDeLaCarte::de_l_engagement(&stock(racine).du_mois(mois).unwrap()[k], mois).expect("son numéro")
}

/// Le stock des engagements de la compagnie de `racine`, tel que ses fichiers le disent maintenant.
pub fn stock(racine: &Path) -> std::sync::Arc<engagement::stock::Stock> {
    engagement::stock::Stock::du_dossier(racine, &mur::catalogues(racine)).unwrap()
}

/// Le rejeu d'un scenario du banc d'essai et le releve de ses sorties.
pub mod rejeu;

// ------------------------------------------------------------------ la route

/// Les variables qu'aucun sous-processus de test n'hérite du poste : les secrets, le bac à sable des incidents, le code.
pub const RETIREES: [&str; 7] =
    ["COURRIEL_COMPTE", "COURRIEL_MOTDEPASSE", "NET_ENTREPRISES_MOTDEPASSE", "URSSAF_MOTDEPASSE", "PUPPETPAIE_INCIDENTS", "PUPPETPAIE_MOTDEPASSE", "PUPPETPAIE_CODE"];

/// Le bac à sable d'un `moteur` lancé par un test : la compagnie, une clé de poste qui n'existe pas, le jour ; aucun secret du
/// poste ; le code copié à côté (`compagnie::avec_le_code`) s'il y en a un.
pub fn bac_a_sable(c: &mut Command, racine: &Path, jour: &str) {
    for v in RETIREES {
        c.env_remove(v);
    }
    c.env("PUPPETPAIE_AUJOURDHUI", jour).env("PUPPETPAIE_DONNEES", racine).env("PUPPETPAIE_CLE", racine.join("pas-de-cle"));
    // Les reglages des autres programmes du poste (l'appli Claude, `compagnie::claude`) : ceux du bac a sable.
    let configuration = racine.join("configuration-du-poste");
    c.env("XDG_CONFIG_HOME", &configuration).env("APPDATA", &configuration);
    let code = racine.parent().map(|p| p.join("donnees"));
    if let Some(code) = code.filter(|c| c.is_dir()) {
        c.env("PUPPETPAIE_CODE", code);
    }
}

/// `moteur route` dans un sous-processus : la réponse entière (`{"ok", "relire", "resultat"}` ou `{"ok": false, "relire", "refus"}`).
pub fn route(racine: &Path, nom: &str, charge: Value, jour: &str) -> Value {
    route_avec(racine, nom, charge, jour, &[])
}

/// La même, avec des variables posées par le cas après le bac à sable (une boîte factice, un autre `PUPPETPAIE_AUJOURDHUI`…).
pub fn route_avec(racine: &Path, nom: &str, charge: Value, jour: &str, env: &[(&str, &str)]) -> Value {
    let mut c = Command::new(env!("CARGO_BIN_EXE_moteur"));
    c.args(["route", "--racine", racine.to_str().unwrap(), "--date", jour]).stdin(Stdio::piped()).stdout(Stdio::piped());
    bac_a_sable(&mut c, racine, jour);
    c.envs(env.iter().copied());
    let mut p = c.spawn().unwrap();
    p.stdin.take().unwrap().write_all(json!({"route": nom, "charge": charge}).to_string().as_bytes()).unwrap();
    let sortie = p.wait_with_output().unwrap().stdout;
    serde_json::from_slice(&sortie).unwrap_or_else(|e| panic!("reponse illisible ({}) : {}", e, String::from_utf8_lossy(&sortie)))
}

/// LE POIDS LE PLUS LOURD D'UNE REPONSE que la page lit en chemin, en caracteres (Leandre, 12/12/2026 : « est-ce qu'on
/// est oblige d'avoir 200 000 caracteres juste pour faire une page ? »). Il ne fait que descendre, vers 20 000 : la plus
/// lourde, `mois` de l'Hotel de Bourgogne, en fait 47 000 le 23/12/2026.
pub const POIDS_D_UNE_REPONSE: usize = 60_000;

/// LA PLUS LONGUE LISTE DE CHOIX qu'une reponse porte (AGENTS, « On ne charge que ce qu'on ouvre » : « une liste fermee
/// y est sa valeur et son libelle […] : ses choix se lisent quand on l'ouvre ») : au-dela, ses choix se lisent par la
/// route `liste` quand on l'ouvre.
pub const CHOIX_D_UNE_LISTE: usize = 30;

/// CE QU'UNE REPONSE `r` DE LA ROUTE `nom`, que la page lit en chemin, porte de trop : son poids s'il passe
/// `POIDS_D_UNE_REPONSE`, et chaque liste de choix (`choix`) plus longue que `CHOIX_D_UNE_LISTE`, par son chemin.
pub fn trop_lourde(nom: &str, r: &Value) -> Vec<String> {
    fn listes(v: &Value, chemin: &str, out: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                for (k, x) in o {
                    let ici = format!("{}.{}", chemin, k);
                    if let (true, Some(a)) = (k == "choix", x.as_array()) {
                        if a.len() > CHOIX_D_UNE_LISTE {
                            out.push(format!("{} : {} choix", ici, a.len()));
                        }
                    }
                    listes(x, &ici, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| listes(x, &format!("{}[]", chemin), out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let poids = r.to_string().chars().count();
    if poids > POIDS_D_UNE_REPONSE {
        out.push(format!("{} caractères", poids));
    }
    listes(r, "", &mut out);
    out.into_iter().map(|t| format!("{} : {}", nom, t)).collect()
}

pub fn reussi(r: &Value) -> &Value {
    assert_eq!(r["ok"], json!(true), "une reussite etait attendue : {}", r);
    &r["resultat"]
}

/// LES LIGNES D'UN ETAT TEL QU'IL SE LIT (`exporter`, `exporter-apercu`) : chacune ses cellules sous le libelle de leur
/// colonne, un nombre redevenu lisible (`en_nombre`), et celles qui la detaillent sous `detail` ; puis son total general. Un
/// etat large se montre en plusieurs tableaux des memes rangees : ils se rejoignent.
pub fn lignes_de_l_etat(resultat: &Value) -> (Vec<Value>, Value) {
    let tableaux = resultat["tableaux"].as_array().unwrap_or_else(|| panic!("un etat a ses tableaux : {}", resultat));
    let (mut lignes, mut total): (Vec<Value>, Value) = (Vec::new(), Value::Null);
    for (i, premiere) in tableaux.iter().flat_map(|t| t["rangees"].as_array().unwrap()).take(tableaux[0]["rangees"].as_array().unwrap().len()).enumerate() {
        let cellules: serde_json::Map<String, Value> = tableaux
            .iter()
            .flat_map(|t| t["colonnes"].as_array().unwrap().iter().zip(t["rangees"][i]["cellules"].as_array().unwrap()))
            .map(|(c, v)| (c["libelle"].as_str().unwrap().to_string(), if c["a_droite"] == json!(true) { en_nombre(v) } else { v.clone() }))
            .collect();
        match premiere["sorte"].as_str().unwrap() {
            "ligne" => lignes.push(Value::Object(cellules)),
            "detail" => {
                let sienne = lignes.last_mut().unwrap().as_object_mut().unwrap();
                sienne.entry("detail").or_insert_with(|| json!([])).as_array_mut().unwrap().push(Value::Object(cellules));
            }
            "total_general" => total = Value::Object(cellules),
            _ => {}
        }
    }
    (lignes, total)
}

/// Un nombre que l'ecran ecrit (« 1 540,04 »), tel que `grandeur` le lit ; `null` pour une cellule que la source ne dit pas.
fn en_nombre(v: &Value) -> Value {
    match v.as_str() {
        Some("—") | None => Value::Null,
        Some(s) => json!(s.chars().filter(|c| !c.is_whitespace()).collect::<String>().replace(',', ".")),
    }
}

/// Un refus : (classe, phrase).
pub fn refus(r: &Value) -> (String, String) {
    assert_eq!(r["ok"], json!(false), "un refus etait attendu : {}", r);
    (r["refus"]["classe"].as_str().unwrap_or_default().to_string(), r["refus"]["phrase"].as_str().unwrap_or_default().to_string())
}

// ------------------------------------------------------------------ lire une DSN

/// La grandeur qu'un texte d'une reponse ou d'un exemple ecrit (« 14.90 »), son echelle gardee.
pub fn grandeur<G: socle::grandeurs::Grandeur>(s: &str) -> G {
    socle::grandeurs::lu::en_texte(s).unwrap_or_else(|_| panic!("nombre illisible : {:?}", s))
}

/// Un nombre à virgule d'une charge ou d'un fichier, écrit en texte (`nombre("151.67")`) : le JSON le garde tel quel
/// (`arbitrary_precision`), sans passer par un flottant.
pub fn nombre(t: &str) -> Value {
    serde_json::from_str(t).unwrap_or_else(|_| panic!("nombre illisible : {:?}", t))
}

/// Les rubriques d'une DSN, dans l'ordre : (code, valeur sans apostrophes).
pub fn paires(dsn: &str) -> Vec<(String, String)> {
    dsn.lines().filter_map(|l| l.trim().split_once(',')).map(|(k, v)| (k.to_string(), v.trim().trim_matches('\'').to_string())).collect()
}

/// La première valeur de la rubrique.
pub fn valeur(v: &[(String, String)], rubrique: &str) -> Option<String> {
    v.iter().find(|(k, _)| k == rubrique).map(|(_, x)| x.clone())
}

/// Les valeurs de `rubrique` qui suivent chaque `apres` = `code` dans `v`, jusqu'au bloc suivant de la meme rubrique.
pub fn sous(v: &[(String, String)], apres: &str, code: &str, rubrique: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut dedans = false;
    for (k, x) in v {
        if k == apres {
            dedans = x == code;
        } else if dedans && k == rubrique {
            out.push(x.clone());
        }
    }
    out
}

pub fn porte(dsn: &str, rubrique: &str) -> bool {
    dsn.lines().any(|l| l.trim().starts_with(&format!("{},", rubrique)))
}

/// Le bloc 30 de l'individu `nom` (30.002) et tout ce qui le suit jusqu'à l'individu suivant.
pub fn individu(dsn: &str, nom: &str) -> Vec<(String, String)> {
    let (mut dedans, mut out) = (false, Vec::new());
    for (k, v) in paires(dsn) {
        if k == "S21.G00.30.001" {
            dedans = false;
        }
        if k == "S21.G00.30.002" {
            dedans = v == nom;
        }
        if dedans {
            out.push((k, v));
        }
    }
    out
}

/// Le bloc 40 du contrat `numero` et ses versements, jusqu'au contrat ou à l'individu suivant.
pub fn contrat(dsn: &str, numero: &str) -> Vec<(String, String)> {
    let lignes = paires(dsn);
    let n = lignes.iter().position(|(k, v)| k == "S21.G00.40.009" && v == numero).unwrap_or_else(|| panic!("pas de contrat {}", numero));
    let i = lignes[..n].iter().rposition(|(k, _)| k == "S21.G00.40.001").expect("le 40.001 du contrat");
    let fin = lignes[n + 1..].iter().position(|(k, _)| k == "S21.G00.40.001" || k == "S21.G00.30.001").map_or(lignes.len(), |p| n + 1 + p);
    lignes[i..fin].to_vec()
}

/// Le versement du contrat `numero` : du 50.001 qui précède son 51.010 au versement suivant.
pub fn versement(dsn: &str, numero: &str) -> Vec<(String, String)> {
    let lignes = paires(dsn);
    let mut debut = None;
    for (i, (k, v)) in lignes.iter().enumerate() {
        if k == "S21.G00.50.001" {
            debut = Some(i);
        }
        if k == "S21.G00.51.010" && v == numero {
            let d = debut.expect("un versement avant ses remunerations");
            let fin = lignes[d + 1..].iter().position(|(k, _)| k == "S21.G00.50.001").map_or(lignes.len(), |p| d + 1 + p);
            return lignes[d..fin].to_vec();
        }
    }
    panic!("aucun versement du contrat {} dans la DSN", numero)
}

/// Un enregistrement AEM de 1000 caractères aux offsets que lit `import/dsn_aem.rs` ; `zones` : ce que le cas ajoute
/// (`(0, "AEMEDIC2")`, `(36, "000123")`, le Siret en 50…).
pub fn aem(zones: &[(usize, &str)], nir: &str, debut: &str, fin: &str, objet: &str) -> String {
    let mut l = vec![' '; 1000];
    let nir = format!("{}46", nir);
    let communes = [
        (300, "BRIOCHE"),
        (325, "FANCHON"),
        (375, nir.as_str()),
        (390, "19881104"),
        (617, "N"),
        (618, debut),
        (626, "N"),
        (627, fin),
        (638, objet),
        (650, "024"),
        (653, "05"),
        (655, "00"),
        (657, "05"),
        (659, "000010000"),
        (858, fin),
    ];
    for (a, v) in zones.iter().chain(communes.iter()) {
        for (i, c) in v.chars().enumerate() {
            l[a + i] = c;
        }
    }
    l.into_iter().collect()
}

// ------------------------------------------------------------------ le faux serveur HTTP

#[path = "../../../envois/tests/outils/serveur.rs"]
pub mod serveur;
pub use serveur::*;

/// Une réponse HTTP dont le corps est ce JSON.
pub fn http_json(statut: u16, v: &Value) -> Vec<u8> {
    http(statut, "application/json", v.to_string().as_bytes())
}

/// Un faux mandataire, que l'essai nomme comme seule porte du garde-fou reseau (`disque::garde_reseau::VARIABLE`) : il
/// note la première ligne de chaque demande (`CONNECT hote:port HTTP/1.1`) et refuse ; rien ne sort de la machine.
pub fn mandataire() -> (String, Arc<Mutex<Vec<String>>>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", ecoute.local_addr().unwrap().port());
    let vus: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let v2 = vus.clone();
    std::thread::spawn(move || {
        for flux in ecoute.incoming() {
            let Ok(mut s) = flux else { continue };
            let mut tete = Vec::new();
            let mut octet = [0u8; 1];
            while !tete.ends_with(b"\r\n\r\n") {
                match s.read(&mut octet) {
                    Ok(1) => tete.push(octet[0]),
                    _ => break,
                }
            }
            v2.lock().unwrap().push(String::from_utf8_lossy(&tete).lines().next().unwrap_or("").to_string());
            let _ = s.write_all(b"HTTP/1.1 403 Refuse\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    (base, vus)
}

// ------------------------------------------------------------------ les oracles (communs aux trois crates)

#[path = "../../../socle/tests/outils/oracles.rs"]
pub mod oracles;
pub use oracles::*;
