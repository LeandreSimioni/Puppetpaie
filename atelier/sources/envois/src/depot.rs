//! La preparation des depots, sans reseau.
//!
//! Le passage en test en memoire (`basculer_dsn`, `renumeroter`, `basculer_dpae`), les garde-fous du depot (`verifier`,
//! sur ce que le fichier declare, lu par `declarations::dsn_lue::lire`) et le controle des identifiants du declarant
//! DPAE. Un depot de test ne part jamais avec la nature `02` ni l'indicateur `120` : la bascule les remplace avant tout
//! envoi, et `verifier` refuse un test demande sur un fichier reel comme un reel demande sur un fichier de test. Le
//! transport est ailleurs (`transport`).

use declarations::dsn_lue::DsnLue;
use droit::natures::ListeDeLaNorme;
use droit::type_declaration::TypeDeLaDeclaration;
use socle::echec::{Classe, Echec, R};
use socle::mode::Mode;
use socle::texte::ascii_nfkd;

pub use declarations::dsn_lue::MENSUELLE;
pub const RUB_NATURE: &str = "S10.G00.00.005";


/// Le champ C_VERSION de l'enregistrement DPAE a plat : positions 72 a 75.
pub const INDICATEUR: (usize, usize) = (72, 75);
pub const INDICATEUR_REEL: &str = "120";
pub const INDICATEUR_TEST: &str = "TST";
pub const LONGUEUR_DPAE: usize = 990;

#[track_caller]
fn refus(classe: Classe, message: impl Into<socle::forme::PhraseQuiCite>) -> Echec {
    socle::echec::noter_et(Some(classe), message)
}

#[track_caller]
fn depot_refuse(message: impl Into<socle::forme::PhraseQuiCite>) -> Echec {
    refus(Classe::DepotRefuse, message)
}

// ------------------------------------------------ la bascule en test, en memoire

/// Position du premier `prefixe` que `ok` accepte, avec la longueur du motif.
fn premier(octets: &[u8], prefixe: &[u8], ok: impl Fn(&[u8]) -> Option<usize>) -> Option<(usize, usize)> {
    let mut i = 0;
    while i + prefixe.len() <= octets.len() {
        if &octets[i..i + prefixe.len()] == prefixe {
            if let Some(n) = ok(&octets[i + prefixe.len()..]) {
                return Some((i, prefixe.len() + n));
            }
        }
        i += 1;
    }
    None
}

fn remplacer(octets: &[u8], debut: usize, longueur: usize, par: &[u8]) -> Vec<u8> {
    let mut s = Vec::with_capacity(octets.len() + par.len());
    s.extend_from_slice(&octets[..debut]);
    s.extend_from_slice(par);
    s.extend_from_slice(&octets[debut + longueur..]);
    s
}

/// `<rubrique>,'\d\d'` (chiffres ASCII, comme un motif d'octets) : la longueur de `\d\d'`.
fn deux_chiffres(reste: &[u8]) -> Option<usize> {
    (reste.len() >= 3 && reste[0].is_ascii_digit() && reste[1].is_ascii_digit() && reste[2] == b'\'').then_some(3)
}

/// `basculer_en_test` : S10.G00.00.005 repasse a `01`, jamais sur le disque.
pub fn basculer_dsn(octets: &[u8]) -> R<Vec<u8>> {
    let prefixe = format!("{},'", RUB_NATURE);
    match premier(octets, prefixe.as_bytes(), deux_chiffres) {
        Some((i, n)) => Ok(remplacer(octets, i, n, format!("{},'{}'", RUB_NATURE, Mode::Test.code_de_la_norme()).as_bytes())),
        None => Err(depot_refuse(socle::cite!("Rubrique {} introuvable : ce fichier ne ressemble pas a une DSN.", socle::forme::Mot(RUB_NATURE)))),
    }
}

/// `poser` : `<rubrique>,'[^']*'` devient `<rubrique>,'<valeur>'`, la premiere fois.
fn poser(octets: &[u8], rubrique: droit::natures::RubriqueDeLaNorme, valeur: &str) -> R<Vec<u8>> {
    let prefixe = format!("{},'", rubrique);
    let fin = |reste: &[u8]| reste.iter().position(|&b| b == b'\'').map(|p| p + 1);
    match premier(octets, prefixe.as_bytes(), fin) {
        Some((i, n)) => Ok(remplacer(octets, i, n, format!("{},'{}'", rubrique, valeur).as_bytes())),
        None => Err(depot_refuse(socle::cite!(
            "Rubrique {} introuvable : ce fichier ne ressemble pas a une DSN mensuelle.",
            rubrique
        ))),
    }
}

/// `renumeroter_pour_test` : un annule-et-remplace d'ordre `ordre` (type 01 -> 03,
/// 02 -> 05), en memoire.
pub fn renumeroter(octets: &[u8], ordre: droit::natures::NumeroDOrdre) -> R<Vec<u8>> {
    let prefixe = b"S20.G00.05.002,'";
    let mut contenu = octets.to_vec();
    if let Some((i, _)) = premier(octets, prefixe, deux_chiffres) {
        // Deux chiffres (`deux_chiffres`) : de l'ASCII.
        let code = String::from_utf8_lossy(&octets[i + prefixe.len()..i + prefixe.len() + 2]);
        let type_ar = match TypeDeLaDeclaration::du_code(&code) {
            Some(TypeDeLaDeclaration::Normale) => Some(TypeDeLaDeclaration::AnnuleEtRemplace),
            Some(TypeDeLaDeclaration::NormaleSansIndividu) => Some(TypeDeLaDeclaration::AnnuleEtRemplaceSansIndividu),
            _ => None,
        };
        if let Some(t) = type_ar {
            contenu = poser(&contenu, droit::rubrique!("S20.G00.05.002"), t.code())?;
        }
    }
    poser(&contenu, droit::rubrique!("S20.G00.05.004"), &ordre.to_string())
}

// ----------------------------------------------------------------- verifier

/// CE QUI PART, LU : une DSN que le logiciel depose (mensuelle ou signalement) passe d'abord les deux controles de sa
/// fabrication, les usages et les formats (regle 7 de `atelier/AGENTS.md`), sur ses octets tels qu'ils partent ; puis
/// elle se lit (`dsn_lue::lire`). La lecture au mieux sert aux DSN venues d'un autre logiciel ; celle qui part reste
/// stricte.
/// Un fichier qui ne les passe pas n'est plus celui que le logiciel a ecrit : la phrase dit quoi faire, ce que le controle
/// a releve va a part (`detail`).
pub fn lire_ce_qui_part(octets: &[u8]) -> R<DsnLue> {
    let texte = socle::texte::texte_latin1(octets);
    let abimee = |e: Echec| {
        socle::echec::refus_avec(
            "Cette DSN ne suit plus la norme : elle a changé depuis que le logiciel l'a écrite. Refaites-la. Rien n'est parti.",
            socle::echec::Lieu { detail: Some(e.en_lignes_masquees()), ..socle::echec::Lieu::default() },
        )
        .reclasser(Classe::DepotRefuse)
    };
    declarations::usages::verifier_fichier(&texte).map_err(abimee)?;
    declarations::formats::verifier_fichier(&texte).map_err(abimee)?;
    declarations::dsn_lue::lire(octets, None)
}

/// Le mode demande doit correspondre au fichier, et un reel
/// exige une preuve.
pub fn verifier(a: &DsnLue, mode: Mode, presence_prouvee: bool) -> R<()> {
    let porte = match (mode, a.nature_envoi) {
        (Mode::Test, _) => return Ok(()),
        (Mode::Reel, Some(Mode::Reel)) => {
            let attendu = a.confirmation_attendue().map_err(|m| m.reclasser(Classe::DepotRefuse))?;
            if !presence_prouvee {
                return Err(depot_refuse(socle::cite!(
                    "Un depot REEL demande une preuve : reecrire {} ({}), ou retaper le mot de passe du logiciel.",
                    if a.est_signalement() { "le jour de l'evenement signale" } else { "le mois declare" },
                    attendu
                )));
            }
            return Ok(());
        }
        (Mode::Reel, Some(n)) => format!("porte {}='{}'", RUB_NATURE, n.code_de_la_norme()),
        (Mode::Reel, None) => format!("ne porte pas {}", RUB_NATURE),
    };
    Err(depot_refuse(socle::cite!(
        "Le fichier {} (envoi de test) et vous demandez un dépôt RÉEL. Un fichier de test déposé réellement ne déclare RIEN : les données ne sont pas conservées. Déposez le fichier du mois, que « Déposer la DSN… » écrit lui-même.",
        porte
    )))
}

// --------------------------------------------------------------------- DPAE

/// C_VERSION du premier enregistrement.
pub fn indicateur(octets: &[u8]) -> String {
    let (a, b) = INDICATEUR;
    let fin = b.min(octets.len());
    if a >= fin {
        return String::new();
    }
    octets[a..fin].iter().map(|&c| c as char).collect()
}

/// Le mode qu'une DPAE dit par C_VERSION (`120` reel, `TST` test) ; aucun pour une autre valeur.
pub fn mode_dpae(octets: &[u8]) -> Option<Mode> {
    match indicateur(octets).as_str() {
        INDICATEUR_REEL => Some(Mode::Reel),
        INDICATEUR_TEST => Some(Mode::Test),
        _ => None,
    }
}

/// Chaque enregistrement repasse en C_VERSION = TST,
/// avec la meme affectation de tranche qu'un `bytearray` (une tranche hors du
/// flux s'ajoute a la fin).
pub fn basculer_dpae(octets: &[u8], longueur: usize) -> R<Vec<u8>> {
    if longueur == 0 {
        return Err(refus(Classe::CalculImpossible,"integer modulo by zero"));
    }
    let n = octets.len();
    if n % longueur != 0 {
        return Err(refus(Classe::Illisible,"flux DPAE de longueur inattendue"));
    }
    let mut sortie = octets.to_vec();
    let (a, b) = INDICATEUR;
    for i in 0..n / longueur {
        let long = sortie.len();
        let debut = (i * longueur + a).min(long);
        let fin = (i * longueur + b).clamp(debut, long);
        sortie.splice(debut..fin, INDICATEUR_TEST.bytes());
    }
    Ok(sortie)
}

/// Ce que le controle des identifiants DPAE verifie sans rien lire d'ailleurs :
/// l'identite du declarant et ses accents. `arobase` : le mot de passe porte un
/// `@`.
pub fn identifiants(declarant: &crate::transport::Identite, arobase: bool) -> R<Vec<String>> {
    let mut soucis = Vec::new();
    let manquants = declarant.manquants();
    if !manquants.is_empty() {
        soucis.push(format!(
            "Le compte des DPAE est incomplet (il manque : {}). Il se saisit dans Configuration › Mots de passe, ligne Urssaf (DPAE) : le nom et le prénom du compte ouvert sur urssaf.fr pour la DPAE.",
            manquants.join(", ")
        ));
    }
    for (c, v) in [("nom", &declarant.nom), ("prenom", &declarant.prenom)].into_iter().filter_map(|(c, v)| v.as_deref().map(|v| (c, v))) {
        if v != ascii_nfkd(v) {
            soucis.push(format!(
                "Le {} du declarant (« {} ») porte un accent. La DUE MtoM les refuse : corriger config/entreprise.json.",
                c,
                v
            ));
        }
    }
    if arobase {
        soucis.push(
            "Le mot de passe contient un caractere @, que la connexion MtoM refuse. Il doit etre change sur net-entreprises.fr."
                .to_string(),
        );
    }
    Ok(soucis)
}

