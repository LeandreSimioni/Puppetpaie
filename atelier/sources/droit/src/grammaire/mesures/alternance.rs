//! L'ALTERNANCE, LE STAGE ET LE SERVICE CIVIQUE : ce que leurs phrases exonerent, le salaire minimum qu'elles fixent, leurs durees.

use super::proratas::AU_PRORATA;
use super::{notion, FaconDeFaire, Rapport, ValeurLue, NIE, REMUNERATION, SI};
use crate::alternance::TextesDeLaProfessionnalisation;
use crate::contrat_d_apprentissage::{AnneeDApprentissage, TextesDeLApprentissage};
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::{Cas, Lecteur, Lu, MotDeLaPaie, Regle};
use crate::service_civique::TextesDuServiceCivique;
use crate::source::Fondement;
use crate::stage::TextesDuStage;
use socle::date::{Duree, EnJours, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Jours, Montant, NombreDeMois, NonNul, Par, Taux};
use socle::mois::JourDUnMois;
use socle::valeur_de_texte::{Ages, Borne, Fois, FractionDeTexte, Rang, RangDit};

/// LA PART DU SMIC QU'UN SALAIRE ATTEINT AU MOINS, et si elle vaut aussi du minimum de la convention.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartDuMinimum {
    pub du_smic: Taux,
    pub ou_du_conventionnel: bool,
}

/// CELLE D'UN SALARIE EN PROFESSIONNALISATION, selon qu'il a deja un baccalaureat professionnel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartSelonLeDiplome {
    pub sans: Taux,
    pub au_bac_pro: Taux,
}

super::mesures! {
    pub struct ExonerationDeLApprenti {
        pub part_du_smic: Taux,
    }
    pub struct ExonerationAncienne {
        pub contrat_commence_avant: Jour,
        pub part_du_smic: Taux,
    }
    pub struct MinimumDUnApprenti {
        pub ages: Ages,
        pub annee: AnneeDApprentissage,
        pub part: PartDuMinimum,
    }
    /// Avant le premier age des minimums, le minimum de cet age-la.
    pub struct MinimumDesPlusJeunes {
        pub age: Borne<Duree<EnMois>>,
        pub comme: Ages,
    }
    pub struct MinimumDesPlusAges {
        pub age: Borne<Duree<EnMois>>,
        pub part: PartDuMinimum,
    }
    pub struct MajorationDuDiplome {
        pub duree: Borne<Duree<EnMois>>,
        pub points: Taux,
    }
    pub struct PlafondDesMajorations {
        pub part_du_smic: Taux,
    }
    pub struct MinimumsDesJeunes {
        pub avant: Borne<Duree<EnMois>>,
        pub part_avant: PartSelonLeDiplome,
        pub part_ensuite: PartSelonLeDiplome,
    }
    pub struct MinimumDesAdultes {
        pub age: Borne<Duree<EnMois>>,
        pub part_du_conventionnel: Taux,
    }
    /// La part du plafond horaire que chaque heure de stage exonere.
    pub struct FranchiseDUnStage {
        pub part_du_plafond_horaire: Taux,
    }
    pub struct GratificationObligatoire {
        pub au_dela: Borne<Duree<EnMois>>,
    }
    pub struct DureeDUnStage {
        pub duree: Borne<Duree<EnMois>>,
    }
    pub struct PresenceEnStage {
        pub jours: Par<Jours, NombreDeMois>,
        pub heures: Par<Heures, Jours>,
    }
    pub struct PrestationDuVolontaire {
        pub montant: Montant,
    }
    pub struct AuMilieuDuMois {
        pub jour: JourDUnMois,
        pub retiree: FractionDeTexte,
    }
}

#[derive(Debug, Clone)]
pub struct ApprentissageDeLaLoi {
    pub exoneration: ExonerationDeLApprenti,
    pub exoneration_ancienne: ExonerationAncienne,
    pub plafond_d_un_mois_commence: super::Proratisation<Jours>,
    pub heures_en_plus: super::Proratisation<Montant>,
    pub minimums: Vec<MinimumDUnApprenti>,
    pub plus_jeunes: MinimumDesPlusJeunes,
    pub plus_ages: MinimumDesPlusAges,
    pub deja_un_diplome: MajorationDuDiplome,
    pub venu_d_une_autre_formation: FaconDeFaire,
    pub plafond_des_majorations: PlafondDesMajorations,
}

#[derive(Debug, Clone)]
pub struct ProfessionnalisationDeLaLoi {
    pub jeunes: MinimumsDesJeunes,
    pub adultes: MinimumDesAdultes,
}

#[derive(Debug, Clone)]
pub struct StageDeLaLoi {
    pub franchise: FranchiseDUnStage,
    pub gratification: GratificationObligatoire,
    pub duree: DureeDUnStage,
    pub presence: PresenceEnStage,
}

#[derive(Debug, Clone)]
pub struct ServiceCiviqueDeLAgence {
    pub prestation: PrestationDuVolontaire,
    pub mois_commence: super::Proratisation<Jours>,
    pub au_milieu_du_mois: AuMilieuDuMois,
}

impl ValeurLue for Ages {
    fn de(lu: &Lu) -> Option<Ages> {
        if let Lu::Ages(a) = lu { Some(*a) } else { None }
    }
}

impl ValeurLue for JourDUnMois {
    fn de(lu: &Lu) -> Option<JourDUnMois> {
        if let Lu::JourDuMois(j) = lu { Some(*j) } else { None }
    }
}

impl ValeurLue for AnneeDApprentissage {
    fn de(lu: &Lu) -> Option<AnneeDApprentissage> {
        let Lu::Rang(RangDit::Annees(rang)) = lu else { return None };
        let une = Duree::UNE_ANNEE;
        let annees = [(une, AnneeDApprentissage::Premiere), (une.plus(une), AnneeDApprentissage::Deuxieme), (une.plus(une).plus(une), AnneeDApprentissage::Troisieme)];
        annees.into_iter().find(|(d, _)| rang.duree() == *d).map(|(_, a)| a)
    }
}

/// Des points de pourcentage.
#[derive(Debug, Clone, Copy)]
struct PointsDits(Taux);

impl ValeurLue for PointsDits {
    fn de(lu: &Lu) -> Option<PointsDits> {
        if let Lu::Points(t) = lu { Some(PointsDits(*t)) } else { None }
    }
}

const SMIC: Lu = Lu::Regle(Regle::LeSmic);
const APPRENTI: Lu = Lu::Cas(Cas::Apprenti, true);
const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);
const LORSQUE: Lu = Lu::Regle(Regle::Lorsque);

impl Lecteur<'_> {
    /// Ce texte prefere-t-il le minimum de la convention quand il est plus eleve ? Les mots qui le disent.
    fn ou_du_conventionnel(&self, textes: &Fondement) -> R<Vec<Lu>> {
        let mots = [SI, notion("plus_eleve"), notion("accord_collectif")];
        for s in textes.sources() {
            if self.lire(s)?.contains(&mots[1]) {
                return Ok(mots.to_vec());
            }
        }
        Ok(Vec::new())
    }

    pub(super) fn apprentissage(&self, t: &TextesDeLApprentissage, formules: &mut Vec<String>) -> R<ApprentissageDeLaLoi> {
        let n = notion;
        let mut f = super::Fautes::default();
        let (csg, crds, contrat, majorations) = (n("csg"), n("crds"), n("contrat_d_apprentissage"), n("majorations"));
        let ensemble = |textes: &[&Fondement]| Fondement::reunis(textes.to_vec()).ok_or_else(|| socle::fichiers::absent("exoneration"));

        let e = &t.exoneration;
        let source = ensemble(&[&e.plafond, &e.csg])?;
        let exoneration = f.note((|| {
            let part_du_smic: Taux = self.selon(&e.plafond, &[PLAFOND, SMIC], formules, |x| x.posee(Rapport::Vaut))?;
            let sujets = [REMUNERATION, APPRENTI, SMIC, Lu::Regle(Regle::Effet(Effet::Assujetti)), csg.clone(), crds.clone(), n("apres"), n("abattement"), Lu::DesFrais(crate::grammaire::frais::MotDesFrais::FraisProfessionnels)];
            self.selon(&e.csg, &sujets, formules, |x| {
                let (au_dela, _abattement): (Taux, Taux) = (x.posee(Rapport::AuDela)?, x.posee(Rapport::Vaut)?);
                match au_dela == part_du_smic {
                    true => Ok(()),
                    false => Err(x.faute("elle soumet à la CSG une autre part que celle qui ne cotise pas")),
                }
            })?;
            Ok(ExonerationDeLApprenti { part_du_smic, source })
        })());

        let textes = &t.exoneration_ancienne;
        let sujets = [APPRENTI, contrat.clone(), n("avant"), n("exoneration"), n("cotisations_salariales"), n("loi"), n("accord_collectif"), REMUNERATION, SMIC, n("exclu_du_calcul"), csg, crds];
        let exoneration_ancienne = f.note(self.selon(textes, &sujets, formules, |x| {
            let _premier_jour: Rang<EnJours> = x.posee(Rapport::Vaut)?;
            Ok(ExonerationAncienne { contrat_commence_avant: x.posee(Rapport::Vaut)?, part_du_smic: x.posee(Rapport::AuPlus)?, source: textes.clone() })
        }));

        let sujets = [AU_PRORATA, PLAFOND, n("smic_mensuel"), n("jour"), Lu::Regle(Regle::Divise), n("jour_calendaire"), n("mois")];
        let plafond_d_un_mois_commence = f.note((|| {
            let part: Taux = self.selon(&t.plafond_d_un_mois_commence, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
            match exoneration.as_ref().is_some_and(|e| e.part_du_smic == part) {
                true => self.part_de(&t.plafond_d_un_mois_commence),
                false => Err(socle::refus!("La formule du plafond d'un mois commencé prend une autre part du SMIC que l'exonération.")),
            }
        })());

        let sujets = [
            APPRENTI,
            REMUNERATION,
            SMIC,
            n("deja"),
            Lu::Regle(Regle::Effet(Effet::Exonere)),
            n("cotisations_salariales"),
            n("reduction"),
            Lu::DesSeuils(MotDesSeuils::HeureSupplementaire),
            n("heures_en_plus"),
            Lu::DesFrais(crate::grammaire::frais::MotDesFrais::Exoneration),
            Lu::Regle(Regle::Seulement),
            Lu::Regle(Regle::AuDelaDe),
            PLAFOND,
            AU_PRORATA,
            Lu::Regle(Regle::Colonne(crate::grammaire::ColonneDeTaux::Total)),
        ];
        let heures_en_plus = f.note((|| {
            let part: Taux = self.selon(&t.heures_en_plus, &sujets, formules, |x| x.posee(Rapport::AuPlus))?;
            match exoneration.as_ref().is_some_and(|e| e.part_du_smic == part) {
                true => self.part_de(&t.heures_en_plus),
                false => Err(socle::refus!("La part des heures en plus d'un apprenti se compte d'une autre part du SMIC que l'exonération.")),
            }
        })());

        let sujets = [REMUNERATION, n("minimum"), APPRENTI, n("periode_d_apprentissage"), n("contrat_de_travail"), SMIC];
        let mut minimums = Vec::new();
        for textes in &t.minimums {
            minimums.push(f.note((|| {
                let conventionnel = self.ou_du_conventionnel(textes)?;
                self.selon(textes, &[&sujets[..], &conventionnel].concat(), formules, |x| {
                    let (ages, du_smic, annee) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                    Ok(MinimumDUnApprenti { ages, annee, part: PartDuMinimum { du_smic, ou_du_conventionnel: !conventionnel.is_empty() }, source: textes.clone() })
                })
            })()));
        }

        let textes = &t.apres_la_derniere_tranche;
        let plus_ages = f.note((|| {
            let conventionnel = self.ou_du_conventionnel(textes)?;
            self.selon(textes, &[&sujets[..], &conventionnel, &[n("age"), contrat.clone()]].concat(), formules, |x| {
                let (age, du_smic) = (x.borne()?, x.posee(Rapport::Vaut)?);
                Ok(MinimumDesPlusAges { age, part: PartDuMinimum { du_smic, ou_du_conventionnel: !conventionnel.is_empty() }, source: textes.clone() })
            })
        })());

        let textes = &t.avant_la_premiere_tranche;
        let plus_jeunes = f.note(self.selon(textes, &[APPRENTI, REMUNERATION], formules, |x| Ok(MinimumDesPlusJeunes { age: x.borne()?, comme: x.posee(Rapport::Vaut)?, source: textes.clone() })));

        let textes = &t.deja_un_diplome;
        let sujets = [LORSQUE, contrat, n("preparation"), n("diplome"), n("meme_niveau"), n("avant"), n("qualification"), n("rapport_direct"), REMUNERATION];
        let deja_un_diplome = f.note(self.selon(textes, &sujets, formules, |x| {
            let duree = x.borne()?;
            let PointsDits(points) = x.posee(Rapport::Vaut)?;
            Ok(MajorationDuDiplome { duree, points, source: textes.clone() })
        }));

        let textes = &t.plafond_des_majorations;
        let sujets = [Lu::Regle(Regle::SousReserve), n("accord_collectif"), n("plus_favorable"), majorations, n("pouvoir"), APPRENTI, REMUNERATION, SMIC];
        let plafond_des_majorations = f.note(self.selon(textes, &sujets, formules, |x| Ok(PlafondDesMajorations { part_du_smic: x.posee(Rapport::AuPlus)?, source: textes.clone() })));

        let sujets = [Lu::Regle(Regle::DansCeCas), n("voie_de_formation"), n("autre_que_l_apprentissage"), n("remuneration_minimale"), Lu::Regle(Regle::Effectue), n("duree_d_apprentissage"), n("diplome")];
        let venu_d_une_autre_formation = f.note(self.facon(&t.venu_d_une_autre_formation, &sujets, formules));

        let minimums: Option<Vec<_>> = minimums.into_iter().collect();
        f.sinon((|| {
            Some(ApprentissageDeLaLoi {
                exoneration: exoneration?,
                exoneration_ancienne: exoneration_ancienne?,
                plafond_d_un_mois_commence: plafond_d_un_mois_commence?,
                heures_en_plus: heures_en_plus?,
                minimums: minimums?,
                plus_jeunes: plus_jeunes?,
                plus_ages: plus_ages?,
                deja_un_diplome: deja_un_diplome?,
                venu_d_une_autre_formation: venu_d_une_autre_formation?,
                plafond_des_majorations: plafond_des_majorations?,
            })
        })())
    }

    pub(super) fn professionnalisation(&self, t: &TextesDeLaProfessionnalisation, formules: &mut Vec<String>) -> R<ProfessionnalisationDeLaLoi> {
        let n = notion;
        let ensemble = |a: &Fondement, b: &Fondement| Fondement::reunis(vec![a, b]).ok_or_else(|| socle::fichiers::absent("jeunes"));
        let (peut, contrat, accord) = (n("pouvoir"), n("contrat_de_professionnalisation"), n("accord_collectif"));
        let (avant, sans_avant, sans_ensuite) = self.selon(&t.jeunes, &[REMUNERATION, peut.clone(), SMIC, n("age")], formules, |x| {
            let (sans_avant, avant): (Taux, Borne<Duree<EnMois>>) = (x.posee(Rapport::AuMoins)?, x.borne()?);
            let (sans_ensuite, ensuite): (Taux, Borne<Duree<EnMois>>) = (x.posee(Rapport::Vaut)?, x.borne()?);
            match avant == Borne::moins_de(ensuite.nombre()) && ensuite == Borne::au_moins(avant.nombre()) {
                true => Ok((avant, sans_avant, sans_ensuite)),
                false => Err(x.faute("ses deux âges ne se suivent pas")),
            }
        })?;
        let sujets = [REMUNERATION, peut.clone(), n("respectivement"), SMIC, LORSQUE, n("qualification"), Lu::Regle(Regle::AuMoinsEgale), n("baccalaureat_professionnel"), n("diplome"), n("finalite_professionnelle"), n("meme_niveau")];
        let (au_bac_avant, au_bac_ensuite) = self.selon(&t.jeunes_au_bac_pro, &sujets, formules, |x| Ok((x.posee(Rapport::AuMoins)?, x.posee(Rapport::AuMoins)?)))?;
        let sujets = [
            contrat.clone(),
            n("age"),
            n("contrat_de_travail"),
            n("duree_determinee"),
            n("action_de_professionnalisation"),
            n("duree_indeterminee"),
            REMUNERATION,
            peut.clone(),
            NIE,
            Lu::Regle(Regle::InferieurA),
            Lu::Regle(Regle::Ni),
            SMIC,
            n("remuneration_minimale"),
            accord.clone(),
        ];
        let age: Borne<Duree<EnMois>> = self.selon(&t.adultes, &sujets, formules, |x| x.borne())?;
        let sujets = [REMUNERATION, contrat, n("age"), peut, n("remuneration_minimale"), accord];
        let part_du_conventionnel = self.selon(&t.adultes_et_la_convention, &sujets, formules, |x| {
            let (du_meme_age, part): (Borne<Duree<EnMois>>, Taux) = (x.borne()?, x.posee(Rapport::AuMoins)?);
            match du_meme_age == age {
                true => Ok(part),
                false => Err(x.faute("elle parle d'un autre âge")),
            }
        })?;
        Ok(ProfessionnalisationDeLaLoi {
            jeunes: MinimumsDesJeunes {
                avant,
                part_avant: PartSelonLeDiplome { sans: sans_avant, au_bac_pro: au_bac_avant },
                part_ensuite: PartSelonLeDiplome { sans: sans_ensuite, au_bac_pro: au_bac_ensuite },
                source: ensemble(&t.jeunes, &t.jeunes_au_bac_pro)?,
            },
            adultes: MinimumDesAdultes { age, part_du_conventionnel, source: ensemble(&t.adultes, &t.adultes_et_la_convention)? },
        })
    }

    pub(super) fn stage(&self, t: &TextesDuStage, formules: &mut Vec<String>) -> R<StageDeLaLoi> {
        let n = notion;
        let (gratification, stage, horaire, accueil) = (n("gratification"), n("stage"), n("horaire"), n("organisme_d_accueil"));
        let sujets = [gratification.clone(), Lu::Regle(Regle::Effet(Effet::Exonere)), LORSQUE, n("mois_civil"), PLAFOND, horaire.clone(), n("heure"), stage.clone(), Lu::Regle(Regle::Effectue), n("mois")];
        let part_du_plafond_horaire: Taux = self.selon(&t.franchise, &sujets, formules, |x| x.posee(Rapport::AuPlus))?;
        let sujets = [LORSQUE, stage.clone(), accueil.clone(), n("continu"), n("annee_scolaire"), Lu::Regle(Regle::Non), gratification, Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::ParMois)), n("accord_collectif"), n("defaut"), PLAFOND, horaire];
        let au_dela = self.selon(&t.gratification, &sujets, formules, |x| {
            let (au_dela, meme_coupes): (Borne<Duree<EnMois>>, Duree<EnMois>) = (x.borne()?, x.posee(Rapport::Vaut)?);
            let minimum: Taux = x.posee(Rapport::AuMoins)?;
            match au_dela == Borne::au_dela(meme_coupes) && minimum == part_du_plafond_horaire {
                true => Ok(au_dela),
                false => Err(x.faute("elle pose deux durées, ou un autre minimum que la franchise")),
            }
        })?;
        let duree = self.selon(&t.duree, &[stage.clone(), Lu::Regle(Regle::Effectue), accueil, n("pouvoir"), n("annee_d_enseignement")], formules, |x| x.borne())?;
        let sujets = [stage, n("presence_effective"), n("continu"), Lu::Regle(Regle::Non), n("presence"), n("compter"), n("jour")];
        let presence = self.selon(&t.presence, &sujets, formules, |x| {
            let (un_mois, jours): (Duree<EnMois>, Duree<EnJours>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            let (heures, un_jour): (Heures, Fois) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            match un_mois == Duree::UN_MOIS && un_jour == Fois::dit(Coefficient::UN) {
                true => Ok(PresenceEnStage { jours: jours.en_jours_comptes().par(NonNul::une()), heures: heures.par(NonNul::une()), source: t.presence.clone() }),
                false => Err(x.faute("elle ne dit pas ce que valent un mois et un jour")),
            }
        })?;
        Ok(StageDeLaLoi {
            franchise: FranchiseDUnStage { part_du_plafond_horaire, source: t.franchise.clone() },
            gratification: GratificationObligatoire { au_dela, source: t.gratification.clone() },
            duree: DureeDUnStage { duree, source: t.duree.clone() },
            presence,
        })
    }

    pub(super) fn service_civique(&self, t: &TextesDuServiceCivique, formules: &mut Vec<String>) -> R<ServiceCiviqueDeLAgence> {
        let n = notion;
        let sujets = [n("prestation"), n("minimum"), n("net"), n("en_nature_ou_en_especes"), n("alimentation_ou_transport")];
        let montant = self.selon(&t.prestation, &sujets, formules, |x| x.posee(Rapport::Vaut))?;
        let (contrat, mois) = (n("contrat_de_travail"), n("mois"));
        let sujets = [n("prestation"), Lu::Regle(Regle::Effectue), AU_PRORATA, n("temps_passe"), n("premier"), n("dernier"), mois, contrat, LORSQUE, n("terme")];
        let mois_commence = self.proratisation(&t.mois_commence, &sujets, formules)?;
        let sujets = [SI, n("mission"), n("debut"), n("terme"), n("indemnite"), n("mensuel"), Lu::Regle(Regle::ReduitDe)];
        let (jour, retiree) = self.selon(&t.au_milieu_du_mois, &sujets, formules, |x| Ok((x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?)))?;
        Ok(ServiceCiviqueDeLAgence {
            prestation: PrestationDuVolontaire { montant, source: t.prestation.clone() },
            mois_commence,
            au_milieu_du_mois: AuMilieuDuMois { jour, retiree, source: t.au_milieu_du_mois.clone() },
        })
    }
}
