use droit::grammaire::mesures::DansLaLimite;
use droit::grammaire::Calcul;
use droit::plafond::{AssiettesPlafonnees, RemunerationsRegularisees};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Jours, Montant, Par, PlafondDeLaSecuriteSociale};

use crate::entrees::{DejaDansLeMois, Entrees};

pub(crate) fn plafonnees(e: &Entrees, cotisations: Montant, qui_s_abat: Montant) -> R<AssiettesPlafonnees> {
    droit::plafond::assiettes_plafonnees(RemunerationsRegularisees { cotisations, qui_s_abat }, e.plafond_urssaf, &e.plafonnement)
}

pub(crate) struct Journalier<'a> {
    jours: Jours,
    limite: Option<(PlafondDeLaSecuriteSociale, &'a DejaDansLeMois, DansLaLimite)>,
}

impl<'a> Journalier<'a> {
    pub fn de(e: &'a Entrees) -> R<Journalier<'a>> {
        let bar = e.bareme;
        let calculs = droit::grammaire::calculs()?;
        let dite = calculs.mesures.manieres.plafond_du_mois_d_un_intermittent.au(&bar.annee.premier_jour()).filter(|_| !e.nature.mensuelle());
        let limite = dite.map(|dite| (bar.plafond_securite_sociale.mensuel(), &e.deja_dans_le_mois, dite.clone()));
        Ok(Journalier { jours: e.jours, limite })
    }

    fn jusqu_a(&self, p: Par<PlafondDeLaSecuriteSociale, Jours>, n: Coefficient, deja: fn(&DejaDansLeMois) -> Montant) -> Montant {
        let du_contrat = (p * self.jours).au_centime().montant() * n;
        match &self.limite {
            Some((mensuel, d, dit)) => du_contrat.min(dit.reste(mensuel.montant() * n, deja(d))),
            None => du_contrat,
        }
    }

    pub fn part(&self, calcul: &Calcul, remuneration: Montant, p: Par<PlafondDeLaSecuriteSociale, Jours>, deja: fn(&DejaDansLeMois) -> Montant) -> Montant {
        calcul.de(remuneration, &|n| match n == Coefficient::UN {
            true => self.jusqu_a(p, n, |d| d.t1),
            false => self.jusqu_a(p, n, deja),
        })
    }
}
