//! LES PORTES DE L'ACTE REEL, du cote de la compagnie : la preuve qu'un humain veut cet acte, maintenant (le mot de passe
//! du logiciel, retape), la version exigee qui attend d'etre appliquee, et le secret de l'organisme pour un depot, pris
//! au coffre seulement une fois la preuve verifiee. Un depot, un envoi, une signature passent tous par ici.

use socle::echec::Classe;

use droit::contexte::Contexte;
use socle::echec::{erreur, R};
use crate::demande::DemandeDuMotDePasse;

/// `Preuve` : ce qui prouve qu'un humain veut CET acte, MAINTENANT. Le mot de passe DU LOGICIEL, retape.
#[derive(Default, Clone)]
pub struct Preuve {
    pub motdepasse: Option<socle::secret::Secret>,
    /// La preuve deja donnee pour ce geste (sa forme), quand un acte en emporte d'autres : la demande de taux de PAS part
    /// avec la DPAE sous la meme preuve, sans redemander. Jamais lue d'une charge.
    pub donnee: Option<String>,
}

impl Preuve {
    /// La preuve que la charge d'un acte porte : le mot de passe du logiciel tape pour lui (vide : rien n'a ete tape).
    pub fn du_mot_de_passe(motdepasse: Option<socle::secret::Secret>) -> Preuve {
        Preuve { motdepasse: motdepasse.filter(|m| !m.devoiler().is_empty()), ..Preuve::default() }
    }
}

// -------------------------------------------------------------------- la cle d'un agent

thread_local! {
    /// La cle qu'un agent presente pour la route en cours sur ce fil (`avec_la_cle_d_un_agent`).
    static CLE_PRESENTEE: std::cell::RefCell<Option<socle::secret::Secret>> = const { std::cell::RefCell::new(None) };
}

/// LA CLE QU'UN AGENT PRESENTE, LE TEMPS D'UNE ROUTE : le serveur d'outils (`routes::mcp`) la tient de l'application de
/// l'agent, dont les autorisations, que la personne regle, disent si elle demande avant chaque appel ; la fenetre la recoit avec la demande qu'il lui relaie.
/// Elle vaut pour `faire` seul, puis s'oublie, quoi qu'il arrive : rien d'autre sur ce fil ne s'en prevaut.
pub fn avec_la_cle_d_un_agent<T>(cle: Option<socle::secret::Secret>, faire: impl FnOnce() -> T) -> T {
    struct Oubli;
    impl Drop for Oubli {
        fn drop(&mut self) {
            CLE_PRESENTEE.with(|c| *c.borrow_mut() = None);
        }
    }
    CLE_PRESENTEE.with(|c| *c.borrow_mut() = cle);
    let _oubli = Oubli;
    faire()
}

/// La cle qu'un agent presente pour la route en cours, s'il en presente une (le relais vers la fenetre la porte).
pub fn cle_presentee() -> Option<socle::secret::Secret> {
    CLE_PRESENTEE.with(|c| c.borrow().clone())
}

/// UN AGENT PROUVE-T-IL CET ACTE PAR SA CLE ? Aucune cle presentee : non, la preuve se demande comme d'habitude. Une cle
/// presentee qui n'est pas celle du coffre, ou sans cle posee, se refuse : l'agent dit a la personne quoi corriger.
#[cfg(not(feature = "atelier"))]
fn prouve_par_la_cle_d_un_agent(ctx: &Contexte) -> R<bool> {
    let Some(cle) = cle_presentee() else { return Ok(false) };
    let coffre = crate::coffre::Coffre::du_poste(&ctx.racine);
    if !coffre.pose(crate::coffre::CLE_D_UN_AGENT)? {
        return Err(erreur(Classe::PreuveInsuffisante, "L'agent présente une clé, mais aucune n'est posée dans Configuration › Mots de passe › Clé d'un agent. Rien n'est parti."));
    }
    if !coffre.cle_d_un_agent_juste(&cle)? {
        return Err(erreur(Classe::PreuveInsuffisante, "La clé que l'agent présente n'est pas celle posée dans Configuration › Mots de passe › Clé d'un agent. Rien n'est parti."));
    }
    Ok(true)
}

// -------------------------------------------------------------------- la preuve

/// La raison pour laquelle une version telechargee et pas encore appliquee est
/// indispensable avant de declarer ; `None` : aucune ne l'est. Une version illisible se refuse (`VersionDuLogiciel`) ;
/// le binaire de l'atelier ne la lit pas : il refuse tout acte reel avant (`refus_atelier`).
/// La version prete est celle de l'INSTALLATION (`<installation>/logiciel/donnees` = `socle::fichiers::dossier_du_code`).
#[cfg(not(feature = "atelier"))]
fn exigee_en_attente() -> R<Option<String>> {
    let code = socle::fichiers::dossier_du_code().parent().map(std::path::Path::to_path_buf).ok_or_else(|| erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : le dossier des données livrées n'est dans aucun dossier."))?;
    let Some(p) = crate::maj::prete(&code.join(".."))? else { return Ok(None) };
    let (exigee, version) = (p.exigee, p.version);
    if exigee.is_empty() || !version.plus_recente_que(&crate::maj::courante(&code).map_err(|e| e.reclasser(Classe::Illisible))?) {
        return Ok(None);
    }
    Ok(Some(format!(
        "la version {} est indispensable avant de declarer ({}) : fermez et rouvrez PuppetPaie, elle s'appliquera au demarrage",
        version, exigee
    )))
}

/// UN HUMAIN DOIT-IL TAPER LE MOT DE PASSE DU LOGICIEL pour cet acte réel, avant qu'il se prépare ? Oui quand rien ne le
/// prouve déjà (`preuve` sans forme ni mot de passe) et que l'acte part pour de bon : une compagnie fictive n'a rien à
/// prouver, et le binaire de l'atelier refuse tout acte réel sans rien demander (`verifier_preuve`). Ce que la preuve
/// refuserait quoi qu'on tape (`refus_avant_la_preuve`) se refuse ici, à sa place, sans rien faire taper. Le mot de passe
/// se tape alors hors de toute marche (`routes::guichet`), et l'acte se prépare avec lui.
pub fn a_taper(ctx: &Contexte, preuve: Option<&Preuve>) -> R<bool> {
    if cfg!(feature = "atelier") {
        return Ok(false);
    }
    if preuve.is_some_and(|p| p.donnee.is_some() || p.motdepasse.as_ref().is_some_and(|m| !m.devoiler().is_empty())) {
        return Ok(false);
    }
    if crate::bridage::branchement(&ctx.racine)?.joue() {
        return Ok(false);
    }
    #[cfg(not(feature = "atelier"))]
    refus_avant_la_preuve(ctx)?;
    #[cfg(not(feature = "atelier"))]
    if prouve_par_la_cle_d_un_agent(ctx)? {
        return Ok(false);
    }
    Ok(true)
}

/// CE QUE LA PREUVE D'UN ACTE REEL REFUSE QUOI QU'ON TAPE : une version exigée qui attend d'être appliquée (l'ancienne
/// ferait une déclaration fausse), un coffre sans mot de passe du logiciel posé.
#[cfg(not(feature = "atelier"))]
fn refus_avant_la_preuve(ctx: &Contexte) -> R<()> {
    if let Some(presse) = exigee_en_attente()? {
        return Err(erreur(Classe::VersionExigee, format!("Rien n'est parti : {}.", presse)));
    }
    if !crate::coffre::Coffre::du_poste(&ctx.racine).ouverture_exigee()? {
        return Err(erreur(
            Classe::PreuveInsuffisante,
            "Aucun mot de passe du logiciel n'est posé : rien ne peut partir en réel. Le poser d'abord : la fenêtre PuppetPaie le demande à sa première ouverture. Rien n'est parti.",
        ));
    }
    Ok(())
}

/// La forme de preuve retenue, ou un refus. Aucun acte sans elle.
/// LA REGLE : LE MOT DE PASSE DU LOGICIEL, toujours -- le mois recopie seul n'a jamais prouve qu'un humain
/// etait la. Un booleen « confirme=True » venu du front ne prouve rien du tout.
///
/// TROIS FACONS DE LE PROUVER, et aucune autre : le mot de passe que la fenetre ou la page a fait taper et qui
/// arrive dans la charge (`Preuve`) ; la cle d'un agent, posee au coffre avec ce mot de passe et presentee par le serveur
/// d'outils selon les autorisations que la personne regle dans l'application de l'agent (`avec_la_cle_d_un_agent`) ; sinon LE MOTEUR LE
/// DEMANDE LUI-MEME (`demande::autoriser_acte` : fenetre, terminal, ou refus). Ni la seance (`garder_ouverture`), ni `PUPPETPAIE_MOTDEPASSE`, ni le mot de passe retenu pour ouvrir le
/// coffre ne prouvent quoi que ce soit : ils ouvrent, ils n'autorisent pas. `demande` dit a l'humain quel mot de passe, de
/// qui, pour quel geste ; un mot de passe refuse se dit avec ses mots.
pub fn verifier_preuve(ctx: &Contexte, preuve: Option<&Preuve>, demande: &DemandeDuMotDePasse) -> R<String> {
    // Le binaire de l'ATELIER refuse tout acte reel, avant toute autre question (`atelier::redirection`). Un depot reel, un envoi,
    // une signature passent tous par ici.
    if let Some(forme) = preuve.and_then(|p| p.donnee.clone()) {
        return Ok(forme);
    }
    #[cfg(feature = "atelier")]
    return refus_atelier(ctx, preuve, demande);
    #[cfg(not(feature = "atelier"))]
    verifier_preuve_du_logiciel(ctx, preuve, demande)
}

#[cfg(feature = "atelier")]
fn refus_atelier(ctx: &Contexte, _preuve: Option<&Preuve>, _demande: &DemandeDuMotDePasse) -> R<String> {
    // UNE COMPAGNIE FICTIVE AUX ENVOIS SIMULES : son « acte reel » est joue (`FICTIF-…`), rien ne part -- comme dans le
    // binaire livre (`verifier_preuve_du_logiciel`). Le banc d'essai en vit : l'horloge y depose la DSN et la DPAE
    // « en reel ». Toute autre compagnie : refuse, mot de passe ou non (la commande `signatures` fait de meme).
    if crate::bridage::branchement(&ctx.racine)?.joue() {
        return Ok("fictive".into());
    }
    Err(erreur(Classe::ActeReelRefuse, envois::redirection::REFUS_ACTE_REEL.to_string()))
}

#[cfg(not(feature = "atelier"))]
fn verifier_preuve_du_logiciel(ctx: &Contexte, preuve: Option<&Preuve>, demande: &DemandeDuMotDePasse) -> R<String> {
    // LA COMPAGNIE FICTIVE : rien ne part, il n'y a rien a prouver.
    if crate::bridage::branchement(&ctx.racine)?.joue() {
        return Ok("fictive".into());
    }
    refus_avant_la_preuve(ctx)?;
    let coffre = crate::coffre::Coffre::du_poste(&ctx.racine);
    let Some(preuve) = preuve.filter(|p| p.motdepasse.as_ref().is_some_and(|m| !m.devoiler().is_empty())) else {
        // Rien n'a ete tape pour cette charge : la cle d'un agent, que la personne a laisse faire dans son application ;
        // sinon c'est le moteur qui demande, a un humain, ou il refuse.
        if prouve_par_la_cle_d_un_agent(ctx)? {
            return Ok("clé d'un agent".into());
        }
        return match crate::demande::autoriser_acte(&ctx.racine, demande) {
            crate::demande::Verdict::Accepte => Ok("mot de passe du logiciel".into()),
            crate::demande::Verdict::Refuse(e) => Err(e.reclasser(Classe::PreuveInsuffisante)),
        };
    };
    // Aucun mot de passe tape n'ouvre rien.
    let ouvre = preuve.motdepasse.as_ref().map(|m| coffre.verifier_ouverture(m)).transpose()?;
    if ouvre != Some(true) {
        return Err(erreur(Classe::PreuveInsuffisante, demande.refus("Rien n'est parti.")));
    }
    Ok("mot de passe du logiciel".into())
}

// ------------------------------------------------------------ le secret de l'organisme

/// Le secret de l'organisme -- l'environnement d'abord (quelqu'un l'a tape dans une
/// fenetre, il vaut confirmation), puis le coffre. Ce qui autorise a y puiser pour un depot REEL, c'est la
/// preuve verifiee juste avant par l'appelant. Ce qui SORT d'ici est un secret : il va directement au client.
pub fn motdepasse_organisme(ctx: &Contexte, service: &str, ouverture: Option<&socle::secret::Secret>) -> R<Option<socle::secret::Secret>> {
    let coffre = crate::coffre::Coffre::du_poste(&ctx.racine);
    if !coffre.disponible(service)? {
        return Err(erreur(
            Classe::Refuse,
            format!("Mot de passe {} absent : ni dans l'environnement, ni au coffre.\n  route coffre-poser, service {}", service, service),
        ));
    }
    coffre.lire(service, crate::coffre::DEPOT, true, ouverture)
}
