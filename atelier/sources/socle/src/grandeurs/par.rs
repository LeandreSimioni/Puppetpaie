//! « PAR », LE MOT DES TEXTES (« deux jours et demi ouvrables par mois », « 12,31 € par heure ») : il n'a qu'un sens, ecrit
//! ici une fois. `Par<A, B>` est de l'A pour chaque B ; il ne se multiplie que par du B, et rend de l'A. Un nombre de jours
//! ne prend donc pas la place d'un nombre de mois : le programme ne se fabrique pas.

use super::scelle::{self, Scelle};
use super::{de_decimal, decimal, ecrit, lu, lue_du, sans_mot, Cachets, Coefficient, Fractionnable, Grandeur, Heures, Jours, JoursOuvrables, Montant, MontantUnitaire, NombreDeMois, NonNul, Semaines, Services, Taux, Unites};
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
    /// Celui d'un prix a l'unite.
    const PLAFOND: Option<(i64, &'static str)> = <MontantUnitaire as Scelle>::PLAFOND;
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
    pub(super) fn de(a: A, b: NonNul<B>) -> Par<A, B> {
        Par { haut: decimal(a), bas: decimal(b.grandeur()), mots: PhantomData }
    }

    /// `a` pour un seul B, tel qu'un texte le dit.
    pub(crate) fn pour_un(a: A) -> Par<A, B> {
        Par { haut: decimal(a), bas: Decimal::ONE, mots: PhantomData }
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

    /// Ce qu'un seul B en fait, sans dire que c'est « par » B.
    #[deprecated(note = "perd son mot : disparait avec les lignes de paie en `Par`")]
    pub fn un(self) -> A {
        self.pour_un_seul()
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

impl Par<NombreDeMois, Jours> {
    /// UN MOIS PAR `jours` JOURS TRAVAILLES : ce que chacun en paie quand le mois est incomplet.
    #[deprecated(note = "un mois pour tant de jours : a lire dans le texte de sa regle")]
    pub fn d_un_mois_de(jours: NonNul<Jours>) -> Par<NombreDeMois, Jours> {
        Par::de(NombreDeMois(Decimal::ONE), jours)
    }

    /// UN MOIS PAR JOUR DU CALENDRIER, quand la regle d'un mois entame le choisit : quinze jours d'un mois de trente en font la
    /// moitie.
    pub fn du_mois_entame(mois: crate::mois::Mois, regle: crate::valeur_de_texte::Choisi<crate::valeur_de_texte::MoisEntame>) -> Par<NombreDeMois, Jours> {
        regle.fait(|c| match c {
            crate::valeur_de_texte::MoisEntame::AuProrata => Par::de(NombreDeMois(Decimal::ONE), Jours::d_un_mois(mois)),
        })
    }
}

impl MontantUnitaire {
    /// CE PRIX, PAR L'UNITE `B` que sa ligne compte.
    #[deprecated(note = "un prix qui ne dit pas de quoi : a lire par `Par` des sa case ou son texte")]
    pub fn par_chaque<B: Grandeur>(self) -> Par<Montant, B> {
        Par::pour_un(Montant(self.0))
    }
}

impl<B: Grandeur> Par<Montant, B> {
    /// Ce prix, sans dire de quoi.
    #[deprecated(note = "perd son mot : a garder en `Par`")]
    pub fn sans_son_unite(self) -> MontantUnitaire {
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
