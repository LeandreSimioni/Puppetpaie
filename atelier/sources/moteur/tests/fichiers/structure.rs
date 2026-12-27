//! LES OS, GARDES QUOI QU'ON CHANGE DESSUS : chaque route dit en une phrase breve ce qu'elle fait, et l'exemple de sa
//! fiche est accepte ; une crate ne prend qu'a celles du dessous, et seul le socle prend `serde_json` ; les donnees
//! livrees et les formes qui les lisent disent la meme chose. Quatre tests courts lisent les sources des crates, sans
//! liste : aucun flottant, aucun entier signe brut, toute forme lue refuse une cle inconnue, aucune valeur par defaut si
//! absent.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use routes::catalogue::{catalogue, Route};
use serde_json::{json, Value};

use crate::bulletins_fictifs::{a_heures, a_repetitions, page_a, pdf, DSN_MAI_2025_SANS_CASC};
use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{dossier_de_test, route, route_avec};
use routes::accueil::ajouter_venant;
use compagnie::installation::Venue;
use compagnie::demande::VARIABLE_ESSAIS;

/// La longueur d'un geste, en caracteres : une phrase breve.
const GESTE_MAX: usize = 80;

pub(crate) fn espace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// La liste `cle` (`members`, `default-members`) du `Cargo.toml` de l'espace, dans son ordre.
fn liste_de_l_espace(cle: &str) -> Vec<String> {
    let espace_toml = std::fs::read_to_string(espace().join("Cargo.toml")).unwrap();
    let l = espace_toml.lines().find(|l| l.starts_with(&format!("{} = [", cle))).unwrap_or_else(|| panic!("Cargo.toml de l'espace : pas de `{}`", cle));
    l.split('"').skip(1).step_by(2).map(str::to_string).collect()
}

/// LES CRATES DE L'ESPACE, de bas en haut, telles que son `Cargo.toml` les declare (`members`) : le logiciel, puis
/// l'atelier, au-dessus de tout, que rien ne prend. Chacune ne prend qu'a celles d'avant elle
/// (`une_crate_ne_prend_qu_a_celles_du_dessous`).
fn membres() -> Vec<String> {
    liste_de_l_espace("members")
}

/// LES CRATES DU LOGICIEL, de bas en haut : ce que le `moteur` livre porte, tel que le `Cargo.toml` de l'espace le dit
/// (`default-members`).
fn le_logiciel() -> Vec<String> {
    liste_de_l_espace("default-members")
}

/// Les fichiers `.rs` sous `d`.
fn sources(d: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(d).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            v.extend(sources(&p));
        } else if p.extension().is_some_and(|x| x == "rs") {
            v.push(p);
        }
    }
    v
}

/// Le module d'un source de l'espace, depuis son chemin relatif (`crate/src/a/b.rs` ou `crate/src/a/b/mod.rs` :
/// `crate::a::b`), tel que le compilateur le nomme.
pub(crate) fn module_de(rel: &str) -> String {
    rel.trim_end_matches(".rs").trim_end_matches("/mod").replacen("/src/", "::", 1).replace('/', "::")
}

/// UNE EXPLICATION S'ECRIT SOUS `quoi`, `note` OU `source`, et sous aucune cle en `_` : aucun fichier JSON livre
/// (`logiciel/donnees/`, a tous les niveaux) n'en porte une.
#[test]
fn aucun_fichier_livre_ne_porte_une_cle_en_souligne() {
    fn fichiers(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                fichiers(&p, out);
            } else if p.extension().is_some_and(|x| x == "json") {
                out.push(p);
            }
        }
    }
    fn cles(v: &Value, ou: &str, fautes: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                for (k, x) in o {
                    if k.starts_with('_') {
                        fautes.push(format!("{} : la cle « {} »", ou, k));
                    }
                    cles(x, &format!("{}/{}", ou, k), fautes);
                }
            }
            Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| cles(x, &format!("{}/{}", ou, i), fautes)),
            _ => {}
        }
    }
    let racine = crate::outils::code_livre();
    let mut tous = Vec::new();
    fichiers(&racine, &mut tous);
    assert!(tous.len() > 30, "{} fichiers JSON lus", tous.len());
    let mut fautes = Vec::new();
    for p in tous {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap_or_else(|e| panic!("{} : {}", p.display(), e));
        cles(&v, &p.strip_prefix(&racine).unwrap().to_string_lossy(), &mut fautes);
    }
    assert!(fautes.is_empty(), "des cles en `_` dans les fichiers livres : une explication s'ecrit `quoi`, `note` ou `source` ; une donnee, sous un nom sans `_` :\n{}", fautes.join("\n"));
}

/// Chaque route du catalogue a sa fiche, une seule, et chaque fiche est une route de l'enumeration `Route` qui se dit au
/// catalogue : une route de l'atelier (`au_catalogue` faux) n'en a pas. Le nom d'une route se relit en elle (`Route::lire`).
#[test]
fn chaque_route_dit_brievement_ce_qu_elle_fait() {
    let tout = catalogue();
    let mut vus = BTreeSet::new();
    for f in &tout {
        assert!(vus.insert(f.nom()), "{} est deux fois au catalogue", f.nom());
        assert!(f.route.au_catalogue() && Route::lire(f.nom()) == Some(f.route), "{} : sa fiche n'est pas une route du catalogue", f.nom());
        assert!(!f.geste.is_empty() && f.geste.chars().count() <= GESTE_MAX, "{} : le geste, en {} caracteres au plus : {}", f.nom(), GESTE_MAX, f.geste);
        assert!(!f.rend.is_empty(), "{} : sa fiche dit ce qu'elle rend", f.nom());
        assert!(serde_json::from_str::<Value>(f.exemple).is_ok_and(|v| v.is_object()), "{} : l'exemple n'est pas un objet JSON", f.nom());
    }
    for r in Route::TOUTES.iter().filter(|r| r.au_catalogue()) {
        assert!(vus.contains(r.nom()), "{} : une route du catalogue sans fiche", r);
    }
}

/// CE QUE L'ECRAN AFFICHE EST FAIT POUR L'ECRAN (`routes::affiche`) : le bouton de chaque route sous « Avancé » et le
/// libelle de chaque champ, tels que le catalogue les rend a la page (`routes --avance`), et le libelle, l'aide et les
/// choix de chaque case de `donnees/champs-base.json` : brefs, sans fichier, chemin ni terme de code ; un libelle ou un
/// bouton commence par une capitale ; chaque case, que la page la montre ou non. Les phrases que rendent les routes
/// passent la meme verification (`l_exemple_de_chaque_fiche_est_accepte`). Le sens long d'une fiche de route (`sens`,
/// `geste`) peut nommer un fichier.
#[test]
fn ce_que_l_ecran_affiche_est_fait_pour_l_ecran() {
    use routes::affiche::{defaut, COURT};
    let mut fautes = Vec::new();
    let mut voir = |ou: String, t: &str, place: usize, court: bool| {
        if let Some(d) = defaut(t, place, court) {
            fautes.push(format!("{} : « {} » : {}", ou, t, d.corriger()));
        }
    };
    for f in routes::catalogue::catalogue().iter().map(|f| serde_json::to_value(f.ecrite().unwrap()).unwrap()) {
        let f = &f;
        let nom = f["nom"].as_str().unwrap();
        if let Some(b) = f["bouton"].as_str() {
            voir(format!("le bouton de {}", nom), b, COURT, true);
        }
        for c in f["charge"].as_array().unwrap() {
            voir(format!("le libellé de {}.{}", nom, c["nom"].as_str().unwrap()), c["libelle"].as_str().unwrap(), COURT, true);
            // Les valeurs d'une liste fermee, telles que leur type les dit (`socle::liste::ListeFermee`).
            for v in c["choix"].as_array().into_iter().flatten() {
                voir(format!("{}.{} : le choix « {} »", nom, c["nom"].as_str().unwrap(), v["code"].as_str().unwrap()), v["libelle"].as_str().unwrap(), CHOIX, false);
            }
        }
        // Les cases de la carte (`carte.cases`), celles qu'un motif de recours porte comprises.
        for c in f["carte"]["cases"].as_array().into_iter().flatten() {
            voir(format!("le libellé de {}, case {}", nom, c["cle"].as_str().unwrap()), c["libelle"].as_str().unwrap(), COURT, true);
        }
    }
    fn cases<'a>(v: &'a Value, ou: &str, out: &mut Vec<(String, &'a Value)>) {
        match v {
            Value::Object(o) if o.contains_key("cle") && o.contains_key("libelle") => {
                let ici = format!("{}.{}", ou, o["cle"].as_str().unwrap_or("?"));
                out.push((ici.clone(), v));
                for x in o.values() {
                    cases(x, &ici, out);
                }
            }
            Value::Object(o) => o.iter().for_each(|(k, x)| cases(x, &format!("{}{}", ou, k), out)),
            Value::Array(a) => a.iter().for_each(|x| cases(x, ou, out)),
            _ => {}
        }
    }
    let base: Value = serde_json::from_str(&std::fs::read_to_string(espace().join("../../logiciel/donnees/champs-base.json")).unwrap()).unwrap();
    let mut toutes = Vec::new();
    cases(&base, "", &mut toutes);
    // Chaque case, que la page la montre ou non : la ligne de commande la lit de meme (« un seul logiciel »).
    for (ou, c) in &toutes {
        voir(format!("champs-base.json {} : libelle", ou), c["libelle"].as_str().unwrap_or(""), CASE, true);
        if let Some(a) = c["aide"].as_str().filter(|a| !a.is_empty()) {
            voir(format!("champs-base.json {} : aide", ou), a, AIDE, false);
        }
        for i in [&c["i"]["comment"], &c["i"]["regle"]].into_iter().filter_map(Value::as_str) {
            voir(format!("champs-base.json {} : i", ou), i, LE_I, false);
        }
        // Un choix sans libelle s'affiche tel qu'il s'ecrit.
        for v in c["choix"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|v| !v.is_empty()) {
            let l = c["libelles"][v].as_str().unwrap_or(v);
            voir(format!("champs-base.json {} : le choix « {} »", ou, v), l, CHOIX, false);
        }
        if let Some(l) = c["libelles"][""].as_str() {
            voir(format!("champs-base.json {} : le choix vide", ou), l, CHOIX, false);
        }
    }
    assert!(fautes.is_empty(), "ce que l'écran affiche n'est pas fait pour l'écran : récris-le bref, en mots, dans le moteur (le sens long reste au LLM) :\n{}", fautes.join("\n"));
}

/// La place du libelle d'une case de fiche (une ligne du formulaire), de son aide et d'un choix de sa liste, en caracteres.
const CASE: usize = 60;
const AIDE: usize = 140;
/// Celle de ce que dit son « i », lu a la demande.
const LE_I: usize = 500;
const CHOIX: usize = 100;

/// Les Treteaux du Banc au 02/11, avant son premier jour joue : une compagnie configuree, FULLER en saisie.
fn treteaux(test: &str) -> PathBuf {
    treteaux_avec(test, |_| None)
}

/// Les Treteaux du Banc de `treteaux`, et le geste que `de_plus` ajoute a la fin de leur scenario, avec ce qu'il pose
/// dans le dossier du scenario (des pieces a importer : la fabrique des fictives les reprend).
fn treteaux_avec(test: &str, de_plus: impl FnOnce(&Path) -> Option<Value>) -> PathBuf {
    let d = dossier_de_test("structure", test);
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let mut lignes: Vec<String> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).map(String::from).collect();
    lignes.extend(de_plus(&sc).map(|g| g.to_string()));
    std::fs::write(sc.join("gestes.jsonl"), lignes.join("\n") + "\n").unwrap();
    rejouer_dossier(&sc, &d).1
}

/// Les exemples des fiches, joues dans l'ordre du catalogue sur une compagnie de test (Les Treteaux du Banc, au 02/11) :
/// chacun est accepte. UN GESTE dit ce qu'il a fait, d'une phrase qui tient dans sa place ; UN ECRAN n'a pas de phrase a
/// cote de lui : personne ne la lirait, ni la page, ni `moteur route --texte`, qui imprime ce que l'ecran montre.
#[test]
fn l_exemple_de_chaque_fiche_est_accepte() {
    // Les bulletins d'un ancien logiciel : un artiste (janvier 2026) et un permanent (mai 2025) dont aucune pièce ne dit
    // la nature du contrat.
    let (mut artiste, mut permanent) = (a_repetitions(), a_heures());
    for a in [&mut artiste, &mut permanent] {
        a.id.siret = "32520440200011";
        a.id.entreprise[0] = "Les Tréteaux du Banc";
    }
    permanent.id.nom = "TARTEMPION";
    permanent.id.nir = "185079999912388";
    permanent.id.conges_spectacles = None;
    permanent.cotisations.retain(|c| c.2 != "CONGÉS SPECTACLES");
    // La fictive reprend son passe a la fabrique, par son scenario, comme une fictive livree : ces bulletins, et la DSN de
    // mai 2025 de l'ancien logiciel, deposee sans la CASC-SVP (aucune adhesion, aucun rattachement), qui declare un
    // contrat de l'artiste, et que la regularisation de 2025 lit (`casc-regularise`).
    let c = treteaux_avec("exemples", |sc| {
        let papiers = sc.join("papiers");
        std::fs::create_dir_all(&papiers).unwrap();
        pdf(vec![page_a(&artiste)], &papiers.join("artiste.pdf"));
        pdf(vec![page_a(&permanent)], &papiers.join("permanent.pdf"));
        std::fs::write(papiers.join("DSN_Mai2025.dsn"), DSN_MAI_2025_SANS_CASC).unwrap();
        Some(json!({"route": "importer", "charge": {}, "pieces": {"dossier": {"chemin": "papiers", "dans_la_compagnie": "import"}}}))
    });
    // Le serveur du filet et du développeur : un faux, sur cette machine ; il donne une identité de poste et accepte tout,
    // chaque action rendant sa forme (`editeur.rs`).
    let (filet, _) = crate::outils::serveur(|r| {
        Some(match r.chemin.as_str() {
            "/poste" => crate::outils::http_json(200, &json!({"poste": "0".repeat(32), "cle": "0".repeat(64)})),
            "/rapport" => crate::outils::http_json(200, &json!({"recus": [], "ecartes": []})),
            "/retour" => crate::outils::http_json(200, &json!({"numero": "R-000001", "ticket": "", "ticket_numero": null})),
            "/reponses" => crate::outils::http_json(200, &json!({"retours": []})),
            "/effacer" if serde_json::from_slice::<Value>(&r.corps).is_ok_and(|v| v["numero"] == json!("R-000001")) => crate::outils::http_json(200, &json!({"ok": true, "efface": true})),
            _ => crate::outils::http_json(404, &json!({"erreur": "Action inconnue."})),
        })
    });
    std::fs::write(c.join("config/diagnostic.json"), json!({"serveur": filet}).to_string()).unwrap();
    // La boîte « Un problème, une idée ? » est celle du poste (`problemes::boite_de`) : elle part vers le même faux serveur.
    let boite = compagnie::problemes::boite_de(&c);
    std::fs::create_dir_all(boite.dossier().join("config")).unwrap();
    std::fs::write(boite.dossier().join("config/diagnostic.json"), json!({"serveur": filet}).to_string()).unwrap();
    // Un permanent en CDI, arrete deux fois (un accident du travail, un deuil d'enfant) : ce que seul un contrat paye au mois
    // appelle (le maintien de salaire), et ce que ces motifs font declarer hors DSN.
    let cases = json!({"prenom_affichage": "Josef",
        "nom_affichage": "Svoboda", "nir": "1750544999001", "nir_cle": "19", "date_naissance": "1975-05-10", "lieu_naissance_affichage": "Villeneuve-sur-Loire",
        "departement_naissance": "44", "pays_naissance": "FR", "code_nationalite_dsn": "01", "adresse_affichage": "4 rue Kervégan", "code_postal": "44000",
        "commune_affichage": "Nantes", "email": "josef.svoboda@exemple.invalid", "emploi_affichage": "Directeur technique", "code_emploi_ft": "DIR210",
        "pcs_ese": "353C", "statut": "technicien", "statut_conventionnel": "04", "statut_categoriel_rc": "01", "date_anciennete": "2026-11-02", "sante_svp": {"niveau": "1", "conjoint": false, "enfants": 0},
        "jours_travailles": ["lundi", "mardi", "mercredi", "jeudi", "vendredi"], "actif": true});
    let changements: Vec<Value> = cases.as_object().unwrap().iter().map(|(k, v)| json!({"case": k, "valeur": v})).collect();
    let svoboda = json!({"nom": "salarie", "cle": null, "changements": changements});
    let gestes = std::fs::read_to_string(scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let fiche_entreprise = gestes.lines().filter(|l| l.contains("\"route\":\"enregistrer-fiche\"") && l.contains("\"nom\":\"entreprise\"")).last().unwrap();
    let mut entreprise = serde_json::from_str::<Value>(fiche_entreprise).unwrap()["charge"].clone();
    for ch in entreprise["changements"].as_array_mut().unwrap() {
        if ch["case"] == "emploie_des_permanents" {
            ch["valeur"] = json!(true);
        }
    }
    entreprise["changements"].as_array_mut().unwrap().push(json!({"case": "date_de_versement_permanents", "valeur": {"quand": "fin_du_mois"}}));
    entreprise["depuis"] = json!("2026-11-01");
    entreprise["confirme"] = json!(true);
    for (nom, charge) in [
        ("enregistrer-fiche", entreprise),
        ("organismes-enregistrer", json!({"contrats": {"prevoyance_permanents": {"libelle": "PREVOYANCE", "organisme": "P0983"}, "sante_permanents": {"libelle": "SANTE", "organisme": "P0983"}}})),
        ("enregistrer-fiche", svoboda),
        // Une salariée que rien ne lie encore (aucun engagement, aucune pièce) : l'exemple de `supprimer-salarie` la
        // supprime.
        ("enregistrer-fiche", json!({"nom": "salarie", "cle": null, "changements": [{"case": "prenom_affichage", "valeur": "Isadora"}, {"case": "nom_affichage", "valeur": "Duncan"}]})),
        // La signature de l'employeur, que porte le contrat de l'exemple de `demander-signature`.
        ("poser-identite", json!({"quoi": "signature", "contenu": "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI4MCIgaGVpZ2h0PSIyMCI+PHBhdGggZD0iTTIgMTUgQzEwIDIgMjAgMjAgNzggNSIgZmlsbD0ibm9uZSIgc3Ryb2tlPSIjMDAwIi8+PC9zdmc+", "allegement": "garder"})),
        // Le metier cree (CIE-1) que modifie l'exemple de `metier-modifie`, qui se joue ainsi seul.
        ("metier-cree", json!({"copie_de": "MAR010", "libelle": "Marionnettiste principal", "cadre": "non_cadre"})),
    ] {
        let r = route(&c, nom, charge, "2026-11-02");
        assert_eq!(r["ok"], json!(true), "le permanent des exemples : {} : {}", nom, r);
    }
    let cdi = json!({"salarie": "SVOBODA", "nature": "cdi", "debut": "2026-11-02", "salaire_mensuel": 3400, "quotite_contrat": crate::outils::nombre("151.67")});
    let r = crate::outils::valider(&c, "2026-11", None, &cdi, "2026-11-02");
    assert_eq!(r["ok"], json!(true), "le permanent des exemples : valider-engagement : {}", r);
    for charge in [
        json!({"salarie": "SVOBODA", "dernier_jour": "2026-11-02", "debut": "2026-11-03", "fin": "2026-11-10", "motif": "04", "date_accident": "2026-11-02"}),
        json!({"salarie": "SVOBODA", "dernier_jour": "2026-11-16", "debut": "2026-11-17", "fin": "2026-11-18", "motif": "19"}),
    ] {
        let r = route(&c, "arret-enregistrer", charge, "2026-11-02");
        assert_eq!(r["ok"], json!(true), "le permanent des exemples : arret-enregistrer : {}", r);
    }
    // La carte que valident, modifient et ajustent les exemples, ecrite comme l'ecran l'ecrit.
    let fuller = json!({"salarie": "FULLER", "nature": "cddu_spectacle", "spectacle": "le-banc-des-menteurs", "lignes": [{"rubrique": "cachet", "quantite": {"cachets": 1}, "taux": 150, "lieu": null, "dates": ["2026-11-27"], "planning": []}, {"rubrique": "repas", "quantite": {"unites": 1}, "taux": 25, "territoire": null, "cases": [], "lieu": null, "dates": ["2026-11-27"], "planning": []}]});
    let r = crate::outils::saisir(&c, "2026-11", None, &fuller, "2026-11-02");
    assert_eq!(r["ok"], json!(true), "la carte des exemples : {}", r);
    // Les exemples la designent par son adresse : le sixieme engagement de l'annee (celui du scenario, ceux que la fabrique
    // a repris des pieces, puis le CDI).
    assert_eq!(
        r["resultat"]["engagement"],
        json!({"engagement": {"annee": 2026, "rang": 6}, "mois": "2026-11", "sorte": "engagement"}),
        "l'adresse de la carte des exemples n'est plus celle que leurs fiches ecrivent"
    );
    // Le retrait de l'engagement en dernier : les exemples des imprevus portent sur celui que valider-engagement pose.
    let mut fiches = catalogue();
    fiches.sort_by_key(|f| f.route == Route::RetirerEngagement);
    let inst = c.parent().unwrap().parent().unwrap();
    // L'IMPORT ne reprend des pieces que dans une compagnie reelle d'un poste (`compagnie::demo::import_ferme`) : ses
    // exemples se jouent sur une compagnie reelle neuve, dans une installation a part : la fiche Employeur de la compagnie
    // des exemples et les pieces de sa boite, rien de ce que son import a deja pris ; l'import s'y fait pour de bon.
    let importee = installation_a_part(&c, "import").1;
    std::fs::copy(c.join("config/entreprise.json"), importee.join("config/entreprise.json")).unwrap();
    crate::outils::copier(&c.join("import"), &importee.join("import"));
    // Une compagnie a son mot de passe du logiciel (la fenetre le fait poser a sa premiere ouverture) : celui que tape la
    // fausse demande des essais, qui seul ouvre son coffre ; la seance le garde, comme `moteur coffre seance`.
    let quand = socle::piece::Zone::lue("2026-11-02T00:00:00", socle::piece::format::InstantIso).valeur().unwrap();
    let fin = socle::piece::Zone::lue("2026-12-02T12:00:00", socle::piece::format::InstantIso).valeur().unwrap();
    let coffre = compagnie::coffre::Coffre::sur(&c, c.join("pas-de-cle"), quand);
    coffre.poser_ouverture(&socle::secret::Secret::nouveau("exemple"), None).unwrap();
    coffre.garder_ouverture(&socle::secret::Secret::nouveau("exemple"), fin).unwrap();
    let mut phrases_fautives = Vec::new();
    let mut trop_lourdes = Vec::new();
    let mut fautes: Vec<String> = Vec::new();
    for f in &fiches {
        // Un secret ne se lit jamais dans la charge : la fausse demande des essais le tape (`demande::canal_de_la_route`).
        let exemple = serde_json::from_str(f.exemple).unwrap();
        let r = match f.route {
            Route::GoogleAutoriser => google_autoriser(&c, &c, f.nom(), exemple),
            // Le compte Google de l'accueil : son application et son jeton vivent sous l'installation.
            Route::DriveLier => google_autoriser(&c, &compagnie::installation::IdDeCompagnie::installation_de(&c), f.nom(), exemple),
            Route::DriveReprendre => drive_reprendre(&c, exemple),
            Route::Importer | Route::ImportationNature | Route::ImportationBrut | Route::ImportationIdentite | Route::ImportationApercu => {
                route(&importee, f.nom(), exemple, "2026-11-02")
            }
            // Le message que l'exemple de `signalement-envoyer` a pose, arrive chez l'editeur : son geste le supprime, et la
            // boite ne l'a plus.
            Route::SignalementSupprimer => {
                compagnie::problemes::partir(&compagnie::problemes::boite_de(&c));
                let vus = |quand: &str| route(&c, "signalements", json!({}), "2026-11-02")["resultat"]["fil"]["messages"].as_array().unwrap_or_else(|| panic!("{} : aucun message", quand)).clone();
                let avant = vus("avant");
                let r = route(&c, f.nom(), avant[0]["gestes"][0]["charge"].clone(), "2026-11-02");
                assert_eq!(r["resultat"]["phrase"], json!("Message supprimé."), "{}", r);
                assert!(!compagnie::problemes::signalements(&compagnie::problemes::boite_de(&c)).unwrap().iter().any(|m| json!(m.garde.id) == avant[0]["gestes"][0]["charge"]["message"]), "le message supprimé est encore là");
                r
            }
            // Une reprise coupee, a abandonner : un dossier de l'installation qui ne porte que sa marque (illisible : elle
            // s'abandonne de meme).
            Route::DriveAbandonner => {
                let coupee = c.parent().unwrap().join("ajoutee-reprise-coupee");
                std::fs::create_dir_all(coupee.join("config")).unwrap();
                std::fs::write(coupee.join("config/reprise-en-cours.json"), "{}").unwrap();
                let r = route_avec(&c, f.nom(), exemple, "2026-11-02", &[(VARIABLE_ESSAIS, "exemple")]);
                assert!(!coupee.exists(), "drive-abandonner : le dossier de la reprise est encore là : {}", r);
                r
            }
            // La suppression efface une compagnie ajoutee a part, pas celle des exemples.
            Route::CompagnieSupprimer => {
                let autre = c.parent().unwrap().join("ajoutee-a-supprimer");
                crate::outils::copier(&c.join("config"), &autre.join("config"));
                std::fs::write(autre.join("COPIE-DE-DEVELOPPEMENT.json"), json!({"copie_de": "compagnie fictive ajoutée", "ajoutee": true, "quand": "2026-11-09T09:00:00", "quoi": "ajoutee"}).to_string()).unwrap();
                let r = route(&autre, f.nom(), exemple, "2026-11-02");
                assert!(!autre.exists(), "compagnie-supprimer : la compagnie est encore la");
                r
            }
            // Le mot de passe du logiciel ne se retire que d'un coffre vide : celui d'une compagnie a part, qui n'a que lui.
            Route::MotDePasseRetirer => {
                let seule = c.parent().unwrap().join("mot-de-passe-seul");
                crate::outils::copier(&c.join("config"), &seule.join("config"));
                for p in ["config/coffre.bin", "config/google-jeton.bin"] {
                    if let Err(e) = std::fs::remove_file(seule.join(p)) {
                        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{} : {}", p, e);
                    }
                }
                std::fs::copy(c.join("COPIE-DE-DEVELOPPEMENT.json"), seule.join("COPIE-DE-DEVELOPPEMENT.json")).unwrap();
                compagnie::coffre::Coffre::sur(&seule, seule.join("pas-de-cle"), quand).poser_ouverture(&socle::secret::Secret::nouveau("exemple"), None).unwrap();
                route_avec(&seule, f.nom(), exemple, "2026-11-02", &[(VARIABLE_ESSAIS, "exemple")])
            }
            // Le mot de passe oublie efface le coffre d'une compagnie a part, qui ne s'ouvre par aucune voie (ni seance
            // gardee, ni mot de passe tape) : le coffre, le jeton de Google et la seance gardee s'en vont, le reste de
            // `config/` reste.
            Route::MotDePasseOublie => {
                let oubliee = c.parent().unwrap().join("mot-de-passe-oublie");
                crate::outils::copier(&c.join("config"), &oubliee.join("config"));
                for p in ["config/coffre.bin", "config/google-jeton.bin"] {
                    if let Err(e) = std::fs::remove_file(oubliee.join(p)) {
                        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{} : {}", p, e);
                    }
                }
                std::fs::copy(c.join("COPIE-DE-DEVELOPPEMENT.json"), oubliee.join("COPIE-DE-DEVELOPPEMENT.json")).unwrap();
                let coffre = compagnie::coffre::Coffre::sur(&oubliee, oubliee.join("pas-de-cle"), quand);
                coffre.poser_ouverture(&socle::secret::Secret::nouveau("exemple"), None).unwrap();
                std::fs::write(oubliee.join("config/google-jeton.bin"), "jeton").unwrap();
                let r = route(&oubliee, f.nom(), exemple, "2026-11-02");
                for p in ["config/coffre.bin", "config/google-jeton.bin"] {
                    assert!(!oubliee.join(p).exists(), "{} : {} est encore la", f.nom(), p);
                }
                assert!(oubliee.join("config/entreprise.json").is_file(), "{} : la fiche Employeur s'en est allee", f.nom());
                r
            }
            // Ce qui ne porte que sur une compagnie reelle, une fictive livree ou une compagnie creee en demo se joue dans
            // une installation a part.
            Route::CompagnieCouleur | Route::CompagniesGarder | Route::FermetureSignaler => route(&installation_a_part(&c, f.nom()).1, f.nom(), exemple, "2026-11-02"),
            // La remise a zero retelecharge la fictive, signee de l'editeur : le binaire des essais ne porte aucune cle d'un
            // depot local, et rien ne sort de la machine. `moteur route` attend la fin : le refus est celui du reseau, rien
            // n'est touche.
            Route::CompagnieRemettreAZero => {
                let (inst, reelle) = installation_a_part(&c, f.nom());
                let r = route(&reelle, f.nom(), exemple, "2026-11-02");
                assert_eq!(crate::outils::refus(&r).0, "Reseau", "{} : hors ligne, le refus du réseau : {}", f.nom(), r);
                assert!(inst.join("fictives/fictive-essai/COPIE-DE-DEVELOPPEMENT.json").is_file(), "{} : hors ligne, la fictive est restée", f.nom());
                continue;
            }
            // Un programme ne pose pas la cle de l'assistant (`Charge::sans_les_secrets`) : la route la demande, meme si sa charge la porte.
            Route::AssistantEnregistrer => {
                let mut charge = exemple;
                charge["cle"] = json!("cle-d-essai");
                let r = route_avec(&c, f.nom(), charge, "2026-11-02", &[(VARIABLE_ESSAIS, "exemple")]);
                assert!(crate::outils::refus(&r).1.contains("Donnez la clé API"), "{} : {}", f.nom(), r);
                continue;
            }
            // L'assistant ne repond que dans la fenetre : sa lecture montre la conversation, sa demande dit ou aller.
            Route::AssistantDemander => {
                let r = route(&c, f.nom(), exemple, "2026-11-02");
                assert!(crate::outils::refus(&r).1.contains("dans la fenêtre PuppetPaie"), "{} : {}", f.nom(), r);
                continue;
            }
            // La fictive de l'exemple est celle de l'installation a part, deja la (rien ne sort de la machine) : elle
            // s'ouvre telle quelle.
            Route::FictivesTelecharger => route(&installation_a_part(&c, f.nom()).1, f.nom(), exemple, "2026-11-02"),
            // Le dossier de l'exemple est celui d'un poste ; ici, celui ou l'installation est deja : rien ne bouge.
            Route::LogicielDeplacer => route(&c, f.nom(), json!({ "dossier": inst }), "2026-11-02"),
            // Une installation a part, deja portable : rien ne bouge, rien n'est exige (la cle du poste ne se copie pas).
            Route::LogicielRendrePortable => {
                let (inst, reelle) = installation_a_part(&c, f.nom());
                compagnie::coffre::marquer_portable(&inst).unwrap();
                route(&reelle, f.nom(), exemple, "2026-11-02")
            }
            // La compagnie n'a qu'une annee a regulariser, que l'exemple de `casc-regularise` a deja notee : l'envoi se
            // joue sur cette annee de nouveau a regulariser.
            Route::CascEnvoyer => {
                std::fs::remove_file(c.join("config/casc-svp.json")).unwrap();
                route_avec(&c, f.nom(), exemple, "2026-11-02", &[(VARIABLE_ESSAIS, "exemple")])
            }
            // Le dossier portable : une installation a part qui porte deja les trois systemes (rien ne se telecharge ; les
            // autres que celui de ce programme se retirent).
            Route::PortableCompleter | Route::PortableRetirer => {
                let (inst, reelle) = installation_a_part(&c, f.nom());
                for s in compagnie::maj::Systeme::TOUS {
                    let p = compagnie::maj::programme_de(&inst.join("logiciel"), s, "puppetpaie");
                    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                    std::fs::write(p, "").unwrap();
                }
                route(&reelle, f.nom(), exemple, "2026-11-02")
            }
            // Le message de l'exemple, garde dans la boite du poste comme le releve l'y pose (`problemes::relever_messages`).
            Route::MessageLu => {
                let boite = compagnie::problemes::boite_de(&c);
                let p = compagnie::incidents::INCIDENTS.dans(boite.dossier()).with_file_name("messages-editeur.json");
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(&p, json!([{"numero": 1, "texte": "Un message d'essai.", "le": "2026-11-02", "lu": false}]).to_string()).unwrap();
                route_avec(&c, f.nom(), exemple, "2026-11-02", &[(VARIABLE_ESSAIS, "exemple")])
            }
            // Les documents d'un salarie partent des le dernier jour de son travail du mois, et sa DSN s'ouvre un mois avant
            // son echeance : ceux de novembre, en decembre.
            Route::EnvoyerDocuments | Route::DocumentsImprimer | Route::DepotApercu => route_avec(&c, f.nom(), exemple, "2026-12-01", &[(VARIABLE_ESSAIS, "exemple")]),
            _ => route_avec(&c, f.nom(), exemple, "2026-11-02", &[(VARIABLE_ESSAIS, "exemple")]),
        };
        if r["ok"] != json!(true) {
            fautes.push(format!("{} refuse l'exemple de sa fiche : {}", f.nom(), r));
            continue;
        }
        // On ne charge que ce qu'on ouvre (`AGENTS.md`) : la réponse d'une route que la page lit en chemin ne porte que ce
        // que l'écran montre ; seule une lecture avancée (le catalogue entier, pour la ligne de commande) rend tout, et
        // `liste` rend les choix de la liste qu'on ouvre. Les fictives le tiennent aussi (`rejeu.rs`).
        if f.ecran != routes::catalogue::Ecran::LectureAvancee && f.route != Route::Liste {
            trop_lourdes.extend(crate::outils::trop_lourde(f.nom(), &r));
        }
        use routes::catalogue::{Acte, Ecran};
        let dite = r["resultat"]["phrase"].as_str().is_some_and(|p| !p.trim().is_empty());
        match f.ecran {
            Ecran::Geste(_) | Ecran::GesteAvance(_) if f.acte != Acte::Lit && !dite => fautes.push(format!("{} : un geste dit ce qu'il a fait, sa phrase manque : {}", f.nom(), r)),
            Ecran::Rendu(_) | Ecran::RenduAvance(_) | Ecran::Boite(_) | Ecran::BoitePartout | Ecran::Deplie(_) | Ecran::DeplieAvance(_) => {
                if r["resultat"].get("phrase").is_some() || r["resultat"].get("phrases").is_some() {
                    fautes.push(format!("{} : un écran se montre, sa phrase à côté n'est lue de personne : ce qu'elle dit d'utile va dans l'écran (un encart, un rang) : {}", f.nom(), r));
                }
            }
            _ => {}
        }
        let phrases: socle::forme::PhrasesRendues = socle::forme::lire(&r["resultat"], "les phrases que rend une route").unwrap();
        for p in phrases.toutes() {
            if let Some(d) = routes::affiche::defaut(p, usize::MAX, false) {
                phrases_fautives.push(format!("{} : « {} » : {}", f.nom(), p, d.corriger()));
            }
        }
        if f.phrase > 0 {
            let n = phrases.plus_longue();
            if n > f.phrase {
                fautes.push(format!("{} : une phrase qu'elle rend (la sienne, ou celle d'une de ses lignes) passe sa place ({}) : {} caractères : {}", f.nom(), f.phrase, n, r));
            }
        }
    }
    assert!(fautes.is_empty(), "des fiches ne disent pas ce que leur route rend :\n{}", fautes.join("\n"));
    assert!(phrases_fautives.is_empty(), "des phrases que rendent les routes ne sont pas faites pour l'écran (un fichier, un chemin, un terme de code) : récris-les en mots, dans le moteur :\n{}", phrases_fautives.join("\n"));
    assert!(trop_lourdes.is_empty(), "des réponses que la page lit en chemin passent {} caractères, ou une liste {} choix : ce qui ne se voit pas se lit quand on l'ouvre :\n{}", crate::outils::POIDS_D_UNE_REPONSE, crate::outils::CHOIX_D_UNE_LISTE, trop_lourdes.join("\n"));
}

/// LE PREMIER ECRAN DE LA PAGE DES DROITS (`atelier/site/droits/premier-ecran.json`), que la page pose avant que le
/// moteur soit charge, est ce que la route `droits-des-pieces` rend sans charge ni piece, au dossier du depot pres : il
/// y est vide (`null`), la page ne posant les bulletins qu'une fois que la route a nomme le sien.
#[test]
fn le_premier_ecran_des_droits_est_ce_que_la_route_rend_sans_charge() {
    let inst = crate::outils::installation(&dossier_de_test("structure", "premier-ecran"), "2026.10.22");
    let c = ajouter_venant(&inst, "Demo", Venue::Neuve).unwrap().racine;
    let mut rendu = crate::outils::reussi(&route(&c, "droits-des-pieces", json!({}), "2026-11-02")).clone();
    let depots = rendu["ecran"].as_array().unwrap().iter().filter(|b| b["est"] == json!("depot")).count();
    assert_eq!(depots, 1, "un seul depot dans l'ecran sans charge : {}", rendu);
    for b in rendu["ecran"].as_array_mut().unwrap().iter_mut().filter(|b| b["est"] == json!("depot")) {
        b["dossier"] = Value::Null;
    }
    let fichier = espace().join("../site/droits/premier-ecran.json");
    let fige: Value = serde_json::from_str(&std::fs::read_to_string(&fichier).unwrap()).unwrap();
    assert_eq!(rendu, fige, "{} n'est plus ce que la route rend sans charge : recopie-y sa reponse (`resultat`), le dossier du depot a null", fichier.display());
}


/// L'exemple de `drive-reprendre`, sur un faux Drive local (rien ne sort de la machine), apres celui de `drive-lier`
/// (le jeton de l'accueil) : sous `PuppetPaie`, le dossier d'une compagnie (`cie-essai`, sa marque) dont la sauvegarde
/// ne porte que sa fiche Employeur. L'installation des exemples est celle d'un poste : la compagnie reprise est reelle.
fn drive_reprendre(c: &Path, exemple: Value) -> Value {
    let fiche = std::fs::read(c.join("config/entreprise.json")).unwrap();
    let md5 = envois::drive::EmpreinteMd5::des_octets(&fiche).texte().to_string();
    let taille = fiche.len().to_string();
    let (google, _) = crate::outils::serveur(move |r| {
        let q = decoder(&r.requete);
        let dossiers = |l: Value| crate::outils::http_json(200, &json!({"files": l}));
        Some(match r.chemin.as_str() {
            "/token" => crate::outils::http_json(200, &json!({"refresh_token": "essai", "access_token": "essai", "expires_in": 3600, "scope": ""})),
            "/userinfo" => crate::outils::http_json(200, &json!({"email": "sauvegarde@exemple.invalid"})),
            "/drive/v3/files/entreprise-essai" => crate::outils::http(200, "application/json", &fiche),
            "/drive/v3/files" if q.contains("'root' in parents and mimeType") => dossiers(json!([{"id": "racine-essai", "name": "PuppetPaie"}])),
            "/drive/v3/files" if q.contains("'racine-essai' in parents and mimeType") => dossiers(json!([{"id": "cie-essai", "name": "La Reprise d'essai", "appProperties": {"puppetpaie_compagnie": "cie:0123456789abcdef0123456789abcdef", "puppetpaie_derniere": "2026-11-01T10:00"}}])),
            "/drive/v3/files" if q.contains("'cie-essai' in parents and mimeType") => dossiers(json!([{"id": "sauvegarde-essai", "name": "sauvegarde"}])),
            "/drive/v3/files" if q.contains("'sauvegarde-essai' in parents and mimeType") => dossiers(json!([{"id": "config-essai", "name": "config"}])),
            // La liste des fichiers d'un dossier (`Drive::lister`) : sa requete ne filtre pas le type (ses `fields`, si).
            "/drive/v3/files" if q.contains("'config-essai' in parents and trashed") => {
                dossiers(json!([{"id": "entreprise-essai", "name": "entreprise.json", "md5Checksum": md5, "size": taille, "mimeType": "application/json"}]))
            }
            "/drive/v3/files" => dossiers(json!([])),
            _ => crate::outils::http(404, "text/plain", b""),
        })
    });
    // En ligne de commande, la reprise lie d'abord le compte de l'accueil (rien ne le tient d'une commande a l'autre).
    let r = avec_le_navigateur(c, "drive-reprendre", exemple, &google);
    let reprise = c.parent().unwrap().parent().unwrap().join("compagnies").join("la-reprise-d-essai");
    assert!(reprise.join("config/entreprise.json").is_file() && !reprise.join("COPIE-DE-DEVELOPPEMENT.json").exists(), "drive-reprendre : la compagnie reprise n'est pas là : {}", r);
    r
}

/// Une requete encodee comme le client Drive l'encode (`envois::google::encoder` : `+` pour l'espace, `%XX`), en clair.
fn decoder(t: &str) -> String {
    let o = t.as_bytes();
    let mut s = Vec::new();
    let mut i = 0;
    while i < o.len() {
        match o[i] {
            b'+' => s.push(b' '),
            b'%' if i + 2 < o.len() => {
                s.push(u8::from_str_radix(std::str::from_utf8(&o[i + 1..i + 3]).unwrap(), 16).unwrap());
                i += 2;
            }
            b => s.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&s).into_owned()
}

/// L'exemple de `google-autoriser` (ou de `drive-lier`), sur un faux Google local (rien ne sort de la machine) : le test
/// fait le navigateur (il lit l'adresse de la fenetre de Google que le moteur dit sur sa sortie d'erreur, et renvoie un
/// code a l'adresse locale qu'elle nomme) ; le faux Google rend un jeton et l'adresse du compte. `sous` : ou l'application
/// de la compagnie se pose (la compagnie, ou l'installation pour l'accueil).
fn google_autoriser(c: &Path, sous: &Path, route: &str, exemple: Value) -> Value {
    let (google, _) = crate::outils::serveur(|r| {
        Some(match r.chemin.as_str() {
            "/token" => crate::outils::http_json(200, &json!({"refresh_token": "essai", "access_token": "essai", "scope": ""})),
            "/userinfo" => crate::outils::http_json(200, &json!({"email": "sauvegarde@exemple.invalid"})),
            _ => crate::outils::http(404, "text/plain", b""),
        })
    });
    // L'application du logiciel n'est livree qu'avec une version publiee : celle de la compagnie, inventee.
    std::fs::create_dir_all(sous.join("config")).unwrap();
    std::fs::write(sous.join("config/google.json"), json!({"client_id": "essai.apps.googleusercontent.com", "client_secret": "essai"}).to_string()).unwrap();
    avec_le_navigateur(c, route, exemple, &google)
}

/// La route `route` jouee par `moteur route` sous le faux Google `google`, le test faisant le navigateur de
/// l'autorisation (`google_autoriser`).
fn avec_le_navigateur(c: &Path, route: &str, exemple: Value, google: &str) -> Value {
    use std::io::{BufRead, Read, Write};
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_moteur"));
    cmd.args(["route", "--racine", c.to_str().unwrap(), "--date", "2026-11-02"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::outils::bac_a_sable(&mut cmd, c, "2026-11-02");
    cmd.env(routes::coffre::VARIABLE_GOOGLE_ESSAIS, &google).env(VARIABLE_ESSAIS, "exemple");
    let mut p = cmd.spawn().unwrap();
    p.stdin.take().unwrap().write_all(json!({"route": route, "charge": exemple}).to_string().as_bytes()).unwrap();
    let (envoi, recu) = std::sync::mpsc::channel();
    let erreur = p.stderr.take().unwrap();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(erreur).lines().map_while(Result::ok) {
            let _ = envoi.send(l);
        }
    });
    let adresse = recu.iter().find_map(|l| l.split_once(": https://").map(|(_, u)| u.to_string())).expect("l'adresse de la fenetre de Google");
    let valeur = |cle: &str| adresse.split(['?', '&']).find_map(|kv| kv.strip_prefix(&format!("{}=", cle))).unwrap().to_string();
    let retour = valeur("redirect_uri").replace("%3A", ":").replace("%2F", "/");
    let hote = retour.trim_start_matches("http://").trim_end_matches('/');
    let mut navigateur = std::net::TcpStream::connect(hote).unwrap();
    // Une seule ecriture : le moteur repond et ferme des la premiere ligne lue.
    let requete = format!("GET /?code=essai&state={} HTTP/1.1\r\nHost: {}\r\n\r\n", valeur("state"), hote);
    let _ = navigateur.write_all(requete.as_bytes());
    let _ = navigateur.read_to_end(&mut Vec::new());
    let sortie = p.wait_with_output().unwrap().stdout;
    serde_json::from_slice(&sortie).unwrap()
}

/// L'installation d'un poste, a part, montee pour un exemple : une compagnie creee en demo (`fictive:ajoutee-demo`, telle
/// que la demo en ligne l'ajoute : son marqueur la dit ajoutee), une fictive livree (`fictive:fictive-essai`), une
/// compagnie reelle (`cie:la-compagnie`). Rend l'installation et la reelle.
fn installation_a_part(c: &Path, test: &str) -> (PathBuf, PathBuf) {
    let inst = crate::outils::installation(&dossier_de_test("structure", test), "2026.10.22");
    let demo = inst.join("fictives").join("ajoutee-demo");
    crate::outils::copier(&c.join("config"), &demo.join("config"));
    std::fs::write(demo.join("COPIE-DE-DEVELOPPEMENT.json"), json!({"copie_de": "compagnie fictive ajoutée sur ce poste", "ajoutee": true, "quand": "2026-10-22T09:00:00", "quoi": "ajoutee"}).to_string()).unwrap();
    let reelle = ajouter_venant(&inst, "La Compagnie", Venue::Neuve).unwrap().racine;
    let livree = inst.join("fictives").join("fictive-essai");
    crate::outils::copier(&c.join("config"), &livree.join("config"));
    std::fs::write(livree.join("COPIE-DE-DEVELOPPEMENT.json"), json!({"copie_de": "compagnie fictive essai", "quoi": "livree"}).to_string()).unwrap();
    (inst, reelle)
}

/// Les crates de l'espace, de bas en haut (`membres`) : chacune ne prend qu'a celles d'en dessous ; seul le `socle`, la
/// porte, prend `serde_json` pour son code (`[dependencies]`) : une autre crate qui voudrait lire du JSON brut ne compile
/// pas ; et seul le `socle` prend `rust_decimal`, essais compris : hors de lui, un nombre nu ne se nomme pas, chaque
/// nombre a le type de sa notion (`socle::grandeurs`).
#[test]
fn une_crate_ne_prend_qu_a_celles_du_dessous() {
    let ordre = membres();
    for (rang, nom) in ordre.iter().enumerate() {
        let t = std::fs::read_to_string(espace().join(nom).join("Cargo.toml")).unwrap();
        let sections = || t.split("\n[").filter(|s| s.split(']').next().is_some_and(|h| h.ends_with("dependencies")));
        let dep = |l: &str| l.split([' ', '=', '.']).next().unwrap().to_string();
        // Toute section de dependances du code (`[dependencies]`, `[target.'…'.dependencies]`), pas celles des essais.
        for l in sections().filter(|s| !s.split(']').next().is_some_and(|h| h.contains("dev-"))).flat_map(|s| s.lines().skip(1)) {
            let dep = dep(l);
            if let Some(r) = ordre.iter().position(|x| *x == dep) {
                assert!(r < rang, "{} prend a {}, qui n'est pas en dessous", nom, dep);
            }
            assert!(dep != "serde_json" || nom == "socle", "{} prend serde_json pour son code : seul le socle lit le JSON brut, les autres lisent des formes (`socle::forme`)", nom);
        }
        for l in sections().flat_map(|s| s.lines().skip(1)) {
            assert!(dep(l) != "rust_decimal" || nom == "socle", "{} prend rust_decimal : seul le socle le prend, chaque nombre a le type de sa notion (`socle::grandeurs`)", nom);
        }
    }
}

/// LES NIVEAUX DES LINTS TIENNENT (les `Cargo.toml`) : l'espace interdit le code mort ; chaque crate de l'espace reprend
/// ses niveaux (`[lints] workspace = true`) ; aucune configuration de Cargo ne les abaisse.
#[test]
fn les_niveaux_des_lints_tiennent() {
    let espace_toml = std::fs::read_to_string(espace().join("Cargo.toml")).unwrap();
    assert!(espace_toml.contains("dead_code = \"forbid\""), "l'espace interdit le code mort");
    for nom in membres() {
        let t = std::fs::read_to_string(espace().join(&nom).join("Cargo.toml")).unwrap();
        assert!(t.contains("[lints]\nworkspace = true"), "{} : `[lints] workspace = true`", nom);
    }
    for config in [espace().join(".cargo"), espace().join("../../.cargo")] {
        for f in std::fs::read_dir(&config).into_iter().flatten().flatten() {
            let t = std::fs::read_to_string(f.path()).unwrap();
            assert!(!(t.contains("-A") || t.contains("--cap-lints") || t.contains("-W")), "{} abaisse un lint", f.path().display());
        }
    }
}

/// LE CATALOGUE EST RANGE (lu dans `catalogue()` et `FICHES`, et joue par `moteur route`) : une lecture n'ecrit pas ;
/// les routes qui ecrivent d'un module ont une seule place ; une route inconnue se refuse en se nommant a part.
#[test]
fn le_catalogue_est_range() {
    use routes::catalogue::{Acte, Ecran, FICHES};
    for f in catalogue() {
        match f.ecran {
            Ecran::Rendu(_) | Ecran::RenduAvance(_) | Ecran::Deplie(_) | Ecran::DeplieAvance(_) | Ecran::Demande | Ecran::Piece(_) | Ecran::PieceAvancee(_) | Ecran::Lecture | Ecran::LectureAvancee => assert!(f.acte == Acte::Lit, "{} est une lecture et écrit", f.nom()),
            _ => {}
        }
    }
    for module in FICHES {
        let places: BTreeSet<&str> = module.iter().filter(|f| f.acte != Acte::Lit).filter_map(|f| f.ecran.place()).map(|p| p.nom()).collect();
        assert!(places.len() <= 1, "un module, une place : les routes qui écrivent de {:?} vont à {:?}", module.iter().map(|f| f.nom()).collect::<Vec<_>>(), places);
    }
    let r = route(&treteaux("inconnue"), "pas-une-route", json!({}), "2026-11-02");
    assert!(r["ok"] == json!(false) && r["refus"]["classe"] == json!("RouteInconnue") && r["refus"]["a_part"]["route"].is_string(), "{}", r);
}

/// L'ATELIER N'ENTRE JAMAIS DANS LE LOGICIEL :la crate `atelier` (le binaire `moteur-atelier`) allume la feature
/// `atelier` de ce qu'elle prend, et Cargo unifie les features de ce qu'il construit ensemble. Elle est donc hors de
/// `default-members` de l'espace (la suite ne l'allume jamais), au-dessus de tout le logiciel, et aucun manifeste ne la
/// prend, ni l'espace (toute section, essais compris) ni la fenetre.
#[test]
fn l_atelier_reste_hors_du_logiciel() {
    let (membres, logiciel) = (membres(), le_logiciel());
    assert_eq!(membres[..logiciel.len()], logiciel[..], "`default-members` porte le logiciel, de bas en haut, et les membres hors du logiciel viennent au-dessus");
    let hors: Vec<&String> = membres[logiciel.len()..].iter().collect();
    assert!(hors.iter().any(|h| *h == "atelier"), "l'atelier est un membre de l'espace, hors de `default-members`");
    for h in hors {
        let prend = regex::Regex::new(&format!(r#"^{}\s*=|path\s*=\s*"\.\./{}""#, h, h)).unwrap();
        for nom in logiciel.iter().map(String::as_str).chain(["fenetre", "fabrique-pdf"]) {
            let t = std::fs::read_to_string(espace().join(nom).join("Cargo.toml")).unwrap();
            let mut section = "";
            for l in t.lines() {
                if l.starts_with('[') {
                    section = l;
                } else if section.contains("dependencies") {
                    assert!(!prend.is_match(l), "{}/Cargo.toml prend la crate `{}` ({}) : {}", nom, h, section, l);
                }
            }
        }
    }
}

/// CHAQUE LIGNE DU BULLETIN QUE LE BAREME LIVRE DECLARE DIT A QUI ELLE VA (`engagement::encaissements`) : une cotisation
/// de la DSN, une contribution de branche ou la CASC-SVP la nomme (`lignes`, `paie_la_ligne`, `lignes_bulletin`), elle
/// porte ses composants encaisses (`composants_encaisses`), ou le bordereau de l'Urssaf la porte
/// (`ctp_urssaf.lignes_du_bulletin`, `organismes-base.json`). Une ligne que rien de cela ne nomme irait a repartir. Le
/// bareme se lit par sa forme, a chacun des jours ou il change (`droit::forme_bareme::jours_du_bareme`,
/// `droit::contexte::socle_livre_au`) ; les tables des organismes et de la CASC-SVP, par leur lecture livree.
#[test]
fn chaque_ligne_du_bareme_dit_a_qui_elle_va() {
    use droit::forme_bareme::{Contribution, CotisationDsn, CotisationModifiee, IdDeCotisation, Rubrique};
    #[derive(Default)]
    struct Releve {
        lignes: BTreeSet<String>,
        nommees: BTreeSet<String>,
    }
    impl Releve {
        fn nommer<'a>(&mut self, ids: impl IntoIterator<Item = &'a IdDeCotisation>) {
            self.nommees.extend(ids.into_iter().map(|i| i.as_str().to_string()));
        }
        fn rubriques<'a>(&mut self, rs: impl IntoIterator<Item = &'a Rubrique>) {
            for r in rs {
                self.lignes.insert(r.id.as_str().to_string());
                if r.composants_encaisses.is_some() {
                    self.nommer([&r.id]);
                }
            }
        }
        fn contributions<'a>(&mut self, cs: impl IntoIterator<Item = &'a Contribution>) {
            self.lignes.extend(cs.into_iter().map(|c| c.id.as_str().to_string()));
        }
        fn cotisations<'a>(&mut self, cs: impl IntoIterator<Item = &'a CotisationDsn>) {
            for c in cs {
                self.nommer(c.lignes.iter().flatten().chain(&c.paie_la_ligne));
            }
        }
        fn modifiees<'a>(&mut self, cs: impl IntoIterator<Item = &'a CotisationModifiee>) {
            for c in cs {
                self.nommer(c.lignes.iter().flatten());
            }
        }
        fn categorie(&mut self, c: &droit::forme_bareme::CoucheCategorie) {
            self.rubriques(c.rubriques_ajoutees.iter().flatten());
            self.cotisations(c.cotisations_ajoutees.iter().flatten());
            self.modifiees(c.cotisations_dsn.iter().flatten().map(|(_, m)| m));
            for sous in c.par_statut.iter().flatten().map(|(_, s)| s) {
                self.categorie(sous);
            }
        }
    }
    let aujourdhui = droit::contexte::aujourdhui().unwrap_or_else(|e| panic!("{}", e.en_lignes()));
    let jours = droit::forme_bareme::jours_du_bareme(&aujourdhui).unwrap_or_else(|e| panic!("{}", e.en_lignes())).unwrap_or_else(|s| panic!("{}", socle::echec::Echec::from(s).en_lignes()));
    let mut r = Releve::default();
    for jour in jours {
        let Ok(pile) = droit::contexte::socle_livre_au(&jour).unwrap_or_else(|e| panic!("au {} : {}", jour.iso(), e.en_lignes())) else { continue };
        r.rubriques(&pile.rubriques_bulletin);
        r.cotisations(&pile.cotisations_dsn);
        r.contributions(pile.contributions_conventionnelles.iter().flatten());
        r.nommer(pile.contributions_dsn.iter().flatten().flat_map(|c| &c.lignes));
        for s in pile.par_statut.values() {
            r.rubriques(s.rubriques_bulletin.iter().flatten());
            r.cotisations(s.cotisations_dsn.iter().flatten());
        }
        for c in pile.par_categorie.values() {
            r.categorie(c);
        }
        for n in pile.par_nature.values() {
            r.rubriques(n.rubriques_ajoutees.iter().flatten());
            r.cotisations(n.cotisations_dsn.iter().flatten());
            r.cotisations(n.cpf_cdd.iter().map(|c| &c.cotisation_dsn));
            for s in n.par_statut.iter().flatten().map(|(_, s)| s) {
                r.modifiees(s.cotisations_dsn.iter().flatten().map(|(_, m)| m));
            }
        }
        r.cotisations(pile.chomage_hors_des_annexes.iter().flat_map(|c| &c.cotisations_dsn_ajoutees));
        for conv in pile.par_convention.values().filter_map(|c| c.bareme.as_ref()) {
            r.contributions(conv.contributions_conventionnelles.iter().flatten());
            r.nommer(conv.contributions_dsn.iter().flatten().flat_map(|c| &c.lignes));
            for n in conv.par_nature.iter().flatten().map(|(_, n)| n) {
                r.modifiees(n.cotisations_dsn.iter().flatten().map(|(_, m)| m));
                for s in n.par_statut.iter().flatten().map(|(_, s)| s) {
                    r.modifiees(s.cotisations_dsn.iter().flatten().map(|(_, m)| m));
                }
            }
            for c in conv.par_categorie.iter().flatten().map(|(_, c)| c) {
                for sous in c.par_statut.iter().flatten().map(|(_, s)| s) {
                    r.categorie(sous);
                }
            }
        }
    }
    r.nommer(&droit::adhesions::casc_svp_base().unwrap_or_else(|e| panic!("{}", e.en_lignes())).dsn.lignes_bulletin);
    r.nommer(&droit::organismes::base().unwrap_or_else(|e| panic!("{}", e.en_lignes())).ctp_urssaf.lignes_du_bulletin);
    let Releve { lignes, nommees } = r;
    assert!(!lignes.is_empty());
    let orphelines: Vec<&String> = lignes.difference(&nommees).collect();
    assert!(orphelines.is_empty(), "lignes du barème que rien ne donne à un organisme : {:?}", orphelines);
}

/// CHAQUE LIGNE QU'UNE COTISATION DE BASE 31 NOMME DIT SON COMPOSANT (S21.G00.79.001), UN SEUL, AVEC SA SOURCE, ET UNE
/// COTISATION NE NOMME PAS DEUX LIGNES DU MEME TYPE : `dsn::composants_79` declare un composant par ligne, du type que le
/// bareme livre lui donne (`Rubrique::composant_79`), et la norme refuse deux composants du meme type sous une base
/// assujettie (CCH-16). Une ligne prend le composant que la couche de sa convention lui donne, sinon celui du corps et de
/// ses couches ; la tranche 2 d'un permanent (`prevoyance_t2`), celui de chaque regime du catalogue qui la porte
/// (`Tranche2::composant_79`, `Extension::composant_79`, lus par la forme du catalogue). Les cotisations de base 31 :
/// `bloc78` « 31 » ou un code 059 (une couche de convention), les contributions de branche (`contributions_dsn`) et la
/// CASC-SVP (`lignes_bulletin`) ; une cotisation a son taux n'a pas de ligne, et porte son composant
/// (`CotisationDsn::composant_79`).
#[test]
fn chaque_ligne_d_une_base_31_dit_son_composant() {
    use std::collections::BTreeMap;
    type Portee = Option<String>;
    struct Releve {
        composants: BTreeMap<(Portee, String), BTreeSet<String>>,
        cotisations: Vec<(Portee, Vec<String>)>,
        fautes: Vec<String>,
    }
    fn lu(nom: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(espace().join("../../logiciel/donnees").join(nom)).unwrap()).unwrap()
    }
    fn type_du_composant(c: &Value, ou: &str, fautes: &mut Vec<String>) -> Option<String> {
        if c.get("source").is_none() {
            fautes.push(format!("{} : son composant n'a pas de source", ou));
        }
        let t = c.get("type").and_then(Value::as_str).map(str::to_string);
        if t.is_none() {
            fautes.push(format!("{} : son composant n'a pas de type", ou));
        }
        t
    }
    fn parcourir(v: &Value, cle: Option<&str>, sous_convention: bool, portee: &Portee, r: &mut Releve) {
        match v {
            Value::Array(a) => {
                for e in a {
                    parcourir(e, cle, sous_convention, portee, r);
                }
            }
            Value::Object(o) => {
                if let (Some(id), Some("valeur" | "rubriques_bulletin" | "rubriques_ajoutees" | "contributions_conventionnelles")) = (o.get("id").and_then(Value::as_str), cle) {
                    if let Some(c) = o.get("composant_79") {
                        if let Some(t) = type_du_composant(c, id, &mut r.fautes) {
                            r.composants.entry((portee.clone(), id.to_string())).or_default().insert(t);
                        }
                    }
                }
                if cle == Some("rubriques") {
                    for (id, m) in o {
                        if let Some(c) = m.get("composant_79") {
                            if let Some(t) = type_du_composant(c, id, &mut r.fautes) {
                                r.composants.entry((portee.clone(), id.clone())).or_default().insert(t);
                            }
                        }
                    }
                }
                let base_31 = o.get("bloc78").and_then(Value::as_str) == Some("31") || cle.is_some_and(|k| k.starts_with("059")) || cle == Some("contributions_dsn");
                match (base_31, o.get("lignes").and_then(Value::as_array)) {
                    (true, Some(lignes)) => r.cotisations.push((portee.clone(), lignes.iter().filter_map(Value::as_str).map(str::to_string).collect())),
                    // Une cotisation de base 31 sans lignes se declare a son taux : son composant est le sien.
                    (true, None) if o.get("bloc78").and_then(Value::as_str) == Some("31") => match o.get("composant_79") {
                        Some(c) => {
                            type_du_composant(c, "une cotisation a son taux", &mut r.fautes);
                        }
                        None => r.fautes.push(format!("{:?} : une cotisation de base 31 sans lignes n'a pas de `composant_79`", portee)),
                    },
                    _ => {}
                }
                for (k, x) in o {
                    let idcc = sous_convention && k.len() == 4 && k.chars().all(|c| c.is_ascii_digit());
                    let p = if idcc { Some(k.clone()) } else { portee.clone() };
                    parcourir(x, Some(k), sous_convention || k == "par_convention", &p, r);
                }
            }
            _ => {}
        }
    }
    let mut r = Releve { composants: BTreeMap::new(), cotisations: Vec::new(), fautes: Vec::new() };
    parcourir(&lu("bareme.json"), None, false, &None, &mut r);
    for l in lu("casc-svp-base.json").pointer("/dsn/lignes_bulletin").and_then(Value::as_array).unwrap() {
        r.cotisations.push((None, vec![l.as_str().unwrap().to_string()]));
    }
    // La tranche 2 d'un permanent : le composant de chaque regime qui la porte, lu par la forme du catalogue (le type
    // y rend le composant et sa source obligatoires).
    let catalogue = droit::bareme::prevoyance::catalogue().unwrap();
    let mut t2 = BTreeSet::new();
    for (_, regime) in &catalogue.conventions {
        for bloc in std::iter::once(&regime.obligatoire).chain(regime.obligatoire_cadre.as_ref()) {
            t2.extend(bloc.tranche_2.as_ref().map(|t| t.composant_79.genre.code().to_string()));
        }
        t2.extend(regime.options.as_ref().map(|o| o.extension_t2.composant_79.genre.code().to_string()));
    }
    assert!(!t2.is_empty() && !r.cotisations.is_empty());
    let mut fautes = std::mem::take(&mut r.fautes);
    for (portee, lignes) in &r.cotisations {
        let mut vus: BTreeMap<String, &String> = BTreeMap::new();
        for id in lignes {
            let types = if id == "prevoyance_t2" {
                t2.clone()
            } else {
                r.composants.get(&(portee.clone(), id.clone())).or_else(|| r.composants.get(&(None, id.clone()))).cloned().unwrap_or_default()
            };
            if types.is_empty() {
                fautes.push(format!("{:?} : la ligne `{}` n'a pas de composant", portee, id));
            } else if types.len() > 1 && id != "prevoyance_t2" {
                fautes.push(format!("{:?} : la ligne `{}` a plusieurs composants, {:?}", portee, id, types));
            }
            for t in types {
                if let Some(autre) = vus.insert(t.clone(), id) {
                    fautes.push(format!("{:?} : les lignes `{}` et `{}` d'une cotisation ont le même composant {}", portee, autre, id, t));
                }
            }
        }
    }
    assert!(fautes.is_empty(), "composants des bases 31 : {:#?}", fautes);
}

/// UNE LISTE DE LA NORME QUE LE LOGICIEL DECLARE (`droit::natures::ListeDeLaNorme`) EST CELLE DES VERSIONS LIVREES, ni
/// plus ni moins : pour chaque version (`norme-dsn-base.json`), la liste de valeurs que sa table des formats a relevee
/// pour la rubrique (`formats-dsn-*-base.json`, `moteur-atelier extraire formats`) est exactement l'ensemble des
/// variantes que leurs bornes (`depuis`, `jusqu_a`) disent de cette version ; donc chaque code d'une liste est une
/// variante, et chaque variante est dans au moins une liste.
#[test]
fn une_liste_de_la_norme_est_celle_des_versions_livrees() {
    use droit::natures::{ListeDeLaNorme, ModaliteDuTempsDeTravail, MotifDeRecours, MotifDeRupture};
    fn confronter<T: ListeDeLaNorme>(fautes: &mut Vec<String>) {
        let mut union = BTreeSet::new();
        for n in declarations::norme::versions().unwrap() {
            let valeurs = declarations::formats::format_en(&n, T::RUBRIQUE).unwrap().and_then(|f| f.valeurs);
            let Some(liste) = valeurs.map(|v| v.into_keys().collect::<Vec<String>>()) else {
                fautes.push(format!("{} ({}) : la table des formats de {} n'en a pas la liste", T::quoi(), T::RUBRIQUE, n.version));
                continue;
            };
            for code in &liste {
                match T::du_code_de_la_norme(code) {
                    None => fautes.push(format!("{} ({}) : le code {} de la liste {} n'est pas une variante", T::quoi(), T::RUBRIQUE, code, n.version)),
                    Some(v) if !n.a_dans_sa_liste(v).unwrap() => fautes.push(format!(
                        "{} ({}) : la liste {} a le code {}, que les bornes de sa variante excluent",
                        T::quoi(),
                        T::RUBRIQUE,
                        n.version,
                        code
                    )),
                    Some(_) => {}
                }
            }
            for v in T::toutes() {
                if !liste.iter().any(|c| c == v.code_de_la_norme()) && n.a_dans_sa_liste(*v).unwrap() {
                    fautes.push(format!(
                        "{} ({}) : la variante {} se dit de {}, dont la liste ne l'a pas",
                        T::quoi(),
                        T::RUBRIQUE,
                        v.code_de_la_norme(),
                        n.version
                    ));
                }
            }
            union.extend(liste);
        }
        for v in T::toutes() {
            if !union.contains(v.code_de_la_norme()) {
                fautes.push(format!("{} ({}) : la variante {} n'est dans aucune liste livree", T::quoi(), T::RUBRIQUE, v.code_de_la_norme()));
            }
        }
    }
    let mut fautes = Vec::new();
    confronter::<MotifDeRecours>(&mut fautes);
    confronter::<MotifDeRupture>(&mut fautes);
    confronter::<ModaliteDuTempsDeTravail>(&mut fautes);
    confronter::<droit::base_assujettie::BaseAssujettie>(&mut fautes);
    confronter::<droit::cotisation_etablissement::CotisationDEtablissement>(&mut fautes);
    confronter::<droit::nature_declaration::NatureDeLaDeclaration>(&mut fautes);
    confronter::<droit::type_declaration::TypeDeLaDeclaration>(&mut fautes);
    confronter::<droit::type_taux_pas::TypeDeTauxPas>(&mut fautes);
    confronter::<droit::autre_revenu_brut::AutreElementDeRevenuBrut>(&mut fautes);
    confronter::<droit::code_cotisation::CodeCotisation81>(&mut fautes);
    confronter::<droit::natures::VersionDeLaNorme>(&mut fautes);
    confronter::<droit::preavis::TypeDePreavis>(&mut fautes);
    confronter::<droit::type_de_prime::TypeDePrime>(&mut fautes);
    confronter::<droit::preavis::TransactionEnCours>(&mut fautes);
    confronter::<droit::preavis::RattachementDuVersement>(&mut fautes);
    confronter::<droit::arrets::MotifDArret>(&mut fautes);
    confronter::<droit::arrets::MotifDeReprise>(&mut fautes);
    confronter::<droit::arrets::SubrogationDeLArret>(&mut fautes);
    confronter::<droit::permanents::MotifDeSuspension>(&mut fautes);
    confronter::<droit::natures::UniteDeQuotite>(&mut fautes);
    confronter::<droit::natures::NatureDuContratDsn>(&mut fautes);
    confronter::<droit::natures::DispositifDePolitiquePublique>(&mut fautes);
    confronter::<droit::contrat_d_apprentissage::DiplomePrepare>(&mut fautes);
    confronter::<droit::natures::ModaliteDeDeclarationDeFin>(&mut fautes);
    confronter::<droit::natures::TypeDActivite>(&mut fautes);
    confronter::<droit::natures::TypeDeRemuneration>(&mut fautes);
    confronter::<droit::natures::UniteDeMesure>(&mut fautes);
    confronter::<droit::base_assujettie::TypeDeComposant>(&mut fautes);
    confronter::<droit::organismes::QualifiantDAssiette>(&mut fautes);
    confronter::<droit::cotisation_etablissement::TypeDeBoethExterne>(&mut fautes);
    confronter::<socle::mode::Mode>(&mut fautes);
    confronter::<droit::nature_declaration::NatureDEvenementDeclencheur>(&mut fautes);
    confronter::<droit::apprentissage::CodeTaxe>(&mut fautes);
    assert!(fautes.is_empty(), "une liste de la norme declaree en `enum` est l'union des listes livrees :\n{}", fautes.join("\n"));
}

/// Chaque code qu'un metier du catalogue fait declarer (S21.G00.40.005 : le sien, ou son `code_declare`) est ouvert ce
/// jour dans la table ART de la DSN deposee (`dsn-nomenclatures/table-ART-20260924.txt` : `ART;code;libelle;trigramme;
/// debut;fin`, la fin vide ou a venir).
#[test]
fn chaque_code_declare_par_le_catalogue_est_ouvert() {
    let table = std::fs::read_to_string(espace().join("../reference/sources/dsn-nomenclatures/table-ART-20260924.txt")).unwrap();
    let aujourd_hui = socle::temps::jour_de_paris().iso();
    let ouverts: BTreeSet<&str> = table
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split(';').collect();
            let fin = c.get(5)?.split('/').rev().collect::<Vec<_>>().join("-");
            (c[0] == "ART" && (fin.is_empty() || fin >= aujourd_hui)).then_some(c[1])
        })
        .collect();
    let fermes: Vec<String> = droit::emplois::base()
        .unwrap()
        .emplois
        .iter()
        .filter(|(_, f)| f.annexe.is_some())
        .map(|(code, f)| match &f.code_declare {
            Some(v) => v.code.to_string(),
            None => code.to_string(),
        })
        .filter(|c| !ouverts.contains(c.as_str()))
        .collect();
    assert!(fermes.is_empty(), "codes declares absents ou fermes dans la table ART : {:?}", fermes);
}

/// Le glossaire, `atelier/docs/GLOSSAIRE.md`.
fn glossaire() -> String {
    std::fs::read_to_string(espace().parent().unwrap().join("docs").join("GLOSSAIRE.md")).unwrap()
}

/// CHAQUE TYPE QUE LE GLOSSAIRE CITE EXISTE, ET CHAQUE LIGNE EST COURTE (`atelier/docs/GLOSSAIRE.md`) : l'explication d'un type
/// se lit au-dessus de lui, dans le code. Une ligne de ses
/// tableaux dont la colonne « déclaré dans » nomme des fichiers du code (`…/src/….rs`, sous `atelier/sources/`) a chaque
/// type de sa colonne « son type » (en code ; un chemin `a::b::C` se lit par son dernier segment, ses parametres
/// `<…>` laisses ; en `CamelCase`) declare dans l'un d'eux : `struct`, `enum`, `type`, `trait`, ou une liste de
/// `codes_fermes!` (son nom en tete, suivi de sa phrase). Un type dont le chemin part d'une crate hors de l'espace (la
/// bibliotheque standard) n'y est pas declare ; une ligne qui ne nomme aucun fichier du code n'a rien a verifier.
#[test]
fn chaque_type_du_glossaire_existe() {
    let section = glossaire();
    let en_code = regex::Regex::new("`([^`]+)`").unwrap();
    let fichier_du_code = regex::Regex::new(r"^[a-z_\-]+/src/[A-Za-z0-9_/\-]+\.rs$").unwrap();
    let camel = regex::Regex::new("^[A-Z][A-Za-z0-9]*$").unwrap();
    let crates: BTreeSet<String> = dossiers_des_crates().iter().filter_map(|d| d.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
    let mut fautes = Vec::new();
    let mut lignes_vues = 0;
    for ligne in section.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| notion |")) {
        let colonnes: Vec<&str> = ligne.split('|').map(str::trim).collect();
        let [_, notion, types, declare, _] = colonnes.as_slice() else {
            fautes.push(format!("« {} » : une ligne du glossaire a trois colonnes", ligne));
            continue;
        };
        if ligne.chars().count() > 340 {
            fautes.push(format!("{} : une ligne trop longue ; l'explication va au-dessus du type, dans le code", notion));
        }
        let fichiers: Vec<&str> = en_code.captures_iter(declare).map(|c| c.get(1).unwrap().as_str()).filter(|f| fichier_du_code.is_match(f)).collect();
        if fichiers.is_empty() {
            continue;
        }
        lignes_vues += 1;
        let mut sources = Vec::new();
        for f in &fichiers {
            match std::fs::read_to_string(espace().join(f)) {
                Ok(s) => sources.push(s),
                Err(_) => fautes.push(format!("{} : le fichier {} n'existe pas", notion, f)),
            }
        }
        for t in en_code.captures_iter(types).map(|c| c.get(1).unwrap().as_str()) {
            let chemin = match t.split_once('<') {
                Some((c, _)) => c,
                None => t,
            };
            let segments: Vec<&str> = chemin.split("::").collect();
            if segments.len() > 1 && !crates.contains(segments[0]) {
                continue;
            }
            let nom = segments[segments.len() - 1];
            if !camel.is_match(nom) {
                continue;
            }
            // Une declaration en tete de ligne (un commentaire qui nomme le type ne compte pas).
            let declaration = regex::Regex::new(&format!(r"(?m)^\s*(pub(\([a-z]+\))?\s+)?(struct|enum|type|trait)\s+{0}\b|^\s*{0}\s*,\s*(\x22|\[)", nom)).unwrap();
            if !sources.iter().any(|s| declaration.is_match(s)) {
                fautes.push(format!("{} : le type {} n'est declare dans aucun de {}", notion, nom, fichiers.join(", ")));
            }
        }
    }
    assert!(lignes_vues > 0, "le glossaire n'a aucune ligne qui nomme un fichier du code");
    assert!(fautes.is_empty(), "chaque type que le glossaire cite existe, la ou il le dit :\n{}", fautes.join("\n"));
}

/// Chaque crate de l'espace : chaque dossier de `atelier/sources/` qui a son `Cargo.toml` (`fenetre/` et
/// `fabrique-pdf/` compris, hors de `members`).
pub(crate) fn dossiers_des_crates() -> Vec<PathBuf> {
    std::fs::read_dir(espace()).unwrap().map(|e| e.unwrap().path()).filter(|d| d.join("Cargo.toml").is_file()).collect()
}

/// Les sources de chaque crate de l'espace (`dossiers_des_crates`) : les `.rs` de son `src/`.
pub(crate) fn sources_des_crates() -> Vec<PathBuf> {
    dossiers_des_crates().into_iter().flat_map(|d| sources(&d.join("src"))).collect()
}

/// Les essais de chaque crate de l'espace (`dossiers_des_crates`) qui en a : les `.rs` de son `tests/`.
pub(crate) fn essais_des_crates() -> Vec<PathBuf> {
    dossiers_des_crates().into_iter().filter(|d| d.join("tests").is_dir()).flat_map(|d| sources(&d.join("tests"))).collect()
}

/// Chaque ligne des sources des crates ou `motif` se trouve : `crate/src/…:ligne : ce qu'il a trouve`.
fn lignes_ou(motif: &str) -> Vec<String> {
    let motif = regex::Regex::new(motif).unwrap();
    let mut v = Vec::new();
    for p in sources_des_crates() {
        for (n, l) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
            if let Some(m) = motif.find(l) {
                v.push(format!("{}:{} : `{}`", p.strip_prefix(espace()).unwrap().display(), n + 1, m.as_str().trim()));
            }
        }
    }
    v
}

/// AUCUN FLOTTANT : aucune source d'une crate n'ecrit `f32` ni `f64`. Un montant, un taux sont des grandeurs
/// (`socle::grandeurs`), une mesure d'un PDF une `fabrique_pdf::mesure::Mesure`, le reste des entiers.
#[test]
fn aucun_flottant_dans_le_code() {
    let fautes = lignes_ou(r"(?:^|[^A-Za-z])f(?:32|64)\b");
    assert!(fautes.is_empty(), "aucun flottant : une grandeur, une `Mesure` ou des entiers :\n{}", fautes.join("\n"));
}

/// Un entier signe, ecrit de toutes les facons de Rust : son type de chaque largeur (et celui de la taille d'un pointeur),
/// le suffixe d'un litteral (`0` suivi du type), un nom qui le porte (`as_…`, `visit_…`), son enveloppe de la
/// bibliotheque (`NonZero…`, `Atomic…`), et ses noms de C : ceux de `std::ffi` et `std::os::raw` (`c_…`), et les
/// alias de `libc` et de `std::os` (le descripteur d'un fichier, l'identifiant d'un processus, un instant, une taille
/// signee, une position). Le motif s'ecrit en morceaux pour ne pas se trouver lui-meme.
fn entier_signe() -> regex::Regex {
    regex::Regex::new(concat!(
        r"(?:^|[^A-Za-z])i(?:size|8|16|32|64|128)\b",
        r"|\b(?:NonZero|Atomic)I(?:size|8|16|32|64|128)\b",
        r"|\bc_(?:char|schar|short|int|long|longlong|(?:ssize|ptrdiff)_t)\b",
        r"|\b(?:pid|time|ssize|off|off64|suseconds|clock|intptr|ptrdiff|int8|int16|int32|int64)_t\b",
        r"|\bRaw(?:Fd)\b",
    ))
    .unwrap()
}

/// AUCUN ENTIER SIGNE BRUT : aucune source hors du socle (`socle/`), du disque (`disque/` : l'entier que le noyau de Windows et le
/// format d'un classeur imposent) et de la fabrique de PDF (`fabrique-pdf/`, une porte entiere, qui a son propre verrou)
/// n'ecrit un entier signe (`entier_signe` : toutes ses largeurs, ses litteraux, ses enveloppes, ses noms de C) : ni le
/// logiciel, ni ses essais, ses exemples et ses scripts de construction, ni l'atelier, ni la fenetre, ni un source inclus
/// (`empreinte.rs`). Seule la cible de Cargo de l'espace (`target/`, a sa racine) n'est pas lue. Chaque nombre porte le
/// type de sa notion (« Le glossaire ») ; un compte est un `usize`.
#[test]
fn aucun_entier_signe_brut() {
    let motif = entier_signe();
    let portes = ["socle", "disque", "fabrique-pdf", "target"].map(|p| espace().join(p));
    let mut fautes = Vec::new();
    for p in sources(&espace()).iter().filter(|p| !portes.iter().any(|porte| p.starts_with(porte))) {
        for (n, l) in std::fs::read_to_string(p).unwrap().lines().enumerate() {
            if let Some(m) = motif.find(l) {
                fautes.push(format!("{}:{} : `{}`", p.strip_prefix(espace()).unwrap().display(), n + 1, m.as_str().trim()));
            }
        }
    }
    assert!(fautes.is_empty(), "aucun entier signe brut : le type de la notion, ou un compte (`usize`) :\n{}", fautes.join("\n"));
}

/// AUCUNE PORTE PUBLIQUE DU SOCLE, DU DISQUE NI DE LA FABRIQUE N'A D'ENTIER SIGNE : le socle et la fabrique de PDF calculent en
/// entiers dedans (la date, l'heure de Paris, les nombres ; la norme PDF et les polices), mais ce qu'ils offrent au
/// reste du logiciel est type. Dans les sources de leur bibliotheque (`src/`), ni une fonction publique (`pub fn`, sa
/// signature jusqu'a son corps), ni le type d'une constante ou d'une statique publique, ni un champ public (d'une
/// structure, ou d'une structure en tuple), ni une variante d'une enumeration publique, ni un alias public (`pub type`),
/// ni l'en-tete d'une implementation d'un trait (`impl … for …`) ne nomment un entier signe (`entier_signe`), que la
/// declaration tienne sur une ligne ou sur plusieurs. Ce qui est interne s'ecrit `pub(crate)` ; `disque::systeme` est lu
/// dehors (la memoire, le disque, le processus), et ses fonctions publiques rendent des valeurs typees : seules ses
/// declarations `extern`, privees, nomment l'entier que le noyau de Windows impose.
#[test]
fn aucune_porte_publique_du_socle_du_disque_ni_de_la_fabrique_n_a_d_entier_signe() {
    let signe = entier_signe();
    let attributs = regex::Regex::new(r"^(?:#\[[^\]]*\]\s*)*").unwrap();
    let fonction = regex::Regex::new(r"^pub\s+(?:const\s+|async\s+|unsafe\s+)*fn\s").unwrap();
    let champ = regex::Regex::new(r"^pub\s+[a-z_][a-z0-9_]*\s*:(.*)$").unwrap();
    let type_public = regex::Regex::new(r"^pub\s+(struct|enum|union)\s").unwrap();
    let mut fautes = Vec::new();
    for racine in ["socle", "disque", "fabrique-pdf"] {
        for p in sources(&espace().join(racine).join("src")) {
            let texte = std::fs::read_to_string(&p).unwrap();
            // Les lignes sans leurs commentaires : un commentaire ne se lit pas hors de la crate.
            let lignes: Vec<&str> = texte.lines().map(|l| match l.find("//") {
                Some(k) => &l[..k],
                None => l,
            }).collect();
            for (i, ligne) in lignes.iter().enumerate() {
                let l = &ligne.trim_start()[attributs.find(ligne.trim_start()).unwrap().end()..];
                // La part publique de la ligne, celle qui se lit hors de la crate.
                let mut parts: Vec<String> = Vec::new();
                if fonction.is_match(l) {
                    // Une signature, sur autant de lignes qu'il faut, jusqu'a son corps (`{`) ou sa fin (`;` hors
                    // des crochets d'un tableau, `[u8; 4]`).
                    parts.push(declaration(&lignes[i..], true));
                } else if let Some(genre) = type_public.captures(l) {
                    // Une enumeration publique : toutes ses variantes ; une structure : son en-tete et ses champs publics.
                    let d = declaration(&lignes[i..], false);
                    match &genre[1] {
                        "enum" => parts.push(d),
                        _ => match d.find(['{', '(']) {
                            Some(k) => {
                                parts.push(d[..k].to_string());
                                let corps = &d[k + 1..];
                                parts.extend(elements(corps).into_iter().map(|e| e.trim()).filter(|e| e.starts_with("pub ")).map(str::to_string));
                            }
                            None => parts.push(d),
                        },
                    }
                } else if let Some(r) = l.strip_prefix("pub const ").or_else(|| l.strip_prefix("pub static ")) {
                    // Son type, entre `:` et `=` ; pas sa valeur, que le socle ou la fabrique calcule.
                    if let Some((_, t)) = r.split_once(':') {
                        parts.push(t.split('=').next().unwrap().to_string());
                    }
                } else if let Some(r) = l.strip_prefix("pub type ") {
                    parts.push(r.to_string());
                } else if let Some(c) = champ.captures(l) {
                    parts.push(c[1].to_string());
                } else if l.starts_with("impl") && l.contains(" for ") {
                    parts.push(l.split('{').next().unwrap().to_string());
                }
                for s in parts {
                    if let Some(m) = signe.find(&s) {
                        fautes.push(format!("{}:{} : `{}` (`{}`)", p.strip_prefix(espace()).unwrap().display(), i + 1, m.as_str().trim(), l));
                    }
                }
            }
        }
    }
    assert!(fautes.is_empty(), "une porte publique du socle, du disque ou de la fabrique prend ou rend un entier signe : le type de la notion, ou `pub(crate)` :\n{}", fautes.join("\n"));
}

/// Une declaration a partir de sa premiere ligne, sur autant de lignes qu'il faut : jusqu'a un `;` hors de toute
/// parenthese, de tout crochet et de toute accolade, ou jusqu'a l'accolade qui ferme son corps ; une signature
/// (`signature`) s'arrete avant son corps (`{`).
fn declaration(lignes: &[&str], signature: bool) -> String {
    let mut s = String::new();
    let mut profondeur = 0usize;
    for l in lignes {
        for c in l.chars() {
            match c {
                '{' if signature => return s,
                ';' if profondeur == 0 => return s,
                '(' | '[' | '{' => profondeur += 1,
                ')' | ']' | '}' => {
                    profondeur = profondeur.saturating_sub(1);
                    if c == '}' && profondeur == 0 {
                        s.push(c);
                        return s;
                    }
                }
                _ => {}
            }
            s.push(c);
        }
        s.push(' ');
    }
    s
}

/// Les elements d'une liste separes par des virgules hors de toute parenthese, crochet, accolade ou chevron (`->` n'en
/// ferme pas) : les champs du corps d'une structure.
fn elements(corps: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let (mut profondeur, mut debut, mut avant) = (0usize, 0usize, ' ');
    for (k, c) in corps.char_indices() {
        match c {
            '(' | '[' | '{' | '<' => profondeur += 1,
            '>' if avant == '-' => {}
            ')' | ']' | '}' | '>' => profondeur = profondeur.saturating_sub(1),
            ',' if profondeur == 0 => {
                v.push(&corps[debut..k]);
                debut = k + 1;
            }
            _ => {}
        }
        avant = c;
    }
    v.push(&corps[debut..]);
    v
}

/// LA FABRIQUE EST UNE PORTE ENTIERE (« Les garde-fous sont dans la structure ») : ses entiers sont ceux de la norme PDF
/// et des polices, et rien de la paie n'y entre. Son manifeste (`fabrique-pdf/Cargo.toml`) ne prend aucune crate de
/// l'espace ni `rust_decimal` ; aucun de ses sources (sa bibliotheque, son binaire, ses essais, son script de
/// construction) ne nomme le decimal de `rust_decimal` ; aucun type qu'elle declare (`struct`, `enum`, `type`, `trait`) ne porte le nom d'un
/// type que « Le glossaire » declare hors d'elle (une notion de la paie, du temps, d'un organisme).
#[test]
fn la_fabrique_n_a_ni_decimal_ni_notion_de_la_paie() {
    let fabrique = espace().join("fabrique-pdf");
    let mut fautes = Vec::new();
    let crates: BTreeSet<String> = dossiers_des_crates().iter().filter_map(|d| d.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
    let manifeste = std::fs::read_to_string(fabrique.join("Cargo.toml")).unwrap();
    let mut section = "";
    for l in manifeste.lines() {
        if l.starts_with('[') {
            section = l;
        } else if section.contains("dependencies") {
            let dep = l.split([' ', '=', '.']).next().unwrap();
            if dep == "rust_decimal" || (dep != "fabrique-pdf" && crates.contains(dep)) {
                fautes.push(format!("fabrique-pdf/Cargo.toml prend `{}` ({})", dep, section));
            }
        }
    }
    // Les types que le glossaire declare hors de la fabrique, par leur nom.
    let en_code = regex::Regex::new("`([^`]+)`").unwrap();
    let camel = regex::Regex::new("^[A-Z][A-Za-z0-9]*$").unwrap();
    let mut de_la_paie = BTreeSet::new();
    for ligne in glossaire().lines().filter(|l| l.starts_with("| ")) {
        let colonnes: Vec<&str> = ligne.split('|').map(str::trim).collect();
        let [_, _, types, declare, _] = colonnes.as_slice() else { continue };
        let fichiers: Vec<&str> = en_code.captures_iter(declare).map(|c| c.get(1).unwrap().as_str()).filter(|f| f.ends_with(".rs")).collect();
        if fichiers.is_empty() || fichiers.iter().any(|f| f.starts_with("fabrique-pdf/")) {
            continue;
        }
        for t in en_code.captures_iter(types).map(|c| c.get(1).unwrap().as_str()) {
            let chemin = t.split('<').next().unwrap();
            let nom = chemin.rsplit("::").next().unwrap();
            if camel.is_match(nom) {
                de_la_paie.insert(nom.to_string());
            }
        }
    }
    assert!(!de_la_paie.is_empty(), "le glossaire ne declare aucun type hors de la fabrique");
    let declaration = regex::Regex::new(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?(?:struct|enum|type|trait)\s+([A-Za-z0-9_]+)").unwrap();
    let decimal = regex::Regex::new(r"\bDecimal\b").unwrap();
    for p in sources(&fabrique) {
        for (n, l) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
            let ou = format!("{}:{}", p.strip_prefix(espace()).unwrap().display(), n + 1);
            if decimal.is_match(l) {
                fautes.push(format!("{} : le decimal de `rust_decimal`", ou));
            }
            if let Some(c) = declaration.captures(l) {
                if de_la_paie.contains(&c[1]) {
                    fautes.push(format!("{} : `{}`, une notion que le glossaire declare hors de la fabrique", ou, &c[1]));
                }
            }
        }
    }
    assert!(fautes.is_empty(), "la fabrique de PDF ne prend ni decimal ni notion de la paie :\n{}", fautes.join("\n"));
}

/// AUCUNE VALEUR PAR DEFAUT SI ABSENT (`AGENTS.md`, « Un repli est une absence qui devient une valeur ») : aucune
/// source d'une crate n'ecrit `unwrap_or`, `unwrap_or_default`, `unwrap_or_else`, `map_or` ni `map_or_else`. Une donnee
/// absente reste vide (l'`Option` se porte) ou se refuse ; une erreur remonte (`?`).
#[test]
fn aucune_valeur_par_defaut_si_absent() {
    let fautes = lignes_ou(r"\b(?:unwrap_or(?:_default|_else)?|map_or(?:_else)?)\b");
    assert!(fautes.is_empty(), "une absence ne devient pas une valeur : elle reste `None`, ou se refuse en nommant la case :\n{}", fautes.join("\n"));
}

/// CE QUI REVIENT A L'EDITEUR NE SE DEMANDE PAS A LA PERSONNE : aucune phrase d'une crate ne lui dit de signaler une faute
/// du logiciel ; elle s'ecrit par `socle::du_logiciel!`, qui la fait partir d'elle-meme (`moteur::interface::api`).
#[test]
fn une_faute_du_logiciel_ne_se_demande_pas_a_la_personne() {
    let fautes = lignes_ou(r"signaler (?:ce mois )?au développeur|dire au développeur|Défaut du logiciel : ");
    assert!(fautes.is_empty(), "une faute du logiciel s'écrit par `socle::du_logiciel!` :\n{}", fautes.join("\n"));
}

/// UNE FORME LUE REFUSE CE QU'ELLE NE CONNAIT PAS (« Le corps et ses portes ») : dans les sources des crates, chaque
/// `#[derive(…Deserialize…)]` porte `deny_unknown_fields` entre lui et la declaration du type ; sauf une reponse d'un
/// tiers, qui le dit par son type : `impl socle::forme::ReponseDUnTiers for <elle>`, dans son fichier, et qui ne se lit
/// alors que par `socle::forme::lire_reponse_tiers`.
#[test]
fn chaque_forme_lue_refuse_une_cle_inconnue() {
    let mut fautes = Vec::new();
    for p in sources_des_crates() {
        let t = std::fs::read_to_string(&p).unwrap();
        let lignes: Vec<&str> = t.lines().collect();
        for i in (0..lignes.len()).filter(|i| lignes[*i].contains("derive(") && lignes[*i].contains("Deserialize")) {
            let fin = i + lignes[i..].iter().position(|x| x.contains("struct ") || x.contains("enum ")).unwrap();
            // Une forme a cles : une structure a champs nommes. Une enum ou une enveloppe (`Nom(String)`) n'a pas de cle.
            let Some((_, apres)) = lignes[fin].split_once("struct ") else { continue };
            // Lue par une autre forme (`try_from`, `from`) : c'est elle qui se lit, et elle passe ici a son tour.
            if !lignes[fin].trim_end().ends_with('{') || lignes[i..fin].iter().any(|x| x.contains("from = ")) {
                continue;
            }
            let nom: String = apres.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let tiers = t.contains(&format!("ReponseDUnTiers for {} ", nom));
            if !lignes[i..=fin].join(" ").contains("deny_unknown_fields") && !tiers {
                fautes.push(format!("{}:{} : {}", p.strip_prefix(espace()).unwrap().display(), fin + 1, nom));
            }
        }
    }
    assert!(fautes.is_empty(), "une forme lue sans `deny_unknown_fields`, qui ne se declare pas reponse d'un tiers (`socle::forme::ReponseDUnTiers`) :\n{}", fautes.join("\n"));
}

/// Un source Rust dont les commentaires (de ligne et de bloc, imbriques), les textes (`"…"`, `b"…"`, `r#"…"#`,
/// `br"…"`) et les caracteres (`'…'`, `b'…'`, `'\u{…}'`) sont blanchis, ses sauts de ligne gardes : ce qui reste est
/// le code que le compilateur lit.
pub(crate) fn code_sans_textes(t: &str) -> Vec<char> {
    let mut c: Vec<char> = t.chars().collect();
    let n = c.len();
    let ident = |x: char| x.is_alphanumeric() || x == '_';
    let mut a_blanchir: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < n {
        let avant = if i > 0 { c[i - 1] } else { ' ' };
        let debut = i;
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < n && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                let mut profondeur = 0;
                while i < n {
                    if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                        profondeur += 1;
                        i += 2;
                    } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                        profondeur -= 1;
                        i += 2;
                        if profondeur == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            '"' => {
                i += 1;
                while i < n && c[i] != '"' {
                    i += if c[i] == '\\' { 2 } else { 1 };
                }
                i += 1;
            }
            'r' if (c.get(i + 1) == Some(&'"') || c.get(i + 1) == Some(&'#'))
                && (!ident(avant) || (avant == 'b' && (i < 2 || !ident(c[i - 2])))) =>
            {
                let mut j = i + 1;
                while c.get(j) == Some(&'#') {
                    j += 1;
                }
                let dieses = j - i - 1;
                if c.get(j) != Some(&'"') {
                    i += 1;
                    continue;
                }
                j += 1;
                while j < n && !(c[j] == '"' && (0..dieses).all(|k| c.get(j + 1 + k) == Some(&'#'))) {
                    j += 1;
                }
                i = j + 1 + dieses;
            }
            '\'' if c.get(i + 1) == Some(&'\\') => {
                i += 3;
                while i < n && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            '\'' if c.get(i + 2) == Some(&'\'') => i += 3,
            _ => {
                i += 1;
                continue;
            }
        }
        a_blanchir.push((debut, i.min(n)));
    }
    for (a, b) in a_blanchir {
        for x in &mut c[a..b] {
            if *x != '\n' {
                *x = ' ';
            }
        }
    }
    c
}

/// LES FICHES N'ONT QU'UNE FORME : ce que la lecture de `champs-base.json` ne tient pas (elle apparie lignes et cases,
/// `declarations::champs::ranger`) : les valeurs d'un choix sont celles de son type (la ligne vide en plus), et l'aide
/// d'une case que les normes bornent dit sa longueur (`droit::fiche::texte_borne!`). La ligne `historique` n'est
/// pas une donnee.
#[test]
fn champs_base_et_les_fiches_ont_les_memes_cases() {
    use droit::fiche::{ChampsEntreprise, ChampsSalarie, Declaree};
    fn feuilles<'a>(d: &'a [Declaree], devant: &str, out: &mut Vec<(String, &'a Declaree)>) {
        for c in d {
            let chemin = format!("{}{}", devant, c.cle);
            if c.cases.is_empty() {
                out.push((chemin, c));
            } else {
                feuilles(&c.cases, &format!("{}.", chemin), out);
            }
        }
    }
    fn choix<K>(ou: &str, ligne: &Value, d: &Declaree<K>, fautes: &mut Vec<String>) {
        if d.sorte != droit::fiche::SorteDeCase::Choix {
            return;
        }
        let ecrits: BTreeSet<&str> = ligne["choix"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|v| !v.is_empty()).collect();
        let declares: BTreeSet<&str> = d.valeurs.iter().copied().collect();
        if ecrits != declares {
            fautes.push(format!("{} : champs-base offre {:?}, la forme {:?}", ou, ecrits, declares));
        }
    }
    fn longueur<K>(ou: &str, ligne: &Value, d: &Declaree<K>, fautes: &mut Vec<String>) {
        let Some((n, unite)) = d.longueur else { return };
        let dite = format!("{} {}", n, unite);
        if !ligne["aide"].as_str().unwrap_or("").contains(&dite) {
            fautes.push(format!("{} : son aide ne dit pas sa longueur, « {} » (`texte_borne!`)", ou, dite));
        }
    }
    let base: Value = serde_json::from_str(&std::fs::read_to_string(espace().join("../../logiciel/donnees/champs-base.json")).unwrap()).unwrap();
    let mut fautes = Vec::new();
    for (nom, declarees) in [("entreprise", ChampsEntreprise::cases()), ("salarie", ChampsSalarie::cases())] {
        let lignes: Vec<&Value> = base[nom].as_array().unwrap().iter().filter(|l| l["cle"] != json!("historique")).collect();
        // L'appariement des lignes et des cases, et les cles d'une ligne, la lecture de la table les tient
        // (`declarations::champs::ranger`, `deny_unknown_fields`).
        for l in &lignes {
            let cle = l["cle"].as_str().unwrap_or("");
            let ou = format!("{}.{}", nom, cle);
            let Some(d) = declarees.iter().find(|d| d.cle.nom() == cle) else { continue };
            choix(&ou, l, d, &mut fautes);
            longueur(&ou, l, d, &mut fautes);
            let Some(cases) = l["champs"].as_array().filter(|c| !c.is_empty()) else { continue };
            let mut declarees_ici = Vec::new();
            feuilles(&d.cases, "", &mut declarees_ici);
            for s in cases {
                let sc = s["cle"].as_str().unwrap_or("");
                if let Some((_, ds)) = declarees_ici.iter().find(|(c, _)| c == sc) {
                    choix(&format!("{}.{}", ou, sc), s, ds, &mut fautes);
                    longueur(&format!("{}.{}", ou, sc), s, ds, &mut fautes);
                }
            }
        }
    }
    assert!(fautes.is_empty(), "champs-base.json et la forme des fiches (droit::fiche) se contredisent :\n{}", fautes.join("\n"));
}

/// Les litteraux de chaine d'un source Rust (hors commentaires), avec la ligne ou chacun commence ; une fin de ligne
/// echappee (`\` puis le blanc qui suit) est retiree, comme le fait le compilateur.
pub(crate) fn litteraux_rs(t: &str) -> Vec<(usize, String)> {
    jetons_rs(t).into_iter().filter(|j| !j.3).map(|(l, _, _, _, s)| (l, s)).collect()
}

/// Les litteraux de chaine et les commentaires d'un source Rust : `(ligne, debut, fin, commentaire ?, texte)`, debut et
/// fin en caracteres.
fn jetons_rs(t: &str) -> Vec<(usize, usize, usize, bool, String)> {
    let c: Vec<char> = t.chars().collect();
    let (mut v, mut i, mut ligne) = (Vec::new(), 0, 1);
    while i < c.len() {
        match c[i] {
            '\n' => {
                ligne += 1;
                i += 1;
            }
            '/' if c.get(i + 1) == Some(&'/') => {
                let debut = i;
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
                v.push((ligne, debut, i, true, c[debut..i].iter().collect()));
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                let (debut, l) = (i, ligne);
                i += 2;
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    ligne += (c[i] == '\n') as usize;
                    i += 1;
                }
                i += 2;
                v.push((l, debut, i.min(c.len()), true, c[debut..i.min(c.len())].iter().collect()));
            }
            '\'' => {
                // Un caractere ('"', '\'', '\u{a0}') ; sinon une duree de vie.
                if c.get(i + 1) == Some(&'\\') {
                    i += 2;
                    while i < c.len() && c[i] != '\'' {
                        i += 1;
                    }
                    i += 1;
                } else if c.get(i + 2) == Some(&'\'') {
                    i += 3;
                } else {
                    i += 1;
                }
            }
            'r' if (c.get(i + 1) == Some(&'"') || c.get(i + 1) == Some(&'#')) && (i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '_')) => {
                let mut j = i + 1;
                let mut dieses = 0;
                while c.get(j) == Some(&'#') {
                    dieses += 1;
                    j += 1;
                }
                if c.get(j) != Some(&'"') {
                    i += 1;
                    continue;
                }
                let (debut, ouvre) = (ligne, i);
                let mut s = String::new();
                j += 1;
                while j < c.len() && !(c[j] == '"' && (0..dieses).all(|k| c.get(j + 1 + k) == Some(&'#'))) {
                    ligne += (c[j] == '\n') as usize;
                    s.push(c[j]);
                    j += 1;
                }
                i = j + 1 + dieses;
                v.push((debut, ouvre, i, false, s));
            }
            '"' => {
                let (debut, ouvre) = (ligne, i);
                let mut s = String::new();
                i += 1;
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\\' && c.get(i + 1) == Some(&'\n') {
                        i += 1;
                        while i < c.len() && c[i].is_whitespace() {
                            ligne += (c[i] == '\n') as usize;
                            i += 1;
                        }
                        continue;
                    }
                    if c[i] == '\\' {
                        s.push(c[i]);
                        i += 1;
                    }
                    if let Some(&x) = c.get(i) {
                        ligne += (x == '\n') as usize;
                        s.push(x);
                    }
                    i += 1;
                }
                i += 1;
                v.push((debut, ouvre, i, false, s));
            }
            _ => i += 1,
        }
    }
    v
}

/// LA PAGE SE CHARGE : chaque script se lit sans erreur de syntaxe (`node --check`), et ses scripts, classiques
/// (`index.html`, `<script src>`), partagent une seule
/// portee. Un nom declare deux fois au premier niveau (`function`, `const`, `let`, `class`), dans un fichier ou d'un
/// fichier a l'autre, fait refuser le second fichier entier au navigateur, et tout ce qu'il porte manque a l'ecran.
#[test]
fn chaque_script_de_la_page_se_charge() {
    let decl = regex::Regex::new(r"(?m)^(?:async\s+)?(?:function\*?|const|let|class)\s+([A-Za-z_$][\w$]*)").unwrap();
    let mut vus: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let mut mal_ecrits = Vec::new();
    for p in std::fs::read_dir(depot().join("logiciel/interface/js")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "js")) {
        let t = std::fs::read_to_string(&p).unwrap();
        let nom = p.file_name().unwrap().to_string_lossy().into_owned();
        let syntaxe = std::process::Command::new("node").arg("--check").arg(&p).output().expect("node, pour lire chaque script de la page comme le navigateur le lit");
        if !syntaxe.status.success() {
            mal_ecrits.push(format!("{} : {}", nom, String::from_utf8_lossy(&syntaxe.stderr).lines().find(|l| l.contains("Error")).unwrap_or("")));
        }
        for c in decl.captures_iter(&t) {
            let ligne = t[..c.get(0).unwrap().start()].matches('\n').count() + 1;
            vus.entry(c[1].to_string()).or_default().push(format!("{}:{}", nom, ligne));
        }
    }
    assert!(mal_ecrits.is_empty(), "{} script(s) de la page que le navigateur refuserait (node --check) :\n{}", mal_ecrits.len(), mal_ecrits.join("\n"));
    let doubles: Vec<String> = vus.into_iter().filter(|(_, l)| l.len() > 1).map(|(n, l)| format!("{} : {}", n, l.join(", "))).collect();
    assert!(doubles.is_empty(), "{} nom(s) declares deux fois au premier niveau des scripts de la page : le navigateur refuserait le second fichier ; renommer l'un, ou ne garder qu'une declaration :\n{}", doubles.len(), doubles.join("\n"));
}

/// ON NE COUPE JAMAIS UN TEXTE : le CSS de la page (ses feuilles, et les `<style>` des pages que sert la fenetre) n'a ni
/// `text-overflow`, ni `line-clamp`, ni `overflow: hidden` ou `clip` (sur un axe ou les deux). Ce qui ne tient pas
/// defile (`overflow: auto`) ou passe a la ligne ; ce qui deborde se voit, et une phrase trop longue s'ecrit plus brève
/// dans le moteur.
#[test]
fn la_page_ne_coupe_aucun_texte() {
    let coupe = regex::Regex::new(r"(?i)text-overflow|line-clamp|overflow(?:-x|-y)?\s*:\s*(?:hidden|clip)").unwrap();
    let mut fautes = Vec::new();
    for p in fichiers_de_la_page() {
        let t = std::fs::read_to_string(&p).unwrap();
        let feuilles: Vec<(usize, String)> = if p.extension().is_some_and(|x| x == "css") {
            vec![(1, t.clone())]
        } else {
            blocs(&t, "<style", "</style>")
        };
        for (debut, f) in feuilles {
            for (n, l) in sans_commentaires_c(&f).lines().enumerate() {
                if coupe.is_match(l) {
                    let rel = p.canonicalize().unwrap().strip_prefix(depot()).unwrap().to_string_lossy().into_owned();
                    fautes.push(format!("{}:{} : {}", rel, debut + n, l.trim()));
                }
            }
        }
    }
    assert!(
        fautes.is_empty(),
        "{} regle(s) CSS coupent un texte : ce qui ne tient pas defile (`overflow: auto`) ou passe a la ligne, jamais ne se cache :\n{}",
        fautes.len(),
        fautes.join("\n")
    );
}

fn depot() -> PathBuf {
    espace().join("../..").canonicalize().unwrap()
}

/// Le CSS et le HTML de la page : les feuilles et `index.html` de `logiciel/interface/`, et les pages que sert la fenetre
/// (`moteur/src/interface/pages/`).
fn fichiers_de_la_page() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(depot().join("logiciel/interface")).unwrap().flatten().map(|e| e.path()).collect();
    v.extend(std::fs::read_dir(espace().join("moteur/src/interface/pages")).unwrap().flatten().map(|e| e.path()));
    v.retain(|p| p.extension().is_some_and(|x| x == "css" || x == "html"));
    v.sort();
    v
}

/// Ce qui est entre `ouvre` (jusqu'a son `>`) et `ferme`, avec la ligne du fichier ou chaque bloc commence.
fn blocs(t: &str, ouvre: &str, ferme: &str) -> Vec<(usize, String)> {
    let mut v = Vec::new();
    let mut reste = 0;
    while let Some(i) = t[reste..].find(ouvre) {
        let Some(j) = t[reste + i..].find('>') else { break };
        let debut = reste + i + j + 1;
        let fin = t[debut..].find(ferme).map_or(t.len(), |k| debut + k);
        v.push((t[..debut].matches('\n').count() + 1, t[debut..fin].to_string()));
        reste = fin;
    }
    v
}

/// Les commentaires `/* */` (et `//` si `ligne`, pour un script) d'un CSS ou d'un script, avec la ligne de chacun ; une
/// chaine (`'`, `"`, `` ` ``) n'en porte pas.
fn commentaires_c(t: &str, ligne: bool) -> Vec<(usize, String)> {
    let c: Vec<char> = t.chars().collect();
    let (mut v, mut i, mut n) = (Vec::new(), 0, 1);
    while i < c.len() {
        match c[i] {
            '\n' => n += 1,
            '/' if c.get(i + 1) == Some(&'*') => {
                let (debut, l) = (i, n);
                i += 2;
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    n += (c[i] == '\n') as usize;
                    i += 1;
                }
                i += 1;
                v.push((l, c[debut..(i + 1).min(c.len())].iter().collect()));
            }
            '/' if ligne && c.get(i + 1) == Some(&'/') => {
                let debut = i;
                while i + 1 < c.len() && c[i + 1] != '\n' {
                    i += 1;
                }
                v.push((n, c[debut..=i].iter().collect()));
            }
            // Une expression reguliere d'un script (`/[&<>"]/g`) : apres un operateur ou une ouverture, pas une division.
            '/' if ligne && c[..i].iter().rev().find(|x| !x.is_whitespace()).is_none_or(|x| "(,=:[!&|?{};".contains(*x)) => {
                let mut classe = false;
                i += 1;
                while i < c.len() && c[i] != '\n' && (classe || c[i] != '/') {
                    match c[i] {
                        '\\' => i += 1,
                        '[' => classe = true,
                        ']' => classe = false,
                        _ => {}
                    }
                    i += 1;
                }
            }
            q @ ('\'' | '"' | '`') => {
                i += 1;
                while i < c.len() && c[i] != q {
                    i += (c[i] == '\\') as usize;
                    n += (c.get(i) == Some(&'\n')) as usize;
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    v
}

/// Un CSS sans ses commentaires, chaque fin de ligne gardee (les numeros de ligne restent justes).
fn sans_commentaires_c(t: &str) -> String {
    let mut s = t.to_string();
    for (_, c) in commentaires_c(t, false) {
        s = s.replacen(&c, &c.chars().filter(|x| *x == '\n').collect::<String>(), 1);
    }
    s
}

/// LA CARTE VALIDE A UNE VARIANTE PAR NATURE DE `contrats-base.json` (`droit::natures::NatureDeContrat`). Les motifs
/// de recours et de rupture du fichier sont ceux de leurs `enum` : `droit::natures` le verifie a la lecture.
#[test]
fn la_carte_valide_a_une_variante_par_nature() {
    use droit::natures::NatureDeContrat;
    let base: Value = serde_json::from_str(&std::fs::read_to_string(espace().join("../../logiciel/donnees/contrats-base.json")).unwrap()).unwrap();
    let ecrites: BTreeSet<&str> = base["natures"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(ecrites, NatureDeContrat::TOUTES.iter().map(|n| n.cle()).collect::<BTreeSet<_>>(), "une variante de la carte par nature du fichier");
}

/// UNE PIECE PRODUITE N'EST QUE D'UNE SORTE (`documents::SorteDePieceProduite`, dont chaque variante est dans `TOUTES`
/// par construction : `sortes_de_pieces_produites!`) : aucun prefixe n'en commence un autre ; `du_nom` relit la sorte de
/// son prefixe.
#[test]
fn une_piece_produite_n_est_que_d_une_sorte() {
    use documents::SorteDePieceProduite as Sorte;
    for a in Sorte::TOUTES {
        for b in Sorte::TOUTES.iter().filter(|b| *b != a) {
            assert!(!b.prefixe().starts_with(a.prefixe()), "{} commence {}", a.prefixe(), b.prefixe());
        }
        assert_eq!(Sorte::du_nom(a.prefixe()), Some((*a, "")), "du_nom relit {}", a.prefixe());
    }
}

/// CHAQUE CLE DES GRILLES ET DES CLAUSES QU'UN FICHIER LIVRE CITE EXISTE DANS CELUI QU'ELLE DESIGNE (`decisions-t8.md`
/// Q4 (b) : `droit::minima::CleDeGrille` est opaque, sans liste dans le code).
/// Le niveau 3090 de chaque metier (`emplois-base.json`) a sa categorie dans `par_niveau_3090` de chaque convention qui
/// en porte, et cette categorie est une de ses `categories.valeurs` ; il a sa ligne dans `niveaux` de chaque prime
/// d'anciennete, et cette ligne a son salaire dans chacune de ses grilles (`costume`, chaque jauge de `technique`) ;
/// chaque grille, ou montant, qu'un minimum releve pour un metier reprend (`metiers`, `{"annexe", "cachets"}`,
/// `{"annexe", "montants"}`) est une grille de cachets, ou un montant, de cette annexe (`minima-conventionnels.json`) ; une grille que `remplace` nomme est une grille de la meme
/// convention ou du meme accord.
#[test]
fn chaque_cle_citee_existe_dans_le_fichier_qu_elle_designe() {
    let lire = |f: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(espace().join("../../logiciel/donnees").join(f)).unwrap()).unwrap() };
    let (emplois, clauses, minima) = (lire("emplois-base.json"), lire("clauses-conventionnelles-base.json"), lire("minima-conventionnels.json"));
    let mut fautes = Vec::new();
    let metiers = emplois["emplois"].as_object().unwrap();
    let niveaux: BTreeSet<&str> = metiers.values().filter_map(|m| m["classification_3090"]["niveau"].as_str()).collect();
    // Ce que le test parcourt n'est jamais vide : une cle renommee le ferait reussir sans rien verifier.
    let (mut rangements, mut primes, mut reprises_3090) = (0, 0, 0);
    for (idcc, c) in clauses["conventions"].as_object().unwrap() {
        if let Some(par) = c["categories"]["par_niveau_3090"].as_object() {
            rangements += 1;
            for n in &niveaux {
                match par.get(*n).and_then(Value::as_str) {
                    Some(cat) if c["categories"]["valeurs"].get(cat).is_some() => {}
                    Some(cat) => fautes.push(format!("clauses {} : la categorie {} du niveau {} n'est pas une de ses categories", idcc, cat, n)),
                    None => fautes.push(format!("clauses {} : par_niveau_3090 ne range pas le niveau {}", idcc, n)),
                }
            }
        }
        if let Some(prime) = c.get("prime_anciennete") {
            primes += 1;
            for n in &niveaux {
                let Some(ligne) = prime["niveaux"].get(*n).and_then(Value::as_str) else {
                    fautes.push(format!("clauses {} : la prime d'anciennete n'a pas de ligne pour le niveau {}", idcc, n));
                    continue;
                };
                // Son salaire est un montant de l'annexe, dans la grille de la convention et dans celle de chaque accord.
                let g = &prime["salaires_conventionnels"];
                let minima = &minima["conventions"][idcc];
                for grille in std::iter::once(&g["costume"]).chain(g["technique"].as_object().unwrap().values()) {
                    let cle = grille[ligne].as_str().unwrap_or("");
                    for texte in std::iter::once(minima).chain(minima["accords"].as_array().into_iter().flatten()) {
                        if !texte["annexes"][prime["annexe"].as_str().unwrap()]["montants"][cle]["montant"].is_number() {
                            fautes.push(format!("clauses {} : le salaire de la ligne {} ({:?}) n'est pas dans la grille du {}", idcc, ligne, cle, texte["en_vigueur"]));
                        }
                    }
                }
            }
        }
    }
    let annexes_3090 = &minima["conventions"]["3090"]["annexes"];
    // La grille de cachets, ou le montant de l'annexe, qu'un minimum releve pour un metier reprend (`metiers`,
    // `{"annexe", "cachets"}`, `{"annexe", "montants"}`) est une grille de cachets, ou un montant, de cette annexe.
    for m in minima["conventions"]["3090"]["metiers"].as_array().into_iter().flatten() {
        let minimums = m["annexes"].as_array().into_iter().flatten().flat_map(|a| a["rubriques"].as_array().into_iter().flatten()).flat_map(|r| r["minima"].as_array().into_iter().flatten());
        for reprise in minimums.map(|x| &x["montant"]) {
            let Some(table) = ["cachets", "montants"].into_iter().find(|t| reprise.get(*t).is_some()) else { continue };
            reprises_3090 += 1;
            let (annexe, ligne) = (reprise["annexe"].as_str().unwrap_or(""), reprise[table].as_str().unwrap_or(""));
            if annexes_3090[annexe][table].get(ligne).is_none() {
                fautes.push(format!("minima 3090.metiers {:?} : la ligne {} n'est pas dans les {} de l'annexe {}", m["metiers"], ligne, table, annexe));
            }
        }
    }
    for (idcc, c) in minima["conventions"].as_object().unwrap() {
        for texte in std::iter::once(c).chain(c["accords"].as_array().into_iter().flatten()) {
            let grilles: Vec<&Value> = ["grilles", "grilles_complementaires"].iter().flat_map(|g| texte[*g].as_array().into_iter().flatten()).collect();
            let noms: BTreeSet<&str> = grilles.iter().filter_map(|g| g["nom"].as_str()).collect();
            for nomme in grilles.iter().flat_map(|g| g["remplace"].as_array().into_iter().flatten()) {
                if !nomme.as_str().is_some_and(|n| noms.contains(n)) {
                    fautes.push(format!("minima {} : la grille remplacee {} n'est pas une grille du meme texte", idcc, nomme));
                }
            }
        }
    }
    assert!(
        !niveaux.is_empty() && rangements > 0 && primes > 0 && reprises_3090 > 0,
        "le test ne parcourt rien : niveaux 3090 {}, par_niveau_3090 {}, primes d'anciennete {}, grilles reprises par un minimum releve de la 3090 {}",
        niveaux.len(),
        rangements,
        primes,
        reprises_3090
    );
    assert!(fautes.is_empty(), "chaque cle des grilles et des clauses citee existe dans le fichier qu'elle designe :\n{}", fautes.join("\n"));
}

/// LE CATALOGUE LIVRE N'ECRIT AUCUNE CLE QUE SA FORME TAIT : une clé de `minima` d'un métier que la forme lit pour le
/// fichier d'une compagnie et ne garde pas (`droit::emplois::Minima`, une `socle::forme::NonLue`, qui ne se réécrit pas)
/// se lirait et se jetterait sans bruit dans le catalogue livré. Lu puis réécrit, chaque `minima` de
/// `emplois-base.json` se retrouve donc entier.
#[test]
fn le_catalogue_livre_n_ecrit_aucune_cle_que_sa_forme_tait() {
    let emplois: Value = serde_json::from_str(&std::fs::read_to_string(espace().join("../../logiciel/donnees/emplois-base.json")).unwrap()).unwrap();
    let metiers = emplois["emplois"].as_object().unwrap();
    // Ce que le test parcourt n'est jamais vide : une cle renommee le ferait reussir sans rien verifier.
    assert!(metiers.values().any(|m| m["minima"].as_object().is_some_and(|x| !x.is_empty())));
    let mut fautes = Vec::new();
    for (code, m) in metiers {
        let lu: droit::emplois::Minima = socle::forme::lire(&m["minima"], "les minima d'un métier").unwrap();
        let reecrit = serde_json::to_value(&lu).unwrap();
        if reecrit != m["minima"] {
            fautes.push(format!("{} : minima {} se relit {}", code, m["minima"], reecrit));
        }
    }
    assert!(fautes.is_empty(), "le catalogue livré porte des clés que la forme tait :\n{}", fautes.join("\n"));
}

/// DEUX EMPLOIS PERMANENTS NE PORTENT PAS LE MEME EMPLOI : la fiche d'un salarie en « 999SPT » se confronte a l'emploi
/// permanent que son emploi nomme (`droit::emplois::controler_fiche`), qui n'en trouve aucun quand deux le portent.
#[test]
fn deux_emplois_permanents_ne_portent_pas_le_meme_emploi() {
    let emplois: Value = serde_json::from_str(&std::fs::read_to_string(espace().join("../../logiciel/donnees/emplois-base.json")).unwrap()).unwrap();
    let mut vus: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
    let mut fautes = Vec::new();
    for (code, m) in emplois["emplois"].as_object().unwrap().iter().filter(|(_, m)| m.get("annexe").is_none()) {
        let emploi = m["emploi"].as_str().unwrap();
        if let Some(autre) = vus.insert(emploi, code) {
            fautes.push(format!("{} et {} portent l'emploi « {} »", autre, code, emploi));
        }
    }
    assert!(!vus.is_empty(), "le catalogue livré a des emplois permanents");
    assert!(fautes.is_empty(), "deux emplois permanents portent le même emploi :\n{}", fautes.join("\n"));
}

/// LE FORMULAIRE PUBLIE DE « REMPLIR MA FICHE » EST CELUI QUE LE MOTEUR DECLARE : le fichier commite sous
/// `atelier/site/fiche/formulaires/`, nomme par son empreinte, a le contenu que la declaration ecrit
/// (`moteur-atelier formulaire-fiche` l'ecrit), l'exemple de la deduction forfaitaire compris, que le moteur calcule
/// (`routes::fiches::exemple_dfs`) ; avec lui, les communes de La Poste et les communes de naissance que la page charge
/// (`atelier/site/fiche/communes/`, `atelier/site/fiche/naissance/`).
#[test]
fn le_formulaire_publie_est_celui_que_le_moteur_declare() {
    let exemple = routes::fiches::exemple_dfs().unwrap_or_else(|e| panic!("l'exemple de la déduction forfaitaire ne se calcule pas : {}", e.en_lignes()));
    let f = documents::fiche_questionnaire::formulaire_publie(exemple.as_ref()).unwrap_or_else(|e| panic!("le formulaire ne se publie pas : {}", e.en_lignes()));
    let chemin = espace().join("../site/fiche/formulaires").join(f.nom_du_fichier());
    let commite = std::fs::read_to_string(&chemin).unwrap_or_else(|e| panic!("{} : {} ; `moteur-atelier formulaire-fiche` l'écrit, puis on le commite", chemin.display(), e));
    assert_eq!(commite, f.contenu, "{} n'est pas le formulaire que le moteur déclare : `moteur-atelier formulaire-fiche` le réécrit", chemin.display());
    // Les communes que la page charge apres un code postal, et les communes de naissance apres un numero de securite
    // sociale : chaque fichier commite est celui de la table livree, et aucun autre n'y est.
    let communes = documents::fiche_questionnaire::communes_publiees().unwrap_or_else(|e| panic!("les communes ne se publient pas : {}", e.en_lignes()));
    la_table_publiee_est_la_table_livree("communes", communes.into_iter().map(|c| (c.nom_du_fichier(), c.contenu)).collect());
    let naissances = documents::fiche_questionnaire::communes_de_naissance_publiees().unwrap_or_else(|e| panic!("les communes de naissance ne se publient pas : {}", e.en_lignes()));
    la_table_publiee_est_la_table_livree("naissance", naissances.into_iter().map(|c| (c.nom_du_fichier(), c.contenu)).collect());
}

/// Le dossier `atelier/site/fiche/<sous>` a exactement ces fichiers, a ce contenu.
fn la_table_publiee_est_la_table_livree(sous: &str, fichiers: Vec<(String, String)>) {
    let dossier = espace().join("../site/fiche").join(sous);
    let mut commites: Vec<String> = std::fs::read_dir(&dossier)
        .unwrap_or_else(|e| panic!("{} : {} ; `moteur-atelier formulaire-fiche` l'écrit", dossier.display(), e))
        .map(|e| e.unwrap_or_else(|e| panic!("{} : {}", dossier.display(), e)).file_name().to_string_lossy().into_owned())
        .collect();
    commites.sort();
    let attendus: Vec<String> = fichiers.iter().map(|(n, _)| n.clone()).collect();
    assert_eq!(commites, attendus, "{} n'a pas les fichiers de la table livrée : `moteur-atelier formulaire-fiche` les réécrit", dossier.display());
    for (nom, contenu) in fichiers {
        let chemin = dossier.join(nom);
        let commite = std::fs::read_to_string(&chemin).unwrap_or_else(|e| panic!("{} : {}", chemin.display(), e));
        assert!(commite == contenu, "{} n'est pas la table livrée : `moteur-atelier formulaire-fiche` le réécrit", chemin.display());
    }
}

/// LE TEXTE QUE LE LOGICIEL ENVOIE EST LE TEXTE SERVI : pour chaque convention envoyee
/// (`droit::texte_de_convention::ENVOYEES`), le fichier livre (`envoye_sous`), decompresse, est octet pour octet
/// `conventions/<FORME_SERVIE>/<IDCC>.json`. L'ouverture pose l'un, puis prend l'autre au tag de la version
/// (`routes::convention`) : differents, ils se remplaceraient a chaque ouverture. `moteur-atelier releve-conventions
/// fichier` les ecrit ensemble.
#[test]
fn le_texte_envoye_est_le_texte_servi() {
    use std::io::Read as _;
    use droit::texte_de_convention::{envoye_sous, servi_sous, DOSSIER_DU_DEPOT, ENVOYEES};
    let refaire = "`moteur-atelier releve-conventions fichier conventions` les refait ensemble";
    for idcc in &ENVOYEES {
        let envoye = envoye_sous(&depot().join("logiciel/donnees"), idcc);
        let servi = depot().join(DOSSIER_DU_DEPOT).join(servi_sous(idcc));
        let compresse = std::fs::read(&envoye).unwrap_or_else(|e| panic!("{} : {} ; {}", envoye.display(), e, refaire));
        let mut octets = Vec::new();
        flate2::read::GzDecoder::new(compresse.as_slice()).read_to_end(&mut octets).unwrap_or_else(|e| panic!("{} : {}", envoye.display(), e));
        let attendu = std::fs::read(&servi).unwrap_or_else(|e| panic!("{} : {} ; {}", servi.display(), e, refaire));
        assert!(octets == attendu, "{} n'est pas {} : {}", envoye.display(), servi.display(), refaire);
    }
}

/// UNE CONVENTION S'OUVRE SUR SES TITRES, l'article ouvert et ce qui le porte (AGENTS, « On ne charge que ce qu'on ouvre ») :
/// chaque convention envoyee, son vrai texte pose dans la compagnie, tient le poids d'une reponse.
#[test]
fn une_convention_s_ouvre_sans_se_charger_entiere() {
    use std::io::Read as _;
    use droit::texte_de_convention::{envoye_sous, ENVOYEES};
    let inst = crate::outils::installation(&dossier_de_test("structure", "conventions-legeres"), "2026.10.22");
    let c = ajouter_venant(&inst, "Demo", Venue::Neuve).unwrap().racine;
    std::fs::create_dir_all(c.join("config/conventions")).unwrap();
    let mut trop_lourdes = Vec::new();
    for idcc in &ENVOYEES {
        let compresse = std::fs::read(envoye_sous(&depot().join("logiciel/donnees"), idcc)).unwrap();
        let mut octets = Vec::new();
        flate2::read::GzDecoder::new(compresse.as_slice()).read_to_end(&mut octets).unwrap();
        std::fs::write(c.join(format!("config/conventions/{}.json", idcc)), &octets).unwrap();
        let r = route(&c, "convention", json!({"idcc": idcc}), "2026-11-02");
        assert!(r["resultat"]["convention"]["plan"].is_array(), "la convention {} ne se montre pas : {}", idcc, r);
        trop_lourdes.extend(crate::outils::trop_lourde(&format!("convention {}", idcc), &r));
    }
    assert!(trop_lourdes.is_empty(), "des conventions se chargent entieres : {}", trop_lourdes.join("\n"));
}

/// LE BAREME LIVRE EST UNE SUITE DE VALEURS DATEES : chaque case de `logiciel/donnees/bareme.json` est une liste de
/// `{ depuis, valeur, source }`, de la plus ancienne a la plus recente (sa lecture le refuse sinon), et le bareme se lit
/// a chacun des jours ou il change (`droit::forme_bareme::jours_du_bareme`, `droit::contexte::socle_livre_au`) : une
/// valeur deposee qui ne se lirait qu'a son jour ne passe pas.
#[test]
fn chaque_socle_livre_est_range() {
    let aujourdhui = droit::contexte::aujourdhui().unwrap_or_else(|e| panic!("{}", e.en_lignes()));
    let jours = droit::forme_bareme::jours_du_bareme(&aujourdhui).unwrap_or_else(|e| panic!("{}", e.en_lignes())).unwrap_or_else(|s| panic!("{}", socle::echec::Echec::from(s).en_lignes()));
    for jour in jours {
        if let Err(s) = droit::contexte::socle_livre_au(&jour).unwrap_or_else(|e| panic!("au {} : {}", jour.iso(), e.en_lignes())) {
            panic!("le barème livré ne se lit pas au {} : {}", jour.iso(), socle::echec::Echec::from(s).en_lignes());
        }
    }
}

/// LE LECTEUR DES PIECES EN IMAGE QUE LA FENETRE SERT EST CELUI DU DEPOT (`routes::import::lecteur`) : chacun de ses
/// fichiers a, sous `atelier/site/droits/`, l'empreinte que le logiciel attend ; la fenetre ne sert rien d'autre.
#[test]
fn le_lecteur_des_pieces_en_image_a_l_empreinte_du_depot() {
    use routes::import::lecteur::{DOSSIER_DU_DEPOT, FICHIERS};
    for f in FICHIERS {
        let chemin = depot().join(DOSSIER_DU_DEPOT).join(f.nom);
        let octets = std::fs::read(&chemin).unwrap_or_else(|e| panic!("{} : {}", chemin.display(), e));
        assert_eq!(socle::fichiers::Empreinte::des_octets(&octets).texte(), f.empreinte, "{} n'a pas l'empreinte que le logiciel attend", f.nom);
    }
    // pdf.js, que le logiciel embarque : le meme fichier.
    for nom in ["pdf.min.js", "pdf.worker.min.js"] {
        let lire = |d: &str| std::fs::read(depot().join(d).join(nom)).unwrap();
        assert!(lire("logiciel/interface/pdf") == lire("atelier/site/droits/ocr"), "{} livre n'est pas celui du depot", nom);
    }
}
