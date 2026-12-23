//! CHAQUE LIGNE DE COTISATION QU'UN BULLETIN IMPRIME PASSE DANS LE MOTEUR, seule, avec ce que le bulletin en dit et rien
//! d'autre (Léandre, 21/12/2026 : « toutes les lignes, on peut savoir si ça correspond à un calcul cohérent ou non »).
//! Trois reponses, aucune ne juge la paie :
//!
//! - ON LA CONNAIT : sa base, son taux et son montant se tiennent, et son taux est un de ceux du bareme pour sa
//!   cotisation, a sa periode (`droit::taux_connus`) ;
//! - ON CONNAIT LA DIFFERENCE : son taux est celui d'une ligne du glossaire des differences (`ecarts_connus`) ;
//! - ON NE LA CONNAIT PAS : un ecart, qui part chez l'editeur. Il l'y range : une erreur de l'ancien logiciel ou une autre
//!   lecture des textes entre au glossaire, un manque du moteur se corrige.
//!
//! CE QU'UNE LIGNE SEULE NE DIT PAS, et ce que la comparaison de toute la paie (`ecarts`) dit quand elle se fait : un taux
//! connu, mais qui n'est pas celui de ce contrat ; une base ; une cotisation qui manque ; la reduction generale, qui se
//! calcule sur les cumuls de l'annee. Un taux propre a la compagnie (l'AT/MP notifie, sa mutuelle, la prevoyance de ses
//! permanents) n'est dans aucun bareme : de lui, seul le calcul se verifie.

use crate::calcul::BaseDeCotisation;
use crate::ecarts::{CeQuiDiffere, Ecart, MesureDeLEcart, RegroupementDeComparaison};
use crate::ecarts_connus::{Constat, EcartConnuConstate};
use crate::importe::{CotisationImprimee, LogicielDUnBulletin};
use droit::forme_bareme::{IdDeCotisation, Part, ATMP, MUTUELLE, PREVOYANCE, PREVOYANCE_T2, REDUCTION_GENERALE};
use droit::taux_connus::TauxConnus;
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};
use socle::mois::Mois;

/// Ce que les lignes d'un bulletin, lues une a une, disent.
#[derive(Debug, Clone, Default)]
pub struct LignesLues {
    /// Celles qu'on ne connait pas.
    pub ecarts: Vec<Ecart>,
    /// Les libelles que la table de lecture ne rattache a aucune cotisation.
    pub non_rattachees: Vec<String>,
    /// Les erreurs de l'ancien logiciel deja au glossaire.
    pub connus: Vec<EcartConnuConstate>,
}

/// CE QUI SITUE LES LIGNES D'UN BULLETIN : le logiciel qui l'a fait, son mois, le statut qu'il dit, et si le contrat est
/// paye au mois (`None` : le bulletin ne le dit pas).
#[derive(Debug, Clone, Copy)]
pub struct Situation<'a> {
    pub logiciel: Option<&'a LogicielDUnBulletin>,
    pub mois: Mois,
    pub statut: Option<droit::fiche::Statut>,
    pub au_mois: Option<bool>,
}

/// Les lignes `cotisations` d'un bulletin, lues une a une. `connus` : les taux que le bareme connait a sa periode ;
/// `None` : le logiciel n'en livre pas pour elle, et seul le calcul de chaque ligne se verifie.
pub fn lire(cotisations: &[CotisationImprimee], s: Situation, connus: Option<&TauxConnus>) -> R<LignesLues> {
    let mut lues = LignesLues::default();
    for l in cotisations {
        if l.montant_salarie.is_none() && l.montant_employeur.is_none() {
            continue;
        }
        let Some(cotisation) = &l.cotisation else {
            if !lues.non_rattachees.contains(&l.libelle) {
                lues.non_rattachees.push(l.libelle.clone());
            }
            continue;
        };
        for part in [Part::TauxSal, Part::TauxPat] {
            let (taux, montant) = match part {
                Part::TauxSal => (l.taux_salarie, l.montant_salarie),
                Part::TauxPat => (l.taux_employeur, l.montant_employeur),
            };
            let montant = montant.filter(|m| !m.est_nul());
            let base = l.base.and_then(BaseDeCotisation::montant).filter(|b| !b.est_nul());
            let mesure = match (taux.filter(|t| *t != Taux::ZERO), montant, base) {
                (Some(t), Some(m), Some(b)) if !se_tient(b, t, m) => Some(MesureDeLEcart::CalculDeLaLigne { part }),
                (Some(t), Some(m), b) => match un_taux_connu(cotisation, part, s, connus, |c| (t - c).abs() <= crate::ecarts::ECART_DE_TAUX_TOLERE) {
                    true => None,
                    false => au_glossaire(l, cotisation, part, t, m, b, s, &mut lues.connus)?,
                },
                // Un montant sans son taux : le calcul d'un taux connu sur sa base, ou rien qui se juge sans elle.
                (None, Some(m), Some(b)) => match un_taux_connu(cotisation, part, s, connus, |c| se_tient(b, c, m)) {
                    true => None,
                    false => match m.abs().rapport(b).map(|c| c.en_taux().a_deux_decimales()) {
                        Some(t) => au_glossaire(l, cotisation, part, t, m, Some(b), s, &mut lues.connus)?,
                        None => None,
                    },
                },
                (_, None, _) | (None, Some(_), None) => None,
            };
            if let Some(mesure) = mesure {
                lues.ecarts.push(Ecart { cotisation: cotisation.clone(), libelles: vec![l.libelle.clone()], mesure });
            }
        }
    }
    Ok(lues)
}

/// La base `b` au taux `t` fait-elle le montant `m` ? A l'arrondi pres : celui de chaque composant d'un taux compose
/// (`calcul::cotisations`, trois au plus), et celui du taux imprime a trois decimales, qui compte sur une grosse base.
fn se_tient(b: Montant, t: Taux, m: Montant) -> bool {
    let tolerance = Montant::UN_CENTIME.fois(3) + b.abs().fois_taux(Taux::CINQ_DIX_MILLIEMES);
    (b.abs().fois_taux(t.abs()) - m.abs()).abs() <= tolerance
}

/// Un taux du bareme pour `cotisation` et cette part verifie-t-il `est` ? Oui aussi, quand le taux n'est pas du bareme (il
/// est propre a la compagnie, `propre_a_la_compagnie`), quand la ligne en additionne plusieurs, dont le bulletin ne donne
/// pas le detail, ou quand aucun bareme n'est livre pour sa periode.
fn un_taux_connu(cotisation: &RegroupementDeComparaison, part: Part, s: Situation, connus: Option<&TauxConnus>, est: impl Fn(Taux) -> bool) -> bool {
    let Some(connus) = connus else { return true };
    let ids: &[IdDeCotisation] = match cotisation {
        RegroupementDeComparaison::Cotisation(id) if propre_a_la_compagnie(id, s) => return true,
        RegroupementDeComparaison::Cotisation(id) => std::slice::from_ref(id),
        RegroupementDeComparaison::Apec => &RegroupementDeComparaison::DE_L_APEC,
        RegroupementDeComparaison::Autres | RegroupementDeComparaison::Convention | RegroupementDeComparaison::Total(_) => return true,
    };
    ids.iter().any(|id| connus.de_la_part(id, part).any(&est))
}

/// Un taux qu'aucun bareme ne donne : l'AT/MP que l'Assurance Maladie notifie, la sante que la compagnie a choisie, la
/// prevoyance d'un salarie paye au mois (celle de sa convention ou de son contrat) ; et la reduction generale, qui n'a pas
/// de taux.
fn propre_a_la_compagnie(id: &IdDeCotisation, s: Situation) -> bool {
    [ATMP, MUTUELLE, REDUCTION_GENERALE].contains(id) || ([PREVOYANCE, PREVOYANCE_T2].contains(id) && s.au_mois != Some(false))
}

/// UN TAUX `t` QUE LE BAREME NE CONNAIT PAS : une difference du glossaire (`ecarts_connus`), que `connus` recoit si elle se
/// dit a la compagnie, ou un ecart.
#[allow(clippy::too_many_arguments)]
fn au_glossaire(l: &CotisationImprimee, cotisation: &RegroupementDeComparaison, part: Part, t: Taux, m: Montant, b: Option<Montant>, s: Situation, connus: &mut Vec<EcartConnuConstate>) -> R<Option<MesureDeLEcart>> {
    let grandeur = match part {
        Part::TauxPat => CeQuiDiffere::TauxEmployeur,
        Part::TauxSal => CeQuiDiffere::TauxSalarie,
    };
    for k in crate::ecarts_connus::de(s.logiciel, s.mois, s.statut, cotisation)? {
        let Constat::Taux { grandeur: g, applique, texte } = k.constate else { continue };
        if g != grandeur || (applique - t).abs() > crate::ecarts::ECART_DE_TAUX_TOLERE {
            continue;
        }
        if let (true, Some(b)) = (k.se_dit(), b.or_else(|| l.base.and_then(BaseDeCotisation::montant))) {
            let ecart = m.abs() - b.abs().fois_taux(texte).au_centime();
            let (employeur, salarie) = if part == Part::TauxPat { (ecart, Montant::ZERO) } else { (Montant::ZERO, ecart) };
            connus.push(EcartConnuConstate::de(&k, employeur, salarie));
        }
        return Ok(None);
    }
    Ok(Some(MesureDeLEcart::TauxInconnu { part, leur: t }))
}
