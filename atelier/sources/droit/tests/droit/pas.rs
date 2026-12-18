//! Le prelevement a la source contre `pas/` : la grille de l'article 204 H du CGI (`taux_par_defaut`, `du_versement`),
//! de 0 a 10 000 EUR, de part et d'autre des changements de bareme. Un cas est un bareme, un jour, une zone (et, pour un
//! versement, un taux recu et un contrat court) ; il rend un resultat par montant de `MONTANTS`, ecrit une fois quand ils
//! sont tous le meme. `PUPPETPAIE_REECRIRE_ORACLES=1` reecrit les references.

use crate::outils::l_annee;
use crate::outils::typee::{cas_de, jouer};
use droit::forme_bareme::{PasParDefaut, Pile};
use droit::pas::{du_versement, taux_par_defaut, ErreurPas, TauxDePas, TauxRecu, Versement};
use droit::type_taux_pas::TypeDeTauxPas;
use serde::{Deserialize, Serialize};
use socle::date::Jour;
use socle::grandeurs::Montant;

/// Les montants de la grille, de part et d'autre de chaque seuil des baremes de 2025 et 2026.
const MONTANTS: [&str; 40] = [
    "0", "0.01", "100", "747.99", "748", "765.99", "766", "1000", "1590.99", "1591", "1619.99", "1620", "1634.99", "1635",
    "1635.01", "1650.50", "1697.99", "1698", "1806.995", "1807", "2000", "2059.99", "2060", "2500", "2737.5", "2738",
    "3134.99", "3135", "3570.99", "3571", "4018.5", "4019", "5000", "5623.995", "5624", "7036.99", "7037", "8789", "10000",
    "-50",
];

fn montants() -> Vec<Montant> {
    MONTANTS.iter().map(|m| socle::grandeurs::lu::en_texte(m).unwrap()).collect()
}

/// Le bareme d'un cas : un socle livre (`brut-2025`, `brut-2026`), sans section du PAS (`vide`), ou sans grille.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Bareme {
    #[serde(rename = "brut-2025")]
    Brut2025,
    #[serde(rename = "brut-2026")]
    Brut2026,
    #[serde(rename = "vide")]
    Vide,
    #[serde(rename = "sans-grille")]
    SansGrille,
}

/// Le bareme livre lu au jour `j`.
fn livre_au(j: Jour) -> std::sync::Arc<Pile> {
    droit::contexte::socle_livre_au(&j).unwrap_or_else(|e| panic!("{}", e.phrase.dite())).expect("le barème est livré à ce jour")
}

/// La pile d'un bareme au jour `le`, pour ce que le PAS en lit : la section du PAS du bareme livre de l'annee du cas, lue
/// a ce jour, borne a cette annee (sans jour : son dernier) ; avant l'annee, l'abattement n'a pas encore de valeur.
fn pile(b: Bareme, le: Option<Jour>) -> Pile {
    let section = match b {
        Bareme::Vide => None,
        Bareme::SansGrille => Some(PasParDefaut::default()),
        Bareme::Brut2025 | Bareme::Brut2026 => {
            let an = l_annee(if b == Bareme::Brut2025 { "2025" } else { "2026" });
            let (debut, fin) = (an.premier_jour(), an.dernier_jour());
            let jour = match le {
                Some(l) if l < debut => debut,
                Some(l) if l > fin => fin,
                Some(l) => l,
                None => fin,
            };
            let mut s = livre_au(jour).pas_taux_par_defaut.clone().expect("le barème livré porte le PAS");
            if le.is_some_and(|l| l < debut) {
                s.abattement_contrats_courts = None;
            }
            Some(s)
        }
    };
    // Le reste de la pile est celui d'un socle livre : le PAS n'en lit que sa section.
    Pile { pas_taux_par_defaut: section, ..std::sync::Arc::unwrap_or_clone(livre_au(l_annee("2026").premier_jour())) }
}

/// Ce que rend le PAS pour un montant : sa valeur, ou son refus (la phrase).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Rendu<T> {
    Ok(T),
    SansGrille(String),
    Erreur(String),
}

impl<T> From<Result<T, ErreurPas>> for Rendu<T> {
    fn from(r: Result<T, ErreurPas>) -> Rendu<T> {
        match r {
            Ok(v) => Rendu::Ok(v),
            Err(ErreurPas::SansGrille(m)) => Rendu::SansGrille(m.phrase.dite()),
            Err(ErreurPas::Autre(m)) => Rendu::Erreur(m.phrase.dite()),
        }
    }
}

/// Les resultats d'un cas, un par montant : un seul quand ils sont tous le meme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Suite<R> {
    Tous(R),
    UnParMontant(Vec<R>),
}

fn suite<R: PartialEq>(r: Vec<R>) -> Suite<R> {
    if r.iter().all(|x| *x == r[0]) {
        Suite::Tous(r.into_iter().next().unwrap())
    } else {
        Suite::UnParMontant(r)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CasDuTaux {
    bareme: Bareme,
    le: Option<Jour>,
    zone: String,
}

/// Le taux recu d'un versement, tel que le compte rendu le donne : sa mise a disposition, que le prelevement ne lit pas,
/// n'est pas dans le cas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TauxDuCas {
    taux: TauxDePas,
    type_taux: Option<TypeDeTauxPas>,
    identifiant: droit::pas::IdentifiantDuTauxPas,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CasDuVersement {
    bareme: Bareme,
    le: Option<Jour>,
    zone: String,
    contrat_court: bool,
    recu: Option<TauxDuCas>,
}

fn taux_du_cas(c: &CasDuTaux) -> Suite<Rendu<(String, TypeDeTauxPas)>> {
    suite(montants().into_iter().map(|m| taux_par_defaut(&pile(c.bareme, c.le), m, c.le, &c.zone).map(|(t, g)| (t.to_string(), g)).into()).collect())
}

fn versement_du_cas(c: &CasDuVersement) -> Suite<Rendu<Versement>> {
    let mis_a_disposition = socle::paris::Moment::a_paris(crate::outils::le_jour("2025-01-01"), socle::paris::HeureDuJour::MINUIT).unwrap();
    let t = c.recu.as_ref().map(|r| TauxRecu { taux: r.taux, r#type: r.type_taux, identifiant: r.identifiant.clone(), mis_a_disposition, en_retour_de: None });
    suite(montants().into_iter().map(|m| du_versement(t.as_ref(), &pile(c.bareme, c.le), m, c.le, c.contrat_court, &c.zone).into()).collect())
}

#[test]
fn le_taux_par_defaut_de_zero_a_dix_mille_euros() {
    let cas: Vec<CasDuTaux> = cas_de("pas/taux_par_defaut.json");
    assert!(cas.len() * MONTANTS.len() > 8000);
    jouer("pas/taux_par_defaut.json", cas, taux_du_cas);
}

#[test]
fn le_prelevement_d_un_versement() {
    let cas: Vec<CasDuVersement> = cas_de("pas/du_versement.json");
    assert!(cas.len() > 40);
    jouer("pas/du_versement.json", cas, versement_du_cas);
}


/// LA RETENUE D'UN SALARIE DOMICILIE HORS DE FRANCE (`droit::pas::retenue_du_mois`), au bareme livre de 2026 : l'exemple
/// de la fiche net-entreprises 2981 (l. 194-195 : un net imposable de 2 000 € retient 12 % × (1 800 − 1 440) = 43,20 €),
/// le seuil de 8 € par mois (CGI 1671 A), et l'artiste, 15 % du brut moins ses cotisations, abattu de 10 % (CGI 182 A bis).
#[test]
fn la_retenue_d_un_non_resident() {
    use droit::pas::{retenue_du_mois, BaseDeLaRetenue};
    let euros = |m: &str| -> Montant { socle::grandeurs::lu::en_texte(m).unwrap() };
    let bar = livre_au(socle::piece::Zone::lue("2026-06-01", socle::piece::format::JourIso).valeur().unwrap());
    let retenue = |salaires: &str, artistes: &str| retenue_du_mois(&bar, BaseDeLaRetenue { salaires: euros(salaires), artistes: euros(artistes) }).unwrap();
    assert_eq!(retenue("2000", "0"), euros("43.20"));
    // 1 500 € abattus a 1 350 € : sous la premiere limite, rien.
    assert_eq!(retenue("1500", "0"), Montant::ZERO);
    // 1 670 € : 1 503 €, 12 % de 63 € = 7,56 €, qui n'excede pas 8 € : rien.
    assert_eq!(retenue("1670", "0"), Montant::ZERO);
    // 5 000 € : 4 500 €, 12 % de 2 736 € plus 20 % de 324 € = 328,32 + 64,80.
    assert_eq!(retenue("5000", "0"), euros("393.12"));
    // L'artiste : 1 000 € abattus a 900 €, 15 % = 135 €.
    assert_eq!(retenue("0", "1000"), euros("135"));
}
