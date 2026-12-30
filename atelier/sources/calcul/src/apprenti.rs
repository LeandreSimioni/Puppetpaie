//! CE QUI NE COTISE PAS DE LA PAIE D'UN APPRENTI (`droit::contrat_d_apprentissage` porte ses regles et leurs textes).

use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::contrat_d_apprentissage as regles;
use droit::forme_bareme::{IdDeCotisation, FAMILLE_ALLEGEMENTS, FAMILLE_RETRAITE, REGIME_LOCAL, RETRAITE_T1, RETRAITE_T2, VIEIL_DEPLAF};
use socle::echec::R;
use socle::grandeurs::Montant;

use crate::cotisation::{BaseDeCotisation, LigneCotisation};

/// La ligne du bulletin qui porte l'exoneration des cotisations de l'apprenti.
pub const EXONERATION: IdDeCotisation = IdDeCotisation::du_moteur("exoneration_apprenti");

/// CE QUI COTISE A LA VIEILLESSE, dans les lignes d'une paie : la base de sa ligne deplafonnee, deduction forfaitaire
/// specifique faite. L'exoneration s'y compte : elle est une part des cotisations dues. Sans cette ligne, rien ne cotise.
fn assiette_cotisee(lignes: &[LigneCotisation]) -> R<Montant> {
    match lignes.iter().find(|l| l.est(&VIEIL_DEPLAF)) {
        Some(l) => l.base.en_euros(Assiette::Brut),
        None => Ok(Montant::ZERO),
    }
}

/// CE QUE CHAQUE COTISATION DE L'APPRENTI A D'EXONERE, au centime, dont `exonere` ne cotise pas (`Assiette::ApprentiExonere`) :
/// la ligne du bulletin en est la somme, le 131 de la DSN la retranche des siennes, et chaque organisme en encaisse d'autant
/// moins. Ce sont les cotisations du salarie « d'origine légale et conventionnelle » (BOSS, exoneration contrat
/// d'apprentissage, § 110) : la vieillesse, la retraite complementaire et la CET, le regime local d'Alsace-Moselle. Ni la
/// prevoyance, ni la sante, ni l'Apec (meme §), ni la CSG, qui a son assiette. Chacune est exoneree a son taux sur la
/// remuneration qui ne cotise pas (« 930 x 11,31 % », § 130 ; Agirc-Arrco, exonerations, 2e exemple) ; la tranche 2 ne l'est
/// que de ce qui n'est pas en tranche 1.
pub fn parts_exonerees(lignes: &[LigneCotisation], exonere: Montant) -> R<Vec<(IdDeCotisation, Montant)>> {
    if assiette_cotisee(lignes)?.est_nul() {
        return Ok(Vec::new());
    }
    let base = |l: &LigneCotisation| l.base.en_euros(Assiette::Brut);
    let premiere: Montant = lignes.iter().filter(|l| l.est(&RETRAITE_T1)).map(base).sum::<R<_>>()?;
    lignes
        .iter()
        .filter(|l| l.famille == FAMILLE_RETRAITE || l.est(&REGIME_LOCAL))
        .map(|l| {
            let base = base(l)?;
            let au_plus = if l.est(&RETRAITE_T2) { (exonere - premiere).max(Montant::ZERO) } else { exonere };
            let montant = match l.taux_sal {
                _ if base <= au_plus => l.montant_sal,
                Some(taux) => au_plus.fois_taux(taux).au_centime(),
                None => Montant::ZERO,
            };
            Ok((l.id.clone(), montant))
        })
        .collect()
}

/// CE QUI NE COTISE PAS DE LA PAIE D'UN APPRENTI, jusqu'au plafond de `e`, et la ligne « Exoneration » du bulletin, la somme des
/// parts de ses cotisations `lignes` (`parts_exonerees`) ; sans ligne : rien a exonerer.
pub fn exonere_de_la_paie(e: &regles::Exoneration, lignes: &[LigneCotisation]) -> R<(Montant, Option<LigneCotisation>)> {
    let cotisee = assiette_cotisee(lignes)?;
    let base = e.exonere(cotisee);
    let parts = parts_exonerees(lignes, base)?;
    let exonere: Montant = parts.iter().map(|(_, m)| *m).sum();
    if exonere.est_nul() {
        return Ok((base, None));
    }
    let dues: Montant = lignes.iter().filter(|l| parts.iter().any(|(id, _)| l.est(id))).map(|l| l.montant_sal).sum();
    let ligne = LigneCotisation {
        id: EXONERATION,
        famille: FAMILLE_ALLEGEMENTS,
        libelle: "Exonération de cotisations salariales de l'apprenti".into(),
        base: BaseDeCotisation::Montant(base),
        taux_pat: None,
        montant_pat: Montant::ZERO,
        taux_sal: dues.rapportee_a(cotisee).map(|r| socle::grandeurs::courte(r.en_taux().a_deux_decimales())),
        montant_sal: -exonere,
        masquer_base_et_taux: false,
    };
    Ok((base, Some(ligne)))
}
