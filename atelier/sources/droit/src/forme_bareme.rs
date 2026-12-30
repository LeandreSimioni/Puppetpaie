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
use socle::grandeurs::{Coefficient, Heures, Jours, Kilometres, Montant, NombreDeMois, NonNul, Par, Repas, Taux};
use socle::mois::Annee;
use socle::valeur_de_texte::{Borne, Designation, Fois, FractionDeTexte, Libelle, Lue, MontantDUneCase, Palier, Regle, TauxDUneCase, ValeurDeTexte};

pub mod reduction;
pub mod taux;
mod vigueur;
pub use taux::{NomDeTaux, TauxDeCotisation, TauxDit, TauxNommes};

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
        }

        impl Designation for $nom {}

        const _: () = {
            $(est_livree::<$type>();)*
            $($(est_livree::<$de>();)*)?
        };
    };
}

const fn est_livree<R: Regle>() {}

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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Datee<T> {
    pub depuis: socle::date::Jour,
    pub valeur: T,
    pub accord: Option<crate::minima::AccordDeSalaires>,
    pub source: Option<Fondement>,
    pub annonce: Option<NomDUnChangement>,
}

crate::cle_opaque! {
    pub struct NomDUnChangement, "nom d'un changement";
}

/// La phrase d'un taux qui change.
fn passe_de(nom: &NomDUnChangement, avant: socle::grandeurs::Taux, apres: socle::grandeurs::Taux) -> String {
    format!("{} passe de {} % à {} %.", nom.as_str(), socle::texte::virgule(avant), socle::texte::virgule(apres))
}

pub(crate) trait DitUnTaux {
    fn dit(&self) -> socle::grandeurs::Taux;
}

impl DitUnTaux for taux::TauxDit {
    fn dit(&self) -> socle::grandeurs::Taux {
        self.taux.taux()
    }
}

impl DitUnTaux for CotisationSante {
    fn dit(&self) -> socle::grandeurs::Taux {
        self.taux.taux()
    }
}

struct Lecture {
    jour: socle::date::Jour,
    debut: Option<socle::date::Jour>,
    taux: Option<std::sync::Arc<taux::TableDesTaux>>,
    seuils: Option<reduction::SeuilsDeSmic>,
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
    use super::{Datee, DitUnTaux, NomDUnChangement, LECTURE};
    use crate::source::{FauteDeSource, Fondement};
    use serde::de::{Error, IgnoredAny, MapAccess, Visitor};
    use serde::{Deserialize, Deserializer};
    use socle::date::Jour;
    use socle::mois::Annee;
    use socle::valeur_de_texte::{Lue, PriseDEffet, Regle, ValeurDeTexte};

    pub fn regle<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>>(d: D) -> Result<R, D::Error> {
        match regle_facultative::<D, R>(d)? {
            Some(r) => Ok(r),
            None => Err(sans_valeur::<D::Error>()),
        }
    }

    pub fn regle_facultative<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>>(d: D) -> Result<Option<R>, D::Error> {
        let suite = liste::<D, R, false>(d)?;
        sans_annonce::<D::Error, _>(&suite)?;
        Ok(retenir_a_la_date::<D, Option<R>>(suite)?.flatten())
    }

    pub fn regle_annoncee<'de, D: Deserializer<'de>, R: Regle + DitUnTaux + Deserialize<'de>>(d: D) -> Result<R, D::Error> {
        match regle_annoncee_facultative::<D, R>(d)? {
            Some(r) => Ok(r),
            None => Err(sans_valeur::<D::Error>()),
        }
    }

    pub fn regle_annoncee_facultative<'de, D: Deserializer<'de>, R: Regle + DitUnTaux + Deserialize<'de>>(d: D) -> Result<Option<R>, D::Error> {
        let suite = liste::<D, R, true>(d)?;
        let jour = jour_lu::<D::Error>()?;
        if let Some(premiere) = suite.first() {
            sans_annonce::<D::Error, _>(std::slice::from_ref(premiere))?;
        }
        for deux in suite.windows(2) {
            let [avant, apres] = deux else { continue };
            let Some(nom) = apres.annonce.as_ref().filter(|_| apres.depuis > jour) else { continue };
            let (Some(a), Some(b)) = (&avant.valeur, &apres.valeur) else {
                return Err(D::Error::custom(format!("« {} » s'annonce : ni sa valeur, ni celle d'avant ne sont nulles", nom.as_str())));
            };
            let phrase = super::passe_de(nom, a.dit(), b.dit());
            LECTURE.with(|l| l.borrow_mut().iter_mut().for_each(|l| l.annonces.push((apres.depuis, phrase.clone()))));
        }
        Ok(retenir_a_la_date::<D, Option<R>>(suite)?.flatten())
    }

    fn sans_annonce<E: Error, R>(suite: &[Datee<R>]) -> Result<(), E> {
        match suite.iter().any(|d| d.annonce.is_some()) {
            true => Err(E::custom("une « annonce » se met sur un taux qui change, et cette case n'en annonce pas")),
            false => Ok(()),
        }
    }

    pub fn toutes<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>>(d: D) -> Result<Vec<Datee<R>>, D::Error> {
        let suite = liste::<D, R, true>(d)?;
        sans_annonce::<D::Error, _>(&suite)?;
        suite
            .into_iter()
            .map(|d| match d.valeur {
                Some(valeur) => Ok(Datee { depuis: d.depuis, valeur, accord: d.accord, source: d.source, annonce: d.annonce }),
                None => Err(D::Error::custom("une valeur nulle dans une liste qui se lit entière")),
            })
            .collect()
    }

    fn liste<'de, D: Deserializer<'de>, R: Regle + Deserialize<'de>, const TOUTES: bool>(d: D) -> Result<Vec<Datee<Option<R>>>, D::Error> {
        let suite = Vec::<RegleDatee<R, TOUTES>>::deserialize(d)?;
        if suite.windows(2).any(|p| p[0].0.depuis >= p[1].0.depuis) {
            return Err(D::Error::custom("les valeurs d'une case vont de la plus ancienne à la plus récente, une par jour"));
        }
        Ok(suite.into_iter().map(|v| v.0).collect())
    }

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
            let (mut accord, mut source, mut annonce) = (None, None::<Fondement>, None::<NomDUnChangement>);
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
            Ok(RegleDatee(Datee { depuis, valeur, accord, source, annonce }))
        }
    }

    fn debut_lu<E: Error>() -> Result<Jour, E> {
        LECTURE.with(|l| l.borrow().as_ref().and_then(|l| l.debut)).ok_or_else(|| E::custom("la première valeur d'une liste vaut depuis le « debut » du barème, sa première clé"))
    }

    pub fn jour_lu<E: Error>() -> Result<Jour, E> {
        LECTURE.with(|l| l.borrow().as_ref().map(|l| l.jour)).ok_or_else(|| E::custom("une valeur datée ne se lit qu'à une date"))
    }

    pub fn annee_lue() -> Annee {
        LECTURE.with(|l| l.borrow().as_ref().map(|l| l.jour.annee())).expect("une pile ne se lit que par lire_le_socle, qui pose sa date")
    }

    pub fn conventions<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<crate::fiche::Idcc, super::Convention>, D::Error> {
        let mut toutes = BTreeMap::<crate::fiche::Idcc, super::Convention>::deserialize(d)?;
        let jour = jour_lu::<D::Error>()?;
        let releve = |c: &super::Convention| c.relevee_depuis.map(|d| d.0);
        LECTURE.with(|l| l.borrow_mut().iter_mut().for_each(|l| l.vues.extend(toutes.values().filter_map(releve))));
        toutes.retain(|_, c| releve(c).is_none_or(|d| d <= jour));
        Ok(toutes)
    }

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
    pub struct Pile {
        #[serde(default, deserialize_with = "socle::forme::non_lue")]
        pub quoi: socle::forme::NonLue,
        pub debut: Debut,
        pub solde_taxe_apprentissage: TauxDeCotisation,
        #[serde(deserialize_with = "vigueur::lignes")]
        pub rubriques_bulletin: Vec<Rubrique>,
        #[serde(deserialize_with = "vigueur::lignes")]
        pub cotisations_dsn: Vec<CotisationDsn>,
        pub cotisation_prevoyance_retraite_supp: Option<CotisationSupplementaire>,
        pub cotisation_sante_patronale: Option<CotisationSupplementaire>,
        pub statuts: Vec<Statut>,
        pub par_statut: BTreeMap<Statut, CoucheStatut>,
        pub par_categorie: BTreeMap<CategorieDuBareme, CoucheCategorie>,
        #[serde(deserialize_with = "crate::natures::population::cles::deserialize")]
        pub par_nature: BTreeMap<Paie, CoucheNature>,
        pub par_caisse_conges: Option<CaisseConges>,
        pub chomage_hors_des_annexes: Option<ChomageHorsDesAnnexes>,
        pub regime_local_alsace_moselle: Option<RegimeLocal>,
        #[serde(deserialize_with = "datee::conventions")]
        pub par_convention: BTreeMap<crate::fiche::Idcc, Convention>,
        pub contributions_conventionnelles: Option<Vec<Contribution>>,
        pub conges_majores: CongesMajores,
    }
    regles {
        pub taux: TauxNommes,
        pub niveaux_de_sante: BTreeMap<NiveauDeGarantie, TarifsDeSante>,
        pub par_organisation_patronale: BTreeMap<OrganisationPatronale, Organisation>,
        #[serde(deserialize_with = "datee::toutes")]
        pub smic_horaire: Vec<Datee<SmicHoraire>>,
        #[serde(deserialize_with = "datee::regle")]
        pub heures_d_un_jour_sans_horaire: HeuresDUnJourSansHoraire,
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
        #[serde(deserialize_with = "datee::regle")]
        pub sante_obligatoire: SanteObligatoire,
        pub activite_partielle: ActivitePartielle,
        #[serde(deserialize_with = "datee::regle")]
        pub regularisation_du_plafond: RegularisationDuPlafond,
        pub majorations_des_conges: MajorationsDesConges,
        #[serde(deserialize_with = "datee::regle")]
        pub plafond_journalier: PlafondJournalier,
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub limite_du_plafond_journalier: Option<LimiteDuPlafondJournalier>,
        pub reduction_generale: reduction::ReductionDuBareme,
        #[serde(deserialize_with = "vigueur::seuils")]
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
        pub formation_des_permanents: FormationDesPermanents,
        pub tarifs_conventionnels: Option<Tarifs>,
        pub contributions_dsn: Option<Vec<ContributionDsn>>,
        pub secteurs: Option<Secteurs>,
    }
    poses {
        #[serde(default = "datee::annee_lue")]
        pub annee: Annee,
        pub declaration_de_la_reduction: Option<CodesDeLaReductionEnDsn>,
        #[serde(default = "reduction::AssietteDuFnal::sous_le_seuil")]
        pub fnal: reduction::AssietteDuFnal,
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

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersementMobiliteTaux {
    pub taux: Option<Taux>,
    pub code_insee: Option<crate::fiche::CodeInsee>,
    pub autorite: Option<String>,
    pub source: Option<Fondement>,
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
    pub struct SmicHoraire {
        pub montant: MontantDUneCase<Par<Montant, Heures>>,
    }
}

regle! {
    pub struct HeuresDUnJourSansHoraire {
        pub heures: Par<Heures, Jours>,
    }
}

regle! {
    pub struct FraisParZone {
        pub paris: Par<Montant, Jours>,
        pub autres: Par<Montant, Jours>,
    }
}

regle! {
    /// La limite d'exoneration d'un repas, par repas.
    pub struct FraisDeRepas {
        pub restaurant: Par<Montant, Repas>,
        pub hors_restaurant: Par<Montant, Repas>,
    }
}

regle! {
    /// La limite d'exoneration d'une restauration sur le lieu de travail, par repas (arrete du 4 septembre 2025, art. 3,
    /// 2°).
    pub struct FraisDeRestauration {
        pub par_repas: Par<Montant, Repas>,
    }
}

regle! {
    /// La limite d'exoneration, par jour, de l'hebergement provisoire et de la nourriture d'un salarie en mobilite
    /// professionnelle, dans l'attente d'un logement definitif (arrete du 4 septembre 2025, art. 8 ; BOSS, Frais
    /// professionnels, § 1580).
    pub struct HebergementProvisoire {
        pub par_jour: Par<Montant, Jours>,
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
    pub struct LigneKilometrique {
        pub tranches: Vec<TrancheKilometrique>,
    }
    designe {
        pub vehicule: crate::fiche::VehiculePersonnel,
        pub puissance: Option<crate::fiche::PuissanceAdministrative>,
        pub electrique: bool,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrancheKilometrique {
    pub jusqu_a: Option<Kilometres>,
    pub par_km: Par<Montant, Kilometres>,
    pub plus: Option<Montant>,
}

impl TrancheKilometrique {
    pub fn montant(&self, d: Kilometres) -> Montant {
        let au_kilometre = self.par_km * d;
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

    fn se_lit_dans(&self, texte: &str) -> bool {
        let au_kilometre = format!("d × {}", socle::texte::a_virgule(socle::grandeurs::decimales_ecrites(self.par_km.dans_sa_case(), 3)));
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
    pub struct LogementEtRepas {
        pub logement: MontantDUneCase,
        pub repas: MontantDUneCase,
    }
}

regle! {
    pub struct SansForfait {}
}

regles! {
    pub struct FraisHorsMetropole {
        pub limite_du_logement: crate::minima::EnTete<Jours>,
        pub limite_d_un_repas: crate::minima::EnTete<Repas>,
        pub dom: LogementEtRepas,
        pub pacifique: LogementEtRepas,
        pub monaco: LogementEtRepas,
        pub taaf: SansForfait,
    }
}

regles! {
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
    pub fn sources(&self) -> [&Fondement; 6] {
        [&self.taux_normal.source, &self.premiere_majoration.source, &self.seconde_majoration.source, &self.franchise.source, &self.decote.source, &self.abattement_des_associations.source]
    }

    pub fn fractions_majorees(&self, base: Montant) -> (Montant, Montant) {
        let (seuil_1, seuil_2) = (self.premiere_majoration.sur.nombre(), self.seconde_majoration.sur.nombre());
        ((base.min(seuil_2) - seuil_1).max(Montant::ZERO), (base - seuil_2).max(Montant::ZERO))
    }
}

regle! {
    pub struct TauxDeLaTaxe {
        pub taux: Taux,
    }
}

regle! {
    pub struct MajorationDeLaTaxe {
        pub taux: Taux,
        pub sur: Borne<Montant>,
    }
}

regle! {
    pub struct FranchiseDeLaTaxe {
        pub montant: Borne<Montant>,
    }
}

regle! {
    pub struct LimiteDeLaDecote {
        pub limite: Borne<Montant>,
    }
}

regle! {
    pub struct AbattementDesAssociations {
        pub montant: Montant,
    }
}

regle! {
    pub struct PlafondsFranchise {
        pub prestations_de_services: MontantDUneCase<Montant>,
        pub total: MontantDUneCase<Montant>,
    }
}

regles! {
    pub struct ActivitePartielle {
        #[serde(deserialize_with = "datee::regle")]
        pub indemnite: IndemniteDUneHeureChomee,
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub minimum: Option<MinimumDUneHeureChomee>,
        #[serde(deserialize_with = "datee::regle")]
        pub remboursement: RemboursementDeLEtat,
        #[serde(deserialize_with = "datee::regle")]
        pub minimum_du_remboursement: MinimumDUneHeureChomee,
        #[serde(deserialize_with = "datee::regle")]
        pub csg: CsgDUnRevenuDeRemplacement,
        #[serde(deserialize_with = "datee::regle")]
        pub contrat_d_usage: SpectacleAnnule,
    }
}

regle! {
    pub struct IndemniteDUneHeureChomee {
        pub taux: Taux,
        pub plafond: Fois,
        pub moyenne_des_primes: socle::date::Duree<socle::date::EnMois>,
    }
}

regle! {
    pub struct MinimumDUneHeureChomee {
        pub montant: MontantDUneCase<Montant>,
    }
}

regle! {
    pub struct RemboursementDeLEtat {
        pub taux: Taux,
    }
}

regle! {
    pub struct CsgDUnRevenuDeRemplacement {
        pub taux: Taux,
        pub deductible: Taux,
        pub crds: Taux,
    }
}

impl CsgDUnRevenuDeRemplacement {
    pub fn non_deductible(&self) -> Taux {
        self.taux - self.deductible
    }
}

regle! {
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
    pub struct PasParDefaut {
        #[serde(deserialize_with = "datee::regle")]
        pub abattement_contrats_courts: AbattementDUnContratCourt,
        pub grilles: GrillesDuPas,
    }
}

regle! {
    pub struct AbattementDUnContratCourt {
        pub montant: Montant,
    }
}

regles! {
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
    pub struct GrillePas {
        pub tranches: Vec<TranchePas>,
    }
    designe {
        #[serde(rename = "type")]
        pub genre: crate::type_taux_pas::TypeDeTauxPas,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranchePas {
    pub des: Option<Lue<Borne<Montant>>>,
    pub sous: Option<Lue<Borne<Montant>>>,
    pub taux: Lue<Taux>,
}

impl TranchePas {
    pub fn retient(&self, montant: Montant) -> bool {
        self.des.is_none_or(|b| b.0.retient(montant)) && self.sous.is_none_or(|b| b.0.retient(montant))
    }
}

impl ValeurDeTexte for TranchePas {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TranchePas, D::Error> {
        TranchePas::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.split_inclusive('%').any(|ligne| {
            let bornes = [self.des, self.sous];
            bornes.iter().flatten().all(|b| b.0.se_lit_dans(ligne)) && ligne.matches("euros").count() == bornes.iter().flatten().count() && self.taux.0.se_lit_dans(ligne)
        })
    }
}

regle! {
    pub struct SanteObligatoire {
        pub part_employeur_minimum: FractionDeTexte,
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

regle! {
    pub struct PlafondJournalier {
        pub montant: Par<Montant, Jours>,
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
    pub struct PlafondMensuel {
        pub montant: MontantDUneCase<Par<Montant, NombreDeMois>>,
    }
}

regle! {
    pub struct HeuresDUneAnnee {
        pub heures: NonNul<Heures>,
        pub arrondi: socle::arrondi::Arrondi,
    }
}

regles! {
    pub struct PlafondSecuriteSociale {
        #[serde(deserialize_with = "datee::regle")]
        pub mois: PlafondMensuel,
        pub heures_de_l_annee: HeuresDUneAnnee,
    }
}

impl PlafondSecuriteSociale {
    pub fn mensuel(&self) -> Montant {
        self.pss().mensuel()
    }

    pub fn annuel(&self) -> Montant {
        self.pss().annuel()
    }

    pub fn horaire(&self) -> Par<Montant, Heures> {
        let de_l_annee = self.mois.montant.montant() * NombreDeMois::D_UNE_ANNEE;
        self.heures_de_l_annee.arrondi.de(de_l_annee.par(self.heures_de_l_annee.heures))
    }

    pub fn pss(&self) -> crate::plafond::Pss {
        crate::plafond::Pss::de(self.mois.montant.montant(), self.horaire())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdDeCotisation(std::borrow::Cow<'static, str>);

socle::designations!(IdDeCotisation, CleDeCotisationDsn);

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
pub const APEC_T2: IdDeCotisation = IdDeCotisation::du_moteur("apec_t2");
pub const ATMP: IdDeCotisation = IdDeCotisation::du_moteur("atmp");
pub const AUTRES_1: IdDeCotisation = IdDeCotisation::du_moteur("autres_1");
pub const AUTRES_2: IdDeCotisation = IdDeCotisation::du_moteur("autres_2");
pub const AUTRES_4: IdDeCotisation = IdDeCotisation::du_moteur("autres_4");
pub const CONGES_SPEC: IdDeCotisation = IdDeCotisation::du_moteur("conges_spec");
pub const THALIE_TB: IdDeCotisation = IdDeCotisation::du_moteur("thalie_tb");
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
        pub rempli_par: Option<RempliPar>,
        /// La ligne de la taxe d'apprentissage, que la pile retire d'une compagnie qui n'y est pas assujettie.
        pub taxe_apprentissage: Option<bool>,
        /// Une rubrique ajoutee : celle apres laquelle elle se range (`bareme::empiler`).
        pub apres: Option<IdDeCotisation>,
        pub composants_encaisses: Option<Vec<ComposantAUnOrganisme>>,
        /// LES COTISATIONS SOUS LESQUELLES LA LIGNE SE DECLARE PAR SALARIE A L'URSSAF (S21.G00.81.001), une par composant,
        /// dans leur ordre ; les composants d'apres n'en ont pas ici. Sans composants, une seule : la ligne entiere, ses
        /// deux parts. `bareme::bareme_du_detail_urssaf` en fait les cotisations de la DSN, au taux de la ligne.
        pub codes81: Option<Vec<CodeCotisation81>>,
    }
    regles {
        pub composant_79: Option<Composant79>,
    }
}

socle::noms_fermes! {
    RempliPar, "ce qui remplit un taux" {
        TauxAtmp = "taux_atmp",
        TauxAtmpDUnArtiste = "taux_atmp_d_un_artiste",
        Prevoyance = "prevoyance",
        Sante = "sante",
    }
}

impl RempliPar {
    pub fn est_le_taux_atmp(self) -> bool {
        matches!(self, RempliPar::TauxAtmp | RempliPar::TauxAtmpDUnArtiste)
    }
}

socle::noms_fermes! {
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
    pub struct MajorationsDesConges {
        pub droit_commun: MajorationDesConges,
        pub apprentissage_d_un_intermittent: MajorationDesConges,
    }
}

impl Pile {
    pub fn majoration_des_contributions(&self) -> Coefficient {
        match self.conges_majores {
            CongesMajores::DUnIntermittent | CongesMajores::DeDroitCommun => self.majorations_des_conges.droit_commun.coefficient(),
            CongesMajores::Aucune => Coefficient::UN,
        }
    }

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
        }
    }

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
    pub struct CotisationSante {
        pub taux: socle::valeur_de_texte::TauxDUneCase,
    }
}

crate::source::regles! {
    pub struct TarifsDeSante {
        #[serde(deserialize_with = "datee::regle_annoncee")]
        pub assure: CotisationSante,
        #[serde(deserialize_with = "datee::regle_annoncee")]
        pub conjoint: CotisationSante,
        #[serde(deserialize_with = "datee::regle_annoncee")]
        pub enfant: CotisationSante,
    }
}

crate::source::regle! {
    #[derive(PartialEq)]
    pub struct Composant79 {
        pub genre: crate::base_assujettie::TypeDeComposant,
    }
}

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
    pub source: Option<Fondement>,
}

impl Designation for RubriqueModifiee {}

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
    source: Option<Fondement>,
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
        #[serde(default, deserialize_with = "vigueur::seuil_facultatif")]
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
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(from = "CotisationEcrite")]
pub struct CotisationModifiee {
    pub bloc78: Option<BaseAssujettie>,
    pub taux: Option<TauxDeCotisation>,
    pub efface: Option<Vec<CaseCotisation>>,
    pub base: Option<Assiette>,
    pub base78: Option<Assiette>,
    pub lignes: Option<Vec<IdDeCotisation>>,
    pub source: Option<Fondement>,
}

impl Designation for CotisationModifiee {}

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
}

impl From<CotisationEcrite> for CotisationModifiee {
    fn from(e: CotisationEcrite) -> CotisationModifiee {
        let taux = taux::d_une_couche(e.taux, e.composants, e.source.as_ref());
        let source = taux::hors_des_taux(e.source, taux.is_some());
        CotisationModifiee { bloc78: e.bloc78, taux, efface: e.efface, base: e.base, base78: e.base78, lignes: e.lignes, source }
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
        #[serde(default, deserialize_with = "vigueur::lignes_facultatives")]
        pub rubriques_bulletin: Option<Vec<Rubrique>>,
        #[serde(default, deserialize_with = "vigueur::lignes_facultatives")]
        pub cotisations_dsn: Option<Vec<CotisationDsn>>,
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
        #[serde(default, deserialize_with = "vigueur::section_facultative")]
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
    pub struct DfsDuBareme {
        pub categories: BTreeMap<CategorieDfs, TauxDUneCategorie>,
        pub plafond_annuel: PlafondDeLaDfs,
        pub limite_reduction_generale: LimiteSousDfs,
        pub rubriques_abattues: LignesAbattues,
        pub frais_hors_assiette: Vec<FraisHorsAssiette>,
        pub avantages_hors_assiette: Vec<AvantageHorsAssiette>,
        pub frais_non_cumules: Vec<FraisNonCumules>,
    }
    designe {
        pub professions: BTreeMap<crate::fiche::ProfessionDfs, Profession>,
    }
}

ligne! {
    pub struct Profession {
        pub libelle: Libelle,
        pub categorie: CategorieDfs,
    }
}

regles! {
    pub struct TauxDUneCategorie {
        pub article_5: TauxDeLArticle5,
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
    pub struct BaisseEnPoints {
        pub a_compter_de: Annee,
        pub points: Taux,
    }
}

regle! {
    pub struct DeductionNulle {
        pub a_compter_de: Annee,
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
    pub struct LignesAbattues {}
    designe {
        pub rubriques: Vec<IdDeCotisation>,
    }
}

regle! {
    pub struct FraisHorsAssiette {}
    designe {
        pub professions: Vec<crate::fiche::ProfessionDfs>,
        pub rubriques: Vec<crate::catalogue::RegleDeRubrique>,
    }
}

regle! {
    pub struct FraisNonCumules {}
    designe {
        pub rubrique: crate::catalogue::RegleDeRubrique,
    }
}

regle! {
    pub struct AvantageHorsAssiette {}
    designe {
        pub avantage: crate::autre_revenu_brut::AutreElementDeRevenuBrut,
    }
}

impl TauxDUneCategorie {
    fn taux(&self, an: Annee) -> Taux {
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

impl DfsDuBareme {
    pub fn taux_de(&self, p: &Profession, an: Annee) -> Option<Taux> {
        Some(self.categories.get(&p.categorie)?.taux(an))
    }

    pub fn professions_au_taux(&self, taux: Taux, an: Annee) -> Vec<(crate::fiche::ProfessionDfs, &Profession)> {
        self.professions.iter().filter(|(_, p)| self.taux_de(p, an) == Some(taux)).map(|(k, p)| (*k, p)).collect()
    }

    pub fn frais_hors_assiette_de(&self, p: crate::fiche::ProfessionDfs) -> Vec<crate::catalogue::RegleDeRubrique> {
        self.frais_hors_assiette.iter().filter(|f| f.professions.contains(&p)).flat_map(|f| f.rubriques.iter().cloned()).collect()
    }
}

regles! {
    pub struct RisquesAtmp {
        pub arrete: ArreteDeTarification,
        pub codes: Vec<RisqueAtmp>,
    }
    designe {
        pub sans_notification: Libelle,
    }
}

regle! {
    pub struct ArreteDeTarification {
        pub annee: Annee,
    }
    designe {
        pub nom: Libelle,
    }
}

regle! {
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
    pub struct SeuilEffectif {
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
                write!(f, "par_nature.{}.rubriques_ajoutees[{}].taux_pat", section.population(), rubrique)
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
        pub arrondi: socle::arrondi::ArrondiMontre,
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
        pub abattement_des_salaires: TauxDit,
        pub retenue_des_artistes: RetenueDesArtistes,
        pub cotisations_deduites: Fondement,
        pub sans_retenue: SansRetenue,
    }
    designe {
        pub maladie: BTreeMap<Statut, TauxDeCotisation>,
    }
}

regle! {
    pub struct RetenueDesArtistes {
        pub abattement: Taux,
        pub taux: Taux,
    }
}

regle! {
    pub struct SansRetenue {
        pub par_mois: Borne<Montant>,
    }
}

regles! {
    pub struct TranchesDeLaRetenue {
        pub tarif: TarifDeLaRetenue,
        pub tranches: Vec<TrancheDeLaRetenue>,
    }
}

regle! {
    pub struct TarifDeLaRetenue {
        pub annee: Annee,
    }
}

regle! {
    pub struct TrancheDeLaRetenue {
        pub jusqu_a: Option<Montant>,
        pub taux: Taux,
    }
}

impl Pile {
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
    pub struct RetraiteT1DesAdherents {
        pub permanent: Option<TauxDeCotisation>,
        pub technicien: Option<TauxDeCotisation>,
        pub artiste: Option<TauxDeCotisation>,
    }
}

regle! {
    pub struct AdhesionAvant {
        pub avant: Jour,
    }
}

regles! {
    pub struct RetraiteT1Repartition {
        pub droit_commun: TauxDit,
        pub arrondi: ArrondiDeLaTrancheUne,
        pub avant_1999: RepartitionDAvant1999,
        pub par_idcc: BTreeMap<crate::fiche::Idcc, RepartitionDeBranche>,
    }
    designe {
        pub ceg: Cet,
    }
}

regle! {
    pub struct ArrondiDeLaTrancheUne {
        pub de_la_part_salariale: socle::arrondi::ArrondiMontre,
    }
}

impl RetraiteT1Repartition {
    pub fn parts(&self, total: Taux, sal: Coefficient) -> (Taux, Taux) {
        let part_sal = self.arrondi.de_la_part_salariale.de(total * sal);
        (total - part_sal, part_sal)
    }
}

regle! {
    pub struct RepartitionDAvant1999 {
        pub repartition: crate::bareme::RepartitionDeLaTrancheUne,
        pub premier_salarie_avant: Annee,
    }
}

regle! {
    pub struct RepartitionDeBranche {
        pub repartition: crate::bareme::RepartitionParColonne,
    }
}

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
    #[derive(PartialEq)]
    pub struct StatutModifie {
        pub rubriques: Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
        pub cotisations_dsn: Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
        #[serde(default, rename = "reduction_generale", deserialize_with = "socle::forme::non_lue")]
        _reduction_generale: socle::forme::NonLue,
    }
}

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
    pub struct ParRepresentation {
        pub aucune: Option<TauxParPopulation>,
        pub csec: Option<TauxParPopulation>,
        pub cse_adherent_fnas: Option<TauxParPopulation>,
        pub cse: Option<TauxParPopulation>,
    }
}

impl ParRepresentation {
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

    pub fn tous(&self) -> impl Iterator<Item = &TauxParPopulation> {
        [&self.aucune, &self.csec, &self.cse_adherent_fnas, &self.cse].into_iter().flatten()
    }
}

ligne! {
    pub struct TauxParPopulation {
        pub intermittent: TauxDeCotisation,
        pub permanent: TauxDeCotisation,
    }
}

crate::source::regle! {
    pub struct TarifDit {
        pub montant: MontantDUneCase,
    }
}

crate::source::regles! {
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
        pub avertissement_paritarisme: Option<crate::avis::Raison>,
        pub cpnef_dialogue_social: Option<DialogueSocial>,
    }
    designe {
        pub formation: Option<ChampDeLaFormation>,
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChampDeLaFormation {
    AudiovisuelEtCinema,
    EspacesDeLoisirs,
}

impl Designation for ChampDeLaFormation {}

crate::source::regles! {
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
    pub struct TauxDeFormation {
        pub effectif: Palier<socle::grandeurs::Effectif>,
        pub taux: Option<TauxDUneCase>,
    }
}

crate::source::regle! {
    pub struct DialogueSocial {
        pub taux: Taux,
        pub plancher: Montant,
        pub plafond: Montant,
    }
}

crate::source::regle! {
    pub struct Paritarisme {
        pub taux: Taux,
        pub plancher: Option<Montant>,
    }
    designe {
        pub collecteur: Option<Libelle>,
    }
}

/// La phrase du refus d'un socle livre que le moteur ne sait pas lire, la cle a part.
const SOCLE_ILLISIBLE: &str = socle::du_logiciel!("Le barème porte une clé ou une valeur que le moteur ne sait pas lire.");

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

fn decoder_le_socle(jour: &socle::date::Jour, organisation: Option<&OrganisationPatronale>) -> socle::echec::R<Result<SocleLu, crate::contexte::SansValeur>> {
    socle::compteurs::compter(socle::compteurs::Compteur::BaremesDecodes);
    LECTURE.with(|l| *l.borrow_mut() = Some(Lecture { jour: *jour, debut: None, taux: None, seuils: None, organisation: organisation.cloned(), vues: Vec::new(), sans_valeur: false, annonces: Vec::new() }));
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

/// CE QUE LA LECTURE DU BAREME LIVRE REFUSE, a chacun des jours ou il change.
pub fn ce_que_refuse_le_bareme() -> Vec<String> {
    #[derive(Deserialize)]
    struct SonDebut {
        debut: socle::date::Jour,
    }
    let debut = match socle::forme::lire_texte::<SonDebut>(BAREME_LIVRE, SOCLE_ILLISIBLE) {
        Ok(b) => b.debut,
        Err(e) => return vec![e.en_lignes()],
    };
    let mut fautes = Vec::new();
    let mut a_lire = std::collections::BTreeSet::from([debut]);
    let mut lus = std::collections::BTreeSet::new();
    while let Some(jour) = a_lire.pop_first() {
        lus.insert(jour);
        match jours_du_bareme(&jour) {
            Ok(Ok(jours)) => a_lire.extend(jours.into_iter().filter(|j| *j >= debut && !lus.contains(j))),
            Ok(Err(sans)) => fautes.push(format!("bareme.json au {} : {}", jour.iso(), socle::echec::Echec::from(sans).en_lignes())),
            Err(e) => fautes.push(format!("bareme.json au {} : {}", jour.iso(), e.en_lignes())),
        }
    }
    fautes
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
