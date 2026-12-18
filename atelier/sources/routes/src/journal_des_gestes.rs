//! LE JOURNAL DES GESTES (Léandre, 11/12/2026 : « un petit journal de toutes les actions qui ont été faites », « ça lui
//! permet de reprendre le fil en cours de route ») : chaque route qui écrit ou engage dans une compagnie, quelle que soit
//! la main, y note une ligne à sa porte (`noter`, depuis `crate::repondre`) : l'instant, la route, fait ou refusé, et sa
//! phrase. Un brouillon (une touche de la carte) ne s'y note pas : seul ce qui est enregistré compte. La route
//! `journal-des-gestes` le rend, les plus récents d'abord, et l'Historique le montre à la fin de son écran.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalogue::{Acte, Ecran, Fiche, Route, OPERATION};
use crate::declaration::{charge, dit};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use socle::date::Jour;
use socle::ecran::{ColonneRendue, EtatDEcran, Pastille, RangeeRendue, SorteDeRangee, TableauRendu};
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
    rend: "l'écran : un tableau, un geste par rangée (quand, qui : dans la fenêtre, par l'agent dans la fenêtre, ou par l'agent, le geste, le refus, fait ou refusé), les plus récents d'abord, une poignée ; dessous, s'il y en a d'autres, le rang « Voir les autres » qui se déplie sur eux (autres) ; illisibles (les lignes qui ne se lisent pas)",
    refus: &[OPERATION],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 0,
    ecran: Ecran::Lecture,
}];

charge! {
    /// La charge du journal : le premier jour qu'on lit (sans lui, tout le journal) ; les gestes montres d'abord (les plus
    /// recents), ou les autres.
    #[derive(Debug, Clone, Default, Serialize)]
    pub(crate) struct ChargeJournal {
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) depuis: Option<Jour> = dit("Depuis le", "le premier jour à lire ; sans lui, tout le journal"),
        #[serde(skip_serializing_if = "Option::is_none")]
        pub(crate) autres: Option<bool> = dit("Les autres", "vrai : les gestes plus anciens que ceux montrés d'abord"),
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
/// c'est l'utilisateur ») : le même logiciel sert les deux mains ; seule l'entrée diffère. La fenêtre est la main de la
/// personne ; la ligne de commande (`moteur route`), celle de l'agent ; l'écran partagé (le serveur d'outils,
/// `routes::mcp`), l'agent qui clique dans la page comme la personne : le geste est le sien, la page le fait.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Main {
    Fenetre,
    EcranPartage,
    LigneDeCommande,
}

impl Main {
    /// LA MAIN DU GESTE EN COURS sur ce fil : celle que pose `par_la_main`, la fenetre sinon.
    pub fn du_geste() -> Main {
        MAIN_DU_GESTE.with(|c| c.get())
    }

    fn mots(self) -> &'static str {
        match self {
            Main::Fenetre => "dans la fenêtre",
            Main::EcranPartage => "par l'agent, dans la fenêtre",
            Main::LigneDeCommande => "par l'agent",
        }
    }
}

thread_local! {
    static MAIN_DU_GESTE: std::cell::Cell<Main> = const { std::cell::Cell::new(Main::Fenetre) };
}

/// `f`, SERVI POUR LA MAIN `main` sur ce fil : les gestes qu'il note se disent faits par elle, et ses refus se notent
/// comme ceux qu'elle voit (`filet::RefusANoter::de_la_main`). Un travail qui passe sur un autre fil y repose la main du
/// geste qui l'a lance.
pub fn par_la_main<T>(main: Main, f: impl FnOnce() -> T) -> T {
    struct Rendre(Main);
    impl Drop for Rendre {
        fn drop(&mut self) {
            MAIN_DU_GESTE.with(|c| c.set(self.0));
        }
    }
    let _rendre = Rendre(MAIN_DU_GESTE.with(|c| c.replace(main)));
    f()
}

/// `f`, SERVI POUR LA LIGNE DE COMMANDE (`service::servir_l_entree`, et la fenêtre qui sert une route qu'elle lui passe) :
/// les gestes qu'il note se disent faits par l'agent.
pub fn par_la_ligne_de_commande<T>(f: impl FnOnce() -> T) -> T {
    par_la_main(Main::LigneDeCommande, f)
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
    let par = Main::du_geste();
    let ligne = GesteNote { quand: socle::temps::secondes(), route: route.nom().to_string(), par, fait, phrase };
    if let Err(e) = ajouter(racine, &ligne) {
        compagnie::diagnostic::noter_moteur(socle::forme::PhraseMasquee::mots("Le journal des gestes ne s'écrit pas : ").puis(e.phrase.masquee()));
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

/// Ce que rend le journal : sa phrase, son écran (un tableau des plus récents, et le rang qui déplie les autres), et
/// les lignes qui ne se lisent pas.
#[derive(Debug, Serialize)]
struct JournalDesGestes {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: crate::ecran::EcranRendu<ChargeJournal>,
    illisibles: usize,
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
    let mut rangees = Vec::new();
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
        // Fait, sa phrase ; refusé, ce qu'on voulait faire, et la phrase du refus.
        let (quoi, refus) = match (g.fait, geste) {
            (false, Some(x)) => (x.to_string(), Some(g.phrase)),
            _ => (g.phrase, None),
        };
        rangees.push(RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(quand), Some(g.par.mots().to_string()), Some(quoi), refus, Some(pastille.mots.clone())]).en_etat(&pastille));
    }
    rangees.reverse();
    let n = rangees.len();
    let depuis = match c.depuis {
        Some(d) => format!(" depuis le {}", d.jj_mm_aaaa()),
        None => String::new(),
    };
    // LES PLUS RECENTS D'ABORD, une poignee ; les autres se deplient dessous, lus quand on l'ouvre.
    let d_abord = crate::ecran::MONTRES_D_ABORD.min(n);
    let autres = rangees.split_off(d_abord);
    let (rangees, suite) = match c.autres {
        Some(true) => (autres, None),
        _ if autres.is_empty() => (rangees, None),
        _ => {
            let suite = crate::ecran::RangDeLEcran::les_autres(autres.len(), Route::JournalDesGestes, ChargeJournal { depuis: c.depuis, autres: Some(true) });
            (rangees, Some(suite))
        }
    };
    let phrase = match (n, c.autres) {
        (0, _) => socle::phrase!("Aucun geste{}.", depuis),
        (1, _) => socle::phrase!("1 geste{}.", depuis),
        (n, Some(true)) => socle::phrase!("{} gestes{} : les {} plus anciens.", n, depuis, rangees.len()),
        (n, _) if suite.is_some() => socle::phrase!("{} gestes{} : les {} plus récents.", n, depuis, d_abord),
        (n, _) => socle::phrase!("{} gestes{}.", n, depuis),
    };
    let colonnes = vec![ColonneRendue::discrete("Quand"), ColonneRendue::de_texte("Qui"), ColonneRendue::de_texte("Geste"), ColonneRendue::discrete("Refus"), ColonneRendue::de_l_etat("État")];
    let tableaux = if rangees.is_empty() { Vec::new() } else { vec![TableauRendu::de(colonnes, rangees)] };
    Ok(JournalDesGestes { phrase, ecran: crate::ecran::EcranRendu { tableaux, suite, ..crate::ecran::EcranRendu::vide() }, illisibles })
}
