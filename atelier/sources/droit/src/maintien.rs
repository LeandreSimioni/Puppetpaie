use crate::avis::{Raison, Selon};
use crate::dit;
use crate::natures::Nature;
use crate::clauses;
use socle::conditions::{AvecSubrogation, PlafondNet};
use socle::date::{Anciennete, Duree, EnJours, EnMois};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Taux};
use socle::valeur_de_texte::{Designation, FractionDeTexte, Lue, ValeurDeTexte};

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

    pub fn d_une_incapacite(self) -> bool {
        match self {
            Origine::Maladie | Origine::AccidentDuTravail | Origine::MaladieProfessionnelle | Origine::Trajet => true,
            Origine::Maternite | Origine::Adoption | Origine::DeuilDEnfant => false,
        }
    }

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
    PendantLeConge,
}

impl ValeurDeTexte for DureeDUneTranche {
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

#[derive(Debug, Clone, PartialEq)]
pub struct Tranche {
    pub duree: DureeDUneTranche,
    pub taux: PartMaintenue,
}

impl ValeurDeTexte for Tranche {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepartDuCompte {
    AvantLaPaie,
    AvantLArret,
    DepuisLePremierArret,
    AnneeCivile,
}

impl Designation for DepartDuCompte {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JoursDejaIndemnises {
    AvantLaPaie(Duree<EnMois>),
    AvantLArret(Duree<EnMois>),
    DepuisLePremierArret(Duree<EnMois>),
    AnneeCivile,
}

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
    pub plafond_net: PlafondNet,
    pub subrogation: AvecSubrogation,
    pub deja_indemnises: Option<JoursDejaIndemnises>,
    pub selon: Selon,
}

/// Le droit d'un salarie a un maintien, ou pourquoi il n'en a pas.
#[derive(Debug, Clone, PartialEq)]
pub enum Droit {
    Du(MaintienDeSalaire),
    PasDu(Raison),
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(untagged)]
pub enum PartMaintenue {
    Entier(Entier),
    Fraction(FractionDeTexte),
    Taux(#[serde(deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")] Taux),
}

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

/// Ce que la loi garantit a un salarie de cette nature et de cette anciennete au premier jour de l'absence.
pub fn legal(nature: &Nature, anciennete: Anciennete, origine: Origine) -> R<Droit> {
    let section = crate::grammaire::calculs()?.mesures.maintien_de_salaire.clone();
    let livrees = &crate::permanents::regles()?.maintien_de_salaire;
    let absent = || socle::fichiers::absent("le texte du congé pour le deuil d'un enfant");
    let deuil = &crate::source::Fondement::reunis(vec![&livrees.deuil_d_un_enfant.source, &livrees.subrogation_du_deuil.source]).ok_or_else(absent)?;
    match origine {
        Origine::DeuilDEnfant => {
            if !nature.mensuelle() {
                return Ok(Droit::PasDu(Raison::de(dit!("rien ne se retire de sa paie, laissez sur sa carte ce qu'il aurait fait ces jours-là"), deuil)));
            }
            return Ok(Droit::Du(MaintienDeSalaire {
                texte: "la loi".into(),
                base: Base::Brut,
                carence: Duree::NULLE,
                tranches: vec![Tranche { duree: DureeDUneTranche::PendantLeConge, taux: PartMaintenue::Entier(Entier::Entier) }],
                plafond_net: PlafondNet::si(false),
                subrogation: AvecSubrogation::si(true),
                deja_indemnises: None,
                selon: Selon::from(deuil),
            }));
        }
        Origine::Maternite | Origine::Adoption => return Ok(Droit::PasDu(Raison::de(dit!("la loi ne maintient pas le salaire pendant ce congé"), &section.droit.source))),
        Origine::Maladie | Origine::AccidentDuTravail | Origine::MaladieProfessionnelle | Origine::Trajet => {}
    }
    if let Some(refus) = crate::permanents::droit_au_maintien(Some(nature), anciennete)? {
        return Ok(Droit::PasDu(refus));
    }
    let selon = section.tranches.iter().fold(Selon::from(&section.droit.source).avec(&section.carence.source), |s, t| s.avec(&t.source)).avec(&section.allongement.source);
    let carence = crate::permanents::jours_de_carence(origine)?;
    let tranches = crate::permanents::duree_du_maintien(anciennete)?;
    Ok(Droit::Du(MaintienDeSalaire {
        texte: "la loi".into(),
        base: Base::Brut,
        carence,
        tranches,
        plafond_net: PlafondNet::si(false),
        subrogation: AvecSubrogation::si(false),
        deja_indemnises: Some(JoursDejaIndemnises::AvantLaPaie(crate::grammaire::calculs()?.mesures.indemnites_deja_percues.durant)),
        selon,
    }))
}

// ------------------------------------------------------------------ la convention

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
        tranches = maj.allongement().allonger(tranches, anciennete)?;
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
        plafond_net: PlafondNet::si(m.plafond_net.is_some()),
        subrogation: AvecSubrogation::si(m.subrogation.is_some()),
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
