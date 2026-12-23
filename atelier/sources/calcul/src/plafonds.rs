//! LES PLAFONDS D'UNE PAIE : ses tranches sous le plafond de la securite sociale, et celles d'un intermittent, au jour.

use droit::plafond::{AssiettesPlafonnees, RemunerationsRegularisees};
use socle::echec::{Echec, R};
use socle::grandeurs::{Coefficient, Jours, Montant, MontantUnitaire};

use crate::entrees::{DejaDansLeMois, Entrees};

/// Le bareme de l'annee n'a pas la case `nom`, que le calcul lit.
pub(crate) fn plafond_de_l_annee_manque(nom: &str) -> Echec {
    socle::fichiers::absent(nom)
}

/// LES ASSIETTES PLAFONNEES de la paie `e` (`droit::plafond::assiettes_plafonnees`, le seul endroit ou elles se
/// calculent), pour les cotisations qui s'assoient sur `cotisations` et la CSG qui s'assoit sur `brut_csg` :
/// regularisees sur l'annee civile pour une paie qui se regularise (`Entrees::plafonnement`).
pub(crate) fn plafonnees(e: &Entrees, cotisations: Montant, brut_csg: Montant) -> AssiettesPlafonnees {
    let limite_csg = e.bareme.limite_abattement_csg.plafonds;
    droit::plafond::assiettes_plafonnees(RemunerationsRegularisees { cotisations, brut: brut_csg }, e.plafond_urssaf, limite_csg, &e.bareme.tranches_du_plafond, &e.plafonnement)
}

/// La tranche 1 journaliere du contrat : le plafond journalier par jour du contrat, dans la limite que le bareme de
/// l'annee dit (`limite_du_plafond_journalier` : en 2026, « dans la limite du plafond mensuel », Audiens, Parametres),
/// pour le mois civil, tous les contrats d'intermittent du salarie confondus : ce que les contrats precedents du meme
/// mois (`DejaDansLeMois`, dans l'ordre de la saisie) ont REELLEMENT cotise dans chaque tranche se deduit du plafond
/// mensuel de cette tranche (un plafond pour la tranche 1, huit pour les tranches 1 et 2, quatre pour l'Apec et la
/// tranche B), et ce contrat prend le reste, dans la limite de ses propres plafonds journaliers. Ainsi, dans le mois,
/// la tranche 1 ne depasse pas le plafond mensuel et rien n'echappe a la tranche 2 sous huit plafonds. Ce que
/// « mensuel » couvre, le texte ne le dit pas : la lecture et son INFERENCE sont ecrites dans la note de
/// `limite_du_plafond_journalier` du bareme 2026. Une paie d'intermittent est celle d'un contrat dans un mois civil
/// (le contrat borne au mois, dont `droit::plafond::pour_paie` tire le plafond) : un contrat a
/// cheval sur deux mois a une paie par mois, chacune sous le plafond mensuel de son mois.
/// Un salarie au mois n'a pas de tranche journaliere.
pub(crate) struct Journalier<'a> {
    jours: Jours,
    /// Le plafond mensuel, et ce que le mois y a deja cotise ; `None` : rien ne limite les plafonds journaliers.
    limite: Option<(Montant, &'a DejaDansLeMois)>,
}

impl<'a> Journalier<'a> {
    pub fn de(e: &'a Entrees) -> R<Journalier<'a>> {
        let bar = e.bareme;
        let limite = match bar.limite_du_plafond_journalier.as_ref().map(|l| l.dans_la_limite_du).filter(|_| !e.nature.mensuelle()) {
            Some(droit::forme_bareme::PlafondQuiLimite::PlafondMensuel) => {
                Some((bar.plafond_securite_sociale.as_ref().ok_or_else(|| plafond_de_l_annee_manque("plafond_securite_sociale"))?.mensuel, &e.deja_dans_le_mois))
            }
            None => None,
        };
        Ok(Journalier { jours: e.jours, limite })
    }

    /// Le montant que ce contrat peut cotiser jusqu'a `n` plafonds : `n` fois ses plafonds journaliers `p`, dans la limite
    /// de ce que le mois laisse (`deja` : ce que les contrats precedents y ont cotise).
    pub fn jusqu_a(&self, p: MontantUnitaire, n: Option<Coefficient>, deja: fn(&DejaDansLeMois) -> Montant) -> Montant {
        let fois = |m: Montant| match n {
            Some(n) => m * n,
            None => m,
        };
        let du_contrat = fois((self.jours * p).au_centime());
        match self.limite {
            Some((mensuel, d)) => du_contrat.min(Montant::ZERO.max(fois(mensuel) - deja(d))),
            None => du_contrat,
        }
    }

    pub fn t1(&self, p: MontantUnitaire) -> Montant {
        self.jusqu_a(p, None, |d| d.t1)
    }
}
