use std::sync::{Arc, OnceLock};

use crate::avis::Avis;
use crate::dit;
use crate::source::{regle, regles, Fondement};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Effectif, Montant, NombreDeMois, NonNul, Par};
use socle::valeur_de_texte::{Borne, FractionDeTexte, Lue, Revision, ValeurDeTexte};

regles! {
    /// `trop-percu-base.json`, entier.
    pub struct LimitesDuTropPercu {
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
    pub struct BaremeSaisissable {
        pub entree_en_vigueur: EntreeEnVigueur,
        pub revision: RevisionAnnuelle,
        pub saisissable: PartSaisissable,
        pub par_personne_a_charge: ParPersonneACharge,
    }
}

regle! {
    pub struct EntreeEnVigueur {
        pub depuis: Jour,
    }
}

regle! {
    pub struct RevisionAnnuelle {
        pub tous_les: Revision,
    }
}

regle! {
    pub struct PartSaisissable {
        pub tranches: Vec<TrancheSaisissable>,
    }
}

regle! {
    pub struct ParPersonneACharge {
        pub montant: Par<Montant, Effectif>,
    }
}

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
    pub struct SommeLaissee {
        pub principe: Fondement,
        pub somme: SommeDUneAnnee,
        pub revision: RevisionAnnuelle,
    }
}

regle! {
    pub struct SommeDUneAnnee {
        pub depuis: Jour,
        pub montant: Montant,
    }
}

impl LimitesDuTropPercu {
    fn bareme(&self, jour: Jour) -> R<&BaremeSaisissable> {
        self.baremes.iter().filter(|b| b.entree_en_vigueur.depuis <= jour).max_by_key(|b| b.entree_en_vigueur.depuis).ok_or_else(|| inconnue(jour))
    }

    fn laissee(&self, jour: Jour) -> R<&SommeLaissee> {
        self.toujours_laisse.iter().filter(|s| s.somme.depuis <= jour).max_by_key(|s| s.somme.depuis).ok_or_else(|| inconnue(jour))
    }
}

/// LA SEULE LECTURE DE `trop-percu-base.json` : sa forme.
pub fn limites() -> R<Arc<LimitesDuTropPercu>> {
    static CACHE: OnceLock<Arc<LimitesDuTropPercu>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("trop-percu-base.json"), socle::du_logiciel!("Les limites d'une retenue de trop-perçu livrées avec le logiciel ne se lisent pas."), Ok)
}

/// Le bareme livre commence apres le `jour`.
fn inconnue(jour: Jour) -> socle::echec::Echec {
    socle::echec::erreur(socle::echec::Classe::BaremeSansValeur, socle::mots!("La limite d'une retenue de trop-perçu au {} n'est pas dans le logiciel : rien ne se retient, la personne peut rembourser par virement.", jour.jj_mm_aaaa()))
}

/// UNE LIMITE DONT LA REVISION EST PASSEE au `jour`, sans que la suivante soit dans le logiciel ; aucune : elles sont a jour.
pub fn a_verifier(jour: Jour) -> R<Option<Avis>> {
    let l = limites()?;
    let (b, s) = (l.bareme(jour)?, l.laissee(jour)?);
    if b.revision.tous_les.vaut_encore(b.entree_en_vigueur.depuis, jour)? && s.revision.tous_les.vaut_encore(s.somme.depuis, jour)? {
        return Ok(None);
    }
    let decision = &crate::regles::regles()?.decisions.periode_finie;
    let selon = textes(jour)?.joint(&b.revision.source).joint(&s.revision.source);
    Ok(Some(decision.valeur.fait(|c| match c {
        crate::decisions::ValeurDUnePeriodeFinie::Continue => Avis::avertir(
            dit!("La paie garde la dernière limite publiée pour retenir un trop-perçu. À vérifier : la nouvelle n'est pas encore dans le logiciel."),
            selon.joint(&decision.source),
        ),
    })))
}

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
        let haut = t.borne.0.reportee(|seuil| seuil + bareme.par_personne_a_charge.montant * Effectif::du_compte(a_charge)).haut_de_la_tranche(annuel);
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
