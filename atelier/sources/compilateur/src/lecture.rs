//! LA LECTURE : la phrase entiere, ou un refus qui dit quel morceau n'est pas compris.

use crate::arbre::{Arbre, Sorte, Unite};
use crate::langue::{Langue, Lien, Place, NOMBRE, NUMERO, SANS_EFFET};
use crate::mots::{au_feminin, decoupe, s_accorde, Morceau};
use rust_decimal::Decimal;
use std::collections::BTreeMap;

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

/// Ce qu'un morceau peut etre : par nature, ses lectures, et combien de ses mots un lien a dits un par un.
type Case = BTreeMap<String, BTreeMap<Lecture, usize>>;

/// Une place d'un lien, remplie : son nom, ce qu'on y lit, ses mots dits un par un, et d'ou a ou.
type Posee<'b> = (&'b str, &'b Lecture, usize, usize, usize);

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
            case.entry(nature.to_string()).or_default().insert(Lecture { regle, sans_effet: Vec::new() }, 0);
        };
        let la = &self.morceaux[i..j];
        if let [seul] = la {
            if seul.mot.contains('.') && seul.mot.starts_with(char::is_alphabetic) || seul.mot.chars().all(|c| "ivx".contains(c)) {
                pose(NUMERO, Arbre::Mot(seul.mot.clone(), None));
            }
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
    fn pose<'b>(&'b self, places: &'b [Place], i: usize, j: usize, ici: &'b Case, deja: &mut Vec<Posee<'b>>, rend: &mut dyn FnMut(&[Posee<'b>])) {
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
            Place::Accorde(m, avec) => {
                let ecrit = &self.morceaux[i].mot;
                // Ce qui n'est pas un nom (« 36 % de… ») est masculin.
                let genre = deja.iter().find(|(n, ..)| n == avec).and_then(|(_, l, ..)| match l.regle.coeur() {
                    Some(c) => self.langue.genre(c),
                    None => Some(false),
                });
                let accorde = match (au_feminin(m, ecrit), genre) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                };
                if accorde && est_le_mot(self.langue, ecrit, m) {
                    self.pose(suite, i + 1, j, ici, deja, rend);
                }
            }
            Place::Piece { nature, avec, nom } => {
                let porte = avec.as_ref().and_then(|a| deja.iter().find(|(n, ..)| n == a));
                if porte.is_some_and(|(_, l, _, d, f)| !self.se_rapporte(i, l.regle.coeur(), *d, *f)) {
                    return;
                }
                let bouts = if suite.is_empty() { j..=j } else { i + 1..=j - suite.len() };
                for k in bouts {
                    let case = if deja.is_empty() && suite.is_empty() && k == j && places.len() == 1 && self.cases[i].get(k).is_none_or(Case::is_empty) { ici } else { &self.cases[i][k] };
                    for (lu, dits) in case.get(nature).into_iter().flatten() {
                        deja.push((nom, lu, *dits, i, k));
                        self.pose(suite, k, j, ici, deja, rend);
                        deja.pop();
                    }
                }
            }
        }
    }

    /// Le participe ecrit en `i` se rapporte-t-il a ce nom : le plus proche qui s'accorde, entre `d` et `f` ?
    fn se_rapporte(&self, i: usize, nom: Option<&str>, d: usize, f: usize) -> bool {
        let ecrit = &self.morceaux[i].mot;
        let participe = self.langue.mots.iter().find(|(_, m)| m.nature == PARTICIPE && s_accorde(&m.mot, ecrit));
        let (Some((_, participe)), Some(nom)) = (participe, nom) else { return true };
        let (feminin, pluriel) = (au_feminin(&participe.mot, ecrit), *ecrit != participe.mot && ecrit.ends_with('s'));
        // « servant a » ne s'accorde pas.
        if participe.mot.ends_with("ant") {
            return true;
        }
        let (mut proche, mut apres_un_nom) = (None, false);
        let mut p = d;
        while p < f {
            let la = &self.morceaux[p..f];
            let noms = self.langue.mots.iter().filter(|(_, m)| m.nature == NOM).flat_map(|(facons, m)| facons.iter().map(move |x| (x, &facons[0], m)));
            let ici = noms.filter(|(x, ..)| x.len() <= la.len() && x.iter().zip(la).all(|(a, b)| s_accorde(a, &b.mot))).max_by_key(|(x, ..)| x.len());
            let Some((facon, premiere, mot)) = ici else {
                apres_un_nom = false;
                p += 1;
                continue;
            };
            // « taux », « conges payes » : le mot ne dit pas s'il est au pluriel.
            let accord_en_nombre = premiere[0].ends_with(['s', 'x']) || (la[0].mot != premiere[0]) == pluriel;
            // « salaries intermittents » : le second precise le premier.
            if !apres_un_nom && self.langue.genre(&mot.mot) == feminin && accord_en_nombre {
                proche = Some(mot.mot.as_str());
            }
            apres_un_nom = true;
            p += facon.len();
        }
        proche == Some(nom)
    }

    fn monte(&self, lien: &Lien, pieces: &[Posee<'_>]) -> Option<(Lecture, usize)> {
        let noms: Vec<(&str, &Arbre)> = pieces.iter().map(|(n, l, ..)| (*n, &l.regle)).collect();
        let regle = lien.donne.monte(&noms)?;
        regle.sorte()?;
        let mut sans_effet: Vec<String> = pieces.iter().flat_map(|(_, l, ..)| l.sans_effet.clone()).collect();
        sans_effet.extend(pieces.iter().filter(|(n, ..)| *n != SANS_EFFET && !lien.donne.emploie(n)).map(|(_, _, _, i, k)| self.texte(*i, *k).to_string()));
        sans_effet.sort();
        let dits = lien.places.iter().filter(|p| !matches!(p, Place::Piece { .. })).count() + pieces.iter().map(|(_, _, d, ..)| d).sum::<usize>();
        Some((Lecture { regle, sans_effet }, dits))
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
                            if let Some((l, dits)) = self.monte(lien, p) {
                                if case.get(&lien.fait).and_then(|s| s.get(&l)).is_none_or(|d| *d < dits) {
                                    neuves.push((lien.fait.clone(), l, dits));
                                }
                            }
                        });
                    }
                    if neuves.is_empty() {
                        break;
                    }
                    for (nature, l, dits) in neuves {
                        let d = case.entry(nature).or_default().entry(l).or_default();
                        *d = dits.max(*d);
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

/// La nature des noms, et celle des participes qui s'accordent avec eux.
const NOM: &str = "nom";
const PARTICIPE: &str = "participe";

/// La nature des mots qui relient sans rien changer.
const LIAISON: &str = "liaison";

/// La nature que la phrase entiere doit avoir.
pub const REGLE: &str = "règle";

impl Langue {
    fn lit_une_phrase(&self, phrase: &str, morceaux: &[Morceau], avant: &[&Arbre]) -> Result<Lecture, Refus> {
        let n = morceaux.len();
        let mut table = Table { langue: self, phrase, morceaux, cases: vec![vec![Case::new(); n + 1]; n] };
        table.remplit();
        // Le lien le plus precis l'emporte : « dans la limite de » n'est pas « dans » suivi d'un nom.
        let toutes: Vec<(&Lecture, &usize)> = table.cases[0][n].get(REGLE).into_iter().flatten().filter(|(l, _)| l.regle.sorte() == Some(Sorte::Regle)).collect();
        let plus = toutes.iter().map(|(_, d)| **d).max();
        let meilleures = toutes.into_iter().filter(|(_, d)| Some(**d) == plus).map(|(l, _)| l);
        // Chaque lecture retrouve de quoi parlent « il », « son », « celui » ; celles qui n'y arrivent pas cedent aux autres.
        let (mut lues, mut fautes) = (Vec::new(), Vec::new());
        for l in meilleures {
            match l.regle.resolu().reprises(avant, &|m| self.genre(m)) {
                Ok(regle) => lues.push(Lecture { regle: regle.conditions_sorties().resolu(), sans_effet: l.sans_effet.clone() }),
                Err(f) => fautes.push(f),
            }
        }
        if lues.iter().any(|l| !l.regle.reste_repris()) {
            lues.retain(|l| !l.regle.reste_repris());
        }
        // Un nom est la suite de ses mots : a quel mot du nom un complement se rattache ne change pas le calcul.
        let dite = |l: &Lecture| l.regle.to_string().replace(['[', ']'], "");
        lues.sort_by_key(|l| (dite(l), l.sans_effet.len()));
        lues.dedup_by_key(|l| dite(l));
        match &lues[..] {
            [] => Err(match fautes.pop() {
                Some(f) => Refus::Repris(f),
                None => Refus::Inacheve(table.morceaux_lus()),
            }),
            [seule] => Ok(seule.clone()),
            _ => Err(Refus::PlusieursSens(lues.iter().map(|l| l.regle.to_string()).collect())),
        }
    }

    /// Un texte, phrase par phrase : chaque phrase rend sa regle, ou le texte entier se refuse.
    pub fn lit(&self, texte: &str) -> Result<Vec<Lecture>, Refus> {
        let (morceaux, ecartes) = self.sans_les_mots_de_liaison(decoupe(texte));
        let inconnus: Vec<String> = morceaux.iter().filter(|m| m.mot.chars().any(char::is_alphabetic) && !m.mot.contains('.') && !self.connait(&m.mot)).map(|m| m.mot.clone()).collect();
        if !inconnus.is_empty() {
            return Err(Refus::MotsInconnus(inconnus));
        }
        let mut lues: Vec<Lecture> = Vec::new();
        for p in morceaux.split(|m| m.mot == ".").filter(|p| !p.is_empty()) {
            let avant: Vec<&Arbre> = lues.iter().rev().filter_map(|l| l.regle.sujet()).collect();
            let lue = self.lit_une_phrase(texte, p, &avant)?;
            lues.push(lue);
        }
        if let Some(premiere) = lues.first_mut() {
            premiere.sans_effet.extend(ecartes);
        }
        Ok(lues)
    }

    /// Le texte sans son reperage (« III. - », « 2° ») ni les mots qui relient sans rien changer (« toutefois ») : ils se disent.
    fn sans_les_mots_de_liaison(&self, morceaux: Vec<Morceau>) -> (Vec<Morceau>, Vec<String>) {
        let repere = |m: &Morceau| m.mot.chars().all(|c| "0123456789ivx".contains(c) || "-–—°.)•".contains(c));
        let tete = morceaux.iter().take_while(|m| repere(m)).count();
        let tete = if morceaux[..tete].iter().any(|m| !m.mot.chars().all(char::is_alphanumeric)) { tete } else { 0 };
        let queue = morceaux.iter().rev().take_while(|m| matches!(m.mot.as_str(), ";" | "." | ":")).count();
        let fin = morceaux.len() - queue;
        let vide = |m: &Morceau| self.mots.iter().any(|(f, mot)| mot.nature == LIAISON && f.iter().any(|f| f.len() == 1 && f[0] == m.mot));
        let (ecartes, restent): (Vec<Morceau>, Vec<Morceau>) = morceaux.into_iter().take(fin).skip(tete).partition(vide);
        // « peut, toutefois, exceder » : ses virgules partent avec lui.
        let mut out: Vec<Morceau> = Vec::new();
        for m in restent {
            let bord = m.mot == "," && out.last().is_none_or(|d| d.mot == "," || d.mot == ".");
            if !bord {
                out.push(m);
            }
        }
        (out, ecartes.into_iter().map(|m| m.mot).collect())
    }

    /// Un nom est feminin, masculin, ou le vocabulaire ne le dit pas.
    fn genre(&self, mot: &str) -> Option<bool> {
        self.mots.iter().find(|(_, m)| m.mot == mot).and_then(|(_, m)| m.genre.as_deref()).map(|g| g == "f")
    }

    fn connait(&self, morceau: &str) -> bool {
        morceau.chars().all(|c| "ivx".contains(c)) || self.mots.iter().any(|(facons, _)| facons.iter().flatten().any(|f| s_accorde(f, morceau)))
    }
}
