//! Le preavis et le delai de prevenance d'une fin de contrat, tels que la DSN les declare : le code du bloc 52 de
//! l'indemnite selon le motif (S21.G00.52.001), le type de preavis du signalement (S21.G00.63.001) confronte a ce que la
//! paie verse. Textes : `atelier/reference/norme-dsn/texte/bloc-S21.G00.52.txt` (cahier technique 2026.1, p. 250-254),
//! `texte-2027/bloc-S21.G00.63.txt` (les valeurs de 63.001 ; l'extrait 2026.1 s'arrete a la page 279) et
//! `atelier/reference/sources/code-du-travail/articles-20261013.md` (L1234-5, L1226-14, L1221-25, L1221-26).

#[test]
fn le_code_032_n_accompagne_qu_une_inaptitude() {
    // CCH-29 : avec 032, le motif de rupture est 033, 091, 092 ou 099 ; un 032 avec un licenciement ordinaire refuse.
    use droit::natures::MotifDeRupture;
    assert_eq!(droit::permanents::code_52_permis(Some(droit::type_de_prime::TypeDePrime::PreavisPourInaptitude),Some(MotifDeRupture::InaptitudeProfessionnelle)).unwrap(), None);
    assert_eq!(droit::permanents::code_52_permis(Some(droit::type_de_prime::TypeDePrime::PreavisPourInaptitude),Some(MotifDeRupture::InaptitudeDuCdd)).unwrap(), None);
    let refus = droit::permanents::code_52_permis(Some(droit::type_de_prime::TypeDePrime::PreavisPourInaptitude),Some(MotifDeRupture::LicenciementAutreMotif)).unwrap().expect("032 avec 020");
    let selon = refus.selon();
    assert!(selon.mots().contains("092") && selon.ecrits().iter().any(|l| l.contains("CCH-29")), "{:?}", refus);
}

/// LA RUPTURE DE L'APPRENTISSAGE PAR LEQUEL COMMENCE UN CDI N'EST PAS UN LICENCIEMENT : elle a ses propres motifs (cahier
/// technique DSN, S21.G00.62.002, 036, 037 et 084), offerts tant que dure l'apprentissage, sans indemnite de licenciement ni
/// preavis de licenciement (C. trav. L6222-7 et L6222-18 : l'apprenti qui rompt en respecte un, dit et pas compte).
#[test]
fn rompre_l_apprentissage_d_un_cdi_n_est_pas_un_licenciement() {
    use droit::natures::MotifDeRupture;
    let natures = droit::natures::natures().unwrap();
    let cdi = natures.iter().find(|n| n.cle == droit::natures::NatureDeContrat::Cdi).unwrap();
    for motif in [MotifDeRupture::RuptureAnticipeeParLEmployeur, MotifDeRupture::RuptureAnticipeeParLeSalarie, MotifDeRupture::CommunAccord] {
        let offert = |en_apprentissage| cdi.motifs_rupture(en_apprentissage).iter().any(|m| m.code == motif);
        assert!(offert(true) && !offert(false), "{:?}", motif);
        assert!(cdi.rompt_l_apprentissage(motif), "{:?}", motif);
    }
    assert!(droit::permanents::regle_du_preavis(Some(MotifDeRupture::RuptureAnticipeeParLeSalarie), false).unwrap().is_some_and(|t| t.selon().ecrits().iter().any(|l| l.contains("6222-18"))));
    assert!(droit::permanents::sans_preavis(Some(MotifDeRupture::CommunAccord)).unwrap());
    assert!(!cdi.rompt_l_apprentissage(MotifDeRupture::LicenciementAutreMotif));
}
