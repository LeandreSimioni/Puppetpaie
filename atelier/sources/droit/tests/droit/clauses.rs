//! Les echeances d'un contrat (`droit::echeances`) : sa remise au salarie et son avenant ecrit, selon la loi et la convention.

use droit::clauses as c;

/// Les textes d'une echeance, leurs mots et leurs noms.
fn textes(e: &droit::echeances::Echeance) -> String {
    e.selon.ecrits().join("\n")
}

/// LA REMISE DU CONTRAT A DUREE DETERMINEE : « au plus tard, dans les deux jours ouvrables suivant l'embauche »
/// (code du travail, L. 1242-13, `atelier/reference/sources/code-du-travail/xml/L1242-13.xml`) ; pour l'artiste
/// musicien de la 1285, « au plus tard 15 jours ouvrables précédant l'engagement » (titre XV, `remise_du_contrat` de sa
/// couche, `atelier/reference/sources/chomage-intermittents/kali-1285-organisation-travail-repetitions-representations-
/// 20261020.md`, l. 763). Un jour ouvrable va du lundi au samedi.
#[test]
fn la_remise_du_contrat_suit_l1242_13_et_la_1285_pour_ses_musiciens() {
    let j = crate::outils::le_jour;
    let code = |c: &str| droit::fiche::CodeEmploiFt::lire(c).unwrap();
    // Un vendredi : le samedi, puis le lundi (le dimanche n'est pas ouvrable).
    let loi = droit::echeances::remise_du_contrat(&j("2026-11-20"), Some(&droit::fiche::IDCC_3090), Some(&code("ART170")), None).unwrap();
    assert_eq!(loi.jour(), j("2026-11-23"));
    assert!(textes(&loi).contains("1242-13"), "{}", textes(&loi));
    // Le meme musicien sous la 1285 : quinze jours ouvrables avant le jeudi 10/12, sans compter les dimanches.
    let musicien = droit::echeances::remise_du_contrat(&j("2026-12-10"), Some(&c::IDCC_CCNEAC), Some(&code("ART170")), None).unwrap();
    assert_eq!(musicien.jour(), j("2026-11-23"));
    assert!(textes(&musicien).contains("1285") && textes(&musicien).contains("15 jours ouvrables"), "{}", textes(&musicien));
    // Un metier hors du titre XV, sous la 1285 : la loi seule.
    let autre = droit::echeances::remise_du_contrat(&j("2026-12-10"), Some(&c::IDCC_CCNEAC), Some(&code("ZZZ999")), None).unwrap();
    assert_eq!(autre.jour(), j("2026-12-12"));
    assert!(textes(&autre).contains("1242-13"), "{}", textes(&autre));
}

/// L'AVENANT ECRIT : « au plus tard 15 jours ouvrés après l'accord verbal des parties » (3090, art. 7.1 ; 1285, V.3,
/// `avenant_ecrit` de leur couche), et « au plus tard à la date de prise d'effet » (R. 1221-40). Un jour ouvre va du
/// lundi au vendredi.
#[test]
fn l_avenant_s_ecrit_avant_son_effet_et_15_jours_ouvres_apres_l_accord() {
    let j = crate::outils::le_jour;
    // Un accord le mardi 01/12 : trois semaines de cinq jours, le mardi 22/12.
    for idcc in [&droit::fiche::IDCC_3090, &c::IDCC_CCNEAC] {
        let e = droit::echeances::avenant_ecrit(&j("2026-12-01"), &j("2027-02-01"), true, Some(idcc), None).unwrap();
        assert_eq!(e.jour(), j("2026-12-22"), "{}", textes(&e));
    }
    // Un CDD : la 3090 ne fixe le délai que pour un contrat à durée indéterminée ; la 1285, pour tout contrat.
    let cdd = |effet: &str, idcc: &droit::fiche::Idcc| droit::echeances::avenant_ecrit(&j("2026-12-01"), &j(effet), false, Some(idcc), None).unwrap();
    assert_eq!(cdd("2027-02-01", &droit::fiche::IDCC_3090).jour(), j("2027-02-01"));
    assert_eq!(cdd("2027-02-01", &c::IDCC_CCNEAC).jour(), j("2026-12-22"));
    // Un jour ajouté le 10, convenu le 1er : le 10. Convenu après son premier jour : le jour de l'accord.
    assert_eq!(cdd("2026-12-10", &c::IDCC_CCNEAC).jour(), j("2026-12-10"));
    assert_eq!(cdd("2026-11-20", &c::IDCC_CCNEAC).jour(), j("2026-12-01"));
    assert!(textes(&cdd("2026-12-10", &c::IDCC_CCNEAC)).contains("1221-40"));
}
