use crate::grandeurs::{decimal, Coefficient, Grandeur};
use crate::num::Decimal;
use rust_decimal::RoundingStrategy;
use crate::valeur_de_texte::{a_plat, nombre_dit_dans, ValeurDeTexte};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrondi(Forme);

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Forme {
    ALEuro,
    ALaDizaineDeCentimes,
    AuDixMillieme,
    /// Un montant, ses deux decimales ecrites.
    AuCentime,
    AuCentieme,
    AuCentiemeInferieur,
    AuCentiemeLaMoitieVersLeBas,
    ALEntierInferieur,
    ALEntierSuperieur,
}

impl Forme {
    /// Celles qu'un exemple distingue.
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

    fn arrondir(self, d: Decimal) -> Decimal {
        use RoundingStrategy::{AwayFromZero, MidpointAwayFromZero, MidpointTowardZero, ToZero};
        let (decimales, vers) = match self {
            Forme::ALEuro => (0, MidpointAwayFromZero),
            Forme::ALaDizaineDeCentimes => (1, MidpointAwayFromZero),
            Forme::AuDixMillieme => (4, MidpointAwayFromZero),
            Forme::AuCentime | Forme::AuCentieme => (2, MidpointAwayFromZero),
            Forme::AuCentiemeInferieur => (2, ToZero),
            Forme::AuCentiemeLaMoitieVersLeBas => (2, MidpointTowardZero),
            Forme::ALEntierInferieur => (0, ToZero),
            Forme::ALEntierSuperieur => (0, AwayFromZero),
        };
        let mut rond = d.round_dp_with_strategy(decimales, vers);
        match self {
            Forme::AuCentime => rond.rescale(decimales),
            _ => rond = rond.normalize(),
        }
        rond
    }

    fn mots(self) -> &'static [&'static str] {
        match self {
            Forme::ALEuro => &["à l'euro le plus proche"],
            Forme::ALaDizaineDeCentimes => &["à la dizaine de centimes d'euro la plus proche"],
            Forme::AuDixMillieme => &["au dix millième le plus proche"],
            Forme::AuCentime => &["au centime le plus proche"],
            Forme::AuCentieme => &["à deux décimales"],
            Forme::AuCentiemeInferieur => &["il n'est pas tenu compte de la fraction d'effectif au-delà de la deuxième décimale"],
            Forme::AuCentiemeLaMoitieVersLeBas => &[],
            Forme::ALEntierInferieur => &["à l'entier inférieur", "nombre entier immédiatement inférieur", "au nombre entier obtenu"],
            Forme::ALEntierSuperieur => &["à l'entier supérieur", "nombre entier immédiatement supérieur"],
        }
    }
}

impl Arrondi {
    pub fn de<G: Grandeur>(self, g: G) -> G {
        crate::grandeurs::arrondie(g, |d| self.0.arrondir(d))
    }
}

fn sans_coupe(texte: &str) -> String {
    a_plat(texte).replace(&format!("{} ", crate::texte::COUPURE), "")
}

impl ValeurDeTexte for Arrondi {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Arrondi, D::Error> {
        <Forme as serde::Deserialize>::deserialize(d).map(Arrondi)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        let texte = sans_coupe(texte);
        self.0.mots().iter().any(|m| texte.contains(&a_plat(m)))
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
        Arrondi(self.forme)
    }

    pub fn de<G: Grandeur>(&self, g: G) -> G {
        self.arrondi().de(g)
    }

    fn les_donne(&self, forme: Forme) -> bool {
        self.exemples.iter().all(|e| e.exact().is_some_and(|x| forme.arrondir(x) == decimal(e.donne.0)))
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
