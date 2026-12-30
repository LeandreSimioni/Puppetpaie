use crate::avis::Selon;
use crate::source::{regle, regles};
use socle::anciennetes::{Anciennetes, LigneDAnciennete};
use socle::date::Anciennete;
use socle::forme::AuMoinsUn;
use socle::grandeurs::{MoisDeSalaire, Taux};
use socle::valeur_de_texte::{FractionDeTexte, Lue, ValeurDeTexte};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PartDUnMois {
    Fraction(FractionDeTexte),
    Taux(Taux),
    Mois(MoisDeSalaire),
}

impl PartDUnMois {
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
    pub struct ParAnnee {
        pub annees: Option<Anciennetes>,
        pub part_d_un_mois: PartDUnMois,
        pub plus: Option<PartDUnMois>,
    }
}

impl ParAnnee {
    fn mois(&self, anciennete: Anciennete, bas: Anciennete, haut: Anciennete) -> MoisDeSalaire {
        let parts = [Some(self.part_d_un_mois), self.plus];
        parts.into_iter().flatten().fold(MoisDeSalaire::ZERO, |n, part| n + anciennete.par_annee(bas, haut, part.par_annee()))
    }

    fn debut(&self) -> Anciennete {
        match self.annees {
            Some(a) => a.debut(),
            None => Anciennete::ZERO,
        }
    }
}

regle! {
    pub struct Palier {
        pub depuis: Option<Anciennetes>,
        pub mois_de_salaire: MoisDeSalaire,
    }
}

impl Palier {
    pub fn debut(&self) -> Anciennete {
        match self.depuis {
            Some(a) => a.debut(),
            None => Anciennete::ZERO,
        }
    }
}

regle! {
    pub struct Tableau {
        pub lignes: Vec<LigneDAnciennete>,
    }
}

regles! {
    pub struct Paliers {
        pub avant: Option<ParAnnee>,
        pub paliers: AuMoinsUn<Palier>,
    }
}

regles! {
    pub enum Bareme {
        ParTranches(AuMoinsUn<ParAnnee>),
        ParAnneesRevolues(AuMoinsUn<ParAnnee>),
        ParBandes(AuMoinsUn<ParAnnee>),
        EnPlus(AuMoinsUn<ParAnnee>),
        ParPaliers(Paliers),
        ParTableau(Tableau),
        ParTableauAuProrata(Tableau),
    }
}

impl Bareme {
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
    fn atteinte(&self, anciennete: Anciennete) -> Option<(LigneDAnciennete, Option<LigneDAnciennete>)> {
        let i = self.lignes.iter().rposition(|l| anciennete >= l.depuis())?;
        Some((self.lignes[i], self.lignes.get(i + 1).copied()))
    }
}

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
