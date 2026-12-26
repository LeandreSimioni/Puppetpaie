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
///
/// Numéro d'engagement : l'année et un rang croissant dans l'année, 2026-1, 2026-2… ; un numéro pour nous, rien de
/// légal, ni le numéro de contrat ; donné à la première écriture de l'engagement et jamais redonné ; ceux d'avant lui,
/// la route `ouverture` les donne.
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

/// La phrase d'un compteur qui n'a pas sa forme : il ne se dit a personne, il se refait (`refait`).
const ABIME: &str = "Le compteur des numéros d'engagement ne se relit pas : il se refait depuis les numéros que portent les engagements.";

/// LE COMPTEUR DES NUMEROS D'ENGAGEMENT : pour chaque annee, le dernier rang donne. Une annee absente n'en a donne aucun.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Compteur {
    derniers: BTreeMap<Annee, u32>,
}

impl Compteur {
    /// Le numero suivant de l'annee du jour `le`, compte : apres le dernier que le compteur a donne cette annee, et apres
    /// le plus haut que porte un engagement (`portes`) ; un numero porte ne se redonne donc jamais, meme quand le compteur
    /// retarde sur les fichiers (une sauvegarde plus ancienne remise, un compteur efface).
    fn suivant(&mut self, le: &Jour, portes: &Portes) -> R<NumeroDEngagement> {
        let annee = le.annee();
        let dernier = self.derniers.entry(annee).or_insert(0);
        // Aucun engagement ecrit ne porte de numero de cette annee : rien a depasser que le compteur.
        if let Some(&porte) = portes.get(&annee) {
            *dernier = (*dernier).max(porte);
        }
        *dernier = dernier.checked_add(1).ok_or_else(|| socle::refus!("{} : plus de numéro d'engagement à donner cette année.", annee))?;
        Ok(NumeroDEngagement { annee, rang: *dernier })
    }
}

/// Pour chaque annee, le plus haut rang que porte un engagement ecrit.
type Portes = BTreeMap<Annee, u32>;

/// LES NUMEROS QUE PORTENT LES ENGAGEMENTS ECRITS (`Portes`), lus dans chaque fichier d'engagements. Un fichier qui ne se
/// lit pas ne dit pas les siens : son mois le demande a la compagnie (`stock::Stock::du_dossier`), et le compteur, qui
/// ne recule jamais, les tient deja ; le disque qui refuse remonte.
fn portes(racine: &Path) -> R<Portes> {
    let mut out = Portes::new();
    for mois in crate::stock::fichiers(racine)? {
        let contenu = match crate::stock::lire_fichier(racine, mois) {
            Ok(Some(c)) => c,
            Ok(None) => continue,
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(_) => continue,
        };
        let des_abimes = contenu.abimes.iter().filter_map(crate::stock::EngagementAbime::numero_d_engagement);
        for n in contenu.engagements.iter().filter_map(|e| e.numero_d_engagement).chain(des_abimes) {
            let r = out.entry(n.annee).or_insert(0);
            *r = (*r).max(n.rang);
        }
    }
    Ok(out)
}

fn chemin(racine: &Path) -> PathBuf {
    racine.join(crate::stock::DOSSIER).join(FICHIER)
}

/// LA SEULE LECTURE DU COMPTEUR, par sa forme ; absent, il n'a encore rien donne. `None` : il est abime (il n'a pas sa
/// forme), et se refait (`refait`) ; le disque qui refuse remonte.
fn lu(racine: &Path) -> R<Option<Compteur>> {
    match disque::forme::partagee::<Compteur>(&chemin(racine), ABIME) {
        Ok(Some(c)) => Ok(Some((*c).clone())),
        // Absent : il n'a encore rien donne.
        Ok(None) => Ok(Some(Compteur::default())),
        Err(e) if e.vient_du_disque() => Err(e.au_fichier(Path::new(&format!("{}/{}", crate::stock::DOSSIER, FICHIER)))),
        Err(_) => Ok(None),
    }
}

/// LE COMPTEUR ABIME, REFAIT depuis les numeros que portent les engagements (`portes`) : pour chaque annee, le plus haut.
/// Le compteur ne garde rien d'autre, et `suivant` donne deja au-dela d'eux : seul un numero donne a un engagement efface
/// depuis pourrait se redonner, et il ne designe plus rien. Un engagement d'un fichier qui ne se lit pas qui porterait
/// le meme numero en recoit un autre a l'ouverture qui suit sa relecture (`numeroter_les_engagements`).
fn refait(portes: &Portes) -> Compteur {
    Compteur { derniers: portes.clone() }
}

/// LA SEULE ECRITURE DU COMPTEUR.
fn ecrire(racine: &Path, c: Compteur) -> R<()> {
    disque::ecriture::ecrire_forme(&chemin(racine), std::sync::Arc::new(c), 2)
}

/// LE NUMERO D'UN ENGAGEMENT QU'ON ECRIT POUR LA PREMIERE FOIS, dans la marche du geste qui l'ecrit, l'annee du jour `le`
/// du geste : le compteur l'a donne et ne le redonnera pas. Un geste qui refuse ensuite laisse un trou dans la suite. Un
/// compteur abime se refait (`refait`), sans rien demander.
pub(crate) fn donner(racine: &Path, le: &Jour) -> R<NumeroDEngagement> {
    let portes = portes(racine)?;
    let mut c = match lu(racine)? {
        Some(c) => c,
        None => refait(&portes),
    };
    let n = c.suivant(le, &portes)?;
    ecrire(racine, c)?;
    Ok(n)
}

/// CHAQUE ENGAGEMENT QUI N'A PAS DE NUMERO A LUI EN RECOIT UN (la route `ouverture`, une marche qui ecrit, la premiere de
/// chaque passage) : ceux qu'une installation a ecrits avant que le numero n'existe, et le second de deux engagements
/// qui portent le meme (deux installations qui ont donne chacune le leur a partir d'une meme sauvegarde, puis dont les
/// fichiers se sont reunis ; un fichier recopie a la main), dans l'ordre de leurs fichiers puis de chaque fichier,
/// l'annee du jour `le`. Le premier garde le sien : un numero porte ne change pas. Un fichier qui ne se lit pas ne se
/// numerote pas (son mois le dit) ; seuls les fichiers qui ont un engagement a numeroter se reecrivent. Un compteur abime
/// se refait et se reecrit (`refait`), meme quand aucun engagement n'attend son numero. Rend combien en ont recu un.
pub fn numeroter_les_engagements(racine: &Path, le: &Jour) -> R<usize> {
    let mut lus = Vec::new();
    for mois in crate::stock::fichiers(racine)? {
        match crate::stock::lire_fichier(racine, mois) {
            Ok(Some(c)) => lus.push(c),
            Ok(None) => continue,
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(_) => continue,
        }
    }
    let mut vus = std::collections::BTreeSet::new();
    let mut a_ecrire: Vec<(usize, Vec<usize>)> = Vec::new();
    for (k, contenu) in lus.iter().enumerate() {
        let sans: Vec<usize> = contenu.engagements.iter().enumerate().filter(|(_, e)| !e.numero_d_engagement.is_some_and(|n| vus.insert(n))).map(|(j, _)| j).collect();
        if !sans.is_empty() {
            a_ecrire.push((k, sans));
        }
    }
    let compteur = lu(racine)?;
    if a_ecrire.is_empty() && compteur.is_some() {
        return Ok(0);
    }
    let portes = portes(racine)?;
    let mut c = match compteur {
        Some(c) => c,
        None => refait(&portes),
    };
    let mut donnes = 0;
    for (k, sans) in &a_ecrire {
        for j in sans {
            if let Some(e) = lus[*k].engagements.get_mut(*j) {
                e.numero_d_engagement = Some(c.suivant(le, &portes)?);
                donnes += 1;
            }
        }
    }
    ecrire(racine, c)?;
    for (k, _) in &a_ecrire {
        crate::stock::poser(racine, &lus[*k])?;
    }
    Ok(donnes)
}
