//! L'INDEMNITE DE FIN DE CONTRAT : ce qu'elle vaut, et les contrats et les fins qui n'y ont pas droit.

use super::fin_de_contrat::Fautes;
use super::{notion, Rapport, LORSQUE, NIE, REMUNERATION};
use crate::avis::Raison;
use crate::grammaire::seuils::Effet;
use crate::grammaire::{Lecteur, Lu, Regle};
use crate::natures::{MotifDeRupture, NatureDeContrat};
use crate::permanents::Precarite;
use crate::source::Fondement;
use socle::echec::R;
use socle::grandeurs::Taux;
use std::collections::BTreeMap;

mesures! {
    pub struct IndemniteDePrecarite {
        pub taux: Taux,
    }
}

#[derive(Debug, Clone)]
pub struct PrecariteDeLaLoi {
    pub indemnite: IndemniteDePrecarite,
    pub natures_exclues: BTreeMap<NatureDeContrat, Raison>,
    pub fins_exclues: BTreeMap<MotifDeRupture, Raison>,
}

/// Le texte la refuse.
#[derive(Debug, Clone, Copy)]
struct PasDue;

/// Les mots par lesquels un texte la refuse a un contrat.
fn contrats_sans_indemnite() -> Vec<(Vec<Lu>, PasDue)> {
    let n = notion;
    vec![
        (vec![LORSQUE, n("contrat_de_travail"), n("duree_determinee"), n("fin_de_contrat"), n("stage"), n("convention_entre")], PasDue),
        (vec![Lu::Regle(Regle::Effet(Effet::Assujetti)), Lu::Regle(Regle::Ni), n("contrat_d_apprentissage")], PasDue),
        (vec![n("fin_de_contrat"), NIE, LORSQUE, n("contrat_de_travail"), n("duree_determinee"), Lu::Article("L1242-3".into())], PasDue),
        (vec![n("fin_de_contrat"), NIE, LORSQUE, n("contrat_de_travail"), Lu::Article("L1242-2".into())], PasDue),
    ]
}

fn fins_sans_indemnite() -> Vec<(Vec<Lu>, PasDue)> {
    let n = notion;
    vec![(vec![n("fin_de_contrat"), NIE, LORSQUE, n("rupture_anticipee"), n("initiative"), n("faute_grave"), n("force_majeure")], PasDue)]
}

impl Lecteur<'_> {
    pub(super) fn precarite(&self, t: &Precarite, formules: &mut Vec<String>) -> R<PrecariteDeLaLoi> {
        let n = notion;
        let mut f = Fautes::default();
        let (fin, contrat, cdd) = (n("fin_de_contrat"), n("contrat_de_travail"), n("duree_determinee"));
        let sujets = [Lu::Regle(Regle::CelleCi), REMUNERATION, n("brut"), n("s_ajouter"), n("apres"), contrat.clone(), n("dernier")];
        let textes = &t.indemnite.montant.source;
        let taux = f.note(self.selon(textes, &sujets, formules, |x| x.posee(Rapport::Vaut)));
        let sujets = [LORSQUE, contrat.clone(), cdd.clone(), NIE, n("se_poursuivre"), n("duree_indeterminee"), n("avoir_droit"), n("complement_de_salaire"), fin.clone(), n("compenser"), n("precarite")];
        let principe = f.note(self.facon(&t.indemnite.principe.source, &sujets, formules));
        let sujets = [n("accord_collectif"), n("pouvoir"), n("limiter"), fin.clone(), Lu::Regle(Regle::AHauteurDe), LORSQUE, n("contrepartie"), n("acces_a_la_formation")];
        // Ce qu'un accord peut en laisser.
        let par_accord = f.note(self.selon(&t.indemnite.par_accord.source, &sujets, formules, |x| x.posee::<Taux>(Rapport::Vaut)));
        let sujets = [Lu::Regle(Regle::Sauf), n("accord_des_parties"), contrat.clone(), cdd.clone(), NIE, n("pouvoir"), n("rupture"), n("avant"), n("echeance_du_terme"), n("seulement_en_cas"), n("faute_grave"), n("force_majeure"), n("inaptitude"), n("medecin_du_travail")];
        let rupture = f.note(self.facon(&t.indemnite.rupture_avant_le_terme.source, &sujets, formules));
        let essai = f.note(self.facon(&t.indemnite.essai.source, &[contrat, cdd, n("pouvoir"), n("periode_d_essai")], formules));
        let sans_elle = f.note(self.effet("précarité", &t.indemnite.sans_elle.source.sources().into_iter().cloned().collect::<Vec<_>>(), &contrats_sans_indemnite(), formules));
        let natures: Vec<_> = t.natures_exclues.iter().map(|(nature, raison)| f.note(self.effet(&format!("précarité, {:?}", nature), raison.selon().sources(), &contrats_sans_indemnite(), formules))).collect();
        let fins = f.note(self.effets(&t.motifs_rupture_exclus, &fins_sans_indemnite(), formules));
        let i = &t.indemnite;
        f.sinon((|| {
            (principe?, par_accord?, sans_elle?, rupture?, essai?);
            natures.into_iter().collect::<Option<Vec<_>>>()?;
            let source = Fondement::reunis(vec![textes, &i.par_accord.source, &i.sans_elle.source, &i.principe.source, &i.rupture_avant_le_terme.source, &i.essai.source])?;
            Some(PrecariteDeLaLoi { indemnite: IndemniteDePrecarite { taux: taux?, source }, natures_exclues: t.natures_exclues.clone(), fins_exclues: fins?.into_iter().map(|(m, (_, raison))| (m, raison)).collect() })
        })())
    }
}
