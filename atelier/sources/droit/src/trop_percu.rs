//! CE QUI SE RETIENT D'UN TROP-PERCU SUR UNE PAIE, AU PLUS (`plafond`). Aucun texte ne dit si une erreur de paie est une
//! avance (C. trav. L3251-3 : le dixieme) ou une somme versee a tort (Cass. soc., 19 octobre 2017, n° 16-11.617 : la part
//! saisissable de L3252-2) : la plus petite des deux limites les respecte toutes les deux (inference,
//! `atelier/reference/sources/trop-percu/LISEZ-MOI.md`). Les valeurs sont dans `trop-percu-base.json` ; ce module n'a que
//! la formule.

use std::num::NonZeroU32;
use std::sync::{Arc, OnceLock};

use crate::avis::texte_de;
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
        /// Le dernier jour ou il vaut : il se revise chaque annee (R3252-4).
        pub jusqu_au: Jour,
        pub tranches: Vec<TrancheSaisissable>,
        /// Ce dont chaque seuil monte par personne a charge (R3252-3).
        pub par_personne_a_charge: Montant,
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
        /// Le dernier jour ou elle vaut : elle se revalorise chaque 1er avril.
        pub jusqu_au: Jour,
        pub montant: Montant,
    }
}

/// LA SEULE LECTURE DE `trop-percu-base.json` : sa forme.
fn limites() -> R<Arc<LimitesDuTropPercu>> {
    static CACHE: OnceLock<Arc<LimitesDuTropPercu>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/trop-percu-base.json"), socle::du_logiciel!("Les limites d'une retenue de trop-perçu livrées avec le logiciel ne se lisent pas."), Ok)
}

/// Le bareme livre n'a pas les limites du `jour`.
fn inconnue(jour: Jour) -> socle::echec::Echec {
    socle::echec::erreur(socle::echec::Classe::BaremeSansValeur, socle::mots!("La limite d'une retenue de trop-perçu au {} n'est pas encore dans le logiciel : rien ne se retient, la personne peut rembourser par virement.", jour.jj_mm_aaaa()))
}

/// Le fichier des limites, que nomme ce qui lui manque.
const FICHIER: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("trop-percu-base.json");

/// CE QUI FONDE LES LIMITES DU `jour` : le dixieme, la part saisissable, et ce qui reste toujours a la personne.
pub fn textes(jour: Jour) -> R<crate::avis::Selon> {
    let l = limites()?;
    let bareme = l.baremes.iter().find(|b| b.depuis <= jour && jour <= b.jusqu_au).ok_or_else(|| inconnue(jour))?;
    let laissee = l.toujours_laisse.iter().find(|s| s.depuis <= jour && jour <= s.jusqu_au).ok_or_else(|| inconnue(jour))?;
    let dixieme = crate::avis::Selon::from(texte_de(&l.dixieme.source, &FICHIER, "dixieme")?);
    Ok(dixieme.avec(texte_de(&bareme.source, &FICHIER, "baremes")?).avec(texte_de(&laissee.source, &FICHIER, "toujours_laisse")?))
}

/// LA SOMME QUE LA LOI LAISSE TOUJOURS A LA PERSONNE, au `jour` (`SommeLaissee`) : une paie qui ne la depasse pas ne retient rien.
pub fn toujours_laisse(jour: Jour) -> R<Montant> {
    Ok(limites()?.toujours_laisse.iter().find(|s| s.depuis <= jour && jour <= s.jusqu_au).ok_or_else(|| inconnue(jour))?.montant)
}

/// LE PLUS QU'UNE PAIE VERSEE LE `jour` PUISSE RETENIR D'UN TROP-PERCU, au centime inferieur : le dixieme de `net`, sans
/// depasser la part saisissable, ni laisser moins que la somme toujours laissee. `net` : la remuneration apres les
/// cotisations et le prelevement a la source, sans les remboursements de frais (L3252-3). Les tranches de R3252-2 sont
/// annuelles : douze fois le net les parcourt, et le douzieme se retient. Le bareme et la somme sont ceux du `jour`. `a_charge` : les personnes a charge que le salarie justifie (R3252-3). Refus
/// (`Classe::BaremeSansValeur`) : le bareme livre n'a pas ceux de ce jour-la.
pub fn plafond(net: Montant, jour: Jour, a_charge: usize) -> R<Montant> {
    let l = limites()?;
    let bareme = l.baremes.iter().find(|b| b.depuis <= jour && jour <= b.jusqu_au).ok_or_else(|| inconnue(jour))?;
    let laisse = toujours_laisse(jour)?;
    if net <= laisse {
        return Ok(Montant::ZERO);
    }
    let dixieme = net * Coefficient::fraction(l.dixieme.numerateur, l.dixieme.denominateur);
    let annuel = net.fois(MOIS_DE_L_ANNEE);
    let mut saisissable = Montant::ZERO;
    let mut bas = Montant::ZERO;
    for t in &bareme.tranches {
        let haut = match t.jusqu_a {
            Some(m) => (m + bareme.par_personne_a_charge.fois(a_charge)).min(annuel),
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

    fn au_plus(net: &str, a_charge: usize) -> String {
        let net = socle::grandeurs::lu::texte::<Montant>(net).unwrap();
        socle::texte::chiffres_en_euros(plafond(net, socle::forme::lire_texte("\"2026-12-22\"", "le jour du test").unwrap(), a_charge).unwrap())
    }

    /// La plus petite des deux limites (L3251-3, L3252-2) : 1 500 €, le dixieme ; 800 €, la part saisissable ; 700 €, le
    /// RSA d'une personne seule ; 400 €, rien. Des personnes a charge baissent la part saisissable
    /// (R3252-3), pas le dixieme : trois, sur 1 500 € ; une, sur 800 €.
    #[test]
    fn la_plus_petite_des_deux_limites() {
        assert_eq!([("1500", 0), ("800", 0), ("700", 0), ("400", 0), ("1500", 3), ("800", 1)].map(|(n, c)| au_plus(n, c)), ["150,00", "68,58", "48,31", "0,00", "143,33", "54,08"]);
    }
}
