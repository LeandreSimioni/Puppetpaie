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
use crate::ecarts::{CeQuiDiffere, Ecart, MesureDeLEcart};
use crate::ecarts_connus::{Constat, EcartConnuConstate};
use crate::importe::CotisationImprimee;
use droit::bulletins::{LogicielDUnBulletin, RegroupementDeComparaison};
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
    /// Le nombre de ses lignes de remuneration soumises : chacune cotise, et s'arrondit.
    pub remunerations: socle::compte::Compte,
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
        // La reduction generale n'a pas de taux : ce que le bulletin imprime a sa place n'en est pas un.
        if *cotisation == RegroupementDeComparaison::Cotisation(REDUCTION_GENERALE) {
            une_cotisation_a_tort(l, cotisation, s, &mut lues.connus)?;
            continue;
        }
        for part in [Part::TauxSal, Part::TauxPat] {
            let (taux, montant) = match part {
                Part::TauxSal => (l.taux_salarie, l.montant_salarie),
                Part::TauxPat => (l.taux_employeur, l.montant_employeur),
            };
            let Some(m) = montant.filter(|m| !m.est_nul()) else { continue };
            let base = l.base.and_then(BaseDeCotisation::montant).filter(|b| !b.est_nul());
            let mesure = match (taux.filter(|t| *t != Taux::ZERO), base) {
                (Some(t), Some(b)) if !se_tient(b, t, m, s) => {
                    let attendu = b.abs().fois_taux(t.abs());
                    Some(MesureDeLEcart::CalculDeLaLigne { part, leur: t, ecart: crate::ecarts::relatif(m.abs(), attendu) })
                }
                (Some(t), b) => {
                    let est = |c: Taux| (t - c).abs() <= crate::ecarts::ECART_DE_TAUX_TOLERE;
                    match un_taux_connu(cotisation, part, s, connus, true, est) || au_glossaire(cotisation, part, m, b, s, est, &mut lues.connus)? {
                        true => None,
                        false => Some(MesureDeLEcart::TauxInconnu { part, leur: t }),
                    }
                }
                // Un montant sans son taux : celui d'un taux connu sur sa base, ou rien qui se juge sans elle.
                (None, Some(b)) => {
                    let est = |c: Taux| se_tient(b, c, m, s);
                    match un_taux_connu(cotisation, part, s, connus, false, est) || au_glossaire(cotisation, part, m, Some(b), s, est, &mut lues.connus)? {
                        true => None,
                        false => m.abs().rapport(b.abs()).map(|c| MesureDeLEcart::TauxInconnu { part, leur: c.en_taux().a_deux_decimales() }),
                    }
                }
                (None, None) => None,
            };
            if let Some(mesure) = mesure {
                lues.ecarts.push(Ecart { cotisation: cotisation.clone(), libelles: vec![l.libelle.clone()], mesure });
            }
        }
    }
    Ok(lues)
}

/// Les composants d'un taux compose, au plus : chacun s'arrondit (`calcul::cotisations`).
const COMPOSANTS: [&str; 3] = ["la retraite", "la CEG", "la CET"];

/// La base `b` au taux `t` fait-elle le montant `m` ? A l'arrondi pres : celui de chaque composant d'un taux compose
/// (`COMPOSANTS`) sur chaque ligne de remuneration (`calcul::cotisations`), et celui du taux imprime a trois decimales,
/// qui compte sur une grosse base.
fn se_tient(b: Montant, t: Taux, m: Montant, s: Situation) -> bool {
    let tolerance = Montant::UN_CENTIME.fois(s.remunerations.et(s.remunerations).max(socle::compte::Compte::de(COMPOSANTS))) + b.abs().fois_taux(Taux::CINQ_DIX_MILLIEMES);
    (b.abs().fois_taux(t.abs()) - m.abs()).abs() <= tolerance
}

/// Un taux du bareme pour `cotisation` et cette part verifie-t-il `est` ? Oui aussi, quand le taux n'est pas du bareme (il
/// est propre a la compagnie, `propre_a_la_compagnie`), quand la ligne est celle ou le modele du bulletin additionne les
/// contributions de l'employeur seul, sans leur detail, ou quand aucun bareme n'est livre pour sa periode. Une ligne de la
/// convention ne se juge qu'a son taux `imprime` : sans lui, elle peut en additionner plusieurs.
fn un_taux_connu(cotisation: &RegroupementDeComparaison, part: Part, s: Situation, connus: Option<&TauxConnus>, imprime: bool, est: impl Fn(Taux) -> bool) -> bool {
    let Some(connus) = connus else { return true };
    let ids: &[IdDeCotisation] = match cotisation {
        RegroupementDeComparaison::Cotisation(id) if propre_a_la_compagnie(id, s) => return true,
        RegroupementDeComparaison::Cotisation(id) => std::slice::from_ref(id),
        RegroupementDeComparaison::Apec => &RegroupementDeComparaison::DE_L_APEC,
        RegroupementDeComparaison::Convention if imprime => &RegroupementDeComparaison::DE_LA_CONVENTION,
        RegroupementDeComparaison::Convention | RegroupementDeComparaison::Autres | RegroupementDeComparaison::Total(_) => return true,
    };
    ids.iter().any(|id| connus.de_la_part(id, part).any(&est))
}

/// Un taux qu'aucun bareme ne donne : l'AT/MP que l'Assurance Maladie notifie, la sante que la compagnie a choisie, la
/// prevoyance d'un salarie paye au mois (celle de sa convention ou de son contrat).
fn propre_a_la_compagnie(id: &IdDeCotisation, s: Situation) -> bool {
    [ATMP, MUTUELLE].contains(id) || ([PREVOYANCE, PREVOYANCE_T2].contains(id) && s.au_mois != Some(false))
}

/// UN TAUX QUE LE BAREME NE CONNAIT PAS EST-IL UNE DIFFERENCE DU GLOSSAIRE (`ecarts_connus`) ? `connus` la recoit si elle
/// se dit a la compagnie. Le glossaire ne se lit qu'apres le bareme : un taux juste n'est jamais dit une erreur.
fn au_glossaire(cotisation: &RegroupementDeComparaison, part: Part, m: Montant, b: Option<Montant>, s: Situation, est: impl Fn(Taux) -> bool, connus: &mut Vec<EcartConnuConstate>) -> R<bool> {
    let grandeur = match part {
        Part::TauxPat => CeQuiDiffere::TauxEmployeur,
        Part::TauxSal => CeQuiDiffere::TauxSalarie,
    };
    for k in crate::ecarts_connus::de(s.logiciel, s.mois, s.statut, cotisation)? {
        let Constat::Taux { grandeur: g, applique, texte } = k.constate else { continue };
        if g != grandeur || !est(applique) {
            continue;
        }
        if let (true, Some(b)) = (k.se_dit(), b) {
            let ecart = m.abs() - b.abs().fois_taux(texte).au_centime();
            let (employeur, salarie) = if part == Part::TauxPat { (ecart, Montant::ZERO) } else { (Montant::ZERO, ecart) };
            connus.push(EcartConnuConstate::de(&k, employeur, salarie));
        }
        return Ok(true);
    }
    Ok(false)
}

/// Une cotisation que le glossaire dit imprimee a tort (`Constat::AbsenteDuCalcul`) : `connus` la recoit.
fn une_cotisation_a_tort(l: &CotisationImprimee, cotisation: &RegroupementDeComparaison, s: Situation, connus: &mut Vec<EcartConnuConstate>) -> R<()> {
    for k in crate::ecarts_connus::de(s.logiciel, s.mois, s.statut, cotisation)? {
        if let (true, Constat::AbsenteDuCalcul { effet }) = (k.se_dit(), k.constate) {
            connus.push(EcartConnuConstate::de(&k, effet.ecart(&mut l.montant_employeur.into_iter()), effet.ecart(&mut l.montant_salarie.into_iter())));
        }
    }
    Ok(())
}
