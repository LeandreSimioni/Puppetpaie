//! LES COMPTEURS D'UN GESTE (`Compteur`) : ce qu'un geste a calcule, lu, ouvert, cherche et ecrit, et combien de temps
//! il a pris (`Etape`). Ils disent, geste par geste, si l'on ne calcule que ce qu'on montre (`docs/ARCHITECTURE.md`,
//! « On ne calcule que ce qu'on montre ») : `moteur route --chrono` les ecrit, le journal des actions les porte
//! (`compagnie::diagnostic::noter_route`), les budgets des gestes les tiennent (`moteur/tests/budgets.rs`).
//!
//! LA FRONTIERE EST CELLE DU GESTE (`disque::forme::geste`, et `geste_entier` pour un geste en plusieurs marches) : la plus
//! exterieure d'un fil les remet a zero en s'ouvrant, et fixe sa duree en se fermant ; une frontiere ouverte dans une
//! autre ne remet rien a zero. Ils vivent sur le fil
//! (`thread_local!`) : deux routes que la fenetre sert sur deux fils (l'une passe pendant que l'autre attend le reseau,
//! `marche::dehors`) ne melent pas leurs compteurs. Ils restent lisibles apres la fin du geste (`du_dernier_geste`), jusqu'a ce que le suivant s'ouvre sur le
//! meme fil.

use std::cell::RefCell;
use std::time::{Duration, Instant};

crate::noms_fermes! {
    /// CE QU'UN GESTE COMPTE. Chacun s'incremente a un seul endroit, la ou la chose se fait (`compter`).
    //
    // Ce qu'un geste compte : paies calculées, feuilles lues, fichiers écrits, fichiers ouverts, ouverts pendant un
    // calcul, cherchés et absents, signatures, barèmes décodés, catalogues des rubriques, engagements d'un mois
    // construits, paies validées relues, pièces déposées relues), les étapes dont sa durée se dit à part, ce qu'il a
    // compté (remis à zéro par la frontière la plus extérieure d'un fil, `disque::forme::geste`, ou le geste entier
    // d'une route en plusieurs marches, `socle::compteurs::GesteEntier`, dans lequel les gestes de ses marches
    // comptent ; lu par `moteur route --chrono`, le journal des actions et les budgets des gestes), le calcul d'une
    // paie en cours sur le fil.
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
        /// Le catalogue des rubriques de la compagnie demande (`mur::catalogues`).
        CataloguesDesRubriques = "catalogues des rubriques",
        /// Les engagements d'un fichier de mois construits (`engagement::engagements`).
        EngagementsDUnMoisConstruits = "engagements d'un mois construits",
        /// Une paie validee relue en sa forme de calcul (`engagement::etats::Valide::paie`).
        PaiesValideesRelues = "paies validees relues",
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

/// UNE LOI DE LA PAIE QU'UN CALCUL DU GESTE A TROUVEE FAUSSE (`engagement::lois::juger`), telle que l'editeur la recoit : la
/// loi, la cotisation ou elle se casse, et la sorte de paie ou la chercher ; ni nom, ni montant.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LoiFausseDuGeste {
    pub loi: &'static str,
    pub cotisation: Option<String>,
    pub mois: String,
    pub nature: &'static str,
    pub statut: Option<String>,
    pub convention: Option<String>,
}

/// CE QU'UN GESTE A COMPTE : chaque compteur, la duree de chaque etape, et la sienne une fois fermee.
#[derive(Debug, Clone, PartialEq)]
pub struct Compteurs {
    valeurs: [u64; Compteur::TOUTES.len()],
    etapes: [Duration; Etape::TOUTES.len()],
    duree: Option<Duration>,
    /// Les lois de la paie que ses calculs ont trouvees fausses (`loi_fausse`).
    lois_fausses: Vec<LoiFausseDuGeste>,
    /// Le rang du geste sur son fil (le premier : 1 ; aucun geste encore : 0).
    numero: u64,
}

impl Compteurs {
    const ZERO: Compteurs = Compteurs { valeurs: [0; Compteur::TOUTES.len()], etapes: [Duration::ZERO; Etape::TOUTES.len()], duree: None, lois_fausses: Vec::new(), numero: 0 };

    /// LE RANG DU GESTE SUR SON FIL : deux lectures qui rendent le meme rang lisent le meme geste ; qui lit avant et apres
    /// un appel sait ainsi si un geste s'est ouvert sur son fil entre les deux.
    pub fn numero(&self) -> u64 {
        self.numero
    }

    /// Les lois de la paie que ses calculs ont trouvees fausses.
    pub fn lois_fausses(&self) -> &[LoiFausseDuGeste] {
        &self.lois_fausses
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

/// Le geste du fil : ses compteurs, l'instant ou il s'est ouvert tant qu'il l'est, et combien de frontieres le tiennent
/// ouvert (`disque::forme::geste`, `geste_entier`).
struct DuFil {
    compteurs: Compteurs,
    ouvert: Option<Instant>,
    /// Combien de frontieres sont ouvertes sur le fil : seule la plus exterieure remet a zero et fixe la duree.
    frontieres: u64,
    /// Combien de calculs de paie sont en cours sur le fil (`CalculDUnePaie`) : un calcul peut en appeler un autre.
    calculs: u64,
}

thread_local! {
    static GESTE: RefCell<DuFil> = const { RefCell::new(DuFil { compteurs: Compteurs::ZERO, ouvert: None, frontieres: 0, calculs: 0 }) };
}

/// Une frontiere du geste s'ouvre (`disque::forme::geste`, `geste_entier`) ; la plus exterieure du fil remet ses compteurs a zero.
pub fn ouvrir_le_geste() {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        if g.frontieres == 0 {
            g.compteurs = Compteurs { numero: g.compteurs.numero + 1, ..Compteurs::ZERO };
            g.ouvert = Some(Instant::now());
        }
        g.frontieres += 1;
    });
}

/// Une frontiere du geste se ferme ; la plus exterieure du fil fixe sa duree.
pub fn fermer_le_geste() {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        g.frontieres = g.frontieres.saturating_sub(1);
        if g.frontieres == 0 {
            g.compteurs.duree = g.ouvert.take().map(|t| t.elapsed());
        }
    });
}

/// UN GESTE EN PLUSIEURS MARCHES (une route en escalier, `routes::servir_la_route`) SE MESURE ENTIER : tant que son garde
/// vit, les gestes de ses marches (`disque::forme::geste`, une lecture de la compagnie chacun) comptent dans le sien, sans le
/// remettre a zero ; il fixe sa duree en tombant.
pub struct GesteEntier(());

#[must_use = "le geste n'est mesure que tant que son garde vit"]
pub fn geste_entier() -> GesteEntier {
    ouvrir_le_geste();
    GesteEntier(())
}

impl Drop for GesteEntier {
    fn drop(&mut self) {
        fermer_le_geste();
    }
}

/// Une chose de plus que `c` compte, sur le geste du fil.
pub fn compter(c: Compteur) {
    GESTE.with(|g| g.borrow_mut().compteurs.valeurs[rang(c)] += 1);
}

/// UNE LOI DE LA PAIE FAUSSE dans un calcul du geste, une fois par geste (une paie s'y calcule plusieurs fois) : la porte des routes la note pour l'editeur (`routes::repondre`).
pub fn loi_fausse(f: LoiFausseDuGeste) {
    GESTE.with(|g| {
        let deja = &mut g.borrow_mut().compteurs.lois_fausses;
        if !deja.contains(&f) {
            deja.push(f);
        }
    });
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
pub fn fichier_ouvert() {
    GESTE.with(|g| {
        let mut g = g.borrow_mut();
        g.compteurs.valeurs[rang(Compteur::FichiersOuverts)] += 1;
        if g.calculs > 0 {
            g.compteurs.valeurs[rang(Compteur::FichiersOuvertsPendantUnCalcul)] += 1;
        }
    });
}

/// Un fichier cherche et absent (`fichiers::octets`, `fichiers::existe`, une signature demandee).
pub fn fichier_absent() {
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
