//! L'allocation journaliere d'un intermittent (annexes VIII et X, art. 14), sur l'exemple 6 du guide de France Travail
//! (`atelier/reference/sources/chomage-intermittents/francetravail-guide-intermittents-20261020.txt`) : un technicien de
//! l'annexe 8, 800 heures et 18 000 € sur 12 mois ; « 39,80 + 12,20 + 12,78 = 64,78 € », chaque partie tronquee au
//! centime.

use droit::allocation::allocation;
use droit::emplois::AnnexeChomage;
use socle::grandeurs::lu::en_texte;
use socle::grandeurs::{Heures, Montant};

#[test]
fn l_exemple_6_du_guide_donne_64_78_euros() {
    let t = allocation().unwrap();
    let sr: Montant = en_texte("18000").unwrap();
    let nht: Heures = en_texte("800").unwrap();
    let plafond: Montant = en_texte("1000").unwrap();
    let e = t.estimer(AnnexeChomage::Viii, sr, nht, plafond).unwrap();
    let m = |x: &str| -> Montant { en_texte(x).unwrap() };
    assert_eq!((e.a, e.b, e.c, e.retenue), (m("39.80"), m("12.20"), m("12.78"), m("64.78")));
}

/// L'exemple 7 du guide de France Travail (l. 523-536) : un technicien, 8 000 € sur la periode de reference, un conge
/// maternite de 120 jours ; « [8 000/(365-120)] x 365 = 11 918,36 € » (annexes VIII et X, art. 11 §2).
#[test]
fn l_exemple_7_du_guide_ramene_8000_euros_a_11918_36() {
    use droit::allocation::SalaireAnnuel;
    use socle::date::Duree;
    let sar = SalaireAnnuel::de(Duree::jours(365), Duree::jours(120)).unwrap();
    let sr: Montant = en_texte("8000").unwrap();
    assert_eq!(sar.du_salaire(sr), en_texte::<Montant>("11918.36").unwrap());
}

/// Les periodes indemnisees (annexes VIII et X, art. 3 §3 et §4) : un conge maternite de 120 jours hors contrat compte
/// 600 heures (cinq par jour) ; une maladie de 30 jours entre deux contrats allonge d'autant la periode, ou entre alors
/// un contrat plus ancien.
#[test]
fn un_conge_maternite_compte_5_heures_par_jour_et_une_maladie_allonge_la_periode() {
    use crate::outils::le_jour;
    use droit::cumul::{Constantes, Declare, EmployeurDeLaLigne, NatureDeLaPeriode, PeriodeIndemnisee};
    use socle::date::Periode;
    let cat = droit::catalogue::Catalogues::de(&std::env::temp_dir(), None).unwrap();
    let c = Constantes::de(&cat, &le_jour("2026-06-30")).unwrap();
    let r = &allocation().unwrap().readmission;
    let x = droit::contexte::IdSalarie::lire("X").unwrap();
    let ligne = |fin: &str, heures: &str| Declare {
        salarie: x.clone(),
        debut: None,
        fin: le_jour(fin),
        heures: en_texte(heures).unwrap(),
        cachets: socle::grandeurs::Cachets::ZERO,
        brut: None,
        heures_enseignement: Heures::ZERO,
        heures_formation: Heures::ZERO,
        employeur: EmployeurDeLaLigne::NonDit,
        annexe: Some(AnnexeChomage::Viii),
    };
    let periode = |nature, du: &str, au: &str| PeriodeIndemnisee { nature, periode: Periode::du_au(le_jour(du), le_jour(au)).unwrap() };
    let h = |x: &str| -> Heures { en_texte(x).unwrap() };

    let maternite = [periode(NatureDeLaPeriode::Maternite, "2026-01-01", "2026-04-30")];
    let a = droit::allocation::affiliation(&cat, &c, r, &[ligne("2026-06-30", "100")], &maternite, &x, le_jour("2026-06-30"), None, None).unwrap();
    assert_eq!((a.position.heures_indemnisees(), a.position.heures_ouverture().unwrap()), (h("600"), h("700")));
    assert_eq!(a.position.jours_du_salaire_annuel().jours_a_ecrire(), 120);

    // Chaque mois sous sa limite de 208 heures (art. 3 §1).
    let lignes = [ligne("2025-05-20", "200"), ligne("2026-05-31", "200")];
    let sans = droit::allocation::affiliation(&cat, &c, r, &lignes, &[], &x, le_jour("2026-05-31"), None, None).unwrap();
    let maladie = [periode(NatureDeLaPeriode::Maladie, "2025-09-01", "2025-09-30")];
    let avec = droit::allocation::affiliation(&cat, &c, r, &lignes, &maladie, &x, le_jour("2026-05-31"), None, None).unwrap();
    assert_eq!((sans.position.heures_ouverture().unwrap(), avec.position.heures_ouverture().unwrap()), (h("200"), h("400")));
    assert_eq!(avec.position.periode.duree().jours_a_ecrire(), 395);
}

/// LE JOUR BUTOIR AVEC UN CONGE MATERNITE (art. 3 §3) : chaque jour de la periode compte cinq heures tant qu'il est dans la
/// fenetre, et en sort a son tour, celui d'une periode qui deborde deja le debut de la fenetre compris. Un conge du
/// 15/05/2025 au 11/08/2025 et 100 heures finissant le 31/05/2026 : 72 jours dans la fenetre, 460 heures ; le lendemain,
/// le 01/06/2025 en sort et il en manque 5 de plus : le butoir est le 31/05/2026.
#[test]
fn chaque_jour_d_un_conge_maternite_sort_de_la_fenetre_a_son_tour() {
    use crate::outils::le_jour;
    use droit::cumul::{Constantes, Declare, EmployeurDeLaLigne, NatureDeLaPeriode, PeriodeIndemnisee};
    use socle::date::Periode;
    let cat = droit::catalogue::Catalogues::de(&std::env::temp_dir(), None).unwrap();
    let c = Constantes::de(&cat, &le_jour("2026-05-31")).unwrap();
    let r = &allocation().unwrap().readmission;
    let x = droit::contexte::IdSalarie::lire("X").unwrap();
    let lignes = [Declare {
        salarie: x.clone(),
        debut: None,
        fin: le_jour("2026-05-31"),
        heures: en_texte("100").unwrap(),
        cachets: socle::grandeurs::Cachets::ZERO,
        brut: None,
        heures_enseignement: Heures::ZERO,
        heures_formation: Heures::ZERO,
        employeur: EmployeurDeLaLigne::NonDit,
        annexe: Some(AnnexeChomage::Viii),
    }];
    let maternite = [PeriodeIndemnisee { nature: NatureDeLaPeriode::Maternite, periode: Periode::du_au(le_jour("2025-05-15"), le_jour("2025-08-11")).unwrap() }];
    let a = droit::allocation::affiliation(&cat, &c, r, &lignes, &maternite, &x, le_jour("2026-05-31"), None, None).unwrap();
    assert_eq!(a.manque, en_texte::<Heures>("47").unwrap());
    let b = droit::allocation::butoir(&cat, &c, r, &lignes, &maternite, &x, None, &a).unwrap().unwrap();
    assert_eq!((b.jour, b.lendemain.manque), (le_jour("2026-05-31"), en_texte::<Heures>("52").unwrap()));
}
