//! Le motif d'un virement de salaire tient en 140 caracteres (`Max140Text` du guide pain.001 du CFONB, index 2.99 :
//! `atelier/reference/sources/iban/cfonb-guide-pain001-v2.1-extraits-20261202.md`) : sa forme longue quand ses contrats
//! y tiennent, sa forme courte sinon, un refus quand meme elle ne tient pas ; un numero de contrat y reste un seul mot.

use documents::motif_de_virement::{MotifDeVirement, LONGUEUR_DU_MOTIF};
use engagement::numeros::NumeroContrat;

fn contrats(numeros: &[&str]) -> Vec<NumeroContrat> {
    numeros.iter().map(|n| NumeroContrat::lire(n).unwrap()).collect()
}

#[test]
fn le_motif_tient_en_140_caracteres_et_garde_chaque_numero_en_un_mot() {
    let decembre = socle::mois!("2026-12");
    let nom = "Compagnie du Fil de Fer";

    // La forme longue : la compagnie, le mois, chaque contrat.
    let long = MotifDeVirement::de(nom, decembre, &contrats(&["FE2.26.09", "FE2.26.11"])).unwrap();
    assert_eq!(long.texte(), "Cie du Fil de Fer dec 2026 FE2.26.09 FE2.26.11");

    // Au-dela de 140 caracteres, la forme courte, qui compte les contrats.
    let dix: Vec<String> = (0..10).map(|i| format!("FILDEFER.2026.12.{:03}", i)).collect();
    let dix: Vec<&str> = dix.iter().map(String::as_str).collect();
    let court = MotifDeVirement::de(nom, decembre, &contrats(&dix)).unwrap();
    assert_eq!(court.texte(), "Cie du Fil de Fer dec 2026, 10 contrats");

    // Un nom qui ne tient pas meme dans la forme courte : refus.
    let trop_long = "A".repeat(LONGUEUR_DU_MOTIF);
    assert!(MotifDeVirement::de(&trop_long, decembre, &contrats(&["FE2.26.09"])).is_err());

    // Un numero a barre et espace reste un seul mot, chaque caractere que le motif ne garde pas devenu un tiret.
    let barre = MotifDeVirement::de(nom, decembre, &contrats(&["FE2/26 09"])).unwrap();
    assert_eq!(barre.texte(), "Cie du Fil de Fer dec 2026 FE2-26-09");
}
