//! LE PRELEVEMENT A LA SOURCE SANS TAUX TRANSMIS : les grilles de l'article 204 H, et l'abattement d'un contrat court.

use super::valeurs_datees::{ValeurDatee, ValeursDatees};
use super::{notion, Rapport};
use crate::grammaire::frais::{Fait, MotDesFrais};
use crate::grammaire::{DateDUnTexte, Lecteur, Lu, Regle};
use crate::mots::{TextesDUneGrille, TextesDuPrelevement};
use crate::pas::{TauxDePas, ZoneDuPas};
use crate::source::{Fondement, Source};
use socle::date::{Duree, EnJours, Jour};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant};
use socle::valeur_de_texte::{Fois, Rang, RangDit};

/// UNE TRANCHE D'UNE GRILLE : son taux, a partir de ce montant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TranchePas {
    pub a_partir_de: Montant,
    pub taux: TauxDePas,
}

/// UNE GRILLE : le taux de sa tranche la plus basse, puis les tranches au-dessus.
#[derive(Debug, Clone)]
pub struct GrillePas {
    premier: TauxDePas,
    au_dessus: Vec<TranchePas>,
}

impl GrillePas {
    pub fn taux(&self, montant: Montant) -> TauxDePas {
        match self.au_dessus.iter().rev().find(|t| t.a_partir_de <= montant) {
            Some(t) => t.taux,
            None => self.premier,
        }
    }
}

/// Les grilles, selon le domicile du salarie.
#[derive(Debug, Clone)]
pub struct GrillesDuPas {
    metropole: ValeursDatees<GrillePas>,
    guadeloupe_reunion_martinique: ValeursDatees<GrillePas>,
    guyane_mayotte: ValeursDatees<GrillePas>,
}

impl GrillesDuPas {
    pub fn de(&self, zone: ZoneDuPas) -> &ValeursDatees<GrillePas> {
        match zone {
            ZoneDuPas::Metropole => &self.metropole,
            ZoneDuPas::GuadeloupeReunionMartinique => &self.guadeloupe_reunion_martinique,
            ZoneDuPas::GuyaneMayotte => &self.guyane_mayotte,
        }
    }
}

/// CE QUI SE PRELEVE QUAND LA DGFiP N'A PAS TRANSMIS DE TAUX.
#[derive(Debug, Clone)]
pub struct PrelevementSansTauxTransmis {
    pub grilles: GrillesDuPas,
    pub abattement_d_un_contrat_court: ValeursDatees<Montant>,
}

const LORSQUE: Lu = Lu::Regle(Regle::Lorsque);
const NIE: Lu = Lu::Regle(Regle::Nie);
const ET: Lu = Lu::Regle(Regle::Et);
const EN_METROPOLE: Lu = Lu::DesFrais(MotDesFrais::Fait(Fait::EnMetropole));

/// Ce que les textes disent du domicile d'une zone.
fn domiciles(zone: ZoneDuPas) -> Vec<Vec<Lu>> {
    let (dom, mayotte) = (notion("departement_d_outre_mer"), notion("mayotte"));
    match zone {
        ZoneDuPas::Metropole => vec![vec![EN_METROPOLE], vec![EN_METROPOLE, ET, notion("hors_de_france")]],
        ZoneDuPas::GuadeloupeReunionMartinique => vec![vec![dom.clone(), dom.clone(), ET, dom]],
        ZoneDuPas::GuyaneMayotte => vec![vec![dom, ET, mayotte]],
    }
}

/// L'alinea de l'article dont une phrase dit le tableau : « b) Pour les contribuables… », « Le tableau du second alinéa du b ».
enum AlineaDuTableau {
    LeSien(char),
    Modifie(char),
}

fn alinea_du_tableau(s: &Source) -> Option<AlineaDuTableau> {
    let une_lettre = |m: &str| match m.chars().collect::<Vec<_>>()[..] {
        [c] if c.is_ascii_lowercase() => Some(c),
        _ => None,
    };
    let annonce = s.citation.split_once('|').map(|(annonce, _)| annonce)?;
    match annonce.split_once("alinéa du ") {
        Some((_, suit)) => suit.split_whitespace().next().and_then(une_lettre).map(AlineaDuTableau::Modifie),
        None => annonce.split_once(')').and_then(|(avant, _)| avant.split_whitespace().last().and_then(une_lettre)).map(AlineaDuTableau::LeSien),
    }
}

impl Lecteur<'_> {
    fn une_phrase<'f>(&self, textes: &'f Fondement) -> R<&'f Source> {
        match textes.sources()[..] {
            [seule] => Ok(seule),
            _ => Err(socle::fichiers::absent("la phrase d'une grille du prélèvement à la source")),
        }
    }

    /// Le jour ou commence une grille : celui que dit son titre, ou le premier du mois dont la loi dit le rang apres sa promulgation.
    fn debut_d_une_grille(&self, textes: &Fondement, zone: ZoneDuPas) -> R<Jour> {
        let s = self.une_phrase(textes)?;
        let lus = self.lire(s)?;
        let du_titre = |avant: &[Lu]| avant.strip_prefix(&["grille", "defaut", "contribuable", "domicilie"].map(notion)[..]).is_some_and(|ou| domiciles(zone).iter().any(|d| d == ou));
        let apres_la_promulgation = [Lu::Regle(Regle::Ou), Lu::Regle(Regle::Effectue), Lu::Regle(Regle::AuMoins)];
        let premier = |r: &Rang<EnJours>| r.duree() == Duree::<EnJours>::UN_JOUR;
        let promulguee = match s.date {
            Some(DateDUnTexte::DUneLoi(jour)) => Some(jour),
            _ => None,
        };
        match (&lus[..], promulguee) {
            ([avant @ .., Lu::Jour(jour)], None) if du_titre(avant) => Ok(*jour),
            ([avant @ .., Lu::Annee(annee)], None) if du_titre(avant) => Ok(annee.premier_jour()),
            ([avant @ .., Lu::Rang(RangDit::Jours(jour)), Lu::Rang(RangDit::Mois(mois)), promulgation, loi], Some(promulguee))
                if *avant == apres_la_promulgation && premier(jour) && [promulgation, loi] == [&notion("promulgation"), &notion("loi")] =>
            {
                Ok(promulguee.mois_civil().apres(mois.duree())?.premier_jour())
            }
            _ => Err(self.faute(s, "elle ne dit pas quand commence cette grille")),
        }
    }

    /// Les tranches d'un tableau : chacune commence ou finit celle d'avant, la premiere n'a pas de debut, ni la derniere de fin.
    fn tranches_d_une_grille(&self, s: &Source, annonces: &[Vec<Lu>]) -> R<GrillePas> {
        let faute = || self.faute(s, "ses tranches ne se suivent pas, d'un montant au suivant");
        let lus = self.lire(s)?;
        let (montant, a_ce_taux) = (["mensuel", "prelevement"].map(notion), notion("proportionnel"));
        let mut reste = annonces.iter().find_map(|a| lus.strip_prefix(&a[..]).filter(|suite| suite.starts_with(&montant))).ok_or_else(|| self.faute(s, "elle n'annonce pas la grille de cette zone"))?;
        let (mut premier, mut au_dessus, mut debut) = (None, Vec::new(), Some(Montant::ZERO));
        while !reste.is_empty() {
            let rangee = reste.strip_prefix(&montant[..]).ok_or_else(faute)?;
            let (des, suite) = match rangee {
                [Lu::Regle(Regle::AuMoins), Lu::Montant(des), ET, suite @ ..] => (*des, suite),
                [Lu::Regle(Regle::AuMoins), Lu::Montant(des), suite @ ..] => (*des, suite),
                _ => (Montant::ZERO, rangee),
            };
            let (sous, suite) = match suite {
                [Lu::Regle(Regle::InferieurA), Lu::Montant(sous), suite @ ..] => (Some(*sous), suite),
                _ => (None, suite),
            };
            let Some([Lu::Taux(taux), suite @ ..]) = suite.strip_prefix(std::slice::from_ref(&a_ce_taux)) else { return Err(faute()) };
            if debut != Some(des) || sous.is_some_and(|s| s <= des) {
                return Err(faute());
            }
            let taux = TauxDePas::du_taux(*taux).ok_or_else(faute)?;
            match premier {
                None => premier = Some(taux),
                Some(_) => au_dessus.push(TranchePas { a_partir_de: des, taux }),
            }
            (debut, reste) = (sous, suite);
        }
        match (debut, premier) {
            (None, Some(premier)) => Ok(GrillePas { premier, au_dessus }),
            _ => Err(faute()),
        }
    }

    /// Les grilles d'une zone : celles de son alinea de l'article, puis celles des lois qui en recrivent le tableau.
    fn grilles_d_une_zone(&self, zone: ZoneDuPas, t: &[TextesDUneGrille], formules: &mut Vec<String>) -> R<ValeursDatees<GrillePas>> {
        // « Lorsque le débiteur ne dispose pas d'un taux […], il est appliqué un taux proportionnel ».
        let quand = [LORSQUE, NIE, notion("autorite_administrative"), Lu::Regle(Regle::Ou), LORSQUE, notion("anterieur"), notion("antepenultieme"), notion("prelevement"), notion("appliquer"), notion("proportionnel")];
        // « les contribuables autres que ceux mentionnés aux b et c du présent 1 », ou ceux qui y ont leur domicile.
        let annonces: Vec<Vec<Lu>> = match zone {
            ZoneDuPas::Metropole => vec![vec![notion("contribuable"), Lu::Regle(Regle::Non), ET, Lu::Nombre(Coefficient::UN)]],
            ZoneDuPas::GuadeloupeReunionMartinique | ZoneDuPas::GuyaneMayotte => domiciles(zone).into_iter().map(|d| [&["contribuable", "domicilie"].map(notion)[..], &d].concat()).collect(),
        };
        let annonces: Vec<Vec<Lu>> = annonces.iter().flat_map(|a| [[&quand[..], a].concat(), a.clone()]).collect();
        let mut de_la_zone = None;
        let mut grilles = Vec::new();
        for textes in t {
            let s = self.une_phrase(&textes.tableau)?;
            let valeur = match alinea_du_tableau(s) {
                Some(AlineaDuTableau::LeSien(lettre)) if de_la_zone.is_none_or(|z| z == lettre) => {
                    de_la_zone = Some(lettre);
                    self.tranches_d_une_grille(s, &annonces)?
                }
                Some(AlineaDuTableau::Modifie(lettre)) if de_la_zone == Some(lettre) => self.tranches_d_une_grille(s, &[vec![notion("modifie")], Vec::new()])?,
                _ => return Err(self.faute(s, "elle ne dit pas le tableau de cette zone")),
            };
            let source = Fondement::reunis(vec![&textes.a_compter_du, &textes.tableau]).ok_or_else(|| socle::fichiers::absent("une grille du prélèvement à la source"))?;
            let a_compter_du = self.debut_d_une_grille(&textes.a_compter_du, zone)?;
            let premiere = TranchePas { a_partir_de: Montant::ZERO, taux: valeur.premier };
            let tranches = std::iter::once(&premiere).chain(&valeur.au_dessus).map(|t| format!("{} % dès {}", t.taux, socle::texte::euros(t.a_partir_de)));
            formules.push(format!("[prélèvement à la source, {}] à compter du {} : {}", zone.type_du_taux().libelle(), a_compter_du.jj_mm_aaaa(), tranches.collect::<Vec<_>>().join(", ")));
            grilles.push(ValeurDatee { a_compter_du, valeur, source });
        }
        self.suite(grilles)
    }

    /// « égal à 748 euros (1 495,04 / 2) », « en vigueur à compter de cette même date ».
    fn abattement_d_un_contrat_court(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<ValeurDatee<Montant>> {
        let n = notion;
        let sujets = [n("mensuel"), n("net"), n("imposable"), Lu::Regle(Regle::LeSmic), n("abattement"), n("contrat_de_travail"), n("court"), Lu::Regle(Regle::Divise)];
        self.selon(textes, &sujets, formules, |x| {
            let (a_compter_du, net): (Jour, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            let valeur: Montant = x.posee(Rapport::Vaut)?;
            let (rappel, parts): (Fois, Fois) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            // « 748 euros (1 495,04 / 2) » : a moins d'un euro pres.
            let ecart = valeur * parts.nombre() - net;
            let moins_d_un_euro = Montant::UN_EURO * parts.nombre();
            match Montant::UN_EURO * rappel.nombre() == net && ecart < moins_d_un_euro && -ecart < moins_d_un_euro {
                true => Ok(ValeurDatee { a_compter_du, valeur, source: textes.clone() }),
                false => Err(x.faute("elle divise un autre montant que celui qu'elle dit")),
            }
        })
    }

    pub(super) fn prelevement_sans_taux_transmis(&self, t: &TextesDuPrelevement, formules: &mut Vec<String>) -> R<PrelevementSansTauxTransmis> {
        let grilles = GrillesDuPas {
            metropole: self.grilles_d_une_zone(ZoneDuPas::Metropole, &t.metropole, formules)?,
            guadeloupe_reunion_martinique: self.grilles_d_une_zone(ZoneDuPas::GuadeloupeReunionMartinique, &t.guadeloupe_reunion_martinique, formules)?,
            guyane_mayotte: self.grilles_d_une_zone(ZoneDuPas::GuyaneMayotte, &t.guyane_mayotte, formules)?,
        };
        let abattements = t.abattement_d_un_contrat_court.iter().map(|textes| self.abattement_d_un_contrat_court(textes, formules)).collect::<R<Vec<_>>>()?;
        Ok(PrelevementSansTauxTransmis { grilles, abattement_d_un_contrat_court: self.suite(abattements)? })
    }
}
