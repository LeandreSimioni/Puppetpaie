//! UNE FAUTE DU LOGICIEL QUE LA REPONSE D'UNE ROUTE MONTRE (`socle::du_logiciel!`), qu'elle refuse la route ou se dise a sa
//! place dans le resultat (la ligne d'un mois, une rubrique) : la porte qui rend la reponse la note comme un incident, et
//! la personne lit si l'editeur le sait. Seul ce qui se montre se note : un refus mis de cote en chemin n'est pas une
//! faute que la personne a vue, et qui le met de cote le note s'il le doit (`import::ecarts`).

use std::path::Path;

use compagnie::incidents::{Note, Notee, LOGICIEL};
use serde::Serialize;
use socle::echec::{dit_le_logiciel, du_logiciel_suivi_de};

use crate::catalogue::Route;
use crate::enveloppe::Reponse;

/// Ce que l'incident porte : la route, et chaque phrase qu'elle montrait.
#[derive(Serialize)]
struct FauteMontree<'a> {
    route: Route,
    phrases: &'a [String],
}

/// Les fautes que `rendu` montre, chacune une fois.
fn montrees(rendu: &mut Reponse) -> Vec<String> {
    let mut vues: Vec<String> = Vec::new();
    rendu.reprendre_les_textes(&mut |t| {
        if dit_le_logiciel(t) && !vues.iter().any(|v| v == t) {
            vues.push(t.to_string());
        }
        None
    });
    vues
}

/// NOTE LES FAUTES QUE `rendu` MONTRE, la reponse de `route` dans la compagnie `racine`, en un seul incident ; `None` :
/// elle n'en montre pas, ou l'incident ne s'est pas note (le fil le dit). Sans le fil ni les dernieres ecritures : la faute
/// peut venir d'une paie importee, et ses saisies ne partent pas.
pub fn noter(racine: &Path, route: Route, rendu: &mut Reponse, debut_ms: u64) -> Option<Notee> {
    let phrases = montrees(rendu);
    let premiere = phrases.first()?;
    let trace = compagnie::diagnostic::trace_du_refus(racine, premiere, debut_ms);
    let note = Note {
        nature: LOGICIEL,
        ou: route.nom(),
        quoi: "faute montrée",
        resume: premiere,
        detail: FauteMontree { route, phrases: &phrases },
        trace: trace.as_deref(),
        sans_contexte: true,
    };
    match crate::marche(|| compagnie::incidents::noter(racine, &note)) {
        Ok(n) => n,
        Err(e) => {
            compagnie::diagnostic::noter_moteur(&format!("Une faute du logiciel vue dans {} ne se note pas au journal des incidents : {}", route, e.phrase));
            None
        }
    }
}

/// CE QUE LA FABRIQUE A DU CORRIGER POUR QU'UN PDF SORTE (`fabrique_pdf::corrections`) : le document est rendu, et l'editeur
/// l'apprend par un incident silencieux, qui part tout de suite. Se prennent apres chaque route, qu'elle ait rendu ou refuse ;
/// `racine`, sa compagnie : une route qui n'en lit pas ne note rien.
pub(crate) fn noter_les_corrections(racine: Option<&Path>, route: Route) {
    let corrections = fabrique_pdf::corrections::prendre();
    let (Some(premiere), Some(racine)) = (corrections.first(), racine) else { return };
    let resume = format!("Un PDF corrigé pour sortir : {}.", premiere);
    let note = Note {
        nature: LOGICIEL,
        ou: route.nom(),
        quoi: "PDF corrigé",
        resume: &resume,
        detail: FauteMontree { route, phrases: &corrections },
        trace: None,
        sans_contexte: true,
    };
    match crate::marche(|| compagnie::incidents::noter(racine, &note)) {
        Ok(Some(n)) if n.neuve => {
            let racine = racine.to_path_buf();
            crate::en_fond(move || crate::filet::faire_partir_les_incidents(&racine));
        }
        Ok(_) => {}
        Err(e) => compagnie::diagnostic::noter_moteur(&format!("{} Cela ne se note pas au journal des incidents : {}", resume, e.phrase)),
    }
}

/// `rendu`, CHAQUE FAUTE QU'IL MONTRE SUIVIE DE CE QUE L'EDITEUR EN SAIT : il est prevenu quand l'incident s'est note
/// (`note`) dans la compagnie `racine` et que l'envoi y est coche (« Ce qui part chez l'éditeur ») ; sinon, c'est a la
/// personne de le lui dire.
pub fn dire(racine: Option<&Path>, mut rendu: Reponse, note: bool) -> Reponse {
    let part = || racine.is_some_and(|r| matches!(compagnie::incidents::lire_config(r).map(|c| c.envoi_lu()), Ok(Some(true))));
    let mut suite: Option<&'static str> = None;
    rendu.reprendre_les_textes(&mut |t| {
        if !dit_le_logiciel(t) {
            return None;
        }
        let suite = suite.get_or_insert_with(|| match note && part() {
            true => "L'éditeur est prévenu.",
            false => "Dites-le à l'éditeur par « Un problème, une idée ? ».",
        });
        du_logiciel_suivi_de(t, suite)
    });
    rendu
}
