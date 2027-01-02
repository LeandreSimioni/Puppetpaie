//! CE QUI SORT D'UNE PHRASE : des engrenages, et leurs unites.

use crate::langue::Langue;
use rust_decimal::Decimal;
use std::collections::BTreeMap;

/// Les operations de base. Aucune ne sait de quoi la phrase parle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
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
    /// Arrondi au multiple au-dessus.
    ArrondiAuDessus,
    /// Arrondi au multiple en dessous.
    ArrondiEnDessous,
    /// Un nombre, multiplie par lui-meme autant de fois : « a la puissance ».
    Puissance,
    /// La moyenne de ce que la paie compte : « la moyenne des salaires ».
    Moyenne,
    /// La somme de tout ce qui porte ce nom : « le cumul des salaires ».
    Total,
    /// La plus elevee, la plus faible d'une serie : « le plus eleve des salaires de chaque mois ».
    Maximum,
    Minimum,
    /// Chacun des elements d'une serie : « de chaque mois » ; ou l'un d'eux, nomme.
    Chaque,
    /// Ceux d'une serie qui remplissent une condition : « les mois pour lesquels ».
    Parmi,
    /// Tous les textes de l'un a l'autre : « les articles 14 a 17 ».
    Suite,
    /// Un autre texte, par son numero.
    Article,
    /// Un fait qui tient tout ce temps : « inferieur au seuil pendant douze mois ».
    Durant,
    /// Les conditions qu'un autre texte pose.
    Conditions,
    /// Une regle qui passe avant celle d'un autre texte : « par derogation a l'article ».
    Deroge,
    /// La premiere valeur, ou la seconde quand la paie n'a pas la premiere : « a defaut ».
    Sinon,
    /// Un cas, et ce qu'on vaut dans ce cas-la : « 5 % lorsque… ». Plusieurs cas se suivent par « sinon ».
    Selon,
    /// Une regle sous condition, puis celle de tous les autres cas.
    Autrement,
    /// Ce que le texte permet, et ce qu'il impose : un fait.
    Permis,
    Doit,
    /// Une regle et le moment ou elle doit etre tenue.
    AuPlusTard,
    AuPlusTot,
    /// Le jour d'un mois : « le 31 janvier », « le 15 du mois suivant ».
    JourEtMois,
    /// Le dernier jour d'un mois.
    FinDeMois,
    /// Une date, comptee d'une autre : « cinq jours apres l'embauche ».
    Apres,
    Avant,
    /// Le premier jour de cette sorte, a partir d'une date : « le premier jour ouvrable suivant ».
    Prochain,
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
    /// Le rapport d'une valeur a celle d'avant : « dans la meme proportion que ».
    Evolution,
    /// Un nom precise par un mot, par un complement, ou repris (« ce mois »).
    Avec,
    De,
    Ce,
    /// Un nom et la condition qui le choisit : « l'employeur dont l'effectif est inferieur a onze salaries ».
    Tel,
    /// Ce dont la regle parle, dit avant elle : « le montant est releve comme suit : … ».
    Apropos,
    /// La phrase dit qu'une moitie compte pour un entier.
    DemiMonte,
    /// Un groupe verbal pose sur son sujet : il n'en reste rien dans ce qui sort.
    Dit,
    /// Plusieurs choses nommees ensemble : « les cotisations et les contributions ».
    Liste,
    /// Un titre : il dit de quoi parle la suite, et ne regle rien.
    Intitule,
    /// Ce qu'une chose coute ou rapporte : « Costume de ville : 9,11 € ».
    Tarif,
}

/// Une unite : ce qui se multiplie, ce qui divise.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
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
    /// « l'anciennete », « la duree » : des jours, des mois ou des heures, comme la phrase les compte.
    pub(crate) fn est_toute_duree(&self) -> bool {
        matches!(&self.haut[..], [u] if self.bas.is_empty() && u == "durée")
    }
    /// Des heures, des jours, des semaines, des mois, des annees.
    pub(crate) fn est_une_duree(&self) -> bool {
        self.est_toute_duree() || matches!(&self.haut[..], [u] if self.bas.is_empty() && crate::mots::duree(u).is_some())
    }
    /// Deux valeurs se comparent : autant d'euros des deux cotes, et pas des jours contre des heures.
    fn se_compare(&self, a: &Unite) -> bool {
        if (self.est_toute_duree() || a.est_toute_duree()) && self.est_une_duree() && a.est_une_duree() {
            return true;
        }
        // « une duree d'au plus deux semaines », dite en jours.
        if let ([u], [v], true) = (&self.haut[..], &a.haut[..], self.bas.is_empty() && a.bas.is_empty()) {
            if let (Some((u, _)), Some((v, _))) = (crate::mots::duree(u), crate::mots::duree(v)) {
                return u == v;
            }
        }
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
    /// Un groupe verbal, qui attend son sujet : « est fixe a 5 % ».
    Predicat,
}

/// La place du sujet dans un groupe verbal.
pub const SUJET: &str = "ø";

/// Les mots qui reprennent ce qui est deja dit.
pub const IL: &str = "il";
pub const ELLE: &str = "elle";
pub const CELUI: &str = "celui";
pub const SON: &str = "son";
const EMPLOYEUR: &str = "employeur";
pub const MONTANT: &str = "montant";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Arbre {
    Nombre(Decimal),
    /// Un mot du vocabulaire ; son unite quand il se mesure.
    Mot(String, Option<Unite>),
    Fait(Operation, Pieces),
}

/// Les pieces d'un calcul : elles se partagent sans se recopier, et retiennent ce qu'elles font ensemble.
#[derive(Clone)]
pub struct Pieces(std::sync::Arc<Gardees>);

struct Gardees {
    pieces: Vec<Arbre>,
    sorte: std::sync::OnceLock<(Operation, Option<Sorte>)>,
}

impl std::ops::Deref for Pieces {
    type Target = [Arbre];
    fn deref(&self) -> &[Arbre] {
        &self.0.pieces
    }
}
impl From<Vec<Arbre>> for Pieces {
    fn from(pieces: Vec<Arbre>) -> Pieces {
        Pieces(std::sync::Arc::new(Gardees { pieces, sorte: std::sync::OnceLock::new() }))
    }
}
impl FromIterator<Arbre> for Pieces {
    fn from_iter<I: IntoIterator<Item = Arbre>>(i: I) -> Pieces {
        i.into_iter().collect::<Vec<_>>().into()
    }
}
impl<'a> IntoIterator for &'a Pieces {
    type Item = &'a Arbre;
    type IntoIter = std::slice::Iter<'a, Arbre>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl std::fmt::Debug for Pieces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self[..].fmt(f)
    }
}
impl Ord for Pieces {
    fn cmp(&self, a: &Pieces) -> std::cmp::Ordering {
        if std::sync::Arc::ptr_eq(&self.0, &a.0) {
            return std::cmp::Ordering::Equal;
        }
        self[..].cmp(&a[..])
    }
}
impl PartialOrd for Pieces {
    fn partial_cmp(&self, a: &Pieces) -> Option<std::cmp::Ordering> {
        Some(self.cmp(a))
    }
}
impl PartialEq for Pieces {
    fn eq(&self, a: &Pieces) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &a.0) || self[..] == a[..]
    }
}
impl Eq for Pieces {}
impl serde::Serialize for Pieces {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self[..].serialize(s)
    }
}
impl<'de> serde::Deserialize<'de> for Pieces {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Pieces, D::Error> {
        Vec::<Arbre>::deserialize(d).map(Pieces::from)
    }
}

impl Arbre {
    pub fn sorte(&self) -> Option<Sorte> {
        match self {
            Arbre::Fait(o, p) => match p.0.sorte.get_or_init(|| (*o, self.cherche_sorte())) {
                (d, s) if d == o => s.clone(),
                _ => self.cherche_sorte(),
            },
            _ => self.cherche_sorte(),
        }
    }

    fn cherche_sorte(&self) -> Option<Sorte> {
        use Operation as O;
        let (o, pieces) = match self {
            Arbre::Nombre(_) => return Some(Sorte::Valeur(Unite::AUCUNE)),
            Arbre::Mot(m, _) if m == SUJET => return Some(Sorte::Predicat),
            Arbre::Mot(_, u) => return Some(match u {
                    Some(u) => Sorte::Valeur(u.clone()),
                    None => Sorte::Chose,
                }),
            Arbre::Fait(o, pieces) => (*o, pieces),
        };
        let sortes = pieces.iter().map(Arbre::sorte).collect::<Option<Vec<_>>>()?;
        use Sorte::{Chose, Fait, Regle, Valeur};
        if sortes.contains(&Sorte::Predicat) {
            return Some(Sorte::Predicat);
        }
        let compte = |a: &Arbre| matches!(a, Arbre::Fait(O::Nombre, _));
        // Zero se compare a tout : zero euro, zero jour.
        let sortes = match (&sortes[..], &pieces[..]) {
            ([Valeur(a), Valeur(_)], [_, Arbre::Nombre(n)]) if n.is_zero() && !matches!(o, O::Fois | O::Divise | O::Puissance | O::Mesure) => vec![Valeur(a.clone()), Valeur(a.clone())],
            _ => sortes,
        };
        match (o, &sortes[..]) {
            // « 30 jours par an » : trente jours, autant de fois qu'il y a d'annees.
            (O::Fois, [Valeur(a), Valeur(_)]) if !matches!(pieces[0], Arbre::Nombre(_)) && pieces[0].chiffre().is_some() && compte(&pieces[1]) => Some(Valeur(a.clone())),
            (O::Fois, [Valeur(a), Valeur(b)]) => Some(Valeur(a.fois(b))),
            (O::Divise, [Valeur(a), Valeur(b)]) => Some(Valeur(a.fois(&b.inverse()))),
            (O::Plus | O::Moins | O::PlusPetit | O::PlusGrand, [Valeur(a), Valeur(b)]) => a.se_compare(b).then(|| Valeur(a.clone())),
            // « arrondi a deux decimales » : le pas est un nombre nu, la valeur garde sa mesure.
            (O::Arrondi | O::ArrondiAuDessus | O::ArrondiEnDessous, [Valeur(a), Valeur(b)]) if *b == Unite::AUCUNE || a.se_compare(b) => Some(Valeur(a.clone())),
            (O::Puissance, [Valeur(a), Valeur(b)]) => (*b == Unite::AUCUNE).then(|| Valeur(a.clone())),
            (O::Selon, [Fait, Valeur(a)]) => Some(Valeur(a.clone())),
            (O::Autrement, [Regle, Regle]) => (!pieces[0].cas().is_empty()).then_some(Regle),
            (O::Apres | O::Avant | O::Prochain, [Valeur(_) | Chose, Valeur(_) | Chose]) => Some(Valeur(Unite::lue("date"))),
            (O::Moyenne | O::Maximum | O::Minimum, [Valeur(a)]) => Some(Valeur(a.clone())),
            (O::Maximum | O::Minimum, [Chose]) => Some(Chose),
            (O::Chaque, [n @ (Valeur(_) | Chose)]) | (O::Chaque, [n @ (Valeur(_) | Chose), _]) | (O::Parmi, [n @ (Valeur(_) | Chose), Fait]) => Some(n.clone()),
            (O::Article, [_]) | (O::Suite, [_, _]) => Some(Chose),
            (O::Conditions, [Chose]) => Some(Fait),
            (O::Durant, [Fait, Valeur(a)]) => a.est_une_duree().then_some(Fait),
            (O::Deroge, [Chose, Regle]) => Some(Regle),
            // « la somme de 6 % du plafond et de 1,5 % du salaire » s'additionne ; un total se dit d'un seul nom.
            (O::Total, [Valeur(a)]) => pieces[0].coeur().is_some().then(|| Valeur(a.clone())),
            // « deux semaines lorsque…, un mois sinon » : deux durees, et une seule vaut.
            (O::Sinon, [Valeur(a), Valeur(b)]) => (a.se_compare(b) || a.est_une_duree() && b.est_une_duree()).then(|| Valeur(a.clone())),
            // « jusqu'a 1 000 euros » : des euros se comparent, ils ne se comptent pas.
            (O::Nombre, [Valeur(a)]) if pieces[0].to_string() == a.to_string() && *a == Unite::lue("€") => None,
            // « le nombre de cachets » compte des cachets, pas des euros.
            (O::Nombre, [Valeur(a)]) => Some(Valeur(if *a == Unite::lue("€") { Unite::AUCUNE } else { a.clone() })),
            (O::Nombre, [Chose]) => Some(Valeur(Unite::AUCUNE)),
            // « le nombre de jours est egal a 12 » : un compte est un nombre.
            (O::Egal | O::Ajuste, [Valeur(_), Valeur(b)]) if compte(&pieces[0]) && *b == Unite::AUCUNE => Some(Regle),
            (O::Depasse | O::AuMoins | O::Inferieur | O::AuPlus | O::Vaut, [Valeur(_), Valeur(b)]) if compte(&pieces[0]) && *b == Unite::AUCUNE => Some(Fait),
            (O::Depasse | O::AuMoins | O::Inferieur | O::AuPlus | O::Vaut, [Valeur(a), Valeur(b)]) => a.se_compare(b).then_some(Fait),
            // Un nom dont le vocabulaire ne dit pas l'unite prend celle de la valeur qu'on lui donne.
            (O::Depasse | O::AuMoins | O::Inferieur | O::AuPlus | O::Vaut, [Chose, Valeur(_)]) => Some(Fait),
            (O::PlusPetit | O::PlusGrand, [Chose, Valeur(b)]) => Some(Valeur(b.clone())),
            // « la liquidation est arrondie a l'euro » : des euros.
            (O::Arrondi | O::ArrondiAuDessus | O::ArrondiEnDessous, [Chose, Valeur(b)]) if *b != Unite::AUCUNE => Some(Valeur(b.clone())),
            // « la periode est augmentee de la duree du conge » ; « de 25 % » est une part, et se compte sur le nom.
            (O::Plus | O::Moins, [Chose, Valeur(b)]) if *b != Unite::AUCUNE => Some(Valeur(b.clone())),
            (O::Egal | O::Ajuste, [Chose, Valeur(_)]) => Some(Regle),
            (O::Egal, [Valeur(_), Chose]) if pieces[1].coeur() == Some(CELUI) => Some(Regle),
            // « le taux est fixe a 50 % » : un chiffre dit d'une valeur est un calcul, ou ne se lit pas.
            (O::Est, [Valeur(a), _]) if pieces[1].chiffre().is_some_and(|u| a.se_compare(&u)) => None,
            // « est superieur a 46 heures » : une comparaison qui ne tient pas ne devient pas un simple mot.
            (O::Est, [_, _]) if matches!(&pieces[1], Arbre::Fait(O::De | O::Avec, p) if ["supérieur", "inférieur", "égal"].contains(&p[0].to_string().as_str()) && p[1].chiffre().is_some()) => None,
            // « majore de 10 % » : un pourcentage dit d'un nom se calcule, ou ne se lit pas.
            (O::Est, [_, _]) if pieces[1].contient(O::Divise) => None,
            (O::Est, [Valeur(_) | Chose, _]) => Some(Fait),
            (O::Et | O::Ou, [Fait, Fait]) => Some(Fait),
            (O::Et, [Regle, Regle]) => Some(Regle),
            (O::Et | O::Ou, [Chose, Chose]) => Some(Chose),
            (O::Et | O::Ou, [Valeur(a), Valeur(b)]) if a == b => Some(Valeur(a.clone())),
            // « au cachet ou au mois ».
            (O::Ou, [Valeur(_) | Chose, Valeur(_) | Chose]) => pieces.iter().all(|p| matches!(p, Arbre::Mot(..))).then_some(Chose),
            (O::Non | O::Permis | O::Doit, [Fait]) => Some(Fait),
            // Une echeance se pose sur un fait ; une valeur, elle, commence ou finit de valoir.
            (O::AuPlusTard | O::AuPlusTot, [Regle, _]) => pieces[0].affirme().map(|_| Regle),
            (O::JourEtMois, [Valeur(_), Valeur(_) | Chose]) | (O::FinDeMois, [Valeur(_) | Chose]) => Some(Valeur(Unite::lue("date"))),
            (O::Si, [Fait, Regle]) => Some(Regle),
            (O::Egal | O::Ajuste, [Valeur(a), Valeur(b)]) => a.se_compare(b).then_some(Regle),
            // « il peut etre arrondi » : un calcul permis.
            (O::Permis, [Regle]) | (O::Affirme, [Fait]) => Some(Regle),
            (O::Mesure, [Valeur(a), Valeur(b)]) if *a == Unite::AUCUNE && *b == Unite::lue("€") && !["€", "centime"].contains(&pieces[1].coeur()?) => Some(Valeur(Unite::AUCUNE)),
            (O::Mesure, [Valeur(a), Valeur(b)]) => (*a == Unite::AUCUNE && *b != Unite::AUCUNE).then(|| Valeur(b.clone())),
            (O::Mesure, [Valeur(a), Chose]) if *a == Unite::AUCUNE => Some(Valeur(Unite::lue(pieces[1].coeur()?))),
            (O::Date, [Valeur(_), Valeur(_), Valeur(_)]) => Some(Valeur(Unite::lue("date"))),
            // « a compter du 1er janvier », « a compter du quatrieme jour de l'arret ».
            (O::Depuis | O::Jusque, [Chose]) => Some(Fait),
            (O::Depuis | O::Jusque, [Valeur(a)]) => ["date", "jour", "mois", "an"].iter().any(|u| *a == Unite::lue(u)).then_some(Fait),
            (O::Pour, [Chose | Valeur(_)]) => Some(Fait),
            (O::Apropos, [Valeur(_) | Chose, Regle]) => Some(Regle),
            (O::DemiMonte, [Valeur(_), Valeur(_)]) => Some(Regle),
            (O::Evolution, [Valeur(_)]) => Some(Valeur(Unite::AUCUNE)),
            (O::Tel, [n @ (Valeur(_) | Chose), Fait]) => Some(n.clone()),
            // Deux calculs l'un a cote de l'autre ne se citent pas : ils s'additionnent, ou l'un des deux vaut.
            (O::Liste, _) if pieces.iter().any(|p| matches!(p, Arbre::Fait(O::Fois | O::Divise | O::Plus | O::Moins, _))) => None,
            (O::Liste, [Valeur(a), Valeur(b)]) if a == b => Some(Valeur(a.clone())),
            // « le taux, la duree et les modalites » : des noms cites ensemble ; des chiffres de deux mesures ne se citent pas.
            (O::Liste, [Valeur(_) | Chose, Valeur(_) | Chose]) => pieces.iter().all(|p| p.chiffre().is_none()).then_some(Chose),
            (O::Avec | O::De, _) if pieces[1].a_un_montant() => None,
            (O::Avec | O::De, [n @ (Valeur(_) | Chose), _]) => Some(n.clone()),
            (O::Ce, [n @ (Valeur(_) | Chose)]) => Some(n.clone()),
            (O::Intitule, [Valeur(_) | Chose]) => Some(Regle),
            // « l'allocation prevue a l'article L. 1621-2 » : un article n'est pas un tarif.
            (O::Tarif, _) if pieces[0].coeur().is_some_and(|c| c.contains(|d: char| d.is_ascii_digit())) => None,
            (O::Tarif, [Chose, Valeur(_)]) => Some(Regle),
            _ => None,
        }
    }

    /// La mesure du chiffre que porte le complement direct : un nombre, ou un calcul qui en part.
    fn chiffre(&self) -> Option<Unite> {
        use Operation as O;
        match self {
            Arbre::Nombre(_) | Arbre::Fait(O::Mesure, _) => match self.sorte() {
                Some(Sorte::Valeur(u)) => Some(u),
                _ => None,
            },
            Arbre::Fait(O::Fois | O::Divise, p) => p[0].chiffre(),
            // « reporte au terme d'un delai de sept jours » : le chiffre est celui du delai, et il reste dit.
            Arbre::Fait(O::De | O::Avec, p) => p[0].chiffre().or_else(|| p[1].chiffre().filter(|_| matches!(p[0], Arbre::Mot(..)) && !matches!(p[1], Arbre::Fait(O::De | O::Avec, _)))),
            _ => None,
        }
    }

    /// Les cas d'une regle sous condition ; rien, quand elle vaut toujours.
    fn cas(&self) -> Vec<&Arbre> {
        match self {
            Arbre::Fait(Operation::Si, p) => vec![&p[0]],
            Arbre::Fait(Operation::Et | Operation::Autrement, p) => p.iter().flat_map(Arbre::cas).collect(),
            _ => Vec::new(),
        }
    }

    /// Ce nom-la est-il dit ici ? « l'indemnite legale » n'est pas « l'indemnite ».
    fn nomme(&self, nom: &Arbre) -> bool {
        match self {
            _ if self == nom => true,
            // « la duree de son contrat » parle du salarie, et n'est pas le salarie.
            Arbre::Fait(Operation::De, p) => p[0].coeur() != nom.coeur() && p[0].nomme(nom),
            Arbre::Fait(Operation::Avec | Operation::Tel, p) => p[0].coeur() != nom.coeur() && p[0].nomme(nom) || p[1].nomme(nom),
            // « 28 cachets » compte des cachets : ce n'est pas le nombre qu'on definit.
            Arbre::Fait(Operation::Mesure, p) => p[0].nomme(nom),
            Arbre::Fait(_, p) => p.iter().any(|a| a.nomme(nom)),
            _ => false,
        }
    }

    /// Les mesures qu'un groupe verbal attend de son sujet : « est egal a la part », en euros ou sans mesure.
    pub fn attendues(&self) -> Vec<Sorte> {
        match self {
            Arbre::Fait(_, p) if self.sorte() == Some(Sorte::Predicat) => {
                let sujet = p.iter().any(|a| matches!(a, Arbre::Mot(m, _) if m == SUJET));
                p.iter().filter(|a| a.sorte() != Some(Sorte::Predicat)).filter(|_| sujet).filter_map(Arbre::sorte).chain(p.iter().flat_map(Arbre::attendues)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Ce qu'un nombre compte : « le nombre d'annees d'anciennete » compte des annees.
    pub(crate) fn compte(&self) -> Option<&str> {
        match self {
            Arbre::Fait(Operation::Nombre, p) => p[0].coeur(),
            _ => None,
        }
    }

    /// Le mot au coeur d'un nom precise.
    pub fn coeur(&self) -> Option<&str> {
        match self {
            Arbre::Mot(m, _) => Some(m),
            Arbre::Fait(Operation::Avec | Operation::De | Operation::Ce | Operation::Tel | Operation::Chaque | Operation::Parmi, p) => p.first().and_then(Arbre::coeur),
            _ => None,
        }
    }

    /// Ce nom est-il ecrit quelque part dans la regle ?
    pub fn nommee(&self, nom: &str) -> bool {
        match self {
            Arbre::Mot(m, _) => m == nom,
            Arbre::Nombre(_) => false,
            Arbre::Fait(_, p) => p.iter().any(|a| a.nommee(nom)),
        }
    }

    /// Un montant ou un pourcentage pris dans un nom (« la limite de 85 euros ») ne compterait dans aucun calcul ; une condition, si.
    fn a_un_montant(&self) -> bool {
        use Operation as O;
        let seul = match self.chiffre() {
            Some(u) => u == Unite::lue("€") || matches!(self, Arbre::Fait(O::Divise, _)),
            None => false,
        };
        seul || match self {
            Arbre::Fait(O::Tel | O::Parmi, p) => p[0].a_un_montant(),
            Arbre::Fait(_, p) => p.iter().any(Arbre::a_un_montant),
            _ => false,
        }
    }

    /// Chaque nom reduit a ses mots, sans dire auquel chacun se rattache : c'est le meme calcul.
    pub fn sans_rattachement(&self) -> Arbre {
        self.partout(&|a| match a {
            Arbre::Fait(Operation::Avec | Operation::De | Operation::Liste, _) => {
                let dit = a.to_string().replace(['[', ']'], "");
                let mut mots: Vec<&str> = dit.split(' ').collect();
                mots.sort_unstable();
                Some(Arbre::Mot(mots.join(" "), None))
            }
            _ => None,
        })
    }

    pub(crate) fn partout(&self, f: &dyn Fn(&Arbre) -> Option<Arbre>) -> Arbre {
        match (f(self), self) {
            (Some(neuf), _) => neuf,
            (None, Arbre::Fait(o, p)) => Arbre::Fait(*o, p.iter().map(|a| a.partout(f)).collect()),
            (None, autre) => autre.clone(),
        }
    }

    /// Le premier choix entre deux noms, « le premier ou le dernier mois ».
    fn choix(&self) -> Option<&Arbre> {
        let Arbre::Fait(o, p) = self else { return None };
        match (o, self.sorte()) {
            // « sauf si c'est une association ou une fondation » : ni l'une ni l'autre. Un choix nie se deplie sous sa negation.
            (Operation::Non, _) => None,
            (Operation::Ou | Operation::Et, Some(Sorte::Valeur(_) | Sorte::Chose)) => Some(self),
            _ => p.iter().find_map(Arbre::choix),
        }
    }

    /// La piece entiere avec l'un, puis avec l'autre : partout ou ce choix est dit, c'est le meme qui vaut.
    fn deplie_un_nom(&self) -> Option<(Operation, Arbre, Arbre)> {
        let choix = self.choix()?;
        let Arbre::Fait(lien, p) = choix else { return None };
        let avec = |x: &Arbre| self.partout(&|a| (a == choix).then(|| x.clone()));
        // « un samedi, un dimanche ou un jour ferie » : l'un des trois.
        let premier = match &p[0] {
            Arbre::Fait(Operation::Liste, l) => Arbre::Fait(*lien, l.clone()),
            autre => autre.clone(),
        };
        Some((*lien, avec(&premier), avec(&p[1])))
    }

    /// Les noms, entiers ou complements d'un autre, dans l'ordre ou ils se lisent.
    fn nommes<'a>(&'a self, out: &mut Vec<&'a Arbre>) {
        if matches!(self, Arbre::Mot(..) | Arbre::Fait(Operation::Avec | Operation::De, _)) && !out.contains(&self) {
            out.push(self);
        }
        match self {
            Arbre::Fait(Operation::Ce, _) => {}
            Arbre::Fait(Operation::Avec, p) => if let Some(Arbre::Fait(Operation::De, q)) = p.first() { q[1].nommes(out) },
            Arbre::Fait(Operation::De, p) => p[1].nommes(out),
            Arbre::Fait(_, p) => p.iter().for_each(|a| a.nommes(out)),
            _ => {}
        }
    }

    /// Le fait qu'une regle etablit, sous ses dates et ses conditions.
    pub(crate) fn affirme(&self) -> Option<&Arbre> {
        match self {
            Arbre::Fait(Operation::Affirme, p) => p.first(),
            Arbre::Fait(Operation::AuPlusTard | Operation::AuPlusTot, p) => p[0].affirme(),
            Arbre::Fait(Operation::Si | Operation::Deroge, p) => p[1].affirme(),
            _ => None,
        }
    }

    /// Le sujet d'une regle : ce a quoi « il » renvoie dans la phrase suivante.
    pub fn sujet(&self) -> Option<&Arbre> {
        match self {
            Arbre::Fait(Operation::Si | Operation::Deroge, p) => p[1].sujet(),
            Arbre::Fait(Operation::Affirme | Operation::Et | Operation::Ou | Operation::Non | Operation::Permis | Operation::Doit | Operation::AuPlusTard | Operation::AuPlusTot, p) => p[0].sujet(),
            Arbre::Fait(Operation::Egal | Operation::Ajuste | Operation::Est | Operation::Depasse | Operation::AuMoins | Operation::Inferieur | Operation::AuPlus, p) => Some(p[0].dont_on_parle()),
            _ => None,
        }
    }

    /// « La contribution est exoneree dans la limite de », « le conge commence » : on parle de la contribution, du conge,
    /// pas de la part ni du debut que la tournure sous-entend.
    fn dont_on_parle(&self) -> &Arbre {
        match self {
            Arbre::Fait(Operation::De, p) if matches!(&p[0], Arbre::Mot(m, _) if m == "début" || m == "fin") => &p[1],
            Arbre::Fait(Operation::De, p) if matches!(&p[0], Arbre::Fait(Operation::Avec, q) if q[0] == Arbre::Mot("part".to_string(), None)) => &p[1],
            _ => self,
        }
    }

    /// Le nom sans la condition qui le choisit, et cette condition posee autour de la regle ou du fait.
    fn sorti(&self) -> Arbre {
        use Operation as O;
        let (nu, conditions) = self.nu();
        conditions.into_iter().rev().fold(nu, |r, c| match r.sorte() {
            Some(Sorte::Regle) => Arbre::Fait(O::Si, vec![c, r].into()),
            _ => Arbre::Fait(O::Et, vec![c, r].into()),
        })
    }

    /// Les noms d'une enumeration, un a un.
    pub(crate) fn elements<'a>(&'a self, out: &mut Vec<&'a Arbre>) {
        match self {
            Arbre::Fait(Operation::Liste, p) => p.iter().for_each(|x| x.elements(out)),
            _ => out.push(self),
        }
    }

    /// La piece sans les conditions que ses noms portent, et ces conditions.
    fn nu(&self) -> (Arbre, Vec<Arbre>) {
        use Operation as O;
        let conditions = std::cell::RefCell::new(Vec::new());
        let nu = self.partout(&|a| match a {
            // « les associations, et les mutuelles lorsqu'elles emploient… » : la condition de l'un n'est pas celle de l'autre.
            Arbre::Fait(O::Liste, _) if a.contient(O::Tel) => {
                let mut elements = Vec::new();
                a.elements(&mut elements);
                let (nus, cas): (Vec<Arbre>, Vec<Arbre>) = elements.iter().map(|x| {
                    let (nu, siennes) = x.nu();
                    let cas = [Arbre::Fait(O::Pour, vec![nu.clone()].into())].into_iter().chain(siennes).reduce(|a, b| Arbre::Fait(O::Et, vec![a, b].into()));
                    (nu, cas)
                }).filter_map(|(nu, cas)| cas.map(|c| (nu, c))).unzip();
                let un_des_cas = cas.into_iter().reduce(|a, b| Arbre::Fait(O::Ou, vec![a, b].into()));
                let neuf = un_des_cas.filter(|c| !conditions.borrow().contains(c));
                conditions.borrow_mut().extend(neuf);
                nus.into_iter().reduce(|a, b| Arbre::Fait(O::Liste, vec![a, b].into()))
            }
            // « 5 % pour l'employeur qui… » : la condition reste a son cas.
            Arbre::Fait(O::Selon, p) => match (p[0].conditions_sorties(), p[1].sorti()) {
                (c, Arbre::Fait(O::Et, q)) if p[1].contient(O::Tel) => Some(Arbre::Fait(O::Selon, vec![Arbre::Fait(O::Et, vec![c, q[0].clone()].into()), q[1].clone()].into())),
                (c, v) => Some(Arbre::Fait(O::Selon, vec![c, v].into())),
            },
            // « la remuneration qui a ete versee » dit laquelle ; « la remuneration qui depasse » est une condition.
            Arbre::Fait(O::Tel, p) if matches!(p[0].sorte(), Some(Sorte::Valeur(_))) => match &p[1] {
                Arbre::Fait(O::Est, q) if q[0] == p[0] => Some(Arbre::Fait(O::De, vec![p[0].sorti(), q[1].sorti()].into())),
                _ => p[0].sorti_de(&p[1], &conditions),
            },
            Arbre::Fait(O::Tel, p) => p[0].sorti_de(&p[1], &conditions),
            _ => None,
        });
        (nu, conditions.into_inner())
    }

    /// Le nom nu, sa condition mise de cote.
    fn sorti_de(&self, condition: &Arbre, conditions: &std::cell::RefCell<Vec<Arbre>>) -> Option<Arbre> {
        let c = condition.sorti();
        if !conditions.borrow().contains(&c) {
            conditions.borrow_mut().push(c);
        }
        Some(self.sorti())
    }

    /// Chaque condition portee par un nom passe au « si » de sa regle.
    pub fn conditions_sorties(&self) -> Arbre {
        use Operation as O;
        match self {
            Arbre::Fait(o @ (O::Si | O::Et | O::Ou | O::Non | O::Deroge), p) if matches!(self.sorte(), Some(Sorte::Regle | Sorte::Fait)) => Arbre::Fait(*o, p.iter().map(Arbre::conditions_sorties).collect()),
            _ => self.sorti(),
        }
    }

    /// Le nom dont parle une valeur bornee : « l'indemnite, dans la limite de ».
    fn un_nom(&self) -> &Arbre {
        match self {
            Arbre::Fait(Operation::PlusPetit | Operation::PlusGrand | Operation::Moins, p) => p[0].un_nom(),
            _ => self,
        }
    }

    /// Encore repris sans qu'on sache de quoi.
    pub fn reste_repris(&self) -> bool {
        match self {
            Arbre::Mot(m, _) => [IL, ELLE, CELUI].contains(&m.as_str()),
            Arbre::Fait(_, p) => p.iter().any(Arbre::reste_repris),
            Arbre::Nombre(_) => false,
        }
    }

    /// Les sujets d'une piece, le dernier lu d'abord : ceux de ses conditions, puis le sien.
    fn sujets<'a>(&'a self, out: &mut Vec<&'a Arbre>) {
        if let Arbre::Fait(o, p) = self {
            match o {
                Operation::Deroge => p[1].sujets(out),
                Operation::Si | Operation::Non | Operation::Affirme => p.iter().for_each(|x| x.sujets(out)),
                Operation::Selon => p[0].sujets(out),
                Operation::Et | Operation::Ou | Operation::Autrement | Operation::Sinon => p.iter().rev().for_each(|x| x.sujets(out)),
                _ => out.extend(self.sujet()),
            }
        }
    }

    /// Les gens qu'une piece nomme, chacun par son nom.
    pub(crate) fn gens(&self, langue: &Langue) -> Vec<String> {
        match self {
            Arbre::Mot(m, _) => langue.nom(m).filter(|n| n.est.is_some()).map(|_| m.clone()).into_iter().collect(),
            Arbre::Nombre(_) => Vec::new(),
            Arbre::Fait(_, p) => p.iter().flat_map(|x| x.gens(langue)).collect(),
        }
    }

    /// Les employeurs qu'une condition de la regle enumere (« pour A, ou pour B et… »).
    pub(crate) fn gens_d_une_condition(&self, langue: &Langue) -> Vec<String> {
        match self {
            Arbre::Fait(Operation::Si, p) => match p[0].ceux(langue) {
                Some(g) if g.len() > 1 => p[0].gens(langue),
                _ => p[1].gens_d_une_condition(langue),
            },
            Arbre::Fait(_, p) => p.iter().map(|x| x.gens_d_une_condition(langue)).find(|g| !g.is_empty()).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn ceux(&self, langue: &Langue) -> Option<Vec<Arbre>> {
        match self {
            Arbre::Fait(Operation::Ou, p) => Some([p[0].ceux(langue)?, p[1].ceux(langue)?].concat()),
            Arbre::Fait(Operation::Et, p) => p[0].ceux(langue),
            Arbre::Fait(Operation::Pour, p) => {
                let mut gens = Vec::new();
                p[0].elements(&mut gens);
                gens.iter().all(|x| x.qui_c_est(langue) == Some(EMPLOYEUR)).then(|| gens.into_iter().cloned().collect())
            }
            _ => None,
        }
    }

    /// « la taxe due par A, B, et C lorsque… n'est exigible que… » : une condition, « celui que le texte nomme », et la taxe sans la liste.
    pub(crate) fn sans_les_gens(&self, ceux_la: &Arbre, langue: &Langue) -> Arbre {
        self.partout(&|a| {
            let Arbre::Fait(Operation::Si, p) = a else { return None };
            let gens = p[0].ceux(langue).filter(|g| g.len() > 1)?;
            let de_la_liste = |x: &Arbre| {
                let mut dits = Vec::new();
                x.elements(&mut dits);
                dits.iter().all(|d| gens.contains(d))
            };
            let suite = p[1].partout(&|x| match x {
                Arbre::Fait(Operation::De | Operation::Avec, q) if de_la_liste(&q[1]) => Some(q[0].clone()),
                _ => None,
            });
            Some(Arbre::Fait(Operation::Si, vec![ceux_la.clone(), suite].into()))
        })
    }

    pub(crate) fn est_quelqu_un(&self, langue: &Langue) -> bool {
        self.qui_c_est(langue).is_some()
    }

    /// Une personne ou un employeur, d'apres le vocabulaire ; d'une liste, ce qu'ils sont tous.
    fn qui_c_est<'a>(&self, langue: &'a Langue) -> Option<&'a str> {
        match self {
            // « les syndicats et leurs unions mentionnes au titre III » : les uns et les autres.
            Arbre::Fait(Operation::Liste, p) => {
                let premier = p[0].qui_c_est(langue);
                premier.filter(|q| p.iter().all(|x| x.qui_c_est(langue) == Some(*q)))
            }
            Arbre::Fait(Operation::De | Operation::Avec | Operation::Tel, p) => p[0].qui_c_est(langue),
            _ => self.coeur().and_then(|n| langue.nom(n)).and_then(|n| n.est.as_deref()),
        }
    }

    /// Une piece qui nomme quelqu'un : un salarie, un employeur.
    fn nomme_quelqu_un(&self, langue: &Langue) -> bool {
        match self {
            Arbre::Mot(m, _) => langue.nom(m).is_some_and(|n| n.est.is_some()),
            Arbre::Nombre(_) => false,
            Arbre::Fait(_, p) => p.iter().any(|x| x.nomme_quelqu_un(langue)),
        }
    }

    /// « il », « son », « ce », « celui » : chacun devient ce dont le texte vient de parler, qui s'accorde avec lui. Ce que rien
    /// ne nomme reste tel quel, et se voit.
    pub(crate) fn reprises(&self, connus: &[&Arbre], langue: &Langue) -> Result<Arbre, String> {
        use Operation as O;
        let de = |x: &Arbre, plus: &[&Arbre]| x.reprises(&[plus, connus].concat(), langue);
        let convient = |s: &Arbre, genre: Option<bool>| match (s.coeur().and_then(|m| langue.genre(m)), genre) {
            (Some(a), Some(b)) => a == b,
            _ => true,
        };
        let (o, p) = match self {
            Arbre::Mot(m, u) if m == IL || m == ELLE => {
                // Le plus proche qui s'accorde, et lui seul ; « il » sans mesure prend celle du nom qu'il reprend.
                let trouve = connus.iter().filter(|s| s.coeur().is_some()).find(|s| convient(s, Some(m == ELLE))).filter(|s| u.is_none() || s.sorte() == self.sorte());
                return Ok(match trouve {
                    Some(s) => (*s).clone(),
                    None => self.clone(),
                });
            }
            Arbre::Mot(m, u) if m == CELUI => {
                // « le taux est celui du bareme » : le taux que dit le bareme, et sa mesure est celle du taux.
                let trouve = connus.iter().filter(|s| u.is_none() || s.sorte() == self.sorte()).find_map(|s| Some((s.coeur()?, s.sorte())));
                return Ok(match trouve {
                    Some((s, Some(Sorte::Valeur(u)))) => Arbre::Mot(s.to_string(), Some(u)),
                    Some((s, _)) => Arbre::Mot(s.to_string(), u.clone()),
                    None => self.clone(),
                });
            }
            Arbre::Mot(..) | Arbre::Nombre(_) => return Ok(self.clone()),
            Arbre::Fait(o, p) => (*o, p),
        };
        match (o, &p[..]) {
            // « ce montant », « son montant » : la somme dont on vient de parler.
            (O::Ce, [Arbre::Mot(m, _)]) | (O::Avec, [Arbre::Mot(m, _), Arbre::Mot(_, _)]) if m == MONTANT && (o == O::Ce || p[1].to_string() == SON) && connus.iter().any(|s| s.sorte() == self.sorte() && s.coeur().is_some()) => {
                let dit = |s: &Arbre| s.sorte() == self.sorte() && s.coeur().is_some_and(|c| c.starts_with(MONTANT));
                let mut noms = Vec::new();
                connus.iter().for_each(|s| s.nommes(&mut noms));
                if let Some(s) = noms.iter().find(|s| dit(s)) {
                    return Ok((*s).clone());
                }
                Ok(connus.iter().find(|s| s.sorte() == self.sorte() && s.coeur().is_some()).map_or_else(|| self.clone(), |s| (*s).clone()))
            }
            (O::Ce, [nom]) => {
                for s in connus {
                    let mut noms = Vec::new();
                    s.nommes(&mut noms);
                    // « ce plafond » : le plafond annuel de la securite sociale.
                    let meme = |n: &Arbre| matches!((n.coeur(), nom.coeur()), (Some(a), Some(b)) if a == b || a.strip_prefix(b).is_some_and(|s| s.starts_with(' ')));
                    match &noms.iter().filter(|n| meme(n)).collect::<Vec<_>>()[..] {
                        [] => {}
                        [seul] => return Ok((**seul).clone()),
                        _ => return Err(format!("« ce {} » : plusieurs le nomment", nom)),
                    }
                }
                Ok(Arbre::Fait(o, vec![de(nom, &[])?].into()))
            }
            // « la prime est versee au salarie si son anciennete… » : celle de la personne que la phrase nomme, et non de la prime.
            (O::Avec, [nom, Arbre::Mot(m, _)]) if m == SON && nom.coeur().and_then(|n| langue.nom(n)).is_some_and(|n| n.chez.is_some()) => {
                let mut noms = Vec::new();
                connus.iter().for_each(|s| s.nommes(&mut noms));
                let va = |s: &&&Arbre| matches!((nom.coeur(), s.coeur()), (Some(n), Some(de)) if langue.se_dit_de(n, de) == Some(true));
                match noms.iter().find(va) {
                    Some(s) => Ok(Arbre::Fait(O::De, vec![de(nom, &[])?, (*s).clone()].into())),
                    None => Ok(self.clone()),
                }
            }
            (O::Avec, [nom, Arbre::Mot(m, _)]) if m == SON => match connus.iter().find(|s| s.coeur().is_some()) {
                // « le montant du salaire… son montant » : celui du salaire.
                Some(Arbre::Fait(O::De, q)) if q[0].coeur() == nom.coeur() => Ok(Arbre::Fait(O::De, vec![de(nom, &[])?, q[1].clone()].into())),
                Some(s) => Ok(Arbre::Fait(O::De, vec![de(nom, &[])?, (*s).clone()].into())),
                None => Ok(self.clone()),
            },
            // « les etablissements crees durant l'annee de leur creation », « chaque salarie, au titre de sa remuneration » : les leurs.
            (O::Avec, [nom, suite @ Arbre::Fait(..)]) if nom.est_quelqu_un(langue) && suite.contient_le_mot(SON) && !suite.nomme_quelqu_un(langue) => {
                let nom = de(nom, &[])?;
                let suite = de(suite, &[&nom])?;
                Ok(Arbre::Fait(o, vec![nom, suite].into()))
            }
            // « l'annee de leur creation et les deux annees suivantes » : la meme annee, redite.
            (O::Liste, [a, Arbre::Fait(O::Apres, q)]) if q[0] == *a => {
                let a = de(a, &[])?;
                let apres = Arbre::Fait(O::Apres, vec![a.clone(), q[1].clone()].into());
                Ok(Arbre::Fait(o, vec![a, apres].into()))
            }
            // « les associations et leurs groupements » : ceux des associations. « A, B et leurs groupements » : ceux de B, ou des deux ? Il se voit.
            (O::Liste, [a, b]) if b.contient_le_mot(SON) => {
                let a = de(a, &[])?;
                let b = match &a {
                    Arbre::Fait(O::Liste, _) => {
                        let (le_mot, garde) = (Arbre::Mot(SON.to_string(), None), Arbre::Mot(format!("={}", SON), None));
                        de(&b.partout(&|x| (*x == le_mot).then(|| garde.clone())), &[])?.partout(&|x| (*x == garde).then(|| le_mot.clone()))
                    }
                    seul => b.reprises(&[seul], langue)?,
                };
                Ok(Arbre::Fait(o, vec![a, b].into()))
            }
            (O::Apropos, [sujet, regle]) => {
                let sujet = de(sujet, &[])?;
                de(regle, &[&sujet])
            }
            (O::Tel, [nom, fait]) => {
                let nom = de(nom, &[])?;
                let fait = de(fait, &[&nom])?;
                Ok(Arbre::Fait(o, vec![nom, fait].into()))
            }
            (O::Si, [condition, regle]) => {
                let mut dits = Vec::new();
                regle.sujets(&mut dits);
                let deja = regle.sujet().into_iter().chain(dits).filter(|s| !connus.contains(s));
                // « deux fois le plafond annuel, sauf si elle excede dix fois ce plafond » : la regle a deja nomme le plafond.
                let condition = de(condition, &deja.chain([regle]).collect::<Vec<_>>())?;
                let mut lus = Vec::new();
                condition.sujets(&mut lus);
                Ok(Arbre::Fait(o, vec![condition.clone(), de(regle, &lus)?].into()))
            }
            (O::Selon, [condition, valeur]) => {
                let condition = de(condition, &[])?;
                let mut lus = Vec::new();
                condition.sujets(&mut lus);
                Ok(Arbre::Fait(o, vec![condition.clone(), de(valeur, &lus)?].into()))
            }
            (O::Sinon, [a, b]) => {
                let a = de(a, &[])?;
                let mut lus = Vec::new();
                a.sujets(&mut lus);
                lus.push(&a);
                let b = de(b, &lus)?;
                Ok(Arbre::Fait(o, vec![a, b].into()))
            }
            (O::Et | O::Ou | O::Autrement, [a, b]) => {
                // « son taux est fixe a…, a la charge de… » : le meme nom, redit, reste celui qu'on a trouve.
                let ecrit = a.sujet();
                let a = de(a, &[])?;
                let garde = Arbre::Mot(format!("={}", a), None);
                let mut lus = Vec::new();
                a.sujets(&mut lus);
                // « si A, X vaut 5 %, sinon il est nul » : la suite parle de X, pas de ce que dit la condition.
                if !matches!(b, Arbre::Fait(O::Si, _)) && a.sorte() == Some(Sorte::Regle) {
                    lus.splice(0..0, a.sujet());
                }
                // « n'est pas assujetti a la TVA, ou si… cette taxe » : celle que la phrase vient de nommer.
                lus.push(&a);
                // Une autre condition change de mois : « ce mois » n'y est plus le premier.
                let ecrit = ecrit.filter(|e| !(matches!(b, Arbre::Fait(O::Si, _)) && e.contient(O::Ce)));
                let b = b.partout(&|x| (Some(x) == ecrit).then(|| garde.clone()));
                let b = match &b {
                    // Le cas contraire garde la condition deja lue, et parle encore de ce que la regle fixe.
                    Arbre::Fait(O::Si, q) if matches!(&q[0], Arbre::Fait(O::Non, _)) && a.sorte() == Some(Sorte::Regle) => {
                        let condition = de(&q[0], &lus)?;
                        lus.splice(0..0, a.sujet());
                        Arbre::Fait(O::Si, vec![condition, de(&q[1], &lus)?].into())
                    }
                    _ => de(&b, &lus)?,
                };
                let b = match a.sujet() {
                    Some(dit) => b.partout(&|x| (*x == garde).then(|| dit.clone())),
                    None => b,
                };
                Ok(Arbre::Fait(o, vec![a, b].into()))
            }
            (O::Egal | O::Ajuste | O::Est | O::Depasse | O::AuMoins | O::Inferieur | O::AuPlus, [sujet, suite]) => {
                // Le meme nom, redit dans la suite (« X est reduit de »), reste le meme nom.
                let dit = de(sujet, &[])?;
                let garde = Arbre::Mot(format!("={}", dit), None);
                let nom = dit.un_nom().clone();
                let suite = de(&suite.partout(&|a| (a == sujet).then(|| garde.clone())), &[&nom])?;
                let suite = suite.partout(&|a| (*a == garde).then(|| dit.clone()));
                if o == O::Egal && suite.nomme(&dit) {
                    return Err(format!("« {} » se définit par lui-même", dit));
                }
                Ok(Arbre::Fait(o, vec![dit, suite].into()))
            }
            _ => Ok(Arbre::Fait(o, p.iter().map(|x| de(x, &[])).collect::<Result<_, _>>()?)),
        }
    }

    /// « le premier ou le dernier mois est incomplet » : deux faits ; et deux regles, quand la suite dit « ce mois ».
    pub fn resolu(&self) -> Arbre {
        let Arbre::Fait(o, p) = self else { return self.clone() };
        // « pour les ouvriers et les employes » : pour les uns comme pour les autres.
        if let (Operation::Pour, [Arbre::Fait(Operation::Liste, l)]) = (*o, &p[..]) {
            return Arbre::Fait(Operation::Ou, l.iter().map(|x| Arbre::Fait(Operation::Pour, vec![x.clone()].into()).resolu()).collect());
        }
        // « la base et l'impot sont arrondis » : chacun l'est. « Ne peuvent exceder » peut parler de leur somme : reste tel quel.
        if let (Operation::Ajuste, [tous @ Arbre::Fait(Operation::Liste, l), suite]) = (*o, &p[..]) {
            if !suite.contient(Operation::PlusPetit) && !suite.contient(Operation::PlusGrand) {
                let chacun = l.iter().map(|x| Arbre::Fait(Operation::Ajuste, vec![x.clone(), suite.partout(&|a| (a == tous).then(|| x.clone()))].into()).resolu());
                return chacun.reduce(|a, b| Arbre::Fait(Operation::Et, vec![a, b].into())).unwrap_or_else(|| self.clone());
            }
        }
        let fait = |x: &Arbre| x.contient(Operation::Ce);
        match (o, &p[..], self.deplie_un_nom()) {
            (Operation::Autrement, [a, b], _) => {
                let (a, b) = (a.resolu(), b.resolu());
                let aucun = a.cas().into_iter().cloned().reduce(|x, y| Arbre::Fait(Operation::Ou, vec![x, y].into())).map(|c| Arbre::Fait(Operation::Non, vec![c].into()));
                match aucun {
                    Some(c) => Arbre::Fait(Operation::Et, vec![a, Arbre::Fait(Operation::Si, vec![c, b].into())].into()),
                    None => Arbre::Fait(*o, vec![a, b].into()),
                }
            }
            (Operation::Si, [condition, regle], _) if fait(regle) && condition.deplie_un_nom().is_some() => {
                let suites = condition.deplie_un_nom().into_iter().flat_map(|(_, a, b)| [a, b]);
                Arbre::Fait(Operation::Et, suites.map(|c| Arbre::Fait(Operation::Si, vec![c, regle.clone()].into()).resolu()).collect())
            }
            // « n'est du ni par l'un ni par l'autre » : pas par l'un, et pas par l'autre.
            (Operation::Affirme, [Arbre::Fait(Operation::Non, n)], _) if n[0].deplie_un_nom().is_some() => {
                let suites = n[0].deplie_un_nom().into_iter().flat_map(|(_, a, b)| [a, b]);
                Arbre::Fait(Operation::Et, suites.map(|x| Arbre::Fait(*o, vec![Arbre::Fait(Operation::Non, vec![x].into())].into()).resolu()).collect())
            }
            // « calculee sur le bulletin d'artiste ou de technicien » : sur l'un comme sur l'autre.
            (Operation::Affirme, _, Some((_, a, b))) => Arbre::Fait(Operation::Et, vec![a.resolu(), b.resolu()].into()),
            (_, _, Some((lien, a, b))) if self.sorte() == Some(Sorte::Fait) => Arbre::Fait(lien, vec![a.resolu(), b.resolu()].into()),
            _ => Arbre::Fait(*o, p.iter().map(Arbre::resolu).collect()),
        }
    }

    /// « entre dix et quinze ans…, d'au moins quinze ans » : a quinze ans, c'est le palier qui commence qui vaut.
    pub(crate) fn paliers(&self) -> Arbre {
        use Operation as O;
        fn cas<'a>(a: &'a Arbre, out: &mut Vec<&'a Arbre>) {
            match a {
                Arbre::Fait(O::Selon | O::Si, p) => {
                    out.push(&p[0]);
                    cas(&p[1], out);
                }
                Arbre::Fait(_, p) => p.iter().for_each(|x| cas(x, out)),
                _ => {}
            }
        }
        let mut conditions = Vec::new();
        cas(self, &mut conditions);
        let commence = |x: &Arbre, suivant: &Arbre| matches!(x, Arbre::Fait(O::AuPlus, p) if suivant.cherche(&|y| matches!(y, Arbre::Fait(O::AuMoins, q) if q == p)));
        let touchent: Vec<(Arbre, Arbre)> = conditions.windows(2).map(|w| (w[0].clone(), w[0].partout(&|x| match x {
            Arbre::Fait(_, p) if commence(x, w[1]) => Some(Arbre::Fait(O::Inferieur, p.clone())),
            _ => None,
        }))).filter(|(a, b)| a != b).collect();
        self.partout(&|x| touchent.iter().find(|(a, _)| a == x).map(|(_, b)| b.clone()))
    }

    fn contient_le_mot(&self, cherche: &str) -> bool {
        self.cherche(&|a| matches!(a, Arbre::Mot(m, _) if m == cherche))
    }

    pub(crate) fn cherche(&self, est: &dyn Fn(&Arbre) -> bool) -> bool {
        est(self) || matches!(self, Arbre::Fait(_, p) if p.iter().any(|a| a.cherche(est)))
    }

    pub fn contient(&self, cherchee: Operation) -> bool {
        matches!(self, Arbre::Fait(o, p) if *o == cherchee || p.iter().any(|x| x.contient(cherchee)))
    }

    /// Les noms que la regle demande a la paie.
    pub fn noms_demandes(&self) -> Vec<Arbre> {
        self.demandes().into_iter().map(|(a, _)| a).collect()
    }

    /// Ce que la paie doit donner pour que la regle tourne : les mesures et les faits, par leur nom.
    pub fn demande(&self) -> BTreeMap<String, &'static str> {
        self.demandes().into_iter().map(|(a, quoi)| (a.to_string(), quoi)).collect()
    }

    fn demandes(&self) -> Vec<(Arbre, &'static str)> {
        fn va(a: &Arbre, out: &mut Vec<(Arbre, &'static str)>) {
            match a {
                Arbre::Nombre(_) | Arbre::Fait(Operation::Date, _) => {}
                Arbre::Fait(Operation::Affirme | Operation::DemiMonte, _) => {}
                Arbre::Fait(Operation::Depuis | Operation::Jusque, _) => out.push((Arbre::Mot(crate::calcul::LE_JOUR.to_string(), None), "une date")),
                Arbre::Fait(Operation::Mesure, p) => va(&p[0], out),
                Arbre::Fait(Operation::Est | Operation::Durant | Operation::Pour | Operation::Permis | Operation::Doit | Operation::Conditions, _) => out.push((a.clone(), "oui ou non")),
                Arbre::Mot(..) | Arbre::Fait(Operation::Chaque | Operation::Avec | Operation::De | Operation::Ce | Operation::Nombre | Operation::Evolution | Operation::Liste | Operation::Moyenne | Operation::Total | Operation::Maximum | Operation::Minimum, _) => out.push((a.clone(), "une valeur")),
                Arbre::Fait(Operation::Egal | Operation::Deroge, p) => va(&p[1], out),
                Arbre::Fait(_, p) => p.iter().for_each(|x| va(x, out)),
            }
        }
        let mut out = Vec::new();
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
            (O::ArrondiAuDessus, [a, b]) => write!(f, "arrondi de ({}) à {} au-dessus", a, b),
            (O::ArrondiEnDessous, [a, b]) => write!(f, "arrondi de ({}) à {} en dessous", a, b),
            (O::Puissance, [a, b]) => write!(f, "{} puissance {}", if matches!(a, Arbre::Mot(..) | Arbre::Nombre(_)) { a.to_string() } else { format!("({})", a) }, b),
            (O::Selon, [c, v]) => write!(f, "{} SI {}", v, c),
            (O::Autrement, [a, b]) => write!(f, "{}\nSINON {}", a, b),
            (O::Apres, [a, b]) => write!(f, "{} après ({})", b, a),
            (O::Avant, [a, b]) => write!(f, "{} avant ({})", b, a),
            (O::Prochain, [a, b]) => write!(f, "le premier {} à partir de ({})", a, b),
            (O::Sinon, [a, b]) if matches!(a, Arbre::Fait(O::Selon | O::Sinon, _)) => write!(f, "{} ; SINON {}", a, b),
            (O::Moyenne, [a]) => write!(f, "moyenne de {}", a),
            (O::Total, [a]) => write!(f, "total de {}", a),
            (O::Maximum, [a]) => write!(f, "le plus élevé de {}", a),
            (O::Minimum, [a]) => write!(f, "le plus faible de {}", a),
            (O::Chaque, [a]) => write!(f, "chaque {}", a),
            (O::Chaque | O::Article, [.., a]) => write!(f, "{}", a),
            (O::Parmi, [a, c]) => write!(f, "{} où {}", a, c),
            (O::Durant, [a, d]) => write!(f, "{} PENDANT {}", a, d),
            (O::Conditions, [a]) => write!(f, "les conditions de {} sont remplies", a),
            (O::Deroge, [a, r]) => write!(f, "PAR DÉROGATION À {}\n  {}", a, r.to_string().replace('\n', "\n  ")),
            (O::Sinon, [a, b]) => write!(f, "({} ; à défaut {})", a, b),
            (O::Permis, [a]) => write!(f, "IL EST PERMIS QUE {}", a),
            (O::Doit, [a]) => write!(f, "IL FAUT QUE {}", a),
            (O::AuPlusTot, [r, q]) => write!(f, "{}\n  AU PLUS TÔT {}", r, q),
            (O::AuPlusTard, [r, q]) => write!(f, "{}\n  AU PLUS TARD {}", r, q),
            (O::JourEtMois, [j, m]) if m.sorte() == Some(Sorte::Chose) || !matches!(m, Arbre::Nombre(_)) => write!(f, "le {} de {}", j, m),
            (O::FinDeMois, [m]) => write!(f, "le dernier jour du mois de ({})", m),
            (O::JourEtMois, [j, m]) => write!(f, "le {} du mois {}", j, m),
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
            (O::Mesure, [a, b]) => write!(f, "{} {}", g(a), b),
            (O::Date, [j, m, a]) => write!(f, "{}/{}/{}", j, m, a),
            (O::Depuis, [d]) => write!(f, "à partir du {}", d),
            (O::Jusque, [d]) => write!(f, "jusqu'au {} compris", d),
            (O::Pour, [q]) => write!(f, "pour {}", q),
            (O::Avec, [a, b]) => write!(f, "{} {}", a, b),
            (O::De, [a, b]) => write!(f, "{} [{}]", a, b),
            (O::Ce, [a]) => write!(f, "ce {}", a),
            (O::Apropos, [a, r]) => write!(f, "à propos de {} : {}", a, r),
            (O::DemiMonte, _) => write!(f, "une moitié compte pour un"),
            (O::Evolution, [a]) => write!(f, "évolution de ({})", a),
            (O::Tel, [a, c]) => write!(f, "{} (tel que {})", a, c),
            (O::Intitule, [a]) => write!(f, "INTITULÉ : {}", a),
            (O::Tarif, [a, v]) => write!(f, "montant pour {} = {}", a, v),
            (O::Suite, [a, b]) => write!(f, "{} à {}", a, b),
            (O::Liste, [a, b]) => write!(f, "{} et {}", a, b),
            _ => Err(std::fmt::Error),
        }
    }
}
