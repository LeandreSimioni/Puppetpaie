//! Les minima conventionnels : le jour ou un accord de salaires lie la compagnie.

use droit::minima::{accord, grille_au, lie_depuis};
use crate::outils::typee::{code_livre, lire, lu};

/// UN ACCORD LIE L'ADHERENTE D'UN SIGNATAIRE DES SA DATE, TOUTE AUTRE COMPAGNIE DES SON EXTENSION. L'accord de salaires
/// de la 1285 du 1er juillet 2026 s'applique « a compter du 1er aout 2026 pour les montants des salaires minima », « a
/// compter du 1er septembre 2026 pour les montants des indemnites et primes » (art. 5) ; il oblige « les signataires ou
/// membres des organisations ou groupements signataires » (C. trav. L2262-1) ; son extension « prend effet a compter de
/// la date de publication » de l'arrete (arrete du 7 septembre 2026, art. 2, JORF du 19/09/2026 ; L2261-15). Fichiers :
/// `atelier/reference/sources/kali-1285-accord-salaires-2026/` (art5, arrete art2, transcription) et
/// `legi-entrepot/articles.jsonl.gz`. Un accord que rien n'etend ne lie que les adherents.
#[test]
fn un_accord_lie_l_adherente_des_sa_date_et_toute_compagnie_des_son_extension() {
    let t: droit::minima::Table = lire(&code_livre(), "minima-conventionnels.json");
    let a = accord(&t, &droit::minima::AccordDeSalaires::lire("kali-1285-accord-salaires-20260701").unwrap()).expect("l'accord de 2026 de la 1285 est dans la table");
    let j = crate::outils::le_jour;
    let o = |org: Option<&str>| org.map(|o| droit::forme_bareme::OrganisationPatronale::lire(o).unwrap());
    let lie = |org: Option<&str>, depuis: socle::date::Jour| lie_depuis(a, o(org).as_ref(), depuis).map(|x| x.iso());

    // Les minima (01/08) et les indemnites (01/09), pour une adherente d'un signataire (sa cle, que le bareme reconnait).
    for org in ["SYNDEAC", "LES FORCES MUSICALES", "SCENE ENSEMBLE"] {
        assert_eq!(lie(Some(org), j("2026-08-01")).as_deref(), Some("2026-08-01"), "{}", org);
        assert_eq!(lie(Some(org), j("2026-09-01")).as_deref(), Some("2026-09-01"), "{}", org);
    }
    // Sans adhesion, ou adherente d'une organisation qui n'a pas signe : le jour de la publication de l'extension.
    for org in [None, Some("UNE AUTRE ORGANISATION")] {
        assert_eq!(lie(org, j("2026-08-01")).as_deref(), Some("2026-09-19"), "{:?}", org);
        assert_eq!(lie(org, j("2026-09-01")).as_deref(), Some("2026-09-19"), "{:?}", org);
    }
    // Un accord qui n'est pas etendu ne lie que les adherentes.
    let non_etendu: droit::minima::Convention = lu(
        r#"{"signataires": ["SYNDEAC"], "fixee_par": {"nom": "accord du 1er juillet 2026", "en_vigueur": "2026-08-01", "source": {"idcc": "1285", "emetteur": "convention", "lien": "https://www.legifrance.gouv.fr/conv_coll/id/KALIARTI000054981896", "citation": "Accord du 1er juillet 2026 […] depuis le 1er août 2026"}}}"#,
    );
    assert_eq!(lie_depuis(&non_etendu, o(Some("SYNDEAC")).as_ref(), j("2026-08-01")), Some(j("2026-08-01")));
    assert_eq!(lie_depuis(&non_etendu, None, j("2026-08-01")), None);

    // La grille du jour suit la meme date : celle de l'accord des qu'il lie la compagnie, celle d'avant jusque-la.
    let depuis = |org: Option<&str>, jour: socle::date::Jour| grille_au(&t, &droit::clauses::IDCC_CCNEAC, o(org).as_ref(), Some(jour)).unwrap().1.map(|x| x.iso());
    assert_eq!(depuis(Some("SYNDEAC"), j("2026-07-31")), None);
    assert_eq!(depuis(Some("SYNDEAC"), j("2026-08-01")).as_deref(), Some("2026-08-01"));
    assert_eq!(depuis(None, j("2026-09-18")), None);
    assert_eq!(depuis(None, j("2026-09-19")).as_deref(), Some("2026-09-19"));
}
