//! UNE DSN OU UN SIGNALEMENT EN CLAIR (Leandre, 18/12/2026 : « quand on affiche la DSN, on puisse afficher la DSN avec
//! le nom, à quoi correspond le code », « démocratiser la paye, la rendre accessible ») : le fichier deja ecrit, lu
//! ligne par ligne, chaque rubrique avec son nom et, quand sa valeur est un code de sa liste, le libelle de ce code. Rien
//! ne s'y recalcule et rien n'y change : le fichier reste tel qu'il part.
//!
//! Le nom d'une rubrique est celui du tableau des usages du cahier technique (`usages-dsn-base.json`, colonne
//! « Rubrique » : « S21.G00.40.021 Motif de recours ») ; le libelle d'un code, celui de sa liste de valeurs
//! (`formats-dsn-base.json` : « 02 » -> « Accroissement temporaire de l'activité de l'entreprise »). Les deux tables
//! sont celles de la version de la norme que le fichier porte (S10.G00.00.006, `norme::du_fichier`).

use crate::usages::{lignes, rubrique_valeur};
use droit::natures::RubriqueDeLaNorme;
use socle::echec::R;

/// UNE RUBRIQUE ECRITE DANS LA DECLARATION, EN CLAIR : la rubrique et ce qui y est ecrit, tels quels ; son nom au
/// tableau des usages de la version du fichier (aucun : le tableau ne la connait pas) ; et le libelle de ce qui est
/// ecrit quand c'est un code de sa liste de valeurs (aucun : la rubrique n'a pas de liste, ou la valeur n'y est pas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RubriqueEnClair {
    pub rubrique: RubriqueDeLaNorme,
    pub nom: Option<String>,
    pub ecrit: String,
    pub sens: Option<String>,
}

/// La declaration `texte` (une DSN ou un signalement, tel qu'il est ecrit), rubrique par rubrique, dans l'ordre du
/// fichier ; une ligne qui n'ecrit pas une rubrique de la norme n'en donne aucune. Un fichier qui ne porte pas sa
/// version de la norme se refuse (`norme::du_fichier`).
pub fn rubriques(texte: &str) -> R<Vec<RubriqueEnClair>> {
    let norme = crate::norme::du_fichier(texte)?;
    let (usages, formats) = (crate::usages::table_de(&norme)?, crate::formats::table_de(&norme)?);
    Ok(lignes(texte)
        .into_iter()
        .filter_map(rubrique_valeur)
        .map(|(rubrique, ecrit)| RubriqueEnClair {
            rubrique,
            nom: usages.usages.get(&rubrique).map(|e| e.libelle.clone()),
            ecrit: ecrit.to_string(),
            sens: formats.formats.get(&rubrique).and_then(|f| f.valeurs.as_ref()).and_then(|v| v.get(ecrit)).cloned(),
        })
        .collect())
}
