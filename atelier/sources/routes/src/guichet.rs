//! LE GUICHET (`AGENTS.md`, « Une marche après l'autre ») : j'écris la lettre, j'en fais la copie, je la donne au
//! guichet ; pendant qu'il fait le reçu, le reste continue ; il me le donne, je l'agrafe à la lettre, qui n'a pas bougé.
//!
//! Une route de la compagnie qui poste (`deposer`, `demander-taux`, `ouverture`, `horloge-rattraper`) ne se sert pas dans
//! une marche de la porte : elle prend les siennes, une à une, par l'escalier que la porte lui donne (`Escalier::marche` :
//! la compagnie ouverte, puis fermée) ; l'horloge, par le sien (`Escalier::Horloge`). Le dépôt groupé de l'administrateur
//! (`administrateur-deposer`) se sert hors de toute marche, en prend une pour chaque lecture, et dépose par la route
//! `deposer` de chaque compagnie. Entre deux marches, rien ne la tient : le transport porte la lettre, un humain tape le
//! mot de passe d'un acte réel (`taper`).
//!
//! UNE MARCHE NE DECIDE QUE SUR CE QU'ELLE A LU : ce qu'une marche décide et que les marches d'après finissent se marque
//! dans cette même marche, en mémoire (`Marque`) ; la marche d'un autre geste qui le lit attend, hors de toute marche, que
//! la marque tombe (`attendre`), puis relit. Ainsi : la même lettre (la même déclaration de la même compagnie,
//! `DeclarationAuGuichet`) attend son reçu, elle est au guichet (`AuGuichet`) tant qu'il n'est pas agrafé ; une seule
//! horloge, une seule ouverture coupée en marches à la fois par compagnie (`EnCours`).

use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

use compagnie::preuve::Preuve;
use droit::contexte::Contexte;
use droit::fiche::Nic;
use droit::nature_declaration::NatureDeLaDeclaration;
use socle::echec::R;
use socle::memoire::{repris, tenu};
use socle::mode::Mode;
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
                // Ce que la compagnie porte se lit une fois par marche (`socle::forme::geste`) : chacune la relit. Les
                // compteurs, eux, mesurent la route entière (`socle::compteurs::geste_entier`, `servir_la_route`).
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

/// ATTENDRE, hors de toute marche, qu'aucune marque de la même chose que `k` ne reste posée.
pub(crate) fn attendre<K: Marquable>(k: &K) {
    let registre = K::registre();
    let mut posees = tenu(&registre.posees);
    while posees.iter().any(|c| c.meme(k)) {
        posees = repris(registre.tombee.wait(posees));
    }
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
/// reçu (`attendre`), puis sa marche relit le journal, où le reçu agrafé est écrit, et juge sur lui. Elle quitte le
/// guichet quand elle tombe, son reçu agrafé, quoi qu'il soit arrivé.
pub(crate) type AuGuichet = Marque<DeclarationAuGuichet>;

// ------------------------------------------------------------------ ce qui se fait en plusieurs marches

/// CE QUI SE FAIT EN PLUSIEURS MARCHES, une seule fois à la fois par compagnie : l'horloge d'une compagnie fictive
/// (`horloge::rattraper`), l'ouverture d'une compagnie fictive, coupée par son horloge (`ouverture::ouverture`). Sa
/// première marche le marque ; une autre qui le trouve marqué attend, hors de toute marche, qu'il finisse, puis relit ce
/// qu'il a écrit (la mémoire de l'horloge, la trace de l'ouverture). Et la demande de taux d'un salarié, écrite et pas
/// encore conclue (`depot_acte::preparer_les_demandes`) : la marche qui en écrirait une autre pour lui la voit, et ne
/// l'écrit pas.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum EnCours {
    Horloge(PathBuf),
    Ouverture(PathBuf),
    DemandeDeTaux(PathBuf, droit::contexte::IdSalarie),
}

impl EnCours {
    /// L'horloge de la compagnie de `racine`.
    pub(crate) fn horloge(racine: &Path) -> R<EnCours> {
        Ok(EnCours::Horloge(la_compagnie(racine)?))
    }

    /// L'ouverture de la compagnie de `racine`.
    pub(crate) fn ouverture(racine: &Path) -> R<EnCours> {
        Ok(EnCours::Ouverture(la_compagnie(racine)?))
    }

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
