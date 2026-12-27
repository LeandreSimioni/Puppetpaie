//! APRES UNE MISE A JOUR, LE DOSSIER D'IMPORT SE RELIT (Léandre, 20/12/2026 : « il faut dire aussi qu'elles vont être
//! reprises automatiquement […] tant qu'elles sont dans le dossier import », « avec un clic »). A la premiere ouverture
//! d'une version neuve (`gestes::ouverture`, quand le livre se rouvre), l'apercu de l'import relit `import/` sans rien
//! ecrire ; ce qui s'y reprendrait se dit en une phrase, et « Relire » ouvre l'apercu, d'ou « Importer » le reprend.

use droit::contexte::Contexte;
use import::reponse::Sort;
use socle::echec::R;

/// COMBIEN DE BULLETINS DU DOSSIER D'IMPORT SE REPRENDRAIENT : ceux dont l'apercu reprend une page au moins (une DSN,
/// une AEM deja lues ne disent rien de neuf) ; `None` quand l'import n'a rien a faire, ou qu'il est ferme (une fictive), ou que le dossier
/// n'a rien. Rien ne s'ecrit.
pub(crate) fn a_reprendre(ctx: &Contexte) -> R<Option<usize>> {
    if compagnie::demo::import_ferme(&ctx.racine)?.is_some() {
        return Ok(None);
    }
    let boite = ctx.racine.join(import::BOITE_AUX_LETTRES.texte());
    if disque::fichiers::entrees(&boite)?.is_none_or(|e| e.is_empty()) {
        return Ok(None);
    }
    // Chaque PDF du dossier se releve une fois pour toute la relecture (`import::releve`).
    let _releves = import::releve::Releves::ouvrir();
    let (lu, _) = crate::importation::bulletins::apercu_dossier(ctx)?;
    if lu.rien_a_faire {
        return Ok(None);
    }
    // Des bulletins seulement : une DSN sans versement, une AEM dont un contrat n'a pas de fiche, se disent reprises sans
    // rien apporter de neuf.
    let n = lu.tri.fichiers.iter().filter(|f| !f.pages.is_empty() && matches!(f.sort, Sort::Repris | Sort::LibelleInconnu)).count();
    Ok((n > 0).then_some(n))
}

/// La phrase de l'ouverture qui le dit : ce que la mise a jour a trouve, vrai encore une fois les documents importes. Elle
/// nomme sa page (`droit::page`), que le bandeau montre en lien.
pub(crate) fn phrase(n: usize) -> String {
    match n {
        1 => concat!("La mise à jour a trouvé un document à reprendre : « Relire », dans ", droit::page!(Import), ".").to_string(),
        n => format!(concat!("La mise à jour a trouvé {} documents à reprendre : « Relire », dans ", droit::page!(Import), "."), n),
    }
}
