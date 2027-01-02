//! LE PREAVIS ET LE DELAI DE PREVENANCE : ce que la loi en dit, d'une fin de contrat a l'autre.

use super::{notion, Dite, LePlusFavorable, Rapport, ValeurLue, LORSQUE, NIE, REMUNERATION, SI};
use crate::avis::{Raison, Selon};
use crate::grammaire::seuils::Effet;
use crate::grammaire::{Lecteur, Lu, Regle};
use crate::mots::TextesDuPreavis;
use crate::natures::MotifDeRupture;
use crate::permanents::{ParMotif, ReglesDuPreavis};
use crate::source::{Fondement, Source};
use socle::conditions::DureeIndeterminee;
use socle::date::{Anciennete, Duree, EnJours, EnMois};
use socle::echec::R;
use socle::valeur_de_texte::{Borne, TempsDit};
use std::collections::BTreeMap;

mesures! {
    /// UN PREAVIS, et l'anciennete qui le donne.
    pub struct PreavisDeLaLoi {
        pub anciennete: Borne<Duree<EnMois>>,
        pub duree: Duree<EnMois>,
    }
    /// LE DELAI DE PREVENANCE D'UNE FIN D'ESSAI, selon la presence.
    pub struct DelaisDePrevenance {
        pub essai_d_un_cdd: Borne<Duree<EnJours>>,
        pub selon_la_presence: Vec<DelaiDUnePresence>,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DelaiDUnePresence {
    pub presence: Presence,
    pub delai: TempsDit,
}

/// Le temps passe dans l'entreprise.
#[derive(Debug, Clone, Copy)]
pub enum Presence {
    EnJours(Borne<Duree<EnJours>>),
    EnMois(Borne<Duree<EnMois>>),
}

impl DelaisDePrevenance {
    pub fn de(&self, jours: Duree<EnJours>, presence: Anciennete) -> Option<TempsDit> {
        let retient = |p: Presence| match p {
            Presence::EnJours(b) => b.retient(jours),
            Presence::EnMois(b) => b.reportee(Anciennete::from).retient(presence),
        };
        self.selon_la_presence.iter().rfind(|d| retient(d.presence)).map(|d| d.delai)
    }
}

/// CE QUE LE TEXTE D'UNE FIN DE CONTRAT FAIT DU PREAVIS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffetSurLePreavis {
    Aucun,
    UneAutreDuree,
}

/// CE QUE LE TEXTE D'UNE FIN DE CONTRAT FAIT DU PREAVIS NON EFFECTUE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffetSurLIndemnite {
    Aucune,
    ParUnAutreArticle,
    CelleDuLicenciement,
}

/// Une fin de contrat, ce que son texte en fait, et pourquoi.
pub type ParFin<E> = BTreeMap<MotifDeRupture, (E, Raison)>;

#[derive(Debug, Clone)]
pub struct Preavis {
    pub plus_favorable: LePlusFavorable,
    /// De la plus courte anciennete a la plus longue.
    pub du_licenciement: [PreavisDeLaLoi; 2],
    pub delai_de_prevenance: DelaisDePrevenance,
    pub par_motif: ParFin<EffetSurLePreavis>,
    pub rupture_anticipee_cdd: ParFin<EffetSurLePreavis>,
    pub indemnites: ParFin<EffetSurLIndemnite>,
}

impl Preavis {
    pub fn atteint(&self, anciennete: Anciennete) -> Option<&PreavisDeLaLoi> {
        self.du_licenciement.iter().rfind(|p| p.anciennete.reportee(Anciennete::from).retient(anciennete))
    }

    /// Ce que le texte de cette fin fait du preavis ; celui d'un CDD d'abord, quand c'en est un.
    pub fn de_la_fin(&self, motif: MotifDeRupture, contrat: DureeIndeterminee) -> Option<&(EffetSurLePreavis, Raison)> {
        Some(&self.rupture_anticipee_cdd).filter(|_| !contrat.vraie()).and_then(|l| l.get(&motif)).or_else(|| self.par_motif.get(&motif))
    }
}

/// Les mots qui font l'effet : le premier groupe que le texte dit en entier.
fn effets_sur_le_preavis() -> Vec<(Vec<Lu>, EffetSurLePreavis)> {
    use EffetSurLePreavis::{Aucun, UneAutreDuree};
    let n = notion;
    vec![
        (vec![n("respecter"), n("preavis")], UneAutreDuree),
        (vec![LORSQUE, n("licenciement"), NIE, n("faute_grave"), n("avoir_droit"), n("preavis")], Aucun),
        (vec![n("delai_de_prevenance")], Aucun),
        (vec![n("mettre_fin"), n("periode_d_essai"), n("prevenir")], Aucun),
        (vec![n("de_plein_droit"), n("echeance_du_terme")], Aucun),
        (vec![n("fixer_la_date"), n("rupture")], Aucun),
        (vec![n("rupture"), n("avant"), n("echeance_du_terme"), n("seulement_en_cas")], Aucun),
        (vec![n("rupture_anticipee"), n("dommages_et_interets")], Aucun),
        (vec![n("rupture"), n("accord_des_parties")], Aucun),
        (vec![n("rupture"), n("parties")], Aucun),
    ]
}

fn effets_sur_l_indemnite() -> Vec<(Vec<Lu>, EffetSurLIndemnite)> {
    use EffetSurLIndemnite::{Aucune, CelleDuLicenciement, ParUnAutreArticle};
    let n = notion;
    vec![
        (vec![n("inexecution"), NIE, n("donner_lieu"), n("indemnite_compensatrice")], Aucune),
        (vec![n("indemnite_compensatrice"), Lu::Regle(Regle::Vaut), n("rupture")], ParUnAutreArticle),
        (vec![n("indemnite_compensatrice"), n("avoir_droit"), n("preavis")], CelleDuLicenciement),
        (vec![n("demission"), n("preavis")], Aucune),
        (vec![n("respecter"), n("preavis")], Aucune),
    ]
}

impl ValeurLue for TempsDit {
    fn de(lu: &Lu) -> Option<TempsDit> {
        match lu {
            Lu::Temps(t) => Some(*t),
            _ => <Duree<EnMois> as ValeurLue>::de(lu).map(TempsDit::Mois),
        }
    }
}

impl<'a> Lecteur<'a> {
    pub(super) fn preavis(&self, t: &TextesDuPreavis, livrees: &ReglesDuPreavis, formules: &mut Vec<String>) -> R<Preavis> {
        let n = notion;
        let sujets = [Lu::Regle(Regle::Seulement), Lu::Regle(Regle::QueSi), n("loi"), n("accord_collectif"), n("contrat_de_travail"), n("usages"), NIE, n("preavis"), n("anciennete"), n("plus_favorable")];
        let plus_favorable = self.operation(&livrees.principe.source, &sujets, formules)?;
        let sujets = [LORSQUE, n("licenciement"), NIE, n("motive"), n("faute_grave"), n("avoir_droit"), SI, n("anciennete"), n("continu"), n("preavis")];
        let un_mois = self.selon(&t.apres_six_mois, &sujets, formules, |x| {
            let (de, a): (Duree<EnMois>, Duree<EnMois>) = (x.posee(Rapport::AuMoins)?, x.posee(Rapport::InferieurA)?);
            Ok((a, PreavisDeLaLoi { anciennete: Borne::au_moins(de), duree: x.posee(Rapport::Vaut)?, source: t.apres_six_mois.clone() }))
        })?;
        let deux_mois = self.selon(&t.apres_deux_ans, &sujets, formules, |x| {
            let de: Duree<EnMois> = x.posee(Rapport::AuMoins)?;
            if de != un_mois.0 {
                return Err(x.faute("ses anciennetés ne se suivent pas"));
            }
            Ok(PreavisDeLaLoi { anciennete: Borne::au_moins(de), duree: x.posee(Rapport::Vaut)?, source: t.apres_deux_ans.clone() })
        })?;
        let delai_de_prevenance = self.delais_de_prevenance(&t.fin_d_essai, formules)?;
        let sujets = [n("periode_d_essai"), n("renouvellement"), NIE, n("pouvoir"), n("prolongation"), n("delai_de_prevenance"), LORSQUE, NIE, n("respecter"), n("inexecution"), Lu::Regle(Regle::Effectue), Lu::Regle(Regle::Effet(Effet::OuvreDroit)), n("indemnite_compensatrice"), Lu::Regle(Regle::CelleCi), Lu::Regle(Regle::Vaut), REMUNERATION, n("avantage"), SI, n("expiration"), n("indemnite_compensatrice_de_conges"), Lu::Regle(Regle::Sauf), n("faute_grave")];
        self.facon(&livrees.delai_de_prevenance.source, &sujets, formules)?;
        let mots = vec![Lu::Regle(Regle::Sauf), n("faute_grave"), LORSQUE, n("dispense"), NIE, n("inexecution"), n("avoir_droit"), n("indemnite_compensatrice"), n("reduction"), REMUNERATION, n("expiration"), n("indemnite_compensatrice_de_conges"), n("cessation_de_l_entreprise"), n("liberer"), n("obligation"), n("preavis")];
        self.effet("préavis non effectué", Selon::from(&livrees.indemnite_compensatrice.principe.source).sources(), &[(mots, EffetSurLIndemnite::CelleDuLicenciement)], formules)?;
        let mut lues = |liste: &ParMotif, effets| self.effets(liste, effets, formules);
        Ok(Preavis {
            plus_favorable,
            du_licenciement: [un_mois.1, deux_mois],
            delai_de_prevenance,
            par_motif: lues(&livrees.par_motif, &effets_sur_le_preavis())?,
            rupture_anticipee_cdd: lues(&livrees.rupture_anticipee_cdd, &effets_sur_le_preavis())?,
            indemnites: self.effets(&livrees.indemnite_compensatrice.par_motif, &effets_sur_l_indemnite(), formules)?,
        })
    }

    fn delais_de_prevenance(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<DelaisDePrevenance> {
        let n = notion;
        let sujets = [LORSQUE, n("mettre_fin"), n("terme"), n("contrat_de_travail"), n("periode_d_essai"), n("prevenir"), n("pouvoir"), n("presence")];
        self.selon(textes, &sujets, formules, |x| {
            let essai_d_un_cdd = x.borne()?;
            let mut selon_la_presence = Vec::new();
            let premier: TempsDit = x.posee(Rapport::AuMoins)?;
            let jours: Duree<EnJours> = x.posee(Rapport::InferieurA)?;
            selon_la_presence.push(DelaiDUnePresence { presence: Presence::EnJours(Borne::moins_de(jours)), delai: premier });
            let (delai, de, mois): (TempsDit, Duree<EnJours>, Duree<EnMois>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::AuMoins)?, x.posee(Rapport::AuPlus)?);
            if de != jours {
                return Err(x.faute("ses délais ne se suivent pas"));
            }
            selon_la_presence.push(DelaiDUnePresence { presence: Presence::EnJours(Borne::au_moins(de)), delai });
            let mut suivant = |x: &mut Dite<'_, '_>| -> R<Duree<EnMois>> {
                let (delai, apres): (TempsDit, Duree<EnMois>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::AuDela)?);
                selon_la_presence.push(DelaiDUnePresence { presence: Presence::EnMois(Borne::au_dela(apres)), delai });
                Ok(apres)
            };
            if suivant(x)? != mois {
                return Err(x.faute("ses délais ne se suivent pas"));
            }
            suivant(x)?;
            Ok(DelaisDePrevenance { essai_d_un_cdd, selon_la_presence, source: textes.clone() })
        })
    }

    /// L'EFFET DE CHAQUE FIN DE CONTRAT, par les mots de ses textes.
    pub(super) fn effets<E: Copy + std::fmt::Debug>(&self, liste: &ParMotif, effets: &[(Vec<Lu>, E)], formules: &mut Vec<String>) -> R<ParFin<E>> {
        let (mut lues, mut fautes) = (BTreeMap::new(), Vec::new());
        for (motif, raison) in liste {
            match self.effet(&format!("fin {}", motif.code()), raison.selon().sources(), effets, formules) {
                Ok(effet) => drop(lues.insert(*motif, (effet, raison.clone()))),
                Err(e) => fautes.push(e.phrase),
            }
        }
        if fautes.is_empty() { Ok(lues) } else { Err(socle::refus!("{}", fautes.join("\n"))) }
    }

    pub(super) fn effet<E: Copy + std::fmt::Debug>(&self, de: &str, textes: &[Source], effets: &[(Vec<Lu>, E)], formules: &mut Vec<String>) -> R<E> {
        let mut dits = Vec::new();
        for s in textes {
            dits.extend(self.lire(s)?);
        }
        let Some((mots, effet)) = effets.iter().find(|(mots, _)| mots.iter().all(|m| dits.contains(m))) else {
            let s = textes.first().ok_or_else(|| socle::fichiers::absent("le texte d'une fin de contrat"))?;
            return Err(self.faute(s, "elle ne dit pas ce que fait cette fin de contrat"));
        };
        let nommes: Vec<String> = mots.iter().map(|m| self.nom_de(m)).collect();
        formules.push(format!("{} [{}] = {:?}", de, nommes.join(", "), effet));
        Ok(*effet)
    }
}
