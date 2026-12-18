//! LE TEMPS DU MOTEUR : l'horloge de la machine, ou un temps SIMULE, et les aleas qui vont avec.
//!
//! Tout ce que le moteur ECRIT avec l'heure dedans -- le « quand » d'une ligne du journal, l'horodatage d'une DSN ou d'une
//! DPAE, le nom d'un courriel joue -- lit l'heure ICI (`secondes`), et le
//! jour qu'on est aussi (`contexte::aujourdhui`, `contexte::jour_reel`). Sur un poste, c'est l'horloge de la machine, au
//! jour de Paris que la commande pose (`PUPPETPAIE_AUJOURDHUI`, le jour meme), pour le prix d'un verrou libre puis de
//! `SystemTime::now`.
//!
//! LE JOUR POSE : quand `PUPPETPAIE_AUJOURDHUI` nomme un autre jour (un essai, une compagnie fictive qu'on fait vivre a une
//! date), l'heure est celle de la montre, ce jour-la : un fichier ou une ligne de journal ecrits ce jour-la en portent la
//! date, comme les calculs qui lisent `aujourdhui`.
//!
//! DEUX USAGES DE L'ATELIER SIMULENT le temps, et passent devant le jour pose (aucune commande du binaire livre ne le
//! fait) :
//! - LE BANC D'ESSAI (`moteur-atelier interface --jour J`, `scenario::banc`) : le temps COULE depuis le jour J a 9 h (Paris), au
//!   pas de la montre ; « avancer au jour J' » le repose. Pendant chaque route servie, il est FIGE a l'instant ou elle a
//!   commence (`figer`) : la route lit une seule heure du debut a la fin, comme au rejeu. Les aleas y suivent la meme suite
//!   fixe qu'au rejeu (le banc n'est jamais un poste) : `scenario::verifier` compare la compagnie du banc a son rejeu.
//! - LE REJEU d'un scenario (`scenario::rejouer`) : chaque geste rejoue a l'instant ou il a ete enregistre, fige ; et les
//!   aleas (`aleas`) deviennent une suite fixe, tiree de l'instant du geste et d'un compteur remis a zero a chaque geste :
//!   deux rejeux ecrivent les memes octets, et le banc ecrit ceux de son rejeu.
//!
//! Ce qui MESURE une duree (une attente, l'age d'un verrou, la veille qui repasse, les caches tenus par la date d'un
//! fichier) garde la montre de la machine : ce n'est pas une heure qu'on ecrit.
//!
//! LE TEMPS QUI COULE est un par processus (la fenetre de l'atelier sert une compagnie a la fois, et un rejeu tourne seul
//! dans son processus). L'INSTANT FIGE ET LE COMPTEUR DES ALEAS sont propres a chaque route servie, donc a son fil : des
//! routes servies sur des fils differents (la page, la veille, l'etat refait en fond ; l'une passe pendant que l'autre
//! attend le reseau, `marche::dehors`) ne se figent ni ne se comptent l'une l'autre.

use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::date::{Duree, Jour};
use crate::paris::Moment;

/// Le temps du processus, quand il est simule.
#[derive(Clone, Copy)]
struct Simule {
    /// Le temps qui coule : l'instant simule pose, et la montre a ce moment-la. `None` : on fige seulement (le rejeu).
    coule: Option<(Moment, Instant)>,
    /// Les aleas en suite fixe (le rejeu, le banc) ; sinon, les aleas du systeme.
    aleas_fixes: bool,
}

static SIMULE: Mutex<Option<Simule>> = Mutex::new(None);

thread_local! {
    /// L'instant que lit la route servie sur ce fil, tant qu'il est pose.
    static FIGE: Cell<Option<Moment>> = const { Cell::new(None) };
    /// Les tirages deja faits par la route servie sur ce fil (aleas en suite fixe).
    static TIRAGES: Cell<u64> = const { Cell::new(0) };
    /// Le pas de l'horloge d'une compagnie fictive joue sur ce fil hors d'un rejeu (`pendant_le_pas_fictif`) : ses aleas
    /// sont une suite fixe, tiree de ce qui le nomme.
    static PAS_FICTIF: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn etat() -> std::sync::MutexGuard<'static, Option<Simule>> {
    crate::memoire::tenu(&SIMULE)
}

fn aleas_fixes_poses() -> bool {
    etat().as_ref().is_some_and(|s| s.aleas_fixes)
}

/// Les aleas sont-ils une suite fixe sur ce fil : le rejeu, le banc, ou un pas de l'horloge d'une fictive ?
fn aleas_fixes_ici() -> bool {
    aleas_fixes_poses() || PAS_FICTIF.with_borrow(Option::is_some)
}

fn montre() -> Moment {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => dans_le_calendrier(Moment::de_duree(d, false)).a_la_microseconde(),
        Err(avant_1970) => horloge_dereglee(avant_1970),
    }
}

/// L'HORLOGE HORS DU CALENDRIER (apres l'an 9999) : la meme panne que celle d'avant 1970, a sa source. Le temps qui
/// coule au banc depuis un instant du calendrier, ou le jour pose a l'heure de la montre, y passent aussi.
fn dans_le_calendrier(t: Option<Moment>) -> Moment {
    match t {
        Some(t) => t,
        None => panic!("L'horloge de cet ordinateur ne donne pas un jour du calendrier (années 1 à 9999) : la remettre à l'heure."),
    }
}

/// L'heure du mur, en millisecondes depuis 1970 : celle de la page (`Date.now()`), jamais le temps simule. Elle date ce
/// qu'on garde en memoire pour un diagnostic (les echecs, le fil des actions), pas ce qu'on ecrit.
pub fn maintenant_ms() -> u64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_millis() as u64,
        Err(avant_1970) => horloge_dereglee(avant_1970),
    }
}

/// L'HORLOGE DU POSTE AVANT 1970 : rien ne se date, le moteur s'arrete en le disant.
fn horloge_dereglee(e: std::time::SystemTimeError) -> ! {
    panic!("L'horloge de cet ordinateur est réglée {} s avant le 1er janvier 1970 : la remettre à l'heure.", e.duration().as_secs())
}

/// L'instant present, en secondes depuis 1970 (UTC) : fige pour la route de ce fil, ou simule s'il coule, sinon la montre
/// de la machine, portee au jour que `PUPPETPAIE_AUJOURDHUI` pose quand il y en a un (a la meme heure de Paris).
pub fn secondes() -> Moment {
    if let Some(t) = FIGE.get() {
        return t;
    }
    match etat().as_ref() {
        Some(Simule { coule: Some((depart, pose)), .. }) => dans_le_calendrier(depart.plus_duree(pose.elapsed())).a_la_microseconde(),
        _ => au_jour_pose(montre()),
    }
}

/// LE JOUR POSE (`PUPPETPAIE_AUJOURDHUI`, AAAA-MM-JJ) : la montre, decalee d'autant de jours qu'il y en a entre le jour
/// de Paris ou il a ete lu pour la premiere fois et le jour pose : la meme heure (a une heure pres d'un changement d'heure
/// entre les deux), ce jour-la, et minuit passe comme a la montre. Sans jour pose (ou pose vide), `t` tel quel. Un jour
/// pose illisible arrete le moteur : celui qui le pose (un test, un banc) le corrige, rien ne compte a la montre a sa place.
fn au_jour_pose(t: Moment) -> Moment {
    // Le jour pose, et le jour de Paris ou la montre l'a lu la premiere fois.
    static LU_LE: Mutex<Option<(Jour, Jour)>> = Mutex::new(None);
    let Some(jour) = jour_pose() else { return t };
    let mut d = crate::memoire::tenu(&LU_LE);
    let montre = match d.as_ref().filter(|(pose, _)| *pose == jour) {
        Some((_, montre)) => *montre,
        None => {
            let montre = t.jour_de_paris();
            *d = Some((jour, montre));
            montre
        }
    };
    // Autant de jours de 24 heures qu'il y en a de l'un a l'autre, en avant ou en arriere.
    let decale = match jour >= montre {
        true => t.plus_duree(Duree::ecoulee(&montre, &jour).de_24_heures()),
        false => t.moins_duree(Duree::ecoulee(&jour, &montre).de_24_heures()),
    };
    match decale {
        Some(t) => t,
        None => panic!("PUPPETPAIE_AUJOURDHUI : le {} à l'heure de la montre sort du calendrier (années 1 à 9999).", jour.iso()),
    }
}

/// LE JOUR QUE `PUPPETPAIE_AUJOURDHUI` POSE (AAAA-MM-JJ), seul endroit ou cette variable se lit ; `None` : elle n'est pas
/// posee (ou vide), le jour est celui de l'horloge. Illisible, le moteur s'arrete.
pub fn jour_pose() -> Option<Jour> {
    match std::env::var("PUPPETPAIE_AUJOURDHUI") {
        Ok(v) if v.is_empty() => None,
        Ok(v) => match Jour::lire(&v) {
            Ok(jour) => Some(jour),
            Err(e) => panic!("PUPPETPAIE_AUJOURDHUI illisible : {}", e.phrase.dite()),
        },
        Err(std::env::VarError::NotPresent) => None,
        Err(e) => panic!("PUPPETPAIE_AUJOURDHUI illisible : {}", e),
    }
}

/// Le temps est-il simule (le banc, le rejeu, un geste joue a sa date) ?
pub fn simule() -> bool {
    FIGE.get().is_some() || etat().is_some()
}

/// LE BANC : le temps coule depuis `instant` (secondes UTC), au pas de la montre. Ce qui etait fige sur ce fil ne l'est
/// plus.
pub fn couler_depuis(instant: Moment) {
    let mut e = etat();
    let aleas_fixes = e.as_ref().is_some_and(|s| s.aleas_fixes);
    *e = Some(Simule { coule: Some((instant, Instant::now())), aleas_fixes });
    FIGE.set(None);
}

/// Fige l'instant pour la route de ce fil (le rejeu d'un geste, une route servie au banc) ; le temps qui coule, s'il y en
/// a un, reprend a `defiger`.
pub fn figer(instant: Moment) {
    FIGE.set(Some(instant));
    // LES ALEAS DE CHAQUE GESTE repartent de zero a son instant : un geste tire la meme suite au banc et au rejeu,
    // quelles que soient les lectures (que le rejeu ecarte) tirees avant lui.
    TIRAGES.set(0);
}

/// Le temps ne reste plus fige sur ce fil : celui qui coule reprend (le banc) ; sans lui, c'est encore l'instant fige.
pub fn defiger() {
    if etat().as_ref().is_some_and(|s| s.coule.is_some()) {
        FIGE.set(None);
    }
}

/// `f`, le temps fige a `instant` sur ce fil ; puis le temps redevient ce qu'il etait (la montre, le banc qui coule,
/// l'instant du geste rejoue), les aleas poursuivant leur suite. Un geste joue a sa date par l'horloge d'une compagnie
/// fictive.
pub fn pendant<T>(instant: Moment, f: impl FnOnce() -> T) -> T {
    let avant = FIGE.replace(Some(instant));
    let r = f();
    FIGE.set(avant);
    r
}

/// `f`, UN PAS DE L'HORLOGE D'UNE COMPAGNIE FICTIVE, le temps fige a `instant` (`pendant`). Ses aleas ne sont jamais ceux
/// du systeme : au rejeu, ils poursuivent la suite fixe du geste ; ailleurs (la fictive livree, que son horloge fait vivre
/// sur le poste), ils sont la suite fixe du pas, tiree de `pas` (ce qui le nomme et son heure) et d'un compteur parti de
/// zero : deux horloges qui jouent les memes pas ecrivent les memes octets (un code de signature, un nom de courriel).
/// Une fictive n'a aucun secret : rien ne part d'elle.
pub fn pendant_le_pas_fictif<T>(instant: Moment, pas: &str, f: impl FnOnce() -> T) -> T {
    if aleas_fixes_poses() {
        return pendant(instant, f);
    }
    let avant = (PAS_FICTIF.replace(Some(pas.to_string())), TIRAGES.replace(0));
    let r = pendant(instant, f);
    PAS_FICTIF.set(avant.0);
    TIRAGES.set(avant.1);
    r
}

/// LE REJEU commence : les aleas deviennent une suite fixe, a partir du premier tirage.
pub fn aleas_fixes() {
    let mut e = etat();
    match e.as_mut() {
        Some(s) => s.aleas_fixes = true,
        None => *e = Some(Simule { coule: None, aleas_fixes: true }),
    }
    TIRAGES.set(0);
}

/// Retour a la montre de la machine et aux aleas du systeme.
pub fn liberer() {
    *etat() = None;
    FIGE.set(None);
    TIRAGES.set(0);
}

/// Le jour qu'on est a Paris, au temps du moteur.
pub fn jour_de_paris() -> Jour {
    secondes().jour_de_paris()
}

/// LE JOUR DE LA MACHINE, a Paris : celui de sa montre, que ni le jour pose ni le temps simule ne touchent. Le jour ou
/// un acte quitte vraiment la machine (`envois::branchement::AuJourDuJour`).
pub fn jour_de_la_montre() -> Jour {
    montre().jour_de_paris()
}

/// Le jour UTC, au temps du moteur (`contexte::jour_reel`).
pub fn jour_utc() -> Jour {
    secondes().jour_utc()
}

/// DES ALEAS POUR UN IDENTIFIANT (le nom d'un courriel joue, une frontiere MIME, le flux d'un depot joue) : ceux du
/// systeme, ou, au rejeu, la suite fixe (SHA-256 du rang du tirage). Jamais pour un secret : le coffre, la cle d'une
/// mise a jour, l'autorisation Google tirent les leurs du systeme, toujours.
pub fn aleas(o: &mut [u8]) -> crate::echec::R<()> {
    let pas = PAS_FICTIF.with_borrow(Clone::clone);
    let tirage = aleas_fixes_ici().then(|| {
        let rang = TIRAGES.get() + 1;
        TIRAGES.set(rang);
        let graine: u64 = FIGE.get().into_iter().map(Moment::graine).sum();
        (rang, graine)
    });
    let Some((rang, graine)) = tirage else {
        return getrandom::fill(o).map_err(|e| crate::echec::refus(crate::forme::PhraseQuiCite::citee(e.to_string())));
    };
    let mut bloc = 0u64;
    for morceau in o.chunks_mut(32) {
        let h = match &pas {
            None => Sha256::digest(format!("puppetpaie-rejeu-{}-{}-{}", graine, rang, bloc).as_bytes()),
            Some(p) => Sha256::digest(format!("puppetpaie-fictive-{}-{}-{}-{}", p, graine, rang, bloc).as_bytes()),
        };
        morceau.copy_from_slice(&h[..morceau.len()]);
        bloc += 1;
    }
    Ok(())
}

/// UNE DUREE QU'ON ECRIT (le temps qu'a pris un envoi, un passage de la veille) : celle de la montre ; au rejeu, zero --
/// elle ne dit rien de la compagnie, et deux rejeux doivent ecrire les memes octets.
pub fn duree(debut: Instant) -> std::time::Duration {
    if aleas_fixes_ici() {
        std::time::Duration::ZERO
    } else {
        debut.elapsed()
    }
}

/// AUTANT DE JOURS DE 24 HEURES, une duree mesuree que le logiciel fixe (les retours qu'un releve remonte, jusqu'a cet
/// age : `ecrit::jours_opt`).
pub const fn jours_de_24_heures(n: u64) -> std::time::Duration {
    std::time::Duration::from_secs(n * 86_400)
}

/// LES ECRITURES D'UNE DUREE MESUREE (`std::time::Duration`, « Le glossaire ») : une facon d'ecrire n'est pas un type.
/// Chaque forme dit la sienne par un attribut serde (`#[serde(with = "socle::temps::ecrit::secondes_au_dixieme")]`), ou
/// la dit dans une phrase (`secondes_au_dixieme_dites`, `secondes_dites`, `dite_a_la_seconde`, `heures_dites`) ; elles
/// ne s'ecrivent nulle part ailleurs.
pub mod ecrit {
    use std::time::Duration;

    use crate::num::Decimal;
    use rust_decimal::RoundingStrategy;

    /// Ses secondes, au dixieme, la moitie loin de zero.
    fn au_dixieme(d: Duration) -> Decimal {
        Decimal::from_i128_with_scale(d.as_nanos() as i128, 9).round_dp_with_strategy(1, RoundingStrategy::MidpointAwayFromZero)
    }

    /// En secondes, au dixieme, la moitie loin de zero : un nombre a virgule (`1.2`, `0.0`), relu en nombre, jamais en
    /// texte (une valeur que seul le logiciel ecrit : la trace de l'ouverture).
    pub mod secondes_au_dixieme {
        use std::time::Duration;

        pub fn serialize<S: serde::Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
            crate::forme::ecrire_a_virgule(&super::au_dixieme(*d), s)
        }

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
            use rust_decimal::prelude::ToPrimitive;
            let lu = crate::forme::decimal_en_nombre(d, |t| {
                Err(crate::forme::PhraseQuiCite::citee(crate::fichiers::repr(t)).puis_mots(" : une durée s'écrit en nombre de secondes"))
            })?;
            (lu * crate::num::Decimal::from(1_000_000_000u64))
                .trunc()
                .to_u64()
                .map(Duration::from_nanos)
                .ok_or_else(|| serde::de::Error::custom(format!("{} s n'est pas une durée", lu)))
        }
    }

    /// SES MINUTES ENTIERES, la minute commencee non comptee (2 min 59 s : 2).
    fn minutes_entieres(d: Duration) -> u64 {
        d.as_secs() / 60
    }

    /// SES MINUTES COMMENCEES, toute fraction comptee (2 min 0,1 s : 3) : un delai qu'on annonce.
    fn minutes_commencees(d: Duration) -> u64 {
        (d.as_secs() + u64::from(d.subsec_nanos() > 0)).div_ceil(60)
    }

    /// En millisecondes entieres, la milliseconde commencee non comptee : `#[serde(with =
    /// "socle::temps::ecrit::millisecondes")]` (les durees d'un envoi de documents, au journal).
    pub mod millisecondes {
        use std::time::Duration;

        pub fn serialize<S: serde::Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_u64(u64::try_from(d.as_millis()).map_err(serde::ser::Error::custom)?)
        }

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
            <u64 as serde::Deserialize>::deserialize(d).map(Duration::from_millis)
        }
    }

    /// DITE EN MILLISECONDES ENTIERES dans une phrase (`millisecondes`) : « 12 ».
    pub fn millisecondes_dites(d: Duration) -> String {
        d.as_millis().to_string()
    }

    /// En minutes entieres (`minutes_entieres`) : `#[serde(serialize_with = "socle::temps::ecrit::minutes::serialize")]`.
    pub mod minutes {
        use std::time::Duration;

        pub fn serialize<S: serde::Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_u64(super::minutes_entieres(*d))
        }
    }

    /// En minutes entieres, facultative (`null` quand elle n'est pas dite) : `#[serde(with =
    /// "socle::temps::ecrit::minutes_opt")]`.
    pub mod minutes_opt {
        use std::time::Duration;

        pub fn serialize<S: serde::Serializer>(d: &Option<Duration>, s: S) -> Result<S::Ok, S::Error> {
            match d {
                None => s.serialize_none(),
                Some(d) => s.serialize_some(&super::minutes_entieres(*d)),
            }
        }

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Duration>, D::Error> {
            match <Option<u64> as serde::Deserialize>::deserialize(d)? {
                None => Ok(None),
                Some(n) => n.checked_mul(60).map(|s| Some(Duration::from_secs(s))).ok_or_else(|| serde::de::Error::custom(format!("{} minutes : une durée trop longue", n))),
            }
        }
    }

    /// En jours de 24 heures entiers, facultative (`null` quand elle n'est pas dite) : `#[serde(with =
    /// "socle::temps::ecrit::jours_opt")]` (la fenetre des retours qu'une ouverture releve).
    pub mod jours_opt {
        use std::time::Duration;

        pub fn serialize<S: serde::Serializer>(d: &Option<Duration>, s: S) -> Result<S::Ok, S::Error> {
            match d {
                None => s.serialize_none(),
                Some(d) => s.serialize_some(&(d.as_secs() / 86_400)),
            }
        }

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Duration>, D::Error> {
            match <Option<u64> as serde::Deserialize>::deserialize(d)? {
                None => Ok(None),
                Some(n) => n.checked_mul(86_400).map(|s| Some(Duration::from_secs(s))).ok_or_else(|| serde::de::Error::custom(format!("{} jours : une durée trop longue", n))),
            }
        }
    }

    /// DITE EN MINUTES ET SECONDES dans une phrase, a la seconde d'avant : « 2:41 », « 0:05 ».
    pub fn minutes_et_secondes_dites(d: Duration) -> String {
        format!("{}:{:02}", minutes_entieres(d), d.as_secs() % 60)
    }

    /// DITE EN MINUTES ENTIERES dans une phrase (`minutes_entieres`) : « 3 ».
    pub fn minutes_entieres_dites(d: Duration) -> String {
        minutes_entieres(d).to_string()
    }

    /// DITE EN MINUTES COMMENCEES dans une phrase (`minutes_commencees`), un delai qu'on annonce : « 3 ».
    pub fn minutes_commencees_dites(d: Duration) -> String {
        minutes_commencees(d).to_string()
    }

    /// DITE EN SECONDES AU DIXIEME dans une phrase, la moitie loin de zero : « 1.2 », « 0.0 ».
    pub fn secondes_au_dixieme_dites(d: Duration) -> String {
        au_dixieme(d).to_string()
    }

    /// DITE EN SECONDES ENTIERES dans une phrase, la moitie au pair : « 12 ».
    pub fn secondes_dites(d: Duration) -> String {
        match crate::num::quotient(d.as_nanos(), 1_000_000_000, 0) {
            Some(t) => t,
            None => unreachable!("une seconde n'est pas nulle"),
        }
    }

    /// DITE A LA SECONDE d'avant dans une phrase : « 1 h 12 min 5 s », « 12 min 5 s », « 5 s ».
    pub fn dite_a_la_seconde(d: Duration) -> String {
        let s = d.as_secs();
        let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
        if h > 0 {
            format!("{} h {} min {} s", h, m, s)
        } else if m > 0 {
            format!("{} min {} s", m, s)
        } else {
            format!("{} s", s)
        }
    }

    /// DITE EN HEURES dans une phrase, a la minute d'avant : « 12 h », « 1 h 05 ».
    pub fn heures_dites(d: Duration) -> String {
        let minutes = minutes_entieres(d);
        match minutes % 60 {
            0 => format!("{} h", minutes / 60),
            m => format!("{} h {:02}", minutes / 60, m),
        }
    }
}

/// Le numero du processus, pour un identifiant (un `Message-ID`) : au rejeu, toujours 1.
pub fn numero_de_processus() -> u32 {
    if aleas_fixes_ici() {
        1
    } else {
        crate::processus::numero()
    }
}
