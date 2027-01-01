//! LES FETES, LES ECHEANCES, LES DELAIS ET LES PLAFONDS D'UNE QUOTITE : ce que leurs textes en disent.

use super::fin_de_contrat::Fautes;
use super::paquet::Paquet;
use super::{notion, Dite, Rapport, LORSQUE, NIE, REMUNERATION, SI};
use crate::echeancier::*;
use crate::feries::{Fete, TextesDesFetes};
use crate::grammaire::seuils::Effet;
use crate::grammaire::{Lecteur, Lu, Regle};
use crate::natures::{PlafondDUneUnite, QuotiteDuContrat, UniteDeQuotite};
use crate::obligations::*;
use crate::source::Fondement;
use socle::date::{Duree, EnJours};
use socle::echec::R;
use socle::feries::{FeteDuCalendrier, QuandDUneFete};
use socle::grandeurs::{Heures, Jours};
use socle::paris::DelaiEnHeures;
use socle::valeur_de_texte::{DernierJour, Fois, JourDUneAnnee};

const FETES: [(&str, FeteDuCalendrier); 6] = [
    ("lundi_de_paques", FeteDuCalendrier::LundiDePaques),
    ("ascension", FeteDuCalendrier::Ascension),
    ("lundi_de_pentecote", FeteDuCalendrier::LundiDePentecote),
    ("assomption", FeteDuCalendrier::Assomption),
    ("toussaint", FeteDuCalendrier::Toussaint),
    ("noel", FeteDuCalendrier::Noel),
];

const DATE_CERTAINE: &str = "date_certaine";

fn vaut<T: super::ValeurLue>(x: &mut Dite<'_, '_>) -> R<T> {
    x.posee(Rapport::Vaut)
}

impl Lecteur<'_> {
    pub(super) fn fetes(&self, t: &TextesDesFetes, formules: &mut Vec<String>) -> R<Vec<Fete>> {
        let n = notion;
        let mut fautes = Fautes::default();
        let mut lues = Vec::new();
        for f in &t.jours {
            let mut p = Paquet::de(self, &f.quand, &mut fautes, &mut *formules);
            let quand = p.essaie(|p| {
                let mut dits = Vec::new();
                for s in f.quand.sources() {
                    dits.extend(p.lecteur.lire(s)?);
                }
                let mut sujets = vec![n("fete_legale"), n("jour_ferie")];
                match FETES.iter().find(|(nom, _)| dits.contains(&n(nom))) {
                    Some((nom, fete)) => {
                        sujets.push(n(nom));
                        p.lue(&sujets, |_| Ok(()))?;
                        Ok(QuandDUneFete::Nommee(*fete))
                    }
                    None => p.lue(&sujets, vaut::<JourDUneAnnee>).map(|(j, _)| QuandDUneFete::Datee(j)),
                }
            });
            p.source();
            if let Some(chome) = &f.chome {
                let mut p = Paquet::de(self, &chome.dit, &mut fautes, &mut *formules);
                let dit = p.dit(&[n("jour_ferie"), n("chome")], vaut::<JourDUneAnnee>);
                p.accord(dit.map(QuandDUneFete::Datee) == quand, "son jour chômé n'est pas celui de la fête");
                p.source();
                let mut p = Paquet::de(self, &chome.si_travaille, &mut fautes, &mut *formules);
                let sujets = [n("etablissement"), Lu::Regle(Regle::EnRaisonDe), NIE, n("pouvoir"), n("interruption"), n("droits"), n("en_plus"), REMUNERATION, Lu::Regle(Regle::Effectue), n("indemnite"), Lu::Regle(Regle::Vaut), Lu::Regle(Regle::CelleCi), Lu::Regle(Regle::ALaChargeDe)];
                let travaille = p.dit(&sujets, vaut::<JourDUneAnnee>);
                p.accord(travaille == dit, "le jour travaillé n'est pas le jour chômé");
                p.source();
            }
            lues.extend(quand.map(|quand| Fete { nom: f.nom.clone(), quand, chome: f.chome.clone() }));
        }
        fautes.sinon(Some(lues))
    }

    pub(super) fn echeancier(&self, t: &TextesDeLEcheancier, formules: &mut Vec<String>) -> R<Echeancier> {
        let n = notion;
        let mut fautes = Fautes::default();
        let mut p = Paquet::de(self, &t.afdas, &mut fautes, &mut *formules);
        let afdas = p.dit(&[n("afdas"), n("accord_collectif"), n("forfait"), n("avant")], |x| vaut(x).map(DernierJour::Avant));
        let afdas = p.source().zip(afdas).map(|(source, dernier_jour)| Limite { dernier_jour, source });
        let mut annuelles = Vec::new();
        for a in &t.annuelles {
            let limite = a.limite.as_ref().and_then(|textes| {
                let mut p = Paquet::de(self, textes, &mut fautes, &mut *formules);
                let sujets = [REMUNERATION, n("annee_civile"), n("exigible"), Lu::Regle(Regle::AuPlusTard), n("annee_suivante")];
                let dernier_jour = p.dit(&sujets, |x| vaut(x).map(DernierJour::AuPlusTard));
                p.source().zip(dernier_jour).map(|(source, dernier_jour)| Limite { dernier_jour, source })
            });
            annuelles.push(Annuelle::avec(a, limite));
        }
        fautes.sinon(afdas.map(|afdas| Echeancier { afdas, dsn: t.dsn.clone(), annuelles }))
    }

    pub(super) fn obligations(&self, t: &TextesDesObligations, formules: &mut Vec<String>) -> R<BaseDesObligations> {
        let n = notion;
        let mut fautes = Fautes::default();
        macro_rules! paquet {
            ($textes:expr) => {
                Paquet::de(self, $textes, &mut fautes, &mut *formules)
            };
        }
        let (accident, maladie) = (&t.obligations.declaration_accident, &t.obligations.declaration_maladie_professionnelle);
        let (Delai::Accident(de_l_accident), Some(suites), Delai::MaladieProfessionnelle(de_la_maladie)) = (&accident.delai, &accident.suites, &maladie.delai) else {
            return Err(socle::fichiers::absent("le délai d'une déclaration"));
        };
        let mut p = paquet!(&t.delai_d_un_signalement);
        let signalement = p.dit(&[], vaut);
        p.source();
        let mut p = paquet!(&de_l_accident.source);
        let sujets = [n("declaration"), n("prepose"), n(DATE_CERTAINE), n("reception"), Lu::Regle(Regle::Non), n("dimanches"), n("jour_ferie")];
        let accident = p.dit(&sujets, |x| DelaiEnHeures::dit(vaut::<Heures>(x)?).ok_or_else(|| x.faute("son délai n'est pas un nombre d'heures entier")));
        p.source();
        let mut p = paquet!(&suites.reserves.source);
        let sujets = [LORSQUE, n("declaration"), n("accident"), n("jour_franc"), Lu::Regle(Regle::Effectue), n(DATE_CERTAINE), n("reception"), n("reserves_motivees"), n("caisse_primaire"), n("assurance_maladie")];
        let reserves = p.dit(&sujets, vaut::<Duree<EnJours>>);
        p.source();
        let mut p = paquet!(&suites.report);
        let report = p.dit(&[n("samedi"), n("dimanches"), n("jour_ferie"), n("chome"), n("proroge"), n("premier_jour_ouvrable_suivant")], |_| Ok(JourDuReport::PremierJourOuvrableSuivant));
        p.source();
        let mut p = paquet!(&de_la_maladie.source);
        let maladie_professionnelle = p.dit(&[n("cessation")], vaut::<Duree<EnJours>>);
        p.source();
        fautes.sinon((|| {
            Some(BaseDesObligations {
                delai_d_un_signalement: t.delai_d_un_signalement.clone(),
                avec_la_mensuelle: t.avec_la_mensuelle.clone(),
                obligations: t.obligations.clone(),
                delais: DelaisDesObligations { signalement: signalement?, accident: accident?, maladie_professionnelle: maladie_professionnelle?, reserves: reserves?, report: report? },
            })
        })())
    }

    pub(super) fn plafonds_de_la_quotite(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<Vec<PlafondDUneUnite>> {
        let n = notion;
        let mut fautes = Fautes::default();
        let mut p = Paquet::de(self, textes, &mut fautes, &mut *formules);
        let mut plafonds = Vec::new();
        for s in textes.sources() {
            plafonds.extend(p.essaie(|p| {
                let mut sujets = vec![SI, Lu::Regle(Regle::ColonneQuiNomme), n("unite_de_mesure"), n("quotite"), n("renseigne"), n("contrat_de_travail"), Lu::Regle(Regle::Effet(Effet::Assujetti))];
                let mut unites = Vec::new();
                for lu in p.lecteur.lire(s)? {
                    if let Lu::Code(code, _) = &lu {
                        unites.push(UniteDeQuotite::du_code(code).ok_or_else(|| p.lecteur.faute(s, "elle donne un code que le logiciel ne connaît pas"))?);
                        sujets.push(lu);
                    }
                }
                let (au_plus, _) = p.lue(&sujets, |x| x.posee::<Fois>(Rapport::AuPlus))?;
                let en_jours = unites.iter().filter(|u| QuotiteDuContrat::en_jours(Some(**u))).count();
                let plafond = match (en_jours, unites.len()) {
                    (0, _) => QuotiteDuContrat::Heures(crate::natures::heures_d_une_piece(au_plus.autant_de::<Heures>())),
                    (j, tous) if j == tous => QuotiteDuContrat::Jours(au_plus.autant_de::<Jours>()),
                    _ => return Err(p.lecteur.faute(s, "elle mêle des heures et des jours")),
                };
                Ok(PlafondDUneUnite { unites, plafond })
            }));
        }
        p.source();
        fautes.sinon(Some(plafonds))
    }
}
