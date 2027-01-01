//! LE MAINTIEN DE SALAIRE DE LA LOI : des quand, combien, et combien de temps.

use super::fin_de_contrat::{Fautes, DANS_LA_LIMITE_DE};
use super::{notion, Rapport, ValeurLue, LORSQUE, NIE, REMUNERATION, SI};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::{Lecteur, Lu, Regle};
use crate::maintien::{DureeDUneTranche, PartMaintenue, Tranche};
use crate::permanents::Maintien;
use crate::source::Fondement;
use socle::date::{Anciennete, Duree, EnJours, EnMois};
use socle::echec::R;
use socle::grandeurs::{Heures, Taux};
use socle::anciennetes::Anciennetes;
use socle::valeur_de_texte::{Borne, FractionDeTexte, Rang};

mesures! {
    pub struct AncienneteDuMaintien {
        pub anciennete: Anciennetes,
    }
    /// LES JOURS QUE LE MAINTIEN NE PAIE PAS.
    pub struct CarenceDeLaLoi {
        pub accident: Rang<EnJours>,
        pub autres_cas: Duree<EnJours>,
    }
    pub struct TrancheDeLaLoi {
        pub jours: Duree<EnJours>,
        pub taux: PartMaintenue,
    }
    /// CE QUE L'ANCIENNETE AJOUTE A CHAQUE TRANCHE.
    pub struct Allongement {
        pub au_dela_de: Duree<EnMois>,
        pub par_annees: Duree<EnMois>,
        pub jours: Duree<EnJours>,
        pub plafond: Duree<EnJours>,
    }
}

#[derive(Debug, Clone)]
pub struct MaintienDeLaLoi {
    pub droit: AncienneteDuMaintien,
    pub carence: CarenceDeLaLoi,
    pub tranches: Vec<TrancheDeLaLoi>,
    pub allongement: Allongement,
}

impl CarenceDeLaLoi {
    pub fn jours(&self, origine: crate::maintien::Origine) -> Duree<EnJours> {
        if origine.professionnelle() && origine != crate::maintien::Origine::Trajet { self.accident.duree().avant_ce_rang() } else { self.autres_cas }
    }
}

impl Allongement {
    pub fn allonger(&self, tranches: Vec<Tranche>, anciennete: Anciennete) -> R<Vec<Tranche>> {
        let au_dela = anciennete.ans_revolus().au_dela_de(self.au_dela_de.into());
        let bonus = self.jours.fois(au_dela.fois_entieres(self.par_annees.into())?);
        Ok(tranches
            .into_iter()
            .map(|mut t| {
                if let DureeDUneTranche::Jours(j) = t.duree {
                    t.duree = DureeDUneTranche::Jours(j.plus(bonus).min(self.plafond));
                }
                t
            })
            .collect())
    }
}

impl ValeurLue for PartMaintenue {
    fn de(lu: &Lu) -> Option<PartMaintenue> {
        <Taux as ValeurLue>::de(lu).map(PartMaintenue::Taux).or_else(|| <FractionDeTexte as ValeurLue>::de(lu).map(PartMaintenue::Fraction))
    }
}

impl Lecteur<'_> {
    /// Les mois ou les jours deja indemnises comptent.
    pub(super) fn durant_les_mois_d_avant(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<Duree<EnMois>> {
        let n = notion;
        let sujets = [
            n("periode_de_paie"), Lu::Regle(Regle::DesArrondis(MotDesArrondis::TenuCompte)), n("deja"), n("avant"), Lu::Regle(Regle::Consequence), SI, n("plusieurs_absences"), n("maladie"), n("accident"), n("indemnise"), n("indemnisation"), DANS_LA_LIMITE_DE,
        ];
        self.selon(textes, &sujets, formules, |x| {
            let (avant, de_ces): (Duree<EnMois>, Duree<EnMois>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            match avant == de_ces {
                true => Ok(avant),
                false => Err(x.faute("elle compte deux durées différentes")),
            }
        })
    }

    pub(super) fn maintien_de_salaire(&self, t: &Maintien, formules: &mut Vec<String>) -> R<MaintienDeLaLoi> {
        let n = notion;
        let mut f = Fautes::default();
        let (absence, accident, maladie) = (n("absence"), n("accident"), n("maladie"));
        let textes = &t.droit.source;
        let sujets = [
            LORSQUE, absence.clone(), n("incapacite"), maladie.clone(), accident.clone(), n("certificat_medical"), n("contre_visite"), n("indemnite_complementaire"), n("allocation_journaliere"), Lu::Regle(Regle::SousReserveQue), n("prise_en_charge"),
            n("soigne"), n("territoire_francais"), n("union_europeenne"), n("espace_economique_europeen"), Lu::Regle(Regle::Sauf), SI,
        ];
        let droit = f.note(self.selon(textes, &sujets, formules, |x| {
            let anciennete = Anciennetes::from(Borne::au_moins(x.posee::<Duree<EnMois>>(Rapport::Vaut)?));
            // Le delai pour justifier l'absence, que la personne verifie.
            x.posee::<Heures>(Rapport::Vaut)?;
            Ok(AncienneteDuMaintien { anciennete, source: textes.clone() })
        }));
        let textes = &t.carence.source;
        let sujets = [n("arret_de_travail"), n("indemnisation"), absence.clone(), SI, accident, n("maladie_professionnelle"), Lu::Regle(Regle::Sauf), n("accident_de_trajet"), Lu::Regle(Regle::DansLesAutresCas)];
        let carence = f.note(self.selon(textes, &sujets, formules, |x| Ok(CarenceDeLaLoi { accident: x.posee(Rapport::AuMoins)?, autres_cas: x.posee(Rapport::AuDela)?, source: textes.clone() })));
        let sujets = [n("indemnite_complementaire"), REMUNERATION];
        let mut continue_ = sujets.to_vec();
        continue_.extend([n("brut"), SI, n("continuer_a_travailler")]);
        let tranches: Vec<_> = t
            .tranches
            .iter()
            .zip([&continue_[..], &sujets[..]])
            .map(|(t, sujets)| f.note(self.selon(&t.source, sujets, formules, |x| Ok(TrancheDeLaLoi { jours: x.posee(Rapport::Vaut)?, taux: x.posee(Rapport::Vaut)?, source: t.source.clone() }))))
            .collect();
        let textes = &t.majoration.source;
        let sujets = [n("indemnisation"), n("augmentation"), n("anciennete"), n("pouvoir")];
        let allongement = f.note(self.selon(textes, &sujets, formules, |x| {
            Ok(Allongement { jours: x.posee(Rapport::Vaut)?, par_annees: x.posee(Rapport::Vaut)?, au_dela_de: x.posee(Rapport::AuDela)?, plafond: x.posee(Rapport::AuPlus)?, source: textes.clone() })
        }));
        let sans_reduction = [n("conge"), NIE, n("reduction"), REMUNERATION, n("compter"), n("indemnite"), n("assimile"), n("travail_effectif")];
        let deuil = f.note(self.facon(&t.deuil_d_un_enfant.source, &sans_reduction, formules));
        let subroge = [n("maintien"), REMUNERATION, n("subrogation"), n("droits"), n("indemnite_journaliere")];
        let subrogation = f.note(self.facon(&t.subrogation_du_deuil.source, &subroge, formules));
        // La loi en dit deux : la grammaire n'en lit pas d'autre.
        let deux = f.note(match (t.tranches.iter().count(), textes.sources().first()) {
            (2, _) => Ok(()),
            (_, Some(s)) => Err(self.faute(s, "elle allonge un autre nombre de tranches que deux")),
            (_, None) => Err(socle::fichiers::absent("le texte de la majoration du maintien")),
        });
        let tranches: Option<Vec<_>> = tranches.into_iter().collect();
        f.sinon((|| {
            (deux?, deuil?, subrogation?);
            Some(MaintienDeLaLoi { droit: droit?, carence: carence?, tranches: tranches?, allongement: allongement? })
        })())
    }
}
