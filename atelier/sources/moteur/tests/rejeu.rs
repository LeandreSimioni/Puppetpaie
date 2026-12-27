//! LE REJEU DES SCENARIOS DU BANC D'ESSAI. Un scenario enregistre dans l'interface (`atelier/outils/banc/`,
//! `routes/src/scenario.rs`) se rejoue sans navigateur et reproduit la compagnie, octet pour octet d'un rejeu a l'autre ;
//! ses sorties (paies, DSN, DPAE, bulletins, certificats Conges Spectacles, journaux) se comparent a un oracle.
//!
//! SEUL DANS `tests/` : le rejeu simule le temps du moteur, qui est celui du processus (`socle/src/temps.rs`), comme un
//! fichier qui pose une variable d'environnement.
//!
//! Chaque fictive de la phase 4 aura son test ici, sur ce modele : `outils::rejeu::rejouer_et_comparer("<nom>", ...)`.
#![forbid(unsafe_code)]

#[path = "outils/mod.rs"]
pub mod outils;

use outils::{le_jour, le_mois};
use serde_json::{json, Value};

fn novembre() -> socle::mois::Mois {
    le_mois("2026-11")
}

/// L'instant dont les secondes depuis 1970 sont celles de l'heure naive du `jour` a `heure` (`HH:MM`) : cette heure-la
/// en UTC, lue par sa forme (`socle::paris::ecrit::minute_utc`).
fn instant_naif(jour: socle::date::Jour, heure: &str) -> socle::paris::Moment {
    socle::paris::ecrit::minute_utc::deserialize(Value::String(format!("{}T{}Z", jour.iso(), heure))).unwrap()
}

/// LES TRETEAUX DU BANC : le petit scenario de la preuve, joue au banc. Une compagnie ajoutee par le « + »
/// de la fabrique des fictives, configuree juste assez pour payer (convention 3090), une comedienne, deux cachets les 20 et
/// 21/11/2026 ; puis le geste d'atelier qui rend ses envois simules, et le calendrier avance au 20/11, au 01/12, au 16/12 :
/// l'horloge de la fictive valide l'engagement, depose la DPAE (test puis reel), fabrique et depose la DSN de novembre et
/// son signalement d'amorcage (test puis reel, chacun sur le bilan de son test), envoie les documents.
#[test]
fn les_treteaux_du_banc_se_rejouent_et_rendent_les_memes_sorties() {
    let releve = outils::rejeu::rejouer_et_comparer("treteaux-du-banc", &outils::dossier_de_test("rejeu", "treteaux"));
    let f = &releve["fichiers"];

    // Le contrat de la vie d'une fictive : la DPAE et la DSN du mois partent en reel (jouees), chacune sur le bilan de son
    // test (`depot_acte::ouverture_du_reel`) ; le mois a ses bulletins et ses certificats CS.
    let depots = f["journal/depots.jsonl"].as_array().expect("le journal des depots");
    let reel = |quoi: &str, fichier: &str| {
        depots.iter().any(|l| l["quoi"] == json!(quoi) && l["mode"] == json!("reel") && l["accepte"] == json!(true) && l["fichier"] == json!(fichier))
    };
    assert!(reel("dsn", "DSN_Novembre2026.dsn"), "la DSN de novembre doit partir en reel");
    assert!(reel("dsn", "Amorcage01_FULLER_20261120.dsn"), "le signalement d'amorcage doit partir en reel");
    assert!(depots.iter().any(|l| l["quoi"] == json!("dpae") && l["mode"] == json!("reel") && l["accepte"] == json!(true)), "la DPAE doit partir en reel");
    for doc in ["sorties/2026-11/envoi/Bulletin_FULLER_Novembre2026.pdf", "sorties/2026-11/envoi/CertificatCS_FULLER_Novembre2026.pdf"] {
        assert!(f.get(doc).is_some(), "{} manque", doc);
    }
    // La compagnie ajoutee le 02/11/2026 ne coche aucune echeance de 2026 fermee avant.
    let cochees = f["config/echeancier.json"]["fait"].as_object().map(|m| m.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
    assert!(cochees.is_empty(), "echeances cochees : {:?}", cochees);
    // L'AER CINEMA SPECTACLE (`aer::due`, `aer_fictive`) : la DSN mensuelle de novembre, qui porte la fin du contrat de la
    // comedienne, recoit son retour 46 et l'AER signee part avec ses documents ; le signalement d'amorcage (nature 08) n'en
    // recoit aucun -- France Travail n'edite l'AER que depuis la mensuelle.
    let natures = |fichier: &str| -> Vec<Value> {
        depots
            .iter()
            .filter(|l| l["quoi"] == json!("dsn") && l["mode"] == json!("reel") && l["fichier"] == json!(fichier))
            .flat_map(|l| l["retours"].as_array().cloned().unwrap_or_default())
            .map(|r| r["nature"].clone())
            .collect()
    };
    assert!(natures("DSN_Novembre2026.dsn").contains(&json!("46")), "{:?}", natures("DSN_Novembre2026.dsn"));
    assert!(!natures("Amorcage01_FULLER_20261120.dsn").contains(&json!("46")), "{:?}", natures("Amorcage01_FULLER_20261120.dsn"));
    assert!(f.get("sorties/2026-11/envoi/AER_FULLER_Novembre2026.pdf").is_some(), "l'AER de novembre manque");
    // Deux cachets de 150 € : 300 € de brut.
    let paie = &releve["paies"]["2026-11"]["paies"][0];
    assert_eq!(paie["brut"], json!("300"), "{}", paie);

    // UN SECOND REJEU, ailleurs, rend exactement le meme releve : rien n'y depend du hasard ni de l'heure de la machine.
    // Il se lit en chemin, le soir de l'embauche et celui de l'echeance : la DSN de novembre est a deposer tant que
    // l'echeance n'est pas venue, puis faite ; elle declare alors le contrat de la comedienne, et son bulletin porte ses
    // deux cachets.
    let mut soirs = Vec::new();
    let (r2, racine2) = outils::rejeu::rejouer_et_lire("treteaux-du-banc", &outils::dossier_de_test("rejeu", "treteaux-bis"), &[le_jour("2026-11-20"), le_jour("2026-12-16")], |s| {
        let contrat = s.bloc_dsn(novembre(), "FULLER").into_iter().find(|(k, _)| k == "S21.G00.40.009").map(|(_, v)| v);
        soirs.push((s.jour.clone(), s.case("2026-11", "dsn"), contrat, s.ligne_de_bulletin("2026-11", "FULLER", "Cachet")));
    });
    assert_eq!(soirs[0].1, ["a_faire"], "le 20/11 : {:?}", soirs[0]);
    assert_eq!((&soirs[0].2, &soirs[0].3), (&None, &None), "le 20/11, ni DSN ni bulletin : {:?}", soirs[0]);
    assert_eq!(soirs[1].1, ["fait"], "le 16/12 : {:?}", soirs[1]);
    assert_eq!(soirs[1].2.as_deref(), Some("FU1.26.01"), "le 16/12 : {:?}", soirs[1]);
    assert!(soirs[1].3.as_deref().is_some_and(|l| l.contains("2")), "le 16/12 : {:?}", soirs[1]);
    let fin = r2.fin.unwrap().jour_de_paris();
    let jour = fin.iso();
    let second: Value = outils::rejeu::sorties(&racine2, fin);
    assert!(second == releve, "deux rejeux du meme scenario ne rendent pas les memes sorties");

    // UNE PIECE PARTIE DONT LE FICHIER MANQUE SE REFAIT A L'IDENTIQUE (`depart::piece_partie`, route `piece-partie`) :
    // `sorties/` effacee, chaque piece partie du mois a les octets d'avant ; l'AER se relit dans `retours/`.
    let pieces = [
        "2026-11/DPAE_Novembre2026_20261120-0700.txt",
        "2026-11/DPAE_Novembre2026_20261120-0700.txt.zip",
        "2026-11/Amorcage01_FULLER_20261120.dsn",
        "2026-11/envoi/Contrat_FULLER_FU1.26.01_Novembre2026.pdf",
        "2026-11/envoi/AER_FULLER_Novembre2026.pdf",
        "2026-11/DSN_Novembre2026.dsn",
        "2026-11/envoi/Bulletin_FULLER_Novembre2026.pdf",
        "2026-11/envoi/CertificatCS_FULLER_Novembre2026.pdf",
        "2026-11/Bulletins_Novembre2026.pdf",
        "2026-11/CertificatsCS_Novembre2026.pdf",
    ];
    let avant: Vec<Vec<u8>> = pieces.iter().map(|p| std::fs::read(racine2.join("sorties").join(p)).unwrap()).collect();
    std::fs::remove_dir_all(racine2.join("sorties")).unwrap();
    for (p, octets) in pieces.iter().zip(&avant) {
        let nom = p.rsplit('/').next().unwrap();
        let r = outils::route(&racine2, "piece-partie", json!({"mois": "2026-11", "fichier": nom}), &jour);
        assert_eq!(outils::reussi(&r)["a_regarder"], json!(format!("sorties/{}", p)), "{}", r);
        assert!(std::fs::read(racine2.join("sorties").join(p)).unwrap() == *octets, "{} ne se refait pas a l'identique", p);
    }
}

/// La demo Les Faisceaux sans la civilite du contact DSN. La DSN
/// de janvier ne se fabrique pas (le moteur la refuse) ; l'horloge n'envoie donc pas ses documents aux salaries -- elle
/// les envoie apres la DSN du mois, jamais avant.
#[test]
fn les_documents_d_un_mois_qui_n_est_pas_parti_ne_partent_pas() {
    let d = outils::dossier_de_test("rejeu", "faisceaux-sans-civilite");
    let (r, racine) = outils::rejeu::rejouer("faisceaux-sans-civilite", &d);
    assert!(r.horloge.iter().any(|p| p.contains("DSN de janvier 2026 déposée") && p.contains("non joué")), "{:?}", r.horloge);
    let depots = outils::journal(&racine);
    let documents = depots.as_array().unwrap().iter().filter(|l| l["quoi"] == json!("documents")).count();
    assert_eq!(documents, 0, "des documents sont partis pour un mois sans DSN : {}", depots);
    assert!(!r.horloge.iter().any(|p| p.contains("documents")), "{:?}", r.horloge);
}

/// Un engagement dont un envoi reel accepte est parti (la DPAE, la DSN de novembre des Treteaux) ne se supprime
/// pas. La route avertit et rien n'est ecrit : l'engagement reste tel qu'il etait.
#[test]
fn un_engagement_dont_un_envoi_est_parti_ne_se_supprime_pas() {
    let (_, racine) = outils::rejeu::rejouer("treteaux-du-banc", &outils::dossier_de_test("rejeu", "parti"));
    let ecrits = || [racine.join("engagements/2026-11.json"), racine.join("paies/2026-11.json")].map(|p| std::fs::read(p).unwrap());
    let avant = ecrits();
    let charge = json!({"mois": "2026-11", "engagement": outils::adresse_a(&racine, novembre(), 0), "confirme": false});
    let r = outils::route(&racine, "retirer-engagement", charge, "2026-12-16");
    assert!(outils::reussi(&r)["avertissement"]["encarts"][0]["phrase"].is_string(), "{}", r);
    assert!(ecrits() == avant, "l'avertissement a ecrit l'engagement");
    // Sa DPAE, partie en reel, ne repart pas sans que la personne l'ait lu (ticket #905 : un agent l'a redeposee, et
    // l'Urssaf l'a recue deux fois) : un oui dit pour autre chose (le meme geste rejoue) la redemande.
    let deposer = |forcer: Value| outils::route(&racine, "deposer", json!({"quoi": "dpae", "mois": "2026-11", "mode": "reel", "forcer": forcer}), "2026-12-16");
    for lus in [json!(null), json!(["sans_test"])] {
        let r = deposer(lus);
        assert!(r["refus"]["phrase"].as_str().is_some_and(|p| p.starts_with("Déjà déclarée : FULLER")), "{}", r);
        assert!(r["refus"]["a_part"]["confirmer"]["valeur"].as_array().is_some_and(|v| v.contains(&json!("deja_declaree"))), "{}", r);
    }
    outils::reussi(&deposer(json!(["deja_declaree", "sans_test"])));
}

/// L'engagement des Treteaux, sa DPAE et sa DSN de novembre parties, devient non actif apres la veille de
/// l'echeance de novembre. Ressort la DSN de novembre a corriger ; la DSN de decembre porte la
/// correction qui annule tout ce qui avait ete declare pour lui, et rien a la place (cahier technique DSN 2027.1,
/// `atelier/reference/norme-dsn/texte-2027/chapitre-2-principes-de-constitution.txt`, §2.1.2.1 et §2.1.3.6). Partie,
/// elle ne se porte plus.
///
/// La ligne DSN de decembre : la correction de novembre a porter la rend a deposer (§2.1.2.1 : une correction « donne
/// lieu à la déclaration d'une correction dans la DSN suivante »).
#[test]
fn un_engagement_non_actif_fait_annuler_ce_qui_a_ete_declare_pour_lui() {
    use engagement::etats::ARefaire;
    let (_, racine) = outils::rejeu::rejouer("treteaux-du-banc", &outils::dossier_de_test("rejeu", "non-actif"));
    let dsn_de_decembre = || -> Vec<String> {
        let r = outils::route(&racine, "etat-du-mois", json!({"mois": "2026-12"}), "2026-12-16");
        let etapes = outils::reussi(&r)["etapes"].as_array().unwrap().clone();
        let dsn = etapes.iter().find(|e| e["cle"] == json!("dsn")).expect("la ligne DSN").clone();
        dsn["groupes"].as_array().unwrap().iter().map(|g| g["etat"].as_str().unwrap().to_string()).collect()
    };
    let charge = json!({"mois": "2026-11", "engagement": outils::adresse_a(&racine, novembre(), 0), "confirme": true});
    outils::reussi(&outils::route(&racine, "retirer-engagement", charge, "2026-12-16"));
    assert_eq!(dsn_de_decembre(), ["a_faire"], "la DSN de décembre porte la correction de novembre");

    let ctx = |j: socle::date::Jour| mur::contexte(&racine, Some(j)).unwrap();
    let na = engagement::etats::non_actifs_du_mois(&ctx(le_jour("2026-12-16")), novembre()).unwrap().pop().expect("l'engagement non actif");
    let a_refaire = na.a_refaire(&envois::journal::lu(&racine).map(|j| j.departs).unwrap());
    assert!(a_refaire.iter().any(|a| matches!(a, ARefaire::Dsn { mois, .. } if mois.to_string() == "2026-11")), "{:?}", a_refaire);

    // La DSN de decembre : le versement de la correction annule celui de novembre, montant pour montant.
    outils::reussi(&outils::route(&racine, "depot-apercu", json!({"mois": "2026-12"}), "2026-12-16"));
    let lire = |rel: &str| std::fs::read(racine.join(rel)).unwrap().iter().map(|&o| o as char).collect::<String>();
    let (novembre, decembre) = (lire("sorties/2026-11/DSN_Novembre2026.dsn"), lire("sorties/2026-12/DSN_Decembre2026.dsn"));
    let montants = |dsn: &str, rubriques: &[&str]| -> Vec<socle::grandeurs::Montant> {
        outils::individu(dsn, "FULLER").into_iter().filter(|(k, _)| rubriques.contains(&k.as_str())).map(|(_, v)| socle::grandeurs::lu::norme(&v).unwrap()).collect()
    };
    let annules = |r: &[&str]| montants(&novembre, r).into_iter().map(|m| -m).collect::<Vec<_>>();
    for r in [&["S21.G00.50.002", "S21.G00.50.004"][..], &["S21.G00.78.004"], &["S21.G00.81.004"]] {
        assert!(!annules(r).is_empty(), "{:?}", r);
        assert_eq!(montants(&decembre, r), annules(r), "{:?}", r);
    }
    let brut = |dsn: &str| montants(dsn, &["S21.G00.51.013"]).into_iter().filter(|m| !m.est_nul()).collect::<Vec<_>>();
    assert_eq!(brut(&decembre), brut(&novembre).into_iter().map(|m| -m).collect::<Vec<_>>());

    // Partie sur la version du non actif, la correction ne ressort plus et ne se porte plus en janvier.
    let mut e = envois::journal::Envoi::nouveau(socle::mode::Mode::Reel, "test", true, "", "", envois::journal::DetailDsn::nouveau(false));
    e.mois = Some(le_mois("2026-12"));
    e.versions = Some(serde_json::from_value(json!([{"salarie": "FULLER", "numero": "FU1.26.01", "version": na.version(), "mois": "2026-11"}])).unwrap());
    let date = envois::journal::Datation::Lue { quand: socle::paris::Moment::a_paris(le_jour("2027-01-05"), const { socle::paris::HeureDuJour::a(10, 0) }).unwrap().into(), origine: "le test".into() };
    envois::journal::noter(&racine, envois::journal::Ligne::Dsn(e), Some(std::path::Path::new("DSN_Decembre2026.dsn")), date).unwrap();
    let a_refaire = na.a_refaire(&envois::journal::lu(&racine).map(|j| j.departs).unwrap());
    assert!(!a_refaire.iter().any(|a| matches!(a, ARefaire::Dsn { .. })), "{:?}", a_refaire);
    let ctx_janvier = ctx(le_jour("2027-01-20"));
    assert!(declarations::produire_regularisations::regularisations_pour(&ctx_janvier, &engagement::variables::variables_de_la_compagnie(&mur::lu(&racine).unwrap()), le_mois("2027-01"), &envois::journal::lu(&racine).map(|j| j.departs).unwrap()).unwrap().portees.is_empty());
}

/// UN ENGAGEMENT AJOUTE A UN MOIS DEJA DECLARE A UN SEUL BULLETIN ET UN SEUL PAIEMENT. Aux Treteaux, apres la veille de
/// l'echeance de novembre (DSN et documents de novembre partis), un second contrat de la comedienne est ajoute au
/// 27/11. Son bulletin est un bulletin ordinaire de novembre, que la case Documents de novembre propose ; la DSN de
/// decembre le declare (cahier technique DSN 2026.1, § 2.1.2.1 : « une correction est un evenement connu apres la date
/// de cloture de la paie. Il donne lieu a la declaration d'une correction dans la DSN suivante »,
/// `atelier/reference/norme-dsn/texte/chapitre-2-principes-de-constitution.txt`) sans fabriquer de bulletin. Son
/// bulletin parti puis l'engagement change : un seul rectificatif, celui des documents de novembre.
#[test]
fn un_engagement_ajoute_a_un_mois_declare_a_un_seul_bulletin() {
    let (_, racine) = outils::rejeu::rejouer("treteaux-du-banc", &outils::dossier_de_test("rejeu", "ajoute"));
    let jour = "2026-12-16";
    let lignes = |q: u32, dates: &[&str]| json!([{"rubrique": "cachet", "quantite": {"cachets": q}, "taux": 150, "lieu": "Salle fictive de Rezé", "dates": dates, "planning": []}]);
    let documents = || -> Vec<String> {
        let r = outils::route(&racine, "etat-du-mois", json!({"mois": "2026-11"}), jour);
        let etapes = outils::reussi(&r)["etapes"].as_array().unwrap().clone();
        let d = etapes.iter().find(|e| e["cle"] == json!("documents")).expect("la ligne Documents").clone();
        d["groupes"].as_array().unwrap().iter().map(|g| g["etat"].as_str().unwrap().to_string()).collect()
    };
    let bulletins_hors_du_mois = || -> Vec<String> {
        let mut out = Vec::new();
        for d in ["sorties/2026-12", "sorties/2026-12/envoi"] {
            for f in std::fs::read_dir(racine.join(d)).into_iter().flatten().flatten() {
                let n = f.file_name().to_string_lossy().into_owned();
                if n.ends_with(".pdf") {
                    out.push(n);
                }
            }
        }
        out
    };
    let paie_du_second = || -> Value { outils::paie_ecrite(&racine, "2026-11", "FULLER", Some("FU1.26.02")) };

    let second = json!({"salarie": "FULLER", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs", "lignes": lignes(1, &["2026-11-27"])});
    outils::reussi(&outils::valider(&racine, "2026-11", None, &second, jour));
    assert_eq!(documents(), ["fait", "a_faire"], "le bulletin du contrat ajoute est a envoyer, celui du premier est parti");
    outils::reussi(&outils::route(&racine, "depot-apercu", json!({"mois": "2026-12"}), jour));
    let dsn = std::fs::read(racine.join("sorties/2026-12/DSN_Decembre2026.dsn")).unwrap().iter().map(|&o| o as char).collect::<String>();
    assert!(dsn.contains("S21.G00.40.009,'FU1.26.02'"), "la DSN de décembre déclare le contrat ajouté");
    assert!(bulletins_hors_du_mois().is_empty(), "la DSN a fabrique un bulletin : {:?}", bulletins_hors_du_mois());
    outils::reussi(&outils::route(&racine, "documents-imprimer", json!({"mois": "2026-11"}), jour));
    assert_eq!(documents(), ["fait"]);
    assert_eq!(paie_du_second()["bulletin"], json!("2/2026"));

    // « Modifier l'engagement » : sans changement, rien ne s'ecrit et rien ne se dit ; son bulletin parti, le changement
    // vient avec l'avertissement et, sans la confirmation, seul son brouillon est ecrit : l'engagement valide et sa paie
    // restent tels qu'ils sont.
    let modifier = |lignes: Value, confirme: bool| {
        let id = socle::ecriture::en_valeur(&outils::adresse(&racine, novembre(), "FULLER", Some("FU1.26.02")));
        outils::modifier(&racine, "2026-11", &id, &json!({"lignes": lignes}), confirme, None, jour)
    };
    let ecrits = || [racine.join("engagements/2026-11.json"), racine.join("paies/2026-11.json")].map(|p| std::fs::read(p).unwrap());
    let avant = ecrits();
    let r = outils::reussi(&modifier(lignes(1, &["2026-11-27"]), false)).clone();
    assert_eq!((&r["change"], r.get("avertissement")), (&json!(false), None), "{}", r);
    assert!(ecrits() == avant, "une modification sans changement a ecrit");
    let r = outils::reussi(&modifier(lignes(2, &["2026-11-27", "2026-11-28"]), false)).clone();
    let consequences: Vec<Value> = r["avertissement"]["encarts"].as_array().into_iter().flatten().map(|e| e["phrase"].clone()).collect();
    assert!(consequences.iter().any(|p| p.as_str().is_some_and(|p| p.contains("bulletin rectificatif"))), "{}", r);
    assert!(ecrits()[1] == avant[1], "une modification non confirmee a ecrit la paie");
    assert_eq!(paie_du_second()["bulletin"], json!("2/2026"), "une modification non confirmee a change l'engagement valide");
    outils::reussi(&modifier(lignes(2, &["2026-11-27", "2026-11-28"]), true));
    assert_eq!(documents(), ["fait", "a_faire"], "le bulletin parti du second est a rectifier");
    std::fs::remove_dir_all(racine.join("sorties/2026-12")).unwrap();
    outils::reussi(&outils::route(&racine, "depot-apercu", json!({"mois": "2026-12"}), jour));
    assert!(bulletins_hors_du_mois().is_empty(), "la DSN a fabrique un bulletin : {:?}", bulletins_hors_du_mois());
    outils::reussi(&outils::route(&racine, "documents-imprimer", json!({"mois": "2026-11"}), jour));
    let p = paie_du_second();
    assert_eq!((&p["bulletin"], &p["rectifie"]), (&json!("3/2026"), &json!("2/2026")), "{}", p);
}

/// CE QUE LES ORGANISMES REPONDENT A LA FICTIVE (`envois::organismes_simules`), sur la DSN de novembre des Treteaux, deposee
/// en reel par l'horloge : la DGFiP communique le taux que le scenario lui a annonce (compte rendu 94, lu par le lecteur des
/// vrais) et la releve l'ecrit dans la fiche du salarie -- un taux se lit, il ne se devine pas (regle 1) ; puis net-entreprises
/// rend un bilan non conforme annonce (rapport BAN, nature 11) : la DSN du mois est refusee, avec l'anomalie dite, et la
/// DGFiP ne repond plus.
#[test]
fn les_organismes_de_la_fictive_rendent_le_taux_du_pas_et_le_refus_annonces() {
    let (r, racine) = outils::rejeu::rejouer("treteaux-du-banc", &outils::dossier_de_test("rejeu", "organismes"));
    let fin = r.fin.unwrap();
    let journal = envois::journal::chemin(&racine);
    let dsn_de_novembre = |d: &Value| -> Value {
        d.as_array().unwrap().iter().find(|l| l["quoi"] == json!("dsn") && l["mode"] == json!("reel") && l["fichier"] == json!("DSN_Novembre2026.dsn")).unwrap().clone()
    };
    // Le depot attend sa reponse : ce qui en est revenu s'efface du journal.
    let en_attente = || {
        let mut siens: Vec<Value> = Vec::new();
        let mut texte = String::new();
        for l in std::fs::read_to_string(&journal).unwrap().lines() {
            let mut e: Value = serde_json::from_str(l).unwrap();
            if e["ligne"]["fichier"] == json!("DSN_Novembre2026.dsn") && e["ligne"]["mode"] == json!("reel") {
                siens.push(e["id"].clone());
                e["ligne"]["retours"] = json!([]);
            } else if siens.contains(&e["a"]) {
                continue;
            }
            texte.push_str(&format!("{}\n", e));
        }
        std::fs::write(&journal, texte).unwrap();
    };
    let annoncer = |a: Value| {
        let a: envois::organismes_simules::Annonce = socle::forme::lire(&a, "l'annonce").unwrap();
        // Annoncee avant le depot : le 1er novembre.
        let le = instant_naif(le_jour("2026-11-01"), "12:00");
        socle::temps::pendant(le, || envois::organismes_simules::annoncer(&racine, compagnie::demo::branchement(&racine).unwrap(), &a)).unwrap();
    };
    let relever = || {
        socle::temps::pendant(fin, || {
            let ctx = mur::contexte(&racine, None).unwrap();
            let (_, dit) = routes::gestes::releve::rattacher_simulation(&ctx).unwrap();
            assert!(dit.incidents.is_empty(), "{:?}", dit.incidents);
        })
    };
    let ctx = mur::contexte(&racine, None).unwrap();
    let (salarie, fiche) = ctx.salaries.iter().next().map(|(c, f)| (c.clone(), f.clone())).unwrap();
    assert!(fiche.nir.is_some(),"la fiche de la comedienne porte son NIR");

    en_attente();
    annoncer(json!({"taux_pas": {"salarie": salarie, "taux": "4.30"}}));
    relever();
    let natures: Vec<Value> = dsn_de_novembre(&outils::journal(&racine))["retours"].as_array().unwrap().iter().map(|x| x["nature"].clone()).collect();
    assert!(natures.contains(&json!("94")) && natures.contains(&json!("11")), "{:?}", natures);
    let fiches = outils::lire(&racine, "config/salaries.json");
    let recu = fiches[salarie.as_str()]["taux_pas"].as_array().and_then(|l| l.last()).map(|e| e["valeur"].clone()).unwrap_or_default();
    assert_eq!(recu["taux"], json!("4.30"), "{}", fiches[salarie.as_str()]);
    assert_eq!(recu["type"], json!("01"), "{}", recu);

    en_attente();
    annoncer(json!({"refus": {"code": "CST-04", "message": "Code URSSAF invalide", "rubrique": "S21.G00.20.001", "mois": "2026-11"}}));
    relever();
    let ligne = dsn_de_novembre(&outils::journal(&racine));
    let bilan = ligne["retours"].as_array().unwrap().iter().find(|x| x["nature"] == json!("11")).cloned().unwrap();
    assert_eq!(bilan["verdict"], json!("KO"), "{}", ligne);
    assert!(bilan["anomalies"].to_string().contains("Code URSSAF invalide"), "{}", bilan);
    assert!(!ligne["retours"].as_array().unwrap().iter().any(|x| x["nature"] == json!("94")), "une DSN refusee n'a pas de taux : {}", ligne);
    let etat = envois::etats::etat_dsn_du_mois(&envois::journal::lu(&racine).unwrap().lignes, novembre(), None, ctx.entreprise.nic_principal()).unwrap();
    assert!(etat.refusee, "{:?}", etat);

    // UN FICHIER REFUSE NE REPART PAS TOUT SEUL : a l'ouverture suivante, l'horloge refait la DSN a son echeance, octet
    // pour octet, et ne la redepose pas ; une fois corrigee (le telephone du declarant, S20.G00.07.002), elle part, et le
    // mois est accepte.
    let de_novembre = || outils::journal(&racine).as_array().unwrap().iter().filter(|l| l["fichier"] == json!("DSN_Novembre2026.dsn")).count();
    let ouvrir = |j: socle::date::Jour| {
        socle::temps::pendant(instant_naif(j, "09:00"), || routes::horloge::rattraper(&racine, Some(j), true)).unwrap()
    };
    let avant = de_novembre();
    ouvrir(le_jour("2026-12-20"));
    assert_eq!(de_novembre(), avant, "le fichier refuse ne repart pas");
    let mut entreprise = outils::lire(&racine, "config/entreprise.json");
    entreprise["declarant_dsn"][0]["valeur"]["tel"] = json!("0100000053");
    std::fs::write(racine.join("config/entreprise.json"), serde_json::to_string_pretty(&entreprise).unwrap()).unwrap();
    ouvrir(le_jour("2026-12-21"));
    assert_eq!(de_novembre(), avant + 2, "le fichier corrige part, en test puis en reel");
    let etat = envois::etats::etat_dsn_du_mois(&envois::journal::lu(&racine).unwrap().lignes, novembre(), None, ctx.entreprise.nic_principal()).unwrap();
    assert!(!etat.refusee, "{:?}", etat);
    ouvrir(le_jour("2026-12-22"));
    assert_eq!(de_novembre(), avant + 2, "une DSN acceptee ne repart pas");
}

/// LA DEMANDE DE TAUX D'UNE EMBAUCHE PART, ET SA REPONSE VAUT POUR LA PAIE VERSEE APRES (le parcours du joueur L8, sa
/// compagnie du Fil de Fer, mars 2026). Deux comediennes des Treteaux, FULLER et une seconde, sans taux, engagees les 20
/// et 21/11 ; leur DPAE est deposee en test le 16/11, leurs engagements valides au taux de la grille (type 13). Le 17/11,
/// un taux arrive pour FULLER : sa paie validee est ecrite, elle ne change pas sans geste. Le 20/11, l'horloge depose la
/// DPAE en reel : la seconde, seule sans taux, voit sa demande partir et sa reponse revenir dans sa fiche ; FULLER, qui a
/// le sien, n'en a pas (une demande, une fois, pour qui en a besoin). Sa reponse rouvre sa paie de novembre, versee apres
/// elle : la retenue se fait « lors du paiement » (CGI, art. 1671, 1), la grille « à défaut de taux transmis » (art. 1671, 2).
/// La DSN de novembre declare les paies telles qu'elles sont ecrites : FULLER a la grille, la seconde a son taux.
#[test]
fn la_demande_de_taux_d_une_embauche_part_et_sa_reponse_vaut_pour_la_paie_versee_apres() {
    let d = outils::dossier_de_test("rejeu", "demande_de_taux");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(outils::rejeu::scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, racine) = outils::rejeu::rejouer_dossier(&sc, &d);

    // La seconde comedienne : la fiche de FULLER, un autre NIR, la meme carte.
    let mut fiches = outils::lire(&racine, "config/salaries.json");
    let mut seconde = fiches["FULLER"].clone();
    let nir = seconde["nir"][0]["valeur"].as_str().unwrap().to_string();
    let nir = format!("{}{}", &nir[..10], if &nir[10..] == "001" { "003" } else { "001" });
    let cle = 97 - nir.parse::<u64>().unwrap() % 97;
    for (k, v) in [("nir", nir.clone()), ("nir_cle", format!("{:02}", cle)), ("nom", "DUNCAN".into()), ("nom_affichage", "Duncan".into()), ("prenom", "ISADORA".into()), ("prenom_affichage", "Isadora".into()), ("code_salarie", "2".into()), ("initiales_contrat", "DU".into()), ("email", "isadora.duncan@exemple.invalid".into())] {
        seconde[k] = json!([{"valeur": v}]);
    }
    fiches["DUNCAN"] = seconde;
    outils::ecrire(&racine, "config/salaries.json", &fiches);
    let vue = socle::ecriture::en_valeur(&outils::stock(&racine).vue_du_mois(novembre()).unwrap().unwrap());
    let mut carte = vue["engagements"][0].clone();
    carte["salarie"] = json!("DUNCAN");
    for k in ["numero", "numero_pour", "valide"] {
        carte.as_object_mut().unwrap().remove(k);
    }
    outils::reussi(&outils::saisir(&racine, "2026-11", None, &carte, "2026-11-16"));
    for s in ["FULLER", "DUNCAN"] {
        outils::reussi(&outils::valider_la_carte(&racine, novembre(), s, "2026-11-16"));
    }
    outils::reussi(&outils::route(&racine, "deposer", json!({"quoi": "dpae", "mois": "2026-11", "mode": "test"}), "2026-11-16"));

    let type_ecrit = |s: &str| -> Value { outils::paie_ecrite(&racine, "2026-11", s, None)["pas"]["type"].clone() };
    assert_eq!(type_ecrit("FULLER"), json!("13"), "sans taux recu, la grille");
    // Le taux de FULLER arrive le 17/11 dans sa fiche ; lire le mois ne refait pas son engagement valide.
    let mut fiches = outils::lire(&racine, "config/salaries.json");
    fiches["FULLER"]["taux_pas"] = json!([{"valeur": null}, {"depuis": "2026-11-17", "valeur": {"taux": "4.30", "type": "01", "identifiant": "190151266", "mis_a_disposition": "20261117100000"}}]);
    outils::ecrire(&racine, "config/salaries.json", &fiches);
    outils::reussi(&outils::route(&racine, "apercu", json!({"mois": "2026-11"}), "2026-11-17"));
    assert_eq!(type_ecrit("FULLER"), json!("13"), "la paie validee ne change pas sans geste");

    for j in [le_jour("2026-11-20"), le_jour("2026-12-16")] {
        socle::temps::pendant(instant_naif(j, "09:00"), || routes::horloge::rattraper(&racine, Some(j), true)).unwrap();
    }
    let depots = outils::journal(&racine);
    let demandes = |s: &str| {
        depots.as_array().unwrap().iter().filter(|l| l["mode"] == json!("reel") && l["accepte"] == json!(true) && l["fichier"].as_str().is_some_and(|f| f.starts_with(&format!("Amorcage01_{}_", s)))).count()
    };
    assert_eq!((demandes("FULLER"), demandes("DUNCAN")), (0, 1), "une demande, une fois, pour qui n'a pas de taux");
    let fiches = outils::lire(&racine, "config/salaries.json");
    assert!(fiches["DUNCAN"]["taux_pas"].as_array().is_some_and(|l| l.iter().any(|e| e["valeur"]["type"] == json!("01"))), "la reponse est dans sa fiche : {}", fiches["DUNCAN"]);
    let dsn = String::from_utf8_lossy(&std::fs::read(racine.join("sorties/2026-11/DSN_Novembre2026.dsn")).unwrap()).into_owned();
    let types: Vec<&str> = dsn.lines().filter_map(|l| l.strip_prefix("S21.G00.50.007,")).collect();
    assert_eq!(types, ["'13'", "'01'"], "la DSN de novembre declare les paies telles qu'elles sont ecrites");
}

/// LE COMPTE RENDU D'UNE DSN NE REFAIT PAS LA PAIE QU'ELLE DECLARE (le parcours du joueur L9, sa compagnie du Fil de Fer,
/// decembre 2026 : la DSN deposee le 21/12 pour un versement du 31/12, son compte rendu du 21/12 refaisait la paie et la
/// DSN redevenait « à refaire »). Les Treteaux, FULLER payee le 20/12 pour novembre (CCH-13 : au plus tard le dernier jour
/// du mois suivant), au taux arrive le 17/11. La DSN de novembre est deposee le 14/12, avant le versement, ses documents
/// envoyes ensuite ; son compte rendu, en retour de la DSN de novembre, vaut pour les mois qui suivent (BOI-IR-PAS-30-10-20,
/// § 70, exemple 1 ; `droit::pas::en_vigueur`) : la paie de novembre garde son taux, et sa DSN reste faite.
#[test]
fn le_compte_rendu_d_une_dsn_ne_refait_pas_la_paie_qu_elle_declare() {
    let d = outils::dossier_de_test("rejeu", "compte_rendu_de_sa_dsn");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(outils::rejeu::scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, racine) = outils::rejeu::rejouer_dossier(&sc, &d);

    let mut fiches = outils::lire(&racine, "config/salaries.json");
    fiches["FULLER"]["taux_pas"] = json!([{"valeur": null}, {"depuis": "2026-11-17", "valeur": {"taux": "4.30", "type": "01", "identifiant": "190151266", "mis_a_disposition": "20261117100000"}}]);
    outils::ecrire(&racine, "config/salaries.json", &fiches);
    let vue = socle::ecriture::en_valeur(&outils::stock(&racine).vue_du_mois(novembre()).unwrap().unwrap());
    let mut carte = vue["engagements"][0].clone();
    carte["date_paiement"] = json!("2026-12-20");
    for k in ["numero_pour", "valide"] {
        carte.as_object_mut().unwrap().remove(k);
    }
    outils::reussi(&outils::saisir(&racine, "2026-11", None, &carte, "2026-11-16"));
    outils::reussi(&outils::valider_la_carte(&racine, novembre(), "FULLER", "2026-11-16"));
    for j in [le_jour("2026-11-20"), le_jour("2026-12-01")] {
        socle::temps::pendant(instant_naif(j, "09:00"), || routes::horloge::rattraper(&racine, Some(j), true)).unwrap();
    }
    for mode in ["test", "reel"] {
        outils::reussi(&outils::route(&racine, "deposer", json!({"quoi": "dsn", "mois": "2026-11", "mode": mode}), "2026-12-14"));
    }
    outils::reussi(&outils::route(&racine, "envoyer-documents", json!({"mois": "2026-11"}), "2026-12-14"));
    let etat = outils::reussi(&outils::route(&racine, "etat-du-mois", json!({"mois": "2026-11"}), "2026-12-14")).to_string();
    assert!(!etat.contains("à refaire"), "la DSN de novembre reste faite : {}", etat);
    let fiches = outils::lire(&racine, "config/salaries.json");
    let en_retour = fiches["FULLER"]["taux_pas"].as_array().unwrap().iter().find(|e| e["valeur"]["en_retour_de"] == json!("2026-11")).cloned();
    assert!(en_retour.is_some(), "le compte rendu de la DSN de novembre est dans sa fiche : {}", fiches["FULLER"]);
    assert_eq!(outils::paie_ecrite(&racine, "2026-11", "FULLER", None)["pas"]["identifiant"], json!("190151266"), "la paie de novembre garde son taux");
}

/// UNE FICTIVE DE REFERENCE (`atelier/fictives/<nom>/`), PREUVE COMMUNE EN LIGNE DE COMMANDE : une compagnie venue d'un
/// logiciel precedent, qui importe ses papiers de 2025, remplit « Pour démarrer », puis vit 2026 par les routes seulement :
/// chaque engagement valide avant son premier jour, sa DPAE (test puis reel), ses contrats a la signature, la DSN de chaque
/// mois apres son versement (test puis reel), les documents. LIVREE le 02/11/2026 comme « Publier » la livre
/// (`scenario::livrer`) : l'horloge n'y trouve rien a faire ce jour-la, les cartes de decembre sont ecrites et non
/// validees (`decembre` : combien) ; puis le temps passe au 31/01/2027, et l'horloge seule valide, declare, envoie et clot
/// 2026. Chaque mois de 2026 a toutes ses etapes faites et sa DSN partie en reel, chaque mois de `dpae` sa DPAE ; le
/// releve (paies, DSN, depots) se compare a l'oracle `fictives/<nom>.json`. Rend la racine et le jour de la fin.
fn la_fictive_tient_son_annee_et_se_livre(nom: &str, decembre: usize, dpae: &[&str]) -> (std::path::PathBuf, &'static str) {
    let d = outils::dossier_de_test("rejeu", nom);
    let racine = outils::rejeu::livrer(&outils::rejeu::reference(nom), &d, le_jour("2026-11-02"));
    assert!(compagnie::installation::est_fictive_livree(&racine).unwrap(), "la fictive posee n'est pas une fictive livree");
    assert!(!racine.join("journal/incidents.json").exists(), "les incidents du rejeu ne se livrent pas");
    let horloge = |jour: &str| outils::reussi(&outils::route(&racine, "horloge-rattraper", json!({}), jour))["phrases"].clone();
    assert_eq!(horloge("2026-11-02"), json!([]), "l'horloge a trouve a faire derriere l'administratrice");
    let cartes = outils::lire(&racine, "engagements/2026-12.json");
    let cartes = cartes["engagements"].as_array().unwrap();
    assert!(cartes.len() == decembre && cartes.iter().all(|e| e["valide"].is_null()), "les cartes de decembre, ecrites et non validees : {:?}", cartes);
    let jour = "2027-01-31";
    let jouees = horloge(jour);
    assert!(jouees.to_string().contains("exercice 2026 clos"), "{}", jouees);

    // Chaque mois de 2026 a toutes ses etapes faites ; un mois sans engagement n'a que sa DSN, sans individu.
    for m in 1..=12 {
        let mois = format!("2026-{:02}", m);
        let e = outils::reussi(&outils::route(&racine, "etat-du-mois", json!({"mois": mois}), jour)).clone();
        let etats: Vec<&str> = e["etapes"].as_array().unwrap().iter().flat_map(|x| x["groupes"].as_array().unwrap().iter().filter_map(|g| g["etat"].as_str())).collect();
        assert!(etats.contains(&"fait") && etats.iter().all(|x| *x == "fait" || *x == "rien"), "{} : {}", mois, e["etapes"]);
    }
    let exercices = outils::lire(&racine, "config/exercices.json");
    assert_eq!(exercices["clos"]["2026"]["sans_dsn"], json!([]), "2026 se clot avec ses douze DSN : {}", exercices);

    // ON NE CHARGE QUE CE QU'ON OUVRE (AGENTS), sur une annee entiere : l'ouverture, chaque mois de 2026, et l'exemple de
    // chaque lecture que la page fait en chemin (ni une lecture avancee, qui rend le catalogue entier a la ligne de
    // commande, ni `liste`, qui rend les choix de la liste qu'on ouvre) tiennent leur poids et leurs listes.
    let mut trop_lourdes = outils::trop_lourde("demarrage", &outils::route(&racine, "demarrage", json!({}), jour));
    for m in 1..=12 {
        let mois = format!("2026-{:02}", m);
        trop_lourdes.extend(outils::trop_lourde(&format!("mois {}", mois), &outils::route(&racine, "mois", json!({"mois": mois}), jour)));
    }
    for f in routes::catalogue::catalogue().iter().filter(|f| f.acte == routes::catalogue::Acte::Lit && f.ecran != routes::catalogue::Ecran::LectureAvancee && f.route != routes::catalogue::Route::Liste) {
        trop_lourdes.extend(outils::trop_lourde(f.nom(), &outils::route(&racine, f.nom(), serde_json::from_str(f.exemple).unwrap(), jour)));
    }
    assert!(trop_lourdes.is_empty(), "{} : des réponses que la page lit en chemin passent {} caractères, ou une liste {} choix :\n{}", nom, outils::POIDS_D_UNE_REPONSE, outils::CHOIX_D_UNE_LISTE, trop_lourdes.join("\n"));

    // LES PAIES IMPORTEES DE 2025 SONT CELLES QUE CE MOTEUR CALCULE : la compagnie complete, chacune se compare (le
    // chemin de l'import et de l'ouverture, `engagement::ecarts::comparer`, comme si aucune ne l'etait encore), et aucune
    // ne s'ecarte de ce qu'il calcule de sa saisie. Leurs bulletins disent ce que le moteur calcule
    // (`moteur-atelier remplir-bulletins`) : un ecart ici est une regression du calcul. Le taux AT/MP de 2025 est celui
    // que la DSN de decembre reprise declare (S21.G00.40.043), pose au 1er janvier par l'import : l'AT/MP se compare aussi.
    let lu = mur::lu(&racine).unwrap();
    let importes = engagement::importe::tous(&lu).unwrap();
    let paies_importees: usize = importes.iter().map(|i| i.paies().len()).sum();
    let compagnie = engagement::variables::variables_de_la_compagnie(&lu);
    let lue = mur::contexte(&racine, None).unwrap();
    assert!(lue.a_redire().is_empty(), "{} : une valeur attend d'etre saisie de nouveau", nom);
    let comparaisons: Vec<engagement::ecarts::Comparaison> = importes.iter().flat_map(|i| engagement::ecarts::comparer(&lue.lu, lue.aujourdhui, &compagnie, i, &|_| false)).collect();
    assert!(paies_importees > 0 && comparaisons.len() == paies_importees, "{} paie(s) importee(s), {} comparee(s)", paies_importees, comparaisons.len());
    let de_la_compagnie = Some(engagement::ecarts::OrigineDuTauxAtmp::Compagnie);
    let ecartees: Vec<String> = comparaisons
        .iter()
        .filter(|c| !c.ecarts.is_empty() || c.pas_refaite.is_some() || !c.non_rattachees.is_empty() || c.taux_atmp != de_la_compagnie)
        .map(|c| match &c.pas_refaite {
            None => format!("{} : {:?} ; non rattachees : {:?} ; taux AT/MP : {:?}", c.mois, c.ecarts, c.non_rattachees, c.taux_atmp),
            Some(m) => format!("{} : non comparee ({}) : {}", c.mois, m.sorte, m.raison.phrase),
        })
        .collect();
    assert!(ecartees.is_empty(), "{} paie(s) importee(s) s'ecartent du calcul :\n{}", ecartees.len(), ecartees.join("\n"));

    // LE RELEVE, compare a l'oracle : chaque paie (brut, net, cout, et son PAS : taux, type, prelevement), chaque DSN
    // (chaque individu : contrat, taux et type de PAS, montant preleve ; chaque versement), chaque depot.
    let mut paies = serde_json::Map::new();
    // Les paies ecrites, mois par mois (`paies/AAAA-MM.json`), rangees sous l'engagement qui les porte.
    let mut ecrites: Vec<(String, Value)> = Vec::new();
    let mut fichiers: Vec<String> = std::fs::read_dir(racine.join("paies")).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    fichiers.sort();
    for f in fichiers {
        let m = outils::lire(&racine, &format!("paies/{}", f));
        ecrites.extend(m["paies"].as_array().unwrap().iter().map(|p| (m["mois"].as_str().unwrap().to_string(), p.clone())));
    }
    // Un mois que traverse un CDI sans carte neuve (aout) n'a pas de fichier : ses paies sont sous le mois du CDI.
    for mois in outils::stock(&racine).mois_saisis(socle::mois::Mois::du_jour(&droit::contexte::aujourdhui().unwrap())).unwrap().into_iter().filter(|m| racine.join(format!("engagements/{}.json", m)).exists()) {
        let m = outils::lire(&racine, &format!("engagements/{}.json", mois));
        let v: Vec<Value> = m["engagements"].as_array().unwrap().iter().flat_map(|e| {
            ecrites.iter().filter(move |(_, p)| p["salarie"] == e["saisie"]["carte"]["salarie"] && p["numero"] == e["saisie"]["carte"]["numero"] && !e["valide"].is_null()).map(move |(pm, p)| {
                let q = &p["presente"]["paie"];
                // L'identifiant du compte rendu qui porte le taux ne dit rien de la paie.
                let mut pas = p["presente"]["pas"].clone();
                if let Some(o) = pas.as_object_mut() {
                    o.remove("identifiant");
                }
                json!({"salarie": e["saisie"]["carte"]["salarie"], "numero": e["saisie"]["carte"]["numero"], "mois": pm, "brut": q["brut"], "net_a_payer": q["net_a_payer"],
                       "net_imposable": q["net_imposable"], "cout_employeur": q["cout_employeur"], "pas": pas})
            })
        }).collect();
        paies.insert(mois.to_string(), json!(v));
    }
    let mut dsn = serde_json::Map::new();
    for mois in le_mois("2026-01").annee().les_mois() {
        // 2026 est close : sa DSN se lit dans l'archive de son exercice, par les sorties du mois.
        let f = socle::fichiers::NomDeFichier::lire(&format!("DSN_{}.dsn", mois.etiquette())).unwrap();
        let octets = documents::sorties_du_mois::SortiesDuMois::du_mois(&racine, mois).unwrap().octets(documents::DossierDuMois::Sorties, &f).unwrap();
        let texte: String = octets.unwrap_or_else(|| panic!("{} : {} manque", mois, f)).iter().map(|&o| o as char).collect();
        let (mut individus, mut versements, mut types) = (Vec::new(), Vec::new(), Vec::new());
        let mut courant: Option<serde_json::Map<String, Value>> = None;
        for (k, v) in outils::paires(&texte) {
            let cle = match k.as_str() {
                "S21.G00.30.002" => {
                    individus.extend(courant.take().map(Value::Object));
                    courant = Some(serde_json::Map::new());
                    "nom"
                }
                "S21.G00.40.009" => "contrat",
                "S21.G00.50.006" => "taux_pas",
                "S21.G00.50.007" => {
                    types.push(v.clone());
                    "type_pas"
                }
                "S21.G00.50.009" => "pas",
                "S21.G00.20.001" => {
                    versements.push(json!([v]));
                    continue;
                }
                "S21.G00.20.005" => {
                    if let Some(Value::Array(a)) = versements.last_mut() {
                        a.push(json!(v));
                    }
                    continue;
                }
                _ => continue,
            };
            if let Some(c) = courant.as_mut() {
                match c.get_mut(cle) {
                    Some(Value::Array(a)) => a.push(json!(v)),
                    _ => {
                        c.insert(cle.to_string(), json!([v]));
                    }
                }
            }
        }
        individus.extend(courant.take().map(Value::Object));
        // Chaque salarie declare l'est au taux que la DGFiP a transmis (type 01) : un taux se lit, il ne se devine pas.
        assert!(types.iter().all(|t| t == "01"), "{} : types de PAS {:?}", mois, types);
        dsn.insert(mois.to_string(), json!({"individus": individus, "versements": versements}));
    }
    let depots: Vec<Value> = outils::journal(&racine).as_array().unwrap().iter()
        .map(|l| json!([l["quoi"], l["mois"], l["fichier"], l["mode"], l["accepte"]])).collect();
    let reel = |quoi: &str, mois: &str| depots.iter().any(|l| l[0] == json!(quoi) && l[1] == json!(mois) && l[3] == json!("reel") && l[4] == json!(true));
    for m in 1..=12 {
        assert!(reel("dsn", &format!("2026-{:02}", m)), "la DSN de 2026-{:02} n'est pas partie en reel", m);
    }
    for m in dpae {
        assert!(reel("dpae", &format!("2026-{}", m)), "la DPAE de 2026-{} n'est pas partie en reel", m);
    }
    outils::oracle(&format!("fictives/{}.json", nom), "", &json!({"paies": paies, "dsn": dsn, "depots": depots}));
    (racine, jour)
}

/// AUCUNE CASE D'UNE PIECE QU'AUCUN ENGAGEMENT N'OUVRE NE SE MONTRE (la forme, `droit::fiche::Piece` : « c'est
/// l'engagement qui decide tout ») : au jour `jour`, une case de la piece d'un permanent ne se montre sur la fiche d'un
/// salarie (route `fiche`, ses cases) que si un de ses engagements actifs est paye au mois (sa carte, ou un avenant, le
/// dit), et sur celle de l'entreprise que si elle dit employer des permanents ou qu'un engagement est paye au mois ; une
/// case d'une compagnie qui emploie des permanents, que si sa case est cochee. Les engagements se lisent dans leurs
/// fichiers, leur nature dans `contrats-base.json`, la piece de chaque case dans sa forme (`droit::fiche::Piece`). Rend si l'entreprise
/// dit employer des permanents, les cases montrees de chaque salarie, et les salaries au mois.
fn aucune_piece_fermee_ne_se_montre(racine: &std::path::Path, jour: &str) -> (bool, std::collections::BTreeMap<String, Vec<String>>, std::collections::BTreeSet<String>) {
    use droit::fiche::NomDeFiche;
    let pieces = |nom: NomDeFiche| -> std::collections::BTreeMap<String, String> {
        droit::cases_des_fiches::fiche(nom)
            .unwrap()
            .into_iter()
            .filter_map(|c| Some((json!(c.cle).as_str()?.to_string(), json!(c.piece?).as_str()?.to_string())))
            .collect()
    };
    let cases = |charge: Value| -> Vec<(String, Value)> {
        let r = outils::reussi(&outils::route(racine, "fiche", charge, jour)).clone();
        r["cases"].as_array().unwrap().iter().map(|c| (c["cle"].as_str().unwrap().to_string(), c["valeur"].clone())).collect()
    };
    let mut au_mois = std::collections::BTreeSet::new();
    // Les fichiers d'un mois ; le compteur des numeros d'engagement, a cote d'eux, n'en est pas un.
    for f in std::fs::read_dir(racine.join("engagements")).unwrap().flatten().filter(|f| f.file_name() != "numeros-d-engagement.json") {
        let m = outils::lire(racine, &format!("engagements/{}", f.file_name().to_string_lossy()));
        for e in m["engagements"].as_array().unwrap().iter().filter(|e| e["non_actif"].is_null()) {
            let s = &e["saisie"];
            let natures = std::iter::once(&s["carte"]["nature"]).chain(s["avenants"].as_array().into_iter().flatten().map(|a| &a["termes"]["nature"]));
            if natures.filter(|n| !n.is_null()).any(|n| serde_json::from_value::<droit::natures::NatureDeContrat>(n.clone()).unwrap().proprietes().unwrap().mensuelle()) {
                au_mois.insert(s["carte"]["salarie"].as_str().unwrap().to_string());
            }
        }
    }
    let (de_l_entreprise, du_salarie) = (pieces(NomDeFiche::Entreprise), pieces(NomDeFiche::Salarie));
    assert!(du_salarie.values().any(|p| p == "permanent"), "aucune case d'un salarie n'est de la piece d'un permanent : {:?}", du_salarie);
    assert!(
        de_l_entreprise.values().any(|p| p == "permanent") && de_l_entreprise.values().any(|p| p == "emploie_des_permanents"),
        "l'entreprise n'a pas de case des pieces d'un permanent : {:?}",
        de_l_entreprise
    );
    let entreprise = cases(json!({"nom": "entreprise"}));
    let emploie = entreprise.iter().any(|(k, v)| k == "emploie_des_permanents" && v == &json!(true));
    for (case, _) in &entreprise {
        match de_l_entreprise.get(case).map(String::as_str) {
            Some("permanent") => assert!(emploie || !au_mois.is_empty(), "l'entreprise montre {} sans permanent", case),
            Some("emploie_des_permanents") => assert!(emploie, "l'entreprise montre {} sans employer de permanents", case),
            _ => {}
        }
    }
    // Chaque salarie, tel que sa liste l'ouvre.
    let liste = outils::reussi(&outils::route(racine, "liste-salaries", json!({"archives": true}), jour)).clone();
    let mut montrees = std::collections::BTreeMap::new();
    for rang in liste["rangs"].as_array().unwrap().iter().chain(liste["archives"]["rangs"].as_array().into_iter().flatten()).filter(|r| !r["ouvre"].is_null()) {
        let cle = rang["ouvre"]["fiche"]["charge"]["cle"].as_str().unwrap().to_string();
        let siennes: Vec<String> = cases(rang["ouvre"]["fiche"]["charge"].clone()).into_iter().map(|(k, _)| k).collect();
        for case in &siennes {
            assert!(du_salarie.get(case).map(String::as_str) != Some("permanent") || au_mois.contains(&cle), "{} voit {} sans engagement payé au mois", cle, case);
        }
        montrees.insert(cle, siennes);
    }
    assert!(!montrees.is_empty(), "aucun salarie dans la liste : {}", liste);
    (emploie, montrees, au_mois)
}

/// LE FIL DE FER (`atelier/fictives/fictive-fil-de-fer/`) : une compagnie de marionnettes (convention 3090), ses repas et
/// nuitees, le FCAP-SVP paye et coche.
#[test]
fn la_fictive_du_fil_de_fer_tient_son_annee_et_se_livre() {
    let (racine, jour) = la_fictive_tient_son_annee_et_se_livre("fictive-fil-de-fer", 2, &["01", "02", "03", "04", "05", "06", "09", "12"]);
    // LES MOIS IMPORTES SE LISENT (le bug du joueur L9 : le FCAP-SVP de 2025 refusait « aucune paie validée ») : la
    // tranche A de 2025 est celle des paies importees de septembre a decembre, et l'annee se dit partielle.
    let fcap = outils::reussi(&outils::route(&racine, "exporter", json!({"etat": "fcap-svp", "periode": "2025", "format": "csv"}), jour)).clone();
    let ligne = &outils::lignes_de_l_etat(&fcap).0[0];
    assert_eq!(ligne["Mois lus"], json!("4"), "{}", fcap);
    assert!(ligne["Règle"].as_str().is_some_and(|r| r.contains("partielle")), "{}", fcap);
    // LA DSN D'UN MOIS IMPORTE NE SE FABRIQUE PAS ICI (le bug : septembre 2025, sans trace de sa DSN, s'ecrivait « 0
    // salarié ») : sa DSN importee (decembre) ou non (septembre), le refus dit quoi faire et n'ecrit rien.
    for (mois, dit) in [("2025-09", "« Importer »"), ("2025-12", "Elle ne se refait pas ici.")] {
        let r = outils::route(&racine, "depot-apercu", json!({"mois": mois}), jour);
        assert!(r["refus"]["classe"] == json!("DsnDeLAncienLogiciel") && r["refus"]["phrase"].as_str().is_some_and(|e| e.contains(dit)), "{} : {}", mois, r);
        assert!(!racine.join("sorties").join(mois).exists(), "{} : la DSN refusee s'est ecrite", mois);
    }
    // UNE COMPAGNIE SANS PERMANENT NE VOIT RIEN D'UN PERMANENT : aucun engagement paye au mois, la case des permanents
    // decochee ; aucune fiche ne montre une case de leurs pieces.
    let (emploie, _, au_mois) = aucune_piece_fermee_ne_se_montre(&racine, jour);
    assert!(au_mois.is_empty() && !emploie, "le Fil de fer emploie un permanent : {:?}", au_mois);
    ce_qui_est_abime_se_refait(&racine, jour);
}

/// CE QUI EST ABIME SE REFAIT (Leandre, 22/12/2026 : « on peut toujours la refaire »), sur la compagnie du Fil de fer : un
/// taux de la carte validee de Ferrand de juin, et deux totaux de sa paie d'avril, ne se lisent plus. La compagnie
/// s'ouvre et sa paie d'avril revient telle quelle ; juin attend sa carte, et elle seule ; la ligne ressaisie et
/// confirmee, sa version et sa paie sont celles d'avant.
fn ce_qui_est_abime_se_refait(racine: &std::path::Path, jour: &str) {
    let de = |v: &Value, liste: &str| {
        let l = v[liste].as_array().unwrap();
        l.iter().position(|e| e["salarie"] == "FERRAND" || e["saisie"]["carte"]["salarie"] == "FERRAND").expect("Ferrand")
    };
    let (carte, juin, avril) = ("engagements/2026-06.json", "paies/2026-06.json", "paies/2026-04.json");
    let adresse = outils::adresse(racine, outils::le_mois("2026-06"), "FERRAND", None);
    let (cartes, paies_de_juin, paies_d_avril) = (outils::lire(racine, carte), outils::lire(racine, juin), outils::lire(racine, avril));
    let (k, a) = (de(&cartes, "engagements"), de(&paies_d_avril, "paies"));
    let mut abimees = cartes.clone();
    for ou in ["/saisie", "/valide/saisie"] {
        *abimees["engagements"][k].pointer_mut(&format!("{}/carte/lignes/0/taux", ou)).unwrap() = json!("vingt");
    }
    outils::ecrire(racine, carte, &abimees);
    let mut abimees = paies_d_avril.clone();
    let paie = &mut abimees["paies"][a]["presente"]["paie"];
    paie["assiette_chomage"] = json!("abc");
    paie["net_a_payer"] = json!({"a": 1});
    outils::ecrire(racine, avril, &abimees);

    let o = outils::reussi(&outils::route(racine, "ouverture", json!({}), jour)).clone();
    assert!(o["incidents"].to_string().contains("la ligne 1 ne se lit plus"), "{}", o["incidents"]);
    assert_eq!(outils::lire(racine, avril)["paies"][a], paies_d_avril["paies"][a], "la paie d'avril");
    outils::reussi(&outils::route(racine, "saisie", json!({"mois": "2026-06"}), jour));
    let r = outils::route(racine, "depot-apercu", json!({"mois": "2026-06"}), jour);
    assert!(outils::refus(&r).1.contains("la ligne 1 ne se lit plus"), "{}", r);

    // L'annee est close a la fin du rejeu : elle se rouvre, comme la personne le fait.
    outils::reussi(&outils::route(racine, "cloture", json!({"annee": 2026, "rouvrir": true}), jour));
    let cases = json!({"lignes": cartes["engagements"][k]["saisie"]["carte"]["lignes"]});
    let r = outils::modifier(racine, "2026-06", &json!(adresse), &cases, false, None, jour);
    assert!(outils::reussi(&r)["phrases"].to_string().contains("la ligne 1"), "{}", r);
    outils::reussi(&outils::modifier(racine, "2026-06", &json!(adresse), &cases, true, None, jour));
    let refaite = &outils::lire(racine, carte)["engagements"][k];
    assert_eq!(refaite["saisie"], cartes["engagements"][k]["saisie"]);
    assert_eq!(refaite["valide"]["version"], cartes["engagements"][k]["valide"]["version"]);
    assert_eq!(outils::lire(racine, juin), paies_de_juin, "les paies de juin");
}

/// PLUSIEURS CARTES, PLUSIEURS MOIS, UNE PAIE CONTREDITE, a l'Hotel de Bourgogne au 15 septembre 2026 : deux contrats de
/// Moliere de janvier se completent l'un apres l'autre, le contrat de Vilar mois par mois, et leurs paies ne se touchent
/// pas ; une paie de Champmesle dont ce qui se lit contredit le calcul reste telle quelle, jusqu'a « Modifier
/// l'engagement », qui la refait.
fn ce_qui_est_abime_se_refait_carte_par_carte() {
    let racine = outils::rejeu::livrer(&outils::rejeu::reference("fictive-hotel-de-bourgogne"), &outils::dossier_de_test("rejeu", "hotel-de-bourgogne-abime"), le_jour("2026-09-15"));
    let (racine, jour) = (racine.as_path(), "2026-09-15");
    let numero = |e: &Value| e["saisie"]["carte"]["numero"].as_str().unwrap_or_default().to_string();
    let rang = |fichier: &str, n: &str| outils::lire(racine, fichier)["engagements"].as_array().unwrap().iter().position(|e| numero(e) == n).unwrap_or_else(|| panic!("{}", n));
    let paies = |mois: &str| outils::lire(racine, &format!("paies/{}.json", mois));
    let (janvier, juin) = ("engagements/2026-01.json", "engagements/2026-06.json");
    let (premier, second, vilar) = (rang(janvier, "MO4.26.01"), rang(janvier, "MO4.26.02"), rang(juin, "VI10.26.01"));
    let mois_payes = ["2026-01", "2026-02", "2026-06", "2026-07", "2026-08"];
    let (cartes_de_janvier, cartes_de_juin) = (outils::lire(racine, janvier), outils::lire(racine, juin));
    let paies_d_avant: Vec<Value> = mois_payes.iter().map(|m| paies(m)).collect();
    let adresses = [("2026-01", "2026-01-12", "MOLIERE"), ("2026-01", "2026-01-23", "MOLIERE"), ("2026-06", "2026-06-01", "VILAR"), ("2026-06", "2022-03-01", "CHAMPMESLE")]
        .map(|(m, debut, s)| json!(outils::adresse_du(racine, le_mois(m), s, Some(debut))));

    let mut abimees = cartes_de_janvier.clone();
    for (k, ou) in [(premier, "/saisie"), (premier, "/valide/saisie"), (second, "/saisie"), (second, "/valide/saisie")] {
        *abimees["engagements"][k].pointer_mut(&format!("{}/carte/lignes/0/taux", ou)).unwrap() = json!("vingt");
    }
    outils::ecrire(racine, janvier, &abimees);
    let mut abimees = cartes_de_juin.clone();
    for ou in ["/saisie", "/valide/saisie"] {
        *abimees["engagements"][vilar].pointer_mut(&format!("{}/carte/salaire_mensuel", ou)).unwrap() = json!("beaucoup");
        *abimees["engagements"][vilar].pointer_mut(&format!("{}/faits/2026-07/heures_complementaires", ou)).unwrap() = json!("six");
    }
    outils::ecrire(racine, juin, &abimees);
    let mut abimees = paies("2026-06");
    let champmesle = abimees["paies"].as_array().unwrap().iter().position(|p| p["salarie"] == "CHAMPMESLE").unwrap();
    abimees["paies"][champmesle]["presente"]["paie"]["net_a_payer"] = json!("abc");
    abimees["paies"][champmesle]["presente"]["paie"]["assiette_chomage"] = json!("3900");
    let page_contredite = abimees["paies"][champmesle].clone();
    outils::ecrire(racine, "paies/2026-06.json", &abimees);

    outils::reussi(&outils::route(racine, "ouverture", json!({}), jour));
    for m in mois_payes {
        outils::reussi(&outils::route(racine, "etat-du-mois", json!({"mois": m}), jour));
        outils::reussi(&outils::route(racine, "saisie", json!({"mois": m}), jour));
    }
    // La carte de Vilar et la paie de Champmesle attendent, et juin se montre : l'apercu des autres se calcule.
    let apercu = outils::reussi(&outils::route(racine, "apercu", json!({"mois": "2026-06"}), jour)).clone();
    let attendent = apercu["paies"].as_array().unwrap().iter().filter(|p| !p["a_completer"].is_null()).count();
    assert_eq!(attendent, 2, "Vilar et Champmesle attendent, elles seules : {}", apercu["phrase_du_mois"]);
    assert_eq!(paies("2026-06")["paies"][champmesle]["presente"]["refus"]["page"], page_contredite["presente"], "la paie contredite ne se refait pas seule, et se garde entière");
    let modifier = |mois: &str, adresse: &Value, cases: Value| outils::reussi(&outils::modifier(racine, mois, adresse, &cases, true, None, jour)).clone();

    // Deux contrats de Moliere : le second d'abord ; janvier attend encore le premier.
    let lignes = |k: usize| {
        let mut l = cartes_de_janvier["engagements"][k]["saisie"]["carte"]["lignes"].clone();
        l.as_array_mut().unwrap().iter_mut().for_each(|l| l["heures"] = l["heures"].clone());
        json!({"lignes": l})
    };
    // Rien de ressaisi : la carte n'est pas complete, et le dit.
    let r = outils::modifier(racine, "2026-01", &adresses[1], &json!({}), true, None, jour);
    assert!(outils::refus(&r).1.contains("MOLIÈRE"), "{}", r);
    modifier("2026-01", &adresses[1], lignes(second));
    let r = outils::route(racine, "depot-apercu", json!({"mois": "2026-01"}), jour);
    assert!(outils::refus(&r).1.contains("la ligne 1 ne se lit plus"), "{}", r);
    modifier("2026-01", &adresses[0], lignes(premier));
    // Le contrat de Vilar : son salaire dans juin, ses heures dans juillet.
    modifier("2026-06", &adresses[2], json!({"salaire_mensuel": 6500}));
    let de_juillet = json!(outils::adresse_du(racine, le_mois("2026-07"), "VILAR", Some("2026-06-01")));
    modifier("2026-07", &de_juillet, json!({"heures_complementaires": 6}));
    for (fichier, k, avant) in [(janvier, premier, &cartes_de_janvier), (janvier, second, &cartes_de_janvier), (juin, vilar, &cartes_de_juin)] {
        let refaite = &outils::lire(racine, fichier)["engagements"][k];
        assert_eq!(refaite["saisie"], avant["engagements"][k]["saisie"]);
        // Vilar : octobre se relit sur ce qui s'est saisi depuis, sa version monte ; ses bulletins partis, plus bas, restent.
        if k != vilar || fichier != juin {
            assert_eq!(refaite["valide"]["version"], avant["engagements"][k]["valide"]["version"]);
        }
        assert!(refaite["a_refaire"].is_null(), "{}", refaite["a_refaire"]);
    }
    // La paie contredite : « Modifier l'engagement », sans rien ressaisir, la recalcule.
    modifier("2026-06", &adresses[3], json!({}));
    let refaite = &paies("2026-06")["paies"][champmesle]["presente"]["paie"];
    // La paie que la DSN de juin a declaree reste illisible : la DSN de septembre part sans cette correction, et le dit.
    let r = outils::route(racine, "depot-apercu", json!({"mois": "2026-09"}), jour);
    assert!(outils::reussi(&r).to_string().contains("ne porte pas sa correction de juin 2026"), "{}", r);
    outils::reussi(&outils::route(racine, "regularisations", json!({}), jour));
    // Celle du dernier mois declare, ou se lisent son identite et son contrat, n'arrete pas davantage la DSN.
    let aout = paies("2026-08");
    let mut abimees = aout.clone();
    let k = abimees["paies"].as_array().unwrap().iter().position(|p| p["numero"] == "CH1.22.01").unwrap();
    let mut partie = abimees["paies"][k]["presente"].clone();
    partie["paie"]["net_a_payer"] = json!("abc");
    let declaree = outils::lire(racine, janvier)["engagements"][rang(janvier, "CH1.22.01")]["versions"].as_array().unwrap().last().unwrap()["version"].to_string();
    abimees["paies"][k]["versions"][declaree] = partie;
    outils::ecrire(racine, "paies/2026-08.json", &abimees);
    let r = outils::route(racine, "depot-apercu", json!({"mois": "2026-09"}), jour);
    assert!(outils::reussi(&r).to_string().contains("ne porte pas sa correction d'août 2026"), "{}", r);
    outils::ecrire(racine, "paies/2026-08.json", &aout);
    let d_avant = &paies_d_avant[2]["paies"][champmesle]["presente"]["paie"];
    assert_eq!((&refaite["net_a_payer"], &refaite["assiette_chomage"]), (&d_avant["net_a_payer"], &d_avant["assiette_chomage"]));
    let version_de_vilar = cartes_de_juin["engagements"][vilar]["valide"]["version"].to_string();
    for (m, avant) in mois_payes.iter().zip(&paies_d_avant) {
        let (mut avant, mut apres) = (avant.clone(), paies(m));
        if *m == "2026-06" {
            avant["paies"].as_array_mut().unwrap().remove(champmesle);
            apres["paies"].as_array_mut().unwrap().remove(champmesle);
        }
        // Le numero du taux transmis se relit au jour du calcul, et la page d'avant se garde sous sa version.
        for p in [&mut avant, &mut apres].into_iter().flat_map(|x| x["paies"].as_array_mut().unwrap()).filter(|p| p["numero"] == "VI10.26.01") {
            p["presente"]["pas"]["identifiant"] = Value::Null;
            p["versions"].as_object_mut().unwrap().remove(&version_de_vilar);
        }
        assert_eq!(apres, avant, "les paies de {}", m);
    }
}

/// L'HOTEL DE BOURGOGNE (`atelier/fictives/fictive-hotel-de-bourgogne/`) : une compagnie de theatre (convention 1285),
/// trois permanents en CDI et six intermittents, dont un metteur en scene cadre paye tres au-dessus du plafond (la tranche 2
/// journaliere, l'Apec et la CET d'un cadre intermittent) ; une directrice de production cadre en CDD a temps partiel, tres
/// au-dessus du plafond (tranche 2 et CET mensuelles), ses heures complementaires, son mois coupe par un avenant du 16 et
/// son indemnite de fin de contrat ; l'arret de Marivaux et son maintien subroge, ses heures
/// supplementaires, la demission de Clairon, les conges d'ete, l'augmentation de Champmesle et son avenant, une date
/// ajoutee a des contrats partis et leurs avenants, aout sans intermittent, la tournee de mai et ses frais.
#[test]
fn la_fictive_de_l_hotel_de_bourgogne_tient_son_annee_et_se_livre() {
    let (racine, jour) = la_fictive_tient_son_annee_et_se_livre("fictive-hotel-de-bourgogne", 8, &["01", "02", "03", "04", "05", "06", "07", "09", "10", "11", "12"]);
    // LES MOIS IMPORTES NE DEMANDENT PAS L'EFFECTIF D'AVANT EUX (le bug : l'export comptable de toutes les annees
    // refusait « effectif de la compagnie non connu », des 2025) : 2025, paye par l'ancien logiciel, lit ses taux sur ses pieces,
    // et le FNAS de la CCNEAC n'a pas a dire l'effectif de 2024 (`bareme::EntrepriseLue::taux_lus`).
    let balance = outils::route(&racine, "exporter-apercu", json!({"etat": "balance-paie", "periode": "2025", "format": "csv"}), jour);
    assert_eq!(balance["ok"], json!(true), "{}", balance);
    // LES MEMES PIECES REIMPORTEES N'ANNONCENT RIEN (le bug : chaque reimport annoncait 24 contrats, les mois des deux CDI
    // sans terme, et 3 paies de decembre « completees ») : le contrat d'un permanent s'atteste mois par mois, et la paie
    // du mois porte ce que son bulletin compte.
    let apercu = outils::reussi(&outils::route(&racine, "importation-apercu", json!({}), jour)).clone();
    assert_eq!(apercu["titre"], json!("Rien de neuf à importer"), "{}", apercu);
    // UN INTERMITTENT D'UNE COMPAGNIE QUI EMPLOIE DES PERMANENTS NE VOIT RIEN D'UN PERMANENT (le bug : Molière et Talma, en
    // CDDU, voyaient les cases d'un salarie au mois) ; une permanente voit ce que la grille de son metier lit (le bug :
    // Champmesle, CDI, ADM020, groupe 4 de la CCNEAC, ne voyait pas son echelon, que son minimum exige : art. X.4.1).
    let (_, montrees, au_mois) = aucune_piece_fermee_ne_se_montre(&racine, jour);
    assert!(!au_mois.contains("MOLIERE") && !au_mois.contains("TALMA") && au_mois.contains("CHAMPMESLE"), "{:?}", au_mois);
    assert!(montrees["CHAMPMESLE"].iter().any(|c| c == "echelon_ccneac"), "Champmeslé ne voit pas son échelon : {:?}", montrees["CHAMPMESLE"]);
    // LA TAXE SUR LES SALAIRES CHAQUE MOIS (norme 2026.1, chapitre 2, l. 2048-2049 : « Les bases imposables au taux normal
    // sont déclarées mensuellement au niveau de chaque salarié ») : la fiche dit 72 % des recettes soumises a la TVA, la
    // part taxee est donc 28 % (CGI art. 231, 1) d'une assiette qui est celle de la CSG sans son abattement (231, 1) : la
    // base 04, plus ce que l'abattement a retire du brut (une permanente sous la limite : toute sa base 03).
    use socle::grandeurs::{lu::en_texte, Coefficient, Montant, Taux};
    let bloc = outils::rejeu::Soir { jour: jour.to_string(), racine: &racine }.bloc_dsn(le_mois("2026-02"), "CHAMPMESLE");
    // Le premier montant `rubrique` (78.004, 79.004) qui suit le code `code` de sa rubrique de type (78.001, 79.001).
    let apres = |type_: &str, code: &str, rubrique: &str| -> Montant {
        let i = bloc.iter().position(|(k, v)| k == type_ && v == code).unwrap_or_else(|| panic!("aucun {} {} dans {:?}", type_, code, bloc));
        en_texte(&bloc[i..].iter().find(|(k, _)| k == rubrique).unwrap().1).unwrap()
    };
    let abattement: Coefficient = droit::contexte::socle_livre_au(&le_mois("2026-02").premier_jour()).unwrap().unwrap().abattement_csg;
    let base_78 = |code: &str| apres("S21.G00.78.001", code, "S21.G00.78.004");
    let assiette = (base_78("04") + base_78("03") * (Coefficient::UN - abattement)).au_centime();
    let base_91 = bloc.iter().skip_while(|(k, v)| !(k == "S21.G00.78.001" && v == "03")).skip(1).take_while(|(k, _)| k != "S21.G00.78.001").any(|(k, v)| k == "S21.G00.79.001" && v == "91");
    assert!(base_91, "la base 03 de Champmeslé ne porte pas de 79 de type 91 : {:?}", bloc);
    assert_eq!(apres("S21.G00.79.001", "91", "S21.G00.79.004"), assiette.fois_taux(Taux::points(28)).au_centime(), "{:?}", bloc);
    ce_qui_est_abime_se_refait_carte_par_carte();
    // UNE PAIE DE DECEMBRE SE CORRIGE EN JANVIER (#250 ; charte des editeurs DSN, art. 3 : « des regularisations sur
    // exercices anterieurs »), l'exercice clos : le mois porte le geste qui le rouvre, et la DSN de janvier la correction.
    // La CET patronale, declaree sous 146 en 2026, s'annule sous le code que la norme 2027 lui donne, le 146 y
    // etant « hors CET » (fiche net-entreprises 2556 ; inference dite a `dsn::cet_declaree_en_146`).
    let en_janvier = "2027-02-02";
    let decembre = || outils::reussi(&outils::route(&racine, "saisie", json!({"mois": "2026-12"}), en_janvier)).clone();
    let moliere = json!(outils::adresse_du(&racine, le_mois("2026-12"), "MOLIERE", Some("2026-12-04")));
    let cachets = json!([{"rubrique": "cachet", "quantite": {"cachets": 3}, "taux": 180, "lieu": "Théâtre des Deux-Rives, 76000 Rouen", "dates": ["2026-12-04", "2026-12-05", "2026-12-06"], "planning": []}]);
    let corriger = || outils::route(&racine, "enregistrer-saisie", json!({"mois": "2026-12", "carte": {"ecrite": moliere}, "changements": [{"case": "lignes", "valeur": cachets}]}), en_janvier);
    assert_eq!(corriger()["ok"], json!(false), "un exercice clos ne se corrige pas");
    let rouvrir = decembre()["gestes"][0].clone();
    outils::reussi(&outils::route(&racine, rouvrir["route"].as_str().unwrap(), rouvrir["charge"].clone(), en_janvier));
    assert!(decembre()["gestes"].is_null());
    outils::reussi(&corriger());
    outils::reussi(&outils::route(&racine, "modifier-engagement", json!({"mois": "2026-12", "engagement": moliere, "confirme": true, "jour": null}), en_janvier));
    outils::reussi(&outils::route(&racine, "depot-apercu", json!({"mois": "2027-01"}), en_janvier));
    let bloc = outils::rejeu::Soir { jour: en_janvier.to_string(), racine: &racine }.bloc_dsn(le_mois("2027-01"), "MOLIERE");
    let cotisations: Vec<(&str, &str)> = bloc.windows(4).filter(|w| w[0].0 == "S21.G00.81.001" && ["146", "148"].contains(&w[0].1.as_str())).map(|w| (w[0].1.as_str(), w[3].1.as_str())).collect();
    assert_eq!(cotisations, [("146", "-65.21"), ("148", "-1.10"), ("146", "67.07"), ("148", "1.13")], "{:?}", bloc);
    // LA BOITE « MODIFIER L'ENGAGEMENT » N'ANNONCE QUE CE QUI CHANGE (le bug : deux heures supplementaires de plus en mai
    // annoncaient aussi juin et juillet, dont seule la remuneration de reference des conges change, que ni le bulletin ni la
    // DSN ne disent) : mai, ses heures, et aout, l'indemnite de ses conges au dixieme (L. 3141-24).
    let racine = outils::rejeu::livrer(&outils::rejeu::reference("fictive-hotel-de-bourgogne"), &outils::dossier_de_test("rejeu", "hotel-de-bourgogne-septembre"), le_jour("2026-09-15"));
    // CE QUE NOTRE BULLETIN IMPRIME, NOTRE LECTEUR LE RELIT (le bug, #1113 : « Heures supplémentaires (8 h, majorées de
    // 25 %) » et un mois coupe etaient des lignes inconnues) : chaque ligne d'un bulletin est une ligne de sa paie, sa
    // rubrique, sa quantite au centieme et son montant ; et un salaire au mois dit de quoi se comparer au minimum (#1112).
    let paies: Vec<Value> = std::fs::read_dir(racine.join("paies")).unwrap().flatten().flat_map(|f| outils::lire(&racine, &format!("paies/{}", f.file_name().to_string_lossy()))["paies"].as_array().unwrap().clone()).collect();
    let nombre = |v: &Value| v.as_str().unwrap_or_else(|| panic!("{}", v)).parse::<f64>().unwrap().abs();
    let (mut mois_coupes, mut heures_en_plus) = (0, 0);
    for f in std::fs::read_dir(racine.join("sorties")).unwrap().flatten().flat_map(|m| std::fs::read_dir(m.path().join("envoi")).into_iter().flatten().flatten()) {
        let nom = f.file_name().to_string_lossy().into_owned();
        if !nom.starts_with("Bulletin_") {
            continue;
        }
        let mut lus = 0;
        for page in import::bulletin_lu::lire(&f.path()).unwrap() {
            // La derniere ligne d'un bulletin long passe seule a la page suivante.
            if matches!(page.resultat, Err(import::bulletin_lu::Refus::SansEntetes(_))) {
                continue;
            }
            let b = page.resultat.unwrap_or_else(|r| panic!("{} : {}", nom, r.message()));
            lus += 1;
            assert_eq!(socle::ecriture::en_valeur(&b)["logiciel"], json!("puppetpaie"), "{}", nom);
            let paie = paies.iter().find(|p| p["presente"]["bulletin"] == json!(b.numero)).unwrap_or_else(|| panic!("{} : aucune paie n° {:?}", nom, b.numero));
            for l in &b.lignes {
                let lue = socle::ecriture::en_valeur(l);
                let quantite = if lue["quantite"].is_null() { &lue["heures_imprimees"] } else { &lue["quantite"] };
                let sienne = paie["presente"]["paie"]["remuneration"].as_array().unwrap().iter().any(|r| {
                    let ecrite = &r["paiement"].as_object().unwrap().values().next().unwrap()[0];
                    r["code"] == lue["rubrique"] && nombre(&r["montant"]) == nombre(&lue["montant"]) && (quantite.is_null() || (nombre(ecrite) - nombre(quantite)).abs() < 0.006)
                });
                assert!(sienne, "{} : {} n'est pas une ligne de {}", nom, lue, paie["presente"]["paie"]["remuneration"]);
                heures_en_plus += usize::from(l.libelle.starts_with("Heures ") && l.heures_imprimees.is_some());
                if l.rubrique.as_ref() == Some(engagement::conges::MOIS_PAYE.code()) {
                    assert!(l.quantite.is_some() && l.taux.is_some() && b.duree_du_travail.is_some(), "{} : {}", nom, lue);
                    mois_coupes += usize::from(nombre(quantite) < 1.0);
                }
            }
        }
        assert!(lus > 0, "{} : aucun bulletin lu", nom);
    }
    assert!(mois_coupes > 0 && heures_en_plus > 0, "{} mois coupe(s), {} ligne(s) d'heures en plus", mois_coupes, heures_en_plus);
    let jour = "2026-09-15";
    let marivaux = json!(outils::adresse_du(&racine, le_mois("2026-05"), "MARIVAUX", Some("2022-09-05")));
    outils::reussi(&outils::route(&racine, "enregistrer-saisie", json!({"mois": "2026-05", "carte": {"ecrite": marivaux}, "changements": [{"case": "heures_supplementaires", "valeur": 10}]}), jour));
    let avis = outils::reussi(&outils::route(&racine, "modifier-engagement", json!({"mois": "2026-05", "engagement": marivaux, "confirme": false, "jour": null}), jour))["avertissement"]["encarts"][0]["phrase"].to_string();
    assert!(avis.contains("bulletin rectificatif de mai 2026") && avis.contains("bulletin rectificatif d'août 2026") && avis.contains("La DSN de mai 2026 ne se remplace plus"), "{}", avis);
    assert!(!avis.contains("juin") && !avis.contains("juillet"), "{}", avis);
    // Et confirmee, elle ne refait pas juin : ses bulletins gardent leurs numeros, aucun n'est rectificatif.
    let juin = |racine: &std::path::Path| -> Vec<(serde_json::Value, serde_json::Value)> {
        outils::lire(racine, "paies/2026-06.json")["paies"].as_array().unwrap().iter().map(|p| (p["presente"]["bulletin"].clone(), p["presente"]["rectifie"].clone())).collect()
    };
    let avant = juin(&racine);
    outils::reussi(&outils::route(&racine, "modifier-engagement", json!({"mois": "2026-05", "engagement": marivaux, "confirme": true, "jour": null}), jour));
    assert_eq!(juin(&racine), avant);
    assert!(avant.iter().all(|(numero, rectifie)| numero.is_string() && rectifie.is_null()), "{:?}", avant);
    // UNE FACTURE AJOUTEE A UNE PAIE DEJA DECLAREE NE REDEMANDE RIEN (le bug : la boite redemandait la DSN) : ni la DSN ni le
    // bulletin ne l'ecrivent, et sous la limite de l'arrete elle ne change aucun montant.
    let lekain = json!(outils::adresse_du(&racine, le_mois("2026-05"), "LEKAIN", Some("2026-05-13")));
    let ecrits = outils::lire(&racine, "engagements/2026-05.json");
    let carte = ecrits["engagements"].as_array().unwrap().iter().map(|e| &e["saisie"]["carte"]).find(|c| c["salarie"] == "LEKAIN").expect("la carte de Lekain");
    let mut lignes = carte["lignes"].clone();
    let repas = lignes.as_array_mut().unwrap().iter_mut().find(|l| l["rubrique"] == "repas").expect("son repas du 13 mai");
    repas["dates"] = json!([{"jour": "2026-05-13", "facture": "17.85"}]);
    outils::reussi(&outils::route(&racine, "enregistrer-saisie", json!({"mois": "2026-05", "carte": {"ecrite": lekain}, "changements": [{"case": "lignes", "valeur": lignes}]}), jour));
    let dit = outils::reussi(&outils::route(&racine, "modifier-engagement", json!({"mois": "2026-05", "engagement": lekain, "confirme": false, "jour": null}), jour))["avertissement"].to_string();
    assert!(!dit.contains("DSN") && !dit.contains("rectificatif") && !dit.contains("avenant"), "{}", dit);
    // UN METIER DECLARE A TORT SE CORRIGE SANS QU'UN MONTANT CHANGE (le bug, #1062 : la boite annoncait la correction, que la
    // DSN ne portait pas) : le bloc Changements Contrat redit la valeur juste, datee du premier jour declare a tort, et sa
    // profondeur de recalcul (cahier technique DSN 2026.1, § 2.1.2.5.2, p. 25).
    let moliere = json!(outils::adresse_du(&racine, le_mois("2026-05"), "MOLIERE", Some("2026-05-13")));
    outils::reussi(&outils::route(&racine, "enregistrer-saisie", json!({"mois": "2026-05", "carte": {"ecrite": moliere}, "changements": [{"case": "metier", "valeur": "MUS010"}]}), jour));
    let avis = outils::reussi(&outils::route(&racine, "modifier-engagement", json!({"mois": "2026-05", "engagement": moliere, "confirme": false, "jour": null}), jour))["avertissement"]["encarts"][0]["phrase"].to_string();
    assert!(avis.contains("celle de septembre 2026 portera la correction"), "{}", avis);
    outils::reussi(&outils::route(&racine, "modifier-engagement", json!({"mois": "2026-05", "engagement": moliere, "confirme": true, "jour": null}), jour));
    outils::reussi(&outils::route(&racine, "depot-apercu", json!({"mois": "2026-09"}), jour));
    let bloc = outils::rejeu::Soir { jour: jour.to_string(), racine: &racine }.bloc_dsn(le_mois("2026-09"), "MOLIERE");
    let changements: Vec<(&str, &str)> = bloc.iter().skip_while(|(k, v)| !(k == "S21.G00.40.009" && v == "MO4.26.10")).skip_while(|(k, _)| !k.starts_with("S21.G00.41.")).take_while(|(k, _)| k.starts_with("S21.G00.41.")).map(|(k, v)| (k.as_str(), v.as_str())).collect();
    // Les heures supplementaires de Marivaux, declarees en mai, s'annulent et se redeclarent (le bug : leur nombre, S21.G00.51.012,
    // ne savait pas s'annuler, et la DSN de toute la compagnie ne se produisait plus).
    let de_marivaux = outils::rejeu::Soir { jour: jour.to_string(), racine: &racine }.bloc_dsn(le_mois("2026-09"), "MARIVAUX");
    let heures: Vec<String> = de_marivaux.iter().filter(|(k, _)| k == "S21.G00.51.012").map(|(_, v)| v.clone()).collect();
    assert_eq!(heures.iter().filter(|h| h.starts_with('-')).count(), 1, "{:?}", heures);
    assert!(heures.contains(&"10.00".to_string()), "{:?}", heures);
    // Leur net exonere d'impot (S21.G00.58 de type 01) : la difference seule, au mois du versement (fiche 2066, exemple 1b).
    let exonere: Vec<&str> = de_marivaux.windows(2).filter(|w| w[0].0 == "S21.G00.58.003" && w[0].1 == "01").map(|w| w[1].1.as_str()).collect();
    assert!(exonere.len() == 1 && !exonere[0].starts_with('-'), "{:?}", de_marivaux);
    let au_debut = "13052026";
    assert_eq!(changements, [
        ("S21.G00.41.001", au_debut), ("S21.G00.41.019", "354b"), ("S21.G00.41.028", au_debut),
        ("S21.G00.41.001", au_debut), ("S21.G00.41.020", "MUS010"), ("S21.G00.41.028", au_debut),
    ], "{:?}", bloc);
    // UNE CONVENTION VIDEE NE FERME QUE LES CARTES QUI EN ONT BESOIN (le bug : le mois, l'echeancier, les rappels, les DPAE et
    // les contrats passes refusaient tous en bloc).
    outils::reussi(&outils::route(&racine, "enregistrer-fiche", json!({"nom": "entreprise", "changements": [{"case": "idcc", "valeur": null}], "depuis": "2026-01-02", "confirme": true}), jour));
    for (nom, charge) in [
        ("etat-du-mois", json!({"mois": "2026-05"})), ("etat-du-mois", json!({"mois": "2026-09"})), ("rappels", json!({})),
        ("mois-a-ouvrir", json!({})), ("embauches-du-mois", json!({"mois": "2026-09"})), ("contrats-passes", json!({"mois": "2026-05"})),
    ] {
        outils::reussi(&outils::route(&racine, nom, charge, jour));
    }
}

/// UN MOIS DECLARE SE MONTRE TEL QU'IL A ETE DECLARE ET PAYE ; SA CORRECTION SE COMPTE DANS LE MOIS DE LA DSN QUI LA
/// PORTE (BOI-IR-PAS-30-10-50, § 1 : un rappel est « porte dans la declaration souscrite au titre du mois au cours duquel
/// est intervenu le versement », `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-50-extrait-regularisation.md`). Au
/// Fil de Fer, septembre declare, le cachet de Solene Marchetot du 18/09 passe de 140 a 150 € et l'engagement de Basile
/// Ferrand du 18/09 est retire. Septembre reste ce qui est parti : 474,81 € vires a Solene Marchetot, au 421000, et
/// 83,62 € de prelevement au 442100.
/// Novembre porte l'ecart : 20,66 € a verser (son prelevement, 2,58 €), et les 450,69 € que Basile Ferrand a recus de
/// trop, a recuperer sur lui, hors du total des virements ; son journal s'equilibre. Les memes, la DSN de novembre partie.
#[test]
fn un_mois_declare_se_montre_tel_qu_il_est_parti_et_sa_correction_dans_le_mois_qui_la_porte() {
    let d = outils::dossier_de_test("rejeu", "declare-tel-que-paye");
    let racine = outils::rejeu::livrer(&outils::rejeu::reference("fictive-fil-de-fer"), &d, le_jour("2026-11-10"));
    let jour = "2026-11-10";
    let lieu = "Maison de la culture, 58000 Nevers";
    let dates = json!(["2026-09-18", "2026-09-19", "2026-09-20"]);
    let lignes = json!([
        {"rubrique": "cachet", "quantite": {"cachets": 3}, "taux": 150, "lieu": lieu, "dates": dates, "planning": []},
        {"rubrique": "repas", "taux": null, "territoire": null, "cases": [], "quantite": {"unites": 3}, "lieu": lieu, "dates": dates, "planning": []},
        {"rubrique": "nuitee", "taux": null, "territoire": null, "cases": [], "quantite": {"unites": 2}, "lieu": lieu, "dates": ["2026-09-18", "2026-09-19"], "planning": []}
    ]);
    let marchetot = json!(outils::adresse_du(&racine, outils::le_mois("2026-09"), "MARCHETOT", Some("2026-09-18")));
    outils::reussi(&outils::route(&racine, "enregistrer-saisie", json!({"mois": "2026-09", "carte": {"ecrite": marchetot}, "changements": [{"case": "lignes", "valeur": lignes}]}), jour));
    outils::reussi(&outils::route(&racine, "modifier-engagement", json!({"mois": "2026-09", "engagement": marchetot, "confirme": true, "jour": null}), jour));
    let ferrand = json!(outils::adresse_du(&racine, outils::le_mois("2026-09"), "FERRAND", Some("2026-09-18")));
    outils::reussi(&outils::route(&racine, "retirer-engagement", json!({"mois": "2026-09", "engagement": ferrand, "confirme": true}), jour));

    // Les lignes d'un etat de la periode `periode`, a plat, et celles d'un salarie.
    let lignes_de = |etat: &str, periode: &str, jour: &str| -> Vec<Value> {
        let r = outils::route(&racine, "exporter-apercu", json!({"etat": etat, "periode": periode, "format": "csv"}), jour);
        outils::lignes_de_l_etat(outils::reussi(&r)).0
    };
    let de = |lignes: &[Value], cle: &str, qui: &str| -> Vec<Value> { lignes.iter().filter(|l| l[cle].as_str().is_some_and(|x| x.to_lowercase().contains(qui))).cloned().collect() };
    let montant = |v: &Value| -> socle::grandeurs::Montant { socle::grandeurs::lu::en_texte(v.as_str().unwrap_or_else(|| panic!("pas un montant : {}", v))).unwrap() };
    let somme = |lignes: &[Value], cle: &str| -> socle::grandeurs::Montant { lignes.iter().filter(|l| !l[cle].is_null()).map(|l| montant(&l[cle])).sum() };

    let verifier = |jour: &str| {
        // SEPTEMBRE, tel qu'il est parti.
        let virements = lignes_de("etat-des-virements", "2026-09", jour);
        let siens = de(&virements, "Salarié", "marchetot");
        assert_eq!(siens.len(), 1, "{} : septembre, un virement a Solene Marchetot : {:?}", jour, siens);
        assert_eq!((&siens[0]["Net à payer"], &siens[0]["Versé le"]), (&json!("474.81"), &json!("30/09/2026")), "{} : {:?}", jour, siens);
        let journal = lignes_de("ecritures-comptables", "2026-09", jour);
        let net = de(&journal, "Analytique", "marchetot").into_iter().filter(|l| l["N° compte"] == json!("421000")).collect::<Vec<_>>();
        assert_eq!(somme(&net, "Crédit"), montant(&json!("474.81")), "{} : 421000 de septembre : {:?}", jour, net);
        let pas = journal.iter().filter(|l| l["N° compte"] == json!("442100")).cloned().collect::<Vec<_>>();
        assert_eq!(somme(&pas, "Crédit"), montant(&json!("83.62")), "{} : 442100 de septembre : {:?}", jour, pas);

        // NOVEMBRE porte l'ecart de Solene Marchetot et l'indu de Basile Ferrand.
        let virements = lignes_de("etat-des-virements", "2026-11", jour);
        // L'ecart se verse avec la paie de novembre du meme jour, s'il y en a une : il est alors une ligne de son detail.
        let ecart = de(&virements, "Salarié", "marchetot").into_iter().flat_map(|l| std::iter::once(l.clone()).chain(l["detail"].as_array().cloned().unwrap_or_default())).find(|l| l["Spectacle"].as_str().is_some_and(|s| s.contains("septembre"))).unwrap_or_else(|| panic!("{} : l'ecart de septembre en novembre : {:?}", jour, virements));
        assert_eq!(ecart["Net à payer"], json!("20.66"), "{} : {}", jour, ecart);
        let indu = de(&virements, "Salarié", "ferrand").into_iter().find(|l| !l["À récupérer sur le salarié"].is_null()).unwrap_or_else(|| panic!("{} : l'indu de Basile Ferrand : {:?}", jour, virements));
        assert_eq!(indu["À récupérer sur le salarié"], json!("450.69"), "{} : {}", jour, indu);
        assert!(indu["Net à payer"].is_null() && indu["Versé le"].is_null() && indu["Motif du virement"].is_null(), "{} : un indu n'est pas un virement : {}", jour, indu);
        let rendu = outils::route(&racine, "exporter-apercu", json!({"etat": "etat-des-virements", "periode": "2026-11", "format": "csv"}), jour);
        let total = outils::lignes_de_l_etat(outils::reussi(&rendu)).1["Net à payer"].clone();
        assert_eq!(montant(&total), somme(&virements, "Net à payer"), "{} : le total des virements de novembre ne compte que les virements", jour);
        let pas = lignes_de("prelevement-a-la-source", "2026-11", jour);
        assert!(de(&pas, "Salarié", "marchetot").iter().any(|l| l.as_object().unwrap().values().any(|v| v == &json!("2.58"))), "{} : le prelevement de l'ecart en novembre : {:?}", jour, pas);
        let journal = lignes_de("ecritures-comptables", "2026-11", jour);
        assert_eq!(somme(&journal, "Débit"), somme(&journal, "Crédit"), "{} : le journal de novembre s'equilibre : {:?}", jour, journal);
        let recuperer = de(&journal, "Analytique", "ferrand").into_iter().filter(|l| l["N° compte"] == json!("425000")).collect::<Vec<_>>();
        assert_eq!(somme(&recuperer, "Débit"), montant(&json!("450.69")), "{} : l'indu au debit du 425000 : {:?}", jour, recuperer);
    };
    verifier(jour);
    // La DSN de novembre partie (deposee comme le scenario de la fictive la depose, le 1er decembre), rien ne change.
    for mode in ["test", "reel"] {
        outils::reussi(&outils::route(&racine, "deposer", json!({"quoi": "dsn", "mois": "2026-11", "mode": mode}), "2026-12-01"));
    }
    let depots: Vec<Value> = std::fs::read_to_string(racine.join("journal/depots.jsonl")).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(
        depots.iter().map(|l| &l["ligne"]).any(|l| l["quoi"] == json!("dsn") && l["mode"] == json!("reel") && l["accepte"] == json!(true) && l["fichier"] == json!("DSN_Novembre2026.dsn")),
        "la DSN de novembre est partie : {:?}",
        depots
    );
    verifier("2026-12-02");
}
