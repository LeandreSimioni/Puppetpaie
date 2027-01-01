//! LES NOTIONS DE LA PAIE : ce qu'un texte nomme et que la paie calcule. Chacune a son type, et la liste est fermee
//! (`Notion`) : c'est en elles que le compilateur des textes traduit un mot qui entre dans un calcul, et c'est d'elles
//! qu'une ligne montree tire son nom (`Notion::nom`).

use crate::conditions::Condition;
use crate::date::{Age, Anciennete};

use super::{
    ecrit, AssietteDeLaCsg, AssietteDuChomage, Brut, Cachets, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, Effectif, Fractionnable, Grandeur, HeuresComplementaires, HeuresDAbsence, HeuresRemunerees, HeuresSupplementaires, HeuresTravaillees, ImpotPreleve, IndemniteDeFinDeContrat, JoursOuvrables, Montant, NetApresImpot, NetAvantImpot, NetDeclareEnDsn, NetImposable, NetSocial, Par,
    PlafondDeLaSecuriteSociale, SalaireDeBase, SalaireRetabli, SalaireDeReferenceDeLaRupture, SalaireDeReferenceDuChomage, Smic,
};

/// Une grandeur qui est une notion de la paie.
pub trait DeLaPaie: EnCentimes {
    const NOTION: Notion;

    /// Les euros qu'elle vaut.
    fn en_montant(self) -> Montant;
}

/// Ce qu'un mot des textes peut nommer : une notion de la paie, une quantite, une duree, ou une condition. Une regle recoit et rend ces
/// types-la, et eux seuls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum TypeDUnMot {
    Notion(Notion),
    Quantite(Quantite),
    Duree(DureeDUnePersonne),
    Condition(Condition),
}

/// Une duree que les textes nomment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub enum DureeDUnePersonne {
    Age,
    Anciennete,
}

impl TypeDUnMot {
    /// Ceux qu'un texte nomme toujours ; une condition peut n'etre qu'une case.
    pub fn tous() -> impl Iterator<Item = TypeDUnMot> {
        Notion::TOUTES.iter().copied().map(TypeDUnMot::Notion).chain(Quantite::TOUTES.iter().copied().map(TypeDUnMot::Quantite))
            .chain([DureeDUnePersonne::Age, DureeDUnePersonne::Anciennete].map(TypeDUnMot::Duree))
    }
}

/// La valeur de ce qu'un mot nomme, telle qu'une regle la recoit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValeurDUnMot {
    Nombre(String),
    Mois(String),
    OuiNon(bool),
}

/// Ce qu'un mot des textes nomme.
pub trait Nommee {
    const TYPE: TypeDUnMot;

    fn valeur(&self) -> ValeurDUnMot;
}

impl Nommee for Anciennete {
    const TYPE: TypeDUnMot = TypeDUnMot::Duree(DureeDUnePersonne::Anciennete);

    fn valeur(&self) -> ValeurDUnMot {
        ValeurDUnMot::Mois(self.mois_ecrits())
    }
}

impl Nommee for Age {
    const TYPE: TypeDUnMot = TypeDUnMot::Duree(DureeDUnePersonne::Age);

    fn valeur(&self) -> ValeurDUnMot {
        ValeurDUnMot::Mois(self.mois_ecrits())
    }
}

macro_rules! quantites {
    ($($nom:ident),*) => {
        /// Les quantites qui ont leur nom dans les textes ; « heure », « jour », « mois » seuls sont des unites.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        pub enum Quantite {
            $($nom,)*
        }

        impl Quantite {
            pub const TOUTES: &'static [Quantite] = &[$(Quantite::$nom),*];
        }

        $(
        impl Nommee for $nom {
            const TYPE: TypeDUnMot = TypeDUnMot::Quantite(Quantite::$nom);

            fn valeur(&self) -> ValeurDUnMot {
                ValeurDUnMot::Nombre(ecrit::texte::dit(*self))
            }
        }
        )*
    };
}

quantites!(HeuresTravaillees, HeuresRemunerees, HeuresDAbsence, HeuresSupplementaires, HeuresComplementaires, JoursOuvrables, Cachets, Effectif);

/// Une somme en euros, notion de la paie ou non.
pub trait EnCentimes: Fractionnable {
    fn arrondie_au_centime(self) -> Self;
}

impl EnCentimes for Montant {
    fn arrondie_au_centime(self) -> Montant {
        self.au_centime()
    }
}

macro_rules! notions {
    ($($nom:ident = $cle:literal, $dit:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        pub enum Notion {
            $($nom,)*
        }

        impl Notion {
            pub const TOUTES: &'static [Notion] = &[$(Notion::$nom),*];

            /// Sa cle dans une reponse, et dans un fichier exporte.
            pub const fn cle(self) -> &'static str {
                match self {
                    $(Notion::$nom => $cle,)*
                }
            }

            /// Son nom a l'ecran et dans un tableau.
            pub const fn nom(self) -> &'static str {
                match self {
                    $(Notion::$nom => $dit,)*
                }
            }
        }

        $(
        impl EnCentimes for $nom {
            fn arrondie_au_centime(self) -> $nom {
                self.au_centime()
            }
        }

        impl Nommee for $nom {
            const TYPE: TypeDUnMot = TypeDUnMot::Notion(Notion::$nom);

            fn valeur(&self) -> ValeurDUnMot {
                ValeurDUnMot::Nombre(ecrit::texte::dit(*self))
            }
        }

        impl DeLaPaie for $nom {
            const NOTION: Notion = Notion::$nom;

            fn en_montant(self) -> Montant {
                self.montant()
            }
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

notions! {
    Brut = "brut", "Brut";
    NetImposable = "net_imposable", "Net imposable";
    NetSocial = "net_social", "Net social";
    NetAvantImpot = "net_a_payer", "Net à payer avant impôt";
    NetApresImpot = "net_paye", "Net à payer";
    NetDeclareEnDsn = "net_verse", "Net versé (DSN)";
    CotisationsDuSalarie = "cotisations_salariales", "Cotisations salariales";
    CotisationsDeLEmployeur = "cotisations_patronales", "Cotisations patronales";
    CoutEmployeur = "cout_employeur", "Coût employeur";
    ImpotPreleve = "pas", "Prélèvement à la source";
    IndemniteDeFinDeContrat = "indemnite_de_fin_de_contrat", "Indemnité de fin de contrat";
    AssietteDeLaCsg = "base_csg", "Base de la CSG";
    AssietteDuChomage = "assiette_du_chomage", "Assiette du chômage";
    SalaireDeBase = "salaire_de_base", "Salaire de base";
    SalaireRetabli = "salaire_retabli", "Salaire rétabli";
    Smic = "smic", "SMIC";
    PlafondDeLaSecuriteSociale = "plafond", "Plafond de la Sécurité sociale";
    SalaireDeReferenceDuChomage = "salaire_de_reference_du_chomage", "Salaire de référence du chômage";
    SalaireDeReferenceDeLaRupture = "salaire_de_reference_de_la_rupture", "Salaire de référence de la rupture";
}

impl Notion {
    /// Son nom la ou la place manque : sous une carte.
    pub const fn en_bref(self) -> &'static str {
        match self {
            Notion::NetAvantImpot => "Net",
            _ => self.nom(),
        }
    }
}

impl NetAvantImpot {
    pub fn apres(self, impot: ImpotPreleve) -> NetApresImpot {
        NetApresImpot::dit(self.montant() - impot.montant())
    }
}

impl<N: DeLaPaie, B: Grandeur> Par<N, B> {
    /// Ce prix, que le texte ou la case qui le porte dit etre celui de cette notion.
    pub fn dit(p: Par<Montant, B>) -> Par<N, B> {
        Par { haut: p.haut, bas: p.bas, mots: std::marker::PhantomData }
    }

    /// Les euros qu'elle vaut, pour une unite.
    pub fn montant(self) -> Par<Montant, B> {
        Par { haut: self.haut, bas: self.bas, mots: std::marker::PhantomData }
    }
}
