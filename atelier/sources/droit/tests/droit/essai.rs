//! La duree maximale de la periode d'essai (`droit::essai`). Textes : code du travail L. 1242-10 (« un jour par semaine,
//! dans la limite de deux semaines lorsque la durée initialement prévue au contrat est au plus égale à six mois et d'un
//! mois dans les autres cas », `atelier/reference/sources/code-du-travail/xml/L1242-10.xml`), L. 1221-19 (deux, trois,
//! quatre mois, `xml/L1221-19.xml`) ; convention 3090, art. 7.4 (« artistes interprètes : 2 mois de travail effectif »,
//! `atelier/reference/sources/kali-3090-titres-vii-x-xi-annexes-20260924.md`).

use droit::essai::{au_dela, plafond};
use droit::fiche::{Statut, StatutConventionnel as S, IDCC_3090};
use droit::natures::NatureDeContrat as N;
use socle::date::{Jour, PeriodeOuverte};

#[test]
fn la_periode_d_essai_ne_depasse_pas_ce_que_le_texte_permet() {
    let (cddu, cdd, cdi) = (N::CdduSpectacle.proprietes().unwrap(), N::Cdd.proprietes().unwrap(), N::Cdi.proprietes().unwrap());
    let j = crate::outils::le_jour;
    let du = |debut: Jour, fin: Option<Jour>| PeriodeOuverte::du(debut, fin).unwrap();
    let jours = |p: Option<droit::essai::Plafond>| p.map(|p| p.jours);
    let d = crate::outils::jours;

    // Un CDD de six mois au plus : un jour par semaine, deux semaines au plus.
    let jules = plafond(&cdd, &du(j("2026-01-12"), Some(j("2026-06-30"))), Some(S::AgentDeMaitrise), Statut::Technicien, Some(&IDCC_3090)).unwrap();
    assert_eq!(jours(jules.clone()), Some(d(14)));
    let dit = au_dela(d(30), jules.as_ref()).unwrap();
    assert!(dit.detail().contains("1242-10") && dit.texte().contains("14 jours"), "{:?}", dit);
    assert!(au_dela(d(14), jules.as_ref()).is_none());
    assert_eq!(jours(plafond(&cdd, &du(j("2026-03-02"), Some(j("2026-03-22"))), None, Statut::Technicien, None).unwrap()), Some(d(3)));
    assert_eq!(jours(plafond(&cddu, &du(j("2026-11-20"), Some(j("2026-11-22"))), None, Statut::Artiste, Some(&IDCC_3090)).unwrap()), Some(d(0)));
    // Plus de six mois : un jour par semaine, un mois au plus.
    assert_eq!(jours(plafond(&cdd, &du(j("2026-01-12"), Some(j("2026-07-20"))), None, Statut::Technicien, None).unwrap()), Some(d(27)));
    assert_eq!(jours(plafond(&cdd, &du(j("2026-01-12"), Some(j("2026-12-31"))), None, Statut::Technicien, None).unwrap()), Some(d(31)));
    // Un CDD sans terme : sa duree minimale n'est pas dite, rien ne se juge.
    assert_eq!(plafond(&cdd, &du(j("2026-01-12"), None), None, Statut::Technicien, None).unwrap(), None);

    // Un CDI : deux mois pour un employe, trois pour un agent de maitrise, quatre pour un cadre ; un artiste de la 3090,
    // deux mois ; sans classement, rien.
    let cdi_du = du(j("2026-01-12"), None);
    assert_eq!(jours(plafond(&cdi, &cdi_du, Some(S::Employe06), Statut::Technicien, None).unwrap()), Some(d(59)));
    assert_eq!(jours(plafond(&cdi, &cdi_du, Some(S::AgentDeMaitrise), Statut::Technicien, None).unwrap()), Some(d(90)));
    assert_eq!(jours(plafond(&cdi, &cdi_du, Some(S::Cadre04), Statut::Technicien, None).unwrap()), Some(d(120)));
    assert_eq!(jours(plafond(&cdi, &cdi_du, Some(S::Cadre04), Statut::Artiste, Some(&IDCC_3090)).unwrap()), Some(d(59)));
    assert_eq!(plafond(&cdi, &cdi_du, None, Statut::Technicien, None).unwrap(), None);
    let cadre = plafond(&cdi, &cdi_du, Some(S::Cadre04), Statut::Technicien, None).unwrap();
    assert!(au_dela(d(121), cadre.as_ref()).unwrap().detail().contains("1221-19"));
}
