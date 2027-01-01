//! CE QUI SORT D'UNE PHRASE : des engrenages, et leurs unites.

use rust_decimal::Decimal;
use std::collections::BTreeMap;

/// Les operations de base. Aucune ne sait de quoi la phrase parle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Plus,
    Moins,
    Fois,
    Divise,
    PlusPetit,
    PlusGrand,
    /// Arrondi au multiple le plus proche : ce qu'on arrondit, puis le pas ; un demi monte.
    Arrondi,
    /// Ce qu'on compte : « le nombre de jours ».
    Nombre,
    Depasse,
    AuMoins,
    Inferieur,
    AuPlus,
    Vaut,
    Est,
    Et,
    Ou,
    Non,
    /// Une condition, puis ce qu'elle commande.
    Si,
    /// Une valeur donnee a une autre : la regle elle-meme.
    Egal,
    /// Une valeur deja calculee, refaite : « le montant est au moins egal a », « est arrondi a ».
    Ajuste,
    /// Un fait que la regle etablit : « la contribution est due ».
    Affirme,
    /// Un nombre et ce qu'il compte : « onze salaries », « 3 mois », « 12 euros ».
    Mesure,
    /// Le jour, le mois, l'annee.
    Date,
    /// La regle vaut a partir de ce jour-la ; jusqu'a ce jour-la, compris.
    Depuis,
    Jusque,
    /// La regle vaut pour ceux-la, ou a cet endroit.
    Pour,
    /// Un nom precise par un mot, par un complement, ou repris (« ce mois »).
    Avec,
    De,
    Ce,
}

/// Une unite : ce qui se multiplie, ce qui divise.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unite {
    pub haut: Vec<String>,
    pub bas: Vec<String>,
}

impl Unite {
    pub const AUCUNE: Unite = Unite { haut: Vec::new(), bas: Vec::new() };
    fn range(mut haut: Vec<String>, mut bas: Vec<String>) -> Unite {
        haut.retain(|u| match bas.iter().position(|b| b == u) {
            Some(i) => {
                bas.remove(i);
                false
            }
            None => true,
        });
        haut.sort();
        bas.sort();
        Unite { haut, bas }
    }
    fn fois(&self, a: &Unite) -> Unite {
        Unite::range([&self.haut[..], &a.haut[..]].concat(), [&self.bas[..], &a.bas[..]].concat())
    }
    fn inverse(&self) -> Unite {
        Unite { haut: self.bas.clone(), bas: self.haut.clone() }
    }
    /// « €/heure », « jour », ou rien.
    pub fn lue(dite: &str) -> Unite {
        let (h, b) = match dite.split_once('/') {
            Some(deux) => deux,
            None => (dite, ""),
        };
        let mots = |t: &str| t.split(' ').filter(|m| !m.is_empty()).map(str::to_string).collect();
        Unite::range(mots(h), mots(b))
    }
    /// Deux valeurs se comparent : autant d'euros des deux cotes, et pas des jours contre des heures.
    fn se_compare(&self, a: &Unite) -> bool {
        let compte = |u: &Unite, n: &dyn Fn(&str) -> bool| (u.haut.iter().filter(|x| n(x)).count(), u.bas.iter().filter(|x| n(x)).count());
        let euro = |x: &str| x == "€";
        compte(self, &euro) == compte(a, &euro) && (self == a || self.haut.iter().chain(&self.bas).all(|x| euro(x)) || a.haut.iter().chain(&a.bas).all(|x| euro(x)))
    }
}

/// Ce qu'est une piece : une valeur et son unite, une chose, un fait vrai ou faux, une regle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sorte {
    Valeur(Unite),
    Chose,
    Fait,
    Regle,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Arbre {
    Nombre(Decimal),
    /// Un mot du vocabulaire ; son unite quand il se mesure.
    Mot(String, Option<Unite>),
    Fait(Operation, Vec<Arbre>),
}

impl Arbre {
    pub fn sorte(&self) -> Option<Sorte> {
        use Operation as O;
        let (o, pieces) = match self {
            Arbre::Nombre(_) => return Some(Sorte::Valeur(Unite::AUCUNE)),
            Arbre::Mot(_, u) => return Some(match u {
                    Some(u) => Sorte::Valeur(u.clone()),
                    None => Sorte::Chose,
                }),
            Arbre::Fait(o, pieces) => (*o, pieces),
        };
        let sortes = pieces.iter().map(Arbre::sorte).collect::<Option<Vec<_>>>()?;
        use Sorte::{Chose, Fait, Regle, Valeur};
        match (o, &sortes[..]) {
            (O::Fois, [Valeur(a), Valeur(b)]) => Some(Valeur(a.fois(b))),
            (O::Divise, [Valeur(a), Valeur(b)]) => Some(Valeur(a.fois(&b.inverse()))),
            (O::Plus | O::Moins | O::PlusPetit | O::PlusGrand, [Valeur(a), Valeur(b)]) => a.se_compare(b).then(|| Valeur(a.clone())),
            (O::Arrondi, [Valeur(a), Valeur(b)]) => a.se_compare(b).then(|| Valeur(a.clone())),
            (O::Nombre, [Valeur(a)]) => Some(Valeur(a.clone())),
            (O::Nombre, [Chose]) => Some(Valeur(Unite::AUCUNE)),
            (O::Depasse | O::AuMoins | O::Inferieur | O::AuPlus | O::Vaut, [Valeur(a), Valeur(b)]) => a.se_compare(b).then_some(Fait),
            (O::Est, [Valeur(_) | Chose, _]) => Some(Fait),
            (O::Et | O::Ou, [Fait, Fait]) => Some(Fait),
            (O::Et, [Regle, Regle]) => Some(Regle),
            (O::Et | O::Ou, [Chose, Chose]) => Some(Chose),
            (O::Et | O::Ou, [Valeur(a), Valeur(b)]) => (a == b).then(|| Valeur(a.clone())),
            (O::Non, [Fait]) => Some(Fait),
            (O::Si, [Fait, Regle]) => Some(Regle),
            (O::Egal | O::Ajuste, [Valeur(a), Valeur(b)]) => a.se_compare(b).then_some(Regle),
            (O::Affirme, [Fait]) => Some(Regle),
            (O::Mesure, [Valeur(a), Valeur(b)]) => (*a == Unite::AUCUNE && *b != Unite::AUCUNE).then(|| Valeur(b.clone())),
            (O::Mesure, [Valeur(a), Chose]) if *a == Unite::AUCUNE => Some(Valeur(Unite::lue(pieces[1].coeur()?))),
            (O::Date, [Valeur(_), Valeur(_), Valeur(_)]) => Some(Valeur(Unite::lue("date"))),
            (O::Depuis | O::Jusque, [Valeur(a)]) => (*a == Unite::lue("date")).then_some(Fait),
            (O::Pour, [Chose]) => Some(Fait),
            (O::Avec | O::De, [n @ (Valeur(_) | Chose), _]) => Some(n.clone()),
            (O::Ce, [n @ (Valeur(_) | Chose)]) => Some(n.clone()),
            _ => None,
        }
    }

    /// Le mot au coeur d'un nom precise.
    fn coeur(&self) -> Option<&str> {
        match self {
            Arbre::Mot(m, _) => Some(m),
            Arbre::Fait(Operation::Avec | Operation::De | Operation::Ce, p) => p.first().and_then(Arbre::coeur),
            _ => None,
        }
    }

    fn partout(&self, f: &dyn Fn(&Arbre) -> Option<Arbre>) -> Arbre {
        match (f(self), self) {
            (Some(neuf), _) => neuf,
            (None, Arbre::Fait(o, p)) => Arbre::Fait(*o, p.iter().map(|a| a.partout(f)).collect()),
            (None, autre) => autre.clone(),
        }
    }

    /// Les deux choix d'un « ou » (ou d'un « et ») pose entre deux noms, chacun a sa place dans la piece entiere.
    fn deplie_un_nom(&self) -> Option<(Operation, Arbre, Arbre)> {
        let Arbre::Fait(o, p) = self else { return None };
        if let (Operation::Ou | Operation::Et, [a, b], Some(Sorte::Valeur(_) | Sorte::Chose)) = (*o, &p[..], self.sorte()) {
            return Some((*o, a.clone(), b.clone()));
        }
        p.iter().enumerate().find_map(|(i, piece)| {
            let (lien, a, b) = piece.deplie_un_nom()?;
            let avec = |x: Arbre| Arbre::Fait(*o, p.iter().enumerate().map(|(j, y)| if i == j { x.clone() } else { y.clone() }).collect());
            Some((lien, avec(a), avec(b)))
        })
    }

    /// « le premier ou le dernier mois est incomplet » : deux faits. « ce mois » : celui dont la condition vient de parler.
    pub fn resolu(&self) -> Result<Arbre, String> {
        let Arbre::Fait(o, p) = self else { return Ok(self.clone()) };
        if let (Operation::Si, [condition, regle]) = (*o, &p[..]) {
            if let Some((_, a, b)) = condition.deplie_un_nom() {
                let suite = |c: Arbre| Arbre::Fait(Operation::Si, vec![c, regle.clone()]).resolu();
                return Ok(Arbre::Fait(Operation::Et, vec![suite(a)?, suite(b)?]));
            }
            let mut noms = Vec::new();
            condition.noms(&mut noms);
            let repris = std::cell::RefCell::new(None);
            let regle = regle.partout(&|a| match a {
                Arbre::Fait(Operation::Ce, p) => {
                    let coeur = a.coeur();
                    let trouves: Vec<&Arbre> = noms.iter().filter(|n| n.coeur() == coeur).collect();
                    match &trouves[..] {
                        [seul] => Some((*seul).clone()),
                        _ => {
                            repris.replace(Some(format!("« ce {} » : {} dans la condition", p[0], if trouves.is_empty() { "rien ne le nomme" } else { "plusieurs le nomment" })));
                            None
                        }
                    }
                }
                _ => None,
            });
            if let Some(faute) = repris.into_inner() {
                return Err(faute);
            }
            return Ok(Arbre::Fait(Operation::Si, vec![condition.clone(), regle.resolu()?]));
        }
        if let (Some(Sorte::Fait), Some((lien, a, b))) = (self.sorte(), self.deplie_un_nom()) {
            return Ok(Arbre::Fait(lien, vec![a.resolu()?, b.resolu()?]));
        }
        Ok(Arbre::Fait(*o, p.iter().map(Arbre::resolu).collect::<Result<_, _>>()?))
    }

    /// Les noms entiers d'une piece, sans ceux qui ne servent qu'a en preciser un autre.
    fn noms(&self, out: &mut Vec<Arbre>) {
        match self {
            Arbre::Mot(..) | Arbre::Fait(Operation::Avec | Operation::De | Operation::Ce, _) => {
                if !out.contains(self) {
                    out.push(self.clone());
                }
            }
            Arbre::Fait(Operation::Est, p) => p[0].noms(out),
            Arbre::Fait(_, p) => p.iter().for_each(|a| a.noms(out)),
            Arbre::Nombre(_) => {}
        }
    }

    /// Ce que la paie doit donner pour que la regle tourne : les mesures et les faits, par leur nom.
    pub fn demande(&self) -> BTreeMap<String, &'static str> {
        fn va(a: &Arbre, out: &mut BTreeMap<String, &'static str>) {
            match a {
                Arbre::Nombre(_) | Arbre::Fait(Operation::Date, _) => {}
                Arbre::Fait(Operation::Affirme, _) => {}
                Arbre::Fait(Operation::Depuis | Operation::Jusque, _) => drop(out.insert(crate::calcul::LE_JOUR.to_string(), "une date")),
                Arbre::Fait(Operation::Mesure, p) => va(&p[0], out),
                Arbre::Fait(Operation::Est | Operation::Pour, _) => drop(out.insert(a.to_string(), "oui ou non")),
                Arbre::Mot(..) | Arbre::Fait(Operation::Avec | Operation::De | Operation::Ce | Operation::Nombre, _) => drop(out.insert(a.to_string(), "une valeur")),
                Arbre::Fait(Operation::Egal, p) => va(&p[1], out),
                Arbre::Fait(_, p) => p.iter().for_each(|x| va(x, out)),
            }
        }
        let mut out = BTreeMap::new();
        va(self, &mut out);
        out
    }
}

impl std::fmt::Display for Unite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.haut.join("·"))?;
        if !self.bas.is_empty() {
            write!(f, "/{}", self.bas.join("·"))?;
        }
        Ok(())
    }
}

impl std::fmt::Display for Arbre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use Operation as O;
        let (o, p) = match self {
            Arbre::Nombre(n) => return write!(f, "{}", n.normalize()),
            Arbre::Mot(m, _) => return write!(f, "{}", m),
            Arbre::Fait(o, p) => (*o, p),
        };
        let calcul = |a: &Arbre| matches!(a, Arbre::Fait(O::Plus | O::Moins | O::Et | O::Ou, _));
        let g = |a: &Arbre| if calcul(a) { format!("({})", a) } else { a.to_string() };
        match (o, &p[..]) {
            (O::Plus, [a, b]) => write!(f, "{} + {}", a, b),
            (O::Moins, [a, b]) => write!(f, "{} − {}", a, g(b)),
            (O::Fois, [a, b]) => write!(f, "{} × {}", g(a), g(b)),
            (O::Divise, [a, b]) => write!(f, "{} ÷ {}", g(a), if matches!(b, Arbre::Fait(O::Fois | O::Divise, _)) { format!("({})", b) } else { g(b) }),
            (O::PlusPetit, [a, b]) => write!(f, "le plus petit de ({} ; {})", a, b),
            (O::PlusGrand, [a, b]) => write!(f, "le plus grand de ({} ; {})", a, b),
            (O::Arrondi, [a, b]) => write!(f, "arrondi de ({}) à {} le plus proche", a, b),
            (O::Nombre, [a]) => write!(f, "nombre de {}", a),
            (O::Depasse, [a, b]) => write!(f, "{} > {}", a, b),
            (O::AuMoins, [a, b]) => write!(f, "{} ≥ {}", a, b),
            (O::Inferieur, [a, b]) => write!(f, "{} < {}", a, b),
            (O::AuPlus, [a, b]) => write!(f, "{} ≤ {}", a, b),
            (O::Vaut, [a, b]) => write!(f, "{} = {}", a, b),
            (O::Est, [a, b]) => write!(f, "{} est {}", a, b),
            (O::Et, [a, b]) if self.sorte() == Some(Sorte::Regle) => write!(f, "{}\n{}", a, b),
            (O::Et, [a, b]) => write!(f, "{} ET {}", g(a), g(b)),
            (O::Ou, [a, b]) => write!(f, "{} OU {}", g(a), g(b)),
            (O::Non, [a]) => write!(f, "PAS {}", g(a)),
            (O::Si, [a, b]) => write!(f, "SI {}\n  ALORS {}", a, b.to_string().replace('\n', "\n  ")),
            (O::Egal, [a, b]) => write!(f, "{} = {}", a, b),
            (O::Ajuste, [a, b]) => write!(f, "{} devient {}", a, b),
            (O::Affirme, [a]) => write!(f, "{}", a),
            (O::Mesure, [a, b]) => write!(f, "{} {}", a, b),
            (O::Date, [j, m, a]) => write!(f, "{}/{}/{}", j, m, a),
            (O::Depuis, [d]) => write!(f, "à partir du {}", d),
            (O::Jusque, [d]) => write!(f, "jusqu'au {} compris", d),
            (O::Pour, [q]) => write!(f, "pour {}", q),
            (O::Avec, [a, b]) => write!(f, "{} {}", a, b),
            (O::De, [a, b]) => write!(f, "{} [{}]", a, b),
            (O::Ce, [a]) => write!(f, "ce {}", a),
            _ => Err(std::fmt::Error),
        }
    }
}
