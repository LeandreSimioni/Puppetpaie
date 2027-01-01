//! LES VALEURS QU'UN TEXTE FIXE DES UN JOUR : le SMIC, les plafonds de la Securite sociale.

use super::{notion, Rapport};
use crate::grammaire::frais::{Fait, MotDesFrais};
use crate::grammaire::{Lecteur, Lu, MotCalcule, MotDeLaPaie, Regle};
use crate::mots::TextesDesValeursDatees;
use crate::source::Fondement;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, Montant, NonNul, Par, PlafondDeLaSecuriteSociale, Smic};
use socle::mois::Annee;
use socle::valeur_de_texte::Fois;

/// UNE VALEUR, le jour ou elle commence, et le texte qui dit les deux.
#[derive(Debug, Clone)]
pub struct ValeurDatee<V> {
    pub a_compter_du: Jour,
    pub valeur: V,
    pub source: Fondement,
}

impl<V> ValeurDatee<V> {
    /// Elle, si elle vaut ce jour-la.
    pub fn au(&self, jour: &Jour) -> Option<&V> {
        (self.a_compter_du <= *jour).then_some(&self.valeur)
    }
}

/// LES VALEURS QUI SE SUIVENT, de la plus ancienne a la plus recente.
#[derive(Debug, Clone)]
pub struct ValeursDatees<V>(Vec<ValeurDatee<V>>);

impl<V> ValeursDatees<V> {
    /// La valeur de ce jour ; `None` : avant la premiere qu'un texte dit.
    pub fn au(&self, jour: &Jour) -> Option<&ValeurDatee<V>> {
        self.0.iter().rev().find(|v| v.a_compter_du <= *jour)
    }

    pub fn toutes(&self) -> &[ValeurDatee<V>] {
        &self.0
    }

    pub fn jours(&self) -> impl Iterator<Item = Jour> + '_ {
        self.0.iter().map(|v| v.a_compter_du)
    }

    /// A-t-elle change apres `depuis`, et au plus tard ce jour ? La premiere n'est pas un changement.
    pub fn a_change(&self, depuis: &Jour, jour: &Jour) -> bool {
        self.jours().skip(1).any(|j| *depuis < j && j <= *jour)
    }
}

/// LE SMIC HORAIRE ET LES DEUX PLAFONDS, tels que leurs textes les relevent.
#[derive(Debug, Clone)]
pub struct Relevements {
    pub smic: ValeursDatees<Par<Smic, Heures>>,
    pub plafond_mensuel: ValeursDatees<PlafondDeLaSecuriteSociale>,
    pub plafond_journalier: ValeursDatees<Par<PlafondDeLaSecuriteSociale, Jours>>,
}

const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);

impl Lecteur<'_> {
    /// Des valeurs qui se suivent, et dont la premiere vaut deja au premier jour du bareme.
    pub(super) fn suite<V>(&self, valeurs: Vec<ValeurDatee<V>>) -> R<ValeursDatees<V>> {
        let fausse = |v: &ValeurDatee<V>, quoi| match v.source.sources().first() {
            Some(s) => Err(self.faute(s, quoi)),
            None => Err(socle::fichiers::absent("le texte d'une valeur datée")),
        };
        let premiere = valeurs.first().ok_or_else(|| socle::fichiers::absent("la première valeur d'une suite"))?;
        if premiere.a_compter_du > crate::forme_bareme::debut_du_bareme()? {
            return fausse(premiere, "elle commence après le barème, et rien ne dit la valeur d'avant");
        }
        match valeurs.windows(2).find(|deux| deux[0].a_compter_du >= deux[1].a_compter_du) {
            Some(deux) => fausse(&deux[1], "elle commence avant la valeur qu'elle remplace"),
            None => Ok(ValeursDatees(valeurs)),
        }
    }

    /// Une ligne de la table des parametres du BOSS : sa valeur, son premier jour et son dernier.
    fn ligne_du_boss(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<(ValeurDatee<Montant>, Jour)> {
        self.selon(textes, sujets, formules, |x| {
            let (valeur, a_compter_du, fin): (Fois, Jour, Jour) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            Ok((ValeurDatee { a_compter_du, valeur: Montant::UN_EURO * valeur.nombre(), source: textes.clone() }, fin))
        })
    }

    /// Le texte suivant commence le lendemain du dernier jour de cette ligne.
    fn jusqu_au_suivant<V>(&self, textes: &Fondement, fin: Jour, suivantes: &[ValeurDatee<V>]) -> R<()> {
        let suit = match suivantes.first() {
            Some(s) => s.a_compter_du == fin.lendemain()?,
            None => false,
        };
        match textes.sources().first() {
            Some(s) if !suit => Err(self.faute(s, "aucun texte ne dit la valeur du lendemain de son dernier jour")),
            _ => Ok(()),
        }
    }

    fn smic(&self, t: &TextesDesValeursDatees, formules: &mut Vec<String>) -> R<ValeursDatees<Par<Smic, Heures>>> {
        let sujets = [Lu::Regle(Regle::LeSmic), notion("releve"), Lu::DesFrais(MotDesFrais::Fait(Fait::EnMetropole)), notion("departement_d_outre_mer"), notion("heure")];
        let releves = t.smic.iter().map(|textes| {
            self.selon(textes, &sujets, formules, |x| {
                let (a_compter_du, montant): (Jour, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                Ok(ValeurDatee { a_compter_du, valeur: montant, source: textes.clone() })
            })
        });
        let releves = releves.collect::<R<Vec<_>>>()?;
        let (premiere, fin) = self.ligne_du_boss(&t.smic_du_boss, &[Lu::Regle(Regle::LeSmicHoraire)], formules)?;
        self.jusqu_au_suivant(&t.smic_du_boss, fin, &releves)?;
        let par_heure = |v: ValeurDatee<Montant>| ValeurDatee { a_compter_du: v.a_compter_du, valeur: Smic::dit(v.valeur).par(NonNul::une()), source: v.source };
        self.suite(std::iter::once(premiere).chain(releves).map(par_heure).collect())
    }

    /// Le plafond d'un arrete, celui d'un mois ou celui d'un jour.
    fn plafond_d_un_arrete(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<ValeurDatee<Montant>> {
        self.selon(textes, &[PLAFOND, notion("mensuel"), notion("quotidienne")], formules, |x| {
            let (valeur, a_compter_du): (Montant, Jour) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            Ok(ValeurDatee { a_compter_du, valeur, source: textes.clone() })
        })
    }

    pub(super) fn relevements(&self, t: &TextesDesValeursDatees, formules: &mut Vec<String>) -> R<Relevements> {
        let smic = self.smic(t, formules)?;
        let par_mois = t.plafonds.iter().map(|p| self.plafond_d_un_arrete(&p.mensuel, formules)).collect::<R<Vec<_>>>()?;
        let par_jour = t.plafonds.iter().map(|p| self.plafond_d_un_arrete(&p.journalier, formules)).collect::<R<Vec<_>>>()?;
        let (mensuel, fin) = self.ligne_du_boss(&t.plafond_du_boss, &[PLAFOND, notion("mensuel")], formules)?;
        self.jusqu_au_suivant(&t.plafond_du_boss, fin, &par_mois)?;
        let sujets = [notion("tranche"), Lu::Calcule(MotCalcule::Tranche1), PLAFOND, notion("quotidienne")];
        let journalier = self.selon(&t.plafond_journalier_d_audiens, &sujets, formules, |x| {
            let (annee, valeur): (Annee, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            Ok(ValeurDatee { a_compter_du: annee.premier_jour(), valeur, source: t.plafond_journalier_d_audiens.clone() })
        })?;
        // Le plafond du mois et celui du jour se relevent ensemble.
        let a_part = par_mois.iter().zip(&par_jour).find(|(m, j)| m.a_compter_du != j.a_compter_du).map(|(_, j)| &j.source);
        let orphelin = a_part.or_else(|| par_jour.first().filter(|j| mensuel.a_compter_du != journalier.a_compter_du || j.a_compter_du <= journalier.a_compter_du).map(|j| &j.source));
        if let Some(s) = orphelin.and_then(|f| f.sources().first().copied()) {
            return Err(self.faute(s, "le plafond du jour et celui du mois ne commencent pas ensemble"));
        }
        let d_un_jour = |v: ValeurDatee<Montant>| ValeurDatee { a_compter_du: v.a_compter_du, valeur: PlafondDeLaSecuriteSociale::dit(v.valeur).par(NonNul::une()), source: v.source };
        let d_un_mois = |v: ValeurDatee<Montant>| ValeurDatee { a_compter_du: v.a_compter_du, valeur: PlafondDeLaSecuriteSociale::dit(v.valeur), source: v.source };
        Ok(Relevements {
            smic,
            plafond_mensuel: self.suite(std::iter::once(mensuel).chain(par_mois).map(d_un_mois).collect())?,
            plafond_journalier: self.suite(std::iter::once(journalier).chain(par_jour).map(d_un_jour).collect())?,
        })
    }
}
