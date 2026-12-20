//! Le fichier pour la banque suit le guide du CFONB pour le virement SEPA (V2.6, § 3.2.1 :
//! `atelier/reference/sources/iban/cfonb-guide-pain001-03-09-v2.6-extraits-20261030.md`) : un lot par date d'execution
//! (index 2.17), sa somme et celle du message (index 1.7 et 2.5, au centime), « NOTPROVIDED » quand le BIC de la
//! compagnie n'est pas dit et aucun PSP du beneficiaire quand le sien ne l'est pas (§ 3.2.1.2) ; un salarie sans IBAN
//! n'a pas de fichier.

use documents::motif_de_virement::MotifDeVirement;
use documents::virement_sepa::{RemiseDeVirements, VirementPourLaBanque};
use socle::date::Jour;

fn jour(t: &str) -> Jour {
    socle::forme::lire_texte(&format!("\"{}\"", t), "le jour").unwrap()
}

fn compte(json: &str) -> droit::fiche::Banque {
    socle::forme::lire_texte(json, "le compte").unwrap()
}

#[test]
fn le_fichier_pour_la_banque_suit_le_guide_du_virement_sepa() {
    let mars = socle::mois!("2026-03");
    let motif = MotifDeVirement::de("Compagnie du Fil de Fer", mars, &[]).unwrap();
    let virement = |nom: &str, banque: &str, montant: &str, le: &str| VirementPourLaBanque {
        nom: nom.to_string(),
        compte: compte(banque),
        montant: socle::grandeurs::lu::ecrite(montant).unwrap(),
        le: jour(le),
        motif: motif.clone(),
    };
    let remise = RemiseDeVirements {
        compagnie: "Compagnie du Fil de Fer".to_string(),
        compte: compte(r#"{"iban": "FR76 3000 1007 9412 3456 7890 185"}"#),
        mois: mars,
        virements: vec![
            virement("MARCHETOT Solène", r#"{"iban": "FR7612345007943252044000023", "bic": "AGRIFRPP"}"#, "812.40", "2026-03-31"),
            virement("FERRAND Basile", r#"{"iban": "FR7630001000640000000000040"}"#, "1000", "2026-03-31"),
            virement("L'ÉCUYER Zoé", r#"{"iban": "BE68539007547034"}"#, "95.05", "2026-04-02"),
        ],
    };
    let cree_le = socle::paris::Moment::derniere_seconde_a_paris(jour("2026-04-02")).unwrap();
    let x = remise.message(cree_le).unwrap();

    assert!(x.contains("<MsgId>SALAIRES-202603-20260402T235959</MsgId>"), "{}", x);
    assert!(x.contains("<NbOfTxs>3</NbOfTxs>\n<CtrlSum>1907.45</CtrlSum>"), "{}", x);
    // Deux dates de paiement, deux lots, chacun sa date et sa somme.
    assert_eq!(x.matches("<PmtInf>").count(), 2);
    assert!(x.contains("<NbOfTxs>2</NbOfTxs>\n<CtrlSum>1812.40</CtrlSum>"), "{}", x);
    assert!(x.contains("<ReqdExctnDt>2026-03-31</ReqdExctnDt>") && x.contains("<ReqdExctnDt>2026-04-02</ReqdExctnDt>"));
    // L'IBAN compacte ; la compagnie sans BIC : « NOTPROVIDED » ; un seul salarie a un BIC, un seul PSP du beneficiaire.
    assert!(x.contains("<IBAN>FR7630001007941234567890185</IBAN>"));
    assert_eq!(x.matches("<Id>NOTPROVIDED</Id>").count(), 2);
    assert_eq!(x.matches("<CdtrAgt>").count(), 1);
    // Les noms dans le jeu latin, le motif tel quel, les montants au point.
    assert!(x.contains("<Nm>L ECUYER Zoe</Nm>") && x.contains("<Nm>MARCHETOT Solene</Nm>"), "{}", x);
    assert!(x.contains("<InstdAmt Ccy=\"EUR\">1000.00</InstdAmt>"));
    assert!(x.contains(&format!("<Ustrd>{}</Ustrd>", motif.texte())));

    // Un salarie sans IBAN : pas de fichier.
    let mut sans = remise;
    sans.virements[1].compte = compte("{}");
    assert!(sans.message(cree_le).is_err());
    // Un BIC que la fiche admet et que le schema du message refuse (un 1 en septieme place) : pas de fichier.
    let mut mauvais_bic = sans;
    mauvais_bic.virements[1].compte = compte(r#"{"iban": "FR7630001000640000000000040", "bic": "ABCDFR1A"}"#);
    assert!(mauvais_bic.message(cree_le).is_err());
}
