//! LE MOTIF D'UN VIREMENT DE SALAIRE : ce que la banque transmet au salarie avec l'argent (le « motif du paiement non
//! structure », `Ustrd`, AT-05 du virement SEPA). Il se fabrique ici, une fois, et se lit tel quel : l'etat des
//! virements le montre (`etats_paie::etat_des_virements`), un fichier de virements le portera.
//!
//! Sa longueur : 140 caracteres au plus (`Max140Text` du guide du CFONB, index 2.99, et « 140 caracteres maximum » des
//! Implementation Guidelines suisses : `atelier/reference/sources/iban/cfonb-guide-pain001-v2.1-extraits-20261202.md`,
//! `six-ig-credit-transfer-sps2026-extraits-20261202.md`). Ses caracteres : le guide du CFONB (§ 1.10) admet les
//! lettres latines sans accent, les chiffres, l'espace et `/-?:().,’+`, et dit qu'un autre caractere peut faire
//! rejeter le message ; le motif n'en garde que les lettres, les chiffres, l'espace, le point et le tiret (et la
//! virgule de sa forme courte, ecrite ici), le choix de l'editeur dans ce jeu (Leandre, 02/12/2026, « / » lui ayant
//! paru ne pas toujours passer).

use engagement::numeros::NumeroContrat;
use socle::echec::{erreur, Classe, R};
use socle::mois::{Graphie, Mois};

/// La longueur du motif, en caracteres (`Max140Text`).
pub const LONGUEUR_DU_MOTIF: usize = 140;

/// LE MOTIF D'UN VIREMENT DE SALAIRE : `<compagnie> <mois> <contrats>` (« Cie du Fil de Fer dec 2026 FE2.26.09
/// FE2.26.11 ») ; quand les contrats n'y tiennent pas, `<compagnie> <mois>, <n> contrats`. Des lettres sans accent, des
/// chiffres, l'espace, le point, le tiret (la virgule de sa forme courte) ; 140 caracteres au plus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MotifDeVirement(String);

impl MotifDeVirement {
    /// Le motif du virement des paies de `mois` aux numeros `contrats`, pour la compagnie qui s'appelle `compagnie` (son
    /// nom tel que le bulletin l'imprime). Refus quand meme sa forme courte ne tient pas : le nom est trop long.
    pub fn de(compagnie: &str, mois: Mois, contrats: &[NumeroContrat]) -> R<MotifDeVirement> {
        let tete = epure(&format!("{} {}", en_abrege(compagnie), mois.libelle(Graphie::TroisLettres)));
        let numeros: Vec<String> = contrats.iter().map(|c| epure(&c.to_string())).filter(|c| !c.is_empty()).collect();
        let long = match numeros.is_empty() {
            true => tete.clone(),
            false => format!("{} {}", tete, numeros.join(" ")),
        };
        if long.chars().count() <= LONGUEUR_DU_MOTIF {
            return Ok(MotifDeVirement(long));
        }
        let n = numeros.len();
        let court = format!("{}, {} {}", tete, n, if n == 1 { "contrat" } else { "contrats" });
        if court.chars().count() <= LONGUEUR_DU_MOTIF {
            return Ok(MotifDeVirement(court));
        }
        Err(erreur(
            Classe::Refuse,
            format!(
                "Le motif des virements ne tient pas en {} caractères : le nom d'usage de la compagnie (« {} ») est trop long. Le raccourcir dans la fiche Entreprise.",
                LONGUEUR_DU_MOTIF, compagnie
            ),
        ))
    }

    /// Le motif, tel qu'il s'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for MotifDeVirement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Le nom de la compagnie, « Compagnie » en tete devenu « Cie » ; aucune autre abreviation.
fn en_abrege(nom: &str) -> String {
    let nom = nom.trim();
    let (premier, reste) = match nom.split_once(socle::texte::blanc) {
        Some((p, r)) => (p, Some(r)),
        None => (nom, None),
    };
    match (premier.eq_ignore_ascii_case("compagnie"), reste) {
        (true, Some(r)) => format!("Cie {}", r),
        (true, None) => "Cie".to_string(),
        (false, _) => nom.to_string(),
    }
}

/// Un caractere que le motif garde : une lettre latine sans accent, un chiffre, l'espace, le point, le tiret.
fn admis(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-')
}

/// Le texte translittere (« é » devient « e », `socle::texte::ascii_nfkd`), sans les caracteres que le motif ne garde
/// pas, ses blancs ramenes a une espace ; une apostrophe separe deux mots (« L'Echappee » se lit « L Echappee »).
fn epure(t: &str) -> String {
    let separe = |c: char| socle::texte::blanc(c) || matches!(c, '\'' | '’');
    let espaces: String = t.chars().map(|c| if separe(c) { ' ' } else { c }).collect();
    let garde: String = socle::texte::ascii_nfkd(&espaces).chars().map(|c| if socle::texte::blanc(c) { ' ' } else { c }).filter(|c| admis(*c)).collect();
    garde.split(' ').filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ")
}
