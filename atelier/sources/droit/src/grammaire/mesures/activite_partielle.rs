//! L'ACTIVITE PARTIELLE : l'indemnite d'une heure chomee, ce que l'Etat en rembourse, et leurs minimums.

use super::loi::{LORSQUE, REMUNERATION};
use super::manieres::SI;
use super::{notion, FaconDeFaire, Fautes, Rapport, NIE};
use crate::grammaire::frais::{Fait, MotDesFrais};
use crate::grammaire::seuils::Effet;
use crate::grammaire::{Lecteur, Lu, MotDeLaPaie, Regle};
use crate::mots::TextesDeLActivitePartielle;
use crate::source::Fondement;
use socle::date::{Duree, EnJours, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, NonNul, Par, Taux};
use socle::valeur_de_texte::{Fois, Rang};

mesures! {
    /// L'INDEMNITE D'UNE HEURE CHOMEE ; `plafond` : tant de fois le SMIC.
    pub struct IndemniteDUneHeureChomee {
        pub taux: Taux,
        pub plafond: Fois,
        pub moyenne_des_primes: Duree<EnMois>,
    }
    /// CE QUE L'ETAT REMBOURSE de cette heure.
    pub struct RemboursementDeLEtat {
        pub taux: Taux,
    }
    /// LE MOINS QU'UNE HEURE CHOMEE DONNE, des ce jour.
    pub struct MinimumDUneHeureChomee {
        pub a_compter_du: Jour,
        pub montant: Montant,
    }
}

#[derive(Debug, Clone)]
pub struct ActivitePartielle {
    pub indemnite: IndemniteDUneHeureChomee,
    pub remboursement: RemboursementDeLEtat,
    minimums: [MinimumDUneHeureChomee; 2],
    minimums_du_remboursement: [MinimumDUneHeureChomee; 2],
    pub spectacle_annule: FaconDeFaire,
}

impl MinimumDUneHeureChomee {
    pub fn par_heure(&self) -> Par<Montant, Heures> {
        self.montant.par(NonNul::une())
    }
}

impl ActivitePartielle {
    /// Le minimum de ce jour ; `None` : avant le premier qu'un texte dit.
    pub fn minimum(&self, jour: Jour) -> Option<&MinimumDUneHeureChomee> {
        self.minimums.iter().rev().find(|m| m.a_compter_du <= jour)
    }

    pub fn minimum_du_remboursement(&self, jour: Jour) -> Option<&MinimumDUneHeureChomee> {
        self.minimums_du_remboursement.iter().rev().find(|m| m.a_compter_du <= jour)
    }
}

const SMIC_HORAIRE: Lu = Lu::Regle(Regle::LeSmicHoraire);

impl Lecteur<'_> {
    pub(super) fn activite_partielle(&self, t: &TextesDeLActivitePartielle, formules: &mut Vec<String>) -> R<ActivitePartielle> {
        let mut f = Fautes::default();
        let indemnite = f.note(self.indemnite_d_une_heure_chomee(t, formules));
        let remboursement = f.note(self.remboursement_de_l_etat(t, formules));
        let minimums = f.note(self.minimums_d_une_heure(t, formules));
        let spectacle_annule = f.note(self.spectacle_annule(t, formules));
        f.sinon((|| {
            let (indemnite, remboursement) = (indemnite?, remboursement?);
            let (minimums, minimums_du_remboursement) = minimums?;
            Some(ActivitePartielle { indemnite, remboursement, minimums, minimums_du_remboursement, spectacle_annule: spectacle_annule? })
        })())
    }

    fn indemnite_d_une_heure_chomee(&self, t: &TextesDeLActivitePartielle, formules: &mut Vec<String>) -> R<IndemniteDUneHeureChomee> {
        let n = notion;
        let (activite, indemnite, horaire) = (n("activite_partielle"), n("indemnite"), n("horaire"));
        let sujets = [activite.clone(), indemnite.clone(), horaire.clone(), REMUNERATION, n("brut"), n("indemnite_compensatrice_de_conges"), n("duree_legale"), LORSQUE, Lu::Regle(Regle::InferieurA), n("collectif"), n("contrat_de_travail")];
        let taux = self.selon(&t.indemnite, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        let plafond = self.selon(&t.plafond, &[REMUNERATION, Lu::Regle(Regle::PrisEnCompte), indemnite.clone(), horaire, SMIC_HORAIRE], formules, |x| x.posee(Rapport::AuPlus))?;
        let sujets = [
            REMUNERATION, Lu::Regle(Regle::Non), n("mensuel"), n("variable"), n("salaire_de_reference"), indemnite, n("allocation"), activite, n("compter"), n("moyenne"), n("mois_civil"), n("mois"), n("travaille"), SI, n("avant"),
        ];
        let moyenne_des_primes = self.selon(&t.moyenne_des_primes, &sujets, formules, |x| {
            let (au_cours_de, moins_de): (Duree<EnMois>, Duree<EnMois>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::InferieurA)?);
            let _premier_jour: Rang<EnJours> = x.posee(Rapport::Vaut)?;
            if au_cours_de != moins_de {
                return Err(x.faute("elle compte deux durées différentes"));
            }
            Ok(au_cours_de)
        })?;
        // Les heures du contrat comptent, au-dela meme de la duree legale ; ses deux nombres sont un exemple.
        let sujets = [n("heure"), n("indemnise"), n("heures_chomees"), n("contrat_de_travail"), n("hebdomadaire"), n("mois")];
        self.selon(&t.duree_du_contrat, &sujets, formules, |x| {
            let _exemple: (Heures, Heures) = (x.posee(Rapport::AuPlus)?, x.posee(Rapport::Vaut)?);
            Ok(())
        })?;
        let source = Fondement::reunis(vec![&t.indemnite, &t.duree_du_contrat, &t.plafond, &t.moyenne_des_primes]).ok_or_else(|| socle::fichiers::absent("le texte de l'activité partielle"))?;
        Ok(IndemniteDUneHeureChomee { taux, plafond, moyenne_des_primes, source })
    }

    fn remboursement_de_l_etat(&self, t: &TextesDeLActivitePartielle, formules: &mut Vec<String>) -> R<RemboursementDeLEtat> {
        let n = notion;
        let sujets = [n("horaire"), n("allocation"), n("activite_partielle"), n("chaque_salarie"), REMUNERATION, n("brut"), SMIC_HORAIRE];
        let taux = self.selon(&t.remboursement, &sujets, formules, |x| {
            let taux = x.posee(Rapport::Vaut)?;
            let _le_meme_plafond: Fois = x.posee(Rapport::AuPlus)?;
            Ok(taux)
        })?;
        Ok(RemboursementDeLEtat { taux, source: t.remboursement.clone() })
    }

    /// Une ligne du tableau de net-entreprises : son jour, son taux, et le minimum de metropole puis celui de Mayotte.
    fn minimum_du_tableau(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<MinimumDUneHeureChomee> {
        self.selon(textes, &[notion("mayotte")], formules, |x| {
            let a_compter_du = x.posee(Rapport::Vaut)?;
            let _: Taux = x.posee(Rapport::Vaut)?;
            let (en_metropole, a_mayotte): (Fois, Fois) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            if a_mayotte.nombre() >= en_metropole.nombre() {
                return Err(x.faute("elle ne dit pas le minimum de métropole, puis celui de Mayotte"));
            }
            Ok(MinimumDUneHeureChomee { a_compter_du, montant: Montant::UN_EURO * en_metropole.nombre(), source: textes.clone() })
        })
    }

    fn minimums_d_une_heure(&self, t: &TextesDeLActivitePartielle, formules: &mut Vec<String>) -> R<([MinimumDUneHeureChomee; 2], [MinimumDUneHeureChomee; 2])> {
        let n = notion;
        let du_jour = |textes: &Fondement, jour: &Fondement, a_compter_du: Jour, montant: Montant| {
            let source = Fondement::reunis(vec![textes, jour]).ok_or_else(|| socle::fichiers::absent("le minimum d'une heure d'activité partielle"))?;
            Ok::<_, socle::echec::Echec>(MinimumDUneHeureChomee { a_compter_du, montant, source })
        };
        let au_tableau = self.minimum_du_tableau(&t.minimum_au_tableau, formules)?;
        let releve = self.selon(&t.minimum_releve, &[Lu::Regle(Regle::CelleCi), n("pouvoir"), Lu::Mot(MotDeLaPaie::Plafond), n("heures_chomees")], formules, |x| {
            let (au_moins, au_plus): (Montant, Montant) = (x.posee(Rapport::AuMoins)?, x.posee(Rapport::AuPlus)?);
            if au_moins < au_plus { Ok(au_moins) } else { Err(x.faute("son minimum dépasse son maximum")) }
        })?;
        let sujets = [Lu::Regle(Regle::LeSmic), n("releve"), Lu::DesFrais(MotDesFrais::Fait(Fait::EnMetropole)), n("departement_d_outre_mer"), n("heure"), n("mayotte")];
        let jour = self.selon(&t.jour_du_minimum_releve, &sujets, formules, |x| {
            let jour = x.posee(Rapport::Vaut)?;
            let _smic: (Montant, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            Ok(jour)
        })?;
        let du_remboursement = self.minimum_du_tableau(&t.minimum_du_remboursement_au_tableau, formules)?;
        let sujets = [
            n("horaire"), n("pouvoir"), n("minimum"), NIE, LORSQUE, REMUNERATION, Lu::Regle(Regle::InferieurA), Lu::Regle(Regle::LeSmic), n("contrat_d_apprentissage"), n("contrat_de_professionnalisation"), n("journaliste"), n("champ_d_application"),
        ];
        let releve_du_remboursement = self.selon(&t.minimum_du_remboursement, &sujets, formules, |x| x.posee(Rapport::AuMoins))?;
        let sujets = [Lu::Regle(Regle::Effet(Effet::Assujetti)), n("demande"), n("indemnisation"), n("autorite_administrative"), n("heures_chomees")];
        let jour_du_remboursement = self.selon(&t.jour_du_minimum_du_remboursement, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        Ok((
            [au_tableau, du_jour(&t.minimum_releve, &t.jour_du_minimum_releve, jour, releve)?],
            [du_remboursement, du_jour(&t.minimum_du_remboursement, &t.jour_du_minimum_du_remboursement, jour_du_remboursement, releve_du_remboursement)?],
        ))
    }

    fn spectacle_annule(&self, t: &TextesDeLActivitePartielle, formules: &mut Vec<String>) -> R<FaconDeFaire> {
        let n = notion;
        self.facon(&t.spectacle_annule, &[SI, n("inexecution"), n("annulation"), n("un_tiers"), n("representation"), Lu::Regle(Regle::Sauf), n("force_majeure")], formules)?;
        let sujets = [
            n("rupture_anticipee"), n("contrat_de_travail"), n("duree_determinee"), n("initiative"), n("hors_des_cas"), n("faute_grave"), n("force_majeure"), n("inaptitude"), n("medecin_du_travail"), Lu::Regle(Regle::Effet(Effet::OuvreDroit)),
            n("dommages_et_interets"), Lu::Regle(Regle::AuMoinsEgale), REMUNERATION, n("expiration"), n("fin_de_contrat"),
        ];
        self.facon(&t.rupture_anticipee, &sujets, formules)?;
        let source = Fondement::reunis(vec![&t.spectacle_annule, &t.rupture_anticipee]).ok_or_else(|| socle::fichiers::absent("le texte d'un spectacle annulé"))?;
        Ok(FaconDeFaire { source })
    }
}
