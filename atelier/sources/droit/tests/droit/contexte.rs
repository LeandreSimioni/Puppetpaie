//! La configuration datee, lue a la date de la periode.

use droit::contexte::{Contexte, LuDeLaCompagnie};
use droit::fiche::Lue;
use crate::outils::typee::lu;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// TOUTE LA CONFIGURATION EST DATEE : une valeur changee a une date ne touche pas ce qui precede. La compagnie passe de la
/// 3090 a la 1285 et demenage le 01/11/2026 : octobre se lit sous la 3090 et l'ancienne adresse (la fiche, le contexte
/// du mois, la convention que le bareme applique), novembre sous les nouvelles ; la premiere valeur vaut de tout temps
/// (un salarie saisi le 15/10 se trouve pour un contrat d'avant), meme ecrite avec une date.
#[test]
fn une_valeur_changee_a_une_date_ne_touche_pas_ce_qui_precede() {
    use droit::fiche::{ChampsEntreprise, ChampsSalarie, ChangementEntreprise, ChangementSalarie, FicheDatee, FicheEntrepriseDatee, FicheSalarieDatee};
    use socle::date::Jour;
    use crate::outils::{le_jour as j, le_mois as mois};
    let plate = r#"{"raison_sociale": "CIE DATEE", "idcc": "3090", "annexe_convention": "4", "adresse": "21 RUE DU PORT",
                    "premiere_embauche": "2026-01-01", "taux_atmp": {"valeur": 1.25, "code_risque": "923AD", "depuis": "2026-01-01"}}"#;
    let e = |texte: &str| lu::<ChampsEntreprise>(texte);
    let mut ent = FicheEntrepriseDatee::neuve(&e(plate));
    let ce = |texte: &str| lu::<ChangementEntreprise>(texte);
    ent.changer(ce(r#"{"case": "idcc", "valeur": "1285"}"#), Some(&j("2026-11-01")), false, Some("passage en CCNEAC"), None);
    ent.changer(ce(r#"{"case": "annexe_convention", "valeur": null}"#), Some(&j("2026-11-01")), false, None, None);
    ent.changer(ce(r#"{"case": "adresse", "valeur": "8 PLACE DU MARCHE"}"#), Some(&j("2026-11-01")), false, None, None);
    let s = |texte: &str| lu::<ChampsSalarie>(texte);
    let mut sal = FicheSalarieDatee::neuve(&s(r#"{"nom": "BRIOCHE", "prenom": "FANCHON"}"#));
    sal.changer(lu::<ChangementSalarie>(r#"{"case": "emploi", "valeur": "COMEDIENNE"}"#), Some(&j("2026-10-15")), false, None, None);
    // Elle part au Portugal le 06/10 : le mois du depart reste au prelevement a la source (fiche net-entreprises 2981,
    // l. 108-118), l'adresse d'octobre est celle du 1er octobre ; novembre est le premier mois hors de France.
    sal.changer(lu::<ChangementSalarie>(r#"{"case": "residence_a_l_etranger", "valeur": {"pays": "PT", "code_distribution": "1100-148"}}"#), Some(&j("2026-10-06")), true, None, None);
    let mut salaries = droit::fiche::Salaries::default();
    salaries.fiches.insert(droit::contexte::IdSalarie::lire("BRIOCHE").unwrap(), sal);
    let lue = LuDeLaCompagnie {
        racine: PathBuf::from("configuration-datee"),
        entreprise: std::sync::Arc::new(ent),
        salaries: std::sync::Arc::new(salaries),
        spectacles: std::sync::Arc::new(droit::fiche::Spectacles::default()),
        effectifs: Ok(None),
        surcouches: BTreeMap::new(),
        catalogues: droit::catalogue::Catalogues::de(std::path::Path::new("configuration-datee"), None).map(std::sync::Arc::new),
        metiers_crees: Ok(std::sync::Arc::new(droit::emplois::MetiersCrees::aucun())),
    };

    // Le contexte d'aujourd'hui (decembre) et celui d'octobre : la meme compagnie, chacun sous ses valeurs.
    let ctx = Contexte::de(std::sync::Arc::new(lue), j("2026-12-15"), j("2026-12-15"));
    assert_eq!(ctx.entreprise.idcc.portee(), Some("1285"));
    let octobre = ctx.du_mois(mois("2026-10")).unwrap();
    assert_eq!((octobre.entreprise.idcc.portee(), octobre.entreprise.adresse.portee()), (Some("3090"), Some("21 RUE DU PORT")));
    assert_eq!(ctx.entreprise_du_mois(mois("2026-11")).adresse.portee(), Some("8 PLACE DU MARCHE"));
    // La convention que le bareme applique est celle du jour lu, quel que soit le contexte qui le lit.
    let convention = |jour: Jour| ctx.entreprise_lue(&jour).unwrap().fiche.idcc.en_texte();
    assert_eq!((convention(j("2026-10-31")), convention(j("2026-11-01"))), (Some("3090".to_string()), Some("1285".to_string())));
    // La premiere valeur vaut de tout temps, meme ecrite avec une date.
    assert_eq!(ctx.salarie_au(&droit::contexte::IdSalarie::lire("BRIOCHE").unwrap(), &j("2020-03-01")).unwrap().nom.portee(), Some("BRIOCHE"));
    assert_eq!(ctx.au(&j("2020-03-01")).unwrap().salaries[&droit::contexte::IdSalarie::lire("BRIOCHE").unwrap()].emploi.portee(), Some("COMEDIENNE"));
    assert_eq!(ctx.entreprise_au(&j("2019-01-01")).idcc.portee(), Some("3090"));
    let domicile = |jour: &str| ctx.salarie_au(&droit::contexte::IdSalarie::lire("BRIOCHE").unwrap(), &j(jour)).unwrap().domicile_fiscal();
    assert_eq!(domicile("2026-10-20"), droit::fiche::DomicileFiscal::EnFrance);
    assert_eq!(domicile("2026-11-05"), droit::fiche::DomicileFiscal::HorsDeFrance(droit::fiche::RetenueALaSource::Due));
}

/// CE QU'ON CHANGE EST CE QU'ON A VU (#937) : la fiche porte 9001Z, puis 9039G à partir du 01/02/2027 ; vue le 10/02, on
/// saisit 9020Y « à partir du 01/01/2027 ». La valeur montrée (9039G) est remplacée jusqu'au jour montré, ce qui précède
/// garde l'ancienne ; une valeur à venir après ce jour reste.
#[test]
fn une_valeur_datee_avant_celle_montree_la_remplace_jusqu_au_jour_montre() {
    use droit::fiche::{dater, Datee};
    use crate::outils::le_jour as j;
    let mut liste: Option<Vec<Datee<String>>> = Some(vec![
        Datee::dite(None, Some("9001Z".to_string()), None),
        Datee::dite(Some(j("2027-02-01")), Some("9039G".to_string()), None),
        Datee::dite(Some(j("2027-06-01")), Some("9002Z".to_string()), None),
    ]);
    dater(&mut liste, Some("9020Y".to_string()), Some(&j("2027-01-01")), false, None, Some(&j("2027-02-10")));
    let vues: Vec<(Option<String>, Option<String>)> =
        liste.unwrap().into_iter().map(|d| (d.depuis.map(|x| x.jj_mm_aaaa()), d.valeur)).collect();
    assert_eq!(
        vues,
        vec![
            (None, Some("9001Z".to_string())),
            (Some("01/01/2027".to_string()), Some("9020Y".to_string())),
            (Some("01/06/2027".to_string()), Some("9002Z".to_string())),
        ]
    );
}
