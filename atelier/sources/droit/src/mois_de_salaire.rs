//! LES MOIS DE SALAIRE QU'UN TEXTE DONNE A L'ANCIENNETE, pour une fin de contrat : l'indemnite de licenciement, la mise et le
//! depart a la retraite, dans la loi (`permanents`) comme dans une convention (`clauses`). Un bareme s'ecrit ligne a ligne,
//! chacune avec sa phrase ; ses sortes disent comment les lignes se suivent.

use crate::avis::Selon;
use crate::source::{regle, regles};
use socle::anciennetes::{Anciennetes, LigneDAnciennete};
use socle::date::Anciennete;
use socle::forme::AuMoinsUn;
use socle::grandeurs::{MoisDeSalaire, Taux};
use socle::valeur_de_texte::{FractionDeTexte, Lue, ValeurDeTexte};

/// CE QU'UNE ANNEE D'ANCIENNETE DONNE D'UN MOIS DE SALAIRE, tel que le texte l'ecrit : une fraction (« un quart de mois » :
/// `{"numerateur": 1, "denominateur": 4}`), un pourcentage (« 30 % de mois » : `{"taux": 30}`) ou des mois (« 1 mois
/// d'appointements » : `{"mois": 1}`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PartDUnMois {
    Fraction(FractionDeTexte),
    Taux(Taux),
    Mois(MoisDeSalaire),
}

impl PartDUnMois {
    /// Les mois de salaire de chaque annee.
    fn par_annee(self) -> MoisDeSalaire {
        match self {
            PartDUnMois::Fraction(f) => f.into(),
            PartDUnMois::Taux(t) => t.into(),
            PartDUnMois::Mois(m) => m,
        }
    }
}

impl std::fmt::Display for PartDUnMois {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            PartDUnMois::Fraction(n) => write!(f, "{}", n),
            PartDUnMois::Taux(t) => write!(f, "{} %", socle::grandeurs::ecrit::texte::dit(*t)),
            PartDUnMois::Mois(m) => write!(f, "{}", m.ecrits_sans_zero()),
        }
    }
}

impl ValeurDeTexte for PartDUnMois {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PartDUnMois, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Ecrite {
            Taux(EnTaux),
            Mois(EnMoisDeSalaire),
            Fraction(Lue<FractionDeTexte>),
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct EnTaux {
            taux: Taux,
        }
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct EnMoisDeSalaire {
            mois: MoisDeSalaire,
        }
        Ok(match <Ecrite as serde::Deserialize>::deserialize(d)? {
            Ecrite::Taux(EnTaux { taux }) => PartDUnMois::Taux(taux),
            Ecrite::Mois(EnMoisDeSalaire { mois }) => PartDUnMois::Mois(mois),
            Ecrite::Fraction(Lue(f)) => PartDUnMois::Fraction(f),
        })
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            PartDUnMois::Fraction(f) => f.se_lit_dans(texte),
            PartDUnMois::Taux(t) => t.se_lit_dans(texte),
            PartDUnMois::Mois(m) => m.se_lit_dans(texte),
        }
    }
}

regle! {
    /// Une ligne d'un bareme par annee (R1234-2) : ce que donne chaque annee de ces anciennetes, et `plus` quand le texte ajoute
    /// une seconde fraction (3090, annexe III, 4.6 : « 1/4 + 1/15 de mois »). Sans `annees`, elle vaut pour toutes.
    pub struct ParAnnee {
        pub annees: Option<Anciennetes>,
        pub part_d_un_mois: PartDUnMois,
        pub plus: Option<PartDUnMois>,
    }
}

impl ParAnnee {
    /// Les mois de salaire des annees de `anciennete`, de `bas` a `haut`.
    fn mois(&self, anciennete: Anciennete, bas: Anciennete, haut: Anciennete) -> MoisDeSalaire {
        let parts = [Some(self.part_d_un_mois), self.plus];
        parts.into_iter().flatten().fold(MoisDeSalaire::ZERO, |n, part| n + anciennete.par_annee(bas, haut, part.par_annee()))
    }

    /// D'ou ses anciennetes partent.
    fn debut(&self) -> Anciennete {
        match self.annees {
            Some(a) => a.debut(),
            None => Anciennete::ZERO,
        }
    }
}

regle! {
    /// Un forfait de mois de salaire a partir d'une anciennete (D1237-1) ; sans elle, des le premier jour.
    pub struct Palier {
        pub depuis: Option<Anciennetes>,
        pub mois_de_salaire: MoisDeSalaire,
    }
}

impl Palier {
    /// L'anciennete d'ou il se doit.
    pub fn debut(&self) -> Anciennete {
        match self.depuis {
            Some(a) => a.debut(),
            None => Anciennete::ZERO,
        }
    }
}

regle! {
    /// Le tableau d'un article, ligne par ligne : un nombre d'annees, et ses mois de salaire.
    pub struct Tableau {
        pub lignes: Vec<LigneDAnciennete>,
    }
}

regles! {
    /// Des forfaits, et ce que l'annee donne avant le premier (1285, V.12 : « entre 2 et 5 ans d'ancienneté : 1/10 de mois de
    /// salaire par année »).
    pub struct Paliers {
        pub avant: Option<ParAnnee>,
        pub paliers: AuMoinsUn<Palier>,
    }
}

regles! {
    /// UN BAREME EN MOIS DE SALAIRE, et comment ses lignes se suivent.
    pub enum Bareme {
        /// Chaque annee, a la ligne de la tranche ou elle tombe (R1234-2) ; une tranche part d'ou finit la precedente.
        ParTranches(AuMoinsUn<ParAnnee>),
        /// Les memes, quand le texte ne compte que les annees revolues.
        ParAnneesRevolues(AuMoinsUn<ParAnnee>),
        /// La derniere ligne atteinte, pour toutes les annees.
        ParBandes(AuMoinsUn<ParAnnee>),
        /// Chaque ligne s'ajoute aux autres, d'ou elle part jusqu'au bout.
        EnPlus(AuMoinsUn<ParAnnee>),
        /// Le dernier forfait atteint.
        ParPaliers(Paliers),
        /// La derniere ligne atteinte d'un tableau.
        ParTableau(Tableau),
        /// Les memes, et l'annee incomplete au prorata de ses mois complets, vers la ligne suivante.
        ParTableauAuProrata(Tableau),
    }
}

impl Bareme {
    /// LES MOIS DE SALAIRE QU'IL DONNE A `anciennete`.
    pub fn mois(&self, anciennete: Anciennete) -> MoisDeSalaire {
        match self {
            Bareme::ParTranches(lignes) => par_tranches(lignes.iter(), anciennete),
            Bareme::ParAnneesRevolues(lignes) => par_tranches(lignes.iter(), anciennete.ans_revolus()),
            Bareme::ParBandes(lignes) => match lignes.iter().filter(|l| anciennete >= l.debut()).last() {
                Some(l) => l.mois(anciennete, Anciennete::ZERO, anciennete),
                None => MoisDeSalaire::ZERO,
            },
            Bareme::EnPlus(lignes) => lignes.iter().fold(MoisDeSalaire::ZERO, |n, l| n + l.mois(anciennete, l.debut(), anciennete)),
            Bareme::ParPaliers(p) => match p.paliers.iter().filter(|x| anciennete >= x.debut()).last() {
                Some(palier) => palier.mois_de_salaire,
                None => match p.avant.as_ref().filter(|a| anciennete >= a.debut()) {
                    Some(avant) => avant.mois(anciennete, Anciennete::ZERO, anciennete),
                    None => MoisDeSalaire::ZERO,
                },
            },
            Bareme::ParTableau(t) => match t.atteinte(anciennete) {
                Some((ligne, _)) => ligne.mois(),
                None => MoisDeSalaire::ZERO,
            },
            Bareme::ParTableauAuProrata(t) => match t.atteinte(anciennete) {
                Some((ligne, Some(suivante))) => ligne.vers(suivante, anciennete.mois_complets()),
                Some((ligne, None)) => ligne.mois(),
                None => MoisDeSalaire::ZERO,
            },
        }
    }

    /// Les phrases de ses lignes.
    pub fn selon(&self) -> Selon {
        match self {
            Bareme::ParTranches(l) | Bareme::ParAnneesRevolues(l) | Bareme::ParBandes(l) | Bareme::EnPlus(l) => l.iter().skip(1).fold(Selon::from(&l.premier().source), |s, x| s.avec(&x.source)),
            Bareme::ParPaliers(p) => {
                let premier = Selon::from(&p.paliers.premier().source);
                p.avant.iter().map(|a| &a.source).chain(p.paliers.iter().skip(1).map(|x| &x.source)).fold(premier, |s, x| s.avec(x))
            }
            Bareme::ParTableau(t) | Bareme::ParTableauAuProrata(t) => Selon::from(&t.source),
        }
    }
}

impl Tableau {
    /// La derniere ligne que `anciennete` atteint, et celle qui la suit.
    fn atteinte(&self, anciennete: Anciennete) -> Option<(LigneDAnciennete, Option<LigneDAnciennete>)> {
        let i = self.lignes.iter().rposition(|l| anciennete >= l.depuis())?;
        Some((self.lignes[i], self.lignes.get(i + 1).copied()))
    }
}

/// Chaque annee de `anciennete` a la ligne de la tranche ou elle tombe.
pub fn par_tranches<'l>(lignes: impl IntoIterator<Item = &'l ParAnnee>, anciennete: Anciennete) -> MoisDeSalaire {
    let (mut total, mut bas) = (MoisDeSalaire::ZERO, Anciennete::ZERO);
    for l in lignes {
        let haut = match l.annees {
            Some(a) => a.haut(anciennete),
            None => anciennete,
        };
        total = total + l.mois(anciennete, bas, haut);
        bas = haut;
    }
    total
}
