//! LE FRANCAIS TYPE : il s'ecrit comme le compilateur montre une regle (`compilateur::arbre`), et chaque nom y est celui d'un type.

use crate::formule::{Arrondi, Comparaison, Condition, Formule, Pas, Resultat, Validite, Valeur};
use crate::mots::{Mots, Sorte, UNITES};

/// « 2014-01-01 » : « 01/01/2014 ».
fn jour_ecrit(jour: &str) -> Result<String, String> {
    match jour.split('-').collect::<Vec<_>>()[..] {
        [a, m, j] => Ok(format!("{}/{}/{}", j, m, a)),
        _ => Err(format!("« {} » n'est pas un jour", jour)),
    }
}

/// « 1000.50 » : « 1 000,50 ».
fn nombre_ecrit(n: &str) -> String {
    let (entier, decimales) = n.split_once('.').map_or((n, None), |(a, b)| (a, Some(b)));
    let mut s = String::new();
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i) % 3 == 0 {
            s.push(' ');
        }
        s.push(c);
    }
    decimales.map_or(s.clone(), |d| format!("{},{}", s, d))
}

fn unite_ecrite(n: &str, unite: &str) -> Result<String, String> {
    let (_, un, plusieurs) = UNITES.iter().find(|(r, ..)| *r == unite).ok_or_else(|| format!("« {} » n'est pas une unité", unite))?;
    let seul = n.split('.').next().is_some_and(|e| e == "0" || e == "1");
    Ok(format!("{}{}", nombre_ecrit(n), if seul { un } else { plusieurs }))
}

impl Mots {
    /// Cette formule, en francais type.
    pub fn en_francais(&self, f: &Formule) -> Result<String, String> {
        let nom = |t: &String| self.du_type(t).map(|m| m.francais.as_str());
        let recoit = f.recoit.iter().map(nom).collect::<Result<Vec<_>, _>>()?;
        let v = &f.validite;
        let jusque = v.jusque.as_ref().map(|j| jour_ecrit(j).map(|j| format!(" jusqu'au {}", j))).transpose()?;
        let mut lignes = vec![format!("SELON {}", f.selon), format!("VALABLE pour {} à partir du {}{}", nom(&v.jour)?, jour_ecrit(&v.depuis)?, jusque.into_iter().collect::<String>()), format!("{} IL FAUT {}", nom(&f.rend)?, recoit.join(" ; "))];
        let resultat = |r: &Resultat| match r {
            Resultat::Vaut(v) => Ok(format!("{} = {}", nom(&f.rend)?, self.valeur(v, 0)?)),
            Resultat::RienNEstDu => Ok::<_, String>("rien n'est dû".to_string()),
        };
        for p in &f.pas {
            lignes.push(match p {
                Pas::Soit(n, v) => format!("SOIT {} = {}", nom(n)?, self.valeur(v, 0)?),
                Pas::Si(c, r) => format!("SI {}\n  ALORS {}", self.condition(c, 0)?, resultat(r)?),
            });
        }
        let sinon = if f.pas.iter().any(|p| matches!(p, Pas::Si(..))) { "SINON" } else { "TOUJOURS" };
        lignes.push(format!("{} {}", sinon, resultat(&f.sinon)?));
        Ok(lignes.join("\n") + "\n")
    }

    /// `rang` : 0, toute valeur ; 1, a droite d'un « − » ; 2, dans un produit. Ce qui est plus large prend des parentheses.
    fn valeur(&self, v: &Valeur, rang: u8) -> Result<String, String> {
        let (le_sien, dit) = match v {
            Valeur::Nom(n) => (2, self.du_type(n)?.francais.clone()),
            Valeur::Nombre(n, u) => (2, unite_ecrite(n, u)?),
            Valeur::Plus(a, b) => (0, format!("{} + {}", self.valeur(a, 0)?, self.valeur(b, 1)?)),
            Valeur::Moins(a, b) => (0, format!("{} − {}", self.valeur(a, 0)?, self.valeur(b, 1)?)),
            Valeur::Multiplie(a, b) => (1, format!("{} × {}", self.valeur(a, 1)?, self.valeur(b, 2)?)),
            Valeur::Part(t, a) => (1, format!("{} × {}", self.valeur(t, 2)?, self.valeur(a, 2)?)),
            Valeur::Fraction(n, a) => (1, format!("{} × {}", n, self.valeur(a, 2)?)),
            Valeur::PlusPetit(a, b) => (2, format!("le plus petit de ({} ; {})", self.valeur(a, 0)?, self.valeur(b, 0)?)),
            Valeur::PlusGrand(a, b) => (2, format!("le plus grand de ({} ; {})", self.valeur(a, 0)?, self.valeur(b, 0)?)),
            Valeur::Arrondi(r, a) => (2, format!("arrondi de ({}) {}", self.valeur(a, 0)?, r.ecrit().1)),
        };
        Ok(if le_sien < rang { format!("({})", dit) } else { dit })
    }

    /// `rang` : 0, toute condition ; 1, entre deux OU ; 2, entre deux ET.
    pub(crate) fn condition(&self, c: &Condition, rang: u8) -> Result<String, String> {
        let liste = |l: &[Condition], mot: &str, rang| Ok::<_, String>(l.iter().map(|c| self.condition(c, rang)).collect::<Result<Vec<_>, _>>()?.join(mot));
        let (le_sien, dit) = match c {
            Condition::Est(n, valeurs) => {
                let dites = valeurs.iter().map(|v| self.du_type(v).map(|m| m.francais.as_str())).collect::<Result<Vec<_>, _>>()?;
                (2, format!("{} est {}", self.du_type(n)?.francais, dites.join(" ou ")))
            }
            Condition::Vraie(n) => (3, self.du_type(n)?.francais.clone()),
            Condition::Compare(a, o, b) => (2, format!("{} {} {}", self.valeur(a, 0)?, o.ecrite().1, self.valeur(b, 0)?)),
            Condition::Et(l) => (1, liste(l, " ET ", 2)?),
            Condition::Ou(l) => (0, liste(l, " OU ", 1)?),
            Condition::Non(c) => (3, format!("PAS {}", self.condition(c, 3)?)),
        };
        Ok(if le_sien < rang { format!("({})", dit) } else { dit })
    }

    /// La formule que ce francais type ecrit.
    pub fn du_francais(&self, texte: &str) -> Result<Formule, String> {
        let range = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        let texte = range(texte);
        let mut l = Lecteur { mots: self, reste: &texte };
        let f = l.formule().map_err(|e| format!("{}, à « {} »", e, l.reste.chars().take(60).collect::<String>()))?;
        let ici = self.en_francais(&f)?;
        if range(&ici) == texte { Ok(f) } else { Err(format!("cette formule s'écrit :\n{}", ici)) }
    }
}

struct Lecteur<'a> {
    mots: &'a Mots,
    reste: &'a str,
}

type Lu<T> = Result<T, String>;

impl<'a> Lecteur<'a> {
    fn a(&mut self, dit: &str) -> bool {
        let suite = self.reste.strip_prefix(dit);
        // Un mot entier : « contrat » ne se lit pas dans « contrats ».
        let entier = suite.is_some_and(|s| !dit.ends_with(char::is_alphanumeric) || !s.starts_with(char::is_alphanumeric));
        if let (Some(s), true) = (suite, entier) {
            self.reste = s;
        }
        entier
    }

    fn il_faut(&mut self, dit: &str) -> Lu<()> {
        if self.a(dit) { Ok(()) } else { Err(format!("il manque « {} »", dit.trim())) }
    }

    /// Le nom le plus long qui se dit ici.
    fn nom(&mut self, sorte: impl Fn(Sorte) -> bool) -> Lu<String> {
        let mut noms: Vec<(&str, &str)> = self.mots.tous().iter().filter(|m| sorte(m.sorte)).map(|m| (m.francais.as_str(), m.rust.as_str())).collect();
        noms.sort_by_key(|(d, _)| std::cmp::Reverse(d.len()));
        noms.into_iter().find(|(d, _)| self.a(d)).map(|(_, r)| r.to_string()).ok_or_else(|| "ce nom n'a pas de type".to_string())
    }

    fn jour(&mut self) -> Lu<String> {
        let (dit, suite) = self.reste.split_at_checked(10).ok_or("il manque un jour")?;
        let jour = match dit.split('/').collect::<Vec<_>>()[..] {
            [j, m, a] if dit.chars().all(|c| c == '/' || c.is_ascii_digit()) => format!("{}-{}-{}", a, m, j),
            _ => return Err("un jour s'écrit 01/01/2014".to_string()),
        };
        self.reste = suite;
        Ok(jour)
    }

    fn formule(&mut self) -> Lu<Formule> {
        self.il_faut("SELON ")?;
        let (selon, suite) = self.reste.split_once(" VALABLE pour ").ok_or("il manque « VALABLE pour »")?;
        self.reste = suite;
        let jour = self.nom(|s| s == Sorte::Jour)?;
        self.il_faut(" à partir du ")?;
        let depuis = self.jour()?;
        let jusque = if self.a(" jusqu'au ") { Some(self.jour()?) } else { None };
        self.il_faut(" ")?;
        let validite = Validite { jour, depuis, jusque };
        let rend = self.nom(chiffree)?;
        self.il_faut(" IL FAUT ")?;
        let mut recoit = vec![self.nom(|s| !matches!(s, Sorte::Valeur | Sorte::Jour))?];
        while self.a(" ; ") {
            recoit.push(self.nom(|s| !matches!(s, Sorte::Valeur | Sorte::Jour))?);
        }
        let mut pas = Vec::new();
        loop {
            if self.a(" SOIT ") {
                let n = self.nom(chiffree)?;
                self.il_faut(" = ")?;
                pas.push(Pas::Soit(n, self.valeur()?));
            } else if self.a(" SI ") {
                let c = self.condition()?;
                self.il_faut(" ALORS ")?;
                pas.push(Pas::Si(c, self.resultat(&rend)?));
            } else {
                break;
            }
        }
        if !self.a(" TOUJOURS ") {
            self.il_faut(" SINON ")?;
        }
        let sinon = self.resultat(&rend)?;
        if self.reste.is_empty() { Ok(Formule { selon: selon.to_string(), validite, rend, recoit, pas, sinon }) } else { Err("ce morceau est de trop".to_string()) }
    }

    fn resultat(&mut self, rend: &str) -> Lu<Resultat> {
        if self.a("rien n'est dû") {
            return Ok(Resultat::RienNEstDu);
        }
        self.il_faut(&self.mots.du_type(rend)?.francais)?;
        self.il_faut(" = ")?;
        Ok(Resultat::Vaut(self.valeur()?))
    }

    fn valeur(&mut self) -> Lu<Valeur> {
        let mut v = self.produit()?;
        loop {
            if self.a(" + ") {
                v = Valeur::Plus(v.into(), self.produit()?.into());
            } else if self.a(" − ") {
                v = Valeur::Moins(v.into(), self.produit()?.into());
            } else {
                return Ok(v);
            }
        }
    }

    fn produit(&mut self) -> Lu<Valeur> {
        let mut v = self.seule()?;
        while self.a(" × ") {
            let b = self.seule()?.into();
            v = if matches!(v, Valeur::Nombre(_, "pour_cent")) { Valeur::Part(v.into(), b) } else { Valeur::Multiplie(v.into(), b) };
        }
        Ok(v)
    }

    fn seule(&mut self) -> Lu<Valeur> {
        for (dit, fait) in [("le plus petit de (", Valeur::PlusPetit as fn(_, _) -> _), ("le plus grand de (", Valeur::PlusGrand)] {
            if self.a(dit) {
                let a = self.valeur()?;
                self.il_faut(" ; ")?;
                let b = self.valeur()?;
                self.il_faut(")")?;
                return Ok(fait(a.into(), b.into()));
            }
        }
        if self.a("arrondi de (") {
            let v = self.valeur()?;
            self.il_faut(") ")?;
            let Some((r, ..)) = Arrondi::TOUS.into_iter().find(|(_, _, dit)| self.a(dit)) else { return Err(format!("quel arrondi ? « {} »", self.reste)) };
            return Ok(Valeur::Arrondi(r, v.into()));
        }
        if self.a("(") {
            let v = self.valeur()?;
            self.il_faut(")")?;
            return Ok(v);
        }
        let fraction = self.reste.split_once(" × ").and_then(|(f, suite)| f.split_once('/').map(|(a, b)| (f, a, b, suite)));
        if let Some((f, _, _, suite)) = fraction.filter(|(_, a, b, _)| [a, b].iter().all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))) {
            self.reste = suite;
            return Ok(Valeur::Fraction(f.to_string(), self.seule()?.into()));
        }
        self.nom(chiffree).map(Valeur::Nom).or_else(|_| self.nombre())
    }

    fn nombre(&mut self) -> Lu<Valeur> {
        let fin = self.reste.find(|c: char| !(c.is_ascii_digit() || c == ',' || c == ' ')).ok_or("ce nom n'a pas de type")?;
        let (chiffres, _) = self.reste.split_at(fin);
        let chiffres = chiffres.trim_end();
        if chiffres.is_empty() {
            return Err("ce nom n'a pas de type".to_string());
        }
        self.reste = &self.reste[chiffres.len()..];
        let (rust, ..) = *UNITES.iter().find(|(_, un, plusieurs)| self.a(plusieurs) || self.a(un)).ok_or("ce nombre n'a pas d'unité")?;
        Ok(Valeur::Nombre(chiffres.replace(' ', "").replace(',', "."), rust))
    }

    fn condition(&mut self) -> Lu<Condition> {
        let un = |l: &mut Self| {
            let mut l_et = vec![l.fait()?];
            while l.a(" ET ") {
                l_et.push(l.fait()?);
            }
            Ok::<_, String>(if l_et.len() == 1 { l_et.remove(0) } else { Condition::Et(l_et) })
        };
        let mut ou = vec![un(self)?];
        while self.a(" OU ") {
            ou.push(un(self)?);
        }
        Ok(if ou.len() == 1 { ou.remove(0) } else { Condition::Ou(ou) })
    }

    fn fait(&mut self) -> Lu<Condition> {
        if self.a("PAS ") {
            return Ok(Condition::Non(self.fait()?.into()));
        }
        let avant = self.reste;
        // Une parenthese ouvre une condition, ou la valeur qu'on compare.
        if self.a("(") {
            if let (Ok(c), true) = (self.condition(), self.a(")")) {
                return Ok(c);
            }
            self.reste = avant;
        }
        if let Ok(n) = self.nom(|s| s == Sorte::Condition) {
            return Ok(Condition::Vraie(n));
        }
        if let Ok(n) = self.nom(|s| s == Sorte::Choix) {
            self.il_faut(" est ")?;
            let a_lui = |l: &mut Self| match l.nom(|s| s == Sorte::Valeur) {
                Ok(v) if v.starts_with(&format!("{}::", n)) => Ok(v),
                _ => Err(format!("ce n'est pas une valeur de {}", n)),
            };
            let mut valeurs = vec![a_lui(self)?];
            while self.a(" ou ") {
                valeurs.push(a_lui(self)?);
            }
            return Ok(Condition::Est(n, valeurs));
        }
        let a = self.valeur()?;
        for (c, _, signe) in Comparaison::TOUTES {
            if self.a(&format!(" {} ", signe)) {
                return Ok(Condition::Compare(a, c, self.valeur()?));
            }
        }
        Err("il manque ce qu'on compare".to_string())
    }
}

fn chiffree(s: Sorte) -> bool {
    matches!(s, Sorte::Montant | Sorte::Quantite)
}
