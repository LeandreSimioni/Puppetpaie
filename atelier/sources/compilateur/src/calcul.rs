//! LE CALCUL D'UNE REGLE : la paie donne les valeurs et les faits que la regle nomme ; un seul code les fait tourner toutes.

use crate::arbre::{Arbre, Operation};
use crate::lecture::Lecture;
use rust_decimal::{Decimal, RoundingStrategy};

/// Le jour ou la regle se pose, donne par la paie : l'annee, le mois, le jour (20260131).
pub const LE_JOUR: &str = "le jour";

/// Ce que la regle repond : une valeur, ou un fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reponse {
    Valeur(Decimal),
    Fait(bool),
}

/// Ce que la paie sait, par le nom que la regle lui donne.
pub trait Connu {
    fn valeur(&self, nom: &str) -> Option<Decimal>;
    fn fait(&self, nom: &str) -> Option<bool>;
}

/// Une fraction : « divise par 21, multiplie par 21 » rend le nombre de depart.
#[derive(Clone, Copy)]
struct Fraction(Decimal, Decimal);

struct Marche<'a> {
    connu: &'a dyn Connu,
    /// « X est au moins egal a Y », « X est arrondi a » : dits par une phrase du meme texte, dans leur ordre.
    ajustements: Vec<(&'a Arbre, &'a Arbre)>,
}

fn manque(a: &Arbre) -> String {
    format!("il manque « {} »", a)
}

impl Marche<'_> {
    /// La valeur d'un nom : celle que la paie donne, puis chaque ajustement que le texte en fait.
    fn nom(&self, nom: &Arbre, jusqu_a: usize) -> Result<Fraction, String> {
        match self.ajustements[..jusqu_a].iter().rposition(|(x, _)| *x == nom) {
            Some(i) => self.valeur(self.ajustements[i].1, i),
            None => Ok(Fraction(self.connu.valeur(&nom.to_string()).ok_or_else(|| manque(nom))?, Decimal::ONE)),
        }
    }

    fn valeur(&self, a: &Arbre, ajuste: usize) -> Result<Fraction, String> {
        use Operation as O;
        let trop = || format!("« {} » ne se calcule pas", a);
        let (o, p) = match a {
            Arbre::Nombre(n) => return Ok(Fraction(*n, Decimal::ONE)),
            Arbre::Fait(o, p) if !matches!(o, O::Avec | O::De | O::Ce | O::Nombre) => (*o, p),
            nom => return self.nom(nom, ajuste),
        };
        if let (O::Mesure, [n, _]) = (o, &p[..]) {
            return self.valeur(n, ajuste);
        }
        if let (O::Date, [j, m, an]) = (o, &p[..]) {
            let [Arbre::Nombre(j), Arbre::Nombre(m), Arbre::Nombre(an)] = [j, m, an] else { return Err(trop()) };
            return Ok(Fraction(*an * Decimal::new(10000, 0) + *m * Decimal::ONE_HUNDRED + *j, Decimal::ONE));
        }
        let [x, y] = &p[..] else { return Err(trop()) };
        let (Fraction(a1, b1), Fraction(a2, b2)) = (self.valeur(x, ajuste)?, self.valeur(y, ajuste)?);
        let fois = |a: Decimal, b: Decimal| a.checked_mul(b).ok_or_else(trop);
        Ok(match o {
            O::Fois => Fraction(fois(a1, a2)?, fois(b1, b2)?),
            O::Divise if !a2.is_zero() => Fraction(fois(a1, b2)?, fois(b1, a2)?),
            O::Plus => Fraction(fois(a1, b2)? + fois(a2, b1)?, fois(b1, b2)?),
            O::Moins => Fraction(fois(a1, b2)? - fois(a2, b1)?, fois(b1, b2)?),
            O::PlusPetit | O::PlusGrand => {
                let premier = self.avant(Fraction(a1, b1), Fraction(a2, b2), &trop)?;
                if premier == (o == O::PlusPetit) { Fraction(a1, b1) } else { Fraction(a2, b2) }
            }
            O::Arrondi if !a2.is_zero() => {
                let pas = a2 / b2;
                Fraction((a1 / fois(b1, pas)?).round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero) * pas, Decimal::ONE)
            }
            _ => return Err(trop()),
        })
    }

    fn tout(&self, a: &Arbre) -> Result<Fraction, String> {
        self.valeur(a, self.ajustements.len())
    }

    /// `a` est au plus `b`.
    fn avant(&self, a: Fraction, b: Fraction, trop: &dyn Fn() -> String) -> Result<bool, String> {
        let (g, d) = (a.0.checked_mul(b.1).ok_or_else(trop)?, b.0.checked_mul(a.1).ok_or_else(trop)?);
        Ok(if (a.1 * b.1).is_sign_negative() { g >= d } else { g <= d })
    }

    fn vrai(&self, a: &Arbre) -> Result<bool, String> {
        use Operation as O;
        let trop = || format!("« {} » ne se juge pas", a);
        let Arbre::Fait(o, p) = a else { return Err(trop()) };
        match (o, &p[..]) {
            (O::Et, [x, y]) => Ok(self.vrai(x)? && self.vrai(y)?),
            (O::Ou, [x, y]) => Ok(self.vrai(x)? || self.vrai(y)?),
            (O::Non, [x]) => Ok(!self.vrai(x)?),
            (O::Est | O::Pour, _) => self.connu.fait(&a.to_string()).ok_or_else(|| manque(a)),
            (O::Depuis | O::Jusque, [d]) => {
                let (le, d) = (Fraction(self.connu.valeur(LE_JOUR).ok_or_else(|| format!("il manque « {} »", LE_JOUR))?, Decimal::ONE), self.tout(d)?);
                if *o == O::Depuis { self.avant(d, le, &trop) } else { self.avant(le, d, &trop) }
            }
            (_, [x, y]) => {
                let (x, y) = (self.tout(x)?, self.tout(y)?);
                let (xy, yx) = (self.avant(x, y, &trop)?, self.avant(y, x, &trop)?);
                match o {
                    O::AuPlus => Ok(xy),
                    O::AuMoins => Ok(yx),
                    O::Depasse => Ok(!xy),
                    O::Inferieur => Ok(!yx),
                    O::Vaut => Ok(xy && yx),
                    _ => Err(trop()),
                }
            }
            _ => Err(trop()),
        }
    }

    fn regle(&self, a: &Arbre, out: &mut Vec<(String, Reponse)>) -> Result<(), String> {
        use Operation as O;
        let Arbre::Fait(o, p) = a else { return Err(format!("« {} » n'est pas une règle", a)) };
        match (o, &p[..]) {
            (O::Et, [x, y]) => self.regle(x, out).and_then(|()| self.regle(y, out)),
            (O::Si, [c, r]) => if self.vrai(c)? { self.regle(r, out) } else { Ok(()) },
            (O::Egal, [nom, v]) => {
                let Fraction(h, b) = self.tout(v)?;
                out.push((nom.to_string(), Reponse::Valeur(h / b)));
                Ok(())
            }
            (O::Affirme, [f]) => {
                let (f, vrai) = match f {
                    Arbre::Fait(O::Non, p) => (&p[0], false),
                    f => (f, true),
                };
                out.push((f.to_string(), Reponse::Fait(vrai)));
                Ok(())
            }
            (O::Ajuste, [nom, _]) => {
                let Fraction(h, b) = self.tout(nom)?;
                out.push((nom.to_string(), Reponse::Valeur(h / b)));
                Ok(())
            }
            _ => Err(format!("« {} » n'est pas une règle", a)),
        }
    }
}

/// Ce que les regles d'un texte donnent avec ce que la paie sait ; rien, quand aucune ne s'applique.
pub fn calcule(lues: &[Lecture], connu: &dyn Connu) -> Result<Vec<(String, Reponse)>, String> {
    let ajustements = lues
        .iter()
        .filter_map(|l| match &l.regle {
            Arbre::Fait(Operation::Ajuste, p) => Some((&p[0], &p[1])),
            _ => None,
        })
        .collect();
    let marche = Marche { connu, ajustements };
    let mut out = Vec::new();
    lues.iter().try_for_each(|l| marche.regle(&l.regle, &mut out))?;
    Ok(out)
}
