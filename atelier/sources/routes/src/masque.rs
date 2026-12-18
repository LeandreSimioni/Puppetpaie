//! CE QUE LE MASQUE DE CE QUI PART A L'EDITEUR (`socle::masque`, le seul) SAIT DES ROUTES : la forme qu'une case de la
//! page a rendue (`valeur_de_case_au_fil`), et les noms que la compagnie connait deja (`connue`).

pub(crate) use socle::masque::{jeton, masquer, masquer_avec, plie};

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
/// de sa fiche, une rubrique de son catalogue (livree ou la sienne), un numero de contrat d'un de ses engagements. Rien
/// ne se relit pour la charge (le moteur lit une fois par geste) : ce que le geste a deja lu le dit, ses fiches et son
/// catalogue (`mur::lu_par_ce_geste`), ses engagements (`engagement::stock::Stock::lu_par_ce_geste`) ; ce qu'il n'a pas
/// lu ne connait aucun nom, et le nom part masque. Un catalogue qui ne se lit pas ne connait aucun nom non plus : le
/// masque de la charge ne se ferme pas pour lui (le refus du catalogue est dit par le geste qui le lit).
pub(crate) fn connue(racine: &std::path::Path, c: socle::forme::Connue, nom: &str) -> socle::echec::R<bool> {
    use socle::forme::Connue;
    match c {
        Connue::Spectacle => Ok(mur::lu_par_ce_geste(racine).is_some_and(|lu| lu.spectacles.fiches.contains_key(nom))),
        Connue::Rubrique => Ok(mur::lu_par_ce_geste(racine).is_some_and(|lu| match lu.catalogues() {
            Ok(catalogues) => catalogues.connait(nom),
            Err(_) => false,
        })),
        Connue::Contrat => Ok(engagement::stock::Stock::lu_par_ce_geste(racine).is_some_and(|s| s.porte_le_numero(nom))),
    }
}
