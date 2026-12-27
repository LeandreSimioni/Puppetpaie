//! LES ROUTES : la seule porte du moteur. L'ecran les appelle par `/api/<route>` (la fenetre les sert dans son processus,
//! `dans_la_fenetre`), le LLM par `moteur route` (`commande`, une par processus) ; l'un et l'autre lisent la meme reponse.
//!
//! L'ENVELOPPE (`enveloppe`) dit la forme de ce qu'une route recoit, rend et refuse : la demande et sa charge
//! (`Demande`, `Charge`), le rendu (`Rendu`, ecrit depuis une forme `Dite` qui porte sa phrase), le refus (`Refus` : une
//! classe en mots du logiciel, `socle::echec::Classe`, sa phrase, ce qu'il porte a part)
//! et la reponse (`Reponse`). Le JSON ne se touche que la : sous la porte, une route lit sa charge en sa forme et rend la
//! sienne.
//!
//! UN MODULE PAR PLACE DE L'ECRAN (`catalogue::Place`) : la Paie (`mois`, `etapes`, `engagement`, `contrats`,
//! `documents`, `depots`, `imprevus`, `rappels`), la Configuration (`fiches`, `metiers`, `identite`,
//! `modeles_contrat`, `coffre`, `import`), l'Historique (`historique`), les Exports (`archives`, `dossier_salarie`),
//! « Un probleme, une idee ? » (`filet`), l'accueil des compagnies (`accueil` : les routes de l'installation), et les
//! lectures que les ecrans partagent (`ouverture`, et `bulletin` : le bulletin d'exemple d'un modele). Chacun dit ses routes et leurs fiches (`ROUTES`, `catalogue::FICHES`) ;
//! l'aiguillage (`aiguillage`) ne fait rien d'autre que les servir.
//!
//! BRANCHER UN MODULE SUR L'ENVELOPPE :
//! 1. sa fonction `route` prend la porte et la charge et rend un rendu :
//!    `pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu>` ; la porte porte la route (`porte.route`), la compagnie
//!    sous la configuration du mois de la charge (`porte.ctx`) et les options de la commande (`porte.options`) ;
//! 2. chaque bras lit la charge de sa route en sa forme et finit par l'ecrire :
//!    `Route::X => en_json(faire(porte.ctx, charge.lire()?)?)` (`enveloppe::en_json`, importe de `enveloppe`) ; une route
//!    qui ne prend rien lit `SansCharge`. La forme de la charge est une structure `serde` (`deny_unknown_fields`) ; le mot
//!    de passe du logiciel n'y est pas : `charge.mot_de_passe()` ; une route inconnue du module :
//!    `Err(enveloppe::route_inconnue(autre.nom()))` ;
//! 3. ce que la route rend est une structure `serde` qui porte sa phrase et la dit (`impl Dite`) ; la porte en controle les
//!    phrases (`Rendu::phrases`, `PhrasesRendues`) ;
//! 4. un refus est un `Echec` dont la classe est un mot du logiciel (`erreur(Classe::Manque, …)`), ce qui n'est pas pour
//!    l'ecran a part (`socle::echec::APart`, que la reponse rend dans `refus.a_part`) ;
//! 5. dans `aiguillage`, son bras est `M(m::route)` (`Service::EnUneMarche`).
//!
//! Ce que les routes partagent (l'encart, le nom d'un salarie) est ici ; la pastille, `quand` et `compte` sont a
//! l'ecran du socle (`socle::ecran`), qui ecrit (`INTERFACE`) et quand (`maintenant`) a la compagnie.
//!
//! SOUS LES ROUTES, ce qu'elles font, au-dessus de la compagnie (la crate `compagnie`) et de l'import (la crate
//! `import`) : la compagnie qu'une route sert (`service`), l'ecran d'un mois et l'ouverture (`etat_garde`), les gestes de la
//! compagnie qui appellent des routes (`gestes`), le metier qu'elles partagent (`metier`), ce que l'import compose et
//! ecrit pour elles (`importation`), les obligations d'un arret (`obligations`), les regularisations
//! (`regularisation`), ce qui est parti et ce qui en est revenu (`partis_et_revenus`), l'apercu d'une DSN (`apercu_dsn`), ce que la veille
//! dit a la page (`veille`), les envois que la fenetre fait partir en fond (`envois_en_fond`) ; et ce qu'une installation fait d'une compagnie fictive : le scenario du banc
//! (`scenario`), l'horloge fictive (`horloge`), les courriels joues (`simulation_courriels`). Au-dessus, le moteur : la
//! ligne de commande, l'interface, l'atelier.
#![forbid(unsafe_code)]

#[macro_use]
extern crate socle;

use std::path::Path;

use socle::echec::{erreur, Classe, Echec, R};
use socle::ecran::couleur_de_l_etat;
use crate::service::contexte_de_la_route;
use catalogue::Route;
use enveloppe::{Charge, Demande, Options, Porte, Refus, Rendu, Reponse};

pub mod enveloppe;
pub mod ouverture;
pub mod depots;
mod archives;
mod libelles_courts;
mod historique;
mod trop_percu;
pub mod journal_des_gestes;
pub mod documents;
mod dossier_salarie;
pub mod coffre;
pub mod drive;
mod engagement;
mod contrats;
mod modeles_contrat;
pub mod fiches;
pub mod identite;
mod metiers;
mod plan_comptable;
mod rubriques;
mod convention_du_metier;
mod explication;
pub mod convention;
pub mod bulletin;
mod etablissements;
mod atmp;
mod temps;
pub mod import;
mod imprevus;
pub mod faute;
pub mod filet;
pub mod etapes;
pub mod rappels;
mod mois;
pub mod propositions;
mod liste;
pub mod accueil;
pub mod catalogue;
pub mod declaration;
pub mod affiche;
mod ecran;
mod texte;

mod apercu_dsn;
pub mod etat_garde;
pub mod gestes;
mod ligne_du_temps;
mod partis_et_revenus;
pub mod horloge;
mod importation;
mod messages;
pub mod assistant;
mod metier;
mod non_lus;
mod obligations;
mod redire;
mod regularisation;
pub mod scenario;
pub mod service;
mod simulation_courriels;
pub mod veille;
pub mod envois_en_fond;
pub mod guichet;

/// LE NOM D'UN SALARIE A L'ECRAN : celui que sa fiche porte (`ChampsSalarie::nomme`) ; une fiche qui ne nomme personne se
/// designe par sa cle, `cle`.
pub(crate) fn nom_a_l_ecran(sal: &droit::fiche::ChampsSalarie, cle: &droit::contexte::IdSalarie) -> String {
    match sal.nomme() {
        Some(n) => n,
        None => cle.to_string(),
    }
}

/// La pile d'un fil qui sert des routes dans la fenetre : 8 Mo, celle du fil principal d'un `moteur route` sous Linux (un
/// fil neuf n'en a que 2). Un calcul qui remonte les mois d'avant s'y empile ; un debordement de pile ne se rattrape pas
/// (`catch_unwind` n'y peut rien), il fermerait la fenetre : chaque calcul y demande sa place (`socle::pile`). Dans le navigateur, le module n'a qu'un fil : sa pile a la
/// meme taille, posee a l'edition des liens (`atelier/sources/.cargo/config.toml`, `[target.wasm32-wasip1]`).
pub(crate) const PILE_D_UNE_ROUTE: usize = 8 * 1024 * 1024;

/// Un fil qui sert des routes dans la fenetre (une connexion, la veille, un passage en fond), avec la pile qu'il leur
/// faut (`PILE_D_UNE_ROUTE`). Vrai s'il a demarre ; un fil qui ne demarre pas se dit ici, et `f` ne se fait pas. Dans
/// le navigateur (WASI), aucun fil ne demarre (`SANS_FIL`).
pub fn fil_de_routes<F: FnOnce() + Send + 'static>(f: F) -> bool {
    match std::thread::Builder::new().stack_size(PILE_D_UNE_ROUTE).spawn(|| {
        socle::pile::commencer(PILE_D_UNE_ROUTE);
        f()
    }) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("Un fil du moteur ne démarre pas : {}.", e);
            false
        }
    }
}

/// Le systeme n'a qu'un fil : dans le navigateur (WASI), aucun autre ne demarre.
pub const SANS_FIL: bool = cfg!(target_os = "wasi");

/// UN TRAVAIL COURT QUE LA FENETRE FAIT EN FOND d'une route (un message a l'editeur qui part) : sur un fil de routes,
/// sans que la page attende ; sans fil (`SANS_FIL`), sur place, avant de rendre la main.
pub fn en_fond<F: FnOnce() + Send + 'static>(f: F) {
    if SANS_FIL {
        f();
    } else {
        fil_de_routes(f);
    }
}

/// Le fil remis propre apres une route servie dans la fenetre (`dans_la_fenetre`) : plus de mot de passe tape.
pub(crate) fn remettre_le_fil() {
    compagnie::coffre::oublier_mot_de_passe_tape();
}

/// UNE ROUTE SERVIE DANS LA FENETRE, ET CE QU'ELLE LAISSE SUR SON FIL. La fenetre sert ses routes dans son
/// processus (`interface::api::route`), et le fil d'une connexion en sert d'autres ensuite. Cette
/// fonction fait la route (`servir_la_route`), gardee d'une panique (une route qui tombe rend un refus `DefautDuLogiciel`
/// et le fil continue), puis remet le fil propre, quoi qu'il soit arrive : le mot de passe tape oublie (`coffre::TAPE` :
/// il ne survit jamais a sa route).
///
/// `moteur route` et la ligne de commande (`commandes::Cadre`) appellent `commande` directement : le processus meurt avec
/// sa commande, et le mot de passe qu'elle a fait taper, retenu (`coffre::retenir_mot_de_passe_tape`), sert a toute la
/// commande.
pub fn dans_la_fenetre(o: &Options, route: Route, charge: &Charge) -> Reponse {
    let _en_cours = compagnie::fermeture::pendant(route.nom(), sa_compagnie(o, route));
    garde_dans_la_fenetre(route, || servir_la_route(o, route, charge))
}

/// LA GARDE D'UNE ROUTE DANS LA FENETRE (`dans_la_fenetre`), pour une route que la fenetre fait elle-meme parce qu'elle y
/// joint ce qu'elle seule tient (`compagnies-garder` et le lacher de ses envois en fond) : la panique gardee, le fil
/// remis. Elle ne prend aucune marche : la route prend les siennes (`servir_la_route`), et une lettre se porte hors
/// d'elles.
pub fn garde_dans_la_fenetre(route: Route, faire: impl FnOnce() -> Reponse) -> Reponse {
    let rendu = std::panic::catch_unwind(std::panic::AssertUnwindSafe(faire));
    remettre_le_fil();
    match rendu {
        Ok(rep) => rep,
        Err(panique) => Reponse::de(route, Err(route_tombee(route, panique.as_ref()))),
    }
}

/// UNE ROUTE TOMBEE (une panique gardee : `dans_la_fenetre`, `envois_en_fond::EnvoisEnFond::servir`) : un defaut du
/// logiciel, qui dit la route et ce que la panique a dit, quand elle a dit un texte.
pub(crate) fn route_tombee(route: Route, panique: &(dyn std::any::Any + Send)) -> Echec {
    let pourquoi = match (panique.downcast_ref::<&str>(), panique.downcast_ref::<String>()) {
        (Some(s), _) => format!(" ({})", socle::echec::sans_la_fin_du_logiciel(s)),
        (None, Some(s)) => format!(" ({})", socle::echec::sans_la_fin_du_logiciel(s)),
        (None, None) => String::new(),
    };
    erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La route {} s'est arrêtée{}."), route, pourquoi))
}

/// `moteur route [--racine R] [--date D]` : la demande lue en sa forme (`Demande::lire`), sans ses secrets
/// (`Charge::sans_les_secrets` : l'entree standard est celle d'un programme), puis servie.
pub fn commande(o: &Options, entree: &str) -> Reponse {
    commande_et_route(o, entree).1
}

/// LA DEMANDE D'UN PROGRAMME (`moteur route` : un LLM, un script), lue en sa forme (`Demande::lire`) et sans ses secrets
/// (`Charge::sans_les_secrets`), qu'elle soit servie ici ou par la fenetre ouverte (`interface`, `/ligne-de-commande`).
pub fn demande_d_un_programme(entree: &str) -> R<Demande> {
    let mut d = Demande::lire(entree)?;
    d.charge.sans_les_secrets(d.route);
    Ok(d)
}

/// `commande`, et la route que la demande nomme : aucune, pour une demande qui ne se lit pas (sa reponse est le refus
/// qui le dit).
pub(crate) fn commande_et_route(o: &Options, entree: &str) -> (Option<Route>, Reponse) {
    match demande_d_un_programme(entree) {
        Ok(d) => {
            // LE LOGICIEL QUI SE DEPLACE (`compagnie::deplacement`) : rien ne s'y lit ni ne s'y ecrit avant la fin, sauf
            // « ou est le logiciel », qui dit ou en est le deplacement. Une installation qu'il ne concerne pas se sert.
            if d.route != Route::LogicielOu {
                if let Err(e) = compagnie::deplacement::refuser_s_il_se_deplace(&compagnie::installation::base(), o.racine.as_deref()) {
                    return (Some(d.route), Reponse::de(d.route, Err(e)));
                }
            }
            (Some(d.route), servir_la_route(o, d.route, &d.charge))
        }
        Err(e) => (None, Reponse::refusee(Refus::de(None, e))),
    }
}

/// La route `route` servie sur `charge`, et ce que l'ecran et le LLM en lisent (`Reponse`). TOUTE ROUTE EST UNE MARCHE
/// (`marche`), prise ici, a la porte, sauf celles qui ne lisent que la memoire (`sans_attendre`) : tant que lire un mois calcule et range des paies, une route ne se sert qu'apres
/// celle d'avant. Une route en escalier (`Service::EnEscalier`) prend les siennes elle-meme, par l'escalier que la porte
/// lui donne (`guichet::Escalier`) : entre deux, rien ne la tient, le transport porte sa lettre ou rapporte la reponse
/// d'un organisme ; sa reponse se fait dans une derniere marche.
pub(crate) fn servir_la_route(o: &Options, route: Route, charge: &Charge) -> Reponse {
    let journal_avant = envois::journal::ecritures_du_fil();
    // Le mot de passe du logiciel tape pour cette route ouvre aussi le coffre (`coffre::retenir_mot_de_passe_tape`) ;
    // dans la fenetre, le temps de cette route seulement (`dans_la_fenetre`).
    if let Some(m) = charge.mot_de_passe() {
        compagnie::coffre::retenir_mot_de_passe_tape(m);
    }
    let rendu = servie(o, route, charge, journal_avant);
    noter_les_rondes(o, route, charge);
    rendu
}

/// La compagnie que la route `route` lit ; aucune, pour une route de l'installation.
fn sa_compagnie(o: &Options, route: Route) -> Option<&std::path::Path> {
    if accueil::est_de_l_installation(route) || !crate::service::compagnie_nommee(o) {
        return None;
    }
    o.racine.as_deref()
}

/// UN CALCUL QUI TOURNAIT EN ROND PENDANT LA ROUTE (`socle::pile`) part chez l'éditeur, que la route ait refusé, ou qu'elle
/// ait mis de côté la chose qui le demandait et répondu le reste ; avec la charge de la route, de quoi la rejouer.
fn noter_les_rondes(o: &Options, route: Route, charge: &Charge) {
    let rondes = socle::pile::les_rondes();
    let Some(racine) = sa_compagnie(o, route) else { return };
    for quoi in rondes {
        let phrase = socle::pile::phrase_de(quoi);
        match marche(|| compagnie::incidents::depuis_exception(racine, Some(Classe::DefautDuLogiciel), &phrase, None, route.nom(), &*charge.a_noter(route), None)) {
            // Le refus que la fenêtre note ensuite serait compté sur cette ligne : c'est elle qui part.
            Ok(Some(n)) if n.neuve => {
                let racine = racine.to_path_buf();
                en_fond(move || filet::faire_partir_les_incidents(&racine));
            }
            Ok(_) => {}
            Err(e) => compagnie::diagnostic::noter_moteur(&format!("Un calcul en rond ne se note pas en incident : {}", e.phrase)),
        }
    }
}

/// UNE ROUTE QUI NE LIT QUE LA MEMOIRE DU PROGRAMME n'attend pas son tour : elle ne lit ni n'ecrit rien de la compagnie, et
/// la page la demande pendant que la compagnie se prepare (`gestes::ouverture::preparer`) : le plan des routes, puis ce
/// que la mise a jour apporte (`compagnie::maj::Nouveautes`).
fn sans_attendre(route: Route) -> bool {
    matches!(route, Route::PlanDesRoutes | Route::MajRecherche)
}

/// `servir_la_route`, sa réponse seule.
fn servie(o: &Options, route: Route, charge: &Charge, journal_avant: u64) -> Reponse {
    if sans_attendre(route) {
        return repondre(o, route, servir(o, route, charge, None), journal_avant);
    }
    let f = match aiguillage(route) {
        // Une route en escalier prend plusieurs marches, chacune sa lecture de la compagnie : ses compteurs la mesurent
        // entiere (`socle::compteurs::geste_entier`), comme une route servie en une marche.
        Some(Service::EnEscalier(f)) => {
            let _mesure = socle::compteurs::geste_entier();
            let rendu = servir_en_escalier(o, route, charge, f);
            return marche(|| repondre(o, route, apres_l_ecriture(o, route, rendu), journal_avant));
        }
        Some(Service::EnUneMarche(f)) => Some(f),
        None => None,
    };
    marche(|| {
        // Ce que la compagnie porte (les engagements, leurs paies, les imprevus) se lit une fois par geste
        // (`disque::forme::geste`).
        let _geste = disque::forme::geste();
        repondre(o, route, apres_l_ecriture(o, route, servir(o, route, charge, f)), journal_avant)
    })
}

/// APRES UN GESTE QUI ECRIT OU ENGAGE (`refait_ce_qui_l_entoure`), DANS SA MARCHE : les affiches des mois suivis
/// (`etat_garde::mois_suivis`) qui ne disent plus vrai se refont (`mois::refaire_les_affiches`), sur la compagnie telle
/// que le geste l'a laissee ; lire un mois ne calcule alors rien. L'ouverture en est un : ce qu'une mise a jour, un
/// fichier change a la main ou un jour neuf rendent faux s'y refait.
///
/// LE GESTE A ECRIT : SA REPONSE EST CELLE DE SON ECRITURE. Une affiche ne fait que gagner du temps a la lecture, qui
/// juge chacune (`engagement::affiches::Etiquette::dit_vrai`) : celle qui ne se refait pas reste a refaire, et la lecture
/// calcule sa carte et dit son refus, sur elle seule. Ce qui l'empeche ne change donc pas la reponse du geste ; une faute
/// qui n'est pas un refus de metier (le disque, un defaut) se note au fil du moteur, sans sa phrase.
fn apres_l_ecriture(o: &Options, route: Route, rendu: R<Rendu>) -> R<Rendu> {
    if !refait_ce_qui_l_entoure(route) || accueil::est_de_l_installation(route) || !crate::service::compagnie_nommee(o) {
        return rendu;
    }
    let rendu = rendu?;
    let _geste = disque::forme::geste();
    tenir_les_affiches(route, ouvrir(o, None));
    Ok(rendu)
}

/// LES AFFICHES DES MOIS SUIVIS QUI NE DISENT PLUS VRAI SE REFONT, sur la compagnie `ctx` telle qu'elle vient d'etre
/// ecrite (`apres_l_ecriture`, `gestes::ouverture::preparer`) ; ce qui l'empeche se note (`affiches_qui_ne_se_refont_pas`).
pub(crate) fn tenir_les_affiches(route: Route, ctx: R<droit::contexte::Contexte>) {
    let noter = |e| affiches_qui_ne_se_refont_pas(route, e);
    match ctx.and_then(|ctx| Ok((etat_garde::mois_suivis(&ctx.racine)?, ctx))) {
        // Chaque mois se refait seul : celui qui ne se refait pas ne retient pas les autres.
        Ok((mois_suivis, ctx)) => mois_suivis.into_iter().filter_map(|m| mois::refaire_les_affiches(&ctx, m, None).err()).for_each(noter),
        Err(e) => noter(e),
    }
}

/// DES AFFICHES QUI NE SE REFONT PAS APRES LA ROUTE `route`, qui a ecrit (`apres_l_ecriture`) : un refus de metier reste
/// sur sa carte, que la lecture calcule ; le disque ou un defaut se notent au fil du moteur, sans leur phrase.
pub(crate) fn affiches_qui_ne_se_refont_pas(route: Route, e: socle::echec::Echec) {
    if e.vient_du_disque() || matches!(e.classe, Some(socle::echec::Classe::DefautDuLogiciel)) {
        compagnie::diagnostic::noter_moteur(&format!("Après la route {}, des affiches ne se refont pas ({}).", route.nom(), socle::echec::ClasseNotee::du_refus(e.classe)));
    }
}

/// `f`, EN UNE MARCHE (`socle::marche`) : une route (`servir_la_route`), ce que la fenetre fait elle-meme d'une compagnie (la supprimer, la garder) ou range
/// pour elle (les reponses de l'editeur).
pub fn marche<T>(f: impl FnOnce() -> T) -> T {
    socle::marche::faire(f)
}

/// UNE ROUTE EN ESCALIER, servie par son escalier : ce qu'elle rend, ou son refus, complete de ce qui manque encore a
/// « Pour demarrer » s'il la bloque (`avec_ce_qui_manque`, sur la compagnie rouverte) ; une compagnie qui ne se rouvre
/// pas laisse le refus tel quel, et dit pourquoi a sa suite.
fn servir_en_escalier(o: &Options, route: Route, charge: &Charge, f: EnEscalier) -> R<Rendu> {
    let escalier = guichet::Escalier::Route { options: o, mois: charge.mois()? };
    match f(&escalier, charge) {
        Err(e) if bloque_au_demarrage(route, &e) => Err(escalier.marche_apres(|ctx| match ctx {
            Ok(ctx) => avec_ce_qui_manque(ctx, e),
            Err(m) => e.reformuler(|p| format!("{} {}", p, m.phrase)),
        })),
        rendu => rendu,
    }
}

/// LA REPONSE de la route `route`, depuis ce qu'elle a rendu : ses phrases a leur place, son refus nomme.
fn repondre(o: &Options, route: Route, rendu: R<Rendu>, journal_avant: u64) -> Reponse {
    let rendu = rendu.map_err(|e| case_nommee(route, e));
    let au_journal = envois::journal::ecritures_du_fil() != journal_avant;
    // Ce que la route rend, reussite ou refus, est ce que l'ecran lit : ses phrases passent ici (`phrase_a_sa_place`).
    let racine = crate::service::compagnie_nommee(o).then(|| crate::service::racine_de(o));
    socle::compteurs::mesurer(socle::compteurs::Etape::Phrases, || {
        if let (Ok(v), Some(r)) = (&rendu, &racine) {
            if !accueil::est_de_l_installation(route) && catalogue::dans(catalogue::ROUTES, route).is_none() {
                phrase_a_sa_place(r, route, v);
            }
        }
        if let Some(r) = racine.as_deref().filter(|_| !accueil::est_de_l_installation(route)) {
            let issue = match &rendu {
                Ok(v) => v.phrase().map(|p| Ok(p.to_string())),
                Err(e) => Some(Err(e.phrase.clone())),
            };
            // Un ecran qui s'ouvre ne dit rien : ce n'est pas un geste a noter.
            if let Some(issue) = issue {
                journal_des_gestes::noter(r, route, issue);
            }
        }
        let reponse = Reponse::du_geste(route, rendu, au_journal);
        if let (Some(refus), Some(r)) = (reponse.refus(), &racine) {
            refus_a_sa_place(r, route.nom(), &refus.phrase);
        }
        reponse
    })
}

/// LE REFUS `e` DE LA ROUTE `route`, s'il est celui d'une case de sa charge (`Charge::lire`, `CaseRefusee`) : sa phrase
/// dit la case comme l'ecran la montre, et pourquoi (`socle::forme::case_refusee`), et la memoire des echecs la note ;
/// tout autre refus, tel quel. La case ecrite vide (`CaseRefusee::ecrite_vide`) que la charge de la route exige (son
/// champ n'est pas `Option` : `ChampDuType::obligatoire`) est une saisie a finir, un refus ordinaire qui dit de la
/// remplir (`SaisieIncomplete`) ; ailleurs, la faute reste celle de la demande. La seule fabrique de cette phrase, quelle
/// que soit l'entree qui lit la charge (la route servie, la fenetre qui lit une charge avant elle).
#[track_caller]
pub fn case_nommee(route: Route, e: Echec) -> Echec {
    use socle::echec::{APart, CaseDeLaSaisie};
    let Some(APart::Case(c)) = &e.a_part else { return e };
    let exigee = c.ecrite_vide && matches!(&c.case, CaseDeLaSaisie::Cle(k) if champ_de_la_charge(route, k).is_some_and(|x| x.obligatoire));
    let e = if exigee {
        let case = socle::echec::CaseRefusee { detail: A_REMPLIR.to_string(), ..c.clone() };
        Echec { classe: Some(socle::echec::Classe::SaisieIncomplete), a_part: Some(APart::Case(case)), ..e }
    } else {
        e
    };
    let phrase = match e.case_refusee() {
        Some(c) => socle::forme::case_refusee(&libelle_de_la_case(route, &c.case), &c.detail),
        None => return e,
    };
    socle::echec::noter_echec(e.classe, &phrase);
    Echec { phrase, ..e }
}

/// Ce qu'un refus dit d'une case exigee que la charge laisse vide (`case_nommee`), apres son libelle.
const A_REMPLIR: &str = "à remplir";

/// Le champ `cle` de la charge de `route`, tel que sa fiche le declare.
pub(crate) fn champ_de_la_charge(route: Route, cle: &str) -> Option<&'static crate::declaration::ChampDuType> {
    let fiche = catalogue::FICHES.iter().copied().find_map(|l: &'static [catalogue::Fiche]| l.iter().find(|f| f.route == route))?;
    fiche.charge.champs.iter().find(|c| c.champ.nom == cle)
}

/// LE LIBELLE D'UNE CASE DE LA CHARGE DE `route`, tel que l'ecran le montre : une cle, par le champ de sa fiche
/// (`catalogue::Champ`) ; la case que nomme un changement (`{"case": "salaire_mensuel", …}`), par la carte
/// (`engagement::carte::libelle_de_la_case`). Sans libelle, la case se dit par sa cle.
fn libelle_de_la_case(route: Route, case: &socle::echec::CaseDeLaSaisie) -> String {
    use socle::echec::CaseDeLaSaisie;
    let libelle = match case {
        CaseDeLaSaisie::Cle(cle) => champ_de_la_charge(route, cle).map(|c| c.champ.libelle.texte()),
        CaseDeLaSaisie::DUnChangement(cle) => ::engagement::carte::libelle_de_la_case(cle),
    };
    match (libelle, case) {
        (Some(l), _) => l.to_string(),
        (None, CaseDeLaSaisie::Cle(cle) | CaseDeLaSaisie::DUnChangement(cle)) => cle.clone(),
    }
}

/// LA ROUTE `route` SERVIE en une marche, par sa fonction `f` (`aiguillage`) : ce qu'elle rend, ou son refus.
fn servir(o: &Options, route: Route, charge: &Charge, f: Option<EnUneMarche>) -> R<Rendu> {
    // UNE ROUTE QUI TOMBE, pour les essais seulement (`garde_reseau::en_essai`, que Cargo pose) : la fenetre doit rendre
    // un refus et servir la suivante (`dans_la_fenetre`, `tests/routes/`). Le fil est laisse sale
    // expres, comme un calcul qui tombe le laisserait. Hors des essais, elle n'existe pas.
    if route == Route::EssaiDefautDuLogiciel {
        if !disque::garde_reseau::en_essai() {
            return Err(enveloppe::route_inconnue(route.nom()));
        }
        panic!("la route d'essai tombe exprès");
    }
    // UNE ROUTE DE L'INSTALLATION (l'accueil des compagnies) ne porte sur aucune compagnie : elle se sert sans contexte.
    if accueil::est_de_l_installation(route) {
        return accueil::route(o, route, charge);
    }
    // ECRIRE AU DEVELOPPEUR, ET CE QUI S'Y RATTACHE, SE SERT AUSSI SANS COMPAGNIE : a l'accueil, en ligne de commande
    // sans `--racine` (`filet::route_sans_compagnie`).
    if catalogue::dans(filet::ROUTES, route).is_some() && !crate::service::compagnie_nommee(o) {
        return filet::route_sans_compagnie(o, route, charge);
    }
    // Le catalogue lui-meme, ce que `moteur routes --json` imprime : il ne porte sur aucune compagnie non plus.
    if route == Route::Routes || route == Route::PlanDesRoutes || route == Route::MotsDeLaPage {
        return catalogue::route(route, charge);
    }
    let f = f.ok_or_else(|| enveloppe::route_inconnue(route.nom()))?;
    let ctx = ouvrir(o, charge.mois()?)?;
    f(&Porte { route, ctx: &ctx, options: o }, charge).map_err(|e| match bloque_au_demarrage(route, &e) {
        true => avec_ce_qui_manque(&ctx, e),
        false => e,
    })
}

/// LA COMPAGNIE QU'UNE ROUTE OUVRE (`service::contexte_de_la_route`).
/// UNE ROUTE QUI PORTE UN MOIS LIT LA CONFIGURATION DE CE MOIS (`Contexte::du_mois`) : sa paie, sa DSN et ses documents
/// se font sous les valeurs qui valaient alors, jamais sous celles d'aujourd'hui. Un mois qui ne se lit pas refuse la
/// route, rien ne s'ecrit.
pub(crate) fn ouvrir(o: &Options, mois: Option<socle::mois::Mois>) -> R<droit::contexte::Contexte> {
    socle::compteurs::mesurer(socle::compteurs::Etape::OuvrirLaCompagnie, || match mois {
        Some(m) => contexte_de_la_route(o)?.du_mois(m),
        None => contexte_de_la_route(o),
    })
}

/// UN ACTE REFUSE PARCE QU'UN MANQUE DE « POUR DEMARRER » LE BLOQUE (une case qu'il exige, le taux AT/MP, l'effectif :
/// sa classe le dit) dit aussi ce que la configuration doit encore, pas un manque a la fois (`avec_ce_qui_manque`). Tout autre refus dit
/// ce qui corrige CE geste, et se dit seul.
fn bloque_au_demarrage(route: Route, e: &Echec) -> bool {
    est_une_ecriture(route) && matches!(e.classe, Some(Classe::CaseExigee | Classe::TauxAtmpAbsent | Classe::EffectifAbsent))
}

/// Le refus `e` qui bloque au demarrage, avec ce qui manque encore a « Pour demarrer » sur `ctx`.
fn avec_ce_qui_manque(ctx: &droit::contexte::Contexte, e: Echec) -> Echec {
    // Un refus qui porte une autre donnee a part que la case a remplir (l'etat d'un mois, les anomalies d'une
    // fiche, un chemin) se dit seul ; celui qui porte sa case la garde, et la suite s'y ajoute.
    let sa_case = e.forme_a_part::<droit::fiche::CaseARemplir>().is_some();
    if e.a_part.is_some() && !sa_case {
        return e;
    }
    match declarations::demarrage::a_la_suite(ctx, &e.phrase) {
        Ok(Some((suite, cases))) => {
            let a_part = match (e.forme_a_part::<droit::fiche::CaseARemplir>(), cases.split_first()) {
                (Some(la_sienne), _) => {
                    let autres = la_sienne.autres.iter().chain(&cases).cloned().collect();
                    Some(socle::echec::APart::forme(droit::fiche::CaseARemplir { autres, ..la_sienne.clone() }))
                }
                (None, Some((premiere, autres))) => Some(socle::echec::APart::forme(droit::fiche::CaseARemplir { autres: autres.to_vec(), ..premiere.clone() })),
                (None, None) => None,
            };
            Echec { a_part, ..e.reformuler(|p| format!("{}{}", p, suite)) }
        }
        Ok(None) => e,
        // « Pour demarrer » qui ne se lit pas : une panne remonte telle quelle, sa classe avec elle ; un manque
        // qu'il rencontre se dit a la suite du refus, qui garde sa case s'il en porte une.
        Err(m) if !m.dit_un_manque() => m,
        Err(m) if sa_case => e.reformuler(|p| format!("{} {}", p, m.phrase)),
        Err(m) => Echec { a_part: m.a_part, ..e.reformuler(|p| format!("{} {}", p, m.phrase)) },
    }
}

/// UNE ROUTE QUI SE SERT EN UNE MARCHE, sur la compagnie que la porte a ouverte.
type EnUneMarche = fn(&Porte, &Charge) -> R<Rendu>;

/// UNE ROUTE EN ESCALIER : elle va a un organisme (poster, aller chercher sa reponse) hors de toute marche, et prend ses
/// marches elle-meme, par l'escalier (`guichet::Escalier`).
type EnEscalier = fn(&guichet::Escalier, &Charge) -> R<Rendu>;

/// CE QUE LA PORTE SERT D'UNE ROUTE : sa fonction, dont le type dit si elle se sert en une marche ou en escalier.
///
/// Ce que la porte sert d'une route : sa fonction, en une marche, ou en escalier, qui va à un organisme hors de toute
/// marche et prend ses marches par l'escalier (une route de la compagnie : `deposer`, `demander-taux`, `ouverture`,
/// `suivre-depot`, `bilan-repetition`, `arret-signaler`, `fin-contrat-signaler`).
enum Service {
    EnUneMarche(EnUneMarche),
    EnEscalier(EnEscalier),
}

/// L'AIGUILLAGE d'une route de la compagnie : sa fonction ; aucune pour une route qu'aucun module ne sert ici (les routes
/// de l'installation se servent par `servir`).
fn aiguillage(route: Route) -> Option<Service> {
    use Service::{EnEscalier as E, EnUneMarche as M};
    let dans = |l: &[catalogue::Fiche]| catalogue::dans(l, route).is_some();
    Some(match route {
        // LES ROUTES QUI VONT A UN ORGANISME (`guichet`) : poster, ou aller chercher ses retours, se fait hors de toute
        // marche ; ranger ce qui revient est une marche.
        Route::Deposer => E(depots::deposer),
        Route::DemanderTaux => E(fiches::demander_taux),
        Route::SuivreDepot => E(depots::suivre_depot_route),
        Route::BilanRepetition => E(depots::bilan_repetition_route),
        Route::ArretSignaler => E(imprevus::route_arret_signaler),
        Route::FinContratSignaler => E(imprevus::route_fin_contrat_signaler),
        // L'ouverture du logiciel et la veille : sauvegarder, relever les retours, les signatures et les fiches, sans
        // jamais echouer ; les retours se cherchent hors de toute marche, le reste se fait dans la suivante ; dans une
        // compagnie fictive, l'horloge y joue ce qui etait du, et depose, dans la meme marche. ATTENTION : hors
        // d'une compagnie fictive, cette route va au reseau (net-entreprises, Urssaf, boite courriel, Drive, serveur des
        // incidents).
        _ if dans(crate::gestes::ouverture::ROUTES) => E(crate::gestes::ouverture::route),
        // Le banc : l'horloge de la compagnie fictive (rattraper ce qui etait du, ce que le bandeau « pendant votre
        // absence » lit ; `horloge::HorlogeFictive`), qui depose, en une marche.
        Route::HorlogeRattraper => M(crate::horloge::route),
        // Les modules branches sur l'enveloppe : leur charge lue en sa forme, leur rendu ecrit depuis la sienne.
        _ if dans(bulletin::ROUTES) => M(bulletin::route),
        _ if dans(metiers::ROUTES) => M(metiers::route),
        _ if dans(rubriques::ROUTES) => M(rubriques::route),
        // L'assistant : sa cle s'eprouve chez son fournisseur hors de toute marche.
        Route::AssistantEnregistrer => E(assistant::enregistrer),
        _ if dans(assistant::ROUTES) => M(assistant::route),
        _ if dans(plan_comptable::ROUTES) => M(plan_comptable::route),
        _ if dans(libelles_courts::ROUTES) => M(libelles_courts::route),
        // L'ecran d'un mois et l'ouverture, lus tels qu'ils sont ecrits (`etat_garde`).
        _ if dans(crate::etat_garde::ROUTES) => M(|porte, charge| crate::etat_garde::route(porte.options, porte, charge)),
        // Un geste de l'ecran, une route : un module par geste.
        _ if dans(mois::ROUTES) => M(mois::route),
        _ if dans(convention_du_metier::ROUTES) => M(convention_du_metier::route),
        _ if dans(explication::ROUTES) => M(explication::route),
        // Ce que la compagnie a deja ecrit, propose pendant qu'on tape un texte libre.
        _ if dans(propositions::ROUTES) => M(propositions::route),
        _ if dans(liste::ROUTES) => M(liste::route),
        // Lire sa convention, dans le texte que le dossier de la compagnie garde.
        _ if dans(convention::ROUTES) => M(convention::route),
        _ if dans(etapes::ROUTES) => M(etapes::route),
        _ if dans(engagement::ROUTES) => M(engagement::route),
        _ if dans(contrats::ROUTES) => M(contrats::route),
        _ if dans(modeles_contrat::ROUTES) => M(modeles_contrat::route),
        _ if dans(documents::ROUTES) => M(documents::route),
        _ if dans(depots::ROUTES) => M(depots::route),
        _ if dans(imprevus::ROUTES) => M(imprevus::route),
        // Les obligations d'un arret : le jour ou la compagnie l'a su, la declaration d'accident faite.
        _ if dans(crate::obligations::ROUTES) => M(crate::obligations::route),
        _ if dans(fiches::ROUTES) => M(fiches::route),
        _ if dans(identite::ROUTES) => M(identite::route),
        // Les organismes et les contrats de la DSN : lus, et composes quand la compagnie les enregistre (`organismes`).
        _ if dans(crate::gestes::organismes::ROUTES) => M(crate::gestes::organismes::route),
        _ if dans(coffre::ROUTES) => M(coffre::route),
        _ if dans(drive::ROUTES) => M(drive::route),
        _ if dans(filet::ROUTES) => M(filet::route),
        _ if dans(import::ROUTES) => M(import::route),
        _ if dans(archives::ROUTES) => M(archives::route),
        _ if dans(historique::ROUTES) => M(historique::route),
        _ if dans(trop_percu::ROUTES) => M(trop_percu::route),
        _ if dans(journal_des_gestes::ROUTES) => M(journal_des_gestes::route),
        // L'Historique d'un mois : ses documents, ses envois et leurs retours, lus (lecture seule).
        _ if dans(crate::partis_et_revenus::ROUTES) => M(crate::partis_et_revenus::route),
        _ if dans(dossier_salarie::ROUTES) => M(dossier_salarie::route),
        _ if dans(ouverture::ROUTES) => M(ouverture::route),
        _ if dans(ouverture::liste_des_fiches::ROUTES) => M(ouverture::liste_des_fiches::route),
        _ if dans(redire::ROUTES) => M(redire::route),
        _ if dans(rappels::ROUTES) => M(rappels::route),
        // Les conseils « Le saviez-vous ? » : le conseil du jour, ceux du dossier d'un salarie, le resume de l'accueil.
        _ if dans(crate::gestes::conseils::ROUTES) => M(crate::gestes::conseils::route),
        _ => return None,
    })
}

/// Ce qu'un incident silencieux de la porte dit au developpeur d'une phrase : la route, et selon le cas le defaut, la
/// place et la longueur. Jamais la phrase, qui peut nommer un salarie.
#[derive(serde::Serialize)]
struct PhraseNotee<'a> {
    route: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    defaut: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refus: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    longueur: Option<usize>,
}

impl<'a> PhraseNotee<'a> {
    fn de(route: &'a str) -> PhraseNotee<'a> {
        PhraseNotee { route, defaut: None, refus: None, place: None, longueur: None }
    }

    /// L'incident silencieux `quoi`, resume par `resume`.
    fn noter(&self, racine: &Path, quoi: &str, resume: &str) {
        // Un incident qui ne s'ecrit pas ne retient pas la route : le fil le dit.
        let note = compagnie::incidents::Note {
            nature: compagnie::incidents::LOGICIEL,
            resume,
            ou: self.route,
            quoi,
            detail: self,
            trace: None,
            sans_contexte: true,
        };
        if let Err(e) = compagnie::incidents::noter(racine, &note) {
            compagnie::diagnostic::noter_moteur(&format!("Une phrase mal placée ne se note pas au journal des incidents : {}", e.phrase));
        }
    }
}

/// UNE PHRASE DE REFUS QUI N'EST PAS FAITE POUR L'ECRAN (un chemin, un nom de fichier, un terme de code :
/// `affiche::defaut`) se lit quand meme, et note un incident silencieux au developpeur : la route et le defaut, jamais la
/// phrase. On la corrige a la cause : la phrase en mots, ce qui n'est pas pour l'ecran a part (`socle::echec::APart`).
fn refus_a_sa_place(racine: &Path, route: &str, phrase: &str) {
    let Some(d) = affiche::defaut(phrase, usize::MAX, false) else { return };
    let resume = format!("Un refus de la route {} n'est pas fait pour l'écran : {}.", route, d.corriger());
    PhraseNotee { defaut: Some(format!("{:?}", d)), refus: Some(true), ..PhraseNotee::de(route) }.noter(racine, "PhrasePasFaitePourLEcran", &resume);
}

/// UNE PHRASE PLUS LONGUE QUE SA PLACE (la `phrase` de la fiche ; `PhrasesRendues::plus_longue`) se lit entiere, et note un
/// incident silencieux au developpeur : la route, la place, la longueur ; jamais la phrase, qui peut nommer un salarie. On
/// la corrige a la cause, en l'ecrivant plus breve.
fn phrase_a_sa_place(racine: &Path, route: Route, rendu: &Rendu) {
    // UNE PHRASE QUI N'EST PAS FAITE POUR L'ECRAN (un nom de fichier, un terme de code : `affiche::defaut`) : un
    // incident silencieux, sans la phrase.
    if let Some(d) = rendu.phrases().toutes().find_map(|p| affiche::defaut(p, usize::MAX, false)) {
        let resume = format!("Une phrase de la route {} n'est pas faite pour l'écran : {}.", route, d.corriger());
        PhraseNotee { defaut: Some(format!("{:?}", d)), ..PhraseNotee::de(route.nom()) }.noter(racine, "PhrasePasFaitePourLEcran", &resume);
    }
    let Some(place) = catalogue::catalogue().iter().find(|f| f.route == route).map(|f| f.phrase).filter(|p| *p > 0) else { return };
    let longueur = rendu.phrases().plus_longue();
    if longueur <= place {
        return;
    }
    let resume = format!("La phrase de la route {} passe sa place : {} caractères pour {}.", route, longueur, place);
    PhraseNotee { place: Some(place), longueur: Some(longueur), ..PhraseNotee::de(route.nom()) }.noter(racine, "PhraseTropLongue", &resume);
}

/// Les routes qui ecrivent (un brouillon compris) ou engagent, d'apres l'acte de leur fiche : la reponse le dit
/// (`Reponse::ecrit`), et la page oublie ce qu'elle a lu.
pub fn est_une_ecriture(route: Route) -> bool {
    catalogue::FICHES.iter().any(|l| catalogue::dans(l, route).is_some_and(|f| f.acte != catalogue::Acte::Lit))
}

/// Les routes apres lesquelles la fenetre verifie le mois touche, le mois affiche et l'ouverture (`interface/api.rs`) :
/// celles qui ecrivent ou engagent ; pas un brouillon (`catalogue::Acte::Brouillon`), qui ne touche rien autour de lui.
pub fn refait_ce_qui_l_entoure(route: Route) -> bool {
    catalogue::FICHES.iter().any(|l| catalogue::dans(l, route).is_some_and(|f| matches!(f.acte, catalogue::Acte::Ecrit | catalogue::Acte::Engage)))
}

declaration::charge! {
    /// La charge d'une route qui ne prend rien, ou d'un geste dont les cases font toute la charge : `{}`.
    #[derive(Debug, Clone, Default, serde::Serialize)]
    pub(crate) struct SansCharge {}
}

/// Le bouton qui ferme une boite, le meme dans chaque route qui en rend une.
pub(crate) const FERMER: &str = "Fermer";

/// Le bouton d'une boite qui cree (« + un métier », « + une rubrique »).
pub(crate) const CREER: catalogue::Affiche = catalogue::Affiche::new("Créer");

/// Le bouton qui ecrit ce qu'on a saisi, sur une page comme dans une boite.
pub(crate) const ENREGISTRER: catalogue::Affiche = catalogue::Affiche::new("Enregistrer");

/// UN ENCART, tel que la page le dessine (`encart` de js/montrer.js) : un titre en gras, sa phrase, la couleur de l'etat ; l'un
/// ou l'autre suffit, et celui qu'il n'a pas ne s'ecrit pas.
/// La page n'ecrit aucune phrase : ce qu'une boite dit d'un cas, la route le rend ainsi. Il se relit aussi dans ce qu'un
/// refus porte a part (`enveloppe::APart`, la boite qui confirme un geste).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Encart {
    pub couleur: std::borrow::Cow<'static, str>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub titre: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub phrase: String,
    /// Ce que son « i » dit de plus ; aucun : la phrase suffit.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// Les textes qu'il cite, a lire a cote de sa phrase (le passage d'une convention qu'un avis du depot nomme) ;
    /// aucun : rien a lire.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lire: Vec<droit::source::TexteALire>,
    /// La case qui regle ce qu'il dit, dessinee comme sous un refus (`fiches::CaseARemplirVue`) : la page du plan
    /// comptable ou ajouter le compte d'une paie restee hors du journal ; aucune : rien a remplir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remplir: Option<fiches::CaseARemplirVue>,
}

impl Encart {
    pub(crate) fn de(etat: socle::ecran::EtatDEcran, titre: impl Into<String>, phrase: impl Into<String>) -> Encart {
        Encart { couleur: couleur_de_l_etat(etat).into(), titre: titre.into(), phrase: phrase.into(), detail: String::new(), lire: Vec::new(), remplir: None }
    }

    /// Le meme encart, avec les textes qu'il cite.
    pub(crate) fn lisant(self, lire: Vec<droit::source::TexteALire>) -> Encart {
        Encart { lire, ..self }
    }

    /// L'AVERTISSEMENT D'UN ETAT QU'UNE CASE REGLE (`documents::tableaux_export::AvertissementSitue`) : sa phrase, a
    /// faire, et sa case a remplir ; sans case, sa phrase seule.
    pub(crate) fn de_l_avertissement(a: &::documents::tableaux_export::AvertissementSitue) -> socle::echec::R<Encart> {
        let remplir = a.remplir.as_ref().map(fiches::CaseARemplirVue::de).transpose()?;
        Ok(Encart { remplir, detail: a.detail.clone(), lire: a.lire.clone(), ..Encart::de(socle::ecran::EtatDEcran::AFaire, "", a.phrase.clone()) })
    }

    /// Le meme encart, et la case qui regle ce qu'il dit, celle que le refus `e` porte.
    pub(crate) fn a_la_case_de(self, e: &socle::echec::Echec) -> socle::echec::R<Encart> {
        Ok(Encart { remplir: fiches::CaseARemplirVue::du_refus(e)?, ..self })
    }

    /// L'encart en une ligne pour `moteur route --texte` : « titre : phrase ».
    pub(crate) fn en_ligne(&self) -> String {
        [self.titre.as_str(), self.phrase.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" : ")
    }
}

