//! `moteur route` : la demande sur l'entree standard, la reponse de l'enveloppe des routes (`routes::enveloppe::Reponse`)
//! en une ligne de JSON sur la sortie standard (`--texte` : ses phrases ; `--chrono` : le geste mesure, sur la sortie
//! d'erreur) ; un refus sort en code 1. Et ce dont les routes
//! ont besoin pour lire la compagnie (`contexte`).

use std::io::Read;
use std::path::PathBuf;

use droit::contexte::Contexte;
use socle::echec::{Classe, R};
use socle::fichiers::dossier_du_code;
use socle::ligne::Argument;

use crate::catalogue::Route;
use crate::enveloppe::{Options, Refus, Reponse};

/// Les options de `moteur route` (`--racine R`, `--date D`), en leur forme. `None` : la commande est mal dite (usage) ;
/// une date qui ne se lit pas refuse la route (`Illisible`), rien ne s'ecrit.
fn options(args: &[&Argument]) -> Option<R<Options>> {
    let mut o = Options { au_terminal: true, ..Options::sans_compagnie() };
    let mut i = 0;
    while i < args.len() {
        let valeur = args.get(i + 1)?;
        match args[i].texte() {
            // Un chemin relatif se lit depuis le dossier courant, une fois ici : toute route recoit le meme chemin absolu.
            "--racine" => match Some(PathBuf::from(valeur.texte())).filter(|r| !r.as_os_str().is_empty()).map(|r| std::path::absolute(&r).map_err(|e| socle::echec::du_disque(&r, &e))).transpose() {
                Ok(r) => o.racine = r,
                Err(e) => return Some(Err(e)),
            },
            "--date" => match valeur.jour() {
                Ok(d) => o.date = Some(d),
                Err(m) => return Some(Err(m.reclasser(Classe::Illisible))),
            },
            _ => return None,
        }
        i += 2;
    }
    Some(Ok(o))
}

/// La compagnie d'une commande : `--racine` (toujours pose par la fenetre), sinon, a la ligne de
/// commande seulement, `PUPPETPAIE_DONNEES` (`moteur route` lance a la main ou par un test).
pub(crate) fn racine_de(o: &Options) -> PathBuf {
    match (&o.racine, std::env::var("PUPPETPAIE_DONNEES")) {
        (Some(r), _) => r.clone(),
        (None, Ok(e)) if !e.is_empty() => PathBuf::from(e),
        (None, _) => dossier_du_code(),
    }
}

/// La route nomme-t-elle une compagnie (`--racine`, ou `PUPPETPAIE_DONNEES`) ?
pub(crate) fn compagnie_nommee(o: &Options) -> bool {
    o.racine.is_some() || matches!(std::env::var("PUPPETPAIE_DONNEES"), Ok(e) if !e.is_empty())
}

/// LA COMPAGNIE `racine` S'OUVRE-T-ELLE ? Comme la fenetre a l'ouverture (`moteur::interface`, `prendre`) : une compagnie
/// bridee ou fictive, ou sans mot de passe du logiciel pose, s'ouvre telle quelle ; un coffre deja ouvert (la seance, l'ancienne
/// cle du poste) aussi ; sinon le moteur demande le mot de passe a un humain, une fois, et la seance (12 h) garde la
/// compagnie ouverte pour les routes suivantes. Refuse, rien ne se sert.
fn ouvrir_la_compagnie(racine: &std::path::Path) -> R<()> {
    if compagnie::bridage::est_bride() || compagnie::installation::est_fictive(racine)? {
        return Ok(());
    }
    let coffre = compagnie::coffre::Coffre::du_poste(racine);
    if !coffre.ouverture_exigee()? || coffre.est_ouvert()? {
        return Ok(());
    }
    match compagnie::demande::ouvrir_seance(racine, &crate::coffre::qui_ouvre(racine)?) {
        compagnie::demande::Verdict::Accepte => Ok(()),
        compagnie::demande::Verdict::Refuse(e) => Err(e),
    }
}

/// La compagnie de la route, au jour de la route. UNE REPRISE DU DRIVE PAS FINIE N'EST PAS ENCORE UNE COMPAGNIE
/// (`installation::en_reprise`) : aucune route ne s'y sert, sinon elle y ecrirait en passant et la suite de la reprise se
/// refuserait (« dossier non vide ») ; c'est ici, la ou toute route prend sa compagnie, que cela se refuse.
pub(crate) fn contexte(o: &Options) -> R<Contexte> {
    let racine = racine_de(o);
    if compagnie::installation::en_reprise(&racine) {
        return Err(socle::echec::erreur(socle::echec::Classe::Refuse, "Cette compagnie est en cours de reprise : finir ou abandonner la reprise d'abord."));
    }
    mur::contexte(&racine, o.date)
}

/// LA COMPAGNIE QU'OUVRE LA ROUTE `route` (servie par la porte, `servir`, ou pour le tableau de
/// l'administrateur, `etat_garde::tableau`) : ce que ses fiches portent et ne lisent pas part chez l'editeur, une fois par chose (`non_lus`) ; puis le
/// barrage d'une valeur a saisir de nouveau (`redire::barrage`) : une route que sa fiche ne dit pas servie refuse.
pub(crate) fn contexte_de_la_route(o: &Options, route: crate::catalogue::Route) -> R<Contexte> {
    let ctx = contexte(o)?;
    crate::non_lus::noter(&ctx);
    crate::redire::barrage(&ctx, route)?;
    Ok(ctx)
}

/// `moteur route [--racine R] [--date D] [--texte] [--chrono]` : la demande sur l'entree standard. `None` : usage.
/// `--chrono` ecrit en plus, sur la sortie d'erreur, la duree du geste, de ses etapes et ses compteurs
/// (`socle::compteurs`) ; la reponse ne change pas.
///
/// UN ACTE REEL PAR `moteur route` : la demande du mot de passe du logiciel est celle du moteur (`demande::Reel` : sa
/// fenetre, sinon le terminal de l'humain, sans echo, sinon un refus). L'entree standard est celle d'un programme (un LLM,
/// un script) : aucun secret ne s'y lit, ils sont retires de la charge (`Charge::sans_les_secrets`) et la route les demande a un humain.
pub fn commande(quoi: &str, args: &[Argument]) -> Option<std::process::ExitCode> {
    if quoi != "route" {
        return None;
    }
    let texte_seul = args.iter().any(|a| a.texte() == "--texte");
    let chrono = args.iter().any(|a| a.texte() == "--chrono");
    let args: Vec<&Argument> = args.iter().filter(|a| !matches!(a.texte(), "--texte" | "--chrono")).collect();
    // Les referentiels : ceux de l'installation du programme, comme pour toute autre entree ; un dossier du code qui ne se
    // trouve pas refuse la route.
    let lues = options(&args)?
        .and_then(|o| compagnie::installation::fixer_le_code().map(|()| o))
        .and_then(|o| compagnie::demande::canal_de_la_route(&racine_de(&o)).map(|canal| (o, canal)));
    let mut entree = String::new();
    let lue = std::io::stdin().read_to_string(&mut entree);
    let (o, canal) = match lues {
        Ok(lu) => lu,
        Err(e) => {
            // Une date qui ne se lit pas, ou le dossier du code introuvable : la route ne se sert pas, sa reponse est le
            // refus qui le dit.
            let refusee = Reponse::refusee(Refus::de(None, e));
            if texte_seul {
                dire_sans_ligne!("{}", refusee.en_texte(""));
            } else {
                dire!("{}", en_ascii(&refusee.en_json()));
            }
            return Some(std::process::ExitCode::FAILURE);
        }
    };
    // `--date D` est l'aujourd'hui de la route : le jour du contexte, et celui de l'horloge (`socle::temps`, le jour pose)
    // qui date ce qu'elle ecrit. Une seule horloge : chaque ligne du journal porte le jour de la route.
    if let Some(d) = o.date {
        std::env::set_var("PUPPETPAIE_AUJOURDHUI", d.iso());
    }
    let _canaux = compagnie::demande::installer(canal);
    // LA COMPAGNIE S'OUVRE PAR SON MOT DE PASSE, comme dans la fenetre (`interface::prendre`) : une seule fois, puis la seance la
    // garde ouverte ; un acte reel le redemande toujours.
    let ouverte = if compagnie_nommee(&o) { ouvrir_la_compagnie(&racine_de(&o)) } else { Ok(()) };
    // Une demande qui ne se lit pas n'a pas de route : sa reponse est le refus qui le dit.
    let (nom, reponse) = match (lue, ouverte) {
        (Err(e), _) => (None, Reponse::refusee(Refus::nouveau(Classe::DemandeIllisible, format!("L'entrée standard ne se lit pas : {}.", e)))),
        (Ok(_), Err(e)) => (None, Reponse::refusee(Refus::de(None, e))),
        (Ok(_), Ok(())) => crate::commande_et_route(&o, entree.trim_start_matches('\u{feff}')),
    };
    // LE GESTE DE LA ROUTE, MESURE (`--chrono`) : ses compteurs, lus avant toute autre route du processus.
    let compteurs = socle::compteurs::du_dernier_geste();
    // LE MESSAGE AU DEVELOPPEUR PART AUSSITOT, comme la fenetre le fait partir en fond (`interface::api`) : le processus
    // attend son depart, sans changer ce que la route a rendu. Ce qui ne part pas attend sa ligne, la veille suivante
    // reessaie, et le refus se note, comme dans la fenetre (`interface::api::signalements_en_fond`).
    if nom == Some(Route::SignalementEnvoyer) && reponse.est_rendue() {
        if let Some(x) = crate::servir_la_route(&o, Route::SignalementsPartir, &crate::enveloppe::Charge::vide()).refus() {
            compagnie::diagnostic::noter_moteur(&format!("Les messages au développeur ne partent pas : {}", x.phrase));
        }
    }
    let ecrite = std::time::Instant::now();
    if texte_seul {
        // Une demande sans route lisible : son texte ne nomme aucune route.
        const SANS_ROUTE: &str = "";
        dire_sans_ligne!("{}", reponse.en_texte(match nom {
            Some(r) => r.nom(),
            None => SANS_ROUTE,
        }));
    } else {
        dire!("{}", en_ascii(&reponse.en_json()));
    }
    // Sur la sortie d'ERREUR : la reponse, sur la sortie standard, ne change pas.
    if chrono {
        eprintln!("{}\n  reponse ecrite : {} ms", compteurs.en_lignes(), socle::temps::ecrit::millisecondes_dites(ecrite.elapsed()));
    }
    // UN REFUS SORT EN 1 (la reponse reste la meme) : qui se fie au code de sortie ne croit pas le geste fait. 2 : la
    // commande elle-meme est mal dite (`usage`).
    Some(if reponse.est_rendue() { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE })
}

/// LE JSON D'UNE ROUTE, EN ASCII : chaque caractere hors de l'ASCII s'ecrit `\uXXXX` (une paire pour ceux d'au-dela du
/// plan de base). Le JSON reste le meme ; seuls ses octets changent : une console ou un outil qui ne lit pas l'UTF-8 (la
/// console de Windows, un fichier relu en ANSI) ne peut plus en abimer les accents. Hors d'une chaine, un JSON n'a que de
/// l'ASCII : ne change que l'ecriture des chaines.
fn en_ascii(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut paire = [0u16; 2];
            for u in c.encode_utf16(&mut paire) {
                out.push_str(&format!("\\u{:04x}", u));
            }
        }
    }
    out
}
