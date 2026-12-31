//! LES PARTS D'UN TOUT : un mois commence, une absence, un temps partiel.

use super::loi::{LORSQUE, REMUNERATION};
use super::{notion, Rapport, NIE};
use crate::grammaire::{Lecteur, Lu, MotDeLaPaie, Pour, Regle};
use crate::mots::TextesDesProratas;
use crate::source::Fondement;
use socle::date::{Duree, EnJours};
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, Montant};
use socle::valeur_de_texte::{AuProrata, Fois, Proportionnee, TempsDit};

/// CE QU'UN TEXTE COMPTE AU PRORATA, de jours, d'heures ou de salaire.
#[derive(Debug, Clone)]
pub struct Proratisation<Q> {
    pub prorata: AuProrata<Q>,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct Proratas {
    pub plafond_d_un_mois_commence: Proratisation<Jours>,
    pub effectif_d_un_mois_commence: Proratisation<Jours>,
    pub plafond_d_une_absence: Proratisation<Jours>,
    pub plafond_d_une_activite_partielle: Proratisation<Jours>,
    pub plafond_des_jours_payes: Proratisation<Jours>,
    pub plafond_d_un_temps_partiel: Proratisation<Heures>,
    pub salaire_d_un_temps_partiel: Proratisation<Heures>,
    pub heures_d_un_jour: Proratisation<Jours>,
    pub smic_d_un_mois_d_absence: Proratisation<Montant>,
}

/// Une quantite dont un texte prend la part.
pub(super) trait PartDite: Proportionnee {
    fn est(lu: &Lu) -> bool;
}

fn est_une_notion(lu: &Lu, noms: &[&'static str]) -> bool {
    noms.iter().any(|nom| *lu == notion(nom))
}

impl PartDite for Jours {
    fn est(lu: &Lu) -> bool {
        matches!(lu, Lu::Temps(TempsDit::Jours(_))) || est_une_notion(lu, &["jour", "jour_calendaire", "jour_oeuvre", "temps_passe"])
    }
}

impl PartDite for Heures {
    fn est(lu: &Lu) -> bool {
        est_une_notion(lu, &["heure", "duree_du_travail"])
    }
}

impl PartDite for Montant {
    fn est(lu: &Lu) -> bool {
        *lu == REMUNERATION
    }
}

const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);
pub(super) const AU_PRORATA: Lu = Lu::Regle(Regle::AuProrata);
const DIVISE: Lu = Lu::Regle(Regle::Divise);
const COMPTE_TENU_DE: Lu = Lu::Regle(Regle::CompteTenuDe);

impl Lecteur<'_> {
    /// La part que ce texte prend est de cette quantite : la premiere qu'il nomme apres « compte tenu de », « au prorata » ou la division.
    pub(super) fn part_de<Q: PartDite>(&self, textes: &Fondement) -> R<Proratisation<Q>> {
        for s in textes.sources() {
            let lus = self.lire(s)?;
            let dite = [COMPTE_TENU_DE, AU_PRORATA, DIVISE].iter().find_map(|mot| lus.iter().position(|l| l == mot));
            let quantite = dite.and_then(|i| lus[i + 1..].iter().find(|l| Jours::est(l) || Heures::est(l) || Montant::est(l)));
            if !quantite.is_some_and(Q::est) {
                return Err(self.faute(s, "elle ne dit pas de quoi elle prend la part"));
            }
        }
        Ok(Proratisation { prorata: AuProrata::dit(), source: textes.clone() })
    }

    pub(super) fn proratisation<Q: PartDite>(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<Proratisation<Q>> {
        self.selon(textes, sujets, formules, |_| Ok(()))?;
        self.part_de(textes)
    }

    pub(super) fn proratas(&self, t: &TextesDesProratas, formules: &mut Vec<String>) -> R<Proratas> {
        let n = notion;
        let (jour, mois, employe, contrat, mensuel, absence) = (n("jour"), n("mois"), n("employe"), n("contrat_de_travail"), n("mensuel"), n("absence"));
        let plafond_d_une_activite_partielle = {
            let textes = &t.plafond_d_une_activite_partielle;
            self.selon(textes, &[mensuel.clone(), PLAFOND, DIVISE], formules, |x| {
                let (chomes, du_mois): (Duree<EnJours>, Duree<EnJours>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                let (_travaillees, _entieres): (Fois, Fois) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                let (payes, encore): (Duree<EnJours>, Duree<EnJours>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                if encore != du_mois || chomes.plus(payes) != du_mois {
                    return Err(x.faute("ses jours ne font pas un mois"));
                }
                Ok(())
            })?;
            self.part_de(textes)?
        };
        Ok(Proratas {
            plafond_d_un_mois_commence: self.proratisation(&t.plafond_d_un_mois_commence, &[LORSQUE, contrat.clone(), NIE, n("couvrir"), n("integralite"), PLAFOND, AU_PRORATA, jour.clone(), employe.clone()], formules)?,
            effectif_d_un_mois_commence: self.proratisation(&t.effectif_d_un_mois_commence, &[Lu::Effectif, AU_PRORATA, jour.clone(), mois.clone(), Lu::Regle(Regle::CelleCi), employe], formules)?,
            plafond_d_une_absence: self.proratisation(
                &t.plafond_d_une_absence,
                &[LORSQUE, absence.clone(), NIE, n("donner_lieu"), n("maintien"), REMUNERATION, mensuel.clone(), PLAFOND, jour.clone(), n("remunere"), DIVISE, n("jour_calendaire"), mois.clone()],
                formules,
            )?,
            plafond_d_une_activite_partielle,
            plafond_des_jours_payes: self.proratisation(&t.plafond_des_jours_payes, &[n("tolerance"), Lu::Pour(Pour::Intermittent), PLAFOND, AU_PRORATA, Lu::Regle(Regle::Seulement), jour, n("donner_lieu"), REMUNERATION], formules)?,
            plafond_d_un_temps_partiel: self.proratisation(
                &t.plafond_d_un_temps_partiel,
                &[
                    Lu::Regle(Regle::Non), n("pouvoir"), n("correction"), PLAFOND, NIE, n("augmentation"), mensuel, AU_PRORATA, n("duree_du_travail"), contrat.clone(), n("present"), n("majore"), n("heures_complementaires"),
                    Lu::Regle(Regle::Effectue), Lu::Regle(Regle::RapporteA), n("plus_courte_duree"),
                ],
                formules,
            )?,
            salaire_d_un_temps_partiel: self.proratisation(
                &t.salaire_d_un_temps_partiel,
                &[COMPTE_TENU_DE, n("duree_du_travail"), n("anciennete"), REMUNERATION, n("temps_partiel"), AU_PRORATA, n("qualification_egale"), n("temps_plein"), n("emploi_equivalent")],
                formules,
            )?,
            heures_d_un_jour: self.proratisation(&t.heures_d_un_jour, &[absence.clone(), n("heure"), n("travaille"), DIVISE, n("jour_oeuvre")], formules)?,
            smic_d_un_mois_d_absence: self.proratisation(
                &t.smic_d_un_mois_d_absence,
                &[
                    n("champ_d_application"), NIE, NIE, NIE, NIE, n("present"), contrat, n("suspension"), n("paiement"), REMUNERATION, n("partiel"), n("minimum"), absence, n("correction"), AU_PRORATA, n("du"), Lu::Regle(Regle::Si), mois,
                    Lu::Regle(Regle::Sauf), n("affecte"),
                ],
                formules,
            )?,
        })
    }
}
