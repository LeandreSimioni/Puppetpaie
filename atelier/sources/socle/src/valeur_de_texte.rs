//! LA PORTE DES VALEURS QU'UN TEXTE FIXE (un taux, un seuil, une duree que dit la loi ou une convention) : une valeur
//! n'entre dans le moteur que de deux facons, une personne la tape (`grandeurs::lu`), ou un texte depose la dit. Celle-ci
//! se lit dans une donnee livree, avec sa source, et sa citation doit la porter (`ValeurDeTexte::se_lit_dans`).

use crate::date::{Anciennete, Duree, EnJours, EnMois, HEURES_D_UN_JOUR, JOURS_D_UNE_SEMAINE, Jour, DelaiEnJoursOuvrables, JoursOuvres, MOIS_D_UNE_ANNEE, UniteDeDuree};
use crate::echec::R;
use crate::grandeurs::{Cachets, Coefficient, Effectif, Grandeur, Heures, HeuresSupplementaires, Jours, JoursOuvrables, Minutes, MoisDeSalaire, Montant, MontantUnitaire, NombreDeMois, NonNul, Par, Services, Taux};
use crate::mois::{Annee, Graphie, JourDUnMois, Mois, MoisDeLAnnee};
use crate::num::Decimal;

/// UNE VALEUR QU'UN TEXTE FIXE : comment une donnee livree l'ecrit, et comment son texte la dit.
pub trait ValeurDeTexte: Sized {
    /// La valeur telle qu'une donnee livree l'ecrit : un nombre, ou une duree avec son unite.
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error>;

    /// Ce texte la dit-il ? En chiffres (« 0,4 % », « 1 500 ») ou en lettres (« deux cent cinquante »), avec son unite.
    fn se_lit_dans(&self, texte: &str) -> bool;

    /// LA DISENT-ILS, les textes de sa source ? L'un d'eux la dit entiere ; une valeur faite de deux mots que deux textes se
    /// partagent (`PriseDEffet`) le dit elle-meme.
    fn est_dite_par(&self, textes: &[&str]) -> bool {
        textes.iter().any(|t| self.se_lit_dans(t))
    }
}

/// CE QU'UNE DONNEE LIVREE PEUT CONTENIR, et rien d'autre (`forme::livree`) : des regles, chacune avec ses valeurs et leurs mots
/// (`droit::source::regle!`), ce qu'elles designent (`Designation`), et les groupes qui n'ont que cela (`droit::source::regles!`,
/// `donnee_livree!`). Une grandeur seule n'en est pas : posee a cote d'elles, elle ne compile pas.
#[diagnostic::on_unimplemented(message = "« {Self} » n'est pas une règle : une valeur n'entre qu'avec les mots de son texte (`regle!`)")]
pub trait Regle {
    /// Les mots de ses textes, qui disent aussi depuis quand elle vaut (`PriseDEffet`). Un groupe de regles n'en a pas a
    /// lui : chacune des siennes a les siens.
    fn citations(&self) -> Vec<&str> {
        Vec::new()
    }
}

impl<R: Regle> Regle for Vec<R> {}

impl<R: Regle> Regle for crate::forme::AuMoinsUn<R> {}

/// Ce que des textes disent de l'un et pas de l'autre : absente, la regle n'existe pas pour lui.
impl<R: Regle> Regle for Option<R> {}

impl<K: Regle, R: Regle> Regle for std::collections::BTreeMap<K, R> {}

impl<K: Regle, R: Regle> Regle for (K, R) {}

impl<D: Designation> Regle for D {}

/// CE QU'UNE REGLE DESIGNE DANS LE LOGICIEL (la ligne du bulletin qu'elle prend, la population qu'elle vise, une option de
/// calcul) : un choix parmi ceux que le code connait, ou des mots a nous. Il s'ecrit a cote des valeurs d'une regle, dans sa
/// partie `designe` (`droit::source::regle!`), et ne porte jamais un nombre : un nombre vient d'un texte.
#[diagnostic::on_unimplemented(message = "« {Self} » ne désigne rien du logiciel : ce que dit un texte se met parmi les valeurs de la règle, avec ses mots")]
pub trait Designation {}

impl Designation for bool {}

/// Une cle retiree d'une forme ecrite : elle se lit et ne dit rien.
impl Designation for crate::forme::NonLue {}

/// Un texte que l'on montre, ou des mots que l'on cherche dans une piece.
impl Designation for String {}

/// Ces types designent, et ne portent aucun nombre (`Designation`).
#[macro_export]
macro_rules! designations {
    ($($nom:ty),* $(,)?) => {
        $(impl $crate::valeur_de_texte::Designation for $nom {})*
    };
}

/// UNE STRUCTURE D'UNE DONNEE LIVREE, telle qu'elle s'ecrit : chacun de ses champs est une regle, ou ce qu'une regle designe
/// (`Regle`). Un nombre n'y compile pas. Ce que le moteur y range lui-meme apres la lecture (`poses`) ne se lit d'aucun fichier.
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

/// UNE TABLE RELEVEE D'UN TEXTE DEPOSE par `moteur-atelier extraire` : personne n'y ecrit a la main. Elle nomme ses textes, qui la
/// refont a l'octet (`atelier/tests/atelier/referentiels.rs`) ; ses nombres sont les leurs.
#[macro_export]
macro_rules! table_relevee {
    ($nom:ty, $($texte:literal),+) => {
        impl $crate::valeur_de_texte::Regle for $nom {}

        $(const _: &[u8] = include_bytes!(concat!("../../../reference/", $texte));)+
    };
}

/// DES MOTS A NOUS dans une donnee livree (« la prévoyance et la santé ») : ils nomment, et ne portent aucun chiffre.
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

/// LE NOM QUE L'ON MONTRE D'UNE CHOSE DE LA DONNEE (« Groupe 1 », « 1er assistant décors ») : on l'affiche, et il ne donne que
/// ses mots. Aucun nombre ne s'en tire, donc aucun calcul n'en part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Libelle(String);

impl Libelle {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Lui, suivi de ces mots entre parentheses (« Agents de maîtrise (clauses communes) »).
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

/// Le nom que le moteur donne a ce qu'il compose lui-meme (« Forfait social »).
impl From<&str> for Libelle {
    fn from(nom: &str) -> Libelle {
        Libelle(nom.to_string())
    }
}

impl Designation for Libelle {}

/// DES MOTS QU'UN TEXTE ECRIT (le nom d'un organisme, son adresse) : les memes mots, a la suite. Les majuscules, la
/// ponctuation et les puces ne comptent pas.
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

/// CE TEXTE ECRIT-IL CES `mots`, a la suite ? Les majuscules et la ponctuation ne comptent pas.
pub fn mots_dits_dans(texte: &str, mots: &str) -> bool {
    mots_seuls(texte).contains(&mots_seuls(mots))
}

/// Les mots d'un texte, en minuscules, chacun entre deux blancs.
fn mots_seuls(t: &str) -> String {
    let mots: Vec<String> = t.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(str::to_lowercase).collect();
    format!(" {} ", mots.join(" "))
}

/// CE TEXTE ECRIT-IL LE CODE `code`, entier (« P0983 », « 13000548100010 ») ? Ni lettre ni chiffre ne le touche.
pub fn code_dit_dans(texte: &str, code: &str) -> bool {
    !code.is_empty()
        && texte.match_indices(code).any(|(i, _)| {
            let bord = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
            bord(texte[..i].chars().next_back()) && bord(texte[i + code.len()..].chars().next())
        })
}

/// CE TEXTE ECRIT-IL LE CODE `code` D'UNE LISTE DE LA NORME, comme elle le dit : « 11 - Tranche A », « "13" », « 18=Base
/// forfaitaire », « 90000 : pas de régime complémentaire » ? Un code de deux chiffres seul dans une phrase y serait n'importe quel nombre.
pub fn code_d_une_liste_dit_dans(texte: &str, code: &str) -> bool {
    texte.match_indices(code).any(|(i, _)| {
        let (avant, apres) = (&texte[..i], &texte[i + code.len()..]);
        !avant.ends_with(|c: char| c.is_ascii_digit() || c == ',' || c == '.') && ["\"", " - ", " – ", " : ", "="].iter().any(|s| apres.starts_with(s))
    })
}

/// UN CHOIX QU'UNE PHRASE DIT, parmi ceux que le calcul sait faire (`choix_dits!`) : chacun a ses mots.
pub trait ChoixDit: serde::de::DeserializeOwned + Copy {
    fn mots(self) -> &'static str;
}

/// CE QU'UNE REGLE CHOISIT, et rien d'autre : il ne se fait que de la donnee, et la phrase de sa source en a les mots. C'est
/// lui qui fait l'operation (`fait`) : on ne peut pas l'oublier a cote d'un calcul qui se ferait sans lui.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Choisi<C>(C);

impl<C: ChoixDit> Choisi<C> {
    /// CE QUE CE CHOIX FAIT : `operation` dit, pour chaque choix possible, le calcul qui le suit.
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

/// Les choix d'une regle, chacun avec les mots par lesquels sa phrase le dit (`ChoixDit`).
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

crate::choix_dits! {
    /// Ce qu'on garde du prix d'une heure en plus (`Par::garde`).
    pub enum FinesseDUnPrix {
        QuatreDecimales = "on garde quatre décimales ; juste au milieu, on va au chiffre pair",
    }
    /// Ce que comptent les heures du contrat, sur une piece reprise d'un ancien logiciel (`droit::natures::heures_d_une_piece`).
    pub enum HeuresDUnePiece {
        ParMois = "des heures par mois",
    }
    /// La quantite d'un maintien de salaire qui n'a aucune heure d'absence.
    pub enum MaintienSansHeure {
        UneHeure = "une heure, à ce montant",
    }
    /// La part d'un jour dans la quantite d'une « Journée à l'étranger ».
    pub enum PartDUnJour {
        LaMeme = "la même part chaque jour",
    }
    /// Comment une quantite se partage sur des jours (`grandeurs::repartie`).
    pub enum Repartition {
        LeResteSurLesPremiers = "le même nombre entier chaque jour, et le reste sur les premiers, une unité au plus chacun",
    }
}

/// UN NOMBRE QU'UN TEXTE FIXE, que ce texte peut poser en borne (`Borne`).
pub trait NombreDeTexte: ValeurDeTexte + Copy + PartialOrd {
    /// Ce texte le dit-il, la ou ce qui l'`entoure` (avant lui, apres son unite) convient ?
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool;

    /// Ce texte le dit-il en palier (`Palier`), son unite dite ou non ?
    fn se_lit_en_palier(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool
    where
        Self: Grandeur,
    {
        nombre_dit_dans(texte, crate::grandeurs::decimal(self), entoure, &[])
    }
}

/// CE QU'UN TEXTE COMPTE « PAR », sous toutes ses facons : un seul mot (`mot`), les noms qu'il ecrit apres « par » ou apres un
/// article (« par mois », « de l'heure ») ou seuls (« 6 heures semaine »), et ses adjectifs (« mensuel », « horaire »).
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

/// L'heure que son adjectif distingue : « par heure supplémentaire » n'est pas « par heure ».
const HEURE_SUPPLEMENTAIRE: &str = "heure supplémentaire";

/// Le repas nomme aussi ce qu'un montant paie (« indemnité de repas ») : seul « par repas » dit son prix. Un service, lui, peut ouvrir la
/// ligne qui suit (« 122,10 Service isolé de répétition ») : son nom seul apres un montant ne dit pas son prix.
const REPAS: &str = "repas";

/// Une grandeur qu'un texte compte « par » elle : le mot de ses facons (`FACONS`).
pub trait Unique: Grandeur {
    const MOT: &'static str;
}

/// DE QUOI UN NOMBRE EST LE PRIX, OU LE COMPTE, selon ce qui l'entoure.
#[derive(Debug, PartialEq)]
enum DitPar {
    /// L'un des mots de `FACONS`.
    Mot(&'static str),
    /// Une autre chose (« par heure supplémentaire », « par bénéficiaire »).
    Autre,
    NonDit,
}

/// Ce que le nom `nom` et le mot `suite` qui le suit comptent.
fn nom_dit(nom: Option<&str>, suite: Option<&str>) -> DitPar {
    let d_une_sorte = suite.is_some_and(|m| ["supplémentaire", "complémentaire", "ouvrable", "ouvré"].contains(&m.trim_end_matches('s')));
    match FACONS.iter().find(|f| nom.is_some_and(|n| f.noms.contains(&n))) {
        Some(f) if !d_une_sorte => DitPar::Mot(f.mot),
        Some(f) if f.mot == "heure" && suite.is_some_and(|m| m.trim_end_matches('s') == "supplémentaire") => DitPar::Mot(HEURE_SUPPLEMENTAIRE),
        _ => DitPar::Autre,
    }
}

/// Le mot dont `m` est un adjectif.
fn adjectif_dit(m: &str) -> Option<DitPar> {
    FACONS.iter().find(|f| f.adjectifs.contains(&m)).map(|f| DitPar::Mot(f.mot))
}

/// `texte` sans ses parentheses fermees.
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

/// « 1 cachet égal 12 heures », « un cachet pour 12 heures », « chaque cachet est pris en compte pour 16 heures », « un mois correspond à une présence
/// effective de 22 jours » : l'unite, dite avant ce qu'elle compte.
fn unite_dite_avant(avant: &str) -> Option<DitPar> {
    let clause = avant.rsplit([';', '.', ':', '(', ')']).next()?;
    // « Chaque point d'indice jusqu'au niveau 120 prendra la valeur de 15,14 € ».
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
        // « Un cachet pour 12 heures » ; « d'un cadre pour 151,67 heures » ne nomme aucune unite.
        (Some(nom), Some("1" | "un" | "une" | "chaque")) if lien == ["pour"] => Some(nom_dit(Some(nom), None)).filter(|dit| *dit != DitPar::Autre),
        _ => None,
    }
}

/// `texte` sans les annees qu'il date (« pour 2026 ») ni les noms qui portent un chiffre (« soit pour 2026 : Plafond T1 = ») : ils ne comptent rien.
fn sans_faux_nombre(texte: &str) -> String {
    let est_une_annee = |m: &str| m.len() == 4 && (m.starts_with("19") || m.starts_with("20")) && m.chars().all(|c| c.is_ascii_digit());
    let est_un_nom = |m: &str| m.starts_with(char::is_alphabetic) && m.contains(|c: char| c.is_ascii_digit());
    let mots: Vec<&str> = texte.split(' ').collect();
    let date = |k: usize| est_une_annee(mots[k]) && k > 0 && ["pour", "en", "année"].contains(&mots[k - 1]);
    (0..mots.len()).map(|k| if date(k) || est_un_nom(mots[k]) { "" } else { mots[k] }).collect::<Vec<_>>().join(" ")
}

/// « dans la limite d'un montant fixé par repas », puis le tableau de ces montants.
fn montant_fixe_par(avant: &str) -> Option<DitPar> {
    let (_, suite) = avant.rsplit_once("un montant fixé par ")?;
    Some(nom_dit(suite.split(|c: char| !c.is_alphabetic()).next(), None))
}

/// « 7 heures de présence, consécutives ou non, comptent pour 1 jour » : l'unite, dite apres dans la meme phrase, hors de
/// ses parentheses, sans passer un autre nombre en chiffres.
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

/// Une parenthese est sa propre phrase (« Salaire mensuel (35 heures) » ne dit pas que les 35 heures sont par mois). Ce qui
/// suit le nombre l'emporte (« par mois », « de l'heure », « brut mensuel ») ; il ne dit rien : l'adjectif le plus
/// proche avant lui, sans passer un autre nombre (« valeur mensuelle : 4 075 euros ; valeur journalière : 224 euros »).
fn de_quoi(avant: &str, apres: &str) -> DitPar {
    let mots = |t: &str| t.split(|c: char| !c.is_alphabetic()).filter(|m| !m.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    // « 76,60 euros (valeur au 1er janvier 2026) par jour » : la date de la valeur ne coupe pas la phrase.
    let apres = match apres.trim_start().trim_start_matches("euros").trim_start().strip_prefix("(valeur au ").and_then(|a| a.split_once(')')) {
        Some((_, suite)) => suite,
        None => apres,
    };
    let sa_phrase = match apres.split_once([';', ',', '.', ':', '(', ')']) {
        Some((d, _)) => d,
        None => apres,
    };
    let suite = mots(sa_phrase);
    // « 35 heures de travail effectif par semaine » : « de travail » dit quelles heures, pas de quoi elles sont le compte.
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
    // Une parenthese fermee se saute (« salaire minimum journalier (pour 9 heures de travail) : 300,07 € »), une ouverte est sa
    // phrase ; et l'adjectif d'une autre phrase ne dit rien de ce nombre.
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

/// Ce texte nomme-t-il B, de l'une de ses facons ?
fn nomme<B: Unique>(texte: &str) -> bool {
    texte.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|m| FACONS.iter().any(|f| f.mot == B::MOT && (f.noms.contains(&m) || f.adjectifs.contains(&m))))
}

/// Ce qui entoure un nombre dit-il qu'il est « par » B ?
fn dit_par<B: Unique>(avant: &str, apres: &str) -> bool {
    de_quoi(avant, apres) == DitPar::Mot(B::MOT)
}

/// UNE GRANDEUR QUE LES TEXTES NOMMENT PAR SES MOTS (« heures supplémentaires », « jours ouvrables »), et que « par » ne dit pas.
pub trait Nommee: Grandeur {
    const MOTS: &'static [&'static str];
}

impl Nommee for HeuresSupplementaires {
    const MOTS: &'static [&'static str] = &["heures supplémentaires", "heure supplémentaire"];
}

impl Nommee for crate::grandeurs::JoursOuvrables {
    const MOTS: &'static [&'static str] = &["jours ouvrables", "jour ouvrable"];
}

/// CE QUE COMPTE UNE LIGNE DE PAIE, quand son unite ne le dit pas entier : ses jours sont des jours ouvrables, ses heures des
/// heures supplementaires. La donnee ecrit le mot, et ne se lit que si sa phrase l'ecrit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompteDe<Q>(std::marker::PhantomData<Q>);

impl<Q: Nommee> ValeurDeTexte for CompteDe<Q> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<CompteDe<Q>, D::Error> {
        let mot = <String as serde::Deserialize>::deserialize(d)?;
        match Q::MOTS.contains(&mot.as_str()) {
            true => Ok(CompteDe(std::marker::PhantomData)),
            false => Err(serde::de::Error::custom(format!("cette ligne compte autre chose que « {} »", mot))),
        }
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        Q::MOTS.iter().any(|mots| mots_dits_dans(texte, mots))
    }
}

/// LES N PREMIERES, telles qu'un texte les dit : son nombre, « premières », puis le mot de ce qu'il compte. Une donnee qui
/// donne ce nombre a d'autres heures que celles de sa phrase ne se lit pas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Premieres<Q>(Q);

impl<Q: Nommee + Copy> Premieres<Q> {
    pub fn nombre(self) -> Q {
        self.0
    }
}

impl<Q: Nommee + Copy + serde::de::DeserializeOwned> ValeurDeTexte for Premieres<Q> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Premieres<Q>, D::Error> {
        crate::grandeurs::lu::court::deserialize(d).map(Premieres)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, crate::grandeurs::decimal(self.0), &|_, apres| apres.trim_start().strip_prefix("premières ").is_some_and(|m| Q::MOTS.iter().any(|mot| m.starts_with(mot))), &[])
    }
}

/// LA MAJORATION D'UN SALAIRE, telle qu'un texte la dit : un taux que sa phrase appelle une majoration (« une majoration de
/// salaire de 25 % », « majorées de 10 % », « au taux majoré de 25 % »). Un taux d'une autre phrase ne se lit pas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MajorationDeSalaire(Taux);

impl MajorationDeSalaire {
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

/// A PAR B, TEL QU'UN TEXTE LE DIT : son nombre, son mot, puis « par » et l'autre mot, sans rien entre eux (« deux jours et
/// demi ouvrables par mois »). La donnee ecrit le nombre ; les deux mots sont dans le type.
impl<A: NombreDeTexte + Grandeur, B: Unique> ValeurDeTexte for Par<A, B> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Par<A, B>, D::Error> {
        A::lue(d).map(Par::pour_un)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.se_lit_entre(texte, &|_, _| true)
    }
}

/// Son « par » B se lit toujours autour de lui, dans une borne et dans un palier aussi.
impl<A: NombreDeTexte + Grandeur, B: Unique> NombreDeTexte for Par<A, B> {
    fn se_lit_entre(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        self.pour_un_seul().se_lit_entre(texte, &|avant, apres| dit_par::<B>(avant, apres) && entoure(avant, apres))
    }

    fn se_lit_en_palier(self, texte: &str, entoure: &dyn Fn(&str, &str) -> bool) -> bool {
        self.se_lit_entre(texte, entoure)
    }
}

/// UNE BORNE QU'UN TEXTE POSE : son nombre, et de quel cote elle retient (« inférieur à 3 % », « au moins deux cent
/// cinquante »). La donnee l'ecrit d'un bloc (`{"inferieur_a": 3}`), et son texte doit dire ces mots-la contre ce
/// nombre-la (« 90 % au moins »). Elle seule compare (`retient`) : aucun calcul n'ecrit le sens d'une comparaison qu'un texte fixe, et elle ne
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

    /// Le sens que disent les mots qui suivent le nombre (« 90 % au moins »), sinon ceux qui finissent `avant` : les plus
    /// longs l'emportent (« pas […] à plus de douze » n'est pas « plus de douze »). `avant` et `apres` sont a plat.
    fn lu(avant: &str, apres: &str) -> Option<Sens> {
        // « à partir d'une année » : « à partir de ».
        let avant = match avant.strip_suffix("d'") {
            Some(debut) => format!("{debut}de"),
            None => avant.trim_end().to_string(),
        };
        // « 300 salariés et plus », « 6 heures par semaine et plus » : ce qui se compte est entre les deux.
        let suite = apres.trim_start();
        let suite = match suite.strip_prefix("salariés ").or_else(|| suite.strip_prefix("par ").and_then(|a| a.split_once(' ')).map(|(_, a)| a)) {
            Some(a) => a,
            None => suite,
        };
        match suite {
            a if a.starts_with("au moins") => return Some(Sens::AuMoins),
            // « Et plus de 3 mois » commence une autre borne ; « et plus d'ancienneté », non.
            a if ["ou plus", "et plus"].iter().filter_map(|m| a.strip_prefix(m)).any(|reste| ![" de ", " d'", " que "].iter().filter_map(|autre| reste.strip_prefix(autre)).any(un_nombre_commence)) => return Some(Sens::AuMoins),
            a if a.starts_with("au plus") => return Some(Sens::AuPlus),
            _ => {}
        }
        Sens::TOUS.into_iter().filter_map(|s| s.mots().iter().filter(|m| avant.ends_with(*m)).map(|m| m.len()).max().map(|n| (n, s))).max_by_key(|(n, _)| *n).map(|(_, s)| s)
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

    /// CE QUI EST DU « APRES » UNE DUREE L'EST-IL A QUI L'A ACCOMPLIE, son dernier jour compris (`v`) ? « après dix ans » : dix
    /// ans accomplis, car il se verse une fois ce dernier jour passe.
    pub fn accomplie(self, v: V) -> bool {
        match self.sens {
            Sens::AuMoins | Sens::AuDela => v >= self.nombre,
            Sens::InferieurA | Sens::AuPlus => v < self.nombre,
        }
    }

    /// JUSQU'OU VA DANS `v` LA TRANCHE QU'ELLE BORNE : pas plus loin que son nombre quand il la ferme (« inférieure ou égale à
    /// 4 480 € »), jusqu'au bout de `v` quand il l'ouvre (« supérieure à 25 810 € »).
    pub fn haut_de_la_tranche(self, v: V) -> V {
        match self.sens {
            Sens::InferieurA | Sens::AuPlus if v > self.nombre => self.nombre,
            _ => v,
        }
    }

    /// Ouvre-t-elle au-dela de son nombre (« au moins », « plus de »), plutot que de s'y arreter ?
    pub(crate) fn ouvre(self) -> bool {
        matches!(self.sens, Sens::AuMoins | Sens::AuDela)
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

impl Borne<Duree<EnMois>> {
    /// CE QUI DURE DEPUIS `depuis` LE RETIENT-IL au `jour` ? De date a date : « plus de cinq ans » attend le lendemain du
    /// cinquieme anniversaire, « au moins » le jour meme.
    pub fn retient_depuis(self, depuis: &Jour, jour: &Jour) -> R<bool> {
        let anniversaire = depuis.apres(self.nombre())?;
        Ok(match self.sens {
            Sens::InferieurA => *jour < anniversaire,
            Sens::AuPlus => *jour <= anniversaire,
            Sens::AuMoins => *jour >= anniversaire,
            Sens::AuDela => *jour > anniversaire,
        })
    }

    /// CE QUI COMMENCE LE `debut` ET FINIT LE `dernier` JOUR, COMPRIS, A-T-IL CETTE DUREE ? De date a date, elle s'accomplit une
    /// fois ce dernier jour passe : du 15 janvier au 14 mars, deux mois ; au 15 mars, plus de deux mois.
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

/// Une valeur que son texte ne dit pas : `null` dans la donnee.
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

/// Une valeur lue par sa porte, la ou serde demande un type.
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// L'INDICE D'UNE FONCTION ET SES BORNES (« jusqu'à l'indice de référence 145 », « majoré de 10 points ») : le mot « indice »
/// que le texte met entre le sens et le nombre ne les separe pas.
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

/// UN MONTANT D'UNE CASE D'UN TABLEAU, dont l'unite est souvent dans l'en-tete : suivi de « € », ecrit au centime
/// (« 119,83 »), seul dans sa case (« ;4005; »), ou le dernier de la ligne citee (« Chroniqueur 101 »). Un autre nombre de la ligne (un niveau, un
/// coefficient) n'en est donc pas un. Un prix « par » (`Par`) dit aussi de quoi.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct MontantDUneCase<G = MontantUnitaire>(G);

impl<G: Copy> MontantDUneCase<G> {
    pub fn montant(self) -> G {
        self.0
    }
}

impl MontantDUneCase {
    /// Le montant d'une ligne d'un tableau, dont l'en-tete dit de quoi il est le prix.
    pub fn du_tableau<B: Unique>(self, _: PrixDe<B>) -> Par<Montant, B> {
        crate::grandeurs::au_prix_de_sa_case(NonNul::<B>::une().grandeur(), self.0).1
    }

    /// Sa ligne le laisse-t-elle etre le prix d'un B ? Elle se tait, ou le dit ; « Par mois 2 185,56 » n'est pas dans un tableau de
    /// l'heure. Un cachet peut se dire une journee (« Cachet de base par jour »).
    pub fn peut_etre_d_un_tableau_de<B: Unique>(self, textes: &[&str]) -> bool {
        let meme = |mot: &str| mot == B::MOT || ["jour", "cachet"].contains(&mot) && ["jour", "cachet"].contains(&B::MOT);
        let admis = |avant: &str, apres: &str| match la_rangee_dit(avant).or_else(|| Some(de_quoi(avant, sans_l_euro(apres)))) {
            Some(DitPar::Mot(mot)) => meme(mot),
            Some(DitPar::Autre | DitPar::NonDit) | None => true,
        };
        textes.iter().any(|t| se_lit_dans_une_case(t, self.0, &admis))
    }
}

/// CE QU'UN EN-TETE DIT DE SES MONTANTS : chacun est le prix d'un B (« Salaire minimum hebdomadaire », « par mois », « Cachet minimum »).
/// La donnee ecrit le mot, et ne se lit que si la phrase citee le dit.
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

/// L'unite que l'en-tete d'une grille dit, quand la donnee la choisit parmi toutes.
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

/// Ces textes d'un en-tete disent-ils, ensemble, le prix d'un `mot` (`FACONS`), et de lui seul ? Un tableau de plusieurs
/// colonnes se cite donc par la sienne. Un cachet peut se dire une journee (« pour une seule journée (cachet) ») : quand une
/// meme phrase dit les deux, ils y sont le meme.
fn disent_le_prix_de(textes: &[&str], mot: &str) -> bool {
    let dites: std::collections::BTreeSet<&str> = textes.iter().flat_map(|t| unites_dites(t)).collect();
    let le_meme = || textes.iter().flat_map(|t| t.split([':', ';', '.'])).any(|phrase| ["jour", "cachet"].iter().all(|m| unites_dites(phrase).contains(m)));
    dites.contains(mot) && (dites.len() == 1 || dites.iter().all(|m| ["jour", "cachet"].contains(m)) && le_meme())
}

/// Les unites dont un en-tete dit le prix. N'en est pas un : une parenthese qui porte un nombre (« (pour 45 heures de travail par
/// semaine) »), un mot compte (« 5 jours », « cinq jours »), celui qui dit de quel temps est une duree (« 35 heures de travail
/// hebdomadaire », « un horaire hebdomadaire »), ni « l'année 2026 ». Le mois seul se dit aussi par ses heures, ce que le salaire
/// paie (« pour 151,40 heures de travail mensuel », « pour un horaire mensuel ») : un salaire du mois se dit souvent par l'horaire de
/// la semaine, jamais l'inverse.
fn unites_dites(texte: &str) -> Vec<&'static str> {
    // « 76 € / heure » : le nombre compte des euros.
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
            // Un nom se compte (« 5 jours »), un adjectif, non (« au 1er juin 2026 (mensuel) »).
            let compte = !f.adjectifs.contains(&mots[i]) && avant.is_some_and(est_un_nombre);
            // Un adjectif, ou un nom apres « par », peut dire de quel temps est la duree qui le precede.
            let d_une_duree = (f.adjectifs.contains(&mots[i]) || avant == Some("par")) && mots[..i].iter().rev().find(|m| !["de", "travail", "effectif", "par"].contains(m)).is_some_and(|m| est_un_temps(m));
            let horaire = |k: usize| k > 0 && mots[k] == "horaire" && mots[k - 1] == "un";
            let un_horaire = horaire(i) || i > 0 && horaire(i - 1);
            let du_mois = mots[i] == "mensuel" && (mots[..i].ends_with(&["pour", "un", "horaire"]) || mots[..i].ends_with(&["heures", "de", "travail"]) && mots[..i - 3].iter().rev().find(|m| **m != "," && !est_un_nombre(m)) == Some(&"pour"));
            // « Journée avec un service de répétition » : ce qu'elle contient. « Nombre de cachets par mois » : un compte de cachets.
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

/// CE QU'UNE CASE PEUT DIRE : un montant, et les mots qui doivent l'entourer.
pub trait DUneCase: crate::grandeurs::Fractionnable {
    fn est_dit(avant: &str, apres: &str) -> bool;
}

/// La regle qui le porte dit de quoi (« la limite d'une année », « le minimum d'une heure »).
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
        // La rangee d'un tableau l'emporte sur la suivante (« Par heure 14,41 Par mois 2 185,56 »).
        if let Some(dit) = la_rangee_dit(avant) {
            return dit == DitPar::Mot(B::MOT);
        }
        dit_par::<B>(avant, sans_l_euro(apres))
    }
}

/// Ce qui suit un montant, sans son « € ».
fn sans_l_euro(apres: &str) -> &str {
    apres.trim_start().trim_start_matches('€').trim_start_matches("euros").trim_start_matches("euro")
}

/// Le montant `m` se lit-il dans une case de `texte`, entre des mots que `dit` admet ?
fn se_lit_dans_une_case<G: Grandeur>(texte: &str, m: G, dit: &dyn Fn(&str, &str) -> bool) -> bool {
    let texte = a_plat(texte);
    let d_une_case = |avant: &str, apres: &str| {
        let ecrit = &texte[avant.len()..texte.len() - apres.len()];
        let au_centime = ecrit.rsplit_once([',', '.']).is_some_and(|(_, c)| c.len() == 2);
        let fin = apres.trim_start();
        let seul = avant.trim_end().ends_with(';') && fin.starts_with(';');
        (au_centime || seul || fin.is_empty() || fin.starts_with('€') || fin.starts_with("euro") || fin.starts_with('[')) && dit(avant, apres)
    };
    nombre_dit_dans(&texte, crate::grandeurs::decimal(m), &d_une_case, &[])
}

/// « Par mois 2 261,40 2 883,25 » : ce que dit la rangee d'un tableau, quand rien que des nombres ne la separe du sien.
fn la_rangee_dit(avant: &str) -> Option<DitPar> {
    let mut mots = avant.split_whitespace().rev().skip_while(|m| m.chars().all(|c| c.is_ascii_digit() || c == ','));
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

/// UN TAUX, TEL QU'UN TEXTE OU UNE TABLE L'ECRIT : suivi de son unite, ou seul dans sa case, dont l'en-tete la dit (« ;0,25; »
/// dans une table des organismes, « <Taux>0.4200</Taux> » dans une fiche de parametrage).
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

/// Une grandeur qu'un texte fixe et qui divise : jamais nulle.
impl<G: Grandeur + ValeurDeTexte> ValeurDeTexte for NonNul<G> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NonNul<G>, D::Error> {
        NonNul::de(G::lue(d)?).ok_or_else(|| serde::de::Error::custom("un diviseur nul"))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.grandeur().se_lit_dans(texte)
    }
}

/// LE DIVISEUR D'UNE FORMULE (« [AJ minimale x …] : 5 000 », « 28 ÷ 20,8 ») : jamais nul, et son texte le pose derriere le
/// signe d'une division, ou « en divisant par ». Une formule n'ecrit pas toujours son unite : c'est le signe qui le fait reconnaitre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diviseur<G: Grandeur>(NonNul<G>);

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

/// Le premier mot de `texte` est-il un nombre, en chiffres ou en lettres ?
fn un_nombre_commence(texte: &str) -> bool {
    let texte = texte.trim_start();
    texte.starts_with(|c: char| c.is_ascii_digit()) || en_lettres(texte).is_some()
}

/// « En divisant par », « en multipliant le salaire hebdomadaire par » (`operation`) : son nombre vient aussitot apres. Un autre
/// « par » suivi d'un nombre avant lui a deja pris l'operation.
fn dit_l_operation(avant: &str, operation: &str) -> bool {
    let avant = sans_parentheses(avant);
    avant.trim_end().ends_with(" par")
        && avant.rsplit_once(operation).is_some_and(|(_, entre)| {
            !entre.contains([';', '.', ':']) && !entre.split(" par ").skip(1).any(un_nombre_commence) && !["divis", "multipli"].iter().any(|autre| entre.contains(autre))
        })
}

/// TANT DE FOIS (« deux fois le montant annuel du plafond », « l'équivalent de 4 plafonds », « en multipliant le salaire
/// hebdomadaire par 3,8 », « 0,42 x SR », « AJ minimale x 0,40 », « affecté du coefficient 1,4 ») : son nombre.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Fois(Coefficient);

impl Fois {
    /// Ce montant, tant de fois.
    pub fn le_montant(self, m: Montant) -> Montant {
        m * self.0
    }

    /// Ce prix, tant de fois.
    pub fn le_prix<B: Grandeur>(self, p: Par<Montant, B>) -> Montant {
        p.tant_de_fois(crate::grandeurs::decimal(self.0))
    }

    /// Le nombre de fois.
    pub fn nombre(self) -> Coefficient {
        self.0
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
        // Le signe de la multiplication, d'un cote ou de l'autre du nombre.
        let signe = |avant: &str, apres: &str| {
            let (avant, apres) = (avant.trim_end(), apres.trim_start());
            avant.ends_with(['×', '*']) || avant.ends_with(" x") || apres.starts_with(['×', '*']) || apres.starts_with("x ")
        };
        let dit = |avant: &str, apres: &str| dit_l_operation(avant, "multipliant") || [" affecté du coefficient", " affecté d'un coefficient de"].iter().any(|m| avant.trim_end().ends_with(m)) || signe(avant, apres);
        nombre_dit_dans(texte, n, entoure, &["fois", "plafond"]) || nombre_dit_dans(texte, n, &|avant, apres| dit(avant, apres) && entoure(avant, apres), &[])
    }
}

/// LE NOMBRE QU'UNE FORMULE DONNE A UNE DE SES LETTRES (« Tmin = 0,0200 », « la valeur P est fixée à 1,75 »).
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
        // Ce nombre n'a pas d'unite : rien, une ponctuation, ou « pour les revenus… » le suit.
        let nu = |apres: &str| apres.trim_start().is_empty() || apres.starts_with(['.', ',', ';', ')']) || apres.starts_with(" pour ");
        nombre_dit_dans(texte, crate::grandeurs::decimal(self.0), &|avant, apres| dit(avant) && nu(apres), &[])
    }
}

/// Des mois de salaire (« un demi-mois », « un mois et demi »).
impl ValeurDeTexte for MoisDeSalaire {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<MoisDeSalaire, D::Error> {
        <MoisDeSalaire as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, self.nombre(), &|_, _| true, &["mois", "fois le salaire"])
    }
}

/// UN DELAI DU CALENDRIER, dans l'unite de son texte : des jours (`{"heures": 48}`, `{"semaines": 2}`), ou des mois, qui
/// menent au meme quantieme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DureeCivile {
    Jours(Duree<EnJours>),
    Mois(Duree<EnMois>),
}

impl DureeCivile {
    /// Le jour qui suit `depuis` de ce delai.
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

/// Une duree s'ecrit dans l'unite de son texte (`{"semaines": 2}`, `{"jours": 14}`, `{"heures": 48}`) : la meme valeur.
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

/// DES JOURS OUVRABLES (« trente jours ouvrables », « deux jours et demi ouvrables ») : le mot « ouvrables » en est.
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

/// LA DUREE QU'UN TEXTE COMPTE POUR UN MOIS (« assimilées à un mois de travail effectif […] les périodes équivalentes à
/// quatre semaines ») : il dit « à un mois », puis « équivalentes à », puis la duree. Des « jours de travail » n'en sont pas
/// une : la duree se compte sur le calendrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VautUnMois(Duree<EnJours>);

impl VautUnMois {
    /// LES MOIS QUE FAIT `service`, chacun une de ces durees entiere ; rien quand elle est nulle.
    pub fn mois(self, service: Duree<EnJours>) -> Option<NombreDeMois> {
        service.contient_de(self.0).map(NombreDeMois::entiers)
    }
}

impl ValeurDeTexte for VautUnMois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<VautUnMois, D::Error> {
        Duree::<EnJours>::lue(d).map(VautUnMois)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let texte = a_plat(texte);
        let equivalentes = texte.split_once("à un mois").and_then(|(_, suite)| suite.split_once("équivalentes à"));
        equivalentes.is_some_and(|(_, duree)| self.0.se_lit_entre(duree, &|_, apres| !apres.trim_start().starts_with("de travail")))
    }
}

/// Ce texte dit-il `n` heures ?
pub(crate) fn des_heures_dites_dans(texte: &str, n: u32) -> bool {
    nombre_dit_dans(texte, Decimal::from(n), &|_, _| true, &["heure"])
}

/// Des jours ouvrables : leur nombre.
impl ValeurDeTexte for DelaiEnJoursOuvrables {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DelaiEnJoursOuvrables, D::Error> {
        <DelaiEnJoursOuvrables as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.a_ecrire()), &|_, _| true, &["jours ouvrables"])
    }
}

/// Des jours ouvres : leur nombre.
impl ValeurDeTexte for JoursOuvres {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JoursOuvres, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(JoursOuvres::de)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.nombre()), &|_, _| true, &["jours ouvrés"])
    }
}

/// « 2/3 », ecrite ainsi dans une donnee ; `None` : ce n'est pas une fraction.
impl FractionDeTexte {
    pub fn ecrite(texte: &str) -> Option<FractionDeTexte> {
        let entier = |s: &str| (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<u32>().ok()).flatten();
        let (n, d) = texte.split_once('/')?;
        Some(FractionDeTexte { numerateur: entier(n)?, denominateur: std::num::NonZeroU32::new(entier(d)?)? })
    }
}

/// UNE FRACTION QU'UN TEXTE POSE (« trois quarts », « 52/12 ») : ses deux nombres, tels qu'il les ecrit, que rien n'arrondit
/// avant la fin du calcul.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FractionDeTexte {
    numerateur: u32,
    denominateur: std::num::NonZeroU32,
}

impl FractionDeTexte {
    /// Exacte, pour les comptes qui n'arrondissent qu'a leur fin (`date::Anciennete::par_annee`).
    pub(crate) fn exacte(self) -> crate::fraction::Fraction {
        crate::fraction::Fraction::de(i128::from(self.numerateur), u128::from(self.denominateur.get()))
    }

    /// La fraction de `g` : le produit, puis le quotient.
    pub fn de<G: crate::grandeurs::Grandeur>(self, g: G) -> G {
        crate::grandeurs::fraction_de(g, self.numerateur, self.denominateur.get())
    }

    /// Ce dont `g` est la fraction : le produit par le denominateur, puis le quotient. Un numerateur nul ne se lit pas.
    pub fn le_tout<G: crate::grandeurs::Grandeur>(self, g: G) -> G {
        crate::grandeurs::fraction_de(g, self.denominateur.get(), self.numerateur)
    }
}

/// TANT D'A PAR B, QU'UN TEXTE DIT D'UNE FRACTION (« 52/12 » : cinquante-deux semaines pour douze mois) : ses deux nombres, et
/// ses deux mots, que le meme texte dit (`Unique`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractionPar<A, B>(FractionDeTexte, std::marker::PhantomData<(A, B)>);

impl<A: Unique, B: Unique> FractionPar<A, B> {
    /// Tant d'A par B, exact.
    pub fn par(self) -> Par<A, B> {
        Par::en_fraction(self.0.numerateur, self.0.denominateur.get())
    }
}

/// Des semaines par mois, et elles seules : une fraction ne dit pas elle-meme lequel de ses deux nombres compte l'un des mots.
impl ValeurDeTexte for FractionPar<crate::grandeurs::Semaines, NombreDeMois> {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        <FractionDeTexte as ValeurDeTexte>::lue(d).map(|f| FractionPar(f, std::marker::PhantomData))
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.0.se_lit_dans(texte) && nomme::<crate::grandeurs::Semaines>(texte) && nomme::<NombreDeMois>(texte)
    }
}

/// AU PRORATA, sous toutes ses facons : un seul calcul, que les textes disent de plusieurs manieres. Celui qui le porte le
/// fait lui-meme (`de`) ; il nomme ce qu'il compte (`Q`), et son texte doit le dire aussitot apres (« à due proportion du nombre
/// de jours », « au prorata de son montant »).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuProrata<Q>(std::marker::PhantomData<Q>);

/// Les facons dont un texte dit « au prorata », mot a mot ; ce qu'il compte les suit aussitot.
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

/// Une grandeur au prorata de laquelle un texte compte : ses mots, entiers, dans leur ordre.
pub trait Proportionnee: Grandeur {
    const MOTS: &'static [&'static [&'static str]];
    /// « Pro rata temporis » la nomme-t-il ?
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
    const MOTS: &'static [&'static [&'static str]] = &[&["montant"], &["salaire"], &["rémunération"], &["revenus", "d", "activité"]];
}

impl Proportionnee for Taux {
    const MOTS: &'static [&'static [&'static str]] = &[&["taux"]];
}

/// Ces mots commencent-ils par l'un de ceux de `Q`, passe ce qui l'introduit (« du nombre de jours », « de ses heures »,
/// « 15 jours ») ?
fn nomme_aussitot<Q: Proportionnee>(mots: &[String]) -> bool {
    let introduit = |m: &&String| ["du", "de", "des", "d", "la", "le", "les", "l", "leur", "leurs", "son", "sa", "ses", "ce", "cette", "ces", "nombre"].contains(&m.as_str()) || m.chars().all(|c| c.is_ascii_digit());
    let reste = &mots[mots.iter().take_while(introduit).count()..];
    Q::MOTS.iter().any(|m| ces_mots_d_abord(reste, m))
}

fn ces_mots_d_abord(mots: &[String], voulus: &[&str]) -> bool {
    mots.len() >= voulus.len() && mots.iter().zip(voulus).all(|(a, b)| a == b)
}

/// Un texte compte-t-il au prorata de `Q` ? Il le dit d'une facon ; ou d'une division, « (nombre de jours rémunérés […] /
/// nombre de jours calendaires du mois) » ; ou « compte tenu de la durée de son travail […] proportionnelle ».
fn dit_au_prorata<Q: Proportionnee>(texte: &str) -> bool {
    texte.replace(" art. ", " art ").replace("(art. ", "(art ").replace(". ", ";").split(';').any(phrase_au_prorata::<Q>)
}

/// Une seule phrase le dit-elle ? « Pas réduit au prorata », dans la meme proposition, et « inversement proportionnel » disent le
/// contraire.
fn phrase_au_prorata<Q: Proportionnee>(texte: &str) -> bool {
    let mots_de = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).map(str::to_string).collect::<Vec<String>>();
    let mots = mots_de(texte);
    // La proposition de chaque mot : le rang de ses virgules.
    let propositions: Vec<usize> = texte.split(',').enumerate().flat_map(|(rang, p)| mots_de(p).into_iter().map(move |_| rang)).collect();
    let d_une_facon = (0..mots.len()).any(|i| {
        let ici = &mots[i..];
        // « Sans réduction au prorata » nie ; « sans condition d'ancienneté, au prorata », non.
        let nie = |k: usize| match mots[k].as_str() {
            "pas" | "jamais" => propositions[k] == propositions[i],
            // « Sans prorata » : le mot touche ce qu'il nie.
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
    /// La part de `g` que `part` fait sur `tout`, exacte.
    pub fn de<G: crate::grandeurs::Fractionnable>(self, g: G, part: Q, tout: crate::grandeurs::NonNul<Q>) -> G {
        self.pour_chacun(g, tout) * part
    }

    /// Ce que chaque unite de `tout` a de `g`.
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
        // Le mot qui la nomme : « tiers », « quarts », et a partir du cinquieme le rang (« quinzième »).
        let den = self.denominateur.get();
        let nomme = |m: &str| nom.contains(&m) || nom.contains(&m.trim_end_matches('s')) || (den > 4 && rang_du_mot(m.trim_end_matches('s')) == Some(den));
        // « le tiers », « au dixième », « réduite de moitié » : un seul, que l'article dit.
        let plat = a_plat(texte);
        let mots: Vec<&str> = plat.split(|c: char| !c.is_alphanumeric()).filter(|m| !m.is_empty()).collect();
        // Le tout et la moitie, d'un seul mot : « entièrement à la charge », « à parité », « à part égale », « à demi-tarif ».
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
        // « 66,66 % » : les deux tiers, que le texte coupe au centième.
        let au_centieme = Decimal::from(u64::from(self.numerateur) * 10_000 / u64::from(den)) / Decimal::ONE_HUNDRED;
        if nombre_dit_dans(texte, au_centieme, &|_, _| true, &["%"]) {
            return true;
        }
        let n = Decimal::from(self.numerateur);
        // « 2/3 », « 2/15e », « 2,5/10 » : la meme fraction ; « deux tiers », « un quinzième », « un demi-mois ».
        nombres_d_un_texte(&plat).into_iter().any(|(_, dit, reste)| {
            let en_chiffres = reste.strip_prefix('/').and_then(en_chiffres).is_some_and(|(sous, _)| !sous.is_zero() && dit * Decimal::from(den) == sous * n);
            en_chiffres || (dit == n && mots_de(reste).first().is_some_and(|m| nomme(m) || m.split('-').next().is_some_and(nomme)))
        })
    }
}

/// PLUSIEURS VALEURS QUE LES TEXTES D'UNE REGLE DISENT (« plus de 5 ans », « plus de 10 ans ») : au moins une, chacune dans
/// ses mots.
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

/// LE RANG D'UN JOUR, D'UNE SEMAINE OU D'UN MOIS (« le quatrième jour », « la fin du deuxième mois qui suit », « la 1re semaine ») : la duree qui mene a sa
/// fin. Il s'ecrit comme une duree (`{"mois": 2}`), et son texte le dit par son ordre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rang<U: UniteDeDuree>(Duree<U>);

impl<U: UniteDeDuree> Rang<U> {
    pub fn duree(self) -> Duree<U> {
        self.0
    }
}

impl Rang<EnMois> {
    /// Le dernier mois de `duree` : le vingt-quatrieme de vingt-quatre mois.
    pub fn dernier_de(duree: Duree<EnMois>) -> Rang<EnMois> {
        Rang(duree)
    }

    /// Le mois qui suit `duree` : le vingt-cinquieme apres vingt-quatre mois.
    pub fn apres(duree: Duree<EnMois>) -> Rang<EnMois> {
        Rang(duree.plus(Duree::UN_MOIS))
    }
}

/// « 1er », « 24e ».
impl std::fmt::Display for Rang<EnMois> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.0.mois_a_ecrire() {
            1 => f.write_str("1er"),
            n => write!(f, "{}e", n),
        }
    }
}

/// « 29e ».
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

/// « le 5e et 6e mois » : `duree` mois de suite, que `texte` nomme par leurs rangs, le dernier devant « mois ».
pub fn mois_qui_se_suivent(texte: &str, duree: Duree<EnMois>) -> bool {
    let plat = a_plat(texte);
    let mots = mots_de(&plat);
    // Chaque « mois » precede de rangs qui se suivent, « et » entre eux.
    mots.iter().enumerate().filter(|(_, m)| **m == "mois").any(|(i, _)| {
        let rangs: Vec<u32> = mots[..i].iter().rev().filter(|m| **m != "et").map_while(|m| rang_du_mot(m)).collect();
        rangs.len() > 1 && rangs.windows(2).all(|r| r[1] + 1 == r[0]) && u32::try_from(rangs.len()).is_ok_and(|n| Duree::mois(n) == duree)
    })
}

/// Le rang `n` est-il dit dans `texte`, juste devant son `unite` ? En chiffres ou en lettres ; un rang que `RANGS` n'a pas
/// n'est pas dit.
pub fn rang_dit_dans(texte: &str, n: u32, unite: &str) -> bool {
    let plat = a_plat(texte);
    mots_de(&plat).windows(2).any(|m| rang_du_mot(m[0]) == Some(n) && m[1].trim_end_matches('s') == unite.trim_end_matches('s'))
}

/// Les mots d'un texte a plat ; un mot compose est un seul mot (« vingt-neuvième » n'est pas « neuvième »).
pub(crate) fn mots_de(plat: &str) -> Vec<&str> {
    plat.split(|c: char| !c.is_alphanumeric() && c != '-').map(|m| m.trim_matches('-')).filter(|m| !m.is_empty()).collect()
}

/// Le rang que dit un mot, en chiffres (« 1er », « 11e ») ou en lettres (« première », « vingt-neuvième »).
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
    // « cinqu- », « neuv- », « quatr- », « onz- » : le nombre dont le rang vient.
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

impl ValeurDeTexte for JourDUnMois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<JourDUnMois, D::Error> {
        <u32 as serde::Deserialize>::deserialize(d).map(JourDUnMois)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, Decimal::from(self.0), &|avant, _| avant.trim_end().ends_with("le"), &["de ce mois", "du mois"])
    }
}

/// LE PORT D'UN SERVEUR, tel que sa page d'aide le dit (« Port : 993 »).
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

/// UN JOUR D'UNE ANNEE (« au plus tard le 15 janvier ») : son jour et son mois.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JourDUneAnnee {
    jour: u32,
    mois: MoisDeLAnnee,
}

impl JourDUneAnnee {
    /// Celui de l'annee `an`.
    pub fn de(self, an: Annee) -> R<Jour> {
        an.mois(self.mois).jour_exige(self.jour)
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

/// LE DERNIER JOUR D'UNE ECHEANCE DE L'ANNEE, dans le sens de son texte : « au plus tard le 31 mars », ou « avant le
/// 1er mars », ce jour-la exclu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DernierJour {
    AuPlusTard(JourDUneAnnee),
    Avant(JourDUneAnnee),
}

impl DernierJour {
    /// Celui de l'annee `an`.
    pub fn de(self, an: Annee) -> R<Jour> {
        match self {
            DernierJour::AuPlusTard(j) => j.de(an),
            DernierJour::Avant(j) => Ok(j.de(an)?.veille()?),
        }
    }

    /// « avant le 1er mars 2027 ».
    pub fn dit(self, an: Annee) -> String {
        match self {
            DernierJour::AuPlusTard(j) => format!("au plus tard le {} {}", j, an),
            DernierJour::Avant(j) => format!("avant le {} {}", j, an),
        }
    }
}

impl ValeurDeTexte for DernierJour {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DernierJour, D::Error> {
        <DernierJour as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let (sens, j) = match self {
            DernierJour::AuPlusTard(j) => ("au plus tard le", j),
            DernierJour::Avant(j) => ("avant le", j),
        };
        mots_dits_dans(texte, &format!("{} {}", sens, j))
    }
}

/// Un mois d'une annee (« mars 2026 »).
impl ValeurDeTexte for Mois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Mois, D::Error> {
        <Mois as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let dit = self.libelle(Graphie::Accentuee).to_lowercase();
        a_plat(texte).split(&dit).skip(1).any(|suite| !suite.starts_with(|c: char| c.is_ascii_digit()))
    }
}

/// Une annee dite en chiffres.
impl ValeurDeTexte for Annee {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Annee, D::Error> {
        <Annee as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.split(|c: char| !c.is_alphanumeric()).any(|m| m == self.to_string())
    }
}

/// LES AGES QU'UN TEXTE VISE : de l'un a l'autre (« âgés de seize à dix-sept ans » : `{"de": 16, "a": 17}`), en annees
/// revolues, le dernier compris, jusqu'a la veille de l'anniversaire qui le suit ; ou d'un cote (« plus de 50 ans » :
/// `{"au_dela": {"ans": 50}}`), que l'on a une fois ces annees accomplies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ages {
    De(u32, u32),
    Borne(Borne<Duree<EnMois>>),
}

impl Ages {
    /// Cet `age` en est-il ?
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

/// LE PALIER QU'UN TEXTE POSE DANS UNE GRANDEUR QUI SE COMPTE : de l'un a l'autre, les deux compris (« 8 à 15 » :
/// `{"de": 8, "a": 15}`) ; d'un cote (« 16 et plus », « Moins de 8 », une `Borne`) ; ou un seul nombre (le « contrat de 6
/// heures », en face des « contrats de plus de 6 heures » : `6`).
/// L'en-tete d'un tableau ne repete pas toujours l'unite : le sens suffit a reconnaitre ses nombres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Palier<G> {
    De(G, G),
    Borne(Borne<G>),
    Juste(G),
}

impl<G: Copy + PartialOrd> Palier<G> {
    /// `n` est-il dedans ?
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

/// CE TEXTE DIT-IL « `de` à `a` » ? Ou « `de` ou `a` », quand rien n'est entre les deux (« 1 ou 2 cachets »).
fn l_un_puis_l_autre(texte: &str, de: Decimal, a: Decimal) -> bool {
    let texte = a_plat(texte);
    nombres_d_un_texte(&texte).into_iter().any(|(_, n, suite)| {
        let suite = suite.trim_start();
        let vers = suite.strip_prefix("à ").or_else(|| suite.strip_prefix("ou ").filter(|_| a - de == Decimal::ONE));
        n == de && vers.is_some_and(|v| commence_par(v, a))
    })
}

/// CE TEXTE DIT-IL « de `de` à `a` ans », ou « entre `de` et `a` ans » ? L'unite suit le dernier, et peut se dire aussi au
/// premier (« de vingt-et-un ans à vingt-cinq ans »).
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

/// `texte` commence-t-il par ce nombre, en chiffres ?
pub(crate) fn commence_par(texte: &str, n: Decimal) -> bool {
    en_chiffres(texte.trim_start()).is_some_and(|(dit, _)| dit == n)
}

/// CE QU'UN TEXTE REVISE CHAQUE ANNEE (« révisés annuellement par décret », « fixé chaque année ») : une valeur ne vaut que
/// jusque-la. La donnee l'ecrit `{"ans": 1}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Revision(Duree<EnMois>);

impl Revision {
    /// Une valeur en vigueur `depuis` ce jour vaut-elle encore au `jour` ?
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

/// DES INDEMNITES JOURNALIERES, comptees par un texte (« le nombre maximal d'indemnités journalières […] est fixé à 360 ») :
/// chacune paie un jour.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct IndemnitesJournalieres(u32);

impl IndemnitesJournalieres {
    /// Les jours qu'elles paient.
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

/// LES DERNIERES PAIES QU'UN TEXTE COMPTE (« le montant des trois dernières paies des mois civils antérieurs ») : une par mois.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DernieresPaies(crate::compte::Compte);

impl DernieresPaies {
    pub fn combien(self) -> usize {
        self.0.combien()
    }
}

impl ValeurDeTexte for DernieresPaies {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DernieresPaies, D::Error> {
        <crate::compte::Compte as serde::Deserialize>::deserialize(d).map(DernieresPaies)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        nombre_dit_dans(texte, self.0.en_decimal(), &|_, _| true, &["dernières paies"])
    }
}

impl ValeurDeTexte for Jour {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Jour, D::Error> {
        <Jour as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        // « 1er janvier 2026 », « 01/01/2026 » ou « 2026-01-01 » dans une table, « 01012026 » dans une fiche de parametrage.
        let dit = self.dit().to_lowercase();
        code_dit_dans(texte, &self.jjmmaaaa())
            || code_dit_dans(texte, &self.jj_mm_aaaa())
            || code_dit_dans(texte, &self.iso())
            || a_plat(texte).split(&dit).collect::<Vec<_>>().windows(2).any(|w| !w[0].ends_with(|c: char| c.is_ascii_digit()) && !w[1].starts_with(|c: char| c.is_ascii_digit()))
    }
}

/// LE JOUR OU UNE REGLE PREND EFFET : celui que son texte dit, le premier jour de l'annee qu'il dit (« soit pour 2026 »), ou
/// celui de l'annee qui suit un jour qu'il dit (« à compter du premier jour de l'année suivant celle au cours de laquelle
/// l'arrêté d'extension a paru »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PriseDEffet {
    jour: Jour,
    dite: PriseDite,
}

/// Comment un texte dit une prise d'effet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PriseDite {
    LeJour,
    LAnnee(Annee),
    LAnneeQuiSuit(Jour),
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
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Le(jour) => PriseDEffet { jour, dite: PriseDite::LeJour },
            Ecrite::LAnnee { l_annee } => PriseDEffet { jour: l_annee.premier_jour(), dite: PriseDite::LAnnee(l_annee) },
            Ecrite::LAnneeQuiSuit { l_annee_qui_suit: dit } => {
                let suivante = dit.annee().suivante().map_err(|e| serde::de::Error::custom(e.phrase))?;
                PriseDEffet { jour: suivante.premier_jour(), dite: PriseDite::LAnneeQuiSuit(dit) }
            }
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self.dite {
            PriseDite::LeJour => self.jour.se_lit_dans(texte),
            PriseDite::LAnnee(annee) => annee.se_lit_dans(texte),
            PriseDite::LAnneeQuiSuit(dit) => dit.se_lit_dans(texte) && dit_l_annee_suivante(texte),
        }
    }

    /// Un texte dit la regle (« le premier jour de l'année suivant »), un autre le jour d'ou elle part.
    fn est_dite_par(&self, textes: &[&str]) -> bool {
        match self.dite {
            PriseDite::LeJour | PriseDite::LAnnee(_) => textes.iter().any(|t| self.se_lit_dans(t)),
            PriseDite::LAnneeQuiSuit(dit) => textes.iter().any(|t| dit.se_lit_dans(t)) && textes.iter().any(|t| dit_l_annee_suivante(t)),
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

/// Une duree dite dans une de ses unites (« quatorze jours » ou « deux semaines », « douze mois » ou « un an »).
fn duree_dite_dans(texte: &str, n: u32, entoure: &dyn Fn(&str, &str) -> bool, unites: &[(u32, &str)]) -> bool {
    unites.iter().any(|(contient, unite)| n.is_multiple_of(*contient) && nombre_dit_dans(texte, Decimal::from(n / contient), entoure, &[unite]))
}

/// LE NOMBRE `n` EST-IL DIT DANS `texte`, entier (ni « 7 » dans « 17 », ni « deux cents » dans « deux cent cinquante »), et
/// suivi d'une de ses `unites` quand il en a, et la ou ce qui l'`entoure` (avant lui, apres son unite) convient ? En
/// chiffres ou en lettres, la moitie comprise (« un demi-mois », « deux jours et demi »).
pub(crate) fn nombre_dit_dans(texte: &str, n: Decimal, entoure: &dyn Fn(&str, &str) -> bool, unites: &[&str]) -> bool {
    let texte = a_plat(texte);
    // Ce qui suit son unite, ou le nombre quand il n'en a pas ; rien : il n'a pas la sienne.
    let apres = |reste: &'_ str| -> Option<String> {
        if unites.is_empty() {
            return Some(reste.to_string());
        }
        let reste = reste.trim_start();
        // Le reste du mot (« ans », « euros ») est encore l'unite.
        unites.iter().find_map(|u| reste.strip_prefix(u)).map(|r| r.trim_start_matches(char::is_alphabetic).to_string())
    };
    let demi = Decimal::ONE / Decimal::TWO;
    nombres_d_un_texte(&texte).into_iter().any(|(avant, dit, reste)| {
        // « un mois et demi », « 1 mois 1/2 ».
        let entier = apres(reste).map(|a| match a.strip_prefix(" et demi").or_else(|| a.strip_prefix(" 1/2")) {
            Some(suite) => (dit + demi, suite.to_string()),
            None => (dit, a),
        });
        let moitie = reste.trim_start().strip_prefix("demi").and_then(|r| r.strip_prefix(['-', ' '])).and_then(apres).map(|a| (dit * demi, a));
        [entier, moitie].into_iter().flatten().any(|(dit, a)| dit == n && entoure(avant, &a))
    })
}

/// `texte` dit-il ce nombre, sans mot qui le suive (« égales à « 250.00 » ») ?
pub fn nombre_dit<G: Grandeur>(texte: &str, n: G) -> bool {
    nombre_dit_dans(texte, crate::grandeurs::decimal(n), &|_, _| true, &[])
}

fn dit_l_annee_suivante(texte: &str) -> bool {
    a_plat(texte).contains("premier jour de l'année suivant")
}

/// Un texte pour y chercher des mots : minuscules, blancs et apostrophes ordinaires, « inférieure », « supérieurs » et
/// « égale » ramenes a leur masculin, « 1 er janvier » en un mot, « 7 sept. 2026 » en entier, « 1 / 5 » sans ses blancs.
pub(crate) fn a_plat(texte: &str) -> String {
    let mut t = texte.replace(['\u{a0}', '\u{202f}', '\n'], " ").replace('’', "'").to_lowercase();
    for (accorde, simple) in [("a partir d", "à partir d"), (" sept. ", " septembre "), (" 1 er ", " 1er "), (" / ", "/"), (" ÷ ", "/"), ("érieures", "érieur"), ("érieure", "érieur"), ("érieurs", "érieur"), ("égales", "égal"), ("égale", "égal"), ("égaux", "égal")] {
        t = t.replace(accorde, simple);
    }
    t
}

/// LE NOMBRE QU'UNE PHRASE DIT ET QU'AUCUN DE SES TEXTES NE DIT, tel qu'elle l'ecrit : une phrase ne porte pas un nombre que
/// sa citation ne porte pas. « un » et « une » sont des articles, pas des nombres.
pub fn nombre_non_dit(phrase: &str, textes: &[&str]) -> Option<String> {
    let plat = |t: &str| a_plat(t).replace("premier", "1er");
    let dits: Vec<Decimal> = textes.iter().flat_map(|t| nombres_d_un_texte(&plat(t)).into_iter().map(|(_, n, _)| n).collect::<Vec<_>>()).collect();
    let phrase = plat(phrase);
    let article = |avant: &str, n: Decimal| n == Decimal::ONE && phrase[avant.len()..].starts_with("un");
    nombres_de(&phrase).into_iter().find(|(avant, n, _)| !article(avant, *n) && !dits.contains(n)).map(|(avant, _, reste)| phrase[avant.len()..phrase.len() - reste.len()].to_string())
}

/// LA GRANDEUR QU'UNE PHRASE DIT ET QU'AUCUN DE SES TEXTES NE DIT (« 50 salariés », « 10 % », « douze mois ») : un nombre que suit
/// un de ces mots. Le reste (« 27 caractères », « annexe 4 », « le 1er janvier ») dit comment remplir une case.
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

/// Les nombres que dit un texte officiel : `nombres_de`, et ceux dont il separe la decimale d'un blanc. Nos phrases n'en
/// separent aucune : « jusqu'à 460, 2 jours » y dit deux nombres.
fn nombres_d_un_texte(texte: &str) -> Vec<(&str, Decimal, &str)> {
    nombres_de(texte).into_iter().flat_map(|(avant, n, suite)| [Some((avant, n, suite)), decimale_ecartee(n, suite).map(|(n, suite)| (avant, n, suite))]).flatten().collect()
}

/// LA DECIMALE QU'UN TEXTE SEPARE D'UN BLANC (« par 4, 5 le salaire » : la 2642) : le nombre `entier` et sa decimale, et ce
/// qui suit ; aucun quand ce qui suit `suite` n'en est pas une.
fn decimale_ecartee(entier: Decimal, suite: &str) -> Option<(Decimal, &str)> {
    let apres = suite.strip_prefix(", ")?;
    let chiffres = apres.bytes().take_while(u8::is_ascii_digit).count();
    let n = format!("{}.{}", entier, apres.get(..chiffres).filter(|c| !c.is_empty())?).parse().ok()?;
    Some((n, &apres[chiffres..]))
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
    if texte[fin..].starts_with([',', '.']) {
        let decimales = chiffres(&texte[fin + 1..]);
        // « 9.40 » est un nombre ; « 01.05.2026 », non.
        let date = texte[fin..].starts_with('.') && texte[fin + 1 + decimales..].starts_with('.') && chiffres(&texte[fin + 2 + decimales..]) > 0;
        if decimales > 0 && !date {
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
