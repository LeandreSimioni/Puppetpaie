//! LE CONTRAT D'APPRENTISSAGE : ce que l'apprenti ne cotise pas (`exoneration`), son salaire minimum (`minimum`), et ce que
//! sa paie n'impose pas (`impose_au_dela`). Les textes et les valeurs sont dans `contrat-d-apprentissage-base.json` ; ce
//! module n'a que les formules. La taxe d'apprentissage de la compagnie est `apprentissage`.

use std::sync::{Arc, OnceLock};

use crate::alternance::Minimum;
use crate::avis::{Raison, Selon};
use crate::dit;
use crate::source::{regle, regles as groupe, Fondement};
use socle::date::{Anciennete, Duree, EnMois, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Heures, Jours, Montant, NonNul, Par, Taux};
use socle::valeur_de_texte::{Ages, AuProrata, Borne, ValeurDeTexte};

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
    pub struct ReglesDeLApprentissage {
        pub exoneration: ExonerationDeLApprenti,
        pub plafond_d_un_mois_commence: PlafondDUnMoisCommence,
        pub heures_en_plus: HeuresEnPlusDeLApprenti,
        pub exoneration_ancienne: ExonerationAncienne,
        pub minimums: Vec<MinimumsDUneTranche>,
        pub avant_la_premiere_tranche: MinimumDesPlusJeunes,
        pub apres_la_derniere_tranche: MinimumDesPlusAges,
        pub deja_un_diplome: MajorationDuDiplome,
        pub plafond_des_majorations: PlafondDesMajorations,
        pub impot: Fondement,
        pub moins_de_onze: Fondement,
    }
}

regle! {
    pub struct ExonerationDeLApprenti {
        pub part_du_smic: Taux,
    }
}

regle! {
    pub struct PlafondDUnMoisCommence {
        pub reduit: AuProrata<Jours>,
    }
}

regle! {
    pub struct HeuresEnPlusDeLApprenti {
        pub reduites: AuProrata<Montant>,
    }
}

regle! {
    pub struct ExonerationAncienne {
        pub contrat_commence_avant: Jour,
        pub part_du_smic: Taux,
    }
}

impl ExonerationAncienne {
    fn regit(&self, debut: Jour) -> bool {
        debut < self.contrat_commence_avant
    }
}

groupe! {
    pub struct MinimumsDUneTranche {
        pub ages: TrancheDAge,
        pub annees: Vec<MinimumDUneAnnee>,
    }
}

regle! {
    pub struct TrancheDAge {
        pub ages: Ages,
    }
}

regle! {
    pub struct MinimumDUneAnnee {
        pub annee: AnneeDApprentissage,
        pub part_du_smic: Taux,
        pub ou_le_minimum_conventionnel: OuLeMinimumConventionnel,
    }
}

regle! {
    pub struct MinimumDesPlusJeunes {
        pub age: Borne<Duree<EnMois>>,
        pub comme: Ages,
    }
}

regle! {
    pub struct MinimumDesPlusAges {
        pub age: Borne<Duree<EnMois>>,
        pub part_du_smic: Taux,
        pub ou_le_minimum_conventionnel: OuLeMinimumConventionnel,
    }
}

regle! {
    pub struct MajorationDuDiplome {
        pub duree: Borne<Duree<EnMois>>,
        pub points: Taux,
    }
}

regle! {
    pub struct PlafondDesMajorations {
        pub part_du_smic: Taux,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OuLeMinimumConventionnel(bool);

impl OuLeMinimumConventionnel {
    fn part(self, part: Taux) -> Option<Taux> {
        self.0.then_some(part)
    }
}

impl ValeurDeTexte for OuLeMinimumConventionnel {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<OuLeMinimumConventionnel, D::Error> {
        <bool as serde::Deserialize>::deserialize(d).map(OuLeMinimumConventionnel)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.contains("s'il est supérieur, du salaire minimum conventionnel") == self.0
    }
}

impl ValeurDeTexte for AnneeDApprentissage {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AnneeDApprentissage, D::Error> {
        <AnneeDApprentissage as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let rang = match self {
            AnneeDApprentissage::Premiere => 1,
            AnneeDApprentissage::Deuxieme => 2,
            AnneeDApprentissage::Troisieme => 3,
        };
        socle::valeur_de_texte::rang_dit_dans(texte, rang, "année")
    }
}

/// LA SEULE LECTURE DE `contrat-d-apprentissage-base.json` : sa forme.
pub fn regles() -> R<Arc<ReglesDeLApprentissage>> {
    static CACHE: OnceLock<Arc<ReglesDeLApprentissage>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        crate::donnee!("contrat-d-apprentissage-base.json"),
        socle::du_logiciel!("Les règles du contrat d'apprentissage livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}

pub fn smic_mensuel(horaire: Par<Montant, Heures>) -> R<Montant> {
    let du_mois = horaire * crate::mots::duree_legale()? * crate::grammaire::calculs()?.mesures.mensualisation.semaines_par_mois.par();
    Ok((du_mois * socle::grandeurs::NombreDeMois::UN).au_centime())
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formation {
    pub annee_au_debut: AnneeDApprentissage,
    pub diplome: DiplomePrepare,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub majoree: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartMajoree {
    part: Taux,
    plafond: Taux,
}

impl PartMajoree {
    pub fn du_conventionnel(&self, sans: Taux, minimum: Par<Montant, Heures>, smic: Par<Montant, Heures>) -> Par<Montant, Heures> {
        minimum.fois_taux(self.part).min(smic.fois_taux(self.plafond)).max(minimum.fois_taux(sans)).au_centime()
    }
}

pub fn dispositif(onze: bool) -> crate::natures::DispositifDePolitiquePublique {
    use crate::natures::DispositifDePolitiquePublique::{ApprentissageArtisanal, ApprentissageNonInscrit};
    match onze {
        true => ApprentissageNonInscrit,
        false => ApprentissageArtisanal,
    }
}

/// LE CODE DE SON EXONERATION A L'URSSAF (S21.G00.81.001), selon la meme loi que son dispositif : « 001 - Exonération de
/// cotisations au titre de l'emploi d'un apprenti (loi de 1979) », « 002 [...] (loi de 1987) »
/// (`atelier/reference/norme-dsn/texte/bloc-S21.G00.81.txt`).
pub fn code_de_l_exoneration(onze: bool) -> crate::code_cotisation::CodeCotisation81 {
    match onze {
        true => crate::code_cotisation::CodeCotisation81::ApprentiLoi1987,
        false => crate::code_cotisation::CodeCotisation81::ApprentiLoi1979,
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
    pub fn au_dela(&self, brut: Montant) -> Montant {
        (brut - self.plafond).max(Montant::ZERO)
    }

    pub fn heures_en_plus_au_dela(&self, heures_en_plus: Montant, brut: NonNul<Montant>) -> Montant {
        self.de_ses_heures_en_plus.de(self.au_dela(brut.grandeur()), heures_en_plus, brut)
    }

    /// La part du brut `brut` qui ne cotise pas.
    pub fn exonere(&self, brut: Montant) -> Montant {
        brut.min(self.plafond).max(Montant::ZERO)
    }

    /// La CSG et la CRDS sont-elles dues sur une remuneration `brut` ?
    pub fn csg_due(&self, brut: Montant) -> bool {
        self.csg_au_dela && brut > self.plafond
    }

    pub fn soumis_a_la_csg(&self, brut: Montant) -> Montant {
        match self.csg_au_dela {
            true => self.au_dela(brut),
            false => Montant::ZERO,
        }
    }
}

/// L'EXONERATION D'UNE PAIE qui paie `periode`, pour un contrat commence le `debut`, au SMIC horaire `smic` : le plafond
/// est une part du SMIC mensuel, que ni une absence ni un temps partiel ne reduisent ; un mois ou le contrat commence ou
/// finit le reduit au nombre de ses jours calendaires (BOSS, exoneration contrat d'apprentissage, § 120).
pub fn exoneration(debut: Jour, periode: &Periode, smic: Par<Montant, Heures>) -> R<Exoneration> {
    let regles = regles()?;
    let (part_du_smic, csg_au_dela) = match regles.exoneration_ancienne.regit(debut) {
        true => (regles.exoneration_ancienne.part_du_smic, false),
        false => (regles.exoneration.part_du_smic, true),
    };
    let mois = periode.fin().mois_civil();
    let entier = smic_mensuel(smic)?.fois_taux(part_du_smic);
    let plafond = crate::grammaire::calculs()?.mesures.proratas.plafond_d_un_mois_commence.prorata.de(entier, Jours::du_compte(socle::compte::Compte::de(periode.jours())), Jours::d_un_mois(mois)).au_centime();
    Ok(Exoneration { plafond, csg_au_dela, de_ses_heures_en_plus: regles.heures_en_plus.reduites })
}

pub fn texte_de_l_exoneration(debut: Jour) -> R<Fondement> {
    let regles = regles()?;
    Ok(match regles.exoneration_ancienne.regit(debut) {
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
    let regles = regles()?;
    let selon = regles.minimums.iter().fold(Selon::from(&regles.avant_la_premiere_tranche.source), |s, t| s.avec(&t.ages.source));
    Ok(selon.avec(&regles.apres_la_derniere_tranche.source))
}

pub(crate) fn minimum(age: Anciennete, annee: AnneeDApprentissage, majoree: bool) -> R<Minimum> {
    let m = sans_majoration(age, annee)?;
    if !majoree {
        return Ok(m);
    }
    let regles = regles()?;
    let (plus, plafond) = (&regles.deja_un_diplome, &regles.plafond_des_majorations);
    let part = m.part_du_smic + plus.points;
    Ok(Minimum {
        majoree: m.part_du_conventionnel.map(|_| PartMajoree { part, plafond: plafond.part_du_smic }),
        part_du_smic: part.min(plafond.part_du_smic).max(m.part_du_smic),
        part_du_conventionnel: m.part_du_conventionnel,
        pourquoi: Raison::de(dit!("à son âge, dans son année d'apprentissage et avec son diplôme"), m.pourquoi.selon().clone().avec(&plus.source).avec(&plafond.source)),
    })
}

fn sans_majoration(age: Anciennete, annee: AnneeDApprentissage) -> R<Minimum> {
    let regles = regles()?;
    let de = |part_du_smic: Taux, conventionnel: OuLeMinimumConventionnel, selon: Selon| Minimum {
        part_du_smic,
        part_du_conventionnel: conventionnel.part(part_du_smic),
        majoree: None,
        pourquoi: Raison::de(dit!("à son âge et dans son année d'apprentissage"), selon),
    };
    let ages = &regles.apres_la_derniere_tranche;
    if ages.age.reportee(Anciennete::from).retient(age) {
        return Ok(de(ages.part_du_smic, ages.ou_le_minimum_conventionnel, Selon::from(&ages.source)));
    }
    let jeunes = &regles.avant_la_premiere_tranche;
    let (tranche, selon) = match jeunes.age.reportee(Anciennete::from).retient(age) {
        true => (regles.minimums.iter().find(|t| t.ages.ages == jeunes.comme), Some(Selon::from(&jeunes.source))),
        false => (regles.minimums.iter().find(|t| t.ages.ages.comprennent(age)), None),
    };
    let t = tranche.ok_or_else(|| socle::fichiers::absent("minimums"))?;
    let m = t.annees.iter().find(|m| m.annee == annee).ok_or_else(|| socle::fichiers::absent("annees"))?;
    let selon = match selon {
        Some(s) => s.avec(&t.ages.source),
        None => Selon::from(&t.ages.source),
    };
    Ok(de(m.part_du_smic, m.ou_le_minimum_conventionnel, selon.avec(&m.source)))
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
