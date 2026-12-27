//! LE MOTIF D'UN VIREMENT DE SALAIRE : ce que la banque transmet au salarie avec l'argent (le « motif du paiement non
//! structure », `Ustrd`, AT-05 du virement SEPA). Il se fabrique ici, une fois, et se lit tel quel : l'etat des
//! virements le montre (`etats_paie::etat_des_virements`), le fichier pour la banque le porte (`virement_sepa`).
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
        MotifDeVirement::suivi_de(compagnie, mois, contrats.iter().map(|c| en_un_mot(&c.to_string())).collect())
    }

    /// Le motif du virement de la prestation d'un service civique pour `mois` : « Cie du Fil de Fer dec 2026 service
    /// civique ».
    pub fn du_service_civique(compagnie: &str, mois: Mois) -> R<MotifDeVirement> {
        MotifDeVirement::suivi_de(compagnie, mois, vec!["service civique".to_string()])
    }

    fn suivi_de(compagnie: &str, mois: Mois, numeros: Vec<String>) -> R<MotifDeVirement> {
        let tete = epure(&format!("{} {}", en_abrege(compagnie), mois.libelle(Graphie::TroisLettres)));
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
            socle::mots!(
                "Le motif des virements ne tient pas en {} caractères : le nom d'usage de la compagnie (« {} ») est trop long. Le raccourcir dans la fiche Employeur.",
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

/// Le texte, « œ » ecrit « oe » (« Œ », « OE ») : la translitteration (`socle::texte::ascii_nfkd`) n'a rien pour la
/// ligature, qui tomberait.
fn sans_ligature(t: &str) -> String {
    t.replace('œ', "oe").replace('Œ', "OE")
}

/// Le texte translittere (« é » devient « e », `socle::texte::ascii_nfkd`), sans les caracteres que le motif ne garde
/// pas, ses blancs ramenes a une espace ; une apostrophe separe deux mots (« L'Echappee » se lit « L Echappee »).
pub(crate) fn epure(t: &str) -> String {
    let separe = |c: char| socle::texte::blanc(c) || matches!(c, '\'' | '’');
    let espaces: String = sans_ligature(t).chars().map(|c| if separe(c) { ' ' } else { c }).collect();
    let garde: String = socle::texte::ascii_nfkd(&espaces).chars().map(|c| if socle::texte::blanc(c) { ' ' } else { c }).filter(|c| admis(*c)).collect();
    garde.split(' ').filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Un numero de contrat en un seul mot, jamais un autre numero : translittere (« é » devient « e »), chaque caractere
/// que le motif ne garde pas (une espace, une barre, ce qui n'a pas d'ASCII) devenu un tiret (« FE2/26 09 » s'ecrit
/// « FE2-26-09 »).
fn en_un_mot(numero: &str) -> String {
    let mut mot = String::new();
    for c in sans_ligature(numero.trim_matches(socle::texte::blanc)).chars() {
        let lu = socle::texte::ascii_nfkd(&c.to_string());
        match !lu.is_empty() && lu.chars().all(|x| x != ' ' && admis(x)) {
            true => mot.push_str(&lu),
            false => mot.push('-'),
        }
    }
    mot
}
