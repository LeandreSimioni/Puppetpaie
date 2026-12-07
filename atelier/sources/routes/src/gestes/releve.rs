//! LA RELEVE DES RETOURS, du cote de la compagnie, en deux temps (`AGENTS.md`, « Une marche après l'autre ») : ce qu'on
//! va chercher (`a_la_boite`, `bilans_a_chercher` : le branchement de la compagnie, `bridage::branchement`, et le client
//! de la consultation, `compagnie::consultation`), lu dans une marche ; l'aller, hors de toute marche
//! (`envois::releve_retours::ALaBoite::aller`) ; puis le rangement, dans une marche qui relit le branchement, et ses
//! suites (`ranger`, `suites::faire` : les incidents des retours, le rangement des attestations France Travail).

use droit::contexte::Contexte;
use envois::branchement::Branchement;
use envois::ordre_signalements::OrdreConnu;
use envois::releve_retours::{ALaBoite, CanalDesRetours, Courrier, EnvironnementNetEntreprises, PlageDuReleve, Releve};
use envois::suites::{ADire, Suites};
use socle::echec::R;
use compagnie::consultation::{client_dpae, client_dsn};

/// CE QU'ON VA CHERCHER A LA BOITE DU CANAL `canal` pour la compagnie `ctx` : son branchement, et le client de sa
/// consultation (net-entreprises dans `environnement` pour la DSN, Urssaf pour la DPAE) ; `flux` : le flux d'une DPAE.
pub fn a_la_boite(ctx: &Contexte, plage: PlageDuReleve, tout: bool, environnement: EnvironnementNetEntreprises, canal: CanalDesRetours, flux: Option<envois::retours::IdDeFlux>) -> R<ALaBoite> {
    let branchement = compagnie::bridage::branchement(&ctx.racine)?;
    let client = match canal {
        CanalDesRetours::Dsn => client_dsn(ctx, branchement, environnement)?,
        CanalDesRetours::Dpae => client_dpae(ctx, branchement)?,
    };
    Ok(ALaBoite { racine: ctx.racine.clone(), branchement, client, canal, plage, tout, flux })
}

/// RANGE CE QU'ON A RAPPORTE DE LA BOITE (`envois::releve_retours::ranger`), dans la marche de l'appelant, sur le
/// branchement qu'elle lit, et fait ses suites : la releve, et tout ce qu'elle a a dire, ce qui a empeche de lire la
/// plate-forme en tete.
pub fn ranger(ctx: &Contexte, courrier: Courrier) -> R<(Releve, ADire)> {
    let branchement = compagnie::bridage::branchement(&ctx.racine)?;
    let mut s = Suites::default();
    let r = envois::releve_retours::ranger(ctx, branchement, courrier, &mut s);
    let faites = crate::gestes::suites::faire(ctx, s);
    let releve = r?;
    let mut dit = ADire { incidents: releve.plateforme_non_lue.clone(), a_faire: Vec::new(), conduites: Vec::new() };
    dit.etendre(faites?);
    Ok((releve, dit))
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

/// LA COMPAGNIE VA-T-ELLE A UNE BOITE ? Son branchement (`bridage::branchement`), lu dans la marche de l'appelant : une
/// compagnie qui n'envoie rien au monde (fictive, ajoutee) n'a aucun aller a faire, et son geste se fait dans cette
/// marche. Un branchement qui ne se lit pas va a la boite (`a_la_boite`), qui le relit et en dit le refus.
pub(crate) fn va_a_une_boite(ctx: &Contexte) -> bool {
    !matches!(compagnie::bridage::branchement(&ctx.racine), Ok(b) if b != Branchement::Monde)
}

/// LES BILANS A CHERCHER avant un ordre : ceux publies depuis `debut` (`envois::ordre_signalements::plage_des_bilans`),
/// par le client de la consultation de `environnement`.
pub(crate) fn bilans_a_chercher(ctx: &Contexte, environnement: EnvironnementNetEntreprises, debut: socle::paris::Moment) -> R<ALaBoite> {
    a_la_boite(ctx, envois::ordre_signalements::plage_des_bilans(debut), false, environnement, CanalDesRetours::Dsn, None)
}

/// Les bilans d'avant le prochain signalement : ceux des trois mois que la plate-forme garde
/// (`envois::ordre_signalements::depuis_trois_mois`), en production.
pub(crate) fn bilans_du_signalement(ctx: &Contexte) -> R<ALaBoite> {
    bilans_a_chercher(ctx, EnvironnementNetEntreprises::Production, envois::ordre_signalements::depuis_trois_mois()?)
}

/// RANGE LES BILANS RAPPORTES (`envois::ordre_signalements::ranger_les_bilans`), dans la marche de l'appelant, sur le
/// branchement qu'elle lit ; leurs suites vont dans `suites`. Ce qui a empeche de lire la plate-forme, en une phrase.
pub(crate) fn ranger_les_bilans(ctx: &Contexte, courrier: Courrier, suites: &mut Suites) -> R<Option<String>> {
    let branchement = compagnie::bridage::branchement(&ctx.racine)?;
    Ok(envois::ordre_signalements::ranger_les_bilans(ctx, branchement, courrier, suites))
}

/// Le plus grand ordre de signalement connu (`envois::ordre_signalements::dernier_ordre_connu`), les bilans rapportes
/// ranges d'abord. Ce que leur rangement et ses suites ont a dire part avec ses avertissements.
pub(crate) fn dernier_ordre_connu(ctx: &Contexte, bilans: Courrier) -> R<OrdreConnu> {
    let mut s = Suites::default();
    let pas_lue = ranger_les_bilans(ctx, bilans, &mut s)?;
    let r = envois::ordre_signalements::dernier_ordre_connu(ctx, pas_lue);
    let faites = crate::gestes::suites::faire(ctx, s)?;
    let mut connu = r?;
    connu.avertissements.extend(faites.phrases());
    Ok(connu)
}
