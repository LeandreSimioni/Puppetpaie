//! LES RISQUES D'ACCIDENTS DU TRAVAIL : le code, le libelle et le taux de chacun, pris dans la rangee que l'arrete de l'annee lui donne.

use super::valeurs_datees::{ValeurDatee, ValeursDatees};
use super::{notion, Rapport};
use crate::bareme::{CodeRisqueAt, RisqueAtmp};
use crate::grammaire::{Lecteur, Lu, MotCalcule};
use crate::mots::{NomDeCotisation, TextesDUnArrete};
use crate::source::Source;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::Taux;
use socle::mois::Annee;

/// L'ARRETE DE TARIFICATION D'UNE ANNEE : son titre, et les risques qu'une compagnie peut avoir.
#[derive(Debug, Clone)]
pub struct ArreteDeTarification {
    pub annee: Annee,
    pub nom: String,
    pub risques: Vec<RisqueAtmp>,
}

/// La note qu'un libelle appelle par son numero (« (3) »), jusqu'a la suivante.
fn note<'t>(notes: &'t str, numero: &str) -> Option<&'t str> {
    let (_, suite) = notes.split_once(&format!("({numero}) "))?;
    let fin = suite.char_indices().find(|(i, c)| *c == '|' || *c == '\n' || *c == '(' && appel(&suite[*i..]).is_some()).map(|(i, _)| i);
    Some(match fin {
        Some(fin) => suite[..fin].trim(),
        None => suite.trim(),
    })
}

/// « (3) » en tete : le numero d'une note.
fn appel(texte: &str) -> Option<&str> {
    let (numero, _) = texte.strip_prefix('(')?.split_once(')')?;
    (!numero.is_empty() && numero.chars().all(|c| c.is_ascii_digit())).then_some(numero)
}

/// Le libelle sans les appels de ses notes, et leurs numeros.
fn sans_ses_appels(libelle: &str) -> (String, Vec<&str>) {
    let (mut sans, mut numeros, mut reste) = (String::new(), Vec::new(), libelle);
    while let Some(i) = reste.find('(') {
        let (avant, suite) = reste.split_at(i);
        match appel(suite) {
            Some(numero) => {
                sans.push_str(avant.trim_end());
                numeros.push(numero);
                reste = &suite[numero.len() + 2..];
            }
            None => {
                sans.push_str(avant);
                sans.push('(');
                reste = &suite[1..];
            }
        }
    }
    sans.push_str(reste);
    (sans, numeros)
}

impl Lecteur<'_> {
    fn arrete_de_tarification(&self, t: &TextesDUnArrete, formules: &mut Vec<String>) -> R<ValeurDatee<ArreteDeTarification>> {
        let [titre] = t.titre.sources()[..] else { return Err(socle::fichiers::absent("le titre d'un arrêté de tarification")) };
        let sujets = [notion("tarification"), Lu::Calcule(MotCalcule::Cotisation(NomDeCotisation::du_moteur("accidents_du_travail")))];
        let annee: Annee = self.selon(&t.titre, &sujets, formules, |x| {
            // Le jour de l'arrete.
            x.posee::<Jour>(Rapport::Vaut)?;
            x.posee(Rapport::Vaut)
        })?;
        let dit = titre.citation.split_whitespace().collect::<Vec<_>>().join(" ");
        let suite = dit.strip_prefix("Arrêté ").ok_or_else(|| self.faute(titre, "elle n'est pas le titre d'un arrêté"))?;
        // La colonne que l'arrete ajoute a celle du taux national.
        let d_alsace_moselle = match &t.seconde_colonne {
            Some(colonne) => {
                let [s] = colonne.sources()[..] else { return Err(socle::fichiers::absent("les colonnes d'un arrêté de tarification")) };
                let seconde = s.citation.trim_matches(['|', ' ']).split('|').nth(1).ok_or_else(|| self.faute(s, "elle n'a pas de seconde colonne"))?;
                if self.lire(&s.au_passage(seconde.trim())?)? != [notion("alsace_moselle")] {
                    return Err(self.faute(s, "elle ne nomme pas la colonne d'Alsace-Moselle"));
                }
                true
            }
            None => false,
        };
        let notes = t.notes.sources().iter().map(|s| &*s.citation).collect::<Vec<_>>().join("\n");
        let risques = t.risques.sources().into_iter().flat_map(|s| s.citation.lines().filter(|l| *l != socle::texte::COUPURE).map(move |rangee| s.au_passage(rangee))).map(|s| self.risque(&s?, d_alsace_moselle, &notes, formules)).collect::<R<Vec<_>>>()?;
        Ok(ValeurDatee { a_compter_du: annee.premier_jour(), valeur: ArreteDeTarification { annee, nom: format!("l'arrêté {suite}"), risques }, source: t.titre.clone() })
    }

    /// « | libellé | code | taux national | taux d'Alsace-Moselle | TC | ».
    fn risque(&self, s: &Source, d_alsace_moselle: bool, notes: &str, formules: &mut Vec<String>) -> R<RisqueAtmp> {
        let faute = || self.faute(s, "elle n'est pas la rangée d'un risque");
        let rangee = s.citation.trim();
        let cases: Vec<&str> = rangee.strip_prefix('|').and_then(|r| r.strip_suffix('|')).ok_or_else(faute)?.split('|').map(str::trim).collect();
        let taux = |case: &str| -> R<Taux> {
            match self.lire(&s.au_passage(case)?)?[..] {
                [Lu::Taux(t)] => self.au_centieme(s, t),
                _ => Err(faute()),
            }
        };
        let (libelle, code, national, d_alsace, lettres) = match (&cases[..], d_alsace_moselle) {
            ([libelle, code, national, lettres], false) => (*libelle, *code, taux(national)?, None, *lettres),
            ([libelle, code, national, d_alsace, lettres], true) => (*libelle, *code, taux(national)?, Some(taux(d_alsace)?), *lettres),
            _ => return Err(faute()),
        };
        let tc = match lettres {
            "" => false,
            lettres if self.lire(&s.au_passage(lettres)?)? == [notion("taux_collectif")] => true,
            _ => return Err(faute()),
        };
        let code = CodeRisqueAt::de_l_arrete(code)?;
        let (libelle, numeros) = sans_ses_appels(libelle);
        let precisions = numeros.iter().map(|n| note(notes, n).ok_or_else(|| self.faute(s, "elle appelle une note que l'arrêté n'a pas"))).collect::<R<Vec<_>>>()?;
        formules.push(format!("[accidents du travail, {}] = {} %{}{}", code.a_l_arrete(), socle::texte::virgule(national), d_alsace.map(|t| format!(", {} % en Alsace-Moselle", socle::texte::virgule(t))).into_iter().collect::<String>(), if tc { ", collectif" } else { "" }));
        Ok(RisqueAtmp { code, libelle, precisions: (!precisions.is_empty()).then(|| precisions.join(" ")), taux: Some(national), alsace_moselle: d_alsace, tc })
    }

    pub(super) fn arretes_de_tarification(&self, t: &[TextesDUnArrete], formules: &mut Vec<String>) -> R<ValeursDatees<ArreteDeTarification>> {
        let arretes = t.iter().map(|textes| self.arrete_de_tarification(textes, formules)).collect::<R<Vec<_>>>()?;
        self.suite(arretes)
    }
}
