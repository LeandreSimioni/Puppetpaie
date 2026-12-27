//! LA BOITE DE BIENVENUE (la route `bienvenue`), le seul endroit ou l'editeur parle a la compagnie (Leandre, 27/12/2026 :
//! « on peut décider s'il est que à la mise à jour, s'il est pendant une certaine durée […] ça doit toujours être le même
//! endroit ») : ses messages, tant qu'il les diffuse (`compagnie::problemes::MessageDeLEditeur`), puis ce que la mise a jour
//! apporte, a l'ouverture qui la suit (`compagnie::maj::Recherche::nouveautes`) ; dessous, ce que la compagnie a a faire
//! (`rappels`). Elle ne lit rien de la compagnie : la page l'ouvre pendant que la compagnie se prepare derriere.

use std::path::Path;

use serde::Serialize;

use compagnie::problemes;
use socle::echec::R;

use crate::catalogue::Route;
use crate::ecran::{DossierDuRang, EcranEnBoite, EcranRendu, LectureDessous, OuEstLeDossier, RangDeLEcran};
use crate::enveloppe::Dite;
use crate::etapes::ChargeDuGeste;
use crate::rappels::EcranDeLOuverture;
use crate::SansCharge;

/// Ce que la boite dit en titre, avant le jour.
const BIENVENUE: &str = "Bienvenue sur PuppetPaie";

/// Le titre du rang de ce que la mise a jour apporte.
const NOUVEAUTES: &str = "Nouveautés de la mise à jour";

/// Ce que dit le lien d'une adresse qu'un message donne.
const OUVRIR_LE_LIEN: &str = "Ouvrir la page";

/// Ce que rend `bienvenue`.
#[derive(Debug, Serialize)]
pub(crate) struct Bienvenue {
    /// ELLE S'OUVRE SANS ATTENDRE LA COMPAGNIE : l'editeur ou la mise a jour a quelque chose a dire. Sinon, elle s'ouvre avec
    /// la compagnie si `rappels` a quelque chose a montrer.
    ouvrir_a_l_ouverture: bool,
    #[serde(flatten)]
    boite: EcranEnBoite<EcranDeLOuverture>,
}

impl Dite for Bienvenue {}

/// La boite de bienvenue de l'installation `inst`, au jour du moteur.
pub(crate) fn bienvenue(inst: &Path) -> R<Bienvenue> {
    let mut rangs: Vec<RangDeLEcran<ChargeDuGeste>> = problemes::messages_de_l_editeur(&problemes::boite_du_poste(inst)).iter().map(|m| en_rang(&m.texte)).collect();
    let nouveautes = compagnie::maj::RECHERCHE.nouveautes();
    if !nouveautes.is_empty() {
        rangs.push(RangDeLEcran::dit(NOUVEAUTES.to_string(), nouveautes));
    }
    let dessous = vec![LectureDessous { route: Route::Rappels, charge: ChargeDuGeste::Sans(SansCharge {}), a_faire: false }];
    Ok(Bienvenue {
        ouvrir_a_l_ouverture: !rangs.is_empty(),
        boite: EcranEnBoite {
            titre: format!("{} — {}", BIENVENUE, droit::contexte::aujourdhui()?.en_clair()),
            fermer: crate::FERMER,
            se_ferme_apres_un_geste: false,
            ecran: EcranRendu { rangs, dessous, ..EcranRendu::vide() },
        },
    })
}

/// UN MESSAGE, TEL QUE L'EDITEUR L'A ECRIT : sa premiere ligne en titre, les suivantes dessous ; une ligne qui finit par une
/// adresse (`adresse_en_fin`) est un lien, precede de ce qu'elle dit avant.
fn en_rang(texte: &str) -> RangDeLEcran<ChargeDuGeste> {
    let lien = |dit: &str, adresse: &str| DossierDuRang { dit: dit.to_string(), ou: OuEstLeDossier::EnLigne { adresse: adresse.to_string() }, ouvrir: OUVRIR_LE_LIEN };
    let mut lignes = texte.lines().map(str::trim).filter(|l| !l.is_empty());
    let (mut titre, mut dit, mut dossiers) = (String::new(), Vec::new(), Vec::new());
    if let Some(premiere) = lignes.next() {
        let (avant, adresse) = adresse_en_fin(premiere);
        titre = avant.to_string();
        dossiers.extend(adresse.map(|a| lien("", a)));
    }
    for l in lignes {
        match adresse_en_fin(l) {
            (avant, Some(a)) => dossiers.push(lien(avant, a)),
            (l, None) => dit.push(l.to_string()),
        }
    }
    RangDeLEcran { dossiers, ..RangDeLEcran::dit(titre, dit) }
}

/// Ce que dit la ligne `l` avant l'adresse `https://` qui la finit, et cette adresse sans le point qui la suivrait ; aucune :
/// la ligne entiere.
fn adresse_en_fin(l: &str) -> (&str, Option<&str>) {
    match l.rfind("https://").map(|i| l.split_at(i)) {
        Some((avant, a)) if !a.contains(char::is_whitespace) => (avant.trim(), Some(a.trim_end_matches(['.', ',', ';']))),
        _ => (l, None),
    }
}
