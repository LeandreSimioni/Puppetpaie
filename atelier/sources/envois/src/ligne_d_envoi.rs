//! LA LIGNE D'UN ENVOI PAR COURRIEL au journal des envois (`journal`) : les documents du mois, les contrats a la
//! signature, le dossier d'un salarie, la regularisation CASC-SVP, une demande de fiche. Un envoi qui echoue en route
//! note ce qui est quand meme parti.

use droit::contexte::Contexte;
use droit::fiche::Courriel;
use socle::echec::{Classe, R};
use socle::mois::Mois;

use crate::journal::{self, EnRoute, Envoi, Ligne, Version};
use socle::mode::Mode;


/// L'envoi par courriel que `qui` fait du mois `mois`, en mode `reel` (une compagnie fictive aussi) : `versions`, celle de
/// chaque engagement qu'il emporte (`journal::versions_du_mois`).
pub fn par_courriel<D, Rt>(mois: Option<Mois>, qui: &str, accepte: bool, destinataire: &str, reponse: &str, detail: D, versions: Option<Vec<Version>>) -> Envoi<D, Rt> {
    let mut e = Envoi::nouveau(Mode::Reel, qui, accepte, destinataire, reponse, detail);
    e.mois = mois;
    e.versions = versions;
    e
}

/// La ligne d'un envoi par courriel, a la fin de `journal/depots.jsonl`.
pub fn noter(ctx: &Contexte, ligne: Ligne) -> R<Ligne> {
    journal::noter(&ctx.racine, ligne, None, journal::Datation::Maintenant).map_err(|m| m.reclasser(Classe::Disque))
}

/// La ligne d'un envoi qui a echoue en route. Le destinataire est celui des messages REELLEMENT partis (`partis`, vide si
/// aucun) ; l'adresse ou l'envoi a echoue est a part, dans le detail (`echec_a`), avec les partis. Jamais l'expediteur
/// comme destinataire. `detail` : ce que l'envoi garde d'ordinaire ; `sorte`, la ligne de sa sorte. `versions` : celles
/// des engagements des salaries servis avant l'echec ; ce qui a atteint le salarie est parti (`departs_des_lignes`).
/// `echoue` : l'adresse telle que le message l'ecrit (`envoi::ErreurEnvoi`) ; le journal la garde en adresse, et une
/// adresse qui n'en est pas une le refuse.
pub fn noter_echec_d_envoi<D: EnRoute, Rt>(
    ctx: &Contexte,
    sorte: impl FnOnce(Envoi<D, Rt>) -> Ligne,
    mois: Option<Mois>,
    qui: &str,
    partis: &[Courriel],
    echoue: &str,
    message: &str,
    mut detail: D,
    versions: Option<Vec<Version>>,
) -> R<Ligne> {
    detail.coupe(partis.to_vec(), Courriel::lire(echoue)?);
    let reponse = if partis.is_empty() { format!("echec de l'envoi a {} : {}", echoue, message) } else { message.to_string() };
    noter(ctx, sorte(par_courriel(mois, qui, false, &en_liste(partis, ", "), &reponse, detail, versions)))
}

/// Des adresses mises bout a bout, `entre` chacune : le destinataire d'une ligne, une phrase.
pub fn en_liste(adresses: &[Courriel], entre: &str) -> String {
    adresses.iter().map(|a| a.dit()).collect::<Vec<&str>>().join(entre)
}
