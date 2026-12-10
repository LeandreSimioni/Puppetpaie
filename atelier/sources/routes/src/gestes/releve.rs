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

/// UNE RELEVE RANGEE : la releve, ou ce qui l'a arretee (la boite pas lue, son rangement arrete), et ce que ses suites
/// ont a dire. Ce qui empeche de ranger (le branchement illisible, des suites qui echouent) est l'echec du dehors.
pub(crate) type RelevePosee = R<(R<Releve>, ADire)>;

/// LES RETOURS D'UN CANAL, ou ce qui a empeche de lire ce qu'on allait chercher, qui se dit au rangement. Ranges, ils
/// rendent la releve, et ce qu'elle a a dire, ce qui a empeche de lire la plate-forme en tete.
impl AChercher for R<ALaBoite> {
    type Rapporte = R<Rapporte>;
    type Range = RelevePosee;

    fn aller(self) -> R<Rapporte> { self.map(ALaBoite::aller) }

    fn ranger(ctx: &Contexte, rapporte: R<Rapporte>) -> RelevePosee {
        let branchement = compagnie::bridage::branchement(&ctx.racine)?;
        let rapporte = match rapporte {
            Ok(r) => r,
            Err(e) => return Ok((Err(e), ADire::default())),
        };
        let mut s = Suites::default();
        let r = envois::releve_retours::ranger(ctx, branchement, rapporte, &mut s);
        let faites = crate::gestes::suites::faire(ctx, s)?;
        match r {
            Ok(releve) => {
                let mut dit = ADire { incidents: releve.plateforme_non_lue.clone(), a_faire: Vec::new(), conduites: Vec::new() };
                dit.etendre(faites);
                Ok((Ok(releve), dit))
            }
            Err(e) => Ok((Err(e), faites)),
        }
    }
}

/// La releve rangee pour qui ne distingue pas ce qui l'a arretee de ce qui a empeche de la ranger : l'un et l'autre
/// sont son echec.
pub(crate) fn aplatie(r: RelevePosee) -> R<(Releve, ADire)> {
    let (releve, dit) = r?;
    Ok((releve?, dit))
}

/// LA RELEVE RANGEE (`range`), ou, sans rien rapporte, celle d'une compagnie qui ne va a aucune boite : le simulateur
/// d'une fictive rend les retours des depots joues (`rattacher_simulation`) ; une autre n'a rien a relever.
pub(crate) fn rangee(ctx: &Contexte, range: Option<RelevePosee>) -> R<(Releve, ADire)> {
    if let Some(r) = range {
        return aplatie(r);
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
/// que le rangement a a dire ; aucun bilan cherche (`None`), rien. Une releve arretee se dit en phrase et se note au
/// journal des incidents (`suites::a_dire_du_releve_arrete`) ; ce qui a empeche de la ranger remonte.
pub(crate) fn plateforme_lue(ctx: &Contexte, range: Option<RelevePosee>) -> R<(Option<String>, Vec<String>)> {
    let Some(range) = range else {
        return Ok((None, Vec::new()));
    };
    let (releve, dit) = range?;
    match releve {
        Ok(releve) => {
            // Le rangement dit d'abord ce qui a empeche de lire la plate-forme (`AChercher for R<ALaBoite>`).
            let mut phrases = dit.phrases();
            let reste = phrases.split_off(releve.plateforme_non_lue.len());
            Ok(((!releve.plateforme_non_lue.is_empty()).then(|| releve.plateforme_non_lue.join("; ")), reste))
        }
        Err(e) => {
            let mut phrases = crate::gestes::suites::a_dire_du_releve_arrete(&ctx.racine, "bilans", e).phrases();
            let pourquoi = phrases.remove(0);
            phrases.extend(dit.phrases());
            Ok((Some(pourquoi), phrases))
        }
    }
}
