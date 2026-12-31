//! L'ALLOCATION D'UN INTERMITTENT : ce que les annexes VIII et X, et les textes qui les appliquent, en disent.

use super::fin_de_contrat::{Fautes, ANNUEL, DANS_LA_LIMITE_DE, PLAFOND, VAUT};
use super::{notion, Dite, Rapport, ValeurLue, LORSQUE, NIE, REMUNERATION, SI};
use crate::allocation::*;
use crate::grammaire::arrondis::MotDesArrondis as M;
use crate::grammaire::frais::MotDesFrais;
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::seuils::Effet;
use crate::grammaire::{Cas, Lecteur, Lu, MotCalcule, Regle};
use crate::permanents::Fondee;
use crate::source::{Fondement, Source};
use socle::arrondi::{Arrondi, Unite, Vers};
use socle::date::{Duree, EnJours, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::{Cachets, Coefficient, Heures, Jours, Montant, NonNul, Semaines, Taux};
use socle::valeur_de_texte::{Borne, Diviseur, Fois, FractionDeTexte, JourDUneAnnee, Rang};

const fn r(regle: Regle) -> Lu {
    Lu::Regle(regle)
}

const ARRONDI: Lu = r(Regle::DesArrondis(M::Arrondi));
const ENTIER: Lu = r(Regle::DesArrondis(M::A(Unite::Entier)));
const ASSUJETTI: Lu = r(Regle::Effet(Effet::Assujetti));
const TECHNICIEN: Lu = Lu::Cas(Cas::Technicien, true);
const ARTISTE: Lu = Lu::Cas(Cas::Artiste, true);

type Montree<T> = fn(&mut Dite<'_, '_>) -> R<T>;

/// LES PHRASES D'UNE REGLE, lues dans l'ordre ou elle les range : toutes, et leurs fautes ensemble.
struct Paquet<'l, 'a, 'f> {
    lecteur: &'l Lecteur<'a>,
    textes: &'l Fondement,
    sources: std::vec::IntoIter<&'l Source>,
    fautes: &'f mut Fautes,
    formules: &'f mut Vec<String>,
}

impl<'l, 'a> Paquet<'l, 'a, '_> {
    fn suivante(&mut self) -> R<&'l Source> {
        self.sources.next().ok_or_else(|| socle::fichiers::absent("une phrase de l'allocation des intermittents"))
    }

    fn essaie<T>(&mut self, faire: impl FnOnce(&mut Self) -> R<T>) -> Option<T> {
        let fait = faire(self);
        self.fautes.note(fait)
    }

    fn lue<T>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> R<(T, &'l Source)> {
        let s = self.suivante()?;
        let seule = Fondement::de(vec![s.clone()].into());
        Ok((self.lecteur.selon(&seule, sujets, self.formules, |x| prendre(x))?, s))
    }

    fn dit<T>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> Option<T> {
        self.essaie(|p| p.lue(sujets, prendre).map(|(lu, _)| lu))
    }

    /// La phrase, et l'arrondi qu'elle dit.
    fn dit_et_arrondit<T>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> Option<(T, Arrondi)> {
        self.essaie(|p| {
            let (lu, s) = p.lue(sujets, prendre)?;
            Ok((lu, p.lecteur.arrondi_dit(s)?))
        })
    }

    /// La meme phrase dans les deux annexes.
    fn les_deux<T: PartialEq>(&mut self, sujets: &[Lu], prendre: Montree<T>) -> Option<T> {
        let (une, autre) = (self.dit(sujets, prendre), self.dit(sujets, prendre));
        let (une, autre) = (une?, autre?);
        self.accord(une == autre, "les annexes VIII et X ne disent plus la même chose")?;
        Some(une)
    }

    /// Deux phrases du paquet se repondent.
    fn accord(&mut self, tenu: bool, sinon: &str) -> Option<()> {
        self.essaie(|p| match (tenu, p.textes.sources().first()) {
            (true, _) => Ok(()),
            (false, Some(s)) => Err(p.lecteur.faute(s, sinon)),
            (false, None) => Err(socle::fichiers::absent("le texte d'une règle")),
        })
    }

    /// Toutes ses phrases sont lues.
    fn source(mut self) -> Option<Fondement> {
        let reste = self.sources.next().is_some();
        self.accord(!reste, "une phrase de son paquet n'est pas lue")?;
        Some(self.textes.clone())
    }
}

fn fois(x: &mut Dite<'_, '_>) -> R<Fois> {
    x.posee(Rapport::Vaut)
}

fn nombre(x: &mut Dite<'_, '_>) -> R<Coefficient> {
    Ok(fois(x)?.nombre())
}

fn vaut<T: ValeurLue>(x: &mut Dite<'_, '_>) -> R<T> {
    x.posee(Rapport::Vaut)
}

fn au_plus<T: ValeurLue>(x: &mut Dite<'_, '_>) -> R<T> {
    x.posee(Rapport::AuPlus)
}

fn jours(x: &mut Dite<'_, '_>) -> R<Jours> {
    Ok(vaut::<Duree<EnJours>>(x)?.en_jours_comptes())
}

fn cachets(x: &Dite<'_, '_>, n: Fois) -> R<Cachets> {
    Cachets::du_nombre(n.nombre()).ok_or_else(|| x.faute("un nombre de cachets est entier"))
}

fn diviseur<G: socle::grandeurs::Fractionnable>(x: &mut Dite<'_, '_>) -> R<Diviseur<G>> {
    let n = nombre(x)?;
    Diviseur::dit(n).ok_or_else(|| x.faute("rien ne se divise par zéro"))
}

/// Un nombre qu'un exemple ecrit sans son unite.
fn sans_unite<G: socle::grandeurs::Fractionnable>(x: &mut Dite<'_, '_>) -> R<G> {
    Ok(diviseur::<G>(x)?.nombre().grandeur())
}

/// « 0,42 x SR jusqu'à 14 400 € + 0,05 x SR au-delà de 14 400 €, divisé par 5 000 ».
#[derive(PartialEq)]
struct ParTranches<S, D> {
    seuil: S,
    part: Fois,
    au_dela: Fois,
    diviseur: D,
}

fn par_tranches<S: ValeurLue + PartialEq, G: socle::grandeurs::Fractionnable>(x: &mut Dite<'_, '_>) -> R<ParTranches<S, Diviseur<G>>> {
    let (part, seuil, au_dela, depuis) = (fois(x)?, au_plus::<S>(x)?, fois(x)?, x.posee::<S>(Rapport::AuDela)?);
    if seuil != depuis {
        return Err(x.faute("sa seconde tranche ne commence pas où finit la première"));
    }
    Ok(ParTranches { seuil, part, au_dela, diviseur: diviseur(x)? })
}

impl<'a> Lecteur<'a> {
    pub(super) fn allocation(&self, t: &TextesDeLAllocation, formules: &mut Vec<String>) -> R<Allocation> {
        let n = notion;
        let mut fautes = Fautes::default();
        macro_rules! paquet {
            ($textes:expr) => {
                Paquet { lecteur: self, textes: &$textes.source, sources: $textes.source.sources().into_iter(), fautes: &mut fautes, formules: &mut *formules }
            };
        }

        let de_l_affiliation = [n("privation_d_emploi"), ASSUJETTI, n("affiliation"), n("terme"), n("contrat_de_travail"), r(Regle::SousReserve)];
        let requises: Montree<(Borne<Heures>, Duree<EnMois>)> = |x| Ok((x.borne()?, vaut(x)?));

        let mut p = paquet!(t.affiliation);
        let dites = p.les_deux(&de_l_affiliation, requises);
        let source = p.source();
        let affiliation = (|| Some(HeuresQuiOuvrentLeDroit { heures: dites?.0, source: source? }))();

        let mut p = paquet!(t.periode_de_reference);
        let du_guide = p.dit(&[n("heure"), n("terme"), n("contrat_de_travail"), n("ouverture")], |x| Ok((vaut::<Duree<EnMois>>(x)?, vaut(x)?)));
        let des_annexes = p.les_deux(&de_l_affiliation, requises);
        let periode_de_reference = (|| {
            let (mois, duree) = du_guide?;
            p.accord(mois == des_annexes?.1, "le guide et les annexes ne cherchent plus les heures sur la même période")?;
            Some(PeriodeDeReference { duree, source: p.source()? })
        })();

        let mut p = paquet!(t.formation);
        let sujets = [n("action_de_formation"), r(Regle::Sauf), n("remunere"), n("organisme_de_l_assurance_chomage"), n("assimile"), n("heure"), n("affiliation")];
        let part = p.les_deux(&sujets, au_plus::<FractionDeTexte>);
        let imputees = p.dit(&[n("enseignement"), n("contingent"), n("action_de_formation"), n("pouvoir"), n("assimile"), n("heure")], |_| Ok(()));
        let source = p.source();
        let formation = (|| {
            imputees?;
            Some(HeuresDeFormation { part: part?, source: source? })
        })();

        let mut p = paquet!(t.enseignement);
        let retenues = [n("enseignement"), n("contrat_de_travail"), n("etablissement_d_enseignement"), n("affiliation")];
        let portees = [n("age"), n("terme"), n("contrat_de_travail"), n("ouverture"), n("readmission")];
        let par_age: Montree<(Heures, Heures, Borne<Duree<EnMois>>)> = |x| Ok((au_plus(x)?, vaut(x)?, x.borne()?));
        let des_techniciens = (p.dit(&[&retenues[..], &[n("ouvriers"), TECHNICIEN, n("terme")]].concat(), au_plus::<Heures>), p.dit(&[&portees[..], &[n("ouvriers"), TECHNICIEN]].concat(), par_age));
        let des_artistes = (p.dit(&[&retenues[..], &[ARTISTE, r(Regle::YCompris), n("anniversaire"), n("examen_des_droits")]].concat(), au_plus::<Heures>), p.dit(&[&portees[..], &[ARTISTE]].concat(), par_age));
        let enseignement = (|| {
            let ((limite, des_uns), (des_autres, des_artistes)) = ((des_techniciens.0?, des_techniciens.1?), (des_artistes.0?, des_artistes.1?));
            p.accord(limite == des_autres && limite == des_uns.0 && des_uns == des_artistes, "ses phrases ne disent plus la même limite")?;
            Some(HeuresDEnseignement { limite, limite_des_plus_ages: des_uns.1, age: des_uns.2, source: p.source()? })
        })();

        let mut p = paquet!(t.cachet);
        let heures = p.dit(&[LORSQUE, ARTISTE, n("cachet"), n("conversion"), n("heure")], |x| {
            let un = fois(x)?;
            let heures: Heures = vaut(x)?;
            NonNul::de(cachets(x, un)?).map(|un| heures.par(un)).ok_or_else(|| x.faute("elle ne dit pas ce que vaut un cachet"))
        });
        let retenus = p.dit(&[n("cachet"), r(Regle::PrisEnCompte), n("affiliation"), n("mois")], |x| {
            let n = au_plus(x)?;
            cachets(x, n)
        });
        let du_guide = p.dit(&[n("heure"), n("mois_civil"), n("pouvoir"), DANS_LA_LIMITE_DE, PLAFOND, n("cachet"), ARTISTE], |x| {
            let n = fois(x)?;
            cachets(x, n)
        });
        let cachet = (|| {
            p.accord(retenus? == du_guide?, "ses phrases ne retiennent plus le même nombre de cachets")?;
            Some(CachetEnHeures { heures: heures?, par_mois: retenus?, source: p.source()? })
        })();

        let mut p = paquet!(t.limite_mensuelle);
        let sujets = [n("heure"), r(Regle::PrisEnCompte), n("affiliation"), n("limite_du_mois"), n("pouvoir"), n("majore"), LORSQUE, n("plusieurs_employeurs"), n("mois"), VAUT];
        let majoree = p.dit(&sujets, |x| {
            vaut::<Taux>(x)?;
            vaut::<Heures>(x)
        });
        let prorata = p.dit(&[n("duree_du_travail"), n("mensuel"), DANS_LA_LIMITE_DE, r(Regle::Divise), n("jour_calendaire")], diviseur::<Jours>);
        let sujets = [LORSQUE, r(Regle::Seulement), n("couvrir"), n("mois_civil"), n("cachet"), r(Regle::PrisEnCompte), n("mensuel"), DANS_LA_LIMITE_DE, r(Regle::AuProrata), r(Regle::Divise), n("jour_calendaire")];
        let des_cachets = p.dit(&sujets, |x| Ok((nombre(x)?, diviseur::<Jours>(x)?)));
        let d_un_mois = p.dit(&[n("heure"), n("terme"), n("contrat_de_travail"), LORSQUE, r(Regle::CelleCi), n("mois_civil")], |x| {
            vaut::<Duree<EnMois>>(x)?;
            au_plus::<Heures>(x)
        });
        let arrondi_des_cachets = p.essaie(|p| {
            let ((par_mois, jours, donne), s) = p.lue(&[n("cachet")], |x| Ok((nombre(x)?, nombre(x)?, nombre(x)?)))?;
            let par = des_cachets.map(|(_, par)| par).ok_or_else(|| p.lecteur.faute(s, "la formule de son exemple ne se lit pas"))?;
            p.lecteur.arrondi_montre(s, Unite::Entier, &[((Jours::UN * par_mois).par(par.nombre()) * (Jours::UN * jours), Jours::UN * donne)])
        });
        let sujets = [n("heure"), n("mois_civil"), n("pouvoir"), DANS_LA_LIMITE_DE, PLAFOND, n("ouvriers"), TECHNICIEN, n("majore"), SI, n("plusieurs_employeurs"), n("mois")];
        let du_guide = p.dit(&sujets, |x| Ok((vaut::<Heures>(x)?, au_plus::<Heures>(x)?)));
        let limite_mensuelle = (|| {
            let (heures, plusieurs, par) = (d_un_mois?, majoree?, prorata?);
            p.accord(du_guide? == (heures, plusieurs) && des_cachets?.1 == par, "ses phrases ne disent plus la même limite")?;
            Some(LimiteMensuelle { heures, heures_plusieurs_employeurs: plusieurs, jours_du_prorata: par, arrondi_des_cachets: arrondi_des_cachets?, source: p.source()? })
        })();

        let mut p = paquet!(t.jour_indemnise);
        let sujets = [
            r(Regle::ParTant),
            n("journee"),
            n("maternite"),
            n("indemnisation"),
            n("adoption"),
            n("hors_du_contrat"),
            r(Regle::Non),
            n("indemnise"),
            n("regimes_de_prevoyance"),
            n("arret_de_travail"),
            n("maladie"),
            n("affection_de_longue_duree"),
            n("prise_en_charge"),
            n("assurance_maladie"),
            n("accident"),
            n("prolongation"),
            n("apres"),
            n("contrat_de_travail"),
        ];
        let des_annexes = p.les_deux(&sujets, vaut::<Heures>);
        let sujets = [n("donner_lieu"), n("assimile"), n("heure"), n("conge"), n("maternite"), n("indemnise"), n("adoption"), n("hors_du_contrat"), r(Regle::ParTant), r(Regle::ParJour)];
        let du_guide = p.dit(&sujets, |x| {
            vaut::<Duree<EnJours>>(x)?;
            vaut::<Heures>(x)
        });
        let jour_indemnise = (|| {
            let heures = des_annexes?;
            p.accord(du_guide? == heures, "le guide et les annexes ne comptent plus les mêmes heures")?;
            Some(JourIndemnise { heures: heures.par(NonNul::<Jours>::une()), source: p.source()? })
        })();

        let mut p = paquet!(t.arrets_qui_allongent);
        let lue = p.les_deux(&[n("prise_en_charge"), n("assurance_maladie"), r(Regle::Non), n("hors_du_contrat"), n("allonger"), n("affiliation")], |_| Ok(()));
        let source = p.source();
        let arrets_qui_allongent = lue.and(source).map(|source| RegleDesAnnexes { source });

        let mut p = paquet!(t.annexe_appliquee);
        let lue = p.les_deux(&[n("affiliation"), n("plus_eleve"), n("avant"), n("terme"), n("contrat_de_travail")], |_| Ok(()));
        let source = p.source();
        let annexe_appliquee = lue.and(source).map(|source| RegleDesAnnexes { source });

        let mut p = paquet!(t.au_dela_des_limites);
        let lue = p.les_deux(&[n("exclu_du_calcul"), REMUNERATION, n("heure"), r(Regle::Effectue), n("au_dela_des_limites"), r(Regle::AuProrata), LORSQUE, n("mois")], |_| Ok(()));
        let des_cachets = p.dit(&[REMUNERATION, n("cachet"), r(Regle::Effectue), n("mois")], |x| {
            let n = x.posee(Rapport::AuDela)?;
            cachets(x, n)
        });
        let au_dela_des_limites = (|| {
            lue?;
            p.accord(des_cachets? == cachet.as_ref()?.par_mois, "elle n'exclut pas ce qui dépasse la limite d'un mois")?;
            Some(RegleDesAnnexes { source: p.source()? })
        })();

        let mut p = paquet!(t.date_anniversaire);
        let sujets = [
            n("examen_des_droits"),
            r(Regle::Effectue),
            r(Regle::QuelQueSoit),
            n("inscription"),
            n("lendemain"),
            n("anniversaire"),
            n("terme"),
            n("contrat_de_travail"),
            n("ouverture"),
            n("indemnisation"),
            LORSQUE,
            n("privation_d_emploi"),
        ];
        let de_l_annexe = p.dit(&sujets, vaut::<Duree<EnMois>>);
        let de_la_circulaire = p.dit(&[n("anniversaire"), n("terme"), n("de_date_a_date"), n("lendemain"), n("contrat_de_travail"), n("ouverture")], vaut::<Duree<EnMois>>);
        let date_anniversaire = (|| {
            let apres = de_l_annexe?;
            p.accord(de_la_circulaire? == apres, "ses phrases ne disent plus la même date")?;
            Some(DateAnniversaire { apres, source: p.source()? })
        })();

        let mut p = paquet!(t.aj_minimale);
        let sujets = [n("allocation_journaliere"), n("salaire_de_reference"), n("salaire_annuel_de_reference"), n("heures_travaillees"), n("allocation_minimale"), n("les_trois_parties")];
        let montant = p.les_deux(&sujets, vaut::<Montant>);
        let source = p.source();
        let aj_minimale = (|| Some(AjMinimale { montant: montant?, source: source? }))();

        let mut formule = |textes: &Fondee| {
            let mut p = paquet!(textes);
            let a = p.dit(&[n("allocation_minimale"), n("salaire_de_reference"), n("salaire_annuel_de_reference"), r(Regle::Divise)], par_tranches::<Montant, Montant>);
            let b = p.dit(&[n("allocation_minimale"), n("heures_travaillees"), r(Regle::Divise)], par_tranches::<Heures, Heures>);
            let c = p.dit(&[n("allocation_minimale")], fois);
            let plancher = p.dit(&[n("allocation_journaliere"), n("pouvoir"), r(Regle::SousReserve)], |x| x.posee::<Montant>(Rapport::AuMoins));
            let source = p.source();
            let (a, b) = (a?, b?);
            Some(Formule {
                seuil_du_salaire: a.seuil,
                part_du_salaire: a.part,
                part_du_salaire_au_dela: a.au_dela,
                diviseur_du_salaire: a.diviseur,
                seuil_des_heures: b.seuil,
                part_des_heures: b.part,
                part_des_heures_au_dela: b.au_dela,
                diviseur_des_heures: b.diviseur,
                part_fixe: c?,
                plancher: plancher?,
                source: source?,
            })
        };
        let (viii, x) = (formule(&t.viii), formule(&t.x));

        let mut p = paquet!(t.readmission);
        let sujets = [LORSQUE, n("avant"), n("prise_en_charge"), NIE, n("pouvoir"), n("affiliation"), n("majore"), n("terme"), n("contrat_de_travail")];
        let de_plus = p.les_deux(&sujets, |x| Ok((vaut::<Heures>(x)?, vaut::<Duree<EnJours>>(x)?, x.posee::<Rang<EnJours>>(Rapport::AuDela)?.duree())));
        let subordonnee = p.dit(&[n("ouverture"), n("indemnisation"), n("readmission"), n("subordonner"), n("apres"), n("terme"), n("contrat_de_travail"), n("avant")], |_| Ok(()));
        let adaptes = [LORSQUE, n("parametres_fixes"), n("diviseur"), n("les_deux_branches"), n("modifier"), n("heure")];
        let de_la_branche_a = p.dit(&[&adaptes[..], &[n("branche_a"), r(Regle::LeSmic), n("horaire")]].concat(), |_| Ok(()));
        let de_la_branche_b = p.dit(&[&adaptes[..], &[n("branche_b")]].concat(), |_| Ok(()));
        let readmission = (|| {
            let (heures_par_periode, jours_par_periode, depuis) = de_plus?;
            subordonnee.and(de_la_branche_a).and(de_la_branche_b)?;
            p.accord(depuis == periode_de_reference.as_ref()?.duree, "elle ne commence pas où finit la période de référence")?;
            Some(Readmission { heures_par_periode, jours_par_periode, source: p.source()? })
        })();

        let assiette = [REMUNERATION, Lu::Calcule(MotCalcule::AssietteDuChomage), VAUT, PLAFOND];

        let mut p = paquet!(t.limite_du_salaire);
        let sujets = [n("salaire_de_reference"), n("pouvoir"), REMUNERATION, n("mensuel"), n("plafonne"), n("mois"), n("incomplet"), n("compter"), DANS_LA_LIMITE_DE, r(Regle::AuProrata)];
        let limite = p.les_deux(&sujets, |_| Ok(()));
        let plafonds_par_paie = p.dit(&assiette, au_plus::<Fois>);
        let sujets = [REMUNERATION, ASSUJETTI, n("plafonne"), n("mensuel"), NIE, n("couvrir"), n("mois_civil"), DANS_LA_LIMITE_DE, PLAFOND, n("quotidienne"), r(Regle::Divise)];
        let jours_de_l_annee = p.dit(&sujets, |x| {
            let mois = nombre(x)?;
            let (plafond, de_l_exemple, jours) = (sans_unite::<Montant>(x)?, nombre(x)?, diviseur::<Jours>(x)?);
            let (donne, _): (Montant, Jour) = (vaut(x)?, vaut(x)?);
            let par_jour = (plafond * mois).par(jours.nombre()) * Jours::UN;
            match mois == de_l_exemple && par_jour.au_centime() == donne {
                true => Ok(jours),
                false => Err(x.faute("son exemple ne suit pas sa formule")),
            }
        });
        let source = p.source();
        let limite_du_salaire = (|| {
            limite?;
            Some(LimiteDuSalaire { plafonds_par_paie: plafonds_par_paie?, jours_de_l_annee: jours_de_l_annee?, source: source? })
        })();

        let mut p = paquet!(t.plafond);
        let chomage = Lu::Calcule(MotCalcule::Cotisation(crate::mots::NomDeCotisation::du_moteur("assurance_chomage")));
        let part = p.les_deux(&[n("allocation_journaliere"), PLAFOND, ANNUEL, chomage], |x| Ok((au_plus::<Taux>(x)?, vaut::<FractionDeTexte>(x)?)));
        let plafonds = p.dit(&assiette, au_plus::<Fois>);
        let du_guide = p.dit(&[n("allocation_journaliere"), n("pouvoir")], |x| Ok((au_plus::<Montant>(x)?, vaut::<Jour>(x)?)));
        let source = p.source();
        let plafond = (|| {
            du_guide?;
            let (part, par_jour) = part?;
            Some(PlafondDeLAllocation { part, plafonds_de_la_securite_sociale: plafonds?, par_jour, source: source? })
        })();

        let mut p = paquet!(t.activite_reprise.cumul);
        let sujets = [REMUNERATION, n("mois_civil"), n("cumul"), n("allocation_journaliere"), n("jours_indemnisables"), n("mois"), PLAFOND, n("mensuel")];
        let plafonds_mensuels = p.les_deux(&sujets, au_plus::<Fois>);
        let sujets = [
            LORSQUE,
            REMUNERATION,
            n("allocation"),
            n("chomage"),
            n("jours_indemnisables"),
            r(Regle::AuDelaDe),
            n("cumul"),
            n("indemnise"),
            r(Regle::DeLaTaxe(MotDeLaTaxe::DifferenceEntre)),
            n("mois_civil"),
            PLAFOND,
            ARRONDI,
            ENTIER,
            n("plus_eleve"),
            n("quotient"),
            n("difference"),
            n("allocation_journaliere"),
        ];
        let arrondi = p.dit_et_arrondit(&sujets, |_| Ok(()));
        let exemple = p.dit(&[n("jour"), n("realite"), n("indemnise"), r(Regle::Divise), ARRONDI, n("apres"), n("cumul"), n("allocation")], |x| {
            let (difference, allocation, quotient): (Montant, Montant, Coefficient) = (vaut(x)?, vaut(x)?, nombre(x)?);
            let (jours, _, _): (Jours, Montant, socle::mois::MoisDeLAnnee) = (jours(x)?, vaut(x)?, vaut(x)?);
            Ok((difference == allocation * quotient, Jours::UN * quotient, jours))
        });
        let cumul = (|| {
            let (((), arrondi), (juste, quotient, jours)) = (arrondi?, exemple?);
            p.accord(juste && arrondi.de(quotient) == jours, "l'exemple de la circulaire ne suit pas la règle")?;
            Some(CumulDuSalaireEtDeLAllocation { plafonds_mensuels: plafonds_mensuels?, arrondi, source: p.source()? })
        })();

        let mut reprise = |textes: &Fondee| {
            let mut p = paquet!(textes);
            let sujets = [
                LORSQUE,
                n("exercice_d_une_activite"),
                n("jour"),
                n("mois_civil"),
                n("heure"),
                r(Regle::Effectue),
                r(Regle::ParTant),
                r(Regle::ParJour),
                n("jours_indemnisables"),
                r(Regle::DeLaTaxe(MotDeLaTaxe::DifferenceEntre)),
                n("jour_calendaire"),
                n("mois"),
                n("affecte"),
                n("coefficient"),
            ];
            let retires = p.dit(&sujets, |x| Ok((vaut::<Heures>(x)?, fois(x)?)));
            let sujets = [LORSQUE, n("exercice_d_une_activite"), n("mois_civil"), n("heure"), r(Regle::Effectue), r(Regle::ParTant), r(Regle::ParJour), n("aucune_indemnisation")];
            let aucun = p.dit(&sujets, |x| Ok((x.borne::<Duree<EnJours>>()?, vaut::<Heures>(x)?)));
            let sujets = [n("salaire_journalier_moyen"), n("quotient"), n("salaire_de_reference"), n("salaire_annuel_de_reference"), n("jour"), n("heure"), r(Regle::ParTant), r(Regle::ParJour)];
            let du_salaire = p.dit(&sujets, vaut::<Heures>);
            let ((heures, coefficient), (jours_sans_allocation, de_meme)) = (retires?, aucun?);
            p.accord(heures == de_meme && heures == du_salaire?, "ses phrases ne comptent plus la même journée")?;
            Some(ActiviteReprise { heures_par_jour: heures.par(NonNul::<Jours>::une()), coefficient, jours_sans_allocation: jours_sans_allocation.reportee(Duree::en_jours_comptes), source: p.source()? })
        };
        let (viii_reprise, x_reprise) = (reprise(&t.activite_reprise.viii), reprise(&t.activite_reprise.x));

        let mut p = paquet!(t.participation);
        let taux = p.les_deux(&[n("participation"), n("salaire_journalier_moyen"), n("prelevement"), n("allocation")], vaut::<Taux>);
        let limite = p.dit(&[n("prelevement"), NIE, n("pouvoir"), n("allocation_journaliere"), r(Regle::InferieurA), n("allocation_minimale")], |_| Ok(()));
        let source = p.source();
        let participation = (|| {
            limite?;
            Some(Participation { taux: taux?, source: source? })
        })();

        let mut p = paquet!(t.delai_d_attente);
        let attente = p.dit(&[n("prise_en_charge"), n("reporter"), n("terme"), n("delai_d_attente")], jours);
        let au_plus_sur = p.dit(&[n("delai_d_attente"), n("ouverture"), n("readmission"), LORSQUE], |x| Ok((au_plus::<Duree<EnJours>>(x)?.en_jours_comptes(), vaut(x)?)));
        let ordre = p.dit(&[n("ordre"), n("differe"), n("delai_d_attente"), n("franchise_de_conges"), n("franchise")], |_| Ok(()));
        let delai_d_attente = (|| {
            ordre?;
            let (jours, (au_plus, sur)) = (attente?, au_plus_sur?);
            p.accord(jours == au_plus, "ses phrases ne disent plus le même délai")?;
            Some(DelaiDAttente { jours, sur, source: p.source()? })
        })();

        let mut p = paquet!(t.arrondi);
        let de_chaque_partie = p.essaie(|p| {
            let (a, s) = p.lue(&[r(Regle::Divise)], |x| {
                let aj: Montant = sans_unite(x)?;
                let (part, jusqu_a, au_dela, reste): (Fois, Montant, Fois, Montant) = (fois(x)?, vaut(x)?, fois(x)?, vaut(x)?);
                let par: Diviseur<Montant> = diviseur(x)?;
                Ok((aj.par(par.nombre()) * (part.le_montant(jusqu_a) + au_dela.le_montant(reste)), vaut::<Montant>(x)?))
            })?;
            let (c, _) = p.lue(&[], |x| {
                let aj: Montant = sans_unite(x)?;
                Ok((fois(x)?.le_montant(aj), vaut::<Montant>(x)?))
            })?;
            let (de_l_annee, _) = p.lue(&[r(Regle::Divise), n("deduction")], |x| {
                let salaire: Montant = sans_unite(x)?;
                let (periode, conges, de_nouveau) = (nombre(x)?, nombre(x)?, nombre(x)?);
                let hors_conges = NonNul::de(Jours::UN * periode - Jours::UN * conges).ok_or_else(|| x.faute("rien ne se divise par zéro"))?;
                Ok((salaire.par(hors_conges) * (Jours::UN * de_nouveau), vaut::<Montant>(x)?))
            })?;
            p.lecteur.arrondi_montre(s, Unite::Centime, &[a, c, de_l_annee])
        });
        let source = p.source();
        let arrondi = (|| Some(ArrondiDeLAllocation { de_chaque_partie: de_chaque_partie?, source: source? }))();

        let mut p = paquet!(t.franchise_conges);
        let sujets = [n("prise_en_charge"), r(Regle::NEst), n("expiration"), n("franchise"), n("franchise_de_conges"), n("jour"), n("conge"), n("acquis"), r(Regle::ParTant), n("travaille")];
        let acquise = p.dit(&sujets, |x| Ok((nombre(x)?, jours(x)?, au_plus::<Duree<EnJours>>(x)?.en_jours_comptes())));
        let sujets = [n("franchise"), r(Regle::ParTant), n("mois"), LORSQUE, n("jour"), n("conge"), n("acquis"), n("epuiser")];
        let de_l_annexe = p.dit(&sujets, |x| Ok((jours(x)?, x.borne::<Duree<EnJours>>()?.nombre(), jours(x)?, x.posee::<Duree<EnJours>>(Rapport::AuDela)?)));
        let du_guide = p.dit(&[r(Regle::DeLaTaxe(MotDeLaTaxe::ParMois)), n("forfait"), n("franchise"), n("mois"), SI], |x| Ok((jours(x)?, x.borne::<Duree<EnJours>>()?, jours(x)?, x.posee::<Duree<EnJours>>(Rapport::AuDela)?)));
        let entiere = p.dit_et_arrondit(&[n("jour"), ARRONDI, n("nombre_entier_obtenu"), n("travaille"), n("travail_effectif")], nombre);
        let reportee = p.dit(&[n("forfait"), r(Regle::Non), n("appliquer"), n("reporter"), r(Regle::MoisSuivant), n("s_ajouter"), n("mois")], |x| vaut::<Duree<EnMois>>(x).map(|_| ()));
        let franchise_conges = (|| {
            reportee?;
            let ((par_periode, travailles, plafond), (forfait, seuil, au_dela, depuis), (dit, arrondi)) = (acquise?, du_guide?, entiere?);
            p.accord(de_l_annexe? == (forfait, seuil.nombre(), au_dela, depuis) && dit == par_periode && depuis == seuil.nombre(), "le guide et l'annexe ne disent plus la même franchise")?;
            Some(FranchiseDeConges {
                jours_de_conges: Jours::UN * par_periode,
                par_jours_travailles: travailles,
                plafond,
                forfait,
                forfait_au_dela: au_dela,
                arrondi,
                seuil_du_forfait: seuil.reportee(Duree::en_jours_comptes),
                source: p.source()?,
            })
        })();

        let mut p = paquet!(t.franchise_salaires);
        let sujets = [
            n("prise_en_charge"),
            r(Regle::NEst),
            n("expiration"),
            n("franchise"),
            REMUNERATION,
            n("ouverture"),
            n("dernier"),
            n("readmission"),
            n("salaire_journalier_moyen"),
            n("smic_journalier"),
            n("jour"),
            n("hebdomadaire"),
            n("deduction"),
            r(Regle::Divise),
            n("smic_mensuel"),
        ];
        let calculee = p.dit(&sujets, |x| Ok((vaut::<Heures>(x)?, jours(x)?, fois(x)?, jours(x)?)));
        let sujets = [n("franchise"), n("repartir"), n("indemnisation"), n("jour"), LORSQUE, n("expiration"), NIE, n("epuiser"), n("reporter"), n("mois")];
        let repartie = p.dit(&sujets, |x| Ok((vaut::<Duree<EnMois>>(x)?, vaut::<Duree<EnMois>>(x)?)));
        let entiere = p.dit_et_arrondit(&[ARRONDI, ENTIER, r(Regle::DesArrondis(M::Vers(Vers::LeBas)))], |_| Ok(()));
        let des_smic = [r(Regle::LeSmic), n("terme"), n("contrat_de_travail"), n("ouverture"), n("horaire"), r(Regle::Divise), ARRONDI, r(Regle::DesArrondis(M::A(Unite::Centime))), r(Regle::DesArrondis(M::Vers(Vers::LePlusProche)))];
        let du_mois = p.dit(&[&des_smic[..], &[n("smic_mensuel"), n("hebdomadaire")]].concat(), |x| {
            let (heures, de_nouveau): (Heures, Heures) = (vaut(x)?, sans_unite(x)?);
            let (semaines, mois) = (nombre(x)?, nombre(x)?);
            let (_, _): (Montant, Jour) = (vaut(x)?, vaut(x)?);
            Ok((heures, de_nouveau, semaines, mois))
        });
        let du_jour = p.dit(&[&des_smic[..], &[n("smic_journalier")]].concat(), |x| {
            let (heures, jours) = (sans_unite::<Heures>(x)?, nombre(x)?);
            let (_, _): (Montant, Jour) = (vaut(x)?, vaut(x)?);
            Ok((heures, jours))
        });
        let sujets = [n("franchise"), REMUNERATION, n("mensuel"), n("jour"), ARRONDI, ENTIER, n("plus_eleve"), r(Regle::Divise), n("mois_civil"), n("indemnisation"), n("a_concurrence")];
        let par_mois = p.dit_et_arrondit(&sujets, au_plus::<Duree<EnMois>>);
        let franchise_salaires = (|| {
            let ((heures, deduits, smic_journaliers, de_nouveau), (mois, ces_mois), ((), arrondi)) = (calculee?, repartie?, entiere?);
            let ((des_heures, en_nombre, ..), (du_jour, _), (limite, arrondi_du_mois)) = (du_mois?, du_jour?, par_mois?);
            let accord = deduits == de_nouveau && mois == ces_mois && mois == limite && heures == des_heures && en_nombre == heures && en_nombre == du_jour;
            p.accord(accord, "ses phrases ne disent plus la même franchise")?;
            Some(FranchiseDeSalaires { jours_deduits: deduits, heures_par_semaine: heures.par(NonNul::<Semaines>::une()), smic_journaliers, mois_de_repartition: mois, arrondi, arrondi_du_mois, source: p.source()? })
        })();

        let mut p = paquet!(t.contributions);
        let prelevee = [n("prelevement"), n("brut"), n("allocation"), n("apres"), n("abattement")];
        let deux_taux: Montree<(Taux, Taux)> = |x| Ok((vaut(x)?, vaut(x)?));
        let csg = p.dit(&[&prelevee[..], &[n("csg"), Lu::DesFrais(MotDesFrais::FraisProfessionnels)]].concat(), deux_taux);
        let csg_reduite = p.dit(&[n("pouvoir"), n("exoneration"), n("partiel"), n("csg"), ASSUJETTI, n("taux_minore")], vaut::<Taux>);
        let crds = p.dit(&[&prelevee[..], &[n("crds")]].concat(), deux_taux);
        let plancher = p.dit(&[n("prelevement"), n("csg"), NIE, n("reduction"), n("allocation"), r(Regle::InferieurA), n("smic_journalier"), VAUT], vaut::<Montant>);
        let exonere = p.dit(&[n("pouvoir"), n("exoneration"), n("crds")], |_| Ok(()));
        let base = p.dit(&[n("exoneration")], vaut::<Montant>);
        let assiette = p.dit(&[], |x| Ok((vaut::<Montant>(x)?, vaut::<Montant>(x)?, vaut::<Taux>(x)?)));
        let montant = p.dit(&[n("csg")], |x| Ok((vaut::<Montant>(x)?, vaut::<Montant>(x)?, vaut::<Taux>(x)?)));
        let contributions = (|| {
            exonere?;
            let ((csg, abattement), (crds, de_meme)) = (csg?, crds?);
            let ((assiette, base_reprise, part), (montant, assiette_reprise, taux)) = (assiette?, montant?);
            let exemple = base? == base_reprise && assiette == assiette_reprise && part == Coefficient::UN.en_taux() - abattement && taux == csg;
            let exemple = exemple && base_reprise.fois_taux(part).au_centime() == assiette && assiette.fois_taux(taux).au_centime() == montant;
            p.accord(abattement == de_meme && exemple, "ses phrases ne disent plus le même calcul")?;
            Some(ContributionsSurLAllocation { abattement, csg, csg_reduite: csg_reduite?, crds, plancher: plancher?, source: p.source()? })
        })();

        let mut p = paquet!(t.indemnite_conges);
        let par_jour = p.dit(&[n("indemnite_journaliere"), n("conge"), n("quotidienne"), n("moyenne"), n("annee_suivante")], |x| Ok((vaut::<JourDUneAnnee>(x)?, vaut::<JourDUneAnnee>(x)?)));
        let part = p.dit(&[n("brut"), n("indemnite"), n("conge")], vaut::<Taux>);
        let nette = p.dit(&[n("cotisations_salariales"), n("deduction"), n("net")], |_| Ok(()));
        let source = p.source();
        let indemnite_conges = (|| {
            par_jour?;
            nette?;
            Some(IndemniteDeConges { part_de_la_base: part?, source: source? })
        })();

        fautes.sinon((|| {
            Some(Allocation {
                affiliation: affiliation?,
                periode_de_reference: periode_de_reference?,
                formation: formation?,
                enseignement: enseignement?,
                cachet: cachet?,
                limite_mensuelle: limite_mensuelle?,
                jour_indemnise: jour_indemnise?,
                arrets_qui_allongent: arrets_qui_allongent?,
                annexe_appliquee: annexe_appliquee?,
                au_dela_des_limites: au_dela_des_limites?,
                date_anniversaire: date_anniversaire?,
                aj_minimale: aj_minimale?,
                viii: viii?,
                x: x?,
                readmission: readmission?,
                limite_du_salaire: limite_du_salaire?,
                plafond: plafond?,
                activite_reprise: ActivitesReprises { cumul: cumul?, viii: viii_reprise?, x: x_reprise? },
                participation: participation?,
                delai_d_attente: delai_d_attente?,
                arrondi: arrondi?,
                franchise_conges: franchise_conges?,
                franchise_salaires: franchise_salaires?,
                contributions: contributions?,
                indemnite_conges: indemnite_conges?,
            })
        })())
    }
}
