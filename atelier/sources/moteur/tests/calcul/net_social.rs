//! Le montant net social : ce que chaque rubrique livree hors assiette est pour lui (decret n° 2023-1378, CSS R. 844-1 II ;
//! C. trav. R. 3243-1, 9° bis ; FAQ du BOSS). Le moteur lit ce qu'est une ligne hors assiette dans la `nature` de sa
//! rubrique ; une autre nature se refuse (regle 1).

use droit::catalogue::HorsAssiette;

#[test]
fn chaque_rubrique_livree_hors_assiette_dit_ce_qu_elle_est_pour_le_net_social() {
    let cat = mur::catalogues(&crate::outils::dossier_de_test("net_social", "catalogue")).unwrap().au(&crate::outils::le_jour("2026-10-28")).unwrap();
    let mut vus: Vec<(String, HorsAssiette)> = Vec::new();
    // Une mention ne paie rien : elle n'est ni dans l'assiette ni hors d'elle (`droit::catalogue::NatureDeRubrique::Mention`).
    for r in cat.iter().filter(|r| !r.soumis && r.origine == droit::catalogue::OrigineDeRubrique::Base && r.nature != droit::catalogue::NatureDeRubrique::Mention) {
        vus.push((r.code.to_string(), r.hors_assiette().unwrap_or_else(|e| panic!("{} : {}", r.code, e.phrase))));
    }
    vus.sort_by(|a, b| a.0.cmp(&b.0));
    let attendu: Vec<(String, HorsAssiette)> = [
        // La prise en charge obligatoire de l'abonnement de transport public : un remboursement de frais (C. trav.
        // L. 3261-2 ; BOSS, Frais professionnels, chapitre 4).
        ("abonnement_transport", HorsAssiette::Frais),
        // Sa part au-dela de la prise en charge obligatoire : un remboursement de frais aussi (BOSS, Frais professionnels,
        // § 620 : « dans la limite des frais réellement engagés »).
        ("abonnement_transport_au_dela", HorsAssiette::Frais),
        ("acompte", HorsAssiette::Mouvement),
        // Une indemnite que l'employeur verse, dans le montant net social (BOSS, montant net social).
        ("activite_partielle", HorsAssiette::Revenu),
        // Une gratification en nature (fiche net-entreprises 1332), qui suit celle en argent.
        ("avantage_nature_stage", HorsAssiette::Revenu),
        ("defraiement_forfait", HorsAssiette::Frais),
        ("defraiement_reel", HorsAssiette::Frais),
        // Le forfait mobilites durables : un remboursement de frais de trajet (C. trav. L. 3261-3-1 ; BOSS, Frais
        // professionnels, § 1080-1170).
        ("forfait_mobilites_durables", HorsAssiette::Frais),
        // « Les gratifications des stagiaires sont des rémunérations » (BOSS, montant net social, Q 11).
        ("gratification_stage", HorsAssiette::Revenu),
        // Les indemnites journalieres que la compagnie subrogee reverse : dans le montant net social « pour leur montant net
        // des prelevements sociaux » (BOSS, montant net social, Q 13 bis).
        ("ijss_nettes", HorsAssiette::Revenu),
        ("indemnite_double_residence", HorsAssiette::Frais),
        ("indemnite_installation", HorsAssiette::Frais),
        ("indemnite_kilometrique", HorsAssiette::Frais),
        ("indemnite_licenciement", HorsAssiette::Revenu),
        ("indemnite_licenciement_au_dela", HorsAssiette::Revenu),
        ("indemnite_licenciement_conventionnelle", HorsAssiette::Revenu),
        ("indemnite_licenciement_sans_csg", HorsAssiette::Revenu),
        ("indemnite_mise_a_la_retraite", HorsAssiette::Revenu),
        ("indemnite_mise_a_la_retraite_conventionnelle", HorsAssiette::Revenu),
        ("indemnite_rupture_au_dela_imposable", HorsAssiette::Revenu),
        ("indemnite_rupture_conventionnelle", HorsAssiette::Revenu),
        ("indemnite_rupture_conventionnelle_imposable", HorsAssiette::Revenu),
        ("indemnite_rupture_conventionnelle_supplement", HorsAssiette::Revenu),
        ("indemnite_rupture_conventionnelle_supplement_imposable", HorsAssiette::Revenu),
        ("indemnite_speciale_licenciement", HorsAssiette::Revenu),
        // Le logement et les repas d'un jour a l'etranger : un remboursement de frais (BOSS, Frais professionnels,
        // § 1380-1390).
        ("journee_a_l_etranger", HorsAssiette::Frais),
        ("nuitee", HorsAssiette::Frais),
        ("petit_dejeuner", HorsAssiette::Frais),
        ("repas", HorsAssiette::Frais),
        ("restauration", HorsAssiette::Frais),
        ("trop_percu", HorsAssiette::Mouvement),
    ]
    .iter()
    .map(|(c, h)| (c.to_string(), *h))
    .collect();
    assert_eq!(vus, attendu);
}
