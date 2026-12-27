//! La retenue a la source d'un salarie domicilie hors de France, contre l'exemple de la fiche net-entreprises 2981.

use droit::forme_bareme::Pile;
use socle::date::Jour;
use socle::grandeurs::Montant;

/// Le bareme livre lu au jour `j`.
fn livre_au(j: Jour) -> std::sync::Arc<Pile> {
    droit::contexte::socle_livre_au(&j).unwrap_or_else(|e| panic!("{}", e.phrase)).expect("le barème est livré à ce jour")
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
