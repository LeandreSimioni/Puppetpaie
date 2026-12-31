//! LA TAXE SUR LES SALAIRES : son taux, ses taux majores, sa franchise et sa decote.

use super::seuils::Effet;
use super::{Calculs, Lecteur, Lu, MotDeLaPaie, Regle};
use crate::source::Fondement;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};
use socle::valeur_de_texte::FractionDeTexte;

/// UN MOT DE LA TAXE SUR LES SALAIRES.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MotDeLaTaxe {
    Taxe,
    PremierTauxMajore,
    SecondTauxMajore,
    ParMois,
    CeMontant,
    Decote,
    Egale,
    Quarts,
    DifferenceEntre,
}

use MotDeLaTaxe as M;

pub(super) const REGLES_DE_LA_TAXE: &[(MotDeLaTaxe, &[&str])] = &[
    (M::Taxe, &["taxe", "impôt exigible"]),
    (M::PremierTauxMajore, &["1er taux majoré"]),
    (M::SecondTauxMajore, &["2ème taux majoré"]),
    (M::ParMois, &["mensuellement"]),
    (M::CeMontant, &["ce montant"]),
    (M::Decote, &["décote"]),
    (M::Egale, &["égale aux"]),
    (M::Quarts, &["quarts"]),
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

/// L'ABATTEMENT DES ASSOCIATIONS A COMPTER D'UN JOUR.
#[derive(Debug, Clone)]
pub struct AbattementDesAssociations {
    pub(super) a_compter_du: Jour,
    pub montant: Montant,
    pub source: Fondement,
}

/// CE QUE DEVIENT LA TAXE D'UNE ANNEE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allegement {
    Franchise,
    Decote(Montant),
    Aucun,
}

/// LA TAXE SUR LES SALAIRES QUE SES PHRASES DISENT.
#[derive(Debug, Clone)]
pub struct TaxeSurLesSalaires {
    pub taux: Taux,
    majores: Vec<TauxMajores>,
    abattements: Vec<AbattementDesAssociations>,
    pub franchise: Montant,
    pub limite_de_la_decote: Montant,
    pub part_de_la_decote: FractionDeTexte,
    du_taux: Fondement,
    des_allegements: Fondement,
}

impl TaxeSurLesSalaires {
    pub fn taux_majores(&self, jour: Jour) -> R<&TauxMajores> {
        self.majores.iter().rev().find(|m| m.a_compter_du <= jour).ok_or_else(|| socle::refus!("Les taux majorés de la taxe sur les salaires ne sont pas dans le logiciel pour le {}.", jour.jj_mm_aaaa()))
    }

    pub fn abattement(&self, jour: Jour) -> R<&AbattementDesAssociations> {
        self.abattements.iter().rev().find(|a| a.a_compter_du <= jour).ok_or_else(|| socle::refus!("L'abattement des associations sur la taxe sur les salaires n'est pas dans le logiciel pour le {}.", jour.jj_mm_aaaa()))
    }

    /// Franchise, decote ou rien, pour ce montant annuel de la taxe.
    pub fn allegement(&self, taxe: Montant) -> Allegement {
        if taxe <= self.franchise {
            Allegement::Franchise
        } else if taxe <= self.limite_de_la_decote {
            Allegement::Decote(self.part_de_la_decote.de(self.limite_de_la_decote - taxe))
        } else {
            Allegement::Aucun
        }
    }

    pub fn sources(&self) -> impl Iterator<Item = &Fondement> {
        [&self.du_taux, &self.des_allegements].into_iter()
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
        dites.extend(t.abattements.iter().map(|a| format!("[abattement des associations] à compter du {} : {}", a.a_compter_du.jj_mm_aaaa(), euros(a.montant))));
        dites.push(format!("SI [taxe de l'année] jusqu'à {} ALORS [rien à payer]", euros(t.franchise)));
        dites.push(format!("SINON SI [taxe de l'année] jusqu'à {0} ALORS [décote] = {1} × ({0} − [taxe de l'année])", euros(t.limite_de_la_decote), t.part_de_la_decote));
        dites
    }
}

fn mot(m: MotDeLaTaxe) -> Lu {
    Lu::Regle(Regle::DeLaTaxe(m))
}

impl Lecteur<'_> {
    pub(super) fn taxe_sur_les_salaires(&self) -> R<TaxeSurLesSalaires> {
        let t = &self.mots.taxe_sur_les_salaires;
        let mut majores = Vec::new();
        for textes in t.taux_majores.values() {
            majores.push(self.taux_majores(textes)?);
        }
        majores.sort_by_key(|m| m.a_compter_du);
        let (taux, mut formules) = (self.taux_normal(&t.taux)?, Vec::new());
        let mut tranches = Vec::new();
        for textes in t.premieres_tranches.values() {
            tranches.push(self.premiere_tranche(textes, &mut formules)?);
        }
        self.limites_relevees(&t.limites, &tranches, taux, &mut majores, &mut formules)?;
        let abattements = self.abattements(&t.abattement, &tranches, &mut formules)?;
        let (franchise, limite_de_la_decote, part_de_la_decote) = self.allegements(&t.allegements)?;
        Ok(TaxeSurLesSalaires { taux, majores, abattements, franchise, limite_de_la_decote, part_de_la_decote, du_taux: t.taux.clone(), des_allegements: t.allegements.clone() })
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

    /// La franchise, la limite de la decote et sa part.
    fn allegements(&self, textes: &Fondement) -> R<(Montant, Montant, FractionDeTexte)> {
        use Lu::Montant as Euros;
        let lus = self.d_une_phrase(textes)?;
        let faute = || self.pas_de_la_taxe(textes);
        let [Euros(franchise), Euros(de), Euros(limite), Euros(moins)] = lus.iter().filter(|l| matches!(l, Euros(_))).collect::<Vec<_>>()[..] else { return Err(faute()) };
        let trois = lus.iter().find_map(|l| if let Lu::Nombre(n) = l { Some(*n) } else { None }).ok_or_else(faute)?;
        let r = Lu::Regle;
        let dit = [
            mot(M::Taxe),
            r(Regle::Nie),
            r(Regle::Lorsque),
            r(Regle::Annuel),
            r(Regle::DansLaLimiteDe),
            Euros(*franchise),
            r(Regle::Lorsque),
            mot(M::CeMontant),
            r(Regle::AuDelaDe),
            Euros(*de),
            r(Regle::DansLaLimiteDe),
            Euros(*limite),
            mot(M::Taxe),
            mot(M::Decote),
            mot(M::Egale),
            Lu::Nombre(trois),
            mot(M::Quarts),
            mot(M::DifferenceEntre),
            Euros(*moins),
            r(Regle::Et),
            mot(M::CeMontant),
        ];
        if lus != dit || franchise != de || limite != moins {
            return Err(faute());
        }
        let part = FractionDeTexte::quarts(trois).ok_or_else(faute)?;
        Ok((*franchise, *limite, part))
    }
}
