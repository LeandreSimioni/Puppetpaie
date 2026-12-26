//! L'ACTIVITE PARTIELLE D'UN SALARIE AU MOIS (S21.G00.65.001 = 602) : ses heures chomees sortent du salaire, et la
//! compagnie verse a leur place une indemnite horaire (C. trav. L5122-1, II), que l'Etat lui rembourse en partie. Les taux et
//! leurs textes sont au bareme (`droit::forme_bareme::ActivitePartielle`) ; la CSG et la CRDS, dans `calcul::remplacement`.
//!
//! Un contrat d'usage n'en a pas a priori : le spectacle annule se paie en entier (`avis_du_contrat_d_usage`).

use droit::contexte::Contexte;
use droit::fiche::Lue;
use droit::forme_bareme::ActivitePartielle;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, MontantUnitaire};
use socle::texte::{euros_du_taux, virgule};

use crate::conges::{avertir, info};
use crate::Avis;

/// La rubrique de l'indemnite.
pub const INDEMNITE: droit::catalogue::CodeDeRubrique = droit::catalogue::CodeDeRubrique::du_moteur("activite_partielle");

/// La regle du jour ; un bareme livre qui ne l'a pas le dit.
pub(crate) fn de_ce_bareme(b: &droit::forme_bareme::Pile) -> R<&ActivitePartielle> {
    b.activite_partielle.as_ref().ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, "activite_partielle"))
}

/// CE QUE LE CONTRAT DIT DE L'HEURE CHOMEE, dans une periode du mois.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TermesDeLHeure {
    /// Le salaire mensuel, sa prime d'anciennete comprise, et la duree mensuelle qu'il paie : ce qu'il aurait touche en
    /// travaillant (R5122-18, al. 1 ; L3141-24, II).
    pub salaire: MontantUnitaire,
    pub quotite: Heures,
    /// La duree legale, ou la duree collective quand elle est plus courte.
    pub reference: Heures,
    pub partiel: bool,
    /// Un contrat d'apprentissage ou de professionnalisation en cours.
    pub alternance: bool,
}

impl TermesDeLHeure {
    /// La duree qui s'indemnise : « la durée légale du travail applicable dans l'entreprise ou, lorsqu'elle est inférieure,
    /// la durée collective du travail ou la durée stipulée au contrat de travail » (R5122-18, al. 1).
    fn duree(&self) -> Heures {
        self.quotite.min(self.reference)
    }

    /// Le salaire horaire brut.
    fn salaire_horaire(&self) -> Option<MontantUnitaire> {
        (Coefficient::UN * self.salaire).par_heure(self.duree())
    }

    /// LES HEURES INDEMNISEES d'une periode qui en programme `programmees`, dont `chomees` ne se travaillent pas : ce que la
    /// duree qui s'indemnise a de plus que les heures travaillees (R5122-19) ; les heures chomees au-dela « n'ouvrent pas
    /// droit [...] au versement par l'employeur au salarié de l'indemnité » (R5122-11, al. 2).
    pub fn heures_indemnisees(&self, programmees: Heures, chomees: Heures) -> Heures {
        if self.duree() == self.quotite || self.quotite.est_nul() {
            return chomees;
        }
        (programmees.prorata(self.duree(), self.quotite) - (programmees - chomees)).max(Heures::ZERO).au_centieme()
    }
}

/// CE QU'UNE HEURE CHOMEE DONNE au salarie, et ce que l'Etat en rembourse.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HeureChomee {
    pub indemnite: MontantUnitaire,
    pub allocation: MontantUnitaire,
    pub salaire: MontantUnitaire,
    /// Elle vaut plus que le taux de la regle : un minimum la releve.
    pub relevee: bool,
    /// Un temps plein, et aucun texte depose ne dit a cette date le moins qu'elle donne.
    pub minimum_inconnu: bool,
}

/// L'INDEMNITE D'UNE HEURE CHOMEE, au centime (R5122-18, et L5122-5 pour un alternant) : `taux` du salaire horaire brut, qui
/// compte dans la limite de `plafond_en_smic` Smic ; au moins le Smic net pour un temps plein (L3232-1), le Smic brut
/// pour un temps partiel ou un alternant, et leur propre salaire horaire s'il est sous le Smic. `None` : aucune duree.
///
/// L'allocation (D5122-13) : son taux du meme salaire, au moins `allocation_minimum`, sauf sous le Smic ; pour un
/// alternant sous le Smic, l'indemnite entiere (L5122-5, al. 3), et jamais plus que l'indemnite (R5122-18, al. 5).
pub(crate) fn heure_chomee(regle: &ActivitePartielle, smic: MontantUnitaire, t: &TermesDeLHeure) -> Option<HeureChomee> {
    let salaire = t.salaire_horaire()?;
    let compte = salaire.min(smic * regle.plafond_en_smic);
    let au_taux = |taux: socle::grandeurs::Taux| (compte * taux.en_coefficient()).au_centime();
    let sous_le_smic = salaire.au_centime() < smic;
    let au_smic = t.partiel || t.alternance;
    let indemnite = match (au_smic, sous_le_smic) {
        (true, true) => salaire.au_centime(),
        (true, false) => au_taux(regle.taux).max(smic),
        (false, _) => regle.minimum.into_iter().fold(au_taux(regle.taux), Ord::max),
    };
    let allocation = match (t.alternance, sous_le_smic) {
        (true, true) => indemnite,
        (false, true) => au_taux(regle.allocation),
        (_, false) => regle.allocation_minimum.into_iter().fold(au_taux(regle.allocation), Ord::max),
    };
    Some(HeureChomee { indemnite, allocation: allocation.min(indemnite), salaire: salaire.au_centime(), relevee: indemnite > au_taux(regle.taux), minimum_inconnu: !au_smic && regle.minimum.is_none() })
}

/// CE QUE LA PAIE DIT de l'indemnite de `heures` : comment elle se compte, ce que l'Etat rembourse, et ce que le logiciel
/// ne sait pas compter. `dit` : le taux que la compagnie a saisi elle-meme.
pub(crate) fn avis(qui: &str, regle: &ActivitePartielle, h: &HeureChomee, dit: Option<MontantUnitaire>, heures: Heures) -> Vec<Avis> {
    let mut avis = vec![match dit {
        Some(taux) => info(format!("{} : {} h d'activité partielle, payées {} l'heure, le taux que vous avez saisi.", qui, virgule(heures), euros_du_taux(taux))),
        None => info(format!(
            "{} : {} h d'activité partielle, payées {} l'heure ({}{} % de son salaire horaire brut, {}). S'il touche aussi d'autres primes ou un \
salaire variable, leur moyenne des douze derniers mois compte : saisissez alors le taux de l'heure sur l'absence.",
            qui,
            virgule(heures),
            euros_du_taux(h.indemnite),
            if h.relevee { "le minimum légal, au-dessus des " } else { "" },
            virgule(regle.taux),
            euros_du_taux(h.salaire)
        )),
    }];
    avis.push(info(format!(
        "{} : l'État rembourse à la compagnie {} par heure indemnisée. L'autorisation se demande avant, et le remboursement dans les six mois.",
        qui,
        euros_du_taux(h.allocation)
    )));
    if dit.is_none() && h.minimum_inconnu {
        avis.push(avertir(format!("{} : le minimum légal de l'indemnité d'activité partielle n'est pas connu pour ce mois. Vérifiez-le, et saisissez au besoin le taux de l'heure sur l'absence.", qui)));
    }
    sources(&mut avis, regle);
    avis
}

/// Le premier avis montre les textes de la regle.
fn sources(avis: &mut [Avis], regle: &ActivitePartielle) {
    if let (Some(premier), Some(f)) = (avis.first_mut(), &regle.source) {
        premier.liens = droit::source::lus(f.sources().into_iter().map(|s| (s, None)));
    }
}

/// CE QUE LE LOGICIEL NE COMPTE PAS sur l'indemnite : la cotisation du regime local d'Alsace-Moselle (CSS L242-13) et la
/// cotisation maladie d'un salarie domicilie hors de France (CSS L131-9), qui se prennent aussi sur un revenu de
/// remplacement.
pub(crate) fn avis_des_cotisations(qui: &str, alsace_moselle: bool, hors_de_france: bool) -> Option<Avis> {
    let quoi = match (hors_de_france, alsace_moselle) {
        (true, _) => "la cotisation maladie d'un salarié qui habite hors de France",
        (false, true) => "la cotisation du régime local d'Alsace-Moselle",
        (false, false) => return None,
    };
    Some(avertir(format!("{} : le logiciel ne calcule pas, sur l'indemnité d'activité partielle, {}. Demandez son montant à l'Urssaf.", qui, quoi)))
}

/// UN CONTRAT D'USAGE PAYE EN ACTIVITE PARTIELLE se dit, et se paie comme la personne l'a saisi : un spectacle annule se doit
/// en entier. Les textes, ceux de la convention de la compagnie, ou la loi (`ActivitePartielle::contrat_d_usage`).
pub(crate) fn avis_du_contrat_d_usage(ctx: &Contexte, lignes: &[crate::LignePaie], jour: &Jour, qui: &str) -> R<Option<Avis>> {
    if !lignes.iter().any(|l| *l.rubrique() == INDEMNITE) {
        return Ok(None);
    }
    let bareme = ctx.bareme(jour)?;
    let regle = de_ce_bareme(&bareme)?;
    let idcc = ctx.entreprise.idcc.dite();
    let mut avis = avertir(format!("{} : un spectacle annulé se paie en entier, sauf force majeure. L'activité partielle est faite pour les salariés au mois.", qui));
    avis.liens = droit::source::lus(regle.contrat_d_usage.pour_la_convention(idcc).sources().iter().map(|s| (*s, idcc)));
    Ok(Some(avis))
}

/// LA PART DE L'HORAIRE QUI SE TRAVAILLE, d'une periode qui programme `programmees` heures dont `chomees` ne se travaillent
/// pas (`droit::plafond::JoursSansRemuneration::avec_les_reduits`).
pub(crate) fn part_travaillee(programmees: Heures, chomees: Heures) -> Option<Coefficient> {
    (programmees - chomees).rapport(programmees)
}
