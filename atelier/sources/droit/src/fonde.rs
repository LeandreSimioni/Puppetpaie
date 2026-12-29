//! UNE VALEUR ET TOUT CE QUI L'A FAITE : elle ne se separe pas de ses textes, et chaque calcul qui la prend y ajoute les
//! siens. Au bout, une ligne de paie les a tous, du texte de sa regle a la definition de chacun de ses mots (`mots`), et le
//! « i » les montre sans rien y chercher.

use crate::avis::Selon;

/// UNE VALEUR FONDEE. Seul ce module de regles (`droit`) en fait une, d'une regle livree avec son texte : ce qui la calcule
/// ailleurs ne peut ni l'inventer, ni en perdre un texte.
#[derive(Debug, Clone, PartialEq)]
pub struct Fonde<T> {
    valeur: T,
    selon: Selon,
}

impl<T> Fonde<T> {
    /// La valeur `valeur`, que dit `texte`.
    pub(crate) fn de(valeur: T, texte: impl Into<Selon>) -> Fonde<T> {
        Fonde { valeur, selon: texte.into() }
    }

    pub fn valeur(&self) -> &T {
        &self.valeur
    }

    /// Tous les textes qui l'ont faite.
    pub fn selon(&self) -> &Selon {
        &self.selon
    }

    /// La meme, et ce que `autres` y ajoute ; un passage deja la ne s'y repete pas.
    pub(crate) fn et(self, autres: impl Into<Selon>) -> Fonde<T> {
        Fonde { valeur: self.valeur, selon: self.selon.joint(autres) }
    }

    /// Ce qu'on en calcule, qui garde ses textes.
    pub(crate) fn puis<U>(self, calcul: impl FnOnce(T) -> U) -> Fonde<U> {
        Fonde { valeur: calcul(self.valeur), selon: self.selon }
    }
}
