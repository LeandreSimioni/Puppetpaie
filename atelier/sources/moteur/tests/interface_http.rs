//! `moteur interface` : le lanceur refuse en phrase et un corps trop gros se dit en JSON. Le journal de la fenetre
//! va dans un dossier utilisateur sous `CARGO_TARGET_TMPDIR`, jamais celui du poste ; le serveur n'ecoute que sur 127.0.0.1.
#![forbid(unsafe_code)]

#[path = "outils/mod.rs"]
pub mod outils;

use moteur::interface::demarrer_sur;
use std::path::Path;

/// Le dossier utilisateur des fenetres de ce fichier, pose dans l'environnement du processus, sous un verrou : un
/// autre test qui le changerait ecrirait son journal dans le dossier que celui-ci efface.
fn utilisateur() -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf) {
    static VERROU: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let g = VERROU.lock().unwrap_or_else(|e| e.into_inner());
    let dossier = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("interface-http-utilisateur-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    for v in ["LOCALAPPDATA", "HOME", "USERPROFILE", "XDG_DATA_HOME"] {
        std::env::set_var(v, &dossier);
    }
    (g, dossier)
}

/// Une requete brute au serveur de la fenetre : le code et le corps de la reponse.
fn requete_brute(port: u16, brut: &str) -> (u16, String) {
    use std::io::{Read, Write};
    let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    c.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    c.write_all(brut.as_bytes()).unwrap();
    let mut tout = Vec::new();
    let mut tampon = [0u8; 4096];
    // La reponse a un `Content-Length` : on lit jusqu'a l'avoir entiere.
    loop {
        let n = c.read(&mut tampon).unwrap_or(0);
        if n == 0 {
            break;
        }
        tout.extend_from_slice(&tampon[..n]);
        let texte = String::from_utf8_lossy(&tout).into_owned();
        if let Some((tete, corps)) = texte.split_once("\r\n\r\n") {
            let longueur: usize = tete
                .lines()
                .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap()))
                .unwrap_or(0);
            if corps.len() >= longueur {
                break;
            }
        }
    }
    let texte = String::from_utf8_lossy(&tout).into_owned();
    let (tete, corps) = texte.split_once("\r\n\r\n").unwrap();
    (tete.split_whitespace().nth(1).unwrap().parse().unwrap(), corps.to_string())
}

/// Un geste de l'accueil refuse (jeton absent) dit sa phrase dans l'enveloppe d'un refus (`refus.phrase`) ; un corps
/// trop gros recoit une reponse JSON qui le dit, pas un corps vide que la page ne sait pas lire.
#[test]
fn le_lanceur_refuse_en_phrase_et_un_corps_trop_gros_se_dit_en_json() {
    let (_verrou, utilisateur) = utilisateur();
    let (_f, port) = demarrer_sur(std::time::Duration::ZERO, 0).unwrap();
    let (code, corps) = requete_brute(port, "POST /lanceur/choisir HTTP/1.1\r\nHost: x\r\nContent-Length: 2\r\n\r\n[]");
    assert_eq!(code, 403);
    let v: serde_json::Value = serde_json::from_str(&corps).unwrap();
    assert_eq!(v["ok"], serde_json::json!(false));
    assert!(v["refus"]["phrase"].is_string(), "{}", corps);
    let (code, corps) = requete_brute(port, "POST /api/etat HTTP/1.1\r\nHost: x\r\nContent-Length: 999999999\r\n\r\n");
    assert_eq!(code, 413);
    let v: serde_json::Value = serde_json::from_str(&corps).unwrap_or_else(|_| panic!("corps illisible : {:?}", corps));
    assert_eq!(v["ok"], serde_json::json!(false));
    assert!(v["refus"]["phrase"].as_str().unwrap().contains("trop"), "{}", corps);
    let _ = std::fs::remove_dir_all(&utilisateur);
}

/// L'ASSISTANT, dans la fenetre d'une compagnie qui a son mot de passe du logiciel (pose par l'essai), chez un faux
/// fournisseur : sa cle se scelle et ne s'ecrit nulle part en clair ; il sert les routes de la page et repond avec ce
/// qu'elles rendent ; un acte reel et ses propres reglages lui sont refuses ; l'arreter finit la demande tout de suite ;
/// quitter la compagnie oublie la conversation.
#[test]
fn l_assistant_sert_les_routes_sans_acte_reel_ni_cle_en_clair() {
    use serde_json::{json, Value};
    const CLE: &str = "cle-fictive-de-l-essai";
    let (_verrou, utilisateur) = utilisateur();
    let inst = outils::installation(&outils::dossier_de_test("interface_http", "assistant"), "2026.10.22");
    std::fs::write(inst.join("logiciel/AGENTS.md"), "La notice.").unwrap();
    std::env::set_var("PUPPETPAIE_CODE", outils::code_de(&inst));
    std::env::set_var("PUPPETPAIE_CLE", inst.join("poste"));
    let racine = routes::accueil::ajouter_venant(&inst, "La Compagnie", compagnie::installation::Venue::Neuve).unwrap().racine;
    let sesame = socle::secret::Secret::nouveau("exemple");
    compagnie::coffre::Coffre::du_poste(&racine).poser_ouverture(&sesame, None).unwrap();
    compagnie::demande::garder_la_seance(&racine, &sesame).unwrap();

    // LE FAUX FOURNISSEUR, de la forme d'OpenAI : une demande appelle l'outil qu'elle nomme (« <route> <charge> »), puis il
    // repete ce que l'outil a rendu.
    let (base, recu) = outils::serveur(move |q| {
        if q.entete("authorization") != format!("Bearer {}", CLE) {
            return Some(outils::http_json(401, &json!({"error": {"message": "inconnue"}})));
        }
        if q.chemin.ends_with("/models") {
            return Some(outils::http_json(200, &json!({"data": [{"id": "grand"}]})));
        }
        let demande: Value = serde_json::from_slice(&q.corps).unwrap();
        let dernier = demande["messages"].as_array().unwrap().last().unwrap().clone();
        let texte = dernier["content"].as_str().unwrap().to_string();
        let message = if dernier["role"] == "tool" {
            json!({"role": "assistant", "content": format!("Rendu : {}", texte)})
        } else {
            if texte == "lent" {
                std::thread::sleep(std::time::Duration::from_secs(8));
            }
            let (route, charge) = texte.split_once(' ').unwrap_or((&texte, "{}"));
            let arguments = json!({"route": route, "charge": serde_json::from_str::<Value>(charge).unwrap()}).to_string();
            json!({"role": "assistant", "content": null, "tool_calls": [{"id": "a", "type": "function", "function": {"name": "route", "arguments": arguments}}]})
        };
        let fin = if message["tool_calls"].is_array() { "tool_calls" } else { "stop" };
        Some(outils::http_json(200, &json!({"choices": [{"message": message, "finish_reason": fin}]})))
    });

    let (f, port) = demarrer_sur(std::time::Duration::ZERO, 0).unwrap();
    let jeton = f.adresse("x", port).split_once("jeton=").unwrap().1.to_string();
    let poster = |chemin: &str, charge: Value| -> Value {
        let corps = charge.to_string();
        let (code, rendu) = requete_brute(port, &format!("POST {} HTTP/1.1\r\nHost: x\r\nX-Jeton: {}\r\nContent-Length: {}\r\n\r\n{}", chemin, jeton, corps.len(), corps));
        assert_eq!(code, 200, "{} : {}", chemin, rendu);
        serde_json::from_str(&rendu).unwrap()
    };
    let id = &compagnie::installation::liste_de(&inst).unwrap().into_iter().find(|c| c.racine == racine).unwrap().id.to_string();
    assert_eq!(poster("/lanceur/choisir", json!([id]))["ok"], json!(true));

    let regler = |cle: &str| poster("/api/assistant-enregistrer", json!({"actif": true, "fournisseur": "autre", "adresse": base, "modele": "grand", "cle": cle, "confirme": true}));
    // Se connecter se demande d'abord : rien ne part chez le fournisseur.
    let demande = poster("/api/assistant-enregistrer", json!({"actif": true, "fournisseur": "autre", "adresse": base, "modele": "grand", "cle": CLE}));
    assert_eq!(demande["refus"]["a_part"]["confirmer"]["titre"], json!("Vous connectez un assistant"), "{}", demande);
    assert!(regler("une-autre")["refus"]["phrase"].as_str().unwrap().contains("refuse la clé"));
    let r = regler(CLE);
    assert_eq!(r["ok"], json!(true), "{}", r);

    // Une demande, et sa reponse, lue comme la page la lit : tant qu'il travaille, l'ecran se relit.
    let dit = |r: &Value| r["resultat"]["fil"]["messages"].as_array().unwrap().last().unwrap()["reponse"].to_string();
    let demander = |texte: &str| -> String {
        let mut r = poster("/api/assistant-demander", json!({"demande": texte}));
        while !r["resultat"]["attendre"].is_null() {
            std::thread::sleep(std::time::Duration::from_millis(30));
            r = poster("/api/assistant", json!({}));
        }
        assert_eq!(r["ok"], json!(true), "{}", r);
        dit(&r)
    };
    let t = demander("coffre-etat");
    assert!(t.contains("Le mot de passe du logiciel"), "{}", t);
    let t = demander("assistant-reglages");
    assert!(t.contains("sont à la personne"), "{}", t);
    let t = demander("mot-de-passe-aux-actes {\"demander\": false}");
    assert!(t.contains("mot de passe") && t.contains("refus"), "{}", t);

    let debut = std::time::Instant::now();
    assert!(!poster("/api/assistant-demander", json!({"demande": "lent"}))["resultat"]["attendre"].is_null());
    let r = poster("/api/assistant-arreter", json!({}));
    assert!(r["resultat"]["attendre"].is_null() && dit(&r).contains("Arrêté."), "{}", r);
    assert!(debut.elapsed() < std::time::Duration::from_secs(5));

    poster("/lanceur/accueil", json!([]));
    compagnie::demande::garder_la_seance(&racine, &sesame).unwrap();
    poster("/lanceur/choisir", json!([id]));
    assert!(poster("/api/assistant", json!({}))["resultat"]["fil"].is_null());

    // La cle : au fournisseur dans son en-tete, et dans aucun fichier de l'installation.
    assert!(!recu.lock().unwrap().is_empty());
    let mut dossiers = vec![inst.clone(), utilisateur.clone()];
    while let Some(d) = dossiers.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dossiers.push(p);
            } else {
                assert!(!String::from_utf8_lossy(&std::fs::read(&p).unwrap()).contains(CLE), "la cle est en clair dans {}", p.display());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&utilisateur);
}
