//! Le client Drive (`google.Client`) : les dossiers, le listage, le televersement.
//!
//! Les appels passent par `transport::envoyer`. Le client recoit ce que l'appelant a lu
//! sur le poste (`Autorisation` : les identifiants de l'application, le jeton scelle,
//! l'adresse du compte ; `routes::coffre::client_drive`) : il n'ouvre jamais le coffre.
//!
//! LE TRAIT `Drive` : la sauvegarde et la restauration ne connaissent que lui (comme
//! `Courriel` pour la messagerie). Le vrai `Client` l'implemente ; la preuve met a sa
//! place un faux, ou le vrai `Client` pointe sur un serveur local (`Adresses`).
//!
//! Ce module ne parle jamais a Google tout seul : `Client::nouveau` ne fait aucun appel
//! reseau ; le premier est `jeton_acces`, au premier
//! `appel`.
//!
//! `drive.file` ne laisse voir que ce que l'application a cree : la recherche d'un dossier
//! ne retrouvera jamais un dossier fait a la main, meme du meme nom. C'est voulu.

use std::collections::BTreeMap;
use std::path::Path;

use socle::echec::{Classe, Echec};
use socle::adresse::Url;

use md5::Digest;
use serde::{Deserialize, Serialize};

use crate::google::{jeton_par_rafraichissement, lue, panne_de_google, Application, JETONS};
use crate::transport::{encoder, envoyer, Requete};

/// UN FICHIER (OU UN DOSSIER) TEL QUE DRIVE LE REND, des seuls champs demandes (`fields`) : un element d'un listage, un
/// dossier cree, un fichier depose. Une reponse de Google : une cle qu'il ajoute est ignoree a la porte
/// (`socle::forme::lire_reponse_tiers`).
#[derive(Debug, Deserialize)]
struct FichierDrive {
    id: Option<IdDrive>,
    name: Option<String>,
    #[serde(rename = "md5Checksum", default, deserialize_with = "md5_ou_absent")]
    md5: Option<EmpreinteMd5>,
    /// La taille, que Drive ecrit en texte ; absente pour un fichier Google Docs.
    size: Option<String>,
    #[serde(rename = "mimeType")]
    type_mime: Option<String>,
    #[serde(rename = "webViewLink")]
    lien: Option<Url>,
    /// Ce que l'application a pose sur un dossier (`appProperties`) ; absent : il n'en porte aucune.
    #[serde(rename = "appProperties", default)]
    marque: Option<MarqueDuDossier>,
}
impl socle::forme::ReponseDUnTiers for FichierDrive {}

/// CE QUE DRIVE REND D'UN DOSSIER QU'ON DEMANDE S'IL EST EN PLACE (`Drive::en_place`, `fields=trashed,appProperties`) :
/// s'il est a la corbeille, lui ou un dossier qui le porte (« Whether the file was trashed, either explicitly or from a
/// trashed parent folder » : `atelier/reference/sources/google-drive-api/google-drive-api-corbeille-20261124.txt`,
/// « Determine a trashed file's properties »), et sa marque. `trashed` est demande : il est requis, et une reponse qui ne
/// le dit pas ne se lit pas ; la marque absente : il n'en porte aucune.
#[derive(Debug, Deserialize)]
struct EtatDuDossier {
    trashed: bool,
    #[serde(rename = "appProperties", default)]
    marque: Option<MarqueDuDossier>,
}
impl socle::forme::ReponseDUnTiers for EtatDuDossier {}

/// LA MARQUE QUE PUPPETPAIE POSE SUR LE DOSSIER D'UNE COMPAGNIE DANS LE DRIVE, ses proprietes privees a l'application
/// (`appProperties` : « To add properties restricted to your app, use the appProperties field of the files resource »,
/// au plus 124 octets par propriete, cle et valeur comprises :
/// `atelier/reference/sources/google-drive-api/google-drive-api-proprietes-20261124.txt`, « Limits of custom file
/// properties »). Telle que Drive la rend : du texte, que `compagnie::sauvegarde` lit en ses types (une marque qui ne se
/// lit pas se dit, elle ne ferme pas la liste). Une cle qu'une autre version y poserait est ignoree a la porte.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct MarqueDuDossier {
    /// L'identite de la compagnie (`compagnie::sauvegarde::IdentiteSurLeDrive`, ecrite).
    #[serde(rename = "puppetpaie_compagnie", default, skip_serializing_if = "Option::is_none")]
    pub compagnie: Option<String>,
    /// La derniere sauvegarde qui a envoye quelque chose (`AAAA-MM-JJTHH:MM`, heure de Paris).
    #[serde(rename = "puppetpaie_derniere", default, skip_serializing_if = "Option::is_none")]
    pub derniere: Option<String>,
    /// Ce que la compagnie sauvegarde pese, en octets, a cette sauvegarde.
    #[serde(rename = "puppetpaie_octets", default, skip_serializing_if = "Option::is_none")]
    pub octets: Option<String>,
    /// Le poste qui tient la main sur ce dossier (`compagnie::sauvegarde::PosteSurLeDrive`, ecrit) : lui seul y sauvegarde.
    #[serde(rename = "puppetpaie_poste", default, skip_serializing_if = "Option::is_none")]
    pub poste: Option<String>,
    /// Depuis quand ce poste la tient (`AAAA-MM-JJTHH:MM`, heure de Paris).
    #[serde(rename = "puppetpaie_main", default, skip_serializing_if = "Option::is_none")]
    pub main: Option<String>,
}
impl socle::forme::ReponseDUnTiers for MarqueDuDossier {}

/// UN DOSSIER DEMANDE PAR SON IDENTIFIANT, tel que `Drive::en_place` le rend : en place, et sa marque (`None` : il n'en
/// porte aucune) ; ou retire (a la corbeille, lui ou un dossier qui le porte, ou disparu).
#[derive(Debug, Clone, PartialEq)]
pub enum DossierEnPlace {
    EnPlace(Option<MarqueDuDossier>),
    Retire,
}

/// UN SOUS-DOSSIER, tel que `Drive::sous_dossiers` le rend : son nom, son identifiant, sa marque (`None` : il n'en porte
/// aucune).
#[derive(Debug, Clone, PartialEq)]
pub struct SousDossier {
    pub nom: String,
    pub id: IdDrive,
    pub marque: Option<MarqueDuDossier>,
}

/// LES FICHIERS D'UN DOSSIER DU DRIVE, tels que `Drive::lister` les rend : par nom, chaque fichier de ce nom dans
/// l'ordre ou Drive les rend. Le Drive admet deux fichiers du meme nom dans un dossier ; le logiciel ne choisit pas entre
/// eux : `le_seul` les refuse en les nommant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FichiersDuDossier(BTreeMap<String, Vec<Distant>>);

impl FichiersDuDossier {
    /// Ajoute le fichier `nom`, a la suite de ceux du meme nom.
    pub fn ajouter(&mut self, nom: String, distant: Distant) {
        self.0.entry(nom).or_default().push(distant);
    }

    /// Le fichier `nom`, s'il y en a un ; deux du meme nom se refusent (`SauvegardeAmbigue`), en le nommant.
    pub fn le_seul(&self, nom: &str) -> Result<Option<&Distant>, ErreurGoogle> {
        match self.0.get(nom).map(Vec::as_slice) {
            None | Some([]) => Ok(None),
            Some([seul]) => Ok(Some(seul)),
            Some(plusieurs) => Err(ErreurGoogle::nouvelle(
                Classe::SauvegardeAmbigue,
                format!("{} fichiers « {} » dans le même dossier du Drive : le logiciel ne choisit pas entre eux. N'en garder qu'un dans le Drive.", plusieurs.len(), nom),
            )),
        }
    }

    /// Chaque nom, et les fichiers de ce nom (un seul, sauf homonymes).
    pub fn par_nom(&self) -> impl Iterator<Item = (&str, &[Distant])> {
        self.0.iter().map(|(n, l)| (n.as_str(), l.as_slice()))
    }
}

/// Le `md5Checksum` d'un fichier : Google dit l'absence par un texte vide comme en omettant la cle ; c'est la meme.
fn md5_ou_absent<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<EmpreinteMd5>, D::Error> {
    match Option::<String>::deserialize(d)? {
        None => Ok(None),
        Some(t) if t.is_empty() => Ok(None),
        Some(t) => EmpreinteMd5::lire(&t).map(Some).map_err(|e| serde::de::Error::custom(e.phrase)),
    }
}

/// L'EMPREINTE QUE DRIVE PUBLIE D'UN FICHIER (`md5Checksum`), et celle que la sauvegarde et la restauration calculent
/// pour s'y comparer : le MD5 du contenu, 32 caracteres hexadecimaux minuscules. Elle ne se calcule que par
/// `des_octets` ou `du_fichier` ; lue, elle refuse une autre forme. Elle s'ecrit telle quelle.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct EmpreinteMd5(String);

impl EmpreinteMd5 {
    /// L'empreinte des octets `octets`.
    pub fn des_octets(octets: &[u8]) -> EmpreinteMd5 {
        EmpreinteMd5(socle::fichiers::hexa(&md5::Md5::digest(octets)))
    }

    /// L'empreinte du contenu du fichier `chemin`, lu par morceaux.
    pub fn du_fichier(chemin: &Path) -> std::io::Result<EmpreinteMd5> {
        use std::io::Read;
        let mut f = disque::fichiers::ouvrir(chemin)?;
        let mut h = md5::Md5::new();
        let mut bloc = vec![0u8; 1024 * 256];
        loop {
            let n = f.read(&mut bloc)?;
            if n == 0 {
                break;
            }
            h.update(&bloc[..n]);
        }
        Ok(EmpreinteMd5(socle::fichiers::hexa(&h.finalize())))
    }

    /// L'empreinte `texte`, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> socle::echec::R<EmpreinteMd5> {
        if !socle::fichiers::est_hexa(texte, 32) {
            return Err(socle::refus!("{} n'est pas une empreinte MD5 : 32 caractères hexadécimaux minuscules.", socle::fichiers::repr(texte)));
        }
        Ok(EmpreinteMd5(texte.to_string()))
    }

    /// L'empreinte telle qu'ecrite.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for EmpreinteMd5 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for EmpreinteMd5 {
    type Error = Echec;
    fn try_from(s: String) -> socle::echec::R<EmpreinteMd5> {
        EmpreinteMd5::lire(&s)
    }
}

impl From<EmpreinteMd5> for String {
    fn from(e: EmpreinteMd5) -> String {
        e.0
    }
}

/// L'IDENTIFIANT QUE DRIVE DONNE A UN FICHIER OU A UN DOSSIER : un texte opaque, dont Google ne publie pas la forme ; on
/// ne verifie que ce que le code sait, qu'il n'est pas vide. `RACINE` est le dossier racine du compte (`root`). Il
/// s'ecrit tel quel.
///
/// Identifiant Drive : l'identifiant que Drive donne à un fichier ou à un dossier : ce qu'un listage rend, le dossier
/// où l'on dépose, ce que l'index de la sauvegarde garde de chaque dossier. Un texte opaque, non vide (Google n'en
/// publie pas la forme) ; lu à la porte de la réponse de Google ; `IdDrive::RACINE`, le dossier racine du compte
/// (`root`). Le nom de la racine de la sauvegarde (`PuppetPaie`) est un nom, pas un identifiant.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdDrive(std::borrow::Cow<'static, str>);

impl IdDrive {
    /// Le dossier racine du compte.
    pub const RACINE: IdDrive = IdDrive(std::borrow::Cow::Borrowed("root"));

    /// L'identifiant `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> socle::echec::R<IdDrive> {
        if texte.is_empty() {
            return Err(socle::refus!("Un identifiant Drive est vide."));
        }
        Ok(IdDrive(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// L'identifiant tel qu'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for IdDrive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IdDrive {
    type Error = Echec;
    fn try_from(s: String) -> socle::echec::R<IdDrive> {
        IdDrive::lire(&s)
    }
}

impl From<IdDrive> for String {
    fn from(i: IdDrive) -> String {
        i.0.into_owned()
    }
}

impl FichierDrive {
    /// Son identifiant, que Drive donne toujours a ce qu'il rend.
    fn id(&self) -> Result<IdDrive, ErreurGoogle> {
        self.id.clone().ok_or_else(|| ErreurGoogle::from(socle::fichiers::absent("id").reclasser(Classe::Manque)))
    }

    /// Son nom, que le listage demande.
    fn nom(&self) -> Result<String, ErreurGoogle> {
        self.name.clone().ok_or_else(|| ErreurGoogle::from(socle::fichiers::absent("name").reclasser(Classe::Manque)))
    }
}

/// UN LISTAGE DE DRIVE (`files.list`) : ses fichiers (Drive ecrit la liste, vide s'il n'y en a pas), et la page suivante
/// s'il y en a une. Une reponse de Google : une cle qu'il ajoute est ignoree a la porte.
#[derive(Debug, Deserialize)]
struct Listage {
    files: Vec<FichierDrive>,
    #[serde(rename = "nextPageToken")]
    page_suivante: Option<String>,
}
impl socle::forme::ReponseDUnTiers for Listage {}

impl Listage {
    /// La page suivante, quand Drive en annonce une.
    fn suite(&self) -> Option<String> {
        self.page_suivante.clone().filter(|p| !p.is_empty())
    }
}

/// Ce qui part pour creer un dossier (`files.create`) : son nom, son type, son parent, et sa marque s'il en porte une.
#[derive(Serialize)]
struct DossierACreer<'a> {
    name: &'a str,
    #[serde(rename = "mimeType")]
    type_mime: &'a str,
    parents: [&'a str; 1],
    #[serde(rename = "appProperties", skip_serializing_if = "Option::is_none")]
    marque: Option<&'a MarqueDuDossier>,
}

/// Ce qui part pour changer un dossier (`files.update`) : sa marque, ou sa mise a la corbeille (« set the boolean trashed
/// field to true » : `atelier/reference/sources/google-drive-api/google-drive-api-corbeille-20261124.txt`, « Move a
/// file to the trash »).
#[derive(Serialize)]
struct DossierAChanger<'a> {
    #[serde(rename = "appProperties", skip_serializing_if = "Option::is_none")]
    marque: Option<&'a MarqueDuDossier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trashed: Option<bool>,
}

/// Les metadonnees d'un premier depot (`files.create`, `multipart`) : le nom et le parent.
#[derive(Serialize)]
struct FichierACreer<'a> {
    name: &'a str,
    parents: [&'a str; 1],
}

/// `google.DRIVE_FICHIERS`.
pub const DRIVE_FICHIERS: Url = Url::du_moteur("https://www.googleapis.com/drive/v3/files");
/// `google.DRIVE_TELEVERSEMENT`.
pub const DRIVE_TELEVERSEMENT: Url = Url::du_moteur("https://www.googleapis.com/upload/drive/v3/files");
/// Le type d'un dossier chez Drive.
pub const DOSSIER_DRIVE: &str = "application/vnd.google-apps.folder";

/// `urlopen(..., timeout=120)` des appels Drive.
const DELAI_APPEL: std::time::Duration = std::time::Duration::from_secs(120);

/// LES NOUVELLES TENTATIVES (un « HTTP 500 : Internal Error » passager ne doit pas remonter a la personne). Google le dit pour l'API Drive
/// (`atelier/reference/sources/google-drive-api/`, LISEZ-MOI.md) : sur 500, 502, 503, 504 et 429, « use exponential backoff to
/// retry the request » (`google-drive-api-gerer-les-erreurs-20261020.txt`, « 429 errors », « 500, 502, 503, 504 errors ») ;
/// sur un 403 de limite de debit, « retry the upload » (`google-drive-api-televerser-20261020.txt`, « Handle media upload
/// errors ») ; et l'algorithme : attendre 1 s, puis 2 s, puis 4 s, chaque fois plus un hasard d'au plus 1 000 ms, « up to some
/// maximum number of retries » (`google-drive-api-limites-et-quotas-20261020.txt`, « Example algorithm »). Trois nouvelles
/// tentatives au plus : un appel qui echoue encore apres sept secondes d'attente est rendu, et la sauvegarde le reporte au
/// passage suivant (`sauvegarde.rs`).
pub const NOUVELLES_TENTATIVES: u32 = 3;

/// L'attente avant la premiere nouvelle tentative, en millisecondes (1 s, puis le double) ; le hasard ajoute en vaut au plus
/// autant.
const ATTENTE_DE_BASE_MS: u64 = 1000;

/// CE QU'UNE ERREUR DE GOOGLE DIT D'UN FICHIER QU'ON LUI DEMANDE, TROIS SORTES ET PAS PLUS (`sorte`) : la restauration
/// range chaque fichier par elle (`compagnie::restauration`). La sauvegarde n'en a pas besoin : elle ne retente que ce
/// que Google dit passager (`passagere`) et ne nomme que le Drive plein.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SorteDErreur {
    /// CE QUE GOOGLE DIT DE CE FICHIER-LA ET DE LUI SEUL (`RaisonDeGoogle::FichierRefuse`) : il ne descendra pas par
    /// cette voie, les autres si.
    DuFichier,
    /// Ce qui se retente : aucune reponse (la connexion, un delai, une reponse coupee), un 408, un 429, un 5xx, la limite
    /// de debit (`RaisonDeGoogle::LimiteDeDebit`).
    Passagere,
    /// TOUT LE RESTE (une autorisation qui ne vaut plus, un refus du point de jeton, une limite du projet, « domainPolicy »,
    /// un corps qui n'est pas de Google, tout 4xx que les textes ne disent pas d'un fichier) : rien de ce qui suit ne
    /// descendrait, la restauration s'arrete. `autorisation` : Google dit que l'autorisation ne vaut plus
    /// (`RaisonDeGoogle::AutorisationPerdue`, `PermissionManquante`, `JetonRefuse`), ce que leve « Relier le Drive ».
    Arret { autorisation: bool },
}

/// La sorte de l'erreur `e` (`SorteDErreur`), par son statut et la raison que Google donne (lue a la porte,
/// `google::traduire`), jamais par la phrase.
pub fn sorte(e: &ErreurGoogle) -> SorteDErreur {
    use ureq::http::StatusCode;
    match (e.raison, e.statut) {
        (Some(RaisonDeGoogle::AutorisationPerdue | RaisonDeGoogle::PermissionManquante | RaisonDeGoogle::JetonRefuse), _) => SorteDErreur::Arret { autorisation: true },
        (Some(RaisonDeGoogle::FichierRefuse), _) => SorteDErreur::DuFichier,
        (Some(RaisonDeGoogle::LimiteDeDebit), _) | (_, None) => SorteDErreur::Passagere,
        (_, Some(s)) if s.is_server_error() || s == StatusCode::REQUEST_TIMEOUT || s == StatusCode::TOO_MANY_REQUESTS => SorteDErreur::Passagere,
        (_, Some(_)) => SorteDErreur::Arret { autorisation: false },
    }
}

/// UNE ERREUR QUE GOOGLE DIT PASSAGERE, a retenter apres une attente (voir `NOUVELLES_TENTATIVES`) : 500, 502, 503, 504,
/// 429, la limite de debit (`RaisonDeGoogle::LimiteDeDebit`) (`google-drive-api-gerer-les-erreurs-20261020.txt`,
/// « 429 errors », « 500, 502, 503, 504 errors », « rateLimitExceeded », « userRateLimitExceeded » ;
/// `google-drive-api-televerser-20261020.txt`, « Handle media upload errors »).
pub fn passagere(e: &ErreurGoogle) -> bool {
    use ureq::http::StatusCode;
    let passagers = [StatusCode::INTERNAL_SERVER_ERROR, StatusCode::BAD_GATEWAY, StatusCode::SERVICE_UNAVAILABLE, StatusCode::GATEWAY_TIMEOUT, StatusCode::TOO_MANY_REQUESTS];
    e.raison == Some(RaisonDeGoogle::LimiteDeDebit) || e.statut.is_some_and(|s| passagers.contains(&s))
}

/// Une erreur de l'API ou de la configuration, avec sa classe (`Google` pour ce qui est deja traduit en francais ;
/// `CopieDeDeveloppement`, `FichierAbsent`, `SortieAbsente`... pour le reste ; aucune pour un refus ordinaire). La phrase
/// est ecrite pour etre lue.
#[derive(Debug, Clone)]
pub struct ErreurGoogle {
    pub echec: Echec,
    /// Le statut HTTP d'une reponse d'erreur de Google (rien d'autre n'en porte) : de quoi decider d'une nouvelle tentative.
    pub statut: Option<ureq::http::StatusCode>,
    /// Ce que Google a dit de l'erreur par sa raison, quand il l'a dit (`google::panne_de_google`).
    pub raison: Option<RaisonDeGoogle>,
    /// LA CONNEXION N'A PAS ABOUTI (`transport::Panne::Reseau` : aucun reseau, le nom de Google qui ne se resout pas, la
    /// connexion refusee ou coupee avant la reponse) : la sauvegarde et la restauration s'arretent la et reprennent au
    /// passage suivant. Un delai de lecture depasse ou une reponse coupee n'en sont pas : le reseau est la.
    pub injoignable: bool,
}

/// CE QUE GOOGLE DIT DE SON ERREUR PAR SA RAISON, reconnu a la porte dans sa reponse (`google::traduire`) : la phrase
/// que la compagnie lit, la sorte de l'erreur (`sorte`) et la cause que la sauvegarde en dit
/// (`compagnie::sauvegarde::cause_de`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaisonDeGoogle {
    /// `invalid_grant` (le point de jeton) : l'autorisation perdue ou expiree.
    AutorisationPerdue,
    /// « authError » : un 401 de l'API rendu malgre un jeton neuf (`Client::appel_brut`) ; « If this fails, direct the user
    /// through the OAuth flow » (l. 549-573).
    JetonRefuse,
    /// Un 403 « insufficient » : une permission qui manque a l'autorisation.
    PermissionManquante,
    /// `storageQuotaExceeded` : « This error occurs when the user reaches their storage limit »
    /// (`atelier/reference/sources/google-drive-api/google-drive-api-gerer-les-erreurs-20261020.txt`, l. 961-985).
    DrivePlein,
    /// Google dit que CE FICHIER-LA ne se donne pas : `fileNotDownloadable` (« Only files with binary content can be
    /// downloaded », l. 575-591), `appNotAuthorizedToFile` (« your app isn't on the ACL for the file », l. 627-645),
    /// `download_restricted_for_revision` (« the user cannot download a blob file revision », l. 715-731), `notFound`
    /// (« the user doesn't have read access to a file, or the file doesn't exist », l. 1150-1172).
    FichierRefuse,
    /// `rateLimitExceeded` ou `userRateLimitExceeded` : la limite de debit du projet ou du compte, a retenter apres une
    /// attente (« Use exponential backoff to retry the request », l. 889-1149).
    LimiteDeDebit,
}

impl RaisonDeGoogle {
    /// La phrase que la compagnie lit, pour une raison qui demande un geste de la compagnie ; aucune pour les autres, que
    /// la phrase de la panne dit (`transport::panne_dite`).
    pub fn phrase(self) -> Option<&'static str> {
        Some(match self {
            RaisonDeGoogle::JetonRefuse | RaisonDeGoogle::FichierRefuse | RaisonDeGoogle::LimiteDeDebit => return None,
            RaisonDeGoogle::AutorisationPerdue => concat!("Autorisation Google perdue ou expirée : le plus souvent, l'écran de consentement est resté en mode « Test », ou Google a révoqué le jeton au bout de 7 jours. Le passer « En production » dans la console, puis lier de nouveau le Drive (", droit::page!(MotsDePasse), ")."),
            RaisonDeGoogle::PermissionManquante => concat!("Permission refusée : l'autorisation en cours ne couvre pas cette action. Lier de nouveau le Drive (", droit::page!(MotsDePasse), ") pour redemander les permissions."),
            // Le remede : « Manage your storage in Drive, Gmail & Google Photos », « Buy more Google storage » (l. 979-985).
            RaisonDeGoogle::DrivePlein => "Le Drive du compte Google lié est plein : Google refuse d'y écrire. Faire de la place (Drive, Gmail, Google Photos) ou prendre plus d'espace chez Google ; la sauvegarde ne repart qu'ensuite.",
        })
    }
}

impl ErreurGoogle {
    #[track_caller]
    pub fn nouvelle(classe: Classe, message: impl Into<String>) -> ErreurGoogle {
        ErreurGoogle::from(socle::echec::erreur(classe, message))
    }

    /// Un refus de Google, traduit.
    #[track_caller]
    pub fn google(message: impl Into<String>) -> ErreurGoogle {
        ErreurGoogle::nouvelle(Classe::Google, message)
    }

    /// Un fichier local qui manque, ou ne se lit pas.
    #[track_caller]
    pub fn fichier(e: &std::io::Error, chemin: &Path) -> ErreurGoogle {
        ErreurGoogle::nouvelle(Classe::du_disque(e), socle::fichiers::panne_fichier(e, chemin))
    }
}

impl From<Echec> for ErreurGoogle {
    fn from(echec: Echec) -> Self {
        ErreurGoogle { echec, statut: None, raison: None, injoignable: false }
    }
}

/// Un fichier deja depose dans un dossier Drive (`Client.lister`).
#[derive(Debug, Clone, PartialEq)]
pub struct Distant {
    pub id: IdDrive,
    /// `md5Checksum`, calcule par Google ; absent pour un fichier Google Docs.
    pub md5: Option<EmpreinteMd5>,
    /// Sa taille ; absente pour un fichier Google Docs.
    pub octets: Option<socle::grandeurs::Octets>,
}

/// Ce que Drive rend d'un depot (`{id, name, webViewLink}`), plus `remplace`.
#[derive(Debug, Clone, PartialEq)]
pub struct Depose {
    pub id: Option<IdDrive>,
    pub nom: Option<String>,
    pub lien: Option<Url>,
    /// Vrai quand le contenu d'un fichier de meme nom a ete remplace au lieu d'un second depot.
    pub remplace: bool,
}

/// Ce que la sauvegarde, la restauration et la vue du Drive demandent a Drive. Il n'efface rien : la seule
/// suppression est a part (`Corbeille`), et ce qui recoit un `Drive` ne l'a pas.
pub trait Drive {
    /// `Client.compte` : l'adresse du compte autorise, lue sans reseau.
    fn compte(&self) -> Option<String>;
    /// `Client.chemin` : sous `depuis`, cree au besoin toute une suite de dossiers et rend le dernier.
    fn chemin(&mut self, depuis: &IdDrive, noms: &[&str]) -> Result<IdDrive, ErreurGoogle>;
    /// `Client.lister` : les FICHIERS deja deposes dans un dossier, par nom, homonymes compris ; les sous-dossiers
    /// sont ecartes.
    fn lister(&mut self, parent: &IdDrive) -> Result<FichiersDuDossier, ErreurGoogle>;
    /// `Client.televerser` : depose un fichier. `connu` : le fichier de meme nom que `lister` a trouve dans ce dossier ;
    /// s'il y en a un, son contenu est REMPLACE (`Depose::remplace`, meme identifiant, meme lien), sinon le fichier est
    /// CREE. Le client ne cherche pas lui-meme (une recherche par nom seul confondrait un dossier et un fichier, et
    /// ne tiendrait pas compte de ce que `lister` vient de dire) : la decision est celle de `lister`, la meme que
    /// celle de la comparaison des empreintes.
    /// Un fichier disparu entre-temps est un `FichierAbsent`.
    fn televerser(&mut self, fichier: &Path, parent: &IdDrive, nom: Option<&str>, connu: Option<&Distant>) -> Result<Depose, ErreurGoogle>;
    /// Les SOUS-DOSSIERS d'un dossier, chacun son nom, son identifiant et sa marque, dans l'ordre ou Drive les rend,
    /// homonymes compris (la restauration les refuse plutot que d'en choisir un). Ne cree rien : c'est ce qui distingue
    /// la recherche de `chemin`, qui cree ce qui manque.
    fn sous_dossiers(&mut self, parent: &IdDrive) -> Result<Vec<SousDossier>, ErreurGoogle>;
    /// Le contenu d'un fichier, tel que Drive le sert (`alt=media`). La restauration le compare a `md5Checksum` avant
    /// d'ecrire quoi que ce soit.
    fn telecharger(&mut self, id: &IdDrive) -> Result<Vec<u8>, ErreurGoogle>;
    /// Cree le dossier `nom` sous `parent`, avec sa marque, et rend son identifiant.
    fn creer_dossier(&mut self, nom: &str, parent: &IdDrive, marque: &MarqueDuDossier) -> Result<IdDrive, ErreurGoogle>;
    /// Pose sur le dossier `id` ce que `marque` dit ; une cle qu'elle ne dit pas reste telle quelle.
    fn marquer(&mut self, id: &IdDrive, marque: &MarqueDuDossier) -> Result<(), ErreurGoogle>;
    /// Le dossier `id` est-il en place : il existe, et ni lui ni un dossier qui le porte n'est a la corbeille ? En place,
    /// avec sa marque ; sinon retire (`DossierEnPlace`).
    fn en_place(&mut self, id: &IdDrive) -> Result<DossierEnPlace, ErreurGoogle>;
}

/// LA CORBEILLE DU DRIVE, A PART DU CLIENT : un `Client` (la sauvegarde, la restauration, la vue) n'a pas de
/// quoi effacer, et aucun `use` ne le lui donne. Une corbeille se fait d'une `Autorisation` (le jeton scelle, que seul
/// `routes::coffre` lit), et `routes::coffre` ne la fait qu'apres le mot de passe du logiciel, pour le seul geste qui
/// supprime un dossier (`routes::drive`).
pub struct Corbeille {
    client: Client,
}

impl Corbeille {
    /// La corbeille du compte que `autorisation` dit. Aucun appel reseau.
    pub fn nouvelle(autorisation: Autorisation, adresses: Adresses) -> Corbeille {
        Corbeille { client: Client::nouveau(autorisation, adresses) }
    }

    /// Le Drive du meme compte, pour relire ce qu'il porte avant de rien y mettre.
    pub fn drive(&mut self) -> &mut Client {
        &mut self.client
    }

    /// Met `id` (un dossier : tout ce qu'il porte) a la corbeille de Google, d'ou on le sort pendant 30 jours.
    pub fn mettre(&mut self, id: &IdDrive) -> Result<(), ErreurGoogle> {
        self.client.changer(id, &DossierAChanger { marque: None, trashed: Some(true) })
    }
}

/// Les trois adresses que le client appelle. Les vraies par defaut ; la preuve pointe sur un
/// serveur local (`http://127.0.0.1:port/...`).
#[derive(Debug, Clone)]
pub struct Adresses {
    pub jetons: Url,
    pub fichiers: Url,
    pub televersement: Url,
}

impl Adresses {
    /// Les adresses de Google.
    pub fn de_google() -> Adresses {
        Adresses { jetons: JETONS, fichiers: DRIVE_FICHIERS, televersement: DRIVE_TELEVERSEMENT }
    }

    /// Les adresses d'un Google qui repond a `base` (un serveur local).
    pub fn de_la_base(base: &Url) -> Adresses {
        Adresses { jetons: crate::google::jetons_de_la_base(base), fichiers: base.joindre("/drive/v3/files"), televersement: base.joindre("/upload/drive/v3/files") }
    }
}

/// CE QUE LE CLIENT RECOIT de l'appelant, qui l'a lu sur le poste (le coffre, la cle du poste) : l'application, le jeton
/// de rafraichissement scelle (aucun : le compte n'est pas lie ; ou la phrase qui dit pourquoi il ne se lit pas),
/// l'adresse du compte. Ce module n'ouvre jamais le coffre.
pub struct Autorisation {
    pub application: Application,
    pub rafraichissement: Result<Option<socle::secret::Secret>, ErreurGoogle>,
    pub compte: Option<String>,
}

/// Le jeton d'acces ne vit qu'en memoire.
pub struct Client {
    application: Application,
    rafraichissement: Result<Option<socle::secret::Secret>, ErreurGoogle>,
    compte: Option<String>,
    acces: Option<socle::secret::Secret>,
    adresses: Adresses,
}

impl Client {
    /// Le client du Drive, avec ce que l'appelant a lu (`Autorisation`). Aucun appel reseau.
    pub fn nouveau(autorisation: Autorisation, adresses: Adresses) -> Client {
        Client {
            application: autorisation.application,
            rafraichissement: autorisation.rafraichissement,
            compte: autorisation.compte,
            acces: None,
            adresses,
        }
    }

    // ------------------------------------------------------------- transport

    /// `Client.jeton_acces` : le jeton d'acces, demande a Google au premier appel.
    pub fn jeton_acces(&mut self) -> Result<socle::secret::Secret, ErreurGoogle> {
        if let Some(a) = self.acces.as_ref().filter(|a| !a.devoiler().is_empty()) {
            return Ok(a.clone());
        }
        // AUCUNE AUTORISATION A RENOUVELER (aucun jeton de rafraichissement) : le compte est a lier, comme une autorisation
        // perdue (`SorteDErreur::Autorisation`). Un refus du point de jeton garde ce que Google en dit (`google::traduire` :
        // `invalid_grant` seul est l'autorisation perdue ; un `invalid_client`, la page d'un relais gardent leur sorte).
        let Some(rafraichissement) = self.rafraichissement.clone()?.filter(|r| !r.devoiler().is_empty()) else {
            return Err(ErreurGoogle {
                raison: Some(RaisonDeGoogle::AutorisationPerdue),
                ..ErreurGoogle::google(concat!("Compte Google pas encore lié : « Lier le Drive », dans ", droit::page!(Drive), "."))
            });
        };
        let acces = jeton_par_rafraichissement(&self.adresses.jetons, &self.application, &rafraichissement, DELAI_APPEL.min(std::time::Duration::from_secs(60)))??;
        self.acces = Some(acces.clone());
        Ok(acces)
    }

    /// `Client.appel` : GET, ou POST si des donnees sont fournies, ou `methode`. Rend la reponse lue en sa forme `T`.
    ///
    /// UN JETON D'ACCES NE VIT QU'UNE HEURE (3600 s) : garde pour la vie du client, une sauvegarde de plus
    /// d'une heure recevrait des 401 pour chaque fichier restant. Un 401 fait donc oublier le jeton, en demande
    /// un autre (rafraichissement) et recommence UNE fois ; un second 401 est rendu comme une erreur ordinaire.
    fn appel<T: socle::forme::ReponseDUnTiers>(&mut self, url: &Url, donnees: Option<&[u8]>, content_type: Option<&str>, methode: Option<&str>) -> Result<T, ErreurGoogle> {
        let brut = self.appel_brut(url, donnees, content_type, methode)?;
        lue(brut, "Google Drive a rendu une réponse illisible.").map_err(|m| ErreurGoogle::from(m.reclasser(Classe::Google)))
    }

    /// `appel` sans lecture du JSON : les octets de la reponse, tels quels (le contenu d'un fichier, `telecharger`). Le
    /// meme 401 rattrape une fois ; une erreur passagere (5xx, 429, limite de debit) se retente jusqu'a
    /// `NOUVELLES_TENTATIVES` fois, apres 1 s, 2 s puis 4 s, plus un hasard (`passagere`, la page de Google citee la).
    pub fn appel_brut(&mut self, url: &Url, donnees: Option<&[u8]>, content_type: Option<&str>, methode: Option<&str>) -> Result<Vec<u8>, ErreurGoogle> {
        let mut tentative = 0;
        loop {
            let r = match self.appel_une_fois(url, donnees, content_type, methode) {
                Err(e) if e.statut == Some(ureq::http::StatusCode::UNAUTHORIZED) => {
                    self.acces = None;
                    self.appel_une_fois(url, donnees, content_type, methode)
                }
                autre => autre,
            };
            match r {
                Err(e) if passagere(&e) && tentative < NOUVELLES_TENTATIVES => {
                    // L'attente avant de retenter fait partie du reseau : hors de la marche (`socle::marche`).
                    let ms = attente(ATTENTE_DE_BASE_MS, tentative)?;
                    socle::marche::dehors(|| std::thread::sleep(std::time::Duration::from_millis(ms)));
                    tentative += 1;
                }
                autre => return autre,
            }
        }
    }

    fn appel_une_fois(&mut self, url: &Url, donnees: Option<&[u8]>, content_type: Option<&str>, methode: Option<&str>) -> Result<Vec<u8>, ErreurGoogle> {
        let autorisation = format!("Bearer {}", self.jeton_acces()?.devoiler());
        let entetes = [("Authorization", autorisation.as_str())];
        let requete = Requete { donnees, content_type, entetes: &entetes, methode, ..Requete::get(url, DELAI_APPEL) };
        match envoyer(&requete) {
            Ok((brut, _)) => Ok(brut),
            Err(panne) => Err(panne_de_google(crate::transport::CeQuOnFaisait::Sauvegarder, url, panne)),
        }
    }

    // ----------------------------------------------------------------- Drive

    /// `Client.dossier` : l'identifiant du dossier `nom` sous `parent`, cree s'il n'existe pas.
    pub fn dossier(&mut self, nom: &str, parent: &IdDrive) -> Result<IdDrive, ErreurGoogle> {
        let requete = format!(
            "name = '{}' and mimeType = '{}' and '{}' in parents and trashed = false",
            echapper(nom),
            DOSSIER_DRIVE,
            parent
        );
        let url = self.adresses.fichiers.joindre(&format!(
            "?{}",
            encoder(&[("q", requete), ("fields", "files(id,name)".into()), ("pageSize", "10".into())])
        ));
        let trouves: Listage = self.appel(&url, None, None, None)?;
        if let Some(premier) = trouves.files.first() {
            return premier.id();
        }
        self.creer(nom, parent, None)
    }

    /// Cree le dossier `nom` sous `parent`, avec sa marque s'il en porte une.
    fn creer(&mut self, nom: &str, parent: &IdDrive, marque: Option<&MarqueDuDossier>) -> Result<IdDrive, ErreurGoogle> {
        let corps = socle::json_ascii::dumps(&DossierACreer { name: nom, type_mime: DOSSIER_DRIVE, parents: [parent.texte()], marque }, None, false, false);
        let url = self.adresses.fichiers.clone();
        let cree: FichierDrive = self.appel(&url, Some(corps.as_bytes()), Some("application/json"), None)?;
        cree.id()
    }

    /// Change `id` (`files.update`, PATCH de ses metadonnees) : `changement` dit quoi.
    fn changer(&mut self, id: &IdDrive, changement: &DossierAChanger<'_>) -> Result<(), ErreurGoogle> {
        let corps = socle::json_ascii::dumps(changement, None, false, false);
        let url = self.adresses.fichiers.joindre(&format!("/{}?{}", socle::html::pourcent(id.texte(), ""), encoder(&[("fields", "id".into())])));
        let _: FichierDrive = self.appel(&url, Some(corps.as_bytes()), Some("application/json"), Some("PATCH"))?;
        Ok(())
    }
}

/// L'apostrophe se protege dans la requete `q`.
///
/// La barre oblique inverse se protege AUSSI (`\\`), comme la syntaxe de `q` l'exige : sans cela, un nom
/// qui en porte une donnerait une requete que Drive refuse.
fn echapper(nom: &str) -> String {
    nom.replace('\\', "\\\\").replace('\'', "\\'")
}

/// La taille d'un fichier (`size`, que Drive ecrit en texte).
fn octets_de(t: &str) -> Result<socle::grandeurs::Octets, ErreurGoogle> {
    t.trim().parse::<u64>().map(socle::grandeurs::Octets::lue).map_err(|e| ErreurGoogle::from(socle::echec::refus_avec(socle::mots!("Google Drive a rendu une taille illisible."), socle::echec::Lieu { detail: Some(format!("{} : {}", t, e)), ..socle::echec::Lieu::default() }).reclasser(Classe::Illisible)))
}

/// Des aleas du systeme ; un systeme qui n'en donne pas refuse.
fn aleas(o: &mut [u8]) -> Result<(), ErreurGoogle> {
    getrandom::fill(o).map_err(|e| ErreurGoogle::nouvelle(Classe::Disque, format!("Le système ne donne pas d'aléas : {}.", e)))
}

/// L'attente avant la nouvelle tentative `n` (0 pour la premiere) : `base * 2^n` plus un hasard d'au plus `base`
/// (« wait 1 + random_number_milliseconds », puis 2, puis 4 : `google-drive-api-limites-et-quotas-20261020.txt`).
fn attente(base: u64, n: u32) -> Result<u64, ErreurGoogle> {
    let mut o = [0u8; 2];
    aleas(&mut o)?;
    let hasard = u64::from(u16::from_le_bytes(o)) * base / u64::from(u16::MAX);
    Ok(base.saturating_mul(1 << n.min(6)) + hasard)
}

/// Seize octets tirés au hasard, en hexadécimal.
fn hasard_hex() -> Result<String, ErreurGoogle> {
    let mut o = [0u8; 16];
    aleas(&mut o)?;
    Ok(o.iter().map(|b| format!("{:02x}", b)).collect())
}

/// Le corps `multipart/related` d'un premier depot (`Client.televerser`) : les metadonnees JSON,
/// puis le contenu. Rend (corps, frontiere).
pub fn corps_multipart(nom: &str, parent: &IdDrive, type_mime: &str, contenu: &[u8], frontiere: &str) -> Vec<u8> {
    let meta = socle::json_ascii::dumps(&FichierACreer { name: nom, parents: [parent.texte()] }, None, false, false);
    let mut corps = Vec::with_capacity(contenu.len() + 512);
    corps.extend_from_slice(b"--");
    corps.extend_from_slice(frontiere.as_bytes());
    corps.extend_from_slice(b"\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n");
    corps.extend_from_slice(meta.as_bytes());
    corps.extend_from_slice(b"\r\n--");
    corps.extend_from_slice(frontiere.as_bytes());
    corps.extend_from_slice(format!("\r\nContent-Type: {}\r\n\r\n", type_mime).as_bytes());
    corps.extend_from_slice(contenu);
    corps.extend_from_slice(b"\r\n--");
    corps.extend_from_slice(frontiere.as_bytes());
    corps.extend_from_slice(b"--\r\n");
    corps
}

impl Drive for Client {
    fn compte(&self) -> Option<String> {
        self.compte.clone()
    }

    fn chemin(&mut self, depuis: &IdDrive, noms: &[&str]) -> Result<IdDrive, ErreurGoogle> {
        let mut parent = depuis.clone();
        for nom in noms {
            parent = self.dossier(nom, &parent)?;
        }
        Ok(parent)
    }

    fn lister(&mut self, parent: &IdDrive) -> Result<FichiersDuDossier, ErreurGoogle> {
        let mut fichiers = FichiersDuDossier::default();
        let mut page: Option<String> = None;
        loop {
            let mut champs = vec![
                ("q", format!("'{}' in parents and trashed = false", parent)),
                ("fields", "nextPageToken,files(id,name,md5Checksum,size,mimeType)".to_string()),
                ("pageSize", "200".to_string()),
            ];
            if let Some(p) = &page {
                champs.push(("pageToken", p.clone()));
            }
            let url = self.adresses.fichiers.joindre(&format!("?{}", encoder(&champs)));
            let r: Listage = self.appel(&url, None, None, None)?;
            for f in &r.files {
                if f.type_mime.as_deref() == Some(DOSSIER_DRIVE) {
                    continue;
                }
                let octets = f.size.as_deref().filter(|t| !t.is_empty()).map(octets_de).transpose()?;
                fichiers.ajouter(f.nom()?, Distant { id: f.id()?, md5: f.md5.clone(), octets });
            }
            page = r.suite();
            if page.is_none() {
                return Ok(fichiers);
            }
        }
    }

    fn televerser(&mut self, fichier: &Path, parent: &IdDrive, nom: Option<&str>, connu: Option<&Distant>) -> Result<Depose, ErreurGoogle> {
        let nom: String = match nom.filter(|n| !n.is_empty()) {
            Some(n) => n.to_string(),
            None => fichier
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .ok_or_else(|| ErreurGoogle::from(socle::echec::refus_avec(socle::mots!("Un fichier à déposer n'a pas de nom."), socle::echec::Lieu { chemin: Some(fichier.to_string_lossy().into_owned()), ..socle::echec::Lieu::default() }).reclasser(Classe::Illisible)))?,
        };
        // Un type que l'extension ne dit pas : des octets (RFC 2046, `application/octet-stream`).
        let type_mime = match crate::envoi::type_devine(&nom) {
            Some(t) => t,
            None => "application/octet-stream",
        };

        if let Some(distant) = connu {
            let url = self.adresses.televersement.joindre(&format!(
                "/{}?{}",
                distant.id,
                encoder(&[("uploadType", "media".into()), ("fields", "id,name,webViewLink".into())])
            ));
            let contenu = disque::fichiers::octets(fichier).map_err(|e| ErreurGoogle::fichier(&e, fichier))?;
            let r: FichierDrive = self.appel(&url, Some(&contenu), Some(type_mime), Some("PATCH"))?;
            let mut depose = depose_de(r);
            depose.remplace = true;
            return Ok(depose);
        }

        let frontiere = format!("----{}", hasard_hex()?);
        let contenu = disque::fichiers::octets(fichier).map_err(|e| ErreurGoogle::fichier(&e, fichier))?;
        let corps = corps_multipart(&nom, parent, type_mime, &contenu, &frontiere);
        let url = self.adresses.televersement.joindre(&format!(
            "?{}",
            encoder(&[("uploadType", "multipart".into()), ("fields", "id,name,webViewLink".into())])
        ));
        let r: FichierDrive = self.appel(&url, Some(&corps), Some(&format!("multipart/related; boundary={}", frontiere)), None)?;
        Ok(depose_de(r))
    }

    fn sous_dossiers(&mut self, parent: &IdDrive) -> Result<Vec<SousDossier>, ErreurGoogle> {
        let mut dossiers = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut champs = vec![
                ("q", format!("'{}' in parents and mimeType = '{}' and trashed = false", parent, DOSSIER_DRIVE)),
                ("fields", "nextPageToken,files(id,name,appProperties)".to_string()),
                ("pageSize", "200".to_string()),
            ];
            if let Some(p) = &page {
                champs.push(("pageToken", p.clone()));
            }
            let url = self.adresses.fichiers.joindre(&format!("?{}", encoder(&champs)));
            let r: Listage = self.appel(&url, None, None, None)?;
            for f in &r.files {
                dossiers.push(SousDossier { nom: f.nom()?, id: f.id()?, marque: f.marque.clone() });
            }
            page = r.suite();
            if page.is_none() {
                return Ok(dossiers);
            }
        }
    }

    fn telecharger(&mut self, id: &IdDrive) -> Result<Vec<u8>, ErreurGoogle> {
        // Un identifiant Drive ne porte que des lettres, des chiffres, `-` et `_` ; il s'encode quand meme, on ne
        // fabrique pas un chemin d'URL avec ce qu'un serveur a rendu.
        let url = self.adresses.fichiers.joindre(&format!("/{}?{}", socle::html::pourcent(id.texte(), ""), encoder(&[("alt", "media".into())])));
        self.appel_brut(&url, None, None, None)
    }

    fn creer_dossier(&mut self, nom: &str, parent: &IdDrive, marque: &MarqueDuDossier) -> Result<IdDrive, ErreurGoogle> {
        self.creer(nom, parent, Some(marque))
    }

    fn marquer(&mut self, id: &IdDrive, marque: &MarqueDuDossier) -> Result<(), ErreurGoogle> {
        self.changer(id, &DossierAChanger { marque: Some(marque), trashed: None })
    }

    fn en_place(&mut self, id: &IdDrive) -> Result<DossierEnPlace, ErreurGoogle> {
        // `trashed` : « Whether the file was trashed, either explicitly or from a trashed parent folder »
        // (`google-drive-api-corbeille-20261124.txt`, « Determine a trashed file's properties »). Un 404 : il n'existe plus.
        let url = self.adresses.fichiers.joindre(&format!("/{}?{}", socle::html::pourcent(id.texte(), ""), encoder(&[("fields", "trashed,appProperties".into())])));
        match self.appel::<EtatDuDossier>(&url, None, None, None) {
            Ok(f) if f.trashed => Ok(DossierEnPlace::Retire),
            Ok(f) => Ok(DossierEnPlace::EnPlace(f.marque)),
            Err(e) if e.statut == Some(ureq::http::StatusCode::NOT_FOUND) => Ok(DossierEnPlace::Retire),
            Err(e) => Err(e),
        }
    }
}

fn depose_de(r: FichierDrive) -> Depose {
    Depose { id: r.id, nom: r.name, lien: r.lien, remplace: false }
}
