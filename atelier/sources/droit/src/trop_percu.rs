use std::sync::{Arc, OnceLock};

use crate::avis::Avis;
use crate::dit;
use crate::regles_typees::SesDates;
use crate::source::{regles, Fondement};
use crate::valeur_datee::{au_jour, EnVigueur};
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Effectif, Montant, NombreDeMois, NonNul, Par};
use socle::valeur_de_texte::{Borne, FractionDeTexte, Revision};

regles! {
    /// Les textes de `trop-percu-base.json`.
    pub struct TextesDuTropPercu {
        pub la_plus_petite: Fondement,
        pub avance: Fondement,
        pub indu: Fondement,
        pub par_mois: Fondement,
        pub baremes: Vec<TextesDUnBareme>,
        pub toujours_laisse: Vec<TextesDeLaSommeLaissee>,
    }
}

regles! {
    pub struct TextesDUnBareme {
        pub entree_en_vigueur: Fondement,
        pub revision: Fondement,
        pub saisissable: Fondement,
        pub par_personne_a_charge: Fondement,
    }
}

regles! {
    pub struct TextesDeLaSommeLaissee {
        pub principe: Fondement,
        pub somme: Fondement,
        pub revision: Fondement,
    }
}

/// CE QUE SES TEXTES LIMITENT D'UNE RETENUE DE TROP-PERCU.
#[derive(Debug, Clone)]
pub struct LimitesDuTropPercu {
    /// La part du net qu'une avance laisse retenir.
    pub dixieme: FractionDeTexte,
    /// Pourquoi la plus petite des deux limites.
    pub la_plus_petite: Fondement,
    /// Les mois de salaire que les tranches d'un bareme mesurent.
    pub mois: MoisDUnBareme,
    pub baremes: Vec<BaremeSaisissable>,
    pub toujours_laisse: Vec<SommeLaissee>,
}

#[derive(Debug, Clone)]
pub struct MoisDUnBareme {
    pub mois: NombreDeMois,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct BaremeSaisissable {
    pub depuis: Jour,
    pub revision: RevisionAnnuelle,
    pub tranches: Vec<TrancheSaisissable>,
    pub par_personne_a_charge: Par<Montant, Effectif>,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct RevisionAnnuelle {
    pub tous_les: Revision,
    pub source: Fondement,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrancheSaisissable {
    pub part: FractionDeTexte,
    pub borne: Borne<Montant>,
}

#[derive(Debug, Clone)]
pub struct SommeLaissee {
    pub depuis: Jour,
    pub montant: Montant,
    pub revision: RevisionAnnuelle,
    pub source: Fondement,
}

impl LimitesDuTropPercu {
    fn bareme(&self, jour: Jour) -> R<EnVigueur<&BaremeSaisissable>> {
        revise(self.baremes.iter().map(|b| (b.depuis, &b.revision, b)), jour)
    }

    fn laissee(&self, jour: Jour) -> R<EnVigueur<&SommeLaissee>> {
        revise(self.toujours_laisse.iter().map(|s| (s.depuis, &s.revision, s)), jour)
    }
}

/// D'une limite revisee a date fixe, celle qui s'applique le `jour`.
fn revise<'a, T>(versions: impl Iterator<Item = (Jour, &'a RevisionAnnuelle, T)>, jour: Jour) -> R<EnVigueur<T>> {
    let datees = versions.map(|(depuis, r, v)| Ok((SesDates::du_au(Some(depuis), Some(r.tous_les.dernier_jour(depuis)?)), v))).collect::<R<Vec<_>>>()?;
    au_jour(datees, jour)?.ok_or_else(|| inconnue(jour))
}

/// LES TEXTES D'UNE RETENUE DE TROP-PERCU, lus une fois par processus.
pub(crate) fn textes_livres() -> R<Arc<TextesDuTropPercu>> {
    static CACHE: OnceLock<Arc<TextesDuTropPercu>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("trop-percu-base.json"), socle::du_logiciel!("Les limites d'une retenue de trop-perçu livrées avec le logiciel ne se lisent pas."), Ok)
}

/// LES LIMITES QUE LA GRAMMAIRE A LUES.
pub fn limites() -> R<Arc<LimitesDuTropPercu>> {
    Ok(crate::grammaire::calculs()?.mesures.trop_percu.clone())
}

/// Le bareme livre commence apres le `jour`.
fn inconnue(jour: Jour) -> socle::echec::Echec {
    socle::echec::erreur(socle::echec::Classe::BaremeSansValeur, socle::mots!("La limite d'une retenue de trop-perçu au {} n'est pas dans le logiciel : rien ne se retient, la personne peut rembourser par virement.", jour.jj_mm_aaaa()))
}

/// UNE LIMITE DONT LA REVISION EST PASSEE au `jour`, sans que la suivante soit dans le logiciel ; aucune : elles sont a jour.
pub fn a_verifier(jour: Jour) -> R<Option<Avis>> {
    let l = limites()?;
    let (b, s) = (l.bareme(jour)?, l.laissee(jour)?);
    let phrase = |_| dit!("La paie garde la dernière limite publiée pour retenir un trop-perçu. À vérifier : la nouvelle n'est pas encore dans le logiciel.");
    let selon = textes(jour)?.joint(&b.valeur.revision.source).joint(&s.valeur.revision.source);
    match b.avertissement(phrase, &selon)? {
        Some(avis) => Ok(Some(avis)),
        None => s.avertissement(phrase, &selon),
    }
}

pub fn textes(jour: Jour) -> R<crate::avis::Selon> {
    let l = limites()?;
    Ok(crate::avis::Selon::from(&l.la_plus_petite).avec(&l.bareme(jour)?.valeur.source).avec(&l.mois.source).avec(&l.laissee(jour)?.valeur.source))
}

/// LA SOMME QUE LA LOI LAISSE TOUJOURS A LA PERSONNE, au `jour` (`SommeLaissee`) : une paie qui ne la depasse pas ne retient rien.
pub fn toujours_laisse(jour: Jour) -> R<Montant> {
    Ok(limites()?.laissee(jour)?.valeur.montant)
}

/// LE PLUS QU'UNE PAIE VERSEE LE `jour` PUISSE RETENIR D'UN TROP-PERCU, au centime inferieur, sur ce `net`.
pub fn plafond(net: Montant, jour: Jour, a_charge: socle::compte::Compte) -> R<Montant> {
    let l = limites()?;
    let bareme = l.bareme(jour)?.valeur;
    let laisse = toujours_laisse(jour)?;
    if net <= laisse {
        return Ok(Montant::ZERO);
    }
    let dixieme = l.dixieme.de(net);
    let sur_ses_mois = net.par(NonNul::<NombreDeMois>::une()) * l.mois.mois;
    let mut saisissable = Montant::ZERO;
    let mut bas = Montant::ZERO;
    for t in &bareme.tranches {
        let haut = t.borne.reportee(|seuil| seuil + bareme.par_personne_a_charge * Effectif::du_compte(a_charge)).haut_de_la_tranche(sur_ses_mois);
        if haut > bas {
            saisissable += t.part.de(haut - bas);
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
