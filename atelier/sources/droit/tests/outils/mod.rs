//! Les aides des tests du droit : les references typees, lues par la porte du socle (`typee`) ; le jour et le mois que
//! le test ecrit, lus par leur forme.

pub mod typee;

/// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
pub fn le_jour(ecrit: &str) -> socle::date::Jour {
    socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
}

/// L'annee que le test ecrit (`AAAA`), lue par sa forme.
pub fn l_annee(ecrit: &str) -> socle::mois::Annee {
    socle::forme::lire_texte(ecrit, "l'annee du test").unwrap()
}

/// Le mois que le test ecrit (`AAAA-MM`), lu par sa forme.
pub fn le_mois(ecrit: &str) -> socle::mois::Mois {
    socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le mois du test").unwrap()
}

/// La duree que `texte` ecrit comme une donnee (`{"mois":6}`, `{"jours":365}`).
fn duree<D: socle::valeur_de_texte::ValeurDeTexte>(texte: &str) -> D {
    socle::forme::lire_texte::<socle::valeur_de_texte::Lue<D>>(texte, "la duree du test").unwrap().0
}

/// `n` mois.
pub fn mois(n: u32) -> socle::date::Duree<socle::date::EnMois> {
    duree(&format!("{{\"mois\":{}}}", n))
}

/// `n` jours.
pub fn jours(n: u32) -> socle::date::Duree<socle::date::EnJours> {
    duree(&format!("{{\"jours\":{}}}", n))
}
