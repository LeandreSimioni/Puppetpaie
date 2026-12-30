use crate::avis::Selon;

#[derive(Debug, Clone, PartialEq)]
pub struct Fonde<T> {
    valeur: T,
    selon: Selon,
}

impl<T> Fonde<T> {
    pub(crate) fn de(valeur: T, texte: impl Into<Selon>) -> Fonde<T> {
        Fonde { valeur, selon: texte.into() }
    }

    pub fn valeur(&self) -> &T {
        &self.valeur
    }

    pub fn selon(&self) -> &Selon {
        &self.selon
    }

    pub(crate) fn et(self, autres: impl Into<Selon>) -> Fonde<T> {
        Fonde { valeur: self.valeur, selon: self.selon.joint(autres) }
    }

    pub(crate) fn puis<U>(self, calcul: impl FnOnce(T) -> U) -> Fonde<U> {
        Fonde { valeur: calcul(self.valeur), selon: self.selon }
    }
}
