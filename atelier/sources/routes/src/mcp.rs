//! `puppetpaie mcp [--racine R] [--fenetre oui|non]` : LE SERVEUR D'OUTILS (le protocole MCP, en JSON-RPC sur l'entree et
//! la sortie standard). Chaque route du catalogue est un outil, qu'un agent appelle comme `moteur route` : la meme fonction
//! la sert (`service::servir_l_entree`), avec la meme reponse et les memes refus. Le serveur n'est qu'une porte de plus,
//! comme la page ou `moteur route` : il ne decide rien.
//!
//! `--fenetre oui` (le defaut) : la fenetre de PuppetPaie s'ouvre s'il le faut, et c'est elle qui tient la compagnie et
//! sert les routes ; le mot de passe du logiciel se tape dans la fenetre. `--fenetre non` : le serveur sert seul, comme
//! `moteur route` (un poste sans ecran).
//!
//! Les messages viennent du client MCP (l'application de l'agent : Claude, ChatGPT...) : un tiers, dont le protocole ajoute des cles au fil de ses versions ;
//! leurs formes se declarent reponses d'un tiers (`socle::forme::ReponseDUnTiers`). La charge d'un outil, elle, est celle
//! de sa route, que la route lit en stricte.

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use socle::echec::{Classe, R};
use socle::ligne::Argument;

use crate::catalogue::{self, Acte, Route, SchemaDeLaCharge};
use crate::enveloppe::{Charge, Options};

/// Les versions du protocole que le serveur parle, la plus recente d'abord (modelcontextprotocol.io, « Lifecycle »).
const VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

/// L'outil qui ouvre la fenetre de PuppetPaie.
const OUVRIR_LA_FENETRE: &str = "ouvrir-la-fenetre";

/// Le temps qu'on laisse a la fenetre pour s'ouvrir, et l'intervalle ou l'on regarde si elle l'est.
const ATTENTE_DE_LA_FENETRE: Duration = Duration::from_secs(30);
const REGARD: Duration = Duration::from_millis(200);

/// Ce que dit le serveur a l'agent a l'ouverture : la regle des actes reels, et ou lire le reste.
const INSTRUCTIONS: &str = "PuppetPaie, logiciel de paie du spectacle vivant. Chaque outil est une route du logiciel : la même réponse et les mêmes refus que dans la fenêtre. \
La description d'un outil est la fiche de sa route : sa charge, un exemple, ce qu'il rend, ses refus. \
Un acte réel (« engage » : dépôt, envoi, signature) part avec la clé d'un agent, posée par la personne dans le logiciel et donnée à cette application ; sans elle, le mot de passe du logiciel se tape par un humain, dans la fenêtre PuppetPaie. Ne jamais demander ni taper ce mot de passe ou cette clé. \
Un refus dit quoi corriger, et rien n'est écrit. \
Pour reprendre le fil, l'outil journal-des-gestes dit ce qui a été fait dans la compagnie depuis un jour, et par qui.";

/// UN MESSAGE DU CLIENT : une demande (avec `id`) ou une notification (sans).
#[derive(Deserialize)]
struct Message {
    jsonrpc: String,
    id: Option<IdDuMessage>,
    method: String,
    params: Option<Charge>,
}
impl socle::forme::ReponseDUnTiers for Message {}

/// L'identifiant d'une demande, que la reponse redit tel quel : un nombre ou un texte (JSON-RPC 2.0).
#[derive(Deserialize, Serialize, Clone)]
#[serde(untagged)]
enum IdDuMessage {
    Nombre(socle::forme::NombreLu),
    Texte(String),
}
impl socle::forme::ReponseDUnTiers for IdDuMessage {}

/// Ce que dit `initialize` : la version du protocole que le client parle.
#[derive(Deserialize)]
struct Initialisation {
    #[serde(rename = "protocolVersion")]
    version: String,
}
impl socle::forme::ReponseDUnTiers for Initialisation {}

/// Ce que dit `tools/call` : l'outil, et sa charge.
#[derive(Deserialize)]
struct Appel {
    name: String,
    arguments: Option<Charge>,
}
impl socle::forme::ReponseDUnTiers for Appel {}

#[derive(Serialize)]
struct Reussie<'a, T: Serialize> {
    jsonrpc: &'static str,
    id: IdDuMessage,
    result: &'a T,
}

#[derive(Serialize)]
struct Echouee {
    jsonrpc: &'static str,
    id: Option<IdDuMessage>,
    error: ErreurDuProtocole,
}

#[derive(Serialize)]
struct ErreurDuProtocole {
    code: CodeDErreur,
    message: String,
}

/// LES CODES D'ERREUR DE JSON-RPC 2.0 (« 5.1 Error object ») : des entiers negatifs, que le protocole ecrit tels quels.
#[derive(Clone, Copy)]
enum CodeDErreur {
    Illisible,
    DemandeInvalide,
    MethodeInconnue,
    ParametresInvalides,
    ErreurInterne,
}

impl Serialize for CodeDErreur {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let texte = match self {
            CodeDErreur::Illisible => "-32700",
            CodeDErreur::DemandeInvalide => "-32600",
            CodeDErreur::MethodeInconnue => "-32601",
            CodeDErreur::ParametresInvalides => "-32602",
            CodeDErreur::ErreurInterne => "-32603",
        };
        socle::forme::NombreLu::du_texte(texte).map_err(serde::ser::Error::custom)?.serialize(s)
    }
}

#[derive(Serialize)]
struct Vide {}

#[derive(Serialize)]
struct Initialise {
    #[serde(rename = "protocolVersion")]
    version: &'static str,
    capabilities: Capacites,
    #[serde(rename = "serverInfo")]
    serveur: InfoDuServeur,
    instructions: &'static str,
}

#[derive(Serialize)]
struct Capacites {
    tools: Vide,
}

#[derive(Serialize)]
struct InfoDuServeur {
    name: &'static str,
    version: String,
}

#[derive(Serialize)]
struct ListeDesOutils {
    tools: Vec<Outil>,
}

/// UN OUTIL : une route du catalogue (son nom, sa fiche en texte, sa charge en schema), et ce qu'elle fait.
#[derive(Serialize)]
struct Outil {
    name: &'static str,
    description: String,
    #[serde(rename = "inputSchema")]
    schema: SchemaDeLaCharge,
    annotations: Annotations,
}

#[derive(Serialize)]
struct Annotations {
    #[serde(rename = "readOnlyHint")]
    lit: bool,
    #[serde(rename = "destructiveHint")]
    ecrit: bool,
    #[serde(rename = "openWorldHint")]
    sort: bool,
}

impl Annotations {
    /// Ce que l'acte de la route dit d'elle : une lecture n'ecrit rien ; un brouillon n'ecrit que sa carte ; un acte reel
    /// part chez un organisme ou un salarie.
    fn de(acte: Acte) -> Annotations {
        match acte {
            Acte::Lit => Annotations { lit: true, ecrit: false, sort: false },
            Acte::Brouillon => Annotations { lit: false, ecrit: false, sort: false },
            Acte::Ecrit => Annotations { lit: false, ecrit: true, sort: false },
            Acte::Engage => Annotations { lit: false, ecrit: true, sort: true },
        }
    }
}

#[derive(Serialize)]
struct ResultatDAppel {
    content: Vec<Contenu>,
    #[serde(rename = "isError")]
    erreur: bool,
}

#[derive(Serialize)]
struct Contenu {
    #[serde(rename = "type")]
    sorte: &'static str,
    text: String,
}

impl ResultatDAppel {
    fn texte(erreur: bool, text: String) -> ResultatDAppel {
        ResultatDAppel { content: vec![Contenu { sorte: "text", text }], erreur }
    }
}

/// La demande d'une route, telle que `moteur route` la lit sur son entree standard.
#[derive(Serialize)]
struct EntreeDeLaRoute<'a> {
    route: &'a str,
    charge: &'a Charge,
}

/// LE SERVEUR : la compagnie qu'il sert, s'il passe par la fenetre, ce qui l'ouvre, et la cle d'un agent que
/// l'application de l'agent lui donne (`CLE_D_UN_AGENT`).
struct ServeurDOutils {
    options: Options,
    fenetre: bool,
    lancer: &'static dyn Fn() -> std::io::Result<()>,
    cle: Option<socle::secret::Secret>,
}

/// LA VARIABLE OU L'APPLICATION DE L'AGENT DONNE LA CLE D'UN AGENT au serveur qu'elle lance (le reglage sensible de
/// l'extension, garde dans le trousseau du poste). Elle ne vaut qu'a cette porte : `moteur route` ne la lit pas.
const CLE_D_UN_AGENT: &str = "PUPPETPAIE_CLE_AGENT";

/// `puppetpaie mcp` : lit une demande par ligne, ecrit une reponse par ligne, jusqu'a la fin de l'entree. `lancer`
/// ouvre la fenetre de PuppetPaie (le programme de la fenetre, ou `moteur interface`), sans l'attendre.
pub fn commande(args: &[Argument], lancer: &'static dyn Fn() -> std::io::Result<()>) -> ExitCode {
    // La sortie standard est le protocole : rien d'autre ne s'y ecrit.
    socle::reserver_la_sortie();
    let Some(lues) = options(args) else {
        eprintln!("usage : puppetpaie mcp [--racine R] [--fenetre oui|non]   (le serveur d'outils, sur l'entree et la sortie standard)");
        return ExitCode::from(2);
    };
    let (racine, fenetre) = match lues.and_then(|l| compagnie::installation::fixer_le_code().map(|()| l)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("{}", e.en_lignes());
            return ExitCode::FAILURE;
        }
    };
    let options = Options { racine, au_terminal: true, ..Options::sans_compagnie() };
    // La boite du mot de passe de ce processus, quand il sert seul (`--fenetre non`, ou une autre compagnie ouverte dans
    // la fenetre), comme `moteur route`.
    let canal = match compagnie::demande::canal_de_la_route(&crate::service::racine_de(&options)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e.en_lignes());
            return ExitCode::FAILURE;
        }
    };
    let _canaux = compagnie::demande::installer(canal);
    let cle = std::env::var(CLE_D_UN_AGENT).ok().filter(|v| !v.trim().is_empty()).map(socle::secret::Secret::nouveau);
    let serveur = ServeurDOutils { options, fenetre, lancer, cle };
    let mut sortie = std::io::stdout().lock();
    for ligne in std::io::stdin().lock().lines() {
        let ligne = match ligne {
            Ok(l) => l,
            Err(e) => {
                eprintln!("L'entrée standard ne se lit pas : {}.", e);
                return ExitCode::FAILURE;
            }
        };
        if ligne.trim().is_empty() {
            continue;
        }
        let Some(reponse) = serveur.repondre(&ligne) else { continue };
        if let Err(e) = writeln!(sortie, "{}", reponse).and_then(|()| sortie.flush()) {
            eprintln!("La sortie standard refuse d'écrire : {}.", e);
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// `--racine R` et `--fenetre oui|non` ; `None` : la commande est mal dite ; un chemin qui ne se lit pas refuse.
fn options(args: &[Argument]) -> Option<R<(Option<PathBuf>, bool)>> {
    let (mut racine, mut fenetre) = (None, true);
    let mut i = 0;
    while i < args.len() {
        let valeur = args.get(i + 1)?.texte();
        match args[i].texte() {
            // Un chemin relatif se lit depuis le dossier courant, une fois ici, comme a `moteur route`.
            "--racine" => match std::path::absolute(valeur) {
                Ok(r) => racine = Some(r),
                Err(e) => return Some(Err(socle::echec::du_disque(std::path::Path::new(valeur), &e))),
            },
            "--fenetre" => {
                fenetre = match valeur {
                    "oui" => true,
                    "non" => false,
                    _ => return None,
                }
            }
            _ => return None,
        }
        i += 2;
    }
    Some(Ok((racine, fenetre)))
}

impl ServeurDOutils {
    /// La reponse a la ligne `ligne`, ou rien pour une notification.
    fn repondre(&self, ligne: &str) -> Option<String> {
        let echec = |id: Option<IdDuMessage>, code: CodeDErreur, message: String| {
            Some(socle::ecriture::json_en_ligne(&Echouee { jsonrpc: "2.0", id, error: ErreurDuProtocole { code, message } }))
        };
        let m: Message = match socle::forme::lire_reponse_tiers(ligne, "Le message n'est pas une demande JSON-RPC.") {
            Ok(m) => m,
            Err(e) => return echec(None, CodeDErreur::Illisible, e.en_lignes()),
        };
        // Une notification (sans `id`) ne se repond pas : `notifications/initialized`, `notifications/cancelled`.
        let id = m.id?;
        if m.jsonrpc != "2.0" {
            return echec(Some(id), CodeDErreur::DemandeInvalide, format!("JSON-RPC « {} » : seul « 2.0 » se parle ici.", m.jsonrpc));
        }
        let params = match m.params {
            Some(p) => p,
            None => Charge::vide(),
        };
        match m.method.as_str() {
            "initialize" => {
                let voulue: Initialisation = match des_params(&params) {
                    Ok(i) => i,
                    Err(e) => return echec(Some(id), CodeDErreur::ParametresInvalides, e.en_lignes()),
                };
                // La version du client si le serveur la parle ; sinon la plus recente, et le client decide.
                let version = match VERSIONS.iter().find(|v| **v == voulue.version) {
                    Some(v) => v,
                    None => VERSIONS[0],
                };
                let logiciel = match compagnie::maj::courante(&socle::fichiers::dossier_du_code().join("..")) {
                    Ok(v) => v.texte().to_string(),
                    Err(e) => return echec(Some(id), CodeDErreur::ErreurInterne, e.en_lignes()),
                };
                reussie(&id, &Initialise {
                    version,
                    capabilities: Capacites { tools: Vide {} },
                    serveur: InfoDuServeur { name: "puppetpaie", version: logiciel },
                    instructions: INSTRUCTIONS,
                })
            }
            "ping" => reussie(&id, &Vide {}),
            "tools/list" => match outils() {
                Ok(tools) => reussie(&id, &ListeDesOutils { tools }),
                Err(e) => echec(Some(id), CodeDErreur::ErreurInterne, e.en_lignes()),
            },
            "tools/call" => match des_params::<Appel>(&params) {
                Ok(appel) => reussie(&id, &self.appeler(appel)),
                Err(e) => echec(Some(id), CodeDErreur::ParametresInvalides, e.en_lignes()),
            },
            autre => echec(Some(id), CodeDErreur::MethodeInconnue, format!("Méthode inconnue : {}.", autre)),
        }
    }

    /// L'appel d'un outil : sa route servie, et sa reponse telle que `moteur route` l'ecrit ; un refus est une erreur de
    /// l'outil, que l'agent lit.
    fn appeler(&self, appel: Appel) -> ResultatDAppel {
        if appel.name == OUVRIR_LA_FENETRE {
            return match self.assurer_la_fenetre() {
                Ok(()) => ResultatDAppel::texte(false, "La fenêtre PuppetPaie est ouverte.".into()),
                Err(e) => ResultatDAppel::texte(true, e.en_lignes()),
            };
        }
        let charge = match appel.arguments {
            Some(c) => c,
            None => Charge::vide(),
        };
        let entree = socle::ecriture::json_en_ligne(&EntreeDeLaRoute { route: &appel.name, charge: &charge });
        // LA FENETRE OUVERTE TIENT LA COMPAGNIE ET SERT LA ROUTE (`service::par_la_fenetre`) : une route de la compagnie
        // nommee, ou l'ouverture d'une compagnie, l'ouvre s'il le faut ; les autres routes de l'installation se servent
        // ici. Le nom d'une route inconnue se refuse en servant, comme a `moteur route`.
        let route = Route::lire(&appel.name);
        let par_la_fenetre = match route {
            Some(Route::CompagnieOuvrir) => true,
            Some(r) => crate::service::compagnie_nommee(&self.options) && !crate::accueil::est_de_l_installation(r) && catalogue::dans(catalogue::ROUTES, r).is_none(),
            None => false,
        };
        if self.fenetre && par_la_fenetre {
            if let Err(e) = self.assurer_la_fenetre() {
                return ResultatDAppel::texte(true, e.en_lignes());
            }
        }
        // LE FIL REMIS PROPRE APRES CHAQUE OUTIL, comme dans la fenetre (`garde_dans_la_fenetre`) : le serveur vit des
        // heures, et le mot de passe tape ne survit pas a sa route (la seance, elle, rouvre la compagnie ensuite) ; une
        // route qui tombe rend un refus et le serveur continue.
        // LA CLE D'UN AGENT, presentee pour cette route seule : les autorisations de l'application disent si elle demande d'abord a la
        // personne ; le relais vers la fenetre la porte (`service::par_la_fenetre`).
        let servir = || compagnie::preuve::avec_la_cle_d_un_agent(self.cle.clone(), || crate::service::servir_l_entree(&self.options, &entree).1);
        let reponse = match route {
            Some(r) => crate::garde_dans_la_fenetre(r, servir),
            None => {
                let reponse = servir();
                crate::remettre_le_fil();
                reponse
            }
        };
        ResultatDAppel::texte(!reponse.est_rendue(), reponse.en_json())
    }

    /// LA FENETRE DE CETTE INSTALLATION EST OUVERTE, ou s'ouvre : on la lance, puis on attend qu'elle reponde.
    fn assurer_la_fenetre(&self) -> R<()> {
        let base = compagnie::installation::base();
        let prete = || -> R<bool> {
            let Some(port) = compagnie::instance::port_de_la_page(&base, compagnie::instance::Plage::DU_POSTE)? else { return Ok(false) };
            Ok(compagnie::instance::jeton_garde(&compagnie::instance::dossier_local(&base, port))?.is_some() && socle::garde_reseau::vers_cette_machine(port, Some(REGARD)).is_ok())
        };
        if prete()? {
            return Ok(());
        }
        (self.lancer)().map_err(|e| socle::echec::erreur(Classe::Refuse, format!("La fenêtre PuppetPaie ne s'ouvre pas : {}.", e)))?;
        let debut = Instant::now();
        while debut.elapsed() < ATTENTE_DE_LA_FENETRE {
            std::thread::sleep(REGARD);
            if prete()? {
                return Ok(());
            }
        }
        Err(socle::echec::refus("La fenêtre PuppetPaie ne s'est pas ouverte : l'ouvrir à la main, puis recommencer."))
    }
}

/// Les outils : chaque route du catalogue, et l'ouverture de la fenetre.
fn outils() -> R<Vec<Outil>> {
    let mut tools: Vec<Outil> = catalogue::catalogue()
        .iter()
        .map(|f| Ok(Outil { name: f.nom(), description: f.en_texte()?, schema: f.schema()?, annotations: Annotations::de(f.acte)}))
        .collect::<R<_>>()?;
    tools.push(Outil {
        name: OUVRIR_LA_FENETRE,
        description: "Ouvrir la fenêtre de PuppetPaie sur ce poste, pour que la personne voie ce qui se fait et y tape le mot de passe du logiciel.".into(),
        schema: SchemaDeLaCharge::vide(),
        annotations: Annotations { lit: true, ecrit: false, sort: false },
    });
    Ok(tools)
}

/// Les parametres d'une demande, dans la forme que la methode declare : un message du client est celui d'un tiers, lu par
/// sa seule porte (`socle::forme::lire_reponse_tiers`).
fn des_params<T: socle::forme::ReponseDUnTiers>(params: &Charge) -> R<T> {
    socle::forme::lire_reponse_tiers(&socle::ecriture::json_en_ligne(params), "Les paramètres de la demande ne se lisent pas.")
}

/// La reponse reussie a la demande `id`.
fn reussie<T: Serialize>(id: &IdDuMessage, result: &T) -> Option<String> {
    Some(socle::ecriture::json_en_ligne(&Reussie { jsonrpc: "2.0", id: id.clone(), result }))
}
