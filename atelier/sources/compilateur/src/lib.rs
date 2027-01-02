//! LE COMPILATEUR DES TEXTES (`atelier/docs/COMPILATEUR.md`) : une phrase entre, une regle entiere en sort.
//!
//! Les mots sont dans `langue/mots.json`, chacun avec le type du logiciel qu'il nomme s'il en nomme un, et
//! les liens logiques dans `langue/liens.json`. Ici, le mecanisme et les operations
//! de base, et rien qui nomme un sujet de paie.
#![forbid(unsafe_code)]

pub mod arbre;
pub mod branche;
pub mod calcul;
pub mod francais_type;
pub mod langue;
pub mod lecture;
pub mod mots;
pub mod notions;
pub mod reecritures;
mod redite;
mod series;
pub mod tableau;

pub use arbre::{Arbre, Operation};
pub use branche::Branchee;
pub use langue::Langue;
pub use lecture::{Lecture, Refus};
