//! Les natures de contrat : ce que la DSN ecrit de la STRUCTURE d'un contrat, lu dans `donnees/contrats-base.json`.
//!
//! Ce module ne decide rien et ne calcule rien : il lit le fichier par sa forme (`lu`, la seule lecture), et rend des
//! valeurs.

use serde::{Deserialize, Serialize};
use socle::fichiers::{repr, CheminRelatif, NomDeFichier};

/// Les natures de contrat livrees, sous `donnees/`.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("contrats-base.json");
use socle::echec::R;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// La face de paie d'une nature : aux cachets et aux heures, ou au mois. C'est aussi la population que les fichiers
/// livres nomment (`intermittent`, `permanent` : `population`), qui se trie comme son texte.
///
/// Population : la face de paie d'une nature : à l'activité (l'intermittent) ou au mois (le permanent). `Activite`,
/// `Mensuelle`, écrits `activite`, `mensuelle` dans `contrats-base.json` (`paie`), et `intermittent`, `permanent` là où
/// les fichiers livrés nomment la population (`natures::population`) : les sections `par_nature` du barème et de ses
/// couches, la `nature` d'un effet de seuil, la section d'une nature (`bareme`), la `nature` d'une ligne du bordereau,
/// la `population` d'une grille des minima (absente : toutes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Paie {
    Activite,
    Mensuelle,
}

impl socle::valeur_de_texte::Designation for Paie {}

impl Paie {
    /// La population, telle que les fichiers livres l'ecrivent : `intermittent` (a l'activite), `permanent` (au mois).
    pub fn population(self) -> &'static str {
        match self {
            Paie::Activite => "intermittent",
            Paie::Mensuelle => "permanent",
        }
    }

    /// La population au pluriel, telle que l'ecran dit ceux qu'un contrat d'organisme couvre : `intermittents`,
    /// `permanents`.
    pub fn au_pluriel(self) -> &'static str {
        match self {
            Paie::Activite => "intermittents",
            Paie::Mensuelle => "permanents",
        }
    }
}

/// LA POPULATION ECRITE : `intermittent` ou `permanent`, la face de paie (`Paie`) la ou les fichiers livres la nomment
/// ainsi (les sections `par_nature` du bareme, la `population` d'une grille des minima, la `nature` d'une ligne du
/// bordereau, la section d'une nature de `contrats-base.json`). Un autre mot se refuse a la lecture, en le nommant.
pub mod population {
    use super::Paie;
    use serde::Deserialize;
    use std::collections::BTreeMap;

    fn lue<E: serde::de::Error>(texte: &str) -> Result<Paie, E> {
        match texte {
            "intermittent" => Ok(Paie::Activite),
            "permanent" => Ok(Paie::Mensuelle),
            _ => Err(E::custom(format!("{} n'est pas une population : intermittent ou permanent", socle::fichiers::repr(texte)))),
        }
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Paie, D::Error> {
        lue(&String::deserialize(d)?)
    }

    pub mod option {
        use super::{lue, Paie};
        use serde::Deserialize;

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Paie>, D::Error> {
            match Option::<String>::deserialize(d)? {
                Some(t) => lue(&t).map(Some),
                None => Ok(None),
            }
        }
    }

    /// Les cles d'une table par population.
    pub mod cles {
        use super::{lue, BTreeMap, Paie};
        use serde::Deserialize;

        pub fn deserialize<'de, D: serde::Deserializer<'de>, V: Deserialize<'de>>(d: D) -> Result<BTreeMap<Paie, V>, D::Error> {
            BTreeMap::<String, V>::deserialize(d)?.into_iter().map(|(k, v)| Ok((lue(&k)?, v))).collect()
        }

        pub mod option {
            use super::{lue, BTreeMap, Paie};
            use serde::Deserialize;

            pub fn deserialize<'de, D: serde::Deserializer<'de>, V: Deserialize<'de>>(d: D) -> Result<Option<BTreeMap<Paie, V>>, D::Error> {
                match Option::<BTreeMap<String, V>>::deserialize(d)? {
                    Some(m) => m.into_iter().map(|(k, v)| Ok((lue(&k)?, v))).collect::<Result<BTreeMap<Paie, V>, D::Error>>().map(Some),
                    None => Ok(None),
                }
            }
        }
    }
}

/// UNE RUBRIQUE DE LA NORME DSN, par son identifiant : « la logique de hierarchisation en structure, groupe, bloc,
/// rubrique » (`S21.G00.11.001` « comme identifiant de rubrique », cahier technique DSN 2026.1, chapitre 3, regles de
/// nommage, `atelier/reference/norme-dsn/texte/chapitre-3-structuration.txt` l. 135-149). Sa forme est celle que les
/// tables d'usages et de formats ecrivent : `S`, deux chiffres, `.G00.`, deux chiffres, un point, trois chiffres. Elle
/// s'ecrit et se trie comme ce texte : un objet indexe par elle s'ecrit comme quand elle en etait un.
///
/// Rubrique de la norme : l'identifiant d'une rubrique de la DSN, « structure, groupe, bloc, rubrique »
/// (`S21.G00.40.021`, cahier technique, chapitre 3, règles de nommage). Que portent la rubrique d'une liste de la norme
/// (`ListeDeLaNorme::RUBRIQUE`), les clés des tables d'usages et de formats, les `codes`, `champs`, `absents` et
/// `interdits` d'une nature de `contrats-base.json`, la rubrique d'une case de `champs-base.json`, ce que la lecture
/// d'une DSN garde, chaque ligne que l'écrivain pose (`dsn::Fichier::lignes`, qu'il reparcourt par bloc :
/// `du_meme_bloc`) ; une rubrique que le moteur nomme se vérifie à la compilation (`droit::rubrique!`). Les rubriques
/// que l'écrivain de la DSN passe à `dsn::Fichier::add` restent des littéraux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RubriqueDeLaNorme {
    structure: u8,
    bloc: u8,
    rubrique: u16,
}

/// Le chiffre a la place `i` d'un texte dont la forme est controlee.
const fn chiffre(o: &[u8], i: usize) -> u16 {
    (o[i] - b'0') as u16
}

impl RubriqueDeLaNorme {
    /// La rubrique que `o` ecrit, s'il a sa forme : le seul controle de la forme d'une rubrique.
    const fn de_la_forme(o: &[u8]) -> Option<RubriqueDeLaNorme> {
        if o.len() != 14 || o[0] != b'S' || o[3] != b'.' || o[4] != b'G' || o[5] != b'0' || o[6] != b'0' || o[7] != b'.' || o[10] != b'.' {
            return None;
        }
        let places = [1, 2, 8, 9, 11, 12, 13];
        let mut i = 0;
        while i < places.len() {
            if !o[places[i]].is_ascii_digit() {
                return None;
            }
            i += 1;
        }
        Some(RubriqueDeLaNorme {
            structure: (chiffre(o, 1) * 10 + chiffre(o, 2)) as u8,
            bloc: (chiffre(o, 8) * 10 + chiffre(o, 9)) as u8,
            rubrique: chiffre(o, 11) * 100 + chiffre(o, 12) * 10 + chiffre(o, 13),
        })
    }

    /// La rubrique que ce texte ecrit, s'il en ecrit une (une ligne d'une DSN lue : `rubrique,'valeur'`).
    pub fn lue(texte: &str) -> Option<RubriqueDeLaNorme> {
        RubriqueDeLaNorme::de_la_forme(texte.as_bytes())
    }

    /// La rubrique ecrite `texte` ; refus si elle n'en a pas la forme.
    pub fn lire(texte: &str) -> R<RubriqueDeLaNorme> {
        match RubriqueDeLaNorme::lue(texte) {
            Some(r) => Ok(r),
            None => Err(socle::refus!(
                "Rubrique {} : une rubrique de la norme DSN s'écrit comme S21.G00.40.021 (structure, groupe, bloc, rubrique).",
                repr(texte)
            )),
        }
    }

    /// LA RUBRIQUE QUE LE MOTEUR NOMME, ecrite en Rust : une constante, dont le compilateur refuse une forme fausse.
    pub const fn du_moteur(texte: &'static str) -> RubriqueDeLaNorme {
        match RubriqueDeLaNorme::de_la_forme(texte.as_bytes()) {
            Some(r) => r,
            None => panic!("rubrique de la norme mal formée"),
        }
    }

    /// Les deux rubriques sont d'un meme bloc : meme structure, meme bloc (`S21.G00.40.001` et `S21.G00.40.009`).
    pub fn du_meme_bloc(self, autre: RubriqueDeLaNorme) -> bool {
        self.bloc() == autre.bloc()
    }

    /// Le bloc de la rubrique (`S21.G00.40` pour `S21.G00.40.021`).
    pub fn bloc(self) -> BlocDeLaNorme {
        BlocDeLaNorme { structure: self.structure, bloc: self.bloc }
    }
}

/// UN BLOC DE LA NORME DSN, par son identifiant : la rubrique sans son numero (« Id bloc » du tableau des usages :
/// `S21.G00.40`, « Contrat (Contrat de travail, convention, mandat) »). Il s'ecrit et se trie comme ce texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlocDeLaNorme {
    structure: u8,
    bloc: u8,
}

impl BlocDeLaNorme {
    /// Le bloc ecrit `texte` ; refus s'il n'en a pas la forme (`S21.G00.40`).
    pub fn lire(texte: &str) -> R<BlocDeLaNorme> {
        match RubriqueDeLaNorme::lue(&format!("{}.000", texte)) {
            Some(r) if texte.len() == 10 => Ok(r.bloc()),
            _ => Err(socle::refus!("Bloc {} : un bloc de la norme DSN s'écrit comme S21.G00.40 (structure, groupe, bloc).", repr(texte))),
        }
    }
}

impl std::fmt::Display for BlocDeLaNorme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "S{:02}.G00.{:02}", self.structure, self.bloc)
    }
}

impl<'de> Deserialize<'de> for BlocDeLaNorme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = String::deserialize(d)?;
        BlocDeLaNorme::lire(&texte).map_err(serde::de::Error::custom)
    }
}

/// LA RUBRIQUE QUE LE MOTEUR NOMME A L'ENDROIT OU IL S'EN SERT (`rubrique!("S21.G00.40.049")`) : evaluee a la
/// compilation (`RubriqueDeLaNorme::du_moteur`), une forme fausse ne compile pas.
#[macro_export]
macro_rules! rubrique {
    ($texte:literal) => {
        const { $crate::natures::RubriqueDeLaNorme::du_moteur($texte) }
    };
}

/// Son texte l'ecrit (« S21.G00.40.086 »).
impl socle::valeur_de_texte::ValeurDeTexte for RubriqueDeLaNorme {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        <Self as Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        socle::valeur_de_texte::code_dit_dans(texte, &self.to_string())
    }
}

impl std::fmt::Display for RubriqueDeLaNorme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "S{:02}.G00.{:02}.{:03}", self.structure, self.bloc, self.rubrique)
    }
}

impl Serialize for RubriqueDeLaNorme {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for RubriqueDeLaNorme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = String::deserialize(d)?;
        RubriqueDeLaNorme::lire(&texte).map_err(serde::de::Error::custom)
    }
}

/// UNE LISTE DE VALEURS DE LA NORME DSN, close : la rubrique qu'elle remplit, chaque code, et la version de la norme ou
/// il entre dans la liste (`depuis`) ou en sort (`jusqu_a`) quand il n'est pas dans toutes. L'ensemble de ses codes est
/// l'union des listes des versions livrees, et chaque code n'est que dans celles que ses bornes disent : un test de
/// structure le tient, contre les listes relevees (`moteur/tests/fichiers/structure.rs`,
/// `formats-dsn-*-base.json`). La DSN n'ecrit un code que dans un fichier d'une version qui l'a
/// (`declarations::dsn::Fichier::ecrire_code`).
pub trait ListeDeLaNorme: Copy + std::fmt::Display + 'static {
    /// La rubrique que la liste remplit.
    const RUBRIQUE: RubriqueDeLaNorme;
    /// Toutes ses valeurs, dans l'ordre de leurs codes.
    fn toutes() -> &'static [Self];
    /// Son code.
    fn code_de_la_norme(self) -> &'static str;
    /// Celle de ce code, s'il en est une.
    fn du_code_de_la_norme(code: &str) -> Option<Self>;
    /// Ce que la liste est, pour une phrase (« Motif de recours »).
    fn quoi() -> &'static str;
    /// La premiere version de la norme dont la liste a ce code (`None` : des la plus ancienne livree).
    fn depuis(self) -> Option<VersionDeLaNorme>;
    /// La derniere version de la norme dont la liste a ce code (`None` : jusqu'a la plus recente livree).
    fn jusqu_a(self) -> Option<VersionDeLaNorme>;
}

/// UNE LISTE FERMEE DE CODES DE LA NORME, declaree une fois : chaque variante et son code, le seul endroit ou il s'ecrit.
/// Elle se lit et s'ecrit par son code ; un code qu'elle n'a pas se refuse a la lecture, en nommant ce code et sa rubrique.
/// Dans l'ordre de leurs codes : un objet indexe par elle s'ecrit comme quand son code etait un texte.
///
/// UNE LISTE FERMEE HORS DE LA NORME DSN (une liste des retours des organismes, celle d'un schema ou d'un guide) :
/// `codes_fermes! { Nom, "quoi", texte "fichier depose, l. a-b" { ... } }`. Elle fait de meme, sans rubrique : son refus
/// nomme le texte depose qui dit la liste, et elle n'est pas une `ListeDeLaNorme`.
#[macro_export]
macro_rules! codes_fermes {
    ($(#[$a:meta])* $nom:ident, $quoi:literal, texte $texte:literal {
        $( $(#[$va:meta])* $v:ident = $code:literal, )*
    }) => {
        $(#[$a])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $nom {
            $( $(#[$va])* $v, )*
        }

        impl $nom {
            pub const TOUS: &'static [$nom] = &[ $( $nom::$v, )* ];

            /// Leurs codes, dans l'ordre de la liste.
            pub const CODES: &'static [&'static str] = &[ $( $code, )* ];

            /// Le texte depose qui dit la liste.
            pub const TEXTE: &'static str = $texte;

            /// Son code, le seul endroit ou il s'ecrit.
            pub fn code(self) -> &'static str {
                match self { $( $nom::$v => $code, )* }
            }

            /// Celui de ce code, s'il en est un.
            pub fn du_code(code: &str) -> Option<$nom> {
                $nom::TOUS.iter().copied().find(|m| m.code() == code)
            }
        }

        impl socle::valeur_de_texte::Designation for $nom {}

        /// Son texte l'ecrit avec son libelle (« 043 - rupture conventionnelle »).
        impl socle::valeur_de_texte::ValeurDeTexte for $nom {
            fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                <Self as serde::Deserialize>::deserialize(d)
            }

            fn se_lit_dans(&self, texte: &str) -> bool {
                socle::valeur_de_texte::code_d_une_liste_dit_dans(texte, self.code())
            }
        }

        impl Ord for $nom {
            fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
                self.code().cmp(autre.code())
            }
        }

        impl PartialOrd for $nom {
            fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(autre))
            }
        }

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.pad(self.code())
            }
        }

        impl serde::Serialize for $nom {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.code())
            }
        }

        impl<'de> serde::Deserialize<'de> for $nom {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let code = <String as serde::Deserialize>::deserialize(d)?;
                $nom::du_code(&code).ok_or_else(|| {
                    if code.is_empty() {
                        serde::de::Error::custom(format!("{} non dit : le choisir dans la liste.", $quoi))
                    } else {
                        serde::de::Error::custom(format!("{} inconnu : {} (hors de la liste de {}).", $quoi, socle::fichiers::repr(&code), $texte))
                    }
                })
            }
        }
    };

    ($(#[$a:meta])* $nom:ident, $quoi:literal, $rubrique:literal {
        $( $(#[$va:meta])* $v:ident = $code:literal $(depuis $depuis:ident)? $(jusqu_a $jusqu:ident)?, )*
    }) => {
        $(#[$a])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $nom {
            $( $(#[$va])* $v, )*
        }

        impl $nom {
            pub const TOUS: &'static [$nom] = &[ $( $nom::$v, )* ];

            /// Leurs codes, dans l'ordre de la liste.
            pub const CODES: &'static [&'static str] = &[ $( $code, )* ];

            /// Son code, le seul endroit ou il s'ecrit.
            pub fn code(self) -> &'static str {
                match self { $( $nom::$v => $code, )* }
            }

            /// Celui de ce code, s'il en est un.
            pub fn du_code(code: &str) -> Option<$nom> {
                $nom::TOUS.iter().copied().find(|m| m.code() == code)
            }
        }

        impl $crate::natures::ListeDeLaNorme for $nom {
            const RUBRIQUE: $crate::natures::RubriqueDeLaNorme = $crate::natures::RubriqueDeLaNorme::du_moteur($rubrique);

            fn toutes() -> &'static [$nom] {
                $nom::TOUS
            }

            fn code_de_la_norme(self) -> &'static str {
                self.code()
            }

            fn du_code_de_la_norme(code: &str) -> Option<$nom> {
                $nom::du_code(code)
            }

            fn quoi() -> &'static str {
                $quoi
            }

            fn depuis(self) -> Option<$crate::natures::VersionDeLaNorme> {
                // La borne que la declaration ecrit, ou aucune.
                match self { $( $nom::$v => <[$crate::natures::VersionDeLaNorme]>::first(&[$( $crate::natures::VersionDeLaNorme::$depuis )?]).copied(), )* }
            }

            fn jusqu_a(self) -> Option<$crate::natures::VersionDeLaNorme> {
                match self { $( $nom::$v => <[$crate::natures::VersionDeLaNorme]>::first(&[$( $crate::natures::VersionDeLaNorme::$jusqu )?]).copied(), )* }
            }
        }

        impl socle::valeur_de_texte::Designation for $nom {}

        /// Son texte l'ecrit avec son libelle (« 043 - rupture conventionnelle »).
        impl socle::valeur_de_texte::ValeurDeTexte for $nom {
            fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                <Self as serde::Deserialize>::deserialize(d)
            }

            fn se_lit_dans(&self, texte: &str) -> bool {
                socle::valeur_de_texte::code_d_une_liste_dit_dans(texte, self.code())
            }
        }

        impl Ord for $nom {
            fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
                self.code().cmp(autre.code())
            }
        }

        impl PartialOrd for $nom {
            fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(autre))
            }
        }

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.pad(self.code())
            }
        }

        impl serde::Serialize for $nom {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.code())
            }
        }

        impl<'de> serde::Deserialize<'de> for $nom {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let code = <String as serde::Deserialize>::deserialize(d)?;
                $nom::du_code(&code).ok_or_else(|| {
                    // Une case vide se dit telle ; une liste de 80 codes ne se lit pas : le code faux et sa rubrique suffisent.
                    if code.is_empty() {
                        serde::de::Error::custom(format!("{} non dit : le choisir dans la liste.", $quoi))
                    } else {
                        serde::de::Error::custom(format!(
                            "{} inconnu : {} (hors de la liste de la norme, {}).",
                            $quoi,
                            socle::fichiers::repr(&code),
                            <$nom as $crate::natures::ListeDeLaNorme>::RUBRIQUE
                        ))
                    }
                })
            }
        }
    };
}
pub(crate) use codes_fermes;

codes_fermes! {
    /// UNE VERSION DE LA NORME DSN (S10.G00.00.006, « Numéro de version de la norme utilisée »,
    /// `atelier/reference/norme-dsn/texte/bloc-S10.G00.00.txt`) : chaque cahier n'en a qu'une valeur, que sa table des
    /// formats releve (`formats-dsn-base.json`, « P26V01 » ; `formats-dsn-p27v01-base.json`, « P27V01 »). Une version
    /// neuve se livre avec une mise a jour du logiciel ; ce que chacune declenche, `norme-dsn-base.json` le dit
    /// (`declarations::norme`).
    //
    // Version de la norme : la version de la norme DSN d'un fichier (S10.G00.00.006 : `P26V01`, `P27V01`). Une liste
    // de la norme, que porte `declarations::norme::Norme` ; une DSN lue d'une version non livrée n'en a pas.
    VersionDeLaNorme, "Version de la norme", "S10.G00.00.006" {
        P26V01 = "P26V01" jusqu_a P26V01,
        P27V01 = "P27V01" depuis P27V01,
    }
}

/// LE NUMERO DE FRACTION D'UNE DECLARATION (S20.G00.05.003) : « exprimé par 'nd' avec : n = numéro de la fraction,
/// d = nombre total de fractions, n doit être inférieur ou égal à d » ; « Pour une entreprise non fractionnée mettre
/// 11 » (cahier technique DSN 2026.1, `atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt` l. 91-102). Deux
/// chiffres, `N [2,2]` (l. 115 ; CSL P26V01 `[1-9]{2}`, P27V01 `(1[1-9])|([2-9][0-9])`,
/// `texte-2027/bloc-S20.G00.05.txt` l. 105) : chaque `nd` avec 1 <= n <= d <= 9 passe les deux. Il s'ecrit et se lit
/// par ce texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fraction {
    numero: u8,
    nombre: u8,
}

impl Fraction {
    /// « Pour une entreprise non fractionnée mettre 11 » (bloc l. 102) ; un signalement ne porte qu'elle (CCH-11).
    pub const NON_FRACTIONNEE: Fraction = Fraction { numero: 1, nombre: 1 };

    /// La fraction que ce texte ecrit, s'il en a la forme (`nd`, 1 <= n <= d <= 9).
    pub fn lue(texte: &str) -> Option<Fraction> {
        match texte.as_bytes() {
            [n @ b'1'..=b'9', d @ b'1'..=b'9'] if n <= d => Some(Fraction { numero: n - b'0', nombre: d - b'0' }),
            _ => None,
        }
    }

    /// La fraction ecrite `texte` ; refus si elle n'en a pas la forme.
    pub fn lire(texte: &str) -> R<Fraction> {
        Fraction::lue(texte).ok_or_else(|| {
            socle::refus!(
                "Numéro de fraction de déclaration {} : il s'écrit « nd », n le numéro de la fraction et d leur nombre, n au plus d (S20.G00.05.003 ; « 11 » pour une entreprise non fractionnée).",
                repr(texte)
            )
        })
    }
}

impl std::fmt::Display for Fraction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.numero, self.nombre)
    }
}

impl Serialize for Fraction {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Fraction {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = String::deserialize(d)?;
        Fraction::lire(&texte).map_err(serde::de::Error::custom)
    }
}

/// LE NUMERO D'ORDRE D'UNE DECLARATION (S20.G00.05.004) : « attribué par le déclarant », il « permet d'identifier le rang
/// de constitution d'une déclaration au cours du mois courant » ; `N [1,15]`, CSL `0|[1-9][0-9]*` (cahier technique DSN
/// 2026.1, `atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt` l. 117-124 ; le meme en 2027,
/// `texte-2027/bloc-S20.G00.05.txt` l. 107-120). NEOReS le reprend (RO.B000.R012). Il s'ecrit en decimal, sans zero de
/// tete, et se lit dans cette forme seule ; le journal des envois l'ecrit aussi en nombre (`en_nombre`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NumeroDOrdre(u64);

impl NumeroDOrdre {
    /// Le premier numero que le moteur donne : celui qui suit « aucun ».
    pub const PREMIER: NumeroDOrdre = NumeroDOrdre(1);

    /// Au plus quinze chiffres (`[1,15]`).
    const PLUS_GRAND: u64 = 999_999_999_999_999;

    /// Le numero que ce texte ecrit, s'il en a la forme (`0|[1-9][0-9]*`, au plus quinze chiffres).
    pub fn lu(texte: &str) -> Option<NumeroDOrdre> {
        let o = texte.as_bytes();
        if o.is_empty() || o.len() > 15 || !o.iter().all(u8::is_ascii_digit) || (o.len() > 1 && o[0] == b'0') {
            return None;
        }
        Some(NumeroDOrdre(o.iter().fold(0u64, |n, c| n * 10 + u64::from(c - b'0'))))
    }

    /// Le numero ecrit `texte` ; refus s'il n'en a pas la forme.
    pub fn lire(texte: &str) -> R<NumeroDOrdre> {
        NumeroDOrdre::lu(texte).ok_or_else(|| {
            socle::refus!(
                "Numéro d'ordre de déclaration {} : il s'écrit en chiffres, sans zéro en tête, au plus quinze (S20.G00.05.004).",
                repr(texte)
            )
        })
    }

    /// Le numero `n` ; refus s'il a plus de quinze chiffres.
    pub fn du_nombre(n: u64) -> R<NumeroDOrdre> {
        if n > NumeroDOrdre::PLUS_GRAND {
            return Err(socle::refus!("Numéro d'ordre de déclaration {} : il a au plus quinze chiffres (S20.G00.05.004).", n));
        }
        Ok(NumeroDOrdre(n))
    }

    /// Le numero qui suit `dernier` ; le premier quand il n'y en a aucun ; refus au-dela de quinze chiffres.
    pub fn suivant(dernier: Option<NumeroDOrdre>) -> R<NumeroDOrdre> {
        match dernier {
            Some(o) => NumeroDOrdre::du_nombre(o.0 + 1),
            None => Ok(NumeroDOrdre::PREMIER),
        }
    }
}

impl std::fmt::Display for NumeroDOrdre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Serialize for NumeroDOrdre {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for NumeroDOrdre {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = String::deserialize(d)?;
        NumeroDOrdre::lire(&texte).map_err(serde::de::Error::custom)
    }
}

/// UN NUMERO D'ORDRE ECRIT EN NOMBRE (`#[serde(with = "droit::natures::en_nombre")]`) : le journal des envois
/// (`ordre_test`) et les charges des routes l'ecrivent ainsi ; `option` pour un `Option<NumeroDOrdre>` (`null` : aucun).
pub mod en_nombre {
    use super::NumeroDOrdre;

    pub fn serialize<S: serde::Serializer>(o: &NumeroDOrdre, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(o.0)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NumeroDOrdre, D::Error> {
        let n = <u64 as serde::Deserialize>::deserialize(d)?;
        NumeroDOrdre::du_nombre(n).map_err(serde::de::Error::custom)
    }

    pub mod option {
        use super::NumeroDOrdre;

        pub fn serialize<S: serde::Serializer>(o: &Option<NumeroDOrdre>, s: S) -> Result<S::Ok, S::Error> {
            match o {
                Some(o) => s.serialize_some(&o.0),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<NumeroDOrdre>, D::Error> {
            match <Option<u64> as serde::Deserialize>::deserialize(d)? {
                Some(n) => NumeroDOrdre::du_nombre(n).map(Some).map_err(serde::de::Error::custom),
                None => Ok(None),
            }
        }
    }
}

/// L'IDENTIFIANT D'UNE DECLARATION ANNULEE OU REMPLACEE (S20.G00.05.006) : « une concaténation de la date de constitution
/// du fichier (S20.G00.05.007) et du numéro d'ordre de la déclaration (S20.G00.05.004) de la déclaration annulée » ;
/// `X [9,23]`, CSL `(0[1-9]|[1-2][0-9]|3[0-1])(0[1-9]|1[0-2])(19|20)[0-9]{2}(0|[1-9][0-9]*)` (cahier technique DSN
/// 2026.1, `atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt` l. 136-152 ; le meme en 2027,
/// `texte-2027/bloc-S20.G00.05.txt` l. 132-148). Il s'ecrit et se lit `JJMMAAAA` suivi du numero.
///
/// Identifiant de déclaration : la déclaration qu'un annule-et-remplace ou un annule vise (S20.G00.05.006) : sa date de
/// constitution `JJMMAAAA` et son numéro d'ordre ; que portent les options des signalements, la DSN lue, les charges
/// des signalements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IdentifiantDeDeclaration {
    pub constitue_le: socle::date::Jour,
    pub ordre: NumeroDOrdre,
}

impl IdentifiantDeDeclaration {
    /// L'identifiant que ce texte ecrit, s'il en a la forme.
    pub fn lu(texte: &str) -> Option<IdentifiantDeDeclaration> {
        if texte.len() < 9 || texte.len() > 23 || !texte.is_ascii() {
            return None;
        }
        let (date, ordre) = texte.split_at(8);
        let constitue_le = socle::piece::Zone::lue(date, socle::piece::format::Jjmmaaaa).valeur().filter(|j| (socle::annee!("1900")..=socle::annee!("2099")).contains(&j.annee()))?;
        Some(IdentifiantDeDeclaration { constitue_le, ordre: NumeroDOrdre::lu(ordre)? })
    }

    /// L'identifiant ecrit `texte` ; refus s'il n'en a pas la forme.
    pub fn lire(texte: &str) -> R<IdentifiantDeDeclaration> {
        IdentifiantDeDeclaration::lu(texte).ok_or_else(|| {
            socle::refus!(
                "Identifiant de la déclaration annulée ou remplacée {} : il s'écrit JJMMAAAA, la date de constitution de cette déclaration, suivie de son numéro d'ordre (S20.G00.05.006).",
                repr(texte)
            )
        })
    }
}

impl std::fmt::Display for IdentifiantDeDeclaration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.constitue_le.jjmmaaaa(), self.ordre)
    }
}

impl Serialize for IdentifiantDeDeclaration {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for IdentifiantDeDeclaration {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = String::deserialize(d)?;
        IdentifiantDeDeclaration::lire(&texte).map_err(serde::de::Error::custom)
    }
}

codes_fermes! {
    /// UN MOTIF DE RECOURS (S21.G00.40.021), la liste entiere de la norme (cahier technique DSN 2026.1 p. 194-195,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` ; classeur 2027.1.2, type `DSN_Motifs_Recours`). Ceux
    /// qu'une nature offre a la saisie, et ce que chacun porte en plus (la personne remplacee), `contrats-base.json` le
    /// dit (`natures.cdd.champs."S21.G00.40.021".valeurs`, `Proprietes::motif_de_remplacement`,
    /// `Proprietes::motif_recours_refuse`) ; le CDDU fixe le sien (05, `Proprietes::motif_recours_fixe`).
    MotifDeRecours, "Motif de recours", "S21.G00.40.021" {
        Remplacement = "01",
        Accroissement = "02",
        Saisonnier = "03",
        Vendanges = "04",
        ContratDUsage = "05",
        ObjetDefini = "06",
        RemplacementDUnChefDEntreprise = "07",
        RemplacementDUnChefDExploitationAgricole = "08",
        Insertion = "09",
        ComplementDeFormation = "10",
        Apprentissage = "11",
        RemplacementATempsPartiel = "12",
        AttenteDeSuppression = "13",
        ContratDeVoyage = "14",
        InterimaireBoeth = "15",
    }
}

codes_fermes! {
    /// UN MOTIF DE RUPTURE (S21.G00.62.002), la liste entiere de la norme (cahier technique DSN 2026.1 p. 270-274,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.62.txt` ; classeur 2027.1.2, type
    /// `RAC_Rupture_Motif_DSN_phase_1`). Ceux qu'une nature permet, `contrats-base.json` le dit
    /// (`natures.<n>.fin_de_contrat.motifs`, `Proprietes::motif_rupture_refuse`). 072 n'est que dans la liste 2027
    /// (`texte-2027/bloc-S21.G00.62.txt` l. 245).
    MotifDeRupture, "Motif de rupture", "S21.G00.62.002" {
        LicenciementLiquidationJudiciaire = "011",
        LicenciementFermetureDeLEtablissement = "012",
        LicenciementEconomique = "014",
        LicenciementFinDeChantier = "015",
        LicenciementAutreMotif = "020",
        AutreFinEconomique = "025",
        RuptureEconomiqueCsp = "026",
        FinDeCdd = "031",
        FinDeMissionDInterim = "032",
        InaptitudeDuCdd = "033",
        FinDEssaiParLEmployeur = "034",
        FinDEssaiParLeSalarie = "035",
        RuptureAnticipeeParLEmployeur = "036",
        RuptureAnticipeeParLeSalarie = "037",
        MiseALaRetraite = "038",
        DepartALaRetraite = "039",
        RuptureConventionnelle = "043",
        PriseDActe = "058",
        Demission = "059",
        DecesDeLEmployeur = "065",
        DecesDuSalarie = "066",
        RevocationAbandonDePoste = "070",
        RevocationSanctionPenale = "071",
        RevocationSanctionDisciplinaire = "072" depuis P27V01,
        FinDApprentissage = "081",
        ResiliationJudiciaire = "082",
        ForceMajeure = "083",
        CommunAccord = "084",
        FinDeMandat = "085",
        LicenciementCats = "086",
        LicenciementFauteGrave = "087",
        LicenciementFauteLourde = "088",
        LicenciementForceMajeure = "089",
        InaptitudeNonProfessionnelle = "091",
        InaptitudeProfessionnelle = "092",
        LicenciementDecisionAdministrative = "093",
        ArretDeTournage = "094",
        RuptureAnticipeeFauteGrave = "095",
        RuptureAnticipeeFauteLourde = "096",
        RuptureAnticipeeFermeture = "097",
        RetraitDEnfant = "098",
        Annulation = "099",
        Mutation = "100",
        RuptureConventionnelleCollective = "110",
        CongeDeMobilite = "111",
        AccordDePerformanceCollective = "112",
        LicenciementMotifSpecifique = "113",
        EntreeEnPap = "114",
        LicenciementLoiDe2017 = "115",
        FinDeLigneDeService = "116",
        LicenciementRefusCsp = "117",
        FinDeCape = "118",
        FinDAffectation = "119",
        TransfertSansRupture = "998",
        FinDeRelation = "999",
    }
}

codes_fermes! {
    /// LA MODALITE D'EXERCICE DU TEMPS DE TRAVAIL (S21.G00.40.014), la liste entiere de la norme (cahier technique DSN
    /// 2026.1 p. 189, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` ; classeur 2027.1.2, type
    /// `Travail_Modalite`). Le CDDU fixe la sienne (99, `Proprietes::modalite_fixee`) ; un engagement d'une autre
    /// nature la dit, ou la calcule (`engagement::Engagement::modalite_temps_travail`).
    ModaliteDuTempsDeTravail, "Modalité d'exercice du temps de travail", "S21.G00.40.014" {
        TempsPlein = "10",
        TempsPartiel = "20",
        TempsAlterne = "30",
        Cpa2004 = "40",
        TempsPartielDeDroit = "41",
        TempsPartielDeDroitPourEnfant = "42",
        NonConcerne = "99",
    }
}

codes_fermes! {
    /// L'UNITE DE MESURE DE LA QUOTITE DE TRAVAIL (S21.G00.40.011), la liste entiere de la norme (cahier technique DSN
    /// 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` ; relevee dans `formats-dsn-*-base.json`).
    /// Celle de chaque nature, et le plafond de sa quotite, `contrats-base.json` le dit (`unite_quotite`).
    UniteDeQuotite, "Unité de mesure de la quotité", "S21.G00.40.011" {
        Heure = "10",
        Journee = "12",
        ForfaitJour = "20",
        ForfaitHeure = "21",
        ALaPige = "31",
        ALaVacation = "32",
        ALaTache = "33",
        AuSmic = "34",
        ALaPart = "35",
        NonConcerne = "99",
    }
}

codes_fermes! {
    /// LA NATURE DU CONTRAT DECLAREE (S21.G00.40.007), la liste entiere de la norme (cahier technique DSN 2026.1,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` ; relevee dans `formats-dsn-*-base.json`, la meme pour les
    /// deux versions livrees). Celle de chaque nature, `contrats-base.json` la dit (`codes`, `Nature::nature_dsn`) ; le
    /// calcul en lit le CDD de droit prive (`cpf_cdd`, `majoration_chomage`).
    NatureDuContratDsn, "Nature du contrat", "S21.G00.40.007" {
        CdiDroitPrive = "01",
        CddDroitPrive = "02",
        ContratDeMission = "03",
        CdiIntermittent = "07",
        CdiInterimaire = "08",
        CdiDroitPublic = "09",
        CddDroitPublic = "10",
        DetachementAvecPension = "20",
        DetachementSansPension = "21",
        ConventionDeStage = "29",
        AppuiAuProjetDEntreprise = "32",
        NominationFonctionPublique = "50",
        CollaborateurOccasionnel = "51",
        CumulAccessoire = "52",
        EmploiPenitentiaire = "53",
        EmploiPenitentiaireEnApprentissage = "54",
        EngagementEducatif = "60",
        SoutienEtAideParLeTravail = "70",
        MandatSocial = "80",
        MandatDElu = "81",
        CdiDeChantier = "82",
        ServiceCivique = "89",
        AutreNature = "90",
        EngagementMaritimeCdi = "91",
        EngagementMaritimeCdd = "92",
        LigneDeService = "93",
    }
}

codes_fermes! {
    /// LE DISPOSITIF DE POLITIQUE PUBLIQUE (S21.G00.40.008), la liste entiere de la norme (cahier technique DSN 2026.1,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` ; relevee dans `formats-dsn-*-base.json`, la meme pour les
    /// deux versions livrees). Celui de chaque nature, `contrats-base.json` le dit (`codes`, `Nature::dispositif`) ; la
    /// contribution CPF-CDD en lit le « non concerne » (`cpf_cdd`).
    DispositifDePolitiquePublique, "Dispositif de politique publique", "S21.G00.40.008" {
        CuiInitiativeEmploi = "21",
        ParcoursEmploiCompetences = "41",
        CuiAccesALEmploiDom = "42",
        Professionnalisation = "61",
        ApprentissageArtisanal = "64",
        ApprentissageNonInscrit = "65",
        Cifre = "66",
        CddSeniors = "70",
        CddDInsertion = "71",
        ContratDeGeneration = "80",
        ApprentissageSecteurPublic = "81",
        ValorisationDeLExperience = "83",
        StageDeFormationProfessionnelle = "92",
        MiseEnSituationProfessionnelle = "93",
        AdulteRelais = "94",
        NonConcerne = "99",
    }
}

codes_fermes! {
    /// LA MODALITE DE DECLARATION DE LA FIN DE CONTRAT, le circuit derogatoire applique ou non (S21.G00.62.017), la liste
    /// entiere de la norme (cahier technique DSN 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.62.txt` ;
    /// relevee dans `formats-dsn-*-base.json`). Celle de chaque nature, `contrats-base.json` la dit
    /// (`fin_de_contrat.circuit_derogatoire`).
    ModaliteDeDeclarationDeFin, "Modalité de déclaration de la fin de contrat", "S21.G00.62.017" {
        CircuitDerogatoire = "01",
        SansCircuitDerogatoire = "02",
    }
}

/// CE QUE LA DSN SAIT D'UN CONTRAT, au mois qu'elle declare : rien encore (« infra DSN mensuelle » : il « n'a encore fait
/// l'objet d'aucune declaration mensuelle a la date de survenance de la fin du contrat », « declare en integralite dans
/// une seule DSN mensuelle », fiche net-entreprises 1741, `atelier/reference/sources/net-entreprises-base-connaissances/
/// net-entreprises-fiche1741-contrat-infra-dsn-mensuelle-20250707.txt`, l. 4-5), ou deja declare par la DSN d'un mois
/// precedent. Le circuit derogatoire n'est ouvert qu'au premier : « Le circuit derogatoire ne peut etre utilise que pour
/// un contrat d'usage qui n'a pas encore fait l'objet d'une declaration dans une precedente DSN mensuelle validee »
/// (cahier technique 2026.1, S21.G00.62.017, `atelier/reference/norme-dsn/texte/bloc-S21.G00.62.txt` l. 481-482 ; 2027,
/// `texte-2027/bloc-S21.G00.62.txt` l. 460-461) ; « Dans les autres cas, le declarant doit proceder selon la procedure
/// de droit commun (signalement) » (§ 2.5.3, `texte/chapitre-2-principes-de-constitution.txt` l. 2550-2556) ; « la
/// derogation n'est applicable en DSN que pour les contrats CDDU infra-DSN » (fiche 2062, l. 13).
///
/// Une DSN mensuelle declare chaque mois tout contrat qui le touche : un contrat commence avant le mois declare l'a ete
/// par la DSN de son premier mois (celle du logiciel, ou celle d'un ancien logiciel). Ce qu'il en est se lit sur son
/// debut et sur le mois (`du_contrat`), et seulement la : tous ceux qui ecrivent ou attendent la fin l'y lisent. Ce que
/// le moteur a ecrit hier se redecide donc aujourd'hui de la meme facon, sans rien relire de ce qui est parti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnuDeLaDsn {
    /// Le contrat commence dans le mois declare : aucune DSN precedente ne l'a porte.
    InfraDsn,
    /// Le contrat a commence avant : la DSN d'un mois precedent l'a declare.
    DejaDeclare,
}

impl ConnuDeLaDsn {
    /// Ce que la DSN du mois `mois` sait du contrat qui commence le `debut`, d'apres le calendrier. INFERENCE : la
    /// paie du moteur se ferme au mois civil, donc deux processus de paie sont deux mois civils, et « commence dans le
    /// mois » vaut
    /// « infra DSN mensuelle ». La fiche 1741 dit que cette notion « ne se définit donc ni en terme de durée du contrat,
    /// ni au sens calendaire » (l. 5 : le debut et la fin tombent « entre deux processus de traitement de la paie ») : une
    /// paie qui ne se fermerait pas au mois civil ne se lirait pas ainsi.
    ///
    /// INFERENCE aussi pour un debut corrige apres coup : un contrat d'usage dont on recule le debut dans le mois d'avant
    /// devient « deja declare », et la correction de sa fin s'ecrit alors hors du circuit derogatoire (62.017 = 02, avec
    /// son signalement), alors que la fiche net-entreprises 1902 (l. 14) demande de reporter le choix « précédemment
    /// transmis ». Le contrat corrige est un contrat a cheval sur deux paies : c'est ce que ses dates disent.
    pub fn du_contrat(debut: socle::date::Jour, mois: socle::mois::Mois) -> ConnuDeLaDsn {
        if debut < mois.premier_jour() {
            ConnuDeLaDsn::DejaDeclare
        } else {
            ConnuDeLaDsn::InfraDsn
        }
    }

    /// Le circuit derogatoire est-il ouvert a ce contrat : infra DSN mensuelle.
    pub fn ouvre_le_circuit(self) -> bool {
        self == ConnuDeLaDsn::InfraDsn
    }
}

codes_fermes! {
    /// LE TYPE D'UNE ACTIVITE (S21.G00.53.001), la liste entiere de la norme (cahier technique DSN 2026.1,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.53.txt` ; relevee dans `formats-dsn-*-base.json`).
    TypeDActivite, "Type d'activité", "S21.G00.53.001" {
        TravailRemunere = "01",
        AbsenceNonRemuneree = "02",
    }
}

codes_fermes! {
    /// L'UNITE DE MESURE D'UNE ACTIVITE (S21.G00.53.003), la liste entiere de la norme (cahier technique DSN 2026.1,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.53.txt` ; relevee dans `formats-dsn-*-base.json`). Celles de
    /// chaque nature, `contrats-base.json` le dit (`activites`).
    UniteDeMesure, "Unité de mesure d'une activité", "S21.G00.53.003" {
        Heure = "10",
        Journee = "12",
        ForfaitJour = "20",
        ForfaitHeure = "21",
        ALaPige = "31",
        ALaVacation = "32",
        ALaTache = "33",
        HeuresIntermittents = "35",
        CachetsGroupes = "36",
        CachetsIsoles = "37",
        JourCrpnpac = "38",
        Cachet = "39",
        JoursCalendairesDuPlafond = "40",
        HeureDimancheEsat = "41",
    }
}

/// UNE NATURE DE CONTRAT, et la seule facon d'en nommer une : personne n'en ajoute hors du logiciel, une nature neuve
/// arrive par une mise a jour. Elle s'ecrit par sa cle (`cle`), celle de `natures` dans `contrats-base.json`, qui dit ses
/// proprietes (`proprietes`) ; une cle qui n'en est pas une se refuse a la lecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NatureDeContrat {
    CdduSpectacle,
    Cdi,
    Cdd,
    Apprentissage,
    Professionnalisation,
    /// La convention de stage d'un etudiant (`crate::stage`) : pas un contrat de travail.
    Stage,
}

impl NatureDeContrat {
    pub const TOUTES: [NatureDeContrat; 6] = [
        NatureDeContrat::CdduSpectacle,
        NatureDeContrat::Cdi,
        NatureDeContrat::Cdd,
        NatureDeContrat::Apprentissage,
        NatureDeContrat::Professionnalisation,
        NatureDeContrat::Stage,
    ];

    /// Sa cle, le seul endroit ou elle s'ecrit.
    pub fn cle(self) -> &'static str {
        match self {
            NatureDeContrat::CdduSpectacle => "cddu_spectacle",
            NatureDeContrat::Cdi => "cdi",
            NatureDeContrat::Cdd => "cdd",
            NatureDeContrat::Apprentissage => "apprentissage",
            NatureDeContrat::Professionnalisation => "professionnalisation",
            NatureDeContrat::Stage => "stage",
        }
    }

    /// LA SEULE LECTURE D'UNE NATURE : ses proprietes, telles que `contrats-base.json` les dit.
    pub fn proprietes(self) -> R<Arc<Nature>> {
        Ok(lu()?.par_nature[self as usize].clone())
    }
}

/// Dans l'ordre de leurs cles : un objet indexe par nature s'ecrit comme quand sa cle etait un texte.
impl Ord for NatureDeContrat {
    fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
        self.cle().cmp(autre.cle())
    }
}

impl PartialOrd for NatureDeContrat {
    fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl std::fmt::Display for NatureDeContrat {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.cle())
    }
}

impl Serialize for NatureDeContrat {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.cle())
    }
}

impl<'de> Deserialize<'de> for NatureDeContrat {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let cle = String::deserialize(d)?;
        match NatureDeContrat::TOUTES.into_iter().find(|n| n.cle() == cle) {
            Some(n) => Ok(n),
            None => {
                let mut connues: Vec<&str> = NatureDeContrat::TOUTES.iter().map(|n| n.cle()).collect();
                connues.sort();
                Err(serde::de::Error::custom(format!("Nature de contrat inconnue : {}. Connues : {}.", repr(&cle), connues.join(", "))))
            }
        }
    }
}

/// UNE NATURE DE CONTRAT ET SES PROPRIETES (`Proprietes`, `natures.<cle>` de `contrats-base.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct Nature {
    pub cle: NatureDeContrat,
    proprietes: Proprietes,
    /// Le plafond de sa quotite, dans son unite (`PlafondDUneUnite`) ; nulle, une nature qui n'en declare pas (« 99 »).
    plafond_de_la_quotite: QuotiteDuContrat,
    /// Sa quotite de reference (`ReferenceDeLaQuotite`).
    quotite_de_reference: Option<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>>,
    /// Les mentions que la loi exige de son contrat ecrit ; aucune, une nature que le logiciel n'ecrit pas.
    mentions: Option<Vec<MentionExigee>>,
}

impl std::ops::Deref for Nature {
    type Target = Proprietes;
    fn deref(&self) -> &Proprietes {
        &self.proprietes
    }
}

socle::donnee_livree! {
    /// CE QUE `contrats-base.json` DIT D'UNE NATURE (`natures.<cle>`).
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Proprietes {
        pub libelle: String,
        /// Ce que le nom court veut dire, pour qui hesite en choisissant.
        pub aide: String,
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: String,
        pub paie: Paie,
        pub duree_indeterminee: bool,
        bareme: Bareme,
        unite_quotite: QuotiteDeLaNature,
        #[serde(rename = "quotite_reference_defaut")]
        quotite_reference: Option<ReferenceDeLaQuotite>,
        /// rubrique -> valeur fixe.
        codes: CodesFixes,
        /// rubrique -> d'ou la valeur vient.
        champs: BTreeMap<RubriqueDeLaNorme, Champ>,
        /// rubrique -> pourquoi cette nature ne l'ecrit pas.
        #[serde(rename = "absents")]
        _absents: BTreeMap<RubriqueDeLaNorme, String>,
        /// rubrique -> le controle qui la refuse pour cette nature.
        interdits: BTreeMap<RubriqueDeLaNorme, String>,
        /// Le contrat ecrit : son modele, celui de son avenant, ses mentions obligatoires.
        contrat_ecrit: Option<ContratEcrit>,
        /// Ce que la DPAE en ecrit ; `None` : elle n'est pas due (un stage n'est pas une embauche).
        dpae: Option<Dpae>,
        fin_de_contrat: FinDeContrat,
        remunerations: Remunerations,
        activites: Activites,
    }
}

socle::donnee_livree! {
    /// La section `par_nature` du bareme a appliquer par-dessus le statut (`None` : le corps du bareme), et la section des
    /// organismes et des contributions de la nature (`organismes-base.json`, `par_nature` ; la cle `nature` d'une ligne).
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bareme {
        #[serde(default, deserialize_with = "population::option::deserialize")]
        section: Option<Paie>,
        #[serde(deserialize_with = "population::deserialize")]
        organismes: Paie,
        #[serde(rename = "note")]
        _note: String,
    }
}

/// LA QUOTITE D'UN CONTRAT (S21.G00.40.012, .013), dans l'unite que dit S21.G00.40.011 (`Nature::unite_quotite`) : des
/// jours pour un contrat d'usage, des heures par mois pour un salarie au mois ; et son plafond (`Nature::plafond_quotite`).
/// S'ecrit par son unite et son nombre en texte (`{"heures": "151.67"}`, `{"jours": "5"}`), son echelle gardee.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuotiteDuContrat {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize", deserialize_with = "socle::grandeurs::ecrit::texte::deserialize")]
    Heures(socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>),
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize", deserialize_with = "socle::grandeurs::ecrit::texte::deserialize")]
    Jours(socle::grandeurs::Jours),
}

impl QuotiteDuContrat {
    /// L'unite que 40.011 dit (`unite`) compte-t-elle des jours (12, journee ; 20, forfait jour) ? Des heures sinon,
    /// 40.011 absent compris.
    fn en_jours(unite: Option<UniteDeQuotite>) -> bool {
        matches!(unite, Some(UniteDeQuotite::Journee | UniteDeQuotite::ForfaitJour))
    }

    /// LA QUOTITE QUE LA DSN DECLARE (S21.G00.40.012, .013), lue de son texte dans l'unite que 40.011 dit (`en_jours`) :
    /// la porte de sa lecture. La DSN importee est celle d'un logiciel de paie, qui dit le nombre. `None` : le texte
    /// n'est pas un nombre de la norme.
    pub fn de_la_dsn(unite: Option<UniteDeQuotite>, texte: &str) -> R<Option<QuotiteDuContrat>> {
        Ok(match QuotiteDuContrat::en_jours(unite) {
            true => socle::grandeurs::lu::norme(texte).map(QuotiteDuContrat::Jours),
            false => socle::grandeurs::lu::norme(texte).map(|h| heures_d_une_piece(h).map(QuotiteDuContrat::Heures)).transpose()?,
        })
    }

    /// DITE DANS UNE PHRASE (l'en-tete du bulletin d'un salarie au mois) : au centieme, la moitie au pair, sans zero
    /// inutile, la virgule decimale (« 151,67 », « 35 »).
    pub fn dite(self) -> String {
        match self {
            QuotiteDuContrat::Heures(h) => socle::texte::virgule(socle::grandeurs::au_centieme_au_pair(h)),
            QuotiteDuContrat::Jours(j) => socle::texte::virgule(socle::grandeurs::au_centieme_au_pair(j)),
        }
    }

    /// Ses heures, quand elle en compte ; des jours ne sont pas des heures : refus, qui nomme `quoi`.
    pub fn heures(self, quoi: &str) -> R<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>> {
        match self {
            QuotiteDuContrat::Heures(h) => Ok(h),
            QuotiteDuContrat::Jours(_) => Err(socle::refus!(socle::du_logiciel!("{} compte des heures, et ce contrat compte sa quotité en jours."), quoi)),
        }
    }

    /// Est-elle au moins `o` ? Deux quotites de la meme unite se comparent ; des heures et des jours, non : refus.
    pub fn au_moins(self, o: QuotiteDuContrat) -> R<bool> {
        match (self, o) {
            (QuotiteDuContrat::Heures(a), QuotiteDuContrat::Heures(b)) => Ok(a >= b),
            (QuotiteDuContrat::Jours(a), QuotiteDuContrat::Jours(b)) => Ok(a >= b),
            _ => Err(socle::echec::refus(socle::du_logiciel!("Une quotité en heures et une quotité en jours ne se comparent pas."))),
        }
    }

    /// LE RAPPORT de cette quotite a `o` (40.013 sur 40.012), de la meme unite : quotite / quotite = coefficient ;
    /// `None` quand `o` est nulle ; des heures et des jours : refus.
    pub fn rapport(self, o: QuotiteDuContrat) -> R<Option<socle::grandeurs::Coefficient>> {
        match (self, o) {
            (QuotiteDuContrat::Heures(a), QuotiteDuContrat::Heures(b)) => Ok(a.sur(b).map(socle::grandeurs::Par::en_coefficient)),
            (QuotiteDuContrat::Jours(a), QuotiteDuContrat::Jours(b)) => Ok(a.rapportee_a(b).map(socle::grandeurs::Par::en_coefficient)),
            _ => Err(socle::echec::refus(socle::du_logiciel!("Une quotité en heures et une quotité en jours ne se rapportent pas."))),
        }
    }
}

socle::donnee_livree! {
    /// S21.G00.40.011, l'unite de la quotite d'un contrat de cette nature.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct QuotiteDeLaNature {
        valeur: UniteDeQuotite,
        #[serde(rename = "quoi")]
        _quoi: String,
    }
}

crate::source::regle! {
    /// LE PLAFOND DE 40.012 ET DE 40.013 DANS UNE UNITE (CCH-12 du bloc 40 en journee, CCH-13 en heure).
    pub struct PlafondDUneUnite {
        pub plafond: QuotiteDuContrat,
    }
}

impl socle::valeur_de_texte::ValeurDeTexte for QuotiteDuContrat {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<QuotiteDuContrat, D::Error> {
        QuotiteDuContrat::deserialize(d)
    }

    /// La norme dit l'unite d'abord (« la valeur « 12 – journée » »), le plafond ensuite (« inférieures ou égales à « 31.00 » »).
    fn se_lit_dans(&self, texte: &str) -> bool {
        let Some((unite, plafond)) = texte.split_once("inférieures ou égales à") else { return false };
        match *self {
            QuotiteDuContrat::Heures(h) => unite.contains("heure") && socle::valeur_de_texte::nombre_dit(plafond, h),
            QuotiteDuContrat::Jours(j) => unite.contains("journée") && socle::valeur_de_texte::nombre_dit(plafond, j),
        }
    }
}

/// LA QUOTITE DE REFERENCE D'UN CONTRAT AU MOIS QUI N'EN DIT PAS D'AUTRE (`quotite_reference_defaut`) : la duree legale d'une
/// semaine (`mots::DureeLegale`), portee au mois (`regles::Mensualisation`), 151,67 h. Une entreprise dont la duree
/// collective est plus courte l'ecrit sur sa fiche (`quotite_reference`) ; plus longue, ses heures au-dela sont
/// supplementaires, et la quotite de reference ne les compte pas (cahier DSN 2027.1.1, p. 190).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ReferenceDeLaQuotite {
    DureeLegale,
}

socle::designations!(ReferenceDeLaQuotite, NatureDeContrat, CodesFixes, RemunerationDeChaquePaie, RubriqueDeLaNorme, crate::marqueurs::Marqueur, Mesure);

impl ReferenceDeLaQuotite {
    fn heures(self) -> R<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>> {
        match self {
            ReferenceDeLaQuotite::DureeLegale => {
                Ok((crate::mots::duree_legale()? * crate::regles::regles()?.mensualisation.semaines_par_mois.par()).au_centieme())
            }
        }
    }
}

/// UNE QUOTITE ET LE PLAFOND DE SA NATURE, dans la meme unite : ce que la DSN compare avant d'ecrire 40.012 et 40.013
/// (CCH-12 et CCH-13 du bloc 40). Elle ne se fait que du plafond que la nature donne (`Nature::selon_l_unite`,
/// `PlafondDeLaQuotite::plafonne`) : son plafond n'est jamais ecrit d'ailleurs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuotitePlafonnee(Plafonnee);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Plafonnee {
    Jours { quotite: socle::grandeurs::Jours, plafond: socle::grandeurs::Jours },
    Heures { quotite: socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>, plafond: socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois> },
}

/// LE PLAFOND DE 40.012 ET 40.013 D'UNE NATURE, dans l'unite de sa quotite (`G` : des jours ou des heures) : seule la
/// nature le donne (`Nature::selon_l_unite`), et il ne sert qu'a plafonner une quotite de cette unite (`plafonne`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlafondDeLaQuotite<G>(G);

impl PlafondDeLaQuotite<socle::grandeurs::Jours> {
    /// La quotite `quotite`, en jours, sous ce plafond.
    pub fn plafonne(self, quotite: socle::grandeurs::Jours) -> QuotitePlafonnee {
        QuotitePlafonnee(Plafonnee::Jours { quotite, plafond: self.0 })
    }
}

impl PlafondDeLaQuotite<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>> {
    /// La quotite `quotite`, en heures, sous ce plafond.
    pub fn plafonne(self, quotite: socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>) -> QuotitePlafonnee {
        QuotitePlafonnee(Plafonnee::Heures { quotite, plafond: self.0 })
    }
}

impl QuotitePlafonnee {
    pub fn quotite(self) -> QuotiteDuContrat {
        match self.0 {
            Plafonnee::Jours { quotite, .. } => QuotiteDuContrat::Jours(quotite),
            Plafonnee::Heures { quotite, .. } => QuotiteDuContrat::Heures(quotite),
        }
    }

    pub fn plafond(self) -> QuotiteDuContrat {
        match self.0 {
            Plafonnee::Jours { plafond, .. } => QuotiteDuContrat::Jours(plafond),
            Plafonnee::Heures { plafond, .. } => QuotiteDuContrat::Heures(plafond),
        }
    }

    /// La quotite depasse-t-elle son plafond ?
    pub fn depasse(self) -> bool {
        match self.0 {
            Plafonnee::Jours { quotite, plafond } => quotite > plafond,
            Plafonnee::Heures { quotite, plafond } => quotite > plafond,
        }
    }

    /// La quotite telle que la DSN la compte : au centieme, le demi au pair (40.012, 40.013).
    pub fn au_centieme_au_pair(self) -> QuotitePlafonnee {
        QuotitePlafonnee(match self.0 {
            Plafonnee::Jours { quotite, plafond } => Plafonnee::Jours { quotite: quotite.a_deux_decimales(), plafond },
            Plafonnee::Heures { quotite, plafond } => Plafonnee::Heures { quotite: quotite.a_deux_decimales(), plafond },
        })
    }
}

/// UN CODE D'UNE LISTE DE LA NORME (« 02 - Entrepreneur de spectacles vivants professionnel »), que la DSN ecrit tel quel.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeDUneListe(String);

impl socle::valeur_de_texte::ValeurDeTexte for CodeDUneListe {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<CodeDUneListe, D::Error> {
        String::deserialize(d).map(CodeDUneListe)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        socle::valeur_de_texte::code_d_une_liste_dit_dans(texte, &self.0)
    }
}

crate::source::regle! {
    /// Une rubrique a valeur fixe, et ce que la norme dit de cette valeur.
    #[derive(PartialEq)]
    pub struct CodeFixe {
        pub valeur: CodeDUneListe,
    }
}

/// LES VALEURS FIXES D'UNE NATURE (`codes` de `contrats-base.json`) : celles d'une liste que le logiciel declare
/// (`ListeDeLaNorme` : la modalite du temps de travail, le motif de recours) se lisent dans leur `enum` ; les autres
/// restent le texte que la DSN ecrit.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "BTreeMap<RubriqueDeLaNorme, CodeFixe>")]
struct CodesFixes {
    modalite: Option<ModaliteDuTempsDeTravail>,
    motif_recours: Option<MotifDeRecours>,
    autres: BTreeMap<RubriqueDeLaNorme, CodeFixe>,
}

/// La valeur fixe de la liste `T`, otee de `codes` : un code que la liste n'a pas se refuse, par l'erreur que la lecture
/// de serde attend (`CodesFixes::try_from`).
fn code_fixe<T: ListeDeLaNorme>(codes: &mut BTreeMap<RubriqueDeLaNorme, CodeFixe>) -> Result<Option<T>, <CodesFixes as TryFrom<BTreeMap<RubriqueDeLaNorme, CodeFixe>>>::Error> {
    match codes.remove(&T::RUBRIQUE) {
        None => Ok(None),
        Some(c) => T::du_code_de_la_norme(&c.valeur.0).map(Some).ok_or_else(|| {
            let connus: Vec<&str> = T::toutes().iter().map(|m| m.code_de_la_norme()).collect();
            socle::refus!("{} {} : {} inconnu. Connus : {}.", T::RUBRIQUE, T::quoi(), repr(&c.valeur.0), connus.join(", "))
        }),
    }
}

impl TryFrom<BTreeMap<RubriqueDeLaNorme, CodeFixe>> for CodesFixes {
    type Error = socle::echec::Echec;
    fn try_from(mut codes: BTreeMap<RubriqueDeLaNorme, CodeFixe>) -> Result<CodesFixes, Self::Error> {
        let modalite = code_fixe(&mut codes)?;
        let motif_recours = code_fixe(&mut codes)?;
        Ok(CodesFixes { modalite, motif_recours, autres: codes })
    }
}

socle::donnee_livree! {
    /// Une rubrique dont la valeur se lit sur l'engagement ou la fiche, et la case d'ou elle vient. Le motif de recours (S21.G00.40.021) d'un CDD porte
    /// en plus ses `valeurs` et s'il est `obligatoire`.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Champ {
        #[serde(rename = "vient_de")]
        _vient_de: String,
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: Option<String>,
        obligatoire: Option<bool>,
        valeurs: Option<Vec<RecoursOffert>>,
    }
}

socle::donnee_livree! {
    /// UN MOTIF DE RECOURS (S21.G00.40.021) qu'une nature propose.
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct RecoursOffert {
        pub code: MotifDeRecours,
        pub libelle: String,
        /// Le CDD conclu au titre du 1° de L1242-2 nomme la personne remplacee (L1242-12, 1°).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub personne_remplacee: Option<bool>,
    }
}

socle::donnee_livree! {
    /// UN MOTIF DE RUPTURE (S21.G00.62.002) que la CCH-11 autorise pour la nature.
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct RuptureOfferte {
        pub code: MotifDeRupture,
        pub libelle: String,
        /// La nature ne l'admet que tant que dure l'apprentissage par lequel son contrat commence (un CDI : 036, 037 et 084) : il
        /// est alors « régi par le présent titre » (C. trav. L. 6222-7), dont L. 6222-18 dit la rupture. La norme les admet aussi sous
        /// le dispositif 61 ; aucun texte depose ne donne a la professionnalisation d'un CDI une rupture a elle : elle finit comme
        /// tout CDI.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub en_apprentissage: Option<bool>,
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ContratEcrit {
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
        #[serde(rename = "note")]
        _note: String,
        /// Le nom du contrat, tel qu'une phrase le dit (« contrat de travail à durée déterminée »).
        nom: String,
        modele: NomDeFichier,
        avenant: NomDeFichier,
        phrases: Phrases,
        mentions: Vec<MentionDuContrat>,
    }
}

socle::donnee_livree! {
    /// LES PHRASES DE RENVOI du contrat ecrit (R. 1221-35 permet le renvoi aux textes) ; le motif, celui d'une nature qui
    /// fixe le sien (le CDDU).
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Phrases {
        pub motif: Option<PhraseDeRenvoi>,
        pub formation: PhraseDeRenvoi,
        pub conges: PhraseDeRenvoi,
        pub rupture: PhraseDeRenvoi,
    }
}

socle::donnee_livree! {
    /// UNE PHRASE QUE LE CONTRAT IMPRIME POUR RENVOYER A LA LOI, et les articles qu'elle resume.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct PhraseDeRenvoi {
        pub texte: String,
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
    }
}

socle::donnee_livree! {
    /// UNE MENTION QUE LA LOI EXIGE DU CONTRAT ECRIT (`mentions` de `contrats-base.json`), dite en mots, et l'article qui l'exige.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct MentionDeLaLoi {
        pub texte: String,
        pub source: crate::source::Fondement,
    }
}

crate::cle_opaque! {
    /// LE NOM D'UNE MENTION QUE LA LOI EXIGE (`mentions` de `contrats-base.json`).
    pub struct NomDeMention, "Une mention du contrat";
}

socle::donnee_livree! {
    /// LE MARQUEUR PAR LEQUEL LE CONTRAT D'UNE NATURE PORTE UNE MENTION, et si elle n'est due que dite.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct MentionDuContrat {
        marqueur: crate::marqueurs::Marqueur,
        mention: NomDeMention,
        si_dite: Option<bool>,
    }
}

/// UNE MENTION QUE LE CONTRAT D'UNE NATURE DOIT PORTER (`Nature::mentions_obligatoires`).
#[derive(Debug, Clone, PartialEq)]
pub struct MentionExigee {
    pub marqueur: crate::marqueurs::Marqueur,
    pub mention: MentionDeLaLoi,
    /// Elle n'est due que si la saisie la dit (la personne remplacee).
    pub si_dite: bool,
}

socle::donnee_livree! {
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Dpae {
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
        type_contrat: TypeContratDpaeEcrit,
        date_fin: DateFinDpae,
    }
}

crate::codes_fermes! {
    /// LE TYPE DE CONTRAT DE LA DPAE (C_TYPE_CONTRAT, position 865) : « Code type de contrat (1, 2, 3) pour CDD, CDI,
    /// CTT » (Format 120 v5.3, `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 454-460 ; l. 76). Que portent
    /// la DPAE d'une nature (`contrats-base.json`, `dpae.type_contrat`) et une DPAE relue.
    TypeContratDpae, "Type de contrat de la DPAE (C_TYPE_CONTRAT)", texte "Format 120 v5.3, C_TYPE_CONTRAT" {
        Cdd = "1",
        Cdi = "2",
        Ctt = "3",
    }
}

impl TypeContratDpae {
    /// Son libelle (Format 120 v5.3, l. 459 : « CDD, CDI, CTT »).
    pub fn libelle(self) -> &'static str {
        match self {
            TypeContratDpae::Cdd => "CDD",
            TypeContratDpae::Cdi => "CDI",
            TypeContratDpae::Ctt => "CTT",
        }
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TypeContratDpaeEcrit {
        valeur: TypeContratDpae,
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: String,
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct DateFinDpae {
        obligatoire: bool,
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: String,
    }
}

socle::donnee_livree! {
    /// Le bloc S21.G00.62.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct FinDeContrat {
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: String,
        /// Le motif quand le contrat va a son terme (`None` pour un CDI : il se saisit).
        motif_par_defaut: Option<MotifParDefaut>,
        motifs: Vec<RuptureOfferte>,
        signalement_fctu: SignalementFctu,
        circuit_derogatoire: Option<CircuitDerogatoire>,
        /// Ce qui dit les motifs que la nature admet.
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct MotifParDefaut {
        valeur: MotifDeRupture,
        #[serde(rename = "quoi")]
        _quoi: String,
    }
}

socle::donnee_livree! {
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SignalementFctu {
        valeur: bool,
        #[serde(rename = "note")]
        _note: String,
    }
}

socle::donnee_livree! {
    /// La modalite de declaration de la fin d'un contrat d'usage (S21.G00.62.017).
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct CircuitDerogatoire {
        rubrique: RubriqueDeLaNorme,
        motifs: Vec<MotifDeRupture>,
        applique: ModaliteDeDeclarationDeFin,
        non_applique: ModaliteDeDeclarationDeFin,
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
        #[serde(rename = "note")]
        _note: String,
    }
}

socle::donnee_livree! {
    /// Les blocs S21.G00.51 d'une paie.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Remunerations {
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: Option<String>,
        types: Vec<RemunerationDeChaquePaie>,
        /// Les quatre blocs 51 valent-ils tous le brut ? (vrai sur un CDDU)
        toutes_au_brut: bool,
    }
}

/// UN TYPE DE REMUNERATION QU'UNE NATURE DECLARE A CHAQUE PAIE (S21.G00.51.011), ferme aux types que le moteur calcule
/// (cahier technique § 2.1.3.3 : 001, 002, 003, 010) : `contrats-base.json` qui en nommerait un autre ne se lit pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum RemunerationDeChaquePaie {
    #[serde(rename = "001")]
    Brute,
    #[serde(rename = "002")]
    AssietteChomage,
    #[serde(rename = "003")]
    SalaireRetabli,
    #[serde(rename = "010")]
    SalaireDeBase,
}

impl RemunerationDeChaquePaie {
    /// Son type dans la liste de la norme.
    pub fn type_de_remuneration(self) -> TypeDeRemuneration {
        match self {
            RemunerationDeChaquePaie::Brute => TypeDeRemuneration::Brute,
            RemunerationDeChaquePaie::AssietteChomage => TypeDeRemuneration::AssietteChomage,
            RemunerationDeChaquePaie::SalaireRetabli => TypeDeRemuneration::SalaireRetabli,
            RemunerationDeChaquePaie::SalaireDeBase => TypeDeRemuneration::SalaireDeBase,
        }
    }
}

codes_fermes! {
    /// UN TYPE DE REMUNERATION (S21.G00.51.011), la liste entiere de la norme (les valeurs de `formats-dsn-base.json` et
    /// de `formats-dsn-p27v01-base.json`). Ceux qu'une nature declare a chaque paie, `contrats-base.json` le dit
    /// (`Nature::types_remuneration`, `RemunerationDeChaquePaie`) ; les heures en plus (017) et
    /// l'absence (028, 029), `dsn::remunerations`.
    TypeDeRemuneration, "Type de rémunération", "S21.G00.51.011" {
        /// 001 - Rémunération brute non plafonnée.
        Brute = "001",
        /// 002 - Salaire brut servant aux calculs des droits de l'Assurance chômage.
        AssietteChomage = "002",
        /// 003 - Salaire rétabli - reconstitué.
        SalaireRetabli = "003",
        /// 010 - Salaire de base.
        SalaireDeBase = "010",
        HeuresDEquivalence = "012",
        HeuresDHabillage = "013",
        AideADomicileFp = "016",
        /// 017 - Heures supplémentaires ou complémentaires aléatoires.
        HeuresAleatoires = "017",
        HeuresStructurelles = "018",
        ActivitePartielle = "019",
        AideADomicileDePublicsFragiles = "020",
        TauxDeLaSituationAdministrativeFp = "021",
        ComplementDeTraitementIndiciaireFp = "022",
        RttMonetises = "023",
        ChomageIntemperies = "025",
        /// 028 - Rémunération perçue hors éléments non affectés par l'absence.
        PercueHorsEna = "028",
        /// 029 - Rémunération habituelle mois complet hors éléments non affectés par l'absence.
        HabituelleHorsEna = "029",
        NouveauTypeA = "030",
        NouveauTypeD = "031",
        NouveauTypeE = "032",
        NouveauTypeB = "034",
        NouveauTypeC = "035",
        HeuresAleatoiresHorsReduction = "036" depuis P27V01,
    }
}

socle::donnee_livree! {
    /// Les blocs S21.G00.53 sous la remuneration de type 002.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Activites {
        #[serde(rename = "quoi")]
        _quoi: String,
        unites: Vec<UniteDActivite>,
        absences: Option<UniteDAbsence>,
    }
}

/// Ce qu'une unite d'activite (S21.G00.53) compte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mesure {
    Jours,
    Cachets,
    Heures,
}

socle::donnee_livree! {
    /// UNE UNITE D'ACTIVITE (S21.G00.53.003), le type d'activite (53.001) et ce qu'elle mesure.
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct UniteDActivite {
        pub code: UniteDeMesure,
        pub quoi: String,
        pub mesure: Mesure,
        #[serde(rename = "type")]
        pub type_activite: TypeDActivite,
        /// Elle ne s'ecrit pas quand elle vaut zero.
        #[serde(skip_serializing_if = "Option::is_none")]
        pub si_non_nul: Option<bool>,
        /// Elle ne s'ecrit que pour un contrat declare a la caisse des Conges Spectacles (`caisse_conges::affilie`).
        #[serde(skip_serializing_if = "Option::is_none")]
        pub si_caisse_conges: Option<bool>,
    }
}

socle::donnee_livree! {
    /// L'unite des absences (S21.G00.53, type 02).
    #[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
    #[serde(deny_unknown_fields)]
    pub struct UniteDAbsence {
        pub code: UniteDeMesure,
        #[serde(rename = "type")]
        pub type_activite: TypeDActivite,
        pub quoi: String,
    }
}

/// LA CLE DE LA PIECE D'UN PERMANENT (`fiche::PieceFermee`) : seule une nature payee au mois la donne
/// (`Nature::au_mois`). Les cases d'un salarie au mois ne se lisent qu'avec elle ; un calcul qui n'a pas en main la nature
/// d'un engagement au mois ne les lit pas, et la fiche ne les montre qu'a qui peut en avoir un
/// (`routes::fiches::montres`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuMois(());

impl Proprietes {
    /// Paye au mois : un permanent.
    pub fn mensuelle(&self) -> bool {
        self.paie == Paie::Mensuelle
    }

    /// La cle de la piece d'un permanent, si la nature est payee au mois.
    pub fn au_mois(&self) -> Option<AuMois> {
        self.mensuelle().then_some(AuMois(()))
    }

    pub fn permanent(&self) -> bool {
        self.mensuelle()
    }

    /// La section `par_nature` du bareme a appliquer par-dessus le statut, ou `None` : le corps du bareme.
    pub fn bareme(&self) -> Option<Paie> {
        self.bareme.section
    }

    /// La section des organismes et des contributions de la nature (`organismes-base.json`, `par_nature`), que
    /// `contrats-base.json` dit pour chacune.
    pub fn section_des_organismes(&self) -> Paie {
        self.bareme.organismes
    }

    /// S21.G00.40.011.
    pub fn unite_quotite(&self) -> UniteDeQuotite {
        self.unite_quotite.valeur
    }

    /// LES HEURES PAR MOIS DU CONTRAT SIGNE de cette nature (S21.G00.40.013), que dit la case « Heures par mois » de
    /// l'engagement (`dites`) : la seule lecture de cette case, pour la DSN, les conges et le palier d'un minimum. La duree
    /// du travail se lit sur le contrat (celui d'un temps partiel « mentionne [...] la durée hebdomadaire ou mensuelle
    /// prévue », C. trav. L. 3123-6, `atelier/reference/sources/code-du-travail/articles-20261202.md`) : aucun texte ne
    /// dit qu'un contrat qui ne la dit pas est a la duree legale (L. 3121-27 fixe la duree du temps complet, pas celle d'un
    /// contrat muet). Vide, ou nulle, la case se demande (`Classe::CaseExigee`, a la cle `quotite_contrat`).
    pub fn heures_par_mois_du_contrat(&self, dites: Option<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>>) -> R<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>> {
        let demander = |phrase: String| socle::echec::cle(phrase, "quotite_contrat").reclasser(socle::echec::Classe::CaseExigee);
        match dites {
            Some(h) if !h.est_nul() => Ok(h),
            Some(_) => Err(demander(format!(
                "{} : ses heures par mois sont nulles : la case « Heures par mois » dit la durée du contrat signé.",
                self.libelle
            ))),
            None => Err(demander(format!(
                "{} : combien d'heures par mois ? La durée du travail se lit sur le contrat signé (151,67 h pour un temps \
                 plein à 35 h) et la DSN la déclare. À taper dans la case « Heures par mois » de l'engagement.",
                self.libelle
            ))),
        }
    }
}

/// LES HEURES DU CONTRAT, SUR UNE PIECE : la quotite d'une DSN (S21.G00.40.012, .013), la notre comme celle d'un ancien
/// logiciel, et les heures qu'un bulletin importe imprime ; ni l'une ni l'autre ne dit de quoi elles sont le compte.
pub fn heures_d_une_piece(dites: socle::grandeurs::Heures) -> R<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>> {
    let un = socle::grandeurs::NonNul::<socle::grandeurs::NombreDeMois>::une();
    Ok(crate::regles::regles()?.en_attente.piece_reprise.heures_du_contrat.fait(|c| match c {
        socle::valeur_de_texte::HeuresDUnePiece::ParMois => dites.par(un),
    }))
}

/// LES HEURES PAR SEMAINE D'UNE DUREE DE `par_mois` HEURES PAR MOIS, au centieme (151,67 h font
/// 35,00 h). Leur rapport (`regles::Mensualisation`) est celui que C. trav. L. 3242-1 pose pour la
/// duree legale, et le BOSS le prend pour toute duree (allegements generaux : « 4 x 52/12 = 17,33 heures »). La seule
/// conversion du mois a la semaine : les heures d'un jour travaille (`crate::conges::heures_par_jour`) et les heures par
/// semaine qu'un palier de minimum compte (`crate::minima::HeuresDuContrat`) la lisent.
pub fn heures_par_semaine(par_mois: socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>) -> R<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::Semaines>> {
    let par_semaine = par_mois.sur(crate::regles::regles()?.mensualisation.semaines_par_mois.par());
    Ok(par_semaine.ok_or_else(|| socle::fichiers::absent("semaines_par_mois"))?.au_centieme())
}

impl Nature {
    /// L'UNITE DE LA QUOTITE D'UN CONTRAT DE CETTE NATURE, la seule source de cette unite (40.011, `unite_quotite`) :
    /// `jours` d'une nature qui la compte en journees, `heures` sinon, chacun avec le plafond de 40.012 et 40.013 dans
    /// cette unite (CCH-12 du bloc 40, 31.00 en journee ; CCH-13, 250.00 en heure).
    pub fn selon_l_unite<T>(
        &self,
        jours: impl FnOnce(PlafondDeLaQuotite<socle::grandeurs::Jours>) -> T,
        heures: impl FnOnce(PlafondDeLaQuotite<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>>) -> T,
    ) -> T {
        match self.plafond_de_la_quotite {
            QuotiteDuContrat::Jours(plafond) => jours(PlafondDeLaQuotite(plafond)),
            QuotiteDuContrat::Heures(plafond) => heures(PlafondDeLaQuotite(plafond)),
        }
    }

    /// La quotite de reference d'un contrat au mois (la duree legale, L. 3121-27), ou `None` : la nature n'en a pas.
    pub fn quotite_reference_defaut(&self) -> Option<socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>> {
        self.quotite_de_reference
    }

    /// Le modele livre du contrat ecrit de cette nature, ou `None` : elle n'en a pas.
    pub fn modele_contrat(&self) -> Option<NomDeFichier> {
        self.contrat_ecrit.as_ref().map(|c| c.modele.clone())
    }

    /// Le nom de son contrat ecrit, tel qu'une phrase le dit (« contrat de travail à durée déterminée »).
    pub fn nom_du_contrat(&self) -> String {
        match &self.contrat_ecrit {
            Some(c) => c.nom.clone(),
            None => "contrat de travail".into(),
        }
    }

    /// Le modele livre de l'avenant de son contrat ecrit.
    pub fn modele_avenant(&self) -> Option<NomDeFichier> {
        self.contrat_ecrit.as_ref().map(|c| c.avenant.clone())
    }

    /// Les phrases de renvoi de son contrat ecrit.
    pub fn phrases(&self) -> Option<&Phrases> {
        self.contrat_ecrit.as_ref().map(|c| &c.phrases)
    }

    /// Les mentions obligatoires de son contrat ecrit, dans l'ordre de `contrats-base.json`.
    pub fn mentions_obligatoires(&self) -> Option<&[MentionExigee]> {
        self.mentions.as_deref()
    }

    /// CE QU'UNE DSN DECLARE D'UN CONTRAT DESIGNE-T-IL CETTE NATURE ? Sa nature du contrat (S21.G00.40.007, `code`, tel
    /// qu'elle l'ecrit) est la sienne, et son motif de recours (.021, `motif`) aussi : celui que la nature fixe (le CDDU :
    /// « 05 - Contrat d'usage », « C'est CE code qui fait d'un CDD un CDDU », `contrats-base.json`), ou l'un de ceux
    /// qu'elle propose (le CDD : le 05 n'y est pas). Une nature qui n'ecrit pas de motif (le CDI) se juge sur son code
    /// seul, et le dispositif que la DSN en dit la confirme (`du_dispositif`). Le motif « qualifie » le contrat a duree determinee (`bloc-S21.G00.40.txt`, S21.G00.40.021 : « Motif pour
    /// lequel a ete conclu le Contrat a duree determinee ») : sans lui, un code 02 ne designe ni le CDD ni le CDDU.
    pub fn declaree_par(&self, code: &str, motif: Option<MotifDeRecours>, dispositif: Option<DispositifDePolitiquePublique>) -> bool {
        let meme_code = self.code(NatureDuContratDsn::RUBRIQUE).as_deref() == Some(code);
        let meme_motif = match (self.motif_recours_fixe(), self.motifs_recours()) {
            (Some(fixe), _) => motif == Some(fixe),
            (None, Some(offerts)) => motif.is_some_and(|m| offerts.iter().any(|o| o.code == m)),
            (None, None) => true,
        };
        // Le motif n'est exige que sous le dispositif 99 (SIG-11 de S21.G00.40.021) : une alternance se dit par le sien.
        let meme_motif = meme_motif || motif.is_none() && dispositif.is_some_and(|d| de_l_alternance(d) == Some(self.cle));
        meme_code && meme_motif && self.du_dispositif(dispositif)
    }

    /// Le dispositif de politique publique d'une DSN (S21.G00.40.008) laisse-t-il cette nature possible ? Celui d'une
    /// alternance designe la nature du contrat a duree determinee (`de_l_alternance`), et aucun autre ne designe une
    /// alternance. Un CDI garde sa nature sous tous : il commence par l'alternance (C. trav. L. 6222-7, L. 6325-11).
    pub fn du_dispositif(&self, dispositif: Option<DispositifDePolitiquePublique>) -> bool {
        let Some(d) = dispositif else { return true };
        self.duree_indeterminee
            || match de_l_alternance(d) {
                Some(n) => self.cle == n,
                None => !matches!(self.cle, NatureDeContrat::Apprentissage | NatureDeContrat::Professionnalisation),
            }
    }

    /// Le motif de recours `code` appelle-t-il le nom et la qualification de la personne remplacee ? (L1242-12, 1° :
    /// le CDD conclu au titre du 1° de L1242-2.)
    pub fn motif_de_remplacement(&self, code: MotifDeRecours) -> bool {
        self.motifs_recours().into_iter().flatten().any(|m| m.code == code && m.personne_remplacee == Some(true))
    }

    /// Le libelle du motif de recours `code`, tel que `contrats-base.json` le dit.
    pub fn libelle_motif_recours(&self, code: MotifDeRecours) -> Option<String> {
        self.motifs_recours().into_iter().flatten().find(|m| m.code == code).map(|m| m.libelle.clone())
    }

    /// La valeur fixe d'une rubrique pour cette nature, ou `None` (absente comme interdite : `interdit` les distingue).
    /// La modalite du temps de travail et le motif de recours fixes se lisent dans leur `enum` (`modalite_fixee`,
    /// `motif_recours_fixe`).
    pub fn code(&self, rubrique: RubriqueDeLaNorme) -> Option<String> {
        self.codes.autres.get(&rubrique).map(|c| c.valeur.0.clone())
    }

    /// La nature du contrat que la DSN declare (S21.G00.40.007), lue dans sa liste ; `None` : la nature ne la dit pas.
    /// Un code hors de la liste refuse en le nommant.
    pub fn nature_dsn(&self) -> R<Option<NatureDuContratDsn>> {
        self.code_de_la_liste(NatureDuContratDsn::du_code, NatureDuContratDsn::RUBRIQUE)
    }

    /// Le dispositif de politique publique que la DSN declare (S21.G00.40.008), lu dans sa liste ; `None` : la nature ne
    /// le dit pas. Un code hors de la liste refuse en le nommant.
    pub fn dispositif(&self) -> R<Option<DispositifDePolitiquePublique>> {
        self.code_de_la_liste(DispositifDePolitiquePublique::du_code, DispositifDePolitiquePublique::RUBRIQUE)
    }

    /// La valeur fixe de la rubrique `rubrique`, lue dans sa liste par `du_code`.
    fn code_de_la_liste<T>(&self, du_code: fn(&str) -> Option<T>, rubrique: RubriqueDeLaNorme) -> R<Option<T>> {
        match self.code(rubrique) {
            Some(c) => du_code(&c).map(Some).ok_or_else(|| {
                socle::echec::a_la_cle(ILLISIBLE, &format!("codes.{}", rubrique), format!("{} n'est pas un code de la liste de la norme", repr(&c)))
            }),
            None => Ok(None),
        }
    }

    /// La modalite du temps de travail (S21.G00.40.014) que la nature fixe (le CDDU : 99), ou `None` : elle se dit sur
    /// l'engagement.
    pub fn modalite_fixee(&self) -> Option<ModaliteDuTempsDeTravail> {
        self.codes.modalite
    }

    /// Le motif de recours (S21.G00.40.021) que la nature fixe (le CDDU : 05, contrat d'usage), ou `None`.
    pub fn motif_recours_fixe(&self) -> Option<MotifDeRecours> {
        self.codes.motif_recours
    }

    /// Le controle qui refuse cette rubrique pour cette nature, ou `None`.
    pub fn interdit(&self, rubrique: RubriqueDeLaNorme) -> Option<String> {
        self.interdits.get(&rubrique).cloned()
    }

    /// Cette nature ecrit-elle cette rubrique ? (valeur fixe ou champ)
    pub fn ecrit(&self, rubrique: RubriqueDeLaNorme) -> bool {
        let liste = (rubrique == ModaliteDuTempsDeTravail::RUBRIQUE && self.codes.modalite.is_some())
            || (rubrique == MotifDeRecours::RUBRIQUE && self.codes.motif_recours.is_some());
        liste || self.codes.autres.contains_key(&rubrique) || self.champs.contains_key(&rubrique)
    }

    /// Le motif de rupture quand le contrat va a son terme (`None` pour un CDI).
    pub fn motif_rupture_par_defaut(&self) -> Option<MotifDeRupture> {
        self.fin_de_contrat.motif_par_defaut.as_ref().map(|m| m.valeur)
    }

    /// LE CONTRAT ROMPU POUR `motif` L'EST-IL AVANT SON TERME : pour un autre motif que celui d'une fin a son terme. Sa fin dit
    /// alors le jour de la rupture, plus sa duree prevue.
    pub fn rompu_avant_terme(&self, motif: Option<MotifDeRupture>) -> bool {
        motif.is_some_and(|m| Some(m) != self.motif_rupture_par_defaut())
    }

    /// Les motifs de rupture que la nature admet ; `en_apprentissage` : le contrat est rompu pendant l'apprentissage par lequel
    /// il commence.
    pub fn motifs_rupture(&self, en_apprentissage: bool) -> Vec<&RuptureOfferte> {
        self.fin_de_contrat.motifs.iter().filter(|m| en_apprentissage || m.en_apprentissage != Some(true)).collect()
    }

    /// Ce motif rompt-il l'apprentissage par lequel commence un contrat de cette nature ?
    pub fn rompt_l_apprentissage(&self, motif: MotifDeRupture) -> bool {
        self.fin_de_contrat.motifs.iter().any(|m| m.code == motif && m.en_apprentissage == Some(true))
    }

    /// Cette nature declare-t-elle un motif de rupture ?
    pub fn se_rompt(&self) -> bool {
        !self.fin_de_contrat.motifs.is_empty()
    }

    /// Le refus d'un motif de rupture (`S21.G00.62.002`) que cette nature ne declare pas, ou `None`. Les `motifs` de
    /// `contrats-base.json` sont ceux que la CCH-11 de la rubrique autorise pour la nature (cahier technique DSN
    /// 2026.1, p. 270-273, `norme-dsn/texte/bloc-S21.G00.62.txt`) : un motif hors de la liste serait rejete (091 et 092,
    /// l'inaptitude, ne valent que pour les natures 01, 07, 08, 09, 50, 53, 54, 82, 91 ; un CDD rompu pour inaptitude
    /// est en 033). Le CDDU, de nature 02, a la liste du CDD. Une nature sans liste n'est pas controlee.
    pub fn motif_rupture_refuse(&self, motif: MotifDeRupture, en_apprentissage: bool, numero: impl std::fmt::Display) -> R<Option<socle::echec::Echec>> {
        let motifs = self.motifs_rupture(en_apprentissage);
        if motifs.is_empty() || motifs.iter().any(|m| m.code == motif) {
            return Ok(None);
        }
        let connus: Vec<String> = motifs.iter().map(|m| format!("{} ({})", m.code, m.libelle)).collect();
        let refus = socle::refus!(
            "Contrat {} ({}) : la DSN n'admet pas le motif de rupture {} pour ce contrat. Elle admet : {}.",
            numero,
            self.libelle,
            motif,
            connus.join(", ")
        );
        Ok(Some(refus.selon(&crate::avis::textes()?.motif_selon_le_contrat)))
    }

    /// Les motifs de recours (S21.G00.40.021) que cette nature accepte.
    pub fn motifs_recours(&self) -> Option<&[RecoursOffert]> {
        self.champs.get(&MotifDeRecours::RUBRIQUE).and_then(|c| c.valeurs.as_deref())
    }

    /// Le refus d'un motif de recours saisi (`S21.G00.40.021`) que cette nature n'accepte pas, ou `None` : la nature en
    /// propose une partie (`valeurs` de `contrats-base.json`). Une nature sans liste (le CDDU, qui fixe le sien ; le CDI)
    /// n'est pas controlee.
    pub fn motif_recours_refuse(&self, motif: MotifDeRecours, qui: &str) -> R<Option<socle::echec::Echec>> {
        let motifs = match self.motifs_recours() {
            Some(m) if !m.is_empty() && !m.iter().any(|m| m.code == motif) => m,
            _ => return Ok(None),
        };
        let connus: Vec<String> = motifs.iter().map(|m| format!("{} ({})", m.code, m.libelle)).collect();
        let refus = socle::refus!("« {} » n'est pas un motif de recours d'un {} ({}). Choisissez l'un de : {}.", motif, self.libelle, qui, connus.join(", "));
        Ok(Some(refus.selon(&crate::avis::textes()?.motif_d_un_cdd)))
    }

    pub fn motif_recours_exige(&self) -> bool {
        self.champs.get(&MotifDeRecours::RUBRIQUE).is_some_and(|c| c.obligatoire == Some(true))
    }

    /// La fin de ce contrat, pour ce motif de rupture (S21.G00.62.002 ; `None` : le defaut de la nature), part-elle par
    /// le circuit derogatoire ? Pour un CDDU, le seul 031 (CCH-12 de S21.G00.62.017, fiche 2062), et seulement s'il est
    /// infra DSN mensuelle (`ConnuDeLaDsn::ouvre_le_circuit`) : deja declare, il suit le droit commun.
    pub fn circuit_derogatoire_pour(&self, motif: Option<MotifDeRupture>, connu: ConnuDeLaDsn) -> bool {
        connu.ouvre_le_circuit() && self.circuit_ouvert_au_motif(motif)
    }

    /// Le motif de rupture (`None` : le defaut de la nature) est-il de ceux que le circuit derogatoire de cette nature
    /// accepte (le 031 d'un CDDU, `contrats-base.json`, `circuit_derogatoire.motifs`) ? Le motif seul : ce que la DSN sait
    /// du contrat n'y entre pas (`circuit_derogatoire_pour`).
    pub fn circuit_ouvert_au_motif(&self, motif: Option<MotifDeRupture>) -> bool {
        self.fin_de_contrat.circuit_derogatoire.as_ref().is_some_and(|c| motif.or_else(|| self.motif_rupture_par_defaut()).is_some_and(|m| c.motifs.contains(&m)))
    }

    /// LE CONTRAT D'USAGE DEJA DECLARE ARRIVE A SON TERME : son motif est celui du circuit derogatoire, mais une DSN d'un
    /// mois precedent l'a porte (`ConnuDeLaDsn::DejaDeclare`) : sa fin ecrit 62.017 = 02 et se signale (62.017 ;
    /// § 2.5.3 ; fiche 2062 : « la dérogation n'est applicable en DSN que pour les contrats CDDU infra-DSN »).
    pub fn a_son_terme_hors_du_circuit(&self, motif: Option<MotifDeRupture>, connu: ConnuDeLaDsn) -> bool {
        connu == ConnuDeLaDsn::DejaDeclare && self.circuit_ouvert_au_motif(motif)
    }

    /// LA REGLE, ET SON SEUL ENDROIT : la fin de ce contrat, pour ce motif de rupture (`None` : le defaut de la
    /// nature), se declare-t-elle par un signalement de fin de contrat (nature 07) ? Toute fin de contrat donne lieu a
    /// l'attestation employeur (R. 1234-9), par le FCTU en DSN (fiche net-entreprises 119) ; le CDDU n'en est dispense
    /// que par le circuit derogatoire, pour le 031 d'un contrat infra DSN mensuelle : « Tous les autres motifs de
    /// rupture doivent etre declares par l'emission d'un signalement FCTU », « la derogation n'est applicable en DSN que
    /// pour les contrats CDDU infra-DSN » (fiche 2062, `atelier/reference/sources/net-entreprises-base-connaissances/
    /// net-entreprises-fiche2062-derogations-fin-de-contrat-fctu-20250905.txt`, l. 12-13). Les listes des fins a
    /// signaler (ligne de commande, page, rappels), le FCTU et l'ecran de saisie la lisent ici.
    pub fn signalement_fctu(&self, motif: Option<MotifDeRupture>, connu: ConnuDeLaDsn) -> bool {
        self.fin_de_contrat.signalement_fctu.valeur && !self.circuit_derogatoire_pour(motif, connu)
    }

    /// Les rubriques du bloc 62 que la nature fixe, pour ce motif de rupture : rubrique -> valeur. La modalite de
    /// declaration de la fin d'un contrat d'usage (S21.G00.62.017) suit le circuit : « 01 » au circuit derogatoire,
    /// « 02 » hors de lui (CCH-11 et CCH-12, cahier technique DSN 2026.1 p. 277, `atelier/reference/norme-dsn/texte/
    /// bloc-S21.G00.62.txt`) -- un contrat deja declare ecrit 02 (`circuit_derogatoire_pour`).
    pub fn codes_fin(&self, motif: Option<MotifDeRupture>, connu: ConnuDeLaDsn) -> BTreeMap<RubriqueDeLaNorme, ModaliteDeDeclarationDeFin> {
        let mut out = BTreeMap::new();
        if let Some(c) = &self.fin_de_contrat.circuit_derogatoire {
            let valeur = if self.circuit_derogatoire_pour(motif, connu) { c.applique } else { c.non_applique };
            out.insert(c.rubrique, valeur);
        }
        out
    }

    /// EST-CE UN STAGE (`crate::stage`) : sa gratification remplace le salaire, et rien de ce qui vient d'un contrat de
    /// travail (conges, maintien, effectif, chomage, retraite complementaire) ne s'y applique ?
    pub fn stage(&self) -> bool {
        self.cle == NatureDeContrat::Stage
    }

    /// C_TYPE_CONTRAT du Format 120 : 1 CDD, 2 CDI, 3 CTT ; `None` : ce contrat n'a pas de DPAE.
    pub fn type_contrat_dpae(&self) -> Option<TypeContratDpae> {
        self.dpae.as_ref().map(|d| d.type_contrat.valeur)
    }

    /// Ce contrat n'a-t-il pas de DPAE (un stage : elle declare l'embauche d'un salarie, C. trav. L. 1221-10) ?
    pub fn sans_dpae(&self) -> bool {
        self.dpae.is_none()
    }

    /// La DPAE de ce contrat porte-t-elle une date de fin ?
    pub fn date_fin_dpae(&self) -> bool {
        self.dpae.as_ref().is_some_and(|d| d.date_fin.obligatoire)
    }

    pub fn types_remuneration(&self) -> &[RemunerationDeChaquePaie] {
        &self.remunerations.types
    }

    /// Les quatre blocs 51 valent-ils tous le brut ? (vrai sur un CDDU)
    pub fn remunerations_au_brut(&self) -> bool {
        self.remunerations.toutes_au_brut
    }

    pub fn unites_activite(&self) -> &[UniteDActivite] {
        &self.activites.unites
    }

    pub fn unite_absence(&self) -> Option<&UniteDAbsence> {
        self.activites.absences.as_ref()
    }
}

// ------------------------------------ l'abattement << contrats courts >> du PAS

use socle::date::{Jour, PeriodeOuverte};

/// L'abattement contrats courts s'applique-t-il a ce versement ? `contrat` est la periode du CONTRAT SIGNE (sans fin :
/// terme imprecis), `le` le dernier jour que le versement paie. « Le décompte du délai de deux mois est effectué de date à
/// date » (BOI-IR-PAS-20-20-30-10, § 250).
pub fn contrat_court(nat: &Nature, contrat: &PeriodeOuverte, le: Jour) -> R<bool> {
    if nat.duree_indeterminee {
        return Ok(false);
    }
    let duree = crate::regles::regles()?.contrat_court.duree;
    let debut = contrat.debut();
    let du_contrat = match contrat.fin() {
        Some(fin) => duree.retient_du_au(&debut, &fin)?,
        None => true,
    };
    Ok(du_contrat && duree.retient_du_au(&debut, &le)?)
}

// ------------------------------------------------------------------- lecture

socle::donnee_livree! {
    /// LE FICHIER `contrats-base.json`, tel qu'il se lit.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fichier {
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "note")]
        _note: String,
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
        categories_d_emploi: CategoriesDEmploi,
        plafonds_de_la_quotite: Vec<PlafondDUneUnite>,
        mentions: BTreeMap<NomDeMention, MentionDeLaLoi>,
        /// Dans l'ordre du fichier.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        natures: Vec<(NatureDeContrat, Proprietes)>,
    }
}

socle::donnee_livree! {
    /// `categories_d_emploi` de `contrats-base.json`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct CategoriesDEmploi {
        #[serde(rename = "quoi")]
        _quoi: String,
        #[serde(rename = "source")]
        _source: crate::source::Fondement,
        /// Le libelle de la norme, par classement conventionnel (S21.G00.40.002).
        par_classement: BTreeMap<crate::fiche::StatutConventionnel, String>,
        artiste_non_cadre: ArtisteNonCadre,
    }
}

socle::donnee_livree! {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ArtisteNonCadre {
        libelle: String,
        #[serde(rename = "note")]
        _note: String,
    }
}

/// Les natures de contrat, construites : dans l'ordre du fichier, chacune a sa place dans `NatureDeContrat::TOUTES`, les
/// categories d'emploi.
struct Contrats {
    natures: Arc<Vec<Arc<Nature>>>,
    par_nature: [Arc<Nature>; 6],
    categories: CategoriesDEmploi,
}

const ILLISIBLE: &str = socle::du_logiciel!("Les natures de contrat livrées avec le logiciel ne se lisent pas.");

/// LA SEULE LECTURE DE `contrats-base.json` : sa forme (une cle qui n'est pas une `NatureDeContrat` refuse), puis ce
/// qu'elle ne dit pas seule : chaque nature du logiciel y est (son type de contrat de la DPAE se lit par sa forme,
/// `TypeContratDpae`).
fn lu() -> R<Arc<Contrats>> {
    static CACHE: OnceLock<Arc<Contrats>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/contrats-base.json"), ILLISIBLE, |f: Fichier| {
        let mut natures = Vec::new();
        for (cle, proprietes) in f.natures {
            let unite = proprietes.unite_quotite.valeur;
            let en_jours = QuotiteDuContrat::en_jours(Some(unite));
            let plafond_de_la_quotite = match unite {
                UniteDeQuotite::NonConcerne => QuotiteDuContrat::Heures(socle::grandeurs::Par::zero()),
                _ => match f.plafonds_de_la_quotite.iter().map(|p| p.plafond).find(|p| matches!(p, QuotiteDuContrat::Jours(_)) == en_jours) {
                    Some(p) => p,
                    None => return Err(socle::echec::a_la_cle(ILLISIBLE, "plafonds_de_la_quotite", format!("le plafond de l'unité {} n'y est pas", unite))),
                },
            };
            let quotite_de_reference = proprietes.quotite_reference.map(ReferenceDeLaQuotite::heures).transpose()?;
            let exigee = |m: &MentionDuContrat| match f.mentions.get(&m.mention) {
                Some(dite) => Ok(MentionExigee { marqueur: m.marqueur, mention: dite.clone(), si_dite: m.si_dite == Some(true) }),
                None => Err(socle::echec::a_la_cle(ILLISIBLE, "mentions", format!("la mention {} n'y est pas", m.mention.as_str()))),
            };
            let mentions = proprietes.contrat_ecrit.as_ref().map(|c| c.mentions.iter().map(exigee).collect::<R<Vec<_>>>()).transpose()?;
            natures.push(Arc::new(Nature { cle, proprietes, plafond_de_la_quotite, quotite_de_reference, mentions }));
        }
        let de = |n: NatureDeContrat| -> R<Arc<Nature>> {
            match natures.iter().find(|x| x.cle == n) {
                Some(x) => Ok(x.clone()),
                None => Err(socle::echec::a_la_cle(ILLISIBLE, "natures", format!("la nature {} n'y est pas", n))),
            }
        };
        let par_nature = [de(NatureDeContrat::TOUTES[0])?, de(NatureDeContrat::TOUTES[1])?, de(NatureDeContrat::TOUTES[2])?, de(NatureDeContrat::TOUTES[3])?, de(NatureDeContrat::TOUTES[4])?, de(NatureDeContrat::TOUTES[5])?];
        Ok(Contrats { natures: Arc::new(natures), par_nature, categories: f.categories_d_emploi })
    })
}

/// La categorie d'emploi d'un classement conventionnel (S21.G00.40.002), telle que le contrat ecrit l'imprime
/// (`categories_d_emploi` de `contrats-base.json`, libelles de la norme ; R1221-34, 3°). L'`artiste` qui n'est pas cadre
/// (03, 04) : « non-cadre », la categorie de sa convention (3090, art. 6.3 ; 1285, art. XI.2.1), pas le libelle du 05.
/// Un classement qui n'est pas cadre, d'un salarie dont le `statut` n'est pas dit, se refuse : la categorie en depend.
pub fn categorie_d_emploi(classement: crate::fiche::StatutConventionnel, statut: Option<crate::fiche::Statut>) -> R<Option<String>> {
    let c = &lu()?.categories;
    if !classement.cadre() {
        match statut {
            Some(crate::fiche::Statut::Artiste) => return Ok(Some(c.artiste_non_cadre.libelle.clone())),
            Some(crate::fiche::Statut::Technicien) => {}
            None => {
                return Err(socle::echec::cle(
                    concat!("La fiche du salarié (", crate::page!(Salaries), ") ne dit pas son statut, artiste ou technicien : la catégorie d'emploi que le contrat écrit porte en dépend. Le dire sur sa fiche."),
                    "statut",
                ))
            }
        }
    }
    Ok(c.par_classement.get(&classement).cloned())
}

/// La nature du contrat a duree determinee que le dispositif `d` (S21.G00.40.008) designe a lui seul, une alternance ;
/// `None` : il n'en designe pas.
pub fn de_l_alternance(d: DispositifDePolitiquePublique) -> Option<NatureDeContrat> {
    use DispositifDePolitiquePublique as D;
    match d {
        D::Professionnalisation => Some(NatureDeContrat::Professionnalisation),
        D::ApprentissageArtisanal | D::ApprentissageNonInscrit | D::ApprentissageSecteurPublic => Some(NatureDeContrat::Apprentissage),
        _ => None,
    }
}

/// Toutes les natures, dans l'ordre du fichier.
pub fn natures() -> R<Arc<Vec<Arc<Nature>>>> {
    Ok(lu()?.natures.clone())
}

/// LE CONTRAT D'USAGE QU'UNE DSN DECLARE : la nature, pas payee au mois, dont le motif de recours fixe (`Nature::motif_recours_fixe`, le
/// CDDU : 05) et la nature du contrat sont ceux que la DSN declare pour lui (S21.G00.40.007 `code`, .021 `motif` :
/// `Nature::declaree_par`), quand elle est la seule. Le motif seul fait le contrat d'usage (`contrats-base.json`,
/// `cddu_spectacle`, S21.G00.40.021) : la DSN le dit, rien ne se devine (regle 6). `None` : la DSN ne declare pas un
/// contrat d'usage, ou ne le dit pas assez (une nature payee au mois se dit apres l'import, `importation-nature`).
pub fn d_usage_declaree(code: Option<&str>, motif: Option<MotifDeRecours>) -> R<Option<NatureDeContrat>> {
    let Some(code) = code else { return Ok(None) };
    let toutes = natures()?;
    let designees: Vec<&Arc<Nature>> = toutes.iter().filter(|n| !n.mensuelle() && n.motif_recours_fixe().is_some() && n.declaree_par(code, motif, None)).collect();
    Ok(match designees.as_slice() {
        [n] => Some(n.cle),
        _ => None,
    })
}
