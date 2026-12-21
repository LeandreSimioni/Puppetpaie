//! LE RELEVE DES TEXTES chez la DILA, dans `atelier/reference/sources/` : les codes (LEGI), les conventions collectives
//! (KALI), et l'entrepot local des articles qu'ils partagent ; les tables des missions a l'etranger de la DGFiP ; les
//! tables livrees tirees d'un texte depose entier.

pub mod codes;
pub mod conventions;
pub mod entrepot_dila;
pub mod kali;
pub mod missions;
pub mod tables_livrees;
pub mod texte_kali;

/// LE PLUS ANCIEN JOUR D'UNE VALEUR DU BAREME LIVRE, tel que sa lecture a `jour` le voit (`droit::forme_bareme::
/// jours_du_bareme`) : ce qu'un releve garde pour les paies part de lui.
pub fn plus_ancien_jour_du_bareme(jour: &socle::date::Jour) -> socle::echec::R<socle::date::Jour> {
    droit::forme_bareme::jours_du_bareme(jour)??.first().copied().ok_or_else(|| socle::refus!("Le barème livré n'a aucune valeur."))
}
