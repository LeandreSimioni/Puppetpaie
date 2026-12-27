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

// -------------------------------------------------------------------- la preuve

/// La raison pour laquelle une version telechargee et pas encore appliquee est
/// indispensable avant de declarer ; `None` : aucune ne l'est. Une version illisible se refuse (`VersionDuLogiciel`) ;
/// le binaire de l'atelier ne la lit pas : il refuse tout acte reel avant (`refus_atelier`).
/// La version prete est celle de l'INSTALLATION (`<installation>/logiciel/donnees` = `disque::fichiers::dossier_du_code`).
#[cfg(not(feature = "atelier"))]
fn exigee_en_attente() -> R<Option<String>> {
    let code = disque::fichiers::dossier_du_code().parent().map(std::path::Path::to_path_buf).ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Le dossier des données livrées n'est dans aucun dossier.")))?;
    let Some(p) = crate::maj::prete(&code.join(".."))? else { return Ok(None) };
    let (exigee, version) = (p.exigee, p.version);
    if exigee.is_empty() || !version.plus_recente_que(&crate::maj::courante(&code).map_err(|e| e.reclasser(Classe::Illisible))?) {
        return Ok(None);
    }
    Ok(Some(format!(
        "la version {} est indispensable avant de déclarer ({}) : fermez et rouvrez PuppetPaie, elle s'appliquera au démarrage",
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
    if crate::demo::branchement(&ctx.racine)?.joue() {
        return Ok(false);
    }
    #[cfg(not(feature = "atelier"))]
    refus_avant_la_preuve(ctx)?;
    #[cfg(not(feature = "atelier"))]
    if crate::coffre::Coffre::du_poste(&ctx.racine).actes_sans_mot_de_passe()? {
        return Ok(false);
    }
    Ok(true)
}

/// CE QUE LA PREUVE D'UN ACTE REEL REFUSE QUOI QU'ON TAPE : une version exigée qui attend d'être appliquée (l'ancienne
/// ferait une déclaration fausse), un coffre sans mot de passe du logiciel posé.
#[cfg(not(feature = "atelier"))]
fn refus_avant_la_preuve(ctx: &Contexte) -> R<()> {
    if let Some(presse) = exigee_en_attente()? {
        return Err(erreur(Classe::VersionExigee, socle::mots!("Rien n'est parti : {}.", presse)));
    }
    if !crate::coffre::Coffre::du_poste(&ctx.racine).ouverture_exigee()? {
        return Err(erreur(
            Classe::PreuveInsuffisante,
            socle::mots!("Aucun mot de passe du logiciel n'est posé : rien ne peut partir en réel. Le poser d'abord : la fenêtre PuppetPaie le demande à sa première ouverture. Rien n'est parti."),
        ));
    }
    Ok(())
}

/// La forme de preuve retenue, ou un refus. Aucun acte sans elle.
/// LA REGLE : LE MOT DE PASSE DU LOGICIEL, toujours -- le mois recopie seul n'a jamais prouve qu'un humain
/// etait la. Un booleen « confirme=True » venu du front ne prouve rien du tout.
///
/// TROIS FACONS DE LE PROUVER, et aucune autre : le mot de passe que la fenetre ou la page a fait taper et qui
/// arrive dans la charge (`Preuve`) ; le choix de ne plus le demander, que la compagnie a fait avec ce mot de passe et que
/// le coffre ouvert scelle (`Coffre::actes_sans_mot_de_passe`), pour qui que ce soit qui clique ; sinon LE MOTEUR LE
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
    if crate::demo::branchement(&ctx.racine)?.joue() {
        return Ok("fictive".into());
    }
    Err(erreur(Classe::ActeReelRefuse, envois::redirection::REFUS_ACTE_REEL.to_string()))
}

#[cfg(not(feature = "atelier"))]
fn verifier_preuve_du_logiciel(ctx: &Contexte, preuve: Option<&Preuve>, demande: &DemandeDuMotDePasse) -> R<String> {
    // LA COMPAGNIE FICTIVE : rien ne part, il n'y a rien a prouver.
    if crate::demo::branchement(&ctx.racine)?.joue() {
        return Ok("fictive".into());
    }
    refus_avant_la_preuve(ctx)?;
    let coffre = crate::coffre::Coffre::du_poste(&ctx.racine);
    let Some(preuve) = preuve.filter(|p| p.motdepasse.as_ref().is_some_and(|m| !m.devoiler().is_empty())) else {
        // Rien n'a ete tape pour cette charge : la compagnie a choisi de ne plus le demander (Configuration › Mots de
        // passe) ; sinon c'est le moteur qui demande, a un humain, ou il refuse.
        if coffre.actes_sans_mot_de_passe()? {
            return Ok("sans mot de passe, choisi par la compagnie".into());
        }
        return match crate::demande::autoriser_acte(&ctx.racine, demande) {
            crate::demande::Verdict::Accepte => Ok("mot de passe du logiciel".into()),
            crate::demande::Verdict::Refuse(e) => Err(e.reclasser(Classe::PreuveInsuffisante)),
        };
    };
    // Aucun mot de passe tape n'ouvre rien.
    let ouvre = preuve.motdepasse.as_ref().map(|m| coffre.verifier_ouverture(m)).transpose()?;
    if ouvre != Some(true) {
        return Err(erreur(Classe::PreuveInsuffisante, demande.refus(&socle::mots!("Rien n'est parti."))));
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
        // L'organisme se nomme comme l'ecran des mots de passe le nomme (`coffre::SERVICES`).
        let Some(s) = crate::coffre::SERVICES.iter().find(|s| s.nom == service) else {
            return Err(erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Le service « {} » n'est pas au coffre."), service)));
        };
        return Err(erreur(Classe::Refuse, format!(concat!("Le mot de passe {} n'est pas posé : le poser dans ", droit::page!(MotsDePasse), ". Rien n'est parti."), s.libelle)));
    }
    coffre.lire(service, crate::coffre::DEPOT, true, ouverture)
}
