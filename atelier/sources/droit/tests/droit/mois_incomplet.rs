//! LE SALAIRE D'UN MOIS INCOMPLET (`droit::periodes::part_du_mois`).

use droit::conges::{feries_non_payes, JoursTravailles};
use droit::fiche::Statut;
use droit::periodes::{part_du_mois, regle_du_mois_incomplet, Horaire, RegleDuMoisIncomplet};
use crate::outils::{le_jour as j, le_mois};
use socle::date::Periode;
use socle::grandeurs::{Jours, NombreDeMois};

/// La grandeur qu'un exemple ecrit.
fn lue<G: socle::grandeurs::Grandeur>(t: &str) -> G {
    socle::grandeurs::lu::en_texte(t).unwrap()
}

/// `a` sur `b` : la part d'un mois.
fn sur(a: u32, b: u32) -> NombreDeMois {
    socle::valeur_de_texte::FractionDeTexte::ecrite(&format!("{}/{}", a, b)).unwrap().de(NombreDeMois::du_mois(le_mois("2026-01")))
}

/// Du `d` au `f`, que le test ecrit (`AAAA-MM-JJ`).
fn du_au(d: &str, f: &str) -> Periode {
    Periode::du_au(j(d), j(f)).unwrap()
}

/// `n` jours (un compte).
fn n(x: usize) -> Jours {
    Jours::du_compte(socle::compte::Compte::de(0..x))
}

/// Les jours travailles qu'une fiche ecrit `v`, lus par leur forme comme la fiche les lit.
fn jours_ecrits(texte: &str) -> socle::echec::R<JoursTravailles> {
    socle::forme::lire_texte::<Option<Vec<socle::date::JourDeLaSemaine>>>(texte, "Les jours travaillés ne se lisent pas.")
        .and_then(|c| JoursTravailles::de_la_case(&c, "le salarié"))
}

/// Un horaire du lundi au vendredi, chaque ferie paye, tel qu'une fiche l'ecrit.
fn du_lundi_au_vendredi() -> JoursTravailles {
    jours_ecrits(r#"["lundi", "mardi", "mercredi", "jeudi", "vendredi"]"#).unwrap()
}

fn horaire_du_lundi_au_vendredi() -> Horaire {
    Horaire { jours: du_lundi_au_vendredi(), feries_non_payes: Vec::new() }
}

/// Cass. soc., 20/01/1999, n° 96-45.042 (`atelier/reference/sources/mois-incomplet/
/// legifrance-cass-soc-19990120-96-45042-20261030.md`) : une sortie au 25 fevrier ne se paie pas « le 25/30e » ; le salaire
/// du mois est « la remuneration horaire » (le salaire mensuel sur les heures du mois dans l'entreprise) « par le nombre
/// d'heures de travail reellement effectuees ». Les heures se comptent aux jours ouvres, feries compris (fiche DSN 2693,
/// exemple 4 : janvier 2024, 23 jours, le 1er janvier compris).
#[test]
fn un_mois_incomplet_se_paie_a_l_horaire_reel() {
    let (h, lv) = (RegleDuMoisIncomplet::HoraireReel, horaire_du_lundi_au_vendredi());
    // L'entree au lundi 12/01/2026 : 15 jours ouvres sur les 22 de janvier (le jeudi 1er, ferie, en est un).
    let entree = part_du_mois(&du_au("2026-01-12", "2026-01-31"), le_mois("2026-01"), h, &lv).unwrap();
    assert_eq!((entree.jours, entree.jours_du_mois), (n(15), n(22)));
    assert_eq!(entree.fraction, sur(15, 22));
    assert_eq!(entree.sur_le_bulletin(lue("7")).as_deref(), Some("105 h sur les 154 h du mois"));
    // La sortie au mercredi 25/02/2026 : 18 jours ouvres sur 20, et non 25 jours sur 28.
    let sortie = part_du_mois(&du_au("2026-02-01", "2026-02-25"), le_mois("2026-02"), h, &lv).unwrap();
    assert_eq!((sortie.jours, sortie.jours_du_mois), (n(18), n(20)));
    // Janvier 2024 entier : 23 jours ouvres, et tout le salaire.
    let entier = part_du_mois(&du_au("2024-01-01", "2024-01-31"), le_mois("2024-01"), h, &lv).unwrap();
    assert_eq!((entier.jours_du_mois, entier.fraction), (n(23), NombreDeMois::du_mois(le_mois("2024-01"))));
    assert_eq!(regle_du_mois_incomplet(Some(&droit::fiche::IDCC_3090), Statut::Artiste, true), h);
    assert_eq!(regle_du_mois_incomplet(Some(&droit::clauses::IDCC_CCNEAC), Statut::Technicien, true), h);
    assert_eq!(regle_du_mois_incomplet(Some(&droit::clauses::IDCC_CCNEAC), Statut::Artiste, false), h);
}

/// Le meme arret : « l'horaire de travail dans l'entreprise » est celui du salarie, ses jours travailles (sa fiche). Un
/// administrateur du mardi au samedi entre le jeudi 15/10/2026 travaille 13 des 23 jours de son horaire en octobre (du
/// lundi au vendredi, ce serait 12 sur 22) ; 35 h sur cinq jours font 7 h par jour.
#[test]
fn les_heures_du_mois_se_comptent_sur_les_jours_travailles_de_la_fiche() {
    let jours = jours_ecrits(r#"["mardi", "mercredi", "jeudi", "vendredi", "samedi"]"#)
        .unwrap();
    assert_eq!(jours.en_mots(), "du mardi au samedi");
    let horaire = Horaire { jours: jours.clone(), feries_non_payes: Vec::new() };
    let p = part_du_mois(&du_au("2026-10-15", "2026-10-31"), le_mois("2026-10"), RegleDuMoisIncomplet::HoraireReel, &horaire)
        .unwrap();
    assert_eq!((p.jours, p.jours_du_mois), (n(13), n(23)));
    assert_eq!(p.sur_le_bulletin(droit::conges::heures_par_jour(lue("151.67"), &jours).unwrap()).as_deref(), Some("91 h sur les 161 h du mois"));
    assert!(jours_ecrits("[]").is_err());
    assert!(jours_ecrits("null").is_err());
}

/// L3133-3 (`atelier/reference/sources/code-du-travail/articles-20261029.md`, l. 113) : le chomage d'un ferie n'entraine
/// aucune perte de salaire pour qui totalise trois mois d'anciennete ; pour les autres, le ferie chome n'est pas du.
/// L3133-5 (l. 123) : le 1er mai, jamais. Entree au 12/01/2026 dans une compagnie qui chome les onze feries : le lundi de
/// Paques 06/04 tombe avant les trois mois, avril se paie 21 jours sur 22 ; entree au 15/02 : en mai, le 1er est paye, le
/// 8 ne l'est pas, l'Ascension (14/05) tombe le jour des trois mois.
#[test]
fn un_ferie_chome_ne_se_paie_qu_apres_trois_mois_d_anciennete() {
    let tous = droit::fiche::JoursFeriesChomes::Tous;
    let lv = du_lundi_au_vendredi();
    let avril = feries_non_payes(&du_au("2026-04-01", "2026-04-30"), Some(tous), &lv, &j("2026-01-12")).unwrap();
    assert_eq!(avril.iter().map(|(d, _)| d.iso()).collect::<Vec<_>>(), ["2026-04-06"]);
    let horaire = Horaire { jours: lv.clone(), feries_non_payes: avril };
    let p = part_du_mois(&du_au("2026-04-01", "2026-04-30"), le_mois("2026-04"), RegleDuMoisIncomplet::HoraireReel, &horaire)
        .unwrap();
    assert_eq!((p.jours, p.jours_du_mois), (n(21), n(22)));
    let mai = feries_non_payes(&du_au("2026-05-01", "2026-05-31"), Some(tous), &lv, &j("2026-02-15")).unwrap();
    assert_eq!(mai.iter().map(|(d, _)| d.iso()).collect::<Vec<_>>(), ["2026-05-08"]);
    // Trois mois d'anciennete : rien. Un ferie que la compagnie travaille est un jour de travail.
    assert!(feries_non_payes(&du_au("2026-04-01", "2026-04-30"), Some(tous), &lv, &j("2025-12-01")).unwrap().is_empty());
    assert!(feries_non_payes(&du_au("2026-04-01", "2026-05-31"), Some(droit::fiche::JoursFeriesChomes::PremierMaiSeulement), &lv, &j("2026-03-02")).unwrap().is_empty());
}

/// CCN 1285, art. X.3 (`atelier/reference/sources/kali-1285-x3-remuneration-artistes-20260929.md`, l. 20) : le premier
/// ou le dernier mois incomplet d'un artiste se paie 1/21 du salaire mensuel par jour ouvre du contrat ; la convention qui
/// a sa regle l'emporte sur l'horaire reel.
#[test]
fn le_premier_mois_d_un_artiste_de_la_1285_se_paie_au_vingt_et_unieme() {
    let r = regle_du_mois_incomplet(Some(&droit::clauses::IDCC_CCNEAC), Statut::Artiste, true);
    assert_eq!(r, RegleDuMoisIncomplet::Ccneac1285Artiste);
    let p = part_du_mois(&du_au("2026-01-12", "2026-01-31"), le_mois("2026-01"), r, &horaire_du_lundi_au_vendredi()).unwrap();
    assert_eq!((p.jours, p.jours_du_mois), (n(15), n(21)));
    assert_eq!(p.fraction, sur(15, 21));
}
