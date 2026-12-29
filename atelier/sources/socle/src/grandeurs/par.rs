//! « PAR », LE MOT DES TEXTES (« deux jours et demi ouvrables par mois », « 12,31 € par heure ») : il n'a qu'un sens, ecrit
//! ici une fois. `Par<A, B>` est de l'A pour chaque B ; il ne se multiplie que par du B, et rend de l'A. Un nombre de jours
//! ne prend donc pas la place d'un nombre de mois : le programme ne se fabrique pas.

use super::scelle::{self, Scelle};
use super::{de_decimal, decimal, ecrit, lu, lue_du, sans_mot, Cachets, Coefficient, Fractionnable, Grandeur, Heures, HeuresParUnite, Jours, JoursOuvrables, Montant, MontantUnitaire, NombreDeMois, NonNul, Semaines, Services, Taux, Unites};
use crate::num::{self, Decimal};
use std::marker::PhantomData;

/// DE L'`A` PAR `B`. Il garde ce qu'on partage et ce sur quoi on le partage (`haut`, `bas`, jamais nul), et ne divise qu'a la
/// fin : rien ne se perd en route (2 600 € par 26 jours, fois 6 jours : 600 €).
pub struct Par<A, B> {
    haut: Decimal,
    bas: Decimal,
    mots: PhantomData<fn() -> (A, B)>,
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

/// C'EST UNE GRANDEUR : elle s'ecrit, se lit et s'arrondit comme l'A qu'un seul B en fait.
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
    /// Celui d'un prix a l'unite, quand c'en est un.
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
    /// `a` pour chacun de `b`.
    pub(crate) fn de(a: A, b: NonNul<B>) -> Par<A, B> {
        Par { haut: decimal(a), bas: decimal(b.grandeur()), mots: PhantomData }
    }

    /// `a` pour un seul B, tel qu'un texte le dit.
    pub(crate) fn pour_un(a: A) -> Par<A, B> {
        Par { haut: decimal(a), bas: Decimal::ONE, mots: PhantomData }
    }

    /// `n` de A pour `d` de B (`valeur_de_texte::FractionPar`).
    pub(crate) fn en_fraction(n: u32, d: u32) -> Par<A, B> {
        Par { haut: Decimal::from(n), bas: Decimal::from(d), mots: PhantomData }
    }

    /// Rien par B.
    pub fn zero() -> Par<A, B> {
        Par::pour_un(de_decimal(Decimal::ZERO))
    }

    /// `a`, dont ni une case ni un texte n'a dit que c'est par B.
    #[deprecated(note = "une valeur sans son « par » : a lire par `Par` des sa case ou son texte")]
    pub fn pose(a: A) -> Par<A, B> {
        Par::pour_un(a)
    }

    /// La part `c` de lui.
    pub fn fois_part(self, c: Coefficient) -> Par<A, B> {
        Par { haut: sans_mot(num::mul(self.haut, c.0)), bas: self.bas, mots: PhantomData }
    }

    /// Est-il nul ?
    pub fn est_nul(self) -> bool {
        self.haut.is_zero()
    }

    /// CE QU'IL EN FAIT PAR C, quand il en faut `o` de C pour chaque B (2 600 € par mois, 151,67 heures par mois : tant
    /// d'euros par heure) ; `None` : `o` est nul.
    pub fn sur<C: Grandeur>(self, o: Par<C, B>) -> Option<Par<A, C>> {
        (!o.haut.is_zero()).then(|| Par { haut: num::mul(self.haut, o.bas), bas: num::mul(self.bas, o.haut), mots: PhantomData })
    }

    /// COMBIEN DE B FONT `a` (les heures qu'un montant paie) ; `None` : il est nul.
    pub fn combien_font(self, a: A) -> Option<B> {
        (!self.haut.is_zero()).then(|| de_decimal(num::div(num::mul(decimal(a), self.bas), self.haut)))
    }

    /// CE QU'UN SEUL B EN FAIT, dans la limite de `a`.
    pub fn dans(self, a: A) -> Par<A, B> {
        self.min(Par::pour_un(a))
    }

    /// Le taux `t` de lui, exact.
    pub fn fois_taux(self, t: Taux) -> Par<A, B> {
        Par { haut: num::mul(self.haut, decimal(t)), bas: num::mul(self.bas, Decimal::ONE_HUNDRED), mots: PhantomData }
    }

    /// CE QU'ON EN GARDE, a la finesse que la regle choisit.
    pub fn garde(self, regle: crate::valeur_de_texte::Choisi<crate::valeur_de_texte::FinesseDUnPrix>) -> Par<A, B> {
        regle.fait(|f| match f {
            crate::valeur_de_texte::FinesseDUnPrix::QuatreDecimales => Par::pour_un(de_decimal(decimal(self).round_dp(4))),
        })
    }

    /// Ce qu'un seul B en fait.
    pub(crate) fn pour_un_seul(self) -> A {
        de_decimal(num::div(self.haut, self.bas))
    }

}

/// L'UNITE D'UNE RUBRIQUE : ce que sa quantite compte, la liste fermee que le moteur sait compter (`unite` de chaque
/// rubrique de `rubriques-base.json` ; sa note : « Ici le nombre se saisit »). Une unite hors de la liste se refuse a
/// la lecture de la rubrique.
///
/// Unité d'une rubrique : ce que la quantité d'une ligne compte : cachet, heure, jour, semaine, mois, service, forfait,
/// pourcentage (`rubriques-base.json`). Que portent la rubrique, ses cases `unite`, `plafond` et `aem`, une ligne du
/// brut (`LigneBrut`, sa forme écrite), une ligne de rémunération d'un mois, une grille des minima
/// (`droit::minima::Grille::unite`, ce que sa valeur paie).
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
    /// Son nom ecrit.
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
    /// LE PRIX QUE LA CASE D'UNE LIGNE DIT, dans l'unite de sa rubrique : elle seule dit de quoi il est le prix ; `None` : un
    /// pourcentage est la part d'une base.
    pub fn prix(self, case: MontantUnitaire) -> Option<ParUnite> {
        self.prix_d_une(Montant(case.0))
    }

    /// Le prix d'une unite payee `un`.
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

/// LE PRIX D'UNE UNITE D'UNE LIGNE DE PAIE, qui dit de laquelle (`Unite::prix`).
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

/// Deux prix ne se comparent que pour la meme unite ; sinon, ni l'un ni l'autre n'est le plus bas.
impl PartialOrd for ParUnite {
    fn partial_cmp(&self, autre: &ParUnite) -> Option<std::cmp::Ordering> {
        (self.unite() == autre.unite()).then(|| self.dans_sa_case().cmp(&autre.dans_sa_case()))
    }
}

/// Le meme prix, d'une unite de la meme sorte, dont `$f` fait un autre montant.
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
    /// De quoi il est le prix.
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

    /// Le taux `t` de lui, exact.
    pub fn fois_taux(self, t: Taux) -> ParUnite {
        meme_unite!(self, p => p.fois_taux(t))
    }

    pub fn au_centime(self) -> ParUnite {
        meme_unite!(self, p => p.au_centime())
    }

    /// CE QU'IL FAIT PAR HEURE, quand une de ses unites en compte `heures` (la semaine de 35 heures).
    pub fn pour_ses_heures(self, heures: NonNul<Heures>) -> Par<Montant, Heures> {
        Par::de(Montant(self.dans_sa_case().0), heures)
    }

    /// Tel que la case de sa ligne l'ecrit, pour l'ecrire ou le montrer.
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

    /// Sa forme la plus courte (`grandeurs::courte`).
    pub fn courte(self) -> ParUnite {
        meme_unite!(self, p => super::courte(p))
    }

    /// Ce prix, `n` fois.
    pub fn tant_de_fois(self, n: Coefficient) -> ParUnite {
        meme_unite!(self, p => Par::pour_un(p.tant_de_fois(decimal(n))))
    }

    /// A quatre decimales, la moitie au pair (`MontantUnitaire::a_quatre_decimales`).
    pub fn a_quatre_decimales(self) -> ParUnite {
        meme_unite!(self, p => Par::pour_un(Montant(MontantUnitaire(decimal(p)).a_quatre_decimales().0)))
    }

    /// Est-il nul ?
    pub fn est_nul(self) -> bool {
        self.dans_sa_case().est_nul()
    }

    /// Le prix d'une heure ; `None` : sa ligne ne se paie pas a l'heure.
    pub fn par_heure(self) -> Option<Par<Montant, Heures>> {
        match self {
            ParUnite::Heure(p) => Some(p),
            _ => None,
        }
    }

    /// Le prix d'un cachet ; `None` : sa ligne ne se paie pas au cachet.
    pub fn par_cachet(self) -> Option<Par<Montant, Cachets>> {
        match self {
            ParUnite::Cachet(p) => Some(p),
            _ => None,
        }
    }

    /// Le prix d'un mois ; `None` : sa ligne ne se paie pas au mois.
    pub fn par_mois(self) -> Option<Par<Montant, NombreDeMois>> {
        match self {
            ParUnite::Mois(p) => Some(p),
            _ => None,
        }
    }
}

/// LA QUANTITE `q` D'UNE LIGNE ET LE PRIX QUE SA CASE DIT : celui d'une unite de cette quantite.
pub fn au_prix_de_sa_case<B: Grandeur>(q: B, case: MontantUnitaire) -> (B, Par<Montant, B>) {
    (q, Par::pour_un(Montant(case.0)))
}

impl<A: Grandeur> Par<A, A> {
    /// CE QU'UNE PART EST DE SON TOUT, en pour cent (la retraite d'une paie sur son brut : son taux moyen).
    pub fn en_taux(self) -> Taux {
        self.en_coefficient().en_taux()
    }

    /// PAR COMBIEN MULTIPLIER LE TOUT pour avoir la part (« le coefficient », « le quotient »).
    pub fn en_coefficient(self) -> Coefficient {
        Coefficient(num::div(self.haut, self.bas))
    }
}

impl<B: Grandeur> Par<Heures, B> {
    /// Tel que la case d'une ligne payee par B l'ecrit : l'unite de sa rubrique dit de quoi ces heures sont le compte.
    pub fn dans_sa_case(self) -> HeuresParUnite {
        HeuresParUnite(decimal(self))
    }

    /// Les heures d'un seul B, au centieme (`Heures::au_centieme`).
    pub fn au_centieme(self) -> Par<Heures, B> {
        Par::pour_un(self.pour_un_seul().au_centieme())
    }

    /// Les heures d'un seul B, a deux decimales, la moitie au pair (`Heures::a_deux_decimales`).
    pub fn a_deux_decimales(self) -> Par<Heures, B> {
        Par::pour_un(self.pour_un_seul().a_deux_decimales())
    }

}

impl Par<Montant, Heures> {
    /// CE QUE VAUT UNE HEURE MAJOREE DE `majoration` : ce prix, et cette part de lui en plus.
    pub fn majoree<H: super::SorteDHeures>(self, majoration: Taux) -> Par<Montant, H> {
        let p = self.fois_taux(Taux::CENT_POUR_CENT + majoration);
        Par { haut: p.haut, bas: p.bas, mots: PhantomData }
    }
}

impl<H: super::SorteDHeures> Par<Montant, H> {
    /// Le prix d'une de ces heures, qui est une heure.
    pub fn d_une_heure(self) -> Par<Montant, Heures> {
        Par { haut: self.haut, bas: self.bas, mots: PhantomData }
    }
}

impl Par<Montant, JoursOuvrables> {
    /// Le prix d'un de ces jours, qui est un jour.
    pub(super) fn d_un_jour(self) -> Par<Montant, Jours> {
        Par { haut: self.haut, bas: self.bas, mots: PhantomData }
    }
}

impl Par<Semaines, Jours> {
    /// UNE SEMAINE, SEPT JOURS : ce qu'un jour en fait.
    pub fn d_une_semaine() -> Par<Semaines, Jours> {
        Par { haut: Decimal::ONE, bas: Decimal::from(crate::date::JOURS_D_UNE_SEMAINE), mots: PhantomData }
    }
}

/// LA MOYENNE de ce que `de` compte (« la moyenne mensuelle des trois derniers mois ») : leur somme, par combien ils sont ;
/// `None` : il n'y en a aucun.
pub fn moyenne<G: Fractionnable + std::ops::Add<Output = G>>(de: impl IntoIterator<Item = G>) -> Option<G> {
    let mut combien = crate::compte::Compte::AUCUN;
    let total = de.into_iter().inspect(|_| combien = combien.et(crate::compte::Compte::UN)).reduce(|a, b| a + b)?;
    Some(de_decimal(num::div(decimal(total), combien.en_decimal())))
}

impl<B: Grandeur> Par<Montant, B> {
    /// Ce prix, `n` fois (`valeur_de_texte::Fois`).
    pub(crate) fn tant_de_fois(self, n: Decimal) -> Montant {
        Montant(num::div(num::mul(self.haut, n), self.bas))
    }

    /// Tel que la case d'une ligne payee par B l'ecrit : l'unite de sa rubrique dit de quoi il est le prix.
    pub fn dans_sa_case(self) -> MontantUnitaire {
        MontantUnitaire(decimal(self))
    }

    /// Son prix d'un seul B, au centime (`Montant::au_centime`).
    pub fn au_centime(self) -> Par<Montant, B> {
        Par::pour_un(self.pour_un_seul().au_centime())
    }
}

/// De l'A par B et de l'A par B : de l'A par B.
impl<A: Grandeur + std::ops::Add<Output = A>, B: Grandeur> std::ops::Add for Par<A, B> {
    type Output = Par<A, B>;
    fn add(self, o: Par<A, B>) -> Par<A, B> {
        Par::pour_un(self.pour_un_seul() + o.pour_un_seul())
    }
}

/// De l'A par B, moins de l'A par B : de l'A par B.
impl<A: Grandeur + std::ops::Sub<Output = A>, B: Grandeur> std::ops::Sub for Par<A, B> {
    type Output = Par<A, B>;
    fn sub(self, o: Par<A, B>) -> Par<A, B> {
        Par::pour_un(self.pour_un_seul() - o.pour_un_seul())
    }
}

/// A PAR B, FOIS DU B : DE L'A.
impl<A: Grandeur, B: Grandeur> std::ops::Mul<B> for Par<A, B> {
    type Output = A;
    fn mul(self, b: B) -> A {
        de_decimal(num::div(num::mul(self.haut, decimal(b)), self.bas))
    }
}

/// DU B, FOIS DE L'A PAR B (« huit heures à 12,31 € par heure ») : de l'A.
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

/// A PAR B, FOIS DU B PAR C : DE L'A PAR C.
impl<A: Grandeur, B: Grandeur, C: Grandeur> std::ops::Mul<Par<B, C>> for Par<A, B> {
    type Output = Par<A, C>;
    fn mul(self, o: Par<B, C>) -> Par<A, C> {
        Par { haut: num::mul(self.haut, o.haut), bas: num::mul(self.bas, o.bas), mots: PhantomData }
    }
}
