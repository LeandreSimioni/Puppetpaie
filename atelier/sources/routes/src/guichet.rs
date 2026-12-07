//! LE GUICHET (`AGENTS.md`, « Une marche après l'autre ») : j'écris la lettre, j'en fais la copie, je la donne au
//! guichet ; pendant qu'il fait le reçu, le reste continue ; il me le donne, je l'agrafe à la lettre, qui n'a pas bougé.
//!
//! Une route qui poste rend, de sa marche, un `Pas` : ce qu'elle a fait (`Fait`), ou une lettre (`Lettre`). Poster est
//! la marche qui l'écrit : préparer, écrire la copie de ce qui part, puis rendre la lettre. La porte la confie au
//! transport hors de toute marche (`porter` : il ne reçoit que la lettre, et ne lit rien de la compagnie) ; le reçu
//! s'agrafe dans une petite marche à lui (`agrafer` : la réponse rangée par son numéro, sans rouvrir la compagnie, quoi
//! qu'il arrive) ; ce qui venait après le reçu est une marche de plus (`Apres`), sur la compagnie relue (`Ouverte`) ou,
//! pour une route de l'installation, sur ses options. Un humain qui tape (le mot de passe d'un acte réel) attend de
//! même hors de toute marche (`taper`). Le réseau et l'attente d'un humain refusent d'être appelés sous une marche
//! (`socle::marche::hors_marche`).

use socle::echec::R;

use crate::catalogue::Route;
use crate::enveloppe::{Options, Porte};

/// LA COMPAGNIE QU'UNE MARCHE A OUVERTE pour sa route : ce qu'une route qui poste reçoit à chaque marche.
pub struct Ouverte {
    pub(crate) route: Route,
    pub(crate) ctx: droit::contexte::Contexte,
    pub(crate) options: Options,
}

impl Ouverte {
    /// La porte de la route, sur cette compagnie.
    pub(crate) fn porte(&self) -> Porte<'_> {
        Porte { route: self.route, ctx: &self.ctx, options: &self.options }
    }
}

/// CE QU'UNE MARCHE A DEVANT ELLE : la compagnie que la porte a ouverte pour une route (`Ouverte`), ou celle qu'un geste
/// hors des routes tient déjà (`Contexte` : l'horloge du banc, l'outil de dépôt de l'atelier).
pub trait Lieu: 'static {
    fn ctx(&self) -> &droit::contexte::Contexte;
}

impl Lieu for Ouverte {
    fn ctx(&self) -> &droit::contexte::Contexte {
        &self.ctx
    }
}

impl Lieu for droit::contexte::Contexte {
    fn ctx(&self) -> &droit::contexte::Contexte {
        self
    }
}

/// CE QUI VIENT APRES LE RECU : une marche, sur la compagnie relue (`L` : `Ouverte`) ou les options de l'installation.
pub type Apres<T, L = Ouverte> = Box<dyn FnOnce(&L) -> R<Pas<T, L>>>;

/// UNE LETTRE AU GUICHET : le transport, hors de toute marche, rend ce qui s'agrafe ; l'agrafe, dans sa marche, rend la
/// suite.
pub type Lettre<T, L = Ouverte> = Box<dyn FnOnce() -> Box<dyn FnOnce() -> Apres<T, L>>>;

/// CE QU'UNE MARCHE D'UNE ROUTE REND : ce qu'elle a fait, ou la lettre qui part.
pub enum Pas<T, L = Ouverte> {
    Fait(T),
    Lettre(Lettre<T, L>),
}

impl<T: 'static, L: 'static> Pas<T, L> {
    /// LA LETTRE QUI PART : `porter` hors de toute marche, son reçu agrafé (`agrafer`) dans sa marche. Une lettre que rien
    /// ne transporte (`sur_place` : un organisme joué, qui répond dans le geste) se porte et s'agrafe dans cette marche.
    pub(crate) fn poster<Recu: 'static>(lieu: &L, sur_place: bool, porter: impl FnOnce() -> Recu + 'static, agrafer: impl FnOnce(Recu) -> Apres<T, L> + 'static) -> R<Pas<T, L>> {
        if sur_place {
            return agrafer(porter())(lieu);
        }
        Ok(Pas::Lettre(Box::new(move || {
            let recu = porter();
            Box::new(move || agrafer(recu))
        })))
    }

    /// LE MOT DE PASSE DU LOGICIEL QU'UN HUMAIN TAPE pour `demande` (`demande::mot_de_passe_de_l_acte` : la fenêtre, le
    /// terminal, ou le refus), hors de toute marche, verifie sur le coffre de `racine` ; il ouvre le coffre pour la suite
    /// de la route, qui le reçoit.
    pub(crate) fn taper(racine: std::path::PathBuf, demande: compagnie::demande::DemandeDuMotDePasse, suite: impl FnOnce(&L, R<socle::secret::Secret>) -> R<Pas<T, L>> + 'static) -> Pas<T, L> {
        Pas::Lettre(Box::new(move || {
            let m = compagnie::demande::mot_de_passe_de_l_acte(&racine, &demande);
            Box::new(move || {
                if let Ok(m) = &m {
                    compagnie::coffre::retenir_mot_de_passe_tape(m);
                }
                Box::new(move |l: &L| suite(l, m))
            })
        }))
    }

    /// CE QUE LA ROUTE A FAIT, mis en forme par `f`, quand elle l'a fait (après son reçu s'il y a une lettre).
    pub(crate) fn map<U: 'static>(self, f: impl FnOnce(T) -> U + 'static) -> Pas<U, L> {
        match self {
            Pas::Fait(t) => Pas::Fait(f(t)),
            Pas::Lettre(l) => Pas::Lettre(Box::new(move || {
                let agrafer = l();
                Box::new(move || {
                    let apres = agrafer();
                    Box::new(move |l: &L| Ok(apres(l)?.map(f)))
                })
            })),
        }
    }

    /// CE QUE LA ROUTE A FAIT, sans lettre : un geste qui ne poste rien (un organisme joué, l'horloge du banc). Une
    /// lettre ici est un défaut du logiciel.
    pub(crate) fn fait(self) -> R<T> {
        match self {
            Pas::Fait(t) => Ok(t),
            Pas::Lettre(_) => Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, "Défaut du logiciel : une lettre part d'un geste qui n'en poste aucune.")),
        }
    }

    /// LE GESTE D'UN OUTIL QUI NE TIENT AUCUNE MARCHE (l'outil de dépôt de l'atelier) : chaque lettre portée, son reçu
    /// agrafé, puis la suite, sur `lieu`, jusqu'à ce que le geste soit fait.
    pub fn jusqu_au_bout(self, lieu: &L) -> R<T> {
        let mut pas = self;
        loop {
            match pas {
                Pas::Fait(t) => return Ok(t),
                Pas::Lettre(l) => {
                    let agrafer = l();
                    pas = agrafer()(lieu)?;
                }
            }
        }
    }
}

/// ENSUITE `f`, sur ce qu'un geste a fait ou sur son refus : dans cette marche s'il est fait, sinon après son reçu.
pub(crate) fn ensuite<T: 'static, U: 'static, L: 'static>(lieu: &L, r: R<Pas<T, L>>, f: impl FnOnce(&L, R<T>) -> R<Pas<U, L>> + 'static) -> R<Pas<U, L>> {
    match r {
        Err(e) => f(lieu, Err(e)),
        Ok(Pas::Fait(t)) => f(lieu, Ok(t)),
        Ok(Pas::Lettre(l)) => Ok(Pas::Lettre(Box::new(move || {
            let agrafer = l();
            Box::new(move || {
                let apres = agrafer();
                Box::new(move |l: &L| ensuite(l, apres(l), f))
            })
        }))),
    }
}

/// CE QUE LA PORTE SERT D'UNE MARCHE (`servir`) : la réponse faite, ou la lettre qui part, d'une route de la compagnie ou
/// de l'installation.
pub(crate) enum PasDeLaPorte {
    Fait(crate::enveloppe::Rendu),
    Compagnie(Lettre<crate::enveloppe::Rendu>),
    Installation(Lettre<crate::enveloppe::Rendu, Options>),
}

/// CE QUE LA PORTE SERT APRES UN RECU : la suite d'une route de la compagnie, ou de l'installation.
pub(crate) enum SuiteDeLaPorte {
    Compagnie(Apres<crate::enveloppe::Rendu>),
    Installation(Apres<crate::enveloppe::Rendu, Options>),
}

impl PasDeLaPorte {
    pub(crate) fn de_la_compagnie(p: Pas<crate::enveloppe::Rendu>) -> PasDeLaPorte {
        match p {
            Pas::Fait(r) => PasDeLaPorte::Fait(r),
            Pas::Lettre(l) => PasDeLaPorte::Compagnie(l),
        }
    }

    pub(crate) fn de_l_installation(p: Pas<crate::enveloppe::Rendu, Options>) -> PasDeLaPorte {
        match p {
            Pas::Fait(r) => PasDeLaPorte::Fait(r),
            Pas::Lettre(l) => PasDeLaPorte::Installation(l),
        }
    }
}

/// LA LETTRE PORTEE, HORS DE TOUTE MARCHE, puis son reçu agrafé dans la sienne (`marche`) : la suite que la porte sert.
pub(crate) fn porter_et_agrafer(p: PasDeLaPorte) -> Option<SuiteDeLaPorte> {
    match p {
        PasDeLaPorte::Fait(_) => None,
        PasDeLaPorte::Compagnie(l) => {
            let agrafer = l();
            Some(SuiteDeLaPorte::Compagnie(crate::marche(agrafer)))
        }
        PasDeLaPorte::Installation(l) => {
            let agrafer = l();
            Some(SuiteDeLaPorte::Installation(crate::marche(agrafer)))
        }
    }
}
