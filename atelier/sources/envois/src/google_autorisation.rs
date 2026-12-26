//! L'autorisation du compte Google de la sauvegarde : la fenetre de consentement (`autorisation`), puis le code echange contre
//! les jetons, et l'adresse du compte.
//!
//! Le jeton de rafraichissement va du corps de la reponse de Google a l'appelant (`JetonGoogle`), qui le scelle
//! (`routes::coffre::sceller_le_jeton`) sans passer par une sortie, un journal ni un message d'erreur ; le secret de
//! l'application ne sert que dans le corps du POST. Une phrase d'erreur ne cite jamais un jeton ni un code. Une reponse sans
//! `access_token`, un corps illisible, une adresse de compte vide donnent une phrase et rien n'est ecrit.

use std::time::Duration;

use socle::echec::{Classe, Echec};
use socle::adresse::Url;
use crate::autorisation::{attendre_le_code, refus, DemandeDAutorisation, ReponseJeton};
use crate::google::{lue, panne_de_google, Application, DELAI, JETONS, PERMISSIONS};
use crate::transport::{encoder, envoyer, CeQuOnFaisait, Requete};

/// CE QUE GOOGLE DIT DU COMPTE (`userinfo`) : son adresse. Une reponse de Google : les autres cles qu'il ecrit sont
/// ignorees a la porte (`socle::forme::lire_reponse_tiers`).
#[derive(Debug, serde::Deserialize)]
struct ReponseCompte {
    email: Option<String>,
}
impl socle::forme::ReponseDUnTiers for ReponseCompte {}

const AUTORISATION: Url = Url::du_moteur("https://accounts.google.com/o/oauth2/v2/auth");
const USERINFO: Url = Url::du_moteur("https://www.googleapis.com/oauth2/v3/userinfo");

/// Les deux adresses que l'autorisation appelle : les jetons et l'adresse du compte. Les vraies par defaut ; l'appelant
/// peut pointer sur un serveur local (`de_la_base`).
#[derive(Debug, Clone)]
pub struct Adresses {
    pub jetons: Url,
    pub compte: Url,
}

impl Adresses {
    /// Les adresses de Google.
    pub fn de_google() -> Adresses {
        Adresses { jetons: JETONS, compte: USERINFO }
    }

    /// Les adresses d'un Google qui repond a `base` (un serveur local).
    pub fn de_la_base(base: &Url) -> Adresses {
        Adresses { jetons: crate::google::jetons_de_la_base(base), compte: base.joindre("/userinfo") }
    }
}

/// La reponse de Google lue en sa forme `T`, ou la phrase de la panne.
fn appeler<T: socle::forme::ReponseDUnTiers>(requete: &Requete) -> Result<T, Echec> {
    match envoyer(requete) {
        Ok((brut, _)) => lue(brut, "Google a rendu une réponse illisible. Aucune autorisation enregistrée. Recommencer plus tard.").map_err(|e| e.reclasser(Classe::Refuse)),
        // Un refus de Google (un statut, le reseau injoignable) comme une panne brute refusent la route en `Refuse`, comme
        // sa fiche le declare (`routes::coffre`, `google-autoriser`), et se disent sans autorisation enregistree. La phrase
        // dit deja Google ; le detail reste a part.
        Err(panne) => Err(panne_de_google(CeQuOnFaisait::LierGoogle, requete.url, panne).echec.reformuler(|m| format!("{} Aucune autorisation enregistrée.", m)).reclasser(Classe::Refuse)),
    }
}

/// L'autorisation sans navigateur. `identifiants` : l'application (client_id, client_secret), lue par l'appelant ;
/// `adresses` : celles de Google, ou d'un serveur local. `dire_url` recoit l'URL de la fenetre de consentement (la personne
/// l'ouvre), `dire` les avertissements. Rend le jeton obtenu, que l'appelant scelle. `delai` : l'attente de la reponse de
/// Google, en secondes.
pub fn autoriser(
    application: &Application,
    adresses: &Adresses,
    delai: Duration,
    dire_url: &dyn Fn(&Url),
    dire: &dyn Fn(&str),
) -> Result<JetonGoogle, Echec> {
    let demande = DemandeDAutorisation {
        qui: "Google",
        fenetre: AUTORISATION,
        parametres: vec![
            ("client_id", application.client_id.clone()),
            ("scope", PERMISSIONS.join(" ")),
            ("access_type", "offline".into()),
            // Sans « consent », Google ne renvoie le jeton de rafraichissement qu'a la toute premiere autorisation.
            ("prompt", "consent".into()),
        ],
        redirection: |port| format!("http://127.0.0.1:{}/", port),
        delai,
    };
    let recu = attendre_le_code(&demande, dire_url)?;
    let corps = encoder(&[
        ("client_id", application.client_id.clone()),
        ("client_secret", application.client_secret.devoiler().to_string()),
        ("code", recu.code),
        ("code_verifier", recu.verificateur),
        ("grant_type", "authorization_code".into()),
        ("redirect_uri", recu.redirection),
    ]);
    let reponse: ReponseJeton = appeler(&Requete {
        donnees: Some(corps.as_bytes()),
        content_type: Some("application/x-www-form-urlencoded"),
        post: true,
        ..Requete::get(&adresses.jetons, DELAI)
    })?;
    let non_vide = |t: Option<String>| t.filter(|x| !x.is_empty());
    let non_vide_secret = |t: Option<socle::secret::Secret>| t.filter(|x| !x.devoiler().is_empty());
    let Some(rafraichissement) = non_vide_secret(reponse.refresh_token) else {
        return Err(socle::refus!("Google n'a pas renvoyé de jeton de rafraîchissement : aucune autorisation enregistrée. Retirer l'accès de l'application dans le compte Google (Sécurité › Vos connexions à des applications tierces), puis recommencer."));
    };
    let Some(acces) = non_vide_secret(reponse.access_token) else {
        return Err(socle::refus!("Google n'a pas renvoyé de jeton d'accès : aucune autorisation enregistrée. Recommencer."));
    };
    // Sans `scope`, Google n'a accorde aucune permission.
    let mut accordees: Vec<String> = reponse.scope.iter().flat_map(|s| s.split_whitespace()).map(str::to_string).collect();
    accordees.sort();
    accordees.dedup();
    let courte = |p: &'static str| match p.rsplit_once('/') {
        Some((_, c)) => c,
        None => p,
    };
    let oubliees: Vec<&str> = PERMISSIONS.iter().filter(|p| !accordees.iter().any(|a| a == *p)).map(|p| courte(p)).collect();
    if !oubliees.is_empty() {
        dire(&format!(
            "Attention : non accordé : {}. Les cases correspondantes n'ont pas été cochées dans la fenêtre de Google.",
            oubliees.join(", ")
        ));
    }

    let autorisation = format!("Bearer {}", acces.devoiler());
    let entetes = [("Authorization", autorisation.as_str())];
    let infos: ReponseCompte = appeler(&Requete { entetes: &entetes, ..Requete::get(&adresses.compte, DELAI) })?;
    let Some(compte) = non_vide(infos.email) else {
        return Err(socle::refus!("Google n'a pas donné l'adresse du compte : aucune autorisation enregistrée. Recommencer."));
    };

    Ok(JetonGoogle { rafraichissement, compte, permissions: accordees })
}

/// Ce que l'autorisation obtient : le jeton de rafraichissement, l'adresse du compte, les permissions accordees.
/// L'appelant le scelle (`routes::coffre::sceller_le_jeton`) : ce flux n'ouvre jamais le coffre.
pub struct JetonGoogle {
    pub rafraichissement: socle::secret::Secret,
    pub compte: String,
    pub permissions: Vec<String>,
}
