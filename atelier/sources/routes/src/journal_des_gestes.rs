//! LE JOURNAL DES GESTES (Léandre, 11/12/2026 : « un petit journal de toutes les actions qui ont été faites », « ça lui
//! permet de reprendre le fil en cours de route ») : chaque route qui écrit ou engage dans une compagnie, quelle que soit
//! la main, y note une ligne à sa porte (`noter`, depuis `crate::repondre`) : l'instant, la route, fait ou refusé, et sa
//! phrase. Un brouillon (une touche de la carte) ne s'y note pas : seul ce qui est enregistré compte. La route
//! `journal-des-gestes` le rend, depuis un jour ou en entier, et l'Historique le montre en tête.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalogue::{Acte, Ecran, Fiche, Route, OPERATION};
use crate::declaration::{charge, dit};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use socle::date::Jour;
use socle::ecran::{EtatDEcran, Pastille};
use socle::echec::R;
use socle::fichiers::CheminRelatif;
use socle::paris::Moment;

/// Le fichier du journal, dans la compagnie.
const GESTES: CheminRelatif = CheminRelatif::du_moteur("journal/gestes.jsonl");

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::JournalDesGestes,
    geste: "Lire ce qui a été fait dans la compagnie, et par qui.",
    charge: &ChargeJournal::CHARGE,
    exemple: r#"{"depuis":"2026-12-01"}"#,
    rend: "titre, dit, colonnes ; gestes (chacun : quand, route, geste, par : dans la fenêtre ou par l'agent, fait, pastille, phrase ; quoi et sous : la ligne telle qu'elle se montre), du plus récent au plus ancien ; premiers (combien l'Historique en montre d'abord) et plus_ancien (son lien vers les autres) ; illisibles (les lignes qui ne se lisent pas)",
    refus: &[OPERATION],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 0,
    ecran: Ecran::Lecture,
}];

charge! {
    /// La charge du journal : le premier jour qu'on lit ; sans lui, tout le journal.
    #[derive(Debug)]
    struct ChargeJournal {
        depuis: Option<Jour> = dit("Depuis le", "le premier jour à lire ; sans lui, tout le journal"),
    }
}

/// UN GESTE NOTE, une ligne de `journal/gestes.jsonl`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GesteNote {
    quand: Moment,
    route: String,
    par: Main,
    fait: bool,
    phrase: String,
}

/// QUI A FAIT LE GESTE (Léandre, 11/12/2026 : « je trouve ça bien qu'on sache qui a fait […] si c'est l'agent ou si
/// c'est l'utilisateur ») : le même logiciel sert les deux mains ; seule l'entrée diffère. La ligne de commande (`moteur
/// route`, le serveur d'outils) est la main de l'agent ; la fenêtre, celle de la personne.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Main {
    Fenetre,
    LigneDeCommande,
}

impl Main {
    fn mots(self) -> &'static str {
        match self {
            Main::Fenetre => "dans la fenêtre",
            Main::LigneDeCommande => "par l'agent",
        }
    }
}

thread_local! {
    static PAR_LA_LIGNE_DE_COMMANDE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `f`, SERVI POUR LA LIGNE DE COMMANDE (`service::servir_l_entree`, et la fenêtre qui sert une route qu'elle lui passe) :
/// les gestes qu'il note se disent faits par l'agent.
pub fn par_la_ligne_de_commande<T>(f: impl FnOnce() -> T) -> T {
    struct Rendre(bool);
    impl Drop for Rendre {
        fn drop(&mut self) {
            PAR_LA_LIGNE_DE_COMMANDE.with(|c| c.set(self.0));
        }
    }
    let _rendre = Rendre(PAR_LA_LIGNE_DE_COMMANDE.with(|c| c.replace(true)));
    f()
}

/// Note le geste `route` à la porte : fait (`Ok`, sa phrase) ou refusé (`Err`, la phrase du refus). Seules les routes
/// qui écrivent ou engagent se notent. Un journal qui ne s'écrit pas ne change pas la réponse de la route : l'incident
/// le dit au développeur.
pub(crate) fn noter(racine: &Path, route: Route, issue: Result<String, String>) {
    let ecrit = crate::catalogue::FICHES.iter().any(|l| crate::catalogue::dans(l, route).is_some_and(|f| matches!(f.acte, Acte::Ecrit | Acte::Engage)));
    // Une compagnie que le geste vient de supprimer n'a plus de journal : on ne la recrée pas pour lui.
    if !ecrit || !racine.is_dir() {
        return;
    }
    let (fait, phrase) = match issue {
        Ok(p) => (true, p),
        Err(p) => (false, p),
    };
    let par = if PAR_LA_LIGNE_DE_COMMANDE.with(|c| c.get()) { Main::LigneDeCommande } else { Main::Fenetre };
    let ligne = GesteNote { quand: socle::temps::secondes(), route: route.nom().to_string(), par, fait, phrase };
    if let Err(e) = ajouter(racine, &ligne) {
        compagnie::diagnostic::noter_moteur(&format!("Le journal des gestes ne s'écrit pas : {}", e.phrase));
    }
}

fn ajouter(racine: &Path, ligne: &GesteNote) -> R<()> {
    use std::io::Write;
    let p = GESTES.dans(racine);
    if let Some(dossier) = p.parent() {
        std::fs::create_dir_all(dossier).map_err(|e| socle::echec::du_disque(dossier, &e))?;
    }
    let texte = socle::ecriture::json_en_ligne(ligne) + "\n";
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p).map_err(|e| socle::echec::du_disque(&p, &e))?;
    f.write_all(texte.as_bytes()).map_err(|e| socle::echec::du_disque(&p, &e))
}

/// Ce que rend le journal.
#[derive(Debug, Serialize)]
struct JournalDesGestes {
    phrase: Phrase,
    titre: &'static str,
    dit: &'static str,
    colonnes: [&'static str; 3],
    gestes: Vec<GesteVu>,
    premiers: usize,
    plus_ancien: &'static str,
    illisibles: usize,
}

/// Combien de gestes l'Historique montre d'abord ; « Plus ancien… » déplie les autres.
const PREMIERS: usize = 10;

/// Un geste tel que le journal le montre.
#[derive(Debug, Serialize)]
struct GesteVu {
    quand: String,
    route: String,
    /// Ce que la fiche de la route dit de son geste ; absent, une route que ce logiciel n'a plus.
    #[serde(skip_serializing_if = "Option::is_none")]
    geste: Option<&'static str>,
    par: &'static str,
    fait: bool,
    pastille: socle::ecran::Pastille,
    phrase: String,
    /// La ligne telle que l'Historique la montre : fait, sa phrase ; refusé, ce qu'on voulait faire, et en dessous
    /// (`sous`) la phrase du refus.
    quoi: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    sous: Option<String>,
}

impl Dite for JournalDesGestes {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// La route du module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::JournalDesGestes => en_json(journal(&porte.ctx.racine, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

fn journal(racine: &Path, c: ChargeJournal) -> R<JournalDesGestes> {
    let p = GESTES.dans(racine);
    let texte = match std::fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(socle::echec::du_disque(&p, &e)),
    };
    let mut gestes = Vec::new();
    let mut illisibles = 0;
    for l in texte.lines().filter(|l| !l.trim().is_empty()) {
        // Une ligne coupée (le poste éteint pendant l'écriture) se compte, et le reste se lit.
        let Ok(g) = socle::forme::lire_texte::<GesteNote>(l, "Une ligne du journal des gestes.") else {
            illisibles += 1;
            continue;
        };
        if c.depuis.is_some_and(|d| g.quand.jour_de_paris() < d) {
            continue;
        }
        let geste = crate::catalogue::catalogue().iter().find(|f| f.route.nom() == g.route).map(|f| f.geste);
        let quand = format!("{} à {}", g.quand.jour_de_paris().jj_mm_aaaa(), socle::paris::ecrit::heure_minute(g.quand, ":"));
        let pastille = if g.fait { Pastille::de(EtatDEcran::Fait, "fait") } else { Pastille::de(EtatDEcran::Refuse, "refusé") };
        let (quoi, sous) = match (g.fait, geste) {
            (false, Some(x)) => (x.to_string(), Some(g.phrase.clone())),
            _ => (g.phrase.clone(), None),
        };
        gestes.push(GesteVu { quand, route: g.route, geste, par: g.par.mots(), fait: g.fait, pastille, phrase: g.phrase, quoi, sous });
    }
    gestes.reverse();
    let depuis = match c.depuis {
        Some(d) => format!(" depuis le {}", d.jj_mm_aaaa()),
        None => String::new(),
    };
    let phrase = match gestes.len() {
        0 => socle::phrase!("Aucun geste{}.", depuis),
        1 => socle::phrase!("1 geste{}.", depuis),
        n => socle::phrase!("{} gestes{}.", n, depuis),
    };
    Ok(JournalDesGestes {
        phrase,
        titre: "Journal",
        dit: "Ce qui a été fait dans la compagnie, geste par geste.",
        colonnes: ["Quand", "Qui", "Geste"],
        gestes,
        premiers: PREMIERS,
        plus_ancien: "Plus ancien…",
        illisibles,
    })
}
