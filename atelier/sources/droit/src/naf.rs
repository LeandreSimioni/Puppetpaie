//! Le code APE (NAF) de la fiche Employeur, en NAF rev. 2 ou en NAF 2025.
//!
//! La NAF 2025 « entre en vigueur le 1er janvier 2027 » et remplace la NAF rev. 2 a la meme date (decret n° 2025-736 du
//! 31/07/2025, art. 2 et 6 ; `atelier/reference/sources/insee-naf-2025/legifrance-decret-2025-736-naf-2025-20250731.txt`).
//! Les deux nomenclatures n'ont aucun code en commun ; la table livree (`logiciel/donnees/naf-base.json`, relevee par
//! `moteur-atelier extraire naf` sur les fichiers de l'INSEE) dit les codes de chacune. Un code rev. 2 passe en plusieurs
//! codes 2025 selon l'activite (`90.01Z`, arts du spectacle vivant : `90.20Y` ou `90.39G`), et c'est l'INSEE qui attribue
//! le code (decret, art. 5 ; notification, avis de situation Sirene). Le moteur ne le deduit donc jamais de l'ancien : il
//! le demande.
//!
//! Deux usages :
//! - une SAISIE (`faute_de_saisie`) : un code qu'aucune des deux nomenclatures ne connait refuse ; les deux sont admises,
//!   la fiche ne porte qu'un code et le moteur ne decide pas du jour ou la compagnie le change.
//! - UN CODE A CHANGER (`a_changer`) : a partir du mois qui precede l'entree en vigueur, un code NAF rev. 2 se signale
//!   sur la fiche Employeur, sans rien fermer, avec la page de l'INSEE ou la compagnie lit son code NAF 2025 (`SIRENE`).
//!   Aucune declaration ne le refuse : la norme P27V01 ne porte plus le code APE (S21.G00.06.003 et S21.G00.11.002
//!   retires de son tableau des usages), et le logiciel n'ecrit pas le bloc S21.G00.85 qui le garde.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::fiche::CodeNaf;
use crate::source::{regle, regles};
use socle::adresse::Url;
use socle::date::Jour;
use socle::echec::R;
use socle::fichiers::{CheminRelatif, Empreinte, NomDeFichier};

const BASE: CheminRelatif = CheminRelatif::du_moteur("naf-base.json");

/// LA PAGE DE L'INSEE OU UNE ENTREPRISE LIT SON CODE APE EN NAF 2025 : on y saisit son SIREN (« Numéro SIREN »), et sa
/// fiche dit le « Code APE NAF 2025 » (`atelier/reference/sources/insee-naf-2025/
/// insee-sirene-consultation-code-ape-naf-2025-20261216.txt`).
pub const SIRENE: Url = Url::du_moteur("https://sirene.gouv.fr/");

/// Le libelle du lien vers `SIRENE`.
pub const SIRENE_LIBELLE: &str = "sirene.gouv.fr";

regles! {
    /// `naf-base.json` : les codes de la NAF 2025 et ceux de la NAF rev. 2, sans point (`9001Z`).
    pub struct Naf {
        pub en_vigueur_naf_2025: EntreeEnVigueur,
    }
    designe {
        /// L'empreinte de chaque fichier de l'INSEE releve.
        pub sha256: BTreeMap<NomDeFichier, Empreinte>,
        pub naf_2025: Vec<CodeNaf>,
        pub naf_rev2: Vec<CodeNaf>,
    }
}

regle! {
    /// Le jour ou la NAF 2025 remplace la NAF rev. 2.
    pub struct EntreeEnVigueur {
        pub le: Jour,
    }
}

/// La table livrée, rangée dans le programme, lue une fois par processus.
pub fn base() -> R<Arc<Naf>> {
    static CACHE: OnceLock<Arc<Naf>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/naf-base.json"), socle::du_logiciel!("La table NAF livrée avec le logiciel ne se lit pas."), Ok)
}

/// Le code tel que la fiche le porte : sans espace, en majuscules.
fn net(code: &str) -> String {
    code.trim().to_uppercase()
}

/// Le code `code`, tel que la fiche le porte (`net`), s'il a la forme d'un code APE ; sans elle, il n'est la sous-classe
/// d'aucune des deux nomenclatures.
fn sous_classe(code: &str) -> Option<CodeNaf> {
    match CodeNaf::lire(&net(code)) {
        Ok(c) => Some(c),
        Err(_) => None,
    }
}

/// Le code est-il une sous-classe de la NAF 2025 ?
pub fn en_naf_2025(code: &str) -> R<bool> {
    let b = base()?;
    Ok(sous_classe(code).is_some_and(|c| b.naf_2025.contains(&c)))
}

/// Le code est-il une sous-classe de la NAF rev. 2 ?
pub fn en_naf_rev2(code: &str) -> R<bool> {
    let b = base()?;
    Ok(sous_classe(code).is_some_and(|c| b.naf_rev2.contains(&c)))
}

/// LE PREMIER JOUR OU LE CODE `code` PEUT VALOIR : un code de la NAF 2025 que la NAF rev. 2 n'a pas, le jour ou la
/// NAF 2025 entre en vigueur (decret n° 2025-736 : `en_vigueur_naf_2025`) ; aucun pour un autre.
pub fn vaut_a_partir_du(code: &str) -> R<Option<Jour>> {
    let b = base()?;
    Ok((en_naf_2025(code)? && !en_naf_rev2(code)?).then(|| b.en_vigueur_naf_2025.le))
}

/// Ce qu'on reproche a un code APE saisi, ou `None`.
pub fn faute_de_saisie(code: &str) -> R<Option<String>> {
    let c = net(code);
    if en_naf_2025(&c)? || en_naf_rev2(&c)? {
        return Ok(None);
    }
    Ok(Some(format!(
        "« {} » n'est un code ni de la NAF rév. 2 ni de la NAF 2025 (INSEE, {}) : quatre chiffres et une lettre, \
tels que l'avis de situation Sirene les donne (9001Z en NAF rév. 2 ; 9020Y ou 9039G en NAF 2025, à partir du {})",
        code.trim(),
        BASE,
        base()?.en_vigueur_naf_2025.le.dit()
    )))
}

/// UN CODE APE A CHANGER : ce que la fiche Employeur dit, le jour `jour`, du code `code` qu'elle portera en dernier, ou
/// `None`. Un code NAF rev. 2 se signale a partir du mois qui precede l'entree en vigueur de la NAF 2025 (le temps de
/// lire le nouveau code et de le saisir) ; il ne ferme rien. La phrase dit ou lire le nouveau code (`SIRENE`, que la
/// route rend en lien) : le moteur ne le deduit pas de l'ancien.
pub fn a_changer(code: &str, jour: &Jour) -> R<Option<String>> {
    let b = base()?;
    if *jour < b.en_vigueur_naf_2025.le.mois_civil().precedent().premier_jour() || !en_naf_rev2(code)? {
        return Ok(None);
    }
    let quand = if *jour < b.en_vigueur_naf_2025.le { "ne vaut plus à partir du" } else { "ne vaut plus depuis le" };
    Ok(Some(format!(
        "« {} » {} {}. Recopiez ici votre « Code APE NAF 2025 », sur le site de l'Insee.",
        net(code),
        quand,
        b.en_vigueur_naf_2025.le.jj_mm_aaaa()
    )))
}
