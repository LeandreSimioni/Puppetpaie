//! LE GUICHET (`AGENTS.md`, « Une marche après l'autre ») : j'écris la lettre, j'en fais la copie, je la donne au
//! guichet ; pendant qu'il fait le reçu, le reste continue ; il me le donne, je l'agrafe à la lettre, qui n'a pas bougé.
//!
//! Une route qui poste (`deposer`, `demander-taux`) ne se sert pas dans une marche de la porte : elle prend les siennes,
//! une à une, par l'escalier que la porte lui donne (`Escalier::marche` : la compagnie ouverte, puis fermée). Entre deux
//! marches, rien ne la tient : le transport porte la lettre, un humain tape le mot de passe d'un acte réel (`taper`).

use std::path::Path;

use compagnie::preuve::Preuve;
use droit::contexte::Contexte;
use socle::echec::R;
use socle::mois::Mois;

use crate::catalogue::Route;
use crate::enveloppe::Options;

/// L'ESCALIER D'UNE ROUTE QUI POSTE : chaque marche ouvre la compagnie, fait ce qu'on lui donne, et la ferme.
pub enum Escalier<'a> {
    /// La compagnie de la route, rouverte à chaque marche (`contexte_de_la_route`), au mois que sa charge porte.
    Route { options: &'a Options, route: Route, mois: Option<Mois> },
    /// La compagnie qu'un outil tient déjà (l'horloge du banc, l'outil de dépôt de l'atelier) : chaque marche la reprend.
    Tenue(&'a Contexte),
}

impl Escalier<'_> {
    /// `f` EN UNE MARCHE, sur la compagnie ouverte : ce qu'il rend.
    pub fn marche<T>(&self, f: impl FnOnce(&Contexte) -> R<T>) -> R<T> {
        crate::marche(|| match self {
            Escalier::Route { options, route, mois } => {
                // Ce que la compagnie porte se lit une fois par marche (`socle::forme::geste`) : chacune la relit.
                let _geste = socle::forme::geste();
                f(&crate::ouvrir(options, *route, *mois)?)
            }
            Escalier::Tenue(ctx) => f(ctx),
        })
    }
}

/// LE MOT DE PASSE DU LOGICIEL QU'UN HUMAIN TAPE pour `demande` (`demande::mot_de_passe_de_l_acte` : la fenêtre, le
/// terminal, ou le refus), hors de toute marche, vérifié sur le coffre de `racine` ; il ouvre le coffre pour la suite de
/// la route, et prouve l'acte.
pub(crate) fn taper(racine: &Path, demande: &compagnie::demande::DemandeDuMotDePasse) -> R<Preuve> {
    let m = compagnie::demande::mot_de_passe_de_l_acte(racine, demande).map_err(|e| e.reclasser(socle::echec::Classe::PreuveInsuffisante))?;
    compagnie::coffre::retenir_mot_de_passe_tape(&m);
    Ok(Preuve::du_mot_de_passe(Some(m)))
}
