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
    /// Un motif de non-assujettissement : son code et son libelle, sur la meme ligne de la table.
    pub struct MotifMnata {
        pub code: MotifNonAssujettissement,
        pub libelle: MotsDuTexte,
    }
}

/// Le champ de la fiche Employeur qui dit pourquoi la compagnie ne doit pas la taxe d'apprentissage (un code MNATA).
pub const CHAMP_MOTIF_TAXE_APPRENTISSAGE: crate::fiche::CaseEntreprise = crate::fiche::CaseEntreprise::TaxeApprentissageMotifNonAssujettissement;
/// Le motif MNATA 007, « Associations sans but lucratif ».
pub const MNATA_ASSOCIATIONS: MotifNonAssujettissement = MotifNonAssujettissement::M007;
/// La table MNATA livree : (code, libelle).
pub fn motifs_mnata() -> R<Vec<(MotifNonAssujettissement, String)>> {
    static CACHE: OnceLock<Arc<TableMnata>> = OnceLock::new();
    let t = socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/mnata-base.json"), socle::du_logiciel!("La table MNATA livrée ne se lit pas."), Ok)?;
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

/// La taxe d'apprentissage des salaires de l'annee `an` est-elle hors du bordereau Urssaf ? Oui quand la fiche Employeur
/// dit un motif de non-assujettissement (table MNATA) qui vaut pour cette annee : un motif dit que la taxe n'est pas due.
/// Le 007 (associations) ne vaut plus des l'annee ou une association la doit
/// (`regles::TaxeDApprentissageDesAssociations`), fut-ce pour une partie de ses mois. Le
/// bordereau de chaque mois (`dsn::lignes_bordereau`, `dsn::lignes_regularisees`), le solde d'avril
/// (`dsn::solde_taxe_apprentissage`) et le bloc 44 de decembre (`blocs`) lisent cette meme decision : le fichier des
/// organismes garde ses lignes 992/993, comme ses lignes qui dependent du statut ou de l'effectif.
pub fn taxe_apprentissage_non_due(ent: &ChampsEntreprise, an: Annee) -> R<bool> {
    let depuis = crate::regles::regles()?.taxe_d_apprentissage_des_associations.depuis;
    Ok(motif_de_la_fiche(ent)?.is_some_and(|(code, _)| !(code == MNATA_ASSOCIATIONS && an >= depuis.annee())))
}

/// La taxe d'apprentissage des salaires de la periode d'emploi `mois` est-elle due ? Non quand la fiche dit un
/// motif de non-assujettissement (table MNATA) qui vaut pour ce mois. Le 007 (associations) vaut jusqu'au mois
/// ou une association la doit (`regles::TaxeDApprentissageDesAssociations`). C'est la decision du MOIS,
/// et la seule : le bareme du contrat (`bareme::bareme_taxe_apprentissage` : la ligne du bulletin et la cotisation
/// individuelle 130 du bloc 81) et le bordereau (`dsn::lignes_bordereau`, `dsn::lignes_regularisees` : CTP 992 et 993)
/// la lisent ici, pour que les trois faces disent la meme chose.
pub fn taxe_apprentissage_non_due_au_mois(ent: &ChampsEntreprise, mois: Mois) -> R<bool> {
    let depuis = crate::regles::regles()?.taxe_d_apprentissage_des_associations.depuis;
    Ok(motif_de_la_fiche(ent)?.is_some_and(|(code, _)| !(code == MNATA_ASSOCIATIONS && mois >= depuis)))
}

