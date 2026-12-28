//! LE MAINTIEN DE SALAIRE D'UN ARRET DE TRAVAIL : ce que la loi et la convention garantissent, lu une fois, sous une seule
//! forme (`MaintienDeSalaire`). Le module dit le droit ; il ne compte pas les jours d'un arret ni ne fait la paie
//! (`engagement::maintien`).
//!
//! - La loi : L1226-1 (une annee d'anciennete ; pas pour les intermittents), D1226-1 (90 % puis deux tiers de la
//!   remuneration brute), D1226-2 (dix jours de plus par cinq ans au-dela de la premiere annee, quatre-vingt-dix au plus),
//!   D1226-3 (sept jours de carence, sauf accident du travail et maladie professionnelle), D1226-4 (les douze mois
//!   anterieurs), D1226-5 (les indemnites journalieres se deduisent), D1226-8 (l'anciennete au premier jour de l'absence), L3142-2 (le deuil d'un enfant : la remuneration entiere) :
//!   `atelier/reference/sources/code-du-travail/articles-20261015.md` ; les nombres dans `permanents-base.json`.
//! - La convention : `clauses-conventionnelles-base.json`, section `maintien_de_salaire` de chaque IDCC, chaque article lu
//!   dans le texte de la convention (`conventions/`, `textes releve-conventions article`). Une
//!   tranche dure des jours, des mois de calendrier (la 1285, X.4.6) ou tant que la caisse verse ses indemnites (la 1285,
//!   X.4.7).

use crate::avis::{Raison, Selon};
use crate::dit;
use crate::natures::Nature;
use crate::clauses;
use socle::date::{Anciennete, Duree, EnJours, EnMois};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Taux};
use socle::valeur_de_texte::{Designation, FractionDeTexte, Lue, ValeurDeTexte};

/// Ce qui a cause l'arret, quand un texte peut maintenir le salaire (une maladie, un accident, certains conges) : le champ `origine` d'un motif S21.G00.60.001 de
/// `arrets-base.json` (`crate::arrets`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origine {
    Maladie,
    AccidentDuTravail,
    MaladieProfessionnelle,
    Trajet,
    Maternite,
    Adoption,
    DeuilDEnfant,
}

impl Designation for Origine {}

impl Origine {
    /// L'origine d'un motif d'arret (`arrets-base.json`), ou `None` pour un motif qui n'appelle pas de maintien (ou
    /// que la norme ne connait pas).
    pub fn du_motif(code: crate::arrets::MotifDArret) -> R<Option<Origine>> {
        Ok(crate::arrets::motif_d_arret(code)?.and_then(|m| m.origine))
    }

    /// Une maladie ou un accident, quelle qu'en soit la cause : l'incapacite de L1226-1. Un conge (la maternite, l'adoption, le
    /// deuil d'un enfant) n'en est pas une.
    pub fn d_une_incapacite(self) -> bool {
        match self {
            Origine::Maladie | Origine::AccidentDuTravail | Origine::MaladieProfessionnelle | Origine::Trajet => true,
            Origine::Maternite | Origine::Adoption | Origine::DeuilDEnfant => false,
        }
    }

    /// L'accident du travail et la maladie professionnelle : pas de carence legale (D1226-3), et l'indemnite journaliere
    /// de la caisse court des le lendemain de l'arret (CSS L433-1), au lieu du quatrieme jour (R323-1).
    pub fn professionnelle(self) -> bool {
        matches!(self, Origine::AccidentDuTravail | Origine::MaladieProfessionnelle)
    }
}

/// Combien dure une tranche : une duree de droit, en jours ou en mois (des mois de calendrier comptent de date a date
/// depuis le premier jour qu'elle indemnise), ou tant que la caisse verse ses indemnites journalieres, jusqu'a la fin de
/// l'arret.
#[derive(Debug, Clone, PartialEq)]
pub enum DureeDUneTranche {
    Jours(Duree<EnJours>),
    Mois(Duree<EnMois>),
    PendantLesIndemnites,
    /// Tout le conge que la loi donne (la maternite, l'adoption, le deuil d'un enfant).
    PendantLeConge,
}

impl ValeurDeTexte for DureeDUneTranche {
    /// `{"jours": 30}`, `{"mois": 3}`, `"pendant_les_indemnites"`.
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<DureeDUneTranche, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "snake_case")]
        enum DesIndemnites {
            PendantLesIndemnites,
            PendantLeConge,
        }
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Ecrite {
            DesIndemnites(DesIndemnites),
            Mois(Lue<Duree<EnMois>>),
            Jours(Lue<Duree<EnJours>>),
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::DesIndemnites(DesIndemnites::PendantLesIndemnites) => DureeDUneTranche::PendantLesIndemnites,
            Ecrite::DesIndemnites(DesIndemnites::PendantLeConge) => DureeDUneTranche::PendantLeConge,
            Ecrite::Mois(m) => DureeDUneTranche::Mois(m.0),
            Ecrite::Jours(j) => DureeDUneTranche::Jours(j.0),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            DureeDUneTranche::Jours(d) => d.se_lit_dans(texte),
            DureeDUneTranche::Mois(d) => d.se_lit_dans(texte) || socle::valeur_de_texte::mois_qui_se_suivent(texte, *d),
            DureeDUneTranche::PendantLesIndemnites => texte.contains("pendant la période de versement des indemnités journalières"),
            DureeDUneTranche::PendantLeConge => ["Pendant la durée du congé", "Pendant la durée légale du congé", "Pendant la durée de ce congé", "pendant la période légale de suspension du contrat de travail"].iter().any(|m| texte.contains(m)),
        }
    }
}

/// Une tranche : sa duree et ce qu'elle garantit.
#[derive(Debug, Clone, PartialEq)]
pub struct Tranche {
    pub duree: DureeDUneTranche,
    pub taux: PartMaintenue,
}

impl ValeurDeTexte for Tranche {
    /// `{"duree": {"mois": 3}, "taux": 100}`.
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Tranche, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Ecrite {
            duree: Lue<DureeDUneTranche>,
            taux: Lue<PartMaintenue>,
        }
        let e = <Ecrite as serde::Deserialize>::deserialize(d)?;
        Ok(Tranche { duree: e.duree.0, taux: e.taux.0 })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.duree.se_lit_dans(texte) && self.taux.se_lit_dans(texte)
    }
}

/// Sur quoi porte le pourcentage garanti : `brut` ou `net` dans `clauses-conventionnelles-base.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Base {
    Brut,
    Net,
}

impl Designation for Base {}

/// D'OU SE COMPTENT LES JOURS DEJA INDEMNISES qui raccourcissent un maintien : chaque texte a le sien.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepartDuCompte {
    /// Les mois d'avant la periode de paie.
    AvantLaPaie,
    /// Les mois d'avant l'arret.
    AvantLArret,
    /// Les mois qui suivent le premier jour du premier arret indemnise.
    DepuisLePremierArret,
    /// L'annee civile de l'arret.
    AnneeCivile,
}

impl Designation for DepartDuCompte {}

/// La periode dont les jours deja indemnises se comptent, et ses mois.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JoursDejaIndemnises {
    AvantLaPaie(Duree<EnMois>),
    AvantLArret(Duree<EnMois>),
    DepuisLePremierArret(Duree<EnMois>),
    AnneeCivile,
}

/// « des 12 mois qui précèdent l'arrêt », pour la case qui les demande.
impl std::fmt::Display for JoursDejaIndemnises {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            JoursDejaIndemnises::AvantLaPaie(mois) | JoursDejaIndemnises::AvantLArret(mois) => write!(f, "des {} qui précèdent l'arrêt", mois),
            JoursDejaIndemnises::DepuisLePremierArret(mois) => write!(f, "des {} qui suivent le premier jour du premier arrêt indemnisé", mois),
            JoursDejaIndemnises::AnneeCivile => write!(f, "de l'année civile de l'arrêt"),
        }
    }
}

impl JoursDejaIndemnises {
    /// Ce que la convention en ecrit : des mois, sauf l'annee civile.
    fn de(compte: &clauses::CompteDesJoursIndemnises) -> R<JoursDejaIndemnises> {
        Ok(match (compte.depuis, compte.durant) {
            (DepartDuCompte::AvantLaPaie, Some(mois)) => JoursDejaIndemnises::AvantLaPaie(mois),
            (DepartDuCompte::AvantLArret, Some(mois)) => JoursDejaIndemnises::AvantLArret(mois),
            (DepartDuCompte::DepuisLePremierArret, Some(mois)) => JoursDejaIndemnises::DepuisLePremierArret(mois),
            (DepartDuCompte::AnneeCivile, None) => JoursDejaIndemnises::AnneeCivile,
            (DepartDuCompte::AnneeCivile, Some(_)) | (_, None) => {
                return Err(socle::echec::cle(socle::mots!("La période des jours déjà indemnisés d'une convention livrée ne se lit pas."), "clauses-conventionnelles-base.json"))
            }
        })
    }
}

/// LE MAINTIEN DE SALAIRE : ce qu'un texte garantit pour un arret, a l'anciennete du salarie.
#[derive(Debug, Clone, PartialEq)]
pub struct MaintienDeSalaire {
    /// Le texte, pour les phrases : « la loi », « la convention 1285 » ; ses articles sont dans `selon`.
    pub texte: String,
    pub base: Base,
    pub carence: Duree<EnJours>,
    pub tranches: Vec<Tranche>,
    /// « un montant total superieur a la remuneration nette qu'il aurait effectivement percue » est exclu.
    pub plafond_net: bool,
    /// La convention donne la subrogation a tout salarie ; la loi ne la donne pas.
    pub subrogation: bool,
    /// Aucun : ses jours ne s'epuisent pas (un accident du travail de la 1285, un conge de maternite).
    pub deja_indemnises: Option<JoursDejaIndemnises>,
    pub selon: Selon,
}

/// Le droit d'un salarie a un maintien, ou pourquoi il n'en a pas.
#[derive(Debug, Clone, PartialEq)]
pub enum Droit {
    Du(MaintienDeSalaire),
    PasDu(Raison),
}

/// CE QU'UN TEXTE GARANTIT DU SALAIRE : un pourcentage (« 90 % »), une fraction (« deux tiers », « 66,66 % » : les memes
/// deux tiers coupes au centieme), exacte jusqu'au montant, ou tout (« intégralement », « à plein tarif »). La donnee l'ecrit
/// `90`, `{"numerateur": 2, "denominateur": 3}` ou `"entier"`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(untagged)]
pub enum PartMaintenue {
    Entier(Entier),
    Fraction(FractionDeTexte),
    Taux(#[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")] Taux),
}

/// Tout le salaire.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Entier {
    Entier,
}

impl PartMaintenue {
    pub fn en_coefficient(self) -> Coefficient {
        match self {
            PartMaintenue::Entier(Entier::Entier) => Coefficient::UN,
            PartMaintenue::Fraction(f) => f.de(Coefficient::UN),
            PartMaintenue::Taux(t) => t.en_coefficient(),
        }
    }
}

impl ValeurDeTexte for PartMaintenue {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PartMaintenue, D::Error> {
        <PartMaintenue as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            PartMaintenue::Entier(Entier::Entier) => ["intégralement", "plein tarif", "salaire intégral", "plein salaire", "le salaire des intéressées est maintenu", "maintien de la rémunération", "maintien de son salaire"].iter().any(|m| texte.contains(m)),
            PartMaintenue::Fraction(f) => f.se_lit_dans(texte),
            PartMaintenue::Taux(t) => t.se_lit_dans(texte),
        }
    }
}

/// « 90 % », « 2/3 ».
impl std::fmt::Display for PartMaintenue {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            PartMaintenue::Entier(Entier::Entier) => write!(f, "{} %", socle::texte::virgule(Taux::CENT_POUR_CENT)),
            PartMaintenue::Fraction(n) => write!(f, "{}", n),
            PartMaintenue::Taux(t) => write!(f, "{} %", socle::texte::virgule(*t)),
        }
    }
}

// ------------------------------------------------------------------ la loi

/// Ce que la loi garantit (L1226-1, D1226-1 a D1226-3, D1226-8) a un salarie de cette nature et de cette anciennete au
/// premier jour de l'absence.
pub fn legal(nature: &Nature, anciennete: Anciennete, origine: Origine) -> R<Droit> {
    let rg = crate::permanents::regles()?;
    let section = &rg.maintien_de_salaire;
    match origine {
        // L3142-2 : aucune anciennete, aucune carence, tout le conge ; l'employeur est subroge de plein droit (CSS, L331-9).
        Origine::DeuilDEnfant => {
            // Paye au cachet, au jour ou a l'heure : la paie est ce que sa carte porte, rien ne s'en retire.
            if !nature.mensuelle() {
                return Ok(Droit::PasDu(Raison::de(dit!("rien ne se retire de sa paie, laissez sur sa carte ce qu'il aurait fait ces jours-là"), &section.deuil_d_un_enfant.source)));
            }
            return Ok(Droit::Du(MaintienDeSalaire {
                texte: "la loi".into(),
                base: Base::Brut,
                carence: Duree::NULLE,
                tranches: vec![Tranche { duree: DureeDUneTranche::PendantLeConge, taux: PartMaintenue::Entier(Entier::Entier) }],
                plafond_net: false,
                subrogation: true,
                deja_indemnises: None,
                selon: Selon::from(&section.deuil_d_un_enfant.source),
            }));
        }
        Origine::Maternite | Origine::Adoption => return Ok(Droit::PasDu(Raison::de(dit!("la loi ne maintient pas le salaire pendant ce congé"), &section.droit.source))),
        Origine::Maladie | Origine::AccidentDuTravail | Origine::MaladieProfessionnelle | Origine::Trajet => {}
    }
    if let Some(refus) = crate::permanents::droit_au_maintien(Some(nature), anciennete)? {
        return Ok(Droit::PasDu(refus));
    }
    let selon = section.tranches.iter().fold(Selon::from(&section.droit.source).avec(&section.carence.source), |s, t| s.avec(&t.source)).avec(&section.majoration.source);
    let carence = crate::permanents::jours_de_carence(origine.professionnelle(), origine == Origine::Trajet)?;
    let tranches = crate::permanents::duree_du_maintien(anciennete)?;
    Ok(Droit::Du(MaintienDeSalaire {
        texte: "la loi".into(),
        base: Base::Brut,
        carence,
        tranches,
        plafond_net: false,
        subrogation: false,
        deja_indemnises: Some(JoursDejaIndemnises::AvantLaPaie(crate::regles::regles()?.indemnites_deja_percues.durant)),
        selon,
    }))
}

// ------------------------------------------------------------------ la convention

/// Ce que la convention `idcc` garantit pour un arret de cette origine a cette anciennete (au premier jour de l'absence) ;
/// `None` quand elle ne prevoit rien (la loi seule s'applique).
pub fn conventionnel(idcc: Option<&crate::fiche::Idcc>, anciennete: Anciennete, origine: Origine) -> R<Option<Droit>> {
    let table = clauses::table()?;
    let sections = table.convention(idcc).and_then(|c| c.maintien_de_salaire.as_ref());
    let Some(m) = sections.and_then(|l| l.iter().find(|m| m.principe.couvre.contains(&origine))) else { return Ok(None) };
    let mut selon = Selon::from(&m.principe.source);
    let ouvert = match &m.anciennete {
        Some(a) => {
            selon = selon.avec(&a.source);
            a.anciennete.atteintes(anciennete)
        }
        None => true,
    };
    let avant = m.avant.as_ref().filter(|a| !ouvert && a.couvre.contains(&origine));
    let trouvees = match (avant, ouvert) {
        (Some(a), _) => Some((&a.tranches, &a.source)).filter(|_| a.anciennete.atteintes(anciennete)),
        (None, true) => m.lignes.iter().filter(|l| l.anciennete.is_none_or(|a| a.atteintes(anciennete))).last().map(|l| (&l.tranches, &l.source)),
        (None, false) => None,
    };
    let Some((tranches, source)) = trouvees else {
        let demandee = match (avant, &m.anciennete) {
            (Some(a), _) => Some((a.anciennete.debut(), &a.source)),
            (None, Some(a)) if !ouvert => Some((a.anciennete.debut(), &a.source)),
            _ => None,
        };
        return Ok(Some(Droit::PasDu(match demandee {
            Some((d, source)) => Raison::de(dit!("{} mois d'ancienneté à son premier jour, votre convention en demande {}", anciennete.mois_dits_au_dixieme(), d.mois_dits()), source),
            None => Raison::de(dit!("votre convention ne dit rien pour cette ancienneté"), selon),
        })));
    };
    selon = selon.avec(source);
    let mut tranches = tranches.clone();
    if let Some(maj) = &m.majoration {
        tranches = maj.allonger(tranches, anciennete)?;
        selon = selon.avec(&maj.source);
    }
    selon = m.deja_indemnises.iter().map(|d| &d.source).chain(m.carence.iter().map(|c| c.source())).chain([&m.plafond_net, &m.subrogation].into_iter().flatten().map(|f| &f.source)).fold(selon, |s, t| s.avec(t));
    Ok(Some(Droit::Du(MaintienDeSalaire {
        texte: clauses::nom(idcc),
        base: m.principe.base,
        carence: match &m.carence {
            Some(c) => c.jours(),
            None => Duree::NULLE,
        },
        tranches,
        plafond_net: m.plafond_net.is_some(),
        subrogation: m.subrogation.is_some(),
        deja_indemnises: m.deja_indemnises.as_ref().map(JoursDejaIndemnises::de).transpose()?,
        selon,
    })))
}

// ------------------------------------------------------------------ la phrase

/// Le regime en une phrase : « la convention 1285 : 3 mois à 100 % puis 3 mois à 75 % du salaire brut,
/// sans carence ».
pub fn phrase(r: &MaintienDeSalaire) -> String {
    let tr: Vec<String> = r
        .tranches
        .iter()
        .map(|t| {
            match t.duree {
                DureeDUneTranche::Jours(d) => format!("{} à {}", d, t.taux),
                DureeDUneTranche::Mois(d) => format!("{} à {}", d, t.taux),
                DureeDUneTranche::PendantLesIndemnites => format!("{} tant que la caisse indemnise", t.taux),
                DureeDUneTranche::PendantLeConge => format!("{} pendant tout le congé", t.taux),
            }
        })
        .collect();
    format!(
        "{} : {} du salaire {}, {}",
        r.texte,
        tr.join(" puis "),
        if r.base == Base::Net { "net" } else { "brut" },
        if r.carence.nulle() { "sans carence".to_string() } else { format!("après {} de carence", r.carence) }
    )
}
