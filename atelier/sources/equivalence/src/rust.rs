//! LE CODE RUST : une fonction par formule ; une variable porte le nom de son type.

use crate::formule::{Arrondi, Comparaison, Condition, Formule, Pas, Resultat, Validite, Valeur};
use crate::mots::{variable_de, Mots, Sorte, UNITES};
use quote::ToTokens;
use syn::{BinOp, Expr, Lit, Pat, Stmt};

type Lu<T> = Result<T, String>;

impl Mots {
    /// Cette formule, en Rust.
    pub fn en_rust(&self, f: &Formule) -> Lu<String> {
        let v = &f.validite;
        let recoit: Vec<String> = std::iter::once(&v.jour).chain(&f.recoit).map(|t| format!("{}: {}", variable_de(t), t)).collect();
        let resultat = |r: &Resultat, pourquoi: &str| match r {
            Resultat::Vaut(v) => Ok(format!("Ok({}::dit({}))", f.rend, self.valeur_en_rust(v, 0)?)),
            Resultat::RienNEstDu => Ok::<_, String>(format!("Err(SansMontant::RienNEstDu({:?}))", pourquoi)),
        };
        let hors = |signe: &str, j: &String| format!("{}.jour() {} jour({:?})", variable_de(&v.jour), signe, j);
        let hors = [Some(hors("<", &v.depuis)), v.jusque.as_ref().map(|j| hors(">", j))].into_iter().flatten().collect::<Vec<_>>().join(" || ");
        let mut s = format!("/// {}\npub fn {}({}) -> Result<{}, SansMontant> {{\n", f.selon, variable_de(&f.rend), recoit.join(", "), f.rend);
        s += &format!("    if {} {{\n        return Err(SansMontant::HorsDeSaDate);\n    }}\n", hors);
        for p in &f.pas {
            s += &match p {
                Pas::Soit(n, v) => format!("    let {} = {}::dit({});\n", variable_de(n), n, self.valeur_en_rust(v, 0)?),
                Pas::Si(c, r) => format!("    if {} {{\n        return {};\n    }}\n", self.condition_en_rust(c, 0)?, resultat(r, &self.condition(c, 0)?)?),
            };
        }
        Ok(s + &format!("    {}\n}}\n", resultat(&f.sinon, "aucun cas ne l'ouvre")?))
    }

    /// `rang` : 0, toute valeur ; 1, a droite d'un signe ; 2, devant un point.
    fn valeur_en_rust(&self, v: &Valeur, rang: u8) -> Lu<String> {
        let (le_sien, dit) = match v {
            Valeur::Nom(n) => (2, if self.du_type(n)?.sorte == Sorte::Montant { format!("{}.montant()", variable_de(n)) } else { variable_de(n) }),
            Valeur::Nombre(n, u) => (2, format!("{}({:?})", u, n)),
            Valeur::Plus(a, b) => (0, format!("{} + {}", self.valeur_en_rust(a, 0)?, self.valeur_en_rust(b, 1)?)),
            Valeur::Moins(a, b) => (0, format!("{} - {}", self.valeur_en_rust(a, 0)?, self.valeur_en_rust(b, 1)?)),
            Valeur::Multiplie(a, b) => (1, format!("{} * {}", self.valeur_en_rust(a, 1)?, self.valeur_en_rust(b, 2)?)),
            Valeur::Part(t, a) => (2, format!("{}.fois_taux({})", self.valeur_en_rust(a, 2)?, self.valeur_en_rust(t, 0)?)),
            Valeur::Fraction(n, a) => (2, format!("fraction({:?}).de({})", n, self.valeur_en_rust(a, 0)?)),
            Valeur::PlusPetit(a, b) => (2, format!("{}.min({})", self.valeur_en_rust(a, 2)?, self.valeur_en_rust(b, 0)?)),
            Valeur::PlusGrand(a, b) => (2, format!("{}.max({})", self.valeur_en_rust(a, 2)?, self.valeur_en_rust(b, 0)?)),
            Valeur::Arrondi(r, a) => (2, format!("{}.{}()", self.valeur_en_rust(a, 2)?, r.ecrit().0)),
        };
        Ok(if le_sien < rang { format!("({})", dit) } else { dit })
    }

    /// `rang` : 0, toute condition ; 1, entre deux `||` ; 2, entre deux `&&`.
    fn condition_en_rust(&self, c: &Condition, rang: u8) -> Lu<String> {
        let liste = |l: &[Condition], signe: &str, rang| Ok::<_, String>(l.iter().map(|c| self.condition_en_rust(c, rang)).collect::<Lu<Vec<_>>>()?.join(signe));
        let (le_sien, dit) = match c {
            Condition::Est(n, v) => match &v[..] {
                [seule] => (2, format!("{} == {}", variable_de(n), seule)),
                _ => (3, format!("matches!({}, {})", variable_de(n), v.join(" | "))),
            },
            Condition::Vraie(n) => (3, format!("{}.vraie()", variable_de(n))),
            Condition::Compare(a, o, b) => (2, format!("{} {} {}", self.valeur_en_rust(a, 0)?, o.ecrite().0, self.valeur_en_rust(b, 0)?)),
            Condition::Et(l) => (1, liste(l, " && ", 2)?),
            Condition::Ou(l) => (0, liste(l, " || ", 1)?),
            Condition::Non(c) => (3, format!("!{}", self.condition_en_rust(c, 3)?)),
        };
        Ok(if le_sien < rang { format!("({})", dit) } else { dit })
    }

    /// La formule que cette fonction ecrit.
    pub fn du_rust(&self, texte: &str) -> Lu<Formule> {
        let f: syn::ItemFn = syn::parse_str(texte).map_err(|e| format!("ce n'est pas une fonction Rust : {}", e))?;
        let formule = self.formule_du_rust(&f)?;
        let ici = self.en_rust(&formule)?;
        let relue: syn::ItemFn = syn::parse_str(&ici).map_err(|e| format!("{} : {}", ici, e))?;
        if relue.to_token_stream().to_string() == f.to_token_stream().to_string() { Ok(formule) } else { Err(format!("cette formule s'écrit :\n{}", ici)) }
    }

    fn formule_du_rust(&self, f: &syn::ItemFn) -> Lu<Formule> {
        let rend = self.de_la_variable(&f.sig.ident.to_string())?.rust.clone();
        let recoit = f.sig.inputs.iter().map(|a| match a {
            syn::FnArg::Typed(t) => self.de_la_variable(&dit(&t.pat)).map(|m| m.rust.clone()),
            syn::FnArg::Receiver(_) => Err("une formule ne reçoit pas « self »".to_string()),
        });
        let mut recoit = recoit.collect::<Lu<Vec<_>>>()?;
        let selon = match &f.attrs[..] {
            [syn::Attribute { meta: syn::Meta::NameValue(syn::MetaNameValue { value: Expr::Lit(syn::ExprLit { lit: Lit::Str(s), .. }), .. }), .. }] => s.value().trim().to_string(),
            _ => return Err("une formule dit son texte sur une ligne, au-dessus d'elle".to_string()),
        };
        let Some((Stmt::Expr(dernier, None), avant)) = f.block.stmts.split_last() else { return Err("une formule finit par ce qu'elle rend".to_string()) };
        let Some((Stmt::Expr(Expr::If(date), _), avant)) = avant.split_first() else { return Err("une formule commence par sa date".to_string()) };
        let bornes = self.bornes(&date.cond)?;
        let mut bornes = bornes.into_iter();
        let validite = match (recoit.is_empty(), bornes.next(), bornes.next()) {
            (false, Some(depuis), jusque) => Validite { jour: recoit.remove(0), depuis, jusque },
            _ => return Err("une formule commence par sa date".to_string()),
        };
        let pas = avant.iter().map(|s| match s {
            Stmt::Local(l) => {
                let Pat::Ident(nom) = &l.pat else { return Err(pas_d_ici(&l.pat)) };
                let m = self.de_la_variable(&nom.ident.to_string())?;
                let Some(init) = &l.init else { return Err(pas_d_ici(&l.pat)) };
                Ok(Pas::Soit(m.rust.clone(), self.dans("dit", &init.expr)?))
            }
            Stmt::Expr(Expr::If(si), _) => {
                let ([Stmt::Expr(Expr::Return(r), _)], None) = (&si.then_branch.stmts[..], &si.else_branch) else { return Err(pas_d_ici(si)) };
                let Some(r) = &r.expr else { return Err(pas_d_ici(si)) };
                Ok(Pas::Si(self.condition_du_rust(&si.cond)?, self.resultat_du_rust(r)?))
            }
            autre => Err(pas_d_ici(autre)),
        });
        Ok(Formule { selon, validite, rend, recoit, pas: pas.collect::<Lu<Vec<_>>>()?, sinon: self.resultat_du_rust(dernier)? })
    }

    /// Les jours que la premiere condition compare.
    fn bornes(&self, e: &Expr) -> Lu<Vec<String>> {
        match e {
            Expr::Binary(b) if matches!(b.op, BinOp::Or(_)) => Ok([self.bornes(&b.left)?, self.bornes(&b.right)?].concat()),
            Expr::Binary(b) => match &*b.right {
                Expr::Call(c) if dit(&c.func) == "jour" => match c.args.first() {
                    Some(Expr::Lit(syn::ExprLit { lit: Lit::Str(j), .. })) => Ok(vec![j.value()]),
                    _ => Err(pas_d_ici(e)),
                },
                _ => Err(pas_d_ici(e)),
            },
            _ => Err(pas_d_ici(e)),
        }
    }

    fn resultat_du_rust(&self, e: &Expr) -> Lu<Resultat> {
        if let Expr::Call(c) = e {
            match (dit(&c.func).as_str(), c.args.first()) {
                ("Err", _) => return Ok(Resultat::RienNEstDu),
                ("Ok", Some(a)) => return Ok(Resultat::Vaut(self.dans("dit", a)?)),
                _ => {}
            }
        }
        Err(pas_d_ici(e))
    }

    /// `Type::dit(valeur)` : sa valeur.
    fn dans(&self, fonction: &str, e: &Expr) -> Lu<Valeur> {
        match e {
            Expr::Call(c) if dit(&c.func).ends_with(&format!("::{}", fonction)) && c.args.len() == 1 => self.valeur_du_rust(&c.args[0]),
            _ => Err(pas_d_ici(e)),
        }
    }

    fn valeur_du_rust(&self, e: &Expr) -> Lu<Valeur> {
        let deux = |a, b| Ok::<_, String>((Box::new(self.valeur_du_rust(a)?), Box::new(self.valeur_du_rust(b)?)));
        match e {
            Expr::Paren(p) => self.valeur_du_rust(&p.expr),
            Expr::Path(_) => Ok(Valeur::Nom(self.de_la_variable(&dit(e))?.rust.clone())),
            Expr::Binary(b) => {
                let (x, y) = deux(&b.left, &b.right)?;
                match b.op {
                    BinOp::Add(_) => Ok(Valeur::Plus(x, y)),
                    BinOp::Sub(_) => Ok(Valeur::Moins(x, y)),
                    BinOp::Mul(_) => Ok(Valeur::Multiplie(x, y)),
                    _ => Err(pas_d_ici(e)),
                }
            }
            Expr::MethodCall(m) if m.method == "de" => match (&*m.receiver, m.args.first()) {
                (Expr::Call(c), Some(a)) if dit(&c.func) == "fraction" => match c.args.first() {
                    Some(Expr::Lit(syn::ExprLit { lit: Lit::Str(n), .. })) => Ok(Valeur::Fraction(n.value(), self.valeur_du_rust(a)?.into())),
                    _ => Err(pas_d_ici(e)),
                },
                _ => Err(pas_d_ici(e)),
            },
            Expr::Call(c) => {
                let unite = UNITES.iter().find(|(r, ..)| *r == dit(&c.func)).ok_or_else(|| pas_d_ici(e))?.0;
                match c.args.first() {
                    Some(Expr::Lit(syn::ExprLit { lit: Lit::Str(n), .. })) => Ok(Valeur::Nombre(n.value(), unite)),
                    _ => Err(pas_d_ici(e)),
                }
            }
            Expr::MethodCall(m) => match (m.method.to_string().as_str(), m.args.first()) {
                ("montant", None) => self.valeur_du_rust(&m.receiver),
                ("fois_taux", Some(t)) => deux(t, &m.receiver).map(|(t, a)| Valeur::Part(t, a)),
                ("min", Some(b)) => deux(&m.receiver, b).map(|(a, b)| Valeur::PlusPetit(a, b)),
                ("max", Some(b)) => deux(&m.receiver, b).map(|(a, b)| Valeur::PlusGrand(a, b)),
                (nom, None) => match Arrondi::TOUS.into_iter().find(|(_, rust, _)| *rust == nom) {
                    Some((r, ..)) => Ok(Valeur::Arrondi(r, self.valeur_du_rust(&m.receiver)?.into())),
                    None => Err(pas_d_ici(e)),
                },
                _ => Err(pas_d_ici(e)),
            },
            _ => Err(pas_d_ici(e)),
        }
    }

    fn condition_du_rust(&self, e: &Expr) -> Lu<Condition> {
        let plusieurs = |signe: fn(&BinOp) -> bool| {
            let (mut faits, mut ici) = (Vec::new(), e);
            while let Expr::Binary(b) = ici {
                if !signe(&b.op) {
                    break;
                }
                faits.insert(0, &*b.right);
                ici = &b.left;
            }
            faits.insert(0, ici);
            faits.into_iter().map(|x| self.condition_du_rust(x)).collect::<Lu<Vec<_>>>()
        };
        match e {
            Expr::Paren(p) => self.condition_du_rust(&p.expr),
            Expr::Binary(b) if matches!(b.op, BinOp::And(_)) => Ok(Condition::Et(plusieurs(|o| matches!(o, BinOp::And(_)))?)),
            Expr::Binary(b) if matches!(b.op, BinOp::Or(_)) => Ok(Condition::Ou(plusieurs(|o| matches!(o, BinOp::Or(_)))?)),
            Expr::Binary(b) => {
                let signe = b.op.to_token_stream().to_string();
                if let Ok(m) = self.du_type(&dit(&b.right)) {
                    return Ok(Condition::Est(self.de_la_variable(&dit(&b.left))?.rust.clone(), vec![m.rust.clone()]));
                }
                let (c, ..) = Comparaison::TOUTES.into_iter().find(|(_, r, _)| *r == signe).ok_or_else(|| pas_d_ici(e))?;
                Ok(Condition::Compare(self.valeur_du_rust(&b.left)?, c, self.valeur_du_rust(&b.right)?))
            }
            Expr::Unary(u) if matches!(u.op, syn::UnOp::Not(_)) => Ok(Condition::Non(self.condition_du_rust(&u.expr)?.into())),
            Expr::MethodCall(m) if m.method == "vraie" => Ok(Condition::Vraie(self.de_la_variable(&dit(&m.receiver))?.rust.clone())),
            Expr::Macro(m) if m.mac.path.is_ident("matches") => {
                let dedans = m.mac.tokens.to_string().replace(' ', "");
                let (nom, valeurs) = dedans.split_once(',').ok_or_else(|| pas_d_ici(e))?;
                let valeurs = valeurs.split('|').map(|v| self.du_type(v).map(|m| m.rust.clone())).collect::<Lu<Vec<_>>>()?;
                Ok(Condition::Est(self.de_la_variable(nom)?.rust.clone(), valeurs))
            }
            _ => Err(pas_d_ici(e)),
        }
    }
}

fn dit(t: &impl ToTokens) -> String {
    t.to_token_stream().to_string().replace(' ', "")
}

fn pas_d_ici(t: &impl ToTokens) -> String {
    format!("« {} » ne s'écrit pas dans une formule", t.to_token_stream())
}
