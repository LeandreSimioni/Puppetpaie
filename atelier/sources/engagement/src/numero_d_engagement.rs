//! LE NUMERO D'ENGAGEMENT (Leandre, 18/12/2026 : « Le numéro de contrat, c'est un document officiel. Le numéro
//! d'engagement, c'est un numéro pour nous » ; « le compteur […] chaque année. Ça doit faire de plus en plus croissant.
//! C'est pas grave s'il correspond à rien de légal ») : l'annee et un rang croissant dans l'annee (2026-1, 2026-2…).
//! Il n'a rien de legal : il ne part dans aucune declaration ni aucun document, et ce n'est pas le numero du contrat
//! (`numeros::NumeroContrat`, donne a la validation). C'est ce par quoi une carte designe son engagement.
//!
//! Il se donne a la premiere ecriture d'un engagement (`donner` : une carte neuve qu'on enregistre, sa copie, un contrat
//! importe), l'annee du jour du geste, et ne change plus. Le compteur (`Compteur`) garde, pour chaque annee, le dernier
//! rang donne : un numero donne ne se redonne jamais, meme si l'engagement qui le portait est efface ; un trou dans la
//! suite est normal.
//!
//! Les engagements qu'une installation a ecrits avant lui n'ont pas de numero (`stock::Ecrit::numero_d_engagement`
//! absent) : la route `ouverture` en donne un a chacun, dans l'ordre de leurs fichiers (`numeroter_les_engagements`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use socle::date::Jour;
use socle::echec::R;
use socle::fichiers::NomDeFichier;
use socle::mois::Annee;

/// UN NUMERO D'ENGAGEMENT : l'annee ou il a ete donne, et son rang dans cette annee (1, 2, 3…). Il se dit `2026-3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumeroDEngagement {
    pub annee: Annee,
    pub rang: u32,
}

impl std::fmt::Display for NumeroDEngagement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{}", self.annee, self.rang)
    }
}

/// Le fichier du compteur, dans le dossier des engagements (son nom n'est pas celui d'un mois : le stock ne le lit pas
/// comme un fichier d'engagements, `stock::fichiers`).
const FICHIER: NomDeFichier = NomDeFichier::du_moteur("numeros-d-engagement.json");

/// La phrase d'un compteur qui n'a pas sa forme.
const ABIME: &str = "Le compteur des numéros d'engagement ne se relit pas : il est abîmé.";

/// LE COMPTEUR DES NUMEROS D'ENGAGEMENT : pour chaque annee, le dernier rang donne. Une annee absente n'en a donne aucun.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Compteur {
    derniers: BTreeMap<Annee, u32>,
}

impl Compteur {
    /// Le numero suivant de l'annee du jour `le`, compte.
    fn suivant(&mut self, le: &Jour) -> R<NumeroDEngagement> {
        let annee = le.annee();
        let dernier = self.derniers.entry(annee).or_insert(0);
        *dernier = dernier.checked_add(1).ok_or_else(|| socle::refus!("{} : plus de numéro d'engagement à donner cette année.", annee))?;
        Ok(NumeroDEngagement { annee, rang: *dernier })
    }
}

fn chemin(racine: &Path) -> PathBuf {
    racine.join(crate::stock::DOSSIER).join(FICHIER)
}

/// LA SEULE LECTURE DU COMPTEUR, par sa forme ; absent, il n'a encore rien donne.
fn lu(racine: &Path) -> R<Compteur> {
    let p = chemin(racine);
    let lu = socle::forme::partagee::<Compteur>(&p, ABIME).map_err(|m| m.au_fichier(Path::new(&format!("{}/{}", crate::stock::DOSSIER, FICHIER))))?;
    Ok(lu.map(|c| (*c).clone()).unwrap_or_default())
}

/// LA SEULE ECRITURE DU COMPTEUR.
fn ecrire(racine: &Path, c: Compteur) -> R<()> {
    socle::ecriture::ecrire_forme(&chemin(racine), std::sync::Arc::new(c), 2)
}

/// LE NUMERO D'UN ENGAGEMENT QU'ON ECRIT POUR LA PREMIERE FOIS, dans la marche du geste qui l'ecrit, l'annee du jour `le`
/// du geste : le compteur l'a donne et ne le redonnera pas. Un geste qui refuse ensuite laisse un trou dans la suite.
pub(crate) fn donner(racine: &Path, le: &Jour) -> R<NumeroDEngagement> {
    let mut c = lu(racine)?;
    let n = c.suivant(le)?;
    ecrire(racine, c)?;
    Ok(n)
}

/// CHAQUE ENGAGEMENT QUI N'A PAS ENCORE DE NUMERO EN RECOIT UN (la route `ouverture`, une marche qui ecrit) : ceux
/// qu'une installation a ecrits avant que le numero n'existe, dans l'ordre de leurs fichiers puis de chaque fichier,
/// l'annee du jour `le`. Seuls les fichiers qui en avaient un sans numero se reecrivent ; rend combien en ont recu un.
pub fn numeroter_les_engagements(racine: &Path, le: &Jour) -> R<usize> {
    let mut a_ecrire = Vec::new();
    for mois in crate::stock::fichiers(racine)? {
        let Some(contenu) = crate::stock::lire_fichier(racine, mois)? else { continue };
        if contenu.engagements.iter().any(|e| e.numero_d_engagement.is_none()) {
            a_ecrire.push(contenu);
        }
    }
    if a_ecrire.is_empty() {
        return Ok(0);
    }
    let mut c = lu(racine)?;
    let mut donnes = 0;
    for contenu in &mut a_ecrire {
        for e in contenu.engagements.iter_mut().filter(|e| e.numero_d_engagement.is_none()) {
            e.numero_d_engagement = Some(c.suivant(le)?);
            donnes += 1;
        }
    }
    ecrire(racine, c)?;
    for contenu in &a_ecrire {
        crate::stock::poser(racine, contenu)?;
    }
    Ok(donnes)
}
