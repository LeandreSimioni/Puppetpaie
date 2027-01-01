//! LES CODES DU BORDEREAU : la rangee de la table de l'Urssaf, son libelle lu, son code pris.

use super::loi::{taxe_d_apprentissage as ta, OBLIGATION_D_EMPLOI};
use super::notion;
use crate::grammaire::{Cas, Lecteur, Lu, MotCalcule, Pour, Qui, Regle};
use crate::mots::{NomDeCotisation, TextesDesCodesDuBordereau};
use crate::organismes::CodeCtp;
use crate::source::{Fondement, Source};
use socle::echec::R;

mesures! {
    pub struct CodeDuBordereau {
        pub code: CodeCtp,
    }
}

#[derive(Debug, Clone)]
pub struct CodesDuBordereau {
    pub taxe_d_apprentissage: CodeDuBordereau,
    pub taxe_d_apprentissage_en_alsace_moselle: CodeDuBordereau,
    pub solde_de_la_taxe_d_apprentissage: CodeDuBordereau,
    pub contribution_supplementaire_a_l_apprentissage: CodeDuBordereau,
    pub formation_des_intermittents: CodeDuBordereau,
    pub formation_d_une_petite_entreprise: CodeDuBordereau,
    pub formation_d_une_grande_entreprise: CodeDuBordereau,
    pub contribution_pour_l_emploi_des_handicapes: CodeDuBordereau,
    pub depenses_non_engagees_d_un_accord: CodeDuBordereau,
    pub versement_mobilite: CodeDuBordereau,
    pub versement_mobilite_des_artistes: CodeDuBordereau,
    pub versement_mobilite_additionnel: CodeDuBordereau,
    pub versement_mobilite_additionnel_des_artistes: CodeDuBordereau,
    pub versement_mobilite_regional_et_rural: CodeDuBordereau,
    pub versement_mobilite_regional_et_rural_des_artistes: CodeDuBordereau,
}

impl CodesDuBordereau {
    pub fn de_la_taxe_d_apprentissage(&self) -> [CodeCtp; 2] {
        [self.taxe_d_apprentissage.code.clone(), self.taxe_d_apprentissage_en_alsace_moselle.code.clone()]
    }

    pub fn de_la_formation(&self, code: &CodeCtp) -> bool {
        [&self.formation_des_intermittents, &self.formation_d_une_petite_entreprise, &self.formation_d_une_grande_entreprise].iter().any(|c| c.code == *code)
    }
}

const HORS: Lu = Lu::Regle(Regle::Sauf);
const ARTISTES: Lu = Lu::Cas(Cas::Artiste, true);

/// UNE RANGEE DE LA TABLE DES CODES TYPES DE PERSONNEL : son code, et son libelle ; un code ferme n'en est plus un.
fn rangee(s: &Source) -> Option<(&str, &str)> {
    let cases: Vec<&str> = s.citation.split(';').map(str::trim).collect();
    match &cases[..] {
        [code, libelle, _, _, _, _, _, _, fin, ..] if fin.is_empty() => Some((code.trim_matches('\''), libelle)),
        _ => None,
    }
}

impl Lecteur<'_> {
    /// Le code dont le libelle dit `sujets`, tous et rien d'autre.
    fn code_du_bordereau(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<CodeDuBordereau> {
        let [s] = textes.sources()[..] else { return Err(socle::fichiers::absent("la rangée d'un code du bordereau")) };
        let (code, libelle) = rangee(s).ok_or_else(|| self.faute(s, "ce n'est pas la rangée d'un code encore ouvert"))?;
        let mut dits = self.libelle(s, libelle)?;
        dits.retain(|l| !matches!(l, Lu::Qui(Qui::Employeur) | Lu::Regle(Regle::Et) | Lu::Taux(_)));
        if let Some(autre) = dits.iter().find(|l| !sujets.contains(l)) {
            return Err(self.faute(s, &format!("ce code parle aussi de « {} »", self.nom_de(autre))));
        }
        if let Some(tu) = sujets.iter().find(|l| !dits.contains(l)) {
            return Err(self.faute(s, &format!("ce code ne parle pas de « {} »", self.nom_de(tu))));
        }
        formules.push(format!("[{}] = CTP {}", sujets.iter().map(|l| self.nom_de(l)).collect::<Vec<_>>().join(", "), code));
        Ok(CodeDuBordereau { code: CodeCtp::lire(code)?, source: textes.clone() })
    }

    pub(super) fn codes_du_bordereau(&self, t: &TextesDesCodesDuBordereau, des_artistes: &Fondement, formules: &mut Vec<String>) -> R<CodesDuBordereau> {
        let n = notion;
        let cotisation = |nom| Lu::Calcule(MotCalcule::Cotisation(NomDeCotisation::du_moteur(nom)));
        let (formation, mobilite) = (cotisation("formation_professionnelle"), cotisation("versement_mobilite"));
        let (alsace, minore, additionnel, rural) = (n("alsace_moselle"), n("taux_minore"), n("additionnel"), n("regional_et_rural"));
        let petite = Cas::MoinsDe(self.seuil_dit(&t.formation_d_une_petite_entreprise)?);
        self.selon(des_artistes, &[minore.clone(), mobilite.clone()], formules, |_| Ok(()))?;
        Ok(CodesDuBordereau {
            taxe_d_apprentissage: self.code_du_bordereau(&t.taxe_d_apprentissage, &[ta(), HORS, alsace.clone()], formules)?,
            taxe_d_apprentissage_en_alsace_moselle: self.code_du_bordereau(&t.taxe_d_apprentissage_en_alsace_moselle, &[ta(), alsace], formules)?,
            solde_de_la_taxe_d_apprentissage: self.code_du_bordereau(&t.solde_de_la_taxe_d_apprentissage, &[ta(), n("liberatoire")], formules)?,
            contribution_supplementaire_a_l_apprentissage: self.code_du_bordereau(&t.contribution_supplementaire_a_l_apprentissage, &[n("contribution_supplementaire"), n("contribution_annuelle")], formules)?,
            formation_des_intermittents: self.code_du_bordereau(&t.formation_des_intermittents, &[formation.clone(), Lu::Pour(Pour::Intermittent)], formules)?,
            formation_d_une_petite_entreprise: self.code_du_bordereau(&t.formation_d_une_petite_entreprise, &[formation.clone(), Lu::Cas(petite, true)], formules)?,
            formation_d_une_grande_entreprise: self.code_du_bordereau(&t.formation_d_une_grande_entreprise, &[formation, Lu::Cas(petite, false)], formules)?,
            contribution_pour_l_emploi_des_handicapes: self.code_du_bordereau(&t.contribution_pour_l_emploi_des_handicapes, &[OBLIGATION_D_EMPLOI, n("contribution_annuelle")], formules)?,
            depenses_non_engagees_d_un_accord: self.code_du_bordereau(&t.depenses_non_engagees_d_un_accord, &[OBLIGATION_D_EMPLOI, n("accord_collectif"), n("depenses"), n("non_engage")], formules)?,
            versement_mobilite: self.code_du_bordereau(&t.versement_mobilite, &[mobilite.clone()], formules)?,
            versement_mobilite_des_artistes: self.code_du_bordereau(&t.versement_mobilite_des_artistes, &[mobilite.clone(), ARTISTES, minore.clone()], formules)?,
            versement_mobilite_additionnel: self.code_du_bordereau(&t.versement_mobilite_additionnel, &[mobilite.clone(), additionnel.clone()], formules)?,
            versement_mobilite_additionnel_des_artistes: self.code_du_bordereau(&t.versement_mobilite_additionnel_des_artistes, &[mobilite.clone(), additionnel, ARTISTES, minore.clone()], formules)?,
            versement_mobilite_regional_et_rural: self.code_du_bordereau(&t.versement_mobilite_regional_et_rural, &[mobilite.clone(), rural.clone()], formules)?,
            versement_mobilite_regional_et_rural_des_artistes: self.code_du_bordereau(&t.versement_mobilite_regional_et_rural_des_artistes, &[mobilite, rural, minore], formules)?,
        })
    }

    /// L'effectif que nomme le libelle de ce code.
    fn seuil_dit(&self, textes: &Fondement) -> R<socle::grandeurs::Effectif> {
        let [s] = textes.sources()[..] else { return Err(socle::fichiers::absent("la rangée d'un code du bordereau")) };
        let (_, libelle) = rangee(s).ok_or_else(|| self.faute(s, "ce n'est pas la rangée d'un code encore ouvert"))?;
        self.libelle(s, libelle)?.into_iter().find_map(|l| if let Lu::Cas(Cas::MoinsDe(n), _) = l { Some(n) } else { None }).ok_or_else(|| self.faute(s, "elle ne nomme pas d'effectif"))
    }
}
