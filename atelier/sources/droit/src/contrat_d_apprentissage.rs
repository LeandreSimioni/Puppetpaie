//! LE CONTRAT D'APPRENTISSAGE : ce que l'apprenti ne cotise pas (`exoneration`), son salaire minimum (`minimum`), et ce que
//! sa paie n'impose pas (`impose_au_dela`). Les textes et les valeurs sont dans `contrat-d-apprentissage-base.json` ; ce
//! module n'a que les formules. La taxe d'apprentissage de la compagnie est `apprentissage`.

use std::sync::{Arc, OnceLock};

use crate::source::forme_notee;
use socle::date::{Anciennete, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Jours, Montant, MontantUnitaire, Taux};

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

forme_notee! {
    /// `contrat-d-apprentissage-base.json`, entier.
    pub struct ReglesDeLApprentissage {
        pub exonerations: Vec<ExonerationDeLApprenti>,
        pub minimums: Vec<MinimumDeLApprenti>,
        pub impot: TexteDeLApprentissage,
        pub moins_de_onze: TexteDeLApprentissage,
    }
}

forme_notee! {
    /// Ce que l'apprenti ne cotise pas, pour un contrat dont le premier jour est `contrats_depuis` ou apres (`None` : tout
    /// contrat plus ancien).
    pub struct ExonerationDeLApprenti {
        pub contrats_depuis: Option<Jour>,
        /// La part du SMIC jusqu'a laquelle il ne cotise pas.
        pub part_du_smic: Taux,
        /// La CSG et la CRDS sont dues au-dela de cette part ; sinon, sur rien.
        pub csg_au_dela: bool,
    }
}

forme_notee! {
    /// Le salaire minimum d'un apprenti qui a moins de `moins_de` ans (`None` : la derniere tranche d'age).
    pub struct MinimumDeLApprenti {
        pub moins_de: Option<u32>,
        /// Sa part du SMIC, la premiere, la deuxieme et la troisieme annee.
        pub part_du_smic: [Taux; 3],
        /// La meme part du salaire minimum conventionnel vaut s'il est superieur.
        pub ou_le_minimum_conventionnel: bool,
    }
}

forme_notee! {
    /// Une regle sans valeur, que son texte fonde.
    pub struct TexteDeLApprentissage {}
}

/// LA SEULE LECTURE DE `contrat-d-apprentissage-base.json` : sa forme.
fn regles() -> R<Arc<ReglesDeLApprentissage>> {
    static CACHE: OnceLock<Arc<ReglesDeLApprentissage>> = OnceLock::new();
    socle::forme::livree(
        &CACHE,
        include_str!("../../../../logiciel/donnees/contrat-d-apprentissage-base.json"),
        socle::du_logiciel!("Les règles du contrat d'apprentissage livrées avec le logiciel ne se lisent pas."),
        Ok,
    )
}

/// LE SMIC MENSUEL au SMIC horaire `horaire` : la duree legale, trente-cinq heures sur cinquante-deux semaines, par
/// douzieme (12,51 EUR font 1 897,35 EUR : `atelier/reference/sources/decret-2026-smic-20261201/`).
pub fn smic_mensuel(horaire: MontantUnitaire) -> Montant {
    horaire.fois(HEURES_PAR_SEMAINE * SEMAINES).reparti_sur(MOIS).au_centime()
}

const HEURES_PAR_SEMAINE: usize = 35;
const SEMAINES: usize = 52;
const MOIS: usize = 12;

/// CE QUE LA CARTE DIT DE LA FORMATION D'UN APPRENTI : l'annee du premier jour, le diplome prepare, et le dernier jour de
/// la periode d'apprentissage d'un CDI. « Lorsqu'il est conclu pour une durée indéterminée, le contrat débute par la période
/// d'apprentissage, pendant laquelle il est régi par le présent titre. A l'issue de cette période, la relation contractuelle
/// est régie par les titres II et III du livre II de la première partie » (C. trav. L. 6222-7) ; un contrat a duree limitee
/// l'est jusqu'a sa fin.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formation {
    pub annee_au_debut: AnneeDApprentissage,
    pub diplome: DiplomePrepare,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jusqu_au: Option<Jour>,
}

/// LE DISPOSITIF QUE LA DSN DECLARE D'UN CONTRAT D'APPRENTISSAGE (S21.G00.40.008, « 64 - Contrat d'apprentissage
/// entreprises artisanales ou de moins de 11 salariés », « 65 - Contrat d’apprentissage entreprises non inscrites au
/// répertoire des métiers d’au moins 11 salariés », `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`), selon que la
/// compagnie a ou non atteint onze salaries (`contexte::EffectifsParAnnee::onze`) l'annee du premier jour du contrat.
/// INFERENCE : le code qualifie le contrat, et ne change pas avec l'effectif des annees suivantes.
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
}

impl Exoneration {
    /// La part de `montant` que porte ce qui depasse le plafond, dans une remuneration `brut` : tout le brut au-dela est
    /// reparti entre ses lignes au prorata.
    pub fn au_dela(&self, montant: Montant, brut: Montant) -> Montant {
        if brut <= self.plafond {
            return Montant::ZERO;
        }
        montant.prorata(brut - self.plafond, brut)
    }

    /// La part du brut `brut` qui ne cotise pas.
    pub fn exonere(&self, brut: Montant) -> Montant {
        brut.min(self.plafond).max(Montant::ZERO)
    }

    /// La CSG et la CRDS sont-elles dues sur une remuneration `brut` ?
    pub fn csg_due(&self, brut: Montant) -> bool {
        self.csg_au_dela && brut > self.plafond
    }

    /// Ce que la CSG et la CRDS prennent de `montant`, dans une remuneration `brut`.
    pub fn soumis_a_la_csg(&self, montant: Montant, brut: Montant) -> Montant {
        match self.csg_au_dela {
            true => self.au_dela(montant, brut),
            false => Montant::ZERO,
        }
    }
}

/// L'EXONERATION D'UNE PAIE qui paie `periode`, pour un contrat commence le `debut`, au SMIC horaire `smic` : le plafond
/// est une part du SMIC mensuel, que ni une absence ni un temps partiel ne reduisent ; un mois ou le contrat commence ou
/// finit le reduit au nombre de ses jours calendaires (BOSS, exoneration contrat d'apprentissage, § 120).
pub fn exoneration(debut: Jour, periode: &Periode, smic: MontantUnitaire) -> R<Exoneration> {
    let regles = regles()?;
    let e = regles
        .exonerations
        .iter()
        .filter(|e| e.contrats_depuis.is_none_or(|d| d <= debut))
        .max_by_key(|e| e.contrats_depuis)
        .ok_or_else(|| socle::fichiers::absent("exonerations"))?;
    let mois = periode.fin().mois_civil();
    let entier = smic_mensuel(smic).fois_taux(e.part_du_smic);
    let plafond = entier.prorata(Jours::de_dates(periode.jours().count()), Jours::de_dates(mois.jours() as usize)).au_centime();
    Ok(Exoneration { plafond, csg_au_dela: e.csg_au_dela })
}

/// L'ANNEE D'APPRENTISSAGE au `jour`, d'un contrat commence le `debut` en annee `au_debut` : une de plus a chaque
/// anniversaire du premier jour ; au-dela de la troisieme, la troisieme (D. 6222-28 : une prolongation garde le salaire de
/// la derniere annee).
pub fn annee_au(au_debut: AnneeDApprentissage, debut: &Jour, jour: &Jour) -> AnneeDApprentissage {
    use AnneeDApprentissage::*;
    let revolues = Anciennete::age(debut, jour);
    let suivante = |a| match a {
        Premiere => Deuxieme,
        Deuxieme | Troisieme => Troisieme,
    };
    if revolues >= Anciennete::ans(2) {
        suivante(suivante(au_debut))
    } else if revolues >= Anciennete::ans(1) {
        suivante(au_debut)
    } else {
        au_debut
    }
}

/// LE SALAIRE MINIMUM D'UN APPRENTI pour le mois du `jour` : sa part du SMIC, et si le minimum conventionnel de son emploi
/// vaut quand il est superieur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Minimum {
    pub part_du_smic: Taux,
    pub ou_le_minimum_conventionnel: bool,
}

/// LE SALAIRE MINIMUM de l'apprenti ne le `naissance`, en annee `annee`, pour la paie du mois du `jour`. Son age est celui
/// qu'il avait la veille du premier jour du mois : « à compter du premier jour du mois suivant le jour où l'apprenti
/// atteint dix-huit ans ou vingt et un ans ou vingt-six ans » (D. 6222-31).
pub fn minimum(naissance: &Jour, annee: AnneeDApprentissage, jour: &Jour) -> R<Minimum> {
    let regles = regles()?;
    let age = Anciennete::age(naissance, &jour.mois_civil().precedent().dernier_jour());
    let m = regles
        .minimums
        .iter()
        .find(|m| m.moins_de.is_none_or(|ans| age < Anciennete::ans(ans)))
        .ok_or_else(|| socle::fichiers::absent("minimums"))?;
    let [premiere, deuxieme, troisieme] = m.part_du_smic;
    let part_du_smic = match annee {
        AnneeDApprentissage::Premiere => premiere,
        AnneeDApprentissage::Deuxieme => deuxieme,
        AnneeDApprentissage::Troisieme => troisieme,
    };
    Ok(Minimum { part_du_smic, ou_le_minimum_conventionnel: m.ou_le_minimum_conventionnel })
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
        let smic = euros("12.51").pour_une_unite();
        let e = exoneration(jour("2026-09-01"), &decembre, smic).unwrap();
        assert_eq!((e.plafond, e.csg_au_dela), (euros("948.68"), true));
        assert_eq!(e.au_dela(euros("1200.00"), euros("1200.00")), euros("251.32"));
        let ancien = exoneration(jour("2025-02-28"), &decembre, smic).unwrap();
        assert_eq!((ancien.plafond, ancien.csg_au_dela), (euros("1498.91"), false));
    }

    /// D. 6222-26 : 43 % du SMIC a dix-neuf ans la premiere annee ; D. 6222-31 : la majoration d'age part du premier jour du mois
    /// qui suit l'anniversaire.
    #[test]
    fn le_minimum_suit_l_age_et_l_annee() {
        let part = |naissance: &str, annee, au: &str| minimum(&jour(naissance), annee, &jour(au)).unwrap().part_du_smic;
        assert_eq!(part("2007-05-10", AnneeDApprentissage::Premiere, "2026-12-31"), "43".parse().unwrap());
        assert_eq!(part("2008-12-10", AnneeDApprentissage::Premiere, "2026-12-31"), "27".parse().unwrap());
        assert_eq!(part("2008-12-10", AnneeDApprentissage::Premiere, "2027-01-31"), "43".parse().unwrap());
    }
}
