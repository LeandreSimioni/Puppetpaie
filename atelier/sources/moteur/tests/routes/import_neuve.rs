//! UNE COMPAGNIE NEUVE QUI REPREND LES BULLETINS DE SON LOGICIEL PRECEDENT. Ce que le moteur en decide :
//!
//! - l'apercu de l'import annonce, pour une fiche a creer, les anomalies que l'ecriture trouvera, et elles seules
//!   (`crate::routes::fiches::verifier_comme_a_l_ecriture`) : un nom ou une adresse que le bulletin imprime en minuscules
//!   (« Compagnie des Essais ») va dans la case qu'on lit, la forme declaree s'en derive ; il n'est pas « a mettre en
//!   majuscules » ;
//! - l'emploi imprime qui nomme un metier du catalogue, et un seul, donne a la fiche ce que le choix de ce metier
//!   donne (le code PCS-ESE : `emplois::par_intitule`) ;
//! - la nature du contrat qu'aucun bulletin n'imprime : un bulletin qui porte une marque du spectacle (numero
//!   d'objet, cotisation Congés Spectacles, due pour l'artiste ou le technicien du spectacle, D. 7121-41 du code du
//!   travail, `atelier/reference/sources/caisse-conges-affiliation/LISEZ-MOI.md`) atteste un CDDU ; sans aucune, le contrat est celui d'un permanent, sa nature se demande apres l'import
//!   (`importation-etat`, `a_dire`) et se dit par `importation-nature`, qui refuse une nature qui n'est pas d'un
//!   permanent sans rien ecrire.
//!
//! Chaque test cree sa compagnie par `compagnies::ajouter_venant`, comme le « + ».

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use routes::accueil::ajouter_venant;
use compagnie::installation::Venue;
use serde_json::{json, Value};

use crate::bulletins_fictifs::{a_heures, a_repetitions, b_cachets, page_a, page_aem, page_b, page_certificat, pdf, Aem, Certificat, A};
use crate::outils::{dossier_de_test, fiche_au, lire, reussi};

const JOUR: &str = "2026-10-03";

/// `JOUR`, en jour.
fn le_jour() -> socle::date::Jour {
    crate::outils::le_jour(JOUR)
}

fn route(racine: &Path, nom: &str, charge: Value) -> Value {
    crate::outils::route(racine, nom, charge, JOUR)
}

/// La fiche Employeur ecrite, lue au jour du test.
fn entreprise_lue(racine: &Path) -> Value {
    fiche_au::<droit::fiche::FicheEntrepriseDatee>(&lire(racine, "config/entreprise.json"), le_jour())
}

/// Les fiches des salaries ecrites, lues au jour du test.
fn salaries_lus(racine: &Path) -> Value {
    let brutes = lire(racine, "config/salaries.json");
    Value::Object(brutes.as_object().unwrap().iter().filter(|(k, _)| !k.starts_with('_')).map(|(k, v)| (k.clone(), fiche_au::<droit::fiche::FicheSalarieDatee>(v, le_jour()))).collect())
}

/// Les contrats attestes des engagements importes, chacun avec son salarie.
fn contrats_importes(racine: &Path) -> Vec<Value> {
    engagement::importe::contrats_lus(&mur::lu(racine).unwrap()).unwrap().iter().map(socle::ecriture::en_valeur).collect()
}

/// Les fichiers des engagements, tels qu'ils sont sur le disque.
fn engagements_ecrits(racine: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(racine.join("engagements"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}

fn neuve(test: &str) -> PathBuf {
    ajouter_venant(&dossier_de_test("import_neuve", test), "Compagnie des Essais", Venue::Neuve).unwrap().racine
}

/// L'artiste, au cachet, sur un spectacle (numero d'objet, Congés Spectacles) ; son adresse en minuscules.
fn artiste() -> A {
    let mut a = a_repetitions();
    a.id.adresse = ["3 impasse des Essais", "99999 VILLE FICTIVE"];
    a
}

/// Un permanent (NIR et nom inventes) : ses heures, ni numero d'objet ni Congés Spectacles.
fn permanent() -> A {
    let mut a = a_heures();
    a.id.nom = "TARTEMPION";
    a.id.prenom = "ZOE";
    a.id.nir = "185079999912388";
    a.id.code = "8";
    a.id.naissance = "14/07/1985";
    a.id.conges_spectacles = None;
    a.cotisations.retain(|c| c.2 != "CONGÉS SPECTACLES");
    a.total = ["178,03", "112,18"];
    a.cumuls[3] = ["818,03", "2 622,50"];
    a.total_verse = "818,03";
    a
}

/// Ce qui reste a dire de l'historique repris : les rangs de l'ecran de l'import sous « Nature de ces contrats », chacun
/// son geste.
fn a_dire_de(etat: &Value) -> Vec<Value> {
    etat["rangs"].as_array().map(|r| r.iter().filter(|x| x["bloc"] == json!("Nature de ces contrats")).cloned().collect()).unwrap_or_default()
}

fn deposer(racine: &Path) {
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    pdf(vec![page_a(&artiste())], &import.join("artiste.pdf"));
    pdf(vec![page_a(&permanent())], &import.join("permanent.pdf"));
}

/// Les fiches que l'apercu montre : la sorte de chacune, et son rang.
fn fiches_a_creer(apercu: &Value) -> Vec<(&'static str, &Value)> {
    let sorte = |r: &Value| match r["bloc"].as_str() {
        Some("Employeur") => Some("entreprise"),
        Some("Salariés") => Some("salarie"),
        _ => None,
    };
    apercu["rangs"].as_array().unwrap().iter().filter_map(|r| Some((sorte(r)?, r))).collect()
}

/// L'apercu annonce les anomalies que l'ecriture trouvera, et aucune sur une case que le bulletin remplit.
#[test]
fn l_apercu_annonce_ce_que_l_ecriture_trouvera() {
    let racine = neuve("apercu");
    // Sa premiere embauche dit son effectif : ses paies importees se comparent.
    let mut e = lire(&racine, "config/entreprise.json");
    e["premiere_embauche"] = json!([{"valeur": "2025-01-01"}]);
    std::fs::write(racine.join("config/entreprise.json"), serde_json::to_string_pretty(&e).unwrap()).unwrap();
    deposer(&racine);
    let apercu = reussi(&route(&racine, "importation-apercu", json!({}))).clone();
    let a_creer = fiches_a_creer(&apercu);
    assert_eq!(a_creer.len(), 3, "{}", apercu);
    for (nom, f) in &a_creer {
        assert_eq!(f["pastille"]["mots"], json!("à créer"), "{} : {}", nom, f);
    }
    let r = reussi(&route(&racine, "importer", json!({}))).clone();
    let salaries = salaries_lus(&racine);
    // Chaque fiche ecrite, telle que la route `fiche` la rend (l'anomalie de chaque case), chaque salarie tel que sa liste
    // l'ouvre.
    let cases_de = |charge: Value| -> Vec<Value> { reussi(&route(&racine, "fiche", charge)).clone()["cases"].as_array().unwrap().clone() };
    let liste = reussi(&route(&racine, "liste-salaries", json!({"archives": true}))).clone();
    let fiches_ecrites: Vec<(&Value, Vec<Value>)> = liste["rangs"].as_array().unwrap().iter().chain(liste["archives"]["rangs"].as_array().into_iter().flatten()).filter(|r| !r["ouvre"].is_null()).map(|r| (&r["titre"], cases_de(r["ouvre"]["fiche"]["charge"].clone()))).collect();
    let imprimes = [artiste(), permanent()].map(|a| format!("« {} {} »", a.id.nom, a.id.prenom));
    for (nom, f) in &a_creer {
        let cases = if *nom == "entreprise" {
            cases_de(json!({"nom": "entreprise"}))
        } else {
            fiches_ecrites.iter().find(|(titre, _)| *titre == &f["titre"]).map(|(_, cs)| cs.clone()).unwrap_or_else(|| panic!("{} non ecrit : {} {}", f["titre"], liste, r))
        };
        let fausses: Vec<&Value> = cases.iter().filter(|c| c["anomalie"]["gravite"] == json!("erreur")).collect();
        assert!(fausses.iter().all(|c| c["valeur"].is_null()), "{} : une case que le bulletin remplit est signalee : {:?}", nom, fausses);
        let ecrites: BTreeSet<String> = fausses.iter().map(|c| format!("{} : {}", c["libelle"].as_str().unwrap(), c["anomalie"]["message"].as_str().unwrap())).collect();
        // Le nom et le prenom imprimes tout en capitales : l'apercu demande lequel est le nom, ce qui n'est pas une anomalie de la fiche.
        let (demandees, annoncees): (BTreeSet<String>, BTreeSet<String>) =
            f["dit"].as_array().unwrap().iter().map(|d| d.as_str().unwrap().to_string()).partition(|d| imprimes.iter().any(|n| d.starts_with(n.as_str())));
        assert_eq!(demandees.len(), usize::from(*nom == "salarie"), "{}", f);
        assert_eq!(annoncees, ecrites, "{} : l'apercu et la fiche ecrite ne disent pas la meme chose", nom);
    }
    // L'emploi imprime « ARTISTE DRAMATIQUE » nomme un metier du catalogue : la fiche a son code PCS-ESE.
    let brioche = salaries.as_object().unwrap().values().find(|s| s["nir"] == json!("2881175999001")).unwrap();
    assert_eq!(brioche["pcs_ese"], json!("354c"), "{}", brioche);
    assert_eq!(brioche["statut"], json!("artiste"));

    // LES ECARTS DE CALCUL DE L'IMPORT PARTENT SANS RIEN QUI DESIGNE UNE PERSONNE : ni nom, prenom, NIR, naissance ou
    // adresse des fiches, ni brut, net ou cout d'une paie importee, dans ce qui partirait chez l'editeur.
    let partiraient: Vec<String> = compagnie::incidents::lire(&racine)
        .unwrap()
        .iter()
        .filter(|l| l.ou == import::ecarts::OU)
        .map(|l| socle::ecriture::json_en_ligne(&compagnie::incidents::pour_l_editeur(&racine, l)))
        .collect();
    assert!(!partiraient.is_empty(), "l'import n'a rien rapporte de ses ecarts");
    let mut interdits: Vec<String> = Vec::new();
    for s in salaries.as_object().unwrap().values() {
        for k in ["nom", "prenom", "nir", "date_naissance", "adresse", "commune"] {
            if let Some(v) = s[k].as_str().filter(|v| v.len() > 2) {
                interdits.push(v.to_string());
            }
        }
    }
    for p in engagement::importe::paies_lues(&mur::lu(&racine).unwrap()).unwrap().iter().map(socle::ecriture::en_valeur) {
        for k in ["brut", "net_a_payer", "net_imposable", "net_social", "cout_employeur"] {
            if let Some(v) = p[k].as_str() {
                interdits.extend([v.to_string(), v.replace('.', ",")]);
            }
        }
    }
    assert!(interdits.len() > 10, "{:?}", interdits);
    for texte in &partiraient {
        for x in &interdits {
            assert!(!texte.contains(x.as_str()), "« {} » partirait : {}", x, texte);
        }
    }
}

/// La nature : un CDDU pour l'artiste ; a dire pour le permanent, et seulement une nature de permanent.
#[test]
fn la_nature_d_un_contrat_de_permanent_se_demande_apres_l_import() {
    let racine = neuve("nature");
    deposer(&racine);
    reussi(&route(&racine, "importer", json!({})));
    let salaries = salaries_lus(&racine);
    let cle = |nir: &str| salaries.as_object().unwrap().iter().find(|(_, s)| s["nir"] == json!(nir)).map(|(k, _)| k.clone()).unwrap();
    let (artiste, permanent) = (cle("2881175999001"), cle("1850799999123"));
    let engagements = || contrats_importes(&racine);
    for e in engagements() {
        if e["salarie"] == json!(artiste) {
            assert_eq!(e["nature"], json!("cddu_spectacle"), "{}", e);
        }
    }
    let etat = reussi(&route(&racine, "importation-etat", json!({}))).clone();
    let a_dire = a_dire_de(&etat);
    assert_eq!(a_dire.len(), 1, "{:?}", a_dire);
    assert_eq!(a_dire[0]["gestes"][0]["charge"]["salarie"], json!(permanent));
    let natures: BTreeSet<String> = a_dire[0]["gestes"][0]["cases"][0]["choix"].as_array().unwrap().iter().map(|n| n["code"].as_str().unwrap().to_string()).collect();
    assert!(natures.contains("cdi") && natures.contains("cdd") && !natures.contains("cddu_spectacle"), "{:?}", natures);

    // Une nature qui n'est pas d'un permanent, un salarie sans contrat a dire : refus, rien n'est ecrit.
    let avant = engagements_ecrits(&racine);
    assert_eq!(route(&racine, "importation-nature", json!({"salarie": permanent, "nature": "cddu_spectacle"}))["ok"], json!(false));
    assert_eq!(route(&racine, "importation-nature", json!({"salarie": artiste, "nature": "cdi"}))["ok"], json!(false));
    assert_eq!(engagements_ecrits(&racine), avant);

    // Dire la nature d'un permanent, c'est dire que la compagnie emploie des salaries au mois : la case s'en coche.
    assert_ne!(entreprise_lue(&racine)["emploie_des_permanents"], json!(true));
    let r = reussi(&route(&racine, "importation-nature", json!({"salarie": permanent, "nature": "cdi"}))).clone();
    assert!(r["ecrits"].as_u64().unwrap() >= 1, "{}", r);
    assert_eq!(entreprise_lue(&racine)["emploie_des_permanents"], json!(true));
    assert_eq!(r["a_dire"], json!([]));
    for e in engagements() {
        if e["salarie"] == json!(permanent) {
            assert_eq!(e["nature"], json!("cdi"), "{}", e);
        }
    }
    assert!(a_dire_de(reussi(&route(&racine, "importation-etat", json!({})))).is_empty());
}

/// DEUX SPECTACLES LA MEME SEMAINE, DEUX CONTRATS (le bug : deux bulletins du meme salarie, deux numeros d'objet, des
/// dates qui se chevauchent ; le registre des contrats attestes tenait le second pour le premier, son contrat CDDU etait
/// jete, et sa nature se demandait apres l'import « reprise de ses seules DSN », CDI et CDD proposes). Le numero d'objet
/// est une rubrique du contrat (S21.G00.40.050, `norme-dsn/texte/bloc-S21.G00.40.txt`) : deux numeros, deux contrats
/// (`engagement::importe::deux_contrats`), chacun CDDU, rien a dire.
#[test]
fn deux_spectacles_aux_dates_qui_se_chevauchent_font_deux_contrats() {
    let racine = neuve("deux_spectacles");
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    let mut second = a_repetitions();
    second.numero = "8/2026";
    second.objet = Some(("999Z99999902", "Le Grand Essai"));
    second.periode = "du 20/01/2026 au 26/01/2026";
    second.dates = vec!["du 20/01/2026 au 20/01/2026, du 25/01/2026 au 26/01/2026"];
    pdf(vec![page_a(&a_repetitions())], &import.join("bulletin-1.pdf"));
    pdf(vec![page_a(&second)], &import.join("bulletin-2.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.len(), 2, "{:?}", contrats);
    assert!(contrats.iter().all(|c| c["atteste_par"] == json!("bulletin") && c["nature"] == json!("cddu_spectacle")), "{:?}", contrats);
    let objets: BTreeSet<String> = contrats.iter().map(|c| c["numero_objet"].to_string()).collect();
    assert_eq!(objets.len(), 2, "{:?}", contrats);
    assert!(a_dire_de(reussi(&route(&racine, "importation-etat", json!({})))).is_empty());
}

/// REGARDER N'EST JAMAIS REFUSE (le bug : une compagnie qui venait d'importer ses bulletins n'avait dit ni son effectif
/// ni sa premiere embauche ; `etat` refusait `EffectifAbsent`, et la Paie comme la Configuration restaient vides, case
/// de l'effectif comprise). Juste apres l'import, chaque lecture que la page fait en s'ouvrant repond.
#[test]
fn apres_l_import_les_lectures_repondent_sans_l_effectif() {
    let racine = neuve("lectures");
    deposer(&racine);
    reussi(&route(&racine, "importer", json!({})));
    for (nom, charge) in [
        ("etat", json!({})),
        ("configuration", json!({})),
        ("saisie", json!({"mois": "2026-10"})),
        ("pour-demarrer", json!({})),
        ("importation-etat", json!({})),
        ("fiche", json!({"nom": "entreprise"})),
    ] {
        let r = route(&racine, nom, charge);
        assert_eq!(r["ok"], json!(true), "{} : {}", nom, r);
    }
}

/// UNE DSN AJOUTEE APRES LES BULLETINS FINIT EN UN IMPORT (le bug : les bulletins repris d'abord, la DSN ajoutee au
/// dossier ensuite, la paie declaree d'un permanent ne rejoignait pas le contrat que ses bulletins attestaient ; il
/// fallait rejouer `importer` deux fois pour que sa nature soit dite). Les papiers de l'Hotel de Bourgogne, sans leur
/// DSN puis avec : un seul `importer` dit la nature des permanents, le suivant ne trouve rien a faire.
#[test]
fn une_dsn_ajoutee_apres_les_bulletins_finit_en_un_import() {
    let jour = "2026-01-02";
    let racine = ajouter_venant(&dossier_de_test("import_neuve", "dsn_apres"), "Compagnie des Essais", Venue::LogicielPrecedent).unwrap().racine;
    let papiers = crate::outils::rejeu::reference("fictive-hotel-de-bourgogne").join("papiers-2025");
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    let est_une_dsn = |p: &Path| p.extension().is_some_and(|e| e == "dsn");
    let pieces: Vec<PathBuf> = std::fs::read_dir(&papiers).unwrap().map(|e| e.unwrap().path()).collect();
    for p in pieces.iter().filter(|p| !est_une_dsn(p)) {
        std::fs::copy(p, import.join(p.file_name().unwrap())).unwrap();
    }
    // Trois de ses bulletins tels que des logiciels les abiment, a la place des siens, et un fichier qui n'est pas un PDF.
    for original in ["2025-01-1-009.pdf", "2025-01-2-010.pdf", "2025-01-3-011.pdf"] {
        std::fs::remove_file(import.join(original)).unwrap();
    }
    for p in std::fs::read_dir(papiers.with_file_name("papiers-difficiles")).unwrap().map(|e| e.unwrap().path()) {
        std::fs::copy(&p, import.join(p.file_name().unwrap())).unwrap();
    }
    let importer = || reussi(&crate::outils::route(&racine, "importer", json!({}), jour)).clone();
    let a_dire = || a_dire_de(reussi(&crate::outils::route(&racine, "importation-etat", json!({}), jour)));
    importer();
    let etat = reussi(&crate::outils::route(&racine, "importation-etat", json!({}), jour)).clone();
    assert!(etat.to_string().contains("110 bulletins"), "chaque bulletin se reprend, les difficiles compris : {}", etat);
    assert_eq!(a_dire().len(), 3, "les trois permanents attendent leur nature : {:?}", a_dire());
    for p in pieces.iter().filter(|p| est_une_dsn(p)) {
        std::fs::copy(p, import.join(p.file_name().unwrap())).unwrap();
    }
    importer();
    assert!(a_dire().is_empty(), "la DSN ajoutee dit la nature des permanents du premier coup");
    let encore = importer();
    assert!(encore["phrase"].to_string().contains("Rien de neuf à importer"), "un import de plus ne trouve rien a faire : {}", encore["phrase"]);
}

/// Le contrat d'un permanent paye le dernier mois repris continue : sa nature se dit avec la date de debut et le numero
/// que la DSN de l'ancien logiciel lui a donnes (S21.G00.40.001 et .009, `norme-dsn/texte/bloc-S21.G00.40.txt` ; un
/// numero ne se recalcule pas, regle 4). Sans eux, ou avec un debut que les bulletins dementent : refus, rien n'est
/// ecrit.
#[test]
fn le_contrat_d_un_permanent_qui_continue_dit_son_debut_et_son_numero() {
    let racine = neuve("continue");
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    pdf(vec![page_a(&permanent())], &import.join("permanent.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    let etat = reussi(&route(&racine, "importation-etat", json!({}))).clone();
    let x = &a_dire_de(&etat)[0];
    let cle = x["gestes"][0]["charge"]["salarie"].as_str().unwrap().to_string();
    assert!(x["dit"].to_string().contains("continue en juin 2025"), "{}", x);
    let demande = |n: &str| x["gestes"][0]["cases"][0]["choix"].as_array().unwrap().iter().find(|v| v["code"] == json!(n)).unwrap()["ouvre"].clone();
    assert_eq!(demande("cdi"), json!(["debut", "numero", "salaire", "quotite"]));
    assert_eq!(demande("cdd"), json!(["debut", "fin", "numero", "salaire", "quotite", "motif"]));

    let avant = engagements_ecrits(&racine);
    for charge in [
        json!({"salarie": cle, "nature": "cdi"}),
        json!({"salarie": cle, "nature": "cdi", "debut": "2024-01-15"}),
        json!({"salarie": cle, "nature": "cdi", "debut": "2025-05-20", "numero": "00042", "salaire": "2400", "quotite": 151.67}),
        json!({"salarie": cle, "nature": "cdd", "debut": "2024-01-15", "numero": "00042", "salaire": "2400", "quotite": 151.67}),
        json!({"salarie": cle, "nature": "cdd", "debut": "2024-01-15", "fin": "2025-05-01", "numero": "00042", "salaire": "2400", "quotite": 151.67}),
        json!({"salarie": cle, "nature": "cdi", "debut": "2024-01-15", "numero": "00042"}),
        json!({"salarie": cle, "nature": "cdi", "debut": "2024-01-15", "numero": "00042", "salaire": "0", "quotite": 151.67}),
        json!({"salarie": cle, "nature": "cdi", "debut": "2024-01-15", "numero": "00042", "salaire": "2400"}),
    ] {
        assert_eq!(route(&racine, "importation-nature", charge.clone())["ok"], json!(false), "{}", charge);
    }
    assert_eq!(engagements_ecrits(&racine), avant);
    assert!(!racine.join("config/entreprise.json").exists() || entreprise_lue(&racine)["emploie_des_permanents"] != json!(true));
}

/// LE PASSE FAIT PAR PUPPETPAIE SE REIMPORTE comme celui d'un autre logiciel, et UN CONTRAT D'USAGE QUI Y A COMMENCE
/// CONTINUE ICI. Le bulletin et la DSN que le banc sort (lu par `bulletin_lu`, la
/// DSN relue par `importation`), la DSN declarant le contrat jusqu'au 03/12 (S21.G00.40.010), font sur une compagnie
/// neuve un engagement importe : le numero que la DSN deposee lui a donne (S21.G00.40.009, regle 4), ce que le bulletin
/// imprime, compte dans les cumuls des annexes 8 et 10 ; aucun geste ne le modifie, et rien n'est ecrit. Decembre ne
/// s'importe pas : le contrat s'y reprend, sous le meme numero et les memes dates (`norme-dsn/texte/bloc-S21.G00.40.txt`),
/// sa DSN declare la quotite du contrat entier (S21.G00.40.013), et son bulletin suit le numero du bulletin importe.
#[test]
fn le_contrat_d_usage_reimporte_de_puppetpaie_continue_au_mois_suivant() {
    let d = dossier_de_test("import_neuve", "puppetpaie");
    let (_, banc) = crate::outils::rejeu::rejouer("treteaux-du-banc", &d.join("banc"));
    let racine = ajouter_venant(&d.join("reprise"), "Les Tréteaux du Banc", Venue::Neuve).unwrap().racine;
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    let novembre = banc.join("sorties/2026-11");
    std::fs::copy(novembre.join("envoi/Bulletin_FULLER_Novembre2026.pdf"), import.join("Bulletin_FULLER_Novembre2026.pdf")).unwrap();
    let dsn = std::fs::read(novembre.join("DSN_Novembre2026.dsn")).unwrap();
    // Le taux que la DGFiP a transmis a l'ancien logiciel (S21.G00.50.007 = 01, son identifiant en .008).
    let dsn = String::from_utf8_lossy(&dsn).replace("S21.G00.40.010,'21112026'", "S21.G00.40.010,'03122026'");
    // Elle declare trois cachets (S21.G00.53.002), son bulletin en compte deux.
    let dsn = dsn.replace("S21.G00.53.002,'2.00'", "S21.G00.53.002,'3.00'");
    assert!(dsn.contains("S21.G00.50.007,'01'"), "{}", dsn);
    let identifiant = dsn.lines().find_map(|l| l.trim().strip_prefix("S21.G00.50.008,")).unwrap().to_string();
    std::fs::write(import.join("DSN_Novembre2026.dsn"), dsn.as_bytes()).unwrap();
    let jour = "2026-12-20";
    let route = |nom: &str, charge: Value| crate::outils::route(&racine, nom, charge, jour);
    reussi(&route("importer", json!({})));

    // La licence que la DSN declare (S21.G00.40.049) devient le numero de la fiche, celui que le bulletin imprime.
    let licence = dsn.lines().find_map(|l| l.strip_prefix("S21.G00.40.049,'")).map(|l| l.trim_end_matches(['\'', '\r'])).unwrap();
    assert_eq!(entreprise_lue(&racine)["licence_spectacle"], json!(licence));

    let importes = engagement::importe::tous(&mur::lu(&racine).unwrap()).unwrap();
    assert_eq!(importes.len(), 1, "{:?}", importes);
    let i = &importes[0];
    assert_eq!((i.objet().carte().numero.as_ref().map(engagement::numeros::NumeroContrat::as_str), i.objet().carte().fin.map(|j| j.iso())), (Some("FU1.26.01"), Some("2026-12-03".to_string())));
    let paie = i.paies()[&crate::outils::le_mois("2026-11")].clone();
    assert_eq!((paie.contrat.d_un_bulletin(), paie.net_a_payer.map(socle::grandeurs::ecrit::texte::dit)), (false, Some("212.30".to_string())), "{:?}", paie);
    assert!(paie.bulletin.is_some(), "le bulletin ne complete pas la paie de la DSN : {:?}", paie);

    // LA DSN ET LE BULLETIN COMPTENT AUTREMENT : la DSN est retenue, et le geste que la page montre prend le bulletin, puis
    // la DSN de nouveau.
    let retenus = || {
        let importes = engagement::importe::tous(&mur::lu(&racine).unwrap()).unwrap();
        importes[0].paies()[&crate::outils::le_mois("2026-11")].activite_lue().cachets.map(socle::grandeurs::ecrit::texte::dit)
    };
    let a_choisir = || {
        let etat = reussi(&route("importation-etat", json!({}))).clone();
        etat["rangs"].as_array().unwrap().iter().find(|r| r["bloc"] == json!("La DSN et le bulletin ne comptent pas pareil")).cloned().unwrap_or_else(|| panic!("{}", etat))
    };
    let mut lus = Vec::new();
    for _ in 0..3 {
        let rang = a_choisir();
        let geste = &rang["gestes"][0];
        lus.push((retenus(), rang["pastille"]["mots"].clone(), geste["libelle"].clone()));
        assert!(rang["dit"][0].as_str().unwrap().contains("3 cachets") && rang["dit"][0].as_str().unwrap().contains("2 cachets"), "{}", rang);
        reussi(&route(geste["route"].as_str().unwrap(), geste["charge"].clone()));
    }
    let (dsn_retenue, bulletin_retenu) = (("3.00", "DSN retenue", "Prendre le bulletin"), ("2", "bulletin retenu", "Prendre la DSN"));
    let attendus: Vec<_> = [dsn_retenue, bulletin_retenu, dsn_retenue].map(|(n, p, g)| (Some(n.to_string()), json!(p), json!(g))).into();
    assert_eq!(lus, attendus);
    // Un import de plus garde ce qu'elle a choisi : le bulletin.
    reussi(&route("importer", json!({})));
    assert_eq!(retenus(), Some("2".to_string()));

    let avant = engagements_ecrits(&racine);
    // L'adresse du contrat importe a l'ecran de novembre : chaque geste d'une carte y est refuse, rien ne s'ecrit.
    let fuller = engagement::stock::AdresseDeLaCarte::de_l_engagement(i.objet(), crate::outils::le_mois("2026-11")).expect("son numéro");
    assert_eq!(route("enregistrer-saisie", json!({"mois": "2026-11", "carte": {"ecrite": fuller}, "changements": [{"case": "salarie", "valeur": "FULLER"}]}))["ok"], json!(false));
    assert_eq!(route("modifier-engagement", json!({"mois": "2026-11", "engagement": fuller, "confirme": false, "jour": null}))["ok"], json!(false));
    assert_eq!(route("retirer-engagement", json!({"mois": "2026-11", "engagement": fuller, "confirme": false}))["ok"], json!(false));
    // Le mois importe dit ce qu'il faut savoir avant d'y ajouter un engagement, et le prend.
    assert!(reussi(&route("saisie", json!({"mois": "2026-11"})))["importes_avis"]["texte"].is_string());
    let neuve = json!({"mois": "2026-11", "carte": {"neuve": "cddu_spectacle"}, "changements": [{"case": "salarie", "valeur": "FULLER"}, {"case": "lignes", "valeur": [{"rubrique": "cachet", "quantite": {"cachets": 1}, "taux": 150, "lieu": null, "dates": ["2026-11-25"], "planning": []}]}]});
    assert_eq!(engagements_ecrits(&racine), avant);
    let ecrite = reussi(&route("enregistrer-saisie", neuve)).clone();
    assert!(reussi(&route("retirer-engagement", json!({"mois": "2026-11", "engagement": ecrite["engagement"], "confirme": null}))).is_object());

    // Decembre se paie ici : le contrat s'y reprend avec son numero et ses dates.
    for f in ["entreprise.json", "organismes.json"] {
        let cible = racine.join("config").join(f);
        std::fs::create_dir_all(cible.parent().unwrap()).unwrap();
        std::fs::copy(banc.join("config").join(f), cible).unwrap();
    }
    let decembre = reussi(&route("saisie", json!({"mois": "2026-12"}))).clone();
    assert_eq!((decembre["importes"].clone(), decembre["importes_avis"].clone()), (Value::Null, Value::Null));
    let r = reussi(&route("contrats-en-cours", json!({"mois": "2026-12"}))).clone();
    let c = &r["contrats"][0];
    assert_eq!((c["contrat"]["du"].clone(), c["contrat"]["au"].clone(), c["numero"].clone()), (json!("2026-11-20"), json!("2026-12-03"), json!("FU1.26.01")), "{}", r);
    // « Reprendre », le geste que la route rend, puis ses cachets du mois.
    let g = &c["reprendre"];
    let mut charge = g["charge"].clone();
    charge["changements"].as_array_mut().unwrap().push(json!({"case": "lignes", "valeur": [{"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 150, "lieu": null, "dates": ["2026-12-02", "2026-12-03"], "planning": []}]}));
    let ecrite = reussi(&route(g["route"].as_str().unwrap(), charge)).clone();
    reussi(&route("valider-engagement", json!({"mois": "2026-12", "engagement": ecrite["engagement"]})));
    // Le contrat a ete signe dans l'ancien logiciel : il ne se refait pas signer ici.
    let signature = reussi(&route("signature-apercu", json!({"mois": "2026-12"}))).clone();
    let a_signer = crate::outils::part_du_salarie(&signature, "FULLER");
    assert!(a_signer.is_none(), "le contrat repris se fait signer : {:?}", a_signer);
    // Le bulletin de decembre suit le 1/2026 que le bulletin importe imprime : deux bulletins de l'annee n'ont jamais le
    // meme numero.
    let etats = reussi(&route("etat-par-engagement", json!({"mois": "2026-12"}))).clone();
    assert_eq!(etats["engagements"][0]["bulletin_dit"], json!("bulletin 2/2026"), "{}", etats["engagements"][0]);
    let ecrite = reussi(&route("depot-apercu", json!({"mois": "2026-12"}))).clone();
    let decembre = std::fs::read(ecrite["fichier"].as_str().unwrap()).unwrap();
    let decembre = String::from_utf8_lossy(&decembre);
    // Le taux transmis que la DSN reprise appliquait vaut encore en decembre (CGI, art. 1671, 2) : il continue.
    let identifiant = format!("S21.G00.50.008,{}", identifiant);
    for attendu in ["S21.G00.40.001,'20112026'", "S21.G00.40.009,'FU1.26.01'", "S21.G00.40.013,'4.00'", "S21.G00.50.007,'01'", identifiant.as_str()] {
        assert!(decembre.contains(attendu), "{} manque :\n{}", attendu, decembre);
    }
    let ctx = mur::contexte(&racine, None).unwrap();
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs).unwrap();
    let declares = engagement::cumul::Passe::lire(&ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), None, None, &departs).engagements(None).unwrap().comptees;
    assert_eq!(declares.iter().map(|e| e.cachets).sum::<socle::grandeurs::Cachets>(), socle::grandeurs::Cachets::du_compte(socle::compte::Compte::de(0..4)), "{:?}", declares);
}

/// Le certificat Congés Spectacles d'un salarie du test (`identite_a` : le Siret de `Compagnie des Essais`) ; le NIR,
/// le nom, l'emploi et le nombre de jours ou cachets lui sont propres, le contrat du 14 au 24/01/2026.
fn certificat(nir: &'static str, nom: &'static str, emploi: &'static str, nombre: &'static str, brut: &'static str, barres: bool) -> Certificat {
    Certificat {
        siret: "99999999900017",
        compte: "0000099999A",
        numero: "1",
        employeur: "COMPAGNIE DES ESSAIS",
        nir,
        nom,
        prenom: "ESSAI",
        adresse: ["3 impasse des Essais", "99999 VILLE FICTIVE"],
        emploi,
        cadre: false,
        debut: "14/01/2026",
        fin: "24/01/2026",
        nombre,
        base_conge: brut,
        brut,
        dates_a_barres: barres,
    }
}

/// LES CERTIFICATS D'EMPLOI CONGES SPECTACLES A L'IMPORT (mise en page d'Audiens, dates `JJ MM AAAA` ou `JJ/MM/AAAA`).
/// Seuls, ils creent les fiches et les contrats qu'ils attestent : le « NB JOURS OU CACHETS » compte des jours pour un
/// technicien ; pour un artiste, des cachets ou des jours sans dire lesquels, et ni ses cachets ni ses jours ne sont
/// dits ; le numero d'adherent de la compagnie (« COMPTE ») entre dans sa fiche. Avec les bulletins, ils
/// confirment sans rien creer en double, et donnent le numero d'adherent que le bulletin n'imprime pas. Et deux salaries
/// nouveaux payes aux memes dates gardent chacun le contrat de son bulletin.
#[test]
fn les_certificats_conges_spectacles_seuls_puis_avec_les_bulletins() {
    let artiste = || certificat("288117599900146", "BRIOCHE", "ARTISTE DRAMATIQUE", "2", "590", false);
    let regisseur = || certificat("185079999912388", "TARTEMPION", "REGISSEUR", "3", "468", true);

    // Seuls.
    let racine = neuve("certificats_seuls");
    std::fs::create_dir_all(racine.join("import")).unwrap();
    pdf(vec![page_certificat(&artiste()), page_certificat(&regisseur())], &racine.join("import/certificats.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    assert_eq!(entreprise_lue(&racine)["congesspectacles_adherent"], json!("0000099999A"));
    let salaries = salaries_lus(&racine);
    let cle = |nir: &str| salaries.as_object().unwrap().iter().find(|(_, s)| s["nir"] == json!(nir)).map(|(k, _)| k.clone()).unwrap_or_else(|| panic!("{} sans fiche", nir));
    let (a, t) = (cle("2881175999001"), cle("1850799999123"));
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.len(), 2, "{:?}", contrats);
    for c in &contrats {
        assert_eq!(c["atteste_par"], json!("certificat"));
        assert_eq!(c["periode"], json!({"du": "2026-01-14", "au": "2026-01-24"}));
        let attendu = if c["salarie"] == json!(a) { json!([null, null, "590.00"]) } else { json!([0, 3, "468.00"]) };
        assert!(c["salarie"] == json!(a) || c["salarie"] == json!(t), "{}", c);
        assert_eq!(json!([c["cachets"], c["jours"], c["brut"]]), attendu, "{}", c);
    }
    // Reimporte : rien de neuf.
    reussi(&route(&racine, "importer", json!({})));
    assert_eq!(contrats_importes(&racine).len(), 2);

    // Avec les bulletins : deux salaries aux memes dates, chacun son contrat ; les certificats n'ajoutent rien.
    let racine = neuve("certificats_et_bulletins");
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    let mut second = a_repetitions();
    second.id.nom = "TARTEMPION";
    second.id.nir = "185079999912388";
    second.id.code = "8";
    pdf(vec![page_a(&a_repetitions())], &import.join("bulletin-1.pdf"));
    pdf(vec![page_a(&second)], &import.join("bulletin-2.pdf"));
    let mut c2 = artiste();
    c2.nir = "185079999912388";
    c2.nom = "TARTEMPION";
    pdf(vec![page_certificat(&artiste()), page_certificat(&c2)], &import.join("certificats.pdf"));
    let r = reussi(&route(&racine, "importer", json!({}))).clone();
    assert!(r["rangs"].to_string().contains("2 certificats lus") && r["rangs"].to_string().contains("2 déjà attestés par une autre pièce"), "{}", r["rangs"]);
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.len(), 2, "{:?}", contrats);
    assert!(contrats.iter().all(|c| c["atteste_par"] == json!("bulletin")), "{:?}", contrats);
    let salaries: BTreeSet<String> = contrats.iter().map(|c| c["salarie"].as_str().unwrap().to_string()).collect();
    assert_eq!(salaries.len(), 2, "{:?}", contrats);
    assert_eq!(salaries_lus(&racine).as_object().unwrap().len(), 2);
    assert_eq!(entreprise_lue(&racine)["congesspectacles_adherent"], json!("0000099999A"));
}

/// L'AEM d'un salarie du test (`identite_a` : le Siret de `Compagnie des Essais`), janvier 2026, du 14 au 24.
fn aem(nir: &'static str, nom: &'static str, artiste: bool, isoles: &'static str, jours: &'static str, brut: &'static str) -> Aem {
    Aem {
        mois: "01/2026",
        numero: "AEM0001",
        siret: "99999999900017",
        ape: "9001Z",
        idcc: "3090",
        employeur: "COMPAGNIE DES ESSAIS",
        employeur_code_postal: "99998",
        employeur_commune: "NULLEPART",
        adherent: "0000099999A",
        nom,
        prenom: "ESSAI",
        nir,
        naissance: "04/11/1988",
        rue: "3 IMPASSE DES ESSAIS",
        code_postal: "99999",
        commune: "VILLE FICTIVE",
        emploi: if artiste { "ARTISTE DRAMATIQUE" } else { "REGISSEUR" },
        objet: "999Z99999901",
        cadre: false,
        artiste,
        embauche: "14/01/2026",
        fin: "24/01/2026",
        heures: "",
        isoles,
        groupes: "",
        jours,
        brut,
    }
}

/// LES AEM EN PDF A L'IMPORT (le formulaire des annexes 8 et 10, tel qu'un logiciel l'edite) : seules, elles creent les
/// fiches (naissance comprise ; artiste par la case « Artiste », annexe 10, technicien par la case « Technicien »,
/// annexe 8 : Unédic, circulaire 2018-04, l. 751 et 1551), le spectacle de leur numero d'objet et les contrats qu'elles
/// attestent, avec leurs cachets et leurs jours a part et le brut au centime. Et LE CONTRAT QU'UN CERTIFICAT SEUL A FAIT
/// ENTRER (sans heures, le brut arrondi a l'euro) s'efface devant celui du bulletin importe ensuite, aux memes dates.
#[test]
fn les_aem_en_pdf_seules_et_le_contrat_d_un_certificat_que_le_bulletin_remplace() {
    // Les AEM seules.
    let racine = neuve("aem_seules");
    std::fs::create_dir_all(racine.join("import")).unwrap();
    let artiste = aem("288117599900146", "BRIOCHE", true, "2", "2", "590,40");
    let regisseur = aem("185079999912388", "TARTEMPION", false, "", "3", "468,15");
    pdf(vec![page_aem(&artiste), page_aem(&regisseur)], &racine.join("import/aem.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    assert_eq!(entreprise_lue(&racine)["congesspectacles_adherent"], json!("0000099999A"));
    let salaries = salaries_lus(&racine);
    let fiche = |nir: &str| salaries.as_object().unwrap().iter().find(|(_, s)| s["nir"] == json!(nir)).map(|(k, s)| (k.clone(), s.clone())).unwrap_or_else(|| panic!("{} sans fiche", nir));
    let ((a, fa), (_, ft)) = (fiche("2881175999001"), fiche("1850799999123"));
    assert_eq!((&fa["statut"], &fa["date_naissance"]), (&json!("artiste"), &json!("1988-11-04")), "{}", fa);
    assert_eq!(ft["statut"], json!("technicien"), "{}", ft);
    let spectacles = lire(&racine, "config/spectacles.json");
    assert!(spectacles.to_string().contains("999Z99999901"), "{}", spectacles);
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.len(), 2, "{:?}", contrats);
    for c in &contrats {
        assert_eq!((&c["atteste_par"], &c["numero_objet"]), (&json!("AEM"), &json!("999Z99999901")), "{}", c);
        assert_eq!(c["periode"], json!({"du": "2026-01-14", "au": "2026-01-24"}));
        let attendu = if c["salarie"] == json!(a) { json!([0, 2, 2, "590.40"]) } else { json!([0, 0, 3, "468.15"]) };
        assert_eq!(json!([c["heures"], c["cachets"], c["jours"], c["brut"]]), attendu, "{}", c);
    }
    reussi(&route(&racine, "importer", json!({})));
    assert_eq!(contrats_importes(&racine).len(), 2);

    // Le certificat d'abord, le bulletin ensuite : le contrat du bulletin remplace celui du certificat.
    let racine = neuve("certificat_puis_bulletin");
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    pdf(vec![page_certificat(&certificat("288117599900146", "BRIOCHE", "ARTISTE DRAMATIQUE", "2", "590", false))], &import.join("certificat.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.iter().map(|c| c["atteste_par"].clone()).collect::<Vec<_>>(), vec![json!("certificat")], "{:?}", contrats);
    std::fs::remove_file(import.join("certificat.pdf")).unwrap();
    pdf(vec![page_a(&a_repetitions())], &import.join("bulletin.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.len(), 1, "{:?}", contrats);
    assert_eq!(contrats[0]["atteste_par"], json!("bulletin"), "{}", contrats[0]);
    assert!(contrats[0]["heures"].is_u64() && contrats[0]["heures"] != json!(0), "{}", contrats[0]);
    assert_eq!(engagement::importe::tous(&mur::lu(&racine).unwrap()).unwrap().len(), 1, "un engagement, pas deux");
}

/// UN CERTIFICAT SUR DEUX MOIS ET LE BULLETIN D'UN SEUL, d'un technicien (le certificat compte ses jours) : le bulletin
/// remplace le mois qu'il atteste, et lui seul ; l'autre mois reste atteste par le certificat (ses jours et son brut
/// moins ceux du bulletin), que le certificat et le bulletin viennent ensemble ou l'un apres l'autre. Et le bulletin,
/// piece de paie, remplace le contrat d'une AEM aux memes dates qui compte autre chose.
#[test]
fn le_bulletin_d_un_mois_ne_remplace_que_ce_mois_du_certificat_et_l_emporte_sur_l_aem() {
    let sur_deux_mois = || {
        let mut c = certificat("185079999912388", "TARTEMPION", "REGISSEUR", "7", "900", false);
        c.fin = "05/02/2026";
        c
    };
    // Le bulletin de janvier du meme technicien : ses heures, cinq jours travailles, 590 € de brut.
    let bulletin = || {
        let mut b = a_repetitions();
        b.id.nom = "TARTEMPION";
        b.id.prenom = "ESSAI";
        b.id.nir = "185079999912388";
        b.id.code = "8";
        b.emploi = "REGISSEUR";
        b.statut = "non cadre";
        b.lignes = vec![("40", "Heures", "14,75", "590,00")];
        b.unite = "Heures:";
        b.cumuls[0] = ["40,00", "40,00"];
        b
    };
    let attendus = |racine: &Path| {
        // Les jours tels que le contrat importe les ecrit.
        let mut contrats: Vec<(String, String, String, String, String)> = contrats_importes(racine)
            .iter()
            .map(|c| (c["atteste_par"].as_str().unwrap().into(), c["periode"]["du"].as_str().unwrap().into(), c["periode"]["au"].as_str().unwrap().into(), c["jours"].to_string(), c["brut"].as_str().unwrap().into()))
            .collect();
        contrats.sort();
        assert_eq!(
            contrats,
            vec![
                ("bulletin".into(), "2026-01-14".into(), "2026-01-24".into(), "5".into(), "590.00".into()),
                ("certificat".into(), "2026-02-01".into(), "2026-02-05".into(), "2".into(), "310.00".into()),
            ]
        );
    };
    for ensemble in [true, false] {
        let racine = neuve(if ensemble { "certificat_et_bulletin_ensemble" } else { "certificat_puis_bulletin_d_un_mois" });
        let import = racine.join("import");
        std::fs::create_dir_all(&import).unwrap();
        pdf(vec![page_certificat(&sur_deux_mois())], &import.join("certificat.pdf"));
        if !ensemble {
            reussi(&route(&racine, "importer", json!({})));
        }
        pdf(vec![page_a(&bulletin())], &import.join("bulletin.pdf"));
        reussi(&route(&racine, "importer", json!({})));
        attendus(&racine);
        reussi(&route(&racine, "importer", json!({})));
        attendus(&racine);
    }

    let racine = neuve("aem_puis_bulletin");
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    pdf(vec![page_aem(&aem("288117599900146", "BRIOCHE", true, "3", "", "640,00"))], &import.join("aem.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    std::fs::remove_file(import.join("aem.pdf")).unwrap();
    pdf(vec![page_a(&a_repetitions())], &import.join("bulletin.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.len(), 1, "{:?}", contrats);
    assert_eq!((&contrats[0]["atteste_par"], &contrats[0]["cachets"], &contrats[0]["brut"]), (&json!("bulletin"), &json!(2), &json!("590.00")), "{}", contrats[0]);
}

/// LES COTISATIONS IMPRIMEES APRES LE TOTAL (les facultatives, la prevoyance) sont des cotisations de la paie : le net en
/// est ote comme des autres. Le journal de paie d'un mois importe s'equilibre donc avec elles : sans elles au total du
/// salarie, ses lignes comptaient plus que ce total, et l'ecriture ne s'equilibrait pas.
#[test]
fn le_journal_comptable_d_un_bulletin_importe_compte_ses_cotisations_facultatives() {
    let racine = neuve("facultatives");
    let import = racine.join("import");
    std::fs::create_dir_all(&import).unwrap();
    // Sa cotisation facultative, apres le total, est une complementaire sante, que le plan comptable porte.
    let mut b = b_cachets();
    b.apres_total[1].1 = "Complémentaire santé (mutuelle)";
    pdf(vec![page_b(&b)], &import.join("bulletin.pdf"));
    reussi(&route(&racine, "importer", json!({})));
    // REGARDER N'EST JAMAIS REFUSE (#1049) : le cout de l'annee d'une compagnie qui n'a pas dit son effectif se lit.
    reussi(&route(&racine, "couts", json!({"annee": 2026, "spectacle": null, "salarie": null})));
    reussi(&route(&racine, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "changements": [{"case": "premiere_embauche", "valeur": "2025-01-02"}]})));
    let r = route(&racine, "exporter-apercu", json!({"etat": "ecritures-comptables", "periode": "2026", "format": "csv"}));
    assert_eq!(r["ok"], json!(true), "{}", r);
    // La paie est dans le journal : aucune n'en reste dehors (`ecritures_comptables::ecritures_du_mois`).
    assert!(!r.to_string().contains("restent hors du journal"), "{}", r);
}

/// UNE FICTIVE D'UN POSTE NE REPREND AUCUNE PIECE (Leandre, 19/12/2026 : « on peut créer une fictive, on peut modifier une
/// fictive, mais on ne peut pas importer des pièces dans une version démo ») : le depot refuse, la boite reste vide.
#[test]
fn une_fictive_d_un_poste_refuse_l_import() {
    let reelle = neuve("fictive_refuse");
    let fictive = reelle.parent().unwrap().parent().unwrap().join("fictives").join("fictive-essai");
    crate::outils::copier(&reelle.join("config"), &fictive.join("config"));
    std::fs::write(fictive.join("COPIE-DE-DEVELOPPEMENT.json"), json!({"copie_de": "compagnie fictive essai", "quoi": "livree"}).to_string()).unwrap();
    let r = route(&fictive, "importation-apercu", json!({"pieces": [{"nom": "bulletin-mars.pdf", "contenu": "JVBERi0xLjQK"}]}));
    assert_eq!(crate::outils::refus(&r).1, compagnie::demo::REFUS_D_IMPORT_FICTIVE);
    assert!(!fictive.join("import").join("bulletin-mars.pdf").exists());
}

/// UN SALARIE QU'AUCUNE PIECE NE NOMME (#1035 : tout l'import d'une compagnie refusait, « il lui faut au moins un
/// nom ») : il reste de cote avec ses pieces, l'import ecrit le reste.
#[test]
fn un_salarie_sans_nom_reste_de_cote_et_l_import_ecrit_le_reste() {
    let nomme = certificat("288117599900146", "BRIOCHE", "ARTISTE DRAMATIQUE", "2", "590", false);
    let mut sans_nom = certificat("185079999912388", "-", "REGISSEUR", "3", "468", true);
    sans_nom.prenom = "-";
    let racine = neuve("salarie_sans_nom");
    std::fs::create_dir_all(racine.join("import")).unwrap();
    pdf(vec![page_certificat(&nomme), page_certificat(&sans_nom)], &racine.join("import/certificats.pdf"));
    let r = reussi(&route(&racine, "importer", json!({}))).clone();
    let tout = r.to_string();
    assert!(tout.contains("reste de côté"), "{}", tout);
    assert!(tout.contains("Aucune de ses pièces ne dit son nom"), "{}", tout);
    let salaries = salaries_lus(&racine);
    let nirs: Vec<&Value> = salaries.as_object().unwrap().values().map(|s| &s["nir"]).collect();
    assert_eq!(nirs, vec![&json!("2881175999001")], "{}", salaries);
    let contrats = contrats_importes(&racine);
    assert_eq!(contrats.len(), 1, "{:?}", contrats);
    // « Le nommer » (Leandre, 20/12/2026 : « Il faudrait pouvoir ajouter son nom ») : sa fiche se cree avec le numero que
    // ses pieces disent, et l'import suivant y rattache son contrat.
    assert!(tout.contains("Le nommer") && tout.contains("1850799999123"), "{}", tout);
    reussi(&route(&racine, "enregistrer-fiche", json!({"nom": "salarie", "cle": null, "changements": [
        {"case": "nom_affichage", "valeur": "Tartine"}, {"case": "prenom_affichage", "valeur": "Paul"}, {"case": "nir", "valeur": "1850799999123"}, {"case": "nir_cle", "valeur": "88"}]})));
    reussi(&route(&racine, "importer", json!({})));
    assert_eq!(contrats_importes(&racine).len(), 2, "{:?}", contrats_importes(&racine));
}
