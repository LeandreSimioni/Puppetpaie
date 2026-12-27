//! L'ECHEANCE DE DEPOT D'UNE DSN MENSUELLE : UN SEUL ENDROIT la calcule. Tout ce qui dit « la DSN de ce mois
//! est due le... » (l'etat du mois, l'echeancier, les rappels, le filet, l'annule-et-remplace, le signalement d'arret
//! subroge, l'horloge des compagnies fictives) passe par `du_mois` ; aucun front ne la recompte (regle 2).
//!
//! LES TEXTES, tous deposes :
//!
//! - LE JOUR : CSS R. 243-6, II (`atelier/reference/sources/echeances-dsn/legi-securite-sociale-R243-6-LEGIARTI000034668597.xml`) :
//!   « au plus tard aux echeances suivantes : 1° Le 5 de ce mois pour les employeurs dont l'effectif est d'au moins
//!   cinquante salaries et dont la paie est effectuee au cours du meme mois que la periode de travail ; 2° Le 15 de ce mois
//!   dans les autres cas. » Le choix du 5 ou du 15 est `Contexte::echeance_dsn` (l'effectif) ; R. 243-6 ne parle d'aucun
//!   report.
//! - LE REPORT : CSS R. 133-14, I (`atelier/reference/sources/code-de-la-securite-sociale/xml/R133-14.xml`, version en
//!   vigueur depuis le 01/07/2026) : la DSN est adressee « au plus tard aux dates mentionnees a l'article R. 243-6 », et
//!   « Si le delai imparti pour effectuer la declaration sociale nominative expire un jour ferie ou non ouvre, il est
//!   proroge jusqu'au jour ouvrable suivant. »
//! - LA PRATIQUE DU POINT DE DEPOT : le calendrier des declarations de net-entreprises
//!   (`atelier/reference/sources/echeances-dsn/net-entreprises-calendrier-des-declarations-20261015.txt`) : le samedi
//!   05/12/2026 devient le lundi 07/12/2026, le dimanche 15/11/2026 le lundi 16/11/2026. Le samedi est donc non ouvre.
//! - L'HEURE : cahier technique DSN 2026.1, § 1.4.2 (`atelier/reference/norme-dsn/texte/chapitre-1-la-norme.txt`) :
//!   « L'heure limite du depot de la DSN le jour d'echeance est 12h (midi) en France metropolitaine. » Le meme paragraphe :
//!   l'annule-et-remplace integral « au plus tard la veille a minuit » (`Echeance::veille`).
//!
//! LES INFERENCES (aucun texte ne les dit mot pour mot ; le raisonnement est dans
//! `atelier/reference/sources/echeances-dsn/RAPPORT-20261015.md`) :
//!
//! 1. « NON OUVRE » SE LIT SUR LE CALENDRIER DU POINT DE DEPOT, pas sur celui de la compagnie : le samedi, le dimanche et
//!    les onze fetes legales de L. 3133-1 (`feries::feries`), jamais les feries chomes de la compagnie (`feries::chomes`).
//!    La DSN est attendue par le point de depot, qui n'a qu'un calendrier, le national ; une compagnie qui chome un ferie
//!    de plus ne gagne pas un jour, une compagnie ouverte un ferie n'en perd pas.
//! 2. « JOUR OUVRABLE SUIVANT » SE LIT « PREMIER JOUR OUVRE SUIVANT » : un vendredi ferie reporte au lundi, pas au samedi.
//!    A la lettre, un jour ouvrable comprend le samedi ; mais le point de depot traite le samedi en non ouvre (le
//!    calendrier ci-dessus), et un report au samedi retomberait aussitot sur un jour non ouvre. Aucune piece officielle ne
//!    montre ce cas.
//! 3. LA VEILLE DE L'ANNULE-ET-REMPLACE est celle de l'echeance reportee : le cahier dit « la veille » de « la date butoir
//!    de la DSN (5 ou 15) », et R. 133-14, I, proroge cette date. Aucune piece ne tranche.


use socle::date::Jour;
use socle::echec::R;
use socle::mois::Mois;
use socle::paris::{ecrit::jour_et_heure, HeureDuJour, InstantOuJour, Moment};

/// L'heure limite du depot le jour de l'echeance, midi (cahier technique DSN 2026.1, § 1.4.2).
pub const HEURE_LIMITE: HeureDuJour = HeureDuJour::MIDI;

/// L'echeance de depot de la DSN d'un mois.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Echeance {
    /// Le 5 ou le 15 du mois suivant (R. 243-6, II).
    pub nominale: Jour,
    /// Le jour ou la DSN est due, a midi : la nominale, reportee au premier jour ouvre (R. 133-14, I).
    pub jour: Jour,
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

/// `nominale`, reportee au premier jour ouvre qui la suit si elle n'en est pas un (R. 133-14, I ; inferences 1 et 2) :
/// le calendrier du point de depot, les onze fetes legales.
pub fn reporter(nominale: Jour) -> R<Echeance> {
    let (jour, sautes) = socle::date::JoursOuvres::premier_a_partir_de(nominale, droit::feries::feries)?;
    Ok(Echeance { nominale, jour, sautes })
}

/// Les textes qui disent le jour et l'heure ou la DSN est due.
pub fn selon_le_jour_et_l_heure() -> R<droit::avis::Selon> {
    Ok(droit::avis::Selon::from(&droit::regles::regles()?.effectifs.echeance_de_la_dsn.source).avec(&droit::avis::textes()?.heure_de_la_dsn))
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

    /// Le dernier jour (jusqu'a minuit) ou un annule-et-remplace integral est admis : la veille de l'echeance (cahier
    /// technique § 1.4.2 ; inference 3 : la veille de l'echeance reportee), lu de son instant limite
    /// (`limite_de_l_annule_et_remplace`) : une seule limite.
    pub fn veille(&self) -> R<Jour> {
        Ok(jour_et_heure::jour_limite(InstantOuJour::Instant(self.limite_de_l_annule_et_remplace()?)))
    }

    /// LE PREMIER JOUR OU LA DSN DU MOIS PEUT PARTIR : un mois avant son echeance. Cahier technique DSN 2026.1, § 1.4.2
    /// (`atelier/reference/norme-dsn/texte/chapitre-1-la-norme.txt`) : « le dépôt initial de la DSN « normale » peut être
    /// émis jusqu'à 1 mois à l'avance et 3 mois en retard ». INFERENCE : le mois d'avance se compte depuis l'echeance
    /// nominale (le 5 ou le 15 du mois suivant), soit le meme jour du mois declare ; le cahier ne dit pas d'ou il se
    /// compte. Avant ce jour, la DSN est a venir.
    pub fn premier_depot(&self) -> R<Jour> {
        self.nominale.avant(socle::date::Duree::mois(1))
    }

    /// LE DERNIER JOUR OU LA DSN DU MOIS PEUT PARTIR : trois mois apres son echeance (le meme texte que
    /// `premier_depot` : « et 3 mois en retard »). INFERENCE : les trois mois se comptent depuis l'echeance reportee, le
    /// jour ou le retard commence ; le cahier ne dit pas d'ou ils se comptent.
    pub fn dernier_depot(&self) -> R<Jour> {
        self.jour.apres(socle::date::Duree::mois(3))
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
        format!("{} {}", lisible(&self.jour), HEURE_LIMITE.dite())
    }

    /// L'instant limite du depot : son jour, a l'heure limite (`HEURE_LIMITE`, a Paris).
    pub fn limite(&self) -> R<Moment> {
        match jour_et_heure::a_la_minute(self.jour, HEURE_LIMITE) {
            Some(InstantOuJour::Instant(m)) => Ok(m),
            _ => Err(socle::refus!("L'échéance du {} {} n'est pas une heure de Paris.", self.jour.jj_mm_aaaa(), HEURE_LIMITE.dite())),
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

