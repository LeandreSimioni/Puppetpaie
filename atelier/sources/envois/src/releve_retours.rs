//! La releve des retours des organismes et le client qui leur parle (net-entreprises pour la DSN, l'Urssaf pour la DPAE).
//!
//! RELEVER SE FAIT EN DEUX TEMPS (`AGENTS.md`, « Une marche après l'autre ») : aller a la boite de l'organisme ne fait
//! que lire, hors de toute marche, et ne rapporte que ce qu'il a publie (`ALaBoite::aller`, `Rapporte`) ; ranger ce qu'on
//! rapporte est une marche, qui juge sur ce qu'elle lit elle-meme (`ranger`). Aucune seance n'est exigee, rien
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

use droit::contexte::{Contexte, EffectifEcrit, FichierEffectifs, ProvenanceDeLEffectif, TypeDeParametreNeores};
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
use socle::adresse::Url;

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
            autre => Err(erreur(Classe::Illisible, socle::mots!("environnement inconnu : '{}'", autre))),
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

    /// La consultation d'une plage, et la cadence que le service y fixe (`Cadence`).
    fn consulter(&mut self, base: &Url, debut: Moment, fin: Option<Moment>) -> Result<(Vec<u8>, Cadence), Panne> {
        self.assurer_session()?;
        let (brut, entetes) = crate::transport::consulter(self.canal, base, self.jeton.as_ref(), debut, fin)?;
        Ok((brut, Cadence::des_entetes(&entetes)))
    }

    /// Les retours publies sur une plage, et la cadence que le service fixe pour la recherche suivante.
    pub fn lister_retours(&mut self, debut: Moment, fin: Moment) -> Result<(Vec<Annonce>, Cadence), Panne> {
        let base = self.adresses.retours.clone();
        let (brut, cadence) = self.consulter(&base, debut, Some(fin))?;
        Ok((crate::retours::liste_retours_d_octets(&brut).map_err(de_lecture)?, cadence))
    }

    /// `Client.lister_depots` : les depots que net-entreprises a vus sur une plage. L'adresse est celle de la consultation
    /// des retours, dont seul le service change (`lister-depots/1.0/` au lieu de `lister-retours-declarant/1.0/`).
    pub fn lister_depots(&mut self, debut: Moment, fin: Moment) -> Result<Vec<Depot>, Panne> {
        let base = Url::lire(&self.adresses.retours.texte().replace("lister-retours-declarant", "lister-depots"))?;
        let (brut, _) = self.consulter(&base, debut, Some(fin))?;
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
    /// CE QUI A EMPECHE DE LIRE LA PLATE-FORME, des incidents que l'appelant dit (les bilans avant un ordre en
    /// une phrase, la releve de toutes les natures en tete de ce qu'elle a a dire) : la liste des retours (le mot de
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
    disque::forme::lire_fichier(p, "Le journal des retours vus ne se lit pas.")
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
    disque::ecriture::ecrire_json(&p, &deja, 2)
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
/// quatre-vingt-dix jours avant maintenant (Léandre, 19/11/2026 : « il faut toujours prendre 90 jours »). Un releve qui remonte moins loin que cela n'est pas complet.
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
///
/// Jusqu'où le dernier relevé complet a lu : par canal, `retours/releve-complet.json` ou
/// `retours/dpae/releve-complet.json`, une seule forme (`quoi`, `lu_jusqu_a`, `a_reprendre`, `rates`, `prochain_appel`,
/// `etendue`), lue et écrite par `envois::releve_retours` seul : la fin de la dernière tranche qu'un relevé complet a
/// listée sans échec, et les retours listés pas encore vus (leur annonce, `retours::Annonce`, telle que la liste l'a
/// rendue). La liste coûte, pas la reprise : un retour à reprendre ne retient pas l'instant ; le relevé complet suivant
/// liste depuis l'instant, moins le recouvrement, et reprend ces retours par leur annonce, par le même chemin qu'un
/// retour listé (une archive déjà sur le disque se relit sans réseau) ; vus, ils en sortent ; publiés depuis plus de
/// quatre-vingt-dix jours (§ 8.2), ils en sortent notés vus, chez l'éditeur comme un retour retiré. Un retour repris
/// n'est pas compté nouveau. La liste filtre sur la publication, la mise à disposition du retour (guide de l'API DSN
/// v6.9, § 3.4.2 et § 3.4.4) : un retour publié tard tombe dans le relevé suivant. Le relevé complet n'appelle pas la
/// recherche avant l'heure que sa dernière réponse a fixée (`Cadence`, § 8.3.1) : il s'arrête là, et le suivant reprend
/// ; ses tranches ont l'étendue que le service a dite en dernier (§ 8.3.2), gardée d'un relevé à l'autre, une journée
/// tant qu'il ne l'a pas dite.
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
    /// L'heure minimum du prochain appel d'une recherche (`Cadence::prochain_appel`) : le releve complet suivant ne
    /// consulte pas avant. Absente, rien ne l'a fixee ; un fichier ecrit avant elle la lit absente, et le releve complet
    /// suivant l'ecrit.
    #[serde(default, with = "socle::paris::ecrit::seconde::option", skip_serializing_if = "Option::is_none")]
    pub prochain_appel: Option<Moment>,
    /// L'etendue maximum d'une plage de recherche que le service a dite (`Cadence::etendue`), en minutes : les tranches du
    /// releve complet suivant la prennent des la premiere. Absente, il ne l'a pas dite ; un fichier ecrit avant elle la lit
    /// absente.
    #[serde(default, with = "socle::temps::ecrit::minutes_opt", skip_serializing_if = "Option::is_none")]
    pub etendue: Option<std::time::Duration>,
}

/// Ce que `releve-complet.json` dit de lui-meme.
const QUOI_RELEVE_COMPLET: &str = "Jusqu'où le dernier relevé complet des retours (celui de l'ouverture) a lu ce canal, les retours listés pas encore vus, à reprendre (le relevé suivant repart une journée avant, et reprend ceux-là sans relister), et ceux dont le téléchargement a raté ; l'heure avant laquelle la recherche ne se rappelle pas.";

/// Le nom du fichier de `ReleveComplet`, dans le dossier de son canal.
const RELEVE_COMPLET: &str = "releve-complet.json";

/// Le fichier de `ReleveComplet` du canal, son dossier cree.
fn fichier_du_releve_complet(ctx: &Contexte, canal: CanalDesRetours) -> R<PathBuf> {
    Ok(dossier_archive(&ctx.racine, canal)?.join(RELEVE_COMPLET))
}

/// Jusqu'ou le dernier releve complet du canal a lu ; aucun : il n'y en a pas encore eu. Une lecture : rien ne se cree.
fn releve_complet(racine: &Path, canal: CanalDesRetours) -> R<Option<ReleveComplet>> {
    let p = canal.chemin(racine).join(RELEVE_COMPLET);
    if !p.exists() {
        return Ok(None);
    }
    disque::forme::lire_fichier(&p, "Le relevé complet des retours ne se lit pas.").map(Some)
}

/// Ecrit jusqu'ou le releve complet du canal a lu, ce qui reste a reprendre, et ce dont le telechargement a rate.
fn retenir_le_releve_complet(ctx: &Contexte, canal: CanalDesRetours, lu_jusqu_a: Moment, a_reprendre: Vec<Annonce>, rates: Vec<Annonce>, cadence: Cadence) -> R<()> {
    let p = fichier_du_releve_complet(ctx, canal)?;
    disque::ecriture::ecrire_json(&p, &ReleveComplet { quoi: QUOI_RELEVE_COMPLET.to_string(), lu_jusqu_a, a_reprendre, rates, prochain_appel: cadence.prochain_appel, etendue: cadence.etendue }, 2)
}

/// LES RETOURS DONT LE TELECHARGEMENT A RATE AU DERNIER RELEVE COMPLET DU CANAL (`ReleveComplet::rates`) : un echec
/// au telechargement de l'un d'eux, de nouveau, fait l'incident de l'organisme (`Suites::panne`) ; le premier echec d'un
/// retour ne le fait pas, il se retente. Sans releve complet encore, aucun n'a rate.
fn rates_au_releve_complet(ctx: &Contexte, canal: CanalDesRetours) -> R<Vec<CleDuRetour>> {
    Ok(releve_complet(&ctx.racine, canal)?.into_iter().flat_map(|c| c.rates).map(|r| r.cle()).collect())
}

/// LE DEBUT DE CE QUE LE SI DSN GARDE ENCORE a `fin` : trois mois de calendrier plus tot (`Regles::retours_gardes`).
pub fn debut_de_la_retention(fin: Moment) -> R<Moment> {
    let jour = fin.jour_de_paris().avant(droit::regles::regles()?.retours_gardes.pendant)?;
    Moment::a_paris(jour, socle::paris::HeureDuJour::MINUIT).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))
}

/// UN RETOUR A REPRENDRE QUE LE SI DSN NE SERT PLUS : publie avant `garde_depuis` (`debut_de_la_retention`). Il sort de la
/// reprise, note vu, et l'editeur le sait comme d'un retour retire (`Suites::retires`). Sans publication dite, son age ne
/// se sait pas : il reste a reprendre. Le canal DPAE a la meme retention (guide d'implementation de l'API DPAE, « Période
/// de rétention des retours » : « une période de rétention de 3 mois par le SI DPAE. Au-delà, les retours sont purgés »,
/// `atelier/reference/norme-dpae/API-DPAE-Guide-Implementation-NAT5492.pdf`).
fn hors_de_l_horizon(r: &Annonce, garde_depuis: Moment) -> bool {
    r.publication.is_some_and(|p| p < garde_depuis)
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
pub(crate) fn archive_deja_la(racine: &Path, canal: CanalDesRetours, retour: &Annonce) -> R<Option<PathBuf>> {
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
            let contenu = disque::fichiers::octets(&chemin).map_err(|e| crate::etats::erreur_io(&e, &chemin))?;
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

/// Les cles des retours deja vus sur le canal. Une lecture : rien ne se cree.
fn deja_vus(racine: &Path, canal: CanalDesRetours) -> R<Vec<CleDuRetour>> {
    Ok(lire_vus(&canal.chemin(racine).join(JOURNAL_DES_VUS))?.iter().map(Annonce::cle).collect())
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

/// UNE TRANCHE DE RECHERCHE, tant que le service n'a pas dit son etendue : vingt-quatre heures. Pour la consultation des
/// depots, c'est le texte : « La plage de recherche est limitée à 24h » (guide de l'API DSN v6.9, § 3.3.1,
/// `atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.9-20260904.txt`, l. 1393). Pour les
/// retours, le service dit l'etendue permise dans l'en-tete `Accept-Ranges` de chaque reponse (§ 8.3.2, l. 5155-5164 ;
/// `Cadence`) ; la premiere tranche d'un aller, avant toute reponse, est d'une journee : INFERENCE, l'etendue que le
/// service accepte de fait.
const UNE_JOURNEE: std::time::Duration = std::time::Duration::from_secs(86_400);

/// LA CADENCE QUE LE SERVICE DE RECHERCHE FIXE, dans les en-tetes d'une reponse en succes (guide de l'API DSN v6.9, § 8.3,
/// « Contraintes de polling », l. 5131-5164) : `prochain_appel`, « l'heure minimum du prochain appel », l'en-tete
/// `Expires` (« Expires: Thu, 01 Dec 1994 16:00:00 GMT », la date d'un en-tete, `socle::paris::date_rfc5322`) ;
/// `etendue`, l'etendue maximum d'une plage de recherche, l'en-tete `Accept-Ranges` (« Accept-Ranges: minutes=0-60, ou 0
/// et 60 sont l'étendue minimum et maximum, en minutes »). Un en-tete absent, ou qu'on ne lit pas, ne fixe rien. Le canal
/// DPAE suit le meme guide : INFERENCE du guide de l'API DPAE, qui renvoie a celui de la DSN.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cadence {
    pub prochain_appel: Option<Moment>,
    pub etendue: Option<std::time::Duration>,
}

impl Cadence {
    fn des_entetes(entetes: &crate::transport::Entetes) -> Cadence {
        let prochain_appel = crate::transport::entete(entetes, "Expires").and_then(socle::paris::date_rfc5322);
        // `minutes=0-60` : le maximum, apres le tiret ; une etendue nulle ne permet aucune plage, elle ne se lit pas.
        let etendue = crate::transport::entete(entetes, "Accept-Ranges")
            .and_then(|v| v.trim().strip_prefix("minutes="))
            .and_then(|v| v.split_once('-'))
            .and_then(|(_, max)| max.trim().parse::<u64>().ok())
            .filter(|m| *m > 0)
            .and_then(|m| m.checked_mul(60))
            .map(std::time::Duration::from_secs);
        Cadence { prochain_appel, etendue }
    }
}

/// La fin de la tranche qui part de `t`, d'`etendue` au plus, sans passer `fin`.
fn fin_de_tranche(t: Moment, fin: Moment, etendue: std::time::Duration) -> R<Moment> {
    if fin.depuis(t).is_some_and(|d| d > etendue) {
        t.plus_duree(etendue).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))
    } else {
        Ok(fin)
    }
}

/// Une plage decoupee par journee (`UNE_JOURNEE`), en tranches contigues : la fin de l'une est le debut de la suivante.
pub fn tranches(debut: Moment, fin: Moment) -> R<Vec<(Moment, Moment)>> {
    // La requete ecrit ses bornes a la seconde : une fraction ne fait pas une tranche de plus.
    let (debut, fin) = (debut.a_la_seconde(), fin.a_la_seconde());
    let mut v = Vec::new();
    let mut t = debut;
    while t < fin {
        let suivant = fin_de_tranche(t, fin, UNE_JOURNEE)?;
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
                retours.push(base(NatureDuRetour::CertificatDeConformite, Some(Verdict::Ok), "Bilan de conformité (compagnie fictive)"));
                let mut m = base(NatureDuRetour::CertificatDpae, Some(Verdict::Ok), "Certificat de conformité des DPAE (compagnie fictive)");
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
                retours.push(base(NatureDuRetour::AccuseDEnregistrement, Some(Verdict::Ok), "Accusé de réception (compagnie fictive)"));
                retours.push(base(NatureDuRetour::CertificatDeConformite, Some(Verdict::Ok), "Bilan de conformité (compagnie fictive)"));
                // L'AER : seulement quand elle est due, et avec sa piece, comme France Travail la publie.
                if let Some(archive) = aer_jouee(ctx, l)? {
                    let r46 = base(NatureDuRetour::AerSpectacle, None, "Attestation employeur rematérialisée (compagnie fictive)");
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
        suites.illisibles.extend(reconstruire_effectifs(&ctx.racine, ecrits(ctx)?)?);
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

// ------------------------------------------------------------------ la releve : aller a la boite, puis ranger

/// CE QU'ON VA CHERCHER A LA BOITE D'UN ORGANISME (`AGENTS.md`, « Une marche après l'autre ») : aller chercher sa
/// reponse ne fait que lire, et se fait hors de toute marche (`aller`) ; ranger ce qu'on a rapporte ecrit, et se fait
/// dans une marche (`ranger`), qui juge sur ce qu'elle lit elle-meme. `client` : le client du service, avec son mot de
/// passe (le canal DPAE passe le sien, avec `canal` `Dpae`) ; aucun : aucun mot de passe n'est pose, et cela se dit.
/// `tout` : les retours deja vus se retelechargent aussi. `flux` : le flux d'une DPAE, quand on le connait, le seul
/// chemin documente (la FAQ) ; ses retours se listent par lui, sans plage, et n'avancent pas le releve complet.
///
/// Ce qu'une compagnie au monde va chercher à la boîte d'un organisme : la compagnie, le client de sa consultation, le
/// canal, la plage, tout ou les seuls neufs, le flux d'une DPAE) : l'aller, hors de toute marche, n'écrit rien ; ce que
/// la plate-forme a rendu (ses annonces, ses pièces et leurs octets, ce qu'elle n'a pas rendu, ce qui a empêché de la
/// lire), que le rangement, dans une marche, archive et range en jugeant sur ce qu'il lit lui-même.
pub struct ALaBoite {
    pub racine: PathBuf,
    pub client: Option<Client>,
    pub canal: CanalDesRetours,
    pub plage: PlageDuReleve,
    pub tout: bool,
    pub flux: Option<IdDeFlux>,
}

/// CE QU'ON RAPPORTE DE LA BOITE (`ALaBoite::aller`), et rien d'autre : ce que l'organisme a rendu, ses annonces, ses
/// pieces et leurs octets ; ce qui a empeche de le lire. Rien n'en est encore ecrit : le rangement (`ranger`) l'archive et
/// le range.
pub struct Rapporte {
    canal: CanalDesRetours,
    tout: bool,
    /// La plage listee ; aucune par flux.
    plage: Option<PlageListee>,
    /// Les annonces que la liste a rendues (de la seule nature demandee, s'il y en a une).
    listes: Vec<Annonce>,
    /// Les pieces telechargees, avec le type de contenu que l'organisme a dit.
    pieces: Vec<(Annonce, Vec<u8>, Option<String>)>,
    /// Les pieces que l'organisme n'a pas rendues.
    rates: Vec<(Annonce, PieceRatee)>,
    /// Ce qui a empeche de lire la liste (`Releve::plateforme_non_lue`).
    plateforme_non_lue: Vec<String>,
    /// Les pannes de l'organisme rencontrees en liste (`Suites::panne`).
    pannes: Vec<Panne>,
    /// Ce qui a arrete l'aller en chemin (un disque, une reponse qui ne se lit pas) : le rangement archive ce qui est
    /// rapporte, puis le rend.
    arret: Option<Echec>,
}

/// LA PLAGE QUE L'ALLER A LISTEE : `complete` (l'horizon d'un releve complet, `PlageDuReleve::Complete`), son debut et sa
/// fin, et `lu_jusqu_a` : la fin de la derniere tranche listee sans echec, toutes celles d'avant listees aussi.
///
/// Ce que l'aller a lu de la liste d'une plate-forme : la plage, complète ou non, et jusqu'où elle a été lue) ; une
/// pièce annoncée que l'aller n'a pas rapportée (la plate-forme muette, la pièce retirée, une panne.
struct PlageListee {
    complete: Option<std::time::Duration>,
    debut: Moment,
    fin: Moment,
    lu_jusqu_a: Option<Moment>,
    /// L'heure minimum du prochain appel que la derniere recherche en succes a fixee (`Cadence::prochain_appel`), ou celle
    /// que le releve complet precedent avait retenue si aucune recherche n'a repondu.
    prochain_appel: Option<Moment>,
    /// L'etendue d'une plage que le service a dite en dernier, dans cet aller ou au releve complet precedent.
    etendue: Option<std::time::Duration>,
}

/// UNE PIECE QUE L'ORGANISME N'A PAS RENDUE : retiree (HTTP 410, son adresse et le refus), une panne de l'organisme, ou un
/// hote qui ne repondait plus dans cet aller (la phrase de sa panne) et qui n'a pas ete appele pour elle.
enum PieceRatee {
    Retire(Url, Echec),
    Panne(Panne),
    Muet(String),
}

impl Rapporte {
    fn nouveau(canal: CanalDesRetours, tout: bool) -> Rapporte {
        Rapporte { canal, tout, plage: None, listes: Vec::new(), pieces: Vec::new(), rates: Vec::new(), plateforme_non_lue: Vec::new(), pannes: Vec::new(), arret: None }
    }
}

impl ALaBoite {
    /// ALLER A LA BOITE, hors de toute marche : lister ce que l'organisme a publie et telecharger les pieces. Rien ne
    /// s'ecrit dans la compagnie ; ce qui y est deja (les retours vus, le releve complet, les archives) se lit pour ne pas
    /// retelecharger une piece, et le rangement le rejuge (`ranger`).
    pub fn aller(self) -> Rapporte {
        let ALaBoite { racine, client, canal, plage, tout, flux } = self;
        // PAR FLUX, chaque retour du flux se reprend, vu ou non : le flux est le chemin d'une seule declaration.
        let mut r = Rapporte::nouveau(canal, tout || flux.is_some());
        match client {
            Some(mut client) => {
                if let Err(e) = r.chercher(&racine, &mut client, plage, flux.as_ref()) {
                    r.arret = Some(e);
                }
            }
            None => r.plateforme_non_lue.push(format!(concat!("Le mot de passe de {} n'est pas posé : le poser dans ", droit::page!(MotsDePasse), "."), canal.service_du_mot_de_passe())),
        }
        r
    }
}

impl Rapporte {
    /// La liste (par flux, ou la plage par tranches, `Cadence`) puis les pieces, hors de toute marche.
    fn chercher(&mut self, racine: &Path, client: &mut Client, plage: PlageDuReleve, flux: Option<&IdDeFlux>) -> R<()> {
        let canal = self.canal;
        if let Some(flux) = flux {
            match client.authentifier().and_then(|_| client.lister_retours_du_flux(flux)) {
                Ok(t) => self.listes = t,
                Err(p) if p.est_api() => {
                    self.plateforme_non_lue.push(format!("Le flux {} ne s'est pas consulté : {}", flux, p.echec.phrase));
                    self.pannes.push(p);
                    return Ok(());
                }
                Err(p) => return Err(en_echec(p)),
            }
            let a_chercher = self.listes.clone();
            return self.telecharger(racine, client, a_chercher, Vec::new());
        }
        match client.authentifier() {
            Ok(()) => {}
            Err(p) if p.est_api() => {
                self.plateforme_non_lue.push(p.echec.phrase.clone());
                self.pannes.push(p);
                return Ok(());
            }
            Err(p) => return Err(en_echec(p)),
        }
        let connus = deja_vus(racine, canal)?;
        let maintenant = socle::temps::secondes();
        let (debut, fin, nature, complete, precedent) = match plage {
            PlageDuReleve::Complete { jusqu_a } => {
                let precedent = releve_complet(racine, canal)?;
                let debut = depart_du_releve_complet(precedent.as_ref(), maintenant, jusqu_a)?.0;
                (debut, maintenant, None, Some(jusqu_a), precedent)
            }
            PlageDuReleve::Bornee { debut, fin, nature } => (debut, fin, nature, None, None),
        };
        // CE QUE LE RELEVE COMPLET PRECEDENT A LAISSE A REPRENDRE (`ReleveComplet::a_reprendre`) se cherche avec les
        // retours listes ; le rangement juge ce qui en sort (`ranger`).
        let retenus: Vec<Annonce> = precedent.iter().flat_map(|c| c.a_reprendre.iter()).filter(|r| !est_connu(&connus, r)).cloned().collect();
        // LA PLAGE SE DEMANDE PAR TRANCHES CONTIGUES, de l'etendue que le service a dite en dernier, dans
        // cet aller ou au releve complet precedent (`Cadence::etendue`, `ReleveComplet::etendue`), d'une journee tant qu'il
        // ne l'a pas dite (`UNE_JOURNEE`) : une reponse a l'etendue d'un mois rattrape d'un appel ce qu'une journee ferait
        // en trente passages.
        // UN 404 SUR UNE TRANCHE VEUT DIRE << RIEN SUR CETTE TRANCHE >> ; tout autre code arrete : un 401 ne
        // s'ameliorera pas au jour suivant.
        // LE RELEVE COMPLET N'APPELLE PAS AVANT « L'HEURE MINIMUM DU PROCHAIN APPEL » (`Cadence::prochain_appel`, guide de
        // l'API DSN v6.9, § 8.3.1) : ni au debut de l'aller, avant l'heure que la reponse d'un releve complet precedent a
        // fixee, ni entre deux tranches. La plage reste a lire depuis ou elle s'est arretee (`lu_jusqu_a`), et le passage
        // suivant la reprend, comme apres un 429 ; ce qui est a reprendre se cherche quand meme (le telechargement n'a pas
        // cette contrainte : « pas de restriction d'utilisation des services de dépôt et de téléchargement »). Une plage
        // bornee (suivre un depot, les bilans avant un signalement) se lit d'un tenant, a la demande.
        // La requete ecrit ses bornes a la seconde : une fraction ne fait pas une tranche de plus.
        let (de, a) = (debut.a_la_seconde(), fin.a_la_seconde());
        let mut lu_jusqu_a: Option<Moment> = None;
        let mut prochain_appel = precedent.as_ref().and_then(|c| c.prochain_appel);
        let mut etendue_dite = precedent.as_ref().and_then(|c| c.etendue);
        // Les hotes qui n'ont pas repondu dans cet aller, avec la phrase de leur panne.
        let mut muets: Vec<(String, String)> = Vec::new();
        let mut t0 = de;
        while t0 < a {
            if complete.is_some() && prochain_appel.is_some_and(|p| p > socle::temps::secondes()) {
                break;
            }
            // Tant que le service ne l'a pas dite, une journee : l'inference ecrite a `UNE_JOURNEE`.
            let etendue = match etendue_dite {
                Some(e) => e,
                None => UNE_JOURNEE,
            };
            let t1 = fin_de_tranche(t0, a, etendue)?;
            match client.lister_retours(t0, t1) {
                Ok((trouves, cadence)) => {
                    self.listes.extend(trouves.into_iter().filter(|r| nature.is_none_or(|n| r.nature_retour == n)));
                    prochain_appel = cadence.prochain_appel;
                    if cadence.etendue.is_some() {
                        etendue_dite = cadence.etendue;
                    }
                }
                Err(p) if p.est_api() && p.code == Some(ureq::http::StatusCode::NOT_FOUND) => {}
                // UN 429 AU RELEVE COMPLET (celui de la veille) : l'appel vient avant « l'heure minimum du prochain
                // appel » que l'organisme fixe, ou la plage passe l'etendue qu'il admet (guide de l'API DSN v6.9, § 8.3.1
                // et § 9.1.1, `atelier/reference/sources/gip-mds-api-dsn/` ; le canal DPAE reprend ces codes, INFERENCE
                // du guide de l'API DPAE qui renvoie a celui de la DSN). La plage reste a lire depuis ou elle s'est
                // arretee (`lu_jusqu_a`), et le passage suivant la reprend : la compagnie n'a rien a en faire, et ne le
                // lit pas ; l'editeur le recoit a chaque fois (`pannes`), un 429 qui revient se voit chez lui. Hors du
                // releve complet (les bilans d'une plage bornee, avant un signalement), il se dit comme toute panne.
                Err(p) if p.est_api() && complete.is_some() && p.code == Some(ureq::http::StatusCode::TOO_MANY_REQUESTS) => {
                    self.pannes.push(p);
                    break;
                }
                Err(p) if p.est_api() => {
                    self.plateforme_non_lue.push(p.echec.phrase.clone());
                    // UN HOTE QUI NE REPOND PAS (aucun statut HTTP) n'est plus appele dans cet aller (`telecharger`).
                    if p.code.is_none() {
                        muets.push((disque::garde_reseau::hote_de(client.adresses.retours.texte()), p.echec.phrase.clone()));
                    }
                    self.pannes.push(p);
                    break;
                }
                Err(p) => return Err(en_echec(p)),
            }
            lu_jusqu_a = Some(t1);
            t0 = t1;
        }
        self.plage = Some(PlageListee { complete, debut, fin, lu_jusqu_a, prochain_appel, etendue: etendue_dite });
        let listes: Vec<CleDuRetour> = self.listes.iter().map(Annonce::cle).collect();
        let mut a_chercher = self.listes.clone();
        a_chercher.extend(retenus.into_iter().filter(|r| !est_connu(&listes, r)));
        let a_chercher = if self.tout { a_chercher } else { a_chercher.into_iter().filter(|r| !est_connu(&connus, r)).collect() };
        self.telecharger(racine, client, a_chercher, muets)
    }

    /// LES PIECES DE `a_chercher` que le disque n'a pas deja (`archive_deja_la` : elles se relisent au rangement) :
    /// telechargees, ou ce qui les a retenues. UN HOTE QUI NE REPOND PAS (aucun statut HTTP) n'est plus appele dans cet
    /// aller. Un retour que l'organisme a retire (HTTP 410) le dit.
    fn telecharger(&mut self, racine: &Path, client: &mut Client, a_chercher: Vec<Annonce>, mut muets: Vec<(String, String)>) -> R<()> {
        let canal = self.canal;
        for r in a_chercher {
            let Some(url) = piece_a_telecharger(&r, canal) else { continue };
            if archive_deja_la(racine, canal, &r)?.is_some() {
                continue;
            }
            let hote = disque::garde_reseau::hote_de(url.texte());
            if let Some((_, panne)) = muets.iter().find(|(h, _)| *h == hote) {
                let panne = panne.clone();
                self.rates.push((r, PieceRatee::Muet(panne)));
                continue;
            }
            match client.telecharger(&url) {
                Ok((contenu, ctype)) => self.pieces.push((r, contenu, ctype)),
                Err(p) if p.est_api() && p.code == Some(ureq::http::StatusCode::GONE) => self.rates.push((r, PieceRatee::Retire(url, p.echec))),
                Err(p) if p.est_api() => {
                    if p.code.is_none() {
                        muets.push((hote, p.echec.phrase.clone()));
                    }
                    self.rates.push((r, PieceRatee::Panne(p)));
                }
                Err(p) => return Err(en_echec(p)),
            }
        }
        Ok(())
    }
}

/// D'OU REPART UN RELEVE COMPLET, a `fin`, apres `precedent` : l'instant ou il s'etait arrete, moins le recouvrement,
/// jamais plus loin que `jusqu_a` avant `fin` ; et s'il lit tout ce qu'un releve complet doit lire (`entiere`).
/// Un instant retenu posterieur a `fin` (une montre en avance le jour ou il a ete ecrit) ne dit rien : la plage repart du
/// plus loin, comme sans releve precedent. UNE PLAGE ENTIERE est celle que l'appelant n'a pas raccourcie (`jusqu_a` plus
/// court que l'horizon laisserait un trou entre l'instant retenu et le debut de cette plage, que l'instant avance
/// refermerait pour toujours).
fn depart_du_releve_complet(precedent: Option<&ReleveComplet>, fin: Moment, jusqu_a: std::time::Duration) -> R<(Moment, bool)> {
    let au_plus_loin = fin.moins_duree(jusqu_a).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?;
    let repris = match precedent.filter(|c| c.lu_jusqu_a <= fin) {
        Some(c) => Some(c.lu_jusqu_a.moins_duree(RECOUVREMENT).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?),
        None => None,
    };
    let entiere = jusqu_a >= HORIZON_DU_RELEVE_COMPLET || repris.is_some_and(|r| r >= au_plus_loin);
    let depart = match repris {
        Some(r) => r.max(au_plus_loin),
        None => au_plus_loin,
    };
    Ok((depart, entiere))
}

/// RANGER CE QU'ON A RAPPORTE DE LA BOITE, dans une marche, sur ce que cette marche lit elle-meme : les retours deja vus,
/// le releve complet et ce qu'il laisse a reprendre, les archives. L'archive brute est la piece justificative : elle
/// s'ecrit avant toute analyse. LE BRANCHEMENT, lu dans cette marche (`branchement`), decide : la branche « message » ne
/// range rien (rien n'est parti, rien ne revient).
pub fn ranger(ctx: &Contexte, branchement: Branchement, rapporte: Rapporte, suites: &mut Suites) -> R<Releve> {
    let mut releve = Releve::vide();
    if let Branchement::Message(_) = branchement {
        return Ok(releve);
    }
    let Rapporte { canal, tout, plage, listes, mut pieces, rates: mut rapportes, plateforme_non_lue, pannes, arret } = rapporte;
    releve.plateforme_non_lue = plateforme_non_lue;
    for p in pannes {
        suites.panne(p);
    }
    // UN ALLER ARRETE EN CHEMIN : ce qu'il a rapporte s'archive, puis l'arret se rend ; le releve suivant relit ces pieces
    // de leur archive (`piece_deja_la`).
    if let Some(e) = arret {
        for (r, contenu, ctype) in &pieces {
            archiver(ctx, r, contenu, ctype.as_deref(), canal)?;
        }
        return Err(e);
    }
    let connus = deja_vus(&ctx.racine, canal)?;
    let fin = match &plage {
        Some(p) => p.fin,
        None => socle::temps::secondes(),
    };
    // LE RELEVE COMPLET, tel que ce rangement le lit : ce releve n'avance l'instant retenu que s'il a lu tout ce qu'un
    // releve complet doit lire, a la date reelle de la machine (un jour pose par `--date` ecrirait un instant qui n'est pas
    // celui de la montre), depuis la ou le releve complet repart maintenant (`depart_du_releve_complet`) : l'aller ne
    // laisse aucun trou entre l'instant retenu et le debut de ce qu'il a liste.
    let (precedent, complet) = match &plage {
        Some(PlageListee { complete: Some(jusqu_a), debut, fin, .. }) => {
            let precedent = releve_complet(&ctx.racine, canal)?;
            let (depart, entiere) = depart_du_releve_complet(precedent.as_ref(), *fin, *jusqu_a)?;
            let a_la_date_reelle = socle::temps::jour_de_paris() == socle::temps::jour_de_la_montre();
            (precedent, a_la_date_reelle && entiere && *debut <= depart)
        }
        Some(_) | None => (None, false),
    };
    let lu_jusqu_a = plage.as_ref().and_then(|p| p.lu_jusqu_a);
    let cadence = Cadence { prochain_appel: plage.as_ref().and_then(|p| p.prochain_appel), etendue: plage.as_ref().and_then(|p| p.etendue) };
    // JUSQU'OU LE RELEVE COMPLET A LU, apres ce rangement : la fin de ce que l'aller a liste sans echec, jamais avant
    // l'instant qu'un autre releve a retenu entre-temps ; une liste qui n'a lu aucune tranche laisse l'instant ou il etait.
    let retenu_avant = precedent.as_ref().map(|c| c.lu_jusqu_a).filter(|t| *t <= fin);
    let avance = |lu: Option<Moment>| match (lu, retenu_avant) {
        (Some(t), Some(r)) => Some(t.max(r)),
        (Some(t), None) => Some(t),
        (None, _) => precedent.as_ref().map(|c| c.lu_jusqu_a),
    };
    // CE QUE LE RELEVE COMPLET PRECEDENT A LAISSE A REPRENDRE (`ReleveComplet::a_reprendre`) : ce qu'un autre releve a
    // note vu depuis en sort ; ce que le SI DSN ne sert plus en sort aussi, note vu, et l'editeur le sait
    // (`hors_de_l_horizon`) ; le reste se reprend par son annonce, plus bas, avec les retours listes.
    let mut retenus: Vec<Annonce> = Vec::new();
    let mut expires: Vec<Annonce> = Vec::new();
    let garde_depuis = debut_de_la_retention(fin)?;
    for r in precedent.iter().flat_map(|c| c.a_reprendre.iter()).filter(|r| !est_connu(&connus, r)) {
        // A un jour pose (`--date`), l'age d'un retour n'est pas le sien : rien n'en sort.
        if socle::temps::jour_de_paris() == socle::temps::jour_de_la_montre() && hors_de_l_horizon(r, garde_depuis) {
            expires.push(r.clone());
        } else {
            retenus.push(r.clone());
        }
    }
    let textes = droit::avis::textes()?;
    for r in &expires {
        if let (Some(url), Some(publie)) = (r.url.clone(), jour_de_publication_dit(r)) {
            let texte = match canal {
                CanalDesRetours::Dsn => &textes.retours_de_la_dsn_gardes,
                CanalDesRetours::Dpae => &textes.retours_de_la_dpae_gardes,
            };
            let phrase = socle::mots!("Retour nature {} publié le {}, jamais lu : il est trop ancien pour se télécharger.", r.nature_retour, publie);
            suites.retires.push((r.nature_retour, url, erreur(Classe::Organisme, phrase).selon(texte)));
        }
    }
    if !expires.is_empty() {
        noter_vus(ctx, &expires, canal)?;
    }
    // CE QUE LA LISTE A RENDU : un retour retenu qu'elle rend de nouveau n'est pas nouveau, il a deja ete compte.
    let cles_retenues: Vec<CleDuRetour> = retenus.iter().map(Annonce::cle).collect();
    for r in listes {
        if !est_connu(&connus, &r) && !est_connu(&cles_retenues, &r) {
            releve.nouveaux.push(r.clone());
        }
        releve.trouves.push(r);
    }
    // LES RETOURS RETENUS que la liste n'a pas rendus de nouveau se reprennent par leur annonce, sans relister leur
    // journee : ils rejoignent les retours trouves, et suivent leur chemin (piece rapportee ou archive deja la, lecture,
    // rangement, vus).
    let listes: Vec<CleDuRetour> = releve.trouves.iter().map(Annonce::cle).collect();
    releve.trouves.extend(retenus.into_iter().filter(|r| !est_connu(&listes, r)));
    // La liste n'a pas pu se lire, et rien n'est trouve ni a reprendre : il n'y a rien a ranger ; ce qui a ete liste sans
    // echec avance le releve complet.
    if !releve.plateforme_non_lue.is_empty() && releve.trouves.is_empty() {
        if let (true, Some(jusqu_a)) = (complet, avance(lu_jusqu_a).filter(|_| lu_jusqu_a.is_some())) {
            retenir_le_releve_complet(ctx, canal, jusqu_a, Vec::new(), Vec::new(), cadence)?;
        }
        return Ok(releve);
    }

    // UN RETOUR RATE N'EST PAS UN RETOUR VU : un echec reste NEUF, et se retente au releve suivant. Sauf un retour que
    // l'organisme a retire : HTTP 410, « la ressource n'est plus disponible » (guide de l'API DSN v6.9, § 9.1.7 « Codes
    // HTTP standard », l. 5413-5416) ; il ne reviendra pas, il se note vu, et l'editeur le sait (`Suites::retires`). Sur
    // le canal DPAE, aucun texte de l'Urssaf ne dit le 410 : INFERENCE, son service suit le code HTTP comme celui de la DSN.
    // UN HOTE QUI NE REPOND PAS (aucun statut HTTP) n'est plus appele dans l'aller : les autres retours qu'il sert
    // restent neufs, et se tentent au releve suivant ; un bilan parmi eux n'est pas lu, et cela se dit, de ce bilan.
    // UNE PIECE DEJA ARCHIVEE se relit du disque (`piece_deja_la`) : une piece que son lecteur n'a pas lue, ou un taux
    // que les suites n'ont pas encore note vu. UNE PIECE QUE L'ALLER N'A PAS CHERCHEE (un retour qu'il ne savait pas a
    // reprendre) reste neuve, sans avoir rate : le releve suivant la cherche.
    // UNE PANNE D'ORGANISME NE FAIT UN INCIDENT QUE SI ELLE RECOMMENCE : le telechargement d'un retour qui avait deja
    // rate au releve complet precedent (`rates_au_releve_complet`) ; le premier echec se retente seulement.
    let deja_rates = rates_au_releve_complet(ctx, canal)?;
    let mut rates: Vec<Annonce> = Vec::new();
    let mut pas_cherches: Vec<Annonce> = Vec::new();
    let a_telecharger: Vec<Annonce> = if tout { releve.trouves.clone() } else { releve.trouves.iter().filter(|r| !est_connu(&connus, r)).cloned().collect() };
    for r in a_telecharger {
        if piece_a_telecharger(&r, canal).is_none() {
            continue;
        }
        let rapportee = pieces.iter().position(|(a, _, _)| a.cle() == r.cle()).map(|i| pieces.swap_remove(i));
        let ratee = rapportes.iter().position(|(a, _)| a.cle() == r.cle()).map(|i| rapportes.swap_remove(i).1);
        let (contenu, chemin) = match (piece_deja_la(&ctx.racine, canal, &r)?, rapportee, ratee) {
            (Some(piece), _, _) => piece,
            (None, Some((_, contenu, ctype)), _) => {
                let chemin = archiver(ctx, &r, &contenu, ctype.as_deref(), canal)?;
                (contenu, chemin)
            }
            (None, None, Some(PieceRatee::Retire(url, e))) => {
                suites.retires.push((r.nature_retour, url, e));
                continue;
            }
            (None, None, Some(PieceRatee::Muet(panne))) => {
                if r.nature_retour == NatureDuRetour::CertificatDeConformite {
                    let phrase = format!("Le retour de nature {} ne s'est pas téléchargé : {}", r.nature_retour, panne);
                    if !releve.plateforme_non_lue.contains(&phrase) {
                        releve.plateforme_non_lue.push(phrase);
                    }
                }
                rates.push(r);
                continue;
            }
            (None, None, Some(PieceRatee::Panne(p))) => {
                let phrase = format!("Le retour de nature {} ne s'est pas téléchargé : {}", r.nature_retour, p.echec.phrase);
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
            (None, None, None) => {
                pas_cherches.push(r);
                continue;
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
        suites.illisibles.extend(reconstruire_effectifs(&ctx.racine, ecrits(ctx)?)?);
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
        for r in releve.trouves.iter().filter(|r| !rates.contains(r) && !pas_cherches.contains(r) && !non_lus.contains(r)) {
            if lus_aux_suites(r) && releve.archives.iter().any(|a| &a.retour == r) {
                suites.vus_une_fois_lus.push(r.clone());
            } else {
                vus.push(r.clone());
            }
        }
        noter_vus(ctx, &vus, canal)?;
    }

    // LE RELEVE COMPLET AVANCE (`avance`), et retient ce qu'il n'a pas note vu (rate, pas cherche, piece non lue, taux que
    // les suites liront) : le releve suivant le reprend par son annonce.
    if complet {
        if let Some(jusqu_a) = avance(lu_jusqu_a) {
            let a_reprendre: Vec<Annonce> = releve.trouves.iter().filter(|r| !est_connu(&connus, r) && !vus.contains(r)).cloned().collect();
            retenir_le_releve_complet(ctx, canal, jusqu_a, a_reprendre, rates, cadence)?;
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

// ------------------------------------------------------------------- l'effectif

/// `effectif.lire_crm118` : les effectifs d'un retour de nature 118 (code, valeur, periode, calcul), les parametres
/// (`RO.B008`) que lit le lecteur des comptes rendus NEOReS (`retours::lire_neores`, d'apres le cahier technique NEOReS
/// 2026.1.2, `atelier/reference/sources/neores/`) ; un XML qui ne se lit pas ne dit rien.
fn lire_crm118(contenu: &[u8]) -> R<Option<Vec<Mesure118>>> {
    let Some(crm) = crate::retours::lire_neores(contenu)? else { return Ok(None) };
    let mut out = Vec::new();
    for p in crm.parametres {
        let (Some(code), Some(valeur)) = (p.type_parametre, p.valeur) else { continue };
        let v = socle::grandeurs::lu::en_texte::<Effectif>(&valeur).map_err(|_| erreur(Classe::Illisible, socle::mots!("La valeur de l'effectif {} ne se lit pas dans le retour : {} n'est pas un nombre.", code, socle::fichiers::repr(&valeur))))?;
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
const QUOI_EFFECTIFS: &str = "Effectifs par année civile. A01 = effectif de sécurité sociale, celui des seuils de cotisation. Ceux que l'Urssaf calcule et renvoie en compte rendu de nature 118 s'écrivent au relevé des retours ; ceux que la compagnie dit (dit_le) pour une année sans 118, par la route effectif ; ceux que les paies reprises d'un ancien logiciel donnent (repris_le), à l'import. Un 118 remplace les deux autres, ce que la compagnie dit remplace ce que les paies reprises donnent.";

/// `config/effectifs.json` tel que le contexte le porte (`Contexte::effectifs_ecrits`) ; aucun s'il n'existe pas.
fn ecrits(ctx: &Contexte) -> R<Option<&FichierEffectifs>> {
    ctx.effectifs_ecrits().map_err(|m| m.reclasser(Classe::Illisible))
}

/// Ecrit `config/effectifs.json` s'il change : les effectifs par annee et par code. Une compagnie qui n'a pas le fichier
/// et rien a y mettre ne l'a pas davantage : il ne se cree pas vide.
fn ecrire_effectifs(racine: &Path, existant: Option<&FichierEffectifs>, annees: BTreeMap<Annee, BTreeMap<TypeDeParametreNeores, EffectifEcrit>>) -> R<()> {
    if existant.is_none() && annees.is_empty() {
        return Ok(());
    }
    let donnees = FichierEffectifs { quoi: QUOI_EFFECTIFS.to_string(), annees };
    if existant != Some(&donnees) {
        disque::ecriture::ecrire_json(&droit::contexte::EFFECTIFS.dans(racine), &donnees, 2).map_err(|m| m.reclasser(Classe::Disque))?;
    }
    Ok(())
}

/// Les effectifs qui ne viennent pas d'un 118 (`ProvenanceDeLEffectif::Urssaf`) : ceux que la compagnie a dits, et ceux que les
/// paies reprises donnent, par annee.
fn hors_118(existant: Option<&FichierEffectifs>) -> Vec<(Annee, EffectifEcrit)> {
    existant
        .into_iter()
        .flat_map(|f| f.annees.iter())
        .filter_map(|(an, c)| c.get(&TypeDeParametreNeores::EffectifMoyen).filter(|a| a.provenance() != ProvenanceDeLEffectif::Urssaf).map(|a| (*an, a.clone())))
        .collect()
}

/// Relit tous les 118 archives et reecrit `config/effectifs.json`. Pour chaque annee
/// et chaque code, le calcul le plus RECENT l'emporte ; l'effectif qu'une annee sans 118 a recu de la compagnie ou des paies
/// reprises reste.
/// Ne touche pas au fichier s'il n'y a aucun 118. Un 118 que son lecteur ne lit pas se rend et ne compte pas (les autres
/// comptent : ce qu'un 118 lisible a dit reste) ; le disque remonte. `existant` : le fichier tel qu'il est.
pub fn reconstruire_effectifs(racine: &Path, existant: Option<&FichierEffectifs>) -> R<Vec<crate::retours::PieceIllisible>> {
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
        let octets = disque::fichiers::octets(&p).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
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
            codes.insert(m.code, EffectifEcrit { valeur: m.valeur, calcule_le: m.calcule_le, source: Some(CheminRelatif::sous(racine, &p)?), dit_le: None, repris_le: None });
        }
    }
    if annees.is_empty() {
        return Ok(illisibles);
    }
    for (an, ici) in hors_118(existant) {
        annees.entry(an).or_default().entry(TypeDeParametreNeores::EffectifMoyen).or_insert(ici);
    }
    ecrire_effectifs(racine, existant, annees)?;
    Ok(illisibles)
}

/// L'EFFECTIF QUE LA COMPAGNIE DIT POUR L'ANNEE `an` (l'effectif annuel moyen de l'annee civile, L. 130-1, I, CSS ;
/// `atelier/reference/sources/code-de-la-securite-sociale/LISEZ-MOI.md`, « L'effectif au sens de la sécurité sociale ») :
/// une compagnie venue d'un autre logiciel n'a pas les 118 de ses annees passees. `Ok(false)` : un 118 de cette annee
/// est deja la, et c'est lui qui vaut ; rien n'est ecrit. `existant` : le fichier tel qu'il est.
pub fn poser_effectif(racine: &Path, existant: Option<&FichierEffectifs>, an: Annee, valeur: Effectif, le: Jour) -> R<bool> {
    let mut annees: BTreeMap<_, _> = existant.iter().flat_map(|f| f.annees.iter()).map(|(an, c)| (*an, c.clone())).collect();
    let codes = annees.entry(an).or_default();
    if codes.get(&TypeDeParametreNeores::EffectifMoyen).is_some_and(|e| e.provenance() == ProvenanceDeLEffectif::Urssaf) {
        return Ok(false);
    }
    codes.insert(TypeDeParametreNeores::EffectifMoyen, EffectifEcrit { valeur, calcule_le: None, source: None, dit_le: Some(le), repris_le: None });
    ecrire_effectifs(racine, existant, annees)?;
    Ok(true)
}

/// CE QUE LES PAIES REPRISES D'UN ANCIEN LOGICIEL DISENT DE L'EFFECTIF, a l'import (`routes::importation::ecrite`) et a
/// la premiere ouverture d'une version neuve : l'effectif de chaque annee que leurs paies donnent (`repris`,
/// `engagement::effectif_repris`), sous ce qu'un 118 ou la compagnie a ecrit, qui l'emportent. Il remplace ce qu'un import
/// d'avant avait ecrit : chaque import relit toutes les pieces du dossier ; une valeur qui ne change pas garde son jour,
/// et le fichier ne se reecrit pas. `le` : le jour de l'import.
pub fn poser_les_repris(racine: &Path, existant: Option<&FichierEffectifs>, repris: &BTreeMap<Annee, Effectif>, le: Jour) -> R<()> {
    let mut annees: BTreeMap<Annee, BTreeMap<TypeDeParametreNeores, EffectifEcrit>> = existant.iter().flat_map(|f| f.annees.iter()).map(|(an, c)| (*an, c.clone())).collect();
    let deja: BTreeMap<Annee, EffectifEcrit> = annees
        .iter()
        .filter_map(|(an, c)| c.get(&TypeDeParametreNeores::EffectifMoyen).filter(|e| e.provenance() == ProvenanceDeLEffectif::PaiesReprises).map(|e| (*an, e.clone())))
        .collect();
    for codes in annees.values_mut() {
        codes.retain(|_, e| e.provenance() != ProvenanceDeLEffectif::PaiesReprises);
    }
    annees.retain(|_, codes| !codes.is_empty());
    for (an, valeur) in repris {
        let ecrit = match deja.get(an) {
            Some(e) if e.valeur == *valeur => e.clone(),
            _ => EffectifEcrit { valeur: *valeur, calcule_le: None, source: None, dit_le: None, repris_le: Some(le) },
        };
        annees.entry(*an).or_default().entry(TypeDeParametreNeores::EffectifMoyen).or_insert(ecrit);
    }
    ecrire_effectifs(racine, existant, annees)
}
