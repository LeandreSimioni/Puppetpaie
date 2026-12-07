//! LA CONSULTATION DES ORGANISMES, du cote de la compagnie : le mot de passe de consultation pris au coffre (regle 3 :
//! la releve d'`envois` le recoit), et les clients net-entreprises et Urssaf qu'il ouvre, pour une compagnie au monde
//! (`routes::gestes::releve::a_la_boite`).

use droit::contexte::Contexte;
use envois::releve_retours::{Client, EnvironnementNetEntreprises};
use socle::echec::R;

/// Le mot de passe d'un service, pour une CONSULTATION : l'environnement d'abord, puis le coffre ; `None`
/// quand rien n'est pose. Un coffre qui ne s'ouvre pas est un refus, pas une absence.
pub fn mot_de_passe_de_consultation(ctx: &Contexte, service: &str) -> R<Option<socle::secret::Secret>> {
    let coffre = crate::coffre::Coffre::du_poste(&ctx.racine);
    coffre.lire(service, crate::coffre::CONSULTATION, false, None)
}

/// Le client net-entreprises de la consultation : `None` quand aucun mot de passe n'est pose.
pub fn client_dsn(ctx: &Contexte, environnement: EnvironnementNetEntreprises) -> R<Option<Client>> {
    Ok(mot_de_passe_de_consultation(ctx, "net-entreprises")?.map(|mdp| Client::dsn(ctx, environnement, Some(mdp))))
}

/// Le client Urssaf de la consultation : `None` quand aucun mot de passe n'est pose.
pub fn client_dpae(ctx: &Contexte) -> R<Option<Client>> {
    Ok(mot_de_passe_de_consultation(ctx, "urssaf")?.map(|mdp| Client::dpae(ctx, false, Some(mdp))))
}
