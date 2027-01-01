//! CE QUE LE COMPILATEUR A COMPRIS, REDIT EN FRANCAIS depuis la formule seule : a comparer avec la phrase du texte.

use crate::arbre::{Arbre, Operation as O, Sorte};
use crate::Langue;
use rust_decimal::Decimal;

/// Un nom dit : sa phrase, et ce qui accorde le verbe.
struct Nom {
    dit: String,
    feminin: bool,
    pluriel: bool,
}

/// Une forme qu'aucun mot ne dit encore.
type Dit = Result<String, String>;

fn voyelle(mot: &str) -> bool {
    mot.chars().next().is_some_and(|c| "aeiouyéèêâîôûhœ".contains(c))
}

/// « 5,5 », « 1 250 ».
fn nombre(n: &Decimal) -> String {
    let n = n.normalize().to_string();
    let (entier, reste) = match n.split_once('.') {
        Some((e, r)) => (e.to_string(), format!(",{}", r)),
        None => (n.clone(), String::new()),
    };
    let chiffres: Vec<char> = entier.chars().collect();
    let range = chiffres.rchunks(3).rev().map(|t| t.iter().collect::<String>()).collect::<Vec<_>>().join(" ");
    format!("{}{}", range, reste)
}

/// Le pluriel du nom et de ses qualites, jusqu'au complement.
fn pluriel(nom: &str) -> String {
    let mut complement = false;
    nom.split(' ')
        .map(|m| {
            complement |= ["de", "du", "des", "à", "au", "en", "sur", "pour", "par"].contains(&m) || m.contains('\'');
            match m {
                "€" => "euros".to_string(),
                _ if complement || m.ends_with(['s', 'x', 'z']) => m.to_string(),
                _ if m.ends_with("al") => format!("{}ux", &m[..m.len() - 1]),
                _ if m.ends_with("au") || m.ends_with("eu") => format!("{}x", m),
                _ => format!("{}s", m),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn de(nom: &str) -> String {
    if let Some(n) = nom.strip_prefix("le ") {
        return format!("du {}", n);
    }
    if let Some(n) = nom.strip_prefix("les ") {
        return format!("des {}", n);
    }
    if voyelle(nom) { format!("d'{}", nom) } else { format!("de {}", nom) }
}

fn a(nom: &str) -> String {
    if let Some(n) = nom.strip_prefix("le ") {
        return format!("au {}", n);
    }
    if let Some(n) = nom.strip_prefix("les ") {
        return format!("aux {}", n);
    }
    format!("à {}", nom)
}

fn que(phrase: &str) -> String {
    if voyelle(phrase) { format!("qu'{}", phrase) } else { format!("que {}", phrase) }
}

fn si(phrase: &str) -> String {
    if phrase.starts_with("il ") { format!("s'{}", phrase) } else { format!("si {}", phrase) }
}

/// « 5 % », quand une division par cent en est un.
fn pour_cent(x: &Arbre) -> Option<String> {
    match x {
        Arbre::Fait(O::Divise, p) => match &p[..] {
            [Arbre::Nombre(n), Arbre::Nombre(c)] if *c == Decimal::ONE_HUNDRED => Some(format!("{} %", nombre(n))),
            _ => None,
        },
        _ => None,
    }
}

impl Langue {
    /// La regle, redite en phrases.
    pub fn redite(&self, regle: &Arbre) -> Dit {
        Ok(self.regle(regle)?.iter().map(|p| {
            let mut lettres = p.chars();
            match lettres.next() {
                Some(c) => format!("{}{}.", c.to_uppercase(), lettres.as_str()),
                None => String::new(),
            }
        }).collect::<Vec<_>>().join("\n"))
    }

    fn regle(&self, r: &Arbre) -> Result<Vec<String>, String> {
        let Arbre::Fait(o, p) = r else { return Err(format!("« {} » n'est pas une regle", r)) };
        let chaque = |x: &Arbre, f: &dyn Fn(String) -> String| -> Result<Vec<String>, String> { Ok(self.regle(x)?.into_iter().map(f).collect()) };
        Ok(match (o, &p[..]) {
            (O::Et | O::Autrement, [x, y]) => {
                // « si A, X ; sinon, Y » : le cas contraire ne redit pas sa condition.
                let contraire = match (x, y) {
                    (Arbre::Fait(O::Si, c), Arbre::Fait(O::Si, d)) if matches!(&d[0], Arbre::Fait(O::Non, n) if n[0] == c[0]) => Some(&d[1]),
                    _ if *o == O::Autrement => Some(y),
                    _ => None,
                };
                let mut phrases = self.regle(x)?;
                match contraire {
                    Some(y) => phrases.extend(chaque(y, &|s| format!("sinon, {}", s))?),
                    None => phrases.extend(self.regle(y)?),
                }
                phrases
            }
            (O::Si, [c, x]) => {
                // « sauf faute grave » se dit a la fin, apres la regle.
                match c {
                    Arbre::Fait(O::Non, n) if matches!(n[0], Arbre::Fait(O::Pour, _)) => {
                        let c = self.cadre(&n[0])?;
                        chaque(x, &|s| format!("{}, sauf {}", s, c))?
                    }
                    _ => {
                        let c = self.cadre(c)?;
                        chaque(x, &|s| format!("{}, {}", c, s))?
                    }
                }
            }
            (O::Deroge, [t, x]) => {
                let t = a(&self.nom_dit(t)?.dit);
                chaque(x, &|s| format!("par dérogation {}, {}", t, s))?
            }
            (O::Apropos, [n, x]) => {
                let n = self.nom_dit(n)?.dit;
                chaque(x, &|s| format!("pour {}, {}", n, s))?
            }
            (O::AuPlusTard, [x, q]) => {
                let q = self.quand(q)?;
                chaque(x, &|s| format!("{}, au plus tard {}", s, q))?
            }
            (O::AuPlusTot, [x, q]) => {
                let q = self.quand(q)?;
                chaque(x, &|s| format!("{}, au plus tôt {}", s, q))?
            }
            (O::Egal, [x, v]) => vec![self.vaut(x, v)?],
            // « X est limite a Y », « X est releve a Y » : ce que devient X quand il passe la borne.
            (O::Ajuste, [x, Arbre::Fait(O::PlusPetit, v)]) if v[0] == *x => vec![format!("{} ne dépasse pas {} : au-delà, on retient cette limite", self.nom_dit(x)?.dit, self.valeur(&v[1])?)],
            (O::Ajuste, [x, Arbre::Fait(O::PlusGrand, v)]) if v[0] == *x => vec![format!("{} ne descend pas sous {} : en dessous, on retient ce minimum", self.nom_dit(x)?.dit, self.valeur(&v[1])?)],
            (O::Ajuste, [x, v]) => vec![format!("{} devient alors {}", self.nom_dit(x)?.dit, self.valeur(v)?)],
            (O::Affirme, [f]) => vec![self.fait(f)?],
            (O::Permis, [x]) => chaque(x, &|s| format!("il est permis de faire ceci : {}", s))?,
            (O::Intitule, [x]) => vec![format!("titre : {}", self.nom_dit(x)?.dit)],
            (O::Tarif, [x, v]) => vec![format!("{} : {}", self.nom_dit(x)?.dit, self.valeur(v)?)],
            (O::DemiMonte, _) => vec!["une moitié compte pour un".to_string()],
            _ => return Err(format!("« {} » ne se redit pas encore", r)),
        })
    }

    fn vaut(&self, x: &Arbre, v: &Arbre) -> Dit {
        let n = self.nom_dit(x)?;
        Ok(format!("{} {} {}", n.dit, if n.pluriel { "valent" } else { "vaut" }, self.valeur(v)?))
    }

    /// Une condition mise en tete : « si… », « pour les artistes », « à partir du… ».
    fn cadre(&self, c: &Arbre) -> Dit {
        Ok(match c {
            Arbre::Fait(O::Pour, p) => format!("pour {}", self.nom_dit(&p[0])?.dit),
            Arbre::Fait(O::Depuis, p) => format!("à partir {}", de(&self.quand(&p[0])?)),
            Arbre::Fait(O::Jusque, p) => format!("jusqu'{} compris", a(&self.quand(&p[0])?)),
            Arbre::Fait(O::Et, p) if p.iter().any(en_tete) => format!("{}, {}", self.cadre(&p[0])?, self.cadre(&p[1])?),
            _ => si(&self.fait(c)?),
        })
    }

    /// Un fait, vrai ou faux.
    fn fait(&self, f: &Arbre) -> Dit {
        let Arbre::Fait(o, p) = f else { return Err(format!("« {} » n'est pas un fait", f)) };
        let compare = |oui: &str, x: &Arbre, v: &Arbre| -> Dit { Ok(format!("{} {} {}", self.nom_dit(x)?.dit, oui, self.valeur(v)?)) };
        Ok(match (o, &p[..]) {
            (O::Depasse, [x, v]) => compare("dépasse", x, v)?,
            (O::AuMoins, [x, v]) => compare("atteint ou dépasse", x, v)?,
            (O::Inferieur, [x, v]) => compare("reste sous", x, v)?,
            (O::AuPlus, [x, v]) => compare("ne dépasse pas", x, v)?,
            (O::Vaut, [x, v]) => compare("vaut exactement", x, v)?,
            (O::Est, [x, q]) => self.est(x, q, false)?,
            (O::Non, [x]) => match x {
                Arbre::Fait(O::Est, e) => self.est(&e[0], &e[1], true)?,
                Arbre::Fait(O::Depasse, e) => compare("ne dépasse pas", &e[0], &e[1])?,
                Arbre::Fait(O::AuMoins, e) => compare("reste sous", &e[0], &e[1])?,
                Arbre::Fait(O::Inferieur, e) => compare("atteint ou dépasse", &e[0], &e[1])?,
                Arbre::Fait(O::AuPlus, e) => compare("dépasse", &e[0], &e[1])?,
                Arbre::Fait(O::Permis, e) => format!("il est interdit {}", que(&self.fait(&e[0])?)),
                Arbre::Fait(O::Doit, e) => format!("il n'est pas obligatoire {}", que(&self.fait(&e[0])?)),
                Arbre::Fait(O::Pour, _) => format!("ce n'est pas {}", self.cadre(x)?),
                _ => format!("il est faux {}", que(&self.fait(x)?)),
            },
            (O::Et | O::Ou, [x, y]) => {
                let bord = |x: &Arbre| -> Dit {
                    let d = self.fait(x)?;
                    Ok(if matches!(x, Arbre::Fait(O::Et | O::Ou, _)) && !matches!(x, Arbre::Fait(q, _) if q == o) { format!("({})", d) } else { d })
                };
                format!("{} {} {}", bord(x)?, if *o == O::Et { "et" } else { "ou" }, bord(y)?)
            }
            (O::Permis, [x]) => format!("il est permis {}", que(&self.fait(x)?)),
            (O::Doit, [x]) => format!("il faut {}", que(&self.fait(x)?)),
            (O::Durant, [x, d]) => format!("{} pendant {}", self.fait(x)?, self.valeur(d)?),
            (O::Conditions, [t]) => format!("les conditions {} sont remplies", de(&self.nom_dit(t)?.dit)),
            (O::Pour, [x]) => format!("il s'agit {}", de(&self.nom_dit(x)?.dit)),
            (O::Depuis, _) => format!("l'on est {}", self.cadre(f)?),
            (O::Jusque, [q]) => format!("l'on est au plus tard {}", self.quand(q)?),
            _ => return Err(format!("« {} » ne se redit pas encore", f)),
        })
    }

    fn est(&self, x: &Arbre, q: &Arbre, non: bool) -> Dit {
        let n = self.nom_dit(x)?;
        let (mot, mut complements) = precisions(q);
        // « a donne son accord » : celui qui agit, et non ce qui est donne.
        let agit = mot.to_string() == "avoir" && !complements.is_empty();
        let mot = if agit { complements.remove(0) } else { mot };
        let verbe = |un: &str, des: &str| {
            let v = if n.pluriel { des } else { un };
            match (non, voyelle(v)) {
                (true, true) => format!("n'{} pas", v),
                (true, false) => format!("ne {} pas", v),
                _ => v.to_string(),
            }
        };
        let (base, qualites) = match mot {
            Arbre::Fait(O::Et | O::Ou | O::Liste, p) => return Ok(format!("{} {} {}", self.est(x, &p[0], non)?, if matches!(mot, Arbre::Fait(O::Ou, _)) { "ou" } else { "et" }, self.est(x, &p[1], non)?)),
            _ => (mot.to_string(), complements),
        };
        let suite = qualites.iter().map(|c| self.complement(c)).collect::<Result<Vec<_>, _>>()?;
        let complements_vides = suite.is_empty();
        let parenthese = if suite.is_empty() { String::new() } else { format!(" ({})", suite.join(", ")) };
        Ok(match self.verbe(mot) {
            _ if agit => format!("{} {} {}{}", n.dit, verbe("a", "ont"), base, parenthese),
            _ if base == "charge" && !complements_vides => format!("{} {} à la charge {}", n.dit, verbe("est", "sont"), de(&suite.join(", "))),
            _ if base == "droit" => format!("{} {} droit à{}", n.dit, verbe("a", "ont"), parenthese),
            Some(present) => format!("{} {}{}", n.dit, verbe(&present, &present), parenthese),
            None if self.nom(&base).is_some() => format!("{} {} dans ce cas : {}{}", n.dit, verbe("est", "sont"), base, parenthese),
            None => format!("{} {} {}{}", n.dit, verbe("est", "sont"), self.accorde(&base, &n), parenthese),
        })
    }

    /// Un verbe du vocabulaire, au present.
    fn verbe(&self, x: &Arbre) -> Option<String> {
        let base = x.to_string();
        let (_, m) = self.mots.iter().find(|(_, m)| m.mot == base && m.nature == "verbe")?;
        let fini = |f: &&String| f.ends_with(['t', 'd', 'e']) && !["ant", "ait", "ent"].iter().any(|t| f.ends_with(t));
        let premier = base.split(' ').next()?;
        Some(match m.aussi.iter().find(fini) {
            Some(f) if !premier.ends_with("er") => f.clone(),
            _ => base.replacen(premier, premier.trim_end_matches('r'), 1),
        })
    }

    /// Le participe, accorde avec son sujet.
    fn accorde(&self, mot: &str, n: &Nom) -> String {
        let accord = |m: &str| {
            let accorde = self.mots.iter().any(|(_, v)| v.mot == m && matches!(v.nature.as_str(), "qualité" | "participe" | "état" | "rang"));
            let m = match m {
                _ if !n.feminin || !accorde || m.ends_with('e') => m.to_string(),
                _ if m.ends_with("er") => format!("{}ère", &m[..m.len() - 2]),
                _ if m.ends_with("el") || m.ends_with("en") || m == "net" => format!("{}{}e", m, &m[m.len() - 1..]),
                _ => format!("{}e", m.replace("dû", "du")),
            };
            if n.pluriel { pluriel(&m) } else { m }
        };
        match mot.split_once(' ') {
            Some((m, reste)) => format!("{} {}", accord(m), reste),
            None => accord(mot),
        }
    }

    fn complement(&self, c: &Arbre) -> Dit {
        match c.sorte() {
            _ if c.coeur().is_some_and(|m| self.nom(m).is_none()) => {
                let (mot, suite) = precisions(c);
                let suite = suite.iter().map(|c| self.complement(c)).collect::<Result<Vec<_>, _>>()?;
                Ok(format!("{}{}", mot, if suite.is_empty() { String::new() } else { format!(" ({})", suite.join(", ")) }))
            }
            Some(Sorte::Fait) => self.fait(c),
            Some(Sorte::Valeur(_)) if c.coeur().is_none() => self.valeur(c),
            _ => Ok(self.nom_dit(c)?.dit),
        }
    }

    fn quand(&self, d: &Arbre) -> Dit {
        Ok(self.nom_dit(d)?.dit)
    }

    /// Une chose, avec son article.
    fn nom_dit(&self, x: &Arbre) -> Result<Nom, String> {
        let simple = |dit: String| Nom { dit, feminin: false, pluriel: false };
        let Arbre::Fait(o, p) = x else {
            return Ok(match x {
                Arbre::Nombre(n) => simple(nombre(n)),
                _ => {
                    let m = x.to_string();
                    let feminin = self.genre(&m) == Some(true);
                    Nom { dit: if voyelle(&m) { format!("l'{}", m) } else { format!("{} {}", if feminin { "la" } else { "le" }, m) }, feminin, pluriel: false }
                }
            });
        };
        Ok(match (o, &p[..]) {
            (O::De, [n, c]) => {
                let tete = match self.verbe(n) {
                    // « l'employeur verse 90 % » : ce que l'employeur verse.
                    Some(verbe) => return Ok(simple(format!("ce {} {}", que(&self.nom_dit(c)?.dit), verbe))),
                    None => self.nom_dit(n)?,
                };
                let c = match c.sorte() {
                    _ if c.coeur().is_some_and(|m| self.nom(m).is_none()) => self.accorde(&self.complement(c)?, &tete),
                    Some(Sorte::Chose | Sorte::Valeur(_)) => de(&self.complement(c)?),
                    _ => format!("({})", self.complement(c)?),
                };
                Nom { dit: format!("{} {}", tete.dit, c), ..tete }
            }
            (O::Avec, [n, c]) => {
                let tete = self.nom_dit(n)?;
                let (mot, suite) = precisions(c);
                let suite = suite.iter().map(|c| self.complement(c)).collect::<Result<Vec<_>, _>>()?;
                let suite = if suite.is_empty() { String::new() } else { format!(" ({})", suite.join(", ")) };
                Nom { dit: format!("{} {}{}", tete.dit, self.accorde(&mot.to_string(), &tete), suite), ..tete }
            }
            (O::Ce, [n]) => Nom { dit: format!("{} en question", self.nom_dit(n)?.dit), ..self.nom_dit(n)? },
            (O::Tel, [n, c]) => {
                let tete = self.nom_dit(n)?;
                Nom { dit: format!("{} pour {} {}", tete.dit, if tete.feminin { "laquelle" } else { "lequel" }, self.fait(c)?), ..tete }
            }
            (O::Parmi, [n, c]) => Nom { pluriel: true, ..simple(format!("{}, pour ceux où {}", self.nom_dit(n)?.dit, self.fait(c)?)) },
            (O::Chaque, [n]) => simple(format!("chaque {}", n)),
            (O::Chaque, [_, n]) => self.nom_dit(n)?,
            (O::Article, [t]) => simple(format!("l'article {}", t)),
            (O::Suite, [x, y]) => simple(format!("{} à {}", x, y)),
            (O::Liste | O::Et | O::Ou, [x, y]) => {
                let (x, y) = (self.nom_dit(x)?, self.nom_dit(y)?);
                Nom { dit: format!("{} {} {}", x.dit, if *o == O::Ou { "ou" } else { "et" }, y.dit), feminin: x.feminin && y.feminin, pluriel: *o != O::Ou }
            }
            _ => simple(self.valeur(x)?),
        })
    }

    /// Ce qu'une chose vaut.
    fn valeur(&self, v: &Arbre) -> Dit {
        if let Some(t) = pour_cent(v) {
            return Ok(t);
        }
        let Arbre::Fait(o, p) = v else { return Ok(self.nom_dit(v)?.dit) };
        // Un calcul dans un calcul se met entre parentheses ; un nom ou un chiffre, non.
        let bord = |x: &Arbre| -> Dit {
            let d = self.valeur(x)?;
            Ok(if matches!(x, Arbre::Fait(O::Plus | O::Moins | O::Fois | O::Divise | O::Selon | O::Sinon | O::PlusPetit | O::PlusGrand | O::Arrondi | O::ArrondiAuDessus | O::ArrondiEnDessous, _)) && pour_cent(x).is_none() { format!("({})", d) } else { d })
        };
        // A gauche d'un plus ou d'un moins, une multiplication se lit deja seule.
        let gauche = |x: &Arbre| if matches!(x, Arbre::Fait(O::Plus | O::Moins | O::Fois, _)) { self.valeur(x) } else { bord(x) };
        Ok(match (o, &p[..]) {
            (O::Fois, [x, y]) => match (pour_cent(x), pour_cent(y)) {
                (Some(t), None) => format!("{} {}", t, de(&bord(y)?)),
                (None, Some(t)) => format!("{} {}", t, de(&bord(x)?)),
                _ => format!("{} multiplié par {}", bord(x)?, bord(y)?),
            },
            (O::Divise, [x, y]) => format!("{} divisé par {}", bord(x)?, bord(y)?),
            (O::Plus, [x, y]) => format!("{} plus {}", gauche(x)?, bord(y)?),
            (O::Moins, [x, y]) => format!("{} moins {}", gauche(x)?, bord(y)?),
            (O::PlusPetit, [x, y]) => format!("le plus petit {} et {}", de(&bord(x)?), de(&bord(y)?)),
            (O::PlusGrand, [x, y]) => format!("le plus élevé {} et {}", de(&bord(x)?), de(&bord(y)?)),
            (O::Arrondi, [x, y]) => format!("{}, arrondi au plus proche ({})", self.valeur(x)?, self.valeur(y)?),
            (O::ArrondiAuDessus, [x, y]) => format!("{}, arrondi au-dessus ({})", self.valeur(x)?, self.valeur(y)?),
            (O::ArrondiEnDessous, [x, y]) => format!("{}, arrondi en dessous ({})", self.valeur(x)?, self.valeur(y)?),
            (O::Puissance, [x, y]) => format!("{} à la puissance {}", bord(x)?, bord(y)?),
            (O::Moyenne, [x]) => format!("la moyenne {}", de(&self.nom_dit(x)?.dit)),
            (O::Total, [x]) => format!("le total {}", de(&self.nom_dit(x)?.dit)),
            (O::Maximum, [x]) => format!("le plus élevé {}", de(&self.nom_dit(x)?.dit)),
            (O::Minimum, [x]) => format!("le plus faible {}", de(&self.nom_dit(x)?.dit)),
            (O::Evolution, [x]) => format!("l'évolution {}", de(&self.nom_dit(x)?.dit)),
            (O::Nombre, [x]) => {
                let (n, suite) = precisions(x);
                let suite = suite.iter().map(|c| self.complement(c)).collect::<Result<Vec<_>, _>>()?;
                let n = match n {
                    Arbre::Mot(m, _) => pluriel(m),
                    _ => self.nom_dit(n)?.dit,
                };
                format!("le nombre {}{}", de(&n), if suite.is_empty() { String::new() } else { format!(" ({})", suite.join(", ")) })
            }
            (O::Selon, [c, x]) => format!("{} {}", self.valeur(x)?, self.cadre(c)?),
            (O::Sinon, [x, y]) if matches!(x, Arbre::Fait(O::Selon | O::Sinon, _)) => format!("{} ; sinon {}", self.valeur(x)?, self.valeur(y)?),
            (O::Sinon, [x, y]) => format!("{}, ou à défaut {}", self.valeur(x)?, self.valeur(y)?),
            (O::Mesure, [n, u]) => {
                let plusieurs = !matches!(n, Arbre::Nombre(n) if n.abs() < Decimal::TWO);
                let (mot, suite) = precisions(u);
                let suite = suite.iter().map(|c| self.complement(c)).collect::<Result<Vec<_>, _>>()?;
                let m = match mot.to_string() {
                    m if plusieurs => pluriel(&m),
                    m if m == "€" => "euro".to_string(),
                    m => m,
                };
                format!("{} {}{}", bord(n)?, m, if suite.is_empty() { String::new() } else { format!(" ({})", suite.join(", ")) })
            }
            (O::Date, [j, m, an]) => format!("le {}/{}/{}", j, m, an),
            (O::JourEtMois, [j, Arbre::Nombre(m)]) => format!("le {}/{}", j, m),
            (O::JourEtMois, [j, m]) => format!("le {} {}", j, de(&self.nom_dit(m)?.dit)),
            (O::FinDeMois, [m]) => format!("le dernier jour {}", de(&self.nom_dit(m)?.dit)),
            (O::Apres, [x, y]) => format!("{} après {}", self.valeur(y)?, self.nom_dit(x)?.dit),
            (O::Avant, [x, y]) => format!("{} avant {}", self.valeur(y)?, self.nom_dit(x)?.dit),
            (O::Prochain, [x, y]) => format!("le premier {} à partir {}", x, de(&self.nom_dit(y)?.dit)),
            (O::Liste | O::Et | O::Ou | O::De | O::Avec | O::Ce | O::Tel | O::Parmi | O::Chaque | O::Article | O::Suite, _) => self.nom_dit(v)?.dit,
            _ => return Err(format!("« {} » ne se redit pas encore", v)),
        })
    }
}

fn en_tete(c: &Arbre) -> bool {
    match c {
        Arbre::Fait(O::Pour | O::Depuis | O::Jusque, _) => true,
        Arbre::Fait(O::Et, p) => p.iter().any(en_tete),
        _ => false,
    }
}

/// Un mot, et tout ce qui le precise.
fn precisions(x: &Arbre) -> (&Arbre, Vec<&Arbre>) {
    match x {
        Arbre::Fait(O::De | O::Avec, p) => {
            let (mot, mut suite) = precisions(&p[0]);
            suite.push(&p[1]);
            (mot, suite)
        }
        _ => (x, Vec::new()),
    }
}
