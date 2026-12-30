//! LES FICHES DE LA COMPAGNIE, DECLAREES UNE FOIS : celle d'un salarie (`config/salaries.json`) et celle de l'entreprise
//! avec ses autres etablissements (`config/entreprise.json`). La structure est la forme : chaque champ y a son type, une
//! cle qu'elle ne connait pas se refuse a la lecture (`lire_fichier`, la seule qui les lit), et
//! l'ecriture passe par elle (`socle::ecriture`). `donnees/champs-base.json` en garde la
//! presentation (libelles, aide, conditions d'affichage, ordre) : chacune de ses cles est un champ d'ici, et chaque champ
//! d'ici y a sa ligne (garde par `moteur/tests/fichiers/structure.rs`). La ligne `historique` (forme `histoire`) n'est
//! pas une donnee : la route de la fiche la compose des listes datees.
//!
//! Le fichier est date (`FicheDatee`) : chaque champ y est une liste `[{"depuis"?, "valeur", "note"?}]`
//! (`Datee`) ; la fiche a un jour (`ChampsSalarie`, `ChampsEntreprise`) en est la valeur en vigueur. Chaque case est un
//! `Option` : absente ou nulle, elle est vide (`Lue` la lit). Une valeur s'ecrit nulle quand la fiche ne disait rien
//! avant elle (`dater`).

use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use socle::date::Jour;
use socle::mois::Mois;
use socle::echec::R;
use socle::ecriture::{CaseEcrite, EcritureDeCase};
use socle::grandeurs::{Cachets, Heures, HeuresParUnite, JoursOuvrables, Montant, Taux};

use crate::contexte::{IdSalarie, IdSpectacle};
use crate::page::PageDeLaConfiguration;

// ------------------------------------------------------------------ une case

/// LA LECTURE D'UNE CASE D'UNE FICHE, un `Option` ordinaire : absente ou nulle, elle est vide. Ce qu'un acte exige
/// d'une case vide se refuse en la nommant (`exigee`, `ecrite`).
pub trait Lue<T> {
    /// La valeur dite.
    fn dite(&self) -> Option<&T>;

    fn est_dite(&self) -> bool {
        self.dite().is_some()
    }

    /// La valeur dite, que l'acte exige : sinon le refus nomme la case `case` de `fiche` comme la page la montre, et y mene
    /// (`CaseARemplir::manque`).
    #[track_caller]
    fn exigee<F: QuiSeRemplit>(&self, fiche: &F, case: F::Case) -> R<&T> {
        match self.dite() {
            Some(t) => Ok(t),
            None => Err(fiche.a_remplir(case).manque()),
        }
    }

    /// La meme case, son texte en `String` : pour une table de cases qui les ecrit toutes de meme.
    fn en_texte(&self) -> Option<String>
    where
        T: AsRef<str>,
    {
        self.dite().map(|t| t.as_ref().to_string())
    }

    /// Le texte dit, s'il n'est pas vide.
    fn remplie<'a>(&'a self) -> Option<&'a str>
    where
        T: AsRef<str> + 'a,
    {
        self.dite().map(AsRef::as_ref).filter(|t| !t.is_empty())
    }

    /// Le texte dit.
    fn portee<'a>(&'a self) -> Option<&'a str>
    where
        T: AsRef<str> + 'a,
    {
        self.dite().map(AsRef::as_ref)
    }

    /// Le texte d'une case que l'acte exige : vide, le refus la nomme et y mene (`exigee`).
    #[track_caller]
    fn ecrite<'a, F: QuiSeRemplit>(&'a self, fiche: &F, case: F::Case) -> R<&'a str>
    where
        T: AsRef<str> + 'a,
    {
        self.exigee(fiche, case).map(AsRef::as_ref)
    }

    /// Un choix dit, tel qu'il s'ecrit.
    fn code(&self) -> Option<&'static str>
    where
        T: Choix,
    {
        self.dite().map(Choix::code)
    }

    /// Cochee : `true` dit ; ni vide, ni `false`.
    fn oui(&self) -> bool
    where
        T: std::borrow::Borrow<bool>,
    {
        self.dite().is_some_and(|b| *b.borrow())
    }
}

impl<T> Lue<T> for Option<T> {
    fn dite(&self) -> Option<&T> {
        self.as_ref()
    }
}

/// Un choix (`choix!`) : sa valeur ecrite.
pub trait Choix {
    fn code(&self) -> &'static str;
}

/// LA VALEUR D'UN CHANGEMENT DE CASE (`fiche!`) : `null` vide la case ; sinon elle se lit dans le type de la case, chaque
/// texte saisi range d'abord dans la forme du type de sa case (`Declaree::rangee`). `""` n'est pas le vide et se refuse
/// (`socle::forme::Remplie`).
pub fn nulle_ou_dite<'de, D: Deserializer<'de>, T: DeserializeOwned + FormeDeCase>(d: D) -> Result<Option<T>, D::Error> {
    let case = declaree::<T>("");
    let lue = if case.range() {
        socle::forme::rangee_puis_lue::<D, T>(d, &|chemin, texte| rangee_au_chemin(&case, chemin, texte))?
    } else {
        socle::forme::Remplie::<T>::deserialize(d)?
    };
    match lue {
        socle::forme::Remplie::Nulle => Ok(None),
        socle::forme::Remplie::Vide => Err(serde::de::Error::custom(socle::forme::RIEN_D_ECRIT)),
        socle::forme::Remplie::Dite(v) => Ok(Some(v)),
    }
}

/// LES CHANGEMENTS D'UN APPEL (`changements` de la route `enregistrer-fiche`, quelle que soit la fiche), comme ceux de
/// la carte : au moins un, dans l'ordre.
#[derive(Debug, Clone, PartialEq)]
pub struct Changements<C>(pub Vec<C>);

/// La case d'un changement, lue seule : ce que nomme un changement dont la valeur est fautive.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseSeule {
    case: CaseDeFiche,
    #[serde(default, rename = "valeur", deserialize_with = "socle::forme::non_lue")]
    _valeur: socle::forme::NonLue,
}

/// UNE SAISIE QUI COLLE DEUX CASES : la case ou elle se tape, celle qui la suit, et la coupe
/// (`socle::forme::Liste::coupee`). Le NIR colle a sa cle, tel que la carte Vitale l'imprime, se coupe en ses deux cases :
/// c'est au logiciel de mettre en forme (atelier/AGENTS.md, « C'est au logiciel de mettre en forme »). Ses cases sont
/// celles du salarie : seule sa fiche les nomme.
#[derive(Debug, Clone, Copy)]
pub struct SaisieCollee {
    pub case: CaseDeFiche,
    pub suite: CaseDeFiche,
    couper: fn(&str) -> Option<(String, String)>,
}

/// Les saisies qui collent deux cases.
fn saisies_collees() -> [SaisieCollee; 1] {
    [SaisieCollee { case: CaseSalarie::Nir.into(), suite: CaseSalarie::NirCle.into(), couper: Nir::colle_a_sa_cle }]
}

/// UN CHANGEMENT D'UNE CASE D'UNE FICHE (`fiche!`) : il dit, case par case, si le type de la case se dit partie par
/// partie (`FormeDeCase::PARTIES_SEPAREES`).
pub trait ChangementDeFiche: DeserializeOwned {
    /// Le type de la case `case` (son nom ecrit) se dit partie par partie.
    fn parties_separees(case: &str) -> bool;
}

impl<C: ChangementDeFiche> Changements<C> {
    /// LES CHANGEMENTS TAPES `liste`, CHACUN LU SEUL dans le type de sa case : ceux qui se lisent, et la faute de chacun
    /// des autres, toutes ensemble (`FauteDeCase`). Un changement qui ne nomme pas une case d'une fiche refuse la charge ;
    /// une liste vide n'en lit aucun : la fiche s'enregistre telle qu'elle est (Léandre, 16/11). Une case dont le type se
    /// dit partie par partie (`FormeDeCase::PARTIES_SEPAREES`) ne dit que celles qui changent, comme la liste ne dit que
    /// les cases qui changent : elle se pose sur la case telle que la fiche `montree` la montre (une fiche s'ecrit a plat,
    /// chaque case sous son nom) ; une partie qu'elle ne nomme pas garde sa valeur, une partie `null` se vide
    /// (`socle::forme::Liste::posee_sur`). Toute autre se dit entiere. Une saisie qui colle deux cases se coupe avant
    /// d'etre lue (`SaisieCollee`) : les saisies coupees se rendent avec.
    pub fn lire<P: Serialize>(liste: &socle::forme::Liste, montree: Option<&P>) -> R<(Changements<C>, Vec<FauteDeCase>, Vec<SaisieCollee>)> {
        let mut lus = Vec::new();
        let mut fautes = Vec::new();
        let mut liste = match montree {
            Some(m) => liste.posee_sur("case", "valeur", m, C::parties_separees),
            None => liste.clone(),
        };
        let mut coupees = Vec::new();
        for s in saisies_collees() {
            if let Some(l) = liste.coupee("case", "valeur", s.case.nom(), s.suite.nom(), s.couper) {
                liste = l;
                coupees.push(s);
            }
        }
        for ((case, lu), tapee) in liste.chacun::<CaseSeule>("valeur").into_iter().zip(liste.chacun::<C>("valeur")).zip(liste.tapees("valeur")) {
            let case = case.map_err(|(_, detail)| socle::refus!("`changements` : {}", detail))?.case;
            match lu {
                Ok(ch) => lus.push(ch),
                Err((chemin, phrase)) => fautes.push(FauteDeCase { tapee, ..FauteDeCase::de(case, chemin, phrase) }),
            }
        }
        Ok((Changements(lus), fautes, coupees))
    }
}

/// UNE FAUTE D'UNE CASE SAISIE : la case, le chemin sous elle dans une structure (`[1].siret`, `email`), et la phrase de
/// ce que le type de la case refuse. La case reste vide dans la fiche typee ; la faute se dit a cote, avec toutes les
/// autres du formulaire (`declarations::champs::des_fautes`), et ne se passe pas outre.
///
/// Faute d'une case saisie : la case, le chemin sous elle dans une structure, la phrase de ce que son type refuse ; la
/// case reste vide dans la fiche typée, la faute devient une anomalie non forçable (`champs::des_fautes`), dite avec
/// toutes les autres. Une valeur saisie n'a pas d'autre forme : elle est sa case typée, ou cette faute. Celle d'une
/// pièce importée (une valeur qu'elle porte hors du type de sa case) laisse la case vide dans la fiche proposée, et se
/// redemande tant que la case reste vide ; la pièce ne se refuse pas pour elle.
#[derive(Debug, Clone, PartialEq)]
pub struct FauteDeCase {
    pub case: CaseDeFiche,
    pub chemin: Option<String>,
    pub phrase: String,
    /// CE QUE LA PERSONNE A TAPE et que le type refuse : la fiche le montre, et ouvre les parties qu'il appelle, au lieu de
    /// revenir a la valeur d'avant. Une reponse a moitie donnee (« un jour du mois », sans son numero) n'est pas perdue :
    /// elle demande la suite. `None` : la faute est celle d'une valeur que la fiche porte.
    pub tapee: Option<ValeurDeCase>,
}

impl FauteDeCase {
    /// La faute de la case `case`, au chemin `chemin` sous elle (vide : la case elle-meme).
    fn de(case: CaseDeFiche, chemin: String, phrase: String) -> FauteDeCase {
        let chemin = match chemin.as_str() {
            "" | "?" => None,
            _ => Some(chemin),
        };
        FauteDeCase { case, chemin, phrase, tapee: None }
    }
}

impl FauteDeCase {
    /// LE TEXTE `texte` QUE LE MOTEUR POSE DANS LA CASE `case` (une forme declaree fabriquee de la lisible), lu dans le type
    /// de la case comme un changement `C` : ce que le type refuse est la faute de la case.
    pub fn pose<C: DeserializeOwned>(case: CaseDeFiche, texte: &str) -> Result<C, FauteDeCase> {
        match socle::forme::un_texte_pose::<C>("case", case.nom(), "valeur", texte) {
            Ok(ch) => Ok(ch),
            Err((chemin, phrase)) => Err(FauteDeCase::de(case, chemin, phrase)),
        }
    }
}

pub use socle::ecriture::{MotEcrit, ValeurDeCase};

/// UNE NOTE D'UNE FICHE : un texte qu'elle porte et qui n'est pas une case (d'ou elle vient, le titre que l'import
/// propose a un spectacle). Seul `fiche!` en fait une, du nom qu'il declare : une note ne se nomme pas par un texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoteDeFiche(&'static str);

impl NoteDeFiche {
    /// Son nom, la cle que le fichier ecrit.
    pub fn nom(self) -> &'static str {
        self.0
    }
}

/// UNE FICHE QUE LA TABLE DES CASES JUGE (`declarations::champs`) : l'entreprise, un salarie, un spectacle, typee. Ce
/// qu'une case ecrit (`ecrite`), si elle est remplie (`dite`), et sa seule porte depuis un formulaire (`lire_cases`).
pub trait FicheSaisie: Sized + Default + Clone {
    const NOM: NomDeFiche;

    /// Ce qu'ecrit la case au bout de `chemin` sous la case `k` (une structure : les cles qui y menent).
    fn ecrite_au_chemin(&self, k: CaseDeFiche, chemin: &[&str]) -> MotEcrit;

    /// LA FICHE TAPEE `o` (un formulaire), case par case (`lire_cases` de sa forme) : la fiche typee et la faute de
    /// chaque case que son type refuse.
    fn lire_cases(o: &socle::forme::Objet) -> R<(Self, Vec<FauteDeCase>)>;

    /// La valeur de la case `k`, ecrite comme le fichier l'ecrit ; vide, aucune.
    fn valeur_ecrite(&self, k: CaseDeFiche) -> Option<ValeurDeCase>;

    /// Aucune case n'y est ecrite (ses notes ne comptent pas).
    fn est_vide(&self) -> bool;

    /// Les cases et les notes que `autre` dit remplacent les siennes.
    fn fondre(&mut self, autre: &Self);

    /// Les cases et les notes que `autre` dit et qu'elle ne dit pas.
    fn completer_de(&mut self, autre: &Self);

    /// La case `k` telle que `autre` la dit.
    fn prendre(&mut self, autre: &Self, k: CaseDeFiche);

    /// Les cases qu'elle dit, dans l'ordre de la forme.
    fn cases_dites(&self) -> Vec<CaseDeFiche>;

    /// Les notes qu'elle dit : leur nom et leur texte.
    fn notes_dites(&self) -> Vec<(NoteDeFiche, &str)>;

    /// La note `note` telle que `autre` la dit.
    fn prendre_la_note(&mut self, autre: &Self, note: NoteDeFiche);

    /// Ce qu'ecrit la case `k`.
    fn ecrite(&self, k: CaseDeFiche) -> MotEcrit {
        self.ecrite_au_chemin(k, &[])
    }

    /// LA CASE `k` EST-ELLE REMPLIE : une valeur, sauf une case a cocher non cochee ; une structure, une de ses cases
    /// remplie. Zero est une valeur.
    fn dite(&self, k: CaseDeFiche) -> bool {
        dit(&self.ecrite(k))
    }
}

/// Ce mot ecrit dit-il quelque chose (`FicheSaisie::dite`) ?
pub fn dit(m: &MotEcrit) -> bool {
    match m {
        MotEcrit::Vide | MotEcrit::StructureVide => false,
        MotEcrit::Mot(t) | MotEcrit::Nombre(t) => !t.is_empty(),
        MotEcrit::OuiNon(b) => *b,
        MotEcrit::Structure => true,
    }
}

// ------------------------------------------------------- les textes que les normes bornent

/// La borne d'un texte declare : au plus, ou exactement, sa longueur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Borne {
    AuPlus,
    Exactement,
}

impl Borne {
    fn hors(self, n: usize, longueur: usize) -> bool {
        match self {
            Borne::AuPlus => n > longueur,
            Borne::Exactement => n != longueur,
        }
    }
}

/// Le nombre de caracteres d'un texte.
fn caracteres(t: &str) -> usize {
    t.chars().count()
}

/// Le nombre de chiffres d'un texte (`socle::texte::est_chiffre`).
fn chiffres(t: &str) -> usize {
    t.chars().filter(|c| socle::texte::est_chiffre(*c)).count()
}

/// UN TEXTE DECLARE QUE LES NORMES BORNENT : il en a `LONGUEUR` (`Borne`), comptes par sa mesure, la longueur de la plus
/// courte des normes qui l'ecrivent. Hors de la borne, il se refuse a la lecture (`lire`, que la lecture du fichier
/// appelle) et a la saisie (`FormeDeCase::FAUTE`, par `declarations::champs::fautes_des_types`), en une phrase qui dit
/// quoi faire (`{texte}`, `{n}` sa mesure, `{max}` la borne) : rien ne le couperait. Un texte vide n'est pas le sien :
/// la case vide s'ecrit nulle.
macro_rules! texte_borne {
    (@ranger) => {
        None
    };
    (@ranger $ranger:path) => {
        Some($ranger)
    };
    (@commun $nom:ident, $sorte:ident, $unite:literal $(, rangee par $ranger:path)?) => {
        impl $nom {
            /// Le texte `texte`, ou ce qui le refuse ; vide, il n'est pas une valeur (la case vide s'ecrit nulle).
            pub fn lire(texte: &str) -> R<$nom> {
                if texte.is_empty() {
                    return Err(socle::refus!("Texte vide : une case vide s'écrit nulle (absente), jamais en texte vide."));
                }
                match Self::faute(texte) {
                    Some(f) => Err(socle::echec::refus(f)),
                    None => Ok($nom(texte.to_string())),
                }
            }
        }

        impl AsRef<str> for $nom {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl std::ops::Deref for $nom {
            type Target = str;
            fn deref(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $nom {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let texte = String::deserialize(d)?;
                // Une saisie se range d'abord dans la forme du type (`FormeDeCase::RANGER`), s'il en a une.
                let texte = match <$nom as FormeDeCase>::RANGER {
                    Some(ranger) => socle::forme::range_si_saisi(texte, ranger),
                    None => texte,
                };
                $nom::lire(&texte).map_err(|e| serde::de::Error::custom(e.phrase))
            }
        }

        impl FormeDeCase for $nom {
            const SORTE: SorteDeCase = SorteDeCase::$sorte;
            const FAUTE: Option<fn(&str) -> Option<String>> = Some($nom::faute);
            const LONGUEUR: Option<(usize, &'static str)> = Some(($nom::LONGUEUR, $unite));
            const RANGER: Option<fn(&str) -> String> = texte_borne!(@ranger $($ranger)?);
        }
    };
    ($(#[$m:meta])* pub struct $nom:ident : $borne:ident $max:literal $unite:literal par $mesure:ident $(rangee par $ranger:path)?, sorte $sorte:ident, $phrase:literal;) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
        #[serde(transparent)]
        pub struct $nom(String);

        impl $nom {
            pub const LONGUEUR: usize = $max;

            /// Ce qui refuse `texte`, en une phrase qui dit quoi faire ; rien pour un texte vide.
            pub fn faute(texte: &str) -> Option<String> {
                let n = $mesure(texte);
                (!texte.is_empty() && Borne::$borne.hors(n, Self::LONGUEUR)).then(|| format!($phrase, texte = texte, n = n, max = Self::LONGUEUR))
            }
        }

        texte_borne!(@commun $nom, $sorte, $unite $(, rangee par $ranger)?);
    };
}

texte_borne! {
    /// UNE LIGNE D'ADRESSE DECLAREE de l'entreprise ou d'un etablissement (la voie, puis son complement) : 32 caracteres au
    /// plus. La DPAE en ecrit deux de 32 (L_ADR_EMP_1, positions 188-219, et L_ADR_EMP_2, 220-251 :
    /// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 262-276) ; la DSN, 50 (S21.G00.06.004 et .007,
    /// S21.G00.11.003 et .006, S10.G00.01.004 et .009, X [1,50] : `atelier/reference/norme-dsn/texte/bloc-S21.G00.06.txt`,
    /// `bloc-S21.G00.11.txt`, `bloc-S10.G00.01.txt`).
    pub struct LigneAdresse : AuPlus 32 "caractères" par caracteres, sorte Officiel,
        "« {texte} » a {n} caractères : une ligne d'adresse en a {max} au plus, ce que la DPAE écrit (norme DPAE v5.3, \
zone « Adresse de l'établissement »). Passez la suite à la ligne suivante, « Complément d'adresse », ou abrégez";
}

texte_borne! {
    /// LA COMMUNE DECLAREE de l'entreprise ou d'un etablissement : 27 caracteres au plus. La DPAE en ecrit 27
    /// (L_BUR_DIST_EMP, positions 257-283 : `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 284-292) ; la DSN,
    /// 50 (S10.G00.01.006, S21.G00.06.006, S21.G00.11.005, X [1,50] : `logiciel/donnees/formats-dsn-base.json`).
    pub struct CommuneEmployeur : AuPlus 27 "caractères" par caracteres, sorte Officiel,
        "« {texte} » a {n} caractères : la commune d'un établissement en a {max} au plus, ce que la DPAE écrit (norme DPAE \
v5.3, zone « Commune de l'établissement »). Abrégez-la";
}

texte_borne! {
    /// LE CODE POSTAL de l'entreprise ou d'un etablissement : 5 caracteres. La DPAE en ecrit 5 (C_POSTAL_EMP, positions
    /// 252-256 : `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 277-283) ; la DSN aussi (S10.G00.01.005,
    /// S21.G00.06.005, S21.G00.11.004, X [5,5] : `logiciel/donnees/formats-dsn-base.json`). Saisi, il se range sans aucun
    /// blanc (« 75 011 » s'ecrit « 75011 »).
    pub struct CodePostal : Exactement 5 "chiffres" par caracteres rangee par sans_blancs, sorte Chiffres,
        "« {texte} » a {n} caractères : un code postal en a {max}, ce que la DPAE et la DSN écrivent (norme DPAE v5.3, \
zone « Code postal de l'établissement » ; DSN, S21.G00.11.004). Corrigez-le";
}

texte_borne! {
    /// LE CODE APE (NAF) de l'entreprise : 5 caracteres. La DPAE en ecrit 5 (C_NAF_NN, positions 661-665 :
    /// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 397-403) ; la DSN aussi (S21.G00.06.003, S21.G00.11.002,
    /// X [5,5] : `logiciel/donnees/formats-dsn-base.json`). Saisi, il se range comme la DPAE et la DSN l'ecrivent
    /// (`CodeNaf::rangee`) : le « 90.39G » que le site de l'Insee affiche s'ecrit « 9039G ».
    pub struct CodeNaf : Exactement 5 "caractères" par caracteres rangee par CodeNaf::rangee, sorte Texte,
        "« {texte} » a {n} caractères : un code APE en a {max}, quatre chiffres et une lettre, ce que la DPAE et \
la DSN écrivent (norme DPAE v5.3, zone « Code NAF » ; DSN, S21.G00.06.003). Corrigez-le";
}

socle::designations!(CodeNaf, CodePcsEse, StatutConventionnel, JaugeAnnexe1);

impl CodePostal {
    /// LE CODE POSTAL QU'UNE PIECE IMPORTEE IMPRIME (un bulletin, une AEM, un certificat d'un autre logiciel), ses blancs
    /// de bord retires, ou la faute qui le refuse : hors de sa forme, la case reste vide et se redemande
    /// (`Nir::d_une_piece`).
    pub fn d_une_piece(texte: &str) -> R<CodePostal> {
        CodePostal::lire(texte.trim())
    }
}

impl CodeNaf {
    /// LE CODE APE QU'UNE PIECE IMPORTEE IMPRIME, ses blancs de bord retires, et sans le point de la notation de l'INSEE
    /// (« 90.01Z », les deux chiffres de la division puis le point : `atelier/reference/sources/insee-naf-2025/`, ses
    /// classeurs et son `LISEZ-MOI.md`) : la DPAE et la DSN l'ecrivent sans lui (« 9001Z »). Hors de sa forme, la faute
    /// qui le refuse : la case reste vide et se redemande (`Nir::d_une_piece`).
    pub fn d_une_piece(texte: &str) -> R<CodeNaf> {
        CodeNaf::lire(&CodeNaf::rangee(texte))
    }

    /// Le texte saisi `texte` dans sa forme, avant d'etre lu (`FormeDeCase::RANGER`) : sans aucun blanc, sans le point
    /// de la notation de l'Insee, en capitales.
    pub fn rangee(texte: &str) -> String {
        sans_blancs(texte).replace('.', "").to_uppercase()
    }
}

texte_borne! {
    /// LE CODE PCS-ESE d'un emploi (S21.G00.40.004) : « Table PCSESE - Code profession et catégorie socioprofessionnelle
    /// PCS-ESE », « X [4,4] » (cahier technique DSN 2026.1, p. 183, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`
    /// l. 200-215). La table est celle de l'Insee (`atelier/reference/sources/insee-pcs-ese-2017-liste.xls`), non livree :
    /// la forme est celle du cahier, quatre caracteres, et rien de plus (regle 7). La fiche du salarie, la carte,
    /// l'engagement et le catalogue des metiers le portent.
    /// Saisi, il se range sans aucun blanc et en minuscules, comme la table l'ecrit (`table-PCSESE-20260924.txt` :
    /// « 465b ») : « 465B » s'ecrit « 465b ».
    pub struct CodePcsEse : Exactement 4 "caractères" par caracteres rangee par CodePcsEse::rangee, sorte Texte,
        "« {texte} » a {n} caractères : un code PCS-ESE en a {max} (465b), ce que la DSN écrit \
(S21.G00.40.004). Corrigez-le";
}

impl CodePcsEse {
    /// Le texte saisi `texte` dans sa forme, avant d'etre lu (`FormeDeCase::RANGER`).
    pub fn rangee(texte: &str) -> String {
        sans_blancs(texte).to_lowercase()
    }

    /// LE STATUT QUE LA FICHE DEPOSEE DE CE CODE FONDE (Insee, PCS-ESE 2017, `atelier/reference/sources/
    /// insee-pcs-ese-2017-fiches/`), et lui seul :
    /// - artiste : 354b « Artistes de la musique et du chant », 354c « Artistes dramatiques », 354e « Artistes de la
    ///   danse », chacun « dans le cadre d'un spectacle vivant ou audiovisuel » (`354b.txt`, `354c.txt`, `354e.txt`,
    ///   l. 34-35), et 354f « Artistes du cirque et des spectacles divers » (`354f.txt`, l. 34-35) ;
    /// - technicien : 465b « Assistants techniques de la réalisation des spectacles vivants et audiovisuels », « une
    ///   activité d'ordre technique » (`465b.txt`, l. 34-35), et 637c « Ouvriers et techniciens des spectacles vivants
    ///   et audiovisuels », à qui « il ne leur est pas reconnu une activité de création » (`637c.txt`, l. 34-36).
    ///
    /// Aucun pour tout autre code : 353b (on y range un « Producteur réalisateur », `353b.txt` l. 54) et 353c (« Cadres
    /// artistiques et technico-artistiques », le réalisateur et le régisseur général ensemble, `353c.txt` l. 51-52) ne se
    /// tranchent pas par leur code ; les autres fiches ne sont pas déposées. Le statut se dit alors sur la fiche.
    ///
    /// La fiche importee le propose, et la personne le change.
    pub fn statut_de_sa_fiche(&self) -> Option<Statut> {
        match self.0.as_str() {
            "354b" | "354c" | "354e" | "354f" => Some(Statut::Artiste),
            "465b" | "637c" => Some(Statut::Technicien),
            _ => None,
        }
    }

    /// LES COMPLEMENTS PCS-ESE (S21.G00.40.005) QUE LA NORME IMPOSE A CE CODE, et a lui seul : CCH-14, « Si et seulement
    /// si le "Code profession et catégorie socioprofessionnelle (PCS-ESE) - S21.G00.40.004" est égal à "643a", le "Code
    /// complément PCS-ESE - S21.G00.40.005" doit être égal à "C643 - coursier" ou "L643 - chauffeurs livreurs". Dans le
    /// cas contraire, ces valeurs sont interdites » (cahier technique DSN 2026.1, `atelier/reference/norme-dsn/texte/
    /// bloc-S21.G00.40.txt` l. 316-318 ; 2027.1, `texte-2027/bloc-S21.G00.40.txt` l. 268-271). Le « 999SPT » d'un emploi
    /// permanent du spectacle y est donc interdit : c'est le metier qui dit lequel des deux
    /// (`emplois::FicheDuCatalogue::complement_pcs_ese`). Aucun pour tout autre code du catalogue des metiers : les autres
    /// controles « si et seulement si » de la norme (389b, 352a, 463a a 463e, 546d) visent des codes qu'il n'a pas.
    pub fn complements_de_la_norme(&self) -> Option<Vec<CodeEmploiFt>> {
        COMPLEMENTS_IMPOSES.iter().find(|(pcs, _)| *pcs == self.0.as_str()).map(|(_, complements)| complements.iter().map(|c| CodeEmploiFt(c.to_string())).collect())
    }
}

/// LES COMPLEMENTS PCS-ESE QUE LA NORME RESERVE A UNE PCS (CCH-14, `CodePcsEse::complements_de_la_norme`) : chacun avec
/// sa PCS ; la regle tient dans les deux sens (`CodeEmploiFt::reserve_par_la_norme`).
const COMPLEMENTS_IMPOSES: [(&str, [&str; 2]); 1] = [("643a", ["C643", "L643"])];

/// LE CODE EMPLOI DECLARE d'un emploi (S21.G00.40.005, « Code complément PCS-ESE ») : « X [2,6] », d'une des tables
/// « CCP - Code Complément PCS-ESE, NEHMED [...], NEHNMED [...], ART - Code détaillé des professions du spectacle
/// (complément PCS-ESE), NET, NNE et FESAIEG [...], CMET » (cahier technique DSN 2026.1, p. 183-185,
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` l. 217-354). Pour le spectacle, CCH-18 (l. 325-329) : « une
/// valeur présente dans la table de nomenclature des emplois du spectacle ou "999SPT" pour les emplois permanents du
/// spectacle ou "50" pour les mannequins ou "51" pour les artistes de corrida ». Ce n'est donc pas toujours le code d'un
/// metier (`emplois::CodeEmploi`) : il peut n'en nommer aucun. Les autres tables ne sont pas deposees : la forme est
/// celle du cahier, de 2 a 6 caracteres (`X`), et rien de plus (regle 7). La fiche du salarie, la carte, l'engagement et
/// sa paie ecrite le portent. Saisi, il se range sans ses blancs de bord et en capitales.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct CodeEmploiFt(String);

impl socle::valeur_de_texte::Designation for CodeEmploiFt {}

/// « 999SPT » : le code d'un emploi permanent du spectacle (CCH-18, `CodeEmploiFt`).
const EMPLOI_PERMANENT: &str = "999SPT";

impl CodeEmploiFt {
    /// Le code `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<CodeEmploiFt> {
        if crate::organismes::de_nature_x(texte, 2, 6) {
            Ok(CodeEmploiFt(texte.to_string()))
        } else {
            Err(socle::refus!(
                "Code emploi {} : le code emploi déclaré (complément PCS-ESE, S21.G00.40.005) s'écrit de 2 à 6 caractères, sans blanc au début ni à la fin. Corrigez-le",
                socle::fichiers::repr(texte)
            ))
        }
    }

    /// UN COMPLEMENT QUE LA NORME RESERVE A UNE PCS (« Dans le cas contraire, ces valeurs sont interdites », CCH-14,
    /// `CodePcsEse::complements_de_la_norme`) : C643 ou L643, que seule la 643a declare.
    pub fn reserve_par_la_norme(&self) -> bool {
        COMPLEMENTS_IMPOSES.iter().any(|(_, complements)| complements.contains(&self.0.as_str()))
    }

    /// Le code d'un emploi permanent du spectacle, « 999SPT » (CCH-18, ci-dessus) : il ne nomme aucun metier.
    pub fn est_permanent(&self) -> bool {
        self.0 == EMPLOI_PERMANENT
    }

    /// LE CODE D'UN EMPLOI PERMANENT DU SPECTACLE, « 999SPT » (CCH-18, ci-dessus) : celui que declare un metier qu'aucune
    /// annexe de l'assurance chomage ne range (`emplois::Metier::code_emploi_ft`).
    pub(crate) fn d_un_emploi_permanent() -> CodeEmploiFt {
        CodeEmploiFt(EMPLOI_PERMANENT.to_string())
    }

    /// Le code tel qu'il s'ecrit.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl CodeEmploiFt {
    /// Le code de la nomenclature des emplois du spectacle qu'un metier fait declarer (`emplois::Metier::code_emploi_ft`),
    /// la table ART de 40.005 (CCH-18, ci-dessus) : il se declare tel quel. Ses codes ont six caracteres
    /// (`nomenclature-emplois-ft.json`).
    pub(crate) fn du_metier(c: &crate::emplois::CodeEmploi) -> CodeEmploiFt {
        CodeEmploiFt(c.as_str().to_string())
    }
}

/// LE CODE DU SERVICE DE SANTE AU TRAVAIL, celui de la DPAE : « MT » et trois chiffres, 5 caracteres. La norme DPAE
/// (C_MT_DCL, positions 938-947 : `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 485-497) : « Il est
/// attendu ici un code du type MT+ 3 positions numériques. Ex: MT542 [...] Si vous disposez d'un centre de médecine
/// interne à l'établissement, renseignez MT999 » ; la zone en a 10, cadree a droite. Il se choisit dans le referentiel
/// « sst_dpae » de l'Urssaf (`IdentifiantSpst`, `droit::spst`), dont les codes des services sont de cette forme ;
/// le referentiel ecrit la medecine interne MT01, la norme DPAE MT999 (`du_referentiel`, `identifiant_spst`). Un code de
/// la bonne forme absent du referentiel se lit quand meme : ni la norme DPAE ni la fiche consigne 3370 ne donnent de
/// controle qui le refuse.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct CodeMedecine(String);

impl CodeMedecine {
    pub const LONGUEUR: usize = 5;
    /// La medecine interne a l'etablissement, dans le code de la DPAE (l. 496-497).
    pub const INTERNE: &'static str = "MT999";

    /// Ce qui refuse `texte`, en une phrase qui dit quoi faire ; rien pour un texte vide.
    pub fn faute(texte: &str) -> Option<String> {
        let c: Vec<char> = texte.chars().collect();
        let bon = c.len() == Self::LONGUEUR && c[0] == 'M' && c[1] == 'T' && c[2..].iter().all(|x| x.is_ascii_digit());
        (!texte.is_empty() && !bon).then(|| {
            format!(
                concat!("« {} » n'est pas un code de service de santé au travail : la DPAE l'attend en MT suivi de trois chiffres, \
MT542 par exemple, et MT999 pour une médecine interne à l'établissement (norme DPAE v5.3, zone « Code centre de médecine \
du travail »). Choisissez votre service par son nom dans la liste de l'Urssaf (", crate::page!(Employeur), ")"),
                texte
            )
        })
    }

    /// La compagnie a-t-elle sa propre medecine du travail (`INTERNE`) ?
    pub fn interne(&self) -> bool {
        self.0 == Self::INTERNE
    }

    /// LE CODE DE LA FICHE D'UN SERVICE DU REFERENTIEL : le meme, sauf la medecine interne, que le referentiel ecrit MT01
    /// et la norme DPAE MT999 (`INTERNE`). Les deux nomment « médecine interne ».
    pub fn du_referentiel(id: &IdentifiantSpst) -> R<CodeMedecine> {
        CodeMedecine::lire(if id.interne() { Self::INTERNE } else { id.as_str() })
    }

    /// L'IDENTIFIANT DU SPST QUE LA DSN 2027 ECRIT POUR CE CODE (S21.G00.11.025) : le meme, sauf la medecine interne,
    /// MT01 (`du_referentiel`, a rebours). La fiche consigne 3370 (`atelier/reference/sources/net-entreprises-base-
    /// connaissances/net-entreprises-fiche3370-spst-dsn-mensuelle-20260826.txt`, l. 10) : « La déclaration du SPST en DSN
    /// s’appuie sur le référentiel « sst_dpae » », dont la DPAE se sert aussi (page du jeu, `urssaf-sst-dpae/`).
    pub fn identifiant_spst(&self) -> R<IdentifiantSpst> {
        IdentifiantSpst::lire(if self.interne() { IdentifiantSpst::INTERNE } else { &self.0 })
    }
}

// Le service de sante au travail se choisit dans le referentiel de l'Urssaf (`droit::spst`), que la ligne de sa
// case dit.
texte_borne!(@commun CodeMedecine, Choix, "caractères");

/// L'IDENTIFIANT D'UN SERVICE DE PREVENTION ET DE SANTE AU TRAVAIL (SPST) : la colonne `mt_lib_court` du referentiel
/// « sst_dpae » de l'Urssaf (`atelier/reference/sources/urssaf-sst-dpae/`), « MT » et trois chiffres (MT176), ou MT01
/// pour un service autonome, « MEDECINE INTERNE ETABLISSEMENT ». La fiche consigne 3370 de net-entreprises : les rubriques
/// du SPST en DSN « doivent être renseignées à partir des valeurs disponibles en colonne « mt_lib_court » du référentiel
/// (par exemple : MT189) » (`net-entreprises-fiche3370-spst-dsn-mensuelle-20260826.txt`, l. 11) ; S21.G00.11.025 les
/// porte, `X [1,14]` (`norme-dsn/texte-2027/bloc-S21.G00.11.txt`, l. 232-237). Que portent le referentiel livre
/// (`spst-base.json`), la DSN ecrite et la DSN lue.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdentifiantSpst(String);

impl IdentifiantSpst {
    /// Le service autonome, « MT01 - MEDECINE INTERNE ETABLISSEMENT » (fiche 3370, l. 19 ; note differentielle
    /// 2026.1.2 -> 2027.1.2, l. 3501-3503).
    pub const INTERNE: &'static str = "MT01";

    /// L'identifiant `texte` : MT01, ou MT et trois chiffres, la forme de chaque valeur du referentiel.
    pub fn lire(texte: &str) -> R<IdentifiantSpst> {
        let externe = match texte.strip_prefix("MT") {
            Some(chiffres) => chiffres.len() == 3 && chiffres.bytes().all(|b| b.is_ascii_digit()),
            None => false,
        };
        if texte == Self::INTERNE || externe {
            Ok(IdentifiantSpst(texte.to_string()))
        } else {
            Err(socle::refus!(
                "{} n'est pas l'identifiant d'un service de prévention et de santé au travail du référentiel de l'Urssaf : MT01, ou MT suivi de trois chiffres.",
                socle::fichiers::repr(texte)
            ))
        }
    }

    /// Le service autonome de l'etablissement (`INTERNE`) ?
    pub fn interne(&self) -> bool {
        self.0 == Self::INTERNE
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for IdentifiantSpst {
    type Error = String;
    fn try_from(texte: String) -> Result<IdentifiantSpst, String> {
        IdentifiantSpst::lire(&texte).map_err(|e| e.phrase)
    }
}

impl From<IdentifiantSpst> for String {
    fn from(i: IdentifiantSpst) -> String {
        i.0
    }
}

impl std::fmt::Display for IdentifiantSpst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

texte_borne! {
    /// LE TELEPHONE de l'employeur (le contact DSN, le signataire) : 11 chiffres au plus. La DPAE en ecrit les chiffres, 11
    /// au plus (N_TEL_EMP, positions 542-552 : `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 380-385) ; la
    /// DSN, le texte, 20 caracteres au plus (S10.G00.02.005, S20.G00.07.002, X [10,20] :
    /// `logiciel/donnees/formats-dsn-base.json`), que son controle des formats tient.
    pub struct Telephone : AuPlus 11 "chiffres" par chiffres, sorte Texte,
        "« {texte} » a {n} chiffres : un téléphone en a {max} au plus, ce que la DPAE écrit (norme DPAE v5.3, zone « Numéro de téléphone »). \
Écrivez-le sans l'indicatif international, en dix chiffres (0102030405)";
}

texte_borne! {
    /// LE NOM DECLARE d'un salarie, son nom de famille (`nom`) : 32 caracteres au plus. La DPAE en ecrit 32
    /// (L_NOM_PATRO_SAL, positions 284-315 : `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 293-300) ; la DSN,
    /// 80 (S21.G00.30.002, X [1,80] : `logiciel/donnees/formats-dsn-base.json`).
    ///
    /// Nom déclaré : de famille), prénom déclaré (les cases de la fiche d'un salarié, bornées par la DPAE.
    pub struct NomDeclare : AuPlus 32 "caractères" par caracteres, sorte Officiel,
        "« {texte} » a {n} caractères : un nom déclaré en a {max} au plus, ce que la DPAE écrit (norme DPAE v5.3, \
zone « Nom du salarié »). Abrégez-le";
}

texte_borne! {
    /// LE NOM D'USAGE d'un salarie (`nom_usage`) : 80 caracteres au plus, ce que la DSN en ecrit (S21.G00.30.003, X [1,80] :
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`, l. 138-144). La DPAE ne l'ecrit pas.
    ///
    /// Nom d'usage d'un salarié : la case de sa fiche, bornée par la DSN, S21.G00.30.003.
    pub struct NomDUsage : AuPlus 80 "caractères" par caracteres, sorte Officiel,
        "« {texte} » a {n} caractères : un nom d'usage en a {max} au plus, ce que la DSN écrit (S21.G00.30.003). Abrégez-le";
}

texte_borne! {
    /// LE PRENOM DECLARE d'un salarie : 32 caracteres au plus. La DPAE en ecrit 32 (L_PRENOMS_SAL, positions 316-347 :
    /// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 301-308) ; la DSN, 80 (S21.G00.30.004, X [1,80] :
    /// `logiciel/donnees/formats-dsn-base.json`).
    pub struct PrenomDeclare : AuPlus 32 "caractères" par caracteres, sorte Officiel,
        "« {texte} » a {n} caractères : un prénom déclaré en a {max} au plus, ce que la DPAE écrit (norme DPAE v5.3, \
zone « Prénom du salarié »). Abrégez-le";
}

texte_borne! {
    /// LE LIEU DE NAISSANCE DECLARE d'un salarie (la commune ou le pays) : 30 caracteres au plus, ce que la DSN en ecrit,
    /// « en toutes lettres » (S21.G00.30.007, X [1,30] : `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`,
    /// l. 191-201). La DPAE n'en ecrit que 24 : elle l'abrege elle-meme (`tenu_dans`).
    pub struct LieuNaissance : AuPlus 30 "caractères" par caracteres, sorte Officiel,
        "« {texte} » a {n} caractères : un lieu de naissance déclaré en a {max} au plus, ce que la DSN écrit \
(S21.G00.30.007). Abrégez-le";
}

impl LieuNaissance {
    /// LE LIEU QUI TIENT DANS `largeur` CARACTERES, celle d'une zone que la norme fixe (30 en DSN, 24 en DPAE) : `texte`, en
    /// capitales, entier s'il tient ; sinon SAINT et SAINTE s'y ecrivent ST et STE, comme La Poste les ecrit
    /// (`atelier/reference/sources/laposte-codes-postaux/`) ; sinon encore, ses `largeur` premiers caracteres, un mot coupe
    /// compris : c'est souvent le dernier mot qui distingue deux communes voisines (Goudelancourt-lès-Pierrepont,
    /// Goudelancourt-lès-Berrieux). Aucune des deux normes ne dit comment abreger : la fiche montre le nom abrege, et
    /// la personne le change.
    pub fn tenu_dans(texte: &str, largeur: usize) -> String {
        if caracteres(texte) <= largeur {
            return texte.to_string();
        }
        let separe = |c: char| !c.is_alphanumeric();
        let abrege: String = texte
            .split_inclusive(separe)
            .map(|mot| match mot.trim_end_matches(separe) {
                nu @ ("SAINT" | "SAINTE") => mot.replacen(nu, if nu == "SAINT" { "ST" } else { "STE" }, 1),
                _ => mot.to_string(),
            })
            .collect();
        if caracteres(&abrege) <= largeur {
            return abrege;
        }
        let debut: String = abrege.chars().take(largeur).collect();
        debut.trim_end_matches(separe).to_string()
    }
}

texte_borne! {
    /// LE DEPARTEMENT DE NAISSANCE d'un salarie : 2 caracteres. La DPAE en ecrit 2 (C_DEPT_NAISS_SAL, positions 828-829 :
    /// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 427-433) ; la DSN aussi (S21.G00.30.014, X [2,2] :
    /// `logiciel/donnees/formats-dsn-base.json`). Saisi, il se range sans aucun blanc et en capitales (`Nir::rangee`) :
    /// « 2a » s'ecrit « 2A ».
    pub struct DepartementNaissance : Exactement 2 "caractères" par caracteres rangee par Nir::rangee, sorte Texte,
        "« {texte} » a {n} caractères : un département de naissance en a {max} (75, 2A, 99 pour une naissance à \
l'étranger), ce que la DPAE et la DSN écrivent (norme DPAE v5.3, zone « Code du département de naissance » ; DSN, S21.G00.30.014). Corrigez-le";
}

/// S21.G00.30.014 (`atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.30.txt`, l. 254-262) : « Pour les personnes nées
/// à l'étranger, renseigner 99 » ; « La valeur 20 n'est acceptée que pour les personnes nées avant 1976 », l'ancien code
/// de la Corse (2A et 2B depuis).
impl DepartementNaissance {

    /// 20 : l'ancien code de la Corse, avant 1976.
    pub fn est_l_ancienne_corse(&self) -> bool {
        self.0 == "20"
    }
}

texte_borne! {
    /// LE NUMERO DE SECURITE SOCIALE d'un salarie, sans sa cle : 13 caracteres. La DPAE en ecrit 13 (N_SECU_SOC, positions
    /// 348-360 : `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 309-315) ; la DSN aussi (S21.G00.30.001,
    /// X [13,13] : `logiciel/donnees/formats-dsn-base.json`). Saisi, il se range sans blanc, point ni tiret, et en capitales
    /// (`Nir::rangee`) : un departement corse saisi « 2a » s'ecrit « 2A ».
    pub struct Nir : Exactement 13 "caractères" par caracteres rangee par Nir::rangee, sorte Chiffres,
        "« {texte} » a {n} caractères : un numéro de sécurité sociale en a {max}, sans sa clé, ce que la DPAE et la DSN \
écrivent (norme DPAE v5.3, zone « Numéro de sécurité sociale » ; DSN, S21.G00.30.001). Les deux derniers chiffres vont dans la case « Clé »";
}

impl Nir {
    /// Le texte saisi `texte` dans sa forme, avant d'etre lu (`FormeDeCase::RANGER`) : sans aucun blanc, ni les points ou
    /// les tirets qui en separent les groupes, en capitales.
    pub fn rangee(texte: &str) -> String {
        sans_blancs(texte).replace(['.', '-'], "").to_uppercase()
    }

    /// Le sexe que dit son premier chiffre (`Sexe::du_nir`).
    pub fn sexe(&self) -> Option<Sexe> {
        Sexe::du_nir(&self.0)
    }

    /// UN NIR IMPRIME AVEC OU SANS SA CLE, deja compacte (`texte`) : treize caracteres, ou quinze dont les deux derniers
    /// sont la cle (INSEE, schema NIR) ; la seule coupe « 13 + cle ». Une autre longueur : aucun.
    pub fn et_sa_cle(texte: &str) -> Option<(&str, Option<&str>)> {
        match texte.chars().count() {
            13 => Some((texte, None)),
            15 => {
                let (i, _) = texte.char_indices().nth(13)?;
                Some((&texte[..i], Some(&texte[i..])))
            }
            _ => None,
        }
    }

    /// UN NIR SAISI AVEC SA CLE, tel que la carte Vitale l'imprime (« 1 90 03 69 123 456 55 ») : range (`Nir::rangee`),
    /// ses quinze caracteres, dont les deux derniers sont des chiffres, se coupent en le NIR et sa cle (`Nir::et_sa_cle`) ;
    /// une autre forme : aucune coupe.
    pub fn colle_a_sa_cle(texte: &str) -> Option<(String, String)> {
        match Nir::et_sa_cle(&Nir::rangee(texte))? {
            (nir, Some(cle)) if cle.chars().all(|c| c.is_ascii_digit()) => Some((nir.to_string(), cle.to_string())),
            _ => None,
        }
    }

    /// LE NIR QU'UNE PIECE IMPORTEE PORTE (une DSN lue, une AEM, une AER, un certificat, un bulletin d'autrui), ou la
    /// faute qui le refuse : la piece d'un tiers se lit, elle ne se refuse pas pour lui ; hors de sa forme, la case reste
    /// vide et sa faute se dit (`FauteDeCase`). Les retours de la norme le lisent strictement (`lire`).
    pub fn d_une_piece(texte: &str) -> R<Nir> {
        Nir::lire(texte)
    }
}

/// LE MATRICULE d'un salarie, son numero dans la compagnie (S21.G00.30.019, « Matricule de l'individu dans
/// l'entreprise ») : « Le choix de la valeur que prend le matricule revient à l'employeur », « X [1,30] » (cahier
/// technique DSN 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt` l. 327-331 ;
/// `logiciel/donnees/formats-dsn-base.json`, S21.G00.30.019). De 1 a 30 caracteres, et rien de plus (regle 7) ; il
/// s'ecrit tel qu'il a ete saisi. La fiche du salarie le porte, la DSN et le signalement le declarent, la DSN partie le
/// garde (`declarations::changements_individu::Declaree`).
///
/// Matricule : celui que le moteur a donné d'office à une fiche neuve, que la fiche datée garde (`matricule_d_office`,
/// une de ses mémoires : ni case ni note, hors de la fiche à un jour) ; le numéro d'un salarié dans la compagnie
/// (S21.G00.30.019, « X [1,30] », que l'employeur choisit). Que portent la fiche du salarié (`code_salarie`),
/// l'identité qu'une DSN partie a déclarée (`changements_individu::Declaree`), l'individu d'une DSN lue ; ce qu'un
/// bulletin d'autrui imprime reste son texte.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Matricule(String);

impl Matricule {
    pub const LONGUEUR: usize = 30;

    /// Le matricule `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<Matricule> {
        let n = caracteres(texte);
        if (1..=Self::LONGUEUR).contains(&n) {
            Ok(Matricule(texte.to_string()))
        } else {
            Err(socle::refus!(
                "Matricule {} : il a {} caractères, la DSN en écrit de 1 à {} (S21.G00.30.019). Corrigez-le",
                socle::fichiers::repr(texte),
                n,
                Self::LONGUEUR
            ))
        }
    }

    /// LE MATRICULE D'UNE FICHE NEUVE, quand l'employeur n'en a pas choisi : le plus grand des matricules `portes` qui
    /// s'ecrit en chiffres seuls (sans ses blancs autour), plus un ; « 1 » quand aucun ne s'ecrit ainsi.
    pub fn suivant<'a>(portes: impl Iterator<Item = &'a str>) -> R<Matricule> {
        let mut plus_grand: u64 = 0;
        for c in portes.map(str::trim).filter(|c| !c.is_empty() && c.chars().all(|x| x.is_ascii_digit())) {
            let n = c.parse::<u64>().map_err(|e| socle::refus!("Matricule illisible : {} ({}).", c, e))?;
            plus_grand = plus_grand.max(n);
        }
        let n = plus_grand.checked_add(1).ok_or_else(|| socle::refus!("Matricule illisible : {} n'a pas de suivant.", plus_grand))?;
        Matricule::lire(&n.to_string())
    }
}

/// Le matricule saisi se garde tel quel : le choix de sa valeur revient a l'employeur.
fn tel_quel(texte: &str) -> String {
    texte.to_string()
}

/// CE QU'UNE NOTION LUE PORTE AVEC SON TEXTE : elle se lit de son seul lecteur (`lire`, a la lecture du fichier comme a
/// la porte) et se refuse a la saisie par sa faute (`FormeDeCase::FAUTE`) ; sa saisie se range d'abord dans sa forme
/// (`$ranger`, `FormeDeCase::RANGER`), qu'elle soit la case d'une fiche ou la valeur d'une charge
/// (`socle::forme::range_si_saisi`) ; elle s'ecrit telle qu'elle a ete lue.
macro_rules! notion_lue {
    ($nom:ident rangee par $ranger:path, sorte $sorte:ident, faute a part) => {
        impl AsRef<str> for $nom {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl std::ops::Deref for $nom {
            type Target = str;
            fn deref(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $nom {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                $nom::lire(&socle::forme::range_si_saisi(String::deserialize(d)?, $nom::rangee)).map_err(|e| serde::de::Error::custom(e.phrase))
            }
        }

        impl FormeDeCase for $nom {
            const SORTE: SorteDeCase = SorteDeCase::$sorte;
            const FAUTE: Option<fn(&str) -> Option<String>> = Some($nom::faute);
            const RANGER: Option<fn(&str) -> String> = Some($nom::rangee);
        }

        impl $nom {
            /// Le texte saisi `texte` dans sa forme, avant d'etre lu (`FormeDeCase::RANGER`).
            pub fn rangee(texte: &str) -> String {
                $ranger(texte)
            }
        }
    };
    ($nom:ident rangee par $ranger:path, sorte $sorte:ident) => {
        notion_lue!($nom rangee par $ranger, sorte $sorte, faute a part);

        impl $nom {
            /// Ce qui refuse `texte` a la saisie, en une phrase qui dit quoi faire ; rien pour un texte vide (la case vide
            /// s'ecrit nulle).
            pub fn faute(texte: &str) -> Option<String> {
                if texte.is_empty() {
                    return None;
                }
                $nom::lire(texte).err().map(|e| e.phrase)
            }
        }
    };
}

/// UNE SAISIE SANS SES BLANCS DE BORD (`socle::texte::blanc`) : la forme rangee d'un texte que son type lit tel quel.
pub fn sans_blancs_de_bord(texte: &str) -> String {
    texte.trim_matches(socle::texte::blanc).to_string()
}

/// UNE SAISIE DE CHIFFRES SANS AUCUN BLANC : la forme rangee d'un identifiant fait de chiffres (`identifiant_de_chiffres!`),
/// que ses blancs, autour ou entre ses groupes (« 123 456 789 00012 »), ne changent pas.
pub fn sans_blancs(texte: &str) -> String {
    texte.chars().filter(|c| !socle::texte::blanc(*c)).collect()
}

/// Le texte fait d'exactement `n` chiffres ASCII.
fn de_chiffres(texte: &str, n: usize) -> bool {
    texte.len() == n && texte.bytes().all(|b| b.is_ascii_digit())
}

/// UN IDENTIFIANT FAIT D'UN NOMBRE FIXE DE CHIFFRES : il en a exactement `LONGUEUR`, sinon il se refuse a la lecture en
/// une phrase qui dit quoi faire (`{texte}`, `{max}` sa longueur).
macro_rules! identifiant_de_chiffres {
    ($(#[$m:meta])* pub struct $nom:ident : $n:literal, $phrase:literal;) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
        #[serde(transparent)]
        pub struct $nom(String);

        impl $nom {
            pub const LONGUEUR: usize = $n;

            /// L'identifiant `texte`, ou la phrase qui le refuse.
            pub fn lire(texte: &str) -> R<$nom> {
                if de_chiffres(texte, Self::LONGUEUR) {
                    Ok($nom(texte.to_string()))
                } else {
                    Err(socle::refus!($phrase, texte = texte, max = Self::LONGUEUR))
                }
            }
        }

        notion_lue!($nom rangee par sans_blancs, sorte Chiffres);
    };
}

/// LA CLE DE LUHN D'UN SIREN OU D'UN SIRET : « on parcourt les chiffres [...], on multiplie par 2 les chiffres de rang
/// impair et on fait ensuite la somme de tous les chiffres obtenus [...] Le contrôle de parité est correct si le
/// résultat obtenu est un multiple de 10 » (INSEE, schema SIRET, 8.1 : `atelier/reference/sources/insee-nir-siret/`).
/// Le texte dit que ce controle « peut être utilisé pour réduire les risques d'erreurs de frappe » : il n'entre pas dans
/// le lecteur, et une cle fausse se dit a la saisie sans refuser la fiche (`declarations::champs`).
fn cle_de_luhn_juste(chiffres: &str) -> bool {
    let total: u32 = chiffres
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let n = u32::from(b - b'0');
            if i % 2 == 1 {
                let d = n * 2;
                if d > 9 {
                    d - 9
                } else {
                    d
                }
            } else {
                n
            }
        })
        .sum();
    total % 10 == 0
}

identifiant_de_chiffres! {
    /// LE SIREN d'une entreprise : 9 chiffres (INSEE, schema SIRET, « SIRENType », et la DSN, S21.G00.06.001, X [9,9] :
    /// `atelier/reference/sources/insee-nir-siret/`, `logiciel/donnees/formats-dsn-base.json`).
    ///
    /// SIREN, NIC, SIRET : l'entreprise, l'établissement, les deux. Le SIRET qu'imprime une pièce importée se lit par
    /// `Siret::d_une_piece` (hors forme : aucun).
    pub struct Siren : 9,
        "« {texte} » n'est pas un SIREN : il a {max} chiffres, sans espace (INSEE ; DSN, S21.G00.06.001). Corrigez-le";
}

identifiant_de_chiffres! {
    /// LE NIC d'un etablissement : « 5 chiffres ajoutés au numéro SIREN de l'entreprise pour identifier un
    /// établissement » (INSEE, schema SIRET, 4.1 ; DSN, S21.G00.11.001, X [5,5]).
    ///
    /// Établissement : un lieu d'emploi ; son `Nic` a cinq chiffres. Que portent la fiche Employeur et ses autres
    /// établissements (`nic_principal`, `nics`, `etablissement`), la carte et l'engagement, la fiche d'un contrat
    /// (`SalarieDuContrat`), la DSN fabriquée et lue, le journal des envois, la désignation d'un dépôt ; aucun (`None`)
    /// : le siège.
    pub struct Nic : 5,
        "« {texte} » n'est pas un NIC : il a {max} chiffres, ceux qui suivent le SIREN dans le SIRET (INSEE ; DSN, \
S21.G00.11.001). Corrigez-le";
}

identifiant_de_chiffres! {
    /// LE SIRET d'un etablissement : « un identifiant numérique de 14 chiffres composé du SIREN (9 chiffres) et d'un
    /// numéro interne de classement de 5 chiffres (NIC) » (INSEE, schema SIRET, 5.1 :
    /// `atelier/reference/sources/insee-nir-siret/`).
    pub struct Siret : 14,
        "« {texte} » n'est pas un SIRET : il a {max} chiffres, le SIREN puis le NIC, sans espace (INSEE). Corrigez-le";
}

/// L'IDCC, L'IDENTIFIANT D'UNE CONVENTION COLLECTIVE : 4 chiffres (DSN, « Code convention collective applicable »,
/// S21.G00.40.017, et « Code convention collective principale », S21.G00.11.022, X [4,4] :
/// `logiciel/donnees/formats-dsn-base.json`). C'est la cle des tables par convention : il s'ecrit et se trie
/// comme son texte (quatre chiffres : l'ordre du texte est celui des nombres), et une table qu'il indexe s'ecrit dans
/// l'ordre de ses cles telles qu'ecrites. Une convention que le moteur nomme lui-meme est une constante (`du_moteur`).
///
/// IDCC : l'identifiant d'une convention collective : la notion « convention ». Quatre chiffres, il s'écrit et se trie
/// comme son texte ; la clé des tables par convention (minima, clauses, organismes, prévoyance, emplois, barème, plan
/// comptable) ; une convention que le moteur nomme est une constante (`Idcc::du_moteur` : `IDCC_3090`…,
/// `clauses::IDCC_CCNEAC`). Dans l'atelier, le suivi KALI d'une source, la fiche d'une convention que la veille garde,
/// l'IDCC que `releve-conventions` prend ; `minima::Convention`, `clauses::Convention`, `forme_bareme::Convention` sont
/// des formes de fichiers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Idcc(std::borrow::Cow<'static, str>);

impl Idcc {
    pub const LONGUEUR: usize = 4;

    /// L'identifiant `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<Idcc> {
        if de_chiffres(texte, Self::LONGUEUR) {
            Ok(Idcc(std::borrow::Cow::Owned(texte.to_string())))
        } else {
            Err(socle::refus!(
                "« {texte} » n'est pas un IDCC : une convention collective se dit en {max} chiffres, 3090 par exemple \
(DSN, S21.G00.40.017). Corrigez-le",
                texte = texte,
                max = Self::LONGUEUR
            ))
        }
    }

    /// UNE CONVENTION QUE LE MOTEUR NOMME, ecrite en Rust : une constante (`const X: Idcc = Idcc::du_moteur("…")`),
    /// dont le compilateur refuse un texte qui n'est pas fait de quatre chiffres.
    pub const fn du_moteur(texte: &'static str) -> Idcc {
        let octets = texte.as_bytes();
        assert!(octets.len() == Self::LONGUEUR, "un IDCC a quatre chiffres");
        let mut i = 0;
        while i < octets.len() {
            assert!(octets[i].is_ascii_digit(), "un IDCC a quatre chiffres");
            i += 1;
        }
        Idcc(std::borrow::Cow::Borrowed(texte))
    }
}

impl socle::valeur_de_texte::Designation for Idcc {}

notion_lue!(Idcc rangee par sans_blancs, sorte Chiffres);

/// LE CODE POSTAL DU SALARIE, tel que sa fiche l'ecrit. Sa saisie se range sans aucun blanc (« 71 100 » s'ecrit
/// « 71100 »). Sa forme (5 chiffres, comme `CodePostal`) est une anomalie de la fiche, qui se force
/// (`declarations::champs`, le format de sa rubrique de la DSN) : le fichier garde ce que la
/// compagnie a voulu, et il se lit tel qu'il est ecrit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct CodePostalDuSalarie(String);

impl CodePostalDuSalarie {
    /// Le code postal `texte`, tel qu'il est ecrit : sa forme est une anomalie de la fiche, pas un refus du type.
    pub fn lire(texte: &str) -> R<CodePostalDuSalarie> {
        Ok(CodePostalDuSalarie(texte.to_string()))
    }

    /// Le type ne refuse rien : la fiche dit l'anomalie, qui se force.
    pub fn faute(_texte: &str) -> Option<String> {
        None
    }
}

notion_lue!(CodePostalDuSalarie rangee par sans_blancs, sorte Chiffres, faute a part);

/// Les conventions que le moteur nomme lui-meme (une regle propre a l'une d'elles), par leur IDCC ; la CCNEAC :
/// `clauses::IDCC_CCNEAC`.
pub const IDCC_1734: Idcc = Idcc::du_moteur("1734");
pub const IDCC_1790: Idcc = Idcc::du_moteur("1790");
pub const IDCC_2642: Idcc = Idcc::du_moteur("2642");
pub const IDCC_3090: Idcc = Idcc::du_moteur("3090");
pub const IDCC_3097: Idcc = Idcc::du_moteur("3097");
pub const IDCC_3241: Idcc = Idcc::du_moteur("3241");

impl Siren {
    /// Sa cle de Luhn est-elle juste (`cle_de_luhn_juste`) ?
    pub fn cle_juste(&self) -> bool {
        cle_de_luhn_juste(&self.0)
    }
}

impl Siret {
    /// Le SIRET de l'etablissement `nic` de l'entreprise `siren` : l'un puis l'autre (INSEE, 5.1).
    pub fn de(siren: &Siren, nic: &Nic) -> Siret {
        Siret(format!("{}{}", siren.0, nic.0))
    }

    /// Son SIREN, ses 9 premiers chiffres.
    pub fn siren(&self) -> Siren {
        Siren(self.0[..Siren::LONGUEUR].to_string())
    }

    /// Son NIC, ses 5 derniers chiffres.
    pub fn nic(&self) -> Nic {
        Nic(self.0[Siren::LONGUEUR..].to_string())
    }

    /// Sa cle de Luhn est-elle juste (`cle_de_luhn_juste`) ?
    pub fn cle_juste(&self) -> bool {
        cle_de_luhn_juste(&self.0)
    }

    /// LE SIRET QU'UNE PIECE IMPORTEE IMPRIME (un bulletin d'un autre logiciel), ses chiffres, ou la faute qui le refuse :
    /// hors de sa forme, la case reste vide et se redemande (`Nir::d_une_piece`).
    pub fn d_une_piece(texte: &str) -> R<Siret> {
        Siret::lire(texte)
    }
}

/// UN IBAN (ISO 13616) : sa forme et sa cle sont celles de `socle::iban::faute_iban` (S21.G00.20.004 de la DSN, et le
/// communique IBAN de la Banque centrale de Turquie : `atelier/reference/sources/iban/`), qui le lit compacte (sans
/// blancs, en majuscules : `socle::iban::iban_compact`, l'etape preliminaire de la validation, annexe 3). Il se garde
/// tel qu'il est ecrit ; sa saisie s'ecrit compacte (`FormeDeCase::RANGER`).
///
/// IBAN, BIC : un compte bancaire ; leurs contrôles, `socle/src/iban.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Iban(String);

impl Iban {
    /// L'IBAN `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<Iban> {
        match socle::iban::faute_iban(texte) {
            Some(f) => Err(socle::refus!("« {} » n'est pas un IBAN : {}", texte, f)),
            None => Ok(Iban(texte.to_string())),
        }
    }
}

notion_lue!(Iban rangee par socle::iban::iban_compact, sorte Texte);

/// UN BIC (ISO 9362) : sa forme est celle de `socle::iban::faute_bic` (S21.G00.20.003 de la DSN), qui le lit compacte.
/// Il se garde tel qu'il est ecrit ; sa saisie s'ecrit compacte (`FormeDeCase::RANGER`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Bic(String);

impl Bic {
    /// Le BIC `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<Bic> {
        match socle::iban::faute_bic(texte) {
            Some(f) => Err(socle::refus!("« {} » n'est pas un BIC : {}", texte, f)),
            None => Ok(Bic(texte.to_string())),
        }
    }
}

notion_lue!(Bic rangee par socle::iban::iban_compact, sorte Texte);

/// UNE ADRESSE DE COURRIEL : de 6 a 100 caracteres, ce que dit la norme DSN, et rien d'autre (« Adresse mél »,
/// S21.G00.30.018, X [6,100] : `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.30.txt`, l. 294-300 ; « Adresse mél
/// du contact », S20.G00.07.003, X [6,100] : `bloc-S20.G00.05.txt`, l. 312-319). Aucun texte depose ne dit la forme d'une
/// adresse. Elle se garde telle qu'elle est ecrite, capitales comprises (RFC 5321, § 2.4 :
/// `ietf/ietf-rfc5321-simple-mail-transfer-protocol-20081001.txt`, l. 869).
///
/// Courriel : une adresse de courriel. Que portent la fiche, et au journal des envois l'expéditeur, les adresses
/// servies (`partis`), celle où un envoi a échoué (`echec_a`), celle d'une demande (`adresse`) et celle d'où sa réponse
/// est venue (`de`) ; l'expéditeur d'un courriel **reçu** est un `Expediteur`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Courriel(String);

impl Courriel {
    /// Sa longueur, en caracteres, au moins et au plus (X [6,100]).
    pub const LONGUEUR: (usize, usize) = (6, 100);

    /// L'adresse `texte`, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> R<Courriel> {
        let n = texte.chars().count();
        let (min, max) = Self::LONGUEUR;
        if (min..=max).contains(&n) {
            Ok(Courriel(texte.to_string()))
        } else {
            Err(socle::refus!(
                "« {} » a {} caractères : une adresse de courriel en a de {} à {}, ce que la DSN écrit (S21.G00.30.018, S20.G00.07.003). Corrigez-la",
                texte,
                n,
                min,
                max
            ))
        }
    }
}

notion_lue!(Courriel rangee par sans_blancs_de_bord, sorte Courriel);

/// LA CLE D'UN NIR, a cote de lui (`Nir`) : « le complément à 97 du reste de la division par 97 » du NIR, deux chiffres,
/// de 01 a 97 (INSEE, schema NIR, 4.1 : `atelier/reference/sources/insee-nir-siret/`). Qu'elle soit celle de son NIR se
/// dit a la saisie (`declarations::champs::cle_nir`), sans refuser la fiche.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct CleNir(String);

impl CleNir {
    /// La cle `texte`, ou la phrase qui la refuse.
    pub fn lire(texte: &str) -> R<CleNir> {
        let valeur = if de_chiffres(texte, 2) { texte.parse::<u8>().ok() } else { None };
        match valeur {
            Some(1..=97) => Ok(CleNir(texte.to_string())),
            _ => Err(socle::refus!(
                "« {} » n'est pas la clé d'un numéro de sécurité sociale : deux chiffres, de 01 à 97, ceux qui suivent les 13 autres (INSEE)",
                texte
            )),
        }
    }

    /// La cle du nombre `nombre` qu'ecrit un NIR : le complement a 97 de son reste par 97, de 01 a 97 (INSEE, 4.1).
    fn du_nombre(nombre: u64) -> CleNir {
        CleNir(format!("{:02}", 97 - nombre % 97))
    }

    /// LA CLE DU NIR `nir` : 97 - (NIR mod 97), sur deux chiffres (`atelier/reference/sources/insee-nir-siret/`, INSEE,
    /// schema NIR, 4.1). En Corse, 2A et 2B au 6e-7e rang valent 19 et 18 (egal, au modulo pres, au zero moins
    /// 1 000 000 ou 2 000 000 du texte). Aucune si un de ses caracteres n'est pas un chiffre.
    pub fn du_nir(nir: &Nir) -> Option<CleNir> {
        CleNir::des_treize(&nir.0)
    }

    /// La cle de treize caracteres `n` deja ranges (en capitales), la seule arithmetique de la cle : celle d'un `Nir`
    /// (`du_nir`), et celle d'un NIR qu'une saisie en cours ecrit (`declarations::champs::cle_nir`).
    pub fn des_treize(n: &str) -> Option<CleNir> {
        let rang_corse: String = n.chars().skip(5).take(2).collect();
        let n = match rang_corse.as_str() {
            "2A" => n.replacen("2A", "19", 1),
            "2B" => n.replacen("2B", "18", 1),
            _ => n.to_string(),
        };
        // Les chiffres decimaux de toutes les ecritures comptent comme des chiffres.
        let mut x: u64 = 0;
        for c in n.chars() {
            x = x * 10 + u64::from(valeur_decimale(c)?);
        }
        Some(CleNir::du_nombre(x))
    }
}

/// La valeur d'un chiffre decimal Unicode (categorie Nd).
fn valeur_decimale(c: char) -> Option<u32> {
    if let Some(d) = c.to_digit(10) {
        return Some(d);
    }
    // Le zero de chaque suite de dix chiffres decimaux (Unicode 15).
    const ZEROS: [u32; 65] = [
        0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66, 0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0,
        0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
        0x104A0, 0x10D30, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0, 0x11650, 0x116C0, 0x11730, 0x118E0, 0x11950, 0x11C50,
        0x11D50, 0x11DA0, 0x16A60, 0x16AC0, 0x16B50, 0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E950,
    ];
    let p = c as u32;
    ZEROS.iter().find(|z| (**z..**z + 10).contains(&p)).map(|z| p - z).or_else(|| (0x1FBF0..0x1FBFA).contains(&p).then(|| p - 0x1FBF0))
}

notion_lue!(CleNir rangee par sans_blancs_de_bord, sorte Chiffres);

/// LE NUMERO D'OBJET D'UN SPECTACLE : « le numéro unique constitué de 12 caractères alphanumériques qui est attribué par le
/// CNCS pour chaque spectacle ou chaque production » (S21.G00.40.050, X [12,12] :
/// `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.40.txt`, l. 1430-1441). Qu'il ne se declare qu'en natures 02 et
/// 10 (CCH-11, regle 6 d'AGENTS) tient au contrat, pas au numero : la DSN le dit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct NumeroObjetSpectacle(String);

impl NumeroObjetSpectacle {
    pub const LONGUEUR: usize = 12;

    /// Le numero `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<NumeroObjetSpectacle> {
        if texte.len() == Self::LONGUEUR && texte.bytes().all(|b| b.is_ascii_alphanumeric()) {
            Ok(NumeroObjetSpectacle(texte.to_string()))
        } else {
            Err(socle::refus!(
                "« {} » n'est pas un numéro d'objet : il a {} lettres ou chiffres, sans espace, tel que le CNCS l'attribue",
                texte,
                Self::LONGUEUR
            ))
        }
    }

    /// LE NUMERO D'OBJET QU'UNE PIECE IMPORTEE PORTE (une AEM, une AER, un bulletin d'autrui) : sans ses blancs de bord ;
    /// a blanc, aucun ; hors de sa forme, la faute qui le refuse (la case reste vide et sa faute se dit,
    /// `Nir::d_une_piece`).
    pub fn d_une_piece(texte: &str) -> R<Option<NumeroObjetSpectacle>> {
        let range = NumeroObjetSpectacle::rangee(texte);
        if range.is_empty() {
            return Ok(None);
        }
        NumeroObjetSpectacle::lire(&range).map(Some)
    }

    /// Le meme numero que `autre`, sans regarder la casse : une piece et une fiche l'ecrivent en capitales ou non.
    pub fn meme(&self, autre: &NumeroObjetSpectacle) -> bool {
        self.0.eq_ignore_ascii_case(&autre.0)
    }

    /// Le meme numero, en capitales : la cle sous laquelle l'import regroupe ce que les pieces en impriment.
    pub fn en_capitales(&self) -> NumeroObjetSpectacle {
        NumeroObjetSpectacle(self.0.to_ascii_uppercase())
    }

    /// L'ANNEE OU L'EMPLOYEUR A DEMANDE LE NUMERO : ses deux premiers caracteres (circulaire Unedic 2018-04, fiche 2,
    /// § 1.1.3.2 « Composition du numéro d'objet », `atelier/reference/sources/unedic-circulaire-2018-04-annexes-8-10.txt`,
    /// l. 4883-4890 : « 2 caractères pour l'année (année de la demande de numéro par l'employeur) »). `None` quand ce ne
    /// sont pas deux chiffres : le texte dit deux caractères, pas deux chiffres, et un numero qui ne les a pas ne dit pas
    /// son annee. Le siecle est le nôtre (`2000 +`) : le texte ne donne que deux caracteres.
    pub fn annee_de_la_demande(&self) -> Option<socle::mois::Annee> {
        socle::piece::Zone::lue(self.0.get(0..2)?, socle::piece::format::Aa).valeur()
    }
}

notion_lue!(NumeroObjetSpectacle rangee par sans_blancs_de_bord, sorte Texte);

/// LE CODE INSEE D'UNE COMMUNE : cinq caracteres, ce que dit la norme DSN, et rien d'autre (« Code INSEE commune »,
/// « Nomenclature INSEE des communes de France », S21.G00.81.005, X [5,5] :
/// `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.81.txt`, l. 458-496).
///
/// Commune : son code INSEE (versement mobilité, S21.G00.81.005).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct CodeInsee(String);

impl socle::valeur_de_texte::Designation for CodeInsee {}

impl CodeInsee {
    pub const LONGUEUR: usize = 5;

    /// Le code `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<CodeInsee> {
        let n = texte.chars().count();
        if n == Self::LONGUEUR {
            Ok(CodeInsee(texte.to_string()))
        } else {
            Err(socle::refus!(
                "« {} » a {} caractères : un code INSEE de commune en a {}, 37261 par exemple, ce que la DSN écrit (S21.G00.81.005). Corrigez-le",
                texte,
                n,
                Self::LONGUEUR
            ))
        }
    }
}

notion_lue!(CodeInsee rangee par socle::texte::en_capitales, sorte Texte);

notion_lue!(CodeEmploiFt rangee par socle::texte::en_capitales, sorte Texte);
notion_lue!(Matricule rangee par tel_quel, sorte Texte);

/// L'ECHELON D'UN EMPLOI AUTRE QU'ARTISTIQUE DE LA CCNEAC : un entier de 1 a 12, « échelon 1 : coefficient 100 [...]
/// échelon 12 : coefficient 133 », « attribué par l'employeur » (art. X.4.1,
/// `atelier/reference/sources/kali-1285-titres-ii-iii-x-xi-xii-20260923.md`). Hors de 1 a 12, il se refuse a la lecture
/// (`lire`) et a la saisie (`FormeDeCase::FAUTE`), en une phrase qui dit quoi faire. Une saisie le tape ou l'envoie en
/// nombre, lu par la lecture du nombre tape ; la fiche l'ecrit en nombre, et l'y relit strictement.
///
/// L'échelon d'un emploi autre qu'artistique de la CCNEAC, de 1 à 12, que l'employeur attribue : X.4.1 ; la case
/// `echelon_ccneac` de la fiche du salarié, une case du métier, que montre la fiche d'un salarié dont un minimum relevé
/// l'attend, `engagement::minima::cases_du_metier`) : ce qu'attend un minimum d'un échelon
/// (`MinimumDeLAnnexe::si_salarie`, `SiSalarie`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct EchelonCcneac(socle::grandeurs::RangDansUneGrille<12>);

/// Ce que la case de l'echelon attend.
const UN_ECHELON: &str = "un échelon, de 1 à 12";

/// La phrase d'un nombre `ecrit` hors de 1 a 12.
fn hors_des_echelons(ecrit: &str) -> String {
    format!("« {} » n'est pas un échelon de la convention : elle en compte douze, de 1 à 12. Écrivez celui que l'employeur a attribué", ecrit)
}

impl EchelonCcneac {
    /// L'echelon tape `texte`, ou la phrase qui le refuse : un texte qui ne se lit pas en nombre entier, par sa raison.
    pub fn lire(texte: &str) -> R<EchelonCcneac> {
        socle::grandeurs::RangDansUneGrille::tape(texte, UN_ECHELON, hors_des_echelons).map(EchelonCcneac)
    }

    /// Ce qui refuse `texte` ; rien pour un texte vide (la case vide s'ecrit nulle).
    pub fn faute(texte: &str) -> Option<String> {
        if texte.is_empty() {
            return None;
        }
        Self::lire(texte).err().map(|e| e.phrase)
    }
}

impl std::fmt::Display for EchelonCcneac {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Un nombre entier (dans une saisie, aussi le texte qu'une personne a tape, par la meme lecture), de 1 a 12 : sa porte.
impl<'de> Deserialize<'de> for EchelonCcneac {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        socle::grandeurs::RangDansUneGrille::lu(d, UN_ECHELON, hors_des_echelons).map(EchelonCcneac)
    }
}

impl FormeDeCase for EchelonCcneac {
    const SORTE: SorteDeCase = SorteDeCase::Chiffres;
    const FAUTE: Option<fn(&str) -> Option<String>> = Some(EchelonCcneac::faute);
}

/// LA RAISON SOCIALE DECLAREE : 60 caracteres au plus, en deux lignes de 32 coupees entre deux mots. La DSN en ecrit 60
/// (S10.G00.01.003, X [1,60] : `logiciel/donnees/formats-dsn-base.json`) ; la DPAE, deux lignes de 32 (L_RAISON_SOC_1,
/// positions 152-183, et L_RAISON_SOC_2, « Nom ou raison sociale (ligne 2) », 510-541 :
/// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 249-256 et 374-379).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct RaisonSociale(String);

impl RaisonSociale {
    pub const LONGUEUR: usize = 60;
    /// Une ligne de la DPAE.
    pub const LIGNE: usize = 32;

    /// Ses deux lignes de la DPAE (`LIGNE` chacune au plus) : la premiere aussi longue que les mots le permettent, la
    /// seconde le reste, vide quand tout tient sur la premiere ; sinon, la phrase qui dit quoi faire.
    pub fn en_deux_lignes(texte: &str) -> R<(String, String)> {
        if caracteres(texte) <= Self::LIGNE {
            return Ok((texte.to_string(), String::new()));
        }
        let c: Vec<char> = texte.chars().collect();
        let deux = (1..=Self::LIGNE).rev().find(|&i| c[i] == ' ').map(|i| (c[..i].iter().collect::<String>(), c[i + 1..].iter().collect::<String>()));
        match deux {
            Some((premiere, seconde)) if caracteres(&seconde) <= Self::LIGNE => Ok((premiere, seconde)),
            _ => Err(socle::refus!(
                "« {} » ne tient pas en deux lignes de {} caractères coupées entre deux mots, ce que la DPAE écrit (norme DPAE \
v5.3, zone « Nom ou raison sociale », lignes 1 et 2). Abrégez le mot le plus long, ou la fin",
                texte,
                Self::LIGNE
            )),
        }
    }

    /// Ce qui refuse `texte`, en une phrase qui dit quoi faire ; rien pour un texte vide.
    pub fn faute(texte: &str) -> Option<String> {
        let n = caracteres(texte);
        if n > Self::LONGUEUR {
            return Some(format!(
                "« {} » a {} caractères : une raison sociale déclarée en a {} au plus, ce que la DSN écrit (S10.G00.01.003). \
Abrégez-la",
                texte,
                n,
                Self::LONGUEUR
            ));
        }
        Self::en_deux_lignes(texte).err().map(|e| e.phrase)
    }
}

texte_borne!(@commun RaisonSociale, Officiel, "caractères");

/// L'adresse d'un document en une ligne : la voie, puis son complement quand la fiche le dit (`LigneAdresse`).
pub fn avec_complement(adresse: String, complement: Option<&str>) -> String {
    match complement.filter(|c| !c.trim().is_empty()) {
        Some(c) => format!("{}, {}", adresse, c),
        None => adresse,
    }
}

// ------------------------------------------------------------ la forme declaree

/// LES TROIS FICHES : celle de l'entreprise, d'un salarie, d'un spectacle. Une charge ou une table qui nomme une autre
/// fiche se refuse a la porte.
///
/// Fiche : entreprise, salarié ou spectacle, datée ; `routes::catalogue::Fiche`, la fiche d'une route, est une autre
/// notion, à renommer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NomDeFiche {
    Entreprise,
    Salarie,
    Spectacle,
}

impl NomDeFiche {
    /// Son nom, tel que les charges et `champs-base.json` l'ecrivent.
    pub fn nom(self) -> &'static str {
        match self {
            NomDeFiche::Entreprise => "entreprise",
            NomDeFiche::Salarie => "salarie",
            NomDeFiche::Spectacle => "spectacle",
        }
    }
}

/// LES TROIS FICHES SONT UNE LISTE QU'UNE CHARGE LIT (`nom` de `fiche`, `enregistrer-fiche`, `activer-fiche`).
impl socle::liste::ListeFermee for NomDeFiche {
    const TOUTES: &'static [NomDeFiche] = &[NomDeFiche::Entreprise, NomDeFiche::Salarie, NomDeFiche::Spectacle];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            NomDeFiche::Entreprise => "Employeur",
            NomDeFiche::Salarie => "Salarié",
            NomDeFiche::Spectacle => "Spectacle",
        })
    }
}

impl std::fmt::Display for NomDeFiche {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

/// UNE FICHE NOMMEE : l'entreprise (le fichier entier, sans cle), ou un salarie, un spectacle par la cle de sa fiche.
///
/// Fiche nommée : une fiche et ce qui la désigne : l'entreprise (le fichier entier, sans clé), un salarié ou un
/// spectacle par la clé de sa fiche. `Entreprise`, `Salarie(IdSalarie)`, `Spectacle(IdSpectacle)`, que porte une fiche
/// que l'import complète ou vise. La clé d'une sorte de fiche, `SorteDeFiche::Cle` (`()` pour l'entreprise), que
/// portent l'écriture d'une fiche, sa charge (`enregistrer-fiche`, `activer-fiche`), la fiche que la configuration
/// montre et ce que l'écriture rend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FicheNommee {
    Entreprise,
    Salarie(IdSalarie),
    Spectacle(IdSpectacle),
}

impl FicheNommee {
    /// Le nom de la fiche.
    pub fn nom(&self) -> NomDeFiche {
        match self {
            FicheNommee::Entreprise => NomDeFiche::Entreprise,
            FicheNommee::Salarie(_) => NomDeFiche::Salarie,
            FicheNommee::Spectacle(_) => NomDeFiche::Spectacle,
        }
    }
}

/// OU VIT UNE CASE A REMPLIR : la fiche Employeur, celle d'un salarie ou d'un spectacle (sa cle, et son nom tel que
/// l'ecran le dit : « NOM Prénom », le titre), ou une page de la Configuration qui n'est pas une fiche. Elle s'ecrit par
/// l'onglet qui l'ouvre (`OuRemplirEcrit`), ce que la page et la ligne de commande lisent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "OuRemplirEcrit", try_from = "OuRemplirEcrit")]
pub enum OuRemplir {
    Entreprise,
    Salarie { cle: IdSalarie, nom: String },
    Spectacle { cle: IdSpectacle, nom: String },
    Page(PageDeLaConfiguration),
}

/// Ou vit une case, ecrit : l'onglet qui l'ouvre (`fiche`, `PageDeLaConfiguration::onglet`) ; la cle et le nom d'un salarie ou d'un
/// spectacle.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OuRemplirEcrit {
    fiche: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    nom: Option<String>,
}

impl From<OuRemplir> for OuRemplirEcrit {
    fn from(ou: OuRemplir) -> OuRemplirEcrit {
        let fiche = ou.page().onglet().to_string();
        let (cle, nom) = match ou {
            OuRemplir::Salarie { cle, nom } => (Some(cle.to_string()), Some(nom)),
            OuRemplir::Spectacle { cle, nom } => (Some(cle.to_string()), Some(nom)),
            OuRemplir::Entreprise | OuRemplir::Page(_) => (None, None),
        };
        OuRemplirEcrit { fiche, cle, nom }
    }
}

impl TryFrom<OuRemplirEcrit> for OuRemplir {
    type Error = socle::echec::Echec;

    fn try_from(e: OuRemplirEcrit) -> R<OuRemplir> {
        Ok(match (PageDeLaConfiguration::de_l_onglet(&e.fiche)?, e.cle, e.nom) {
            (PageDeLaConfiguration::Salaries, Some(cle), Some(nom)) => OuRemplir::Salarie { cle: IdSalarie::try_from(cle)?, nom },
            (PageDeLaConfiguration::Spectacles, Some(cle), Some(nom)) => OuRemplir::Spectacle { cle: IdSpectacle::try_from(cle)?, nom },
            (PageDeLaConfiguration::Employeur, None, None) => OuRemplir::Entreprise,
            (p, None, None) => OuRemplir::Page(p),
            (p, _, _) => return Err(socle::refus!("{} ne se dit pas avec la clé d'une fiche.", p)),
        })
    }
}

impl OuRemplir {
    /// La fiche, quand c'en est une ; aucune pour une page de la Configuration.
    pub fn fiche(&self) -> Option<FicheNommee> {
        match self {
            OuRemplir::Entreprise => Some(FicheNommee::Entreprise),
            OuRemplir::Salarie { cle, .. } => Some(FicheNommee::Salarie(cle.clone())),
            OuRemplir::Spectacle { cle, .. } => Some(FicheNommee::Spectacle(cle.clone())),
            OuRemplir::Page(_) => None,
        }
    }

    /// De qui elle est, apres « la fiche » : « de l'employeur », « de NOM Prénom », « du spectacle X ».
    fn de_qui(&self) -> String {
        match self {
            OuRemplir::Entreprise => "de l'employeur".to_string(),
            OuRemplir::Salarie { nom, .. } => format!("de {}", nom),
            OuRemplir::Spectacle { nom, .. } => format!("du spectacle {}", nom),
            OuRemplir::Page(p) => format!("de {}", p),
        }
    }

    /// La page de la Configuration qui l'ouvre.
    pub fn page(&self) -> PageDeLaConfiguration {
        match self {
            OuRemplir::Entreprise => PageDeLaConfiguration::Employeur,
            OuRemplir::Salarie { .. } => PageDeLaConfiguration::Salaries,
            OuRemplir::Spectacle { .. } => PageDeLaConfiguration::Spectacles,
            OuRemplir::Page(p) => *p,
        }
    }

    /// L'ENDROIT EN MOTS, tel que l'ecran le montre : la page, puis le nom du salarie ou du spectacle (« Configuration ›
    /// Salariés › NOM Prénom »).
    pub fn endroit(&self) -> String {
        match self {
            OuRemplir::Salarie { nom, .. } | OuRemplir::Spectacle { nom, .. } => format!("{} › {}", self.page(), nom),
            OuRemplir::Entreprise | OuRemplir::Page(_) => self.page().to_string(),
        }
    }
}

/// LA CASE A REMPLIR : ou elle vit (`OuRemplir`), la case de la fiche (aucune : la page, ou la fiche, sans case a
/// viser), et, quand le refus la connait, la case de sa structure qui manque (`dans` : la date de la reprise des cumuls,
/// le courriel du signataire). Un refus qui manque d'elle la porte a part (`refus`), une ligne de « Pour démarrer »
/// aussi (`declarations::demarrage::Manque`) ; la route compose l'endroit en mots (`routes::fiches::CaseARemplirVue`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseARemplir {
    pub ou: OuRemplir,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub case: Option<CaseDeFiche>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dans: Option<NomDeCase>,
    /// Les autres cases que la meme phrase nomme, chacune avec son lien.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub autres: Vec<CaseARemplir>,
}

impl CaseARemplir {
    /// La case `case` de la fiche Employeur.
    pub fn de_l_entreprise(case: impl Into<CaseDeFiche>) -> CaseARemplir {
        CaseARemplir { ou: OuRemplir::Entreprise, case: Some(case.into()), dans: None, autres: Vec::new() }
    }

    /// La case `case` de la fiche du salarie `cle`, que l'ecran nomme `nom`.
    pub fn du_salarie(cle: &IdSalarie, nom: &str, case: impl Into<CaseDeFiche>) -> CaseARemplir {
        CaseARemplir { ou: OuRemplir::Salarie { cle: cle.clone(), nom: nom.to_string() }, case: Some(case.into()), dans: None, autres: Vec::new() }
    }

    /// La case `case` de la fiche du spectacle `cle`, que l'ecran nomme `nom`.
    pub fn du_spectacle(cle: &IdSpectacle, nom: &str, case: impl Into<CaseDeFiche>) -> CaseARemplir {
        CaseARemplir { ou: OuRemplir::Spectacle { cle: cle.clone(), nom: nom.to_string() }, case: Some(case.into()), dans: None, autres: Vec::new() }
    }

    /// La page `page`, sans case a viser.
    pub fn page(page: PageDeLaConfiguration) -> CaseARemplir {
        let ou = match page {
            PageDeLaConfiguration::Employeur => OuRemplir::Entreprise,
            page => OuRemplir::Page(page),
        };
        CaseARemplir { ou, case: None, dans: None, autres: Vec::new() }
    }

    /// La meme case, visee a sa case `dans`, une case de sa structure (`CaseCumulsReprise`, `CaseSignataire`...).
    pub fn a_la_case(self, dans: impl Into<NomDeCase>) -> CaseARemplir {
        CaseARemplir { dans: Some(dans.into()), ..self }
    }

    /// La meme case, et `autre`, que la meme phrase nomme aussi.
    pub fn et(mut self, autre: CaseARemplir) -> CaseARemplir {
        self.autres.push(autre);
        self
    }

    /// CETTE CASE EST VIDE, ET L'ACTE L'EXIGE : le refus la nomme comme la page la montre (`cases_des_fiches`), dit de qui,
    /// et la porte a part, ou la route mene. La seule fabrique d'un manque de fiche qui n'a pas de phrase a lui.
    #[track_caller]
    pub fn manque(self) -> socle::echec::Echec {
        let (Some(fiche), Some(case)) = (self.ou.fiche(), self.case) else {
            let phrase = format!("Il reste à remplir {}.", self.ou.endroit());
            return self.refus(socle::echec::Classe::Manque, phrase);
        };
        let (case, dans, libelle) = match crate::cases_des_fiches::telle_que_montree(fiche.nom(), case, self.dans) {
            Ok(x) => x,
            Err(e) => return e,
        };
        let ou = match &self.ou {
            OuRemplir::Page(_) => format!("dans {}", self.ou.endroit()),
            fiche => format!("à la fiche {}", fiche.de_qui()),
        };
        CaseARemplir { ou: self.ou, case: Some(case), dans, autres: self.autres }.refus(socle::echec::Classe::Manque, socle::mots!("Il manque « {} » {}.", libelle, ou))
    }

    /// LE REFUS QUI MANQUE DE CETTE CASE : sa classe, sa phrase (ce qui manque, et seulement cela), et la case a part
    /// (`socle::echec::APart::forme`), que la route rend avec l'endroit en mots.
    #[track_caller]
    pub fn refus(self, classe: socle::echec::Classe, phrase: impl Into<String>) -> socle::echec::Echec {
        socle::echec::Echec { a_part: Some(socle::echec::APart::forme(self)), ..socle::echec::erreur(classe, phrase) }
    }
}

/// CE QUI SE REMPLIT SUR UNE PAGE : une fiche, ou une structure d'une fiche, qui sait dire ou se remplit chacune de ses
/// cases. Une case ne s'exige que d'elle (`Lue::exigee`) : un refus qui manque d'une case ne peut pas naitre sans la
/// nommer ni sans y mener.
pub trait QuiSeRemplit {
    /// Ses cases.
    type Case;

    /// Ou se remplit sa case `case`.
    fn a_remplir(&self, case: Self::Case) -> CaseARemplir;
}

impl<F: QuiSeRemplit> QuiSeRemplit for &F {
    type Case = F::Case;
    fn a_remplir(&self, case: F::Case) -> CaseARemplir {
        (**self).a_remplir(case)
    }
}

impl QuiSeRemplit for ChampsEntreprise {
    type Case = CaseEntreprise;
    fn a_remplir(&self, case: CaseEntreprise) -> CaseARemplir {
        CaseARemplir::de_l_entreprise(case)
    }
}

impl QuiSeRemplit for FicheSalarie {
    type Case = CaseSalarie;
    fn a_remplir(&self, case: CaseSalarie) -> CaseARemplir {
        let nom = match self.nomme() {
            Some(n) => n,
            None => self.id.to_string(),
        };
        CaseARemplir::du_salarie(&self.id, &nom, case)
    }
}

impl QuiSeRemplit for SalarieDuContrat {
    type Case = CaseSalarie;
    fn a_remplir(&self, case: CaseSalarie) -> CaseARemplir {
        self.fiche.a_remplir(case)
    }
}

impl QuiSeRemplit for Spectacle {
    type Case = CaseSpectacle;
    fn a_remplir(&self, case: CaseSpectacle) -> CaseARemplir {
        let nom = match self.titre.remplie() {
            Some(t) => t.to_string(),
            None => self.cle.to_string(),
        };
        CaseARemplir::du_spectacle(&self.cle, &nom, case)
    }
}

/// CELUI QUI SIGNE pour la compagnie, une structure de la fiche Employeur.
pub struct LeSignataire;

impl QuiSeRemplit for LeSignataire {
    type Case = CaseSignataire;
    fn a_remplir(&self, case: CaseSignataire) -> CaseARemplir {
        CaseARemplir::de_l_entreprise(CaseEntreprise::Signataire).a_la_case(case)
    }
}

/// CELUI QUE LES ORGANISMES CONTACTENT, une structure de la fiche Employeur.
pub struct LeContactDsn;

impl QuiSeRemplit for LeContactDsn {
    type Case = CaseDeclarantDsn;
    fn a_remplir(&self, case: CaseDeclarantDsn) -> CaseARemplir {
        CaseARemplir::de_l_entreprise(CaseEntreprise::DeclarantDsn).a_la_case(case)
    }
}

/// LE COMPTE DE LA COMPAGNIE, une structure de la fiche Employeur.
pub struct LaBanque;

impl QuiSeRemplit for LaBanque {
    type Case = CaseBanque;
    fn a_remplir(&self, case: CaseBanque) -> CaseARemplir {
        CaseARemplir::de_l_entreprise(CaseEntreprise::Banque).a_la_case(case)
    }
}

/// UN AUTRE ETABLISSEMENT DE LA COMPAGNIE : sa ligne de la fiche Employeur.
impl QuiSeRemplit for Etablissement {
    type Case = CaseEtablissement;
    fn a_remplir(&self, case: CaseEtablissement) -> CaseARemplir {
        CaseARemplir::de_l_entreprise(CaseEntreprise::Etablissements).a_la_case(case)
    }
}

/// LE NOM D'UNE CASE DECLAREE HORS DES PIECES : un champ d'une fiche ou une case d'une structure, tel que sa forme
/// l'ecrit. Il ne se fabrique que de la forme (`Declaree`, les cles d'une fiche : `CaseSalarie`, `CaseEntreprise`...) ;
/// un texte ne devient un nom de case qu'a la porte, contre la forme (`NomDeCase::lire`), et un nom que la forme ne
/// declare pas s'y refuse. UNE CASE D'UNE PIECE N'EN EST PAS UNE : elle est une `CaseDePiece`, que `fiche!` separe a la
/// declaration.
///
/// Case : un champ d'une fiche ; `engagement::ligne::Case` (un `Option<Decimal>`) est mal nommé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NomDeCase(&'static str);

impl NomDeCase {
    /// LA LIGNE DE L'HISTOIRE D'UNE FICHE (`historique`, la ligne de `champs-base.json` qui n'est pas une case) : ce que la route compose
    /// des listes datees ; elle ne se saisit pas et n'est pas une case de la forme.
    pub const HISTORIQUE: NomDeCase = NomDeCase("historique");

    /// Le nom, tel que le fichier et la page l'ecrivent.
    pub fn nom(self) -> &'static str {
        self.0
    }

    /// LE NOM `texte` parmi les cases `declarees` (un niveau de la forme), s'il y est.
    pub fn parmi(declarees: &[Declaree], texte: &str) -> Option<NomDeCase> {
        declarees.iter().map(|d| d.cle).find(|c| c.0 == texte)
    }

    /// LE NOM `texte`, s'il est celui d'une case qu'une fiche declare hors de ses pieces (a tout niveau) ou la ligne de
    /// l'histoire : la seule lecture d'un nom de case. Le nom d'une case d'une piece n'en est pas un (`CaseDePiece::lire`).
    pub fn lire(texte: &str) -> Option<NomDeCase> {
        fn dans(d: &[Declaree], texte: &str) -> Option<NomDeCase> {
            NomDeCase::parmi(d, texte).or_else(|| d.iter().find_map(|x| dans(&x.cases, texte)))
        }
        if texte == NomDeCase::HISTORIQUE.0 {
            return Some(NomDeCase::HISTORIQUE);
        }
        [ChampsEntreprise::cases(), ChampsSalarie::cases(), ChampsSpectacle::cases()].iter().flatten().find_map(|d| match d.cle {
            CaseDeFiche::Case(n) if n.0 == texte => Some(n),
            CaseDeFiche::Case(_) | CaseDeFiche::Piece(_) => dans(&d.cases, texte),
        })
    }
}

/// UNE CASE D'UNE PIECE (`PieceFermee`), telle que `fiche!` la separe a la declaration : elle n'est pas un `NomDeCase`.
/// Sa piece est celle que sa forme lui donne (`CaseDePiece::piece`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CaseDePiece {
    Salarie(CasePieceSalarie),
    Entreprise(CasePieceEntreprise),
}

impl CaseDePiece {
    /// Son nom, tel que le fichier et la page l'ecrivent.
    pub fn nom(self) -> &'static str {
        match self {
            CaseDePiece::Salarie(c) => c.nom(),
            CaseDePiece::Entreprise(c) => c.nom(),
        }
    }

    /// La piece ou sa forme la range.
    pub fn piece(self) -> Piece {
        match self {
            CaseDePiece::Salarie(c) => c.piece(),
            CaseDePiece::Entreprise(c) => c.piece(),
        }
    }

    /// LE NOM `texte`, s'il est celui d'une case d'une piece : la seule lecture d'une case de piece d'un texte.
    pub fn lire(texte: &str) -> Option<CaseDePiece> {
        let salarie = CasePieceSalarie::TOUTES.iter().map(|c| CaseDePiece::Salarie(*c));
        let entreprise = CasePieceEntreprise::TOUTES.iter().map(|c| CaseDePiece::Entreprise(*c));
        salarie.chain(entreprise).find(|c| c.nom() == texte)
    }
}

impl From<CasePieceSalarie> for CaseDePiece {
    fn from(c: CasePieceSalarie) -> CaseDePiece {
        CaseDePiece::Salarie(c)
    }
}

impl From<CasePieceEntreprise> for CaseDePiece {
    fn from(c: CasePieceEntreprise) -> CaseDePiece {
        CaseDePiece::Entreprise(c)
    }
}

impl From<CasePieceSalarie> for CaseDeFiche {
    fn from(c: CasePieceSalarie) -> CaseDeFiche {
        CaseDeFiche::Piece(c.into())
    }
}

impl From<CasePieceEntreprise> for CaseDeFiche {
    fn from(c: CasePieceEntreprise) -> CaseDeFiche {
        CaseDeFiche::Piece(c.into())
    }
}

impl std::fmt::Display for CaseDePiece {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

/// UNE CASE D'UNE FICHE, de ses pieces ou non : ce que la mecanique de toutes les cases (la table `champs-base.json`, la
/// saisie case par case, l'ecriture datee, l'historique) nomme sans la lire par son nom. Une lecture qui nomme sa case
/// prend un `NomDeCase`, ou une `CaseDePiece`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CaseDeFiche {
    Case(NomDeCase),
    Piece(CaseDePiece),
}

impl CaseDeFiche {
    /// Son nom, tel que le fichier et la page l'ecrivent.
    pub fn nom(self) -> &'static str {
        match self {
            CaseDeFiche::Case(n) => n.nom(),
            CaseDeFiche::Piece(p) => p.nom(),
        }
    }

    /// Sa piece ; `None` : elle n'est dans aucune, tout calcul la lit.
    pub fn piece(self) -> Option<Piece> {
        match self {
            CaseDeFiche::Case(_) => None,
            CaseDeFiche::Piece(p) => Some(p.piece()),
        }
    }

    /// LE NOM `texte`, s'il est celui d'une case qu'une fiche declare, d'une piece ou non.
    pub fn lire(texte: &str) -> Option<CaseDeFiche> {
        NomDeCase::lire(texte).map(CaseDeFiche::Case).or_else(|| CaseDePiece::lire(texte).map(CaseDeFiche::Piece))
    }
}

impl From<NomDeCase> for CaseDeFiche {
    fn from(n: NomDeCase) -> CaseDeFiche {
        CaseDeFiche::Case(n)
    }
}

impl From<&CaseDeFiche> for CaseDeFiche {
    fn from(c: &CaseDeFiche) -> CaseDeFiche {
        *c
    }
}

impl From<CaseDePiece> for CaseDeFiche {
    fn from(p: CaseDePiece) -> CaseDeFiche {
        CaseDeFiche::Piece(p)
    }
}

impl std::fmt::Display for CaseDeFiche {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.nom())
    }
}

impl Serialize for CaseDeFiche {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

/// A la porte : un nom que la forme ne declare pas se refuse.
impl<'de> Deserialize<'de> for CaseDeFiche {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        CaseDeFiche::lire(&t).ok_or_else(|| serde::de::Error::custom(format!("la case « {} » n'existe dans aucune fiche", t)))
    }
}

impl From<&NomDeCase> for NomDeCase {
    fn from(n: &NomDeCase) -> NomDeCase {
        *n
    }
}

impl std::fmt::Display for NomDeCase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl Serialize for NomDeCase {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

/// A la porte : un nom que la forme ne declare pas se refuse.
impl<'de> Deserialize<'de> for NomDeCase {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = String::deserialize(d)?;
        NomDeCase::lire(&t).ok_or_else(|| serde::de::Error::custom(format!("la case « {} » n'existe dans aucune fiche", t)))
    }
}

/// Le nom d'une cle de la forme : `r#type` s'ecrit `type`.
fn nom_ecrit(cle: &'static str) -> NomDeCase {
    match cle.strip_prefix("r#") {
        Some(reste) => NomDeCase(reste),
        None => NomDeCase(cle),
    }
}

/// LES CLES D'UNE FORME (`fiche!`, `cases!`) : une variante par case, qui donne son nom tel qu'il s'ecrit (`NomDeCase`).
macro_rules! cles {
    ($cles:ident { $( $var:ident = $ecrit:literal ),* $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $cles {
            $( $var, )*
        }

        impl $cles {
            pub const TOUTES: &'static [$cles] = &[$( $cles::$var, )*];
        }

        impl From<$cles> for NomDeCase {
            fn from(c: $cles) -> NomDeCase {
                match c {
                    $( $cles::$var => NomDeCase($ecrit), )*
                }
            }
        }

        impl From<$cles> for CaseDeFiche {
            fn from(c: $cles) -> CaseDeFiche {
                CaseDeFiche::Case(c.into())
            }
        }
    };
}

/// CE QU'UNE CASE DECLARE, pour le test qui la confronte a `champs-base.json` : ses valeurs (un choix) et ses cases (une
/// structure) ; pour la saisie, la faute que son type refuse (`FormeDeCase::FAUTE`). Sa cle : le nom d'une case d'une
/// structure, ou la case d'une fiche (`CaseDeFiche`, de ses pieces ou non).
#[derive(Debug, Clone)]
pub struct Declaree<K = NomDeCase> {
    pub cle: K,
    pub valeurs: &'static [&'static str],
    pub cases: Vec<Declaree>,
    pub faute: Option<fn(&str) -> Option<String>>,
    /// La borne de son texte et ce qu'elle compte (`texte_borne!`), que l'aide de sa ligne de `champs-base.json` dit.
    pub longueur: Option<(usize, &'static str)>,
    /// La forme que son type donne a un texte saisi (`FormeDeCase::RANGER`), que `rangee` applique.
    pub ranger: Option<fn(&str) -> String>,
    /// Sa sorte (`FormeDeCase::SORTE`) : ce que sa valeur est.
    pub sorte: SorteDeCase,
}

impl<K> Declaree<K> {
    /// LE TEXTE SAISI `texte` RANGE DANS LA FORME DU TYPE DE LA CASE (`FormeDeCase::RANGER`, le seul endroit qui dit
    /// comment une saisie se range), avant tout controle et toute ecriture : ce qui s'ecrit est ce que son lecteur relit.
    /// La seule porte d'une case saisie l'applique, celle d'un changement de case (`nulle_ou_dite`, par laquelle
    /// `FicheSaisie::lire_cases` lit chaque case) ; rien pour un type qui lit son texte tel quel.
    pub fn rangee(&self, texte: &str) -> Option<String> {
        self.ranger.map(|r| r(texte))
    }

    /// Une case de son type, ou d'une structure qu'il porte, range-t-elle sa saisie ?
    fn range(&self) -> bool {
        self.ranger.is_some() || self.cases.iter().any(Declaree::range)
    }
}

/// LA SAISIE D'UN CHANGEMENT DE CASE DE TYPE `T`, RANGEE : le texte au chemin `chemin` (les cles qui y menent sous la
/// case) prend la forme du type de sa case (`Declaree::rangee`).
fn rangee_au_chemin(case: &Declaree, chemin: &[String], texte: &str) -> Option<String> {
    match chemin.split_first() {
        None => case.rangee(texte),
        Some((cle, reste)) => case.cases.iter().find(|d| d.cle.nom() == cle).and_then(|d| rangee_au_chemin(d, reste, texte)),
    }
}

/// LA SORTE D'UNE CASE DE FICHE : ce que sa valeur est, que le type de la case dit (`FormeDeCase::SORTE`), et lui seul.
/// Elle dit comment la case se saisit et se montre (la route `fiche` en tire sa forme, `routes::fiches`) et ce que la
/// table des fiches en verifie (`declarations::champs`). Un texte libre (`String`) ne dit que `Texte` : ce que la table
/// des fiches dit de plus de lui (des chiffres, un texte declare, du HTML colle) est sa ligne (`cases_des_fiches::SorteDeTexte`),
/// faute d'un type qui le tienne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteDeCase {
    /// Un texte de toute ecriture.
    Texte,
    /// UN TEXTE DECLARE : en majuscules sans accents, ce que les formats a largeur fixe (AEM, DPAE, DSN) ecrivent.
    Officiel,
    /// Des chiffres seulement (un identifiant).
    Chiffres,
    /// Une adresse de courriel.
    Courriel,
    /// Du HTML colle depuis une messagerie (la signature des courriels) : le moteur le nettoie a l'ecriture et a l'ecran
    /// (`envois::signature_courriel::nettoyer`), et n'en verifie que le poids.
    Html,
    /// Un jour (AAAA-MM-JJ).
    Jour,
    /// Un mois (AAAA-MM).
    Mois,
    /// Un moment (un jour et une heure).
    Moment,
    /// Un montant, en euros.
    Montant,
    /// Un taux, en pourcent.
    Taux,
    /// Un nombre (des jours, des heures, un compte).
    Nombre,
    /// Une valeur d'une liste fermee : celle de son type (`FormeDeCase::VALEURS`), ou celle que la table des fiches dit.
    Choix,
    /// Un pays, par son code ISO a deux lettres.
    Pays,
    /// Un code risque AT/MP de l'arrete de l'annee.
    CodeRisque,
    /// Oui ou non.
    OuiNon,
    /// Une structure (des cases, ou une liste).
    Structure,
}

impl SorteDeCase {
    /// Ce que la description des fiches en dit (`droit::cases_des_fiches::Description`).
    pub fn libelle(self) -> &'static str {
        match self {
            SorteDeCase::Texte => "texte libre",
            SorteDeCase::Officiel => "MAJUSCULES SANS ACCENTS (format déclaratif à largeur fixe)",
            SorteDeCase::Chiffres => "chiffres uniquement",
            SorteDeCase::Courriel => "adresse de courriel",
            SorteDeCase::Html => "du HTML collé, nettoyé par le moteur, 150 Ko au plus",
            SorteDeCase::Jour => "JJ/MM/AAAA ou AAAA-MM-JJ",
            SorteDeCase::Mois => "AAAA-MM",
            SorteDeCase::Moment => "un jour et une heure",
            SorteDeCase::Montant => "un montant en euros",
            SorteDeCase::Taux => "un taux en pourcent",
            SorteDeCase::Nombre => "un nombre",
            SorteDeCase::Choix => "une valeur de la liste",
            SorteDeCase::Pays => "un pays de la liste (code ISO à deux lettres)",
            SorteDeCase::CodeRisque => "un code risque AT/MP de l'arrêté de l'année",
            SorteDeCase::OuiNon => "oui ou non",
            SorteDeCase::Structure => "sous-objet ou liste : édition libre",
        }
    }
}

/// La forme d'un type de case.
pub trait FormeDeCase {
    /// SA SORTE (`SorteDeCase`) : ce que sa valeur est, que chaque type de case dit, sans valeur d'office.
    const SORTE: SorteDeCase;
    /// Les valeurs d'un choix ; aucune hors d'un choix.
    const VALEURS: &'static [&'static str] = &[];
    /// Ce que le type refuse d'un texte saisi, en une phrase qui dit quoi corriger (`LigneAdresse`) ; rien d'ordinaire.
    const FAUTE: Option<fn(&str) -> Option<String>> = None;
    /// La borne d'un texte declare (`texte_borne!`) et ce qu'elle compte ; aucune d'ordinaire.
    const LONGUEUR: Option<(usize, &'static str)> = None;
    /// La forme que le type donne a un texte saisi avant de le lire (`Declaree::rangee`) : sans ses blancs de bord, en
    /// capitales ; aucune d'ordinaire (le texte se lit tel quel).
    const RANGER: Option<fn(&str) -> String> = None;
    /// Les cases d'une structure ; aucune hors d'une structure.
    fn cases() -> Vec<Declaree> {
        Vec::new()
    }
    /// SES PARTIES SE DISENT UNE A UNE : un changement ne nomme que celles qui changent, les autres gardent leur valeur
    /// (`Changements::lire`). Aucune d'ordinaire : une valeur dont les parties ne valent qu'ensemble (un taux et sa date
    /// d'effet, un numero ou son absence) se dit entiere.
    const PARTIES_SEPAREES: bool = false;
}

fn declaree<T: FormeDeCase>(cle: &'static str) -> Declaree {
    Declaree { cle: nom_ecrit(cle), valeurs: T::VALEURS, cases: T::cases(), faute: T::FAUTE, longueur: T::LONGUEUR, ranger: T::RANGER, sorte: T::SORTE }
}

/// La case d'une fiche, hors de ses pieces.
fn declaree_de_fiche<T: FormeDeCase>(cle: &'static str) -> Declaree<CaseDeFiche> {
    Declaree { cle: CaseDeFiche::Case(nom_ecrit(cle)), valeurs: T::VALEURS, cases: T::cases(), faute: T::FAUTE, longueur: T::LONGUEUR, ranger: T::RANGER, sorte: T::SORTE }
}

/// La case d'une piece d'une fiche.
fn declaree_de_piece<T: FormeDeCase>(cle: CaseDePiece) -> Declaree<CaseDeFiche> {
    Declaree { cle: CaseDeFiche::Piece(cle), valeurs: T::VALEURS, cases: T::cases(), faute: T::FAUTE, longueur: T::LONGUEUR, ranger: T::RANGER, sorte: T::SORTE }
}

impl FormeDeCase for String {
    const SORTE: SorteDeCase = SorteDeCase::Texte;
}
impl FormeDeCase for bool {
    const SORTE: SorteDeCase = SorteDeCase::OuiNon;
}

/// CE QUE DIT UNE CASE A COCHER (`SorteDeCase::OuiNon`, dessinee en case a cocher) : cochee, oui ; pas cochee, non. Une
/// case qu'on voit n'est pas une absence (Leandre, 05/12/2026 : « une case qu'on voit, c'est pas une absence ») : decochee,
/// elle n'ecrit rien, et ce vide dit non, celui d'une fiche ecrite avant comme celui d'aujourd'hui. Un oui-non ne manque
/// donc jamais a un calcul. Le vide d'une case que le moteur pre-remplit dit ce qu'il prend (`prerempli` de la route).
pub fn cochee(case: Option<bool>) -> bool {
    case == Some(true)
}
impl FormeDeCase for Jour {
    const SORTE: SorteDeCase = SorteDeCase::Jour;
}
impl FormeDeCase for Mois {
    const SORTE: SorteDeCase = SorteDeCase::Mois;
}
impl FormeDeCase for usize {
    const SORTE: SorteDeCase = SorteDeCase::Nombre;
}
impl FormeDeCase for socle::compte::Compte {
    const SORTE: SorteDeCase = SorteDeCase::Nombre;
}
// Une grandeur s'ecrit en nombre (`ecrit::nombre_json` : l'attribut de sa case dans une structure, son
// `socle::ecriture::EcritureDeCase` en case d'une fiche) ; tapee, elle se lit a la porte de la route qui ecrit la fiche
// (`socle::grandeurs::lu::tapee`).
impl FormeDeCase for Taux {
    const SORTE: SorteDeCase = SorteDeCase::Taux;
}
impl FormeDeCase for Montant {
    const SORTE: SorteDeCase = SorteDeCase::Montant;
}
impl FormeDeCase for JoursOuvrables {
    const SORTE: SorteDeCase = SorteDeCase::Nombre;
}
impl FormeDeCase for HeuresParUnite {
    const SORTE: SorteDeCase = SorteDeCase::Nombre;
}
impl FormeDeCase for Heures {
    const SORTE: SorteDeCase = SorteDeCase::Nombre;
}
impl FormeDeCase for socle::grandeurs::HeuresSupplementaires {
    const SORTE: SorteDeCase = SorteDeCase::Nombre;
}
impl FormeDeCase for Cachets {
    const SORTE: SorteDeCase = SorteDeCase::Nombre;
}
impl FormeDeCase for socle::paris::Moment {
    const SORTE: SorteDeCase = SorteDeCase::Moment;
}
/// Un niveau de garantie se choisit parmi ceux que le bareme sante de la convention dit (la ligne de sa case).
impl FormeDeCase for crate::forme_bareme::NiveauDeGarantie {
    const SORTE: SorteDeCase = SorteDeCase::Choix;
}
impl FormeDeCase for crate::bareme::CodeRisqueAt {
    const SORTE: SorteDeCase = SorteDeCase::CodeRisque;
    const FAUTE: Option<fn(&str) -> Option<String>> = Some(crate::bareme::CodeRisqueAt::faute);
    const RANGER: Option<fn(&str) -> String> = Some(crate::bareme::CodeRisqueAt::rangee);
}
impl FormeDeCase for socle::paris::HeureDuJour {
    const SORTE: SorteDeCase = SorteDeCase::Texte;
    const FAUTE: Option<fn(&str) -> Option<String>> = Some(socle::paris::HeureDuJour::faute);
    const RANGER: Option<fn(&str) -> String> = Some(socle::paris::HeureDuJour::rangee);
}
impl FormeDeCase for socle::pays::CodePays {
    const SORTE: SorteDeCase = SorteDeCase::Pays;
    const FAUTE: Option<fn(&str) -> Option<String>> = Some(socle::pays::CodePays::faute);
    const RANGER: Option<fn(&str) -> String> = Some(socle::pays::CodePays::rangee);
}
impl FormeDeCase for socle::pays::PaysHorsDuSystemePostal {
    const SORTE: SorteDeCase = SorteDeCase::Pays;
    const FAUTE: Option<fn(&str) -> Option<String>> = Some(socle::pays::PaysHorsDuSystemePostal::faute);
    const RANGER: Option<fn(&str) -> String> = Some(socle::pays::CodePays::rangee);
}
/// Une liste (des jours de la semaine, des etablissements) est une structure.
impl<T: FormeDeCase> FormeDeCase for Vec<T> {
    const SORTE: SorteDeCase = SorteDeCase::Structure;
    const VALEURS: &'static [&'static str] = T::VALEURS;
    const RANGER: Option<fn(&str) -> String> = T::RANGER;
    fn cases() -> Vec<Declaree> {
        T::cases()
    }
}

/// UN CHOIX (`SorteDeCase::Choix`) : une valeur de la liste, ecrite telle quelle. La ligne vide d'une
/// liste est une case vide (nulle), pas une valeur.
macro_rules! choix {
    ($(#[$m:meta])* pub enum $nom:ident { $( $(#[$vm:meta])* $var:ident = $txt:literal ),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub enum $nom { $( $(#[$vm])* #[serde(rename = $txt)] $var ),* }
        impl $nom {
            pub fn as_str(&self) -> &'static str {
                match self { $( $nom::$var => $txt ),* }
            }
            /// Le choix dont le code est `code`, s'il est de la liste.
            pub fn du_code(code: &str) -> Option<$nom> {
                match code { $( $txt => Some($nom::$var), )* _ => None }
            }
        }
        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
        impl AsRef<str> for $nom {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }
        impl FormeDeCase for $nom {
            const SORTE: SorteDeCase = SorteDeCase::Choix;
            const VALEURS: &'static [&'static str] = &[$($txt),*];
        }
        impl Choix for $nom {
            fn code(&self) -> &'static str {
                self.as_str()
            }
        }
    };
}

/// UNE STRUCTURE DE CASES : chacune un `Option` (`Lue`), une cle inconnue refusee. Ses `notes` (d'une fiche datee) ne sont pas des
/// cases : des textes qui ne se datent pas, que la fiche porte tels qu'ecrits.
///
/// AVEC SES CLES (`cles`) : chaque case dit sa variante, son type, son nom ecrit et son champ
/// (`Iban(String) = "iban" => iban`), comme les changements de la carte (`engagement::carte::Changement`).
macro_rules! cases {
    ($(#[$m:meta])* pub struct $nom:ident, cles $cles:ident, parties separees { $( $(#[$fm:meta])* $var:ident ( $t:ty ) = $ecrit:literal => $champ:ident ),* $(,)? }) => {
        cles! { $cles { $( $var = $ecrit ),* } }
        cases! { @ecrites [true] $(#[$m])* pub struct $nom { $( $(#[$fm])* $champ : $t = $ecrit ),* } }
    };
    ($(#[$m:meta])* pub struct $nom:ident, cles $cles:ident { $( $(#[$fm:meta])* $var:ident ( $t:ty ) = $ecrit:literal => $champ:ident ),* $(,)? }) => {
        cles! { $cles { $( $var = $ecrit ),* } }
        cases! { @ecrites [false] $(#[$m])* pub struct $nom { $( $(#[$fm])* $champ : $t = $ecrit ),* } }
    };
    (@ecrites [$separees:literal] $(#[$m:meta])* pub struct $nom:ident { $( $(#[$fm:meta])* $champ:ident : $t:ty = $ecrit:literal ),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $nom {
            $( $(#[$fm])* #[serde(rename = $ecrit, skip_serializing_if = "Option::is_none")] pub $champ: Option<$t>, )*
        }
        impl FormeDeCase for $nom {
            const SORTE: SorteDeCase = SorteDeCase::Structure;
            const PARTIES_SEPAREES: bool = $separees;
            fn cases() -> Vec<Declaree> {
                vec![$(declaree::<$t>($ecrit)),*]
            }
        }
        impl $nom {
            /// Aucune case n'y est ecrite.
            pub fn est_vide(&self) -> bool {
                true $(&& self.$champ.is_none())*
            }

            /// Les cases que `autre` dit remplacent les siennes.
            pub fn par_dessus(&mut self, autre: &$nom) {
                $( if autre.$champ.is_some() {
                    self.$champ = autre.$champ.clone();
                } )*
            }
        }
    };
    ($(#[$m:meta])* pub struct $nom:ident { $( $(#[$fm:meta])* $champ:ident : $t:ty ),* $(,)? } $( notes { $( $(#[$nm:meta])* $note:ident ),* $(,)? } )?) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $nom {
            $( $(#[$fm])* #[serde(skip_serializing_if = "Option::is_none")] pub $champ: Option<$t>, )*
            $( $( $(#[$nm])* #[serde(skip_serializing_if = "Option::is_none")] pub $note: Option<String>, )* )?
        }
        impl FormeDeCase for $nom {
            const SORTE: SorteDeCase = SorteDeCase::Structure;
            fn cases() -> Vec<Declaree> {
                vec![$(declaree::<$t>(stringify!($champ))),*]
            }
        }
        impl $nom {
            /// Les cles de ses notes : des textes qui ne sont pas des cases.
            pub const NOTES: &'static [&'static str] = &[$($( stringify!($note) ),*)?];

            /// Aucune case n'y est ecrite.
            pub fn est_vide(&self) -> bool {
                true $(&& self.$champ.is_none())*
            }

            /// Les cases que `autre` dit remplacent les siennes ; ses notes restent.
            pub fn par_dessus(&mut self, autre: &$nom) {
                $( if autre.$champ.is_some() {
                    self.$champ = autre.$champ.clone();
                } )*
            }

            /// Les memes cases, sans ses notes.
            pub fn sans_notes(self) -> $nom {
                $nom { $( $( $note: None, )* )? ..self }
            }
        }
    };
}

/// LES PIECES D'UNE FICHE : les cases qu'un seul genre de calcul lit, et que seul un calcul qui tient la cle de la piece
/// ouvre (`PieceFermee`). Ce que la fiche montre se deduit d'elles (`routes::fiches::montres`) : une piece que la
/// compagnie, ou le salarie, n'ouvre jamais ne pose aucune question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Piece {
    /// Les cases d'un salarie au mois, et celles de l'entreprise que seul son calcul lit : seul le calcul d'un engagement
    /// paye au mois les ouvre (`natures::AuMois`).
    Permanent,
    /// Les cases d'une compagnie qui emploie des permanents : seule la case « emploie des permanents » cochee les ouvre
    /// (`EmploieDesPermanents`).
    EmploieDesPermanents,
    /// Les cases que seule une grille qui vise le metier d'un engagement lit (`minima::ParLaGrille`) : celles du salarie, et la
    /// jauge de la salle de l'annexe I, a l'entreprise.
    Metier,
    /// La representation du personnel : seul un effectif qui laisse un comite exister l'ouvre
    /// (`contexte::UnCsePossible`).
    Cse,
    /// L'exemption de la CASC-SVP : seule une compagnie d'au moins cinquante salaries dotee d'un comite l'ouvre
    /// (`ExemptionCasc`).
    Casc,
    /// Les cumuls de l'annee qu'un ancien logiciel avait faits : seule une paie que la compagnie a reprise de lui
    /// l'ouvre (`RepriseDesCumuls`).
    Reprise,
}

/// LA CLE DE LA REPRISE DES CUMULS DE L'ANNEE (`ChampsSalarie::reprise`) : ce que l'ancien logiciel avait cumule dans
/// l'annee civile et que ses pieces ne disent pas (la deduction forfaitaire specifique deja pratiquee, les heures
/// supplementaires du contingent, le net des heures en plus deja exonere d'impot). Seule une paie reprise d'un ancien
/// logiciel la donne (`engagement::importe`, la paie versee d'un engagement importe) : la paie d'ici ne la donne pas.
///
/// A la difference des autres cles, qui naissent ici d'un fait que `droit` tient, son constructeur est public : la paie
/// reprise vit au-dessus de `droit` (`engagement::importe::PaieVersee`), et rien dans la structure ne reserve l'appel a
/// celui qui la lit. L'appelle `engagement::importe::PaieVersee::reprise_des_cumuls`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepriseDesCumuls(());

impl RepriseDesCumuls {
    /// La cle que donne une paie reprise d'un ancien logiciel.
    pub fn d_une_paie_reprise() -> RepriseDesCumuls {
        RepriseDesCumuls(())
    }
}

/// LA CLE DE L'EXEMPTION DE LA CASC-SVP (`ChampsEntreprise::exemption_casc`) : « les entreprises d'au moins 50 salariés
/// qui disposent d'un comité social et économique » (3090, art. 4.22 B,
/// `atelier/reference/sources/kali-3090-titres-iv-v-sante-20260923.md`) ; seules les cles de l'effectif
/// (`contexte::CinquanteSalaries`, `contexte::UnCsePossible`) et un comite dit la donnent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExemptionCasc(());

/// LA CLE DES CASES D'UNE COMPAGNIE QUI EMPLOIE DES PERMANENTS (`ChampsEntreprise::avec_permanents`) : seule sa case
/// « emploie des permanents », cochee a la date lue, la donne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmploieDesPermanents(());

/// UNE PIECE FERMEE : ses cases (`C`) ne se lisent qu'avec sa cle (`K`), qu'un calcul ne tient que s'il est celui qui
/// les lit (`natures::AuMois` : la nature d'un engagement paye au mois). Une case rangee ici et lue par un calcul qui
/// n'a pas la cle ne compile pas.
pub struct PieceFermee<C, K> {
    cases: C,
    cle: std::marker::PhantomData<fn() -> K>,
}

impl<C, K> PieceFermee<C, K> {
    fn de(cases: C) -> Self {
        PieceFermee { cases, cle: std::marker::PhantomData }
    }

    /// Ses cases, a qui tient sa cle.
    pub fn ouvrir(&self, _cle: &K) -> &C {
        &self.cases
    }

    /// Ses cases a changer, a qui tient sa cle.
    pub fn ouvrir_mut(&mut self, _cle: &K) -> &mut C {
        &mut self.cases
    }
}

impl<C: Default, K> Default for PieceFermee<C, K> {
    fn default() -> Self {
        PieceFermee::de(C::default())
    }
}

impl<C: Clone, K> Clone for PieceFermee<C, K> {
    fn clone(&self) -> Self {
        PieceFermee::de(self.cases.clone())
    }
}

impl<C: PartialEq, K> PartialEq for PieceFermee<C, K> {
    fn eq(&self, autre: &Self) -> bool {
        self.cases == autre.cases
    }
}

impl<C: std::fmt::Debug, K> std::fmt::Debug for PieceFermee<C, K> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.cases.fmt(f)
    }
}


/// UNE FICHE DATEE : ses champs a un jour (`$plate`), et la fiche telle qu'ecrite (`$datee`), chaque champ une liste
/// datee ; `au` lit l'une dans l'autre, la valeur en vigueur de chaque champ (`valeur_au`).
///
/// SES PIECES (`pieces`) : les cases que seul un calcul qui tient leur cle lit, rangees chacune dans sa piece
/// (`PieceFermee`), qui ne s'ouvre que par elle. Le fichier, lui, reste a plat : une case d'une piece s'y ecrit comme
/// toute autre, et la forme qui la nomme (`Changement`, `Cases`, la liste datee) aussi. Ce que la fiche montre se deduit
/// de la piece de chaque case (`CaseDeFiche::piece`).
///
/// SES CLES SONT SEPAREES : celles des cases hors des pieces (`cles`, un `NomDeCase` chacune), celles des cases des
/// pieces (`pieces $pcles`, une `CaseDePiece` chacune) ; aucune n'est les deux.
macro_rules! fiche {
    ($(#[$m:meta])* pub struct $plate:ident, datee $datee:ident, changement $ch:ident, cles $cles:ident { $( $(#[$fm:meta])* $var:ident ( $t:ty ) = $ecrit:literal => $champ:ident ),* $(,)? }
     pieces $pcles:ident { $( $(#[$pm:meta])* $piece:ident : $genre:ident, $cases:ident, $ouvre:ty { $( $(#[$pfm:meta])* $pvar:ident ( $pt:ty ) = $pecrit:literal => $pchamp:ident ),* $(,)? } )* }
     $( notes { $( $(#[$nm:meta])* $note:ident ),* $(,)? } )?
     $( memoires { $( $(#[$mm:meta])* $memoire:ident : $mt:ty = $mecrit:literal ),* $(,)? } )?
     $( non_lues { $( $(#[$um:meta])* $non_lue:ident = $uecrit:literal ),* $(,)? } )?) => {
        $( cases! { @ecrites [false] $(#[$pm])* pub struct $cases { $( $(#[$pfm])* $pchamp : $pt = $pecrit ),* } } )*

        cles! { $cles { $( $var = $ecrit, )* } }

        /// LES CASES DE SES PIECES : une variante par case, qui n'est pas un `NomDeCase` (`CaseDePiece`).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $pcles {
            $( $( $pvar, )* )*
        }

        impl $pcles {
            /// Toutes, dans l'ordre de la forme.
            pub const TOUTES: &'static [$pcles] = &[$( $( $pcles::$pvar, )* )*];

            /// Son nom, tel que le fichier et la page l'ecrivent.
            pub fn nom(self) -> &'static str {
                match self {
                    $( $( $pcles::$pvar => $pecrit, )* )*
                }
            }

            /// La piece ou sa forme la range.
            pub fn piece(self) -> Piece {
                match self {
                    $( $( $pcles::$pvar => Piece::$genre, )* )*
                }
            }
        }

        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct $plate {
            $( $(#[$fm])* pub $champ: Option<$t>, )*
            $( $(#[$pm])* pub $piece: PieceFermee<$cases, $ouvre>, )*
            $( $( $(#[$nm])* pub $note: Option<String>, )* )?
        }

        /// A plat, comme le fichier : les cases de ses pieces a cote des autres.
        impl Serialize for $plate {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                #[derive(Serialize)]
                struct APlat<'a> {
                    $( #[serde(rename = $ecrit, skip_serializing_if = "CaseEcrite::vide")] $champ: CaseEcrite<'a, $t>, )*
                    $( $( #[serde(rename = $pecrit, skip_serializing_if = "CaseEcrite::vide")] $pchamp: CaseEcrite<'a, $pt>, )* )*
                    $( $( #[serde(skip_serializing_if = "CaseEcrite::vide")] $note: CaseEcrite<'a, String>, )* )?
                }
                APlat { $( $champ: CaseEcrite(&self.$champ), )* $( $( $pchamp: CaseEcrite(&self.$piece.cases.$pchamp), )* )* $( $( $note: CaseEcrite(&self.$note), )* )? }.serialize(s)
            }
        }

        /// A plat, une cle inconnue refusee ; une cle non lue (`non_lues`) se lit et ne dit rien, comme dans la fiche
        /// datee : la fiche a plat qu'une paie validee a ecrite a cote d'elle se relit apres la mise a jour.
        impl<'de> Deserialize<'de> for $plate {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct APlat {
                    $( #[serde(rename = $ecrit)] $champ: Option<$t>, )*
                    $( $( #[serde(rename = $pecrit)] $pchamp: Option<$pt>, )* )*
                    $( $( $note: Option<String>, )* )?
                    $( $(
                        #[serde(rename = $uecrit, default, deserialize_with = "socle::forme::non_lue")]
                        $non_lue: socle::forme::NonLue,
                    )* )?
                }
                let p = APlat::deserialize(d)?;
                // Une cle non lue ne dit rien : sa valeur est jetee.
                $( $( let _: socle::forme::NonLue = p.$non_lue; )* )?
                Ok($plate {
                    $( $champ: p.$champ, )*
                    $( $piece: PieceFermee::de($cases { $( $pchamp: p.$pchamp, )* }), )*
                    $( $( $note: p.$note, )* )?
                })
            }
        }

        impl $plate {
            /// Les cles de ses notes : des textes qui ne sont pas des cases.
            pub const NOTES: &'static [&'static str] = &[$($( stringify!($note) ),*)?];

            /// Ses cases, celles de ses pieces apres les autres.
            pub fn cases() -> Vec<Declaree<CaseDeFiche>> {
                vec![$(declaree_de_fiche::<$t>($ecrit),)* $( $( declaree_de_piece::<$pt>($pcles::$pvar.into()), )* )*]
            }

            /// Aucune case n'y est ecrite.
            pub fn est_vide(&self) -> bool {
                true $(&& self.$champ.is_none())* $( $(&& self.$piece.cases.$pchamp.is_none())* )*
            }

            /// Les cases `cles` sont-elles les memes dans `autre` ?
            pub fn memes_cases(&self, autre: &$plate, cles: &[$cles]) -> bool {
                $( if cles.contains(&$cles::$var) && self.$champ != autre.$champ {
                    return false;
                } )*
                true
            }

            /// Les cases que `autre` dit remplacent les siennes ; ses notes restent.
            pub fn par_dessus(&mut self, autre: &$plate) {
                $( if autre.$champ.is_some() {
                    self.$champ = autre.$champ.clone();
                } )*
                $( $( if autre.$piece.cases.$pchamp.is_some() {
                    self.$piece.cases.$pchamp = autre.$piece.cases.$pchamp.clone();
                } )* )*
            }

            /// Les cases dont la valeur differe dans `autre`, nommees comme `champs-base.json` les nomme ; ses notes n'en
            /// sont pas.
            pub fn cases_differentes(&self, autre: &$plate) -> Vec<CaseDeFiche> {
                let mut out = Vec::new();
                $( if self.$champ != autre.$champ {
                    out.push(CaseDeFiche::Case($cles::$var.into()));
                } )*
                $( $( if self.$piece.cases.$pchamp != autre.$piece.cases.$pchamp {
                    out.push(CaseDeFiche::Piece($pcles::$pvar.into()));
                } )* )*
                out
            }

            /// Les memes cases, sans ses notes.
            pub fn sans_notes(self) -> $plate {
                $plate { $( $( $note: None, )* )? ..self }
            }

            /// Les cases et les notes que `autre` dit remplacent les siennes.
            pub fn fondre(&mut self, autre: &$plate) {
                self.par_dessus(autre);
                $( $( if autre.$note.is_some() {
                    self.$note = autre.$note.clone();
                } )* )?
            }

            /// Les cases et les notes que `autre` dit et qu'elle ne dit pas : la premiere qui en dit une la garde.
            pub fn completer_de(&mut self, autre: &$plate) {
                $( if self.$champ.is_none() {
                    self.$champ = autre.$champ.clone();
                } )*
                $( $( if self.$piece.cases.$pchamp.is_none() {
                    self.$piece.cases.$pchamp = autre.$piece.cases.$pchamp.clone();
                } )* )*
                $( $( if self.$note.is_none() {
                    self.$note = autre.$note.clone();
                } )* )?
            }

            /// La case `k` telle que `autre` la dit (vide s'il ne la dit pas).
            pub fn prendre(&mut self, autre: &$plate, k: CaseDeFiche) {
                $( if k == CaseDeFiche::Case(NomDeCase($ecrit)) {
                    self.$champ = autre.$champ.clone();
                } )*
                $( $( if k == CaseDeFiche::Piece($pcles::$pvar.into()) {
                    self.$piece.cases.$pchamp = autre.$piece.cases.$pchamp.clone();
                } )* )*
            }

            /// Les cases qu'elle dit, dans l'ordre de la forme.
            pub fn cases_dites(&self) -> Vec<CaseDeFiche> {
                let mut out = Vec::new();
                $( if self.$champ.is_some() {
                    out.push(CaseDeFiche::Case($cles::$var.into()));
                } )*
                $( $( if self.$piece.cases.$pchamp.is_some() {
                    out.push(CaseDeFiche::Piece($pcles::$pvar.into()));
                } )* )*
                out
            }

            /// Les notes qu'elle dit : leur nom et leur texte.
            pub fn notes_dites(&self) -> Vec<(NoteDeFiche, &str)> {
                let toutes: Vec<(NoteDeFiche, Option<&str>)> = vec![$($( (NoteDeFiche(stringify!($note)), self.$note.as_deref()) ),*)?];
                toutes.into_iter().filter_map(|(k, t)| t.map(|t| (k, t))).collect()
            }

            /// La note `note` telle que `autre` la dit ; une fiche sans notes n'a rien a y lire (`_autre`, `_note`).
            pub fn prendre_la_note(&mut self, _autre: &$plate, _note: NoteDeFiche) {
                $( $( if _note == NoteDeFiche(stringify!($note)) {
                    self.$note = _autre.$note.clone();
                } )* )?
            }

            /// CE QU'ECRIT LA CASE au bout de `chemin` sous la case `k` (`socle::ecriture::mot_au_chemin`) ; une case
            /// que la forme ne declare pas n'ecrit rien.
            pub fn ecrite_au_chemin(&self, k: CaseDeFiche, chemin: &[&str]) -> MotEcrit {
                $( if k == CaseDeFiche::Case(NomDeCase($ecrit)) {
                    return socle::ecriture::mot_au_chemin(&CaseEcrite(&self.$champ), chemin);
                } )*
                $( $( if k == CaseDeFiche::Piece($pcles::$pvar.into()) {
                    return socle::ecriture::mot_au_chemin(&CaseEcrite(&self.$piece.cases.$pchamp), chemin);
                } )* )*
                MotEcrit::Vide
            }

            /// La valeur de la case `k`, ecrite comme le fichier l'ecrit ; vide, aucune.
            pub fn valeur_ecrite(&self, k: CaseDeFiche) -> Option<ValeurDeCase> {
                $( if k == CaseDeFiche::Case(NomDeCase($ecrit)) {
                    return ValeurDeCase::de(&CaseEcrite(&self.$champ));
                } )*
                $( $( if k == CaseDeFiche::Piece($pcles::$pvar.into()) {
                    return ValeurDeCase::de(&CaseEcrite(&self.$piece.cases.$pchamp));
                } )* )*
                None
            }

            /// LA FICHE TAPEE `o` (un formulaire de la fiche `fiche`), LA SEULE PORTE D'UNE FICHE SAISIE : chaque case
            /// lue seule dans son type (`$ch`, par `nulle_ou_dite` : son rangement, puis son type), une case blanche
            /// vide (`Objet::sans_textes_blancs`) ; la faute d'une case s'ajoute (`FauteDeCase`) et la lecture continue.
            /// Ses notes se lisent en texte ; la ligne de l'histoire (`historique`), que la page renvoie, ne se lit pas.
            /// Une cle qui n'est pas une case de la fiche refuse le formulaire.
            pub fn lire_cases_de_la_fiche(o: &socle::forme::Objet, fiche: &str) -> R<($plate, Vec<FauteDeCase>)> {
                let o = o.sans_textes_blancs();
                let cases = $plate::cases();
                let lue = |k: &str| k != NomDeCase::HISTORIQUE.nom() && !$plate::NOTES.contains(&k);
                let mut plate = $plate::default();
                let mut fautes = Vec::new();
                for (k, lu) in o.chacune::<$ch>(lue, "case", "valeur") {
                    let Some(d) = cases.iter().find(|d| d.cle.nom() == k) else {
                        let connues: Vec<&str> = cases.iter().map(|d| d.cle.nom()).collect();
                        return Err(socle::refus!("la case « {} » n'existe pas dans la fiche {} ; ses cases sont : {}", k, fiche, connues.join(", ")));
                    };
                    match lu {
                        Ok(ch) => <$datee as FicheDatee>::appliquer(&mut plate, ch),
                        Err((chemin, phrase)) => fautes.push(FauteDeCase::de(d.cle, chemin, phrase)),
                    }
                }
                $( $( plate.$note = o.lire_une::<Option<String>>(stringify!($note), "Une note de la fiche se lit en texte.")?.flatten(); )* )?
                Ok((plate, fautes))
            }
        }

        /// UN CHANGEMENT D'UNE CASE DE LA FICHE, comme ceux de la carte (`engagement::carte::Changement`) :
        /// `{"case": "email", "valeur": "…"}` pose la case ; `null` la vide. Une case que la liste ne nomme pas ne change
        /// pas : la fiche elle-meme n'a pas a distinguer l'absent du nul.
        #[derive(Debug, Clone, PartialEq, Deserialize)]
        #[serde(tag = "case", content = "valeur", deny_unknown_fields)]
        pub enum $ch {
            $( #[serde(rename = $ecrit, deserialize_with = "nulle_ou_dite")] $var(Option<$t>), )*
            $( $( #[serde(rename = $pecrit, deserialize_with = "nulle_ou_dite")] $pvar(Option<$pt>), )* )*
        }

        impl $ch {
            /// La case qu'il change, nommee comme `champs-base.json` la nomme.
            pub fn case(&self) -> CaseDeFiche {
                match self {
                    $( $ch::$var(_) => CaseDeFiche::Case(NomDeCase($ecrit)), )*
                    $( $( $ch::$pvar(_) => CaseDeFiche::Piece($pcles::$pvar.into()), )* )*
                }
            }
        }

        impl ChangementDeFiche for $ch {
            fn parties_separees(case: &str) -> bool {
                match case {
                    $( $ecrit => <$t as FormeDeCase>::PARTIES_SEPAREES, )*
                    $( $( $pecrit => <$pt as FormeDeCase>::PARTIES_SEPAREES, )* )*
                    _ => false,
                }
            }
        }

        /// La fiche telle qu'ecrite : chaque champ une liste datee ; absente ou nulle, la fiche ne dit rien de ce champ.
        /// Ses MEMOIRES (`memoires`) sont ce que le moteur garde de la fiche pour lui seul : ni des cases ni des notes, elles
        /// ne sont pas de la fiche a un jour (`au`), et rien de ce qui lit une fiche (le calcul, la paie gardee, les
        /// documents, les declarations, l'ecran) ne les voit.
        /// Ses CLES NON LUES (`non_lues`) sont celles qu'une installation posee a pu ecrire dans le fichier et que la forme
        /// n'a plus : elles se lisent et ne disent rien (`socle::forme::NonLue`), pour que la compagnie s'ouvre apres sa
        /// mise a jour ; elles ne se reecrivent pas, et aucune charge ne les accepte (la fiche a un jour ne les a pas).
        /// SES CLES INCONNUES (`cles_inconnues`) : dans le fichier d'une compagnie (`mur::lire_fiche_posee`), une cle que la
        /// forme ne connait pas se garde telle qu'ecrite, ne dit rien, se reecrit telle quelle et se dit a l'editeur
        /// (`NonLu::Cle`) ; partout ailleurs (les donnees livrees), elle refuse la lecture (`socle::forme::ClesInconnues`).
        #[derive(Debug, Clone, Default, PartialEq, Serialize)]
        pub struct $datee {
            $( #[serde(rename = $ecrit, skip_serializing_if = "Option::is_none")] pub $champ: Option<Vec<Datee<$t>>>, )*
            $( $( #[serde(rename = $pecrit, skip_serializing_if = "Option::is_none")] pub $pchamp: Option<Vec<Datee<$pt>>>, )* )*
            $( $( $(#[$nm])* #[serde(skip_serializing_if = "Option::is_none")] pub $note: Option<String>, )* )?
            $( $( $(#[$mm])* #[serde(rename = $mecrit, skip_serializing_if = "Option::is_none")] pub $memoire: Option<$mt>, )* )?
            $( $( $(#[$um])* #[serde(skip_serializing)] $non_lue: socle::forme::NonLue, )* )?
            #[serde(flatten)]
            cles_inconnues: socle::forme::ClesInconnues,
        }

        /// Cle par cle : une cle connue dans sa forme, une cle non lue parcourue et jetee, une cle repetee refusee, une
        /// cle inconnue gardee dans le fichier d'une compagnie et refusee ailleurs (`ClesInconnues::garder`).
        impl<'de> Deserialize<'de> for $datee {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct Lecteur;
                impl<'de> serde::de::Visitor<'de> for Lecteur {
                    type Value = $datee;
                    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                        f.write_str("une fiche datée")
                    }
                    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut m: A) -> Result<$datee, A::Error> {
                        const CLES: &[&str] = &[$( $ecrit, )* $( $( $pecrit, )* )* $( $( stringify!($note), )* )? $( $( $mecrit, )* )? $( $( $uecrit, )* )?];
                        let mut f = $datee::default();
                        let mut vues: Vec<String> = Vec::new();
                        while let Some(k) = m.next_key::<String>()? {
                            if vues.contains(&k) {
                                return Err(<A::Error as serde::de::Error>::custom(format!("duplicate field `{}`", k)));
                            }
                            vues.push(k.clone());
                            $( if k == $ecrit { f.$champ = m.next_value()?; continue; } )*
                            $( $( if k == $pecrit { f.$pchamp = m.next_value()?; continue; } )* )*
                            $( $( if k == stringify!($note) { f.$note = m.next_value()?; continue; } )* )?
                            $( $( if k == $mecrit { f.$memoire = m.next_value()?; continue; } )* )?
                            $( $( if k == $uecrit { m.next_value::<serde::de::IgnoredAny>()?; continue; } )* )?
                            f.cles_inconnues.garder(k, &mut m, CLES)?;
                        }
                        Ok(f)
                    }
                }
                d.deserialize_map(Lecteur)
            }
        }

        impl $datee {
            /// Les cles que sa forme ne connait pas, gardees dans le fichier d'une compagnie, dans l'ordre du fichier.
            pub fn cles_inconnues(&self) -> Vec<&str> {
                self.cles_inconnues.noms()
            }
            /// Ses champs en vigueur a `jour`, ses notes telles qu'ecrites.
            pub fn au(&self, jour: &Jour) -> $plate {
                $plate {
                    $( $champ: self.$champ.as_deref().and_then(|l| valeur_au(l, jour)), )*
                    $( $piece: PieceFermee::de($cases { $( $pchamp: self.$pchamp.as_deref().and_then(|l| valeur_au(l, jour)), )* }), )*
                    $( $( $note: self.$note.clone(), )* )?
                }
            }

            /// Les jours ou le champ `cle` prend une valeur, du plus ancien au plus recent (`None` : la valeur de tout
            /// temps, d'abord) ; aucun pour un champ que la fiche ne dit pas, ou que la forme ne declare pas.
            pub fn depuis(&self, cle: CaseDeFiche) -> Vec<Option<Jour>> {
                $( if CaseDeFiche::Case(NomDeCase($ecrit)) == cle {
                    let mut j: Vec<Option<Jour>> = self.$champ.iter().flatten().map(|e| e.depuis).collect();
                    j.sort();
                    return j;
                } )*
                $( $( if CaseDeFiche::Piece($pcles::$pvar.into()) == cle {
                    let mut j: Vec<Option<Jour>> = self.$pchamp.iter().flatten().map(|e| e.depuis).collect();
                    j.sort();
                    return j;
                } )* )*
                Vec::new()
            }

            /// Les listes, les notes et les memoires que `autre` porte remplacent les siennes, entieres ; les autres restent.
            pub fn par_dessus(&mut self, autre: &$datee) {
                $( if autre.$champ.is_some() {
                    self.$champ = autre.$champ.clone();
                } )*
                $( $( if autre.$pchamp.is_some() {
                    self.$pchamp = autre.$pchamp.clone();
                } )* )*
                $( $( if autre.$note.is_some() {
                    self.$note = autre.$note.clone();
                } )* )?
                $( $( if autre.$memoire.is_some() {
                    self.$memoire = autre.$memoire.clone();
                } )* )?
            }
        }

        impl FicheDatee for $datee {
            type Plate = $plate;
            type Changement = $ch;

            fn au(&self, jour: &Jour) -> $plate {
                $datee::au(self, jour)
            }

            fn depuis(&self, cle: CaseDeFiche) -> Vec<Option<Jour>> {
                $datee::depuis(self, cle)
            }

            fn changer(&mut self, ch: $ch, depuis: Option<&Jour>, premiere_datee: bool, note: Option<&str>, montree_au: Option<&Jour>) {
                match ch {
                    $( $ch::$var(x) => dater(&mut self.$champ, x, depuis, premiere_datee, note, montree_au), )*
                    $( $( $ch::$pvar(x) => dater(&mut self.$pchamp, x, depuis, premiere_datee, note, montree_au), )* )*
                }
            }

            fn appliquer(plate: &mut $plate, ch: $ch) {
                match ch {
                    $( $ch::$var(x) => plate.$champ = x, )*
                    $( $( $ch::$pvar(x) => plate.$piece.cases.$pchamp = x, )* )*
                }
            }

            fn changement(plate: &$plate, cle: CaseDeFiche) -> Option<$ch> {
                $( if CaseDeFiche::Case(NomDeCase($ecrit)) == cle {
                    return Some($ch::$var(plate.$champ.clone()));
                } )*
                $( $( if CaseDeFiche::Piece($pcles::$pvar.into()) == cle {
                    return Some($ch::$pvar(plate.$piece.cases.$pchamp.clone()));
                } )* )*
                None
            }

            fn case_changee(ch: &$ch) -> CaseDeFiche {
                ch.case()
            }

            // Une fiche sans notes n'a rien a y lire : `_plate`.
            fn noter(&mut self, _plate: &$plate) {
                $( $( if _plate.$note.is_some() {
                    self.$note = _plate.$note.clone();
                } )* )?
            }

            fn neuve(plate: &$plate) -> $datee {
                let mut f = $datee::default();
                $( if plate.$champ.is_some() {
                    dater(&mut f.$champ, plate.$champ.clone(), None, false, None, None);
                } )*
                $( $( if plate.$piece.cases.$pchamp.is_some() {
                    dater(&mut f.$pchamp, plate.$piece.cases.$pchamp.clone(), None, false, None, None);
                } )* )*
                f.noter(plate);
                f
            }

            fn cles_inconnues(&self) -> Vec<&str> {
                $datee::cles_inconnues(self)
            }

            fn voir_listes<V: VoirListe>(&self, v: &mut V) {
                $( if let Some(l) = &self.$champ {
                    v.liste(CaseDeFiche::Case(NomDeCase($ecrit)), l);
                } )*
                $( $( if let Some(l) = &self.$pchamp {
                    v.liste(CaseDeFiche::Piece($pcles::$pvar.into()), l);
                } )* )*
            }
        }
    };
}

/// UNE FICHE DATEE (`fiche!`) : la fiche telle qu'ecrite, chaque champ une liste datee, et sa fiche a un jour
/// (`Plate`). Elle s'ecrit par `changer` (une case, qui vaut a partir de `depuis`), ses notes par `noter`.
pub trait FicheDatee: Clone + Default + PartialEq + Serialize + DeserializeOwned {
    type Plate: Clone + Default + Serialize + DeserializeOwned;
    type Changement: ChangementDeFiche + Clone;

    /// Ses champs en vigueur a `jour`, ses notes telles qu'ecrites.
    fn au(&self, jour: &Jour) -> Self::Plate;

    /// Les jours ou le champ `cle` prend une valeur, du plus ancien au plus recent (`None` d'abord) ; aucun pour un champ
    /// que la fiche ne dit pas, ou que la forme ne declare pas.
    fn depuis(&self, cle: CaseDeFiche) -> Vec<Option<Jour>>;

    /// LA CASE QUE `ch` CHANGE S'ECRIT DATEE (`dater`, `premiere_datee` et `montree_au` compris) : sa valeur, ou vide.
    fn changer(&mut self, ch: Self::Changement, depuis: Option<&Jour>, premiere_datee: bool, note: Option<&str>, montree_au: Option<&Jour>);

    /// La case que `ch` change, posee dans la fiche a un jour `plate` : sa valeur, ou vide.
    fn appliquer(plate: &mut Self::Plate, ch: Self::Changement);

    /// La case `cle` de `plate`, comme un changement qui la poserait (`None` : la forme ne declare pas cette case).
    fn changement(plate: &Self::Plate, cle: CaseDeFiche) -> Option<Self::Changement>;

    /// La case que `ch` change, nommee comme `champs-base.json` la nomme.
    fn case_changee(ch: &Self::Changement) -> CaseDeFiche;

    /// Les notes que `plate` porte remplacent les siennes ; les autres restent.
    fn noter(&mut self, plate: &Self::Plate);

    /// Une fiche neuve : chaque case dite de `plate` vaut de tout temps, ses notes telles quelles.
    fn neuve(plate: &Self::Plate) -> Self;

    /// Chaque liste datee, sous son nom, a qui la regarde.
    fn voir_listes<V: VoirListe>(&self, v: &mut V);

    /// Les cles que sa forme ne connait pas, gardees dans le fichier d'une compagnie (`mur::lire_fiche_posee`).
    fn cles_inconnues(&self) -> Vec<&str>;
}

/// CE QU'UNE FICHE D'UNE COMPAGNIE PORTE ET QUE LE MOTEUR NE LIT PAS (`mur::lire_fiche_posee`) : rien ne ferme la compagnie,
/// tout se garde dans le fichier tel qu'ecrit, et rien ne s'invente a sa place.
#[derive(Debug, Clone, PartialEq)]
pub enum NonLu {
    /// UNE VALEUR DATEE ILLISIBLE (`Datee::illisible`) : la compagnie la saisit de nouveau, et d'ici la seul ce que la case
    /// regle attend (`CeQueRegleUneCase`, `routes::redire`). `rang` : sa place dans la liste datee de la case, telle qu'ecrite (0 :
    /// la premiere) ; `valeur` : ce que le fichier porte (`routes::redire` la dit en mots).
    /// `remplacee_le` : le jour ou une valeur plus recente de la case prend sa place.
    Valeur { fiche: FicheNommee, case: CaseDeFiche, rang: usize, depuis: Option<Jour>, remplacee_le: Option<Jour>, valeur: socle::forme::ValeurIllisible },
    /// UNE CLE QUE LA FORME NE CONNAIT PAS : elle se garde, ne dit rien, ne demande rien, et seul l'editeur l'apprend.
    Cle { fiche: FicheNommee, cle: String },
}

impl NonLu {
    /// La fiche qui le porte.
    pub fn fiche(&self) -> &FicheNommee {
        match self {
            NonLu::Valeur { fiche, .. } | NonLu::Cle { fiche, .. } => fiche,
        }
    }
}

/// CE QU'UNE CASE D'UNE FICHE REGLE, et donc ce qui attend quand sa valeur ne se lit plus : lue vide, elle fausserait en
/// silence ce qui la lit. Chaque case est rangee ici, sans cas par defaut : une case neuve ne compile pas tant qu'elle ne
/// l'est pas. Au doute, `Paie`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CeQueRegleUneCase {
    /// L'ecran, un courriel, un virement, un releve : ce qui la lit la demande lui-meme quand elle est vide, ou s'en passe
    /// sans rien fausser. Rien n'attend.
    LEcran,
    /// Ce qui s'ecrit et part (un contrat, une DPAE, une DSN, un bulletin) : cet ecrit attend, la paie se calcule.
    UnEcrit,
    /// Une paie : la paie attend, et ce qui s'ecrit d'elle.
    LaPaie,
}

impl CaseSalarie {
    /// Ce qu'elle regle.
    pub fn regle(self) -> CeQueRegleUneCase {
        use CaseSalarie as C;
        use CeQueRegleUneCase as R;
        match self {
            C::Email | C::Banque | C::Actif | C::AnniversaireDroits => R::LEcran,
            C::NomAffichage
            | C::Nom
            | C::NomUsage
            | C::PrenomAffichage
            | C::Prenom
            | C::Pseudonyme
            | C::LieuNaissance
            | C::LieuNaissanceAffichage
            | C::DepartementNaissance
            | C::PaysNaissance
            | C::CodeNationaliteDsn
            | C::PaysNationalite
            | C::PaysNationaliteHorsListe
            | C::Adresse
            | C::AdresseAffichage
            | C::CodePostal
            | C::Commune
            | C::CommuneAffichage
            | C::NumCongesSpectacles
            | C::StatutBoeth
            | C::ModeleBulletin => R::UnEcrit,
            // Le numero que la validation donne au contrat se forme des initiales et du matricule (`engagement::numeros::former`).
            C::CodeSalarie
            | C::InitialesContrat
            | C::Nir
            | C::NirCle
            | C::Sexe
            | C::DateNaissance
            | C::ResidenceALEtranger
            | C::EmploiAffichage
            | C::Emploi
            | C::PcsEse
            | C::CodeEmploiFt
            | C::Statut
            | C::StatutConventionnel
            | C::StatutCategorielRc
            | C::DeductionForfaitaire
            | C::DeductionForfaitaireAccord
            | C::ClassementConventionnel
            | C::DateAnciennete
            | C::TauxPas
            | C::VehiculePersonnel
            | C::PuissanceVehicule
            | C::VehiculeElectrique => R::LaPaie,
        }
    }
}

impl CaseEntreprise {
    /// Ce qu'elle regle.
    pub fn regle(self) -> CeQueRegleUneCase {
        use CaseEntreprise as C;
        use CeQueRegleUneCase as R;
        match self {
            C::Declarant | C::ApiDpae | C::CourrielNom | C::CourrielSignature => R::LEcran,
            C::NomAffichage
            | C::RaisonSociale
            | C::Siret
            | C::Naf
            | C::CodeUrssaf
            | C::Adresse
            | C::AdresseAffichage
            | C::ComplementAdresse
            | C::ComplementAdresseAffichage
            | C::UrssafCompte
            | C::MedecineTravail
            | C::ContactSanteTravail
            | C::LicenceSpectacle
            | C::FranceTravailDossierRecouvrement
            | C::CongesspectaclesAdherent
            | C::Signataire
            | C::DeclarantDsn
            | C::Banque
            | C::ServicesCiviques
            | C::ModeleBulletin
            | C::PagesDuContrat
            | C::HeureEmbauche => R::UnEcrit,
            // Le SIREN : la paie d'un autre etablissement (`bareme::fiche_de_l_etablissement`) ; la commune, sous ses deux formes :
            // le versement mobilite (`contexte`, `versement_mobilite_du_siege`).
            C::Siren
            | C::Nic
            | C::CodePostal
            | C::Commune
            | C::CommuneAffichage
            | C::Idcc
            | C::AnnexeConvention
            | C::Secteur2121
            | C::TypeRadio1922
            | C::CinquanteSalaries3241
            | C::PlafondCongesSpectacles
            | C::OrganisationPatronale
            | C::OrganisationPatronaleDepuis
            | C::EmploieDesPermanents
            | C::DateDeVersementIntermittents
            | C::JoursFeriesChomes
            | C::DeductionForfaitaireOption
            | C::CotiserSurLesFrais
            | C::PlafondArtisteJoursPayes
            | C::PremiereEmbauche
            | C::TaxeSurLesSalaires
            | C::TaxeApprentissageMotifNonAssujettissement
            | C::TauxAtmp
            | C::Etablissements => R::LaPaie,
        }
    }
}

impl CaseSpectacle {
    /// Ce qu'elle regle.
    pub fn regle(self) -> CeQueRegleUneCase {
        use CaseSpectacle as C;
        use CeQueRegleUneCase as R;
        match self {
            C::Actif | C::CodeAnalytique => R::LEcran,
            C::Titre | C::NumeroObjet => R::UnEcrit,
            C::PremiereRepresentation | C::GenreAudiovisuel | C::EmissionTv1734 | C::FormatCinema | C::DerogationAnnexeIii3097 => R::LaPaie,
        }
    }
}

/// Ce que regle la case `case` de la fiche `fiche` ; une case d'une piece (`PieceFermee`) n'est lue que d'un calcul.
fn regle_de(fiche: &FicheNommee, case: CaseDeFiche) -> CeQueRegleUneCase {
    let CaseDeFiche::Case(n) = case else { return CeQueRegleUneCase::LaPaie };
    let regle = match fiche {
        FicheNommee::Entreprise => CaseEntreprise::TOUTES.iter().find(|c| NomDeCase::from(**c) == n).map(|c| c.regle()),
        FicheNommee::Salarie(_) => CaseSalarie::TOUTES.iter().find(|c| NomDeCase::from(**c) == n).map(|c| c.regle()),
        FicheNommee::Spectacle(_) => CaseSpectacle::TOUTES.iter().find(|c| NomDeCase::from(**c) == n).map(|c| c.regle()),
    };
    match regle {
        Some(r) => r,
        None => CeQueRegleUneCase::LaPaie,
    }
}

/// UNE VALEUR QUI NE SE LIT PLUS ET QU'ON DOIT SAISIR DE NOUVEAU (`NonLu::Valeur`) : sa fiche, sa case, son `depuis`, ce
/// qui est ecrit (`contexte::Contexte::a_redire`).
#[derive(Debug, Clone, PartialEq)]
pub struct ValeurARedire {
    pub fiche: FicheNommee,
    pub case: CaseDeFiche,
    pub depuis: Option<Jour>,
    /// Le jour ou une valeur plus recente de la case prend sa place ; `None` : elle vaut encore.
    pub remplacee_le: Option<Jour>,
    pub valeur: socle::forme::ValeurIllisible,
}

impl ValeurARedire {
    /// Ce que sa case regle.
    pub fn regle(&self) -> CeQueRegleUneCase {
        regle_de(&self.fiche, self.case)
    }

    /// `quoi` l'attend-il : la case regle-t-elle au moins cela (une case de la paie arrete aussi l'ecrit), et ce qui se
    /// fait lit-il la fiche un jour ou elle vaut (`lu_depuis`, le premier jour lu ; `None` : tous) ?
    pub fn arrete(&self, quoi: CeQueRegleUneCase, lu_depuis: Option<Jour>) -> bool {
        self.regle() >= quoi && !self.remplacee_le.zip(lu_depuis).is_some_and(|(fin, lu)| fin <= lu)
    }
}

/// Ce qu'une fiche datee `f` (la fiche `fiche`) porte et ne lit pas : ses valeurs illisibles, case par case, puis ses
/// cles inconnues.
pub fn non_lus<F: FicheDatee>(f: &F, fiche: &FicheNommee) -> Vec<NonLu> {
    struct Illisibles<'a> {
        fiche: &'a FicheNommee,
        out: Vec<NonLu>,
    }
    impl VoirListe for Illisibles<'_> {
        fn liste<T: EcritureDeCase>(&mut self, cle: CaseDeFiche, liste: &[Datee<T>]) {
            for (rang, e) in liste.iter().enumerate() {
                if let Some(v) = &e.illisible {
                    self.out.push(NonLu::Valeur { fiche: self.fiche.clone(), case: cle, rang, depuis: e.depuis, remplacee_le: liste.iter().filter_map(|x| x.depuis).filter(|d| Some(*d) > e.depuis).min(), valeur: v.clone() });
                }
            }
        }
    }
    let mut v = Illisibles { fiche, out: Vec::new() };
    f.voir_listes(&mut v);
    v.out.extend(f.cles_inconnues().into_iter().map(|k| NonLu::Cle { fiche: fiche.clone(), cle: k.to_string() }));
    v.out
}

/// Parmi ce qui ne se lit pas, les valeurs a saisir de nouveau.
pub fn valeurs_a_redire(non_lus: Vec<NonLu>) -> Vec<ValeurARedire> {
    non_lus
        .into_iter()
        .filter_map(|n| match n {
            NonLu::Valeur { fiche, case, depuis, remplacee_le, valeur, .. } => Some(ValeurARedire { fiche, case, depuis, remplacee_le, valeur }),
            NonLu::Cle { .. } => None,
        })
        .collect()
}

/// Les valeurs a saisir de nouveau de la fiche datee `f` (la fiche `fiche`).
pub fn a_redire<F: FicheDatee>(f: &F, fiche: &FicheNommee) -> Vec<ValeurARedire> {
    valeurs_a_redire(non_lus(f, fiche))
}

/// Les cases de la fiche datee `f` qui portent une valeur illisible (`porte_un_illisible`), chacune une fois.
pub fn cases_illisibles<F: FicheDatee>(f: &F) -> Vec<CaseDeFiche> {
    struct Cases(Vec<CaseDeFiche>);
    impl VoirListe for Cases {
        fn liste<T: EcritureDeCase>(&mut self, cle: CaseDeFiche, liste: &[Datee<T>]) {
            if porte_un_illisible(Some(liste)) {
                self.0.push(cle);
            }
        }
    }
    let mut c = Cases(Vec::new());
    f.voir_listes(&mut c);
    c.0
}

/// LA PREMIERE VALEUR ILLISIBLE DE LA CASE `case` de la fiche datee `f`, par son `depuis` (`Some(None)` : de tout temps) ;
/// aucune si la case n'en porte pas. Redite, c'est elle que la valeur remplace, a cette date (`routes::fiches`).
pub fn premiere_illisible<F: FicheDatee>(f: &F, case: CaseDeFiche) -> Option<Option<Jour>> {
    struct Premiere {
        case: CaseDeFiche,
        depuis: Option<Option<Jour>>,
    }
    impl VoirListe for Premiere {
        fn liste<T: EcritureDeCase>(&mut self, cle: CaseDeFiche, liste: &[Datee<T>]) {
            if cle == self.case && self.depuis.is_none() {
                self.depuis = liste.iter().find(|e| e.est_illisible()).map(|e| e.depuis);
            }
        }
    }
    let mut p = Premiere { case, depuis: None };
    f.voir_listes(&mut p);
    p.depuis
}

/// CE QUI REGARDE LES LISTES DATEES D'UNE FICHE PAR LEUR NOM (l'historique que l'ecran montre, les gardes qui cherchent
/// ce qui nomme une personne) : chacune lui est donnee typee (`FicheDatee::voir_listes`).
pub trait VoirListe {
    fn liste<T: EcritureDeCase>(&mut self, cle: CaseDeFiche, liste: &[Datee<T>]);
}

/// UNE VALEUR DATEE : de tout temps sans `depuis`, ou a partir de ce jour ; `note` dit d'ou elle vient.
///
/// UNE VALEUR ILLISIBLE (`illisible`) : dans le fichier d'une compagnie (`mur::lire_fiche_posee`), une valeur que le type de
/// la case ne lit plus (ecrite par une version precedente ou a la main) : `valeur` est vide, et rien ne s'invente a sa
/// place (ni la valeur d'avant, ni un defaut). AUCUN CALCUL NE LA VOIT : tant qu'elle est la, les routes de la compagnie
/// ne font que la demander (`routes::redire`). Elle se garde telle qu'ecrite et se reecrit telle quelle, jusqu'a ce que
/// la compagnie la redise (`premiere_illisible` : redite, elle est remplacee a son `depuis`). Les donnees livrees et les
/// charges ne la connaissent pas : elles restent strictes.
#[derive(Debug, Clone, PartialEq)]
pub struct Datee<T> {
    pub depuis: Option<Jour>,
    /// La valeur ; nulle, la case est vide a partir de `depuis`.
    pub valeur: Option<T>,
    pub note: Option<String>,
    /// La valeur telle que le fichier l'ecrit, quand son type ne la lit pas (`valeur` est alors vide).
    pub illisible: Option<socle::forme::ValeurIllisible>,
}

impl<T> Datee<T> {
    /// Une valeur dite, lisible.
    pub fn dite(depuis: Option<Jour>, valeur: Option<T>, note: Option<String>) -> Datee<T> {
        Datee { depuis, valeur, note, illisible: None }
    }

    /// La valeur ne se lit pas (`illisible`).
    pub fn est_illisible(&self) -> bool {
        self.illisible.is_some()
    }
}

/// UNE LISTE DATEE QUI PORTE UNE VALEUR ILLISIBLE : un ecrivain que le moteur lance de lui-meme (l'arrete AT/MP, l'import
/// qui complete) ne l'ecrit pas, il s'abstient et le dit ; seul un geste de la compagnie qui redit la case la remplace.
pub fn porte_un_illisible<T>(liste: Option<&[Datee<T>]>) -> bool {
    liste.is_some_and(|l| l.iter().any(Datee::est_illisible))
}

/// Elle s'ecrit `{"depuis", "valeur", "note"}`, `depuis` et `note` seulement s'ils sont dits ; une valeur illisible se
/// reecrit telle qu'elle a ete lue.
impl<T: EcritureDeCase> Serialize for Datee<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let n = 1 + usize::from(self.depuis.is_some()) + usize::from(self.note.is_some());
        let mut st = s.serialize_struct("Datee", n)?;
        if let Some(d) = &self.depuis {
            st.serialize_field("depuis", d)?;
        }
        match &self.illisible {
            Some(v) => st.serialize_field("valeur", v)?,
            None => st.serialize_field("valeur", &CaseEcrite(&self.valeur))?,
        }
        if let Some(n) = &self.note {
            st.serialize_field("note", n)?;
        }
        st.end()
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for Datee<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields, bound(deserialize = "T: DeserializeOwned"))]
        struct Lue<T> {
            #[serde(default)]
            depuis: Option<Jour>,
            #[serde(default)]
            valeur: socle::forme::LueOuIllisible<Option<T>>,
            #[serde(default)]
            note: Option<String>,
        }
        let l = Lue::<T>::deserialize(d)?;
        Ok(match l.valeur {
            socle::forme::LueOuIllisible::Lue(valeur) => Datee { depuis: l.depuis, valeur, note: l.note, illisible: None },
            socle::forme::LueOuIllisible::Illisible(v) => Datee { depuis: l.depuis, valeur: None, note: l.note, illisible: Some(v) },
        })
    }
}

/// La valeur en vigueur a `jour` : celle dont le `depuis` est le plus recent sans le depasser (a meme date, la derniere
/// ecrite ; sans `depuis`, de tout temps). Avant la premiere, la case est vide.
pub fn valeur_au<T: Clone>(liste: &[Datee<T>], jour: &Jour) -> Option<T> {
    let mut entrees: Vec<&Datee<T>> = liste.iter().collect();
    entrees.sort_by_key(|e| e.depuis);
    entrees.into_iter().filter(|e| e.depuis.is_none_or(|j| j <= *jour)).last().and_then(|e| e.valeur.clone())
}

/// LES TEMPS D'UNE CASE DATEE A UN JOUR (`temps_au`) : la valeur en vigueur, la derniere d'avant, la prochaine a venir,
/// et toutes, de la plus ancienne a la plus recente.
#[derive(Debug, Clone, PartialEq)]
pub struct Temps<T> {
    /// En vigueur ce jour ; `None` avant la premiere.
    pub en_vigueur: Option<Datee<T>>,
    pub avant: Option<Avant<T>>,
    pub a_venir: Option<AVenir<T>>,
    /// Toutes, chaque date une fois (a meme date, la derniere ecrite).
    pub toutes: Vec<Datee<T>>,
}

/// La derniere valeur d'avant qui differe de celle en vigueur, et son dernier jour : jamais vide.
#[derive(Debug, Clone, PartialEq)]
pub struct Avant<T> {
    pub valeur: T,
    pub jusqu_au: Jour,
    pub note: Option<String>,
}

/// La prochaine valeur, et son premier jour.
#[derive(Debug, Clone, PartialEq)]
pub struct AVenir<T> {
    pub valeur: Option<T>,
    pub depuis: Jour,
    pub note: Option<String>,
}

/// CE QU'UNE CASE DATEE DIT A `jour`, la seule fonction qui le dit : la valeur en vigueur (la meme que `valeur_au`), la
/// derniere d'avant, la prochaine a venir (la plus proche ; les suivantes sont dans `toutes`), chacune avec sa note. A
/// meme date, la derniere ecrite.
///
/// LA VALEUR D'AVANT DIT UN CHANGEMENT : celle qui precede la suite des valeurs que `meme` tient pour celle en vigueur
/// (une meme valeur reecrite, d'une autre provenance, n'en est pas une), jusqu'a la veille du debut de cette suite ; vide,
/// il n'y en a pas. Ses reecritures restent dans `toutes`.
pub fn temps_au<T: Clone>(liste: &[Datee<T>], jour: &Jour, meme: impl Fn(&T, &T) -> bool) -> R<Temps<T>> {
    let mut toutes: Vec<Datee<T>> = Vec::new();
    for e in valeurs_datees(liste) {
        if toutes.last().is_some_and(|d| d.depuis == e.depuis) {
            toutes.pop();
        }
        toutes.push(e.clone());
    }
    let ici = toutes.iter().rposition(|e| e.depuis.is_none_or(|j| j <= *jour));
    let en_vigueur = ici.map(|i| toutes[i].clone());
    let pareilles = |a: &Option<T>, b: &Option<T>| match (a, b) {
        (Some(x), Some(y)) => meme(x, y),
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    };
    let mut avant = None;
    if let Some(i) = ici {
        let mut debut = i;
        while debut > 0 && pareilles(&toutes[debut - 1].valeur, &toutes[i].valeur) {
            debut -= 1;
        }
        if let (Some(e), Some(depuis)) = (debut.checked_sub(1).map(|p| &toutes[p]), toutes[debut].depuis) {
            if let Some(valeur) = e.valeur.clone() {
                avant = Some(Avant { valeur, jusqu_au: depuis.veille()?, note: e.note.clone() });
            }
        }
    }
    let suivante = match ici {
        Some(i) => toutes.get(i + 1),
        None => toutes.first(),
    };
    let a_venir = suivante.and_then(|e| e.depuis.map(|depuis| AVenir { valeur: e.valeur.clone(), depuis, note: e.note.clone() }));
    Ok(Temps { en_vigueur, avant, a_venir, toutes })
}

/// LA CONFIGURATION DE LA COMPAGNIE EST DATEE, comme les baremes : chaque valeur d'une fiche (l'entreprise et sa
/// convention, ses etablissements, un salarie, un spectacle, les organismes, les rubriques de la compagnie) s'ecrit en
/// liste datee (`Datee`) et se lit a la date de la periode payee (`valeur_au`), jamais « telle qu'aujourd'hui » : une
/// valeur changee a une date ne touche pas ce qui precede. La premiere valeur d'un champ s'ecrit sans `depuis` : elle
/// vaut DE TOUT TEMPS, jusqu'a la suivante (un contrat commence avant que la fiche soit saisie, un mois repris d'un
/// autre logiciel trouvent la fiche). Un champ dont toutes les valeurs sont datees ne dit rien avant la premiere.
///
/// ECRIRE UNE VALEUR DATEE, la seule fonction qui le fait : `valeur` vaut a partir de `depuis` (`None` : de tout temps) ;
/// ce qui precede reste ce qu'il etait. La premiere valeur d'une liste vaut de tout temps, quel que soit `depuis` : avant
/// elle, la fiche ne disait rien d'autre. Sauf `premiere_datee` : une valeur qui, par nature, ne vaut qu'a partir d'un
/// jour (le taux de PAS recu, BOI-IR-PAS-30-10-50 § 20 ; une ligne du taux AT/MP, a la date de sa notification) ; dans une
/// liste vide, elle vaut a partir de `depuis`, et avant lui la case est vide. Une valeur deja ecrite au meme jour est
/// remplacee (une correction du meme jour d'effet). `note` dit pourquoi.
///
/// `montree_au` : le jour de la fiche ou l'on a vu la valeur qu'on remplace (l'ecran l'a montree a ce jour). Ce qu'on
/// change est ce qu'on a vu : une valeur ecrite apres `depuis` et au plus tard ce jour-la se remplace aussi, sinon la
/// fiche montrerait encore, a ce jour, la valeur qu'on vient de changer. Une valeur a venir, apres lui, reste ; une valeur
/// illisible ne se remplace que redite (`premiere_illisible`). `None` : seule la valeur du jour `depuis` se remplace.
pub fn dater<T>(liste: &mut Option<Vec<Datee<T>>>, valeur: Option<T>, depuis: Option<&Jour>, premiere_datee: bool, note: Option<&str>, montree_au: Option<&Jour>) {
    let liste = liste.get_or_insert_with(Vec::new);
    if liste.is_empty() && premiere_datee && depuis.is_some() {
        liste.push(Datee::dite(None, None, None));
    }
    let depuis = if liste.is_empty() { None } else { depuis.copied() };
    let remplacee = |e: &Datee<T>| match montree_au {
        Some(jour) => !e.est_illisible() && e.depuis > depuis && e.depuis.is_some_and(|j| j <= *jour),
        None => false,
    };
    liste.retain(|e| e.depuis != depuis && !remplacee(e));
    liste.push(Datee::dite(depuis, valeur, note.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string)));
    liste.sort_by_key(|e| e.depuis); // stable : a meme date, la derniere ecrite gagne
}

/// LES VALEURS D'UNE LISTE DATEE, de la plus ancienne a la plus recente : `None` pour celle de tout temps (a meme date,
/// dans l'ordre ecrit).
pub fn valeurs_datees<T>(liste: &[Datee<T>]) -> Vec<&Datee<T>> {
    let mut out: Vec<&Datee<T>> = liste.iter().collect();
    out.sort_by_key(|e| e.depuis);
    out
}

// ------------------------------------------------------------------ les choix

choix! {
    /// Le sexe du NIR (S21.G00.30.005).
    pub enum Sexe { Masculin = "1", Feminin = "2" }
}

impl Sexe {
    /// Le sexe que dit le premier chiffre d'un NIR écrit `texte` (« S = sexe de la personne physique doit être égal à 1
    /// ou 2 » : `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`, l. 81-82), ses blancs de bord ôtés ; aucun pour
    /// un autre signe. La seule lecture du sexe d'un NIR : `Nir::sexe`, et le NIR qu'une saisie en cours écrit.
    pub fn du_nir(texte: &str) -> Option<Sexe> {
        match socle::texte::strip(texte).get(..1) {
            Some("1") => Some(Sexe::Masculin),
            Some("2") => Some(Sexe::Feminin),
            _ => None,
        }
    }
}

choix! {
    /// S21.G00.30.007.
    ///
    /// Nationalité déclarée : la codification UE du salarié (S21.G00.30.013 : 01 France, 02 Union européenne, 03 EEE
    /// hors Union ou assimile, 04 reste du monde). Elle se déduit du pays de nationalité de la liste (la case « Nationalité » de la
    /// fiche), ou se choisit pour un pays hors de la liste (`droit/src/nationalite.rs` : `codification`,
    /// `codification_ue`, la liste servie, `servir`). Que portent la fiche, la DSN, l'état du personnel.
    pub enum CodeNationalite { Francaise = "01", UnionEuropeenne = "02", HorsUnionEuropeenne = "03", Inconnue = "04" }
}

choix! {
    /// Statut : artiste ou technicien ; écrit `artiste`, `technicien`. Que portent la fiche, les sections `par_statut`
    /// du barème (d'une catégorie aussi), la section d'un effet de seuil, les `statuts` de la réduction générale, le
    /// `statut` d'une ligne du bordereau et d'une grille des minima (absent : tous).
    pub enum Statut { Artiste = "artiste", Technicien = "technicien" }
}

impl socle::valeur_de_texte::Designation for Statut {}

choix! {
    /// S21.G00.40.002.
    pub enum StatutConventionnel { Cadre03 = "03", Cadre04 = "04", AgentDeMaitrise = "05", Employe06 = "06", Employe07 = "07" }
}

impl StatutConventionnel {
    /// Les classements d'un emploi non cadre (cahier technique DSN 2026.1, p. 182 : 03 cadre dirigeant, 04 autre cadre).
    pub const NON_CADRES: [StatutConventionnel; 3] = [StatutConventionnel::AgentDeMaitrise, StatutConventionnel::Employe06, StatutConventionnel::Employe07];

    /// Un classement de cadre (03, 04) ?
    pub fn cadre(self) -> bool {
        !StatutConventionnel::NON_CADRES.contains(&self)
    }
}

choix! {
    /// S21.G00.40.003.
    pub enum StatutCategorielRc { Cadre = "01", Extension = "02", NonCadre = "04" }
}

impl socle::valeur_de_texte::Designation for ProfessionDfs {}

choix! {
    /// La profession de la deduction forfaitaire specifique.
    pub enum ProfessionDfs {
        Musicien = "musicien",
        Choriste = "choriste",
        ChefOrchestre = "chef_orchestre",
        RegisseurTheatre = "regisseur_theatre",
        ArtisteDramatique = "artiste_dramatique",
        ArtisteLyrique = "artiste_lyrique",
        ArtisteChoregraphique = "artiste_choregraphique",
        ArtisteCinematographique = "artiste_cinematographique",
    }
}

choix! {
    pub enum AccordDfs { Contrat = "contrat", ConsentementAnnuel = "consentement_annuel", Refus = "refus" }
}

choix! {
    /// S21.G00.30.026 (le statut BOETH).
    pub enum StatutBoeth {
        S01 = "01", S02 = "02", S03 = "03", S04 = "04", S05 = "05", S06 = "06",
        S07 = "07", S08 = "08", S09 = "09", S10 = "10", S11 = "11", S12 = "12",
    }
}

choix! {
    /// L'artiste stagiaire de la CCNEAC, de 1re ou de 2e année : la case `stagiaire_ccneac` de la fiche du salarié, une
    /// case du métier : seule une grille qui la nomme l'ouvre, `minima::ParLaGrille`) : ce que lit la condition d'un
    /// abattement (`SiSalarie`, `AbattementDUneCategorie`.
    pub enum StagiaireCcneac { Premiere = "1", Deuxieme = "2" }
}

/// LA CATEGORIE D'UN SALARIE DANS LA CONVENTION : celle que nomment les clauses d'une convention
/// (`clauses-conventionnelles-base.json` : `categories.valeurs`, le preavis par categorie, la categorie d'un niveau 3090),
/// et le profil d'un salarie pour un engagement (`clauses::Profil`, que son metier dit). Une liste du logiciel, ecrite
/// par son texte. `NonCadre` : la clause qui vaut pour tous ceux qui ne sont pas cadres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CategorieConventionnelle {
    #[serde(rename = "artiste")]
    Artiste,
    #[serde(rename = "employe")]
    Employe,
    #[serde(rename = "technicien")]
    Technicien,
    #[serde(rename = "agent_de_maitrise")]
    AgentDeMaitrise,
    #[serde(rename = "cadre")]
    Cadre,
    #[serde(rename = "cadre_de_direction")]
    CadreDeDirection,
    #[serde(rename = "non_cadre")]
    NonCadre,
}

impl CategorieConventionnelle {
    /// Les sept, dans l'ordre de la liste.
    pub const TOUTES: [CategorieConventionnelle; 7] = [
        CategorieConventionnelle::Artiste,
        CategorieConventionnelle::Employe,
        CategorieConventionnelle::Technicien,
        CategorieConventionnelle::AgentDeMaitrise,
        CategorieConventionnelle::Cadre,
        CategorieConventionnelle::CadreDeDirection,
        CategorieConventionnelle::NonCadre,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            CategorieConventionnelle::Artiste => "artiste",
            CategorieConventionnelle::Employe => "employe",
            CategorieConventionnelle::Technicien => "technicien",
            CategorieConventionnelle::AgentDeMaitrise => "agent_de_maitrise",
            CategorieConventionnelle::Cadre => "cadre",
            CategorieConventionnelle::CadreDeDirection => "cadre_de_direction",
            CategorieConventionnelle::NonCadre => "non_cadre",
        }
    }

    /// Celle dont le code est `code`, si elle est des sept.
    pub fn du_code(code: &str) -> Option<CategorieConventionnelle> {
        CategorieConventionnelle::TOUTES.into_iter().find(|c| c.as_str() == code)
    }

    /// LA CATEGORIE QU'UNE CONVENTION NOMME dans ses clauses (`clauses-conventionnelles-base.json`) : l'une des sept,
    /// `non_cadre` compris ; une autre se refuse.
    pub fn de_la_convention(texte: &str) -> R<CategorieConventionnelle> {
        match CategorieConventionnelle::du_code(texte) {
            Some(c) => Ok(c),
            None => Err(socle::refus!(
                "Catégorie dans la convention : {} n'en est pas une ({}).",
                socle::fichiers::repr(texte),
                CategorieConventionnelle::TOUTES.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")
            )),
        }
    }
}

impl socle::valeur_de_texte::Designation for CategorieConventionnelle {}

impl std::fmt::Display for CategorieConventionnelle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for CategorieConventionnelle {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

choix! {
    /// LES DEUX MODELES DU BULLETIN (`documents::bulletin`, ou chacun se decrit) : le simplifie, le modele de l'arrete
    /// du 25/02/2016, art. 1, I ; le complet, le meme bulletin suivi d'une page annexe qui detaille chaque cotisation.
    /// La case `modele_bulletin` de la fiche Employeur (la compagnie, pour tous) et de la fiche d'un salarie (qui
    /// l'emporte) ; la charge de la route de son bulletin d'exemple.
    pub enum ModeleBulletin { Simplifie = "simplifié", Complet = "complet" }
}

choix! {
    /// LE NOMBRE DE PAGES D'UN CONTRAT que la compagnie choisit (la case `pages_du_contrat` de la fiche Employeur) : son texte
    /// s'ecrit aussi gros, ou aussi petit, qu'il le faut pour les remplir (`fabrique_pdf::forme::Description::nombre_de_pages`).
    pub enum PagesDuContrat { Une = "1", Deux = "2", Trois = "3", Quatre = "4" }
}

impl PagesDuContrat {
    pub fn nombre(self) -> std::num::NonZeroUsize {
        const DEUX: std::num::NonZeroUsize = std::num::NonZeroUsize::MIN.saturating_add(1);
        match self {
            PagesDuContrat::Une => std::num::NonZeroUsize::MIN,
            PagesDuContrat::Deux => DEUX,
            PagesDuContrat::Trois => DEUX.saturating_add(1),
            PagesDuContrat::Quatre => DEUX.saturating_add(2),
        }
    }
}

choix! {
    /// LE VEHICULE PERSONNEL D'UN SALARIE (la case `vehicule_personnel` de sa fiche), tel que le bareme kilometrique de
    /// l'administration fiscale les distingue (brochure pratique de l'impot sur le revenu, traitements et salaires,
    /// tableaux 5 a 7, `atelier/reference/sources/impots-bareme-kilometrique/`) : une voiture, une moto ou un scooter de
    /// plus de 50 cm3, un cyclomoteur (« Moins de 50 cm3 »). `kilometrique::Vehicule` en fait le vehicule du calcul.
    pub enum VehiculePersonnel { Voiture = "voiture", Moto = "moto", Cyclomoteur = "cyclomoteur" }
}

impl socle::valeur_de_texte::Designation for VehiculePersonnel {}

choix! {
    /// LA PUISSANCE ADMINISTRATIVE D'UN VEHICULE PERSONNEL (la case `puissance_vehicule` de la fiche d'un salarie), par
    /// les tranches du bareme kilometrique : celles des voitures (tableau 5 : « 3 CV et moins » a « 7 CV et plus »), puis
    /// celles des motos (tableau 6 : « 1 ou 2 CV », « 3, 4 ou 5 CV », « plus de 5 CV »). Un cyclomoteur n'en a pas
    /// (tableau 7, par sa seule cylindree). Celles d'un vehicule se lisent par `kilometrique::puissances_de`.
    pub enum PuissanceAdministrative {
        TroisCvEtMoins = "3_cv_et_moins",
        QuatreCv = "4_cv",
        CinqCv = "5_cv",
        SixCv = "6_cv",
        SeptCvEtPlus = "7_cv_et_plus",
        UnOuDeuxCv = "1_ou_2_cv",
        TroisAQuatreOuCinqCv = "3_4_ou_5_cv",
        PlusDeCinqCv = "plus_de_5_cv",
    }
}

impl socle::valeur_de_texte::Designation for PuissanceAdministrative {}

/// LES MODELES DU BULLETIN SONT UNE LISTE QU'UNE CHARGE LIT (`modele` de `bulletin-modele-apercu`) ; son libelle est son
/// nom.
impl socle::liste::ListeFermee for ModeleBulletin {
    const TOUTES: &'static [ModeleBulletin] = &ModeleBulletin::TOUS;

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(self.nom())
    }
}

impl ModeleBulletin {
    pub const TOUS: [ModeleBulletin; 2] = [ModeleBulletin::Simplifie, ModeleBulletin::Complet];

    pub fn nom(self) -> &'static str {
        match self {
            ModeleBulletin::Simplifie => "Simplifié",
            ModeleBulletin::Complet => "Complet",
        }
    }

    /// Son ecriture dans l'adresse d'un apercu : sans accent (`simplifie`, `complet`).
    pub fn dans_l_adresse(self) -> &'static str {
        match self {
            ModeleBulletin::Simplifie => "simplifie",
            ModeleBulletin::Complet => "complet",
        }
    }

    /// Le modele qu'ecrit l'adresse d'un apercu (sans accent, ou avec), s'il en est un.
    pub fn de_l_adresse(v: &str) -> Option<ModeleBulletin> {
        match v {
            "simplifie" | "simplifié" => Some(ModeleBulletin::Simplifie),
            "complet" => Some(ModeleBulletin::Complet),
            _ => None,
        }
    }
}

use socle::date::JourDeLaSemaine;

/// Un jour de la semaine est un choix d'une case (les jours travailles) : ses valeurs sont ses noms.
impl FormeDeCase for JourDeLaSemaine {
    const SORTE: SorteDeCase = SorteDeCase::Choix;
    const VALEURS: &'static [&'static str] = &JourDeLaSemaine::NOMS;
}

impl Choix for JourDeLaSemaine {
    fn code(&self) -> &'static str {
        self.nom()
    }
}

choix! {
    /// L'ANNEXE DE LA CONVENTION DE LA STRUCTURE, celle de son activite principale : une des six de la 3090 (« 1 » a
    /// « 6 ») ou de la 3252 (« I » a « VI », « pour l'ensemble de leurs salariés », art. 1er de chacune,
    /// KALIARTI000050299545). Les annexes qu'une convention a sont celles de sa table (`minima::Convention::annexes`) :
    /// la fiche n'offre qu'elles (`routes::fiches::rendue`).
    pub enum AnnexeConvention { A1 = "1", A2 = "2", A3 = "3", A4 = "4", A5 = "5", A6 = "6", AI = "I", AII = "II", AIII = "III", AIV = "IV", AV = "V", AVI = "VI" }
}

impl socle::valeur_de_texte::Designation for AnnexeConvention {}

impl socle::valeur_de_texte::Designation for Secteur2121 {}

choix! {
    pub enum Secteur2121 { Phonographique = "phonographique", Livre = "livre", Musique = "musique" }
}

choix! {
    pub enum TypeRadio1922 { T1 = "1", T2 = "2", T3 = "3" }
}

choix! {
    pub enum JaugeAnnexe1 { JusquA200 = "<=200", De201A500 = "201-500", PlusDe500 = ">500" }
}

choix! {
    pub enum Subrogation { Oui = "oui" }
}

choix! {
    pub enum JoursFeriesChomes { Tous = "tous", PremierMaiSeulement = "1er mai seulement" }
}

choix! {
    pub enum PlafondTempsPartiel { Proratise = "proratisé", Entier = "entier" }
}

choix! {
    /// LE PREMIER MOIS DE L'ANNEE DES HEURES SUPPLEMENTAIRES (le contingent annuel et les paliers annuels d'une convention,
    /// C. trav. L3121-30 et L3121-33) quand un accord collectif fixe une autre annee que l'annee civile ; vide, la case dit l'annee civile
    /// (aucun texte en vigueur ne date l'annee ; choix de l'editeur, Leandre, 21/12/2026 :
    /// « année civile avec une case pour changer dans avancé »).
    pub enum DebutAnneeHeuresSupplementaires {
        Fevrier = "février", Mars = "mars", Avril = "avril", Mai = "mai", Juin = "juin",
        Juillet = "juillet", Aout = "août", Septembre = "septembre", Octobre = "octobre", Novembre = "novembre", Decembre = "décembre",
    }
}

impl DebutAnneeHeuresSupplementaires {
    /// Son mois de l'annee.
    pub fn mois(self) -> socle::mois::MoisDeLAnnee {
        use DebutAnneeHeuresSupplementaires as D;
        let rang = match self {
            D::Fevrier => 1, D::Mars => 2, D::Avril => 3, D::Mai => 4, D::Juin => 5,
            D::Juillet => 6, D::Aout => 7, D::Septembre => 8, D::Octobre => 9, D::Novembre => 10, D::Decembre => 11,
        };
        socle::mois::MoisDeLAnnee::TOUS[rang]
    }
}

choix! {
    /// Option de l'employeur pour la DFS : une case de sa fiche, une condition de la DFS d'un salarié. « Non » est une
    /// reponse : la compagnie ne l'applique a personne ; vide, elle ne l'a pas dit.
    pub enum OptionDfs { NonAppliquee = "non", AccordCollectif = "accord_collectif", AccordCse = "accord_cse", AccordIndividuel = "accord_individuel" }
}

choix! {
    pub enum RepresentationPersonnel { Aucune = "aucune", Csec = "csec", CseAdherentFnas = "cse_adherent_fnas", Cse = "cse" }
}

choix! {
    pub enum SanteSuspension { Suspendue = "suspendue", Maintenue = "maintenue" }
}

choix! {
    /// S21.G00.44 : le motif de non-assujettissement a la taxe d'apprentissage.
    pub enum MotifNonAssujettissement {
        M001 = "001", M002 = "002", M003 = "003", M004 = "004", M005 = "005", M006 = "006", M007 = "007", M008 = "008",
        M009 = "009", M010 = "010", M011 = "011", M012 = "012", M013 = "013", M014 = "014", M015 = "015", M016 = "016",
        M017 = "017", M018 = "018", M019 = "019",
    }
}

impl socle::valeur_de_texte::Designation for MotifNonAssujettissement {}

impl socle::valeur_de_texte::ValeurDeTexte for MotifNonAssujettissement {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        <Self as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        socle::valeur_de_texte::code_dit_dans(texte, self.as_str())
    }
}

choix! {
    pub enum Tva { Assujettie = "assujettie", Exoneree = "exoneree" }
}

choix! {
    pub enum RegimePrevoyance { Contrat = "contrat" }
}

choix! {
    pub enum ExtensionT2 { Tous = "tous", Cadres = "cadres" }
}

choix! {
    /// S20.G00.07.004.
    pub enum Civilite { Monsieur = "01", Madame = "02" }
}

// ------------------------------------------------------------- les structures

cases! {
    /// Le compte bancaire (IBAN, BIC).
    pub struct Banque, cles CaseBanque { Iban(Iban) = "iban" => iban, Bic(Bic) = "bic" => bic }
}

/// LE NUMERO CONGES SPECTACLES D'UN SALARIE, OU QU'IL N'EN A PAS (`num_conges_spectacles`). Le numero est celui que la
/// caisse lui donne a son immatriculation, qu'il demande en ligne, ou que l'employeur demande pour un salarie de
/// nationalite etrangere (Audiens, mode d'emploi employeur : « Tout salarié doit […] effectuer une demande
/// d'immatriculation en ligne », « Si le salarié est de nationalité étrangère, l'employeur doit procéder à son
/// immatriculation » : `atelier/reference/sources/audiens-dsn/audiens-conges-spectacles-mode-emploi-employeur-20261030.txt`,
/// l. 168-180). « N'en a pas » dit que cette demande est a faire. Il s'ecrit `{"numero": "…"}` ou
/// `{"sans_numero": true}`, ce que la fiche montre en deux parties ; un texte seul, la forme d'avant, se lit comme un
/// numero et se reecrit dans la neuve au premier enregistrement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumeroCongesSpectacles {
    Numero(String),
    SansNumero,
}

impl NumeroCongesSpectacles {
    /// Le numero, s'il est dit et non vide.
    pub fn numero(&self) -> Option<&str> {
        match self {
            NumeroCongesSpectacles::Numero(n) if !n.trim().is_empty() => Some(n),
            NumeroCongesSpectacles::Numero(_) | NumeroCongesSpectacles::SansNumero => None,
        }
    }

    /// Le salarie n'a pas de numero : sa demande d'immatriculation est a faire.
    pub fn sans_numero(&self) -> bool {
        matches!(self, NumeroCongesSpectacles::SansNumero)
    }
}

/// Les deux parties ecrites de `NumeroCongesSpectacles`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartiesCongesSpectacles {
    #[serde(skip_serializing_if = "Option::is_none")]
    numero: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sans_numero: Option<bool>,
}

/// Ce qu'une fiche ecrit dans la case : ses deux parties, ou un texte seul (la forme d'avant).
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum CongesSpectaclesEcrit {
    Texte(String),
    Parties(PartiesCongesSpectacles),
}

impl Serialize for NumeroCongesSpectacles {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            NumeroCongesSpectacles::Numero(n) => PartiesCongesSpectacles { numero: Some(n.clone()), sans_numero: None },
            NumeroCongesSpectacles::SansNumero => PartiesCongesSpectacles { numero: None, sans_numero: Some(true) },
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for NumeroCongesSpectacles {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        match CongesSpectaclesEcrit::deserialize(d)? {
            CongesSpectaclesEcrit::Texte(n) => Ok(NumeroCongesSpectacles::Numero(n)),
            CongesSpectaclesEcrit::Parties(p) => match (p.numero, p.sans_numero) {
                (Some(_), Some(true)) => Err(D::Error::custom("un numéro Congés Spectacles, ou « n'en a pas » : pas les deux")),
                (Some(n), Some(false) | None) => Ok(NumeroCongesSpectacles::Numero(n)),
                (None, Some(true)) => Ok(NumeroCongesSpectacles::SansNumero),
                (None, Some(false) | None) => Err(D::Error::custom("ni numéro Congés Spectacles, ni « n'en a pas » : la case vide s'écrit null")),
            },
        }
    }
}

impl FormeDeCase for NumeroCongesSpectacles {
    const SORTE: SorteDeCase = SorteDeCase::Structure;
    fn cases() -> Vec<Declaree> {
        vec![declaree::<String>("numero"), declaree::<bool>("sans_numero")]
    }
}

texte_borne! {
    /// LE CODE DE DISTRIBUTION A L'ETRANGER d'un salarie qui habite hors du systeme postal francais (S21.G00.30.012,
    /// X [1,50] : `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`, l. 262-265) : « obligatoire pour une adresse
    /// ne relevant pas du système postal français (code pays renseigné) et interdit pour une adresse relevant du système
    /// postal français » (`chapitre-4-controles.txt`, l. 723-725).
    pub struct CodeDeDistributionALEtranger : AuPlus 50 "caractères" par caracteres, sorte Texte,
        "« {texte} » a {n} caractères : un code de distribution à l'étranger en a {max} au plus, ce que la DSN écrit \
(S21.G00.30.012). Corrigez-le";
}

/// L'ADRESSE D'UN SALARIE QUI HABITE HORS DU SYSTEME POSTAL FRANCAIS (`residence_a_l_etranger`) : ce que seule une telle
/// adresse a. La DSN la declare sans code postal, avec son pays (S21.G00.30.011) et son code de distribution
/// (S21.G00.30.012) ; la voie (S21.G00.30.008) et la localite (S21.G00.30.010, facultative a l'etranger) restent les
/// cases `adresse` et `commune` de la fiche (`atelier/reference/norme-dsn/texte/chapitre-4-controles.txt`, l. 750-758).
/// Son pays est exige : la case ne dit rien d'autre qu'une adresse a l'etranger, et une adresse sans pays n'en est pas une.
///
/// LE DOMICILE FISCAL EN FRANCE (`domicile_fiscal_en_france`) : on peut habiter a l'etranger et garder en France son
/// domicile fiscal, en y exercant son activite professionnelle a titre principal, par exemple (CGI, art. 4 B, 1, b :
/// `atelier/reference/sources/legi-entrepot/articles.jsonl.gz`, cle `["impots","4 B"]`). Une case a cocher : cochee, il
/// l'y a ; pas cochee, il ne l'y a pas (`cochee`). Pour une adresse en France, elle n'existe pas (`DomicileFiscal`).
///
/// L'IMPOT RESERVE A SON PAYS PAR UNE CONVENTION FISCALE (`exonere_par_une_convention`) : une convention entre la France
/// et le pays ou il habite peut reserver l'impot de son salaire a ce pays (« La convention prévoit l'imposition exclusive
/// dans le pays de résidence (exemple, cas des "travailleurs frontaliers") » : ni retenue, ni prelevement, fiche
/// net-entreprises 2981, `atelier/reference/sources/net-entreprises-base-connaissances/
/// net-entreprises-fiche2981-ras-pas-non-residents-20260309.txt`) ; sa cotisation maladie reste celle d'un non-resident
/// (CSS L131-9 : « exonérés en tout ou partie d'impôts directs en application d'une convention ou d'un accord
/// international »). Une case a cocher, qui n'a de sens que pour un domicile fiscal hors de France.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidenceALEtranger {
    pub pays: socle::pays::PaysHorsDuSystemePostal,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_distribution: Option<CodeDeDistributionALEtranger>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domicile_fiscal_en_france: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exonere_par_une_convention: Option<bool>,
}

impl ResidenceALEtranger {
    /// Son domicile fiscal : en France si la case est cochee ; hors de France sinon, avec sa retenue a la source, que
    /// la case de la convention ecarte.
    pub fn domicile_fiscal(&self) -> DomicileFiscal {
        if cochee(self.domicile_fiscal_en_france) {
            DomicileFiscal::EnFrance
        } else if cochee(self.exonere_par_une_convention) {
            DomicileFiscal::HorsDeFrance(RetenueALaSource::ExclueParUneConvention)
        } else {
            DomicileFiscal::HorsDeFrance(RetenueALaSource::Due)
        }
    }
}

impl FormeDeCase for ResidenceALEtranger {
    const SORTE: SorteDeCase = SorteDeCase::Structure;
    fn cases() -> Vec<Declaree> {
        vec![
            declaree::<socle::pays::PaysHorsDuSystemePostal>("pays"),
            declaree::<CodeDeDistributionALEtranger>("code_distribution"),
            declaree::<bool>("domicile_fiscal_en_france"),
            declaree::<bool>("exonere_par_une_convention"),
        ]
    }
}

/// LA RESIDENCE D'UN SALARIE, telle que sa fiche la dit (`ChampsSalarie::residence`) : dans le systeme postal francais,
/// par son code postal ; ou hors de lui, par son pays (`ResidenceALEtranger`). La DSN ecrit l'une ou l'autre, jamais les
/// deux (« Si le code postal est présent alors le code pays et le code de distribution à l'étranger sont absents et
/// réciproquement », CCH-12 de S21.G00.30.009 : `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`, l. 218-219).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Residence<'a> {
    EnFrance { code_postal: &'a str },
    ALEtranger(&'a ResidenceALEtranger),
}

/// LE DOMICILE FISCAL D'UN SALARIE : en France, ou hors de France (CGI, art. 4 B :
/// `atelier/reference/sources/legi-entrepot/articles.jsonl.gz`, cle `["impots","4 B"]`). Qui habite en France y a son
/// domicile fiscal (4 B, 1, a : « Les personnes qui ont en France leur foyer ou le lieu de leur séjour principal » ;
/// l'adresse de la fiche est celle de sa residence) ; qui habite a l'etranger le dit sur
/// sa fiche (`ResidenceALEtranger::domicile_fiscal`).
///
/// Domicile fiscal d'un salarié, en France ou hors de France : CGI, art. 4 B ; `ChampsSalarie::domicile_fiscal` : hors
/// de France, ni CSG ni CRDS, sa cotisation maladie, et la retenue à la source au lieu du prélèvement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomicileFiscal {
    EnFrance,
    HorsDeFrance(RetenueALaSource),
}

impl DomicileFiscal {
    /// Le salarie est-il assujetti a la CSG et a la CRDS ? Seulement domicilie en France pour l'impot (CSS L136-1,
    /// `atelier/reference/sources/code-de-la-securite-sociale/`). Ce qui ne va pas a la CSG ne va pas non plus au forfait
    /// social (BOSS, assiette generale, § 430, `atelier/reference/sources/boss/boss-assiette-generale-20260801.txt` : il
    /// « est prélevé sur les rémunérations ou gains exclus de l'assiette des cotisations de sécurité sociale mais
    /// assujettis à la contribution sociale généralisée (CSG). Ces deux conditions sont cumulatives » ;
    /// `engagement::calcul`, 7.6).
    pub fn assujetti_a_la_csg(self) -> bool {
        self == DomicileFiscal::EnFrance
    }
}

/// LA RETENUE A LA SOURCE D'UN SALARIE DOMICILIE HORS DE FRANCE (CGI 182 A et 182 A bis, a la place du prelevement :
/// CGI 204 D) : due, ou ecartee par une convention fiscale qui reserve l'impot a son pays (fiche net-entreprises 2981 :
/// « Non (même si la DGFiP transmet au verseur de revenus un taux via le CRM, celui-ci ne doit pas être appliqué) »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetenueALaSource {
    Due,
    ExclueParUneConvention,
}

cases! {
    /// La complementaire sante d'un permanent : le niveau souscrit et la composition couverte.
    pub struct SanteSvp, cles CaseSanteSvp {
        Niveau(crate::forme_bareme::NiveauDeGarantie) = "niveau" => niveau,
        Conjoint(bool) = "conjoint" => conjoint,
        Enfants(socle::compte::Compte) = "enfants" => enfants,
    }
}

choix! {
    /// QUAND PART LE VERSEMENT DES SALAIRES : la case `quand` du jour du versement (`VersementEcrit`).
    pub enum QuandDuVersement {
        FinDuMois = "fin_du_mois",
        FinDuContrat = "fin_du_contrat",
        JourDuMois = "jour_du_mois",
        JourDuMoisSuivant = "jour_du_mois_suivant",
    }
}

cases! {
    /// LE JOUR DU VERSEMENT TEL QUE LA CASE DE LA FICHE ENTREPRISE L'ECRIT (`date_de_versement_permanents`,
    /// `date_de_versement_intermittents`) : quand, et le numero du jour pour un jour du mois ou du mois suivant. Seul
    /// `crate::versement::Versement` le lit et l'ecrit.
    pub struct VersementEcrit {
        quand: QuandDuVersement,
        #[serde(default, deserialize_with = "socle::grandeurs::lu::compte::option::deserialize")]
        jour: usize,
    }
}

cases! {
    /// Les conges a la reprise, lus sur le dernier bulletin de l'ancien logiciel.
    pub struct CongesReprise {
        date: Jour,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        report: JoursOuvrables,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        acquis_report: JoursOuvrables,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        remuneration_report: Montant,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        acquis: JoursOuvrables,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        pris: JoursOuvrables,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        remuneration_periode: Montant,
        /// Ce qu'il gagne par mois a la reprise ; vide : le brut de son dernier mois repris (`engagement::conges::salaire_a_la_reprise`).
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        salaire_du_mois: Montant,
    }
}

cases! {
    /// LES CUMULS DE L'ANNEE CIVILE A LA REPRISE : ce que l'ancien logiciel avait cumule pour le salarie dans l'annee de
    /// `date`, avant elle (le premier jour du premier mois que PuppetPaie paie), et que ses pieces ne disent pas. Chaque
    /// cumul a son texte, qui le compte par an : la deduction forfaitaire specifique deja pratiquee, en euros (arrete du
    /// 4 septembre 2025, art. 9, I : « dans la limite de 7 600 euros par année civile », `atelier/reference/sources/dfs/`) ;
    /// les heures supplementaires deja payees, que le contingent annuel et les paliers annuels d'une convention comptent
    /// (C. trav. L3121-30 et L3121-33, `atelier/reference/sources/code-du-travail/articles-20261110.md`) ; le montant net
    /// des heures en plus deja exonere d'impot sur le revenu (CGI 81 quater : « une limite annuelle égale à 7 500 € »,
    /// `atelier/reference/sources/code-general-des-impots/articles-20261110.md`) ; le salaire d'apprenti deja laisse non
    /// imposable (CGI 81 bis) ; les salaires et les plafonds de la Securite sociale, que la regularisation de l'annee somme (CSS
    /// R. 242-2, II : `engagement::conges::masse_des_reprises`) ; ce que la compagnie a paye de prevoyance et de mutuelle (CSS
    /// D. 242-1 : `engagement::conges::prevoyance_des_mois_anterieurs`) ; d'un intermittent, les salaires deja soumis a la retraite
    /// (`engagement::conges::retraite_des_mois_anterieurs`). Vide n'est pas zero : un cumul que la
    /// reprise tait se lit sur les pieces de l'ancien logiciel (`engagement::conges`).
    pub struct CumulsReprise, cles CaseCumulsReprise {
        Date(Jour) = "date" => date,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        DeductionForfaitaire(Montant) = "deduction_forfaitaire" => deduction_forfaitaire,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        HeuresSupplementaires(socle::grandeurs::HeuresSupplementaires) = "heures_supplementaires" => heures_supplementaires,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        HeuresEnPlusExonerees(Montant) = "heures_en_plus_exonerees" => heures_en_plus_exonerees,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        ApprentiNonImposable(Montant) = "apprenti_non_imposable" => apprenti_non_imposable,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        Remuneration(Montant) = "remuneration" => remuneration,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        Plafonds(Montant) = "plafonds" => plafonds,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        PrevoyancePatronale(Montant) = "prevoyance_patronale" => prevoyance_patronale,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        SoumisALaRetraite(Montant) = "soumis_a_la_retraite" => soumis_a_la_retraite,
    }
}

impl FormeDeCase for crate::pas::TauxRecu {
    const SORTE: SorteDeCase = SorteDeCase::Structure;
    fn cases() -> Vec<Declaree> {
        vec![
            declaree::<crate::pas::TauxDePas>("taux"),
            declaree::<crate::type_taux_pas::TypeDeTauxPas>(stringify!(r#type)),
            declaree::<crate::pas::IdentifiantDuTauxPas>("identifiant"),
            declaree::<socle::paris::Moment>("mis_a_disposition"),
            declaree::<Mois>("en_retour_de"),
        ]
    }
}

cases! {
    /// Le contact de la medecine du travail interne (S20.G00.07).
    pub struct ContactSanteTravail, cles CaseContactSanteTravail, parties separees {
        NomPrenomAffichage(String) = "nom_prenom_affichage" => nom_prenom_affichage,
        NomPrenom(String) = "nom_prenom" => nom_prenom,
        Tel(String) = "tel" => tel,
        Email(Courriel) = "email" => email,
    }
}

cases! {
    pub struct TauxPrevoyance {
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        t1_non_cadre: Taux,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        t1_cadre: Taux,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        part_patronale: Taux,
    }
}

cases! {
    /// La prevoyance des permanents, quand un contrat d'entreprise la fixe.
    pub struct PrevoyancePermanents { regime: RegimePrevoyance, taux: TauxPrevoyance, extension_t2: ExtensionT2, adhesion: String }
}

choix! {
    /// CE QU'UN MOIS COMMENCE COUTE DE MUTUELLE A UN SALARIE AU MOIS arrive ou parti en cours de mois, ou que sa dispense
    /// (`DispenseDeSante`) n'affilie qu'une partie du mois : la part de ses jours, ou le mois entier. L'organisme le dit dans le contrat de la compagnie ; aucun accord de branche ne le dit.
    pub enum MutuelleDUnMoisCommence { AuxJours = "aux_jours", MoisEntier = "mois_entier" }
}

cases! {
    pub struct SantePermanents {
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        taux_contrat: Taux,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        part_patronale: Taux,
        mois_commence: MutuelleDUnMoisCommence,
    }
}

cases! {
    /// Le bloc S21.G00.44 : la compagnie doit-elle la taxe sur les salaires.
    ///
    /// Assujettissement à la taxe sur les salaires : ce que la compagnie déclare : sa TVA, la part de ses recettes
    /// soumise, la franchise, l'association de 1679 A) ; chacune de ses cases est une clé de sa forme, comme celles de
    /// toute fiche (la macro `cases!`) : celles que le régime montre (`RegimeTaxeSalaires::champs`) et celle qu'ouvre
    /// le choix « assujettie ».
    pub struct AssujettissementALaTaxe, cles CaseDeLaTaxe {
        Tva(Tva) = "tva" => tva,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        PartTva(Taux) = "part_tva" => part_tva,
        SousFranchise(bool) = "sous_franchise" => sous_franchise,
        Association1679a(bool) = "association_1679a" => association_1679a,
    }
}

cases! {
    /// LA NOTIFICATION DE LA CARSAT d'ou viennent un code risque et un taux (retour DSN de nature 34,
    /// `routes::atmp::recue`) : le jour ou elle a paru, celui de son calcul, sa date d'effet.
    pub struct NotificationAtmp { le: Jour, calcul: Jour, effet: Jour }
}

choix! {
    /// D'OU VIENT UNE LIGNE DU TAUX AT/MP (`routes::atmp`) : la saisie, l'import des DSN reprises, la notification
    /// de la CARSAT recue avec les retours, le taux collectif de l'arrete de l'annee.
    pub enum ProvenanceAtmp { Saisie = "saisie", Import = "import", Notification = "notification", Arrete = "arrete" }
}

cases! {
    /// UNE LIGNE DU CODE RISQUE ET DU TAUX AT/MP du siege (`taux_atmp` de la fiche) ou d'un autre etablissement
    /// (`etablissements`), datee comme toute la configuration : le taux vaut a partir de `depuis` (la date d'effet de la
    /// notification), pour l'annee de cette date (`bareme::taux_atmp_de_l_annee`) ; `provenance` dit qui l'a ecrite,
    /// `notification` celle d'ou elle vient.
    ///
    /// Taux AT/MP : la ligne datée de la case : code risque, taux, depuis, provenance, notification ; le barème d'une
    /// année la porte, `Pile.taux_atmp`, et le refus d'un établissement à part, `Pile.taux_atmp_manque`. Ses formes, à
    /// leur porte : la notification d'une CARSAT, `envois::retours::TauxAtmpNotifie`, que la seule
    /// `routes::atmp::recue` fait ligne de la case ; ce qu'un scénario du banc annonce,
    /// `envois::organismes_simules::TauxAtmpAnnonce` ; la ligne d'un CTP qui prend le taux du barème,
    /// `droit::organismes::TauxAtDuBareme`, une forme de `organismes-base.json`.
    pub struct TauxAtmp, cles CaseTauxAtmp {
        CodeRisque(crate::bareme::CodeRisqueAt) = "code_risque" => code_risque,
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        Valeur(Taux) = "valeur" => valeur,
        Depuis(Jour) = "depuis" => depuis,
        Provenance(ProvenanceAtmp) = "provenance" => provenance,
        Notification(NotificationAtmp) = "notification" => notification,
    }
}

cases! {
    /// L'ANCIENNE FORME du versement mobilite d'un etablissement, tapee a la main : son taux et le code INSEE de sa commune.
    /// Elle se lit encore (une installation l'a ecrite) : un taux de zero y disait que l'etablissement n'en paie pas, ce que
    /// dit aujourd'hui `Etablissement::moins_de_onze_salaries` ; le reste se lit desormais de son adresse et de la table de
    /// l'Urssaf (`bareme::surcharger`). Le premier enregistrement de la fiche la reecrit dans la neuve, et n'en garde que le
    /// code INSEE tant que l'adresse ne donne pas la commune.
    pub struct VersementMobilite, cles CaseVersementMobilite {
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::option::serialize")]
        Taux(Taux) = "taux" => taux,
        CodeInsee(CodeInsee) = "code_insee" => code_insee,
    }
}

cases! {
    /// UN AUTRE ETABLISSEMENT que le siege : son SIRET (et le NIC qui s'en lit), son adresse (et la forme declaree qui se
    /// fabrique de la lisible), son ouverture, son taux AT/MP, et s'il emploie moins de onze salaries dans la zone de son
    /// versement mobilite.
    pub struct Etablissement, cles CaseEtablissement {
        Libelle(String) = "libelle" => libelle,
        Siret(Siret) = "siret" => siret,
        Nic(Nic) = "nic" => nic,
        AdresseAffichage(String) = "adresse_affichage" => adresse_affichage,
        Adresse(LigneAdresse) = "adresse" => adresse,
        ComplementAdresseAffichage(String) = "complement_adresse_affichage" => complement_adresse_affichage,
        ComplementAdresse(LigneAdresse) = "complement_adresse" => complement_adresse,
        CodePostal(CodePostal) = "code_postal" => code_postal,
        CommuneAffichage(String) = "commune_affichage" => commune_affichage,
        Commune(CommuneEmployeur) = "commune" => commune,
        Ouverture(Jour) = "ouverture" => ouverture,
        TauxAtmp(TauxAtmp) = "taux_atmp" => taux_atmp,
        /// Moins de onze salaries dans la zone de sa commune : il n'y paie pas le versement mobilite (CGCT, L. 2333-64, I :
        /// « l'effectif salarie employe dans chacune des zones »).
        MoinsDeOnzeSalaries(bool) = "moins_de_onze_salaries" => moins_de_onze_salaries,
        VersementMobilite(VersementMobilite) = "versement_mobilite" => versement_mobilite,
    }
}

impl Etablissement {
    /// L'ANCIENNE FORME ECRIVAIT UN TAUX DE ZERO (`VersementMobilite`) : il disait soit que la commune de l'etablissement
    /// n'avait pas de versement mobilite, soit qu'il y employait moins de onze salaries. La table de l'Urssaf tranche au
    /// jour de la paie (`moins_de_onze_au`, `bareme::versements_mobilite`).
    pub fn ancien_zero(&self) -> bool {
        self.versement_mobilite.as_ref().and_then(|v| v.taux).is_some_and(Taux::est_nul)
    }

    /// IL EMPLOIE MOINS DE ONZE SALARIES DANS LA ZONE DE SA COMMUNE, au jour `jour` : la coche. L'ancien zero
    /// (`ancien_zero`) ne le disait que si sa commune avait un versement mobilite ce jour-la ; sans elle, ou sans commune
    /// connue, il ne dit rien de l'effectif.
    pub fn moins_de_onze_au(&self, jour: &Jour) -> R<bool> {
        if cochee(self.moins_de_onze_salaries) {
            return Ok(true);
        }
        if !self.ancien_zero() {
            return Ok(false);
        }
        match self.commune_du_versement_mobilite()? {
            Some(c) => Ok(crate::mobilite::de_la_commune(&c, jour)?.vm.is_some()),
            None => Ok(false),
        }
    }

    /// LA COMMUNE DE SON ADRESSE, par son code postal et le nom ecrit (`communes::de_l_adresse`).
    pub fn commune_de_l_adresse(&self) -> R<Option<crate::communes::CommuneDeLaPoste>> {
        match self.code_postal.portee() {
            Some(cp) => crate::communes::de_l_adresse(cp.as_ref(), self.commune_affichage.remplie().or(self.commune.portee()).as_deref()),
            None => Ok(None),
        }
    }

    /// LA COMMUNE DE SON VERSEMENT MOBILITE : celle de son adresse ; sinon (un CEDEX, un nom que La Poste n'ecrit pas
    /// ainsi) le code INSEE que l'ancienne forme a ecrit (`VersementMobilite`), qui disait deja la commune.
    pub fn commune_du_versement_mobilite(&self) -> R<Option<CodeInsee>> {
        Ok(match self.commune_de_l_adresse()? {
            Some(c) => Some(c.code_insee),
            None => self.versement_mobilite.as_ref().and_then(|v| v.code_insee.clone()),
        })
    }
}

cases! {
    /// UN VOLONTAIRE EN SERVICE CIVIQUE que la compagnie accueille : ni salarie, ni paie, ni declaration. Le registre du
    /// personnel l'inscrit (C. trav. L. 1221-13), et l'etat des virements lui vire sa prestation (`droit::service_civique`).
    pub struct ServiceCivique, cles CaseServiceCivique {
        Prenom(String) = "prenom" => prenom,
        Nom(String) = "nom" => nom,
        Debut(Jour) = "debut" => debut,
        Fin(Jour) = "fin" => fin,
        Iban(Iban) = "iban" => iban,
        /// La compagnie la lui sert en nature (repas, transport, logement) : rien ne se vire.
        EnNature(bool) = "en_nature" => en_nature,
    }
}

cases! {
    pub struct Signataire, cles CaseSignataire, parties separees {
        PrenomAffichage(String) = "prenom_affichage" => prenom_affichage,
        NomAffichage(String) = "nom_affichage" => nom_affichage,
        Prenom(String) = "prenom" => prenom,
        Nom(String) = "nom" => nom,
        Fonction(String) = "fonction" => fonction,
        Tel(Telephone) = "tel" => tel,
        Email(Courriel) = "email" => email,
    }
}

cases! {
    /// Le contact DSN (S20.G00.07).
    pub struct DeclarantDsn, cles CaseDeclarantDsn, parties separees {
        Civilite(Civilite) = "civilite" => civilite,
        NomPrenomAffichage(String) = "nom_prenom_affichage" => nom_prenom_affichage,
        NomPrenom(String) = "nom_prenom" => nom_prenom,
        Tel(Telephone) = "tel" => tel,
        Email(Courriel) = "email" => email,
        Qualite(String) = "qualite" => qualite,
    }
}

cases! {
    /// Le declarant inscrit au service DSN de net-entreprises, tel qu'inscrit (`envois::transport::declarant`).
    pub struct Declarant { siret: Siret, nom: String, prenom: String }
}

cases! {
    /// Le compte DPAE d'urssaf.fr (`envois::releve_retours`) : son titulaire, son SIRET (celui de l'entreprise sinon), son
    /// service.
    pub struct ApiDpae { nom: String, prenom: String, siret: Siret, service: String }
}

// ------------------------------------------------------------------ les fiches

fiche! {
    /// LA FICHE D'UN SALARIE a un jour.
    pub struct ChampsSalarie, datee FicheSalarieDatee, changement ChangementSalarie, cles CaseSalarie {
        CodeSalarie(Matricule) = "code_salarie" => code_salarie,
        InitialesContrat(String) = "initiales_contrat" => initiales_contrat,
        NomAffichage(String) = "nom_affichage" => nom_affichage,
        Nom(NomDeclare) = "nom" => nom,
        NomUsage(NomDUsage) = "nom_usage" => nom_usage,
        PrenomAffichage(String) = "prenom_affichage" => prenom_affichage,
        Prenom(PrenomDeclare) = "prenom" => prenom,
        Pseudonyme(String) = "pseudonyme" => pseudonyme,
        Nir(Nir) = "nir" => nir,
        NirCle(CleNir) = "nir_cle" => nir_cle,
        Sexe(Sexe) = "sexe" => sexe,
        DateNaissance(Jour) = "date_naissance" => date_naissance,
        LieuNaissance(LieuNaissance) = "lieu_naissance" => lieu_naissance,
        LieuNaissanceAffichage(String) = "lieu_naissance_affichage" => lieu_naissance_affichage,
        DepartementNaissance(DepartementNaissance) = "departement_naissance" => departement_naissance,
        PaysNaissance(socle::pays::CodePays) = "pays_naissance" => pays_naissance,
        CodeNationaliteDsn(CodeNationalite) = "code_nationalite_dsn" => code_nationalite_dsn,
        PaysNationalite(socle::pays::CodePays) = "pays_nationalite" => pays_nationalite,
        PaysNationaliteHorsListe(String) = "pays_nationalite_hors_liste" => pays_nationalite_hors_liste,
        Adresse(String) = "adresse" => adresse,
        AdresseAffichage(String) = "adresse_affichage" => adresse_affichage,
        CodePostal(CodePostalDuSalarie) = "code_postal" => code_postal,
        Commune(String) = "commune" => commune,
        CommuneAffichage(String) = "commune_affichage" => commune_affichage,
        ResidenceALEtranger(ResidenceALEtranger) = "residence_a_l_etranger" => residence_a_l_etranger,
        Email(Courriel) = "email" => email,
        Banque(Banque) = "banque" => banque,
        NumCongesSpectacles(NumeroCongesSpectacles) = "num_conges_spectacles" => num_conges_spectacles,
        EmploiAffichage(String) = "emploi_affichage" => emploi_affichage,
        Emploi(String) = "emploi" => emploi,
        PcsEse(CodePcsEse) = "pcs_ese" => pcs_ese,
        CodeEmploiFt(CodeEmploiFt) = "code_emploi_ft" => code_emploi_ft,
        Statut(Statut) = "statut" => statut,
        StatutConventionnel(StatutConventionnel) = "statut_conventionnel" => statut_conventionnel,
        StatutCategorielRc(StatutCategorielRc) = "statut_categoriel_rc" => statut_categoriel_rc,
        DeductionForfaitaire(ProfessionDfs) = "deduction_forfaitaire" => deduction_forfaitaire,
        DeductionForfaitaireAccord(AccordDfs) = "deduction_forfaitaire_accord" => deduction_forfaitaire_accord,
        StatutBoeth(StatutBoeth) = "statut_boeth" => statut_boeth,
        ClassementConventionnel(String) = "classement_conventionnel" => classement_conventionnel,
        DateAnciennete(Jour) = "date_anciennete" => date_anciennete,
        Actif(bool) = "actif" => actif,
        AnniversaireDroits(Jour) = "anniversaire_droits" => anniversaire_droits,
        ModeleBulletin(ModeleBulletin) = "modele_bulletin" => modele_bulletin,
        TauxPas(crate::pas::TauxRecu) = "taux_pas" => taux_pas,
        VehiculePersonnel(VehiculePersonnel) = "vehicule_personnel" => vehicule_personnel,
        PuissanceVehicule(PuissanceAdministrative) = "puissance_vehicule" => puissance_vehicule,
        VehiculeElectrique(bool) = "vehicule_electrique" => vehicule_electrique,
    }
    pieces CasePieceSalarie {
        /// LES CASES D'UN SALARIE AU MOIS : sa complementaire sante, sa prevoyance, ses jours, ses conges
        /// repris. Seul le calcul d'un engagement paye au mois les ouvre (`natures::AuMois`).
        permanent: Permanent, CasesDuPermanent, crate::natures::AuMois {
            SanteSvp(SanteSvp) = "sante_svp" => sante_svp,
            JoursTravailles(Vec<JourDeLaSemaine>) = "jours_travailles" => jours_travailles,
            ForfaitJours(bool) = "forfait_jours" => forfait_jours,
            SanteDispense(String) = "sante_dispense" => sante_dispense,
            SanteDispenseDepuis(Jour) = "sante_dispense_depuis" => sante_dispense_depuis,
            SanteDispenseJusquAu(Jour) = "sante_dispense_jusqu_au" => sante_dispense_jusqu_au,
            PrevoyanceBrancheDepuis(Jour) = "prevoyance_branche_depuis" => prevoyance_branche_depuis,
            CongesReprise(CongesReprise) = "conges_reprise" => conges_reprise,
        }
        /// LES CASES DU METIER : ce que seule une grille des minima qui vise le metier d'un engagement lit (l'echelon de
        /// la CCNEAC, le poste depuis lequel une anciennete se compte, l'artiste stagiaire, l'experience de la 3241).
        /// Seule une grille trouvee les ouvre (`minima::ParLaGrille`).
        metier: Metier, CasesDuMetier, crate::minima::ParLaGrille {
            EchelonCcneac(EchelonCcneac) = "echelon_ccneac" => echelon_ccneac,
            PosteDepuis(Jour) = "poste_depuis" => poste_depuis,
            StagiaireCcneac(StagiaireCcneac) = "stagiaire_ccneac" => stagiaire_ccneac,
            Experimente3241(bool) = "experimente_3241" => experimente_3241,
        }
        /// LA REPRISE DES CUMULS DE L'ANNEE : ce que seuls les cumuls de l'annee civile lisent, quand une paie de
        /// l'annee a ete reprise d'un ancien logiciel. Seule une paie reprise l'ouvre (`RepriseDesCumuls`).
        reprise: Reprise, CasesDeLaReprise, RepriseDesCumuls {
            CumulsReprise(CumulsReprise) = "cumuls_reprise" => cumuls_reprise,
        }
    }
    memoires {
        /// LE MATRICULE DONNE D'OFFICE : celui que le moteur a donne a la fiche neuve dont personne n'avait dit le
        /// matricule (le suivant, `routes::fiches::ecriture`, `completer_neuve`). Le matricule de la fiche est d'office
        /// tant qu'il est celui-ci, de tout temps ; une DSN reprise qui arrive le remplace par celui qu'elle declare,
        /// tant que rien d'ici ne l'a engage (`routes::importation::matricules`).
        matricule_d_office: Matricule = "matricule_d_office",
    }
    non_lues {
        /// LA CATEGORIE DANS LA CONVENTION, une case retiree : le metier de chaque engagement la dit (`clauses::profil`).
        categorie_conventionnelle = "categorie_conventionnelle",
    }
}

fiche! {
    /// LA FICHE DE L'ENTREPRISE a un jour (son siege et, en `etablissements`, les autres).
    pub struct ChampsEntreprise, datee FicheEntrepriseDatee, changement ChangementEntreprise, cles CaseEntreprise {
        NomAffichage(String) = "nom_affichage" => nom_affichage,
        RaisonSociale(RaisonSociale) = "raison_sociale" => raison_sociale,
        Siren(Siren) = "siren" => siren,
        Nic(Nic) = "nic" => nic,
        Siret(Siret) = "siret" => siret,
        Naf(CodeNaf) = "naf" => naf,
        CodeUrssaf(String) = "code_urssaf" => code_urssaf,
        Adresse(LigneAdresse) = "adresse" => adresse,
        AdresseAffichage(String) = "adresse_affichage" => adresse_affichage,
        ComplementAdresse(LigneAdresse) = "complement_adresse" => complement_adresse,
        ComplementAdresseAffichage(String) = "complement_adresse_affichage" => complement_adresse_affichage,
        CodePostal(CodePostal) = "code_postal" => code_postal,
        Commune(CommuneEmployeur) = "commune" => commune,
        CommuneAffichage(String) = "commune_affichage" => commune_affichage,
        Idcc(Idcc) = "idcc" => idcc,
        AnnexeConvention(AnnexeConvention) = "annexe_convention" => annexe_convention,
        Secteur2121(Secteur2121) = "secteur_2121" => secteur_2121,
        TypeRadio1922(TypeRadio1922) = "type_radio_1922" => type_radio_1922,
        CinquanteSalaries3241(bool) = "cinquante_salaries_3241" => cinquante_salaries_3241,
        PlafondCongesSpectacles(bool) = "plafond_conges_spectacles" => plafond_conges_spectacles,
        UrssafCompte(String) = "urssaf_compte" => urssaf_compte,
        MedecineTravail(CodeMedecine) = "medecine_travail" => medecine_travail,
        ContactSanteTravail(ContactSanteTravail) = "contact_sante_travail" => contact_sante_travail,
        LicenceSpectacle(String) = "licence_spectacle" => licence_spectacle,
        FranceTravailDossierRecouvrement(String) = "france_travail_dossier_recouvrement" => france_travail_dossier_recouvrement,
        CongesspectaclesAdherent(String) = "congesspectacles_adherent" => congesspectacles_adherent,
        OrganisationPatronale(crate::forme_bareme::OrganisationPatronale) = "organisation_patronale" => organisation_patronale,
        OrganisationPatronaleDepuis(Jour) = "organisation_patronale_depuis" => organisation_patronale_depuis,
        EmploieDesPermanents(bool) = "emploie_des_permanents" => emploie_des_permanents,
        DateDeVersementIntermittents(crate::versement::Versement) = "date_de_versement_intermittents" => date_de_versement_intermittents,
        /// L'heure d'embauche que la DPAE declare (`declarations::dpae::heure_d_embauche`).
        HeureEmbauche(socle::paris::HeureDuJour) = "heure_embauche" => heure_embauche,
        JoursFeriesChomes(JoursFeriesChomes) = "jours_feries_chomes" => jours_feries_chomes,
        DeductionForfaitaireOption(OptionDfs) = "deduction_forfaitaire_option" => deduction_forfaitaire_option,
        /// Avec la deduction forfaitaire, les frais rembourses cotisent aussi (`calcul::dfs_applicable`).
        CotiserSurLesFrais(bool) = "cotiser_sur_les_frais" => cotiser_sur_les_frais,
        PlafondArtisteJoursPayes(bool) = "plafond_artiste_jours_payes" => plafond_artiste_jours_payes,
        PremiereEmbauche(Jour) = "premiere_embauche" => premiere_embauche,
        TaxeSurLesSalaires(AssujettissementALaTaxe) = "taxe_sur_les_salaires" => taxe_sur_les_salaires,
        TaxeApprentissageMotifNonAssujettissement(MotifNonAssujettissement) = "taxe_apprentissage_motif_non_assujettissement" => taxe_apprentissage_motif_non_assujettissement,
        TauxAtmp(TauxAtmp) = "taux_atmp" => taux_atmp,
        Etablissements(Vec<Etablissement>) = "etablissements" => etablissements,
        ServicesCiviques(Vec<ServiceCivique>) = "services_civiques" => services_civiques,
        Signataire(Signataire) = "signataire" => signataire,
        DeclarantDsn(DeclarantDsn) = "declarant_dsn" => declarant_dsn,
        Declarant(Declarant) = "declarant" => declarant,
        ApiDpae(ApiDpae) = "api_dpae" => api_dpae,
        Banque(Banque) = "banque" => banque,
        CourrielNom(String) = "courriel_nom" => courriel_nom,
        CourrielSignature(String) = "courriel_signature" => courriel_signature,
        ModeleBulletin(ModeleBulletin) = "modele_bulletin" => modele_bulletin,
        PagesDuContrat(PagesDuContrat) = "pages_du_contrat" => pages_du_contrat,
    }
    pieces CasePieceEntreprise {
        /// LES CASES DE L'ENTREPRISE QUE SEUL LE CALCUL D'UN SALARIE AU MOIS LIT : la subrogation de son maintien, le
        /// jour de son versement, sa prevoyance et sa sante, son plafond a temps partiel, sa sante pendant une suspension
        /// non indemnisee, le debut de l'annee de ses heures supplementaires (`natures::AuMois`).
        permanent: Permanent, CasesDesPermanents, crate::natures::AuMois {
            SubrogationIj(Subrogation) = "subrogation_ij" => subrogation_ij,
            DateDeVersementPermanents(crate::versement::Versement) = "date_de_versement_permanents" => date_de_versement_permanents,
            PrevoyancePermanents(PrevoyancePermanents) = "prevoyance_permanents" => prevoyance_permanents,
            PlafondTempsPartiel(PlafondTempsPartiel) = "plafond_temps_partiel" => plafond_temps_partiel,
            SantePermanents(SantePermanents) = "sante_permanents" => sante_permanents,
            SanteSuspensionNonIndemnisee(SanteSuspension) = "sante_suspension_non_indemnisee" => sante_suspension_non_indemnisee,
            DebutAnneeHeuresSupplementaires(DebutAnneeHeuresSupplementaires) = "debut_annee_heures_supplementaires" => debut_annee_heures_supplementaires,
        }
        /// LES CASES D'UNE COMPAGNIE QUI EMPLOIE DES PERMANENTS : « au moins cinquante salaries », que seule la case
        /// « emploie des permanents » cochee ouvre (`ChampsEntreprise::avec_permanents`).
        avec_permanents: EmploieDesPermanents, CasesAvecPermanents, EmploieDesPermanents {
            CinquanteSalariesEtPlus(bool) = "cinquante_salaries_et_plus" => cinquante_salaries_et_plus,
        }
        /// LA JAUGE DE LA SALLE, que seule la prime d'anciennete d'un technicien de l'annexe I lit
        /// (`clauses::prime_anciennete`) : la cle de sa grille (`minima::ParLaGrille`).
        metier: Metier, CasesDuMetierEntreprise, crate::minima::ParLaGrille {
            JaugeAnnexe1(JaugeAnnexe1) = "jauge_annexe_1" => jauge_annexe_1,
        }
        /// LA REPRESENTATION DU PERSONNEL : seul un effectif qui laisse un comite exister l'ouvre
        /// (`contexte::UnCsePossible`).
        cse: Cse, CasesDuCse, crate::contexte::UnCsePossible {
            RepresentationPersonnel(RepresentationPersonnel) = "representation_personnel" => representation_personnel,
        }
        /// L'EXEMPTION DE LA CASC-SVP (3090, art. 4.22 B) : seule une compagnie d'au moins cinquante salaries dotee d'un
        /// comite l'ouvre (`ChampsEntreprise::exemption_casc`).
        casc: Casc, CasesDeLaCasc, ExemptionCasc {
            CascSvpExemptee(bool) = "casc_svp_exemptee" => casc_svp_exemptee,
        }
    }
    notes {
        /// D'ou vient le fichier (une compagnie d'essai le dit).
        note,
    }
    memoires {}
    non_lues {
        /// LE NUMERO D'AFFILIATION FRANCE TRAVAIL SPECTACLE, une case retiree : aucun calcul, document ni declaration
        /// ne le lisait.
        affiliation_france_travail = "affiliation_france_travail",
        /// LA CAISSE DE RETRAITE COMPLEMENTAIRE, une case retiree : aucun calcul, document ni declaration ne la lisait.
        retraite_complementaire = "retraite_complementaire",
        /// L'AFFICHAGE DES CONSEILS « LE SAVIEZ-VOUS ? », une case retiree avec eux.
        conseils = "conseils",
    }
}

choix! {
    /// Le genre d'un programme audiovisuel (2642) : les minima de ses techniciens en dependent.
    pub enum GenreAudiovisuel { Fiction = "fiction", Flux = "flux", Autre = "autre" }
}

choix! {
    /// Le format d'un film (3097) : les minima de ses comediens en dependent.
    pub enum FormatCinema { Long = "long", Court = "court" }
}

crate::cle_opaque! {
    /// LE CODE ANALYTIQUE D'UN SPECTACLE : la section ou l'export comptable ventile ses salaires bruts, une cle de la
    /// compagnie (la case `code_analytique` de sa fiche, les `sections` du plan comptable propre). Une saisie se lit sans
    /// ses blancs de bord. Ce que le logiciel du comptable en admet se dit a part (`declarations::champs`, la largeur de
    /// sa zone : `documents::etats_compta`).
    pub struct CodeAnalytique, "code analytique";
}

impl FormeDeCase for CodeAnalytique {
    const SORTE: SorteDeCase = SorteDeCase::Texte;
    const RANGER: Option<fn(&str) -> String> = Some(sans_blancs_de_bord);
}

fiche! {
    /// LA FICHE D'UN SPECTACLE a un jour (`config/spectacles.json`). Ses notes, ecrites par l'import, disent d'ou il
    /// vient et le titre que les bulletins de l'ancien logiciel proposent (`declarations::demarrage`).
    pub struct ChampsSpectacle, datee FicheSpectacleDatee, changement ChangementSpectacle, cles CaseSpectacle {
        Titre(String) = "titre" => titre,
        NumeroObjet(NumeroObjetSpectacle) = "numero_objet" => numero_objet,
        PremiereRepresentation(Jour) = "premiere_representation" => premiere_representation,
        CodeAnalytique(CodeAnalytique) = "code_analytique" => code_analytique,
        GenreAudiovisuel(GenreAudiovisuel) = "genre_audiovisuel" => genre_audiovisuel,
        EmissionTv1734(bool) = "emission_tv_1734" => emission_tv_1734,
        FormatCinema(FormatCinema) = "format_cinema" => format_cinema,
        DerogationAnnexeIii3097(bool) = "derogation_annexe_iii_3097" => derogation_annexe_iii_3097,
        Actif(bool) = "actif" => actif,
    }
    pieces CasePieceSpectacle {}
    notes {
        /// D'ou vient la fiche (ce que l'import a lu).
        note,
        titre_propose,
        titre_lu_dans,
    }
    memoires {}
    non_lues {
        /// LES AUTRES NOMS D'UN SPECTACLE, une case retiree : l'import d'une installation posee l'a ecrite, vide.
        alias = "alias",
    }
}

impl FormeDeCase for crate::emplois::AnnexeChomage {
    const SORTE: SorteDeCase = SorteDeCase::Choix;
}

fiche! {
    /// UNE RUBRIQUE TELLE QU'UN FICHIER L'ECRIT, case par case : livree (`rubriques-base.json`, de tout temps), ou la
    /// compagnie par-dessus, case par case, datee comme toute la configuration (`config/rubriques-compagnie.json`).
    /// `catalogue::construire` en fait la `Rubrique` du calcul.
    pub struct ChampsRubrique, datee RubriqueDatee, changement ChangementRubrique, cles CaseRubrique {
        Libelle(String) = "libelle" => libelle,
        Unite(crate::catalogue::Unite) = "unite" => unite,
        Nature(crate::catalogue::NatureDeRubrique) = "nature" => nature,
        Saisie(Vec<crate::catalogue::CaseSaisie>) = "saisie" => saisie,
        Soumis(bool) = "soumis" => soumis,
        Imposable(bool) = "imposable" => imposable,
        CongesSpectacles(bool) = "conges_spectacles" => conges_spectacles,
        Sens(socle::grandeurs::Signe) = "sens" => sens,
        HeuresForfait(HeuresParUnite) = "heures_forfait" => heures_forfait,
        Plafond(crate::catalogue::Unite) = "plafond" => plafond,
        Aem(crate::catalogue::Unite) = "aem" => aem,
        DsnType(crate::catalogue::DsnTypeDeRubrique) = "dsn_type" => dsn_type,
        DsnAutresBruts(crate::autre_revenu_brut::AutreElementDeRevenuBrut) = "dsn_autres_bruts" => dsn_autres_bruts,
        Annexe(crate::emplois::AnnexeChomage) = "annexe" => annexe,
        ComptePour(crate::catalogue::ComptePour) = "compte_pour" => compte_pour,
        SalaireDeBase(bool) = "salaire_de_base" => salaire_de_base,
        Retabli(bool) = "retabli" => retabli,
        Suspension(bool) = "suspension" => suspension,
        ArretDeTravail(bool) = "arret_de_travail" => arret_de_travail,
        CongesPris(bool) = "conges_pris" => conges_pris,
        DsnBloc52(crate::type_de_prime::TypeDePrime) = "dsn_bloc52" => dsn_bloc52,
        Dit(String) = "dit" => dit,
        HorsDesChoix(bool) = "hors_des_choix" => hors_des_choix,
    }
    pieces CasePieceRubrique {}
    notes {
        /// Ce que la rubrique est, et pourquoi elle est ainsi (une rubrique sortie des choix : pourquoi).
        note,
    }
    memoires {
        /// LA RUBRIQUE DONT ELLE EST LA COPIE (`catalogue::RubriquesDeLaCompagnie::copier`, Leandre, 02/12/2026 : une
        /// compagnie qui veut « Cachet » plutot que « Cachet de représentation » copie et renomme) : elle se paie et se
        /// declare exactement comme elle, ses cases ecrites (son nom) par-dessus. Une rubrique de la compagnie qui ne
        /// copie rien ne l'ecrit pas.
        copie_de: crate::catalogue::CodeDeRubrique = "copie_de",
    }
    non_lues {
        /// LES LIMITES DES ANNEXES VIII ET X, deux cases retirees : la loi les fixe (`allocation::Allocation`), une compagnie
        /// ne les choisit pas.
        plafond_mensuel = "plafond_mensuel",
        plafond_annuel_heures = "plafond_annuel_heures",
        /// LA SOURCE, une case retiree : ce que la compagnie veut en dire est dans sa `note`.
        source = "source",
    }
}

/// Les trois fiches que la table des cases juge (`FicheSaisie`).
macro_rules! fiche_saisie {
    ($($plate:ident = $nom:ident),*) => {
        $(
            impl FicheSaisie for $plate {
                const NOM: NomDeFiche = NomDeFiche::$nom;
                fn ecrite_au_chemin(&self, k: CaseDeFiche, chemin: &[&str]) -> MotEcrit {
                    $plate::ecrite_au_chemin(self, k, chemin)
                }
                fn lire_cases(o: &socle::forme::Objet) -> R<(Self, Vec<FauteDeCase>)> {
                    $plate::lire_cases_de_la_fiche(o, NomDeFiche::$nom.nom())
                }
                fn valeur_ecrite(&self, k: CaseDeFiche) -> Option<ValeurDeCase> {
                    $plate::valeur_ecrite(self, k)
                }
                fn est_vide(&self) -> bool {
                    $plate::est_vide(self)
                }
                fn fondre(&mut self, autre: &Self) {
                    $plate::fondre(self, autre)
                }
                fn completer_de(&mut self, autre: &Self) {
                    $plate::completer_de(self, autre)
                }
                fn prendre(&mut self, autre: &Self, k: CaseDeFiche) {
                    $plate::prendre(self, autre, k)
                }
                fn cases_dites(&self) -> Vec<CaseDeFiche> {
                    $plate::cases_dites(self)
                }
                fn notes_dites(&self) -> Vec<(NoteDeFiche, &str)> {
                    $plate::notes_dites(self)
                }
                fn prendre_la_note(&mut self, autre: &Self, note: NoteDeFiche) {
                    $plate::prendre_la_note(self, autre, note)
                }
            }
        )*
    };
}
fiche_saisie!(ChampsEntreprise = Entreprise, ChampsSalarie = Salarie, ChampsSpectacle = Spectacle);

impl ChampsSpectacle {
    /// Archivee : `actif: false`. L'absence vaut actif.
    pub fn archivee(&self) -> bool {
        self.actif.dite() == Some(&false)
    }
}

/// UN SPECTACLE TROUVE (`contexte::Contexte::spectacle`) : sa cle dans `config/spectacles.json`, et sa fiche au jour.
#[derive(Debug, Clone, PartialEq)]
pub struct Spectacle {
    pub cle: IdSpectacle,
    pub champs: ChampsSpectacle,
}

impl std::ops::Deref for Spectacle {
    type Target = ChampsSpectacle;
    fn deref(&self) -> &ChampsSpectacle {
        &self.champs
    }
}

impl ChampsSalarie {
    /// « NOM Prénom », tel que l'ecran le nomme (`socle::texte::salarie_nomme`) : le nom et le prenom d'usage, sinon ceux de
    /// l'etat civil. `None` : la fiche ne nomme personne.
    pub fn nomme(&self) -> Option<String> {
        socle::texte::salarie_nomme(self.nom.portee(), self.nom_affichage.portee(), self.prenom.portee(), self.prenom_affichage.portee())
    }

    /// LE SEXE DU SALARIE, la seule ecriture de cette regle : celui que dit son NIR (`Nir::sexe`), sinon la case `sexe` ;
    /// aucun si ni l'un ni l'autre ne le dit.
    pub fn sexe(&self) -> Option<Sexe> {
        match self.nir.dite().and_then(Nir::sexe) {
            Some(s) => Some(s),
            None => self.sexe,
        }
    }

    /// Ce que la fiche dit de la nationalite (`crate::nationalite`, S21.G00.30.013).
    pub fn nationalite(&self) -> crate::nationalite::Nationalite {
        crate::nationalite::Nationalite::nouvelle(
            self.code_nationalite_dsn.dite().copied(),
            self.pays_nationalite.dite().cloned(),
            self.pays_nationalite_hors_liste.portee(),
            self.nomme(),
        )
    }

    /// Le pays de naissance tel que la DSN le declare (S21.G00.30.015, `socle::pays::de_naissance`).
    pub fn pays_de_naissance(&self) -> R<Option<String>> {
        let qui = [self.prenom.portee(), self.nom.portee()].into_iter().flatten().collect::<Vec<_>>().join(" ").trim().to_string();
        self.pays_naissance.as_ref().map(|code| socle::pays::de_naissance(code, &qui)).transpose()
    }

    /// Archivee : `actif: false`. L'absence vaut actif.
    pub fn archivee(&self) -> bool {
        self.actif.dite() == Some(&false)
    }

    /// LA FICHE D'UN MOIS, AVEC L'ADRESSE DU PREMIER JOUR DE CE MOIS (`premier`, la fiche ce jour-la) : le mois d'un
    /// depart a l'etranger reste au prelevement a la source, celui d'un retour a la retenue (fiche net-entreprises 2981,
    /// `net-entreprises-fiche2981-ras-pas-non-residents-20260309.txt`, l. 108-118 : « Sur le mois du départ à l'étranger,
    /// il convient de : Soumettre les revenus imposables versés à l'individu au Prélèvement à la source »). Une fiche
    /// nee dans le mois n'a pas d'adresse au premier jour : la sienne est celle du mois.
    pub fn avec_l_adresse_du_premier_jour(mut self, premier: &ChampsSalarie) -> ChampsSalarie {
        if premier.est_vide() {
            return self;
        }
        self.adresse = premier.adresse.clone();
        self.adresse_affichage = premier.adresse_affichage.clone();
        self.code_postal = premier.code_postal.clone();
        self.commune = premier.commune.clone();
        self.commune_affichage = premier.commune_affichage.clone();
        self.residence_a_l_etranger = premier.residence_a_l_etranger.clone();
        self
    }

    /// LE DOMICILE FISCAL DU SALARIE (`DomicileFiscal`), a la date de la fiche : hors de France, ce que dit son adresse a
    /// l'etranger (`ResidenceALEtranger::domicile_fiscal`) ; en France, pour qui n'a pas d'adresse a l'etranger. Une
    /// adresse a l'etranger se dit comme une case qu'on coche : sans elle, le salarie habite en France, et sa paie n'a pas
    /// besoin de son code postal pour le savoir.
    pub fn domicile_fiscal(&self) -> DomicileFiscal {
        match &self.residence_a_l_etranger {
            Some(r) => r.domicile_fiscal(),
            None => DomicileFiscal::EnFrance,
        }
    }
}

impl FicheSalarie {
    /// OU HABITE LE SALARIE (`Residence`) : son code postal dit une adresse du systeme postal francais, sa case
    /// `residence_a_l_etranger` une adresse hors de lui. Les deux se contredisent (CCH-12 de S21.G00.30.009) et la fiche le
    /// dit ; ni l'un ni l'autre : le code postal manque.
    pub fn residence(&self) -> R<Residence<'_>> {
        match (self.code_postal.portee(), &self.residence_a_l_etranger) {
            (Some(code_postal), None) => Ok(Residence::EnFrance { code_postal }),
            (None, Some(r)) => Ok(Residence::ALEtranger(r)),
            (Some(cp), Some(r)) => Err(socle::refus!(
                "La fiche dit un code postal ({}) et un pays de résidence ({}) : une adresse est en France ou à l'étranger. Videz celui qui n'est plus juste.",
                cp,
                r.pays.code()
            )),
            (None, None) => Err(self.a_remplir(CaseSalarie::CodePostal).manque()),
        }
    }

    /// LA VILLE D'UN DOCUMENT QUI IMPRIME L'ADRESSE DU SALARIE, apres sa voie : le code (postal en France, de distribution
    /// a l'etranger, que la DSN exige aussi : `chapitre-4-controles.txt`, l. 723-725) et la localite `commune` (celle que le document choisit, lisible ou
    /// declaree), suivie du pays a l'etranger. En France la commune s'exige ; a l'etranger elle est facultative, comme
    /// en DSN (`atelier/reference/norme-dsn/texte/chapitre-4-controles.txt`, l. 750-758).
    pub fn ville_de_residence(&self, commune: Option<&str>) -> R<(String, String)> {
        let commune = commune.filter(|c| !c.trim().is_empty());
        match self.residence()? {
            Residence::EnFrance { code_postal } => Ok((code_postal.to_string(), commune.ok_or_else(|| self.a_remplir(CaseSalarie::Commune).manque())?.to_string())),
            Residence::ALEtranger(r) => {
                let code = r.code_distribution.as_ref().ok_or_else(|| self.sans_code_de_distribution())?;
                let ville = [commune.map(str::to_string), Some(r.pays.nom()?)].into_iter().flatten().collect::<Vec<_>>().join(", ");
                Ok((code.to_string(), ville))
            }
        }
    }

    /// SA NATIONALITE TELLE QUE LA DSN LA DECLARE (`nationalite::codification_ue`), S21.G00.30.013 : ni code ni pays, elle
    /// manque a sa fiche.
    pub fn nationalite_declaree(&self) -> R<CodeNationalite> {
        crate::nationalite::codification_ue(&self.nationalite())?.ok_or_else(|| self.a_remplir(CaseSalarie::PaysNationalite).manque())
    }

    /// Son adresse a l'etranger n'a pas de code de distribution.
    pub fn sans_code_de_distribution(&self) -> socle::echec::Echec {
        let case = self.a_remplir(CaseSalarie::ResidenceALEtranger);
        let phrase = format!("Il manque le code de distribution de l'adresse à l'étranger {}.", case.ou.de_qui());
        case.refus(socle::echec::Classe::Manque, phrase)
    }
}

impl ChampsEntreprise {
    /// Le NIC du siege, tel que la fiche le dit.
    pub fn nic_principal(&self) -> Option<&Nic> {
        self.nic.dite()
    }

    /// Les volontaires en service civique que la compagnie accueille ou a accueillis.
    pub fn services_civiques(&self) -> impl Iterator<Item = &ServiceCivique> {
        self.services_civiques.dite().into_iter().flatten()
    }

    /// Les etablissements autres que le siege.
    pub fn secondaires(&self) -> Vec<&Etablissement> {
        let nic = self.nic.dite();
        self.etablissements.dite().into_iter().flatten().filter(|e| e.nic.dite() != nic).collect()
    }

    /// L'autre etablissement de ce NIC, `None` : le siege, ou un NIC que la fiche ne porte pas.
    pub fn etablissement(&self, nic: &Nic) -> Option<&Etablissement> {
        self.secondaires().into_iter().find(|e| e.nic.dite() == Some(nic))
    }

    /// Le NIC du siege, puis celui de chaque autre etablissement : une DSN par etablissement. Chacun s'exige : sans lui,
    /// la DSN de l'etablissement ne s'ecrit pas.
    pub fn nics(&self) -> R<Vec<Nic>> {
        std::iter::once(self.nic.exigee(self, CaseEntreprise::Siret)).chain(self.secondaires().iter().map(|e| e.nic.exigee(*e, CaseEtablissement::Nic))).map(|n| n.cloned()).collect()
    }

    /// Les feries qu'elle chome, tels que `crate::feries::chomes` les lit ; `None` : la fiche n'en dit rien.
    pub fn feries_chomes(&self) -> Option<JoursFeriesChomes> {
        self.jours_feries_chomes.dite().copied()
    }

    /// La cle des cases d'une compagnie qui emploie des permanents : sa case « emploie des permanents » cochee.
    pub fn avec_permanents(&self) -> Option<EmploieDesPermanents> {
        self.emploie_des_permanents.oui().then_some(EmploieDesPermanents(()))
    }

    /// LA CLE DE L'EXEMPTION DE LA CASC-SVP : la compagnie compte au moins cinquante salaries, un comite peut exister, et
    /// la fiche dit un CSE (`cse` ou `cse_adherent_fnas` ; le CSE conventionnel de la CCNEAC n'est pas celui de la 3090).
    pub fn exemption_casc(&self, _cinquante: &crate::contexte::CinquanteSalaries, cse: &crate::contexte::UnCsePossible) -> Option<ExemptionCasc> {
        matches!(self.cse.ouvrir(cse).representation_personnel.code(), Some("cse" | "cse_adherent_fnas")).then_some(ExemptionCasc(()))
    }

    /// Le nom de la compagnie tel que l'ecran le dit : le nom d'usage, sinon la raison sociale.
    pub fn nommee(&self) -> Option<&str> {
        self.nom_affichage.remplie().or_else(|| self.raison_sociale.portee())
    }
}

/// LA FICHE D'UN SALARIE A UN JOUR, avec sa cle : ce que lit tout ce qui le paie ou le declare.
#[derive(Debug, Clone, PartialEq)]
pub struct FicheSalarie {
    pub id: IdSalarie,
    pub champs: ChampsSalarie,
}

impl std::ops::Deref for FicheSalarie {
    type Target = ChampsSalarie;
    fn deref(&self) -> &ChampsSalarie {
        &self.champs
    }
}

impl std::ops::DerefMut for FicheSalarie {
    fn deref_mut(&mut self) -> &mut ChampsSalarie {
        &mut self.champs
    }
}

/// LA DISPENSE DE SANTE D'UN PERMANENT : son motif et ses bornes. Les accords de branche deposes en donnent : la dispense de
/// l'assure individuel « ne peut jouer que jusqu'a l'echeance du contrat individuel », celle d'une couverture collective se
/// justifie chaque annee, et le salarie « cessant de justifier » de son cas adhere (CCN 3090, art. 9.2 et 9.2.2 b et d,
/// `atelier/reference/sources/kali-3090-accord-sante-permanents-20240719-20261011.md` ; CCNEAC XII.2.1.8.1 b,
/// `kali-1285-accord-frais-de-sante-20260130-20261011.md` l. 78). Hors de ses bornes, il est affilie : la paie
/// (`bareme::sans_sante`, `calcul::plafond_de_la_sante`), la DSN (`dsn::rattachements`) et la portabilite le lisent ici.
#[derive(Debug, Clone, PartialEq)]
pub struct DispenseDeSante {
    pub motif: String,
    pub depuis: Option<Jour>,
    pub jusqu_au: Option<Jour>,
}

impl DispenseDeSante {
    /// Le salarie est-il dispense ce jour-la ?
    pub fn couvre(&self, jour: &Jour) -> bool {
        self.depuis.is_none_or(|d| d <= *jour) && self.jusqu_au.is_none_or(|j| *jour <= j)
    }

    /// L'est-il tous les jours de `periode` ?
    pub fn couvre_tout(&self, periode: &socle::date::Periode) -> bool {
        self.couvre(&periode.debut()) && self.couvre(&periode.fin())
    }
}

impl CasesDuPermanent {
    /// Sa dispense de sante. `None` : aucune ; des dates sans motif, ou a l'envers, n'en sont pas une : la fiche les fait
    /// corriger (`declarations::champs`), et il est affilie.
    pub fn dispense_de_sante(&self) -> Option<DispenseDeSante> {
        let motif = self.sante_dispense.remplie()?.to_string();
        let (depuis, jusqu_au) = (self.sante_dispense_depuis.dite().copied(), self.sante_dispense_jusqu_au.dite().copied());
        match (depuis, jusqu_au) {
            (Some(d), Some(j)) if j < d => None,
            _ => Some(DispenseDeSante { motif, depuis, jusqu_au }),
        }
    }

    /// LES JOURS DE `periode` OU IL EST AFFILIE A LA SANTE : tous, hors ceux de sa dispense ; au plus deux suites de jours,
    /// avant elle et apres.
    pub fn affilie_a_la_sante(&self, periode: &socle::date::Periode) -> R<Vec<socle::date::Periode>> {
        let Some(d) = self.dispense_de_sante() else { return Ok(vec![*periode]) };
        let mut affilie = Vec::new();
        if let Some(depuis) = d.depuis.filter(|x| *x > periode.debut()) {
            affilie.push(socle::date::Periode::du_au(periode.debut(), depuis.veille()?.min(periode.fin()))?);
        }
        if let Some(jusqu_au) = d.jusqu_au.filter(|x| *x < periode.fin()) {
            affilie.push(socle::date::Periode::du_au(jusqu_au.lendemain()?.max(periode.debut()), periode.fin())?);
        }
        Ok(affilie)
    }
}

/// LA FICHE QUE LA PAIE D'UN CONTRAT LIT : celle du salarie a la date de la periode, telle que l'engagement la voit (son
/// emploi l'emporte, `emplois::emploi_de`), avec ce que le contrat y ajoute : la convention de l'employeur
/// (`caisse_conges::intermittent`), l'etablissement de rattachement (S21.G00.11.001), et la sante suspendue d'un mois
/// sans indemnisation (`bareme::sans_sante`), et son metier (`MetierDuContrat`). Elle s'ecrit a cote de la paie
/// (`engagement::relire::FichesDuCalcul`) par sa forme (`Figee`) et se relit telle quelle (`lire`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "Figee")]
pub struct SalarieDuContrat {
    pub fiche: FicheSalarie,
    pub idcc_de_l_employeur: Option<Idcc>,
    pub etablissement: Option<Nic>,
    pub sante_suspendue: Option<String>,
    /// Son metier. Prive : chaque construction le dit (`de_la_carte`, `sans_carte`, `avec_le_metier_de_la_carte`), et
    /// ce que la paie en lit passe par `metier_de_la_carte` et `metier_de_la_paie`.
    metier: MetierDuContrat,
}

/// LE METIER D'UN CONTRAT, et d'ou il vient : la paie lit celui que la carte choisit, sinon celui que nomme le code
/// declare de la fiche (`emplois::metier_paye`). Une paie calculee l'ecrit tel qu'elle l'a lu (`Figee::metier`), et sa
/// relecture le prend de la, sans rien relire d'aujourd'hui (ni le catalogue livre, ni `config/metiers-crees.json`).
#[derive(Debug, Clone, PartialEq)]
enum MetierDuContrat {
    /// Celui que la carte de l'engagement choisit, lu (`emplois::CodeEmploi::metier`).
    DeLaCarte(crate::emplois::Metier),
    /// La carte n'en choisit pas, ou la fiche est faite sans elle : celui que nomme le code declare de la fiche, lu
    /// quand on le demande (`metier_de_la_paie`) ; aucun, si le code n'en nomme pas.
    DuCode,
    /// Celui que nommait le code declare de la fiche au calcul de la paie, la carte n'en choisissant pas (`fige`, et la
    /// relecture d'une fiche ecrite).
    DuCodeLu(crate::emplois::Metier),
    /// Au calcul de la paie, ni la carte ni le code declare de la fiche ne nommaient de metier (`fige`, et la relecture
    /// d'une fiche ecrite) : la relecture n'en cherche pas aujourd'hui.
    Aucun,
    /// Une fiche ecrite avant que son metier s'ecrive. La relecture d'une paie le repose de la carte
    /// (`engagement::relire`).
    NonEcrit,
}

/// Le metier ecrit d'une fiche figee : celui que la carte choisit, celui que nommait le code declare, ou aucun.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum MetierEcrit {
    DeLaCarte(crate::emplois::MetierFige),
    DuCodeDeclare(crate::emplois::MetierFige),
    Aucun,
}

/// La forme ecrite de `SalarieDuContrat` : la cle du salarie, ses champs, et ce que le contrat y ajoute.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Figee {
    cle: IdSalarie,
    champs: ChampsSalarie,
    #[serde(skip_serializing_if = "Option::is_none")]
    idcc_de_l_employeur: Option<Idcc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    etablissement: Option<Nic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sante_suspendue: Option<String>,
    /// Le metier de la paie, tel que son calcul l'a lu (`aucun` : elle n'en avait pas) ; absent : la fiche est ecrite
    /// avant qu'il s'ecrive (`MetierDuContrat::NonEcrit`).
    #[serde(skip_serializing_if = "Option::is_none")]
    metier: Option<MetierEcrit>,
}

impl From<Figee> for SalarieDuContrat {
    fn from(f: Figee) -> SalarieDuContrat {
        let metier = match f.metier {
            Some(MetierEcrit::DeLaCarte(m)) => MetierDuContrat::DeLaCarte(m.into()),
            Some(MetierEcrit::DuCodeDeclare(m)) => MetierDuContrat::DuCodeLu(m.into()),
            Some(MetierEcrit::Aucun) => MetierDuContrat::Aucun,
            None => MetierDuContrat::NonEcrit,
        };
        SalarieDuContrat {
            fiche: FicheSalarie { id: f.cle, champs: f.champs },
            idcc_de_l_employeur: f.idcc_de_l_employeur,
            etablissement: f.etablissement,
            sante_suspendue: f.sante_suspendue,
            metier,
        }
    }
}

impl Figee {
    /// La forme ecrite de `s` : son metier, celui que la paie lit (`metier_de_la_paie`).
    fn de(s: &SalarieDuContrat) -> R<Figee> {
        let metier = match &s.metier {
            MetierDuContrat::DeLaCarte(m) => Some(MetierEcrit::DeLaCarte(m.clone().into())),
            MetierDuContrat::DuCodeLu(m) => Some(MetierEcrit::DuCodeDeclare(m.clone().into())),
            MetierDuContrat::DuCode => Some(match s.metier_de_la_paie()? {
                Some(m) => MetierEcrit::DuCodeDeclare(m.into()),
                None => MetierEcrit::Aucun,
            }),
            MetierDuContrat::Aucun => Some(MetierEcrit::Aucun),
            // Une fiche ecrite sans son metier se reecrit telle qu'elle a ete lue.
            MetierDuContrat::NonEcrit => None,
        };
        Ok(Figee {
            cle: s.fiche.id.clone(),
            champs: s.fiche.champs.clone(),
            idcc_de_l_employeur: s.idcc_de_l_employeur.clone(),
            etablissement: s.etablissement.clone(),
            sante_suspendue: s.sante_suspendue.clone(),
            metier,
        })
    }
}

/// Une fiche du contrat s'ecrit par sa forme (`Figee`) ; le metier qu'elle lit du code declare se lit en l'ecrivant, et
/// ce qui ne se lit pas fait echouer l'ecriture.
impl Serialize for SalarieDuContrat {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Figee::de(self).map_err(serde::ser::Error::custom)?.serialize(s)
    }
}

impl std::ops::Deref for SalarieDuContrat {
    type Target = FicheSalarie;
    fn deref(&self) -> &FicheSalarie {
        &self.fiche
    }
}

impl std::ops::DerefMut for SalarieDuContrat {
    fn deref_mut(&mut self) -> &mut FicheSalarie {
        &mut self.fiche
    }
}

/// Les cases de la fiche `$de` passent ensemble dans `$vers`, quand `$incomplet` : elles se disent ensemble.
macro_rules! reprises_ensemble {
    ($vers:expr, $de:expr, $incomplet:expr, $($case:ident),+ $(,)?) => {
        if $incomplet {
            $($vers.$case = $de.$case.clone();)+
        }
    };
}

impl SalarieDuContrat {
    /// CE QUE LA PERSONNE A DIT D'ELLE APRES LA VALIDATION : une fiche figee ou son sexe, sa naissance, sa nationalite ou son
    /// adresse manquaient, en tout ou en partie, les prend dans celle d'aujourd'hui (`fiche`) : la DSN partie les
    /// portait, elle les exige, et les lit dans la fiche du jour ou elle part. Ce qui est dit en entier reste tel quel.
    /// UNE ADRESSE QUI CHANGERAIT SON DOMICILE FISCAL ne se reprend pas : ses cotisations en dependent, et la paie se
    /// refait. Le NIR ne se reprend pas non plus : sans lui, la DSN partie a pu declarer un NTT, que la suivante doit
    /// relier (`ntt::poser_ntt`), et que le sexe qu'il dit refait.
    pub fn completer_l_etat_civil(&mut self, fiche: &ChampsSalarie) {
        let c = &mut self.fiche.champs;
        if c.sexe().is_none() {
            c.sexe = fiche.sexe();
        }
        reprises_ensemble!(c, fiche, c.date_naissance.is_none(), date_naissance);
        let naissance_incomplete = c.lieu_naissance.is_none() || (c.departement_naissance.is_none() && c.pays_naissance.is_none());
        reprises_ensemble!(c, fiche, naissance_incomplete, lieu_naissance, lieu_naissance_affichage, departement_naissance, pays_naissance);
        let sans_nationalite = c.code_nationalite_dsn.is_none() && c.pays_nationalite.is_none() && c.pays_nationalite_hors_liste.is_none();
        reprises_ensemble!(c, fiche, sans_nationalite, code_nationalite_dsn, pays_nationalite, pays_nationalite_hors_liste);
        let adresse_incomplete = c.adresse.is_none() || (c.residence_a_l_etranger.is_none() && (c.code_postal.is_none() || c.commune.is_none()));
        let meme_domicile = c.domicile_fiscal() == fiche.domicile_fiscal();
        reprises_ensemble!(c, fiche, adresse_incomplete && meme_domicile, adresse, adresse_affichage, code_postal, commune, commune_affichage, residence_a_l_etranger);
    }

    /// La fiche du contrat d'une carte, sans rien d'autre que le contrat ajoute : `metier`, le metier que la carte
    /// choisit, lu ; `None` : elle n'en choisit pas.
    pub fn de_la_carte(fiche: FicheSalarie, metier: Option<crate::emplois::Metier>) -> SalarieDuContrat {
        SalarieDuContrat { fiche, idcc_de_l_employeur: None, etablissement: None, sante_suspendue: None, metier: MetierDuContrat::de_la_carte(metier) }
    }

    /// La fiche d'un contrat sans le metier d'une carte, et sans rien que le contrat ajoute : celle d'un contrat qu'aucune
    /// carte ne porte (une paie importee, la DPAE d'une embauche), ou celle dont on ne lit que l'identite du salarie et
    /// l'etablissement (un imprevu et ses signalements, l'etablissement d'un engagement), qu'une carte porte ou non. Son
    /// metier, si quelque chose le lisait, serait celui que nomme son code declare (`metier_de_la_paie`).
    pub fn sans_carte(fiche: FicheSalarie) -> SalarieDuContrat {
        SalarieDuContrat::de_la_carte(fiche, None)
    }

    /// La meme fiche, sur le metier que la carte choisit (`metier`, `None` : elle n'en choisit pas) : la relecture d'une
    /// fiche ecrite qui ne le porte pas le repose (`engagement::relire`).
    pub fn avec_le_metier_de_la_carte(self, metier: Option<crate::emplois::Metier>) -> SalarieDuContrat {
        SalarieDuContrat { metier: MetierDuContrat::de_la_carte(metier), ..self }
    }

    /// Porte-t-elle son metier ? Toute fiche, sauf une fiche ecrite qui ne le dit pas (`MetierDuContrat::NonEcrit`).
    pub fn porte_son_metier(&self) -> bool {
        self.metier != MetierDuContrat::NonEcrit
    }

    /// Le metier que la carte choisit, lu ; `None` : elle n'en choisit pas, ou la fiche est faite sans elle (`sans_carte`).
    pub fn metier_de_la_carte(&self) -> Option<&crate::emplois::Metier> {
        match &self.metier {
            MetierDuContrat::DeLaCarte(m) => Some(m),
            _ => None,
        }
    }

    /// LE METIER DE LA PAIE : celui que la carte choisit (`metier_de_la_carte`), sinon celui que nomme le code emploi
    /// declare de la fiche (`emplois::metier_paye`), tel qu'il etait lu au calcul quand la fiche l'a fige.
    pub fn metier_de_la_paie(&self) -> R<Option<crate::emplois::Metier>> {
        match &self.metier {
            MetierDuContrat::DeLaCarte(m) | MetierDuContrat::DuCodeLu(m) => Ok(Some(m.clone())),
            MetierDuContrat::Aucun => Ok(None),
            MetierDuContrat::DuCode | MetierDuContrat::NonEcrit => crate::emplois::metier_paye(None, self.code_emploi_ft.dite()),
        }
    }

    /// LA FICHE FIGEE, telle qu'une paie l'ecrit : le metier que nomme son code declare, lu maintenant, pour que la
    /// comparaison de deux fiches (`lit_comme`) le voie comme la fiche ecrite le dira.
    pub fn fige(self) -> R<SalarieDuContrat> {
        let metier = match self.metier {
            MetierDuContrat::DuCode => match self.metier_de_la_paie()? {
                Some(m) => MetierDuContrat::DuCodeLu(m),
                None => MetierDuContrat::Aucun,
            },
            autre => autre,
        };
        Ok(SalarieDuContrat { metier, ..self })
    }

    /// DEUX FICHES DU CONTRAT ONT-ELLES FAIT LIRE LA MEME CHOSE A LEUR PAIE ? La fiche, ce que le contrat y ajoute, et, si
    /// les deux le portent (`porte_son_metier`), le metier : d'ou il vient et ce que ses lecteurs en lisent
    /// (`emplois::Metier::tel_que_lu` : une note du catalogue corrigee ne change rien). Une fiche ecrite sans son metier
    /// se compare sans lui : ce qu'il change dans la paie se compare dans ses chiffres.
    pub fn lit_comme(&self, autre: &SalarieDuContrat) -> bool {
        let sans_metier = |s: &SalarieDuContrat| SalarieDuContrat { metier: MetierDuContrat::NonEcrit, ..s.clone() };
        let lu = |m: &MetierDuContrat| match m {
            MetierDuContrat::DeLaCarte(m) => (true, Some(m.tel_que_lu())),
            MetierDuContrat::DuCodeLu(m) => (false, Some(m.tel_que_lu())),
            MetierDuContrat::DuCode | MetierDuContrat::Aucun | MetierDuContrat::NonEcrit => (false, None),
        };
        let metiers = !self.porte_son_metier() || !autre.porte_son_metier() || lu(&self.metier) == lu(&autre.metier);
        metiers && sans_metier(self) == sans_metier(autre)
    }
}

impl MetierDuContrat {
    /// Celui que la carte choisit (`Some`), ou celui que nomme le code declare de la fiche.
    fn de_la_carte(metier: Option<crate::emplois::Metier>) -> MetierDuContrat {
        match metier {
            Some(m) => MetierDuContrat::DeLaCarte(m),
            None => MetierDuContrat::DuCode,
        }
    }
}

// ------------------------------------------------------------- les fichiers

/// La note d'un fichier de fiches.
pub const NOTE_DU_FICHIER: &str = "note";

/// UN FICHIER DE FICHES (`config/salaries.json`, `config/spectacles.json`) : sa `note`, et ses fiches par cle (`K`), dans
/// l'ordre du fichier. Une cle repetee se refuse (`socle::forme::fiches_et_note`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FichierDeFiches<K: std::hash::Hash + Eq, F> {
    #[serde(rename = "note", skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(flatten)]
    pub fiches: IndexMap<K, F>,
    /// LES FICHES QUI NE SE LISENT PAS, sous leur cle, telles qu'ecrites : elles se reecrivent telles quelles, et ne ferment
    /// aucune autre fiche (`sauver`).
    #[serde(flatten)]
    pub illisibles: IndexMap<String, socle::forme::ValeurIllisible>,
}

impl<K: std::hash::Hash + Eq, F> Default for FichierDeFiches<K, F> {
    fn default() -> Self {
        FichierDeFiches { source: None, fiches: IndexMap::new(), illisibles: IndexMap::new() }
    }
}

/// CE QU'UN FICHIER DE FICHES D'UNE COMPAGNIE GARDE quand une de ses parties ne se lit plus (`mur::lire_fiche_posee`).
pub trait FichePosee: DeserializeOwned + Clone + Send + Sync + 'static {
    /// Ce qui s'en lit encore ; `None` : rien, et le fichier se refuse.
    fn sauver(_v: &socle::forme::ValeurIllisible) -> Option<Self> {
        None
    }
}

impl FichePosee for FicheEntrepriseDatee {}

impl<K: std::hash::Hash + Eq + DeserializeOwned + Clone + Send + Sync + 'static, F: DeserializeOwned + Clone + Send + Sync + 'static> FichePosee for FichierDeFiches<K, F> {
    /// Chaque fiche lue a part, celles qui ne se lisent pas gardees telles qu'ecrites (`illisibles`) ; `None` : ce n'est pas
    /// un objet de fiches.
    fn sauver(v: &socle::forme::ValeurIllisible) -> Option<Self> {
        let mut out = FichierDeFiches::default();
        for (cle, fiche) in v.cases()? {
            if cle == NOTE_DU_FICHIER {
                out.source = fiche.lue();
                continue;
            }
            match (socle::forme::lue_du_mot(&cle), fiche.lue_posee()) {
                (Some(k), Some(f)) => {
                    out.fiches.insert(k, f);
                }
                _ => {
                    out.illisibles.insert(cle, fiche);
                }
            }
        }
        Some(out)
    }
}

impl<'de, K: std::hash::Hash + Eq + Deserialize<'de>, F: Deserialize<'de>> Deserialize<'de> for FichierDeFiches<K, F> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (source, fiches) = socle::forme::fiches_et_note(d, NOTE_DU_FICHIER)?;
        Ok(FichierDeFiches { source, fiches: fiches.into_iter().collect(), illisibles: IndexMap::new() })
    }
}

/// `config/salaries.json`.
///
/// Mémoire d'une fiche datée : ce que le moteur garde d'une fiche pour lui seul, ni case ni note : la section
/// `memoires` de `fiche!` ; le matricule donné d'office, `matricule_d_office` ; celle que range `Salaries` ; ce que le
/// moteur garde d'une fiche pour lui seul, qui n'est ni une case ni une note (la section `memoires` de `fiche!`) : un
/// champ facultatif de la fiche datée, écrit à plat dans son fichier, absent de la fiche à un jour, de la plate, des
/// changements et des cases ; seul le moteur la pose (`SorteDeFiche::memoriser`, à la création, ou l'import), et seul
/// celui qui l'a posée la lit. Aujourd'hui le matricule donné d'office (`matricule_d_office`), que lit
/// `routes::importation::matricules`.
pub type Salaries = FichierDeFiches<IdSalarie, FicheSalarieDatee>;

impl Salaries {
    /// CHAQUE MATRICULE QUE LE FICHIER PORTE, a toute date : il est pris. Celui d'une fiche qui ne se lit pas aussi.
    pub fn matricules(&self) -> Vec<Matricule> {
        let lus = self.fiches.values().flat_map(|s| s.code_salarie.iter().flatten()).filter_map(|e| e.valeur.clone());
        let des_illisibles = self.illisibles.values().filter_map(|f| f.sous(NomDeCase::from(CaseSalarie::CodeSalarie).0)).flat_map(|v| v.textes());
        lus.chain(des_illisibles.filter_map(|t| Matricule::lire(&t).ok())).collect()
    }
}

/// `config/spectacles.json`.
pub type Spectacles = FichierDeFiches<IdSpectacle, FicheSpectacleDatee>;

/// Le refus des fiches d'une compagnie dont la structure ne se lit pas (`mur::lire_fiche_posee`) : quelles fiches, et le
/// seul geste qui reste, le bouton « Un problème, une idée ? » de la page (`js/filet.js`). Ni le nom du fichier, ni
/// celui d'une case, ni le detail technique : ils vont a part.
pub fn refus_de_fiche_posee(nom: NomDeFiche) -> String {
    let quelles = match nom {
        NomDeFiche::Entreprise => "La fiche Employeur ne se lit pas : elle n'a",
        NomDeFiche::Salarie => "Les fiches des salariés ne se lisent pas : elles n'ont",
        NomDeFiche::Spectacle => "Les fiches des spectacles ne se lisent pas : elles n'ont",
    };
    format!("{} pas l'écriture que le logiciel connaît. Dites-le à l'éditeur par « Un problème, une idée ? ».", quelles)
}

/// Ce que dit UNE FICHE QUI NE SE LIT PAS (`FichierDeFiches::illisibles`), sous sa cle : elle seule attend.
pub fn fiche_illisible_dite(nom: NomDeFiche, cle: &str) -> String {
    let quelle = if nom == NomDeFiche::Spectacle { "du spectacle " } else { "de " };
    format!("La fiche {}{} ne se lit pas : elle est gardée telle quelle, et les autres se lisent. Dites-le à l'éditeur par « Un problème, une idée ? ».", quelle, cle)
}

/// Le refus d'une fiche qui ne se lit pas : le fichier, le chemin de la valeur (la cle de la fiche d'un salarie ou d'un
/// spectacle, sa case, le rang de la valeur datee : « FULLER.nir_cle[0].valeur »), ce qui ne va pas (la phrase du type
/// qui la refuse), et quoi faire.
pub fn refus_de_fiche(fichier: &str, chemin: &str, detail: &str) -> String {
    let ou = if chemin.is_empty() { String::new() } else { format!(", à « {} »", chemin) };
    format!(
        "{}{} ne se lit pas : {}. Ce fichier a été écrit par une version précédente du logiciel ou à la main : ajouter la \
compagnie à nouveau (« Ajouter une compagnie », d'un logiciel précédent) ou corriger cette clé ou sa valeur dans le fichier.",
        fichier, ou, detail
    )
}


#[cfg(test)]
mod tests {
    use super::*;

    /// Une fiche se relit et se reecrit telle quelle : les cases nulles et vides comprises.
    #[test]
    fn une_fiche_se_reecrit_telle_qu_elle_est_lue() {
        let texte = r#"{
            "note": "note",
            "FULLER": {
                "nom": [{"valeur": "FULLER", "note": "importe"}],
                "actif": [{"valeur": null}, {"depuis": "2026-11-02", "valeur": true}],
                "taux_pas": [{"valeur": null}, {"depuis": "2026-11-20", "valeur": {"taux": "1.90", "type": "01", "identifiant": "1", "mis_a_disposition": "20261120000000"}}],
                "conges_reprise": [{"valeur": {"date": "2026-01-01", "report": 30, "remuneration_report": 47321.04}}]
            }
        }"#;
        let s: Salaries = socle::forme::lire_texte(texte, "config/salaries.json").unwrap();
        let ecrit = socle::ecriture::json_en_ligne(&s);
        let relu: Salaries = socle::forme::lire_texte(&ecrit, "config/salaries.json").unwrap();
        assert_eq!(socle::ecriture::json_en_ligne(&relu), ecrit);
        for garde in [r#""actif":[{"valeur":null}"#, r#""taux_pas":[{"valeur":null}"#, r#""note":"importe""#, r#""remuneration_report":47321.04"#] {
            assert!(ecrit.contains(garde), "{} manque à la réécriture : {}", garde, ecrit);
        }
        let f = &s.fiches[&IdSalarie::lire("FULLER").unwrap()];
        let j = |ecrit: &str| -> Jour { socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap() };
        assert_eq!(f.au(&j("2026-11-01")).actif, None);
        assert!(f.au(&j("2026-11-02")).actif.oui());
    }

    /// UNE FICHE EMPLOYEUR ECRITE AVANT LE RETRAIT DE DEUX CASES (le numero France Travail Spectacle, la caisse de retraite
    /// complementaire) s'ouvre encore : ses cles se lisent et ne disent rien, et la fiche reecrite ne les porte plus.
    #[test]
    fn une_fiche_employeur_qui_porte_des_cases_retirees_s_ouvre() {
        let texte = r#"{
            "siret": [{"valeur": "73282932000074"}],
            "affiliation_france_travail": [{"valeur": "80000052008"}],
            "retraite_complementaire": [{"valeur": "AUDIENS"}]
        }"#;
        let f: FicheEntrepriseDatee = socle::forme::lire_texte(texte, "config/entreprise.json").unwrap();
        let ecrit = socle::ecriture::json_en_ligne(&f);
        assert!(ecrit.contains("73282932000074"), "{}", ecrit);
        for retiree in ["affiliation_france_travail", "retraite_complementaire"] {
            assert!(!ecrit.contains(retiree), "{} se réécrit : {}", retiree, ecrit);
        }
    }
}
