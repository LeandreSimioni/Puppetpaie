//! LE CODE RUST : une fonction par formule ; une variable porte le nom de son type.

use crate::formule::{Arrondi, Comparaison, Condition, Formule, Pas, Resultat, Validite, Valeur};
use crate::mots::{variable_de, Mots, Sorte, UNITES};
use quote::ToTokens;
use syn::{BinOp, Expr, Lit, Pat, Stmt};

type Lu<T> = Result<T, String>;

/// Ce que toute regle voit : les types, et la decision de l'editeur sur la date d'une regle.
const CE_QU_ELLE_PREND: &str = "use super::*;\n";

/// Le jour qu'on lui donne, quand son texte ne dit pas lequel il regarde.
pub(crate) const CE_JOUR: (&str, &str) = ("ce_jour", "Jour");

/// « chacun = … de lui-meme » : ce qui entre ressort sous son propre type.
pub(crate) const CHACUN: &str = "Chacun";
pub(crate) const LUI_MEME: &str = "LuiMeme";

/// Ce qu'une regle de « chacun » rend : une somme qui peut entrer dans le calcul suivant, ou une somme reglee.
const AVANT_LE_SUIVANT: &str = "AvantLeCalculSuivant";
const REGLEE: &str = "Reglee";
/// Un montant que le texte ecrit en chiffres.
const ECRITE: &str = "Ecrite";

fn du_au(depuis: &str, jusque: &Option<String>) -> String {
    format!(".a_partir_du({:?}){}", depuis, jusque.iter().map(|j| format!(".jusqu_au({:?})", j)).collect::<String>())
}

impl Mots {
    /// Cette regle, en Rust : chaque version passe a la suivante ; celle qui demande autre chose que la precedente s'appelle a part.
    pub fn en_rust(&self, regle: &[Formule]) -> Lu<String> {
        let Some(premiere) = regle.first() else { return Err("une règle a au moins une version".to_string()) };
        let datee = |f: &Formule| !matches!(f.validite, Validite::Signee(_));
        if regle.iter().any(|f| f.rend != premiere.rend || (regle.len() > 1 && !datee(f))) {
            return Err("les versions d'une règle rendent la même chose, et chacune dit quand elle vaut".to_string());
        }
        let versions = regle.iter().enumerate().map(|(i, _)| self.une_en_rust(regle, i)).collect::<Lu<Vec<_>>>()?;
        if regle[1..].iter().any(|f| !f.est.is_empty()) {
            return Err("ce qu'une somme est pour un texte se dit une fois, dans sa première version".to_string());
        }
        let est: String = premiere.est.iter().map(|(somme, famille, ou)| format!("/// {}\nimpl EstUn<{}> for {} {{}}\n\n", ou, famille, somme)).collect();
        Ok(format!("{}\n{}{}", CE_QU_ELLE_PREND, est, versions.join("\n")))
    }

    fn une_en_rust(&self, regle: &[Formule], rang: usize) -> Lu<String> {
        let f = &regle[rang];
        // Le jour ou l'annee que son texte regarde ; une decision signee n'en regarde pas.
        let (regarde, valable) = match &f.validite {
            Validite::Jours { jour: Some(j), depuis, jusque } => (Some((variable_de(j), j.as_str())), du_au(depuis, jusque)),
            Validite::Jours { jour: None, depuis, jusque } => (Some((CE_JOUR.0.to_string(), CE_JOUR.1)), du_au(depuis, jusque)),
            Validite::Annee(de, annee) => (Some((variable_de(de), de.as_str())), format!(".pour_l_annee({:?})", annee)),
            Validite::Signee(jour) => (None, format!(".signe_le({:?})", jour)),
        };
        let mut renvois: String = f.renvois.iter().map(|ou| format!(".renvoie({:?})", ou)).collect();
        for (fait, vise) in &f.qui {
            renvois += &format!(".qui({:?}, {:?})", self.du_type(fait)?.francais, vise);
        }
        let recoit: Vec<String> = regarde.iter().map(|(v, t)| format!("{}: {}", v, t)).chain(f.recoit.iter().map(|t| format!("{}: {}", variable_de(t), if t == LUI_MEME { format!("Calcule<{}>", CHACUN) } else { t.clone() }))).collect();
        let resultat = |r: &Resultat, pourquoi: &str| match r {
            Resultat::Vaut(v) => Ok(format!("selon.vaut({})", self.valeur_en_rust(v, 0)?)),
            Resultat::RienNEstDu => Ok::<_, String>(format!("selon.rien_n_est_du({:?})", pourquoi)),
            Resultat::Aucun => Ok(format!("selon.il_n_y_en_a_pas({:?})", pourquoi)),
            Resultat::Choisi(c) => Ok(format!("selon.choisit({})", c)),
        };
        // Ce que son texte vise, et ce qu'on pourra faire de la somme qu'elle rend.
        let (generiques, rendue) = if f.rend == CHACUN {
            let mut rangs = Vec::new();
            let bornes: Vec<String> = f.vise.iter().map(|noms| match &noms[..] {
                [seul] => format!("EstUn<{}>", seul),
                _ => {
                    rangs.push(format!("Rang{}", rangs.len() + 1));
                    format!("LUnDe<({}), Rang{}>", noms.join(", "), rangs.len())
                }
            }).collect();
            if bornes.is_empty() {
                return Err("« chacun » : il manque « POUR CHAQUE »".to_string());
            }
            rangs.push(format!("{}: {}", CHACUN, bornes.join(" + ")));
            let etat = if f.avant_le_suivant { AVANT_LE_SUIVANT } else { REGLEE };
            (format!("<{}>", rangs.join(", ")), format!("{}, {}", CHACUN, etat))
        } else if f.vise.is_empty() && !f.avant_le_suivant {
            (String::new(), if f.ecrite() { format!("{}, {}", f.rend, ECRITE) } else { f.rend.clone() })
        } else {
            return Err("« POUR CHAQUE » et « AVANT LE CALCUL SUIVANT » vont avec « chacun »".to_string());
        };
        let nom = |rang: usize| nom_de_la_version(&f.rend, rang);
        let suivante = regle.get(rang + 1);
        let suit = suivante.is_some();
        let appelee = rang == 0 || regle[rang - 1].recoit != f.recoit;
        let mut s = format!("{}fn {}{}({}) -> Rendue<{}> {{\n    let selon = selon({:?}, {:?}){}{};\n", if appelee { "pub " } else { "" }, nom(rang), generiques, recoit.join(", "), rendue, f.selon, f.lien, renvois, valable);
        if let Some((v, _)) = &regarde {
            let donne: Vec<String> = std::iter::once(v.clone()).chain(f.recoit.iter().map(|t| variable_de(t))).collect();
            let sinon = match suivante {
                Some(s) if s.recoit == f.recoit => format!("Err(_) => return {}({})", nom(rang + 1), donne.join(", ")),
                Some(_) => "Err(selon) => return selon.passe_a_la_suivante()".to_string(),
                None => "Err(selon) => return selon.hors_de_sa_date()".to_string(),
            };
            s += &format!("    let selon = match selon.a_sa_date({}, RegleSuivanteDansLeLogiciel({}), regle_a_appliquer) {{\n        Ok(selon) => selon,\n        {},\n    }};\n", v, suit, sinon);
        }
        for p in &f.pas {
            s += &match p {
                Pas::Soit(n, v) => format!("    let {}: {} = selon.nomme({});\n", variable_de(n), n, self.valeur_en_rust(v, 0)?),
                Pas::Si(c, r) => format!("    if {} {{\n        return {};\n    }}\n", self.condition_en_rust(c, 0)?, resultat(r, &self.condition(c, 0)?)?),
            };
        }
        Ok(s + &format!("    {}\n}}\n", resultat(&f.sinon, "hors de ces cas")?))
    }

    /// `rang` : 0, toute valeur ; 1, a droite d'un signe ; 2, devant un point.
    fn valeur_en_rust(&self, v: &Valeur, rang: u8) -> Lu<String> {
        let (le_sien, dit) = match v {
            Valeur::Nom(n) => (2, if self.du_type(n)?.sorte == Sorte::Montant { format!("{}.pose()", variable_de(n)) } else { variable_de(n) }),
            Valeur::Nombre(n, u) => (2, format!("{}({:?})", u, n)),
            Valeur::Plus(a, b) => (0, format!("{} + {}", self.valeur_en_rust(a, 0)?, self.valeur_en_rust(b, 1)?)),
            Valeur::Moins(a, b) => (0, format!("{} - {}", self.valeur_en_rust(a, 0)?, self.valeur_en_rust(b, 1)?)),
            Valeur::Multiplie(a, b) => (1, format!("{} * {}", self.valeur_en_rust(a, 1)?, self.valeur_en_rust(b, 2)?)),
            Valeur::Part(t, a) => (2, format!("{}.fois_taux({})", self.valeur_en_rust(a, 2)?, self.valeur_en_rust(t, 0)?)),
            Valeur::Proportion(v, a, b) => (2, format!("{}.en_proportion({}, {})", self.valeur_en_rust(v, 2)?, self.valeur_en_rust(a, 0)?, self.valeur_en_rust(b, 0)?)),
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

    /// La regle que ces fonctions ecrivent.
    pub fn du_rust(&self, texte: &str) -> Lu<Vec<Formule>> {
        let lu = |t: &str| syn::parse_str::<syn::File>(t).map_err(|e| format!("ce n'est pas du Rust : {}", e));
        let fichier = lu(texte)?;
        let (mut est, mut regle) = (Vec::new(), Vec::new());
        for i in &fichier.items {
            match i {
                syn::Item::Use(_) => {}
                syn::Item::Impl(i) => est.push(self.est_du_rust(i)?),
                syn::Item::Fn(f) => regle.push(self.formule_du_rust(f)?),
                autre => return Err(pas_d_ici(autre)),
            }
        }
        if let Some(premiere) = regle.first_mut() {
            premiere.est = est;
        }
        let ici = self.en_rust(&regle)?;
        let sans_son_titre = syn::File { attrs: Vec::new(), ..fichier.clone() };
        if lu(&ici)?.to_token_stream().to_string() == sans_son_titre.to_token_stream().to_string() { Ok(regle) } else { Err(format!("cette règle s'écrit :\n{}", ici)) }
    }

    /// `impl EstUn<Famille> for Somme {}`, et l'endroit qui le dit.
    fn est_du_rust(&self, i: &syn::ItemImpl) -> Lu<(String, String, String)> {
        let ou = i.attrs.iter().find_map(|a| match &a.meta {
            syn::Meta::NameValue(v) if v.path.is_ident("doc") => chaine(&v.value).ok(),
            _ => None,
        });
        let famille = i.trait_.as_ref().map(|(_, t, _)| dit(t)).unwrap_or_default();
        let famille = famille.strip_prefix("EstUn<").and_then(|f| f.strip_suffix('>')).ok_or_else(|| pas_d_ici(i))?;
        let ou = ou.ok_or_else(|| pas_d_ici(i))?.trim().to_string();
        Ok((self.du_type(&dit(&i.self_ty))?.rust.clone(), self.du_type(famille)?.rust.clone(), ou))
    }

    fn formule_du_rust(&self, f: &syn::ItemFn) -> Lu<Formule> {
        let nom = f.sig.ident.to_string();
        let rend = self.de_la_variable(nom.trim_end_matches(|c: char| c == '_' || c.is_ascii_digit()))?.rust.clone();
        let recoit = f.sig.inputs.iter().map(|a| match a {
            syn::FnArg::Typed(t) if dit(&t.pat) == CE_JOUR.0 => Ok(CE_JOUR.1.to_string()),
            syn::FnArg::Typed(t) => self.de_la_variable(&dit(&t.pat)).map(|m| m.rust.clone()),
            syn::FnArg::Receiver(_) => Err("une formule ne reçoit pas « self »".to_string()),
        });
        let mut recoit = recoit.collect::<Lu<Vec<_>>>()?;
        let Some((Stmt::Expr(dernier, None), avant)) = f.block.stmts.split_last() else { return Err("une formule finit par ce qu'elle rend".to_string()) };
        let Some((Stmt::Local(texte), avant)) = avant.split_first() else { return Err("une formule commence par son texte".to_string()) };
        let Some(init) = &texte.init else { return Err(pas_d_ici(&texte.pat)) };
        // `selon(nom, lien).a_partir_du(…).renvoie(…)` : chaque appel, dans l'ordre.
        let (mut appels, mut ici) = (Vec::new(), &*init.expr);
        while let Expr::MethodCall(m) = ici {
            appels.insert(0, (m.method.to_string(), m.args.iter().map(chaine).collect::<Lu<Vec<_>>>()?));
            ici = &m.receiver;
        }
        let Expr::Call(c) = ici else { return Err(pas_d_ici(ici)) };
        let Ok([selon, lien]) = <[String; 2]>::try_from(c.args.iter().map(chaine).collect::<Lu<Vec<_>>>()?) else { return Err(pas_d_ici(c)) };
        let avant = match avant.split_first() {
            Some((Stmt::Local(date), suite)) if dit(&date.pat) == "selon" => suite,
            _ => avant,
        };
        let mut appels = appels.into_iter().peekable();
        let renvois = std::iter::from_fn(|| appels.next_if(|(a, _)| a == "renvoie").map(|(_, ou)| ou.concat())).collect();
        let qui = std::iter::from_fn(|| appels.next_if(|(a, _)| a == "qui").map(|(_, q)| q)).map(|q| match &q[..] {
            [fait, vise] => self.du_francais_seul(fait).map(|f| (f, vise.clone())),
            _ => Err("« qui » dit un fait et qui il vise".to_string()),
        });
        let qui = qui.collect::<Lu<Vec<_>>>()?;
        let validite = match appels.next() {
            Some((a, depuis)) if a == "a_partir_du" && !recoit.is_empty() => {
                let jour = Some(recoit.remove(0)).filter(|j| j != CE_JOUR.1);
                Validite::Jours { jour, depuis: depuis.concat(), jusque: appels.next_if(|(a, _)| a == "jusqu_au").map(|(_, j)| j.concat()) }
            }
            Some((a, annee)) if a == "pour_l_annee" && !recoit.is_empty() => Validite::Annee(recoit.remove(0), annee.concat()),
            Some((a, jour)) if a == "signe_le" => Validite::Signee(jour.concat()),
            _ => return Err("une formule dit quand son texte vaut".to_string()),
        };
        if let Some((a, _)) = appels.next() {
            return Err(format!("« {} » ne se dit pas d'un texte", a));
        }
        let vise = f.sig.generics.type_params().flat_map(|p| &p.bounds).map(|b| {
            let b = dit(b);
            let noms = b.strip_prefix("EstUn<").and_then(|n| n.strip_suffix('>')).or_else(|| b.strip_prefix("LUnDe<(").and_then(|n| n.split_once(')')).map(|(n, _)| n));
            noms.ok_or_else(|| format!("« {} » ne dit pas ce qu'un texte vise", b))?.split(',').map(|n| self.du_type(n).map(|m| m.rust.clone())).collect::<Lu<Vec<_>>>()
        });
        let vise = vise.collect::<Lu<Vec<_>>>()?;
        let avant_le_suivant = dit(&f.sig.output).ends_with(&format!(",{}>", AVANT_LE_SUIVANT));
        let pas = avant.iter().map(|s| match s {
            Stmt::Local(l) => {
                let Pat::Type(nom) = &l.pat else { return Err(pas_d_ici(&l.pat)) };
                let m = self.de_la_variable(&dit(&nom.pat))?;
                let Some(init) = &l.init else { return Err(pas_d_ici(&l.pat)) };
                Ok(Pas::Soit(m.rust.clone(), self.nommee(&init.expr)?))
            }
            Stmt::Expr(Expr::If(si), _) => {
                let ([Stmt::Expr(Expr::Return(r), _)], None) = (&si.then_branch.stmts[..], &si.else_branch) else { return Err(pas_d_ici(si)) };
                let Some(r) = &r.expr else { return Err(pas_d_ici(si)) };
                Ok(Pas::Si(self.condition_du_rust(&si.cond)?, self.resultat_du_rust(r)?))
            }
            autre => Err(pas_d_ici(autre)),
        });
        Ok(Formule { selon, lien, validite, renvois, qui, est: Vec::new(), vise, avant_le_suivant, rend, recoit, pas: pas.collect::<Lu<Vec<_>>>()?, sinon: self.resultat_du_rust(dernier)? })
    }

    fn resultat_du_rust(&self, e: &Expr) -> Lu<Resultat> {
        if let Expr::MethodCall(m) = e {
            match (m.method.to_string().as_str(), m.args.first()) {
                ("rien_n_est_du", _) => return Ok(Resultat::RienNEstDu),
                ("il_n_y_en_a_pas", _) => return Ok(Resultat::Aucun),
                ("choisit", Some(a)) => return Ok(Resultat::Choisi(self.du_type(&dit(a))?.rust.clone())),
                ("vaut", Some(a)) => return Ok(Resultat::Vaut(self.valeur_du_rust(a)?)),
                _ => {}
            }
        }
        Err(pas_d_ici(e))
    }

    /// `selon.nomme(valeur)` : sa valeur.
    fn nommee(&self, e: &Expr) -> Lu<Valeur> {
        match e {
            Expr::MethodCall(m) if m.method == "nomme" => m.args.first().map_or_else(|| Err(pas_d_ici(e)), |v| self.valeur_du_rust(v)),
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
                ("pose", None) => self.valeur_du_rust(&m.receiver),
                ("fois_taux", Some(t)) => deux(t, &m.receiver).map(|(t, a)| Valeur::Part(t, a)),
                ("en_proportion", Some(a)) if m.args.len() == 2 => deux(a, &m.args[1]).and_then(|(a, b)| Ok(Valeur::Proportion(self.valeur_du_rust(&m.receiver)?.into(), a, b))),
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

/// La fonction de cette version : la premiere porte le nom de ce que la regle rend.
pub(crate) fn nom_de_la_version(rend: &str, rang: usize) -> String {
    if rang == 0 { variable_de(rend) } else { format!("{}_{}", variable_de(rend), rang + 1) }
}

fn dit(t: &impl ToTokens) -> String {
    t.to_token_stream().to_string().replace(' ', "")
}

fn chaine(e: &Expr) -> Lu<String> {
    match e {
        Expr::Lit(syn::ExprLit { lit: Lit::Str(s), .. }) => Ok(s.value()),
        _ => Err(pas_d_ici(e)),
    }
}

fn pas_d_ici(t: &impl ToTokens) -> String {
    format!("« {} » ne s'écrit pas dans une formule", t.to_token_stream())
}
