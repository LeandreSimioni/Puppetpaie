//! La releve des retours des organismes et le client qui leur parle (net-entreprises pour la DSN, l'Urssaf pour la DPAE).
//!
//! RELEVER EST UNE LECTURE : on archive sans rien demander a personne, aucune seance n'est exigee, rien
//! n'est applique. L'archive brute est la piece justificative : elle est ecrite avant toute analyse. Un 404
//! sur une tranche veut dire << rien sur cette tranche >>, tout autre refus arrete (atelier/AGENTS.md, regle 5).
//!
//! CE MODULE NE CHERCHE JAMAIS UN SECRET (regle 3) : `Client` recoit le mot de passe, que `moteur` prend a
//! la variable d'environnement du service ou au coffre. Le mot de passe sert le temps de l'authentification
//! (`transport::authentifier`), n'est ni journalise, ni affiche, ni renvoye.
//!
//! La releve obeit au branchement : le simulateur pose les retours des depots joues, sans reseau (`rattacher_simulation`) ;
//! le message ne releve rien. Ce qu'elle trouve en chemin et qui touche a la compagnie (les incidents des retours, les
//! attestations France Travail a ranger) va dans les suites (`suites::Suites`).

use socle::secret::Secret;
use droit::fiche::Lue as _;
use std::path::{Path, PathBuf};

use droit::contexte::{Contexte, EffectifEcrit, FichierEffectifs, TypeDeParametreNeores};
use std::collections::BTreeMap;
use socle::echec::R;
use socle::fichiers::CheminRelatif;
use socle::mois::Annee;
use socle::echec::erreur;
use socle::echec::{Classe, Echec};
use crate::retours::{Annonce, CleDuRetour, Depot, IdDeFlux, NatureDuRetour, StatutDuRetour, Verdict};
use socle::date::Jour;
use socle::grandeurs::Effectif;
use socle::paris::Moment;
use socle::garde_reseau::Url;

use crate::branchement::Branchement;
use crate::journal::{Acte, Ligne, RetourOrganisme};
use crate::suites::Suites;

/// `AAAAMMJJ-HHMMSS` d'un instant, a l'heure de Paris.
fn horodatage_archive(instant: socle::paris::Moment) -> String {
    let c = socle::paris::ecrit::compacte::texte(instant);
    format!("{}-{}", &c[..8], &c[8..])
}

// -------------------------------------------------------------------- les pannes

/// Une panne de la plate-forme : `crate::transport::EchecApi` (son refus, et le statut HTTP quand il y en a un).
pub use crate::transport::EchecApi as Panne;

/// Une panne sans statut HTTP.
#[track_caller]
fn panne(classe: Classe, message: String) -> Panne {
    Panne::from(socle::echec::erreur(classe, message))
}

/// Une liste que la plate-forme rend et qui ne se lit pas : sa classe, ou `Illisible` quand le refus n'en dit pas.
fn de_lecture(e: Echec) -> Panne {
    let classe = match e.classe {
        Some(c) => c,
        None => Classe::Illisible,
    };
    Panne::from(e.reclasser(classe))
}

// ----------------------------------------------------------------------- le client

pub const SERVICE_DSN_REGIME_GENERAL: &str = "25";
pub const SERVICE_DSN_REGIME_GENERAL_TEST: &str = "97";

/// Les adresses d'un service (`netentreprises.ADRESSES`, `dpae_api.ADRESSES_DPAE`).
#[derive(Clone)]
pub struct Adresses {
    pub authentification: Url,
    pub retours: Url,
    pub retours_flux: Url,
    pub depot: Url,
    pub service: Option<String>,
}

/// LA PLATE-FORME DE NET-ENTREPRISES a laquelle le client de la DSN parle : la production, ou la plate-forme d'essai de
/// l'editeur (rien n'y est declare). Une liste du logiciel, ecrite `production`, `editeur` (la ligne de commande la
/// nomme ainsi, `NOMS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvironnementNetEntreprises {
    Production,
    Editeur,
}

impl EnvironnementNetEntreprises {
    /// Leurs noms, dans l'ordre, tels que la ligne de commande les propose.
    pub const NOMS: &'static [&'static str] = &["production", "editeur"];

    /// Son nom.
    pub fn nom(self) -> &'static str {
        match self {
            EnvironnementNetEntreprises::Production => "production",
            EnvironnementNetEntreprises::Editeur => "editeur",
        }
    }

    /// La plate-forme que `texte` nomme ; un autre texte se refuse en le nommant.
    pub fn lire(texte: &str) -> R<EnvironnementNetEntreprises> {
        match texte {
            "production" => Ok(EnvironnementNetEntreprises::Production),
            "editeur" => Ok(EnvironnementNetEntreprises::Editeur),
            autre => Err(erreur(Classe::Illisible, format!("environnement inconnu : '{}'", autre))),
        }
    }
}

impl std::fmt::Display for EnvironnementNetEntreprises {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

fn adresses_dsn(environnement: EnvironnementNetEntreprises) -> Adresses {
    // L'atelier seulement : un faux net-entreprises local (`redirection`). Le service reste celui de l'environnement.
    #[cfg(feature = "atelier")]
    if let Some(b) = crate::redirection::base(crate::redirection::VARIABLE_DSN) {
        let service = match environnement {
            EnvironnementNetEntreprises::Editeur => SERVICE_DSN_REGIME_GENERAL_TEST,
            EnvironnementNetEntreprises::Production => SERVICE_DSN_REGIME_GENERAL,
        };
        return Adresses {
            authentification: b.joindre("/authentifier/"),
            retours: b.joindre("/lister-retours-declarant/1.0/"),
            retours_flux: b.joindre("/lister-retours-flux/1.0/"),
            depot: b.joindre("/deposer-dsn/1.0/"),
            service: Some(service.into()),
        };
    }
    let (auth, hote_consultation, depot, service) = match environnement {
        EnvironnementNetEntreprises::Production => (
            Url::du_moteur("https://services.net-entreprises.fr/authentifier/1.0/"),
            Url::du_moteur("https://consultation.dsnrg.net-entreprises.fr"),
            Url::du_moteur("https://depot.dsnrg.net-entreprises.fr/deposer-dsn/1.0/"),
            SERVICE_DSN_REGIME_GENERAL,
        ),
        EnvironnementNetEntreprises::Editeur => (
            Url::du_moteur("https://test-services.net-entreprises.fr/authentifier/1.0/"),
            Url::du_moteur("https://consultation-edit.dsnrg.net-entreprises.fr"),
            Url::du_moteur("https://depot-edit.dsnrg.net-entreprises.fr/deposer-dsn/1.0/"),
            SERVICE_DSN_REGIME_GENERAL_TEST,
        ),
    };
    Adresses {
        authentification: auth,
        retours: hote_consultation.joindre("/lister-retours-declarant/1.0/"),
        retours_flux: hote_consultation.joindre("/lister-retours-flux/1.0/"),
        depot,
        service: Some(service.into()),
    }
}

/// LE SERVICE DE L'AUTHENTIFICATION A LA DPAE : « Pour un déclarant ou tiers déclarant, il convient de paramétrer le
/// service 25. Pour un concentrateur, le service 98 doit être paramétré. » (FAQ de l'API DPAE,
/// `atelier/reference/norme-dpae/5493-API-DPAE-FAQ.pdf`, « Quel service faut-il paramétrer dans le module API ? »). Une
/// compagnie declare pour elle-meme : c'est 25. Sans lui, l'Urssaf repond 404 a l'authentification.
const SERVICE_DPAE_DU_DECLARANT: &str = "25";

fn adresses_dpae(compte: Option<&droit::fiche::ApiDpae>) -> Adresses {
    // Le service que la fiche dit (un concentrateur dit le sien) ; une compagnie n'en dit pas : celui du declarant.
    let service = match compte.and_then(|c| c.service.dite()).filter(|s| !s.is_empty()) {
        Some(s) => Some(s.clone()),
        None => Some(SERVICE_DPAE_DU_DECLARANT.to_string()),
    };
    // L'atelier seulement : un faux Urssaf local (`redirection`).
    #[cfg(feature = "atelier")]
    if let Some(b) = crate::redirection::base(crate::redirection::VARIABLE_DPAE) {
        return Adresses {
            authentification: b.joindre("/authentifier_dpae"),
            retours: b.joindre("/lister-retours-declarant/1.0/"),
            retours_flux: b.joindre("/lister-retours-flux/1.0/"),
            depot: b.joindre("/deposer-dsn/1.0/"),
            service,
        };
    }
    Adresses {
        authentification: Url::du_moteur("https://mon.urssaf.fr/authentifier_dpae"),
        retours: Url::du_moteur("https://consultation.dpae-edi.urssaf.fr/lister-retours-declarant/1.0/"),
        retours_flux: Url::du_moteur("https://consultation.dpae-edi.urssaf.fr/lister-retours-flux/1.0/"),
        depot: Url::du_moteur("https://depot.dpae-edi.urssaf.fr/deposer-dsn/1.0/"),
        service,
    }
}

/// `netentreprises.Client` et `dpae_api.ClientDpae`.
pub struct Client {
    /// Le canal de l'organisme auquel ce client parle : ses pannes le nomment (`transport::panne_dite`).
    pub canal: CanalDesRetours,
    pub adresses: Adresses,
    pub jeton: Option<Secret>,
    pub declarant: crate::transport::Identite,
    motdepasse: Option<Secret>,
    majuscules: bool,
}

impl Client {
    /// `Client(ctx, environnement, motdepasse=...)` : le compte net-entreprises de la DSN.
    pub fn dsn(ctx: &Contexte, environnement: EnvironnementNetEntreprises, motdepasse: Option<Secret>) -> Client {
        let declarant = crate::transport::declarant(&ctx.entreprise);
        Client {
            canal: CanalDesRetours::Dsn,
            adresses: adresses_dsn(environnement),
            jeton: None,
            declarant,
            motdepasse,
            majuscules: false,
        }
    }

    /// `ClientDpae(ctx, majuscules, motdepasse)` : le compte Urssaf, qui n'est pas celui de la DSN.
    pub fn dpae(ctx: &Contexte, majuscules: bool, motdepasse: Option<Secret>) -> Client {
        // Sans compte DPAE dit, le declarant est l'entreprise, sans nom ni prenom, et le service n'est pas dit.
        let compte = ctx.entreprise.api_dpae.dite();
        let siret = compte.and_then(|c| c.siret.dite()).or_else(|| ctx.entreprise.siret.dite()).cloned();
        Client {
            canal: CanalDesRetours::Dpae,
            adresses: adresses_dpae(compte),
            jeton: None,
            declarant: crate::transport::Identite { siret, nom: compte.and_then(|c| c.nom.en_texte()), prenom: compte.and_then(|c| c.prenom.en_texte()) },
            motdepasse,
            majuscules,
        }
    }

    /// Le mot de passe que l'appelant a donne (le moteur le prend a l'environnement ou au coffre) : le client n'en
    /// cherche aucun.
    fn secret(&self) -> Option<&Secret> {
        self.motdepasse.as_ref().filter(|m| !m.devoiler().is_empty())
    }

    /// `ClientDpae.verifier_identifiants` : ce qui ferait echouer la connexion MtoM. Le mot de passe ne
    /// quitte pas le client : on ne sait que s'il porte un `@`.
    pub fn verifier_identifiants(&self) -> Result<Vec<String>, Echec> {
        let arobase = self.secret().is_some_and(|m| m.devoiler().contains('@'));
        crate::depot::identifiants(&self.declarant, arobase)
    }

    /// `Client.authentifier` : ouvre une session. Le mot de passe ne survit pas a cet appel.
    pub fn authentifier(&mut self) -> Result<(), Panne> {
        let mdp = self.secret().map(|m| if self.majuscules { m.transforme(str::to_uppercase) } else { m.clone() });
        let session = crate::transport::authentifier(&crate::transport::Authentification {
            canal: self.canal,
            url: &self.adresses.authentification,
            declarant: &self.declarant,
            motdepasse: mdp.as_ref(),
            service: self.adresses.service.as_deref(),
            jeton: self.jeton.as_ref(),
        })?;
        self.jeton = Some(session.jeton);
        Ok(())
    }

    pub fn assurer_session(&mut self) -> Result<(), Panne> {
        // Un jeton vide n'ouvre pas de session.
        if !self.jeton.as_ref().is_some_and(|j| !j.devoiler().is_empty()) {
            self.authentifier()?;
        }
        Ok(())
    }

    fn appel(&self, url: &Url) -> Result<(Vec<u8>, crate::transport::Entetes), Panne> {
        Ok(crate::transport::appeler(self.canal, url, self.jeton.as_ref())?)
    }

    /// La consultation d'une plage.
    fn consulter(&mut self, base: &Url, debut: Moment, fin: Option<Moment>) -> Result<Vec<u8>, Panne> {
        self.assurer_session()?;
        Ok(crate::transport::consulter(self.canal, base, self.jeton.as_ref(), debut, fin)?)
    }

    pub fn lister_retours(&mut self, debut: Moment, fin: Moment) -> Result<Vec<Annonce>, Panne> {
        let base = self.adresses.retours.clone();
        let brut = self.consulter(&base, debut, Some(fin))?;
        crate::retours::liste_retours_d_octets(&brut).map_err(de_lecture)
    }

    /// `Client.lister_depots` : les depots que net-entreprises a vus sur une plage. L'adresse est celle de la consultation
    /// des retours, dont seul le service change (`lister-depots/1.0/` au lieu de `lister-retours-declarant/1.0/`).
    pub fn lister_depots(&mut self, debut: Moment, fin: Moment) -> Result<Vec<Depot>, Panne> {
        let base = Url::lire(&self.adresses.retours.texte().replace("lister-retours-declarant", "lister-depots"))?;
        let brut = self.consulter(&base, debut, Some(fin))?;
        crate::retours::liste_depots_d_octets(&brut).map_err(de_lecture)
    }

    pub fn lister_retours_du_flux(&mut self, idflux: &IdDeFlux) -> Result<Vec<Annonce>, Panne> {
        self.assurer_session()?;
        let (brut, _) = self.appel(&self.adresses.retours_flux.joindre(idflux.texte()))?;
        crate::retours::liste_retours_d_octets(&brut).map_err(de_lecture)
    }

    /// Recupere un retour : (contenu brut, type de contenu, s'il est dit).
    pub fn telecharger(&mut self, url: &Url) -> Result<(Vec<u8>, Option<String>), Panne> {
        self.assurer_session()?;
        let (brut, entetes) = self.appel(url)?;
        let ctype = crate::transport::entete(&entetes, "Content-Type").map(str::to_string);
        Ok((brut, ctype))
    }

    /// L'envoi du guide (text/plain, gzip, jeton DSNLogin) des octets deja prepares. `forme` : `dsn` (`DepotRefuse`)
    /// ou `dpae` (`Organisme`). `au_jour` : la porte du depot, ouverte le jour reel de la machine. Rend la reponse et son
    /// type de contenu, s'il est dit.
    pub fn deposer_octets(&mut self, au_jour: &crate::branchement::AuJourDuJour, url: &Url, contenu: &[u8], forme: &str) -> Result<(String, Option<String>), Panne> {
        self.assurer_session()?;
        let corps = gzip(contenu)?;
        let jeton = self.jeton.clone().ok_or_else(|| panne(Classe::Disque, "La session ouverte n'a pas de jeton.".into()))?;
        let (brut, entetes) = crate::transport::depot(au_jour, url, &jeton, &corps, forme, crate::transport::DELAI_DEPOT)?;
        let texte = String::from_utf8_lossy(&brut).trim_matches(socle::texte::blanc).to_string();
        let ctype = crate::transport::entete(&entetes, "Content-Type").map(str::to_string);
        Ok((texte, ctype))
    }
}

/// `gzip.compress`.
fn gzip(donnees: &[u8]) -> Result<Vec<u8>, Panne> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(donnees).map_err(|x| panne(Classe::Disque, x.to_string()))?;
    e.finish().map_err(|x| panne(Classe::Disque, x.to_string()))
}

// ------------------------------------------------------------------ la releve

/// Un retour telecharge et archive.
pub struct RetourArchive {
    pub retour: Annonce,
    pub chemin: PathBuf,
    pub contenu: Vec<u8>,
}

/// `ReleveRetours`.
pub struct Releve {
    pub trouves: Vec<Annonce>,
    pub nouveaux: Vec<Annonce>,
    pub archives: Vec<RetourArchive>,
    /// CE QUI A EMPECHE DE LIRE LA PLATE-FORME, des incidents que l'appelant dit (`ordre_signalements::relever_la_plateforme`
    /// en une phrase, la releve de toutes les natures en tete de ce qu'elle a a dire) : la liste des retours (le mot de
    /// passe, l'authentification, la consultation), ou un bilan (nature 11) qui ne s'est pas telecharge. Un autre retour
    /// rate n'y est pas : il ne dit rien de ce que la plate-forme sait des ordres, et se dit dans les suites
    /// (`Suites::dit`).
    pub plateforme_non_lue: Vec<String>,
    /// Combien de ces retours ont trouve le depot auquel ils repondent.
    pub rattaches: usize,
}

impl Releve {
    /// Un releve ou rien n'est encore trouve.
    pub fn vide() -> Releve {
        Releve { trouves: Vec::new(), nouveaux: Vec::new(), archives: Vec::new(), plateforme_non_lue: Vec::new(), rattaches: 0 }
    }
}

/// Le jour de publication d'un retour, en JJ/MM/AAAA ; aucun quand il ne le dit pas.
pub fn jour_de_publication_dit(r: &Annonce) -> Option<String> {
    r.publication.map(|p| p.jour_de_paris().jj_mm_aaaa())
}

// ------------------------------------------------------------------ l'archive des retours

/// LE CANAL D'UN RETOUR D'ORGANISME (regle 5 de `atelier/AGENTS.md` : deux canaux de retours, services, mots de passe et
/// archives distincts) : la DSN sur net-entreprises, la DPAE sur `consultation.dpae-edi.urssaf.fr`. Une liste du
/// logiciel ; il ne s'ecrit dans aucun fichier (s'il s'ecrivait, ce serait `dsn` ou `dpae`) ; `dossier` dit ou
/// s'archivent ses pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CanalDesRetours {
    Dsn,
    Dpae,
}

impl CanalDesRetours {
    /// Le canal des retours d'un envoi : la DPAE a le sien, tout le reste passe par celui de la DSN.
    pub fn de_l_acte(acte: Acte) -> CanalDesRetours {
        match acte {
            Acte::Dpae => CanalDesRetours::Dpae,
            _ => CanalDesRetours::Dsn,
        }
    }

    /// L'organisme qui sert ce canal, tel qu'une phrase le nomme en tete (`transport::panne_dite`).
    pub fn organisme(self) -> &'static str {
        match self {
            CanalDesRetours::Dsn => "net-entreprises",
            CanalDesRetours::Dpae => "L'Urssaf (DPAE)",
        }
    }

    /// Le service dont le mot de passe ouvre ce canal, tel qu'une phrase le nomme apres « le mot de passe de ».
    pub fn service_du_mot_de_passe(self) -> &'static str {
        match self {
            CanalDesRetours::Dsn => "net-entreprises",
            CanalDesRetours::Dpae => "l'Urssaf (DPAE)",
        }
    }

    /// La declaration que ce canal depose, telle qu'une phrase la nomme (`transport::panne_dite`).
    pub fn declaration(self) -> &'static str {
        match self {
            CanalDesRetours::Dsn => "la DSN",
            CanalDesRetours::Dpae => "la DPAE",
        }
    }

    /// Ou se relit l'avis de rejet d'un depot dont la reponse ne donne pas les motifs : la DSN, dans les retours (« L'AEE
    /// et l'avis de rejet sont téléchargeables à nouveau par les services de gestion des retours », guide de l'API DSN
    /// v6.9, § 3.2.2, l. 1338-1340) ; la DPAE, sur le tableau de bord du declarant (« L'avis de rejet ou l'accusé
    /// d'enregistrement électronique sont mis à disposition sur le tableau de bord du déclarant »,
    /// `atelier/reference/norme-dpae/5491-API-DPAE-Fonctionnement.pdf`, p. 6).
    pub fn ou_se_relit_l_avis_de_rejet(self) -> &'static str {
        match self {
            CanalDesRetours::Dsn => "ses motifs se relisent dans les retours de net-entreprises.",
            CanalDesRetours::Dpae => "ses motifs sont sur le tableau de bord du compte Urssaf.",
        }
    }

    /// Le sous-dossier de `retours/` ou s'archivent ses pieces : aucun pour la DSN (`retours/` meme), `dpae` pour la DPAE.
    pub fn dossier(self) -> Option<&'static str> {
        match self {
            CanalDesRetours::Dsn => None,
            CanalDesRetours::Dpae => Some("dpae"),
        }
    }

    /// Le dossier de ses pieces sous la racine d'une compagnie : `retours/` (la DSN) ou `retours/dpae/` (la DPAE).
    pub fn chemin(self, racine: &Path) -> PathBuf {
        let p = racine.join(crate::retours::RETOURS);
        match self.dossier() {
            Some(d) => p.join(d),
            None => p,
        }
    }
}

/// `retours/` (la DSN) ou `retours/dpae/` (la DPAE), cree.
fn dossier_archive(racine: &Path, canal: CanalDesRetours) -> R<PathBuf> {
    let p = canal.chemin(racine);
    std::fs::create_dir_all(&p).map_err(|e| crate::etats::erreur_io(&e, &p))?;
    Ok(p)
}

/// La piece telle quelle, nommee `AAAAMMJJ-hhmmss_natureN_flux[~cle].ext` (`nom_d_archive`) ; l'heure est celle de la publication, ou
/// `maintenant` (`AAAAMMJJ-hhmmss`) quand le retour n'en porte pas ; `sansflux` quand il ne dit pas son flux.
/// L'extension suit le type de contenu, sinon le contenu (`<` en tete : du XML). Une piece deja archivee sous ce nom
/// n'est pas reecrite.
pub(crate) fn archiver_retour(racine: &Path, canal: CanalDesRetours, retour: &Annonce, contenu: &[u8], ctype: Option<&str>, maintenant: &str) -> R<PathBuf> {
    let dit = |m: &str| ctype.is_some_and(|c| c.contains(m));
    let ext = if dit("pdf") {
        ".pdf"
    } else {
        let tete = &contenu[..contenu.len().min(200)];
        let utile = tete.iter().position(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)).map(|i| &tete[i..]);
        if dit("xml") || utile.is_some_and(|u| u.starts_with(b"<")) {
            ".xml"
        } else {
            ".txt"
        }
    };
    let nom = format!("{}{}", nom_d_archive(retour, maintenant), ext);
    let dest = dossier_archive(racine, canal)?.join(nom);
    // L'archive se relit du disque (`piece_deja_la`) : elle n'y est qu'entiere, posee d'un seul renommage.
    if !dest.exists() {
        let provisoire = dest.with_extension("part");
        std::fs::write(&provisoire, contenu).map_err(|e| crate::etats::erreur_io(&e, &provisoire))?;
        std::fs::rename(&provisoire, &dest).map_err(|e| crate::etats::erreur_io(&e, &dest))?;
    }
    Ok(dest)
}

/// La piece d'un retour, archivee a l'heure de la releve.
fn archiver(ctx: &Contexte, retour: &Annonce, contenu: &[u8], ctype: Option<&str>, canal: CanalDesRetours) -> R<PathBuf> {
    archiver_retour(&ctx.racine, canal, retour, contenu, ctype, &horodatage_archive(socle::temps::secondes()))
}

/// Le nom du journal des retours vus, dans le dossier de son canal.
const JOURNAL_DES_VUS: &str = "journal.json";

/// Le journal des retours vus sur le canal.
fn journal_des_vus(ctx: &Contexte, canal: CanalDesRetours) -> R<PathBuf> {
    Ok(dossier_archive(&ctx.racine, canal)?.join(JOURNAL_DES_VUS))
}

/// LE MANDAT SEPA A ACQUITTER (nature 90 au statut KO) que la liste des retours a annonce pour le flux `flux`, publie a
/// `publication`, tel que le journal des vus de la DSN le garde : son organisme (OPS) et l'adresse ou il s'acquitte. Le
/// guide de l'API DSN v6.9, § 5.17.1 (`atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-
/// v6.9-20260904.txt`, l. 4386-4392) : « 90 Mandat à acquitter renseigné KO Lien acquittement renseigné », « En mode
/// API, l'URL renseignée dans le retour est celle d'acquittement du mandat ». Aucun : le journal des vus ne le porte pas.
pub fn mandat_a_acquitter(racine: &Path, flux: Option<&IdDeFlux>, publication: Option<Moment>) -> R<Option<Annonce>> {
    let vus = lire_vus(&CanalDesRetours::Dsn.chemin(racine).join(JOURNAL_DES_VUS))?;
    Ok(vus.into_iter().find(|a| {
        a.nature_retour == NatureDuRetour::MandatAAcquitter && a.statut == Some(StatutDuRetour::Ko) && a.flux.as_ref() == flux && a.publication == publication
    }))
}

/// Les retours deja vus, tels que le journal du canal les garde (absent : aucun).
fn lire_vus(p: &Path) -> R<Vec<Annonce>> {
    if !p.exists() {
        return Ok(Vec::new());
    }
    socle::forme::lire_fichier(p, "Le journal des retours vus ne se lit pas.")
}

/// Ajoute au journal du canal les retours qu'il n'a pas encore vus : un retour vu ne se retelecharge plus.
pub fn noter_vus(ctx: &Contexte, entrees: &[Annonce], canal: CanalDesRetours) -> R<()> {
    let p = journal_des_vus(ctx, canal)?;
    let mut deja = lire_vus(&p)?;
    let connus: Vec<CleDuRetour> = deja.iter().map(Annonce::cle).collect();
    for e in entrees {
        if !connus.contains(&e.cle()) {
            deja.push(e.clone());
        }
    }
    socle::ecriture::ecrire_json(&p, &deja, 2)
}

// ------------------------------------------------------------------ la plage, et jusqu'ou le releve complet a lu

/// LA PLAGE D'UN RELEVE.
pub enum PlageDuReleve {
    /// LE RELEVE COMPLET (celui de l'ouverture) : toutes les natures, depuis l'instant jusqu'ou le releve complet
    /// precedent du canal a lu (`ReleveComplet`), jusqu'a maintenant ; il avance cet instant. Sans releve complet
    /// precedent, ou s'il remonte plus loin, la plage remonte de `jusqu_a` avant maintenant.
    Complete { jusqu_a: std::time::Duration },
    /// UNE PLAGE BORNEE, qui n'avance rien (suivre un depot, le releve avant un ordre, l'enquete de l'editeur). `nature` :
    /// la seule nature de retour que ce releve prend (le releve avant un ordre ne lit que les bilans) ; aucune : toutes.
    /// Un retour d'une autre nature n'est ni trouve, ni telecharge, ni note vu : le releve suivant de toutes les natures
    /// le prend, avec ses suites.
    Bornee { debut: Moment, fin: Moment, nature: Option<NatureDuRetour> },
}

impl PlageDuReleve {
    /// La derniere journee, de hier a maintenant, toutes natures (`suivre-depot`, `bilan-repetition`, la relance d'un
    /// depot dont la repetition manque).
    pub fn derniere_journee() -> R<PlageDuReleve> {
        let fin = socle::temps::secondes();
        let debut = fin.moins_duree(UNE_JOURNEE).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?;
        Ok(PlageDuReleve::Bornee { debut, fin, nature: None })
    }
}

/// LE RECOUVREMENT : le releve complet repart une journee avant l'instant ou le precedent s'est arrete. La liste filtre
/// sur la date de publication d'un retour, « l'horodatage de son enregistrement sur le SI DSN » (guide de l'API DSN v6.9,
/// § 3.4.2, l. 1608-1619), la « Date à laquelle le SI DSN a mis le retour à disposition des services de recherche »
/// (§ 3.4.4, l. 1694-1695) : un retour publie apres la fin d'un releve tombe dans le suivant. INFERENCE : aucun texte ne
/// dit le delai entre cet horodatage et le moment ou la liste montre le retour, ni l'ecart entre la montre du poste (qui
/// ecrit les bornes) et celle du SI DSN ; une journee les couvre, pour une tranche de plus. Les bornes s'ecrivent a la
/// seconde et les tranches sont contigues (`tranches`) : rien ne tombe entre deux. Un retour revu est deja vu : il ne se
/// retelecharge pas.
/// Pour la DPAE par plage, aucun texte de l'Urssaf depose ne dit sur quelle date la liste filtre : INFERENCE, on la
/// releve comme la DSN.
const RECOUVREMENT: std::time::Duration = UNE_JOURNEE;

/// L'HORIZON DU RELEVE COMPLET : sans releve complet precedent, ou quand il remonte plus loin, la plage part de
/// quatre-vingt-dix jours avant maintenant, ce que le SI DSN garde au telechargement (guide de l'API DSN, § 8.2 :
/// « une période de rétention de 3 mois »). Un releve qui remonte moins loin que cela n'est pas complet.
pub const HORIZON_DU_RELEVE_COMPLET: std::time::Duration = socle::temps::jours_de_24_heures(90);

/// JUSQU'OU LE DERNIER RELEVE COMPLET A LU, sur un canal, ET CE QUI RESTE A REPRENDRE : `retours/releve-complet.json` (la
/// DSN), `retours/dpae/releve-complet.json` (la DPAE), a cote du journal des vus. `lu_jusqu_a` : la fin de la derniere
/// tranche que le releve complet a listee sans echec, toutes celles d'avant listees aussi. `a_reprendre` : les retours
/// listes et pas encore vus (un telechargement rate, un hote muet, une piece que son lecteur ne lit pas, un taux que ses
/// suites liront), leur annonce telle que la liste l'a rendue : le releve complet suivant les reprend par elle, sans
/// relister leur journee ; vus, ils en sortent. La liste coute, pas la reprise : un retour a reprendre ne retient pas
/// `lu_jusqu_a`. `rates` : ceux d'entre eux dont le telechargement a rate dans ce releve ; un retour qui rate encore au
/// releve suivant fait l'incident de l'organisme (`rates_au_releve_complet`), pas le premier echec, qu'une panne d'un
/// moment explique. Un fichier ecrit avant que `rates` n'existe le lit vide : aucun retour n'y a encore rate, et le
/// releve complet suivant l'ecrit dans la forme neuve. Seul le releve complet l'ecrit (`PlageDuReleve::Complete`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleveComplet {
    pub quoi: String,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub lu_jusqu_a: Moment,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub a_reprendre: Vec<Annonce>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rates: Vec<Annonce>,
}

/// Ce que `releve-complet.json` dit de lui-meme.
const QUOI_RELEVE_COMPLET: &str = "Jusqu'où le dernier relevé complet des retours (celui de l'ouverture) a lu ce canal, les retours listés pas encore vus, à reprendre (le relevé suivant repart une journée avant, et reprend ceux-là sans relister), et ceux dont le téléchargement a raté.";

/// Le fichier de `ReleveComplet` du canal.
fn fichier_du_releve_complet(ctx: &Contexte, canal: CanalDesRetours) -> R<PathBuf> {
    Ok(dossier_archive(&ctx.racine, canal)?.join("releve-complet.json"))
}

/// Jusqu'ou le dernier releve complet du canal a lu ; aucun : il n'y en a pas encore eu.
fn releve_complet(ctx: &Contexte, canal: CanalDesRetours) -> R<Option<ReleveComplet>> {
    let p = fichier_du_releve_complet(ctx, canal)?;
    if !p.exists() {
        return Ok(None);
    }
    socle::forme::lire_fichier(&p, "Le relevé complet des retours ne se lit pas.").map(Some)
}

/// Ecrit jusqu'ou le releve complet du canal a lu, ce qui reste a reprendre, et ce dont le telechargement a rate.
fn retenir_le_releve_complet(ctx: &Contexte, canal: CanalDesRetours, lu_jusqu_a: Moment, a_reprendre: Vec<Annonce>, rates: Vec<Annonce>) -> R<()> {
    let p = fichier_du_releve_complet(ctx, canal)?;
    socle::ecriture::ecrire_json(&p, &ReleveComplet { quoi: QUOI_RELEVE_COMPLET.to_string(), lu_jusqu_a, a_reprendre, rates }, 2)
}

/// LES RETOURS DONT LE TELECHARGEMENT A RATE AU DERNIER RELEVE COMPLET DU CANAL (`ReleveComplet::rates`) : un echec
/// au telechargement de l'un d'eux, de nouveau, fait l'incident de l'organisme (`Suites::panne`) ; le premier echec d'un
/// retour ne le fait pas, il se retente. Sans releve complet encore, aucun n'a rate.
fn rates_au_releve_complet(ctx: &Contexte, canal: CanalDesRetours) -> R<Vec<CleDuRetour>> {
    Ok(releve_complet(ctx, canal)?.into_iter().flat_map(|c| c.rates).map(|r| r.cle()).collect())
}

/// UN RETOUR A REPRENDRE QUE LE SI DSN NE SERT PLUS : publie il y a plus de quatre-vingt-dix jours
/// (`HORIZON_DU_RELEVE_COMPLET`, guide de l'API DSN, § 8.2 : « une période de rétention de 3 mois »). Il sort de la
/// reprise, note vu, et l'editeur le sait comme d'un retour retire (`Suites::retires`). Sans publication dite, son age ne
/// se sait pas : il reste a reprendre. Le canal DPAE a la meme retention (guide d'implementation de l'API DPAE, « Période
/// de rétention des retours » : « une période de rétention de 3 mois par le SI DPAE. Au-delà, les retours sont purgés »,
/// `atelier/reference/norme-dpae/API-DPAE-Guide-Implementation-NAT5492.pdf`).
fn hors_de_l_horizon(r: &Annonce, maintenant: Moment) -> bool {
    r.publication.is_some_and(|p| maintenant.depuis(p).is_some_and(|d| d > HORIZON_DU_RELEVE_COMPLET))
}

/// Le nom de l'archive d'un retour, sans son extension (`archiver_retour`) : sa publication, sa nature, son flux
/// (`AAAAMMJJ-hhmmss_natureN_<flux>`, le radical que lisent les autres : `radical_d_archive`), puis ce qui le distingue
/// d'un autre retour de meme radical (`CleDuRetour`), apres `~` : son identifiant (`~id<id>`), ou, sans identifiant, l'OPS
/// qui l'emet (`~ops<OPS>`) ; un retour qui n'a ni l'un ni l'autre n'a que son radical. Le guide ne dit pas les caracteres
/// d'un identifiant de retour, et celui d'un OPS est de nature `X` : chacun s'ecrit dans le nom par `en_nom_de_fichier`,
/// qui en fait toujours un nom de fichier, sous Windows comme ailleurs, et ne fait jamais d'un identifiant celui d'un
/// autre. Une archive qu'une version d'avant a ecrite sous le seul radical, pas encore notee vue, ne se retrouve pas
/// (`archive_deja_la`) : son retour se retelecharge une fois.
fn nom_d_archive(retour: &Annonce, maintenant: &str) -> String {
    let horo = match retour.publication {
        Some(p) => horodatage_archive(p),
        None => maintenant.to_string(),
    };
    let flux = match &retour.flux {
        Some(f) => f.texte(),
        None => "sansflux",
    };
    let radical = format!("{}_nature{}_{}", horo, retour.nature_retour, flux);
    match retour.cle() {
        CleDuRetour::Identifie { id, .. } => format!("{}{}id{}", radical, MARQUE_DE_LA_CLE, en_nom_de_fichier(id.texte())),
        CleDuRetour::Decrit { ops: Some(ops), .. } => format!("{}{}ops{}", radical, MARQUE_DE_LA_CLE, en_nom_de_fichier(ops.as_str())),
        CleDuRetour::Decrit { ops: None, .. } => radical,
    }
}

/// Ce qui separe, dans le nom d'une archive, son radical de ce qui distingue son retour (`nom_d_archive`) : aucun flux
/// ne le porte (`IdDeFlux` : chiffres, lettres, `.`, `-`, `_`), et `en_nom_de_fichier` ne l'ecrit jamais.
const MARQUE_DE_LA_CLE: char = '~';

/// Un identifiant ecrit dans un nom de fichier : chiffres, lettres, `-` et `_` tels quels ; tout autre caractere (`.`,
/// `~`, `%`, un caractere qu'un nom de fichier n'admet pas) s'ecrit `%` suivi de chacun de ses octets en hexadecimal.
/// Deux identifiants differents s'ecrivent differemment.
fn en_nom_de_fichier(texte: &str) -> String {
    let mut out = String::new();
    for o in texte.bytes() {
        if o.is_ascii_alphanumeric() || matches!(o, b'-' | b'_') {
            out.push(o as char);
        } else {
            out.push_str(&format!("%{:02X}", o));
        }
    }
    out
}

/// LE RADICAL DU NOM D'UNE ARCHIVE DE RETOUR (`nom_d_archive`) : `AAAAMMJJ-hhmmss_natureN_<flux>`, sans ce qui distingue
/// son retour ni son extension.
pub fn radical_d_archive(nom: &str) -> &str {
    match nom.split_once(MARQUE_DE_LA_CLE) {
        Some((radical, _)) => radical,
        // Un nom sans extension est tout entier son radical.
        None => match nom.rsplit_once('.') {
            Some((radical, _)) => radical,
            None => nom,
        },
    }
}

/// Le flux que porte le nom d'une archive de retour, tel qu'ecrit (`sansflux` pour un retour qui ne le dit pas) ; aucun
/// pour un nom qui n'a pas la forme d'une archive.
pub fn flux_de_l_archive(nom: &str) -> Option<&str> {
    radical_d_archive(nom).splitn(3, '_').nth(2)
}

/// Les extensions qu'une archive de retour peut porter (`archiver_retour`).
const EXTENSIONS_D_ARCHIVE: [&str; 3] = [".pdf", ".xml", ".txt"];

/// L'ARCHIVE D'UN RETOUR DEJA SUR LE DISQUE (un releve precedent l'a telechargee, son lecteur ne l'a pas lue, ou ses
/// suites ne l'ont pas encore notee vue) : elle se relit sans reseau. Son nom tient a sa publication ; un retour qui ne la
/// dit pas s'archive a l'heure du releve, et ne se retrouve pas : il se retelecharge.
fn archive_deja_la(racine: &Path, canal: CanalDesRetours, retour: &Annonce) -> R<Option<PathBuf>> {
    if retour.publication.is_none() {
        return Ok(None);
    }
    let dossier = canal.chemin(racine);
    let nom = nom_d_archive(retour, "");
    Ok(EXTENSIONS_D_ARCHIVE.iter().map(|ext| dossier.join(format!("{}{}", nom, ext))).find(|p| p.is_file()))
}

/// La piece d'un retour, relue de son archive si elle est deja sur le disque (`archive_deja_la`), sinon aucune.
fn piece_deja_la(racine: &Path, canal: CanalDesRetours, retour: &Annonce) -> R<Option<(Vec<u8>, PathBuf)>> {
    match archive_deja_la(racine, canal, retour)? {
        Some(chemin) => {
            let contenu = socle::fichiers::octets(&chemin).map_err(|e| crate::etats::erreur_io(&e, &chemin))?;
            Ok(Some((contenu, chemin)))
        }
        None => Ok(None),
    }
}

/// L'ADRESSE DE LA PIECE D'UN RETOUR, quand il a une piece a telecharger. Une nature au format « Aucun » de la liste des
/// retours (guide de l'API DSN v6.9, l. 615-764, `FormatDuRetour::Aucun`) n'a pas de document, et son annonce entiere va
/// au journal des vus. Le mandat a acquitter (nature 90) porte pourtant une adresse : « En mode API,
/// l'URL renseignée dans le retour est celle d'acquittement du mandat » (§ 5.17.1, l. 4389-4392) ; c'est la page ou le
/// declarant acquitte le mandat, pas une piece : elle ne s'appelle pas, l'Historique la donne a ouvrir
/// (`mandat_a_acquitter`). Cette liste est celle de la DSN : sur le canal
/// DPAE, tout retour qui porte une adresse se telecharge.
fn piece_a_telecharger(r: &Annonce, canal: CanalDesRetours) -> Option<Url> {
    match (canal, r.nature_retour.format()) {
        (CanalDesRetours::Dsn, Some(crate::retours::FormatDuRetour::Aucun)) => None,
        _ => r.url.clone(),
    }
}

/// La piece telechargee d'un retour (`ReleveLu::prendre`), archivee : son contenu, son archive.
fn archiver_la_piece(ctx: &Contexte, canal: CanalDesRetours, retour: &Annonce, piece: Result<(Vec<u8>, Option<String>), Panne>) -> Result<(Vec<u8>, PathBuf), Panne> {
    let (contenu, ctype) = piece?;
    let chemin = archiver(ctx, retour, &contenu, ctype.as_deref(), canal)?;
    Ok((contenu, chemin))
}

/// Les cles des retours deja vus sur le canal.
fn deja_vus(ctx: &Contexte, canal: CanalDesRetours) -> R<Vec<CleDuRetour>> {
    Ok(lire_vus(&journal_des_vus(ctx, canal)?)?.iter().map(Annonce::cle).collect())
}

/// Le retour est-il parmi `connus` ? Sa cle le dit (`CleDuRetour`).
fn est_connu(connus: &[CleDuRetour], r: &Annonce) -> bool {
    connus.contains(&r.cle())
}

/// Les retours de ce releve dont l'archive est une piece que son lecteur n'a pas lue (`illisibles`, par le nom de
/// l'archive et la nature).
fn archives_non_lues(archives: &[RetourArchive], illisibles: &[crate::retours::PieceIllisible]) -> R<Vec<Annonce>> {
    let mut non_lus = Vec::new();
    for a in archives {
        let nom = socle::fichiers::NomDeFichier::du(&a.chemin)?;
        if illisibles.iter().any(|p| p.nature == a.retour.nature_retour && p.archive == nom) {
            non_lus.push(a.retour.clone());
        }
    }
    Ok(non_lus)
}

fn en_echec(p: Panne) -> Echec {
    p.en_echec()
}

/// UNE TRANCHE DE RECHERCHE : vingt-quatre heures. Pour la consultation des depots, c'est le texte : « La plage de
/// recherche est limitée à 24h » (guide de l'API DSN v6.9, § 3.3.1,
/// `atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.9-20260904.txt`, l. 1393). Pour les
/// retours, aucun texte ne fixe une journee : § 8.3.2 (l. 5155-5164) dit que le service annonce l'etendue permise dans
/// l'en-tete `Accept-Ranges`, et donne en exemple `minutes=0-60`. INFERENCE : une journee est l'etendue que le service
/// accepte de fait, les releves reels passent par tranches d'une journee ; on ne lit pas l'en-tete, qui, s'il disait
/// soixante minutes, ferait d'un releve de trente jours sept cent vingt appels.
const UNE_JOURNEE: std::time::Duration = std::time::Duration::from_secs(86_400);

/// Une plage decoupee par journee (`UNE_JOURNEE`), en tranches contigues : la fin de l'une est le debut de la suivante.
pub fn tranches(debut: Moment, fin: Moment) -> R<Vec<(Moment, Moment)>> {
    // La requete ecrit ses bornes a la seconde : une fraction ne fait pas une tranche de plus.
    let (debut, fin) = (debut.a_la_seconde(), fin.a_la_seconde());
    let mut v = Vec::new();
    let mut t = debut;
    while t < fin {
        let suivant = if fin.depuis(t).is_some_and(|d| d > UNE_JOURNEE) {
            t.plus_duree(UNE_JOURNEE).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?
        } else {
            fin
        };
        v.push((t, suivant));
        t = suivant;
    }
    Ok(v)
}

/// LE SIMULATEUR : pose les retours des depots joues qui les attendent, et rend le nombre de
/// depots completes. Ne touche a aucune autre ligne : un vrai depot (flux sans le prefixe) garde ses vrais retours. Les
/// attestations France Travail jouees s'archivent dans `retours/` comme les vraies, et vont dans les suites, a ranger.
pub fn rattacher_simulation(ctx: &Contexte, suites: &mut Suites) -> R<usize> {
    let mut a_archiver: Vec<(Annonce, Vec<u8>)> = Vec::new();
    // Ce que les organismes rendent de plus (refus, taux du PAS, effectif) : archive puis range par le meme chemin
    // qu'un retour reel (`rattacher_retours_avec_contenus`), qui en lit le verdict.
    let mut pieces: Vec<crate::organismes_simules::Piece> = Vec::new();
    let mut lignes = crate::journal::lu(&ctx.racine).map(|j| j.lignes.to_vec())?;
    let mut rangements: Vec<(usize, crate::journal::Rangement)> = Vec::new();
    let avant = crate::organismes_simules::memoire(&ctx.racine)?;
    let mut memoire = avant.clone();
    let pub_ = socle::temps::secondes().a_la_seconde();
    let mut faits = 0;
    for i in 0..lignes.len() {
        let l = &lignes[i];
        let quoi = l.acte();
        let Some(flux) = l.flux().filter(|f| f.est_fictif()).cloned() else { continue };
        if matches!(quoi, Acte::Dsn | Acte::Dpae) && l.accepte() && l.nombre_de_retours() == 0 {
            let base = |nature: NatureDuRetour, verdict: Option<Verdict>, libelle: &str| RetourOrganisme {
                nature_retour: nature,
                verdict,
                anomalies: Some(Vec::new()),
                dpae: None,
                libelle: libelle.into(),
                statut: Some(StatutDuRetour::Ok),
                publication: Some(pub_),
            };
            let mut retours: Vec<RetourOrganisme> = Vec::new();
            if quoi == Acte::Dpae {
                retours.push(base(NatureDuRetour::CertificatDeConformite, Some(Verdict::Ok), "Bilan de conformite (compagnie fictive)"));
                let mut m = base(NatureDuRetour::CertificatDpae, Some(Verdict::Ok), "Certificat de conformite des DPAE (compagnie fictive)");
                m.dpae = Some(Vec::new());
                retours.push(m);
            } else {
                match crate::organismes_simules::reponses_dsn(ctx, &mut memoire, &lignes, l, &flux, pub_)? {
                    // Refusee : ses deux bilans, rien d'autre ; le verdict se lit dans la piece.
                    Err(bilans) => {
                        pieces.extend(bilans);
                        faits += 1;
                        continue;
                    }
                    Ok(autres) => pieces.extend(autres),
                }
                retours.push(base(NatureDuRetour::AccuseDEnregistrement, Some(Verdict::Ok), "Accuse de reception (compagnie fictive)"));
                retours.push(base(NatureDuRetour::CertificatDeConformite, Some(Verdict::Ok), "Bilan de conformite (compagnie fictive)"));
                // L'AER : seulement quand elle est due, et avec sa piece, comme France Travail la publie.
                if let Some(archive) = aer_jouee(ctx, l)? {
                    let r46 = base(NatureDuRetour::AerSpectacle, None, "Attestation employeur rematerialisee (compagnie fictive)");
                    let annonce = Annonce {
                        publication: r46.publication.clone(),
                        production: None,
                        ops: None,
                        delegataire: None,
                        nature_retour: r46.nature_retour,
                        statut: r46.statut.clone(),
                        id: None,
                        url: None,
                        libelle: Some(r46.libelle.clone()),
                        flux: Some(flux.clone()),
                    };
                    a_archiver.push((annonce, archive));
                    retours.push(r46);
                }
            }
            rangements.extend(retours.iter().map(|r| (i, crate::journal::Rangement::Retour(r.clone()))));
            match &mut lignes[i] {
                Ligne::Dsn(e) => e.retours = retours,
                Ligne::Dpae(e) => e.retours = retours,
                _ => {}
            }
            faits += 1;
        }
    }
    crate::journal::ranger(&ctx.racine, rangements).map_err(|m| m.reclasser(Classe::Disque))?;
    crate::organismes_simules::garder(&ctx.racine, &avant, &memoire)?;
    // LE MEME CHEMIN QU'UNE VRAIE : l'archive dans `retours/`, puis le rangement (par `moteur`), qui signe le cadre 5 et la
    // pose dans `sorties/<mois>/envoi/`, ou l'envoi va la chercher.
    for (retour, archive) in &a_archiver {
        suites.aer.push(archiver(ctx, retour, archive, Some("application/zip"), CanalDesRetours::Dsn)?);
    }
    if !pieces.is_empty() {
        let mut contenus: Vec<(CleDuRetour, Vec<u8>)> = Vec::new();
        let mut decrits: Vec<Annonce> = Vec::new();
        for x in &pieces {
            let retour = &x.retour;
            let chemin = archiver(ctx, retour, &x.contenu, Some("application/xml"), CanalDesRetours::Dsn)?;
            if retour.nature_retour == NatureDuRetour::TauxPas {
                suites.taux_pas.push((retour.clone(), chemin));
            } else if retour.nature_retour == NatureDuRetour::TauxAtMp {
                suites.taux_atmp.push((retour.clone(), chemin));
            }
            contenus.push((retour.cle(), x.contenu.clone()));
            decrits.push(retour.clone());
        }
        suites.garder(crate::etats::rattacher_retours_avec_contenus(&ctx.racine, &decrits, &contenus))?;
        // L'EFFECTIF S'ECRIT SEUL, comme a la releve reelle.
        suites.illisibles.extend(reconstruire_effectifs(&ctx.racine)?);
    }
    Ok(faits)
}

/// L'AER Cinema Spectacle qu'une DSN mensuelle REELLE jouee appelle (`aer_fictive::archive`) : l'archive de nature 46,
/// ou `None` quand aucune n'est due (France Travail ne publie rien) ; un signalement (nature 04, 05, 07) n'en appelle pas.
/// Le fichier depose est relu la ou le depot l'a pris (`sorties/<mois>/<fichier>`).
fn aer_jouee(ctx: &Contexte, l: &Ligne) -> R<Option<Vec<u8>>> {
    if l.mode() == socle::mode::Mode::Test {
        return Ok(None);
    }
    if l.nature_dsn().is_some_and(|n| n != droit::nature_declaration::NatureDeLaDeclaration::Mensuelle) {
        return Ok(None);
    }
    let (Some(mois), Some(fichier)) = (l.mois(), l.fichier()) else { return Ok(None) };
    // Un fichier depose qui n'est plus la n'appelle pas d'attestation jouee.
    let Some(octets) = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.octets(documents::FichierDuJournal::Depose.dossier(), &fichier)? else {
        return Ok(None);
    };
    crate::aer_fictive::archive(ctx, &octets, mois, ctx.aujourdhui)
}

/// UN RELEVE EN TROIS TEMPS (`AGENTS.md`, « Une marche après l'autre ») : le preparer sur la compagnie
/// (`preparer_le_releve`), le demander au reseau sans elle (`ReleveADemander::transporter`), ranger ce qui est revenu sur
/// la compagnie relue (`ranger_le_releve`). `relever` les fait a la suite, pour qui les fait dans la meme marche.
pub fn relever(ctx: &Contexte, branchement: Branchement, plage: PlageDuReleve, tout: bool, flux: Option<&IdDeFlux>, client: Option<Client>, canal: CanalDesRetours, suites: &mut Suites) -> R<Releve> {
    match preparer_le_releve(ctx, branchement, plage, tout, flux, client, canal, suites)? {
        Preparation::Fait(r) => Ok(r),
        Preparation::ADemander(demande, plan) => ranger_le_releve(ctx, plan, demande.transporter(), suites),
    }
}

/// Ce que la preparation d'un releve laisse : un releve deja fait sans reseau (le simulateur, le message, aucun mot de
/// passe pose), ou la demande a porter au reseau et ce que son rangement en reprend.
pub enum Preparation {
    Fait(Releve),
    ADemander(ReleveADemander, PlanDuReleve),
}

/// CE QUE LE RELEVE LISTE : une plage, par tranches, ou les retours d'un flux (la DPAE dont on connait l'idflux).
enum CeQuiSeListe {
    Plage { tranches: Vec<(Moment, Moment)>, nature: Option<NatureDuRetour> },
    Flux(IdDeFlux),
}

/// CE QU'UN RELEVE DEMANDE AU RESEAU, et rien de la compagnie : le client et son mot de passe, ce qu'il liste, les retours
/// a reprendre par leur annonce, ceux qu'il ne telecharge pas (deja vus), et les noms des archives deja posees (une piece
/// deja la se relit du disque, au rangement).
pub struct ReleveADemander {
    client: Client,
    canal: CanalDesRetours,
    liste: CeQuiSeListe,
    retenus: Vec<Annonce>,
    ignores: Vec<CleDuRetour>,
    archives: Vec<String>,
}

/// CE QUE LE RESEAU A REPONDU, dans l'ordre ou il l'a dit : l'authentification, chaque liste (avec la fin de sa
/// tranche), chaque piece telechargee.
pub struct ReleveLu {
    hote: String,
    authentification: Result<(), Panne>,
    listes: Vec<(Option<Moment>, Result<Vec<Annonce>, Panne>)>,
    pieces: Vec<(CleDuRetour, Result<(Vec<u8>, Option<String>), Panne>)>,
}

impl ReleveLu {
    /// La piece telechargee pour `r`, prise une fois ; aucune : le transport ne l'a pas demandee.
    fn prendre(&mut self, r: &Annonce) -> Option<Result<(Vec<u8>, Option<String>), Panne>> {
        let i = self.pieces.iter().position(|(c, _)| *c == r.cle())?;
        Some(self.pieces.remove(i).1)
    }
}

/// CE QUE LE RANGEMENT REPREND DE LA PREPARATION : la demande elle-meme (le canal, ce qui a ete liste, les retours
/// repris), jamais ce que la compagnie disait avant le reseau.
pub struct PlanDuReleve {
    canal: CanalDesRetours,
    tout: bool,
    flux: Option<IdDeFlux>,
    nature: Option<NatureDuRetour>,
    complet: bool,
    retenus: Vec<Annonce>,
}

impl ReleveADemander {
    /// LE TRANSPORT : authentifier, lister, telecharger ce que le rangement prendra, sans rien lire ni ecrire de la
    /// compagnie. Il s'arrete ou le rangement s'arretera : une liste refusee, une panne qui n'est pas de l'organisme.
    pub fn transporter(self) -> ReleveLu {
        let ReleveADemander { mut client, canal, liste, retenus, ignores, archives } = self;
        let mut lu = ReleveLu { hote: socle::garde_reseau::hote_de(client.adresses.retours.texte()), authentification: Ok(()), listes: Vec::new(), pieces: Vec::new() };
        if let Err(p) = client.authentifier() {
            lu.authentification = Err(p);
            return lu;
        }
        let mut trouves: Vec<Annonce> = Vec::new();
        let mut muets: Vec<String> = Vec::new();
        let par_flux = matches!(liste, CeQuiSeListe::Flux(_));
        match &liste {
            CeQuiSeListe::Plage { tranches, nature } => {
                let mut refusee = false;
                for (t0, t1) in tranches {
                    let r = client.lister_retours(*t0, *t1);
                    match &r {
                        Ok(t) => trouves.extend(t.iter().filter(|a| nature.is_none_or(|n| a.nature_retour == n)).cloned()),
                        Err(p) if p.est_api() && p.code == Some(ureq::http::StatusCode::NOT_FOUND) => {}
                        Err(p) if p.est_api() => {
                            if p.code.is_none() {
                                muets.push(lu.hote.clone());
                            }
                            refusee = true;
                        }
                        Err(_) => {
                            lu.listes.push((Some(*t1), r));
                            return lu;
                        }
                    }
                    lu.listes.push((Some(*t1), r));
                    if refusee {
                        break;
                    }
                }
                let listes: Vec<CleDuRetour> = trouves.iter().map(Annonce::cle).collect();
                trouves.extend(retenus.into_iter().filter(|r| !est_connu(&listes, r)));
                if refusee && trouves.is_empty() {
                    return lu;
                }
            }
            CeQuiSeListe::Flux(f) => {
                let r = client.lister_retours_du_flux(f);
                let rompue = r.is_err();
                if let Ok(t) = &r {
                    trouves.extend(t.iter().cloned());
                }
                lu.listes.push((None, r));
                if rompue {
                    return lu;
                }
            }
        }
        for r in trouves.iter().filter(|r| !est_connu(&ignores, r)) {
            let Some(url) = piece_a_telecharger(r, canal) else { continue };
            if r.publication.is_some() && EXTENSIONS_D_ARCHIVE.iter().any(|ext| archives.contains(&format!("{}{}", nom_d_archive(r, ""), ext))) {
                continue;
            }
            let hote = socle::garde_reseau::hote_de(url.texte());
            if !par_flux && muets.contains(&hote) {
                continue;
            }
            let piece = client.telecharger(&url);
            let hors_organisme = piece.as_ref().err().is_some_and(|p| !p.est_api());
            if piece.as_ref().err().is_some_and(|p| p.est_api() && p.code.is_none()) {
                muets.push(hote);
            }
            lu.pieces.push((r.cle(), piece));
            if hors_organisme {
                break;
            }
        }
        lu
    }
}

/// LA PREPARATION D'UN RELEVE, sur la compagnie : ce qui se fait sans reseau (le simulateur rattache les retours des
/// depots joues ; le message ne releve rien ; sans mot de passe, cela se dit), ou la demande a porter. `client` : le
/// client du service, avec son mot de passe (le canal DPAE passe le sien, avec `canal` `Dpae`) ; `None` dans le monde :
/// aucun mot de passe n'est pose. `flux` (la DPAE) : le seul chemin documente (la FAQ) quand on connait l'idflux ; il
/// n'avance pas le releve complet (`ReleveComplet`) : il ne lit pas une plage.
#[allow(clippy::too_many_arguments)]
pub fn preparer_le_releve(
    ctx: &Contexte,
    branchement: Branchement,
    plage: PlageDuReleve,
    tout: bool,
    flux: Option<&IdDeFlux>,
    client: Option<Client>,
    canal: CanalDesRetours,
    suites: &mut Suites,
) -> R<Preparation> {
    let mut releve = Releve::vide();
    match branchement {
        // Rien n'est parti, rien ne revient.
        Branchement::Message(_) => return Ok(Preparation::Fait(releve)),
        // Les retours des depots joues arrivent d'ici, sans reseau ni mot de passe.
        Branchement::Simulateur if client.is_none() || canal == CanalDesRetours::Dpae => {
            releve.rattaches = rattacher_simulation(ctx, suites)?;
            return Ok(Preparation::Fait(releve));
        }
        _ => {}
    }
    let Some(client) = client else {
        releve.plateforme_non_lue.push(
            format!("Le mot de passe de {} n'est pas posé : le poser dans Configuration › Mots de passe.", canal.service_du_mot_de_passe()),
        );
        return Ok(Preparation::Fait(releve));
    };
    let archives = noms_des_archives(&ctx.racine, canal)?;
    if let (CanalDesRetours::Dpae, Some(f)) = (canal, flux) {
        let plan = PlanDuReleve { canal, tout, flux: Some(f.clone()), nature: None, complet: false, retenus: Vec::new() };
        let demande = ReleveADemander { client, canal, liste: CeQuiSeListe::Flux(f.clone()), retenus: Vec::new(), ignores: Vec::new(), archives };
        return Ok(Preparation::ADemander(demande, plan));
    }
    let connus = deja_vus(ctx, canal)?;
    let fin = socle::temps::secondes();
    let (debut, fin, nature, complet, precedent) = match plage {
        PlageDuReleve::Complete { jusqu_a } => {
            let au_plus_loin = fin.moins_duree(jusqu_a).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?;
            let precedent = releve_complet(ctx, canal)?;
            // Un instant retenu posterieur a maintenant (une montre en avance le jour ou il a ete ecrit) ne dit rien :
            // la plage repart du plus loin, comme sans releve precedent.
            let repris = match precedent.as_ref().filter(|c| c.lu_jusqu_a <= fin) {
                Some(c) => Some(c.lu_jusqu_a.moins_duree(RECOUVREMENT).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?),
                None => None,
            };
            // CE RELEVE N'AVANCE L'INSTANT RETENU QUE S'IL A LU TOUT CE QU'UN RELEVE COMPLET DOIT LIRE : a la date reelle
            // de la machine (un jour pose par `--date` ecrirait un instant qui n'est pas celui de la montre), et sur une
            // plage que l'appelant n'a pas raccourcie (`jusqu_a` plus court que l'horizon laisserait un trou entre
            // l'instant retenu et le debut de cette plage, que l'instant avance refermerait pour toujours).
            let a_la_date_reelle = socle::temps::jour_de_paris() == socle::temps::jour_de_la_montre();
            let entiere = jusqu_a >= HORIZON_DU_RELEVE_COMPLET || repris.is_some_and(|r| r >= au_plus_loin);
            let debut = match repris {
                Some(r) => r.max(au_plus_loin),
                None => au_plus_loin,
            };
            (debut, fin, None, a_la_date_reelle && entiere, precedent)
        }
        PlageDuReleve::Bornee { debut, fin, nature } => (debut, fin, nature, false, None),
    };
    // CE QUE LE RELEVE COMPLET PRECEDENT A LAISSE A REPRENDRE (`ReleveComplet::a_reprendre`) : ce qu'un autre releve a
    // note vu depuis en sort ; ce que le SI DSN ne sert plus en sort aussi, note vu, et l'editeur le sait
    // (`hors_de_l_horizon`) ; le reste se reprend par son annonce, plus bas, avec les retours listes.
    let mut retenus: Vec<Annonce> = Vec::new();
    let mut expires: Vec<Annonce> = Vec::new();
    for r in precedent.iter().flat_map(|c| c.a_reprendre.iter()).filter(|r| !est_connu(&connus, r)) {
        // A un jour pose (`--date`), l'age d'un retour n'est pas le sien : rien n'en sort.
        if socle::temps::jour_de_paris() == socle::temps::jour_de_la_montre() && hors_de_l_horizon(r, fin) {
            expires.push(r.clone());
        } else {
            retenus.push(r.clone());
        }
    }
    for r in &expires {
        if let (Some(url), Some(publie)) = (r.url.clone(), jour_de_publication_dit(r)) {
            let pourquoi = match canal {
                CanalDesRetours::Dsn => "le SI DSN ne le sert plus après quatre-vingt-dix jours (guide de l'API DSN, § 8.2)",
                CanalDesRetours::Dpae => "le SI DPAE ne le sert plus après quatre-vingt-dix jours (guide d'implémentation de l'API DPAE, « Période de rétention des retours »)",
            };
            let phrase = format!("Retour nature {} publié le {}, jamais lu : {}.", r.nature_retour, publie, pourquoi);
            suites.retires.push((r.nature_retour, url, erreur(Classe::Organisme, phrase)));
        }
    }
    if !expires.is_empty() {
        noter_vus(ctx, &expires, canal)?;
    }
    // LA PLAGE SE DEMANDE PAR TRANCHES D'UNE JOURNEE (`UNE_JOURNEE`), contigues.
    let liste = CeQuiSeListe::Plage { tranches: tranches(debut, fin)?, nature };
    let ignores = if tout { Vec::new() } else { connus };
    let plan = PlanDuReleve { canal, tout, flux: None, nature, complet, retenus: retenus.clone() };
    Ok(Preparation::ADemander(ReleveADemander { client, canal, liste, retenus, ignores, archives }, plan))
}

/// Les noms des fichiers du dossier des pieces du canal (aucun : le dossier n'existe pas encore).
fn noms_des_archives(racine: &Path, canal: CanalDesRetours) -> R<Vec<String>> {
    let dossier = canal.chemin(racine);
    if !dossier.is_dir() {
        return Ok(Vec::new());
    }
    let entrees = std::fs::read_dir(&dossier).map_err(|e| crate::etats::erreur_io(&e, &dossier))?;
    let mut noms = Vec::new();
    for e in entrees {
        let e = e.map_err(|x| crate::etats::erreur_io(&x, &dossier))?;
        noms.push(e.file_name().to_string_lossy().into_owned());
    }
    Ok(noms)
}

/// LE RANGEMENT D'UN RELEVE, sur la compagnie relue : ce que le reseau a repondu (`lu`) s'archive, se rattache a ses
/// depots, se note vu ; ce qui reste a reprendre se retient.
pub fn ranger_le_releve(ctx: &Contexte, plan: PlanDuReleve, mut lu: ReleveLu, suites: &mut Suites) -> R<Releve> {
    let mut releve = Releve::vide();
    let PlanDuReleve { canal, tout, flux, nature, complet, retenus } = plan;
    if let Some(flux) = &flux {
        return ranger_le_flux(ctx, flux, lu, suites);
    }
    match std::mem::replace(&mut lu.authentification, Ok(())) {
        Ok(()) => {}
        Err(p) if p.est_api() => {
            releve.plateforme_non_lue.push(p.echec.phrase.clone());
            suites.panne(p);
            return Ok(releve);
        }
        Err(p) => return Err(en_echec(p)),
    }
    let connus = deja_vus(ctx, canal)?;
    let cles_retenues: Vec<CleDuRetour> = retenus.iter().map(Annonce::cle).collect();
    // UN 404 SUR UNE TRANCHE VEUT DIRE << RIEN SUR CETTE TRANCHE >> ; tout autre code arrete : un 401 ne
    // s'ameliorera pas au jour suivant. `lu_jusqu_a` : la fin de la derniere tranche listee, toutes celles d'avant
    // listees aussi. Un retour retenu que la liste rend de nouveau n'est pas nouveau : il a deja ete compte.
    let mut lu_jusqu_a: Option<Moment> = None;
    // Les hotes qui n'ont pas repondu dans ce releve, avec la phrase de leur panne.
    let mut muets: Vec<(String, String)> = Vec::new();
    for (t1, liste) in std::mem::take(&mut lu.listes) {
        match liste {
            Ok(trouves) => {
                for r in trouves.into_iter().filter(|r| nature.is_none_or(|n| r.nature_retour == n)) {
                    if !est_connu(&connus, &r) && !est_connu(&cles_retenues, &r) {
                        releve.nouveaux.push(r.clone());
                    }
                    releve.trouves.push(r);
                }
            }
            Err(p) if p.est_api() && p.code == Some(ureq::http::StatusCode::NOT_FOUND) => {}
            Err(p) if p.est_api() => {
                releve.plateforme_non_lue.push(p.echec.phrase.clone());
                // UN HOTE QUI NE REPOND PAS (aucun statut HTTP) n'est plus appele dans ce releve (plus bas).
                if p.code.is_none() {
                    muets.push((lu.hote.clone(), p.echec.phrase.clone()));
                }
                suites.panne(p);
                break;
            }
            Err(p) => return Err(en_echec(p)),
        }
        lu_jusqu_a = t1;
    }
    // LES RETOURS RETENUS que la liste n'a pas rendus de nouveau se reprennent par leur annonce, sans relister leur
    // journee : ils rejoignent les retours trouves, et suivent leur chemin (telechargement ou archive deja la, lecture,
    // rangement, vus).
    let listes: Vec<CleDuRetour> = releve.trouves.iter().map(Annonce::cle).collect();
    releve.trouves.extend(retenus.into_iter().filter(|r| !est_connu(&listes, r)));
    // La liste n'a pas pu se lire, et rien n'est trouve ni a reprendre : il n'y a rien a telecharger ni a ranger ; ce qui
    // a ete liste sans echec avance le releve complet.
    if !releve.plateforme_non_lue.is_empty() && releve.trouves.is_empty() {
        if let (true, Some(jusqu_a)) = (complet, lu_jusqu_a) {
            retenir_le_releve_complet(ctx, canal, jusqu_a, Vec::new(), Vec::new())?;
        }
        return Ok(releve);
    }

    // UN RETOUR RATE N'EST PAS UN RETOUR VU : un echec reste NEUF, et se retente au releve suivant. Sauf un retour que
    // l'organisme a retire : HTTP 410, « la ressource n'est plus disponible » (guide de l'API DSN v6.9, § 9.1.7 « Codes
    // HTTP standard », l. 5413-5416) ; il ne reviendra pas, il se note vu, et l'editeur le sait (`Suites::retires`). Sur
    // le canal DPAE, aucun texte de l'Urssaf ne dit le 410 : INFERENCE, son service suit le code HTTP comme celui de la DSN.
    // UN HOTE QUI NE REPOND PAS (aucun statut HTTP) n'est plus appele dans ce releve : les autres retours qu'il sert
    // restent neufs, et se tentent au releve suivant ; un bilan parmi eux n'est pas lu, et cela se dit, de ce bilan.
    // UNE PIECE DEJA ARCHIVEE se relit du disque, sans reseau (`piece_deja_la`) : une piece que son lecteur n'a pas lue,
    // ou un taux que les suites n'ont pas encore note vu.
    // UNE PANNE D'ORGANISME NE FAIT UN INCIDENT QUE SI ELLE RECOMMENCE : le telechargement d'un retour qui avait deja
    // rate au releve complet precedent (`rates_au_releve_complet`) ; le premier echec se retente seulement.
    let deja_rates = rates_au_releve_complet(ctx, canal)?;
    let mut rates: Vec<Annonce> = Vec::new();
    let a_telecharger: Vec<Annonce> = if tout { releve.trouves.clone() } else { releve.trouves.iter().filter(|r| !est_connu(&connus, r)).cloned().collect() };
    for r in a_telecharger {
        let Some(url) = piece_a_telecharger(&r, canal) else { continue };
        let (contenu, chemin) = match piece_deja_la(&ctx.racine, canal, &r)? {
            Some(piece) => piece,
            None => {
                let hote = socle::garde_reseau::hote_de(url.texte());
                if let Some((_, panne)) = muets.iter().find(|(h, _)| *h == hote) {
                    if r.nature_retour == NatureDuRetour::CertificatDeConformite {
                        let phrase = format!("Le retour de nature {} ne s'est pas téléchargé : {}", r.nature_retour, panne);
                        if !releve.plateforme_non_lue.contains(&phrase) {
                            releve.plateforme_non_lue.push(phrase);
                        }
                    }
                    rates.push(r);
                    continue;
                }
                // Une piece que le transport n'a pas demandee (son archive etait la quand il est parti) reste neuve.
                let Some(piece) = lu.prendre(&r) else {
                    rates.push(r);
                    continue;
                };
                match archiver_la_piece(ctx, canal, &r, piece) {
                    Ok(piece) => piece,
                    Err(p) if p.est_api() && p.code == Some(ureq::http::StatusCode::GONE) => {
                        suites.retires.push((r.nature_retour, url, p.echec));
                        continue;
                    }
                    Err(p) if p.est_api() => {
                        let phrase = format!("Le retour de nature {} ne s'est pas téléchargé : {}", r.nature_retour, p.echec.phrase);
                        if p.code.is_none() {
                            muets.push((hote, p.echec.phrase.clone()));
                        }
                        if est_connu(&deja_rates, &r) {
                            suites.panne(p);
                        }
                        match r.nature_retour {
                            NatureDuRetour::CertificatDeConformite => releve.plateforme_non_lue.push(phrase),
                            _ => suites.dit.incidents.push(phrase),
                        }
                        rates.push(r);
                        continue;
                    }
                    Err(p) => return Err(en_echec(p)),
                }
            }
        };
        // LE TAUX AT/MP NOTIFIE SE LIT DE LA NOTIFICATION (regle 1) : il se pose dans la surcouche, par les suites.
        if canal == CanalDesRetours::Dsn && r.nature_retour == NatureDuRetour::TauxAtMp {
            suites.taux_atmp.push((r.clone(), chemin.clone()));
        }
        // UN SIGNALEMENT REFUSE B1-208-10 : l'ordre etait deja pris ; la conduite a tenir se dit.
        if canal == CanalDesRetours::Dsn && r.nature_retour == NatureDuRetour::CertificatDeConformite {
            match crate::retours::declarations_du_bilan(&contenu) {
                Ok(ds) => {
                    for d in ds {
                        suites.dit.conduites.extend(crate::ordre_signalements::conduite_b1_208_10(&d, r.flux.as_ref()));
                    }
                }
                Err(e) => suites.illisibles.push(crate::retours::PieceIllisible::de(r.nature_retour, &chemin, e)?),
            }
        }
        // LE TAUX DU PAS SE LIT DU COMPTE RENDU (regle 1) : il va dans la fiche du salarie, par les suites.
        if canal == CanalDesRetours::Dsn && r.nature_retour == NatureDuRetour::TauxPas {
            suites.taux_pas.push((r.clone(), chemin.clone()));
        }
        releve.archives.push(RetourArchive { retour: r, chemin, contenu });
    }

    if canal == CanalDesRetours::Dsn {
        // L'EFFECTIF S'ECRIT SEUL : `config/effectifs.json` se refait depuis les archives.
        suites.illisibles.extend(reconstruire_effectifs(&ctx.racine)?);
    }

    let mut vus: Vec<Annonce> = Vec::new();
    if !releve.trouves.is_empty() {
        // Un depot n'est fini que quand sa reponse est la : chaque retour se range en face du depot qui l'a
        // provoque -- par le flux, et par rien d'autre.
        let contenus: Vec<_> = releve.archives.iter().map(|a| (a.retour.cle(), a.contenu.clone())).collect();
        releve.rattaches = suites.garder(crate::etats::rattacher_retours_avec_contenus(&ctx.racine, &releve.trouves, &contenus))?;
        // UNE PIECE QUE SON LECTEUR NE LIT PAS N'EST PAS UN RETOUR VU, comme un retour rate : elle reste neuve, et le
        // releve suivant la relit de son archive (`piece_deja_la`). Le taux AT/MP et le taux
        // du PAS se lisent dans les suites : ils s'y notent vus, une fois lus.
        let lus_aux_suites = |r: &Annonce| canal == CanalDesRetours::Dsn && matches!(r.nature_retour, NatureDuRetour::TauxAtMp | NatureDuRetour::TauxPas);
        let non_lus = archives_non_lues(&releve.archives, &suites.illisibles)?;
        for r in releve.trouves.iter().filter(|r| !rates.contains(r) && !non_lus.contains(r)) {
            if lus_aux_suites(r) && releve.archives.iter().any(|a| &a.retour == r) {
                suites.vus_une_fois_lus.push(r.clone());
            } else {
                vus.push(r.clone());
            }
        }
        noter_vus(ctx, &vus, canal)?;
    }

    // LE RELEVE COMPLET AVANCE jusqu'a la fin de ce qu'il a liste sans echec, et retient ce qu'il n'a pas note vu (rate,
    // piece non lue, taux que les suites liront) : le releve suivant le reprend par son annonce. Une liste qui n'a lu
    // aucune tranche laisse l'instant ou il etait.
    if complet {
        let jusqu_a = match lu_jusqu_a {
            Some(t) => Some(t),
            None => releve_complet(ctx, canal)?.map(|c| c.lu_jusqu_a),
        };
        if let Some(jusqu_a) = jusqu_a {
            let a_reprendre: Vec<Annonce> = releve.trouves.iter().filter(|r| !est_connu(&connus, r) && !vus.contains(r)).cloned().collect();
            retenir_le_releve_complet(ctx, canal, jusqu_a, a_reprendre, rates)?;
        }
    }

    // UN DEPOT QUE LES RETOURS ATTESTENT EST UN DEPOT : ce qu'un autre logiciel a depose sous le meme compte
    // entre au journal de lui-meme, et le mois qu'il declare n'est plus « en retard ».
    if canal == CanalDesRetours::Dsn {
        suites.garder(crate::reprise_journal::reprendre_les_depots(ctx, "releve"))?;
    }

    // L'AER SE RANGE DES QU'ELLE ARRIVE : la boite d'envoi la voit (les suites).
    if canal == CanalDesRetours::Dsn {
        suites.aer.extend(
            releve
                .archives
                .iter()
                .filter(|a| a.retour.nature_retour == NatureDuRetour::AerSpectacle)
                .map(|a| a.chemin.clone()),
        );
    }
    Ok(releve)
}

/// Les retours d'un flux de l'API DPAE -- UN AUTRE SERVICE que celui de la DSN, ses archives sont dans `retours/dpae/` --,
/// ranges. Il n'avance pas le releve complet (`ReleveComplet`) : il ne lit pas une plage.
fn ranger_le_flux(ctx: &Contexte, flux: &IdDeFlux, mut lu: ReleveLu, suites: &mut Suites) -> R<Releve> {
    let mut r = Releve::vide();
    let liste = match lu.listes.pop() {
        Some((_, l)) => l,
        None => Err(Panne::from(socle::echec::erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : la liste du flux n'a pas été demandée."))),
    };
    let trouves = std::mem::replace(&mut lu.authentification, Ok(())).and(liste);
    match trouves {
        Ok(t) => r.trouves = t,
        Err(p) if p.est_api() => {
            r.plateforme_non_lue.push(format!("Le flux {} ne s'est pas consulté : {}", flux, p.echec.phrase));
            suites.panne(p);
            return Ok(r);
        }
        Err(p) => return Err(en_echec(p)),
    }
    // Un telechargement rate (hors 410) n'est pas vu : la consultation par plage le reprend ; il ne fait l'incident de
    // l'organisme que s'il avait deja rate au releve complet precedent (`rates_au_releve_complet`).
    let deja_rates = rates_au_releve_complet(ctx, CanalDesRetours::Dpae)?;
    let mut rates: Vec<Annonce> = Vec::new();
    for x in r.trouves.clone() {
        let Some(url) = piece_a_telecharger(&x, CanalDesRetours::Dpae) else { continue };
        let piece = match piece_deja_la(&ctx.racine, CanalDesRetours::Dpae, &x)? {
            Some(piece) => Ok(piece),
            None => match lu.prendre(&x) {
                Some(piece) => archiver_la_piece(ctx, CanalDesRetours::Dpae, &x, piece),
                // Une piece que le transport n'a pas demandee (son archive etait la quand il est parti) reste neuve.
                None => {
                    rates.push(x);
                    continue;
                }
            },
        };
        match piece {
            Ok((contenu, chemin)) => r.archives.push(RetourArchive { retour: x, chemin, contenu }),
            // Un retour retire (HTTP 410) ne reviendra pas : l'editeur le sait, comme par la plage (INFERENCE, aucun
            // texte de l'Urssaf ne dit le 410 : `relever_retours`).
            Err(p) if p.est_api() && p.code == Some(ureq::http::StatusCode::GONE) => suites.retires.push((x.nature_retour, url, p.echec)),
            Err(p) if p.est_api() => {
                suites.dit.incidents.push(format!("Le retour de nature {} ne s'est pas téléchargé : {}", x.nature_retour, p.echec.phrase));
                if est_connu(&deja_rates, &x) {
                    suites.panne(p);
                }
                rates.push(x);
            }
            Err(p) => return Err(en_echec(p)),
        }
    }
    if !r.trouves.is_empty() {
        // Le chemin par flux accroche aussi ce qu'il trouve au journal.
        let contenus: Vec<_> = r.archives.iter().map(|a| (a.retour.cle(), a.contenu.clone())).collect();
        r.rattaches = suites.garder(crate::etats::rattacher_retours_avec_contenus(&ctx.racine, &r.trouves, &contenus))?;
        // Une piece que son lecteur ne lit pas n'est pas vue : la consultation par plage la reprend aussi.
        let non_lus = archives_non_lues(&r.archives, &suites.illisibles)?;
        let vus: Vec<Annonce> = r.trouves.iter().filter(|x| !rates.contains(x) && !non_lus.contains(x)).cloned().collect();
        noter_vus(ctx, &vus, CanalDesRetours::Dpae)?;
    }
    Ok(r)
}

// ------------------------------------------------------------------- l'effectif

/// `effectif.lire_crm118` : les effectifs d'un retour de nature 118 (code, valeur, periode, calcul), les parametres
/// (`RO.B008`) que lit le lecteur des comptes rendus NEOReS (`retours::lire_neores`, d'apres le cahier technique NEOReS
/// 2026.1.2, `atelier/reference/sources/neores/`) ; un XML qui ne se lit pas ne dit rien.
fn lire_crm118(contenu: &[u8]) -> R<Option<Vec<Mesure118>>> {
    let Some(crm) = crate::retours::lire_neores(contenu)? else { return Ok(None) };
    let mut out = Vec::new();
    for p in crm.parametres {
        let (Some(code), Some(valeur)) = (p.type_parametre, p.valeur) else { continue };
        let v = socle::grandeurs::lu::en_texte::<Effectif>(&valeur).map_err(|_| erreur(Classe::Illisible, format!("Le retour ne se lit pas en RO_B008_R002 (la valeur de l'effectif {}) : {} n'est pas un nombre.", code, socle::fichiers::repr(&valeur))))?;
        out.push(Mesure118 { code, valeur: v, debut: p.effet, fin: p.fin, calcule_le: p.calcule_le });
    }
    Ok(Some(out))
}

/// Un effectif qu'un compte rendu de nature 118 communique : son code, sa valeur, sa periode, le jour de son calcul.
struct Mesure118 {
    code: TypeDeParametreNeores,
    valeur: Effectif,
    debut: Option<Jour>,
    fin: Option<Jour>,
    calcule_le: Option<socle::paris::Moment>,
}

/// Ce que `config/effectifs.json` dit de lui-meme.
const QUOI_EFFECTIFS: &str = "Effectifs par année civile. A01 = effectif de sécurité sociale (art. L. 130-1 CSS), celui des seuils de cotisation. Ceux que l'Urssaf calcule et renvoie en compte rendu de nature 118 s'écrivent au relevé des retours ; ceux que la compagnie dit (dit_le) pour une année sans 118, par la route effectif, jusqu'à ce qu'un 118 de cette année les remplace.";

/// `config/effectifs.json` lu par sa forme (`droit::contexte::effectifs_lus`) ; aucun s'il n'existe pas.
fn effectifs_lus(racine: &Path) -> R<Option<FichierEffectifs>> {
    droit::contexte::effectifs_lus(racine).map_err(|m| m.reclasser(Classe::Illisible))
}

/// Ecrit `config/effectifs.json` s'il change : les effectifs par annee et par code.
fn ecrire_effectifs(racine: &Path, existant: Option<&FichierEffectifs>, annees: BTreeMap<Annee, BTreeMap<TypeDeParametreNeores, EffectifEcrit>>) -> R<()> {
    let donnees = FichierEffectifs { quoi: QUOI_EFFECTIFS.to_string(), annees };
    if existant != Some(&donnees) {
        socle::ecriture::ecrire_json(&droit::contexte::EFFECTIFS.dans(racine), &donnees, 2).map_err(|m| m.reclasser(Classe::Disque))?;
    }
    Ok(())
}

/// L'effectif de l'annee `an` est-il celui que la compagnie a dit (`dit_le`), et non celui d'un 118 ?
pub fn effectif_dit_par_la_compagnie(racine: &Path, an: Annee) -> R<bool> {
    Ok(dits(effectifs_lus(racine)?.as_ref()).iter().any(|(a, _)| *a == an))
}

/// Les effectifs que la compagnie a dits (`dit_le`), par annee.
fn dits(existant: Option<&FichierEffectifs>) -> Vec<(Annee, EffectifEcrit)> {
    existant
        .into_iter()
        .flat_map(|f| f.annees.iter())
        .filter_map(|(an, c)| c.get(&TypeDeParametreNeores::EffectifMoyen).filter(|a| a.dit_le.is_some()).map(|a| (*an, a.clone())))
        .collect()
}

/// Relit tous les 118 archives et reecrit `config/effectifs.json`. Pour chaque annee
/// et chaque code, le calcul le plus RECENT l'emporte ; l'effectif qu'une annee sans 118 a recu de la compagnie reste.
/// Ne touche pas au fichier s'il n'y a aucun 118. Un 118 que son lecteur ne lit pas se rend et ne compte pas (les autres
/// comptent : ce qu'un 118 lisible a dit reste) ; le disque remonte.
pub fn reconstruire_effectifs(racine: &Path) -> R<Vec<crate::retours::PieceIllisible>> {
    let dossier = racine.join(crate::retours::RETOURS);
    let mut illisibles = Vec::new();
    // Sans dossier des retours, aucun 118 n'est arrive.
    let lecture = match std::fs::read_dir(&dossier) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(illisibles),
        Err(e) => return Err(socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque)),
    };
    let mut noms: Vec<String> = Vec::new();
    for e in lecture {
        let nom = e.map_err(|x| socle::echec::du_disque(&dossier, &x).reclasser(Classe::Disque))?.file_name().to_string_lossy().into_owned();
        if nom.ends_with(".xml") && crate::retours::archive_de_nature(&nom, NatureDuRetour::Effectifs) {
            noms.push(nom);
        }
    }
    noms.sort();
    let mut annees: BTreeMap<Annee, BTreeMap<TypeDeParametreNeores, EffectifEcrit>> = BTreeMap::new();
    for nom in &noms {
        let p = dossier.join(nom);
        let octets = socle::fichiers::octets(&p).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
        let mesures = match lire_crm118(&octets) {
            Ok(Some(m)) => m,
            Ok(None) => continue,
            Err(e) => {
                illisibles.push(crate::retours::PieceIllisible::de(NatureDuRetour::Effectifs, &p, e)?);
                continue;
            }
        };
        for m in mesures {
            let Some(ref_an) = m.debut.or(m.fin) else { continue };
            let codes = annees.entry(Annee::du_mois(ref_an.mois_civil())).or_default();
            if codes.get(&m.code).is_some_and(|deja| deja.calcule_le > m.calcule_le) {
                continue;
            }
            codes.insert(m.code, EffectifEcrit { valeur: m.valeur, calcule_le: m.calcule_le, source: Some(CheminRelatif::sous(racine, &p)?), dit_le: None });
        }
    }
    if annees.is_empty() {
        return Ok(illisibles);
    }
    let existant = effectifs_lus(racine)?;
    for (an, dit) in dits(existant.as_ref()) {
        annees.entry(an).or_default().entry(TypeDeParametreNeores::EffectifMoyen).or_insert(dit);
    }
    ecrire_effectifs(racine, existant.as_ref(), annees)?;
    Ok(illisibles)
}

/// L'EFFECTIF QUE LA COMPAGNIE DIT POUR L'ANNEE `an` (l'effectif annuel moyen de l'annee civile, L. 130-1, I, CSS ;
/// `atelier/reference/sources/code-de-la-securite-sociale/LISEZ-MOI.md`, « L'effectif au sens de la sécurité sociale ») :
/// une compagnie venue d'un autre logiciel n'a pas les 118 de ses annees passees. `Ok(false)` : un 118 de cette annee
/// est deja la, et c'est lui qui vaut ; rien n'est ecrit.
pub fn poser_effectif(racine: &Path, an: Annee, valeur: Effectif, le: Jour) -> R<bool> {
    let existant = effectifs_lus(racine)?;
    let mut annees: BTreeMap<_, _> = existant.iter().flat_map(|f| f.annees.iter()).map(|(an, c)| (*an, c.clone())).collect();
    let codes = annees.entry(an).or_default();
    if codes.get(&TypeDeParametreNeores::EffectifMoyen).is_some_and(|a| a.dit_le.is_none()) {
        return Ok(false);
    }
    codes.insert(TypeDeParametreNeores::EffectifMoyen, EffectifEcrit { valeur, calcule_le: None, source: None, dit_le: Some(le) });
    ecrire_effectifs(racine, existant.as_ref(), annees)?;
    Ok(true)
}
