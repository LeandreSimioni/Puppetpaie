//! LA TAXE SUR LES SALAIRES : son taux, ses taux majores ; ce qui reste du, apres, se calcule dans `regles_typees`.

use super::mesures::PremiereTranche;
use super::seuils::Effet;
use super::{Calculs, Lecteur, Lu, MotDeLaPaie, Regle};
use crate::source::Fondement;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};

/// UN MOT DE LA TAXE SUR LES SALAIRES.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MotDeLaTaxe {
    Taxe,
    PremierTauxMajore,
    SecondTauxMajore,
    ParMois,
    CeMontant,
    DifferenceEntre,
}

use MotDeLaTaxe as M;

pub(super) const REGLES_DE_LA_TAXE: &[(MotDeLaTaxe, &[&str])] = &[
    (M::Taxe, &["taxe", "impôt exigible"]),
    (M::PremierTauxMajore, &["1er taux majoré"]),
    (M::SecondTauxMajore, &["2ème taux majoré"]),
    (M::ParMois, &["mensuellement"]),
    (M::CeMontant, &["ce montant"]),
    (M::DifferenceEntre, &["différence entre"]),
];

/// UN TAUX QUI S'AJOUTE au taux normal, sur la fraction d'une remuneration annuelle qui depasse un montant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TauxMajore {
    pub taux: Taux,
    pub au_dela: Montant,
}

/// LES TAUX MAJORES A COMPTER D'UN JOUR.
#[derive(Debug, Clone)]
pub struct TauxMajores {
    pub(super) a_compter_du: Jour,
    pub premier: TauxMajore,
    pub second: TauxMajore,
    pub source: Fondement,
}

impl TauxMajores {
    /// Les fractions de cette remuneration annuelle au premier et au second taux majore.
    pub fn fractions(&self, annuelle: Montant) -> (Montant, Montant) {
        let (premier, second) = (self.premier.au_dela, self.second.au_dela);
        ((annuelle.min(second) - premier).max(Montant::ZERO), (annuelle - second).max(Montant::ZERO))
    }
}

/// LA TAXE SUR LES SALAIRES QUE SES PHRASES DISENT.
#[derive(Debug, Clone)]
pub struct TaxeSurLesSalaires {
    pub taux: Taux,
    majores: Vec<TauxMajores>,
    du_taux: Fondement,
}

impl TaxeSurLesSalaires {
    pub fn taux_majores(&self, jour: Jour) -> R<&TauxMajores> {
        self.majores.iter().rev().find(|m| m.a_compter_du <= jour).ok_or_else(|| socle::refus!("Les taux majorés de la taxe sur les salaires ne sont pas dans le logiciel pour le {}.", jour.jj_mm_aaaa()))
    }

    pub fn sources(&self) -> impl Iterator<Item = &Fondement> {
        [&self.du_taux].into_iter()
    }
}

impl Calculs {
    /// LA TAXE SUR LES SALAIRES QUE LA GRAMMAIRE A LUE.
    pub fn formules_de_la_taxe_sur_les_salaires(&self) -> Vec<String> {
        let (t, euros, taux) = (&self.taxe_sur_les_salaires, socle::texte::euros, |t: Taux| socle::texte::virgule(t));
        let mut dites = vec![format!("[taxe sur les salaires] = {} % de toute la rémunération", taux(t.taux))];
        dites.extend(t.majores.iter().map(|m| {
            format!(
                "[taxe sur les salaires] à compter du {} : + {} % de {} à {} par an, + {} % au-delà de {}",
                m.a_compter_du.jj_mm_aaaa(),
                taux(m.premier.taux),
                euros(m.premier.au_dela),
                euros(m.second.au_dela),
                taux(m.second.taux),
                euros(m.second.au_dela)
            )
        }));
        dites
    }
}

fn mot(m: MotDeLaTaxe) -> Lu {
    Lu::Regle(Regle::DeLaTaxe(m))
}

impl Lecteur<'_> {
    pub(super) fn taxe_sur_les_salaires(&self, tranches: &[PremiereTranche]) -> R<TaxeSurLesSalaires> {
        let t = &self.mots.taxe_sur_les_salaires;
        let mut majores = Vec::new();
        for textes in t.taux_majores.values() {
            majores.push(self.taux_majores(textes)?);
        }
        majores.sort_by_key(|m| m.a_compter_du);
        let (taux, mut formules) = (self.taux_normal(&t.taux)?, Vec::new());
        self.limites_relevees(&t.limites, tranches, taux, &mut majores, &mut formules)?;
        Ok(TaxeSurLesSalaires { taux, majores, du_taux: t.taux.clone() })
    }

    fn d_une_phrase(&self, textes: &Fondement) -> R<Vec<Lu>> {
        Ok(textes.sources().iter().map(|s| self.lire(s)).collect::<R<Vec<_>>>()?.concat())
    }

    fn pas_de_la_taxe(&self, textes: &Fondement) -> socle::echec::Echec {
        match textes.sources().first() {
            Some(s) => self.faute(s, "elle ne dit pas la taxe sur les salaires"),
            None => socle::fichiers::absent("le texte de la taxe sur les salaires"),
        }
    }

    fn taux_normal(&self, textes: &Fondement) -> R<Taux> {
        match &self.d_une_phrase(textes)?[..] {
            [Lu::Mot(MotDeLaPaie::Remuneration), Lu::Regle(Regle::Effet(Effet::Assujetti)), taxe, Lu::Taux(taux)] if *taxe == mot(M::Taxe) => Ok(*taux),
            _ => Err(self.pas_de_la_taxe(textes)),
        }
    }

    fn taux_majores(&self, textes: &Fondement) -> R<TauxMajores> {
        use Lu::{Montant as Euros, Taux as Pourcent};
        let regle = |l: &Lu, r: Regle| *l == Lu::Regle(r);
        let remuneration = |l: &Lu| *l == Lu::Mot(MotDeLaPaie::Remuneration);
        // Le meme montant, dit une seconde fois pour un mois.
        let en_un_mois = |soit: &Lu, mois: &Lu| regle(soit, Regle::Vaut) && *mois == mot(M::ParMois);
        match &self.d_une_phrase(textes)?[..] {
            [r0, Lu::Jour(a_compter_du), titre, un, Pourcent(taux_1), r1, d1, Euros(de), an, s1, m1, Euros(_), et, limite, Euros(a), s2, m2, Euros(_), deux, Pourcent(taux_2), r2, d2, Euros(au_dela), s3, m3, Euros(_)]
                if [r0, r1, r2].into_iter().all(remuneration)
                    && *titre == mot(M::Taxe)
                    && *un == mot(M::PremierTauxMajore)
                    && *deux == mot(M::SecondTauxMajore)
                    && [d1, d2].into_iter().all(|d| regle(d, Regle::Depasse))
                    && regle(an, Regle::Annuel)
                    && regle(et, Regle::Et)
                    && regle(limite, Regle::DansLaLimiteDe)
                    && en_un_mois(s1, m1)
                    && en_un_mois(s2, m2)
                    && en_un_mois(s3, m3)
                    && a == au_dela =>
            {
                let (premier, second) = (TauxMajore { taux: *taux_1, au_dela: *de }, TauxMajore { taux: *taux_2, au_dela: *au_dela });
                Ok(TauxMajores { a_compter_du: *a_compter_du, premier, second, source: textes.clone() })
            }
            _ => Err(self.pas_de_la_taxe(textes)),
        }
    }
}
