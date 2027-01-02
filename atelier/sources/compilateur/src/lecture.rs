//! LA LECTURE : la phrase entiere, ou un refus qui dit quel morceau n'est pas compris.

use crate::arbre::{Arbre, Sorte, Unite};
use crate::langue::{Langue, Lien, Mot, Place, NOMBRE, NUMERO, SANS_EFFET};
use crate::mots::{au_feminin, decoupe, est_un_repere, s_accorde, s_ecrit, Morceau};
use rust_decimal::Decimal;
use std::collections::{BTreeMap, BTreeSet};

/// Ce qu'une phrase a donne : sa regle, les morceaux qu'un lien a lus sans leur donner d'effet, et ce qu'elle pouvait dire d'autre.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Lecture {
    pub regle: Arbre,
    pub sans_effet: Vec<String>,
    /// Les sens ecartes parce qu'un complement y tient a un mot plus lointain.
    pub autres_sens: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    MotsInconnus(Vec<String>),
    /// Aucun lien ne tient toute la phrase : les plus grands morceaux lus, chacun avec sa nature.
    Inacheve(Vec<(String, Vec<String>)>),
    PlusieursSens(Vec<String>),
    Repris(String),
}

impl std::fmt::Display for Refus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refus::MotsInconnus(m) => write!(f, "mots inconnus : {}", m.join(", ")),
            Refus::Inacheve(m) => {
                write!(f, "il manque un lien entre :")?;
                m.iter().try_for_each(|(t, n)| write!(f, "\n    « {} » ({})", t, n.join(", ")))
            }
            Refus::PlusieursSens(s) => write!(f, "{} sens :\n    {}", s.len(), s.join("\n    --\n    ").replace('\n', "\n    ")),
            Refus::Repris(r) => write!(f, "{}", r),
        }
    }
}

/// Ce qui depart deux lectures : les mots qu'un lien a dits un par un, puis le complement qui tient au mot le plus proche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Poids {
    dits: isize,
    pres: isize,
}

/// Ce qu'un morceau peut etre : par nature, ses lectures, et leur poids.
type Case = BTreeMap<String, BTreeMap<Lecture, Poids>>;

/// Une place d'un lien, remplie : son nom, ce qu'on y lit, ses mots dits un par un, et d'ou a ou.
type Posee<'b> = (&'b str, &'b Lecture, Poids, usize, usize);

struct Table<'a> {
    langue: &'a Langue,
    phrase: &'a str,
    morceaux: &'a [Morceau],
    cases: Vec<Vec<Case>>,
    /// Par nature, d'ou a ou elle se lit : les bouts de ce qui commence la, les debuts de ce qui finit la.
    bouts: BTreeMap<&'a str, Vec<Vec<usize>>>,
    debuts: BTreeMap<&'a str, Vec<Vec<usize>>>,
    /// Ou chaque mot d'un lien est dit dans la phrase, et les liens dont tous les mots y sont.
    ou_dits: BTreeMap<&'a str, Vec<bool>>,
    liens: Vec<&'a Lien>,
    /// Les noms qui commencent a chaque mot, le plus long d'abord : la facon ecrite, la premiere facon, le mot.
    noms: Vec<Vec<(&'a [String], &'a str, &'a Mot)>>,
    /// Le participe que chaque mot peut etre.
    participes: Vec<Option<&'a Mot>>,
}

/// Les mots qu'un morceau peut etre : lui-meme, et chaque mot du vocabulaire dont il est une forme.
fn lemmes<'a>(langue: &'a Langue, morceau: &'a str) -> BTreeSet<&'a str> {
    let seuls = |facons: &'a Vec<Vec<String>>| facons.iter().filter(|f| f.len() == 1).map(|f| f[0].as_str());
    let formes = langue.mots.iter().filter(|(facons, m)| seuls(facons).any(|f| s_ecrit(&m.nature, f, morceau)));
    formes.flat_map(|(facons, _)| seuls(facons)).chain([morceau]).collect()
}

impl<'a> Table<'a> {
    fn neuve(langue: &'a Langue, phrase: &'a str, morceaux: &'a [Morceau]) -> Table<'a> {
        let n = morceaux.len();
        let dits: Vec<BTreeSet<&str>> = morceaux.iter().map(|m| lemmes(langue, &m.mot)).collect();
        let mut ou_dits: BTreeMap<&str, Vec<bool>> = BTreeMap::new();
        let des_liens = langue.liens.iter().flat_map(|l| &l.places).filter_map(Place::mot);
        for m in des_liens {
            ou_dits.entry(m).or_insert_with(|| dits.iter().map(|l| l.contains(m)).collect());
        }
        let liens = langue.liens.iter().filter(|l| l.places.iter().filter_map(Place::mot).all(|m| ou_dits[m].contains(&true))).collect();
        let noms_de = |p: usize| {
            let la = &morceaux[p..];
            let noms = langue.mots.iter().filter(|(_, m)| m.nature == NOM).flat_map(|(facons, m)| facons.iter().map(move |x| (&x[..], facons[0][0].as_str(), m)));
            let mut ici: Vec<_> = noms.filter(|(x, ..)| x.len() <= la.len() && x.iter().zip(la).all(|(a, b)| s_ecrit(NOM, a, &b.mot))).collect();
            ici.sort_by_key(|(x, ..)| std::cmp::Reverse(x.len()));
            ici
        };
        let participe_de = |p: usize| langue.mots.iter().map(|(_, m)| m).find(|m| m.nature == PARTICIPE && s_accorde(&m.mot, &morceaux[p].mot));
        let natures = langue.liens.iter().flat_map(|l| &l.places).filter_map(|p| match p {
            Place::Piece { nature, .. } => Some(nature.as_str()),
            _ => None,
        });
        let bouts: BTreeMap<&str, Vec<Vec<usize>>> = natures.map(|m| (m, vec![Vec::new(); n + 1])).collect();
        Table { langue, phrase, morceaux, debuts: bouts.clone(), bouts, cases: vec![vec![Case::new(); n + 1]; n], ou_dits, liens, noms: (0..n).map(noms_de).collect(), participes: (0..n).map(participe_de).collect() }
    }

    fn pleine(langue: &'a Langue, phrase: &'a str, morceaux: &'a [Morceau]) -> Table<'a> {
        let mut table = Table::neuve(langue, phrase, morceaux);
        table.remplit();
        table
    }

    /// LES TEXTES QUE LA PHRASE NOMME, et pour quoi : « la taxe sur les salaires visee a l'article 231 » renvoie « a l'article 231 pour :
    /// taxe sur les salaires ». Une partie de son propre texte (« au premier alinea ») n'en est pas un autre.
    fn renvois(&self) -> Vec<String> {
        let n = self.morceaux.len();
        let un_texte = |i: usize, j: usize| (i..j).any(|k| self.cases[k][k + 1].keys().any(|nature| [NUMERO, TEXTE, CODE].contains(&nature.as_str())) && !self.est_une_partie(k)) && !(i - 1..j).any(|k| self.morceaux[k].mot == PRESENT);
        let (mut i, mut out) = (1, Vec::new());
        while i < n {
            let Some(j) = (i + 1..=n).rev().find(|j| self.cases[i][*j].contains_key(RENVOI) && un_texte(i, *j)) else {
                i += 1;
                continue;
            };
            // La preposition part avec le texte : « a l'article », « par le decret ».
            let ou = self.texte(i - 1, j);
            out.push(match i.checked_sub(2).and_then(|p| self.ce_qu_il_precise(p)) {
                Some(nom) => format!("{} pour : {}", ou, nom),
                None => ou.to_string(),
            });
            i = j;
        }
        out
    }

    /// Les mots qui enumerent ces gens-la, tous, avec leurs conditions.
    fn nommes(&self, gens: &[String]) -> Option<String> {
        let n = self.morceaux.len();
        let tous = |l: &Lecture| {
            let ceux = l.regle.gens(self.langue);
            l.regle.est_quelqu_un(self.langue) && gens.iter().all(|g| ceux.contains(g))
        };
        let lus = (0..n).flat_map(|i| (i + 1..=n).map(move |j| (i, j))).filter(|(i, j)| self.cases[*i][*j].values().any(|c| c.keys().any(tous)));
        let (i, j) = lus.max_by_key(|(i, j)| j - i)?;
        let debut = (i..j).find(|k| !["par", "le", "les", "la", "l'"].contains(&self.morceaux[*k].mot.as_str()))?;
        Some(self.texte(debut, j).to_string())
    }

    fn est_une_partie(&self, k: usize) -> bool {
        self.langue.mots.iter().any(|(facons, m)| m.est.as_deref() == Some(PARTIE) && facons.iter().any(|f| f.len() == 1 && s_ecrit(&m.nature, &f[0], &self.morceaux[k].mot)))
    }

    /// Le nom auquel se rapporte le participe ecrit en « i », avec ce qui le precise.
    fn ce_qu_il_precise(&self, i: usize) -> Option<&str> {
        self.participes[i]?;
        let mut debut = (0..i).rev().find(|d| self.noms[*d].iter().any(|(x, _, m)| x.len() <= i - d && self.se_rapporte(i, Some(&m.mot), *d, i)))?;
        // « les conditions et delais » : le participe parle des deux.
        let avant = |fin: usize| (0..fin).rev().find(|d| self.noms[*d].iter().any(|(x, ..)| x.len() == fin - d));
        if let Some(premier) = debut.checked_sub(1).filter(|et| self.morceaux[*et].mot == "et").and_then(avant) {
            debut = premier;
        }
        // « les delais qui sont fixes par » : les delais.
        let qui = i.checked_sub(2).filter(|q| *q > debut && self.morceaux[*q].mot == "qui" && self.ou_dits.get(ETRE).is_some_and(|ou| ou[q + 1]));
        Some(self.texte(debut, match qui {
            Some(q) => q,
            None => i,
        }))
    }

    fn texte(&self, i: usize, j: usize) -> &str {
        &self.phrase[self.morceaux[i].debut..self.morceaux[j - 1].fin]
    }

    fn mots_seuls(&self, i: usize, j: usize) -> Case {
        let mut case = Case::new();
        // Un nom de plusieurs mots l'emporte sur ses mots un a un : « plafond de la securite sociale ».
        let dits = 2 * (j - i - 1) as isize;
        let mut pose = |nature: &str, regle: Arbre| {
            case.entry(nature.to_string()).or_default().insert(Lecture { regle, sans_effet: Vec::new(), autres_sens: Vec::new() }, Poids { dits, pres: 0 });
        };
        let la = &self.morceaux[i..j];
        if let [seul] = la {
            if est_un_repere(&seul.mot) || seul.mot.contains('.') && seul.mot.starts_with(char::is_alphabetic) || seul.mot.chars().all(|c| "ivx".contains(c)) || (seul.mot.contains('-') || seul.mot.matches('.').count() > 1 || seul.mot.contains(char::is_alphabetic)) && seul.mot.starts_with(|c: char| c.is_ascii_digit()) {
                pose(NUMERO, Arbre::Mot(seul.mot.clone(), None));
            }
            if let Ok(n) = seul.mot.replace(',', ".").parse::<Decimal>() {
                pose(NOMBRE, Arbre::Nombre(n));
            }
        }
        for (facons, m) in &self.langue.mots {
            if facons.iter().any(|f| f.len() == la.len() && f.iter().zip(la).all(|(a, b)| s_ecrit(&m.nature, a, &b.mot))) {
                let arbre = match m.valeur {
                    Some(v) => Arbre::Nombre(v),
                    None => Arbre::Mot(m.mot.clone(), m.unite.as_deref().map(Unite::lue)),
                };
                pose(&m.nature, arbre);
            }
        }
        case
    }

    /// Les mots du lien, dans leur ordre, tiennent-ils de `i` a `j` ?
    fn tient(&self, lien: &Lien, i: usize, j: usize) -> bool {
        let mut ou = i;
        // Le premier et le dernier d'abord : ils sont a leur place, ou rien ne tient.
        let borde = match (lien.places.first(), lien.places.last()) {
            _ if lien.places.len() == 1 => true,
            (Some(a), Some(z)) => {
                let commence = match a {
                    Place::Piece { nature, .. } => self.bouts[nature.as_str()][i].first().is_some_and(|k| *k < j),
                    Place::Mot(m) | Place::Accorde(m, _) => self.ou_dits[m.as_str()][i],
                };
                commence
                    && match z {
                        Place::Piece { nature, .. } => self.debuts[nature.as_str()][j].first().is_some_and(|k| *k > i),
                        Place::Mot(m) | Place::Accorde(m, _) => self.ou_dits[m.as_str()][j - 1],
                    }
            }
            _ => false,
        };
        lien.places.len() <= j - i
            && borde
            && lien.places.iter().all(|p| {
                let trouve = match p.mot() {
                    Some(m) => self.ou_dits[m][ou..j].iter().position(|x| *x).map(|p| ou + p),
                    None => (ou < j).then_some(ou),
                };
                trouve.inspect(|p| ou = p + 1).is_some()
            })
    }

    /// Chaque facon de poser les places d'un lien de `i` a `j`.
    fn pose<'b>(&'b self, places: &'b [Place], i: usize, j: usize, deja: &mut Vec<Posee<'b>>, rend: &mut dyn FnMut(&[Posee<'b>])) {
        let Some((premiere, suite)) = places.split_first() else {
            if i == j {
                rend(deja);
            }
            return;
        };
        if i + places.len() > j {
            return;
        }
        match premiere {
            Place::Mot(m) => {
                if self.ou_dits[m.as_str()][i] {
                    self.pose(suite, i + 1, j, deja, rend);
                }
            }
            Place::Accorde(m, avec) => {
                let ecrit = &self.morceaux[i].mot;
                // Ce qui n'est pas un nom (« 36 % de… ») est masculin.
                let genre = deja.iter().find(|(n, ..)| n == avec).and_then(|(_, l, ..)| match l.regle.coeur() {
                    Some(c) => self.langue.genre(c),
                    None => Some(false),
                });
                let accorde = match (au_feminin(m, ecrit), genre) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                };
                if accorde && self.ou_dits[m.as_str()][i] {
                    self.pose(suite, i + 1, j, deja, rend);
                }
            }
            Place::Piece { nature, mesure, avec, nom } => {
                let porte = avec.as_ref().and_then(|a| deja.iter().find(|(n, ..)| n == a));
                if porte.is_some_and(|(_, l, _, d, f)| !self.se_rapporte(i, l.regle.coeur(), *d, *f)) {
                    return;
                }
                for k in self.bouts[nature.as_str()][i].iter().copied().filter(|k| if suite.is_empty() { *k == j } else { *k <= j - suite.len() }) {
                    for (lu, dits) in self.cases[i][k].get(nature).into_iter().flatten() {
                        if mesure.as_ref().is_some_and(|m| !matches!(lu.regle.sorte(), Some(Sorte::Valeur(u)) if u.to_string() == *m)) {
                            continue;
                        }
                        deja.push((nom, lu, *dits, i, k));
                        self.pose(suite, k, j, deja, rend);
                        deja.pop();
                    }
                }
            }
        }
    }

    /// Le participe ecrit en `i` se rapporte-t-il a ce nom : le plus proche qui s'accorde, entre `d` et `f` ?
    fn se_rapporte(&self, i: usize, nom: Option<&str>, d: usize, f: usize) -> bool {
        let ecrit = &self.morceaux[i].mot;
        let (Some(participe), Some(nom)) = (self.participes[i], nom) else { return true };
        let (feminin, pluriel) = (au_feminin(&participe.mot, ecrit), *ecrit != participe.mot && ecrit.ends_with('s'));
        // « servant a » ne s'accorde pas.
        if participe.mot.ends_with("ant") {
            return true;
        }
        let (mut proche, mut apres_un_nom) = (None, false);
        let mut p = d;
        while p < f {
            let ici = self.noms[p].iter().find(|(x, ..)| x.len() <= f - p);
            let Some((facon, premiere, mot)) = ici else {
                apres_un_nom = false;
                p += 1;
                continue;
            };
            // « taux », « conges payes » : le mot ne dit pas s'il est au pluriel.
            let accord_en_nombre = premiere.ends_with(['s', 'x']) || (self.morceaux[p].mot != *premiere) == pluriel;
            // « salaries intermittents » : le second precise le premier.
            let genre = self.langue.genre(&mot.mot);
            if !apres_un_nom && (genre.is_none() || genre == feminin) && accord_en_nombre {
                proche = Some(mot.mot.as_str());
            }
            apres_un_nom = true;
            p += facon.len();
        }
        proche == Some(nom)
    }

    fn monte(&self, lien: &Lien, pieces: &[Posee<'_>]) -> Option<(Lecture, Poids)> {
        let noms: Vec<(&str, &Arbre)> = pieces.iter().map(|(n, l, ..)| (*n, &l.regle)).collect();
        let regle = self.langue.etendue(lien.donne.monte(&noms)?);
        regle.sorte()?;
        let mut sans_effet: Vec<String> = pieces.iter().flat_map(|(_, l, ..)| l.sans_effet.clone()).collect();
        sans_effet.extend(pieces.iter().filter(|(n, ..)| *n != SANS_EFFET && !lien.donne.emploie(n)).map(|(_, _, _, i, k)| self.texte(*i, *k).to_string()));
        sans_effet.sort();
        let dits = lien.places.iter().filter(|p| !matches!(p, Place::Piece { .. })).count() as isize + pieces.iter().map(|(_, _, d, ..)| d.dits).sum::<isize>();
        // Une piece tient a celle qui la precede : plus celle-ci est longue, plus le mot qu'elle precise peut etre loin.
        let loin = pieces.iter().rev().skip(1).map(|(_, _, _, i, k)| (k - i) as isize).sum::<isize>();
        let pres = pieces.iter().map(|(_, _, d, ..)| d.pres).sum::<isize>() - loin;
        Some((Lecture { regle, sans_effet, autres_sens: Vec::new() }, Poids { dits: dits + lien.penche, pres }))
    }

    fn remplit(&mut self) {
        let n = self.morceaux.len();
        for longueur in 1..=n {
            for i in 0..=n - longueur {
                let j = i + longueur;
                let mut case = self.mots_seuls(i, j);
                // Un lien de plusieurs places ne lit que des morceaux plus courts, deja finis : il passe une fois.
                let mut neuves = Vec::new();
                for lien in self.liens.iter().filter(|l| (l.places.len() > 1 || l.places[0].mot().is_some()) && self.tient(l, i, j)) {
                    self.pose(&lien.places, i, j, &mut Vec::new(), &mut |p| neuves.extend(self.monte(lien, p).map(|(l, dits)| (lien.fait.as_str(), l, dits))));
                }
                // Un lien d'une seule place relit chaque lecture neuve, jusqu'a ce qu'il n'y en ait plus.
                let mut a_relire: Vec<(String, Lecture, Poids)> = case.iter().flat_map(|(n, s)| s.iter().map(|(l, d)| (n.clone(), l.clone(), *d))).collect();
                loop {
                    for (nature, l, dits) in neuves.drain(..) {
                        let ici = case.entry(nature.to_string()).or_default();
                        if ici.get(&l).is_none_or(|d| *d < dits) {
                            ici.insert(l.clone(), dits);
                            a_relire.push((nature.to_string(), l, dits));
                        }
                    }
                    if a_relire.is_empty() {
                        break;
                    }
                    for (lue, l, dits) in std::mem::take(&mut a_relire) {
                        for lien in &self.liens {
                            let [Place::Piece { nature, mesure, nom, .. }] = &lien.places[..] else { continue };
                            if *nature == lue && mesure.as_ref().is_none_or(|m| matches!(l.regle.sorte(), Some(Sorte::Valeur(u)) if u.to_string() == *m)) {
                                neuves.extend(self.monte(lien, &[(nom.as_str(), &l, dits, i, j)]).map(|(l, dits)| (lien.fait.as_str(), l, dits)));
                            }
                        }
                    }
                }
                // « l'article 9 », « le 15 novembre 2024 » : ce nombre numerote, il ne vaut rien.
                if longueur == 1 && self.numerote(i) {
                    case.retain(|nature, _| [NOMBRE, NUMERO].contains(&nature.as_str()));
                }
                // Le lien le plus precis l'emporte, morceau par morceau, parmi ce qui est de la meme sorte.
                for lectures in case.values_mut().filter(|l| l.len() > 1) {
                    let sortes: Vec<(Option<Sorte>, Vec<Sorte>)> = lectures.keys().map(|l| (l.regle.sorte(), l.regle.attendues())).collect();
                    let mut plus: BTreeMap<&(Option<Sorte>, Vec<Sorte>), isize> = BTreeMap::new();
                    for (s, d) in sortes.iter().zip(lectures.values()) {
                        let p = plus.entry(s).or_insert(d.dits);
                        *p = (*p).max(d.dits);
                    }
                    // Un nom est la suite de ses mots : ou s'accroche un complement ne change ni le nom, ni le calcul.
                    let mut dites = BTreeSet::new();
                    let mut sorte = sortes.iter();
                    lectures.retain(|l, d| sorte.next().is_some_and(|s| plus.get(s) == Some(&d.dits) && dites.insert((s, l.regle.coeur().map(str::to_string), suite_de_mots(&l.regle)))));
                }
                for nature in case.keys() {
                    if let Some(b) = self.bouts.get_mut(nature.as_str()) {
                        b[i].push(j);
                    }
                    if let Some(b) = self.debuts.get_mut(nature.as_str()) {
                        b[j].insert(0, i);
                    }
                }
                self.cases[i][j] = case;
            }
        }
    }

    fn numerote(&self, i: usize) -> bool {
        let chiffres = |m: &str| !m.is_empty() && m.chars().all(|c| c.is_ascii_digit());
        let Some(avant) = i.checked_sub(1).map(|k| self.morceaux[k].mot.as_str()) else { return false };
        let un_mois = self.langue.mots.iter().any(|(f, x)| x.nature == "nom-de-mois" && f.iter().any(|f| f.len() == 1 && f[0] == avant));
        chiffres(&self.morceaux[i].mot) && (["article", "articles", "paragraphe"].contains(&avant) || un_mois && self.morceaux[i].mot.len() == 4)
    }

    /// Les plus grands morceaux lus, de gauche a droite.
    fn morceaux_lus(&self) -> Vec<(String, Vec<String>)> {
        let n = self.morceaux.len();
        let (mut i, mut out) = (0, Vec::new());
        while i < n {
            let j = (i + 1..=n).rev().find(|j| !self.cases[i][*j].is_empty());
            let (j, natures) = match j {
                Some(j) => (j, self.cases[i][j].keys().cloned().collect()),
                None => (i + 1, vec!["?".to_string()]),
            };
            out.push((self.texte(i, j).to_string(), natures));
            i = j;
        }
        out
    }
}

/// Combien de mots fait la puce qui commence ici : « 1° », « a) », « - » ; rien, s'il n'y en a pas.
fn puce(la: &[Morceau]) -> Option<usize> {
    let dit = |m: &Morceau, fins: &[&str]| fins.contains(&m.mot.as_str());
    match la {
        [m, ..] if dit(m, &["-", "–", "•"]) => Some(1),
        [n, f, ..] if dit(f, &["°"]) && n.mot.chars().all(|c| c.is_ascii_digit()) => Some(2),
        [n, f, ..] if dit(f, &[")"]) && (n.mot.chars().nth(1).is_none() || n.mot.chars().all(|c| c.is_ascii_digit())) => Some(2),
        _ => None,
    }
}

/// « : 1° A ; 2° B ; 3° C » se lit « A, B et C ».
fn en_ligne(morceaux: Vec<Morceau>) -> Vec<Morceau> {
    let separe = |i: usize| morceaux[i].mot == ";" && puce(&morceaux[i + 1..]).is_some();
    let Some(debut) = (0..morceaux.len()).find(|i| morceaux[*i].mot == ":" && puce(&morceaux[i + 1..]).is_some()) else { return morceaux };
    let Some(derniere) = (debut..morceaux.len()).rev().find(|i| separe(*i)) else { return morceaux };
    let (mut i, mut out) = (0, Vec::new());
    while i < morceaux.len() {
        let m = &morceaux[i];
        if i == debut || i > debut && separe(i) {
            if i > debut {
                out.push(Morceau { mot: if i == derniere { "et" } else { "," }.to_string(), ..m.clone() });
            }
            i += 1;
            i += puce(&morceaux[i..]).into_iter().sum::<usize>();
        } else {
            out.push(m.clone());
            i += 1;
        }
    }
    out
}

/// Une regle, chaque nom reduit a ses mots.
fn suite_de_mots(regle: &Arbre) -> String {
    regle.sans_rattachement().to_string()
}

/// La nature d'un nom avec ce qui le precise.
pub(crate) const GROUPE: &str = "groupe";
/// Ce qui entre dans un calcul : une valeur, un compte.
pub(crate) const TERME: &str = "terme";

/// La nature des noms, et celle des participes qui s'accordent avec eux.
pub(crate) const NOM: &str = "nom";
const PARTICIPE: &str = "participe";

/// Les natures d'un texte qu'on nomme, et la sorte d'un morceau de texte (« alinéa »).
const RENVOI: &str = "renvoi";
const TEXTE: &str = "texte";
const CODE: &str = "code";
const PARTIE: &str = "partie d'un texte";
/// « le present article » : celui qu'on lit.
const PRESENT: &str = "présent";
const ETRE: &str = "être";

/// La nature des mots qui relient sans rien changer.
pub(crate) const LIAISON: &str = "liaison";

/// La nature d'un mot dont les autres facons se lisent comme lui, partout : « ainsi que » pour « et ».
pub(crate) const SYNONYME: &str = "synonyme";

/// La nature que la phrase entiere doit avoir.
pub const REGLE: &str = "règle";

/// La nature d'un titre, quand la phrase entiere ne regle rien.
const INTITULE: &str = "intitulé";

/// Une phrase d'un article : telle qu'elle s'ecrit, ce qu'elle a donne, et les textes qu'elle nomme.
pub(crate) struct PhraseLue {
    pub ecrite: String,
    pub lecture: Result<Lecture, Refus>,
    pub renvois: Vec<String>,
    /// Ceux que la phrase enumere, tels qu'elle les dit : « les associations, les mutuelles lorsqu'elles… ».
    pub nommes: Option<String>,
}

/// Ce dont les phrases d'avant ont parle, la derniere d'abord : ce que « il », « ce montant » reprennent.
fn deja_dit<'a>(lues: impl DoubleEndedIterator<Item = &'a Lecture>) -> Vec<&'a Arbre> {
    lues.rev().flat_map(|l| l.regle.sujet().into_iter().chain([&l.regle])).collect()
}

impl Langue {
    fn lit_une_phrase(&self, table: &Table<'_>, avant: &[&Arbre]) -> Result<Lecture, Refus> {
        let n = table.morceaux.len();
        // Le lien le plus precis l'emporte : « dans la limite de » n'est pas « dans » suivi d'un nom.
        let entieres = |nature: &str| table.cases[0][n].get(nature).into_iter().flatten().filter(|(l, _)| l.regle.sorte() == Some(Sorte::Regle)).collect();
        let mut toutes: Vec<(&Lecture, &Poids)> = entieres(REGLE);
        if toutes.is_empty() {
            toutes = entieres(INTITULE);
        }
        let plus = toutes.iter().map(|(_, d)| d.dits).max();
        let meilleures = toutes.into_iter().filter(|(_, d)| Some(d.dits) == plus);
        // Chaque lecture retrouve de quoi parlent « il », « son », « celui » ; celles qui n'y arrivent pas cedent aux autres.
        let (mut lues, mut fautes) = (Vec::new(), Vec::new());
        for (l, poids) in meilleures {
            match l.regle.resolu().reprises(avant, self) {
                Ok(regle) => {
                    let regle = regle.conditions_sorties().resolu().paliers();
                    // « elle est comprise entre 50 % et… » : une fois « elle » nommee, des euros ne se comparent pas a un pourcentage.
                    match regle.sorte() {
                        Some(Sorte::Regle) => lues.push((Lecture { regle, sans_effet: l.sans_effet.clone(), autres_sens: Vec::new() }, poids.pres)),
                        _ => fautes.push(format!("« {} » : les mesures ne vont pas ensemble", regle)),
                    }
                }
                Err(f) => fautes.push(f),
            }
        }
        if lues.iter().any(|(l, _)| !l.regle.reste_repris()) {
            lues.retain(|(l, _)| !l.regle.reste_repris());
        }
        // Un nom est la suite de ses mots : a quel mot du nom un complement se rattache ne change pas le calcul.
        let dite = |l: &Lecture| suite_de_mots(&l.regle);
        lues.sort_by_key(|(l, pres)| (dite(l), l.sans_effet.len(), -pres));
        lues.dedup_by_key(|(l, _)| dite(l));
        // A calcul different, la lecture qui laisse le moins de mots sans effet, puis celle ou chaque complement tient au mot le plus proche.
        lues.sort_by_key(|(l, pres)| (l.sans_effet.len(), -pres));
        let rang = |(l, pres): &(Lecture, isize)| (l.sans_effet.len(), -pres);
        let premieres = lues.first().map(rang).map(|r| lues.iter().filter(|l| rang(l) == r).count());
        let mut suite = lues.into_iter().map(|(l, _)| l);
        match (premieres, suite.next()) {
            (Some(1), Some(seule)) => Ok(Lecture { autres_sens: suite.filter(|l| l.sans_effet.len() == seule.sans_effet.len()).map(|l| l.regle.to_string()).collect(), ..seule }),
            (Some(n), Some(une)) => Err(Refus::PlusieursSens(std::iter::once(une).chain(suite).take(n).map(|l| l.regle.to_string()).collect())),
            _ => Err(match fautes.pop() {
                Some(f) => Refus::Repris(f),
                None => Refus::Inacheve(table.morceaux_lus()),
            }),
        }
    }

    /// Un morceau de texte, lu comme une piece de cette nature : la lecture la plus precise.
    pub(crate) fn lit_comme(&self, texte: &str, nature: &str) -> Option<Arbre> {
        let morceaux = decoupe(texte);
        if morceaux.is_empty() || morceaux.iter().any(|m| m.mot.chars().any(char::is_alphabetic) && !self.connait(&m.mot)) {
            return None;
        }
        let table = Table::pleine(self, texte, &morceaux);
        let lues = table.cases[0][morceaux.len()].get(nature)?;
        lues.iter().max_by_key(|(_, d)| **d).map(|(l, _)| l.regle.resolu())
    }

    /// Un texte, phrase par phrase : chaque phrase rend sa regle, ou le texte entier se refuse.
    pub fn lit(&self, texte: &str) -> Result<Vec<Lecture>, Refus> {
        let (morceaux, ecartes, _) = self.prets(texte);
        let inconnus = self.inconnus(&morceaux);
        if !inconnus.is_empty() {
            return Err(Refus::MotsInconnus(inconnus));
        }
        let mut lues: Vec<Lecture> = Vec::new();
        for p in morceaux.split(|m| m.mot == ".").filter(|p| !p.is_empty()) {
            let lue = self.lit_une_phrase(&Table::pleine(self, texte, p), &deja_dit(lues.iter()))?;
            lues.push(lue);
        }
        if let Some(premiere) = lues.first_mut() {
            premiere.sans_effet.extend(ecartes);
        }
        Ok(lues)
    }

    /// Un article, phrase par phrase : celle qui ne se lit pas le dit, et n'arrete pas les autres.
    pub(crate) fn lit_un_article(&self, alineas: &[String]) -> Vec<PhraseLue> {
        let mut lues: Vec<PhraseLue> = Vec::new();
        for texte in alineas {
            let (morceaux, mut ecartes, cites) = self.prets(texte);
            let mut cites = cites.into_iter().peekable();
            for p in morceaux.split(|m| m.mot == ".").filter(|p| !p.is_empty()) {
                let table = Table::pleine(self, texte, p);
                let inconnus = self.inconnus(p);
                let lecture = if inconnus.is_empty() {
                    self.lit_une_phrase(&table, &deja_dit(lues.iter().filter_map(|l| l.lecture.as_ref().ok())))
                } else {
                    Err(Refus::MotsInconnus(inconnus))
                };
                let lecture = lecture.map(|mut l| {
                    l.sans_effet.append(&mut ecartes);
                    l
                });
                let gens = lecture.as_ref().ok().map(|l| l.regle.gens_d_une_condition(self)).filter(|g| g.len() > 1);
                let nommes = gens.and_then(|g| table.nommes(&g));
                // Un texte cite entre parentheses est cite par la phrase qui le precede.
                let fin = p[p.len() - 1].fin;
                let suite = texte[fin..].find('.').map_or(texte.len(), |k| fin + k);
                let mut renvois = table.renvois();
                while let Some((_, dit)) = cites.next_if(|(ou, _)| *ou < suite.max(fin)) {
                    renvois.push(format!("à {}", dit));
                }
                lues.push(PhraseLue { ecrite: table.texte(0, p.len()).to_string(), lecture, renvois, nommes });
            }
        }
        lues
    }

    /// Les mots d'un texte, prets a se lire ; et ceux qu'on a mis de cote.
    fn prets(&self, texte: &str) -> (Vec<Morceau>, Vec<String>, Vec<(usize, String)>) {
        let (morceaux, cites) = self.sans_les_citations(decoupe(texte), texte);
        let (morceaux, ecartes) = self.sans_les_mots_de_liaison(self.sans_synonyme(en_ligne(morceaux)));
        (morceaux, ecartes, cites)
    }

    /// « (CGI, art. 155, IV) », « (voir § 140) » : la parenthese ne fait que citer un texte ; elle quitte la phrase et se garde, avec sa place.
    fn sans_les_citations(&self, morceaux: Vec<Morceau>, texte: &str) -> (Vec<Morceau>, Vec<(usize, String)>) {
        let (mut i, mut out, mut cites) = (0, Vec::new(), Vec::new());
        while i < morceaux.len() {
            let fin = (morceaux[i].mot == "(").then(|| (i + 1..morceaux.len()).find(|k| ["(", ")"].contains(&morceaux[*k].mot.as_str()))).flatten();
            match fin.filter(|f| morceaux[*f].mot == ")" && self.ne_fait_que_citer(&morceaux[i + 1..*f])) {
                Some(f) => {
                    cites.push((morceaux[i].debut, texte[morceaux[i + 1].debut..morceaux[f - 1].fin].trim_start_matches("voir ").to_string()));
                    i = f + 1;
                }
                None => {
                    out.push(morceaux[i].clone());
                    i += 1;
                }
            }
        }
        (out, cites)
    }

    fn ne_fait_que_citer(&self, la: &[Morceau]) -> bool {
        const RELIENT: [&str; 20] = ["le", "de", "à", "et", "ou", ",", ";", "°", "n", "voir", "article", "suivant", "même", "présent", "ci-dessus", "ci-dessous", "ci-après", "-", ".", "er"];
        let un_mois = |m: &str| self.mots.iter().any(|(f, x)| x.nature == "nom-de-mois" && f.iter().any(|f| f.len() == 1 && f[0] == m));
        let un_article = |m: &str| est_un_repere(m) || m.contains('.') && m.starts_with(char::is_alphabetic) && m.len() > 1;
        let (mut i, mut un_texte, mut un_numero) = (0, false, false);
        while i < la.len() {
            let m = &la[i].mot;
            let des_textes = self.mots.iter().filter(|(_, x)| [TEXTE, CODE, "partie-de-texte"].contains(&x.nature.as_str())).flat_map(|(f, _)| f);
            let nomme = des_textes.filter(|f| f.len() <= la.len() - i && f.iter().zip(&la[i..]).all(|(a, b)| s_ecrit(TEXTE, a, &b.mot))).map(Vec::len).max();
            let numero = un_article(m) || m.starts_with(|c: char| c.is_ascii_digit()) || m.chars().all(|c| "ivx".contains(c)) || m.chars().count() == 1 && m.chars().all(char::is_alphabetic);
            un_texte |= nomme.is_some() || m == "article" || un_article(m);
            un_numero |= numero;
            i += match nomme {
                Some(n) => n,
                None if numero || RELIENT.contains(&m.as_str()) || un_mois(m) => 1,
                None => return false,
            };
        }
        un_texte && un_numero
    }

    fn inconnus(&self, morceaux: &[Morceau]) -> Vec<String> {
        morceaux.iter().filter(|m| m.mot.chars().any(char::is_alphabetic) && !m.mot.contains('.') && !self.connait(&m.mot)).map(|m| m.mot.clone()).collect()
    }

    /// Chaque synonyme, dit par le mot qu'il remplace ; le plus long d'abord.
    fn sans_synonyme(&self, morceaux: Vec<Morceau>) -> Vec<Morceau> {
        let synonymes: Vec<(&Vec<String>, &Vec<String>)> = self.mots.iter().filter(|(_, m)| m.nature == SYNONYME).flat_map(|(f, _)| f[1..].iter().map(move |x| (x, &f[0]))).collect();
        let (mut i, mut out) = (0, Vec::new());
        while i < morceaux.len() {
            let la = &morceaux[i..];
            let dit = synonymes.iter().filter(|(x, _)| x.len() <= la.len() && x.iter().zip(la).all(|(a, b)| s_ecrit(SYNONYME, a, &b.mot))).max_by_key(|(x, _)| x.len());
            match dit {
                Some((x, mots)) => {
                    let (debut, fin) = (la[0].debut, la[x.len() - 1].fin);
                    out.extend(mots.iter().map(|m| Morceau { mot: m.clone(), debut, fin }));
                    i += x.len();
                }
                None => {
                    out.push(la[0].clone());
                    i += 1;
                }
            }
        }
        out
    }

    /// Le texte sans son reperage (« III. - », « 2° ») ni les mots qui relient sans rien changer (« toutefois ») : ils se disent.
    fn sans_les_mots_de_liaison(&self, morceaux: Vec<Morceau>) -> (Vec<Morceau>, Vec<String>) {
        let repere = |m: &Morceau| m.mot.chars().all(|c| "0123456789ivx".contains(c) || "-–—―°.)•".contains(c));
        // « A. - », « b) » : une lettre, puis sa ponctuation.
        let lettre = matches!(&morceaux[..], [l, p, ..] if l.mot.chars().count() == 1 && l.mot.chars().all(char::is_alphabetic) && (p.mot == "." || p.mot == ")"));
        // « [2] », l'appel de la note que le texte donne.
        let note = matches!(&morceaux[..], [a, n, b, ..] if a.mot == "[" && b.mot == "]" && n.mot.chars().all(|c| c.is_ascii_digit()));
        let morceaux = if note { morceaux.into_iter().skip(3).collect() } else { morceaux };
        let tete = usize::from(lettre) + morceaux.iter().skip(usize::from(lettre)).take_while(|m| repere(m)).count();
        let tete = if morceaux[..tete].iter().any(|m| !m.mot.chars().all(char::is_alphanumeric)) { tete } else { 0 };
        let queue = morceaux.iter().rev().take_while(|m| matches!(m.mot.as_str(), ";" | "." | ":")).count();
        let fin = morceaux.len() - queue;
        let liaisons: Vec<&Vec<String>> = self.mots.iter().filter(|(_, mot)| mot.nature == LIAISON).flat_map(|(f, _)| f).collect();
        let (mut ecartes, mut restent) = (Vec::new(), Vec::new());
        let mut suite = morceaux.into_iter().take(fin).skip(tete).collect::<Vec<_>>();
        while !suite.is_empty() {
            let dite = liaisons.iter().filter(|f| f.len() <= suite.len() && f.iter().zip(&suite).all(|(a, b)| *a == b.mot)).map(|f| f.len()).max();
            let Some(longueur) = dite else {
                restent.push(suite.remove(0));
                continue;
            };
            let apres = suite.split_off(longueur);
            // « est arrondi, s'il y a lieu, a » : ses deux virgules partent avec lui.
            if apres.first().is_some_and(|m| m.mot == ",") && restent.last().is_some_and(|m: &Morceau| m.mot == ",") {
                restent.pop();
                suite.extend(apres.into_iter().skip(1));
                let suivent = suite.split_off(longueur);
                ecartes.push(suite.iter().map(|m| m.mot.as_str()).collect::<Vec<_>>().join(" "));
                suite = suivent;
                continue;
            }
            ecartes.push(suite.iter().map(|m| m.mot.as_str()).collect::<Vec<_>>().join(" "));
            suite = apres;
        }
        // « peut, toutefois, exceder » : ses virgules partent avec lui.
        let mut out: Vec<Morceau> = Vec::new();
        for m in restent {
            let bord = m.mot == "," && out.last().is_none_or(|d| d.mot == "," || d.mot == ".");
            if !bord {
                out.push(m);
            }
        }
        (out, ecartes)
    }

    /// Un nom est feminin, masculin, ou le vocabulaire ne le dit pas.
    pub(crate) fn genre(&self, mot: &str) -> Option<bool> {
        self.nom(mot).and_then(|m| m.genre.as_deref()).map(|g| g == "f")
    }

    fn connait(&self, morceau: &str) -> bool {
        est_un_repere(morceau) || morceau.chars().all(|c| "ivx".contains(c)) || morceau.starts_with(|c: char| c.is_ascii_digit()) || self.mots.iter().any(|(facons, m)| facons.iter().flatten().any(|f| s_ecrit(&m.nature, f, morceau)))
    }
}
