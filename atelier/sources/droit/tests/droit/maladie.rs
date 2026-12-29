//! L'indemnite journaliere de maladie d'un intermittent (`droit::maladie` ; Code de la securite sociale, R. 313-3, R. 323-1,
//! R. 323-4, R. 323-5 et R. 323-9) : un technicien, ses paies des douze mois civils avant un arret qui commence le
//! 10/12/2026, au SMIC du 30/11/2026 (12,31 €).

use crate::outils::le_jour;
use droit::cumul::{Declare, EmployeurDeLaLigne, NatureDeLaPeriode, PeriodeIndemnisee};
use droit::maladie::{arret_entier, indemnite, BorneDesJours, IndemniteDeMaladie};
use socle::date::Periode;
use socle::grandeurs::lu::en_texte;
use socle::grandeurs::{Heures, Jours, Montant, Par};

/// `par_mois` paies de `brut` et de 60 heures en tout, chacun des `mois` (de l'annee 2025 ou 2026).
fn paies(mois: &[&str], par_mois: usize, brut: &str) -> Vec<Declare> {
    let une = |m: &str, i: usize| Declare {
        salarie: droit::contexte::IdSalarie::lire("X").unwrap(),
        debut: None,
        fin: le_jour(&format!("{}-15", m)),
        heures: en_texte(if i == 0 { "60" } else { "0" }).unwrap(),
        cachets: socle::grandeurs::Cachets::ZERO,
        brut: Some(en_texte(brut).unwrap()),
        heures_enseignement: Heures::ZERO,
        heures_formation: Heures::ZERO,
        employeur: EmployeurDeLaLigne::NonDit,
        annexe: Some(droit::emplois::AnnexeChomage::Viii),
    };
    mois.iter().flat_map(|m| (0..par_mois).map(move |i| une(m, i))).collect()
}

const ANNEE: [&str; 12] = ["2025-12", "2026-01", "2026-02", "2026-03", "2026-04", "2026-05", "2026-06", "2026-07", "2026-08", "2026-09", "2026-10", "2026-11"];

fn arret(nature: NatureDeLaPeriode, au: &str, paies: &[Declare]) -> IndemniteDeMaladie {
    let p = PeriodeIndemnisee { nature, periode: Periode::du_au(le_jour("2026-12-10"), le_jour(au)).unwrap() };
    indemnite(&p, paies, &[p], en_texte("100").ok()).unwrap()
}

#[test]
fn l_indemnite_est_la_moitie_du_gain_de_l_annee_sans_ses_jours_de_chomage() {
    let par_jour = |x: &IndemniteDeMaladie| x.gain.as_ref().unwrap().indemnite.unwrap();
    let u = |t: &str| en_texte::<Par<Montant, Jours>>(t).unwrap();
    // 12 000 € / (365 - 100) / 2 = 22,64 ; moins 6,7 % = 21,12. Du 10 au 24 : 15 jours, dont 3 de carence.
    let x = arret(NatureDeLaPeriode::Maladie, "2026-12-24", &paies(&ANNEE, 1, "1000"));
    assert_eq!(par_jour(&x), (u("22.64"), u("21.12")));
    assert_eq!((x.jours.carence.jours_a_ecrire(), x.jours.payes.jours_a_ecrire(), x.jours.borne), (3, 12, None));
    // Deux paies de 1 500 € par mois : le mois compte au plus 1,4 fois le SMIC mensuel, 1 867,02 € (arrete du 22/05/2026) ; l'indemnite, au plus 1/730
    // de douze de ces plafonds.
    let x = arret(NatureDeLaPeriode::Maladie, "2026-12-24", &paies(&ANNEE, 2, "1500"));
    let g = x.gain.as_ref().unwrap();
    assert_eq!((g.plafond, g.total), (en_texte::<Montant>("2613.83").unwrap(), en_texte::<Montant>("31365.96").unwrap()));
    assert_eq!(par_jour(&x).0, u("42.97"));
}

#[test]
fn les_jours_payes_s_arretent_a_six_mois_sans_l_annee_et_a_360_hors_longue_duree() {
    let payes = |x: IndemniteDeMaladie| (x.jours.payes.jours_a_ecrire(), x.jours.borne);
    let annee = paies(&ANNEE, 1, "1000");
    assert_eq!(payes(arret(NatureDeLaPeriode::Maladie, "2026-12-12", &annee)), (0, None));
    // 180 heures sur trois mois : la courte periode seule ; du 13/12/2026 au 09/06/2027.
    let (jours, borne) = payes(arret(NatureDeLaPeriode::Maladie, "2027-07-31", &paies(&ANNEE[9..], 1, "1000")));
    assert!(jours == 179 && matches!(borne, Some(BorneDesJours::SansLaLongue { mois }) if mois.to_string() == "6 mois"), "{} {:?}", jours, borne);
    let (jours, borne) = payes(arret(NatureDeLaPeriode::Maladie, "2028-06-30", &annee));
    assert!(jours == 360 && matches!(borne, Some(BorneDesJours::AuPlus { sur, .. }) if sur.to_string() == "36 mois"), "{} {:?}", jours, borne);
    assert_eq!(payes(arret(NatureDeLaPeriode::AffectionDeLongueDuree, "2028-06-30", &annee)).1, None);
}

#[test]
fn une_prolongation_continue_le_meme_arret() {
    let de = |nature, du: &str, au: &str| PeriodeIndemnisee { nature, periode: Periode::du_au(le_jour(du), le_jour(au)).unwrap() };
    let suite = de(NatureDeLaPeriode::Maladie, "2026-12-16", "2026-12-31");
    let periodes = [de(NatureDeLaPeriode::ArretPendantUnContrat, "2026-12-01", "2026-12-15"), suite, de(NatureDeLaPeriode::Maladie, "2026-10-01", "2026-10-05")];
    let entier = arret_entier(&suite, &periodes).unwrap();
    assert_eq!((entier.periode.debut(), entier.periode.fin()), (le_jour("2026-12-01"), le_jour("2026-12-31")));
    let x = indemnite(&entier, &paies(&ANNEE, 1, "1000"), &periodes, en_texte("100").ok()).unwrap();
    assert_eq!(x.jours.payes.jours_a_ecrire(), 28);
}
