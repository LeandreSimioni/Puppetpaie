//! LE CALCUL D'UNE REGLE : la paie donne les valeurs et les faits que la regle nomme ; un seul code les fait tourner toutes.

use crate::arbre::{Arbre, Operation, Sorte, Unite};
use crate::lecture::Lecture;
use crate::mots::duree;
use socle::date::{Duree, EnJours, EnMois, Jour};
use rust_decimal::{Decimal, MathematicalOps, RoundingStrategy};

/// Le jour ou la regle se pose, donne par la paie : l'annee, le mois, le jour (20260131).
pub const LE_JOUR: &str = "le jour";

/// Ce que la regle repond : une valeur, ou un fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reponse {
    Valeur(Decimal),
    Fait(bool),
}

/// Ce que la paie sait, par le nom que la regle lui donne.
pub trait Connu {
    fn valeur(&self, nom: &str) -> Option<Decimal>;
    fn fait(&self, nom: &str) -> Option<bool>;
}

/// Pourquoi une valeur ne sort pas.
enum Faute {
    /// La paie ne donne pas ce nom-la : « a defaut » prend alors la valeur suivante.
    Manque(String),
    /// Ce cas n'est pas celui de la paie : le suivant se regarde.
    AutreCas(String),
    /// Rien d'autre ne se regarde.
    Refus(String),
}

impl Faute {
    fn dite(self) -> String {
        match self {
            Faute::Manque(m) | Faute::AutreCas(m) | Faute::Refus(m) => m,
        }
    }
}

impl From<String> for Faute {
    fn from(m: String) -> Faute {
        Faute::Refus(m)
    }
}

/// Au-dela, aucun jour de cette sorte ne viendra.
const UN_AN: u16 = 366;

/// Une date est un nombre, l'annee, le mois, le jour (20260131) : deux dates se comparent.
fn en_nombre(j: &Jour) -> Result<Decimal, String> {
    j.aaaammjj().parse().map_err(|e: rust_decimal::Error| e.to_string())
}

fn en_jour(n: Decimal) -> Result<Jour, String> {
    let t = n.normalize().to_string();
    let (Some(an), Some(mois), Some(jour)) = (t.get(..4), t.get(4..6), t.get(6..)) else { return Err(format!("« {} » n'est pas une date", t)) };
    serde_json::from_value(format!("{}-{}-{}", an, mois, jour).into()).map_err(|e| e.to_string())
}

/// Ce jour-la du mois de cette date.
fn du_mois(date: Decimal, jour: Decimal) -> Decimal {
    date - date % Decimal::ONE_HUNDRED + jour
}

/// Une fraction : « divise par 21, multiplie par 21 » rend le nombre de depart ; et la duree qu'elle compte, quand c'en est une.
#[derive(Clone, Copy)]
struct Fraction(Decimal, Decimal, Option<(&'static str, u8)>);

impl Fraction {
    /// Deux durees se comptent dans la meme : « 2 ans » et « 18 mois ».
    fn ensemble(self, autre: Fraction) -> Result<(Fraction, Fraction), String> {
        match (self.2, autre.2) {
            (Some(a), Some(b)) if a == b => Ok((self, autre)),
            (Some((a, _)), Some((b, _))) if a != b => Err(format!("un {} ne se compte pas en {} sans un texte qui le dit", a, b)),
            (Some((a, m)), Some((_, n))) => Ok((Fraction(self.0 * Decimal::from(m), self.1, Some((a, 1))), Fraction(autre.0 * Decimal::from(n), autre.1, Some((a, 1))))),
            _ => Ok((self, autre)),
        }
    }
}

/// Sous ces conditions, ce nom vaut ceci : « X est egal a », « X est reduit de ».
struct Dite<'a> {
    sous: Vec<&'a Arbre>,
    nom: &'a Arbre,
    vaut: &'a Arbre,
}

fn dites<'a>(a: &'a Arbre, sous: &[&'a Arbre], out: &mut Vec<Dite<'a>>) {
    use Operation as O;
    let Arbre::Fait(o, p) = a else { return };
    match (o, &p[..]) {
        (O::Et, [x, y]) => {
            dites(x, sous, out);
            dites(y, sous, out);
        }
        (O::Si, [c, r]) => dites(r, &[sous, &[c]].concat(), out),
        (O::Egal | O::Ajuste | O::Tarif, [nom, vaut]) => out.push(Dite { sous: sous.to_vec(), nom, vaut }),
        _ => {}
    }
}

/// Les noms qu'on est en train de calculer, et la phrase ou l'on en est pour chacun.
type EnCours<'b> = &'b [(&'b Arbre, usize)];

struct Marche<'a> {
    connu: &'a dyn Connu,
    /// Ce que le texte donne a chaque nom, dans l'ordre des phrases.
    dites: Vec<Dite<'a>>,
    /// Le texte dit ou va une moitie ; sinon un arrondi pile au milieu se refuse.
    demi_monte: bool,
}

fn manque(a: &Arbre) -> String {
    format!("il manque « {} »", a)
}

impl Marche<'_> {
    /// La valeur d'un nom : ce que la derniere phrase qui s'applique en dit, sinon ce que la paie donne. L'ordre des phrases
    /// ne compte qu'entre celles du meme nom : « X est reduit de » part de ce que les precedentes ont dit de X.
    fn nom(&self, nom: &Arbre, en_cours: EnCours<'_>, en: Option<&'static str>) -> Result<Fraction, Faute> {
        let fin = match en_cours.iter().rev().find(|(n, _)| *n == nom) {
            Some((_, i)) => *i,
            None => self.dites.len(),
        };
        for (i, d) in self.dites[..fin].iter().enumerate().rev().filter(|(_, d)| d.nom == nom) {
            let dedans = [en_cours, &[(nom, i)]].concat();
            if d.sous.iter().try_fold(true, |oui, c| Ok::<_, String>(oui && self.vrai(c, &dedans)?))? {
                return self.valeur(d.vaut, &dedans);
            }
        }
        if let Some(u) = en {
            let demande = format!("{}, en {}", nom, u);
            return Ok(Fraction(self.connu.valeur(&demande).ok_or_else(|| Faute::Manque(format!("il manque « {} »", demande)))?, Decimal::ONE, duree(u)));
        }
        let compte = match (nom, nom.sorte()) {
            (Arbre::Fait(Operation::Nombre, _), _) => nom.compte().and_then(duree),
            (_, Some(Sorte::Valeur(u))) => duree(&u.to_string()),
            _ => None,
        };
        Ok(Fraction(self.connu.valeur(&nom.to_string()).ok_or_else(|| Faute::Manque(manque(nom)))?, Decimal::ONE, compte))
    }

    fn valeur(&self, a: &Arbre, en_cours: EnCours<'_>) -> Result<Fraction, Faute> {
        use Operation as O;
        let non = || format!("« {} » ne se calcule pas", a);
        let trop = || Faute::Refus(non());
        let (o, p) = match a {
            Arbre::Nombre(n) => return Ok(Fraction(*n, Decimal::ONE, None)),
            Arbre::Fait(o, p) if !matches!(o, O::Avec | O::De | O::Ce | O::Assiette | O::Nombre | O::Evolution | O::Liste | O::Moyenne | O::Total) => (*o, p),
            nom => return self.nom(nom, en_cours, None),
        };
        if let (O::Mesure, [n, unite]) = (o, &p[..]) {
            let Fraction(h, b, _) = self.valeur(n, en_cours)?;
            return Ok(Fraction(h, b, unite.coeur().and_then(duree)));
        }
        if let (O::Date, [j, m, an]) = (o, &p[..]) {
            let [Arbre::Nombre(j), Arbre::Nombre(m), Arbre::Nombre(an)] = [j, m, an] else { return Err(trop()) };
            return Ok(Fraction(*an * Decimal::new(10000, 0) + *m * Decimal::ONE_HUNDRED + *j, Decimal::ONE, None));
        }
        if matches!(o, O::Apres | O::Avant | O::Prochain | O::JourEtMois | O::FinDeMois) {
            return Ok(Fraction(en_nombre(&self.date(o, p, en_cours)?)?, Decimal::ONE, None));
        }
        let [x, y] = &p[..] else { return Err(trop()) };
        if o == O::Sinon {
            return match self.valeur(x, en_cours) {
                Err(Faute::Manque(_) | Faute::AutreCas(_)) => self.valeur(y, en_cours),
                sue => sue,
            };
        }
        if o == O::Selon {
            return if self.vrai(x, en_cours)? { self.valeur(y, en_cours) } else { Err(Faute::AutreCas(format!("aucun cas n'est celui de la paie : « {} »", a))) };
        }
        let (x, y) = self.deux(x, y, en_cours)?;
        let (x, y) = if matches!(o, O::Fois | O::Divise) { (x, y) } else { x.ensemble(y)? };
        // « 10 euros par jour » : le produit n'est plus une duree.
        let compte = |u: Option<(&'static str, u8)>| u.filter(|_| a.sorte().is_some_and(|s| matches!(s, Sorte::Valeur(u) if u.est_une_duree())));
        let (Fraction(a1, b1, m), Fraction(a2, b2, n)) = (x, y);
        let m = compte(m.or(n));
        let fois = |a: Decimal, b: Decimal| a.checked_mul(b).ok_or_else(trop);
        Ok(match o {
            O::Fois => Fraction(fois(a1, a2)?, fois(b1, b2)?, m),
            O::Divise if !a2.is_zero() => Fraction(fois(a1, b2)?, fois(b1, a2)?, if x.2 == y.2 { None } else { m }),
            O::Plus => Fraction(fois(a1, b2)? + fois(a2, b1)?, fois(b1, b2)?, m),
            O::Moins => Fraction(fois(a1, b2)? - fois(a2, b1)?, fois(b1, b2)?, m),
            O::PlusPetit | O::PlusGrand => {
                let premier = self.au_plus(x, y, &non)?;
                if premier == (o == O::PlusPetit) { x } else { y }
            }
            O::Puissance if !b1.is_zero() && !b2.is_zero() => Fraction((a1 / b1).checked_powd(a2 / b2).ok_or_else(trop)?, Decimal::ONE, None),
            O::Arrondi if !a2.is_zero() => {
                let pas = a2 / b2;
                let compte = a1 / fois(b1, pas)?;
                if !self.demi_monte && (compte * Decimal::TWO).fract().is_zero() && !compte.fract().is_zero() {
                    return Err(Faute::Refus(format!("« {} » tombe sur une moitié, et le texte ne dit pas où elle va", a)));
                }
                Fraction(compte.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero) * pas, Decimal::ONE, m)
            }
            O::ArrondiAuDessus if !a2.is_zero() => {
                let pas = a2 / b2;
                Fraction((a1 / fois(b1, pas)?).ceil() * pas, Decimal::ONE, m)
            }
            O::ArrondiEnDessous if !a2.is_zero() => {
                let pas = a2 / b2;
                Fraction((a1 / fois(b1, pas)?).floor() * pas, Decimal::ONE, m)
            }
            _ => return Err(trop()),
        })
    }

    /// Une date comptee d'une autre. Ce qu'est un jour ouvrable, la paie le dit, jour par jour.
    fn date(&self, o: Operation, p: &[Arbre], en_cours: EnCours<'_>) -> Result<Jour, Faute> {
        use Operation as O;
        let non = || Faute::Refus(format!("« {} » ne se compte pas", Arbre::Fait(o, p.to_vec())));
        let jour = |a: &Arbre| Ok::<_, Faute>(en_jour(self.nombre(a, en_cours)?)?);
        let pas = |j: Jour, arriere: bool| if arriere { j.veille() } else { j.lendemain() }.map_err(|e| Faute::Refus(e.to_string()));
        let suivant = |mut j: Jour, sorte: &Arbre, arriere: bool| {
            for _ in 0..UN_AN {
                j = pas(j, arriere)?;
                let fait = format!("{} est {}", j.jj_mm_aaaa(), sorte);
                if self.connu.fait(&fait).ok_or_else(|| Faute::Manque(format!("il manque « {} »", fait)))? {
                    return Ok(j);
                }
            }
            Err(non())
        };
        match (o, p) {
            (O::FinDeMois, [m]) => {
                let m = jour(m)?;
                Ok(en_jour(du_mois(en_nombre(&m)?, m.jours_du_mois().into()))?)
            }
            (O::JourEtMois, [j, m]) => Ok(en_jour(du_mois(en_nombre(&jour(m)?)?, self.nombre(j, en_cours)?))?),
            (O::Prochain, [sorte, d]) => suivant(jour(d)?, sorte, false),
            (O::Apres | O::Avant, [d, combien]) => {
                let (mut j, n, arriere) = (jour(d)?, self.nombre(combien, en_cours)?, o == O::Avant);
                match (combien, self.valeur(combien, en_cours)?.2) {
                    // « deux jours ouvrables apres » : ceux-la seuls se comptent.
                    (Arbre::Fait(O::Mesure, u), _) if u[1].sorte() == Some(Sorte::Valeur(Unite::lue("jour"))) && u[1].to_string() != "jour" => {
                        let mut reste = n;
                        while reste > Decimal::ZERO {
                            j = suivant(j, &u[1], arriere)?;
                            reste -= Decimal::ONE;
                        }
                        Ok(j)
                    }
                    (_, Some((unite, combien))) => {
                        let n = serde_json::Value::from(u32::try_from(n * Decimal::from(combien)).map_err(|_| non())?);
                        let compte = |faute: serde_json::Error| Faute::Refus(faute.to_string());
                        let va = |e: socle::echec::Echec| Faute::Refus(e.to_string());
                        if unite == "jour" {
                            let d: Duree<EnJours> = Duree::en_jours(n).map_err(compte)?;
                            if arriere { j.avant(d) } else { j.apres(d) }.map_err(va)
                        } else {
                            let d: Duree<EnMois> = Duree::en_mois_opt(n).map_err(compte)?.ok_or_else(non)?;
                            if arriere { j.avant(d) } else { j.apres(d) }.map_err(va)
                        }
                    }
                    _ => Err(non()),
                }
            }
            _ => Err(non()),
        }
    }

    /// Deux valeurs face a face : « l'anciennete est d'au moins deux mois » demande l'anciennete en mois.
    fn deux(&self, x: &Arbre, y: &Arbre, en_cours: EnCours<'_>) -> Result<(Fraction, Fraction), Faute> {
        let toute = |a: &Arbre| a.sorte().is_some_and(|s| matches!(s, Sorte::Valeur(u) if u.est_toute_duree()));
        match (toute(x), toute(y)) {
            (true, false) => {
                let y = self.valeur(y, en_cours)?;
                Ok((self.en(x, y.2, en_cours)?, y))
            }
            (false, true) => {
                let x = self.valeur(x, en_cours)?;
                Ok((x, self.en(y, x.2, en_cours)?))
            }
            _ => Ok((self.valeur(x, en_cours)?, self.valeur(y, en_cours)?)),
        }
    }

    /// Cette duree, comptee comme celle qui lui fait face.
    fn en(&self, a: &Arbre, compte: Option<(&'static str, u8)>, en_cours: EnCours<'_>) -> Result<Fraction, Faute> {
        let Some((u, _)) = compte else { return self.valeur(a, en_cours) };
        match a {
            Arbre::Fait(Operation::Fois, p) => match &p[..] {
                [n @ Arbre::Nombre(_), d] | [d, n @ Arbre::Nombre(_)] => {
                    let (Fraction(h, b, c), Fraction(k, l, _)) = (self.en(d, compte, en_cours)?, self.valeur(n, en_cours)?);
                    let fois = |a: Decimal, b: Decimal| a.checked_mul(b).ok_or_else(|| Faute::Refus(format!("« {} » ne se calcule pas", a)));
                    Ok(Fraction(fois(h, k)?, fois(b, l)?, c))
                }
                _ => self.valeur(a, en_cours),
            },
            Arbre::Fait(Operation::Avec | Operation::De | Operation::Ce, _) | Arbre::Mot(..) => self.nom(a, en_cours, Some(u)),
            _ => self.valeur(a, en_cours),
        }
    }

    fn nombre(&self, a: &Arbre, en_cours: EnCours<'_>) -> Result<Decimal, Faute> {
        let Fraction(h, b, _) = self.valeur(a, en_cours)?;
        Ok(h / b)
    }

    /// `a` est au plus `b`.
    fn au_plus(&self, a: Fraction, b: Fraction, trop: &dyn Fn() -> String) -> Result<bool, String> {
        let (g, d) = (a.0.checked_mul(b.1).ok_or_else(trop)?, b.0.checked_mul(a.1).ok_or_else(trop)?);
        Ok(if (a.1 * b.1).is_sign_negative() { g >= d } else { g <= d })
    }

    fn vrai(&self, a: &Arbre, en_cours: EnCours<'_>) -> Result<bool, String> {
        use Operation as O;
        let trop = || format!("« {} » ne se juge pas", a);
        let Arbre::Fait(o, p) = a else { return Err(trop()) };
        match (o, &p[..]) {
            (O::Et, [x, y]) => Ok(self.vrai(x, en_cours)? && self.vrai(y, en_cours)?),
            (O::Ou, [x, y]) => Ok(self.vrai(x, en_cours)? || self.vrai(y, en_cours)?),
            (O::Non, [x]) => Ok(!self.vrai(x, en_cours)?),
            (O::Est | O::Pour, _) => self.connu.fait(&a.to_string()).ok_or_else(|| manque(a)),
            (O::Depuis | O::Jusque, [d]) => {
                let (le, d) = (Fraction(self.connu.valeur(LE_JOUR).ok_or_else(|| format!("il manque « {} »", LE_JOUR))?, Decimal::ONE, None), self.valeur(d, en_cours).map_err(Faute::dite)?);
                if *o == O::Depuis { self.au_plus(d, le, &trop) } else { self.au_plus(le, d, &trop) }
            }
            (_, [x, y]) => {
                let (x, y) = self.deux(x, y, en_cours).map_err(Faute::dite)?;
                let (x, y) = x.ensemble(y)?;
                let (xy, yx) = (self.au_plus(x, y, &trop)?, self.au_plus(y, x, &trop)?);
                match o {
                    O::AuPlus => Ok(xy),
                    O::AuMoins => Ok(yx),
                    O::Depasse => Ok(!xy),
                    O::Inferieur => Ok(!yx),
                    O::Vaut => Ok(xy && yx),
                    _ => Err(trop()),
                }
            }
            _ => Err(trop()),
        }
    }

    /// Les faits que la regle etablit : « la contribution est due ».
    fn faits(&self, a: &Arbre, out: &mut Vec<(String, Reponse)>) -> Result<(), String> {
        use Operation as O;
        let Arbre::Fait(o, p) = a else { return Ok(()) };
        match (o, &p[..]) {
            (O::Et, [x, y]) => self.faits(x, out).and_then(|()| self.faits(y, out)),
            (O::Si, [c, r]) => if matches!(r, Arbre::Fait(O::Egal | O::Ajuste | O::Tarif, _)) || self.vrai(c, &[])? { self.faits(r, out) } else { Ok(()) },
            // « est transmise au plus tard le 15 » : le fait, et son jour.
            (O::AuPlusTard | O::AuPlusTot, [r, d]) => {
                self.faits(r, out)?;
                let quand = if *o == O::AuPlusTard { "au plus tard" } else { "au plus tôt" };
                let Some(dit) = r.affirme() else { return Ok(()) };
                let jour = self.nombre(d, &[]).map_err(Faute::dite)?;
                Ok(out.push((format!("{} {}", dit, quand), Reponse::Valeur(jour))))
            }
            (O::Affirme, [Arbre::Fait(O::Non, p)]) => Ok(out.push((p[0].to_string(), Reponse::Fait(false)))),
            (O::Intitule, _) => Ok(()),
            (O::Affirme, [f]) => Ok(out.push((f.to_string(), Reponse::Fait(true)))),
            _ => Ok(()),
        }
    }
}

/// Ce que les regles d'un texte donnent avec ce que la paie sait ; rien, quand aucune ne s'applique.
pub fn calcule(lues: &[Lecture], connu: &dyn Connu) -> Result<Vec<(String, Reponse)>, String> {
    let mut toutes = Vec::new();
    lues.iter().for_each(|l| dites(&l.regle, &[], &mut toutes));
    let demi_monte = lues.iter().any(|l| l.regle.contient(Operation::DemiMonte));
    let marche = Marche { connu, dites: toutes, demi_monte };
    let (mut noms, mut out) = (Vec::<&Arbre>::new(), Vec::new());
    for d in &marche.dites {
        if !noms.contains(&d.nom) && d.sous.iter().try_fold(true, |oui, c| Ok::<_, String>(oui && marche.vrai(c, &[])?))? {
            noms.push(d.nom);
            let Fraction(h, b, _) = marche.valeur(d.nom, &[]).map_err(Faute::dite)?;
            out.push((d.nom.to_string(), Reponse::Valeur(h / b)));
        }
    }
    lues.iter().try_for_each(|l| marche.faits(&l.regle, &mut out))?;
    Ok(out)
}
