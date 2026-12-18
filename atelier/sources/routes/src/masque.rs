//! LE MASQUE DE CE QUI PART A L'EDITEUR (regle de fond 9) : un texte qu'une personne a tape, ou qu'une piece porte,
//! part avec sa forme et rien d'autre. Toute lettre devient `X`, tout chiffre `9` ; la ponctuation, les blancs et la
//! longueur restent, pour que l'editeur voie la forme qui a fait tomber le lecteur (un point, une virgule, un mot de
//! trop). Un code de rubrique DSN (`S21.G00.40.001`) reste, et les mots d'un vocabulaire donne (ceux de la table de
//! lecture des bulletins, `importation::incident`), parce qu'ils ne designent personne.

use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;
use socle::texte::sans_accent;

/// Un code de rubrique DSN, ou un mot (lettres et chiffres d'un seul tenant).
pub(crate) fn jeton() -> &'static Regex {
    static J: OnceLock<Regex> = OnceLock::new();
    J.get_or_init(|| Regex::new(r"S\d{2}\.G\d{2}\.\d{2}(?:\.\d{3})?|[\p{L}\p{N}]+").expect("motif d'un mot"))
}

/// Un mot tel que le vocabulaire le compare : en capitales, sans accent.
pub(crate) fn plie(mot: &str) -> String {
    sans_accent(mot).to_uppercase()
}

/// Le texte masque, sauf les codes de rubrique DSN et les mots du vocabulaire.
pub(crate) fn masquer_avec(texte: &str, vocabulaire: &HashSet<String>) -> String {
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
/// qu'une fiche porte et ne lit pas).
pub(crate) fn masquer(texte: &str) -> String {
    masquer_avec(texte, &HashSet::new())
}

/// LA VALEUR D'UNE CASE DE LA PAGE TELLE QU'ELLE PART AU FIL DES GESTES (`compagnie::diagnostic::noter_gestes`, que
/// l'editeur recoit avec un retour ou un incident), selon la forme que la route a rendue pour sa case (`forme` : son mot,
/// `data-forme`) : en clair si cette forme ne peut designer personne et la lit (`catalogue::Forme::au_fil`), masquee
/// sinon, comme toute valeur d'une charge ; sans forme (un champ que la route n'a pas rendu), masquee.
pub fn valeur_de_case_au_fil(forme: Option<&str>, valeur: &str) -> String {
    match forme.and_then(crate::catalogue::Forme::au_fil_du_mot) {
        Some(lit) if lit(valeur) => valeur.to_string(),
        Some(_) | None => masquer(valeur),
    }
}

/// LA COMPAGNIE `racine` A-T-ELLE DEJA `nom` DANS SES FICHIERS, comme `c` le dit (`socle::forme::Connue`) : un spectacle
/// de sa fiche, une rubrique de son catalogue (livree ou la sienne), un numero de contrat d'un de ses engagements. Lu par
/// le mur, une fois par geste (`mur::lu`, `engagement::stock::Stock::du_dossier`) ; ce qui ne se lit pas refuse, et la
/// charge ne part pas a moitie masquee (`enveloppe::Charge::a_noter`).
pub(crate) fn connue(racine: &std::path::Path, c: socle::forme::Connue, nom: &str) -> socle::echec::R<bool> {
    use socle::forme::Connue;
    let lu = mur::lu(racine)?;
    match c {
        Connue::Spectacle => Ok(lu.spectacles.fiches.contains_key(nom)),
        Connue::Rubrique => Ok(lu.catalogues()?.connait(nom)),
        Connue::Contrat => Ok(engagement::stock::Stock::du_dossier(racine, &lu.catalogues)?.porte_le_numero(nom)),
    }
}
