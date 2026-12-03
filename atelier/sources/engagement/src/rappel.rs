//! LE RAPPEL DE SALAIRE VERSE AVEC UNE PAIE (`ligne::RappelDeSalaire`). « Si un employeur verse en juillet un élément
//! de rémunération due au titre du mois d'avril, alors cet élément de rémunération est rattaché au mois d'avril. Il est
//! donc appliqué les taux et plafonds du mois d'avril » (guide Urssaf des regularisations v5.2, § 3.1,
//! `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 651-654 ; BOSS, assiette
//! generale, § 920, `atelier/reference/sources/boss/boss-assiette-generale-20260801.txt` l. 1229-1231).
//!
//! Le rappel se saisit et se verse avec la paie du mois M ou il est paye : son brut, son net imposable et son net sont
//! de cette paie (son prelevement a la source est celui de M : BOFiP, BOI-IR-PAS-30-10-50, § 1, « au titre du mois au
//! cours duquel est intervenu le versement »). Ses cotisations sont celles du mois R qu'il corrige : une part depend de
//! toute la paie de R (le complement maladie au-dela d'un seuil de SMIC, la reduction generale, le plafond restant),
//! si bien qu'elles sont la difference de deux calculs de R, faits au meme moment, au contexte de R :
//! `calcul(R + rappels d'avant M + rappels de M) − calcul(R + rappels d'avant M)` (`etats::rappels_verses`). La DSN de
//! M les declare en difference : « Si l'erreur porte sur une assiette, la régularisation s'opère en différentiel »
//! (meme guide, l. 714).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use droit::assiette::Assiette;
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};
use socle::mois::Mois;

use crate::calcul::{BaseDeCotisation, LigneBrut, LigneCotisation, Paie};
use crate::paie_ecrite::{bases, lignes_relues};
use socle::grandeurs::ecrit::nombre;

/// LES COTISATIONS D'UN RAPPEL DE SALAIRE, au contexte du mois qu'il corrige : ce que ses lignes ajoutent a la paie de
/// ce mois (le module). Chaque montant est une difference ; une ligne de cotisation dont la base et les deux montants ne
/// changent pas n'y est pas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RappelCotise {
    /// Le mois qu'il corrige.
    pub mois_rappele: Mois,
    /// La periode payee de ce mois, aux dates de laquelle la DSN le declare (S21.G00.51.001-002, 78.002-003).
    pub periode: socle::date::Periode,
    /// Ses lignes de remuneration, telles que le calcul de ce mois les compose.
    pub remuneration: Vec<LigneBrut>,
    #[serde(with = "nombre")]
    pub brut: Montant,
    #[serde(with = "nombre")]
    pub base_csg: Montant,
    /// Ce qu'il ajoute a la part du brut que l'abattement de la CSG abat (`calcul::Contenu::part_abattue_csg`), que la
    /// masse de l'annee compte (`calcul::ajouter_a_l_annee`).
    #[serde(with = "nombre")]
    pub part_abattue_csg: Montant,
    #[serde(with = "nombre")]
    pub assiette_chomage: Montant,
    #[serde(with = "nombre")]
    pub salaire_retabli: Montant,
    /// Ce qu'il ajoute a chaque assiette du mois qu'il corrige.
    #[serde(with = "bases")]
    pub bases: BTreeMap<Assiette, BaseDeCotisation>,
    /// Ce qu'il ajoute a chaque cotisation de ce mois, au taux de ce mois quand il est le meme avec et sans lui ; sans
    /// taux, sinon.
    #[serde(deserialize_with = "lignes_relues")]
    pub lignes: Vec<LigneCotisation>,
    #[serde(with = "nombre")]
    pub total_pat: Montant,
    #[serde(with = "nombre")]
    pub total_sal: Montant,
    #[serde(with = "nombre")]
    pub net_a_payer: Montant,
    #[serde(with = "nombre")]
    pub net_social: Montant,
    #[serde(with = "nombre")]
    pub net_imposable: Montant,
    #[serde(with = "nombre")]
    pub cout_employeur: Montant,
}

impl RappelCotise {
    /// Le rappel du mois `r` dont les lignes de remuneration sont `remuneration`, de la paie de `r` calculee avec lui
    /// (`avec`) et sans lui (`sans`).
    pub(crate) fn de(r: Mois, remuneration: Vec<LigneBrut>, avec: &Paie, sans: &Paie) -> R<RappelCotise> {
        let mut assiettes: Vec<Assiette> = avec.bases.keys().chain(sans.bases.keys()).copied().collect();
        assiettes.sort();
        assiettes.dedup();
        let mut bases = BTreeMap::new();
        for a in assiettes {
            let base = |p: &Paie| p.bases.get(&a).copied().unwrap_or_else(|| BaseDeCotisation::nulle(a));
            let d = base(avec).moins(base(sans))?;
            if !d.est_nulle() {
                bases.insert(a, d);
            }
        }
        Ok(RappelCotise {
            mois_rappele: r,
            periode: avec.engagement.periode_payee()?,
            remuneration,
            brut: avec.brut - sans.brut,
            base_csg: avec.base_csg - sans.base_csg,
            part_abattue_csg: avec.part_abattue_csg - sans.part_abattue_csg,
            assiette_chomage: avec.assiette_chomage - sans.assiette_chomage,
            salaire_retabli: avec.salaire_retabli - sans.salaire_retabli,
            bases,
            lignes: lignes_en_difference(&avec.lignes, &sans.lignes)?,
            total_pat: avec.total_pat - sans.total_pat,
            total_sal: avec.total_sal - sans.total_sal,
            net_a_payer: avec.net_a_payer - sans.net_a_payer,
            net_social: avec.net_social - sans.net_social,
            net_imposable: avec.net_imposable - sans.net_imposable,
            cout_employeur: avec.cout_employeur - sans.cout_employeur,
        })
    }

    /// CE QUE LA DSN DU MOIS DE `de` DECLARE DE LUI, sous le versement de `de` : une paie de son contrat, a la periode du
    /// mois qu'il corrige, dont chaque montant, chaque assiette et chaque ligne de cotisation est la sienne, en
    /// difference (« la régularisation s'opère en différentiel », guide Urssaf des regularisations v5.2,
    /// `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 714). Une assiette de
    /// `de` que le rappel ne change pas y est nulle.
    pub fn en_paie(&self, de: &Paie) -> Paie {
        let mut p = de.clone();
        let c = p.ecrire();
        c.engagement.periode = Some(self.periode);
        c.brut = self.brut;
        // Il n'ouvre aucun plafond (BOSS, assiette generale, § 920, l. 1229-1231 : « aucun plafond n'est applicable »).
        c.plafond = Montant::ZERO;
        c.plafond_urssaf = Montant::ZERO;
        c.part_abattue_csg = self.part_abattue_csg;
        c.base_csg = self.base_csg;
        c.assiette_chomage = self.assiette_chomage;
        c.salaire_retabli = self.salaire_retabli;
        c.salaire_de_base = Montant::ZERO;
        c.bases = de.bases.keys().map(|a| (*a, self.bases.get(a).copied().unwrap_or_else(|| BaseDeCotisation::nulle(*a)))).chain(self.bases.iter().map(|(a, b)| (*a, *b))).collect();
        c.lignes = self.lignes.clone();
        c.remuneration = self.remuneration.clone();
        c.total_pat = self.total_pat;
        c.total_sal = self.total_sal;
        c.net_a_payer = self.net_a_payer;
        c.net_social = self.net_social;
        c.net_imposable = self.net_imposable;
        c.cout_employeur = self.cout_employeur;
        c.reduction_generale = None;
        c.avertissements = Vec::new();
        c.periodes = Vec::new();
        c.rappels = Vec::new();
        c.pas = None;
        p
    }

    /// Son montant net verse (S21.G00.50.004), comme celui d'une paie (`calcul::Paie::net_verse`) : son net imposable,
    /// moins ce que ses lignes reintegrent dans la base fiscale.
    pub fn net_verse(&self) -> Montant {
        self.net_imposable - crate::calcul::reintegrations(&self.lignes)
    }

    /// Le net imposable des rappels `rappels`, qui s'ajoute a celui du mois ou ils sont verses (son prelevement a la
    /// source, son bloc 50).
    pub fn net_imposable_de(rappels: &[RappelCotise]) -> Montant {
        rappels.iter().map(|r| r.net_imposable).sum()
    }

    /// Leur net a payer, qui se verse avec la paie du mois.
    pub fn net_a_payer_de(rappels: &[RappelCotise]) -> Montant {
        rappels.iter().map(|r| r.net_a_payer).sum()
    }

    /// Leur net social (S21.G00.58, type 03, du mois ou ils sont verses).
    pub fn net_social_de(rappels: &[RappelCotise]) -> Montant {
        rappels.iter().map(|r| r.net_social).sum()
    }
}

/// Les lignes de cotisation de `avec` moins celles de `sans`, appariees par cotisation, la k-ieme de l'une avec la
/// k-ieme de l'autre ; une ligne de l'une seule s'y prend entiere, de son signe. Le taux reste quand il est le meme des
/// deux cotes : sinon la difference n'est pas la base par un taux.
fn lignes_en_difference(avec: &[LigneCotisation], sans: &[LigneCotisation]) -> R<Vec<LigneCotisation>> {
    let rang = |lignes: &[LigneCotisation], i: usize| lignes[..i].iter().filter(|l| l.id == lignes[i].id).count();
    let trouvee = |lignes: &[LigneCotisation], l: &LigneCotisation, k: usize| lignes.iter().filter(|x| x.id == l.id).nth(k).cloned();
    let meme = |a: Option<Taux>, b: Option<Taux>| a.filter(|_| a == b);
    let mut out = Vec::new();
    for (i, a) in avec.iter().enumerate() {
        let l = match trouvee(sans, a, rang(avec, i)) {
            Some(s) => LigneCotisation {
                base: a.base.moins(s.base)?,
                montant_pat: a.montant_pat - s.montant_pat,
                montant_sal: a.montant_sal - s.montant_sal,
                taux_pat: meme(a.taux_pat, s.taux_pat),
                taux_sal: meme(a.taux_sal, s.taux_sal),
                ..a.clone()
            },
            None => a.clone(),
        };
        out.push(l);
    }
    for (i, s) in sans.iter().enumerate() {
        if trouvee(avec, s, rang(sans, i)).is_none() {
            out.push(LigneCotisation {
                base: s.base.moins(s.base)?.moins(s.base)?,
                montant_pat: Montant::ZERO - s.montant_pat,
                montant_sal: Montant::ZERO - s.montant_sal,
                ..s.clone()
            });
        }
    }
    out.retain(|l| !(l.base.est_nulle() && l.montant_pat.est_nul() && l.montant_sal.est_nul()));
    Ok(out)
}
