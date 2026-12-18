//! `/api/<route>` : ce que la page demande, rendu dans l'enveloppe des routes (`routes::enveloppe::Reponse`), la meme
//! que `moteur route`.
//!
//! LES ROUTES TOURNENT DANS LE PROCESSUS DE LA FENETRE :
//! `route`, et pourquoi rien ne reste a part. Rien d'autre ne passe ici que les routes du catalogue : les gestes du poste
//! (ouvrir, choisir un dossier) et la veille sont ceux de la fenetre (`poste.rs`, `Fenetre::lanceur`).

use std::path::Path;

use routes::catalogue::Route;
use routes::enveloppe::{Charge, LacherLaCompagnie, Reponse};
use socle::forme::PhraseMasquee;

/// Une route du moteur, servie ICI, dans le processus de la fenetre :
/// sous Windows, un processus par route coutait 120 a 260 ms de plus a chaque appel (l'antivirus inspecte chaque
/// lancement et chaque lecture d'un processus neuf), et les baremes, referentiels et catalogues se relisaient a chaque
/// fois ; ici ils restent en memoire tant que leur fichier ne change pas (`fichiers::json_en_cache` et les caches qui
/// s'en servent). Rend sa reponse entiere.
///
/// Rien ne reste dans un processus a part. Ce que le processus separe protegeait est tenu ici : une panique rend un
/// refus et la fenetre reste (`routes::dans_la_fenetre`, `panic = "unwind"` en `release`) ; le mot de passe tape est
/// oublie a la fin de sa route, quoi qu'il arrive ; la compagnie vient de `racine`, jamais d'une variable du processus ;
/// une route est une marche, une seule a la fois pour tout le programme (`routes::marche`) ; les sorties reseau passent
/// par `garde_reseau` aussi. Seul `maj::controler` lance encore un processus : il eprouve le NOUVEAU programme, qui n'est pas celui-ci.
pub fn route(racine: &Path, nom: Route, charge: &Charge) -> Reponse {
    // LE FIL (`diagnostic`) : une route que la page n'a pas demandee (la veille, le filet, le fond) s'y note ici ; celle de
    // la page se note dans `repondre`, avec ce que la page a fait avant.
    if DANS_LA_PAGE.with(std::cell::Cell::get) {
        return route_seule(racine, nom, charge, None);
    }
    let debut = std::time::Instant::now();
    let debut_ms = socle::temps::maintenant_ms();
    let avant = socle::compteurs::du_dernier_geste().numero();
    let r = route_seule(racine, nom, charge, None);
    let compteurs = socle::compteurs::depuis(avant);
    let duree = debut.elapsed();
    noter_au_fil(racine, compagnie::diagnostic::OrigineDeLAppel::Fond, nom, charge, &r, duree, compteurs.as_ref());
    // Une panne qu'aucune page ne regarde va a l'editeur, comme celle de la page.
    noter_le_refus(racine, nom, charge, &r, duree, debut_ms, routes::filet::RefusANoter::Pannes);
    r
}

/// LA ROUTE `nom` AU FIL (`diagnostic::noter_route`), son issue (`issue`) et sa charge telle qu'elle se note, que sa
/// reponse `r` porte, masquee sous le geste de la route (`Reponse::charge_notee`) : ses cases mot de passe masquees, et ce
/// qui peut y designer une personne reduit a sa forme. Une charge qui ne se masque pas (la table des fiches ne dit pas
/// une case) se note sans charge, et sa panne se dit au fil.
fn noter_au_fil(racine: &Path, origine: compagnie::diagnostic::OrigineDeLAppel, nom: Route, charge: &Charge, r: &Reponse, duree: std::time::Duration, compteurs: Option<&socle::compteurs::Compteurs>) {
    let issue = issue(r);
    let issue = issue.as_ref().map(|_| ()).map_err(|(classe, phrase)| (*classe, phrase));
    match r.charge_notee(nom, charge, racine) {
        Ok(notee) => compagnie::diagnostic::noter_route(racine, origine, nom.nom(), routes::est_une_ecriture(nom), Some(&notee), duree, compteurs, issue),
        Err(e) => {
            compagnie::diagnostic::noter_moteur(socle::cite!("La charge de {} ne se masque pas : ", nom).masquee().puis(e.phrase.masquee()));
            compagnie::diagnostic::noter_route(racine, origine, nom.nom(), routes::est_une_ecriture(nom), None, duree, compteurs, issue);
        }
    }
}

/// L'issue d'une reponse telle que le fil la note : rien, ou la classe et la phrase du refus, telle qu'elle part a
/// l'editeur (`Refus::pour_l_editeur` : ce qui a ete tape dans une case, masque).
fn issue(r: &Reponse) -> Result<(), (&'static str, socle::forme::PhraseMasquee)> {
    match r.refus() {
        Some(x) => Err((socle::echec::classe_notee(x.classe), x.pour_l_editeur().0)),
        None => Ok(()),
    }
}

thread_local! {
    /// Vrai le temps d'une requete de la page (`repondre`) : ses routes internes ne se notent pas une a une dans le fil.
    static DANS_LA_PAGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `lacher` : ce par quoi la fenetre lache la compagnie, quand la route remplace son dossier (`LacherLaCompagnie`).
fn route_seule(racine: &Path, nom: Route, charge: &Charge, lacher: Option<LacherLaCompagnie>) -> Reponse {
    let o = routes::enveloppe::Options { lacher, ..routes::enveloppe::Options::de_la_compagnie(racine) };
    // LE BANC D'ESSAI (l'atelier seulement) : chaque route que la fenetre sert -- la page, la veille --
    // passe par l'enregistreur, qui garde celles qu'il enregistre dans le scenario, avec leur charge et leur instant
    // (`scenario::Enregistreur::route`).
    #[cfg(feature = "atelier")]
    if let Some(e) = routes::scenario::enregistreur_actif() {
        return e.route(racine, nom, charge, || routes::dans_la_fenetre(&o, nom, charge));
    }
    routes::dans_la_fenetre(&o, nom, charge)
}

/// « Un probleme, une idee ? » part en fond : `signalement-envoyer` a enregistre le message et rendu la main ; il part,
/// le temps du serveur de l'editeur, sans que la page attende (`routes::filet::faire_partir_les_messages`).
fn signalements_en_fond(racine: &Path) {
    let o = routes::enveloppe::Options::de_la_compagnie(racine);
    routes::en_fond(move || routes::filet::faire_partir_les_messages(&o));
}

/// Un incident note pendant la seance part aussitot, en fond, sans que la page attende
/// (`routes::filet::faire_partir_les_incidents`).
fn incidents_en_fond(racine: &Path) {
    let r = racine.to_path_buf();
    routes::en_fond(move || routes::filet::faire_partir_les_incidents(&r));
}

/// LA PAGE D'UNE COMPAGNIE OUVERTE : chaque route, l'ecran d'un mois et l'ouverture compris, servie comme `moteur route`
/// la sert (`routes::dans_la_fenetre`).
fn traiter(racine: &Path, nom: Route, charge: &Charge, lacher: Option<LacherLaCompagnie>) -> Reponse {
    // Dans la page, la route ne se note pas une a une dans le fil (`route`) : `repondre` la note.
    let r = route_seule(racine, nom, charge, lacher);
    if nom == Route::SignalementEnvoyer && r.est_rendue() {
        signalements_en_fond(racine);
    }
    r
}

/// La reponse a `/api/<nom>`, dans l'enveloppe des routes. `lacher` : ce par quoi la fenetre lache la compagnie ouverte,
/// passe a la route par ses options (`LacherLaCompagnie`).
pub fn repondre(racine: &Path, nom: Route, charge: &Charge, lacher: Option<LacherLaCompagnie>) -> Reponse {
    let debut = std::time::Instant::now();
    let debut_ms = socle::temps::maintenant_ms();
    let avant = DANS_LA_PAGE.with(|d| d.replace(true));
    // LES COMPTEURS DU GESTE (`socle::compteurs`) : ceux du geste que la route a ouvert sur ce fil.
    let geste_avant = socle::compteurs::du_dernier_geste().numero();
    let rendu = traiter(racine, nom, charge, lacher);
    let compteurs = socle::compteurs::depuis(geste_avant);
    DANS_LA_PAGE.with(|d| d.set(avant));
    let duree = debut.elapsed();
    // LE FIL : la route de la page, sa charge mise en forme, sa duree, son issue. Une erreur de la page (`incident-navigateur`)
    // s'y dit comme telle.
    if nom == Route::IncidentNavigateur {
        // Relue pour le fil seulement : la route l'a deja servie (et son refus est deja note).
        let dit = match charge.lire::<compagnie::incidents::RapportNavigateur>() {
            Ok(r) => {
                let texte = |s: &str, limite: usize| PhraseMasquee::du_texte(s).coupee(limite);
                let ou = match (&r.fichier, r.ligne) {
                    (Some(f), Some(l)) => PhraseMasquee::mots(" (").puis(texte(f, 80)).puis(socle::cite!(":{})", l).masquee()),
                    (Some(f), None) => PhraseMasquee::mots(" (").puis(texte(f, 80)).puis_mots(")"),
                    (None, Some(l)) => socle::cite!(" (ligne {})", l).masquee(),
                    (None, None) => PhraseMasquee::default(),
                };
                PhraseMasquee::mots("erreur JS ").puis(texte(&r.genre, 80)).puis_mots(" : ").puis(texte(&r.message, 200)).puis(ou)
            }
            Err(e) => PhraseMasquee::mots("erreur JS, son rapport ne se lit pas : ").puis(e.phrase.masquee()),
        };
        compagnie::diagnostic::noter_moteur(dit);
        // L'incident que la route a note sur une ligne neuve part aussitot, en fond, si l'envoi est coche ; un doublon se
        // compte sur sa ligne et ne relance aucun envoi (`routes::filet::IncidentNote`, relu en sa forme). Une route qui a
        // refuse n'a rien note.
        let neuve = match rendu.refus() {
            Some(_) => Ok(false),
            None => rendu.lire::<routes::filet::IncidentNote>().map(|n| n.neuve),
        };
        match neuve {
            Ok(true) => incidents_en_fond(racine),
            Ok(false) => {}
            Err(r) => compagnie::diagnostic::noter_moteur(PhraseMasquee::mots("Ce que l'incident de la page a noté ne se relit pas : ").puis(r.pour_l_editeur().0)),
        }
    } else {
        noter_au_fil(racine, compagnie::diagnostic::OrigineDeLAppel::Page, nom, charge, &rendu, duree, compteurs.as_ref());
    }
    // La main decide de ce qui se note, pas le chemin : `moteur route` relaye par la fenetre ouverte
    // (`par_la_ligne_de_commande`) note ce qu'il noterait fenetre fermee.
    noter_le_refus(racine, nom, charge, &rendu, duree, debut_ms, routes::filet::RefusANoter::de_la_main(routes::journal_des_gestes::Main::du_geste()));
    rendu
}

/// LE REFUS QUE LA ROUTE `nom` A RENDU, AU JOURNAL DES INCIDENTS, s'il est de ceux que `quels` note
/// (`routes::filet::noter_le_refus`) ; une ligne neuve part aussitot, en fond, si l'envoi est coche ; un incident qui se
/// repete se compte sur sa ligne (`incidents::Notee`) et ne relance aucun envoi. Un journal qui refuse la note le dit au
/// fil du moteur.
fn noter_le_refus(racine: &Path, nom: Route, charge: &Charge, rendu: &Reponse, duree: std::time::Duration, debut_ms: u64, quels: routes::filet::RefusANoter) {
    match routes::filet::noter_le_refus(racine, nom, charge, rendu, duree, debut_ms, quels) {
        Ok(Some(n)) if n.neuve => incidents_en_fond(racine),
        Ok(Some(_) | None) => {}
        Err(e) => compagnie::diagnostic::noter_moteur(socle::cite!("Le refus de {} ne se note pas au journal des incidents : ", nom).masquee().puis(e.phrase.masquee())),
    }
}

/// UNE ROUTE DE L'INSTALLATION (`routes::accueil` : l'accueil des compagnies), servie sans compagnie : l'installation est
/// celle du programme.
pub fn route_de_l_installation(nom: Route, charge: &Charge) -> Reponse {
    let o = routes::enveloppe::Options::sans_compagnie();
    // LE BANC D'ESSAI (l'atelier seulement) : une compagnie ajoutee entre dans le scenario comme le decor de depart que le
    // rejeu refait (`scenario::rejouer`, le geste `ajouter`).
    #[cfg(feature = "atelier")]
    if nom == Route::CompagnieAjouter {
        if let Some(e) = routes::scenario::enregistreur_actif() {
            // Ce que le scenario retient d'une compagnie ajoutee : son nom, sa venue, et son dossier.
            use routes::scenario::{Genre, Geste};
            let rendu = e.geste(|| {
                let a: routes::accueil::ajout::ChargeAjouter = charge.lire().map_err(|e| routes::case_nommee(nom, e))?;
                let r = routes::dans_la_fenetre(&o, nom, charge);
                let ajoutee: routes::accueil::ajout::CompagnieQuiSOuvre = r.lire().map_err(routes::enveloppe::Refus::en_echec)?;
                let geste = Geste { nom: Some(a.nom.to_string()), venue: Some(a.venue), compagnie: Some(e.compagnie(&ajoutee.chemin)?), ..Geste::du_banc(Genre::Ajouter) };
                Ok((r, geste))
            });
            return match rendu {
                Ok(r) => r,
                Err(m) => Reponse::refusee_par(nom, routes::enveloppe::Refus::de(None, m.reclasser(socle::echec::Classe::Refuse))),
            };
        }
    }
    let r = routes::dans_la_fenetre(&o, nom, charge);
    // Un message ecrit a l'accueil part en fond, comme celui d'une compagnie (`signalements_en_fond`).
    if nom == Route::SignalementEnvoyer && r.est_rendue() {
        routes::en_fond(move || routes::filet::faire_partir_les_messages(&o));
    }
    r
}
