//! JAMAIS UNE CHOSE NE BLOQUE TOUT (`atelier/AGENTS.md`, « Le logiciel est doux ») : sur la fictive du Fil de Fer telle
//! qu'elle est le soir du 30/04/2026, une chose s'abime a la fois, puis chaque route qui lit se joue pour quelqu'un d'autre.
//! Aucune lecture ne se ferme, et celle qui montrait cette autre personne la montre encore ; ses documents et son contrat
//! s'impriment, et un taux AT/MP s'inscrit. Un fichier de reglages entier coupe ne ferme aucune lecture non plus. Les trois feuilles de la compagnie et ses mois (engagements, paies, apports) coupes en
//! entier sont des pannes : le logiciel ne coupe jamais un fichier (`disque::ecriture`), et le refus dit de le remettre.
//! Seule la DSN attend un engagement valide qui ne se lit plus, et le nomme : elle ne part pas sans sa paie.
//!
//! SEUL DANS SON FICHIER, comme `budgets.rs` : la fictive se livre par le rejeu, qui pose le temps et l'installation du
//! processus.
#![forbid(unsafe_code)]

#[path = "outils/mod.rs"]
pub mod outils;

use std::path::Path;

use outils::le_jour;
use routes::catalogue::{catalogue, Acte, Route};
use serde_json::{json, Value};

const JOUR: &str = "2026-04-30";
const MOIS: &str = "2026-04";

/// Ce qui n'est pas de la compagnie (l'accueil, le site), ou va chez un tiers.
const HORS_DE_LA_COMPAGNIE: [Route; 23] = [
    Route::Assistant, Route::AssistantDemander, Route::AssistantArreter, Route::AssistantNouvelle, Route::DriveActualiser, Route::DriveEtat, Route::DriveCompagnies,
    Route::GoogleEtat, Route::CoffreVerifier, Route::CompagnieOuvrir, Route::Compagnies, Route::ConditionsLire, Route::MajRecherche, Route::MajEtat, Route::MotsDeLaPage,
    Route::LogicielOu, Route::CompagnieAAjouter, Route::DroitsDesPieces, Route::ConventionsPrises, Route::RelectureDesContrats, Route::SimulerUnePaie,
    Route::SignalementApercu, Route::IdentiteAllegement,
];

/// Un engagement du mois, tel que les charges le nomment.
struct Quelquun {
    salarie: String,
    spectacle: Option<String>,
    numero: String,
    debut: String,
    adresse: Value,
}

fn les_engagements(racine: &Path) -> Vec<Quelquun> {
    let mois = outils::lire(racine, &format!("engagements/{}.json", MOIS));
    let texte = |v: &Value| v.as_str().map(String::from);
    mois["engagements"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| {
            let c = &e["saisie"]["carte"];
            Some(Quelquun { salarie: texte(&c["salarie"])?, spectacle: texte(&c["spectacle"]), numero: texte(&c["numero"])?, debut: texte(&c["lignes"][0]["dates"][0])?, adresse: json!({"engagement": e["numero_d_engagement"], "mois": MOIS, "sorte": "engagement"}) })
        })
        .collect()
}

/// La charge de l'exemple d'une fiche, posee sur l'engagement `t` de la fictive.
fn charge(route: Route, exemple: &str, t: &Quelquun) -> Value {
    let mut c: Value = serde_json::from_str(exemple).unwrap();
    for (case, v) in [("mois", json!(MOIS)), ("salarie", json!(t.salarie)), ("numero", json!(t.numero)), ("debut", json!(t.debut)), ("engagement", t.adresse.clone())] {
        if c.get(case).is_some_and(|x| !x.is_null()) {
            c[case] = v;
        }
    }
    match route {
        Route::Ajuster => c["montant"] = json!(400),
        Route::ListeSalaries | Route::ListeSpectacles => c = json!({"archives": true}),
        Route::ExporterApercu => c["periode"] = json!("2026"),
        Route::JournalDesGestes => c = json!({}),
        Route::Fiche => c = json!({"nom": "salarie", "cle": t.salarie}),
        Route::PapierApercu => c["contrats"] = json!([{"salarie": t.salarie, "debut": t.debut}]),
        Route::ArretObligations => {
            c["dernier_jour"] = c["debut"].clone();
            c["fin"] = json!("2026-04-30");
        }
        _ => {}
    }
    c
}

/// Une route servie comme la fenetre la sert : montre-t-elle `t`, ou son refus, et l'endroit ou il est ne.
fn servie(racine: &Path, route: Route, charge: &Value, t: &Quelquun) -> Result<bool, String> {
    let charge = routes::enveloppe::Charge::du_texte(charge.to_string().as_bytes()).unwrap();
    let rep: Value = serde_json::from_str(&routes::dans_la_fenetre(&routes::enveloppe::Options::de_la_compagnie(racine), route, &charge).en_json()).unwrap();
    if rep["ok"] == json!(true) {
        return Ok(rep.to_string().contains(&t.salarie));
    }
    let phrase: String = outils::refus(&rep).1.chars().take(160).collect();
    let fil = socle::echec::fil_courant();
    let ou = socle::echec::echecs_notes().iter().find(|e| e.fil == fil && e.message.starts_with(&phrase)).map(|e| e.ou.clone());
    Err(format!("{}  [{}]", phrase, ou.unwrap_or_default()))
}

/// Le JSON du fichier `rel`, change.
fn changer(racine: &Path, rel: &str, f: impl FnOnce(&mut Value)) {
    let mut v = outils::lire(racine, rel);
    f(&mut v);
    outils::ecrire(racine, rel, &v);
}

fn couper(racine: &Path, rel: &str) {
    let o = std::fs::read(racine.join(rel)).unwrap();
    std::fs::write(racine.join(rel), &o[..o.len() * 6 / 10]).unwrap();
}

/// Les fils qui se partagent les degats, et la pile de chacun : un binaire de test n'est pas optimise, ses appels y prennent
/// bien plus de place que dans le logiciel.
const FILS: usize = 4;
const VALIDE_ABIME: &str = "un engagement validé abîmé";
const PILE: usize = 128 * 1024 * 1024;

#[test]
fn une_chose_abimee_ne_ferme_pas_les_autres() {
    // La livraison rejoue des mois : elle prend sa pile comme les routes.
    std::thread::Builder::new().stack_size(PILE).spawn(abimer_une_chose_a_la_fois).unwrap().join().unwrap();
}

fn abimer_une_chose_a_la_fois() {
    socle::pile::commencer(PILE);
    let dossier = outils::dossier_de_test("une-chose-abimee", "fil-de-fer");
    let livree = outils::rejeu::livrer(&outils::rejeu::reference("fictive-fil-de-fer"), &dossier, le_jour(JOUR));
    compagnie::installation::poser_l_installation_du_rejeu(Some(dossier.join("installation")));
    let engagements = les_engagements(&livree);
    let v = &engagements[0];
    let t = engagements.iter().find(|e| e.salarie != v.salarie).unwrap();
    // Un spectacle de la compagnie, joue un autre mois.
    let spectacles = outils::lire(&livree, "config/spectacles.json");
    let autre_spectacle = spectacles.as_object().unwrap().keys().find(|s| t.spectacle.as_ref() != Some(s)).unwrap();
    let demandes: Vec<(Route, Value)> = catalogue()
        .into_iter()
        .filter(|f| f.acte == Acte::Lit && !HORS_DE_LA_COMPAGNIE.contains(&f.route))
        .map(|f| (f.route, charge(f.route, f.exemple, t)))
        .collect();
    // Ce qui se fait pour elle seule, apres les lectures : chaque acte ecrit dans la copie abimee. Puis un taux AT/MP qui
    // change : il recalcule les paies de tous, et celle qui ne se lit pas ne l'empeche pas de s'inscrire.
    let actes: Vec<(Route, Value)> = vec![
        (Route::DocumentsImprimer, json!({"mois": MOIS, "salaries": [t.salarie]})),
        (Route::ContratsImprimer, json!({"mois": MOIS, "renvois": [{"salarie": t.salarie, "debut": t.debut, "numero": t.numero}]})),
        (
            Route::EnregistrerFiche,
            json!({"nom": "entreprise", "cle": null, "confirme": true, "changements": [{"case": "taux_atmp", "valeur": {"code_risque": "923AD", "valeur": outils::nombre("1.77"), "depuis": "2026-04-01"}}]}),
        ),
    ];
    let dsn = [(Route::DepotApercu, json!({"mois": MOIS}))];
    let engagement = format!("engagements/{}.json", MOIS);
    let paies = format!("paies/{}.json", MOIS);
    type Faire<'a> = Box<dyn Fn(&Path) + Send + Sync + 'a>;
    let mut degats: Vec<(String, Faire)> = vec![
        ("le salarié effacé".into(), Box::new(|r| changer(r, "config/salaries.json", |o| drop(o.as_object_mut().unwrap().remove(&v.salarie))))),
        ("la fiche du salarié d'une autre forme".into(), Box::new(|r| changer(r, "config/salaries.json", |o| o[&v.salarie] = json!("abîmée")))),
        ("une date qui ne se lit pas".into(), Box::new(|r| changer(r, "config/salaries.json", |o| o[&v.salarie]["date_naissance"] = json!([{"valeur": "hier"}])))),
        ("un spectacle d'une autre forme".into(), Box::new(|r| changer(r, "config/spectacles.json", |o| o[autre_spectacle] = json!("abîmé")))),
        ("une rubrique inconnue dans une carte".into(), Box::new(|r| changer(r, &engagement, |o| o["engagements"][0]["saisie"]["carte"]["lignes"][0]["rubrique"] = json!("xyz")))),
        ("un engagement d'une autre forme".into(), Box::new(|r| changer(r, &engagement, |o| o["engagements"][0] = json!({"abime": true})))),
        (VALIDE_ABIME.into(), Box::new(|r| changer(r, &engagement, |o| o["engagements"][0]["saisie"] = json!("abîmée")))),
        ("une paie écrite abîmée".into(), Box::new(|r| changer(r, &paies, |o| o["paies"][0]["presente"]["paie"]["brut"] = json!("beaucoup")))),
        (
            "une ligne du journal des envois".into(),
            Box::new(|r| {
                let p = r.join("journal/depots.jsonl");
                let mut l: Vec<String> = std::fs::read_to_string(&p).unwrap().lines().map(String::from).collect();
                l[3] = "{\"abime\":".into();
                std::fs::write(&p, l.join("\n") + "\n").unwrap();
            }),
        ),
    ];
    let choses = degats.len();
    let mut entiers: Vec<String> = Vec::new();
    for d in ["config", "journal", "imprevus"] {
        entiers.extend(outils::noms(&livree.join(d)).into_iter().filter(|n| n.ends_with(".json")).map(|n| format!("{}/{}", d, n)));
    }
    entiers.retain(|e| !["config/entreprise.json", "config/salaries.json", "config/spectacles.json"].contains(&e.as_str()));
    for e in entiers {
        let rel = e.clone();
        degats.push((format!("{} coupé", e), Box::new(move |r| couper(r, &rel))));
    }
    let instant = socle::paris::Moment::a_paris(le_jour(JOUR), socle::paris::HeureDuJour::a(10, 0)).unwrap();
    let jouees = |racine: &Path, les: &[(Route, Value)]| -> Vec<Result<bool, String>> { les.iter().map(|(r, c)| servie(racine, *r, c, t)).collect() };
    // Un fil de routes, sa pile et le temps fige, comme la fenetre les sert.
    fn sur_un_fil<'s, T: Send + 's>(s: &'s std::thread::Scope<'s, '_>, nom: String, instant: socle::paris::Moment, faire: impl FnOnce() -> T + Send + 's) -> std::thread::ScopedJoinHandle<'s, T> {
        let fil = move || {
            socle::pile::commencer(PILE);
            socle::temps::pendant(instant, faire)
        };
        std::thread::Builder::new().name(nom).stack_size(PILE).spawn_scoped(s, fil).unwrap()
    }
    let copie = |nom: &str| {
        let racine = dossier.join("installation").join("fictives").join(nom);
        outils::copier(&livree, &racine);
        racine
    };
    let saine = copie("saine");
    let (saine, saine_actes, saine_dsn) =
        std::thread::scope(|s| sur_un_fil(s, "saine".into(), instant, || (jouees(&saine, &demandes), jouees(&saine, &actes), jouees(&saine, &dsn))).join().unwrap());
    for ((r, _), e) in demandes.iter().zip(&saine) {
        if let Err(e) = e {
            eprintln!("saine, {} refuse déjà : {}", r.nom(), e);
        }
    }
    assert!(saine_actes.iter().all(Result::is_ok), "la compagnie saine n'imprime pas les papiers de {}, ou n'inscrit pas un taux : {:?}", t.salarie, saine_actes);
    assert!(saine_dsn[0].is_ok(), "la compagnie saine ne fabrique pas sa DSN : {:?}", saine_dsn);
    let un_fil = |fil: usize| {
        let mut fautes: Vec<String> = Vec::new();
        for (k, (quoi, faire)) in degats.iter().enumerate().filter(|(k, _)| k % FILS == fil) {
            let racine = copie(&format!("degat-{}", k));
            faire(&racine);
            let mut apres: Vec<_> = demandes.iter().zip(&saine).zip(jouees(&racine, &demandes)).collect();
            if k < choses {
                apres.extend(actes.iter().zip(&saine_actes).zip(jouees(&racine, &actes)));
            }
            let mut par_phrase: std::collections::BTreeMap<String, Vec<&str>> = Default::default();
            for (((r, _), avant), apres) in apres {
                match (avant, apres) {
                    (Ok(_), Err(e)) => par_phrase.entry(e).or_default().push(r.nom()),
                    (Ok(true), Ok(false)) => par_phrase.entry(format!("sans plus montrer {}", t.salarie)).or_default().push(r.nom()),
                    _ => {}
                }
            }
            fautes.extend(par_phrase.into_iter().map(|(e, l)| format!("{} ferme {} : {}\n      {}", quoi, l.len(), e, l.join(" "))));
            if quoi == VALIDE_ABIME {
                match &jouees(&racine, &dsn)[0] {
                    Err(e) if e.contains("ne se lit") => {}
                    autre => fautes.push(format!("{} : la DSN ne le dit pas ({:?})", quoi, autre)),
                }
            }
            std::fs::remove_dir_all(&racine).unwrap();
        }
        fautes
    };
    let fautes: Vec<String> = std::thread::scope(|s| {
        let fils: Vec<_> = (0..FILS).map(|f| sur_un_fil(s, format!("fil-{}", f), instant, { let un_fil = &un_fil; move || un_fil(f) })).collect();
        fils.into_iter().flat_map(|f| f.join().unwrap()).collect()
    });
    compagnie::installation::poser_l_installation_du_rejeu(None);
    assert!(fautes.is_empty(), "une chose abîmée ferme ce qui n'est pas elle :\n{}", fautes.join("\n"));
}
