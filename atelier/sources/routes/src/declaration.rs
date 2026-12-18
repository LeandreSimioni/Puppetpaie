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
//!         forcer: Option<bool> = dit("Annule et remplace", "vrai : l'annule-et-remplace …"),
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
pub trait ValeurDeLaCharge<Sorte> {
    const FORME: Forme;
    /// Faux : le champ peut manquer (`Option`), il est vide.
    const OBLIGATOIRE: bool = true;
    /// Vrai : le champ porte les changements d'une carte (`engagement::carte::Changements`), et la fiche dit leurs cases.
    const CARTE: bool = false;
    /// Vrai : le champ porte les changements d'une fiche (`crate::fiches::ChangementsDeFiche`), chacun une case que la
    /// table des fiches declare, de sa sorte (`droit::fiche::SorteDeCase`).
    const FICHE: bool = false;
    /// LA FORME D'UNE VALEUR DE CE TYPE QUI SE CHOISIT PARMI CE QUE LA ROUTE REND A COTE (la legende `rendue`) : un choix
    /// rendu ; le choix d'une personne pour un type qui en designe une (la cle d'un salarie, un NIR :
    /// `Forme::ChoixDUnePersonne`), qui ne part a l'editeur qu'a sa forme.
    const RENDUE: Forme = Forme::ChoixRendu;
    /// CE QUI SE MASQUE D'UNE VALEUR DE CE TYPE AVANT DE PARTIR A L'EDITEUR (`MasqueDuType`) : par sa forme, sauf un code
    /// (en clair) ou un objet qui declare ses cles.
    const MASQUE: MasqueDuType = MasqueDuType::ParSaForme(Self::FORME);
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
    const FICHE: bool = T::FICHE;
    const RENDUE: Forme = T::RENDUE;
    const MASQUE: MasqueDuType = T::MASQUE;
}

/// Une liste : sa forme rendue est celle de chacune, que `ChampDuType::du_type` met en liste.
impl<S, T: ValeurDeLaCharge<S>> ValeurDeLaCharge<EnListe<S>> for Vec<T> {
    const FORME: Forme = en_liste(T::FORME);
    const RENDUE: Forme = T::RENDUE;
    const MASQUE: MasqueDuType = en_liste_de_masques(T::MASQUE, Self::FORME);
}

/// Le masque d'une liste de valeurs : celui de chacune (un masque d'objet s'applique a chaque objet d'une liste), ou, pour
/// des valeurs masquees par leur forme, celui de la forme de la liste.
const fn en_liste_de_masques(m: MasqueDuType, f: Forme) -> MasqueDuType {
    match m {
        MasqueDuType::ParSaForme(_) => MasqueDuType::ParSaForme(f),
        m => m,
    }
}

/// Une liste qui ne peut pas etre vide (`socle::forme::AuMoinsUn`) : la meme case, et une liste vide se refuse a la porte.
impl<S, T: ValeurDeLaCharge<S>> ValeurDeLaCharge<EnListe<S>> for socle::forme::AuMoinsUn<T> {
    const FORME: Forme = en_liste(T::FORME);
    const RENDUE: Forme = T::RENDUE;
    const MASQUE: MasqueDuType = en_liste_de_masques(T::MASQUE, Self::FORME);
}

/// La forme d'une liste dont chaque valeur a la forme `f` : des textes, des jours, des objets, plusieurs valeurs d'une
/// liste fermee, des rangees (chacune une valeur faite des memes parties). Une autre n'a pas encore de case qui la
/// saisisse en liste : elle ne compile pas.
const fn en_liste(f: Forme) -> Forme {
    match f {
        Forme::Texte => Forme::Liste,
        Forme::Date => Forme::Jours,
        Forme::Objet => Forme::Objet,
        Forme::Parties(p) => Forme::Rangees(p),
        Forme::Choix(l) => Forme::PlusieursChoix(l),
        Forme::ChoixRendu => Forme::PlusieursChoixRendus,
        Forme::ChoixDUnePersonne => Forme::ChoixDePersonnes,
        _ => panic!("une liste de cette forme n'a pas de case : la dire au développeur"),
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
        // Une quantite tapee avant que sa rubrique dise son unite (la simulation d'une paie) ; un taux, en pourcent.
        socle::forme::Nombre,
        socle::grandeurs::Taux,
        // L'instant d'un incident qui ne se regroupe pas (un rejet de DPAE ou de DSN : `filet::ChargeCeQuiPart`), en secondes.
        socle::paris::Moment,
    ],
    Forme::Montant => [socle::grandeurs::Montant, socle::grandeurs::MontantUnitaire],
    Forme::OuiNon => [bool],
    Forme::Date => [socle::date::Jour],
    Forme::DateOuJourEtMois => [socle::date::DateOuJourEtMois],
    Forme::Mois => [socle::mois::Mois],
    Forme::Periode => [socle::mois::PeriodeDemandee],
    Forme::MotDePasse => [socle::secret::Secret],
    // Le niveau d'un metier dans la grille de fonctions de la convention : la carte rend ceux de sa grille. Une cle
    // opaque, qui lit tout texte : elle part entiere (`Forme::ChoixRendu`).
    Forme::ChoixRendu => [droit::minima::CleDeGrille],
    Forme::Objet => [socle::forme::Liste],
}

/// UNE LISTE FERMEE DE LA NORME, SANS LIBELLES DANS SON TYPE : la route qui la fait choisir rend ses valeurs et leurs
/// libelles a cote (les nomenclatures de `imprevus`, la nature d'une carte, le classement d'un metier, le lieu d'une
/// obligation). Son type ne lit qu'un de ses codes : il part en clair (`MasqueDuType::Code`).
macro_rules! choix_rendus_fermes {
    ($($t:ty),* $(,)?) => {
        $(
            impl ValeurDeLaCharge<ParSaForme> for $t {
                const FORME: Forme = Forme::ChoixRendu;
                const MASQUE: MasqueDuType = MasqueDuType::Code;
            }
        )*
    };
}

choix_rendus_fermes!(
    droit::arrets::MotifDArret,
    droit::arrets::MotifDeReprise,
    droit::permanents::MotifDeSuspension,
    droit::natures::NatureDeContrat,
    // Le motif de recours d'un CDD repris : `importation-nature` rend ceux que sa nature admet.
    droit::natures::MotifDeRecours,
    droit::fiche::StatutConventionnel,
    declarations::obligations::LieuHorsDsn,
    // La profession de la deduction forfaitaire specifique : la route rend les libelles de la fiche du salarie.
    droit::fiche::ProfessionDfs,
);

/// UN CODE QUI SE TAPE (un code emploi, un identifiant de la norme, un NIC, un IDCC, la cle d'un incident) : un texte que
/// son type ferme (une liste, ou la forme d'un code de la norme, courte et bornee) et qui ne peut donc porter ni un nom
/// ni une phrase ; l'editeur en a besoin pour corriger : il part en clair (`MasqueDuType::Code`), quand son type le lit.
/// Un type qui lit tout texte non vide, ou de longueur libre, n'est pas un code (`ouverts!`, `textes_libres!`).
macro_rules! codes {
    ($($t:ty),* $(,)?) => {
        $(
            impl ValeurDeLaCharge<ParSaForme> for $t {
                const FORME: Forme = Forme::Texte;
                const MASQUE: MasqueDuType = MasqueDuType::Code;
            }
        )*
    };
}

codes!(
    compagnie::incidents::CleDIncident,
    socle::paris::HeureDuJour,
    droit::fiche::Nic,
    droit::fiche::CodePcsEse,
    droit::fiche::CodeEmploiFt,
    // Les codes de la norme qu'une carte ecrit sous son emploi et sa nature (`engagement::saisie::Carte`).
    droit::fiche::Statut,
    droit::fiche::StatutCategorielRc,
    droit::natures::ModaliteDuTempsDeTravail,
    droit::fiche::Idcc,
    droit::dila::Kaliarti,
    // Le nom d'une case d'une fiche : ses libelles sont dans la table des fiches, et propres a chacune.
    droit::fiche::CaseDeFiche,
    droit::emplois::CodeEmploi,
    droit::natures::IdentifiantDeDeclaration,
    engagement::carte::IdDeModele,
    compagnie::installation::CouleurDeCompagnie,
    // L'identifiant d'un organisme de protection sociale : la forme du cahier, de 2 a 14 caracteres.
    droit::organismes::IdentifiantDOrganisme,
);

/// UN TEXTE QU'UN TYPE OUVERT LIT (il accepte tout texte non vide, ou de longueur libre, espaces compris : « Dupont
/// Marie » est un numero de contrat de la norme) et que la compagnie peut deja avoir sous ce nom dans ses fichiers : en
/// clair si elle l'a (`MasqueDuType::Ouvert`, `socle::forme::Connue`), entier sinon.
macro_rules! ouverts {
    ($($t:ty => $connue:expr),* $(,)?) => {
        $(
            impl ValeurDeLaCharge<ParSaForme> for $t {
                const FORME: Forme = Forme::Texte;
                const MASQUE: MasqueDuType = MasqueDuType::Ouvert($connue);
            }
        )*
    };
}

ouverts!(
    droit::contexte::IdSpectacle => socle::forme::Connue::Spectacle,
    droit::catalogue::CodeDeRubrique => socle::forme::Connue::Rubrique,
    engagement::numeros::NumeroContrat => socle::forme::Connue::Contrat,
);

/// UN TEXTE QU'UN TYPE OUVERT LIT, SANS LISTE DE LA COMPAGNIE QUI LE CONNAISSE (un identifiant d'un tiers, le nom d'un
/// dossier, une cle opaque) : il peut tout porter, et part entier (sa forme, `Forme::Texte`).
macro_rules! textes_libres {
    ($($t:ty),* $(,)?) => {
        $(
            impl ValeurDeLaCharge<ParSaForme> for $t {
                const FORME: Forme = Forme::Texte;
            }
        )*
    };
}

textes_libres!(
    documents::ecritures_comptables::NumeroDeCompte,
    envois::retours::IdDeFlux,
    envois::drive::IdDrive,
    compagnie::installation::IdDeCompagnie,
    // La reference d'un contrat chez l'organisme : tout texte de 1 a 30 caracteres.
    droit::organismes::ReferenceDeContrat,
);

/// Les contrats d'organismes saisis (`organismes-enregistrer`), sous la cle de chacun (une cle de contrat, qui reste) :
/// sa reference (un texte libre, entier) et le code de son organisme (un code, en clair).
impl ValeurDeLaCharge<ParSaForme> for droit::organismes::Saisies {
    const FORME: Forme = Forme::Objet;
    const MASQUE: MasqueDuType = MasqueDuType::ChaqueValeur(&MasqueDuType::ParCle(&[
        ("libelle", masque_de::<_, droit::organismes::ReferenceDeContrat>()),
        ("organisme", masque_de::<_, droit::organismes::IdentifiantDOrganisme>()),
    ]));
}

/// Les comptes du plan comptable saisis, sous chaque ligne du plan (sa cle, qui reste) : ses numeros de compte, des
/// textes libres (un compte de tiers peut porter un nom), entiers.
impl ValeurDeLaCharge<ParSaForme> for documents::plan_comptable::ComptesSaisis {
    const FORME: Forme = Forme::Objet;
    const MASQUE: MasqueDuType = MasqueDuType::ChaqueValeur(&MasqueDuType::ParCle(&[
        ("charge", masque_de::<_, documents::ecritures_comptables::NumeroDeCompte>()),
        ("tiers", masque_de::<_, documents::ecritures_comptables::NumeroDeCompte>()),
    ]));
}

/// CE QUI SE MASQUE D'UNE VALEUR D'UN TYPE AVANT DE PARTIR A L'EDITEUR (`enveloppe::Charge::a_noter` ; ni nom, ni NIR, ni
/// IBAN, ni courriel, ni texte libre), tel que le type le declare (`ValeurDeLaCharge::MASQUE`), une fois que son type l'a
/// lue (`ChampDuType::lu` : une valeur qu'il refuse peut tout porter, et part entiere) : par sa forme (`Forme::masque`,
/// ce que disent la plupart) ; en clair (un code) ; cle par cle (un objet qui vise un contrat, une carte : chaque cle
/// selon son type, une cle non declaree entiere) ; chaque valeur selon un type (une table sous des codes : ses cles
/// restent) ; ou selon la fiche que la charge nomme (la cle d'une fiche, `fiches::CleDUneFiche` : en clair pour un
/// spectacle, entiere pour un salarie ; `enveloppe::Charge::a_noter` lit la fiche, sans elle la cle part entiere).
///
/// Un type ouvert (`Ouvert`) part en clair seulement si la compagnie connait deja le texte sous ce nom dans ses fichiers.
/// Une valeur qu'une case lit en texte (une carte ecrit son spectacle et son modele en `String`) se lit, pour le masque,
/// dans le type de sa case (`LuPar`) : en clair si ce type, ferme, la lit ; entiere sinon.
#[derive(Clone, Copy, Debug)]
pub enum MasqueDuType {
    ParSaForme(Forme),
    Code,
    Ouvert(socle::forme::Connue),
    LuPar(socle::forme::SeLit),
    ParCle(&'static [(&'static str, MasqueDuType)]),
    ChaqueValeur(&'static MasqueDuType),
    CleDeLaFiche,
}

impl MasqueDuType {
    /// Le masque qui s'applique a une valeur que son type a lue (`socle::forme::Masque`).
    pub(crate) fn masque(self) -> socle::forme::Masque {
        use socle::forme::Masque;
        match self {
            MasqueDuType::ParSaForme(f) => f.masque(),
            MasqueDuType::Code => Masque::Clair,
            MasqueDuType::Ouvert(c) => Masque::SiConnue(c),
            MasqueDuType::LuPar(lu) => Masque::SiLisible { lu, si_lue: Box::new(Masque::Clair) },
            MasqueDuType::ParCle(cles) => Masque::ParCle(Box::new(move |cle| Ok(cles.iter().find(|(c, _)| *c == cle).map_or(Masque::Entier, |(_, m)| m.masque())))),
            MasqueDuType::ChaqueValeur(m) => Masque::ParCle(Box::new(move |_| Ok(m.masque()))),
            // Sans la fiche que la charge nomme, rien ne dit que la cle n'est pas celle d'un salarie.
            MasqueDuType::CleDeLaFiche => Masque::Entier,
        }
    }
}

/// Le masque du type `T` (`ValeurDeLaCharge::MASQUE`) : ce que declare un objet pour chacune de ses cles.
pub(crate) const fn masque_de<S, T: ValeurDeLaCharge<S>>() -> MasqueDuType {
    T::MASQUE
}

/// CE QUI DESIGNE UNE PERSONNE (la cle d'un salarie, que son nom fait : `fiches::cle_neuve` ; un salarie tel qu'on le
/// designe, sa cle ou son nom ; un NIR ; un courriel) : un texte, et, choisi parmi ce que la route rend, le choix d'une
/// personne (`Forme::ChoixDUnePersonne`), qui ne part a l'editeur qu'a sa forme.
macro_rules! designe_une_personne {
    ($($t:ty),* $(,)?) => {
        $(
            impl ValeurDeLaCharge<ParSaForme> for $t {
                const FORME: Forme = Forme::Texte;
                const RENDUE: Forme = Forme::ChoixDUnePersonne;
            }
        )*
    };
}

designe_une_personne!(droit::contexte::IdSalarie, droit::contexte::SalarieDesigne, droit::fiche::Nir, droit::fiche::Courriel);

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
    /// Il porte les changements d'une fiche (`ValeurDeLaCharge::FICHE`).
    pub fiche: bool,
    /// Ce qui se masque de sa valeur avant de partir a l'editeur, quand son type la lit (`ValeurDeLaCharge::MASQUE`).
    pub masque: MasqueDuType,
    /// Ce qui dit si son type lit une valeur (`socle::forme::se_lit`) : une valeur qu'il refuse part entiere.
    pub lu: socle::forme::SeLit,
}

impl ChampDuType {
    /// Le champ `nom`, de type `T`, et sa legende : sa forme est celle du type (precisee si c'est un texte), il est
    /// obligatoire si le type n'est pas `Option`.
    pub const fn du_type<S, T: ValeurDeLaCharge<S> + serde::de::DeserializeOwned>(nom: &'static str, l: Legende) -> ChampDuType {
        let forme = match l.precise {
            None => T::FORME,
            // Un choix rendu prend la forme que son type donne au choix (`ValeurDeLaCharge::RENDUE`).
            Some(p) => match (T::FORME, p) {
                (Forme::Texte, Forme::ChoixRendu) => T::RENDUE,
                (Forme::Liste, Forme::ChoixRendu) => en_liste(T::RENDUE),
                _ => match T::FORME {
                Forme::Texte => p,
                // Une liste de textes precisee l'est valeur par valeur (des salaries que la route rend a cote).
                Forme::Liste => en_liste(p),
                _ => panic!("seul un texte se précise (`rendue`, `longue`, `fichier`, `dossier`) : les autres formes, leur type les dit"),
                },
            },
        };
        ChampDuType {
            champ: Champ { nom, libelle: l.libelle, forme, sens: l.sens },
            obligatoire: T::OBLIGATOIRE,
            carte: T::CARTE,
            fiche: T::FICHE,
            masque: T::MASQUE,
            lu: socle::forme::se_lit::<T>,
        }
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
