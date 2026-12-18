//! LES DONNEES PERSONNELLES : « toute information se rapportant à une personne physique identifiée ou identifiable »
//! (RGPD, art. 4, 1) ; le motif d'un arret maladie ou d'un accident du travail en est une « concernant la santé » (art. 9).
//! Chacune a son type, et chaque type porte la meme marque (`DonneePersonnelle`) : la personne la lit par sa seule methode
//! `dit` ; un incident ne dit que le nom de son type (« prénom », « adresse »), sans sa valeur (`forme::Citation::personnelle`,
//! `ecrite`). Le type n'a ni `Display`, ni `Deref`, ni conversion en `String` : le compilateur refuse de l'ecrire dans une
//! phrase comme du texte.

use serde::Serialize;

/// LA MARQUE D'UNE DONNEE PERSONNELLE (RGPD, art. 4 et 9) : son nom, ce qu'un incident dit a sa place, et sa valeur, que
/// l'ecran, le bulletin et les declarations lisent par `dit`. Un type la porte par `donnee_personnelle!`.
pub trait DonneePersonnelle {
    /// Ce qu'elle porte.
    type Valeur: ?Sized + crate::forme::Citable + Serialize;

    /// LE NOM DE SON TYPE, ce qu'un incident dit a sa place : « prénom », « adresse ».
    fn nom(&self) -> &'static str;

    /// Sa valeur, telle que la personne la lit.
    fn dit(&self) -> &Self::Valeur;
}

/// ELLE S'ECRIT (`serde`) : dans un fichier de la compagnie, sa valeur, telle quelle ; dans le detail d'un incident
/// (`masque::DetailMasque::de`), le nom de son type.
pub fn ecrite<T: DonneePersonnelle + ?Sized, S: serde::Serializer>(v: &T, s: S) -> Result<S::Ok, S::Error> {
    match crate::masque::en_masque() {
        true => s.serialize_newtype_struct(crate::masque::EN_CLAIR, v.nom()),
        false => v.dit().serialize(s),
    }
}

/// CE QUI A ETE TAPE POUR UNE DONNEE PERSONNELLE (`nom`) ET QUE SON TYPE REFUSE, cite dans son refus : la personne y lit
/// ce qu'elle a tape, un incident le nom du type.
pub struct Tapee<'a> {
    pub nom: &'static str,
    pub texte: &'a str,
}

impl DonneePersonnelle for Tapee<'_> {
    type Valeur = str;

    fn nom(&self) -> &'static str {
        self.nom
    }

    fn dit(&self) -> &str {
        self.texte
    }
}

impl crate::forme::Citable for Tapee<'_> {
    fn citation(&self) -> crate::forme::Citation {
        crate::forme::Citation::personnelle(self)
    }
}

/// LE TYPE `$t` (une structure a un champ, sa valeur `$valeur`) PORTE LA MARQUE D'UNE DONNEE PERSONNELLE, sous le nom
/// `$quoi` : sa seule lecture (`dit`), sa citation dans une phrase (`forme::Citation::personnelle`), son ecriture
/// (`personnel::ecrite`), et ce qu'un developpeur en voit (`Debug` : son nom).
#[macro_export]
macro_rules! donnee_personnelle {
    ($t:ty, $valeur:ty, $quoi:literal) => {
        impl $crate::personnel::DonneePersonnelle for $t {
            type Valeur = $valeur;

            fn nom(&self) -> &'static str {
                $quoi
            }

            fn dit(&self) -> &$valeur {
                &self.0
            }
        }

        impl $t {
            /// SA VALEUR, telle que la personne la lit : la seule facon de la lire (`personnel::DonneePersonnelle`).
            pub fn dit(&self) -> &$valeur {
                <Self as $crate::personnel::DonneePersonnelle>::dit(self)
            }
        }

        impl $crate::forme::Citable for $t {
            fn citation(&self) -> $crate::forme::Citation {
                $crate::forme::Citation::personnelle(self)
            }
        }

        impl ::serde::Serialize for $t {
            fn serialize<S: ::serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                $crate::personnel::ecrite(self, s)
            }
        }

        impl ::std::fmt::Debug for $t {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                write!(f, "«{}»", $quoi)
            }
        }
    };
}
