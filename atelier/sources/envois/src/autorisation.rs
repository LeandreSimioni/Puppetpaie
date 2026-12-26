//! L'AUTORISATION PAR LE NAVIGATEUR (OAuth 2.0, « application de bureau », avec PKCE), la meme pour tout tiers qui la
//! demande : le compte Google de la sauvegarde (`google_autorisation`), la boite courriel chez Microsoft (`microsoft`).
//!
//! Le moteur ecoute sur `127.0.0.1`, port tire au hasard, dit l'URL de la fenetre de consentement et attend que le tiers y
//! renvoie le code. **Il n'ouvre aucun navigateur** : l'appelant s'en charge (`dire_url`).
//!
//! - Le verificateur PKCE (64 octets aleatoires du systeme, base64 URL), le `state` (24 octets) ne sont ecrits nulle part et ne
//!   sortent pas : seuls le defi (SHA-256 du verificateur) et le `state` figurent dans l'URL.
//! - L'attente est un fil + `mpsc::recv_timeout` : jamais de `sleep`.
//!
//! Le texte de l'erreur renvoyee par le tiers est echappe dans la page de retour (sinon : HTML injecte, au prix d'un `state`
//! valide). L'abandon par Ctrl-C arrete le processus : rien n'est ecrit.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use sha2::{Digest, Sha256};

use socle::adresse::Url;
use socle::echec::{Classe, Echec};

use crate::transport::encoder;

/// Combien de temps on attend que la personne accepte.
pub const DELAI_AUTORISATION: Duration = Duration::from_secs(300);

/// CE QU'UN TIERS REND A UNE DEMANDE DE JETON (Google, Microsoft) : le jeton d'acces, et pour un premier code d'autorisation le
/// jeton de rafraichissement et les permissions accordees. La reponse d'un tiers : les autres cles qu'il ecrit sont
/// ignorees a la porte (`socle::forme::lire_reponse_tiers`).
#[derive(Debug, serde::Deserialize)]
pub struct ReponseJeton {
    pub access_token: Option<socle::secret::Secret>,
    pub refresh_token: Option<socle::secret::Secret>,
    pub scope: Option<String>,
}
impl socle::forme::ReponseDUnTiers for ReponseJeton {}

/// CE QU'UN TIERS DEMANDE POUR AUTORISER LE LOGICIEL : son nom, l'adresse de sa fenetre de consentement, ses parametres
/// (l'application, les permissions), l'adresse de retour qu'il accepte pour un port donne, et l'attente.
pub struct DemandeDAutorisation {
    pub qui: &'static str,
    pub fenetre: Url,
    pub parametres: Vec<(&'static str, String)>,
    pub redirection: fn(u16) -> String,
    pub delai: Duration,
}

/// CE QUE LA PERSONNE A ACCEPTE : le code que le tiers a rendu, avec le verificateur et l'adresse de retour qu'il exige pour
/// l'echanger contre un jeton.
pub struct CodeRecu {
    pub code: String,
    pub verificateur: String,
    pub redirection: String,
}

/// La page que le navigateur montre une fois la reponse arrivee.
fn page_retour(titre: &str, couleur: &str, texte: &str) -> String {
    format!(
        "<!doctype html><html lang=\"fr\"><meta charset=\"utf-8\">\n<title>{t}</title>\n<style>body{{font:16px/1.6 system-ui,\"Segoe UI\",sans-serif;background:#14141a;\ncolor:#e8e8ec;display:grid;place-items:center;height:100vh;margin:0;text-align:center}}\nh1{{font-size:20px;color:{c};margin:0 0 8px}}p{{color:#9a9aa8;margin:0}}</style>\n<div><h1>{t}</h1><p>{x}</p></div></html>",
        t = titre,
        c = couleur,
        x = texte
    )
}

fn echapper(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#x27;")
}

#[track_caller]
pub(crate) fn refus(message: impl Into<String>) -> Echec {
    socle::echec::erreur(Classe::Refuse, message)
}

/// `n` octets du systeme, base64 URL sans `=`.
fn aleatoire_url(n: usize) -> Result<String, Echec> {
    let mut o = vec![0u8; n];
    getrandom::fill(&mut o).map_err(|e| refus(socle::mots!("Le système ne donne pas d'aléas : {}.", e)))?;
    Ok(base64_url(&o))
}

fn base64_url(o: &[u8]) -> String {
    socle::base64::ecrire(o).replace('+', "-").replace('/', "_").trim_end_matches('=').to_string()
}

fn egaux(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// `%XX` et `+`, les valeurs vides ecartees.
fn decoder(t: &str) -> String {
    let b = t.as_bytes();
    let mut sortie = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => sortie.push(b' '),
            b'%' => {
                let hexa = |o: Option<&u8>| o.and_then(|c| (*c as char).to_digit(16));
                match (hexa(b.get(i + 1)), hexa(b.get(i + 2))) {
                    (Some(h), Some(l)) => {
                        sortie.push((h * 16 + l) as u8);
                        i += 2;
                    }
                    // Un `%` que deux chiffres hexadecimaux ne suivent pas reste tel quel.
                    _ => sortie.push(b'%'),
                }
            }
            c => sortie.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&sortie).into_owned()
}

/// La premiere valeur non vide de `cle` dans la requete, s'il y en a une.
fn premiere_valeur(requete: &str, cle: &str) -> Option<String> {
    requete.split('&').filter_map(|p| p.split_once('=')).find(|(k, v)| decoder(k) == cle && !v.is_empty()).map(|(_, v)| decoder(v))
}

/// Ce que le tiers a renvoye a l'adresse locale : le code d'autorisation, ou l'erreur.
struct Retour {
    code: Option<String>,
    erreur: Option<String>,
}

/// Ce que dit une connexion a l'adresse locale.
enum Connexion {
    /// La reponse du tiers : le `state` est le bon.
    DuTiers(Retour),
    /// Une autre demande (un `state` faux, une autre methode), deja repondue : on continue d'attendre.
    Autre,
    /// Le navigateur a ouvert la connexion d'avance et n'y a rien dit, ou l'a refermee : on continue d'attendre.
    Muette,
}

/// Le navigateur a refermé, ou n'a rien dit dans le délai : ce n'est pas une panne, la connexion se tait.
fn muette(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted | std::io::ErrorKind::BrokenPipe
    )
}

/// Un refus dont ce que le systeme a dit (`detail`) va a part : la phrase reste en mots.
#[track_caller]
fn refus_detaille(phrase: &str, detail: impl std::fmt::Display) -> Echec {
    Echec { a_part: Some(socle::echec::Lieu { detail: Some(detail.to_string()), ..socle::echec::Lieu::default() }.into()), ..refus(phrase) }
}

fn panne_locale(e: std::io::Error) -> Echec {
    refus_detaille("L'adresse locale où l'autorisation revient est en panne : aucune autorisation enregistrée. Recommencer.", e)
}

/// Ecrit `octets` au navigateur ; un navigateur parti (connexion refermee) n'attend plus rien : rien a lui dire.
fn ecrire_au_navigateur(flux: &mut TcpStream, octets: &[u8]) -> Result<(), Echec> {
    match flux.write_all(octets) {
        Ok(()) => Ok(()),
        Err(e) if muette(&e) => Ok(()),
        Err(e) => Err(panne_locale(e)),
    }
}

/// Sert une connexion. Un `state` faux : 403. Une autre methode que GET : 501, comme `BaseHTTPRequestHandler`.
fn servir(flux: &mut TcpStream, etat: &str) -> Result<Connexion, Echec> {
    flux.set_read_timeout(Some(Duration::from_secs(5))).map_err(panne_locale)?;
    let mut tampon = [0u8; 8192];
    let mut lu = 0;
    while lu < tampon.len() {
        match flux.read(&mut tampon[lu..]) {
            Ok(0) => break,
            Err(e) if muette(&e) => return Ok(Connexion::Muette),
            Err(e) => return Err(panne_locale(e)),
            Ok(n) => {
                lu += n;
                if tampon[..lu].windows(2).any(|w| w == b"\r\n") {
                    break;
                }
            }
        }
    }
    let texte = String::from_utf8_lossy(&tampon[..lu]).into_owned();
    let repondre_vide = |flux: &mut TcpStream, statut: &str| -> Result<Connexion, Echec> {
        ecrire_au_navigateur(flux, format!("HTTP/1.1 {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", statut).as_bytes())?;
        Ok(Connexion::Autre)
    };
    // La ligne de la demande : `GET <cible> HTTP/1.1`. Toute autre methode, ou une ligne qui n'en est pas une : 501.
    let Some(cible) = texte.lines().next().and_then(|l| l.strip_prefix("GET ")).and_then(|r| r.split(' ').next()) else {
        return repondre_vide(flux, "501 Not Implemented");
    };
    // Sans requete, pas de `state` : 403.
    let Some((_, requete)) = cible.split_once('?') else {
        return repondre_vide(flux, "403 Forbidden");
    };
    let requete = match requete.split_once('#') {
        Some((avant, _)) => avant,
        None => requete,
    };
    if !premiere_valeur(requete, "state").is_some_and(|s| egaux(&s, etat)) {
        return repondre_vide(flux, "403 Forbidden");
    }
    let retour = Retour { code: premiere_valeur(requete, "code"), erreur: premiere_valeur(requete, "error") };
    let page = match &retour.erreur {
        None => page_retour("C'est bon.", "#4f9f6f", "Tu peux fermer cette fenêtre et revenir à PuppetPaie."),
        Some(e) => page_retour("Autorisation refusée", "#d05353", &echapper(e)),
    };
    let corps = page.into_bytes();
    let entete = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corps.len());
    ecrire_au_navigateur(flux, entete.as_bytes())?;
    ecrire_au_navigateur(flux, &corps)?;
    Ok(Connexion::DuTiers(retour))
}

/// OUVRE L'AUTORISATION `demande` ET ATTEND LE CODE. `dire_url` recoit l'URL de la fenetre de consentement (la personne
/// l'ouvre). Rien n'est ecrit.
pub fn attendre_le_code(demande: &DemandeDAutorisation, dire_url: &dyn Fn(&Url)) -> Result<CodeRecu, Echec> {
    let qui = demande.qui;
    let verificateur = aleatoire_url(64)?;
    let defi = base64_url(&Sha256::digest(verificateur.as_bytes()));
    let etat = aleatoire_url(24)?;

    let ecouteur = TcpListener::bind("127.0.0.1:0").map_err(panne_locale)?;
    let adresse = ecouteur.local_addr().map_err(panne_locale)?;
    let redirection = (demande.redirection)(adresse.port());
    let mut parametres = demande.parametres.clone();
    parametres.extend([
        ("redirect_uri", redirection.clone()),
        ("response_type", "code".into()),
        ("code_challenge", defi),
        ("code_challenge_method", "S256".into()),
        ("state", etat.clone()),
    ]);
    let url = demande.fenetre.joindre(&format!("?{}", encoder(&parametres)));

    let (tx, rx) = mpsc::channel::<Result<Retour, Echec>>();
    let fini = Arc::new(AtomicBool::new(false));
    let fil_fini = Arc::clone(&fini);
    let fil_etat = etat.clone();
    // Le fil rend ce qu'il a lu, ou sa panne ; `rx` vit jusqu'a ce qu'on l'ait rejoint, donc l'envoi trouve preneur.
    let fil = std::thread::Builder::new().spawn(move || -> Result<(), Echec> {
        let attente = || -> Result<Option<Retour>, Echec> {
            for flux in ecouteur.incoming() {
                if fil_fini.load(Ordering::SeqCst) {
                    return Ok(None);
                }
                let mut flux = flux.map_err(panne_locale)?;
                match servir(&mut flux, &fil_etat)? {
                    Connexion::DuTiers(r) => return Ok(Some(r)),
                    Connexion::Autre | Connexion::Muette => {}
                }
            }
            Ok(None)
        };
        let envoi = match attente() {
            Ok(None) => return Ok(()),
            Ok(Some(r)) => tx.send(Ok(r)),
            Err(e) => tx.send(Err(e)),
        };
        envoi.map_err(|e| refus_detaille("La réponse du navigateur ne s'est pas transmise au logiciel : aucune autorisation enregistrée. Recommencer.", e))
    });
    let fil = fil.map_err(|e| refus_detaille(&format!("L'attente de la réponse de {} ne démarre pas : aucune autorisation enregistrée.", qui), e))?;
    let rejoindre = |fil: std::thread::JoinHandle<Result<(), Echec>>| -> Result<(), Echec> {
        match fil.join() {
            Ok(r) => r,
            Err(panique) => {
                let pourquoi = match (panique.downcast_ref::<&str>(), panique.downcast_ref::<String>()) {
                    (Some(s), _) => s.to_string(),
                    (None, Some(s)) => s.clone(),
                    (None, None) => "sans message".to_string(),
                };
                Err(refus_detaille(&format!("L'attente de la réponse de {} s'est arrêtée net : aucune autorisation enregistrée. Recommencer.", qui), pourquoi))
            }
        }
    };
    dire_url(&url);

    // L'attente de la personne, hors de la marche (`socle::marche`).
    let recu = match socle::marche::dehors(|| rx.recv_timeout(demande.delai)) {
        Ok(r) => {
            rejoindre(fil)?;
            r?
        }
        // Le delai passe (ou le fil s'est arrete sans reponse) : la personne n'a pas accepte.
        Err(attente) => {
            if let mpsc::RecvTimeoutError::Timeout = attente {
                // Reveille le fil, qui attend une connexion, pour qu'il rende le port.
                fini.store(true, Ordering::SeqCst);
                disque::garde_reseau::vers_cette_machine(adresse.port(), None).map_err(panne_locale)?;
            }
            rejoindre(fil)?;
            return Err(refus(socle::mots!(
                "Aucune réponse de {} en {} minutes : aucune autorisation enregistrée. Recommencer, et accepter dans la fenêtre du navigateur.",
                qui,
                socle::temps::ecrit::minutes_entieres_dites(demande.delai.max(Duration::from_secs(60)))
            )));
        }
    };
    if let Some(e) = recu.erreur {
        return Err(refus_detaille(&format!("{} n'a pas donné l'autorisation : aucune autorisation enregistrée. Recommencer, et accepter dans la fenêtre du navigateur.", qui), format!("error={}", e)));
    }
    let Some(code) = recu.code else {
        return Err(refus(socle::mots!("{} n'a renvoyé aucun code d'autorisation : aucune autorisation enregistrée. Recommencer.", qui)));
    };

    Ok(CodeRecu { code, verificateur, redirection })
}
