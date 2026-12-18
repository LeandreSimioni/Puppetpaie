//! Le droit du moteur : les baremes dates et leurs trois etages (le socle livre, la convention, la compagnie), les
//! natures de contrat, les catalogues de rubriques et d'emplois, les clauses des conventions, le plafond de la securite
//! sociale, les conges et la fin de contrat des permanents, la caisse des conges spectacles. Tout se lit a une date.
//! Le droit ne connait pas l'engagement : il recoit ce qu'il juge (une fiche, une nature, une date), il ne va pas le
//! chercher.
#![forbid(unsafe_code)]

/// UNE CLE DU LOGICIEL, OPAQUE : un texte non vide, sans blancs de bord, gardé tel que lu ; il s'ecrit et se trie comme
/// lui. INFERENCE pour chacune (aucun texte n'en fixe la forme : ce sont
/// des cles des fichiers livres) ; aucune liste dans le code. Une cle que le moteur nomme est une constante
/// (`du_moteur`, dont le compilateur refuse une cle vide) ; une cle d'un fichier se lit (`lire`, `try_from`). `$quoi`
/// nomme la notion dans le refus.
#[macro_export]
macro_rules! cle_opaque {
    ($(#[$m:meta])* pub struct $nom:ident, $quoi:literal;) => {
        $(#[$m])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize)]
        #[serde(try_from = "String")]
        pub struct $nom(std::borrow::Cow<'static, str>);

        /// Une cle s'ecrit en son texte, en clair : le masque de l'editeur la prend telle quelle (`socle::masque::EN_CLAIR`).
        impl serde::Serialize for $nom {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                socle::masque::en_clair(self.0.as_ref(), s)
            }
        }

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

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }

        /// Une cle d'une donnee livree ou d'un code : elle ne designe personne, en clair.
        impl socle::forme::Citable for $nom {
            fn citation(&self) -> socle::forme::Citation {
                socle::forme::Citation::en_clair(&self.0)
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

pub mod adhesions;
pub mod allocation;
pub mod annee_de_chomage;
pub mod apprentissage;
pub mod arrets;
pub mod assiette;
pub mod bareme;
pub mod base_assujettie;
pub mod bordereau;
pub mod caisse_conges;
pub mod catalogue;
pub mod clauses;
pub mod code_cotisation;
pub mod conges;
pub mod cotisation_etablissement;
pub mod cumul;
pub mod cpf_cdd;
pub mod contexte;
pub mod conventions_visees;
pub mod dila;
pub mod echeances;
pub mod effectif;
pub mod emplois;
pub mod essai;
pub mod feries;
pub mod fiche;
pub mod heures_en_plus;
pub mod kilometrique;
pub mod maintien;
pub mod majoration_chomage;
pub mod marqueurs;
pub mod maternite;
pub mod minima;
pub mod missions;
pub mod nationalite;
pub mod nature_declaration;
pub mod natures;
pub mod organismes;
pub mod pas;
pub mod permanents;
pub mod periodes;
pub mod plafond;
pub mod preavis;
pub mod reduction;
pub mod forme_bareme;
pub mod source;
pub mod texte_de_convention;
pub mod type_de_prime;
pub mod type_declaration;
pub mod type_taux_pas;
pub mod autre_revenu_brut;
pub mod versement;

/// CE QUE CES TYPES DISENT D'EUX DANS UNE PHRASE (`socle::forme::Citable`) : un code, une convention, un organisme, un
/// texte de loi, un spectacle, une monnaie ne designent personne et se citent en clair ; un salarie, par sa cle (son
/// nom), se masque.
mod citables {
    use socle::forme::{Citable, Citation};

    macro_rules! en_clair {
        ($($t:ty),* $(,)?) => {
            $(impl Citable for $t {
                fn citation(&self) -> Citation {
                    Citation::en_clair(self)
                }
            })*
        };
    }

    en_clair!(
        crate::emplois::CodeEmploi,
        crate::organismes::IdentifiantDOrganisme,
        crate::contexte::IdSpectacle,
        crate::dila::IdDila,
        crate::missions::CodeMonnaie,
        crate::code_cotisation::CleDeTotalisation,
        crate::catalogue::CodeDeRubrique,
        crate::catalogue::Unite,
        crate::organismes::CleDOrganisme,
        crate::forme_bareme::IdDeCotisation,
        crate::organismes::CodeCtp,
        crate::organismes::FormatDeCtp,
        crate::organismes::AdhesionDeLaCotisation,
        crate::organismes::ReferenceDeContrat,
        crate::assiette::Assiette,
        crate::natures::NumeroDOrdre,
        crate::fiche::NomDeFiche,
        crate::fiche::CaseDeFiche,
        crate::natures::NatureDeContrat,
        crate::fiche::IdentifiantSpst,
    );

    impl Citable for crate::contexte::IdSalarie {
        fn citation(&self) -> Citation {
            Citation::masquee(self)
        }
    }
}
