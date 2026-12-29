//! Le lecteur de bulletins : une page de PDF devient un `BulletinLu`, TEL QU'IL EST, quel que soit le logiciel qui
//! l'a fait. Le bulletin fait foi : rien ne se recalcule, chaque montant est un `Montant` lu sur la page
//! (« 1 421,13 » -> 1421.13).
//!
//! La page se lit par `fabrique_pdf::inspection::inspecter` : chaque mot et sa boite. Le texte dans l'ordre du flux
//! ne suffit pas : le tableau des cotisations a plusieurs colonnes, et seule la position en x dit dans laquelle tombe
//! un nombre.
//!
//! CE QUE TOUT BULLETIN IMPRIME. Le code du travail fixe ses mentions (art. R. 3243-1 : le nom et l'adresse de
//! l'employeur, son code APE et son Siret, la convention, le nom et l'emploi du salarie, la periode, le brut, les
//! cotisations, l'impot preleve, la somme versee, la date du paiement, le total verse par l'employeur ;
//! `atelier/reference/sources/code-du-travail/articles-20261028.md`) et le modele de l'arrete du 25 fevrier 2016 leurs
//! libelles, leur ordre et leurs regroupements (art. R. 3243-2 ; `atelier/reference/sources/montant-net-social/
//! legi-arrete-20160225-bulletin/LEGIARTI000049854119.xml`) : « Santé », « Retraite »..., le total des cotisations, le
//! net social, le net avant impot. Sa mise en page ne l'est pas. Le lecteur n'en connait donc aucune ; il trouve
//! chaque chose par ce qui l'annonce, dans la table livree `bulletins-lecture-base.json` (sa `note` la decrit) :
//! - une MENTION par son libelle (`mentions`) : sa valeur est ce qui le suit sur son rang ;
//! - le TABLEAU par son rang d'en-tetes, un « Libellé » suivi de « Base », « Taux », « Part salarié »... (`entetes`) :
//!   une colonne, c'est l'en-tete qui la titre, sur un rang ou sur deux ; un rang d'en-tetes plus bas (« Taux
//!   Montant » sous « Part employeur ») la precise ;
//! - les rangs du tableau par les libelles du modele (`resumes`, `familles`, `titres`) ;
//! - le pied : l'impot preleve et le net imposable sous leur rang d'en-tetes (« base », « taux », « montant »), les
//!   cumuls sous « Période » et « Cumul » (`cumuls`) ;
//! - les deux ADRESSES (employeur, salarie) sans libelle : chacune est un bloc de rangs alignes dont un porte un code
//!   postal ; celui de l'employeur est suivi de son Siret, de son code APE ou de sa convention.
//! Un logiciel connu se reconnait a sa signature (`logiciels` ; la notre, `PUPPETPAIE`, est le libelle que notre
//! bulletin imprime) : le compte rendu le nomme. Sur une page de PuppetPaie, une ligne se lit d'abord d'apres le
//! catalogue livre des rubriques, chacune sous les libelles que son bulletin imprime (`engagement::calcul::libelles_au_bulletin`, la regle de
//! `LigneBrut::designation`) ; un libelle qu'aucune n'imprime se cherche ensuite dans `lignes`.
//!
//! RIEN NE SE DEVINE (regle 1). Une page :
//! - sans un mot (lettres en traces, scan : pas d'OCR) -> refus `sans texte` ;
//! - dont le rang d'en-tetes du tableau ne se trouve pas -> refus `sans en-têtes` ;
//! - qui se lit de deux facons (deux rangs d'en-tetes, une colonne « Montant » qui ne dit pas quelle part, deux
//!   colonnes de la meme part, deux adresses de salarie) -> refus `ambigu` ;
//! - ou ne se lisent pas ce qui identifie le bulletin (le salarie, la periode, le brut, le net a payer, ou a defaut
//!   le net avant impot et l'impot preleve qui le donnent) -> refus `incomplet`, qui nomme la mention ;
//! - l'annexe d'un bulletin (le detail de ses cotisations) n'est pas un bulletin -> refus `annexe`.
//!
//! Le reste est facultatif. Deux controles, SANS CORRECTION : le brut vaut la somme des lignes soumises (une ligne
//! dont la rubrique est hors de l'assiette, `soumis: false` du catalogue, n'en est pas, ou qu'elle soit imprimee), le net a
//! payer se retrouve (net avant impot = brut - cotisations salariales + lignes non soumises ; net a payer = net
//! avant impot - impot preleve). Un ecart va dans `avertissements`, le bulletin est rendu quand meme. Un libelle de
//! ligne absent de la table est signale de meme, et la ligne gardee telle quelle.
//!
//! LES LIGNES ET LES COMPTEURS. La table dit la rubrique du catalogue que porte chaque libelle de ligne (`lignes` ;
//! `null` : connu, sans rubrique sure). `compteurs` en tire les cachets, heures, heures d'enseignement et jours d'un
//! bulletin comme pour une saisie (le catalogue dit l'unite, le forfait de 12 h d'un cachet, ce qui compte pour
//! l'ouverture des droits), et les confronte aux cumuls que le bulletin imprime : un desaccord est un avertissement,
//! et le bulletin l'emporte sur ce qu'il compte lui-meme.

use std::path::Path;
use declarations::identite::{EmployeurLu, IdentiteDeclaree, NaissanceDeclaree};
use socle::date::{Jour, Periode};
use socle::echec::{Echec, R};
use socle::forme::Nombre as Imprime;
use socle::grandeurs::{sans_zero, Cachets, Grandeur, Heures, HeuresParUnite, Jours, Montant, Taux};
use fabrique_pdf::mesure;
use crate::releve::Mesure;
use droit::catalogue::{Catalogues, CodeDeRubrique};
use droit::forme_bareme::FamilleDeCotisation;
use droit::periodes::{DU_MOIS, FERIE_DU, H_SUR_LES, JOURS_OUVRES_A_UN_SUR};
use engagement::calcul::MAJOREES_DE;
use droit::bulletins::RegroupementDeComparaison;
use droit::bulletins::LogicielDUnBulletin;


/// CE LOGICIEL, parmi ceux qu'un bulletin nomme : sa page se reconnait au libelle que son bulletin imprime
/// (`documents::bulletin::PLAFOND_DE_LA_PERIODE`), et ses lignes se lisent d'abord au catalogue livre.
const PUPPETPAIE: LogicielDUnBulletin = LogicielDUnBulletin::du_moteur("puppetpaie");

/// La table de lecture, dans `logiciel/donnees/`.
pub const FICHIER_TABLE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("bulletins-lecture-base.json");

/// Deux mots dont le milieu vertical s'ecarte de moins que cela sont sur un meme rang (en points).
const TOLERANCE: Mesure = mesure!("3.5");

/// Un mot plus loin que cela du precedent ne continue pas un libelle.
const ECART_MOTS: Mesure = mesure!("15");

/// Deux morceaux d'un nombre (« 1 » et « 421,13 ») separes de moins que cela forment un seul nombre (l'espace des
/// milliers grandit avec le corps du texte : 2 points en 9, 4 en 14).
const ECART_MILLIERS: Mesure = mesure!("5");

/// Un montant « sous » son libelle : au plus a cette distance verticale.
const DESSOUS_MAX: Mesure = mesure!("40");

/// Les rangs d'une grille du pied : au plus a cette distance sous son en-tete.
const GRILLE_HAUTEUR: Mesure = mesure!("60");

/// Sur un rang de l'en-tete, deux mots separes de plus que cela sont deux morceaux (un libelle et sa valeur, deux
/// colonnes d'adresses) ; « 99999 » et sa commune, ecrits en deux, restent un.
const ECART_SEGMENT: Mesure = mesure!("40");

/// La valeur d'une mention commence au plus a cette distance de son libelle, sur son rang.
const VALEUR_LOIN: Mesure = mesure!("180");

/// Les mots d'une valeur se suivent a moins de cet ecart.
const VALEUR_SUITE: Mesure = mesure!("40");

/// Une valeur sur plusieurs rangs : chaque rang au plus a cette distance du precedent.
const VALEUR_RANG: Mesure = mesure!("14");

/// Les rangs d'un bloc d'adresse se suivent a moins de cet ecart vertical.
const BLOC_ECART: Mesure = mesure!("30");

/// Ce qui suit un bloc d'adresse dans sa colonne (le Siret de l'employeur) : au plus a cet ecart vertical.
const BLOC_SUIVANT: Mesure = mesure!("35");

/// Deux morceaux de l'en-tete commencent dans la meme colonne a moins de cela.
const MEME_COLONNE: Mesure = mesure!("2.5");

/// Les rangs d'en-tetes du tableau : au plus a cet ecart vertical du « Libellé ».
const ENTETE_HAUTEUR: Mesure = mesure!("12");

/// Les mots d'un meme en-tete de colonne, sur un rang (« Part Employeur ») : au plus cet ecart.
const ENTETE_MOTS: Mesure = mesure!("4");

/// Un en-tete precise celui du dessus (« Taux » sous « Part employeur ») si son milieu tombe a moins de cela de lui.
const SOUS_ENTETE: Mesure = mesure!("25");

/// Un en-tete aligne a droite sous un en-tete de part (« Montant » sous « Part employeur ») en depasse le bord droit
/// d'au plus cela.
const GROUPE_MARGE: Mesure = mesure!("10");

/// Un nombre aligne a droite depasse le bord droit de l'en-tete de sa colonne d'au plus cela.
const COLONNE_MARGE: Mesure = mesure!("20");

/// Le libelle d'un rang finit au moins a cette distance avant la premiere colonne.
const LIBELLE_MARGE: Mesure = mesure!("15");

// --------------------------------------------------------------------------------------------- le texte

pub use socle::texte::jetons;

fn canon(texte: &str) -> String {
    jetons(texte).join(" ")
}

/// Un nombre ecrit sur un bulletin : virgule decimale (les points et espaces sont alors des milliers), ou point
/// decimal s'il n'y a pas de virgule (« 0.000 % »). Le signe moins en tete. La porte d'un nombre de la page : il est un
/// nombre lu (`socle::forme::Nombre`), que sa place lit dans sa grandeur (`Imprime::grandeur`, `Imprime::cachets`).
pub fn lire_nombre(texte: &str) -> Option<Imprime> {
    let ecrit = texte.trim();
    let t = match ecrit.strip_prefix('-') {
        Some(r) => r,
        None => ecrit,
    };
    if !t.starts_with(|c: char| c.is_ascii_digit()) || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | ' ')) {
        return None;
    }
    if t.ends_with([',', '.']) {
        return None;
    }
    Imprime::a_virgule(ecrit)
}

/// Le texte sans son signe moins de tete.
fn sans_signe(t: &str) -> &str {
    match t.strip_prefix('-') {
        Some(r) => r,
        None => t,
    }
}

fn ressemble_nombre(t: &str) -> bool {
    let t = sans_signe(t);
    t.starts_with(|c: char| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.')
}

/// « 14/01/2026 » ou « 02/04/26 » (une virgule ou un point final tolere). Une annee en deux chiffres est de ce
/// siecle : un bulletin de paie lu ici est posterieur a l'an 2000 (la DSN n'existait pas avant).
pub fn lire_date(texte: &str) -> Option<Jour> {
    let t = texte.trim_end_matches([',', '.', ';']);
    let p: Vec<&str> = t.split('/').collect();
    if p.len() != 3 || p.iter().any(|x| x.is_empty() || !x.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    // L'annee, le mois et le jour, chacun lu par sa zone (`socle::piece`).
    use socle::piece::{format, Zone};
    let an = match p[2].len() {
        4 => Zone::lue(p[2], format::AnneeEnChiffres).valeur()?.ok()?,
        2 => Zone::lue(p[2], format::Aa).valeur()?,
        _ => return None,
    };
    if p[0].len() > 2 || p[1].len() > 2 {
        return None;
    }
    let mois = Zone::lue(p[1], format::MoisEnChiffres).valeur()?;
    Zone::lue(p[0], format::JourDuMois(an.mois(mois))).valeur()
}

/// LE NIR IMPRIME (`texte`, ses blancs retires, en capitales) : 13 caracteres, ou 15 avec la cle, alors verifiee ; ou ce
/// qui le refuse.
pub(crate) fn nir_imprime(texte: &str) -> R<(droit::fiche::Nir, Option<droit::fiche::CleNir>)> {
    use droit::fiche::{CleNir, Nir};
    let n: String = texte.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
    match Nir::et_sa_cle(&n) {
        Some((nir, None)) => Ok((Nir::lire(nir)?, None)),
        Some((nir, Some(cle))) => {
            let nir = Nir::lire(nir)?;
            match CleNir::du_nir(&nir).filter(|c| **c == *cle) {
                Some(c) => Ok((nir, Some(c))),
                None => Err(socle::refus!("la clé du NIR imprimé ne correspond pas à son numéro")),
            }
        }
        None => Err(socle::refus!("le NIR imprimé n'a ni 13 ni 15 caractères")),
    }
}

/// LE SIRET IMPRIME, ses chiffres (« 999 999 999 00017 »), lu par sa lecture de piece (`Siret::d_une_piece`), ou ce qui
/// le refuse.
pub(crate) fn siret_imprime(texte: &str) -> R<droit::fiche::Siret> {
    let s: String = texte.chars().filter(char::is_ascii_digit).collect();
    droit::fiche::Siret::d_une_piece(&s)
}

/// Un mot qui n'est que ponctuation (« — », « · », « : », « - », « | ») : il borne une valeur, il n'en est pas.
fn ponctuation(t: &str) -> bool {
    !t.is_empty() && !t.chars().any(char::is_alphanumeric)
}

// --------------------------------------------------------------------------------------------- la page

#[derive(Clone, Debug)]
struct Mot {
    texte: String,
    jetons: Vec<String>,
    x0: Mesure,
    y0: Mesure,
    x1: Mesure,
    y1: Mesure,
}

impl Mot {
    fn cy(&self) -> Mesure {
        (self.y0 + self.y1) * mesure!("0.5")
    }
}

/// Une boite : celle d'un libelle trouve (union de ses mots), ou d'un nombre.
#[derive(Clone, Copy, Debug)]
struct Boite {
    x0: Mesure,
    y0: Mesure,
    x1: Mesure,
    y1: Mesure,
}

impl Boite {
    fn de(m: &Mot) -> Boite {
        Boite { x0: m.x0, y0: m.y0, x1: m.x1, y1: m.y1 }
    }
    fn union(self, m: &Mot) -> Boite {
        self.unir(Boite::de(m))
    }
    fn unir(self, b: Boite) -> Boite {
        Boite { x0: self.x0.min(b.x0), y0: self.y0.min(b.y0), x1: self.x1.max(b.x1), y1: self.y1.max(b.y1) }
    }
    fn cy(&self) -> Mesure {
        (self.y0 + self.y1) * mesure!("0.5")
    }
    fn cx(&self) -> Mesure {
        (self.x0 + self.x1) * mesure!("0.5")
    }
}

/// Un nombre de la page : ses morceaux recolles (« 1 » + « 421,13 »).
#[derive(Clone, Debug)]
struct Nombre {
    valeur: Imprime,
    boite: Boite,
}

struct Page {
    /// Tries par milieu vertical, puis par x.
    mots: Vec<Mot>,
    nombres: Vec<Nombre>,
    /// Pour chaque mot, son voisin de droite sur le meme rang (a moins de `ECART_MOTS`).
    voisins: Vec<Option<usize>>,
}

impl Page {
    fn nouvelle(mut mots: Vec<Mot>) -> Page {
        mots.sort_by(|a, b| a.cy().cmp(&b.cy()).then(a.x0.cmp(&b.x0)));
        // Rangés par hauteur, les mots de la ligne d'un mot se suivent : son voisin se cherche parmi eux seuls.
        let cys: Vec<Mesure> = mots.iter().map(Mot::cy).collect();
        let voisins = (0..mots.len())
            .map(|i| {
                let m = &mots[i];
                let debut = cys.partition_point(|&c| c < cys[i] - TOLERANCE);
                let fin = cys.partition_point(|&c| c <= cys[i] + TOLERANCE);
                (debut..fin)
                    .filter(|&j| j != i && mots[j].x0 >= m.x1 - mesure!("1") && mots[j].x0 - m.x1 <= ECART_MOTS)
                    .min_by(|&a, &b| mots[a].x0.cmp(&mots[b].x0))
            })
            .collect();
        let nombres = nombres_de(&mots);
        Page { mots, nombres, voisins }
    }

    /// Le libelle `phrase` commence-t-il au mot `i` ? Sa boite, et son dernier mot.
    fn repere_en(&self, i: usize, phrase: &[String]) -> Option<(Boite, usize)> {
        if phrase.is_empty() || self.mots[i].jetons.first() != Some(&phrase[0]) {
            return None;
        }
        let mut boite = Boite::de(&self.mots[i]);
        let mut mot = i;
        let mut k = 0usize; // jeton dans le mot courant
        for attendu in phrase {
            while k >= self.mots[mot].jetons.len() {
                mot = self.voisins[mot]?;
                k = 0;
                boite = boite.union(&self.mots[mot]);
            }
            if &self.mots[mot].jetons[k] != attendu {
                return None;
            }
            k += 1;
        }
        // Un libelle finit avec un mot : « Statut » ne se lit pas dans « Statutaire ».
        (k == self.mots[mot].jetons.len()).then_some((boite, mot))
    }

    /// Le plus long des libelles `phrases` qui commence au mot `i`.
    fn libelle_en(&self, i: usize, phrases: &[Vec<String>]) -> Option<(Boite, usize)> {
        phrases.iter().filter_map(|p| self.repere_en(i, p).map(|r| (p.len(), r))).max_by_key(|(n, _)| *n).map(|(_, r)| r)
    }

    /// Chaque occurrence d'un des libelles, de haut en bas puis de gauche a droite, parmi les mots que `garder`
    /// retient : (sa boite, son premier mot, son dernier mot).
    fn occurrences(&self, phrases: &[Vec<String>], garder: &dyn Fn(&Mot) -> bool) -> Vec<(Boite, usize, usize)> {
        let mut ordre: Vec<usize> = (0..self.mots.len()).filter(|&i| garder(&self.mots[i])).collect();
        ordre.sort_by(|&a, &b| self.mots[a].y0.cmp(&self.mots[b].y0).then(self.mots[a].x0.cmp(&self.mots[b].x0)));
        ordre.into_iter().filter_map(|i| self.libelle_en(i, phrases).map(|(b, f)| (b, i, f))).collect()
    }

    /// Le mot est-il un morceau d'un nombre dont le bord droit est a droite de `limite` (le « 1 » de « 1 421,13 ») ?
    fn dans_un_nombre(&self, m: &Mot, limite: Mesure) -> bool {
        self.nombres.iter().any(|n| {
            let b = n.boite;
            b.x1 > limite && m.x0 >= b.x0 - mesure!("0.01") && m.x1 <= b.x1 + mesure!("0.01") && (m.cy() - b.cy()).abs() < mesure!("1")
        })
    }

    fn present(&self, phrase: &[String]) -> bool {
        (0..self.mots.len()).any(|i| self.repere_en(i, phrase).is_some())
    }

    fn indice(&self, m: &Mot) -> usize {
        match self.mots.iter().position(|x| std::ptr::eq(x, m)) {
            Some(i) => i,
            None => unreachable!("un mot de la page est un des mots de la page"),
        }
    }
}

/// Les nombres de la page : un mot qui en a la forme, recolle a ses voisins de milliers (« 1 » + « 421,13 »,
/// separes de moins de `ECART_MILLIERS`).
fn nombres_de(mots: &[Mot]) -> Vec<Nombre> {
    let mut candidats: Vec<&Mot> = mots.iter().filter(|m| ressemble_nombre(&m.texte)).collect();
    candidats.sort_by(|a, b| a.cy().cmp(&b.cy()).then(a.x0.cmp(&b.x0)));
    let milliers = |t: &str| t.len() == 3 && t.chars().all(|c| c.is_ascii_digit());
    let tete = |t: &str| {
        let t = sans_signe(t);
        let (premier, reste) = match t.split_once(' ') {
            Some((p, r)) => (p, Some(r)),
            None => (t, None),
        };
        (1..=3).contains(&premier.len()) && premier.chars().all(|c| c.is_ascii_digit()) && reste.into_iter().flat_map(|r| r.split(' ')).all(milliers)
    };
    let mut sortie: Vec<(String, Boite)> = Vec::new();
    for m in candidats {
        if let Some((texte, boite)) = sortie.last_mut() {
            let suite = match m.texte.split_once([',', '.']) {
                Some((s, _)) => s,
                None => m.texte.as_str(),
            };
            let colle = (m.cy() - boite.cy()).abs() <= mesure!("1.5") && m.x0 >= boite.x1 - mesure!("0.5") && m.x0 - boite.x1 < ECART_MILLIERS;
            if colle && tete(texte) && milliers(suite) {
                texte.push(' ');
                texte.push_str(&m.texte);
                *boite = boite.union(m);
                continue;
            }
        }
        sortie.push((m.texte.clone(), Boite::de(m)));
    }
    sortie.into_iter().filter_map(|(t, b)| lire_nombre(&t).map(|valeur| Nombre { valeur, boite: b })).collect()
}

/// Des mots en rangs (milieu vertical a moins de `TOLERANCE` du premier mot du rang), chaque rang de gauche a droite.
fn en_rangs<'a>(mut mots: Vec<&'a Mot>) -> Vec<Vec<&'a Mot>> {
    mots.sort_by(|a, b| a.cy().cmp(&b.cy()));
    let mut rangs: Vec<Vec<&Mot>> = Vec::new();
    for m in mots {
        match rangs.last_mut() {
            Some(r) if (m.cy() - r[0].cy()).abs() <= TOLERANCE => r.push(m),
            _ => rangs.push(vec![m]),
        }
    }
    for r in rangs.iter_mut() {
        r.sort_by(|a, b| a.x0.cmp(&b.x0));
    }
    rangs
}

/// LE PRIX QU'UNE LIGNE DE PAIE ECRIT DANS SON LIBELLE : son taux (« à 150,00 »), et, pour des heures majorees, la part de
/// ce taux qu'elles paient, en pourcent (« à 15,00 × 25 % »).
struct PrixDuLibelle {
    taux: Imprime,
    majoration: Option<Imprime>,
}

/// Une ligne de paie qui ecrit son prix dans son libelle (« Cachets à 150,00 ») : le libelle sans lui, et le prix.
/// Sans « à <nombre> » en fin de libelle, le libelle tel quel.
fn prix_du_libelle(libelle: &str) -> (String, Option<PrixDuLibelle>) {
    let mots: Vec<&str> = libelle.split_whitespace().collect();
    // Le dernier « à » suivi d'un nombre seul, milliers compris (« à 2 950,00 »).
    for k in (1..mots.len().saturating_sub(1)).rev() {
        if canon(mots[k]) == "a" {
            let ecrit = mots[k + 1..].join(" ");
            let prix = match ecrit.strip_suffix(" %").and_then(|e| e.split_once(" × ")) {
                Some((taux, part)) => lire_nombre(taux).zip(lire_nombre(part)).map(|(taux, part)| PrixDuLibelle { taux, majoration: Some(part) }),
                None => lire_nombre(&ecrit).map(|taux| PrixDuLibelle { taux, majoration: None }),
            };
            if prix.is_some() {
                return (mots[..k].join(" "), prix);
            }
            break;
        }
    }
    (libelle.to_string(), None)
}

/// CE QU'UNE LIGNE DE PAIE DIT APRES SON LIBELLE (`engagement::calcul::LigneBrut::designation` pour un
/// bulletin de PuppetPaie), et que son libelle ne garde pas.
#[derive(Default)]
struct ApresLeLibelle {
    /// LES HEURES DE TRAVAIL auxquelles le salaire se rapporte (C. trav. R. 3243-1, 5°,
    /// `code-du-travail/articles-20261028.md`, l. 442), toutes ensemble : « 2 services de répétition (8 h) », « Heures
    /// supplémentaires (8 h, majorées de 25 %) ».
    heures: Option<Heures>,
    /// LA QUANTITE, dans l'unite de la ligne : « (4,92 jours) » ; la part du mois payee, « (11,2 h sur les 128,8 h du
    /// mois) », « (5 jour(s) ouvré(s) à 1/21 du mois) », « (40 % du mois) » ; les heures d'une majoration, « …, 1 h ».
    quantite: Option<Imprime>,
}

/// Le libelle `libelle` sans ce qu'il dit a sa fin, et ce que cela compte (`ApresLeLibelle`) : entre parentheses, ou, pour
/// des heures majorees (`majorees`), apres une virgule ; des parentheses qui ne comptent rien de connu restent dans le
/// libelle, tel quel.
fn apres_le_libelle(libelle: &str, majorees: bool) -> (String, ApresLeLibelle) {
    if majorees {
        let heures = libelle.strip_suffix(" h").and_then(|t| t.rsplit_once(", ")).and_then(|(tete, n)| Some((tete.to_string(), lire_nombre(n)?)));
        if let Some((tete, n)) = heures {
            return (tete, ApresLeLibelle { heures: None, quantite: Some(n) });
        }
    }
    let lu = libelle.trim_end().strip_suffix(')').and_then(|t| t.rsplit_once(" (")).and_then(|(tete, dedans)| {
        // La majoration des heures et le ferie non paye se disent apres une virgule : ils ne changent pas le compte.
        let compte = match dedans.split_once(", ") {
            Some((compte, suite)) if suite.starts_with(MAJOREES_DE) || suite.starts_with(FERIE_DU) => compte,
            _ => dedans,
        };
        Some((tete.to_string(), compte_apres_le_libelle(compte)?))
    });
    match lu {
        Some(x) => x,
        None => (libelle.to_string(), ApresLeLibelle::default()),
    }
}

/// Ce que `compte`, entre parentheses apres un libelle, compte ; `None` : rien de connu.
fn compte_apres_le_libelle(compte: &str) -> Option<ApresLeLibelle> {
    let quantite = |q: Imprime| ApresLeLibelle { quantite: Some(q), heures: None };
    if let Some(part) = compte.strip_suffix(DU_MOIS) {
        if let Some(pourcent) = part.strip_suffix(" %") {
            return lire_nombre(pourcent)?.part_de(lire_nombre("100")?).map(quantite);
        }
        let (payees, du_mois) = match part.strip_suffix(" h").and_then(|p| p.split_once(H_SUR_LES)) {
            Some(heures) => heures,
            None => part.split_once(JOURS_OUVRES_A_UN_SUR)?,
        };
        return lire_nombre(payees)?.part_de(lire_nombre(du_mois)?).map(quantite);
    }
    if let Some(heures) = compte.strip_suffix(" h") {
        return Some(ApresLeLibelle { heures: Some(lire_nombre(heures)?.grandeur()), quantite: None });
    }
    let (n, unite) = compte.split_once(' ')?;
    ["jour", "semaine", "heure", "cachet", "service"].contains(&unite.trim_end_matches('s')).then_some(())?;
    lire_nombre(n).map(quantite)
}

/// Un libelle canonique est-il l'un de ces resumes, seul ou joint a un autre par « / » (« NET SOCIAL / NET A PAYER
/// AVANT IMPÔT ») ?
fn resume(canon: &str, liste: &[String]) -> bool {
    liste.iter().any(|x| x == canon) || canon.split(" / ").any(|p| liste.iter().any(|x| x == p))
}

fn texte_de(mots: &[&Mot]) -> String {
    mots.iter().map(|m| m.texte.as_str()).collect::<Vec<_>>().join(" ")
}

fn milieu(rang: &[&Mot]) -> Mesure {
    let somme = rang.iter().map(|m| m.cy()).sum::<Mesure>();
    // Un rang vide n'a pas de milieu : sa somme, nulle.
    match somme.part_sur(rang.len()) {
        Some(m) => m,
        None => somme,
    }
}

// --------------------------------------------------------------------------------------------- la table

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sorte {
    Texte,
    Compact,
    Date,
    Periode,
    Intervalles,
    Nombre,
    /// Un nombre d'heures, suivi ou non de son unite (« 151,67 h »).
    Heures,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Section {
    /// Au-dessus du tableau.
    Entete,
    /// Sous le net avant impot.
    Pied,
    Page,
}

/// Chaque mention : son type, ou elle se cherche, combien de rangs sa valeur peut couvrir, et si elle dit
/// l'employeur (elle suit alors son adresse). Le type est fixe ici : la table dit comment la mention s'annonce, pas ce
/// qu'elle est.
const MENTIONS: [(&str, Sorte, Section, usize, bool); 24] = [
    ("numero", Sorte::Texte, Section::Entete, 1, false),
    ("numero_objet", Sorte::Compact, Section::Entete, 1, false),
    ("spectacle", Sorte::Texte, Section::Entete, 1, false),
    ("analytique", Sorte::Texte, Section::Entete, 1, false),
    ("siret", Sorte::Compact, Section::Entete, 1, true),
    ("naf", Sorte::Texte, Section::Entete, 1, true),
    ("urssaf", Sorte::Compact, Section::Entete, 1, true),
    ("convention", Sorte::Texte, Section::Entete, 2, true),
    ("licence", Sorte::Texte, Section::Entete, 1, true),
    ("naissance", Sorte::Date, Section::Entete, 1, false),
    ("nir", Sorte::Compact, Section::Entete, 1, false),
    ("code", Sorte::Texte, Section::Entete, 1, false),
    ("emploi", Sorte::Texte, Section::Entete, 1, false),
    ("statut", Sorte::Texte, Section::Entete, 1, false),
    // L'abattement imprime, en pourcent : la deduction forfaitaire specifique que le bulletin a appliquee.
    ("abattement", Sorte::Nombre, Section::Entete, 1, false),
    ("conges_spectacles", Sorte::Compact, Section::Entete, 1, false),
    ("periode", Sorte::Periode, Section::Entete, 1, false),
    ("dates_travaillees", Sorte::Intervalles, Section::Entete, 12, false),
    // Le nombre d'heures de travail auquel le salaire se rapporte (R. 3243-1, 5°), quand l'en-tete l'imprime.
    ("duree_du_travail", Sorte::Heures, Section::Entete, 1, false),
    ("regle_le", Sorte::Date, Section::Page, 1, false),
    ("mode_reglement", Sorte::Texte, Section::Page, 1, false),
    ("contrat", Sorte::Texte, Section::Page, 1, false),
    ("net_a_payer", Sorte::Nombre, Section::Pied, 1, false),
    ("cout_employeur", Sorte::Nombre, Section::Pied, 1, false),
];

#[derive(Clone, Debug)]
struct Mention {
    nom: &'static str,
    sorte: Sorte,
    section: Section,
    rangs: usize,
    employeur: bool,
    libelles: Vec<Vec<String>>,
}

/// Ce qu'un en-tete de colonne annonce.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Genre {
    Base,
    Taux,
    Montant,
    Periode,
    Cumul,
}

/// La part qu'une colonne porte.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Salarie,
    Employeur,
}

/// Les mots des en-tetes, par ce qu'ils annoncent (`entetes` de la table).
#[derive(Clone, Debug, Default)]
struct Entetes {
    libelle: Vec<String>,
    base: Vec<String>,
    taux: Vec<String>,
    montant: Vec<String>,
    salarie: Vec<String>,
    employeur: Vec<String>,
    periode: Vec<String>,
    cumul: Vec<String>,
}

impl Entetes {
    fn tous(&self) -> impl Iterator<Item = &String> {
        [&self.libelle, &self.base, &self.taux, &self.montant, &self.salarie, &self.employeur, &self.periode, &self.cumul].into_iter().flatten()
    }

    /// Le genre et la part d'un en-tete, par ses jetons. Une part seule (« Salarié ») annonce un montant.
    fn lire(&self, jetons: &[String]) -> (Option<Genre>, Option<Part>) {
        let a = |l: &[String]| jetons.iter().any(|j| l.contains(j));
        let part = match (a(&self.salarie), a(&self.employeur)) {
            (true, false) => Some(Part::Salarie),
            (false, true) => Some(Part::Employeur),
            _ => None,
        };
        let genre = if a(&self.base) {
            Some(Genre::Base)
        } else if a(&self.taux) {
            Some(Genre::Taux)
        } else if a(&self.periode) {
            Some(Genre::Periode)
        } else if a(&self.cumul) {
            Some(Genre::Cumul)
        } else if a(&self.montant) || part.is_some() {
            Some(Genre::Montant)
        } else {
            None
        };
        (genre, part)
    }
}

/// Les libelles des rangs qui resument le tableau, canoniques.
#[derive(Clone, Debug, Default)]
struct Resumes {
    brut: Vec<String>,
    total: Vec<String>,
    net_social: Vec<String>,
    net_avant_impot: Vec<String>,
    pas: Vec<String>,
    net_imposable: Vec<String>,
}

/// Un libelle de ligne de paie que la table connait.
#[derive(Clone, Debug, PartialEq)]
pub struct LigneTable {
    /// Tel que la table l'ecrit.
    pub libelle: String,
    /// Canonique (`jetons`), pour comparer.
    canon: String,
    /// Le code du catalogue ; `None` : connu, sans rubrique sure.
    pub rubrique: Option<CodeDeRubrique>,
    /// Les heures d'une unite, quand le libelle les dit (« 4h ») et que la rubrique les fait saisir.
    pub heures: Option<HeuresParUnite>,
    /// La rubrique est hors de l'assiette (`soumis: false` du catalogue livre : un defraiement, un acompte) ; `false`
    /// aussi pour un code que le catalogue livre ne connait pas (les compteurs le refusent).
    pub non_soumise: bool,
    /// LA QUANTITE QUE LA LIGNE TAIT, quand son libelle seul la dit : sur un bulletin de PuppetPaie, un salaire mensuel
    /// sans rien apres lui paie un mois entier (`engagement::calcul::LigneBrut::designation`).
    quantite_tue: Option<Imprime>,
}

/// La table de lecture, verifiee a la lecture.
#[derive(Clone, Debug)]
pub struct Table {
    mentions: Vec<Mention>,
    entetes: Entetes,
    resumes: Resumes,
    /// Les titres de sections du tableau qui ne sont ni une famille ni une ligne, canoniques.
    titres: Vec<String>,
    /// Ce qui ouvre l'annexe d'un bulletin.
    annexe: Vec<Vec<String>>,
    /// (famille, titres canoniques).
    familles: Vec<(FamilleDeCotisation, Vec<String>)>,
    /// (cotisation, libelles canoniques) : la cotisation qu'une ligne imprimee est.
    cotisations: Vec<(RegroupementDeComparaison, Vec<String>)>,
    /// (cumul, libelles canoniques).
    cumuls: Vec<(NomDeCumul, Vec<String>)>,
    /// (nom, signature : les libelles qui doivent tous se trouver) : ceux de la table, et `PUPPETPAIE`.
    logiciels: Vec<(LogicielDUnBulletin, Vec<Vec<String>>)>,
    lignes: Vec<LigneTable>,
    /// Chaque rubrique du catalogue livre, sous chaque libelle que le bulletin de PuppetPaie imprime pour elle.
    du_catalogue: Vec<LigneTable>,
}

socle::donnee_livree! {
    /// LA TABLE TELLE QU'ELLE S'ECRIT (`bulletins-lecture-base.json`), lue en sa forme : une cle inconnue (une mention, un
    /// en-tete, un resume) ou qui manque la refuse en la nommant ; ses libelles se verifient ensuite (`Table::de`).
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TableEcrite {
        quoi: String,
        note: String,
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        mentions: Vec<(String, Libelles)>,
        entetes: EntetesEcrits,
        resumes: ResumesEcrits,
        titres: Libelles,
        annexe: Libelles,
        /// Chaque famille ecrite comme le bareme l'ecrit (`FamilleDeCotisation`), lue dans son type.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        familles: Vec<(FamilleDeCotisation, Libelles)>,
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        cotisations: Vec<(RegroupementDeComparaison, Libelles)>,
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        cumuls: Vec<(NomDeCumul, Libelles)>,
        /// La signature de chaque autre logiciel connu : les libelles qui doivent tous se trouver sur la page.
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        logiciels: Vec<(LogicielDUnBulletin, Libelles)>,
        #[serde(deserialize_with = "socle::forme::en_ordre")]
        lignes: Vec<(String, Option<LigneEcrite>)>,
    }
}

/// Un libelle, ou une liste de libelles.
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Libelles {
    Un(String),
    Plusieurs(Vec<String>),
}

socle::donnee_livree! {
    /// Les mots des en-tetes de colonnes, par ce qu'ils annoncent.
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct EntetesEcrits {
        libelle: Libelles,
        base: Libelles,
        taux: Libelles,
        montant: Libelles,
        salarie: Libelles,
        employeur: Libelles,
        periode: Libelles,
        cumul: Libelles,
    }
}

socle::donnee_livree! {
    /// Les libelles des rangs qui resument le tableau.
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ResumesEcrits {
        brut: Libelles,
        total: Libelles,
        net_social: Libelles,
        net_avant_impot: Libelles,
        pas: Libelles,
        net_imposable: Libelles,
    }
}

/// Ce que la table dit d'un libelle de ligne : sa rubrique, ou sa rubrique et les heures d'une unite (`null` : connu,
/// sans rubrique sure).
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum LigneEcrite {
    Rubrique(CodeDeRubrique),
    Detail(LigneDetaillee),
}

/// Une ligne d'un bulletin et les heures d'une de ses unites, que son libelle dit (« Service de répétition 4 heures ») :
/// celles qu'il ne dit pas se refusent (`lignes_de`).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LigneDetaillee {
    rubrique: CodeDeRubrique,
    #[serde(default, deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::option::deserialize")]
    heures: Option<HeuresParUnite>,
}

impl socle::valeur_de_texte::Regle for LigneEcrite {}

socle::designations!(Libelles, NomDeCumul);

/// LA TABLE LIVREE TELLE QU'ELLE S'ECRIT (`logiciel/donnees/bulletins-lecture-base.json`), rangée dans le programme, lue
/// une fois par processus.
fn ecrite() -> R<std::sync::Arc<TableEcrite>> {
    static CACHE: std::sync::OnceLock<std::sync::Arc<TableEcrite>> = std::sync::OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/bulletins-lecture-base.json"), socle::du_logiciel!("La table de lecture des bulletins ne se lit pas."), Ok)
}

/// LES TEXTES DE LA TABLE LIVREE, tels qu'ecrits : ses notes, ses libelles, ses signatures, les rubriques de ses lignes
/// (le vocabulaire que le masque des incidents garde : `import::incident`).
pub fn textes_de_la_table() -> R<Vec<String>> {
    let t = ecrite()?;
    let e = &t.entetes;
    let r = &t.resumes;
    let mut libelles: Vec<&Libelles> = vec![&e.libelle, &e.base, &e.taux, &e.montant, &e.salarie, &e.employeur, &e.periode, &e.cumul];
    libelles.extend([&r.brut, &r.total, &r.net_social, &r.net_avant_impot, &r.pas, &r.net_imposable, &t.titres, &t.annexe]);
    libelles.extend(t.mentions.iter().map(|(_, l)| l));
    libelles.extend(t.familles.iter().map(|(_, l)| l));
    libelles.extend(t.cotisations.iter().map(|(_, l)| l).chain(t.cumuls.iter().map(|(_, l)| l)));
    libelles.extend(t.logiciels.iter().map(|(_, s)| s));
    let mut out = vec![t.quoi.clone(), t.note.clone(), documents::bulletin::PLAFOND_DE_LA_PERIODE.to_string()];
    for l in libelles {
        match l {
            Libelles::Un(x) => out.push(x.clone()),
            Libelles::Plusieurs(v) => out.extend(v.iter().cloned()),
        }
    }
    for (_, l) in &t.lignes {
        match l {
            Some(LigneEcrite::Rubrique(r)) => out.push(r.to_string()),
            Some(LigneEcrite::Detail(d)) => out.push(d.rubrique.to_string()),
            None => {}
        }
    }
    Ok(out)
}

impl Libelles {
    /// Les jetons de chaque libelle : un libelle vide, ou aucun, se refuse.
    fn phrases(&self, ou: &str) -> R<Vec<Vec<String>>> {
        let liste: Vec<&String> = match self {
            Libelles::Un(t) => vec![t],
            Libelles::Plusieurs(l) => l.iter().collect(),
        };
        let mut sortie = Vec::new();
        for x in liste {
            let p = jetons(x);
            if p.is_empty() {
                return Err(socle::refus!("{} : un libellé vide", ou));
            }
            sortie.push(p);
        }
        if sortie.is_empty() {
            return Err(socle::refus!("{} : aucun libellé", ou));
        }
        Ok(sortie)
    }

    /// Les libelles canoniques.
    fn canoniques(&self, ou: &str) -> R<Vec<String>> {
        Ok(self.phrases(ou)?.into_iter().map(|p| p.join(" ")).collect())
    }

    /// Des mots seuls (un en-tete de colonne se lit mot a mot).
    fn mots_seuls(&self, ou: &str) -> R<Vec<String>> {
        let p = self.phrases(ou)?;
        if let Some(x) = p.iter().find(|x| x.len() != 1) {
            return Err(socle::refus!("{} : « {} » n'est pas un mot seul", ou, x.join(" ")));
        }
        Ok(p.into_iter().map(|mut x| x.remove(0)).collect())
    }
}

/// Des groupes de libelles : (cle, libelles canoniques).
fn groupes<K: Clone + std::fmt::Display>(g: &[(K, Libelles)], ou: &str) -> R<Vec<(K, Vec<String>)>> {
    g.iter().map(|(k, x)| Ok((k.clone(), x.canoniques(&format!("{}.{}", ou, k))?))).collect()
}

impl Table {
    /// La table livree (`logiciel/donnees/bulletins-lecture-base.json`).
    pub fn livree() -> R<Table> {
        Table::de(&*ecrite()?)
    }

    /// La table, verifiee : une mention inconnue, un libelle vide ou en double est un refus qui le nomme.
    fn de(t: &TableEcrite) -> R<Table> {
        let mut mentions = Vec::new();
        for (n, x) in &t.mentions {
            let &(nom, sorte, section, rangs, employeur) =
                MENTIONS.iter().find(|c| c.0 == n).ok_or_else(|| socle::refus!("mentions.{} : mention inconnue", n))?;
            mentions.push(Mention { nom, sorte, section, rangs, employeur, libelles: x.phrases(&format!("mentions.{}", n))? });
        }
        let e = &t.entetes;
        let entetes = Entetes {
            libelle: e.libelle.mots_seuls("entetes.libelle")?,
            base: e.base.mots_seuls("entetes.base")?,
            taux: e.taux.mots_seuls("entetes.taux")?,
            montant: e.montant.mots_seuls("entetes.montant")?,
            salarie: e.salarie.mots_seuls("entetes.salarie")?,
            employeur: e.employeur.mots_seuls("entetes.employeur")?,
            periode: e.periode.mots_seuls("entetes.periode")?,
            cumul: e.cumul.mots_seuls("entetes.cumul")?,
        };
        let r = &t.resumes;
        let resumes = Resumes {
            brut: r.brut.canoniques("resumes.brut")?,
            total: r.total.canoniques("resumes.total")?,
            net_social: r.net_social.canoniques("resumes.net_social")?,
            net_avant_impot: r.net_avant_impot.canoniques("resumes.net_avant_impot")?,
            pas: r.pas.canoniques("resumes.pas")?,
            net_imposable: r.net_imposable.canoniques("resumes.net_imposable")?,
        };
        let mut logiciels = t.logiciels.iter().map(|(k, x)| Ok((k.clone(), x.phrases(&format!("logiciels.{}", k))?))).collect::<R<Vec<_>>>()?;
        logiciels.push((PUPPETPAIE, vec![jetons(documents::bulletin::PLAFOND_DE_LA_PERIODE)]));
        let livrees = droit::catalogue::livrees()?;
        Ok(Table {
            mentions,
            entetes,
            resumes,
            titres: t.titres.canoniques("titres")?,
            annexe: t.annexe.phrases("annexe")?,
            familles: groupes(&t.familles, "familles")?,
            cotisations: groupes(&t.cotisations, "cotisations")?,
            cumuls: groupes(&t.cumuls, "cumuls")?,
            logiciels,
            lignes: lignes_de(&t.lignes, &livrees)?,
            du_catalogue: lignes_du_catalogue(&livrees)?,
        })
    }

    /// Les libelles de lignes de paie que la table connait, et leur rubrique.
    pub fn lignes(&self) -> &[LigneTable] {
        &self.lignes
    }

    /// LA LIGNE QUE LE LIBELLE IMPRIME `libelle` NOMME, au catalogue d'abord (le libelle que le bulletin de PuppetPaie
    /// imprime pour une rubrique), sinon dans la table : la lecture d'un contrat (`crate::contrat_lu`), qui imprime son
    /// travail avec les mots d'une ligne de paie (« 3 cachets de représentation »).
    pub fn ligne_nommee(&self, libelle: &str) -> Option<&LigneTable> {
        self.ligne(&canon(libelle), true)
    }

    /// LA LIGNE CONNUE DU LIBELLE CANONIQUE `canon` : sur une page dont les lignes se lisent au catalogue (`catalogue`),
    /// la rubrique qui l'imprime, sinon la table ; ailleurs, la table.
    fn ligne(&self, canon: &str, catalogue: bool) -> Option<&LigneTable> {
        let du_catalogue = if catalogue { self.du_catalogue.iter().find(|x| x.canon == canon) } else { None };
        du_catalogue.or_else(|| self.lignes.iter().find(|x| x.canon == canon))
    }

    /// La cotisation que la ligne de cotisation imprimee `libelle` est (`cotisations` de la table) ; `None` : un libelle
    /// que la table ne connait pas.
    pub fn cotisation(&self, libelle: &str) -> Option<&RegroupementDeComparaison> {
        let c = canon(libelle);
        self.cotisations.iter().find(|(_, l)| l.iter().any(|x| *x == c)).map(|(k, _)| k)
    }

    /// La famille (`familles` de la table) que le titre imprime `libelle` nomme ; `None` : un titre qu'elle ne connait pas.
    pub fn famille_nommee(&self, libelle: &str) -> Option<&FamilleDeCotisation> {
        self.famille(&canon(libelle))
    }

    fn famille(&self, libelle: &str) -> Option<&FamilleDeCotisation> {
        self.familles.iter().find(|(_, t)| t.iter().any(|x| x == libelle)).map(|(c, _)| c)
    }

    /// Un titre de famille commence-t-il par ce libelle (titre ecrit sur deux rangs) ?
    fn debut_de_famille(&self, libelle: &str) -> bool {
        let debut = format!("{} ", libelle);
        self.familles.iter().any(|(_, t)| t.iter().any(|x| x.starts_with(&debut)))
    }

    fn mention(&self, nom: &str) -> Option<&Mention> {
        self.mentions.iter().find(|m| m.nom == nom)
    }
}

/// LES LIGNES QUE LE BULLETIN DE PUPPETPAIE IMPRIME, une par libelle de chaque rubrique livree
/// (`engagement::calcul::libelles_au_bulletin`). Deux rubriques qui imprimeraient le meme libelle ne se distingueraient
/// pas a la lecture : le catalogue livre se refuse en le nommant.
fn lignes_du_catalogue(livrees: &[droit::catalogue::Rubrique]) -> R<Vec<LigneTable>> {
    let mut lignes: Vec<LigneTable> = Vec::new();
    for r in livrees {
        for libelle in engagement::calcul::libelles_au_bulletin(&r.libelle, r.unite) {
            let c = canon(&libelle);
            match lignes.iter().find(|x| x.canon == c) {
                Some(x) if x.rubrique.as_ref() == Some(&r.code) => continue,
                Some(x) => return Err(socle::refus!("« {} » est imprimé par deux rubriques du catalogue ({} et {}) : un bulletin ne dit pas laquelle", libelle, x.rubrique.iter().map(CodeDeRubrique::as_str).collect::<String>(), r.code)),
                None => lignes.push(LigneTable { libelle, canon: c, rubrique: Some(r.code.clone()), heures: None, non_soumise: !r.soumis, quantite_tue: if r.unite == droit::catalogue::Unite::Mois { lire_nombre("1") } else { None } }),
            }
        }
    }
    Ok(lignes)
}

fn lignes_de(l: &[(String, Option<LigneEcrite>)], livrees: &[droit::catalogue::Rubrique]) -> R<Vec<LigneTable>> {
    let hors_assiette = |code: &CodeDeRubrique| livrees.iter().any(|r| r.code == *code && !r.soumis);
    let mut lignes: Vec<LigneTable> = Vec::new();
    for (libelle, valeur) in l {
        let o = format!("lignes.{}", libelle);
        let (rubrique, heures) = match valeur {
            None => (None, None),
            Some(LigneEcrite::Rubrique(s)) => (Some(s.clone()), None),
            Some(LigneEcrite::Detail(d)) => match d.heures {
                Some(h) if h <= HeuresParUnite::ZERO => return Err(socle::echec::livree_dite(&FICHIER_TABLE, &format!("{}.heures", o), "table de lecture des bulletins")),
                h => (Some(d.rubrique.clone()), h),
            },
        };
        let c = canon(libelle);
        if lignes.iter().any(|x| x.canon == c) {
            return Err(socle::refus!("{} : libellé en double", o));
        }
        let non_soumise = rubrique.as_ref().is_some_and(hors_assiette);
        lignes.push(LigneTable { libelle: libelle.clone(), canon: c, rubrique, heures, non_soumise, quantite_tue: None });
    }
    Ok(lignes)
}

// --------------------------------------------------------------------------------------------- le bulletin lu

/// La faute d'une case imprimee, ecrite par sa phrase.
fn faute_ecrite<S: serde::Serializer>(f: &Option<Echec>, s: S) -> Result<S::Ok, S::Error> {
    match f {
        Some(e) => s.collect_str(e),
        None => s.serialize_none(),
    }
}

/// CE QU'UNE PAGE LUE DIT, telle qu'elle s'ecrit : les montants en textes exacts (`"1421.13"`), les dates en ISO,
/// l'absent en `null`.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Entreprise {
    /// La raison sociale (premier rang de son adresse) et le SIRET imprime, lu a la porte (`siret_imprime`).
    #[serde(flatten)]
    pub employeur: EmployeurLu,
    /// Ce qui refuse le SIRET imprime ; aucun : il ne l'est pas, ou il se lit.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "faute_ecrite")]
    pub faute_siret: Option<Echec>,
    pub adresse: Vec<String>,
    pub naf: Option<String>,
    pub urssaf: Option<String>,
    pub convention: Option<String>,
    pub licence: Option<String>,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Salarie {
    /// Le nom tel qu'il est ecrit (premier rang de son adresse).
    pub nom_complet: Option<String>,
    /// Son nom complet, deux mots en capitales, ne dit pas lequel est le nom (`separer_nom`) : le premier se propose, le compte
    /// rendu le demande (`reponse::FicheImportee::nom_a_confirmer`).
    #[serde(skip)]
    pub ordre_a_confirmer: bool,
    /// Le nom et les prenoms (`separer_nom`), la date de naissance, le NIR imprime, lu a la porte (`nir_imprime`).
    #[serde(flatten)]
    pub identite: IdentiteDeclaree,
    /// La cle du NIR, quand il l'imprime (alors verifiee).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cle_nir: Option<droit::fiche::CleNir>,
    /// Ce qui refuse le NIR imprime ; aucun : il ne l'est pas, ou il se lit.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "faute_ecrite")]
    pub faute_nir: Option<Echec>,
    pub adresse: Vec<String>,
    pub code: Option<String>,
    pub emploi: Option<String>,
    pub statut: Option<String>,
    pub conges_spectacles: Option<String>,
}

/// Une ligne de paie : soumise (imprimee avant le brut, d'une rubrique dans l'assiette) ou non (un defraiement, apres
/// les cotisations ou au-dessus du brut).
/// Sa quantite et son taux sont des nombres lus : leur unite est celle de la rubrique a laquelle l'import la rattache
/// (`engagement::ligne::PaiementDeLigne::imprime`).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct LignePaie {
    #[serde(serialize_with = "nombre_lu")]
    pub quantite: Option<socle::forme::Nombre>,
    pub libelle: String,
    #[serde(serialize_with = "nombre_lu")]
    pub taux: Option<socle::forme::Nombre>,
    /// DES HEURES MAJOREES : la part de leur taux horaire qu'elles paient en plus, en pourcent (« à 15,00 × 25 % » : 25 ;
    /// `engagement::ligne::PaiementDeLigne::HeuresMajorees`).
    #[serde(serialize_with = "nombre_lu", skip_serializing_if = "Option::is_none")]
    pub majoration: Option<socle::forme::Nombre>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub montant: Option<Montant>,
    pub soumis: bool,
    /// La rubrique du catalogue que la table donne a ce libelle ; `None` : libelle connu sans rubrique sure, ou absent
    /// de la table (alors signale).
    pub rubrique: Option<CodeDeRubrique>,
    /// Les heures d'une unite que le libelle dit (« 4h »), d'apres la table : pour une rubrique dont les heures se
    /// saisissent (un service de repetition).
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub heures: Option<HeuresParUnite>,
    /// LES HEURES DE TRAVAIL QUE LA LIGNE IMPRIME, toutes ensemble, telles qu'imprimees (« 2 services de répétition
    /// (8 h) » : 8 h ; C. trav. R. 3243-1, 5°).
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize", skip_serializing_if = "Option::is_none")]
    pub heures_imprimees: Option<Heures>,
}

impl LignePaie {
    /// CE QUE LA LIGNE PAIE, dans l'unite `unite` de sa rubrique (`engagement::ligne::PaiementDeLigne::imprime`) : sa
    /// quantite a son taux ; une ligne a l'heure qui n'imprime que ses heures (« (3 h) ») les a pour quantite.
    /// Des heures majorees, la part de leur taux qu'elles paient. `Ok(None)` : elle n'imprime pas l'un des deux. `Err` : des
    /// cachets a virgule.
    pub fn paiement(&self, unite: droit::catalogue::Unite) -> Result<Option<engagement::ligne::PaiementDeLigne>, String> {
        use engagement::ligne::PaiementDeLigne;
        if let Some(majorees) = self.heures_majorees() {
            return Ok(Some(majorees));
        }
        match (self.quantite, self.taux, self.heures_imprimees) {
            (Some(q), Some(t), _) => PaiementDeLigne::imprime(unite, q, t).map(Some),
            (None, Some(t), Some(h)) if unite == droit::catalogue::Unite::Heure => Ok(Some(PaiementDeLigne::Heures(h, t.grandeur()))),
            _ => Ok(None),
        }
    }

    /// Ce que paient des heures majorees (`majoration`) ; `None` : une autre ligne, ou elle ne dit pas tout.
    fn heures_majorees(&self) -> Option<engagement::ligne::PaiementDeLigne> {
        let (heures, taux, part) = (self.quantite?, self.taux?, self.majoration?);
        Some(engagement::ligne::PaiementDeLigne::HeuresMajorees(heures.grandeur(), taux.grandeur(), part.grandeur::<socle::grandeurs::Taux>().en_coefficient()))
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Cotisation {
    /// La famille (`familles` de la table) sous laquelle la ligne est ecrite.
    pub famille: Option<FamilleDeCotisation>,
    pub libelle: String,
    /// LA COTISATION QUE LA LIGNE EST, dans les mots du moteur (`cotisations` de la table, par son libelle : l'identifiant
    /// du bareme, ou le grain auquel le modele de l'arrete du 25/02/2016 regroupe plusieurs lignes) ; `None` : un libelle
    /// que la table ne connait pas, garde tel quel et non qualifie.
    pub cotisation: Option<RegroupementDeComparaison>,
    /// La base imprimee, un nombre lu : des euros, ou des heures (la deduction des heures supplementaires), ce que sa
    /// cotisation dit (`engagement::calcul::BaseDeCotisation::imprimee`).
    #[serde(serialize_with = "nombre_lu")]
    pub base: Option<socle::forme::Nombre>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub taux_employeur: Option<Taux>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub montant_employeur: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub taux_salarie: Option<Taux>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub montant_salarie: Option<Montant>,
    /// Ecrite apres le total des cotisations (une famille facultative) : hors de ce total.
    pub hors_total: bool,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Pas {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub base: Option<Montant>,
    pub taux: Option<droit::pas::TauxDePas>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub montant: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub cumul: Option<Montant>,
}

/// LE TAUX DE PAS QU'UN BULLETIN IMPRIME (« 5,500 », « 5,5 ») : le taux de la norme qu'il dit, ses deux decimales ecrites
/// (`TauxDePas::du_taux`) ; `None` : un nombre qui n'en est pas un (plus de deux chiffres, des decimales non nulles au-dela
/// du centieme), que `avertissements` signale : la case ne se lit pas, on le dit (AGENTS, regle 1).
fn taux_de_pas(lu: Taux, avertissements: &mut Vec<Avertissement>) -> Option<droit::pas::TauxDePas> {
    let taux = droit::pas::TauxDePas::du_taux(socle::grandeurs::courte(lu));
    if taux.is_none() {
        avertissements.push(Avertissement::Lecture(format!(
            "taux de PAS « {} » : un taux de PAS a un ou deux chiffres et deux décimales au plus (S21.G00.50.006), il n'est pas repris",
            tel_que_lu(lu)
        )));
    }
    taux
}

/// LE NOM D'UN CUMUL QU'UN BULLETIN IMPRIME : la liste fermee des cles `cumuls` de `bulletins-lecture-base.json`, lue
/// par serde ; un nom inconnu refuse la table. Il dit la sorte du cumul (`Cumul::lu`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NomDeCumul {
    Cachets,
    Jours,
    Heures,
    Brut,
    Plafond,
    CoutEmployeur,
    NetImposable,
    Pas,
}

impl std::fmt::Display for NomDeCumul {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NomDeCumul::Cachets => "cachets",
            NomDeCumul::Jours => "jours",
            NomDeCumul::Heures => "heures",
            NomDeCumul::Brut => "brut",
            NomDeCumul::Plafond => "plafond",
            NomDeCumul::CoutEmployeur => "cout_employeur",
            NomDeCumul::NetImposable => "net_imposable",
            NomDeCumul::Pas => "pas",
        })
    }
}

/// UN RANG DE LA GRILLE DES CUMULS, ses deux colonnes (« Période », « Cumul ») lues en leur grandeur a la lecture de la
/// page, par le nom que la table donne au rang (`NomDeCumul`) : `cachets`, `jours`, `heures` en leur quantite ; un autre
/// rang (`brut`, `plafond`, `cout_employeur`...) en euros. Il s'ecrit comme ses colonnes, `{"periode": …, "cumul": …}`.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(untagged)]
pub enum Cumul {
    Cachets(Colonnes<Cachets>),
    Jours(Colonnes<Jours>),
    Heures(Colonnes<Heures>),
    Euros(ColonnesEnEuros),
}

/// Les deux colonnes d'un rang de cumul de quantite, chacune quand la page l'imprime, ecrites telles que lues.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(bound = "")]
pub struct Colonnes<G: Grandeur> {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub periode: Option<G>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub cumul: Option<G>,
}

/// Les deux colonnes d'un rang de cumul en euros.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ColonnesEnEuros {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub periode: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub cumul: Option<Montant>,
}

impl Cumul {
    /// Le rang `nom` de la table, ses colonnes `periode` et `cumul` telles que la page les imprime : la porte de leur
    /// lecture, ou chaque nombre prend sa grandeur. Des cachets a virgule ne sont pas un nombre de cachets : la page ne se
    /// lit pas, et le refus le dit (`socle::forme::Nombre::cachets`).
    fn lu(nom: NomDeCumul, periode: Option<Imprime>, cumul: Option<Imprime>) -> Result<Cumul, Refus> {
        Ok(match nom {
            NomDeCumul::Cachets => {
                let [periode, cumul] = [periode, cumul].map(|n| n.map(Imprime::cachets).transpose().map_err(|e| Refus::Incomplet(format!("le cumul « {} » ne se lit pas : {}", nom, e))));
                Cumul::Cachets(Colonnes { periode: periode?, cumul: cumul? })
            }
            NomDeCumul::Jours => Cumul::Jours(Colonnes { periode: periode.map(Imprime::grandeur), cumul: cumul.map(Imprime::grandeur) }),
            NomDeCumul::Heures => Cumul::Heures(Colonnes { periode: periode.map(Imprime::grandeur), cumul: cumul.map(Imprime::grandeur) }),
            NomDeCumul::Brut | NomDeCumul::Plafond | NomDeCumul::CoutEmployeur | NomDeCumul::NetImposable | NomDeCumul::Pas => {
                Cumul::Euros(ColonnesEnEuros { periode: periode.map(en_euros), cumul: cumul.map(en_euros) })
            }
        })
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct BulletinLu {
    /// Le logiciel que sa signature nomme (`logiciels` de la table) ; `None` : un autre.
    pub logiciel: Option<LogicielDUnBulletin>,
    pub numero: Option<String>,
    pub entreprise: Entreprise,
    pub salarie: Salarie,
    pub numero_objet: Option<String>,
    /// Le titre du spectacle.
    pub spectacle: Option<String>,
    /// Le code analytique.
    pub analytique: Option<String>,
    /// Le numero du contrat, quand le bulletin l'imprime.
    pub contrat: Option<String>,
    /// La periode que le bulletin paie (R. 3243-1, 5°).
    pub periode: Periode,
    /// Les intervalles « du ... au ... » des dates travaillees, tels qu'ecrits.
    pub dates_travaillees: Vec<Periode>,
    /// Les memes, jour par jour.
    pub jours_travailles: Vec<Jour>,
    /// Le nombre d'heures de travail auquel le salaire se rapporte (R. 3243-1, 5°), quand l'en-tete l'imprime
    /// (« Durée du travail : 151,67 h ») ; une ligne en heures imprime les siennes dans le tableau.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub duree_du_travail: Option<Heures>,
    /// L'abattement que l'en-tete imprime (« Abattement : 21 »), en pourcent : la deduction forfaitaire specifique
    /// appliquee (`engagement::importe::PaieVersee::abattement`).
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub abattement: Option<socle::grandeurs::Taux>,
    pub lignes: Vec<LignePaie>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    pub brut: Montant,
    pub cotisations: Vec<Cotisation>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub total_employeur: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub total_salarie: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub net_social: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub net_avant_impot: Option<Montant>,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub net_imposable: Option<Montant>,
    pub pas: Option<Pas>,
    /// La somme versee (R. 3243-1, 10°) : une page d'un PDF la porte toujours (sans elle, elle ne se lit pas) ; aucune :
    /// une page lue sur une image ou elle ne se reconnait pas (`lire_sur_image` : les droits ne la lisent pas).
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub net_a_payer: Option<Montant>,
    /// « Total verse par l'employeur ».
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub cout_employeur: Option<Montant>,
    pub regle_le: Option<Jour>,
    pub mode_reglement: Option<String>,
    /// Les cumuls, dans l'ordre de la page : `cachets`, `jours`, `heures`, `brut`, `plafond`, `cout_employeur`...
    #[serde(serialize_with = "socle::ecriture::en_ordre")]
    pub cumuls: Vec<(NomDeCumul, Cumul)>,
    pub avertissements: Vec<Avertissement>,
}

/// CE QU'UN BULLETIN LU SIGNALE SANS ETRE REFUSE : la page se contredit (`controler`), un libelle de ligne est absent de
/// la table (`Refus::LibelleInconnu`), ou une autre faute de lecture. Il s'ecrit par sa phrase (`texte`).
#[derive(Clone, Debug, PartialEq)]
pub enum Avertissement {
    /// Ce qui se contredit, sans le mot « incohérent » qui le precede a l'ecrit.
    Incoherence(String),
    /// Le libelle absent de la table.
    LibelleInconnu(String),
    /// Un nombre du tableau qui ne tombe pas dans une seule colonne d'une ligne : deux nombres dans une colonne, un
    /// nombre hors des colonnes, ou sans libelle a sa hauteur.
    Colonne(String),
    Lecture(String),
}

impl Avertissement {
    /// Sa phrase.
    pub fn texte(&self) -> String {
        match self {
            Avertissement::Incoherence(d) => Refus::Incoherent(d.clone()).message(),
            Avertissement::LibelleInconnu(l) => Refus::LibelleInconnu(l.clone()).message(),
            Avertissement::Colonne(t) | Avertissement::Lecture(t) => t.clone(),
        }
    }

}

impl serde::Serialize for Avertissement {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.texte())
    }
}

/// Pourquoi une page n'est pas un bulletin lu.
#[derive(Clone, Debug, PartialEq)]
pub enum Refus {
    /// Aucun mot : lettres en traces ou page scannee (pas d'OCR). Le detail dit ce que la fabrique a vu.
    SansTexte(String),
    /// Le rang d'en-tetes du tableau ne se trouve pas : le detail dit ce qui manquait.
    SansEntetes(String),
    /// La page se lit de deux facons : le detail dit lesquelles.
    Ambigu(String),
    /// L'annexe d'un bulletin, qui en detaille les cotisations : rien a reprendre.
    Annexe,
    /// Un libelle de ligne de paie absent de la table. Il n'est que SIGNALE (son message va dans les avertissements) :
    /// la ligne est gardee telle quelle, la page lue.
    LibelleInconnu(String),
    /// Une mention qui identifie le bulletin ne se lit pas (salarie, periode, brut, net a payer), ou une case lue porte
    /// un caractere que rien ne dit (ISO 32000-1, 9.10.2 : le detail nomme la page, la police, le code et la case).
    Incomplet(String),
    /// La page se contredit au point de ne pas se lire.
    Incoherent(String),
}

impl Refus {
    pub fn code(&self) -> crate::reponse::Sort {
        use crate::reponse::Sort;
        match self {
            Refus::SansTexte(_) => Sort::SansTexte,
            Refus::SansEntetes(_) => Sort::SansEntetes,
            Refus::Ambigu(_) => Sort::Ambigu,
            Refus::Annexe => Sort::Annexe,
            Refus::LibelleInconnu(_) => Sort::LibelleInconnu,
            Refus::Incomplet(_) => Sort::Incomplet,
            Refus::Incoherent(_) => Sort::Incoherent,
        }
    }

    pub fn message(&self) -> String {
        match self {
            Refus::SansTexte(d) if d.is_empty() => "sans texte".into(),
            Refus::SansTexte(d) => format!("sans texte : {}", d),
            Refus::SansEntetes(d) => format!("sans en-têtes : {}", d),
            Refus::Ambigu(d) => format!("ambigu : {}", d),
            Refus::Annexe => "annexe d'un bulletin : le détail de ses cotisations, rien à reprendre".into(),
            Refus::LibelleInconnu(l) => format!("libellé inconnu : « {} »", l),
            Refus::Incomplet(d) => format!("incomplet : {}", d),
            Refus::Incoherent(d) => format!("incohérent : {}", d),
        }
    }

    /// La raison seule, sans le sort : le compte rendu de l'import montre le sort en pastille, à côté.
    pub fn raison(&self) -> String {
        match self {
            Refus::SansTexte(d) if d.is_empty() => "aucun mot sur la page".into(),
            Refus::SansTexte(d) | Refus::SansEntetes(d) | Refus::Ambigu(d) | Refus::Incomplet(d) | Refus::Incoherent(d) => {
                d.clone()
            }
            Refus::Annexe => "le détail des cotisations d'un bulletin : rien à reprendre".into(),
            Refus::LibelleInconnu(l) => format!("« {} » n'est pas dans la table de lecture", l),
        }
    }
}

/// Une page lue : un bulletin, ou le refus qui dit pourquoi pas.
#[derive(Clone, Debug)]
pub struct Lecture {
    /// La page dans le PDF, a partir de 1.
    pub page: usize,
    pub resultat: Result<BulletinLu, Refus>,
}

// --------------------------------------------------------------------------------------------- la lecture

/// `lire(chemin)` : chaque page du PDF, lue avec la table livree. Une erreur : le PDF ne s'ouvre pas, ou la table
/// ne se lit pas.
pub fn lire(chemin: &Path) -> R<Vec<Lecture>> {
    lire_avec(chemin, &Table::livree()?)
}

/// La meme, avec une table donnee.
pub fn lire_avec(chemin: &Path, table: &Table) -> R<Vec<Lecture>> {
    let r = crate::releve::du_pdf(chemin).map_err(crate::releve::Refus::en_echec)?;
    let avertissements = &r.avertissements;
    Ok(r.releve
        .pages
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let prefixe = format!("page {} : ", i + 1);
            let signale: Vec<&str> = avertissements.iter().filter_map(|a| a.strip_prefix(&prefixe)).collect();
            let resultat = lire_page(p, i + 1, &signale, table, Support::Pdf);
            Lecture { page: i + 1, resultat }
        })
        .collect())
}

/// La largeur d'une page A4 en points (ISO 216 : 210 mm ; 595,28 points de 1/72 de pouce).
const LARGEUR_A4: Mesure = mesure!("595.28");

/// Ce dont s'elargit, de chaque cote, la boite d'un mot reconnu sur une image, en part de sa hauteur (`lire_sur_image`).
const CHASSE: Mesure = mesure!("0.1");

/// UN MOT RECONNU SUR UNE IMAGE (un scan, une photo d'une page) : son texte, et sa boite en pixels (x0, y0, x1, y1,
/// origine en haut a gauche, y vers le bas, comme le releve d'un PDF).
pub struct MotSurImage<'a> {
    pub texte: &'a str,
    pub boite: [u32; 4],
}

/// Un mot reconnu sur une image qui a une lettre ou un chiffre : ce qui n'en a pas (un trait du tableau, un point de
/// poussiere) n'est pas un mot.
pub(crate) fn a_une_lettre_ou_un_chiffre(texte: &str) -> bool {
    texte.chars().any(char::is_alphanumeric)
}

/// `mots_de_l_image(mots, est_un_mot)` : LES MOTS RECONNUS SUR UNE PAGE EN IMAGE, tels qu'on les lit (la porte image des
/// bulletins, `lire_sur_image`, et celle des contrats, `contrat_lu::LecteurDeContrats::lire_sur_image`), dans l'ordre
/// de la reconnaissance : leur texte et leur boite en pixels. Ce que `est_un_mot` ne dit pas un mot s'en va.
/// Deux mots d'une page ne se recouvrent pas : ce que la reconnaissance lit dans un autre mot (l'accent de « libellé »
/// lu « AE ») n'en est pas un ; il s'en va, quand l'autre couvre plus de la moitie de sa boite et fait plus du double de
/// sa hauteur.
/// Un nombre a virgule que la reconnaissance coupe a sa virgule (« 130, » puis « 00 », la virgule laissant un blanc) se
/// recolle : un nombre imprime ne finit pas par sa virgule, ses decimales la suivent sur le meme rang, a moins d'une
/// hauteur de lettre.
pub(crate) fn mots_de_l_image(mots: &[MotSurImage<'_>], est_un_mot: fn(&str) -> bool) -> Vec<(String, [u32; 4])> {
    let hauteur_de = |b: &[u32; 4]| u64::from(b[3].saturating_sub(b[1]));
    let aire = |b: &[u32; 4]| u64::from(b[2].saturating_sub(b[0])) * hauteur_de(b);
    let commune = |a: &[u32; 4], b: &[u32; 4]| u64::from(a[2].min(b[2]).saturating_sub(a[0].max(b[0]))) * u64::from(a[3].min(b[3]).saturating_sub(a[1].max(b[1])));
    let lisibles: Vec<&MotSurImage<'_>> = mots.iter().filter(|m| est_un_mot(m.texte)).collect();
    let dans_un_autre = |i: usize| {
        let m = lisibles[i];
        lisibles.iter().enumerate().any(|(k, x)| k != i && hauteur_de(&x.boite) > 2 * hauteur_de(&m.boite) && 2 * commune(&x.boite, &m.boite) > aire(&m.boite))
    };
    let mut recolles: Vec<(String, [u32; 4])> = Vec::new();
    for m in (0..lisibles.len()).filter(|&i| !dans_un_autre(i)).map(|i| lisibles[i]) {
        let texte = m.texte.trim();
        if let Some((t, b)) = recolles.last_mut() {
            let coupe = t.ends_with(',') && t.chars().rev().nth(1).is_some_and(|c| c.is_ascii_digit());
            let decimales = !texte.is_empty() && texte.chars().all(|c| c.is_ascii_digit());
            let hauteur = b[3].saturating_sub(b[1]);
            let meme_rang = m.boite[1] < b[3] && b[1] < m.boite[3];
            if coupe && decimales && meme_rang && m.boite[0] >= b[2] && m.boite[0] - b[2] <= hauteur {
                t.push_str(texte);
                *b = [b[0], b[1].min(m.boite[1]), m.boite[2], b[3].max(m.boite[3])];
                continue;
            }
        }
        recolles.push((texte.to_string(), m.boite));
    }
    recolles
}

/// `lire_sur_image(largeur, hauteur, mots, numero, table)` : la page numero `numero`, une image de `largeur` sur `hauteur`
/// pixels dont on a reconnu les mots (par OCR, hors du moteur), lue comme une page d'un PDF. Les pixels se ramenent a des
/// points en prenant la largeur de l'image pour celle d'une page A4, sans deformer la page : les distances que la lecture
/// mesure (l'ecart des mots d'un libelle, la place des colonnes) sont en points.
pub fn lire_sur_image(largeur: u32, hauteur: u32, mots: &[MotSurImage<'_>], numero: usize, table: &Table) -> Result<BulletinLu, Refus> {
    let px = |n: u32| Mesure::par_son_texte(n);
    let Some(l) = px(largeur).filter(|l| !l.est_nulle()) else {
        return Err(Refus::SansTexte(format!("une image de {} sur {} pixels", largeur, hauteur)));
    };
    let en_points = |n: u32| px(n).and_then(|n| n.fois_rapport(LARGEUR_A4, l));
    let Some(h) = en_points(hauteur) else {
        return Err(Refus::SansTexte(format!("une image de {} sur {} pixels", largeur, hauteur)));
    };
    // La boite d'un mot reconnu serre l'encre des lettres, quand celle d'un mot d'un PDF va d'un bord a l'autre de leurs
    // chasses : elle s'elargit, de chaque cote, d'un dixieme de sa hauteur (`CHASSE`), pour que les ecarts entre les
    // mots soient ceux que la lecture mesure sur un PDF.
    let mots: Option<Vec<crate::releve::MotReleve>> = mots_de_l_image(mots, a_une_lettre_ou_un_chiffre)
        .into_iter()
        .enumerate()
        .map(|(ligne, (texte, boite))| {
            let [x0, y0, x1, y1] = boite.map(en_points);
            let (x0, y0, x1, y1) = (x0?, y0?, x1?, y1?);
            let chasse = (y1 - y0).fois_rapport(CHASSE, Mesure::UN)?;
            Some(crate::releve::MotReleve { texte, rect: crate::releve::Rect::Boite([x0 - chasse, y0, x1 + chasse, y1]), ligne })
        })
        .collect();
    let Some(mots) = mots else {
        return Err(Refus::SansTexte(format!("une image de {} sur {} pixels dont les mots ne se placent pas", largeur, hauteur)));
    };
    let page = crate::releve::PageRelevee {
        largeur: LARGEUR_A4,
        hauteur: h,
        rotation: fabrique_pdf::inspection::Rotation::Aucune,
        polices: Vec::new(),
        images: Vec::new(),
        traits: Vec::new(),
        mots,
        inconnus: Vec::new(),
    };
    lire_page(&page, numero, &[], table, Support::Image)
}

/// CE QU'EST LA PAGE LUE : la page d'un PDF, ou une image (un scan, une photo) dont on a reconnu les mots
/// (`lire_sur_image`). Sur une image, la somme versee peut ne pas se reconnaitre sans que la page cesse de se lire : les
/// droits ne la lisent pas (`ce_qu_une_image_dit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Support {
    Pdf,
    Image,
}

fn mots_de(p: &crate::releve::PageRelevee) -> Vec<Mot> {
    let mut mots: Vec<Mot> = Vec::new();
    for m in &p.mots {
        let texte = m.texte.clone();
        if texte.is_empty() {
            continue;
        }
        let [x0, y0, x1, y1] = m.rect.connue();
        // Un meme mot ecrit deux fois au meme endroit (des cumuls imprimes en double) ne compte qu'une fois.
        let double = mots.iter().any(|x| x.texte == texte && (x.x0 - x0).abs() < mesure!("0.05") && (x.y0 - y0).abs() < mesure!("0.05"));
        if !double {
            mots.push(Mot { jetons: jetons(&texte), texte, x0, y0, x1, y1 });
        }
    }
    mots
}

fn lire_page(p: &crate::releve::PageRelevee, numero: usize, signale: &[&str], table: &Table, support: Support) -> Result<BulletinLu, Refus> {
    let mots = mots_de(p);
    let inconnus = p.inconnus.iter().map(|u| (u.rect.connue(), u.clone())).map(|([x0, y0, x1, y1], u)| (Boite { x0, y0, x1, y1 }, u)).collect();
    if mots.is_empty() {
        let mut detail = format!("aucun mot ({} police(s), {} image(s), {} trait(s))", p.polices.len(), p.images.len(), p.traits.len());
        if !signale.is_empty() {
            detail.push_str(&format!(" ; la fabrique a signale : {}", signale.join(" ; ")));
        }
        return Err(Refus::SansTexte(detail));
    }
    let page = Page::nouvelle(mots);
    if table.annexe.iter().any(|a| page.present(a)) {
        return Err(Refus::Annexe);
    }
    let logiciel = table.logiciels.iter().find(|(_, s)| s.iter().all(|x| page.present(x))).map(|(n, _)| n.clone());
    let au_catalogue = logiciel == Some(PUPPETPAIE);
    let debuts = (0..page.mots.len())
        .map(|i| table.mentions.iter().position(|m| page.libelle_en(i, &m.libelles).is_some()))
        .collect();
    let mut l = Lecteur { t: table, page, numero, support, inconnus, debuts, pris: Vec::new(), avertissements: Vec::new(), au_catalogue };
    l.lire(logiciel)
}

/// Une valeur de mention, lue.
#[derive(Clone, Debug)]
enum Valeur {
    Texte(String),
    Date(Jour),
    Periode(Periode),
    Intervalles(Vec<Periode>),
    Nombre(Imprime),
}

/// Une colonne de tableau : ce que son en-tete annonce, et sa boite.
#[derive(Clone, Debug)]
struct Colonne {
    genre: Genre,
    part: Option<Part>,
    boite: Boite,
    texte: String,
}

/// Les colonnes, de gauche a droite par leur bord droit : un nombre aligne a droite va a la premiere dont le bord
/// droit (plus `COLONNE_MARGE`) le couvre.
fn colonne_de<'c>(cols: &'c [Colonne], n: &Nombre) -> Option<&'c Colonne> {
    cols.iter().find(|c| n.boite.x1 <= c.boite.x1 + COLONNE_MARGE)
}

fn trier_colonnes(cols: &mut [Colonne]) {
    cols.sort_by(|a, b| a.boite.x1.cmp(&b.boite.x1));
}

/// Les en-tetes de colonnes d'un ensemble de mots : les mots voisins d'un rang s'unissent (« Part Employeur »), puis
/// ceux de rangs differents qui se chevauchent (« Taux » sur « salarial »).
fn etiquettes(mots: &[&Mot], e: &Entetes) -> Vec<(Boite, Vec<String>, String)> {
    let part_dans = |j: &[String]| j.iter().any(|x| e.salarie.contains(x) || e.employeur.contains(x));
    let mut sortie: Vec<(Boite, Vec<String>, String)> = Vec::new();
    for rang in en_rangs(mots.to_vec()) {
        let mut du_rang: Vec<(Boite, Vec<String>, String)> = Vec::new();
        for m in rang {
            match du_rang.last_mut() {
                Some((b, j, t)) if m.x0 - b.x1 <= ENTETE_MOTS => {
                    *b = b.union(m);
                    j.extend(m.jetons.iter().cloned());
                    t.push(' ');
                    t.push_str(&m.texte);
                }
                _ => du_rang.push((Boite::de(m), m.jetons.clone(), m.texte.clone())),
            }
        }
        // Un en-tete de part du dessus qui en titre plusieurs de ce rang les groupe (« Part Employeur » sur « Taux
        // Montant ») : chacun prend ses mots, et il s'efface. Les colonnes etant alignees a droite, un en-tete du
        // dessous va au premier en-tete de part dont le bord droit (plus `GROUPE_MARGE`) le couvre, s'il atteint son
        // bord gauche (moins `GROUPE_MARGE`) : un en-tete qui finit avant lui est sous une autre colonne (« Taux
        // salarial », « Part salarié » a gauche de « Part employeur » ecrit sur un rang). Sinon, un en-tete qui en
        // chevauche un du dessus est le meme, ecrit sur deux rangs (« Taux » sur « salarial »).
        let chevauche = |a: &Boite, b: &Boite| a.x0 < b.x1 && b.x0 < a.x1;
        let mut parts: Vec<usize> = (0..sortie.len()).filter(|&k| part_dans(&sortie[k].1)).collect();
        parts.sort_by(|&a, &b| sortie[a].0.x1.cmp(&sortie[b].0.x1));
        let titre: Vec<Option<usize>> =
            du_rang.iter().map(|e| parts.iter().copied().find(|&k| e.0.x1 <= sortie[k].0.x1 + GROUPE_MARGE).filter(|&k| e.0.x1 + GROUPE_MARGE > sortie[k].0.x0)).collect();
        let groupes: Vec<usize> = parts.iter().copied().filter(|&k| titre.iter().filter(|t| **t == Some(k)).count() >= 2).collect();
        let mut enfants: Vec<bool> = vec![false; du_rang.len()];
        for (i, e) in du_rang.iter_mut().enumerate() {
            if let Some(k) = titre[i].filter(|k| groupes.contains(k)) {
                e.1.extend(sortie[k].1.iter().cloned());
                enfants[i] = true;
            }
        }
        let mut k = 0;
        sortie.retain(|_| {
            k += 1;
            !groupes.contains(&(k - 1))
        });
        for (e, enfant) in du_rang.into_iter().zip(enfants) {
            match sortie.iter_mut().find(|(b, _, _)| !enfant && chevauche(b, &e.0)) {
                Some((b, j, t)) => {
                    *b = b.unir(e.0);
                    j.extend(e.1);
                    t.push(' ');
                    t.push_str(&e.2);
                }
                None => sortie.push(e),
            }
        }
    }
    sortie.sort_by(|a, b| a.0.x0.cmp(&b.0.x0));
    sortie
}

/// Le rang d'en-tetes du tableau : ses colonnes, et les bornes verticales de ses rangs.
struct Tableau {
    colonnes: Vec<Colonne>,
    haut: Mesure,
    bas: Mesure,
}

/// Un morceau d'un rang de l'en-tete : des mots qui se suivent.
struct Morceau<'a> {
    mots: Vec<&'a Mot>,
    /// Commence par le libelle d'une mention, ou porte la valeur d'une mention : il coupe un bloc d'adresse.
    mention: Option<usize>,
    coupe: bool,
}

impl Morceau<'_> {
    fn x0(&self) -> Mesure {
        self.mots[0].x0
    }
    fn cy(&self) -> Mesure {
        milieu(&self.mots)
    }
    fn lignes(&self) -> Vec<String> {
        texte_de(&self.mots).split(" — ").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    }
}

/// Une ligne d'adresse « 99999 Commune ».
fn code_postal(ligne: &str) -> bool {
    ligne.split_once(' ').is_some_and(|(cp, r)| cp.len() == 5 && cp.chars().all(|c| c.is_ascii_digit()) && !r.trim().is_empty())
}

/// Un bloc d'adresse : le nom au premier rang, l'adresse ensuite.
struct Bloc {
    lignes: Vec<String>,
    employeur: bool,
    /// La boite de ses mots.
    zone: Boite,
}

struct Lecteur<'a> {
    t: &'a Table,
    page: Page,
    /// Le numero de la page dans le PDF, a partir de 1.
    numero: usize,
    support: Support,
    /// Les caracteres que rien ne dit, chacun avec sa boite : une case qui en porte un ne se lit pas.
    inconnus: Vec<(Boite, crate::releve::InconnuReleve)>,
    /// Pour chaque mot, la mention dont un libelle commence la.
    debuts: Vec<Option<usize>>,
    /// Les mots pris par la valeur d'une mention.
    pris: Vec<usize>,
    avertissements: Vec<Avertissement>,
    /// Les lignes de la page se lisent-elles d'abord au catalogue (elle est de `PUPPETPAIE`) ?
    au_catalogue: bool,
}

/// Un rang du corps : son libelle et ses nombres, chacun avec sa colonne.
struct RangCorps {
    libelle: String,
    /// La quantite en tete du libelle, et le libelle sans elle (une ligne de paie : « 2 Cachets isolés »).
    quantite: Option<(Imprime, String)>,
    nombres: Vec<(Option<(Genre, Option<Part>)>, Imprime)>,
    cy: Mesure,
}

/// LES RANGS `rangs` D'UN BULLETIN DE PUPPETPAIE, chaque ligne de paie sur un seul : au-dessus du brut (`brut`), toute
/// ligne imprime son montant (`documents::bulletin`), et un rang sans nombre est la suite du libelle qui passe a la
/// ligne (« Salaire mensuel de base (12 jour(s) ouvré(s) à 1/21 du mois) à 2 000,00 — », puis « MONTANT BRUT »).
fn recolles(rangs: Vec<RangCorps>, brut: &[String]) -> Vec<RangCorps> {
    let mut sortie: Vec<RangCorps> = Vec::new();
    let mut avant_le_brut = true;
    for r in rangs {
        match sortie.last_mut() {
            Some(ligne) if avant_le_brut && r.nombres.is_empty() => {
                ligne.libelle = format!("{} {}", ligne.libelle, r.libelle);
                if let Some((_, reste)) = &mut ligne.quantite {
                    *reste = format!("{} {}", reste, r.libelle);
                }
            }
            _ => sortie.push(r),
        }
        avant_le_brut = avant_le_brut && !sortie.last().is_some_and(|l| resume(&canon(&l.libelle), brut) || brut.iter().any(|b| canon(&l.libelle).ends_with(&format!(" {}", b))));
    }
    sortie
}

impl RangCorps {
    fn colonne(&self, g: Genre, p: Option<Part>) -> Option<Imprime> {
        self.nombres.iter().find(|(c, _)| *c == Some((g, p))).map(|(_, v)| *v)
    }
    /// Le dernier nombre du rang : la valeur d'un resume, le montant d'une ligne.
    fn dernier(&self) -> Option<Montant> {
        self.nombres.last().map(|(_, v)| en_euros(*v))
    }
    /// Le montant de la colonne `g`, `p` (la porte de sa lecture : `en_euros`).
    fn montant(&self, g: Genre, p: Option<Part>) -> Option<Montant> {
        self.colonne(g, p).map(en_euros)
    }
    /// Le taux de la colonne des taux de la part `p` : la porte de sa lecture.
    fn taux(&self, p: Option<Part>) -> Option<Taux> {
        self.colonne(Genre::Taux, p).map(en_taux)
    }
}

/// Un nombre lu sur la page, ecrit en texte, son echelle gardee (`12.50`) ; `null` sans nombre.
fn nombre_lu<S: serde::Serializer>(n: &Option<socle::forme::Nombre>, s: S) -> Result<S::Ok, S::Error> {
    match n {
        Some(n) => s.collect_str(n),
        None => s.serialize_none(),
    }
}

/// Une grandeur lue, telle qu'une phrase du compte rendu la cite : son texte, son echelle gardee.
fn tel_que_lu<G: Grandeur>(g: G) -> String {
    socle::grandeurs::ecrit::texte::dit(g)
}

/// Un montant ecrit sur une piece (`lire_nombre`), en euros.
pub(crate) fn lire_montant(texte: &str) -> Option<Montant> {
    lire_nombre(texte).map(en_euros)
}

/// UN MONTANT QUE LA PAGE IMPRIME (`lire_nombre`, la porte de la page) : en euros, des qu'il sort de sa ligne lue.
fn en_euros(lu: Imprime) -> Montant {
    lu.grandeur()
}

/// Un taux que la page imprime, en pourcent (« 6,900 % ») : un taux, des qu'il sort de sa ligne lue.
fn en_taux(lu: Imprime) -> Taux {
    lu.grandeur()
}

impl<'a> Lecteur<'a> {
    fn lire(&mut self, logiciel: Option<LogicielDUnBulletin>) -> Result<BulletinLu, Refus> {
        let tableau = self.tableau();
        // L'en-tete finit au tableau ; sans tableau, toute la page en est (le salarie se lit pour le caviardage).
        let limite = match &tableau {
            Ok(Some(t)) => t.haut - TOLERANCE,
            _ => Mesure::MAX,
        };
        let mut valeurs: Vec<(&'static str, Valeur)> = Vec::new();
        let pied_provisoire = None;
        for k in 0..self.t.mentions.len() {
            if self.t.mentions[k].section == Section::Entete {
                match self.mention(k, limite, pied_provisoire) {
                    Ok(Some(v)) => valeurs.push((self.t.mentions[k].nom, v)),
                    Ok(None) => {}
                    // Le tableau illisible refuse la page d'abord (plus bas) : son refus dit davantage.
                    Err(r) => match &tableau {
                        Err(t) => return Err(t.clone()),
                        Ok(_) => return Err(r),
                    },
                }
            }
        }
        // Une page dont le tableau ne se lit pas se refuse par lui, quoi que disent ses blocs d'adresse.
        if let Err(r) = &tableau {
            return Err(r.clone());
        }
        let (entreprise, salarie) = self.blocs(limite)?;
        let texte = |valeurs: &[(&str, Valeur)], n: &str| {
            valeurs.iter().find(|(k, _)| *k == n).and_then(|(_, v)| if let Valeur::Texte(s) = v { Some(s.clone()) } else { None })
        };
        let date = |valeurs: &[(&str, Valeur)], n: &str| valeurs.iter().find(|(k, _)| *k == n).and_then(|(_, v)| if let Valeur::Date(j) = v { Some(*j) } else { None });
        let nombre = |valeurs: &[(&str, Valeur)], n: &str| valeurs.iter().find(|(k, _)| *k == n).and_then(|(_, v)| if let Valeur::Nombre(x) = v { Some(*x) } else { None });
        let (nom_s, adresse_s) = match salarie {
            Some(b) => {
                let mut l = b.lignes.into_iter();
                (l.next(), l.collect())
            }
            None => (None, Vec::new()),
        };
        let (nom, prenom, ordre_a_confirmer) = match &nom_s {
            Some(n) => self.separer_nom(n),
            None => (None, None, false),
        };
        let nir = texte(&valeurs, "nir");
        let (nir_lu, cle_nir, faute_nir) = match nir.as_deref().map(nir_imprime) {
            Some(Ok((n, cle))) => (Some(n), cle, None),
            Some(Err(e)) => (None, None, Some(e)),
            None => (None, None, None),
        };
        let (siret_lu, faute_siret) = match texte(&valeurs, "siret").map(|s| siret_imprime(&s)) {
            Some(Ok(s)) => (Some(s), None),
            Some(Err(e)) => (None, Some(e)),
            None => (None, None),
        };
        let salarie = Salarie {
            nom_complet: nom_s.clone(),
            ordre_a_confirmer,
            identite: IdentiteDeclaree { nom, prenoms: prenom, naissance: date(&valeurs, "naissance").map(NaissanceDeclaree::du_jour), nir: nir_lu, ntt: None },
            cle_nir,
            faute_nir,
            adresse: adresse_s,
            code: texte(&valeurs, "code"),
            emploi: texte(&valeurs, "emploi"),
            statut: texte(&valeurs, "statut"),
            conges_spectacles: texte(&valeurs, "conges_spectacles"),
        };
        let Some(tableau) = tableau? else {
            return Err(Refus::SansEntetes(format!(
                "aucun rang ne titre le tableau des lignes (« {} », suivi de « {} » et des parts) : le brut et les cotisations ne se rangent pas",
                self.t.entetes.libelle.join(" » ou « "),
                self.t.entetes.base.join(" » ou « ")
            )));
        };

        // Le corps, puis le pied.
        let corps = self.corps(&tableau)?;
        let pied = corps.fin;
        for k in 0..self.t.mentions.len() {
            if self.t.mentions[k].section != Section::Entete {
                if let Some(v) = self.mention(k, limite, pied)? {
                    valeurs.push((self.t.mentions[k].nom, v));
                }
            }
        }
        let mut pas: Option<Pas> = None;
        let mut net_imposable: Option<Montant> = None;
        let mut cumuls: Vec<(NomDeCumul, Cumul)> = Vec::new();
        if let Some(p) = pied {
            self.grilles(p, &mut pas, &mut net_imposable, &mut cumuls)?;
            self.sans_grille(p, &mut pas, &mut net_imposable)?;
        }

        let periode = valeurs.iter().find_map(|(k, v)| if let (true, Valeur::Periode(p)) = (*k == "periode", v) { Some(*p) } else { None });
        let dates_travaillees = valeurs
            .iter()
            .find_map(|(k, v)| if let (true, Valeur::Intervalles(l)) = (*k == "dates_travaillees", v) { Some(l.clone()) } else { None })
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        let mut jours_travailles = Vec::new();
        for p in &dates_travaillees {
            jours_travailles.extend(p.jours());
        }

        // Ce qui identifie le bulletin (R. 3243-1 : 4° le nom du salarie, 5° la periode, 7° le brut, 10° la somme recue).
        if nom_s.is_none() && nir.is_none() {
            return Err(Refus::Incomplet("ni le nom du salarié (son adresse) ni son NIR ne se trouvent".into()));
        }
        let periode = periode.ok_or_else(|| Refus::Incomplet(format!("la période (« {} du ... au ... ») ne se trouve pas", self.libelle_de("periode"))))?;        let brut = corps.lu.brut.ok_or_else(|| Refus::Incomplet(format!("le brut (« {} ») ne se trouve pas", self.t.resumes.brut.join(" » ou « "))))?;
        // La somme recue (10°) est le net avant impot moins l'impot preleve (R. 3243-1, 9° et 10° ; le modele de
        // l'arrete du 25/02/2016 les imprime l'un sous l'autre) : un bulletin qui imprime les deux termes sans la
        // somme (un impot nul) la dit par cette identite, et le compte rendu dit qu'elle a ete lue ainsi.
        let net_a_payer = match (nombre(&valeurs, "net_a_payer").map(en_euros), corps.lu.net_avant_impot, pas.as_ref().and_then(|p| p.montant)) {
            (Some(n), _, _) => Some(n),
            (None, Some(avant), Some(impot)) => {
                self.avertissements.push(Avertissement::Lecture(format!(
                    "le net à payer n'est pas imprimé : lu comme le net avant impôt ({}) moins l'impôt prélevé ({}), imprimés",
                    tel_que_lu(avant),
                    tel_que_lu(impot)
                )));
                Some(avant - impot)
            }
            _ if self.support == Support::Image => None,
            _ => {
                return Err(Refus::Incomplet(format!(
                    "le net à payer (« {} ») ne se trouve pas, ni le net avant impôt et l'impôt prélevé",
                    self.libelle_de("net_a_payer")
                )))
            }
        };
        // Le mode de reglement : sa mention, sinon ce qui suit « par » dans celle de la date (« le 30/11/2026 par virement »).
        let mode_reglement = match texte(&valeurs, "mode_reglement") {
            Some(m) => Some(m),
            None => self.mode_de_la_date(limite, pied)?,
        };

        let mut b = BulletinLu {
            logiciel,
            numero: texte(&valeurs, "numero"),
            entreprise: Entreprise {
                employeur: EmployeurLu { raison_sociale: entreprise.as_ref().and_then(|e| e.lignes.first().cloned()), siret: siret_lu },
                faute_siret,
                adresse: entreprise.into_iter().flat_map(|e| e.lignes.into_iter().skip(1)).collect(),
                naf: texte(&valeurs, "naf"),
                urssaf: texte(&valeurs, "urssaf"),
                convention: texte(&valeurs, "convention"),
                licence: texte(&valeurs, "licence"),
            },
            salarie,
            numero_objet: texte(&valeurs, "numero_objet"),
            spectacle: texte(&valeurs, "spectacle"),
            analytique: texte(&valeurs, "analytique"),
            contrat: texte(&valeurs, "contrat"),
            periode,
            dates_travaillees,
            jours_travailles,
            duree_du_travail: nombre(&valeurs, "duree_du_travail").map(|n| n.grandeur()),
            abattement: nombre(&valeurs, "abattement").map(|n| n.grandeur()),
            lignes: corps.lu.lignes,
            brut,
            cotisations: corps.lu.cotisations,
            total_employeur: corps.lu.total_employeur,
            total_salarie: corps.lu.total_salarie,
            net_social: corps.lu.net_social,
            net_avant_impot: corps.lu.net_avant_impot,
            net_imposable,
            pas,
            net_a_payer,
            cout_employeur: nombre(&valeurs, "cout_employeur").map(en_euros),
            regle_le: date(&valeurs, "regle_le"),
            mode_reglement,
            cumuls,
            avertissements: std::mem::take(&mut self.avertissements),
        };
        controler(&mut b);
        Ok(b)
    }

    /// Le premier libelle d'une mention, pour le dire dans un refus.
    fn libelle_de(&self, nom: &str) -> String {
        match self.t.mention(nom).and_then(|m| m.libelles.first()) {
            Some(p) => p.join(" "),
            None => nom.to_string(),
        }
    }

    fn dans_section(&self, cy: Mesure, section: Section, limite: Mesure, pied: Option<Mesure>) -> bool {
        match section {
            Section::Entete => cy < limite,
            Section::Pied => pied.is_some_and(|p| cy > p + TOLERANCE),
            Section::Page => true,
        }
    }

    // ----------------------------------------------------------------------------------------- les mentions

    /// Un caractere que rien ne dit dans `zone` (son milieu vertical a `TOLERANCE` pres, sa boite touchant la zone
    /// elargie de `marge` de chaque cote), s'il y en a un.
    fn inconnu_dans(&self, zone: Boite, marge: Mesure) -> Option<&crate::releve::InconnuReleve> {
        self.inconnus
            .iter()
            .find(|(b, _)| b.cy() >= zone.y0 - TOLERANCE && b.cy() <= zone.y1 + TOLERANCE && b.x1 >= zone.x0 - marge && b.x0 <= zone.x1 + marge)
            .map(|(_, u)| u)
    }

    /// Un caractere que rien ne dit sur le rang `cy` (son milieu vertical a `TOLERANCE` pres), s'il y en a un.
    fn inconnu_du_rang(&self, cy: Mesure) -> Option<&crate::releve::InconnuReleve> {
        self.inconnus.iter().find(|(b, _)| (b.cy() - cy).abs() <= TOLERANCE).map(|(_, u)| u)
    }

    /// La case `case` porte un caractere que rien ne dit : elle ne se lit pas (ISO 32000-1, 9.10.2).
    fn refus_inconnu(&self, u: &crate::releve::InconnuReleve, case: &str) -> Refus {
        Refus::Incomplet(u.phrase(self.numero, case))
    }

    /// La valeur d'une mention : la premiere de ses occurrences qui en porte une. Une occurrence dont le libelle ou la
    /// valeur touche un caractere que rien ne dit refuse la page, en nommant la case.
    fn mention(&mut self, k: usize, limite: Mesure, pied: Option<Mesure>) -> Result<Option<Valeur>, Refus> {
        let m = self.t.mentions[k].clone();
        let occ = self.page.occurrences(&m.libelles, &|x: &Mot| self.dans_section(x.cy(), m.section, limite, pied));
        for (rep, _, dernier) in occ {
            // Ce qui suit le libelle, jusqu'ou une valeur peut commencer.
            let apres = Boite { x1: rep.x1 + VALEUR_LOIN, ..rep };
            let v = if m.sorte == Sorte::Nombre && m.section == Section::Pied {
                let lu = self.montant_de(&rep, dernier);
                let pres = match &lu {
                    Some((_, b)) => self.inconnu_dans(apres, Mesure::ZERO).or_else(|| self.inconnu_dans(*b, ECART_MOTS)),
                    None => self.inconnu_dans(apres, Mesure::ZERO),
                };
                if let Some(u) = pres {
                    return Err(self.refus_inconnu(u, &self.libelle_de(m.nom)));
                }
                lu.map(|(v, _)| v)
            } else {
                let mots = self.valeur(k, &rep, dernier, m.rangs);
                let pres = match mots.is_empty() {
                    true => self.inconnu_dans(apres, Mesure::ZERO),
                    false => {
                        let zone = mots.iter().fold(rep, |b, &i| b.union(&self.page.mots[i]));
                        self.inconnu_dans(Boite { x1: zone.x1 + VALEUR_SUITE, ..zone }, Mesure::ZERO)
                    }
                };
                if let Some(u) = pres {
                    return Err(self.refus_inconnu(u, &self.libelle_de(m.nom)));
                }
                if mots.is_empty() {
                    None
                } else {
                    let v = self.lire_valeur(&m, &mots.iter().map(|&i| self.page.mots[i].texte.clone()).collect::<Vec<_>>());
                    if v.is_some() {
                        self.pris.extend(mots);
                    }
                    v
                }
            };
            if v.is_some() {
                return Ok(v);
            }
        }
        Ok(None)
    }

    /// Les mots qui suivent un libelle sur son rang (et les rangs dessous, pour une valeur qui en couvre plusieurs) :
    /// le premier a moins de `VALEUR_LOIN`, les suivants a moins de `VALEUR_SUITE`, jusqu'au libelle d'une autre
    /// mention. La ponctuation qui borne la valeur (« — », « · », « : ») n'en est pas.
    fn valeur(&self, k: usize, rep: &Boite, dernier: usize, rangs: usize) -> Vec<usize> {
        let p = &self.page;
        let suite = |depart: Mesure, cy: Mesure, x_min: Mesure, loin: Mesure| -> Vec<usize> {
            let mut rang: Vec<usize> = (0..p.mots.len()).filter(|&i| i != dernier && (p.mots[i].cy() - cy).abs() <= TOLERANCE && p.mots[i].x0 >= x_min).collect();
            rang.sort_by(|&a, &b| p.mots[a].x0.cmp(&p.mots[b].x0));
            let mut pris = Vec::new();
            let mut bord = depart;
            for i in rang {
                let commencee = pris.iter().any(|&x: &usize| !ponctuation(&p.mots[x].texte));
                let ecart = p.mots[i].x0 - bord;
                if ecart > if commencee { VALEUR_SUITE } else { loin } {
                    break;
                }
                // Le libelle d'une autre mention, ou le separateur de deux mentions sur un rang (« — », « · », « | »).
                if self.debuts[i].is_some_and(|x| x != k) || (commencee && matches!(p.mots[i].texte.as_str(), "—" | "·" | "|")) {
                    break;
                }
                pris.push(i);
                bord = p.mots[i].x1;
            }
            pris
        };
        let mut mots = suite(rep.x1, rep.cy(), rep.x1 - mesure!("0.5"), VALEUR_LOIN);
        // La valeur commence a son premier mot qui n'est pas une ponctuation ; sans lui, au libelle.
        let x_valeur = match mots.iter().find(|&&i| !ponctuation(&p.mots[i].texte)) {
            Some(&i) => p.mots[i].x0,
            None => rep.x0,
        };
        let x_suite = x_valeur.min(rep.x0) - mesure!("3");
        let mut cy = rep.cy();
        let mut n = 1;
        while n < rangs && !mots.is_empty() {
            let haut = (0..p.mots.len())
                .filter(|&i| p.mots[i].cy() > cy + TOLERANCE && p.mots[i].cy() <= cy + TOLERANCE + VALEUR_RANG && p.mots[i].x0 >= x_suite)
                .min_by(|&a, &b| p.mots[a].cy().cmp(&p.mots[b].cy()).then(p.mots[a].x0.cmp(&p.mots[b].x0)));
            let Some(h) = haut else { break };
            // Le rang suivant commence ou commence la valeur (ou son libelle), et pas par le libelle d'une mention.
            // `h` est de ce rang : le rang a toujours un premier mot.
            let premier = match (0..p.mots.len())
                .filter(|&i| (p.mots[i].cy() - p.mots[h].cy()).abs() <= TOLERANCE && p.mots[i].x0 >= x_suite)
                .min_by(|&a, &b| p.mots[a].x0.cmp(&p.mots[b].x0))
            {
                Some(i) => i,
                None => h,
            };
            let aligne = (p.mots[premier].x0 - x_valeur).abs() <= mesure!("3") || (p.mots[premier].x0 - rep.x0).abs() <= mesure!("3");
            if self.debuts[premier].is_some() || !aligne {
                break;
            }
            let mut rang = vec![premier];
            rang.extend(suite(p.mots[premier].x1, p.mots[premier].cy(), p.mots[premier].x1 - mesure!("0.5"), VALEUR_SUITE));
            cy = p.mots[h].cy();
            mots.extend(rang);
            n += 1;
        }
        while mots.first().is_some_and(|&i| ponctuation(&p.mots[i].texte)) {
            mots.remove(0);
        }
        while mots.last().is_some_and(|&i| ponctuation(&p.mots[i].texte)) {
            mots.pop();
        }
        mots
    }

    fn lire_valeur(&mut self, m: &Mention, textes: &[String]) -> Option<Valeur> {
        let textes: Vec<&str> = textes.iter().map(|s| s.trim_end_matches(['.', '·'])).filter(|s| !s.is_empty()).collect();
        match m.sorte {
            Sorte::Texte => Some(Valeur::Texte(textes.join(" "))),
            Sorte::Compact => Some(Valeur::Texte(textes.concat())),
            Sorte::Date => textes.iter().find_map(|x| lire_date(x)).map(Valeur::Date),
            Sorte::Nombre => {
                let chiffres: Vec<&str> = textes.iter().copied().filter(|x| !matches!(*x, "%" | "€")).collect();
                lire_nombre(&chiffres.join(" ")).map(Valeur::Nombre)
            }
            Sorte::Heures => {
                let chiffres: Vec<&str> = textes.iter().copied().filter(|x| !matches!(canon(x).as_str(), "h" | "heure" | "heures")).collect();
                let lu = lire_nombre(&chiffres.join(" ")).map(Valeur::Nombre);
                if lu.is_none() {
                    self.avertissements.push(Avertissement::Lecture(format!("{} : « {} » n'est pas un nombre d'heures", m.nom, textes.join(" "))));
                }
                lu
            }
            Sorte::Periode => {
                let dates: Vec<Jour> = textes.iter().filter_map(|x| lire_date(x)).collect();
                let bornes = match dates.as_slice() {
                    [a, b] => Some((*a, *b)),
                    // « du A au B (contrat du C au D) » : la periode est la premiere.
                    [..] if textes.len() >= 4 && canon(textes[0]) == "du" && canon(textes[2]) == "au" && lire_date(textes[1]).is_some() && lire_date(textes[3]).is_some() => {
                        Some((lire_date(textes[1])?, lire_date(textes[3])?))
                    }
                    _ => None,
                };
                match bornes.map(|(a, b)| Periode::du_au(a, b)) {
                    Some(Ok(p)) => Some(Valeur::Periode(p)),
                    _ => {
                        self.avertissements.push(Avertissement::Lecture(format!("{} : « {} » n'est pas une période du ... au ...", m.nom, textes.join(" "))));
                        None
                    }
                }
            }
            Sorte::Intervalles => {
                let canons: Vec<String> = textes.iter().map(|x| canon(x)).collect();
                let mut l = Vec::new();
                let mut ecrits = 0;
                let mut k = 0;
                while k + 3 < textes.len() {
                    if canons[k] == "du" && canons[k + 2] == "au" {
                        if let (Some(a), Some(b)) = (lire_date(textes[k + 1]), lire_date(textes[k + 3])) {
                            ecrits += 1;
                            match Periode::du_au(a, b) {
                                Ok(p) => l.push(p),
                                Err(_) => self.avertissements.push(Avertissement::Lecture(format!("dates travaillées du {} au {} : intervalle non déplié", a.iso(), b.iso()))),
                            }
                            k += 4;
                            continue;
                        }
                    }
                    k += 1;
                }
                if ecrits == 0 {
                    // Une liste de jours (« 20/11/2026, 21/11/2026 ») : chacun est un intervalle d'un jour.
                    l = textes.iter().filter_map(|x| lire_date(x)).map(Periode::du_jour).collect();
                }
                if ecrits == 0 && l.is_empty() {
                    self.avertissements.push(Avertissement::Lecture(format!("{} : « {} » ne se lit pas en dates", m.nom, textes.join(" "))));
                    return None;
                }
                Some(Valeur::Intervalles(l))
            }
        }
    }

    /// Un montant du pied : le nombre qui suit son libelle sur son rang, sinon le plus proche dessous ; et sa boite.
    fn montant_de(&self, rep: &Boite, dernier: usize) -> Option<(Valeur, Boite)> {
        let p = &self.page;
        let bord_libelle = (0..p.mots.len())
            .filter(|&i| i != dernier && self.debuts[i].is_some() && (p.mots[i].cy() - rep.cy()).abs() <= TOLERANCE && p.mots[i].x0 > rep.x1)
            .map(|i| p.mots[i].x0)
            .fold(Mesure::MAX, Mesure::min);
        let droite = p
            .nombres
            .iter()
            .filter(|n| (n.boite.cy() - rep.cy()).abs() <= TOLERANCE && n.boite.x0 > rep.x1 && n.boite.x1 < bord_libelle)
            .min_by(|a, b| a.boite.x0.cmp(&b.boite.x0));
        if let Some(n) = droite {
            return Some((Valeur::Nombre(n.valeur), n.boite));
        }
        let fenetre = |n: &&Nombre| {
            let b = n.boite;
            b.cy() > rep.cy() + mesure!("2") && b.cy() - rep.cy() <= DESSOUS_MAX && b.cx() >= rep.x0 - mesure!("20") && b.cx() <= rep.x1 + mesure!("80")
        };
        let dist = |n: &Nombre| (n.boite.cx() - rep.cx()).hypot(n.boite.cy() - rep.cy());
        p.nombres.iter().filter(fenetre).min_by(|a, b| dist(a).cmp(&dist(b))).map(|n| (Valeur::Nombre(n.valeur), n.boite))
    }

    /// Le mode de reglement ecrit apres « par » dans la mention de la date du paiement.
    fn mode_de_la_date(&self, limite: Mesure, pied: Option<Mesure>) -> Result<Option<String>, Refus> {
        let Some(k) = self.t.mentions.iter().position(|m| m.nom == "regle_le") else {
            return Ok(None);
        };
        let m = &self.t.mentions[k];
        for (rep, _, dernier) in self.page.occurrences(&m.libelles, &|x: &Mot| self.dans_section(x.cy(), m.section, limite, pied)) {
            let mots = self.valeur(k, &rep, dernier, 1);
            let textes: Vec<&str> = mots.iter().map(|&i| self.page.mots[i].texte.as_str()).collect();
            if !textes.iter().any(|x| lire_date(x).is_some()) {
                continue;
            }
            let zone = mots.iter().fold(rep, |b, &i| b.union(&self.page.mots[i]));
            if let Some(u) = self.inconnu_dans(Boite { x1: zone.x1 + VALEUR_SUITE, ..zone }, Mesure::ZERO) {
                return Err(self.refus_inconnu(u, "mode de règlement"));
            }
            let apres: Vec<&str> = textes.iter().skip_while(|x| canon(x) != "par").skip(1).copied().collect();
            let mode = apres.join(" ").trim_end_matches(['.', ';', ',']).trim().to_string();
            return Ok((!mode.is_empty()).then_some(mode));
        }
        Ok(None)
    }

    // ----------------------------------------------------------------------------------------- les adresses

    /// Les adresses de l'employeur et du salarie : les blocs de rangs alignes de l'en-tete dont un rang, apres le
    /// premier, porte un code postal. Celui de l'employeur est suivi, dans sa colonne, d'une mention de l'employeur
    /// (son Siret, son code APE, sa convention) ; celui du salarie est l'autre. Deux adresses de salarie : refus.
    fn blocs(&mut self, limite: Mesure) -> Result<(Option<Bloc>, Option<Bloc>), Refus> {
        let p = &self.page;
        let mots: Vec<&Mot> = p.mots.iter().filter(|m| m.cy() < limite).collect();
        let mut morceaux: Vec<Morceau> = Vec::new();
        for rang in en_rangs(mots) {
            let mut courant: Vec<&Mot> = Vec::new();
            for m in rang {
                if courant.last().is_some_and(|x| m.x0 - x.x1 > ECART_SEGMENT) {
                    morceaux.push(self.morceau(std::mem::take(&mut courant)));
                }
                courant.push(m);
            }
            if !courant.is_empty() {
                morceaux.push(self.morceau(courant));
            }
        }
        let mut colonnes: Vec<Vec<&Morceau>> = Vec::new();
        for m in &morceaux {
            match colonnes.iter_mut().find(|c| (c[0].x0() - m.x0()).abs() < MEME_COLONNE) {
                Some(c) => c.push(m),
                None => colonnes.push(vec![m]),
            }
        }
        let mut blocs: Vec<(Mesure, Bloc)> = Vec::new();
        for c in colonnes.iter_mut() {
            c.sort_by(|a, b| a.cy().cmp(&b.cy()));
            let mut k = 0;
            while k < c.len() {
                if c[k].coupe {
                    k += 1;
                    continue;
                }
                let debut = k;
                while k + 1 < c.len() && !c[k + 1].coupe && c[k + 1].cy() - c[k].cy() <= BLOC_ECART {
                    k += 1;
                }
                let lignes: Vec<String> = c[debut..=k].iter().flat_map(|m| m.lignes()).collect();
                if lignes.len() >= 2 && lignes[1..].iter().any(|l| code_postal(l)) {
                    let suivant = c.get(k + 1).filter(|s| s.cy() - c[k].cy() <= BLOC_SUIVANT);
                    let employeur = suivant.and_then(|s| s.mention).is_some_and(|x| self.t.mentions[x].employeur);
                    // Un morceau a toujours un premier mot.
                    let premier = Boite::de(c[debut].mots[0]);
                    let zone = c[debut..=k].iter().flat_map(|m| m.mots.iter()).fold(premier, |b, m| b.union(m));
                    blocs.push((c[debut].cy(), Bloc { lignes, employeur, zone }));
                }
                k += 1;
            }
        }
        blocs.sort_by(|a, b| a.0.cmp(&b.0));
        let (employeurs, salaries): (Vec<_>, Vec<_>) = blocs.into_iter().map(|(_, b)| b).partition(|b| b.employeur);
        if employeurs.len() > 1 {
            self.avertissements.push(Avertissement::Lecture(format!("{} adresses d'employeur : la première est gardée", employeurs.len())));
        }
        let mut salaries = salaries.into_iter();
        let salarie = salaries.next();
        if salaries.next().is_some() {
            return Err(Refus::Ambigu("deux adresses sans mention de l'employeur après elles : laquelle est celle du salarié ne se dit pas".into()));
        }
        let employeur = employeurs.into_iter().next();
        for (b, case) in [(&employeur, "adresse de l'employeur"), (&salarie, "nom et adresse du salarié")] {
            if let Some(u) = b.as_ref().and_then(|b| self.inconnu_dans(b.zone, ECART_SEGMENT)) {
                return Err(self.refus_inconnu(u, case));
            }
        }
        Ok((employeur, salarie))
    }

    fn morceau<'m>(&self, mots: Vec<&'m Mot>) -> Morceau<'m> {
        let i = self.page.indice(mots[0]);
        let mention = self.debuts[i];
        let pris = mots.iter().any(|m| self.pris.contains(&self.page.indice(m)));
        Morceau { coupe: mention.is_some() || pris, mention, mots }
    }

    /// Le nom et le prenom : les mots en capitales sont le nom quand les autres ne le sont pas (« Fanchon BRIOCHE ») ;
    /// tout en capitales et en deux mots, le premier se propose comme nom, et la personne le confirme (`true`). Sinon, le nom complet
    /// seul et un avertissement.
    fn separer_nom(&mut self, complet: &str) -> (Option<String>, Option<String>, bool) {
        let mots: Vec<&str> = complet.split_whitespace().collect();
        let capitales = |w: &str| w.chars().any(char::is_alphabetic) && !w.chars().any(char::is_lowercase);
        let k = mots.iter().filter(|w| capitales(w)).count();
        if k == mots.len() {
            if let [premier, second] = mots.as_slice() {
                return (Some(premier.to_string()), Some(second.to_string()), true);
            }
        } else if k > 0 {
            let debut = mots.iter().take_while(|w| capitales(w)).count();
            let fin = mots.iter().rev().take_while(|w| capitales(w)).count();
            if debut == k {
                return (Some(mots[..k].join(" ")), Some(mots[k..].join(" ")), false);
            }
            if fin == k {
                let n = mots.len() - k;
                return (Some(mots[n..].join(" ")), Some(mots[..n].join(" ")), false);
            }
        }
        self.avertissements.push(Avertissement::Lecture(format!("nom et prénom non séparés : « {} »", complet)));
        (None, None, false)
    }

    // ----------------------------------------------------------------------------------------- le tableau

    /// Le rang d'en-tetes du tableau : un mot « Libellé » (`entetes.libelle`) et, a sa hauteur, des rangs faits
    /// d'en-tetes seulement, dont au moins une colonne de montant. Aucun : `None` ; deux : refus.
    fn tableau(&self) -> Result<Option<Tableau>, Refus> {
        let p = &self.page;
        let e = &self.t.entetes;
        let est_entete = |m: &Mot| !m.jetons.is_empty() && m.jetons.iter().all(|j| e.tous().any(|x| x == j));
        let mut trouves: Vec<Tableau> = Vec::new();
        let mut derniere_erreur: Option<Refus> = None;
        for c in p.mots.iter().filter(|m| m.jetons.first().is_some_and(|j| e.libelle.contains(j))) {
            let zone: Vec<&Mot> = p.mots.iter().filter(|m| (m.cy() - c.cy()).abs() <= ENTETE_HAUTEUR && m.x0 >= c.x0).collect();
            let rangs: Vec<Vec<&Mot>> = en_rangs(zone).into_iter().filter(|r| r.iter().all(|m| est_entete(m))).collect();
            if !rangs.iter().any(|r| r.iter().any(|m| std::ptr::eq(*m, c))) {
                continue;
            }
            let mots: Vec<&Mot> = rangs.iter().flatten().copied().filter(|m| !std::ptr::eq(*m, c) && !m.jetons.iter().any(|j| e.libelle.contains(j))).collect();
            match self.colonnes_du_corps(&mots, None) {
                Ok(colonnes) => {
                    let haut = rangs.iter().flatten().map(|m| m.cy()).fold(Mesure::MAX, Mesure::min);
                    let bas = rangs.iter().flatten().map(|m| m.cy()).fold(Mesure::MIN, Mesure::max);
                    trouves.push(Tableau { colonnes, haut, bas });
                }
                Err(r) => derniere_erreur = Some(r),
            }
        }
        match trouves.len() {
            0 => match derniere_erreur {
                Some(r @ Refus::Ambigu(_)) => Err(r),
                _ => Ok(None),
            },
            1 => Ok(trouves.pop()),
            n => Err(Refus::Ambigu(format!("{} rangs d'en-têtes titrent un tableau : lequel porte les lignes ne se dit pas", n))),
        }
    }

    /// Les colonnes que des mots d'en-tetes annoncent : base, taux et montant de chaque part. Sous un rang deja lu
    /// (`dessus`), un en-tete prend la part de celui qu'il precise (« Taux » sous « Part employeur ») et le remplace.
    /// Un taux qui ne dit pas sa part, seul de son genre, est celui du salarie : c'est le seul taux que le code du
    /// travail exige sur le bulletin (R. 3243-1, 8°, a ; le modele de l'arrete du 25/02/2016 n'a qu'une colonne
    /// « Taux »). Un montant sans part, deux colonnes de la meme part : refus (ambigu).
    fn colonnes_du_corps(&self, mots: &[&Mot], dessus: Option<&[Colonne]>) -> Result<Vec<Colonne>, Refus> {
        let mut cols: Vec<Colonne> = Vec::new();
        for (boite, jetons, texte) in etiquettes(mots, &self.t.entetes) {
            let (genre, part) = self.t.entetes.lire(&jetons);
            if let Some(g @ (Genre::Base | Genre::Taux | Genre::Montant)) = genre {
                cols.push(Colonne { genre: g, part, boite, texte });
            }
        }
        if let Some(dessus) = dessus {
            let mut precises: Vec<bool> = vec![false; dessus.len()];
            for c in cols.iter_mut() {
                let parent = dessus
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| c.boite.cx() >= d.boite.x0 - SOUS_ENTETE && c.boite.cx() <= d.boite.x1 + SOUS_ENTETE && d.genre == Genre::Montant)
                    .min_by(|a, b| (a.1.boite.cx() - c.boite.cx()).abs().cmp(&(b.1.boite.cx() - c.boite.cx()).abs()));
                if let Some((k, d)) = parent {
                    if c.part.is_none() {
                        c.part = d.part;
                    }
                    precises[k] = true;
                }
            }
            for (k, d) in dessus.iter().enumerate() {
                if !precises[k] && !cols.iter().any(|c| c.genre == d.genre && c.part == d.part) {
                    cols.push(d.clone());
                }
            }
        }
        let taux_sans_part = cols.iter().filter(|c| c.genre == Genre::Taux).count() == 1;
        for c in cols.iter_mut() {
            match (c.genre, c.part) {
                (Genre::Taux, None) if taux_sans_part => c.part = Some(Part::Salarie),
                (Genre::Taux | Genre::Montant, None) => {
                    return Err(Refus::Ambigu(format!("la colonne « {} » ne dit pas si elle est la part du salarié ou celle de l'employeur", c.texte)));
                }
                (Genre::Base, _) => c.part = None,
                _ => {}
            }
        }
        for (i, a) in cols.iter().enumerate() {
            if let Some(b) = cols[i + 1..].iter().find(|b| b.genre == a.genre && b.part == a.part) {
                return Err(Refus::Ambigu(format!("deux colonnes disent la même chose : « {} » et « {} »", a.texte, b.texte)));
            }
        }
        if !cols.iter().any(|c| c.genre == Genre::Montant) {
            return Err(Refus::SansEntetes("le rang d'en-têtes n'annonce aucune colonne de montant (« Part salarié », « Employeur »...)".into()));
        }
        trier_colonnes(&mut cols);
        Ok(cols)
    }

    /// Les rangs du corps : libelles a gauche de la premiere colonne, nombres dans les colonnes, chaque nombre au rang
    /// le plus proche. Un rang fait d'en-tetes seulement, sans libelle, precise les colonnes pour la suite.
    fn rangs_du_corps(&mut self, t: &Tableau) -> Result<Vec<RangCorps>, Refus> {
        let p = &self.page;
        let e = &self.t.entetes;
        let seuil = t.colonnes.iter().map(|c| c.boite.x0).fold(Mesure::MAX, Mesure::min) - LIBELLE_MARGE;
        let haut = t.bas + TOLERANCE;
        let gauche: Vec<&Mot> = p.mots.iter().filter(|m| m.x1 <= seuil && m.cy() > haut && !p.dans_un_nombre(m, seuil)).collect();
        let rangs = en_rangs(gauche);
        // Le rang qui precise les en-tetes (le premier) : sans libelle, des en-tetes seulement, a droite du libelle.
        let droite: Vec<&Mot> = p.mots.iter().filter(|m| m.x1 > seuil && m.cy() > haut).collect();
        let mut sous: Option<(Mesure, Vec<Colonne>)> = None;
        for r in en_rangs(droite) {
            let sans_libelle = !rangs.iter().any(|g| (milieu(g) - milieu(&r)).abs() <= TOLERANCE);
            let entetes = r.len() >= 2 && r.iter().all(|m| !m.jetons.is_empty() && m.jetons.iter().all(|j| e.tous().any(|x| x == j)));
            if sans_libelle && entetes {
                sous = Some((milieu(&r), self.colonnes_du_corps(&r, Some(&t.colonnes))?));
                break;
            }
        }
        let mut sortie: Vec<RangCorps> = rangs
            .iter()
            .map(|r| {
                let quantite = match r.split_first() {
                    Some((q, reste)) if !reste.is_empty() && ressemble_nombre(&q.texte) => lire_nombre(&q.texte).map(|v| (v, texte_de(reste))),
                    _ => None,
                };
                RangCorps { libelle: texte_de(r), quantite, nombres: Vec::new(), cy: milieu(r) }
            })
            .collect();
        // Le corps finit au net avant impot (compris) : le pied commence sous lui.
        if let Some(k) = sortie.iter().position(|r| resume(&canon(&r.libelle), &self.t.resumes.net_avant_impot)) {
            sortie.truncate(k + 1);
        }
        // Chaque rang du corps se lit (son libelle, ses nombres) : un caractere que rien ne dit sur l'un d'eux le refuse.
        for r in &sortie {
            if let Some(u) = self.inconnu_du_rang(r.cy) {
                return Err(self.refus_inconnu(u, &r.libelle));
            }
        }
        // Le corps descend jusqu'a son dernier rang ; sans rang, il n'a pas de bas.
        let bas = match sortie.last() {
            Some(r) => r.cy + TOLERANCE,
            None => Mesure::MAX,
        };
        if sous.as_ref().is_some_and(|(y, _)| *y > bas) {
            sous = None;
        }
        let nombres: Vec<Nombre> = p.nombres.iter().filter(|n| n.boite.x1 > seuil && n.boite.cy() > haut && n.boite.cy() <= bas).cloned().collect();
        let mut places: Vec<Vec<(Mesure, Option<(Genre, Option<Part>)>, Imprime)>> = vec![Vec::new(); sortie.len()];
        for n in nombres {
            let cols: &[Colonne] = match &sous {
                Some((y, c)) if n.boite.cy() > *y => c,
                _ => &t.colonnes,
            };
            let col = colonne_de(cols, &n).map(|c| (c.genre, c.part));
            let proche = (0..sortie.len())
                .filter(|&k| (sortie[k].cy - n.boite.cy()).abs() <= TOLERANCE)
                .min_by(|&a, &b| (sortie[a].cy - n.boite.cy()).abs().cmp(&(sortie[b].cy - n.boite.cy()).abs()));
            match proche {
                Some(k) if col.is_some() && places[k].iter().any(|(_, c, _)| *c == col) => {
                    self.avertissements.push(Avertissement::Colonne(format!("« {} » : deux nombres dans une même colonne", sortie[k].libelle)));
                }
                Some(k) => {
                    if col.is_none() {
                        self.avertissements.push(Avertissement::Colonne(format!("« {} » : le nombre {} est hors des colonnes du tableau", sortie[k].libelle, n.valeur)));
                    }
                    places[k].push((n.boite.x1, col, n.valeur));
                }
                None => self.avertissements.push(Avertissement::Colonne(format!("nombre {} sans libellé à sa hauteur", n.valeur))),
            }
        }
        for (r, mut l) in sortie.iter_mut().zip(places) {
            l.sort_by(|a, b| a.0.cmp(&b.0));
            r.nombres = l.into_iter().map(|(_, c, v)| (c, v)).collect();
        }
        Ok(sortie)
    }

    /// Le corps, rang par rang, dans l'ordre du modele : les lignes soumises jusqu'au brut ; les cotisations, sous leur
    /// famille, jusqu'au total ; apres le total, une famille facultative (hors total) ou le net social, puis les lignes
    /// non soumises ; le net avant impot le ferme.
    fn corps(&mut self, t: &Tableau) -> Result<CorpsLu, Refus> {
        let rangs = self.rangs_du_corps(t)?;
        let table = self.t;
        let au_catalogue = self.au_catalogue;
        let r_ = &table.resumes;
        let est = |libelle: &str, liste: &[String]| liste.iter().any(|x| x == libelle);
        let mut lu = Corps::default();
        #[derive(PartialEq, Clone, Copy)]
        enum Phase {
            Lignes,
            Cotisations,
            ApresTotal,
            NonSoumis,
        }
        let mut phase = Phase::Lignes;
        let mut famille: Option<FamilleDeCotisation> = None;
        let mut famille_apres_total = false;
        let mut titre_en_cours: Option<(String, String)> = None; // (canonique, tel qu'ecrit)
        let mut avertissements = Vec::new();
        let mut fin: Option<Mesure> = None;
        let rangs = if au_catalogue { recolles(rangs, &r_.brut) } else { rangs };
        // Une ligne de paie : sa quantite en tete, son montant au dernier nombre, son taux a l'avant-dernier ou dans son
        // libelle (« Cachets à 150,00 »).
        let ligne = |libelle: &str, quantite: Option<Imprime>, r: &RangCorps, soumis: bool, avertissements: &mut Vec<Avertissement>| {
            let (libelle, prix) = prix_du_libelle(libelle);
            let (taux_ecrit, majoration) = match prix {
                Some(p) => (Some(p.taux), p.majoration),
                None => (None, None),
            };
            // Ce qu'elle dit apres son libelle : ses heures, et sa quantite quand aucune n'est en tete. Avec une quantite
            // en tete, une seconde quantite entre parentheses reste dans le libelle.
            let (libelle, heures_imprimees, quantite) = match (quantite, apres_le_libelle(&libelle, majoration.is_some())) {
                (Some(q), (_, ApresLeLibelle { quantite: Some(_), .. })) => (libelle, None, Some(q)),
                (Some(q), (tete, dit)) => (tete, dit.heures, Some(q)),
                (None, (tete, dit)) => (tete, dit.heures, dit.quantite),
            };
            let cl = canon(&libelle);
            // Une ligne hors de l'assiette (un defraiement) n'est pas dans le brut, ou que le bulletin l'imprime.
            let (rubrique, heures, soumis, quantite) = match table.ligne(&cl, au_catalogue) {
                Some(x) => (x.rubrique.clone(), x.heures, soumis && !x.non_soumise, quantite.or(x.quantite_tue)),
                None => {
                    avertissements.push(Avertissement::LibelleInconnu(libelle.clone()));
                    (None, None, soumis, quantite)
                }
            };
            let n = r.nombres.len();
            let taux = if n >= 2 { Some(r.nombres[n - 2].1) } else { taux_ecrit };
            LignePaie { quantite, libelle, taux, majoration, montant: r.dernier(), soumis, rubrique, heures, heures_imprimees }
        };
        let de_ligne = |r: &RangCorps| match &r.quantite {
            Some((q, reste)) => (reste.clone(), Some(*q)),
            None => (r.libelle.clone(), None),
        };
        for r in rangs {
            let cl = canon(&r.libelle);
            if resume(&cl, &r_.net_avant_impot) {
                lu.net_avant_impot = r.dernier();
                // « NET SOCIAL / NET A PAYER AVANT IMPÔT » : un rang pour deux nets egaux.
                if lu.net_social.is_none() && cl.split(" / ").any(|p| r_.net_social.iter().any(|x| x == p)) {
                    lu.net_social = r.dernier();
                }
                fin = Some(r.cy);
                break;
            }
            if r.libelle.is_empty() {
                continue;
            }
            if phase == Phase::Lignes {
                // La derniere ligne et le brut sur un meme rang (« 2 Cachets à 150,00 — MONTANT BRUT ») : la ligne, puis le brut.
                let (libelle, quantite) = de_ligne(&r);
                let cll = canon(&libelle);
                if let Some(b) = r_.brut.iter().find(|b| cll.ends_with(&format!(" {}", b))) {
                    let n = b.split(' ').count();
                    let mots: Vec<&str> = libelle.split_whitespace().collect();
                    let garde = mots.len().saturating_sub(n);
                    let seule = mots[..garde].join(" ").trim_end_matches(|ch: char| !ch.is_alphanumeric()).trim().to_string();
                    if !seule.is_empty() && canon(&seule) != "salaire" {
                        lu.lignes.push(ligne(&seule, quantite, &r, true, &mut avertissements));
                    }
                    lu.brut = r.dernier();
                    phase = Phase::Cotisations;
                    continue;
                }
                if est(&cl, &r_.brut) {
                    lu.brut = r.dernier();
                    phase = Phase::Cotisations;
                } else {
                    lu.lignes.push(ligne(&libelle, quantite, &r, true, &mut avertissements));
                }
                continue;
            }
            if est(&cl, &table.titres) && r.nombres.is_empty() {
                continue;
            }
            match phase {
                Phase::Lignes => {}
                Phase::NonSoumis if est(&cl, &r_.net_social) => lu.net_social = r.dernier(),
                Phase::NonSoumis => {
                    let (libelle, quantite) = de_ligne(&r);
                    lu.lignes.push(ligne(&libelle, quantite, &r, false, &mut avertissements));
                }
                Phase::Cotisations | Phase::ApresTotal => {
                    if phase == Phase::Cotisations && est(&cl, &r_.total) {
                        lu.total_employeur = r.montant(Genre::Montant, Some(Part::Employeur));
                        lu.total_salarie = r.montant(Genre::Montant, Some(Part::Salarie));
                        phase = Phase::ApresTotal;
                        if let Some((_, ecrit)) = titre_en_cours.take() {
                            avertissements.push(Avertissement::Lecture(format!("rang sans montant : « {} »", ecrit)));
                        }
                        continue;
                    }
                    if est(&cl, &r_.net_social) {
                        lu.net_social = r.dernier();
                        phase = Phase::NonSoumis;
                        continue;
                    }
                    // Un titre de famille, peut-etre ecrit sur deux rangs.
                    if let Some((tc, te)) = titre_en_cours.take() {
                        let (cle, ecrit) = (format!("{} {}", tc, cl), format!("{} {}", te, r.libelle));
                        if let Some(f) = table.famille(&cle) {
                            famille = Some(f.clone());
                            famille_apres_total |= phase == Phase::ApresTotal;
                            if !r.nombres.is_empty() {
                                lu.ajouter(cotisation(table, &famille, ecrit, &r), phase == Phase::ApresTotal);
                            }
                            continue;
                        }
                        if r.nombres.is_empty() && table.debut_de_famille(&cle) {
                            titre_en_cours = Some((cle, ecrit));
                            continue;
                        }
                        avertissements.push(Avertissement::Lecture(format!("rang sans montant : « {} »", te)));
                    }
                    if let Some(f) = table.famille(&cl) {
                        famille = Some(f.clone());
                        famille_apres_total |= phase == Phase::ApresTotal;
                        if !r.nombres.is_empty() {
                            lu.ajouter(cotisation(table, &famille, r.libelle.clone(), &r), phase == Phase::ApresTotal);
                        }
                        continue;
                    }
                    if r.nombres.is_empty() && table.debut_de_famille(&cl) {
                        titre_en_cours = Some((cl, r.libelle.clone()));
                        continue;
                    }
                    if phase == Phase::ApresTotal && !famille_apres_total {
                        // Ni famille ni net social apres le total : les lignes non soumises commencent.
                        phase = Phase::NonSoumis;
                        let (libelle, quantite) = de_ligne(&r);
                        lu.lignes.push(ligne(&libelle, quantite, &r, false, &mut avertissements));
                        continue;
                    }
                    if r.nombres.is_empty() {
                        avertissements.push(Avertissement::Lecture(format!("cotisation sans montant : « {} »", r.libelle)));
                    }
                    lu.ajouter(cotisation(table, &famille, r.libelle.clone(), &r), phase == Phase::ApresTotal);
                }
            }
        }
        self.avertissements.extend(avertissements);
        Ok(CorpsLu { lu, fin })
    }

    // ----------------------------------------------------------------------------------------- le pied

    /// Les grilles du pied, chacune sous son rang d'en-tetes : l'impot preleve et le net imposable (« base »,
    /// « taux », « montant »), les cumuls (« Période », « Cumul »).
    fn grilles(&mut self, pied: Mesure, pas: &mut Option<Pas>, net_imposable: &mut Option<Montant>, cumuls: &mut Vec<(NomDeCumul, Cumul)>) -> Result<(), Refus> {
        let p = &self.page;
        let t = self.t;
        let mots: Vec<&Mot> = p.mots.iter().filter(|m| m.cy() > pied + TOLERANCE).collect();
        let mut entetes: Vec<(Mesure, Vec<Colonne>, bool)> = Vec::new();
        for r in en_rangs(mots) {
            let mut cols: Vec<Colonne> = Vec::new();
            for (boite, jetons, texte) in etiquettes(&r, &t.entetes) {
                if let (Some(genre), part) = t.entetes.lire(&jetons) {
                    cols.push(Colonne { genre, part, boite, texte });
                }
            }
            let a = |g: Genre| cols.iter().any(|c| c.genre == g);
            if a(Genre::Periode) && a(Genre::Cumul) {
                cols.retain(|c| matches!(c.genre, Genre::Periode | Genre::Cumul));
                trier_colonnes(&mut cols);
                entetes.push((milieu(&r), cols, true));
            } else if a(Genre::Taux) && (a(Genre::Base) || a(Genre::Montant)) {
                cols.retain(|c| matches!(c.genre, Genre::Base | Genre::Taux | Genre::Montant | Genre::Cumul));
                trier_colonnes(&mut cols);
                entetes.push((milieu(&r), cols, false));
            }
        }
        for (k, (y, cols, cumul)) in entetes.iter().enumerate() {
            let jusqu_a = match entetes.get(k + 1) {
                Some(e) => e.0.min(*y + GRILLE_HAUTEUR),
                None => *y + GRILLE_HAUTEUR,
            };
            let seuil = cols.iter().map(|c| c.boite.x0).fold(Mesure::MAX, Mesure::min) - LIBELLE_MARGE;
            let dans = |cy: Mesure| cy > *y + TOLERANCE && cy <= jusqu_a + if k + 1 < entetes.len() { -TOLERANCE } else { Mesure::ZERO };
            let libelles: Vec<&Mot> = p.mots.iter().filter(|m| dans(m.cy()) && m.x1 <= seuil && !p.dans_un_nombre(m, seuil)).collect();
            let rangs: Vec<(String, Mesure)> = en_rangs(libelles).iter().map(|r| (canon(&texte_de(r)), milieu(r))).collect();
            let nombres: Vec<&Nombre> = p.nombres.iter().filter(|n| dans(n.boite.cy()) && n.boite.x1 > seuil).collect();
            let valeurs_du_rang = |cy: Mesure| -> Vec<(Genre, Imprime)> {
                let mut v: Vec<(Genre, Imprime)> = Vec::new();
                for n in &nombres {
                    // Le rang le plus proche de ce nombre doit etre celui-ci.
                    let ecart = (n.boite.cy() - cy).abs();
                    if ecart > TOLERANCE || rangs.iter().any(|(_, autre)| (n.boite.cy() - *autre).abs() < ecart) {
                        continue;
                    }
                    if let Some(c) = colonne_de(cols, n) {
                        if !v.iter().any(|(g, _)| *g == c.genre) {
                            v.push((c.genre, n.valeur));
                        }
                    }
                }
                v
            };
            for (libelle, cy) in &rangs {
                let v = valeurs_du_rang(*cy);
                let col = |g: Genre| v.iter().find(|(x, _)| *x == g).map(|(_, y)| *y);
                // Un rang lu (un cumul, l'impot, le net imposable) qui porte un caractere que rien ne dit ne se lit pas.
                let lu = match *cumul {
                    true => t.cumuls.iter().any(|(_, l)| l.contains(libelle)) || (net_imposable.is_none() && t.resumes.net_imposable.contains(libelle)),
                    false => (pas.is_none() && t.resumes.pas.contains(libelle)) || (net_imposable.is_none() && t.resumes.net_imposable.contains(libelle)),
                };
                if let (true, Some(u)) = (lu, self.inconnu_du_rang(*cy)) {
                    return Err(self.refus_inconnu(u, libelle));
                }
                if *cumul {
                    if let Some((nom, _)) = t.cumuls.iter().find(|(_, l)| l.contains(libelle)) {
                        if !cumuls.iter().any(|(x, _)| x == nom) {
                            // Sur une image, un cumul qui ne se lit pas (une virgule reconnue dans des cachets) se tait et
                            // le dit : ce que les droits en prennent se recoupe ailleurs, ou reste a verifier.
                            match (Cumul::lu(*nom, col(Genre::Periode), col(Genre::Cumul)), self.support) {
                                (Ok(c), _) => cumuls.push((*nom, c)),
                                (Err(r), Support::Image) => self.avertissements.push(Avertissement::Lecture(r.raison())),
                                (Err(r), Support::Pdf) => return Err(r),
                            }
                        }
                    }
                    if net_imposable.is_none() && t.resumes.net_imposable.contains(libelle) {
                        *net_imposable = col(Genre::Periode).map(en_euros);
                    }
                } else if pas.is_none() && t.resumes.pas.contains(libelle) {
                    let euros = |g: Genre| col(g).map(en_euros);
                    let taux = col(Genre::Taux).map(en_taux).and_then(|lu| taux_de_pas(lu, &mut self.avertissements));
                    *pas = Some(Pas { base: euros(Genre::Base), taux, montant: euros(Genre::Montant), cumul: euros(Genre::Cumul) });
                } else if net_imposable.is_none() && t.resumes.net_imposable.contains(libelle) {
                    *net_imposable = col(Genre::Montant).map(en_euros);
                }
            }
        }
        Ok(())
    }
}

impl Lecteur<'_> {
    /// L'impot preleve et le net imposable ecrits sans grille, sur un rang du pied : « Net imposable 435,55 »,
    /// « Impôt sur le revenu prélevé à la source (taux 4,300 %) 18,73 ». Le montant est le dernier nombre du rang ; le
    /// taux, celui qui suit le mot « taux ».
    fn sans_grille(&mut self, pied: Mesure, pas: &mut Option<Pas>, net_imposable: &mut Option<Montant>) -> Result<(), Refus> {
        let p = &self.page;
        let r_ = &self.t.resumes;
        let mots: Vec<&Mot> = p.mots.iter().filter(|m| m.cy() > pied + TOLERANCE).collect();
        for rang in en_rangs(mots) {
            let nombres: Vec<&Nombre> = p.nombres.iter().filter(|n| (n.boite.cy() - milieu(&rang)).abs() <= TOLERANCE).collect();
            let Some(dernier) = nombres.iter().max_by(|a, b| a.boite.x1.cmp(&b.boite.x1)) else { continue };
            let libelle: Vec<&Mot> = rang.iter().copied().filter(|m| m.x1 < dernier.boite.x0 && !ressemble_nombre(&m.texte)).collect();
            let cl = canon(&texte_de(&libelle));
            let lu = (net_imposable.is_none() && r_.net_imposable.iter().any(|x| *x == cl)) || (pas.is_none() && r_.pas.iter().any(|x| cl.starts_with(x.as_str())));
            if let (true, Some(u)) = (lu, self.inconnu_du_rang(milieu(&rang))) {
                return Err(self.refus_inconnu(u, &texte_de(&libelle)));
            }
            if net_imposable.is_none() && r_.net_imposable.iter().any(|x| *x == cl) {
                *net_imposable = Some(en_euros(dernier.valeur));
            }
            if pas.is_none() && r_.pas.iter().any(|x| cl.starts_with(x.as_str())) {
                let taux = rang
                    .iter()
                    .position(|m| canon(&m.texte).trim_start_matches('(') == "taux")
                    .and_then(|k| rang.get(k + 1))
                    .and_then(|m| lire_nombre(m.texte.trim_end_matches([')', '%'])))
                    .and_then(|lu| taux_de_pas(en_taux(lu), &mut self.avertissements));
                *pas = Some(Pas { base: None, taux, montant: Some(en_euros(dernier.valeur)), cumul: None });
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Corps {
    lignes: Vec<LignePaie>,
    brut: Option<Montant>,
    cotisations: Vec<Cotisation>,
    total_employeur: Option<Montant>,
    total_salarie: Option<Montant>,
    net_social: Option<Montant>,
    net_avant_impot: Option<Montant>,
}

/// Le corps lu, et le milieu du rang qui le ferme (le net avant impot) : le pied commence sous lui.
struct CorpsLu {
    lu: Corps,
    fin: Option<Mesure>,
}

impl Corps {
    fn ajouter(&mut self, mut c: Cotisation, hors_total: bool) {
        c.hors_total = hors_total;
        self.cotisations.push(c);
    }
}

fn cotisation(table: &Table, famille: &Option<FamilleDeCotisation>, libelle: String, r: &RangCorps) -> Cotisation {
    Cotisation {
        famille: famille.clone(),
        cotisation: table.cotisation(&libelle).cloned(),
        libelle,
        base: r.colonne(Genre::Base, None),
        taux_employeur: r.taux(Some(Part::Employeur)),
        montant_employeur: r.montant(Genre::Montant, Some(Part::Employeur)),
        taux_salarie: r.taux(Some(Part::Salarie)),
        montant_salarie: r.montant(Genre::Montant, Some(Part::Salarie)),
        hors_total: false,
    }
}

/// Les controles, sans correction : un ecart est un avertissement.
fn controler(b: &mut BulletinLu) {
    let soumises: Vec<&LignePaie> = b.lignes.iter().filter(|l| l.soumis).collect();
    if soumises.iter().any(|l| l.montant.is_none()) {
        b.avertissements.push(Avertissement::Lecture("une ligne soumise n'a pas de montant : le brut ne se contrôle pas".into()));
    } else if !soumises.is_empty() {
        let somme: Montant = soumises.iter().filter_map(|l| l.montant).sum();
        if somme != b.brut {
            b.avertissements.push(Avertissement::Incoherence(format!("le brut lu ({}) n'est pas la somme des lignes soumises ({})", tel_que_lu(b.brut), tel_que_lu(somme))));
        }
    }
    if let (Some(avant), Some(salarie)) = (b.net_avant_impot, b.total_salarie) {
        let non_soumis: Montant = b.lignes.iter().filter(|l| !l.soumis).filter_map(|l| l.montant).sum();
        let hors_total: Montant = b.cotisations.iter().filter(|c| c.hors_total).filter_map(|c| c.montant_salarie).sum();
        let attendu = b.brut - salarie - hors_total + non_soumis;
        if attendu != avant {
            b.avertissements.push(Avertissement::Incoherence(format!(
                "le net avant impôt lu ({}) n'est pas brut - cotisations salariales + lignes non soumises ({})",
                tel_que_lu(avant),
                tel_que_lu(attendu)
            )));
        }
    }
    match (b.net_avant_impot, b.pas.as_ref().and_then(|p| p.montant), b.net_a_payer) {
        (Some(avant), Some(impot), Some(net)) => {
            if avant - impot != net {
                b.avertissements.push(Avertissement::Incoherence(format!(
                    "le net à payer lu ({}) n'est pas le net avant impôt moins l'impôt prélevé ({})",
                    tel_que_lu(net),
                    tel_que_lu(avant - impot)
                )));
            }
        }
        (_, _, None) => b.avertissements.push(Avertissement::Lecture("le net à payer ne se lit pas sur l'image".into())),
        _ => b.avertissements.push(Avertissement::Lecture("le net à payer ne se contrôle pas (net avant impôt ou impôt prélevé absent)".into())),
    }
}

// --------------------------------------------------------------------------------------------- les compteurs

/// Ce qu'un bulletin compte pour les droits, sous la forme de `cumul::Engagement` : les heures sont celles de
/// travail HORS cachets (un cachet se convertit au moment du decompte), l'enseignement est dedans, pas en plus.
/// `None` : inconnu, pas devine.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Compteurs {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub cachets: Option<Cachets>,
    /// Les heures de travail hors cachets : heures, services de repetition, enseignement.
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub heures: Option<Heures>,
    /// La part de `heures` qui est de l'enseignement (`compte_pour = ouverture_des_droits`).
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub heures_enseignement: Option<Heures>,
    /// Les jours travailles : les dates du bulletin, ou son cumul « Jours ».
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::option::serialize")]
    pub jours: Option<Jours>,
    /// Les desaccords avec les cumuls du bulletin, et les lignes qui n'entrent dans aucun compteur.
    pub avertissements: Vec<String>,
}

fn nombre_ecrit<G: Grandeur>(x: Option<G>) -> String {
    match x {
        Some(v) => socle::texte::virgule(v),
        None => "(non compté)".to_string(),
    }
}

/// Ce que les lignes d'un bulletin comptent, avant toute confrontation a ses cumuls. `sans_duree` : une ligne a des
/// heures que le bulletin n'imprime pas (« 6 Services de répétition », la duree du service se saisit) : ses heures ne
/// sont pas connues des lignes, les cumuls les disent.
struct Lignes {
    cachets: Option<Cachets>,
    heures: Option<Heures>,
    enseignement: Option<Heures>,
    sans_duree: bool,
    dates: Vec<Jour>,
    avertissements: Vec<String>,
    /// Les lignes dont le compte ne tient pas a leur seule quantite et au catalogue : des heures que le libelle dit
    /// (« (8 h) », « 4h » par unite), ou une ligne hors de l'assiette, dont le montant ne fait pas le brut. Sur une
    /// image, sans cumul de la periode qui le dise aussi, leur compte est a verifier (`ce_qu_une_image_dit`).
    seules_lues: Vec<String>,
}

/// Chaque ligne qui porte une rubrique la lit dans `catalogues` (voir `compteurs`), dont le refus ne ferme qu'elle.
fn lignes_comptees(b: &BulletinLu, catalogues: R<&Catalogues>) -> R<Lignes> {
    let mut avertissements = Vec::new();
    let mut sans_duree = false;
    let mut seules_lues = Vec::new();
    let (mut cachets, mut heures, mut enseignement) = (Some(Cachets::ZERO), Some(Heures::ZERO), Some(Heures::ZERO));
    for l in &b.lignes {
        let Some(code) = &l.rubrique else {
            avertissements.push(format!("« {} » : sans rubrique du catalogue, la ligne n'entre dans aucun compteur", l.libelle));
            continue;
        };
        let r = catalogues.clone()?.rubrique(code, &b.periode.fin())?;
        let cachet = r.unite == droit::catalogue::Unite::Cachet;
        let ens = r.compte_pour == droit::catalogue::ComptePour::OuvertureDesDroits;
        // Les heures que la ligne imprime, toutes ensemble, quand sa rubrique les fait saisir, ou qu'elle est a l'heure sans
        // quantite imprimee (ses heures sont sa quantite) : elles se comptent telles qu'imprimees.
        let a_l_heure_sans_quantite = r.unite == droit::catalogue::Unite::Heure && l.quantite.is_none();
        if let (true, Some(h)) = (r.heures_a_saisir() || a_l_heure_sans_quantite, l.heures_imprimees) {
            heures = heures.map(|x| x + h);
            if ens {
                enseignement = enseignement.map(|x| x + h);
            }
            seules_lues.push(l.libelle.clone());
            continue;
        }
        // Les heures d'une unite : le forfait du catalogue, sinon celles que le libelle dit ; une heure compte ses heures ;
        // aucune quand une autre ligne les compte deja (la majoration d'heures supplementaires).
        let par_unite = r.heures_par_unite(l.heures);
        if !cachet && par_unite.is_none() && r.unite != droit::catalogue::Unite::Heure {
            // un defraiement, un acompte : ni cachet ni heure ; une rubrique dont les heures se saisissent : non dites
            sans_duree |= r.saisie.contains(&droit::catalogue::CaseSaisie::Heures);
            continue;
        }
        if (r.heures_forfait.is_none() && l.heures.is_some()) || !l.soumis {
            seules_lues.push(l.libelle.clone());
        }
        let Some(q) = l.quantite else {
            avertissements.push(format!("« {} » : sans quantité, ses {} ne se comptent pas", l.libelle, if cachet { "cachets" } else { "heures" }));
            if cachet {
                cachets = None;
            } else {
                heures = None;
                if ens {
                    enseignement = None;
                }
            }
            continue;
        };
        // La quantite de la ligne prend l'unite de sa rubrique : la porte de sa lecture.
        use engagement::ligne::QuantiteDeLigne as Q;
        let imprimee = Q::imprimee(r.unite, q).map_err(|e| socle::refus!("« {} » : {}", l.libelle, e))?;
        let h = match (imprimee, par_unite) {
            (Some(Q::Cachets(c)), _) => {
                cachets = cachets.map(|x| x + c);
                continue;
            }
            (Some(q), Some(u)) => q.fois(u),
            (None, Some(_)) => return Err(socle::refus!("« {} » : une ligne en pourcentage ne compte pas d'heures par unité", l.libelle)),
            (Some(Q::Heures(h)), None) => h,
            // Ni cachet, ni heures par unite, ni heure : la ligne est passee plus haut.
            (_, None) => continue,
        };
        heures = heures.map(|x| x + h);
        if ens {
            enseignement = enseignement.map(|x| x + h);
        }
    }
    let mut dates = b.jours_travailles.clone();
    dates.sort();
    dates.dedup();
    Ok(Lignes { cachets, heures, enseignement, sans_duree, dates, avertissements, seules_lues })
}

/// Ce qu'une colonne de la periode dit, face aux lignes de son bulletin et de ses freres du mois (voir `compteurs`).
#[derive(Debug, PartialEq)]
enum Accord<G> {
    /// Les lignes du bulletin s'accordent (avec la colonne, ou avec elle comme total du mois) : elles restent.
    Tel,
    /// Les lignes ne disent rien : la colonne le dit, seule ou moins ce que comptent les freres du mois.
    Vaut(G),
    /// Un bulletin seul dans son mois qui compte autrement que ses lignes : le bulletin l'emporte.
    Seul,
    /// Un total du mois qui ne s'accorde pas aux lignes de ses bulletins (leur somme, quand elle se connait).
    Mois(Option<G>),
}

/// `imprime` : la colonne de ce bulletin ; `lui` : ce que ses lignes comptent ; `freres` : (ce que leurs lignes
/// comptent, ce que leur colonne imprime) pour les autres bulletins du mois.
fn accorder<G: Grandeur + Ord + std::iter::Sum + std::ops::Sub<Output = G>>(imprime: G, lui: Option<G>, freres: &[(Option<G>, Option<G>)]) -> Accord<G> {
    if lui == Some(imprime) {
        return Accord::Tel;
    }
    if freres.is_empty() {
        return if lui.is_none() { Accord::Vaut(imprime) } else { Accord::Seul };
    }
    let tous: Vec<Option<G>> = std::iter::once(lui).chain(freres.iter().map(|f| f.0)).collect();
    let somme: Option<G> = tous.iter().copied().sum();
    if somme == Some(imprime) {
        return Accord::Tel;
    }
    let colonne_du_mois = freres.iter().all(|f| f.1 == Some(imprime));
    let inconnus = tous.iter().filter(|x| x.is_none()).count();
    if colonne_du_mois && inconnus == 1 {
        if lui.is_some() {
            return Accord::Tel; // le frere que ses lignes ne disent pas porte le reste
        }
        let autres: G = freres.iter().filter_map(|f| f.0).sum();
        return if autres <= imprime { Accord::Vaut(imprime - autres) } else { Accord::Mois(None) };
    }
    if lui.is_none() {
        return Accord::Vaut(imprime);
    }
    Accord::Mois(somme)
}

/// `compteurs(b, freres, catalogues)` : les cachets, heures, heures d'enseignement et jours d'un bulletin lu ; `freres`,
/// les autres bulletins du meme salarie, du meme logiciel, dont la periode finit le meme mois.
///
/// Comme pour une saisie (`engagement.rs`, `cumul.rs`), chaque ligne qui porte une rubrique la lit dans le catalogue
/// de la compagnie (`catalogues`, de la porte de sa compagnie ; sans compagnie, celui de l'installation) : une rubrique a
/// l'unite `cachet` compte ses cachets ; une autre, ses heures (le forfait du catalogue, sinon les heures que le
/// libelle dit, sinon la quantite si l'unite est l'heure, sinon rien) ; `compte_pour = ouverture_des_droits` en fait
/// des heures d'enseignement. Une ligne sans rubrique n'entre dans rien, et le dit.
///
/// Puis les cumuls du bulletin (`cachets`, `heures`, `jours`, colonne de la periode), quand il les imprime. LA COLONNE
/// DE LA PERIODE COMPTE LE BULLETIN, OU LE MOIS DU SALARIE : un logiciel qui fait un bulletin par contrat y met, selon
/// le logiciel, ce contrat seul ou tout le mois. Elle se confronte aux lignes du bulletin et, quand le salarie a
/// d'autres bulletins finissant le meme mois, a la somme des lignes de tous ses bulletins du mois (`accorder`) : ce qui
/// s'accorde a l'un ou a l'autre n'est pas un ecart, et le contrat garde les compteurs de ses lignes. Des lignes qui ne
/// disent rien (pas de dates travaillees, un service sans sa duree) prennent ce que dit la colonne ; quand elle
/// imprime le meme total sur tous les bulletins du mois et qu'un seul d'entre eux ne se connait pas, il prend ce total
/// moins ce que comptent les autres.
///
/// Un desaccord est un avertissement. Pour un bulletin seul dans son mois, LE BULLETIN L'EMPORTE sur ce qu'il compte
/// lui-meme : ses cachets, ses jours, ses heures quand aucun cachet ne s'y mele. Un total du mois ne se repartit pas
/// autrement entre les contrats du mois : les compteurs restent ceux des lignes. Un total d'heures ou des cachets sont
/// convertis se confronte a heures + cachets x forfait du catalogue (12 h, decret du 13 juillet 2016), mais ne se
/// decompose pas sur un bulletin qui a lui-meme des cachets : on ne devine pas la conversion qu'un logiciel a faite (un
/// cachet groupe a 8 h, la regle d'avant ce decret) ; les compteurs restent ceux des lignes. Une erreur : une rubrique
/// que le catalogue ne connait pas.
pub fn compteurs(b: &BulletinLu, freres: &[&BulletinLu], catalogues: R<&Catalogues>) -> R<Compteurs> {
    let forfait = catalogues.clone()?.rubrique(droit::catalogue::CACHET.code(), &b.periode.fin())?.heures_forfait;
    // Le total d'heures que des lignes comptent, cachets convertis ; `None` : inconnu.
    let total = |l: &Lignes| -> Option<Heures> {
        if l.sans_duree {
            return None;
        }
        match (l.heures, l.cachets, forfait) {
            (Some(h), Some(c), _) if c.est_nul() => Some(h),
            (Some(h), Some(c), Some(f)) => Some(h + socle::grandeurs::aux_heures_de_sa_case(c, f)),
            _ => None,
        }
    };
    let jours_de = |l: &Lignes| (!l.dates.is_empty()).then(|| Jours::du_compte(socle::compte::Compte::de(l.dates.iter())));
    // La colonne « Période » d'un cumul de quantite que la page imprime, lue en sa grandeur (`Cumul::lu`).
    let cachets_imprimes = |b: &BulletinLu| b.cumuls.iter().find_map(|(_, c)| if let Cumul::Cachets(c) = c { c.periode } else { None });
    let jours_imprimes = |b: &BulletinLu| b.cumuls.iter().find_map(|(_, c)| if let Cumul::Jours(c) = c { c.periode } else { None });
    let heures_imprimees = |b: &BulletinLu| b.cumuls.iter().find_map(|(_, c)| if let Cumul::Heures(c) = c { c.periode } else { None });
    let siennes = lignes_comptees(b, catalogues.clone())?;
    let autres: Vec<(Lignes, &BulletinLu)> = freres.iter().map(|f| lignes_comptees(f, catalogues.clone()).map(|l| (l, *f))).collect::<R<_>>()?;
    let nombre = autres.len() + 1;
    let mut avertissements = siennes.avertissements.clone();
    let (mut cachets, mut heures, mut enseignement) = (siennes.cachets, siennes.heures, siennes.enseignement);
    let mut jours = jours_de(&siennes);
    // Les phrases, des compteurs deja ecrits (`nombre_ecrit`).
    let ecart_du_mois = |quoi: &str, x: String, lui: String, somme: String| {
        format!(
            "{} : le bulletin en compte {} ; ses lignes {}, celles de ses {} bulletins du mois {} ; un total du mois ne se répartit pas entre ses contrats : les compteurs restent ceux des lignes",
            quoi, x, lui, nombre, somme
        )
    };
    let emporte = |quoi: &str, de: &str, x: String, lui: String| format!("{} : le bulletin en compte {}, {} {} ; le bulletin l'emporte", quoi, x, de, lui);

    if let Some(x) = cachets_imprimes(b) {
        let f: Vec<_> = autres.iter().map(|(l, fb)| (l.cachets, cachets_imprimes(fb))).collect();
        match accorder(x, cachets, &f) {
            Accord::Tel => {}
            Accord::Vaut(v) => cachets = Some(v),
            Accord::Seul => {
                avertissements.push(emporte("cachets", "ses lignes", nombre_ecrit(Some(x)), nombre_ecrit(cachets)));
                cachets = Some(x);
            }
            Accord::Mois(s) => avertissements.push(ecart_du_mois("cachets", nombre_ecrit(Some(x)), nombre_ecrit(cachets), nombre_ecrit(s))),
        }
    }
    if let Some(x) = jours_imprimes(b) {
        let f: Vec<_> = autres.iter().map(|(l, fb)| (jours_de(l), jours_imprimes(fb))).collect();
        match accorder(x, jours, &f) {
            Accord::Tel => {}
            Accord::Vaut(v) => jours = Some(v),
            Accord::Seul => {
                avertissements.push(emporte("jours", "ses dates travaillées", nombre_ecrit(Some(x)), nombre_ecrit(jours)));
                jours = Some(x);
            }
            Accord::Mois(s) => avertissements.push(ecart_du_mois("jours", nombre_ecrit(Some(x)), nombre_ecrit(jours), nombre_ecrit(s))),
        }
    }
    if let Some(x) = heures_imprimees(b) {
        let lui = Lignes { cachets, ..siennes };
        let le_sien = total(&lui);
        let f: Vec<_> = autres.iter().map(|(l, fb)| (total(l), heures_imprimees(fb))).collect();
        let sans_cachet = cachets.is_some_and(Cachets::est_nul);
        let convertis = |t: Option<Heures>| {
            format!(
                "heures : le bulletin en compte {}, cachets convertis compris ; ses lignes {} ({} cachet(s) à {} h et {} h) ; un total où des cachets sont convertis ne se décompose pas : les compteurs restent ceux des lignes",
                nombre_ecrit(Some(x)),
                nombre_ecrit(t),
                nombre_ecrit(cachets),
                nombre_ecrit(forfait),
                nombre_ecrit(heures)
            )
        };
        match accorder(x, le_sien, &f) {
            Accord::Tel => {}
            Accord::Vaut(v) if sans_cachet => heures = Some(v),
            Accord::Vaut(_) => avertissements.push(convertis(le_sien)),
            Accord::Seul if sans_cachet => {
                avertissements.push(emporte("heures", "ses lignes", nombre_ecrit(Some(x)), nombre_ecrit(heures)));
                heures = Some(x);
            }
            Accord::Seul => avertissements.push(convertis(le_sien)),
            Accord::Mois(s) => avertissements.push(ecart_du_mois("heures", nombre_ecrit(Some(x)), nombre_ecrit(le_sien), nombre_ecrit(s))),
        }
    }
    // L'enseignement est une part des heures : jamais plus qu'elles (comme `cumul::engagement_de_paie`).
    if let (Some(e), Some(h)) = (enseignement, heures) {
        enseignement = Some(e.min(h));
    }
    Ok(Compteurs {
        cachets: cachets.map(sans_zero),
        heures: heures.map(sans_zero),
        heures_enseignement: enseignement.map(sans_zero),
        jours: jours.map(sans_zero),
        avertissements,
    })
}

/// UNE VALEUR QU'UNE PAGE LUE SUR UNE IMAGE DIT (`ce_qu_une_image_dit` ; Léandre, 30/11/2026 : « assouplis l'OCR […]
/// permets aux gens de modifier, de remplir ou de compléter ») : sure, quand deux choses du bulletin lues separement
/// disent la meme ; a verifier, quand elle se lit sans que rien d'autre ne la recoupe (et pourquoi) ; absente, quand elle
/// ne se lit pas, ou que deux choses du bulletin la disent differemment (et pourquoi) : elle ne se devine pas, la personne
/// la saisit.
#[derive(Clone, Debug, PartialEq)]
pub enum ValeurDUneImage<G> {
    Sure(G),
    /// La valeur, pourquoi elle est a verifier, et ou elle se lit sur la page.
    AVerifier(G, String, OuElleSeLit),
    Absente(String),
}

/// OU SE LIT UNE VALEUR A VERIFIER D'UNE PAGE LUE SUR UNE IMAGE, pour en montrer le bout de l'image : des lignes du
/// tableau (leurs libelles), un rang des cumuls de la periode, les dates travaillees, la periode, le brut ; ou la boite,
/// en pixels de l'image, des mots qui la portent et de leur intitule (une AEM lue sur une image,
/// `aem_lu::lire_sur_image`).
#[derive(Clone, Debug, PartialEq)]
pub enum OuElleSeLit {
    Lignes(Vec<String>),
    Cumul(NomDeCumul),
    DatesTravaillees,
    Periode,
    Brut,
    Ici([u32; 4]),
}

impl<G: Copy> ValeurDUneImage<G> {
    /// La valeur, sure ou a verifier ; aucune : absente.
    pub fn valeur(&self) -> Option<G> {
        match self {
            ValeurDUneImage::Sure(g) | ValeurDUneImage::AVerifier(g, _, _) => Some(*g),
            ValeurDUneImage::Absente(_) => None,
        }
    }

    /// La valeur si elle est sure ; a verifier ou absente : aucune. Pour ce qui compte sans se montrer (les jours d'une
    /// page : Leandre, 05/12/2026, « soit on peut les lire, soit on les compte pas »).
    pub fn sure(&self) -> Option<G> {
        match self {
            ValeurDUneImage::Sure(g) => Some(*g),
            ValeurDUneImage::AVerifier(..) | ValeurDUneImage::Absente(_) => None,
        }
    }

    /// Pourquoi elle est a verifier, et ou elle se lit ; aucun doute : sure ou absente.
    pub fn doute(&self) -> Option<(&str, &OuElleSeLit)> {
        match self {
            ValeurDUneImage::AVerifier(_, d, ou) => Some((d, ou)),
            ValeurDUneImage::Sure(_) | ValeurDUneImage::Absente(_) => None,
        }
    }

    /// Pourquoi elle ne se lit pas ; aucune raison : elle se lit.
    pub fn absente(&self) -> Option<&str> {
        match self {
            ValeurDUneImage::Absente(r) => Some(r),
            ValeurDUneImage::Sure(_) | ValeurDUneImage::AVerifier(..) => None,
        }
    }
}

/// CE QU'UNE PAGE LUE SUR UNE IMAGE APPORTE AUX DROITS, chaque valeur sure, a verifier ou absente (`ValeurDUneImage`) :
/// la periode, le brut, les cachets, les heures (l'enseignement dedans, `heures_enseignement`), les jours travailles.
///
/// Ce qu'une page lue sur une image apporte aux droits : la période, le brut, les cachets, les heures, les jours),
/// chaque valeur sûre (deux choses du bulletin ou de l'AEM la disent), à vérifier (elle se lit sans se recouper :
/// pourquoi, et où elle se lit) ou absente (elle ne se lit pas, ou la pièce se contredit : pourquoi ;
/// `import::bulletin_lu::ValeurDUneImage` ; `import::bulletin_lu::OuElleSeLit`.
#[derive(Clone, Debug, PartialEq)]
pub struct ValeursDUneImage {
    pub periode: ValeurDUneImage<Periode>,
    pub brut: ValeurDUneImage<Montant>,
    pub cachets: ValeurDUneImage<Cachets>,
    pub heures: ValeurDUneImage<Heures>,
    /// La part des heures qui est de l'enseignement, quand les heures viennent des lignes ; aucune : elle ne se lit pas.
    pub heures_enseignement: Option<Heures>,
    pub jours: ValeurDUneImage<Jours>,
}

/// `ce_qu_une_image_dit(b, catalogues)` : CE QU'UNE PAGE LUE SUR UNE IMAGE APPORTE AUX DROITS (`lire_sur_image`), valeur par
/// valeur (`ValeurDUneImage`). Une lettre mal reconnue ne fait jamais une valeur sure : seul ce que deux choses du
/// bulletin, lues separement, disent pareil est sur ; ce qui se lit sans se recouper est a verifier ; une contradiction
/// (deux choses du bulletin qui disent des valeurs differentes, une ligne dont la quantite fois le taux ne fait pas le
/// montant) fait tomber ce qu'elle touche, et seulement cela. La somme versee n'y compte pas : les droits ne la lisent pas.
/// - LA PERIODE : sure quand des dates travaillees (toutes dedans) ou le jour du reglement tombent dedans ; a verifier
///   sinon ; absente quand une date travaillee tombe dehors.
/// - LE BRUT : sur quand la somme des lignes soumises le fait, ou le cumul de la periode ; absent quand l'un ou l'autre
///   dit autre chose ; a verifier quand rien ne le recoupe (une ligne sans montant, pas de cumul).
/// - LES CACHETS ET LES HEURES viennent des lignes quand chaque ligne soumise se lit en entier (rubrique, quantite, taux
///   et montant non nuls), que sa quantite fois son taux fait son montant (sauf une part du mois, qui s'imprime
///   arrondie) et que leur somme fait le brut : alors surs,
///   ou absents quand le cumul de la periode compte autre chose ; a verifier quand un nombre du tableau ne tombe pas dans
///   sa colonne, et les heures quand une ligne les dit dans son libelle (ou hors de l'assiette, `Lignes::seules_lues`)
///   sans cumul pour les confirmer. Sans lignes qui se lisent ainsi, le cumul de la periode, a verifier (les heures,
///   seulement sans cachet : un total ou des cachets sont convertis ne se decompose pas).
/// - LES JOURS : surs quand les dates travaillees et le cumul « Jours » disent le meme nombre, ou que l'un d'eux dit les
///   jours de la periode ; absents quand ils se contredisent ; a verifier quand un seul les dit.
///
/// Une erreur du disque ou du logiciel remonte.
pub fn ce_qu_une_image_dit(b: &BulletinLu, catalogues: R<&Catalogues>) -> R<ValeursDUneImage> {
    use ValeurDUneImage::{AVerifier, Absente, Sure};
    let euros = |m: Montant| socle::texte::euros(m);
    // LA PERIODE.
    let periode = match b.jours_travailles.iter().find(|j| !b.periode.contient(j)) {
        Some(j) => Absente(format!("le jour travaillé {} est hors de la période lue", j.jj_mm_aaaa())),
        None if !b.jours_travailles.is_empty() || b.regle_le.is_some_and(|r| b.periode.contient(&r)) => Sure(b.periode),
        None => AVerifier(b.periode, "aucune autre date du bulletin (ni des dates travaillées, ni le jour du règlement) ne la recoupe".into(), OuElleSeLit::Periode),
    };
    // LES LIGNES SOUMISES : chacune entiere, sa quantite fois son taux faisant son montant ; leur somme, le brut.
    let soumises: Vec<&LignePaie> = b.lignes.iter().filter(|l| l.soumis).collect();
    let mut contredites: Option<String> = None;
    let mut incompletes: Option<String> = None;
    for l in &soumises {
        if let (Some(q), Some(t), Some(m)) = (l.quantite, l.taux, l.montant) {
            let (q, t) = (q.grandeur::<socle::grandeurs::Unites>(), t.grandeur::<socle::grandeurs::MontantUnitaire>());
            let fait = match l.heures_majorees() {
                Some(majorees) => majorees.montant(),
                None => {
                    let (q, d_une) = socle::grandeurs::au_prix_de_sa_case(q, t);
                    d_une * q
                }
            };
            // Une part du mois s'imprime par ses heures ou ses centiemes : leur quotient ne refait pas le montant au centime.
            let part_du_mois = match &l.rubrique {
                Some(code) if q != socle::grandeurs::Unites::UNE => catalogues.clone()?.rubrique(code, &b.periode.fin())?.unite == droit::catalogue::Unite::Mois,
                _ => false,
            };
            if !(part_du_mois || q.est_nul() || t.est_nul() || m.est_nul()) && fait.au_centime() != m {
                contredites.get_or_insert(format!("la ligne « {} » : {} × {} ne fait pas {}", l.libelle, tel_que_lu(q), tel_que_lu(t), euros(m)));
            }
        }
        // Une ligne de salaire paie quelque chose : une quantite, un taux ou un montant nul est un nombre mal reconnu.
        let entiere = l.rubrique.is_some()
            && l.quantite.is_some_and(|q| !q.grandeur::<socle::grandeurs::Unites>().est_nul())
            && l.taux.is_some_and(|t| !t.grandeur::<socle::grandeurs::MontantUnitaire>().est_nul())
            && l.montant.is_some_and(|m| !m.est_nul());
        if !entiere {
            incompletes.get_or_insert(format!("la ligne « {} » ne se lit pas en entier (sa rubrique, sa quantité, son taux et son montant)", l.libelle));
        }
    }
    let somme: Option<Montant> = match soumises.is_empty() {
        true => None,
        false => soumises.iter().map(|l| l.montant).sum(),
    };
    let brut_du_cumul = b.cumuls.iter().find_map(|(n, c)| match (n, c) {
        (NomDeCumul::Brut, Cumul::Euros(e)) => e.periode,
        _ => None,
    });
    let brut = match (somme, brut_du_cumul) {
        (Some(s), _) if s != b.brut => Absente(format!("le brut lu ({}) n'est pas la somme des lignes ({})", euros(b.brut), euros(s))),
        (_, Some(x)) if x != b.brut => Absente(format!("le brut lu ({}) n'est pas celui du cumul de la période ({})", euros(b.brut), euros(x))),
        (Some(_), _) | (_, Some(_)) => Sure(b.brut),
        (None, None) => AVerifier(b.brut, "le brut se lit seul : aucune somme de lignes ni aucun cumul ne le recoupe".into(), OuElleSeLit::Brut),
    };
    if somme.is_some_and(|s| s != b.brut) {
        contredites.get_or_insert(format!("la somme des lignes ({}) n'est pas le brut lu ({})", euros(somme.into_iter().sum()), euros(b.brut)));
    }
    if soumises.is_empty() {
        incompletes.get_or_insert("aucune ligne de salaire ne se lit".into());
    }
    // Les lignes, quand elles se lisent toutes et s'accordent ; sinon pourquoi pas. Un refus des compteurs (une quantite
    // de cachets non entiere, une ligne en pourcentage) est une ligne qui ne se lit pas ; le disque et le logiciel
    // remontent.
    let lues: Result<Lignes, String> = match (contredites, incompletes) {
        (Some(c), _) => Err(c),
        (None, Some(i)) => Err(i),
        (None, None) => match lignes_comptees(b, catalogues.clone()) {
            Ok(l) => Ok(l),
            Err(e) => match e.classe {
                Some(socle::echec::Classe::Disque | socle::echec::Classe::DefautDuLogiciel) => return Err(e),
                _ => Err(e.phrase),
            },
        },
    };
    // Un nombre du tableau qui ne tombe pas dans sa colonne : ce que les lignes comptent est a verifier.
    let hors_colonne = b.avertissements.iter().find_map(|a| match a {
        Avertissement::Colonne(t) => Some(format!("un nombre du tableau ne tombe pas dans sa colonne ({})", t)),
        _ => None,
    });
    let du_cumul = |n: NomDeCumul| b.cumuls.iter().find(|(x, _)| *x == n).map(|(_, c)| c);
    let cachets_du_cumul = match du_cumul(NomDeCumul::Cachets) {
        Some(Cumul::Cachets(c)) => c.periode,
        _ => None,
    };
    let heures_du_cumul = match du_cumul(NomDeCumul::Heures) {
        Some(Cumul::Heures(c)) => c.periode,
        _ => None,
    };
    let jours_du_cumul = match du_cumul(NomDeCumul::Jours) {
        Some(Cumul::Jours(c)) => c.periode,
        _ => None,
    };
    // Le doute sur ce que comptent les lignes (`a_part` : celle qui ne se lit que dans son libelle), et ou il se lit.
    let toutes: Vec<String> = soumises.iter().map(|l| l.libelle.clone()).collect();
    let des_lignes = |a_part: Option<&String>| -> Option<(String, OuElleSeLit)> {
        match (a_part, &hors_colonne) {
            (Some(lib), _) => Some((format!("les heures de « {} » ne se lisent que dans la ligne, aucun cumul ne les recoupe", lib), OuElleSeLit::Lignes(vec![lib.clone()]))),
            (None, Some(d)) => Some((d.clone(), OuElleSeLit::Lignes(toutes.clone()))),
            (None, None) => None,
        }
    };
    // LES CACHETS.
    let cachets = match (&lues, cachets_du_cumul) {
        (Ok(l), Some(x)) if l.cachets.is_some_and(|c| c != x) => Absente(format!(
            "les lignes comptent {} cachet(s), le cumul de la période {}",
            nombre_ecrit(l.cachets),
            nombre_ecrit(Some(x))
        )),
        (Ok(l), Some(x)) if l.cachets.is_some() => Sure(x),
        (Ok(l), None) if l.cachets.is_some() => match (l.cachets, des_lignes(None)) {
            (Some(c), Some((d, ou))) => AVerifier(c, d, ou),
            (Some(c), None) => Sure(c),
            (None, _) => Absente("une ligne de cachets n'a pas de quantité".into()),
        },
        (_, Some(x)) => AVerifier(x, "les cachets ne se lisent que dans le cumul de la période".into(), OuElleSeLit::Cumul(NomDeCumul::Cachets)),
        (Err(r), None) => Absente(r.clone()),
        (Ok(_), None) => Absente("une ligne de cachets n'a pas de quantité".into()),
    };
    // LES HEURES, hors cachets ; le total du cumul compte les cachets convertis au forfait du catalogue.
    let forfait = catalogues?.rubrique(droit::catalogue::CACHET.code(), &b.periode.fin())?.heures_forfait;
    let total = |h: Heures, c: Cachets| -> Option<Heures> {
        match forfait {
            _ if c.est_nul() => Some(h),
            Some(f) => Some(h + socle::grandeurs::aux_heures_de_sa_case(c, f)),
            None => None,
        }
    };
    let sans_cachet = cachets.valeur().is_some_and(Cachets::est_nul);
    let (heures, enseignement) = match (&lues, heures_du_cumul) {
        (Ok(l), x) if !l.sans_duree && l.heures.is_some() && l.cachets.is_some() => {
            let (h, c) = (l.heures.into_iter().sum::<Heures>(), l.cachets.into_iter().sum::<Cachets>());
            let v = match x {
                Some(x) if total(h, c) == Some(x) => Sure(h),
                Some(x) => Absente(format!("les lignes comptent {} heure(s) et {} cachet(s), le cumul de la période {} heure(s)", nombre_ecrit(Some(h)), nombre_ecrit(Some(c)), nombre_ecrit(Some(x)))),
                None => match des_lignes(l.seules_lues.first()) {
                    Some((d, ou)) => AVerifier(h, d, ou),
                    None => Sure(h),
                },
            };
            let ens = v.valeur().and(l.enseignement).map(|e| e.min(h));
            (v, ens)
        }
        (_, Some(x)) if sans_cachet => (AVerifier(x, "les heures ne se lisent que dans le cumul de la période".into(), OuElleSeLit::Cumul(NomDeCumul::Heures)), None),
        (_, Some(_)) => (Absente("les heures ne se lisent que dans le cumul de la période, qui peut compter des cachets convertis".into()), None),
        (Err(r), None) => (Absente(r.clone()), None),
        (Ok(_), None) => (Absente("une ligne ne dit pas ses heures".into()), None),
    };
    // LES JOURS.
    let mut dates = b.jours_travailles.clone();
    dates.sort();
    dates.dedup();
    let de_la_periode = Jours::du_compte(socle::compte::Compte::de(b.periode.jours()));
    let des_dates = (!dates.is_empty()).then(|| Jours::du_compte(socle::compte::Compte::de(dates.iter())));
    let jours = match (des_dates, jours_du_cumul) {
        (_, Some(i)) if socle::grandeurs::entiere(i).is_none() || i > de_la_periode => Absente(format!("le cumul « Jours » ({}) n'est pas un nombre de jours de la période", nombre_ecrit(Some(i)))),
        (Some(d), Some(i)) if d == i => Sure(d),
        (Some(d), Some(i)) => Absente(format!("les dates travaillées disent {} jour(s), le cumul de la période {}", nombre_ecrit(Some(d)), nombre_ecrit(Some(i)))),
        (Some(d), None) if d == de_la_periode => Sure(d),
        (Some(d), None) => AVerifier(d, "les jours se comptent sur les dates travaillées, que rien d'autre ne recoupe".into(), OuElleSeLit::DatesTravaillees),
        (None, Some(i)) if i == de_la_periode => Sure(i),
        (None, Some(i)) => AVerifier(i, "les jours ne se lisent que dans le cumul de la période".into(), OuElleSeLit::Cumul(NomDeCumul::Jours)),
        (None, None) => Absente("aucun jour travaillé ne se lit".into()),
    };
    Ok(ValeursDUneImage {
        periode,
        brut,
        cachets: cachets.sans_zero(),
        heures: heures.sans_zero(),
        heures_enseignement: enseignement.map(sans_zero),
        jours: jours.sans_zero(),
    })
}

impl<G: Grandeur> ValeurDUneImage<G> {
    /// La meme, sans les zeros de sa partie decimale (`sans_zero`).
    fn sans_zero(self) -> ValeurDUneImage<G> {
        match self {
            ValeurDUneImage::Sure(g) => ValeurDUneImage::Sure(sans_zero(g)),
            ValeurDUneImage::AVerifier(g, d, ou) => ValeurDUneImage::AVerifier(sans_zero(g), d, ou),
            a => a,
        }
    }
}
