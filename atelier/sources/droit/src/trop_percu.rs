//! CE QUI SE RETIENT D'UN TROP-PERCU SUR UNE PAIE, AU PLUS (`plafond`). Aucun texte ne dit si une erreur de paie est une
//! avance (C. trav. L3251-3 : le dixieme) ou une somme versee a tort (Cass. soc., 19 octobre 2017, n° 16-11.617 : la part
//! saisissable de L3252-2) : la plus petite des deux limites les respecte toutes les deux (inference,
//! `atelier/reference/sources/trop-percu/LISEZ-MOI.md`). Les valeurs sont dans `trop-percu-base.json` ; ce module n'a que
//! la formule.

use std::num::NonZeroU32;
use std::sync::{Arc, OnceLock};

use crate::source::forme_notee;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant};

forme_notee! {
    /// `trop-percu-base.json`, entier.
    pub struct LimitesDuTropPercu {
        pub dixieme: PartDuNet,
        pub baremes: Vec<BaremeSaisissable>,
        pub toujours_laisse: Vec<SommeLaissee>,
    }
}

forme_notee! {
    /// La part du net qu'une avance laisse retenir (L3251-3).
    pub struct PartDuNet {
        pub numerateur: u32,
        pub denominateur: NonZeroU32,
    }
}

forme_notee! {
    /// Les tranches annuelles de la part saisissable, depuis `depuis` (R3252-2).
    pub struct BaremeSaisissable {
        pub depuis: Jour,
        pub tranches: Vec<TrancheSaisissable>,
    }
}

/// Une tranche annuelle : jusqu'a ou elle va (`None` : la derniere, sans fin), et la fraction qui s'y saisit.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrancheSaisissable {
    pub jusqu_a: Option<Montant>,
    pub numerateur: u32,
    pub denominateur: NonZeroU32,
}

forme_notee! {
    /// Ce qui reste toujours au salarie, par mois, depuis `depuis` (L3252-3, alinea 2 ; R3252-5).
    pub struct SommeLaissee {
        pub depuis: Jour,
        pub montant: Montant,
    }
}

/// LA SEULE LECTURE DE `trop-percu-base.json` : sa forme.
fn limites() -> R<Arc<LimitesDuTropPercu>> {
    static CACHE: OnceLock<Arc<LimitesDuTropPercu>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/trop-percu-base.json"), socle::du_logiciel!("Les limites d'une retenue de trop-perçu livrées avec le logiciel ne se lisent pas."), Ok)
}

/// LE PLUS QU'UNE PAIE VERSEE LE `jour` PUISSE RETENIR D'UN TROP-PERCU, au centime inferieur : le dixieme de `net`, sans
/// depasser la part saisissable, ni laisser moins que la somme toujours laissee. `net` : la remuneration apres les
/// cotisations et le prelevement a la source, sans les remboursements de frais (L3252-3). Les tranches de R3252-2 sont
/// annuelles : douze fois le net les parcourt, et le douzieme se retient. Le bareme et la somme sont les derniers connus
/// au `jour`. Refus : aucun ne l'est encore.
pub fn plafond(net: Montant, jour: Jour) -> R<Montant> {
    let l = limites()?;
    let inconnu = || socle::refus!("La limite d'une retenue de trop-perçu n'est pas connue au {} : ce que la personne doit se rembourse par virement.", jour.jj_mm_aaaa());
    let bareme = l.baremes.iter().filter(|b| b.depuis <= jour).max_by_key(|b| b.depuis).ok_or_else(inconnu)?;
    let laisse = l.toujours_laisse.iter().filter(|s| s.depuis <= jour).max_by_key(|s| s.depuis).ok_or_else(inconnu)?.montant;
    if net <= laisse {
        return Ok(Montant::ZERO);
    }
    let dixieme = net * Coefficient::fraction(l.dixieme.numerateur, l.dixieme.denominateur);
    let annuel = net.fois(MOIS_DE_L_ANNEE);
    let mut saisissable = Montant::ZERO;
    let mut bas = Montant::ZERO;
    for t in &bareme.tranches {
        let haut = match t.jusqu_a {
            Some(m) => m.min(annuel),
            None => annuel,
        };
        if haut > bas {
            saisissable += (haut - bas) * Coefficient::fraction(t.numerateur, t.denominateur);
            bas = haut;
        }
    }
    Ok(dixieme.min(saisissable.reparti_sur(MOIS_DE_L_ANNEE)).min(net - laisse).au_centime_vers_zero())
}

/// Les tranches de R3252-2 sont annuelles, une paie est mensuelle.
const MOIS_DE_L_ANNEE: usize = 12;

#[cfg(test)]
mod essais {
    use super::*;

    fn au_plus(net: &str) -> String {
        let net = socle::grandeurs::lu::texte::<Montant>(net).unwrap();
        plafond(net, "2026-12-22".parse().unwrap()).unwrap().to_string()
    }

    /// La plus petite des deux limites (L3251-3, L3252-2) : 1 500 €, le dixieme ; 800 €, la part saisissable ; 700 €, le
    /// RSA d'une personne seule ; 400 €, rien.
    #[test]
    fn la_plus_petite_des_deux_limites() {
        assert_eq!(["1500", "800", "700", "400"].map(au_plus), ["150.00", "68.58", "48.31", "0.00"]);
    }
}
