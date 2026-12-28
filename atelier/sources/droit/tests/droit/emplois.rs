//! Le metier qu'une fiche figee porte : ecrit aujourd'hui ou avant, il se relit.

use droit::emplois::CodeEmploi;

/// LA FICHE FIGEE D'UNE PAIE, ECRITE AUJOURD'HUI, SE RELIT (`droit::fiche::SalarieDuContrat`, sa cle `metier`, un
/// `MetierFige`) : le metier de la carte, ou celui du code declare, revient tel qu'il s'est ecrit ; une fiche ecrite
/// avant qu'il s'ecrive se lit sans lui.
#[test]
fn une_fiche_figee_se_relit() {
    use droit::contexte::IdSalarie;
    use droit::fiche::{FicheSalarie, SalarieDuContrat};
    let fiche = || FicheSalarie { id: IdSalarie::lire("X").unwrap(), champs: crate::outils::typee::lu(r#"{"code_emploi_ft": "COM010", "statut": "artiste"}"#) };
    let de_la_carte = SalarieDuContrat::de_la_carte(fiche(), Some(CodeEmploi::lire("DRA010").unwrap().du_catalogue_ou_de_la_nomenclature().unwrap()));
    for ecrite in [de_la_carte, SalarieDuContrat::sans_carte(fiche())] {
        let figee = ecrite.fige().unwrap();
        let texte = socle::ecriture::json_en_ligne(&figee);
        let relue: SalarieDuContrat = socle::forme::lire_texte(&texte, "la fiche figée").unwrap();
        assert!(relue.porte_son_metier() && relue.lit_comme(&figee), "{}", texte);
        assert_eq!(relue.metier_de_la_paie().unwrap(), figee.metier_de_la_paie().unwrap());
        assert_eq!(relue.metier_de_la_carte(), figee.metier_de_la_carte());
        assert_eq!(socle::ecriture::json_en_ligne(&relue), texte);
    }
    let avant: SalarieDuContrat = socle::forme::lire_texte(r#"{"cle": "X", "champs": {"code_emploi_ft": "COM010"}}"#, "la fiche figée d'avant").unwrap();
    assert!(!avant.porte_son_metier());
    // La liste de l'annexe 8, qu'une version d'avant ecrivait par un jour.
    for (code, mot, jour) in [("TAP010", r#""3241":"sort""#, r#""3241":{"jusqu_au":"2026-12-06"}"#), ("CAT-ECO-REGISSEUR", r#""3252":"entre""#, r#""3252":{"depuis":"2026-12-07"}"#)] {
        let de_la_carte = SalarieDuContrat::de_la_carte(fiche(), Some(CodeEmploi::lire(code).unwrap().du_catalogue_ou_de_la_nomenclature().unwrap()));
        let texte = socle::ecriture::json_en_ligne(&de_la_carte.fige().unwrap());
        let ancienne = texte.replace(mot, jour);
        assert_ne!(ancienne, texte);
        let relue: SalarieDuContrat = socle::forme::lire_texte(&ancienne, "la fiche figée d'avant").unwrap();
        assert_eq!(socle::ecriture::json_en_ligne(&relue), texte);
    }
}
