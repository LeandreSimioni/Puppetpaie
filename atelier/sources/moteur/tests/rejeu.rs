//! CE QUI EST PARTI, CE QUI EST ABIME, sur une compagnie fictive jouee jusqu'a un soir (`outils::rejeu::livrer`) ou un
//! scenario du banc d'essai (`routes/src/scenario.rs`).
//!
//! SEUL DANS `tests/` : le rejeu simule le temps du moteur, qui est celui du processus (`socle/src/temps.rs`), comme un
//! fichier qui pose une variable d'environnement.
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

/// CE QUI EST ABIME SE REFAIT (Leandre, 22/12/2026 : « on peut toujours la refaire »), sur la compagnie du Fil de fer : un
/// taux de la carte validee de Ferrand de juin, et deux totaux de sa paie d'avril, ne se lisent plus. La compagnie
/// s'ouvre et sa paie d'avril revient telle quelle ; juin attend sa carte, et elle seule ; la ligne ressaisie et
/// confirmee, sa version et sa paie sont celles d'avant.
#[test]
fn ce_qui_est_abime_se_refait() {
    let racine = outils::rejeu::livrer(&outils::rejeu::reference("fictive-fil-de-fer"), &outils::dossier_de_test("rejeu", "fil-de-fer-abime"), le_jour("2026-09-15"));
    let (racine, jour) = (racine.as_path(), "2026-09-15");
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
#[test]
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
