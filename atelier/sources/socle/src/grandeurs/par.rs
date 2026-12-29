//! « PAR », LE MOT DES TEXTES (« deux jours et demi ouvrables par mois », « 12,31 € par heure ») : il n'a qu'un sens, ecrit
//! ici une fois. `Par<A, B>` est de l'A pour chaque B ; il ne se multiplie que par du B, et rend de l'A. Un nombre de jours
//! ne prend donc pas la place d'un nombre de mois : le programme ne se fabrique pas.

use super::{de_decimal, decimal, Grandeur, Jours, Montant, NombreDeMois, NonNul};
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

impl Par<NombreDeMois, Jours> {
    /// UN MOIS PAR JOUR DU CALENDRIER : quinze jours d'un mois de trente en font la moitie. Aucun texte ne le dit d'un conge.
    #[deprecated(note = "aucun texte ne dit ce que vaut un mois entame : a decider")]
    pub fn du_mois_entame(mois: crate::mois::Mois) -> Par<NombreDeMois, Jours> {
        Par::de(NombreDeMois(Decimal::ONE), Jours::d_un_mois(mois))
    }
}

impl<B: Grandeur> Par<Montant, B> {
    /// Son prix d'un seul B, au centime (`Montant::au_centime`).
    pub fn au_centime(self) -> Par<Montant, B> {
        Par::pour_un(self.pour_un_seul().au_centime())
    }
}

/// A PAR B, FOIS DU B : DE L'A.
impl<A: Grandeur, B: Grandeur> std::ops::Mul<B> for Par<A, B> {
    type Output = A;
    fn mul(self, b: B) -> A {
        de_decimal(num::div(num::mul(self.haut, decimal(b)), self.bas))
    }
}

/// A PAR B, FOIS DU B PAR C : DE L'A PAR C.
impl<A: Grandeur, B: Grandeur, C: Grandeur> std::ops::Mul<Par<B, C>> for Par<A, B> {
    type Output = Par<A, C>;
    fn mul(self, o: Par<B, C>) -> Par<A, C> {
        Par { haut: num::mul(self.haut, o.haut), bas: num::mul(self.bas, o.bas), mots: PhantomData }
    }
}
