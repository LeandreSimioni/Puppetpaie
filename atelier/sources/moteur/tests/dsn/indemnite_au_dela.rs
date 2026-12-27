//! UNE INDEMNITE DE FIN DE CONTRAT PLUS HAUTE QUE CE QUE LA LOI ET LA CONVENTION DONNENT. Le du ne paie rien ; ce que la
//! compagnie verse de plus est exonere d'impot et de cotisations tant que le tout tient sous la moitie de l'indemnite, ou
//! deux fois le brut de l'annee civile d'avant (CGI, art. 80 duodecies, 1, 3°, a), et paie la CSG et la CRDS sans abattement ;
//! le reste cotise et s'impose (`atelier/reference/sources/boss/boss-indemnites-de-rupture-20260601.txt`, § 60, 80, 360 et
//! 380). La DSN dit ce qui n'est pas du en un seul 022, et sa part exoneree en 055 (fiche net-entreprises 2698).
//!
//! Les Faisceaux licencient SVOBODA (2 500 € par mois depuis le 01/01/2026) le 30/11/2026, et lui versent 20 000 €. Sans paie
//! en 2025, la limite est la moitie, 10 000 €. Pour une faute grave, rien n'est du, et la CSG laisse ce qu'un licenciement
//! ordinaire aurait donne ; apres une demission, rien n'est exonere. Au-dela de deux plafonds annuels (96 120 € en 2026), les
//! cotisations n'exonerent plus (CSS, art. L242-1, II, 7°). Une rupture conventionnelle se partage de meme, et l'employeur
//! doit 40 % de ce qui ne cotise pas (CSS, art. L137-12).

use serde_json::{json, Value};

use crate::outils::rejeu::{rejouer_dossier, scenario};
use crate::outils::{adresse, dossier_de_test, grandeur, individu, le_mois, nombre, paie_ecrite, paires, reussi, route, sous, valider};
use socle::grandeurs::{Montant, Taux};

/// La page de la paie de novembre 2026 de SVOBODA, son contrat fini pour le motif `motif` avec 20 000 € d'indemnite, et ses
/// rubriques dans la DSN.
fn novembre(motif: &str, test: &str) -> (Value, Vec<(String, String)>) {
    let preavis = if motif == "087" { json!({"type": "90", "debut": null, "fin": null}) } else { json!({"type": "01", "debut": "2026-11-01", "fin": "2026-11-30"}) };
    let (page, dsn) = fin_du_contrat(test, ("2026-01-01", 2500), json!({"motif_rupture": motif, "preavis": preavis, "indemnite_licenciement": 20000}));
    (page, individu(&dsn, "SVOBODA"))
}

/// La rupture conventionnelle de SVOBODA, pour `convenu` euros, son contrat (debut, salaire par mois) fini le 30/11/2026 ; et
/// toute la DSN.
fn rupture_conventionnelle(test: &str, contrat: (&str, u32), convenu: u32) -> (Value, String) {
    let fin = json!({"motif_rupture": "043", "signature_convention": "2026-10-15", "preavis": {"type": "90", "debut": null, "fin": null},
        "indemnite_licenciement": convenu});
    fin_du_contrat(test, contrat, fin)
}

/// La page de la paie de novembre 2026 de SVOBODA, son CDI (debut, salaire par mois) fini le 30/11/2026 comme `fin` le dit, et
/// la DSN du mois.
fn fin_du_contrat(test: &str, (debut_du_cdi, salaire): (&str, u32), mut fin: Value) -> (Value, String) {
    let d = dossier_de_test("indemnite_au_dela", test);
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(scenario("faisceaux-sans-civilite").join("gestes.jsonl")).unwrap();
    let debut: Vec<&str> = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\"")).collect();
    std::fs::write(sc.join("gestes.jsonl"), debut.join("\n") + "\n").unwrap();
    let (_, c) = rejouer_dossier(&sc, &d);
    let fiche = json!({"nom": "entreprise", "confirme": true, "changements": [
        {"case": "declarant_dsn", "valeur": {"civilite": "01", "nom_prenom_affichage": "Appia Adolphe", "tel": "0100000052", "email": "direction@les-faisceaux.invalid"}},
        {"case": "taxe_sur_les_salaires", "valeur": {"tva": "assujettie", "part_tva": 100}}
    ]});
    reussi(&route(&c, "enregistrer-fiche", fiche, "2026-01-05"));
    let cdi = json!({"salarie": "SVOBODA", "nature": "cdi", "debut": debut_du_cdi, "salaire_mensuel": salaire, "quotite_contrat": nombre("151.67")});
    let premier = &debut_du_cdi[..7];
    let id = json!(adresse(&c, le_mois(premier), "SVOBODA", None));
    reussi(&valider(&c, premier, Some(&id), &cdi, &format!("{}-05", premier)));

    let id = json!(adresse(&c, le_mois("2026-11"), "SVOBODA", None));
    for (cle, jour) in [("fin", "2026-11-30"), ("dernier_jour_paye", "2026-11-30"), ("notification_rupture", "2026-10-30")] {
        fin[cle] = json!(jour);
    }
    reussi(&crate::outils::modifier(&c, "2026-11", &id, &fin, true, None, "2026-11-28"));
    let r = route(&c, "depot-apercu", json!({"mois": "2026-11"}), "2026-11-30");
    let dsn = std::fs::read_to_string(reussi(&r)["fichier"].as_str().unwrap()).unwrap();
    (paie_ecrite(&c, "2026-11", "SVOBODA", None), dsn)
}

/// Ce que verse la ligne `code` de la paie, rien si elle n'y est pas.
fn ligne(p: &Value, code: &str) -> Montant {
    p["remuneration"].as_array().unwrap().iter().filter(|l| l["code"] == code).map(|l| grandeur::<Montant>(l["montant"].as_str().unwrap())).sum()
}

/// Les montants des blocs 52 de type `code`.
fn blocs_52(v: &[(String, String)], code: &str) -> Vec<Montant> {
    v.windows(2).filter(|w| w[0] == ("S21.G00.52.001".to_string(), code.to_string())).map(|w| grandeur(&w[1].1)).collect()
}

fn total(p: &Value, cle: &str) -> Montant {
    grandeur(p[cle].as_str().unwrap_or_else(|| panic!("{} : {}", cle, p)))
}

#[test]
fn une_indemnite_de_licenciement_au_dela_du_du_se_partage() {
    let (page, dsn) = novembre("020", "licenciement");
    let p = &page["paie"];
    let du = ligne(p, "indemnite_licenciement") + ligne(p, "indemnite_licenciement_conventionnelle");
    let (exoneree, soumise) = (ligne(p, "indemnite_licenciement_au_dela"), ligne(p, "indemnite_licenciement_au_dela_soumise"));
    assert!(du > Montant::ZERO, "{}", p);
    assert_eq!((du + exoneree, soumise), (grandeur("10000"), grandeur("10000")), "{}", p);

    // La CSG : la moitie soumise et la part exoneree, sans abattement ; le reste du brut, abattu de 1,75 %.
    let csg = p["lignes"].as_array().unwrap().iter().find(|l| l["id"] == "csg_ded").unwrap_or_else(|| panic!("la CSG : {}", p));
    let base: Montant = grandeur(csg["base"].as_str().unwrap());
    let salaire = total(p, "brut") - soumise;
    let garanties: Montant = p["lignes"].as_array().unwrap().iter().filter(|l| l["id"] == "prevoyance" || l["id"] == "mutuelle").map(|l| grandeur::<Montant>(l["montant_pat"].as_str().unwrap())).sum();
    assert_eq!(base, soumise + exoneree + salaire.fois_taux(grandeur::<Taux>("98.25")).au_centime() + garanties, "{}", p);

    assert_eq!(blocs_52(&dsn, "022"), vec![exoneree + soumise], "{:?}", dsn);
    assert_eq!(blocs_52(&dsn, "055"), vec![exoneree], "{:?}", dsn);
    // Son net verse part du net imposable (norme, S21.G00.50.004) : ce qui n'est pas imposable n'y est pas.
    let net_verse: Vec<Montant> = dsn.iter().filter(|(k, _)| k == "S21.G00.50.004").map(|(_, v)| grandeur(v)).collect();
    assert_eq!(net_verse, vec![total(p, "net_a_payer") - du - exoneree], "{}", p);
}

#[test]
fn pour_une_faute_grave_la_csg_laisse_ce_qu_un_licenciement_aurait_donne() {
    let (du, ordinaire) = (ligne(&novembre("020", "ordinaire").0["paie"], "indemnite_licenciement"), "indemnite_licenciement_sans_csg");
    let (page, dsn) = novembre("087", "faute_grave");
    let p = &page["paie"];
    assert_eq!((ligne(p, "indemnite_licenciement"), ligne(p, ordinaire)), (Montant::ZERO, du), "{}", p);
    assert_eq!(ligne(p, "indemnite_licenciement_au_dela") + du, grandeur("10000"), "{}", p);
    assert_eq!((blocs_52(&dsn, "022"), blocs_52(&dsn, "055")), (vec![grandeur("20000")], vec![grandeur("10000")]), "{:?}", dsn);
}

#[test]
fn apres_une_demission_tout_cotise() {
    let (page, dsn) = novembre("059", "demission");
    let p = &page["paie"];
    assert_eq!((ligne(p, "indemnite_licenciement_au_dela"), ligne(p, "indemnite_licenciement_au_dela_soumise")), (Montant::ZERO, grandeur("20000")), "{}", p);
    assert_eq!((blocs_52(&dsn, "022"), blocs_52(&dsn, "055")), (vec![grandeur("20000")], vec![]), "{:?}", dsn);
}

/// 200 000 € : la moitie, 100 000 €, ne s'impose pas ; les cotisations n'en exonerent que 96 120 € (2 x 48 060 €).
#[test]
fn au_dela_de_deux_plafonds_annuels_l_indemnite_cotise_sans_s_imposer() {
    let (page, dsn) = fin_du_contrat("deux_plafonds", ("2026-01-01", 2500), json!({"motif_rupture": "020", "indemnite_licenciement": 200000,
        "preavis": {"type": "01", "debut": "2026-11-01", "fin": "2026-11-30"}}));
    let (p, dsn) = (&page["paie"], individu(&dsn, "SVOBODA"));
    let du = ligne(p, "indemnite_licenciement") + ligne(p, "indemnite_licenciement_conventionnelle");
    assert_eq!(du + ligne(p, "indemnite_licenciement_au_dela"), grandeur("96120"), "{}", p);
    assert_eq!(ligne(p, "indemnite_rupture_au_dela_des_plafonds"), grandeur("3880"), "{}", p);
    assert_eq!(ligne(p, "indemnite_licenciement_au_dela_soumise"), grandeur("100000"), "{}", p);
    assert_eq!((blocs_52(&dsn, "022"), blocs_52(&dsn, "055")), (vec![grandeur::<Montant>("200000") - du], vec![grandeur::<Montant>("100000") - du]), "{:?}", dsn);
    // Son net verse part du net imposable (norme, S21.G00.50.004) : la moitie qui ne s'impose pas n'y est pas.
    let net_verse: Vec<Montant> = dsn.iter().filter(|(k, _)| k == "S21.G00.50.004").map(|(_, v)| grandeur(v)).collect();
    assert_eq!(net_verse, vec![total(p, "net_a_payer") - grandeur::<Montant>("100000")], "{}", p);
}

/// 20 000 € convenus : le du ne paie rien, 10 000 € ne cotisent pas, et l'employeur en doit 40 %, 4 000 € (093 sous la base 03,
/// CTP 719).
#[test]
fn une_rupture_conventionnelle_se_partage_et_l_employeur_paie_sa_contribution() {
    let (page, dsn) = rupture_conventionnelle("conventionnelle", ("2026-01-01", 2500), 20000);
    let p = &page["paie"];
    let du = ligne(p, "indemnite_rupture_conventionnelle") + ligne(p, "indemnite_rupture_conventionnelle_supplement");
    assert!(du > Montant::ZERO && du < grandeur("1000"), "{}", p);
    assert_eq!(du + ligne(p, "indemnite_licenciement_au_dela"), grandeur("10000"), "{}", p);
    assert_eq!(ligne(p, "indemnite_licenciement_au_dela_soumise"), grandeur("10000"), "{}", p);
    let contribution = p["lignes"].as_array().unwrap().iter().find(|l| l["id"] == "contribution_de_rupture").unwrap_or_else(|| panic!("la contribution : {}", p));
    assert_eq!(total(contribution, "montant_pat"), grandeur("4000"), "{}", contribution);
    let svoboda = individu(&dsn, "SVOBODA");
    assert_eq!(sous(&svoboda, "S21.G00.81.001", "093", "S21.G00.81.003"), vec!["10000.00"], "{:?}", svoboda);
    assert_eq!(sous(&svoboda, "S21.G00.81.001", "093", "S21.G00.81.004"), vec!["4000.00"], "{:?}", svoboda);
    assert_eq!(sous(&paires(&dsn), "S21.G00.23.001", "719", "S21.G00.23.004"), vec!["10000.00"], "{}", dsn);
}

/// L'exemple du BOSS (Indemnites de rupture, § 1030) : six mois d'anciennete, 2 000 € par mois, 250 € d'indemnite. Aucun
/// licenciement n'en donnerait : la moitie seule est exoneree, 125 € ; l'autre cotise, et l'employeur doit 40 % des 125 €.
#[test]
fn avant_huit_mois_la_moitie_d_une_rupture_conventionnelle_cotise() {
    let (page, dsn) = rupture_conventionnelle("six_mois", ("2026-06-01", 2000), 250);
    let p = &page["paie"];
    assert_eq!((ligne(p, "indemnite_rupture_conventionnelle"), ligne(p, "indemnite_rupture_conventionnelle_soumise")), (grandeur("125"), grandeur("125")), "{}", p);
    let svoboda = individu(&dsn, "SVOBODA");
    assert_eq!(blocs_52(&svoboda, "001"), vec![grandeur("250")], "{:?}", svoboda);
    assert_eq!(sous(&svoboda, "S21.G00.81.001", "093", "S21.G00.81.004"), vec!["50.00"], "{:?}", svoboda);
}
