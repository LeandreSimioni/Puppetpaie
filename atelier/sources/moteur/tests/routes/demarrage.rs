//! UNE COMPAGNIE NEUVE, DU « + » A SA PREMIERE DSN, PAR LA SEULE PAGE. Ce que le moteur decide pour elle :
//!
//! - « Pour demarrer » (`demarrage::manques`) ne demande que ce qui se remplit dans un champ que l'ecran montre : une
//!   valeur deduite se demande par celle dont elle se deduit (le SIREN et le NIC par le SIRET, la forme declaree par sa
//!   forme lisible) ; la qualite du contact DSN ne se demande pas (le moteur l'ecrit :
//!   `dsn::type_du_contact`, prouve dans `tests/dsn/contact_declare.rs`) ; le code du service de sante au travail se
//!   demande par sa case, comme tout ce que la DPAE exige (`exige_par` de `champs-base.json`).
//!   La reponse sur la TVA (la taxe sur les salaires de la DSN de chaque mois qui a des paies) se demande d'avance.
//! - Le SIREN et le NIC se deduisent du SIRET a l'enregistrement de la fiche (`routes::fiches::deriver`) : un SIRET est un
//!   SIREN de 9 chiffres suivi d'un NIC de 5.
//!
//! Chaque test cree sa compagnie par `compagnies::ajouter_venant`, comme le « + » d'un poste.

use std::path::PathBuf;

use routes::accueil::ajouter_venant;
use compagnie::installation::Venue;
use serde_json::{json, Value};

use crate::outils::{datee, dossier_de_test, ecrire, fiche_au, lire, reussi, route};

const JOUR: &str = "2026-11-02";

/// `JOUR`, en jour.
fn le_jour() -> socle::date::Jour {
    crate::outils::le_jour(JOUR)
}

fn neuve(test: &str) -> PathBuf {
    ajouter_venant(&dossier_de_test("demarrage", test), "Les Tréteaux Neufs", Venue::Neuve).unwrap().racine
}

/// Ce que « Pour démarrer » demande : la clé de chaque case de la fiche Employeur à remplir ici, et chaque chose à remplir ailleurs, son titre et où.
fn demande(racine: &std::path::Path) -> (Vec<String>, Vec<(String, Value)>) {
    let r = reussi(&route(racine, "pour-demarrer", json!({}), JOUR)).clone();
    let gestes = r["gestes"].as_array().cloned().unwrap_or_default();
    let cases: Vec<&Value> = gestes.iter().flat_map(|g| g["cases_de_fiche"].as_array().unwrap()).map(|c| &c["case"]).collect();
    let de_l_employeur = |c: &&Value| c["enregistrer"]["charge"]["nom"] == json!("entreprise");
    let ici = gestes.iter().flat_map(|g| g["cases_de_fiche"].as_array().unwrap()).filter(de_l_employeur).map(|c| c["case"]["cle"].as_str().unwrap().to_string()).collect();
    let libelles: Vec<&Value> = cases.iter().map(|c| &c["libelle"]).collect();
    let rangs = r["rangs"].as_array().unwrap().iter().filter(|x| x["pastille"]["mots"] == json!("à remplir") && !libelles.contains(&&x["titre"]));
    (ici, rangs.map(|x| (x["titre"].as_str().unwrap().to_string(), x["remplir"]["endroit"].clone())).collect())
}

/// AUCUN MANQUE NE POINTE VERS UN CHAMP MASQUE, POUR AUCUNE CONVENTION (un bug qui a echappe : « Licence d'entrepreneur de spectacles —
/// bloque la DSN » en 1790, alors que la case y etait repliee). Pour chaque convention du bareme 2026 (et la compagnie qui
/// n'a pas encore dit la sienne), avec et sans permanents, avec et sans spectacle : tout ce que « Pour demarrer » demande
/// dans la fiche Employeur est une case que l'ecran montre (les cases que la route `fiche` rend a la page),
/// et tout champ EXIGE (`exige_si`) est montre.
///
/// La licence (`demarrage::licence_exigee`) : « est entrepreneur de spectacles vivants toute personne qui exerce une
/// activite d'exploitation de lieux de spectacles, de production ou de diffusion de spectacles » (L7122-2), et il declare
/// son activite, le recepisse valant licence (L7122-3 ; `atelier/reference/sources/code-du-travail/articles-20261023.md`).
/// Exigee de la 3090 et de la 1285 (et de la compagnie sans convention) ; en 1790 et en 3252, montree, et exigee des qu'un
/// spectacle est configure ; ni montree ni demandee dans l'audiovisuel. La DSN le prouve dans `tests/dsn/licence.rs`.
#[test]
fn aucun_manque_ne_pointe_vers_un_champ_masque_pour_aucune_convention() {
    let bareme = droit::contexte::socle_livre_au(&le_jour()).unwrap().unwrap();
    let mut conventions: Vec<String> = bareme.par_convention.keys().map(|k| k.to_string()).collect();
    assert_eq!(conventions.len(), 10, "les dix conventions de 2026 : {:?}", conventions);
    conventions.push(String::new());
    let fiche = droit::cases_des_fiches::fiche(droit::fiche::NomDeFiche::Entreprise).unwrap();
    for idcc in &conventions {
        for (permanents, spectacle) in [(false, false), (false, true), (true, false), (true, true)] {
            let nom = format!("grille-{}-{}-{}", if idcc.is_empty() { "sans" } else { idcc }, permanents, spectacle);
            let racine = neuve(&nom);
            let mut fichier = mur::lire_comme_une_fiche::<droit::fiche::FicheEntrepriseDatee>(&racine.join("config/entreprise.json"), "config/entreprise.json").unwrap();
            let valeur = Some(idcc).filter(|i| !i.is_empty()).map(|i| droit::fiche::Idcc::lire(i).unwrap());
            fichier.idcc = Some(vec![droit::fiche::Datee::dite(None, valeur, None)]);
            fichier.emploie_des_permanents = Some(vec![droit::fiche::Datee::dite(None, Some(socle::conditions::EmploieDesPermanents::si(permanents)), None)]);
            ecrire(&racine, "config/entreprise.json", &socle::ecriture::en_valeur(&fichier));
            let ent = fichier.au(&le_jour());
            if spectacle {
                ecrire(&racine, "config/spectacles.json", &json!({"266Z00910022": datee(&json!({"titre": "Le Banc", "actif": true}))}));
            }
            let (ici, ailleurs) = demande(&racine);
            // Ce que la fiche Employeur montre, tel que le moteur le rend a la page (route `fiche`).
            let montres: Vec<Value> = reussi(&route(&racine, "fiche", json!({"nom": "entreprise"}), JOUR))["cases"].as_array().unwrap().iter().map(|c| c["cle"].clone()).collect();
            let montre = |cle: &str| montres.contains(&json!(cle));
            for cle in &ici {
                assert!(montre(cle), "{} : « {} » demande, case masquee", nom, cle);
            }
            // Une case de la fiche Employeur se remplit ici : seul le taux AT/MP a sa propre place (`ATMP_HTML`).
            for (titre, ou) in ailleurs.iter().filter(|(_, ou)| ou.as_str().is_some_and(|o| o.starts_with(droit::page!(Employeur)))) {
                assert!(titre.contains("Accidents du travail"), "{} : « {} » demande, case masquee : {:?}", nom, titre, ou);
            }
            for c in &fiche {
                if c.exige(&ent) {
                    assert!(montre(c.cle.nom()), "{} : « {} » exige et masque", nom, c.cle);
                }
            }
            let demandee = ici.iter().filter(|c| *c == "licence_spectacle").count() == 1;
            let (montree, exigee) = (montre("licence_spectacle"), declarations::demarrage::licence_exigee(&ent, spectacle).unwrap());
            assert_eq!(demandee, exigee, "{} : la licence demandee si et seulement si exigee", nom);
            assert!(!exigee || montree, "{} : la licence exigee, case masquee", nom);
            match idcc.as_str() {
                "3090" | "1285" | "" => assert!(exigee, "{}", nom),
                "1790" | "3252" => assert!(montree && exigee == spectacle, "{} : un lieu sans spectacle n'a pas a la dire", nom),
                _ => assert!(!montree && !exigee, "{} : l'audiovisuel n'a pas de licence de spectacles vivants", nom),
            }
        }
    }
}


/// UN MATRICULE, UN SALARIE (un bug qui a echappe : deux fiches au matricule « 1 » s'enregistraient, et la DSN, qui
/// rapproche chaque salarie de ses declarations par son matricule, S21.G00.30.019, prenait l'un pour l'autre). Un
/// matricule deja porte se refuse a l'enregistrement, en nommant son porteur, et rien n'est ecrit ; une fiche sans
/// matricule prend le suivant.
#[test]
fn un_matricule_deja_porte_se_refuse() {
    let racine = neuve("matricule");
    let fiche = |nom: &str, nir: &str, cle: &str, matricule: Option<&str>| {
        json!({"nom": "salarie", "cle": null, "changements": [
            {"case": "prenom_affichage", "valeur": "Loïe"}, {"case": "nom_affichage", "valeur": nom}, {"case": "nir", "valeur": nir},
            {"case": "nir_cle", "valeur": cle}, {"case": "date_naissance", "valeur": "1982-01-15"},
            {"case": "lieu_naissance_affichage", "valeur": "Nantes"}, {"case": "departement_naissance", "valeur": "44"},
            {"case": "pays_naissance", "valeur": "FR"}, {"case": "code_nationalite_dsn", "valeur": "01"},
            {"case": "adresse_affichage", "valeur": "7 rue de la Paix"}, {"case": "code_postal", "valeur": "44000"},
            {"case": "commune_affichage", "valeur": "Nantes"}, {"case": "emploi_affichage", "valeur": "Comédien"},
            {"case": "statut", "valeur": "artiste"}, {"case": "statut_categoriel_rc", "valeur": "04"}, {"case": "pcs_ese", "valeur": "354c"},
            {"case": "code_emploi_ft", "valeur": "COM010"}, {"case": "statut_conventionnel", "valeur": "05"},
            {"case": "code_salarie", "valeur": matricule}, {"case": "actif", "valeur": true}]})
    };
    reussi(&route(&racine, "enregistrer-fiche", fiche("Fuller", "2820144999002", "46", Some("1")), JOUR));
    let avant = lire(&racine, "config/salaries.json");
    let (_, phrase) = crate::outils::refus(&route(&racine, "enregistrer-fiche", fiche("Duncan", "2820144999013", "35", Some("1")), JOUR));
    assert!(phrase.contains("matricule 1") && phrase.contains("FULLER"), "{}", phrase);
    assert_eq!(lire(&racine, "config/salaries.json"), avant, "un refus n'ecrit rien");
    reussi(&route(&racine, "enregistrer-fiche", fiche("Duncan", "2820144999013", "35", None), JOUR));
    let salaries = lire(&racine, "config/salaries.json");
    let matricules: Vec<String> = salaries
        .as_object()
        .unwrap()
        .iter()
        .filter(|(k, _)| !k.starts_with('_'))
        .map(|(_, s)| fiche_au::<droit::fiche::FicheSalarieDatee>(s, le_jour())["code_salarie"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(matricules.len(), 2);
    assert!(matricules.contains(&"1".to_string()) && matricules.contains(&"2".to_string()), "{:?}", matricules);
}

/// UNE CASE A PARTIES NE DIT QUE CE QUI CHANGE (un bug qui a echappe : envoyer la seule fonction du signataire effacait
/// son prenom et son nom). Une partie que le changement ne nomme pas garde sa valeur ; une partie `null` se vide.
#[test]
fn une_partie_qu_on_ne_dit_pas_garde_sa_valeur() {
    let racine = neuve("parties");
    let signataire = |valeur: Value| json!({"nom": "entreprise", "changements": [{"case": "signataire", "valeur": valeur}], "confirme": true});
    reussi(&route(&racine, "enregistrer-fiche", signataire(json!({"prenom_affichage": "Loïe", "nom_affichage": "Fuller", "fonction": "Gérante"})), JOUR));
    reussi(&route(&racine, "enregistrer-fiche", signataire(json!({"fonction": "Présidente"})), JOUR));
    let ecrit = || fiche_au::<droit::fiche::FicheEntrepriseDatee>(&lire(&racine, "config/entreprise.json"), le_jour())["signataire"].clone();
    let s = ecrit();
    assert_eq!((&s["prenom_affichage"], &s["nom_affichage"], &s["fonction"]), (&json!("Loïe"), &json!("Fuller"), &json!("Présidente")), "{}", s);
    reussi(&route(&racine, "enregistrer-fiche", signataire(json!({"fonction": null})), JOUR));
    let s = ecrit();
    assert!(s.get("fonction").is_none() && s["prenom_affichage"] == json!("Loïe") && s["nom_affichage"] == json!("Fuller"), "{}", s);
}
