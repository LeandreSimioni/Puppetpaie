//! LE CONTRAT D'APPRENTISSAGE : ce que l'apprenti ne cotise pas (`exoneration`), son salaire minimum (`minimum`), et ce que
//! sa paie n'impose pas (`impose_au_dela`). `contrat-d-apprentissage-base.json` designe les textes, la grammaire les
//! lit. La taxe d'apprentissage de la compagnie est `apprentissage`.

use std::sync::{Arc, OnceLock};

use crate::alternance::Minimum;
use crate::avis::{Raison, Selon};
use crate::dit;
use crate::grammaire::mesures::{ApprentissageDeLaLoi, PartDuMinimum};
use crate::source::{regles as groupe, Fondement};
use socle::conditions::DejaCeNiveau;
use socle::date::{Anciennete, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Brut, Heures, Jours, Montant, NonNul, Par, Smic, Taux};
use socle::valeur_de_texte::{Ages, AuProrata};

socle::noms_fermes! {
    /// L'ANNEE D'APPRENTISSAGE, dont le salaire minimum depend (D. 6222-26). La carte dit celle du premier jour du contrat ;
    /// la suivante commence a chaque anniversaire de ce jour (`annee_au`).
    AnneeDApprentissage, "Année d'apprentissage" {
        Premiere = "1" : "1re année",
        Deuxieme = "2" : "2e année",
        Troisieme = "3" : "3e année",
    }
}

crate::codes_fermes! {
    /// LE NIVEAU DU DIPLOME QUE L'APPRENTI PREPARE (S21.G00.30.025), obligatoire pour un contrat d'apprentissage (CCH-11,
    /// `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`).
    DiplomePrepare, "Niveau de diplôme préparé", "S21.G00.30.025" {
        CapBep = "03",
        Bac = "04",
        BacPlusDeux = "05",
        BacPlusTroisOuQuatre = "06",
        BacPlusCinq = "07",
        BacPlusHuit = "08",
    }
}

impl socle::liste::ListeFermee for DiplomePrepare {
    const TOUTES: &'static [DiplomePrepare] = DiplomePrepare::TOUS;

    fn code(&self) -> R<String> {
        Ok((*self).code().to_string())
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            DiplomePrepare::CapBep => "CAP ou BEP",
            DiplomePrepare::Bac => "Bac, brevet professionnel",
            DiplomePrepare::BacPlusDeux => "Bac +2 : BTS, DUT",
            DiplomePrepare::BacPlusTroisOuQuatre => "Bac +3 ou +4 : licence, master 1",
            DiplomePrepare::BacPlusCinq => "Bac +5 : master 2, ingénieur",
            DiplomePrepare::BacPlusHuit => "Bac +8 : doctorat",
        })
    }
}

groupe! {
    /// `contrat-d-apprentissage-base.json`, entier.
    pub struct TextesDeLApprentissage {
        pub exoneration: TextesDeLExoneration,
        pub plafond_d_un_mois_commence: Fondement,
        pub heures_en_plus: Fondement,
        pub exoneration_ancienne: Fondement,
        /// Un par age et par annee.
        pub minimums: Vec<Fondement>,
        pub avant_la_premiere_tranche: Fondement,
        pub apres_la_derniere_tranche: Fondement,
        pub deja_un_diplome: Fondement,
        pub venu_d_une_autre_formation: Fondement,
        pub plafond_des_majorations: Fondement,
        pub impot: Fondement,
        pub moins_de_onze: Fondement,
    }
}

groupe! {
    pub struct TextesDeLExoneration {
        pub plafond: Fondement,
        pub csg: Fondement,
    }
}

impl ApprentissageDeLaLoi {
    /// L'exoneration ancienne regit-elle un contrat commence le `debut` ?
    fn d_avant(&self, debut: Jour) -> bool {
        debut < self.exoneration_ancienne.contrat_commence_avant
    }
}

/// LA SEULE LECTURE DE `contrat-d-apprentissage-base.json` : sa forme.
pub fn regles() -> R<Arc<TextesDeLApprentissage>> {
    static CACHE: OnceLock<Arc<TextesDeLApprentissage>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        crate::donnee!("contrat-d-apprentissage-base.json"),
        socle::du_logiciel!("Les règles du contrat d'apprentissage livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}

fn de_la_loi() -> R<Arc<ApprentissageDeLaLoi>> {
    Ok(crate::grammaire::calculs()?.mesures.apprentissage.clone())
}

pub fn smic_mensuel(horaire: Par<Smic, Heures>) -> R<Smic> {
    let du_mois = horaire * crate::mots::duree_legale()? * crate::grammaire::calculs()?.mesures.mensualisation.semaines_par_mois.par();
    Ok((du_mois * socle::grandeurs::NombreDeMois::UN).au_centime())
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formation {
    pub annee_au_debut: AnneeDApprentissage,
    pub diplome: DiplomePrepare,
    #[serde(rename = "majoree", default, skip_serializing_if = "DejaCeNiveau::fausse")]
    pub deja_ce_niveau: DejaCeNiveau,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartMajoree {
    part: Taux,
    plafond: Taux,
}

impl PartMajoree {
    pub fn du_conventionnel(&self, sans: Taux, minimum: Par<Montant, Heures>, smic: Par<Smic, Heures>) -> Par<Montant, Heures> {
        minimum.fois_taux(self.part).min(smic.montant().fois_taux(self.plafond)).max(minimum.fois_taux(sans)).au_centime()
    }
}

/// L'EXONERATION DE L'APPRENTI SUR UNE PAIE : jusqu'a quel montant il ne cotise pas, et si la CSG est due au-dela.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exoneration {
    pub plafond: Montant,
    pub csg_au_dela: bool,
    de_ses_heures_en_plus: AuProrata<Montant>,
}

impl Exoneration {
    pub fn au_dela(&self, remuneration: Montant) -> Montant {
        (remuneration - self.plafond).max(Montant::ZERO)
    }

    pub fn heures_en_plus_au_dela(&self, heures_en_plus: Montant, brut: NonNul<Montant>) -> Montant {
        self.de_ses_heures_en_plus.de(self.au_dela(brut.grandeur()), heures_en_plus, brut)
    }

    /// La part d'une remuneration qui ne cotise pas.
    pub fn exonere(&self, remuneration: Montant) -> Montant {
        remuneration.min(self.plafond).max(Montant::ZERO)
    }

    /// La CSG et la CRDS sont-elles dues sur une remuneration `brut` ?
    pub fn csg_due(&self, brut: Brut) -> bool {
        self.csg_au_dela && brut.montant() > self.plafond
    }

    pub fn soumis_a_la_csg(&self, brut: Brut) -> Montant {
        match self.csg_au_dela {
            true => self.au_dela(brut.montant()),
            false => Montant::ZERO,
        }
    }
}

/// L'EXONERATION D'UNE PAIE qui paie `periode`, pour un contrat commence le `debut`, au SMIC horaire `smic`.
pub fn exoneration(debut: Jour, periode: &Periode, smic: Par<Smic, Heures>) -> R<Exoneration> {
    let regles = de_la_loi()?;
    let (part_du_smic, csg_au_dela) = match regles.d_avant(debut) {
        true => (regles.exoneration_ancienne.part_du_smic, false),
        false => (regles.exoneration.part_du_smic, true),
    };
    let mois = periode.fin().mois_civil();
    let entier = smic_mensuel(smic)?.montant().fois_taux(part_du_smic);
    let plafond = regles.plafond_d_un_mois_commence.prorata.de(entier, Jours::du_compte(socle::compte::Compte::de(periode.jours())), Jours::d_un_mois(mois)).au_centime();
    Ok(Exoneration { plafond, csg_au_dela, de_ses_heures_en_plus: regles.heures_en_plus.prorata })
}

pub fn texte_de_l_exoneration(debut: Jour) -> R<Fondement> {
    let regles = de_la_loi()?;
    Ok(match regles.d_avant(debut) {
        true => regles.exoneration_ancienne.source.clone(),
        false => regles.exoneration.source.clone(),
    })
}

/// L'ANNEE D'APPRENTISSAGE au `jour`, d'un contrat commence le `debut` en annee `au_debut` : une de plus a chaque
/// anniversaire du premier jour ; au-dela de la troisieme, la troisieme (D. 6222-28 : une prolongation garde le salaire de
/// la derniere annee).
pub fn annee_au(au_debut: AnneeDApprentissage, debut: &Jour, jour: &Jour) -> R<AnneeDApprentissage> {
    use AnneeDApprentissage::*;
    let revolues = Anciennete::age(debut, jour);
    let suivante = |a| match a {
        Premiere => Deuxieme,
        Deuxieme | Troisieme => Troisieme,
    };
    Ok(match revolues.annees_entieres()?.combien() {
        0 => au_debut,
        1 => suivante(au_debut),
        _ => suivante(suivante(au_debut)),
    })
}

pub(crate) fn textes_des_minimums() -> R<Selon> {
    let regles = de_la_loi()?;
    let selon = regles.minimums.iter().fold(Selon::from(&regles.plus_jeunes.source), |s, m| s.avec(&m.source));
    Ok(selon.avec(&regles.plus_ages.source))
}

pub(crate) fn minimum(age: Anciennete, annee: AnneeDApprentissage, deja_ce_niveau: DejaCeNiveau) -> R<Minimum> {
    let m = sans_majoration(age, annee)?;
    if !deja_ce_niveau.vraie() {
        return Ok(m);
    }
    let regles = de_la_loi()?;
    let (plus, plafond) = (&regles.deja_un_diplome, &regles.plafond_des_majorations);
    let part = m.part_du_smic + plus.points;
    Ok(Minimum {
        majoree: m.part_du_conventionnel.map(|_| PartMajoree { part, plafond: plafond.part_du_smic }),
        part_du_smic: part.min(plafond.part_du_smic).max(m.part_du_smic),
        part_du_conventionnel: m.part_du_conventionnel,
        pourquoi: Raison::de(dit!("à son âge, dans son année d'apprentissage et avec son diplôme"), m.pourquoi.selon().clone().avec(&plus.source).avec(&regles.venu_d_une_autre_formation.source).avec(&plafond.source)),
    })
}

fn sans_majoration(age: Anciennete, annee: AnneeDApprentissage) -> R<Minimum> {
    let regles = de_la_loi()?;
    let de = |part: PartDuMinimum, selon: Selon| Minimum {
        part_du_smic: part.du_smic,
        part_du_conventionnel: part.ou_du_conventionnel.then_some(part.du_smic),
        majoree: None,
        pourquoi: Raison::de(dit!("à son âge et dans son année d'apprentissage"), selon),
    };
    if regles.plus_ages.age.reportee(Anciennete::from).retient(age) {
        return Ok(de(regles.plus_ages.part, Selon::from(&regles.plus_ages.source)));
    }
    let jeunes = Some(&regles.plus_jeunes).filter(|j| j.age.reportee(Anciennete::from).retient(age));
    let de_cet_age = |ages: Ages| match jeunes {
        Some(j) => ages == j.comme,
        None => ages.comprennent(age),
    };
    let m = regles.minimums.iter().find(|m| m.annee == annee && de_cet_age(m.ages)).ok_or_else(|| socle::fichiers::absent("minimums"))?;
    Ok(de(m.part, match jeunes {
        Some(j) => Selon::from(&j.source).avec(&m.source),
        None => Selon::from(&m.source),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(j: &str) -> Jour {
        socle::forme::lire_texte(&format!("\"{}\"", j), "le jour du test").unwrap()
    }

    fn euros(m: &str) -> Montant {
        socle::grandeurs::lu::norme(m).unwrap()
    }

    /// BOSS, exoneration contrat d'apprentissage, § 110 : a 1 200 EUR, l'apprenti ne cotise que sur ce qui depasse la moitie du
    /// SMIC mensuel (1 897,35 EUR au 01/12/2026) ; un contrat commence avant le 01/03/2025, sur ce qui depasse 79 %, sans CSG.
    #[test]
    fn l_apprenti_ne_cotise_qu_au_dela_de_la_moitie_du_smic() {
        let decembre = Periode::du_mois(jour("2026-12-01").mois_civil());
        let smic = socle::grandeurs::lu::norme::<Par<Montant, Heures>>("12.51").unwrap();
        let e = exoneration(jour("2026-09-01"), &decembre, smic).unwrap();
        assert_eq!((e.plafond, e.csg_au_dela), (euros("948.68"), true));
        assert_eq!(e.au_dela(euros("1200.00")), euros("251.32"));
        let ancien = exoneration(jour("2025-02-28"), &decembre, smic).unwrap();
        assert_eq!((ancien.plafond, ancien.csg_au_dela), (euros("1498.91"), false));
    }
}
