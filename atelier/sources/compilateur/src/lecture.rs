//! LA LECTURE : la phrase entiere, ou un refus qui dit quel morceau n'est pas compris.

use crate::arbre::{Arbre, Sorte, Unite};
use crate::langue::{Langue, Lien, Place, NOMBRE, SANS_EFFET};
use crate::mots::{decoupe, s_accorde, Morceau};
use rust_decimal::Decimal;
use std::collections::{BTreeMap, BTreeSet};

/// Ce qu'une phrase a donne : sa regle, et les morceaux qu'un lien a lus sans leur donner d'effet.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Lecture {
    pub regle: Arbre,
    pub sans_effet: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    MotsInconnus(Vec<String>),
    /// Aucun lien ne tient toute la phrase : les plus grands morceaux lus, chacun avec sa nature.
    Inacheve(Vec<(String, Vec<String>)>),
    PlusieursSens(Vec<String>),
    Repris(String),
}

impl std::fmt::Display for Refus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refus::MotsInconnus(m) => write!(f, "mots inconnus : {}", m.join(", ")),
            Refus::Inacheve(m) => {
                write!(f, "il manque un lien entre :")?;
                m.iter().try_for_each(|(t, n)| write!(f, "\n    « {} » ({})", t, n.join(", ")))
            }
            Refus::PlusieursSens(s) => write!(f, "{} sens :\n    {}", s.len(), s.join("\n    --\n    ").replace('\n', "\n    ")),
            Refus::Repris(r) => write!(f, "{}", r),
        }
    }
}

type Case = BTreeMap<String, BTreeSet<Lecture>>;

struct Table<'a> {
    langue: &'a Langue,
    phrase: &'a str,
    morceaux: &'a [Morceau],
    cases: Vec<Vec<Case>>,
}

/// Les lemmes qu'un morceau peut etre : lui-meme, et chaque mot du vocabulaire dont il est une forme.
fn est_le_mot(langue: &Langue, morceau: &str, mot: &str) -> bool {
    morceau == mot
        || langue.mots.iter().any(|(facons, _)| {
            facons.iter().any(|f| f.len() == 1 && f[0] == mot) && facons.iter().any(|f| f.len() == 1 && s_accorde(&f[0], morceau))
        })
}

impl Table<'_> {
    fn texte(&self, i: usize, j: usize) -> &str {
        &self.phrase[self.morceaux[i].debut..self.morceaux[j - 1].fin]
    }

    fn mots_seuls(&self, i: usize, j: usize) -> Case {
        let mut case = Case::new();
        let mut pose = |nature: &str, regle: Arbre| {
            case.entry(nature.to_string()).or_default().insert(Lecture { regle, sans_effet: Vec::new() });
        };
        let la = &self.morceaux[i..j];
        if let [seul] = la {
            if let Ok(n) = seul.mot.replace(',', ".").parse::<Decimal>() {
                pose(NOMBRE, Arbre::Nombre(n));
            }
        }
        for (facons, m) in &self.langue.mots {
            if facons.iter().any(|f| f.len() == la.len() && f.iter().zip(la).all(|(a, b)| s_accorde(a, &b.mot))) {
                let arbre = match m.valeur {
                    Some(v) => Arbre::Nombre(v),
                    None => Arbre::Mot(m.mot.clone(), m.unite.as_deref().map(Unite::lue)),
                };
                pose(&m.nature, arbre);
            }
        }
        case
    }

    /// Chaque facon de poser les places d'un lien de `i` a `j`.
    fn pose<'b>(&'b self, places: &'b [Place], i: usize, j: usize, ici: &'b Case, deja: &mut Vec<(&'b str, &'b Lecture, usize, usize)>, rend: &mut dyn FnMut(&[(&'b str, &'b Lecture, usize, usize)])) {
        let Some((premiere, suite)) = places.split_first() else {
            if i == j {
                rend(deja);
            }
            return;
        };
        if i + places.len() > j {
            return;
        }
        match premiere {
            Place::Mot(m) => {
                if est_le_mot(self.langue, &self.morceaux[i].mot, m) {
                    self.pose(suite, i + 1, j, ici, deja, rend);
                }
            }
            Place::Piece { nature, nom } => {
                let bouts = if suite.is_empty() { j..=j } else { i + 1..=j - suite.len() };
                for k in bouts {
                    let case = if deja.is_empty() && suite.is_empty() && k == j && places.len() == 1 && self.cases[i].get(k).is_none_or(Case::is_empty) { ici } else { &self.cases[i][k] };
                    for lu in case.get(nature).into_iter().flatten() {
                        deja.push((nom, lu, i, k));
                        self.pose(suite, k, j, ici, deja, rend);
                        deja.pop();
                    }
                }
            }
        }
    }

    fn monte(&self, lien: &Lien, pieces: &[(&str, &Lecture, usize, usize)]) -> Option<Lecture> {
        let noms: Vec<(&str, &Arbre)> = pieces.iter().map(|(n, l, _, _)| (*n, &l.regle)).collect();
        let regle = lien.donne.monte(&noms)?;
        regle.sorte()?;
        let mut sans_effet: Vec<String> = pieces.iter().flat_map(|(_, l, _, _)| l.sans_effet.clone()).collect();
        sans_effet.extend(pieces.iter().filter(|(n, ..)| *n != SANS_EFFET && !lien.donne.emploie(n)).map(|(_, _, i, k)| self.texte(*i, *k).to_string()));
        sans_effet.sort();
        Some(Lecture { regle, sans_effet })
    }

    fn remplit(&mut self) {
        let n = self.morceaux.len();
        for longueur in 1..=n {
            for i in 0..=n - longueur {
                let j = i + longueur;
                let mut case = self.mots_seuls(i, j);
                loop {
                    let mut neuves = Vec::new();
                    for lien in &self.langue.liens {
                        self.pose(&lien.places, i, j, &case, &mut Vec::new(), &mut |p| {
                            if let Some(l) = self.monte(lien, p) {
                                if !case.get(&lien.fait).is_some_and(|s| s.contains(&l)) {
                                    neuves.push((lien.fait.clone(), l));
                                }
                            }
                        });
                    }
                    if neuves.is_empty() {
                        break;
                    }
                    for (nature, l) in neuves {
                        case.entry(nature).or_default().insert(l);
                    }
                }
                self.cases[i][j] = case;
            }
        }
    }

    /// Les plus grands morceaux lus, de gauche a droite.
    fn morceaux_lus(&self) -> Vec<(String, Vec<String>)> {
        let n = self.morceaux.len();
        let (mut i, mut out) = (0, Vec::new());
        while i < n {
            let j = (i + 1..=n).rev().find(|j| !self.cases[i][*j].is_empty());
            let (j, natures) = match j {
                Some(j) => (j, self.cases[i][j].keys().cloned().collect()),
                None => (i + 1, vec!["?".to_string()]),
            };
            out.push((self.texte(i, j).to_string(), natures));
            i = j;
        }
        out
    }
}

/// La nature que la phrase entiere doit avoir.
pub const REGLE: &str = "règle";

impl Langue {
    fn lit_une_phrase(&self, phrase: &str, morceaux: &[Morceau]) -> Result<Lecture, Refus> {
        let n = morceaux.len();
        let mut table = Table { langue: self, phrase, morceaux, cases: vec![vec![Case::new(); n + 1]; n] };
        table.remplit();
        let mut lues: Vec<Lecture> = table.cases[0][n].get(REGLE).into_iter().flatten().filter(|l| l.regle.sorte() == Some(Sorte::Regle)).cloned().collect();
        // Une duree que la phrase ne dit ni en jours ni en mois : la meme regle, ecrite pareil.
        lues.dedup_by_key(|l| l.regle.to_string());
        match &lues[..] {
            [] => Err(Refus::Inacheve(table.morceaux_lus())),
            [seule] => Ok(Lecture { regle: seule.regle.resolu().map_err(Refus::Repris)?, sans_effet: seule.sans_effet.clone() }),
            _ => Err(Refus::PlusieursSens(lues.iter().map(|l| l.regle.to_string()).collect())),
        }
    }

    /// Un texte, phrase par phrase : chaque phrase rend sa regle, ou le texte entier se refuse.
    pub fn lit(&self, texte: &str) -> Result<Vec<Lecture>, Refus> {
        let morceaux = decoupe(texte);
        let inconnus: Vec<String> = morceaux.iter().filter(|m| m.mot.chars().any(char::is_alphabetic) && !self.connait(&m.mot)).map(|m| m.mot.clone()).collect();
        if !inconnus.is_empty() {
            return Err(Refus::MotsInconnus(inconnus));
        }
        morceaux.split(|m| m.mot == ".").filter(|p| !p.is_empty()).map(|p| self.lit_une_phrase(texte, p)).collect()
    }

    fn connait(&self, morceau: &str) -> bool {
        self.mots.iter().any(|(facons, _)| facons.iter().flatten().any(|f| s_accorde(f, morceau)))
    }
}
