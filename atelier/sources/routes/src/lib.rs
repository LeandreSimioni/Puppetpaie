//! LES ROUTES : la seule porte du moteur. L'ecran les appelle par `/api/<route>` (la fenetre les sert dans son processus,
//! `dans_la_fenetre`), le LLM par `moteur route` (`commande`, une par processus) ; l'un et l'autre lisent la meme reponse.
//!
//! L'ENVELOPPE (`enveloppe`) dit la forme de ce qu'une route recoit, rend et refuse : la demande et sa charge
//! (`Demande`, `Charge`), le rendu (`Rendu`, ecrit depuis une forme `Dite` qui porte sa phrase), le refus (`Refus` : une
//! classe en mots du logiciel, `socle::echec::Classe`, sa phrase, ce que la fiche dit de corriger, ce qu'il porte a part)
//! et la reponse (`Reponse`). Le JSON ne se touche que la : sous la porte, une route lit sa charge en sa forme et rend la
//! sienne.
//!
//! UN MODULE PAR PLACE DE L'ECRAN (`catalogue::Place`) : la Paie (`mois`, `etapes`, `engagement`, `contrats`,
//! `documents`, `depots`, `imprevus`, `rappels`), la Configuration (`fiches`, `metiers`, `identite`,
//! `modeles_contrat`, `coffre`, `import`), l'Historique (`historique`), les Exports (`archives`, `dossier_salarie`),
//! « Un probleme, une idee ? » (`filet`), l'accueil des compagnies (`accueil` : les routes de l'installation), et les
//! lectures que les ecrans partagent (`ouverture`, et `bulletin` : le bulletin d'exemple d'un modele). Chacun dit ses routes et leurs fiches (`ROUTES`, `catalogue::FICHES`) ;
//! l'aiguillage (`servir`) ne fait rien d'autre que les servir.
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
//!    l'ecran a part (`socle::echec::APart`, que la reponse rend dans `refus.a_part`) ; la fiche dit quoi corriger pour
//!    chaque classe qu'elle refuse ;
//! 5. dans `servir`, son bras est `m::route(porte, charge)`.
//!
//! Ce que les routes partagent (l'encart, le nom d'un salarie) est ici ; la pastille, `quand` et `compte` sont a
//! l'ecran du socle (`socle::ecran`), qui ecrit (`INTERFACE`) et quand (`maintenant`) a la compagnie.
//!
//! SOUS LES ROUTES, ce qu'elles font, au-dessus de la compagnie (la crate `compagnie`) et de l'import (la crate
//! `import`) : la compagnie qu'une route sert (`service`), l'etat garde d'un mois (`etat_garde`), les gestes de la
//! compagnie qui appellent des routes (`gestes`), le metier qu'elles partagent (`metier`), ce que l'import compose et
//! ecrit pour elles (`importation`), les obligations d'un arret (`obligations`), les regularisations
//! (`regularisation`), l'Historique d'un mois (`historique_mois`), l'apercu d'une DSN (`apercu_dsn`), ce que la veille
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
pub mod convention;
pub mod bulletin;
mod etablissements;
mod atmp;
mod temps;
pub mod import;
mod imprevus;
pub mod filet;
pub mod etapes;
pub mod rappels;
mod mois;
pub mod propositions;
pub mod accueil;
pub mod catalogue;
pub mod declaration;
pub mod affiche;
mod ecran;

mod apercu_dsn;
pub mod etat_garde;
pub mod gestes;
mod historique_mois;
pub mod horloge;
mod importation;
mod messages;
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
/// (`catch_unwind` n'y peut rien), il fermerait la fenetre. Dans le navigateur, le module n'a qu'un fil : sa pile a la
/// meme taille, posee a l'edition des liens (`atelier/sources/.cargo/config.toml`, `[target.wasm32-wasip1]`).
pub(crate) const PILE_D_UNE_ROUTE: usize = 8 * 1024 * 1024;

/// Un fil qui sert des routes dans la fenetre (une connexion, la file des etats, la veille, un passage en fond), avec
/// la pile qu'il leur faut (`PILE_D_UNE_ROUTE`). Vrai s'il a demarre ; un fil qui ne demarre pas se dit ici, et `f` ne
/// se fait pas. Dans le navigateur (WASI), aucun fil ne demarre : la file des etats fait alors son travail sur le fil
/// qui l'attend (`etat_garde::Fil`).
pub fn fil_de_routes<F: FnOnce() + Send + 'static>(f: F) -> bool {
    match std::thread::Builder::new().stack_size(PILE_D_UNE_ROUTE).spawn(f) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("Un fil du moteur ne demarre pas : {}.", e);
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

/// BRANCHE L'ENGAGEMENT SUR CE QUI L'ENTOURE, a l'entree de toute commande du moteur et de toute route servie : le temoin
/// des recalculs refuses (`compagnie::incidents::brancher_l_engagement`) et ce qui dit si l'avenant d'un contrat parti
/// modifie un article (`contrats::avenant_modifie`, `engagement::etats::poser_l_avenant`).
pub fn brancher() {
    compagnie::incidents::brancher_l_engagement();
    ::engagement::etats::poser_l_avenant(contrats::avenant_modifie);
}

/// Le fil remis propre apres une route servie dans la fenetre (`dans_la_fenetre`, `etat_garde::FileDesEtats`) : plus
/// de mot de passe tape, aucun registre de lectures ouvert.
pub(crate) fn remettre_le_fil() {
    compagnie::coffre::oublier_mot_de_passe_tape();
    socle::fichiers::fermer_tout();
}

/// UNE ROUTE SERVIE DANS LA FENETRE, ET CE QU'ELLE LAISSE SUR SON FIL. La fenetre sert ses routes dans son
/// processus (`interface::api::route`, la file des etats), et le fil d'une connexion en sert d'autres ensuite. Cette
/// fonction fait la route (`servir_la_route`), gardee d'une panique (une route qui tombe rend un refus `DefautDuLogiciel`
/// et le fil continue), puis remet le fil propre, quoi qu'il soit arrive : le mot de passe tape oublie (`coffre::TAPE` :
/// il ne survit jamais a sa route), le registre des lectures qu'un calcul aurait laisse ouvert en tombant ferme
/// (`fichiers::suivre`).
///
/// `moteur route` et la ligne de commande (`commandes::Cadre`) appellent `commande` directement : le processus meurt avec
/// sa commande, et le mot de passe qu'elle a fait taper (`demande::ATaper`) sert a toute la commande.
pub fn dans_la_fenetre(o: &Options, route: Route, charge: &Charge) -> Reponse {
    garde_dans_la_fenetre(route, || servir_la_route(o, route, charge))
}

/// LA GARDE D'UNE ROUTE DANS LA FENETRE (`dans_la_fenetre`, et une route que la fenetre fait elle-meme parce qu'elle y
/// joint ce qu'elle seule tient : `compagnies-garder` et le lacher de ses envois en fond) : la panique gardee, le fil
/// remis. Ses marches, `faire` les prend.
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
        (Some(s), _) => format!(" ({})", s),
        (None, Some(s)) => format!(" ({})", s),
        (None, None) => String::new(),
    };
    erreur(Classe::DefautDuLogiciel, format!("Défaut du logiciel : la route {} s'est arrêtée{}.", route, pourquoi))
}

/// `moteur route [--racine R] [--date D]` : la demande lue en sa forme (`Demande::lire`), sans ses secrets
/// (`Charge::sans_les_secrets` : l'entree standard est celle d'un programme), puis servie.
pub fn commande(o: &Options, entree: &str) -> Reponse {
    commande_et_route(o, entree).1
}

/// `commande`, et la route que la demande nomme : aucune, pour une demande qui ne se lit pas (sa reponse est le refus
/// qui le dit).
pub(crate) fn commande_et_route(o: &Options, entree: &str) -> (Option<Route>, Reponse) {
    match Demande::lire(entree) {
        Ok(mut d) => {
            d.charge.sans_les_secrets(d.route);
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

/// La route `route` servie sur `charge`, et ce que l'ecran et le LLM en lisent (`Reponse`). TOUTE ROUTE SE SERT EN
/// MARCHES (`marche`) : tant que lire un mois calcule et range des paies, une route ne se sert qu'apres celle d'avant
/// (`servir_une_fois`). UN ACTE A QUI RIEN N'A ETE TAPE refuse sans rien ecrire, la question a part
/// (`compagnie::demande::ATaper`) : elle se pose ici, hors de toute marche, et l'acte se sert de nouveau, le mot de passe
/// tape dans sa charge ; l'humain qui ne le tape pas fait le refus de l'acte.
pub(crate) fn servir_la_route(o: &Options, route: Route, charge: &Charge) -> Reponse {
    let mut charge = std::borrow::Cow::Borrowed(charge);
    loop {
        let a = match servir_une_fois(o, route, &charge) {
            Ok(r) => return r,
            Err(a) => a,
        };
        match a.taper() {
            Ok(m) => charge = std::borrow::Cow::Owned(charge.avec_le_mot_de_passe(m)),
            Err(e) => return marche(|| rendre(o, route, Err(case_nommee(route, e)), false)),
        }
    }
}

/// La route servie une fois, ou la question d'un mot de passe a taper, que la route a rendue sans rien ecrire. Une route
/// se sert en une marche, prise ici ; celle qui va au reseau prend les siennes (`TroisTemps`), et ce qu'elle rend se
/// range dans une marche de plus.
fn servir_une_fois(o: &Options, route: Route, charge: &Charge) -> Result<Reponse, compagnie::demande::ATaper> {
    // Ce que la compagnie porte (les engagements, leurs paies, les imprevus) se lit une fois par geste (`socle::forme::geste`).
    let _geste = socle::forme::geste();
    brancher();
    let journal_avant = envois::journal::ecritures_du_fil();
    let servie = || servir(o, route, charge).map_err(|e| case_nommee(route, e));
    let rendu = match en_trois_temps(route) {
        Some(_) => servie(),
        None => marche(servie),
    };
    if let Some(a) = rendu.as_ref().err().and_then(|e| e.forme_a_part::<compagnie::demande::ATaper>()) {
        return Err(a.clone());
    }
    let au_journal = envois::journal::ecritures_du_fil() != journal_avant;
    Ok(marche(|| rendre(o, route, rendu, au_journal)))
}

/// UN ACTE QUE LA FENETRE SERT ELLE-MEME (`compagnie-supprimer`, qui lache ce qu'elle tient), comme la porte
/// (`servir_la_route`) : refuse parce que rien n'a ete tape (`compagnie::demande::ATaper`), la question se pose ici, hors
/// de toute marche, et l'acte se refait, le mot de passe tape.
pub fn en_tapant<T>(tape: Option<&socle::secret::Secret>, f: impl Fn(Option<&socle::secret::Secret>) -> R<T>) -> R<T> {
    let mut tape = tape.cloned();
    loop {
        match f(tape.as_ref()) {
            Err(e) => match e.forme_a_part::<compagnie::demande::ATaper>().cloned() {
                Some(a) => tape = Some(a.taper()?),
                None => return Err(e),
            },
            fait => return fait,
        }
    }
}

/// `f`, EN UNE MARCHE (`socle::marche`) : une route (`servir_la_route`), un pas de la file des etats
/// (`etat_garde::FileDesEtats`), ce que la fenetre fait elle-meme d'une compagnie (la supprimer, la garder) ou range
/// pour elle (le Drive lu a l'ouverture, les reponses de l'editeur).
pub fn marche<T>(f: impl FnOnce() -> T) -> T {
    socle::marche::faire(f)
}

/// CE QUE LA ROUTE REND, reussite ou refus, est ce que l'ecran lit : ses phrases passent ici (`phrase_a_sa_place`).
/// `au_journal` : elle a ecrit au journal des envois.
fn rendre(o: &Options, route: Route, rendu: R<Rendu>, au_journal: bool) -> Reponse {
    let racine = crate::service::compagnie_nommee(o).then(|| crate::service::racine_de(o));
    socle::compteurs::mesurer(socle::compteurs::Etape::Phrases, || {
        if let (Ok(v), Some(r)) = (&rendu, &racine) {
            if !accueil::est_de_l_installation(route) && catalogue::dans(catalogue::ROUTES, route).is_none() {
                phrase_a_sa_place(r, route, v);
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
/// tout autre refus, tel quel. La seule fabrique de cette phrase, quelle que soit l'entree qui lit la charge (la route
/// servie, la fenetre qui lit une charge avant elle).
#[track_caller]
pub fn case_nommee(route: Route, e: Echec) -> Echec {
    let phrase = match e.case_refusee() {
        Some(c) => socle::forme::case_refusee(&libelle_de_la_case(route, &c.case), &c.detail),
        None => return e,
    };
    socle::echec::noter_echec(e.classe, &phrase);
    Echec { phrase, ..e }
}

/// LE LIBELLE D'UNE CASE DE LA CHARGE DE `route`, tel que l'ecran le montre : une cle, par le champ de sa fiche
/// (`catalogue::Champ`) ; la case que nomme un changement (`{"case": "salaire_mensuel", …}`), par la carte
/// (`engagement::carte::libelle_de_la_case`). Sans libelle, la case se dit par sa cle.
fn libelle_de_la_case(route: Route, case: &socle::echec::CaseDeLaSaisie) -> String {
    use socle::echec::CaseDeLaSaisie;
    let libelle = match case {
        CaseDeLaSaisie::Cle(cle) => catalogue::FICHES.iter().find_map(|l| catalogue::dans(l, route)).and_then(|f| f.charge.champs.iter().find(|c| c.champ.nom == cle)).map(|c| c.champ.libelle.texte()),
        CaseDeLaSaisie::DUnChangement(cle) => ::engagement::carte::libelle_de_la_case(cle),
    };
    match (libelle, case) {
        (Some(l), _) => l.to_string(),
        (None, CaseDeLaSaisie::Cle(cle) | CaseDeLaSaisie::DUnChangement(cle)) => cle.clone(),
    }
}

/// LA ROUTE `route` SERVIE : ce qu'elle rend, ou son refus. L'aiguillage, rien d'autre.
fn servir(o: &Options, route: Route, charge: &Charge) -> R<Rendu> {
    // Le mot de passe du logiciel tape pour cette route ouvre aussi le coffre (`coffre::retenir_mot_de_passe_tape`) ;
    // dans la fenetre, le temps de cette route seulement (`dans_la_fenetre`).
    if let Some(m) = charge.mot_de_passe() {
        compagnie::coffre::retenir_mot_de_passe_tape(m);
    }
    // UNE ROUTE QUI TOMBE, pour les essais seulement (`garde_reseau::en_essai`, que Cargo pose) : la fenetre doit rendre
    // un refus et servir la suivante (`dans_la_fenetre`, `tests/routes/`). Le fil est laisse sale
    // expres, comme un calcul qui tombe le laisserait. Hors des essais, elle n'existe pas.
    if route == Route::EssaiDefautDuLogiciel {
        if !socle::garde_reseau::en_essai() {
            return Err(enveloppe::route_inconnue(route.nom()));
        }
        panic!("la route d'essai tombe expres");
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
    if route == Route::Routes {
        return catalogue::route(route, charge);
    }
    // UNE ROUTE QUI PORTE UN MOIS LIT LA CONFIGURATION DE CE MOIS (`Contexte::du_mois`) : sa paie, sa DSN et ses documents
    // se font sous les valeurs qui valaient alors, jamais sous celles d'aujourd'hui. Un mois qui ne se lit pas refuse la
    // route, rien ne s'ecrit.
    let t = TroisTemps { route, options: o, charge };
    let rendu = match en_trois_temps(route) {
        Some(f) => f(&t, charge),
        None => t.marche(|porte| aiguiller(porte, charge)),
    };
    // UN ACTE REFUSE PARCE QU'UN MANQUE DE « POUR DEMARRER » LE BLOQUE (une case qu'il exige, le taux AT/MP, l'effectif :
    // sa classe le dit) dit tout ce qui manque encore, pas un manque a la fois. Tout autre refus dit ce qui corrige CE
    // geste, et se dit seul.
    let bloque_au_demarrage = |e: &Echec| matches!(e.classe, Some(Classe::CaseExigee | Classe::TauxAtmpAbsent | Classe::EffectifAbsent));
    match rendu {
        Err(e) if est_une_ecriture(route) && bloque_au_demarrage(&e) => {
            // Un refus qui porte une autre donnee a part que la case a remplir (l'etat d'un mois, les anomalies d'une
            // fiche, un chemin) se dit seul ; celui qui porte sa case la garde, et la suite s'y ajoute.
            let sa_case = e.forme_a_part::<droit::fiche::CaseARemplir>().is_some();
            if e.a_part.is_some() && !sa_case {
                return Err(e);
            }
            match t.marche(|p| declarations::demarrage::a_la_suite(p.ctx, &e.phrase)) {
                Ok(Some(suite)) => Err(e.reformuler(|p| format!("{}{}", p, suite))),
                Ok(None) => Err(e),
                // « Pour demarrer » qui ne se lit pas : une panne remonte telle quelle, sa classe avec elle ; un manque
                // qu'il rencontre se dit a la suite du refus, qui garde sa case s'il en porte une.
                Err(m) if !m.dit_un_manque() => Err(m),
                Err(m) if sa_case => Err(e.reformuler(|p| format!("{} {}", p, m.phrase))),
                Err(m) => Err(Echec { a_part: m.a_part, ..e.reformuler(|p| format!("{} {}", p, m.phrase)) }),
            }
        }
        autre => autre,
    }
}

/// LA COMPAGNIE QUE LA ROUTE OUVRE, et le barrage d'une valeur a saisir de nouveau (`service::contexte_de_la_route`).
/// UNE ROUTE QUI PORTE UN MOIS LIT LA CONFIGURATION DE CE MOIS (`Contexte::du_mois`) : sa paie, sa DSN et ses documents se
/// font sous les valeurs qui valaient alors, jamais sous celles d'aujourd'hui. Un mois qui ne se lit pas refuse la route,
/// rien ne s'ecrit.
fn contexte(o: &Options, route: Route, charge: &Charge) -> R<droit::contexte::Contexte> {
    socle::compteurs::mesurer(socle::compteurs::Etape::OuvrirLaCompagnie, || match charge.mois()? {
        Some(m) => contexte_de_la_route(o, route)?.du_mois(m),
        None => contexte_de_la_route(o, route),
    })
}

/// UNE ROUTE QUI VA AU RESEAU, EN TROIS TEMPS (`AGENTS.md`, « Une marche après l'autre ») : ce qu'elle prepare et ce
/// qu'elle range sont chacun une marche (`marche`), sur la compagnie lue a son tour ; entre les deux, le transport, hors
/// de toute marche, ne recoit que sa demande et ne lit rien de la compagnie. Son module la sert par
/// `route(&TroisTemps, &Charge)`, a sa place dans `EN_TROIS_TEMPS` : la porte ne prend pas la marche pour elle.
pub(crate) struct TroisTemps<'a> {
    route: Route,
    options: &'a Options,
    charge: &'a Charge,
}

impl TroisTemps<'_> {
    /// `f`, EN UNE MARCHE, sur la compagnie lue a son tour (une porte neuve) : ce qu'une marche d'avant avait lu ne passe
    /// pas.
    pub(crate) fn marche<T>(&self, f: impl FnOnce(&Porte) -> R<T>) -> R<T> {
        marche(|| {
            socle::forme::relire_le_geste();
            let ctx = contexte(self.options, self.route, self.charge)?;
            f(&Porte { route: self.route, ctx: &ctx, options: self.options })
        })
    }

}

/// LES TEMPS D'UN ENVOI : preparer et ranger, chacun en une marche (`en_marche`) ; entre les deux, le transport
/// (`au_reseau`), dont la fonction n'emporte que sa demande (`'static` : rien de ce qu'une marche a lu, ni la
/// compagnie). `TroisTemps` les fait chacun a son tour ; `UneMarche`, dans la marche ou l'envoi est demande (l'horloge
/// du banc, un envoi qui suit un autre geste).
pub trait Temps {
    fn en_marche<T>(&self, f: impl FnOnce(&droit::contexte::Contexte) -> R<T>) -> R<T>;
    fn au_reseau<T>(&self, f: impl FnOnce() -> T + Send + 'static) -> T;
}

impl Temps for TroisTemps<'_> {
    fn en_marche<T>(&self, f: impl FnOnce(&droit::contexte::Contexte) -> R<T>) -> R<T> {
        self.marche(|p| f(p.ctx))
    }

    fn au_reseau<T>(&self, f: impl FnOnce() -> T + Send + 'static) -> T {
        f()
    }
}

/// Un envoi fait dans la marche ou il est demande, sur la compagnie `0`.
pub struct UneMarche<'a>(pub &'a droit::contexte::Contexte);

impl Temps for UneMarche<'_> {
    fn en_marche<T>(&self, f: impl FnOnce(&droit::contexte::Contexte) -> R<T>) -> R<T> {
        f(self.0)
    }

    fn au_reseau<T>(&self, f: impl FnOnce() -> T + Send + 'static) -> T {
        f()
    }
}

/// Le service d'un module dont des routes vont au reseau : il prend ses marches (`TroisTemps`).
type EnTroisTemps = fn(&TroisTemps, &Charge) -> R<Rendu>;

/// LES MODULES DONT DES ROUTES VONT AU RESEAU, chacun son service en trois temps. Ses autres routes y sont une marche.
const EN_TROIS_TEMPS: &[(&[catalogue::Fiche], EnTroisTemps)] = &[(depots::ROUTES, depots::route), (drive::ROUTES, drive::route), (coffre::ROUTES, coffre::route)];

/// Le service en trois temps du module de `route`, s'il en a un.
fn en_trois_temps(route: Route) -> Option<EnTroisTemps> {
    EN_TROIS_TEMPS.iter().find(|(l, _)| catalogue::dans(l, route).is_some()).map(|(_, f)| *f)
}

/// L'AIGUILLAGE d'une route servie en une marche, sur la compagnie que `porte` ouvre.
fn aiguiller(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let (route, ctx, o) = (porte.route, porte.ctx, porte.options);
    let dans = |l: &[catalogue::Fiche]| catalogue::dans(l, route).is_some();
    match route {
        // Les modules branches sur l'enveloppe : leur charge lue en sa forme, leur rendu ecrit depuis la sienne.
        _ if dans(bulletin::ROUTES) => bulletin::route(porte, charge),
        _ if dans(metiers::ROUTES) => metiers::route(porte, charge),
        _ if dans(rubriques::ROUTES) => rubriques::route(porte, charge),
        _ if dans(plan_comptable::ROUTES) => plan_comptable::route(porte, charge),
        _ if dans(libelles_courts::ROUTES) => libelles_courts::route(porte, charge),
        // L'etat d'un mois : l'etat garde, ecrit apres chaque ecriture, lu tel quel (`etat_garde`).
        _ if dans(crate::etat_garde::ROUTES) => crate::etat_garde::route(o, porte, charge),
        // Un geste de l'ecran, une route : un module par geste.
        _ if dans(mois::ROUTES) => mois::route(porte, charge),
        _ if dans(convention_du_metier::ROUTES) => convention_du_metier::route(porte, charge),
        // Ce que la compagnie a deja ecrit, propose pendant qu'on tape un texte libre.
        _ if dans(propositions::ROUTES) => propositions::route(porte, charge),
        // Lire sa convention, dans le texte que le dossier de la compagnie garde.
        _ if dans(convention::ROUTES) => convention::route(porte, charge),
        _ if dans(etapes::ROUTES) => etapes::route(porte, charge),
        _ if dans(engagement::ROUTES) => engagement::route(porte, charge),
        _ if dans(contrats::ROUTES) => contrats::route(porte, charge),
        _ if dans(modeles_contrat::ROUTES) => modeles_contrat::route(porte, charge),
        _ if dans(documents::ROUTES) => documents::route(porte, charge),
        _ if dans(imprevus::ROUTES) => imprevus::route(porte, charge),
        // Les obligations d'un arret : le jour ou la compagnie l'a su, la declaration d'accident faite.
        _ if dans(crate::obligations::ROUTES) => crate::obligations::route(porte, charge),
        _ if dans(fiches::ROUTES) => fiches::route(porte, charge),
        _ if dans(identite::ROUTES) => identite::route(porte, charge),
        // Les organismes et les contrats de la DSN : lus, et composes quand la compagnie les enregistre (`organismes`).
        _ if dans(crate::gestes::organismes::ROUTES) => crate::gestes::organismes::route(porte, charge),
        _ if dans(filet::ROUTES) => filet::route(porte, charge),
        _ if dans(import::ROUTES) => import::route(porte, charge),
        _ if dans(archives::ROUTES) => archives::route(porte, charge),
        _ if dans(historique::ROUTES) => historique::route(porte, charge),
        // L'Historique d'un mois : ses documents, ses envois et leurs retours, lus (lecture seule).
        Route::HistoriqueMois => crate::historique_mois::route(porte, charge),
        _ if dans(dossier_salarie::ROUTES) => dossier_salarie::route(porte, charge),
        _ if dans(ouverture::ROUTES) => ouverture::route(porte, charge),
        _ if dans(redire::ROUTES) => redire::route(porte, charge),
        _ if dans(rappels::ROUTES) => rappels::route(porte, charge),
        // Les conseils « Le saviez-vous ? » : le conseil du jour, ceux du dossier d'un salarie, le resume de l'accueil.
        _ if dans(crate::gestes::conseils::ROUTES) => crate::gestes::conseils::route(porte, charge),
        // L'ouverture du logiciel et la veille : sauvegarder, relever les retours, les signatures et les fiches, sans
        // jamais echouer. ATTENTION : hors d'une compagnie fictive, cette route va au reseau (net-entreprises, Urssaf,
        // boite courriel, Drive, serveur des incidents).
        _ if dans(crate::gestes::ouverture::ROUTES) => crate::gestes::ouverture::route(porte, charge),
        // Le banc : l'horloge de la compagnie fictive (rattraper ce qui etait du, ce que le bandeau « pendant votre
        // absence » lit ; `horloge::HorlogeFictive`).
        Route::HorlogeRattraper => crate::horloge::route(ctx, charge),
        autre => Err(enveloppe::route_inconnue(autre.nom())),
    }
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
    // Une reponse sans phrase ne passe pas la porte : `Rendu::de` la refuse.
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

/// Les routes qui ecrivent ou engagent, d'apres l'acte de leur fiche : apres elles, la fenetre verifie les etats des mois
/// (`interface/api.rs`), et la reponse le dit (`Reponse::ecrit`).
pub fn est_une_ecriture(route: Route) -> bool {
    catalogue::FICHES.iter().any(|l| catalogue::dans(l, route).is_some_and(|f| f.acte != catalogue::Acte::Lit))
}

declaration::charge! {
    /// La charge d'une route qui ne prend rien, ou d'un geste dont les cases font toute la charge : `{}`.
    #[derive(Debug, Clone, serde::Serialize)]
    pub(crate) struct SansCharge {}
}

/// UN ENCART, tel que la page le dessine (`encart` de js/tuyau.js) : un titre en gras, sa phrase, la couleur de l'etat.
/// La page n'ecrit aucune phrase : ce qu'une boite dit d'un cas, la route le rend ainsi.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Encart {
    pub couleur: &'static str,
    pub titre: String,
    pub phrase: String,
}

impl Encart {
    pub(crate) fn de(etat: socle::ecran::EtatDEcran, titre: impl Into<String>, phrase: impl Into<String>) -> Encart {
        Encart { couleur: couleur_de_l_etat(etat), titre: titre.into(), phrase: phrase.into() }
    }

    /// L'encart en une ligne pour `moteur route --texte` : « titre : phrase ».
    pub(crate) fn en_ligne(&self) -> String {
        [self.titre.as_str(), self.phrase.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" : ")
    }
}

