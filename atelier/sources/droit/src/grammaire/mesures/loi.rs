//! LES MESURES DES REGLES DE LA LOI ET DES CONVENTIONS : qui doit une contribution, a quel taux, jusqu'a quand.

use super::{notion, Dite, Exigible, Rapport, NIE};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::frais::{Fait, MotDesFrais};
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::{Cas, Lecteur, Lu, MotCalcule, MotDeLaPaie, Regle};
use crate::mots::{TextesDeLaContributionSupplementaire, TextesDeLAffectation, TextesDeLaSuiteDUnCdd, TextesDesDeclarationsDeLAnnee, TextesDuCdduAudiovisuel, TextesDeLEtablissementNeuf, TextesDeLaCessation, TextesDesTravailleursHandicapes, TextesDesVersementsDeLaTaxe, TextesDuDepotDeLaDsn};
use crate::source::Fondement;
use socle::date::{Duree, EnJours, EnMois};
use socle::echec::R;
use socle::grandeurs::{Effectif, Jours, Montant, NombreDeMois, Semaines, Taux};
use socle::mois::{Annee, MoisDeLAnnee};
use socle::paris::HeureDuJour;
use socle::valeur_de_texte::{Borne, Diviseur, Fois, FractionDeTexte, FractionPar, JourDUneAnnee, Rang};

mesures! {
    pub struct EssaiDUnCdd {
        pub par_semaine: Duree<EnJours>,
        pub contrat: Borne<Duree<EnMois>>,
        pub limite: Duree<EnJours>,
        pub limite_sinon: Duree<EnMois>,
    }
    pub struct Redevables {
        pub effectif: Borne<Effectif>,
        pub part: Borne<Taux>,
    }
    pub struct TauxDeLaContribution {
        pub tranches: Vec<TrancheDAlternants>,
        pub grand_effectif: Borne<Effectif>,
        pub taux_du_grand_effectif: Taux,
    }
    pub struct ProgressionDesAlternants {
        pub part: Borne<Taux>,
        pub hausse: Borne<Taux>,
    }
    pub struct PartEnAlsaceMoselle {
        pub part: Taux,
    }
    pub struct MontantsParManquant {
        pub depuis: Effectif,
        pub montants: Vec<MontantParManquant>,
        pub au_dela: Fois,
    }
    pub struct SansAction {
        pub depuis: Borne<Duree<EnMois>>,
        pub fois: Fois,
    }
    pub struct FoisLeSmic {
        pub fois: Fois,
    }
    pub struct LimiteDeLaSousTraitance {
        pub part: Borne<Taux>,
        pub limite: Taux,
        pub limite_sinon: Taux,
    }
    pub struct SuiteDUnCdd {
        pub interruption: Borne<Duree<EnMois>>,
    }
    pub struct TauxDePrelevementTransmis {
        pub jusqu_a_la_fin_du: Rang<EnMois>,
    }
    pub struct DepotDeLaDsn {
        pub heure_limite: HeureDuJour,
        pub avance: Duree<EnMois>,
        pub retard: Duree<EnMois>,
    }
    pub struct SalaireDuCirque {
        pub jusqu_a_la_fin_de: Rang<EnJours>,
    }
    pub struct Mensualisation {
        pub semaines_par_mois: FractionPar<Semaines, NombreDeMois>,
    }
    pub struct AbonnementExonere {
        pub part: Taux,
        pub de: Annee,
        pub a: Annee,
    }
    pub struct MoisIncompletDUnArtiste {
        pub par_jour: FractionDeTexte,
    }
    pub struct ExonerationDeLaTaxeDApprentissage {
        pub smic_mensuels: Borne<Fois>,
    }
    pub struct PremiereBaisse {
        pub part: Taux,
        pub depuis: Borne<Duree<EnMois>>,
        pub jusqu_a: Borne<Duree<EnMois>>,
    }
    pub struct SecondeBaisse {
        pub part: Taux,
        pub depuis: Borne<Duree<EnMois>>,
        pub jusqu_au: Rang<EnMois>,
    }
    pub struct CdduCourt {
        pub contrat: Borne<Duree<EnJours>>,
        pub diviseur: Diviseur<Jours>,
    }
    pub struct CdduAuMois {
        pub contrat: Borne<Duree<EnMois>>,
        pub semaines: Fois,
        pub part_du_smic: Taux,
    }
    pub struct MoisDeDeclaration {
        pub mois: MoisDeLAnnee,
    }
    pub struct MajorationDuChomage {
        pub duree: Borne<Duree<EnMois>>,
    }
    pub struct ContratCourt {
        pub duree: Borne<Duree<EnMois>>,
        pub abattement: FractionDeTexte,
    }
    pub struct VersementsDeLaTaxe {
        pub annuel: Borne<Montant>,
        pub echeance: JourDUneAnnee,
        pub mensuel: Borne<Montant>,
    }
    pub struct EtablissementNeuf {
        pub annees: Duree<EnMois>,
        pub avant: Annee,
    }
    pub struct CessationDActivite {
        pub delai: Duree<EnJours>,
    }
}

/// LA LIMITE D'UN GRAND DEPLACEMENT QUI DURE au meme endroit.
#[derive(Debug, Clone)]
pub struct AffectationSurUnLieu {
    pub premiere_baisse: PremiereBaisse,
    pub seconde_baisse: SecondeBaisse,
}

impl AffectationSurUnLieu {
    pub fn selon(&self) -> crate::avis::Selon {
        crate::avis::Selon::from(&self.premiere_baisse.source).avec(&self.seconde_baisse.source)
    }
}

#[derive(Debug, Clone)]
pub struct CdduAudiovisuel {
    pub court: CdduCourt,
    pub au_mois: CdduAuMois,
}

#[derive(Debug, Clone)]
pub struct DeclarationsDeLAnnee {
    pub solde_de_la_taxe_d_apprentissage: MoisDeDeclaration,
    pub assujettissement_fiscal: MoisDeDeclaration,
}

#[derive(Debug, Clone, Copy)]
pub struct TrancheDAlternants {
    pub part: Borne<Taux>,
    pub taux: Taux,
}

#[derive(Debug, Clone, Copy)]
pub struct MontantParManquant {
    pub effectif: Borne<Effectif>,
    pub fois: Fois,
}

#[derive(Debug, Clone)]
pub struct ContributionSupplementaire {
    pub redevables: Redevables,
    pub taux: TauxDeLaContribution,
    pub progression: ProgressionDesAlternants,
    pub alsace_moselle: PartEnAlsaceMoselle,
    pub declaration: MoisDeLAnnee,
    pub assiette: Fondement,
}

impl ContributionSupplementaire {
    pub fn taux(&self, alternants: Taux, grand_effectif: bool) -> Option<Taux> {
        let rang = self.taux.tranches.iter().position(|t| t.part.retient(alternants))?;
        Some(if rang == 0 && grand_effectif { self.taux.taux_du_grand_effectif } else { self.taux.tranches[rang].taux })
    }

    pub fn en_progression(&self, avant: Effectif, alternants: Effectif) -> bool {
        self.progression.hausse.reportee(|hausse| avant + avant.fois_taux(hausse)).retient(alternants)
    }

    pub fn premiere_tranche(&self, alternants: Taux) -> bool {
        self.taux.tranches.first().is_some_and(|t| t.part.retient(alternants))
    }
}

#[derive(Debug, Clone)]
pub struct ContributionDesHandicapes {
    pub par_manquant: MontantsParManquant,
    pub sans_action: SansAction,
    pub aptitude_particuliere: FoisLeSmic,
    pub sous_traitance: LimiteDeLaSousTraitance,
}

impl ContributionDesHandicapes {
    pub fn fois_le_smic(&self, effectif: Effectif, sans_action: bool) -> Fois {
        if sans_action {
            return self.sans_action.fois;
        }
        match self.par_manquant.montants.iter().find(|m| m.effectif.retient(effectif)) {
            Some(m) => m.fois,
            None => self.par_manquant.au_dela,
        }
    }
}

impl AbonnementExonere {
    pub fn de_l_annee(&self, annee: Annee) -> Option<Taux> {
        (self.de..=self.a).contains(&annee).then_some(self.part)
    }
}

pub(super) const LORSQUE: Lu = Lu::Regle(Regle::Lorsque);
pub(super) const REMUNERATION: Lu = Lu::Mot(MotDeLaPaie::Remuneration);
pub(super) const OBLIGATION_D_EMPLOI: Lu = Lu::DesSeuils(MotDesSeuils::EmploiDesTravailleursHandicapes);
const PRODUIT: Lu = Lu::Regle(Regle::DesArrondis(MotDesArrondis::ProduitDe));

pub(super) fn taxe_d_apprentissage() -> Lu {
    Lu::Calcule(MotCalcule::Cotisation(crate::mots::NomDeCotisation::du_moteur("taxe_d_apprentissage")))
}

impl<'a> Lecteur<'a> {
    /// Ce que ces textes disent de `sujets`, pris par `prendre` jusqu'a la derniere valeur.
    pub(super) fn selon<T>(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>, prendre: impl FnOnce(&mut Dite<'_, 'a>) -> R<T>) -> R<T> {
        let mut dite = self.mesure(textes, sujets, formules)?;
        let prise = prendre(&mut dite)?;
        dite.finie()?;
        Ok(prise)
    }

    pub(super) fn essai_d_un_cdd(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<EssaiDUnCdd> {
        let n = notion;
        let (par_semaine, contrat, sinon) = (n("hebdomadaire"), n("contrat_de_travail"), Lu::Regle(Regle::DansLesAutresCas));
        let sujets = [Lu::Regle(Regle::Sauf), super::SI, n("usages"), n("accord_collectif"), n("durees_moindres"), n("periode_d_essai"), n("pouvoir"), Lu::Regle(Regle::ParTant), par_semaine.clone(), LORSQUE, contrat.clone(), sinon.clone()];
        self.selon(textes, &sujets, formules, |x| {
            let suivies = x.valeurs.as_slice().iter().map(|(_, _, apres)| apres.as_slice()).eq([&[par_semaine][..], &[LORSQUE, contrat][..], &[][..], &[sinon][..]]);
            if !suivies {
                return Err(x.faute("elle ne dit pas l'essai d'un contrat court, puis des autres"));
            }
            Ok(EssaiDUnCdd { par_semaine: x.posee(Rapport::AuPlus)?, limite: x.posee(Rapport::AuPlus)?, contrat: Borne::au_plus(x.posee(Rapport::AuPlus)?), limite_sinon: x.posee(Rapport::AuPlus)?, source: textes.clone() })
        })
    }

    pub(super) fn contribution_supplementaire(&self, t: &TextesDeLaContributionSupplementaire, formules: &mut Vec<String>) -> R<ContributionSupplementaire> {
        let n = notion;
        let (quotient, contribution) = (n("quotient"), n("contribution_supplementaire"));
        let redevables = self.selon(&t.redevables, &[contribution.clone(), taxe_d_apprentissage(), quotient.clone(), Lu::Effectif, Lu::Regle(Regle::Effet(Effet::Assujetti)), Lu::DesSeuils(MotDesSeuils::Seuil)], formules, |x| {
            Ok(Redevables { effectif: x.borne()?, part: x.borne()?, source: t.redevables.clone() })
        })?;
        let taux = self.selon(&t.taux, &[LORSQUE, quotient, Lu::Effectif], formules, |x| {
            let (taux, premiere): (Taux, Taux) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::InferieurA)?);
            let (taux_du_grand_effectif, grand_effectif) = (x.posee(Rapport::Vaut)?, x.borne()?);
            let mut tranches = vec![TrancheDAlternants { part: Borne::moins_de(premiere), taux }];
            let mut jusqu_a = premiere;
            while jusqu_a != redevables.part.nombre() {
                let (taux, de): (Taux, Taux) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::AuMoins)?);
                if de != jusqu_a {
                    return Err(x.faute("ses tranches ne se suivent pas"));
                }
                jusqu_a = x.posee(Rapport::InferieurA)?;
                tranches.push(TrancheDAlternants { part: Borne::moins_de(jusqu_a), taux });
            }
            Ok(TauxDeLaContribution { tranches, grand_effectif, taux_du_grand_effectif, source: t.taux.clone() })
        })?;
        let sujets = [Lu::Effectif, n("progression"), n("annee_precedente"), Lu::Regle(Regle::Effet(Effet::Exonere)), contribution, REMUNERATION];
        let progression = self.selon(&t.progression, &sujets, formules, |x| Ok(ProgressionDesAlternants { part: x.borne()?, hausse: x.borne()?, source: t.progression.clone() }))?;
        let alsace_moselle = self.selon(&t.alsace_moselle, &[Lu::Regle(Regle::ReduitA)], formules, |x| Ok(PartEnAlsaceMoselle { part: x.posee(Rapport::Vaut)?, source: t.alsace_moselle.clone() }))?;
        let declaration = self.selon(&t.declaration, &[n("annee_suivante")], formules, |x| x.posee(Rapport::Vaut))?;
        self.selon(&t.assiette, &[REMUNERATION, taxe_d_apprentissage()], formules, |_| Ok(()))?;
        Ok(ContributionSupplementaire { redevables, taux, progression, alsace_moselle, declaration, assiette: t.assiette.clone() })
    }

    pub(super) fn contribution_des_handicapes(&self, t: &TextesDesTravailleursHandicapes, formules: &mut Vec<String>) -> R<ContributionDesHandicapes> {
        let n = notion;
        let (smic, handicapes, deduction, annuelle) = (Lu::Regle(Regle::LeSmicHoraire), n("travailleurs_handicapes"), n("deduction"), n("contribution_annuelle"));
        let sujets = [annuelle.clone(), n("avant"), deduction.clone(), PRODUIT, handicapes.clone(), OBLIGATION_D_EMPLOI, n("manquants"), n("ecart"), Lu::Effectif, smic.clone()];
        let par_manquant = self.selon(&t.montants, &sujets, formules, |x| {
            let (mut montants, mut de, mut depuis): (Vec<MontantParManquant>, Option<Effectif>, Option<Effectif>) = (Vec::new(), None, None);
            loop {
                let (fois, des): (Fois, Effectif) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::AuMoins)?);
                if de.is_some_and(|de| de != des) {
                    return Err(x.faute("ses montants ne se suivent pas"));
                }
                let depuis = *depuis.get_or_insert(des);
                if x.valeurs.as_slice().is_empty() {
                    return Ok(MontantsParManquant { depuis, montants, au_dela: fois, source: t.montants.clone() });
                }
                let effectif: Borne<Effectif> = x.borne()?;
                de = Some(effectif.nombre());
                montants.push(MontantParManquant { effectif, fois });
            }
        })?;
        let sujets = [Lu::Regle(Regle::NAyantPas), n("employe"), handicapes.clone(), OBLIGATION_D_EMPLOI, n("sous_traitance"), smic.clone(), Lu::Regle(Regle::QuelQueSoit)];
        let sans_action = self.selon(&t.sans_action, &sujets, formules, |x| Ok(SansAction { depuis: x.borne()?, fois: x.posee(Rapport::Vaut)?, source: t.sans_action.clone() }))?;
        let sujets = [deduction.clone(), annuelle, PRODUIT, Lu::Effectif, n("aptitude_particuliere"), smic];
        let aptitude_particuliere = self.selon(&t.aptitude_particuliere, &sujets, formules, |x| Ok(FoisLeSmic { fois: x.posee(Rapport::Vaut)?, source: t.aptitude_particuliere.clone() }))?;
        let sujets = [LORSQUE, handicapes, OBLIGATION_D_EMPLOI, Lu::Effectif, n("pouvoir"), deduction];
        let sous_traitance = self.selon(&t.sous_traitance, &sujets, formules, |x| {
            let part: Taux = x.posee(Rapport::InferieurA)?;
            let (limite, limite_sinon) = (x.posee(Rapport::AuPlus)?, x.posee(Rapport::AuPlus)?);
            if x.posee::<Taux>(Rapport::AuMoins)? != part {
                return Err(x.faute("ses deux limites ne se suivent pas"));
            }
            Ok(LimiteDeLaSousTraitance { part: Borne::moins_de(part), limite, limite_sinon, source: t.sous_traitance.clone() })
        })?;
        Ok(ContributionDesHandicapes { par_manquant, sans_action, aptitude_particuliere, sous_traitance })
    }

    pub(super) fn suite_d_un_cdd(&self, t: &TextesDeLaSuiteDUnCdd, source: Fondement, formules: &mut Vec<String>) -> R<SuiteDUnCdd> {
        let n = notion;
        let sujets = [n("anciennete"), n("cddu"), n("avant"), n("engagement"), n("duree_indeterminee"), LORSQUE, n("interruption"), n("dernier")];
        let interruption = self.selon(&t.reprise, &sujets, formules, |x| x.borne())?;
        self.selon(&t.principe, &[n("conservation"), n("anciennete"), n("terme"), n("contrat_de_travail"), n("duree_determinee")], formules, |_| Ok(()))?;
        Ok(SuiteDUnCdd { interruption, source })
    }

    pub(super) fn taux_de_prelevement_transmis(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<TauxDePrelevementTransmis> {
        let n = notion;
        self.selon(textes, &[n("prelevement"), n("terme"), n("mise_a_disposition"), n("autorite_administrative")], formules, |x| Ok(TauxDePrelevementTransmis { jusqu_a_la_fin_du: x.posee(Rapport::AuPlus)?, source: textes.clone() }))
    }

    pub(super) fn depot_de_la_dsn(&self, t: &TextesDuDepotDeLaDsn, source: Fondement, formules: &mut Vec<String>) -> R<DepotDeLaDsn> {
        let n = notion;
        let sujets = [n("heure_limite"), n("depot"), n("dsn"), Lu::DesSeuils(MotDesSeuils::Echeances), n("midi"), Lu::DesFrais(MotDesFrais::Fait(Fait::EnMetropole))];
        let heure_limite = self.selon(&t.heure_limite, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        let (a_l_avance, en_retard) = (n("avance"), n("retard"));
        let (avance, retard) = self.selon(&t.avance_et_retard, &[n("depot"), n("dsn"), n("pouvoir"), a_l_avance.clone(), en_retard.clone()], formules, |x| {
            let suivies = x.valeurs.as_slice().iter().map(|(_, _, apres)| apres.as_slice()).eq([&[a_l_avance][..], &[en_retard][..]]);
            if !suivies {
                return Err(x.faute("elle ne dit pas l'avance, puis le retard"));
            }
            Ok((x.posee(Rapport::AuPlus)?, x.posee(Rapport::AuPlus)?))
        })?;
        Ok(DepotDeLaDsn { heure_limite, avance, retard, source })
    }

    pub(super) fn salaire_du_cirque(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<SalaireDuCirque> {
        let n = notion;
        let sujets = [n("contrat_de_travail"), n("duree_determinee"), REMUNERATION, n("terme"), Lu::Regle(Regle::AuPlusTard), Lu::Regle(Regle::MoisSuivant)];
        self.selon(textes, &sujets, formules, |x| Ok(SalaireDuCirque { jusqu_a_la_fin_de: x.posee(Rapport::Vaut)?, source: textes.clone() }))
    }

    pub(super) fn mensualisation(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<Mensualisation> {
        let n = notion;
        let sujets = [n("horaire"), Lu::Regle(Regle::Vaut), n("duree_legale"), n("hebdomadaire"), REMUNERATION, n("mensuel"), Lu::Regle(Regle::EnMultipliant)];
        self.selon(textes, &sujets, formules, |x| Ok(Mensualisation { semaines_par_mois: FractionPar::dite(x.posee(Rapport::Vaut)?), source: textes.clone() }))
    }

    pub(super) fn abonnement_exonere(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<AbonnementExonere> {
        let n = notion;
        let sujets = [n("prise_en_charge"), n("titre_d_abonnement"), n("au_dela_de_l_obligation"), n("obligation"), Lu::DesFrais(MotDesFrais::Exoneration)];
        self.selon(textes, &sujets, formules, |x| {
            let (de, a) = x.posee(Rapport::Vaut)?;
            Ok(AbonnementExonere { part: x.posee(Rapport::AuPlus)?, de, a, source: textes.clone() })
        })
    }

    pub(super) fn mois_incomplet_d_un_artiste(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<MoisIncompletDUnArtiste> {
        let n = notion;
        let sujets = [Lu::Regle(Regle::Si), n("premier"), n("dernier"), n("mois_civil"), n("incomplet"), n("mensuel"), REMUNERATION, Lu::Regle(Regle::EnMultipliant), n("contrat_de_travail"), NIE, n("pouvoir"), Lu::Regle(Regle::InferieurA), n("minimum_garanti"), n("jours_ouvres")];
        self.selon(textes, &sujets, formules, |x| Ok(MoisIncompletDUnArtiste { par_jour: x.posee(Rapport::Vaut)?, source: textes.clone() }))
    }

    pub(super) fn exoneration_de_la_taxe_d_apprentissage(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<ExonerationDeLaTaxeDApprentissage> {
        let sujets = [
            Lu::Regle(Regle::Effet(Effet::Exonere)),
            Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::ParMois)), notion("mensuel"),
            taxe_d_apprentissage(),
            Lu::Cas(Cas::Apprenti, true),
            notion("contrat_d_apprentissage"),
            LORSQUE,
            REMUNERATION,
            Lu::Regle(Regle::PrisEnCompte),
            Lu::Regle(Regle::LeSmic),
        ];
        self.selon(textes, &sujets, formules, |x| Ok(ExonerationDeLaTaxeDApprentissage { smic_mensuels: x.borne()?, source: textes.clone() }))
    }

    pub(super) fn affectation_sur_un_lieu(&self, t: &TextesDeLAffectation, fondement: Fondement, formules: &mut Vec<String>) -> R<AffectationSurUnLieu> {
        let n = notion;
        let (affectation, salarie) = (n("affectation"), Lu::DesFrais(MotDesFrais::Exoneration));
        let sujets = [LORSQUE, n("obliger"), n("prolongation"), affectation.clone(), n("lieu"), n("continu"), n("discontinu"), salarie];
        let premiere_baisse = self.selon(&t.premiere_baisse, &sujets, formules, |x| {
            let prolongee: Borne<Duree<EnMois>> = x.borne()?;
            let (part, depuis, jusqu_a) = (x.posee(Rapport::Vaut)?, x.borne()?, x.borne()?);
            if depuis != prolongee {
                return Err(x.faute("sa baisse ne part pas de la prolongation"));
            }
            Ok(PremiereBaisse { part, depuis, jusqu_a, source: t.premiere_baisse.clone() })
        })?;
        let (part, depuis, jusqu_au) = self.selon(&t.seconde_baisse, &sujets, formules, |x| {
            let prolongee: Borne<Duree<EnMois>> = x.borne()?;
            let (part, depuis, jusqu_au): (Taux, Borne<Duree<EnMois>>, Rang<EnMois>) = (x.posee(Rapport::Vaut)?, x.borne()?, x.posee(Rapport::AuPlus)?);
            if prolongee != premiere_baisse.depuis || depuis.nombre() != premiere_baisse.jusqu_a.nombre() {
                return Err(x.faute("ses deux baisses ne se suivent pas"));
            }
            Ok((part, depuis, jusqu_au))
        })?;
        self.selon(&t.fin, &[n("pouvoir"), n("deduction"), affectation], formules, |x| match x.posee::<Rang<EnMois>>(Rapport::AuPlus)? == jusqu_au {
            true => Ok(()),
            false => Err(x.faute("elle finit un autre mois que la seconde baisse")),
        })?;
        Ok(AffectationSurUnLieu { premiere_baisse, seconde_baisse: SecondeBaisse { part, depuis, jusqu_au, source: fondement } })
    }

    pub(super) fn cddu_audiovisuel(&self, t: &TextesDuCdduAudiovisuel, formules: &mut Vec<String>) -> R<CdduAudiovisuel> {
        let n = notion;
        let (contrat, cddu, minimum, semaine) = (n("contrat_de_travail"), n("cddu"), n("minimum"), n("hebdomadaire"));
        let sujets = [LORSQUE, contrat.clone(), cddu.clone(), REMUNERATION, minimum.clone(), n("quotidienne"), n("accroissement"), n("precarite"), Lu::Regle(Regle::EnDivisant), semaine.clone()];
        let court = self.selon(&t.court, &sujets, formules, |x| {
            let (contrat, par): (_, Fois) = (x.borne()?, x.posee(Rapport::Vaut)?);
            let diviseur = Diviseur::dit(par.nombre()).ok_or_else(|| x.faute("elle divise par zéro"))?;
            Ok(CdduCourt { contrat, diviseur, source: t.court.clone() })
        })?;
        let sujets = [LORSQUE, contrat, cddu, n("temps_plein"), n("continu"), n("mensuel"), REMUNERATION, minimum, Lu::Regle(Regle::EnMultipliant), semaine, NIE, n("pouvoir"), Lu::Regle(Regle::InferieurA), Lu::Regle(Regle::LeSmic)];
        let au_mois = self.selon(&t.au_mois, &sujets, formules, |x| Ok(CdduAuMois { contrat: x.borne()?, semaines: x.posee(Rapport::Vaut)?, part_du_smic: x.posee(Rapport::Vaut)?, source: t.au_mois.clone() }))?;
        Ok(CdduAudiovisuel { court, au_mois })
    }

    pub(super) fn declarations_de_l_annee(&self, t: &TextesDesDeclarationsDeLAnnee, formules: &mut Vec<String>) -> R<DeclarationsDeLAnnee> {
        let n = notion;
        let mut declaree = |textes: &Fondement, sujets: &[Lu]| {
            self.selon(textes, sujets, formules, |x| {
                let (mois, Exigible(paye)): (MoisDeLAnnee, Exigible) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                if MoisDeLAnnee::TOUS.into_iter().cycle().skip_while(|m| *m != mois).nth(1) != Some(paye) {
                    return Err(x.faute("elle se paie un autre mois que celui qui suit sa DSN"));
                }
                Ok(MoisDeDeclaration { mois, source: textes.clone() })
            })
        };
        Ok(DeclarationsDeLAnnee {
            solde_de_la_taxe_d_apprentissage: declaree(&t.solde_de_la_taxe_d_apprentissage, &[taxe_d_apprentissage(), n("dsn"), n("annee_suivante"), REMUNERATION, n("annee_dite")])?,
            assujettissement_fiscal: declaree(&t.assujettissement_fiscal, &[n("hors_cessation_d_activite"), n("renseignement"), Lu::Regle(Regle::ColonneQuiNomme), Lu::Regle(Regle::AuPlusTard), n("dsn"), n("mensuel")])?,
        })
    }

    pub(super) fn contrat_court(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<ContratCourt> {
        let n = notion;
        let sujets = [
            REMUNERATION, n("contrat_de_travail"), n("duree_determinee"), n("mission"), n("terme"), n("imprecis"), n("duree_minimale"), n("grille"), n("mensuel"), n("defaut"), Lu::Regle(Regle::Effet(Effet::Assujetti)),
            n("absence"), n("transmission"), n("prelevement"), n("embauche"), Lu::Regle(Regle::Effectue), n("apres"), n("abattement"), Lu::Regle(Regle::LeSmic), Lu::Regle(Regle::QuelQueSoit), n("quotite"), LORSQUE, Lu::Regle(Regle::Si),
        ];
        self.selon(textes, &sujets, formules, |x| {
            let duree: Borne<Duree<EnMois>> = x.borne()?;
            let au_plus: [Duree<EnMois>; 2] = [x.posee(Rapport::AuPlus)?, x.posee(Rapport::AuPlus)?];
            let abattement = x.posee(Rapport::Vaut)?;
            let autres = [au_plus[0], au_plus[1], x.posee(Rapport::InferieurA)?];
            if autres.iter().any(|d| *d != duree.nombre()) {
                return Err(x.faute("ses durées ne sont pas les mêmes"));
            }
            Ok(ContratCourt { duree, abattement, source: textes.clone() })
        })
    }

    pub(super) fn versements_de_la_taxe(&self, t: &TextesDesVersementsDeLaTaxe, source: Fondement, formules: &mut Vec<String>) -> R<VersementsDeLaTaxe> {
        let n = notion;
        let (si, annuelle, taxe) = (Lu::Regle(Regle::Si), Lu::Regle(Regle::Annuel), Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::Taxe)));
        let sujets = [si.clone(), annuelle.clone(), taxe.clone(), n("exempte"), Lu::Regle(Regle::Effectue), n("infra_annuel"), Lu::Regle(Regle::Seulement), n("depot"), n("declaration"), Lu::Regle(Regle::AuPlusTard), REMUNERATION, n("annee_precedente")];
        let (annuel, echeance) = self.selon(&t.annuel, &sujets, formules, |x| Ok((x.borne()?, x.posee(Rapport::Vaut)?)))?;
        let sujets = [si, annuelle, taxe, n("depot"), n("releve"), n("provisionnel"), Lu::Regle(Regle::MoisSuivant)];
        let mensuel = self.selon(&t.mensuel, &sujets, formules, |x| {
            let mensuel = x.borne()?;
            x.posee::<Duree<EnJours>>(Rapport::Vaut)?;
            Ok(mensuel)
        })?;
        Ok(VersementsDeLaTaxe { annuel, echeance, mensuel, source })
    }

    pub(super) fn etablissement_neuf(&self, t: &TextesDeLEtablissementNeuf, source: Fondement, formules: &mut Vec<String>) -> R<EtablissementNeuf> {
        let n = notion;
        let annees = self.selon(&t.annees, &[n("taux_net_collectif"), n("nouvellement_cree"), n("creation"), Lu::Regle(Regle::QuelQueSoit), Lu::Effectif], formules, |x| x.posee(Rapport::Vaut))?;
        let accidents = Lu::Calcule(MotCalcule::Cotisation(crate::mots::NomDeCotisation::du_moteur("accidents_du_travail")));
        let avant = self.selon(&t.fin, &[Lu::Regle(Regle::Effet(Effet::Assujetti)), accidents], formules, |x| x.posee(Rapport::Vaut))?;
        Ok(EtablissementNeuf { annees, avant, source })
    }

    pub(super) fn cessation_d_activite(&self, t: &TextesDeLaCessation, source: Fondement, formules: &mut Vec<String>) -> R<CessationDActivite> {
        let n = notion;
        let (cesse, au_plus_tard, suivante) = (n("cessation_d_activite"), Lu::Regle(Regle::AuPlusTard), n("annee_suivante"));
        let en_cours = [n("en_cours_d_exercice"), LORSQUE, cesse.clone()];
        self.selon(&t.assujettissement, &[n("assujettissement"), n("dsn"), n("une_fois_par_an"), n("fin_d_exercice"), n("en_cours_d_exercice"), LORSQUE, cesse.clone()], formules, |_| Ok(()))?;
        for s in t.assujettissement.sources() {
            if !self.lire(s)?.windows(en_cours.len()).any(|w| *w == en_cours) {
                return Err(self.faute(s, "elle ne dit pas qu'une cessation d'activité se déclare en cours d'exercice"));
            }
        }
        let contribution = [cesse.clone(), NIE, Lu::Regle(Regle::Effet(Effet::Assujetti)), n("contribution_supplementaire")];
        self.selon(&t.contribution_supplementaire, &contribution, formules, |_| Ok(()))?;
        let delai = self.selon(&t.taxe_d_apprentissage, &[n("assujettissement"), taxe_d_apprentissage(), au_plus_tard.clone(), suivante.clone(), n("annee_dite"), cesse.clone()], formules, |x| {
            x.posee::<JourDUneAnnee>(Rapport::Vaut)?;
            x.posee::<Duree<EnJours>>(Rapport::Vaut)
        })?;
        let contributions: Duree<EnJours> = self.selon(&t.contributions, &[n("declaration"), n("paiement"), cesse.clone(), Lu::Regle(Regle::Effet(Effet::Assujetti)), Lu::Regle(Regle::Effectue), n("apres")], formules, |x| x.posee(Rapport::Vaut))?;
        let sujets = [cesse, au_plus_tard, suivante, n("declaration"), Lu::Regle(Regle::Annuel), n("regularisation"), Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::Taxe)), REMUNERATION, n("paiement")];
        self.selon(&t.taxe_sur_les_salaires, &sujets, formules, |x| {
            if x.posee::<Duree<EnJours>>(Rapport::Vaut)? != delai || contributions != delai {
                return Err(x.faute("les textes de la cessation ne donnent pas tous le même délai"));
            }
            x.posee::<JourDUneAnnee>(Rapport::Vaut).map(drop)
        })?;
        Ok(CessationDActivite { delai, source })
    }

    /// La duree du contrat que la majoration du chomage frappe, dans la phrase qui dit son taux.
    pub(super) fn majoration_du_chomage(&self, formules: &mut Vec<String>) -> R<MajorationDuChomage> {
        let chomage = crate::mots::NomDeCotisation::du_moteur("assurance_chomage");
        let textes = self.mots.cotisations.get(&chomage).and_then(|c| c.taux.get(&crate::mots::NomDeDefinition::du_moteur("majoration_des_cddu"))).ok_or_else(|| socle::fichiers::absent("la majoration du chômage"))?;
        for s in textes.sources() {
            for lu in self.lire(s)? {
                if let Lu::Cas(Cas::DUneDureeAuPlus(mois), true) = lu {
                    let duree = mois.en_mois_entiers().map_err(|_| self.faute(s, "elle ne dit pas des mois entiers"))?;
                    formules.push(format!("[majoration du chômage] ≤ {}", duree));
                    return Ok(MajorationDuChomage { duree: Borne::au_plus(duree), source: textes.clone() });
                }
            }
        }
        Err(socle::fichiers::absent("la durée des contrats dont le chômage est majoré"))
    }
}
