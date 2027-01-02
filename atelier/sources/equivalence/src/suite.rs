//! L'ENCHAINEMENT DES REGLES : ce que chacune demande dit qui vient avant elle ; ce que chaque texte vise, ou il regle une somme.

use crate::formule::{Formule, Validite};
use crate::mots::{variable_de, Mots, Sorte};
use crate::rust::{nom_de_la_version, CE_JOUR, CHACUN};
use std::collections::{BTreeMap, BTreeSet};

/// Son module et sa premiere version ; `seule`, elle n'en a pas d'autre ; `autres`, celles qui demandent autre chose que celle d'avant.
pub(crate) struct Regle<'a> {
    module: &'a str,
    f: Formule,
    seule: bool,
    autres: Vec<(String, Vec<String>)>,
}

impl Regle<'_> {
    pub(crate) fn de(module: &str, versions: Vec<Formule>) -> Option<Regle<'_>> {
        let seule = versions.len() == 1;
        let change = versions.windows(2).enumerate().filter(|(_, v)| v[0].recoit != v[1].recoit);
        let autres = change.map(|(i, v)| (nom_de_la_version(&v[1].rend, i + 1), v[1].recoit.clone())).collect();
        versions.into_iter().next().map(|f| Regle { module, f, seule, autres })
    }

    /// Ce que chacune de ses versions demande.
    fn demande(&self) -> impl Iterator<Item = &str> {
        self.f.recoit.iter().chain(self.autres.iter().flat_map(|(_, r)| r)).map(String::as_str)
    }
}

/// Une fonction en train de s'ecrire : ce que la paie lui donne, ses lignes, les sommes deja faites, celles en cours.
#[derive(Default)]
struct Suite {
    donne: BTreeMap<String, String>,
    lignes: String,
    faites: BTreeSet<String>,
    en_cours: BTreeSet<String>,
    /// Les regles dont le texte ne dit pas quel jour il regarde, et qui changent un jour.
    changent: BTreeSet<String>,
}

impl Mots {
    /// Une fonction par somme qu'aucune autre regle ne demande : tout son calcul, dans l'ordre.
    pub(crate) fn suite(&self, regles: &[Regle]) -> Result<String, String> {
        let somme = |t: &str| self.du_type(t).map(|m| m.sorte == Sorte::Montant);
        let mut demandees = BTreeSet::new();
        let mut rendues: BTreeMap<&str, &Regle> = BTreeMap::new();
        for r in regles.iter().filter(|r| r.f.rend != CHACUN) {
            demandees.extend(r.demande());
            if somme(&r.f.rend)? {
                if let Some(autre) = rendues.insert(&r.f.rend, r) {
                    return Err(format!("{} et {} rendent la même somme", autre.module, r.module));
                }
            }
        }
        let mut s = String::new();
        for t in rendues.keys().chain(demandees.iter().filter(|t| !rendues.contains_key(*t))) {
            if somme(t)? && regle_par(regles, t)?.is_none() && !rendues.get(t).is_some_and(|r| r.f.ecrite()) {
                s += &format!("impl PasseTelleQuelle for {} {{}}\n", t);
            }
        }
        for t in rendues.keys().filter(|t| !demandees.contains(*t)) {
            let mut suite = Suite::default();
            self.fait(regles, &rendues, t, &mut suite)?;
            let v = variable_de(t);
            let du = match regle_par(regles, t)? {
                Some(r) if !r.f.avant_le_suivant => v.clone(),
                _ => format!("{}.montant()", v),
            };
            let jour = self.le_jour(t, &mut suite)?;
            let donne: Vec<String> = suite.donne.iter().map(|(v, t)| format!("{}: {}", v, t)).collect();
            s += &format!("\n/// Tout le calcul : {}.\npub fn {}({}) -> socle::echec::R<(socle::grandeurs::Montant, Compte)> {{\n    compte(|compte| {{\n{}{}        Ok({})\n    }})\n}}\n", self.du_type(t)?.francais, v, donne.join(", "), jour, suite.lignes, du);
        }
        Ok(s)
    }

    /// Un texte qui ne change pas vaut tous les jours de l'annee : l'annee suffit. S'il change un jour, il doit dire de quelle annee.
    fn le_jour(&self, t: &str, suite: &mut Suite) -> Result<String, String> {
        let annee = suite.donne.iter().find(|(_, t)| self.du_type(t).is_ok_and(|m| m.sorte == Sorte::Annee)).map(|(v, _)| v.clone());
        let Some(annee) = annee.filter(|_| suite.donne.contains_key(CE_JOUR.0)) else { return Ok(String::new()) };
        if let Some(r) = suite.changent.first() {
            return Err(format!("{} : son texte change un jour, et « {} » se compte à l'année ; il doit dire de quelle année", r, self.du_type(t)?.francais));
        }
        suite.donne.remove(CE_JOUR.0);
        Ok(format!("        let {} = {}.jour();\n", CE_JOUR.0, annee))
    }

    /// Cette somme, prete a servir.
    fn fait(&self, regles: &[Regle], rendues: &BTreeMap<&str, &Regle>, t: &str, suite: &mut Suite) -> Result<(), String> {
        let v = variable_de(t);
        if suite.faites.contains(t) {
            return Ok(());
        }
        if !suite.en_cours.insert(t.to_string()) {
            return Err(format!("« {} » se demande lui-même", self.du_type(t)?.francais));
        }
        if self.du_type(t)?.sorte != Sorte::Montant {
            suite.donne.insert(v, t.to_string());
        } else {
            let regle = regle_par(regles, t)?;
            let rendue = match rendues.get(t) {
                Some(r) => {
                    let f = &r.f;
                    for d in &f.recoit {
                        self.fait(regles, rendues, d, suite)?;
                    }
                    let date = regarde(r, suite);
                    let appel = |nom: &str, recoit: &[String]| {
                        let donne: Vec<String> = date.iter().cloned().chain(recoit.iter().map(|d| variable_de(d))).collect();
                        format!("{}::{}({})", r.module, nom, donne.join(", "))
                    };
                    let mut appelee = appel(&v, &f.recoit);
                    // Ce qu'une autre version demande ne se calcule que si c'est elle qui vaut.
                    for (nom, recoit) in &r.autres {
                        let (faites, avant) = (suite.faites.clone(), std::mem::take(&mut suite.lignes));
                        for d in recoit {
                            self.fait(regles, rendues, d, suite)?;
                        }
                        let siennes: String = suite.lignes.lines().map(|l| format!("    {}\n", l)).collect();
                        suite.faites = faites;
                        suite.lignes = format!("{}        let {v} = {};\n        let {v} = if {v}.passe() {{\n{}            {}\n        }} else {{\n            {v}\n        }};\n", avant, appelee, siennes, appel(nom, recoit));
                        appelee = v.clone();
                    }
                    Some((appelee, f.ecrite()))
                }
                None => {
                    suite.donne.insert(v.clone(), format!("Calcule<{}>", t));
                    None
                }
            };
            let lignes = match (rendue, regle) {
                (Some((r, true)), _) => format!("        let {} = {}.pour_le_calcul_suivant(compte)?;\n", v, r),
                (rendue, None) => match rendue {
                    Some((r, _)) => format!("        let {} = {}.telle_quelle(compte)?;\n", v, r),
                    None => format!("        let {} = {}.telle_quelle();\n", v, v),
                },
                (rendue, Some(par)) => {
                    let calculee = rendue.map(|(r, _)| format!("        let {} = {}.a_regler(compte)?;\n", v, r)).unwrap_or_default();
                    let donne: Vec<String> = regarde(par, suite).into_iter().chain([v.clone()]).collect();
                    let prise = if par.f.avant_le_suivant { "pour_le_calcul_suivant" } else { "montant" };
                    format!("{}        let {} = {}::{}({}).{}(compte)?;\n", calculee, v, par.module, variable_de(CHACUN), donne.join(", "), prise)
                }
            };
            suite.lignes += &lignes;
        }
        suite.faites.insert(t.to_string());
        Ok(())
    }
}

/// Le jour ou l'annee que son texte regarde, que la paie donne.
fn regarde(r: &Regle, suite: &mut Suite) -> Option<String> {
    let (v, t) = match &r.f.validite {
        Validite::Jours { jour: Some(t), .. } | Validite::Annee(t, _) => (variable_de(t), t.as_str()),
        Validite::Jours { jour: None, jusque, .. } => {
            if jusque.is_some() || !r.seule {
                suite.changent.insert(r.module.to_string());
            }
            (CE_JOUR.0.to_string(), CE_JOUR.1)
        }
        Validite::Signee(_) => return None,
    };
    suite.donne.insert(v.clone(), t.to_string());
    Some(v)
}

/// La regle de « chacun » qui vise cette somme : de tout ce qu'elle nomme, les textes disent qu'elle en est.
fn regle_par<'a, 'b>(regles: &'a [Regle<'b>], t: &str) -> Result<Option<&'a Regle<'b>>, String> {
    let est = |famille: &String| regles.iter().flat_map(|r| &r.f.est).any(|(s, d, _)| s == t && d == famille);
    let mut visent = regles.iter().filter(|r| r.f.rend == CHACUN && r.f.vise.iter().all(|noms| noms.iter().any(est)));
    match (visent.next(), visent.next()) {
        (Some(a), Some(b)) => Err(format!("{} et {} règlent la même somme, et aucun texte ne dit lequel d'abord", a.module, b.module)),
        (un, _) => Ok(un),
    }
}
