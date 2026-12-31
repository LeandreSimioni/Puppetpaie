//! LES INDEMNITES JOURNALIERES DE LA CAISSE : des quand elle les verse, combien, et ce qui s'en retient.

use super::fin_de_contrat::{Fautes, ANNUEL, DANS_LA_LIMITE_DE, PLAFOND};
use super::{notion, Rapport, ValeurLue, LORSQUE, NIE, REMUNERATION, SI};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::{Calculs, Lecteur, Lu, PartDesignee, Regle, Sur, TauxLu, CSG};
use crate::mots::{NomDeCotisation, NomDeDefinition};
use crate::permanents::TextesDesIndemnitesJournalieres;
use crate::source::Fondement;
use socle::date::{Duree, EnJours, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, JoursOuvrables, Montant, NombreDeMois, NonNul, Par, Taux};
use socle::valeur_de_texte::{Borne, DernieresPaies, Diviseur, Fois, FractionDeTexte, Rang};

mesures! {
    /// Le premier jour que la caisse paie, compte depuis l'arret.
    pub struct DebutDesIndemnites {
        pub rang: Rang<EnJours>,
    }
    pub struct MajorationDUnAccident {
        pub rang: Rang<EnJours>,
        pub part: Taux,
    }
    pub struct CsgDesIndemnites {
        pub taux: Taux,
    }
    pub struct PremiersJoursAuPas {
        pub jours: Duree<EnJours>,
    }
    pub struct PartAuPas {
        pub part: FractionDeTexte,
    }
    pub struct SalaireJournalierDUneMaladie {
        pub paies: DernieresPaies,
        pub diviseur: Diviseur<Jours>,
    }
    pub struct PlafondEnSmic {
        pub smic: Fois,
    }
    pub struct PartDuSalaireJournalier {
        pub part: FractionDeTexte,
    }
    /// LE MAXIMUM D'UN JOUR, une part du plafond annuel.
    pub struct MaximumDUnJour {
        pub part: FractionDeTexte,
    }
    pub struct SalaireJournalierDUnAccident {
        pub diviseur: Diviseur<Jours>,
    }
    pub struct PartDUnAccident {
        pub part: Taux,
    }
    pub struct PlafondDUnAccident {
        pub part_du_plafond_annuel: Taux,
        pub depuis: Jour,
    }
    pub struct TauxForfaitaire {
        pub taux: Taux,
    }
    /// LES CONGES QU'UN MOIS DE TRAVAIL DONNE, et le plus qu'une annee en donne.
    pub struct AcquisitionDesConges {
        pub jours_par_mois: Par<JoursOuvrables, NombreDeMois>,
        pub maximum_annuel: Borne<JoursOuvrables>,
    }
}

/// Le montant de principe d'une maladie.
#[derive(Debug, Clone)]
pub struct Principe {
    pub salaire_journalier: SalaireJournalierDUneMaladie,
    pub plafond: PlafondEnSmic,
    pub indemnite: PartDuSalaireJournalier,
    pub maximum: MaximumDUnJour,
}

/// Le montant de principe d'un accident du travail.
#[derive(Debug, Clone)]
pub struct PrincipeAccident {
    pub salaire_journalier: SalaireJournalierDUnAccident,
    pub indemnite: PartDUnAccident,
    pub plafond: PlafondDUnAccident,
    pub taux_forfaitaire: TauxForfaitaire,
}

#[derive(Debug, Clone)]
pub struct IndemnitesDeLaCaisse {
    pub debut_maladie: DebutDesIndemnites,
    pub debut_accident: DebutDesIndemnites,
    pub majoration_d_un_accident: MajorationDUnAccident,
    pub csg: CsgDesIndemnites,
    pub pas_maladie: PremiersJoursAuPas,
    pub pas_accident: PartAuPas,
    pub principe: Principe,
    pub principe_accident: PrincipeAccident,
}

/// CE QUI SE RETIENT D'UNE INDEMNITE JOURNALIERE un jour donne.
#[derive(Debug, Clone, Copy)]
pub struct RetenuesDUneIndemnite {
    csg: Taux,
    crds: Taux,
    csg_deductible: Taux,
}

impl RetenuesDUneIndemnite {
    pub fn total(self) -> Taux {
        self.csg + self.crds
    }

    pub fn nette(self, brute: Par<Montant, Jours>) -> Par<Montant, Jours> {
        (brute - brute.fois_taux(self.total())).au_centime()
    }

    /// La part de la CSG que l'impot ne compte pas.
    pub fn csg_deductible(self) -> Taux {
        self.csg_deductible
    }
}

impl Principe {
    pub fn plafond_du_mois(&self, smic: Par<Montant, Heures>) -> R<Montant> {
        Ok(self.plafond.smic.le_montant(crate::contrat_d_apprentissage::smic_mensuel(smic)?).au_centime())
    }

    /// L'indemnite d'un jour, d'un salaire journalier et du plafond d'un mois.
    pub fn indemnite_d_un_jour(&self, journalier: Par<Montant, Jours>, plafond: Montant) -> Par<Montant, Jours> {
        self.indemnite.part.de(journalier).min(self.maximum_d_un_jour(plafond)).au_centime()
    }

    pub fn maximum_d_un_jour(&self, plafond: Montant) -> Par<Montant, Jours> {
        let annuel = plafond.par(NonNul::<NombreDeMois>::une()) * NombreDeMois::D_UNE_ANNEE;
        self.maximum.part.de(annuel.par(NonNul::<Jours>::une())).au_centime()
    }
}

const PART_DEDUCTIBLE: NomDeDefinition = NomDeDefinition::du_moteur("part_deductible");
const PLEIN: NomDeDefinition = NomDeDefinition::du_moteur("plein");
const CRDS: NomDeCotisation = NomDeCotisation::du_moteur("remboursement_de_la_dette_sociale");

impl Calculs {
    pub fn retenues_d_une_indemnite_journaliere(&self, jour: Jour) -> R<RetenuesDUneIndemnite> {
        let csg = self.mesures.indemnites_journalieres.csg.taux;
        let part = |sur, prelevee_au| PartDesignee { pour: None, colonne: None, sur, qui: None, prelevee_au };
        let lu = |dit: Option<TauxLu>| dit.map(|t| t.taux()).ok_or_else(|| socle::fichiers::absent("ce qui se retient d'une indemnité journalière"));
        Ok(RetenuesDUneIndemnite {
            csg,
            crds: lu(self.taux(&CRDS, &PLEIN, part(Some(Sur::NonDite), None), jour)?)?,
            csg_deductible: lu(self.taux(&CSG, &PART_DEDUCTIBLE, part(None, Some(csg)), jour)?)?,
        })
    }
}

impl ValeurLue for Jour {
    fn de(lu: &Lu) -> Option<Jour> {
        if let Lu::Jour(j) = lu { Some(*j) } else { None }
    }
}

impl ValeurLue for DernieresPaies {
    fn de(lu: &Lu) -> Option<DernieresPaies> {
        if let Lu::DernieresPaies(p) = lu { Some(*p) } else { None }
    }
}

impl ValeurLue for Diviseur<Jours> {
    fn de(lu: &Lu) -> Option<Diviseur<Jours>> {
        if let Lu::Diviseur(d) = lu { Diviseur::dit(*d) } else { None }
    }
}

impl ValeurLue for JoursOuvrables {
    fn de(lu: &Lu) -> Option<JoursOuvrables> {
        match lu {
            Lu::JoursOuvrables(j) => Some(*j),
            Lu::Temps(socle::valeur_de_texte::TempsDit::JoursOuvrables(d)) => Some((*d).into()),
            _ => None,
        }
    }
}

impl Lecteur<'_> {
    pub(super) fn acquisition_des_conges(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<AcquisitionDesConges> {
        let n = notion;
        let [par_mois, au_plus] = textes.sources()[..] else { return Err(socle::fichiers::absent("le texte de l'acquisition des congés")) };
        let de = |s: &crate::source::Source| Fondement::de(vec![s.clone()].into());
        let jours: JoursOuvrables = self.selon(&de(par_mois), &[n("avoir_droit"), n("conge"), n("mois"), n("travail_effectif")], formules, |x| x.posee(Rapport::Vaut))?;
        let maximum_annuel = self.selon(&de(au_plus), &[n("conge"), n("exigible"), n("pouvoir")], formules, |x| x.borne())?;
        Ok(AcquisitionDesConges { jours_par_mois: jours.par(NonNul::<NombreDeMois>::une()), maximum_annuel, source: textes.clone() })
    }

    pub(super) fn indemnites_journalieres(&self, t: &TextesDesIndemnitesJournalieres, formules: &mut Vec<String>) -> R<IndemnitesDeLaCaisse> {
        let n = notion;
        let mut f = Fautes::default();
        let (ij, arret, accident, jour) = (n("indemnite_journaliere"), n("arret_de_travail"), n("accident"), n("jour"));
        let assujetti = Lu::Regle(Regle::Effet(Effet::Assujetti));
        let par_mois = Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::ParMois));

        let textes = &t.debut_maladie.source;
        let debut_maladie = f.note(self.selon(textes, &[n("point_de_depart"), ij.clone(), n("incapacite")], formules, |x| Ok(DebutDesIndemnites { rang: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let tous_les_jours = f.note(self.facon(&t.tous_les_jours.source, &[ij.clone(), n("apres"), n("point_de_depart"), n("incapacite"), jour.clone(), n("ouvrable_ou_non")], formules));
        let textes = &t.debut_accident.source;
        let sujets = [ij.clone(), n("victime"), n("caisse_primaire"), arret.clone(), accident.clone(), n("sans_distinction"), n("jours_ouvrables"), n("dimanches"), n("jour_ferie")];
        let debut_accident = f.note(self.selon(textes, &sujets, formules, |x| Ok(DebutDesIndemnites { rang: x.posee(Rapport::AuMoins)?, source: textes.clone() })));
        let textes = &t.majoration_d_un_accident.source;
        let sujets = [ij.clone(), REMUNERATION, n("quotidienne"), n("apres"), arret.clone(), accident.clone()];
        let majoration_d_un_accident = f.note(self.selon(textes, &sujets, formules, |x| Ok(MajorationDUnAccident { part: x.posee(Rapport::Vaut)?, rang: x.posee(Rapport::AuMoins)?, source: textes.clone() })));

        let textes = &t.csg.source;
        let sujets = [
            assujetti.clone(), n("contribution_au_taux_de"), n("allocation"), n("chomage"), n("avantage"), ij.clone(), n("maladie"), n("maternite"), n("paternite"), n("accueil"), n("adoption"), n("enfant"),
            n("conge_supplementaire_de_naissance"), accident.clone(), n("maladie_professionnelle"),
        ];
        let csg = f.note(self.selon(textes, &sujets, formules, |x| Ok(CsgDesIndemnites { taux: x.posee(Rapport::Vaut)?, source: textes.clone() })));

        let textes = &t.pas_maladie.source;
        let sujets = [
            n("subrogation"), LORSQUE, ij.clone(), n("mutualite_sociale_agricole"), n("ignorer"), SI, n("maladie"), n("affection_de_longue_duree"), n("tolerance"), Lu::Regle(Regle::Seulement), assujetti.clone(), n("retenue_a_la_source"),
            n("de_date_a_date"), n("premier"), jour, arret.clone(),
        ];
        let pas_maladie = f.note(self.selon(textes, &sujets, formules, |x| {
            let (premiers, delai): (Duree<EnMois>, Duree<EnMois>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
            if premiers != delai {
                return Err(x.faute("ses deux délais ne sont pas le même"));
            }
            Ok(PremiersJoursAuPas { jours: x.posee(Rapport::Vaut)?, source: textes.clone() })
        }));
        let textes = &t.pas_accident.source;
        let sujets = [NIE, n("victime"), accident.clone(), n("maladie_professionnelle"), n("connaitre"), assujetti, n("retenue_a_la_source"), Lu::Regle(Regle::AHauteurDe)];
        let pas_accident = f.note(self.selon(textes, &sujets, formules, |x| Ok(PartAuPas { part: x.posee(Rapport::Vaut)?, source: textes.clone() })));

        let p = &t.principe;
        let textes = &p.salaire_journalier.source;
        let sujets = [REMUNERATION, n("avant"), ij.clone(), n("mois_civil"), n("interruption"), LORSQUE, par_mois.clone(), Lu::Regle(Regle::Non)];
        let salaire_journalier = f.note(self.selon(textes, &sujets, formules, |x| Ok(SalaireJournalierDUneMaladie { diviseur: x.posee(Rapport::Vaut)?, paies: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let textes = &p.plafond.source;
        let sujets = [
            Lu::Regle(Regle::DesArrondis(MotDesArrondis::TenuCompte)), REMUNERATION, n("avant"), Lu::DesSeuils(MotDesSeuils::Paie), n("maladie"), n("maternite"), n("invalidite"), n("deces"), DANS_LA_LIMITE_DE, PLAFOND, Lu::Regle(Regle::LeSmic),
            n("dernier"), n("jour"), n("mois_civil"), n("interruption"), n("duree_legale"),
        ];
        let plafond = f.note(self.selon(textes, &sujets, formules, |x| {
            let smic = x.posee(Rapport::Vaut)?;
            if x.posee::<Duree<EnMois>>(Rapport::Vaut)? != Duree::UN_MOIS {
                return Err(x.faute("son plafond n'est pas celui d'un mois"));
            }
            Ok(PlafondEnSmic { smic, source: textes.clone() })
        }));
        let textes = &p.indemnite.source;
        let indemnite = f.note(self.selon(textes, &[ij.clone(), REMUNERATION, n("avant")], formules, |x| Ok(PartDuSalaireJournalier { part: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let textes = &p.maximum.source;
        let maximum = f.note(self.selon(textes, &[ij.clone(), n("pouvoir"), ANNUEL, PLAFOND], formules, |x| Ok(MaximumDUnJour { part: x.posee(Rapport::AuPlus)?, source: textes.clone() })));

        let a = &t.principe_accident;
        let textes = &a.salaire_journalier.source;
        let sujets = [
            REMUNERATION, n("quotidienne"), ij.clone(), Lu::DesSeuils(MotDesSeuils::Paie), n("mois_civil"), n("avant"), arret.clone(), LORSQUE, par_mois, Lu::Regle(Regle::Non), n("pouvoir"), DANS_LA_LIMITE_DE, n("gain_net"), n("victime"),
            n("taux_forfaitaire"),
        ];
        let journalier_d_un_accident = f.note(self.selon(textes, &sujets, formules, |x| Ok(SalaireJournalierDUnAccident { diviseur: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let textes = &a.indemnite.source;
        let part_d_un_accident = f.note(self.selon(textes, &[REMUNERATION, n("quotidienne")], formules, |x| Ok(PartDUnAccident { part: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let textes = &a.plafond.source;
        let sujets = [ij, arret, accident, n("maladie_professionnelle"), REMUNERATION, ANNUEL];
        let plafond_d_un_accident = f.note(self.selon(textes, &sujets, formules, |x| Ok(PlafondDUnAccident { depuis: x.posee(Rapport::Vaut)?, part_du_plafond_annuel: x.posee(Rapport::AuPlus)?, source: textes.clone() })));
        let textes = &a.taux_forfaitaire.source;
        let taux_forfaitaire = f.note(self.selon(textes, &[n("taux_forfaitaire")], formules, |x| Ok(TauxForfaitaire { taux: x.posee(Rapport::Vaut)?, source: textes.clone() })));

        let tout = (|| {
            tous_les_jours?;
            Some(IndemnitesDeLaCaisse {
                debut_maladie: debut_maladie?,
                debut_accident: debut_accident?,
                majoration_d_un_accident: majoration_d_un_accident?,
                csg: csg?,
                pas_maladie: pas_maladie?,
                pas_accident: pas_accident?,
                principe: Principe { salaire_journalier: salaire_journalier?, plafond: plafond?, indemnite: indemnite?, maximum: maximum? },
                principe_accident: PrincipeAccident { salaire_journalier: journalier_d_un_accident?, indemnite: part_d_un_accident?, plafond: plafond_d_un_accident?, taux_forfaitaire: taux_forfaitaire? },
            })
        })();
        f.sinon(tout)
    }
}
