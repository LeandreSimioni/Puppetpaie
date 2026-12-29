//! CE QUI SE RETIENT D'UN TROP-PERCU SUR UNE PAIE, AU PLUS (`plafond`). Aucun texte ne dit si une erreur de paie est une
//! avance (C. trav. L3251-3 : le dixieme) ou une somme versee a tort (Cass. soc., 19 octobre 2017, n° 16-11.617 : la part
//! saisissable de L3252-2) : la plus petite des deux limites (`LimitesDuTropPercu::la_plus_petite`). Les valeurs sont dans `trop-percu-base.json` ; ce module n'a que
//! la formule.

use std::sync::{Arc, OnceLock};

use crate::source::{regle, regles, Fondement};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Effectif, Montant, NombreDeMois, NonNul, Par};
use socle::valeur_de_texte::{Borne, FractionDeTexte, Lue, Revision, ValeurDeTexte};

regles! {
    /// `trop-percu-base.json`, entier.
    pub struct LimitesDuTropPercu {
        /// Laquelle des deux limites vaut pour une erreur de paie : la decision de l'editeur, et les deux arrets.
        pub la_plus_petite: Fondement,
        pub dixieme: PartDuNet,
        pub baremes: Vec<BaremeSaisissable>,
        pub toujours_laisse: Vec<SommeLaissee>,
    }
}

regle! {
    /// La part du net qu'une avance laisse retenir (L3251-3).
    pub struct PartDuNet {
        pub part: FractionDeTexte,
    }
}

regles! {
    /// La part saisissable d'une annee.
    pub struct BaremeSaisissable {
        pub entree_en_vigueur: EntreeEnVigueur,
        pub revision: RevisionAnnuelle,
        pub saisissable: PartSaisissable,
        pub par_personne_a_charge: ParPersonneACharge,
    }
}

regle! {
    /// Le premier jour ou il vaut.
    pub struct EntreeEnVigueur {
        pub depuis: Jour,
    }
}

regle! {
    /// Tous les combien la valeur change : jusque-la elle vaut.
    pub struct RevisionAnnuelle {
        pub tous_les: Revision,
    }
}

regle! {
    /// Ses tranches (R3252-2), de la plus basse a celle qui n'a pas de fin.
    pub struct PartSaisissable {
        pub tranches: Vec<TrancheSaisissable>,
    }
}

regle! {
    /// Ce dont chaque seuil monte par personne a charge (R3252-3).
    pub struct ParPersonneACharge {
        pub montant: Par<Montant, Effectif>,
    }
}

/// UNE TRANCHE : la fraction qui s'y saisit, et sa borne, jusqu'ou elle va ou, la derniere, d'ou elle part. Son texte les dit
/// dans le meme membre de phrase (« 2° Le dixième, sur la tranche […] inférieure ou égale à 8 730 € »).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrancheSaisissable {
    part: Lue<FractionDeTexte>,
    borne: Lue<Borne<Montant>>,
}

impl ValeurDeTexte for TrancheSaisissable {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<TrancheSaisissable, D::Error> {
        <TrancheSaisissable as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.split(';').any(|membre| self.part.0.se_lit_dans(membre) && self.borne.0.se_lit_dans(membre))
    }
}

regles! {
    /// Ce qui reste toujours au salarie, par mois : son principe (L3252-3), et la somme d'une annee.
    pub struct SommeLaissee {
        pub principe: Fondement,
        pub somme: SommeDUneAnnee,
        pub revision: RevisionAnnuelle,
    }
}

regle! {
    /// La somme, et le premier jour ou elle vaut.
    pub struct SommeDUneAnnee {
        pub depuis: Jour,
        pub montant: Montant,
    }
}

impl LimitesDuTropPercu {
    /// Le bareme en vigueur au `jour`.
    fn bareme(&self, jour: Jour) -> R<&BaremeSaisissable> {
        for b in &self.baremes {
            if b.revision.tous_les.vaut_encore(b.entree_en_vigueur.depuis, jour)? {
                return Ok(b);
            }
        }
        Err(inconnue(jour))
    }

    /// La somme laissee au `jour`.
    fn laissee(&self, jour: Jour) -> R<&SommeLaissee> {
        for s in &self.toujours_laisse {
            if s.revision.tous_les.vaut_encore(s.somme.depuis, jour)? {
                return Ok(s);
            }
        }
        Err(inconnue(jour))
    }
}

/// LA SEULE LECTURE DE `trop-percu-base.json` : sa forme.
pub fn limites() -> R<Arc<LimitesDuTropPercu>> {
    static CACHE: OnceLock<Arc<LimitesDuTropPercu>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/trop-percu-base.json"), socle::du_logiciel!("Les limites d'une retenue de trop-perçu livrées avec le logiciel ne se lisent pas."), Ok)
}

/// Le bareme livre n'a pas les limites du `jour`.
fn inconnue(jour: Jour) -> socle::echec::Echec {
    socle::echec::erreur(socle::echec::Classe::BaremeSansValeur, socle::mots!("La limite d'une retenue de trop-perçu au {} n'est pas encore dans le logiciel : rien ne se retient, la personne peut rembourser par virement.", jour.jj_mm_aaaa()))
}

/// CE QUI FONDE LES LIMITES DU `jour` : laquelle des deux vaut, le dixieme, la part saisissable, et ce qui reste toujours a la personne.
pub fn textes(jour: Jour) -> R<crate::avis::Selon> {
    let l = limites()?;
    let laissee = l.laissee(jour)?;
    Ok(crate::avis::Selon::from(&l.la_plus_petite).avec(&l.dixieme.source).avec(&l.bareme(jour)?.saisissable.source).avec(&laissee.principe).avec(&laissee.somme.source))
}

/// LA SOMME QUE LA LOI LAISSE TOUJOURS A LA PERSONNE, au `jour` (`SommeLaissee`) : une paie qui ne la depasse pas ne retient rien.
pub fn toujours_laisse(jour: Jour) -> R<Montant> {
    Ok(limites()?.laissee(jour)?.somme.montant)
}

/// LE PLUS QU'UNE PAIE VERSEE LE `jour` PUISSE RETENIR D'UN TROP-PERCU, au centime inferieur : le dixieme de `net`, sans
/// depasser la part saisissable, ni laisser moins que la somme toujours laissee. `net` : la remuneration apres les
/// cotisations et le prelevement a la source, sans les remboursements de frais (L3252-3). Les tranches de R3252-2 sont
/// annuelles : douze fois le net les parcourt, et le douzieme se retient. Le bareme et la somme sont ceux du `jour`. `a_charge` : les personnes a charge que le salarie justifie (R3252-3). Refus
/// (`Classe::BaremeSansValeur`) : le bareme livre n'a pas ceux de ce jour-la.
pub fn plafond(net: Montant, jour: Jour, a_charge: socle::compte::Compte) -> R<Montant> {
    let l = limites()?;
    let bareme = l.bareme(jour)?;
    let laisse = toujours_laisse(jour)?;
    if net <= laisse {
        return Ok(Montant::ZERO);
    }
    let dixieme = l.dixieme.part.de(net);
    let annuel = net.par(NonNul::<NombreDeMois>::une()) * NombreDeMois::D_UNE_ANNEE;
    let mut saisissable = Montant::ZERO;
    let mut bas = Montant::ZERO;
    for t in &bareme.saisissable.tranches {
        let haut = t.borne.0.reportee(|seuil| seuil + bareme.par_personne_a_charge.montant * Effectif::de_personnes(a_charge)).haut_de_la_tranche(annuel);
        if haut > bas {
            saisissable += t.part.0.de(haut - bas);
            bas = haut;
        }
    }
    let saisissable_du_mois = saisissable.par(NombreDeMois::d_une_annee()) * NombreDeMois::UN;
    Ok(dixieme.min(saisissable_du_mois).min(net - laisse).en_centimes_entiers())
}

#[cfg(test)]
mod essais {
    use super::*;

    fn au_plus(net: &str, a_charge: usize) -> String {
        let net = socle::grandeurs::lu::texte::<Montant>(net).unwrap();
        socle::texte::chiffres_en_euros(plafond(net, socle::forme::lire_texte("\"2026-12-22\"", "le jour du test").unwrap(), socle::compte::Compte::de(0..a_charge)).unwrap())
    }

    /// La plus petite des deux limites (L3251-3, L3252-2) : 1 500 €, le dixieme ; 800 €, la part saisissable ; 700 €, le
    /// RSA d'une personne seule ; 400 €, rien. Des personnes a charge baissent la part saisissable
    /// (R3252-3), pas le dixieme : trois, sur 1 500 € ; une, sur 800 €.
    #[test]
    fn la_plus_petite_des_deux_limites() {
        assert_eq!([("1500", 0), ("800", 0), ("700", 0), ("400", 0), ("1500", 3), ("800", 1)].map(|(n, c)| au_plus(n, c)), ["150,00", "68,58", "48,31", "0,00", "143,33", "54,08"]);
    }
}
