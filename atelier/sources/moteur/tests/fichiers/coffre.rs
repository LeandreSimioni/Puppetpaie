//! Le coffre (`compagnie::coffre`) : poser, relire, oublier un secret, le mot de passe du logiciel qui seul l'ouvre, le
//! coffre d'avant qui se rouvre, le scelle, sur des coffres et des mots de passe inventes, chacun dans son dossier (jamais
//! la vraie cle du poste).

use crate::outils::chemin_unique;
use compagnie::coffre::{deriver, sceller, Coffre, Kdf, CONSULTATION, FICHIER_CLE, FICHIER_CLE_SEANCE};
use socle::secret::Secret;
use socle::json_ascii::dumps;
use socle::paris::Moment;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// L'instant que le test ecrit (`AAAA-MM-JJTHH:MM:SS`, heure de Paris), lu par sa zone.
fn minute(ecrit: &str) -> Moment {
    socle::piece::Zone::lue(ecrit, socle::piece::format::InstantIso).valeur().unwrap()
}

fn dossier() -> PathBuf {
    let d = chemin_unique("coffre");
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Un poste et une compagnie (sa racine), a eux, sans coffre.
fn coffre() -> Coffre {
    let base = dossier();
    std::fs::create_dir_all(base.join("racine/config")).unwrap();
    Coffre { racine: base.join("racine"), dossier_cle: base.join("poste"), maintenant: minute("2026-10-03T14:05:00"), variables: BTreeMap::new() }
}

/// Un coffre ferme par `sesame-123`, que la fenetre tient ouvert.
fn ouvert() -> Coffre {
    let c = coffre();
    c.poser_ouverture(&s("sesame-123"), None).unwrap();
    c.tenir_ouvert(&s("sesame-123")).unwrap();
    c
}

/// Un secret de ces essais.
fn s(t: &str) -> Secret {
    Secret::nouveau(t)
}

/// Le secret de net-entreprises lu en consultation, devoile pour etre compare.
fn lire(c: &Coffre, ouverture: Option<&str>) -> socle::echec::R<Option<String>> {
    let ouverture = ouverture.map(s);
    c.lire("net-entreprises", CONSULTATION, false, ouverture.as_ref()).map(|l| l.map(|x| x.devoiler().to_string()))
}

#[test]
fn un_secret_se_pose_et_se_relit_sans_etre_en_clair() {
    let c = coffre();
    assert!(c.poser("urssaf", &s("UnSecretTresReconnaissable"), None).unwrap_err().phrase.dite().starts_with("Aucun mot de passe du logiciel n'est posé"));
    let c = ouvert();
    c.poser("urssaf", &s("UnSecretTresReconnaissable"), None).unwrap();
    let octets = std::fs::read(c.chemin()).unwrap();
    assert!(!String::from_utf8_lossy(&octets).contains("UnSecretTresReconnaissable"));
    let r = c.lire("urssaf", CONSULTATION, false, None).unwrap();
    assert_eq!(r.as_ref().map(Secret::devoiler), Some("UnSecretTresReconnaissable"));
    assert_eq!(lire(&c, None).unwrap(), None);
    assert!(c.pose("urssaf").unwrap() && !c.pose("courriel").unwrap());
}

#[test]
fn l_etat_ne_rend_jamais_la_valeur() {
    let c = ouvert();
    c.poser("urssaf", &s("MotDePasseTresSecret42"), None).unwrap();
    let etat = serde_json::to_string(&c.services().unwrap()).unwrap();
    assert!(!etat.contains("MotDePasseTresSecret42"));
    assert!(etat.contains("\"pose_le\":\"2026-10-03 14:05\""));
}

#[test]
fn le_mot_de_passe_du_logiciel_ouvre_l_enveloppe_et_rien_d_autre() {
    let c = coffre();
    assert!(!c.ouverture_exigee().unwrap());
    assert!(!c.verifier_ouverture(&s("sesame-123")).unwrap());
    c.poser_ouverture(&s("sesame-123"), None).unwrap();
    assert!(c.ouverture_exigee().unwrap());
    assert!(c.verifier_ouverture(&s("sesame-123")).unwrap());
    assert!(!c.verifier_ouverture(&s("sesame-123 ")).unwrap());
    assert!(!c.verifier_ouverture(&s("")).unwrap());
    assert!(!String::from_utf8_lossy(&std::fs::read(c.chemin()).unwrap()).contains("sesame-123"));
    assert!(c.poser_ouverture(&s("12345"), None).unwrap_err().phrase.dite().starts_with("Mot de passe du logiciel trop court : 6 caracteres"));
    // Un coffre vide : retirer le mot de passe l'efface ; un coffre qui garde un secret ne se retire pas.
    assert!(c.oublier_ouverture(Some(&s("sesame-123"))).unwrap());
    assert!(!c.ouverture_exigee().unwrap() && !c.chemin().exists());
    let c = ouvert();
    c.poser("urssaf", &s("unvraimotdepasse"), None).unwrap();
    assert!(c.oublier_ouverture(None).unwrap_err().phrase.dite().contains("il se change, il ne se retire pas"));
    assert!(c.ouverture_exigee().unwrap());
}

#[test]
fn seul_le_mot_de_passe_du_logiciel_ouvre_le_coffre() {
    let c = ouvert();
    c.poser("net-entreprises", &s("unvraimotdepasse"), None).unwrap();
    assert_eq!(lire(&c, None).unwrap().as_deref(), Some("unvraimotdepasse"));
    // Rien sur le disque n'ouvre le coffre : aucune cle du poste ne s'est posee, aucune enveloppe ne l'attend.
    assert!(!c.dossier_cle.join(FICHIER_CLE).exists());
    assert!(!std::fs::read_to_string(c.chemin()).unwrap().contains("\"poste\""));
    // La fenetre lache le coffre : il est ferme.
    c.lacher_ouvert().unwrap();
    assert!(lire(&c, None).unwrap_err().phrase.dite().starts_with("Le coffre est fermé"));
    assert!(lire(&c, Some("faux-faux")).unwrap_err().phrase.dite().contains("ne l'ouvre pas"));
    assert_eq!(lire(&c, Some("sesame-123")).unwrap().as_deref(), Some("unvraimotdepasse"));
    // Le jeton de Google se scelle par lui, et ne se relit qu'avec lui.
    assert!(c.proteger(b"jeton", "essai").unwrap_err().phrase.dite().starts_with("Le coffre est fermé"));
    c.tenir_ouvert(&s("sesame-123")).unwrap();
    let scelle = c.proteger(b"jeton", "essai").unwrap();
    c.lacher_ouvert().unwrap();
    assert!(c.deproteger(&scelle, "essai").is_err());
    c.tenir_ouvert(&s("sesame-123")).unwrap();
    assert_eq!(c.deproteger(&scelle, "essai").unwrap().clair, b"jeton");
    assert!(c.tenir_ouvert(&s("faux-faux")).unwrap_err().phrase.dite().starts_with("Mot de passe refusé"));
}

/// UN COFFRE D'AVANT : sa cle maitresse scellee par l'ancienne cle du poste et par le mot de passe, son jeton de Google
/// scelle par l'ancienne cle. Il s'ouvre encore ; tenu ouvert par le mot de passe, il se recrit sans l'ancienne
/// enveloppe, et le jeton se rescelle par le coffre.
#[test]
fn un_coffre_d_avant_se_rouvre_puis_ne_s_ouvre_plus_que_par_le_mot_de_passe() {
    let c = coffre();
    let ancienne = [7u8; 32];
    std::fs::create_dir_all(&c.dossier_cle).unwrap();
    std::fs::write(c.dossier_cle.join(FICHIER_CLE), ancienne).unwrap();
    let kdf = Kdf { algo: "scrypt".into(), n: 32768, r: 8, p: 1, sel: socle::base64::ecrire(&[3u8; 16]) };
    let maitresse = [9u8; 32];
    let poste = sceller(&ancienne, &maitresse, b"puppetpaie/enveloppe/poste").unwrap();
    let motdepasse = sceller(&deriver(&s("sesame-123"), &kdf).unwrap(), &maitresse, b"puppetpaie/enveloppe/motdepasse").unwrap();
    let ecrit = json!({
        "version": 2,
        "kdf": {"algo": kdf.algo, "n": kdf.n, "r": kdf.r, "p": kdf.p, "sel": kdf.sel},
        "enveloppes": {"poste": socle::base64::ecrire(&poste), "motdepasse": socle::base64::ecrire(&motdepasse)},
        "fiches": {},
        "logiciel_pose_le": "2026-09-20 10:00"
    });
    std::fs::write(c.chemin(), dumps(&ecrit, Some(2), false, true)).unwrap();
    let jeton = sceller(&ancienne, b"jeton", b"essai").unwrap();
    // Il s'ouvre par l'ancienne cle, comme avant ; le jeton se relit, et revient rescelle par le coffre.
    assert!(c.ouvre_a_ce_poste().unwrap());
    let relu = c.deproteger(&jeton, "essai").unwrap();
    assert_eq!(relu.clair, b"jeton");
    let rescelle = relu.rescelle.unwrap();
    // A l'ouverture de la compagnie, le mot de passe le tient ouvert et le recrit sans l'ancienne enveloppe.
    c.tenir_ouvert(&s("sesame-123")).unwrap();
    assert!(!std::fs::read_to_string(c.chemin()).unwrap().contains("\"poste\""));
    assert!(!c.ouvre_a_ce_poste().unwrap());
    c.poser("net-entreprises", &s("unvraimotdepasse"), None).unwrap();
    let lu = c.deproteger(&rescelle, "essai").unwrap();
    assert!(lu.clair == b"jeton" && lu.rescelle.is_none());
    c.lacher_ouvert().unwrap();
    assert!(lire(&c, None).unwrap_err().phrase.dite().starts_with("Le coffre est fermé"));
    assert!(c.deproteger(&rescelle, "essai").is_err());
    assert_eq!(lire(&c, Some("sesame-123")).unwrap().as_deref(), Some("unvraimotdepasse"));
    // Le poste garde sur le Drive l'identite que l'ancienne cle lui donnait.
    let empreinte = c.empreinte_du_poste().unwrap();
    std::fs::remove_file(c.dossier_cle.join(FICHIER_CLE)).unwrap();
    assert_eq!(c.empreinte_du_poste().unwrap(), empreinte);
}

#[test]
fn un_fichier_altere_ou_d_une_autre_version_est_refuse() {
    let c = ouvert();
    c.poser("net-entreprises", &s("unvraimotdepasse"), None).unwrap();
    let bon = std::fs::read_to_string(c.chemin()).unwrap();
    let mut v: Value = serde_json::from_str(&bon).unwrap();
    let t = v["secrets"].as_str().unwrap().to_string();
    v["secrets"] = json!(format!("{}{}", if t.starts_with('A') { "B" } else { "A" }, &t[1..]));
    std::fs::write(c.chemin(), dumps(&v, Some(2), false, true)).unwrap();
    assert!(lire(&c, None).unwrap_err().phrase.dite().starts_with("Le scelle refuse"));
    for contenu in ["", "{}", "[]", "pas du json", "{\"version\": 1}"] {
        std::fs::write(c.chemin(), contenu).unwrap();
        let e = lire(&c, None).unwrap_err();
        assert!(e.phrase.dite().contains("n'est pas au format de cette version"), "{:?}", contenu);
        assert!(!c.ouverture_exigee().unwrap());
        assert!(c.services().unwrap().iter().all(|s| !s.pose));
    }
}

#[test]
fn scrypt_est_celui_de_la_rfc_7914_et_refuse_les_parametres_d_un_fichier_piege() {
    let kdf = |algo: &str, n: u64, r: u64, p: u64, sel: &str| Kdf { algo: algo.into(), n, r, p, sel: sel.into() };
    let cle = deriver(&s("password"), &kdf("scrypt", 1024, 8, 16, "TmFDbA==")).unwrap();
    assert_eq!(cle.iter().map(|b| format!("{:02x}", b)).collect::<String>(), "fdbabe1c9d3472007856e7190d01e9fe7c6ad7cbc8237830e77376634b373162");
    // n qui n'est pas une puissance de 2, r nul, une memoire demesuree
    for (n, r, p) in [(3, 8, 1), (2, 0, 1), (131072, 8, 1)] {
        assert!(deriver(&s("x"), &kdf("scrypt", n, r, p, "AAAA")).is_err(), "n={} r={} p={}", n, r, p);
    }
    assert!(deriver(&s("x"), &kdf("argon2", 1024, 8, 1, "AAAA")).unwrap_err().phrase.dite().contains("argon2"), "le refus nomme l'algorithme");
}

#[test]
fn l_ouverture_gardee_vaut_pour_son_coffre_et_expire() {
    let c = coffre();
    c.poser_ouverture(&s("sesame-123"), None).unwrap();
    let fin = minute("2026-10-04T02:05:00");
    assert!(c.garder_ouverture(&s("faux-faux"), fin).unwrap_err().phrase.dite().starts_with("Mot de passe du logiciel refuse"));
    assert!(c.ouverture_gardee().unwrap().is_none());
    c.garder_ouverture(&s("sesame-123"), fin).unwrap();
    assert!(!String::from_utf8_lossy(&std::fs::read(c.chemin_gardee().unwrap()).unwrap()).contains("sesame-123"));
    assert_eq!(c.ouverture_gardee().unwrap().as_ref().map(Secret::devoiler), Some("sesame-123"));
    assert_eq!(c.fin_ouverture_gardee().unwrap(), Some(fin));
    // la seance ouvre le coffre
    c.poser("urssaf", &s("unvraimotdepasse"), None).unwrap();
    // un autre coffre, meme poste : rien
    let autre = Coffre { racine: dossier().join("autre"), dossier_cle: c.dossier_cle.clone(), maintenant: c.maintenant.clone(), variables: BTreeMap::new() };
    assert!(autre.ouverture_gardee().unwrap().is_none());
    assert!(c.chemin_gardee().unwrap().exists());
    // expiree : elle s'efface
    let tard = Coffre { racine: c.racine.clone(), dossier_cle: c.dossier_cle.clone(), maintenant: minute("2026-10-04T02:06:00"), variables: BTreeMap::new() };
    assert_eq!(tard.fin_ouverture_gardee().unwrap(), None);
    assert!(tard.ouverture_gardee().unwrap().is_none());
    assert!(!c.chemin_gardee().unwrap().exists());
}

/// Reste 158 : deux commandes qui posent la cle des seances en meme temps (deux tests, ou l'interface et la ligne de
/// commande au premier lancement) ne se font pas echouer l'une l'autre sur « File exists », et ne scellent pas avec
/// deux cles differentes : la seconde lit celle que la premiere a posee.
#[test]
fn la_cle_des_seances_posee_par_plusieurs_a_la_fois_est_une_seule() {
    let poste = dossier().join("poste");
    let n = 8;
    let barriere = std::sync::Arc::new(std::sync::Barrier::new(n));
    let fils: Vec<_> = (0..n)
        .map(|_| {
            let (poste, b) = (poste.clone(), barriere.clone());
            std::thread::spawn(move || {
                let racine = dossier().join("racine");
                std::fs::create_dir_all(racine.join("config")).unwrap();
                let k = Coffre { racine, dossier_cle: poste, maintenant: minute("2026-10-03T14:05:00"), variables: BTreeMap::new() };
                k.poser_ouverture(&s("sesame-123"), None).unwrap();
                b.wait();
                k.garder_ouverture(&s("sesame-123"), minute("2026-10-04T02:05:00")).map_err(|e| format!("{:?}", e))?;
                Ok::<Coffre, String>(k)
            })
        })
        .collect();
    for (i, f) in fils.into_iter().enumerate() {
        let k = f.join().unwrap().unwrap_or_else(|e| panic!("fil {} : {}", i, e));
        assert_eq!(k.ouverture_gardee().unwrap().as_ref().map(Secret::devoiler), Some("sesame-123"), "fil {}", i);
    }
    assert_eq!(std::fs::read(poste.join(FICHIER_CLE_SEANCE)).unwrap().len(), 32);
}
