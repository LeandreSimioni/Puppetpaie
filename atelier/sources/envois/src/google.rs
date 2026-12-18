//! Ce que le Drive et l'autorisation Google partagent : les adresses et les permissions de Google, l'application qui
//! s'autorise, l'encodage d'un formulaire, les reponses de Google (le jeton, l'erreur) lues en leur forme, la phrase
//! d'une reponse d'erreur et le jeton d'acces obtenu pour un jeton de rafraichissement. Rien ici ne lit le poste : le
//! jeton, les identifiants et les adresses viennent de l'appelant.

use serde::Deserialize;

use socle::echec::{Classe, Echec, R};
use socle::garde_reseau::Url;

use crate::drive::{ErreurGoogle, RaisonDeGoogle};
use crate::transport::{envoyer, CeQuOnFaisait, Panne, Requete};

/// L'adresse des jetons de Google.
pub const JETONS: Url = Url::du_moteur("https://oauth2.googleapis.com/token");

/// L'adresse des jetons d'un Google qui repond a `base` (un serveur local), au meme chemin que `JETONS`.
pub fn jetons_de_la_base(base: &Url) -> Url {
    base.joindre("/token")
}

/// Les permissions que le logiciel demande : les fichiers qu'il cree dans le Drive, et l'adresse du compte.
pub const PERMISSIONS: [&str; 2] =
    ["https://www.googleapis.com/auth/drive.file", "https://www.googleapis.com/auth/userinfo.email"];

/// Le delai d'un appel a Google.
pub const DELAI: std::time::Duration = std::time::Duration::from_secs(60);

/// L'APPLICATION GOOGLE QUI DEMANDE L'AUTORISATION (celle du logiciel, ou celle que la compagnie a posee) : ses
/// identifiants, que l'appelant a lus.
#[derive(Debug, Clone)]
pub struct Application {
    pub client_id: String,
    pub client_secret: socle::secret::Secret,
}

/// CE QUE GOOGLE REND A UNE DEMANDE DE JETON (`/token`) : le jeton d'acces, et pour un premier code d'autorisation le
/// jeton de rafraichissement et les permissions accordees. Une reponse de Google : les autres cles qu'il ecrit sont
/// ignorees a la porte (`socle::forme::lire_reponse_tiers`).
#[derive(Debug, Deserialize)]
pub struct ReponseJeton {
    pub access_token: Option<socle::secret::Secret>,
    pub refresh_token: Option<socle::secret::Secret>,
    pub scope: Option<String>,
}
impl socle::forme::ReponseDUnTiers for ReponseJeton {}

/// Le texte d'une reponse de Google lu en sa forme `T`, par la porte des tiers ; une reponse qui ne se lit pas rend
/// `phrase`.
pub fn lue<T: socle::forme::ReponseDUnTiers>(brut: Vec<u8>, phrase: &'static str) -> R<T> {
    let texte = String::from_utf8(brut).map_err(|e| socle::echec::refus_avec(phrase, socle::echec::Lieu { detail: Some(socle::forme::PhraseMasquee::de_l_erreur(&e)), ..socle::echec::Lieu::default() }))?;
    socle::forme::lire_reponse_tiers(&texte, phrase)
}

/// L'ERREUR QUE GOOGLE REND : celle de l'autorisation (`{"error": "invalid_grant", "error_description": …}`) ou celle d'une
/// API (`{"error": {"code", "message", "status", …}}`). Une reponse de Google : les autres cles sont ignorees a la porte.
#[derive(Debug, Deserialize)]
struct ReponseDErreur {
    error: ErreurDite,
}
impl socle::forme::ReponseDUnTiers for ReponseDErreur {}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ErreurDite {
    Code(String),
    Api(ErreurDApi),
}

/// L'erreur d'une API de Google, dans `ReponseDErreur` : son statut, et la raison de chacune de ses erreurs
/// (`storageQuotaExceeded`…). Les autres cles sont ignorees a la porte.
#[derive(Debug, Deserialize)]
struct ErreurDApi {
    status: Option<String>,
    errors: Option<Vec<RaisonDApi>>,
}
impl socle::forme::ReponseDUnTiers for ErreurDApi {}

/// Une erreur detaillee d'une API de Google (`error.errors[]`) : sa raison. Les autres cles sont ignorees a la porte.
#[derive(Debug, Deserialize)]
struct RaisonDApi {
    reason: Option<String>,
}
impl socle::forme::ReponseDUnTiers for RaisonDApi {}

impl ReponseDErreur {
    /// Le code de Google (`invalid_grant`, `PERMISSION_DENIED`…), et les raisons que l'erreur d'une API detaille.
    fn code_et_raisons(self) -> (Option<String>, Vec<String>) {
        match self.error {
            ErreurDite::Code(code) => (Some(code), Vec::new()),
            ErreurDite::Api(e) => (e.status, e.errors.into_iter().flatten().filter_map(|r| r.reason).collect()),
        }
    }
}

/// Un formulaire `application/x-www-form-urlencoded` : cles et valeurs encodees, l'espace en `+`.
pub fn encoder(champs: &[(&str, String)]) -> String {
    let q = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => (b as char).to_string(),
                b' ' => "+".into(),
                _ => format!("%{:02X}", b),
            })
            .collect()
    };
    champs.iter().map(|(k, v)| format!("{}={}", q(k), q(v))).collect::<Vec<_>>().join("&")
}

/// Ce que Google dit d'une reponse d'erreur par sa raison (`RaisonDeGoogle` : l'autorisation perdue, une permission qui
/// manque, le Drive plein, un fichier refuse, la limite de debit) ; `None` pour toute autre erreur de Google, que
/// `panne_dite` dit.
/// Un corps qui n'est pas une erreur de Google (la page d'un relais, un corps vide) : le tiers a mal repondu, son refus
/// cite le statut et le corps.
fn traduire(statut: ureq::http::StatusCode, corps: &str) -> R<Option<RaisonDeGoogle>> {
    let (code_g, raisons) = socle::forme::lire_reponse_tiers::<ReponseDErreur>(corps, "ne se lit pas.")
        .map_err(|e| e.reformuler(|p| socle::cite!("HTTP {} : {} {}", statut.as_str(), crate::transport::debut_lisible(corps.as_bytes(), 800), p)))?
        .code_et_raisons();
    Ok(traduite(statut, corps, code_g.as_deref(), &raisons))
}

/// La raison (`RaisonDeGoogle`) d'une erreur de Google de code `code_g` et de raisons `raisons`.
fn traduite(statut: ureq::http::StatusCode, corps: &str, code_g: Option<&str>, raisons: &[String]) -> Option<RaisonDeGoogle> {
    if code_g == Some("invalid_grant") {
        return Some(RaisonDeGoogle::AutorisationPerdue);
    }
    // « authError » d'un 401 de l'API, qui n'arrive a l'appelant qu'apres un jeton neuf (`Client::appel_brut`) : « If
    // this fails, direct the user through the OAuth flow » (`google-drive-api-gerer-les-erreurs-20261020.txt`, l. 549-573).
    if raisons.iter().any(|r| r == "authError") {
        return Some(RaisonDeGoogle::JetonRefuse);
    }
    if raisons.iter().any(|r| r == "storageQuotaExceeded") {
        return Some(RaisonDeGoogle::DrivePlein);
    }
    // Ce que Google dit d'un fichier-la qu'il ne donne pas (`google-drive-api-gerer-les-erreurs-20261020.txt`,
    // « fileNotDownloadable », « appNotAuthorizedToFile », « download_restricted_for_revision », « notFound ») : avant
    // « insufficient », qui ne les nomme pas.
    if raisons.iter().any(|r| ["fileNotDownloadable", "appNotAuthorizedToFile", "download_restricted_for_revision", "notFound"].contains(&r.as_str())) {
        return Some(RaisonDeGoogle::FichierRefuse);
    }
    // La limite de debit, que Google dit a retenter (« rateLimitExceeded », « userRateLimitExceeded » : « Use exponential
    // backoff to retry the request », l. 889-1149).
    if raisons.iter().any(|r| r == "rateLimitExceeded" || r == "userRateLimitExceeded") {
        return Some(RaisonDeGoogle::LimiteDeDebit);
    }
    if statut == ureq::http::StatusCode::FORBIDDEN && corps.to_lowercase().contains("insufficient") {
        return Some(RaisonDeGoogle::PermissionManquante);
    }
    None
}

/// UNE PANNE DU TRANSPORT VERS GOOGLE (`url` : l'adresse appelee) pendant ce qu'on faisait (`Sauvegarder`, `LierGoogle`),
/// telle que la compagnie la lit : une autorisation perdue, une permission qui manque ou le Drive plein, dits par
/// `traduire` ; tout le reste par `transport::panne_dite` (« Google n'a pas répondu comme attendu », « Google
/// injoignable », « Google n'a pas répondu à temps »). Le detail technique (le statut, le corps de Google, ce que le
/// systeme a dit) va a part, dans la panne d'un tiers (`socle::echec::PanneDUnTiers`), qui porte le statut d'une reponse
/// d'erreur, Google ait-il dit une raison ou non, son corps se lise-t-il ou non : de quoi decider d'une nouvelle
/// tentative (`drive::passagere`). Un statut ou un reseau injoignable est de classe `Google`, une panne brute garde la sienne (un
/// delai depasse reste `DelaiDepasse`).
#[track_caller]
pub fn panne_de_google(faisait: CeQuOnFaisait, url: &Url, p: Panne) -> ErreurGoogle {
    // Une raison sans phrase propre (`RaisonDeGoogle::phrase`) : la panne la dit, la raison reste.
    let mut raison_lue = None;
    let p = match p {
        Panne::Statut { code, corps: Ok(corps), authentifier } => {
            // Le transport demande `gzip` : une reponse d'erreur peut arriver compressee.
            let corps = if corps.starts_with(&[0x1f, 0x8b]) {
                match crate::transport::gunzip(&corps) {
                    Ok(c) => c,
                    Err(illisible) => return ErreurGoogle::from(crate::transport::panne_dite_apres_reponse(faisait, Classe::Google, url, illisible, code).echec),
                }
            } else {
                corps
            };
            match traduire(code, &String::from_utf8_lossy(&corps)) {
                Ok(Some(raison)) => match raison.phrase() {
                    Some(phrase) => {
                        let detail = format!("HTTP {} : {}", code.as_str(), crate::transport::debut_lisible(&corps, 800));
                        let ne = socle::echec::noter_et(Some(Classe::Google), socle::forme::PhraseQuiCite::citee(detail.clone()));
                        let a_part = socle::echec::APart::forme(socle::echec::PanneDUnTiers { detail: Some(socle::forme::PhraseMasquee::du_texte(&detail)), statut: Some(code.as_u16()) });
                        let echec = Echec { phrase: phrase.into(), a_part: Some(a_part), ..ne };
                        return ErreurGoogle { echec, raison: Some(raison), injoignable: false };
                    }
                    None => {
                        raison_lue = Some(raison);
                        Panne::Statut { code, corps: Ok(corps), authentifier }
                    }
                },
                Ok(None) => Panne::Statut { code, corps: Ok(corps), authentifier },
                // Pas une erreur de Google : une panne brute, dans la classe de son refus, le statut garde.
                Err(pas_de_google) => {
                    return ErreurGoogle::from(crate::transport::panne_dite_apres_reponse(faisait, Classe::Google, url, Panne::Brute(pas_de_google), code).echec);
                }
            }
        }
        // Une reponse d'erreur dont le corps ne se lit pas : la panne de sa lecture, dans sa classe, et le statut.
        Panne::Statut { code, corps: Err(illisible), .. } => {
            return ErreurGoogle::from(crate::transport::panne_dite_apres_reponse(faisait, Classe::Google, url, *illisible, code).echec);
        }
        autre => autre,
    };
    // La connexion qui n'a pas abouti se reconnait a sa panne, jamais a sa phrase (`ErreurGoogle::injoignable`).
    let injoignable = matches!(p, Panne::Reseau(_));
    let e = crate::transport::panne_dite(faisait, Classe::Google, url, p);
    ErreurGoogle { echec: e.echec, raison: raison_lue, injoignable }
}

/// Le jeton d'acces que Google rend pour un jeton de rafraichissement : `Ok(Ok(jeton))`, `Ok(Err(..))` pour un refus
/// de Google, traduit, `Err` pour une panne brute. `adresse` : `JETONS`, ou un serveur local.
pub fn jeton_par_rafraichissement(adresse: &Url, application: &Application, rafraichissement: &socle::secret::Secret, delai: std::time::Duration) -> R<Result<socle::secret::Secret, ErreurGoogle>> {
    let corps = encoder(&[
        ("client_id", application.client_id.clone()),
        ("client_secret", application.client_secret.devoiler().to_string()),
        ("refresh_token", rafraichissement.devoiler().to_string()),
        ("grant_type", "refresh_token".into()),
    ]);
    let requete = Requete {
        donnees: Some(corps.as_bytes()),
        content_type: Some("application/x-www-form-urlencoded"),
        post: true,
        ..Requete::get(adresse, delai)
    };
    match envoyer(&requete) {
        Ok((brut, _)) => {
            // Une reponse 200 sans jeton d'acces, ou illisible, est un refus de Google comme un autre : une phrase.
            let reponse: ReponseJeton = match lue(brut, "Google a rendu une réponse illisible à la demande de jeton. Réessayer plus tard.") {
                Ok(r) => r,
                Err(e) => return Ok(Err(ErreurGoogle::from(e.reclasser(Classe::Google)))),
            };
            match reponse.access_token.filter(|t| !t.devoiler().is_empty()) {
                Some(acces) => Ok(Ok(acces)),
                None => Ok(Err(ErreurGoogle::google("Google n'a pas rendu de jeton d'accès. Réessayer plus tard ; si cela dure, lier de nouveau le Drive (Configuration › Mots de passe)."))),
            }
        }
        // Un refus de Google (un statut, le reseau injoignable) se rend ; une panne brute refuse.
        Err(panne) => {
            let e = panne_de_google(CeQuOnFaisait::Sauvegarder, adresse, panne);
            match e.echec.classe {
                Some(Classe::Google) => Ok(Err(e)),
                _ => Err(e.echec),
            }
        }
    }
}
