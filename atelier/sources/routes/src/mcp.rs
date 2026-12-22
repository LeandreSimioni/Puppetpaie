//! `puppetpaie mcp` : LE SERVEUR D'OUTILS (le protocole MCP, en JSON-RPC sur l'entree et la sortie standard). L'agent
//! fait ce que fait la personne, dans la meme fenetre (Léandre, 12/12/2026 : « Tout ce qui est visible par l'agent est
//! visible par l'utilisateur. Et du coup, tout ce que fait l'agent est visible par l'utilisateur. Tout ce que fait
//! l'utilisateur est visible par l'agent. ») : il regarde l'ecran, clique sur un bouton, remplit une case. La fenetre de
//! PuppetPaie s'ouvre s'il le faut ; la page fait chaque geste comme d'un clic (`js/ecran-partage.js`) et rend l'ecran
//! en texte. Il n'y a rien d'autre : ni route a part, ni ecran a part, ni mot de passe a part.
//!
//! Les messages viennent du client MCP (l'application de l'agent : Claude, ChatGPT...) : un tiers, dont le protocole ajoute
//! des cles au fil de ses versions ; leurs formes se declarent reponses d'un tiers (`socle::forme::ReponseDUnTiers`).

use std::io::{BufRead, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use socle::echec::{Classe, R};
use socle::ligne::Argument;

use crate::enveloppe::Charge;

/// Les versions du protocole que le serveur parle, la plus recente d'abord (modelcontextprotocol.io, « Lifecycle »).
const VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

/// Le temps qu'on laisse a la fenetre pour s'ouvrir, et l'intervalle ou l'on regarde si elle l'est.
const ATTENTE_DE_LA_FENETRE: Duration = Duration::from_secs(30);
const REGARD: Duration = Duration::from_millis(200);

/// L'adresse ou la fenetre recoit un geste de l'agent sur son ecran (`moteur::interface`).
pub const ECRAN: &str = "/ecran";

/// UN GESTE DE L'AGENT QUE LA PAGE N'A PAS RENDU : la fenetre le dit au lieu d'attendre, par le code de sa reponse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GestePasFait {
    /// Aucune page ne l'a pris (la fenetre tourne, son onglet ferme) : il ne s'est pas fait ; l'agent fait revenir la
    /// fenetre devant et le refait (`ServeurDOutils::sur_l_ecran`).
    SansPage,
    /// La page qui l'a pris s'est tue (partie au milieu, ou cachee) : il s'est peut-etre fait ; l'agent regarde avant
    /// de le refaire.
    PagePartie,
}

impl GestePasFait {
    pub const fn code(self) -> u16 {
        match self {
            GestePasFait::SansPage => 409,
            GestePasFait::PagePartie => 410,
        }
    }

    /// Le geste pas fait que dit ce code de la fenetre ; un autre code n'en est pas un.
    pub fn du_code(code: u16) -> Option<GestePasFait> {
        [GestePasFait::SansPage, GestePasFait::PagePartie].into_iter().find(|g| g.code() == code)
    }

    pub const fn phrase(self) -> &'static str {
        match self {
            GestePasFait::SansPage => "Aucune page de PuppetPaie ne suit l'écran.",
            GestePasFait::PagePartie => "La page de PuppetPaie s'est tue pendant le geste (partie, ou cachée) : regarder l'écran, puis recommencer s'il le faut.",
        }
    }
}

/// Le temps qu'a la page pour prendre un geste de l'agent (une page qui se charge compris) : au-dela, aucune page ne
/// suit l'ecran.
pub const PRISE_PAR_LA_PAGE: Duration = Duration::from_secs(10);
/// Le plus long qu'une page attend un geste avant de le redemander : l'attente d'un onglet ferme ne dure pas plus.
pub const ATTENTE_D_UN_GESTE: Duration = Duration::from_secs(2);
/// La page qui fait un geste fait signe toutes les deux secondes (`js/ecran-partage.js`) ; plus longtemps sans signe (la
/// page suivante qui se charge compris), elle est partie.
pub const SILENCE_DE_LA_PAGE: Duration = Duration::from_secs(15);

/// UN GESTE DE L'AGENT SUR L'ECRAN : regarder ; cliquer sur ce que le repere `[n]` du dernier regard nomme (un bouton, un
/// lien, « Avancé ») ; remplir la case qu'il nomme (un texte, un choix de sa liste, « oui » ou « non » pour une case a
/// cocher).
///
/// L'écran partagé avec l'agent : le geste qu'il demande (regarder, cliquer sur un repère, remplir une case), celui
/// qu'une page de la fenêtre a pris et le dernier signe qu'elle y travaille, celui qu'aucune page n'a rendu (pas pris,
/// ou pris par une page qui s'est tue) ; la charge de l'outil `route` du serveur d'outils (la route, sa charge, la
/// compagnie), écrite en demande de `moteur route` ; `routes::mcp::ChargeRoute`, `routes::enveloppe::DemandeEcrite`.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "geste", rename_all = "lowercase", deny_unknown_fields)]
pub enum GesteALEcran {
    Regarder,
    Cliquer { repere: u32 },
    Remplir { repere: u32, valeur: String },
}

/// Ce que dit le serveur a l'agent a l'ouverture.
const INSTRUCTIONS: &str = "PuppetPaie, logiciel de paie du spectacle vivant. Deux façons de s'en servir, au choix. À l'écran : vous utilisez la même fenêtre que la personne, qui voit chacun de vos gestes : regardez l'écran, cliquez sur un bouton, remplissez une case, par le repère [n] que le dernier regard donne. \
Chaque geste rend l'écran qui en résulte. Une boîte ouverte couvre l'écran : seule elle se lit, jusqu'à ce qu'on la ferme. \
Par les routes : l'outil route appelle la même route que la page, avec la même réponse ; plan-des-routes en donne le catalogue, compagnies le chemin de chaque compagnie. Quand la fenêtre est ouverte sur la compagnie, la personne y voit le résultat. \
Un mot de passe ne se tape que par la personne, dans la fenêtre.";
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


/// UN OUTIL : un geste sur l'ecran, sa charge en schema JSON, et ce qu'il fait.
#[derive(Serialize)]
struct Outil {
    name: &'static str,
    description: &'static str,
    #[serde(rename = "inputSchema")]
    schema: Schema,
    annotations: Annotations,
}

/// La charge d'un outil, en schema JSON : ses champs, tous exiges.
#[derive(Serialize)]
struct Schema {
    #[serde(rename = "type")]
    sorte: &'static str,
    properties: std::collections::BTreeMap<&'static str, Propriete>,
    required: Vec<&'static str>,
    #[serde(rename = "additionalProperties")]
    d_autres_cles: bool,
}

#[derive(Serialize)]
struct Propriete {
    #[serde(rename = "type")]
    sorte: &'static str,
    description: &'static str,
}

impl Schema {
    fn de(champs: &[(&'static str, &'static str, &'static str)]) -> Schema {
        Schema {
            sorte: "object",
            properties: champs.iter().map(|(nom, sorte, description)| (*nom, Propriete { sorte, description })).collect(),
            required: champs.iter().map(|(nom, _, _)| *nom).collect(),
            d_autres_cles: false,
        }
    }

    /// La charge aux champs `champs`, dont `facultatifs` peuvent manquer.
    fn avec_des_facultatifs(champs: &[(&'static str, &'static str, &'static str)], facultatifs: &[&str]) -> Schema {
        Schema { required: champs.iter().map(|(nom, _, _)| *nom).filter(|n| !facultatifs.contains(n)).collect(), ..Schema::de(champs) }
    }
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

const REPERE: (&str, &str, &str) = ("repere", "integer", "Le repère [n] que le dernier regard donne.");

/// Les gestes de l'agent a l'ecran : regarder ne change rien ; un clic ou une case remplie fait ce qu'il fait pour la
/// personne, jusqu'a un depot ou un envoi. Et la route, sans l'ecran (Léandre, 21/12/2026 : « Soit il ouvre l'écran et il
/// montre tout, soit il montre pas l'écran et il fait tout ») : la meme que `moteur route`, servie par la fenetre quand
/// elle tient la compagnie (`service::servir_l_entree`).
fn outils() -> Vec<Outil> {
    vec![
        Outil {
            name: "regarder",
            description: "Regarder l'écran de PuppetPaie : ce qu'il dit, chaque bouton et chaque case avec son repère [n].",
            schema: Schema::de(&[]),
            annotations: Annotations { lit: true, ecrit: false, sort: false },
        },
        Outil {
            name: "cliquer",
            description: "Cliquer sur le bouton, le lien, « Avancé » ou la liste du repère [n], comme la personne : une liste cliquée s'ouvre et montre ses choix. Rend l'écran qui en résulte.",
            schema: Schema::de(&[REPERE]),
            annotations: Annotations { lit: false, ecrit: true, sort: true },
        },
        Outil {
            name: "remplir",
            description: "Remplir la case du repère [n] : un texte, un choix de sa liste, « oui » ou « non » pour une case à cocher. Rend l'écran qui en résulte.",
            schema: Schema::de(&[REPERE, ("valeur", "string", "Ce que la case reçoit.")]),
            annotations: Annotations { lit: false, ecrit: true, sort: false },
        },
        Outil {
            name: "route",
            description: "Appeler une route de PuppetPaie, la même que la page : sa réponse, ses phrases et ses refus. plan-des-routes donne le catalogue ; compagnies, le chemin de chaque compagnie, à donner en compagnie pour ses routes (sans compagnie : les routes de l'installation).",
            schema: Schema::avec_des_facultatifs(
                &[
                    ("route", "string", "Le nom de la route (plan-des-routes : le catalogue)."),
                    ("charge", "object", "Sa charge, telle que sa fiche la dit ({} : aucune)."),
                    ("compagnie", "string", "Le chemin de la compagnie, que la route compagnies rend."),
                ],
                &["compagnie"],
            ),
            annotations: Annotations { lit: false, ecrit: true, sort: true },
        },
    ]
}

/// La charge de chaque outil, qu'il lit en stricte.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChargeVide {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChargeCliquer {
    repere: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChargeRemplir {
    repere: u32,
    valeur: String,
}

/// La charge de l'outil `route` : la route, sa charge, et la compagnie (`--racine`) ; sans elle, l'installation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChargeRoute {
    route: String,
    charge: Charge,
    compagnie: Option<String>,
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


/// LE SERVEUR : ce qui ouvre la fenetre de PuppetPaie.
struct ServeurDOutils {
    lancer: &'static dyn Fn() -> std::io::Result<()>,
}

/// `puppetpaie mcp` : lit une demande par ligne, ecrit une reponse par ligne, jusqu'a la fin de l'entree. `lancer`
/// ouvre la fenetre de PuppetPaie (le programme de la fenetre, ou `moteur interface`), sans l'attendre. `--racine R` et
/// `--fenetre oui|non`, que posaient les reglages d'avant, se lisent et ne disent rien : la fenetre montre la compagnie
/// qu'elle tient.
pub fn commande(args: &[Argument], lancer: &'static dyn Fn() -> std::io::Result<()>) -> ExitCode {
    // La sortie standard est le protocole : rien d'autre ne s'y ecrit.
    socle::reserver_la_sortie();
    if !anciens_reglages(args) {
        eprintln!("usage : puppetpaie mcp   (le serveur d'outils, sur l'entree et la sortie standard)");
        return ExitCode::from(2);
    }
    if let Err(e) = compagnie::installation::fixer_le_code() {
        eprintln!("{}", e.en_lignes());
        return ExitCode::FAILURE;
    }
    let serveur = ServeurDOutils { lancer };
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

/// Les arguments sont-ils ceux des reglages d'avant (`--racine R`, `--fenetre oui|non`), ou aucun ?
fn anciens_reglages(args: &[Argument]) -> bool {
    args.chunks(2).all(|p| matches!(p, [k, _] if matches!(k.texte(), "--racine" | "--fenetre")))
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
                let logiciel = match compagnie::maj::courante(&disque::fichiers::dossier_du_code().join("..")) {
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
            "tools/list" => reussie(&id, &ListeDesOutils { tools: outils() }),
            "tools/call" => match des_params::<Appel>(&params) {
                Ok(appel) => reussie(&id, &self.appeler(appel)),
                Err(e) => echec(Some(id), CodeDErreur::ParametresInvalides, e.en_lignes()),
            },
            autre => echec(Some(id), CodeDErreur::MethodeInconnue, format!("Méthode inconnue : {}.", autre)),
        }
    }

    /// L'appel d'un outil : son geste, fait par la page de la fenetre, et l'ecran qui en resulte ; un geste mal dit est une
    /// erreur de l'outil, que l'agent lit.
    fn appeler(&self, appel: Appel) -> ResultatDAppel {
        let charge = match appel.arguments {
            Some(c) => c,
            None => Charge::vide(),
        };
        if appel.name == "route" {
            return match charge.lire::<ChargeRoute>() {
                Ok(c) => par_la_route(c),
                Err(e) => ResultatDAppel::texte(true, e.en_lignes()),
            };
        }
        let geste = match appel.name.as_str() {
            "regarder" => charge.lire::<ChargeVide>().map(|ChargeVide {}| GesteALEcran::Regarder),
            "cliquer" => charge.lire::<ChargeCliquer>().map(|c| GesteALEcran::Cliquer { repere: c.repere }),
            "remplir" => charge.lire::<ChargeRemplir>().map(|c| GesteALEcran::Remplir { repere: c.repere, valeur: c.valeur }),
            autre => Err(socle::refus!("Outil inconnu : {}. Les outils sont regarder, cliquer, remplir et route.", autre)),
        };
        match geste.and_then(|g| self.sur_l_ecran(&g)) {
            Ok(ecran) => ResultatDAppel::texte(false, ecran),
            Err(e) => ResultatDAppel::texte(true, e.en_lignes()),
        }
    }

    /// LE GESTE FAIT PAR LA PAGE DE LA FENETRE (`ECRAN`), la fenetre ouverte d'abord s'il le faut : l'ecran qui en resulte.
    fn sur_l_ecran(&self, geste: &GesteALEcran) -> R<String> {
        let (port, jeton) = self.la_fenetre()?;
        let corps = socle::ecriture::json_en_ligne(geste);
        // Depuis quand la fenetre est ramenee devant : elle a le temps de s'ouvrir pour que le geste s'y refasse.
        let mut ramenee: Option<Instant> = None;
        loop {
            let repondu = compagnie::instance::poster(port, ECRAN, &jeton, corps.as_bytes())
                .map_err(|e| socle::echec::erreur(Classe::Refuse, format!("La fenêtre PuppetPaie ne répond pas : {}.", e)))?;
            let texte = String::from_utf8(repondu.corps).map_err(|e| socle::echec::erreur(Classe::DefautDuLogiciel, format!("La fenêtre a répondu autre chose que du texte : {}.", e)))?;
            match (repondu.code, GestePasFait::du_code(repondu.code), ramenee) {
                (200, _, _) => return Ok(texte),
                // La fenetre tourne, sans page a l'ecran, et le geste ne s'est pas fait : la lancer de nouveau la fait
                // revenir devant, page comprise (`compagnie::instance::Instance::Devant`), et il se refait sur elle.
                (_, Some(GestePasFait::SansPage), None) => {
                    (self.lancer)().map_err(|e| socle::echec::erreur(Classe::Refuse, format!("La fenêtre PuppetPaie ne revient pas devant : {}.", e)))?;
                    ramenee = Some(Instant::now());
                }
                (_, Some(GestePasFait::SansPage), Some(depuis)) if depuis.elapsed() < ATTENTE_DE_LA_FENETRE => {}
                (_, Some(GestePasFait::SansPage), Some(_)) => return Err(socle::echec::refus("La fenêtre PuppetPaie est ouverte sans page à l'écran : la ramener devant, puis recommencer.")),
                // Le geste s'est peut-etre fait : il ne se refait pas sans regarder.
                (_, Some(GestePasFait::PagePartie), _) => return Err(socle::echec::refus(GestePasFait::PagePartie.phrase())),
                // Un autre code : la fenetre a refuse la demande (sa phrase le dit).
                (_, None, _) => return Err(socle::echec::erreur(Classe::DefautDuLogiciel, texte)),
            }
        }
    }

    /// LA FENETRE DE CETTE INSTALLATION, ouverte s'il le faut : son port et son jeton.
    fn la_fenetre(&self) -> R<(u16, socle::secret::Secret)> {
        let base = compagnie::installation::base();
        let ouverte = || -> R<Option<(u16, socle::secret::Secret)>> {
            let Some(port) = compagnie::instance::port_de_la_page(&base, compagnie::instance::Plage::DU_POSTE)? else { return Ok(None) };
            let Some(jeton) = compagnie::instance::jeton_garde(&compagnie::instance::dossier_local(&base, port))? else { return Ok(None) };
            Ok(disque::garde_reseau::vers_cette_machine(port, Some(REGARD)).is_ok().then_some((port, jeton)))
        };
        if let Some(f) = ouverte()? {
            return Ok(f);
        }
        (self.lancer)().map_err(|e| socle::echec::erreur(Classe::Refuse, format!("La fenêtre PuppetPaie ne s'ouvre pas : {}.", e)))?;
        let debut = Instant::now();
        while debut.elapsed() < ATTENTE_DE_LA_FENETRE {
            std::thread::sleep(REGARD);
            if let Some(f) = ouverte()? {
                return Ok(f);
            }
        }
        Err(socle::echec::refus("La fenêtre PuppetPaie ne s'est pas ouverte : l'ouvrir à la main, puis recommencer."))
    }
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

/// L'OUTIL `route` : la route servie comme par `moteur route --racine <compagnie>` (`service::servir_l_entree`) -- par la
/// fenetre quand elle tient la compagnie, et la personne y voit le resultat ; sinon ici. Sa reponse en JSON, telle que la
/// ligne de commande l'ecrit, attendue jusqu'a sa fin comme par elle (`au_terminal`) ; un refus est une erreur de l'outil, que l'agent lit.
fn par_la_route(c: ChargeRoute) -> ResultatDAppel {
    let racine = c.compagnie.map(std::path::PathBuf::from);
    let o = crate::enveloppe::Options { racine, date: None, lacher: None, au_terminal: true };
    let entree = socle::ecriture::json_en_ligne(&crate::enveloppe::DemandeEcrite { route: c.route, charge: c.charge });
    // Le mot de passe du logiciel ne se tape jamais ici : la personne le tape dans la fenetre.
    let canal = match compagnie::demande::canal_de_l_agent(&crate::service::racine_de(&o)) {
        Ok(c) => c,
        Err(e) => return ResultatDAppel::texte(true, crate::enveloppe::Reponse::refusee(crate::enveloppe::Refus::de(None, e)).en_json()),
    };
    let _canal = compagnie::demande::installer(canal);
    let (_, reponse, _) = crate::service::servir_l_entree(&o, &entree);
    ResultatDAppel::texte(!reponse.est_rendue(), reponse.en_json())
}
