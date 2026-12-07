//! LE GUICHET (`AGENTS.md`, « Une marche après l'autre ») : j'écris la lettre, j'en fais la copie, je la donne au
//! guichet ; pendant qu'il fait le reçu, le reste continue ; il me le donne, je l'agrafe à la lettre, qui n'a pas bougé.
//!
//! Une route qui poste (`deposer`, `demander-taux`) ne se sert pas dans une marche de la porte : elle prend les siennes,
//! une à une, par l'escalier que la porte lui donne (`Escalier::marche` : la compagnie ouverte, puis fermée). Entre deux
//! marches, rien ne la tient : le transport porte la lettre, un humain tape le mot de passe d'un acte réel (`taper`).
//! Seul ce qui touche la même lettre attend son reçu : la copie est au guichet (`AuGuichet`) tant qu'il n'est pas agrafé.

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

use compagnie::preuve::Preuve;
use droit::contexte::Contexte;
use socle::echec::R;
use socle::memoire::{repris, tenu};
use socle::mois::Mois;

use crate::catalogue::Route;
use crate::enveloppe::Options;

/// L'ESCALIER D'UNE ROUTE QUI POSTE : chaque marche ouvre la compagnie, fait ce qu'on lui donne, et la ferme.
pub enum Escalier<'a> {
    /// La compagnie de la route, rouverte à chaque marche (`contexte_de_la_route`), au mois que sa charge porte.
    Route { options: &'a Options, route: Route, mois: Option<Mois> },
    /// La compagnie qu'un outil tient déjà (l'horloge du banc, l'outil de dépôt de l'atelier) : chaque marche la reprend
    /// telle qu'il la tient.
    Tenue(&'a Contexte),
}

impl Escalier<'_> {
    /// `f` EN UNE MARCHE, sur la compagnie ouverte : ce qu'il rend ; une compagnie qui ne s'ouvre pas, son refus.
    pub fn marche<T>(&self, f: impl FnOnce(&Contexte) -> R<T>) -> R<T> {
        self.marche_apres(|ctx| f(ctx?))
    }

    /// `f` EN UNE MARCHE, sur la compagnie ouverte, ou sur ce qui l'a empêchée de s'ouvrir : la marche d'après une lettre
    /// partie, qui ne perd pas ce qui est parti quand la compagnie ne se rouvre plus.
    pub fn marche_apres<T>(&self, f: impl FnOnce(R<&Contexte>) -> T) -> T {
        crate::marche(|| match self {
            Escalier::Route { options, route, mois } => {
                // Ce que la compagnie porte se lit une fois par marche (`socle::forme::geste`) : chacune la relit.
                let _geste = socle::forme::geste();
                match crate::ouvrir(options, *route, *mois) {
                    Ok(ctx) => f(Ok(&ctx)),
                    Err(e) => f(Err(e)),
                }
            }
            Escalier::Tenue(ctx) => f(Ok(ctx)),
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

/// LES COPIES AU GUICHET dans ce processus (`AuGuichet`), par leur chemin absolu. Rien ne s'en écrit.
static AU_GUICHET: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
/// Une copie a quitté le guichet.
static RECU: Condvar = Condvar::new();

/// UNE COPIE AU GUICHET : sa lettre est postée, son reçu pas encore agrafé. Ce qui posterait la même copie attend son
/// reçu (`attendre_le_recu`), puis se juge sur le journal. Elle quitte le guichet quand elle tombe, son reçu agrafé, quoi
/// qu'il soit arrivé.
pub(crate) struct AuGuichet(PathBuf);

impl AuGuichet {
    /// La copie `copie` (un chemin absolu) au guichet ; `None` : une lettre de cette copie y attend déjà son reçu. Se
    /// prend dans la marche qui poste : deux marches ne la prennent pas ensemble.
    pub(crate) fn prendre(copie: &Path) -> Option<AuGuichet> {
        let mut au = tenu(&AU_GUICHET);
        if au.iter().any(|c| c == copie) {
            return None;
        }
        au.push(copie.to_path_buf());
        Some(AuGuichet(copie.to_path_buf()))
    }
}

impl Drop for AuGuichet {
    fn drop(&mut self) {
        tenu(&AU_GUICHET).retain(|c| *c != self.0);
        RECU.notify_all();
    }
}

/// ATTENDRE LE RECU de la copie `copie`, hors de toute marche : qu'elle quitte le guichet.
pub(crate) fn attendre_le_recu(copie: &Path) {
    let mut au = tenu(&AU_GUICHET);
    while au.iter().any(|c| c == copie) {
        au = repris(RECU.wait(au));
    }
}
