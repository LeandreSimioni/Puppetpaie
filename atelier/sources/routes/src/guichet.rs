//! LE GUICHET (`AGENTS.md`, « Une marche après l'autre ») : j'écris la lettre, j'en fais la copie, je la donne au
//! guichet ; pendant qu'il fait le reçu, le reste continue ; il me le donne, je l'agrafe à la lettre, qui n'a pas bougé.
//!
//! Une route qui poste (`deposer`, `demander-taux`, `ouverture`, `horloge-rattraper`, `administrateur-deposer`) ne se sert
//! pas dans une marche de la porte : elle prend les siennes, une à une, par l'escalier que la porte lui donne
//! (`Escalier::marche` : la compagnie ouverte, puis fermée) ; l'horloge, par le sien (`Escalier::Horloge`). Entre deux
//! marches, rien ne la tient : le transport porte la lettre, un humain tape le mot de passe d'un acte réel (`taper`).
//! Seul ce qui touche la même lettre (la même déclaration, `DeclarationAuGuichet`) attend son reçu : elle est au guichet
//! (`AuGuichet`) tant qu'il n'est pas agrafé.

use std::path::Path;
use std::sync::{Condvar, Mutex};

use compagnie::preuve::Preuve;
use droit::contexte::Contexte;
use droit::fiche::Nic;
use droit::nature_declaration::NatureDeLaDeclaration;
use socle::echec::R;
use socle::memoire::{repris, tenu};
use socle::mois::{Mois, MoisOuJour};

use crate::catalogue::Route;
use crate::enveloppe::Options;
use crate::horloge::HorlogeFictive;

/// L'ESCALIER D'UNE ROUTE QUI POSTE : chaque marche ouvre la compagnie, fait ce qu'on lui donne, et la ferme.
pub enum Escalier<'a> {
    /// La compagnie de la route, rouverte à chaque marche (`contexte_de_la_route`), au mois que sa charge porte.
    Route { options: &'a Options, route: Route, mois: Option<Mois> },
    /// La compagnie fictive que l'horloge joue, rouverte à chaque marche au jour qu'elle joue (`HorlogeFictive::contexte`).
    Horloge(&'a HorlogeFictive<'a>),
    /// La compagnie que l'outil de dépôt de l'atelier tient déjà, hors de toute marche : chaque marche la reprend telle
    /// qu'il la tient.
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
            Escalier::Horloge(horloge) => {
                let _geste = socle::forme::geste();
                match horloge.contexte() {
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

/// CE QU'UNE LETTRE AU GUICHET DECLARE, qui dit si deux lettres sont la même, quel que soit leur fichier : une DSN par sa
/// nature, ce qu'elle déclare (le mois d'une mensuelle, l'événement d'un signalement) et son établissement, tels que sa
/// trace les dit (`depot_acte::trace_a_deposer`) ; une DPAE par ses embauches (le salarié et son contrat) : deux DPAE qui
/// déclarent une même embauche sont la même lettre.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DeclarationAuGuichet {
    Dsn { nature: NatureDeLaDeclaration, declare: MoisOuJour, etablissement: Nic },
    Dpae(Vec<envois::etats::Paire>),
}

impl DeclarationAuGuichet {
    /// `self` et `autre` sont-elles la même lettre ?
    fn meme(&self, autre: &DeclarationAuGuichet) -> bool {
        match (self, autre) {
            (DeclarationAuGuichet::Dpae(a), DeclarationAuGuichet::Dpae(b)) => a.iter().any(|x| b.contains(x)),
            (a, b) => a == b,
        }
    }
}

/// LES LETTRES AU GUICHET dans ce processus (`AuGuichet`), par ce qu'elles déclarent. Rien ne s'en écrit.
static AU_GUICHET: Mutex<Vec<DeclarationAuGuichet>> = Mutex::new(Vec::new());
/// Une lettre a quitté le guichet.
static RECU: Condvar = Condvar::new();

/// UNE LETTRE AU GUICHET : elle est postée, son reçu pas encore agrafé. Ce qui posterait la même déclaration attend son
/// reçu (`attendre_le_recu`), puis se juge sur le journal. Elle quitte le guichet quand elle tombe, son reçu agrafé, quoi
/// qu'il soit arrivé.
pub(crate) struct AuGuichet(DeclarationAuGuichet);

impl AuGuichet {
    /// La lettre qui déclare `declaration`, au guichet ; rendue telle quelle (`Err`) si une lettre de la même déclaration y
    /// attend déjà son reçu. Se prend dans la marche qui poste : deux marches ne la prennent pas ensemble.
    pub(crate) fn prendre(declaration: DeclarationAuGuichet) -> Result<AuGuichet, DeclarationAuGuichet> {
        let mut au = tenu(&AU_GUICHET);
        if au.iter().any(|c| c.meme(&declaration)) {
            return Err(declaration);
        }
        au.push(declaration.clone());
        Ok(AuGuichet(declaration))
    }
}

impl Drop for AuGuichet {
    fn drop(&mut self) {
        let mut au = tenu(&AU_GUICHET);
        if let Some(i) = au.iter().position(|c| *c == self.0) {
            au.remove(i);
        }
        RECU.notify_all();
    }
}

/// ATTENDRE LE RECU de la lettre qui déclare `declaration`, hors de toute marche : qu'aucune lettre de la même
/// déclaration ne reste au guichet.
pub(crate) fn attendre_le_recu(declaration: &DeclarationAuGuichet) {
    let mut au = tenu(&AU_GUICHET);
    while au.iter().any(|c| c.meme(declaration)) {
        au = repris(RECU.wait(au));
    }
}
