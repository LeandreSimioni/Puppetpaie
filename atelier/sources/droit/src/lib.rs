//! Le droit du moteur : les baremes dates et leurs trois etages (le socle livre, la convention, la compagnie), les
//! natures de contrat, les catalogues de rubriques et d'emplois, les clauses des conventions, le plafond de la securite
//! sociale, les conges et la fin de contrat des permanents, la caisse des conges spectacles. Tout se lit a une date.
//! Le droit ne connait pas l'engagement : il recoit ce qu'il juge (une fiche, une nature, une date), il ne va pas le
//! chercher.
#![forbid(unsafe_code)]

#[macro_export]
macro_rules! cle_opaque {
    ($(#[$m:meta])* pub struct $nom:ident, $quoi:literal;) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize, serde::Serialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $nom(std::borrow::Cow<'static, str>);

        impl $nom {
            /// La cle ecrite `texte` ; vide ou entouree de blancs, elle se refuse.
            pub fn lire(texte: &str) -> socle::echec::R<$nom> {
                if texte.is_empty() || texte.trim() != texte {
                    return Err(socle::refus!("{} : {} n'en est pas une (vide, ou entourée de blancs).", $quoi, socle::fichiers::repr(texte)));
                }
                Ok($nom(std::borrow::Cow::Owned(texte.to_string())))
            }

            /// LA CLE QUE LE MOTEUR NOMME, ecrite en Rust : une constante, dont le compilateur refuse une cle vide.
            pub const fn du_moteur(cle: &'static str) -> $nom {
                assert!(!cle.is_empty(), $quoi);
                $nom(std::borrow::Cow::Borrowed(cle))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl socle::valeur_de_texte::Designation for $nom {}

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl TryFrom<String> for $nom {
            type Error = socle::echec::Echec;
            fn try_from(s: String) -> socle::echec::R<$nom> {
                $nom::lire(&s)
            }
        }

        impl From<$nom> for String {
            fn from(c: $nom) -> String {
                c.0.into_owned()
            }
        }
    };
}

/// Une donnee livree, ses phrases citees entieres (`build.rs`).
macro_rules! donnee {
    ($nom:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/donnees/", $nom))
    };
}
pub(crate) use donnee;

/// Chaque donnee livree : son nom sous `logiciel/donnees/`, et ce qu'elle porte.
pub fn donnees_livrees() -> &'static [(&'static str, &'static str)] {
    include!(concat!(env!("OUT_DIR"), "/donnees.rs"))
}

pub mod adhesions;
pub mod allocation;
pub mod alternance;
pub mod annee_de_chomage;
pub mod apprentissage;
pub mod arrets;
pub mod assiette;
pub mod avis;
pub mod bareme;
pub mod base_assujettie;
pub mod bordereau;
pub mod caisse_conges;
pub mod cases_des_fiches;
pub mod bulletins;
pub mod catalogue;
pub mod clauses;
pub mod mois_de_salaire;
pub mod code_cotisation;
pub mod conges;
pub mod cotisation_etablissement;
pub mod cumul;
pub mod cpf_cdd;
pub mod contexte;
pub mod conventions_visees;
pub use officiel::dila;
pub mod echeances;
pub mod effectif;
pub mod echeancier;
pub mod emplois;
pub mod essai;
pub mod feries;
pub mod fiche;
pub mod fonde;
pub mod semaine;
pub mod heures_en_plus;
pub mod kilometrique;
pub mod maintien;
pub mod majoration_chomage;
pub mod marqueurs;
pub mod maladie;
pub mod maternite;
pub mod messageries;
pub mod minima;
pub mod communes;
pub mod communes_de_naissance;
pub mod missions;
pub mod mobilite;
pub mod grammaire;
pub mod mots;
pub mod nationalite;
pub mod nature_declaration;
pub mod naf;
pub mod natures;
pub mod norme_dsn;
pub mod obligations;
pub mod ecarts_connus;
pub mod organismes;
pub mod plan_comptable;
pub mod page;
pub mod page_du_texte;
pub mod pas;
pub mod permanents;
pub mod periodes;
pub mod plafond;
pub mod preavis;
pub mod reduction;
pub mod regles;
pub mod regles_des_textes;
pub mod regles_typees;
pub mod forme_bareme;
pub mod source;
pub mod spst;
pub mod service_civique;
pub mod stage;
pub use officiel::texte_de_convention;
pub mod type_de_prime;
pub mod type_declaration;
pub mod contrat_d_apprentissage;
pub mod taux_connus;
pub mod trop_percu;
pub mod valeur_datee;
pub mod type_taux_pas;
pub mod urssaf;
pub mod autre_revenu_brut;
pub mod versement;
