use super::scelle::{self, Scelle};
use super::{de_decimal, decimal, ecrit, lu, lue_du, Cachets, Coefficient, Fractionnable, Grandeur, Heures, HeuresParUnite, Jours, JoursOuvrables, Montant, MontantUnitaire, NombreDeMois, NonNul, Semaines, Services, Taux, Unites};
use crate::num::{self, Decimal};
use std::marker::PhantomData;

pub struct Par<A, B> {
    pub(super) haut: Decimal,
    pub(super) bas: Decimal,
    pub(super) mots: PhantomData<fn() -> (A, B)>,
}

impl<A, B> Clone for Par<A, B> {
    fn clone(&self) -> Par<A, B> {
        *self
    }
}

impl<A, B> Copy for Par<A, B> {}

impl<A, B> PartialEq for Par<A, B> {
    fn eq(&self, o: &Par<A, B>) -> bool {
        num::div(self.haut, self.bas) == num::div(o.haut, o.bas)
    }
}

impl<A, B> Eq for Par<A, B> {}

impl<A, B> PartialOrd for Par<A, B> {
    fn partial_cmp(&self, o: &Par<A, B>) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl<A, B> Ord for Par<A, B> {
    fn cmp(&self, o: &Par<A, B>) -> std::cmp::Ordering {
        num::div(self.haut, self.bas).cmp(&num::div(o.haut, o.bas))
    }
}

impl<A: Grandeur, B: Grandeur> Scelle for Par<A, B> {
    fn en_decimal(self, _: scelle::Jeton) -> Decimal {
        num::div(self.haut, self.bas)
    }
    fn du(d: Decimal, _: scelle::Jeton) -> Par<A, B> {
        Par { haut: d, bas: Decimal::ONE, mots: PhantomData }
    }
    const SIGNES: &'static [&'static str] = A::SIGNES;
    const ATTENDU: &'static str = A::ATTENDU;
    const ENTIERE: bool = false;
    const PLAFOND: Option<(i64, &'static str)> = match A::PLAFOND {
        Some(_) => <MontantUnitaire as Scelle>::PLAFOND,
        None => None,
    };
}

impl<A: Grandeur, B: Grandeur> Grandeur for Par<A, B> {}
impl<A: Grandeur, B: Grandeur> Fractionnable for Par<A, B> {}

impl<A: Grandeur, B: Grandeur> crate::ecriture::EcritureDeCase for Par<A, B> {
    fn ecrire_la_case<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ecrit::nombre_json::serialize(self, s)
    }
}

impl<'de, A: Grandeur, B: Grandeur> serde::Deserialize<'de> for Par<A, B> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Par<A, B>, D::Error> {
        crate::forme::decimal_en_nombre(d, lu::tapee_en_decimal::<Par<A, B>>).and_then(|x| lue_du(x).map_err(serde::de::Error::custom))
    }
}

impl<A: Grandeur, B: Grandeur> std::fmt::Debug for Par<A, B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Par({} / {})", self.haut, self.bas)
    }
}

impl<A: Grandeur, B: Grandeur> Par<A, B> {
    pub(crate) fn de(a: A, b: NonNul<B>) -> Par<A, B> {
        Par { haut: decimal(a), bas: decimal(b.grandeur()), mots: PhantomData }
    }

    pub fn pour_un(a: A) -> Par<A, B> {
        Par { haut: decimal(a), bas: Decimal::ONE, mots: PhantomData }
    }

    pub(crate) fn en_fraction(n: u32, d: u32) -> Par<A, B> {
        Par { haut: Decimal::from(n), bas: Decimal::from(d), mots: PhantomData }
    }

    pub fn zero() -> Par<A, B> {
        Par::pour_un(de_decimal(Decimal::ZERO))
    }

    pub fn fois_part(self, c: Coefficient) -> Par<A, B> {
        Par { haut: num::mul(self.haut, c.0), bas: self.bas, mots: PhantomData }
    }

    pub fn est_nul(self) -> bool {
        self.haut.is_zero()
    }

    pub fn sur<C: Grandeur>(self, o: Par<C, B>) -> Option<Par<A, C>> {
        (!o.haut.is_zero()).then(|| Par { haut: num::mul(self.haut, o.bas), bas: num::mul(self.bas, o.haut), mots: PhantomData })
    }

    pub fn combien_font(self, a: A) -> Option<B> {
        (!self.haut.is_zero()).then(|| de_decimal(num::div(num::mul(decimal(a), self.bas), self.haut)))
    }

    pub fn dans(self, a: A) -> Par<A, B> {
        self.min(Par::pour_un(a))
    }

    pub fn fois_taux(self, t: Taux) -> Par<A, B> {
        Par { haut: num::mul(self.haut, decimal(t)), bas: num::mul(self.bas, Decimal::ONE_HUNDRED), mots: PhantomData }
    }

    pub(crate) fn pour_un_seul(self) -> A {
        de_decimal(num::div(self.haut, self.bas))
    }

}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unite {
    Cachet,
    Heure,
    Jour,
    Semaine,
    Mois,
    Service,
    Forfait,
    Pourcentage,
}

impl Unite {
    pub fn cle(self) -> &'static str {
        match self {
            Unite::Cachet => "cachet",
            Unite::Heure => "heure",
            Unite::Jour => "jour",
            Unite::Semaine => "semaine",
            Unite::Mois => "mois",
            Unite::Service => "service",
            Unite::Forfait => "forfait",
            Unite::Pourcentage => "pourcentage",
        }
    }
}

impl std::fmt::Display for Unite {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.cle())
    }
}

impl crate::valeur_de_texte::Designation for Unite {}

impl Unite {
    pub fn prix(self, case: MontantUnitaire) -> Option<ParUnite> {
        self.prix_d_une(Montant(case.0))
    }

    pub fn prix_d_une(self, un: Montant) -> Option<ParUnite> {
        Some(match self {
            Unite::Heure => ParUnite::Heure(Par::pour_un(un)),
            Unite::Cachet => ParUnite::Cachet(Par::pour_un(un)),
            Unite::Jour => ParUnite::Jour(Par::pour_un(un)),
            Unite::Semaine => ParUnite::Semaine(Par::pour_un(un)),
            Unite::Mois => ParUnite::Mois(Par::pour_un(un)),
            Unite::Service => ParUnite::Service(Par::pour_un(un)),
            Unite::Forfait => ParUnite::Forfait(Par::pour_un(un)),
            Unite::Pourcentage => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParUnite {
    Heure(Par<Montant, Heures>),
    Cachet(Par<Montant, Cachets>),
    Jour(Par<Montant, Jours>),
    Semaine(Par<Montant, Semaines>),
    Mois(Par<Montant, NombreDeMois>),
    Service(Par<Montant, Services>),
    Forfait(Par<Montant, Unites>),
}

impl PartialOrd for ParUnite {
    fn partial_cmp(&self, autre: &ParUnite) -> Option<std::cmp::Ordering> {
        (self.unite() == autre.unite()).then(|| self.dans_sa_case().cmp(&autre.dans_sa_case()))
    }
}

macro_rules! meme_unite {
    ($prix:expr, $p:ident => $f:expr) => {
        match $prix {
            ParUnite::Heure($p) => ParUnite::Heure($f),
            ParUnite::Cachet($p) => ParUnite::Cachet($f),
            ParUnite::Jour($p) => ParUnite::Jour($f),
            ParUnite::Semaine($p) => ParUnite::Semaine($f),
            ParUnite::Mois($p) => ParUnite::Mois($f),
            ParUnite::Service($p) => ParUnite::Service($f),
            ParUnite::Forfait($p) => ParUnite::Forfait($f),
        }
    };
}

impl ParUnite {
    pub fn unite(self) -> Unite {
        match self {
            ParUnite::Heure(_) => Unite::Heure,
            ParUnite::Cachet(_) => Unite::Cachet,
            ParUnite::Jour(_) => Unite::Jour,
            ParUnite::Semaine(_) => Unite::Semaine,
            ParUnite::Mois(_) => Unite::Mois,
            ParUnite::Service(_) => Unite::Service,
            ParUnite::Forfait(_) => Unite::Forfait,
        }
    }

    pub fn fois_taux(self, t: Taux) -> ParUnite {
        meme_unite!(self, p => p.fois_taux(t))
    }

    pub fn au_centime(self) -> ParUnite {
        meme_unite!(self, p => p.au_centime())
    }

    pub fn pour_ses_heures(self, heures: NonNul<Heures>) -> Par<Montant, Heures> {
        Par::de(Montant(self.dans_sa_case().0), heures)
    }

    pub fn dans_sa_case(self) -> MontantUnitaire {
        MontantUnitaire(match self {
            ParUnite::Heure(p) => decimal(p),
            ParUnite::Cachet(p) => decimal(p),
            ParUnite::Jour(p) => decimal(p),
            ParUnite::Semaine(p) => decimal(p),
            ParUnite::Mois(p) => decimal(p),
            ParUnite::Service(p) => decimal(p),
            ParUnite::Forfait(p) => decimal(p),
        })
    }

    pub fn courte(self) -> ParUnite {
        meme_unite!(self, p => super::courte(p))
    }

    pub fn tant_de_fois(self, n: Coefficient) -> ParUnite {
        meme_unite!(self, p => Par::pour_un(p.tant_de_fois(decimal(n))))
    }

    pub fn a_quatre_decimales(self) -> ParUnite {
        meme_unite!(self, p => Par::pour_un(Montant(MontantUnitaire(decimal(p)).a_quatre_decimales().0)))
    }

    pub fn est_nul(self) -> bool {
        self.dans_sa_case().est_nul()
    }

    pub fn par_heure(self) -> Option<Par<Montant, Heures>> {
        match self {
            ParUnite::Heure(p) => Some(p),
            _ => None,
        }
    }

    pub fn par_cachet(self) -> Option<Par<Montant, Cachets>> {
        match self {
            ParUnite::Cachet(p) => Some(p),
            _ => None,
        }
    }

    pub fn par_mois(self) -> Option<Par<Montant, NombreDeMois>> {
        match self {
            ParUnite::Mois(p) => Some(p),
            _ => None,
        }
    }
}

pub fn au_prix_de_sa_case<B: Grandeur>(q: B, case: MontantUnitaire) -> (B, Par<Montant, B>) {
    (q, Par::pour_un(Montant(case.0)))
}

pub fn aux_heures_de_sa_case<B: Grandeur>(q: B, case: HeuresParUnite) -> Heures {
    Par::<Heures, B>::pour_un(Heures(case.0)) * q
}

impl<A: Grandeur> Par<A, A> {
    pub fn en_taux(self) -> Taux {
        self.en_coefficient().en_taux()
    }

    pub fn en_coefficient(self) -> Coefficient {
        Coefficient(num::div(self.haut, self.bas))
    }
}

impl<B: Grandeur> Par<Heures, B> {
    pub fn dans_sa_case(self) -> HeuresParUnite {
        HeuresParUnite(decimal(self))
    }

    pub fn au_centieme(self) -> Par<Heures, B> {
        Par::pour_un(self.pour_un_seul().au_centieme())
    }

    pub fn a_deux_decimales(self) -> Par<Heures, B> {
        Par::pour_un(self.pour_un_seul().a_deux_decimales())
    }

}

impl Par<Montant, Heures> {
    pub fn majoree<H: super::SorteDHeures>(self, majoration: Taux) -> Par<Montant, H> {
        let p = self.fois_taux(Taux::CENT_POUR_CENT + majoration);
        Par { haut: p.haut, bas: p.bas, mots: PhantomData }
    }
}

impl<H: super::SorteDHeures> Par<Montant, H> {
    pub fn d_une_heure(self) -> Par<Montant, Heures> {
        Par { haut: self.haut, bas: self.bas, mots: PhantomData }
    }
}

impl Par<Montant, JoursOuvrables> {
    pub(super) fn d_un_jour(self) -> Par<Montant, Jours> {
        Par { haut: self.haut, bas: self.bas, mots: PhantomData }
    }
}

impl Par<Semaines, Jours> {
    pub fn d_une_semaine() -> Par<Semaines, Jours> {
        Par { haut: Decimal::ONE, bas: Decimal::from(crate::date::JOURS_D_UNE_SEMAINE), mots: PhantomData }
    }
}

pub fn moyenne<G: Fractionnable + std::ops::Add<Output = G>>(de: impl IntoIterator<Item = G>) -> Option<G> {
    let mut combien = crate::compte::Compte::AUCUN;
    let total = de.into_iter().inspect(|_| combien = combien.et(crate::compte::Compte::UN)).reduce(|a, b| a + b)?;
    Some(de_decimal(num::div(decimal(total), combien.en_decimal())))
}

impl<A: super::EnCentimes, B: Grandeur> Par<A, B> {
    pub(crate) fn tant_de_fois(self, n: Decimal) -> A {
        de_decimal(num::div(num::mul(self.haut, n), self.bas))
    }

    pub fn au_centime(self) -> Par<A, B> {
        Par::pour_un(self.pour_un_seul().arrondie_au_centime())
    }
}

impl<B: Grandeur> Par<Montant, B> {
    pub fn dans_sa_case(self) -> MontantUnitaire {
        MontantUnitaire(decimal(self))
    }
}

impl<A: Grandeur + std::ops::Add<Output = A>, B: Grandeur> std::ops::Add for Par<A, B> {
    type Output = Par<A, B>;
    fn add(self, o: Par<A, B>) -> Par<A, B> {
        Par::pour_un(self.pour_un_seul() + o.pour_un_seul())
    }
}

impl<A: Grandeur + std::ops::Sub<Output = A>, B: Grandeur> std::ops::Sub for Par<A, B> {
    type Output = Par<A, B>;
    fn sub(self, o: Par<A, B>) -> Par<A, B> {
        Par::pour_un(self.pour_un_seul() - o.pour_un_seul())
    }
}

impl<A: Grandeur, B: Grandeur> std::ops::Mul<B> for Par<A, B> {
    type Output = A;
    fn mul(self, b: B) -> A {
        de_decimal(num::div(num::mul(self.haut, decimal(b)), self.bas))
    }
}

macro_rules! fois_par {
    ($($b:ident),*) => {$(
        impl<A: Grandeur> std::ops::Mul<Par<A, $b>> for $b {
            type Output = A;
            fn mul(self, p: Par<A, $b>) -> A {
                p * self
            }
        }
    )*};
}

fois_par!(Heures, Cachets, Jours, JoursOuvrables, Services, Semaines, NombreDeMois, Unites);

impl<A: Grandeur, B: Grandeur, C: Grandeur> std::ops::Mul<Par<B, C>> for Par<A, B> {
    type Output = Par<A, C>;
    fn mul(self, o: Par<B, C>) -> Par<A, C> {
        Par { haut: num::mul(self.haut, o.haut), bas: num::mul(self.bas, o.bas), mots: PhantomData }
    }
}
