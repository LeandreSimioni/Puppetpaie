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

/// Les fautes que `rendu` montre, chacune une fois ; une loi de la paie fausse a deja son incident, sans montant
/// (`lois_fausses_du_geste`).
fn montrees(rendu: &mut Reponse) -> Vec<String> {
    let mut vues: Vec<String> = Vec::new();
    rendu.reprendre_les_textes(&mut |t| {
        if dit_le_logiciel(t) && !engagement::lois::dit_une_loi_fausse(t) && !vues.iter().any(|v| v == t) {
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

/// `rendu`, CHAQUE FAUTE QU'IL MONTRE SUIVIE DE CE QUE L'EDITEUR EN SAIT : il est prevenu quand l'incident s'est note
/// (`note`, ou une loi de la paie, notee a son calcul) dans la compagnie `racine` et que l'envoi y est coche (« Ce qui part
/// chez l'éditeur ») ; sinon, c'est a la personne de le lui dire.
pub fn dire(racine: Option<&Path>, mut rendu: Reponse, note: bool) -> Reponse {
    let part = std::cell::LazyCell::new(|| racine.is_some_and(|r| matches!(compagnie::incidents::lire_config(r).map(|c| c.envoi_lu()), Ok(Some(true)))));
    rendu.reprendre_les_textes(&mut |t| {
        if !dit_le_logiciel(t) {
            return None;
        }
        let suite = match (note || engagement::lois::dit_une_loi_fausse(t)) && *part {
            true => "L'éditeur est prévenu.",
            false => "Dites-le à l'éditeur par « Un problème, une idée ? ».",
        };
        du_logiciel_suivi_de(t, suite)
    });
    rendu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize)]
    struct Mois {
        phrase: socle::texte::Phrase,
        lignes: Vec<String>,
    }

    impl crate::enveloppe::Dite for Mois {
        fn phrase(&self) -> &socle::texte::Phrase {
            &self.phrase
        }
    }

    /// Une faute dite a sa place, dans une reponse qui ne se refuse pas, est un incident, et la phrase dit si l'editeur le
    /// sait : aucun incident ne s'en notait. Elle ne s'y note qu'une fois, quel que soit le nombre de lignes qui la disent.
    #[test]
    fn une_faute_dite_a_sa_place_est_un_incident() {
        let racine = std::env::temp_dir().join(format!("faute-a-sa-place-{}", std::process::id()));
        std::fs::create_dir_all(racine.join("journal")).unwrap();
        let ligne = socle::du_logiciel!("La carte 3 n'est pas dans son mois.").to_string();
        let rendu = || {
            let m = Mois { phrase: socle::phrase!("Le mois."), lignes: vec![ligne.clone(), "Rien à dire.".into(), ligne.clone()] };
            Reponse::de(Route::Saisie, crate::enveloppe::en_json(m))
        };
        let mut vu = rendu();
        let note = noter(&racine, Route::Saisie, &mut vu, 0).expect("la faute se note");
        assert_eq!(note.ligne.resume, "La carte 3 n'est pas dans son mois.");
        assert_eq!(note.ligne.fois, 1);
        let dite = dire(Some(&racine), vu, true).en_json();
        assert_eq!(dite.matches("vous n'avez rien à corriger. L'éditeur est prévenu.").count(), 2, "{}", dite);
        assert!(dite.contains("\"Rien à dire.\""), "{}", dite);
        let a_dire = dire(Some(&racine), rendu(), false).en_json();
        assert!(a_dire.contains("Dites-le à l'éditeur") && !a_dire.contains("prévenu"), "{}", a_dire);
        std::fs::remove_dir_all(&racine).unwrap();
    }
}
