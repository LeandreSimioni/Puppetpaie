//! L'ACTIVITE PARTIELLE D'UN SALARIE AU MOIS (S21.G00.65.001 = 602) : ses heures chomees sortent du salaire, et la
//! compagnie verse a leur place une indemnite horaire, que l'Etat lui rembourse en partie (`mesures::ActivitePartielle`).
//!
//! Un contrat d'usage n'en a pas a priori : le spectacle annule se paie en entier (`avis_du_contrat_d_usage`).

use droit::contexte::Contexte;
use droit::fiche::Lue;
use droit::grammaire::mesures::{ActivitePartielle, ValeurDatee};
use socle::conditions::{AlsaceMoselle, EnAlternance, TempsPartiel};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Brut, Coefficient, Heures, Montant, NombreDeMois, Par, Smic};
use socle::texte::{euros_du_taux, virgule};

use droit::avis::{textes, Avis};
use droit::{detail, dit};

/// La rubrique de l'indemnite.
pub const INDEMNITE: droit::catalogue::RubriqueDuMois = droit::catalogue::RubriqueDuMois::ActivitePartielle;

/// CE QUE LE CONTRAT DIT DE L'HEURE CHOMEE, dans une periode du mois.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TermesDeLHeure {
    /// Le salaire mensuel, sa prime d'anciennete comprise, et la duree mensuelle qu'il paie : ce qu'il aurait touche en
    /// travaillant.
    pub salaire: Par<Brut, NombreDeMois>,
    pub quotite: Par<Heures, NombreDeMois>,
    pub partiel: TempsPartiel,
    /// Un contrat d'apprentissage ou de professionnalisation en cours.
    pub alternance: EnAlternance,
}

impl TermesDeLHeure {
    /// Le salaire horaire brut, sur la duree que le contrat paie.
    fn salaire_horaire(&self) -> Option<Par<Brut, Heures>> {
        self.salaire.sur(self.quotite)
    }
}

/// L'ACTIVITE PARTIELLE A UN JOUR : ses minimums de ce jour, et s'ils datent d'avant le SMIC de ce jour.
pub(crate) struct RegleDuJour {
    regle: ActivitePartielle,
    minimum: Option<ValeurDatee<Par<Montant, Heures>>>,
    minimum_du_remboursement: Option<ValeurDatee<Par<Montant, Heures>>>,
    d_avant_ce_smic: bool,
}

impl RegleDuJour {
    pub(crate) fn au(jour: Jour) -> R<RegleDuJour> {
        let calculs = droit::grammaire::calculs()?;
        let regle = calculs.mesures.activite_partielle.clone();
        let minimum = regle.minimums.au(&jour).cloned();
        let d_avant_ce_smic = minimum.as_ref().is_some_and(|m| calculs.mesures.relevements.smic.a_change(&m.a_compter_du, &jour));
        let minimum_du_remboursement = regle.minimums_du_remboursement.au(&jour).cloned();
        Ok(RegleDuJour { regle, minimum, minimum_du_remboursement, d_avant_ce_smic })
    }
}

/// CE QU'UNE HEURE CHOMEE DONNE au salarie, et ce que l'Etat en rembourse.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HeureChomee {
    pub indemnite: Par<Montant, Heures>,
    pub allocation: Par<Montant, Heures>,
    pub salaire: Par<Montant, Heures>,
    /// Elle vaut plus que le taux de la regle : un minimum la releve.
    pub relevee: bool,
    /// Un temps plein, dont le minimum a pu changer : aucun texte ne dit celui de ce jour.
    pub minimum_a_verifier: bool,
}

pub(crate) fn heure_chomee(du_jour: &RegleDuJour, smic: Par<Smic, Heures>, t: &TermesDeLHeure) -> Option<HeureChomee> {
    let regle = &du_jour.regle;
    let salaire = t.salaire_horaire()?.montant();
    let compte = salaire.min(regle.indemnite.plafond.le_prix_de(smic.montant()));
    let au_taux = |taux: socle::grandeurs::Taux| compte.fois_taux(taux).au_centime();
    let sous_le_smic = salaire.au_centime() < smic.montant();
    let au_smic = t.partiel.vraie() || t.alternance.vraie();
    let indemnite = match (au_smic, sous_le_smic) {
        (true, true) => salaire.au_centime(),
        (true, false) => au_taux(regle.indemnite.taux).max(smic.montant()),
        (false, _) => du_jour.minimum.iter().map(|m| m.valeur).fold(au_taux(regle.indemnite.taux), Ord::max),
    };
    let allocation = match (t.alternance.vraie(), sous_le_smic) {
        (true, true) => indemnite,
        (true, false) | (false, true) => au_taux(regle.remboursement.taux),
        (false, false) => du_jour.minimum_du_remboursement.iter().map(|m| m.valeur).fold(au_taux(regle.remboursement.taux), Ord::max),
    };
    Some(HeureChomee { indemnite, allocation: allocation.min(indemnite), salaire: salaire.au_centime(), relevee: indemnite > au_taux(regle.indemnite.taux), minimum_a_verifier: !au_smic && (du_jour.minimum.is_none() || du_jour.d_avant_ce_smic) })
}

/// CE QUE LA PAIE DIT de l'indemnite de `heures` : comment elle se compte, ce que l'Etat rembourse, et ce que le logiciel
/// ne sait pas compter. `saisi` : le taux que la compagnie a dit elle-meme.
pub(crate) fn avis(du_jour: &RegleDuJour, h: &HeureChomee, saisi: Option<Par<Montant, Heures>>, heures: Heures) -> R<Vec<Avis>> {
    let regle = &du_jour.regle;
    let (de_la_regle, textes) = (&regle.indemnite.source, textes()?);
    let calculs = droit::grammaire::calculs()?;
    let demande = &calculs.mesures.demande_du_remboursement_de_l_activite_partielle;
    let compte = match saisi {
        Some(taux) => Avis::info(dit!("{} h d'activité partielle, payées {} l'heure, le taux que vous avez saisi.", virgule(heures), euros_du_taux(taux)), de_la_regle),
        None => Avis::info(dit!("{} h d'activité partielle, payées {} l'heure.", virgule(heures), euros_du_taux(h.indemnite)), de_la_regle).en_detail(detail!(
            "{}{} % de son salaire horaire brut, {}. S'il touche aussi d'autres primes ou un salaire variable, leur moyenne des {} derniers mois compte, ou des mois travaillés s'il y en a moins : saisissez alors le taux de l'heure sur l'absence.",
            if h.relevee { "Le minimum, au-dessus des " } else { "" },
            virgule(regle.indemnite.taux),
            euros_du_taux(h.salaire),
            socle::date::Anciennete::from(regle.indemnite.moyenne_des_primes).mois_dits()
        )),
    };
    let mut avis = vec![match &du_jour.minimum {
        Some(minimum) => compte.et_selon(&minimum.source),
        None => compte,
    }];
    let rembourse = Avis::info(dit!("L'État rembourse {} l'heure : demandez l'autorisation avant.", euros_du_taux(h.allocation)), &regle.remboursement.source);
    let rembourse = match &du_jour.minimum_du_remboursement {
        Some(minimum) => rembourse.et_selon(&minimum.source),
        None => rembourse,
    };
    avis.push(
        rembourse
            .et_selon(&textes.activite_partielle_autorisation)
            .et_selon(&demande.source)
            .en_detail(detail!("Le remboursement se demande ensuite, dans les {} qui suivent la période autorisée.", demande.dans)),
    );
    if let Some(plus) = saisi.filter(|d| *d > h.indemnite) {
        avis.push(
            Avis::avertir(dit!("{} l'heure, c'est plus que les {} dus sur son seul salaire : vérifiez.", euros_du_taux(plus), euros_du_taux(h.indemnite)), de_la_regle)
                .et_selon(&textes.activite_partielle_et_complement)
                .en_detail(detail!("C'est juste si des primes ou un salaire variable comptent en plus. Si c'est un geste de votre part, la différence est un salaire, qui cotise : payez-la sur une ligne de prime.")),
        );
    }
    if saisi.is_none() && h.minimum_a_verifier {
        avis.push(
            Avis::avertir(dit!("Le minimum de l'heure d'activité partielle a pu changer avec le SMIC de ce mois : vérifiez-le."), &textes.minimum_d_un_temps_plein)
                .en_detail(detail!("S'il est plus haut que ce que la paie donne, saisissez le taux de l'heure sur l'absence.")),
        );
    }
    Ok(avis)
}

/// CE QUE LE LOGICIEL NE COMPTE PAS sur l'indemnite : la cotisation du regime local d'Alsace-Moselle (CSS L242-13) et la
/// cotisation maladie d'un salarie domicilie hors de France (CSS L131-9), qui se prennent aussi sur un revenu de
/// remplacement.
pub(crate) fn avis_des_cotisations(alsace_moselle: AlsaceMoselle, domicile: droit::fiche::DomicileFiscal) -> R<Option<Avis>> {
    let textes = textes()?;
    let (quoi, texte) = match (domicile.assujetti_a_la_csg(), alsace_moselle.vraie()) {
        (false, _) => ("la cotisation maladie d'un salarié qui habite hors de France", &textes.maladie_hors_de_france),
        (true, true) => ("la cotisation du régime local d'Alsace-Moselle", &textes.regime_local_et_remplacement),
        (true, false) => return Ok(None),
    };
    Ok(Some(Avis::avertir(dit!("Demandez à l'Urssaf {} : le logiciel ne la calcule pas sur l'activité partielle.", quoi), texte)))
}

/// UN CONTRAT D'USAGE PAYE EN ACTIVITE PARTIELLE se dit, et se paie comme la personne l'a saisi : un spectacle annule se doit
/// en entier.
pub(crate) fn avis_du_contrat_d_usage(ctx: &Contexte, lignes: &[crate::LignePaie]) -> R<Option<Avis>> {
    if !lignes.iter().any(|l| INDEMNITE.nomme(l.rubrique())) {
        return Ok(None);
    }
    let calculs = droit::grammaire::calculs()?;
    let passages = calculs.mesures.activite_partielle.spectacle_annule.source.pour_la_convention(ctx.entreprise.idcc.dite());
    Ok(Some(Avis::avertir(dit!("Un spectacle annulé se paie en entier, sauf force majeure. L'activité partielle est faite pour les salariés au mois."), &passages)))
}

/// LA PART DE L'HORAIRE QUI SE TRAVAILLE, d'une periode qui programme `programmees` heures dont `chomees` ne se travaillent
/// pas (`droit::plafond::JoursSansRemuneration::avec_les_reduits`).
pub(crate) fn part_travaillee(programmees: Heures, chomees: Heures) -> Option<Coefficient> {
    (programmees - chomees).rapportee_a(programmees).map(Par::en_coefficient)
}
