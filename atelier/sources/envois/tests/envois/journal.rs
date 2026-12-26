//! Le journal des envois n'a que des ajouts (ce qui est parti se lit, regle 4), et l'empreinte d'un fichier y reste
//! comparable a celles deja ecrites : c'est elle qui dit qu'un fichier est deja parti.

use documents::fiche_questionnaire::CodeDeDemande;
use documents::Acte;
use droit::fiche::Courriel;
use envois::journal::{self, DetailDsn, Envoi, Ligne, Revenu, RetourFiche};
use socle::mode::Mode;

use crate::outils::{dossier_de_test, le_mois};

fn envoi<D, R>(mode: Mode, detail: D) -> Envoi<D, R> {
    let mut e = Envoi::nouveau(mode, "test", true, "", "", detail);
    e.mois = Some(le_mois("2026-09"));
    e.flux = Some(envois::retours::IdDeFlux::lire("F1").unwrap());
    e
}

/// L'instant que le test ecrit (`AAAA-MM-JJTHH:MM:SS`, heure de Paris), lu par sa zone.
fn instant(ecrit: &str) -> socle::paris::Moment {
    socle::piece::Zone::lue(ecrit, socle::piece::format::InstantIso).valeur().unwrap()
}

/// La ligne datee de l'instant que le test ecrit.
fn a(ecrit: &str) -> journal::Datation {
    journal::Datation::Lue { quand: instant(ecrit).into(), origine: "le test".into() }
}

fn dsn(mode: Mode) -> Ligne {
    Ligne::Dsn(envoi(mode, DetailDsn::nouveau(false)))
}

fn fiche(code: &str) -> Ligne {
    Ligne::FicheDemande(envoi(Mode::Reel, journal::DetailFiche { code: CodeDeDemande::lire(code).unwrap(), adresse: Courriel::lire("a@b.invalid").unwrap(), prenom: Some("A".into()), message: None, expediteur: None, questions: None }))
}

#[test]
fn noter_ajoute_a_la_fin_et_lire_filtre() {
    let d = dossier_de_test("journal", "ajouts");
    let l1 = journal::noter(&d, dsn(Mode::Reel), None, a("2026-10-03T10:00:00")).unwrap();
    assert_eq!((l1.quand().iso(), l1.nombre_de_retours()), ("2026-10-03T10:00:00".to_string(), 0));
    let avant = std::fs::read(journal::chemin(&d)).unwrap();
    journal::noter(&d, Ligne::Dpae(envoi(Mode::Test, journal::DetailDpae::nouveau(false, false))), None, a("2026-10-03T11:00:00")).unwrap();
    assert!(std::fs::read(journal::chemin(&d)).unwrap().starts_with(&avant), "ce qui etait ecrit au journal a ete reecrit");
    assert_eq!(journal::lire(&d, None, None, None).unwrap().len(), 2);
    assert_eq!(journal::lire(&d, Some(Acte::Dpae), None, None).unwrap().len(), 1);
    assert_eq!(journal::lire(&d, None, None, Some(Mode::Reel)).unwrap().len(), 1);
    assert_eq!(journal::lire(&d, None, Some(le_mois("2026-08")), None).unwrap().len(), 0);

    // DEUX POSTES (regle 9 b) : chacun ajoute au meme journal ce qu'il a fait, et range le meme retour ; leurs journaux mis
    // bout a bout disent tout, sans rien compter deux fois.
    journal::noter(&d, fiche("FIC-AAAAAA"), None, a("2026-10-03T12:00:00")).unwrap();
    let e = dossier_de_test("journal", "second-poste");
    std::fs::create_dir_all(e.join("journal")).unwrap();
    std::fs::copy(journal::chemin(&d), journal::chemin(&e)).unwrap();
    let retour = RetourFiche { code: CodeDeDemande::lire("FIC-AAAAAA").unwrap(), abandon: true, salarie: None, illisible: None, erreurs: None, quand: instant("2026-10-04T08:00:00"), qui: "t".into(), de: None, message: None, reponse: "".into() };
    for (poste, quoi) in [(&d, fiche("FIC-BBBBBB")), (&e, dsn(Mode::Test))] {
        journal::noter(poste, quoi, None, a("2026-10-04T09:00:00")).unwrap();
        journal::rattacher(poste, |l| l.acte() == Acte::FicheDemande, Revenu::Fiche(retour.clone())).unwrap();
    }
    let mut reunis = std::fs::read(journal::chemin(&d)).unwrap();
    reunis.extend(std::fs::read(journal::chemin(&e)).unwrap());
    std::fs::write(journal::chemin(&e), reunis).unwrap();
    let lignes = journal::lire(&e, None, None, None).unwrap();
    let quoi: Vec<Acte> = lignes.iter().map(Ligne::acte).collect();
    assert_eq!(quoi, [Acte::Dsn, Acte::Dpae, Acte::FicheDemande, Acte::FicheDemande, Acte::Dsn]);
    assert_eq!(lignes[2].fiche().unwrap().retours, [retour.clone()]);
    assert_eq!(lignes[3].fiche().unwrap().retours, [retour]);

    // UNE LIGNE QUI NE SE LIT PAS STRICTEMENT se met de cote, seule, et se dit ; les autres se lisent, le fichier la garde.
    let f = dossier_de_test("journal", "abime");
    std::fs::create_dir_all(f.join("journal")).unwrap();
    let mut texte = std::fs::read_to_string(journal::chemin(&d)).unwrap();
    texte.push_str(&texte.lines().next().unwrap().replace("\"flux\":", "\"fluxx\":"));
    texte.push('\n');
    std::fs::write(journal::chemin(&f), texte).unwrap();
    let lu = journal::lu(&f).unwrap();
    assert_eq!(lu.lignes, journal::lu(&d).unwrap().lignes);
    assert!(lu.abime_dit().is_some_and(|p| p.starts_with("La ligne 6 du journal des envois ne se lit pas")), "{:?}", lu.abime_dit());
    journal::noter(&f, dsn(Mode::Reel), None, a("2026-10-05T10:00:00")).unwrap();
    assert_eq!(journal::lu(&f).unwrap().lignes.len(), lu.lignes.len() + 1);
    assert!(std::fs::read_to_string(journal::chemin(&f)).unwrap().contains("\"fluxx\":"));
}

#[test]
fn l_empreinte_reste_comparable_a_celles_du_journal() {
    // Les 16 premiers chiffres hexadecimaux du SHA-256, comme celles deja ecrites au journal.
    assert_eq!(socle::fichiers::Empreinte::des_octets(b"abc").courte().texte(), "ba7816bf8f01cfea");
    let d = dossier_de_test("journal", "empreinte");
    let f = d.join("DSN.dsn");
    std::fs::write(&f, b"abc").unwrap();
    let l = journal::noter(&d, dsn(Mode::Reel), Some(&f), a("2026-10-03T10:00:00")).unwrap();
    assert_eq!((l.fichier().map(|f| f.texte()), l.empreinte().map(|e| e.texte())), (Some("DSN.dsn"), Some("ba7816bf8f01cfea")));
    let l = journal::noter(&d, dsn(Mode::Reel), Some(&d.join("absent.dsn")), a("2026-10-03T10:00:00")).unwrap();
    assert_eq!((l.fichier().map(|f| f.texte()), l.empreinte()), (Some("absent.dsn"), None));
}
