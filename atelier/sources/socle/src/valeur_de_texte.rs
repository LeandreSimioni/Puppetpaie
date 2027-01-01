use crate::date::{Anciennete, Duree, EnJours, EnMois, HEURES_D_UN_JOUR, JOURS_D_UNE_SEMAINE, Jour, DelaiEnJoursOuvrables, JoursOuvres, MOIS_D_UNE_ANNEE, UniteDeDuree};
use crate::echec::R;
use crate::grandeurs::{Cachets, Coefficient, Effectif, Grandeur, Heures, HeuresSupplementaires, Jours, JoursOuvrables, Minutes, MoisDeSalaire, Montant, MontantUnitaire, NombreDeMois, NonNul, Par, Services, Taux};
use crate::mois::{Annee, Graphie, JourDUnMois, Mois, MoisDeLAnnee};
use crate::num::Decimal;

pub trait ValeurDeTexte: Sized {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error>;

    fn se_lit_dans(&self, texte: &str) -> bool;

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        textes.iter().any(|t| self.se_lit_dans(t))
    }
}

#[diagnostic::on_unimplemented(message = "« {Self} » n'est pas une règle : une valeur n'entre qu'avec les mots de son texte (`regle!`)")]
pub trait Regle {
    fn citations(&self) -> Vec<&str> {
        Vec::new()
    }
}

impl<R: Regle> Regle for Vec<R> {}

impl<R: Regle> Regle for crate::forme::AuMoinsUn<R> {}

impl<R: Regle> Regle for Option<R> {}

impl<K: Regle, R: Regle> Regle for std::collections::BTreeMap<K, R> {}

impl<K: Regle, R: Regle> Regle for (K, R) {}

impl<D: Designation> Regle for D {}

#[diagnostic::on_unimplemented(message = "« {Self} » ne désigne rien du logiciel : ce que dit un texte se met parmi les valeurs de la règle, avec ses mots")]
pub trait Designation {}

impl Designation for bool {}

impl Designation for crate::forme::NonLue {}

impl Designation for String {}

#[macro_export]
macro_rules! designations {
    ($($nom:ty),* $(,)?) => {
        $(impl $crate::valeur_de_texte::Designation for $nom {})*
    };
}

#[macro_export]
macro_rules! donnee_livree {
    ($(#[$m:meta])* $vue:vis struct $nom:ident $(<$t:ident>)? { $($(#[$c:meta])* $v:vis $champ:ident: $type:ty,)* } $(poses { $($(#[$p:meta])* pub $pose:ident: $par:ty,)* })?) => {
        $(#[$m])*
        $vue struct $nom $(<$t>)? {
            $($(#[$c])* $v $champ: $type,)*
            $($($(#[$p])* #[serde(skip)] pub $pose: $par,)*)?
        }

        impl $(<$t: $crate::valeur_de_texte::Regle>)? $crate::valeur_de_texte::Regle for $nom $(<$t>)? where $($type: $crate::valeur_de_texte::Regle,)* {}
    };
}

#[macro_export]
macro_rules! table_relevee {
    ($nom:ty, $($texte:literal),+) => {
        impl $crate::valeur_de_texte::Regle for $nom {}

        $(const _: &[u8] = include_bytes!(concat!("../../../reference/", $texte));)+
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mots(String);

impl Mots {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> serde::Deserialize<'de> for Mots {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Mots, D::Error> {
        let t = <String as serde::Deserialize>::deserialize(d)?;
        match t.trim().is_empty() || t.chars().any(|c| c.is_ascii_digit()) {
            true => Err(serde::de::Error::custom(format!("« {} » : des mots à nous, sans aucun chiffre", t))),
            false => Ok(Mots(t)),
        }
    }
}

impl Designation for Mots {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Libelle(String);

impl Libelle {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn precise(&self, par: &str) -> Libelle {
        Libelle(format!("{} ({})", self.0, par))
    }
}

impl std::fmt::Display for Libelle {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> serde::Deserialize<'de> for Libelle {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Libelle, D::Error> {
        let t = <String as serde::Deserialize>::deserialize(d)?;
        match t.trim().is_empty() {
            true => Err(serde::de::Error::custom("un nom vide")),
            false => Ok(Libelle(t)),
        }
    }
}

impl From<&str> for Libelle {
    fn from(nom: &str) -> Libelle {
        Libelle(nom.to_string())
    }
}

impl Designation for Libelle {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotsDuTexte(String);

impl MotsDuTexte {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for MotsDuTexte {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl ValeurDeTexte for MotsDuTexte {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<MotsDuTexte, D::Error> {
        let t = <String as serde::Deserialize>::deserialize(d)?;
        match mots_seuls(&t).trim().is_empty() {
            true => Err(serde::de::Error::custom("aucun mot")),
            false => Ok(MotsDuTexte(t)),
        }
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        mots_dits_dans(texte, &self.0)
    }
}

pub fn mots_dits_dans(texte: &str, mots: &str) -> bool {
    mots_seuls(texte).contains(&mots_seuls(mots))
}

fn mots_seuls(t: &str) -> String {
    let mots: Vec<String> = t.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(str::to_lowercase).collect();
    format!(" {} ", mots.join(" "))
}

pub fn code_dit_dans(texte: &str, code: &str) -> bool {
    !code.is_empty()
        && texte.match_indices(code).any(|(i, _)| {
            let bord = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            bord(texte[..i].chars().next_back()) && bord(texte[i + code.len()..].chars().next())
        })
}

pub fn code_d_une_liste_dit_dans(texte: &str, code: &str) -> bool {
    texte.match_indices(code).any(|(i, _)| {
        let (avant, apres) = (&texte[..i], &texte[i + code.len()..]);
        !avant.ends_with(|c: char| c.is_ascii_digit() || c == ',' || c == '.') && ["\"", " - ", " – ", " : ", "="].iter().any(|s| apres.starts_with(s))
    })
}

pub trait ChoixDit: serde::de::DeserializeOwned + Copy {
    fn mots(self) -> &'static str;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choisi<C>(C);

impl<C: ChoixDit> Choisi<C> {
    pub fn fait<T>(self, operation: impl FnOnce(C) -> T) -> T {
        operation(self.0)
    }
}

impl<C: ChoixDit> ValeurDeTexte for Choisi<C> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Choisi<C>, D::Error> {
        C::deserialize(d).map(Choisi)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        mots_dits_dans(texte, self.0.mots())
    }
}

#[macro_export]
macro_rules! choix_dits {
    ($($(#[$m:meta])* pub enum $nom:ident { $($(#[$v:meta])* $choix:ident = $mots:literal,)* })*) => {$(
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $nom {
            $($(#[$v])* $choix,)*
        }

        impl $crate::valeur_de_texte::ChoixDit for $nom {
            fn mots(self) -> &'static str {
                match self {
                    $($nom::$choix => $mots,)*
                }
            }
        }
    )*};
}

pub trait NombreDeTexte: ValeurDeTexte + Copy + PartialOrd {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool;

    fn se_lit_en_palier(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool
    where
        Self: Grandeur,
    {
        nombre_dit_dans(texte, crate::grandeurs::decimal(self), entoure, &[])
    }
}

struct Facons {
    mot: &'static str,
    noms: &'static [&'static str],
    adjectifs: &'static [&'static str],
}

const FACONS: [Facons; 12] = [
    Facons { mot: "heure", noms: &["heure", "heures"], adjectifs: &["horaire", "horaires"] },
    Facons { mot: "jour", noms: &["jour", "jours", "journée", "journées"], adjectifs: &["journalier", "journalière", "journaliers", "journalières", "quotidien", "quotidienne"] },
    Facons { mot: "semaine", noms: &["semaine", "semaines"], adjectifs: &["hebdomadaire", "hebdomadaires", "hebdo"] },
    Facons { mot: "mois", noms: &["mois"], adjectifs: &["mensuel", "mensuelle", "mensuels", "mensuelles", "mensualisée"] },
    Facons { mot: "an", noms: &["an", "ans", "année", "années"], adjectifs: &["annuel", "annuelle", "annuels", "annuelles"] },
    Facons { mot: "cachet", noms: &["cachet", "cachets"], adjectifs: &[] },
    Facons { mot: "service", noms: &["service", "services"], adjectifs: &[] },
    Facons { mot: "personne", noms: &["personne", "personnes"], adjectifs: &[] },
    Facons { mot: HEURE_SUPPLEMENTAIRE, noms: &[], adjectifs: &[] },
    Facons { mot: "point", noms: &["point", "points"], adjectifs: &[] },
    Facons { mot: REPAS, noms: &["repas"], adjectifs: &[] },
    Facons { mot: "kilomètre", noms: &["kilomètre", "kilomètres", "km"], adjectifs: &[] },
];

const HEURE_SUPPLEMENTAIRE: &str = "heure supplémentaire";

const REPAS: &str = "repas";

pub trait Unique: Grandeur {
    const MOT: &'static str;
}

#[derive(Debug, PartialEq)]
enum DitPar {
    Mot(&'static str),
    Autre,
    NonDit,
}

fn nom_dit(nom: Option<&str>, suite: Option<&str>) -> DitPar {
    let d_une_sorte = suite.is_some_and(|m| ["supplémentaire", "complémentaire", "ouvrable", "ouvré"].contains(&m.trim_end_matches('s')));
    match FACONS.iter().find(|f| nom.is_some_and(|n| f.noms.contains(&n))) {
        Some(f) if !d_une_sorte => DitPar::Mot(f.mot),
        Some(f) if f.mot == "heure" && suite.is_some_and(|m| m.trim_end_matches('s') == "supplémentaire") => DitPar::Mot(HEURE_SUPPLEMENTAIRE),
        _ => DitPar::Autre,
    }
}

fn adjectif_dit(m: &str) -> Option<DitPar> {
    FACONS.iter().find(|f| f.adjectifs.contains(&m)).map(|f| DitPar::Mot(f.mot))
}

fn sans_parentheses(texte: &str) -> String {
    let mut hors = String::new();
    let mut ouvertes = Vec::new();
    for c in texte.chars() {
        match c {
            '(' => {
                ouvertes.push(hors.len());
                hors.push(c);
            }
            ')' => {
                if let Some(debut) = ouvertes.pop() {
                    hors.truncate(debut);
                }
                hors.push(' ');
            }
            _ => hors.push(c),
        }
    }
    hors
}

fn unite_dite_avant(avant: &str) -> Option<DitPar> {
    let clause = avant.rsplit([';', '.', ':', '(', ')']).next()?;
    if let Some((_, sujet)) = clause.trim_end().strip_suffix(" prendra la valeur de").and_then(|c| c.rsplit_once("chaque ")) {
        return Some(nom_dit(sujet.split_whitespace().next(), None));
    }
    let mots: Vec<String> = clause.replace('=', " égal ").split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(str::to_lowercase).collect();
    let egale = ["égal", "égale", "pris", "prise", "vaut", "fait", "correspond", "équivaut", "compte", "compté", "comptée", "décompté", "décomptée"];
    let entre = |m: &&str| egale.contains(m) || ["est", "à", "en", "pour", "une", "présence", "effectif", "effective", "de", "travail"].contains(m);
    let dits = mots.iter().rev().map(String::as_str);
    let lien: Vec<&str> = dits.clone().take_while(entre).collect();
    let mut reste = dits.skip_while(entre);
    match (reste.next(), reste.next()) {
        (Some(nom), Some("1" | "un" | "une" | "chaque")) if lien.iter().any(|m| egale.contains(m)) => Some(nom_dit(Some(nom), None)),
        (Some(nom), Some("1" | "un" | "une" | "chaque")) if lien == ["pour"] => Some(nom_dit(Some(nom), None)).filter(|dit| *dit != DitPar::Autre),
        _ => None,
    }
}

fn sans_faux_nombre(texte: &str) -> String {
    let est_une_annee = |m: &str| m.len() == 4 && (m.starts_with("19") || m.starts_with("20")) && m.chars().all(|c| c.is_ascii_digit());
    let est_un_nom = |m: &str| m.starts_with(char::is_alphabetic) && m.contains(|c: char| c.is_ascii_digit());
    let mots: Vec<&str> = texte.split(' ').collect();
    let date = |k: usize| est_une_annee(mots[k]) && k > 0 && ["pour", "en", "année"].contains(&mots[k - 1]);
    (0..mots.len()).map(|k| if date(k) || est_un_nom(mots[k]) { "" } else { mots[k] }).collect::<Vec<_>>().join(" ")
}

fn montant_fixe_par(avant: &str) -> Option<DitPar> {
    let (_, suite) = avant.rsplit_once("un montant fixé par ")?;
    Some(nom_dit(suite.split(|c: char| !c.is_alphabetic()).next(), None))
}

fn unite_dite_apres(apres: &str) -> Option<DitPar> {
    let hors = sans_parentheses(apres);
    let phrase = hors.split(['.', ';']).next()?;
    let mots: Vec<String> = phrase.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(str::to_lowercase).collect();
    let jusqu_au_nombre = mots.iter().take_while(|m| !m.chars().all(|c| c.is_ascii_digit())).count();
    mots.windows(4).take(jusqu_au_nombre).find_map(|f| match f {
        [verbe, pour, un, nom] if ["compte", "comptent"].contains(&verbe.as_str()) && pour == "pour" && ["1", "un", "une"].contains(&un.as_str()) => Some(nom_dit(Some(nom), None)),
        _ => None,
    })
}

fn de_quoi(avant: &str, apres: &str) -> DitPar {
    let mots = |t: &str| t.split(|c: char| !c.is_alphabetic()).filter(|m| !m.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let apres = match apres.trim_start().trim_start_matches("euros").trim_start().strip_prefix("(valeur au ").and_then(|a| a.split_once(')')) {
        Some((_, suite)) => suite,
        None => apres,
    };
    let sa_phrase = match apres.split_once([';', ',', '.', ':', '(', ')', '|']) {
        Some((d, _)) => d,
        None => apres,
    };
    let suite = mots(sa_phrase);
    let suite = match suite.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["de", "travail", "effectif", ..] => &suite[3..],
        ["de", "travail", ..] => &suite[2..],
        _ => &suite[..],
    };
    let mut s = suite.iter().map(String::as_str).skip_while(|m| ["euro", "euros", "brut", "bruts", "net", "nets"].contains(m)).peekable();
    match s.next() {
        Some("par") => return nom_dit(s.next(), s.next()),
        Some("l") => return nom_dit(s.next(), s.next()),
        Some("de") if s.peek() == Some(&"l") => return nom_dit(s.nth(1), s.next()),
        Some(m) => {
            if let Some(dit) = adjectif_dit(m) {
                return dit;
            }
            if let DitPar::Mot(mot) = nom_dit(Some(m).filter(|m| ![REPAS, "service", "services"].contains(m)), s.next()) {
                return DitPar::Mot(mot);
            }
        }
        None => {}
    }
    if let Some(dit) = unite_dite_avant(avant).or_else(|| unite_dite_apres(apres)).or_else(|| montant_fixe_par(avant)) {
        return dit;
    }
    let hors = sans_parentheses(avant);
    let avant = match hors.rsplit("; ").next().and_then(|phrase| phrase.rsplit('(').next()) {
        Some(sa_phrase) => sa_phrase,
        None => &hors,
    };
    let avant = &sans_faux_nombre(avant);
    let depuis = match avant.char_indices().rfind(|(_, c)| c.is_ascii_digit()) {
        Some((i, c)) => i + c.len_utf8(),
        None => 0,
    };
    match mots(&avant[depuis..]).iter().rev().find_map(|m| adjectif_dit(m)) {
        Some(dit) => dit,
        None => DitPar::NonDit,
    }
}

fn nomme<B: Unique>(texte: &str) -> bool {
    texte.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|m| FACONS.iter().any(|f| f.mot == B::MOT && (f.noms.contains(&m) || f.adjectifs.contains(&m))))
}

fn dit_par<B: Unique>(avant: &str, apres: &str) -> bool {
    de_quoi(avant, apres) == DitPar::Mot(B::MOT)
}

pub trait Nommee: Grandeur {
    const MOTS: &'static [&'static str];
}

impl Nommee for HeuresSupplementaires {
    const MOTS: &'static [&'static str] = &["heures supplémentaires", "heure supplémentaire"];
}

impl Nommee for crate::grandeurs::JoursOuvrables {
    const MOTS: &'static [&'static str] = &["jours ouvrables", "jour ouvrable"];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompteDe<Q>(std::marker::PhantomData<Q>);

impl<Q: Nommee> CompteDe<Q> {
    /// Ce compte, que son texte nomme.
    pub fn dit() -> CompteDe<Q> {
        CompteDe(std::marker::PhantomData)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MajorationDeSalaire(Taux);

impl MajorationDeSalaire {
    /// Ce taux, que son texte dit d'une majoration.
    pub fn dite(taux: Taux) -> MajorationDeSalaire {
        MajorationDeSalaire(taux)
    }

    pub fn taux(self) -> Taux {
        self.0
    }
}

impl ValeurDeTexte for MajorationDeSalaire {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<MajorationDeSalaire, D::Error> {
        <Taux as ValeurDeTexte>::lue(d).map(MajorationDeSalaire)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.0.se_lit_entre(texte, &|avant, _| {
            let phrase = match avant.rsplit_once(". ") {
                Some((_, derniere)) => derniere,
                None => avant,
            };
            phrase.contains("major")
        })
    }
}

impl Unique for NombreDeMois {
    const MOT: &'static str = "mois";
}

impl Unique for crate::grandeurs::Semaines {
    const MOT: &'static str = "semaine";
}

impl Unique for Jours {
    const MOT: &'static str = "jour";
}

impl Unique for Cachets {
    const MOT: &'static str = "cachet";
}

impl Unique for Services {
    const MOT: &'static str = "service";
}

impl Unique for crate::grandeurs::Effectif {
    const MOT: &'static str = "personne";
}

impl Unique for Heures {
    const MOT: &'static str = "heure";
}

impl Unique for HeuresSupplementaires {
    const MOT: &'static str = HEURE_SUPPLEMENTAIRE;
}

impl Unique for crate::grandeurs::Repas {
    const MOT: &'static str = REPAS;
}

impl Unique for crate::grandeurs::Kilometres {
    const MOT: &'static str = "kilomètre";
}

impl Unique for crate::grandeurs::Points {
    const MOT: &'static str = "point";
}

impl<A: NombreDeTexte + Grandeur, B: Unique> ValeurDeTexte for Par<A, B> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Par<A, B>, D::Error> {
        A::lue(d).map(Par::pour_un)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_entre(texte, &|_, _| true)
    }
}

impl<A: NombreDeTexte + Grandeur, B: Unique> NombreDeTexte for Par<A, B> {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        self.pour_un_seul().se_lit_entre(texte, &|avant, apres| dit_par::<B>(avant, apres) && entoure(avant, apres))
    }

    fn se_lit_en_palier(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        self.se_lit_entre(texte, entoure)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Borne<V> {
    sens: Sens,
    nombre: V,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sens {
    InferieurA,
    AuPlus,
    AuMoins,
    AuDela,
}

impl Sens {
    const TOUS: [Sens; 4] = [Sens::InferieurA, Sens::AuPlus, Sens::AuMoins, Sens::AuDela];

    fn mots(self) -> &'static [&'static str] {
        match self {
            Sens::InferieurA => &["inférieur à", "moins de", "avant l'âge de"],
            Sens::AuPlus => &[
                "inférieur ou égal à",
                "égal ou inférieur à",
                "≤ à",
                "au plus",
                "au plus égal à",
                "ne peut excéder",
                "n'excède pas",
                "n'excèdent pas",
                "n'excédant pas",
                "sans pouvoir excéder",
                "sans excéder",
                "ne peut dépasser",
                "jusqu'à",
                "la durée maximale hebdomadaire de travail est de",
                "n'ait pas pour effet de porter cette durée à plus de",
                "que peut recevoir l'assuré pour une période quelconque de trois ans, est fixé à",
            ],
            Sens::AuMoins => &["au moins", "≥", "au moins égal à", "supérieur ou égal à", "égal ou supérieur à", "à partir de", "au moins égal au montant des mêmes cotisations dues pour un salaire égal à", "s'ils justifient de", "alors qu'il compte", "s'il a", "a acquis", "lorsque le salarié a", "le salaire est maintenu par l'employeur dans les conditions suivantes : - ancienneté dans l'entreprise :", "entre", "ayant", "atteint"],
            Sens::AuDela => &["supérieur à", "excède", "excédant une durée de", "dépassant", "plus de", "au-delà de", "au-dessus de", "au dessus de", "après"],
        }
    }

    fn lu(avant: &str, apres: &str) -> Option<Sens> {
        let avant = match avant.strip_suffix("d'") {
            Some(debut) => format!("{debut}de"),
            None => avant.trim_end().to_string(),
        };
        let suite = apres.trim_start();
        let suite = match suite.strip_prefix("salariés ").or_else(|| suite.strip_prefix("par ").and_then(|a| a.split_once(' ')).map(|(_, a)| a)) {
            Some(a) => a,
            None => suite,
        };
        match suite {
            a if a.starts_with("au moins") => return Some(Sens::AuMoins),
            a if ["ou plus", "et plus"].iter().filter_map(|m| a.strip_prefix(m)).any(|reste| ![" de ", " d'", " que "].iter().filter_map(|autre| reste.strip_prefix(autre)).any(un_nombre_commence)) => return Some(Sens::AuMoins),
            a if a.starts_with("au plus") => return Some(Sens::AuPlus),
            _ => {}
        }
        Sens::TOUS.into_iter().filter_map(|s| s.mots().iter().filter(|m| avant.ends_with(*m)).map(|m| m.len()).max().map(|n| (n, s))).max_by_key(|(n, _)| *n).map(|(_, s)| s)
    }
}

impl<V: Copy + PartialOrd> Borne<V> {
    pub fn retient(self, v: V) -> bool {
        match self.sens {
            Sens::InferieurA => v < self.nombre,
            Sens::AuPlus => v <= self.nombre,
            Sens::AuMoins => v >= self.nombre,
            Sens::AuDela => v > self.nombre,
        }
    }

    pub fn franchi(self, v: V) -> bool {
        match self.sens {
            Sens::InferieurA | Sens::AuMoins => v >= self.nombre,
            Sens::AuPlus | Sens::AuDela => v > self.nombre,
        }
    }

    pub fn accomplie(self, v: V) -> bool {
        match self.sens {
            Sens::AuMoins | Sens::AuDela => v >= self.nombre,
            Sens::InferieurA | Sens::AuPlus => v < self.nombre,
        }
    }

    pub fn haut_de_la_tranche(self, v: V) -> V {
        match self.sens {
            Sens::InferieurA | Sens::AuPlus if v > self.nombre => self.nombre,
            _ => v,
        }
    }

    /// La borne que « au plus » dit.
    pub fn au_plus(nombre: V) -> Borne<V> {
        Borne { sens: Sens::AuPlus, nombre }
    }

    /// La borne que « au moins » dit.
    pub fn au_moins(nombre: V) -> Borne<V> {
        Borne { sens: Sens::AuMoins, nombre }
    }

    /// La borne que « plus de » dit.
    pub fn au_dela(nombre: V) -> Borne<V> {
        Borne { sens: Sens::AuDela, nombre }
    }

    /// La borne que « moins de » dit.
    pub fn moins_de(nombre: V) -> Borne<V> {
        Borne { sens: Sens::InferieurA, nombre }
    }

    pub(crate) fn ouvre(self) -> bool {
        matches!(self.sens, Sens::AuMoins | Sens::AuDela)
    }

    pub fn nombre(self) -> V {
        self.nombre
    }

    pub fn reportee<W>(self, sur: impl FnOnce(V) -> W) -> Borne<W> {
        Borne { sens: self.sens, nombre: sur(self.nombre) }
    }
}

impl Borne<Duree<EnMois>> {
    pub fn retient_depuis(self, depuis: &Jour, jour: &Jour) -> R<bool> {
        let anniversaire = depuis.apres(self.nombre())?;
        Ok(match self.sens {
            Sens::InferieurA => *jour < anniversaire,
            Sens::AuPlus => *jour <= anniversaire,
            Sens::AuMoins => *jour >= anniversaire,
            Sens::AuDela => *jour > anniversaire,
        })
    }

    pub fn retient_du_au(self, debut: &Jour, dernier: &Jour) -> R<bool> {
        self.retient_depuis(debut, &dernier.lendemain()?)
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
        self.nombre.se_lit_entre(texte, &|avant, apres| Sens::lu(avant, apres) == Some(self.sens))
    }
}

impl<V: ValeurDeTexte> ValeurDeTexte for Option<V> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<V>, D::Error> {
        <Option<Lue<V>> as serde::Deserialize>::deserialize(d).map(|l| l.map(|Lue(v)| v))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.as_ref().is_none_or(|v| v.se_lit_dans(texte))
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        self.as_ref().is_none_or(|v| v.est_dite_par(textes))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lue<V>(pub V);

impl<'de, V: ValeurDeTexte> serde::Deserialize<'de> for Lue<V> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Lue<V>, D::Error> {
        V::lue(d).map(Lue)
    }
}

macro_rules! grandeurs_de_texte {
    ($($nom:ty => $unites:expr),+ $(,)?) => {$(
        impl ValeurDeTexte for $nom {
            fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<$nom, D::Error> {
                crate::grandeurs::lu::court::deserialize(d)
            }

            fn se_lit_dans(&self, texte: &str) -> bool {
                self.se_lit_entre(texte, &|_, _| true)
            }
        }

        impl NombreDeTexte for $nom {
            fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
                nombre_dit_dans(texte, crate::grandeurs::decimal(self), entoure, $unites)
            }
        }
    )+};
}

grandeurs_de_texte! {
    Taux => &["%", "pour cent", "p. 100", "point"],
    Montant => &["€", "euro"],
    MontantUnitaire => &["€", "euro"],
    Heures => &["heure", "h", "premières heure"],
    HeuresSupplementaires => &["heure", "h", "premières heure"],
    crate::grandeurs::Kilometres => &["km"],
    Jours => &["jour"],
    Cachets => &["cachet"],
    Services => &["service"],
    Minutes => &["minute"],
    Effectif => &[],
}

impl ValeurDeTexte for crate::grandeurs::Points {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<crate::grandeurs::Points, D::Error> {
        crate::grandeurs::lu::court::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_entre(texte, &|_, _| true)
    }
}

impl NombreDeTexte for crate::grandeurs::Points {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        let sans = a_plat(texte).replace("l'indice de référence ", "").replace("l'indice ", "");
        nombre_dit_dans(&sans, crate::grandeurs::decimal(self), entoure, &[])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct MontantDUneCase<G = MontantUnitaire>(G);

impl<G: Copy> MontantDUneCase<G> {
    pub fn montant(self) -> G {
        self.0
    }
}

impl MontantDUneCase {
    pub fn du_tableau<B: Unique>(self, _: PrixDe<B>) -> Par<Montant, B> {
        crate::grandeurs::au_prix_de_sa_case(NonNul::<B>::une().grandeur(), self.0).1
    }

    pub fn peut_etre_d_un_tableau_de<B: Unique>(self, textes: &[&str]) -> bool {
        let meme = |mot: &str| mot == B::MOT || ["jour", "cachet"].contains(&mot) && ["jour", "cachet"].contains(&B::MOT);
        let admis = |avant: &str, apres: &str| match la_rangee_dit(avant).or_else(|| Some(de_quoi(avant, sans_l_euro(apres)))) {
            Some(DitPar::Mot(mot)) => meme(mot),
            Some(DitPar::Autre | DitPar::NonDit) | None => true,
        };
        textes.iter().any(|t| se_lit_dans_une_case(t, self.0, &admis))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrixDe<B>(std::marker::PhantomData<B>);

impl<B: Unique> ValeurDeTexte for PrixDe<B> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PrixDe<B>, D::Error> {
        let mot = <String as serde::Deserialize>::deserialize(d)?;
        match mot == B::MOT {
            true => Ok(PrixDe(std::marker::PhantomData)),
            false => Err(serde::de::Error::custom(format!("cet en-tête dit le prix d'une autre unité que « {} »", B::MOT))),
        }
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.est_dite_par(&[texte])
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        disent_le_prix_de(textes, B::MOT)
    }
}

impl ValeurDeTexte for crate::grandeurs::Unite {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        serde::Deserialize::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.est_dite_par(&[texte])
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        disent_le_prix_de(textes, self.cle())
    }
}

fn disent_le_prix_de(textes: &[&str], mot: &str) -> bool {
    let dites: std::collections::BTreeSet<&str> = textes.iter().flat_map(|t| unites_dites(t)).collect();
    let le_meme = || textes.iter().flat_map(|t| t.split([':', ';', '.'])).any(|phrase| ["jour", "cachet"].iter().all(|m| unites_dites(phrase).contains(m)));
    // Un passage, ou une colonne d'un tableau, qui ne dit que lui.
    let une_colonne = || textes.iter().flat_map(|t| t.lines()).filter(|l| l.contains('|')).flat_map(|l| l.split('|')).any(|c| unites_dites(c) == [mot]);
    let un_passage = || textes.iter().any(|t| !unites_dites(t).is_empty() && unites_dites(t).iter().all(|m| *m == mot));
    // « Cachet de répétition … », « Le cachet minimum … »
    let ouvre = |dit: &str| a_plat(dit).split(|c: char| !c.is_alphanumeric()).find(|m| !["", "le", "la", "l"].contains(m)).and_then(|nom| FACONS.iter().find(|f| f.noms.contains(&nom))).is_some_and(|f| f.mot == mot);
    let une_chose = || textes.iter().flat_map(|t| t.split(['|', '\n'])).any(ouvre);
    // « taux horaire »
    let un_taux = || textes.iter().any(|t| a_plat(t).split("taux ").skip(1).any(|suite| suite.split(|c: char| !c.is_alphabetic()).next().and_then(adjectif_dit).is_some_and(|d| matches!(d, DitPar::Mot(m) if m == mot))));
    dites.contains(mot) && (dites.len() == 1 || une_colonne() || un_passage() || une_chose() || un_taux() || dites.iter().all(|m| ["jour", "cachet"].contains(m)) && le_meme())
}

fn unites_dites(texte: &str) -> Vec<&'static str> {
    let texte = a_plat(texte).replace('€', " euros ");
    let mut dehors = String::new();
    for (k, morceau) in texte.split('(').enumerate() {
        match morceau.split_once(')') {
            Some((dedans, suite)) if k > 0 && dedans.chars().any(|c| c.is_ascii_digit()) => dehors += suite,
            _ => dehors += morceau,
        }
        dehors.push(' ');
    }
    let phrase = dehors.replace(',', " , ");
    let mots: Vec<&str> = phrase.split(|c: char| !c.is_alphanumeric() && c != ',').filter(|m| !m.is_empty()).collect();
    let est_un_nombre = |m: &str| m.chars().all(|c| c.is_ascii_digit()) || (!["un", "une"].contains(&m) && en_lettres(m).is_some_and(|(_, reste)| reste.is_empty()));
    let est_un_temps = |m: &str| FACONS.iter().any(|f| f.noms.contains(&m));
    (0..mots.len())
        .filter_map(|i| {
            let f = FACONS.iter().find(|f| f.noms.contains(&mots[i]) || f.adjectifs.contains(&mots[i]))?;
            let avant = i.checked_sub(1).map(|k| mots[k]);
            let compte = !f.adjectifs.contains(&mots[i]) && avant.is_some_and(|m| est_un_nombre(m) || m == "des");
            let d_une_duree = (f.adjectifs.contains(&mots[i]) || avant == Some("par")) && mots[..i].iter().rev().find(|m| !["de", "travail", "effectif", "par", "minimale", "maximale"].contains(m)).is_some_and(|m| *m == "durée" || est_un_temps(m));
            let horaire = |k: usize| k > 0 && mots[k] == "horaire" && mots[k - 1] == "un";
            let un_horaire = horaire(i) || i > 0 && horaire(i - 1);
            let du_mois = mots[i] == "mensuel" && (mots[..i].ends_with(&["pour", "un", "horaire"]) || mots[..i].ends_with(&["heures", "de", "travail"]) && mots[..i - 3].iter().rev().find(|m| **m != "," && !est_un_nombre(m)) == Some(&"pour"));
            let contenu = matches!(avant, Some("un" | "une")) && mots[..i].contains(&"avec");
            let compte_par = avant == Some("par") && i >= 4 && mots[i - 4..i - 2] == ["nombre", "de"];
            let une_date = mots[i] == "année" && mots.get(i + 1).is_some_and(|m| m.len() == 4 && est_un_nombre(m));
            let dite = match f.adjectifs.contains(&mots[i]) {
                true => DitPar::Mot(f.mot),
                false => nom_dit(Some(mots[i]), mots.get(i + 1).copied()),
            };
            match dite {
                DitPar::Mot(REPAS) if avant != Some("par") => None,
                DitPar::Mot(mot) if du_mois || !compte && !contenu && !compte_par && !d_une_duree && !un_horaire && !une_date => Some(mot),
                _ => None,
            }
        })
        .collect()
}

pub trait DUneCase: crate::grandeurs::Fractionnable {
    fn est_dit(avant: &str, apres: &str) -> bool;
}

impl DUneCase for Montant {
    fn est_dit(_: &str, _: &str) -> bool {
        true
    }
}

impl DUneCase for MontantUnitaire {
    fn est_dit(_: &str, _: &str) -> bool {
        true
    }
}

impl<B: Unique> DUneCase for Par<Montant, B> {
    fn est_dit(avant: &str, apres: &str) -> bool {
        if let Some(dit) = la_rangee_dit(avant) {
            return dit == DitPar::Mot(B::MOT);
        }
        dit_par::<B>(avant, sans_l_euro(apres))
    }
}

fn sans_l_euro(apres: &str) -> &str {
    apres.trim_start().trim_start_matches('€').trim_start_matches("euros").trim_start_matches("euro")
}

fn se_lit_dans_une_case<G: Grandeur>(texte: &str, m: G, dit: &dyn Fn(&str, &str) -> bool) -> bool {
    let texte = a_plat(texte);
    let d_une_case = |avant: &str, apres: &str| {
        let ecrit = &texte[avant.len()..texte.len() - apres.len()];
        let au_centime = ecrit.rsplit_once([',', '.']).is_some_and(|(_, c)| c.len() == 2);
        let fin = apres.trim_start();
        let seul = avant.trim_end().ends_with(';') && fin.starts_with(';');
        (au_centime || seul || fin.is_empty() || fin.starts_with('€') || fin.starts_with("euro") || fin.starts_with(['[', '|'])) && dit(avant, apres)
    };
    nombre_dit_dans(&texte, crate::grandeurs::decimal(m), &d_une_case, &[])
}

fn la_rangee_dit(avant: &str) -> Option<DitPar> {
    let mut mots = avant.split_whitespace().rev().skip_while(|m| m.chars().all(|c| c.is_ascii_digit() || [',', '|'].contains(&c)));
    let nom = mots.next();
    mots.next().filter(|m| *m == "par").map(|_| nom_dit(nom, None))
}

impl<G: DUneCase> ValeurDeTexte for MontantDUneCase<G> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<MontantDUneCase<G>, D::Error> {
        <MontantUnitaire as ValeurDeTexte>::lue(d).map(|m| MontantDUneCase(crate::grandeurs::du_decimal(crate::grandeurs::decimal(m))))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        se_lit_dans_une_case(texte, self.0, &G::est_dit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct TauxDUneCase(Taux);

impl TauxDUneCase {
    pub fn taux(self) -> Taux {
        self.0
    }
}

impl ValeurDeTexte for TauxDUneCase {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TauxDUneCase, D::Error> {
        <Taux as ValeurDeTexte>::lue(d).map(TauxDUneCase)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let seul = |avant: &str, apres: &str| (avant.ends_with(';') && apres.starts_with(';')) || (avant.to_lowercase().ends_with("<taux>") && apres.starts_with("</"));
        self.0.se_lit_dans(texte) || nombre_dit_dans(&a_plat(texte), crate::grandeurs::decimal(self.0), &seul, &[])
    }
}

impl<G: Grandeur + ValeurDeTexte> ValeurDeTexte for NonNul<G> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NonNul<G>, D::Error> {
        NonNul::de(G::lue(d)?).ok_or_else(|| serde::de::Error::custom("un diviseur nul"))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.grandeur().se_lit_dans(texte)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diviseur<G: Grandeur>(NonNul<G>);

impl<G: crate::grandeurs::Fractionnable> Diviseur<G> {
    /// Ce nombre par lequel le texte divise.
    pub fn dit(n: Coefficient) -> Option<Diviseur<G>> {
        NonNul::de(crate::grandeurs::du_decimal(crate::grandeurs::decimal(n))).map(Diviseur)
    }
}

impl<G: Grandeur> Diviseur<G> {
    pub fn nombre(self) -> NonNul<G> {
        self.0
    }
}

impl<G: Grandeur> ValeurDeTexte for Diviseur<G> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Diviseur<G>, D::Error> {
        let nombre: G = crate::grandeurs::lu::court::deserialize(d)?;
        NonNul::de(nombre).map(Diviseur).ok_or_else(|| serde::de::Error::custom("rien ne se divise par zero"))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, crate::grandeurs::decimal(self.0.grandeur()), &|avant, _| avant.trim_end().ends_with(['/', '÷']) || avant.trim_end().ends_with("] :") || dit_l_operation(avant, "divisant"), &[])
    }
}

fn un_nombre_commence(texte: &str) -> bool {
    let texte = texte.trim_start();
    texte.starts_with(|c: char| c.is_ascii_digit()) || en_lettres(texte).is_some()
}

fn dit_l_operation(avant: &str, operation: &str) -> bool {
    let avant = sans_parentheses(avant);
    avant.trim_end().ends_with(" par")
        && avant.rsplit_once(operation).is_some_and(|(_, entre)| {
            !entre.contains([';', '.', ':']) && !entre.split(" par ").skip(1).any(un_nombre_commence) && !["divis", "multipli"].iter().any(|autre| entre.contains(autre))
        })
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Fois(Coefficient);

impl Fois {
    /// Ce nombre que le texte fait suivre de « fois ».
    pub fn dit(n: Coefficient) -> Fois {
        Fois(n)
    }

    pub fn le_montant(self, m: Montant) -> Montant {
        m * self.0
    }

    /// Un prix, tant de fois.
    pub fn le_prix_de<B: Grandeur>(self, p: Par<Montant, B>) -> Par<Montant, B> {
        p.fois_part(self.0)
    }

    pub fn le_prix<B: Grandeur>(self, p: Par<Montant, B>) -> Montant {
        p.tant_de_fois(crate::grandeurs::decimal(self.0))
    }

    pub fn nombre(self) -> Coefficient {
        self.0
    }

    /// Ce nombre, dans l'unite que la phrase dit ailleurs.
    pub fn autant_de<G: crate::grandeurs::Fractionnable>(self) -> G {
        crate::grandeurs::du_decimal(crate::grandeurs::decimal(self.0))
    }

    /// Autant de cachets que ces jours, un par jour.
    pub fn cachets(self, jours: Duree<EnJours>) -> Option<NonNul<Cachets>> {
        let cachets = Cachets::du_compte(jours.compte());
        NonNul::de(cachets).filter(|_| crate::grandeurs::decimal(cachets) == crate::grandeurs::decimal(self.0))
    }
}

impl std::fmt::Display for Fois {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&crate::texte::virgule(self.0))
    }
}

impl ValeurDeTexte for Fois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Fois, D::Error> {
        crate::grandeurs::lu::court::deserialize(d).map(Fois)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_entre(texte, &|_, _| true)
    }
}

impl NombreDeTexte for Fois {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        let n = crate::grandeurs::decimal(self.0);
        let signe = |avant: &str, apres: &str| {
            let (avant, apres) = (avant.trim_end(), apres.trim_start());
            avant.ends_with(['×', '*']) || avant.ends_with(" x") || apres.starts_with(['×', '*']) || apres.starts_with("x ")
        };
        let dit = |avant: &str, apres: &str| dit_l_operation(avant, "multipliant") || [" affecté du coefficient", " affecté d'un coefficient de"].iter().any(|m| avant.trim_end().ends_with(m)) || signe(avant, apres);
        nombre_dit_dans(texte, n, entoure, &["fois", "plafond"]) || nombre_dit_dans(texte, n, &|avant, apres| dit(avant, apres) && entoure(avant, apres), &[])
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NombreFixe(Coefficient);

impl NombreFixe {
    pub fn nombre(self) -> Coefficient {
        self.0
    }
}

impl ValeurDeTexte for NombreFixe {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NombreFixe, D::Error> {
        crate::grandeurs::lu::court::deserialize(d).map(NombreFixe)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let dit = |avant: &str| avant.trim_end().ends_with('=') || ["fixée à", "fixé à", "est égal à", "et à"].iter().any(|m| avant.trim_end().ends_with(m));
        let nu = |apres: &str| apres.trim_start().is_empty() || apres.trim_start().starts_with(['.', ',', ';', ')']) || apres.starts_with(" pour ");
        nombre_dit_dans(texte, crate::grandeurs::decimal(self.0), &|avant, apres| dit(avant) && nu(apres), &[])
    }
}

impl ValeurDeTexte for MoisDeSalaire {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<MoisDeSalaire, D::Error> {
        <MoisDeSalaire as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, self.nombre(), &|_, _| true, &["mois", "fois le salaire"])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DureeCivile {
    Jours(Duree<EnJours>),
    Mois(Duree<EnMois>),
}

impl DureeCivile {
    #[track_caller]
    pub fn apres(self, depuis: &Jour) -> R<Jour> {
        match self {
            DureeCivile::Jours(d) => depuis.apres(d),
            DureeCivile::Mois(d) => depuis.apres(d),
        }
    }
}

impl ValeurDeTexte for DureeCivile {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DureeCivile, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Ecrite {
            Jours(Lue<Duree<EnJours>>),
            Mois(Lue<Duree<EnMois>>),
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Jours(Lue(d)) => DureeCivile::Jours(d),
            Ecrite::Mois(Lue(d)) => DureeCivile::Mois(d),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            DureeCivile::Jours(d) => d.se_lit_dans(texte),
            DureeCivile::Mois(d) => d.se_lit_dans(texte),
        }
    }
}

impl ValeurDeTexte for Duree<EnJours> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Duree<EnJours>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Ecrite {
            Heures(u32),
            Jours(u32),
            Semaines(u32),
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Heures(n) if n.is_multiple_of(HEURES_D_UN_JOUR) => Duree::jours(n / HEURES_D_UN_JOUR),
            Ecrite::Heures(n) => return Err(serde::de::Error::custom(format!("{} heures ne font pas des jours entiers", n))),
            Ecrite::Jours(n) => Duree::jours(n),
            Ecrite::Semaines(n) => Duree::jours(n * JOURS_D_UNE_SEMAINE),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_entre(texte, &|_, _| true)
    }
}

impl NombreDeTexte for Duree<EnJours> {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        duree_dite_dans(texte, self.jours_a_ecrire(), entoure, &[(1, "jour"), (1, "premiers jour"), (JOURS_D_UNE_SEMAINE, "semaine"), (JOURS_D_UNE_SEMAINE, "premières semaine")])
            || nombre_dit_dans(texte, Decimal::from(self.jours_a_ecrire() * HEURES_D_UN_JOUR), entoure, &["heure"])
    }
}

impl Duree<EnMois> {
    /// La duree sans interruption par laquelle ce texte commence (« douze mois consécutifs », « quatre ans »), et ce qui la suit.
    pub fn en_tete(texte: &str) -> Option<(Duree<EnMois>, &str)> {
        let (n, suite) = entier_en_tete(texte)?;
        let suite = suite.trim_start();
        [("mois consécutifs", Duree::mois(n)), ("années civiles consécutives", Duree::annees(n)), ("ans", Duree::annees(n))].into_iter().find_map(|(unite, d)| Some((d, suite.strip_prefix(unite)?)))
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
        self.se_lit_entre(texte, &|_, _| true)
    }
}

impl NombreDeTexte for Duree<EnMois> {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        duree_dite_dans(texte, self.mois_a_ecrire(), entoure, &[(1, "mois"), (1, "derniers mois"), (1, "premiers mois"), (MOIS_D_UNE_ANNEE, "an")])
    }
}

impl ValeurDeTexte for JoursOuvrables {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JoursOuvrables, D::Error> {
        crate::grandeurs::lu::court::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_entre(texte, &|_, _| true)
    }
}

impl NombreDeTexte for JoursOuvrables {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        let n = crate::grandeurs::decimal(self);
        nombre_dit_dans(texte, n, entoure, &["jours ouvrables", "jour ouvrable"])
            || nombre_dit_dans(texte, n, &|avant, apres| apres.trim_start().strip_prefix("ouvrables").is_some_and(|suite| !suite.starts_with(" et demi") && !suite.starts_with(" 1/2") && entoure(avant, suite)), &["jour"])
    }
}

impl ValeurDeTexte for DelaiEnJoursOuvrables {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DelaiEnJoursOuvrables, D::Error> {
        <DelaiEnJoursOuvrables as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.a_ecrire()), &|_, _| true, &["jours ouvrables"])
    }
}

impl ValeurDeTexte for JoursOuvres {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JoursOuvres, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(JoursOuvres::de)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.nombre()), &|_, _| true, &["jours ouvrés"])
    }
}

impl Duree<EnMois> {
    /// La part d'un mois dans leur somme.
    pub fn part_par_mois(self) -> Option<FractionDeTexte> {
        std::num::NonZeroU32::new(self.mois_a_ecrire()).map(|denominateur| FractionDeTexte { numerateur: 1, denominateur })
    }
}

impl FractionDeTexte {
    pub const fn de_texte(numerateur: u32, denominateur: std::num::NonZeroU32) -> FractionDeTexte {
        FractionDeTexte { numerateur, denominateur }
    }

    /// Tant de quarts.
    pub fn quarts(combien: crate::grandeurs::Coefficient) -> Option<FractionDeTexte> {
        FractionDeTexte::ecrite(&format!("{}/4", crate::texte::virgule(crate::grandeurs::courte(combien))))
    }

    /// « sept cent trentième du », « dixième des », « deux tiers de » : tant de parts.
    pub fn en_lettres(mots: &[String]) -> Option<(FractionDeTexte, &[String])> {
        let tiers = |mots: &[String]| mots.first().is_some_and(|m| m == "tiers");
        let (numerateur, denominateur, suite) = match mots {
            [_, suite @ ..] if tiers(mots) => (1, 3, suite),
            [quart, suite @ ..] if quart == "quart" => (1, 4, suite),
            [combien, reste @ ..] if tiers(reste) => (nombre_du_mot(combien)?, 3, &reste[1..]),
            _ => rang_en_tete(mots).filter(|(n, _)| *n > 2).map(|(n, suite)| (1, n, suite))?,
        };
        let part = match suite {
            [de, ..] if ["du", "de", "des", "d"].contains(&de.as_str()) => true,
            // « le dixième, sur la tranche ».
            [sur, la, tranche, ..] if sur == "sur" && la == "la" && tranche == "tranche" => true,
            // « le dixième et le tiers des heures ».
            [et, le, autre @ ..] if et == "et" && le == "le" => FractionDeTexte::en_lettres(autre).is_some(),
            _ => false,
        };
        Some((FractionDeTexte { numerateur, denominateur: std::num::NonZeroU32::new(denominateur).filter(|_| part)? }, suite))
    }

    pub fn ecrite(texte: &str) -> Option<FractionDeTexte> {
        let entier = |s: &str| (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
        let (n, d) = texte.split_once('/')?;
        let d = d.trim_end_matches("ème");
        Some(FractionDeTexte { numerateur: entier(n)?, denominateur: std::num::NonZeroU32::new(entier(d)?)? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FractionDeTexte {
    numerateur: u32,
    denominateur: std::num::NonZeroU32,
}

impl FractionDeTexte {
    /// « 1/365 » : ce par quoi elle divise.
    pub fn diviseur(self) -> Option<Coefficient> {
        (self.numerateur == 1).then(|| crate::grandeurs::du_decimal(Decimal::from(self.denominateur.get())))
    }

    pub(crate) fn exacte(self) -> crate::fraction::Fraction {
        crate::fraction::Fraction::de(i128::from(self.numerateur), u128::from(self.denominateur.get()))
    }

    pub fn de<G: crate::grandeurs::Grandeur>(self, g: G) -> G {
        crate::grandeurs::fraction_de(g, self.numerateur, self.denominateur.get())
    }

    pub fn le_tout<G: crate::grandeurs::Grandeur>(self, g: G) -> G {
        crate::grandeurs::fraction_de(g, self.denominateur.get(), self.numerateur)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractionPar<A, B>(FractionDeTexte, std::marker::PhantomData<(A, B)>);

impl<A: Unique, B: Unique> FractionPar<A, B> {
    /// Cette fraction, que son texte dit de l'un par l'autre.
    pub fn dite(fraction: FractionDeTexte) -> FractionPar<A, B> {
        FractionPar(fraction, std::marker::PhantomData)
    }

    pub fn par(self) -> Par<A, B> {
        Par::en_fraction(self.0.numerateur, self.0.denominateur.get())
    }
}

impl ValeurDeTexte for FractionPar<crate::grandeurs::Semaines, NombreDeMois> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        <FractionDeTexte as ValeurDeTexte>::lue(d).map(|f| FractionPar(f, std::marker::PhantomData))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.0.se_lit_dans(texte) && nomme::<crate::grandeurs::Semaines>(texte) && nomme::<NombreDeMois>(texte)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuProrata<Q>(std::marker::PhantomData<Q>);

const AU_PRORATA: [&[&str]; 18] = [
    &["au", "prorata"],
    &["à", "due", "proportion"],
    &["à", "proportion"],
    &["en", "proportion"],
    &["proportionnel", "à"],
    &["proportionnel", "au"],
    &["proportionnelle", "à"],
    &["proportionnelle", "au"],
    &["proportionnellement", "à"],
    &["proportionnellement", "au"],
    &["proportionnel", "aux"],
    &["proportionnelle", "aux"],
    &["proportionnellement", "aux"],
    &["proportionnels", "à"],
    &["proportionnelles", "à"],
    &["selon", "le", "rapport", "entre"],
    &["proratisé", "pour", "ne", "tenir", "compte", "que"],
    &["proratisé", "pour", "tenir", "compte"],
];

pub trait Proportionnee: Grandeur {
    const MOTS: &'static [&'static [&'static str]];
    const DU_TEMPS: bool = false;
}

impl Proportionnee for Jours {
    const MOTS: &'static [&'static [&'static str]] = &[&["jours"], &["jour"], &["temps", "passé"], &["période", "d", "absence"]];
    const DU_TEMPS: bool = true;
}

impl Proportionnee for Heures {
    const MOTS: &'static [&'static [&'static str]] = &[
        &["heures"],
        &["heure"],
        &["temps", "de", "travail"],
        &["durée", "de", "travail"],
        &["durée", "du", "travail"],
        &["durée", "de", "son", "travail"],
        &["durée", "annuelle", "de", "travail"],
    ];
}

impl Proportionnee for Montant {
    const MOTS: &'static [&'static [&'static str]] = &[&["montant"], &["salaire"], &["rémunération"], &["part", "de", "la", "rémunération"], &["revenus", "d", "activité"]];
}

impl Proportionnee for Taux {
    const MOTS: &'static [&'static [&'static str]] = &[&["taux"]];
}

fn nomme_aussitot<Q: Proportionnee>(mots: &[String]) -> bool {
    let introduit = |m: &&String| ["du", "de", "des", "d", "la", "le", "les", "l", "leur", "leurs", "son", "sa", "ses", "ce", "cette", "ces", "nombre"].contains(&m.as_str()) || m.chars().all(|c| c.is_ascii_digit());
    let reste = &mots[mots.iter().take_while(introduit).count()..];
    Q::MOTS.iter().any(|m| ces_mots_d_abord(reste, m))
}

fn ces_mots_d_abord(mots: &[String], voulus: &[&str]) -> bool {
    mots.len() >= voulus.len() && mots.iter().zip(voulus).all(|(a, b)| a == b)
}

fn dit_au_prorata<Q: Proportionnee>(texte: &str) -> bool {
    texte.replace(" art. ", " art ").replace("(art. ", "(art ").replace(". ", ";").split(';').any(phrase_au_prorata::<Q>)
}

fn phrase_au_prorata<Q: Proportionnee>(texte: &str) -> bool {
    let mots_de = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(str::to_string).collect::<Vec<String>>();
    let mots = mots_de(texte);
    let propositions: Vec<usize> = texte.split(',').enumerate().flat_map(|(rang, p)| mots_de(p).into_iter().map(move |_| rang)).collect();
    let d_une_facon = (0..mots.len()).any(|i| {
        let ici = &mots[i..];
        let nie = |k: usize| match mots[k].as_str() {
            "pas" | "jamais" => propositions[k] == propositions[i],
            "sans" | "ni" | "aucun" if k + 1 == i => true,
            "sans" | "ni" => propositions[k] == propositions[i] && mots[k + 1..i].iter().any(|m| m == "être" || ["rédui", "réduct", "diminu", "proratis"].iter().any(|d| m.starts_with(d))),
            "aucun" => mots.get(k + 1).is_some_and(|m| m == "cas"),
            _ => false,
        };
        let contraire = (i.saturating_sub(5)..i).any(nie) || (i > 0 && mots[i - 1] == "inversement");
        !contraire
            && (AU_PRORATA.iter().any(|f| ces_mots_d_abord(ici, f) && nomme_aussitot::<Q>(&ici[f.len()..]))
            || (Q::DU_TEMPS && (ces_mots_d_abord(ici, &["prorata", "temporis"]) || ces_mots_d_abord(ici, &["pro", "rata", "temporis"])))
            || (ces_mots_d_abord(ici, &["compte", "tenu"]) && nomme_aussitot::<Q>(&ici[2..]) && ici.iter().any(|m| m.starts_with("proportionnel"))))
    });
    d_une_facon
        || texte.match_indices('/').any(|(i, _)| texte[..i].rsplit_once('(').is_some_and(|(_, haut)| nomme_aussitot::<Q>(&mots_de(haut))) && nomme_aussitot::<Q>(&mots_de(&texte[i + 1..])))
}

impl<Q: Proportionnee> AuProrata<Q> {
    pub const fn dit() -> AuProrata<Q> {
        AuProrata(std::marker::PhantomData)
    }

    pub fn de<G: crate::grandeurs::Fractionnable>(self, g: G, part: Q, tout: crate::grandeurs::NonNul<Q>) -> G {
        self.pour_chacun(g, tout) * part
    }

    pub fn pour_chacun<G: Grandeur>(self, g: G, tout: crate::grandeurs::NonNul<Q>) -> Par<G, Q> {
        Par::de(g, tout)
    }
}

impl<Q: Proportionnee> ValeurDeTexte for AuProrata<Q> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AuProrata<Q>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum Dit {
            AuProrata,
        }
        <Dit as serde::Deserialize>::deserialize(d).map(|Dit::AuProrata| AuProrata(std::marker::PhantomData))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        dit_au_prorata::<Q>(texte)
    }
}

impl std::fmt::Display for FractionDeTexte {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}/{}", self.numerateur, self.denominateur)
    }
}

impl ValeurDeTexte for FractionDeTexte {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<FractionDeTexte, D::Error> {
        let f = <FractionDeTexte as serde::Deserialize>::deserialize(d)?;
        match f.numerateur {
            0 => Err(serde::de::Error::custom("une fraction nulle")),
            _ => Ok(f),
        }
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let nom: &[&str] = match self.denominateur.get() {
            1 => &["totalité"],
            2 => &["demi", "moitié"],
            3 => &["tiers"],
            4 => &["quart"],
            _ => &[],
        };
        let den = self.denominateur.get();
        let nomme = |m: &str| nom.contains(&m) || nom.contains(&m.trim_end_matches('s')) || (den > 4 && rang_du_mot(m.trim_end_matches('s')) == Some(den));
        let plat = a_plat(texte);
        let mots: Vec<&str> = plat.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
        let en_un_mot = match den {
            1 => mots.iter().any(|m| ["entièrement", "totalement", "intégralement"].contains(m)),
            2 => mots.windows(2).any(|m| m == ["à", "parité"] || m == ["part", "égal"] || m == ["demi", "tarif"]),
            _ => false,
        };
        if self.numerateur == 1 && en_un_mot {
            return true;
        }
        if self.numerateur == 1 && mots.windows(2).any(|m| nomme(m[1]) && (["le", "du", "au"].contains(&m[0]) || (den < 5 && m[0] == "la") || m == ["de", "moitié"])) {
            return true;
        }
        let au_centieme = Decimal::from(u64::from(self.numerateur) * 10_000 / u64::from(den)) / Decimal::ONE_HUNDRED;
        if nombre_dit_dans(texte, au_centieme, &|_, _| true, &["%"]) {
            return true;
        }
        let n = Decimal::from(self.numerateur);
        nombres_d_un_texte(&plat).into_iter().any(|(_, dit, reste)| {
            let en_chiffres = reste.strip_prefix('/').and_then(en_chiffres).is_some_and(|(sous, _)| !sous.is_zero() && dit * Decimal::from(den) == sous * n);
            en_chiffres || (dit == n && mots_de(reste).first().is_some_and(|m| nomme(m) || m.split('-').next().is_some_and(nomme)))
        })
    }
}

impl<V: ValeurDeTexte> ValeurDeTexte for Vec<V> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<V>, D::Error> {
        Ok(<Vec<Lue<V>> as serde::Deserialize>::deserialize(d)?.into_iter().map(|v| v.0).collect())
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        !self.is_empty() && self.iter().all(|v| v.se_lit_dans(texte))
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        !self.is_empty() && self.iter().all(|v| v.est_dite_par(textes))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rang<U: UniteDeDuree>(Duree<U>);

impl<U: UniteDeDuree> Rang<U> {
    pub fn duree(self) -> Duree<U> {
        self.0
    }
}

impl Rang<EnMois> {
    pub fn dernier_de(duree: Duree<EnMois>) -> Rang<EnMois> {
        Rang(duree)
    }

    pub fn apres(duree: Duree<EnMois>) -> Rang<EnMois> {
        Rang(duree.plus(Duree::UN_MOIS))
    }
}

impl std::fmt::Display for Rang<EnMois> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.0.mois_a_ecrire() {
            1 => f.write_str("1er"),
            n => write!(f, "{}e", n),
        }
    }
}

impl std::fmt::Display for Rang<EnJours> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.0.jours_a_ecrire() {
            1 => f.write_str("1er"),
            n => write!(f, "{}e", n),
        }
    }
}

impl ValeurDeTexte for Rang<EnJours> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Rang<EnJours>, D::Error> {
        <Duree<EnJours> as ValeurDeTexte>::lue(d).map(Rang)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let n = self.0.jours_a_ecrire();
        rang_dit_dans(texte, n, "jour") || (n.is_multiple_of(JOURS_D_UNE_SEMAINE) && rang_dit_dans(texte, n / JOURS_D_UNE_SEMAINE, "semaine"))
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

pub fn mois_qui_se_suivent(texte: &str, duree: Duree<EnMois>) -> bool {
    let plat = a_plat(texte);
    let mots = mots_de(&plat);
    mots.iter().enumerate().filter(|(_, m)| **m == "mois").any(|(i, _)| {
        let rangs: Vec<u32> = mots[..i].iter().rev().filter(|m| **m != "et").map_while(|m| rang_du_mot(m)).collect();
        rangs.len() > 1 && rangs.windows(2).all(|r| r[1] + 1 == r[0]) && u32::try_from(rangs.len()).is_ok_and(|n| Duree::mois(n) == duree)
    })
}

pub fn rang_dit_dans(texte: &str, n: u32, unite: &str) -> bool {
    let plat = a_plat(texte);
    mots_de(&plat).windows(2).any(|m| rang_du_mot(m[0]) == Some(n) && m[1].trim_end_matches('s') == unite.trim_end_matches('s'))
}

pub(crate) fn mots_de(plat: &str) -> Vec<&str> {
    plat.split(|c: char| !c.is_alphanumeric() && c != '-').map(|m| m.trim_matches('-')).filter(|m| !m.is_empty()).collect()
}

pub(crate) fn rang_du_mot(mot: &str) -> Option<u32> {
    match mot {
        "premier" | "première" => return Some(1),
        "second" | "seconde" => return Some(2),
        _ => {}
    }
    let chiffres = mot.bytes().take_while(u8::is_ascii_digit).count();
    if chiffres > 0 {
        return ["er", "re", "ère", "e", "ème"].contains(&&mot[chiffres..]).then(|| mot[..chiffres].parse().ok()).flatten();
    }
    let racine = mot.strip_suffix("ième")?;
    let (devant, dernier) = match racine.rsplit_once('-') {
        Some((d, r)) => (d, r),
        None => ("", racine),
    };
    let dernier = match dernier {
        "cinqu" => "cinq".to_string(),
        "neuv" => "neuf".to_string(),
        d if nombre_du_mot(d).is_some() => d.to_string(),
        d => format!("{}e", d),
    };
    let cardinal = format!("{} {}", devant, dernier);
    let (n, suite) = en_lettres(cardinal.trim_start())?;
    u32::try_from(n).ok().filter(|_| suite.is_empty())
}

impl JourDUnMois {
    /// Le jour par lequel ce texte commence (« 5 de ce mois »), et ce qui le suit.
    pub fn en_tete(texte: &str) -> Option<(JourDUnMois, &str)> {
        let (n, suite) = entier_en_tete(texte)?;
        let suite = suite.trim_start();
        Some((JourDUnMois(n), suite.strip_prefix("de ce mois").or_else(|| suite.strip_prefix("du mois").filter(|s| !s.trim_start().starts_with("suivant")))?))
    }
}

impl ValeurDeTexte for JourDUnMois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JourDUnMois, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(JourDUnMois)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.0), &|avant, _| avant.trim_end().ends_with("le"), &["de ce mois", "du mois"])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Port(u16);

impl Port {
    pub fn numero(self) -> u16 {
        self.0
    }
}

impl ValeurDeTexte for Port {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Port, D::Error> {
        <u16 as serde::Deserialize>::deserialize(d).map(Port)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        code_dit_dans(texte, &self.0.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JourDUneAnnee {
    jour: u32,
    mois: MoisDeLAnnee,
}

impl JourDUneAnnee {
    pub fn dit(jour: u32, mois: MoisDeLAnnee) -> Option<JourDUneAnnee> {
        (1..=31).contains(&jour).then_some(JourDUneAnnee { jour, mois })
    }

    pub fn de(self, an: Annee) -> R<Jour> {
        an.mois(self.mois).jour_exige(self.jour)
    }

    /// Le dernier de ces jours, au plus tard `au`.
    pub fn le_dernier_au(self, au: Jour) -> R<Jour> {
        let de_l_annee = self.de(Annee::du_jour(&au))?;
        if de_l_annee <= au { Ok(de_l_annee) } else { self.de(Annee::du_jour(&au).precedente()?) }
    }

    /// LE MOIS QU'OUVRE CE JOUR, quand il suit `fin` et qu'une annee entiere les separe.
    pub fn apres_la_fin(self, fin: JourDUneAnnee) -> Option<MoisDeLAnnee> {
        let an = Annee::nouvelle(2001).ok()?;
        let suit = fin.de(an).ok()?.lendemain().ok()?;
        (self.jour == 1 && (suit == self.de(an).ok()? || suit == self.de(an.suivante().ok()?).ok()?)).then_some(self.mois)
    }
}

impl std::fmt::Display for JourDUneAnnee {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let rang = if self.jour == 1 { "er" } else { "" };
        write!(f, "{}{} {}", self.jour, rang, self.mois.nom(Graphie::Accentuee).to_lowercase())
    }
}

impl ValeurDeTexte for JourDUneAnnee {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JourDUneAnnee, D::Error> {
        <JourDUneAnnee as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let mois = self.mois.nom(Graphie::Accentuee).to_lowercase();
        nombre_dit_dans(texte, Decimal::from(self.jour), &|_, _| true, &[&mois]) || (self.jour == 1 && a_plat(texte).contains(&format!(" 1er {}", mois)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DernierJour {
    AuPlusTard(JourDUneAnnee),
    Avant(JourDUneAnnee),
}

impl DernierJour {
    pub fn de(self, an: Annee) -> R<Jour> {
        match self {
            DernierJour::AuPlusTard(j) => j.de(an),
            DernierJour::Avant(j) => Ok(j.de(an)?.veille()?),
        }
    }

    pub fn dit(self, an: Annee) -> String {
        match self {
            DernierJour::AuPlusTard(j) => format!("au plus tard le {} {}", j, an),
            DernierJour::Avant(j) => format!("avant le {} {}", j, an),
        }
    }
}

impl ValeurDeTexte for Mois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Mois, D::Error> {
        <Mois as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let dit = self.libelle(Graphie::Accentuee).to_lowercase();
        a_plat(texte).split(&dit).skip(1).any(|suite| !suite.starts_with(|c: char| c.is_ascii_digit()))
    }
}

impl ValeurDeTexte for Annee {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Annee, D::Error> {
        <Annee as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.split(|c: char| !c.is_alphanumeric()).any(|m| m == self.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ages {
    De(u32, u32),
    Borne(Borne<Duree<EnMois>>),
}

impl Ages {
    /// « seize à dix-sept ans », « vingt-et-un an à vingt-cinq ans » en tete de ces mots, et ce qui les suit.
    pub fn d_un_age_a_l_autre(mots: &[String]) -> Option<(Ages, &[String])> {
        let texte = mots.join(" ");
        let (de, suite) = entier_en_tete(&texte)?;
        let suite = ["ans à ", "an à ", "à "].iter().find_map(|lien| suite.trim_start().strip_prefix(lien))?;
        let (a, suite) = entier_en_tete(suite)?;
        let suite = suite.trim_start().strip_prefix("ans")?;
        let restent = suite.split_whitespace().count();
        Some((Ages::De(de, a), mots.get(mots.len().checked_sub(restent)?..)?))
    }

    pub fn comprennent(self, age: Anciennete) -> bool {
        match self {
            Ages::De(de, a) => age >= Anciennete::from(Duree::annees(de)) && age < Anciennete::from(Duree::annees(a + 1)),
            Ages::Borne(b) => {
                let b = b.reportee(Anciennete::from);
                b.retient(age) || b.accomplie(age)
            }
        }
    }
}

impl std::fmt::Display for Ages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ages::De(de, a) => write!(f, "de {} à {} ans", de, a),
            Ages::Borne(b) => write!(f, "{:?}", b),
        }
    }
}

impl ValeurDeTexte for Ages {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Ages, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Ecrits {
            De(DeLUnALAutre),
            Borne(Lue<Borne<Duree<EnMois>>>),
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct DeLUnALAutre {
            de: u32,
            a: u32,
        }
        Ok(match <Ecrits as serde::Deserialize>::deserialize(d)? {
            Ecrits::De(DeLUnALAutre { de, a }) => Ages::De(de, a),
            Ecrits::Borne(Lue(b)) => Ages::Borne(b),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            Ages::De(de, a) => de_l_un_a_l_autre(texte, *de, *a, "an"),
            Ages::Borne(b) => b.se_lit_dans(texte),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Palier<G> {
    De(G, G),
    Borne(Borne<G>),
    Juste(G),
}

impl<G: Copy + PartialOrd> Palier<G> {
    pub fn contient(self, n: G) -> bool {
        match self {
            Palier::De(de, a) => n >= de && n <= a,
            Palier::Borne(b) => b.retient(n),
            Palier::Juste(m) => n == m,
        }
    }
}

impl<G: NombreDeTexte + Grandeur> ValeurDeTexte for Palier<G> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Palier<G>, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields, bound = "G: NombreDeTexte")]
        struct DeLUnALAutre<G> {
            de: Lue<G>,
            a: Lue<G>,
        }
        #[derive(serde::Deserialize)]
        #[serde(untagged, bound = "G: NombreDeTexte")]
        enum Ecrit<G> {
            De(DeLUnALAutre<G>),
            Borne(Lue<Borne<G>>),
            Juste(Lue<G>),
        }
        Ok(match <Ecrit<G> as serde::Deserialize>::deserialize(d)? {
            Ecrit::De(DeLUnALAutre { de: Lue(de), a: Lue(a) }) => Palier::De(de, a),
            Ecrit::Borne(Lue(b)) => Palier::Borne(b),
            Ecrit::Juste(Lue(n)) => Palier::Juste(n),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            Palier::De(de, a) => l_un_puis_l_autre(texte, crate::grandeurs::decimal(*de), crate::grandeurs::decimal(*a)) && a.se_lit_en_palier(texte, &|_, _| true),
            Palier::Borne(b) => b.nombre.se_lit_en_palier(texte, &|avant, apres| Sens::lu(avant, apres) == Some(b.sens)),
            Palier::Juste(n) => n.se_lit_en_palier(texte, &|avant, apres| Sens::lu(avant, apres).is_none()),
        }
    }
}

fn l_un_puis_l_autre(texte: &str, de: Decimal, a: Decimal) -> bool {
    let texte = a_plat(texte);
    nombres_d_un_texte(&texte).into_iter().any(|(_, n, suite)| {
        let suite = suite.trim_start();
        let vers = suite.strip_prefix("à ").or_else(|| suite.strip_prefix("ou ").filter(|_| a - de == Decimal::ONE));
        n == de && vers.is_some_and(|v| commence_par(v, a))
    })
}

pub(crate) fn de_l_un_a_l_autre(texte: &str, de: u32, a: u32, unite: &str) -> bool {
    let texte = a_plat(texte);
    nombres_d_un_texte(&texte).into_iter().any(|(avant, n, suite)| {
        let suite = suite.trim_start();
        let suite = match suite.strip_prefix(unite) {
            Some(apres) => apres.trim_start_matches(char::is_alphabetic).trim_start(),
            None => suite,
        };
        let vers = [("de", "à "), ("entre", "et ")].iter().find(|(devant, _)| avant.trim_end().ends_with(devant)).and_then(|(_, vers)| suite.strip_prefix(vers));
        let dernier = vers.and_then(|v| nombres_d_un_texte(v).into_iter().next().filter(|(entre, _, _)| entre.is_empty()));
        n == Decimal::from(de) && dernier.is_some_and(|(_, n, fin)| n == Decimal::from(a) && fin.trim_start().starts_with(unite))
    })
}

pub(crate) fn commence_par(texte: &str, n: Decimal) -> bool {
    en_chiffres(texte.trim_start()).is_some_and(|(dit, _)| dit == n)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revision(Duree<EnMois>);

impl Revision {
    pub const CHAQUE_ANNEE: Revision = Revision(Duree::annees(1));

    pub fn vaut_encore(self, depuis: Jour, jour: Jour) -> R<bool> {
        Ok(depuis <= jour && jour < depuis.apres(self.0)?)
    }
}

impl ValeurDeTexte for Revision {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Revision, D::Error> {
        <Duree<EnMois> as ValeurDeTexte>::lue(d).map(Revision)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let texte = a_plat(texte);
        self.0 == Duree::annees(1) && ["annuellement", "chaque année"].iter().any(|m| texte.contains(m))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct IndemnitesJournalieres(u32);

impl IndemnitesJournalieres {
    /// « 360 », si ce nombre est entier.
    pub fn dites(n: Coefficient) -> Option<IndemnitesJournalieres> {
        rust_decimal::prelude::ToPrimitive::to_u32(&crate::grandeurs::decimal(n)).filter(|_| crate::grandeurs::entiere(n).is_some()).map(IndemnitesJournalieres)
    }

    pub fn en_jours(self) -> Duree<EnJours> {
        Duree::jours(self.0)
    }
}

impl ValeurDeTexte for IndemnitesJournalieres {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<IndemnitesJournalieres, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(IndemnitesJournalieres)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_entre(texte, &|_, _| true)
    }
}

impl NombreDeTexte for IndemnitesJournalieres {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.0), entoure, &[])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DernieresPaies(crate::compte::Compte);

impl DernieresPaies {
    pub fn combien(self) -> usize {
        self.0.combien()
    }

    /// « trois dernières paies », et ce qui le suit.
    pub fn en_tete(texte: &str) -> Option<(DernieresPaies, &str)> {
        let (n, suite) = entier_en_tete(texte)?;
        Some((DernieresPaies(crate::compte::Compte::d_unites(n)), suite.trim_start().strip_prefix("dernières paies")?))
    }
}

impl crate::grandeurs::JoursOuvrables {
    /// « deux jours et demi ouvrables », et ce qui le suit.
    pub fn et_demi_en_tete(texte: &str) -> Option<(crate::grandeurs::JoursOuvrables, &str)> {
        let (n, suite) = entier_en_tete(texte)?;
        let demi = Decimal::ONE / Decimal::TWO;
        Some((crate::grandeurs::de_decimal(Decimal::from(n) + demi), suite.trim_start().strip_prefix("jours et demi ouvrables")?))
    }
}

impl From<DelaiEnJoursOuvrables> for crate::grandeurs::JoursOuvrables {
    fn from(jours: DelaiEnJoursOuvrables) -> crate::grandeurs::JoursOuvrables {
        crate::grandeurs::de_decimal(Decimal::from(jours.a_ecrire()))
    }
}

impl ValeurDeTexte for Jour {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Jour, D::Error> {
        <Jour as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let dit = self.dit().to_lowercase();
        code_dit_dans(texte, &self.jjmmaaaa())
            || code_dit_dans(texte, &self.jj_mm_aaaa())
            || code_dit_dans(texte, &self.iso())
            || a_plat(texte).split(&dit).collect::<Vec<_>>().windows(2).any(|w| !w[0].ends_with(|c: char| c.is_ascii_digit()) && !w[1].starts_with(|c: char| c.is_ascii_digit()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriseDEffet {
    jour: Jour,
    dite: PriseDite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PriseDite {
    LeJour,
    LAnnee(Annee),
    LAnneeQuiSuit(Jour),
    /// « le premier jour du troisieme mois suivant » : le jour dit, et le rang du mois.
    LeMoisQuiSuit(Jour, u32),
}

impl PriseDEffet {
    pub fn jour(self) -> Jour {
        self.jour
    }
}

impl ValeurDeTexte for PriseDEffet {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PriseDEffet, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Ecrite {
            Le(Jour),
            LAnnee { l_annee: Annee },
            LAnneeQuiSuit { l_annee_qui_suit: Jour },
            LeMoisQuiSuit { suit: Jour, au_mois: std::num::NonZeroU32 },
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Le(jour) => PriseDEffet { jour, dite: PriseDite::LeJour },
            Ecrite::LAnnee { l_annee } => PriseDEffet { jour: l_annee.premier_jour(), dite: PriseDite::LAnnee(l_annee) },
            Ecrite::LAnneeQuiSuit { l_annee_qui_suit: dit } => {
                let suivante = dit.annee().suivante().map_err(|e| serde::de::Error::custom(e.phrase))?;
                PriseDEffet { jour: suivante.premier_jour(), dite: PriseDite::LAnneeQuiSuit(dit) }
            }
            Ecrite::LeMoisQuiSuit { suit: dit, au_mois } => {
                let mois = (0..au_mois.get()).fold(dit.mois_civil(), |m, _| m.suivant());
                PriseDEffet { jour: mois.premier_jour(), dite: PriseDite::LeMoisQuiSuit(dit, au_mois.get()) }
            }
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self.dite {
            PriseDite::LeJour => self.jour.se_lit_dans(texte),
            PriseDite::LAnnee(annee) => annee.se_lit_dans(texte),
            PriseDite::LAnneeQuiSuit(dit) => dit.se_lit_dans(texte) && dit_l_annee_suivante(texte),
            PriseDite::LeMoisQuiSuit(dit, rang) => dit.se_lit_dans(texte) && dit_le_mois_suivant(texte, rang),
        }
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        match self.dite {
            PriseDite::LeJour | PriseDite::LAnnee(_) => textes.iter().any(|t| self.se_lit_dans(t)),
            PriseDite::LAnneeQuiSuit(dit) => textes.iter().any(|t| dit.se_lit_dans(t)) && textes.iter().any(|t| dit_l_annee_suivante(t)),
            PriseDite::LeMoisQuiSuit(dit, rang) => textes.iter().any(|t| dit.se_lit_dans(t)) && textes.iter().any(|t| dit_le_mois_suivant(t, rang)),
        }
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

fn duree_dite_dans(texte: &str, n: u32, entoure: &dyn Fn(&str, &str) -> bool, unites: &[(u32, &str)]) -> bool {
    unites.iter().any(|(contient, unite)| n.is_multiple_of(*contient) && nombre_dit_dans(texte, Decimal::from(n / contient), entoure, &[unite]))
}

pub(crate) fn nombre_dit_dans(texte: &str, n: Decimal, entoure: &dyn Fn(&str, &str) -> bool, unites: &[&str]) -> bool {
    let texte = a_plat(texte);
    let apres = |reste: &'_ str| -> Option<String> {
        if unites.is_empty() {
            return Some(reste.to_string());
        }
        let reste = reste.trim_start();
        unites.iter().find_map(|u| reste.strip_prefix(u)).map(|r| r.trim_start_matches(char::is_alphabetic).to_string())
    };
    let demi = Decimal::ONE / Decimal::TWO;
    nombres_d_un_texte(&texte).into_iter().any(|(avant, dit, reste)| {
        let entier = apres(reste).map(|a| match a.strip_prefix(" et demi").or_else(|| a.strip_prefix(" 1/2")) {
            Some(suite) => (dit + demi, suite.to_string()),
            None => (dit, a),
        });
        let moitie = reste.trim_start().strip_prefix("demi").and_then(|r| r.strip_prefix(['-', ' '])).and_then(apres).map(|a| (dit * demi, a));
        [entier, moitie].into_iter().flatten().any(|(dit, a)| dit == n && entoure(avant, &a))
    })
}

pub fn nombre_dit<G: Grandeur>(texte: &str, n: G) -> bool {
    nombre_dit_dans(texte, crate::grandeurs::decimal(n), &|_, _| true, &[])
}

fn dit_l_annee_suivante(texte: &str) -> bool {
    a_plat(texte).contains("premier jour de l'année suivant")
}

fn dit_le_mois_suivant(texte: &str, rang: u32) -> bool {
    let plat = a_plat(texte);
    mots_de(&plat).windows(6).any(|m| [m[0], m[1], m[2], m[4], m[5]] == ["premier", "jour", "du", "mois", "suivant"] && rang_du_mot(m[3]) == Some(rang))
}

pub(crate) fn a_plat(texte: &str) -> String {
    let mut t = texte.replace(['\u{a0}', '\u{202f}', '\n'], " ").replace('’', "'").to_lowercase();
    for (accorde, simple) in [("a partir d", "à partir d"), (" sept. ", " septembre "), (" 1 er ", " 1er "), (" / ", "/"), (" ÷ ", "/"), ("érieures", "érieur"), ("érieure", "érieur"), ("érieurs", "érieur"), ("égales", "égal"), ("égale", "égal"), ("égaux", "égal")] {
        t = t.replace(accorde, simple);
    }
    t
}

pub fn nombre_non_dit(phrase: &str, textes: &[&str]) -> Option<String> {
    let plat = |t: &str| a_plat(t).replace("premier", "1er");
    let dits: Vec<Decimal> = textes.iter().flat_map(|t| nombres_d_un_texte(&plat(t)).into_iter().map(|(_, n, _)| n).collect::<Vec<_>>()).collect();
    let phrase = plat(phrase);
    let article = |avant: &str, n: Decimal| n == Decimal::ONE && phrase[avant.len()..].starts_with("un");
    nombres_de(&phrase).into_iter().find(|(avant, n, _)| !article(avant, *n) && !dits.contains(n)).map(|(avant, _, reste)| phrase[avant.len()..phrase.len() - reste.len()].to_string())
}

pub fn grandeur_non_dite(phrase: &str, textes: &[&str]) -> Option<String> {
    const GRANDEURS: [&str; 13] = ["%", "€", "euro", "heure", "jour", "semaine", "mois", "année", "salarié", "place", "fois", "cachet", "point"];
    let phrase = a_plat(phrase);
    let trouvee = nombres_de(&phrase).into_iter().find(|(avant, n, reste)| {
        let suite = reste.trim_start();
        let en_ans = suite.split(|c: char| !c.is_alphabetic()).next().is_some_and(|m| m == "an" || m == "ans");
        let article = *n == Decimal::ONE && phrase[avant.len()..].starts_with("un");
        !article && (en_ans || GRANDEURS.iter().any(|g| suite.starts_with(g))) && nombre_non_dit(&n.to_string(), textes).is_some()
    });
    trouvee.map(|(avant, _, reste)| phrase[avant.len()..phrase.len() - reste.len()].to_string())
}

/// LE NOMBRE PAR LEQUEL COMMENCE `texte`, en chiffres ou en lettres, et ce qui le suit.
pub fn nombre_en_tete<G: Grandeur>(texte: &str) -> Option<(G, &str)> {
    en_chiffres(texte).or_else(|| en_lettres(texte)).map(|(n, suite)| (crate::grandeurs::de_decimal(n), suite))
}

/// Le rang par lequel ces mots commencent, en un mot ou en plusieurs (« vingt neuvième »), et ce qui le suit.
fn rang_en_tete(mots: &[String]) -> Option<(u32, &[String])> {
    let i = mots.iter().take(3).position(|m| rang_du_mot(m).is_some())?;
    let n = if i == 0 { rang_du_mot(&mots[0]) } else { rang_du_mot(&format!("{}-{}", mots[..i].join(" "), mots[i])) }?;
    Some((n, &mots[i + 1..]))
}

/// UN RANG QU'UN TEXTE DIT : « deuxième mois », « 1re semaine ».
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RangDit {
    Jours(Rang<EnJours>),
    Mois(Rang<EnMois>),
    /// Le rang d'une annee, compte au mois qui la finit.
    Annees(Rang<EnMois>),
}

impl RangDit {
    /// Le rang par lequel ces mots commencent, et ce qui le suit.
    pub fn en_tete(mots: &[String]) -> Option<(RangDit, &[String])> {
        let (n, suite) = rang_en_tete(mots)?;
        let (unite, suite) = suite.split_first()?;
        let dit = match unite.as_str() {
            "jour" => RangDit::Jours(Rang(Duree::jours(n))),
            "semaine" => RangDit::Jours(Rang(Duree::jours(n * JOURS_D_UNE_SEMAINE))),
            "mois" => RangDit::Mois(Rang(Duree::mois(n))),
            "année" => RangDit::Annees(Rang(Duree::annees(n))),
            _ => return None,
        };
        Some((dit, suite))
    }
}

/// UN TEMPS QU'UN TEXTE DIT, dans l'unite qu'il emploie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempsDit {
    Minutes(crate::grandeurs::Minutes),
    Heures(crate::grandeurs::Heures),
    Jours(Duree<EnJours>),
    JoursOuvrables(DelaiEnJoursOuvrables),
    JoursOuvres(JoursOuvres),
    Mois(Duree<EnMois>),
}

impl std::fmt::Display for TempsDit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TempsDit::Minutes(m) => write!(f, "{} minutes", crate::texte::virgule(*m)),
            TempsDit::Heures(h) => write!(f, "{} heures", crate::texte::virgule(*h)),
            TempsDit::Jours(d) => d.fmt(f),
            TempsDit::JoursOuvrables(d) => write!(f, "{} jours ouvrables", d.a_ecrire()),
            TempsDit::JoursOuvres(d) => d.fmt(f),
            TempsDit::Mois(d) => d.fmt(f),
        }
    }
}

impl TempsDit {
    /// Le meme temps, en jours ou en mois du calendrier.
    pub fn du_calendrier(self) -> Option<DureeCivile> {
        match self {
            TempsDit::Heures(h) => h.en_jours_entiers().map(DureeCivile::Jours),
            TempsDit::Jours(d) => Some(DureeCivile::Jours(d)),
            TempsDit::Mois(d) => Some(DureeCivile::Mois(d)),
            TempsDit::Minutes(_) | TempsDit::JoursOuvrables(_) | TempsDit::JoursOuvres(_) => None,
        }
    }

    /// Le temps par lequel ce texte commence (« dix heures », « deux jours ouvrables »), et ce qui le suit.
    pub fn en_tete(texte: &str) -> Option<(TempsDit, &str)> {
        let (n, suite) = entier_en_tete(texte)?;
        let suite = suite.trim_start();
        let unites = [
            ("jours ouvrables", TempsDit::JoursOuvrables(DelaiEnJoursOuvrables::de(n))),
            ("jours ouvrés", TempsDit::JoursOuvres(JoursOuvres::de(n))),
            ("semaines consécutives", TempsDit::Jours(Duree::jours(n * JOURS_D_UNE_SEMAINE))),
            ("semaines", TempsDit::Jours(Duree::jours(n * JOURS_D_UNE_SEMAINE))),
            ("minutes", TempsDit::Minutes(crate::grandeurs::de_decimal(Decimal::from(n)))),
            ("heures", TempsDit::Heures(crate::grandeurs::de_decimal(Decimal::from(n)))),
            ("jours", TempsDit::Jours(Duree::jours(n))),
            ("mois", TempsDit::Mois(Duree::mois(n))),
            ("ans", TempsDit::Mois(Duree::annees(n))),
            ("années civiles", TempsDit::Mois(Duree::annees(n))),
        ];
        let entier = |reste: &str| !reste.starts_with(char::is_alphanumeric);
        unites.into_iter().find_map(|(unite, temps)| Some((temps, suite.strip_prefix(unite).filter(|r| entier(r))?)))
    }
}

fn entier_en_tete(texte: &str) -> Option<(u32, &str)> {
    let (n, suite) = en_chiffres(texte).or_else(|| en_lettres(texte))?;
    Some((n.to_string().parse().ok()?, suite))
}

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
            None if c.is_alphanumeric() => reste = reste.trim_start_matches(char::is_alphanumeric),
            None => reste = &reste[c.len_utf8()..],
        }
    }
    out
}

fn nombres_d_un_texte(texte: &str) -> Vec<(&str, Decimal, &str)> {
    nombres_de(texte).into_iter().flat_map(|(avant, n, suite)| [Some((avant, n, suite)), decimale_ecartee(n, suite).map(|(n, suite)| (avant, n, suite))]).flatten().collect()
}

fn decimale_ecartee(entier: Decimal, suite: &str) -> Option<(Decimal, &str)> {
    let apres = suite.strip_prefix(", ")?;
    let chiffres = apres.bytes().take_while(u8::is_ascii_digit).count();
    let n = format!("{}.{}", entier, apres.get(..chiffres).filter(|c| !c.is_empty())?).parse().ok()?;
    Some((n, &apres[chiffres..]))
}

fn en_chiffres(texte: &str) -> Option<(Decimal, &str)> {
    let chiffres = |t: &str| t.bytes().take_while(u8::is_ascii_digit).count();
    let mut fin = chiffres(texte);
    let mut ecrit = texte[..fin].to_string();
    while fin <= texte.len() && ecrit.len() <= 9 && texte[fin..].starts_with(' ') && chiffres(&texte[fin + 1..]) == 3 && (1..=3).contains(&chiffres(texte)) {
        ecrit.push_str(&texte[fin + 1..fin + 4]);
        fin += 4;
    }
    if texte[fin..].starts_with([',', '.']) {
        let decimales = chiffres(&texte[fin + 1..]);
        let date = texte[fin..].starts_with('.') && texte[fin + 1 + decimales..].starts_with('.') && chiffres(&texte[fin + 2 + decimales..]) > 0;
        if decimales > 0 && !date {
            ecrit.push('.');
            ecrit.push_str(&texte[fin + 1..fin + 1 + decimales]);
            fin += 1 + decimales;
        }
    }
    ecrit.parse().ok().map(|n| (n, &texte[fin..]))
}

fn en_lettres(texte: &str) -> Option<(Decimal, &str)> {
    let (mut total, mut courant, mut lus) = (0u32, 0u32, 0usize);
    let mut reste = texte;
    loop {
        let debut = if lus == 0 { reste } else { reste.trim_start_matches([' ', '-']) };
        let (mot, suite) = match debut.find(|c: char| !c.is_alphabetic()) {
            Some(fin) => debut.split_at(fin),
            None => (debut, ""),
        };
        if mot == "et" && lus > 0 && en_lettres(suite.trim_start_matches([' ', '-'])).is_some_and(|(n, _)| n == Decimal::ONE || n == Decimal::from(11)) {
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
            20 if courant % 100 == 4 => courant += 76,
            n => courant += n,
        }
        lus += 1;
        reste = suite;
    }
    (lus > 0).then(|| (Decimal::from(total + courant), reste))
}

fn nombre_du_mot(mot: &str) -> Option<u32> {
    const MOTS: [(&str, u32); 29] = [
        ("un", 1), ("une", 1), ("deux", 2), ("trois", 3), ("quatre", 4), ("cinq", 5), ("six", 6), ("sept", 7), ("huit", 8), ("neuf", 9),
        ("dix", 10), ("onze", 11), ("douze", 12), ("treize", 13), ("quatorze", 14), ("quinze", 15), ("seize", 16), ("vingt", 20), ("vingts", 20),
        ("trente", 30), ("quarante", 40), ("cinquante", 50), ("soixante", 60), ("septante", 70), ("nonante", 90), ("cent", 100), ("cents", 100),
        ("mille", 1000), ("mil", 1000),
    ];
    MOTS.iter().find(|(m, _)| *m == mot).map(|(_, n)| *n)
}
