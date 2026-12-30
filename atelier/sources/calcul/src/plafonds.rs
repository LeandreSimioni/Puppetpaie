use droit::grammaire::Calcul;
use droit::plafond::{AssiettesPlafonnees, RemunerationsRegularisees};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Jours, Montant, Par};

use crate::entrees::{DejaDansLeMois, Entrees};

pub(crate) fn plafonnees(e: &Entrees, cotisations: Montant, brut_csg: Montant) -> R<AssiettesPlafonnees> {
    droit::plafond::assiettes_plafonnees(RemunerationsRegularisees { cotisations, brut: brut_csg }, e.plafond_urssaf, &e.plafonnement)
}

pub(crate) struct Journalier<'a> {
    jours: Jours,
    limite: Option<(Montant, &'a DejaDansLeMois)>,
}

impl<'a> Journalier<'a> {
    pub fn de(e: &'a Entrees) -> Journalier<'a> {
        let bar = e.bareme;
        let limite = match bar.limite_du_plafond_journalier.as_ref().map(|l| l.dans_la_limite_du).filter(|_| !e.nature.mensuelle()) {
            Some(droit::forme_bareme::PlafondQuiLimite::PlafondMensuel) => {
                Some((bar.plafond_securite_sociale.mensuel(), &e.deja_dans_le_mois))
            }
            None => None,
        };
        Journalier { jours: e.jours, limite }
    }

    fn jusqu_a(&self, p: Par<Montant, Jours>, n: Coefficient, deja: fn(&DejaDansLeMois) -> Montant) -> Montant {
        let du_contrat = (p * self.jours).au_centime() * n;
        match self.limite {
            Some((mensuel, d)) => du_contrat.min(Montant::ZERO.max(mensuel * n - deja(d))),
            None => du_contrat,
        }
    }

    pub fn part(&self, calcul: &Calcul, remuneration: Montant, p: Par<Montant, Jours>, deja: fn(&DejaDansLeMois) -> Montant) -> Montant {
        calcul.de(remuneration, &|n| match n == Coefficient::UN {
            true => self.jusqu_a(p, n, |d| d.t1),
            false => self.jusqu_a(p, n, deja),
        })
    }
}
