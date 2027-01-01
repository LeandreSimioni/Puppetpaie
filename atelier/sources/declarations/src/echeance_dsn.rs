use droit::fiche::Lue;
use socle::date::Jour;
use socle::echec::R;
use socle::mois::Mois;
use socle::paris::{ecrit::jour_et_heure, HeureDuJour, InstantOuJour, Moment};

/// L'echeance de depot de la DSN d'un mois.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Echeance {
    /// Le 5 ou le 15 du mois suivant (R. 243-6, II).
    pub nominale: Jour,
    pub jour: Jour,
    pub heure: HeureDuJour,
    /// Les jours sautes, et pourquoi (« samedi », « dimanche », « Assomption, fête légale »).
    pub sautes: Vec<(Jour, String)>,
}

/// LA FENETRE DE DEPOT D'UNE DSN (`Echeance::fenetre`) : elle ne se depose pas encore, elle se depose dans les temps,
/// elle se depose en retard, ou elle ne se depose plus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FenetreDeDepot {
    PasEncore,
    Ouverte,
    EnRetard,
    Fermee,
}

pub fn reporter(nominale: Jour) -> R<Echeance> {
    let (jour, sautes) = socle::date::JoursOuvres::premier_a_partir_de(nominale, droit::feries::feries)?;
    Ok(Echeance { nominale, jour, heure: droit::grammaire::calculs()?.mesures.depot_de_la_dsn.heure_limite, sautes })
}

pub fn selon_le_jour_et_l_heure() -> R<droit::avis::Selon> {
    Ok(droit::avis::Selon::from(&droit::grammaire::calculs()?.effectifs.echeance_de_la_dsn.source).avec(&droit::avis::textes()?.heure_de_la_dsn))
}

/// L'echeance de la DSN du mois `mois` : le `jour_du_mois` (5 ou 15, `Contexte::echeance_dsn`) du mois suivant, reporte
/// au premier jour ouvre.
pub fn du_mois(mois: Mois, jour_du_mois: u32) -> R<Echeance> {
    let suivant = mois.suivant();
    let nominale = suivant.jour_exige(jour_du_mois)?;
    reporter(nominale)
}

/// L'echeance de la DSN du mois `mois` pour cette compagnie (son effectif choisit le 5 ou le 15).
pub fn de_la_compagnie(ctx: &droit::contexte::Contexte, mois: Mois) -> R<Echeance> {
    du_mois(mois, ctx.echeance_dsn()?)
}

/// LE MOIS DONT LA DSN DECLARE CE QUI SE DECLARE UNE FOIS L'AN : `ordinaire`, ou plus tot si la compagnie a cesse son
/// activite ; alors la derniere DSN dont l'echeance tient dans le delai, des le premier jour de ce mois-la.
pub fn mois_de_l_annee_declaree(ctx: &droit::contexte::Contexte, ordinaire: Mois) -> R<Mois> {
    let Some(fin) = ctx.entreprise.fin_d_activite.dite() else { return Ok(ordinaire) };
    let cesse = fin.mois_civil();
    let limite = cesse.premier_jour().apres(droit::grammaire::calculs()?.mesures.cessation_d_activite.delai)?;
    if cesse >= ordinaire {
        return Ok(ordinaire);
    }
    let mut mois = cesse;
    if de_la_compagnie(ctx, mois)?.jour > limite {
        return Err(socle::refus!("Aucune DSN ne se dépose dans le délai qui suit la fin d'activité du {}.", fin.jj_mm_aaaa()).selon(&droit::grammaire::calculs()?.mesures.cessation_d_activite.source));
    }
    while mois < ordinaire && de_la_compagnie(ctx, mois.suivant())?.jour <= limite {
        mois = mois.suivant();
    }
    Ok(mois)
}

fn lisible(j: &Jour) -> String {
    format!("{} {}", j.jour_de_la_semaine(), j.jj_mm_aaaa())
}

impl Echeance {
    /// L'echeance est passee des le lendemain de son jour : la DSN se depose encore le jour meme.
    pub fn passee_au(&self, aujourdhui: &Jour) -> bool {
        *aujourdhui > self.jour
    }

    /// La date a-t-elle bouge ?
    pub fn reportee(&self) -> bool {
        self.jour != self.nominale
    }

    pub fn veille(&self) -> R<Jour> {
        Ok(jour_et_heure::jour_limite(InstantOuJour::Instant(self.limite_de_l_annule_et_remplace()?)))
    }

    pub fn premier_depot(&self) -> R<Jour> {
        self.jour.avant(droit::grammaire::calculs()?.mesures.depot_de_la_dsn.avance)
    }

    pub fn dernier_depot(&self) -> R<Jour> {
        self.nominale.apres(droit::grammaire::calculs()?.mesures.depot_de_la_dsn.retard)
    }

    /// OU EN EST LE DEPOT INITIAL DE CETTE DSN AU JOUR `aujourdhui` : la seule lecture de ses trois dates (le premier
    /// jour, l'echeance, le dernier jour).
    pub fn fenetre(&self, aujourdhui: &Jour) -> R<FenetreDeDepot> {
        Ok(if *aujourdhui < self.premier_depot()? {
            FenetreDeDepot::PasEncore
        } else if !self.passee_au(aujourdhui) {
            FenetreDeDepot::Ouverte
        } else if *aujourdhui <= self.dernier_depot()? {
            FenetreDeDepot::EnRetard
        } else {
            FenetreDeDepot::Fermee
        })
    }

    /// Pourquoi la date a bouge, ou `None`.
    pub fn pourquoi(&self) -> Option<String> {
        if !self.reportee() {
            return None;
        }
        // « Le 15/11/2026 (dimanche) », « Le 05/04/2026 (dimanche), le 06/04/2026 (Lundi de Pâques, fête légale) ».
        let jours: Vec<String> = self.sautes.iter().map(|(j, p)| format!("le {} ({})", j.jj_mm_aaaa(), p)).collect();
        Some(format!(
            "L{} {} pas ouvré{} : l'échéance du {} est reportée au {}.",
            &jours.join(", ")[1..],
            if jours.len() > 1 { "ne sont" } else { "n'est" },
            if jours.len() > 1 { "s" } else { "" },
            self.nominale.jj_mm_aaaa(),
            lisible(&self.jour)
        ))
    }

    /// Les textes qui fondent son jour et son heure, et son report quand il y en a un.
    pub fn selon(&self) -> R<droit::avis::Selon> {
        let textes = droit::avis::textes()?;
        let jour = selon_le_jour_et_l_heure()?;
        Ok(if self.reportee() { jour.avec(&textes.echeance_reportee) } else { jour })
    }

    /// « lundi 16/11/2026 à midi ».
    pub fn phrase(&self) -> String {
        format!("{} {}", lisible(&self.jour), self.heure.dite())
    }

    pub fn limite(&self) -> R<Moment> {
        match jour_et_heure::a_la_minute(self.jour, self.heure) {
            Some(InstantOuJour::Instant(m)) => Ok(m),
            _ => Err(socle::refus!("L'échéance du {} {} n'est pas une heure de Paris.", self.jour.jj_mm_aaaa(), self.heure.dite())),
        }
    }

    /// L'instant limite d'un annule-et-remplace integral : « la veille a minuit » (cahier technique § 1.4.2), le minuit
    /// qui finit la `veille`, soit le debut du jour de l'echeance (`jour_et_heure::jour_limite` en redonne la veille).
    pub fn limite_de_l_annule_et_remplace(&self) -> R<Moment> {
        match jour_et_heure::a_la_minute(self.jour, HeureDuJour::MINUIT) {
            Some(InstantOuJour::Instant(m)) => Ok(m),
            _ => Err(socle::refus!("Le {} à minuit n'est pas une heure de Paris.", self.jour.jj_mm_aaaa())),
        }
    }
}

