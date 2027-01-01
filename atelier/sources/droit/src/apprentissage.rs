//! La taxe d'apprentissage : la fiche Employeur dit-elle un motif de non-assujettissement (table MNATA), et vaut-il pour
//! la periode payee ? Le bareme du contrat, le bordereau et le bloc 44 de la DSN lisent cette meme decision.

use std::sync::{Arc, OnceLock};

use socle::echec::R;
use socle::mois::{Annee, Mois};

use crate::fiche::{ChampsEntreprise, Lue, MotifNonAssujettissement};
use crate::source::{regle, regles};
use socle::valeur_de_texte::MotsDuTexte;

regles! {
    /// `donnees/mnata-base.json` : la table MNATA de la DSN (S21.G00.44.004), relevee dans les nomenclatures de
    /// net-entreprises.
    pub struct TableMnata {
        pub motifs: Vec<MotifMnata>,
    }
}

crate::natures::codes_fermes! {
    /// LE CODE D'UNE TAXE OU D'UNE CONTRIBUTION DU BLOC 44, assujettissement ou non (S21.G00.44.001), la liste entiere
    /// de la norme (cahier technique DSN 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.44.txt` ; relevee dans
    /// `formats-dsn-*-base.json`). Ceux que la DSN de decembre declare : `declarations::assujettissement`.
    CodeTaxe, "Code de taxe ou de contribution", "S21.G00.44.001" {
        TaxeApprentissage = "001",
        NonTaxeApprentissage = "002",
        ContributionSupplementaireApprentissage = "003",
        NonContributionSupplementaireApprentissage = "004",
        Peec = "005",
        NonPeec = "006",
        FormationProfessionnelle = "007",
        NonFormationProfessionnelle = "008",
        TaxeSurLesSalaires = "009",
        NonTaxeSurLesSalaires = "010",
        CpfCdd = "013",
        NonCpfCdd = "014",
        TaxeSurLesSalairesAuPremierTaux = "015",
        TaxeSurLesSalairesAuDeuxiemeTaux = "016",
    }
}

regle! {
    pub struct MotifMnata {
        pub code: MotifNonAssujettissement,
        pub libelle: MotsDuTexte,
    }
}

/// Le champ de la fiche Employeur qui dit pourquoi la compagnie ne doit pas la taxe d'apprentissage (un code MNATA).
pub const CHAMP_MOTIF_TAXE_APPRENTISSAGE: crate::fiche::CaseEntreprise = crate::fiche::CaseEntreprise::TaxeApprentissageMotifNonAssujettissement;
/// La table MNATA livree : (code, libelle).
pub fn motifs_mnata() -> R<Vec<(MotifNonAssujettissement, String)>> {
    static CACHE: OnceLock<Arc<TableMnata>> = OnceLock::new();
    let t = socle::forme::livree(&CACHE, crate::donnee!("mnata-base.json"), socle::du_logiciel!("La table MNATA livrée ne se lit pas."), Ok)?;
    Ok(t.motifs.iter().map(|m| (m.code, m.libelle.as_str().to_string())).collect())
}

/// Ou la fiche Employeur dit le motif de non-assujettissement a la taxe d'apprentissage.
pub fn champ_du_motif() -> String {
    format!(concat!(crate::page!(Employeur), ", « Pas soumise à la taxe d'apprentissage : pourquoi » (`{}`)"), crate::fiche::NomDeCase::from(CHAMP_MOTIF_TAXE_APPRENTISSAGE))
}

/// Le motif MNATA que dit la fiche Employeur, avec son libelle, lu dans la table livree : `None` quand la fiche n'en dit
/// pas ; refus quand il n'est pas dans la table (la DSN n'admet que ses valeurs, CRE-11 de 44.004).
pub fn motif_de_la_fiche(ent: &ChampsEntreprise) -> R<Option<(MotifNonAssujettissement, String)>> {
    let Some(&motif) = ent.taxe_apprentissage_motif_non_assujettissement.dite() else {
        return Ok(None);
    };
    let motifs = motifs_mnata()?;
    match motifs.iter().find(|(c, _)| *c == motif) {
        Some(m) => Ok(Some(m.clone())),
        None => Err(socle::refus!(
            "Le motif de non-assujettissement à la taxe d'apprentissage de la fiche (« {} ») n'est pas dans la table MNATA \
de la DSN (S21.G00.44.004 : {}). {}. Rien n'est écrit.",
            motif,
            motifs.iter().map(|(c, l)| format!("{} {}", c, l)).collect::<Vec<_>>().join(" ; "),
            champ_du_motif()
        )),
    }
}

/// La compagnie a cesse son activite cette annee-la.
pub fn activite_cessee_en(ent: &crate::fiche::ChampsEntreprise, an: Annee) -> bool {
    ent.fin_d_activite.dite().is_some_and(|j| j.annee() == an)
}

pub fn taxe_apprentissage_non_due(ent: &ChampsEntreprise, an: Annee) -> R<bool> {
    let regles = crate::regles::regles()?;
    let asso = &regles.taxe_d_apprentissage_des_associations;
    Ok(motif_de_la_fiche(ent)?.is_some_and(|(code, _)| !(asso.motifs.contains(&code) && an >= asso.depuis.annee())))
}

pub fn taxe_apprentissage_non_due_au_mois(ent: &ChampsEntreprise, mois: Mois) -> R<bool> {
    let regles = crate::regles::regles()?;
    let asso = &regles.taxe_d_apprentissage_des_associations;
    Ok(motif_de_la_fiche(ent)?.is_some_and(|(code, _)| !(asso.motifs.contains(&code) && mois >= asso.depuis)))
}

