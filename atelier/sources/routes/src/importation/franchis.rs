//! LES SEUILS D'EFFECTIF QUE LES DSN REPRISES DISENT FRANCHIS (`droit::contexte::SeuilFranchi`) : une DSN deposee par
//! l'ancien logiciel a ete acceptee, et le taux qu'elle declare pour une cotisation que le seuil change (bloc 81,
//! `declarations::dsn_lue::DsnLue::taux_81`) dit si la compagnie l'avait franchi. Un taux au-dessus de celui que le texte
//! fixe sous le seuil (`forme_bareme::Effet::TauxDsn`, le socle livre au mois de la DSN) le dit franchi pour cette annee :
//! la formation des permanents a 1 % et non 0,55 % (C. trav. L. 6331-1 et L. 6331-3), c'est onze salaries et plus depuis
//! cinq ans (CSS L. 130-1, II). Rien ne se devine : seule la DSN, qui declare le taux applique, le dit.

use droit::contexte::{Contexte, SeuilFranchi};
use droit::forme_bareme::Effet;
use socle::echec::R;
use socle::fichiers::CheminRelatif;

/// Les seuils que les DSN reprises disent franchis, un par annee de paie et par seuil, chacun avec la DSN qui le dit. Une
/// DSN qui ne se lit plus, ou un mois dont le bareme livre n'a pas de valeur, ne dit rien ; une panne remonte.
pub(crate) fn seuils_franchis(ctx: &Contexte) -> R<Vec<SeuilFranchi>> {
    let mut fichiers: Vec<socle::fichiers::NomDeFichier> = engagement::importe::paies_lues(&ctx.lu)?
        .into_iter()
        .filter(|x| !x.paie.contrat.d_un_bulletin())
        .filter_map(|x| x.paie.fichier)
        .collect();
    fichiers.sort();
    fichiers.dedup();
    let dossier = crate::importation::ecrite::dossier_bulletins(ctx);
    let mut out: Vec<SeuilFranchi> = Vec::new();
    for nom in fichiers {
        let chemin = dossier.join(&nom);
        // Une DSN que l'historique n'a plus ne dit rien.
        if !chemin.exists() {
            continue;
        }
        let Some(d) = declarations::dsn_lue::lire_une_dsn(&chemin)? else { continue };
        let Some(mois) = d.mois else { continue };
        let Ok(socle_du_mois) = droit::contexte::socle_livre_au(&mois.dernier_jour())? else { continue };
        let Some(seuils) = &socle_du_mois.seuils_effectif else { continue };
        for s in &seuils.valeurs {
            let franchi = s.effets.iter().any(|e| match e {
                Effet::TauxDsn { code81, taux, .. } => d.taux_81.iter().any(|(c, t)| c == code81 && t > taux),
                Effet::TauxPatronal { .. } | Effet::ComposantAjoute { .. } | Effet::ReductionGenerale { .. } => false,
            });
            let annee = mois.annee();
            if franchi && !out.iter().any(|f| f.annee == annee && f.seuil == s.seuil) {
                out.push(SeuilFranchi { annee, seuil: s.seuil, source: CheminRelatif::sous(&ctx.racine, &chemin)? });
            }
        }
    }
    out.sort();
    Ok(out)
}
