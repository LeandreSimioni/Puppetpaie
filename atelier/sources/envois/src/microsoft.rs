//! LA BOITE COURRIEL CHEZ MICROSOFT (Outlook.com, Microsoft 365) : elle ne s'ouvre pas par un mot de passe mais par un jeton
//! (« Outlook.com nécessite l'utilisation de Modern Auth / OAuth2 »,
//! `atelier/reference/sources/messageries/microsoft-outlook-com-pop-imap-smtp-20261214.txt`). La personne accepte une fois
//! dans la fenetre de Microsoft (`autorisation`) ; le jeton de rafraichissement obtenu se garde au coffre, a la place du mot
//! de passe de la boite (`compagnie::boite`), et chaque ouverture de la boite l'echange contre un jeton d'acces d'une heure
//! environ (`jeton`), que l'IMAP et le SMTP recoivent (`courriel::Identification::Jeton`).
//!
//! Les adresses, les parametres et les erreurs sont ceux de `microsoft-code-d-autorisation-oauth2-20261226.txt` ; les
//! permissions, ceux de `microsoft-imap-smtp-oauth2-20261226.txt` (meme dossier). L'application est « de bureau » : elle n'a
//! pas de secret (« Don't use the application secret in a native app »), son identifiant est public. Une phrase d'erreur ne
//! cite jamais un jeton ni un code.

use serde::Deserialize;

use socle::adresse::Url;
use socle::echec::{Classe, Echec, R};
use socle::secret::Secret;

use crate::autorisation::{attendre_le_code, DemandeDAutorisation, ReponseJeton};
use crate::courriel::{autorisation_perdue, injoignable_chez, RefusDeLaBoite, Serveurs};
use crate::transport::{encoder, envoyer, panne_dite, CeQuOnFaisait, Panne, Requete};

/// Les serveurs d'une boite chez Microsoft, personnelle ou d'une organisation (`chez_microsoft`) :
/// `microsoft-outlook-com-pop-imap-smtp-20261214.txt` et `microsoft-365-imap-smtp-20261226.txt`.
const IMAP: &str = "outlook.office365.com";
const SMTP: [&str; 2] = ["smtp-mail.outlook.com", "smtp.office365.com"];

/// « common » : les comptes personnels comme ceux d'une organisation.
const FENETRE: Url = Url::du_moteur("https://login.microsoftonline.com/common/oauth2/v2.0/authorize");
const JETONS: Url = Url::du_moteur("https://login.microsoftonline.com/common/oauth2/v2.0/token");

/// Lire la boite, envoyer par elle, et garder l'accord (`offline_access` : sans lui, pas de jeton de rafraichissement).
const PERMISSIONS: &str = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send offline_access";

const DELAI: std::time::Duration = std::time::Duration::from_secs(60);

/// Ces serveurs sont-ils tous deux ceux de Microsoft ? Son jeton ne part que vers eux.
pub fn chez_microsoft(serveurs: &Serveurs) -> bool {
    serveurs.imap.trim().eq_ignore_ascii_case(IMAP) && SMTP.iter().any(|s| serveurs.smtp.trim().eq_ignore_ascii_case(s))
}

/// L'APPLICATION DECLAREE CHEZ MICROSOFT, telle qu'on l'appelle : son identifiant, et l'adresse des jetons (celle de
/// Microsoft, ou celle d'un serveur local).
#[derive(Debug, Clone)]
pub struct Application {
    pub client_id: String,
    pub jetons: Url,
}

impl Application {
    /// L'application, chez Microsoft, ou chez un faux Microsoft local qui repond a `base`.
    pub fn nouvelle(client_id: &str, base: Option<&Url>) -> Application {
        Application {
            client_id: client_id.to_string(),
            jetons: match base {
                Some(b) => b.joindre("/token"),
                None => JETONS,
            },
        }
    }
}

/// L'ERREUR DE L'ADRESSE DES JETONS (`{"error": "invalid_grant", …}`). Une reponse de Microsoft : les autres cles sont
/// ignorees a la porte.
#[derive(Debug, Deserialize)]
struct ErreurDeMicrosoft {
    error: String,
}
impl socle::forme::ReponseDUnTiers for ErreurDeMicrosoft {}

/// L'ACCORD DE LA PERSONNE : ouvre la fenetre de Microsoft sur l'adresse `boite` (`dire_url` recoit son URL), attend, et rend
/// le jeton de rafraichissement, que l'appelant scelle. L'adresse de retour est `http://localhost`, dont Microsoft ignore le
/// port (« the port component […] is ignored for the purposes of matching a localhost redirect URI »,
/// `microsoft-adresses-de-retour-20261226.txt`).
pub fn autoriser(application: &Application, boite: &str, delai: std::time::Duration, dire_url: &dyn Fn(&Url)) -> R<Secret> {
    let demande = DemandeDAutorisation {
        qui: "Microsoft",
        fenetre: FENETRE,
        parametres: vec![("client_id", application.client_id.clone()), ("scope", PERMISSIONS.to_string()), ("response_mode", "query".to_string()), ("login_hint", boite.to_string())],
        redirection: |port| format!("http://localhost:{}", port),
        delai,
    };
    let recu = attendre_le_code(&demande, dire_url)?;
    let rendu = demander(
        application,
        CeQuOnFaisait::LierMicrosoft,
        vec![("grant_type", "authorization_code".to_string()), ("code", recu.code), ("code_verifier", recu.verificateur), ("redirect_uri", recu.redirection)],
    )
    .map_err(|r| r.echec.reformuler(|m| format!("{} Aucune autorisation enregistrée.", m)).reclasser(Classe::Refuse))?;
    match rendu.rafraichissement {
        Some(r) => Ok(r),
        None => Err(socle::echec::erreur(Classe::Refuse, socle::mots!("Microsoft n'a pas rendu de quoi rouvrir la boîte plus tard : aucune autorisation enregistrée. Recommencer."))),
    }
}

/// LE JETON D'ACCES D'UNE BOITE, et le jeton de rafraichissement neuf que Microsoft rend avec lui : il remplace l'ancien
/// (« Replace the old refresh token with this newly acquired refresh token »), qui s'eteint en 90 jours
/// (`microsoft-jetons-de-rafraichissement-20261226.txt`).
#[derive(Debug)]
pub struct Jetons {
    pub acces: Secret,
    pub rafraichissement: Option<Secret>,
}

/// Echange le jeton de rafraichissement garde au coffre contre un jeton d'acces.
pub fn jeton(application: &Application, rafraichissement: &Secret) -> Result<Jetons, RefusDeLaBoite> {
    demander(application, CeQuOnFaisait::OuvrirLaBoite, vec![("grant_type", "refresh_token".to_string()), ("refresh_token", rafraichissement.devoiler().to_string())])
}

/// Une demande a l'adresse des jetons.
fn demander(application: &Application, faisait: CeQuOnFaisait, champs: Vec<(&'static str, String)>) -> Result<Jetons, RefusDeLaBoite> {
    let mut tous = vec![("client_id", application.client_id.clone()), ("scope", PERMISSIONS.to_string())];
    tous.extend(champs);
    let corps = encoder(&tous);
    let requete = Requete { donnees: Some(corps.as_bytes()), content_type: Some("application/x-www-form-urlencoded"), post: true, ..Requete::get(&application.jetons, DELAI) };
    let brut = match envoyer(&requete) {
        Ok((brut, _)) => brut,
        Err(panne) => return Err(refus_des_jetons(faisait, &application.jetons, panne)),
    };
    let phrase = "Microsoft a rendu une réponse que le logiciel ne lit pas : nouvel essai plus tard.";
    let texte = String::from_utf8(brut).map_err(|_| socle::echec::erreur(Classe::Courriel, phrase))?;
    let lue: ReponseJeton = socle::forme::lire_reponse_tiers(&texte, phrase).map_err(|e: Echec| e.reclasser(Classe::Courriel))?;
    let non_vide = |t: Option<Secret>| t.filter(|s| !s.devoiler().is_empty());
    match non_vide(lue.access_token) {
        Some(acces) => Ok(Jetons { acces, rafraichissement: non_vide(lue.refresh_token) }),
        None => Err(socle::echec::erreur(Classe::Courriel, phrase).into()),
    }
}

/// Un refus de l'adresse des jetons. `invalid_grant`, `interaction_required` et `consent_required` (« Error codes for token
/// endpoint errors ») demandent l'accord de la personne de nouveau, quand c'est la boite qu'on ouvrait ; tout le reste se dit
/// comme la panne d'un tiers. Microsoft hors de portee, en panne ou qui demande d'attendre (5xx, 429) : la boite est injoignable.
fn refus_des_jetons(faisait: CeQuOnFaisait, adresse: &Url, panne: Panne) -> RefusDeLaBoite {
    let panne = match panne {
        Panne::Statut { code, corps: Ok(corps) } => {
            let corps = match crate::transport::en_clair(corps) {
                Ok(c) => c,
                Err(illisible) => return panne_dite(faisait, Classe::Courriel, adresse, illisible).echec.into(),
            };
            let detail = format!("HTTP {} : {}", code.as_str(), crate::transport::debut_lisible(&corps, 800));
            if let Ok(e) = socle::forme::lire_reponse_tiers::<ErreurDeMicrosoft>(&String::from_utf8_lossy(&corps), &detail) {
                if faisait == CeQuOnFaisait::OuvrirLaBoite && ["invalid_grant", "interaction_required", "consent_required"].contains(&e.error.as_str()) {
                    return autorisation_perdue(detail);
                }
            }
            Panne::Statut { code, corps: Ok(corps) }
        }
        autre => autre,
    };
    let hors_ligne = match &panne {
        Panne::Reseau(_) => true,
        Panne::Statut { code, .. } => code.is_server_error() || *code == ureq::http::StatusCode::TOO_MANY_REQUESTS,
        Panne::Brute(_) => false,
    };
    let dite = panne_dite(faisait, Classe::Courriel, adresse, panne).echec;
    if hors_ligne { injoignable_chez(dite) } else { dite.into() }
}
