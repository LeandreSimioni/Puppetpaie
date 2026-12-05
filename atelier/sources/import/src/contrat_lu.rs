//! LE LECTEUR DES CONTRATS : ce qu'un contrat de travail deposé imprime, lu dans le texte de son PDF, le seul lecteur
//! de contrats du moteur. Un contrat a duree determinee ecrit ce qu'il engage (code du travail, art. L1242-12,
//! `atelier/reference/sources/code-du-travail/xml/L1242-12.xml`) : son terme (2°), l'emploi occupe (4°), l'intitule de
//! la convention collective (5°), le montant de la remuneration et ses composantes (7°). Le lecteur y cherche chaque
//! chose par ce qui l'annonce, dans la table livree `contrats-lecture-base.json` (sa `note` dit d'ou viennent ses
//! mots), et le travail par les libelles des lignes de paie (`bulletin_lu::Table::ligne_nommee`) :
//!
//! - l'employeur, apres « L'employeur : », jusqu'a la virgule ou la fin de la ligne ;
//! - l'emploi, apres « engagé(e) en qualité de », jusqu'a la ponctuation ou la fin de la ligne : le metier du catalogue
//!   qu'il nomme, et lui seul (`droit::emplois::par_intitule`), le plus long debut qui en nomme un ;
//! - la convention, dans la phrase qui la nomme, ou apres « IDCC » (`droit::clauses::idcc_imprime`) ;
//! - le debut et la fin, apres « prend effet le » et « prend fin le », ou dans « du … au … » (« du 23 au 25 janvier
//!   2026 », « du 23/01/2026 au 25/01/2026 ») ;
//! - le travail : un nombre suivi du libelle d'une ligne de salaire (« 3 cachets de représentation »), et son prix
//!   quand il le suit (« à 150,00 € ») ; sans prix, il ne compte que dans une phrase qui dit un montant brut (« dans un
//!   délai de 24 heures » n'est pas du travail) ;
//! - le brut total : un montant en euros que « brut » qualifie, le plus pres de lui avant lui dans sa phrase, qui
//!   n'est pas le prix d'une unite.
//!
//! Deux valeurs distinctes pour une meme chose n'en font aucune : rien ne se devine (regle 1), et la route la demande.

use std::path::Path;

use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Unite};
use droit::emplois::Metier;
use droit::fiche::Idcc;
use engagement::ligne::QuantiteDeLigne;
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::forme::Nombre;
use socle::grandeurs::{Montant, MontantUnitaire};

use crate::bulletin_lu::{self, jetons, lire_date, lire_nombre};

/// La table de lecture des contrats, livree.
pub const FICHIER_TABLE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("contrats-lecture-base.json");

/// LA TABLE TELLE QU'ELLE S'ECRIT (`contrats-lecture-base.json`) : chaque chose et les libelles qui l'annoncent.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TableEcrite {
    /// Les notes du fichier, pour qui le lit : le lecteur ne s'en sert pas.
    #[serde(rename = "quoi")]
    _quoi: String,
    #[serde(rename = "note")]
    _note: String,
    employeur: Vec<String>,
    emploi: Vec<String>,
    convention: Vec<String>,
    debut: Vec<String>,
    fin: Vec<String>,
    du: Vec<String>,
    au: Vec<String>,
    prix: Vec<String>,
    euros: Vec<String>,
    brut: Vec<String>,
    net: Vec<String>,
}

/// Des libelles, chacun en ses mots canoniques.
type Libelles = Vec<Vec<String>>;

/// LE LECTEUR : la table des contrats, celle des lignes de paie, et le catalogue livre (l'unite de chaque rubrique).
pub struct LecteurDeContrats {
    employeur: Libelles,
    emploi: Libelles,
    convention: Libelles,
    debut: Libelles,
    fin: Libelles,
    du: Libelles,
    au: Libelles,
    prix: Libelles,
    euros: Libelles,
    brut: Libelles,
    net: Libelles,
    lignes: bulletin_lu::Table,
    rubriques: Vec<droit::catalogue::Rubrique>,
}

/// CE QU'UN CONTRAT IMPRIME, tel que le lecteur le lit : chaque chose absente quand elle ne se lit pas, ou se lit deux
/// fois differemment.
#[derive(Debug, Clone)]
pub struct ContratImprime {
    /// L'employeur, tel qu'il s'imprime.
    pub employeur: Option<String>,
    /// L'emploi, tel qu'il s'imprime (« Comédien »).
    pub emploi: Option<String>,
    /// Le metier du catalogue que l'emploi nomme, lui seul.
    pub metier: Option<Metier>,
    pub idcc: Option<Idcc>,
    pub periode: Option<Periode>,
    /// Le travail, dans l'ordre du contrat.
    pub travail: Vec<TravailImprime>,
    /// Le brut total.
    pub brut: Option<Montant>,
}

/// UNE SORTE DE TRAVAIL QU'UN CONTRAT IMPRIME (« 3 cachets de représentation à 150,00 € ») : la rubrique dont il est
/// une ligne, sa quantite, et son prix d'une unite quand il l'imprime.
#[derive(Debug, Clone, PartialEq)]
pub struct TravailImprime {
    pub rubrique: CodeDeRubrique,
    /// Le libelle de la rubrique au catalogue.
    pub libelle: String,
    pub unite: Unite,
    pub regle: RegleDeRubrique,
    pub quantite: QuantiteDeLigne,
    /// La quantite, telle qu'elle s'imprime : ce qui partage le brut quand le prix ne s'imprime pas.
    pub nombre: Nombre,
    pub prix: Option<MontantUnitaire>,
}

/// Un mot du contrat : tel qu'il s'imprime, canonique (`bulletin_lu::jetons`), colle au precedent (apres une
/// apostrophe), et premier de sa ligne.
#[derive(Debug, Clone)]
struct Mot {
    ecrit: String,
    canon: String,
    colle: bool,
    ligne_neuve: bool,
}

/// Ce qui se detache d'un mot : la ponctuation, et l'euro colle a son montant ; une virgule ou un point entre deux
/// chiffres reste dans le nombre (« 150,00 »).
const PONCTUATION: &[char] = &[',', ';', ':', '.', '(', ')', '«', '»', '"', '!', '?', '€', '*', '[', ']'];

/// Les morceaux d'un mot ecrit, chacun dit colle au precedent quand une apostrophe les separe (« d'Accordéoniste »).
fn morceaux(piece: &str) -> Vec<(String, bool)> {
    let cs: Vec<char> = piece.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut colle = false;
    for (i, &c) in cs.iter().enumerate() {
        let entre_chiffres = i > 0 && i + 1 < cs.len() && cs[i - 1].is_ascii_digit() && cs[i + 1].is_ascii_digit();
        if PONCTUATION.contains(&c) && !(entre_chiffres && matches!(c, ',' | '.')) {
            if !cur.is_empty() {
                out.push((std::mem::take(&mut cur), colle));
            }
            colle = false;
            out.push((c.to_string(), false));
        } else if matches!(c, '\'' | '\u{2019}' | '\u{2018}') {
            cur.push('\'');
            out.push((std::mem::take(&mut cur), colle));
            colle = true;
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push((cur, colle));
    }
    out
}

/// Les mots d'un texte, ligne par ligne.
fn mots_des_lignes<'a>(lignes: impl IntoIterator<Item = &'a str>) -> Vec<Mot> {
    let mut mots: Vec<Mot> = Vec::new();
    for ligne in lignes {
        let mut neuve = true;
        for piece in ligne.split(socle::texte::blanc).filter(|p| !p.is_empty()) {
            for (ecrit, colle) in morceaux(piece) {
                let canon = jetons(&ecrit).join(" ");
                let canon = if canon.is_empty() { ecrit.clone() } else { canon };
                if canon.trim().is_empty() {
                    continue;
                }
                mots.push(Mot { ecrit, canon, colle, ligne_neuve: neuve });
                neuve = false;
            }
        }
    }
    // Les milliers ecrits a part (« 1 200,00 ») ne font qu'un nombre.
    let mut i = 0;
    while i + 1 < mots.len() {
        let (a, b) = (&mots[i], &mots[i + 1]);
        let groupe = |t: &str| t.len() <= 3 && !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
        let milliers = |t: &str| {
            let (ent, dec) = t.split_once([',', '.']).unwrap_or((t, ""));
            ent.len() == 3 && ent.chars().all(|c| c.is_ascii_digit()) && dec.chars().all(|c| c.is_ascii_digit())
        };
        if groupe(&a.ecrit) && milliers(&b.ecrit) && !b.ligne_neuve {
            let ecrit = format!("{} {}", a.ecrit, b.ecrit);
            mots[i].canon = ecrit.clone();
            mots[i].ecrit = ecrit;
            mots.remove(i + 1);
        } else {
            i += 1;
        }
    }
    mots
}

/// Les mots canoniques d'un libelle de la table ; un libelle vide se refuse.
fn libelles(l: &[String], ou: &str) -> R<Libelles> {
    l.iter()
        .map(|x| {
            let m: Vec<String> = mots_des_lignes([x.as_str()]).into_iter().map(|m| m.canon).collect();
            if m.is_empty() {
                Err(socle::refus!("{} : {} : un libellé vide", FICHIER_TABLE, ou))
            } else {
                Ok(m)
            }
        })
        .collect()
}

/// Les mots `mots` a partir de `i` portent-ils le libelle `l` ?
fn porte(mots: &[Mot], i: usize, l: &[String]) -> bool {
    i + l.len() <= mots.len() && l.iter().enumerate().all(|(k, x)| mots[i + k].canon == *x)
}

/// Le plus long des libelles `ls` que portent les mots a partir de `i` : sa longueur.
fn porte_l_un(mots: &[Mot], i: usize, ls: &Libelles) -> Option<usize> {
    ls.iter().filter(|l| porte(mots, i, l)).map(Vec::len).max()
}

/// Les mots `de..a`, tels qu'ils s'impriment, un blanc entre deux sauf apres une apostrophe.
fn ecrits(mots: &[Mot]) -> String {
    let mut t = String::new();
    for m in mots {
        if !t.is_empty() && !m.colle {
            t.push(' ');
        }
        t.push_str(&m.ecrit);
    }
    t
}

/// Le mot est-il une ponctuation qui clot ce qui le precede (une valeur, une phrase) ?
fn clot(m: &Mot) -> bool {
    matches!(m.ecrit.as_str(), "," | ";" | "." | "(" | ")" | "«" | "»" | "!" | "?" | "[" | "]")
}

/// La premiere valeur de `valeurs` si toutes sont egales ; rien sinon, ou sans valeur.
fn une_seule<T: PartialEq>(valeurs: Vec<T>) -> Option<T> {
    let mut it = valeurs.into_iter();
    let premiere = it.next()?;
    let mut reste = it;
    reste.all(|x| x == premiere).then_some(premiere)
}

impl LecteurDeContrats {
    /// Le lecteur livre (`logiciel/donnees/contrats-lecture-base.json`, la table de lecture des bulletins, le catalogue).
    pub fn livre() -> R<LecteurDeContrats> {
        let chemin = FICHIER_TABLE.dans(&socle::fichiers::dossier_du_code());
        let t: TableEcrite = socle::forme::lire_fichier(&chemin, "La table de lecture des contrats ne se lit pas : le signaler au développeur.")?;
        Ok(LecteurDeContrats {
            employeur: libelles(&t.employeur, "employeur")?,
            emploi: libelles(&t.emploi, "emploi")?,
            convention: libelles(&t.convention, "convention")?,
            debut: libelles(&t.debut, "debut")?,
            fin: libelles(&t.fin, "fin")?,
            du: libelles(&t.du, "du")?,
            au: libelles(&t.au, "au")?,
            prix: libelles(&t.prix, "prix")?,
            euros: libelles(&t.euros, "euros")?,
            brut: libelles(&t.brut, "brut")?,
            net: libelles(&t.net, "net")?,
            lignes: bulletin_lu::Table::livree()?,
            rubriques: droit::catalogue::livrees()?,
        })
    }

    /// LE CONTRAT QUE LE PDF `chemin` IMPRIME ; rien : le PDF n'a pas de texte (un scan, une photo). Un PDF que la
    /// fabrique n'ouvre pas se refuse (`releve::Refus`).
    pub fn lire_le_pdf(&self, chemin: &Path) -> R<Option<ContratImprime>> {
        let releve = crate::releve::du_pdf(chemin).map_err(crate::releve::Refus::en_echec)?;
        let mut lignes: Vec<String> = Vec::new();
        for page in &releve.releve.pages {
            let mut derniere: Option<usize> = None;
            for m in &page.mots {
                if derniere != Some(m.ligne) || lignes.is_empty() {
                    lignes.push(String::new());
                }
                let l = lignes.last_mut().expect("une ligne vient d'etre ouverte");
                if !l.is_empty() {
                    l.push(' ');
                }
                l.push_str(&m.texte);
                derniere = Some(m.ligne);
            }
        }
        if lignes.iter().all(|l| l.trim().is_empty()) {
            return Ok(None);
        }
        self.lire_le_texte(lignes.iter().map(String::as_str)).map(Some)
    }

    /// LE CONTRAT QUE CES LIGNES DE TEXTE IMPRIMENT.
    pub fn lire_le_texte<'a>(&self, lignes: impl IntoIterator<Item = &'a str>) -> R<ContratImprime> {
        let mots = mots_des_lignes(lignes);
        let (travail, prix_lus) = self.travail(&mots);
        let travail = self.sans_le_travail_hors_remuneration(&mots, travail);
        let mut uniques: Vec<TravailImprime> = Vec::new();
        for (_, t) in travail {
            if !uniques.contains(&t) {
                uniques.push(t);
            }
        }
        let (emploi, metier) = self.emploi(&mots)?;
        Ok(ContratImprime {
            employeur: self.employeur(&mots),
            emploi,
            metier,
            idcc: self.convention(&mots)?,
            periode: self.periode(&mots),
            travail: uniques,
            brut: self.brut(&mots, &prix_lus),
        })
    }

    /// L'employeur : apres son libelle, jusqu'a la virgule ou la fin de la ligne.
    fn employeur(&self, mots: &[Mot]) -> Option<String> {
        let mut lus = Vec::new();
        for i in 0..mots.len() {
            let Some(n) = porte_l_un(mots, i, &self.employeur) else { continue };
            let debut = i + n;
            let fin = (debut..mots.len()).find(|&k| (k > debut && mots[k].ligne_neuve) || matches!(mots[k].ecrit.as_str(), "," | ";" | "." | "(" | "—" | "–")).unwrap_or(mots.len());
            if fin > debut {
                lus.push(ecrits(&mots[debut..fin]));
            }
        }
        une_seule(lus)
    }

    /// L'emploi et le metier qu'il nomme : apres son libelle (et « de », « d' »), le plus long debut de sa valeur qui
    /// nomme un seul metier du catalogue ; plusieurs metiers distincts dans le contrat n'en font aucun.
    fn emploi(&self, mots: &[Mot]) -> R<(Option<String>, Option<Metier>)> {
        let mut lus: Vec<(String, Option<Metier>)> = Vec::new();
        for i in 0..mots.len() {
            let Some(n) = porte_l_un(mots, i, &self.emploi) else { continue };
            let mut debut = i + n;
            while debut < mots.len() && matches!(mots[debut].canon.as_str(), "de" | "d'" | "du" | ":") {
                debut += 1;
            }
            let fin = (debut..mots.len()).find(|&k| (k > debut && mots[k].ligne_neuve) || clot(&mots[k]) || mots[k].ecrit == ":").unwrap_or(mots.len());
            if fin <= debut {
                continue;
            }
            let mut trouve = None;
            for f in (debut + 1..=fin).rev() {
                let texte = ecrits(&mots[debut..f]);
                if let Some((m, _)) = droit::emplois::par_intitule(&texte, |t| jetons(t).concat())? {
                    trouve = Some((texte, Some(m)));
                    break;
                }
            }
            lus.push(trouve.unwrap_or_else(|| (ecrits(&mots[debut..fin]), None)));
        }
        let metiers: Vec<_> = lus.iter().filter_map(|(_, m)| m.as_ref().map(|m| m.code.clone())).collect();
        let ecrits_lus: Vec<String> = lus.iter().map(|(e, _)| e.clone()).collect();
        let metier = match une_seule(metiers) {
            Some(code) => lus.into_iter().find_map(|(_, m)| m.filter(|m| m.code == code)),
            None => None,
        };
        let emploi = match &metier {
            Some(m) => Some(m.libelle()),
            None => une_seule(ecrits_lus),
        };
        Ok((emploi, metier))
    }

    /// La convention : dans chaque phrase qui la nomme (son IDCC, sinon son nom entre guillemets, sinon la suite de la
    /// phrase), et apres chaque « IDCC ».
    fn convention(&self, mots: &[Mot]) -> R<Option<Idcc>> {
        let mut lues = Vec::new();
        for i in 0..mots.len() {
            if let Some(n) = porte_l_un(mots, i, &self.convention) {
                let fin = (i + n..mots.len()).find(|&k| mots[k].ecrit == ".").unwrap_or(mots.len());
                let phrase = &mots[i + n..fin];
                let entre = phrase.iter().position(|m| m.ecrit == "«").and_then(|a| phrase[a..].iter().position(|m| m.ecrit == "»").map(|b| &phrase[a + 1..a + b]));
                let lue = match droit::clauses::idcc_imprime(&ecrits(phrase))? {
                    Some(x) => Some(x),
                    None => match entre {
                        Some(nom) => droit::clauses::idcc_nomme(&ecrits(nom))?,
                        None => None,
                    },
                };
                lues.extend(lue);
            } else if mots[i].canon == "idcc" {
                let fin = (i + 4).min(mots.len());
                lues.extend(droit::clauses::idcc_imprime(&ecrits(&mots[i..fin]))?);
            }
        }
        Ok(une_seule(lues))
    }

    /// Une date a partir du mot `i` : « 23/01/2026 », ou « 23 janvier 2026 » (« 1er ») ; avec ce qu'elle prend de mots.
    /// `partielle` : le seul numero du jour (« du 23 au 25 janvier 2026 »).
    fn date(mots: &[Mot], i: usize) -> Option<(DateLue, usize)> {
        let m = mots.get(i)?;
        if let Some(j) = lire_date(&m.ecrit) {
            return Some((DateLue::Entiere(j), 1));
        }
        let jour: u32 = m.canon.strip_suffix("er").unwrap_or(&m.canon).parse().ok().filter(|j| (1..=31).contains(j))?;
        let mois = mots.get(i + 1).and_then(|x| socle::mois::MoisDeLAnnee::TOUS.iter().find(|n| jetons(n.nom(socle::mois::Graphie::Accentuee)).concat() == x.canon));
        match mois {
            Some(mois) => {
                let an = mots.get(i + 2)?;
                if an.ecrit.len() != 4 || !an.ecrit.chars().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                let j = lire_date(&format!("{:02}/{:02}/{}", jour, mois.numero(), an.ecrit))?;
                Some((DateLue::Entiere(j), 3))
            }
            None => Some((DateLue::Partielle(jour), 1)),
        }
    }

    /// La periode : du plus tot des debuts au plus tard des fins, dits par leurs libelles ou par « du … au … ».
    fn periode(&self, mots: &[Mot]) -> Option<Periode> {
        let (mut debuts, mut fins): (Vec<Jour>, Vec<Jour>) = (Vec::new(), Vec::new());
        let apres = |i: usize| {
            let mut k = i;
            while k < mots.len() && matches!(mots[k].canon.as_str(), "le" | ":" | "du" | "au") {
                k += 1;
            }
            k
        };
        for i in 0..mots.len() {
            if let Some(n) = porte_l_un(mots, i, &self.debut) {
                if let Some((DateLue::Entiere(j), _)) = Self::date(mots, apres(i + n)) {
                    debuts.push(j);
                }
            } else if let Some(n) = porte_l_un(mots, i, &self.fin) {
                if let Some((DateLue::Entiere(j), _)) = Self::date(mots, apres(i + n)) {
                    fins.push(j);
                }
            } else if let Some(n) = porte_l_un(mots, i, &self.du) {
                let Some((d, nd)) = Self::date(mots, i + n) else { continue };
                let Some(na) = porte_l_un(mots, i + n + nd, &self.au) else { continue };
                let Some((DateLue::Entiere(f), _)) = Self::date(mots, i + n + nd + na) else { continue };
                let d = match d {
                    DateLue::Entiere(d) => Some(d),
                    DateLue::Partielle(jour) => lire_date(&format!("{:02}{}", jour, &f.jj_mm_aaaa()[2..])),
                };
                if let Some(d) = d {
                    debuts.push(d);
                    fins.push(f);
                }
            }
        }
        let (debut, fin) = (debuts.into_iter().min()?, fins.into_iter().max()?);
        Periode::du_au(debut, fin).ok()
    }

    /// Un montant en euros a partir du mot `i` : le nombre, et ce qu'il prend de mots avec son euro.
    fn en_euros(&self, mots: &[Mot], i: usize) -> Option<(Nombre, usize)> {
        let n = lire_nombre(&mots.get(i)?.ecrit)?;
        let e = porte_l_un(mots, i + 1, &self.euros)?;
        Some((n, 1 + e))
    }

    /// LE TRAVAIL : chaque nombre suivi du libelle d'une ligne de salaire, avec le rang de son nombre ; et les rangs des
    /// montants qui en sont le prix.
    fn travail(&self, mots: &[Mot]) -> (Vec<(usize, TravailImprime)>, Vec<usize>) {
        let mut travail = Vec::new();
        let mut prix_lus = Vec::new();
        let mut i = 0;
        while i < mots.len() {
            let Some(nombre) = lire_nombre(&mots[i].ecrit) else {
                i += 1;
                continue;
            };
            // Le plus long libelle qui suit, jusqu'a la ponctuation.
            let borne = (i + 1..mots.len()).find(|&k| clot(&mots[k]) || mots[k].ecrit == ":" || mots[k].ecrit == "€").unwrap_or(mots.len()).min(i + 9);
            let mut lue = None;
            for f in (i + 2..=borne).rev() {
                if let Some(code) = self.lignes.ligne_nommee(&ecrits(&mots[i + 1..f])).and_then(|l| l.rubrique.clone()) {
                    lue = Some((code, f));
                    break;
                }
            }
            let Some((code, f)) = lue else {
                i += 1;
                continue;
            };
            let Some(r) = self.rubriques.iter().find(|r| r.code == code) else {
                i = f;
                continue;
            };
            // Une ligne de salaire, a l'unite : ni un defraiement, ni un pourcentage.
            let Ok(Some(quantite)) = QuantiteDeLigne::imprimee(r.unite, nombre) else {
                i = f;
                continue;
            };
            if !r.soumis {
                i = f;
                continue;
            }
            let mut prix = None;
            let mut suite = f;
            if let Some(n) = porte_l_un(mots, f, &self.prix) {
                if let Some((p, e)) = self.en_euros(mots, f + n) {
                    prix = Some(p.grandeur::<MontantUnitaire>());
                    prix_lus.push(f + n);
                    suite = f + n + e;
                }
            }
            travail.push((i, TravailImprime { rubrique: code, libelle: r.libelle.clone(), unite: r.unite, regle: r.regle(), quantite, nombre, prix }));
            i = suite;
        }
        (travail, prix_lus)
    }

    /// Le travail sans prix ne compte que dans une phrase qui dit un montant brut : « dans un délai de 24 heures » n'est
    /// pas du travail.
    fn sans_le_travail_hors_remuneration(&self, mots: &[Mot], travail: Vec<(usize, TravailImprime)>) -> Vec<(usize, TravailImprime)> {
        travail
            .into_iter()
            .filter(|(i, t)| {
                if t.prix.is_some() {
                    return true;
                }
                let debut = (0..*i).rev().find(|&k| mots[k].ecrit == ".").map_or(0, |k| k + 1);
                let fin = (*i..mots.len()).find(|&k| mots[k].ecrit == ".").unwrap_or(mots.len());
                (debut..fin).any(|k| porte_l_un(mots, k, &self.brut).is_some())
            })
            .collect()
    }

    /// LE BRUT TOTAL : chaque montant en euros que « brut » qualifie, le plus pres avant lui dans sa phrase, et qui n'est
    /// pas un prix ; deux montants distincts n'en font aucun.
    fn brut(&self, mots: &[Mot], prix_lus: &[usize]) -> Option<Montant> {
        let mut lus = Vec::new();
        for i in 0..mots.len() {
            if prix_lus.contains(&i) {
                continue;
            }
            let Some((n, _)) = self.en_euros(mots, i) else { continue };
            let mut qualifie = None;
            for k in (i.saturating_sub(8)..i).rev() {
                if mots[k].ecrit == "." {
                    break;
                }
                if porte_l_un(mots, k, &self.brut).is_some() {
                    qualifie = Some(true);
                    break;
                }
                if porte_l_un(mots, k, &self.net).is_some() {
                    qualifie = Some(false);
                    break;
                }
            }
            if qualifie == Some(true) {
                lus.push(n.grandeur::<Montant>());
            }
        }
        une_seule(lus)
    }
}

/// Une date lue : entiere, ou le seul numero de son jour, que la date qui la suit complete.
enum DateLue {
    Entiere(Jour),
    Partielle(u32),
}
