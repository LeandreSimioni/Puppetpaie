//! LES NOTIONS DE LA PAIE : ce qu'un texte nomme et que la paie calcule. Chacune a son type, et la liste est fermee
//! (`Notion`) : c'est en elles que le compilateur des textes traduit un mot qui entre dans un calcul.

use super::{Brut, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, Grandeur, Montant, NetAvantImpot, NetApresImpot, NetDeclareEnDsn, NetImposable, NetSocial};

/// Une grandeur qui est une notion de la paie.
pub trait DeLaPaie: Grandeur {
    const NOTION: Notion;
}

macro_rules! notions {
    ($($nom:ident),*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize)]
        pub enum Notion {
            $($nom,)*
        }

        impl Notion {
            pub const TOUTES: &'static [Notion] = &[$(Notion::$nom),*];
        }

        $(
        impl DeLaPaie for $nom {
            const NOTION: Notion = Notion::$nom;
        }

        impl $nom {
            /// Zero au centime, ses deux decimales ecrites.
            pub const ZERO: $nom = $nom(Montant::ZERO.0);

            /// Ce montant, que le calcul qui le fait ou la piece qui le porte dit etre celui-la.
            pub fn dit(m: Montant) -> $nom {
                $nom(m.0)
            }

            /// Les euros qu'il vaut.
            pub fn montant(self) -> Montant {
                Montant(self.0)
            }

            pub fn au_centime(self) -> $nom {
                $nom(self.montant().au_centime().0)
            }
        }
        )*
    };
}

notions!(Brut, NetImposable, NetSocial, NetAvantImpot, NetApresImpot, NetDeclareEnDsn, CotisationsDuSalarie, CotisationsDeLEmployeur, CoutEmployeur);

impl NetAvantImpot {
    pub fn apres(self, impot: Montant) -> NetApresImpot {
        NetApresImpot::dit(self.montant() - impot)
    }
}
