//! LES HEURES EN PLUS DE LA LOI : la pause du jour, les majorations, ce que les heures reduisent et ce que l'impot en laisse.

use super::fin_de_contrat::{Fautes, ANNUEL, PLAFOND, VAUT};
use super::operations::{CsgDesHeuresExonerees, ReduiteDeLaCsgDeductible};
use super::{notion, Rapport, ValeurLue, LORSQUE, REMUNERATION};
use crate::fonde::Fonde;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::{Cas, Lecteur, Lu, Regle};
use crate::permanents::{PalierHebdomadaire, TextesDesHeuresEnPlus};
use crate::source::Fondement;
use socle::arrondi::{Arrondi, Unite, Vers};
use socle::date::Jour;
use socle::echec::R;
use socle::forme::AuMoinsUn;
use socle::grandeurs::{Effectif, Heures, HeuresSupplementaires, Minutes, Montant, NonNul, Par, Taux};
use socle::mois::Mois;
use socle::valeur_de_texte::{Borne, FractionDeTexte, MajorationDeSalaire, TempsDit};

mesures! {
    pub struct PauseDuJour {
        pub des: Borne<Heures>,
        pub duree: Minutes,
    }
    pub struct PremieresHeuresSupplementaires {
        pub heures: HeuresSupplementaires,
        pub majoration: MajorationDeSalaire,
    }
    pub struct HeuresSuivantes {
        pub majoration: MajorationDeSalaire,
    }
    /// La part du contrat que les heures complementaires peuvent atteindre sans accord.
    pub struct PlafondSansAccord {
        pub part: FractionDeTexte,
    }
    pub struct PalierComplementaire {
        pub jusqu_au: FractionDeTexte,
        pub majoration: MajorationDeSalaire,
    }
    pub struct ReductionSalariale {
        pub taux_maximum: Taux,
    }
    pub struct DeductionParHeure {
        pub montant: Par<Montant, HeuresSupplementaires>,
    }
    pub struct ExonerationDeLImpot {
        pub limite_annuelle: Montant,
    }
}

#[derive(Debug, Clone)]
pub struct HeuresEnPlusDeLaLoi {
    pub pause_du_jour: PauseDuJour,
    pub par_semaine: super::FaconDeFaire,
    pub premieres: PremieresHeuresSupplementaires,
    pub suivantes: HeuresSuivantes,
    pub plafond_sans_accord: PlafondSansAccord,
    /// Le dernier vaut au-dela de sa part du contrat.
    pub paliers_complementaires: AuMoinsUn<PalierComplementaire>,
    pub reduction_salariale: ReductionSalariale,
    pub deduction_sous_le_seuil: DeductionParHeure,
    pub deduction_au_seuil: DeductionParHeure,
    pub seuil_de_la_deduction: Borne<Effectif>,
    pub exoneration_de_l_impot: ExonerationDeLImpot,
    pub net_exonere: ReduiteDeLaCsgDeductible,
    pub csg_des_heures_exonerees: CsgDesHeuresExonerees,
}

impl HeuresEnPlusDeLaLoi {
    pub fn paliers(&self) -> [PalierHebdomadaire; 2] {
        [
            PalierHebdomadaire { heures: Some(self.premieres.heures), majoration: Fonde::de(self.premieres.majoration, &self.premieres.source) },
            PalierHebdomadaire { heures: None, majoration: Fonde::de(self.suivantes.majoration, &self.suivantes.source) },
        ]
    }

    pub fn textes_de_la_deduction(&self) -> Fondement {
        let deductions = [&self.deduction_sous_le_seuil, &self.deduction_au_seuil];
        Fondement::de(deductions.into_iter().flat_map(|d| d.source.sources()).cloned().collect())
    }
}

impl ValeurLue for MajorationDeSalaire {
    fn de(lu: &Lu) -> Option<MajorationDeSalaire> {
        <Taux as ValeurLue>::de(lu).map(MajorationDeSalaire::dite)
    }
}

impl ValeurLue for Minutes {
    fn de(lu: &Lu) -> Option<Minutes> {
        if let Lu::Temps(TempsDit::Minutes(m)) = lu { Some(*m) } else { None }
    }
}

impl ValeurLue for HeuresSupplementaires {
    fn de(lu: &Lu) -> Option<HeuresSupplementaires> {
        <Heures as ValeurLue>::de(lu).map(HeuresSupplementaires::dites)
    }
}

const PAR_SEMAINE: &str = "hebdomadaire";

impl Lecteur<'_> {
    pub(super) fn heures_en_plus(&self, t: &TextesDesHeuresEnPlus, formules: &mut Vec<String>) -> R<HeuresEnPlusDeLaLoi> {
        let n = notion;
        let mut f = Fautes::default();
        let supplementaires = Lu::DesSeuils(MotDesSeuils::HeureSupplementaire);
        let (accord, defaut, contrat, complementaires) = (n("accord_collectif"), n("defaut"), n("contrat_de_travail"), n("heures_complementaires"));

        let textes = &t.pause_du_jour.source;
        let sujets = [LORSQUE, n("temps_de_travail"), n("quotidienne"), n("pause"), n("continu")];
        let pause_du_jour = f.note(self.selon(textes, &sujets, formules, |x| Ok(PauseDuJour { des: x.borne()?, duree: x.posee(Rapport::AuMoins)?, source: textes.clone() })));

        let textes = &t.premieres.source;
        let sujets = [defaut.clone(), supplementaires.clone(), Lu::Regle(Regle::AuDelaDe), n("duree_legale"), n(PAR_SEMAINE), n("duree_equivalente"), n("donner_lieu"), REMUNERATION];
        let premieres = f.note(self.selon(textes, &sujets, formules, |x| Ok(PremieresHeuresSupplementaires { majoration: x.posee(Rapport::Vaut)?, heures: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let par_semaine = f.note(self.facon(&t.par_semaine.source, &[supplementaires.clone(), n(PAR_SEMAINE)], formules));
        let textes = &t.suivantes.source;
        let suivantes = f.note(self.selon(textes, &[n("heure"), n("donner_lieu")], formules, |x| Ok(HeuresSuivantes { majoration: x.posee(Rapport::Vaut)?, source: textes.clone() })));

        let textes = &t.plafond_sans_accord.source;
        let sujets = [defaut.clone(), accord.clone(), complementaires.clone(), n("temps_partiel"), n(PAR_SEMAINE), n("mois"), n("pouvoir"), n("mensuel"), contrat.clone()];
        let plafond_sans_accord = f.note(self.selon(textes, &sujets, formules, |x| Ok(PlafondSansAccord { part: x.posee(Rapport::AuPlus)?, source: textes.clone() })));
        let textes = &t.paliers_complementaires.source;
        let paliers_complementaires = f.note(self.selon(textes, &[defaut, accord.clone(), complementaires, n("heure"), contrat], formules, |x| {
            let premier = PalierComplementaire { majoration: x.posee(Rapport::Vaut)?, jusqu_au: x.posee(Rapport::AuPlus)?, source: textes.clone() };
            let majoration = x.posee(Rapport::Vaut)?;
            if x.posee::<FractionDeTexte>(Rapport::AuMoins)? != premier.jusqu_au {
                return Err(x.faute("ses paliers ne se suivent pas"));
            }
            let second = PalierComplementaire { majoration, jusqu_au: x.posee(Rapport::AuPlus)?, source: textes.clone() };
            AuMoinsUn::de(vec![premier, second]).ok_or_else(|| x.faute("elle ne dit aucun palier"))
        }));

        let textes = &t.reduction_salariale.source;
        let sujets = [n("reduction"), n("cotisations_salariales"), n("somme_des_taux"), n("assurance_vieillesse"), n("loi"), accord, Lu::Regle(Regle::Effet(Effet::Obligatoire)), n("realite"), Lu::Regle(Regle::ALaChargeDe)];
        let reduction_salariale = f.note(self.selon(textes, &sujets, formules, |x| Ok(ReductionSalariale { taux_maximum: x.posee(Rapport::AuPlus)?, source: textes.clone() })));

        let deduction = Lu::DesSeuils(MotDesSeuils::DeductionDesHeuresSupplementaires);
        let ouvre_droit = [supplementaires.clone(), Lu::Regle(Regle::Effectue), Lu::Cas(Cas::DuChampDeLaReduction, true), Lu::Regle(Regle::Effet(Effet::OuvreDroit)), deduction.clone(), Lu::Regle(Regle::AHauteurDe)];
        let sous = f.note(self.selon(&t.deduction_sous_le_seuil.source, &ouvre_droit, formules, |x| x.borne::<Effectif>()));
        let mut au_seuil = ouvre_droit.to_vec();
        au_seuil.push(Lu::Effectif);
        let des = f.note(self.selon(&t.deduction_au_seuil.source, &au_seuil, formules, |x| {
            let effectif = x.borne::<Effectif>()?;
            x.posee::<Jour>(Rapport::Vaut)?;
            Ok(effectif)
        }));
        let mut par_heure = |montant: &Fondement, droit: &Fondement| {
            f.note(self.selon(montant, &[deduction.clone()], formules, |x| {
                let montant_d_une: Montant = x.posee(Rapport::Vaut)?;
                let source = Fondement::reunis(vec![montant, droit]).ok_or_else(|| x.faute("elle n'a pas de source"))?;
                Ok(DeductionParHeure { montant: montant_d_une.par(NonNul::<HeuresSupplementaires>::une()), source })
            }))
        };
        let deduction_sous_le_seuil = par_heure(&t.montant_sous_le_seuil.source, &t.deduction_sous_le_seuil.source);
        let deduction_au_seuil = par_heure(&t.montant_au_seuil.source, &t.deduction_au_seuil.source);

        let textes = &t.exoneration_de_l_impot.source;
        let exonere = Lu::Regle(Regle::Effet(Effet::Exonere));
        let sujets = [exonere.clone(), n("impot_sur_le_revenu"), REMUNERATION, n("majorations"), ANNUEL];
        let limite = f.note(self.selon(textes, &sujets, formules, |x| x.posee(Rapport::AuPlus)));
        let au_dela = &t.au_dela_de_l_exoneration.source;
        let sujets = [PLAFOND, ANNUEL, n("exoneration"), n("brut"), Lu::Regle(Regle::Atteint), supplementaires, Lu::Regle(Regle::AuDelaDe), Lu::Regle(Regle::Non), exonere.clone(), VAUT, n("net")];
        let exemple = f.note(self.selon(au_dela, &sujets, formules, |x| {
            x.posee::<Mois>(Rapport::Vaut)?;
            let (brut, au_dela, net): (Montant, Montant, Montant) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            let part = NonNul::de(au_dela).map(|entier| net.par(entier)).ok_or_else(|| x.faute("son exemple est nul"))?;
            Ok(brut.fois_taux(part.en_taux()))
        }));
        let sujets = [n("net"), n("heures_en_plus"), exonere.clone(), n("brut"), REMUNERATION, Lu::Regle(Regle::ReduitDe), n("csg"), n("deductible"), n("impot_sur_le_revenu")];
        let net_exonere = f.note(self.operation(&t.net_exonere.source, &sujets, formules));
        let sujets = [n("csg"), n("crds"), n("heures_en_plus"), exonere, Lu::Regle(Regle::Divise), Lu::Regle(Regle::Non), n("deductible"), n("imposable"), REMUNERATION, n("impot_sur_le_revenu"), n("cotisations_salariales")];
        let csg_des_heures_exonerees = f.note(self.operation(&t.csg_des_heures_exonerees.source, &sujets, formules));
        // Le brut de l'exemple, une fois net, est la limite de la loi.
        let meme_limite = match (limite, exemple, au_dela.sources().first()) {
            (Some(limite), Some(net), Some(s)) if Arrondi::a(Unite::Entier, Vers::LePlusProche).de(net) != limite => f.note(Err(self.faute(s, "son exemple ne rend pas la limite de la loi"))),
            _ => Some(()),
        };
        let seuil_de_la_deduction = match (sous, des, t.deduction_au_seuil.source.sources().first()) {
            (Some(sous), Some(des), Some(s)) if sous.nombre() != des.nombre() || sous.retient(des.nombre()) || !des.retient(des.nombre()) => f.note(Err(self.faute(s, "les deux déductions n'ont pas le même seuil"))),
            _ => des,
        };
        f.sinon((|| {
            meme_limite?;
            Some(HeuresEnPlusDeLaLoi {
                pause_du_jour: pause_du_jour?,
                par_semaine: par_semaine?,
                premieres: premieres?,
                suivantes: suivantes?,
                plafond_sans_accord: plafond_sans_accord?,
                paliers_complementaires: paliers_complementaires?,
                reduction_salariale: reduction_salariale?,
                deduction_sous_le_seuil: deduction_sous_le_seuil?,
                deduction_au_seuil: deduction_au_seuil?,
                seuil_de_la_deduction: seuil_de_la_deduction?,
                exoneration_de_l_impot: ExonerationDeLImpot { limite_annuelle: limite?, source: Fondement::reunis(vec![textes, au_dela])? },
                net_exonere: net_exonere?,
                csg_des_heures_exonerees: csg_des_heures_exonerees?,
            })
        })())
    }
}
