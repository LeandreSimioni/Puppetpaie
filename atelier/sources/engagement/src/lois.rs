//! LES LOIS DE LA PAIE (`calcul::lois`) SUR LES PAIES DE LA COMPAGNIE : jugees a la fin de chaque calcul (`juger`), et
//! dites sur la paie qu'on regarde (`verifiee`). Une loi fausse ne ferme rien : elle se dit sur sa paie, et le geste la
//! retient pour l'editeur (`socle::compteurs::loi_fausse`, que `routes::repondre` note au journal des incidents).

use ::calcul::entrees::Remuneration;
use ::calcul::lois::{fausses, Loi, LoiFausse, PaieFinie};
use droit::contexte::Contexte;
use droit::forme_bareme::Pile;
use socle::echec::R;

use crate::calcul::Paie;
use crate::Avis;

/// Ce que l'editeur recoit quand une loi ne se lit pas sur une paie.
const NE_SE_LIT_PAS: &str = "une loi ne se lit pas sur la paie";

/// Les lois que la paie `p` ne respecte pas, ses lignes de remuneration lues en `remuneration`.
fn de_la_paie(p: &Paie, remuneration: &[Remuneration], bareme: Option<&Pile>) -> R<Vec<LoiFausse>> {
    let finie = PaieFinie {
        remuneration,
        lignes: &p.lignes,
        bases: &p.bases,
        deduction_forfaitaire: p.deduction_forfaitaire.as_ref(),
        brut: p.brut,
        total_sal: p.total_sal,
        total_pat: p.total_pat,
        net_a_payer: p.net_a_payer,
        net_imposable: p.net_imposable,
    };
    fausses(&finie, bareme)
}

/// Ce que dit une paie dont une loi est fausse.
fn dite_fausse(f: &LoiFausse) -> String {
    format!(socle::du_logiciel!("Cette paie ne se vérifie pas : {} ({})."), f.loi.dite(), f.constat)
}

/// LA PAIE `p`, QUI VIENT DE SE CALCULER, EST JUGEE : chaque loi fausse se pose en avis sur elle, et le geste la retient
/// pour l'editeur. `bareme` : celui du calcul ; `None` pour la somme d'un mois decoupe. Une loi qui ne se lit pas sur cette
/// paie est une faute du calcul comme une autre : elle ne retient pas la paie.
pub(crate) fn juger(p: &mut Paie, remuneration: &[Remuneration], bareme: Option<&Pile>) {
    match de_la_paie(p, remuneration, bareme) {
        Ok(fausses) => {
            for f in fausses {
                socle::compteurs::loi_fausse(f.loi.dite(), f.constat.clone());
                p.ecrire().avertissements.push(Avis::de(dite_fausse(&f), false));
            }
        }
        Err(e) => socle::compteurs::loi_fausse(NE_SE_LIT_PAS, e.phrase),
    }
}

/// CE QUE LA VERIFICATION DIT D'UNE PAIE QU'ON REGARDE.
#[derive(Debug, Clone, PartialEq)]
pub enum Verification {
    /// Toutes ses lois sont vraies : ce que chacune dit.
    Verifiee(Vec<&'static str>),
    /// Celles qui ne le sont pas, une phrase chacune.
    Fausse(Vec<String>),
}

/// LA PAIE `p`, CALCULEE PAR LE LOGICIEL SUR LE BAREME `bareme`, SE VERIFIE-T-ELLE ? Ce que disent ses lois, et le minimum
/// de la convention quand elle en a un et que la paie l'atteint ; dessous, `minima::avertissements` le dit deja. Une paie
/// calculee par une version d'avant se juge ici la premiere fois : sa loi fausse previent l'editeur aussi. Une
/// verification qui ne se fait pas le dit, et ne ferme pas ce qui montre la paie.
pub fn verifiee(ctx: &Contexte, p: &Paie, bareme: &Pile) -> Verification {
    lues(ctx, p, bareme).unwrap_or_else(|e| {
        socle::compteurs::loi_fausse(NE_SE_LIT_PAS, e.phrase.clone());
        Verification::Fausse(vec![e.phrase])
    })
}

fn lues(ctx: &Contexte, p: &Paie, bareme: &Pile) -> R<Verification> {
    let au = ctx.au(&p.engagement.periode_payee()?.fin())?;
    let remuneration = crate::calcul::remunerations(&au, &p.engagement, &p.remuneration)?;
    let fausses = de_la_paie(p, &remuneration, p.periodes.is_empty().then_some(bareme))?;
    for f in &fausses {
        socle::compteurs::loi_fausse(f.loi.dite(), f.constat.clone());
    }
    if !fausses.is_empty() {
        return Ok(Verification::Fausse(fausses.iter().map(dite_fausse).collect()));
    }
    let mut dites: Vec<&'static str> = Loi::TOUTES.iter().map(|l| l.dite()).collect();
    if atteint_le_minimum(ctx, p)? {
        dites.push("le salaire atteint le minimum de la convention");
    }
    Ok(Verification::Verifiee(dites))
}

/// Une ligne au moins a un minimum conventionnel, et aucune n'est dessous.
fn atteint_le_minimum(ctx: &Contexte, p: &Paie) -> R<bool> {
    for i in 0..p.remuneration.len() {
        if let Ok(Some(_)) = crate::minima::minimum_de_la_ligne(ctx, p, i)? {
            return Ok(crate::minima::avertissements(ctx, p)?.is_empty());
        }
    }
    Ok(false)
}
