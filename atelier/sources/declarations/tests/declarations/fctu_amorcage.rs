//! Les controles propres au signalement de fin de contrat (nature 07) : CCH-14 et CCH-15 de `fctu::verifier_controles_07`
//! (`atelier/reference/norme-dsn/texte/bloc-S21.G00.78.txt`, l. 153 ; `bloc-S21.G00.51.txt`, l. 166).

use declarations::fctu::{self, Echec};

#[test]
fn cch_14_la_base_31_est_interdite() {
    let faux = "S21.G00.78.001,'23'\r\nS21.G00.78.001,'31'\r\n";
    match fctu::verifier_controles_07(faux) {
        Err(Echec::Impossible(m)) => assert!(m.phrase.dite_ici().starts_with("CCH-14 : la valeur « 31 »"), "{}", m.phrase.dite()),
        r => panic!("une base 31 est passee : {:?}", r),
    }
}

#[test]
fn cch_15_il_faut_les_trois_blocs_51() {
    let faux = "S21.G00.50.001,'31012026'\nS21.G00.51.011,'001'\nS21.G00.51.011,'002'\n";
    match fctu::verifier_controles_07(faux) {
        Err(Echec::Impossible(m)) => assert!(m.phrase.dite_ici().starts_with("CCH-15") && m.phrase.dite_ici().contains("Manque : 010."), "{}", m.phrase.dite()),
        r => panic!("un FCTU sans salaire de base est passe : {:?}", r),
    }
    let moins = "S21.G00.50.001,'31012026'\nS21.G00.51.011,'001'\n";
    match fctu::verifier_controles_07(moins) {
        Err(Echec::Impossible(m)) => assert!(m.phrase.dite_ici().contains("Manquent : 002, 010."), "{}", m.phrase.dite()),
        r => panic!("{:?}", r),
    }
    let un = "S21.G00.50.001,'31012026'\nS21.G00.51.011,'001'\nS21.G00.51.011,'002'\nS21.G00.51.011,'010'\n";
    fctu::verifier_controles_07(un).unwrap();
    // Par versement : un second bloc 50 sans salaire de base est refuse, meme si le premier l'a.
    let deux = format!("{un}S21.G00.50.001,'31012026'\nS21.G00.51.011,'001'\nS21.G00.51.011,'002'\n");
    match fctu::verifier_controles_07(&deux) {
        Err(Echec::Impossible(m)) => assert!(m.phrase.dite_ici().contains("Versement 2 : Manque : 010."), "{}", m.phrase.dite()),
        r => panic!("un second versement sans salaire de base est passe : {:?}", r),
    }
}
