//! UN CONTRAT D'USAGE A CHEVAL SUR DEUX MOIS EST UNE SEULE EMBAUCHE : sa DPAE et son contrat se font a son premier jour
//! (code du travail, L. 1221-10 et R. 1221-1, 3°, `atelier/reference/sources/code-du-travail/xml/`), et la DSN de son
//! second mois le declare depuis ce jour-la (S21.G00.40.001, `norme-dsn/texte/bloc-S21.G00.40.txt`). Le banc, FULLER
//! engagee les 20 et 21/11 avec deux jours planifies les 02 et 03/12, vit jusqu'au 16/12 : decembre ne refait ni DPAE ni
//! contrat, et sa DSN dit le contrat du 20/11.
//!
//! L'AVENANT, LUI, SE VOIT A CHAQUE MOIS DU CONTRAT (un bug qui a echappe : le carre « Contrat » d'un mois qui n'est pas
//! celui de l'embauche restait vert, « Contrat signe », alors que l'avertissement de « Modifier l'engagement » venait de
//! dire qu'un avenant est a faire signer).

use std::path::PathBuf;

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, noms, refus, reussi, route, saisie};

/// Le banc rejoue jusqu'au 16/12, FULLER engagee les 20 et 21/11 et planifiee les 02 et 03/12.
fn fuller_a_cheval(cas: &str) -> PathBuf {
    let d = dossier_de_test("contrat_a_cheval", cas);
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let novembre = r#""dates":["2026-11-20","2026-11-21"],"planning":[]}"#;
    assert!(gestes.contains(novembre));
    let gestes = gestes.replace(novembre, r#""dates":["2026-11-20","2026-11-21"],"planning":["2026-12-02","2026-12-03"]}"#);
    std::fs::write(sc.join("gestes.jsonl"), gestes).unwrap();
    rejouer_dossier(&sc, &d).1
}

#[test]
fn le_second_mois_d_un_contrat_d_usage_n_est_pas_une_embauche() {
    let c = fuller_a_cheval("second_mois");
    let dpae: Vec<String> = noms(&c.join("retours/depots")).into_iter().filter(|n| n.contains("depot-dpae")).collect();
    assert!(dpae.iter().all(|n| n.contains("_202611")), "une DPAE est repartie en decembre : {:?}", dpae);
    assert!(!c.join("sorties/2026-12/envoi").exists(), "un contrat est refait en decembre : {:?}", noms(&c.join("sorties/2026-12/envoi")));
    let jour = "2026-12-20";
    let ctx = mur::contexte(&c, Some(crate::outils::le_jour(jour))).unwrap();
    assert!(routes::etapes::Moteur::nouveau(&ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu)).embauches_a_declarer(None).unwrap().dues.is_empty());
    // LA BOITE DES DPAE DU SECOND MOIS DIT SON EMBAUCHE ET SON CONTRAT (un bug qui a echappe : la route ne rendait plus ces
    // phrases, la boite ecrivait « FULLER — »).
    let boite = reussi(&route(&c, "embauches-du-mois", json!({"mois": "2026-12"}), jour))["rangs"].clone();
    let l = boite.as_array().unwrap().iter().find(|l| l["aide"].as_str().unwrap().contains("contrat n° FU1.26.01")).unwrap_or_else(|| panic!("{}", boite));
    assert!(l["titre"].as_str().unwrap().ends_with("embauche le 20/11/2026"), "{}", l);

    let ecrite = reussi(&route(&c, "depot-apercu", json!({"mois": "2026-12"}), jour)).clone();
    let decembre = String::from_utf8_lossy(&std::fs::read(ecrite["fichier"].as_str().unwrap()).unwrap()).to_string();
    for attendu in ["S21.G00.40.001,'20112026'", "S21.G00.40.009,'FU1.26.01'", "S21.G00.40.010,'03122026'", "S21.G00.40.013,'4.00'"] {
        assert!(decembre.contains(attendu), "{} manque :\n{}", attendu, decembre);
    }
}

/// LA CARTE DU SECOND MOIS RENVOYEE TELLE QUE LE MOTEUR LA REND NE CHANGE RIEN (un bug qui a echappe : le debut qu'un
/// contrat d'usage deduit de son premier jour, rendu au second mois, revenait comme une saisie et faisait « un avenant à
/// faire signer » sans que rien n'ait change).
#[test]
fn la_carte_du_second_mois_renvoyee_telle_quelle_ne_change_rien() {
    let c = fuller_a_cheval("aller_retour");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let r = crate::outils::modifier(&c, "2026-12", &id, &fuller, false, None, jour);
    assert_eq!(reussi(&r)["change"], json!(false), "{}", r);
}

/// LA DATE DE DEBUT D'UN CONTRAT DEJA DECLARE, CHANGEE AU SECOND MOIS : la DSN de decembre declare la nouvelle et, dans
/// un bloc Changements contrat, l'ancienne (41.021, § 2.1.2.3.2 de `norme-dsn/texte/chapitre-2-principes-de-
/// constitution.txt`, p. 21). Ce bloc se date de tout jour pour un identifiant (meme paragraphe), au plus tard le dernier
/// du mois declare (CCH-15 de 41.001, `bloc-S21.G00.41.txt`, p. 217) : sans avenant date, ce dernier jour.
#[test]
fn la_date_de_debut_changee_se_declare_avec_l_ancienne() {
    let c = fuller_a_cheval("date_de_debut");
    let jour = "2026-12-16";
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({"debut": "2026-11-19"}), true, None, jour);
    assert_eq!(reussi(&r)["change"], json!(true), "{}", r);

    let ecrite = reussi(&route(&c, "depot-apercu", json!({"mois": "2026-12"}), "2026-12-20")).clone();
    let decembre = String::from_utf8_lossy(&std::fs::read(ecrite["fichier"].as_str().unwrap()).unwrap()).to_string();
    let bloc = "S21.G00.41.001,'31122026'\r\nS21.G00.41.021,'20112026'";
    assert!(decembre.contains("S21.G00.40.001,'19112026'") && decembre.contains(bloc), "{}", decembre);
}

/// UNE DATE DE DEBUT CHANGEE APRES LE DEPART DU CONTRAT SE FAIT SIGNER EN AVENANT de ce contrat, pas en contrat neuf (un
/// bug qui a echappe : le contrat se lisait au journal sous sa date de debut ; changee, il passait pour jamais parti,
/// « Contrat à envoyer », et l'horloge en faisait partir un neuf, alors que l'avertissement annoncait un avenant). Le
/// numero ne change plus des qu'un envoi l'a porte (`engagement::numeros`) : c'est lui qui retrouve le contrat parti, et
/// l'avenant comme sa signature se rangent sous le jour ou le contrat est parti.
#[test]
fn la_date_de_debut_changee_se_fait_signer_en_avenant() {
    let c = fuller_a_cheval("debut_en_avenant");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let numero = fuller["numero"].clone();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({"debut": "2026-11-19"}), true, None, jour);
    assert_eq!(reussi(&r)["change"], json!(true), "{}", r);

    // Le contrat de FULLER, quand il a quelque chose a faire partir ou attend sa signature (sa `part`) ; sinon, il
    // est a jour.
    let dans_une_liste = |c: &PathBuf| -> Option<Value> {
        let a = reussi(&route(c, "signature-apercu", json!({"mois": "2026-11"}), jour)).clone();
        crate::outils::part_du_salarie(&a, "FULLER")
    };
    let contrat = |c: &PathBuf| -> Value { dans_une_liste(c).expect("le contrat de FULLER n'est dans aucune liste") };
    let x = contrat(&c);
    assert!(x["avenants"].is_array() && x["contrats"].is_null(), "le contrat signe passe pour jamais parti : {}", x);

    // L'avenant dit l'ancienne date et la nouvelle ; imprime puis note signe, le contrat est a jour.
    let charge = json!({"salarie": "FULLER", "debut": "2026-11-19", "numero": numero, "mois": "2026-11"});
    let a = reussi(&route(&c, "avenant-apercu", charge.clone(), jour)).clone();
    let m = a["rangs"].to_string();
    assert!(m.contains("20/11/2026") && m.contains("19/11/2026"), "{}", a);
    reussi(&route(&c, "contrats-imprimer", json!({"mois": "2026-11", "avenants": [charge]}), jour));
    let x = contrat(&c);
    assert!(x["recus"].is_array(), "l'avenant imprimé n'attend pas sa signature : {}", x);
    reussi(&route(&c, "contrat-recu", json!({"mois": "2026-11", "recus": x["recus"]}), jour));
    let x = dans_une_liste(&c);
    assert!(x.is_none(), "{:?}", x);
}

/// LA RUPTURE SE NOTIFIE PENDANT LE CONTRAT (CCH-11 de S21.G00.62.003, `atelier/reference/norme-dsn/texte/bloc-S21.G00.62.txt` :
/// la date de notification est « supérieure ou égale à la date de début de contrat de travail et inférieure ou égale à
/// la date de fin ») : une date hors du contrat se dit sur la paie, avec les bornes et son texte, et se valide. Le
/// motif est un de ceux qui ont la case (037, une rupture anticipee : `permanents::faits_de_rupture`) ; sans lui (le 031
/// d'un CDDU), la case n'existe pas et ne se controle pas.
#[test]
fn une_notification_hors_du_contrat_se_dit() {
    let c = fuller_a_cheval("notification");
    let jour = "2026-12-16";
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({"motif_rupture": "037", "notification_rupture": "2026-11-14"}), true, None, jour);
    reussi(&r);
    let dits = crate::outils::paie_calculee(&c, "2026-12", "FULLER", jour)["avertissements"].to_string();
    assert!(["14/11/2026", "20/11/2026", "03/12/2026"].iter().all(|x| dits.contains(x)), "{}", dits);
}

/// UNE RUPTURE DITE SUR LA CARTE DU SECOND MOIS NE SE FAIT PAS SIGNER EN AVENANT (code du travail L. 1243-1,
/// `atelier/reference/sources/code-du-travail/articles-20261028.md` ; `engagement::convenu`) : le contrat de FULLER, signe
/// jusqu'au 3 decembre, est rompu le 2.
#[test]
fn une_rupture_du_second_mois_ne_demande_pas_d_avenant() {
    let c = fuller_a_cheval("rupture");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let mut lignes = fuller["lignes"].clone();
    (lignes[0]["quantite"], lignes[0]["dates"]) = (json!({"cachets": 1}), json!(["2026-12-02"]));
    let rompre = json!({"lignes": lignes, "fin": "2026-12-02", "motif_rupture": "037", "notification_rupture": "2026-12-01"});
    reussi(&crate::outils::modifier(&c, "2026-12", &id, &rompre, true, None, jour));
    let propose = crate::outils::part_du_salarie(reussi(&route(&c, "signature-apercu", json!({"mois": "2026-11"}), jour)), "FULLER");
    assert!(propose.is_none(), "la rupture demande un avenant : {:?}", propose);
}

/// L'ANCIEN TEXTE D'UN AVENANT EST CELUI DU DERNIER PAPIER SIGNE, TEL QU'IL EST PARTI, jamais une version enregistree sans
/// envoi (un bug qui a echappe, Leandre, 06/12/2026 : « je change 2 ou 3 fois le contrat et après je fais envoyer un
/// avenant. Et pour l'instant, il me proposait un avenant par rapport à ma dernière modification dans le logiciel »).
/// Le contrat de FULLER est parti et revenu signe a 150 € le cachet ; 160 propose un avenant, et revenir a 150 sans rien
/// envoyer n'en propose plus aucun. 160, 170 puis 180 s'enregistrent sans rien envoyer : l'avenant dit 150 → 180. Imprime
/// a 180, pas signe, puis 200 : l'avenant refait dit encore 150 → 200, sous son numero. Revenu a 150 (code civil,
/// art. 1193, `atelier/reference/sources/code-civil/articles-20261203.md` : rien n'est a modifier de ce que les deux
/// parties ont signe) : plus rien a faire signer, l'avenant imprime a 180 n'attend plus, et la boite le dit.
#[test]
fn l_avenant_compare_au_papier_signe_tel_qu_il_est_parti() {
    let c = fuller_a_cheval("ancien_texte_signe");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let numero = fuller["numero"].clone();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let au_taux = |taux: u32| {
        let mut lignes = fuller["lignes"].clone();
        lignes[0]["taux"] = json!(taux);
        let r = crate::outils::modifier(&c, "2026-12", &id, &json!({ "lignes": lignes }), true, None, jour);
        assert!(r["ok"] == json!(true), "{}", r);
    };
    let dans_une_liste = || -> Option<Value> {
        let a = reussi(&route(&c, "signature-apercu", json!({"mois": "2026-11"}), jour)).clone();
        crate::outils::part_du_salarie(&a, "FULLER")
    };
    let charge = json!({"salarie": "FULLER", "debut": "2026-11-20", "numero": numero, "mois": "2026-11"});
    let avenant = || reussi(&route(&c, "avenant-apercu", charge.clone(), jour)).clone();

    au_taux(160);
    let x = dans_une_liste().expect("un avenant se propose");
    assert!(x["avenants"].is_array(), "{}", x);
    au_taux(150);
    assert!(dans_une_liste().is_none(), "revenu au contrat signé sans rien envoyer, aucun avenant ne se propose : {:?}", dans_une_liste());
    au_taux(160);
    au_taux(170);
    au_taux(180);
    let a = avenant();
    let m = a["rangs"].to_string();
    assert!(m.contains("150,00") && m.contains("180,00") && !m.contains("170,00") && !m.contains("160,00"), "l'avenant ne part pas du contrat signé : {}", a);

    reussi(&route(&c, "contrats-imprimer", json!({"mois": "2026-11", "avenants": [charge.clone()]}), jour));
    assert!(dans_une_liste().expect("l'avenant attend")["recus"].is_array());
    au_taux(200);
    let a = avenant();
    let m = a["rangs"].to_string();
    assert!(a["encarts"].to_string().contains("L'avenant n° 1 ") && m.contains("150,00") && m.contains("200,00") && !m.contains("180,00"), "l'avenant refait ne part pas du contrat signé : {}", a);
    assert!(a["encarts"].to_string().contains("remplace celui remis le"), "{}", a);

    au_taux(150);
    assert!(dans_une_liste().is_none(), "revenu au contrat signé, rien n'est à signer : {:?}", dans_une_liste());
    let a = avenant();
    assert!(a["encarts"].to_string().contains("il n'y a rien à modifier"), "revenu au contrat signé, l'avenant change encore quelque chose : {}", a);
    let boite = reussi(&route(&c, "signature-apercu", json!({"mois": "2026-11"}), jour)).clone();
    assert!(boite["encarts"].to_string().contains("n'est plus à signer"), "la boîte ne dit pas que l'avenant n'attend plus : {}", boite);
}

/// L'HISTORIQUE ECRIT CHAQUE VALIDATION ET NE COMPARE RIEN (un bug qui a echappe, Leandre, 27/12/2026 : « il doit juste
/// écrire les différentes validations et l'état à la validation ») : un cachet signe monte, puis revient. Rien n'est a
/// signer, et l'historique dit les trois validations ; une facture seule en fait une de plus. La ligne du temps de
/// l'Historique les montre aussi, quand on coche leur case.
#[test]
fn chaque_validation_s_ecrit_dans_l_historique() {
    let c = fuller_a_cheval("chaque_validation");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let valider = |taux: u32, nuitee: Option<Value>| {
        let mut lignes = fuller["lignes"].clone();
        lignes[0]["taux"] = json!(taux);
        lignes.as_array_mut().unwrap().extend(nuitee.map(|jour| json!({"rubrique": "repas", "quantite": {"unites": 1}, "taux": 30, "dates": [jour]})));
        let r = crate::outils::modifier(&c, "2026-12", &id, &json!({ "lignes": lignes }), true, None, jour);
        assert!(r["ok"] == json!(true), "{}", r);
    };
    let versions = || -> Vec<String> {
        let charge = json!({"salarie": "FULLER", "debut": "2026-11-20", "numero": fuller["numero"], "mois": "2026-12"});
        let r = reussi(&route(&c, "versions-du-contrat", charge, jour)).clone();
        r["rangs"].as_array().unwrap().iter().filter(|x| x["titre"].as_str().is_some_and(|t| t.starts_with("Version"))).map(Value::to_string).collect()
    };
    let au_depart = versions().len();
    valider(160, None);
    valider(150, None);
    let v = versions();
    assert_eq!(v.len(), au_depart + 2, "une validation manque a l'historique : {:?}", v);
    assert!(v[au_depart].contains("Comédien"), "le métier se dit par son libellé : {:?}", v);
    assert!(v[au_depart].contains("160,00") && v[au_depart + 1].contains("150,00"), "{:?}", v);
    assert!(crate::outils::part_du_salarie(reussi(&route(&c, "signature-apercu", json!({"mois": "2026-11"}), jour)), "FULLER").is_none(), "revenu au contrat signé, un avenant se demande");
    valider(150, Some(json!("2026-12-02")));
    valider(150, Some(json!({"jour": "2026-12-02", "facture": "27.5"})));
    let v = versions();
    assert!(v.len() == au_depart + 4 && v[au_depart + 3].contains("facture 27,50"), "la facture n'est pas à l'historique : {:?}", v);
    let ligne_du_temps = |charge: Value| reussi(&route(&c, "historique-ecran", charge, jour))["rangs"].to_string();
    assert!(!ligne_du_temps(json!({})).contains("160,00"), "les validations se montrent sans qu'on le demande");
    let dites = ligne_du_temps(json!({"montrees": ["validations"]}));
    assert!(dites.contains("160,00") && dites.contains("facture 27,50"), "{}", dites);
}

/// UN ENGAGEMENT VALIDE PLUSIEURS FOIS DONT RIEN N'EST PARTI SE SUPPRIME ENCORE : ses validations passees sont a
/// l'historique, aucune n'a engage personne (`stock::VersionPassee::rien_n_est_parti`).
#[test]
fn un_engagement_revalide_sans_envoi_se_supprime() {
    let c = fuller_a_cheval("revalide_sans_envoi");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let carte = json!({"salarie": "FULLER", "nature": fuller["nature"], "spectacle": fuller["spectacle"], "lignes": [{"rubrique": fuller["lignes"][0]["rubrique"], "quantite": {"cachets": 1}, "taux": 150, "lieu": null, "dates": ["2026-12-22"], "planning": []}]});
    let neuf = reussi(&crate::outils::valider(&c, "2026-12", None, &carte, jour)).clone();
    let id = neuf["engagement"].clone();
    let mut lignes = carte["lignes"].clone();
    lignes[0]["taux"] = json!(170);
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({ "lignes": lignes }), true, None, jour);
    assert!(r["ok"] == json!(true), "{}", r);
    let r = reussi(&route(&c, "retirer-engagement", json!({"mois": "2026-12", "engagement": id, "confirme": false}), jour)).to_string();
    assert!(r.contains("Engagement retiré.") && !r.contains("avertissement"), "un engagement dont rien n'est parti ne se supprime plus : {}", r);
}

/// UN AVENANT SEULEMENT QUAND IL EST NECESSAIRE (Leandre, 23/12/2026 ; Cass. soc., 11 janvier 2017, n° 15-23.341, un
/// remboursement de frais n'est pas un complement de salaire ; code civil, art. 1193, ce qui est signe ne se retire qu'a
/// deux : `atelier/reference/sources/cassation-avenant/` et `code-civil/`). Des repas ajoutes au contrat signe de FULLER ne
/// demandent rien. Le cachet change : l'avenant dit aussi ses deux repas. Cet avenant signe les promet : en ajouter un
/// troisieme ne demande rien ; en retirer un, ou en baisser le prix (sa part au-dela de la limite), se fait signer.
#[test]
fn un_repas_ajoute_ne_demande_pas_d_avenant_un_repas_promis_et_retire_si() {
    let c = fuller_a_cheval("repas_ajoute");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let engager = |taux: u32, repas: u32, prix: u32| {
        let mut lignes = fuller["lignes"].clone();
        lignes[0]["taux"] = json!(taux);
        if repas > 0 {
            lignes.as_array_mut().unwrap().push(json!({"rubrique": "repas", "quantite": {"unites": repas}, "taux": prix, "dates": ["2026-12-02", "2026-12-03"]}));
        }
        let r = crate::outils::modifier(&c, "2026-12", &id, &json!({ "lignes": lignes }), true, None, jour);
        assert!(r["ok"] == json!(true), "{}", r);
    };
    let propose = || crate::outils::part_du_salarie(reussi(&route(&c, "signature-apercu", json!({"mois": "2026-11"}), jour)), "FULLER");
    engager(150, 2, 30);
    assert!(propose().is_none(), "deux repas ajoutés demandent un avenant : {:?}", propose());
    engager(180, 2, 30);
    assert!(propose().is_some_and(|x| x["avenants"].is_array()), "un cachet changé ne demande pas d'avenant");
    let charge = json!({"salarie": "FULLER", "debut": "2026-11-20", "numero": fuller["numero"], "mois": "2026-11"});
    reussi(&route(&c, "contrats-imprimer", json!({"mois": "2026-11", "avenants": [charge]}), jour));
    // LA FACTURE D'UN REPAS arrive pendant que l'avenant attend : elle ne change que ce qui est soumis, le bulletin le dit
    // (un bug qui a échappé : la validation annonçait un avenant, et une fois l'autre signé plus rien n'était demandé).
    let attend = propose().expect("l'avenant imprimé attend sa signature");
    let mut lignes = fuller["lignes"].clone();
    lignes[0]["taux"] = json!(180);
    lignes.as_array_mut().unwrap().push(json!({"rubrique": "repas", "quantite": {"unites": 2}, "taux": 30, "dates": [{"jour": "2026-12-02", "facture": "30", "cases": ["restaurant"]}, "2026-12-03"]}));
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({ "lignes": lignes }), false, None, jour);
    assert!(!r.to_string().contains("à faire signer"), "la facture d'un repas demande un avenant : {}", r);
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({ "lignes": lignes }), true, None, jour);
    assert!(r["ok"] == json!(true), "{}", r);
    assert_eq!(propose().as_ref().map(|x| &x["recus"]), Some(&attend["recus"]), "la facture d'un repas refait l'avenant qui attend");
    let imprime = propose().expect("l'avenant imprimé attend sa signature");
    reussi(&route(&c, "contrat-recu", json!({"mois": "2026-11", "recus": imprime["recus"]}), jour));
    assert!(propose().is_none(), "la facture d'un repas demande un avenant après la signature : {:?}", propose());
    engager(180, 3, 30);
    assert!(propose().is_none(), "un repas de plus que promis demande un avenant : {:?}", propose());
    for (repas, prix) in [(1, 30), (2, 25)] {
        engager(180, repas, prix);
        assert!(propose().is_some_and(|x| x["avenants"].is_array()), "un repas promis se retire ou baisse sans avenant ({} à {} €)", repas, prix);
    }
}

/// LA MEME CHOSE ECRITE AUTREMENT N'EST PAS UN AVENANT (un bug qui a echappe, Leandre, 27/12/2026 : « Si un avenant il
/// partait alors qu'il n'y avait rien qui changeait, c'est un gros problème ») : le contrat signe de FULLER dit deux
/// cachets, les 2 et 3 decembre. Deux lignes d'un cachet, des jours dans un autre ordre, une quantite ecrite sur chaque
/// jour, le lieu du contrat redit sur un jour : rien n'est a signer. Un taux, une date, un cachet de plus : un avenant.
#[test]
fn la_meme_chose_ecrite_autrement_ne_demande_pas_d_avenant() {
    let c = fuller_a_cheval("ecrite_autrement");
    let jour = "2026-12-16";
    let fuller: Value = saisie(&c, crate::outils::le_mois("2026-12"))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let signee = fuller["lignes"][0].clone();
    let ligne = |cachets: u32, taux: u32, dates: Value| {
        let mut l = signee.clone();
        (l["quantite"], l["taux"], l["dates"]) = (json!({ "cachets": cachets }), json!(taux), dates);
        l
    };
    let avenant = |lignes: Value| -> Option<Value> {
        let r = crate::outils::modifier(&c, "2026-12", &id, &json!({ "lignes": lignes }), true, None, jour);
        assert!(r["ok"] == json!(true), "{}", r);
        crate::outils::part_du_salarie(reussi(&route(&c, "signature-apercu", json!({"mois": "2026-11"}), jour)), "FULLER")
    };
    let (deux, trois) = ("2026-12-02", "2026-12-03");
    let lieu = &signee["lieu"];
    assert!(lieu.is_string(), "{}", signee);
    let chacun = json!([{"jour": deux, "quantite": {"cachets": 1}}, {"jour": trois, "quantite": {"cachets": 1}}]);
    for (cas, lignes) in [
        ("deux lignes", json!([ligne(1, 150, json!([deux])), ligne(1, 150, json!([trois]))])),
        ("deux lignes a l'envers", json!([ligne(1, 150, json!([trois])), ligne(1, 150, json!([deux]))])),
        ("les jours a l'envers", json!([ligne(2, 150, json!([trois, deux]))])),
        ("la quantite sur chaque jour", json!([ligne(2, 150, chacun)])),
        ("le lieu du contrat redit", json!([ligne(2, 150, json!([{"jour": deux, "lieu": lieu}, trois]))])),
    ] {
        let x = avenant(lignes);
        assert!(x.is_none(), "{} : rien n'a changé, un avenant se demande : {:?}", cas, x);
    }
    for (cas, lignes) in [
        ("un taux", json!([ligne(1, 150, json!([deux])), ligne(1, 180, json!([trois]))])),
        ("une date", json!([ligne(2, 150, json!([deux, "2026-12-04"]))])),
        ("un cachet de plus", json!([ligne(1, 150, json!([deux])), ligne(2, 150, json!([trois]))])),
    ] {
        assert!(avenant(lignes).is_some_and(|x| x["avenants"].is_array()), "{} : aucun avenant ne se demande", cas);
    }
}

/// UN AVENANT NECESSAIRE NE SE TAIT JAMAIS, ET DIT TOUT CE QUI CHANGE : le cachet de decembre monte, celui de novembre
/// aussi, et l'avenant dit les deux.
#[test]
fn un_changement_se_dit_quel_que_soit_son_mois() {
    let c = fuller_a_cheval("quel_que_soit_son_mois");
    let jour = "2026-12-16";
    let fuller = |mois: &str| -> Value { saisie(&c, crate::outils::le_mois(mois))["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").cloned().unwrap() };
    let (de_novembre, de_decembre) = (fuller("2026-11"), fuller("2026-12"));
    let changer = |mois: &str, lignes: &Value| {
        let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois(mois), "FULLER", None));
        let r = crate::outils::modifier(&c, mois, &id, &json!({ "lignes": lignes }), true, None, jour);
        assert!(r["ok"] == json!(true), "{}", r);
    };
    let propose = |mois: &str| crate::outils::part_du_salarie(reussi(&route(&c, "signature-apercu", json!({ "mois": mois }), jour)), "FULLER").filter(|x| x["avenants"].is_array());
    let avenant = || {
        let charge = json!({"salarie": "FULLER", "debut": "2026-11-20", "numero": de_novembre["numero"], "mois": "2026-11"});
        reussi(&route(&c, "avenant-apercu", charge, jour))["rangs"].to_string()
    };
    let au_taux = |de: &Value, taux: u32| {
        let mut l = de["lignes"].clone();
        l[0]["taux"] = json!(taux);
        l
    };
    changer("2026-12", &au_taux(&de_decembre, 180));
    assert!(propose("2026-11").is_some(), "le cachet de decembre monte : aucun avenant");
    assert!(avenant().contains("180,00"), "{}", avenant());
    changer("2026-11", &au_taux(&de_novembre, 170));
    let a = avenant();
    assert!(a.contains("170,00") && a.contains("180,00"), "l'avenant ne dit qu'un des deux mois qui changent : {}", a);
}

/// UN RECALCUL QUI CHANGE LA PAIE D'UN CONTRAT SIGNE NE FERME PAS LE LOGICIEL (un bug qui a echappe : apres une mise a
/// jour, l'etat des papiers demandait a l'avenant s'il changeait un article, l'avenant redemandait l'etat des papiers, et
/// la compagnie ne s'ouvrait plus). La page de novembre s'ecrit telle qu'une version d'avant la payait, plus cher ; une date de
/// paiement, que les clauses ne disent pas, refait la paie.
#[test]
fn un_recalcul_apres_la_signature_ne_fait_pas_tourner_le_mois_en_rond() {
    let c = fuller_a_cheval("recalcul_apres_signature");
    let jour = "2026-12-16";
    let page = c.join("paies").join("2026-11.json");
    let mut paies: Value = serde_json::from_str(&std::fs::read_to_string(&page).unwrap()).unwrap();
    let fuller = paies["paies"].as_array_mut().unwrap().iter_mut().find(|p| p["salarie"] == "FULLER").expect("la paie de FULLER");
    let ligne = fuller.pointer_mut("/presente/paie/remuneration/0").expect("sa premiere ligne");
    ligne["montant"] = json!("9999");
    std::fs::write(&page, paies.to_string()).unwrap();
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, crate::outils::le_mois("2026-12"), "FULLER", None));
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({"date_paiement": "2026-12-30"}), true, None, jour);
    assert!(r["ok"] == json!(true), "{}", r);
    for mois in ["2026-11", "2026-12"] {
        reussi(&route(&c, "mois", json!({ "mois": mois }), jour));
    }
    assert!(socle::pile::les_rondes().is_empty(), "un calcul a tourne en rond");
}

/// LA PAIE D'UNE VERSION PARTIE RESTE LISIBLE QUAND LA SUIVANTE CHANGE A SON TOUR (un bug qui a echappe : la DSN de novembre
/// partie, le taux d'impot arrive refaisait decembre, puis une correction de novembre remplacait la seule page de ce mois ;
/// ce que la DSN avait declare etait perdu, et sa correction ne partait dans aucune DSN). Un repas de decembre fait une
/// version neuve ; le cachet de novembre change ensuite cette version, dont rien n'est parti.
#[test]
fn la_paie_d_une_version_partie_reste_lisible_quand_la_suivante_change() {
    let c = fuller_a_cheval("version_partie");
    let jour = "2026-12-16";
    let novembre = || {
        let paies: Value = serde_json::from_str(&std::fs::read_to_string(c.join("paies").join("2026-11.json")).unwrap()).unwrap();
        paies["paies"].as_array().unwrap().iter().find(|p| p["salarie"] == "FULLER").cloned().expect("la paie de FULLER")
    };
    let partie = novembre()["presente"]["paie"].clone();
    for mois in ["2026-12", "2026-11"] {
        let m = crate::outils::le_mois(mois);
        let mut lignes = saisie(&c, m)["engagements"].as_array().unwrap().iter().find(|e| e["salarie"] == "FULLER").expect("sa carte")["lignes"].clone();
        match mois {
            "2026-12" => lignes.as_array_mut().unwrap().push(json!({"rubrique": "repas", "quantite": {"unites": 1}, "taux": 15, "dates": ["2026-12-02"]})),
            _ => lignes[0]["taux"] = json!(300),
        }
        let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, m, "FULLER", None));
        let r = crate::outils::modifier(&c, mois, &id, &json!({ "lignes": lignes }), true, None, jour);
        assert!(r["ok"] == json!(true), "{}", r);
    }
    let apres = novembre();
    assert!(apres["presente"]["paie"] != partie, "le cachet de novembre n'a pas change");
    assert!(apres["versions"].as_object().is_some_and(|v| v.values().any(|x| x["paie"] == partie)), "la paie partie est perdue : {}", apres["versions"]);
}

/// L'ENGAGEMENT DE FULLER, DONT LA DPAE ET LE CONTRAT SONT PARTIS, NE PASSE PAS A UN AUTRE (un bug qui a echappe : le
/// contrat signe de l'un devenait celui de l'autre, sous le meme numero, et son trop-percu avec). Le refus n'ecrit rien.
#[test]
fn un_engagement_deja_declare_ne_change_pas_de_salarie() {
    let c = fuller_a_cheval("autre_salarie");
    let decembre = crate::outils::le_mois("2026-12");
    // Sa voisine, la fiche de FULLER sous un autre nom.
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let fiche = gestes.lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).rfind(|g| g["route"] == "enregistrer-fiche" && g["charge"]["nom"] == "salarie").unwrap();
    let mut charge = fiche["charge"].clone();
    for (case, valeur) in [("prenom_affichage", "Jane"), ("nom_affichage", "Avril"), ("nir", ""), ("nir_cle", "")] {
        let cases = charge["changements"].as_array_mut().unwrap();
        match valeur {
            "" => cases.retain(|x| x["case"] != case),
            v => cases.iter_mut().find(|x| x["case"] == case).unwrap()["valeur"] = json!(v),
        }
    }
    reussi(&route(&c, "enregistrer-fiche", charge, "2026-12-16"));
    let autre = "AVRIL";
    let id = socle::ecriture::en_valeur(&crate::outils::adresse(&c, decembre, "FULLER", None));
    let r = crate::outils::modifier(&c, "2026-12", &id, &json!({"salarie": autre}), true, None, "2026-12-16");
    assert!(refus(&r).1.contains("Cet engagement est celui de"), "{}", r);
}
