//! Les aides des tests des declarations : les jours et les mois qu'un test ecrit, et les anomalies d'une fiche tapee,
//! lue par sa porte (`droit::fiche::FicheSaisie::lire_cases`).

/// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
pub fn le_jour(ecrit: &str) -> socle::date::Jour {
    socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
}

/// Le mois que le test ecrit (`AAAA-MM`), lu par sa forme.
pub fn le_mois(ecrit: &str) -> socle::mois::Mois {
    socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le mois du test").unwrap()
}

/// LES ANOMALIES DE LA FICHE `nom` TAPEE de ces cases-la (des textes), lue par sa porte (`lire_cases`) : les fautes de
/// ses cases (`champs::des_fautes`), puis ce que la table en dit (`champs::verifier_fiche`).
pub fn anomalies(nom: droit::fiche::NomDeFiche, cases: &[(&str, &str)]) -> Vec<declarations::champs::Anomalie> {
    use declarations::champs::{des_fautes, verifier_fiche};
    use droit::cases_des_fiches::FicheAJuger;
    use droit::fiche::FicheSaisie;
    let fiche: std::collections::BTreeMap<&str, &str> = cases.iter().copied().collect();
    let o = socle::forme::Objet::du_texte(&socle::ecriture::json_en_ligne(&fiche), "illisible", "pas un objet").unwrap_or_else(|e| panic!("{}", e.phrase));
    let echec = |e: socle::echec::Echec| -> ! { panic!("{}", e.phrase) };
    let (fautes, autres) = match nom {
        droit::fiche::NomDeFiche::Entreprise => {
            let (f, fautes) = droit::fiche::ChampsEntreprise::lire_cases(&o).unwrap_or_else(|e| echec(e));
            (fautes, verifier_fiche(FicheAJuger::Entreprise(&f)))
        }
        droit::fiche::NomDeFiche::Salarie => {
            let (f, fautes) = droit::fiche::ChampsSalarie::lire_cases(&o).unwrap_or_else(|e| echec(e));
            (fautes, verifier_fiche(FicheAJuger::Salarie(&f)))
        }
        droit::fiche::NomDeFiche::Spectacle => {
            let (f, fautes) = droit::fiche::ChampsSpectacle::lire_cases(&o).unwrap_or_else(|e| echec(e));
            (fautes, verifier_fiche(FicheAJuger::Spectacle(&f)))
        }
    };
    let mut out = des_fautes(nom, &fautes).unwrap_or_else(|e| echec(e));
    out.extend(autres.unwrap_or_else(|e| echec(e)));
    out
}
