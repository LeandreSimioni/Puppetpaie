//! LES COMPTEURS D'UN GESTE (`Compteur`) : ce qu'un geste a calcule, lu, ouvert, cherche et ecrit, et combien de temps
//! il a pris (`Etape`). Ils disent, geste par geste, si l'on ne calcule que ce qu'on montre (`docs/ARCHITECTURE.md`,
//! « On ne calcule que ce qu'on montre ») : `moteur route --chrono` les ecrit, le journal des actions les porte
//! (`compagnie::diagnostic::noter_route`), les budgets des gestes les tiennent (`moteur/tests/budgets.rs`).
//!
//! LA FRONTIERE EST CELLE DU GESTE (`forme::geste`) : le geste le plus exterieur d'un fil les remet a zero en s'ouvrant,
//! et fixe sa duree en se fermant ; un geste ouvert depuis un autre ne remet rien a zero. Ils vivent sur le fil
//! (`thread_local!`) : deux routes que la fenetre sert en meme temps sont servies par deux fils, et ne melent pas leurs
//! compteurs. Ils restent lisibles apres la fin du geste (`du_dernier_geste`), jusqu'a ce que le suivant s'ouvre sur le
//! meme fil.

use std::cell::RefCell;
use std::time::{Duration, Instant};

crate::noms_fermes! {
    /// CE QU'UN GESTE COMPTE. Chacun s'incremente a un seul endroit, la ou la chose se fait (`compter`).
    Compteur, "un compteur d'un geste" {
        /// Une paie calculee, la paie d'un engagement sur son mois, quelles que soient ses periodes et les tours d'un
        /// maintien au net (`engagement::calcul::calculer_apres`).
        PaiesCalculees = "paies calculees",
        /// Une feuille lue : un fichier de la compagnie ou des donnees livrees decode en sa forme
        /// (`forme::partagee`, `forme::lire_fichier`, `forme::lire_fichier_en_phrase`).
        FeuillesLues = "feuilles lues",
        /// Un fichier pose a sa place, quel qu'il soit : une feuille, un journal, une piece, un cache (`ecriture::poser`).
        FichiersEcrits = "fichiers ecrits",
        /// Un fichier dont les octets se lisent sur le disque, par la seule lecture du logiciel (`fichiers::octets`,
        /// `fichiers::texte`, `fichiers::ouvrir`).
        FichiersOuverts = "fichiers ouverts",
        /// Un fichier ouvert pendant le calcul d'une paie (`CalculDUnePaie`) : un calcul n'ouvre aucun fichier.
        FichiersOuvertsPendantUnCalcul = "fichiers ouverts pendant un calcul",
        /// Un fichier cherche et absent (`fichier_absent`).
        FichiersAbsents = "fichiers absents",
        /// La date et la taille d'un fichier demandees (`fichiers::signature`).
        Signatures = "signatures",
        /// Un bareme decode a une date (`droit::forme_bareme::lire_le_socle`).
        BaremesDecodes = "baremes decodes",
        /// Le catalogue des rubriques de la compagnie demande (`droit::catalogue::catalogue`).
        CataloguesDesRubriques = "catalogues des rubriques",
        /// Les engagements d'un fichier de mois construits (`engagement::engagements`).
        EngagementsDUnMoisConstruits = "engagements d'un mois construits",
        /// Une paie validee relue en sa forme de calcul (`engagement::etats::Valide::paie`, `paie_validee_relue`).
        PaiesValideesRelues = "paies validees relues",
        /// Une paie validee relue pendant le calcul d'une paie (`CalculDUnePaie`) : un calcul recoit les paies d'avant de
        /// son salarie (`engagement::variables::VariablesDUnePaie`), il n'en relit aucune.
        PaiesValideesReluesPendantUnCalcul = "paies validees relues pendant un calcul",
        /// Une piece gardee relue : une DSN du disque de la compagnie (importee, ou dans les sorties d'un mois, deposee ou
        /// a deposer) relue, pour un avertissement, un taux, sa trace, un import (`declarations::dsn_lue::relire`,
        /// `lire_une_dsn`) ; pas celle qu'on vient de fabriquer, encore en memoire, ni son controle avant le depot.
        PiecesDeposeesRelues = "pieces deposees relues",
    }
}

crate::noms_fermes! {
    /// LES ETAPES D'UN GESTE dont la duree se dit a part (`mesurer`, `CalculDUnePaie`) ; leur somme n'est pas le geste.
    Etape, "une etape d'un geste" {
        /// Ouvrir la compagnie : son contexte, le barrage d'une valeur a redire (`routes::service::contexte_de_la_route`).
        OuvrirLaCompagnie = "ouvrir la compagnie",
        /// Le calcul des paies, toutes ensemble (`CalculDUnePaie`).
        CalculDesPaies = "calcul des paies",
        /// Les phrases de la reponse mises a leur place (`routes::servir_la_route`).
        Phrases = "phrases",
    }
}

/// CE QU'UN GESTE A COMPTE : chaque compteur, la duree de chaque etape, et la sienne une fois fermee.
#[derive(Debug, Clone, PartialEq)]
pub struct Compteurs {
    valeurs: [u64; Compteur::TOUTES.len()],
    etapes: [Duration; Etape::TOUTES.len()],
    duree: Option<Duration>,
    /// Le rang du geste sur son fil (le premier : 1 ; aucun geste encore : 0).
    numero: u64,
}

impl Compteurs {
    const ZERO: Compteurs = Compteurs { valeurs: [0; Compteur::TOUTES.len()], etapes: [Duration::ZERO; Etape::TOUTES.len()], duree: None, numero: 0 };

    /// LE RANG DU GESTE SUR SON FIL : deux lectures qui rendent le meme rang lisent le meme geste ; qui lit avant et apres
    /// un appel sait ainsi si un geste s'est ouvert sur son fil entre les deux.
    pub fn numero(&self) -> u64 {
        self.numero
    }

    /// Ce qu'a compte `c`.
    pub fn de(&self, c: Compteur) -> u64 {
        self.valeurs[rang(c)]
    }

    /// La duree de l'etape `e`.
    pub fn etape(&self, e: Etape) -> Duration {
        self.etapes[rang_etape(e)]
    }

    /// La duree du geste, s'il est ferme.
    pub fn duree(&self) -> Option<Duration> {
        self.duree
    }

    /// LES COMPTEURS EN UNE LIGNE, ceux qui ne sont pas nuls (`3 paies calculees, 41 feuilles lues`) ; rien compte, vide.
    pub fn en_ligne(&self) -> String {
        Compteur::TOUTES.iter().filter(|c| self.de(**c) > 0).map(|c| format!("{} {}", self.de(*c), c.nom())).collect::<Vec<_>>().join(", ")
    }

    /// LE GESTE EN LIGNES, pour `moteur route --chrono` : sa duree, celle de chaque etape, chaque compteur (nuls compris).
    pub fn en_lignes(&self) -> String {
        let ms = |d: Duration| crate::temps::ecrit::millisecondes_dites(d);
        let mut l = vec![match self.duree {
            Some(d) => format!("geste : {} ms", ms(d)),
            None => "geste : aucun geste ferme sur ce fil".to_string(),
        }];
        l.extend(Etape::TOUTES.iter().map(|e| format!("  {} : {} ms", e.nom(), ms(self.etape(*e)))));
        l.extend(Compteur::TOUTES.iter().map(|c| format!("  {} : {}", c.nom(), self.de(*c))));
        l.join("\n")
    }
}

/// Sa place dans `Compteur::TOUTES`, qui est celle de sa declaration (`noms_fermes!`).
fn rang(c: Compteur) -> usize {
    c as usize
}

/// Sa place dans `Etape::TOUTES`, qui est celle de sa declaration (`noms_fermes!`).
fn rang_etape(e: Etape) -> usize {
    e as usize
}

/// Le geste du fil : ses compteurs, et l'instant ou il s'est ouvert tant qu'il l'est.
struct DuFil {
    compteurs: Compteurs,
    ouvert: Option<Instant>,
    /// Combien de calculs de paie sont en cours sur le fil (`CalculDUnePaie`) : un calcul peut en appeler un autre.
    calculs: u64,
}

thread_local! {
    static GESTE: RefCell<DuFil> = const { RefCell::new(DuFil { compteurs: Compteurs::ZERO, ouvert: None, calculs: 0 }) };
}

/// Le geste le plus exterieur du fil s'ouvre (`forme::geste`) : ses compteurs repartent de zero.
pub(crate) fn ouvrir_le_geste() {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        g.compteurs = Compteurs { numero: g.compteurs.numero + 1, ..Compteurs::ZERO };
        g.ouvert = Some(Instant::now());
    });
}

/// Le geste le plus exterieur du fil se ferme (`forme::geste`) : sa duree se fixe.
pub(crate) fn fermer_le_geste() {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        g.compteurs.duree = g.ouvert.take().map(|t| t.elapsed());
    });
}

/// Une chose de plus que `c` compte, sur le geste du fil.
pub fn compter(c: Compteur) {
    GESTE.with(|g| g.borrow_mut().compteurs.valeurs[rang(c)] += 1);
}

/// LES COMPTEURS DU GESTE DU FIL : celui qui est ouvert, ou le dernier ferme.
pub fn du_dernier_geste() -> Compteurs {
    GESTE.with(|g| g.borrow().compteurs.clone())
}

/// LES COMPTEURS DU DERNIER GESTE DU FIL, s'il s'en est ouvert un depuis celui de rang `avant`
/// (`du_dernier_geste().numero()`, lu avant) ; aucun, si rien ne s'est ouvert sur ce fil entre-temps (un ecran servi d'un
/// etat deja garde, par un autre fil).
pub fn depuis(avant: u64) -> Option<Compteurs> {
    Some(du_dernier_geste()).filter(|c| c.numero != avant)
}

/// L'etape `e` du geste, faite par `faire` : sa duree s'ajoute a celle de l'etape.
pub fn mesurer<T>(e: Etape, faire: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let fait = faire();
    GESTE.with(|g| g.borrow_mut().compteurs.etapes[rang_etape(e)] += t.elapsed());
    fait
}

/// UN FICHIER DONT LES OCTETS SE LISENT : il compte, et, pendant le calcul d'une paie, il compte aussi la. Seule la
/// lecture du disque du socle l'appelle (`fichiers::octets`, `texte`, `ouvrir`), par ou passe toute lecture du logiciel.
pub(crate) fn fichier_ouvert() {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        g.compteurs.valeurs[rang(Compteur::FichiersOuverts)] += 1;
        if g.calculs > 0 {
            g.compteurs.valeurs[rang(Compteur::FichiersOuvertsPendantUnCalcul)] += 1;
        }
    });
}

/// UNE PAIE VALIDEE RELUE EN SA FORME DE CALCUL : elle compte, et, pendant le calcul d'une paie, elle compte aussi la.
/// Seule la relecture d'une paie validee l'appelle (`engagement::etats::Valide::paie`).
pub fn paie_validee_relue() {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        g.compteurs.valeurs[rang(Compteur::PaiesValideesRelues)] += 1;
        if g.calculs > 0 {
            g.compteurs.valeurs[rang(Compteur::PaiesValideesReluesPendantUnCalcul)] += 1;
        }
    });
}

/// Un fichier cherche et absent (`fichiers::octets`, `fichiers::existe`, une signature demandee).
pub(crate) fn fichier_absent() {
    compter(Compteur::FichiersAbsents);
}

/// LE CALCUL D'UNE PAIE EN COURS SUR LE FIL (`calcul_d_une_paie`) : il compte une paie calculee en s'ouvrant ; tant qu'il
/// vit, un fichier ouvert compte comme ouvert pendant un calcul ; en tombant, sa duree s'ajoute a l'etape du calcul des
/// paies (celle du plus exterieur seulement : un calcul appele depuis un autre est deja dans sa duree).
pub struct CalculDUnePaie(Instant);

#[must_use = "le calcul n'est en cours que tant que son garde vit"]
pub fn calcul_d_une_paie() -> CalculDUnePaie {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        g.compteurs.valeurs[rang(Compteur::PaiesCalculees)] += 1;
        g.calculs += 1;
    });
    CalculDUnePaie(Instant::now())
}

impl Drop for CalculDUnePaie {
    fn drop(&mut self) {
        GESTE.with(|g| {
            let mut g = g.borrow_mut();
            g.calculs -= 1;
            if g.calculs == 0 {
                g.compteurs.etapes[rang_etape(Etape::CalculDesPaies)] += self.0.elapsed();
            }
        });
    }
}
