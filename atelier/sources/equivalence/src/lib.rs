#![forbid(unsafe_code)]
//! LE FRANCAIS TYPE ET LE CODE RUST : la meme formule, ecrite de deux facons. Chacune se lit et s'ecrit ici, et rien ne se perd de l'une
//! a l'autre ; une ecriture qui n'est pas exactement celle d'ici se refuse, en la montrant.

mod formule;
mod francais;
mod mots;
mod regles;
mod suite;
mod rust;

pub use formule::{Comparaison, Condition, Formule, Pas, Resultat, Validite, Valeur};
pub use mots::{Mots, Sorte};
