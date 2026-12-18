//! Le socle du moteur : ce que toute partie du dessus lit sans rien savoir de la paie. Les dates et l'heure de Paris, le
//! temps (celui de la machine, ou le temps simule de l'atelier), les nombres et leur arrondi, le texte, les fichiers lus
//! et ecrits, l'echec et sa memoire, le garde-fou reseau. Aucun droit, aucun metier.

pub mod base64;
pub mod compteurs;
pub mod csv;
pub(crate) mod d28;
pub mod date;
pub mod echec;
pub mod ecran;
pub mod ecriture;
pub mod feries;
pub mod fichiers;
pub mod forme;
pub(crate) mod fraction;
pub mod garde_reseau;
pub mod grandeurs;
pub mod html;
pub mod iban;
pub mod json_ascii;
pub mod lecture_xlsx;
pub mod ligne;
pub mod liste;
pub mod marche;
pub mod masque;
pub mod memoire;
pub mod mode;
pub mod mois;
pub mod nfkc;
pub(crate) mod num;
pub mod paris;
pub mod pays;
pub mod personnel;
pub mod piece;
pub mod processus;
pub mod secret;
pub mod nfkd_ascii;
pub mod systeme;
pub mod tables_nfkc;
pub mod temps;
pub mod texte;
pub mod verrou;

/// UNE PHRASE DITE AUX GENS QUI SE COMPOSE (`format!`) : `texte::Phrase`.
#[macro_export]
macro_rules! phrase {
    ($($arg:tt)*) => {
        $crate::texte::Phrase::de_format(format_args!($($arg)*))
    };
}

/// UNE PHRASE DE REFUS QUI SE COMPOSE ET SAIT CE QU'ELLE CITE (`forme::PhraseQuiCite::du_gabarit`) : les mots de son
/// gabarit litteral, et chaque valeur a sa place `{}`, que son type dit en clair ou masquee (`forme::Citable`). Le gabarit
/// n'a que des places `{}`, autant que de valeurs : le compilateur le tient (`forme::gabarit_juste`). La seule facon de
/// composer la phrase d'un echec.
#[macro_export]
macro_rules! cite {
    ($gabarit:literal $(,)?) => {{
        const _: () = assert!($crate::forme::gabarit_juste($gabarit, 0), "un gabarit de cite! n'a que des places {{}}, une par valeur");
        $crate::forme::PhraseQuiCite::du_gabarit($gabarit, ::std::vec::Vec::new())
    }};
    ($gabarit:literal, $($nom:ident = $arg:expr),+ $(,)?) => {{
        const _: () = assert!($crate::forme::gabarit_nomme_juste($gabarit, &[$(stringify!($nom)),+]), "un gabarit de cite! nomme n'a que des places {{nom}} de ses valeurs");
        $crate::forme::PhraseQuiCite::du_gabarit_nomme($gabarit, ::std::vec![$((stringify!($nom), $crate::forme::Citable::citation(&$arg))),+])
    }};
    ($gabarit:literal, $($arg:expr),+ $(,)?) => {{
        const _: () = assert!($crate::forme::gabarit_juste($gabarit, [$(stringify!($arg)),+].len()), "un gabarit de cite! n'a que des places {{}}, une par valeur");
        $crate::forme::PhraseQuiCite::du_gabarit($gabarit, ::std::vec![$($crate::forme::Citable::citation(&$arg)),+])
    }};
}

/// UN REFUS ORDINAIRE DONT LA PHRASE SE COMPOSE (`cite!`) : `echec::refus`, son endroit note la ou il s'ecrit.
#[macro_export]
macro_rules! refus {
    ($($arg:tt)*) => {
        $crate::echec::refus($crate::cite!($($arg)*))
    };
}

/// Ecrit une ligne sur la sortie standard (`au_terminal`).
#[macro_export]
macro_rules! dire {
    () => {
        $crate::au_terminal(format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::au_terminal(format_args!("{}\n", format_args!($($arg)*)))
    };
}

/// Ecrit sans saut de ligne, comme `dire!`.
#[macro_export]
macro_rules! dire_sans_ligne {
    ($($arg:tt)*) => {
        $crate::au_terminal(format_args!($($arg)*))
    };
}

/// UNE LISTE FERMEE DE NOMS QUE LE MOTEUR DONNE, declaree une fois : chaque variante et son nom, le seul endroit ou il
/// s'ecrit. Elle se lit et s'ecrit par son nom ; un nom qu'elle n'a pas se refuse a la lecture, en nommant ceux qu'elle
/// a. Dans l'ordre de ses noms : un objet indexe par elle s'ecrit comme quand son nom etait un texte. Une liste qu'un
/// texte depose dit est `droit::codes_fermes!`.
///
/// AVEC SES LIBELLES (`Cadre = "cadre" : "Cadre",`) : ce que l'ecran montre de chacune ; elle est alors une liste qu'une
/// charge peut lire (`liste::ListeFermee`), et la fiche de la route en tire son champ (`routes::catalogue::ListeDeChoix`).
#[macro_export]
macro_rules! noms_fermes {
    ($(#[$a:meta])* $nom:ident, $quoi:literal { $( $(#[$va:meta])* $v:ident = $n:literal : $l:literal, )* }) => {
        $crate::noms_fermes! { $(#[$a])* $nom, $quoi { $( $(#[$va])* $v = $n, )* } }

        impl $crate::liste::ListeFermee for $nom {
            const TOUTES: &'static [$nom] = $nom::TOUTES;

            fn code(&self) -> $crate::echec::R<String> {
                Ok(self.nom().to_string())
            }

            fn libelle(&self) -> $crate::echec::R<&'static str> {
                Ok(match self { $( $nom::$v => $l, )* })
            }
        }
    };
    ($(#[$a:meta])* $nom:ident, $quoi:literal { $( $(#[$va:meta])* $v:ident = $n:literal, )* }) => {
        $(#[$a])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $nom {
            $( $(#[$va])* $v, )*
        }

        impl $nom {
            pub const TOUTES: &'static [$nom] = &[ $( $nom::$v, )* ];

            /// Son nom, le seul endroit ou il s'ecrit.
            pub const fn nom(self) -> &'static str {
                match self { $( $nom::$v => $n, )* }
            }

            /// Celle de ce nom, s'il en est une.
            pub fn du_nom(nom: &str) -> Option<$nom> {
                $nom::TOUTES.iter().copied().find(|a| a.nom() == nom)
            }
        }

        impl Ord for $nom {
            fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
                self.nom().cmp(autre.nom())
            }
        }

        impl PartialOrd for $nom {
            fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(autre))
            }
        }

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(self.nom())
            }
        }

        /// Un nom du logiciel : en clair.
        impl $crate::forme::Citable for $nom {
            fn citation(&self) -> $crate::forme::Citation {
                $crate::forme::Citation::en_clair(self.nom())
            }
        }

        impl serde::Serialize for $nom {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.nom())
            }
        }

        impl<'de> serde::Deserialize<'de> for $nom {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let nom = <String as serde::Deserialize>::deserialize(d)?;
                $nom::du_nom(&nom).ok_or_else(|| {
                    let connus: Vec<&'static str> = $nom::TOUTES.iter().map(|a| a.nom()).collect();
                    $crate::forme::refus_qui_cite($crate::liste::pas_de_la_liste($quoi, &nom, &connus))
                })
            }
        }
    };
}

/// LA SORTIE STANDARD EST RESERVEE (`reserver_la_sortie`) : ce qui s'y dirait va sur la sortie d'erreur.
static SORTIE_RESERVEE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// LA SORTIE STANDARD EST CELLE D'UN PROTOCOLE (le serveur d'outils, `routes::mcp`) : rien d'autre ne s'y ecrit, sinon
/// son lecteur la lirait pour un message. Pour tout le processus.
pub fn reserver_la_sortie() {
    SORTIE_RESERVEE.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Ecrit sur la sortie standard. Un tuyau ferme (`| head`) n'est pas une erreur du programme : son lecteur a fini. Une
/// autre panne du terminal n'a personne a qui se dire : elle est notee (`echec::noter_echec`, que les incidents lisent).
#[doc(hidden)]
pub fn au_terminal(texte: std::fmt::Arguments<'_>) {
    use std::io::Write;
    let ecrit = if SORTIE_RESERVEE.load(std::sync::atomic::Ordering::SeqCst) { std::io::stderr().write_fmt(texte) } else { std::io::stdout().write_fmt(texte) };
    match ecrit {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => echec::noter_echec(Some(echec::Classe::du_disque(&e)), &cite!("la sortie standard refuse d'ecrire : {}", e)),
    }
}
