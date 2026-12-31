//! LES TABLEAUX D'UN PDF, lus par leurs cadres : chaque mot va dans la case que ses traits bornent.

use std::collections::{BTreeMap, BTreeSet};

use crate::description::Refus;
use crate::mesure::Mesure;
use crate::texte::{inspecter_page, Boite, SigneDuTexte};

/// Deux traits plus proches que cela n'en font qu'un, et une boite plus mince est un trait.
const EPAISSEUR: Mesure = Mesure::entier(3);

/// La plus grande largeur d'un double trait.
const DOUBLE_TRAIT: Mesure = Mesure::entier(14);

/// La marge d'une case.
const MARGE: Mesure = Mesure::entier(7);

/// Un trait droit : sa place, et d'ou a ou il va dans l'autre sens.
struct Trait {
    ou: Mesure,
    de: Mesure,
    a: Mesure,
}

/// LA CASE D'UN TABLEAU, par ses quatre bords.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Case {
    gauche: Mesure,
    droite: Mesure,
    bas: Mesure,
    haut: Mesure,
}

/// Les traits d'une page.
struct Cadres {
    debout: Vec<Trait>,
    couches: Vec<Trait>,
}

fn milieu(a: Mesure, b: Mesure) -> Mesure {
    a + (b - a) * Mesure::milliemes(500)
}

/// Les traits dont les places se touchent ont la meme ; ceux qui se suivent n'en font qu'un.
fn ranger(traits: &mut Vec<Trait>) {
    traits.sort_by_key(|t| t.ou);
    let mut place: Option<Mesure> = None;
    for t in traits.iter_mut() {
        match place {
            Some(p) if t.ou - p <= EPAISSEUR => t.ou = p,
            _ => place = Some(t.ou),
        }
    }
    traits.sort_by_key(|t| (t.ou, t.de));
    traits.dedup_by(|suivant, t| {
        let suit = suivant.ou == t.ou && suivant.de <= t.a + EPAISSEUR;
        if suit {
            t.a = t.a.max(suivant.a);
        }
        suit
    });
}

/// Les deux traits qui encadrent `ici`, parmi ceux qui passent a la hauteur `en`.
fn entre(traits: &[Trait], ici: Mesure, en: Mesure) -> [Option<&Trait>; 2] {
    let passent = || traits.iter().filter(|t| t.de - EPAISSEUR <= en && en <= t.a + EPAISSEUR);
    [passent().filter(|t| t.ou <= ici).max_by_key(|t| t.ou), passent().filter(|t| t.ou > ici).min_by_key(|t| t.ou)]
}

/// Les bords d'une case, des traits que ceux de l'autre sens touchent ; un tableau sans trait a son bord finit ou ils finissent.
fn bords(deux: [Option<&Trait>; 2], autres: [Option<&Trait>; 2]) -> Option<(Mesure, Mesure)> {
    let autres = || autres.into_iter().flatten();
    let [avant, apres] = deux.map(|t| t.filter(|t| autres().any(|a| a.de - EPAISSEUR <= t.ou && t.ou <= a.a + EPAISSEUR)));
    avant.or(apres)?;
    Some((avant.map(|t| t.ou).or_else(|| autres().map(|t| t.de).max())?, apres.map(|t| t.ou).or_else(|| autres().map(|t| t.a).min())?))
}

impl Cadres {
    /// Le fond d'une ligne de texte, a l'etroit dans celui de sa case, n'est pas un cadre.
    fn de(boites: &[Boite]) -> Cadres {
        let mince = |[x0, _, x1, _]: &Boite| *x1 - *x0 <= EPAISSEUR;
        let plate = |[_, y0, _, y1]: &Boite| *y1 - *y0 <= EPAISSEUR;
        let fonds: Vec<&Boite> = boites.iter().filter(|b| !mince(b) && !plate(b)).collect();
        let dans = |b: &Boite, f: &Boite| b != f && f[0] <= b[0] && b[0] - f[0] <= MARGE && b[2] <= f[2] && f[2] - b[2] <= MARGE && f[1] <= b[1] && b[3] <= f[3];
        let mut c = Cadres { debout: Vec::new(), couches: Vec::new() };
        for b in boites.iter().filter(|b| mince(b) || plate(b) || !fonds.iter().any(|f| dans(b, f))) {
            let [x0, y0, x1, y1] = *b;
            if !plate(b) {
                c.debout.extend([x0, x1].into_iter().map(|ou| Trait { ou, de: y0, a: y1 }));
            }
            if !mince(b) {
                c.couches.extend([y0, y1].into_iter().map(|ou| Trait { ou, de: x0, a: x1 }));
            }
        }
        ranger(&mut c.debout);
        ranger(&mut c.couches);
        c
    }

    fn case(&self, x: Mesure, y: Mesure) -> Option<Case> {
        let (debout, couches) = (entre(&self.debout, x, y), entre(&self.couches, y, x));
        let (gauche, droite) = bords(debout, couches)?;
        let (bas, haut) = bords(couches, debout)?;
        Some(Case { gauche, droite, bas, haut })
    }

    /// Le fond d'une rangee efface le trait de ses colonnes : une case se coupe la ou un trait voisin passe entre ses mots.
    fn couper(&mut self, lignes: &[Vec<Mot>]) {
        let mut cases: BTreeMap<Case, Vec<Boite>> = BTreeMap::new();
        for m in lignes.iter().flatten() {
            if let Some(c) = m.case(self) {
                cases.entry(c).or_default().push(m.place);
            }
        }
        let mut coupes = Vec::new();
        for (c, places) in &cases {
            let voisins = self.debout.iter().filter(|t| c.gauche + MARGE < t.ou && t.ou < c.droite - MARGE && t.de - EPAISSEUR <= c.haut && c.bas <= t.a + EPAISSEUR);
            for ou in voisins.map(|t| t.ou) {
                let avant = places.iter().filter(|p| p[0] < ou).map(|p| p[2]).max();
                let apres = places.iter().filter(|p| p[0] >= ou).map(|p| p[0]).min();
                if avant.zip(apres).is_some_and(|(a, b)| a <= ou && b - a >= MARGE) {
                    coupes.push(Trait { ou, de: c.bas, a: c.haut });
                }
            }
        }
        self.debout.extend(coupes);
        ranger(&mut self.debout);
    }
}

impl Case {
    /// Deux cases d'un meme tableau : elles se touchent, ou des cases vides les separent sur leur rangee.
    fn touche(&self, autre: &Case) -> bool {
        (self.bas, self.haut) == (autre.bas, autre.haut) || self.gauche <= autre.droite && autre.gauche <= self.droite && self.bas <= autre.haut && autre.bas <= self.haut
    }
}

/// Un mot, et ou il est.
struct Mot {
    texte: String,
    place: Boite,
}

impl Mot {
    fn case(&self, cadres: &Cadres) -> Option<Case> {
        let [x0, y0, x1, y1] = self.place;
        cadres.case(milieu(x0, x1), milieu(y0, y1) + Mesure::UN)
    }
}

fn mots_de(signes: &[SigneDuTexte], places: &[Option<crate::texte::Place>]) -> Vec<Mot> {
    let mut mots = Vec::new();
    let mut texte = String::new();
    let mut place: Option<Boite> = None;
    let mut finir = |texte: &mut String, place: &mut Option<Boite>| {
        if let (false, Some(place)) = (texte.is_empty(), place.take()) {
            mots.push(Mot { texte: std::mem::take(texte), place });
        }
        texte.clear();
    };
    for (s, p) in signes.iter().zip(places) {
        match s {
            SigneDuTexte::Caractere(c) if !c.is_whitespace() => texte.push(*c),
            SigneDuTexte::Inconnu(i) => texte.push_str(&i.code),
            SigneDuTexte::Caractere(_) => {
                finir(&mut texte, &mut place);
                continue;
            }
        }
        if let Some(p) = p {
            let b = p.base;
            place = Some(match place {
                Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
                None => b,
            });
        }
    }
    finir(&mut texte, &mut place);
    mots
}

/// Les cases d'une page, un tableau par ensemble de cases qui se touchent.
fn tableaux(cases: &BTreeMap<Case, String>) -> Vec<BTreeSet<Case>> {
    let mut faits: Vec<BTreeSet<Case>> = Vec::new();
    for c in cases.keys() {
        let (touches, mut restent): (Vec<_>, Vec<_>) = faits.into_iter().partition(|t| t.iter().any(|a| a.touche(c)));
        restent.push(touches.into_iter().flatten().chain([*c]).collect());
        faits = restent;
    }
    faits.retain(|t| t.iter().map(|c| c.gauche).collect::<BTreeSet<_>>().len() > 1);
    faits
}

/// Les rangees d'un tableau, de haut en bas ; une case se lit sur chaque rangee et chaque colonne qu'elle couvre.
fn rangees(tableau: &BTreeSet<Case>, cases: &BTreeMap<Case, String>, cadres: &Cadres) -> String {
    let lignes: Vec<Mesure> = tableau.iter().flat_map(|c| [c.bas, c.haut]).collect::<BTreeSet<_>>().into_iter().collect();
    let gauche = tableau.iter().map(|c| c.gauche).min();
    let droite = tableau.iter().map(|c| c.droite).max();
    let colonnes: Vec<Mesure> = cadres.debout.iter().map(|t| t.ou).chain(gauche).chain(droite).filter(|o| gauche <= Some(*o) && Some(*o) <= droite).collect::<BTreeSet<_>>().into_iter().collect();
    let de_la_colonne = |c: &[Mesure]| lignes.windows(2).rev().map(|l| cadres.case(milieu(c[0], c[1]), milieu(l[0], l[1]))).collect::<Vec<_>>();
    let mut colonnes: Vec<_> = colonnes.windows(2).filter(|c| c[1] - c[0] > DOUBLE_TRAIT).map(de_la_colonne).collect();
    colonnes.dedup();
    let mut dit = String::new();
    for i in 0..lignes.len() - 1 {
        let textes: Vec<&str> = colonnes
            .iter()
            .map(|c| match c[i].and_then(|c| cases.get(&c)) {
                Some(t) => t.as_str(),
                None => "",
            })
            .collect();
        if textes.iter().any(|t| !t.is_empty()) {
            dit.push_str(&format!("| {} |\n", textes.join(" | ")));
        }
    }
    dit
}

/// LE TEXTE D'UN PDF, chaque tableau en rangees de cases.
pub fn en_rangees(chemin: &std::path::Path) -> Result<String, Refus> {
    let (doc, _) = crate::lecture::ouvrir(chemin, true)?;
    let mut dit = String::new();
    for (numero, id) in doc.get_pages() {
        let page = inspecter_page(&doc, id).map_err(|r| r.reformuler(|m| format!("page {} : {}", numero, m)))?;
        let mut cadres = Cadres::de(&page.traces);
        let lignes: Vec<Vec<Mot>> = page.lignes.iter().map(|(s, p)| mots_de(s, p)).collect();
        cadres.couper(&lignes);
        let mut cases: BTreeMap<Case, String> = BTreeMap::new();
        for m in lignes.iter().flatten() {
            if let Some(c) = m.case(&cadres) {
                let t = cases.entry(c).or_default();
                if !t.is_empty() {
                    t.push(' ');
                }
                t.push_str(&m.texte);
            }
        }
        let mut restent = tableaux(&cases);
        let dans_un_tableau: BTreeSet<Case> = restent.iter().flatten().copied().collect();
        for l in &lignes {
            let mut hors = String::new();
            for m in l {
                match m.case(&cadres).filter(|c| dans_un_tableau.contains(c)) {
                    Some(c) => {
                        if let Some(i) = restent.iter().position(|t| t.contains(&c)) {
                            dit.push('\n');
                            dit.push_str(&rangees(&restent.remove(i), &cases, &cadres));
                            dit.push('\n');
                        }
                    }
                    None => hors.push_str(&format!("{} ", m.texte)),
                }
            }
            if !hors.is_empty() {
                dit.push_str(hors.trim_end());
                dit.push('\n');
            }
        }
        dit.push('\n');
    }
    Ok(dit)
}
