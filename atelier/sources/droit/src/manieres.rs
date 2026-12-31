use crate::source::{regle, regles};
use socle::valeur_de_texte::Choisi;

regles! {
    pub struct Manieres {
        pub dispositif_d_un_apprenti: DispositifDUnApprenti,
    }
}

socle::choix_dits! {
    pub enum EffectifDUnApprenti {
        DuContrat = "Contrat d'apprentissage entreprises artisanales ou de moins de 11 salariés",
    }
}

regle! {
    pub struct DispositifDUnApprenti {
        pub effectif: Choisi<EffectifDUnApprenti>,
    }
}
