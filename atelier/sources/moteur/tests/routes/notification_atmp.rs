//! LE TAUX AT/MP QUE LA CARSAT NOTIFIE SE POSE DE LUI-MEME. La notification arrive en retour DSN de nature 34 (« CR métier
//! taux AT », guide de l'API DSN v6.8, §5.26.1), au format des bilans : la declaration a laquelle elle est rattachee
//! (`SIREN`, `nic_affectation`) et un element `taux_AT` (`code_risque`, `taux`, `date_effet`, `date_calcul`…), specification
//! du schema des bilans VT2.2 (`atelier/reference/sources/gip-mds-api-dsn/`, LISEZ-MOI, « La notification du taux AT/MP »).
//! Le code et le taux se lisent (regle 1) et se posent dans la fiche Employeur a leur date d'effet ; un etablissement qui
//! n'est pas celui de la compagnie ne pose rien.

use std::path::{Path, PathBuf};

use routes::accueil::ajouter_venant;
use compagnie::installation::Venue;
use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{datee, dossier_de_test, ecrire, fiche_au, lire, nombre, reussi, route, valider};

fn notification(racine: &Path, nom: &str, siren: &str, nic: &str, taux_at: &[(&str, &str, &str, &str)]) -> (Value, PathBuf) {
    let taux: String = taux_at
        .iter()
        .map(|(code, taux, effet, calcul)| {
            format!("<taux_AT><code_ctn>I</code_ctn><section>01</section><code_risque>{}</code_risque><taux>{}</taux><date_effet>{}</date_effet><date_calcul>{}</date_calcul></taux_AT>", code, taux, effet, calcul)
        })
        .collect();
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><ns2:rapport xmlns:ns2=\"http://www.gip-mds.fr/\" profil=\"DSN\" version=\"v02r02\"><declaration>\
         <declaration_identification><rang>1</rang><nature>01</nature><SIREN>{}</SIREN><nic_affectation>{}</nic_affectation></declaration_identification>\
         <declaration_bilan><etat>OK</etat>{}</declaration_bilan></declaration></ns2:rapport>",
        siren, nic, taux
    );
    let chemin = racine.join("retours").join(nom);
    std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    std::fs::write(&chemin, xml).unwrap();
    (json!({"nature": "34", "publication": "20251215100000", "statut": "OK"}), chemin)
}

fn suites(racine: &Path, notifications: Vec<(Value, PathBuf)>) -> Vec<String> {
    let ctx = mur::contexte(racine, None).unwrap();
    let notifications = notifications.into_iter().map(|(v, p)| (serde_json::from_value(v).unwrap(), p)).collect();
    let s = envois::suites::Suites { taux_atmp: notifications, ..Default::default() };
    let faites = routes::gestes::suites::faire(&ctx, s).unwrap();
    assert!(faites.incidents.is_empty(), "{:?}", faites.incidents);
    faites.a_faire
}

#[test]
fn la_notification_lue_pose_le_taux_de_l_annee_a_sa_date_d_effet() {
    let racine = ajouter_venant(&dossier_de_test("notification_atmp", "pose"), "Les Tréteaux Notifiés", Venue::Neuve).unwrap().racine;
    let mut ent = fiche_au::<droit::fiche::FicheEntrepriseDatee>(&lire(&racine, "config/entreprise.json"), crate::outils::le_jour("2025-12-15"));
    ent["siren"] = json!("123456873");
    ent["nic"] = json!("00017");
    ecrire(&racine, "config/entreprise.json", &datee(&ent));

    // Effet au 1er janvier : le taux de l'annee, avec la notification pour source.
    let a_faire = suites(&racine, vec![notification(&racine, "n1.xml", "123456873", "00017", &[("923AD", "1.70", "20260101", "20251210")])]);
    assert!(a_faire.is_empty(), "{:?}", a_faire);
    let jour = crate::outils::le_jour;
    let taux_au = |j: socle::date::Jour| {
        let f: droit::fiche::FicheEntrepriseDatee = mur::lire_comme_une_fiche(&racine.join("config/entreprise.json"), "config/entreprise.json").unwrap();
        droit::fiche::valeur_au(f.taux_atmp.as_deref().unwrap(), &j).unwrap()
    };
    let taux = |t: &str| socle::grandeurs::lu::tapee::<socle::grandeurs::Taux>(t).unwrap();
    let t = taux_au(jour("2026-01-01"));
    assert_eq!((t.code_risque.as_ref().map(droit::bareme::CodeRisqueAt::as_str), t.valeur, t.depuis, t.provenance), (Some("923AD"), Some(taux("1,7")), Some(jour("2026-01-01")), Some(droit::fiche::ProvenanceAtmp::Notification)), "{:?}", t);
    assert_eq!(t.notification.and_then(|n| n.effet), Some(jour("2026-01-01")));

    // Effet en cours d'annee : le taux d'avant jusqu'a la date d'effet, le notifie ensuite.
    let a_faire = suites(&racine, vec![notification(&racine, "n2.xml", "123456873", "00017", &[("923AD", "1,90", "20260701", "20260615")])]);
    assert!(a_faire.is_empty(), "{:?}", a_faire);
    let au = |j| taux_au(j).valeur;
    assert_eq!((au(jour("2026-06-30")), au(jour("2026-07-01"))), (Some(taux("1,7")), Some(taux("1,9"))));

    // Un autre etablissement : rien ne se pose, et cela se dit.
    let a_faire = suites(&racine, vec![notification(&racine, "n3.xml", "987654321", "00011", &[("923AD", "2.10", "20270101", "20261210")])]);
    assert_eq!(a_faire.len(), 1, "{:?}", a_faire);
    assert_eq!(taux_au(jour("2027-06-01")).depuis, Some(jour("2026-07-01")));
}

/// UN TAUX NOTIFIE APRES LA DECLARATION D'UN MOIS SE REGULARISE DE LUI-MEME (fiche net-entreprises 863, l. 45-66) : la DSN
/// suivante annule, au bordereau du mois, l'assiette au taux declare, et la redeclare au taux notifie (guide Urssaf des
/// regularisations v5.2, § 3.5, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt`,
/// l. 904 : « Pour la maille agrégée, une régularisation d’erreur de taux consiste à annuler le montant initialement déclaré
/// et à effectuer une nouvelle déclaration avec le nouveau montant »).
#[test]
fn un_taux_notifie_apres_la_declaration_annule_et_redeclare_le_mois() {
    let d = dossier_de_test("notification_atmp", "en_retard");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let gestes: Vec<String> = gestes
        .lines()
        .take_while(|l| !l.contains("\"enregistrer-saisie\""))
        .map(|l| l.replacen("{\"case\":\"declarant_dsn\",\"valeur\":{", "{\"case\":\"taxe_sur_les_salaires\",\"valeur\":{\"tva\":\"assujettie\",\"part_tva\":100}},{\"case\":\"declarant_dsn\",\"valeur\":{\"civilite\":\"01\",", 1))
        .map(|l| if l.contains("\"cle\":\"CRAIG\"") { l.replacen("{\"case\":\"date_anciennete\",\"valeur\":\"2026-02-02\"}", "{\"case\":\"date_anciennete\",\"valeur\":\"2026-01-29\"}", 1) } else { l })
        .collect();
    std::fs::write(sc.join("gestes.jsonl"), gestes.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let engager = |mois: &str, dates: [&str; 2], jour: &str| {
        reussi(&valider(
            &c,
            mois,
            None,
            &json!({"salarie": "CRAIG", "nature": "cddu_spectacle", "spectacle": "nuits-d-ete",
                "lignes": [{"rubrique": "heure", "quantite": {"heures": 16}, "taux": nombre("18.75"), "lieu": null, "dates": dates, "planning": []}]}),
            jour,
        ));
    };
    let horloge = |jour: &str| {
        reussi(&route(&c, "horloge-rattraper", json!({"aujourdhui": jour}), jour));
    };
    // Janvier se declare a 1,10 %.
    engager("2026-01", ["2026-01-29", "2026-01-30"], "2026-01-05");
    horloge("2026-02-16");
    engager("2026-02", ["2026-02-26", "2026-02-27"], "2026-02-17");
    // La CARSAT notifie 1,50 % avec effet au 1er janvier : la fiche dit quelle DSN corrige janvier.
    let r = route(
        &c,
        "enregistrer-fiche",
        json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": [{"case": "taux_atmp", "valeur": {"code_risque": "923AD", "valeur": nombre("1.5"), "depuis": "2026-01-01"}}]}),
        "2026-02-20",
    );
    let dit = reussi(&r).to_string();
    assert!(dit.contains("Déclaré à l'ancien taux AT/MP : janvier 2026. La prochaine DSN les corrige"), "{}", dit);
    horloge("2026-03-16");
    // Chaque ligne 23 du CTP 100 deplafonne : son taux et son assiette, sous la periode de son bordereau (22.003).
    let dsn = std::fs::read(c.join("sorties/2026-02/DSN_Fevrier2026.dsn")).unwrap();
    let dsn: String = dsn.iter().map(|o| *o as char).collect();
    let mut lignes: Vec<(String, String, String, String)> = Vec::new();
    let (mut periode, mut ctp, mut qualifiant, mut taux) = (String::new(), String::new(), String::new(), String::new());
    for l in dsn.lines() {
        let Some((r, v)) = l.split_once(",") else { continue };
        let v = v.trim().trim_matches('\'').to_string();
        match r {
            "S21.G00.22.003" => periode = v,
            "S21.G00.23.001" => ctp = v,
            "S21.G00.23.002" => qualifiant = v,
            "S21.G00.23.003" => taux = v,
            "S21.G00.23.004" if ctp == "100" && qualifiant == "920" => lignes.push((periode.clone(), taux.clone(), v, qualifiant.clone())),
            _ => {}
        }
    }
    let attendues = [("01012026", "01.10", "-300.00"), ("01012026", "01.50", "300.00"), ("01022026", "01.50", "300.00")];
    let lues: Vec<(&str, &str, &str)> = lignes.iter().map(|(p, t, a, _)| (p.as_str(), t.as_str(), a.as_str())).collect();
    assert!(attendues.iter().all(|a| lues.contains(a)) && lues.len() == attendues.len(), "{:?}", lues);
}

/// UN CODE RISQUE QUI CHANGE EN COURS D'ANNEE se declare de lui-meme, et ne ferme pas la DSN d'un permanent (fiche
/// net-entreprises 863, l. 73-94 : « Dès lors que le code risque a changé [...] il convient de déclarer le changement en
/// utilisant un bloc "Changements contrat - S21.G00.41" ») : la date d'effet que la fiche Employeur dit, l'ancien code, et
/// la profondeur au premier du mois (CCH-13 de 41.028). SVOBODA, en CDI : un code au 1er avril, un autre au 12 mai.
#[test]
fn un_code_risque_qui_change_en_cours_d_annee_se_declare() {
    let d = dossier_de_test("notification_atmp", "code_risque");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let gestes = gestes.replacen("{\"case\":\"declarant_dsn\",\"valeur\":{", "{\"case\":\"taxe_sur_les_salaires\",\"valeur\":{\"tva\":\"assujettie\",\"part_tva\":100}},{\"case\":\"declarant_dsn\",\"valeur\":{\"civilite\":\"02\",", 1);
    std::fs::write(sc.join("gestes.jsonl"), gestes).unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let horloge = |jour: &str| {
        reussi(&route(&c, "horloge-rattraper", json!({"aujourdhui": jour}), jour));
    };
    let notifie = |code: &str, depuis: &str, jour: &str| {
        let ligne = json!([{"case": "taux_atmp", "valeur": {"code_risque": code, "valeur": nombre("1.1"), "depuis": depuis}}]);
        reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "depuis": depuis, "changements": ligne}), jour));
    };
    let dsn = |fichier: &str| -> String { std::fs::read(c.join("sorties").join(fichier)).unwrap().iter().map(|o| *o as char).collect() };
    horloge("2026-04-16");
    notifie("921CC", "2026-04-01", "2026-04-17");
    horloge("2026-05-16");
    let avril = dsn("2026-04/DSN_Avril2026.dsn");
    assert!(avril.contains("S21.G00.40.040,'921CC'"), "{}", avril);
    assert!(avril.contains("S21.G00.41.001,'01042026'\r\nS21.G00.41.024,'923AD'\r\nS21.G00.41.028,'01042026'"), "{}", avril);
    notifie("923AD", "2026-05-12", "2026-05-17");
    horloge("2026-06-16");
    let mai = dsn("2026-05/DSN_Mai2026.dsn");
    assert!(mai.contains("S21.G00.41.001,'12052026'\r\nS21.G00.41.024,'921CC'\r\nS21.G00.41.028,'01052026'"), "{}", mai);
}
