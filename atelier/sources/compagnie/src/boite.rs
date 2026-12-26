//! LA BOITE COURRIEL DE LA COMPAGNIE, chez n'importe quelle messagerie : son adresse et son mot de passe se lisent au
//! coffre (service `courriel`, en CONSULTATION : un courriel n'est pas une declaration, le garde-fou d'un envoi est le
//! mot de passe du logiciel exige avant l'envoi), ses serveurs dans `config/courriel.json` (`serveurs`), et le client
//! d'`envois::courriel` les recoit (regle 3 : le transport n'ouvre jamais le coffre). Une boite chez Microsoft n'a pas de
//! mot de passe : le coffre garde a sa place l'accord de la personne (`lier_microsoft`, `SecretDeLaBoite`), que chaque
//! ouverture echange contre un jeton d'acces (`jeton_d_acces`). Une messagerie dont la page d'aide
//! est deposee propose ses serveurs d'apres le domaine de l'adresse (`messagerie_de`, `messageries-base.json`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::Deserialize;

use crate::coffre::{Coffre, CONSULTATION};
use droit::contexte::Contexte;
use envois::courriel::{CleDeLaBoite, Client, RefusDeLaBoite, Serveurs, SorteDeRefusDeLaBoite};
use envois::microsoft;
use socle::secret::Secret;
use socle::echec::{Classe, Echec, R};

/// Le service du coffre qui porte le mot de passe de la boite et son adresse.
pub const SERVICE: &str = "courriel";

/// Le fichier des serveurs de la boite, dans `config/`.
pub const FICHIER_SERVEURS: &str = "courriel.json";

/// Ce que dit le refus d'une boite dont les serveurs ne sont pas dits : les cases a remplir.
pub const SERVEURS_A_DIRE: &str = "Les serveurs de la boîte courriel ne sont pas dits : donner le serveur IMAP, le serveur SMTP et leurs ports avec l'adresse de la boîte.";

fn chemin_des_serveurs(racine: &Path) -> PathBuf {
    racine.join(socle::fichiers::CONFIG).join(FICHIER_SERVEURS)
}

/// `config/courriel.json` TEL QU'IL S'ECRIT : l'adresse de la boite dont ce sont les serveurs, et ses quatre serveurs.
/// Il ne vaut que pour elle : une autre adresse ne les prend pas.
#[derive(serde::Serialize)]
struct ServeursEcritsDeLaBoite<'a> {
    adresse: &'a str,
    #[serde(flatten)]
    serveurs: &'a Serveurs,
}

/// `config/courriel.json` TEL QU'IL SE LIT. Sa forme ecrite dit l'adresse et les quatre serveurs
/// (`ServeursEcritsDeLaBoite`). Une installation d'avant l'ecrivait a la main, sans adresse, chaque cle facultative et des
/// notes permises, quand ce qu'il taisait valait Gmail : un fichier sans adresse est de cette forme-la
/// (`de_l_ancienne_forme`), et vaut pour la boite posee.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ServeursDuFichier {
    adresse: Option<String>,
    imap: Option<String>,
    port_imap: Option<u16>,
    smtp: Option<String>,
    port_smtp: Option<u16>,
    #[serde(rename = "quoi")]
    _quoi: Option<String>,
    #[serde(rename = "note")]
    _note: Option<String>,
    #[serde(rename = "source")]
    _source: Option<String>,
}

/// CE QUE L'ABSENCE VALAIT DANS L'ANCIENNE FORME : avant que les serveurs ne se disent avec la boite, une boite posee
/// sans `config/courriel.json`, ou la cle que ce fichier taisait, se connectait chez Gmail. Une compagnie ecrite ainsi
/// se lit ainsi (AGENTS, « Une mise à jour ne ferme jamais une compagnie ») ; le premier enregistrement de la boite
/// ecrit ses serveurs dans la forme neuve, avec son adresse.
fn de_l_ancienne_forme() -> Serveurs {
    Serveurs { imap: "imap.gmail.com".to_string(), port_imap: 993, smtp: "smtp.gmail.com".to_string(), port_smtp: 465 }
}

/// LES SERVEURS DE LA BOITE POSEE ; aucun : elle ne les a pas dits, et la boite ne s'ouvre pas (`SERVEURS_A_DIRE`).
pub fn serveurs(racine: &Path) -> R<Option<Serveurs>> {
    match serveurs_de_la_boite(racine)? {
        ServeursDeLaBoite::Aucuns => Ok(None),
        ServeursDeLaBoite::Lus(s) => Ok(Some(s)),
        ServeursDeLaBoite::Illisibles(e) => Err(e),
    }
}

/// LES SERVEURS QUI VALENT POUR UNE ADRESSE : aucun, des serveurs qui se lisent, ou un fichier ecrit qui ne se lit pas.
/// L'illisible n'est pas le vide : il se saisit de nouveau, et les quatre serveurs dits le remplacent (`coffre-poser`) ;
/// une erreur du disque ou du coffre, elle, remonte.
pub enum ServeursDeLaBoite {
    Aucuns,
    Lus(Serveurs),
    Illisibles(Echec),
}

/// Les serveurs de la boite posee (`adresse`) ; aucune posee : aucuns.
pub fn serveurs_de_la_boite(racine: &Path) -> R<ServeursDeLaBoite> {
    match adresse(racine)? {
        Some(a) => serveurs_de(racine, &a),
        None => Ok(ServeursDeLaBoite::Aucuns),
    }
}

/// LES SERVEURS QUI VALENT POUR L'ADRESSE `adresse` : ceux que `config/courriel.json` ecrit pour elle ; sinon ceux de la
/// page d'aide de sa messagerie, quand elle est deposee (`messagerie_de`) ; sinon aucuns. Le fichier de l'ancienne forme
/// (sans adresse), ou son absence, vaut pour la boite posee, comme il valait (`de_l_ancienne_forme`), et pour elle seule.
pub fn serveurs_de(racine: &Path, adresse: &str) -> R<ServeursDeLaBoite> {
    let adresse = adresse.trim().to_lowercase();
    let de_la_boite_posee = self::adresse(racine)?.as_deref() == Some(adresse.as_str());
    let de_la_page = |adresse: &str| -> R<ServeursDeLaBoite> {
        Ok(match messagerie_de(adresse)? {
            Some(m) => ServeursDeLaBoite::Lus(m.serveurs),
            None => ServeursDeLaBoite::Aucuns,
        })
    };
    let p = chemin_des_serveurs(racine);
    let octets = match disque::fichiers::octets(&p) {
        Ok(o) => o,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Sans fichier, la boite posee l'a ete dans l'ancienne forme, sauf si la page de sa messagerie dit ses serveurs.
            return match (de_la_boite_posee, de_la_page(&adresse)?) {
                (true, ServeursDeLaBoite::Aucuns) => Ok(ServeursDeLaBoite::Lus(de_l_ancienne_forme())),
                (_, page) => Ok(page),
            };
        }
        Err(e) => return Err(socle::echec::du_disque(&p, &e)),
    };
    // Un fichier qui ne se lit pas ne dit pas de quelle boite il est : il est celui de la boite posee, et une autre adresse
    // ne l'attend pas.
    let illisible = "Les serveurs de la boîte courriel ne se lisent pas (config/courriel.json) : les saisir de nouveau.";
    let lu: ServeursDuFichier = match std::str::from_utf8(&octets) {
        Ok(texte) => match socle::forme::lire_texte(texte, illisible) {
            Ok(lu) => lu,
            Err(e) if de_la_boite_posee => return Ok(ServeursDeLaBoite::Illisibles(e.reclasser(Classe::Courriel))),
            Err(_) => return de_la_page(&adresse),
        },
        Err(_) if de_la_boite_posee => return Ok(ServeursDeLaBoite::Illisibles(a_poser(illisible))),
        Err(_) => return de_la_page(&adresse),
    };
    match lu.adresse {
        // LA FORME NEUVE : les quatre serveurs de son adresse, pour elle seule.
        Some(a) if a.trim().to_lowercase() == adresse => match (lu.imap, lu.port_imap, lu.smtp, lu.port_smtp) {
            (Some(imap), Some(port_imap), Some(smtp), Some(port_smtp)) => Ok(ServeursDeLaBoite::Lus(Serveurs { imap, port_imap, smtp, port_smtp })),
            _ => Ok(ServeursDeLaBoite::Illisibles(a_poser(illisible))),
        },
        Some(_) => de_la_page(&adresse),
        // L'ANCIENNE FORME, pour la boite posee : ce qu'elle taisait valait Gmail.
        None if de_la_boite_posee => {
            let Serveurs { imap: imap_avant, port_imap: port_imap_avant, smtp: smtp_avant, port_smtp: port_smtp_avant } = de_l_ancienne_forme();
            Ok(ServeursDeLaBoite::Lus(Serveurs {
                imap: match lu.imap {
                    Some(h) => h,
                    None => imap_avant,
                },
                port_imap: match lu.port_imap {
                    Some(p) => p,
                    None => port_imap_avant,
                },
                smtp: match lu.smtp {
                    Some(h) => h,
                    None => smtp_avant,
                },
                port_smtp: match lu.port_smtp {
                    Some(p) => p,
                    None => port_smtp_avant,
                },
            }))
        }
        None => de_la_page(&adresse),
    }
}

/// Ecrit les serveurs de la boite d'adresse `adresse` dans leur forme (`config/courriel.json`) : `coffre-poser`.
pub fn ecrire_serveurs(racine: &Path, adresse: &str, serveurs: &Serveurs) -> R<()> {
    let adresse = adresse.trim().to_lowercase();
    disque::ecriture::ecrire_json(&chemin_des_serveurs(racine), &ServeursEcritsDeLaBoite { adresse: &adresse, serveurs }, 2)
}

/// ECRIT LES SERVEURS DE LA BOITE D'ADRESSE `adresse`, PUIS POSE SON SECRET (`poser`). Si `poser` refuse (un mot de
/// passe trop court, une adresse qui n'en est pas une), le fichier d'avant revient tel qu'il etait, ou s'efface s'il n'y
/// en avait pas : la boite posee garde ses serveurs.
pub fn poser_avec_serveurs<T>(racine: &Path, adresse: &str, serveurs: &Serveurs, poser: impl FnOnce() -> R<T>) -> R<T> {
    let p = chemin_des_serveurs(racine);
    let avant = match disque::fichiers::octets(&p) {
        Ok(o) => Some(o),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(socle::echec::du_disque(&p, &e)),
    };
    ecrire_serveurs(racine, adresse, serveurs)?;
    match poser() {
        Ok(t) => Ok(t),
        Err(refus) => {
            match avant {
                Some(o) => disque::ecriture::ecrire_octets_sur_le_disque(&p, &o)?,
                None => disque::ecriture::effacer(&p)?,
            }
            Err(refus)
        }
    }
}

/// Efface les serveurs de la boite (`coffre-oublier`, avec elle).
pub fn oublier_serveurs(racine: &Path) -> R<()> {
    disque::ecriture::effacer(&chemin_des_serveurs(racine))
}

/// POURQUOI LA BOITE NE S'OUVRE PAS, quand elle ne s'ouvre pas (`disponible` faux) : la phrase de serveurs illisibles,
/// qui se saisissent de nouveau ; sinon `aucune`, la phrase de qui demande (rien n'est pose).
pub fn pourquoi_fermee(racine: &Path, aucune: &str) -> R<String> {
    Ok(match serveurs_de_la_boite(racine)? {
        ServeursDeLaBoite::Illisibles(e) => e.phrase,
        ServeursDeLaBoite::Aucuns | ServeursDeLaBoite::Lus(_) => aucune.to_string(),
    })
}

/// UNE MESSAGERIE DONT LA PAGE D'AIDE EST DEPOSEE (`messageries-base.json`, chaque valeur avec sa `source`) : son nom,
/// les domaines de ses adresses, les serveurs que sa page dit, et ce qu'elle dit du mot de passe qu'un logiciel de
/// messagerie y prend, quand elle en dit quelque chose de propre a elle.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Messagerie {
    pub nom: String,
    pub domaines: Vec<String>,
    pub serveurs: Serveurs,
    #[serde(rename = "source")]
    _source: droit::source::Fondement,
    pub mot_de_passe: Option<MotDePasseDeLaMessagerie>,
}

/// `messageries-base.json` : les messageries, et l'identifiant de l'application que l'editeur a declaree chez Microsoft
/// (public : il se lit dans l'adresse de la fenetre).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseDesMessageries {
    #[serde(rename = "quoi")]
    _quoi: String,
    #[serde(rename = "note")]
    _note: String,
    application_microsoft: String,
    messageries: Vec<Messagerie>,
}

/// Ce qu'une messagerie dit du mot de passe d'un logiciel de messagerie (`dit`, la phrase de la case), et ou.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotDePasseDeLaMessagerie {
    pub dit: String,
    #[serde(rename = "source")]
    _source: droit::source::Fondement,
}

/// LA SEULE LECTURE de `messageries-base.json`, rangé dans le programme, une fois par processus.
fn base() -> R<Arc<BaseDesMessageries>> {
    static CACHE: OnceLock<Arc<BaseDesMessageries>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/messageries-base.json"), socle::du_logiciel!("Les messageries livrées avec le logiciel (messageries-base.json) ne se lisent pas."), |b: BaseDesMessageries| Ok(b))
}

/// Les messageries dont le domaine d'une adresse dit le nom.
pub fn messageries_par_domaine() -> R<Vec<String>> {
    Ok(base()?.messageries.iter().filter(|m| !m.domaines.is_empty()).map(|m| m.nom.clone()).collect())
}

/// LES SERVEURS D'UNE BOITE CHEZ MICROSOFT : ceux d'Outlook.com pour une adresse de ses domaines, sinon ceux de Microsoft 365,
/// dont les adresses sont sur le domaine de l'organisation (la personne dit que sa boite y est).
pub fn serveurs_de_microsoft(adresse: &str) -> R<Serveurs> {
    let du_domaine = messagerie_de(adresse)?.filter(|m| microsoft::chez_microsoft(&m.serveurs));
    let messagerie = match du_domaine {
        Some(m) => Some(m),
        None => base()?.messageries.iter().find(|m| m.domaines.is_empty() && microsoft::chez_microsoft(&m.serveurs)).cloned(),
    };
    match messagerie {
        Some(m) => Ok(m.serveurs),
        None => Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Les messageries livrées avec le logiciel ne disent pas les serveurs de Microsoft 365."))),
    }
}

/// La messagerie de l'adresse `adresse`, par son domaine, si sa page d'aide est deposee ; aucune sinon.
pub fn messagerie_de(adresse: &str) -> R<Option<Messagerie>> {
    let Some((_, domaine)) = adresse.trim().rsplit_once('@') else { return Ok(None) };
    let domaine = domaine.to_lowercase();
    Ok(base()?.messageries.iter().find(|m| m.domaines.iter().any(|d| *d == domaine)).cloned())
}

fn coffre_de(racine: &Path) -> Coffre {
    Coffre::du_poste(racine)
}

/// La boite ne s'ouvre pas : un refus de classe `Courriel`. Ce qui lui manque se pose dans les mots de passe : le
/// refus y mene.
#[track_caller]
fn a_poser(m: impl Into<String>) -> Echec {
    droit::fiche::CaseARemplir::page(droit::page::PageDeLaConfiguration::MotsDePasse).refus(Classe::Courriel, m)
}

/// L'adresse de la boite, posee avec le mot de passe (`COURRIEL_COMPTE`, puis le coffre), en minuscules ; `None` si
/// aucune n'est posee.
pub fn adresse(racine: &Path) -> R<Option<String>> {
    match std::env::var("COURRIEL_COMPTE") {
        Ok(v) if !v.trim().is_empty() => return Ok(Some(v.trim().to_lowercase())),
        Ok(_) | Err(std::env::VarError::NotPresent) => {}
        Err(std::env::VarError::NotUnicode(_)) => {
            return Err(socle::echec::refus_avec(
                socle::mots!("La variable qui pose l'adresse du compte de courriel ne se lit pas : ce n'est pas du texte. Corrigez-la, ou retirez-la."),
                socle::echec::Lieu { cle: Some("COURRIEL_COMPTE".to_string()), ..socle::echec::Lieu::default() },
            ))
        }
    }
    let du_coffre = coffre_de(racine).compte_pose(SERVICE).map_err(|e| e.reclasser(Classe::Courriel))?;
    Ok(du_coffre.map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()))
}

/// La boite vient-elle des variables du poste (`COURRIEL_COMPTE`, ou le mot de passe de son service) ? Elles passent
/// devant le coffre (`adresse`, `Coffre::lire`).
pub fn par_l_environnement(racine: &Path) -> R<bool> {
    let compte = match std::env::var("COURRIEL_COMPTE") {
        Ok(v) => !v.trim().is_empty(),
        Err(std::env::VarError::NotPresent) => false,
        Err(std::env::VarError::NotUnicode(_)) => true,
    };
    let services = coffre_de(racine).services().map_err(|e| e.reclasser(Classe::Courriel))?;
    Ok(compte || services.iter().any(|s| s.service == SERVICE && s.dans_environnement))
}

/// Peut-on ouvrir la boite sans rien demander ? Adresse, secret ET serveurs qui se lisent ; des serveurs illisibles ne
/// l'ouvrent pas (`pourquoi_fermee` le dit) ; un coffre qui ne se lit pas le refuse.
pub fn disponible(racine: &Path) -> R<bool> {
    // Sans adresse, la boite n'est pas a ouvrir.
    let secret = |_| coffre_de(racine).disponible(SERVICE).map_err(|e| e.reclasser(Classe::Courriel));
    if !adresse(racine)?.map(secret).transpose()?.is_some_and(|oui| oui) {
        return Ok(false);
    }
    Ok(match serveurs_de_la_boite(racine)? {
        ServeursDeLaBoite::Lus(_) => true,
        ServeursDeLaBoite::Aucuns | ServeursDeLaBoite::Illisibles(_) => false,
    })
}

/// Le mot de passe, lu en CONSULTATION.
pub fn mot_de_passe(racine: &Path) -> R<Secret> {
    let lu = coffre_de(racine).lire(SERVICE, CONSULTATION, false, None).map_err(|e| e.reclasser(Classe::Courriel))?;
    match lu {
        Some(m) if !m.devoiler().is_empty() => Ok(m.transforme(|t| t.replace(' ', ""))),
        _ => Err(a_poser("Aucun mot de passe de boîte courriel n'est posé : le poser avec l'adresse de la boîte.")),
    }
}

/// La variable d'un faux Microsoft des essais : sa base locale (`envois::redirection::faux_tiers`).
pub const VARIABLE_MICROSOFT_ESSAIS: &str = "PUPPETPAIE_ESSAIS_MICROSOFT";

/// L'application que l'editeur a declaree chez Microsoft, et l'adresse ou elle demande ses jetons.
fn application_microsoft() -> R<microsoft::Application> {
    let faux = envois::redirection::faux_tiers(envois::redirection::TiersImite::Microsoft, VARIABLE_MICROSOFT_ESSAIS)?;
    Ok(microsoft::Application::nouvelle(&base()?.application_microsoft, faux.as_ref()))
}

/// LA BOITE D'ADRESSE `adresse` LIEE PAR SA PERSONNE CHEZ MICROSOFT : sa fenetre s'ouvre dans le navigateur du poste, et son
/// adresse se dit sur la sortie d'erreur (un terminal sans navigateur la copie). Rend son accord, qui se pose
/// au coffre comme le mot de passe d'une autre boite. Un coffre qui ne peut pas le garder se refuse avant.
pub fn lier_microsoft(racine: &Path, adresse: &str) -> R<Secret> {
    coffre_de(racine).exiger_ouvert()?;
    let jeton = microsoft::autoriser(&application_microsoft()?, adresse, envois::autorisation::DELAI_AUTORISATION, &|u| crate::poste::ouvrir_la_fenetre_de("Microsoft", u))?;
    Ok(SecretDeLaBoite::accord(&jeton))
}

/// CE QUE LE COFFRE GARDE POUR LA BOITE : le mot de passe que la personne a tape, ou l'accord qu'elle a donne chez Microsoft
/// (son jeton de rafraichissement), que son debut distingue. Un mot de passe reste un mot de passe, meme chez Microsoft.
enum SecretDeLaBoite {
    MotDePasse(Secret),
    Accord(Secret),
}

/// Le debut d'un accord au coffre.
const ACCORD: &str = "accord-microsoft:";

impl SecretDeLaBoite {
    fn lu(secret: Secret) -> SecretDeLaBoite {
        match secret.devoiler().strip_prefix(ACCORD) {
            Some(jeton) => SecretDeLaBoite::Accord(Secret::nouveau(jeton)),
            None => SecretDeLaBoite::MotDePasse(secret),
        }
    }

    /// L'accord, tel que le coffre le garde.
    fn accord(jeton: &Secret) -> Secret {
        jeton.transforme(|j| format!("{}{}", ACCORD, j))
    }
}

/// L'age ou l'accord garde se remplace par le neuf que Microsoft rend a chaque usage : il s'eteint a 90 jours, et l'ancien
/// vaut encore apres un usage (« The Microsoft identity platform doesn't revoke old refresh tokens when used to fetch new
/// access tokens », `microsoft-jetons-de-rafraichissement-20261226.txt`). Le coffre ne se reecrit donc pas a chaque envoi.
const AGE_DE_L_ACCORD: std::time::Duration = std::time::Duration::from_secs(7 * 86_400);

/// Le jeton d'acces de la boite, contre l'accord garde ; l'accord neuf se range au coffre, en une marche. S'il ne s'ecrit
/// pas, l'ancien vaut encore : la boite s'ouvre, et la panne se note.
fn jeton_d_acces(racine: &Path, accord: &Secret) -> Result<Secret, RefusDeLaBoite> {
    let jetons = microsoft::jeton(&application_microsoft()?, accord)?;
    if let Some(neuf) = jetons.rafraichissement {
        let range = socle::marche::faire(|| coffre_de(racine).renouveler(SERVICE, &SecretDeLaBoite::accord(accord), &SecretDeLaBoite::accord(&neuf), AGE_DE_L_ACCORD));
        if let Err(e) = range {
            crate::diagnostic::noter_moteur(&format!("L'accord de la boîte courriel ne s'est pas renouvelé au coffre : {}", e.phrase));
        }
    }
    Ok(jetons.acces)
}

/// Ce qui ouvre la boite, lu au coffre. Un accord donne chez Microsoft ne part que vers ses serveurs.
fn cle_de_la_boite(racine: &Path, serveurs: &Serveurs) -> R<CleDeLaBoite> {
    match SecretDeLaBoite::lu(mot_de_passe(racine)?) {
        SecretDeLaBoite::MotDePasse(m) => Ok(CleDeLaBoite::MotDePasse(m)),
        SecretDeLaBoite::Accord(accord) if microsoft::chez_microsoft(serveurs) => {
            let racine = racine.to_path_buf();
            Ok(CleDeLaBoite::Microsoft(Box::new(move || jeton_d_acces(&racine, &accord))))
        }
        SecretDeLaBoite::Accord(_) => Err(a_poser("Les serveurs de la boîte courriel ne sont plus ceux de Microsoft : poser son mot de passe, ou la reconnecter chez Microsoft.")),
    }
}

/// Le vrai client de la boite, adresse et secret lus au coffre, serveurs dans `config/courriel.json`. Aucun appel reseau.
fn client(racine: &Path) -> R<Client> {
    let Some(adresse) = adresse(racine)? else {
        return Err(a_poser("Aucune adresse de boîte courriel n'est posée avec le mot de passe."));
    };
    let Some(serveurs) = serveurs(racine)? else {
        return Err(a_poser(SERVEURS_A_DIRE));
    };
    let cle = cle_de_la_boite(racine, &serveurs)?;
    Ok(Client::nouveau(racine, &adresse, cle, serveurs))
}

/// Le vrai client de la boite de la compagnie.
pub fn client_du_contexte(ctx: &Contexte) -> R<Client> {
    client(&ctx.racine)
}

/// CE QU'UNE TENTATIVE D'OUVRIR LA BOITE DIT : si elle s'ouvre, la premiere ligne de ce qu'elle a repondu, et ce qu'il
/// faut faire quand rien n'est pose ; jamais le mot de passe.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Ouverture {
    pub ok: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conseil: Option<&'static str>,
}

/// La boite s'ouvre-t-elle avec ce qui est pose ? UNE tentative IMAP (`envois::courriel::verifier`).
pub fn verifier(racine: &Path) -> R<Ouverture> {
    if adresse(racine)?.is_none() {
        return Ok(Ouverture { ok: false, message: "Aucune adresse n'est posée avec le mot de passe de la boîte.".into(), conseil: Some(concat!("Poser l'adresse de la boîte avec son mot de passe, dans ", droit::page!(MotsDePasse), ".")) });
    }
    // Des serveurs qui ne sont pas dits ne sont pas un refus de la boite : rien a noter, ce qui manque se dit.
    if serveurs(racine)?.is_none() {
        // Une boite que les variables du poste donnent ne se pose pas dans les mots de passe : ce sont elles qu'il faut retirer.
        let conseil = if par_l_environnement(racine)? { concat!("Elle vient des variables COURRIEL_COMPTE et COURRIEL_MOTDEPASSE de ce poste : les retirer, puis la poser dans ", droit::page!(MotsDePasse), ".") } else { concat!("Les donner dans ", droit::page!(MotsDePasse), ", Boîte courriel.") };
        return Ok(Ouverture { ok: false, message: SERVEURS_A_DIRE.into(), conseil: Some(conseil) });
    }
    match client(racine).map_err(RefusDeLaBoite::from).and_then(envois::courriel::verifier) {
        Ok(message) => Ok(Ouverture { ok: true, message, conseil: None }),
        // La phrase est celle de la boite, en francais (`envois::courriel`) ; ce qu'elle porte a part (le texte du
        // serveur ou du systeme) part chez l'editeur, puisque la verification ne refuse pas. L'identification refusee est un
        // refus d'usage ; une boite injoignable, le reseau : il ne dit rien du logiciel et ne se note pas.
        Err(RefusDeLaBoite { echec: e, sorte }) => {
            let nature = (sorte == SorteDeRefusDeLaBoite::IdentificationRefusee).then_some(crate::incidents::REFUS);
            let noter = sorte != SorteDeRefusDeLaBoite::Injoignable;
            if let Err(n) = noter.then(|| crate::incidents::depuis_exception(racine, e.classe, &e.phrase, nature, "coffre-verifier", e.a_part.as_ref(), None)).transpose() {
                crate::diagnostic::noter_moteur(&format!("La vérification de la boîte courriel ne s'est pas notée au journal des incidents : {}", n.phrase));
            }
            Ok(Ouverture { ok: false, message: socle::texte::lignes_du_texte(&e.phrase).first().map(|l| l.to_string()).into_iter().collect(), conseil: None })
        }
    }
}
