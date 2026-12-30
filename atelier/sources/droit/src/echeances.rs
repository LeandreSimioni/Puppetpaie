//! LES ECHEANCES D'UN ENGAGEMENT, tirees des textes deposes : la DPAE, la remise du contrat et l'avenant ecrit. Celle
//! de la DSN est dans `declarations::echeance_dsn`.
//!
//! - LA DPAE : « L'embauche d'un salarié ne peut intervenir qu'après déclaration nominative » (code du travail, L. 1221-10,
//!   `atelier/reference/sources/code-du-travail/articles-20261028.md`, `xml/L1221-10.xml`) : elle se fait avant le
//!   premier jour de l'engagement.
//! - LE CONTRAT : « Le contrat de travail est transmis au salarié, au plus tard, dans les deux jours ouvrables suivant
//!   l'embauche » (L. 1242-13, `atelier/reference/sources/code-du-travail/xml/L1242-13.xml`) ; une convention plus
//!   exigeante l'avance (`clauses-conventionnelles-base.json`, `remise_du_contrat` de sa couche : la 1285, titre XV).
//! - L'AVENANT : « toute modification des éléments précités doit faire l'objet d'un avenant écrit au plus tard 15 jours
//!   ouvrés après l'accord verbal des parties » (3090, art. 7.1, des seuls contrats à durée indéterminée ; 1285, V.3,
//!   de tout contrat ; `avenant_ecrit` de leur couche) ; et, pour tout contrat, « dans les plus brefs délais, et au plus
//!   tard à la date de prise d'effet de cette modification » (R. 1221-40,
//!   `atelier/reference/sources/code-du-travail/xml/R1221-40.xml`). Le premier des deux jours. L'accord est
//!   date par la premiere validation qui a change ce que disait le dernier papier signe
//!   (`engagement::etats::AFaire::Avenant`, `accord`), que l'ecran montre.
//!
//! UN JOUR OUVRABLE (`socle::date::DelaiEnJoursOuvrables`, sur `feries::chomes`) : « tous les jours de la semaine qui peuvent être
//! légalement travaillés, à l'exception du jour de repos hebdomadaire (généralement le dimanche) et des jours fériés
//! habituellement non travaillés » (`atelier/reference/sources/service-public-jours-ouvres/
//! service-public-jour-ouvrable-ouvre-franc-calendaire-20260430.txt`, l. 10-11) ; « dans les deux jours ouvrables suivant l'embauche » se compte a partir du
//! lendemain de l'embauche.

use crate::avis::{textes, Selon};
use serde::Serialize;

use socle::date::Jour;
use socle::echec::R;
use socle::paris::ecrit::jour_et_heure;
use socle::paris::InstantOuJour;

/// Une echeance : son moment (`quand` : un jour seul, ou l'instant limite, dont l'heure se dit « à midi », « à
/// minuit »), ce qui le precede (`Tournure`), et le texte depose qui la donne. Elle se rend dans sa forme
/// (`EcheanceRendue`).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(into = "EcheanceRendue")]
pub struct Echeance {
    pub quand: InstantOuJour,
    pub mots: Tournure,
    pub selon: Selon,
}

/// CE QUI PRECEDE LE JOUR D'UNE ECHEANCE : le jour lui-meme exclu, ou inclus.
///
/// Tournure d'une échéance : ce qui précède son jour : « avant le » (le jour exclu : la DPAE, la DSN) ou « au plus tard
/// le » (le jour inclus : la remise du contrat), dit « jusqu'au » sans l'année ; écrite dans aucun fichier, elle
/// n'entre que dans les phrases que rend une échéance (`texte`, `court`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tournure {
    /// « avant le » : le jour exclu.
    AvantLe,
    /// « au plus tard le » : le jour inclus.
    AuPlusTardLe,
}

impl Tournure {
    /// Avec l'annee : « avant le », « au plus tard le ».
    fn longue(self) -> &'static str {
        match self {
            Tournure::AvantLe => "avant le",
            Tournure::AuPlusTardLe => "au plus tard le",
        }
    }

    /// Sans l'annee : « au plus tard le » dit « jusqu'au » (meme jour limite, inclus).
    fn courte(self) -> &'static str {
        match self {
            Tournure::AvantLe => "avant le",
            Tournure::AuPlusTardLe => "jusqu'au",
        }
    }
}

impl Echeance {
    /// Une echeance d'un jour seul, sans heure.
    fn du_jour(jour: Jour, mots: Tournure, selon: impl Into<Selon>) -> Echeance {
        Echeance { quand: InstantOuJour::Jour(jour), mots, selon: selon.into() }
    }

    /// Le jour qu'elle dit : celui de son moment ; un instant a minuit est la fin du jour d'avant
    /// (`jour_et_heure::jour_limite` : « avant le 14/12/2026 à minuit »).
    pub fn jour(&self) -> Jour {
        jour_et_heure::jour_limite(self.quand)
    }

    /// « avant le 14/11/2026 », « avant le 15/12/2026 à midi ».
    pub fn texte(&self) -> String {
        self.dire(self.mots.longue(), &self.jour().jj_mm_aaaa())
    }

    /// Sans l'annee, dans sa tournure courte : « avant le 14/11 », « avant le 15/12 à midi », « jusqu'au 24/11 ». C'est
    /// ce qu'ecrit une case du panneau.
    pub fn court(&self) -> String {
        self.dire(self.mots.courte(), &self.jour().jj_mm())
    }

    fn dire(&self, mots: &str, jour_dit: &str) -> String {
        match jour_et_heure::heure(self.quand) {
            None => format!("{mots} {jour_dit}"),
            Some(h) => format!("{mots} {jour_dit} {}", h.dite()),
        }
    }
}

/// Une echeance telle qu'une case la rend : son texte court ; la phrase de l'etape dit l'annee.
#[derive(Serialize)]
struct EcheanceRendue {
    court: String,
}

impl From<Echeance> for EcheanceRendue {
    fn from(e: Echeance) -> EcheanceRendue {
        EcheanceRendue { court: e.court() }
    }
}

/// La DPAE d'un engagement qui commence le `debut` : avant ce jour (L. 1221-10).
pub fn dpae(debut: &Jour) -> R<Echeance> {
    Ok(Echeance::du_jour(*debut, Tournure::AvantLe, &textes()?.dpae_avant_l_embauche))
}

/// Le premier jour ou part la DPAE d'une embauche du `debut` (`regles::DeclarationAvantLEmbauche`).
pub fn dpae_au_plus_tot(debut: &Jour) -> R<Jour> {
    debut.avant(crate::regles::regles()?.declaration_avant_l_embauche.au_plus_tot)
}

/// L'AVENANT ECRIT d'une modification convenue le jour `accord` et qui prend effet le jour `effet` : au plus tard ce
/// jour-la (R. 1221-40), ou celui de l'accord quand il est venu apres ; et plus tot quand la couche de la convention
/// `idcc` donne tant de jours ouvres apres l'accord (3090, art. 7.1 ; 1285, V.3 : « au plus tard 15 jours ouvrés après
/// l'accord verbal des parties »), pour la nature de contrat que l'article vise (`duree_indeterminee` : le contrat est a
/// duree indeterminee ; la 3090 ne le dit que de ceux-la).
pub fn avenant_ecrit(accord: &Jour, effet: &Jour, duree_indeterminee: bool, idcc: Option<&crate::fiche::Idcc>, chomes: Option<crate::fiche::JoursFeriesChomes>) -> R<Echeance> {
    let loi = *effet.max(accord);
    let releve = crate::clauses::releve(idcc)?.and_then(|c| c.avenant_ecrit);
    if let Some(a) = releve.filter(|a| duree_indeterminee || !a.duree_indeterminee_seulement) {
        let jour = a.jours_ouvres_apres.apres(*accord, |an| crate::feries::chomes(an, chomes))?;
        if jour < loi {
            let selon = Selon::from(&a.source).precise(crate::detail!("L'avenant s'écrit {} après votre accord, compté depuis la validation du {} : au plus tard le {}.", a.jours_ouvres_apres, accord.jj_mm_aaaa(), jour.jj_mm_aaaa()));
            return Ok(Echeance::du_jour(jour, Tournure::AuPlusTardLe, selon));
        }
    }
    let selon = Selon::from(&textes()?.avenant_a_temps).precise(crate::detail!("L'avenant s'écrit au plus tard le {}.", loi.jj_mm_aaaa()));
    Ok(Echeance::du_jour(loi, Tournure::AuPlusTardLe, selon))
}

/// La remise du contrat a duree determinee d'un engagement qui commence le `debut` : apres le delai de la loi
/// (`regles::RemiseDuContrat`), ou plus tot si la couche de la convention `idcc` le dit pour ce metier (`code_emploi`, quand
/// l'engagement ou la fiche le dit).
pub fn remise_du_contrat(debut: &Jour, idcc: Option<&crate::fiche::Idcc>, code_emploi: Option<&crate::fiche::CodeEmploiFt>, chomes: Option<crate::fiche::JoursFeriesChomes>) -> R<Echeance> {
    // Les feries de la compagnie (sa fiche) : ceux qu'elle chome ne sont pas ouvrables (L. 3141-3).
    let feries = |a: socle::mois::Annee| crate::feries::chomes(a, chomes);
    let regles = crate::regles::regles()?;
    let loi = regles.remise_du_contrat.delai.apres(*debut, feries)?;
    let selon_la_loi = || Echeance::du_jour(loi, Tournure::AuPlusTardLe, &regles.remise_du_contrat.source);
    let Some(r) = crate::clauses::releve(idcc)?.and_then(|c| c.remise_du_contrat) else { return Ok(selon_la_loi()) };
    if code_emploi.is_some_and(|c| r.metiers.iter().any(|m| m.as_str() == c.as_str())) {
        let jour = r.jours_ouvrables_avant.avant(*debut, feries)?;
        if jour < loi {
            return Ok(Echeance::du_jour(jour, Tournure::AuPlusTardLe, &r.source));
        }
    }
    Ok(selon_la_loi())
}
