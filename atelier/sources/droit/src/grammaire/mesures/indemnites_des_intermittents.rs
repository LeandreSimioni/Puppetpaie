//! LES INDEMNITES JOURNALIERES D'UN INTERMITTENT, maternite et maladie : ce que leurs textes en disent.

use super::fin_de_contrat::{Fautes, DANS_LA_LIMITE_DE, PLAFOND};
use super::paquet::Paquet;
use super::{notion, Dite, Rapport, LORSQUE, NIE, REMUNERATION, SI};
use crate::cumul::NatureDeLaPeriode;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::{Cas, Lecteur, Lu, Regle};
use crate::maladie::{IndemnitesAuPlus, Maladie, TextesDeLaMaladie};
use crate::maternite::*;
use socle::date::{Duree, EnJours, EnMois};
use socle::echec::R;
use socle::grandeurs::{Cachets, Coefficient, NonNul};
use socle::valeur_de_texte::{Borne, Diviseur, Fois, FractionDeTexte, IndemnitesJournalieres, JourDUneAnnee, Rang};

const SMIC: Lu = Lu::Regle(Regle::LeSmic);
const ASSUJETTI: Lu = Lu::Regle(Regle::Effet(Effet::Assujetti));

fn vaut<T: super::ValeurLue>(x: &mut Dite<'_, '_>) -> R<T> {
    x.posee(Rapport::Vaut)
}

fn salaire(x: &mut Dite<'_, '_>, smic_du: fn(&mut Dite<'_, '_>) -> R<JourDuSmic>) -> R<SalaireQuiOuvre> {
    Ok(SalaireQuiOuvre { mois_civils: vaut(x)?, fois_le_smic: Borne::au_moins(x.posee::<Fois>(Rapport::AuMoins)?), smic_du: smic_du(x)? })
}

fn heures(x: &mut Dite<'_, '_>) -> R<HeuresQuiOuvrent> {
    Ok(HeuresQuiOuvrent { heures: x.borne()?, mois_civils: vaut(x)?, jours: vaut(x)? })
}

fn du_premier_jour(x: &mut Dite<'_, '_>) -> R<JourDuSmic> {
    match vaut::<Rang<EnJours>>(x)?.duree().avant_ce_rang() == Duree::NULLE {
        true => Ok(JourDuSmic::PremierDeLaPeriode),
        false => Err(x.faute("son SMIC n'est pas celui du premier jour")),
    }
}

fn cachets(x: &mut Dite<'_, '_>) -> R<Borne<Cachets>> {
    let n = vaut::<Fois>(x)?.nombre();
    Cachets::du_nombre(n).map(Borne::au_moins).ok_or_else(|| x.faute("un nombre de cachets est entier"))
}

impl Lecteur<'_> {
    pub(super) fn maternite(&self, t: &TextesDeLaMaternite, formules: &mut Vec<String>) -> R<Maternite> {
        let n = notion;
        let mut fautes = Fautes::default();
        macro_rules! paquet {
            ($textes:expr) => {
                Paquet::de(self, $textes, &mut fautes, &mut *formules)
            };
        }
        let des_cotisations = [n("maladie"), n("maternite"), n("invalidite"), n("deces"), REMUNERATION, n("mois_civil"), Lu::Regle(Regle::Vaut), SMIC, n("droits")];

        let mut p = paquet!(&t.ouverture);
        let sujets = [&des_cotisations[..], &[n("indemnite_journaliere"), n("assurance_maladie"), n("interruption"), n("allocation_journaliere"), n("assurance_maternite"), n("avant"), Lu::Regle(Regle::Effectue)]].concat();
        let courte = p.dit(&sujets, |x| Ok((vaut::<Duree<EnMois>>(x)?, salaire(x, du_premier_jour)?, heures(x)?)));
        let sujets = [&des_cotisations[..], &[n("professions"), n("remplir"), n("saisonnier"), n("discontinu"), NIE, n("duree_du_travail"), n("prestation"), SI, n("avant"), n("debut"), Lu::Regle(Regle::Effectue), n("continu")]].concat();
        let longue = p.dit(&sujets, |x| Ok((salaire(x, |x| vaut::<JourDUneAnnee>(x).map(JourDuSmic::AvantLaPeriode))?, heures(x)?)));
        p.source();

        let mut p = paquet!(&t.cachets);
        let sujets = [Lu::Cas(Cas::Artiste, true), n("musiciens"), n("remplir"), SI, n("cachet")];
        let (de_la_courte, de_la_longue) = (p.dit(&sujets, cachets), p.dit(&sujets, cachets));
        p.source();

        let mut p = paquet!(&t.heures_d_un_cachet);
        let d_un_cachet = p.dit(&[LORSQUE, n("cumul"), REMUNERATION, n("cachet"), n("droit_commun"), Lu::Regle(Regle::PrisEnCompte)], |x| Ok(vaut::<socle::grandeurs::Heures>(x)?.par(NonNul::<Cachets>::une())));
        p.source();

        let (accouchement, ij, assurance) = (n("accouchement"), n("indemnite_journaliere"), n("assurance_maternite"));
        let mut p = paquet!(&t.affiliation);
        let affiliation = p.dit(&[n("affiliation"), accouchement.clone(), ij.clone(), assurance.clone()], vaut::<Duree<EnMois>>);
        p.source();
        let mut p = paquet!(&t.examen);
        let examen = p.dit(&[n("ouverture"), n("droits"), n("prestation"), assurance, n("debut"), n("avant"), accouchement.clone(), n("repos_prenatal")], vaut::<Rang<EnMois>>);
        p.source();

        let mut p = paquet!(&t.gain);
        let sujets = [REMUNERATION, n("avant"), ij.clone(), n("mois_civil"), n("interruption"), LORSQUE, NIE, n("continu"), n("saisonnier")];
        let gain = p.dit(&sujets, |x| {
            let (part, mois): (FractionDeTexte, Duree<EnMois>) = (vaut(x)?, vaut(x)?);
            let diviseur = part.diviseur().and_then(Diviseur::dit).ok_or_else(|| x.faute("elle ne divise pas le gain"))?;
            Ok((diviseur, mois))
        });
        p.source();
        let mut p = paquet!(&t.salaires_retenus);
        let sujets = [
            REMUNERATION, Lu::Regle(Regle::PrisEnCompte), Lu::DesSeuils(MotDesSeuils::Paie), n("maladie"), n("maternite"), n("invalidite"), n("deces"), DANS_LA_LIMITE_DE, PLAFOND, n("dernier"), n("jour"), n("mois_civil"), n("avant"),
            n("interruption"),
        ];
        p.dit(&sujets, |_| Ok(()));
        p.source();

        let mut p = paquet!(&t.diviseur);
        p.dit(&[n("gain_journalier"), Lu::Regle(Regle::EnDivisant), REMUNERATION, n("ouvrable_ou_non"), ASSUJETTI], |_| Ok(()));
        p.dit(&[n("indemnise"), n("assurance_maladie"), n("organisme_de_l_assurance_chomage"), n("soustrait"), n("diviseur"), n("jour_calendaire")], |_| Ok(()));
        p.source();
        let mut p = paquet!(&t.maximum);
        p.dit(&[ij.clone(), DANS_LA_LIMITE_DE, PLAFOND, n("appliquer"), REMUNERATION, n("avant"), ASSUJETTI], |_| Ok(()));
        p.source();

        let mut p = paquet!(&t.duree);
        let sujets = [n("debut"), n("avant"), accouchement, n("terme"), n("apres"), ij, n("repos"), Lu::Regle(Regle::SousReserveQue), n("cesser"), n("indemnisation")];
        let duree = p.dit(&sujets, |x| {
            let duree = DureeDuConge { avant: vaut(x)?, apres: vaut(x)? };
            // Le repos qu'il faut prendre tient dans ce conge.
            match x.posee::<Duree<EnJours>>(Rapport::AuMoins)? <= duree.avant.plus(duree.apres) {
                true => Ok(duree),
                false => Err(x.faute("son repos dépasse le congé")),
            }
        });
        p.source();

        fautes.sinon((|| {
            let ((mois_d_arret, salaire, heures), (salaire_long, heures_longues), (diviseur, mois_du_gain)) = (courte?, longue?, gain?);
            Some(Maternite {
                courte: SeuilsDOuverture { salaire, heures, cachets: de_la_courte? },
                longue: SeuilsDOuverture { salaire: salaire_long, heures: heures_longues, cachets: de_la_longue? },
                mois_d_arret,
                heures_d_un_cachet: d_un_cachet?,
                affiliation: affiliation?,
                examen: examen?,
                mois_du_gain,
                diviseur,
                duree: duree?,
            })
        })())
    }

    /// `ouverts` : les mois d'arret que la courte periode ouvre.
    pub(super) fn maladie(&self, t: &TextesDeLaMaladie, ouverts: Duree<EnMois>, formules: &mut Vec<String>) -> R<Maladie> {
        let n = notion;
        let mut fautes = Fautes::default();
        let mut p = Paquet::de(self, &t.apres_la_courte, &mut fautes, &mut *formules);
        let sujets = [LORSQUE, n("arret_de_travail"), n("prolongation"), n("continu"), n("droits"), n("indemnite_journaliere"), n("apres"), n("incapacite"), n("affiliation")];
        let au_dela = p.dit(&sujets, |x| Ok((x.posee::<Rang<EnMois>>(Rapport::AuDela)?, vaut::<Rang<EnMois>>(x)?, x.posee::<Duree<EnMois>>(Rapport::AuMoins)?)));
        p.accord(au_dela.as_ref().is_none_or(|(au_dela, apres, _)| au_dela == apres && au_dela.duree() == ouverts), "elle ne reprend pas où s'arrête la courte période");
        p.source();
        let mut p = Paquet::de(self, &t.au_plus, &mut fautes, &mut *formules);
        let au_plus = p.dit(&[n("indemnite_journaliere"), n("pouvoir")], |x| {
            let sur = x.posee(Rapport::Sur)?;
            let n: Coefficient = x.posee::<Fois>(Rapport::AuPlus)?.nombre();
            let indemnites = IndemnitesJournalieres::dites(n).map(Borne::au_plus).ok_or_else(|| x.faute("un nombre d'indemnités est entier"))?;
            Ok((indemnites, sur))
        });
        let sauf = p.essaie(|p| {
            let sujets = [n("affection"), Lu::Regle(Regle::Non), n("pouvoir"), n("maladie"), n("indemnite_journaliere"), n("chiffre_determine")];
            let ((), s) = p.lue(&sujets, |_| Ok(()))?;
            match p.lecteur.lire(s)?.contains(&Lu::Article("L324-1".to_string())) {
                true => Ok(NatureDeLaPeriode::AffectionDeLongueDuree),
                false => Err(p.lecteur.faute(s, "elle n'excepte plus les affections de longue durée")),
            }
        });
        p.source();
        fautes.sinon((|| {
            let ((_, _, affiliation_apres), (indemnites, sur)) = (au_dela?, au_plus?);
            Some(Maladie { affiliation_apres, au_plus: IndemnitesAuPlus { indemnites, sur, sauf: sauf? } })
        })())
    }
}
