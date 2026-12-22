//! `/api/<route>` : ce que la page demande, rendu dans l'enveloppe des routes (`routes::enveloppe::Reponse`), la meme
//! que `moteur route`.
//!
//! LES ROUTES TOURNENT DANS LE PROCESSUS DE LA FENETRE :
//! `route`, et pourquoi rien ne reste a part. Rien d'autre ne passe ici que les routes du catalogue : les gestes du poste
//! (ouvrir, choisir un dossier) et la veille sont ceux de la fenetre (`poste.rs`, `Fenetre::lanceur`).

use std::path::Path;

use socle::echec::Classe;

use routes::catalogue::Route;
use routes::enveloppe::{Charge, LacherLaCompagnie, Reponse};

/// Les refus qui ne sont pas des defauts du logiciel : une saisie en cours, un mot de passe mal tape, un mois sans
/// paie, et ceux que la page traite elle-meme (une fiche refusee, un depot deja fait...). On ne les compte pas en incidents.
/// Une valeur a saisir de nouveau est deja chez l'editeur, une fois par case (`routes::non_lus`).
const PAS_DES_INCIDENTS: [Classe; 8] = [
    Classe::ValeurARedire,
    Classe::SaisieIncomplete,
    Classe::PreuveInsuffisante,
    Classe::AucunDocument,
    Classe::FicheRefusee,
    Classe::DsnDejaDeposee,
    Classe::RepetitionManquante,
    Classe::ModificationNonDeclarable,
];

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
    let avant = socle::compteurs::du_dernier_geste().numero();
    let r = route_seule(racine, nom, charge, None);
    let compteurs = socle::compteurs::depuis(avant);
    compagnie::diagnostic::noter_route(racine, compagnie::diagnostic::OrigineDeLAppel::Fond, nom.nom(), routes::est_une_ecriture(nom), &*charge.a_noter(nom), debut.elapsed(), compteurs.as_ref(), issue(&r));
    r
}

/// L'issue d'une reponse telle que le fil la note : rien, ou la classe et la phrase du refus.
fn issue(r: &Reponse) -> Result<(), (&str, &str)> {
    match r.refus() {
        Some(x) => Err((socle::echec::classe_notee(x.classe), x.phrase.as_str())),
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

/// CE QUE PORTE L'INCIDENT D'UN REFUS DE LA PAGE, de quoi rejouer la route : sa charge (mise en forme par la frontiere
/// quand l'incident se note), sa duree, l'etat du mois qu'elle touche (ou pourquoi il ne se lit pas), ce que le refus
/// portait pour la page.
#[derive(serde::Serialize)]
struct RefusDeLaPage<'a> {
    route: Route,
    charge: &'a Charge,
    duree_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    mois: Option<compagnie::diagnostic::EtatDuMois>,
    #[serde(skip_serializing_if = "Option::is_none")]
    etat_illisible: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refus: Option<&'a routes::enveloppe::APart>,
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
    // CE QUI SE NOTE de la charge (le fil, l'incident d'un refus) : ses cases mot de passe masquees (`Charge::a_noter`).
    let notee = charge.a_noter(nom);
    // LE FIL : la route de la page, sa charge mise en forme, sa duree, son issue. Une erreur de la page (`incident-navigateur`)
    // s'y dit comme telle.
    if nom == Route::IncidentNavigateur {
        // Relue pour le fil seulement : la route l'a deja servie (et son refus est deja note).
        let dit = match charge.lire::<compagnie::incidents::RapportNavigateur>() {
            Ok(r) => {
                let texte = |s: &str, limite: usize| compagnie::diagnostic::texte_en_forme(Some(racine), s, limite);
                let ou = match (&r.fichier, r.ligne) {
                    (Some(f), Some(l)) => format!(" ({}:{})", texte(f, 80), l),
                    (Some(f), None) => format!(" ({})", texte(f, 80)),
                    (None, Some(l)) => format!(" (ligne {})", l),
                    (None, None) => String::new(),
                };
                format!("erreur JS {} : {}{}", texte(&r.genre, 80), texte(&r.message, 200), ou)
            }
            Err(e) => format!("erreur JS, son rapport ne se lit pas : {}", e.phrase),
        };
        compagnie::diagnostic::noter_moteur(&dit);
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
            Err(r) => compagnie::diagnostic::noter_moteur(&format!("Ce que l'incident de la page a noté ne se relit pas : {}", r.phrase)),
        }
    } else {
        compagnie::diagnostic::noter_route(racine, compagnie::diagnostic::OrigineDeLAppel::Page, nom.nom(), routes::est_une_ecriture(nom), &*notee, duree, compteurs.as_ref(), issue(&rendu));
    }
    if let Some(r) = rendu.refus() {
        if !r.classe.is_some_and(|c| PAS_DES_INCIDENTS.contains(&c)) && nom != Route::IncidentNavigateur {
            // DE QUOI REJOUER LA ROUTE : sa charge mise en forme,
            // sa duree, l'etat du mois qu'elle touche, ce que le refus portait pour la page ; et la trace -- l'endroit du
            // code et la chaine des echecs. Le fil et la machine s'y ajoutent dans `incidents::noter`.
            let (mois, etat_illisible) = match charge.mois() {
                Ok(Some(m)) => match compagnie::diagnostic::etat_du_mois(racine, m) {
                    Ok(etat) => (Some(etat), None),
                    Err(e) => (None, Some(e.en_lignes())),
                },
                Ok(None) => (None, None),
                Err(e) => (None, Some(e.en_lignes())),
            };
            let detail = RefusDeLaPage {
                route: nom,
                charge: &notee,
                duree_ms: duree.as_millis() as u64,
                mois,
                etat_illisible,
                refus: r.a_part.as_ref(),
            };
            let trace = compagnie::diagnostic::trace_du_refus(racine, &r.phrase, debut_ms);
            // Noter l'incident ecrit dans la compagnie : une marche ; il part aussitot, en fond, si l'envoi est coche.
            match routes::marche(|| compagnie::incidents::depuis_exception(racine, r.classe, &r.phrase, None, nom.nom(), detail, trace.as_deref())) {
                // Un incident qui se repete se compte sur sa ligne (`incidents::Notee`) : il ne relance aucun envoi.
                Ok(Some(n)) if n.neuve => incidents_en_fond(racine),
                Ok(Some(_) | None) => {}
                Err(e) => compagnie::diagnostic::noter_moteur(&format!("Le refus de {} ne se note pas au journal des incidents : {}", nom, e.phrase)),
            }
        }
    }
    noter_les_fautes_dites_a_leur_place(racine, nom, debut_ms, rendu.refus().map(|r| r.phrase.as_str()));
    match rendu.refus().is_some_and(|r| socle::echec::dit_le_logiciel(&r.phrase)) {
        true => rendu.refus_suivi_de(ce_que_sait_l_editeur(racine)),
        false => rendu,
    }
}

/// La route pendant laquelle une faute du logiciel s'est dite a sa place : ce que son incident porte.
#[derive(serde::Serialize)]
struct FauteALaPlace {
    route: Route,
}

/// LES FAUTES DU LOGICIEL QU'UNE ROUTE A DITES A LEUR PLACE, dans sa reponse (la ligne d'un mois, une rubrique), sans se
/// refuser : chacune se note comme un incident, a l'endroit du code ou elle est nee, et part comme les autres ; la personne
/// lit qu'elle n'a rien a corriger, l'editeur doit donc le savoir. Celle qui a refuse la route (`refusee`) l'est deja.
fn noter_les_fautes_dites_a_leur_place(racine: &Path, nom: Route, debut_ms: u64, refusee: Option<&str>) {
    let mut neuve = false;
    for f in socle::echec::fautes_du_logiciel_depuis(debut_ms) {
        if refusee.is_some_and(|r| r.contains(&f.message)) {
            continue;
        }
        let classe = match f.classe {
            socle::echec::ClasseNotee::Classe(c) => Some(c),
            socle::echec::ClasseNotee::Ordinaire | socle::echec::ClasseNotee::Panique => None,
        };
        let nature = Some(compagnie::incidents::LOGICIEL);
        match routes::marche(|| compagnie::incidents::depuis_exception(racine, classe, &f.message, nature, &f.ou, FauteALaPlace { route: nom }, None)) {
            Ok(n) => neuve |= n.is_some_and(|n| n.neuve),
            Err(e) => compagnie::diagnostic::noter_moteur(&format!("Une faute du logiciel vue dans {} ne se note pas au journal des incidents : {}", nom, e.phrase)),
        }
    }
    if neuve {
        incidents_en_fond(racine);
    }
}

/// CE QUE L'EDITEUR SAIT D'UNE FAUTE DU LOGICIEL qui refuse une route : son incident part de lui-meme quand l'envoi est
/// coche (« Ce qui part chez l'éditeur ») ; coupe, ou son reglage illisible, c'est a la personne de le dire.
fn ce_que_sait_l_editeur(racine: &Path) -> &'static str {
    match compagnie::incidents::lire_config(racine).map(|c| c.envoi_lu()) {
        Ok(Some(true)) => "L'éditeur est prévenu.",
        Ok(Some(false) | None) | Err(_) => "L'éditeur ne le sait pas : l'envoi des incidents est coupé. Dites-le-lui par « Un problème, une idée ? ».",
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
                let ajoutee: routes::accueil::ajout::CompagnieQuiSOuvre = r.lire().map_err(|x| socle::echec::refus(x.phrase.to_string()))?;
                let geste = Geste { nom: Some(a.nom.to_string()), venue: Some(a.venue), compagnie: Some(e.compagnie(&ajoutee.chemin)?), ..Geste::du_banc(Genre::Ajouter) };
                Ok((r, geste))
            });
            return match rendu {
                Ok(r) => r,
                Err(m) => Reponse::refusee_par(nom, routes::enveloppe::Refus::de(None, m.reclasser(Classe::Refuse))),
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
