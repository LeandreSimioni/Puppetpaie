//! LE MASQUE DE CE QUI PART A L'EDITEUR (regle de fond 9) : un texte qu'une personne a tape, ou qu'une piece porte,
//! part avec sa forme et rien d'autre. Toute lettre devient `X`, tout chiffre `9` ; la ponctuation, les blancs et la
//! longueur restent, pour que l'editeur voie la forme qui a fait tomber le lecteur (un point, une virgule, un mot de
//! trop). Un code de rubrique DSN (`S21.G00.40.001`) reste, et les mots d'un vocabulaire donne (ceux de la table de
//! lecture des bulletins, `routes::importation::incident`), parce qu'ils ne designent personne. Le seul masque : la
//! charge d'une route (`routes::enveloppe::Charge::a_noter`), ce qu'une phrase de refus cite
//! (`forme::PhraseQuiCite::masquee`) et la memoire des echecs (`echec::noter_et`) passent par lui.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;

use crate::texte::sans_accent;

/// Un code de rubrique DSN, ou un mot (lettres et chiffres d'un seul tenant).
pub fn jeton() -> &'static Regex {
    static J: OnceLock<Regex> = OnceLock::new();
    J.get_or_init(|| Regex::new(r"S\d{2}\.G\d{2}\.\d{2}(?:\.\d{3})?|[\p{L}\p{N}]+").expect("motif d'un mot"))
}

/// Un mot tel que le vocabulaire le compare : en capitales, sans accent.
pub fn plie(mot: &str) -> String {
    sans_accent(mot).to_uppercase()
}

/// Le texte masque, sauf les codes de rubrique DSN et les mots du vocabulaire.
pub fn masquer_avec(texte: &str, vocabulaire: &HashSet<String>) -> String {
    let mut sortie = String::with_capacity(texte.len());
    let mut fin = 0;
    for m in jeton().find_iter(texte) {
        sortie.push_str(&texte[fin..m.start()]);
        let mot = m.as_str();
        let garde = (mot.starts_with('S') && mot.contains(".G")) || (mot.chars().all(char::is_alphabetic) && vocabulaire.contains(&plie(mot)));
        if garde {
            sortie.push_str(mot);
        } else {
            sortie.extend(mot.chars().map(|c| if c.is_numeric() { '9' } else { 'X' }));
        }
        fin = m.end();
    }
    sortie.push_str(&texte[fin..]);
    sortie
}

/// Le texte masque tout entier : aucun vocabulaire ne garde un mot (un texte libre tape dans une case, une valeur
/// qu'une fiche porte et ne lit pas, ce qu'une phrase de refus cite).
pub fn masquer(texte: &str) -> String {
    masquer_avec(texte, &HashSet::new())
}
