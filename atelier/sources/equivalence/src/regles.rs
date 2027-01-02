//! TOUTES LES REGLES, EN UN SEUL RUST : leurs types, puis chacune dans son module. Il ne s'ecrit pas a la main.

use crate::formule::{Formule, Pas, Validite};
use crate::mots::{Mots, Sorte};
use crate::suite::Regle;
use std::collections::BTreeSet;
use std::path::Path;

impl Mots {
    /// Chaque regle, son nom puis son francais type.
    pub fn regles_en_rust(&self, regles: &[(String, String)]) -> Result<String, String> {
        let (mut noms, mut modules, mut dehors, mut lues) = (BTreeSet::new(), String::new(), String::new(), Vec::new());
        for (nom, texte) in regles {
            let ici = |e: String| format!("{} : {}", nom, e);
            let regle = self.du_francais(texte).map_err(ici)?;
            let rust = self.en_rust(&regle).map_err(ici)?;
            if self.du_rust(&rust).map_err(ici)? != regle {
                return Err(ici("son Rust ne redonne pas son français typé".to_string()));
            }
            regle.iter().for_each(|f| noms_de(f, &mut noms));
            modules += &format!("\npub mod {} {{\n{}}}\n", nom, rust.lines().map(|l| if l.is_empty() { "\n".to_string() } else { format!("    {}\n", l) }).collect::<String>());
            if let Some(f) = regle.first().filter(|f| self.du_type(&f.rend).is_ok_and(|m| m.sorte == Sorte::Choix)) {
                dehors += &format!("pub use {}::{};\n", nom, crate::mots::variable_de(&f.rend));
            }
            let seule = regle.len() == 1;
            lues.extend(regle.into_iter().next().map(|f| Regle { module: nom, f, seule }));
        }
        let mut types = String::new();
        for nom in noms {
            let m = self.du_type(&nom)?;
            types += &match m.sorte {
                _ if m.du_logiciel || nom == crate::rust::CHACUN || nom == crate::rust::LUI_MEME => continue,
                Sorte::Montant => format!("socle::somme_d_une_formule!({} = {:?});\n", nom, m.francais),
                Sorte::Jour => format!("socle::jour_d_une_formule!({});\n", nom),
                Sorte::Annee => format!("socle::annee_d_une_formule!({});\n", nom),
                Sorte::Condition => format!("socle::fait_d_une_formule!({});\n", nom),
                Sorte::Famille => format!("/// {}\npub struct {};\n", m.francais, nom),
                Sorte::Quantite | Sorte::Choix | Sorte::Valeur => continue,
            };
        }
        Ok(format!("pub use socle::grandeurs::formule::*;\n{}\n{}{}{}", dehors, types, self.suite(&lues)?, modules))
    }

    /// Celles de ce dossier : un fichier `.txt` par regle.
    pub fn du_dossier(&self, dossier: &Path) -> Result<String, String> {
        let dit = |e: std::io::Error| format!("{} : {}", dossier.display(), e);
        let mut regles = Vec::new();
        for f in std::fs::read_dir(dossier).map_err(dit)? {
            let chemin = f.map_err(dit)?.path();
            if let (Some("txt"), Some(nom)) = (chemin.extension().and_then(|e| e.to_str()), chemin.file_stem().and_then(|n| n.to_str())) {
                regles.push((nom.replace('-', "_"), std::fs::read_to_string(&chemin).map_err(dit)?));
            }
        }
        regles.sort();
        self.regles_en_rust(&regles)
    }
}

/// Les types que cette formule nomme.
fn noms_de(f: &Formule, noms: &mut BTreeSet<String>) {
    noms.insert(f.rend.clone());
    noms.extend(f.recoit.iter().chain(f.vise.iter().flatten()).chain(f.est.iter().flat_map(|(s, d, _)| [s, d])).chain(f.qui.iter().map(|(q, _)| q)).cloned());
    match &f.validite {
        Validite::Jours { jour: Some(n), .. } | Validite::Annee(n, _) => drop(noms.insert(n.clone())),
        Validite::Jours { jour: None, .. } | Validite::Signee(_) => {}
    }
    for p in &f.pas {
        if let Pas::Soit(n, _) = p {
            noms.insert(n.clone());
        }
    }
}
