//! Le bordereau Urssaf se calcule : le montant du bloc 22 (et de l'ordre 20) est la somme des lignes 23, chacune
//! valorisee au taux de la table des CTP de l'Urssaf et arrondie a l'euro. Contre les 75 bordereaux que CoolPaie a
//! deposes et que l'Urssaf a preleves (`bordereaux-reels.json` : les blocs 22 et 23 tels qu'ecrits, rien d'autre).

use crate::outils::{dec, lire_donnee};
use documents::bordereau::{montant, LigneBordereau, TauxDeLaLigne};
use droit::organismes::{CodeCtp, QualifiantDAssiette};
use serde::Deserialize;
use socle::date::Jour;
use socle::grandeurs::Montant;

/// Un montant de l'oracle.
fn m(t: &str) -> Montant {
    dec(t)
}

/// `bordereaux-reels.json` : ce qu'il est, et les bordereaux.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reels {
    #[serde(deserialize_with = "socle::forme::non_lue")]
    quoi: socle::forme::NonLue,
    bordereaux: Vec<Reel>,
}

/// Un bordereau preleve : son jour, le montant declare, ses lignes 23 (code, qualifiant, taux AT, assiette, montant).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reel {
    jour: Jour,
    declare: String,
    lignes: Vec<[String; 5]>,
}

fn l(code: &str, qualifiant: &str, assiette: &str, taux_at: &str) -> LigneBordereau {
    LigneBordereau {
        code: CodeCtp::lire(code).unwrap(),
        qualifiant: QualifiantDAssiette::du_code(qualifiant).unwrap(),
        taux_at: Some(taux_at).filter(|s| !s.is_empty()).map(|t| TauxDeLaLigne::AtMp(dec(t))),
        assiette: Some(dec(assiette)),
        montant: None,
        commune: None,
    }
}

/// CSS L. 133-10 (`code-de-la-securite-sociale/articles-20261013.md`) : « arrondi a l'euro le plus proche. La fraction
/// d'euro egale a 0,50 est comptee pour 1 » -- et non au pair : 0,50 donne 1, 1,50 donne 2, 2,50 donne 3.
#[test]
fn la_fraction_d_euro_egale_a_cinquante_centimes_est_comptee_pour_un() {
    for (avant, apres) in [("0.50", "1"), ("1.50", "2"), ("2.50", "3"), ("2.49", "2"), ("2.51", "3"), ("1000.50", "1001"), ("0.49", "0")] {
        assert_eq!(m(avant).a_l_euro(), m(apres), "{} EUR", avant);
    }
}

#[test]
fn un_montant_negatif_s_arrondit_comme_son_oppose_par_inference() {
    // INFERENCE (`atelier/reference/sources/arrondi-euro/LISEZ-MOI.md`) : L. 133-10 dit « la fraction d'euro egale a 0,50
    // est comptee pour 1 » sans dire le signe, et aucun texte depose ne le dit. Le moteur arrondit -2,50 comme 2,50, au
    // signe pres : une regularisation qui retire ce qu'un mois a declare retire le meme euro.
    for (avant, apres) in [("-0.50", "-1"), ("-2.50", "-3"), ("-2.49", "-2"), ("-2.51", "-3")] {
        assert_eq!(m(avant).a_l_euro(), m(apres), "{} EUR", avant);
        assert_eq!(m(avant).a_l_euro(), -(-m(avant)).a_l_euro(), "{} EUR", avant);
    }
}

#[test]
fn un_ctp_inconnu_fait_refuser() {
    let e = montant(&[l("000", "920", "100.00", "")], &crate::outils::le_jour("2026-09-01")).unwrap_err().phrase.dite();
    assert!(e.contains("000") && e.contains("Rien n'est ecrit"), "{}", e);
}

/// Une ligne d'oracle : code, qualifiant, taux AT, assiette, montant (vides s'ils manquent).
fn ligne(c: &[String; 5]) -> LigneBordereau {
    let champ = |i: usize| c[i].as_str();
    LigneBordereau {
        code: CodeCtp::lire(champ(0)).unwrap(),
        qualifiant: QualifiantDAssiette::du_code(champ(1)).unwrap(),
        // Le calcul lit le taux, quelle que soit la ligne qui le porte.
        taux_at: Some(champ(2)).filter(|s| !s.is_empty()).map(|t| TauxDeLaLigne::AtMp(dec(t))),
        assiette: Some(champ(3)).filter(|s| !s.is_empty()).map(m),
        montant: Some(champ(4)).filter(|s| !s.is_empty()).map(m),
        commune: None,
    }
}

/// Octobre 2025 : 393 declares et preleves, 394 calcules. Les lignes arrondies une a une font 394, leur somme brute
/// 393,23 : un euro que CoolPaie a arrondi autrement ce mois-la, et qu'aucune variante n'explique sans casser d'autres
/// bordereaux. L'exception connue, et la seule : (jour, declare, calcule).
const OCTOBRE_2025: (&str, &str, &str) = ("2025-10-01", "393.00", "394.00");

#[test]
fn les_75_bordereaux_preleves_se_recalculent_au_centime_sauf_octobre_2025() {
    let v: Reels = lire_donnee("bordereaux-reels.json");
    let bordereaux = &v.bordereaux;
    assert_eq!(bordereaux.len(), 75);
    let mut ecarts = Vec::new();
    for b in bordereaux {
        let le_jour = b.jour.iso();
        let declare = b.declare.as_str();
        let lignes: Vec<LigneBordereau> = b.lignes.iter().map(ligne).collect();
        let calcule = montant(&lignes, &b.jour).unwrap_or_else(|e| panic!("{} : {}", le_jour, e.phrase.dite()));
        if calcule != m(declare) {
            ecarts.push((le_jour, declare, socle::grandeurs::ecrit::norme::montant(calcule)));
        }
    }
    let attendus = [(OCTOBRE_2025.0.to_string(), OCTOBRE_2025.1, OCTOBRE_2025.2.to_string())];
    assert_eq!(ecarts, attendus);
}
