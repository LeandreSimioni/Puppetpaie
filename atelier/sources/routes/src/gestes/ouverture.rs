//! L'ouverture du logiciel et la veille : `ouverture`, `Ouverture`, `derniere_ouverture`.
//!
//! Ce que le logiciel fait tout seul quand on l'ouvre -- interface ou ligne de commande, c'est la meme fonction -- et
//! toutes les vingt minutes ensuite : l'horloge de la compagnie fictive, les retours DSN et DPAE,
//! les taux de PAS, les signatures et les fiches, le texte de la convention (a l'ouverture seulement), les incidents et
//! les reponses de l'editeur, la sauvegarde en dernier, puis la trace `config/.ouverture.json`.
//!
//! REGLE : L'OUVERTURE N'ECHOUE JAMAIS. `ouverture` ne rend pas de `Result` : pas de reseau, pas de compte Google, pas de
//! secret pose, un coffre qui refuse de s'ouvrir -- elle le NOTE (un incident, un manque, `a_poser`) et rend la main.
//! La paie se calcule tres bien hors ligne.
//!
//! Chaque acte est celui de son module, appele tel quel --
//! `releve_retours::{ALaBoite::aller, ranger, rattacher_simulation}`,
//! `releve_signatures::{relever_signatures, relever_signatures_fictive}`,
//! `crate::fiches::relever_fiches`, `horloge::{rattraper, dernier_rattrapage}`,
//! `incidents::envoyer` et `problemes::relever_reponses` (le canal de l'editeur), `sauvegarde::{sauvegarder,
//! rien_n_a_bouge, hors_ligne}`, `crate::coffre::autorise`, `coffre::Coffre`.
//!
//! CHAQUE CLIENT RESEAU PEUT ETRE REMPLACE (`Clients`) : la boite courriel (signatures et fiches), le Drive. Un client
//! donne est utilise a la place du vrai, SANS regarder le coffre. Les retours des organismes se cherchent hors de la
//! marche de l'ouverture, par le client de la consultation de la compagnie (`route`, `RetoursAChercher`).
//! Le serveur des incidents est celui de la configuration (`incidents::configuration`), qu'un serveur local peut tenir.
//!
//! LA MISE A JOUR N'EST PAS ICI : le logiciel la cherche pour l'installation (`maj::chercher_en_fond`) et l'indicateur la
//! dit (`maj::Recherche::etat`).

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use droit::contexte::Contexte;
use envois::courriel::Courriel;
use envois::drive::Drive;
use envois::etats;
use socle::echec::R;
use socle::grandeurs::Coefficient;
use socle::paris::{ecrit, Moment};
use envois::releve_retours::{ALaBoite, CanalDesRetours, Rapporte, Releve};
use envois::suites::ADire;
use crate::guichet::{AChercher, Escalier};
use envois::releve_signatures::ReleveDite;
use crate::gestes::releve_signatures::{self, ReleveSignatures};
use crate::catalogue::{Acte, Forme, Fiche};
use crate::declaration::{charge, dit, ParSaForme, ValeurDeLaCharge};
use crate::catalogue::Route;
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::fiches::{FicheRecue, ReleveFiches};
use compagnie::sauvegarde::{self, Sauvegarde};

/// Ou ces routes se voient a l'ecran : aucun ecran ne la montre ; elle tourne seule a l'ouverture et dans la veille, et
/// « relever maintenant » du bandeau la fait tourner d'un clic (par le pont de la fenetre, `veille_maintenant`).
const ECRAN: Ecran = Ecran::SansEcran;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Ouverture,
        geste: "Ouvrir la compagnie : sauvegarder, relever retours, signatures et fiches.",
        charge: &ChargeOuverture::CHARGE,
        exemple: r#"{}"#,
        rend: "ce que chaque passage a fait (sauvegarde, retours, signatures, fiches, filet, spectacles_ranges), \
            manquants et incidents ; ne refuse jamais",
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: ECRAN,
    },
];

/// `compagnies.MARQUEUR`.
use socle::fichiers::{NomDeFichier, MARQUEUR_COPIE};
use std::path::PathBuf;
use crate::catalogue::Ecran;
use socle::fichiers::{ETAPE_DE_L_OUVERTURE, TRACE_DE_L_OUVERTURE};

// ------------------------------------------------------------------ les options et les clients

/// Les options de `ouverture(...)`.
#[derive(Debug, Clone)]
pub struct Options {
    /// Sauvegarder le dossier prive dans le Drive (en dernier).
    pub sauvegarder: bool,
    /// Relever les retours DSN et DPAE.
    pub retours: bool,
    /// Relever les signatures et les fiches.
    pub signatures: bool,
    /// Ce qui part chez l'editeur (incidents, reponses aux signalements).
    pub filet: bool,
    /// Jusqu'ou en arriere on cherche les retours au plus loin : des jours de 24 heures avant maintenant
    /// (`Moment::moins_duree`). Le releve repart de ce que le releve complet precedent a lu, s'il est plus pres
    /// (`envois::releve_retours::PlageDuReleve::Complete`).
    pub jours: Duration,
    /// Le dossier racine dans le Drive.
    pub racine_drive: String,
    /// Ne rien refaire si la derniere ouverture est plus recente (zero : toujours).
    pub pas_avant: Duration,
    /// Le passage periodique : saute la sauvegarde quand rien n'a bouge sur le disque.
    pub veille: bool,
    /// Envoyer chez l'editeur ce que le journal des incidents a note, et relever ses reponses, avant de rendre la main ;
    /// un processus `moteur route` ne peut pas attendre un fil. Mettre `false` quand l'appelant le lance lui-meme
    /// (dans son propre fil).
    pub incidents_editeur: bool,
    /// La SECONDE moitie de la veille : ne fait que la sauvegarde, et met la trace du premier appel a
    /// jour (sauvegarde, hors ligne, incidents, manque `google`) sans rien effacer de ce qu'il a ecrit. Le premier appel
    /// (`sauvegarder: false`) a releve et ecrit la trace ; l'appelant a dit « releve fait » ; celui-ci sauvegarde, en dernier.
    pub sauvegarde_seule: bool,
}

/// Les trente jours que la commande des depots liste par defaut.
pub const TRENTE_JOURS: Duration = socle::temps::jours_de_24_heures(30);

/// Les quatre-vingt-dix jours de retours qu'une ouverture releve au plus loin, des la premiere (Leandre, 19/11/2026 :
/// « il faut toujours prendre 90 jours ») : « Les retours disponibles au téléchargement ont une période de rétention de
/// 3 mois par le SI DSN » (guide de l'API DSN, § 8.2, `atelier/reference/sources/gip-mds-api-dsn/LISEZ-MOI.md`). Le
/// releve complet ne redemande ensuite que la suite (`envois::releve_retours::ReleveComplet`).
pub const QUATRE_VINGT_DIX_JOURS: Duration = envois::releve_retours::HORIZON_DU_RELEVE_COMPLET;

impl Options {
    /// L'ouverture entiere : tout se releve, se depose chez l'editeur et se sauvegarde, sur quatre-vingt-dix jours de retours au plus.
    pub fn entiere() -> Options {
        Options {
            sauvegarder: true,
            retours: true,
            signatures: true,
            filet: true,
            jours: QUATRE_VINGT_DIX_JOURS,
            racine_drive: sauvegarde::RACINE_DRIVE.to_string(),
            pas_avant: Duration::ZERO,
            veille: false,
            incidents_editeur: true,
            sauvegarde_seule: false,
        }
    }
}

/// Une duree mesuree, dans une charge : un nombre, dans l'unite que son attribut serde dit (`socle::temps::ecrit`).
impl ValeurDeLaCharge<ParSaForme> for Duration {
    const FORME: Forme = Forme::Nombre;
}

charge! {
    /// LA CHARGE DE LA ROUTE `ouverture` : chaque option dite, ou absente. Les interrupteurs disent `false` pour ne pas
    /// faire (sauvegarder, retours, signatures, filet, incidents_editeur) et `true` pour faire autrement (veille,
    /// sauvegarde_seule) ; `jours` (en jours), `pas_avant` (en minutes) et `racine_drive` remplacent ce que fait un passage
    /// ordinaire (`Options::entiere`).
    #[derive(Debug, Default, Serialize)]
    pub struct ChargeOuverture {
        #[serde(skip_serializing_if = "Option::is_none")]
        pub sauvegarder: Option<bool> = dit("Sauvegarder", "faux : ne pas sauvegarder dans le Drive"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub retours: Option<bool> = dit("Relever les retours", "faux : ne pas relever les retours des organismes"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub signatures: Option<bool> = dit("Relever les signatures", "faux : ne pas relever les signatures"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub filet: Option<bool> = dit("Envoyer à l'éditeur", "faux : rien ne part chez l'éditeur (incidents, réponses aux signalements)"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub veille: Option<bool> = dit("Un tour de veille", "vrai : un tour de veille"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub incidents_editeur: Option<bool> = dit("Incidents à l'éditeur", "faux : ne pas envoyer chez l'éditeur les incidents notés, ni relever ses réponses"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub sauvegarde_seule: Option<bool> = dit("Sauvegarde seule", "vrai : seulement la sauvegarde, après un premier passage qui a relevé sans elle"),
        #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::temps::ecrit::jours_opt")]
        pub jours: Option<Duration> = dit("Jours de retours", "jusqu'où chercher les retours, en jours avant maintenant ; 90 sinon"),
        #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::temps::ecrit::minutes_opt")]
        pub pas_avant: Option<Duration> = dit("Pas avant", "en minutes : rien ne se refait si la dernière ouverture est plus récente ; zéro sinon"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub racine_drive: Option<String> = dit("Dossier du Drive", "le dossier racine de la sauvegarde dans le Drive"),
    }
}

impl Options {
    /// Les options d'une charge de route : un passage ordinaire, et ce que la charge dit autrement.
    pub(crate) fn de_la_charge(c: ChargeOuverture) -> Options {
        let mut o = Options::entiere();
        o.sauvegarder = c.sauvegarder != Some(false);
        o.retours = c.retours != Some(false);
        o.signatures = c.signatures != Some(false);
        o.filet = c.filet != Some(false);
        o.incidents_editeur = c.incidents_editeur != Some(false);
        o.veille = c.veille == Some(true);
        o.sauvegarde_seule = c.sauvegarde_seule == Some(true);
        if let Some(j) = c.jours {
            o.jours = j;
        }
        if let Some(p) = c.pas_avant {
            o.pas_avant = p;
        }
        if let Some(r) = c.racine_drive {
            o.racine_drive = r;
        }
        o
    }
}

/// Les clients reseau que l'appelant peut donner a la place des vrais (la preuve : un faux, ou un serveur local). `None` :
/// le vrai, construit ici. Un client donne n'est jamais confronte au coffre.
#[derive(Default)]
pub struct Clients<'a> {
    /// La boite courriel, pour les signatures ET les fiches.
    pub courriel: Option<&'a mut (dyn Courriel + 'a)>,
    /// Le Drive.
    pub drive: Option<&'a mut (dyn Drive + 'a)>,
}

// ------------------------------------------------------------------ ce que l'ouverture rend

/// `Ouverture` : le compte rendu d'un passage.
pub struct Ouverture {
    /// L'heure du passage, a la minute.
    pub quand: Moment,
    pub sauvegarde: Option<Sauvegarde>,
    /// Les retours DSN (dans une compagnie fictive : un releve vide qui ne porte que `rattaches`).
    pub releve: Option<Releve>,
    pub releve_dpae: Option<Releve>,
    pub signatures: Option<ReleveSignatures>,
    pub fiches: Option<ReleveFiches>,
    pub incidents: Vec<String>,
    pub manquants: Vec<String>,
    /// Ce qui manque au coffre, nomme : `google`, `net-entreprises`, `urssaf`.
    pub a_poser: Vec<String>,
    /// Les phrases de ces manques, a ne pas redire dans la trace (`a_poser` les dit).
    pub phrases_coffre: Vec<String>,
    /// Ce que l'horloge de la compagnie fictive a joue aujourd'hui, en phrases.
    pub horloge: Vec<String>,
    /// Les spectacles que le temps a ranges dans les archives (`fiches::ranger_les_spectacles_endormis`), en une phrase.
    pub spectacles_ranges: Vec<String>,
    /// La duree de l'ouverture.
    pub duree: Duration,
    /// Le reseau manquait : dit une fois, pas par erreur.
    pub hors_ligne: bool,
    /// Ce qui n'a pas repondu, une phrase par service (l'erreur telle qu'elle est venue) : le reseau manquait pour CELA,
    /// pas forcement pour tout -- la releve a pu passer quand le Drive ne repondait pas.
    pub injoignables: Vec<String>,
    /// `pas_avant` a retenu ce passage (la derniere ouverture est trop recente) : rien n'a ete fait, la trace n'est pas
    /// reecrite.
    pub retenue: bool,
    /// Les etapes finies de ce passage, dans l'ordre, et la duree de chacune (`dire_l_etape`).
    pub etapes: Vec<EtapeMesuree>,
    /// La version du logiciel qui a rouvert le livre de la compagnie, telle que la trace la note (`Trace::version`).
    pub version: Option<compagnie::maj::VersionDuLogiciel>,
    /// DES ENGAGEMENTS REECRITS PAR CE PASSAGE : un numero d'engagement donne (`numeroter_les_engagements`), ou le livre
    /// rouvert apres une mise a jour (`rouvrir_le_livre`) ; un mois deja lu a pu changer.
    pub engagements_reecrits: bool,
    /// L'etape en cours : ce qu'elle dit, et quand elle est entree dans la marche.
    en_cours: Option<(String, std::time::Instant)>,
}

impl Ouverture {
    /// Le compte rendu d'un passage qui commence maintenant, rien encore de fait.
    fn commence() -> Ouverture {
        Ouverture {
            quand: socle::temps::secondes().a_la_minute(),
            sauvegarde: None,
            releve: None,
            releve_dpae: None,
            signatures: None,
            fiches: None,
            incidents: Vec::new(),
            manquants: Vec::new(),
            a_poser: Vec::new(),
            phrases_coffre: Vec::new(),
            horloge: Vec::new(),
            spectacles_ranges: Vec::new(),
            duree: Duration::ZERO,
            hors_ligne: false,
            injoignables: Vec::new(),
            retenue: false,
            engagements_reecrits: false,
            etapes: Vec::new(),
            version: None,
            en_cours: None,
        }
    }

    /// CE QUE LA PREPARATION A DIT (`preparer`), repris en tete de ce passage.
    fn reprendre(&mut self, p: Ouverture) {
        self.incidents.splice(0..0, p.incidents);
        self.spectacles_ranges = p.spectacles_ranges;
        self.engagements_reecrits = self.engagements_reecrits || p.engagements_reecrits;
        self.version = p.version;
    }

    /// Finit l'etape en cours, s'il y en a une : sa duree s'ajoute aux etapes du passage.
    fn finir_l_etape(&mut self) {
        if let Some((etape, debut)) = self.en_cours.take() {
            self.etapes.push(EtapeMesuree { etape, secondes: socle::temps::duree(debut) });
        }
    }

    /// `Ouverture.tout_va_bien`.
    pub(crate) fn tout_va_bien(&self) -> bool {
        self.incidents.is_empty() && self.manquants.is_empty()
    }

    /// Ce qu'une releve a a dire : ses incidents avec les incidents, ce qu'elle laisse a faire avec ce qui manque.
    fn dire(&mut self, dit: envois::suites::ADire) {
        self.incidents.extend(dit.incidents);
        self.manquants.extend(dit.a_faire);
        self.manquants.extend(dit.conduites);
    }

    /// Un secret absent -- la phrase du terminal, gardee pour ne pas la redire dans la fenetre.
    fn manque_coffre(&mut self, phrase: &str) {
        self.manquants.push(phrase.to_string());
        self.phrases_coffre.push(phrase.to_string());
    }

    /// `ReleveRetours.resume`.
    fn resume_retours(releve: &Releve) -> String {
        if releve.trouves.is_empty() {
            return "Aucun retour sur la période.".to_string();
        }
        format!("{} retour(s), dont {} nouveau(x), {} archive(s).", releve.trouves.len(), releve.nouveaux.len(), releve.archives.len())
    }

    /// Ce que la page et `moteur route` lisent du passage, avec le detail des fichiers deposes et des retours archives :
    /// la phrase du passage, et une ligne par chose faite ou trouvee (ce que l'horloge a joue, ce qui manque, les
    /// incidents).
    pub fn dite(self) -> R<OuvertureDite> {
        let retours_resume = self.releve.as_ref().map(Ouverture::resume_retours);
        let phrase = match &retours_resume {
            Some(r) => socle::phrase!("Ouverture du {} : {}", ecrit::francaise::texte(self.quand), r),
            None => socle::phrase!("Ouverture du {}.", ecrit::francaise::texte(self.quand)),
        };
        let phrases: Vec<String> = self.horloge.iter().chain(&self.spectacles_ranges).chain(&self.manquants).chain(&self.incidents).cloned().collect();
        let sauvegarde = self.sauvegarde.as_ref().map(|s| SauvegardeDite {
            resume: s.resume(),
            deposes: s.deposes.iter().map(|f| f.relatif.clone()).collect(),
            identiques: s.identiques,
            octets: s.octets_deposes,
            deposes_detail: s.deposes.iter().map(|f| FichierDepose { relatif: f.relatif.clone(), etat: f.etat.texte(), octets: f.octets }).collect(),
            exclus: s.exclus,
            hors_ligne: s.hors_ligne,
            souci: s.persistant.clone(),
        });
        let retours = self
            .releve
            .as_ref()
            .map(|r| -> R<RetoursDits> {
                Ok(RetoursDits {
                    resume: Ouverture::resume_retours(r),
                    trouves: r.trouves.len(),
                    nouveaux: r.nouveaux.len(),
                    archives: r.archives.iter().map(|a| a.chemin.clone()).collect(),
                    archives_detail: r
                        .archives
                        .iter()
                        .map(|a| -> R<RetourArchiveDit> {
                            Ok(RetourArchiveDit {
                                chemin: a.chemin.clone(),
                                fichier: a.chemin.file_name().map(|n| NomDeFichier::lire(&n.to_string_lossy())).transpose()?,
                                nature_retour: a.retour.nature_retour,
                                libelle: a.retour.nature_retour.libelle_dit(),
                            })
                        })
                        .collect::<R<_>>()?,
                    rattaches: r.rattaches,
                })
            })
            .transpose()?;
        let retours_dpae = self.releve_dpae.as_ref().map(|r| RetoursDpaeDits {
            resume: Ouverture::resume_retours(r),
            trouves: r.trouves.len(),
            nouveaux: r.nouveaux.len(),
            archives: r.archives.iter().map(|a| a.chemin.clone()).collect(),
            rattaches: r.rattaches,
        });
        let fiches = self.fiches.as_ref().map(|f| FichesDites { resume: f.resume(), attendues: f.attendues, recues: f.recues.clone(), incidents: f.incidents.clone() });
        let tout_va_bien = self.tout_va_bien();
        Ok(OuvertureDite {
            phrase,
            quand: self.quand,
            secondes: self.duree,
            sauvegarde,
            retours,
            signatures: self.signatures.map(ReleveSignatures::dite),
            incidents: self.incidents,
            manquants: self.manquants,
            retours_dpae,
            fiches,
            a_poser: self.a_poser,
            horloge: self.horloge,
            spectacles_ranges: self.spectacles_ranges,
            hors_ligne: self.hors_ligne,
            injoignables: self.injoignables,
            tout_va_bien,
            retenue: self.retenue,
            phrases,
        })
    }
}

/// CE QUE REND LA ROUTE `ouverture` (`Ouverture::dite`) : la phrase du passage, ce que chaque releve a fait, et ses lignes
/// (`phrases`).
#[derive(Debug, Serialize)]
pub struct OuvertureDite {
    pub phrase: Phrase,
    #[serde(with = "socle::paris::ecrit::francaise")]
    pub quand: Moment,
    #[serde(with = "socle::temps::ecrit::secondes_au_dixieme")]
    pub secondes: Duration,
    pub sauvegarde: Option<SauvegardeDite>,
    pub retours: Option<RetoursDits>,
    pub signatures: Option<ReleveDite>,
    pub incidents: Vec<String>,
    pub manquants: Vec<String>,
    pub retours_dpae: Option<RetoursDpaeDits>,
    pub fiches: Option<FichesDites>,
    pub a_poser: Vec<String>,
    pub horloge: Vec<String>,
    /// Les spectacles que le temps a ranges dans les archives, en une phrase ; vide sinon.
    pub spectacles_ranges: Vec<String>,
    pub hors_ligne: bool,
    pub injoignables: Vec<String>,
    pub tout_va_bien: bool,
    /// `pas_avant` a retenu ce passage : rien n'a ete fait.
    pub retenue: bool,
    pub phrases: Vec<String>,
}

impl Dite for OuvertureDite {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// La sauvegarde d'un passage : sa ligne, ce qui est parti, ce qui reste en souci (`sauvegarde::souci`).
#[derive(Debug, Serialize)]
pub struct SauvegardeDite {
    pub resume: String,
    pub deposes: Vec<socle::fichiers::CheminRelatif>,
    pub identiques: usize,
    pub octets: socle::grandeurs::Octets,
    pub deposes_detail: Vec<FichierDepose>,
    pub exclus: usize,
    pub hors_ligne: bool,
    pub souci: Option<String>,
}

/// Un fichier parti au Drive : son chemin dans le dossier de la compagnie, neuf ou modifie, son poids.
#[derive(Debug, Serialize)]
pub struct FichierDepose {
    pub relatif: socle::fichiers::CheminRelatif,
    pub etat: &'static str,
    pub octets: socle::grandeurs::Octets,
}

/// Les retours DSN d'un passage : sa ligne, combien, ce qui s'est archive et rattache.
#[derive(Debug, Serialize)]
pub struct RetoursDits {
    pub resume: String,
    pub trouves: usize,
    pub nouveaux: usize,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub archives: Vec<PathBuf>,
    pub archives_detail: Vec<RetourArchiveDit>,
    pub rattaches: usize,
}

/// Un retour archive : ou, sa nature et son libelle.
#[derive(Debug, Serialize)]
pub struct RetourArchiveDit {
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub chemin: PathBuf,
    pub fichier: Option<NomDeFichier>,
    #[serde(rename = "nature")]
    pub nature_retour: envois::retours::NatureDuRetour,
    pub libelle: String,
}

/// Les retours DPAE d'un passage.
#[derive(Debug, Serialize)]
pub struct RetoursDpaeDits {
    pub resume: String,
    pub trouves: usize,
    pub nouveaux: usize,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub archives: Vec<PathBuf>,
    pub rattaches: usize,
}

/// Les fiches de salarie revenues a un passage.
#[derive(Debug, Serialize)]
pub struct FichesDites {
    pub resume: String,
    pub attendues: usize,
    pub recues: Vec<FicheRecue>,
    pub incidents: Vec<String>,
}

// ------------------------------------------------------------------ la route

/// La route `ouverture` (`ChargeOuverture` -> `OuvertureDite`). **Hors d'une compagnie fictive, elle va au reseau.** Elle
/// ne refuse que sa charge mal formee et un disque qui n'ecrit pas sa trace ou n'efface pas son etape : une panne, et une
/// etape qui ne s'ecrit pas pendant l'aller, sont des phrases de `incidents`. ELLE PREPARE D'ABORD LA COMPAGNIE, en une
/// marche (`preparer`), PUIS SE FAIT EN DEUX TEMPS (`Escalier::par_la_boite`, `RetoursAChercher`) ; la seconde marche
/// redecide tout. Sa duree compte le geste entier ; l'etape montree s'efface quoi qu'il arrive.
pub(crate) fn route(escalier: &Escalier, charge: &Charge) -> R<Rendu> {
    let opt = Options::de_la_charge(charge.lire()?);
    let debut = std::time::Instant::now();
    let preparee = escalier.marche(|ctx| preparer(ctx, &opt))?;
    let fait = escalier.par_la_boite(
        |ctx| Ok(((), les_retours_a_chercher(ctx, &opt, &decider(ctx, &opt)?))),
        |ctx, (), ranges| {
            // Une etape qui ne s'est pas ecrite pendant l'aller ne ferme pas l'ouverture : ce qui est revenu se range, et
            // elle se dit en incident.
            let (ranges, etape) = match ranges {
                Some(RetoursDesCanaux { canaux, etape }) => (Some(RetoursDesCanaux { canaux, etape: Ok(()) }), etape),
                None => (None, Ok(())),
            };
            let fait = ouverture(ctx, &opt, Clients::default(), preparee, ranges, debut).map(|mut o| {
                if let Err(e) = etape {
                    o.incidents.push(format!("Étape de l'ouverture : {}", nomme(&ctx.racine, &e)));
                }
                o
            });
            let efface = disque::fichiers::effacer(&chemin_etape(&ctx.racine));
            fait.and_then(|fait| efface.map(|()| fait))
        },
    )?;
    en_json(fait.dite()?)
}

// ------------------------------------------------------------------ les retours a aller chercher

/// L'etape de l'aller a la boite de chaque canal (`RetoursAChercher::aller`).
const ETAPE_DSN: &str = "net-entreprises : retours des DSN…";
const ETAPE_DPAE: &str = "Urssaf : retours des DPAE…";

/// LES CANAUX OU L'OUVERTURE VA CHERCHER DES RETOURS : celui des DSN, et celui des DPAE s'il en est ; ou celui des DPAE
/// seul. Jamais aucun.
pub(crate) enum LesCanaux<T> {
    Dsn(T, Option<T>),
    Dpae(T),
}

impl<T> LesCanaux<T> {
    /// Les canaux de `dsn` et `dpae` qui sont la ; aucun, rien.
    fn de(dsn: Option<T>, dpae: Option<T>) -> Option<LesCanaux<T>> {
        match dsn {
            Some(dsn) => Some(LesCanaux::Dsn(dsn, dpae)),
            None => dpae.map(LesCanaux::Dpae),
        }
    }

    /// `f` sur chaque canal, celui des DSN d'abord, avec l'etape qui le dit.
    fn chacun<U>(self, mut f: impl FnMut(&str, T) -> U) -> LesCanaux<U> {
        match self {
            LesCanaux::Dsn(dsn, dpae) => {
                let dsn = f(ETAPE_DSN, dsn);
                LesCanaux::Dsn(dsn, dpae.map(|t| f(ETAPE_DPAE, t)))
            }
            LesCanaux::Dpae(dpae) => LesCanaux::Dpae(f(ETAPE_DPAE, dpae)),
        }
    }
}

/// LES RETOURS QUE L'OUVERTURE VA CHERCHER (`les_retours_a_chercher`) : la boite de chaque canal, ou ce qui a empeche de
/// la lire ; `racine` : la compagnie, ou l'aller ecrit son etape.
struct RetoursAChercher {
    racine: PathBuf,
    boites: LesCanaux<R<ALaBoite>>,
}

/// LES RETOURS DE CHAQUE CANAL, rapportes puis ranges (`RetoursAChercher`) ; l'etape de l'aller, ecrite puis effacee, ou
/// ce qui l'en a empeche.
pub(crate) struct RetoursDesCanaux<T> { canaux: LesCanaux<T>, etape: R<()> }

impl AChercher for RetoursAChercher {
    type Rapporte = RetoursDesCanaux<R<Rapporte>>;
    type Range = RetoursDesCanaux<R<(Releve, ADire)>>;

    /// ALLER AUX BOITES, hors de toute marche, l'une apres l'autre (`envois::releve_retours::ALaBoite::aller`) : rien ne
    /// s'ecrit, sauf l'etape de chaque aller, que la veille lit pendant qu'il se fait (une marche qui n'ouvre rien
    /// d'autre), et qui s'efface au retour. Un canal dont la boite ne se lit pas n'y va pas ; une etape qui ne s'ecrit pas
    /// arrete l'aller.
    fn aller(self) -> RetoursDesCanaux<R<Rapporte>> {
        let RetoursAChercher { racine, boites } = self;
        let mut etape = Ok(());
        let canaux = boites.chacun(|dite, boite| {
            let boite = boite?;
            etape.clone()?;
            etape = crate::marche(|| redire_l_etape(&racine, dite, socle::temps::secondes().a_la_minute(), None));
            etape.clone().map(|()| boite.aller())
        });
        let efface = crate::marche(|| disque::fichiers::effacer(&chemin_etape(&racine)));
        RetoursDesCanaux { canaux, etape: etape.and(efface) }
    }

    /// RANGER CE QUI EST REVENU, chaque canal par la releve.
    fn ranger(ctx: &Contexte, rapporte: RetoursDesCanaux<R<Rapporte>>) -> RetoursDesCanaux<R<(Releve, ADire)>> {
        RetoursDesCanaux { canaux: rapporte.canaux.chacun(|_, r| crate::gestes::releve::aplatie(<R<ALaBoite> as AChercher>::ranger(ctx, r))), etape: rapporte.etape }
    }
}

/// LES RETOURS A ALLER CHERCHER, dans la premiere marche, si le passage releve les retours (`decider`) : pour chaque
/// canal ou la compagnie va (`gestes::releve::a_la_boite`) et dont l'acces est pose, sa boite (la plage du releve
/// complet), ou ce qui a empeche de la lire.
fn les_retours_a_chercher(ctx: &Contexte, opt: &Options, passage: &DecisionDuPassage) -> Option<RetoursAChercher> {
    let DecisionDuPassage::Entier { retours: true, .. } = passage else { return None };
    let production = envois::releve_retours::EnvironnementNetEntreprises::Production;
    let boite = |service: &str, canal| match crate::gestes::releve::a_la_boite(ctx, envois::releve_retours::PlageDuReleve::Complete { jusqu_a: opt.jours }, false, production, canal, None) {
        Ok(boite) => boite.and_then(|b| acces_pose(&ctx.racine, service).map(|pose| pose.then_some(b)).transpose()),
        Err(e) => Some(Err(e)),
    };
    let boites = LesCanaux::de(boite("net-entreprises", CanalDesRetours::Dsn), boite("urssaf", CanalDesRetours::Dpae))?;
    Some(RetoursAChercher { racine: ctx.racine.clone(), boites })
}

// ------------------------------------------------------------------ l'etape en cours

/// L'ETAPE EN COURS D'UN PASSAGE : qui on appelle, puis qui d'autre, la sauvegarde -- un message dans la ligne qui
/// explique ce que fait la machine. L'ouverture tourne dans un processus a part (la veille
/// appelle la route `ouverture`) : elle ecrit son etape dans `config/.ouverture-etape.json` en y entrant, l'efface en
/// finissant ; la veille de la fenetre la lit (`Veille::etape`) tant qu'un passage tourne. Le fichier ne monte pas au Drive
/// (`sauvegarde::ecarte`). Une ecriture qui echoue fait echouer le passage : le disque refuse, la suite le
/// refuserait aussi.
fn chemin_etape(racine: &Path) -> std::path::PathBuf {
    ETAPE_DE_L_OUVERTURE.dans(racine)
}

/// L'etape d'un passage en cours (`config/.ouverture-etape.json`) : ce qu'il fait, depuis quand, et la part faite
/// quand elle se compte (`progression`, de 0 a 1, comme celle de la mise a jour : `maj::EtatDeLaRecherche`) ; une etape
/// qui ne se compte pas n'en a pas.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Etape {
    pub etape: String,
    #[serde(with = "socle::paris::ecrit::francaise")]
    depuis: Moment,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
    pub progression: Option<Coefficient>,
}

/// Entre dans l'etape `etape` : l'etape en cours finit (`Ouverture::finir_l_etape`), celle-ci s'ecrit et se mesure
/// jusqu'a la suivante, ou jusqu'a ce que le passage la finisse. Rend le moment ou elle commence.
fn dire_l_etape(ctx: &Contexte, r: &mut Ouverture, etape: &str) -> R<Moment> {
    r.finir_l_etape();
    let depuis = socle::temps::secondes().a_la_minute();
    redire_l_etape(&ctx.racine, etape, depuis, None)?;
    r.en_cours = Some((etape.to_string(), std::time::Instant::now()));
    Ok(depuis)
}

/// L'etape en cours, commencee a `depuis`, dit ce qu'elle fait maintenant (`etape`) et la part faite : la sauvegarde du
/// Drive qui avance.
fn redire_l_etape(racine: &Path, etape: &str, depuis: Moment, progression: Option<Coefficient>) -> R<()> {
    disque::ecriture::ecrire_json(&chemin_etape(racine), &Etape { etape: etape.to_string(), depuis, progression }, 1)
}

/// CE QUE DIT LA SAUVEGARDE DU DRIVE QUI AVANCE (`sauvegarde::sauvegarder`, son `avancer`) : les fichiers verifies sur
/// ceux a sauvegarder, et ceux envoyes, des qu'il y en a ; la part faite suit les verifies (aucune sans fichier a
/// sauvegarder). Un nombre se dit au pluriel des deux.
fn sauvegarde_qui_avance(verifies: usize, envoyes: usize, total: usize) -> R<(String, Option<Coefficient>)> {
    let s = |n: usize| if n >= 2 { "s" } else { "" };
    let mut dit = format!(
        "Sauvegarde du Drive : {} fichier{} vérifié{} sur {}",
        socle::texte::compte(verifies),
        s(verifies),
        s(verifies),
        socle::texte::compte(total)
    );
    if envoyes > 0 {
        dit.push_str(&format!(", {} envoyé{}", socle::texte::compte(envoyes), s(envoyes)));
    }
    let en_u32 = |n: usize| u32::try_from(n).map_err(|_| socle::refus!("{} fichiers à sauvegarder : trop pour se compter.", n));
    let progression = std::num::NonZeroU32::new(en_u32(total)?).map(|t| en_u32(verifies).map(|v| Coefficient::fraction(v, t).a_decimales(3))).transpose()?;
    Ok((dit, progression))
}

fn finir_les_etapes(ctx: &Contexte, r: &mut Ouverture) -> R<()> {
    r.finir_l_etape();
    disque::fichiers::effacer(&chemin_etape(&ctx.racine))
}

/// L'etape qu'un passage en cours a ecrite, ou `None` quand aucun n'en a ecrit.
pub fn etape_en_cours(racine: &Path) -> R<Option<Etape>> {
    let p = chemin_etape(racine);
    if !p.exists() {
        return Ok(None);
    }
    disque::forme::lire_fichier(&p, "L'étape du passage en cours ne se lit pas.").map(Some)
}

// ------------------------------------------------------------------ la trace

fn chemin_trace(ctx: &Contexte) -> std::path::PathBuf {
    TRACE_DE_L_OUVERTURE.dans(&ctx.racine)
}

/// LA TRACE DE LA DERNIERE OUVERTURE (`config/.ouverture.json`), que le bandeau de la fenetre lit : quand, combien de
/// temps, la ligne de chaque releve qui a eu lieu, ce qui n'a pas repondu, ce qui manque et ce qui est a poser. Aucun
/// secret n'y figure, par construction.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    #[serde(with = "socle::paris::ecrit::francaise")]
    pub quand: Moment,
    #[serde(with = "socle::temps::ecrit::secondes_au_dixieme")]
    pub secondes: Duration,
    /// La ligne de la sauvegarde, quand elle a eu lieu.
    pub sauvegarde: Option<String>,
    /// Ce qui persiste de la sauvegarde (`sauvegarde::souci`).
    pub sauvegarde_souci: Option<String>,
    /// La ligne des retours, quand la releve a joint net-entreprises.
    pub retours: Option<String>,
    pub hors_ligne: bool,
    pub injoignables: Vec<String>,
    pub nouveaux: usize,
    /// La ligne des signatures, quand la releve a eu lieu.
    pub signatures: Option<String>,
    /// La ligne des fiches de salarie, quand la releve a eu lieu.
    pub fiches: Option<String>,
    pub signatures_recues: Vec<SignatureNotee>,
    pub incidents: Vec<String>,
    pub manquants: Vec<String>,
    pub a_poser: Vec<String>,
    pub horloge: Vec<String>,
    /// Chaque etape du passage (`dire_l_etape`), dans l'ordre, et ce qu'elle a dure : ou le temps est passe se lit
    /// ici. Un passage qui n'est entre dans aucune etape n'en ecrit pas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub etapes: Vec<EtapeMesuree>,
    /// La version du logiciel qui a rouvert le livre de la compagnie (`engagement::etats::apres_une_mise_a_jour`), notee
    /// une fois la marche finie. Absente (une trace d'avant, ou une marche qui n'a pas fini) : le passage suivant la fait.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<compagnie::maj::VersionDuLogiciel>,
    /// Des engagements reecrits par le passage (`Ouverture::engagements_reecrits`) : la page relit le mois qu'elle montre.
    /// Absente : aucun.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub engagements_reecrits: bool,
}

/// UNE ETAPE D'UN PASSAGE ET SA DUREE, telle que la trace la note : ce que l'etape a dit (`dire_l_etape`), et le temps
/// passe de son entree a sa fin.
///
/// Étape d'une ouverture et ce qu'elle a duré : la trace de l'ouverture les porte, dans l'ordre.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EtapeMesuree {
    pub etape: String,
    #[serde(with = "socle::temps::ecrit::secondes_au_dixieme")]
    pub secondes: Duration,
}

/// Un contrat revenu signe, tel que la trace le note.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignatureNotee {
    pub nom: String,
    #[serde(with = "socle::paris::ecrit::seconde")]
    pub quand: Moment,
    pub renvoye: bool,
    pub phrase: String,
}

/// `derniere_ouverture` : la trace, ou `None` quand aucune ouverture ne l'a encore ecrite. Une trace qui ne se lit pas se
/// refuse.
pub fn derniere_ouverture(racine: &std::path::Path) -> R<Option<Trace>> {
    let p = TRACE_DE_L_OUVERTURE.dans(racine);
    if !disque::fichiers::existe_lu(&p)? {
        return Ok(None);
    }
    Ok(Some(disque::forme::lire_fichier(&p, "La trace de la dernière ouverture ne se lit pas.")?))
}

/// La trace de la derniere ouverture. Une ecriture qui echoue fait echouer le passage (`ecrire_json` cree le dossier).
fn noter_ouverture(ctx: &Contexte, r: &mut Ouverture) -> R<()> {
    let p = chemin_trace(ctx);
    // LES RETOURS DE LA COMPAGNIE, PAS CEUX DU BAC A SABLE : les retours des depots de test ne se comptent que
    // dans la copie de developpement.
    let tests: Vec<envois::retours::IdDeFlux> = if est_copie(&ctx.racine) {
        Vec::new()
    } else {
        // Un journal illisible n'empeche pas la trace (l'ouverture n'echoue jamais) : il est un incident.
        match envois::journal::lu(&ctx.racine) {
            Ok(j) => etats::flux_de_test(&j.lignes),
            Err(e) => {
                r.incidents.push(format!("Journal : {}", nomme(&ctx.racine, &e)));
                Vec::new()
            }
        }
    };
    let hors_tests = |liste: &[envois::retours::Annonce]| -> usize { liste.iter().filter(|x| !tests.iter().any(|t| x.flux.as_ref() == Some(t))).count() };
    let (trouves, nouveaux) = match &r.releve {
        Some(rel) => (hors_tests(&rel.trouves), hors_tests(&rel.nouveaux)),
        None => (0, 0),
    };
    // La ligne des retours dit ce que la releve a fait, si ELLE a joint net-entreprises -- le Drive qui ne repond pas ne
    // la tait pas ; une releve sans reseau, elle, n'a rien vu, et « aucun retour » serait faux.
    let releve_passee = r.releve.as_ref().is_some_and(|rel| !rel.plateforme_non_lue.iter().any(|i| sauvegarde::hors_ligne(i)));
    let retours = releve_passee.then(|| {
        if trouves > 0 {
            format!("{} retour(s), dont {} nouveau(x).", trouves, nouveaux)
        } else {
            "Aucun retour sur la période.".to_string()
        }
    });
    let sauvegarde_souci = souci_de_la_sauvegarde(ctx, r);
    let trace = Trace {
        quand: r.quand,
        secondes: r.duree,
        sauvegarde: r.sauvegarde.as_ref().map(Sauvegarde::resume),
        sauvegarde_souci,
        retours,
        hors_ligne: r.hors_ligne,
        injoignables: r.injoignables.clone(),
        nouveaux,
        signatures: r.signatures.as_ref().map(ReleveSignatures::resume),
        fiches: r.fiches.as_ref().map(ReleveFiches::resume),
        signatures_recues: r
            .signatures
            .iter()
            .flat_map(|s| &s.recues)
            .map(|x| SignatureNotee { nom: x.nom.clone(), quand: x.quand, renvoye: x.renvoye, phrase: format!("contrat signé par {}", x.nom) })
            .collect(),
        incidents: r.incidents.clone(),
        // Les phrases du coffre ne repartent pas : `a_poser` les dit.
        manquants: r.manquants.iter().filter(|m| !r.phrases_coffre.contains(m)).cloned().collect(),
        a_poser: r.a_poser.clone(),
        horloge: r.horloge.clone(),
        etapes: r.etapes.clone(),
        version: r.version.clone(),
        engagements_reecrits: r.engagements_reecrits,
    };
    disque::ecriture::ecrire_json(&p, &trace, 1)
}

/// Ce qui persiste de la sauvegarde (`sauvegarde::souci`) ; un index qui ne se lit pas est un incident du passage.
fn souci_de_la_sauvegarde(ctx: &Contexte, r: &mut Ouverture) -> Option<String> {
    match sauvegarde::souci(&ctx.racine) {
        Ok(s) => s,
        Err(e) => {
            r.incidents.push(format!("Sauvegarde : {}", nomme(&ctx.racine, &e.echec)));
            None
        }
    }
}

// ------------------------------------------------------------------ outils

/// UN REFUS DIT DANS LES INCIDENTS DE L'OUVERTURE : sa phrase, puis ce qu'il porte a part (`socle::echec::Lieu`) -- le
/// fichier, relatif a la compagnie `racine` quand il y est, et la donnee : une panne nomme ce qui la fait, sans quoi
/// « Un fichier de la compagnie manque. » ne dit pas lequel.
fn nomme(racine: &Path, e: &socle::echec::Echec) -> String {
    // La case a remplir qu'il porte : la case de la fiche, et celle de sa structure quand le refus la connait.
    if let Some(droit::fiche::CaseARemplir { case: Some(case), dans, .. }) = e.forme_a_part::<droit::fiche::CaseARemplir>() {
        return match dans {
            Some(d) => format!("{} (donnée « {}.{} »)", e.phrase, case, d),
            None => format!("{} (donnée « {} »)", e.phrase, case),
        };
    }
    let Some(lieu) = e.a_part.as_ref().and_then(socle::echec::APart::lieu) else { return e.phrase.clone() };
    let chemin = lieu.chemin.as_deref().map(|c| match Path::new(c).strip_prefix(racine) {
        Ok(relatif) => relatif.display().to_string(),
        Err(_) => c.to_string(),
    });
    let fichier = match (&lieu.fichier, chemin) {
        (Some(f), _) => Some(f.texte().to_string()),
        (None, c) => c,
    };
    let cle = lieu.cle.as_deref().filter(|c| !c.is_empty());
    match (fichier, cle) {
        (Some(f), Some(c)) => format!("{} (fichier {}, donnée « {} »)", e.phrase, f, c),
        (Some(f), None) => format!("{} (fichier {})", e.phrase, f),
        (None, Some(c)) => format!("{} (donnée « {} »)", e.phrase, c),
        (None, None) => e.phrase.clone(),
    }
}

/// La phrase des spectacles que le temps a ranges ; aucune s'il n'y en a pas.
fn phrase_des_spectacles_ranges(ranges: &[String]) -> Option<String> {
    let noms = ranges.iter().map(|t| format!("« {} »", t)).collect::<Vec<_>>().join(", ");
    match ranges.len() {
        0 => None,
        1 => Some(format!(concat!("Spectacle rangé dans les archives après 24 mois sans engagement : {}. Il se désarchive dans ", droit::page!(Spectacles), "."), noms)),
        _ => Some(format!(concat!("Spectacles rangés dans les archives après 24 mois sans engagement : {}. Ils se désarchivent dans ", droit::page!(Spectacles), "."), noms)),
    }
}

/// La compagnie est une copie de developpement (`MARQUEUR_COPIE`).
fn est_copie(racine: &Path) -> bool {
    racine.join(MARQUEUR_COPIE).is_file()
}

/// `pas_avant` : l'age de la derniere ouverture (le `quand` de sa trace), dit en minutes entieres (« 3 » ; une trace
/// d'apres maintenant, « -1 »), quand elle est plus recente que `pas_avant` ; `None` sinon.
fn trop_recente(precedente: &Trace, pas_avant: Duration) -> Option<String> {
    let maintenant = socle::temps::secondes();
    match maintenant.depuis(precedente.quand) {
        Some(age) => (age < pas_avant).then(|| socle::temps::ecrit::minutes_entieres_dites(age)),
        None => precedente.quand.depuis(maintenant).map(|avance| format!("-{}", socle::temps::ecrit::minutes_commencees_dites(avance))),
    }
}

/// Une seule phrase pour l'absence de reseau, pas une erreur par dossier et par organisme. Les erreurs
/// qui ne disent que « pas de reseau » sortent des incidents ; les autres (un mot de passe refuse, un coffre ferme)
/// restent, elles demandent un geste.
/// Elles ne se perdent pas pour autant : `injoignables` garde de quoi dire QUI n'a pas repondu.
fn trier_hors_ligne(r: &mut Ouverture) {
    let reseau: Vec<String> = r.incidents.iter().filter(|i| sauvegarde::hors_ligne(i)).cloned().collect();
    let drive = r.sauvegarde.as_ref().is_some_and(|s| s.hors_ligne);
    if !reseau.is_empty() || drive {
        r.hors_ligne = true;
        r.incidents.retain(|i| !sauvegarde::hors_ligne(i));
        for i in reseau.into_iter().chain(drive.then(|| "Sauvegarde dans le Drive : réseau injoignable.".to_string())) {
            if !r.injoignables.contains(&i) {
                r.injoignables.push(i);
            }
        }
    }
}

/// Termine le compte rendu : le tri, la duree, la trace.
fn clore(ctx: &Contexte, r: &mut Ouverture, debut: std::time::Instant) -> R<()> {
    finir_les_etapes(ctx, r)?;
    trier_hors_ligne(r);
    r.duree = socle::temps::duree(debut);
    noter_ouverture(ctx, r)
}

/// La seconde moitie de la veille : la trace du premier appel, mise a jour par la sauvegarde (qui est faite en dernier) sans
/// rien effacer de ce que le premier a ecrit. Le resultat est celui d'une seule ouverture : la sauvegarde, la duree totale,
/// « hors ligne » si l'un des deux l'a vu (et alors plus de ligne « retours », comme la trace d'une seule ouverture), les
/// incidents et les manques a la suite des premiers. Sans trace d'avant : la trace ordinaire de ce passage.
fn completer_la_trace(ctx: &Contexte, r: &mut Ouverture, debut: std::time::Instant, precedente: Option<Trace>) -> R<()> {
    finir_les_etapes(ctx, r)?;
    let Some(mut trace) = precedente else {
        return clore(ctx, r, debut);
    };
    trier_hors_ligne(r);
    r.duree = socle::temps::duree(debut);
    trace.sauvegarde = r.sauvegarde.as_ref().map(Sauvegarde::resume);
    trace.sauvegarde_souci = souci_de_la_sauvegarde(ctx, r);
    trace.secondes += r.duree;
    trace.hors_ligne = trace.hors_ligne || r.hors_ligne;
    // La sauvegarde qui ne passe pas ne tait plus la ligne des retours : la releve, elle, est passee.
    trace.injoignables.extend(r.injoignables.iter().cloned());
    trace.incidents.extend(r.incidents.iter().cloned());
    trace.a_poser.extend(r.a_poser.iter().cloned());
    trace.manquants.extend(r.manquants.iter().filter(|m| !r.phrases_coffre.contains(m)).cloned());
    trace.etapes.extend(r.etapes.iter().cloned());
    trace.engagements_reecrits = trace.engagements_reecrits || r.engagements_reecrits;
    disque::ecriture::ecrire_json(&chemin_trace(ctx), &trace, 1)
}

// ------------------------------------------------------------------ l'ouverture

/// `ouverture` : ce qui se fait a l'ouverture du logiciel, et toutes les N minutes ensuite. Ce qui ne repond pas (un
/// organisme, le Drive, un fichier illisible) est un incident qu'elle rend ; seul le disque qui refuse d'ecrire sa trace
/// ou son etape la fait echouer.
///
/// - `pas_avant` : ne rien refaire si la derniere ouverture a moins de N minutes. Trois fenetres ouvertes coup sur coup ne
///   relevent pas trois fois.
/// - `veille` : le passage periodique. Il saute la sauvegarde quand rien n'a bouge sur le disque -- une comparaison locale,
///   sans un octet de reseau.
/// - `clients` : les clients reseau a utiliser a la place des vrais (la preuve).
/// - `preparee` : ce que la premiere marche a prepare (`preparer`).
/// - `ranges` : les retours rapportes des boites, et ranges (`RetoursAChercher`) ; `debut` : le debut du geste.
///
/// LA COPIE DE DEVELOPPEMENT ne sauvegarde pas (elle ecrirait dans le Drive de la vraie compagnie), ne releve pas les
/// signatures d'elle-meme (la copie et l'original liraient la meme boite et renverraient chacun le contrat contresigne). Les
/// retours, eux, se relevent : ce sont ceux des depots de test qu'on y fait.
///
/// LA COMPAGNIE FICTIVE : l'horloge d'abord, les retours des depots joues, les signatures et les fiches qui repondent, le filet,
/// et rien d'autre (ni coffre, ni reseau, ni sauvegarde, ni texte de la convention ; une fictive ajoutee non plus).
///
/// L'OUVERTURE D'UNE COMPAGNIE EST UNE MARCHE, celle de qui l'appelle (la route `ouverture`, la sauvegarde de
/// `sauvegarder`), fictive ou non : l'horloge d'une compagnie fictive y joue et y depose (`horloge::rattraper`).
///
pub(crate) fn ouverture(ctx: &Contexte, opt: &Options, clients: Clients<'_>, preparee: Option<Preparee>, ranges: Option<RetoursDesCanaux<R<(Releve, ADire)>>>, debut: std::time::Instant) -> R<Ouverture> {
    let passage = decider(ctx, opt)?;
    let mut r = ouvrir(ctx, opt, clients, passage, preparee, ranges, debut)?;
    // UN FICHIER D'ENGAGEMENTS QUI NE SE LIT PAS (« Vide et illisible ») : son mois le montre et le demande, les autres se
    // lisent ; l'ouverture le dit, une fois par fichier.
    match engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues) {
        Ok(stock) => {
            r.incidents.extend(stock.fichiers_illisibles().map(|(_, e)| nomme(&ctx.racine, e)));
            r.incidents.extend(stock.abimes().map(|(m, a)| a.refus(m).phrase));
            if stock.abimes().next().is_some() {
                crate::non_lus::noter_un_engagement(ctx);
            }
            r.incidents.extend(stock.a_refaire().map(|(o, a)| format!("{} : {}", engagement::etats::qui_de(ctx, o), a.dit())));
        }
        Err(e) => r.incidents.push(format!("Engagements : {}", nomme(&ctx.racine, &e))),
    }
    Ok(r)
}

/// CE QUE LE PASSAGE FAIT, decide sur ce que sa marche lit (`decider`) : la marche qui prepare l'aller aux boites
/// (`les_retours_a_chercher`) et celle de l'ouverture (`ouvrir`) le lisent de la meme fonction.
///
/// Ce que le passage de l'ouverture fait, décidé sur ce que sa marche lit : arrêté, la sauvegarde seule, ou entier, et
/// alors la compagnie lue et ce qu'il fait), par une seule fonction que ses deux marches lisent ; les canaux où elle va
/// (celui des DSN, celui des DPAE, ou les deux, jamais aucun) ; les retours qu'elle va chercher (la boîte de chaque
/// canal dont l'accès est posé, ou ce qui a empêché de la lire) ; ce qu'elle en a rapporté, puis rangé, canal par canal
/// (et l'étape de l'aller.
enum DecisionDuPassage {
    /// Le passage s'arrete la : son compte rendu dit pourquoi.
    Arrete(Ouverture),
    /// La seconde moitie de la veille : la sauvegarde seule, sur la trace d'avant.
    SauvegardeSeule(Ouverture, Option<Trace>),
    /// Le passage entier : son compte rendu commence, la compagnie telle que la marche l'a lue (son branchement, fictive,
    /// copie de developpement), et ce qu'il fait de ce que les options demandent.
    Entier { r: Ouverture, branchement: envois::branchement::Branchement, fictive: bool, copie: bool, sauvegarder: bool, retours: bool, signatures: bool },
}

/// DECIDER DU PASSAGE (`DecisionDuPassage`), dans sa marche, sur ce qu'elle lit.
fn decider(ctx: &Contexte, opt: &Options) -> R<DecisionDuPassage> {
    let mut r = Ouverture::commence();
    // Une valeur d'une fiche a saisir de nouveau se dit (`routes::redire`), et l'ouverture se fait.
    r.manquants.extend(crate::redire::en_attente(ctx)?);
    r.manquants.extend(<droit::fiche::NomDeFiche as socle::liste::ListeFermee>::TOUTES.iter().flat_map(|n| ctx.fiches_illisibles(*n)));
    r.manquants.extend(envois::journal::lu(&ctx.racine)?.abime_dit());
    let mut sauvegarder = opt.sauvegarder;
    let mut retours = opt.retours;
    let mut signatures = opt.signatures;
    // La trace d'avant ce passage : `pas_avant` la lit, la seconde moitie de la
    // veille la complete.
    let precedente = match derniere_ouverture(&ctx.racine) {
        Ok(p) => p,
        Err(e) => {
            r.incidents.push(format!("Trace de l'ouverture : {}", nomme(&ctx.racine, &e)));
            None
        }
    };

    if opt.sauvegarde_seule {
        return Ok(DecisionDuPassage::SauvegardeSeule(r, precedente));
    }

    if let (false, Some(p)) = (opt.pas_avant.is_zero(), &precedente) {
        if let Some(minutes) = trop_recente(p, opt.pas_avant) {
            r.incidents.push(format!("Ouverture déjà faite il y a {} min : rien à refaire.", minutes));
            r.retenue = true;
            return Ok(DecisionDuPassage::Arrete(r));
        }
    }

    let copie = est_copie(&ctx.racine);
    if copie {
        sauvegarder = false;
        signatures = false;
    }
    // UNE FICTIVE AJOUTEE : rien n'en part (`demo::branchement`), donc rien n'y revient -- ni retour de DSN ou de
    // DPAE, ni contrat signe. La veille ne les releve pas, et ne demande pas les mots de passe qui serviraient a les relever :
    // le bandeau ne presente pas comme une panne ce qui est voulu. Le coffre, lui, s'y pose comme ailleurs (Configuration).
    // Un marqueur qui ne se lit pas ne dit pas si la compagnie envoie : la veille s'arrete la, et le dit.
    let (branchement, fictive) = match compagnie::demo::branchement(&ctx.racine).and_then(|b| Ok((b, compagnie::installation::est_fictive(&ctx.racine)?))) {
        Ok(x) => x,
        Err(e) => {
            r.incidents.push(nomme(&ctx.racine, &e));
            return Ok(DecisionDuPassage::Arrete(r));
        }
    };
    if branchement.refus().is_some() {
        retours = false;
        signatures = false;
    }
    // La version qui a rouvert le livre reste notee tant que la marche de ce passage ne la remplace pas.
    r.version = precedente.and_then(|p| p.version);
    Ok(DecisionDuPassage::Entier { r, branchement, fictive, copie, sauvegarder, retours, signatures })
}

/// CE QUE LA PREPARATION A FAIT (`preparer`) : ce qu'elle dit, repris par le passage (`Ouverture::reprendre`), et si
/// c'est la premiere ouverture qui suit une mise a jour.
pub(crate) struct Preparee {
    dit: Ouverture,
    mise_a_jour: bool,
}

/// LA COMPAGNIE SE PREPARE AVANT DE SE MONTRER (Leandre, 27/12/2026 : « il devrait préparer toutes les cases qui ont
/// changé avec la mise à jour […] Quitte à qu'on attende un peu avant d'arriver sur la compagnie »), dans la premiere
/// marche d'un passage entier : tout ce qui se refait sans reseau, et les affiches des mois suivis quand il s'est
/// refait. La page demande la compagnie dans une marche d'apres : elle attend derriere celle-ci, et lit du premier coup.
/// Ce qui ne se prepare pas se dit en incident, et la compagnie s'ouvre.
///
/// LES NUMEROS D'ENGAGEMENT D'ABORD (`engagement::numero_d_engagement::numeroter_les_engagements`) :
/// un engagement ecrit avant le numero, ou qui porte le meme qu'un autre, en recoit un, et sa carte a son adresse ; ce
/// que sa phrase dit (`engagement::stock::AVANT_LES_NUMEROS`) se fait la, et la trace le dit
/// (`Trace::engagements_reecrits`), meme quand la numerotation s'arrete en chemin (un fichier a pu etre ecrit).
fn preparer(ctx: &Contexte, opt: &Options) -> R<Option<Preparee>> {
    let DecisionDuPassage::Entier { r: decidee, .. } = decider(ctx, opt)? else { return Ok(None) };
    if let Some(p) = l_avance(&ctx.racine, ctx.aujourdhui) {
        return Ok(Some(p));
    }
    let mut r = Ouverture { version: decidee.version, ..Ouverture::commence() };
    match engagement::numero_d_engagement::numeroter_les_engagements(&ctx.racine, &ctx.aujourdhui) {
        Ok(n) => r.engagements_reecrits = n > 0,
        Err(e) => {
            r.engagements_reecrits = true;
            r.incidents.push(format!("Numéros d'engagement : {}", nomme(&ctx.racine, &e)));
        }
    }

    // LES SPECTACLES QUE LE TEMPS RANGE : plus de 24 mois sans engagement ni reactivation, ils s'archivent. Des engagements
    // qui ne se lisent pas ne rangent rien, et le passage le dit.
    match crate::fiches::ranger_les_spectacles_endormis(ctx) {
        Ok(ranges) => r.spectacles_ranges = phrase_des_spectacles_ranges(&ranges).into_iter().collect(),
        Err(e) => r.incidents.push(format!("Spectacles sans engagement : {}", nomme(&ctx.racine, &e))),
    }

    // UNE PAIE ECRITE QUI NE SE LIT PLUS SE REFAIT DE SA CARTE (`engagement::etats::refaire_les_pages`), a chaque ouverture.
    let refaites = envois::journal::lu(&ctx.racine).and_then(|j| engagement::etats::refaire_les_pages(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), &j.departs));
    match refaites {
        Ok(None) => {}
        Ok(Some(echecs)) => {
            r.engagements_reecrits = true;
            for e in &echecs {
                noter_le_releve_refuse(ctx, &mut r, "Paie à refaire", e);
            }
        }
        Err(e) => noter_le_releve_refuse(ctx, &mut r, "Paies à refaire", &e),
    }

    let mise_a_jour = apres_la_mise_a_jour(ctx, &mut r)?;
    // LES AFFICHES DES MOIS SUIVIS : une version neuve les rend toutes fausses, un engagement reecrit celles de son mois.
    if mise_a_jour || r.engagements_reecrits {
        crate::tenir_les_affiches(Route::Ouverture, mur::relu(ctx));
    }
    Ok(Some(Preparee { dit: r, mise_a_jour }))
}

/// Ce que le clic sur la compagnie a prepare, et le jour ou il l'a fait, que son passage n'a pas encore pris.
static D_AVANCE: std::sync::Mutex<Option<(PathBuf, socle::date::Jour, Preparee)>> = std::sync::Mutex::new(None);

/// L'avance de la compagnie `racine`, prise ; un autre jour, elle est a refaire.
fn l_avance(racine: &Path, jour: socle::date::Jour) -> Option<Preparee> {
    socle::memoire::tenu(&D_AVANCE).take_if(|(r, _, _)| r == racine).filter(|(_, j, _)| *j == jour).map(|(_, _, p)| p)
}

/// LE CLIC SUR LA COMPAGNIE LA PREPARE DEJA, pendant que la personne tape son mot de passe (Leandre, 27/12/2026 : « elle
/// ouvre et clique sur sa compagnie. Pendant ce temps-là, tout peut déjà se faire en arrière-plan ») : la meme preparation
/// (`preparer`), que le passage de l'ouverture reprend, et les messages de l'editeur, que la boite de bienvenue montre.
/// Ce qui echoue ici, le passage le refait et le dit.
pub fn preparer_d_avance(racine: &Path) {
    let pour_les_messages = racine.to_path_buf();
    crate::fil_de_routes(move || relever_les_messages(&pour_les_messages));
    let o = crate::enveloppe::Options::de_la_compagnie(racine);
    crate::fil_de_routes(move || {
        let prete = Escalier::Route { options: &o, mois: None }.marche(|ctx| {
            if let Some(p) = preparer(ctx, &Options::entiere())? {
                *socle::memoire::tenu(&D_AVANCE) = Some((ctx.racine.clone(), ctx.aujourdhui, p));
            }
            Ok(())
        });
        if let Err(e) = prete {
            compagnie::diagnostic::noter_moteur(&format!("La préparation au clic n'a pas eu lieu : {}", e.phrase));
        }
    });
}

/// La fenetre lache la compagnie `racine` (supprimee, deplacee, remplacee) : ce qu'elle avait prepare ne vaut plus.
pub fn oublier_l_avance(racine: &Path) {
    socle::memoire::tenu(&D_AVANCE).take_if(|(r, _, _)| r == racine);
}

/// LES MESSAGES DE L'EDITEUR A CE POSTE (#1002), au clic sur la compagnie et a chaque passage : `relever_messages` decide
/// seul, comme le signal de vie (ni fictive, ni copie de developpement, ni envoi coupe), sous l'identite que la compagnie a
/// deja. Un releve qui echoue ne dit rien a la compagnie, il se note au journal du moteur, et le suivant le refait.
fn relever_les_messages(racine: &Path) {
    if let Err(e) = compagnie::problemes::relever_messages(&compagnie::problemes::boite_de(racine), racine) {
        compagnie::diagnostic::noter_moteur(&format!("Messages de l'éditeur : {}", e.phrase));
    }
}

/// APRES UNE MISE A JOUR, LE LIVRE SE ROUVRE UNE FOIS (`rouvrir_le_livre`), avant que l'horloge d'une fictive ne joue :
/// une version qui manque a la trace, ou qui differe de celle du logiciel, le demande. Le salarie qui echoue n'ecrit
/// rien, se dit en incident, et laisse la version d'avant : le passage suivant le recommence ; les autres sont ecrits.
/// La version se note a la fin du passage, avec ce qu'il a dit. Rend vrai quand le livre s'est rouvert en entier apres
/// une mise a jour ; la toute premiere ouverture n'en est pas une.
fn apres_la_mise_a_jour(ctx: &Contexte, r: &mut Ouverture) -> R<bool> {
    let courante = match compagnie::maj::dossier_installe().and_then(|d| compagnie::maj::courante(&d)) {
        Ok(v) => v,
        Err(e) => {
            noter_le_releve_refuse(ctx, r, "Paies à recalculer après la mise à jour", &e);
            return Ok(false);
        }
    };
    if r.version.as_ref() == Some(&courante) {
        return Ok(false);
    }
    let mise_a_jour = r.version.is_some();
    let echecs = match rouvrir_le_livre(ctx) {
        Ok(echecs) => echecs,
        Err(e) => {
            noter_le_releve_refuse(ctx, r, "Paies à recalculer après la mise à jour", &e);
            return Ok(false);
        }
    };
    r.engagements_reecrits = true;
    if !echecs.is_empty() {
        for e in &echecs {
            noter_le_releve_refuse(ctx, r, "Paies à recalculer après la mise à jour", e);
        }
        return Ok(false);
    }
    // L'effectif que les pieces deja reprises disent s'ecrit (`importation::ecrite::poser_l_effectif_repris`) : une
    // compagnie importee avant cette lecture l'a sans rien refaire.
    if mise_a_jour {
        if let Err(e) = crate::importation::ecrite::poser_l_effectif_repris(ctx) {
            r.incidents.push(format!("Effectif des paies reprises : {}", nomme(&ctx.racine, &e)));
        }
    }
    r.version = Some(courante);
    Ok(mise_a_jour)
}

/// L'OUVERTURE DU PASSAGE DECIDE (`decider`), dans la meme marche ; `preparee` : ce que la marche d'avant a prepare
/// (`preparer`) ; `debut` : l'instant ou le passage a commence.
fn ouvrir(ctx: &Contexte, opt: &Options, mut clients: Clients<'_>, passage: DecisionDuPassage, preparee: Option<Preparee>, ranges: Option<RetoursDesCanaux<R<(Releve, ADire)>>>, debut: std::time::Instant) -> R<Ouverture> {
    let (mut r, branchement, fictive, copie, mut sauvegarder, mut retours, mut signatures) = match passage {
        // Ce qui est revenu des boites se dit, meme d'un passage qui ne releve plus.
        DecisionDuPassage::Arrete(mut r) => {
            relever_les_retours(ctx, ranges, &mut r, false);
            return Ok(r);
        }
        DecisionDuPassage::SauvegardeSeule(mut r, precedente) => {
            relever_les_retours(ctx, ranges, &mut r, false);
            return sauvegarder_seulement(ctx, opt, &mut clients, r, debut, precedente);
        }
        DecisionDuPassage::Entier { r, branchement, fictive, copie, sauvegarder, retours, signatures } => (r, branchement, fictive, copie, sauvegarder, retours, signatures),
    };
    let mise_a_jour = preparee.as_ref().is_some_and(|p| p.mise_a_jour);
    if let Some(p) = preparee {
        r.reprendre(p.dit);
    }
    // LE DOSSIER D'IMPORT SE RELIT APRES UNE MISE A JOUR, sans rien ecrire, hors de la marche (des pieces peuvent etre
    // longues a lire) : ce qui s'y lit desormais est a faire, et le bandeau le dit
    // (`importation::relecture`). Regarder n'est jamais refuse : des pieces qui ne se lisent pas ne disent rien de plus
    // ici ; une panne se dit.
    match mise_a_jour.then(|| socle::marche::dehors(|| crate::importation::relecture::a_reprendre(ctx))).transpose().map(Option::flatten) {
        Ok(Some(n)) => r.manquants.push(crate::importation::relecture::phrase(n)),
        Ok(None) => {}
        Err(e) if e.classe.is_some() && e.dit_un_manque() && e.classe != Some(socle::echec::Classe::Abime) => {}
        Err(e) => r.incidents.push(format!("Dossier d'import : {}", nomme(&ctx.racine, &e))),
    }

    // LA COMPAGNIE FICTIVE : les retours des depots joues et les signatures demandees arrivent d'ici, sans coffre ni reseau --
    // et rien ne manque au coffre, puisqu'il n'y a rien a y poser.
    if branchement.joue() {
        // L'HORLOGE D'ABORD : ce qui etait du avant aujourd'hui se joue, a sa date.
        dire_l_etape(ctx, &mut r, "Compagnie d'exemple : ce qui était à faire se fait…")?;
        let jouee = crate::horloge::rattraper(&ctx.racine, None, true).and_then(|fait| if fait.is_empty() { crate::horloge::dernier_rattrapage(&ctx.racine, None) } else { Ok(fait) });
        match jouee {
            Ok(fait) => r.horloge = fait,
            Err(e) => r.incidents.push(format!("Horloge de la compagnie fictive : {}", nomme(&ctx.racine, &e))),
        }
        if retours {
            dire_l_etape(ctx, &mut r, "Retours des dépôts joués…")?;
            let mut releve = Releve::vide();
            match crate::gestes::releve::rattacher_simulation(ctx) {
                Ok((n, dit)) => {
                    releve.rattaches = n;
                    r.dire(dit);
                }
                // L'ouverture ne doit pas tomber.
                Err(e) => r.incidents.push(format!("Retours : {}", nomme(&ctx.racine, &e))),
            }
            r.releve = Some(releve);
        }
        dire_l_etape(ctx, &mut r, "Signatures et fiches des salariés…")?;
        // Le resultat de la relève jouee n'est pas gardé.
        if let Err(e) = releve_signatures::relever_signatures_fictive(ctx) {
            r.incidents.push(format!("Signatures : {}", nomme(&ctx.racine, &e)));
        }
        match crate::fiches::relever_fiches(ctx, reborrow_courriel(&mut clients.courriel), crate::horloge::QUI_HORLOGE) {
            // Les incidents de la relève des fiches jouée ne sont pas repris.
            Ok(f) => r.fiches = Some(f),
            Err(e) => r.incidents.push(format!("Fiches salariés : {}", nomme(&ctx.racine, &e))),
        }
        r.finir_l_etape();
        retours = false;
        signatures = false;
        sauvegarder = false;
    }

    if retours || ranges.is_some() {
        relever_les_retours(ctx, ranges, &mut r, retours);
    }

    if signatures {
        dire_l_etape(ctx, &mut r, "Boîte courriel : contrats revenus signés…")?;
        // Les reponses « Je signe ». La relève ne leve pas pour un compte absent ou une permission manquante : elle le dit.
        match releve_signatures::relever_signatures(ctx, reborrow_courriel(&mut clients.courriel), None, "veille") {
            Ok(s) => {
                r.incidents.extend(s.incidents.iter().cloned());
                r.signatures = Some(s);
            }
            Err(e) => r.incidents.push(format!("Signatures : {}", nomme(&ctx.racine, &e))),
        }
        // Les fiches demandees aux salaries : la meme boite, le meme passage, la meme regle.
        dire_l_etape(ctx, &mut r, "Boîte courriel : fiches des salariés…")?;
        match crate::fiches::relever_fiches(ctx, reborrow_courriel(&mut clients.courriel), "veille") {
            Ok(f) => {
                r.incidents.extend(f.incidents.iter().cloned());
                r.fiches = Some(f);
            }
            Err(e) => r.incidents.push(format!("Fiches salariés : {}", nomme(&ctx.racine, &e))),
        }
        r.finir_l_etape();
    }

    // LES ECARTS DE CALCUL DES PAIES IMPORTEES qui ne sont pas encore comparees (`import::ecarts::noter`) : une
    // compagnie completee depuis l'import compare celles que le calcul refusait. Ils partent avec les autres incidents.
    // L'ouverture a pu ecrire (les retours ranges, les fiches relevees) : elles se comparent sur ce qu'elle a ecrit.
    if let Err(e) = mur::relu(ctx).and_then(|ecrit| import::ecarts::noter(&ecrit)) {
        r.incidents.push(format!("Écarts de calcul de l'import : {}", nomme(&ctx.racine, &e)));
    }

    // LE TAUX COLLECTIF DE L'ARRETE pour un risque « TC », au 1er janvier de l'annee en cours et, des que son bareme est
    // livre, de la suivante (`routes::atmp::inscrire_l_arrete`) : il s'inscrit dans la case, qui le montre.
    let an = ctx.aujourdhui.annee();
    for an in an.jusqu_a(an.suivante()?) {
        match crate::atmp::inscrire_l_arrete(ctx, an) {
            Ok((_, a_l_ancien)) => r.manquants.extend(a_l_ancien),
            Err(e) => r.incidents.push(format!("Taux AT/MP {} : {}", an, nomme(&ctx.racine, &e))),
        }
    }

    // LE TEXTE DE LA CONVENTION DE LA COMPAGNIE, a l'ouverture du logiciel et non a chaque tour de la veille (Leandre,
    // 02/12/2026 : « à l'ouverture du logiciel, il faut qu'il regarde s'il y a une nouvelle version de la convention ») :
    // absent du dossier ou change a l'adresse ou il est servi, il s'y pose (`convention::tenir_a_jour`). Sans convention
    // dans la fiche, rien ; sans reseau, la phrase rejoint ce qui n'a pas repondu ; rien ne se refuse. Seule une compagnie
    // du monde reel va au reseau : ni une fictive, livree ou ajoutee, ni la demo. Avant lui, le texte que le logiciel
    // envoie (la 1285 et la 3090) se pose s'il manque ou differe, pour toute compagnie, sans reseau
    // (`convention::poser_le_texte_envoye`) ; a une meme version, le texte servi est le meme.
    if !opt.veille {
        use droit::fiche::Lue as _;
        if let Some(idcc) = ctx.entreprise.idcc.dite() {
            if let Err(e) = crate::convention::poser_le_texte_envoye(&ctx.racine, idcc) {
                crate::convention::noter_le_texte_qui_ne_se_pose_pas(&ctx.racine, idcc, "envoyé", &e);
            }
        }
    }
    if !opt.veille && branchement == envois::branchement::Branchement::Monde {
        use droit::fiche::Lue as _;
        if let Some(idcc) = ctx.entreprise.idcc.dite() {
            dire_l_etape(ctx, &mut r, "Convention collective : son texte…")?;
            crate::convention::tenir_a_jour(&ctx.racine, idcc);
            r.finir_l_etape();
        }
    }

    // LA BOITE « Un probleme, une idee ? » QUE LA COMPAGNIE GARDAIT sous sa racine entre, une fois, dans celle du poste
    // (`problemes::reprendre_l_ancienne_boite`) : ce qu'elle a ecrit se lit encore apres la mise a jour.
    if let Err(e) = compagnie::problemes::reprendre_l_ancienne_boite(&ctx.racine) {
        r.incidents.push(format!("Messages à l'éditeur gardés par la compagnie : {}", nomme(&ctx.racine, &e)));
    }

    // LE DIAGNOSTIC A DISTANCE : ce que le journal des incidents a note part chez l'editeur -- pas depuis la
    // copie de developpement (ses refus sont ceux qu'on provoque pour essayer), mais depuis une compagnie fictive. Et les
    // reponses de l'editeur aux signalements de ce poste. Pas pendant les tests (`PUPPETPAIE_INCIDENTS` pose : le journal est
    // celui d'un bac a sable). C'est fait avant de rendre la main.
    let bac_a_sable = matches!(std::env::var("PUPPETPAIE_INCIDENTS"), Ok(v) if !v.is_empty());
    if opt.filet && opt.incidents_editeur && !bac_a_sable && (!copie || fictive) {
        dire_l_etape(ctx, &mut r, "Serveur de l'éditeur : incidents, messages et réponses…")?;
        // UNE MISE A JOUR QUI N'ABOUTIT PAS (hors l'absence de reseau) : l'ecran dit « Logiciel a jour », l'editeur l'apprend
        // en incident, une fois pour tout le processus par sorte d'echec et par version visee, depuis une compagnie dont
        // l'envoi est actif (`maj::noter_l_echec_pour_l_editeur`).
        if let Err(n) = compagnie::maj::noter_l_echec_pour_l_editeur(&ctx.racine) {
            compagnie::diagnostic::noter_moteur(&format!("Une mise à jour qui n'aboutit pas ne se note pas au journal des incidents : {}", n.phrase));
        }
        // Ce qui n'arrive pas chez l'editeur ne demande rien a la compagnie : le journal du moteur le note, et la veille
        // suivante reessaie. Un message de la personne garde, dans sa boite, sa ligne « en attente » et la raison
        // (`problemes::partir`).
        if let Some(e) = compagnie::incidents::envoyer(&ctx.racine).erreur {
            compagnie::diagnostic::noter_moteur(&format!("Incidents chez l'éditeur : {}", e));
        }
        // LE NOMBRE DE PAIES DE L'ANNEE PASSEE, a partir du 16 janvier, une fois : `nombre_de_paies` decide
        // seul (ni fictive, ni copie de developpement, ni demo en ligne, ni envoi coupe) et retient ce qui est parti.
        if let Some(e) = compagnie::nombre_de_paies::envoyer_si_du(ctx).erreur {
            compagnie::diagnostic::noter_moteur(&format!("Nombre de paies chez l'éditeur : {}", e));
        }
        // LE SIGNAL DE VIE DU POSTE, une fois par jour : `signal_de_vie` decide seul (ni fictive, ni copie de
        // developpement, ni envoi coupe ; la demo en ligne ne l'a pas) et retient le jour dans le processus. Il ne sert
        // qu'au compte de l'editeur : un envoi qui echoue (hors ligne) ne dit rien a la compagnie, il se note au journal
        // du moteur, et le passage suivant le refait.
        if let Some(e) = compagnie::signal_de_vie::envoyer_si_du(ctx).erreur {
            compagnie::diagnostic::noter_moteur(&format!("Signal de vie chez l'éditeur : {}", e));
        }
        // Les messages « Un probleme, une idee ? » de la boite du poste que l'envoi en fond n'a pas fait partir (serveur
        // injoignable...), et les reponses de l'editeur : la boite du poste part et releve sous son identite.
        let boite = compagnie::problemes::boite_de(&ctx.racine);
        if let Some(e) = compagnie::problemes::partir(&boite).erreur {
            compagnie::diagnostic::noter_moteur(&format!("Messages à l'éditeur : {}", e));
        }
        if let Err(e) = compagnie::problemes::relever_reponses(&boite) {
            compagnie::diagnostic::noter_moteur(&format!("Réponses de l'éditeur : {}", nomme(&ctx.racine, &e)));
        }
        relever_les_messages(&ctx.racine);
        r.finir_l_etape();
    }

    if sauvegarder {
        sauvegarder_le_dossier(ctx, opt, &mut clients, &mut r)?;
    }

    clore(ctx, &mut r, debut)?;
    Ok(r)
}

/// LE LIVRE ROUVERT APRES UNE MISE A JOUR (`apres_la_mise_a_jour`) : chaque chapitre a venir se recalcule
/// (`engagement::etats::apres_une_mise_a_jour`) ; rend le refus de chaque salarie qui a echoue.
fn rouvrir_le_livre(ctx: &Contexte) -> R<Vec<socle::echec::Echec>> {
    let variables = engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    engagement::etats::apres_une_mise_a_jour(ctx, &variables, &departs)
}

/// `sauvegarde_seule` : la seconde moitie de la veille. La copie de developpement et la compagnie fictive ne sauvegardent pas
/// (rien a faire, la trace n'est pas touchee) ; sinon la sauvegarde, en dernier, et la trace du premier appel completee.
fn sauvegarder_seulement(ctx: &Contexte, opt: &Options, clients: &mut Clients<'_>, mut r: Ouverture, debut: std::time::Instant, precedente: Option<Trace>) -> R<Ouverture> {
    let joue = match compagnie::demo::branchement(&ctx.racine) {
        Ok(b) => b.joue(),
        Err(e) => {
            r.incidents.push(nomme(&ctx.racine, &e));
            return Ok(r);
        }
    };
    if !opt.sauvegarder || est_copie(&ctx.racine) || joue {
        return Ok(r);
    }
    sauvegarder_le_dossier(ctx, opt, clients, &mut r)?;
    completer_la_trace(ctx, &mut r, debut, precedente)?;
    Ok(r)
}

/// Reprend la boite donnee sans la perdre : les signatures puis les fiches la relisent l'une apres l'autre.
fn reborrow_courriel<'b>(c: &'b mut Option<&mut dyn Courriel>) -> Option<&'b mut dyn Courriel> {
    match c {
        Some(x) => Some(&mut **x),
        None => None,
    }
}

/// L'ACCES `service` EST-IL POSE, MAINTENANT ? (`a_poser` : `net-entreprises`, `urssaf`, `google`.) Le coffre le dit sans
/// rien ouvrir (le mot de passe d'un organisme, pose ou dans l'environnement ; le jeton Google, lu) ; `Err` : le coffre ne se
/// lit pas. Le passage s'en sert pour noter ce qui manque, et le bandeau pour ne redire que ce qui manque encore
/// (`veille::acces_a_poser`) : un acces pose apres le releve disparait du bandeau tout de suite.
pub(crate) fn acces_pose(racine: &Path, service: &str) -> R<bool> {
    match service {
        "google" => Ok(crate::coffre::autorise(racine)),
        organisme => compagnie::coffre::Coffre::du_poste(racine).disponible(organisme),
    }
}

/// UN RELEVE QUI S'ARRETE (un delai depasse, une reponse coupee, un disque qui refuse), ou des paies qui ne se recalculent
/// pas (`rouvrir_le_livre`, `refaire_les_pages`) : la compagnie en lit la phrase
/// (`quoi : phrase`) ; ce qu'il porte a part part chez l'editeur par le journal des incidents, sauf une panne de passage
/// que la veille retente (`suites::noter_le_releve_arrete`), puisque l'ouverture ne refuse pas et qu'aucune route ne le
/// notera.
fn noter_le_releve_refuse(ctx: &Contexte, r: &mut Ouverture, quoi: &str, e: &socle::echec::Echec) {
    r.incidents.push(format!("{} : {}", quoi, nomme(&ctx.racine, e)));
    if let Err(n) = crate::gestes::suites::noter_le_releve_arrete(&ctx.racine, "ouverture", e) {
        r.incidents.push(format!("{} : le journal des incidents ne l'a pas noté : {}", quoi, n.phrase));
    }
}

/// Les retours DSN (net-entreprises) puis DPAE (Urssaf), ranges (`ranges`) : un secret absent est un manque, une panne
/// est un incident. Un canal dont l'acces s'est pose apres la premiere marche se releve au passage suivant. LE CANAL DPAE
/// AUSSI : une DPAE refusee en douze secondes ne reste pas « pas encore de retour » jusqu'a ce qu'on tape la commande.
/// Ce qui est revenu des boites se dit toujours ; ce qui n'est pas pose, seulement si le passage releve les retours
/// (`passage_releve`).
fn relever_les_retours(ctx: &Contexte, ranges: Option<RetoursDesCanaux<R<(Releve, ADire)>>>, r: &mut Ouverture, passage_releve: bool) {
    let (dsn, dpae) = match ranges.map(|c| c.canaux) {
        Some(LesCanaux::Dsn(dsn, dpae)) => (Some(dsn), dpae),
        Some(LesCanaux::Dpae(dpae)) => (None, Some(dpae)),
        None => (None, None),
    };
    let manque_dsn = concat!("Le mot de passe net-entreprises (DSN) n'est pas posé : les retours de DSN ne se relèvent pas seuls. Le poser dans ", droit::page!(MotsDePasse), ".");
    // Un canal qui n'a rien rapporte laisse la releve deja posee.
    if let Some(releve) = ranger_le_canal(ctx, r, dsn, passage_releve, "net-entreprises", "Retours", manque_dsn) {
        r.releve = Some(releve);
    }
    let manque_dpae = concat!("Le mot de passe Urssaf (DPAE) n'est pas posé : les retours de DPAE ne se relèvent pas seuls. Le poser dans ", droit::page!(MotsDePasse), ".");
    if let Some(releve) = ranger_le_canal(ctx, r, dpae, passage_releve, "urssaf", "Retours DPAE", manque_dpae) {
        r.releve_dpae = Some(releve);
    }
}

/// UN CANAL DES RETOURS RANGE (`relever_les_retours`) : celui de l'acces `service`, qui se dit `quoi` ; `manque` : la
/// phrase d'un acces qui n'est pas pose. Rend la releve rangee.
fn ranger_le_canal(ctx: &Contexte, r: &mut Ouverture, range: Option<R<(Releve, ADire)>>, passage_releve: bool, service: &str, quoi: &str, manque: &str) -> Option<Releve> {
    match range {
        Some(Ok((releve, dit))) => {
            r.dire(dit);
            return Some(releve);
        }
        Some(Err(e)) => noter_le_releve_refuse(ctx, r, quoi, &e),
        None if !passage_releve => {}
        None => match acces_pose(&ctx.racine, service) {
            // Une erreur du coffre : l'ouverture ne tombe pas.
            Err(m) => r.incidents.push(format!("{} : {}", quoi, nomme(&ctx.racine, &m))),
            Ok(false) => {
                r.a_poser.push(service.to_string());
                r.manque_coffre(manque);
            }
            Ok(true) => {}
        },
    }
    None
}

/// La sauvegarde, en dernier : un compte Google non lie est un manque ; rien de neuf sur le disque, en veille, est un
/// silence (aucun appel) ; une panne est un incident.
fn sauvegarder_le_dossier(ctx: &Contexte, opt: &Options, clients: &mut Clients<'_>, r: &mut Ouverture) -> R<()> {
    let pret = if clients.drive.is_some() {
        true
    } else {
        match acces_pose(&ctx.racine, "google") {
            Ok(b) => b,
            Err(e) => {
                r.incidents.push(format!("Sauvegarde : {}", nomme(&ctx.racine, &e)));
                return Ok(());
            }
        }
    };
    if !pret {
        r.a_poser.push("google".to_string());
        r.manque_coffre(
            concat!("Le compte Google n'est pas lié : la sauvegarde ne part pas. Le lier dans ", droit::page!(MotsDePasse), "."),
        );
        return Ok(());
    }
    if opt.veille {
        // Comparer ne fait que lire le disque : hors de la marche, comme la sauvegarde.
        match socle::marche::dehors(|| sauvegarde::rien_n_a_bouge(&ctx.racine, &opt.racine_drive)) {
            // rien de neuf sur le disque : on n'appelle pas
            Ok(true) => return Ok(()),
            Ok(false) => {}
            Err(e) => {
                r.incidents.push(format!("Sauvegarde : {}", nomme(&ctx.racine, &e.echec)));
                return Ok(());
            }
        }
    }
    let depuis = dire_l_etape(ctx, r, "Google Drive : sauvegarde…")?;
    let drive: Option<&mut dyn Drive> = match clients.drive.as_mut() {
        Some(d) => Some(&mut **d),
        None => None,
    };
    // LA SAUVEGARDE QUI AVANCE, dans l'etape que le bandeau relit chaque seconde : la premiere envoie tout.
    let mut avancer = |verifies: usize, envoyes: usize, total: usize| {
        let (dit, progression) = sauvegarde_qui_avance(verifies, envoyes, total)?;
        crate::marche(|| redire_l_etape(&ctx.racine, &dit, depuis, progression))
    };
    let sauvegarde = compagnie::sauvegarde::PosteSurLeDrive::de_ce_poste(&ctx.racine)
        .map_err(envois::drive::ErreurGoogle::from)
        .and_then(|p| crate::gestes::sauvegarde::sauvegarder(&ctx.racine, &opt.racine_drive, false, &p, drive, &mut avancer));
    match sauvegarde {
        // CE QUI EST REPORTE N'EST PAS UN INCIDENT : un dossier que Google a refuse une fois (un 500,
        // deja retente par le client) repart au passage suivant, en silence. Ce qui persiste se dit dans la ligne de la
        // sauvegarde (`sauvegarde::souci`, la trace `sauvegarde_souci`), pas dans les incidents du releve.
        Ok(s) => r.sauvegarde = Some(s),
        Err(e) => r.incidents.push(format!("Sauvegarde : {}", nomme(&ctx.racine, &e.echec))),
    }
    // La sauvegarde a change le Drive (la date, le volume, la main) : ce que le moteur en garde pour la session se relit.
    // Laissee en route, la compagnie est quittee : plus rien ne va au reseau pour elle.
    if !r.sauvegarde.as_ref().is_some_and(|s| s.laissee) {
        if let Err(e) = crate::drive::relire_si_garde(&ctx.racine) {
            r.incidents.push(format!("Le Drive : {}", nomme(&ctx.racine, &e)));
        }
    }
    r.finir_l_etape();
    Ok(())
}
