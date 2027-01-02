//! LA GRAMMAIRE : elle lit la phrase d'un texte, mot a mot, avec le vocabulaire (`mots`), et le calcul en sort. Un mot que ni
//! l'un ni l'autre ne connait, et le logiciel ne se fabrique pas.

pub mod arrondis;
pub mod mesures;
mod formule_ecrite;
pub mod reduction_generale;
pub use mesures::{RetenuesDUnRevenuDeRemplacement, RevenuDeRemplacement, RevenusDeRemplacement};
mod remplacements;
pub mod taxe_sur_les_salaires;
mod faits;
mod frais;
pub mod seuils;

pub use frais::{LimiteDUnFrais, LogementPris, RepasPris};

use crate::mots::{mots, Facons, MotsSeuls, NomDeCotisation, NomDeDefinition, NomDePublic, NomDeTableau, QuelleTranche2, UneCotisation, Vocabulaire};
use crate::source::{Fondement, Source};
use crate::regles::SeuilDEffectif;
use crate::regles_typees::SesDates;
use crate::valeur_datee::{au_jour, EnVigueur};
use socle::conditions::Cadre;
use socle::echec::R;
use socle::date::{Duree, EnMois, Jour};
use socle::mois::{Annee, JourDUnMois, MoisDeLAnnee};
use socle::paris::HeureDuJour;
use socle::grandeurs::{Kilometres, Coefficient, Effectif, JoursOuvrables, Montant, NombreDeMois, NonNul, Taux};
use faits::Faits;
use socle::texte::COUPURE;
use socle::valeur_de_texte::{Ages, Borne, DernieresPaies, FractionDeTexte, JourDUneAnnee, RangDit, TempsDit};
use std::cell::RefCell;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};

/// Un mot que la paie donne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotDeLaPaie {
    Remuneration,
    Plafond,
}

/// Un mot qu'une phrase definit : le calcul qu'elle dit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MotCalcule {
    Tranche1,
    Tranche2,
    Tranches1Et2,
    AssietteDuChomage,
    AbattementDeLaCsg,
    Cotisation(NomDeCotisation),
}

/// A LA CHARGE DE QUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Qui {
    Employeur,
    Salarie,
}

/// POUR QUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pour {
    Cadre,
    NonCadre,
    Intermittent,
    NonIntermittent,
}

impl Pour {
    fn cas(self) -> (Cas, bool) {
        match self {
            Pour::Cadre => (Cas::Cadre, true),
            Pour::NonCadre => (Cas::Cadre, false),
            Pour::Intermittent => (Cas::Intermittent, true),
            Pour::NonIntermittent => (Cas::Intermittent, false),
        }
    }

    fn les_autres(self) -> Pour {
        match self {
            Pour::Cadre => Pour::NonCadre,
            Pour::NonCadre => Pour::Cadre,
            Pour::Intermittent => Pour::NonIntermittent,
            Pour::NonIntermittent => Pour::Intermittent,
        }
    }
}

/// UNE COLONNE D'UN TABLEAU DE TAUX.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColonneDeTaux {
    Prevoyance,
    FondsPourLaSante,
    Legal,
    Conventionnel,
    Total,
}

/// SUR QUELLE PART DE LA REMUNERATION.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sur {
    TouteLaRemuneration,
    #[serde(rename = "tranche_1")]
    Tranche1,
    #[serde(rename = "tranche_2")]
    Tranche2,
    #[serde(rename = "tranche_2_de_la_prevoyance")]
    Tranche2DeLaPrevoyance,
    #[serde(rename = "tranches_1_et_2")]
    Tranches1Et2,
    AssietteDuChomage,
    /// La part d'une indemnite de fin de contrat que l'assiette des cotisations exclut.
    PartExclue,
    /// Ce que l'employeur verse a la prevoyance.
    ContributionsDePrevoyance,
    /// Son texte ne dit pas sur quoi.
    NonDite,
}

impl Sur {
    /// SUR QUOI PORTENT ENSEMBLE DES TAUX : celles que leurs textes disent sont la meme.
    pub fn ensemble(dites: impl Iterator<Item = Sur>) -> R<Sur> {
        dites.filter(|s| *s != Sur::NonDite).try_fold(Sur::NonDite, |une, autre| match une == Sur::NonDite || une == autre {
            true => Ok(autre),
            false => Err(socle::refus!("Des taux d'une même ligne ne portent pas sur la même part de la rémunération ({:?}, {:?}).", une, autre)),
        })
    }
}

/// Une regle de grammaire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Regle {
    /// Pour qui.
    Pour,
    Si,
    Depasse,
    DansLaLimiteDe,
    /// « égale au » : une valeur, ou la fin d'une tranche.
    EgaleAu,
    Entre,
    /// « entre huit jours et un mois ».
    EntreDeux,
    Et,
    /// Une seconde phrase, apres la premiere.
    EtQue,
    PourLAssietteDe,
    Fois,
    Vaut,
    ACompterDu,
    /// Le jour qui le suit, quand il en dit un.
    Au,
    ReduitDe,
    ARaisonDe,
    TauxPlein,
    AuDelaDe,
    Non,
    AuMoins,
    AuLieuDe,
    Reparti,
    JusquAu,
    PourLaPeriode,
    PourLesAnnees,
    TauxSansSigne,
    PatronaleSeule,
    /// Le numero d'un groupe ou d'une version, qui ne compte rien.
    Numero,
    /// Le texte lui-meme, et la partie qu'il numerote.
    DuPresent,
    /// Les taux qui suivent sont un minimum.
    VerseAuMoins,
    Colonne(ColonneDeTaux),
    /// La colonne d'un tableau dont les cases nomment, sans rien calculer.
    ColonneQuiNomme,
    AHauteurDe,
    EstDeduite,
    MemeAssiette,
    MoinsDe,
    LesAutres,
    Dit(Cas),
    /// Le texte ne vaut pas dans ce cas.
    Exclut(Cas),
    DUneDureeAuPlus,
    Lorsque,
    Ou,
    Empeche,
    Contraint,
    YContraint,
    NonDemontre,
    SiNonDemontre,
    LimitePrevuePour,
    Cause,
    EnRaisonDe,
    TellesQue,
    CelleCi,
    SAgissantDe,
    LeMontantPrevu,
    PourUneDuree,
    ParRepas,
    ParJour,
    /// Le renvoi d'un mot a l'article qui le definit.
    Renvoi,
    /// Le texte qui institue ce qu'il vient de nommer.
    PrevuPar,
    /// Un texte nomme par son numero et son jour (« decret n° 2026-1240 du 22 decembre 2026 »).
    TexteNumerote,
    /// Tous ceux dont le texte parle : aucune condition.
    ToutLePersonnel,
    /// Qui paie est nomme ensuite.
    ALaChargeDe,
    /// Dans la situation qu'elle vient de dire.
    DansCeCas,
    /// Le taux que chaque employeur recoit, a part.
    TauxModule,
    /// Le mot ne prend pas la part de la remuneration nommee ensuite.
    Sauf,
    SaufCette(PartDeLaRemuneration),
    /// Un montant que la loi borne et qu'un decret fixe : pas moins que ce qui suit.
    FixeParDecret,
    /// Le montant que cet article laisse au decret.
    LeMontantLaisseAuDecret,
    LeSmic,
    /// Le jour dont on prend le SMIC.
    ApplicableAu,
    LesPlafondsDe,
    /// L'annee d'un montant.
    En,
    Annuel,
    RevenusDeRemplacement,
    PreleveeAuTauxDe,
    /// Le texte laisse ce qu'il nomme ensuite a un autre.
    SousReserve,
    /// Une decision ecarte ce qu'elle nomme ensuite.
    LaisseDeCote,
    /// Un mot qui ne change pas le calcul.
    SansEffet,
    /// Pourquoi, a qui ou par qui cela se fait, jusqu'au bout de la proposition : rien n'y compte.
    LeBut,
    /// Ce que le texte nomme ensuite ne change rien.
    QuelQueSoit,
    /// Ce qu'il dit ensuite est faux.
    Nie,
    /// « ne », qui nie ou restreint.
    Ne,
    /// « ne … que ».
    Seulement,
    AuProrata,
    CompteTenuDe,
    RapporteA,
    Divise,
    ACompterDeLAnnee,
    DeLAnnee,
    /// Avec « que si » : a cette seule condition.
    NEst,
    QueSi,
    Effet(seuils::Effet),
    DesArrondis(arrondis::MotDesArrondis),
    DeLaTaxe(taxe_sur_les_salaires::MotDeLaTaxe),
    /// « inferieur a » : moins que ce qui suit.
    InferieurA,
    /// Ce qui suit est un maximum.
    Maximale,
    /// Ce qui suit est un minimum.
    Minimale,
    /// Le temps sur lequel une mesure se compte.
    SurUnePeriodeDe,
    /// Ce que le texte en tire.
    Consequence,
    /// Ce dont la phrase d'avant parle.
    LeSien,
    Atteint,
    Pendant,
    EluPour,
    PrisEnCompte,
    Effectue,
    MoisSuivant,
    AuCoursDuMemeMois,
    AuPlusTard,
    DansLesAutresCas,
    Dispose,
    YCompris,
    /// Une autre condition.
    SousReserveQue,
    AuMoinsEgale,
    ExerciceEcoule,
    ALExpirationDuMandat,
    /// Un autre dont le texte dit de meme.
    Ni,
    /// Une decision dit pour qui le logiciel est fait.
    FaitPour,
    ParTant,
    /// « 50 ans et plus » : au moins ce qui le precede.
    EtPlus,
    /// « d * 0,529 ».
    FoisLaDistance,
    Plus,
    /// L'unite d'une colonne (« Plafond national (€) »).
    EnEuros,
    /// « âgés de seize à dix-sept ans ».
    LesAges,
    UnJour,
    UnMois,
    UnAn,
    UneSemaine,
    LeSmicHoraire,
    NAyantPas,
    /// Plus de tant de salaries.
    Excede,
    /// Il n'en reste que la part qui suit.
    ReduitA,
    APartirDe,
    LePremierJourQuiSuit,
    /// Une fraction, par son nom.
    LaFraction(FractionDeTexte),
    /// Une part d'un mois, par son nom.
    LaPartDUnMois(FractionDeTexte),
    UneAnnee,
    /// Un mois de l'annee, par son nom.
    MoisDe,
    Jusqu,
    EnMultipliant,
    EnDivisant,
    ExigibleLe,
    /// Une decision nomme ceux dont elle n'applique pas les regles.
    UneReglePropreA,
    NeLAppliquePas,
}

/// Tant de parts sur tant.
const fn sur(numerateur: u32, denominateur: u32) -> FractionDeTexte {
    match std::num::NonZeroU32::new(denominateur) {
        Some(d) => FractionDeTexte::de_texte(numerateur, d),
        None => panic!("une fraction sur zero"),
    }
}

const REGLES: &[(Regle, &[&str])] = &[
    (Regle::LaFraction(sur(1, 2)), &["moitié"]),
    (Regle::LaFraction(sur(1, 1)), &["totalité, sur"]),
    (Regle::LaPartDUnMois(sur(1, 4)), &["un quart de mois"]),
    (Regle::LaPartDUnMois(sur(1, 3)), &["un tiers de mois"]),
    (Regle::LaPartDUnMois(sur(1, 2)), &["un demi-mois"]),
    (Regle::LaPartDUnMois(sur(3, 2)), &["un mois et demi"]),
    (Regle::APartirDe, &["à partir de", "à partir du"]),
    (Regle::LePremierJourQuiSuit, &["premier jour qui suit", "premier jour"]),
    (Regle::UneAnnee, &["une année d'ancienneté", "durée d'une année"]),
    (Regle::Pour, &["concerne les"]),
    (Regle::Si, &["si", "s'il", "s'ils", "s'il s'agit d'un", "s'il s'agit de", "s'il avait"]),
    (Regle::Depasse, &["dépasse", "dépassant", "excédant"]),
    (Regle::DansLaLimiteDe, &["dans la limite de", "dans la limite du", "dans la limite d'un", "dans la limite des", "n'excède pas", "n'excédant pas", "sans excéder", "dans la limite d'une", "n'excèdent pas", "au plus égale à", "limitée à la", "égale ou inférieure à", "inférieure ou égale à", "≤", "limitée à", "limité à", "sans que le cumul des sommes n'excède"]),
    (Regle::EgaleAu, &["égale au", "identique à"]),
    (Regle::AuDelaDe, &["excéder", "dépasser", "à plus de", "depuis plus de", "plus de", "supérieur à", "supérieur au", "supérieure au", "supérieure à la", "supérieure à", "au-delà de la", "au-delà de", "au-delà du", ">"]),
    (Regle::Non, &["non", "autres que les", "autres que ceux", "autres que celles"]),
    (Regle::Entre, &["compris entre", "comprise entre"]),
    (Regle::EntreDeux, &["entre"]),
    (Regle::Et, &["et", "mais"]),
    (Regle::EtQue, &["et que"]),
    (Regle::PourLAssietteDe, &["pour le calcul de l'assiette de la"]),
    (Regle::EnEuros, &["€"]),
    (Regle::FoisLaDistance, &["d *"]),
    (Regle::Plus, &["+"]),
    (Regle::Fois, &["fois", "x", "*", "multiplié par", "multipliée par"]),
    (Regle::Vaut, &["plafond fixé à", "montant égal à", "égale au montant", "égal au montant", "équivalent de", "équivalent à", "équivalentes à", "soit"]),
    (Regle::ACompterDu, &["à compter du", "cette baisse entre en vigueur au", "pour les salaires à compter du", "rémunérations versées a compter du", "datedebutvalidite", "valeur au", "courant à compter du", "A compter du", "A partir du"]),
    (Regle::Au, &["au"]),
    (Regle::AuLieuDe, &["au lieu de"]),
    (Regle::Reparti, &["réparti entre l'"]),
    (Regle::JusquAu, &["jusqu'au", "datefinvalidite"]),
    (Regle::PourLaPeriode, &["pour la période du"]),
    (Regle::PourLesAnnees, &["pour les salaires de", "pour les années"]),
    (Regle::TauxSansSigne, &["taux"]),
    (Regle::PatronaleSeule, &["part patronale uniquement"]),
    (Regle::Colonne(ColonneDeTaux::Prevoyance), &["prévoyance"]),
    (Regle::Colonne(ColonneDeTaux::FondsPourLaSante), &["fonds collectif du spectacle pour la santé"]),
    (Regle::Colonne(ColonneDeTaux::Total), &["total"]),
    (Regle::ColonneQuiNomme, &["organisation patronale", "source", "bloc", "rubrique", "rubriques", "libellé"]),
    (Regle::Colonne(ColonneDeTaux::Legal), &["taux légal"]),
    (Regle::Colonne(ColonneDeTaux::Conventionnel), &["taux conventionnel"]),
    (Regle::Numero, &["section", "cch", "numerogrp", "changement", "tableau n°", "échelon", "jorf n°"]),
    (Regle::DuPresent, &["premier alinéa du présent"]),
    (Regle::VerseAuMoins, &["verse au moins les contributions suivantes"]),
    (Regle::ReduitDe, &["est réduit de", "sont réduits de", "réduite de"]),
    (Regle::ARaisonDe, &["sont fixés à raison de"]),
    (Regle::TauxPlein, &["des taux du régime général des salariés", "des taux applicables aux salariés"]),
    (Regle::AHauteurDe, &["est, à hauteur de", "à hauteur de", "à hauteur d'"]),
    (
        Regle::EstDeduite,
        &["admise en déduction du montant brut des sommes payées et des avantages en nature ou en argent accordés, ou du bénéfice imposable, au titre desquels la contribution a été acquittée"],
    ),
    (Regle::ALaChargeDe, &["à la charge de", "à la charge des", "à la charge du", "due par"]),
    (Regle::DansCeCas, &["dans ce cas"]),
    (Regle::TauxModule, &["taux modulé"]),
    (Regle::Sauf, &["sauf", "sauf en cas de", "sauf en cas d'", "hors cas de", "à l'exception", "à l'exception du", "à l'exception des", "hors", "en dehors du cadre d'un", "en dehors de la", "à l'exception de", "autres que ceux qui appartiennent à des", "à l'exclusion des"]),
    (Regle::SaufCette(PartDeLaRemuneration::HorsDeLAssiette), &["ceux mentionnés au ii de l'article l. 242-1"]),
    (Regle::SaufCette(PartDeLaRemuneration::IndemnitesDeMandat), &["indemnités perçues à l'occasion d'un mandat ou d'une fonction élective"]),
    (Regle::FixeParDecret, &["n'excèdent pas un montant, fixé par décret, qui ne peut être inférieur à"]),
    (Regle::LeMontantLaisseAuDecret, &["le montant prévu à l'article"]),
    (Regle::LeSmic, &["salaire minimum de croissance", "salaire minimum interprofessionnel de croissance", "SMIC"]),
    (Regle::ApplicableAu, &["applicable au"]),
    (Regle::LesPlafondsDe, &["les valeurs du plafond de la sécurité sociale pour"]),
    (Regle::En, &["en"]),
    (Regle::Annuel, &["annuel", "annuelle", "annuelles", "à l'année"]),
    (Regle::RevenusDeRemplacement, &["pour les revenus mentionnés au ii de l'article l. 136-8 du même code"]),
    (Regle::PreleveeAuTauxDe, &["lorsqu'elle est prélevée au taux de"]),
    (Regle::Dit(Cas::DuChampDeLaReduction), &["dont l'employeur entre dans le champ d'application du ii de l'article l. 241-13", "mentionnés au ii de l'article l. 241-13"]),
    (Regle::MemeAssiette, &["cette contribution a la même assiette que les", "de la même assiette que celle de la"]),
    (Regle::MoinsDe, &["<", "moins de", "moins d'", "en dessous de"]),
    (Regle::LesAutres, &["pour les autres"]),
    (Regle::Dit(Cas::EnCdd), &["des titulaires d'un contrat à durée déterminée"]),
    (Regle::Dit(Cas::EnCddDUsage), &["au titre des cdd visés à l'article l. 1242-2 3° du code du travail cdd dits d'usage"]),
    (Regle::Exclut(Cas::Saisonnier), &["excepté pour les emplois à caractère saisonnier"]),
    (Regle::DUneDureeAuPlus, &["d'une durée inférieure ou égale à"]),
    (Regle::Dit(Cas::Intermittent), &["fixées par la présente annexe", "mentionnés au 2° de l'article l. 5422-9 du code du travail", "intermittents du spectacle visés à l'article l. 5424-20 du code du travail"]),
    (Regle::Dit(Cas::NonResident), &["toutefois, pour les personnes mentionnées à l'article l. 131-9"]),
    (Regle::Dit(Cas::AvecUnComite), &["dans les entreprises au sein desquelles a été créé un comité social et économique conventionnel (tel que défini à l'article iii. 2.1)"]),
    (Regle::Dit(Cas::Technicien), &["techniciens"]),
    (Regle::Dit(Cas::Permanent), &["permanents", "permanent"]),
    (Regle::Dit(Cas::Adherent), &["selon adhésion syndicale"]),
    (Regle::AuMoins, &[">=", "supérieure ou égale à", "d'au moins", "au moins", "au minimum", "supérieur ou égal à", "égale ou supérieure à"]),
    (Regle::Lorsque, &["en cas de", "en cas d'", "lorsque", "lorsqu'", "dès que", "quand", "lorsque l'employeur est en mesure d'établir que", "dès lors que", "dès lors qu'", "pour les cas de", "en cas d'application de", "en cas d'application du"]),
    (Regle::Ou, &["ou", "et/ou", "soit que", "soit qu'", "soit avoir"]),
    (Regle::Empeche, &["empêché de regagner", "les conditions de travail lui interdisent de regagner"]),
    (Regle::Contraint, &["contraint de prendre", "l'obligent à prendre", "le conduisent à prendre", "conduisent le salarié à prendre"]),
    (Regle::YContraint, &["l'y conduisent"]),
    (Regle::NonDemontre, &["qu'il n'est pas démontré que"]),
    (Regle::SiNonDemontre, &["s'il n'est pas établi que"]),
    (Regle::LimitePrevuePour, &["c'est la limite d'exonération prévue pour les"]),
    (Regle::Cause, &["les circonstances", "les usages de la profession", "que les usages de la profession"]),
    (Regle::EnRaisonDe, &["en raison de"]),
    (Regle::TellesQue, &["telles que"]),
    (Regle::CelleCi, &["cette indemnité", "cette dernière", "ces indemnités", "elles"]),
    (Regle::SAgissantDe, &["s'agissant des", "concernant les"]),
    (Regle::LeMontantPrevu, &["le montant prévu au", "au taux prévu au", "employeurs soumis au"]),
    (Regle::PourUneDuree, &["pour une durée ne pouvant dépasser", "pour une durée maximale de"]),
    (Regle::ParRepas, &["par repas"]),
    (Regle::ParJour, &["par jour"]),
    (Regle::Renvoi, &["article", "articles", "cet article", "art"]),
    (Regle::TexteNumerote, &["décret n°", "loi n°", "ordonnance n°"]),
    (Regle::PrevuPar, &["prévu à l'article", "prévue à l'article", "prévu par l'article", "règlement général annexé à la convention du 15/11/2024 relative à l'assurance chômage, art"]),
    (
        Regle::ToutLePersonnel,
        &["des personnels intermittents, techniciens et artistes, et des personnels permanents desdites entreprises", "aux personnels visés à l'article 1er des entreprises concernées", "perçus par les salariés des professions non agricoles et agricoles"],
    ),
    (Regle::LeBut, &["destinée au financement", "par l'intermédiaire de", "aux établissements destinataires", "pour les dépenses imputées", "pour permettre", "pour prendre en compte les frais liés", "pour ne rien", "afin de", "en vue de", "en vue d'", "notamment en raison de", "en particulier", "comme l'", "comme dans"]),
    (Regle::QuelQueSoit, &["quels que soient", "indépendamment de", "quel que soit", "quelle que soit", "quelle qu'ait été"]),
    (Regle::SousReserve, &["sous réserve des dispositions de", "sous réserve de l'application des", "sous réserve des dispositions prévues à", "sous réserve de"]),
    (Regle::Nie, &["pas d'application", "n'est pas", "n'est plus", "ne sont pas", "sans"]),
    (Regle::Ne, &["ne", "n'"]),
    (Regle::AuProrata, &["au prorata de", "au prorata du", "proportionnellement au", "à due proportion", "réduits à due proportion", "proportionnelle à", "à proportion du", "à proportion de", "soit proratisé", "proratisée", "proratisées", "au prorata", "proratisation", "selon le rapport entre"]),
    (Regle::CompteTenuDe, &["compte tenu de"]),
    (Regle::RapporteA, &["rapportée à", "rapportée au"]),
    (Regle::Divise, &["/", "÷", "divisée par", "divisées"]),
    (Regle::ACompterDeLAnnee, &["à compter de l'année"]),
    (Regle::DeLAnnee, &["année", "années", "de finances pour", "montants pour", "soit pour"]),
    (Regle::InferieurA, &["à un montant inférieur", "en deçà de", "inférieures à", "inférieures au", "inférieur à", "inférieure à", "inférieur au", "inférieure au", "inférieure aux"]),
    (Regle::Maximale, &["maximale", "maximal", "maximum", "limite", "inférieures ou égales à"]),
    (Regle::Minimale, &["minimale", "minimal", "durée minimale de"]),
    (Regle::SurUnePeriodeDe, &["sur une période de", "sur une période quelconque de", "pour une période quelconque de"]),
    (Regle::Consequence, &["de telle sorte que", "de sorte que"]),
    (Regle::NEst, &["n'est"]),
    (Regle::QueSi, &["que si"]),
    (Regle::Effet(seuils::Effet::Assujetti), &["assujettis", "assujetties", "soumises", "appliquent", "doivent", "redevables de la", "redevables", "assujetti", "assujettie", "soumis"]),
    (Regle::Effet(seuils::Effet::Exonere), &["exonérées", "exonérée", "exonérés", "exonérée fiscalement", "affranchis"]),
    (Regle::Effet(seuils::Effet::OuvreDroit), &["ouvre droit", "ouvrant droit"]),
    (Regle::Effet(seuils::Effet::Obligatoire), &["obligatoire"]),
    (Regle::Effet(seuils::Effet::Renouvele), &["renouvelée"]),
    (Regle::LeSien, &["sa"]),
    (Regle::Atteint, &["atteint", "dépassé"]),
    (Regle::Pendant, &["depuis", "pendant", "pendant au moins", "durant"]),
    (Regle::EluPour, &["élus pour"]),
    (Regle::PrisEnCompte, &["pris en compte", "prise en compte", "prises en compte", "entre pas en compte"]),
    (Regle::Effectue, &["effectué", "effectuée", "effectués", "effectuées", "réalisés", "réalisées", "effectuer", "effectuez", "accompli"]),
    (Regle::MoisSuivant, &["mois suivant", "M+1"]),
    (Regle::AuCoursDuMemeMois, &["au cours du même mois que"]),
    (Regle::AuPlusTard, &["au plus tard"]),
    (Regle::DansLesAutresCas, &["dans les autres cas", "dans tous les autres cas", "aux autres personnes"]),
    (Regle::Dispose, &["disposent"]),
    (Regle::YCompris, &["y compris"]),
    (Regle::SousReserveQue, &["sous réserve des dispositions suivantes", "sous réserve que", "à condition que", "à condition"]),
    (Regle::AuMoinsEgale, &["au moins égale à", "au moins égal aux"]),
    (Regle::ExerciceEcoule, &["au cours de l'exercice écoulé"]),
    (Regle::ALExpirationDuMandat, &["a l'expiration du mandat"]),
    (Regle::Ni, &["ni"]),
    (Regle::FaitPour, &["le logiciel est fait pour des"]),
    (Regle::UneReglePropreA, &["quand un texte dit une règle propre à"]),
    (Regle::NeLAppliquePas, &["il la lit et ne l'applique pas"]),
    (Regle::ParTant, &["à raison d'", "à raison de"]),
    (Regle::LesAges, &["âgés de", "âgé de"]),
    (Regle::EtPlus, &["et plus"]),
    (Regle::UnJour, &["un jour"]),
    (Regle::UnMois, &["un mois"]),
    (Regle::UnAn, &["un an"]),
    (Regle::UneSemaine, &["une semaine"]),
    (Regle::LeSmicHoraire, &["salaire horaire minimum de croissance", "salaire horaire minimum de croissance brut", "taux horaire du salaire minimum interprofessionnel de croissance", "SMIC horaire brut", "SMIC_H_METROP"]),
    (Regle::NAyantPas, &["n'ayant pas", "n'ayant"]),
    (Regle::Excede, &["excède"]),
    (Regle::ReduitA, &["réduits à"]),
    (Regle::MoisDe, &["mois de", "mois d'"]),
    (Regle::Seulement, &["seules"]),
    (Regle::Jusqu, &["jusqu'à"]),
    (Regle::EnMultipliant, &["en multipliant"]),
    (Regle::EnDivisant, &["en divisant"]),
    (Regle::ExigibleLe, &["exigible le"]),
    (Regle::LaisseDeCote, &["il laisse de côté ce qui ne concerne que les personnes de cette liste cette liste"]),
];

#[derive(Debug, Clone, PartialEq)]
enum Lu {
    Mot(MotDeLaPaie),
    Calcule(MotCalcule),
    Pour(Pour),
    Qui(Qui),
    Public(NomDePublic),
    DesFrais(frais::MotDesFrais),
    DesSeuils(seuils::MotDesSeuils),
    Cas(Cas, bool),
    /// Le nombre de salaries de l'entreprise.
    Effectif,
    Regle(Regle),
    Nombre(Coefficient),
    Taux(Taux),
    Points(Taux),
    Montant(Montant),
    Kilometres(Kilometres),
    Mois(NombreDeMois),
    /// Pendant tout ce temps, sans interruption.
    Pendant(Duree<EnMois>),
    EluPour(Duree<EnMois>),
    JourDuMois(JourDUnMois),
    JourDeLAnnee(JourDUneAnnee),
    /// Ce mois-la, une somme doit etre payee.
    Exigible(MoisDeLAnnee),
    Jour(Jour),
    /// Du premier jour au dernier.
    Periode(Jour, Jour),
    Article(String),
    /// L'article qui institue ce que la phrase vient de nommer.
    PrevuPar(String),
    JusquAu(Jour),
    SmicDu(Jour),
    Annee(Annee),
    PlafondsDe(Annee),
    /// Le montant que cet article laisse au decret.
    LaisseAuDecret(String),
    /// Ce que dit cet alinea de l'article nomme ensuite.
    DeLAlinea(Coefficient),
    /// Ce dont un texte dit la mesure.
    Notion(crate::mots::NomDeNotion),
    Temps(TempsDit),
    Rang(RangDit),
    Fraction(FractionDeTexte),
    /// Ce par quoi un texte divise (« 1/91,25 »).
    Diviseur(Coefficient),
    /// Des jours de conge, avec leur demi-jour.
    JoursOuvrables(JoursOuvrables),
    DernieresPaies(DernieresPaies),
    /// Une part d'un mois (« un quart de mois »).
    PartDeMois(FractionDeTexte),
    /// Un code que le texte cite, et son libelle (« 043 - rupture conventionnelle »).
    Code(String, String),
    /// Une rubrique de la norme (« S21.G00.62.002 »).
    Rubrique(String),
    Heure(HeureDuJour),
    MoisDeLAnnee(MoisDeLAnnee),
    /// Un mois et son annee (« octobre 2027 »).
    MoisCivil(socle::mois::Mois),
    /// D'un age a l'autre, tous deux compris.
    Ages(Ages),
    PlusDeSalaries(Effectif),
}

/// TANT DE FOIS LE PLAFOND.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Plafonds(Coefficient);

/// SUR QUOI UN TAUX SE PREND, tel que son texte le dit.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum AssietteLue {
    #[default]
    NonDite,
    TouteLaRemuneration,
    PartExclue,
    ContributionsDePrevoyance,
    Une(Tranche),
}

impl std::fmt::Display for AssietteLue {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            AssietteLue::NonDite => f.write_str("(assiette non dite)"),
            AssietteLue::TouteLaRemuneration => f.write_str("de la rémunération"),
            AssietteLue::PartExclue => f.write_str("de la part de l'indemnité exclue des cotisations"),
            AssietteLue::ContributionsDePrevoyance => f.write_str("des contributions de prévoyance de l'employeur"),
            AssietteLue::Une(t) => {
                f.write_str("de la rémunération")?;
                if let Some(Plafonds(n)) = t.au_dela_de {
                    write!(f, " au-delà de {} plafond(s)", socle::texte::virgule(n))?;
                }
                write!(f, " dans la limite de {} plafond(s)", socle::texte::virgule(t.dans_la_limite_de.0))
            }
        }
    }
}

/// UNE PART DE LA REMUNERATION, qu'un texte nomme pour la laisser hors de son calcul.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartDeLaRemuneration {
    /// Ce que la loi exclut de l'assiette des cotisations.
    HorsDeLAssiette,
    IndemnitesDeMandat,
}

/// TANT DE FOIS LE SMIC, celui d'un jour ou celui qu'un article calcule.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Smics {
    fois: Coefficient,
    du: Option<Jour>,
}

/// CE QUE LA LOI LAISSE AU DECRET : un montant entre ces bornes.
#[derive(Debug, Clone, PartialEq)]
struct Bornes {
    au_moins: Vec<Smics>,
    au_plus: Smics,
}

impl Bornes {
    /// Le decret s'y tient-il ? Une borne au SMIC d'un jour ne se verifie pas.
    fn tiennent(&self, decret: Smics) -> bool {
        let calcule = |s: &&Smics| s.du.is_none();
        self.au_moins.iter().filter(calcule).all(|s| decret.fois >= s.fois) && Some(&self.au_plus).filter(calcule).is_none_or(|s| decret.fois <= s.fois)
    }
}

/// LE CALCUL QU'UNE PHRASE DIT, tel que la grammaire l'a lu.
#[derive(Debug, Clone, PartialEq)]
pub struct Calcul {
    /// Elle ne vaut que pour les cadres.
    cadres: bool,
    /// Si la remuneration le depasse.
    si_depasse: Option<Plafonds>,
    au_dela_de: Option<Plafonds>,
    dans_la_limite_de: Plafonds,
    /// Ce qu'il ne prend pas.
    pub sauf: Vec<PartDeLaRemuneration>,
}

/// UN CALCUL, AU TAUX QUE SA PHRASE DIT.
#[derive(Debug, Clone, PartialEq)]
pub struct AuTaux {
    pub assiette: Calcul,
    pub taux: Taux,
}

impl AuTaux {
    /// Ce que le taux donne de cette part.
    pub fn de_la_part(&self, part: Montant) -> Montant {
        part * self.taux.en_coefficient()
    }
}

impl Calcul {
    /// Vaut-il pour ce salarie ?
    pub fn vaut_pour(&self, cadre: Cadre) -> bool {
        cadre.vraie() || !self.cadres
    }

    /// CE QU'IL DONNE d'une remuneration, `tant_de_fois` disant ce que valent tant de plafonds.
    pub fn de(&self, remuneration: Montant, tant_de_fois: &dyn Fn(Coefficient) -> Montant) -> Montant {
        if self.si_depasse.is_some_and(|p| remuneration <= tant_de_fois(p.0)) {
            return Montant::ZERO;
        }
        let limitee = remuneration.min(tant_de_fois(self.dans_la_limite_de.0));
        match self.au_dela_de {
            Some(p) => Montant::ZERO.max(limitee - tant_de_fois(p.0)),
            None => limitee,
        }
    }

    /// Ce qu'il donne sous ce plafond.
    pub fn sous(&self, remuneration: Montant, plafond: socle::grandeurs::PlafondDeLaSecuriteSociale) -> Montant {
        self.de(remuneration, &|n| plafond.montant() * n)
    }

    fn tranche(&self) -> Tranche {
        Tranche { au_dela_de: self.au_dela_de, dans_la_limite_de: self.dans_la_limite_de }
    }

    /// Le nombre de plafonds qui le limite.
    pub fn plafonds(&self) -> Coefficient {
        self.dans_la_limite_de.0
    }
}

/// UNE TRANCHE DE LA REMUNERATION.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tranche {
    au_dela_de: Option<Plafonds>,
    dans_la_limite_de: Plafonds,
}

/// LES TRANCHES QUE LE VOCABULAIRE DEFINIT.
#[derive(Debug, Clone, Copy)]
struct Tranches {
    la_1: Tranche,
    la_2: Tranche,
    la_2_de_la_prevoyance: Tranche,
    les_deux: Tranche,
    du_chomage: Tranche,
}

impl Tranches {
    fn lue(&self, sur: Sur) -> AssietteLue {
        match sur {
            Sur::TouteLaRemuneration => AssietteLue::TouteLaRemuneration,
            Sur::NonDite => AssietteLue::NonDite,
            Sur::PartExclue => AssietteLue::PartExclue,
            Sur::ContributionsDePrevoyance => AssietteLue::ContributionsDePrevoyance,
            Sur::Tranche1 => AssietteLue::Une(self.la_1),
            Sur::Tranche2 => AssietteLue::Une(self.la_2),
            Sur::Tranche2DeLaPrevoyance => AssietteLue::Une(self.la_2_de_la_prevoyance),
            Sur::Tranches1Et2 => AssietteLue::Une(self.les_deux),
            Sur::AssietteDuChomage => AssietteLue::Une(self.du_chomage),
        }
    }

    fn dite(&self, lue: AssietteLue) -> Option<Sur> {
        [Sur::TouteLaRemuneration, Sur::NonDite, Sur::PartExclue, Sur::ContributionsDePrevoyance, Sur::Tranche1, Sur::Tranche2, Sur::Tranche2DeLaPrevoyance, Sur::Tranches1Et2, Sur::AssietteDuChomage].into_iter().find(|s| self.lue(*s) == lue)
    }
}

/// UN FAIT DONT UNE COTISATION DEPEND.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cas {
    MoinsDe(Effectif),
    EnCdd,
    EnCddDUsage,
    Saisonnier,
    DUneDureeAuPlus(NombreDeMois),
    Cadre,
    Intermittent,
    Permanent,
    Artiste,
    Technicien,
    ArtisteOuTechnicien,
    /// D'une organisation patronale.
    Adherent,
    /// Elle a un comite social et economique conventionnel.
    AvecUnComite,
    /// L'employeur a droit a la reduction generale.
    DuChampDeLaReduction,
    /// La remuneration ne depasse pas tant de fois le SMIC de ce jour.
    AuPlusTantDeSmic(Coefficient, Option<Jour>),
    NonResident,
    Apprenti,
    AssujettiALaTaxeSurLesSalaires,
    /// Elle a un comite social et economique.
    AvecUnCse,
    /// Elle verse a ses activites sociales au moins ce que l'article demande.
    VerseAutantAuxActivites,
}

impl Cas {
    fn effectif(self) -> Option<Borne<Effectif>> {
        match self {
            Cas::MoinsDe(n) => Some(Borne::moins_de(n)),
            _ => None,
        }
    }

    fn en_smic(self) -> Option<Coefficient> {
        match self {
            Cas::AuPlusTantDeSmic(n, _) => Some(n),
            _ => None,
        }
    }

    /// Un fait de plus parmi ceux d'une phrase ; aucun quand elle a dit le contraire. Deux metiers font l'un ou l'autre.
    fn ajoute(self, vrai: bool, faits: &mut Faits<Cas>) -> Option<()> {
        let autre = match self {
            Cas::Artiste => Some(Cas::Technicien),
            Cas::Technicien => Some(Cas::Artiste),
            _ => None,
        };
        let deux = autre.is_some_and(|a| faits.remove(&a).is_some() || faits.contains_key(&Cas::ArtisteOuTechnicien));
        faits.insert(if deux { Cas::ArtisteOuTechnicien } else { self }, vrai).is_none_or(|dit| dit == vrai).then_some(())
    }
}

impl std::fmt::Display for Cas {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Cas::MoinsDe(n) => write!(f, "moins de {} salariés", socle::texte::virgule(*n)),
            Cas::EnCdd => f.write_str("contrat à durée déterminée"),
            Cas::EnCddDUsage => f.write_str("contrat à durée déterminée d'usage"),
            Cas::Saisonnier => f.write_str("emploi saisonnier"),
            Cas::DUneDureeAuPlus(n) => write!(f, "durée de {} mois au plus", socle::texte::virgule(*n)),
            Cas::Cadre => f.write_str("cadre"),
            Cas::Intermittent => f.write_str("intermittent"),
            Cas::Permanent => f.write_str("permanent"),
            Cas::Artiste => f.write_str("artiste"),
            Cas::Technicien => f.write_str("technicien"),
            Cas::ArtisteOuTechnicien => f.write_str("artiste ou technicien"),
            Cas::Adherent => f.write_str("compagnie adhérente d'une organisation patronale"),
            Cas::AvecUnComite => f.write_str("comité social et économique conventionnel"),
            Cas::DuChampDeLaReduction => f.write_str("employeur dans le champ de la réduction générale"),
            Cas::AuPlusTantDeSmic(n, jour) => {
                write!(f, "revenus d'au plus {} fois le SMIC", socle::texte::virgule(*n))?;
                match jour {
                    Some(j) => write!(f, " du {}", j.jj_mm_aaaa()),
                    None => Ok(()),
                }
            }
            Cas::NonResident => f.write_str("domicile fiscal hors de France"),
            Cas::Apprenti => f.write_str("apprenti"),
            Cas::AssujettiALaTaxeSurLesSalaires => f.write_str("assujetti à la taxe sur les salaires"),
            Cas::AvecUnCse => f.write_str("comité social et économique"),
            Cas::VerseAutantAuxActivites => f.write_str("activités sociales au moins aussi financées"),
        }
    }
}

impl Part {
    fn formule(&self, a_compter_du: Option<Jour>) -> String {
        let mut faits = self.cas.clone();
        faits.extend(self.pour.map(Pour::cas));
        let mut dite = if faits.is_empty() { String::new() } else { format!("{} ALORS ", faits::si(&faits)) };
        if !self.preleves_au.is_empty() {
            let taux: Vec<String> = self.preleves_au.iter().map(|t| format!("{} %", socle::texte::virgule(*t))).collect();
            dite.push_str(&format!("SI [revenus de remplacement prélevés à {}] ALORS ", taux.join(" ou ")));
        }
        dite.push_str(if self.au_moins { "au moins " } else { "" });
        dite.push_str(&format!("{} % {}", socle::texte::virgule(self.taux), self.sur));
        dite.push_str(match self.qui {
            Some(Qui::Employeur) => ", employeur",
            Some(Qui::Salarie) => ", salarié",
            None => ", payeur non dit",
        });
        for (mot, jour) in [("à compter du", a_compter_du), ("jusqu'au", self.jusqu_au)] {
            dite.extend(jour.map(|j| format!(" {} {}", mot, j.jj_mm_aaaa())));
        }
        dite
    }
}

/// UNE PART D'UNE COTISATION : pour qui, sur quoi, a la charge de qui, a quel taux.
#[derive(Debug, Clone)]
struct Part {
    cas: Faits<Cas>,
    pour: Option<Pour>,
    colonne: Option<ColonneDeTaux>,
    sur: AssietteLue,
    qui: Option<Qui>,
    /// Sur les seuls revenus de remplacement preleves a l'un de ces taux.
    preleves_au: Vec<Taux>,
    taux: Taux,
    au_moins: bool,
    /// Le dernier jour que son texte lui donne.
    jusqu_au: Option<Jour>,
    source: Fondement,
}

/// UNE COTISATION TELLE QUE SES TEXTES LA DISENT A COMPTER D'UN JOUR.
#[derive(Debug, Clone)]
struct Version {
    a_compter_du: Option<Jour>,
    parts: Vec<Part>,
}

impl Version {
    fn dates(&self) -> SesDates {
        let derniers = self.parts.iter().map(|p| p.jusqu_au).collect::<Option<Vec<Jour>>>();
        SesDates::du_au(self.a_compter_du, derniers.and_then(|d| d.into_iter().max()))
    }

    /// Un texte qui ne change que l'unique taux d'une cotisation lui laisse ses assiettes.
    fn garde_l_assiette_de(&mut self, avant: &Version) -> R<()> {
        let [neuve] = &self.parts[..] else { return Ok(()) };
        let du_meme = |p: &Part| p.sur != AssietteLue::NonDite && (&p.cas, p.pour, p.colonne, p.qui, &p.preleves_au) == (&neuve.cas, neuve.pour, neuve.colonne, neuve.qui, &neuve.preleves_au);
        let un_seul_taux = avant.parts.windows(2).all(|deux| matches!(deux, [a, b] if a.taux == b.taux));
        if neuve.sur != AssietteLue::NonDite || avant.parts.is_empty() || !un_seul_taux || !avant.parts.iter().all(du_meme) {
            return Ok(());
        }
        let gardees = avant.parts.iter().map(|p| {
            let source = Fondement::reunis(vec![&neuve.source, &p.source]).ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?;
            Ok(Part { sur: p.sur, source, ..neuve.clone() })
        });
        self.parts = gardees.collect::<R<_>>()?;
        Ok(())
    }
}

/// UNE COTISATION, TELLE QUE SES TEXTES LA DISENT.
#[derive(Debug, Clone)]
pub struct Cotisation {
    versions: Vec<Version>,
    /// Ses textes disent les points dont une autre se reduit.
    points: bool,
}

/// LA PART QU'UN TAUX DESIGNE.
#[derive(Debug, Clone, Copy)]
pub struct PartDesignee {
    pub pour: Option<Pour>,
    pub colonne: Option<ColonneDeTaux>,
    /// Laquelle, quand les textes en disent plusieurs.
    pub sur: Option<Sur>,
    pub qui: Option<Qui>,
    /// Sur un revenu de remplacement preleve a ce taux.
    pub prelevee_au: Option<Taux>,
}

/// UN TAUX QU'UN TEXTE DIT, sur quoi il porte, et ce texte.
#[derive(Debug, Clone)]
pub struct TauxLu {
    taux: Taux,
    sur: Sur,
    source: Fondement,
}

impl TauxLu {
    pub fn taux(&self) -> Taux {
        self.taux
    }

    pub fn sur(&self) -> Sur {
        self.sur
    }

    pub fn source(&self) -> &Fondement {
        &self.source
    }
}

/// LES CALCULS QUE LES PHRASES DU VOCABULAIRE DISENT.
#[derive(Debug)]
pub struct Calculs {
    pub tranche_1: Calcul,
    pub tranche_2: Calcul,
    pub tranche_2_de_la_prevoyance: Calcul,
    pub tranches_1_et_2: Calcul,
    pub contribution_d_equilibre_technique: Calcul,
    pub apec: Calcul,
    pub assiette_du_chomage: Calcul,
    pub abattement_de_la_csg: AuTaux,
    tranches: Tranches,
    cotisations: BTreeMap<(NomDeCotisation, NomDeDefinition), Cotisation>,
    retraite: BTreeMap<(NomDeTableau, NomDeCotisation), Cotisation>,
    /// L'effectif sous lequel une cotisation change.
    seuils: BTreeMap<NomDeCotisation, SeuilDEffectif>,
    /// La part des taux du regime general que paie un artiste.
    pub tarif_des_artistes: TauxLu,
    limites_des_frais: frais::Limites,
    pub effectifs: seuils::Effectifs,
    pub arrondis: arrondis::Arrondis,
    pub mesures: mesures::Mesures,
    pub taxe_sur_les_salaires: taxe_sur_les_salaires::TaxeSurLesSalaires,
    pub retenue_des_non_residents: mesures::RetenueDesNonResidents,
    reductions_de_la_loi: Vec<reduction_generale::ReductionDeLaLoi>,
    revenus_de_remplacement: RevenusDeRemplacement,
    /// Les buts que ses phrases disent, lus et laisses de cote.
    pub buts: BTreeSet<String>,
}

impl Calculs {
    /// LE TAUX DE CETTE PART au jour `jour` ; aucun avant que ses textes ne la disent.
    pub fn taux(&self, cotisation: &NomDeCotisation, definition: &NomDeDefinition, part: PartDesignee, jour: Jour) -> R<Option<TauxLu>> {
        self.part(self.cotisations.get(&(cotisation.clone(), definition.clone())), cotisation, part, jour)
    }

    /// Le taux de cette part, dans un tableau de la retraite complementaire.
    pub fn taux_du_tableau(&self, tableau: &NomDeTableau, cotisation: &NomDeCotisation, part: PartDesignee, jour: Jour) -> R<Option<TauxLu>> {
        self.part(self.retraite.get(&(tableau.clone(), cotisation.clone())), cotisation, part, jour)
    }

    /// CETTE COTISATION EST-ELLE DUE POUR CE CONTRAT, selon les conditions que sa phrase dit ?
    pub fn due_pour_le_contrat(&self, cotisation: &NomDeCotisation, definition: &NomDeDefinition, motif: crate::natures::MotifDeRecours, contrat: &socle::date::PeriodeOuverte) -> R<bool> {
        use crate::natures::MotifDeRecours as M;
        let parts = self.cotisations.get(&(cotisation.clone(), definition.clone())).into_iter().flat_map(|c| c.versions.iter().flat_map(|v| &v.parts));
        let mut conditions = parts.flat_map(|p| &p.cas).peekable();
        if conditions.peek().is_none() {
            return Err(socle::refus!("La phrase de cette cotisation ne dit aucune condition : {} ({}).", cotisation, definition));
        }
        // Le bareme ne porte cette cotisation que pour les intermittents.
        for (cas, vrai) in conditions.filter(|(cas, _)| **cas != Cas::Intermittent) {
            let tient = match (cas, contrat.fin()) {
                (Cas::EnCddDUsage, _) => motif == M::ContratDUsage,
                (Cas::Saisonnier, _) => motif == M::Saisonnier,
                (Cas::DUneDureeAuPlus(mois), Some(fin)) => Borne::au_plus(mois.en_mois_entiers().map_err(|_| socle::refus!("La phrase de cette cotisation ne dit pas des mois entiers : {}.", cas))?).retient_du_au(&contrat.debut(), &fin)?,
                (Cas::DUneDureeAuPlus(_), None) => false,
                _ => return Err(socle::refus!("Le contrat ne dit pas cette condition : {}.", cas)),
            };
            if tient != *vrai {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// L'EFFECTIF SOUS LEQUEL CETTE COTISATION CHANGE, tel que ses phrases le disent.
    pub fn seuil_d_effectif(&self, cotisation: &NomDeCotisation) -> R<&SeuilDEffectif> {
        self.seuils.get(cotisation).ok_or_else(|| socle::refus!("Aucune phrase de cette cotisation ne dit d'effectif : {}.", cotisation))
    }

    /// A COMBIEN DE SMIC S'ARRETE CETTE DEFINITION, et le texte qui le dit.
    pub fn revenus_en_smic(&self, cotisation: &NomDeCotisation, definition: &NomDeDefinition) -> R<(Coefficient, Fondement)> {
        let parts = self.cotisations.get(&(cotisation.clone(), definition.clone())).into_iter().flat_map(|c| c.versions.iter().flat_map(|v| v.parts.iter()));
        let mut dits = parts.flat_map(|p| p.cas.iter().filter_map(|(cas, vrai)| cas.en_smic().filter(|_| *vrai)).map(|n| (n, p.source.clone())));
        match (dits.next(), dits.next()) {
            (Some(dit), None) => Ok(dit),
            _ => Err(socle::refus!("Les phrases de cette cotisation ne disent pas une limite en SMIC, et une seule : {} ({}).", cotisation, definition)),
        }
    }

    /// LES JOURS A COMPTER DESQUELS CETTE COTISATION CHANGE.
    pub fn jours(&self, cotisation: &NomDeCotisation, definition: &NomDeDefinition) -> Vec<Jour> {
        self.cotisations.get(&(cotisation.clone(), definition.clone())).into_iter().flat_map(|c| c.versions.iter().filter_map(|v| v.a_compter_du)).collect()
    }

    pub fn jours_du_tableau(&self, tableau: &NomDeTableau, cotisation: &NomDeCotisation) -> Vec<Jour> {
        self.retraite.get(&(tableau.clone(), cotisation.clone())).into_iter().flat_map(|c| c.versions.iter().filter_map(|v| v.a_compter_du)).collect()
    }

    /// Cette definition dit-elle des points dont une autre se reduit ?
    pub fn dit_des_points(&self, cotisation: &NomDeCotisation, definition: &NomDeDefinition) -> bool {
        self.cotisations.get(&(cotisation.clone(), definition.clone())).is_some_and(|c| c.points)
    }

    /// LE DERNIER JOUR QUE CES TEXTES DONNENT AU TAUX QU'ILS DISENT ; aucun quand ils n'en donnent pas.
    pub fn dernier_jour(&self, textes: &Fondement) -> Option<Jour> {
        let parts = || self.cotisations.values().chain(self.retraite.values()).flat_map(|c| c.versions.iter().flat_map(|v| v.parts.iter()));
        let de = |s: &&Source| parts().filter(|p| p.source.sources().contains(s)).map(|p| p.jusqu_au).collect::<Option<Vec<Jour>>>()?.into_iter().max();
        textes.sources().iter().filter_map(de).min()
    }

    /// LES CONDITIONS QUE LA GRAMMAIRE A LUES dans les phrases des cotisations, et leurs taux.
    pub fn formules_des_cotisations(&self) -> Vec<String> {
        let des_tableaux = self.retraite.iter().map(|((_, nom), c)| (nom, c));
        let parts = self.cotisations.iter().map(|((nom, _), c)| (nom, c)).chain(des_tableaux).flat_map(|(nom, c)| c.versions.iter().flat_map(move |v| v.parts.iter().map(move |p| (nom, v, p))));
        parts.map(|(nom, v, p)| format!("{} : {}", nom, p.formule(v.a_compter_du))).collect()
    }

    fn part(&self, dite: Option<&Cotisation>, nom: &NomDeCotisation, part: PartDesignee, jour: Jour) -> R<Option<TauxLu>> {
        let c = dite.ok_or_else(|| socle::refus!("Le vocabulaire n'a pas cette cotisation : {}.", nom))?;
        let Some(EnVigueur { valeur: v, .. }) = au_jour(c.versions.iter().map(|v| (v.dates(), v)), jour)? else {
            return Ok(None);
        };
        let prelevee = |p: &&Part| match part.prelevee_au {
            Some(taux) => p.preleves_au.contains(&taux),
            None => p.preleves_au.is_empty(),
        };
        let mut siennes = v.parts.iter().filter(prelevee).filter(|p| p.pour == part.pour && p.colonne == part.colonne && part.sur.is_none_or(|s| p.sur == self.tranches.lue(s)) && p.qui == part.qui);
        match (siennes.next(), siennes.next()) {
            (Some(p), None) => Ok(Some(TauxLu { taux: p.taux, sur: self.tranches.dite(p.sur).ok_or_else(|| socle::refus!("Aucune tranche connue n'est l'assiette de cette cotisation ({}, {:?}).", nom, p.sur))?, source: p.source.clone() })),
            _ => Err(socle::refus!("Les textes d'une cotisation ne disent pas cette part ({}, {:?}).", nom, part)),
        }
    }
}

pub fn calculs() -> R<Arc<Calculs>> {
    static CACHE: OnceLock<Arc<Calculs>> = OnceLock::new();
    if let Some(c) = CACHE.get() {
        return Ok(c.clone());
    }
    let mots = mots()?;
    let l = Lecteur::de(&mots);
    l.ecarter(&mots.publics_ecartes)?;
    let tranche_1 = l.calcul(MotCalcule::Tranche1, &mots.tranche_1.source)?;
    let tranche_2 = l.calcul(MotCalcule::Tranche2, &mots.tranche_2.retraite_complementaire)?;
    let tranche_2_de_la_prevoyance = l.calcul(MotCalcule::Tranche2, &mots.tranche_2.prevoyance)?;
    let tranches_1_et_2 = l.calcul(MotCalcule::Tranches1Et2, &mots.tranches_1_et_2.source)?;
    let assiette_du_chomage = l.calcul(MotCalcule::AssietteDuChomage, &mots.assiette_du_chomage.source)?;
    l.lire_les_plafonds(&mots.valeurs_du_plafond)?;
    let tranches = *l.tranches.get_or_init(|| Tranches {
        la_1: tranche_1.tranche(),
        la_2: tranche_2.tranche(),
        la_2_de_la_prevoyance: tranche_2_de_la_prevoyance.tranche(),
        les_deux: tranches_1_et_2.tranche(),
        du_chomage: assiette_du_chomage.tranche(),
    });
    let mut fautes: Vec<String> = Vec::new();
    let mut cotisations = BTreeMap::new();
    for (nom, c) in &mots.cotisations {
        for (definition, textes) in &c.taux {
            match l.cotisation(nom, c, textes) {
                Ok(dite) => drop(cotisations.insert((nom.clone(), definition.clone()), dite)),
                Err(e) => fautes.push(e.phrase),
            }
        }
    }
    let mut retraite = BTreeMap::new();
    for (tableau, textes) in &mots.tableaux_de_la_retraite {
        match l.tableau(textes) {
            Ok(dites) => retraite.extend(dites.into_iter().map(|(cotisation, dite)| ((tableau.clone(), cotisation), dite))),
            Err(e) => fautes.push(e.phrase),
        }
    }
    if !fautes.is_empty() {
        return Err(socle::refus!("{}", fautes.join("\n")));
    }
    let seuils = seuils_d_effectif(&cotisations)?;
    let (effectifs, mesures) = (l.effectifs()?, l.mesures()?);
    let par_manquant = &mesures.travailleurs_handicapes.par_manquant;
    if par_manquant.depuis != effectifs.travailleurs_handicapes.effectif.nombre() {
        return Err(socle::refus!("La contribution des travailleurs handicapés se chiffre dès {} salariés, et elle se doit dès {}.", socle::texte::virgule(par_manquant.depuis), socle::texte::virgule(effectifs.travailleurs_handicapes.effectif.nombre())));
    }
    let premieres_tranches = l.premieres_tranches(&mots.premieres_tranches)?;
    let c = Calculs {
        tranche_1,
        tranche_2,
        tranche_2_de_la_prevoyance,
        tranches_1_et_2,
        contribution_d_equilibre_technique: l.assiette(&CET)?,
        apec: l.assiette(&APEC)?,
        assiette_du_chomage,
        abattement_de_la_csg: l.au_taux(MotCalcule::AbattementDeLaCsg, &mots.abattement_de_la_csg.source)?,
        tranches,
        cotisations,
        retraite,
        seuils,
        tarif_des_artistes: l.tarif_des_artistes(&mots.tarif_des_artistes)?,
        limites_des_frais: l.limites_des_frais(&mots.limites_des_frais)?,
        effectifs,
        arrondis: l.arrondis()?,
        mesures,
        taxe_sur_les_salaires: l.taxe_sur_les_salaires(&premieres_tranches)?,
        retenue_des_non_residents: l.retenue_des_non_residents(&mots.retenue_des_non_residents, &premieres_tranches)?,
        reductions_de_la_loi: l.reductions_de_la_loi()?,
        revenus_de_remplacement: l.revenus_de_remplacement(&mots.revenus_de_remplacement)?,
        buts: BTreeSet::new(),
    };
    l.chaque_facon_sert()?;
    let c = Arc::new(Calculs { buts: l.buts.into_inner(), ..c });
    Ok(CACHE.get_or_init(|| c).clone())
}

/// L'effectif sous lequel chaque cotisation change ; une cotisation n'en dit qu'un.
fn seuils_d_effectif(cotisations: &BTreeMap<(NomDeCotisation, NomDeDefinition), Cotisation>) -> R<BTreeMap<NomDeCotisation, SeuilDEffectif>> {
    let mut seuils: BTreeMap<NomDeCotisation, SeuilDEffectif> = BTreeMap::new();
    for ((nom, _), c) in cotisations {
        for part in c.versions.iter().flat_map(|v| v.parts.iter()) {
            for effectif in part.cas.iter().filter_map(|(cas, vrai)| cas.effectif().filter(|_| *vrai)) {
                let seuil = SeuilDEffectif { effectif, source: part.source.clone() };
                if seuils.entry(nom.clone()).or_insert(seuil).effectif != effectif {
                    return Err(socle::refus!("Les textes d'une cotisation disent deux seuils d'effectif ({}).", nom));
                }
            }
        }
    }
    Ok(seuils)
}

pub const FORMATION_PROFESSIONNELLE: NomDeCotisation = NomDeCotisation::du_moteur("formation_professionnelle");
pub const FNAS: NomDeCotisation = NomDeCotisation::du_moteur("fonds_national_d_activites_sociales");
const CET: NomDeCotisation = NomDeCotisation::du_moteur("contribution_d_equilibre_technique");
const APEC: NomDeCotisation = NomDeCotisation::du_moteur("apec");
const EMPLOYEUR_PRIVE: NomDePublic = NomDePublic::du_moteur("employeur_prive");
const EMPLOYEUR_PUBLIC: NomDePublic = NomDePublic::du_moteur("employeur_public");
const CSG: NomDeCotisation = NomDeCotisation::du_moteur("contribution_sociale_generalisee");
const CAISSE_D_ASSURANCE_VIEILLESSE: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("caisse_d_assurance_vieillesse");
const HORS_TAXES: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("hors_taxes");
const TOUTES_TAXES: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("toutes_taxes");
const OU: Lu = Lu::Regle(Regle::Ou);
const AVANTAGE: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("avantage");
const AFFILIATION: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("affiliation");
const CONTRIBUTIONS_DE_PREVOYANCE: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("contributions_de_prevoyance");
const PERSONNE_PHYSIQUE: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("personne_physique");
const IMPOT_SUR_LE_REVENU: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("impot_sur_le_revenu");
const RUPTURE_CONVENTIONNELLE: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("rupture_conventionnelle");
const MISE_A_LA_RETRAITE: crate::mots::NomDeNotion = crate::mots::NomDeNotion::du_moteur("mise_a_la_retraite");

/// CE QUE LE LECTEUR COMPREND D'UN MORCEAU DE PHRASE.
#[derive(Debug, Clone)]
pub struct MorceauLu {
    pub mots: String,
    /// Rien : ces mots se lisent, et ne changent pas le calcul.
    pub sens: Option<String>,
    pub connu: bool,
}

/// COMMENT CETTE PHRASE SE LIT DEJA, mot a mot, ses mots inconnus compris.
pub fn comment_se_lit(texte: &str) -> R<Vec<MorceauLu>> {
    let mots = mots()?;
    let l = Lecteur::de(&mots);
    let ecrits: Vec<String> = mots_des_passages(texte).ok_or_else(|| socle::refus!("Une rangée de ce texte n'a pas les colonnes de son en-tête."))?.into_iter().map(|(m, _)| m).collect();
    let (mut reste, mut lus) = (&ecrits[..], Vec::new());
    while !reste.is_empty() {
        let (sens, connu, suite) = match l.un_pas(reste) {
            Ok((lu, suite)) => (lu.map(|lu| format!("{:?}", lu)), true, suite),
            Err(quoi) => (Some(quoi), false, &reste[1..]),
        };
        lus.push(MorceauLu { mots: reste[..reste.len() - suite.len()].join(" "), sens, connu });
        reste = suite;
    }
    Ok(lus)
}

struct Lecteur<'a> {
    facons: Vec<(Vec<String>, Lu)>,
    mots: &'a Vocabulaire,
    servies: RefCell<BTreeSet<Vec<String>>>,
    tranches: OnceCell<Tranches>,
    /// Le plafond des annees dont un texte dit la limite en euros.
    plafonds: OnceCell<BTreeMap<Annee, Montant>>,
    /// Ce qu'une decision ecarte.
    ecartes: OnceCell<Vec<Lu>>,
    /// Les buts que les phrases disent, et qui ne comptent pas.
    buts: RefCell<BTreeSet<String>>,
}

impl<'a> Lecteur<'a> {
    fn de(mots: &'a Vocabulaire) -> Lecteur<'a> {
        let vocabulaire: [(&Facons, Lu); 15] = [
            (&mots.effectif.facons, Lu::Effectif),
            (&mots.remuneration.facons, Lu::Mot(MotDeLaPaie::Remuneration)),
            (&mots.plafond.facons, Lu::Mot(MotDeLaPaie::Plafond)),
            (&mots.cadre.facons, Lu::Pour(Pour::Cadre)),
            (&mots.intermittent.facons, Lu::Pour(Pour::Intermittent)),
            (&mots.tranche_1.facons, Lu::Calcule(MotCalcule::Tranche1)),
            (&mots.tranche_2.facons, Lu::Calcule(MotCalcule::Tranche2)),
            (&mots.tranches_1_et_2.facons, Lu::Calcule(MotCalcule::Tranches1Et2)),
            (&mots.assiette_du_chomage.facons, Lu::Calcule(MotCalcule::AssietteDuChomage)),
            (&mots.abattement_de_la_csg.facons, Lu::Calcule(MotCalcule::AbattementDeLaCsg)),
            (&mots.employeur.facons, Lu::Qui(Qui::Employeur)),
            (&mots.salarie.facons, Lu::Qui(Qui::Salarie)),
            (&mots.artiste_du_spectacle.facons, Lu::Cas(Cas::Artiste, true)),
            (&mots.apprenti.facons, Lu::Cas(Cas::Apprenti, true)),
            (&mots.assujetti_a_la_taxe_sur_les_salaires.facons, Lu::Cas(Cas::AssujettiALaTaxeSurLesSalaires, true)),
        ];
        let des_cotisations = mots.cotisations.iter().map(|(nom, c)| (&c.facons, Lu::Calcule(MotCalcule::Cotisation(nom.clone()))));
        let des_frais = frais::mots_des_frais(mots).into_iter().map(|(m, lu)| (&m.facons, Lu::DesFrais(lu)));
        let des_seuils = seuils::mots_des_seuils(mots).into_iter().map(|(m, lu)| (&m.facons, Lu::DesSeuils(lu)));
        let des_notions = mots.notions.iter().map(|(nom, n)| (&n.facons, Lu::Notion(nom.clone())));
        let des_publics = mots.publics.iter().map(|(nom, m)| (&m.facons, Lu::Public(nom.clone())));
        let du_vocabulaire = vocabulaire.into_iter().chain(des_cotisations).chain(des_frais).chain(des_seuils).chain(des_publics).chain(des_notions).flat_map(|(f, lu)| f.toutes().iter().map(move |f| (en_mots(f), lu.clone())));
        let des_arrondis = arrondis::REGLES_DES_ARRONDIS.iter().flat_map(|(m, f)| f.iter().map(|f| (en_mots(f), Lu::Regle(Regle::DesArrondis(*m)))));
        let de_la_taxe = taxe_sur_les_salaires::REGLES_DE_LA_TAXE.iter().flat_map(|(m, f)| f.iter().map(|f| (en_mots(f), Lu::Regle(Regle::DeLaTaxe(*m)))));
        let des_regles = REGLES.iter().flat_map(|(r, f)| f.iter().map(|f| (en_mots(f), Lu::Regle(*r))));
        let sans_effet = mots.choix_de_sens.values().flat_map(MotsSeuls::tous).chain(mots.locutions.toutes()).chain(mots.noms_des_textes.toutes()).map(|m| (en_mots(m), Lu::Regle(Regle::SansEffet)));
        let heure_supplementaire = en_mots(mots.heure_supplementaire.mot.as_str());
        let au_pluriel = heure_supplementaire.iter().map(|m| format!("{}s", m)).collect();
        let autrement = mots.heure_supplementaire.autrement.toutes().iter().map(|f| en_mots(f));
        let des_heures_supplementaires = [heure_supplementaire, au_pluriel].into_iter().chain(autrement).map(|f| (f, Lu::DesSeuils(seuils::MotDesSeuils::HeureSupplementaire)));
        let mut facons: Vec<_> = du_vocabulaire.chain(des_heures_supplementaires).chain(des_regles).chain(des_arrondis).chain(de_la_taxe).chain(sans_effet).collect();
        facons.sort_by_key(|(f, _)| std::cmp::Reverse(f.len()));
        Lecteur { facons, mots, servies: RefCell::new(BTreeSet::new()), tranches: OnceCell::new(), plafonds: OnceCell::new(), ecartes: OnceCell::new(), buts: RefCell::new(BTreeSet::new()) }
    }

    /// CE QU'UNE DECISION ECARTE : les mots qu'elle nomme se lisent dans les textes, et n'y comptent pas.
    fn ecarter(&self, decision: &Fondement) -> R<()> {
        let mut ecartes = Vec::new();
        for s in decision.sources() {
            match &self.lire(s)?[..] {
                [Lu::Regle(Regle::LaisseDeCote), nommes @ .., Lu::Public(dernier)] if nommes.iter().all(|l| matches!(l, Lu::Public(_) | Lu::Regle(Regle::Et))) => {
                    ecartes.extend(nommes.iter().filter(|l| matches!(l, Lu::Public(_))).cloned().chain([Lu::Public(dernier.clone())]));
                }
                [Lu::Regle(Regle::FaitPour), Lu::Public(prive), Lu::Regle(Regle::UneReglePropreA), nommes @ .., Lu::Regle(Regle::NeLAppliquePas)] if *prive == EMPLOYEUR_PRIVE && nommes.iter().all(|l| matches!(l, Lu::Public(_) | Lu::Regle(Regle::Ou))) => {
                    ecartes.extend(nommes.iter().filter(|l| matches!(l, Lu::Public(_))).cloned().chain([Lu::Public(EMPLOYEUR_PUBLIC)]));
                }
                _ => return Err(self.faute(s, "elle ne dit pas qui elle laisse de côté")),
            }
        }
        self.ecartes.get_or_init(|| ecartes);
        Ok(())
    }

    /// LE PLAFOND ANNUEL DE CHAQUE ANNEE que ces textes disent.
    fn lire_les_plafonds(&self, textes: &Fondement) -> R<()> {
        let mut plafonds = BTreeMap::new();
        for s in textes.sources() {
            match self.lire(s)?[..] {
                [Lu::PlafondsDe(annee), Lu::Regle(Regle::Annuel), Lu::Montant(m)] => drop(plafonds.insert(annee, m)),
                _ => return Err(self.faute(s, "elle ne dit pas le plafond d'une année")),
            }
        }
        self.plafonds.get_or_init(|| plafonds);
        Ok(())
    }

    /// LE CALCUL DU MOT `mot`, qui n'a pas de taux.
    fn calcul(&self, mot: MotCalcule, textes: &Fondement) -> R<Calcul> {
        match self.dit(&mot, textes)? {
            (assiette, None) => Ok(assiette),
            (_, Some(_)) => Err(socle::refus!("Le texte d'une assiette dit un taux ({:?}).", mot)),
        }
    }

    /// LE CALCUL DU MOT `mot`, et son taux.
    fn au_taux(&self, mot: MotCalcule, textes: &Fondement) -> R<AuTaux> {
        match self.dit(&mot, textes)? {
            (assiette, Some(taux)) => Ok(AuTaux { assiette, taux }),
            (_, None) => Err(socle::refus!("Le texte d'un taux n'en dit pas ({:?}).", mot)),
        }
    }

    /// Ce que chacun des textes du mot `mot` dit de meme.
    fn dit(&self, mot: &MotCalcule, textes: &Fondement) -> R<(Calcul, Option<Taux>)> {
        let mut dit: Option<(Calcul, Option<Taux>)> = None;
        for s in textes.sources() {
            let lu = self.phrase(s)?.definitions()?.iter().find_map(|d| d.du_mot(mot)).ok_or_else(|| self.faute(s, "elle définit un autre mot"))?;
            match &dit {
                // Un texte qui ne dit pas d'exception n'en contredit aucune.
                Some((c, t)) if (&Calcul { sauf: lu.0.sauf.clone(), ..c.clone() }, t) != (&lu.0, &lu.1) || !(c.sauf.is_empty() || lu.0.sauf.is_empty() || c.sauf == lu.0.sauf) => {
                    return Err(self.faute(s, "deux textes du même mot disent deux calculs"));
                }
                Some((c, _)) if !c.sauf.is_empty() => {}
                _ => dit = Some(lu),
            }
        }
        dit.ok_or_else(|| socle::fichiers::absent("le texte d'un mot"))
    }

    /// SUR QUOI PORTE CETTE COTISATION, telle que son texte la definit.
    fn assiette(&self, nom: &NomDeCotisation) -> R<Calcul> {
        let texte = self.mots.cotisations.get(nom).and_then(|c| c.assiette.as_ref());
        self.calcul(MotCalcule::Cotisation(nom.clone()), texte.ok_or_else(|| socle::fichiers::absent("le texte d'une assiette"))?)
    }

    /// LA COTISATION `nom` : ses textes la disent ensemble, ceux qui ont un jour a compter de lui.
    fn cotisation(&self, nom: &NomDeCotisation, c: &UneCotisation, textes: &Fondement) -> R<Cotisation> {
        let textes = self.rediges(textes)?;
        let mut dites: Vec<(Vec<&Source>, CotisationDite)> = Vec::new();
        for s in &textes.dits {
            for mut d in self.phrase(s)?.cotisation(nom, c)? {
                if d.quand == Quand::Toujours {
                    d.quand = de_sa_date(s);
                }
                if d.les_autres {
                    d.cas = self.les_autres_que(nom, c, s)?;
                }
                dites.push((vec![s], d));
            }
        }
        for (remplacement, jour, [s, effet]) in &textes.remplaces {
            let mut neuves = Vec::new();
            for (sources, d) in dites.iter_mut().filter(|(sources, _)| sources.iter().any(|s| est_de_l_article(s, &remplacement.article))) {
                if let Some(mut neuve) = d.remplacee(remplacement) {
                    neuve.quand = Quand::ACompterDu(*jour);
                    if d.quand == Quand::Toujours {
                        d.quand = Quand::Avant;
                    }
                    neuves.push(([&sources[..], &[*s, *effet]].concat(), neuve));
                }
            }
            let taux_dits: Vec<Lu> = dites.iter().flat_map(|(_, d)| &d.taux).map(|t| Lu::Taux(*t)).collect();
            if neuves.is_empty() || !remplacement.valeurs.iter().all(|(avant, _)| taux_dits.contains(avant)) {
                return Err(self.faute(s, "aucun texte ne dit le taux qu'elle remplace"));
            }
            dites.append(&mut neuves);
        }
        let points = dites.iter().any(|(_, d)| d.points);
        let versions = jours(dites.iter().map(|(_, d)| d.quand)).into_iter().map(|a_compter_du| {
            let siennes: Vec<_> = dites.iter().filter(|(_, d)| d.quand.vaut_a_compter_du(a_compter_du)).collect();
            let mut ensemble = CotisationDite::default();
            for (sources, d) in &siennes {
                ensemble.joindre(d).ok_or_else(|| match sources[..] {
                    [s, ..] => self.faute(s, "deux textes du même mot disent deux calculs"),
                    [] => socle::fichiers::absent("le texte d'une cotisation"),
                })?;
            }
            ensemble.selon_le_decret().ok_or_else(|| socle::refus!("Le décret ne fixe pas le montant que la loi lui laisse ({}).", nom))?;
            let mut sources: Vec<Source> = Vec::new();
            for s in siennes.iter().flat_map(|(s, _)| s) {
                if !sources.contains(s) {
                    sources.push((*s).clone());
                }
            }
            let mut parts = ensemble.parts(&Fondement::de(sources.into())).ok_or_else(|| socle::refus!("Les textes d'une cotisation ne disent pas tous ses taux ({}).", nom))?;
            if let Some(texte) = &c.assiette {
                let sur = AssietteLue::Une(self.assiette(nom)?.tranche());
                for p in parts.iter_mut().filter(|p| p.sur == AssietteLue::NonDite) {
                    p.source = Fondement::reunis(vec![&p.source, texte]).ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?;
                    p.sur = sur;
                }
            }
            Ok(Version { a_compter_du, parts })
        });
        let mut versions = versions.collect::<R<Vec<Version>>>()?;
        for i in 1..versions.len() {
            let (avant, apres) = versions.split_at_mut(i);
            if let (Some(avant), Some(neuve)) = (avant.last(), apres.first_mut()) {
                neuve.garde_l_assiette_de(avant)?;
            }
        }
        if !points && versions.iter().flat_map(|v| &v.parts).any(|p| p.sur == AssietteLue::NonDite) {
            return Err(socle::refus!("Aucun texte ne dit sur quoi porte un taux de cette cotisation ({}).", nom));
        }
        Ok(Cotisation { versions, points })
    }

    /// CEUX DONT AUCUN AUTRE ALINEA DE L'ARTICLE NE PARLE.
    fn les_autres_que(&self, nom: &NomDeCotisation, c: &UneCotisation, s: &Source) -> R<Faits<Cas>> {
        let mut dits: Vec<Faits<Cas>> = Vec::new();
        for autre in c.taux.values().flat_map(Fondement::sources).filter(|a| *a != s && a.est_du_texte_de(s) && a.article_dit() == s.article_dit()) {
            for d in self.phrase(autre)?.cotisation(nom, c)? {
                if !d.pour.is_empty() {
                    return Err(self.faute(s, "elle parle des autres, et l'autre alinéa dit pour qui"));
                }
                dits.push(d.cas);
            }
        }
        match dits.iter().map(|cas| cas.iter().collect::<Vec<_>>()).collect::<Vec<_>>()[..] {
            [ref un] => match un[..] {
                [(cas, vrai)] => Ok(Faits::from([(*cas, !*vrai)])),
                _ => Err(self.faute(s, "elle parle des autres, et aucune condition ne dit lesquels")),
            },
            _ => Err(self.faute(s, "elle parle des autres, et aucune condition ne dit lesquels")),
        }
    }

    /// Sur quoi porte cette cotisation, dont une autre dit la meme assiette.
    fn assiettes_de(&self, nom: &NomDeCotisation) -> R<Vec<AssietteLue>> {
        let c = self.mots.cotisations.get(nom).ok_or_else(|| socle::fichiers::absent("une cotisation"))?;
        for textes in c.taux.values() {
            let dite = self.cotisation(nom, c, textes)?;
            if !dite.points {
                let mut sur: Vec<_> = dite.versions.iter().flat_map(|v| v.parts.iter().map(|p| p.sur)).collect();
                sur.dedup();
                if !sur.contains(&AssietteLue::NonDite) {
                    return Ok(sur);
                }
            }
        }
        Err(socle::fichiers::absent("l'assiette d'une cotisation"))
    }

    /// LES COTISATIONS D'UN TABLEAU DE LA RETRAITE COMPLEMENTAIRE.
    fn tableau(&self, textes: &Fondement) -> R<BTreeMap<NomDeCotisation, Cotisation>> {
        let mut dites: BTreeMap<NomDeCotisation, Vec<(Quand, Part)>> = BTreeMap::new();
        for s in textes.sources() {
            for (nom, part) in self.lignes_du_tableau(s)? {
                dites.entry(nom).or_default().push((de_sa_date(s), part));
            }
        }
        let en_versions = |dites: Vec<(Quand, Part)>| Cotisation {
            versions: jours(dites.iter().map(|(q, _)| *q))
                .into_iter()
                .map(|a_compter_du| Version { a_compter_du, parts: dites.iter().filter(|(q, _)| q.vaut_a_compter_du(a_compter_du)).map(|(_, p)| p.clone()).collect() })
                .collect(),
            points: false,
        };
        Ok(dites.into_iter().map(|(nom, d)| (nom, en_versions(d))).collect())
    }

    /// LES LIGNES D'UN TABLEAU : une cotisation, sa tranche, et chaque taux sous le nom de qui le paie.
    fn lignes_du_tableau(&self, s: &Source) -> R<Vec<(NomDeCotisation, Part)>> {
        let faute = || self.faute(s, "un de ses mots n'est pas à sa place");
        let lus = self.lire_et_ou(s)?;
        let premiere_ligne = lus.iter().position(|(l, _)| matches!(l, Lu::Calcule(MotCalcule::Cotisation(_))));
        let lus: Vec<_> = lus.into_iter().enumerate().filter(|(i, (l, _))| premiere_ligne.is_none_or(|p| *i < p) || *l != Lu::Regle(Regle::Et)).map(|(_, l)| l).collect();
        let cotisation = |(l, _): &(Lu, Range<usize>)| matches!(l, Lu::Calcule(MotCalcule::Cotisation(_)));
        let (titre, lignes) = lus.split_at(lus.iter().position(cotisation).ok_or_else(faute)?);
        let mut cas = Faits::new();
        let mut titre = titre.iter().map(|(l, _)| l);
        while let Some(lu) = titre.next() {
            let (dit, vrai) = match lu {
                Lu::Cas(dit, vrai) => (*dit, *vrai),
                Lu::Pour(p) => p.cas(),
                Lu::Regle(Regle::Et) => continue,
                Lu::Regle(Regle::Non) => match titre.next() {
                    Some(Lu::Pour(p)) => p.les_autres().cas(),
                    _ => return Err(faute()),
                },
                _ => return Err(faute()),
            };
            dit.ajoute(vrai, &mut cas).ok_or_else(faute)?;
        }
        let passages = passages(&s.citation);
        let premiere = passages.iter().find(|(_, p)| est_une_rangee_de_nombres(p)).map(|(debut, _)| *debut).ok_or_else(faute)?;
        let entete = s.citation.get(..premiere).ok_or_else(faute)?.trim_end_matches([' ', '\n', '[', '…', ']']);
        let mut parts = Vec::new();
        for ligne in lignes.chunk_by(|_, suivant| !cotisation(suivant)) {
            let [(Lu::Calcule(MotCalcule::Cotisation(nom)), ou), (Lu::Calcule(tranche), _), taux @ ..] = ligne else { return Err(faute()) };
            let sur = self.tranche(tranche, Some(QuelleTranche2::RetraiteComplementaire)).ok_or_else(faute)?;
            let (debut, rangee) = passages.iter().rfind(|(debut, _)| *debut < ou.end).ok_or_else(faute)?;
            let suit = if *debut == premiere { "\n".to_string() } else { format!(" {} ", COUPURE) };
            let source = Fondement::de(vec![s.au_passage(&format!("{}{}{}", entete, suit, rangee.trim()))?].into());
            for part in taux.chunks(2) {
                let [(Lu::Qui(qui), _), (Lu::Taux(taux), _)] = part else { return Err(faute()) };
                parts.push((nom.clone(), Part { cas: cas.clone(), pour: None, colonne: None, sur: AssietteLue::Une(sur), qui: Some(*qui), preleves_au: Vec::new(), taux: *taux, au_moins: false, jusqu_au: None, source: source.clone() }));
            }
        }
        Ok(parts)
    }

    /// La tranche que ce mot nomme.
    fn tranche(&self, mot: &MotCalcule, la_2: Option<QuelleTranche2>) -> Option<Tranche> {
        let t = self.tranches.get()?;
        match (mot, la_2) {
            (MotCalcule::Tranche1, _) => Some(t.la_1),
            (MotCalcule::Tranche2, Some(QuelleTranche2::RetraiteComplementaire)) => Some(t.la_2),
            (MotCalcule::Tranche2, Some(QuelleTranche2::Prevoyance)) => Some(t.la_2_de_la_prevoyance),
            (MotCalcule::Tranches1Et2, _) => Some(t.les_deux),
            (MotCalcule::AssietteDuChomage, _) => Some(t.du_chomage),
            _ => None,
        }
    }

    fn tarif_des_artistes(&self, textes: &Fondement) -> R<TauxLu> {
        self.taux_lu(textes, |lus| match lus {
            [cotisations @ .., Lu::Regle(Regle::ARaisonDe), Lu::Taux(t), Lu::Regle(Regle::TauxPlein)]
                if cotisations.iter().all(|l| matches!(l, Lu::Calcule(_) | Lu::Cas(Cas::Artiste, true) | Lu::Article(_) | Lu::Regle(Regle::Et))) => Some(*t),
            _ => None,
        })
    }

    /// Le taux que `trouve` lit dans chacun des textes, le meme dans tous.
    fn taux_lu(&self, textes: &Fondement, trouve: impl Fn(&[Lu]) -> Option<Taux>) -> R<TauxLu> {
        let mut dit = None;
        for s in textes.sources() {
            let taux = trouve(&self.lire(s)?).ok_or_else(|| self.faute(s, "un de ses mots n'est pas à sa place"))?;
            if dit.is_some_and(|d| d != taux) {
                return Err(self.faute(s, "deux textes du même mot disent deux taux"));
            }
            dit = Some(taux);
        }
        Ok(TauxLu { taux: dit.ok_or_else(|| socle::fichiers::absent("le texte d'un taux"))?, sur: Sur::NonDite, source: textes.clone() })
    }

    fn phrase<'b>(&'b self, source: &'b Source) -> R<Phrase<'b>> {
        Ok(Phrase { lecteur: self, source, reste: self.lire(source)?.into_iter().peekable() })
    }

    fn faute(&self, s: &Source, quoi: &str) -> socle::echec::Echec {
        socle::refus!("La grammaire ne lit pas cette phrase, {} : « {} » ({}).", quoi, &*s.citation, s.nom_a_lire())
    }

    fn lire(&self, s: &Source) -> R<Vec<Lu>> {
        Ok(self.lire_et_ou(s)?.into_iter().map(|(l, _)| l).collect())
    }

    /// LES MOTS DE LA PHRASE, tous connus, et ou elle les ecrit.
    fn lire_et_ou(&self, s: &Source) -> R<Vec<(Lu, Range<usize>)>> {
        let (mots, ou): (Vec<String>, Vec<Range<usize>>) = mots_des_passages(&s.citation).ok_or_else(|| self.faute(s, "une de ses rangées n'a pas les colonnes de son en-tête"))?.into_iter().unzip();
        let mut lus = Vec::new();
        let mut reste = &mots[..];
        while !reste.is_empty() {
            let depart = mots.len() - reste.len();
            if let Some((f, _)) = self.facons.iter().find(|(f, _)| reste.starts_with(f)).filter(|(_, lu)| *lu == Lu::Regle(Regle::LeBut)) {
                self.servies.borrow_mut().insert(f.clone());
                let debut = ou.get(depart).ok_or_else(|| self.faute(s, "un but ne se lit pas"))?.start;
                let fin = fin_de_la_proposition(&s.citation, debut);
                let dits = ou.iter().skip(depart).take_while(|o| o.start < fin).count();
                self.ne_compte_rien(&reste[f.len()..dits]).map_err(|quoi| self.faute(s, &quoi))?;
                self.buts.borrow_mut().extend(s.citation.get(debut..fin).map(|b| b.trim().to_string()));
                reste = &reste[dits..];
                continue;
            }
            if let Some((code, libelle, fin)) = ou.get(depart).and_then(|o| code_cite(&s.citation, o.start)) {
                lus.push((Lu::Code(code.to_string(), libelle.to_string()), ou[depart].start..fin));
                reste = &reste[ou.iter().skip(depart).take_while(|o| o.start < fin).count()..];
                continue;
            }
            // « avant 1999 ».
            if let ([.., avant], [annee, ..]) = (&mots[..depart], reste) {
                if let (true, Some((annee, _))) = (avant == "avant" && annee.len() == 4, annee_en_tete(reste)) {
                    lus.push((Lu::Annee(annee), ou[depart].clone()));
                    reste = &reste[1..];
                    continue;
                }
            }
            let (lu, suite) = self.un_pas(reste).map_err(|quoi| self.faute(s, &quoi))?;
            reste = suite;
            if let (Some(lu), Some(debut), Some(fin)) = (lu, ou.get(depart), ou.get(mots.len() - reste.len() - 1)) {
                lus.push((lu, debut.start..fin.end));
            }
        }
        for i in 1..lus.len() {
            if lus[i].0 == Lu::Regle(Regle::EtPlus) {
                lus[i].0 = Lu::Regle(Regle::AuMoins);
                lus.swap(i - 1, i);
            }
        }
        let Some(ecartes) = self.ecartes.get() else { return Ok(lus) };
        let ecarte = |l: &Lu| ecartes.contains(l);
        // « ni » un ecarte, « sauf » un ecarte : la proposition ne parle que de lui.
        let que_d_eux: Vec<Range<usize>> = lus
            .iter()
            .enumerate()
            .filter(|(_, (l, _))| matches!(l, Lu::Regle(Regle::Ni | Regle::Sauf)))
            .filter_map(|(i, (_, ou))| {
                let eux = lus[i + 1..].iter().take_while(|(l, _)| ecarte(l) || *l == Lu::Regle(Regle::Et)).filter(|(l, _)| ecarte(l));
                eux.last().map(|(_, dernier)| ou.start..fin_de_la_proposition(&s.citation, dernier.end))
            })
            .collect();
        lus.retain(|(_, ou)| !que_d_eux.iter().any(|p| p.contains(&ou.start)));
        for (i, _) in lus.iter().enumerate().filter(|(_, (l, _))| ecarte(l)) {
            if !a_cote_d_un_servi(&s.citation, &lus, i, &ecarte) {
                return Err(self.faute(s, "elle ne parle que de ceux que le logiciel écarte"));
            }
        }
        if lus.iter().any(|(l, _)| ecarte(l)) {
            let reserves: BTreeSet<usize> = lus.windows(2).enumerate().filter(|(_, d)| matches!(d, [(Lu::Regle(Regle::SousReserve), _), (l, _)] if ecarte(l))).map(|(i, _)| i).collect();
            lus = lus.into_iter().enumerate().filter(|(i, (l, _))| !ecarte(l) && !reserves.contains(i)).map(|(_, l)| l).collect();
        }
        Ok(lus)
    }

    /// Le mot, ou la suite de mots, par ou commence `reste` : ce qu'il dit, et ce qui le suit.
    fn un_pas<'b>(&self, reste: &'b [String]) -> Result<(Option<Lu>, &'b [String]), String> {
        if let Some((a, suite)) = article_seul(reste) {
            return Ok((Some(Lu::Article(a)), suite));
        }
        if let Some((rubrique, suite)) = rubrique_en_tete(reste) {
            return Ok((Some(Lu::Rubrique(rubrique)), suite));
        }
        if let Some((f, lu)) = self.facons.iter().find(|(f, _)| reste.starts_with(f)) {
            self.servies.borrow_mut().insert(f.clone());
            return self.apres_la_facon(lu, &reste[f.len()..]).map_err(str::to_string);
        }
        if est_un_paragraphe(reste) || reste.first().is_some_and(|m| est_un_numero_d_alinea(m)) {
            // « 1 er », tel qu'un PDF le rend.
            let dits = if reste.get(1).is_some_and(|m| m == "er") { 2 } else { 1 };
            return Ok((None, &reste[dits..]));
        }
        // « aux 2°, 3 et 5° de l'article ».
        if let [n, et, autre, ..] = reste {
            if et == "et" && est_un_numero_d_alinea(autre) && est_un_numero_d_alinea(&format!("{n}°")) {
                return Ok((None, &reste[1..]));
            }
        }
        un_nombre(reste).map(|(lu, suite)| (Some(lu), suite)).ok_or_else(|| format!("le mot « {} » n'est pas au dictionnaire", reste.iter().take(1).cloned().collect::<String>()))
    }

    /// CE QUE CE LIBELLE DIT, tous ses mots connus.
    fn libelle(&self, s: &Source, libelle: &str) -> R<Vec<Lu>> {
        let mots = en_mots(libelle);
        let (mut reste, mut lus) = (&mots[..], Vec::new());
        while !reste.is_empty() {
            let (lu, suite) = self.un_pas(reste).map_err(|quoi| self.faute(s, &quoi))?;
            lus.extend(lu);
            reste = suite;
        }
        Ok(lus)
    }

    /// Un but ne dit ni nombre qui compte, ni condition.
    fn ne_compte_rien(&self, but: &[String]) -> Result<(), String> {
        let mut reste = but;
        while let Some((premier, apres)) = reste.split_first() {
            let facon = self.facons.iter().find(|(f, _)| reste.starts_with(f));
            self.servies.borrow_mut().extend(facon.map(|(f, _)| f.clone()));
            let (lu, suite) = match facon {
                Some((f, Lu::Regle(Regle::SansEffet | Regle::Et | Regle::Ou))) => (None, &reste[f.len()..]),
                Some((f, lu)) => self.apres_la_facon(lu, &reste[f.len()..])?,
                None => suivi(un_nombre(reste), None, apres),
            };
            if !matches!(lu, None | Some(Lu::Qui(_) | Lu::Article(_) | Lu::PrevuPar(_) | Lu::Nombre(_) | Lu::Calcule(_) | Lu::Mot(_) | Lu::Notion(_))) {
                return Err(format!("le but qu'elle dit compte dans le calcul (« {} »)", premier));
            }
            reste = suite;
        }
        Ok(())
    }

    /// Une valeur suit-elle, les mots sans effet passes ?
    fn pose_une_valeur(&self, mut reste: &[String]) -> bool {
        loop {
            match self.un_pas(reste) {
                Ok((None, suite)) if !suite.is_empty() => reste = suite,
                Ok((Some(Lu::Mot(_) | Lu::Notion(_) | Lu::Qui(_)) | None, _)) | Err(_) => return false,
                Ok(_) => return true,
            }
        }
    }

    /// Ce que dit la facon `lu`, avec l'article, le jour ou le taux qui la suit.
    fn apres_la_facon<'b>(&self, lu: &Lu, reste: &'b [String]) -> Result<(Option<Lu>, &'b [String]), &'static str> {
        const JOUR: &str = "un jour ne se lit pas";
        const DUREE: &str = "une durée ne se lit pas";
        let Lu::Regle(regle) = lu else {
            return Ok((Some(lu.clone()), reste));
        };
        match regle {
            Regle::SansEffet | Regle::ToutLePersonnel => Ok((None, reste)),
            Regle::Renvoi => Ok(suivi(article_en_tete(reste).map(|(a, suite)| (Lu::Article(a), les_autres_articles(suite))), None, reste)),
            Regle::PrevuPar => article_en_tete(reste).map(|(a, suite)| (Some(Lu::PrevuPar(a)), suite)).ok_or("elle renvoie à un article qui ne se lit pas"),
            Regle::TexteNumerote => texte_numerote(reste).map(|suite| (None, suite)).ok_or("elle nomme un texte dont le numéro ou le jour ne se lit pas"),
            Regle::Au => Ok(suivi(jour_en_tete(reste).map(|(j, suite)| (Lu::Jour(j), suite)), None, reste)),
            // « à compter du premier jour d'absence ».
            Regle::ACompterDu if RangDit::en_tete(reste).is_some() => Ok((Some(Lu::Regle(Regle::AuMoins)), reste)),
            Regle::ACompterDu => jour_en_tete(reste).map(|(j, suite)| (Some(Lu::Jour(j)), suite)).ok_or(JOUR),
            // « jusqu'au soixantième mois ».
            Regle::JusquAu if RangDit::en_tete(reste).is_some() => Ok((Some(Lu::Regle(Regle::Jusqu)), reste)),
            Regle::JusquAu => jour_en_tete(reste).map(|(fin, suite)| (Some(Lu::JusquAu(fin)), suite)).ok_or(JOUR),
            Regle::PourLaPeriode => {
                let (debut, suite) = jour_en_tete(reste).ok_or(JOUR)?;
                let (fin, suite) = suite.split_first().filter(|(au, _)| *au == "au").and_then(|(_, fin)| jour_en_tete(fin)).ok_or(JOUR)?;
                Ok((Some(Lu::Periode(debut, fin)), suite))
            }
            // « pour les années jusqu'à dix ans ».
            Regle::PourLesAnnees if reste.first().is_some_and(|m| ["jusqu", "à"].contains(&m.as_str())) => Ok((None, reste)),
            Regle::PourLesAnnees => {
                let (annee, mut suite) = reste.split_first().ok_or(JOUR)?;
                let debut = socle::mois::jour_en_mots("1", "janvier", annee).ok_or(JOUR)?;
                let mut fin = debut.annee();
                while let [lie, apres @ ..] = suite {
                    let apres = match apres {
                        [de, apres @ ..] if de == "de" => apres,
                        _ => apres,
                    };
                    let Some((autre, apres)) = annee_en_tete(apres).filter(|_| lie == "et" || lie == "à") else { break };
                    fin = autre;
                    suite = apres;
                }
                Ok((Some(Lu::Periode(debut, fin.dernier_jour())), suite))
            }
            Regle::TauxSansSigne => match un_nombre(reste) {
                Some((Lu::Nombre(_), suite)) => {
                    let taux = socle::valeur_de_texte::nombre_en_tete::<Taux>(&reste.join(" ")).ok_or("un taux ne se lit pas")?.0;
                    Ok((Some(Lu::Taux(taux)), suite))
                }
                _ => Ok((None, reste)),
            },
            Regle::Ne => Ok((Some(Lu::Regle(if restreint(reste) { Regle::Seulement } else { Regle::Nie })), reste)),
            Regle::ACompterDeLAnnee => annee_en_tete(reste).map(|(a, suite)| (Some(Lu::Annee(a)), suite)).ok_or(JOUR),
            Regle::DeLAnnee => Ok(suivi(annee_en_tete(reste).map(|(a, suite)| (Lu::Annee(a), suite)), None, reste)),
            Regle::UnJour => Ok((Some(Lu::Temps(TempsDit::Jours(Duree::UN_JOUR))), reste)),
            Regle::UneSemaine => Ok((Some(Lu::Temps(TempsDit::Jours(Duree::UNE_SEMAINE))), reste)),
            Regle::UneAnnee => Ok((Some(Lu::Temps(TempsDit::Mois(Duree::UNE_ANNEE))), reste)),
            Regle::LaFraction(f) => Ok((Some(Lu::Fraction(*f)), reste)),
            Regle::UnAn => Ok((Some(Lu::Temps(TempsDit::Mois(Duree::UNE_ANNEE))), reste)),
            Regle::LaPartDUnMois(f) => Ok((Some(Lu::PartDeMois(*f)), reste)),
            Regle::APartirDe => Ok((self.pose_une_valeur(reste).then_some(Lu::Regle(Regle::AuMoins)), reste)),
            Regle::LePremierJourQuiSuit => RangDit::en_tete(&en_mots("premier jour")).map(|(rang, _)| (Some(Lu::Rang(rang)), reste)).ok_or(JOUR),
            Regle::UnMois => Ok((Some(Lu::Temps(TempsDit::Mois(Duree::UN_MOIS))), reste)),
            Regle::Excede => Ok(suivi(salaries_en_tete(reste).map(|(n, suite)| (Lu::PlusDeSalaries(n), suite)), Some(Lu::Regle(Regle::AuDelaDe)), reste)),
            Regle::MoisDe => {
                let (nom, suite) = reste.split_first().ok_or(JOUR)?;
                // « par mois de travail » : le mois qu'on compte.
                if let Some((mois, suite)) = mois_civil_en_tete(reste) {
                    return Ok((Some(Lu::MoisCivil(mois)), suite));
                }
                Ok(match mois_nomme(nom) {
                    Some(mois) => (Some(Lu::MoisDeLAnnee(mois)), suite),
                    None => (Some(mesures::notion("mois")), reste),
                })
            }
            // « exigible le 5 ou 15 mai ».
            Regle::ExigibleLe => {
                let jour = |mots: &'b [String]| Some(mots.split_first()?).filter(|(j, _)| j.chars().all(|c| c.is_ascii_digit())).map(|(_, suite)| suite);
                let mut suite = jour(reste).ok_or(JOUR)?;
                if let [ou, apres @ ..] = suite {
                    if ou == "ou" {
                        suite = jour(match apres {
                            [le, apres @ ..] if le == "le" => apres,
                            _ => apres,
                        })
                        .ok_or(JOUR)?;
                    }
                }
                let (nom, suite) = suite.split_first().ok_or(JOUR)?;
                Ok((Some(Lu::Exigible(mois_nomme(nom).ok_or(MOIS)?)), suite))
            }
            Regle::EntreDeux => {
                // « entre le dixième et le tiers ».
                let suite = reste.strip_prefix(&en_mots("le")[..]).filter(|suite| matches!(un_nombre(suite), Some((Lu::Fraction(_), _))));
                Ok(match suite {
                    Some(suite) => (Some(Lu::Regle(Regle::Entre)), suite),
                    None => (un_nombre(reste).map(|_| Lu::Regle(Regle::Entre)), reste),
                })
            }
            Regle::MoinsDe if reste.starts_with(&en_mots("une année")) || matches!(un_nombre(reste), Some((Lu::Taux(_) | Lu::Temps(_) | Lu::Mois(_), _))) => Ok((Some(Lu::Regle(Regle::InferieurA)), reste)),
            Regle::MoinsDe | Regle::AuMoins => {
                if *regle == Regle::AuMoins && (!matches!(un_nombre(reste), Some((Lu::Nombre(_), _))) || reste.starts_with(&en_mots("une semaine"))) {
                    return Ok((Some(Lu::Regle(Regle::AuMoins)), reste));
                }
                let (n, suite) = salaries_en_tete(reste).ok_or("un effectif se compte en salariés")?;
                Ok((Some(Lu::Cas(Cas::MoinsDe(n), *regle == Regle::MoinsDe)), suite))
            }
            Regle::LesAges => Ok(suivi(Ages::d_un_age_a_l_autre(reste).map(|(ages, suite)| (Lu::Ages(ages), suite)), Some(mesures::notion("age")), reste)),
            // « ne peut être inférieure ni au ... ni à ».
            Regle::DesArrondis(arrondis::MotDesArrondis::Vers(socle::arrondi::Vers::LeBas)) if reste.first().is_some_and(|m| m == "ni" || m == "la") => Ok((Some(Lu::Regle(Regle::InferieurA)), reste)),
            Regle::Pendant => Ok(suivi(duree_en_tete(reste).map(|(d, suite)| (Lu::Pendant(d), suite)), Some(Lu::Regle(Regle::Pendant)), reste)),
            Regle::EluPour => duree_en_tete(reste).map(|(d, suite)| (Some(Lu::EluPour(d)), suite)).ok_or(DUREE),
            Regle::Dit(cas) => Ok((Some(Lu::Cas(*cas, true)), reste)),
            Regle::Exclut(cas) => Ok((Some(Lu::Cas(*cas, false)), reste)),
            Regle::LeMontantLaisseAuDecret => article_en_tete(reste).map(|(a, suite)| (Some(Lu::LaisseAuDecret(a)), suite)).ok_or("elle renvoie à un article qui ne se lit pas"),
            Regle::LeMontantPrevu => {
                // « le montant prevu au dernier alinea » : il n'a pas de numero.
                if reste.first().is_some_and(|m| m == "dernier") {
                    return Ok((None, reste));
                }
                let (alinea, suite) = reste.split_first().filter(|(a, _)| est_un_numero_d_alinea(a)).ok_or("elle renvoie à un alinéa qui ne se lit pas")?;
                let (alinea, _) = socle::valeur_de_texte::nombre_en_tete::<Coefficient>(alinea).ok_or("elle renvoie à un alinéa qui ne se lit pas")?;
                Ok((Some(Lu::DeLAlinea(alinea)), suite))
            }
            Regle::EnEuros => match un_nombre(reste) {
                Some((Lu::Nombre(n), suite)) => Ok((Some(Lu::Montant(Montant::UN_EURO * n)), suite)),
                _ => Err("une colonne en euros ne dit pas son montant"),
            },
            Regle::Numero => match un_nombre(reste) {
                Some((Lu::Nombre(_), suite)) => Ok((None, suite)),
                _ => Err("un numéro ne se lit pas"),
            },
            Regle::DuPresent => match un_nombre(reste) {
                Some((Lu::Nombre(_), suite)) => Ok((None, suite)),
                _ => Ok((None, reste)),
            },
            Regle::ApplicableAu => Ok(suivi(jour_en_tete(reste).map(|(j, suite)| (Lu::SmicDu(j), suite)), None, reste)),
            Regle::En => Ok(suivi(annee_en_tete(reste).map(|(a, suite)| (Lu::Annee(a), suite)), None, reste)),
            Regle::LesPlafondsDe => annee_en_tete(reste).map(|(a, suite)| (Some(Lu::PlafondsDe(a)), suite)).ok_or(JOUR),
            Regle::DUneDureeAuPlus => match un_nombre(reste) {
                Some((Lu::Mois(n), suite)) => Ok((Some(Lu::Cas(Cas::DUneDureeAuPlus(n), true)), suite)),
                _ => Err("une durée se compte en mois"),
            },
            autre => Ok((Some(Lu::Regle(*autre)), reste)),
        }
    }

    /// CHAQUE FACON DU VOCABULAIRE EST CELLE D'UN TEXTE : une phrase lue, ou la definition du mot, l'emploie.
    fn chaque_facon_sert(&self) -> R<()> {
        let servies = self.servies.borrow();
        let m = self.mots;
        let mots = [&m.remuneration, &m.plafond, &m.cadre, &m.intermittent, &m.tranche_1, &m.effectif, &m.employeur, &m.salarie, &m.artiste_du_spectacle, &m.apprenti, &m.assujetti_a_la_taxe_sur_les_salaires].map(|m| (&m.facons, Some(&m.source)));
        let des_frais = frais::mots_des_frais(m).into_iter().map(|(m, _)| (&m.facons, Some(&m.source)));
        let des_seuils = seuils::mots_des_seuils(m).into_iter().map(|(m, _)| (&m.facons, Some(&m.source)));
        let mut inutiles = Vec::new();
        for (facons, texte) in mots.into_iter().chain(des_frais).chain(des_seuils).chain(m.publics.values().map(|m| (&m.facons, Some(&m.source)))).chain(m.cotisations.values().map(|c| (&c.facons, c.source.as_ref()))).chain(m.notions.values().map(|n| (&n.facons, None))).chain([(&m.heure_supplementaire.autrement, None)]) {
            for f in facons.toutes() {
                if !servies.contains(&en_mots(f)) && !texte.is_some_and(|t| t.citations().iter().any(|c| socle::valeur_de_texte::mots_dits_dans(c, f))) {
                    inutiles.push(f.clone());
                }
            }
        }
        let courants = m.choix_de_sens.values().flat_map(MotsSeuls::tous).chain(m.locutions.toutes()).chain(m.noms_des_textes.toutes());
        inutiles.extend(courants.filter(|f| !servies.contains(&en_mots(f))).cloned());
        match inutiles.is_empty() {
            true => Ok(()),
            false => Err(socle::refus!("Aucun texte ne dit : {}. Ces mots ne sont pas au dictionnaire.", inutiles.join(", "))),
        }
    }

    /// Cet article est-il d'un texte de cette cotisation, ou de la remuneration ?
    fn connait_l_article(&self, c: &UneCotisation, article: &str) -> bool {
        c.taux.values().chain(c.source.as_ref()).chain([&self.mots.remuneration.source]).any(|t| dit_l_article(t, article))
    }

    /// Cet article dit-il comment l'effectif se compte ?
    fn definit_l_effectif(&self, article: &str) -> bool {
        dit_l_article(&self.mots.effectif.source, article)
    }

    fn definit_la_remuneration(&self, article: &str) -> bool {
        dit_l_article(&self.mots.remuneration.source, article)
    }

    /// Cet article definit-il le plafond ?
    fn definit_le_plafond(&self, article: &str) -> bool {
        dit_l_article(&self.mots.plafond.source, article)
    }
}

/// Cet article est-il l'un de ces textes ?
fn dit_l_article(textes: &Fondement, article: &str) -> bool {
    textes.sources().iter().any(|s| est_de_l_article(s, article))
}

fn est_de_l_article(s: &Source, article: &str) -> bool {
    match &s.legifrance {
        Some(l) => l.article.texte() == article,
        None => s.article_dit().is_some_and(|a| a == article),
    }
}

/// QUAND UN TEXTE VAUT.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Quand {
    #[default]
    Toujours,
    Avant,
    ACompterDu(Jour),
}

impl Quand {
    fn vaut_a_compter_du(self, jour: Option<Jour>) -> bool {
        match self {
            Quand::Toujours => true,
            Quand::Avant => jour.is_none(),
            Quand::ACompterDu(j) => jour == Some(j),
        }
    }
}

/// Un texte date vaut a compter de son jour.
fn de_sa_date(s: &Source) -> Quand {
    match s.date {
        Some(d) => Quand::ACompterDu(d.jour()),
        None => Quand::Toujours,
    }
}

/// LES JOURS A COMPTER DESQUELS CES TEXTES VALENT, dans l'ordre.
fn jours(quand: impl Iterator<Item = Quand>) -> BTreeSet<Option<Jour>> {
    let mut jours: BTreeSet<Option<Jour>> = quand
        .filter_map(|q| match q {
            Quand::Toujours => None,
            Quand::Avant => Some(None),
            Quand::ACompterDu(j) => Some(Some(j)),
        })
        .collect();
    if jours.is_empty() {
        jours.insert(None);
    }
    jours
}

/// CE QU'UN TEXTE DIT D'UNE COTISATION : pour qui, sur quoi, qui paie, a quels taux ; un tableau en dit plusieurs, dans
/// l'ordre.
#[derive(Debug, Clone, Default)]
struct CotisationDite {
    quand: Quand,
    cas: Faits<Cas>,
    /// Il parle de ceux que les autres alineas ne disent pas.
    les_autres: bool,
    pour: Vec<Pour>,
    sur: Vec<AssietteLue>,
    qui: Vec<Qui>,
    cellules: Vec<(ColonneDeTaux, Option<Qui>)>,
    taux: Vec<Taux>,
    /// Pour chaque taux, ceux auxquels sont preleves les revenus de remplacement dont il parle.
    preleves_au: Vec<Vec<Taux>>,
    bornes: Option<Bornes>,
    /// Le montant que le decret fixe.
    seuil: Option<Smics>,
    /// Le taux que les siens repartissent.
    total: Option<Taux>,
    points: bool,
    /// Ses taux sont un minimum.
    au_moins: bool,
    /// Il dit ses taux, puis leur jour.
    jour_apres_les_taux: bool,
    /// Il dit une condition apres un taux.
    cas_apres_un_taux: bool,
    jusqu_au: Option<Jour>,
}

impl CotisationDite {
    /// La meme, au taux que ce texte met a la place du sien ; aucune quand il n'en parle pas.
    fn remplacee(&self, remplacement: &remplacements::Remplacement) -> Option<CotisationDite> {
        let mut neuve = self.clone();
        let mut change = false;
        for taux in &mut neuve.taux {
            if let Some(Lu::Taux(apres)) = remplacement.de(&Lu::Taux(*taux)) {
                *taux = *apres;
                change = true;
            }
        }
        change.then_some(neuve)
    }

    /// Ce que ce texte ajoute ; aucun quand il dit autre chose.
    fn joindre(&mut self, autre: &CotisationDite) -> Option<()> {
        fn un<T: Clone + PartialEq>(a: &mut Vec<T>, b: &[T]) -> Option<()> {
            if a.is_empty() {
                a.extend_from_slice(b);
            }
            (b.is_empty() || a == b).then_some(())
        }
        for (cas, vrai) in &autre.cas {
            cas.ajoute(*vrai, &mut self.cas)?;
        }
        if self.jusqu_au.is_some() && autre.jusqu_au.is_some() && self.jusqu_au != autre.jusqu_au {
            return None;
        }
        self.jusqu_au = self.jusqu_au.or(autre.jusqu_au);
        un(&mut self.pour, &autre.pour)?;
        un(&mut self.sur, &autre.sur)?;
        un(&mut self.qui, &autre.qui)?;
        un(&mut self.cellules, &autre.cellules)?;
        un(&mut self.taux, &autre.taux)?;
        un(&mut self.preleves_au, &autre.preleves_au)?;
        if self.bornes.is_some() && autre.bornes.is_some() && self.bornes != autre.bornes || self.seuil.is_some() && autre.seuil.is_some() && self.seuil != autre.seuil {
            return None;
        }
        self.bornes = self.bornes.take().or_else(|| autre.bornes.clone());
        self.seuil = self.seuil.or(autre.seuil);
        self.total = self.total.or(autre.total);
        self.points |= autre.points;
        self.au_moins |= autre.au_moins;
        Some(())
    }

    /// Le montant que la loi laisse au decret, et que celui-ci fixe entre ses bornes, est une condition.
    fn selon_le_decret(&mut self) -> Option<()> {
        match (&self.bornes, self.seuil) {
            (None, None) => Some(()),
            (Some(b), Some(s)) if b.tiennent(s) => Cas::AuPlusTantDeSmic(s.fois, s.du).ajoute(true, &mut self.cas),
            _ => None,
        }
    }

    /// SES PARTS : un taux chacune ; ce que le texte dit moins souvent vaut pour les taux qui le suivent.
    fn parts(&self, source: &Fondement) -> Option<Vec<Part>> {
        let nombre = self.taux.len();
        fn du_taux<T: Copy>(dits: &[T], i: usize, nombre: usize) -> Option<Option<T>> {
            match dits.len() {
                0 => Some(None),
                n if nombre % n == 0 => dits.get(i * n / nombre).map(|d| Some(*d)),
                _ => None,
            }
        }
        if nombre == 0 || !(self.preleves_au.is_empty() || self.preleves_au.len() == nombre) || self.total.is_some_and(|t| t != self.taux.iter().copied().sum()) {
            return None;
        }
        let parts: Option<Vec<Part>> = self
            .taux
            .iter()
            .enumerate()
            .map(|(i, taux)| {
                let (colonne, qui) = match self.cellules.len() {
                    0 => (None, du_taux(&self.qui, i, nombre)?),
                    n if nombre % n == 0 => self.cellules.get(i % n).map(|(c, q)| (Some(*c), *q))?,
                    _ => return None,
                };
                let pour = du_taux(&self.pour, i, nombre)?;
                let sur = du_taux(&self.sur, i, nombre)?.into_iter().chain([AssietteLue::NonDite]).next()?;
                let preleves_au = self.preleves_au.get(i).into_iter().flatten().copied().collect();
                Some(Part { cas: self.cas.clone(), pour, colonne, sur, qui, preleves_au, taux: *taux, au_moins: self.au_moins, jusqu_au: self.jusqu_au, source: source.clone() })
            })
            .collect();
        parts.map(pour_tous).filter(|p| chaque_total_est_la_somme(p))
    }

    fn sur(&mut self, a: AssietteLue) {
        if self.sur.last() != Some(&a) {
            self.sur.push(a);
        }
    }
}

/// Le meme taux pour les uns et pour les autres est celui de tous.
fn pour_tous(parts: Vec<Part>) -> Vec<Part> {
    match &parts[..] {
        [a, b] if a.pour.map(Pour::les_autres) == b.pour && a.pour.is_some() && (a.taux, a.sur, a.qui, a.colonne) == (b.taux, b.sur, b.qui, b.colonne) => vec![Part { pour: None, ..a.clone() }],
        _ => parts,
    }
}

/// Le total d'un tableau est la somme de ses autres colonnes.
fn chaque_total_est_la_somme(parts: &[Part]) -> bool {
    parts.iter().filter(|p| p.colonne == Some(ColonneDeTaux::Total)).all(|total| {
        let autres: Taux = parts.iter().filter(|p| p.colonne != total.colonne && p.pour == total.pour && p.qui == total.qui).map(|p| p.taux).sum();
        autres == total.taux
    })
}

/// CE QU'UNE PHRASE DEFINIT : le mot qu'elle nomme, celui que nomme sa limite, et le calcul.
struct Definition {
    nomme: Option<MotCalcule>,
    par_sa_limite: Option<MotCalcule>,
    calcul: Calcul,
    taux: Option<Taux>,
}

impl Definition {
    fn du_mot(&self, mot: &MotCalcule) -> Option<(Calcul, Option<Taux>)> {
        match (&self.nomme, &self.par_sa_limite) {
            (Some(n), _) if n == mot => Some((self.calcul.clone(), self.taux)),
            (None, None) => Some((self.calcul.clone(), self.taux)),
            (_, Some(l)) if l == mot => {
                let limite = Calcul { cadres: false, si_depasse: None, au_dela_de: None, dans_la_limite_de: self.calcul.dans_la_limite_de, sauf: Vec::new() };
                Some((limite, None))
            }
            _ => None,
        }
    }
}

/// UNE PHRASE QU'ON LIT, mot apres mot.
struct Phrase<'a> {
    lecteur: &'a Lecteur<'a>,
    source: &'a Source,
    reste: std::iter::Peekable<std::vec::IntoIter<Lu>>,
}

impl Phrase<'_> {
    fn faute(&self, quoi: &str) -> socle::echec::Echec {
        self.lecteur.faute(self.source, quoi)
    }

    /// LES MOTS QU'ELLE DEFINIT, et leurs calculs.
    fn definitions(mut self) -> R<Vec<Definition>> {
        let mut dites = vec![self.definition()?];
        while self.reste.next_if_eq(&Lu::Regle(Regle::EtQue)).is_some() {
            dites.push(self.definition()?);
        }
        Ok(dites)
    }

    fn definition(&mut self) -> R<Definition> {
        let (mut nomme, mut par_sa_limite, mut remuneration, mut cadres) = (None, None, false, false);
        let (mut si_depasse, mut au_dela_de, mut dans_la_limite_de, mut taux) = (None, None, None, None);
        let mut sauf = Vec::new();
        while let Some(lu) = self.reste.next_if(|l| *l != Lu::Regle(Regle::EtQue)) {
            match lu {
                Lu::Regle(Regle::PourLAssietteDe) if self.reste.next() == Some(Lu::Calcule(MotCalcule::Cotisation(CSG))) => {}
                Lu::Calcule(m) if nomme.as_ref().is_none_or(|n| *n == m) => nomme = Some(m),
                Lu::Mot(MotDeLaPaie::Remuneration) => remuneration = true,
                Lu::Regle(Regle::Sauf) if matches!(self.reste.peek(), Some(Lu::Regle(Regle::SaufCette(_)))) => {
                    while let Some(Lu::Regle(Regle::SaufCette(part))) = self.reste.next_if(|l| matches!(l, Lu::Regle(Regle::SaufCette(_)))) {
                        sauf.push(part);
                        self.reste.next_if_eq(&Lu::Regle(Regle::Et));
                    }
                }
                Lu::Taux(t) if taux.is_none() => taux = Some(t),
                Lu::Regle(Regle::Pour) if self.reste.next() == Some(Lu::Pour(Pour::Cadre)) => cadres = true,
                Lu::Regle(Regle::Si) if self.reste.next() == Some(Lu::Mot(MotDeLaPaie::Remuneration)) && self.reste.next() == Some(Lu::Regle(Regle::Depasse)) => si_depasse = Some(self.plafonds()?.1),
                Lu::Regle(Regle::DansLaLimiteDe | Regle::InferieurA | Regle::EgaleAu) if dans_la_limite_de.is_none() => {
                    let (nom, p) = self.plafonds()?;
                    (par_sa_limite, dans_la_limite_de) = (nom, Some(p));
                }
                Lu::Regle(Regle::Entre) if dans_la_limite_de.is_none() && au_dela_de.is_none() => {
                    au_dela_de = Some(self.plafonds()?.1);
                    if self.reste.next() != Some(Lu::Regle(Regle::Et)) {
                        return Err(self.faute("« entre » attend « et »"));
                    }
                    dans_la_limite_de = Some(self.plafonds()?.1);
                }
                _ => return Err(self.faute("un de ses mots n'est pas à sa place")),
            }
        }
        if !remuneration {
            return Err(self.faute("elle ne dit pas de quoi elle parle"));
        }
        let dans_la_limite_de = dans_la_limite_de.ok_or_else(|| self.faute("elle ne dit aucune limite"))?;
        Ok(Definition { nomme, par_sa_limite, calcul: Calcul { cadres, si_depasse, au_dela_de, dans_la_limite_de, sauf }, taux })
    }

    /// Ce qu'elle dit de la cotisation `nom`, avant et apres un jour quand elle en dit un.
    fn cotisation(mut self, nom: &NomDeCotisation, c: &UneCotisation) -> R<Vec<CotisationDite>> {
        const PLACE: &str = "un de ses mots n'est pas à sa place";
        let mut dites = Vec::new();
        let mut d = CotisationDite::default();
        let mut nommee = false;
        let mut hors_taxes: Option<Taux> = None;
        while let Some(lu) = self.reste.next() {
            match lu {
                Lu::Calcule(MotCalcule::Cotisation(n)) if n == *nom => nommee = true,
                Lu::Calcule(m) => d.sur(AssietteLue::Une(self.lecteur.tranche(&m, c.tranche_2).ok_or_else(|| self.faute(PLACE))?)),
                Lu::Article(a) if self.lecteur.connait_l_article(c, &a) => {}
                Lu::PrevuPar(a) if nommee || self.lecteur.connait_l_article(c, &a) => {}
                Lu::Notion(n) if n == HORS_TAXES && hors_taxes.is_none() => hors_taxes = Some(d.taux.pop().ok_or_else(|| self.faute(PLACE))?),
                Lu::Notion(n) if n == TOUTES_TAXES && hors_taxes.take().is_some_and(|ht| d.taux.last().is_some_and(|ttc| *ttc > ht)) => {}
                Lu::Notion(n) if n == IMPOT_SUR_LE_REVENU || n == CAISSE_D_ASSURANCE_VIEILLESSE || n == PERSONNE_PHYSIQUE => {}
                Lu::Notion(n) if nommee && (n == RUPTURE_CONVENTIONNELLE || n == MISE_A_LA_RETRAITE) => {
                    self.part_exclue(c)?;
                    d.sur(AssietteLue::PartExclue);
                }
                // « toutes les sommes, ainsi que les avantages et accessoires […], dus en contrepartie ou a l'occasion d'un travail ».
                Lu::Notion(n) if n == AVANTAGE => {
                    let du_travail = [mesures::notion("du"), mesures::notion("contrepartie"), OU, OU, OU, mesures::notion("fonction"), Lu::Regle(Regle::Vaut), OU];
                    if !du_travail.iter().all(|attendu| self.reste.next_if_eq(attendu).is_some()) {
                        return Err(self.faute("elle ne dit pas ce que ces sommes rémunèrent"));
                    }
                    d.sur(AssietteLue::TouteLaRemuneration);
                }
                // « dues au titre de l'affiliation au regime general des personnes mentionnees aux articles … ».
                Lu::Notion(n) if n == AFFILIATION => {
                    let au_regime_general = self.reste.next_if_eq(&mesures::notion("regime_general")).is_some();
                    while self.reste.next_if(|l| matches!(l, Lu::Article(_) | Lu::Regle(Regle::Et))).is_some() {}
                    if !au_regime_general {
                        return Err(self.faute("elle ne dit pas à quel régime"));
                    }
                }
                Lu::Notion(n) if n == CONTRIBUTIONS_DE_PREVOYANCE => d.sur(AssietteLue::ContributionsDePrevoyance),
                Lu::Regle(Regle::ALaChargeDe) if matches!(self.reste.peek(), Some(Lu::Qui(_))) => {}
                Lu::Regle(Regle::TauxModule) if !d.taux.is_empty() => {}
                Lu::Mot(MotDeLaPaie::Remuneration) => {
                    let sur = self.part_de_la_remuneration(c.tranche_2)?;
                    d.sur(sur);
                }
                Lu::Regle(Regle::MemeAssiette) => match self.reste.next() {
                    Some(Lu::Calcule(MotCalcule::Cotisation(n))) => d.sur = self.lecteur.assiettes_de(&n)?,
                    _ => return Err(self.faute("elle renvoie à une assiette qui ne se lit pas")),
                },
                Lu::Cas(cas, vrai) if !d.les_autres => {
                    let avant = d.cas.clone();
                    cas.ajoute(vrai, &mut d.cas).ok_or_else(|| self.faute(PLACE))?;
                    d.cas_apres_un_taux |= !d.taux.is_empty() && d.cas != avant;
                }
                Lu::Regle(Regle::LesAutres) if d.cas.is_empty() && self.reste.peek() == Some(&Lu::Qui(Qui::Employeur)) => d.les_autres = true,
                Lu::Regle(Regle::Et | Regle::Vaut) => {}
                Lu::Regle(Regle::QuelQueSoit) if self.reste.next() == Some(Lu::Effectif) => {}
                Lu::Regle(Regle::VerseAuMoins) if d.taux.is_empty() => d.au_moins = true,
                Lu::Qui(q) => {
                    if d.qui.last() != Some(&q) {
                        d.qui.push(q);
                    }
                }
                Lu::Pour(p) => d.pour.push(p),
                Lu::Regle(Regle::Non) => match self.reste.next() {
                    Some(Lu::Pour(p)) => d.pour.push(p.les_autres()),
                    _ => return Err(self.faute(PLACE)),
                },
                Lu::Regle(Regle::Colonne(c)) => {
                    let qui = match self.reste.next_if(|l| matches!(l, Lu::Qui(_) | Lu::Regle(Regle::PatronaleSeule))) {
                        Some(Lu::Qui(q)) => Some(q),
                        Some(_) => Some(Qui::Employeur),
                        None => None,
                    };
                    d.cellules.push((c, qui));
                }
                // Une condition dite entre deux taux ne vaut pas pour les deux.
                Lu::Taux(_) if d.cas_apres_un_taux || (d.jour_apres_les_taux && !d.cas.is_empty()) => return Err(self.faute("elle ne dit pas à quel taux va sa condition")),
                Lu::Taux(t) => {
                    if d.jour_apres_les_taux {
                        dites.push(std::mem::take(&mut d));
                    }
                    d.taux.push(t);
                }
                Lu::Regle(Regle::ReduitDe | Regle::AHauteurDe) => match self.reste.next() {
                    Some(Lu::Points(p)) => {
                        d.taux.push(p);
                        d.points = true;
                        self.prelevee_au(&mut d)?;
                    }
                    _ => return Err(self.faute(PLACE)),
                },
                Lu::Regle(Regle::EstDeduite) if d.points => {}
                Lu::Regle(Regle::Ou) if self.reste.peek() == Some(&Lu::Calcule(MotCalcule::Cotisation(nom.clone()))) => {}
                Lu::Regle(Regle::Ou) if d.points && d.preleves_au.is_empty() && self.reste.next_if_eq(&Lu::Regle(Regle::RevenusDeRemplacement)).is_some() => d.preleves_au = vec![Vec::new(); d.taux.len()],
                Lu::Regle(Regle::DansLaLimiteDe | Regle::InferieurA) if !d.taux.is_empty() => {
                    let dans_la_limite_de = self.limite(c.tranche_2)?;
                    d.sur(AssietteLue::Une(Tranche { au_dela_de: None, dans_la_limite_de }));
                }
                Lu::Regle(Regle::FixeParDecret) if d.points && d.bornes.is_none() => {
                    let mut au_moins = vec![self.smics()?];
                    while self.reste.next_if_eq(&Lu::Regle(Regle::Et)).is_some() {
                        au_moins.push(self.smics()?);
                    }
                    if self.reste.next() != Some(Lu::Regle(Regle::DansLaLimiteDe)) {
                        return Err(self.faute("elle ne dit aucune limite"));
                    }
                    d.bornes = Some(Bornes { au_moins, au_plus: self.smics()? });
                }
                Lu::LaisseAuDecret(a) if d.seuil.is_none() && self.lecteur.connait_l_article(c, &a) => d.seuil = Some(self.smics()?),
                Lu::Regle(Regle::Reparti) if d.total.is_none() => d.total = Some(d.taux.pop().ok_or_else(|| self.faute(PLACE))?),
                Lu::Regle(Regle::AuLieuDe) => match self.reste.next() {
                    Some(Lu::Taux(t)) => dites.push(CotisationDite { quand: Quand::Avant, taux: vec![t], ..d.clone() }),
                    _ => return Err(self.faute(PLACE)),
                },
                Lu::Jour(j) if d.quand == Quand::Toujours => {
                    d.jour_apres_les_taux = !d.taux.is_empty();
                    d.quand = Quand::ACompterDu(j);
                }
                Lu::Periode(debut, fin) if d.quand == Quand::Toujours => {
                    d.jour_apres_les_taux = !d.taux.is_empty();
                    d.quand = Quand::ACompterDu(debut);
                    d.jusqu_au = Some(fin);
                }
                Lu::JusquAu(fin) if d.quand == Quand::Toujours => {
                    d.jour_apres_les_taux = !d.taux.is_empty();
                    d.quand = Quand::Avant;
                    d.jusqu_au = Some(fin);
                }
                _ => return Err(self.faute(PLACE)),
            }
        }
        if hors_taxes.is_some() {
            return Err(self.faute("elle ne dit pas son taux toutes taxes comprises"));
        }
        dites.push(d);
        Ok(dites)
    }

    /// Apres l'evenement qui donne l'indemnite : a l'initiative de qui, les articles qui le disent, et la part exclue.
    fn part_exclue(&mut self, c: &UneCotisation) -> R<()> {
        let initiative = mesures::notion("initiative");
        while self.reste.next_if(|l| matches!(l, Lu::Qui(_) | Lu::Article(_) | Lu::PrevuPar(_)) || *l == initiative).is_some() {}
        match (self.reste.next(), self.reste.next()) {
            (Some(exclue), Some(Lu::Article(a) | Lu::PrevuPar(a))) if exclue == mesures::notion("exclu_du_calcul") && self.lecteur.connait_l_article(c, &a) => Ok(()),
            _ => Err(self.faute("elle ne dit pas quelle part de l'indemnité elle prend")),
        }
    }

    /// Les taux auxquels sont preleves les revenus de remplacement dont elle vient de dire les points.
    fn prelevee_au(&mut self, d: &mut CotisationDite) -> R<()> {
        let mut taux = Vec::new();
        if self.reste.next_if_eq(&Lu::Regle(Regle::PreleveeAuTauxDe)).is_some() {
            while let Some(Lu::Taux(t)) = self.reste.next_if(|l| matches!(l, Lu::Taux(_))) {
                taux.push(t);
                self.reste.next_if_eq(&Lu::Regle(Regle::Ou));
            }
        }
        if taux.is_empty() != d.preleves_au.is_empty() {
            return Err(self.faute("elle ne dit pas à quel taux sont prélevés les revenus de remplacement"));
        }
        if !taux.is_empty() {
            d.preleves_au.push(taux);
        }
        Ok(())
    }

    /// TANT DE FOIS LE SMIC : celui d'un jour, ou celui que l'article de la reduction generale calcule.
    fn smics(&mut self) -> R<Smics> {
        const SMIC: &str = "une limite est un nombre de SMIC";
        let Some(Lu::Nombre(fois)) = self.reste.next() else { return Err(self.faute(SMIC)) };
        if self.reste.next() != Some(Lu::Regle(Regle::Fois)) {
            return Err(self.faute(SMIC));
        }
        let mut calcule = self.calcule_par_la_reduction()?;
        if self.reste.next() != Some(Lu::Regle(Regle::LeSmic)) {
            return Err(self.faute(SMIC));
        }
        let du = match self.reste.next_if(|l| matches!(l, Lu::SmicDu(_))) {
            Some(Lu::SmicDu(j)) => Some(j),
            _ => None,
        };
        calcule |= self.calcule_par_la_reduction()?;
        if du.is_none() && !calcule {
            return Err(self.faute("elle ne dit pas de quel SMIC elle parle"));
        }
        Ok(Smics { fois, du })
    }

    fn calcule_par_la_reduction(&mut self) -> R<bool> {
        match self.reste.next_if(|l| matches!(l, Lu::Article(_))) {
            Some(Lu::Article(a)) if dit_l_article(&self.lecteur.mots.smic_de_la_reduction, &a) => Ok(true),
            Some(_) => Err(self.faute("elle renvoie à un article qui ne calcule pas le SMIC")),
            None => Ok(false),
        }
    }

    /// La part de la remuneration dont elle vient de parler.
    fn part_de_la_remuneration(&mut self, la_2: Option<QuelleTranche2>) -> R<AssietteLue> {
        let lecteur = self.lecteur;
        // « sont comprises dans l'assiette des contributions dans la limite d'un plafond fixe a … ».
        if let Some(Lu::Calcule(m)) = self.reste.next_if_eq(&Lu::Calcule(MotCalcule::AssietteDuChomage)) {
            let tranche = lecteur.tranche(&m, la_2).ok_or_else(|| self.faute("elle ne dit aucune limite"))?;
            if self.reste.next_if_eq(&Lu::Regle(Regle::DansLaLimiteDe)).is_some() && self.limite(la_2)? != tranche.dans_la_limite_de {
                return Err(self.faute("sa limite n'est pas celle de l'assiette qu'elle nomme"));
            }
            return Ok(AssietteLue::Une(tranche));
        }
        // « avant tout abattement pour frais professionnel, hors application de plafond specifique que peuvent appliquer certains employeurs ».
        if self.reste.next_if_eq(&mesures::notion("avant")).is_some() {
            let entiere = [mesures::notion("abattement"), mesures::notion("frais"), Lu::Regle(Regle::Sauf), Lu::Mot(MotDeLaPaie::Plafond), mesures::notion("pouvoir"), Lu::Qui(Qui::Employeur)];
            return match entiere.iter().all(|attendu| self.reste.next_if_eq(attendu).is_some()) {
                true => Ok(AssietteLue::TouteLaRemuneration),
                false => Err(self.faute("elle ne dit pas ce qui vient avant l'abattement")),
            };
        }
        self.reste.next_if_eq(&Lu::Regle(Regle::Et));
        let au_dela_de = match self.reste.next_if_eq(&Lu::Regle(Regle::AuDelaDe)) {
            Some(_) => {
                let p = self.limite(la_2)?;
                self.reste.next_if_eq(&Lu::Regle(Regle::Et));
                Some(p)
            }
            None => None,
        };
        match self.reste.next_if(|l| matches!(l, Lu::Regle(Regle::DansLaLimiteDe | Regle::InferieurA))) {
            Some(_) => Ok(AssietteLue::Une(Tranche { au_dela_de, dans_la_limite_de: self.limite(la_2)? })),
            None if au_dela_de.is_some() => Err(self.faute("elle ne dit aucune limite")),
            None => Ok(AssietteLue::TouteLaRemuneration),
        }
    }

    /// Une limite : la fin d'une tranche, ou tant de plafonds.
    fn limite(&mut self, la_2: Option<QuelleTranche2>) -> R<Plafonds> {
        let lecteur = self.lecteur;
        match self.reste.next_if(|l| matches!(l, Lu::Calcule(m) if lecteur.tranche(m, la_2).is_some())) {
            Some(Lu::Calcule(m)) => Ok(lecteur.tranche(&m, la_2).ok_or_else(|| self.faute("elle ne dit aucune limite"))?.dans_la_limite_de),
            _ => Ok(self.plafonds()?.1),
        }
    }

    /// TANT DE FOIS LE PLAFOND : « le plafond », « quatre fois le plafond », « 4 plafonds », « la T1 + T2 (soit huit fois le PSS) ».
    fn plafonds(&mut self) -> R<(Option<MotCalcule>, Plafonds)> {
        let nomme = match self.reste.next_if(|l| matches!(l, Lu::Calcule(_))) {
            Some(Lu::Calcule(m)) => Some(m),
            _ => None,
        };
        if let Some(Lu::Montant(m)) = self.reste.next_if(|l| matches!(l, Lu::Montant(_))) {
            return Ok((nomme, self.en_plafonds(m)?));
        }
        self.reste.next_if_eq(&Lu::Regle(Regle::Vaut));
        let fois = match self.reste.next_if(|l| matches!(l, Lu::Nombre(_))) {
            Some(Lu::Nombre(n)) => n,
            _ => Coefficient::UN,
        };
        self.reste.next_if_eq(&Lu::Regle(Regle::Fois));
        if self.reste.next() != Some(Lu::Mot(MotDeLaPaie::Plafond)) {
            return Err(self.faute("une limite est un nombre de plafonds"));
        }
        if let Some(Lu::Article(a) | Lu::PrevuPar(a)) = self.reste.next_if(|l| matches!(l, Lu::Article(_) | Lu::PrevuPar(_))) {
            if !self.lecteur.definit_le_plafond(&a) {
                return Err(self.faute("elle renvoie à un article qui ne définit pas le plafond"));
            }
        }
        Ok((nomme, Plafonds(fois)))
    }

    /// CE MONTANT, EN PLAFONDS de l'annee dite ensuite.
    fn en_plafonds(&mut self, m: Montant) -> R<Plafonds> {
        let plafond = match self.reste.next() {
            Some(Lu::Annee(a)) => self.lecteur.plafonds.get().and_then(|p| p.get(&a)),
            _ => None,
        };
        let fois = plafond.zip(NonNul::de(Coefficient::UN)).and_then(|(p, un)| p.par(un).combien_font(m));
        fois.map(Plafonds).ok_or_else(|| self.faute("aucun texte ne dit le plafond de l'année de sa limite"))
    }
}

/// Les passages d'une citation, et ou chacun commence ; une rangee a sa ligne.
fn passages(citation: &str) -> Vec<(usize, &str)> {
    let mut lus = Vec::new();
    let mut ligne = 0;
    for l in citation.split('\n') {
        let mut debut = ligne;
        for p in l.split(COUPURE) {
            lus.push((debut, p));
            debut += p.len() + COUPURE.len();
        }
        ligne += l.len() + 1;
    }
    lus
}

/// Les cases de cette rangee, et ou elles sont ; aucune quand ce n'est pas une rangee.
fn cases(passage: &str) -> Vec<(&str, Range<usize>)> {
    let Some((de, a)) = passage.find('|').zip(passage.rfind('|')).filter(|_| passage.trim_start().starts_with('|')) else { return Vec::new() };
    let mut debut = de + 1;
    let dedans = passage.get(debut..a).into_iter().flat_map(|d| d.split('|'));
    dedans
        .map(|c| {
            let ou = debut..debut + c.len();
            debut = ou.end + 1;
            (c, ou)
        })
        .collect()
}

/// L'en-tete de cette colonne dans cette rangee ; une case vide, que la rangee du dessous partage, est couverte par celle de sa gauche.
fn en_tete(rangee: &[(&str, Range<usize>)], colonne: usize, dessous: Option<&[(&str, Range<usize>)]>) -> Option<Vec<String>> {
    let jusque_la = rangee.get(..=colonne)?;
    let vide = |(c, _): &(&str, Range<usize>)| c.trim().is_empty();
    let partagee = dessous.and_then(|d| d.get(colonne)).is_some_and(|c| !vide(c));
    let case = jusque_la.iter().rev().take(if partagee { jusque_la.len() } else { 1 }).find(|c| !vide(c));
    Some(case.into_iter().flat_map(|(c, _)| en_mots(c)).collect())
}

/// Une rangee sans nombre est un en-tete.
fn est_une_rangee_de_nombres(passage: &str) -> bool {
    let dit_une_formule = |c: &str| en_mots(c).windows(2).any(|m| m[0] == "*" && m[1].starts_with(|c: char| c.is_ascii_digit()));
    let dit_un_taux = |c: &str| c.split('%').rev().skip(1).any(|avant| avant.trim_end().ends_with(|c: char| c.is_ascii_digit()));
    cases(passage).iter().any(|(c, _)| c.trim_start().starts_with(|c: char| c.is_ascii_digit()) || dit_un_taux(c) || dit_une_formule(c))
}

/// Les mots de chacun des passages d'une citation, sans le numero de son alinea ; une case se lit apres les en-tetes de sa
/// colonne.
fn mots_des_passages(citation: &str) -> Option<Vec<(String, Range<usize>)>> {
    let nomment: Vec<Vec<String>> = REGLES.iter().filter(|(r, _)| *r == Regle::ColonneQuiNomme).flat_map(|(_, f)| f.iter().map(|f| en_mots(f))).collect();
    let mut mots = Vec::new();
    let mut entetes: Vec<Vec<(&str, Range<usize>)>> = Vec::new();
    let mut lues = false;
    let sans_nombre = !passages(citation).into_iter().any(|(_, p)| est_une_rangee_de_nombres(p));
    for (debut, passage) in passages(citation) {
        let rangee = cases(passage);
        if sans_nombre && !rangee.is_empty() {
            mots.extend(rangee.iter().flat_map(|(case, ou)| en_mots_et_ou(case).into_iter().map(|(m, o)| (m, debut + ou.start + o.start..debut + ou.start + o.end))));
        } else if rangee.is_empty() {
            let sans = apres_le_numero(passage);
            let ici = debut + passage.len() - sans.len();
            mots.extend(en_mots_et_ou(sans).into_iter().map(|(m, ou)| (m, ou.start + ici..ou.end + ici)));
        } else if !est_une_rangee_de_nombres(passage) {
            if std::mem::take(&mut lues) {
                entetes.clear();
            }
            entetes.push(rangee);
        } else {
            lues = true;
            for (i, (case, ou)) in rangee.iter().enumerate().filter(|(i, (c, _))| *i == 0 || !c.trim().is_empty()) {
                let mut noms: Vec<Vec<String>> = entetes.iter().enumerate().map(|(n, e)| en_tete(e, i, entetes.get(n + 1).map(Vec::as_slice))).collect::<Option<_>>()?;
                noms.dedup();
                if noms.iter().any(|n| nomment.contains(n)) {
                    continue;
                }
                mots.extend(noms.into_iter().flatten().map(|m| (m, debut + ou.start..debut + ou.end)));
                mots.extend(en_mots_et_ou(case).into_iter().map(|(m, o)| (m, debut + ou.start + o.start..debut + ou.start + o.end)));
            }
        }
    }
    Some(mots)
}

/// Ce qui suit le numero d'un alinea (« I.-A.- », « 2° », « b) »).
fn apres_le_numero(passage: &str) -> &str {
    let reste = passage.trim_start().trim_start_matches(['-', '–', '—', '―', ' ']);
    let fin = reste.find(|c: char| !c.is_alphanumeric());
    let Some((numero, suite)) = fin.and_then(|f| reste.split_at_checked(f)) else { return reste };
    let romain = numero.chars().all(|c| matches!(c, 'I' | 'V' | 'X')) || (numero.len() == 1 && numero.chars().all(char::is_uppercase));
    let suivant = suite.trim_start();
    let est_un_numero = (romain && (suite.starts_with(".-") || suite.starts_with(". –") || suite.starts_with(". -") || suivant.starts_with('–')))
        || (numero.chars().all(|c| c.is_ascii_digit()) && suite.starts_with('°'))
        || (numero.len() == 1 && suite.starts_with(')'));
    match est_un_numero {
        true => apres_le_numero(suite.trim_start_matches(['.', '°', ')', '-', '–', ' '])),
        false => reste,
    }
}

/// L'ecarte qui se lit en `i` est-il dit avec un autre, que le logiciel sert (« X et lui », « X, lui », « lui ; X ») ?
fn a_cote_d_un_servi(texte: &str, lus: &[(Lu, Range<usize>)], i: usize, ecarte: &impl Fn(&Lu) -> bool) -> bool {
    let servi = |l: &Lu| matches!(l, Lu::Cas(..) | Lu::Pour(_) | Lu::Qui(_) | Lu::Calcule(_) | Lu::Article(_) | Lu::Mot(_) | Lu::Regle(Regle::SaufCette(_)));
    let entre = |a: usize, b: usize| lus.get(a).zip(lus.get(b)).and_then(|((_, a), (_, b))| texte.get(a.end..b.start));
    let mut avant = i;
    while let Some(j) = avant.checked_sub(1) {
        match &lus[j].0 {
            Lu::Regle(Regle::SousReserve) => return true,
            Lu::Regle(Regle::Et) if j > 0 && servi(&lus[j - 1].0) => return true,
            Lu::Regle(Regle::Et) => avant = j,
            l if ecarte(l) => avant = j,
            l if servi(l) && entre(j, avant).is_some_and(|t| t.trim_start().starts_with(',')) => return true,
            _ => break,
        }
    }
    lus.get(i + 1).is_some_and(|(l, _)| servi(l) && !ecarte(l)) && entre(i, i + 1).is_some_and(|t| t.contains(';'))
}

/// Ce qui se lit et sa suite ; sinon `seul`, et `reste`.
fn suivi<'b>(lu: Option<(Lu, &'b [String])>, seul: Option<Lu>, reste: &'b [String]) -> (Option<Lu>, &'b [String]) {
    match lu {
        Some((lu, suite)) => (Some(lu), suite),
        None => (seul, reste),
    }
}

/// OU FINIT LA PROPOSITION qui commence en `debut` : a sa virgule, a son point.
fn fin_de_la_proposition(texte: &str, debut: usize) -> usize {
    let dit = &texte[debut..];
    let finit = |(i, c): &(usize, char)| {
        let (avant, apres) = (&dit[..*i], &dit[i + c.len_utf8()..]);
        let abrege = avant.split(|c: char| !c.is_alphanumeric()).next_back().is_some_and(|m| m.chars().count() < 2);
        match c {
            ';' | '\n' => true,
            ',' => !apres.starts_with(|c: char| c.is_ascii_digit()),
            '.' => !abrege && !apres.starts_with(|c: char| c.is_ascii_digit()),
            _ => false,
        }
    };
    match dit.char_indices().find(finit) {
        Some((i, _)) => debut + i,
        None => texte.len(),
    }
}

/// « 1° »
fn est_un_numero_d_alinea(mot: &str) -> bool {
    mot.strip_suffix('°').is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
}

/// Le numero d'un paragraphe (« du 2 de l'article », « du 4 du III »).
fn est_un_paragraphe(mots: &[String]) -> bool {
    let date_ou_rang = |m: &String| mois_nomme(m).is_some() || ["jour", "jours", "semaine", "mois"].contains(&m.as_str());
    let romain = |m: &str| !m.is_empty() && m.chars().all(|c| matches!(c, 'i' | 'v' | 'x'));
    match mots {
        // « §3 du présent article ».
        [n, ..] if n.starts_with('§') => true,
        [n, de, l, article, ..] if n != "1er" && de == "de" && l == "l" && article == "article" => n.chars().all(|c| c.is_ascii_digit()),
        // « §1er », jamais « 1er janvier » ni « 1er jour ».
        [n, er, suite @ ..] if n == "1" && er == "er" => !suite.first().is_some_and(date_ou_rang),
        [n, suite @ ..] if n == "1er" => !suite.first().is_some_and(date_ou_rang),
        [n, du, partie, ..] if du == "du" => n.chars().all(|c| c.is_ascii_digit()) && romain(partie),
        _ => false,
    }
}

/// La rubrique de la norme par laquelle commencent ces mots (« S21.G00.62.002 »), et ce qui la suit.
fn rubrique_en_tete(mots: &[String]) -> Option<(String, &[String])> {
    let [structure, bloc, numero, suite @ ..] = mots else { return None };
    let suit = |m: &str, lettre: char| m.strip_prefix(lettre).is_some_and(|n| n.len() == 2 && n.chars().all(|c| c.is_ascii_digit()));
    (suit(structure, 's') && suit(bloc, 'g') && numero.starts_with(|c: char| c.is_ascii_digit())).then(|| (format!("{}.{}.{}", structure.to_uppercase(), bloc.to_uppercase(), numero.replace(',', ".")), suite))
}

/// Le code cite entre guillemets en `debut`, ou qui ouvre une ligne de la norme, son libelle, et ou il finit.
fn code_cite(texte: &str, debut: usize) -> Option<(&str, &str, usize)> {
    let (avant, dit) = texte.split_at_checked(debut)?;
    let ligne = || avant.trim().is_empty().then(|| dit.lines().next().map(str::len)).flatten();
    let fin = dit.find(['"', '»', '”']).filter(|_| avant.trim_end().ends_with(['"', '«', '“'])).or_else(ligne)?;
    let (code, libelle) = dit[..fin].split_once(" - ").or_else(|| dit[..fin].split_once(" – "))?;
    ((2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_digit())).then(|| (code, libelle.trim(), debut + fin))
}

/// « articles 14 à 18 », « articles 3 et 4 » : les autres articles du meme renvoi.
fn les_autres_articles(suite: &[String]) -> &[String] {
    match suite {
        [_, duree @ ..] if duree_en_tete(duree).is_some() || jour_en_tete(duree).is_some() => suite,
        // « articles 3 et 7-2 ».
        [lie, n, suite, apres @ ..] if lie == "et" && [n, suite].iter().all(|m| m.chars().all(|c| c.is_ascii_digit())) => les_autres_articles(apres),
        [lie, n, apres @ ..] if ["et", "à"].contains(&lie.as_str()) && n.chars().all(|c| c.is_ascii_digit()) => les_autres_articles(apres),
        _ => suite,
    }
}

/// L'article nomme sans le mot (« L. 5212-11 »), et ce qui le suit.
fn article_seul(mots: &[String]) -> Option<(String, &[String])> {
    let [partie, numero, ..] = mots else { return None };
    let nomme = ["l", "r", "d"].contains(&partie.as_str()) && numero.len() >= 3 && numero.chars().all(|c| c.is_ascii_digit());
    nomme.then(|| article_en_tete(mots)).flatten()
}

/// LES MOTS D'UN TEXTE, en minuscules : un nombre garde sa decimale, « % », « ‰ » et « € » sont des mots, la ponctuation n'en est pas un.
pub(crate) fn en_mots(texte: &str) -> Vec<String> {
    en_mots_et_ou(texte).into_iter().map(|(m, _)| m).collect()
}

fn en_mots_et_ou(texte: &str) -> Vec<(String, Range<usize>)> {
    let mut mots: Vec<(String, Range<usize>)> = Vec::new();
    let mut mot = String::new();
    let mut debut = 0;
    let mut lettres = texte.char_indices().peekable();
    while let Some((i, c)) = lettres.next() {
        // « 1/91,25 » : la decimale d'un diviseur.
        let diviseur = mot.strip_prefix("1/").is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()));
        let decimale = [',', '.'].contains(&c) && (diviseur || mot.chars().all(|c| c.is_ascii_digit())) && !mot.is_empty() && lettres.peek().is_some_and(|(_, c)| c.is_ascii_digit());
        // « par 4, 5 » : une decimale que la virgule ecarte.
        let ecartee = c == ',' && !mot.is_empty() && mot.chars().all(|c| c.is_ascii_digit()) && mots.last().is_some_and(|(m, _)| m == "par" || m == "*") && texte[i + 1..].strip_prefix(' ').is_some_and(|apres| apres.starts_with(|c: char| c.is_ascii_digit()));
        if ecartee {
            lettres.next();
        }
        let decimale = decimale || ecartee;
        // « 52/12 » est un mot, une date n'en est pas un.
        let fraction = c == '/' && !mot.is_empty() && mot.chars().all(|c| c.is_ascii_digit()) && !texte[..debut].ends_with('/') && {
            let apres = &texte[i + 1..];
            let fin = apres.bytes().take_while(u8::is_ascii_digit).count();
            fin > 0 && !apres[fin..].starts_with('/')
        };
        // Le numero d'un alinea (« 1° ») est un mot.
        let numero = c == '°' && !mot.is_empty() && (mot == "n" || mot.chars().all(|c| c.is_ascii_digit()));
        // « heures / jours » : une division ; « 01/01/2026 » : une date.
        // « // » : une case vide.
        let vide = c == '/' && (texte[..i].ends_with('/') || texte[i + 1..].starts_with('/'));
        let divise = c == '/' && !fraction && !vide && !texte[..i].ends_with('<') && (mot.is_empty() || !mot.chars().all(|c| c.is_ascii_digit()));
        if c.is_alphanumeric() || decimale || numero || fraction {
            if mot.is_empty() {
                debut = i;
            }
            if decimale {
                mot.push(',');
            } else if c == 'İ' {
                // La lettre I, telle que le Journal officiel l'ecrit parfois.
                mot.push('i');
            } else {
                mot.extend(c.to_lowercase());
            }
            // « n°2 », « x3600 » : deux mots.
            if mot == "n°" || mot == "x" && lettres.peek().is_some_and(|(_, c)| c.is_ascii_digit()) {
                mots.push((std::mem::take(&mut mot), debut..i + c.len_utf8()));
            }
            continue;
        }
        if !mot.is_empty() {
            mots.push((std::mem::take(&mut mot), debut..i));
        }
        // « §3 », « § 3 » : un seul mot.
        if c == '§' {
            let blanc = lettres.next_if(|(_, c)| *c == ' ');
            if lettres.peek().is_some_and(|(_, c)| c.is_ascii_digit()) {
                (mot, debut) = ("§".to_string(), i);
                continue;
            }
            if blanc.is_some() {
                continue;
            }
        }
        // « (365-120) » : une soustraction ; « [8 000/(365 » et « ] : 5 000 » : une division.
        let soustrait = c == '-' && mots.last().is_some_and(|(m, ou)| ou.end == i && m.chars().all(|c| c.is_ascii_digit()) && texte[..ou.start].ends_with('(')) && lettres.peek().is_some_and(|(_, c)| c.is_ascii_digit());
        let divise = divise || c == '/' && texte[i + 1..].starts_with('(') || c == ':' && texte[..i].trim_end().ends_with(']');
        if soustrait {
            mots.push(("−".to_string(), i..i + 1));
        }
        // « 62 €8 » : l'appel d'une note.
        if c == '€' {
            while lettres.next_if(|(_, c)| c.is_ascii_digit()).is_some() {}
        }
        if divise {
            mots.push(("/".to_string(), i..i + 1));
        }
        // « d * 0,529 », « (d * 0,340) + 1330 » : une operation ; une etoile collee a un mot est l'appel d'une note.
        let suite = texte[i + c.len_utf8()..].trim_start();
        let opere = ['*', '+'].contains(&c) && (texte[..i].is_empty() || texte[..i].ends_with(' ')) && (suite.is_empty() || suite.starts_with(|c: char| c.is_ascii_digit()));
        if opere || ['%', '‰', '€', '÷', '≤', '−'].contains(&c) || (c == '=' && texte[i + 1..].chars().next().is_none_or(|c| c == ' ')) || (c == '<' && lettres.peek().is_none_or(|(_, c)| *c == ' ' || c.is_ascii_digit())) {
            mots.push((c.to_string(), i..i + c.len_utf8()));
        }
        if c == '>' {
            match lettres.next_if(|(_, c)| *c == '=') {
                Some(_) => mots.push((">=".to_string(), i..i + 2)),
                None if texte[..i].is_empty() || texte[..i].ends_with(' ') => mots.push((">".to_string(), i..i + 1)),
                None => {}
            }
        }
    }
    if !mot.is_empty() {
        mots.push((mot, debut..texte.len()));
    }
    mots
}

const MOIS: &str = "un mois de l'année ne se lit pas";

/// « n'effectuez qu'un », « ne tenir compte que des » ; « qu'après » se lit a part.
fn restreint(reste: &[String]) -> bool {
    // « en ne retenant dans ce dernier cas que » : le participe nie seul ne se trouve pas.
    let portee = if reste.first().is_some_and(|m| m.ends_with("ant")) { 6 } else { 2 };
    reste.windows(2).skip(1).take(portee).any(|m| ["que", "qu"].contains(&m[0].as_str()) && m[1] != "après") && !reste.iter().take(2).any(|m| m == "pas")
}

fn mois_nomme(nom: &str) -> Option<MoisDeLAnnee> {
    MoisDeLAnnee::TOUS.into_iter().find(|m| m.nom(socle::mois::Graphie::Accentuee) == nom)
}

/// Le nombre par lequel commencent ces mots, avec son unite, et ce qui le suit.
fn un_nombre(mots: &[String]) -> Option<(Lu, &[String])> {
    let (premier, apres) = mots.split_first()?;
    if let Some(diviseur) = premier.strip_prefix("1/").filter(|d| d.contains(',')) {
        return Some((Lu::Diviseur(socle::valeur_de_texte::nombre_en_tete::<Coefficient>(diviseur)?.0), apres));
    }
    if let Some((fraction, suite)) = FractionDeTexte::en_lettres(mots) {
        return Some((Lu::Fraction(fraction), suite));
    }
    if let Some(lu) = FractionDeTexte::ecrite(premier).map(Lu::Fraction).or_else(|| HeureDuJour::d_un_texte(premier).map(Lu::Heure)) {
        return Some((lu, apres));
    }
    if let [jour, mois, suite @ ..] = mots {
        let d_une_annee = !suite.first().is_some_and(|a| a.len() == 4 && a.chars().all(|c| c.is_ascii_digit()));
        if let Some(j) = jour.trim_end_matches("er").parse().ok().zip(mois_nomme(mois)).filter(|_| d_une_annee).and_then(|(j, m)| JourDUneAnnee::dit(j, m)) {
            return Some((Lu::JourDeLAnnee(j), suite));
        }
    }
    if let Some((jour, suite)) = jour_en_tete(mots).filter(|_| mois_civil_en_tete(apres).is_some() || premier.ends_with("er") || en_chiffres(mots)) {
        return Some((Lu::Jour(jour), suite));
    }
    if let Some((mois, suite)) = mois_civil_en_tete(mots) {
        return Some((Lu::MoisCivil(mois), suite));
    }
    if let Some(mois) = mois_nomme(premier) {
        return Some((Lu::MoisDeLAnnee(mois), apres));
    }
    if let Some((rang, suite)) = RangDit::en_tete(mots) {
        return Some((Lu::Rang(rang), suite));
    }
    if let Some((n, suite)) = au_moins_tant_de_salaries(mots) {
        return Some((Lu::Cas(Cas::MoinsDe(n), false), suite));
    }
    let texte = mots.join(" ");
    if let Some((jour, suite)) = JourDUnMois::en_tete(&texte) {
        return Some((Lu::JourDuMois(jour), mots_de_la_suite(mots, suite)?));
    }
    if let Some((jours, suite)) = JoursOuvrables::et_demi_en_tete(&texte) {
        return Some((Lu::JoursOuvrables(jours), mots_de_la_suite(mots, suite)?));
    }
    if let Some((paies, suite)) = DernieresPaies::en_tete(&texte) {
        return Some((Lu::DernieresPaies(paies), mots_de_la_suite(mots, suite)?));
    }
    let (n, suite) = socle::valeur_de_texte::nombre_en_tete::<Coefficient>(&texte)?;
    // « 1er » n'est pas un nombre : rien n'y suit le chiffre dans un mot a part.
    let reste = mots_de_la_suite(mots, suite).filter(|reste| reste.len() < mots.len())?;
    let apres_premiers = match reste.split_first() {
        Some((premiers, suite)) if ["premiers", "premières", "derniers"].contains(&premiers.as_str()) => suite,
        _ => reste,
    };
    if let Some(("mois", suite)) = apres_premiers.split_first().map(|(m, suite)| (m.as_str(), suite)) {
        return Some((Lu::Mois(socle::valeur_de_texte::nombre_en_tete::<NombreDeMois>(&texte)?.0), suite));
    }
    // « les 15 premiers jours ».
    let texte_du_temps = if apres_premiers.len() < reste.len() { format!("{} {}", mots[..mots.len() - reste.len()].join(" "), apres_premiers.join(" ")) } else { texte.clone() };
    if let Some((temps, suite)) = TempsDit::en_tete(&texte_du_temps) {
        // « huit premières heures supplémentaires » : huit heures, et de quelles heures.
        let compte = if suite.trim_start().starts_with("supplémentaires") { apres_premiers } else { mots_de_la_suite(mots, suite)? };
        return Some((Lu::Temps(temps), compte));
    }
    let unite: fn(Taux) -> Lu = match reste.first().map(String::as_str) {
        Some("%") => Lu::Taux,
        Some("point" | "points") => Lu::Points,
        Some("km") => return Some((Lu::Kilometres(Kilometres::dits(n)), reste.get(1..)?)),
        Some("euros" | "€") => return Some((Lu::Montant(socle::valeur_de_texte::nombre_en_tete::<Montant>(&texte)?.0), reste.get(1..)?)),
        _ => return Some((Lu::Nombre(n), reste)),
    };
    let (taux, _) = socle::valeur_de_texte::nombre_en_tete::<Taux>(&texte)?;
    Some((unite(taux), reste.get(1..)?))
}

/// « 750 salariés et plus », ou « 250 à moins de 750 salariés » : au moins tant de salaries.
fn au_moins_tant_de_salaries(mots: &[String]) -> Option<(Effectif, &[String])> {
    let suit = |suite: &[String], dits: &[&str]| suite.len() >= dits.len() && suite.iter().zip(dits).all(|(a, b)| a == b);
    if let Some((n, suite)) = salaries_en_tete(mots) {
        return suit(suite, &["et", "plus"]).then(|| (n, &suite[2..]));
    }
    let texte = mots.join(" ");
    let (n, suite) = socle::valeur_de_texte::nombre_en_tete::<Effectif>(&texte)?;
    let suite = mots_de_la_suite(mots, suite)?;
    (suit(suite, &["à", "moins", "de"]) && salaries_en_tete(&suite[3..]).is_some()).then_some((n, suite))
}

/// Les derniers de ces mots, ceux que dit `suite`.
fn mots_de_la_suite<'a>(mots: &'a [String], suite: &str) -> Option<&'a [String]> {
    let mut reste = suite.trim();
    let mut n = 0;
    for mot in mots.iter().rev() {
        let Some(avant) = reste.strip_suffix(mot.as_str()) else { break };
        reste = avant.trim_end();
        n += 1;
    }
    reste.is_empty().then(|| &mots[mots.len() - n..])
}

/// Tant de salaries, et ce qui suit.
fn salaries_en_tete(mots: &[String]) -> Option<(Effectif, &[String])> {
    let texte = mots.join(" ");
    let (n, suite) = socle::valeur_de_texte::nombre_en_tete::<Effectif>(&texte)?;
    let (salaries, suite) = mots_de_la_suite(mots, suite)?.split_first()?;
    ["salariés", "salaries", "agents"].contains(&salaries.as_str()).then_some((n, suite))
}

fn duree_en_tete(mots: &[String]) -> Option<(Duree<EnMois>, &[String])> {
    let texte = mots.join(" ");
    let (d, suite) = Duree::<EnMois>::en_tete(&texte)?;
    Some((d, mots_de_la_suite(mots, suite)?))
}

/// Le jour par lequel commencent ces mots (« 1er janvier 2026 », « 31 12 2025 », « 01012026 »), et ce qui le suit.
fn jour_en_tete(mots: &[String]) -> Option<(Jour, &[String])> {
    if let [colle, suite @ ..] = mots {
        if colle.len() == 8 && colle.chars().all(|c| c.is_ascii_digit()) {
            return Some((socle::mois::jour_en_mots(colle.get(..2)?, colle.get(2..4)?, colle.get(4..)?)?, suite));
        }
    }
    match mots {
        // « 1 er janvier 2026 », tel qu'un PDF le rend.
        [j, er, m, a, suite @ ..] if er == "er" => Some((socle::mois::jour_en_mots(j, m, a)?, suite)),
        [j, m, a, suite @ ..] => Some((socle::mois::jour_en_mots(j, m, a)?, suite)),
        _ => None,
    }
}

/// « 01/01/2025 ».
fn en_chiffres(mots: &[String]) -> bool {
    matches!(mots, [j, m, a, ..] if [j, m, a].map(String::len) == [2, 2, 4] && [j, m, a].iter().all(|n| n.chars().all(|c| c.is_ascii_digit())))
}

/// CE QUI DATE UN TEXTE : le seul jour qu'il dit, celui d'une loi, ou la seule annee que dit son titre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateDUnTexte {
    Vigueur(Jour),
    DUneLoi(Jour),
    DeLAnnee(Annee),
}

impl DateDUnTexte {
    pub fn jour(self) -> Jour {
        match self {
            DateDUnTexte::Vigueur(j) | DateDUnTexte::DUneLoi(j) => j,
            DateDUnTexte::DeLAnnee(a) => a.premier_jour(),
        }
    }
}

pub(crate) fn date_d_un_texte(date: &str) -> Option<DateDUnTexte> {
    let balise = |b: &str| date.strip_prefix(&format!("<{}>", b))?.strip_suffix(&format!("</{}>", b)).map(str::to_string);
    if let Some(vigueur) = balise("DATE_DEBUT").or_else(|| balise("DATE_FIN")) {
        let [annee, mois, jour] = vigueur.split('-').collect::<Vec<_>>()[..] else { return None };
        return socle::mois::jour_en_mots(jour, mois, annee).map(DateDUnTexte::Vigueur);
    }
    let mots = en_mots(date);
    if let [loi, numero, _, _, du, jour @ ..] = &mots[..] {
        if [loi, numero, du].map(String::as_str) == ["loi", "n°", "du"] {
            return jour_en_tete(jour).map(|(j, _)| DateDUnTexte::DUneLoi(j));
        }
    }
    let jours: Vec<Jour> = (0..mots.len()).filter_map(|i| mots.get(i..).and_then(jour_en_tete)).map(|(j, _)| j).collect();
    if let [seul] = jours[..] {
        return Some(DateDUnTexte::Vigueur(seul));
    }
    let annees: Vec<Annee> = mots.iter().filter(|m| m.len() == 4).filter_map(|m| annee_en_tete(std::slice::from_ref(m)).map(|(a, _)| a)).collect();
    match annees[..] {
        // Un jour dit a cote de l'annee ne se perd pas.
        [seule] if !mots.iter().any(|m| mois_nomme(m).is_some()) => Some(DateDUnTexte::DeLAnnee(seule)),
        _ => None,
    }
}

/// « octobre 2027 ».
fn mois_civil_en_tete(mots: &[String]) -> Option<(socle::mois::Mois, &[String])> {
    let [mois, annee, suite @ ..] = mots else { return None };
    Some((socle::mois::jour_en_mots("1", mois, annee).filter(|_| mois_nomme(mois).is_some())?.mois_civil(), suite))
}

fn annee_en_tete(mots: &[String]) -> Option<(Annee, &[String])> {
    let (annee, suite) = mots.split_first()?;
    Some((socle::mois::jour_en_mots("1", "janvier", annee)?.annee(), suite))
}

/// Ce qui suit le numero et le jour d'un texte (« 2026-1240 du 22 decembre 2026 »).
fn texte_numerote(mots: &[String]) -> Option<&[String]> {
    let numeros = mots.iter().take_while(|m| m.chars().all(|c| c.is_ascii_digit())).count();
    let (du, reste) = mots.get(numeros..).filter(|_| numeros > 0)?.split_first()?;
    (du == "du").then(|| jour_en_tete(reste)).flatten().map(|(_, suite)| suite)
}

/// L'article par lequel commencent ces mots (« l. 241-3 » : « L241-3 »), et ce qui le suit.
fn article_en_tete(mots: &[String]) -> Option<(String, &[String])> {
    let (partie, reste) = match mots.split_first() {
        Some((p, reste)) if ["l", "r", "d"].contains(&p.as_str()) => (p.to_uppercase(), reste),
        _ => (String::new(), mots),
    };
    let numeros = reste.iter().take_while(|m| m.chars().all(|c| c.is_ascii_digit())).count();
    (numeros > 0).then(|| (format!("{}{}", partie, reste[..numeros].join("-")), &reste[numeros..]))
}
