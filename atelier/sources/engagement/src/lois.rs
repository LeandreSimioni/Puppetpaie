//! LES LOIS DE LA PAIE (`calcul::lois`) SUR LES PAIES DE LA COMPAGNIE : jugees a la fin de chaque calcul (`juger`), et
//! dites sur la paie qu'on regarde (`verifiee`). Une loi fausse ne ferme rien : elle se dit sur sa paie, et le geste la
//! retient pour l'editeur (`socle::compteurs::loi_fausse`, que `routes::repondre` note au journal des incidents), sans
//! nom ni montant.

use ::calcul::entrees::Remuneration;
use ::calcul::lois::{fausses, BaremeJuge, LoiFausse, PaieFinie};
use droit::contexte::Contexte;
use droit::fiche::Lue;
use socle::echec::R;

use crate::calcul::Paie;
use crate::Avis;

/// Ce que l'editeur recoit quand une loi ne se lit pas sur une paie qui vient de se calculer.
const NE_SE_LIT_PAS: &str = "une loi ne se lit pas sur la paie";

/// Les lois que la paie `p` ne respecte pas, ses lignes de remuneration lues en `remuneration`.
fn de_la_paie(p: &Paie, remuneration: &[Remuneration], bareme: Option<BaremeJuge>) -> R<Vec<LoiFausse>> {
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

/// Les lois que ne respecte pas une paie finie `p` : elle, et, quand son mois est decoupe, chacune de ses periodes sur son
/// bareme (`calcul::pile_de_la_paie`).
fn de_la_paie_finie(ctx: &Contexte, p: &Paie) -> R<Vec<LoiFausse>> {
    let remuneration = |p: &Paie| crate::calcul::remunerations(&ctx.au(&p.engagement.periode_payee()?.fin())?, &p.engagement, &p.remuneration);
    let seule = |p: &Paie| de_la_paie(p, &remuneration(p)?, Some(BaremeJuge::DAujourdhui(&*crate::calcul::pile_de_la_paie(ctx, p)?)));
    if p.periodes.is_empty() {
        return seule(p);
    }
    let mut out = de_la_paie(p, &remuneration(p)?, None)?;
    for periode in &p.periodes {
        out.extend(seule(periode)?);
    }
    Ok(out)
}

/// Le debut de ce que dit une paie dont une loi est fausse.
const REGLE_FAUSSE: &str = "Une règle n'est pas respectée sur cette paie";

/// Ce que dit une paie dont une loi est fausse.
fn dite_fausse(f: &LoiFausse) -> String {
    format!(socle::du_logiciel!("{} : « {} » ({})."), REGLE_FAUSSE, f.loi.dite(), f.constat)
}

/// `phrase` DIT-ELLE UNE LOI FAUSSE ? Son incident est celui de la loi (`retenir`), et la phrase, qui porte des montants, n'en
/// note pas un autre (`routes::faute`).
pub fn dit_une_loi_fausse(phrase: &str) -> bool {
    phrase.contains(REGLE_FAUSSE)
}

/// La loi fausse `f` de la paie `p`, retenue pour l'editeur : ou la chercher, jamais qui ni combien.
fn retenir(p: &Paie, loi: &'static str, f: Option<&LoiFausse>) {
    socle::compteurs::loi_fausse(socle::compteurs::LoiFausseDuGeste {
        loi,
        cotisation: f.and_then(|f| f.cotisation.as_ref()).map(|c| c.as_str().to_string()),
        mois: p.engagement.mois.to_string(),
        nature: p.engagement.nature.cle(),
        statut: p.salarie.statut.dite().map(|s| s.to_string()),
        convention: p.salarie.idcc_de_l_employeur.as_ref().map(|i| i.to_string()),
    });
}

/// Ce que ses lois disent d'une paie qui vient de se calculer : chaque loi fausse se pose en avis sur elle, et le geste la
/// retient pour l'editeur. Une loi qui ne se lit pas sur une paie calculee est une faute du logiciel comme une autre ; elle
/// ne retient pas la paie.
fn poser(p: &mut Paie, jugee: R<Vec<LoiFausse>>) {
    match jugee {
        Ok(fausses) => {
            for f in fausses {
                retenir(p, f.loi.dite(), Some(&f));
                p.ecrire().avertissements.push(Avis::de(dite_fausse(&f), false));
            }
        }
        Err(_) => retenir(p, NE_SE_LIT_PAS, None),
    }
}

/// LA PAIE D'UNE PERIODE `p`, QUI VIENT DE SE CALCULER sur `bareme`, EST JUGEE.
pub(crate) fn juger(p: &mut Paie, remuneration: &[Remuneration], bareme: &droit::forme_bareme::Pile) {
    let jugee = de_la_paie(p, remuneration, Some(BaremeJuge::DuCalcul(bareme)));
    poser(p, jugee);
}

/// LA PAIE D'UN MOIS DECOUPE `p`, QUI VIENT DE S'ASSEMBLER, EST JUGEE, periodes comprises : leurs avis ne se montrent pas.
pub(crate) fn juger_le_mois_decoupe(ctx: &Contexte, p: &mut Paie) {
    let jugee = de_la_paie_finie(ctx, p);
    poser(p, jugee);
}

/// CE QUE LA VERIFICATION DIT D'UNE PAIE QU'ON REGARDE : les regles qu'elle respecte, celles qu'elle ne respecte pas (une
/// phrase chacune), et ce qui n'a pas pu se verifier (son pourquoi).
#[cfg(feature = "ecran")]
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Verification {
    pub respectees: Vec<&'static str>,
    pub fausses: Vec<String>,
    pub non_lues: Vec<String>,
}

/// LA PAIE VALIDEE `p`, dont `carte` est l'engagement dans `data`, SE VERIFIE-T-ELLE ? Ses lois, et le minimum de la
/// convention quand elle en a un et que la paie l'atteint ; dessous, son avertissement le dit deja. Une paie calculee par
/// une version d'avant se juge ici la premiere fois : sa loi fausse previent l'editeur aussi. Ce qui ne se lit pas le dit,
/// et ne ferme pas ce qui montre la paie.
#[cfg(feature = "ecran")]
pub fn verifiee(ctx: &Contexte, p: &Paie, data: &crate::saisie::VueDuMois, carte: &crate::saisie::Carte) -> Verification {
    let mut v = Verification::default();
    match de_la_paie_finie(ctx, p) {
        Ok(fausses) => {
            v.respectees = ::calcul::lois::Loi::TOUTES.iter().filter(|l| !fausses.iter().any(|f| f.loi == **l)).map(|l| l.dite()).collect();
            for f in &fausses {
                retenir(p, f.loi.dite(), Some(f));
                v.fausses.push(dite_fausse(f));
            }
        }
        Err(e) => v.non_lues.push(format!("Les règles de la paie ne se vérifient pas ici : {}", e.phrase)),
    }
    match atteint_le_minimum(ctx, p, data, carte) {
        Ok(true) => v.respectees.push("le salaire atteint le minimum de la convention"),
        Ok(false) => {}
        Err(e) => v.non_lues.push(format!("Le minimum de la convention ne se compare pas ici : {}", e.phrase)),
    }
    v
}

/// Une ligne au moins a un minimum conventionnel, et aucune n'est dessous. Une paie relue ne porte pas le compte des
/// representations de son mois, que les paliers lisent : il se compte ici comme a sa validation (`minima::compte_du_salarie`).
#[cfg(feature = "ecran")]
fn atteint_le_minimum(ctx: &Contexte, p: &Paie, data: &crate::saisie::VueDuMois, carte: &crate::saisie::Carte) -> R<bool> {
    let mut p = p.clone();
    p.ecrire().compte_du_mois = Some(crate::minima::compte_du_salarie(&ctx.lu.regles()?, data, &p.salarie.id, crate::minima::CarteDuCompte::Ecrite(carte))?);
    for i in 0..p.remuneration.len() {
        if let Ok(Some(_)) = crate::minima::minimum_de_la_ligne(ctx, &p, i)? {
            return Ok(crate::minima::avertissements(ctx, &p)?.is_empty());
        }
    }
    Ok(false)
}
