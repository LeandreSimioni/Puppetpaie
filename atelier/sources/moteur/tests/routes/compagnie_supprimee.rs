//! SUPPRIMER UNE COMPAGNIE, ET GARDER AU DEBLOCAGE CELLES QU'ON A AJOUTEES EN DEMO
//! (`accueil::suppression`). Les contrats : la question du deblocage ne liste que les fictives ajoutees d'un logiciel
//! debloque ; une compagnie gardee devient reelle (sous `compagnies/`, sans marqueur, son coffre garde, ses mois faits en
//! demo montres non declares) ; une compagnie qu'on ne garde pas est effacee ; une fictive livree ne se supprime pas ; une
//! compagnie reelle ne se supprime que sur le mot de passe du logiciel (code du travail, article L3243-4, `atelier/
//! reference/sources/code-du-travail/articles-20261021.md` : le double des bulletins se conserve cinq ans) -- refusee,
//! rien n'est efface.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use routes::accueil::ajouter_venant;
use routes::accueil::suppression::{self, supprimer};
use compagnie::installation::{liste_de, Venue};
use routes::coffre::Poste;
use serde_json::json;

use crate::outils::{debloquer, dossier_de_test, installation};

/// Le mot de passe du logiciel de ces essais.
fn mot_de_passe() -> socle::secret::Secret {
    socle::secret::Secret::nouveau("mot-de-passe-essai-1")
}

fn inst(test: &str) -> PathBuf {
    installation(&dossier_de_test("compagnie_supprimee", test), "2026.10.22")
}

fn poste(inst: &Path) -> Poste {
    Poste { dossier_cle: inst.join("cle-du-poste"), maintenant: socle::piece::Zone::lue("2026-10-22T10:00:00", socle::piece::format::InstantIso).valeur().unwrap() }
}

fn sans_rien(_: &Path) -> socle::echec::R<()> {
    Ok(())
}

#[test]
fn une_compagnie_reelle_ne_se_supprime_que_sur_le_mot_de_passe_du_logiciel() {
    let i = inst("reelle");
    debloquer(&i);
    let p = poste(&i);
    let b = ajouter_venant(&i, "Compagnie B", Venue::Neuve).unwrap().racine;
    p.coffre(&b).poser_ouverture(&mot_de_passe(), None).unwrap();
    let q = socle::ecriture::en_valeur(&suppression::question(&b).unwrap());
    assert_eq!(q["genre"], json!("reelle"), "{}", q);
    // La demande dit de qui est le mot de passe : la compagnie.
    assert!(q["demande"]["de_qui"].as_str().unwrap().contains("Compagnie B"), "{}", q);
    assert!(q["conservation"].as_str().unwrap().contains("L3243-4"));
    // La sauvegarde ne se propose que si un Drive est lie (son jeton est la).
    assert_eq!(q["sauvegarde"]["liee"], json!(false));
    std::fs::write(b.join("config/google-jeton.bin"), b"jeton-invente").unwrap();
    assert_eq!(socle::ecriture::en_valeur(&suppression::question(&b).unwrap())["sauvegarde"]["liee"], json!(true));

    let appele = Cell::new(false);
    // Sans mot de passe : personne pour le taper ici, refuse ; un mauvais, refuse. Rien n'est efface.
    for m in [None, Some(""), Some("pas-le-bon-1")].map(|m| m.map(socle::secret::Secret::nouveau)) {
        assert!(supprimer(&i, &b, m.as_ref(), &p, &|_| {
            appele.set(true);
            Ok(())
        }).is_err(), "{:?}", m);
        assert!(!appele.get() && b.join("config/entreprise.json").is_file(), "{:?} : rien n'est efface", m);
    }
    // Une compagnie reelle sans mot de passe du logiciel pose : rien ne prouve qui la supprime.
    let c = ajouter_venant(&i, "Compagnie C", Venue::Neuve).unwrap().racine;
    assert!(supprimer(&i, &c, Some(&mot_de_passe()), &p, &sans_rien).is_err() && c.is_dir());

    assert_eq!(supprimer(&i, &b, Some(&mot_de_passe()), &p, &|_| {
            appele.set(true);
            Ok(())
        }).unwrap(), "Compagnie B");
    assert!(appele.get() && !b.exists());
    assert!(liste_de(&i).unwrap().iter().all(|x| x.racine != b), "la tuile a disparu");
    // Une compagnie neuve sous le meme dossier n'en herite rien : son coffre n'a pas de mot de passe.
    let neuve = ajouter_venant(&i, "Compagnie B", Venue::Neuve).unwrap().racine;
    assert_eq!(neuve, b);
    assert!(!p.coffre(&neuve).ouverture_exigee().unwrap());
}
