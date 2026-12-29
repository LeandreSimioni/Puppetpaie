//! UN TECHNICIEN DE LA 3090, DES REGLES QU'AUCUNE FICTIVE NE JOUE : le Fil de fer n'a pas de permanent, l'Hotel de
//! Bourgogne est en 1285 et ne paie rien lui-meme en 2025. Les Treteaux du Banc (3090), avant leur premiere saisie, y
//! gagnent un regisseur lumiere (REG130 : grille « technique », agent de maitrise), FORTUNY, et une premiere embauche au
//! 02/01/2025.
//!
//! - LA PRIME D'ANCIENNETE DU TECHNICIEN AU MOIS DE L'ANNEXE I. « Après 3 ans de présence, il est attribué à chaque
//!   technicien une prime d'ancienneté de 1 % du salaire conventionnel, versée mensuellement et calculée de la façon
//!   suivante : 4e année : 1 % ; 5e année : 2 % ; 6e année : 3 % et ainsi de suite jusqu'au plafond de 10 % après 13
//!   années de présence. » (3090, annexe I, art. 3.11, KALIARTI000028157577,
//!   `conventions/`). Le salaire conventionnel d'un agent de maitrise
//!   d'un theatre jusqu'a 200 places : « Par mois | 2 185,56 » (avenant du 21/07/2025, en vigueur le 01/09/2025,
//!   `atelier/reference/sources/legifrance-3090-avenant-salaires-20250721.md`, l. 273-275).
//! - LE COMPLEMENT AU-DELA DU SEUIL DU BAREME 2025. Le taux de maladie de 2025 est de 7 % (BOSS, COT_AM_SS_METROP,
//!   « ;7;01/01/2025;30/04/2025;OK », `atelier/reference/boss-table-parametres-2026.csv`), « réduit de 6 points » sous
//!   2,25 SMIC (CSS L. 241-2-1, version 2025, `atelier/reference/sources/legi-entrepot/articles.jsonl.gz#securite-sociale` ;
//!   Audiens : « Réduction de 6 points si salaire < 2,25 SMIC* »,
//!   `atelier/reference/fiches-parametrage/Audiens-Webconf-Nouveautes-2026.txt`, l. 38-39) ; celui des allocations
//!   familiales, de 3,45 % (BOSS, COT_AF_SS_METROP), « réduit de 1,8 point » sous 3,3 SMIC (L. 241-6-1, version 2025 ;
//!   D. 241-3-2 : « est égal à 3,3 fois le montant »). Au-dela du seuil, le taux plein : 7 + 6 = 13 %, 3,45 + 1,8 = 5,25 %.
//!   Le SMIC horaire de 2025 : 11,88 (BOSS, SMIC_H_METROP).

use std::path::PathBuf;

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use socle::grandeurs::{Montant, Taux};

use crate::outils::{carte_ouverte, dossier_de_test, grandeur, ligne_de_paie, nombre, paie_calculee, paie_ecrite, reussi, route, saisir, valider};

/// Le jour de chaque geste : celui ou les Treteaux commencent.
const JOUR: &str = "2026-11-02";

/// Les Treteaux du Banc avant leur premiere saisie, une premiere embauche au 02/01/2025, et FORTUNY, regisseur lumiere,
/// present depuis le 15/06/2015 (sa date d'anciennete).
fn les_treteaux_et_leur_regisseur(test: &str) -> PathBuf {
    let d = dossier_de_test("technicien_de_la_3090", test);
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"route\":\"apercu\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "changements": [{"case": "premiere_embauche", "valeur": "2025-01-02"}]}), JOUR));
    let cases = json!([
        ["prenom_affichage", "Mariano"], ["nom_affichage", "Fortuny"], ["nir", "1750544999003"], ["nir_cle", "17"],
        ["date_naissance", "1975-05-01"], ["lieu_naissance_affichage", "Nantes"], ["departement_naissance", "44"],
        ["pays_naissance", "FR"], ["code_nationalite_dsn", "01"], ["adresse_affichage", "7 rue de la Paix"],
        ["code_postal", "44000"], ["commune_affichage", "Nantes"], ["email", "mariano.fortuny@exemple.invalid"],
        ["emploi_affichage", "Régisseur lumière"], ["statut", "technicien"], ["statut_categoriel_rc", "04"],
        ["pcs_ese", "465b"], ["code_emploi_ft", "REG130"], ["date_anciennete", "2015-06-15"],
        ["statut_conventionnel", "05"], ["jours_travailles", ["lundi", "mardi", "mercredi", "jeudi", "vendredi"]], ["actif", true]
    ]);
    let changements: Vec<Value> = cases.as_array().unwrap().iter().map(|c| json!({"case": c[0], "valeur": c[1]})).collect();
    let r = reussi(&route(&c, "enregistrer-fiche", json!({"nom": "salarie", "cle": null, "changements": changements}), JOUR)).clone();
    assert_eq!(r["cle"], json!("FORTUNY"), "{}", r);
    c
}

/// La ligne `id` d'une paie ecrite (une cotisation ou une rubrique de remuneration, par `cle`).
fn ligne<'p>(paie: &'p Value, liste: &str, cle: &str, id: &str) -> &'p Value {
    paie["paie"][liste].as_array().and_then(|l| l.iter().find(|x| x[cle] == id)).unwrap_or_else(|| panic!("pas de ligne {} : {}", id, paie))
}

fn montant(v: &Value) -> Montant {
    grandeur(v.as_str().unwrap_or_else(|| panic!("un montant : {}", v)))
}

fn taux(v: &Value) -> Taux {
    grandeur(v.as_str().unwrap_or_else(|| panic!("un taux : {}", v)))
}

/// LA VIE D'UN TECHNICIEN AU MOIS DE L'ANNEXE I, de mois en mois sur la meme compagnie. FORTUNY, regisseur lumiere en CDI a
/// Dijon depuis le 01/01/2020 a 2 400 € pour 151,67 h, present depuis le 15/06/2015 (sa date d'anciennete).
/// - SEPTEMBRE 2026, la prime d'anciennete (3090, annexe I, art. 3.11) : 11 annees pleines de presence, sa 12e annee,
///   12 - 3 = 9 % (« 4e année : 1 % », un point par annee, sous le plafond de 10 %). Theatre jusqu'a 200 places, agent de
///   maitrise : 2 185,56 x 9 % = 196,7004, soit 196,70 €, et un brut de 2 400 + 196,70 = 2 596,70 €.
/// - SEPTEMBRE 2026, LE LIEU HABITUEL N'EST PAS UN DEPLACEMENT (#748 ; arrete du 4 septembre 2025, art. 3 et art. 5, I, 1° :
///   le deplacement s'entend hors du « lieu habituel de travail » ; BOSS § 300, `boss-frais-professionnels-20261013.txt`,
///   l. 363 ; INFERENCE : le lieu ecrit au contrat d'un salarie au mois est son lieu habituel). Deux nuitees a 50 € dont la
///   ligne n'ecrit pas de lieu : rien ne compte sur Dijon depuis l'embauche, la limite de 56,80 € (BOSS § 1290) reste
///   entiere, rien n'entre dans l'assiette (le bug comptait plus de six ans et demi sur Dijon : les 100 € entraient).
/// - OCTOBRE 2026, LE MOIS SANS SALAIRE NE VERSE PAS LA PRIME (#500, #816) : la clause qui la calcule sur le salaire
///   conventionnel ne la doit pas pendant une suspension sans salaire, et la reduit en proportion (Cass. soc. 12/05/1980,
///   n° 79-40.306 ; 02/04/2025, n° 23-22.190 : `atelier/reference/sources/prime-anciennete-absence/` ; INFERENCE ecrite
///   dans `conges.rs`). Absent (motif 501) du 01 au 31/10 : ni salaire ni prime. L'absence ramenee au 15/10 : la prime
///   garde la part du mois que le salaire garde (196,70 € fois le salaire paye sur 2 400 €).
/// - NOVEMBRE 2026, LE MAINTIEN EN NET D'UN ACCIDENT DU TRAVAIL (#346 ; 3090, art. 11.4, KALIARTI000028157427,
///   `conventions/`) : « 100 % de sa rémunération nette pendant 30 jours
///   [...] et ce sans délai de carence », « complémentaire aux indemnités journalières versées par la sécurité sociale ».
///   Accident le lundi 02/11 apres sa journee, arret du 03 au 30/11 : 28 jours, tous dans les 30 premiers. Ce qu'il recoit
///   (le net a payer, plus les indemnites nettes de la caisse : 28 x 27,99 €, sans subrogation) egale le net de septembre,
///   ses nuitees remboursees mises a part, au centime pres. Avec ces indemnites, la convention fait mieux que la loi
///   (D1226-1 : 90 % du brut retire, moins les indemnites brutes), qui ne joue pas.
/// - DECEMBRE 2026, LA GRILLE DE L'AVENANT DU 23/07/2026 (#1101) : etendu le 24/11/2026, il vaut pour toute compagnie des
///   la paie de decembre. L'agent de maitrise au mois y est a 2 218,93 € : 2 218,93 x 9 % = 199,7037, soit 199,70 €.
#[test]
fn la_vie_d_un_technicien_au_mois_de_l_annexe_1() {
    let c = les_treteaux_et_leur_regisseur("technicien_au_mois");
    let entreprise = json!([["annexe_convention", "1"], ["jauge_annexe_1", "<=200"], ["emploie_des_permanents", true], ["date_de_versement_permanents", {"quand": "fin_du_mois"}]]);
    let changements: Vec<Value> = entreprise.as_array().unwrap().iter().map(|c| json!({"case": c[0], "valeur": c[1]})).collect();
    // La compagnie emploie des permanents, et FORTUNY a sa sante (L. 911-7), depuis l'embauche de 2020.
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": changements}), "2020-01-01"));
    let sante = json!([{"case": "sante_svp", "valeur": {"niveau": "1", "conjoint": false, "enfants": 0}}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "salarie", "cle": "FORTUNY", "changements": sante}), "2020-01-01"));
    let nuitee = json!({"rubrique": "nuitee", "quantite": {"unites": 2}, "taux": 50, "territoire": null, "cases": [], "lieu": null, "dates": ["2026-09-20", "2026-09-21"], "planning": []});
    let cdi = json!({"salarie": "FORTUNY", "nature": "cdi", "debut": "2020-01-01", "lieu": "Dijon", "salaire_mensuel": 2400, "quotite_contrat": nombre("151.67"), "lignes": [nuitee]});
    reussi(&valider(&c, "2026-09", None, &cdi, JOUR));

    let septembre = paie_ecrite(&c, "2026-09", "FORTUNY", None);
    assert_eq!(montant(&ligne(&septembre, "remuneration", "code", "prime_anciennete")["montant"]), grandeur("196.70"), "{}", septembre);
    assert_eq!(montant(&septembre["paie"]["brut"]), grandeur("2596.70"), "{}", septembre);
    let au_dela = septembre["paie"]["remuneration"].as_array().unwrap().iter().any(|x| x["code"] == "nuitee_au_dela");
    assert!(!au_dela, "{}", septembre);

    reussi(&route(&c, "suspension-enregistrer", json!({"salarie": "FORTUNY", "debut": "2026-10-01", "fin": "2026-10-31", "motif": "501"}), JOUR));
    // Lire le mois refait la paie qu'un imprevu change.
    reussi(&route(&c, "mois", json!({"mois": "2026-10"}), JOUR));
    let octobre = paie_ecrite(&c, "2026-10", "FORTUNY", None);
    assert!(!octobre["paie"]["remuneration"].as_array().unwrap().iter().any(|x| x["code"] == "prime_anciennete"), "{}", octobre);
    assert_eq!(montant(&octobre["paie"]["brut"]), grandeur("0"), "{}", octobre);
    // Un mois entier sans remuneration : le plafond se reduit de tous ses jours (CSS R. 242-2, I, al. 4 ; BOSS, assiette
    // generale, § 840, 880).
    assert_eq!(montant(&octobre["paie"]["plafond_urssaf"]), grandeur("0"), "{}", octobre);
    // L'absence ramenee au 15/10 : la prime perd la part que perd le salaire.
    reussi(&route(&c, "suspension-modifier", json!({"salarie": "FORTUNY", "debut": "2026-10-01", "fin": "2026-10-15"}), JOUR));
    reussi(&route(&c, "mois", json!({"mois": "2026-10"}), JOUR));
    let octobre = paie_ecrite(&c, "2026-10", "FORTUNY", None);
    let prime = montant(&ligne(&octobre, "remuneration", "code", "prime_anciennete")["montant"]);
    let salaire = montant(&octobre["paie"]["brut"]) - prime;
    assert!(salaire > Montant::ZERO && salaire < grandeur("2400"), "{}", octobre);
    let attendue = (salaire.par(socle::grandeurs::NonNul::de(grandeur::<Montant>("2400")).unwrap()) * grandeur::<Montant>("196.70")).au_centime();
    assert!((prime - attendue).abs() <= Montant::UN_CENTIME, "prime {:?}, {:?} attendus : {}", prime, attendue, octobre);

    let fin_novembre = "2026-11-30";
    reussi(&route(&c, "arret-enregistrer", json!({"salarie": "FORTUNY", "dernier_jour": "2026-11-02", "debut": "2026-11-03", "fin": "2026-11-30",
        "motif": "06", "date_accident": "2026-11-02"}), fin_novembre));
    reussi(&route(&c, "arret-indemnites", json!({"salarie": "FORTUNY", "dernier_jour": "2026-11-02", "ij_brute": "30.00", "ij_nette": "27.99"}), fin_novembre));
    reussi(&route(&c, "mois", json!({"mois": "2026-11"}), fin_novembre));
    let novembre = paie_ecrite(&c, "2026-11", "FORTUNY", None);
    let sans = montant(&septembre["paie"]["net_a_payer"]) - grandeur::<Montant>("100");
    let recu = montant(&novembre["paie"]["net_a_payer"]) + (0..28).map(|_| grandeur::<Montant>("27.99")).sum::<Montant>();
    assert!((recu - sans).abs() <= Montant::UN_CENTIME, "reçu {:?} (net de novembre + indemnités), net de septembre sans les nuitées {:?}", recu, sans);

    reussi(&route(&c, "mois", json!({"mois": "2026-12"}), "2026-12-30"));
    let decembre = paie_calculee(&c, "2026-12", "FORTUNY", "2026-12-30");
    assert_eq!(montant(&ligne_de_paie(&decembre, "prime_anciennete").expect("la prime")["montant"]), grandeur("199.70"), "{}", decembre);
}

/// L'AVANTAGE EN NATURE MAINTENU PENDANT UNE ABSENCE NE REDUIT PAS LE PLAFOND (#816). BOSS, assiette generale, § 830
/// (`atelier/reference/sources/boss/boss-assiette-generale-20260801.txt`, l. 1146-1157) : « Sont assimilées à une absence
/// rémunérée par l'employeur : [...] le maintien d'un avantage en nature par l'employeur », « Le plafond ne peut donc pas
/// être réduit ». FORTUNY, en CDI, est loge par la compagnie des octobre 2026 (un avantage de 300 €, genre 03, sur la carte
/// de son contrat paye au mois) ; il est en conge sans solde (motif 501) tout novembre, et le logement revient sur ce mois
/// sans qu'on le redise. Son plafond de novembre est entier : 4 005 € (le PSS mensuel de 2026, `bareme.json`) ; sans
/// le logement, il serait nul (`la_vie_d_un_technicien_au_mois_de_l_annexe_1`).
#[test]
fn l_avantage_en_nature_maintenu_pendant_un_mois_sans_solde_garde_le_plafond_entier() {
    let c = les_treteaux_et_leur_regisseur("avantage_maintenu");
    let entreprise = json!([["annexe_convention", "1"], ["jauge_annexe_1", "<=200"], ["emploie_des_permanents", true], ["date_de_versement_permanents", {"quand": "fin_du_mois"}]]);
    let changements: Vec<Value> = entreprise.as_array().unwrap().iter().map(|c| json!({"case": c[0], "valeur": c[1]})).collect();
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": changements}), "2020-01-01"));
    let sante = json!([{"case": "sante_svp", "valeur": {"niveau": "1", "conjoint": false, "enfants": 0}}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "salarie", "cle": "FORTUNY", "changements": sante}), "2020-01-01"));
    let logement = json!({"rubrique": "avantage_nature", "montant": 300, "genre": "03"});
    let cdi = json!({"salarie": "FORTUNY", "nature": "cdi", "debut": "2020-01-01", "lieu": "Dijon", "salaire_mensuel": 2400, "quotite_contrat": nombre("151.67"), "lignes": [logement]});
    // Un repas sans taux prend, sur une carte au mois comme sur un cachet, le tarif de la convention (17,85 €) : le calcul
    // paie ce que la carte montre. La carte est validée ensuite sans lui.
    let mut au_repas = cdi.clone();
    au_repas["lignes"] = json!([{"rubrique": "repas", "quantite": {"unites": 1}, "taux": null, "cases": ["restaurant"], "lieu": "Lyon", "dates": ["2026-10-12"], "planning": []}]);
    let id = reussi(&saisir(&c, "2026-10", None, &au_repas, JOUR))["engagement"].clone();
    let montree = carte_ouverte(&c, "2026-10", "FORTUNY", JOUR)["carte"]["lignes"][0].clone();
    let payee = ligne_de_paie(&paie_calculee(&c, "2026-10", "FORTUNY", JOUR), "repas").expect("le repas");
    assert_eq!((montant(&montree["montant"]), montant(&montree["taux_pris"]), montant(&payee["montant"])), (grandeur("17.85"), grandeur("17.85"), grandeur("17.85")), "{}", montree);
    reussi(&valider(&c, "2026-10", Some(&id), &cdi, JOUR));

    reussi(&route(&c, "suspension-enregistrer", json!({"salarie": "FORTUNY", "debut": "2026-11-01", "fin": "2026-11-30", "motif": "501"}), JOUR));
    reussi(&route(&c, "mois", json!({"mois": "2026-11"}), JOUR));
    let novembre = paie_ecrite(&c, "2026-11", "FORTUNY", None);
    assert_eq!(montant(&ligne(&novembre, "remuneration", "code", "avantage_nature")["montant"]), grandeur("300"), "{}", novembre);
    assert_eq!(montant(&novembre["paie"]["plafond_urssaf"]), grandeur("4005"), "{}", novembre);
}

/// Deux contrats d'usage de 10 heures, en 2025. Le seuil se compare au SMIC de reference des heures payees
/// (`droit::reduction::au_dela_du_seuil`) : 11,88 x 10 = 118,80 €, soit 267,30 € a 2,25 SMIC et 392,04 € a 3,3 SMIC.
/// - Mars, 10 h a 51,73 € : 517,30 €, au-dela des deux seuils. Maladie 517,30 x 13 % = 67,249, soit 67,25 € ;
///   allocations familiales 517,30 x 5,25 % = 27,15825, soit 27,16 €.
/// - Avril, 10 h a 30 € : 300 €, au-dela du seul seuil de la maladie. Maladie 300 x 13 % = 39,00 € ; allocations
///   familiales au taux reduit, 300 x 3,45 % = 10,35 €.
#[test]
fn le_complement_au_dela_du_seuil_du_bareme_2025() {
    let c = les_treteaux_et_leur_regisseur("complement_2025");
    // Le taux AT/MP de 2025 : celui que les Treteaux ont dit pour 2026, des le 01/01/2025.
    let atmp = json!([{"case": "taux_atmp", "valeur": {"code_risque": "923AD", "valeur": nombre("1.1"), "depuis": "2025-01-01"}}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "changements": atmp}), JOUR));
    let heures = |mois: &str, jour: &str, taux: &str| -> Value {
        let taux: serde_json::Number = taux.parse().unwrap();
        let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs",
            "lignes": [{"rubrique": "heure", "quantite": {"heures": 10}, "taux": taux, "lieu": null, "dates": [jour], "planning": []}]});
        reussi(&valider(&c, mois, None, &carte, JOUR));
        paie_ecrite(&c, mois, "FORTUNY", None)
    };
    let patronale = |paie: &Value, id: &str| (taux(&ligne(paie, "lignes", "id", id)["taux_pat"]), montant(&ligne(paie, "lignes", "id", id)["montant_pat"]));

    let mars = heures("2025-03", "2025-03-14", "51.73");
    assert_eq!(montant(&mars["paie"]["brut"]), grandeur("517.30"), "{}", mars);
    assert_eq!(patronale(&mars, "maladie"), (grandeur("13"), grandeur("67.25")), "{}", mars);
    assert_eq!(patronale(&mars, "famille"), (grandeur("5.25"), grandeur("27.16")), "{}", mars);

    let avril = heures("2025-04", "2025-04-11", "30.0");
    assert_eq!(montant(&avril["paie"]["brut"]), grandeur("300"), "{}", avril);
    assert_eq!(patronale(&avril, "maladie"), (grandeur("13"), grandeur("39.00")), "{}", avril);
    assert_eq!(patronale(&avril, "famille"), (grandeur("3.45"), grandeur("10.35")), "{}", avril);
}

/// LA JOURNEE DE PLUS DE 10 HEURES D'AMPLITUDE D'UN TECHNICIEN EN TOURNEE. « Pour une amplitude de travail supérieure à
/// 10 heures, les heures effectuées au-delà de 8 heures seront majorées de 25 % » (3090, annexe IV, titre III, art. 3.3.1,
/// KALIARTI000028157846, `atelier/reference/sources/kali-3090-annexe-iv-titre-iii/`). Une compagnie de l'annexe 4,
/// FORTUNY en CDDU 30 h a 17,28 € sur trois jours de 10 h, chaque jour coche : 3 x (10 - 8) = 6 h majorees,
/// 6 x 17,28 x 25 % = 25,92 €, et un brut de 30 x 17,28 + 25,92 = 544,32 €.
#[test]
fn la_journee_de_plus_de_10_heures_d_amplitude_majore_les_heures_au_dela_de_8() {
    let c = les_treteaux_et_leur_regisseur("amplitude");
    let annexe = json!([{"case": "annexe_convention", "valeur": "4"}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": annexe}), JOUR));
    let jours: Vec<Value> = ["2026-11-24", "2026-11-25", "2026-11-26"].iter().map(|j| json!({"jour": j, "cases": ["amplitude"]})).collect();
    let taux: serde_json::Number = "17.28".parse().unwrap();
    let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs",
        "lignes": [{"rubrique": "heure", "quantite": {"heures": 30}, "taux": taux, "lieu": null, "dates": jours, "planning": []}]});
    reussi(&valider(&c, "2026-11", None, &carte, JOUR));

    let paie = paie_ecrite(&c, "2026-11", "FORTUNY", None);
    assert_eq!(montant(&ligne(&paie, "remuneration", "code", "majoration_amplitude")["montant"]), grandeur("25.92"), "{}", paie);
    assert_eq!(montant(&paie["paie"]["brut"]), grandeur("544.32"), "{}", paie);
}

/// LA JOURNEE, TOUTES LIGNES COMPRISES, A CE QUE VAUT UNE DE SES HEURES, ET LE JOUR QUI PASSE FORCEMENT L'AMPLITUDE. « les heures de
/// travail effectif au-delà de 8 heures effectuées au cours d'une même journée, feront l'objet d'un paiement majoré de
/// 25 % » (avenant de salaires du 21/07/2025, note [1], KALIARTI000053721755,
/// `atelier/reference/sources/legifrance-3090-avenant-salaires-20250721.md`, l. 753) ; « Le salarié bénéficie d'un temps
/// de pause d'une durée minimale de 20 minutes par période de travail de 6 heures » (annexe IV, art. 3.2.7,
/// KALIARTI000028157839) : 9 h 40 de travail et 20 minutes de pause font 10 h d'amplitude. Une heure d'un jour a
/// deux taux vaut ce que le jour paie, sur ses heures. FORTUNY, en CDDU dans une compagnie de l'annexe 4 :
/// - le 24, 6 h a 17,28 € et 3 h a 20 €, coche sur la seconde ligne : 9 h, 163,68 €, 1 h majoree : 163,68 / 9 x 25 % = 4,55 € ;
/// - le 25, 9,75 h a 17,28 €, non coche : au-dela de 9 h 40, compte coche ; 1,75 h, 1,75 x 17,28 x 25 % = 7,56 € ;
/// - le 26, 9,5 h a 17,28 €, non coche : en deca de 9 h 40, rien.
/// Brut : 25,25 x 17,28 + 3 x 20 + 4,55 + 7,56 = 436,32 + 60 + 12,11 = 508,43 €. La route rend la case du 25 cochee de
/// base et obligatoire, l'etoile sur la colonne de la premiere ligne seule, et chaque majoration sous la premiere ligne de son jour.
#[test]
fn la_journee_compte_toutes_ses_lignes_et_se_coche_au_dela_de_9_h_40() {
    let c = les_treteaux_et_leur_regisseur("amplitude_de_la_journee");
    let annexe = json!([{"case": "annexe_convention", "valeur": "4"}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": annexe}), JOUR));
    let heures = |h: &str| json!({"heures": nombre(h)});
    let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs", "lignes": [
        {"rubrique": "heure", "quantite": heures("25.25"), "taux": nombre("17.28"), "lieu": null, "planning": [], "dates": [
            {"jour": "2026-11-24", "quantite": heures("6")},
            {"jour": "2026-11-25", "quantite": heures("9.75")},
            {"jour": "2026-11-26", "quantite": heures("9.5")}]},
        {"rubrique": "heure", "quantite": heures("3"), "taux": nombre("20"), "lieu": null, "planning": [], "dates": [
            {"jour": "2026-11-24", "quantite": heures("3"), "cases": ["amplitude"]}]}
    ]});
    let r = saisir(&c, "2026-11", None, &carte, JOUR);
    let engagement = reussi(&r)["engagement"].clone();

    let ap = route(&c, "apercu", json!({"mois": "2026-11", "engagement": engagement, "details": [0, 1]}), JOUR);
    let lignes = reussi(&ap)["paies"][0]["carte"]["lignes"].clone();
    let case = |l: &Value, j: usize| l["par_jour"]["jours"][j]["cases"].as_array().unwrap().last().unwrap().clone();
    let le_25 = case(&lignes[0], 1);
    assert_eq!((&le_25["valeur"], &le_25["prerempli"], &le_25["obligatoire"]), (&json!(null), &json!(true), &json!(true)), "{}", lignes);
    assert_eq!(case(&lignes[0], 2)["obligatoire"], json!(false), "{}", lignes);
    let mut posees: Vec<Montant> = lignes[0]["posees"].as_array().unwrap().iter().map(|x| montant(&x["montant"])).collect();
    posees.sort();
    assert_eq!(posees, vec![grandeur("4.55"), grandeur("7.56")], "{}", lignes);

    reussi(&route(&c, "valider-engagement", json!({"mois": "2026-11", "engagement": engagement}), JOUR));
    let paie = paie_ecrite(&c, "2026-11", "FORTUNY", None);
    let mut majorations: Vec<Montant> = paie["paie"]["remuneration"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["code"] == "majoration_amplitude")
        .map(|x| montant(&x["montant"]))
        .collect();
    majorations.sort();
    assert_eq!(majorations, vec![grandeur("4.55"), grandeur("7.56")], "{}", paie);
    assert_eq!(montant(&paie["paie"]["brut"]), grandeur("508.43"), "{}", paie);
}

/// LES HEURES SUPPLEMENTAIRES D'UN TECHNICIEN EN CDDU, MOINS L'AMPLITUDE. « Les heures supplémentaires sont payées au taux
/// majoré de 25 % de la 36e à la 43e heure et au taux de 50 % à compter de la 44e heure » (3090, annexe IV, art. 3.2.9) ;
/// la majoration d'amplitude « sera déduite des éventuelles majorations pour heures supplémentaires » (art. 3.3.1,
/// `atelier/reference/sources/kali-3090-annexe-iv-titre-iii/`). FORTUNY, en CDDU dans une compagnie de l'annexe 4, 10 h
/// par jour a 17,28 € du lundi 23 au vendredi 27/11/2026 (ticket #786) : amplitude 5 x 2 x 17,28 x 25 % = 43,20 € ;
/// heures supplementaires 8 x 17,28 x 25 % = 34,56 € et 7 x 17,28 x 50 % = 60,48 € ; deduite, -43,20 € ; brut
/// 50 x 17,28 + 43,20 + 95,04 - 43,20 = 959,04 €.
#[test]
fn les_heures_supplementaires_de_la_semaine_d_un_technicien_moins_l_amplitude() {
    let c = les_treteaux_et_leur_regisseur("heures_supplementaires");
    let annexe = json!([{"case": "annexe_convention", "valeur": "4"}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": annexe}), JOUR));
    let jours: Vec<Value> = ["2026-11-23", "2026-11-24", "2026-11-25", "2026-11-26", "2026-11-27"].iter().map(|j| json!({"jour": j, "quantite": {"heures": 10}})).collect();
    let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs",
        "lignes": [{"rubrique": "heure", "quantite": {"heures": 50}, "taux": nombre("17.28"), "lieu": null, "dates": jours, "planning": []}]});
    reussi(&valider(&c, "2026-11", None, &carte, JOUR));

    let paie = paie_ecrite(&c, "2026-11", "FORTUNY", None);
    let de = |code: &str| -> Vec<Montant> {
        let mut v: Vec<Montant> = paie["paie"]["remuneration"].as_array().unwrap().iter().filter(|x| x["code"] == code).map(|x| montant(&x["montant"])).collect();
        v.sort();
        v
    };
    assert_eq!(de("majoration_amplitude"), vec![grandeur("43.20")], "{}", paie);
    assert_eq!(de("majoration_heures_supplementaires"), vec![grandeur("34.56"), grandeur("60.48")], "{}", paie);
    assert_eq!(montant(&paie["paie"]["brut"]), grandeur("959.04"), "{}", paie);
}

/// LES PRIMES DU TRAVAIL ENTRENT DANS LE PRIX DES HEURES SUPPLEMENTAIRES (BOSS, heures supplementaires, § 310,
/// `boss-heures-supplementaires-20260601.txt`). La semaine de l'essai d'avant, et une prime de 35 € : 35 € sur les 35 heures
/// legales, 1 € l'heure. Majorations 8 x 18,28 x 25 % = 36,56 € et 7 x 18,28 x 50 % = 63,98 € ; la part elle-meme,
/// 15 x 1 = 15 € ; l'amplitude, sans la prime. La prime que rien ne lie au travail n'y change rien.
#[test]
fn la_prime_du_travail_entre_dans_les_heures_supplementaires_d_un_technicien() {
    let c = les_treteaux_et_leur_regisseur("prime_et_heures_supplementaires");
    let annexe = json!([{"case": "annexe_convention", "valeur": "4"}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": annexe}), JOUR));
    // Une semaine de 35 heures, puis une de 50 : la prime se partage sur leurs 70 heures legales.
    let jour = |j: u32| json!({"jour": format!("2026-11-{}", j), "quantite": {"heures": if j < 23 { 7 } else { 10 }}});
    let jours: Vec<Value> = (16..=20).chain(23..=27).map(jour).collect();
    let prime = |rubrique: &str, montant: u32| json!({"rubrique": rubrique, "montant": montant});
    let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs",
        "lignes": [{"rubrique": "heure", "quantite": {"heures": 85}, "taux": nombre("17.28"), "lieu": null, "dates": jours, "planning": []},
            prime("prime", 70), prime("prime_sans_lien_avec_le_travail", 100)]});
    reussi(&valider(&c, "2026-11", None, &carte, JOUR));
    let paie = paie_ecrite(&c, "2026-11", "FORTUNY", None);
    let de = |code: &str| -> Vec<Montant> {
        let mut v: Vec<Montant> = paie["paie"]["remuneration"].as_array().unwrap().iter().filter(|x| x["code"] == code).map(|x| montant(&x["montant"])).collect();
        v.sort();
        v
    };
    assert_eq!(de("majoration_heures_supplementaires"), vec![grandeur("36.56"), grandeur("63.98")], "{}", paie);
    assert_eq!(de("primes_des_heures_supplementaires"), vec![grandeur("15.00")], "{}", paie);
    assert_eq!(montant(&paie["paie"]["brut"]), grandeur("1754.34"), "{}", paie);
}

/// LA MUTUELLE D'UN MOIS COMMENCE SUIT CE QUE L'ORGANISME DEMANDE (Leandre, 26/12/2026) : aux jours du contrat, comme le
/// plafond (CSS R. 242-2, I, al. 3), ou le mois entier. FORTUNY, en CDI le 16/11/2026, 15 jours sur 30 : la sante en compte
/// la moitie, puis le double quand la compagnie dit « Le mois entier ». Le plafond des cotisations, lui, ne bouge pas.
#[test]
fn la_mutuelle_d_un_mois_commence_se_compte_aux_jours_ou_en_entier() {
    let c = les_treteaux_et_leur_regisseur("mutuelle_d_un_mois_commence");
    let entreprise = json!([{"case": "annexe_convention", "valeur": "1"}, {"case": "jauge_annexe_1", "valeur": "<=200"}, {"case": "emploie_des_permanents", "valeur": true},
        {"case": "date_de_versement_permanents", "valeur": {"quand": "fin_du_mois"}}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": entreprise}), JOUR));
    let sante = json!([{"case": "sante_svp", "valeur": {"niveau": "1", "conjoint": false, "enfants": 0}}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "salarie", "cle": "FORTUNY", "changements": sante}), JOUR));
    let cdi = json!({"salarie": "FORTUNY", "nature": "cdi", "debut": "2026-11-16", "lieu": "Dijon", "salaire_mensuel": 2400, "quotite_contrat": nombre("151.67"), "lignes": []});
    let la_paie = |nom: &str| {
        let p = paie_calculee(&c, "2026-11", "FORTUNY", "2026-11-30");
        let sante: Montant = p["lignes"].as_array().unwrap().iter()
            .filter(|x| x["id"] == "mutuelle")
            .map(|x| montant(&x["montant_sal"]) + montant(&x["montant_pat"]))
            .sum();
        assert!(sante > Montant::ZERO, "{} : aucune santé : {}", nom, p);
        (sante, montant(&p["plafond_urssaf"]))
    };
    reussi(&valider(&c, "2026-11", None, &cdi, "2026-11-30"));
    let (aux_jours, plafond) = la_paie("aux jours");
    let entier = json!([{"case": "sante_permanents", "valeur": {"mois_commence": "mois_entier"}}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": entier}), "2026-11-01"));
    let (le_mois, meme_plafond) = la_paie("le mois entier");
    assert!((le_mois - aux_jours - aux_jours).abs() <= Montant::UN_CENTIME + Montant::UN_CENTIME, "aux jours {:?}, le mois entier {:?}", aux_jours, le_mois);
    assert_eq!(plafond, meme_plafond);
}

/// LES PALIERS DE L'ANNEE DE LA 1285 (VI.12 : 25 % « pour chacune des 80 premières heures supplémentaires », 50 % pour les
/// suivantes) RANGENT LES HEURES DU MOIS L'UNE APRES L'AUTRE. FORTUNY, en CDDU, 9 h 30 par jour a 18 € du lundi au samedi,
/// quatre semaines de novembre 2026 : 22 h au-dela de 35 par semaine, 88 en tout ; 80 x 18 x 25 % = 360 € et
/// 8 x 18 x 50 % = 72 € ; brut 228 x 18 + 432 = 4 536 €.
#[test]
fn les_heures_supplementaires_d_un_technicien_de_la_1285_suivent_les_paliers_de_l_annee() {
    let c = les_treteaux_et_leur_regisseur("heures_supplementaires_1285");
    let idcc = json!([{"case": "idcc", "valeur": "1285"}, {"case": "annexe_convention", "valeur": null}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": idcc}), JOUR));
    let jours: Vec<Value> = [2, 9, 16, 23].iter().flat_map(|l| (0..6).map(move |j| l + j)).map(|j| json!({"jour": format!("2026-11-{:02}", j), "quantite": {"heures": nombre("9.5")}})).collect();
    let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs",
        "lignes": [{"rubrique": "heure", "quantite": {"heures": 228}, "taux": 18, "lieu": null, "dates": jours, "planning": []}]});
    reussi(&valider(&c, "2026-11", None, &carte, JOUR));
    let paie = paie_ecrite(&c, "2026-11", "FORTUNY", None);
    let mut majorations: Vec<Montant> =
        paie["paie"]["remuneration"].as_array().unwrap().iter().filter(|x| x["code"] == "majoration_heures_supplementaires").map(|x| montant(&x["montant"])).collect();
    majorations.sort();
    assert_eq!(majorations, vec![grandeur("72.00"), grandeur("360.00")], "{}", paie);
    assert_eq!(montant(&paie["paie"]["brut"]), grandeur("4536.00"), "{}", paie);
}

/// LA SEMAINE PARTAGEE ENTRE DEUX CONTRATS NE PAIE SES HEURES SUPPLEMENTAIRES QU'UNE FOIS (bug du 02/12/2026 : chaque paie
/// comptait les heures de l'autre « avant » elle). FORTUNY, deux CDDU dans la semaine du 23/11/2026, 10 h par jour a
/// 17,28 € : A du lundi au mercredi (30 h, aucune heure supplementaire ; amplitude 3 x 2 x 17,28 x 25 % = 25,92 €), B
/// jeudi et vendredi (20 h, de la 31e a la 50e heure : 8 h a 25 % = 34,56 € et 7 h a 50 % = 60,48 € ; amplitude 17,28 €).
/// L'amplitude de la semaine (43,20 €) se deduit des heures supplementaires (3.3.1), dans la paie qui les porte : B
/// -43,20 €. Bruts : A 30 x 17,28 + 25,92 = 544,32 € ; B 20 x 17,28 + 17,28 + 95,04 - 43,20 = 414,72 €.
#[test]
fn la_semaine_partagee_entre_deux_contrats_ne_paie_ses_heures_supplementaires_qu_une_fois() {
    let c = les_treteaux_et_leur_regisseur("semaine_partagee");
    let annexe = json!([{"case": "annexe_convention", "valeur": "4"}]);
    reussi(&route(&c, "enregistrer-fiche", json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": annexe}), JOUR));
    let carte = |jours: &[&str]| {
        let dates: Vec<Value> = jours.iter().map(|j| json!({"jour": j, "quantite": {"heures": 10}})).collect();
        json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs",
            "lignes": [{"rubrique": "heure", "quantite": {"heures": 10 * jours.len()}, "taux": nombre("17.28"), "lieu": null, "dates": dates, "planning": []}]})
    };
    reussi(&valider(&c, "2026-11", None, &carte(&["2026-11-23", "2026-11-24", "2026-11-25"]), JOUR));
    reussi(&valider(&c, "2026-11", None, &carte(&["2026-11-26", "2026-11-27"]), JOUR));
    let f: Value = serde_json::from_str(&std::fs::read_to_string(c.join("paies/2026-11.json")).unwrap()).unwrap();
    let mut bruts: Vec<Montant> =
        f["paies"].as_array().unwrap().iter().filter(|e| e["salarie"] == "FORTUNY").map(|e| montant(&e["presente"]["paie"]["brut"])).collect();
    bruts.sort();
    assert_eq!(bruts, vec![grandeur("414.72"), grandeur("544.32")], "{}", f);
}

/// UNE LIGNE REMPLIE CHANGE DE RUBRIQUE : elle repart a neuf, sans jour, ni quantite, ni l'ancien taux (Leandre, 24/12/2026 :
/// « changer de rubrique doit tout supprimer »). Douze heures devenues « Nuitée » se refusaient, leur quantite gardee dans
/// l'autre unite (ticket #1082). La rubrique qu'elle a deja, choisie de nouveau, ne change rien.
#[test]
fn une_ligne_remplie_qui_change_de_rubrique_repart_a_neuf() {
    let c = les_treteaux_et_leur_regisseur("change_de_rubrique");
    let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs", "lignes": [
        {"rubrique": "heure", "quantite": {"heures": 12}, "taux": 20, "lieu": null, "planning": [], "dates": ["2026-11-24", "2026-11-25"]}]});
    let id = reussi(&saisir(&c, "2026-11", None, &carte, JOUR))["engagement"].clone();
    let ligne = || {
        let vue = crate::outils::saisie(&c, crate::outils::le_mois("2026-11"));
        vue["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FORTUNY").unwrap()["lignes"][0].clone()
    };
    let devient = |rubrique: &str| -> Value {
        let geste = json!({"geste": "rubrique", "ligne": 0, "rubrique": rubrique});
        reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": {"ecrite": id}, "changements": [{"case": "ligne", "valeur": geste}]}), JOUR));
        ligne()
    };
    let avant = ligne();
    assert_eq!(devient("heure"), avant);
    for rubrique in ["nuitee", "semaine", "heure"] {
        let l = devient(rubrique);
        assert_eq!((&l["rubrique"], &l["dates"]), (&json!(rubrique), &json!([])), "{}", l);
        assert!(l["quantite"].is_null() && l["taux"] != avant["taux"], "{}", l);
    }
}

/// LA QUANTITE SUIT LES JOURS (un bug qui a echappe : un jour retire laissait sa part payee, deux cachets pour un jour).
/// Douze heures sur trois jours, un jour retire : huit heures. Deux nuits posees par leurs jours : deux nuitées ; une de
/// plus au calendrier, trois.
#[test]
fn la_quantite_d_une_ligne_suit_ses_jours() {
    let c = les_treteaux_et_leur_regisseur("quantite_suit_les_jours");
    let carte = json!({"salarie": "FORTUNY", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs", "lignes": [
        {"rubrique": "heure", "quantite": {"heures": 12}, "taux": 20, "lieu": null, "planning": [], "dates": ["2026-11-24", "2026-11-25", "2026-11-26"]},
        {"rubrique": "nuitee", "quantite": {"unites": 2}, "taux": 50, "territoire": null, "cases": [], "lieu": null, "planning": [], "dates": ["2026-11-24", "2026-11-25"]}]});
    let id = reussi(&saisir(&c, "2026-11", None, &carte, JOUR))["engagement"].clone();
    let geste = |g: Value, rang: usize| -> Value {
        reussi(&route(&c, "enregistrer-saisie", json!({"mois": "2026-11", "carte": {"ecrite": id}, "changements": [{"case": "ligne", "valeur": g}]}), JOUR));
        let vue = crate::outils::saisie(&c, crate::outils::le_mois("2026-11"));
        vue["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FORTUNY").unwrap()["lignes"][rang]["quantite"].clone()
    };
    let egale = |q: Value, unite: &str, n: &str| assert_eq!(grandeur::<Montant>(q[unite].to_string().trim_matches('"')), grandeur(n), "{}", q);
    egale(geste(json!({"geste": "retirer_un_jour", "ligne": 0, "jour": "2026-11-25"}), 0), "heures", "8");
    egale(geste(json!({"geste": "jours", "ligne": 0, "jours": ["2026-11-24"]}), 0), "heures", "4");
    egale(geste(json!({"geste": "jours", "ligne": 1, "jours": ["2026-11-24", "2026-11-25", "2026-11-26"]}), 1), "unites", "3");
}

/// « NON » EST UNE REPONSE, LA OU IL SE CHOISIT : le conjoint couvert par la complementaire santé (un bug qui a echappe :
/// « Rien n'a changé », et la paie le redemandait). Il s'ecrit une fois ; redit, rien ne change.
#[test]
fn un_non_choisi_s_enregistre() {
    let c = les_treteaux_et_leur_regisseur("non_choisi");
    let pose = |sante: Value| reussi(&route(&c, "enregistrer-fiche", json!({"nom": "salarie", "cle": "FORTUNY", "changements": [{"case": "sante_svp", "valeur": sante}]}), JOUR)).clone();
    pose(json!({"niveau": "1", "enfants": 0}));
    pose(json!({"niveau": "1", "enfants": 0, "conjoint": false}));
    let fiche = std::fs::read_to_string(c.join("config/salaries.json")).unwrap();
    assert!(fiche.replace(char::is_whitespace, "").contains("\"conjoint\":false"), "{}", fiche);
}
