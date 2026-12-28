//! LA PORTABILITE DES GARANTIES D'UN CONTRAT QUI FINIT (code de la securite sociale, L. 911-8,
//! `atelier/reference/sources/code-de-la-securite-sociale/xml/L911-8.xml`) : ce que le certificat de travail en signale
//! (6°), lu ici sur l'engagement et ses paies, sans recalcul.
//!
//! - Elle n'est pas due apres une fin « consecutive a une faute lourde » (premier alinea) : les motifs de fin 088 et 096
//!   (S21.G00.62.002, `contrats-base.json`). Le droit a l'assurance chomage, l'autre condition, se decide a France
//!   Travail et l'ancien salarie en justifie a l'organisme (5°) : il ne se devine pas du motif (une demission peut etre
//!   legitime : reglement general de l'assurance chomage, art. 2, § 2, `atelier/reference/sources/chomage-permanents/`).
//! - Les garanties maintenues sont « celles en vigueur dans l'entreprise » (3°) : une garantie collective a laquelle le
//!   salarie est affilie, c'est-a-dire qu'une paie de son engagement y cotise (la prevoyance, `prevoyance…` ; la sante,
//!   `mutuelle`), la sante sauf une dispense a la fin du contrat (une dispense renonce a la portabilite :
//!   `kali-3090-accord-sante-permanents-20240719-20261011.md`, l. 209). Un mois suspendu sans cotisation ne l'en retire
//!   pas.
//! - Sa duree (1°) ne se calcule pas ici : la loi ne definit pas les contrats « consecutifs », et la periode d'indemnisation du
//!   chomage est a France Travail. Le certificat en cite la regle (`avis::TextesDesAvis::duree_des_garanties`), que
//!   l'organisme assureur applique.

use droit::fiche::Lue as _;
use droit::contexte::Contexte;
use droit::forme_bareme::{IdDeCotisation, MUTUELLE};
use socle::echec::R;

use crate::calcul::Paie;

/// Ce que le certificat signale.
#[derive(Debug, Clone, PartialEq)]
pub struct Portabilite {
    pub prevoyance: bool,
    pub sante: bool,
}

/// LA PORTABILITE DU CONTRAT QUE LA PAIE `p` TERMINE (son engagement, de numero `numero`) ; `None` : rien
/// n'est maintenu (une faute lourde, ou aucune garantie collective).
pub fn de(ctx: &Contexte, p: &Paie, numero: &crate::numeros::NumeroContrat) -> R<Option<Portabilite>> {
    let racine = &ctx.racine;
    // Les motifs de fin pour faute lourde (S21.G00.62.002).
    use droit::natures::MotifDeRupture::{LicenciementFauteLourde, RuptureAnticipeeFauteLourde};
    if matches!(p.engagement.motif_rupture, Some(LicenciementFauteLourde | RuptureAnticipeeFauteLourde)) {
        return Ok(None);
    }
    let objets = crate::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()?;
    // Les garanties : ce que la paie qui finit cotise, et chaque paie de l'engagement avant elle.
    let mut ids: Vec<IdDeCotisation> = p.lignes.iter().map(|l| l.id.clone()).collect();
    for o in objets.iter().filter(|o| !o.est_non_actif() && o.carte().salarie.as_ref() == Some(&p.salarie.id) && o.carte().numero.as_ref() == Some(numero)) {
        for paie in crate::paies::presentes(racine, o)?.into_values().filter_map(|c| c.ecrite().cloned()) {
            ids.extend(paie.paie.lignes.into_iter().map(|l| l.id));
        }
    }
    // Une garantie de prevoyance : une ligne que la pile de la paie range avec la prevoyance (`garanties_de_prevoyance`).
    let garanties = crate::calcul::garanties_de_prevoyance(ctx, p)?;
    let prevoyance = ids.iter().any(|i| garanties.contains(i));
    // La dispense de sante est une case d'un salarie au mois : seul un contrat paye au mois la lit.
    let dispense = p.engagement.nat()?.au_mois().is_some_and(|au| p.salarie.permanent.ouvrir(&au).sante_dispense.remplie().is_some());
    let sante = ids.iter().any(|i| *i == MUTUELLE) && !dispense;
    if !prevoyance && !sante {
        return Ok(None);
    }
    Ok(Some(Portabilite { prevoyance, sante }))
}
