use crate::avis::Raison;
use crate::source::{regle, regles};
use socle::echec::R;
use socle::valeur_de_texte::{Libelle, MotsDuTexte, Port};
use std::sync::{Arc, OnceLock};

regles! {
    pub struct Messageries {
        pub messageries: Vec<Messagerie>,
    }
    designe {
        pub application_microsoft: Libelle,
    }
}

regles! {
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
    pub struct ServeursDeLaPage {
        pub imap: MotsDuTexte,
        pub port_imap: Port,
        pub smtp: MotsDuTexte,
        pub port_smtp: Port,
    }
}

pub fn messageries() -> R<Arc<Messageries>> {
    static CACHE: OnceLock<Arc<Messageries>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/messageries-base.json"), socle::du_logiciel!("Les messageries livrées avec le logiciel (messageries-base.json) ne se lisent pas."), Ok)
}
