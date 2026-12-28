//! LA FORME DU BAREME APPLIQUE : la pile qu'un contrat lit (`bareme::bareme_applique`), declaree une fois. L'empilement
//! se fait en JSON (le socle livre, la convention, la compagnie, puis chaque etage) ; la pile finie se lit ici, une fois
//! (`socle::forme::lire`), et le calcul de la paie comme la DSN lisent ces types, plus le JSON.
//!
//! La pile porte tout le bareme resolu a un jour (les sections que les etages ont lues comprises) : chaque cle
//! d'un fichier de bareme livre est donc connue d'un type ici, ou refusee. Les notes d'un bareme sont `source` (le texte
//! depose qui fonde la valeur, `source::Fondement`), `note` (une explication) et `quoi` (ce qu'est le fichier).

use std::collections::BTreeMap;

use crate::assiette::Assiette;
use crate::base_assujettie::BaseAssujettie;
use crate::code_cotisation::{CleDeCotisationDsn, CleDeTotalisation, CodeCotisation81};
use crate::fiche::Statut;
use crate::natures::Paie;
use crate::organismes::OrganismeDeLaDsn;
use crate::source::{regle, regles, Fondement};
use socle::date::Jour;
use serde::Deserialize;
use socle::grandeurs::{Coefficient, Heures, HeuresParUnite, Montant, MontantUnitaire, NonNul, Taux};
use socle::mois::Annee;
use socle::valeur_de_texte::{Borne, Designation, Fois, FractionDeTexte, Libelle, Lue, MontantDUneCase, Palier, Regle, TauxDUneCase, ValeurDeTexte};

pub mod reduction;
pub mod taux;
pub use taux::{TauxDeCotisation, TauxDit, TauxNommes};

/// UNE LIGNE QUE LE LOGICIEL COMPOSE D'APRES DES TEXTES : ce qu'elle designe (une assiette, un code de la norme, le nom d'un
/// taux), et, a part, les regles qu'elle porte, chacune avec son texte. Un nombre ne s'y met pas : il ne designe rien
/// (`Designation`), et n'est pas une regle (`Regle`) ; le compilateur le refuse. Ce que le moteur y pose lui-meme (`poses`) ne se lit d'aucun fichier.
macro_rules! ligne {
    ($(#[$m:meta])* pub struct $nom:ident { $($(#[$c:meta])* $vue:vis $champ:ident: $type:ty,)* } $(regles { $($(#[$r:meta])* pub $regle:ident: $de:ty,)* })? $(poses { $($(#[$p:meta])* pub $pose:ident: $par:ty,)* })?) => {
        $(#[$m])*
        #[derive(Debug, Clone, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $nom {
            $($(#[$c])* $vue $champ: $type,)*
            $($($(#[$r])* pub $regle: $de,)*)?
            $($($(#[$p])* #[serde(skip)] pub $pose: $par,)*)?
            pub source: Option<Fondement>,
            pub note: Option<String>,
        }

        impl Designation for $nom {}

        const _: () = {
            $(designe::<$type>();)*
            $($(est_une_regle::<$de>();)*)?
        };
    };
}

const fn designe<D: Designation>() {}

const fn est_une_regle<R: Regle>() {}

/// UNE PART D'UNE RUBRIQUE qu'une couche efface (`RubriqueModifiee::efface`, `Contribution::efface`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    TauxPat,
    TauxSal,
}

/// CE QU'UNE COUCHE EFFACE D'UNE COTISATION DE LA DSN (`CotisationModifiee::efface`) : son taux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseCotisation {
    Taux,
}

/// UNE VALEUR DATEE DU BAREME LIVRE : elle vaut depuis `depuis`, jusqu'a la suivante de sa liste. Une case du bareme est
/// la liste des siennes, de la plus ancienne a la plus recente (`datee::suite`, `datee::regle`) ; le SMIC garde toute sa liste
/// dans la pile. `accord` : elle vient d'un accord de
/// salaires (`minima-conventionnels.json`), et ne vaut pour la compagnie que du jour ou il la lie (`minima::lie_depuis`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Datee<T> {
    pub depuis: socle::date::Jour,
    pub valeur: T,
    pub accord: Option<crate::minima::AccordDeSalaires>,
    pub source: Option<Fondement>,
    pub note: Option<String>,
    /// Ce que le changement dit a la compagnie, en une phrase, tant que son `depuis` est a venir : les nouveautes
    /// de la mise a jour qui l'apporte le montrent (`annonces_du_bareme`, `compagnie::maj`).
    pub annonce: Option<String>,
}

/// LA LECTURE EN COURS : le jour ou le bareme se lit, l'organisation patronale de la compagnie (un accord la lie peut-etre
/// plus tot), le `depuis` de chaque valeur datee vue (`datee::regle`, `datee::suite`), et si une case exigee n'avait
/// encore aucune valeur ce jour-la (`datee::suite`, `contexte::SansValeur`).
struct Lecture {
    jour: socle::date::Jour,
    /// Le jour ou commence le bareme livre (`Debut`), des qu'il est lu.
    debut: Option<socle::date::Jour>,
    /// La table des taux au jour lu (`TauxNommes`), des qu'elle est lue.
    taux: Option<BTreeMap<taux::NomDeTaux, Option<taux::TauxDit>>>,
    organisation: Option<OrganisationPatronale>,
    vues: Vec<socle::date::Jour>,
    sans_valeur: bool,
    /// L'annonce de chaque valeur a venir vue (`Datee::annonce`), avec son `depuis`.
    annonces: Vec<(socle::date::Jour, String)>,
}

thread_local! {
    /// Pose par la seule `lire_le_socle`, le temps d'une lecture.
    static LECTURE: std::cell::RefCell<Option<Lecture>> = const { std::cell::RefCell::new(None) };
}

/// LE JOUR OU COMMENCE LE BAREME LIVRE, sa premiere cle : la premiere valeur d'une liste datee vaut depuis lui, et n'ecrit
/// pas de date. Aucun texte ne le dit : c'est la limite de nos donnees, avant laquelle le bareme n'a aucune valeur
/// (`contexte::SansValeur`).
#[derive(Debug, Clone, Copy)]
pub struct Debut(());

impl socle::valeur_de_texte::Designation for Debut {}

impl<'de> Deserialize<'de> for Debut {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Debut, D::Error> {
        let debut = socle::date::Jour::deserialize(d)?;
        LECTURE.with(|l| {
            if let Some(l) = l.borrow_mut().as_mut() {
                l.debut = Some(debut);
                l.vues.push(debut);
            }
        });
        Ok(Debut(()))
    }
}

impl<R: Regle> Regle for Datee<R> {}

/// Les champs qui se datent : `#[serde(deserialize_with = "datee::…")]`.
pub(crate) mod datee {
    use std::collections::BTreeMap;
    use super::{Datee, LECTURE};
    use crate::source::{FauteDeSource, Fondement};
    use serde::de::{Error, IgnoredAny, MapAccess, Visitor};
    use serde::{Deserialize, Deserializer};
    use socle::date::Jour;
    use socle::mois::Annee;
    use socle::valeur_de_texte::{Lue, PriseDEffet, Regle, ValeurDeTexte};

    /// UNE REGLE EXIGEE DU BAREME LIVRE : la liste de ses valeurs datees, chacune avec son texte, dont vaut celle du jour de la
    /// lecture. Sans valeur ce jour-la, le bareme ne se lit pas a ce jour (`sans_valeur`).
    pub fn regle<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>>(d: D) -> Result<R, D::Error> {
        match regle_facultative::<D, R>(d)? {
            Some(r) => Ok(r),
            None => Err(sans_valeur::<D::Error>()),
        }
    }

    /// UNE REGLE FACULTATIVE DU BAREME LIVRE (`regle`) : rien tant qu'aucune de ses valeurs n'a commence, ou quand son texte la
    /// fait cesser (une valeur nulle).
    pub fn regle_facultative<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>>(d: D) -> Result<Option<R>, D::Error> {
        let suite = liste::<D, R, false>(d)?;
        Ok(retenir_a_la_date::<D, Option<R>>(suite)?.flatten())
    }

    /// TOUTES LES VALEURS D'UNE REGLE DU BAREME LIVRE, a venir comprises, de la plus ancienne a la plus recente : le calcul qui les
    /// lit choisit son jour (le SMIC de chaque jour d'une paie, la grille du jour d'un versement).
    pub fn toutes<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>>(d: D) -> Result<Vec<Datee<R>>, D::Error> {
        liste::<D, R, true>(d)?
            .into_iter()
            .map(|d| match d.valeur {
                Some(valeur) => Ok(Datee { depuis: d.depuis, valeur, accord: d.accord, source: d.source, note: d.note, annonce: d.annonce }),
                None => Err(D::Error::custom("une valeur nulle dans une liste qui se lit entière")),
            })
            .collect()
    }

    /// La liste datee d'une regle, de la plus ancienne a la plus recente, une valeur par jour ; `TOUTES` : celles a venir se
    /// lisent aussi.
    fn liste<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>, const TOUTES: bool>(d: D) -> Result<Vec<Datee<Option<R>>>, D::Error> {
        let suite = Vec::<RegleDatee<R, TOUTES>>::deserialize(d)?;
        if suite.windows(2).any(|p| p[0].0.depuis >= p[1].0.depuis) {
            return Err(D::Error::custom("les valeurs d'une case vont de la plus ancienne à la plus récente, une par jour"));
        }
        Ok(suite.into_iter().map(|v| v.0).collect())
    }

    /// UNE VALEUR DATEE D'UNE REGLE : `{"depuis": …, "valeur": {…, "source": …}}`. La premiere d'une liste n'ecrit pas de date :
    /// elle vaut depuis le debut du bareme (`Debut`). Une date ecrite est dite par un texte, celui de la valeur, ou celui que
    /// l'entree cite pour elle (`source`) ; celle d'une valeur a venir, qui ne se decode pas encore, se verifie a la fabrication, qui
    /// lit le bareme a chacun de ses jours. L'`annonce` : `Datee`.
    struct RegleDatee<R, const TOUTES: bool>(Datee<Option<R>>);

    impl<'de, R: Regle + Deserialize<'de>, const TOUTES: bool> Deserialize<'de> for RegleDatee<R, TOUTES> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_map(LectureDUneRegle(std::marker::PhantomData))
        }
    }

    struct LectureDUneRegle<R, const TOUTES: bool>(std::marker::PhantomData<R>);

    impl<'de, R: Regle + Deserialize<'de>, const TOUTES: bool> Visitor<'de> for LectureDUneRegle<R, TOUTES> {
        type Value = RegleDatee<R, TOUTES>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("une valeur datée : son « depuis » (la première n'en a pas), sa « valeur » avec sa « source »")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<Self::Value, A::Error> {
            let mut dit: Option<PriseDEffet> = None;
            let mut lue: Option<(Jour, Option<R>)> = None;
            let mut decodee = false;
            let (mut accord, mut source, mut annonce) = (None, None::<Fondement>, None);
            while let Some(cle) = m.next_key::<Cle>()? {
                match cle {
                    Cle::Depuis if lue.is_some() => return Err(A::Error::custom("une valeur du barème dit son « depuis » avant sa « valeur »")),
                    Cle::Depuis => dit = Some(m.next_value::<Lue<PriseDEffet>>()?.0),
                    Cle::Valeur => {
                        let depuis = match dit {
                            Some(p) => p.jour(),
                            None => debut_lu::<A::Error>()?,
                        };
                        decodee = TOUTES || depuis <= jour_lu::<A::Error>()?;
                        lue = Some(match decodee {
                            true => (depuis, m.next_value()?),
                            false => (depuis, m.next_value::<IgnoredAny>().map(|_| None)?),
                        });
                    }
                    Cle::Accord => accord = m.next_value()?,
                    Cle::Source => source = m.next_value()?,
                    Cle::Note => {
                        m.next_value::<IgnoredAny>()?;
                    }
                    Cle::Annonce => annonce = m.next_value()?,
                }
            }
            let (depuis, valeur) = lue.ok_or_else(|| A::Error::missing_field("valeur"))?;
            if let Some(dit) = dit {
                let mots = match (&source, &valeur) {
                    (Some(s), _) => s.citations(),
                    (None, Some(v)) => v.citations(),
                    (None, None) => Vec::new(),
                };
                if (decodee || source.is_some()) && !dit.est_dite_par(&mots) {
                    return Err(A::Error::custom(FauteDeSource::ValeurAbsenteDuTexte("depuis")));
                }
            }
            Ok(RegleDatee(Datee { depuis, valeur, accord, source, note: None, annonce }))
        }
    }

    /// Le jour ou commence le bareme en cours de lecture (`Debut`).
    fn debut_lu<E: Error>() -> Result<Jour, E> {
        LECTURE.with(|l| l.borrow().as_ref().and_then(|l| l.debut)).ok_or_else(|| E::custom("la première valeur d'une liste vaut depuis le « debut » du barème, sa première clé"))
    }

    /// Le jour de la lecture en cours.
    fn jour_lu<E: Error>() -> Result<Jour, E> {
        LECTURE.with(|l| l.borrow().as_ref().map(|l| l.jour)).ok_or_else(|| E::custom("une valeur datée ne se lit qu'à une date"))
    }

    /// L'ANNEE DE LA LECTURE EN COURS, celle de la pile lue (`Pile::annee`) : seule `lire_le_socle` lit une pile, et elle
    /// pose sa date avant.
    pub fn annee_lue() -> Annee {
        LECTURE.with(|l| l.borrow().as_ref().map(|l| l.jour.annee())).expect("une pile ne se lit que par lire_le_socle, qui pose sa date")
    }

    /// UNE CASE EXIGEE DU BAREME LIVRE (`logiciel/donnees/bareme.json`) : sa valeur au jour de la lecture (`derniere`).
    /// Sans valeur encore ce jour-la, le bareme ne se lit pas a ce jour : la lecture le note (`contexte::SansValeur`, la
    /// case et le jour).
    pub fn suite<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<T, D::Error> {
        match derniere::<D, T>(d)? {
            Some(v) => Ok(v),
            None => Err(sans_valeur::<D::Error>()),
        }
    }

    /// LES CONVENTIONS RELEVEES AU JOUR DE LA LECTURE : celle qui ne l'est que plus tard (`Convention::relevee_depuis`) n'a pas
    /// encore de couche ce jour-la.
    pub fn conventions<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<crate::fiche::Idcc, super::Convention>, D::Error> {
        let mut toutes = BTreeMap::<crate::fiche::Idcc, super::Convention>::deserialize(d)?;
        let jour = jour_lu::<D::Error>()?;
        let releve = |c: &super::Convention| c.relevee_depuis.map(|d| d.0);
        LECTURE.with(|l| l.borrow_mut().iter_mut().for_each(|l| l.vues.extend(toutes.values().filter_map(releve))));
        toutes.retain(|_, c| releve(c).is_none_or(|d| d <= jour));
        Ok(toutes)
    }

    /// UNE CASE FACULTATIVE DU BAREME LIVRE : sa valeur au jour de la lecture (`derniere`), nulle comprise ; tant
    /// qu'aucune de ses valeurs n'a commence, elle ne vaut rien ce jour-la, et seul le calcul qui la lit refuse.
    pub fn facultative<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
        Ok(derniere::<D, Option<T>>(d)?.flatten())
    }

    /// LA VALEUR D'UNE CASE AU JOUR DE LA LECTURE : la liste de ses valeurs datees, de la plus ancienne a la plus recente,
    /// dont vaut la derniere qui a commence (`retenir`) ; `None` : aucune n'a commence. Une valeur a venir ne se lit pas
    /// (`AuJourLu`) : ce qu'elle date en elle n'existe pas encore.
    fn derniere<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
        let suite = Vec::<AuJourLu<T>>::deserialize(d)?;
        if suite.windows(2).any(|p| p[0].0.depuis >= p[1].0.depuis) {
            return Err(D::Error::custom("les valeurs d'une case vont de la plus ancienne à la plus récente, une par jour"));
        }
        Ok(retenir_a_la_date::<D, Option<T>>(suite.into_iter().map(|v| v.0).collect())?.flatten())
    }

    /// UNE VALEUR DATEE D'UNE CASE LUE AU JOUR DE LA LECTURE : sa valeur ne se lit que si son `depuis`, ecrit avant elle,
    /// est passe (`None` sinon).
    struct AuJourLu<T>(Datee<Option<T>>);

    /// Les cles d'une valeur datee (`Datee`).
    #[derive(Deserialize)]
    #[serde(field_identifier, rename_all = "snake_case")]
    enum Cle {
        Depuis,
        Valeur,
        Accord,
        Source,
        Note,
        Annonce,
    }

    impl<'de, T: Deserialize<'de>> Deserialize<'de> for AuJourLu<T> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_map(LectureAuJour(std::marker::PhantomData))
        }
    }

    struct LectureAuJour<T>(std::marker::PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for LectureAuJour<T> {
        type Value = AuJourLu<T>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("une valeur datée : son « depuis », sa « valeur », sa « source »")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<AuJourLu<T>, A::Error> {
            let (mut depuis, mut valeur): (Option<Jour>, Option<Option<T>>) = (None, None);
            let (mut accord, mut source, mut note, mut annonce) = (None, None, None, None);
            while let Some(cle) = m.next_key::<Cle>()? {
                match cle {
                    Cle::Depuis => depuis = Some(m.next_value()?),
                    Cle::Valeur => {
                        let d = depuis.ok_or_else(|| A::Error::custom("une valeur du barème dit son « depuis » avant sa « valeur »"))?;
                        valeur = Some(match d <= jour_lu::<A::Error>()? {
                            true => Some(m.next_value()?),
                            false => m.next_value::<IgnoredAny>().map(|_| None)?,
                        });
                    }
                    Cle::Accord => accord = m.next_value()?,
                    Cle::Source => source = m.next_value()?,
                    Cle::Note => note = m.next_value()?,
                    Cle::Annonce => annonce = m.next_value()?,
                }
            }
            let depuis = depuis.ok_or_else(|| A::Error::missing_field("depuis"))?;
            let valeur = valeur.ok_or_else(|| A::Error::missing_field("valeur"))?;
            Ok(AuJourLu(Datee { depuis, valeur, accord, source, note, annonce }))
        }
    }

    /// AUCUNE VALEUR CE JOUR-LA, d'une case exigee (`suite`, `regle`) : la lecture le note
    /// (`contexte::SansValeur`, la case et le jour) ; le bareme ne se dit pas illisible.
    fn sans_valeur<E: Error>() -> E {
        match jour_lu::<E>() {
            Ok(jour) => {
                LECTURE.with(|l| l.borrow_mut().as_mut().map(|l| l.sans_valeur = true));
                E::custom(format!("aucune valeur ne s'applique au {}", jour.jj_mm_aaaa()))
            }
            Err(e) => e,
        }
    }

    fn retenir_a_la_date<'de, D: Deserializer<'de>, T>(entrees: Vec<Datee<T>>) -> Result<Option<T>, D::Error> {
        LECTURE.with(|l| {
            let mut l = l.borrow_mut();
            let lecture = l.as_mut().ok_or_else(|| D::Error::custom("une valeur datée ne se lit qu'à une date"))?;
            // Le refus devient le texte de l'erreur de serde, ce qu'il porte a part compris, sur sa ligne (`en_lignes`).
            retenir(entrees, lecture).map_err(|e| D::Error::custom(e.en_lignes()))
        })
    }

    /// LA VALEUR D'UNE LISTE DATEE AU JOUR DE LA LECTURE : la plus recente dont le `depuis` (celui d'un accord, le jour
    /// ou il lie la compagnie) ne depasse pas le jour ; a meme date, la derniere ecrite. Chaque `depuis` est vu : il borne
    /// une epoque. `None` : aucune n'a commence.
    fn retenir<T>(entrees: Vec<Datee<T>>, lecture: &mut super::Lecture) -> socle::echec::R<Option<T>> {
        let mut datees: Vec<(Jour, T)> = Vec::new();
        for e in entrees {
            if let Some(a) = e.annonce.filter(|_| e.depuis > lecture.jour) {
                lecture.annonces.push((e.depuis, a));
            }
            let depuis = match e.accord {
                None => e.depuis,
                Some(source) => {
                    let t = crate::minima::table()?;
                    let accord = crate::minima::accord(&t, &source).ok_or_else(|| socle::echec::livree(&crate::minima::BASE, source.as_str()))?;
                    match crate::minima::lie_depuis(accord, lecture.organisation.as_ref(), e.depuis) {
                        Some(j) => j,
                        None => continue,
                    }
                }
            };
            datees.push((depuis, e.valeur));
        }
        datees.sort_by_key(|(j, _)| *j);
        lecture.vues.extend(datees.iter().map(|(j, _)| *j));
        let jour = lecture.jour;
        Ok(datees.into_iter().filter(|(j, _)| *j <= jour).last().map(|(_, v)| v))
    }
}

ligne! {
    /// LA PILE APPLIQUEE : le bareme livre (`logiciel/donnees/bareme.json`) lu a un jour, chaque case a la valeur qu'elle
    /// a ce jour-la (`datee::suite` pour une case exigee, `datee::facultative` pour une case qui peut ne rien valoir) ; le
    /// SMIC garde toute sa liste. `annee` : celle du jour de la lecture.
    ///
    /// Barème : les taux d'un jour, en trois étages.
    pub struct Pile {
        #[serde(default, deserialize_with = "socle::forme::non_lue")]
        pub quoi: socle::forme::NonLue,
        pub debut: Debut,
        /// Le solde de la taxe d'apprentissage, sur la masse salariale de l'annee precedente.
        pub solde_taxe_apprentissage: TauxDeCotisation,
        #[serde(deserialize_with = "datee::suite")]
        pub rubriques_bulletin: Vec<Rubrique>,
        #[serde(deserialize_with = "datee::suite")]
        pub cotisations_dsn: Vec<CotisationDsn>,
        #[serde(deserialize_with = "datee::facultative")]
        pub cotisation_prevoyance_retraite_supp: Option<CotisationSupplementaire>,
        pub cotisation_sante_patronale: Option<CotisationSupplementaire>,
        #[serde(deserialize_with = "datee::suite")]
        pub statuts: Vec<Statut>,
        #[serde(deserialize_with = "datee::suite")]
        pub par_statut: BTreeMap<Statut, CoucheStatut>,
        #[serde(deserialize_with = "datee::suite")]
        pub par_categorie: BTreeMap<CategorieDuBareme, CoucheCategorie>,
        #[serde(deserialize_with = "par_nature_datee")]
        pub par_nature: BTreeMap<Paie, CoucheNature>,
        #[serde(deserialize_with = "datee::facultative")]
        pub par_caisse_conges: Option<CaisseConges>,
        #[serde(deserialize_with = "datee::facultative")]
        pub chomage_hors_des_annexes: Option<ChomageHorsDesAnnexes>,
        #[serde(deserialize_with = "datee::facultative")]
        pub regime_local_alsace_moselle: Option<RegimeLocal>,
        #[serde(deserialize_with = "datee::conventions")]
        pub par_convention: BTreeMap<crate::fiche::Idcc, Convention>,
        // La couche de la convention de la compagnie, fondue dans le socle (`contexte::convention`) : le socle ne l'ecrit pas.
        pub contributions_conventionnelles: Option<Vec<Contribution>>,
        /// Celle que la paie porte : le corps du bareme est celui d'un intermittent, une couche en dit une autre.
        pub conges_majores: CongesMajores,
    }
    regles {
        pub taux: TauxNommes,
        /// Les niveaux de la complementaire sante des permanents de la 3090 (`bareme::bareme_sante`).
        pub niveaux_de_sante: BTreeMap<NiveauDeGarantie, TarifsDeSante>,
        pub par_organisation_patronale: BTreeMap<OrganisationPatronale, Organisation>,
        #[serde(deserialize_with = "datee::toutes")]
        pub smic_horaire: Vec<Datee<SmicHoraire>>,
        #[serde(deserialize_with = "datee::regle")]
        pub heures_par_cachet: HeuresParCachet,
        #[serde(deserialize_with = "datee::regle")]
        pub logement_grand_deplacement: FraisParZone,
        #[serde(deserialize_with = "datee::regle")]
        pub repas_deplacement: FraisDeRepas,
        #[serde(deserialize_with = "datee::regle")]
        pub restauration_sur_le_lieu_de_travail: FraisDeRestauration,
        #[serde(deserialize_with = "datee::regle")]
        pub hebergement_provisoire: HebergementProvisoire,
        #[serde(deserialize_with = "datee::regle")]
        pub forfait_mobilites_durables: ForfaitMobilitesDurables,
        #[serde(deserialize_with = "datee::regle")]
        pub bareme_kilometrique: BaremeKilometrique,
        #[serde(deserialize_with = "datee::regle")]
        pub frais_hors_metropole: FraisHorsMetropole,
        pub taxe_sur_les_salaires: TaxeSurLesSalaires,
        #[serde(deserialize_with = "datee::regle")]
        pub taxe_apprentissage_alsace_moselle: TaxeApprentissageAlsaceMoselle,
        pub pas_taux_par_defaut: PasParDefaut,
        pub plafond_securite_sociale: PlafondSecuriteSociale,
        /// La part minimale de l'employeur a la complementaire sante collective (CSS L. 911-7, III).
        #[serde(deserialize_with = "datee::regle")]
        pub sante_obligatoire: SanteObligatoire,
        #[serde(deserialize_with = "datee::regle")]
        pub abattement_csg: AbattementCsg,
        /// L'indemnite d'activite partielle, et la CSG et la CRDS qu'elle supporte.
        pub activite_partielle: ActivitePartielle,
        /// La part du brut que l'abattement de la CSG abat : sous un multiple du plafond de la paie (CSS L. 136-2, I).
        #[serde(deserialize_with = "datee::regle")]
        pub limite_abattement_csg: TantDePlafonds,
        /// Les tranches du plafond d'une paie, en nombre de plafonds (ANI Agirc-Arrco, art. 32 ; IDCC 1285, XII ; Unedic).
        #[serde(deserialize_with = "datee::regle")]
        pub tranches_du_plafond: TranchesDuPlafond,
        /// Quelles paies regularisent leurs assiettes plafonnees sur l'annee civile (CSS R. 242-2, II ; BOSS § 1250).
        #[serde(deserialize_with = "datee::regle")]
        pub regularisation_du_plafond: RegularisationDuPlafond,
        pub majorations_des_conges: MajorationsDesConges,
        /// Le plafond journalier (T1 d'un jour travaille) des intermittents ; leurs tranches au-dela le multiplient comme
        /// celles d'un permanent (`tranches_du_plafond`).
        #[serde(deserialize_with = "datee::regle")]
        pub plafond_journalier: PlafondJournalier,
        /// La limite des tranches journalieres, quand le texte en dit une ; sans elle, aucune.
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub limite_du_plafond_journalier: Option<LimiteDuPlafondJournalier>,
        /// La reduction generale telle que la loi la fixe, et les seuils de SMIC des taux reduits.
        pub reduction_generale: reduction::ReductionDuBareme,
        pub seuils_de_smic: reduction::SeuilsDeSmic,
        #[serde(deserialize_with = "datee::regle")]
        pub majoration_chomage_cddu: MajorationChomage,
        pub deduction_forfaitaire: DfsDuBareme,
        #[serde(deserialize_with = "datee::regle")]
        pub risques_atmp: RisquesAtmp,
        pub seuils_effectif: Vec<SeuilEffectif>,
        pub non_residents: NonResidents,
        /// Le forfait social sur les contributions patronales de prevoyance, tel que le bareme le date : ses codes, la pile
        /// de tout contrat les porte (`bareme::bareme_forfait_social`), et la DSN declare ce que la paie a calcule ; qu'il
        /// soit du, c'est `Pile::forfait_social_est_du`.
        #[serde(deserialize_with = "datee::regle")]
        pub forfait_social: ForfaitSocial,
        /// La contribution de l'employeur sur les indemnites de rupture.
        #[serde(deserialize_with = "datee::regle")]
        pub contribution_de_rupture: ContributionDeRupture,
        /// La limite d'exclusion de l'assiette des contributions de l'employeur a la prevoyance et a la sante, telle que le
        /// bareme la date (`LimiteDeLaPrevoyance`) ; le calcul la lit pour toute paie (`plafond::prevoyance_a_reintegrer`).
        #[serde(deserialize_with = "datee::regle")]
        pub limite_prevoyance: LimiteDeLaPrevoyance,
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub tranches_de_la_retenue: Option<TranchesDeLaRetenue>,
        pub retraite_t1_repartition: RetraiteT1Repartition,
        /// La contribution conventionnelle de formation des permanents, que les conventions nomment (`HorsBulletin::formation`).
        pub formation_des_permanents: FormationDesPermanents,
        pub tarifs_conventionnels: Option<Tarifs>,
        pub contributions_dsn: Option<Vec<ContributionDsn>>,
        pub secteurs: Option<Secteurs>,
    }
    poses {
        #[serde(default = "datee::annee_lue")]
        pub annee: Annee,
        /// CE QUE LA DSN DECLARE DE LA REDUCTION GENERALE, pose par les etages (le statut, puis la nature) : une pile qui n'en
        /// porte pas est celle d'un salarie que la reduction ne vise pas.
        pub declaration_de_la_reduction: Option<CodesDeLaReductionEnDsn>,
        /// L'assiette du FNAL de l'employeur, que le seuil d'effectif change (`contexte::franchir_les_seuils`).
        #[serde(default = "reduction::AssietteDuFnal::sous_le_seuil")]
        pub fnal: reduction::AssietteDuFnal,
        // La compagnie doit-elle le forfait social cette annee ? `contexte::EpoquesDuBareme::empiler` seul le pose
        // (`ForfaitSocialDu`) ; se lit par `Pile::forfait_social_est_du`.
        pub forfait_social_du: ForfaitSocialDu,
        // La ligne du taux AT/MP du siege, telle que sa fiche la dit pour l'annee (`contexte::Contexte::taux_atmp_de`),
        // ou celle de l'etablissement (`bareme::surcharger`).
        pub taux_atmp: Option<crate::fiche::TauxAtmp>,
        // Le refus du taux d'un etablissement que sa ligne ne donne pas pour l'annee (`bareme::surcharger`) : la ligne ne
        // garde que son code risque, `bareme::bareme_atmp` rend ce refus.
        pub taux_atmp_manque: Option<socle::echec::Echec>,
        // Ce que la sante et la prevoyance dites ont sous le minimum de la loi ou de la convention (`bareme::bareme_sante`,
        // `bareme::bareme_prevoyance`) : la paie se calcule aux taux dits, et le dit avec son texte (`engagement::a_verifier`).
        pub sous_un_minimum: Vec<crate::avis::Avis>,
        // Ce que le moteur pose sur la pile : l'etablissement du salarie (`bareme::surcharger`). La compagnie, la pile la
        // recoit typee (`bareme::EntrepriseLue`), elle ne la porte pas.
        pub etablissement: Option<crate::fiche::Nic>,
        // Ce que la compagnie dit de son versement mobilite, lu de sa surcouche (`contexte::fondre_la_surcouche`), ou de
        // la fiche de l'etablissement du salarie (`bareme::surcharger`) : le socle n'en ecrit pas.
        pub versement_mobilite: Option<crate::bareme::VersementMobiliteDit>,
    }
}

/// La case `par_nature` du bareme livre (`datee::suite`), ses sections nommees par leur population.
fn par_nature_datee<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Paie, CoucheNature>, D::Error> {
    datee::suite::<D, ParPopulation>(d).map(|p| p.0)
}

/// Les sections d'une nature, par leur population (`natures::population::cles`).
struct ParPopulation(BTreeMap<Paie, CoucheNature>);

impl<'de> Deserialize<'de> for ParPopulation {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        crate::natures::population::cles::deserialize(d).map(ParPopulation)
    }
}

/// LE VERSEMENT MOBILITE QUE LA SURCOUCHE DE LA COMPAGNIE ECRIT : son taux et la commune de l'etablissement, ou une
/// reponse en mots (`ReponseAuVersementMobilite`). Il se lit une fois
/// (`bareme::VersementMobiliteDit::lu`) ; une reponse inconnue refuse en disant celles qui se donnent.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(try_from = "VersementMobiliteLu")]
pub enum VersementMobiliteEcrit {
    Dit(ReponseAuVersementMobilite),
    Ecrit(VersementMobiliteTaux),
}

/// `VersementMobiliteEcrit` tel qu'il s'ecrit : un texte, ou un taux et sa commune.
#[derive(Deserialize)]
#[serde(untagged)]
enum VersementMobiliteLu {
    Dit(String),
    Ecrit(VersementMobiliteTaux),
}

impl TryFrom<VersementMobiliteLu> for VersementMobiliteEcrit {
    type Error = String;
    fn try_from(l: VersementMobiliteLu) -> Result<VersementMobiliteEcrit, String> {
        match l {
            VersementMobiliteLu::Dit(t) => ReponseAuVersementMobilite::lire(&t).map(VersementMobiliteEcrit::Dit),
            VersementMobiliteLu::Ecrit(v) => Ok(VersementMobiliteEcrit::Ecrit(v)),
        }
    }
}

/// LA REPONSE QU'UNE COMPAGNIE ECRIT AU LIEU D'UN VERSEMENT MOBILITE :
/// « aucun », aucune autorite ne le lui reclame.
///
/// Réponse au versement mobilité : ce qu'une compagnie écrit au lieu d'un taux, un choix : « aucun » ; une réponse
/// inconnue refuse à la lecture en disant celles qui se donnent ; la surcouche d'une compagnie l'écrit ; la fiche
/// Employeur dit 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub enum ReponseAuVersementMobilite {
    Aucun,
}

impl TryFrom<String> for ReponseAuVersementMobilite {
    type Error = String;
    fn try_from(t: String) -> Result<ReponseAuVersementMobilite, String> {
        ReponseAuVersementMobilite::lire(&t)
    }
}

impl ReponseAuVersementMobilite {
    /// Toutes les reponses.
    const TOUTES: [ReponseAuVersementMobilite; 1] = [ReponseAuVersementMobilite::Aucun];

    /// Telle qu'elle s'ecrit.
    pub fn ecrite(self) -> &'static str {
        match self {
            ReponseAuVersementMobilite::Aucun => "aucun",
        }
    }

    /// La reponse ecrite `t`, ou la phrase qui la refuse en disant celles qui se donnent.
    fn lire(t: &str) -> Result<ReponseAuVersementMobilite, String> {
        match ReponseAuVersementMobilite::TOUTES.into_iter().find(|r| r.ecrite() == t) {
            Some(r) => Ok(r),
            None => Err(format!(
                "versement_mobilite : « {} » n'est pas une réponse ; il s'écrit par son taux et le code INSEE de la commune de l'établissement, ou par l'une des réponses : {}.",
                t,
                ReponseAuVersementMobilite::TOUTES.iter().map(|r| format!("« {} »", r.ecrite())).collect::<Vec<_>>().join(", ")
            )),
        }
    }
}

/// Le taux du versement mobilite et la commune (code INSEE) de l'etablissement, l'autorite qui le fixe.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersementMobiliteTaux {
    pub taux: Option<Taux>,
    pub code_insee: Option<crate::fiche::CodeInsee>,
    pub autorite: Option<String>,
    pub source: Option<Fondement>,
    pub note: Option<String>,
}

regle! {
    /// La majoration du chomage d'un CDD d'usage court (`majoration_chomage`) : la ligne du bulletin qui la porte, son
    /// taux, sa cotisation au nominatif.
    pub struct MajorationChomage {
        pub code81: CodeCotisation81,
    }
    designe {
        pub rubrique: IdDeCotisation,
        pub taux: TauxDeCotisation,
    }
}

regle! {
    /// Le SMIC horaire brut.
    pub struct SmicHoraire {
        pub montant: MontantDUneCase,
    }
}

regle! {
    /// Les heures que vaut un cachet, au plus, dans le calcul des allegements.
    pub struct HeuresParCachet {
        pub heures: HeuresParUnite,
    }
}

regle! {
    /// La limite d'exoneration d'une nuitee, par nuit.
    pub struct FraisParZone {
        pub paris: MontantUnitaire,
        pub autres: MontantUnitaire,
    }
}

regle! {
    /// La limite d'exoneration d'un repas, par repas.
    pub struct FraisDeRepas {
        pub restaurant: MontantUnitaire,
        pub hors_restaurant: MontantUnitaire,
    }
}

regle! {
    /// La limite d'exoneration d'une restauration sur le lieu de travail, par repas (arrete du 4 septembre 2025, art. 3,
    /// 2°).
    pub struct FraisDeRestauration {
        pub par_repas: MontantUnitaire,
    }
}

regle! {
    /// La limite d'exoneration, par jour, de l'hebergement provisoire et de la nourriture d'un salarie en mobilite
    /// professionnelle, dans l'attente d'un logement definitif (arrete du 4 septembre 2025, art. 8 ; BOSS, Frais
    /// professionnels, § 1580).
    pub struct HebergementProvisoire {
        pub par_jour: MontantUnitaire,
    }
}

regle! {
    /// LES LIMITES DE L'ANNEE CIVILE D'UN FORFAIT MOBILITES DURABLES, par salarie (CGI art. 81, 19° ter, b ; CSS
    /// L. 136-1-1, III, 4°, e ; BOSS, Frais professionnels, § 1130 et 1140) : la sienne (`par_an`), et celle du forfait
    /// et de la prise en charge obligatoire de l'abonnement de transport ensemble (`avec_l_abonnement`), quand celle-ci
    /// ne la depasse pas deja.
    pub struct ForfaitMobilitesDurables {
        pub par_an: Montant,
        pub avec_l_abonnement: Montant,
    }
}

regles! {
    /// LE BAREME KILOMETRIQUE DE L'ADMINISTRATION FISCALE (brochure pratique de l'impot sur le revenu, traitements et
    /// salaires, tableaux 5 a 7, `atelier/reference/sources/impots-bareme-kilometrique/`) : une ligne par vehicule, par
    /// puissance et selon qu'il est 100 % electrique, chacune avec ses tranches et le texte qui la dit. Lu par
    /// `kilometrique::montant_au_bareme`, seulement.
    pub struct BaremeKilometrique {
        pub lignes: Vec<LigneKilometrique>,
    }
}

regle! {
    /// UNE LIGNE DU BAREME KILOMETRIQUE : le vehicule (`vehicule`), sa puissance (`puissance` ; un cyclomoteur n'en a pas :
    /// `null`), s'il est 100 % electrique (`electrique` : les tableaux en portent les valeurs majorees de 20 %, CGI, annexe
    /// IV, art. 6 B, II, `bofip/BOI-BAREME-000001-20230720.html`), ses tranches dans l'ordre des kilometres, et la ligne du
    /// tableau qui la dit, avec son en-tete.
    pub struct LigneKilometrique {
        pub tranches: Vec<TrancheKilometrique>,
    }
    designe {
        pub vehicule: crate::fiche::VehiculePersonnel,
        pub puissance: Option<crate::fiche::PuissanceAdministrative>,
        pub electrique: bool,
    }
}

/// UNE TRANCHE D'UNE LIGNE DU BAREME KILOMETRIQUE : jusqu'a combien de kilometres de l'annee elle vaut (`jusqu_a` ;
/// aucun : au-dela de la tranche d'avant, sans fin), et sa formule, d etant la distance de l'annee : « d × 0,636 », ou
/// « (d × 0,357) + 1395 » quand elle ajoute `plus`. L'en-tete du tableau dit la premiere, sa ligne la seconde.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrancheKilometrique {
    pub jusqu_a: Option<socle::grandeurs::Unites>,
    pub par_km: MontantUnitaire,
    pub plus: Option<Montant>,
}

impl TrancheKilometrique {
    /// Ce que sa formule donne pour `d` kilometres, au centime.
    pub fn montant(&self, d: socle::grandeurs::Unites) -> Montant {
        let au_kilometre = d * self.par_km;
        match self.plus {
            Some(plus) => (au_kilometre + plus).au_centime(),
            None => au_kilometre.au_centime(),
        }
    }
}

impl ValeurDeTexte for TrancheKilometrique {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TrancheKilometrique, D::Error> {
        TrancheKilometrique::deserialize(d)
    }

    /// Sa formule entiere, comme le tableau l'ecrit.
    fn se_lit_dans(&self, texte: &str) -> bool {
        // Le tableau ecrit trois decimales.
        let au_kilometre = format!("d × {}", socle::texte::a_virgule(socle::grandeurs::decimales_ecrites(self.par_km, 3)));
        let formule = match self.plus {
            Some(plus) => format!("({}) + {}", au_kilometre, socle::texte::virgule(plus)),
            None => au_kilometre,
        };
        texte.match_indices(&formule).any(|(i, _)| !texte[..i].ends_with('(') && !texte[i + formule.len()..].starts_with(|c: char| c.is_ascii_digit()))
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        self.jusqu_a.est_dite_par(textes) && textes.iter().any(|t| self.se_lit_dans(t))
    }
}

regle! {
    /// Les limites d'exoneration hors de la metropole, par nuit et par repas.
    pub struct LogementEtRepas {
        pub logement: MontantUnitaire,
        pub repas: MontantUnitaire,
    }
}

regle! {
    /// Les Terres australes et antarctiques francaises : aucun forfait, les depenses reelles.
    pub struct SansForfait {}
}

regles! {
    /// Les limites d'exoneration d'un grand deplacement hors de la metropole, par territoire.
    pub struct FraisHorsMetropole {
        pub dom: LogementEtRepas,
        pub pacifique: LogementEtRepas,
        pub monaco: LogementEtRepas,
        pub taaf: SansForfait,
    }
}

regles! {
    /// CE QUE LE TEXTE FIXE DE LA TAXE SUR LES SALAIRES (CGI 231) : son taux sur tout le salaire, ses deux majorations sur ce
    /// qui depasse un seuil de l'annee, et ce qui l'allege. Son calcul : `documents::etats_compta`.
    pub struct TaxeSurLesSalaires {
        #[serde(deserialize_with = "datee::regle")]
        pub taux_normal: TauxDeLaTaxe,
        #[serde(deserialize_with = "datee::regle")]
        pub premiere_majoration: MajorationDeLaTaxe,
        #[serde(deserialize_with = "datee::regle")]
        pub seconde_majoration: MajorationDeLaTaxe,
        #[serde(deserialize_with = "datee::regle")]
        pub franchise: FranchiseDeLaTaxe,
        #[serde(deserialize_with = "datee::regle")]
        pub decote: LimiteDeLaDecote,
        #[serde(deserialize_with = "datee::regle")]
        pub abattement_des_associations: AbattementDesAssociations,
        #[serde(deserialize_with = "datee::regle")]
        pub plafonds_franchise: PlafondsFranchise,
    }
}

impl TaxeSurLesSalaires {
    /// Les textes de ses montants et de ses taux, dans l'ordre du calcul.
    pub fn sources(&self) -> [&Fondement; 6] {
        [&self.taux_normal.source, &self.premiere_majoration.source, &self.seconde_majoration.source, &self.franchise.source, &self.decote.source, &self.abattement_des_associations.source]
    }

    /// Les fractions d'une remuneration individuelle de l'annee soumises a ses deux majorations (CGI art. 231, 2 bis) : celle
    /// qui va du premier seuil au second, et celle qui depasse le second.
    pub fn fractions_majorees(&self, base: Montant) -> (Montant, Montant) {
        let (seuil_1, seuil_2) = (self.premiere_majoration.sur.nombre(), self.seconde_majoration.sur.nombre());
        ((base.min(seuil_2) - seuil_1).max(Montant::ZERO), (base - seuil_2).max(Montant::ZERO))
    }
}

regle! {
    /// Le taux de la taxe sur tout le salaire.
    pub struct TauxDeLaTaxe {
        pub taux: Taux,
    }
}

regle! {
    /// Une majoration de la taxe : son taux, et la part du salaire de l'annee qui la porte.
    pub struct MajorationDeLaTaxe {
        pub taux: Taux,
        pub sur: Borne<Montant>,
    }
}

regle! {
    /// La taxe de l'annee qui n'est pas due.
    pub struct FranchiseDeLaTaxe {
        pub montant: Borne<Montant>,
    }
}

regle! {
    /// La taxe de l'annee que la decote allege encore (sa fraction : `regles::DecoteDeLaTaxe`).
    pub struct LimiteDeLaDecote {
        pub limite: Borne<Montant>,
    }
}

regle! {
    /// Ce qu'une association retire de sa taxe (CGI 1679 A).
    pub struct AbattementDesAssociations {
        pub montant: Montant,
    }
}

regle! {
    /// LES PLAFONDS DE LA FRANCHISE EN BASE DE TVA (CGI 293 B, I ; a partir de 2027, CIBS L233-9), sous lesquels une compagnie ne doit pas la taxe (CGI 231, 1) :
    /// ses recettes de l'annee civile d'avant, les spectacles vendus et le total.
    pub struct PlafondsFranchise {
        pub prestations_de_services: MontantDUneCase,
        pub total: MontantDUneCase,
    }
}

regles! {
    /// L'INDEMNITE D'ACTIVITE PARTIELLE, que la compagnie verse par heure chomee (C. trav. L5122-1, II), et ce que l'Etat lui en
    /// rembourse.
    pub struct ActivitePartielle {
        #[serde(deserialize_with = "datee::regle")]
        pub indemnite: IndemniteDUneHeureChomee,
        /// Le moins qu'elle donne a un temps plein, le Smic net (L3232-1) ; aucun quand nul texte depose ne le dit.
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub minimum: Option<MinimumDUneHeureChomee>,
        #[serde(deserialize_with = "datee::regle")]
        pub remboursement: RemboursementDeLEtat,
        /// Le moins que l'Etat rembourse d'une heure.
        #[serde(deserialize_with = "datee::regle")]
        pub minimum_du_remboursement: MinimumDUneHeureChomee,
        #[serde(deserialize_with = "datee::regle")]
        pub csg: CsgDUnRevenuDeRemplacement,
        #[serde(deserialize_with = "datee::regle")]
        pub contrat_d_usage: SpectacleAnnule,
    }
}

regle! {
    /// L'indemnite d'une heure chomee : `taux` du salaire horaire brut, qui compte dans la limite de `plafond` Smic horaires
    /// (R5122-18).
    pub struct IndemniteDUneHeureChomee {
        pub taux: Taux,
        pub plafond: Fois,
        /// Les mois dont la moyenne compte pour une prime ou un salaire variable.
        pub moyenne_des_primes: socle::date::Duree<socle::date::EnMois>,
    }
}

regle! {
    /// Un minimum d'une heure chomee.
    pub struct MinimumDUneHeureChomee {
        pub montant: MontantDUneCase,
    }
}

regle! {
    /// CE QUE L'ETAT REMBOURSE A LA COMPAGNIE d'une heure chomee (D5122-13), pour le lui dire : `taux` du meme salaire.
    pub struct RemboursementDeLEtat {
        pub taux: Taux,
    }
}

regle! {
    /// LA CSG ET LA CRDS D'UN REVENU DE REMPLACEMENT (CSS L136-8, II, 1°) : le taux de la CSG, ce qui s'en deduit de l'impot, et
    /// le taux de la CRDS.
    pub struct CsgDUnRevenuDeRemplacement {
        pub taux: Taux,
        pub deductible: Taux,
        pub crds: Taux,
    }
}

impl CsgDUnRevenuDeRemplacement {
    /// La part de la CSG qui ne se deduit pas.
    pub fn non_deductible(&self) -> Taux {
        self.taux - self.deductible
    }
}

regle! {
    /// Ce qui se doit a la place sur un contrat d'usage dont le spectacle est annule : la remuneration entiere.
    pub struct SpectacleAnnule {}
}

regle! {
    /// La taxe d'apprentissage d'un etablissement du Bas-Rhin, du Haut-Rhin ou de la Moselle : son taux unique, sans
    /// solde (C. trav. L. 6241-1-1, II, al. 2 ; `bareme::bareme_taxe_apprentissage_en_zone`).
    ///
    /// Taxe d'apprentissage en Alsace-Moselle : le taux unique, sans solde, d'un salarié d'un établissement du
    /// Bas-Rhin, du Haut-Rhin ou de la Moselle, C. trav. L. 6241-1-1, II ; la pile le pose sur la ligne du bulletin et
    /// la cotisation 130, `droit::bareme::bareme_taxe_apprentissage_en_zone`.
    pub struct TaxeApprentissageAlsaceMoselle {
        pub taux: Taux,
    }
}

regles! {
    /// LES TAUX PAR DEFAUT DU PRELEVEMENT A LA SOURCE (CGI 204 H, III), et l'abattement d'un contrat court.
    pub struct PasParDefaut {
        #[serde(deserialize_with = "datee::regle")]
        pub abattement_contrats_courts: AbattementDUnContratCourt,
        pub grilles: GrillesDuPas,
    }
}

regle! {
    /// L'abattement d'un contrat court : la moitie du Smic mensuel net imposable (CGI 204 H, III, 1, d).
    pub struct AbattementDUnContratCourt {
        pub montant: Montant,
    }
}

regles! {
    /// Les grilles de chaque zone, a leurs dates : celle du jour du versement vaut (`pas::grille`).
    pub struct GrillesDuPas {
        #[serde(deserialize_with = "datee::toutes")]
        pub metropole: Vec<Datee<GrillePas>>,
        #[serde(deserialize_with = "datee::toutes")]
        pub guadeloupe_reunion_martinique: Vec<Datee<GrillePas>>,
        #[serde(deserialize_with = "datee::toutes")]
        pub guyane_mayotte: Vec<Datee<GrillePas>>,
    }
}

regle! {
    /// Une grille du taux par defaut (CGI 204 H, III) : ses tranches de remuneration mensuelle, et leur taux.
    pub struct GrillePas {
        pub tranches: Vec<TranchePas>,
    }
    designe {
        #[serde(rename = "type")]
        pub genre: crate::type_taux_pas::TypeDeTauxPas,
    }
}

/// UNE TRANCHE D'UNE GRILLE DU PAS : la remuneration mensuelle des `des` et sous `sous` (la premiere n'a pas de bas, la derniere
/// pas de haut), son taux. Sa grille l'ecrit d'une ligne : « Supérieure ou égale à 1 620 euros et inférieure à 1 683 euros
/// 0,5 % ».
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranchePas {
    pub des: Option<Lue<Borne<Montant>>>,
    pub sous: Option<Lue<Borne<Montant>>>,
    pub taux: Lue<Taux>,
}

impl TranchePas {
    /// `montant` est-il dans la tranche ?
    pub fn retient(&self, montant: Montant) -> bool {
        self.des.is_none_or(|b| b.0.retient(montant)) && self.sous.is_none_or(|b| b.0.retient(montant))
    }
}

impl ValeurDeTexte for TranchePas {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TranchePas, D::Error> {
        TranchePas::deserialize(d)
    }

    /// Sa ligne entiere, bornes et taux ensemble : le taux d'une autre tranche ne la dit pas.
    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.split_inclusive('%').any(|ligne| {
            let bornes = [self.des, self.sous];
            bornes.iter().flatten().all(|b| b.0.se_lit_dans(ligne)) && ligne.matches("euros").count() == bornes.iter().flatten().count() && self.taux.0.se_lit_dans(ligne)
        })
    }
}

regle! {
    /// La part de l'employeur a la complementaire sante collective obligatoire : au moins la moitie.
    pub struct SanteObligatoire {
        pub part_employeur_minimum: FractionDeTexte,
    }
}

regle! {
    /// L'ABATTEMENT DE LA CSG (CSS L. 136-2, I : « une reduction representative de frais professionnels fixee a 1,75 % »).
    pub struct AbattementCsg {
        pub taux: Taux,
    }
}

impl AbattementCsg {
    /// Ce qu'il laisse d'une remuneration : un moins son taux.
    pub fn reste(&self) -> Coefficient {
        Coefficient::UN - self.taux.en_coefficient()
    }
}

regle! {
    /// UN NOMBRE DE PLAFONDS DE LA PAIE : une borne de tranche (`TranchesDuPlafond`), ou la limite de l'abattement de la CSG.
    ///
    /// La limite de l'abattement de la CSG : la reduction de 1,75 % ne vaut que « pour leur montant inferieur a quatre
    /// fois la valeur du plafond mentionne a l'article L. 241-3 » (CSS L. 136-2, I), un plafond qui se calcule comme
    /// celui de la vieillesse (BOSS, assiette generale, § 290) : le plafond de la paie.
    ///
    /// Limite de l'abattement de la CSG : le nombre de plafonds de la paie sous lequel le brut est abattu de 1,75 %,
    /// CSS L. 136-2, I ; l'assiette qu'elle donne, `Pile::assiette_csg`, sur la part abattue que les assiettes
    /// plafonnées disent.
    pub struct TantDePlafonds {
        pub plafonds: Fois,
    }
}

impl TantDePlafonds {
    /// Ce nombre.
    pub fn nombre(&self) -> Coefficient {
        self.plafonds.nombre()
    }
}

regles! {
    /// LES TRANCHES DU PLAFOND D'UNE PAIE, en nombre de plafonds (`plafond::assiettes_plafonnees`) : la tranche 2 de la
    /// retraite complementaire va jusqu'a `t2` plafonds (ANI Agirc-Arrco du 17/11/2017, art. 32 : « le montant egal a huit
    /// fois ce meme plafond »), et avec elle la tranche 1 + 2 et la CET ; la tranche 2 de la prevoyance conventionnelle,
    /// jusqu'a `t2_conventionnelle` (IDCC 1285, titre XII : « l'equivalent de 4 plafonds ») ; le chomage et l'AGS, dans la
    /// limite de `chomage` (reglement general de l'assurance chomage, art. 49 : « quatre fois le plafond ») ; l'Apec d'un
    /// cadre, dans celle de `apec` (Audiens : « 4 fois le plafond de la Securite sociale »). Chacune se lit ici, avec son
    /// texte.
    pub struct TranchesDuPlafond {
        pub t2: TantDePlafonds,
        pub t2_conventionnelle: TantDePlafonds,
        pub chomage: TantDePlafonds,
        pub apec: TantDePlafonds,
    }
}

regle! {
    /// LES TEXTES DE LA REGULARISATION DU PLAFOND SUR L'ANNEE CIVILE (CSS R. 242-2, II ; BOSS, assiette generale,
    /// § 1220-1250), ses seules notes : la regle n'a aucune valeur a lire, elle est dans le moteur
    /// (`plafond::se_regularise`, `plafond::assiettes_plafonnees`).
    ///
    /// Régularisation du plafond : les textes, que le barème cite : CSS R. 242-2, II ; BOSS § 290, 1220-1250 ; la règle
    /// est dans le moteur : toute paie qui n'est pas celle d'un artiste se régularise, permanent ou technicien
    /// intermittent, `droit::plafond::se_regularise`.
    pub struct RegularisationDuPlafond {}
}

impl Pile {
    /// L'ASSIETTE DE LA CSG ET DE LA CRDS de la part `montant` d'un brut `brut` (la somme des rubriques soumises), dont
    /// l'abattement de la CSG abat `abattue` (`plafond::Regularisees::abattue_csg` : la part sous `limite_abattement_csg`
    /// fois le plafond, regularisee sur l'annee quand la paie se regularise) : `montant` moins sa part de l'abattement
    /// (`abattement_de`), au prorata de son montant dans le brut (CSS L. 136-2, I). Une paie dont tout le brut est abattu
    /// abat chaque part de son taux ; un brut nul n'a aucune part ou mettre l'abattement (le calcul le pose sur
    /// sa premiere rubrique).
    pub fn assiette_csg(&self, montant: Montant, brut: Montant, abattue: Montant) -> Montant {
        if abattue == brut || brut.est_nul() {
            return montant * self.abattement_csg.reste();
        }
        montant - self.abattement_de(abattue).prorata(montant, brut)
    }

    /// L'ABATTEMENT DE LA CSG sur la part abattue `abattue` (CSS L. 136-2, I : « une reduction representative de frais
    /// professionnels fixee a 1,75 % ») : `abattue` fois son taux, exact. Ce que la taxe sur les
    /// salaires rend a l'assiette de la CSG (CGI 231, 1 : la reduction « n'est pas applicable »).
    pub fn abattement_de(&self, abattue: Montant) -> Montant {
        abattue * (Coefficient::UN - self.abattement_csg.reste())
    }
}

regle! {
    /// LE PLAFOND JOURNALIER D'UN INTERMITTENT, par jour travaille : la tranche 1 de la retraite d'un cadre, et de la prevoyance
    /// de tout intermittent.
    pub struct PlafondJournalier {
        pub montant: MontantUnitaire,
    }
}

regle! {
    /// LA LIMITE DES TRANCHES JOURNALIERES D'UN INTERMITTENT (`plafond_journalier` fois ses jours : la tranche 1 de la
    /// retraite d'un cadre, et ses tranches au-dela, la prevoyance de tout intermittent) : Audiens, Parametres 2026 (l. 41-46),
    /// « les plafonds applicables sont les plafonds journaliers - dans la limite du plafond mensuel » ; les Parametres 2025
    /// ne la disent pas, et le bareme 2025 n'en a pas. Le calcul la pose a un seul endroit (`calcul::calculer_periode`).
    ///
    /// Limite des tranches journalières d'un intermittent : le plafond journalier par jour du contrat, « dans la limite
    /// du plafond mensuel » : Audiens 2026, absente en 2025 ; le plafond qui limite.
    pub struct LimiteDuPlafondJournalier {}
    designe {
        pub dans_la_limite_du: PlafondQuiLimite,
    }
}

/// LE PLAFOND QUI LIMITE LES TRANCHES JOURNALIERES (`LimiteDuPlafondJournalier`) : le plafond mensuel de la Securite
/// sociale de l'annee (`PlafondSecuriteSociale::mensuel`), le seul que le texte nomme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlafondQuiLimite {
    PlafondMensuel,
}

impl socle::valeur_de_texte::Designation for PlafondQuiLimite {}

regle! {
    /// La valeur mensuelle du plafond de la Securite sociale, que son arrete fixe chaque annee.
    pub struct PlafondMensuel {
        pub montant: MontantDUneCase,
    }
}

regle! {
    /// Le nombre d'heures d'une annee de travail, sur lequel le plafond horaire se calcule (CSS D. 242-19 ; C. trav. L. 3123-1, 3°).
    pub struct HeuresDUneAnnee {
        pub heures: NonNul<Heures>,
    }
}

regles! {
    /// LE PLAFOND DE LA SECURITE SOCIALE : sa valeur mensuelle, et celles que D. 242-19 en tire, « arrondie[s] à l'euro le plus
    /// proche » : l'annuelle, « multipliée par 12 », le plafond de la tranche 1 de l'annee de la retraite complementaire d'un
    /// intermittent (`plafond::tranches_sous_le_plafond_annuel`) ; l'horaire, l'annuelle « divisée par le nombre d'heures
    /// annuelles de travail ».
    pub struct PlafondSecuriteSociale {
        #[serde(deserialize_with = "datee::regle")]
        pub mois: PlafondMensuel,
        pub heures_de_l_annee: HeuresDUneAnnee,
    }
}

impl PlafondSecuriteSociale {
    /// Sa valeur mensuelle.
    pub fn mensuel(&self) -> Montant {
        self.mois.montant.montant().d_une_unite()
    }

    /// Sa valeur annuelle.
    pub fn annuel(&self) -> Montant {
        self.mensuel().sur_l_annee()
    }

    /// Sa valeur horaire.
    pub fn horaire(&self) -> MontantUnitaire {
        self.annuel().pour_chacune_des_heures(self.heures_de_l_annee.heures).a_l_euro()
    }

    /// Ses valeurs mensuelle et horaire, telles qu'une paie les lit.
    pub fn pss(&self) -> crate::plafond::Pss {
        crate::plafond::Pss::en_euros_entiers(self.mensuel(), self.horaire())
    }
}

/// LA COTISATION D'UNE LIGNE DU BULLETIN : la cle d'une rubrique de `rubriques_bulletin` du bareme (`maladie`,
/// `retraite_t1`), et ce qui la nomme ailleurs dans le bareme (`rubriques_abattues` de la deduction forfaitaire
/// specifique). Ce n'est pas une cotisation de la DSN (`cotisations_dsn`, dont la cle est le code S21.G00.81.001), ni
/// une rubrique du catalogue de paie (`catalogue::CodeDeRubrique`). INFERENCE (aucun texte n'en fixe la forme : c'est
/// une cle du logiciel) : une cle n'est jamais vide ; rien de plus ne vaut pour toutes celles des baremes livres. Une
/// cle que le moteur nomme lui-meme est une constante (`du_moteur`) ; une cle d'un bareme se lit (`lire`).
///
/// Cotisation du bulletin : une ligne de cotisation du barème (`rubriques_bulletin`), par sa clé : `maladie`,
/// `retraite_t1`. Que nomment les modifications d'une couche, `rubriques_retirees`, `apres`, `du_corps`, les `lignes`
/// d'une cotisation DSN ou d'une contribution, `rubriques_abattues` de la DFS et les rubriques d'une DFS calculée ; une
/// clé que le moteur nomme est une constante (`MUTUELLE`, `RETRAITE_T1`…). À unifier : `LigneCotisation.id` et ce qui
/// la relit, en `String`. Ce n'est ni une rubrique du catalogue, ni une cotisation de la DSN.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdDeCotisation(std::borrow::Cow<'static, str>);

impl socle::valeur_de_texte::Designation for IdDeCotisation {}

impl IdDeCotisation {
    /// La cle ecrite `texte` ; vide, elle se refuse.
    pub fn lire(texte: &str) -> socle::echec::R<IdDeCotisation> {
        if texte.is_empty() {
            return Err(socle::refus!("clé de cotisation vide"));
        }
        Ok(IdDeCotisation(std::borrow::Cow::Owned(texte.to_string())))
    }

    /// LA CLE D'UNE COTISATION QUE LE MOTEUR NOMME, ecrite en Rust : une constante, dont le compilateur refuse une cle
    /// vide.
    pub const fn du_moteur(cle: &'static str) -> IdDeCotisation {
        assert!(!cle.is_empty(), "clé de cotisation vide");
        IdDeCotisation(std::borrow::Cow::Borrowed(cle))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for IdDeCotisation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IdDeCotisation {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> socle::echec::R<IdDeCotisation> {
        IdDeCotisation::lire(&s)
    }
}

impl From<IdDeCotisation> for String {
    fn from(c: IdDeCotisation) -> String {
        c.0.into_owned()
    }
}

crate::cle_opaque! {
    /// LA CATEGORIE D'UNE SECTION DU BAREME (`par_categorie` : `cadre`, `cadre_permanent`), que le calcul d'un cadre lit
    /// (`bareme::bareme_cadre`). Une cle du logiciel (`cle_opaque!`) ; celles que le moteur lit sont des constantes
    /// (`CADRE`, `CADRE_PERMANENT`) ; celle d'un bareme se lit.
    pub struct CategorieDuBareme, "catégorie du barème";
}

/// Les sections d'un cadre : intermittent (`cadre`), paye au mois (`cadre_permanent`).
pub const CADRE: CategorieDuBareme = CategorieDuBareme::du_moteur("cadre");
pub const CADRE_PERMANENT: CategorieDuBareme = CategorieDuBareme::du_moteur("cadre_permanent");

crate::cle_opaque! {
    /// LA FAMILLE D'UNE COTISATION AU BULLETIN (arrete du 25/02/2016 : `RETRAITE`, `SANTÉ`, `ASSURANCE CHÔMAGE`…), sous
    /// laquelle le bulletin la range : `famille` d'une rubrique du bareme, d'une ligne calculee, d'une ligne qu'un bulletin
    /// importe imprime (la cle de `familles` de la table de lecture, ecrite comme le bareme ecrit la famille ; une famille
    /// que le bareme n'a pas, comme l'arrete la nomme : `atelier/reference/sources/montant-net-social/
    /// legi-arrete-20160225-bulletin/LEGIARTI000049854119.xml`). Gardee telle que lue (`cle_opaque!`) : l'AT/MP s'y ecrit
    /// avec un tiret court ou un tiret long (la table de lecture prend le tiret long, celui du corps du socle) ; celles que
    /// le moteur lit ou pose sont des constantes (`FAMILLE_RETRAITE`, `FAMILLE_ALLEGEMENTS`, `FAMILLE_CSG`, `FAMILLE_CONGES_SPECTACLES`).
    pub struct FamilleDeCotisation, "famille d'une cotisation";
}

/// La famille des assurances vieillesse, que la reduction des heures en plus lit (`engagement::heures_en_plus`).
pub const FAMILLE_RETRAITE: FamilleDeCotisation = FamilleDeCotisation::du_moteur("RETRAITE");
/// La famille des lignes que le calcul compose pour les reductions et exonerations de cotisations.
pub const FAMILLE_ALLEGEMENTS: FamilleDeCotisation = FamilleDeCotisation::du_moteur("EXONÉRATIONS ET ALLÈGEMENTS DE COTISATIONS");
/// La famille des lignes de la CSG et de la CRDS.
pub const FAMILLE_CSG: FamilleDeCotisation = FamilleDeCotisation::du_moteur("CSG / CRDS");
/// La famille de la cotisation a la caisse des Congés Spectacles, que l'import d'un bulletin lit
/// (`routes::importation::bulletins`, la marque d'un intermittent).
pub const FAMILLE_CONGES_SPECTACLES: FamilleDeCotisation = FamilleDeCotisation::du_moteur("CONGÉS SPECTACLES");

/// Les cotisations que le moteur nomme lui-meme (`bareme`) : la mutuelle, la prevoyance, la contribution
/// conventionnelle, la retraite complementaire (ses deux tranches et la CET), le versement mobilite, le regime local
/// d'Alsace-Moselle.
pub const MUTUELLE: IdDeCotisation = IdDeCotisation::du_moteur("mutuelle");
pub const PREVOYANCE: IdDeCotisation = IdDeCotisation::du_moteur("prevoyance");
pub const RETRAITE_T2: IdDeCotisation = IdDeCotisation::du_moteur("retraite_t2");
pub const CET: IdDeCotisation = IdDeCotisation::du_moteur("cet");
pub const PREVOYANCE_T2: IdDeCotisation = IdDeCotisation::du_moteur("prevoyance_t2");
pub const VERSEMENT_MOBILITE: IdDeCotisation = IdDeCotisation::du_moteur("versement_mobilite");
pub const VERSEMENT_MOBILITE_ADDITIONNEL: IdDeCotisation = IdDeCotisation::du_moteur("versement_mobilite_additionnel");
pub const VERSEMENT_MOBILITE_REGIONAL: IdDeCotisation = IdDeCotisation::du_moteur("versement_mobilite_regional");
pub const REGIME_LOCAL: IdDeCotisation = IdDeCotisation::du_moteur("regime_local");
pub const FORFAIT_SOCIAL: IdDeCotisation = IdDeCotisation::du_moteur("forfait_social");
/// La contribution de l'employeur sur les indemnites de rupture (`calcul::rupture`).
pub const CONTRIBUTION_DE_RUPTURE: IdDeCotisation = IdDeCotisation::du_moteur("contribution_de_rupture");
/// La famille des contributions que l'employeur paie seul.
pub const FAMILLE_DE_L_EMPLOYEUR: FamilleDeCotisation = FamilleDeCotisation::du_moteur("AUTRES CONTRIBUTIONS DUES PAR L'EMPLOYEUR");
pub const CCN: IdDeCotisation = IdDeCotisation::du_moteur("ccn");
pub const RETRAITE_T1: IdDeCotisation = IdDeCotisation::du_moteur("retraite_t1");
/// Les lignes du bareme que le calcul lit par leur cle : la CSG deductible et la CSG-CRDS non deductible (le net fiscal,
/// les heures en plus), les assurances vieillesse (la reduction des heures en plus), l'APEC (ses deux tranches, que le
/// bulletin et les ecarts groupent), l'AT/MP.
pub const CSG_DED: IdDeCotisation = IdDeCotisation::du_moteur("csg_ded");
pub const CSG_CRDS_ND: IdDeCotisation = IdDeCotisation::du_moteur("csg_crds_nd");
/// Les memes, de l'indemnite d'activite partielle (`calcul::remplacement`).
pub const CSG_DED_REMPLACEMENT: IdDeCotisation = IdDeCotisation::du_moteur("csg_ded_remplacement");
pub const CSG_CRDS_ND_REMPLACEMENT: IdDeCotisation = IdDeCotisation::du_moteur("csg_crds_nd_remplacement");
pub const VIEIL_PLAF: IdDeCotisation = IdDeCotisation::du_moteur("vieil_plaf");
pub const VIEIL_DEPLAF: IdDeCotisation = IdDeCotisation::du_moteur("vieil_deplaf");
pub const APEC_T1: IdDeCotisation = IdDeCotisation::du_moteur("apec_t1");
pub const APEC_T2: IdDeCotisation = IdDeCotisation::du_moteur("apec_t2");
pub const ATMP: IdDeCotisation = IdDeCotisation::du_moteur("atmp");
/// Les contributions que l'employeur paie seul et que le modele du bulletin agrege dans « Autres charges dues par
/// l'employeur » (la caisse des Conges Spectacles et Thalie sante comprises), et celles de la convention (FNAS, FCAP,
/// paritarisme), que la comparaison d'un bulletin importe groupe (`engagement::ecarts::cotisation_de`).
pub const AUTRES_1: IdDeCotisation = IdDeCotisation::du_moteur("autres_1");
pub const AUTRES_2: IdDeCotisation = IdDeCotisation::du_moteur("autres_2");
pub const AUTRES_3: IdDeCotisation = IdDeCotisation::du_moteur("autres_3");
pub const AUTRES_4: IdDeCotisation = IdDeCotisation::du_moteur("autres_4");
pub const CONGES_SPEC: IdDeCotisation = IdDeCotisation::du_moteur("conges_spec");
/// Thalie Sante des intermittents, ses deux tranches de prevoyance (fiche Audiens 139, `<TAPrev>` et `<TBPrev>`).
pub const THALIE: IdDeCotisation = IdDeCotisation::du_moteur("thalie");
pub const THALIE_TB: IdDeCotisation = IdDeCotisation::du_moteur("thalie_tb");
pub const FCAP: IdDeCotisation = IdDeCotisation::du_moteur("fcap");
pub const PARITARISME: IdDeCotisation = IdDeCotisation::du_moteur("paritarisme");
/// Les lignes dont l'organisme et le compte de tiers recoivent les parts Urssaf et chomage de la reduction generale
/// (l'etat des cotisations par organisme, les ecritures comptables ; la part retraite : `RETRAITE_T1`).
pub const MALADIE: IdDeCotisation = IdDeCotisation::du_moteur("maladie");
pub const CHOMAGE: IdDeCotisation = IdDeCotisation::du_moteur("chomage");
/// Les allocations familiales, que le modele du bulletin imprime sur sa ligne « Famille » (`documents::bulletin`).
pub const ALLOCATIONS_FAMILIALES: IdDeCotisation = IdDeCotisation::du_moteur("famille");
/// La ligne que le calcul compose lui-meme, hors du bareme, pour la reduction generale (celles des heures en plus :
/// `engagement::heures_en_plus`).
pub const REDUCTION_GENERALE: IdDeCotisation = IdDeCotisation::du_moteur("reduction_generale");

ligne! {
    /// Une ligne de cotisation du bulletin.
    pub struct Rubrique {
        pub id: IdDeCotisation,
        pub famille: Option<FamilleDeCotisation>,
        pub libelle: Option<Libelle>,
        /// Son assiette dans les bases du calcul.
        pub base: Option<Assiette>,
        /// Les deux parts, en pourcent ; absente ou nulle : pas de part de ce cote.
        pub taux_pat: Option<TauxDeCotisation>,
        pub taux_sal: Option<TauxDeCotisation>,
        /// Le complement de taux patronal au-dela d'un seuil de SMIC.
        pub complement: Option<Complement>,
        /// La CET d'un cadre intermittent, fondue dans sa ligne de tranche quand elle est due (celle d'un permanent est sa
        /// propre ligne, `CET`, de `par_nature.permanent`).
        pub cet_si_depasse: Option<Cet>,
        pub masquer_base_et_taux: Option<bool>,
        /// Ce qui remplit le taux, quand ce n'est pas le bareme.
        pub rempli_par: Option<RempliPar>,
        /// La ligne de la taxe d'apprentissage, que la pile retire d'une compagnie qui n'y est pas assujettie.
        pub taxe_apprentissage: Option<bool>,
        /// Une rubrique ajoutee : celle apres laquelle elle se range (`bareme::empiler`).
        pub apres: Option<IdDeCotisation>,
        /// LES COMPOSANTS D'UNE PART PATRONALE QUE PLUSIEURS ORGANISMES ENCAISSENT (`autres_1` des intermittents :
        /// l'Urssaf, l'Afdas) : chacun son taux et son organisme. Le taux patronal en est la somme
        /// (`bareme::taux_des_composants`, a la lecture du socle : il ne s'ecrit pas a cote), et le montant de la ligne
        /// se calcule sur ce taux, arrondi une fois. Le journal comptable et l'etat des
        /// cotisations par organisme y lisent ce que chacun encaisse (`engagement::encaissements`) ; une couche qui pose
        /// un autre taux patronal les retire (`bareme::modifier`).
        pub composants_encaisses: Option<Vec<ComposantAUnOrganisme>>,
        /// LES COTISATIONS SOUS LESQUELLES LA LIGNE SE DECLARE PAR SALARIE A L'URSSAF (S21.G00.81.001), une par composant,
        /// dans leur ordre ; les composants d'apres n'en ont pas ici. Sans composants, une seule : la ligne entiere, ses
        /// deux parts. `bareme::bareme_du_detail_urssaf` en fait les cotisations de la DSN, au taux de la ligne.
        pub codes81: Option<Vec<CodeCotisation81>>,
    }
    regles {
        /// LE TYPE DE COMPOSANT DE LA BASE 31 de la DSN (S21.G00.79.001) que declare une cotisation de base 31 qui nomme
        /// la ligne (`CotisationDsn::lignes`, `ContributionDsn::lignes`), avec sa source ; la sante de la 3090 le pose de
        /// son releve (`bareme::bareme_sante`), la tranche 2 d'un permanent de son regime (`bareme::bareme_prevoyance`).
        /// Une ligne qu'une telle cotisation nomme le porte (test de structure du bareme livre).
        pub composant_79: Option<Composant79>,
    }
}

socle::noms_fermes! {
    /// CE QUI REMPLIT LE TAUX D'UNE LIGNE QUE LE BAREME NE DIT PAS.
    ///
    /// Ce qui remplit un taux : le taux AT/MP de l'établissement (plein, ou au tarif d'un artiste), la prévoyance, la santé.
    RempliPar, "ce qui remplit un taux" {
        TauxAtmp = "taux_atmp",
        TauxAtmpDUnArtiste = "taux_atmp_d_un_artiste",
        Prevoyance = "prevoyance",
        Sante = "sante",
    }
}

impl RempliPar {
    /// La ligne porte le taux AT/MP de l'etablissement (`bareme::bareme_atmp`).
    pub fn est_le_taux_atmp(self) -> bool {
        matches!(self, RempliPar::TauxAtmp | RempliPar::TauxAtmpDUnArtiste)
    }
}

socle::noms_fermes! {
    /// LA MAJORATION DES CONGES QU'UNE PAIE PORTE (`MajorationsDesConges`) : l'employeur affilie a une caisse de conges
    /// acquitte par elle les contributions dues sur les indemnites que la caisse verse.
    ///
    /// Majoration des congés d'une paie : celle d'un intermittent, celle de droit commun, ou aucune (hors de la caisse).
    CongesMajores, "majoration des congés" {
        DUnIntermittent = "d_un_intermittent",
        DeDroitCommun = "de_droit_commun",
        Aucune = "aucune",
    }
}

crate::source::regle! {
    pub struct MajorationDesConges {
        pub taux: Taux,
    }
}

crate::source::regles! {
    /// LES MAJORATIONS DES CONTRIBUTIONS D'UN EMPLOYEUR AFFILIE A UNE CAISSE DE CONGES (CSS L. 243-1-3 et D. 243-0-2) : celle
    /// de toutes, et, pour un intermittent du spectacle, celle de la taxe d'apprentissage.
    pub struct MajorationsDesConges {
        pub droit_commun: MajorationDesConges,
        pub apprentissage_d_un_intermittent: MajorationDesConges,
    }
}

impl Pile {
    /// Ce qui multiplie l'assiette du FNAL, du versement mobilite et de la formation.
    pub fn majoration_des_contributions(&self) -> Coefficient {
        match self.conges_majores {
            CongesMajores::DUnIntermittent | CongesMajores::DeDroitCommun => self.majorations_des_conges.droit_commun.coefficient(),
            CongesMajores::Aucune => Coefficient::UN,
        }
    }

    /// Ce qui multiplie l'assiette de la taxe d'apprentissage.
    pub fn majoration_de_l_apprentissage(&self) -> Coefficient {
        match self.conges_majores {
            CongesMajores::DUnIntermittent => self.majorations_des_conges.apprentissage_d_un_intermittent.coefficient(),
            CongesMajores::DeDroitCommun => self.majorations_des_conges.droit_commun.coefficient(),
            CongesMajores::Aucune => Coefficient::UN,
        }
    }
}

impl MajorationDesConges {
    fn coefficient(&self) -> Coefficient {
        Coefficient::UN + self.taux.en_coefficient()
    }
}

ligne! {
    /// UN COMPOSANT D'UNE PART PATRONALE QUE PLUSIEURS ORGANISMES ENCAISSENT (`Rubrique::composants_encaisses`) : le nom
    /// de la contribution, et le taux que l'organisme `organisme` encaisse.
    ///
    /// Composant d'une part patronale que plusieurs organismes encaissent : `autres_1` des intermittents) : son nom, un
    /// taux et l'organisme qui l'encaisse ; le taux de la ligne en est la somme.
    pub struct ComposantAUnOrganisme {
        pub libelle: Libelle,
        pub taux: TauxDeCotisation,
        pub organisme: crate::organismes::CleDOrganisme,
    }
}

impl Rubrique {
    /// Une rubrique que le moteur compose : son identifiant, et rien d'autre de dit.
    pub(crate) fn nommee(id: IdDeCotisation) -> Rubrique {
        Rubrique {
            id,
            famille: None,
            libelle: None,
            base: None,
            taux_pat: None,
            taux_sal: None,
            complement: None,
            cet_si_depasse: None,
            masquer_base_et_taux: None,
            composant_79: None,
            rempli_par: None,
            taxe_apprentissage: None,
            apres: None,
            composants_encaisses: None,
            codes81: None,
            source: None,
            note: None,
        }
    }

    /// CE QUI FONDE LA LIGNE, tel que le bulletin en clair l'ouvre : les textes de ses taux, puis ce qu'elle dit d'autre
    /// (`source` : sa base). Aucun quand un de ses taux n'a pas de texte (celui de la compagnie, de son contrat), ni pour une
    /// somme de composants que plusieurs organismes encaissent, dont chacun dit le sien.
    pub fn fondement(&self) -> Option<Fondement> {
        if self.composants_encaisses.is_some() {
            return None;
        }
        let complement = self.complement.as_ref().map(|c| &c.taux);
        let cet = self.cet_si_depasse.iter().flat_map(|c| [&c.pat, &c.sal]);
        let taux: Vec<&TauxDeCotisation> = self.taux_pat.iter().chain(&self.taux_sal).chain(complement).chain(cet).collect();
        if taux.is_empty() {
            return self.source.clone();
        }
        let textes: Option<Vec<Fondement>> = taux.into_iter().map(TauxDeCotisation::dit_par).collect();
        Fondement::reunis(textes?.iter().chain(&self.source).collect())
    }
}

ligne! {
    /// Le taux qui s'ajoute au taux patronal quand la remuneration depasse le seuil de SMIC `seuil_smic` (sans seuil : toujours).
    pub struct Complement {
        pub taux: TauxDeCotisation,
        pub seuil_smic: Option<reduction::SeuilDeSmic>,
    }
}

ligne! {
    /// Les taux patronal et salarial de la CET.
    #[derive(PartialEq)]
    pub struct Cet {
        pub pat: TauxDeCotisation,
        pub sal: TauxDeCotisation,
    }
}

crate::source::regle! {
    /// La cotisation d'une personne couverte, en pourcentage du plafond mensuel de la Securite sociale.
    pub struct CotisationSante {
        pub taux: socle::valeur_de_texte::TauxDUneCase,
    }
}

crate::source::regles! {
    /// Un niveau de la complementaire sante des permanents de la 3090 (fiche de parametrage d'Audiens), par personne couverte.
    pub struct TarifsDeSante {
        #[serde(deserialize_with = "datee::regle")]
        pub assure: CotisationSante,
        #[serde(deserialize_with = "datee::regle")]
        pub conjoint: CotisationSante,
        #[serde(deserialize_with = "datee::regle")]
        pub enfant: CotisationSante,
    }
}

crate::source::regle! {
    /// Un type de composant de base assujettie (S21.G00.79.001), et le texte qui le nomme.
    #[derive(PartialEq)]
    pub struct Composant79 {
        pub genre: crate::base_assujettie::TypeDeComposant,
    }
}

/// Une modification d'une rubrique du corps par une couche (`rubriques` d'une section) : chaque case qu'elle dit
/// remplace celle de la rubrique, une case qu'elle ne dit pas (absente ou nulle) ne change pas ; `efface` nomme les
/// parts que la couche retire (la rubrique n'a plus de part de ce cote : `Rubrique::taux_pat`, `taux_sal`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(from = "RubriqueEcrite")]
pub struct RubriqueModifiee {
    pub famille: Option<FamilleDeCotisation>,
    pub libelle: Option<Libelle>,
    pub base: Option<Assiette>,
    pub taux_pat: Option<TauxDeCotisation>,
    pub taux_sal: Option<TauxDeCotisation>,
    pub efface: Option<Vec<Part>>,
    pub cet_si_depasse: Option<Cet>,
    pub composant_79: Option<Composant79>,
    /// Ce qui fonde ce que la couche dit en dehors de ses taux (`Rubrique::source`).
    pub source: Option<Fondement>,
    pub note: Option<String>,
}

impl Designation for RubriqueModifiee {}

/// `RubriqueModifiee`, telle qu'elle s'ecrit : une compagnie y ecrit aussi les composants d'un taux.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RubriqueEcrite {
    famille: Option<FamilleDeCotisation>,
    libelle: Option<Libelle>,
    base: Option<Assiette>,
    taux_pat: Option<TauxDeCotisation>,
    taux_sal: Option<TauxDeCotisation>,
    efface: Option<Vec<Part>>,
    composants: Option<taux::ComposantsDUneCompagnie>,
    composants_pat: Option<taux::ComposantsDUneCompagnie>,
    composants_sal: Option<taux::ComposantsDUneCompagnie>,
    cet_si_depasse: Option<Cet>,
    composant_79: Option<Composant79>,
    #[serde(default, rename = "rempli_par", deserialize_with = "socle::forme::non_lue")]
    _rempli_par: socle::forme::NonLue,
    #[serde(default, rename = "a_confirmer", deserialize_with = "socle::forme::non_lue")]
    _a_confirmer: socle::forme::NonLue,
    source: Option<Fondement>,
    note: Option<String>,
}

impl From<RubriqueEcrite> for RubriqueModifiee {
    fn from(e: RubriqueEcrite) -> RubriqueModifiee {
        let taux_pat = taux::d_une_couche(e.taux_pat, e.composants.or(e.composants_pat), e.source.as_ref());
        let taux_sal = taux::d_une_couche(e.taux_sal, e.composants_sal, e.source.as_ref());
        let source = taux::hors_des_taux(e.source, taux_pat.is_some() || taux_sal.is_some());
        RubriqueModifiee {
            famille: e.famille,
            libelle: e.libelle,
            base: e.base,
            taux_pat,
            taux_sal,
            efface: e.efface,
            cet_si_depasse: e.cet_si_depasse,
            composant_79: e.composant_79,
            source,
            note: e.note,
        }
    }
}

ligne! {
    /// Une cotisation individuelle de la DSN (bloc 81), et la base qu'elle declare au bloc 78.
    pub struct CotisationDsn {
        pub bloc78: BaseAssujettie,
        pub code81: Option<CodeCotisation81>,
        pub org: Option<OrganismeDeLaDsn>,
        pub base: Option<Assiette>,
        pub taux: Option<TauxDeCotisation>,
        pub base78: Assiette,
        /// La base de la ligne s'arrete au plafond de la periode.
        pub plafond: Option<bool>,
        pub affectation: Option<crate::code_cotisation::IdentifiantDAffiliation>,
        /// L'adhesion sous laquelle se declare la base 31 de la cotisation (`AdhesionDeLaCotisation`) : la DSN y lit la
        /// reference que son bloc 70 declare, que cite 78.005. `affectation` est la place de cette adhesion dans l'annee
        /// du bareme.
        pub adhesion: Option<crate::organismes::AdhesionDeLaCotisation>,
        /// La cotisation n'est due qu'au-dela de ce seuil de SMIC.
        pub seuil_smic: Option<reduction::SeuilDeSmic>,
        /// Le versement dont le montant la compte ; sans elle, son code (`CleDeTotalisation`).
        pub cle_total: Option<CleDeTotalisation>,
        /// La commune du versement mobilite (`bareme::bareme_vm`).
        pub code_insee: Option<crate::fiche::CodeInsee>,
        /// Les lignes du bulletin dont la cotisation est la somme.
        pub lignes: Option<Vec<IdDeCotisation>>,
        /// LA LIGNE DU BULLETIN QUE PAIE L'ORGANISME DE LA COTISATION, quand elle n'en est pas la somme (`lignes`) : une
        /// ligne qui fond plusieurs cotisations du meme organisme (le chomage des intermittents : 040, 048, 041) ou que
        /// la cotisation declare a son taux (la prevoyance des intermittents). Le journal comptable et l'etat des
        /// cotisations par organisme y lisent a qui va la ligne (`engagement::encaissements`) ; la DSN ne la lit pas.
        pub paie_la_ligne: Option<IdDeCotisation>,
        /// Une cotisation ajoutee : celle apres laquelle elle se range.
        pub apres: Option<CodeCotisation81>,
    }
    regles {
        /// LE COMPOSANT DE SA BASE 31 QUAND ELLE SE DECLARE A SON TAUX (sans `lignes` : la prevoyance des intermittents,
        /// adhesion INTERBRANCHE), avec le texte qui le dit ; `dsn::cotisations` le declare sur la base qu'elle retient.
        /// Une cotisation qui somme des lignes prend le composant de chacune (`Rubrique::composant_79`).
        pub composant_79: Option<Composant79>,
    }
}

impl CotisationDsn {
    /// UNE COTISATION QUE LA PILE AJOUTE d'elle-meme (le versement mobilite, le regime local d'Alsace-Moselle) : sa base
    /// 78 est le brut, son taux porte sur `base`.
    pub(crate) fn sur_le_brut(bloc78: BaseAssujettie, code81: CodeCotisation81, org: OrganismeDeLaDsn, base: Assiette, taux: TauxDeCotisation) -> CotisationDsn {
        CotisationDsn {
            bloc78,
            code81: Some(code81),
            org: Some(org),
            base: Some(base),
            taux: Some(taux),
            base78: Assiette::Brut,
            plafond: None,
            affectation: None,
            adhesion: None,
            seuil_smic: None,
            cle_total: None,
            code_insee: None,
            lignes: None,
            paie_la_ligne: None,
            composant_79: None,
            apres: None,
            source: None,
            note: None,
        }
    }
}

/// Une modification d'une cotisation du corps par une couche (`cotisations_dsn` d'une categorie, par sa cle,
/// `CleDeCotisationDsn`) : chaque case qu'elle dit remplace celle de la cotisation, une case qu'elle ne dit pas
/// (absente ou nulle) ne change pas ; `efface` retire le taux.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(from = "CotisationEcrite")]
pub struct CotisationModifiee {
    /// Le bloc 78 qui la porte : le FNAL d'une compagnie de cinquante salaries et plus passe de la base plafonnee (02)
    /// a la base deplafonnee (03) (table d'equivalence Urssaf, CTP 236 et 316 sous la base 03).
    pub bloc78: Option<BaseAssujettie>,
    pub taux: Option<TauxDeCotisation>,
    pub efface: Option<Vec<CaseCotisation>>,
    pub base: Option<Assiette>,
    pub base78: Option<Assiette>,
    pub lignes: Option<Vec<IdDeCotisation>>,
    /// Ce qui fonde ce que la couche dit en dehors de son taux.
    pub source: Option<Fondement>,
    pub note: Option<String>,
}

impl Designation for CotisationModifiee {}

/// `CotisationModifiee`, telle qu'elle s'ecrit : une compagnie y ecrit aussi les composants de son taux.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CotisationEcrite {
    bloc78: Option<BaseAssujettie>,
    taux: Option<TauxDeCotisation>,
    efface: Option<Vec<CaseCotisation>>,
    composants: Option<taux::ComposantsDUneCompagnie>,
    base: Option<Assiette>,
    base78: Option<Assiette>,
    lignes: Option<Vec<IdDeCotisation>>,
    source: Option<Fondement>,
    note: Option<String>,
}

impl From<CotisationEcrite> for CotisationModifiee {
    fn from(e: CotisationEcrite) -> CotisationModifiee {
        let taux = taux::d_une_couche(e.taux, e.composants, e.source.as_ref());
        let source = taux::hors_des_taux(e.source, taux.is_some());
        CotisationModifiee { bloc78: e.bloc78, taux, efface: e.efface, base: e.base, base78: e.base78, lignes: e.lignes, source, note: e.note }
    }
}

/// Une cotisation hors des lignes 81 (S21.G00.54, types 92 et 93) : un taux sur une base que le bareme nomme, ou la
/// somme de lignes patronales du bulletin.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum CotisationSupplementaire {
    SurUneBase(TauxSurUneBase),
    DesLignes(LignesPatronales),
}

impl Designation for CotisationSupplementaire {}

ligne! {
    /// Un taux sur une base (`CotisationSupplementaire`) : la base est toujours dite. Le bareme ecrit le taux sous la
    /// cle `taux_sur_brut`, quelle que soit la base.
    pub struct TauxSurUneBase {
        #[serde(rename = "taux_sur_brut")]
        pub taux_sur_la_base: TauxDeCotisation,
        pub base: Assiette,
    }
}

ligne! {
    /// La somme des parts patronales de lignes du bulletin (`CotisationSupplementaire`).
    pub struct LignesPatronales {
        pub lignes_patronales: Vec<IdDeCotisation>,
    }
}

ligne! {
    /// Ce que la DSN declare de la reduction : les codes 81 de ses parts, le CTP du bordereau.
    #[derive(Default, PartialEq)]
    pub struct CodesDeLaReductionEnDsn {
        pub code81_urssaf: Option<CodeCotisation81>,
        pub code81_chomage: Option<CodeCotisation81>,
        pub code81_retraite: Option<CodeCotisation81>,
        pub ctp: Option<crate::organismes::CodeCtp>,
        pub ctp_regularisation: Option<crate::organismes::CodeCtp>,
        pub qualifiant: Option<crate::organismes::QualifiantDAssiette>,
        pub cle_total_chomage: Option<CleDeTotalisation>,
        pub cle_total_urssaf: Option<CleDeTotalisation>,
    }
}

ligne! {
    /// La section d'un statut (`par_statut`) : ses sections remplacent celles du corps (`bareme::bareme_du_statut`).
    pub struct CoucheStatut {
        pub rubriques_bulletin: Option<Vec<Rubrique>>,
        pub cotisations_dsn: Option<Vec<CotisationDsn>>,
        /// Le statut ouvre droit a la reduction generale, declaree ainsi.
        pub reduction_generale: Option<CodesDeLaReductionEnDsn>,
        /// Le regime local d'Alsace-Moselle du statut, qui remplace celui du corps (l'artiste, au taux abattu de 30 %) :
        /// exige, un statut ne prend jamais le taux d'un autre.
        pub regime_local_alsace_moselle: RegimeLocal,
    }
}

ligne! {
    /// La section d'une categorie (`par_categorie` : cadre, cadre permanent), et ses sections par statut.
    #[derive(Default)]
    pub struct CoucheCategorie {
        /// Les rubriques du corps que la categorie retire avant d'ajouter les siennes (`rubriques_ajoutees`) : un cadre
        /// intermittent retire la tranche 2 et la CET de l'annee des non-cadres, ses tranches etant journalieres.
        pub rubriques_retirees: Option<Vec<IdDeCotisation>>,
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub rubriques_ajoutees: Option<Vec<Rubrique>>,
        pub cotisation_prevoyance_retraite_supp: Option<CotisationSupplementaire>,
        pub cotisations_ajoutees: Option<Vec<CotisationDsn>>,
        pub cotisations_dsn: Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
        pub par_statut: Option<BTreeMap<Statut, CoucheCategorie>>,
    }
}

ligne! {
    /// La section d'une nature de contrat (`par_nature` : permanent) : remplacer, retirer, ajouter des rubriques.
    #[derive(Default)]
    pub struct CoucheNature {
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub rubriques_retirees: Option<Vec<IdDeCotisation>>,
        pub rubriques_ajoutees: Option<Vec<Rubrique>>,
        pub conges_majores: Option<CongesMajores>,
        pub cotisation_prevoyance_retraite_supp: Option<CotisationSupplementaire>,
        pub cotisation_sante_patronale: Option<CotisationSupplementaire>,
        pub cpf_cdd: Option<CpfCdd>,
        /// Ce que la nature change aux codes de la reduction generale du statut.
        pub reduction_generale: Option<CodesDeLaReductionEnDsn>,
        pub cotisations_dsn: Option<Vec<CotisationDsn>>,
        /// Ce que la nature change pour un seul statut, par-dessus elle (`CoucheStatutDeLaNature`).
        pub par_statut: Option<BTreeMap<Statut, CoucheStatutDeLaNature>>,
    }
}

ligne! {
    /// LA SECTION D'UN STATUT DANS CELLE D'UNE NATURE (`par_nature.<nature>.par_statut`), posee juste apres la nature
    /// (`bareme::bareme_du_statut_dans_la_nature`) : ses rubriques modifiees, par leur `id`, et ses cotisations de la DSN,
    /// par leur cle. La nature s'ecrit pour tous ses salaries ; l'artiste y garde ses taux abattus de 30 % (arrete du
    /// 24/01/1975, art. 1 ; « Les taux reduits s'appliquent sur l'ensemble des remunerations », page Urssaf des taux
    /// reduits, `atelier/reference/sources/urssaf-taux-reduits-artistes/`). Une couche (la convention, la compagnie) la
    /// change par la meme forme (`NatureModifiee::par_statut`).
    #[derive(Default, PartialEq)]
    pub struct CoucheStatutDeLaNature {
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub cotisations_dsn: Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
    }
}

ligne! {
    /// La contribution CPF-CDD d'un CDD de droit commun (C. trav. L. 6331-6) : un composant de plus a une rubrique.
    pub struct CpfCdd {
        pub rubrique: IdDeCotisation,
        pub taux: TauxDeCotisation,
        pub cotisation_dsn: CotisationDsn,
    }
}

ligne! {
    pub struct CaisseConges {
        pub affilie: CoucheCaisse,
        pub non_affilie: CoucheCaisse,
    }
}

ligne! {
    /// LE CHOMAGE DU CDD D'USAGE HORS DES ANNEXES (`caisse_conges::cddu_hors_des_annexes`) : ce que l'assurance chomage du
    /// reglement general change au CDDU que l'annexe 8 ne range pas (`bareme::bareme_chomage_hors_des_annexes`). La ligne
    /// du chomage modifiee, les cotisations des annexes retirees, celles de l'Urssaf ajoutees, la declaration de la
    /// reduction generale dont l'Urssaf recouvre alors aussi la part chomage.
    ///
    /// Chômage du CDD d'usage hors des annexes : la section du barème qui paie au règlement général, à l'Urssaf, le
    /// CDDU d'un technicien que la liste de l'annexe 8 de sa convention ne nomme pas ; qui en relève :
    /// `caisse_conges::cddu_hors_des_annexes`.
    pub struct ChomageHorsDesAnnexes {
        pub rubriques: BTreeMap<IdDeCotisation, RubriqueModifiee>,
        pub cotisations_dsn_retirees: Vec<CodeCotisation81>,
        pub cotisations_dsn_ajoutees: Vec<CotisationDsn>,
        pub reduction_generale: CodesDeLaReductionEnDsn,
    }
}

ligne! {
    /// Ce que la caisse des Conges Spectacles change a la pile (`bareme::bareme_caisse_conges`).
    pub struct CoucheCaisse {
        pub du_corps: Option<DuCorps>,
        pub rubriques_retirees: Option<Vec<IdDeCotisation>>,
        pub cotisations_dsn_retirees: Option<Vec<CodeCotisation81>>,
        pub conges_majores: Option<CongesMajores>,
    }
}

ligne! {
    pub struct DuCorps {
        pub rubriques_bulletin: Vec<IdDeCotisation>,
        pub cotisations_dsn: Vec<CodeCotisation81>,
    }
}

crate::cle_opaque! {
    /// LA CATEGORIE DE LA DEDUCTION FORFAITAIRE SPECIFIQUE d'une profession (`20`, `25`) : le taux de l'article 5 de
    /// l'annexe IV du CGI (redaction du 31/12/2000) qu'elle porte, la cle des `taux` de l'annee du bareme. Que portent
    /// une profession du bareme, la DFS d'un contrat et sa forme ecrite.
    pub struct CategorieDfs, "catégorie de la déduction forfaitaire spécifique";
}

regles! {
    /// LA DEDUCTION FORFAITAIRE SPECIFIQUE DU BAREME : les professions, le taux de chacune et sa baisse d'annee en annee, le
    /// plafond annuel, la limite de la reduction generale, les lignes abattues, les frais et les avantages qui restent hors
    /// de l'assiette. Une forme du bareme, pas la DFS d'une paie (`engagement::calcul::DeductionForfaitaire`) :
    /// `engagement::calcul::deduction_forfaitaire` en tire celle d'un salarie (`DfsDuSalarie`).
    pub struct DfsDuBareme {
        pub categories: BTreeMap<CategorieDfs, TauxDUneCategorie>,
        pub hors_du_spectacle_vivant: BaisseHorsDuSpectacleVivant,
        pub plafond_annuel: PlafondDeLaDfs,
        /// La limite de la reduction generale, en part de celle du brut entier (`reduction::reduction_generale_sous_dfs`).
        pub limite_reduction_generale: LimiteSousDfs,
        pub rubriques_abattues: LignesAbattues,
        pub frais_hors_assiette: Vec<FraisHorsAssiette>,
        pub avantages_hors_assiette: Vec<AvantageHorsAssiette>,
    }
    designe {
        pub professions: BTreeMap<crate::fiche::ProfessionDfs, Profession>,
    }
}

ligne! {
    pub struct Profession {
        pub libelle: Libelle,
        pub categorie: CategorieDfs,
        /// Relevant du spectacle vivant, dont l'arrete regle la baisse a part.
        pub spectacle_vivant: bool,
    }
}

regles! {
    /// Le taux de l'article 5 pour une categorie, et ce que l'arrete en retire a une profession du spectacle vivant.
    pub struct TauxDUneCategorie {
        pub article_5: TauxDeLArticle5,
        /// De la plus ancienne a la plus recente : chacune vaut chaque annee, jusqu'a la suivante.
        pub baisses: Vec<BaisseEnPoints>,
        pub nulle: DeductionNulle,
    }
}

regle! {
    pub struct TauxDeLArticle5 {
        pub taux: Taux,
    }
}

regle! {
    /// Ce que le taux perd au 1er janvier de chaque annee, a compter de l'une.
    pub struct BaisseEnPoints {
        pub a_compter_de: Annee,
        pub points: Taux,
    }
}

regle! {
    /// L'annee a compter de laquelle la deduction est nulle.
    pub struct DeductionNulle {
        pub a_compter_de: Annee,
    }
}

regles! {
    pub struct BaisseHorsDuSpectacleVivant {
        pub baisse: BaisseEnPart,
        pub nulle: DeductionNulle,
    }
}

regle! {
    /// Ce que le taux perd au 1er janvier de chaque annee, en part de celui d'avant la premiere baisse.
    pub struct BaisseEnPart {
        pub a_compter_de: Annee,
        pub part: Taux,
    }
}

regle! {
    pub struct PlafondDeLaDfs {
        pub montant: Montant,
    }
}

regle! {
    pub struct LimiteSousDfs {
        pub taux: Taux,
    }
}

regle! {
    /// Les lignes dont l'assiette est abattue.
    pub struct LignesAbattues {}
    designe {
        pub rubriques: Vec<IdDeCotisation>,
    }
}

regle! {
    /// Les remboursements de frais que l'arrete laisse hors de l'assiette pour ces professions ; tout autre se reintegre.
    pub struct FraisHorsAssiette {}
    designe {
        pub professions: Vec<crate::fiche::ProfessionDfs>,
        pub rubriques: Vec<crate::catalogue::RegleDeRubrique>,
    }
}

regle! {
    /// Un avantage que l'arrete laisse hors de l'assiette pour toute profession, par le type d'autre element de revenu brut
    /// (S21.G00.54.001) que sa rubrique declare (`Rubrique::dsn_autres_bruts` ; `engagement::calcul::dfs_applicable`).
    pub struct AvantageHorsAssiette {}
    designe {
        pub avantage: crate::autre_revenu_brut::AutreElementDeRevenuBrut,
    }
}

impl TauxDUneCategorie {
    /// Le taux de l'annee `an` d'une profession du spectacle vivant : celui de l'article 5, moins la baisse de chaque annee.
    fn du_spectacle_vivant(&self, an: Annee) -> Taux {
        if an >= self.nulle.a_compter_de {
            return Taux::ZERO;
        }
        let annees = self.baisses.first().map(|b| b.a_compter_de.jusqu_a(an));
        annees.into_iter().flatten().fold(self.article_5.taux, |taux, a| match self.baisses.iter().rev().find(|b| b.a_compter_de <= a) {
            Some(b) => taux - b.points,
            None => taux,
        })
    }
}

impl BaisseHorsDuSpectacleVivant {
    /// Le taux de l'annee `an`, celui de l'article 5 etant `article_5` : la meme part de lui en moins chaque annee, arrondi a
    /// l'unite, « une fraction de 0,5 est comptée pour 1 ».
    fn taux(&self, article_5: Taux, an: Annee) -> Taux {
        if an >= self.nulle.a_compter_de {
            return Taux::ZERO;
        }
        let baisse = article_5 * self.baisse.part.en_coefficient();
        self.baisse.a_compter_de.jusqu_a(an).into_iter().fold(article_5, |taux, _| taux - baisse).loin_de_zero(0)
    }
}

impl DfsDuBareme {
    /// LE TAUX DE L'ANNEE `an` D'UNE PROFESSION `p` ; `None` : le bareme n'a pas sa categorie.
    pub fn taux_de(&self, p: &Profession, an: Annee) -> Option<Taux> {
        let categorie = self.categories.get(&p.categorie)?;
        Some(match p.spectacle_vivant {
            true => categorie.du_spectacle_vivant(an),
            false => self.hors_du_spectacle_vivant.taux(categorie.article_5.taux, an),
        })
    }

    /// LES PROFESSIONS DONT LE TAUX DE L'ANNEE `an` EST `taux` (`taux_de`), dans l'ordre du bareme.
    pub fn professions_au_taux(&self, taux: Taux, an: Annee) -> Vec<(crate::fiche::ProfessionDfs, &Profession)> {
        self.professions.iter().filter(|(_, p)| self.taux_de(p, an) == Some(taux)).map(|(k, p)| (*k, p)).collect()
    }

    /// Les remboursements de frais que l'arrete laisse hors de l'assiette pour la profession `p`.
    pub fn frais_hors_assiette_de(&self, p: crate::fiche::ProfessionDfs) -> Vec<crate::catalogue::RegleDeRubrique> {
        self.frais_hors_assiette.iter().filter(|f| f.professions.contains(&p)).flat_map(|f| f.rubriques.iter().cloned()).collect()
    }
}

regles! {
    /// LES RISQUES DE L'ARRETE DE TARIFICATION de l'annee, ceux qu'une structure du spectacle peut se voir notifier.
    pub struct RisquesAtmp {
        pub arrete: ArreteDeTarification,
        pub codes: Vec<RisqueAtmp>,
    }
    designe {
        /// Ce que dit le code d'un etablissement que la CARSAT n'a pas encore notifie (`bareme::SANS_NOTIFICATION`).
        pub sans_notification: Libelle,
    }
}

regle! {
    /// L'arrete, et l'annee qu'il tarifie : un taux collectif ne vaut que pour elle.
    pub struct ArreteDeTarification {
        pub annee: Annee,
    }
    designe {
        pub nom: Libelle,
    }
}

regle! {
    /// Un risque de l'annexe 1 de l'arrete : son code, son taux net, et s'il est collectif quel que soit l'effectif.
    pub struct RisqueAtmp {
        pub code: crate::bareme::CodeDeLArrete,
        pub taux: TauxDUneCase,
        pub collectif: crate::bareme::LettresTc,
    }
    designe {
        pub libelle: Libelle,
        pub precisions: Option<Libelle>,
    }
}

regles! {
    /// CE QUI CHANGE AVEC L'EFFECTIF, a un seuil : pose au-dela (`contexte::franchir_les_seuils`), controle sous lui
    /// (`contexte::controler_effectif`) et au-dela (`contexte::controler_l_au_dela`). Le nombre du seuil est dans les regles
    /// (`regles::SeuilNomme`), chaque taux dans la table des taux.
    pub struct SeuilEffectif {
        /// Pourquoi la valeur du bareme livre est seule due sous le seuil ; rien : la surcouche peut en ecrire une autre.
        pub sous_le_seuil: Option<crate::avis::Raison>,
    }
    designe {
        pub cle: Libelle,
        pub seuil: crate::regles::SeuilNomme,
        pub libelle: Libelle,
        /// Ce que le bareme porte une fois le seuil franchi, pose par-dessus la convention (`contexte::franchir_les_seuils`).
        pub au_dela: AuDelaDuSeuil,
        /// Chaque valeur du bareme que le seuil change, et sa valeur sous le seuil.
        pub effets: Vec<Effet>,
    }
}

ligne! {
    /// CE QUE LE BAREME PORTE AU-DELA D'UN SEUIL D'EFFECTIF : les rubriques et les cotisations que le seuil change, ecrites
    /// comme une surcouche les ecrit (par leur `id`, leur code), chacune avec le texte qui dit sa valeur. Le moteur les pose
    /// lui-meme quand l'effectif franchit le seuil (`contexte::franchir_les_seuils`) : la compagnie n'a rien a ecrire.
    pub struct AuDelaDuSeuil {
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub cotisations_dsn: Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
        pub par_statut: Option<BTreeMap<Statut, StatutModifie>>,
        #[serde(default, deserialize_with = "crate::natures::population::cles::option::deserialize")]
        pub par_nature: Option<BTreeMap<Paie, NatureModifiee>>,
        /// Le FNAL que l'employeur doit alors : la reduction generale prend son parametre.
        pub fnal: Option<reduction::AssietteDuFnal>,
    }
}

/// UNE VALEUR DU BAREME QU'UN SEUIL D'EFFECTIF CHANGE, et ce qu'elle vaut sous le seuil (`contexte::controler_effectif`) :
/// la pile la lit (`Effet::lu`) pour refuser une surcouche qui l'ecrit autrement sous le seuil.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Effet {
    /// Le taux d'une cotisation de la DSN (bloc 81), par son code.
    TauxDsn {
        section: Section,
        code81: CodeCotisation81,
        taux: TauxDeCotisation,
    },
    /// Le taux patronal d'une rubrique du bulletin (de sa modification, pour une nature).
    TauxPatronal {
        section: Section,
        rubrique: IdDeCotisation,
        taux: TauxDeCotisation,
    },
    /// La premiere part du taux patronal d'une rubrique qu'une nature ajoute (`TauxDeCotisation::parts`).
    ComposantAjoute {
        /// La section `par_nature` qui ajoute la rubrique.
        #[serde(rename = "nature", deserialize_with = "crate::natures::population::deserialize")]
        section: Paie,
        rubrique: IdDeCotisation,
        taux: TauxDeCotisation,
    },
}

/// La section du bareme ou un effet porte : le corps, la section d'un statut, celle d'une nature, celle d'un statut
/// dans une nature (`CoucheStatutDeLaNature`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Section {
    Corps,
    Statut(Statut),
    Nature(#[serde(deserialize_with = "crate::natures::population::deserialize")] Paie),
    StatutDansLaNature {
        #[serde(deserialize_with = "crate::natures::population::deserialize")]
        nature: Paie,
        statut: Statut,
    },
}

impl Effet {
    /// Ce que l'effet vaut sous le seuil.
    pub fn sous_le_seuil(&self) -> Taux {
        match self {
            Effet::TauxDsn { taux, .. } | Effet::TauxPatronal { taux, .. } | Effet::ComposantAjoute { taux, .. } => taux.taux(),
        }
    }

    /// Ce que la pile porte a sa place, `None` si elle ne le porte pas.
    pub fn lu(&self, pile: &Pile) -> Option<Taux> {
        let entier = TauxDeCotisation::taux;
        let cotisation = |l: &[CotisationDsn], code: CodeCotisation81| l.iter().find(|c| c.code81 == Some(code)).and_then(|c| c.taux.as_ref()).map(entier);
        let rubrique = |l: &[Rubrique], id: &IdDeCotisation| l.iter().find(|r| r.id == *id).and_then(|r| r.taux_pat.as_ref()).map(entier);
        match self {
            Effet::TauxDsn { section: Section::Corps, code81, .. } => cotisation(&pile.cotisations_dsn, *code81),
            Effet::TauxDsn { section: Section::Statut(s), code81, .. } => cotisation(pile.par_statut.get(s)?.cotisations_dsn.as_deref()?, *code81),
            Effet::TauxDsn { section: Section::Nature(n), code81, .. } => cotisation(pile.par_nature.get(n)?.cotisations_dsn.as_deref()?, *code81),
            Effet::TauxDsn { section: Section::StatutDansLaNature { nature, statut }, code81, .. } => {
                let sous = pile.par_nature.get(nature)?.par_statut.as_ref()?.get(statut)?;
                sous.cotisations_dsn.as_ref()?.iter().find(|(cle, _)| cle.code == *code81).and_then(|(_, m)| m.taux.as_ref()).map(entier)
            }
            Effet::TauxPatronal { section: Section::Corps, rubrique: id, .. } => rubrique(&pile.rubriques_bulletin, id),
            Effet::TauxPatronal { section: Section::Statut(s), rubrique: id, .. } => rubrique(pile.par_statut.get(s)?.rubriques_bulletin.as_deref()?, id),
            Effet::TauxPatronal { section: Section::Nature(n), rubrique: id, .. } => pile.par_nature.get(n)?.rubriques.as_ref()?.get(id)?.taux_pat.as_ref().map(entier),
            Effet::TauxPatronal { section: Section::StatutDansLaNature { nature, statut }, rubrique: id, .. } => {
                pile.par_nature.get(nature)?.par_statut.as_ref()?.get(statut)?.rubriques.as_ref()?.get(id)?.taux_pat.as_ref().map(entier)
            }
            Effet::ComposantAjoute { section, rubrique: id, .. } => {
                pile.par_nature.get(section)?.rubriques_ajoutees.as_ref()?.iter().find(|r| r.id == *id)?.taux_pat.as_ref()?.parts().next()
            }
        }
    }
}

/// Ce que le seuil change se nomme par sa place ; sa valeur, par le nom de son taux.
impl Designation for Effet {}

impl std::fmt::Display for Effet {
    /// La valeur, nommee par sa place dans le bareme (`par_nature.permanent.cotisations_dsn[128].taux`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let devant = |s: &Section| match s {
            Section::Corps => String::new(),
            Section::Statut(x) => format!("par_statut.{}.", x),
            Section::Nature(x) => format!("par_nature.{}.", x.population()),
            Section::StatutDansLaNature { nature, statut } => format!("par_nature.{}.par_statut.{}.", nature.population(), statut),
        };
        match self {
            Effet::TauxDsn { section: s @ Section::StatutDansLaNature { .. }, code81, .. } => write!(f, "{}cotisations_dsn.{}.taux", devant(s), code81),
            Effet::TauxDsn { section, code81, .. } => write!(f, "{}cotisations_dsn[{}].taux", devant(section), code81),
            Effet::TauxPatronal { section: s @ (Section::Nature(_) | Section::StatutDansLaNature { .. }), rubrique, .. } => {
                write!(f, "{}rubriques.{}.taux_pat", devant(s), rubrique)
            }
            Effet::TauxPatronal { section, rubrique, .. } => write!(f, "{}rubriques_bulletin[{}].taux_pat", devant(section), rubrique),
            Effet::ComposantAjoute { section, rubrique, .. } => {
                write!(f, "par_nature.{}.rubriques_ajoutees[{}].composants[0]", section.population(), rubrique)
            }
        }
    }
}

ligne! {
    /// Le regime local d'Alsace-Moselle d'un statut : son taux salarial et son code au nominatif. Ses CTP du bordereau
    /// (313 pour l'artiste intermittent, 381 pour les autres) sont dans la table des CTP (`organismes-base.json`).
    pub struct RegimeLocal {
        pub taux_sal: TauxDeCotisation,
        pub code81: CodeCotisation81,
    }
}

regle! {
    /// LE FORFAIT SOCIAL SUR LES CONTRIBUTIONS PATRONALES DE PREVOYANCE (CSS L. 137-15 et L. 137-16 ; BOSS, protection
    /// sociale complementaire, § 50) : son taux, et le seuil d'effectif sous lequel il n'est pas du (BOSS, assiette
    /// generale, § 480), que l'effectif de la compagnie departage (`contexte::EffectifsParAnnee::atteint`). Sa base au
    /// nominatif (`bloc78`) et sa cotisation (`code81`) ; son CTP du bordereau (479) est dans la table des CTP
    /// (`organismes-base.json`). Le CTP sous lequel se regularise un forfait social trop declare (`ctp_regularisation`,
    /// sous son qualifiant) : son montant de cotisation, sans signe (`dsn::lignes_regularisees`).
    ///
    /// Ce que le barème dit du forfait social sur les contributions de l'employeur aux garanties de prévoyance et de
    /// santé : son taux, le seuil d'effectif sous lequel il n'est pas dû (CSS L. 137-15 ; BOSS, protection sociale
    /// complémentaire, § 50 ; assiette générale, § 480), sa base 05 et sa cotisation 071, le CTP de sa régularisation
    /// (478) ; la pile de tout contrat en porte la cotisation (`bareme::bareme_forfait_social`), l'empilement dit si la
    /// compagnie le doit (`Pile::forfait_social_est_du`, `contexte`), la paie en porte alors la ligne et l'assiette
    /// (`Assiette::ForfaitSocial`) quand son salarié va à la CSG, et la DSN le déclare si et seulement si la paie porte
    /// l'assiette.
    pub struct ForfaitSocial {
        pub taux_pat: Taux,
        pub bloc78: BaseAssujettie,
        pub code81: CodeCotisation81,
        pub ctp_regularisation: crate::organismes::CodeCtp,
        pub qualifiant_regularisation: crate::organismes::QualifiantDAssiette,
    }
}

regle! {
    /// LA CONTRIBUTION DE L'EMPLOYEUR SUR L'INDEMNITE D'UNE RUPTURE CONVENTIONNELLE OU D'UNE MISE A LA RETRAITE (CSS L137-12,
    /// `atelier/reference/sources/code-de-la-securite-sociale/xml/L137-12.xml`) : `taux_pat` de la part de l'indemnite
    /// exclue des cotisations, pour les fins de contrat `motifs` ; sa base et sa cotisation au nominatif.
    pub struct ContributionDeRupture {
        pub taux_pat: Taux,
        pub motifs: Vec<crate::natures::MotifDeRupture>,
        pub bloc78: BaseAssujettie,
        pub code81: CodeCotisation81,
    }
}

regle! {
    /// LA LIMITE D'EXCLUSION DE L'ASSIETTE DES CONTRIBUTIONS DE L'EMPLOYEUR AU FINANCEMENT DE LA PREVOYANCE COMPLEMENTAIRE
    /// (CSS D. 242-1 ; BOSS, protection sociale complementaire, § 170-180) : par an, `du_plafond` du plafond annuel de la
    /// securite sociale, plus `de_la_remuneration` de la remuneration soumise a cotisations de securite sociale, au plus
    /// `au_plus_du_plafond` du plafond annuel. Ce qui la depasse entre dans l'assiette des cotisations et sort de celle du
    /// forfait social (§ 110) : `plafond::prevoyance_a_reintegrer`.
    ///
    /// La limite d'exclusion de l'assiette des contributions de l'employeur à la prévoyance et à la santé : CSS D.
    /// 242-1 ; BOSS, protection sociale complémentaire, § 170-180 : une part du plafond annuel, une part de la
    /// rémunération soumise, au plus une part du plafond), que le barème date ; ce qu'une paie validée y compte (ses
    /// contributions aux garanties collectives, au centime, `calcul::contributions_aux_garanties`, la seule définition,
    /// que la CSG et le forfait social lisent aussi ; la rémunération soumise sans l'excédent ; ce qu'elle a
    /// réintégré), écrit dans son apport à l'année quand elle se valide (`ApportALAnnee::prevoyance`) ; ce que les
    /// paies d'avant de l'année comptent, chacune son apport ou, pour un apport écrit avant qu'il le porte, sa page lue
    /// une fois, ou le refus qui la nomme (lu par `conges::prevoyance_des_mois_anterieurs`) ; ce qu'une paie a écrit,
    /// tel que la limite le lit (les lignes de chacune de ses parts, sa rémunération, ce qu'elle a réintégré : de quoi
    /// se compte son apport, une paie d'un contrat précédent du mois, une page d'avant) ; ce qu'une paie réintègre dans
    /// l'assiette des cotisations (`plafond::prevoyance_a_reintegrer`, écrit sur la paie :
    /// `Contenu::prevoyance_reintegree`.
    pub struct LimiteDeLaPrevoyance {
        pub du_plafond: Taux,
        pub de_la_remuneration: Taux,
        pub au_plus_du_plafond: Taux,
    }
}

/// LA COMPAGNIE DOIT-ELLE LE FORFAIT SOCIAL SUR LES CONTRIBUTIONS PATRONALES DE PREVOYANCE CETTE ANNEE ? Son effectif
/// atteint le seuil du bareme (CSS L. 137-15, l'exception des employeurs de moins de onze salaries ; BOSS, assiette
/// generale, § 480). Seul l'empilement le pose (`contexte::EpoquesDuBareme::empiler`, `de_l_effectif`, visible du seul
/// crate) ; une pile qui n'y est pas passee n'a rien pose, et sa lecture (`Pile::forfait_social_est_du`) remonte un
/// defaut du logiciel plutot que de dire « non du ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ForfaitSocialDu(Option<bool>);

impl ForfaitSocialDu {
    /// Ce que l'effectif de la compagnie dit : `du`, il atteint le seuil.
    pub(crate) fn de_l_effectif(du: bool) -> ForfaitSocialDu {
        ForfaitSocialDu(Some(du))
    }
}

impl Pile {
    /// LA COMPAGNIE DOIT-ELLE LE FORFAIT SOCIAL CETTE ANNEE ? Ce que l'empilement a pose (`ForfaitSocialDu`). Une pile qui n'est pas passee par l'empilement : un defaut du
    /// logiciel, qui remonte.
    pub fn forfait_social_est_du(&self) -> socle::echec::R<bool> {
        match self.forfait_social_du.0 {
            Some(du) => Ok(du),
            None => Err(socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                format!(
                    socle::du_logiciel!("Barème {} : la pile n'a pas été empilée sur l'effectif de la compagnie."),
                    self.annee
                ),
            )),
        }
    }
}

regles! {
    /// LES SALARIES DOMICILIES HORS DE FRANCE (`fiche::DomicileFiscal::HorsDeFrance`) : la cotisation maladie a leur
    /// charge, a la place de la CSG et de la CRDS (`bareme::bareme_non_resident`), et la retenue a la source, a la place
    /// du prelevement (`pas::retenue_du_mois`). Ses CTP du bordereau (206, 286) sont dans la table des CTP
    /// (`organismes-base.json`).
    pub struct NonResidents {
        /// L'abattement du net imposable, base de la retenue sur les salaires, dont les tranches se revisent chaque annee
        /// (`Pile::tranches_de_la_retenue`).
        pub abattement_des_salaires: TauxDit,
        pub retenue_des_artistes: RetenueDesArtistes,
        /// La base de la retenue d'un artiste est son brut moins ses cotisations sociales.
        pub cotisations_deduites: Fondement,
        pub sans_retenue: SansRetenue,
    }
    designe {
        /// Le taux de la cotisation maladie a leur charge, par statut.
        pub maladie: BTreeMap<Statut, TauxDeCotisation>,
    }
}

regle! {
    /// LA RETENUE SUR LES SALAIRES D'UN ARTISTE NON-RESIDENT : un taux, sur son brut moins ses cotisations sociales, abattu
    /// de `abattement`.
    pub struct RetenueDesArtistes {
        pub abattement: Taux,
        pub taux: Taux,
    }
}

regle! {
    /// La retenue qui ne se fait pas : celle d'un meme salarie, dans le mois, de ce cote-la.
    pub struct SansRetenue {
        pub par_mois: Borne<Montant>,
    }
}

regles! {
    /// LES TRANCHES MENSUELLES DE LA RETENUE SUR LES SALAIRES D'UN NON-RESIDENT, revisees chaque annee : elles ne valent que
    /// pour l'annee de leur tarif (`Pile::tranches_du_non_resident`).
    pub struct TranchesDeLaRetenue {
        pub tarif: TarifDeLaRetenue,
        pub tranches: Vec<TrancheDeLaRetenue>,
    }
}

regle! {
    /// L'annee du tarif de la retenue, et la loi qui le fixe.
    pub struct TarifDeLaRetenue {
        pub annee: Annee,
    }
}

regle! {
    /// UNE TRANCHE DE LA RETENUE : son taux, jusqu'a sa limite mensuelle ; la derniere n'en a pas.
    pub struct TrancheDeLaRetenue {
        pub jusqu_a: Option<Montant>,
        pub taux: Taux,
    }
}

impl Pile {
    /// Les tranches de la retenue de l'annee de cette pile ; `None` : son tarif n'est pas encore publie.
    pub fn tranches_du_non_resident(&self) -> Option<&TranchesDeLaRetenue> {
        self.tranches_de_la_retenue.as_ref().filter(|t| t.tarif.annee == self.annee)
    }
}

crate::cle_opaque! {
    /// L'ORGANISATION PATRONALE : la cle d'une couche du bareme (`par_organisation_patronale`, son sigle), la case de la
    /// fiche Employeur qui la nomme, et un signataire d'un accord de salaires (`minima::Convention::signataires`, ecrit
    /// par sa cle, compare a la cle que la porte reconnait). Une
    /// saisie se range en sigle (`FormeDeCase::RANGER`), se reconnait par son sigle ou un alias de sa couche dans le
    /// bareme du jour (`Pile::organisation`, la seule porte) et s'ecrit par sa cle ; une fiche ecrite avant sous un alias
    /// se reconnait de meme, a chaque lecture.
    ///
    /// Organisation patronale : la clé d'une couche du barème par organisation (`par_organisation_patronale`, son
    /// sigle), la case de la fiche Employeur, et un signataire d'un accord de salaires
    /// (`minima::Convention::signataires`, écrit par sa clé du barème ; le nom que l'accord lui donne reste dans sa
    /// source). Lue à l'entrée par sigle ou alias : une saisie se range en sigle, se reconnaît (`enregistrer-fiche` et
    /// `fiche`, une seule fonction, `SorteDeFiche::reconnaitre`) dans le socle livré en vigueur au jour de l'écran
    /// (`Contexte::socle_au`, lu sans convention, surcouche ni taux AT/MP), par `Pile::organisation`, la seule porte,
    /// et s'écrit par sa clé ; une organisation qu'il ne couvre pas est la faute de sa case ; une case du barème sans
    /// valeur ce jour-là (`SansValeur`) refuse le calcul qui la lit ; tout autre refus remonte entier. Une fiche écrite
    /// avant sous un alias se reconnaît de même à chaque lecture : le socle se lit avec la clé reconnue
    /// (`forme_bareme::lire_le_socle`), les minima la demandent à `Contexte::organisation_reconnue`, et un signataire
    /// se compare à elle (`minima::signataire`). Les cases du métier qu'une fiche montre
    /// (`engagement::minima::cases_du_metier`) ne demandent aucun barème : elles lisent la clé que la fiche écrit.
    pub struct OrganisationPatronale, "organisation patronale";
}

impl OrganisationPatronale {
    /// LE NOM `nom` DESIGNE-T-IL CETTE ORGANISATION : son sigle, ou l'un des `alias` (ceux de sa couche), sans egard aux
    /// accents, a la casse ni aux blancs (`socle::texte::sigle`). La seule comparaison d'un nom a une organisation, que
    /// seule la porte lit (`Pile::organisation`).
    fn designee_par(&self, alias: Option<&Vec<Libelle>>, nom: &OrganisationPatronale) -> bool {
        let cle = socle::texte::sigle(nom.as_str());
        !cle.is_empty() && (cle == socle::texte::sigle(self.as_str()) || alias.into_iter().flatten().any(|a| cle == socle::texte::sigle(a.as_str())))
    }
}

/// Une organisation saisie se range en sigle : « Scène Ensemble » se lit « SCENE ENSEMBLE ».
impl crate::fiche::FormeDeCase for OrganisationPatronale {
    const SORTE: crate::fiche::SorteDeCase = crate::fiche::SorteDeCase::Texte;
    const RANGER: Option<fn(&str) -> String> = Some(socle::texte::sigle);
}

impl Pile {
    /// L'ORGANISATION `o` DANS CE BAREME : sa cle et sa couche, reconnues par son sigle ou un alias de la couche
    /// (`OrganisationPatronale::designee_par`) ; `None` : le bareme ne la couvre pas.
    pub fn organisation(&self, o: &OrganisationPatronale) -> Option<(&OrganisationPatronale, &Organisation)> {
        self.par_organisation_patronale.iter().find(|(k, c)| k.designee_par(c.alias.as_ref(), o))
    }
}

regles! {
    /// La couche d'une organisation patronale : la retraite T1 de ses adherents (`bareme::bareme_retraite_t1`).
    pub struct Organisation {
        pub retraite_t1: Option<RetraiteT1DesAdherents>,
        pub adhesion_avant: Option<AdhesionAvant>,
    }
    designe {
        pub libelle: Libelle,
        pub alias: Option<Vec<Libelle>>,
    }
}

regle! {
    /// LE TAUX DE LA RETRAITE T1 DES ADHERENTS d'une organisation, par colonne du tableau d'Audiens : chacun a son nom dans la
    /// table des taux, avec l'accord qui le fixe, et la ligne de l'organisation le dit aussi. Une colonne vide : le taux de
    /// droit commun.
    pub struct RetraiteT1DesAdherents {
        pub permanent: Option<TauxDeCotisation>,
        pub technicien: Option<TauxDeCotisation>,
        pub artiste: Option<TauxDeCotisation>,
    }
}

regle! {
    /// Ce taux ne vaut que pour qui a adhere avant ce jour.
    pub struct AdhesionAvant {
        pub avant: Jour,
    }
}

regles! {
    /// LA REPARTITION DE LA RETRAITE T1 entre l'employeur et le salarie, par convention.
    pub struct RetraiteT1Repartition {
        /// Le taux de tous, hors de l'accord d'une organisation patronale.
        pub droit_commun: TauxDit,
        pub avant_1999: RepartitionDAvant1999,
        pub par_idcc: BTreeMap<crate::fiche::Idcc, RepartitionDeBranche>,
    }
    designe {
        pub ceg: Cet,
    }
}

regle! {
    /// La repartition de la compagnie dont le premier salarie est entre avant le 1er janvier de cette annee.
    pub struct RepartitionDAvant1999 {
        pub repartition: crate::bareme::RepartitionDeLaTrancheUne,
        pub premier_salarie_avant: Annee,
    }
}

regle! {
    /// La ligne d'une branche dans le tableau d'Audiens.
    pub struct RepartitionDeBranche {
        pub repartition: crate::bareme::RepartitionParColonne,
    }
}

/// LE JOUR A PARTIR DUQUEL LE LOGICIEL A RELEVE UNE CONVENTION, quand c'est apres le debut du bareme. Aucun texte ne le dit :
/// comme `Debut`, c'est la limite de nos donnees, et avant elle la convention n'a pas de couche (`contexte::RienDeLivre`).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct ReleveeDepuis(socle::date::Jour);

impl Designation for ReleveeDepuis {}

ligne! {
    /// La couche d'une convention collective (`par_convention`) : son bareme, fondu dans le socle pour la compagnie qui
    /// la nomme, et ce qu'elle fait payer hors du bulletin.
    pub struct Convention {
        pub libelle: Libelle,
        pub relevee_depuis: Option<ReleveeDepuis>,
        pub bareme: Option<CoucheConvention>,
    }
    regles {
        pub hors_bulletin: Option<HorsBulletin>,
    }
}

ligne! {
    /// LA COUCHE D'UNE CONVENTION, fondue dans le socle pour la compagnie qui la nomme (`contexte::fondre_la_convention`) :
    /// ce qu'elle ajoute (ses tarifs, ses contributions, son champ) et ce qu'elle change aux rubriques du socle.
    pub struct CoucheConvention {
        pub contributions_conventionnelles: Option<Vec<Contribution>>,
        /// Ce qu'elle change aux rubriques du corps, par leur `id`.
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        #[serde(default, deserialize_with = "crate::natures::population::cles::option::deserialize")]
        pub par_nature: Option<BTreeMap<Paie, NatureModifiee>>,
        #[serde(default, deserialize_with = "datee::facultative")]
        pub par_categorie: Option<BTreeMap<CategorieDuBareme, CategorieModifiee>>,
    }
    regles {
        pub tarifs_conventionnels: Option<Tarifs>,
        pub contributions_dsn: Option<Vec<ContributionDsn>>,
        pub secteurs: Option<Secteurs>,
    }
}

ligne! {
    /// Ce qu'une couche (la convention, la compagnie) change a la section d'une nature : ses rubriques modifiees et
    /// ajoutees, par leur `id`, ses cotisations de la DSN, par leur code (`code81` ou `code81:affectation`), et ce qu'elle
    /// change a la section d'un de ses statuts, par-dessus ce que le socle y ecrit (`contexte::modifier_la_nature`) :
    /// une compagnie de cinquante salaries et plus y ecrit le FNAL de son artiste en CDI (`seuils_effectif`).
    #[derive(PartialEq)]
    pub struct NatureModifiee {
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub rubriques_ajoutees: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub cotisations_dsn: Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
        pub par_statut: Option<BTreeMap<Statut, CoucheStatutDeLaNature>>,
    }
}

ligne! {
    /// Ce que la convention change a la section d'une categorie : ses rubriques modifiees, et la section entiere d'un
    /// de ses statuts.
    pub struct CategorieModifiee {
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub par_statut: Option<BTreeMap<Statut, CoucheCategorie>>,
    }
}

ligne! {
    /// Ce que la compagnie change a la section d'un statut : ses rubriques et ses cotisations.
    #[derive(PartialEq)]
    pub struct StatutModifie {
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub cotisations_dsn: Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
        #[serde(default, rename = "reduction_generale", deserialize_with = "socle::forme::non_lue")]
        _reduction_generale: socle::forme::NonLue,
    }
}

/// LA SURCOUCHE DE LA COMPAGNIE (`config/baremes/<an>.json`) : son versement mobilite, et les rubriques et les
/// cotisations qu'elle change, par leur `id` ou leur
/// code (`code81` ou `code81:affectation`). Elle se pose sur le bareme livre en vigueur au jour lu ; `socle`, l'annee
/// d'un socle qu'elle reprenait quand le bareme se rangeait par annee, se lit et ne dit rien. Le moteur la lit, il ne
/// l'ecrit pas ; le taux AT/MP est dans la fiche Employeur (`fiche::ChampsEntreprise::taux_atmp`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Surcouche {
    pub annee: Annee,
    #[serde(default, deserialize_with = "socle::forme::non_lue")]
    pub socle: socle::forme::NonLue,
    pub quoi: Option<String>,
    pub versement_mobilite: Option<VersementMobiliteEcrit>,
    pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
    pub cotisations_dsn: Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
    pub par_statut: Option<BTreeMap<Statut, StatutModifie>>,
    #[serde(default, deserialize_with = "crate::natures::population::cles::option::deserialize")]
    pub par_nature: Option<BTreeMap<Paie, NatureModifiee>>,
    pub source: Option<Fondement>,
    pub note: Option<String>,
}

ligne! {
    /// Une contribution conventionnelle, rubrique du bulletin que la convention ajoute ou remplace
    /// (`bareme::bareme_convention`) : une part qu'elle dit remplace celle de la rubrique, une part qu'elle ne dit pas
    /// (absente ou nulle) ne change pas ; `efface` retire une part.
    pub struct Contribution {
        pub id: IdDeCotisation,
        pub famille: Option<FamilleDeCotisation>,
        pub libelle: Option<Libelle>,
        pub base: Option<BaseParPopulation>,
        pub taux_pat: Option<TauxDeCotisation>,
        pub taux_sal: Option<TauxDeCotisation>,
        pub efface: Option<Vec<Part>>,
        pub masquer_base_et_taux: Option<bool>,
        pub par_representation: Option<ParRepresentation>,
        pub apres: Option<IdDeCotisation>,
    }
    regles {
        /// Le composant de la base 31 de la ligne (`Rubrique::composant_79`), quand une contribution de branche la declare.
        pub composant_79: Option<Composant79>,
    }
}

impl Designation for Part {}

/// Une base, la meme pour tous ou selon la population (intermittent, permanent).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum BaseParPopulation {
    Une(Assiette),
    Par { intermittent: Assiette, permanent: Assiette },
}

impl Designation for BaseParPopulation {}

ligne! {
    /// LE TAUX D'UNE CONTRIBUTION SELON LA REPRESENTATION DU PERSONNEL (`fiche::RepresentationPersonnel`) ; rien : la compagnie
    /// ne doit pas la contribution.
    pub struct ParRepresentation {
        pub aucune: Option<TauxParPopulation>,
        pub csec: Option<TauxParPopulation>,
        pub cse_adherent_fnas: Option<TauxParPopulation>,
        pub cse: Option<TauxParPopulation>,
    }
}

impl ParRepresentation {
    /// Celui de cette representation.
    pub fn de(&self, r: crate::fiche::RepresentationPersonnel) -> Option<&TauxParPopulation> {
        use crate::fiche::RepresentationPersonnel as Rep;
        match r {
            Rep::Aucune => &self.aucune,
            Rep::Csec => &self.csec,
            Rep::CseAdherentFnas => &self.cse_adherent_fnas,
            Rep::Cse => &self.cse,
        }
        .as_ref()
    }

    /// Tous ceux qu'il ecrit.
    pub fn tous(&self) -> impl Iterator<Item = &TauxParPopulation> {
        [&self.aucune, &self.csec, &self.cse_adherent_fnas, &self.cse].into_iter().flatten()
    }
}

ligne! {
    /// Un taux selon la population.
    pub struct TauxParPopulation {
        pub intermittent: TauxDeCotisation,
        pub permanent: TauxDeCotisation,
    }
}

crate::source::regle! {
    /// UN TARIF QU'UNE CONVENTION FIXE, dit par son texte.
    pub struct TarifDit {
        pub montant: MontantDUneCase,
    }
}

crate::source::regles! {
    /// Les tarifs que la convention fixe a une rubrique, a la date (aucun : elle n'en fixe pas, ou pas encore) : ceux des indemnites de deplacement
    /// (le repas, la nuitee, le petit dejeuner seul) et de ses primes et indemnites d'un montant fixe (le panier,
    /// l'equipement, le feu habille, la participation au jeu, la prime de feux), chacun sous le code de sa rubrique ;
    /// leur seule place, que l'aide, l'avertissement et le calcul lisent (`engagement::tarif_et_passages`, par
    /// `TarifDeLaConvention`). La prime de feux n'est pas un tarif qu'une ligne prend : c'est le minimum que le releve
    /// du choeur reprend (`minima::TarifRepris`), dans les tarifs du jour (`engagement::minima::tarifs_repris`,
    /// `minima::Convention::montant_du`).
    pub struct Tarifs {
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub repas: Option<TarifDit>,
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub nuitee: Option<TarifDit>,
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub petit_dejeuner: Option<TarifDit>,
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub restauration: Option<TarifDit>,
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub indemnite_equipement: Option<TarifDit>,
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub feu_habille: Option<TarifDit>,
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub feu_participation_jeu: Option<TarifDit>,
        #[serde(default, deserialize_with = "datee::regle_facultative")]
        pub prime_feux: Option<TarifDit>,
    }
}

socle::noms_fermes! {
    /// UN TARIF QUE LA CONVENTION FIXE (`Tarifs`), par le nom de son champ : ce que la rubrique d'une ligne prend quand
    /// son taux est vide (`engagement::AU_TARIF`), ou ce qu'un minimum releve reprend (`minima::TarifRepris`).
    TarifDeLaConvention, "Tarif de la convention" {
        Repas = "repas",
        Nuitee = "nuitee",
        PetitDejeuner = "petit_dejeuner",
        Restauration = "restauration",
        IndemniteEquipement = "indemnite_equipement",
        FeuHabille = "feu_habille",
        FeuParticipationJeu = "feu_participation_jeu",
        PrimeFeux = "prime_feux",
    }
}

impl Tarifs {
    /// Le tarif `t`, tel que le bareme le date : la seule lecture d'un champ par son nom.
    pub fn du(&self, t: TarifDeLaConvention) -> Option<&TarifDit> {
        match t {
            TarifDeLaConvention::Repas => &self.repas,
            TarifDeLaConvention::Nuitee => &self.nuitee,
            TarifDeLaConvention::PetitDejeuner => &self.petit_dejeuner,
            TarifDeLaConvention::Restauration => &self.restauration,
            TarifDeLaConvention::IndemniteEquipement => &self.indemnite_equipement,
            TarifDeLaConvention::FeuHabille => &self.feu_habille,
            TarifDeLaConvention::FeuParticipationJeu => &self.feu_participation_jeu,
            TarifDeLaConvention::PrimeFeux => &self.prime_feux,
        }
        .as_ref()
    }
}

crate::cle_opaque! {
    /// UNE CONTRIBUTION CONVENTIONNELLE DE BRANCHE declaree sous une adhesion Audiens (FNAS, FCAP, PARITARISME, CCHSCT,
    /// APPAV) : son nom, garde tel que le bareme l'ecrit (`contributions_dsn`). Que portent une contribution DSN du
    /// bareme, une adhesion saisie et un contrat attendu ; deux noms sont la meme contribution sans egard a la casse
    /// (`est`), et une adhesion la tient aussi par son libelle (`est_le_libelle`).
    pub struct ContributionDeBranche, "contribution de branche";
}

impl ContributionDeBranche {
    /// La meme contribution, sans egard a la casse.
    pub fn est(&self, autre: &ContributionDeBranche) -> bool {
        self.est_le_libelle(autre.as_str())
    }

    /// Le libelle `libelle` (S21.G00.15.001), sans ses blancs de bord et sans egard a la casse, est-il son nom ?
    pub fn est_le_libelle(&self, libelle: &str) -> bool {
        self.as_str().to_uppercase() == libelle.trim().to_uppercase()
    }
}

crate::cle_opaque! {
    /// LE NIVEAU DE GARANTIE SANTE d'un permanent (`1`, `2`, `3`) : la cle des niveaux du releve sante du bareme, des
    /// options d'un contrat d'organisme (S21.G00.70.004 par niveau), et la case `sante_svp.niveau` de sa fiche.
    pub struct NiveauDeGarantie, "niveau de garantie santé";
}

crate::source::regle! {
    /// Une contribution de branche que la DSN declare (bloc 82), la somme de lignes du bulletin, depuis son premier mois en DSN.
    pub struct ContributionDsn {
        pub en_dsn_depuis: socle::mois::Mois,
    }
    designe {
        pub contribution: ContributionDeBranche,
        pub lignes: Vec<IdDeCotisation>,
    }
}

crate::source::regles! {
    /// Le champ de la convention, quand il depend du secteur de la compagnie (`contexte::controler_secteur`).
    pub struct Secteurs {
        /// Pourquoi un autre secteur ne se calcule pas.
        pub refus: crate::avis::Raison,
    }
    designe {
        pub champ: ChampDuSecteur,
        pub libelle: Libelle,
        pub portes: Vec<crate::fiche::Secteur2121>,
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChampDuSecteur {
    #[serde(rename = "secteur_2121")]
    Secteur2121,
}

impl Designation for ChampDuSecteur {}

impl ChampDuSecteur {
    /// Ce que la fiche y dit.
    pub fn dit(self, fiche: &crate::fiche::ChampsEntreprise) -> Option<crate::fiche::Secteur2121> {
        match self {
            ChampDuSecteur::Secteur2121 => fiche.secteur_2121,
        }
    }
}

crate::source::regles! {
    /// Ce que la convention fait payer hors du bulletin (les etats annuels).
    pub struct HorsBulletin {
        pub financement_paritarisme: Option<Paritarisme>,
        /// Ce que la compagnie doit savoir devant l'appel de l'organisme.
        pub avertissement_paritarisme: Option<crate::avis::Raison>,
        pub cpnef_dialogue_social: Option<DialogueSocial>,
    }
    designe {
        /// La formation de ses permanents, telle que l'Afdas la compte (`Pile::formation_des_permanents`).
        pub formation: Option<ChampDeLaFormation>,
    }
}

/// Un champ dont l'Afdas publie les taux conventionnels (`FormationDesPermanents`).
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChampDeLaFormation {
    AudiovisuelEtCinema,
    EspacesDeLoisirs,
}

impl Designation for ChampDeLaFormation {}

crate::source::regles! {
    /// LA CONTRIBUTION CONVENTIONNELLE DE FORMATION DES PERMANENTS, par champ : le taux de chaque tranche d'effectif.
    pub struct FormationDesPermanents {
        pub audiovisuel_et_cinema: Vec<TauxDeFormation>,
        pub espaces_de_loisirs: Vec<TauxDeFormation>,
    }
}

impl FormationDesPermanents {
    pub fn de(&self, champ: ChampDeLaFormation) -> &[TauxDeFormation] {
        match champ {
            ChampDeLaFormation::AudiovisuelEtCinema => &self.audiovisuel_et_cinema,
            ChampDeLaFormation::EspacesDeLoisirs => &self.espaces_de_loisirs,
        }
    }
}

crate::source::regle! {
    /// Le taux d'une tranche d'effectif ; rien : le texte n'y met pas de contribution.
    pub struct TauxDeFormation {
        pub effectif: Palier<socle::grandeurs::Effectif>,
        pub taux: Option<TauxDUneCase>,
    }
}

crate::source::regle! {
    /// Une contribution annuelle au dialogue social : son taux sur la masse, et ce qu'elle vaut au moins et au plus.
    pub struct DialogueSocial {
        pub taux: Taux,
        pub plancher: Montant,
        pub plafond: Montant,
    }
}

crate::source::regle! {
    /// Une contribution annuelle au financement du paritarisme.
    pub struct Paritarisme {
        pub taux: Taux,
        pub plancher: Option<Montant>,
    }
    designe {
        /// A qui elle se paie, et quand.
        pub collecteur: Option<Libelle>,
    }
}

/// La phrase du refus d'un socle livre que le moteur ne sait pas lire, la cle a part.
const SOCLE_ILLISIBLE: &str = socle::du_logiciel!("Le barème porte une clé ou une valeur que le moteur ne sait pas lire.");

/// LE BAREME LIVRE, range dans le programme : chaque case et la suite de ses valeurs datees (`datee::suite`).
const BAREME_LIVRE: &str = include_str!("../../../../logiciel/donnees/bareme.json");

/// LES EPOQUES DU BAREME LIVRE DEJA LUES par ce processus (`lire_le_socle`) : l'organisation de la lecture, puis les
/// bornes de l'epoque (son premier jour, le jour ou elle finit, dans l'annee) et sa lecture.
type EpoqueLue = (Option<OrganisationPatronale>, socle::date::Jour, socle::date::Jour, std::sync::Arc<SocleLu>);
static EPOQUES_LUES: std::sync::Mutex<Vec<EpoqueLue>> = std::sync::Mutex::new(Vec::new());

/// LE BAREME LIVRE LU A `jour`, la seule lecture du bareme livre : il est range dans le programme et ne change pas,
/// donc chaque epoque (entre deux jours ou une de ses valeurs commence, `SocleLu::vues`, dans une annee) ne se decode
/// qu'une fois par processus (`decoder_le_socle`) ; un autre jour de la meme epoque la relit telle quelle. Une lecture qui
/// refuse ne se garde pas.
pub(crate) fn lire_le_socle(jour: &socle::date::Jour, organisation: Option<&OrganisationPatronale>) -> socle::echec::R<Result<SocleLu, crate::contexte::SansValeur>> {
    let gardees = || match EPOQUES_LUES.lock() {
        Ok(g) => g,
        Err(empoisonnee) => empoisonnee.into_inner(),
    };
    if let Some((.., lu)) = gardees().iter().find(|(o, debut, fin, _)| o.as_ref() == organisation && debut <= jour && jour < fin) {
        return Ok(Ok((**lu).clone()));
    }
    let lu = match decoder_le_socle(jour, organisation)? {
        Ok(lu) => lu,
        Err(sans_valeur) => return Ok(Err(sans_valeur)),
    };
    let annee = jour.annee();
    let debut = lu.vues.iter().copied().filter(|v| v <= jour).fold(annee.premier_jour(), |debut, v| debut.max(v));
    let fin_de_l_annee = annee.suivante()?.premier_jour();
    let fin = lu.vues.iter().copied().filter(|v| v > jour).fold(fin_de_l_annee, |fin, v| fin.min(v));
    gardees().push((organisation.cloned(), debut, fin, std::sync::Arc::new(lu.clone())));
    Ok(Ok(lu))
}

/// LE DECODAGE DU BAREME LIVRE A `jour` (`lire_le_socle`, une fois par epoque), UNE EPOQUE DU BAREME (`contexte::EpoquesDuBareme`), pour la compagnie adherente de
/// l'organisation patronale `organisation` telle que le socle la reconnait (`Pile::organisation`, la seule porte : sa
/// cle, celle que nomment les signataires d'un accord, `minima::signataire`). Chaque
/// case y vaut sa valeur de ce jour-la (`datee::suite`, `datee::facultative`), et chaque valeur datee en elle aussi
/// (`datee::valeur`). `Ok(Err)` : une case exigee n'a encore aucune valeur ce jour-la (`contexte::SansValeur`) ; toute
/// autre faute de lecture remonte telle quelle.
fn decoder_le_socle(jour: &socle::date::Jour, organisation: Option<&OrganisationPatronale>) -> socle::echec::R<Result<SocleLu, crate::contexte::SansValeur>> {
    socle::compteurs::compter(socle::compteurs::Compteur::BaremesDecodes);
    LECTURE.with(|l| *l.borrow_mut() = Some(Lecture { jour: *jour, debut: None, taux: None, organisation: organisation.cloned(), vues: Vec::new(), sans_valeur: false, annonces: Vec::new() }));
    let lu = socle::forme::lire_texte::<Pile>(BAREME_LIVRE, SOCLE_ILLISIBLE);
    let lecture = LECTURE.with(|l| l.borrow_mut().take()).ok_or_else(|| socle::echec::refus(socle::du_logiciel!("La lecture du barème a perdu ses dates.")))?;
    let mut pile = match lu {
        Ok(p) => p,
        Err(e) if lecture.sans_valeur => match e.a_part.as_ref().and_then(|a| a.lieu()).and_then(|l| l.cle.clone()) {
            Some(case) => return Ok(Err(crate::contexte::SansValeur { case: crate::contexte::CaseDuBareme(case), jour: *jour })),
            None => return Err(e),
        },
        Err(e) => return Err(e),
    };
    crate::bareme::modifications_qui_nomment(&pile)?;
    crate::bareme::taux_des_composants(&mut pile)?;
    let mut vues = lecture.vues;
    vues.extend(pile.smic_horaire.iter().map(|d| d.depuis));
    vues.sort();
    vues.dedup();
    let mut annonces = lecture.annonces;
    annonces.sort();
    annonces.dedup();
    Ok(Ok(SocleLu { pile: std::sync::Arc::new(pile), vues, annonces }))
}

/// CE QUE LE BAREME LIVRE ANNONCE A `jour` : la phrase de chaque valeur a venir qui en porte une (`Datee::annonce`), avec
/// son `depuis`, de la plus proche a la plus lointaine.
pub fn annonces_du_bareme(jour: &socle::date::Jour) -> socle::echec::R<Result<Vec<(socle::date::Jour, String)>, crate::contexte::SansValeur>> {
    Ok(lire_le_socle(jour, None)?.map(|lu| lu.annonces))
}

/// LES JOURS OU LE BAREME LIVRE CHANGE, tels que sa lecture a `jour` les voit (`SocleLu::vues`) : le `depuis` de chaque
/// valeur de chaque case, a venir comprise, du SMIC, et de ce qui se date dans les valeurs de ce jour-la. Du plus ancien
/// au plus recent.
pub fn jours_du_bareme(jour: &socle::date::Jour) -> socle::echec::R<Result<Vec<socle::date::Jour>, crate::contexte::SansValeur>> {
    Ok(lire_le_socle(jour, None)?.map(|lu| lu.vues))
}

/// UNE EPOQUE DU SOCLE LUE (`lire_le_socle`) : la pile, et le `depuis` de chaque valeur datee que la lecture a vue,
/// appliquee ou non (chaque valeur de chaque case, le SMIC, et ce qui se date dans les valeurs appliquees) : les jours
/// ou le socle change, qui bornent les epoques. Du plus ancien au plus recent, sans doublon.
///
/// Socle lu : le barème livré, `logiciel/donnees/bareme.json`, une suite de valeurs datées par case, décodé à un jour,
/// en une seule lecture stricte : sa pile, et tous les jours où la lecture a vu une valeur datée commencer, d'où se
/// tirent les époques ; seul `lire_le_socle` le fait.
#[derive(Clone)]
pub(crate) struct SocleLu {
    pub pile: std::sync::Arc<Pile>,
    pub vues: Vec<socle::date::Jour>,
    /// L'annonce de chaque valeur a venir (`annonces_du_bareme`).
    pub annonces: Vec<(socle::date::Jour, String)>,
}

/// CE QUE LA DSN DECLARE DE LA REDUCTION GENERALE D'UNE PILE, ses couches empilees (`bareme::empiler`) : une couche peut
/// ne dire qu'une partie de `CodesDeLaReductionEnDsn` (la section d'une nature complete celle du statut), la pile empilee dit tout.
/// Les codes 81.001 de ses trois parts et la cle de totalisation des parts Urssaf et chomage (`Versement.codes81`) ; la
/// part retraite se totalise sous son code.
#[derive(Debug, Clone)]
pub struct DsnDeLaReduction {
    pub code81_urssaf: CodeCotisation81,
    pub code81_chomage: CodeCotisation81,
    pub code81_retraite: CodeCotisation81,
    pub cle_total_urssaf: CleDeTotalisation,
    pub cle_total_chomage: CleDeTotalisation,
}

impl Pile {
    /// La rubrique `id`, si la pile la porte.
    pub fn rubrique(&self, id: &IdDeCotisation) -> Option<&Rubrique> {
        self.rubriques_bulletin.iter().find(|r| r.id == *id)
    }

    /// LES GARANTIES DE PREVOYANCE de cette pile empilee : la ligne de la prevoyance (`PREVOYANCE`), et les lignes que la
    /// pile somme avec elle dans une meme cotisation individuelle Prevoyance-Assurance-Mutuelle (S21.G00.81.001 = 059,
    /// « pour la periode et l'affiliation concernees », `atelier/reference/norme-dsn/texte/bloc-S21.G00.81.txt` l. 228) :
    /// une cotisation 059 est celle d'une affiliation, et la sante a la sienne (la mutuelle sous l'adhesion `SANTE`).
    /// INFERENCE, ecrite comme telle : ce qui distingue la prevoyance de la sante sous le code 059 est l'affiliation que
    /// la pile partage avec la ligne de la prevoyance, pas le nom de l'adhesion. Une cotisation 059 sur une base (sans
    /// `lignes`) n'en range aucune.
    pub fn garanties_de_prevoyance(&self) -> Vec<IdDeCotisation> {
        let mut ids = vec![PREVOYANCE];
        for c in self.cotisations_dsn.iter().filter(|c| c.code81 == Some(CodeCotisation81::PrevoyanceAssuranceMutuelle)) {
            let Some(lignes) = c.lignes.as_ref().filter(|l| l.contains(&PREVOYANCE)) else { continue };
            for l in lignes {
                if !ids.contains(l) {
                    ids.push(l.clone());
                }
            }
        }
        ids
    }

    /// CE QUE LA DSN DECLARE DE LA REDUCTION GENERALE de cette pile empilee : chaque code dit par le bareme, sinon un refus
    /// qui nomme le code et la reduction. La norme ne donne pas de code a une reduction que le bareme tait.
    pub fn dsn_de_la_reduction(&self) -> socle::echec::R<DsnDeLaReduction> {
        let d = self.declaration_de_la_reduction.as_ref();
        let manque = |champ: &str| {
            socle::echec::cle(
                format!(
                    socle::du_logiciel!("Le barème {} ne dit pas, pour la réduction générale des cotisations, son {} (la section de son statut) : la DSN ne la déclare pas sans lui."),
                    self.annee, champ
                ),
                &format!("reduction_generale.{}", champ),
            )
        };
        let code = |c: Option<CodeCotisation81>, champ: &str| c.ok_or_else(|| manque(champ));
        let cle = |c: Option<CleDeTotalisation>, champ: &str| c.ok_or_else(|| manque(champ));
        Ok(DsnDeLaReduction {
            code81_urssaf: code(d.and_then(|d| d.code81_urssaf), "code81_urssaf")?,
            code81_chomage: code(d.and_then(|d| d.code81_chomage), "code81_chomage")?,
            code81_retraite: code(d.and_then(|d| d.code81_retraite), "code81_retraite")?,
            cle_total_urssaf: cle(d.and_then(|d| d.cle_total_urssaf), "cle_total_urssaf")?,
            cle_total_chomage: cle(d.and_then(|d| d.cle_total_chomage), "cle_total_chomage")?,
        })
    }
}
