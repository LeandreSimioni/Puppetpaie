//! Les jetons du coffre : celui de Google revoque (rien ne part vers Drive), celui d'une boite chez Microsoft (accorde,
//! renouvele, perdu).
//! Le jeton se scelle et se lit par le coffre, que la fenetre tient ouvert ; le dossier du poste (sa cle des seances),
//! le moteur ne le prend que dans l'environnement (`PUPPETPAIE_CLE`), d'ou ce fichier seul. Mot de passe et jeton
//! fictifs, dans `CARGO_TARGET_TMPDIR` ; un faux serveur sur `127.0.0.1`.
#![forbid(unsafe_code)]

#[path = "outils/mod.rs"]
pub mod outils;

use std::path::PathBuf;
use std::sync::Once;

use compagnie::coffre::Coffre;
use envois::drive::Drive;

use outils::{http, Recu, Requete};
use serde_json::json;

fn reponse(code: u16, corps: &[u8]) -> Vec<u8> {
    http(code, "application/json", corps)
}

/// Le faux serveur d'`outils`, qui repond toujours.
fn serveur(f: impl Fn(&Requete) -> Vec<u8> + Send + Sync + 'static) -> (String, Recu) {
    outils::serveur(move |q| Some(f(q)))
}


/// Le dossier du poste des tests, pose une fois, avant tout jeton.
fn racine(nom: &str) -> PathBuf {
    static UNE_FOIS: Once = Once::new();
    UNE_FOIS.call_once(|| std::env::set_var("PUPPETPAIE_CLE", outils::dossier_du_processus("drive-jeton-poste")));
    let r = outils::dossier_de_test("drive_jeton", nom);
    std::fs::create_dir_all(r.join("config")).unwrap();
    r
}

/// Une compagnie avec un compte Google FICTIF : `google.json` inventé, jeton scelle par son coffre.
fn compagnie_liee(nom: &str) -> PathBuf {
    let r = racine(nom);
    std::fs::write(r.join("config").join("google.json"), r#"{"client_id": "id-fictif", "client_secret": "secret-fictif"}"#).unwrap();
    let jeton = json!({"rafraichissement": "rafraichissement-fictif", "compte": "compte@exemple.invalid", "permissions": []});
    let coffre = Coffre::du_poste(&r);
    let sesame = socle::secret::Secret::nouveau("sesame-123");
    coffre.poser_ouverture(&sesame, None).unwrap();
    coffre.tenir_ouvert(&sesame).unwrap();
    let scelle = coffre.proteger(jeton.to_string().as_bytes(), "moteur de paie - jeton Google").unwrap();
    std::fs::write(r.join("config").join("google-jeton.bin"), scelle).unwrap();
    r
}

// ------------------------------------------------------------ le jeton revoque

#[test]
fn jeton_revoque_au_rafraichissement_rien_ne_part_vers_drive() {
    let (base, recu) = serveur(|_| reponse(400, br#"{"error": "invalid_grant", "error_description": "Token has been expired or revoked."}"#));
    let r = compagnie_liee("revoque");
    std::env::set_var(routes::coffre::VARIABLE_GOOGLE_ESSAIS, &base);
    let mut c = routes::coffre::client_drive(&r).unwrap();
    assert!(c.lister(&envois::drive::IdDrive::lire("P").unwrap()).is_err());
    assert_eq!(recu.lock().unwrap().len(), 1);
}

// ------------------------------------------------------------ une boite chez Microsoft

/// La personne accepte dans la fenetre de Microsoft (le test fait le navigateur) ; l'accord se pose au coffre comme le
/// secret de la boite ; l'ouvrir, une semaine apres, le renouvelle (« Replace the old refresh token with this newly acquired
/// refresh token ») ; et un accord que Microsoft ne reconnait plus se dit a la personne.
#[test]
fn une_boite_chez_microsoft_s_autorise_se_renouvelle_et_se_reconnecte() {
    use envois::microsoft::{autoriser, Application};
    const ADRESSE: &str = "compagnie@outlook.fr";
    let (base, recu) = serveur(|q| {
        let corps = String::from_utf8_lossy(&q.corps).into_owned();
        if corps.contains("code=le-code") {
            reponse(200, br#"{"token_type": "Bearer", "access_token": "acces-1", "refresh_token": "garde-1"}"#)
        } else if corps.contains("refresh_token=garde-1") {
            reponse(200, br#"{"token_type": "Bearer", "access_token": "acces-2", "refresh_token": "garde-2"}"#)
        } else {
            reponse(400, br#"{"error": "invalid_grant", "error_description": "AADSTS700082"}"#)
        }
    });
    let base_locale = socle::adresse::Url::lire(&base).unwrap();
    let navigateur = |u: &socle::adresse::Url| {
        let u = u.texte().to_string();
        let valeur = |cle: &str| u.split(['?', '&']).find_map(|kv| kv.strip_prefix(&format!("{}=", cle))).unwrap().to_string();
        assert_eq!((valeur("login_hint"), valeur("client_id")), ("compagnie%40outlook.fr".to_string(), "essai".to_string()));
        let port: u16 = valeur("redirect_uri").strip_prefix("http%3A%2F%2Flocalhost%3A").unwrap().parse().unwrap();
        let etat = valeur("state");
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(format!("GET /?code=le-code&state={} HTTP/1.1\r\nHost: localhost\r\n\r\n", etat).as_bytes()).unwrap();
            let _ = s.read_to_end(&mut Vec::new());
        });
    };
    let accorde = autoriser(&Application::nouvelle("essai", Some(&base_locale)), ADRESSE, std::time::Duration::from_secs(20), &navigateur).unwrap();

    let r = compagnie_liee("microsoft");
    // Pose il y a huit jours.
    let mut coffre = Coffre::du_poste(&r);
    coffre.maintenant = coffre.maintenant.moins_duree(std::time::Duration::from_secs(8 * 86_400)).unwrap();
    let garde = |j: &str| socle::secret::Secret::nouveau(format!("accord-microsoft:{}", j));
    let serveurs = compagnie::boite::serveurs_de_microsoft(ADRESSE).unwrap();
    compagnie::boite::poser_avec_serveurs(&r, ADRESSE, &serveurs, || coffre.poser(compagnie::boite::SERVICE, &garde(accorde.devoiler()), Some(ADRESSE))).unwrap();
    std::env::set_var(compagnie::boite::VARIABLE_MICROSOFT_ESSAIS, &base);
    // L'IMAP de Microsoft reste ferme aux essais (`garde_reseau`) : seul l'echange du jeton est joue ici.
    assert!(!compagnie::boite::verifier(&r).unwrap().ok);
    assert_eq!(compagnie::boite::mot_de_passe(&r).unwrap().devoiler(), garde("garde-2").devoiler());
    let perdu = compagnie::boite::verifier(&r).unwrap();
    assert!(!perdu.ok && perdu.message.contains("la reconnecter"), "{}", perdu.message);
    assert!(recu.lock().unwrap().iter().all(|q| !String::from_utf8_lossy(&q.corps).contains("client_secret")));
}

/// L'application que l'editeur a declaree chez Microsoft est livree : sans son identifiant, aucune boite ne s'y connecte.
#[test]
fn l_application_declaree_chez_microsoft_est_livree() {
    let t = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../logiciel/donnees/messageries-base.json")).unwrap();
    let id = serde_json::from_str::<serde_json::Value>(&t).unwrap()["application_microsoft"].as_str().unwrap().to_string();
    let morceaux: Vec<usize> = id.split('-').map(str::len).collect();
    assert!(morceaux == [8, 4, 4, 4, 12] && id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()), "« {} »", id);
}
