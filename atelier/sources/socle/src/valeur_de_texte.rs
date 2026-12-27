//! LA PORTE DES VALEURS QU'UN TEXTE FIXE (un taux, un seuil, une duree que dit la loi ou une convention) : une valeur
//! n'entre dans le moteur que de deux facons, une personne la tape (`grandeurs::lu`), ou un texte depose la dit. Celle-ci
//! se lit dans une donnee livree, avec sa source, et sa citation doit la porter (`ValeurDeTexte::se_lit_dans`).

use crate::date::{Duree, EnJours, EnMois, JOURS_D_UNE_SEMAINE, JoursOuvrables, MOIS_D_UNE_ANNEE, Unite};
use crate::grandeurs::{Coefficient, Effectif, Heures, Montant, Taux};
use crate::mois::{Graphie, JourDUnMois, MoisDeLAnnee};
use crate::num::Decimal;

/// UNE VALEUR QU'UN TEXTE FIXE : comment une donnee livree l'ecrit, et comment son texte la dit.
pub trait ValeurDeTexte: Sized {
    /// La valeur telle qu'une donnee livree l'ecrit : un nombre, ou une duree avec son unite.
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error>;

    /// Ce texte la dit-il ? En chiffres (« 0,4 % », « 1 500 ») ou en lettres (« deux cent cinquante »), avec son unite.
    fn se_lit_dans(&self, texte: &str) -> bool;
}

/// UN NOMBRE QU'UN TEXTE FIXE, que ce texte peut poser en borne (`Borne`).
pub trait NombreDeTexte: ValeurDeTexte + Copy + PartialOrd {
    /// Ce texte le dit-il, la ou ce qui le `precede` convient ?
    fn se_lit_apres(self, texte: &str, precede: &dyn Fn(&str) -> bool) -> bool;
}

/// UNE BORNE QU'UN TEXTE POSE : son nombre, et de quel cote elle retient (« inférieur à 3 % », « au moins deux cent
/// cinquante »). La donnee l'ecrit d'un bloc (`{"inferieur_a": 3}`), et son texte doit dire ces mots-la juste devant ce
/// nombre-la. Elle seule compare (`retient`) : aucun calcul n'ecrit le sens d'une comparaison qu'un texte fixe, et elle ne
/// se fabrique pas hors de sa lecture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Borne<V> {
    sens: Sens,
    nombre: V,
}

/// De quel cote une borne retient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sens {
    InferieurA,
    AuPlus,
    AuMoins,
    AuDela,
}

impl Sens {
    const TOUS: [Sens; 4] = [Sens::InferieurA, Sens::AuPlus, Sens::AuMoins, Sens::AuDela];

    /// Les mots par lesquels un texte le dit, juste devant le nombre (accordes : `a_plat`).
    fn mots(self) -> &'static [&'static str] {
        match self {
            Sens::InferieurA => &["inférieur à", "moins de"],
            Sens::AuPlus => &[
                "inférieur ou égal à",
                "au plus",
                "au plus égal à",
                "ne peut excéder",
                "n'excède pas",
                "ne peut dépasser",
                "la durée maximale hebdomadaire de travail est de",
                "n'ait pas pour effet de porter cette durée à plus de",
            ],
            Sens::AuMoins => &["au moins", "au moins égal à", "supérieur ou égal à", "à partir de"],
            Sens::AuDela => &["supérieur à", "excède", "plus de", "au-delà de"],
        }
    }

    /// Le sens que disent les mots qui finissent `avant` : les plus longs l'emportent (« pas […] à plus de douze » n'est pas
    /// « plus de douze »). `avant` est a plat.
    fn lu(avant: &str) -> Option<Sens> {
        Sens::TOUS.into_iter().filter_map(|s| s.mots().iter().filter(|m| avant.trim_end().ends_with(*m)).map(|m| m.len()).max().map(|n| (n, s))).max_by_key(|(n, _)| *n).map(|(_, s)| s)
    }
}

impl<V: Copy + PartialOrd> Borne<V> {
    /// `v` est-il du cote qu'elle retient ?
    pub fn retient(self, v: V) -> bool {
        match self.sens {
            Sens::InferieurA => v < self.nombre,
            Sens::AuPlus => v <= self.nombre,
            Sens::AuMoins => v >= self.nombre,
            Sens::AuDela => v > self.nombre,
        }
    }

    /// `v` a-t-il franchi le seuil qu'elle pose, de quelque cote que le texte le dise (« au moins onze », « moins de onze ») ?
    pub fn franchi(self, v: V) -> bool {
        match self.sens {
            Sens::InferieurA | Sens::AuMoins => v >= self.nombre,
            Sens::AuPlus | Sens::AuDela => v > self.nombre,
        }
    }

    /// Son nombre, pour le dire ou pour le reporter.
    pub fn nombre(self) -> V {
        self.nombre
    }

    /// La meme borne, son nombre reporte sur autre chose (« au moins 10 % de plus » que l'effectif d'une annee).
    pub fn reportee<W>(self, sur: impl FnOnce(V) -> W) -> Borne<W> {
        Borne { sens: self.sens, nombre: sur(self.nombre) }
    }
}

impl<V: NombreDeTexte> ValeurDeTexte for Borne<V> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Borne<V>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case", bound = "V: ValeurDeTexte")]
        enum Ecrite<V> {
            InferieurA(Lue<V>),
            AuPlus(Lue<V>),
            AuMoins(Lue<V>),
            AuDela(Lue<V>),
        }
        let (sens, Lue(nombre)) = match <Ecrite<V> as serde::Deserialize>::deserialize(d)? {
            Ecrite::InferieurA(n) => (Sens::InferieurA, n),
            Ecrite::AuPlus(n) => (Sens::AuPlus, n),
            Ecrite::AuMoins(n) => (Sens::AuMoins, n),
            Ecrite::AuDela(n) => (Sens::AuDela, n),
        };
        Ok(Borne { sens, nombre })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.nombre.se_lit_apres(texte, &|avant| Sens::lu(avant) == Some(self.sens))
    }
}

/// Une valeur que son texte ne dit pas : `null` dans la donnee.
impl<V: ValeurDeTexte> ValeurDeTexte for Option<V> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<V>, D::Error> {
        <Option<Lue<V>> as serde::Deserialize>::deserialize(d).map(|l| l.map(|Lue(v)| v))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.as_ref().is_none_or(|v| v.se_lit_dans(texte))
    }
}

/// Une valeur lue par sa porte, la ou serde demande un type.
pub struct Lue<V>(pub V);

impl<'de, V: ValeurDeTexte> serde::Deserialize<'de> for Lue<V> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Lue<V>, D::Error> {
        V::lue(d).map(Lue)
    }
}

/// Les grandeurs : le mot qui suit leur nombre, quand leur texte l'ecrit toujours.
macro_rules! grandeurs_de_texte {
    ($($nom:ty => $unites:expr),+ $(,)?) => {$(
        impl ValeurDeTexte for $nom {
            fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<$nom, D::Error> {
                crate::grandeurs::lu::court::deserialize(d)
            }

            fn se_lit_dans(&self, texte: &str) -> bool {
                self.se_lit_apres(texte, &|_| true)
            }
        }

        impl NombreDeTexte for $nom {
            fn se_lit_apres(self, texte: &str, precede: &dyn Fn(&str) -> bool) -> bool {
                nombre_dit_dans(texte, crate::grandeurs::decimal(self), precede, $unites)
            }
        }
    )+};
}

grandeurs_de_texte! {
    Taux => &["%", "pour cent", "p. 100"],
    Montant => &["€", "euro"],
    Heures => &["heure", "h"],
    Effectif => &[],
    Coefficient => &[],
}

/// Une duree s'ecrit dans l'unite de son texte (`{"semaines": 2}`, `{"jours": 14}`) : la meme valeur.
impl ValeurDeTexte for Duree<EnJours> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duree<EnJours>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Ecrite {
            Jours(u32),
            Semaines(u32),
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Jours(n) => Duree::jours(n),
            Ecrite::Semaines(n) => Duree::jours(n * JOURS_D_UNE_SEMAINE),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_apres(texte, &|_| true)
    }
}

impl NombreDeTexte for Duree<EnJours> {
    fn se_lit_apres(self, texte: &str, precede: &dyn Fn(&str) -> bool) -> bool {
        duree_dite_dans(texte, self.jours_a_ecrire(), precede, &[(1, "jour"), (JOURS_D_UNE_SEMAINE, "semaine")])
    }
}

impl ValeurDeTexte for Duree<EnMois> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duree<EnMois>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Ecrite {
            Mois(u32),
            Ans(u32),
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Mois(n) => Duree::mois(n),
            Ecrite::Ans(n) => Duree::annees(n),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_apres(texte, &|_| true)
    }
}

impl NombreDeTexte for Duree<EnMois> {
    fn se_lit_apres(self, texte: &str, precede: &dyn Fn(&str) -> bool) -> bool {
        duree_dite_dans(texte, self.mois_a_ecrire(), precede, &[(1, "mois"), (MOIS_D_UNE_ANNEE, "an")])
    }
}

/// Des jours ouvrables : leur nombre.
impl ValeurDeTexte for JoursOuvrables {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JoursOuvrables, D::Error> {
        <JoursOuvrables as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.a_ecrire()), &|_| true, &["jours ouvrables"])
    }
}

/// Un compte (« les 52/12 ») : ce n'est pas une grandeur (« Le glossaire »).
impl ValeurDeTexte for usize {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<usize, D::Error> {
        <usize as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(*self), &|_| true, &[])
    }
}

/// LE RANG D'UNE SEMAINE OU D'UN MOIS (« la fin du deuxième mois qui suit », « la 1re semaine ») : la duree qui mene a sa
/// fin. Il s'ecrit comme une duree (`{"mois": 2}`), et son texte le dit par son ordre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rang<U: Unite>(Duree<U>);

impl<U: Unite> Rang<U> {
    pub fn duree(self) -> Duree<U> {
        self.0
    }
}

impl ValeurDeTexte for Rang<EnJours> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Rang<EnJours>, D::Error> {
        <Duree<EnJours> as ValeurDeTexte>::lue(d).map(Rang)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let n = self.0.jours_a_ecrire();
        n.is_multiple_of(JOURS_D_UNE_SEMAINE) && rang_dit_dans(texte, n / JOURS_D_UNE_SEMAINE, "semaine")
    }
}

impl ValeurDeTexte for Rang<EnMois> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Rang<EnMois>, D::Error> {
        <Duree<EnMois> as ValeurDeTexte>::lue(d).map(Rang)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        rang_dit_dans(texte, self.0.mois_a_ecrire(), "mois")
    }
}

/// Le rang `n` est-il dit dans `texte`, juste devant son `unite` ? En chiffres ou en lettres ; aucun texte ne va au-dela du
/// quatrieme.
fn rang_dit_dans(texte: &str, n: u32, unite: &str) -> bool {
    const RANGS: [(u32, &[&str]); 4] = [
        (1, &["premier", "première", "1er", "1re", "1ère"]),
        (2, &["deuxième", "second", "seconde", "2e", "2ème"]),
        (3, &["troisième", "3e", "3ème"]),
        (4, &["quatrième", "4e", "4ème"]),
    ];
    let texte = a_plat(texte);
    let mots: Vec<&str> = texte.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
    RANGS.iter().filter(|(rang, _)| *rang == n).any(|(_, dits)| mots.windows(2).any(|m| dits.contains(&m[0]) && m[1].trim_end_matches('s') == unite.trim_end_matches('s')))
}

impl ValeurDeTexte for JourDUnMois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JourDUnMois, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(JourDUnMois)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.0), &|avant| avant.trim_end().ends_with("le"), &["de ce mois"])
    }
}

impl ValeurDeTexte for MoisDeLAnnee {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<MoisDeLAnnee, D::Error> {
        <MoisDeLAnnee as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let nom = self.nom(Graphie::Accentuee).to_lowercase();
        texte.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|m| m == nom)
    }
}

/// Une duree dite dans une de ses unites (« quatorze jours » ou « deux semaines », « douze mois » ou « un an »).
fn duree_dite_dans(texte: &str, n: u32, precede: &dyn Fn(&str) -> bool, unites: &[(u32, &str)]) -> bool {
    unites.iter().any(|(contient, unite)| n.is_multiple_of(*contient) && nombre_dit_dans(texte, Decimal::from(n / contient), precede, &[unite]))
}

/// LE NOMBRE `n` EST-IL DIT DANS `texte`, entier (ni « 7 » dans « 17 », ni « deux cents » dans « deux cent cinquante »), et
/// suivi d'une de ses `unites` quand il en a, et la ou ce qui le `precede` convient ? En chiffres ou en lettres.
fn nombre_dit_dans(texte: &str, n: Decimal, precede: &dyn Fn(&str) -> bool, unites: &[&str]) -> bool {
    let texte = a_plat(texte);
    let suivi = |reste: &str| unites.is_empty() || unites.iter().any(|u| reste.trim_start().starts_with(u));
    nombres_de(&texte).into_iter().any(|(avant, dit, reste)| dit == n && suivi(reste) && precede(avant))
}

/// Un texte pour y chercher des mots : minuscules, blancs et apostrophes ordinaires, « inférieure », « supérieurs » et
/// « égale » ramenes a leur masculin.
fn a_plat(texte: &str) -> String {
    let mut t = texte.replace(['\u{a0}', '\u{202f}', '\n'], " ").replace('’', "'").to_lowercase();
    for (accorde, simple) in [("érieures", "érieur"), ("érieure", "érieur"), ("érieurs", "érieur"), ("égales", "égal"), ("égale", "égal"), ("égaux", "égal")] {
        t = t.replace(accorde, simple);
    }
    t
}

/// Les nombres que dit `texte`, en chiffres et en lettres, chacun entre ce qui le precede et ce qui le suit.
fn nombres_de(texte: &str) -> Vec<(&str, Decimal, &str)> {
    let mut out = Vec::new();
    let mut reste = texte;
    while let Some(c) = reste.chars().next() {
        let lu = match c {
            c if c.is_ascii_digit() => en_chiffres(reste),
            c if c.is_alphabetic() => en_lettres(reste),
            _ => None,
        };
        match lu {
            Some((n, suite)) => {
                out.push((&texte[..texte.len() - reste.len()], n, suite));
                reste = suite;
            }
            // Un mot entier se passe d'un coup : son milieu ne commence pas un nombre.
            None if c.is_alphanumeric() => reste = reste.trim_start_matches(char::is_alphanumeric),
            None => reste = &reste[c.len_utf8()..],
        }
    }
    out
}

/// Le nombre en chiffres par lequel commence `texte` (« 0,05 », « 1 500 », « 14 400 »), et ce qui le suit.
fn en_chiffres(texte: &str) -> Option<(Decimal, &str)> {
    let chiffres = |t: &str| t.bytes().take_while(u8::is_ascii_digit).count();
    let mut fin = chiffres(texte);
    let mut ecrit = texte[..fin].to_string();
    // Les groupes de trois chiffres, separes d'un blanc.
    while fin <= texte.len() && ecrit.len() <= 9 && texte[fin..].starts_with(' ') && chiffres(&texte[fin + 1..]) == 3 && (1..=3).contains(&chiffres(texte)) {
        ecrit.push_str(&texte[fin + 1..fin + 4]);
        fin += 4;
    }
    if texte[fin..].starts_with(',') {
        let decimales = chiffres(&texte[fin + 1..]);
        if decimales > 0 {
            ecrit.push('.');
            ecrit.push_str(&texte[fin + 1..fin + 1 + decimales]);
            fin += 1 + decimales;
        }
    }
    ecrit.parse().ok().map(|n| (n, &texte[fin..]))
}

/// Le nombre en lettres par lequel commence `texte` (« deux cent cinquante », « quatre-vingt-dix », « vingt et un »), et ce
/// qui le suit ; aucun quand son premier mot n'est pas un nombre.
fn en_lettres(texte: &str) -> Option<(Decimal, &str)> {
    let (mut total, mut courant, mut lus) = (0u32, 0u32, 0usize);
    let mut reste = texte;
    loop {
        let debut = if lus == 0 { reste } else { reste.trim_start_matches([' ', '-']) };
        let (mot, suite) = debut.split_at(debut.find(|c: char| !c.is_alphabetic()).unwrap_or(debut.len()));
        if mot == "et" && lus > 0 && en_lettres(suite.trim_start_matches(' ')).is_some_and(|(n, _)| n == Decimal::ONE || n == Decimal::from(11)) {
            reste = suite;
            continue;
        }
        let Some(n) = nombre_du_mot(mot) else { break };
        match n {
            1000 => {
                total += courant.max(1) * 1000;
                courant = 0;
            }
            100 => courant = courant.max(1) * 100,
            // « quatre-vingt » : quatre fois vingt.
            20 if courant % 100 == 4 => courant += 76,
            n => courant += n,
        }
        lus += 1;
        reste = suite;
    }
    (lus > 0).then(|| (Decimal::from(total + courant), reste))
}

/// Le nombre que dit un mot seul.
fn nombre_du_mot(mot: &str) -> Option<u32> {
    const MOTS: [(&str, u32); 29] = [
        ("un", 1), ("une", 1), ("deux", 2), ("trois", 3), ("quatre", 4), ("cinq", 5), ("six", 6), ("sept", 7), ("huit", 8), ("neuf", 9),
        ("dix", 10), ("onze", 11), ("douze", 12), ("treize", 13), ("quatorze", 14), ("quinze", 15), ("seize", 16), ("vingt", 20), ("vingts", 20),
        ("trente", 30), ("quarante", 40), ("cinquante", 50), ("soixante", 60), ("septante", 70), ("nonante", 90), ("cent", 100), ("cents", 100),
        ("mille", 1000), ("mil", 1000),
    ];
    MOTS.iter().find(|(m, _)| *m == mot).map(|(_, n)| *n)
}
