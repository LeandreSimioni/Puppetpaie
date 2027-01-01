//! UN TABLEAU : chaque case chiffree est une regle, dont la ligne et la colonne disent les conditions.

use crate::arbre::{Arbre, Operation, Sorte, Unite, SUJET};
use crate::langue::Langue;
use rust_decimal::Decimal;
use std::collections::BTreeMap;

/// Une case : ce qu'elle dit, et combien de colonnes et de rangees elle couvre.
#[derive(Debug, Clone)]
pub struct Case {
    pub texte: String,
    pub colonnes: usize,
    pub rangees: usize,
    pub entete: bool,
}

/// Un tableau et ce qui le precede, du plus loin au plus pres : le titre de l'article, la ligne au-dessus.
#[derive(Debug, Clone)]
pub struct Tableau {
    pub au_dessus: Vec<String>,
    pub rangees: Vec<Vec<Case>>,
}

/// Ce qu'une case chiffree a donne : sa regle, ou ce qui manque pour la lire.
#[derive(Debug, Clone)]
pub struct CaseLue {
    pub rangee: usize,
    pub case: String,
    pub lue: Result<Arbre, String>,
}

/// Ce que disent les titres du tableau, chacun lu une fois.
type Titres<'a> = BTreeMap<&'a str, Titre>;

/// Ce que dit un titre de ligne ou de colonne.
enum Titre {
    /// Ce que valent les cases : « salaire mensuel ».
    Mesure(Arbre),
    /// Ce que les titres d'en dessous decoupent : « nombre de representations par mois ».
    Compte(Arbre),
    /// « de 8 a 11 » : il attend ce qu'il decoupe.
    Intervalle(Arbre),
    /// Un nom que le texte donne lui-meme : un metier, un groupe, une salle.
    Nom,
}

const INTERVALLE: &str = "intervalle";
const UNITE_DITE: &str = "unité-dite";
const TERME: &str = "terme";
/// Un titre se dit sans article : « salaire mensuel ».
const GROUPE: &str = "groupe";

/// Le titre d'une case est au-dessus d'elle, ou a sa gauche.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Colonne,
    Ligne,
}

/// Une case posee sur la grille, et les rangees qu'elle couvre encore.
#[derive(Clone)]
struct Posee<'a> {
    case: &'a Case,
    reste: usize,
}

fn grille(rangees: &[Vec<Case>]) -> Vec<Vec<&Case>> {
    let mut avant: Vec<Option<Posee<'_>>> = Vec::new();
    let mut out = Vec::new();
    for r in rangees {
        let (mut ligne, mut cases, mut c) = (Vec::new(), r.iter(), 0);
        loop {
            if let Some(Some(p)) = avant.get(c).filter(|p| p.as_ref().is_some_and(|p| p.reste > 0)) {
                ligne.push(Posee { case: p.case, reste: p.reste - 1 });
                c += 1;
                continue;
            }
            let Some(case) = cases.next() else { break };
            for _ in 0..case.colonnes {
                ligne.push(Posee { case, reste: case.rangees.saturating_sub(1) });
                c += 1;
            }
        }
        out.push(ligne.iter().map(|p| p.case).collect());
        avant = ligne.into_iter().map(Some).collect();
    }
    out
}

/// Une rangee qui numerote les colonnes : 1, 2, 3.
fn numerote(rangee: &[&Case]) -> bool {
    let nombres: Vec<Decimal> = rangee.iter().filter_map(|c| c.texte.trim().parse().ok()).collect();
    nombres.len() > 1 && nombres.iter().zip(1i64..).all(|(n, i)| *n == Decimal::from(i))
}

/// Les colonnes qui numerotent (« groupe 1 ») : que des entiers sans unite, quand une autre compte les centimes.
fn colonnes_de_numeros(rangees: &[Vec<&Case>]) -> Vec<usize> {
    let large = rangees.iter().map(Vec::len).max().into_iter().flat_map(|n| 0..n);
    let dits = |c: usize| rangees.iter().filter_map(move |r| r.get(c)).map(|x| x.texte.trim()).filter(|t| !t.is_empty());
    let entier = |t: &str| t.chars().all(|x| x.is_ascii_digit());
    let centimes = large.clone().any(|c| dits(c).any(|t| t.contains(',') && t.chars().all(|x| x.is_ascii_digit() || x == ',' || x.is_whitespace())));
    large.filter(|c| centimes && dits(*c).next().is_some() && dits(*c).all(entier)).collect()
}

/// Un titre sans ses appels de note, ou qu'ils soient : « [1] », « (*) », « * ».
fn sans_les_notes(texte: &str) -> String {
    let (mut out, mut reste) = (String::new(), texte);
    while let Some(i) = reste.find(['[', '(']) {
        let (avant, apres) = reste.split_at(i);
        out.push_str(avant);
        let fin = apres.find([']', ')']).map(|f| f + 1);
        let note = fin.filter(|f| *f > 2 && apres[1..f - 1].chars().all(|c| c.is_ascii_digit() || c == '*') && !out.trim().is_empty());
        let garde = if note.is_some() { 0 } else { 1 };
        out.push_str(&apres[..garde]);
        reste = &apres[note.unwrap_or(garde)..];
    }
    out.push_str(reste);
    out.replace('*', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Langue {
    fn titre(&self, texte: &str) -> Titre {
        let dit = &sans_les_notes(texte);
        if let Some(a) = self.lit_comme(dit, INTERVALLE) {
            return Titre::Intervalle(a);
        }
        match self.lit_comme(dit, TERME).or_else(|| self.lit_comme(dit, GROUPE)).map(|a| (a.sorte(), a)) {
            Some((Some(Sorte::Valeur(u)), a)) if u == Unite::AUCUNE => Titre::Compte(a),
            Some((Some(Sorte::Valeur(_)), a)) => Titre::Mesure(a),
            _ => Titre::Nom,
        }
    }

    /// La valeur d'une case, dans l'unite qu'elle dit, ou dans celle que le tableau dit pour toutes.
    fn valeur_d_une_case(&self, texte: &str, unite: Option<&Arbre>) -> Option<Arbre> {
        let lue = self.lit_comme(&sans_les_notes(texte), TERME)?;
        match (&lue, unite) {
            (Arbre::Nombre(_), Some(u)) => Some(Arbre::Fait(Operation::Mesure, vec![lue, u.clone()])),
            (Arbre::Nombre(_) | Arbre::Fait(Operation::Mesure | Operation::Divise | Operation::Fois, _), _) => Some(lue),
            _ => None,
        }
    }

    pub fn lit_un_tableau(&self, t: &Tableau) -> Vec<CaseLue> {
        let grille = grille(&t.rangees);
        let unite = t.au_dessus.iter().rev().find_map(|a| self.lit_comme(a.trim_end_matches('.'), UNITE_DITE));
        let chiffre = |c: &Case| (!c.entete).then(|| self.valeur_d_une_case(&c.texte, unite.as_ref())).flatten();
        let tete = grille.iter().take_while(|r| numerote(r) || !r.iter().any(|c| chiffre(c).is_some())).count();
        let au_dessus: Vec<&str> = t.au_dessus.iter().map(|a| a.trim_end_matches('.')).collect();
        let textes = t.rangees.iter().flatten().filter(|c| chiffre(c).is_none()).map(|c| c.texte.as_str()).chain(au_dessus.iter().copied());
        let titres_lus: Titres<'_> = textes.collect::<std::collections::BTreeSet<_>>().into_iter().map(|x| (x, self.titre(x))).collect();
        let numeros = colonnes_de_numeros(&grille[tete..]);
        let mut out = Vec::new();
        let mut partie: Option<&Case> = None;
        for (n, rangee) in grille.iter().enumerate().skip(tete) {
            let valeurs: Vec<Option<Arbre>> = rangee.iter().enumerate().map(|(c, x)| if numeros.contains(&c) { None } else { chiffre(x) }).collect();
            if let Some(premiere) = rangee.first().filter(|p| rangee.iter().all(|c| std::ptr::eq(*c, **p)) && chiffre(p).is_none()) {
                partie = Some(premiere);
                continue;
            }
            for (c, valeur) in valeurs.iter().enumerate() {
                let Some(valeur) = valeur else { continue };
                let a_gauche = rangee.iter().zip(&valeurs).enumerate().take(c).filter(|(n, (_, v))| v.is_none() && !numeros.contains(n)).map(|(_, (x, _))| *x);
                let colonne = grille[..tete].iter().filter_map(|r| r.get(c).copied());
                let numero = numeros.iter().filter(|n| **n < c).filter_map(|n| grille[..tete].iter().rev().find_map(|r| r.get(*n)).zip(rangee.get(*n).filter(|x| !x.texte.trim().is_empty())));
                let numeros_dits: Vec<Arbre> = numero.map(|(au_dessus, x)| nomme(&format!("{} {}", sans_les_notes(&au_dessus.texte), x.texte.trim()))).collect();
                let mut titres: Vec<(&Case, Place)> = Vec::new();
                let ou = colonne.map(|x| (x, Place::Colonne)).chain(partie.into_iter().chain(a_gauche).map(|x| (x, Place::Ligne)));
                for (x, place) in ou {
                    if x.texte.chars().any(char::is_alphanumeric) && !titres.iter().any(|(d, _)| std::ptr::eq(*d, x)) {
                        titres.push((x, place));
                    }
                }
                out.push(CaseLue { rangee: n, case: rangee[c].texte.clone(), lue: regle_d_une_case(&titres, numeros_dits, &au_dessus, &titres_lus, valeur) });
            }
        }
        out
    }
}

/// Un nom que le texte donne lui-meme, comme condition.
fn nomme(dit: &str) -> Arbre {
    Arbre::Fait(Operation::Pour, vec![Arbre::Mot(format!("« {} »", dit), None)])
}

fn regle_d_une_case(titres: &[(&Case, Place)], mut conditions: Vec<Arbre>, au_dessus: &[&str], lus: &Titres<'_>, valeur: &Arbre) -> Result<Arbre, String> {
    // Le titre de la colonne dit ce que valent ses cases ; celui de la ligne, seulement si la colonne ne le dit pas.
    let (mut mesure, mut compte) = (None, None);
    // « Echelon », puis « 1 » en dessous : l'echelon 1.
    // Un compte que rien ne decoupe est un nom comme un autre : il reste une condition.
    let mut decoupes: Vec<&Arbre> = Vec::new();
    let mut au_dessus_du_numero: Option<String> = None;
    for (x, place) in titres {
        let dit = sans_les_notes(&x.texte);
        match lus.get(x.texte.as_str()) {
            Some(Titre::Mesure(_)) if *place == Place::Ligne && mesure.is_some() => conditions.push(nomme(&dit)),
            Some(Titre::Mesure(a)) => mesure = Some(a.clone()),
            Some(Titre::Compte(a)) => {
                conditions.extend(compte.replace((a, dit)).filter(|(a, _)| !decoupes.contains(a)).map(|(_, dit)| nomme(&dit)));
            }
            Some(Titre::Intervalle(a)) => {
                match (&compte, au_dessus_du_numero.take()) {
                    (Some((decoupe, _)), _) => {
                        conditions.push(a.pose_sur(decoupe));
                        decoupes.push(decoupe);
                    }
                    (None, Some(au_dessus)) => {
                        conditions.pop();
                        conditions.push(nomme(&format!("{} {}", au_dessus, dit)));
                    }
                    (None, None) => return Err(format!("« {} » : rien ne dit ce qu'il découpe", dit)),
                }
            }
            Some(Titre::Nom) => {
                conditions.push(nomme(&dit));
                au_dessus_du_numero = (*place == Place::Colonne).then_some(dit);
            }
            None => {}
        }
    }
    conditions.extend(compte.filter(|(a, _)| !decoupes.contains(a)).map(|(_, dit)| nomme(&dit)));
    let au_dessus = || au_dessus.iter().rev().find_map(|a| match lus.get(a) {
        Some(Titre::Mesure(m)) => Some(m.clone()),
        _ => None,
    });
    let mesure = mesure.or_else(au_dessus).ok_or("aucun titre ne dit ce que vaut la case")?;
    // « Salaire horaire », et 12 € dans la case : 12 € par heure.
    let par = match (mesure.sorte(), valeur.sorte()) {
        (Some(Sorte::Valeur(m)), Some(Sorte::Valeur(v))) if v.bas.is_empty() && v.haut == m.haut && !m.bas.is_empty() => Some(Unite { haut: Vec::new(), bas: m.bas }),
        _ => None,
    };
    let valeur = match par {
        Some(u) => Arbre::Fait(Operation::Fois, vec![valeur.clone(), Arbre::Mot(u.to_string(), Some(u))]),
        None => valeur.clone(),
    };
    let regle = Arbre::Fait(Operation::Egal, vec![mesure, valeur]);
    let regle = match conditions.into_iter().reduce(|a, b| Arbre::Fait(Operation::Et, vec![a, b])) {
        Some(c) => Arbre::Fait(Operation::Si, vec![c, regle]),
        None => regle,
    };
    match regle.sorte() {
        Some(_) => Ok(regle),
        None => Err(format!("la case n'est pas de la sorte de son titre : « {} »", regle)),
    }
}

impl Arbre {
    /// Un groupe verbal, pose sur son sujet.
    pub fn pose_sur(&self, sujet: &Arbre) -> Arbre {
        self.partout(&|a| matches!(a, Arbre::Mot(m, _) if m == SUJET).then(|| sujet.clone()))
    }
}
