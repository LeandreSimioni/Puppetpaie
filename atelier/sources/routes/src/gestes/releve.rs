//! LA RELEVE DES RETOURS, du cote de la compagnie : le branchement de la compagnie (`bridage::branchement`), le client
//! de la consultation (`compagnie::consultation`), puis les suites (`suites::faire` : les incidents des retours, le
//! rangement des attestations France Travail). Une releve se fait en trois temps (`envois::releve_retours::relever`) : la
//! preparer et la ranger sont des marches, la demander au reseau n'en est pas une (`ReleveAPorter`).

use droit::contexte::Contexte;
use envois::ordre_signalements::OrdreConnu;
use envois::releve_retours::{CanalDesRetours, Client, EnvironnementNetEntreprises, PlageDuReleve, PlanDuReleve, Preparation, Releve, ReleveLu};
use envois::suites::{ADire, Suites};
use socle::echec::R;
use compagnie::consultation::{client_dpae, client_dsn};

/// Fait les suites d'une releve : la releve, et tout ce qu'elle a a dire, ce qui a empeche de lire la plate-forme en
/// tete.
fn avec_les_suites(ctx: &Contexte, r: R<Releve>, s: Suites) -> R<(Releve, ADire)> {
    let faites = crate::gestes::suites::faire(ctx, s);
    let releve = r?;
    let mut dit = ADire { incidents: releve.plateforme_non_lue.clone(), a_faire: Vec::new(), conduites: Vec::new() };
    dit.etendre(faites?);
    Ok((releve, dit))
}

/// UNE RELEVE PREPAREE, dans une marche (`preparer`) : faite sans reseau, ou a porter au reseau hors de toute marche
/// (`porter`), puis a ranger dans une autre (`ranger`). Ses suites vont de l'une a l'autre.
pub(crate) struct ReleveAPorter {
    preparation: R<Preparation>,
    suites: Suites,
}

/// UNE RELEVE REVENUE DU RESEAU, a ranger (`ranger`) : faite sans lui, ou ce qu'il a repondu.
pub(crate) struct ReleveRevenue {
    revenue: Revenue,
    suites: Suites,
}

enum Revenue {
    Faite(R<Releve>),
    ARanger(PlanDuReleve, ReleveLu),
}

impl Revenue {
    /// Ce qu'une preparation donne, une fois `porter` passe par le reseau.
    fn de(p: R<Preparation>, porter: impl FnOnce(envois::releve_retours::ReleveADemander) -> ReleveLu) -> Revenue {
        match p {
            Err(e) => Revenue::Faite(Err(e)),
            Ok(Preparation::Fait(r)) => Revenue::Faite(Ok(r)),
            Ok(Preparation::ADemander(demande, plan)) => Revenue::ARanger(plan, porter(demande)),
        }
    }

    fn ranger(self, ctx: &Contexte, suites: &mut Suites) -> R<Releve> {
        match self {
            Revenue::Faite(r) => r,
            Revenue::ARanger(plan, lu) => envois::releve_retours::ranger_le_releve(ctx, plan, lu, suites),
        }
    }
}

/// Prepare la releve des retours du canal `canal` : `client` donne, ou celui de la consultation (net-entreprises,
/// l'Urssaf) ; `flux` (la DPAE) : par flux s'il est connu, sinon par plage.
pub(crate) fn preparer(ctx: &Contexte, plage: PlageDuReleve, tout: bool, environnement: EnvironnementNetEntreprises, client: Option<Client>, canal: CanalDesRetours, flux: Option<&envois::retours::IdDeFlux>) -> R<ReleveAPorter> {
    let b = compagnie::bridage::branchement(&ctx.racine)?;
    let client = match (client, canal) {
        (Some(c), _) => Some(c),
        (None, CanalDesRetours::Dsn) => client_dsn(ctx, b, environnement)?,
        (None, CanalDesRetours::Dpae) => client_dpae(ctx, b)?,
    };
    let mut suites = Suites::default();
    let preparation = envois::releve_retours::preparer_le_releve(ctx, b, plage, tout, flux, client, canal, &mut suites);
    Ok(ReleveAPorter { preparation, suites })
}

impl ReleveAPorter {
    /// Le transport de la releve (`Temps::au_reseau`).
    pub(crate) fn porter(self, t: &impl crate::Temps) -> ReleveRevenue {
        ReleveRevenue { revenue: Revenue::de(self.preparation, |d| t.au_reseau(move || d.transporter())), suites: self.suites }
    }
}

/// Releve les retours du canal `canal`, en ses temps `t` : preparer, porter, ranger.
pub(crate) fn relever_en(t: &impl crate::Temps, plage: PlageDuReleve, tout: bool, environnement: EnvironnementNetEntreprises, canal: CanalDesRetours, flux: Option<&envois::retours::IdDeFlux>) -> R<(Releve, ADire)> {
    let a = t.en_marche(|ctx| preparer(ctx, plage, tout, environnement, None, canal, flux))?;
    let r = a.porter(t);
    t.en_marche(|ctx| ranger(ctx, r))
}

/// Range la releve revenue, et fait ses suites.
pub(crate) fn ranger(ctx: &Contexte, r: ReleveRevenue) -> R<(Releve, ADire)> {
    let ReleveRevenue { revenue, mut suites } = r;
    let releve = revenue.ranger(ctx, &mut suites);
    avec_les_suites(ctx, releve, suites)
}

/// Releve les retours du canal `canal` en une marche : preparer, porter, ranger.
pub fn relever_retours(ctx: &Contexte, plage: PlageDuReleve, tout: bool, environnement: EnvironnementNetEntreprises, client: Option<Client>, canal: CanalDesRetours) -> R<(Releve, ADire)> {
    ranger(ctx, preparer(ctx, plage, tout, environnement, client, canal, None)?.porter(&crate::UneMarche(ctx)))
}

/// Releve les retours de la DPAE en une marche : par flux s'il est connu, sinon par plage.
pub fn relever_retours_dpae(ctx: &Contexte, plage: PlageDuReleve, tout: bool, flux: Option<&envois::retours::IdDeFlux>) -> R<(Releve, ADire)> {
    relever_en(&crate::UneMarche(ctx), plage, tout, EnvironnementNetEntreprises::Production, CanalDesRetours::Dpae, flux)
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

/// La plate-forme relevee avant un ordre (`envois::ordre_signalements::relever_la_plateforme`), preparee : ses bilans
/// publies depuis `debut`, par le client de la consultation de `environnement`. Une compagnie fictive (organismes
/// simules, aucune plate-forme) n'a rien a relever : aucune. Les suites vont dans `suites`, que l'appelant fait avec les
/// siennes.
pub(crate) fn preparer_la_plateforme(ctx: &Contexte, environnement: EnvironnementNetEntreprises, debut: socle::paris::Moment, suites: &mut Suites) -> R<Option<ReleveAPorter>> {
    let b = compagnie::bridage::branchement(&ctx.racine)?;
    let client = client_dsn(ctx, b, environnement)?;
    if client.is_none() && b.joue() {
        return Ok(None);
    }
    let preparation = envois::releve_retours::preparer_le_releve(ctx, b, envois::ordre_signalements::plage_de_la_plateforme(debut), false, None, client, CanalDesRetours::Dsn, suites);
    Ok(Some(ReleveAPorter { preparation, suites: Suites::default() }))
}

/// La plate-forme relevee, rangee : ce qui a empeche de la lire, en une phrase ; les suites vont dans `suites`.
pub(crate) fn ranger_la_plateforme(ctx: &Contexte, r: Option<ReleveRevenue>, suites: &mut Suites) -> Option<String> {
    let releve = r?.revenue.ranger(ctx, suites);
    envois::ordre_signalements::plateforme_non_lue(releve, suites)
}

/// Le plus grand ordre de signalement connu (`envois::ordre_signalements::dernier_ordre_connu`), en une marche : le
/// client de la consultation net-entreprises. Ce que la releve et ses suites ont a dire part avec ses avertissements.
pub(crate) fn dernier_ordre_connu(ctx: &Contexte) -> R<OrdreConnu> {
    let b = compagnie::bridage::branchement(&ctx.racine)?;
    let client = client_dsn(ctx, b, EnvironnementNetEntreprises::Production)?;
    let mut s = Suites::default();
    let r = envois::ordre_signalements::dernier_ordre_connu(ctx, b, client, &mut s);
    let faites = crate::gestes::suites::faire(ctx, s)?;
    let mut connu = r?;
    connu.avertissements.extend(faites.phrases());
    Ok(connu)
}
