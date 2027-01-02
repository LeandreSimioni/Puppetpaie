//! LE FRANCAIS TYPE D'UN ARTICLE : ce que le compilateur en a compris, ecrit comme le module « equivalence » le lit. Ce qu'il ne sait pas
//! dire est a sa place, sur une ligne « À COMPLÉTER » ; ce qu'il a lu sans lui donner d'effet est a cote.

use crate::arbre::{Arbre, Operation as O, Sorte};
use crate::langue::Langue;
use crate::lecture::{PhraseLue, Refus, GROUPE, TERME};
use crate::mots::{annee, decoupe};
use crate::notions::{coeur, mots};
use officiel::article::Article;
use rust_decimal::Decimal;
use socle::piece::format::JourIso;
use socle::piece::Zone;

const A_COMPLETER: &str = "À COMPLÉTER";
const RIEN_N_EST_DU: &str = "rien n'est dû";
/// La sorte d'un etat dont la negation dit que rien n'est du (« due », « exigible »).
const A_PAYER: &str = "à payer";

/// Un francais type par chose que l'article fait calculer, et ce qui reste a relire.
pub struct Rendu {
    pub regles: Vec<String>,
    pub a_relire: Vec<String>,
}

/// Un nom du francais type, et les mots qui le disent.
struct Nom {
    francais: String,
    sorte: String,
    lu: Option<(String, Vec<String>)>,
}

/// Les noms du francais type : la liste du module, et elle seule.
struct Noms(Vec<Nom>);

#[derive(serde::Deserialize)]
struct NomEcrit {
    francais: String,
    sorte: String,
}

impl Noms {
    fn lus(langue: &Langue) -> Result<Noms, String> {
        let ecrits: Vec<NomEcrit> = serde_json::from_str(include_str!("../../equivalence/mots.json")).map_err(|e| format!("equivalence/mots.json : {}", e))?;
        Ok(Noms(ecrits.into_iter().map(|n| {
            let lu = langue.lit_comme(&n.francais, GROUPE).or_else(|| langue.lit_comme(&n.francais, TERME));
            Nom { lu: lu.and_then(|a| Some((coeur(&a)?.to_string(), mots(&a)))), francais: n.francais, sorte: n.sorte }
        }).collect()))
    }

    /// LE NOM QUE CES MOTS DESIGNENT : celui qui les dit tous ; sinon le seul que l'article dit en entier ailleurs (« son montant annuel »,
    /// quand il parle de la taxe sur les salaires) ; sinon le plus precis de ceux dont ils disent tous les mots, et ce qu'ils disent en plus.
    fn designe(&self, dit: &Arbre, sortes: &[&str], article: &[String]) -> Result<(&str, Vec<String>), String> {
        // « employeur nommé par l'article 1679 A » : le nom est deja celui du module.
        if let Some(n) = self.0.iter().find(|n| sortes.contains(&n.sorte.as_str()) && n.francais == dit.to_string()) {
            return Ok((&n.francais, Vec::new()));
        }
        let (centre, dits) = (coeur(dit), mots(dit));
        let possibles: Vec<(&Nom, &Vec<String>)> = self.0.iter().filter(|n| sortes.contains(&n.sorte.as_str())).filter_map(|n| n.lu.as_ref().filter(|(c, _)| Some(c.as_str()) == centre).map(|(_, m)| (n, m))).collect();
        let tous = |a: &[String], b: &[String]| a.iter().all(|m| b.contains(m));
        if let Some((n, _)) = possibles.iter().find(|(_, m)| tous(&dits, m) && tous(m, &dits)) {
            return Ok((&n.francais, Vec::new()));
        }
        let entiers: Vec<_> = possibles.iter().filter(|(_, m)| tous(&dits, m) && m.iter().all(|x| article.contains(x))).collect();
        let plus = possibles.iter().filter(|(_, m)| tous(m, &dits)).map(|(_, m)| m.len()).max();
        let moins: Vec<_> = possibles.iter().filter(|(_, m)| tous(m, &dits) && Some(m.len()) == plus).collect();
        match (&entiers[..], &moins[..]) {
            ([(n, _)], _) => Ok((&n.francais, Vec::new())),
            ([_, _, ..], _) => Err(format!("plusieurs noms : {}", entiers.iter().map(|(n, _)| format!("« {} »", n.francais)).collect::<Vec<_>>().join(", "))),
            ([], [(n, m)]) => Ok((&n.francais, dits.into_iter().filter(|x| !m.contains(x)).collect())),
            _ => Err("aucun type ne porte ce nom".to_string()),
        }
    }
}

/// Un pas d'un calcul : ses conditions, et ce qui vaut alors.
struct Pas<'a> {
    conditions: Vec<&'a Arbre>,
    /// Ce qu'on calcule, et sa valeur ; rien, quand rien n'est du.
    vaut: Option<Vaut<'a>>,
}

#[derive(Clone, Copy)]
struct Vaut<'a> {
    nom: &'a Arbre,
    valeur: &'a Arbre,
    /// Le texte refait une somme deja calculee : « est arrondie a l'euro ».
    refaite: bool,
}

/// Une somme que le texte refait, et elle-meme avant lui.
const CHACUN: &str = "chacun";
const PART: &str = "part";
const LUI_MEME: &str = "lui-même";

struct Ecrit<'a> {
    langue: &'a Langue,
    noms: &'a Noms,
    /// Tous les mots que l'article dit.
    article: Vec<String>,
    /// « 0,50 est comptée pour 1 » : l'article le dit.
    demi_monte: bool,
    /// Ce que le calcul recoit, dans l'ordre ou il le demande.
    recoit: Vec<String>,
    manque: Vec<String>,
    a_relire: Vec<String>,
}

const CHIFFRES: [&str; 3] = ["montant", "quantite", "taux"];

impl Ecrit<'_> {
    fn manque(&mut self, quoi: String) {
        if !self.manque.contains(&quoi) {
            self.manque.push(quoi);
        }
    }

    fn nom(&mut self, dit: &Arbre, sortes: &[&str]) -> String {
        let ecrit = dit.to_string().replace(['[', ']'], "");
        // « la part exigible de la taxe due » : la taxe exigible.
        let a_payer = |x: &Arbre| x.coeur().is_some_and(|c| self.langue.mots.iter().any(|(_, m)| m.mot == c && m.est.as_deref() == Some(A_PAYER)));
        let entier = match dit {
            Arbre::Fait(O::De, p) => match (&p[0], &p[1]) {
                (Arbre::Fait(O::Avec, q), x) if q[0].to_string() == PART && a_payer(&q[1]) => {
                    let nu = x.partout(&|a| match a {
                        Arbre::Fait(O::Avec | O::De, r) if a_payer(&r[1]) => Some(r[0].clone()),
                        _ => None,
                    });
                    Some(Arbre::Fait(O::Avec, vec![nu, q[1].clone()].into()))
                }
                _ => None,
            },
            _ => None,
        };
        let dit = entier.as_ref().filter(|e| self.noms.designe(e, sortes, &self.article).is_ok()).unwrap_or(dit);
        match self.noms.designe(dit, sortes, &self.article) {
            Ok((nom, en_plus)) => {
                if !en_plus.is_empty() {
                    let quoi = format!("« {} » est « {} » ; le texte dit en plus : {}", ecrit, nom, en_plus.join(", "));
                    if !self.a_relire.contains(&quoi) {
                        self.a_relire.push(quoi);
                    }
                }
                nom.to_string()
            }
            Err(pourquoi) => {
                self.manque(format!("« {} » : {}", ecrit, pourquoi));
                ecrit
            }
        }
    }

    fn recu(&mut self, dit: &Arbre, sortes: &[&str]) -> String {
        let nom = if matches!(dit, Arbre::Mot(m, _) if m == LUI_MEME) { LUI_MEME.to_string() } else { self.nom(dit, sortes) };
        if !self.recoit.contains(&nom) {
            self.recoit.push(nom.clone());
        }
        nom
    }

    /// `rang` : 0, toute valeur ; 1, a droite d'un « − » ; 2, dans un produit.
    fn valeur(&mut self, a: &Arbre, rang: u8) -> String {
        let (le_sien, dit) = match a {
            Arbre::Fait(O::Mesure, p) if matches!(p[0], Arbre::Nombre(_)) => (2, self.mesure(&p[0], &p[1])),
            Arbre::Fait(O::Plus, p) => (0, format!("{} + {}", self.valeur(&p[0], 0), self.valeur(&p[1], 1))),
            Arbre::Fait(O::Moins, p) => (0, format!("{} − {}", self.valeur(&p[0], 0), self.valeur(&p[1], 1))),
            Arbre::Fait(O::Fois, p) => match (&p[0], &p[1]) {
                (taux, Arbre::Fait(O::Evolution, l)) => {
                    // « dans la meme proportion que la limite » : ce qu'elle vaut, sur ce qu'elle valait.
                    let (neuve, x) = (self.recu(&l[0], &CHIFFRES), self.valeur(taux, 2));
                    let ancienne = ["ancien ", "ancienne "].iter().map(|m| format!("{}{}", m, neuve)).find(|n| self.noms.0.iter().any(|m| m.francais == *n));
                    let ancienne = ancienne.unwrap_or_else(|| {
                        self.manque(format!("« {} » d'avant : aucun type ne porte ce nom", neuve));
                        format!("{} d'avant", neuve)
                    });
                    if !self.recoit.contains(&ancienne) {
                        self.recoit.push(ancienne.clone());
                    }
                    (1, format!("{} × {} / {}", x, neuve, ancienne))
                }
                (taux, x) => (1, format!("{} × {}", self.valeur(taux, if matches!(taux, Arbre::Fait(O::Divise, _)) { 0 } else { 1 }), self.valeur(x, 2))),
            },
            Arbre::Fait(O::Divise, p) => match (&p[0], &p[1]) {
                (Arbre::Nombre(t), Arbre::Nombre(c)) if *c == Decimal::ONE_HUNDRED => (2, format!("{} %", nombre(t))),
                (Arbre::Nombre(h), Arbre::Nombre(b)) => (2, format!("{}/{}", h.normalize(), b.normalize())),
                (h, b) => (1, format!("{} / {}", self.valeur(h, 1), self.valeur(b, 2))),
            },
            Arbre::Fait(O::PlusPetit, p) => (2, format!("le plus petit de ({} ; {})", self.valeur(&p[0], 0), self.valeur(&p[1], 0))),
            Arbre::Fait(O::PlusGrand, p) => (2, format!("le plus grand de ({} ; {})", self.valeur(&p[0], 0), self.valeur(&p[1], 0))),
            Arbre::Fait(O::Arrondi, p) => (2, format!("arrondi de ({}) {}", self.valeur(&p[0], 0), self.arrondi(&p[1]))),
            Arbre::Nombre(n) => (2, nombre(n)),
            Arbre::Mot(..) | Arbre::Fait(O::Avec | O::De | O::Ce | O::Nombre, _) => (2, self.recu(a, &CHIFFRES)),
            autre => {
                self.manque(format!("« {} » : le français typé n'a pas encore cette opération", autre));
                (2, autre.to_string())
            }
        };
        if le_sien < rang { format!("({})", dit) } else { dit }
    }

    fn mesure(&mut self, n: &Arbre, unite: &Arbre) -> String {
        let Arbre::Nombre(n) = n else { return String::new() };
        let seul = n.trunc() <= Decimal::ONE;
        let unite = unite.to_string();
        let accordee = if seul || unite.ends_with(['s', 'x', '€']) { unite } else { format!("{}s", unite) };
        format!("{} {}", nombre(n), accordee)
    }

    fn arrondi(&mut self, pas: &Arbre) -> String {
        let pas = match pas {
            Arbre::Fait(O::Mesure, p) if p[1].to_string() == "€" => match p[0] {
                Arbre::Nombre(n) => Some(n.normalize()),
                _ => None,
            },
            _ => None,
        };
        match pas {
            Some(n) if n == Decimal::ONE && self.demi_monte => "à l'euro le plus proche, 50 centimes comptant pour un euro".to_string(),
            Some(n) if n == Decimal::ONE => {
                self.manque("50 centimes : l'article ne dit pas s'ils comptent pour un euro".to_string());
                "à l'euro le plus proche".to_string()
            }
            Some(n) if n == Decimal::new(1, 2) => "au centime le plus proche".to_string(),
            _ => {
                self.manque("un arrondi que le français typé n'a pas encore".to_string());
                "au plus proche".to_string()
            }
        }
    }

    /// `rang` : 0, toute condition ; 1, entre deux OU ; 2, entre deux ET.
    fn condition(&mut self, c: &Arbre, rang: u8) -> String {
        let compare = |o: &O| match o {
            O::Depasse => Some(">"),
            O::AuMoins => Some("≥"),
            O::Inferieur => Some("<"),
            O::AuPlus => Some("≤"),
            O::Vaut => Some("="),
            _ => None,
        };
        let (le_sien, dit) = match c {
            Arbre::Fait(O::Et, p) => (1, format!("{} ET {}", self.condition(&p[0], 2), self.condition(&p[1], 2))),
            Arbre::Fait(O::Ou, p) => (0, format!("{} OU {}", self.condition(&p[0], 1), self.condition(&p[1], 1))),
            Arbre::Fait(O::Non, p) => (3, format!("PAS {}", self.condition(&p[0], 3))),
            Arbre::Fait(o, p) if compare(o).is_some() => (2, format!("{} {} {}", self.valeur(&p[0], 0), compare(o).into_iter().collect::<String>(), self.valeur(&p[1], 0))),
            // « en cas de faute grave », « le salarie est cadre » : le fait est dans ce qu'on en dit.
            Arbre::Fait(O::Pour, p) => (3, self.recu(&p[0], &["condition"])),
            Arbre::Fait(O::Est, p) => (3, self.fait(&p[0], &p[1])),
            autre => (3, self.recu(autre, &["condition"])),
        };
        if le_sien < rang { format!("({})", dit) } else { dit }
    }

    /// « le contrat est un contrat d'apprentissage » : l'une des valeurs d'un choix, ou une condition.
    fn fait(&mut self, sujet: &Arbre, etat: &Arbre) -> String {
        match self.noms.designe(etat, &["condition"], &self.article) {
            Ok((nom, en_plus)) if en_plus.is_empty() => {
                let nom = nom.to_string();
                if !self.recoit.contains(&nom) {
                    self.recoit.push(nom.clone());
                }
                nom
            }
            _ => {
                let dit = format!("{} est {}", sujet, etat).replace(['[', ']'], "");
                self.manque(format!("« {} » : aucun type ne dit ce fait", dit));
                dit
            }
        }
    }

    /// LES PAS D'UNE REGLE, et ce qu'elle dit sans rien calculer.
    fn pas<'b>(&self, regle: &'b Arbre, sous: &[&'b Arbre], out: &mut Vec<Pas<'b>>) -> bool {
        match regle {
            Arbre::Fait(O::Si, p) => self.pas(&p[1], &[sous, &[&p[0]]].concat(), out),
            Arbre::Fait(O::Et, p) if regle.sorte() == Some(Sorte::Regle) => {
                let (a, b) = (self.pas(&p[0], sous, out), self.pas(&p[1], sous, out));
                a && b
            }
            Arbre::Fait(o @ (O::Egal | O::Ajuste), p) => {
                out.push(Pas { conditions: sous.to_vec(), vaut: Some(Vaut { nom: &p[0], valeur: &p[1], refaite: *o == O::Ajuste }) });
                true
            }
            Arbre::Fait(O::Affirme, p) if self.n_est_pas_du(&p[0]) => {
                out.push(Pas { conditions: sous.to_vec(), vaut: None });
                true
            }
            Arbre::Fait(O::DemiMonte, _) => true,
            _ => false,
        }
    }

    fn n_est_pas_du(&self, fait: &Arbre) -> bool {
        let Arbre::Fait(O::Non, p) = fait else { return false };
        let Arbre::Fait(O::Est, q) = &p[0] else { return false };
        q[1].coeur().is_some_and(|c| self.langue.mots.iter().any(|(_, m)| m.mot == c && m.est.as_deref() == Some(A_PAYER)))
    }
}

/// Ce qui arrete une lecture, en une ligne.
fn pourquoi(e: &Refus) -> String {
    let bout = |t: &str, du_debut: bool| {
        let mots: Vec<&str> = t.split_whitespace().collect();
        let n = mots.len().saturating_sub(5);
        if du_debut { mots[..mots.len() - n].join(" ") } else { mots[n..].join(" ") }
    };
    match e {
        Refus::MotsInconnus(m) => format!("mots inconnus : {}", m.join(", ")),
        Refus::Inacheve(m) => match &m[..] {
            [(a, _), (b, _), ..] => format!("il manque un lien entre « {} » et « {} »", bout(a, false), bout(b, true)),
            _ => "aucune règle n'y est dite".to_string(),
        },
        Refus::PlusieursSens(s) => format!("{} sens possibles", s.len()),
        Refus::Repris(r) => r.replace('\n', " "),
    }
}

/// « 1 200 », « 0,55 ».
fn nombre(n: &Decimal) -> String {
    let dit = n.normalize().to_string();
    let (entier, decimales) = match dit.split_once('.') {
        Some((e, d)) => (e.to_string(), format!(",{}", d)),
        None => (dit, String::new()),
    };
    let mut s = String::new();
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i) % 3 == 0 {
            s.push(' ');
        }
        s.push(c);
    }
    s + &decimales
}

impl Langue {
    /// L'ARTICLE, EN FRANCAIS TYPE.
    pub fn francais_type(&self, article: &Article) -> Result<Rendu, String> {
        let noms = Noms::lus(self)?;
        let phrases = self.lit_un_article(&article.alineas);
        let dits: Vec<String> = phrases.iter().filter_map(|p| p.lecture.as_ref().ok()).flat_map(|l| mots(&l.regle)).chain(article.alineas.iter().flat_map(|a| decoupe(a)).map(|m| m.mot)).collect();
        let tous: Vec<String> = self.mots.iter().filter(|(f, _)| f.iter().any(|f| f.iter().all(|x| dits.iter().any(|d| crate::mots::s_accorde(x, d))))).map(|(_, m)| m.mot.clone()).chain(dits.iter().cloned()).collect();
        let demi_monte = phrases.iter().filter_map(|p| p.lecture.as_ref().ok()).any(|l| l.regle.contient(O::DemiMonte));
        let mut ecrit = Ecrit { langue: self, noms: &noms, article: tous, demi_monte, recoit: Vec::new(), manque: Vec::new(), a_relire: article.notes.iter().map(|n| format!("note du fichier : {}", n)).collect() };
        let (mut pas, mut non_lues) = (Vec::new(), Vec::new());
        // Une phrase finie avant que cette version de l'article ne commence n'y a plus d'effet.
        let finie = |r: &Arbre| {
            let (a, m, j) = finit(r)?;
            let fin = Zone::lue(&format!("{}-{:0>2}-{:0>2}", a, m.to_string(), j.to_string()), JourIso).valeur()?;
            article.depuis.filter(|debut| fin < *debut).map(|_| fin)
        };
        let ceux_la = Arbre::Mot(format!("employeur nommé par {}", article.numero.as_ref().map_or("ce texte".to_string(), |n| format!("l'article {}", n))), None);
        let dites: Vec<Option<Arbre>> = phrases.iter().map(|p| p.lecture.as_ref().ok().map(|l| l.regle.sans_les_gens(&ceux_la, self))).collect();
        for (PhraseLue { ecrite, lecture, .. }, dite) in phrases.iter().zip(&dites) {
            match lecture {
                Ok(l) => {
                    let regle = dite.as_ref().unwrap_or(&l.regle);
                    if let Some(fin) = finie(&l.regle) {
                        ecrit.a_relire.push(format!("plus aucun effet après le {} : « {} »", fin.jj_mm_aaaa(), ecrite));
                        continue;
                    }
                    if !ecrit.pas(regle, &[], &mut pas) {
                        // Ce qu'on doit faire, ou peut faire, ne change aucun montant ; tout le reste compte.
                        if l.regle.contient(O::Doit) || l.regle.contient(O::Permis) {
                            ecrit.a_relire.push(format!("une obligation, sans calcul : « {} »", ecrite));
                        } else {
                            non_lues.push(format!("« {} » : lue, mais le français typé n'a pas encore sa ligne", ecrite));
                        }
                    }
                    ecrit.a_relire.extend(l.sans_effet.iter().map(|s| format!("lu sans effet : « {} »", s)));
                    ecrit.a_relire.extend(l.autres_sens.iter().map(|s| format!("autre sens possible : {}", s)));
                }
                Err(e) => non_lues.push(format!("« {} » : {}", ecrite, pourquoi(e))),
            }
        }
        let mut tete = ecrit.tete(article);
        let mut renvois: Vec<String> = Vec::new();
        for r in phrases.iter().flat_map(|p| &p.renvois) {
            if !renvois.contains(r) {
                renvois.push(r.clone());
            }
        }
        tete.extend(renvois.iter().map(|r| format!("RENVOIE {}", r)));
        // Ceux que le texte nomme un a un ont un seul nom, et leur liste est celle du texte.
        for (p, _) in phrases.iter().zip(&dites).filter(|(_, d)| d.as_ref().is_some_and(|d| d.cherche(&|a| *a == ceux_la))) {
            tete.push(format!("QUI {} : {}", ceux_la, p.nommes.clone().unwrap_or_else(|| format!("{} lesquels", A_COMPLETER))));
        }
        tete.extend(non_lues.iter().map(|p| format!("{} : {}", A_COMPLETER, p)));
        // Chaque chose calculee a son francais type ; « rien n'est du » vaut pour toutes.
        let mut rendues: Vec<(&Arbre, bool)> = Vec::new();
        for v in pas.iter().filter_map(|p| p.vaut) {
            if !rendues.contains(&(v.nom, v.refaite)) {
                rendues.push((v.nom, v.refaite));
            }
        }
        let mut regles: Vec<String> = rendues.iter().map(|x| ecrit.regle(&tete, Some(*x), &pas)).collect();
        if regles.is_empty() {
            regles.push(ecrit.regle(&tete, None, &pas));
        }
        Ok(Rendu { regles, a_relire: ecrit.a_relire })
    }
}

/// « jusqu'au 31/12/2018 » : l'annee, le mois, le jour.
type Date = (Decimal, Decimal, Decimal);

/// Le dernier jour que dit une piece, s'il y en a un.
fn jusqu_au(a: &Arbre) -> Option<Date> {
    match a {
        Arbre::Fait(O::Jusque, p) => match &p[0] {
            Arbre::Fait(O::Date, d) => match &d[..] {
                [Arbre::Nombre(j), Arbre::Nombre(m), Arbre::Nombre(a)] => Some((*a, *m, *j)),
                _ => None,
            },
            _ => None,
        },
        Arbre::Fait(O::Non | O::Ou, _) => None,
        Arbre::Fait(_, p) => p.iter().filter_map(jusqu_au).max(),
        _ => None,
    }
}

/// « l'annee du franchissement de ce seuil et les trois annees suivantes » : trois.
fn annees_apres(a: &Arbre) -> Option<Decimal> {
    match a {
        Arbre::Fait(O::Liste, p) => match &p[..] {
            [x, Arbre::Fait(O::Apres, q)] if q[0] == *x && x.contient(O::Ce) => match &q[1] {
                Arbre::Fait(O::Mesure, m) => match &m[..] {
                    [Arbre::Nombre(n), Arbre::Mot(u, _)] if annee(u) => Some(*n),
                    _ => None,
                },
                _ => None,
            },
            _ => p.iter().find_map(annees_apres),
        },
        Arbre::Fait(_, p) => p.iter().find_map(annees_apres),
        _ => None,
    }
}

/// LE DERNIER JOUR OU UNE PHRASE A UN EFFET, quand ses propres mots le disent : « du 1er janvier 2015 au 31 decembre 2018, le taux est… » ;
/// « qui, entre 2015 et 2018, depasse ce seuil garde… l'annee du depassement et les trois suivantes ». Un droit ne dans une periode, sans
/// terme dit, vaut toujours.
fn finit(regle: &Arbre) -> Option<Date> {
    let Arbre::Fait(o, p) = regle else { return None };
    match o {
        O::Et => p.iter().map(finit).collect::<Option<Vec<_>>>()?.into_iter().max(),
        O::Si => {
            let du_cadre = match &p[0] {
                Arbre::Fait(O::Et, c) => c.iter().filter(|x| matches!(x, Arbre::Fait(O::Jusque, _))).find_map(jusqu_au),
                seul @ Arbre::Fait(O::Jusque, _) => jusqu_au(seul),
                _ => None,
            };
            let de_l_effet = || Some((jusqu_au(&p[0])?.0 + annees_apres(&p[1])?, Decimal::from(12), Decimal::from(31)));
            du_cadre.or_else(de_l_effet).or_else(|| finit(&p[1]))
        }
        _ => None,
    }
}

impl Ecrit<'_> {
    /// « SELON », « LIEN », « VALABLE » : ce que le fichier dit de lui-meme.
    fn tete(&mut self, a: &Article) -> Vec<String> {
        let numero = a.numero.iter().map(|n| format!(", article {}", n)).collect::<String>();
        let jusque = a.fin.and_then(|f| f.veille().ok()).map(|j| j.jj_mm_aaaa());
        // Un texte qui raisonne par annee (« son montant annuel ») et vaut des annees entieres se date par l'annee de ce dont il parle.
        let par_an = self.article.iter().any(|m| annee(m));
        let regarde = self.noms.0.iter().filter(|n| n.sorte == "annee").find(|n| n.lu.as_ref().is_some_and(|(_, m)| m.iter().all(|x| annee(x) || self.article.contains(x)))).filter(|_| par_an);
        let Some(depuis) = a.depuis.map(|j| j.jj_mm_aaaa()) else {
            return vec![format!("SELON {}{}", a.texte, numero), format!("LIEN {}", a.lien), format!("VALABLE {} : le fichier ne dit pas depuis quand", A_COMPLETER)];
        };
        let jours = format!("à partir du {}{}", depuis, jusque.iter().map(|j| format!(" jusqu'au {}", j)).collect::<String>());
        let entieres = depuis.starts_with("01/01/") && jusque.iter().all(|j| j.starts_with("31/12/"));
        let valable = match regarde.filter(|_| entieres) {
            Some(n) => format!("VALABLE pour {} {}", n.francais, jours),
            None => format!("VALABLE {}", jours),
        };
        vec![format!("SELON {}{}", a.texte, numero), format!("LIEN {}", a.lien), valable]
    }

    fn regle(&mut self, tete: &[String], rendue: Option<(&Arbre, bool)>, tous: &[Pas<'_>]) -> String {
        self.recoit.clear();
        self.manque.clear();
        let mut vise = None;
        let rend = match rendue {
            Some((x, true)) => {
                vise = Some(format!("POUR CHAQUE {}", self.nom(x, &["famille"])));
                CHACUN.to_string()
            }
            Some((x, false)) => self.nom(x, &[&CHIFFRES[..], &["choix"]].concat()),
            None => format!("{} ce que l'article fait calculer", A_COMPLETER),
        };
        let (mut lignes, mut toujours) = (Vec::new(), None);
        for p in tous.iter().filter(|p| match p.vaut {
            Some(v) => Some((v.nom, v.refaite)) == rendue,
            None => vise.is_none(),
        }) {
            let conditions: Vec<String> = p.conditions.iter().map(|c| self.condition(c, if p.conditions.len() > 1 { 2 } else { 0 })).collect();
            let vaut = match p.vaut {
                Some(Vaut { nom, valeur, refaite: true }) => {
                    let avant = Arbre::Mot(LUI_MEME.to_string(), None);
                    format!("{} = {}", rend, self.valeur(&valeur.partout(&|a| (a == nom).then(|| avant.clone())), 0))
                }
                Some(Vaut { valeur, .. }) => format!("{} = {}", rend, self.valeur(valeur, 0)),
                None => RIEN_N_EST_DU.to_string(),
            };
            match &conditions[..] {
                [] => toujours = Some(vaut),
                _ => lignes.push(format!("SI {}\n  ALORS {}", conditions.join(" ET "), vaut)),
            }
        }
        let sinon = if lignes.is_empty() { "TOUJOURS" } else { "SINON" };
        lignes.push(match toujours {
            Some(v) => format!("{} {}", sinon, v),
            None if lignes.is_empty() => format!("TOUJOURS {} : aucun calcul n'a été lu", A_COMPLETER),
            None if vise.is_some() => format!("SINON {} = {}", CHACUN, LUI_MEME),
            None => format!("SINON {} : l'article ne parle pas des autres cas", A_COMPLETER),
        });
        let recoit: Vec<String> = self.recoit.iter().filter(|n| **n != rend).cloned().collect();
        let manque = self.manque.iter().map(|m| format!("{} : {}", A_COMPLETER, m));
        let il_faut = format!("{} IL FAUT {}", rend, if recoit.is_empty() { "rien d'autre".to_string() } else { recoit.join(" ; ") });
        tete.iter().cloned().chain(manque).chain(vise).chain([il_faut]).chain(lignes).collect::<Vec<_>>().join("\n") + "\n"
    }
}
