//! LES CONDITIONS DE LA PAIE : ce qu'une regle demande avant de valoir, quand aucune liste ne le dit deja (le statut, la nature du
//! contrat, le motif de sa rupture sont des listes). Chacune a son type : deux conditions ne s'echangent pas.

macro_rules! conditions {
    ($($(#[$dit:meta])* $nom:ident;)*) => {
        $(
        $(#[$dit])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $nom(bool);

        impl $nom {
            /// Cette condition, la ou se lit le fait qui la dit.
            pub const fn si(oui: bool) -> $nom {
                $nom(oui)
            }

            pub const fn vraie(self) -> bool {
                self.0
            }
        }
        )*
    };
}

conditions! {
    Cadre;
    DureeIndeterminee;
    /// Le contrat est un contrat d'apprentissage.
    EnApprentissage;
    /// Le contrat est court, au sens du prelevement a la source.
    ContratCourt;
    /// La caisse des Conges Spectacles paie les conges du salarie.
    CaisseDesConges;
    /// Le salarie releve du regime local.
    AlsaceMoselle;
    /// Le licenciement a un motif economique.
    MotifEconomique;
    /// Des droits aux allocations de chomage sont deja ouverts.
    DroitOuvert;
}
