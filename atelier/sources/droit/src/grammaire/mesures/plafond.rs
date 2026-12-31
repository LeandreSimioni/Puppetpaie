//! LE PLAFOND DE LA SECURITE SOCIALE : sa valeur horaire, et la limite que la prevoyance y prend.

use super::{notion, Rapport, REMUNERATION};
use crate::grammaire::{Lecteur, Lu, MotDeLaPaie, Regle};
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::mots::{TextesDeLaPrevoyance, TextesDuPlafondHoraire};
use crate::source::Fondement;
use socle::arrondi::{Arrondi, Unite};
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, NonNul, Par, Taux};
use socle::mois::Annee;
use socle::valeur_de_texte::Fois;

const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);
const ANNUEL: Lu = Lu::Regle(Regle::Annuel);

mesures! {
    /// LA VALEUR HORAIRE DU PLAFOND, tiree de sa valeur d'un mois.
    pub struct PlafondHoraire {
        pub fois_le_mois: Fois,
        pub heures_de_l_annee: NonNul<Heures>,
        pub arrondi: Arrondi,
    }
    /// LA LIMITE D'EXCLUSION des contributions de l'employeur a la prevoyance et a la sante.
    pub struct LimiteDeLaPrevoyance {
        pub du_plafond: Taux,
        pub de_la_remuneration: Taux,
        pub au_plus_du_plafond: Taux,
        pub arrondi: Arrondi,
    }
}

impl PlafondHoraire {
    pub fn du_mois(&self, mensuel: Montant) -> Par<Montant, Heures> {
        self.arrondi.de(self.fois_le_mois.le_montant(mensuel).par(self.heures_de_l_annee))
    }
}

impl LimiteDeLaPrevoyance {
    pub fn de(&self, plafond_annuel: Montant, remunerations: Montant) -> Montant {
        let part = |taux: Taux| self.arrondi.de(plafond_annuel.fois_taux(taux));
        (part(self.du_plafond) + remunerations.fois_taux(self.de_la_remuneration)).min(part(self.au_plus_du_plafond))
    }
}

impl Lecteur<'_> {
    pub(super) fn plafond_horaire(&self, t: &TextesDuPlafondHoraire, source: Fondement, formules: &mut Vec<String>) -> R<PlafondHoraire> {
        let n = notion;
        let fois_le_mois = self.selon(&t.valeur, &[PLAFOND, n("horaire"), n("mensuel"), Lu::Regle(Regle::Divise), n("heure"), ANNUEL], formules, |x| x.posee(Rapport::Vaut))?;
        let heures_de_l_annee = self.selon(&t.heures_de_l_annee, &[n("temps_partiel"), Lu::Regle(Regle::InferieurA), n("duree_du_travail"), ANNUEL, n("duree_legale"), Lu::Regle(Regle::Vaut), n("si_elle_est_plus_courte"), n("accord_collectif")], formules, |x| {
            NonNul::de(x.posee::<Heures>(Rapport::Vaut)?).ok_or_else(|| x.faute("rien ne se divise par zéro"))
        })?;
        let [de_l_arrondi] = self.sources_de(&t.arrondi)?;
        Ok(PlafondHoraire { fois_le_mois, heures_de_l_annee, arrondi: self.arrondi_dit(de_l_arrondi)?, source })
    }

    pub(super) fn limite_de_la_prevoyance(&self, t: &TextesDeLaPrevoyance, source: Fondement, formules: &mut Vec<String>) -> R<LimiteDeLaPrevoyance> {
        let n = notion;
        let sujets = [ANNUEL, n("prestation"), Lu::Regle(Regle::Colonne(crate::grammaire::ColonneDeTaux::Prevoyance)), n("exclu_du_calcul"), n("somme_des_deux_limites"), PLAFOND, REMUNERATION, n("soumis_a_cotisations")];
        let (du_plafond, de_la_remuneration): (Taux, Taux) = self.selon(&t.parts, &sujets, formules, |x| Ok((x.posee(Rapport::AuPlus)?, x.posee(Rapport::Vaut)?)))?;
        let au_plus_du_plafond: Taux = self.selon(&t.au_plus, &[Lu::Regle(Regle::Colonne(crate::grammaire::ColonneDeTaux::Total)), n("pouvoir"), ANNUEL, PLAFOND], formules, |x| x.posee(Rapport::AuPlus))?;

        let (plafond, annee) = self.selon(&t.plafond_de_l_exemple, &[REMUNERATION, PLAFOND, Lu::Regle(Regle::Vaut)], formules, |x| {
            let _: Fois = x.posee(Rapport::InferieurA)?;
            let (limite, part): (Taux, Taux) = (x.posee(Rapport::AuPlus)?, x.posee(Rapport::Vaut)?);
            let (plafond, donne, annee): (Montant, Montant, Annee) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            match limite == part && plafond.fois_taux(part) == donne {
                true => Ok((plafond, annee)),
                false => Err(x.faute("son exemple ne donne pas ce qu'il écrit")),
            }
        })?;
        let (part, somme) = self.selon(&t.exemple_des_parts, &[PLAFOND, REMUNERATION], formules, |x| {
            let (du_mot, part): (Taux, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            let (de_l_autre, reste, somme): (Taux, Montant, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            match du_mot == du_plafond && de_l_autre == de_la_remuneration && part + reste == somme {
                true => Ok((part, somme)),
                false => Err(x.faute("son exemple ne suit pas la règle")),
            }
        })?;
        let maximum = self.selon(&t.exemple_du_maximum, &[Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::CeMontant)), PLAFOND, n("limite_d_exclusion")], formules, |x| {
            let (taux, maximum, de): (Taux, Montant, Annee) = (x.posee(Rapport::InferieurA)?, x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            let (en, retenue): (Annee, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            match taux == au_plus_du_plafond && de == annee && en == annee && retenue == somme {
                true => Ok(maximum),
                false => Err(x.faute("son exemple ne suit pas la règle")),
            }
        })?;
        let [de_l_exemple] = self.sources_de(&t.exemple_des_parts)?;
        let montres = [(plafond.fois_taux(du_plafond), part), (plafond.fois_taux(au_plus_du_plafond), maximum)];
        let arrondi = self.arrondi_montre(de_l_exemple, Unite::Entier, &montres)?;
        Ok(LimiteDeLaPrevoyance { du_plafond, de_la_remuneration, au_plus_du_plafond, arrondi, source })
    }
}
