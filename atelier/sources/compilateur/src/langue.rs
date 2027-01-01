//! LA LANGUE : le vocabulaire et les liens, lus dans leurs deux fichiers et refuses s'ils ne se tiennent pas.

use crate::lecture::{LIAISON, NOM, SYNONYME};
use crate::arbre::{Arbre, Operation, Sorte, Unite, SUJET};
use crate::mots;
use crate::notions::Facon;
use rust_decimal::Decimal;
use socle::grandeurs::TypeDUnMot;
use serde::Deserialize;

/// Ce qu'un mot est, et ou il peut aller : les natures que les liens demandent.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mot {
    pub mot: String,
    pub nature: String,
    /// Ses autres facons : un synonyme, une forme que l'accord regulier ne donne pas.
    #[serde(default)]
    pub aussi: Vec<String>,
    /// Ce qu'il mesure : « € », « jour », « €/heure », ou « » pour un nombre nu.
    pub unite: Option<String>,
    /// « f » : un nom feminin ; l'accord choisit alors a quoi un participe se rapporte.
    pub genre: Option<String>,
    /// Ce que mesure « de moins de deux ans » dit de lui : l'age d'une personne. Sans rien, c'est sa duree.
    pub dure: Option<String>,
    /// La sorte de ce qu'il nomme : un salarie est une « personne ».
    pub est: Option<String>,
    /// De quelle sorte il se dit : l'anciennete, d'une « personne ».
    pub chez: Option<String>,
    /// Le type du logiciel qu'il nomme : une regle qui le dit recoit ou rend ce type.
    #[serde(rename = "type")]
    pub notion: Option<TypeDUnMot>,
    /// Sa valeur, quand il est un nombre ecrit en lettres.
    pub valeur: Option<Decimal>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LienEcrit {
    fait: String,
    dit: Vec<String>,
    donne: String,
    /// Ce qui penche vers ce lien quand deux lectures disent autant de mots : le complement tient au mot qu'il suit.
    #[serde(default)]
    penche: isize,
}

/// Ce qu'une duree dit d'un nom, avant de savoir lequel : son age, ou sa duree.
const ETENDUE: &str = "étendue";
/// Plusieurs mots du vocabulaire qui nomment ensemble un type du logiciel : ils se lisent un a un, comme toujours.
const EXPRESSION: &str = "expression";
const DUREE: &str = "durée";

/// La piece qu'un lien declare sans effet, l'article.
pub const SANS_EFFET: &str = "-";

/// Une place d'un lien : un mot dit tel quel, ou une piece d'une nature, nommee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Mot(String),
    /// Un mot accorde avec une piece deja posee : « limité~X ».
    Accorde(String, String),
    /// « [mention~N M] » : son participe se rapporte a N, le nom le plus proche qui s'accorde avec lui.
    Piece { nature: String, mesure: Option<String>, avec: Option<String>, nom: String },
}

impl Place {
    pub fn mot(&self) -> Option<&str> {
        match self {
            Place::Mot(m) | Place::Accorde(m, _) => Some(m),
            Place::Piece { .. } => None,
        }
    }
}

/// Ce qu'un lien rend, ecrit avec les noms de ses places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modele {
    Piece(String),
    /// Un nom que la tournure sous-entend : « a moins de 50 ans » parle de l'âge.
    Nom(String, Option<Unite>),
    Nombre(Decimal),
    Fait(Operation, Vec<Modele>),
}

#[derive(Debug, Clone)]
pub struct Lien {
    pub fait: String,
    pub dit: String,
    pub places: Vec<Place>,
    pub donne: Modele,
    pub penche: isize,
}

#[derive(Debug)]
pub struct Langue {
    pub mots: Vec<(Vec<Vec<String>>, Mot)>,
    pub liens: Vec<Lien>,
    /// Les facons de dire chaque notion de la paie.
    pub notions: Vec<Facon>,
}

/// Les mots dits tels quels : « limité~X » s'accorde avec X.
fn dits(t: &str) -> Vec<Place> {
    t.split(' ')
        .flat_map(|m| match m.split_once('~') {
            Some((mot, avec)) => vec![Place::Accorde(mot.to_string(), avec.to_string())],
            None => mots::decoupe(m).into_iter().map(|m| Place::Mot(m.mot)).collect(),
        })
        .collect()
}

fn places(dit: &str) -> Result<Vec<Place>, String> {
    let mut out = Vec::new();
    let mut reste = dit;
    while let Some((avant, apres)) = reste.split_once('[') {
        out.extend(dits(avant));
        let (dedans, suite) = apres.split_once(']').ok_or_else(|| format!("« {} » : un crochet reste ouvert", dit))?;
        let (nature, nom) = dedans.split_once(' ').ok_or_else(|| format!("« {} » : une place dit sa nature et son nom", dit))?;
        let (nature, avec) = match nature.split_once('~') {
            Some((nature, avec)) => (nature, Some(avec.to_string())),
            None => (nature, None),
        };
        // « [nom:€ S] » : un nom qui se compte en euros.
        let (nature, mesure) = match nature.split_once(':') {
            Some((nature, mesure)) => (nature, Some(mesure.to_string())),
            None => (nature, None),
        };
        out.push(Place::Piece { nature: nature.to_string(), mesure, avec, nom: nom.to_string() });
        reste = suite;
    }
    out.extend(dits(reste));
    Ok(out)
}

fn modele(t: &str) -> Result<Modele, String> {
    let t = t.trim();
    if let Some(nom) = t.strip_prefix('«').and_then(|n| n.strip_suffix('»')) {
        return Ok(match nom.split_once(':') {
            Some((nom, mesure)) => Modele::Nom(nom.to_string(), Some(Unite::lue(mesure))),
            None => Modele::Nom(nom.to_string(), None),
        });
    }
    let Some((operation, dedans)) = t.split_once('(') else {
        return Ok(match t.parse() {
            Ok(n) => Modele::Nombre(n),
            Err(_) => Modele::Piece(t.to_string()),
        });
    };
    let dedans = dedans.strip_suffix(')').ok_or_else(|| format!("« {} » : une parenthèse manque", t))?;
    let operation: Operation = serde_json::from_value(operation.into()).map_err(|_| format!("« {} » n'est pas une opération de base", operation))?;
    let (mut pieces, mut profondeur, mut debut) = (Vec::new(), 0usize, 0);
    for (i, c) in dedans.char_indices() {
        match c {
            '(' => profondeur += 1,
            ')' => profondeur = profondeur.checked_sub(1).ok_or_else(|| format!("« {} » : une parenthèse de trop", t))?,
            ',' if profondeur == 0 => {
                pieces.push(modele(&dedans[debut..i])?);
                debut = i + 1;
            }
            _ => {}
        }
    }
    pieces.push(modele(&dedans[debut..])?);
    Ok(Modele::Fait(operation, pieces))
}

impl Modele {
    fn pieces(&self) -> Vec<&str> {
        match self {
            Modele::Piece(n) if n == SUJET => Vec::new(),
            Modele::Piece(n) => vec![n],
            Modele::Nombre(_) | Modele::Nom(..) => Vec::new(),
            Modele::Fait(_, p) => p.iter().flat_map(Modele::pieces).collect(),
        }
    }
    pub fn emploie(&self, nom: &str) -> bool {
        match self {
            Modele::Piece(n) => n == nom,
            Modele::Nombre(_) | Modele::Nom(..) => false,
            Modele::Fait(_, p) => p.iter().any(|m| m.emploie(nom)),
        }
    }
    pub fn monte(&self, pieces: &[(&str, &Arbre)]) -> Option<Arbre> {
        match self {
            Modele::Piece(n) if n == SUJET => Some(Arbre::Mot(SUJET.to_string(), None)),
            Modele::Piece(n) => pieces.iter().find(|(m, _)| m == n).map(|(_, a)| (*a).clone()),
            Modele::Nombre(n) => Some(Arbre::Nombre(*n)),
            Modele::Nom(n, u) => Some(Arbre::Mot(n.clone(), u.clone())),
            Modele::Fait(Operation::Dit, p) => {
                let [sujet, dit] = &p[..] else { return None };
                Some(dit.monte(pieces)?.pose_sur(&sujet.monte(pieces)?))
            }
            Modele::Fait(o, p) => Some(Arbre::Fait(*o, p.iter().map(|m| m.monte(pieces)).collect::<Option<_>>()?)),
        }
    }
}

impl Langue {
    /// Ce nom, tel que le vocabulaire le dit.
    pub(crate) fn nom(&self, mot: &str) -> Option<&Mot> {
        self.mots.iter().map(|(_, m)| m).find(|m| m.mot == mot && m.nature == NOM)
    }

    /// « son anciennete » est celle d'une personne, « son effectif » celui d'un employeur ; rien, quand le mot se dit de tout.
    pub(crate) fn se_dit_de(&self, possede: &str, de: &str) -> Option<bool> {
        let chez = self.nom(possede)?.chez.as_deref()?;
        Some(self.nom(de).and_then(|m| m.est.as_deref()) == Some(chez))
    }

    /// « un enfant de moins de six mois », « un contrat de moins de six mois » : l'age de l'un, la duree de l'autre.
    pub fn etendue(&self, regle: Arbre) -> Arbre {
        if !regle.nommee(ETENDUE) {
            return regle;
        }
        regle.partout(&|a| match a {
            Arbre::Fait(Operation::De, p) if matches!(&p[0], Arbre::Mot(m, _) if m == ETENDUE) => {
                let nom = p[1].coeur().filter(|m| *m != SUJET)?;
                if matches!(p[1].sorte(), Some(Sorte::Valeur(u)) if u.est_une_duree()) {
                    return Some(p[1].clone());
                }
                let Some(dure) = self.nom(nom).and_then(|m| m.est.as_deref()).and_then(|e| self.nom(e)).and_then(|m| m.dure.clone()) else {
                    return Some(Arbre::Fait(Operation::De, vec![Arbre::Mot(DUREE.to_string(), Some(Unite::lue(DUREE))), p[1].clone()].into()));
                };
                Some(Arbre::Fait(Operation::De, vec![Arbre::Mot(dure, Some(Unite::lue(DUREE))), p[1].clone()].into()))
            }
            _ => None,
        })
    }

    pub fn lue(mots_json: &str, liens_json: &str) -> Result<Langue, String> {
        let dits: Vec<Mot> = serde_json::from_str(mots_json).map_err(|e| format!("mots.json : {}", e))?;
        let types: Vec<(TypeDUnMot, String)> = dits.iter().flat_map(|m| m.notion.iter().flat_map(move |n| std::iter::once(&m.mot).chain(&m.aussi).map(move |d| (*n, d.clone())))).collect();
        if let Some(m) = dits.iter().find(|m| m.nature == EXPRESSION && m.notion.is_none()) {
            return Err(format!("« {} » : une expression dit le type qu'elle nomme", m.mot));
        }
        let ecrits: Vec<LienEcrit> = serde_json::from_str(liens_json).map_err(|e| format!("liens.json : {}", e))?;
        let mots: Vec<(Vec<Vec<String>>, Mot)> = dits
            .into_iter()
            .filter(|m| m.nature != EXPRESSION)
            .map(|m| {
                let facons = std::iter::once(&m.mot).chain(&m.aussi).map(|f| mots::decoupe(f).into_iter().map(|x| x.mot).collect()).collect();
                (facons, m)
            })
            .collect();
        let natures: Vec<&str> = mots.iter().map(|(_, m)| m.nature.as_str()).chain(ecrits.iter().map(|l| l.fait.as_str())).chain([NOMBRE, NUMERO]).collect();
        let mut liens = Vec::new();
        for l in &ecrits {
            let donne = modele(&l.donne)?;
            for dit in &l.dit {
                let places = places(dit)?;
                if let Some(nom) = donne.pieces().into_iter().find(|n| !places.iter().any(|p| matches!(p, Place::Piece { nom, .. } if nom == n))) {
                    return Err(format!("« {} » : rien ne s'y nomme « {} »", dit, nom));
                }
                for p in &places {
                    match p {
                        Place::Piece { nature, .. } if !natures.contains(&nature.as_str()) => return Err(format!("« {} » : rien ne fait « {} »", dit, nature)),
                        Place::Mot(m) | Place::Accorde(m, _) if m.chars().all(char::is_alphabetic) && !mots.iter().any(|(facons, _)| facons.iter().flatten().any(|f| f == m)) => {
                            return Err(format!("« {} » : « {} » n'est pas au vocabulaire", dit, m));
                        }
                        _ => {}
                    }
                }
                // Un synonyme se remplace avant la lecture : le lien ne dit que le mot qu'il remplace.
                let dit_ici = |f: &Vec<String>| places.windows(f.len()).any(|w| w.iter().zip(f).all(|(p, m)| p.mot() == Some(m.as_str())));
                if let Some((_, m)) = mots.iter().find(|(facons, m)| m.nature == SYNONYME && facons.iter().skip(1).any(dit_ici)) {
                    return Err(format!("« {} » : un synonyme de « {} » se dit par lui", dit, m.mot));
                }
                // Un mot de liaison s'ote avant la lecture : un lien qui le dit ne se lirait jamais, et son sens se perdrait.
                let ote = |f: &Vec<String>| places.windows(f.len()).any(|w| w.iter().zip(f).all(|(p, m)| p.mot() == Some(m.as_str())));
                if let Some((_, m)) = mots.iter().find(|(facons, m)| m.nature == LIAISON && facons.iter().any(ote)) {
                    return Err(format!("« {} » : « {} » ne peut pas être aussi un mot de liaison", dit, m.mot));
                }
                liens.push(Lien { fait: l.fait.clone(), dit: dit.clone(), places, donne: donne.clone(), penche: l.penche });
            }
        }
        let langue = Langue { mots, liens, notions: Vec::new() };
        let notions = crate::notions::lues(&langue, types)?;
        Ok(Langue { notions, ..langue })
    }

    /// La langue de `compilateur/langue/`.
    pub fn du_depot() -> Result<Langue, String> {
        Langue::lue(include_str!("../langue/mots.json"), include_str!("../langue/liens.json"))
    }
}

/// La nature d'un numero d'article ou de paragraphe.
pub const NUMERO: &str = "numéro";

/// La nature d'un nombre ecrit en chiffres ou en lettres.
pub const NOMBRE: &str = "nombre";
