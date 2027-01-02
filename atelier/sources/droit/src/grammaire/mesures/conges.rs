//! LES CONGES PAYES DE LA LOI : comment ils s'acquierent, quand leur periode commence, ce qu'ils paient.

use super::fin_de_contrat::{Fautes, ANNUEL, OUVRE_DROIT};
use super::{notion, AuMoinsLeMaintien, Rapport, ValeurLue, LORSQUE, NIE, REMUNERATION, SI};
use crate::grammaire::{Lecteur, Lu, Pour, Regle};
use crate::mots::TextesDesMajorationsDesConges;
use crate::permanents::CongesPayes;
use crate::source::Fondement;
use socle::date::{Duree, EnJours};
use socle::echec::R;
use socle::grandeurs::{JoursOuvrables, NombreDeMois, NonNul, Par, Taux};
use socle::valeur_de_texte::{Borne, FractionDeTexte, JourDUneAnnee, TempsDit};

mesures! {
    /// LES CONGES QU'UN MOIS DE TRAVAIL DONNE, et le plus qu'une annee en donne.
    pub struct AcquisitionDesConges {
        pub jours_par_mois: Par<JoursOuvrables, NombreDeMois>,
        pub maximum_annuel: Borne<JoursOuvrables>,
    }
    /// Le temps de travail qui vaut un mois.
    pub struct EquivalentDUnMois {
        pub jours: Duree<EnJours>,
    }
    pub struct PeriodeDeReference {
        pub debut: JourDUneAnnee,
    }
    /// CE QU'UN EMPLOYEUR AFFILIE A UNE CAISSE DE CONGES AJOUTE A L'ASSIETTE de ses contributions.
    pub struct MajorationsDesConges {
        pub droit_commun: Taux,
        pub apprentissage_d_un_intermittent: Taux,
    }
}

/// CE QUE LES CONGES PAIENT : une part de la remuneration, jamais moins que le maintien.
#[derive(Debug, Clone)]
pub struct IndemniteDeConges {
    pub part: FractionDeTexte,
    pub au_moins: AuMoinsLeMaintien,
}

#[derive(Debug, Clone)]
pub struct CongesDeLaLoi {
    pub acquisition: AcquisitionDesConges,
    pub equivalence: EquivalentDUnMois,
    pub periode_de_reference: PeriodeDeReference,
    pub indemnite: IndemniteDeConges,
}

impl EquivalentDUnMois {
    pub fn mois(&self, service: Duree<EnJours>) -> Option<NombreDeMois> {
        service.contient_de(self.jours).map(NombreDeMois::entiers)
    }
}

impl ValeurLue for JoursOuvrables {
    fn de(lu: &Lu) -> Option<JoursOuvrables> {
        match lu {
            Lu::JoursOuvrables(j) => Some(*j),
            Lu::Temps(TempsDit::JoursOuvrables(d)) => Some((*d).into()),
            _ => None,
        }
    }
}

impl<'a> Lecteur<'a> {
    pub(super) fn majorations_des_conges(&self, t: &TextesDesMajorationsDesConges, formules: &mut Vec<String>) -> R<MajorationsDesConges> {
        let droit_commun = self.selon(&t.droit_commun, &[notion("majorations")], formules, |x| x.posee(Rapport::Vaut))?;
        let sujets = [super::loi::taxe_d_apprentissage(), notion("contribution_supplementaire"), Lu::Pour(Pour::Intermittent)];
        let apprentissage_d_un_intermittent = self.selon(&t.apprentissage_d_un_intermittent, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        let source = Fondement::reunis(vec![&t.droit_commun, &t.apprentissage_d_un_intermittent]).ok_or_else(|| socle::fichiers::absent("le texte des majorations des congés"))?;
        Ok(MajorationsDesConges { droit_commun, apprentissage_d_un_intermittent, source })
    }

    pub(super) fn conges(&self, t: &CongesPayes, formules: &mut Vec<String>) -> R<CongesDeLaLoi> {
        let n = notion;
        let mut f = Fautes::default();
        let acquisition = f.note(self.acquisition_des_conges(&t.acquisition.source, formules));
        let textes = &t.equivalence.source;
        let equivalence = f.note(self.selon(textes, &[n("assimile"), n("travail_effectif"), n("conge"), Lu::Regle(Regle::Vaut)], formules, |x| {
            if x.posee::<Duree<socle::date::EnMois>>(Rapport::Vaut)? != Duree::UN_MOIS {
                return Err(x.faute("elle ne dit pas ce que vaut un mois"));
            }
            let jours = x.posee(Rapport::Vaut)?;
            // Le meme mois, en jours de travail.
            x.posee::<Duree<EnJours>>(Rapport::Vaut)?;
            Ok(EquivalentDUnMois { jours, source: textes.clone() })
        }));
        let textes = &t.periode_de_reference.source;
        let sujets = [n("defaut"), n("point_de_depart"), Lu::Regle(Regle::PrisEnCompte), n("droits"), n("conge")];
        let periode_de_reference = f.note(self.selon(textes, &sujets, formules, |x| Ok(PeriodeDeReference { debut: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let textes = &t.indemnisation.source;
        let sujets = [n("conge"), ANNUEL, OUVRE_DROIT, n("indemnite"), REMUNERATION, n("brut"), NIE, n("pouvoir"), Lu::Regle(Regle::InferieurA), SI, n("continuer_a_travailler")];
        let indemnite = f.note(self.selon(textes, &sujets, formules, |x| x.posee(Rapport::Vaut)).and_then(|part| Ok(IndemniteDeConges { part, au_moins: self.dite(textes, &sujets, textes.clone())? })));
        let textes = &t.indemnite_compensatrice.source;
        let sujets = [LORSQUE, n("contrat_de_travail"), n("rupture"), n("avant"), n("pouvoir"), n("conge"), n("droits"), NIE, n("indemnite_compensatrice"), n("indemnite")];
        let compensatrice = f.note(self.facon(textes, &sujets, formules));
        f.sinon((|| {
            compensatrice?;
            Some(CongesDeLaLoi { acquisition: acquisition?, equivalence: equivalence?, periode_de_reference: periode_de_reference?, indemnite: indemnite? })
        })())
    }

    fn acquisition_des_conges(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<AcquisitionDesConges> {
        let n = notion;
        let [par_mois, au_plus] = textes.sources()[..] else { return Err(socle::fichiers::absent("le texte de l'acquisition des congés")) };
        let de = |s: &crate::source::Source| Fondement::de(vec![s.clone()].into());
        let jours: JoursOuvrables = self.selon(&de(par_mois), &[n("avoir_droit"), n("conge"), n("mois"), n("travail_effectif")], formules, |x| x.posee(Rapport::Vaut))?;
        let maximum_annuel = self.selon(&de(au_plus), &[n("conge"), n("exigible"), n("pouvoir")], formules, |x| x.borne())?;
        Ok(AcquisitionDesConges { jours_par_mois: jours.par(NonNul::<NombreDeMois>::une()), maximum_annuel, source: textes.clone() })
    }
}
