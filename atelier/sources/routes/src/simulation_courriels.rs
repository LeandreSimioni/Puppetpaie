//! La route `courriels-fictifs` : les courriels joues de la compagnie fictive (`envois::simulation_courriels`), que la
//! page montre. Une compagnie qui n'est pas fictive n'en a pas : la route refuse.

use droit::contexte::Contexte;
use envois::simulation_courriels::CourrielsJoues;
use socle::echec::{erreur, R};

crate::declaration::charge! {
    /// La charge de `courriels-fictifs` : seulement ceux d'apres ce fichier (vide ou absent : tous) ; seulement le contrat
    /// contresigne renvoye a cette adresse (`contresigne_a`, le retour d'une signature jouee ; vide : tous).
    #[derive(Debug, Default)]
    pub struct ChargeCourrielsFictifs {
        pub apres: Option<String> = crate::declaration::dit("Depuis", "seulement ceux d'après cet instant").avancee(),
        pub contresigne_a: Option<String> = crate::declaration::dit("Contresigné à", "seulement le contrat contresigné renvoyé à cette adresse").avancee(),
    }
}

/// Les courriels joues de la compagnie fictive ; refuse une compagnie reelle.
pub fn courriels_fictifs(ctx: &Contexte, charge: &ChargeCourrielsFictifs) -> R<CourrielsJoues> {
    if !compagnie::bridage::branchement(&ctx.racine)?.joue() {
        return Err(erreur(socle::echec::Classe::Refuse, "Seulement dans la compagnie fictive."));
    }
    let mut joues = envois::simulation_courriels::courriels_joues(&ctx.racine, charge.apres.as_deref())?;
    if let Some(a) = &charge.contresigne_a {
        joues.courriels.retain(|m| m.contresigne && &m.a == a);
    }
    Ok(joues)
}
