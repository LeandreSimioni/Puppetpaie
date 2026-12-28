//! L'heure locale du poste : Europe/Paris, sans lire le fuseau du systeme.
//!
//! Les dates et heures que le logiciel ecrit sont celles de Paris, quel que soit le fuseau du poste. Le moteur n'a pas
//! de fuseau : il applique la regle de l'heure d'ete de l'Union europeenne
//! (directive 2000/84/CE, art. 2 et 3, en vigueur a compter de 2002 ;
//! `atelier/reference/sources/union-europeenne/eurlex-directive-2000-84-ce-heure-d-ete-20010202.txt`) :
//! UTC+2 du dernier dimanche de mars (1 h UTC) au dernier dimanche d'octobre
//! (1 h UTC), UTC+1 le reste de l'annee. Avant 2002, d'autres directives
//! reglaient la periode ; aucune date de fichier du logiciel n'y remonte.
//!
//! UN INSTANT EST UN `Moment` : des secondes depuis 1970, dont le jour, en UTC comme a Paris, est un jour du calendrier
//! (`Jour` : annees 1 a 9999). Il ne se construit que par ses constructeurs, qui le verifient a sa source (l'horloge,
//! un jour pose, un instant ecrit dans un fichier, la date d'un fichier) : les fonctions d'ici sont totales.

use crate::date::Jour;

/// Le premier instant : le 01/01/0001 a 0 h UTC.
const PREMIER: i64 = (1 - 719_163) * 86_400;
/// Le dernier instant dont l'heure de Paris, arrondie a la seconde, tombe encore le 31/12/9999 : deux heures et une
/// seconde avant sa fin en UTC (l'heure d'ete ajoute deux heures).
const DERNIER: i64 = (3_652_059 + 1 - 719_163) * 86_400 - 7_201;

/// Les nanosecondes d'une seconde.
const NANOS: i128 = 1_000_000_000;

/// UN INSTANT, en nanosecondes depuis le 01/01/1970 (UTC), dans le calendrier (le module) : un entier, exact. La montre
/// le donne a la microseconde ; un instant ecrit dans un fichier se lit tel qu'il est ecrit, a la nanoseconde.
///
/// Instant : un point du temps, à la nanoseconde ; aussi « à la minute près ». Ses écritures (à la seconde, à la
/// minute, la saisie, la française, l'UTC du filet, le bloc de la plate-forme DSN, les secondes locales) sont les
/// modules de `socle::paris::ecrit`, dits par l'attribut serde du champ (et ses centièmes de seconde depuis 1970, la
/// part de l'instant dans l'identifiant d'un courriel, `ecrit::centiemes`) ; « pas encore » : `Option<Moment>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment(i128);

impl Moment {
    /// L'instant de `ns` nanosecondes depuis 1970 ; `None` hors du calendrier.
    fn de_nanos(ns: i128) -> Option<Moment> {
        (ns >= PREMIER as i128 * NANOS && ns <= DERNIER as i128 * NANOS).then_some(Moment(ns))
    }

    /// L'instant de `t` secondes entieres depuis 1970 ; `None` hors du calendrier.
    pub(crate) fn de_secondes(t: i64) -> Option<Moment> {
        Moment::de_nanos(t as i128 * NANOS)
    }

    /// L'instant d'une duree depuis 1970 (la montre, la date d'un fichier), a la nanoseconde ; `avant_1970` : avant.
    pub fn de_duree(d: std::time::Duration, avant_1970: bool) -> Option<Moment> {
        let ns = d.as_nanos() as i128;
        Moment::de_nanos(if avant_1970 { -ns } else { ns })
    }

    /// L'instant `t` que le systeme date (la date d'un fichier : `disque::fichiers::mtime`) ; `None` hors du calendrier. Une
    /// date d'avant 1970 compte en secondes negatives.
    pub fn du_systeme(t: std::time::SystemTime) -> Option<Moment> {
        match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => Moment::de_duree(d, false),
            Err(avant_1970) => Moment::de_duree(avant_1970.duration(), true),
        }
    }

    /// L'instant de `jour` a l'heure `heure`, heure de Paris ; `None` hors du calendrier.
    pub fn a_paris(jour: Jour, heure: HeureDuJour) -> Option<Moment> {
        Moment::a_paris_a_la_seconde(jour, heure, 0)
    }

    /// L'instant de `jour` a l'heure `heure` et `seconde` secondes (de 0 a 59, lues d'une piece qui les ecrit), heure de
    /// Paris ; `None` pour une seconde hors de la minute, ou hors du calendrier.
    pub(crate) fn a_paris_a_la_seconde(jour: Jour, heure: HeureDuJour, seconde: i64) -> Option<Moment> {
        if !(0..60).contains(&seconde) {
            return None;
        }
        let m = i64::from(heure.0);
        Moment::a_paris_hms(jour, m / 60, m % 60, seconde)
    }

    /// LA DERNIERE SECONDE DE `jour` a Paris (23:59:59) : la fin comprise d'une plage de jours ; `None` hors du
    /// calendrier.
    pub fn derniere_seconde_a_paris(jour: Jour) -> Option<Moment> {
        Moment::a_paris_hms(jour, 23, 59, 59)
    }

    /// L'instant de `jour` a `heure:minute:seconde`, heure de Paris ; `None` hors du calendrier.
    fn a_paris_hms(jour: Jour, heure: i64, minute: i64, seconde: i64) -> Option<Moment> {
        let local = (jour.ordinal() - 719_163) * 86_400 + heure * 3_600;
        // Le decalage de Paris a cet instant : celui de l'instant local lu comme UTC, corrige une fois (un changement
        // d'heure ne tombe jamais a l'heure d'un pas).
        let approx = local - decalage_brut(local)?.secondes();
        Moment::de_secondes(local - decalage_brut(approx)?.secondes() + minute * 60 + seconde)
    }

    /// Les secondes entieres depuis 1970 (l'instant arrondi a la seconde d'avant).
    pub(crate) fn entieres(self) -> i64 {
        self.0.div_euclid(NANOS) as i64
    }

    /// Les nanosecondes passees depuis la seconde entiere (`entieres`), de 0 a 999 999 999.
    pub fn nanosecondes(self) -> u32 {
        self.0.rem_euclid(NANOS) as u32
    }

    /// L'instant arrondi a la microseconde la plus proche (au pair a egalite) : la montre ne dit pas plus fin.
    /// Les bornes du calendrier sont des secondes entieres : l'arrondi y reste.
    pub fn a_la_microseconde(self) -> Moment {
        let us = self.0.div_euclid(1_000);
        let reste = self.0.rem_euclid(1_000);
        let us = if reste > 500 || (reste == 500 && us % 2 != 0) { us + 1 } else { us };
        Moment(us * 1_000)
    }

    /// `d` plus tard, a la nanoseconde ; `None` hors du calendrier.
    pub fn plus_duree(self, d: std::time::Duration) -> Option<Moment> {
        Moment::de_nanos(self.0 + d.as_nanos() as i128)
    }

    /// `d` plus tot, a la nanoseconde ; `None` hors du calendrier.
    pub fn moins_duree(self, d: std::time::Duration) -> Option<Moment> {
        Moment::de_nanos(self.0 - d.as_nanos() as i128)
    }

    /// La duree de `avant` a cet instant ; `None` si `avant` est apres.
    pub fn depuis(self, avant: Moment) -> Option<std::time::Duration> {
        let ns = self.0.checked_sub(avant.0).filter(|ns| *ns >= 0)?;
        Some(std::time::Duration::new((ns / NANOS) as u64, (ns % NANOS) as u32))
    }

    /// LA GRAINE DES ALEAS EN SUITE FIXE (`temps::aleas`) : les 64 bits du nombre binaire IEEE 754 (double precision) le
    /// plus proche de ses secondes (au pair a egalite), calcules en entiers. Les scenarios enregistres et les fictives
    /// tirent leurs aleas de cette graine : un nom de courriel joue, un code de signature, en dependent.
    pub fn graine(self) -> u64 {
        if self.0 == 0 {
            return 0;
        }
        let signe = if self.0 < 0 { 1u64 << 63 } else { 0 };
        let a = self.0.unsigned_abs();
        // `a << k` est entre 2^82 et 2^83 : son quotient par 10^9 tient entre 2^52 et 2^53,6, la mantisse a peu pres.
        let mut k = 83 - (128 - a.leading_zeros()) as i32;
        let decale = |k: i32| if k >= 0 { a << k } else { a >> -k };
        let mut q = decale(k) / NANOS as u128;
        if q >= 1 << 53 {
            k -= 1;
            q = decale(k) / NANOS as u128;
        }
        // `a` tient sous 2^69 (l'an 9999) : `k` reste positif, rien ne se perd au decalage.
        let reste = decale(k) % NANOS as u128;
        if 2 * reste > NANOS as u128 || (2 * reste == NANOS as u128 && q % 2 == 1) {
            q += 1;
        }
        if q == 1 << 53 {
            q = 1 << 52;
            k -= 1;
        }
        let exposant = (52 - k + 1023) as u64;
        signe | exposant << 52 | (q as u64 - (1 << 52))
    }

    /// L'instant tel qu'un fichier l'ecrit (`lu` le relit) : ses secondes depuis 1970, en nombre a virgule (`1767600000.0`,
    /// `1793606401.2339187`), sans zero en queue de la fraction.
    pub fn ecrit(self) -> String {
        let fraction = format!("{:09}", self.nanosecondes());
        let fraction = fraction.trim_end_matches('0');
        format!("{}.{}", self.entieres(), if fraction.is_empty() { "0" } else { fraction })
    }

    /// L'instant d'un nombre de secondes ecrit (`1767600000`, `1793606401.2339187`, `1.7676e9`), exact, arrondi a la
    /// nanoseconde (au pair a egalite) ; `None` s'il ne se lit pas ou sort du calendrier.
    pub(crate) fn lu(texte: &str) -> Option<Moment> {
        let d = crate::ecriture::decouper(texte)?;
        let moins = d.moins;
        let chiffres = d.chiffres.trim_start_matches('0');
        // La valeur vaut `chiffres` x 10^puissance nanosecondes ; 10^39 ne tient plus sur 128 bits.
        let puissance = d.exposant.checked_sub((d.chiffres.len() - d.entiers) as i64)?.checked_add(9)?;
        if puissance.unsigned_abs() > 38 {
            return None;
        }
        let mut n: i128 = 0;
        for c in chiffres.bytes() {
            n = n.checked_mul(10)?.checked_add(i128::from(c - b'0'))?;
        }
        let ns = if puissance >= 0 {
            n.checked_mul(10i128.pow(puissance as u32))?
        } else {
            let diviseur = 10i128.pow(puissance.unsigned_abs() as u32);
            let (q, r) = (n / diviseur, n % diviseur);
            if r > diviseur - r || (r == diviseur - r && q % 2 == 1) { q + 1 } else { q }
        };
        Moment::de_nanos(if moins { -ns } else { ns })
    }

    /// Le jour de Paris de cet instant (l'instant arrondi a la seconde d'avant).
    pub fn jour_de_paris(self) -> Jour {
        dans_le_calendrier((self.entieres() + decalage(self).secondes()).div_euclid(86_400))
    }

    /// Le jour UTC de cet instant.
    pub fn jour_utc(self) -> Jour {
        dans_le_calendrier(self.entieres().div_euclid(86_400))
    }


    /// L'instant a la seconde : arrondi a la microseconde (la montre ne dit pas plus fin), puis tronque a la seconde. Le
    /// decalage de Paris est d'heures entieres : la seconde de Paris tombe sur la seconde UTC.
    pub fn a_la_seconde(self) -> Moment {
        Moment(self.a_la_microseconde().entieres() as i128 * NANOS)
    }

    /// L'instant a la minute : comme `a_la_seconde`, puis tronque a la minute (de Paris comme d'UTC : le decalage est
    /// d'heures entieres).
    pub fn a_la_minute(self) -> Moment {
        let s = self.a_la_microseconde().entieres();
        Moment((s - s.rem_euclid(60)) as i128 * NANOS)
    }

    /// « 12/09/2026 à 18:18 » : le jour et l'heure de Paris, a la minute, tels que l'ecran les dit.
    pub fn dit(self) -> String {
        let (jour, reste) = ecrit::local(self);
        format!("{} à {:02}:{:02}", jour.jj_mm_aaaa(), reste / 3_600, (reste % 3_600) / 60)
    }

    /// Les secondes passees depuis minuit de Paris, ce jour-la (l'instant arrondi a la seconde d'avant, comme
    /// `jour_de_paris`).
    pub(crate) fn seconde_du_jour_de_paris(self) -> i64 {
        (self.entieres() + decalage(self).secondes()).rem_euclid(86_400)
    }

    /// L'heure de Paris de cet instant, a la minute (arrondi a la microseconde, puis tronque).
    pub fn heure_de_paris(self) -> HeureDuJour {
        // La seconde du jour est de 0 a 86 399 : sa minute est de 0 a 1 439.
        HeureDuJour((ecrit::local(self).1 / 60) as u32)
    }
}

/// L'HEURE DU JOUR (« Le glossaire ») : un point dans le jour, a la minute, heure de Paris : la minute depuis minuit, de
/// 00:00 a 23:59 (l'heure limite de la DSN, midi ; l'heure d'embauche que la DPAE porte ; minuit, l'heure presumee
/// de connaissance d'un accident). « Jusqu'a minuit » est le debut du jour suivant. Une heure qu'un texte ou l'editeur
/// fixe s'ecrit `HeureDuJour::a` (`MIDI`, `MINUIT`) ; une heure lue d'une piece, `lue` ; elle s'ecrit `HH:MM` (son
/// `Display`, sa serde) et se dit dans une phrase (`dite` : « à midi », « à minuit », « à 09:30 »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeureDuJour(u32);

impl HeureDuJour {
    /// Minuit, le debut du jour.
    pub const MINUIT: HeureDuJour = HeureDuJour(0);
    /// Midi.
    pub const MIDI: HeureDuJour = HeureDuJour(12 * 60);

    /// `heure` h `minute`, qu'un texte ou l'editeur fixe : un litteral du code, evalue a la compilation (`const {
    /// HeureDuJour::a(9, 30) }`), qui ne compile pas hors du jour.
    pub const fn a(heure: u32, minute: u32) -> HeureDuJour {
        assert!(heure < 24 && minute < 60, "une heure du jour est de 00:00 à 23:59");
        HeureDuJour(heure * 60 + minute)
    }

    /// L'heure `heure:minute` lue d'une piece ou d'une saisie, a sa porte ; `None` hors de 00:00 a 23:59.
    pub(crate) fn lue(heure: i64, minute: i64) -> Option<HeureDuJour> {
        ((0..24).contains(&heure) && (0..60).contains(&minute)).then_some(HeureDuJour((heure * 60 + minute) as u32))
    }

    /// L'HEURE DANS UNE PHRASE : « à midi », « à minuit », « à 09:30 ».
    pub fn dite(self) -> String {
        match self {
            HeureDuJour::MIDI => "à midi".to_string(),
            HeureDuJour::MINUIT => "à minuit".to_string(),
            h => format!("à {}", h),
        }
    }

    /// L'HEURE QU'UNE CHARGE SAISIT, sa seule lecture : `H:M`, un ou deux chiffres de chaque cote, sans ses blancs autour,
    /// de 00:00 a 23:59 ; `None` sinon.
    fn saisie(texte: &str) -> Option<HeureDuJour> {
        let (a, b) = texte.trim().split_once(':')?;
        let nombre = |t: &str| (!t.is_empty() && t.len() <= 2 && t.bytes().all(|c| c.is_ascii_digit())).then(|| t.bytes().fold(0i64, |n, c| n * 10 + i64::from(c - b'0')));
        HeureDuJour::lue(nombre(a)?, nombre(b)?)
    }

    /// Le texte `texte` d'une case dans sa forme, avant d'etre lu : « 8h30 », « 8 h », « 8 », « 08.30 », « midi » et
    /// « minuit » sont `HH:MM` ; ce qui n'est pas une heure reste tel quel, et se refuse (`faute`).
    pub fn rangee(texte: &str) -> String {
        let serre: String = texte.to_lowercase().chars().filter(|&c| !crate::texte::blanc(c)).collect();
        let lue = match serre.as_str() {
            "midi" => Some(HeureDuJour::MIDI),
            "minuit" => Some(HeureDuJour::MINUIT),
            _ => {
                let deux_points = serre.trim_end_matches('h').replace(['h', '.'], ":");
                HeureDuJour::saisie(&if deux_points.contains(':') { deux_points } else { format!("{}:00", deux_points) })
            }
        };
        match lue {
            Some(h) => h.to_string(),
            None => texte.to_string(),
        }
    }

    /// Ce qui refuse `texte` a la saisie ; rien pour un texte vide (la case vide s'ecrit nulle).
    pub fn faute(texte: &str) -> Option<String> {
        (!texte.is_empty() && HeureDuJour::saisie(texte).is_none())
            .then(|| format!("Heure {} illisible : 08:30, de 00:00 à 23:59.", crate::date::repr_texte(texte)))
    }
}

/// `HH:MM`, son ecriture.
impl std::fmt::Display for HeureDuJour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl serde::Serialize for HeureDuJour {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// Lue de `HH:MM`, et de rien d'autre ; une saisie se range d'abord (`rangee`).
impl<'de> serde::Deserialize<'de> for HeureDuJour {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<HeureDuJour, D::Error> {
        let t = crate::forme::range_si_saisi(<String as serde::Deserialize>::deserialize(d)?, HeureDuJour::rangee);
        let lue = match ecrit::morceaux(&t, 5, [(0, 2), (2, 3), (3, 5)]) {
            Some([h, ":", m]) => match (ecrit::chiffres(h), ecrit::chiffres(m)) {
                (Some(heure), Some(minute)) => HeureDuJour::lue(heure, minute),
                _ => None,
            },
            _ => None,
        };
        lue.ok_or_else(|| serde::de::Error::custom(format!("{} n'est pas une heure HH:MM", crate::date::repr_texte(&t))))
    }
}

/// L'heure qu'un texte fixe : « 12h », « midi », « minuit ».
impl crate::valeur_de_texte::ValeurDeTexte for HeureDuJour {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<HeureDuJour, D::Error> {
        <HeureDuJour as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let mots = || texte.split(|c: char| !c.is_alphanumeric());
        match *self {
            HeureDuJour::MIDI => mots().any(|m| m == "midi"),
            HeureDuJour::MINUIT => mots().any(|m| m == "minuit"),
            HeureDuJour(minutes) => minutes % 60 == 0 && mots().any(|m| m == format!("{}h", minutes / 60)),
        }
    }
}

/// UN DELAI EN HEURES, dimanches et jours feries non compris (« Le glossaire » ; CSS R. 441-3 : la declaration d'un
/// accident du travail, quarante-huit heures). Ce n'est ni une quantite d'heures de travail, ni une duree mesuree : il
/// court sur le calendrier des jours ouvrables (du lundi au samedi, moins les feries qu'on lui donne) et ne devient un
/// instant que par lui (`heures_apres`). Un fichier le dit en nombre d'heures, lu en lui a sa porte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelaiEnHeures(u32);

impl DelaiEnHeures {
    /// CE DELAI COMPTE DE `depart` A L'HEURE `a`, dimanches et feries (`feries`) non compris : le jour et l'heure ou il
    /// expire ; a la fin d'un jour, minuit du lendemain. Un depart un jour qui ne compte pas court des minuit du premier
    /// jour qui compte.
    pub fn heures_apres(self, depart: Jour, a: HeureDuJour, feries: impl Fn(crate::mois::Annee) -> crate::echec::R<crate::feries::Jours>) -> crate::echec::R<(Jour, HeureDuJour)> {
        let compte = |j: Jour| -> crate::echec::R<bool> { Ok(crate::date::hors_de_la_semaine(j, crate::date::Semaine::DuLundiAuSamedi, &feries)?.is_none()) };
        let (mut j, mut m) = (depart, a.0);
        while !compte(j)? {
            j = j.plus_jours(1)?;
            m = 0;
        }
        let mut reste = self.0 * 60;
        loop {
            let dans_ce_jour = 1_440 - m;
            if reste < dans_ce_jour {
                return Ok((j, HeureDuJour(m + reste)));
            }
            if reste == dans_ce_jour {
                return Ok((j.plus_jours(1)?, HeureDuJour::MINUIT));
            }
            reste -= dans_ce_jour;
            j = j.plus_jours(1)?;
            while !compte(j)? {
                j = j.plus_jours(1)?;
            }
            m = 0;
        }
    }
}

impl std::fmt::Display for DelaiEnHeures {
    /// « 48 heures ».
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} heures", self.0)
    }
}

impl crate::valeur_de_texte::ValeurDeTexte for DelaiEnHeures {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DelaiEnHeures, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(DelaiEnHeures)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        crate::valeur_de_texte::des_heures_dites_dans(texte, self.0)
    }
}

/// L'INSTANT QU'ECRIT L'EN-TETE `Date` D'UN COURRIEL (RFC 5322), ou `None` quand il est illisible (ou hors du
/// calendrier) : la lecture du format `piece::format::DateRfc5322`.
///
/// `-0000` est une heure UT, comme `+0000` : la RFC 5322, § 3.3 (`atelier/reference/sources/ietf/LISEZ-MOI.md`), ne lui
/// retire que l'information sur le fuseau LOCAL de l'expediteur ; un nom de fuseau inconnu (`CEST`) et une zone
/// militaire valent `-0000` (§ 4.3). Un en-tete sans fuseau se lit comme une heure de Paris : une INFERENCE du moteur,
/// pas un texte. La RFC exige la zone (`time = time-of-day zone`, l. 808 ; `obs-zone`, l. 1838) et laisse a
/// l'implementation ce qu'elle fait d'une forme qu'elle ne decrit pas, pourvu qu'elle ne perde pas le message (§ 4,
/// l. 1711-1718 : « It is up to the implementation to deal with messages robustly »). Un champ hors
/// limites (31 fevrier, 24 h, 60 s, decalage de 24 h) est illisible.
pub fn date_rfc5322(brut: &str) -> Option<Moment> {
    let (an, mois, jour, h, mi, s, decalage) = champs_rfc5322(brut)?;
    let (an, mois, jour) = match (i32::try_from(an), u32::try_from(mois), u32::try_from(jour)) {
        (Ok(a), Ok(m), Ok(j)) => (a, m, j),
        // Un champ hors de ce qu'une date peut porter : l'en-tete est illisible.
        _ => return None,
    };
    let j = Jour::nouveau(an, mois, jour)?;
    if !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..60).contains(&s) {
        return None;
    }
    match decalage {
        // L'heure de Paris telle qu'ecrite : une heure qui n'existe pas a Paris (l'heure sautee du passage a l'ete) est
        // illisible.
        None => {
            let instant = Moment::a_paris_a_la_seconde(j, HeureDuJour::lue(h, mi)?, s)?;
            (instant.jour_de_paris() == j && instant.seconde_du_jour_de_paris() == h * 3_600 + mi * 60 + s).then_some(instant)
        }
        Some(d) => {
            // `timezone(timedelta(seconds=d))` : strictement entre -24 h et 24 h.
            if d.abs() >= 86_400 {
                return None;
            }
            let t = (j.ordinal() - 719_163) * 86_400 + h * 3_600 + mi * 60 + s - d;
            Moment::de_secondes(t)
        }
    }
}

/// Les mois en anglais d'un en-tete `Date` (les abreges, puis les noms entiers).
const MOIS_RFC5322: [&str; 24] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec", "january", "february", "march", "april", "may", "june",
    "july", "august", "september", "october", "november", "december",
];

/// Les champs d'un en-tete `Date` : (an, mois, jour, heure, minute, seconde, decalage en secondes ou `None`). Chacun un
/// entier signe en chiffres ASCII (ni autres ecritures de chiffres, ni `_`).
fn champs_rfc5322(donnees: &str) -> Option<(i64, i64, i64, i64, i64, i64, Option<i64>)> {
    let entier = crate::num::entier_signe;
    let mut d: Vec<String> = donnees.split(crate::texte::blanc).filter(|x| !x.is_empty()).map(String::from).collect();
    if d.is_empty() {
        return None;
    }
    const JOURS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    if d[0].ends_with(',') || JOURS.contains(&d[0].to_lowercase().as_str()) {
        d.remove(0);
    } else if let Some(i) = d[0].rfind(',') {
        d[0] = d[0][i + 1..].to_string();
    }
    if d.len() == 3 {
        let morceaux: Vec<String> = d[0].split('-').map(String::from).collect();
        if morceaux.len() == 3 {
            let reste: Vec<String> = d[1..].to_vec();
            d = morceaux.into_iter().chain(reste).collect();
        }
    }
    if d.len() == 4 {
        let s = d[3].clone();
        let i = s.find('+').or_else(|| s.find('-'));
        match i {
            Some(i) if i > 0 => {
                d.truncate(3);
                d.push(s[..i].to_string());
                d.push(s[i..].to_string());
            }
            _ => d.push(String::new()),
        }
    }
    if d.len() < 5 {
        return None;
    }
    d.truncate(5);
    let (mut dd, mut mm, mut yy, mut tm, mut tz) = (d[0].clone(), d[1].clone(), d[2].clone(), d[3].clone(), d[4].clone());
    if dd.is_empty() || mm.is_empty() || yy.is_empty() {
        return None;
    }
    mm = mm.to_lowercase();
    if !MOIS_RFC5322.contains(&mm.as_str()) {
        let ancien = dd.clone();
        dd = mm.clone();
        mm = ancien.to_lowercase();
        if !MOIS_RFC5322.contains(&mm.as_str()) {
            return None;
        }
    }
    let mut mois = MOIS_RFC5322.iter().position(|m| *m == mm)? as i64 + 1;
    if mois > 12 {
        mois -= 12;
    }
    if dd.ends_with(',') {
        dd.pop();
    }
    if yy.find(':').is_some_and(|i| i > 0) {
        std::mem::swap(&mut yy, &mut tm);
    }
    if yy.ends_with(',') {
        yy.pop();
        if yy.is_empty() {
            return None;
        }
    }
    if !yy.chars().next().is_some_and(crate::texte::est_chiffre) {
        std::mem::swap(&mut yy, &mut tz);
    }
    if tm.ends_with(',') {
        tm.pop();
    }
    let t: Vec<&str> = tm.split(':').collect();
    let (hh, mi, ss): (String, String, String) = match t.len() {
        2 => (t[0].into(), t[1].into(), "0".into()),
        3 => (t[0].into(), t[1].into(), t[2].into()),
        1 if t[0].contains('.') => {
            let p: Vec<&str> = t[0].split('.').collect();
            match p.len() {
                2 => (p[0].into(), p[1].into(), "0".into()),
                3 => (p[0].into(), p[1].into(), p[2].into()),
                _ => return None,
            }
        }
        _ => return None,
    };
    let (mut an, jour, heure, minute, seconde) = (entier(&yy)?, entier(&dd)?, entier(&hh)?, entier(&mi)?, entier(&ss)?);
    if an < 100 {
        an += if an > 68 { 1900 } else { 2000 };
    }
    let tz = tz.to_uppercase();
    let nommes: [(&str, i64); 14] = [
        ("UT", 0), ("UTC", 0), ("GMT", 0), ("Z", 0), ("AST", -400), ("ADT", -300), ("EST", -500), ("EDT", -400), ("CST", -600), ("CDT", -500), ("MST", -700),
        ("MDT", -600), ("PST", -800), ("PDT", -700),
    ];
    // Un nom de fuseau que cette table ne connait pas (« CEST »), ou une zone militaire d'une lettre : RFC 5322, § 4.3,
    // « SHOULD be considered equivalent to "-0000" » -- une heure UT (§ 3.3). Sans fuseau, ou avec un commentaire seul
    // (« (CEST) »), `None` : l'heure de Paris, une inference du moteur que la RFC laisse a l'implementation (§ 4,
    // l. 1711-1718 ; `atelier/reference/sources/ietf/LISEZ-MOI.md`).
    let decalage: Option<i64> = match nommes.iter().find(|(n, _)| *n == tz) {
        Some((_, v)) => Some(*v),
        None if !tz.is_empty() && tz.bytes().all(|b| b.is_ascii_alphabetic()) => Some(0),
        None => entier(&tz),
    };
    let decalage = decalage.map(|v| {
        if v == 0 {
            0
        } else {
            let (signe, v) = if v < 0 { (-1, -v) } else { (1, v) };
            signe * ((v / 100) * 3600 + (v % 100) * 60)
        }
    });
    Some((an, mois, jour, heure, minute, seconde, decalage))
}

/// LES ECRITURES D'UN INSTANT : une facon d'ecrire n'est pas un type. Chaque forme de fichier dit la sienne par un
/// attribut serde (`#[serde(with = "socle::paris::ecrit::seconde")]`, `…::option` pour un `Option<Moment>` : absent ou
/// `null`, `None`), ou l'ecrit par `ecrit::<forme>::texte`. Une heure de Paris se lit champ a champ, l'instant se
/// construit (`Moment::a_paris`), puis se reecrit : s'il ne redonne pas le texte lu, la lecture rend `None`. Une heure
/// qui n'existe pas a Paris (l'heure sautee du passage a l'heure d'ete, directive 2000/84/CE, art. 2) se refuse ainsi ;
/// l'heure doublee du passage a l'heure d'hiver (art. 3) se relit a l'identique.
pub mod ecrit {
    use super::{local_arrondi, Moment};
    use crate::date::Jour;

    /// Le jour et la seconde du jour de l'heure de Paris d'un instant (arrondi a la microseconde, puis tronque).
    pub(super) fn local(m: Moment) -> (Jour, i64) {
        let l = local_arrondi(m);
        (super::dans_le_calendrier(l.div_euclid(86_400)), l.rem_euclid(86_400))
    }

    /// L'HEURE ET LA MINUTE DE PARIS d'un instant (`Moment::seconde_du_jour_de_paris`), chacune sur deux chiffres,
    /// separees par `entre` (« 16:28 », « 1628 ») : l'heure d'un enregistrement dite a l'ecran, une zone d'une norme (la
    /// DPAE), la marque d'un fichier.
    pub fn heure_minute(m: Moment, entre: &str) -> String {
        let s = m.seconde_du_jour_de_paris();
        format!("{:02}{}{:02}", s / 3_600, entre, s / 60 % 60)
    }

    /// L'heure, la minute et la seconde de Paris d'un instant, separees par `entre` (« 16:28:05 », « 162805 ») : l'en-tete
    /// `Date` d'un courriel (RFC 5322, 3.3), le nom d'un courriel ecrit.
    pub fn heure_minute_seconde(m: Moment, entre: &str) -> String {
        format!("{}{}{:02}", heure_minute(m, entre), entre, m.seconde_du_jour_de_paris() % 60)
    }

    /// EN CENTIEMES DE SECONDE DEPUIS 1970, l'instant tronque au centieme d'avant, en chiffres : la part de l'instant dans
    /// un identifiant de courriel neuf (`Message-ID`, `envois::envoi::nouveau_message_id`).
    pub fn centiemes(m: Moment) -> String {
        m.0.div_euclid(10_000_000).to_string()
    }

    /// LA DATE ET L'HEURE DOS de Paris d'un instant, a la seconde paire d'avant (l'horodatage d'un fichier d'une archive
    /// zip, PKWARE APPNOTE 4.4.6) : `(date, heure)` ; `None` hors des annees 1980 a 2107, que le format ne dit pas.
    pub fn dos(m: Moment) -> Option<(u16, u16)> {
        let (j, s) = (m.jour_de_paris(), m.seconde_du_jour_de_paris());
        if !(1980..2108).contains(&j.an) {
            return None;
        }
        let date = (((j.an - 1980) as u16) << 9) | ((j.mois as u16) << 5) | j.jour as u16;
        let heure = (((s / 3_600) as u16) << 11) | (((s / 60 % 60) as u16) << 5) | (s % 60 / 2) as u16;
        Some((date, heure))
    }

    /// LA DATE D'UN COURRIEL, heure de Paris (RFC 5322, § 3.3, `date-time` ;
    /// `atelier/reference/sources/ietf/ietf-rfc5322-internet-message-format-20081001.txt`) : « Tue, 17 Nov 2026
    /// 14:05:09 +0100 », le jour de la semaine et le mois en anglais, le decalage sur l'UTC en `+HHMM` ou `-HHMM`.
    pub fn rfc5322(m: Moment) -> String {
        const JOURS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        const MOIS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let j = m.jour_de_paris();
        let d = super::decalage(m).minutes();
        format!(
            "{}, {:02} {} {:04} {} {}{:02}{:02}",
            JOURS[j.jour_de_la_semaine() as usize],
            j.jour,
            MOIS[j.mois as usize - 1],
            j.an,
            heure_minute_seconde(m, ":"),
            if d < 0 { '-' } else { '+' },
            d.abs() / 60,
            d.abs() % 60
        )
    }

    /// Le jour et la seconde du jour UTC d'un instant (arrondi a la microseconde, puis tronque).
    fn utc(m: Moment) -> (Jour, i64) {
        let s = m.a_la_microseconde().entieres();
        (super::dans_le_calendrier(s.div_euclid(86_400)), s.rem_euclid(86_400))
    }

    /// Des chiffres ASCII seuls, au plus quatre : leur valeur se compte, sans lecture qui puisse echouer.
    pub(super) fn chiffres(t: &str) -> Option<i64> {
        (!t.is_empty() && t.len() <= 4 && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.bytes().fold(0i64, |n, b| n * 10 + i64::from(b - b'0')))
    }

    /// L'instant d'une heure de Paris ecrite champ a champ (`an`, `mois`, `jour`, `heure`, `minute`, `seconde`), relu par
    /// `texte` : `None` si un champ ne se lit pas, si l'heure n'existe pas a Paris, ou si l'ecriture ne redonne pas `lu`.
    fn de_paris(champs: [&str; 6], texte: fn(Moment) -> String, lu: &str) -> Option<Moment> {
        let [an, mois, jour, heure, minute, seconde] = champs;
        let jour = Jour::nouveau(chiffres(an)? as i32, chiffres(mois)? as u32, chiffres(jour)? as u32)?;
        let m = Moment::a_paris_hms(jour, chiffres(heure)?, chiffres(minute)?, chiffres(seconde)?)?;
        (texte(m) == lu).then_some(m)
    }

    /// Les morceaux `[a..b]` d'un texte ASCII de `n` octets ; `None` sinon.
    pub(super) fn morceaux<const K: usize>(t: &str, n: usize, bornes: [(usize, usize); K]) -> Option<[&str; K]> {
        if t.len() != n || !t.is_ascii() {
            return None;
        }
        Some(bornes.map(|(a, b)| &t[a..b]))
    }

    /// Le `serialize` et le `deserialize` d'une ecriture en texte (`texte`, `lu`), et ceux de son `Option` (`option`).
    macro_rules! en_texte {
        ($message:literal) => {
            /// L'instant ecrit dans cette forme.
            pub fn serialize<S: serde::Serializer>(m: &Moment, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(&texte(*m))
            }

            /// L'instant lu dans cette forme, et elle seule.
            pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Moment, D::Error> {
                let s = <String as serde::Deserialize>::deserialize(d)?;
                lu(&s).ok_or_else(|| serde::de::Error::custom(format!($message, crate::date::repr_texte(&s))))
            }

            /// Un `Option<Moment>` dans cette forme : `null`, `None` ; une cle absente ne se lit `None` que si le champ porte
            /// `#[serde(default)]` (un champ omis quand il est vide).
            pub mod option {
                use super::Moment;

                pub fn serialize<S: serde::Serializer>(m: &Option<Moment>, s: S) -> Result<S::Ok, S::Error> {
                    match m {
                        Some(m) => s.serialize_some(&super::texte(*m)),
                        None => s.serialize_none(),
                    }
                }

                pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Moment>, D::Error> {
                    match <Option<String> as serde::Deserialize>::deserialize(d)? {
                        Some(s) => super::lu(&s).map(Some).ok_or_else(|| serde::de::Error::custom(format!($message, crate::date::repr_texte(&s)))),
                        None => Ok(None),
                    }
                }
            }
        };
    }

    /// `AAAA-MM-JJTHH:MM:SS`, heure de Paris : l'instant d'un geste (la saisie d'un imprevu, la validation d'une
    /// version, le depart d'un envoi, une ligne de journal).
    pub mod seconde {
        use super::Moment;

        pub fn texte(m: Moment) -> String {
            let (j, r) = super::local(m);
            format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", j.an, j.mois, j.jour, r / 3_600, (r % 3_600) / 60, r % 60)
        }

        pub(crate) fn lu(t: &str) -> Option<Moment> {
            let c = super::morceaux(t, 19, [(0, 4), (5, 7), (8, 10), (11, 13), (14, 16), (17, 19)])?;
            super::de_paris(c, texte, t)
        }

        en_texte!("{} n'est pas un instant AAAA-MM-JJTHH:MM:SS");
    }

    /// `AAAA-MM-JJTHH:MM`, heure de Paris : la pose d'un secret dans le coffre, la fin d'une seance.
    pub mod minute {
        use super::Moment;

        pub fn texte(m: Moment) -> String {
            let (j, r) = super::local(m);
            format!("{:04}-{:02}-{:02}T{:02}:{:02}", j.an, j.mois, j.jour, r / 3_600, (r % 3_600) / 60)
        }

        pub(crate) fn lu(t: &str) -> Option<Moment> {
            let [a, m, j, h, mi] = super::morceaux(t, 16, [(0, 4), (5, 7), (8, 10), (11, 13), (14, 16)])?;
            super::de_paris([a, m, j, h, mi, "0"], texte, t)
        }

        en_texte!("{} n'est pas un instant AAAA-MM-JJTHH:MM");
    }

    /// `AAAA-MM-JJ HH:MM`, heure de Paris, une espace entre le jour et l'heure : la saisie d'un imprevu, de la
    /// connaissance d'un arret.
    pub mod saisie {
        use super::Moment;

        pub fn texte(m: Moment) -> String {
            let (j, r) = super::local(m);
            format!("{:04}-{:02}-{:02} {:02}:{:02}", j.an, j.mois, j.jour, r / 3_600, (r % 3_600) / 60)
        }

        pub(crate) fn lu(t: &str) -> Option<Moment> {
            let [a, m, j, h, mi] = super::morceaux(t, 16, [(0, 4), (5, 7), (8, 10), (11, 13), (14, 16)])?;
            super::de_paris([a, m, j, h, mi, "0"], texte, t)
        }

        en_texte!("{} n'est pas une heure AAAA-MM-JJ HH:MM");
    }

    /// `JJ/MM/AAAA HH:MM`, heure de Paris : l'heure d'un passage de l'ouverture, que le bandeau montre.
    pub mod francaise {
        use super::Moment;

        pub fn texte(m: Moment) -> String {
            let (j, r) = super::local(m);
            format!("{} {:02}:{:02}", j.jj_mm_aaaa(), r / 3_600, (r % 3_600) / 60)
        }

        pub(crate) fn lu(t: &str) -> Option<Moment> {
            let [j, m, a, h, mi] = super::morceaux(t, 16, [(0, 2), (3, 5), (6, 10), (11, 13), (14, 16)])?;
            super::de_paris([a, m, j, h, mi, "0"], texte, t)
        }

        en_texte!("{} n'est pas une heure JJ/MM/AAAA HH:MM");
    }

    /// `AAAA-MM-JJTHH:MMZ`, en UTC : l'heure ou le serveur du filet a releve la reponse a un retour (`iso` de
    /// `infra/filet/filet_serveur.py`, `FORMAT = "%Y-%m-%dT%H:%M"` suivi de `Z`).
    pub mod minute_utc {
        use super::Moment;

        pub fn texte(m: Moment) -> String {
            let (j, r) = super::utc(m);
            format!("{:04}-{:02}-{:02}T{:02}:{:02}Z", j.an, j.mois, j.jour, r / 3_600, (r % 3_600) / 60)
        }

        pub(crate) fn lu(t: &str) -> Option<Moment> {
            let [a, m, j, h, mi] = super::morceaux(t, 17, [(0, 4), (5, 7), (8, 10), (11, 13), (14, 16)])?;
            let jour = crate::date::Jour::nouveau(super::chiffres(a)? as i32, super::chiffres(m)? as u32, super::chiffres(j)? as u32)?;
            let instant = Moment::de_secondes((jour.ordinal() - 719_163) * 86_400 + super::chiffres(h)? * 3_600 + super::chiffres(mi)? * 60)?;
            (texte(instant) == t).then_some(instant)
        }

        en_texte!("{} n'est pas une heure AAAA-MM-JJTHH:MMZ");

        /// L'heure d'une reponse, telle que le serveur du filet l'ecrit : `""` tant que l'editeur n'a pas repondu (`None`),
        /// sinon une minute UTC. Le `""` est un contrat avec les versions installees, qui le lisent en texte strict : le
        /// serveur ne change pas, et il se lit ici, a la porte, comme le cas qu'il nomme. `null` se refuse.
        pub fn vide_ou<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Moment>, D::Error> {
            let s = <String as serde::Deserialize>::deserialize(d)?;
            if s.is_empty() {
                return Ok(None);
            }
            lu(&s).map(Some).ok_or_else(|| serde::de::Error::custom(format!("{} n'est pas une heure AAAA-MM-JJTHH:MMZ", crate::date::repr_texte(&s))))
        }
    }

    /// `AAAAMMJJHHMMSS` : la date d'un depot que la plate-forme DSN liste (guide d'implementation de l'API DSN v6.8,
    /// « Date du dépôt », `depot.date`, format `yyyyMMddhhmmss`, [14,14] ;
    /// `atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.8-20260706.txt`). Le guide ne
    /// dit pas le fuseau ; lue comme l'heure de Paris (une inference).
    pub mod compacte {
        use super::Moment;

        pub fn texte(m: Moment) -> String {
            let (j, r) = super::local(m);
            format!("{:04}{:02}{:02}{:02}{:02}{:02}", j.an, j.mois, j.jour, r / 3_600, (r % 3_600) / 60, r % 60)
        }

        pub(crate) fn lu(t: &str) -> Option<Moment> {
            let c = super::morceaux(t, 14, [(0, 4), (4, 6), (6, 8), (8, 10), (10, 12), (12, 14)])?;
            super::de_paris(c, texte, t)
        }

        en_texte!("{} n'est pas un instant AAAAMMJJHHMMSS");
    }

    /// Un entier : les secondes de l'heure de Paris lue comme si c'etait de l'UTC (l'enregistrement d'un message).
    pub mod secondes_locales {
        use super::Moment;

        /// Les secondes locales de Paris de cet instant (arrondi a la microseconde, puis tronque).
        pub fn texte(m: Moment) -> String {
            nombre(m).to_string()
        }

        fn nombre(m: Moment) -> i64 {
            let (j, r) = super::local(m);
            (j.ordinal() - 719_163) * 86_400 + r
        }

        pub(crate) fn lu(local: i64) -> Option<Moment> {
            let jour = crate::date::Jour::depuis_jours_unix(local.div_euclid(86_400))?;
            let r = local.rem_euclid(86_400);
            let m = Moment::a_paris_hms(jour, r / 3_600, (r % 3_600) / 60, r % 60)?;
            (nombre(m) == local).then_some(m)
        }

        pub fn serialize<S: serde::Serializer>(m: &Moment, s: S) -> Result<S::Ok, S::Error> {
            s.serialize_i64(nombre(*m))
        }

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Moment, D::Error> {
            let t = <i64 as serde::Deserialize>::deserialize(d)?;
            lu(t).ok_or_else(|| serde::de::Error::custom(format!("{} s n'est pas une heure du calendrier (années 1 à 9999)", t)))
        }
    }

    /// UN JOUR ET SON HEURE EN DEUX CHAMPS : le jour `AAAA-MM-JJ` et l'heure de Paris `HH:MM`, facultative ; ensemble, un
    /// `InstantOuJour` (l'instant a la minute, ou le jour seul quand l'heure manque). La fiche de suivi des obligations
    /// d'un arret les ecrit ainsi (le jour et l'heure ou une obligation hors DSN a ete faite, ou la compagnie a connu
    /// l'arret ou l'accident), et ses routes les rendent ainsi. La forme qui les porte ecrit l'heure en `HeureDuJour`, et
    /// passe de ses deux champs a l'instant par `quand`, de l'instant a ses deux champs par `champs`.
    pub mod jour_et_heure {
        use super::super::{HeureDuJour, InstantOuJour, Moment};
        use crate::date::Jour;

        /// L'instant de `jour` a l'heure `heure`, ou le jour seul sans heure ; `None` si cette heure n'existe pas a Paris
        /// ce jour-la (l'heure sautee du passage a l'heure d'ete, directive 2000/84/CE, art. 2).
        pub fn quand(jour: Jour, heure: Option<HeureDuJour>) -> Option<InstantOuJour> {
            match heure {
                None => Some(InstantOuJour::Jour(jour)),
                Some(h) => a_la_minute(jour, h),
            }
        }

        /// L'instant de `jour` a l'heure `heure` (de Paris) ; `None` pour une heure qui n'existe pas a Paris ce jour-la.
        pub fn a_la_minute(jour: Jour, heure: HeureDuJour) -> Option<InstantOuJour> {
            let m = Moment::a_paris(jour, heure)?;
            (m.jour_de_paris() == jour && m.heure_de_paris() == heure).then_some(InstantOuJour::Instant(m))
        }

        /// L'heure (de Paris, a la minute) d'un instant ; `None` pour un jour seul.
        pub fn heure(q: InstantOuJour) -> Option<HeureDuJour> {
            match q {
                InstantOuJour::Jour(_) => None,
                InstantOuJour::Instant(m) => Some(m.heure_de_paris()),
            }
        }

        /// LE JOUR LIMITE D'UN INSTANT OU D'UN JOUR, celui que dit une echeance ou un butoir : son jour, ou, pour un instant
        /// a minuit, le jour d'avant (« jusqu'à minuit » finit ce jour-la). Ce jour existe toujours : le premier jour du
        /// calendrier commence a Paris avant le premier instant (`PREMIER`), aucun instant n'est donc a son minuit.
        pub fn jour_limite(q: InstantOuJour) -> Jour {
            match q {
                InstantOuJour::Instant(m) if m.heure_de_paris() == HeureDuJour::MINUIT => {
                    super::super::dans_le_calendrier(m.jour_de_paris().ordinal() - 719_163 - 1)
                }
                q => q.jour(),
            }
        }

        /// Les deux champs d'un instant ou d'un jour : son jour (de Paris) et, pour un instant, son heure a la minute.
        pub fn champs(q: InstantOuJour) -> (Jour, Option<HeureDuJour>) {
            match q {
                InstantOuJour::Jour(j) => (j, None),
                InstantOuJour::Instant(m) => (super::local(m).0, Some(m.heure_de_paris())),
            }
        }

        /// L'HEURE FACULTATIVE D'UNE CHARGE (`#[serde(default, deserialize_with = "…::saisie")]`) : absente ou nulle, aucune ;
        /// `""` ne dit rien et se refuse, comme tout texte d'une charge ; sinon l'heure rangee
        /// (`HeureDuJour::rangee`), ou son refus (`HeureDuJour::faute`).
        pub fn saisie<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<HeureDuJour>, D::Error> {
            let Some(t) = <Option<String> as serde::Deserialize>::deserialize(d)? else { return Ok(None) };
            if t.is_empty() {
                return Err(serde::de::Error::custom(crate::forme::RIEN_D_ECRIT));
            }
            let t = HeureDuJour::rangee(&t);
            match HeureDuJour::faute(&t) {
                Some(faute) => Err(serde::de::Error::custom(faute)),
                None => Ok(HeureDuJour::saisie(&t)),
            }
        }
    }
}

/// UN INSTANT ECRIT DANS UN FICHIER (un scenario) : ses secondes depuis 1970, un nombre a virgule (`ecrit`), lues
/// contre le calendrier (`lu`).
impl serde::Serialize for Moment {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        crate::forme::nombre_du_texte(&self.ecrit()).serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for Moment {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Moment, D::Error> {
        let t = crate::forme::nombre_en_texte(d)?;
        Moment::lu(&t).ok_or_else(|| serde::de::Error::custom(format!("{} s n'est pas un instant du calendrier (années 1 à 9999)", t)))
    }
}

/// L'INSTANT OU LE JOUR : l'instant d'un geste (un envoi, un pas de l'horloge, la reprise d'un certificat DPAE ou d'un
/// bilan qui dit son heure), ou le jour seul (la reprise d'un bilan qui ne dit que sa date de reception, un geste de
/// scenario dit d'un jour). Il s'ecrit `AAAA-MM-JJTHH:MM:SS` (l'heure de Paris, `ecrit::seconde`) ou `AAAA-MM-JJ`, et se
/// lit dans l'une de ces deux formes. L'ordre : par jour de Paris ; un jour seul avant les instants de ce jour ; puis par
/// instant.
///
/// Instant ou jour : l'instant d'un geste, ou le jour seul (un bilan qui ne dit que sa date, un geste de scénario dit
/// d'un jour, une obligation d'un arrêt dite faite ou une connaissance sans heure). Écrit en un champ
/// (`AAAA-MM-JJTHH:MM:SS` ou `AAAA-MM-JJ`), ou en deux, le jour et l'heure `HH:MM`
/// (`socle::paris::ecrit::jour_et_heure` : la fiche de suivi des obligations d'un arrêt et ce que ses routes rendent) ;
/// l'heure qu'une charge saisit (`H:M`, un ou deux chiffres) se lit à sa porte par `jour_et_heure::saisie` (les charges des obligations d'un arrêt).
/// Un instant à minuit est la fin du jour d'avant (« jusqu'à minuit ») : le jour qu'il dit se lit, à un seul endroit,
/// par `jour_et_heure::jour_limite`, pour le butoir d'une obligation (`routes::obligations::Obligation.butoir`) comme
/// pour une échéance du mois (`droit::echeances::Echeance.quand` : la DPAE et la remise du contrat, un jour seul ; le dépôt d'une DSN, midi ; son
/// annule-et-remplace, le minuit qui finit la veille, « avant le 14/12/2026 à minuit »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstantOuJour {
    Instant(Moment),
    Jour(Jour),
}

impl InstantOuJour {
    /// `AAAA-MM-JJTHH:MM:SS` ou `AAAA-MM-JJ`, et rien d'autre ; `None` sinon.
    pub(crate) fn lire(texte: &str) -> Option<InstantOuJour> {
        match ecrit::seconde::lu(texte) {
            Some(i) => Some(InstantOuJour::Instant(i)),
            None => crate::date::jour_iso(texte).filter(|j| j.iso() == texte).map(InstantOuJour::Jour),
        }
    }

    /// Son jour (de Paris).
    pub fn jour(self) -> Jour {
        match self {
            InstantOuJour::Instant(i) => i.jour_de_paris(),
            InstantOuJour::Jour(j) => j,
        }
    }

    /// Sa forme ecrite.
    pub fn iso(self) -> String {
        match self {
            InstantOuJour::Instant(i) => ecrit::seconde::texte(i),
            InstantOuJour::Jour(j) => j.iso(),
        }
    }

    /// Tel que l'ecran le dit : « 12/09/2026 à 18:18 », ou « 12/09/2026 » pour un jour seul.
    pub fn dit(self) -> String {
        match self {
            InstantOuJour::Instant(i) => i.dit(),
            InstantOuJour::Jour(j) => j.jj_mm_aaaa(),
        }
    }
}

impl From<Moment> for InstantOuJour {
    fn from(i: Moment) -> InstantOuJour {
        InstantOuJour::Instant(i)
    }
}

impl PartialOrd for InstantOuJour {
    fn partial_cmp(&self, autre: &InstantOuJour) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl Ord for InstantOuJour {
    fn cmp(&self, autre: &InstantOuJour) -> std::cmp::Ordering {
        use InstantOuJour::{Instant, Jour};
        self.jour().cmp(&autre.jour()).then_with(|| match (self, autre) {
            (Jour(_), Jour(_)) => std::cmp::Ordering::Equal,
            (Jour(_), Instant(_)) => std::cmp::Ordering::Less,
            (Instant(_), Jour(_)) => std::cmp::Ordering::Greater,
            (Instant(a), Instant(b)) => a.cmp(b),
        })
    }
}

impl std::fmt::Display for InstantOuJour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.iso())
    }
}

impl serde::Serialize for InstantOuJour {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.iso())
    }
}

impl<'de> serde::Deserialize<'de> for InstantOuJour {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<InstantOuJour, D::Error> {
        let s = String::deserialize(d)?;
        InstantOuJour::lire(&s).ok_or_else(|| serde::de::Error::custom(format!("{} n'est ni un instant AAAA-MM-JJTHH:MM:SS ni un jour AAAA-MM-JJ", crate::date::repr_texte(&s))))
    }
}

/// LE DECALAGE D'UN FUSEAU SUR L'UTC, a la minute : celui qu'une date ou une heure de XML Schema porte (`fuseau_xsd`),
/// celui que la page dit de son fuseau (`-getTimezoneOffset()`, js/tuyau.js : `compagnie::diagnostic::PageDite`). Il
/// s'ecrit et se lit en minutes, en nombre (`60` : une heure d'avance sur l'UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct DecalageSurUtc(i32);

impl DecalageSurUtc {
    /// Ses secondes (une avance, positive ; un retard, negatif).
    fn secondes(self) -> i64 {
        i64::from(self.0) * 60
    }

    /// Ses minutes, a son ecriture.
    fn minutes(self) -> i32 {
        self.0
    }
}

/// LE FUSEAU QU'UNE DATE OU UNE HEURE DE XML SCHEMA PEUT PORTER (XML Schema Part 2, § 3.2.7.3 : `Z`, ou `(+|-)hh:mm`,
/// `hh` de 00 a 14, `mm` de 00 a 59, et 14 seulement avec `:00`), et rien d'autre ; `None` sinon.
fn fuseau_xsd(texte: &str) -> Option<DecalageSurUtc> {
    if texte == "Z" {
        return Some(DecalageSurUtc(0));
    }
    let b = texte.as_bytes();
    if b.len() != 6 || !matches!(b[0], b'+' | b'-') || b[3] != b':' {
        return None;
    }
    let (heures, minutes) = (deux_chiffres(&b[1..3])?, deux_chiffres(&b[4..6])?);
    let signe = if b[0] == b'-' { -1 } else { 1 };
    (heures < 14 && minutes < 60 || heures == 14 && minutes == 0).then_some(DecalageSurUtc(signe * (i32::from(heures) * 60 + i32::from(minutes))))
}

/// UNE DATE DE XML SCHEMA (`date`, XML Schema Part 2, § 3.2.9) : `AAAA-MM-JJ`, suivie ou non d'un fuseau (`fuseau_xsd`) ;
/// la date de reception d'un bilan (`date_reception`, schema des bilans harmonises, l. 318-322 ;
/// `atelier/reference/sources/gip-mds-api-dsn/net-entreprises-dsn-bilans-v02r01-20230703.xsd`). Une annee hors de 1 a
/// 9999 (un signe moins, plus de quatre chiffres), que le schema permet, sort du calendrier du moteur : elle se refuse.
/// Rend le jour et le fuseau ecrits ; `None` pour autre chose.
pub(crate) fn date_xsd(texte: &str) -> Option<(Jour, Option<DecalageSurUtc>)> {
    let (j, f) = (texte.get(..10)?, texte.get(10..)?);
    let jour = crate::date::jour_iso(j).filter(|x| x.iso() == j)?;
    let fuseau = if f.is_empty() { None } else { Some(fuseau_xsd(f)?) };
    Some((jour, fuseau))
}

/// UNE HEURE DE XML SCHEMA (`time`, XML Schema Part 2, § 3.2.8) : `hh:mm:ss`, une fraction de seconde ou non (`.` et des
/// chiffres), un fuseau ou non (`fuseau_xsd`) ; `24:00:00` est la fin du jour (XML Schema 1.1, § 3.3.8). L'heure de
/// reception d'un bilan (`heure_reception`, schema des bilans harmonises, l. 323-327 ; meme fichier que `date_xsd`).
/// Rend ses secondes depuis minuit (de 0 a 86 400), si la fraction est nulle (absente, ou rien que des zeros : l'heure
/// tombe sur sa seconde), et le fuseau ecrit (`HeureXsdLue`) ; `None` pour autre chose.
pub(crate) fn heure_xsd(texte: &str) -> Option<HeureXsdLue> {
    let b = texte.as_bytes();
    if b.len() < 8 || b[2] != b':' || b[5] != b':' {
        return None;
    }
    let (h, m, s) = (deux_chiffres(&b[..2])?, deux_chiffres(&b[3..5])?, deux_chiffres(&b[6..8])?);
    let reste = &texte[8..];
    let (fraction, reste) = match reste.strip_prefix('.') {
        Some(r) => {
            let n = r.bytes().take_while(u8::is_ascii_digit).count();
            if n == 0 {
                return None;
            }
            (Some(&r[..n]), &r[n..])
        }
        None => (None, reste),
    };
    let fuseau = if reste.is_empty() { None } else { Some(fuseau_xsd(reste)?) };
    let a_la_seconde = fraction.is_none_or(|f| f.bytes().all(|c| c == b'0'));
    let fin_du_jour = h == 24 && m == 0 && s == 0 && a_la_seconde;
    if !(h < 24 && m < 60 && s < 60 || fin_du_jour) {
        return None;
    }
    Some(HeureXsdLue { seconde: i64::from(h) * 3_600 + i64::from(m) * 60 + i64::from(s), a_la_seconde, fuseau })
}

/// UNE HEURE DE XML SCHEMA LUE (`heure_xsd`) : ses secondes depuis minuit (`24:00:00` compris), si elle tombe sur sa
/// seconde, et son fuseau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeureXsdLue {
    seconde: i64,
    a_la_seconde: bool,
    fuseau: Option<DecalageSurUtc>,
}

impl HeureXsdLue {
    /// Telle que l'ecran la dit, sans ses secondes (« 09:36 » ; « 24:00 », la fin du jour).
    pub fn heure_minute(&self) -> String {
        format!("{:02}:{:02}", self.seconde / 3_600, (self.seconde % 3_600) / 60)
    }
}

/// L'INSTANT OU LE JOUR qu'une date de XML Schema (`date_xsd` : son jour, son fuseau) et son heure (`heure_xsd`) disent :
/// une date seule, sans fuseau, est son jour ; une heure qui ne tombe pas sur sa seconde, ou d'un autre fuseau que sa
/// date, ne se ramene a rien (`None`) ; sans fuseau, l'heure est celle de Paris (`24:00:00` est le debut du jour
/// suivant), avec un fuseau, l'instant qu'il dit.
pub fn instant_xsd(date: (Jour, Option<DecalageSurUtc>), heure: Option<HeureXsdLue>) -> Option<InstantOuJour> {
    let (jour, fuseau_date) = date;
    let Some(HeureXsdLue { seconde, a_la_seconde, fuseau }) = heure else {
        return fuseau_date.is_none().then_some(InstantOuJour::Jour(jour));
    };
    if !a_la_seconde || fuseau_date.is_some_and(|z| fuseau.is_none_or(|y| y.secondes() != z.secondes())) {
        return None;
    }
    let local = (jour.ordinal() - 719_163) * 86_400 + seconde;
    let instant = match fuseau {
        None => {
            // `24:00:00` est le debut du jour suivant.
            let (jour, seconde) = (Jour::depuis_jours_unix(local.div_euclid(86_400))?, local.rem_euclid(86_400));
            Moment::a_paris_a_la_seconde(jour, HeureDuJour::lue(seconde / 3_600, (seconde % 3_600) / 60)?, seconde % 60).filter(|m| m.jour_de_paris() == jour && m.seconde_du_jour_de_paris() == seconde)?
        }
        Some(z) => Moment::de_secondes(local - z.secondes())?,
    };
    Some(InstantOuJour::Instant(instant))
}

/// Deux chiffres ASCII, leur valeur ; `None` sinon.
fn deux_chiffres(b: &[u8]) -> Option<u8> {
    (b.len() == 2 && b.iter().all(u8::is_ascii_digit)).then(|| (b[0] - b'0') * 10 + (b[1] - b'0'))
}

/// Le jour d'un jour unix qu'un `Moment` porte : il est dans le calendrier, par sa construction.
fn dans_le_calendrier(jours: i64) -> Jour {
    Jour::depuis_jours_unix(jours).expect("un instant est dans le calendrier")
}

/// Le jour unix (nombre de jours depuis le 01/01/1970) du dernier dimanche du
/// mois `mois` de l'annee `an`.
fn dernier_dimanche(an: i32, mois: u32) -> i64 {
    let dernier = Jour::nouveau(an, mois, crate::date::jours_du_mois(an, mois)).expect("fin de mois");
    let n = dernier.ordinal() - 719_163;
    // Le 01/01/1970 etait un jeudi : (n + 4) % 7 vaut 0 pour un dimanche.
    n - (n + 4).rem_euclid(i64::from(crate::date::JOURS_D_UNE_SEMAINE))
}

/// Le decalage de Paris sur UTC a `t` secondes unix : deux heures l'ete, une l'hiver ; `None` si son jour UTC n'est pas
/// du calendrier.
fn decalage_brut(t: i64) -> Option<DecalageSurUtc> {
    let an = Jour::depuis_jours_unix(t.div_euclid(86_400))?.an;
    let debut = dernier_dimanche(an, 3) * 86_400 + 3_600;
    let fin = dernier_dimanche(an, 10) * 86_400 + 3_600;
    Some(DecalageSurUtc(if t >= debut && t < fin { 120 } else { 60 }))
}

/// Le decalage de Paris sur UTC a cet instant (arrondi a la seconde d'avant).
fn decalage(t: Moment) -> DecalageSurUtc {
    let s = t.entieres();
    match decalage_brut(s) {
        Some(d) => d,
        None => unreachable!("un instant est dans le calendrier : {} s", s),
    }
}

/// Les secondes locales de Paris d'un instant, apres l'arrondi a la microseconde (au pair le plus proche) ; elles restent
/// dans le calendrier (`DERNIER` en garde la marge).
fn local_arrondi(t: Moment) -> i64 {
    let utc = t.a_la_microseconde().entieres();
    match decalage_brut(utc) {
        Some(d) => utc + d.secondes(),
        None => unreachable!("un instant est dans le calendrier : {} s", utc),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(t: i64) -> Moment {
        Moment::de_secondes(t).unwrap()
    }

    /// Directive 2000/84/CE, art. 2 : « la période de l'heure d'été commence […] à 1 heure du matin, temps universel, le
    /// dernier dimanche de mars » (`atelier/reference/sources/union-europeenne/eurlex-directive-2000-84-ce-heure-d-ete-20010202.txt`).
    #[test]
    fn l_heure_d_ete_commence_le_dernier_dimanche_de_mars_a_1_h_utc() {
        // 2026 : dimanche 29 mars. 00:59:59 UTC encore l'hiver, 01:00:00 l'ete.
        let t = Jour::nouveau(2026, 3, 29).unwrap().ordinal() - 719_163;
        assert_eq!(decalage(a(t * 86_400 + 3_599)), DecalageSurUtc(60));
        assert_eq!(decalage(a(t * 86_400 + 3_600)), DecalageSurUtc(120));
        assert_eq!(ecrit::minute::texte(a(t * 86_400 + 3_599)), "2026-03-29T01:59");
        assert_eq!(ecrit::minute::texte(a(t * 86_400 + 3_600)), "2026-03-29T03:00");
    }

    /// Directive 2000/84/CE, art. 3 : la période « se termine […] à 1 heure du matin, temps universel, le dernier dimanche
    /// d'octobre » (même fichier).
    #[test]
    fn l_heure_d_ete_finit_le_dernier_dimanche_d_octobre_a_1_h_utc() {
        // 2026 : dimanche 25 octobre.
        let t = Jour::nouveau(2026, 10, 25).unwrap().ordinal() - 719_163;
        assert_eq!(decalage(a(t * 86_400 + 3_599)), DecalageSurUtc(120));
        assert_eq!(decalage(a(t * 86_400 + 3_600)), DecalageSurUtc(60));
        assert_eq!(ecrit::minute::texte(a(t * 86_400 + 3_599)), "2026-10-25T02:59");
        assert_eq!(ecrit::minute::texte(a(t * 86_400 + 3_600)), "2026-10-25T02:00");
    }

    /// Directive 2000/84/CE, art. 2 (même fichier) : à 1 h UTC le dernier dimanche de mars, Paris passe de 2 h à 3 h ;
    /// l'heure de Paris `2026-03-29T02:30:00` n'existe pas, elle se refuse.
    #[test]
    fn l_heure_sautee_du_passage_a_l_ete_se_refuse() {
        assert_eq!(ecrit::seconde::lu("2026-03-29T02:30:00"), None);
    }

    /// Directive 2000/84/CE, art. 3 (même fichier) : à 1 h UTC le dernier dimanche d'octobre, Paris revient de 3 h à 2 h ;
    /// l'heure de Paris `2026-10-25T02:30:00` existe deux fois, elle se relit à l'identique.
    #[test]
    fn l_heure_doublee_du_passage_a_l_hiver_se_relit() {
        let m = ecrit::seconde::lu("2026-10-25T02:30:00").unwrap();
        assert_eq!(ecrit::seconde::texte(m), "2026-10-25T02:30:00");
    }

}
