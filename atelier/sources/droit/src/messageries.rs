//! LES MESSAGERIES DONT LA PAGE D'AIDE EST DEPOSEE (`logiciel/donnees/messageries-base.json`,
//! `atelier/reference/sources/messageries/`) : les serveurs que sa page dit, et ce qu'elle dit du mot de passe d'un logiciel
//! de messagerie. Sa forme est declaree ici et `messageries` est la seule fonction qui lit le fichier ;
//! `compagnie::boite` s'en sert.

use crate::avis::Raison;
use crate::source::{regle, regles};
use socle::echec::R;
use socle::valeur_de_texte::{Libelle, MotsDuTexte, Port};
use std::sync::{Arc, OnceLock};

regles! {
    /// `messageries-base.json`.
    pub struct Messageries {
        pub messageries: Vec<Messagerie>,
    }
    designe {
        /// L'identifiant de l'application que l'editeur a declaree chez Microsoft (public : il se lit dans l'adresse de la
        /// fenetre).
        pub application_microsoft: Libelle,
    }
}

regles! {
    /// UNE MESSAGERIE : son nom, les domaines de ses adresses (en minuscules), les serveurs que sa page dit, et ce qu'elle
    /// dit du mot de passe qu'un logiciel de messagerie y prend, quand elle en dit quelque chose de propre a elle.
    pub struct Messagerie {
        pub serveurs: ServeursDeLaPage,
        pub mot_de_passe: Option<Raison>,
    }
    designe {
        pub nom: Libelle,
        pub domaines: Vec<Libelle>,
    }
}

regle! {
    /// Le serveur qui lit (IMAP), celui qui envoie (SMTP), et le port de chacun.
    pub struct ServeursDeLaPage {
        pub imap: MotsDuTexte,
        pub port_imap: Port,
        pub smtp: MotsDuTexte,
        pub port_smtp: Port,
    }
}

/// Les messageries livrées, rangées dans le programme, lues une fois par processus.
pub fn messageries() -> R<Arc<Messageries>> {
    static CACHE: OnceLock<Arc<Messageries>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/messageries-base.json"), socle::du_logiciel!("Les messageries livrées avec le logiciel (messageries-base.json) ne se lisent pas."), Ok)
}
