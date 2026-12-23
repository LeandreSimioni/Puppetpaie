//! LES LIBELLES COURTS : ce qu'un format de logiciel comptable a largeur bornee ecrit a la place d'un libelle trop long
//! pour sa zone. Une zone ne se coupe jamais (`etats_compta`) : une valeur qui ne tient pas fait refuser l'export, tant
//! qu'une valeur courte n'a pas ete validee pour elle. La valeur courte se valide par la compagnie (la route qui les
//! enregistre), une par libelle, par compte et pour le nom de la compagnie, pour chaque format ; le moteur en propose
//! une (`proposer`), qui n'est qu'une proposition : rien ne s'ecrit dans un export sans etre dans
//! `config/libelles-courts.json`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use socle::echec::{Classe, R};

/// Les libelles courts valides de la compagnie, sous sa racine.
pub const LIBELLES_COURTS: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/libelles-courts.json");

/// Les formats dont une zone de texte a une largeur que la notice borne (`etats_compta`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatBorne {
    Ximport,
    Oxygene,
    Sage,
    Quadra,
    Ebp,
}

impl FormatBorne {
    /// Le format d'export (`ximport`…), s'il borne ses zones de texte.
    pub fn de(format: crate::plan_comptable::FormatDExport) -> Option<FormatBorne> {
        use crate::plan_comptable::FormatDExport as F;
        match format {
            F::Ximport => Some(FormatBorne::Ximport),
            F::Oxygene => Some(FormatBorne::Oxygene),
            F::Sage => Some(FormatBorne::Sage),
            F::Quadra => Some(FormatBorne::Quadra),
            F::Ebp => Some(FormatBorne::Ebp),
            F::Csv | F::Tsv | F::Xlsx | F::Pdf | F::Html | F::Json | F::Fec | F::Pennylane => None,
        }
    }

    pub fn nom(self) -> &'static str {
        match self {
            FormatBorne::Ximport => "XIMPORT",
            FormatBorne::Oxygene => "Oxygène",
            FormatBorne::Sage => "Sage",
            FormatBorne::Quadra => "Quadra",
            FormatBorne::Ebp => "EBP",
        }
    }
}

/// Ce qu'une valeur courte remplace : le libelle d'une ecriture (sans son mois, qui s'y ajoute toujours), l'intitule
/// d'un compte, ou le nom de la compagnie (l'en-tete d'un fichier Sage).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quoi {
    Libelle,
    Compte,
    Compagnie,
}

/// Le fichier : par format, les libelles (le libelle long -> le court), les comptes (le numero -> l'intitule court) et
/// le nom de la compagnie (le nom long -> le court). Chaque table s'ecrit, vide comprise.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibellesCourts {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quoi: Option<String>,
    pub formats: BTreeMap<FormatBorne, Courts>,
}

/// Les valeurs courtes validees d'un format.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Courts {
    pub libelles: BTreeMap<String, String>,
    pub comptes: BTreeMap<String, String>,
    pub compagnie: BTreeMap<String, String>,
}

impl Courts {
    fn table(&mut self, quoi: Quoi) -> &mut BTreeMap<String, String> {
        match quoi {
            Quoi::Libelle => &mut self.libelles,
            Quoi::Compte => &mut self.comptes,
            Quoi::Compagnie => &mut self.compagnie,
        }
    }

    /// La valeur courte validee de `cle`, s'il y en a une.
    pub fn de(&self, quoi: Quoi, cle: &str) -> Option<&String> {
        match quoi {
            Quoi::Libelle => self.libelles.get(cle),
            Quoi::Compte => self.comptes.get(cle),
            Quoi::Compagnie => self.compagnie.get(cle),
        }
    }

    pub fn poser(&mut self, quoi: Quoi, cle: String, court: String) {
        self.table(quoi).insert(cle, court);
    }
}

/// Les libelles courts de la compagnie ; aucun si le fichier n'existe pas. Un fichier qui ne se lit pas refuse.
pub fn lire(racine: &Path) -> R<LibellesCourts> {
    let p = LIBELLES_COURTS.dans(racine);
    if !p.exists() {
        return Ok(LibellesCourts::default());
    }
    disque::forme::lire_fichier(&p, "Les libellés courts de la compagnie ne se lisent pas : les enregistrer à nouveau depuis les Exports.").map_err(|m| m.reclasser(Classe::Refuse))
}

/// Ecrit les libelles courts de la compagnie.
pub fn ecrire(racine: &Path, l: &LibellesCourts) -> R<()> {
    disque::ecriture::ecrire_json(&LIBELLES_COURTS.dans(racine), l, 2).map_err(|m| m.reclasser(Classe::Disque))
}

/// Une valeur trop longue pour sa zone, telle qu'un export l'a rencontree : ce qu'elle est, sa cle, son texte long, la
/// place qu'elle a (le mois d'un libelle compte a part), et la valeur courte validee qui la remplace, si elle tient.
#[derive(Debug, Clone)]
pub struct Depasse {
    pub quoi: Quoi,
    pub cle: String,
    pub long: String,
    pub largeur: usize,
    pub court: Option<String>,
}

/// Les mots qu'une proposition laisse tomber d'abord.
const MOTS_VIDES: [&str; 22] =
    ["le", "la", "les", "l'", "de", "des", "du", "d'", "et", "à", "a", "au", "aux", "en", "un", "une", "pour", "par", "sur", "sans", "avec", "ou"];

/// LA PROPOSITION D'UNE VALEUR COURTE, de `largeur` caracteres au plus, pour `long`. Une regle simple, dans cet ordre,
/// chaque pas seulement si le precedent ne suffit pas : ce qui est entre parentheses et la ponctuation (tirets compris) s'en vont ; puis
/// les mots vides (articles, prepositions, « et ») ; puis le mot le plus long de plus de cinq lettres (le dernier, a
/// egalite) se reduit a ses quatre premieres et un point, et ainsi de suite ; puis les derniers mots tombent ; un mot seul
/// qui ne tient toujours pas garde ses premieres lettres. Ce n'est qu'une proposition : la personne la garde ou la change.
pub fn proposer(long: &str, largeur: usize) -> String {
    let net = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let tient = |m: &[String]| m.join(" ").chars().count() <= largeur;
    let entier = net(long);
    if entier.chars().count() <= largeur {
        return entier;
    }
    // Ce qui est entre parentheses, et la ponctuation.
    let mut sans = String::new();
    let mut profondeur = 0usize;
    for c in entier.chars() {
        match c {
            '(' => profondeur += 1,
            ')' => profondeur = profondeur.saturating_sub(1),
            ',' | ';' | ':' | '.' | '—' | '–' if profondeur == 0 => sans.push(' '),
            _ if profondeur == 0 => sans.push(c),
            _ => {}
        }
    }
    let mut mots: Vec<String> = sans.split_whitespace().map(str::to_string).collect();
    if mots.is_empty() {
        mots = entier.split_whitespace().map(str::to_string).collect();
    }
    // Les mots vides, et l'elision d'un mot (l'Hotel -> Hotel).
    if !tient(&mots) {
        let pleins: Vec<String> = mots
            .iter()
            .filter(|m| !MOTS_VIDES.contains(&m.to_lowercase().as_str()))
            .map(|m| {
                let bas = m.to_lowercase();
                match ["l'", "d'", "l’", "d’"].iter().find(|e| bas.starts_with(*e)) {
                    Some(e) if m.chars().count() > e.chars().count() => m.chars().skip(e.chars().count()).collect(),
                    _ => m.clone(),
                }
            })
            .collect();
        if !pleins.is_empty() {
            mots = pleins;
        }
    }
    // Le mot le plus long, reduit a quatre lettres et un point, tant que cela ne suffit pas.
    while !tient(&mots) {
        let Some(i) = mots
            .iter()
            .enumerate()
            .filter(|(_, m)| m.chars().count() > 5 && !m.ends_with('.'))
            .max_by_key(|(i, m)| (m.chars().count(), *i))
            .map(|(i, _)| i)
        else {
            break;
        };
        mots[i] = format!("{}.", mots[i].chars().take(4).collect::<String>());
    }
    // Les derniers mots tombent.
    while !tient(&mots) && mots.len() > 1 {
        mots.pop();
    }
    let t = mots.join(" ");
    if t.chars().count() <= largeur {
        t
    } else {
        t.chars().take(largeur).collect()
    }
}

/// LES PROPOSITIONS DE PLUSIEURS VALEURS COURTES, sans doublon : `longs` (le texte long et la largeur de sa zone, dans
/// l'ordre ou l'ecran les montre) et `prises`, les valeurs courtes deja validees a cote, qu'une proposition ne redit pas.
/// Chacune est d'abord `proposer` ; celles qui tomberaient sur la meme valeur (entre elles, ou sur une valeur prise)
/// laissent les mots du debut que tout leur groupe partage et gardent ce qui est entre parentheses : c'est ce qui les
/// distingue (« Cotisations Urssaf — vieillesse plafonnée » et « … déplafonnée » : « vieillesse plaf. », « vieillesse
/// dépl. »). Si deux tombent encore ensemble, chacune apres la premiere prend son rang (« 2 », « 3 »).
pub fn proposer_sans_doublon(longs: &[(&str, usize)], prises: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = longs.iter().map(|(long, largeur)| proposer(long, *largeur)).collect();
    let mots = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    let en_double = |out: &[String], v: &str| out.iter().filter(|x| x.as_str() == v).count() > 1 || prises.contains(&v);
    // Les groupes d'une meme proposition qui tombe en double, chacun repropose sur ce qui distingue ses membres.
    let doubles: Vec<String> = out.iter().filter(|v| en_double(&out, v)).cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for v in doubles {
        let groupe: Vec<usize> = (0..out.len()).filter(|&i| out[i] == v).collect();
        let textes: Vec<Vec<String>> = groupe.iter().map(|&i| mots(longs[i].0)).collect();
        let commun = match groupe.len() {
            1 => 0,
            _ => (0..).take_while(|&k| textes.iter().all(|t| t.len() > k + 1 && t[k] == textes[0][k])).count(),
        };
        for (j, &i) in groupe.iter().enumerate() {
            let reste = textes[j][commun..].join(" ").replace(['(', ')'], "");
            out[i] = proposer(&reste, longs[i].1);
        }
    }
    // Ce qui tombe encore sur une valeur deja rendue ou prise prend le premier rang libre (« 2 », « 3 »).
    let mut rendues: std::collections::BTreeSet<String> = prises.iter().map(|p| p.to_string()).collect();
    for i in 0..out.len() {
        let mut rang = 1;
        while rendues.contains(&out[i]) {
            rang += 1;
            let suffixe = format!(" {}", rang);
            let place = longs[i].1.saturating_sub(suffixe.chars().count());
            out[i] = format!("{}{}", proposer(longs[i].0, place), suffixe);
        }
        rendues.insert(out[i].clone());
    }
    out
}
