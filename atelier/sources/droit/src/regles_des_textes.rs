//! LES REGLES QUE LES TEXTES DISENT, telles que le compilateur les a lues (`atelier/docs/COMPILATEUR.md`) : la liste dit ce que
//! chacune recoit et rend, `build.rs` l'a lue dans son texte, et la paie l'appelle ici.

use compilateur::Branchee;
use socle::echec::R;
use socle::grandeurs::{Brut, IndemniteDeFinDeContrat};
use std::sync::OnceLock;

macro_rules! regles_des_textes {
    ($($nom:ident: $recoit:ty => $rend:ty, $donnee:literal, $ou:literal;)*) => {
        $(
        pub fn $nom() -> R<&'static Branchee<$recoit, $rend>> {
            static LUE: OnceLock<Result<Branchee<$recoit, $rend>, String>> = OnceLock::new();
            LUE.get_or_init(|| Branchee::livree(include_str!(concat!(env!("OUT_DIR"), "/regles/", stringify!($nom), ".json"))))
                .as_ref()
                .map_err(|e| socle::refus!("{} : {}", $donnee, e))
        }
        )*
    };
}

include!("regles_des_textes/liste.rs");
