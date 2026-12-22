//! LE GUICHET (`AGENTS.md`, « Une marche après l'autre ») : j'écris la lettre, j'en fais la copie, je la donne au
//! guichet ; pendant qu'il fait le reçu, le reste continue ; il me le donne, je l'agrafe à la lettre, qui n'a pas bougé.
//!
//! LE GUICHET N'EST QUE POUR LE MONDE, où l'organisme répond quand il peut. Dans une compagnie fictive, l'organisme est
//! joué par le logiciel et répond aussitôt : le dépôt se fait entier dans la marche où il est demandé, sans guichet
//! (`depot_acte::deposer`, `au_guichet`).
//!
//! Une route de la compagnie qui va à un organisme (poster : `deposer`, `demander-taux` ; aller chercher ses retours :
//! `ouverture`, `suivre-depot`, `bilan-repetition`, `arret-signaler`, `fin-contrat-signaler`) ne se sert pas dans une
//! marche de la porte : elle prend les siennes, une à une, par l'escalier que la porte lui donne (`Escalier::marche` : la
//! compagnie ouverte, puis fermée). Entre deux marches, rien ne la tient : le transport porte la lettre ou rapporte les retours
//! (`envois::releve_retours::ALaBoite::aller`), un humain tape le mot de passe d'un acte réel (`taper`).
//!
//! UNE MARCHE NE DECIDE QUE SUR CE QU'ELLE A LU : ce qu'une marche décide et que les marches d'après finissent se marque
//! dans cette même marche, en mémoire (`Marque`) ; la marche d'un autre geste qui le lit attend, hors de toute marche, que
//! la marque tombe (`attendre`), puis relit : la même lettre (la même déclaration de la même compagnie,
//! `DeclarationAuGuichet`) attend son reçu, elle est au guichet (`AuGuichet`) tant qu'il n'est pas agrafé. La demande
//! de taux d'un salarié se marque aussi (`EnCours`) ; une autre pour lui ne l'attend pas, elle ne s'écrit pas.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

use compagnie::preuve::Preuve;
use droit::contexte::Contexte;
use droit::fiche::Nic;
use droit::nature_declaration::NatureDeLaDeclaration;
use socle::echec::{Echec, R};
use socle::memoire::{repris, tenu};
use socle::mode::Mode;
use socle::mois::{Mois, MoisOuJour};

use crate::enveloppe::Options;

/// L'ESCALIER D'UNE ROUTE QUI VA A UN ORGANISME : chaque marche prend la compagnie (ouverte et fermée pour elle, ou celle que
/// l'appelant tient) et fait ce qu'on lui donne.
pub enum Escalier<'a> {
    /// La compagnie de la route, rouverte à chaque marche (`contexte_de_la_route`), au mois que sa charge porte.
    Route { options: &'a Options, mois: Option<Mois> },
    /// La compagnie que l'appelant tient déjà : chaque marche la reprend telle qu'il la tient. Celle de l'outil de dépôt
    /// de l'atelier, hors de toute marche ; celle d'un dépôt joué, dans la marche où il est demandé (`depot_acte::deposer`,
    /// l'horloge d'une compagnie fictive).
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
            Escalier::Route { options, mois } => {
                // Ce que la compagnie porte se lit une fois par marche (`disque::forme::geste`) : chacune la relit. Les
                // compteurs, eux, mesurent la route entière (`socle::compteurs::geste_entier`, `servir_la_route`).
                let _geste = disque::forme::geste();
                match crate::ouvrir(options, *mois) {
                    Ok(ctx) => f(Ok(&ctx)),
                    Err(e) => f(Err(e)),
                }
            }
            Escalier::Tenue(ctx) => f(Ok(ctx)),
        })
    }

    /// LA RELEVE EN DEUX TEMPS, la seule forme d'un geste qui va chercher la reponse d'un organisme : une marche dit ce
    /// qu'il y a a chercher (`avant_la_boite`), ou finit ; l'aller se fait hors de toute marche ; la marche suivante range
    /// ce qui est rapporte, puis finit (`ApresLaBoite::finir`).
    pub(crate) fn par_la_boite<P, A: AChercher, T>(&self, chercher: impl FnOnce(&Contexte) -> R<(P, Option<A>)>, finir: impl FnOnce(&Contexte, P, Option<A::Range>) -> R<T>) -> R<T> {
        self.puis_la_boite(self.marche(|ctx| avant_la_boite(ctx, chercher, finir))?, |e, _| Err(e))
    }

    /// CE QUI SUIT UNE PREMIERE MARCHE (`avant_la_boite`) : ce qu'elle a fini, ou l'aller et la marche qui range et finit
    /// (`ApresLaBoite::finir`) ; une compagnie qui ne s'y rouvre pas, `sans`.
    pub(crate) fn puis_la_boite<P, A: AChercher, T, F: FnOnce(&Contexte, P, Option<A::Range>) -> R<T>>(&self, premiere: ControlFlow<T, ApresLaBoite<P, A, F>>, sans: impl FnOnce(Echec, P) -> R<T>) -> R<T> {
        match premiere {
            ControlFlow::Break(fait) => Ok(fait),
            ControlFlow::Continue(apres) => apres.finir(self, sans),
        }
    }
}

/// CE QU'ON VA CHERCHER A LA BOITE D'UN ORGANISME (`Escalier::par_la_boite`) : l'aller, hors de toute marche, ne fait que
/// lire ; le rangement de ce qu'il rapporte se fait dans la marche suivante, sur ce qu'elle lit elle-meme.
///
/// La relève en deux temps, la seule forme d'un geste qui va chercher la réponse d'un organisme : ce qu'on va chercher
/// (l'aller, hors de toute marche, et le rangement de ce qu'il rapporte, dans la marche suivante, qui fait ses suites)
/// ; ce qui reste à faire après la première marche (ce qu'elle a lu, ce qu'il y a à chercher, ce qui finit, ou ce qui
/// se fait sans la compagnie si elle ne se rouvre pas).
pub(crate) trait AChercher {
    type Rapporte;
    type Range;
    fn aller(self) -> Self::Rapporte;
    fn ranger(ctx: &Contexte, rapporte: Self::Rapporte) -> Self::Range;
}

/// LA PREMIERE MARCHE de la releve en deux temps, dans celle de `ctx` : `chercher` lit ce qui passe a la suivante (`P`)
/// et ce qu'il y a a chercher ; rien : `finir` se fait ici ; sinon, ce qui reste a faire (`ApresLaBoite`).
pub(crate) fn avant_la_boite<P, A: AChercher, T, F: FnOnce(&Contexte, P, Option<A::Range>) -> R<T>>(ctx: &Contexte, chercher: impl FnOnce(&Contexte) -> R<(P, Option<A>)>, finir: F) -> R<ControlFlow<T, ApresLaBoite<P, A, F>>> {
    match chercher(ctx)? {
        (lu, None) => finir(ctx, lu, None).map(ControlFlow::Break),
        (lu, Some(a_chercher)) => Ok(ControlFlow::Continue(ApresLaBoite { lu, a_chercher, finir })),
    }
}

/// CE QUI RESTE A FAIRE APRES LA PREMIERE MARCHE (`avant_la_boite`, ou la marche qui poste l'essai d'une mensuelle) : ce
/// qu'elle a lu, ce qu'il y a a chercher, ce qui finit.
pub(crate) struct ApresLaBoite<P, A, F> { pub(crate) lu: P, pub(crate) a_chercher: A, pub(crate) finir: F }

impl<P, A: AChercher, F> ApresLaBoite<P, A, F> {
    /// L'aller, hors de toute marche, puis la marche de l'escalier qui range ce qui est rapporte et finit ; une compagnie
    /// qui ne s'y rouvre pas ne range rien : `sans`, sur ce qui l'en a empechee (`Escalier::marche_apres`).
    pub(crate) fn finir<T>(self, escalier: &Escalier, sans: impl FnOnce(Echec, P) -> R<T>) -> R<T> where F: FnOnce(&Contexte, P, Option<A::Range>) -> R<T> {
        let rapporte = self.a_chercher.aller();
        escalier.marche_apres(|ctx| match ctx {
            Ok(ctx) => (self.finir)(ctx, self.lu, Some(A::ranger(ctx, rapporte))),
            Err(e) => sans(e, self.lu),
        })
    }
}

/// LE MOT DE PASSE DU LOGICIEL QU'UN HUMAIN TAPE pour `demande` (`demande::mot_de_passe_de_l_acte` : la fenêtre, le
/// terminal, ou le refus), hors de toute marche, vérifié sur le coffre de `racine` ; il ouvre le coffre pour la suite de
/// la route, et prouve l'acte.
pub(crate) fn taper(racine: &Path, demande: &compagnie::demande::DemandeDuMotDePasse) -> R<Preuve> {
    // Un fil qui tient la marche ne fait pas attendre un humain : tout le processus attendrait avec lui.
    if socle::marche::ici() {
        return Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::du_logiciel!("Un mot de passe se demande dans une marche déjà tenue. Rien n'est parti.")));
    }
    let m = compagnie::demande::mot_de_passe_de_l_acte(racine, demande).map_err(|e| e.reclasser(socle::echec::Classe::PreuveInsuffisante))?;
    compagnie::coffre::retenir_mot_de_passe_tape(&m);
    Ok(Preuve::du_mot_de_passe(Some(m)))
}

// ------------------------------------------------------------------ les marques

/// CE QU'UNE MARCHE MARQUE (`Marque`) : ce qui dit si deux marques sont la même chose, et le registre des marques posées
/// dans ce processus, propre à chaque sorte.
pub(crate) trait Marquable: Clone + PartialEq + Sized + 'static {
    /// Le registre des marques de cette sorte.
    fn registre() -> &'static Registre<Self>;
    /// `self` et `autre` sont-ils la même chose ?
    fn meme(&self, autre: &Self) -> bool {
        self == autre
    }
}

/// LES MARQUES D'UNE SORTE posées dans ce processus, et ce qui réveille qui les attend. Rien ne s'en écrit.
pub(crate) struct Registre<K> {
    posees: Mutex<Vec<K>>,
    tombee: Condvar,
}

impl<K> Registre<K> {
    const fn nouveau() -> Registre<K> {
        Registre { posees: Mutex::new(Vec::new()), tombee: Condvar::new() }
    }
}

/// UNE MARQUE POSEE par une marche sur ce qu'elle a décidé, et que les marches d'après finissent : elle tombe avec son
/// garde, quoi qu'il soit arrivé.
///
/// Marque qu'une marche pose sur ce qu'elle décide et que les marches d'après finissent : en mémoire, tombée avec son
/// garde ; une autre marche qui la trouve attend hors de toute marche, puis relit) ; ce qui se marque (ce qui dit si
/// deux marques sont la même chose, son registre) ; le registre d'une sorte de marques ; ce qui se fait en plusieurs
/// marches une fois à la fois par compagnie (la demande de taux d'un salarié, écrite et pas encore conclue.
pub(crate) struct Marque<K: Marquable>(K);

impl<K: Marquable> Marque<K> {
    /// La marque de `k`, posée ; rendu tel quel (`Err`) si la même est déjà posée. Se prend dans la marche qui décide :
    /// deux marches ne la prennent pas ensemble.
    pub(crate) fn prendre(k: K) -> Result<Marque<K>, K> {
        let mut posees = tenu(&K::registre().posees);
        if posees.iter().any(|c| c.meme(&k)) {
            return Err(k);
        }
        posees.push(k.clone());
        Ok(Marque(k))
    }
}

impl<K: Marquable> Drop for Marque<K> {
    fn drop(&mut self) {
        let registre = K::registre();
        let mut posees = tenu(&registre.posees);
        if let Some(i) = posees.iter().position(|c| *c == self.0) {
            posees.remove(i);
        }
        registre.tombee.notify_all();
    }
}

/// ATTENDRE, hors de toute marche, qu'aucune marque de la même chose que `k` ne reste posée. Un fil qui tient la marche
/// n'attend pas : il attendrait, en la tenant, ce qui ne finit que dans une marche (un reçu s'agrafe dans la sienne).
pub(crate) fn attendre<K: Marquable>(k: &K) -> R<()> {
    if socle::marche::ici() {
        return Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::du_logiciel!("Une marque s'attend dans une marche déjà tenue. Rien n'est parti.")));
    }
    let registre = K::registre();
    let mut posees = tenu(&registre.posees);
    while posees.iter().any(|c| c.meme(k)) {
        posees = repris(registre.tombee.wait(posees));
    }
    Ok(())
}

/// La compagnie de `racine`, telle que deux marques la comparent : son dossier absolu, liens résolus.
fn la_compagnie(racine: &Path) -> R<PathBuf> {
    compagnie::installation::absolu(racine)
}

// ------------------------------------------------------------------ le guichet

/// CE QU'UNE LETTRE AU GUICHET DECLARE, et pour quelle compagnie, qui dit si deux lettres sont la même, quel que soit leur
/// fichier : une DSN par sa nature, ce qu'elle déclare (le mois d'une mensuelle, l'événement d'un signalement) et son
/// établissement, tels que sa trace les dit (`depot_acte::trace_a_deposer`) ; une DPAE par ses embauches (le salarié et
/// son contrat) : deux DPAE qui déclarent une même embauche sont la même lettre. DEUX SIGNALEMENTS REELS D'UNE MEME
/// COMPAGNIE sont aussi la même lettre : le second prend l'ordre que le premier laisse au journal à son reçu (cahier
/// technique DSN, p. 136 et 14 ; `depot_acte::poster_dsn`), et non le même.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DeclarationAuGuichet {
    Dsn { compagnie: PathBuf, nature: NatureDeLaDeclaration, declare: MoisOuJour, etablissement: Nic, signalement_reel: bool },
    Dpae { compagnie: PathBuf, embauches: Vec<envois::etats::Paire> },
}

impl DeclarationAuGuichet {
    /// La DSN que sa trace décrit, déposée dans `mode`, de la compagnie de `racine`.
    pub(crate) fn dsn(racine: &Path, trace: &declarations::dsn_ecrite::TraceDeLaDsn, mode: Mode) -> R<DeclarationAuGuichet> {
        Ok(DeclarationAuGuichet::Dsn {
            compagnie: la_compagnie(racine)?,
            nature: trace.nature,
            declare: trace.declare,
            etablissement: trace.etablissement.clone(),
            signalement_reel: mode == Mode::Reel && trace.est_signalement(),
        })
    }

    /// La DPAE de ces embauches, de la compagnie de `racine`.
    pub(crate) fn dpae(racine: &Path, embauches: Vec<envois::etats::Paire>) -> R<DeclarationAuGuichet> {
        Ok(DeclarationAuGuichet::Dpae { compagnie: la_compagnie(racine)?, embauches })
    }
}

impl Marquable for DeclarationAuGuichet {
    fn registre() -> &'static Registre<Self> {
        static AU_GUICHET: Registre<DeclarationAuGuichet> = Registre::nouveau();
        &AU_GUICHET
    }

    fn meme(&self, autre: &DeclarationAuGuichet) -> bool {
        use DeclarationAuGuichet::{Dpae, Dsn};
        match (self, autre) {
            (Dpae { compagnie: c, embauches: a }, Dpae { compagnie: d, embauches: b }) => c == d && a.iter().any(|x| b.contains(x)),
            (Dsn { compagnie: c, signalement_reel: true, .. }, Dsn { compagnie: d, signalement_reel: true, .. }) => c == d,
            (Dsn { compagnie: c, nature: n, declare: m, etablissement: e, .. }, Dsn { compagnie: d, nature: o, declare: p, etablissement: f, .. }) => c == d && n == o && m == p && e == f,
            (Dsn { .. }, Dpae { .. }) | (Dpae { .. }, Dsn { .. }) => false,
        }
    }
}

/// UNE LETTRE AU GUICHET : elle est postée, son reçu pas encore agrafé. Ce qui posterait la même déclaration attend son
/// reçu (`attendre`), puis sa marche se refait : une DSN y relit le journal, où le reçu agrafé est écrit, et juge sur lui
/// (la DSN réelle du mois déjà partie, l'ordre d'un signalement) ; une DPAE ne se refuse pas pour une embauche déjà
/// déclarée (`depot_acte::poster_dpae`). Elle quitte le guichet quand elle tombe, son reçu agrafé, quoi qu'il soit arrivé.
///
/// Lettre au guichet : au monde seulement : une lettre jouée n'y va pas) : postée, son reçu pas encore agrafé (une
/// marque) ; ce qui posterait la même déclaration attend son reçu, puis relit le journal ; ce qu'elle déclare et pour
/// quelle compagnie, qui dit si deux lettres sont la même quel que soit leur fichier (une DSN : sa nature, son mois ou
/// son événement, son établissement ; deux signalements réels de la compagnie, quels qu'ils soient ; une DPAE : ses
/// embauches, le salarié et son contrat.
pub(crate) type AuGuichet = Marque<DeclarationAuGuichet>;

/// LA LETTRE DE `declaration` QUE `porte` PORTE, AU GUICHET : au monde, elle y prend sa place (`Some`), ou rend la
/// déclaration dont une lettre attend encore son reçu (`Err`) ; jouée par le simulateur, elle n'y va pas (`None`) :
/// l'organisme joué répond dans la marche où le dépôt est demandé, et le dépôt s'y finit (`depot_acte::deposer`).
pub(crate) fn au_guichet(porte: &envois::branchement::Porte, declaration: DeclarationAuGuichet) -> Result<Option<AuGuichet>, DeclarationAuGuichet> {
    if porte.joue() {
        return Ok(None);
    }
    AuGuichet::prendre(declaration).map(Some)
}

// ------------------------------------------------------------------ ce qui se fait en plusieurs marches

/// CE QUI SE FAIT EN PLUSIEURS MARCHES et se marque : la demande de taux d'un salarié, écrite et pas encore conclue
/// (`depot_acte::preparer_les_demandes`) ; la marche qui en écrirait une autre pour lui la voit, et ne l'écrit pas.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum EnCours {
    DemandeDeTaux(PathBuf, droit::contexte::IdSalarie),
}

impl EnCours {
    /// La demande de taux de `salarie`, dans la compagnie de `racine`.
    pub(crate) fn demande_de_taux(racine: &Path, salarie: &droit::contexte::IdSalarie) -> R<EnCours> {
        Ok(EnCours::DemandeDeTaux(la_compagnie(racine)?, salarie.clone()))
    }
}

impl Marquable for EnCours {
    fn registre() -> &'static Registre<Self> {
        static EN_COURS: Registre<EnCours> = Registre::nouveau();
        &EN_COURS
    }
}
