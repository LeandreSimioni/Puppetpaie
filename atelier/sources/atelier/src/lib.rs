//! L'ATELIER : tout ce qui n'est pas le logiciel, dans le binaire du nuage `moteur-atelier` (jamais livre), au-dessus
//! du moteur, et que rien ne prend. Les referentiels extraits des textes deposes, les tables Unicode generees, le guet du
//! contexte, la fabrique des bulletins fictifs, les outils sur une compagnie (`commandes::outils` : les taux de PAS, les
//! AER, la reprise des DPAE, l'enquete des retours, le depot de test a un ordre), la redirection vers de faux serveurs locaux, et leurs commandes
//! (`commandes`). Le scenario d'une compagnie fictive, que le logiciel livre rejoue, n'en est pas : il est au niveau des
//! routes (`scenario`) ; la publication par GitHub non plus : elle est dans le moteur (`moteur::publication`) ; le releve
//! des textes, leur veille et le garde avant commit non plus : ils sont le petit programme `textes`.
//!
//! L'atelier allume la feature `atelier` de ce qu'il prend (`Cargo.toml`) : la redirection, le refus de tout acte reel.
#![forbid(unsafe_code)]

#[macro_use]
extern crate socle;

pub mod bulletins_fictifs;
pub mod commandes;
pub mod extraire;
pub mod fabriquer_bulletins;
pub mod formulaire_fiche;
pub mod fraicheur;
pub mod generer_tables;
pub mod guet;
pub mod redirection;
