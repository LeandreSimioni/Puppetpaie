//! LES CONVENTIONS QUE LE LOGICIEL VISE (`conventions-visees.json`) : celles que l'editeur veut porter, dans l'ordre ou
//! l'accueil de puppetpaie.fr les montre, chacune son IDCC et son nom. C'est une decision d'editeur, et elle seule s'ecrit
//! ici : qu'une convention soit prise en charge se lit au texte que le logiciel envoie (`texte_de_convention::envoye_sous`,
//! la route `conventions-prises`).

use serde::Deserialize;
use socle::echec::R;

use crate::fiche::Idcc;

const ILLISIBLE: &str = socle::du_logiciel!("Les conventions visées livrées avec le logiciel ne se lisent pas.");

socle::donnee_livree! {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct BaseDesConventionsVisees {
        #[serde(rename = "quoi")]
        _quoi: String,
        conventions: Vec<ConventionVisee>,
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ConventionVisee {
        pub idcc: Idcc,
        pub nom: String,
    }
}

/// LES CONVENTIONS VISEES, dans l'ordre du fichier, rangé dans le programme.
pub fn visees() -> R<std::sync::Arc<Vec<ConventionVisee>>> {
    static CACHE: std::sync::OnceLock<std::sync::Arc<Vec<ConventionVisee>>> = std::sync::OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/conventions-visees.json"), ILLISIBLE, |b: BaseDesConventionsVisees| Ok(b.conventions))
}

/// Aucune convention n'y est ecrite deux fois. Rangé dans le programme, le fichier ne change plus apres la compilation :
/// il se controle dans la suite, avant qu'un binaire ne parte.
#[cfg(test)]
#[test]
fn aucune_convention_n_est_visee_deux_fois() {
    let v = match visees() {
        Ok(v) => v,
        Err(e) => panic!("{}", e),
    };
    for (i, c) in v.iter().enumerate() {
        assert!(!v[..i].iter().any(|a| a.idcc == c.idcc), "{} La convention {} y est deux fois.", ILLISIBLE, c.idcc);
    }
}
