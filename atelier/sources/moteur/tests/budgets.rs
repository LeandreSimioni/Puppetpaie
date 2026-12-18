//! LES BUDGETS DES GESTES (`docs/ARCHITECTURE.md`, « On ne calcule que ce qu'on montre ») : chaque geste du budget, joue
//! par sa vraie route sur la fictive du Fil de Fer telle qu'elle est le soir du 30/04/2026 (ses paies de mars et d'avril
//! validees, celles des mois suivants en saisie), et ce que ses compteurs disent (`socle::compteurs`). Un test par ligne
//! du budget ; chacun, quand il echoue, dit le geste, le budget et ce qui a ete compte.
//!
//! SEUL DANS SON FICHIER : la fictive se livre par le rejeu, qui pose le temps et l'installation du processus
//! (`socle/src/temps.rs`, `compagnie::installation::poser_l_installation_du_rejeu`). Chaque test joue sur sa copie de la
//! livraison, dans une installation bridee comme celle du rejeu ; les gestes passent un a la fois (l'installation du
//! rejeu est celle du processus), et chacun lit les compteurs de son fil avant de laisser passer le suivant.
#![forbid(unsafe_code)]

#[path = "outils/mod.rs"]
pub mod outils;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use outils::le_jour;
use serde_json::{json, Value};
use socle::compteurs::{Compteur, Compteurs};

/// Le jour des gestes : celui de la livraison.
const JOUR: &str = "2026-04-30";

/// La fictive livree le soir de `JOUR`, une fois par processus.
fn livree() -> &'static Path {
    static LIVREE: OnceLock<PathBuf> = OnceLock::new();
    LIVREE.get_or_init(|| outils::rejeu::livrer(&outils::rejeu::reference("fictive-fil-de-fer"), &outils::dossier_du_processus("budgets"), le_jour(JOUR)))
}

/// La copie de la fictive livree propre au test `test` : sa racine, dans une installation bridee.
fn copie(test: &str) -> PathBuf {
    let inst = outils::dossier_de_test("budgets", test).join("installation");
    let racine = inst.join("fictives").join("fictive-fil-de-fer");
    outils::copier(livree(), &racine);
    compagnie::bridage::brider(&inst).unwrap();
    racine
}

/// UN GESTE : la route `nom` et sa charge, servies comme la fenetre les sert (`routes::dans_la_fenetre`), le temps fige a
/// 10 h le jour des gestes ; rend sa reponse et les compteurs du geste. Une route qui refuse fait echouer le test : le
/// budget d'un geste se lit sur un geste qui a reussi.
fn jouer(racine: &Path, nom: &str, charge: Value) -> (Value, Compteurs) {
    let (route, charge) = route_et_charge(nom, charge);
    dans_l_installation(racine, || {
        let rep = routes::dans_la_fenetre(&routes::enveloppe::Options::de_la_compagnie(racine), route, &charge);
        (rendue(nom, &rep), socle::compteurs::du_dernier_geste())
    })
}

/// La route `nom` et sa charge, lues comme la fenetre les lit.
fn route_et_charge(nom: &str, charge: Value) -> (routes::catalogue::Route, routes::enveloppe::Charge) {
    let route = routes::catalogue::Route::lire(nom).unwrap_or_else(|| panic!("aucune route {}", nom));
    let charge = routes::enveloppe::Charge::du_texte(charge.to_string().as_bytes()).unwrap_or_else(|e| panic!("{} : la charge ne se lit pas : {}", nom, e.phrase));
    (route, charge)
}

/// La reponse de la route `nom`, qui a reussi.
fn rendue(nom: &str, rep: &routes::enveloppe::Reponse) -> Value {
    let v: Value = serde_json::from_str(&rep.en_json()).unwrap();
    assert_eq!(v["ok"], json!(true), "{} refuse : {}", nom, v);
    v
}

/// `faire`, un geste a la fois, dans l'installation bridee de la copie `racine` (celle du processus, le temps de
/// `faire`), le temps fige a 10 h le jour des gestes sur ce fil.
fn dans_l_installation<T>(racine: &Path, faire: impl FnOnce() -> T) -> T {
    static UN_A_LA_FOIS: Mutex<()> = Mutex::new(());
    let _un = UN_A_LA_FOIS.lock().unwrap_or_else(|p| p.into_inner());
    let instant = socle::paris::Moment::a_paris(le_jour(JOUR), socle::paris::HeureDuJour::a(10, 0)).unwrap();
    let inst = racine.parent().and_then(Path::parent).unwrap().to_path_buf();
    compagnie::installation::poser_l_installation_du_rejeu(Some(inst));
    let fait = socle::temps::pendant(instant, faire);
    compagnie::installation::poser_l_installation_du_rejeu(None);
    fait
}

/// Le budget `budget` de `c` tenu par le geste `geste`, exactement.
fn exactement(geste: &str, c: &Compteurs, budget: &[(Compteur, u64)]) {
    for (quoi, n) in budget {
        assert!(c.de(*quoi) == *n, "{} : budget {} {}, compte {}\n{}", geste, n, quoi.nom(), c.de(*quoi), c.en_lignes());
    }
}

/// Le budget `budget` de `c` tenu par le geste `geste`, au plus.
fn au_plus(geste: &str, c: &Compteurs, budget: &[(Compteur, u64)]) {
    for (quoi, n) in budget {
        assert!(c.de(*quoi) <= *n, "{} : budget {} {} au plus, compte {}\n{}", geste, n, quoi.nom(), c.de(*quoi), c.en_lignes());
    }
}

/// L'aperçu du mois `mois` (ouvrir le mois).
fn ouvrir(racine: &Path, mois: &str) -> Compteurs {
    jouer(racine, "apercu", json!({"mois": mois})).1
}

/// Les paies validees de `salarie` dans les mois payes apres `mois` : les presentes, par le seul lecteur des paies
/// ecrites (`engagement::paies::ecrites_du_mois`).
fn paies_validees_apres(racine: &Path, mois: &str, salarie: &str) -> usize {
    let apres = outils::le_mois(mois);
    let mut n = 0;
    for m in engagement::paies::mois_payes(racine).unwrap().into_iter().filter(|m| *m > apres) {
        n += engagement::paies::ecrites_du_mois(racine, m).unwrap().keys().filter(|(s, _, version)| s.as_str() == salarie && version.is_none()).count();
    }
    n
}

/// Les cartes en saisie de `salarie` dans les mois saisis apres `apres` (tous : `None`) : ce que lit leur calcul (sa fiche,
/// ses paies validees d'avant) change, elles se refont apres le geste (`routes::apres_l_ecriture`).
fn en_saisie(racine: &Path, salarie: &str, apres: Option<&str>) -> usize {
    let apres = apres.map(outils::le_mois);
    let stock = engagement::stock::Stock::du_dossier(racine, &mur::catalogues(racine)).unwrap();
    let mut n = 0;
    for m in stock.mois_saisis(outils::le_mois(JOUR.get(..7).unwrap())).unwrap().into_iter().filter(|m| apres.is_none_or(|a| *m > a)) {
        let vue = stock.vue_du_mois(m).unwrap().expect("un mois saisi a sa saisie");
        n += vue.engagements.iter().filter(|c| !c.est_validee() && c.salarie.as_ref().is_some_and(|s| s.as_str() == salarie)).count();
    }
    n
}

/// CHANGER LE NOM D'UN SALARIE, confirme : aucune piece deposee ne se relit ; seules ses cartes en saisie se refont (sa
/// fiche entre dans leur calcul), et s'ecrivent sa fiche et leurs affiches (ni journal, ni piece).
#[test]
fn changer_le_nom_d_un_salarie() {
    let racine = copie("nom");
    let charge = json!({"nom": "salarie", "cle": "MARCHETOT", "confirme": true, "changements": [{"case": "nom_affichage", "valeur": "Marchetot-Vallée"}]});
    let siennes = u64::try_from(en_saisie(&racine, "MARCHETOT", None)).unwrap();
    let (_, c) = jouer(&racine, "enregistrer-fiche", charge);
    exactement("changer le nom d'un salarie", &c, &[(Compteur::PiecesDeposeesRelues, 0)]);
    au_plus("changer le nom d'un salarie", &c, &[(Compteur::PaiesCalculees, siennes), (Compteur::FichiersEcrits, 1 + siennes)]);
}

/// TAPER DANS UNE CASE D'UNE CARTE, le mois deja ouvert : une case changee sur l'engagement de Solene Marchetot du 07/04
/// s'ecrit dans son brouillon, puis le mois se montre : sa paie se calcule, et elle seule, sans ouvrir un fichier pendant
/// le calcul.
#[test]
fn taper_dans_une_case_d_une_carte() {
    let racine = copie("taper");
    ouvrir(&racine, "2026-04");
    let carte = json!({"ecrite": outils::adresse_du(&racine, outils::le_mois("2026-04"), "MARCHETOT", Some("2026-04-07"))});
    let (_, c) = jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-04", "carte": carte, "changements": [{"case": "spectacle", "valeur": "objet-256Z00931108"}]}));
    exactement("taper dans une case d'une carte", &c, &[(Compteur::PaiesCalculees, 1), (Compteur::FichiersOuvertsPendantUnCalcul, 0)]);
    au_plus("taper dans une case d'une carte", &c, &[(Compteur::PaiesValideesRelues, 9), (Compteur::CataloguesDesRubriques, 5)]);
}

/// TAPER DANS UNE CARTE VALIDEE EN MODIFICATION : l'engagement valide de Solene Marchetot du 07/04 a deja son brouillon ;
/// une deuxieme touche, puis le mois qu'on rouvre, ne calculent que sa paie : les autres cartes la comptent validee,
/// leurs affiches n'ont pas change ; le mois ne se calcule qu'une fois (ses relectures, et le calcul de la carte), et la
/// ligne de la carte qu'elle rend se lit avec les seules cartes de sa salariee (`CarteRendue`).
#[test]
fn taper_dans_une_carte_validee_en_modification() {
    let racine = copie("modifiee");
    ouvrir(&racine, "2026-04");
    let carte = json!({"ecrite": outils::adresse_du(&racine, outils::le_mois("2026-04"), "MARCHETOT", Some("2026-04-07"))});
    jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-04", "carte": carte, "changements": [{"case": "spectacle", "valeur": "objet-256Z00931108"}]}));
    let lieu = "Salle des Fêtes, 42300 Roanne";
    let dates = json!(["2026-04-07", "2026-04-08"]);
    let lignes = json!([
        {"rubrique": "cachet", "quantite": {"cachets": 3}, "taux": 140, "lieu": lieu, "dates": dates, "planning": []},
        {"rubrique": "repas", "quantite": {"unites": 2}, "taux": null, "lieu": lieu, "dates": dates, "planning": []},
        {"rubrique": "nuitee", "quantite": {"unites": 2}, "taux": null, "lieu": lieu, "dates": dates, "planning": []}
    ]);
    let (_, c) = jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-04", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}));
    exactement("taper dans une carte validee en modification", &c, &[(Compteur::PaiesCalculees, 1), (Compteur::FichiersOuvertsPendantUnCalcul, 0)]);
    au_plus("taper dans une carte validee en modification", &c, &[(Compteur::PaiesValideesRelues, 9), (Compteur::CataloguesDesRubriques, 5), (Compteur::EngagementsDUnMoisConstruits, 6)]);
    let o = ouvrir(&racine, "2026-04");
    au_plus("rouvrir un mois ou une carte validee est en modification", &o, &[(Compteur::PaiesCalculees, 1), (Compteur::PaiesValideesRelues, 4), (Compteur::EngagementsDUnMoisConstruits, 5)]);
}

/// OUVRIR UN MOIS OU RIEN N'A CHANGE, une deuxieme fois dans le meme processus : rien ne se calcule. La premiere fois, il
/// relit au plus son budget de paies validees.
#[test]
fn ouvrir_un_mois_ou_rien_n_a_change() {
    let racine = copie("ouvrir");
    let premiere = ouvrir(&racine, "2026-04");
    au_plus("ouvrir un mois", &premiere, &[(Compteur::PaiesValideesRelues, 4), (Compteur::CataloguesDesRubriques, 5)]);
    let c = ouvrir(&racine, "2026-04");
    exactement("ouvrir un mois ou rien n'a change", &c, &[(Compteur::PaiesCalculees, 0)]);
}

/// VALIDER UN ENGAGEMENT : un troisieme engagement de Solene Marchetot en mars (un mois deja declare) calcule sa paie,
/// puis celles de ses mois suivants (ses deux engagements d'avril, valides) et ses cartes en saisie d'apres, dont les
/// cumuls de l'annee changent ; aucune autre.
#[test]
fn valider_un_engagement() {
    let racine = copie("valider");
    let lieu = "Théâtre de la Halle, 71400 Autun";
    let lignes = json!([{"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 140, "lieu": lieu, "dates": ["2026-03-20", "2026-03-21"], "planning": []}]);
    let changements = json!([
        {"case": "nature", "valeur": "cddu_spectacle"},
        {"case": "salarie", "valeur": "MARCHETOT"},
        {"case": "spectacle", "valeur": "objet-256Z00931108"},
        {"case": "lignes", "valeur": lignes}
    ]);
    let (r, _) = jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-03", "carte": {"neuve": "cddu_spectacle"}, "changements": changements}));
    let suivantes = paies_validees_apres(&racine, "2026-03", "MARCHETOT") + en_saisie(&racine, "MARCHETOT", Some("2026-03"));
    let (_, c) = jouer(&racine, "valider-engagement", json!({"mois": "2026-03", "engagement": r["resultat"]["engagement"]}));
    au_plus("valider un engagement", &c, &[(Compteur::PaiesCalculees, 1 + u64::try_from(suivantes).unwrap()), (Compteur::PaiesValideesRelues, 4), (Compteur::CataloguesDesRubriques, 4)]);
}

/// APRES UNE ECRITURE, seulement ce qu'elle touche : une carte neuve de Basile Ferrand s'ecrit en avril (en saisie,
/// elle ne change la paie d'aucun engagement valide). L'ecriture refait ce qui depend d'elle, au plus une paie, la
/// sienne ; relire le mois ensuite (`mois`, la meme route a la fenetre et en ligne de commande) ne calcule rien.
#[test]
fn apres_une_ecriture() {
    let racine = copie("ecriture");
    let changements = json!([{"case": "nature", "valeur": "cddu_spectacle"}, {"case": "salarie", "valeur": "FERRAND"}, {"case": "spectacle", "valeur": "objet-256Z00931107"}]);
    let (_, ecriture) = jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-04", "carte": {"neuve": "cddu_spectacle"}, "changements": changements}));
    au_plus("ecrire une carte neuve", &ecriture, &[(Compteur::PaiesCalculees, 1)]);
    let (_, relu) = jouer(&racine, "mois", json!({"mois": "2026-04"}));
    exactement("relire le mois apres une ecriture", &relu, &[(Compteur::PaiesCalculees, 0)]);
}

/// DEPOSER LA DSN D'AVRIL, en test : elle se fabrique des paies validees, telles qu'elles sont ecrites ; rien ne se
/// recalcule, et le bareme livre ne se decode qu'une fois par epoque (`forme_bareme::lire_le_socle`).
#[test]
fn deposer_une_dsn() {
    let racine = copie("dsn");
    let (_, c) = jouer(&racine, "deposer", json!({"quoi": "dsn", "mois": "2026-04"}));
    exactement("deposer une DSN", &c, &[(Compteur::PaiesCalculees, 0)]);
    au_plus("deposer une DSN", &c, &[(Compteur::BaremesDecodes, 2)]);
}

/// DEMANDER LA SIGNATURE D'UN CONTRAT NEUF (une carte de mai validee) : il se fabrique de son engagement valide, sans
/// rien recalculer, et le bareme livre ne se decode qu'une fois par epoque, quel que soit le nombre de contrats.
#[test]
fn demander_une_signature() {
    let racine = copie("signature");
    let lignes = json!([{"rubrique": "cachet", "quantite": {"cachets": 2}, "taux": 140, "lieu": "Théâtre municipal, 39000 Lons-le-Saunier", "dates": ["2026-05-11", "2026-05-12"], "planning": []}]);
    let (r, _) = jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-05", "carte": {"neuve": "cddu_spectacle"}, "changements": [{"case": "salarie", "valeur": "MARCHETOT"}]}));
    let adresse = r["resultat"]["engagement"].clone();
    let carte = json!({"ecrite": adresse});
    jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-05", "carte": carte, "changements": [{"case": "spectacle", "valeur": "objet-256Z00931108"}]}));
    jouer(&racine, "enregistrer-saisie", json!({"mois": "2026-05", "carte": carte, "changements": [{"case": "lignes", "valeur": lignes}]}));
    jouer(&racine, "valider-engagement", json!({"mois": "2026-05", "engagement": adresse}));
    let contrats = json!([{"salarie": "MARCHETOT", "debut": "2026-05-11"}]);
    let (_, c) = jouer(&racine, "demander-signature", json!({"mois": "2026-05", "contrats": contrats}));
    exactement("demander une signature", &c, &[(Compteur::PaiesCalculees, 0)]);
    au_plus("demander une signature", &c, &[(Compteur::BaremesDecodes, 2)]);
}

/// UN AVERTISSEMENT QUI NE S'AFFICHE PAS NE SE CALCULE PAS : l'adresse electronique d'un salarie changee, confirmee ;
/// l'avertissement d'une valeur deja declaree (les DSN deposees, relues) ne s'affiche pas, aucune DSN ne se relit.
#[test]
fn un_avertissement_qui_ne_s_affiche_pas_ne_se_calcule_pas() {
    let racine = copie("avertissement");
    let charge = json!({"nom": "salarie", "cle": "FERRAND", "confirme": true, "changements": [{"case": "email", "valeur": "basile.ferrand@exemple.org"}]});
    let (_, c) = jouer(&racine, "enregistrer-fiche", charge);
    exactement("changer l'adresse d'un salarie, confirme", &c, &[(Compteur::PiecesDeposeesRelues, 0)]);
}
