//! CE QU'EST LA BASE D'UNE LIGNE DE COTISATION, telle qu'on la dit a qui la lit au bulletin : de quoi elle part, ce qui la
//! limite et ce qui la majore, comme le calcul la fait (`calcul`, 7.4 et 7.6) ; et le texte qui fonde une ligne que
//! le calcul compose hors des rubriques du bareme (un allegement, la CSG de l'activite partielle).

use droit::assiette::Assiette;
use droit::fiche::Statut;
use droit::forme_bareme::{Pile, Rubrique, CSG_CRDS_ND_REMPLACEMENT, CSG_DED_REMPLACEMENT};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant};
use socle::texte::virgule;

use crate::calcul::{assiette_de_la_ligne, statut_de, Paie, ALLEGEMENTS};

/// LE TEXTE QUI FONDE LA LIGNE `id` de la paie `p`, calculee sur la pile `pile`, que le calcul compose hors des rubriques
/// du bareme (`calcul::ALLEGEMENTS`, `calcul::remplacement`) : celui de la regle qu'il a appliquee. Aucun : la ligne
/// n'en est pas une, ou sa regle ne cite rien.
pub fn ce_qui_fonde_la_ligne(pile: &Pile, p: &Paie, id: &droit::forme_bareme::IdDeCotisation) -> R<Option<droit::source::Fondement>> {
    let [reduction_generale, reduction, deduction, apprenti] = &ALLEGEMENTS;
    if [&CSG_DED_REMPLACEMENT, &CSG_CRDS_ND_REMPLACEMENT].contains(&id) {
        return Ok(Some(p.engagement.retenues_du_remplacement()?.source));
    }
    if id == reduction_generale {
        let caisse = match p.bases.get(&Assiette::BrutCs) {
            Some(b) => b.en_euros(Assiette::BrutCs)? > Montant::ZERO,
            None => false,
        };
        return Ok(pile.reduction_generale.textes(pile.fnal, caisse));
    }
    let heures = droit::grammaire::calculs()?.mesures.heures_en_plus.clone();
    if id == reduction {
        return Ok(Some(heures.reduction_salariale.source.clone()));
    }
    if id == deduction {
        return Ok(Some(heures.textes_de_la_deduction()));
    }
    if *id == droit::forme_bareme::CSG_DES_HEURES_EXONEREES {
        return Ok(Some(heures.csg_des_heures_exonerees.source.clone()));
    }
    if id == apprenti {
        return Ok(Some(droit::contrat_d_apprentissage::texte_de_l_exoneration(p.engagement.contrat().debut())?));
    }
    Ok(None)
}

/// LA PHRASE DE LA BASE de la rubrique `r` dans la paie `p`, calculee sur la pile `pile`. Aucune : la base est le montant
/// brut du bulletin, ou aucune cotisation ne la montre.
pub fn ce_qu_est_la_base(pile: &Pile, p: &Paie, r: &Rubrique) -> R<Option<String>> {
    let dfs = p.deduction_forfaitaire.as_ref();
    let a_la_base = |a: Assiette| p.bases.contains_key(&a);
    let assiette = assiette_de_la_ligne(r, dfs, a_la_base)?;
    // Les tranches de l'annee gardent leur nom sous la deduction (`Assiette::abattue`).
    let abattue = dfs.is_some_and(|d| d.rubriques.contains(&r.id)) && r.base.and_then(Assiette::abattue).is_some_and(a_la_base);
    let frais = dfs.is_some_and(|d| d.frais_reintegres.is_some());
    let remuneration = |avec_les_frais: bool| {
        let mut dite = "Le brut".to_string();
        if avec_les_frais {
            dite.push_str(" et les remboursements de frais");
        }
        if !p.prevoyance_reintegree.est_nul() {
            dite.push_str(", plus la prévoyance payée par l'employeur au-delà de la limite exonérée");
        }
        if abattue {
            dite.push_str(", après la déduction forfaitaire spécifique");
        }
        dite
    };
    let le_brut = remuneration(abattue && frais);
    let majore = |dite: String, c: Coefficient| match c == Coefficient::UN {
        true => dite,
        false => format!("{}, majoré de {} % pour les congés payés par la caisse", dite, virgule((c - Coefficient::UN).en_taux())),
    };
    let artiste = statut_de(&p.salarie)? == Statut::Artiste;
    // Une paie qui se regularise compte son plafond sur l'annee civile ; la forme non abattue d'une paie sous deduction ne
    // se regularise pas.
    let sur_l_annee = match droit::plafond::se_regularise(artiste)? && (dfs.is_none() || abattue) {
        true => " compté sur l'année",
        false => "",
    };
    let sous_le_plafond = |de_l_annee: &str| format!("{}, dans la limite du plafond de la Sécurité sociale{}", le_brut, de_l_annee);
    let jusqu_a = |dite: &str, n: Coefficient, de_l_annee: &str| format!("{}, dans la limite de {} plafonds de la Sécurité sociale{}", dite, virgule(n), de_l_annee);
    let entre = |n: Coefficient, de_l_annee: &str| format!("{}, pour sa part entre un et {} plafonds de la Sécurité sociale{}", le_brut, virgule(n), de_l_annee);
    let t = droit::grammaire::calculs()?;
    let (de_115, de_110) = (pile.majoration_des_contributions()?, pile.majoration_de_l_apprentissage()?);
    const DE_L_ANNEE: &str = " compté sur l'année";
    let dite = match assiette {
        Assiette::Brut | Assiette::BrutDfs => le_brut,
        Assiette::BrutX115 | Assiette::BrutX115Dfs => majore(le_brut, de_115),
        Assiette::BrutX110 | Assiette::BrutX110Dfs => majore(le_brut, de_110),
        Assiette::BrutPlafonne | Assiette::BrutPlafonneDfs | Assiette::T1Mensuelle => sous_le_plafond(sur_l_annee),
        Assiette::BrutX115Plafonne | Assiette::BrutX115PlafonneDfs | Assiette::T1MensuelleX115 => majore(sous_le_plafond(sur_l_annee), de_115),
        Assiette::T1Journaliere => sous_le_plafond(""),
        Assiette::T1Annuelle => sous_le_plafond(DE_L_ANNEE),
        Assiette::T2Journaliere => entre(t.tranche_2.plafonds(), ""),
        Assiette::T2Mensuelle => entre(t.tranche_2.plafonds(), sur_l_annee),
        Assiette::T2Annuelle => entre(t.tranche_2.plafonds(), DE_L_ANNEE),
        Assiette::T2PrevoyanceJournaliere => entre(t.tranche_2_de_la_prevoyance.plafonds(), ""),
        Assiette::T2Conventionnelle => entre(t.tranche_2_de_la_prevoyance.plafonds(), sur_l_annee),
        Assiette::Cet => jusqu_a(&le_brut, t.contribution_d_equilibre_technique.plafonds(), ""),
        Assiette::CetMensuelle | Assiette::T1T2Mensuelle => jusqu_a(&le_brut, t.tranches_1_et_2.plafonds(), sur_l_annee),
        Assiette::CetAnnuelle => jusqu_a(&le_brut, t.contribution_d_equilibre_technique.plafonds(), DE_L_ANNEE),
        Assiette::Apec | Assiette::ApecMensuelle => jusqu_a(&le_brut, t.apec.plafonds(), ""),
        Assiette::ApecT2Journaliere => entre(t.apec.plafonds(), ""),
        // Les frais que la deduction reintegre y entrent, avant l'abattement (`calcul`, 7.6).
        Assiette::BrutChomage => jusqu_a(&remuneration(frais), t.assiette_du_chomage.plafonds(), ""),
        Assiette::BrutCs => "Le brut que compte la caisse des Congés Spectacles".to_string(),
        Assiette::CsgRemplacement => format!("L'indemnité d'activité partielle, moins {} %", virgule(t.abattement_de_la_csg.taux)),
        Assiette::Csg => format!(
            "{} moins {} % pour frais professionnels{}, plus ce que l'employeur paie pour la prévoyance et la santé{}{}",
            // La CSG d'un apprenti ne porte que sur ce qui depasse son exoneration.
            match a_la_base(Assiette::ApprentiExonere) {
                true => "Le brut au-delà de l'exonération de l'apprenti,",
                false => "Le brut",
            },
            virgule(t.abattement_de_la_csg.taux),
            // L'abattement ne porte que sur la part du brut sous sa limite (CSS L. 136-2, I).
            if p.part_abattue_csg == crate::apprentissage::brut_de_la_csg(p)? { "" } else { " sur la part que la loi abat" },
            match crate::calcul::sans_abattement(&p.remuneration, |_| true)?.est_nul() {
                false => " ; l'indemnité de rupture au-delà du dû y entre sans cet abattement",
                true => "",
            },
            match p.bases.get(&Assiette::CsgDesHeuresExonerees).is_some_and(|b| !b.est_nulle()) {
                true => ", hors les heures en plus exonérées d'impôt",
                false => "",
            }
        ),
        Assiette::PssPeriode => "Le plafond de la Sécurité sociale de la période".to_string(),
        Assiette::ForfaitSocial => "Ce que l'employeur paie pour la prévoyance et la santé".to_string(),
        Assiette::ContributionDeRupture => "La part de l'indemnité de rupture qui ne cotise pas".to_string(),
        Assiette::Zero
        | Assiette::RemunerationPercueHorsEna
        | Assiette::RemunerationHabituelleHorsEna
        | Assiette::HeuresEnPlus
        | Assiette::HeuresEnPlusHeures
        | Assiette::HeuresEnPlusExonere
        | Assiette::CsgDesHeuresExonerees
        | Assiette::ApprentiExonere
        | Assiette::ApprentiNonImposable
        | Assiette::ApprentiSansTaxes
        | Assiette::IjSubrogeesNettes
        | Assiette::CsgRemplacementEcretee
        | Assiette::IjSubrogeesAssiettePas => return Ok(None),
    };
    Ok((dite != "Le brut").then_some(dite))
}
