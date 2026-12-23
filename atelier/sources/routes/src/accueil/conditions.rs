//! LES CONDITIONS D'UTILISATION : celles du site (`atelier/site/utilisation/index.html`, puppetpaie.fr/utilisation/),
//! le meme fichier, pris tel quel dans le moteur a sa compilation (`include_str!`) : il n'y a qu'un texte, et le
//! logiciel montre celui que le site publie, sans en ecrire une phrase. Toute installation (l'installeur, l'archive
//! portable, Linux) passe par l'accueil : tant que l'installation ne les a pas acceptees, `compagnies` ne rend
//! qu'elles, entieres, et le geste « J'accepte » (`conditions-accepter`) ; `logiciel-ou` ne rend rien. Acceptees, elles se
//! relisent dans leur boite, au pied de l'accueil (`conditions-lire`).
//!
//! LA DEMO EN LIGNE LES TIENT POUR ACCEPTEES ET NE LES MONTRE PAS (Leandre, 23/12/2026 : « je veux pas de conditions
//! d'utilisation dans la démo. C'est pas une vraie utilisation ») : ses compagnies sont fictives, rien n'en part et rien n'y
//! reste.
//!
//! L'ACCEPTATION s'ecrit dans l'installation, a cote de `logiciel/` (`.conditions.json` : la version acceptee, celle de
//! chacune de ses parties, et le jour), ou la mise a jour ne touche pas. Elle se demande UNE FOIS (Leandre, 23/12/2026 :
//! « enlèves cette acceptation des conditions à chaque mise à jour ») : des conditions qui changent ne ferment plus
//! l'accueil, qui dit qu'elles ont change et montre les seules parties changees (`nouveautes`). Une version est
//! l'empreinte du texte lu (ses mots, pas la mise en page du fichier). Un fichier qui ne se lit pas n'est pas une
//! acceptation : les conditions se redemandent, et l'echec se note.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use socle::date::Jour;
use socle::echec::{erreur, Classe, R};
use super::{ChargeDeLAccueil, ChoixDeLAccueil, EcranDesTuiles, GesteDeLaTuile, ValeursDeLAccueil};
use crate::catalogue::{Affiche, Route};
use crate::ecran::{ApresLeGeste, EcranEnBoite, EcranRendu, RangDeLEcran};
use crate::enveloppe::{Dite, Phrase};
use crate::imprevus::GesteDeRoute;
use crate::SansCharge;

/// La page des conditions du site, telle qu'elle part sur puppetpaie.fr (`atelier/site/LISEZ-MOI.md` : le site se copie
/// tel quel) : le seul texte des conditions.
const PAGE: &str = include_str!("../../../../site/utilisation/index.html");

/// Le fichier de l'installation qui dit les conditions acceptees.
const FICHIER: &str = ".conditions.json";

/// Le lien qui les ouvre au pied de l'accueil.
pub(super) const TITRE: &str = "Conditions d'utilisation";
const J_ACCEPTE: Affiche = Affiche::new("J'accepte");
const CE_QUI_CHANGE: Affiche = Affiche::new("Voir ce qui change");
const C_EST_LU: Affiche = Affiche::new("C'est lu");

/// LA VERSION DES CONDITIONS : l'empreinte (SHA-256, en hexadecimal) de leur texte lu, mots et ordre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct VersionDesConditions(String);

/// LES CONDITIONS D'UTILISATION LUES dans la page du site : leur titre, ce qui le suit avant la premiere partie (la date,
/// le preambule), chaque partie (son titre, ses paragraphes), et leur version.
///
/// Conditions d'utilisation, lues dans la page du site : `atelier/site/utilisation/index.html`, le même fichier pris
/// dans le moteur) : leur titre, leur tête, leurs parties, leur version.
#[derive(Debug)]
pub(crate) struct ConditionsDUtilisation {
    titre: String,
    tete: Vec<String>,
    parties: Vec<(String, Vec<String>)>,
    version: VersionDesConditions,
}

/// CE QUE L'INSTALLATION A ACCEPTE, OU LU DEPUIS (`.conditions.json`) : la version des conditions, celle de chaque partie
/// sous son titre (absentes d'une acceptation ecrite sans elles : ce qui a change ne se sait pas, et se dit tel), et le
/// jour.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AcceptationDesConditions {
    version: VersionDesConditions,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    parties: BTreeMap<String, VersionDesConditions>,
    jour: Jour,
}

/// Ce que rend `compagnies` tant que les conditions ne sont pas acceptees : leur version, et l'ecran qui les montre avec
/// le geste « J'accepte ».
#[derive(Debug, Serialize)]
pub(crate) struct ConditionsAAccepter {
    phrase: Phrase,
    conditions: VersionDesConditions,
    #[serde(flatten)]
    ecran: EcranDesTuiles,
}

/// Ce que rend `conditions-lire` : la boite qui les montre, sans rien a faire.
#[derive(Debug, Serialize)]
pub(crate) struct ConditionsALire {
    phrase: Phrase,
    #[serde(flatten)]
    boite: EcranEnBoite<EcranDesTuiles>,
}

impl Dite for ConditionsALire {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Ce que rend `conditions-accepter` : la page se relit entiere (l'accueil, ses compagnies).
#[derive(Debug, Serialize)]
pub(crate) struct Acceptees {
    phrase: Phrase,
    apres: ApresLeGeste,
}

impl Dite for ConditionsAAccepter {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Acceptees {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Un rang de l'ecran des conditions.
type RangDesConditions = RangDeLEcran<ChargeDeLAccueil, ValeursDeLAccueil, ChoixDeLAccueil>;

/// Une balise de bloc de la page : ce qui s'y lit.
#[derive(Debug, Clone, Copy)]
enum Bloc {
    Titre,
    Partie,
    Paragraphe,
    /// Le pied de la page (ses liens vers les autres pages du site) : il n'est pas des conditions.
    Pied,
}

fn defaut(quoi: &str) -> socle::echec::Echec {
    erreur(Classe::DefautDuLogiciel, format!("Les conditions d'utilisation livrées ne se lisent pas ({}). Le signaler.", quoi))
}

/// LE TEXTE D'UN BLOC : ses entites ecrites en caracteres, ses blancs (retours a la ligne du fichier compris) reduits a
/// un seul ; l'espace insecable reste insecable. Une entite que ce lecteur ne connait pas ne se devine pas.
fn texte_du_bloc(brut: &str) -> R<String> {
    let mut s = String::new();
    let mut reste = brut;
    while let Some(a) = reste.find('&') {
        s.push_str(&reste[..a]);
        let apres = &reste[a + 1..];
        let fin = apres.find(';').ok_or_else(|| defaut("une entité sans « ; »"))?;
        s.push(match &apres[..fin] {
            "nbsp" => '\u{a0}',
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" | "#39" => '\'',
            "rsquo" => '’',
            "laquo" => '«',
            "raquo" => '»',
            "hellip" => '…',
            autre => return Err(defaut(&format!("l'entité « &{}; »", autre))),
        });
        reste = &apres[fin + 1..];
    }
    s.push_str(reste);
    Ok(s.split_ascii_whitespace().collect::<Vec<_>>().join(" "))
}

/// Ce que la page dit hors d'un bloc : des blancs, rien d'autre.
fn hors_des_blocs(texte: &str) -> R<()> {
    match texte.trim().is_empty() {
        true => Ok(()),
        false => Err(defaut(&format!("du texte hors d'un paragraphe : « {} »", texte.trim()))),
    }
}

/// LES CONDITIONS LUES DANS `page` : le contenu de `<main>`, bloc par bloc (`h1`, `h2`, `p`), le texte d'un lien qu'un
/// bloc contient compris, le pied (`p class="pied"`) en moins. Hors des blocs, seul le logo (un lien autour de son
/// dessin, sans texte). Toute autre balise (une liste, un `h3`), et tout texte hors d'un bloc, se refusent au lieu de se
/// perdre : le texte des conditions ne peut pas en perdre un mot (`les_conditions_du_site_se_lisent` le tient avant
/// qu'il parte).
fn lire(page: &str) -> R<ConditionsDUtilisation> {
    let debut = page.find("<main>").ok_or_else(|| defaut("pas de <main>"))? + "<main>".len();
    let fin = debut + page[debut..].find("</main>").ok_or_else(|| defaut("pas de </main>"))?;
    let corps = &page[debut..fin];
    let mut blocs: Vec<(Bloc, String)> = Vec::new();
    let mut ouvert: Option<(Bloc, String)> = None;
    let mut i = 0;
    while let Some(rel) = corps[i..].find('<') {
        let lt = i + rel;
        match ouvert.as_mut() {
            Some((_, texte)) => texte.push_str(&corps[i..lt]),
            None => hors_des_blocs(&corps[i..lt])?,
        }
        let gt = lt + corps[lt..].find('>').ok_or_else(|| defaut("une balise sans « > »"))?;
        let balise = &corps[lt + 1..gt];
        i = gt + 1;
        let fermante = balise.starts_with('/');
        let nom: String = balise.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        let bloc = match nom.as_str() {
            "h1" => Some(Bloc::Titre),
            "h2" => Some(Bloc::Partie),
            "p" if balise.contains("class=\"pied\"") => Some(Bloc::Pied),
            "p" => Some(Bloc::Paragraphe),
            _ => None,
        };
        match (bloc, fermante) {
            (Some(b), false) => {
                if ouvert.is_some() {
                    return Err(defaut("un bloc dans un bloc"));
                }
                ouvert = Some((b, String::new()));
            }
            (Some(_), true) => {
                let (b, brut) = ouvert.take().ok_or_else(|| defaut("un bloc fermé sans être ouvert"))?;
                blocs.push((b, texte_du_bloc(&brut)?));
            }
            // Un lien : dans un bloc, son texte en est ; hors des blocs, celui du logo.
            (None, _) if nom == "a" => {}
            // Le dessin du logo, hors des blocs : il n'a pas de texte.
            (None, _) if ouvert.is_none() && matches!(nom.as_str(), "svg" | "path" | "circle") => {}
            (None, _) => return Err(defaut(&format!("la balise « <{}> », que ce lecteur ne connaît pas", balise))),
        }
    }
    if ouvert.is_some() {
        return Err(defaut("un bloc qui ne se ferme pas"));
    }
    hors_des_blocs(&corps[i..])?;
    let mut blocs = blocs.into_iter().filter(|(b, _)| !matches!(b, Bloc::Pied));
    let titre = match blocs.next() {
        Some((Bloc::Titre, t)) => t,
        _ => return Err(defaut("pas de titre en tête")),
    };
    let mut tete = Vec::new();
    let mut parties: Vec<(String, Vec<String>)> = Vec::new();
    for (b, t) in blocs {
        match (b, parties.last_mut()) {
            (Bloc::Partie, _) => parties.push((t, Vec::new())),
            (Bloc::Paragraphe, Some((_, ps))) => ps.push(t),
            (Bloc::Paragraphe, None) => tete.push(t),
            (Bloc::Titre, _) => return Err(defaut("un second titre")),
            (Bloc::Pied, _) => {}
        }
    }
    if parties.is_empty() {
        return Err(defaut("aucune partie"));
    }
    let version = VersionDesConditions::de(std::iter::once(&titre).chain(&tete).chain(parties.iter().flat_map(|(t, ps)| std::iter::once(t).chain(ps))));
    Ok(ConditionsDUtilisation { titre, tete, parties, version })
}

/// Les conditions que ce logiciel livre.
pub(crate) fn livrees() -> R<ConditionsDUtilisation> {
    lire(PAGE)
}

impl VersionDesConditions {
    fn de<'a>(lignes: impl Iterator<Item = &'a String>) -> VersionDesConditions {
        let mut empreinte = Sha256::new();
        for ligne in lignes {
            empreinte.update(ligne.as_bytes());
            empreinte.update(b"\n");
        }
        VersionDesConditions(socle::fichiers::hexa(&empreinte.finalize()))
    }
}

/// Ce que l'installation `inst` a accepte ; `None` : rien encore, ou un fichier qui ne se lit pas.
fn acceptation(inst: &Path) -> Option<AcceptationDesConditions> {
    let p = inst.join(FICHIER);
    if !p.exists() {
        return None;
    }
    match disque::forme::lire_fichier::<AcceptationDesConditions>(&p, "Le fichier des conditions acceptées ne se lit pas.") {
        Ok(a) => Some(a),
        Err(e) => {
            socle::echec::noter_echec(e.classe, &e.en_lignes());
            None
        }
    }
}

/// L'accueil de l'installation `inst` montre-t-il ses compagnies : les conditions d'utilisation y sont acceptees, ou n'y ont
/// pas a l'etre (la demo en ligne) ?
pub(crate) fn acceptees(inst: &Path) -> bool {
    compagnie::demo::dans_le_navigateur() || acceptation(inst).is_some()
}

/// LES CONDITIONS ONT CHANGE depuis ce que l'installation `inst` en a lu : le geste qui montre les parties changees, ou
/// neuves ; « C'est lu » les retient (`accepter`), et l'accueil ne le dit plus. `None` : rien n'a change.
pub(super) fn nouveautes(inst: &Path) -> R<Option<GesteDeLaTuile>> {
    let c = livrees()?;
    let Some(lue) = acceptation(inst).filter(|a| a.version != c.version) else { return Ok(None) };
    let changees: Vec<String> =
        c.parties.iter().filter(|p| lue.parties.get(&p.0) != Some(&version_de(p))).flat_map(|(titre, ps)| ps.iter().map(move |p| format!("{} — {}", titre, p))).collect();
    let retirees: Vec<String> = lue.parties.keys().filter(|t| !c.parties.iter().any(|p| p.0 == **t)).map(|t| format!("« {} » n'y est plus.", t)).collect();
    let phrases = if lue.parties.is_empty() {
        // Acceptees avant que chaque partie s'ecrive : laquelle a change ne se sait pas.
        vec![format!("Elles ont changé depuis votre accord du {}. Elles se lisent en entier au pied de l'accueil, sous « {} ».", lue.jour.jj_mm_aaaa(), TITRE)]
    } else if changees.is_empty() && retirees.is_empty() {
        // Seuls le titre ou la tete ont change.
        c.tete
    } else {
        changees.into_iter().chain(retirees).collect()
    };
    let geste = GesteDeRoute::avec_cases(Route::ConditionsAccepter, ChargeDeLAccueil::Rien(SansCharge {}), CE_QUI_CHANGE, Vec::new(), ValeursDeLAccueil::default(), ChoixDeLAccueil::default());
    Ok(Some(geste.disant(phrases).parti_par(C_EST_LU)))
}

/// La version d'une partie : son titre et ses paragraphes.
fn version_de((titre, ps): &(String, Vec<String>)) -> VersionDesConditions {
    VersionDesConditions::de(std::iter::once(titre).chain(ps))
}

/// CE QUE `compagnies` REND TANT QUE L'INSTALLATION `inst` N'A PAS ACCEPTE LES CONDITIONS : elles, entieres, un rang par
/// partie, et le geste « J'accepte » a leur fin ; acceptees : rien (les compagnies se rendent).
pub(crate) fn a_accepter(inst: &Path) -> R<Option<ConditionsAAccepter>> {
    if acceptees(inst) {
        return Ok(None);
    }
    let c = livrees()?;
    let mut rangs = vec![RangDeLEcran::dit(c.titre, c.tete)];
    rangs.extend(par_partie(c.parties));
    let accepter = GesteDeRoute::avec_cases(Route::ConditionsAccepter, ChargeDeLAccueil::Rien(SansCharge {}), J_ACCEPTE, Vec::new(), ValeursDeLAccueil::default(), ChoixDeLAccueil::default()).principal();
    Ok(Some(ConditionsAAccepter {
        phrase: Phrase::fixe("Lisez et acceptez les conditions d'utilisation avant d'utiliser le logiciel."),
        conditions: c.version,
        ecran: EcranRendu { rangs, gestes: vec![accepter], gestes_a_la_fin: true, ..EcranRendu::vide() },
    }))
}

/// Un rang par partie.
fn par_partie(parties: Vec<(String, Vec<String>)>) -> impl Iterator<Item = RangDesConditions> {
    parties.into_iter().map(|(titre, ps)| RangDeLEcran::dit(titre, ps))
}

/// `conditions-lire` : les conditions que ce logiciel livre, entieres, leur titre celui de la boite.
pub(crate) fn a_lire() -> R<ConditionsALire> {
    let c = livrees()?;
    let mut rangs = vec![RangDeLEcran::dit(String::new(), c.tete)];
    rangs.extend(par_partie(c.parties));
    Ok(ConditionsALire {
        phrase: Phrase::fixe("Les conditions d'utilisation de PuppetPaie."),
        boite: EcranEnBoite { titre: c.titre, fermer: crate::FERMER, se_ferme_apres_un_geste: false, ecran: EcranRendu { rangs, ..EcranRendu::vide() } },
    })
}

/// `conditions-accepter` : l'installation `inst` accepte les conditions que ce logiciel livre, aujourd'hui.
pub(crate) fn accepter(inst: &Path) -> R<Acceptees> {
    let c = livrees()?;
    let parties = c.parties.iter().map(|p| (p.0.clone(), version_de(p))).collect();
    let a = AcceptationDesConditions { version: c.version, parties, jour: crate::fiches::aujourd_hui() };
    disque::ecriture::ecrire_json(&inst.join(FICHIER), &a, 2)?;
    Ok(Acceptees { phrase: Phrase::fixe("Conditions d'utilisation lues et acceptées."), apres: ApresLeGeste::Rouvrir })
}

#[cfg(test)]
mod tests {
    /// La page du site se lit : un titre, des parties, chacune avec ce qu'elle dit. Ce que le lecteur ne connaît pas
    /// (une liste, du texte hors d'un paragraphe) se refuse au lieu de se perdre.
    #[test]
    fn les_conditions_du_site_se_lisent() {
        let c = super::livrees().unwrap();
        assert!(!c.titre.is_empty() && !c.tete.is_empty());
        assert!(c.parties.iter().all(|(t, ps)| !t.is_empty() && !ps.is_empty()));
        assert!(super::lire("<main><h1>T</h1><h2>P</h2><p>a</p><ul><li>b</li></ul></main>").is_err());
        assert!(super::lire("<main><h1>T</h1><h2>P</h2><p>a</p>b</main>").is_err());
    }
}
