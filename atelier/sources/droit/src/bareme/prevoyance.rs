//! LA PREVOYANCE DE BRANCHE DES PERMANENTS : ce que la convention collective impose, lu dans
//! `donnees/prevoyance-conventionnelle-base.json`, rangé dans le programme, par sa forme (`Catalogue`), une fois par
//! processus (`socle::forme::livree`). Le catalogue porte le minimum de la branche ; ce que la compagnie souscrit se dit sur sa fiche
//! (`prevoyance_permanents`), et le moteur le confronte a ce minimum.

use super::{alsace_moselle, nom_du_salarie, ChampsEntreprise, Jour, Mutuelle, SalarieDuContrat};
use socle::date::Anciennete;
use socle::echec::{Classe, Lieu, R};
use crate::assiette::Assiette;
use crate::fiche::{CaseARemplir, CasePieceEntreprise, CasePieceSalarie, ExtensionT2, Idcc, Lue};
use crate::forme_bareme::Composant79;
use crate::natures::AuMois;
use crate::avis::{texte_de, Avis};
use crate::dit;
use crate::source::Fondement;
use socle::grandeurs::{Montant, Taux};
use socle::texte::pourcent;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::source::forme_notee as forme;

forme! {
    /// `prevoyance-conventionnelle-base.json`, entier : le plancher national des cadres, et le regime de chaque
    /// convention relevee, dans l'ordre du fichier.
    pub struct Catalogue {
        pub obligation_cadre: ObligationCadre,
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        pub conventions: Vec<(Idcc, Regime)>,
    }
}

forme! {
    /// Le plancher national des cadres, quelle que soit la convention : un taux de la tranche 1, et la part de
    /// l'employeur (l'accord du 17/11/2017, art. 1er, l'oblige a verser la cotisation : `source`), celle d'un cadre dont
    /// la convention n'a pas de bloc `obligatoire_cadre`.
    pub struct ObligationCadre {
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub taux_t1: Taux,
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub part_patronale: Taux,
    }
}

forme! {
    /// Le regime d'une convention collective : ses cotisations, qui en beneficie, ses options, sa sante.
    pub struct Regime {
        pub libelle: String,
        pub organisme: String,
        /// Le texte qui le porte, tel qu'un message le cite.
        pub texte: String,
        pub en_vigueur: Jour,
        pub etat: String,
        /// Faux : les taux sont releves, pas confirmes, et le moteur ne paie pas. Absent : confirme.
        pub applicable: Option<bool>,
        /// Ce qui reste a verifier d'un regime qui n'est pas applicable.
        pub a_confirmer: Option<String>,
        /// Le texte fixe la repartition, pas le taux : celui du contrat de l'entreprise, sur sa fiche.
        pub contrat_requis: Option<bool>,
        pub obligatoire: Bloc,
        pub obligatoire_cadre: Option<Bloc>,
        pub beneficiaires: Beneficiaires,
        pub options: Option<Options>,
        pub sante_minimum: Option<SanteMinimum>,
        pub financement_paritarisme: Option<Financement>,
        pub annexes: Option<BTreeMap<crate::fiche::AnnexeConvention, Annexe>>,
        pub sante: Option<Sante>,
    }
}

forme! {
    /// Une cotisation de prevoyance (tous, ou les cadres) : tranche 1, tranche 2, repartition, et ce qui change a une date.
    pub struct Bloc {
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub taux: Option<Taux>,
        /// L'assiette de la tranche 1 (celle du bloc `obligatoire` s'applique) et la part de l'employeur, que le catalogue
        /// dit pour chaque bloc.
        pub base: Option<Assiette>,
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub part_patronale: Taux,
        pub tranche_2: Option<Tranche2>,
        pub ventilation: Option<Ventilation>,
        pub a_partir_du: Option<BTreeMap<Jour, Changement>>,
    }
}

forme! {
    /// La tranche 2 d'un bloc : son taux, quand le texte le fixe (sans lui, celui du contrat de la compagnie), son
    /// assiette, le composant de la base 31 de la DSN (S21.G00.79.001) qu'elle declare sur cette assiette, avec sa source,
    /// et sa part patronale quand le texte la distingue de celle du bloc.
    pub struct Tranche2 {
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub taux: Option<Taux>,
        pub base: Assiette,
        pub composant_79: Composant79,
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub part_patronale: Option<Taux>,
    }
}

forme! {
    /// La part d'un taux par garantie.
    pub struct Ventilation {
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub deces: Taux,
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub incapacite_invalidite: Taux,
    }
}

forme! {
    /// Ce qu'un bloc prend a une date : ses nouveaux taux.
    pub struct Changement {
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub taux: Option<Taux>,
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub t2: Option<Taux>,
        pub ventilation: Option<Ventilation>,
    }
}

forme! {
    /// Qui beneficie du regime, et apres combien de mois d'anciennete dans la branche.
    pub struct Beneficiaires {
        /// Faux : la convention n'a pas de regime pour ses non cadres.
        pub non_cadres: Option<bool>,
        #[serde(deserialize_with = "Anciennete::en_mois_entiers")]
        pub ouverture_cadre_mois: Anciennete,
        #[serde(deserialize_with = "Anciennete::en_mois_entiers")]
        pub ouverture_non_cadre_mois: Anciennete,
    }
}

forme! {
    pub struct Options {
        pub extension_t2: Extension,
    }
}

forme! {
    /// L'extension facultative a la tranche 2 : son taux pour tous, ou pour les cadres seuls.
    pub struct Extension {
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub tous: Option<Taux>,
        #[serde(default, deserialize_with = "socle::grandeurs::lu::court::option::deserialize")]
        pub cadres: Option<Taux>,
        pub base: Assiette,
        /// Le composant de la base 31 de la DSN (S21.G00.79.001) que declare l'extension sur `base`, avec sa source.
        pub composant_79: Composant79,
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub part_patronale: Taux,
    }
}

/// Des taux dates : chacun vaut de son jour au suivant.
pub type Datees = BTreeMap<Jour, Taux>;

forme! {
    /// La cotisation minimale de la sante des permanents, en % du plafond mensuel : le socle, et ce qu'une annexe impose.
    pub struct SanteMinimum {
        pub socle: Datees,
        pub annexes: Option<BTreeMap<crate::fiche::AnnexeConvention, Datees>>,
        pub part_patronale_minimum: Taux,
    }
}

forme! {
    /// Une contribution annuelle de l'entreprise, hors DSN et hors bulletin (le FCAP-SVP de la 3090).
    pub struct Financement {
        pub taux: Taux,
        /// L'assiette telle que le texte la dit, en mots : une phrase, que le calcul ne lit pas.
        #[serde(rename = "assiette")]
        pub assiette_dite: String,
        pub plancher: Montant,
        pub plafond: Montant,
    }
}

forme! {
    /// Ce qu'une annexe de la convention ajoute a son regime.
    pub struct Annexe {
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub taux: Taux,
        pub base: Assiette,
        #[serde(deserialize_with = "socle::grandeurs::lu::court::deserialize")]
        pub part_patronale: Taux,
    }
}

forme! {
    /// Le regime de sante de la branche : un taux au titre du seul salarie, et la part minimale de l'employeur.
    pub struct Sante {
        pub base: Assiette,
        pub taux: Datees,
        pub taux_alsace_moselle: Option<Datees>,
        /// La part minimale de l'employeur (L. 911-7), que le catalogue dit pour chaque regime de sante.
        pub part_patronale_minimum: Taux,
    }
}

/// Le catalogue livre, sous `donnees/`.
pub const CATALOGUE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("prevoyance-conventionnelle-base.json");

/// Le catalogue livre.
pub fn catalogue() -> R<Arc<Catalogue>> {
    static CACHE: OnceLock<Arc<Catalogue>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../../logiciel/donnees/prevoyance-conventionnelle-base.json"), socle::du_logiciel!("Le catalogue de la prévoyance de branche livré ne se lit pas."), Ok)
}

impl Catalogue {
    /// Le regime de la convention `idcc`, s'il est releve.
    pub fn regime(&self, idcc: &Idcc) -> Option<&Regime> {
        self.conventions.iter().find(|(k, _)| k == idcc).map(|(_, r)| r)
    }
}

/// Le financement du paritarisme de la convention `idcc` (le FCAP-SVP de la 3090), si elle en a un.
pub fn financement(idcc: &Idcc) -> R<Option<Financement>> {
    Ok(catalogue()?.regime(idcc).and_then(|r| r.financement_paritarisme.clone()))
}

/// La derniere des valeurs datees jusqu'a `jour` inclus (toutes sans jour), et son jour.
fn derniere<'a>(table: &'a Datees, jour: Option<&Jour>) -> Option<(&'a Jour, Taux)> {
    table.iter().filter(|(k, _)| jour.is_none_or(|j| *k <= j)).next_back().map(|(k, v)| (k, *v))
}

/// La convention a-t-elle un regime de sante a elle ?
pub fn a_un_regime_de_sante(ent: &ChampsEntreprise) -> R<bool> {
    let c = catalogue()?;
    Ok(ent.idcc.dite().and_then(|i| c.regime(i)).is_some_and(|r| r.sante.is_some()))
}

/// La complementaire sante que la CONVENTION fixe, quand elle en fixe une ; `None` si la convention n'a pas de section
/// `sante`.
pub(crate) fn sante_conventionnelle(ent: &ChampsEntreprise, sal: &SalarieDuContrat, au_mois: &AuMois, fin: Option<&Jour>) -> R<Option<Mutuelle>> {
    let c = catalogue()?;
    let Some(idcc) = ent.idcc.dite() else { return Ok(None) };
    let Some(sante) = c.regime(idcc).and_then(|r| r.sante.as_ref()) else { return Ok(None) };
    if super::sans_sante(sal, au_mois) {
        return Ok(Some(Mutuelle::Sans));
    }
    let Some((_, mut total)) = derniere(&sante.taux, fin) else {
        return Err(socle::refus!(
            "Complémentaire santé des permanents, convention {} : aucun taux \
en vigueur au {} dans le catalogue de branche.",
            idcc,
            match fin {
                Some(j) => j.iso(),
                None => "jour de la paie".to_string(),
            }
        ));
    };
    if let Some(local) = sante.taux_alsace_moselle.as_ref().filter(|t| !t.is_empty()).filter(|_| alsace_moselle(ent, sal)) {
        if let Some((_, local)) = derniere(local, fin) {
            total = local;
        }
    }
    let choix = ent.permanent.ouvrir(au_mois).sante_permanents.dite().and_then(|s| s.part_patronale.dite());
    let minimum = sante.part_patronale_minimum;
    // La part de l'employeur est celle que la compagnie a decidee (au moins le minimum de la convention) : elle seule la
    // connait.
    let Some(choix) = choix else {
        return Err(socle::refus!(
            "Fiche Employeur, « Santé des permanents », part employeur : à remplir. La convention {} en met au moins {} % \
à la charge de l'employeur ; la part de la compagnie est sur son contrat de complémentaire santé.",
            idcc,
            socle::grandeurs::ecrit::texte::dit(minimum)
        ));
    };
    let part: Taux = *choix;
    if part > Taux::CENT_POUR_CENT {
        return Err(socle::refus!("Fiche Employeur, « Santé des permanents », part employeur {} % : pas plus de 100.", socle::texte::virgule(part)));
    }
    let sous_un_minimum = match part < minimum {
        true => Some(Avis::avertir(
            dit!("La compagnie paie {} % de la complémentaire santé, votre convention lui en demande au moins {} % (fiche Employeur).", socle::texte::virgule(part), socle::texte::virgule(minimum)),
            &crate::avis::textes()?.sante_part_de_l_employeur_1285,
        )),
        false => None,
    };
    let base = sante.base.clone();
    Ok(Some(Mutuelle::Pose { base, total, pat: part.en_coefficient(), source: sante.source.clone(), sous_un_minimum }))
}

/// LE MINIMUM DE LA COMPLEMENTAIRE SANTE que la convention exige : son taux du plafond, d'ou il vient, et son texte.
#[derive(Debug, Clone)]
pub struct MinimumDeSante {
    pub taux: Taux,
    pub origine: String,
    pub source: Fondement,
}

/// `super::minimum_sante`.
pub fn minimum_sante(ent: &ChampsEntreprise, jour: Option<&Jour>) -> R<Option<MinimumDeSante>> {
    let c = catalogue()?;
    let Some(m) = ent.idcc.dite().and_then(|i| c.regime(i)).and_then(|r| r.sante_minimum.as_ref()) else { return Ok(None) };
    let annexe = ent.annexe_convention.dite();
    let (table, qui) = match annexe.and_then(|n| m.annexes.as_ref().and_then(|a| a.get(n)).map(|t| (n, t))) {
        Some((n, t)) => (t, format!("annexe {}", n)),
        None => (&m.socle, "socle".to_string()),
    };
    let source = texte_de(&m.source, &CATALOGUE, "sante_minimum")?;
    Ok(derniere(table, jour).map(|(depuis, taux)| MinimumDeSante { taux, origine: format!("{}, depuis le {}", qui, depuis.jj_mm_aaaa()), source: source.clone() }))
}

/// Le regime conventionnel de cette convention collective ; refuse quand la convention n'est pas relevee ou pas
/// confirmee.
pub fn regime(idcc: &Idcc) -> R<Regime> {
    let c = catalogue()?;
    let Some(reg) = c.regime(idcc) else {
        let connues: Vec<&str> = c.conventions.iter().map(|(k, _)| k.as_ref()).collect();
        return Err(socle::echec::refus_avec(
            socle::du_logiciel!("La prévoyance des permanents de cette convention collective n'est pas relevée."),
            Lieu {
                detail: Some(format!(
                    "Prévoyance des permanents : la convention collective {} n'est pas \
relevée.\n  \
Relevées à ce jour : {}.\n  \
Ce qui manque n'est pas du code -- le mécanisme est écrit -- mais \
un bloc de nombres : le titre << prévoyance >> de cette convention \
sur Légifrance (taux, assiette, répartition, conditions \
d'ouverture), à ajouter dans logiciel/donnees/prevoyance-\
conventionnelle-base.json avec sa source.\n  \
Tant qu'il manque, le moteur refuse de payer un permanent : une \
prévoyance oubliée ne se voit pas sur un bulletin, elle se \
découvre le jour où le salarié en a besoin.",
                    idcc,
                    if connues.is_empty() { "aucune".to_string() } else { connues.join(", ") }
                )),
                ..Lieu::default()
            },
        ));
    };
    if reg.applicable == Some(false) {
        return Err(socle::echec::refus_avec(
            socle::du_logiciel!("La prévoyance des permanents de cette convention n'est pas encore vérifiée."),
            Lieu {
                detail: Some(format!(
                    "Prévoyance des permanents, convention {} ({}) : les taux sont \
RELEVES mais pas confirmés, le moteur ne paie donc pas.\n  \
{}\n  \
Ce qui a été lu, à vérifier : {}.\n  \
Quand c'est fait : `applicable: true` dans \
donnees/prevoyance-conventionnelle-base.json.",
                    idcc,
                    reg.libelle,
                    match &reg.a_confirmer {
                        Some(a) => a.as_str(),
                        None => "(le catalogue ne le dit pas)",
                    },
                    resume(reg)
                )),
                ..Lieu::default()
            },
        ));
    }
    Ok(reg.clone())
}

/// Le bloc tel qu'il vaut ce jour-la : ses changements dates jusqu'a `jour` inclus, dans l'ordre.
fn bloc_au(b: &Bloc, jour: &Jour) -> R<Bloc> {
    let mut out = b.clone();
    for (_, c) in b.a_partir_du.iter().flatten().filter(|(d, _)| *d <= jour) {
        if c.taux.is_some() {
            out.taux = c.taux;
        }
        if let Some(t2) = c.t2 {
            out.tranche_2.as_mut().ok_or_else(|| socle::fichiers::absent("tranche_2"))?.taux = Some(t2);
        }
        if c.ventilation.is_some() {
            out.ventilation = c.ventilation.clone();
        }
        // Le nouveau taux vient avec son texte.
        if c.taux.is_some() || c.t2.is_some() {
            out.source = c.source.clone();
        }
    }
    Ok(out)
}

/// Le regime tel qu'il vaut ce jour-la (`a_partir_du`).
fn a_la_date(mut reg: Regime, jour: Option<&Jour>) -> R<Regime> {
    if let Some(j) = jour {
        reg.obligatoire = bloc_au(&reg.obligatoire, j)?;
        reg.obligatoire_cadre = reg.obligatoire_cadre.as_ref().map(|b| bloc_au(b, j)).transpose()?;
    }
    Ok(reg)
}

/// Les nombres d'un regime, en une ligne.
fn resume(reg: &Regime) -> String {
    let mut out = Vec::new();
    if reg.beneficiaires.non_cadres == Some(false) {
        out.push("non cadres : aucun régime de branche".to_string());
    } else if let Some(t) = reg.obligatoire.taux {
        out.push(format!("non cadres {} de la tranche 1", pourcent(t)));
    }
    if let Some((oc, taux)) = reg.obligatoire_cadre.as_ref().and_then(|oc| oc.taux.map(|t| (oc, t))) {
        let mut s = format!("cadres {} de la tranche 1", pourcent(taux));
        if let Some(t2) = oc.tranche_2.as_ref().and_then(|t| t.taux) {
            s += &format!(" et {} de la tranche 2", pourcent(t2));
        }
        out.push(s);
    }
    if out.is_empty() {
        "(aucun taux dans l'entrée)".to_string()
    } else {
        out.join(" ; ")
    }
}

/// Les mois revolus de `depuis` a `jusqu_a`, quand l'un et l'autre sont dits.
fn mois_entre(depuis: Option<&Jour>, jusqu_a: Option<&Jour>) -> Option<Anciennete> {
    Some(Anciennete::revolue(depuis?, jusqu_a?))
}

/// Le seuil d'anciennete dans la branche qui ouvre la cotisation, en mois revolus (`mois_entre`, `Anciennete::atteinte`).
fn seuil(reg: &Regime, cadre: bool) -> Anciennete {
    if cadre {
        reg.beneficiaires.ouverture_cadre_mois
    } else {
        reg.beneficiaires.ouverture_non_cadre_mois
    }
}

/// (la cotisation est-elle due, pourquoi) pour ce salarie, ce mois-la. Le seuil de la convention
/// (`beneficiaires.ouverture_*_mois`) : sous la 3090, « due pour les non cadres, des lors que le salarie acquiert un
/// an d'anciennete dans la branche du secteur prive du spectacle vivant ; pour les cadres, des l'embauche » (fiche
/// produit Audiens, `atelier/reference/sources/audiens-3090-prevoyance-sante-fiche-produit-2021.txt`, l. 102-106).
/// Ce temps dans la branche est un fait que seule la fiche dit (`prevoyance_branche_depuis`) : il se demande.
fn ouverture(reg: &Regime, sal: &SalarieDuContrat, au_mois: &AuMois, cadre: bool, fin: Option<&Jour>) -> R<(bool, String)> {
    let seuil = seuil(reg, cadre);
    if seuil <= Anciennete::ZERO {
        return Ok((true, "due dès l'embauche".to_string()));
    }
    let branche = sal.permanent.ouvrir(au_mois).prevoyance_branche_depuis.dite();
    if let (Some(depuis), Some(mois)) = (branche, mois_entre(branche, fin)) {
        return Ok((mois >= seuil, format!("{} mois dans la branche depuis le {} (seuil {})", mois.mois_dits(), depuis.jj_mm_aaaa(), seuil.mois_dits())));
    }
    let mois_maison = mois_entre(sal.date_anciennete.dite(), fin);
    if let Some(m) = mois_maison {
        if m >= seuil {
            return Ok((true, format!("{} mois d'ancienneté dans l'entreprise, donc au moins autant dans la branche (seuil {})", m.mois_dits(), seuil.mois_dits())));
        }
    }
    let nom = nom_du_salarie(sal);
    Err(CaseARemplir::du_salarie(&sal.id, &nom, CasePieceSalarie::PrevoyanceBrancheDepuis).refus(Classe::Manque, socle::mots!(
        "{} : sa prévoyance commence après {} mois dans le spectacle vivant, ici ou dans une autre compagnie, et {}. Dire « Dans la \
branche depuis » sur sa fiche : s'il n'y travaillait pas avant, son jour d'embauche chez nous.",
        nom,
        seuil.mois_dits(),
        match mois_maison {
            Some(m) => format!("il n'en a que {} ici", m.mois_dits()),
            None => "la fiche ne dit pas son ancienneté ici".to_string(),
        }
    )))
}

/// Le minimum de tranche 1 d'un salarie : son taux, d'ou il vient en mots, et le texte qui le fixe.
struct Minimum {
    taux: Taux,
    origine: String,
    source: Option<Fondement>,
}

/// Le taux minimum de tranche 1 pour ce salarie ; `None` : ni la convention (elle fixe la repartition,
/// pas le taux : `contrat_requis`) ni l'obligation cadre n'en fixent.
fn minimum_t1(reg: &Regime, annexe: Option<&crate::fiche::AnnexeConvention>, cadre: bool) -> R<Option<Minimum>> {
    let mut retenu = reg.obligatoire.taux.map(|t| Minimum { taux: t, origine: format!("{} : {}", reg.texte, pourcent(t)), source: reg.obligatoire.source.clone() });
    let sup = annexe.and_then(|n| reg.annexes.as_ref().and_then(|a| a.get(n)).map(|a| (n, a)));
    if let Some((n, a)) = sup.filter(|(_, a)| retenu.as_ref().is_none_or(|m| a.taux > m.taux)) {
        retenu = Some(Minimum { taux: a.taux, origine: format!("annexe {} de la convention : {}", n, pourcent(a.taux)), source: a.source.clone() });
    }
    if cadre {
        if let Some((oc, propre)) = reg.obligatoire_cadre.as_ref().and_then(|oc| oc.taux.map(|t| (oc, t))) {
            let (taux, source) = match sup {
                Some((_, a)) if a.taux > propre => (a.taux, &a.source),
                _ => (propre, &oc.source),
            };
            retenu = Some(Minimum { taux, origine: format!("{} : {} (cadres)", reg.texte, pourcent(taux)), source: source.clone() });
        }
        let obligation = &catalogue()?.obligation_cadre;
        let plancher = obligation.taux_t1;
        if retenu.as_ref().is_none_or(|m| plancher > m.taux) {
            let origine = match &retenu {
                Some(m) => format!("{}, porté à {} par l'obligation cadre", m.origine, pourcent(plancher)),
                None => format!("l'obligation cadre : {}", pourcent(plancher)),
            };
            retenu = Some(Minimum { taux: plancher, origine, source: obligation.source.clone() });
        }
    }
    Ok(retenu)
}

/// Une tranche de la prevoyance d'un permanent : ses deux parts, en pourcent, son assiette, et si le regime de la
/// convention l'impose (la tranche 2 obligatoire) ou si c'est son extension ; `source` : le texte de son taux, aucun quand
/// c'est celui du contrat de la compagnie.
#[derive(Debug, Clone)]
pub struct Part {
    pub taux_pat: Taux,
    pub taux_sal: Taux,
    pub base: Assiette,
    pub obligatoire: bool,
    pub source: Option<Fondement>,
}

/// Ce qu'un permanent cotise en prevoyance ce mois-la.
#[derive(Debug, Clone)]
pub enum Cotisation {
    /// La convention n'a pas de regime pour ses non cadres : pas de ligne.
    SansRegime,
    /// Le regime existe, l'anciennete qui l'ouvre n'est pas atteinte (`ouverture`) : la ligne est a taux nul ; `source` : le
    /// texte qui dit quand elle s'ouvre.
    PasDue { source: Option<Fondement> },
    /// La tranche 1, et la tranche 2 quand le regime ou son extension la porte.
    /// `sous_un_minimum` : ce que le contrat de la compagnie a sous la convention ou la loi.
    Due { t1: Part, t2: Option<(Part, Composant79)>, sous_un_minimum: Vec<Avis> },
}

/// `part_patronale` : la part du taux a la charge de l'employeur, en pourcent du taux.
fn repartir(taux: Taux, part_patronale: Taux, base: Assiette, obligatoire: bool, source: Option<Fondement>) -> Part {
    let pat = (taux * part_patronale.en_coefficient()).au_pair(4);
    Part { taux_pat: pat, taux_sal: (taux - pat).au_pair(4), base, obligatoire, source }
}

/// La part patronale de la tranche 2 d'un bloc : la sienne quand le texte les distingue, sinon celle du bloc, que le
/// texte fixe pour toute la cotisation.
fn part_t2(b: &Bloc, t2: &Tranche2) -> Taux {
    match t2.part_patronale {
        Some(propre) => propre,
        None => b.part_patronale,
    }
}

/// Ce qu'un permanent cotise en prevoyance ce mois-la.
pub fn cotisation(sal: &SalarieDuContrat, au_mois: &AuMois, cadre: bool, fin: Option<&Jour>, entreprise: &ChampsEntreprise) -> R<Cotisation> {
    let idcc = super::la_convention(entreprise)?;
    let reg = a_la_date(regime(idcc)?, fin)?;
    let ent = entreprise.permanent.ouvrir(au_mois).prevoyance_permanents.dite();
    let contrat = ent.is_some_and(|p| p.regime.est_dite());
    let ent_taux = ent.and_then(|p| p.taux.dite());
    let part_du_contrat = ent_taux.and_then(|t| t.part_patronale.dite());
    if !cadre && reg.beneficiaires.non_cadres == Some(false) && !contrat {
        return Ok(Cotisation::SansRegime);
    }
    if reg.contrat_requis == Some(true) && !contrat {
        return Err(CaseARemplir::de_l_entreprise(CasePieceEntreprise::PrevoyancePermanents).refus(Classe::Manque, socle::mots!(
            "La convention {} ne fixe pas le taux de la prévoyance des permanents : c'est celui du contrat que la compagnie a souscrit. \
Dans la fiche Employeur, « Prévoyance des permanents », choisir le régime « Un contrat d'entreprise » et dire ses taux, lus sur \
le contrat ou l'appel de cotisations.",
            idcc
        )));
    }
    let (due, _) = ouverture(&reg, sal, au_mois, cadre, fin)?;
    if !due {
        return Ok(Cotisation::PasDue { source: reg.beneficiaires.source.clone() });
    }

    let minimum = minimum_t1(&reg, entreprise.annexe_convention.dite(), cadre)?;
    let obl = &reg.obligatoire;
    let oc = reg.obligatoire_cadre.as_ref();
    let mut part_pat = obl.part_patronale;
    if cadre {
        part_pat = match oc {
            Some(b) => b.part_patronale,
            None => catalogue()?.obligation_cadre.part_patronale,
        };
    }
    let mut sous_un_minimum = Vec::new();
    let (taux, source) = if contrat {
        let pour = if cadre { "cadres" } else { "non-cadres" };
        let Some(t1_contrat) = ent_taux.and_then(|t| if cadre { t.t1_cadre.dite() } else { t.t1_non_cadre.dite() }) else {
            return Err(socle::refus!(
                "Fiche Employeur, « Prévoyance des permanents » : le régime \
est « contrat d'entreprise » mais son taux {} manque. Un contrat \
d'entreprise remplace le taux conventionnel : il faut le dire \
en entier, sinon le moteur ne sait pas s'il atteint le \
minimum de la branche.",
                pour
            ));
        };
        let propose = socle::grandeurs::courte(*t1_contrat);
        if let Some(Minimum { taux: mini, origine, source }) = minimum.as_ref().filter(|m| propose < m.taux) {
            sous_un_minimum.push(
                Avis::avertir(
                    dit!("La prévoyance des {} est à {}, votre convention demande au moins {} (fiche Employeur).", pour, pourcent(propose), pourcent(*mini)),
                    texte_de(source, &CATALOGUE, "obligatoire")?,
                )
                .en_detail(crate::detail!("Ce minimum : {}.", origine)),
            );
        }
        if let Some(p) = part_du_contrat {
            part_pat = socle::grandeurs::courte(*p);
        }
        (propose, None)
    } else {
        match minimum {
            Some(m) => (m.taux, m.source),
            None => {
                return Err(CaseARemplir::de_l_entreprise(CasePieceEntreprise::PrevoyancePermanents).refus(Classe::Manque, socle::mots!(
                    "Prévoyance des permanents, convention {} : {} ne fixe pas de taux de tranche 1 ; celui du contrat de \
la compagnie se dit dans la fiche Employeur, « Prévoyance des permanents ».",
                    idcc, reg.texte
                )))
            }
        }
    };

    // L'employeur verse au moins 1,50 % de la tranche 1 pour un cadre (`obligation_cadre`, sa source).
    let de_l_employeur = (taux * part_pat.en_coefficient()).au_pair(4);
    let exigee = catalogue()?.obligation_cadre.taux_t1;
    if cadre && de_l_employeur < exigee {
        sous_un_minimum.push(Avis::avertir(
            dit!("Pour un cadre, la compagnie paie {} de prévoyance sur la tranche 1, elle en doit au moins {} (fiche Employeur).", pourcent(de_l_employeur), pourcent(exigee)),
            texte_de(&catalogue()?.obligation_cadre.source, &CATALOGUE, "obligation_cadre")?,
        ));
    }

    let t1 = repartir(taux, part_pat, obl.base.clone().ok_or_else(|| socle::fichiers::absent("obligatoire.base"))?, false, source);
    let mut t2: Option<(Part, Composant79)> = None;
    // La tranche 2 dont le texte fixe le taux : celle des cadres quand leur bloc en a une, sinon celle du bloc commun.
    fn tranche_2(b: &Bloc) -> Option<(&Tranche2, Taux)> {
        b.tranche_2.as_ref().and_then(|t| t.taux.map(|taux| (t, taux)))
    }
    let obligatoire_t2 = match oc.filter(|b| cadre && tranche_2(b).is_some()) {
        Some(b) => Some(b),
        None => Some(obl).filter(|b| tranche_2(b).is_some()),
    };
    if let Some((b, (tr, t2_taux))) = obligatoire_t2.filter(|_| !contrat).and_then(|b| tranche_2(b).map(|t| (b, t))) {
        t2 = Some((repartir(t2_taux, part_t2(b, tr), tr.base.clone(), true, b.source.clone()), tr.composant_79.clone()));
    }
    let ext = ent.and_then(|p| p.extension_t2.dite());
    if let Some(ext) = ext.filter(|e| **e == ExtensionT2::Tous || cadre) {
        let opt = reg.options.as_ref().map(|o| &o.extension_t2);
        let propre = opt.and_then(|o| match ext {
            ExtensionT2::Tous => o.tous,
            ExtensionT2::Cadres => o.cadres,
        });
        let (Some(opt), Some(propre)) = (opt, propre) else {
            return Err(socle::refus!(
                "L'extension T2 << {} >> n'existe pas dans le régime de la \
convention {}.",
                ext.as_str(),
                idcc
            ));
        };
        let part = match part_du_contrat {
            Some(p) => socle::grandeurs::courte(*p),
            None => opt.part_patronale,
        };
        t2 = Some((repartir(propre, part, opt.base.clone(), false, opt.source.clone()), opt.composant_79.clone()));
    }
    Ok(Cotisation::Due { t1, t2, sous_un_minimum })
}

/// L'affiliation d'un permanent a la prevoyance de sa convention au `fin` (bloc S21.G00.70), selon la meme regle que
/// sa cotisation (`cotisation`, `ouverture`).
pub fn affiliation(sal: &SalarieDuContrat, au_mois: &AuMois, cadre: bool, fin: &Jour, entreprise: &ChampsEntreprise) -> R<super::AffiliationPrevoyance> {
    use super::AffiliationPrevoyance as A;
    match cotisation(sal, au_mois, cadre, Some(fin), entreprise)? {
        Cotisation::SansRegime | Cotisation::PasDue { .. } => return Ok(A::NonAffilie),
        Cotisation::Due { .. } => {}
    }
    let reg = a_la_date(regime(super::la_convention(entreprise)?)?, Some(fin))?;
    let seuil = seuil(&reg, cadre);
    if seuil <= Anciennete::ZERO {
        return Ok(A::DesLEmbauche);
    }
    if let Some(j) = sal.permanent.ouvrir(au_mois).prevoyance_branche_depuis.dite().copied().and_then(|d| seuil.atteinte(&d)) {
        return Ok(A::Le(j));
    }
    match sal.date_anciennete.dite().copied().and_then(|d| seuil.atteinte(&d)) {
        Some(j) => Ok(A::AuPlusTardLe(j)),
        None => Err(socle::refus!(
            "{} : la prévoyance s'ouvre après {} mois d'ancienneté dans la branche. Dites sur sa fiche ({}) \
son entrée dans la branche (« Dans la branche depuis ») ou son ancienneté (« Dans la compagnie depuis »).",
            nom_du_salarie(sal),
            seuil.mois_dits(),
            crate::page!(Salaries)
        )),
    }
}
