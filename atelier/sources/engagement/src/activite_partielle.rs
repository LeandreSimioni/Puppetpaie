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
use socle::grandeurs::{Coefficient, Heures, Montant, NombreDeMois, NonNul, Par};
use socle::texte::{euros_du_taux, virgule};

use droit::avis::{textes, Avis};
use droit::{detail, dit};

/// La rubrique de l'indemnite.
pub const INDEMNITE: droit::catalogue::RubriqueDuMois = droit::catalogue::RubriqueDuMois::ActivitePartielle;

/// CE QUE LE CONTRAT DIT DE L'HEURE CHOMEE, dans une periode du mois.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TermesDeLHeure {
    /// Le salaire mensuel, sa prime d'anciennete comprise, et la duree mensuelle qu'il paie : ce qu'il aurait touche en
    /// travaillant (R5122-18, al. 1 ; L3141-24, II).
    pub salaire: Par<Montant, NombreDeMois>,
    pub quotite: Par<Heures, NombreDeMois>,
    pub partiel: bool,
    /// Un contrat d'apprentissage ou de professionnalisation en cours.
    pub alternance: bool,
}

impl TermesDeLHeure {
    /// Le salaire horaire brut, sur la duree du contrat : au-dela de la duree legale, les heures « incluent les heures
    /// supplémentaires structurelles » (fiche net-entreprises 2309 ; Service-Public, F13898 : « dans la limite de la durée prévue
    /// par le contrat de travail (39 heures par semaine »), `atelier/reference/sources/activite-partielle/`.
    fn salaire_horaire(&self) -> Option<Par<Montant, Heures>> {
        self.salaire.sur(self.quotite)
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
    /// Un temps plein, et aucun texte depose ne dit a cette date le moins qu'elle donne.
    pub minimum_inconnu: bool,
}

/// L'INDEMNITE D'UNE HEURE CHOMEE, au centime (R5122-18, et L5122-5 pour un alternant) : `taux` du salaire horaire brut, qui
/// compte dans la limite de `plafond` Smic ; au moins le Smic net pour un temps plein (L3232-1), le Smic brut
/// pour un temps partiel ou un alternant, et leur propre salaire horaire s'il est sous le Smic. `None` : aucune duree.
///
/// L'allocation (D5122-13) : son taux du meme salaire, au moins `minimum_du_remboursement`, sauf sous le Smic ; pour un
/// alternant sous le Smic, l'indemnite entiere (L5122-5, al. 3), et jamais plus que l'indemnite (R5122-18, al. 5).
pub(crate) fn heure_chomee(regle: &ActivitePartielle, smic: Par<Montant, Heures>, t: &TermesDeLHeure) -> Option<HeureChomee> {
    let salaire = t.salaire_horaire()?;
    let compte = salaire.min(smic.fois_part(regle.indemnite.plafond.nombre()));
    let au_taux = |taux: socle::grandeurs::Taux| compte.fois_taux(taux).au_centime();
    let sous_le_smic = salaire.au_centime() < smic;
    let au_smic = t.partiel || t.alternance;
    let indemnite = match (au_smic, sous_le_smic) {
        (true, true) => salaire.au_centime(),
        (true, false) => au_taux(regle.indemnite.taux).max(smic),
        (false, _) => regle.minimum.iter().map(|m| m.montant.montant().par(NonNul::une())).fold(au_taux(regle.indemnite.taux), Ord::max),
    };
    let allocation = match (t.alternance, sous_le_smic) {
        (true, true) => indemnite,
        // « Ce minimum n'est pas applicable [...] aux salariés en contrat d'apprentissage ou de professionnalisation ».
        (true, false) | (false, true) => au_taux(regle.remboursement.taux),
        (false, false) => au_taux(regle.remboursement.taux).max(regle.minimum_du_remboursement.montant.montant().par(NonNul::une())),
    };
    Some(HeureChomee { indemnite, allocation: allocation.min(indemnite), salaire: salaire.au_centime(), relevee: indemnite > au_taux(regle.indemnite.taux), minimum_inconnu: !au_smic && regle.minimum.is_none() })
}

/// CE QUE LA PAIE DIT de l'indemnite de `heures` : comment elle se compte, ce que l'Etat rembourse, et ce que le logiciel
/// ne sait pas compter. `saisi` : le taux que la compagnie a dit elle-meme.
pub(crate) fn avis(regle: &ActivitePartielle, h: &HeureChomee, saisi: Option<Par<Montant, Heures>>, heures: Heures) -> R<Vec<Avis>> {
    let (de_la_regle, textes) = (&regle.indemnite.source, textes()?);
    let demande = &droit::regles::regles()?.demande_du_remboursement_de_l_activite_partielle;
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
    let mut avis = vec![match &regle.minimum {
        Some(minimum) => compte.et_selon(&minimum.source),
        None => compte,
    }];
    avis.push(
        Avis::info(dit!("L'État rembourse {} l'heure : demandez l'autorisation avant.", euros_du_taux(h.allocation)), &regle.remboursement.source)
            .et_selon(&regle.minimum_du_remboursement.source)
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
    if saisi.is_none() && h.minimum_inconnu {
        avis.push(
            Avis::avertir(dit!("Le minimum de l'heure d'activité partielle n'est pas connu pour ce mois : vérifiez-le."), &textes.minimum_d_un_temps_plein)
                .en_detail(detail!("S'il est plus haut que ce que la paie donne, saisissez le taux de l'heure sur l'absence.")),
        );
    }
    Ok(avis)
}

/// CE QUE LE LOGICIEL NE COMPTE PAS sur l'indemnite : la cotisation du regime local d'Alsace-Moselle (CSS L242-13) et la
/// cotisation maladie d'un salarie domicilie hors de France (CSS L131-9), qui se prennent aussi sur un revenu de
/// remplacement.
pub(crate) fn avis_des_cotisations(alsace_moselle: bool, hors_de_france: bool) -> R<Option<Avis>> {
    let textes = textes()?;
    let (quoi, texte) = match (hors_de_france, alsace_moselle) {
        (true, _) => ("la cotisation maladie d'un salarié qui habite hors de France", &textes.maladie_hors_de_france),
        (false, true) => ("la cotisation du régime local d'Alsace-Moselle", &textes.regime_local_et_remplacement),
        (false, false) => return Ok(None),
    };
    Ok(Some(Avis::avertir(dit!("Demandez à l'Urssaf {} : le logiciel ne la calcule pas sur l'activité partielle.", quoi), texte)))
}

/// UN CONTRAT D'USAGE PAYE EN ACTIVITE PARTIELLE se dit, et se paie comme la personne l'a saisi : un spectacle annule se doit
/// en entier. Les textes, ceux de la convention de la compagnie, ou la loi (`ActivitePartielle::contrat_d_usage`).
pub(crate) fn avis_du_contrat_d_usage(ctx: &Contexte, lignes: &[crate::LignePaie], jour: &Jour) -> R<Option<Avis>> {
    if !lignes.iter().any(|l| INDEMNITE.nomme(l.rubrique())) {
        return Ok(None);
    }
    let bareme = ctx.bareme(jour)?;
    let passages = bareme.activite_partielle.contrat_d_usage.source.pour_la_convention(ctx.entreprise.idcc.dite());
    Ok(Some(Avis::avertir(dit!("Un spectacle annulé se paie en entier, sauf force majeure. L'activité partielle est faite pour les salariés au mois."), &passages)))
}

/// LA PART DE L'HORAIRE QUI SE TRAVAILLE, d'une periode qui programme `programmees` heures dont `chomees` ne se travaillent
/// pas (`droit::plafond::JoursSansRemuneration::avec_les_reduits`).
pub(crate) fn part_travaillee(programmees: Heures, chomees: Heures) -> Option<Coefficient> {
    (programmees - chomees).rapportee_a(programmees).map(Par::en_coefficient)
}
