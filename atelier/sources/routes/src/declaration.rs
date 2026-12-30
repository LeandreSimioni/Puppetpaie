//! LA CHARGE D'UNE ROUTE SE DECLARE UNE FOIS, ET SA FICHE EN SORT. Une seule declaration (`charge!`) donne la structure que
//! la route lit (`serde`, `deny_unknown_fields`) et les champs que sa fiche dit (`ChargeDuType`) : le nom de chaque champ
//! est celui de la structure ; sa forme, son type la dit (`ValeurDeLaCharge`) : une liste fermee est un `choix`, un jour
//! une date, un `bool` un oui-non… ; il est obligatoire s'il n'est pas `Option`. Ne s'ecrit a la main que ce que le type
//! ne peut pas savoir : son libelle et la phrase de son sens (`Legende`). Un champ ne peut donc ni
//! manquer a la fiche, ni s'y dire autrement que son type : le compilateur le tient. Une charge que la macro ne declare
//! pas (une enumeration, une structure d'une autre crate, une cle lue hors de la structure) s'ecrit champ par champ
//! (`ChampDuType::du_type`) : son nom seul y est a la main, sa forme et son obligation viennent du type.
//!
//! ```ignore
//! charge! {
//!     /// La charge de `deposer` : …
//!     #[derive(Debug, Serialize)]
//!     pub(crate) struct ChargeDeposer {
//!         quoi: Quoi = QUOI,
//!         #[serde(skip_serializing_if = "Option::is_none")]
//!         mois: Option<Mois> = legendes::MOIS,
//!         contournement: Option<String> = dit("Motif d'un dépôt réel sans test", "facultatif, …"),
//!     }
//! }
//! // la fiche : `charge: &ChargeDeposer::CHARGE`
//! ```

use std::marker::PhantomData;

use crate::catalogue::{Affiche, Champ, Forme, ListeDeChoix};

/// LA FORME QU'UN TYPE DONNE A UNE VALEUR DE LA CHARGE, et s'il l'exige. `Sorte` ne sert qu'a ranger les impls sans
/// qu'elles se recouvrent : une liste fermee l'est par son type (`ParLaListe`, pour toute `socle::liste::ListeFermee`),
/// un autre type par la table de ce module ou a cote de lui (`ParSaForme`) ; `Option` et `Vec` la tirent de leur valeur.
/// Le compilateur choisit la seule qui vaut : un type qui n'en a aucune ne se declare pas, et une liste fermee a qui l'on
/// donnerait aussi une forme a la main (un texte) en aurait deux, et ne se declare pas non plus.
///
/// Charge d'une route déclarée : une seule déclaration, `charge!`, donne la structure que la route lit, `Deserialize`
/// et `deny_unknown_fields` compris, et les champs que sa fiche dit, dans l'ordre de la structure : le nom de chacun
/// est celui du champ, sa forme celle que son type donne, il est obligatoire si son type n'est pas `Option` ; une liste
/// fermée est un `choix` par son type, un autre type a sa forme dite une fois, dans la table du module ou à côté de
/// lui, et une liste fermée à qui l'on donnerait aussi une forme à la main ne compile pas ; ne s'écrivent à la main que
/// le libellé et le sens, sa légende, et un texte peut s'y préciser en choix rendu ou en fichier. Le mot de passe tapé,
/// que l'enveloppe lit et retire avant la structure, s'y dit en tête (`motdepasse = légende;`) : la charge le porte en
/// dernier, sa forme tirée du type que l'enveloppe lit. La fiche la nomme, `charge: &Type::CHARGE` ; une charge que la
/// macro ne déclare pas (une énumération, une structure d'une autre crate, une clé lue hors de la structure) s'écrit
/// champ par champ, chacun tiré de son type, son nom seul à la main. Un geste rendu nomme ses cases par `cle!`, que le
/// compilateur tient ; sa légende : `routes::declaration::Legende` ; un champ : `routes::declaration::ChampDuType` ; la
/// charge : `routes::declaration::ChargeDuType`.
pub trait ValeurDeLaCharge<Sorte> {
    const FORME: Forme;
    /// Faux : le champ peut manquer (`Option`), il est vide.
    const OBLIGATOIRE: bool = true;
    /// Vrai : le champ porte les changements d'une carte (`engagement::carte::Changements`), et la fiche dit leurs cases.
    const CARTE: bool = false;
}

/// La forme du type `T`, celle que sa charge lui donne : une case qu'une route rend pour un champ de ce type la porte.
pub(crate) const fn forme_du_type<S, T: ValeurDeLaCharge<S>>() -> Forme {
    T::FORME
}

/// La forme d'une liste fermee : son type la dit (`socle::liste::ListeFermee`).
pub enum ParLaListe {}
/// La forme d'un autre type, dite une fois pour lui.
pub enum ParSaForme {}
/// La forme d'une valeur facultative : celle de sa valeur.
pub struct Facultative<S>(PhantomData<S>);
/// La forme d'une liste de valeurs, tiree de celle de chacune.
pub struct EnListe<S>(PhantomData<S>);

impl<T: socle::liste::ListeFermee> ValeurDeLaCharge<ParLaListe> for T {
    const FORME: Forme = Forme::Choix(ListeDeChoix::de::<T>());
}

impl<S, T: ValeurDeLaCharge<S>> ValeurDeLaCharge<Facultative<S>> for Option<T> {
    const FORME: Forme = T::FORME;
    const OBLIGATOIRE: bool = false;
    const CARTE: bool = T::CARTE;
}

impl<S, T: ValeurDeLaCharge<S>> ValeurDeLaCharge<EnListe<S>> for Vec<T> {
    const FORME: Forme = en_liste(T::FORME);
}

/// Une liste qui ne peut pas etre vide (`socle::forme::AuMoinsUn`) : la meme case, et une liste vide se refuse a la porte.
impl<S, T: ValeurDeLaCharge<S>> ValeurDeLaCharge<EnListe<S>> for socle::forme::AuMoinsUn<T> {
    const FORME: Forme = en_liste(T::FORME);
}

/// La forme d'une liste dont chaque valeur a la forme `f` : des textes ou des nombres, des jours, des objets, plusieurs valeurs d'une
/// liste fermee, des rangees (chacune une valeur faite des memes parties). Une autre n'a pas encore de case qui la
/// saisisse en liste : elle ne compile pas.
const fn en_liste(f: Forme) -> Forme {
    match f {
        Forme::Texte | Forme::Nombre => Forme::Liste,
        Forme::Date => Forme::Jours,
        Forme::Objet => Forme::Objet,
        Forme::Parties(_) => Forme::Rangees,
        Forme::Choix(l) => Forme::PlusieursChoix(l),
        Forme::ChoixRendu => Forme::PlusieursChoixRendus,
        _ => panic!("une liste de cette forme n'a pas de case"),
    }
}

/// La forme de chaque type que des charges partagent, dite une fois. Un type propre a un module se dit a cote de lui.
macro_rules! formes {
    ($($forme:expr => [$($t:ty),* $(,)?]),* $(,)?) => {
        $($(
            impl ValeurDeLaCharge<ParSaForme> for $t {
                const FORME: Forme = $forme;
            }
        )*)*
    };
}

formes! {
    Forme::Texte => [
        String,
        std::path::PathBuf,
        socle::forme::TexteDit,
        socle::fichiers::NomDeFichier,
        socle::fichiers::CheminRelatif,
        compagnie::incidents::CleDIncident,
        compagnie::problemes::IdDeMessage,
        socle::paris::HeureDuJour,
        droit::contexte::SalarieDesigne,
        droit::contexte::IdSalarie,
        droit::contexte::IdSpectacle,
        droit::fiche::Nic,
        droit::fiche::Nir,
        droit::fiche::CodePcsEse,
        droit::fiche::Courriel,
        droit::fiche::CodePostal,
        droit::fiche::CodeInsee,
        droit::fiche::Idcc,
        droit::dila::Kaliarti,
        // Le nom d'une case d'une fiche : ses libelles sont dans la table des fiches, et propres a chacune.
        droit::fiche::CaseDeFiche,
        droit::emplois::CodeEmploi,
        droit::catalogue::CodeDeRubrique,
        droit::plan_comptable::NumeroDeCompte,
        droit::natures::IdentifiantDeDeclaration,
        engagement::numeros::NumeroContrat,
        engagement::carte::IdDeModele,
        envois::retours::IdDeFlux,
        envois::drive::IdDrive,
        compagnie::installation::IdDeCompagnie,
        compagnie::installation::CouleurDeCompagnie,
    ],
    Forme::Nombre => [
        usize,
        // Le port d'un serveur (la boite courriel).
        u16,
        u32,
        u64,
        socle::mois::Annee,
        socle::grandeurs::Octets,
        socle::grandeurs::Jours,
        socle::date::Duree<socle::date::EnJours>,
        droit::natures::NumeroDOrdre,
        engagement::numeros::NumeroDAvenant,
        engagement::stock::VersionDeLEngagement,
        engagement::ligne::RangDeLigne,
        // Une quantite tapee avant que sa rubrique dise son unite (la simulation d'une paie).
        socle::forme::Nombre,
        // Les heures d'une absence, et la duree du travail d'un contrat.
        socle::grandeurs::Heures,
        socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::NombreDeMois>,
        // L'instant d'un incident qui ne se regroupe pas (un rejet de DPAE ou de DSN : `filet::ChargeCeQuiPart`), en secondes.
        socle::paris::Moment,
    ],
    Forme::Montant => [
        socle::grandeurs::Montant,
        socle::grandeurs::MontantUnitaire,
        socle::grandeurs::Par<socle::grandeurs::Montant, socle::grandeurs::Heures>,
        socle::grandeurs::Par<socle::grandeurs::Montant, socle::grandeurs::Jours>,
        socle::grandeurs::Par<socle::grandeurs::Montant, socle::grandeurs::NombreDeMois>,
    ],
    Forme::Taux => [socle::grandeurs::Taux],
    Forme::OuiNon => [bool],
    Forme::Date => [socle::date::Jour],
    Forme::DateOuJourEtMois => [socle::date::DateOuJourEtMois],
    Forme::Mois => [socle::mois::Mois],
    Forme::Periode => [socle::mois::PeriodeDemandee],
    Forme::MotDePasse => [socle::secret::Secret],
    // Une liste fermee de la norme, sans libelles dans son type : la route qui la fait choisir rend ses valeurs et
    // leurs libelles a cote (les nomenclatures de `imprevus`, la nature d'une carte, le classement d'un metier, le lieu
    // d'une obligation).
    Forme::ChoixRendu => [
        droit::arrets::MotifDArret,
        droit::arrets::MotifDeReprise,
        droit::permanents::MotifDeSuspension,
        droit::natures::NatureDeContrat,
        // Le motif de recours d'un CDD repris : `importation-nature` rend ceux que sa nature admet.
        droit::natures::MotifDeRecours,
        droit::fiche::StatutConventionnel,
        droit::obligations::LieuHorsDsn,
        // Le niveau d'un metier dans la grille de fonctions de la convention : la carte rend ceux de sa grille.
        droit::minima::CleDeGrille,
        // La profession de la deduction forfaitaire specifique : la route rend les libelles de la fiche du salarie.
        droit::fiche::ProfessionDfs,
    ],
    Forme::Objet => [socle::forme::Liste, droit::organismes::Saisies, documents::plan_comptable::ComptesSaisis],
}

/// Les changements d'une carte : la fiche de la route qui les prend dit les natures d'une carte et leurs cases.
impl ValeurDeLaCharge<ParSaForme> for engagement::carte::Changements {
    const FORME: Forme = Forme::Objet;
    const CARTE: bool = true;
}

/// CE QUE LE TYPE D'UN CHAMP NE PEUT PAS SAVOIR : son libelle (ce que l'ecran montre), son sens (ce que le LLM lit). Un
/// texte peut se preciser (`rendue`, `longue`, `fichier`, `dossier`) ; aucune autre forme.
#[derive(Clone, Copy, Debug)]
pub struct Legende {
    libelle: Affiche,
    sens: &'static str,
    precise: Option<Forme>,
}

/// La legende d'un champ : son libelle et son sens.
pub const fn dit(libelle: &'static str, sens: &'static str) -> Legende {
    Legende { libelle: Affiche::new(libelle), sens, precise: None }
}

impl Legende {
    /// Un texte dont la route rend les valeurs a cote, sous la cle du champ (`Forme::ChoixRendu`) ; une liste de textes,
    /// plusieurs d'entre elles (`Forme::PlusieursChoixRendus`).
    pub const fn rendue(self) -> Legende {
        Legende { precise: Some(Forme::ChoixRendu), ..self }
    }

    /// Un texte long, sur plusieurs lignes (`Forme::TexteLong`).
    pub const fn longue(self) -> Legende {
        Legende { precise: Some(Forme::TexteLong), ..self }
    }

    /// Un texte qui porte un fichier choisi sur le poste, de ces types de media (`Forme::Fichier`).
    pub const fn fichier(self, admis: &'static [&'static str]) -> Legende {
        Legende { precise: Some(Forme::Fichier(admis)), ..self }
    }

    /// Un texte qui porte un dossier du poste, dit en entier (`Forme::Dossier`).
    pub const fn dossier(self) -> Legende {
        Legende { precise: Some(Forme::Dossier), ..self }
    }
}

/// Les legendes que bien des charges partagent.
pub mod legendes {
    use super::{dit, Legende};

    /// Le mois de l'ecran.
    pub const MOIS: Legende = dit("Mois", "le mois de l'écran, AAAA-MM");
    /// Le salarie, tel que la personne le designe.
    pub const SALARIE: Legende = dit("Salarié", "la clé de la fiche du salarié (ou son nom)");
}

/// UN CHAMP D'UNE CHARGE DECLAREE : ce que la fiche en dit, et s'il est obligatoire, tires de son type.
#[derive(Clone, Copy, Debug)]
pub struct ChampDuType {
    pub champ: Champ,
    pub obligatoire: bool,
    /// Il porte les changements d'une carte (`ValeurDeLaCharge::CARTE`).
    pub carte: bool,
}

impl ChampDuType {
    /// Le champ `nom`, de type `T`, et sa legende : sa forme est celle du type (precisee si c'est un texte), il est
    /// obligatoire si le type n'est pas `Option`.
    pub const fn du_type<S, T: ValeurDeLaCharge<S>>(nom: &'static str, l: Legende) -> ChampDuType {
        let forme = match l.precise {
            None => T::FORME,
            Some(p) => match T::FORME {
                Forme::Texte => p,
                // Une liste de textes precisee l'est valeur par valeur (des salaries que la route rend a cote).
                Forme::Liste => en_liste(p),
                _ => panic!("seul un texte se précise (`rendue`, `longue`, `fichier`, `dossier`) : les autres formes, leur type les dit"),
            },
        };
        ChampDuType { champ: Champ { nom, libelle: l.libelle, forme, sens: l.sens }, obligatoire: T::OBLIGATOIRE, carte: T::CARTE }
    }
}

/// LA CHARGE D'UNE ROUTE, telle que sa declaration la dit (`charge!`) : chaque champ dans l'ordre de la structure.
#[derive(Clone, Copy, Debug)]
pub struct ChargeDuType {
    pub champs: &'static [ChampDuType],
}

/// LA DECLARATION D'UNE CHARGE : la structure que la route lit, et sa charge au catalogue (`CHARGE`). Chaque champ s'ecrit
/// `nom: Type = legende`, ses attributs `serde` au-dessus de lui ; sa cle est son nom (jamais `#[serde(rename)]` ni
/// `flatten` : la fiche ne les verrait pas). La declaration ajoute elle-meme la lecture stricte (`Deserialize`,
/// `deny_unknown_fields`) : la structure ne les ecrit pas.
///
/// Une route qui prend le mot de passe tape le dit en tete (`motdepasse = LEGENDE;`) : l'enveloppe le lit et le retire
/// avant que la route lise sa structure (`crate::enveloppe::MOT_DE_PASSE`), qui ne le porte donc pas ; la charge le dit en
/// dernier, sa forme et son obligation tirees du type que l'enveloppe lit (`crate::enveloppe::MotDePasseTape`).
/// UNE CASE QU'ON PEUT VIDER : absente, elle ne change rien ; `null`, elle s'efface (`Some(None)`). La page envoie `null` pour
/// une case que la route dit telle (`CaseDeLaFiche::qui_se_vide`).
pub(crate) fn ou_videe<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    <Option<T> as serde::Deserialize>::deserialize(d).map(Some)
}

macro_rules! charge {
    (motdepasse = $m:expr; $($reste:tt)*) => {
        $crate::declaration::charge! { @[$crate::declaration::ChampDuType::du_type::<_, $crate::enveloppe::MotDePasseTape>($crate::enveloppe::MOT_DE_PASSE, $m),] $($reste)* }
    };
    (
        @[$($en_plus:expr,)*]
        $(#[$a:meta])*
        $v:vis struct $nom:ident {
            $( $(#[$fa:meta])* $fv:vis $f:ident : $t:ty = $l:expr ),* $(,)?
        }
    ) => {
        $(#[$a])*
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        $v struct $nom {
            $( $(#[$fa])* $fv $f: $t, )*
        }

        impl $nom {
            /// Sa charge au catalogue : la fiche de la route la nomme (`charge: &Type::CHARGE`).
            $v const CHARGE: $crate::declaration::ChargeDuType = $crate::declaration::ChargeDuType {
                champs: &[ $( $crate::declaration::ChampDuType::du_type::<_, $t>(stringify!($f), $l), )* $($en_plus,)* ],
            };
        }
    };
    ($($reste:tt)*) => {
        $crate::declaration::charge! { @[] $($reste)* }
    };
}

pub(crate) use charge;

/// LE NOM D'UN CHAMP D'UNE CHARGE DECLAREE, que le compilateur tient : `cle!(ChargeChanger, nouveau)` ne compile que si la
/// structure a ce champ. Ce qu'un geste rendu nomme de ses cases.
macro_rules! cle {
    ($t:ty, $f:ident) => {{ let _ = |c: &$t| { let _ = &c.$f; }; stringify!($f) }};
}

pub(crate) use cle;

impl ChargeDuType {
    /// Le champ `nom` de la charge : lu a la compilation (`case!`), un nom qu'elle n'a pas ne compile pas.
    pub const fn champ(&self, nom: &str) -> ChampDuType {
        let mut i = 0;
        while i < self.champs.len() {
            if memes_octets(self.champs[i].champ.nom.as_bytes(), nom.as_bytes()) {
                return self.champs[i];
            }
            i += 1;
        }
        panic!("la charge n'a pas ce champ")
    }
}

const fn memes_octets(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// LA CASE OU SE SAISIT UN CHAMP D'UNE CHARGE DECLAREE, entiere (`fiches::CaseDeLaFiche`) : `case!(ChargeArretProlonger, fin)`
/// a sa cle, son libelle, sa forme, ses choix quand son type est une liste fermee, et si la route l'exige, tires de la
/// declaration de la charge ; ce qu'elle montre et ce qu'elle offre d'autre s'y ajoute (`valant`, `offrant`, `aidant`).
macro_rules! case {
    ($t:ty, $f:ident) => {{
        const CHAMP: $crate::declaration::ChampDuType = <$t>::CHARGE.champ(stringify!($f));
        $crate::fiches::CaseDeLaFiche::du_champ(CHAMP)
    }};
}

pub(crate) use case;
