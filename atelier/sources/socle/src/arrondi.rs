use crate::grandeurs::{decimal, Coefficient, Grandeur};
use crate::num::Decimal;
use rust_decimal::RoundingStrategy;
use crate::valeur_de_texte::{a_plat, nombre_dit_dans, ValeurDeTexte};

/// A QUELLE UNITE UN NOMBRE S'ARRONDIT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unite {
    Entier,
    DizaineDeCentimes,
    /// Un montant, ses deux decimales ecrites.
    Centime,
    Centieme,
    DixMillieme,
}

/// VERS OU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vers {
    /// Un demi compte pour un.
    LePlusProche,
    LePlusProcheUnDemiPourRien,
    LeBas,
    LeHaut,
}

impl Unite {
    fn decimales(self) -> u32 {
        match self {
            Unite::Entier => 0,
            Unite::DizaineDeCentimes => 1,
            Unite::Centime | Unite::Centieme => 2,
            Unite::DixMillieme => 4,
        }
    }

    /// Tant de cette unite font-ils une de l'autre ?
    pub fn font(self, tant: Coefficient, une: Unite) -> bool {
        decimal(tant) * Decimal::new(1, self.decimales()) == Decimal::new(1, une.decimales())
    }

    pub fn a_tant_de_decimales(n: Coefficient) -> Option<Unite> {
        [Unite::Entier, Unite::Centieme, Unite::DixMillieme].into_iter().find(|u| Decimal::from(u.decimales()) == decimal(n))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrondi {
    unite: Unite,
    vers: Vers,
}

impl std::fmt::Display for Arrondi {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self.unite {
            Unite::Entier => "à l'entier",
            Unite::DizaineDeCentimes => "à la dizaine de centimes",
            Unite::Centime => "au centime",
            Unite::Centieme => "à deux décimales",
            Unite::DixMillieme => "à quatre décimales",
        })?;
        f.write_str(match self.vers {
            Vers::LePlusProche => ", au plus proche, un demi compte pour un",
            Vers::LePlusProcheUnDemiPourRien => ", au plus proche, un demi ne compte pas",
            Vers::LeBas => ", en dessous",
            Vers::LeHaut => ", au-dessus",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Forme {
    ALEuro,
    ALaDizaineDeCentimes,
    AuDixMillieme,
    AuCentieme,
    AuCentiemeInferieur,
    AuCentiemeLaMoitieVersLeBas,
    ALEntierInferieur,
    ALEntierSuperieur,
}

impl Forme {
    const TOUTES: [Forme; 8] = [
        Forme::ALEuro,
        Forme::ALaDizaineDeCentimes,
        Forme::AuDixMillieme,
        Forme::AuCentieme,
        Forme::AuCentiemeInferieur,
        Forme::AuCentiemeLaMoitieVersLeBas,
        Forme::ALEntierInferieur,
        Forme::ALEntierSuperieur,
    ];

    fn arrondi(self) -> Arrondi {
        let (unite, vers) = match self {
            Forme::ALEuro => (Unite::Entier, Vers::LePlusProche),
            Forme::ALaDizaineDeCentimes => (Unite::DizaineDeCentimes, Vers::LePlusProche),
            Forme::AuDixMillieme => (Unite::DixMillieme, Vers::LePlusProche),
            Forme::AuCentieme => (Unite::Centieme, Vers::LePlusProche),
            Forme::AuCentiemeInferieur => (Unite::Centieme, Vers::LeBas),
            Forme::AuCentiemeLaMoitieVersLeBas => (Unite::Centieme, Vers::LePlusProcheUnDemiPourRien),
            Forme::ALEntierInferieur => (Unite::Entier, Vers::LeBas),
            Forme::ALEntierSuperieur => (Unite::Entier, Vers::LeHaut),
        };
        Arrondi { unite, vers }
    }

    fn mots(self) -> &'static [&'static str] {
        match self {
            Forme::ALEuro => &["à l'euro le plus proche"],
            Forme::ALaDizaineDeCentimes => &["à la dizaine de centimes d'euro la plus proche"],
            Forme::AuDixMillieme => &["au dix millième le plus proche"],
            Forme::AuCentieme => &["à deux décimales"],
            Forme::AuCentiemeInferieur => &["il n'est pas tenu compte de la fraction d'effectif au-delà de la deuxième décimale"],
            Forme::AuCentiemeLaMoitieVersLeBas => &[],
            Forme::ALEntierInferieur => &["à l'entier inférieur", "nombre entier immédiatement inférieur", "au nombre entier obtenu"],
            Forme::ALEntierSuperieur => &["à l'entier supérieur", "nombre entier immédiatement supérieur"],
        }
    }
}

impl Arrondi {
    pub fn a(unite: Unite, vers: Vers) -> Arrondi {
        Arrondi { unite, vers }
    }

    pub fn decimales(self) -> u32 {
        self.unite.decimales()
    }

    pub fn de<G: Grandeur>(self, g: G) -> G {
        crate::grandeurs::arrondie(g, |d| self.arrondir(d))
    }

    fn arrondir(self, d: Decimal) -> Decimal {
        let vers = match self.vers {
            Vers::LePlusProche => RoundingStrategy::MidpointAwayFromZero,
            Vers::LePlusProcheUnDemiPourRien => RoundingStrategy::MidpointTowardZero,
            Vers::LeBas => RoundingStrategy::ToZero,
            Vers::LeHaut => RoundingStrategy::AwayFromZero,
        };
        let mut rond = d.round_dp_with_strategy(self.decimales(), vers);
        match self.unite {
            Unite::Centime => rond.rescale(self.decimales()),
            _ => rond = rond.normalize(),
        }
        rond
    }
}

fn sans_coupe(texte: &str) -> String {
    a_plat(texte).replace(&format!("{} ", crate::texte::COUPURE), "")
}

impl ValeurDeTexte for Arrondi {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Arrondi, D::Error> {
        <Forme as serde::Deserialize>::deserialize(d).map(Forme::arrondi)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let texte = sans_coupe(texte);
        Forme::TOUTES.into_iter().filter(|f| f.arrondi() == *self).any(|f| f.mots().iter().any(|m| texte.contains(&a_plat(m))))
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Exemple {
    somme: Vec<Vec<crate::grandeurs::lu::court::Lue<Coefficient>>>,
    sur: Option<crate::grandeurs::lu::court::Lue<Coefficient>>,
    donne: crate::grandeurs::lu::court::Lue<Coefficient>,
}

impl Exemple {
    fn exact(&self) -> Option<Decimal> {
        let mut total = Decimal::ZERO;
        for produit in &self.somme {
            let mut p = Decimal::ONE;
            for f in produit {
                p = p.checked_mul(decimal(f.0))?;
            }
            total = total.checked_add(p)?;
        }
        match &self.sur {
            None => Some(total),
            Some(d) => total.checked_div(decimal(d.0)),
        }
    }

    fn est_dit_par(&self, textes: &[&str]) -> bool {
        let textes: Vec<String> = textes.iter().map(|t| sans_coupe(t).replace(" x", " x ")).collect();
        let dit = |n: Decimal| textes.iter().any(|t| nombre_dit_dans(t, n, &|_, _| true, &[]));
        dit(decimal(self.donne.0)) && self.somme.iter().flatten().chain(&self.sur).map(|n| decimal(n.0)).all(|n| dit(n) || dit(n * Decimal::ONE_HUNDRED))
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrondiMontre {
    forme: Forme,
    exemples: Vec<Exemple>,
}

impl ArrondiMontre {
    pub fn arrondi(&self) -> Arrondi {
        self.forme.arrondi()
    }

    pub fn de<G: Grandeur>(&self, g: G) -> G {
        self.arrondi().de(g)
    }

    fn les_donne(&self, forme: Forme) -> bool {
        self.exemples.iter().all(|e| e.exact().is_some_and(|x| forme.arrondi().arrondir(x) == decimal(e.donne.0)))
    }
}

impl ValeurDeTexte for ArrondiMontre {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ArrondiMontre, D::Error> {
        <ArrondiMontre as serde::Deserialize>::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        self.est_dite_par(&[texte])
    }

    fn est_dite_par(&self, textes: &[&str]) -> bool {
        self.exemples.iter().all(|e| e.est_dit_par(textes)) && Forme::TOUTES.into_iter().all(|f| self.les_donne(f) == (f == self.forme))
    }
}
