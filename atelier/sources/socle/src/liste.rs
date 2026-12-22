//! LES LISTES FERMEES : un type dont les valeurs se comptent (une `enum`, une liste du logiciel) dit lui-meme chacune,
//! ce qu'une charge en ecrit (`code`) et ce que l'ecran en montre (`libelle`). La fiche d'une route qui lit ce type en
//! tire la forme de son champ (`routes::catalogue::ListeDeChoix::de`) : une liste deroulante a l'ecran, la meme liste
//! en ligne de commande ; jamais une seconde liste ecrite a cote du type.

use serde::Serialize;

use crate::echec::{erreur, Classe, R};

/// UNE LISTE FERMEE : toutes ses valeurs, dans l'ordre ou l'ecran les propose, le code que la charge ecrit et le libelle
/// que l'ecran montre de chacune.
///
/// Liste fermée : un type dont les valeurs se comptent : chacune, son code, celui que sa lecture attend, et son
/// libellé, dits par le type lui-même ; une `enum` que serde écrit en un mot tire son code de son écriture,
/// `socle::liste::code_ecrit` ; `socle::noms_fermes!` la déclare avec ses libellés. Le champ d'une charge qu'elle lit a
/// la forme `choix`, une liste de ses valeurs la forme `plusieurs_choix`, dont les valeurs ne se tirent que de son
/// type, `routes::catalogue::ListeDeChoix::de` ; une valeur hors de la liste se refuse par une seule phrase,
/// `socle::liste::pas_de_la_liste`, celle de la porte pour une `enum`. Tenu par le compilateur : une liste fermée à qui
/// l'on donnerait aussi une forme à la main ne se déclare pas ; sa forme au catalogue :
/// `routes::catalogue::ListeDeChoix`.
pub trait ListeFermee: Sized + 'static {
    /// Chacune, dans l'ordre de la liste.
    const TOUTES: &'static [Self];
    /// Ce que la charge ecrit : celui que le type lit (`code_ecrit` pour un type que serde ecrit en un mot).
    fn code(&self) -> R<String>;
    /// Ce que l'ecran en montre.
    fn libelle(&self) -> R<&'static str>;
}

/// LE REFUS D'UNE VALEUR QU'UNE LISTE FERMEE N'A PAS, a sa lecture : la meme phrase que la porte dit d'une `enum` que
/// serde lit (`forme::en_clair`), precedee de ce que la liste nomme (`quoi`) : les valeurs qu'elle a, puis celle qui
/// est venue (`forme::citee` : une espace en bord ou un retour a la ligne s'y voient).
pub fn pas_de_la_liste(quoi: &str, valeur: &str, connues: &[&str]) -> String {
    format!("{} : on attend {}, pas {}", quoi, crate::forme::liste_en_clair(connues), crate::forme::citee(valeur))
}

/// LE CODE D'UNE VALEUR QUE SERDE ECRIT EN UN MOT : celui-la meme que sa lecture attend (`socle::ecriture::mot`).
pub fn code_ecrit<T: Serialize>(v: &T) -> R<String> {
    match crate::ecriture::mot(v).mot() {
        Some(m) => Ok(m.to_string()),
        None => Err(erreur(Classe::DefautDuLogiciel, crate::du_logiciel!("Une valeur d'une liste fermée ne s'écrit pas en un mot."))),
    }
}
