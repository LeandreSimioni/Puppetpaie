//! LA RELEVE DES RETOURS, du cote de la compagnie, en deux temps (`guichet::Escalier::par_la_boite`) : ce qu'on va
//! chercher (`a_la_boite`), lu dans une marche ; l'aller, hors de toute marche ; puis le rangement, dans une marche qui
//! relit le branchement, et ses suites (`suites::faire`).

use droit::contexte::Contexte;
use envois::branchement::Branchement;
use envois::releve_retours::{ALaBoite, CanalDesRetours, EnvironnementNetEntreprises, PlageDuReleve, Rapporte, Releve};
use envois::suites::{ADire, Suites};
use socle::echec::R;
use compagnie::consultation::{client_dpae, client_dsn};

use crate::guichet::{AChercher, Escalier};

/// LA COMPAGNIE VA-T-ELLE A LA BOITE DU CANAL `canal` ? Le seul juge : son branchement, qui refuse s'il ne se lit pas ;
/// seule une compagnie au monde y va. Elle y cherche les retours de `plage` par le client de sa consultation
/// (net-entreprises dans `environnement` pour la DSN, Urssaf pour la DPAE) ; `flux` : celui d'une DPAE.
pub fn a_la_boite(ctx: &Contexte, plage: PlageDuReleve, tout: bool, environnement: EnvironnementNetEntreprises, canal: CanalDesRetours, flux: Option<envois::retours::IdDeFlux>) -> R<Option<ALaBoite>> {
    if compagnie::bridage::branchement(&ctx.racine)? != Branchement::Monde {
        return Ok(None);
    }
    let client = match canal {
        CanalDesRetours::Dsn => client_dsn(ctx, environnement)?,
        CanalDesRetours::Dpae => client_dpae(ctx)?,
    };
    Ok(Some(ALaBoite { racine: ctx.racine.clone(), client, canal, plage, tout, flux }))
}

/// LES RETOURS D'UN CANAL, ou ce qui a empeche de lire ce qu'on allait chercher, qui se dit au rangement. Ranges, ils
/// rendent la releve, et ce qu'elle a a dire, ce qui a empeche de lire la plate-forme en tete.
impl AChercher for R<ALaBoite> {
    type Rapporte = R<Rapporte>;
    type Range = R<(Releve, ADire)>;

    fn aller(self) -> R<Rapporte> { self.map(ALaBoite::aller) }

    fn ranger(ctx: &Contexte, rapporte: R<Rapporte>) -> R<(Releve, ADire)> {
        let rapporte = rapporte?;
        let branchement = compagnie::bridage::branchement(&ctx.racine)?;
        let mut s = Suites::default();
        let r = envois::releve_retours::ranger(ctx, branchement, rapporte, &mut s);
        let faites = crate::gestes::suites::faire(ctx, s);
        let releve = r?;
        let mut dit = ADire { incidents: releve.plateforme_non_lue.clone(), a_faire: Vec::new(), conduites: Vec::new() };
        dit.etendre(faites?);
        Ok((releve, dit))
    }
}

/// LA RELEVE RANGEE (`range`), ou, sans rien rapporte, celle d'une compagnie qui ne va a aucune boite : le simulateur
/// d'une fictive rend les retours des depots joues (`rattacher_simulation`) ; une autre n'a rien a relever.
pub(crate) fn rangee(ctx: &Contexte, range: Option<R<(Releve, ADire)>>) -> R<(Releve, ADire)> {
    if let Some(r) = range {
        return r;
    }
    let mut releve = Releve::vide();
    let mut dit = ADire::default();
    if compagnie::bridage::branchement(&ctx.racine)? == Branchement::Simulateur {
        (releve.rattaches, dit) = rattacher_simulation(ctx)?;
    }
    Ok((releve, dit))
}

/// RELEVER LES RETOURS de `plage` du canal `canal`, en deux temps (`Escalier::par_la_boite`).
pub fn relever(escalier: &Escalier, plage: PlageDuReleve, tout: bool, environnement: EnvironnementNetEntreprises, canal: CanalDesRetours, flux: Option<envois::retours::IdDeFlux>) -> R<(Releve, ADire)> {
    escalier.par_la_boite(|ctx| Ok(((), a_la_boite(ctx, plage, tout, environnement, canal, flux)?.map(Ok))), |ctx, (), range| rangee(ctx, range))
}

/// Le simulateur rend les retours des depots joues qui les attendent : le nombre de depots completes, et ce que leurs
/// suites ont a dire (une attestation que la paie ne confirme pas, un nom qu'aucune fiche ne porte, un rangement qui
/// echoue).
pub fn rattacher_simulation(ctx: &Contexte) -> R<(usize, ADire)> {
    let mut s = Suites::default();
    let n = envois::releve_retours::rattacher_simulation(ctx, &mut s);
    let faites = crate::gestes::suites::faire(ctx, s)?;
    Ok((n?, faites))
}

/// LES BILANS A CHERCHER avant un ordre, de signalement ou d'essai : ceux publies depuis `debut`, si la compagnie va a la
/// boite (`a_la_boite`). Ils se rangent comme tout retour (`AChercher for R<ALaBoite>`) ; `plateforme_lue` en tire ce que
/// l'ordre en dit.
pub(crate) fn bilans_a_chercher(ctx: &Contexte, environnement: EnvironnementNetEntreprises, debut: socle::paris::Moment) -> R<Option<R<ALaBoite>>> {
    Ok(a_la_boite(ctx, envois::ordre_signalements::plage_des_bilans(debut), false, environnement, CanalDesRetours::Dsn, None)?.map(Ok))
}

/// CE QUE LES BILANS RANGES DISENT A UN ORDRE : ce qui a empeche de lire la plate-forme, en une phrase, et le reste de ce
/// que le rangement a a dire ; aucun bilan cherche (`None`), rien. Un rangement arrete se dit en phrase, et son detail part
/// chez l'editeur par les suites.
pub(crate) fn plateforme_lue(ctx: &Contexte, range: Option<R<(Releve, ADire)>>) -> R<(Option<String>, Vec<String>)> {
    match range {
        None => Ok((None, Vec::new())),
        Some(Ok((releve, dit))) => {
            // Le rangement dit d'abord ce qui a empeche de lire la plate-forme (`AChercher for R<ALaBoite>`).
            let mut phrases = dit.phrases();
            let reste = phrases.split_off(releve.plateforme_non_lue.len());
            Ok(((!releve.plateforme_non_lue.is_empty()).then(|| releve.plateforme_non_lue.join("; ")), reste))
        }
        Some(Err(e)) => {
            let mut s = Suites::default();
            s.arret(&e);
            let faites = crate::gestes::suites::faire(ctx, s)?;
            Ok((Some(e.phrase), faites.phrases()))
        }
    }
}
