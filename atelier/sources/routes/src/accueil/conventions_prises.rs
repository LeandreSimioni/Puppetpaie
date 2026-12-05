//! LES CONVENTIONS PRISES EN CHARGE (`conventions-prises`) : une route de l'installation, sans compagnie. Elle rend les
//! conventions que le logiciel vise (`droit::conventions_visees`), dans leur ordre, chacune cochee quand le logiciel envoie
//! son texte entier (`convention::texte_envoye`), avec le jour de la derniere mise a jour de ce texte
//! (`SourceDuTexte::mis_a_jour_le`).
//! L'accueil de puppetpaie.fr l'ecrit dans sa page, sans script (`atelier/site/index.html`, entre `<!--CONVENTIONS-->`
//! et `<!--/CONVENTIONS-->`, qu'un test de structure tient egal a la route).

use std::path::Path;

use serde::Serialize;

use droit::fiche::Idcc;
use socle::echec::R;

use crate::catalogue::{Acte, Ecran, Fiche, Route, OPERATION};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::SansCharge;

/// La route de ce module, et sa fiche.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::ConventionsPrises,
    geste: "Dire les conventions collectives que le logiciel prend en charge, et celles qu'il vise.",
    charge: &SansCharge::CHARGE,
    exemple: r#"{}"#,
    rend: "phrase (combien sont prises en charge, sur combien), titre, conventions (dans l'ordre où elles se montrent) [idcc, nom, prise (vrai : le logiciel envoie son texte entier), phrase (prise seulement : le jour où ce texte est à jour)]",
    refus: &[OPERATION],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 80,
    ecran: Ecran::Lecture,
}];

/// Ce que rend `conventions-prises`.
#[derive(Debug, Serialize)]
struct ConventionsPrises {
    phrase: Phrase,
    titre: &'static str,
    conventions: Vec<LigneDeConvention>,
}

/// UNE CONVENTION VISEE, telle qu'elle se montre : son IDCC, son nom, si elle est prise en charge, et, prise, la phrase
/// qui dit le jour ou son texte est a jour.
#[derive(Debug, Serialize)]
struct LigneDeConvention {
    idcc: Idcc,
    nom: String,
    prise: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    phrase: Option<Phrase>,
}

impl Dite for ConventionsPrises {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Sert `conventions-prises` : l'installation n'y sert a rien, les donnees livrees disent tout.
pub fn route(_inst: &Path, nom: Route, charge: &Charge) -> R<Rendu> {
    match nom {
        Route::ConventionsPrises => {
            let SansCharge {} = charge.lire()?;
            en_json(conventions_prises()?)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

fn conventions_prises() -> R<ConventionsPrises> {
    let mut conventions = Vec::new();
    for v in droit::conventions_visees::visees()? {
        let texte = crate::convention::texte_envoye(&v.idcc)?;
        conventions.push(LigneDeConvention {
            prise: texte.is_some(),
            phrase: texte.map(|t| socle::phrase!("Mis à jour le {}", t.source.mis_a_jour_le().jj_mm_aaaa())),
            idcc: v.idcc,
            nom: v.nom,
        });
    }
    let prises = conventions.iter().filter(|c| c.prise).count();
    let phrase = match prises {
        0 | 1 => socle::phrase!("{} convention prise en charge sur {}.", prises, conventions.len()),
        _ => socle::phrase!("{} conventions prises en charge sur {}.", prises, conventions.len()),
    };
    Ok(ConventionsPrises { phrase, titre: "Conventions prises en charge", conventions })
}
