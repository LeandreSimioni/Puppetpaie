//! LE FOURNISSEUR DE L'ASSISTANT (Configuration › Assistant) : le modele de langage que la compagnie branche sur sa cle
//! d'API. Ce module parle au fournisseur et a lui seul : il recoit la cle, la conversation et les outils, et rend ce que le
//! modele a dit ; les outils se servent ailleurs (`routes::assistant`), par les routes du logiciel. Trois langues, lues dans
//! `atelier/reference/sources/fournisseurs-de-modeles/` : celle d'Anthropic (Messages), celle d'OpenAI (Responses), et la
//! forme commune des autres (Chat Completions : Mistral, Google, et toute adresse qui la parle).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use socle::adresse::Url;
use socle::echec::{erreur, Classe, R};
use socle::forme::{lire_reponse_tiers, Objet, ReponseDUnTiers};
use socle::secret::Secret;

use crate::transport::{envoyer, Panne, Requete};

socle::noms_fermes! {
    /// LE FOURNISSEUR DU MODELE.
    Fournisseur, "un fournisseur" {
        Anthropic = "anthropic" : "Anthropic (Claude)",
        Google = "google" : "Google (Gemini)",
        Mistral = "mistral" : "Mistral",
        Openai = "openai" : "OpenAI (ChatGPT)",
        Autre = "autre" : "Autre",
    }
}

/// La langue d'un fournisseur.
#[derive(Clone, Copy)]
enum Langue {
    Messages,
    Responses,
    ChatCompletions,
}

impl Fournisseur {
    fn langue(self) -> Langue {
        match self {
            Fournisseur::Anthropic => Langue::Messages,
            Fournisseur::Openai => Langue::Responses,
            Fournisseur::Google | Fournisseur::Mistral | Fournisseur::Autre => Langue::ChatCompletions,
        }
    }

    /// L'adresse de son API ; aucune pour un autre fournisseur, qui la dit.
    fn adresse(self) -> Option<Url> {
        Some(match self {
            Fournisseur::Anthropic => Url::du_moteur("https://api.anthropic.com/v1"),
            Fournisseur::Openai => Url::du_moteur("https://api.openai.com/v1"),
            Fournisseur::Mistral => Url::du_moteur("https://api.mistral.ai/v1"),
            Fournisseur::Google => Url::du_moteur("https://generativelanguage.googleapis.com/v1beta/openai"),
            Fournisseur::Autre => return None,
        })
    }
}

/// OU VA UNE DEMANDE : le fournisseur, et l'adresse de son API.
#[derive(Clone, Debug)]
pub struct Chez {
    fournisseur: Fournisseur,
    adresse: Url,
}

impl Chez {
    /// Le fournisseur `fournisseur` ; un autre que ceux connus dit son `adresse` : chiffree (https), ou sur ce poste.
    pub fn de(fournisseur: Fournisseur, adresse: Option<&str>) -> R<Chez> {
        if let Some(a) = fournisseur.adresse() {
            return Ok(Chez { fournisseur, adresse: a });
        }
        let Some(dite) = adresse.map(|a| a.trim().trim_end_matches('/')).filter(|a| !a.is_empty()) else {
            return Err(socle::refus!("Donnez l'adresse de l'API de ce fournisseur."));
        };
        let lue = Url::lire(dite)?;
        let ce_poste = ["http://localhost", "http://127.0.0.1", "http://[::1]"].iter().any(|p| dite.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with([':', '/'])));
        if !dite.starts_with("https://") && !ce_poste {
            return Err(socle::refus!("L'adresse d'un fournisseur commence par https:// : la clé et ce que l'assistant lit y passent."));
        }
        Ok(Chez { fournisseur, adresse: lue })
    }

    /// Ce qui dit a qui la cle appartient : elle ne part jamais ailleurs que chez celui pour qui elle est posee.
    pub fn a_qui(&self) -> &str {
        self.adresse.texte()
    }

    fn nom(&self) -> String {
        match self.fournisseur {
            Fournisseur::Anthropic => "Anthropic".to_string(),
            Fournisseur::Google => "Google".to_string(),
            Fournisseur::Mistral => "Mistral".to_string(),
            Fournisseur::Openai => "OpenAI".to_string(),
            Fournisseur::Autre => self.adresse.texte().to_string(),
        }
    }
}

/// UN OUTIL DONNE AU MODELE : son nom, ce qu'il fait, et ses parametres.
pub struct Outil {
    pub nom: &'static str,
    pub description: &'static str,
    pub parametres: Parametres,
}

/// Les parametres d'un outil, un schema JSON (`type`, `properties`, `required`).
#[derive(Clone, Serialize)]
pub struct Parametres {
    #[serde(rename = "type")]
    sorte: &'static str,
    properties: std::collections::BTreeMap<&'static str, Parametre>,
    required: Vec<&'static str>,
}

#[derive(Clone, Serialize)]
struct Parametre {
    #[serde(rename = "type")]
    sorte: &'static str,
    description: &'static str,
}

impl Parametres {
    /// Chacun son nom, sa sorte JSON, ce qu'il dit, et s'il est obligatoire.
    pub fn de(champs: &[(&'static str, &'static str, &'static str, bool)]) -> Parametres {
        Parametres {
            sorte: "object",
            properties: champs.iter().map(|(nom, sorte, description, _)| (*nom, Parametre { sorte, description })).collect(),
            required: champs.iter().filter(|c| c.3).map(|c| c.0).collect(),
        }
    }
}

/// UN PAS DE LA CONVERSATION, tel que le fournisseur le relit : ce que la personne a dit ; ce que le modele a rendu, garde
/// tel quel (ses blocs signes ne se reecrivent pas) ; ce que ses outils ont rendu.
#[derive(Clone)]
pub enum Pas {
    Personne(String),
    Modele(Vec<Objet>),
    Outils(Vec<Resultat>),
}

/// Ce qu'un outil a rendu a l'appel `appel` ; `refuse` : un refus.
#[derive(Clone)]
pub struct Resultat {
    pub appel: String,
    pub texte: String,
    pub refuse: bool,
}

/// Un outil que le modele appelle : l'identifiant de l'appel, l'outil, ses arguments en JSON.
#[derive(Debug, PartialEq)]
pub struct Appel {
    pub id: String,
    pub outil: String,
    pub arguments: String,
}

/// CE QUE LE MODELE A REPONDU : tel quel, son texte, les outils qu'il appelle, et pourquoi il s'arrete.
#[derive(Debug)]
pub struct Tour {
    pub brut: Vec<Objet>,
    pub texte: String,
    pub appels: Vec<Appel>,
    pub fin: Fin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fin {
    /// Il a fini, ou il attend ses outils.
    Rendu,
    /// Sa reponse est coupee : trop longue.
    Coupe,
    /// Le fournisseur ne l'a pas laisse repondre.
    Refuse,
}

/// Un modele qui reflechit peut repondre apres plusieurs minutes.
const DELAI: Duration = Duration::from_secs(600);
const DELAI_DES_MODELES: Duration = Duration::from_secs(30);
/// La longueur d'une reponse d'Anthropic, qu'il faut dire (`max_tokens`).
const LONGUEUR: u32 = 16_000;
const VERSION_D_ANTHROPIC: &str = "2026-10-21";
const ILLISIBLE: &str = "Le fournisseur de l'assistant a rendu une réponse que le logiciel ne lit pas.";

// ------------------------------------------------------------------------------------------------- ce qui part

#[derive(Serialize)]
#[serde(untagged)]
enum Corps<'a> {
    Messages {
        model: &'a str,
        max_tokens: u32,
        system: &'a str,
        cache_control: Sorte,
        tools: Vec<OutilDeMessages<'a>>,
        messages: Vec<MessageDeMessages<'a>>,
    },
    Responses {
        model: &'a str,
        instructions: &'a str,
        /// Le fournisseur ne garde pas la conversation : elle porte des noms et des paies.
        store: bool,
        tools: Vec<OutilDeResponses<'a>>,
        input: Vec<ElementDeResponses<'a>>,
    },
    ChatCompletions {
        model: &'a str,
        tools: Vec<OutilDeChat<'a>>,
        messages: Vec<MessageDeChat<'a>>,
    },
}

#[derive(Serialize)]
struct Sorte {
    #[serde(rename = "type")]
    sorte: &'static str,
}

#[derive(Serialize)]
struct OutilDeMessages<'a> {
    name: &'a str,
    description: &'a str,
    input_schema: &'a Parametres,
}

#[derive(Serialize)]
struct MessageDeMessages<'a> {
    role: &'static str,
    content: ContenuDeMessages<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum ContenuDeMessages<'a> {
    Texte(&'a str),
    Brut(&'a [Objet]),
    Resultats(Vec<ResultatDeMessages<'a>>),
}

#[derive(Serialize)]
struct ResultatDeMessages<'a> {
    #[serde(rename = "type")]
    sorte: &'static str,
    tool_use_id: &'a str,
    content: &'a str,
    is_error: bool,
}

#[derive(Serialize)]
struct OutilDeResponses<'a> {
    #[serde(rename = "type")]
    sorte: &'static str,
    name: &'a str,
    description: &'a str,
    parameters: &'a Parametres,
    strict: bool,
}

#[derive(Serialize)]
#[serde(untagged)]
enum ElementDeResponses<'a> {
    Personne { role: &'static str, content: &'a str },
    Brut(&'a Objet),
    Resultat {
        #[serde(rename = "type")]
        sorte: &'static str,
        call_id: &'a str,
        output: &'a str,
    },
}

#[derive(Serialize)]
struct OutilDeChat<'a> {
    #[serde(rename = "type")]
    sorte: &'static str,
    function: FonctionDeChat<'a>,
}

#[derive(Serialize)]
struct FonctionDeChat<'a> {
    name: &'a str,
    description: &'a str,
    parameters: &'a Parametres,
}

#[derive(Serialize)]
#[serde(untagged)]
enum MessageDeChat<'a> {
    Dit { role: &'static str, content: &'a str },
    Brut(&'a Objet),
    Resultat { role: &'static str, tool_call_id: &'a str, content: &'a str },
}

fn corps<'a>(langue: Langue, modele: &'a str, consigne: &'a str, outils: &'a [Outil], pas: &'a [Pas]) -> Corps<'a> {
    match langue {
        Langue::Messages => Corps::Messages {
            model: modele,
            max_tokens: LONGUEUR,
            system: consigne,
            cache_control: Sorte { sorte: "ephemeral" },
            tools: outils.iter().map(|o| OutilDeMessages { name: o.nom, description: o.description, input_schema: &o.parametres }).collect(),
            messages: pas
                .iter()
                .map(|p| match p {
                    Pas::Personne(t) => MessageDeMessages { role: "user", content: ContenuDeMessages::Texte(t) },
                    Pas::Modele(b) => MessageDeMessages { role: "assistant", content: ContenuDeMessages::Brut(b) },
                    Pas::Outils(rs) => MessageDeMessages {
                        role: "user",
                        content: ContenuDeMessages::Resultats(rs.iter().map(|r| ResultatDeMessages { sorte: "tool_result", tool_use_id: &r.appel, content: &r.texte, is_error: r.refuse }).collect()),
                    },
                })
                .collect(),
        },
        Langue::Responses => Corps::Responses {
            model: modele,
            instructions: consigne,
            store: false,
            tools: outils.iter().map(|o| OutilDeResponses { sorte: "function", name: o.nom, description: o.description, parameters: &o.parametres, strict: false }).collect(),
            input: pas
                .iter()
                .flat_map(|p| match p {
                    Pas::Personne(t) => vec![ElementDeResponses::Personne { role: "user", content: t }],
                    Pas::Modele(b) => b.iter().map(ElementDeResponses::Brut).collect(),
                    Pas::Outils(rs) => rs.iter().map(|r| ElementDeResponses::Resultat { sorte: "function_call_output", call_id: &r.appel, output: &r.texte }).collect(),
                })
                .collect(),
        },
        Langue::ChatCompletions => Corps::ChatCompletions {
            model: modele,
            tools: outils.iter().map(|o| OutilDeChat { sorte: "function", function: FonctionDeChat { name: o.nom, description: o.description, parameters: &o.parametres } }).collect(),
            messages: std::iter::once(MessageDeChat::Dit { role: "system", content: consigne })
                .chain(pas.iter().enumerate().flat_map(|(i, p)| match p {
                    // Mistral ne prend pas une demande juste apres un outil (un travail arrete la) : le modele y passe la main.
                    Pas::Personne(t) if i > 0 && matches!(pas.get(i - 1), Some(Pas::Outils(_))) => {
                        vec![MessageDeChat::Dit { role: "assistant", content: "Je me suis arrêté là." }, MessageDeChat::Dit { role: "user", content: t }]
                    }
                    Pas::Personne(t) => vec![MessageDeChat::Dit { role: "user", content: t }],
                    Pas::Modele(b) => b.iter().map(MessageDeChat::Brut).collect(),
                    Pas::Outils(rs) => rs.iter().map(|r| MessageDeChat::Resultat { role: "tool", tool_call_id: &r.appel, content: &r.texte }).collect(),
                }))
                .collect(),
        },
    }
}

// ------------------------------------------------------------------------------------------------- ce qui revient

#[derive(Deserialize)]
struct ReponseDeMessages {
    content: Vec<Objet>,
    stop_reason: Option<String>,
}
impl ReponseDUnTiers for ReponseDeMessages {}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum BlocDeMessages {
    Text { text: String },
    ToolUse { id: String, name: String, input: Objet },
    #[serde(other)]
    Autre,
}

#[derive(Deserialize)]
struct ReponseDeResponses {
    output: Vec<Objet>,
    status: Option<String>,
}
impl ReponseDUnTiers for ReponseDeResponses {}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ElementRendu {
    Message { content: Vec<MorceauRendu> },
    FunctionCall { call_id: String, name: String, arguments: String },
    #[serde(other)]
    Autre,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MorceauRendu {
    OutputText { text: String },
    Refusal { refusal: String },
    #[serde(other)]
    Autre,
}

#[derive(Deserialize)]
struct ReponseDeChat {
    choices: Vec<ChoixDeChat>,
}
impl ReponseDUnTiers for ReponseDeChat {}
impl ReponseDUnTiers for ChoixDeChat {}
impl ReponseDUnTiers for MessageRendu {}
impl ReponseDUnTiers for AppelDeChat {}
impl ReponseDUnTiers for FonctionAppelee {}

#[derive(Deserialize)]
struct ChoixDeChat {
    message: Objet,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct MessageRendu {
    content: Option<ContenuDeChat>,
    tool_calls: Option<Vec<AppelDeChat>>,
    refusal: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ContenuDeChat {
    Texte(String),
    Morceaux(Vec<MorceauDeChat>),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MorceauDeChat {
    Text { text: String },
    #[serde(other)]
    Autre,
}

#[derive(Deserialize)]
struct AppelDeChat {
    id: String,
    function: FonctionAppelee,
}

#[derive(Deserialize)]
struct FonctionAppelee {
    name: String,
    arguments: ArgumentsDeChat,
}

/// Les arguments d'un outil : un texte JSON, ou l'objet meme (Mistral).
#[derive(Deserialize)]
#[serde(untagged)]
enum ArgumentsDeChat {
    Texte(String),
    Objet(Objet),
}

fn lu(langue: Langue, texte: &str) -> R<Tour> {
    let mut dits: Vec<String> = Vec::new();
    let mut appels = Vec::new();
    let (brut, fin) = match langue {
        Langue::Messages => {
            let r: ReponseDeMessages = lire_reponse_tiers(texte, ILLISIBLE)?;
            for b in &r.content {
                match b.lire(&[], ILLISIBLE)? {
                    BlocDeMessages::Text { text } => dits.push(text),
                    BlocDeMessages::ToolUse { id, name, input } => appels.push(Appel { id, outil: name, arguments: socle::ecriture::json_en_ligne(&input) }),
                    BlocDeMessages::Autre => {}
                }
            }
            let fin = match r.stop_reason.as_deref() {
                Some("max_tokens" | "model_context_window_exceeded") => Fin::Coupe,
                Some("refusal" | "schema_enforcement_failed") => Fin::Refuse,
                Some(_) | None => Fin::Rendu,
            };
            (r.content, fin)
        }
        Langue::Responses => {
            let r: ReponseDeResponses = lire_reponse_tiers(texte, ILLISIBLE)?;
            let mut fin = match r.status.as_deref() {
                Some("failed" | "cancelled") => return Err(erreur(Classe::Refuse, socle::mots!("Le fournisseur s'est arrêté avant de répondre : recommencez dans un moment."))),
                Some("incomplete") => Fin::Coupe,
                Some(_) | None => Fin::Rendu,
            };
            for e in &r.output {
                match e.lire(&[], ILLISIBLE)? {
                    ElementRendu::Message { content } => {
                        for m in content {
                            match m {
                                MorceauRendu::OutputText { text } => dits.push(text),
                                MorceauRendu::Refusal { refusal } => {
                                    dits.push(refusal);
                                    fin = Fin::Refuse;
                                }
                                MorceauRendu::Autre => {}
                            }
                        }
                    }
                    ElementRendu::FunctionCall { call_id, name, arguments } => appels.push(Appel { id: call_id, outil: name, arguments }),
                    ElementRendu::Autre => {}
                }
            }
            (r.output, fin)
        }
        Langue::ChatCompletions => {
            let r: ReponseDeChat = lire_reponse_tiers(texte, ILLISIBLE)?;
            let Some(c) = r.choices.into_iter().next() else { return Err(erreur(Classe::Illisible, ILLISIBLE)) };
            let m: MessageRendu = c.message.lire(&[], ILLISIBLE)?;
            match m.content {
                Some(ContenuDeChat::Texte(t)) => dits.push(t),
                Some(ContenuDeChat::Morceaux(ms)) => dits.extend(ms.into_iter().filter_map(|m| match m {
                    MorceauDeChat::Text { text } => Some(text),
                    MorceauDeChat::Autre => None,
                })),
                None => {}
            }
            for a in m.tool_calls.into_iter().flatten() {
                let arguments = match a.function.arguments {
                    ArgumentsDeChat::Texte(t) => t,
                    ArgumentsDeChat::Objet(o) => socle::ecriture::json_en_ligne(&o),
                };
                appels.push(Appel { id: a.id, outil: a.function.name, arguments });
            }
            let fin = match (c.finish_reason.as_deref(), m.refusal) {
                (_, Some(r)) => {
                    dits.push(r);
                    Fin::Refuse
                }
                (Some("content_filter"), None) => Fin::Refuse,
                (Some("length" | "model_length"), None) => Fin::Coupe,
                (Some(_) | None, None) => Fin::Rendu,
            };
            (vec![c.message], fin)
        }
    };
    let texte = dits.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
    Ok(Tour { brut, texte, appels, fin })
}

// ------------------------------------------------------------------------------------------------- les deux appels

/// UN TOUR : la conversation `pas` part chez le fournisseur, et ce que le modele repond revient.
pub fn demander(chez: &Chez, cle: &Secret, modele: &str, consigne: &str, outils: &[Outil], pas: &[Pas]) -> R<Tour> {
    let langue = chez.fournisseur.langue();
    let url = chez.adresse.joindre(match langue {
        Langue::Messages => "/messages",
        Langue::Responses => "/responses",
        Langue::ChatCompletions => "/chat/completions",
    });
    let corps = socle::ecriture::json_en_ligne(&corps(langue, modele, consigne, outils, pas));
    let octets = recevoir(chez, cle, &url, Some(corps.as_bytes()), DELAI).map_err(|p| panne_du_fournisseur(chez, cle, p))?;
    lu(langue, &en_texte(octets)?)
}

/// LES MODELES QUE LE FOURNISSEUR DONNE A CETTE CLE, tels qu'il les nomme : la cle y est eprouvee.
pub fn modeles(chez: &Chez, cle: &Secret) -> R<Vec<String>> {
    #[derive(Deserialize)]
    struct Modeles {
        data: Vec<Modele>,
    }
    #[derive(Deserialize)]
    struct Modele {
        id: String,
    }
    impl ReponseDUnTiers for Modeles {}
    impl ReponseDUnTiers for Modele {}
    let url = chez.adresse.joindre(match chez.fournisseur.langue() {
        Langue::Messages => "/models?limit=1000",
        Langue::Responses | Langue::ChatCompletions => "/models",
    });
    let lus: Modeles = match recevoir(chez, cle, &url, None, DELAI_DES_MODELES) {
        // Un autre fournisseur peut ne pas donner sa liste : le modele s'ecrit alors a la main.
        Err(Panne::Statut { code, .. }) if code.as_u16() == 404 && matches!(chez.fournisseur, Fournisseur::Autre) => return Ok(Vec::new()),
        r => lire_reponse_tiers(&en_texte(r.map_err(|p| panne_du_fournisseur(chez, cle, p))?)?, ILLISIBLE)?,
    };
    // Google ecrit « models/ » devant chacun ; l'appel prend le nom seul.
    let mut noms: Vec<String> = lus.data.into_iter().map(|m| m.id.trim_start_matches("models/").to_string()).collect();
    // Anthropic les donne du plus recent au plus ancien ; les autres sans ordre dit.
    if !matches!(chez.fournisseur, Fournisseur::Anthropic) {
        noms.sort_unstable();
        noms.dedup();
    }
    Ok(noms)
}

fn recevoir(chez: &Chez, cle: &Secret, url: &Url, corps: Option<&[u8]>, delai: Duration) -> Result<Vec<u8>, Panne> {
    let porteur = cle.transforme(|c| format!("Bearer {}", c.trim()));
    let nue = cle.transforme(|c| c.trim().to_string());
    let anthropic = [("x-api-key", nue.devoiler()), ("anthropic-version", VERSION_D_ANTHROPIC)];
    let autres = [("Authorization", porteur.devoiler())];
    let entetes: &[(&str, &str)] = match chez.fournisseur.langue() {
        Langue::Messages => &anthropic,
        Langue::Responses | Langue::ChatCompletions => &autres,
    };
    let r = Requete { donnees: corps, content_type: corps.map(|_| "application/json"), entetes, ..Requete::get(url, delai) };
    envoyer(&r).map(|(octets, _)| octets)
}

fn en_texte(octets: Vec<u8>) -> R<String> {
    String::from_utf8(octets).map_err(|_| erreur(Classe::Illisible, ILLISIBLE))
}

/// Ce qu'un fournisseur dit d'un refus : `{"error":{"message":…}}`, ou `{"message":…}` (Mistral).
#[derive(Deserialize)]
struct RefusRendu {
    error: Option<MotifRendu>,
    message: Option<String>,
}
#[derive(Deserialize)]
struct MotifRendu {
    message: Option<String>,
}
impl ReponseDUnTiers for RefusRendu {}
impl ReponseDUnTiers for MotifRendu {}

/// LA PANNE DU FOURNISSEUR, en mots : ce qu'il y a a faire, et ce que le fournisseur en dit, sans la cle s'il la repete.
#[track_caller]
fn panne_du_fournisseur(chez: &Chez, cle: &Secret, p: Panne) -> socle::echec::Echec {
    let qui = chez.nom();
    let phrase = match p {
        Panne::Statut { code, corps } => {
            let nue = cle.transforme(|c| c.trim().to_string());
            let dit = corps
                .ok()
                .and_then(|c| String::from_utf8(c).ok())
                .and_then(|t| lire_reponse_tiers::<RefusRendu>(&t, ILLISIBLE).ok())
                .and_then(|r| r.error.and_then(|e| e.message).or(r.message));
            let motif = match dit {
                Some(m) if nue.devoiler().is_empty() => format!(" {} répond : « {} »", qui, m.trim()),
                Some(m) => format!(" {} répond : « {} »", qui, m.trim().replace(nue.devoiler(), "[la clé]")),
                None => String::new(),
            };
            match code.as_u16() {
                401 | 403 => format!(concat!("{} refuse la clé : vérifiez-la dans ", droit::page!(Assistant), ".{}"), qui, motif),
                404 => format!(concat!("{} ne connaît pas ce modèle ou cette adresse : vérifiez-les dans ", droit::page!(Assistant), ".{}"), qui, motif),
                402 | 429 => format!("{} ne prend plus de demande pour le moment : la limite ou le crédit de votre clé est atteint.{}", qui, motif),
                500.. => format!("{} est en panne ou surchargé : recommencez dans un moment.{}", qui, motif),
                _ => format!("{} refuse la demande.{}", qui, motif),
            }
        }
        Panne::Reseau(_) => format!("{} est injoignable : vérifiez la connexion internet.", qui),
        Panne::Brute(e) if e.classe == Some(Classe::DelaiDepasse) => format!("{} n'a pas répondu à temps : recommencez dans un moment.", qui),
        Panne::Brute(_) => format!("{} a rendu une réponse que le logiciel ne lit pas : recommencez dans un moment.", qui),
    };
    erreur(Classe::Refuse, phrase)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// LES TROIS LANGUES, sur les exemples deposes (`fournisseurs-de-modeles/`) : l'appel d'un outil se lit, et ce que le
    /// modele a rendu repart tel quel, suivi du resultat sous le meme identifiant.
    #[test]
    fn un_outil_appele_se_lit_et_se_rend_dans_les_trois_langues() {
        let outils = [Outil { nom: "route", description: "Une route.", parametres: Parametres::de(&[("route", "string", "Son nom.", true)]) }];
        for (langue, reponse, rendu) in [
            (
                Langue::Messages,
                r#"{"id":"msg_1","stop_reason":"tool_use","content":[{"type":"thinking","thinking":"","signature":"abc"},{"type":"text","text":"Je regarde."},{"type":"tool_use","id":"a1","name":"route","input":{"route":"etat"}}]}"#,
                r#"{"role":"assistant","content":[{"type":"thinking","thinking":"","signature":"abc"},{"type":"text","text":"Je regarde."},{"type":"tool_use","id":"a1","name":"route","input":{"route":"etat"}}]},{"role":"user","content":[{"type":"tool_result","tool_use_id":"a1","content":"{}","is_error":false}]}"#,
            ),
            (
                Langue::Responses,
                r#"{"id":"resp_1","status":"completed","output":[{"type":"reasoning","id":"rs_1","encrypted_content":"abc"},{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Je regarde."}]},{"type":"function_call","id":"fc_1","call_id":"a1","name":"route","arguments":"{\"route\":\"etat\"}"}]}"#,
                r#"{"type":"function_call","id":"fc_1","call_id":"a1","name":"route","arguments":"{\"route\":\"etat\"}"},{"type":"function_call_output","call_id":"a1","output":"{}"}"#,
            ),
            (
                Langue::ChatCompletions,
                r#"{"choices":[{"index":0,"finish_reason":"tool_calls","message":{"role":"assistant","content":"Je regarde.","tool_calls":[{"id":"a1","type":"function","function":{"name":"route","arguments":"{\"route\":\"etat\"}"},"extra_content":{"google":{"thought_signature":"abc"}}}]}}]}"#,
                r#""extra_content":{"google":{"thought_signature":"abc"}}}]},{"role":"tool","tool_call_id":"a1","content":"{}"}"#,
            ),
        ] {
            let t = lu(langue, reponse).unwrap();
            assert_eq!((t.texte.as_str(), t.fin), ("Je regarde.", Fin::Rendu));
            assert_eq!(t.appels, [Appel { id: "a1".into(), outil: "route".into(), arguments: r#"{"route":"etat"}"#.into() }]);
            let pas = [Pas::Personne("Où en est-on ?".into()), Pas::Modele(t.brut), Pas::Outils(vec![Resultat { appel: "a1".into(), texte: "{}".into(), refuse: false }])];
            let parti = socle::ecriture::json_en_ligne(&corps(langue, "m", "c", &outils, &pas));
            assert!(parti.contains(rendu), "{}", parti);
        }
    }

    /// LA CLE NE PART PAS EN CLAIR : l'adresse d'un autre fournisseur est chiffree, ou sur ce poste.
    #[test]
    fn l_adresse_d_un_autre_fournisseur_est_chiffree_ou_sur_ce_poste() {
        let chez = |a: &str| Chez::de(Fournisseur::Autre, Some(a)).is_ok();
        assert!(chez("https://openrouter.ai/api/v1/") && chez("http://localhost:11434/v1") && chez("http://127.0.0.1:1234/v1"));
        assert!(!chez("http://exemple.fr/v1") && !chez("http://localhost.exemple.fr/v1") && !chez(""));
    }
}
