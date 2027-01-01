//! Le socle du moteur : ce que toute partie du dessus lit sans rien savoir de la paie. Les dates et l'heure de Paris, le
//! temps (celui de la machine, ou le temps simule de l'atelier), les nombres et leur arrondi, le texte, les noms des
//! fichiers, l'echec et sa memoire. Aucun droit, aucun metier. AUCUN DISQUE, AUCUN RESEAU : ils sont a `disque`, que ni le
//! droit ni le calcul ne prennent.

pub mod adresse;
pub mod anciennetes;
pub mod arrondi;
pub mod base64;
pub mod compte;
pub mod compteurs;
pub mod conditions;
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
pub mod grandeurs;
pub mod html;
pub mod iban;
pub mod json_ascii;
pub mod laisser;
pub mod ligne;
pub mod liste;
pub mod marche;
pub mod memoire;
pub mod mode;
pub mod mois;
pub mod nfkc;
pub(crate) mod num;
pub mod paris;
pub mod pays;
pub mod pile;
pub mod piece;
pub mod processus;
pub mod secret;
pub mod nfkd_ascii;
pub mod tables_nfkc;
pub mod temps;
pub mod texte;
pub mod valeur_de_texte;

/// UNE PHRASE DITE AUX GENS QUI SE COMPOSE (`format!`) : `texte::Phrase`.
#[macro_export]
macro_rules! phrase {
    ($dit:literal $($arg:tt)*) => {{
        const _: () = $crate::texte::exiger_une_phrase($dit);
        const _: () = $crate::texte::exiger_ou_est_la_fiche($dit);
        $crate::texte::Phrase::de_format(format_args!($dit $($arg)*))
    }};
    ($($arg:tt)*) => {
        $crate::texte::Phrase::de_format(format_args!($($arg)*))
    };
}

/// UN REFUS ORDINAIRE DONT LA PHRASE SE COMPOSE (`format!`) : `echec::refus`, son endroit note la ou il s'ecrit.
#[macro_export]
macro_rules! refus {
    ($dit:literal $($arg:tt)*) => {{
        const _: () = $crate::texte::exiger_une_phrase($dit);
        const _: () = $crate::texte::exiger_ou_est_la_fiche($dit);
        $crate::echec::refus(format!($dit $($arg)*))
    }};
    ($($arg:tt)*) => {
        $crate::echec::refus(format!($($arg)*))
    };
}

/// LES MOTS D'UN REFUS QUI PORTE AUTRE CHOSE qu'eux (sa classe, sa case, son lieu : `echec::refus_avec`, `erreur`…) : ils se
/// composent comme ceux de `refus!`, et se jugent comme eux.
#[macro_export]
macro_rules! mots {
    ($dit:literal $($arg:tt)*) => {{
        const _: () = $crate::texte::exiger_une_phrase($dit);
        format!($dit $($arg)*)
    }};
}

/// CE QUE DIT UNE FAUTE DU LOGICIEL a la personne, apres ce qui est arrive : la seule fin d'une telle phrase
/// (`du_logiciel!`, `echec::DU_LOGICIEL`). Que l'editeur soit prevenu ne s'y dit pas : la porte
/// qui rend la reponse note l'incident, le sait, et l'ajoute (`routes::faute`).
#[macro_export]
macro_rules! fin_du_logiciel {
    () => {
        "Cela vient du logiciel, vous n'avez rien à corriger."
    };
}

/// LA PHRASE D'UNE FAUTE DU LOGICIEL : ce qui est arrive (`$dit`, une phrase entiere), et sa fin (`fin_du_logiciel!`).
/// C'est un texte constant : il se compose par `format!` comme tout autre.
#[macro_export]
macro_rules! du_logiciel {
    ($dit:literal) => {
        concat!($dit, " ", $crate::fin_du_logiciel!())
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

        impl $crate::valeur_de_texte::Designation for $nom {}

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

        impl serde::Serialize for $nom {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.nom())
            }
        }

        impl<'de> serde::Deserialize<'de> for $nom {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let nom = <String as serde::Deserialize>::deserialize(d)?;
                $nom::du_nom(&nom).ok_or_else(|| {
                    let connus: Vec<&str> = $nom::TOUTES.iter().map(|a| a.nom()).collect();
                    serde::de::Error::custom($crate::liste::pas_de_la_liste($quoi, &nom, &connus))
                })
            }
        }
    };
}

/// Ecrit sur la sortie standard. Un tuyau ferme (`| head`) n'est pas une erreur du programme : son lecteur a fini. Une
/// autre panne du terminal n'a personne a qui se dire : elle est notee (`echec::noter_echec`, que les incidents lisent).
#[doc(hidden)]
pub fn au_terminal(texte: std::fmt::Arguments<'_>) {
    use std::io::Write;
    match std::io::stdout().write_fmt(texte) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => echec::noter_echec(Some(echec::Classe::du_disque(&e)), &format!("la sortie standard refuse d'écrire : {}", e)),
    }
}
