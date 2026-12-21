//! LES TAUX DU VERSEMENT MOBILITE D'UNE COMMUNE, lus dans la table de l'Urssaf livree avec le logiciel
//! (`logiciel/donnees/versement-mobilite.csv` : ce qu'une paie peut lire de « Table_Taux_VM_VMA_VMRR », open.urssaf.fr,
//! deposee entiere dans `atelier/reference/sources/versement-mobilite/` et reduite par `pour_les_paies`). Par commune
//! (code INSEE) et par periode : le versement mobilite (CGCT L2333-64, L2531-2), l'additionnel (`taux_vma`) et le
//! regional et rural (`taux_vmr`), en pourcent.
//!
//! Inference (`versement-mobilite/LISEZ-MOI.md`) : la table recense les communes ou un versement est institue ; une
//! commune qu'elle n'a pas n'en doit aucun.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::Taux;

use crate::fiche::CodeInsee;

/// LES TAUX QU'UNE COMMUNE PORTE UN JOUR DONNE (`de_la_commune`) : chacun absent quand la commune n'en a pas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TauxDeLaCommune {
    /// Le versement mobilite (DSN : cotisation 081, CTP 900 et 921).
    pub vm: Option<Taux>,
    /// Le versement mobilite additionnel d'un syndicat mixte (cotisation 082, CTP 901).
    pub vma: Option<Taux>,
    /// Le versement mobilite regional et rural (cotisation 918, CTP 820 et 822).
    pub vmr: Option<Taux>,
}

impl TauxDeLaCommune {
    /// Une commune ou aucun versement n'est institue : la table ne la porte pas, ou aucune de ses periodes ne couvre le
    /// jour (`de_la_commune`).
    pub const AUCUN: TauxDeLaCommune = TauxDeLaCommune { vm: None, vma: None, vmr: None };
}

/// Une periode d'une commune dans la table.
#[derive(Debug, Clone)]
struct Periode {
    debut: Jour,
    fin: Option<Jour>,
    taux: TauxDeLaCommune,
}

type Table = HashMap<String, Vec<Periode>>;

/// La faute d'une table livree qui ne se lit pas : un defaut du logiciel.
fn fautive(detail: &str) -> socle::echec::Echec {
    socle::echec::a_la_cle("La table des taux du versement mobilité livrée avec le logiciel ne se lit pas : le signaler au développeur.", "colonne", detail)
}

fn date(texte: &str) -> R<Option<Jour>> {
    let texte = texte.trim();
    if texte.is_empty() {
        return Ok(None);
    }
    use socle::piece::{format, Zone};
    match Zone::lue(texte, format::Aaaammjj).valeur() {
        Some(jour) => Ok(Some(jour)),
        None => Err(fautive(&format!("date « {} »", texte))),
    }
}

fn taux(texte: &str) -> R<Option<Taux>> {
    let texte = texte.trim();
    if texte.is_empty() {
        return Ok(None);
    }
    socle::grandeurs::lu::en_texte(texte).map(Some).map_err(|_| fautive(&format!("taux « {} »", texte)))
}

/// La table, lue d'un texte a point-virgule : une ligne par commune et par periode.
fn lire(texte: &str) -> R<Table> {
    // Le BOM d'un fichier enregistre par un tableur n'est pas une donnee.
    let texte = texte.strip_prefix('\u{feff}').unwrap_or(texte);
    let mut lignes = texte.lines();
    let entete: Vec<&str> = lignes.next().ok_or_else(|| fautive("la table est vide"))?.split(';').map(str::trim).collect();
    let col = |nom: &str| entete.iter().position(|c| *c == nom).ok_or_else(|| fautive(nom));
    let (c_code, c_debut, c_fin) = (col("code_commune")?, col("date_debut")?, col("date_fin")?);
    let (c_vm, c_vma, c_vmr) = (col("taux_vm")?, col("taux_vma")?, col("taux_vmr")?);
    let mut table = Table::new();
    for ligne in lignes.filter(|l| !l.trim().is_empty()) {
        let r: Vec<&str> = ligne.split(';').collect();
        let v = |c: usize| r.get(c).copied().ok_or_else(|| fautive(entete[c]));
        let debut = date(v(c_debut)?)?.ok_or_else(|| fautive("date_debut vide"))?;
        let periode = Periode { debut, fin: date(v(c_fin)?)?, taux: TauxDeLaCommune { vm: taux(v(c_vm)?)?, vma: taux(v(c_vma)?)?, vmr: taux(v(c_vmr)?)? } };
        table.entry(v(c_code)?.trim().to_string()).or_default().push(periode);
    }
    Ok(table)
}

/// La table, donnee livree rangee dans le programme, lue une fois par processus, quand un versement mobilite se calcule.
fn table() -> R<Arc<Table>> {
    static CACHE: OnceLock<Arc<Table>> = OnceLock::new();
    socle::forme::livree_en_texte(&CACHE, include_str!("../../../../logiciel/donnees/versement-mobilite.csv"), lire)
}

/// LES TAUX DE LA COMMUNE `code` AU JOUR `jour` : ceux de la periode qui le couvre (debut et fin compris ; sans fin, en
/// vigueur). Aucune periode : aucun versement. Deux periodes qui le couvrent : la table se contredit, un defaut du logiciel.
pub fn de_la_commune(code: &CodeInsee, jour: &Jour) -> R<TauxDeLaCommune> {
    let t = table()?;
    let mut couvrent = t.get(code.as_ref()).into_iter().flatten().filter(|p| p.debut <= *jour && p.fin.is_none_or(|f| *jour <= f));
    let Some(p) = couvrent.next() else { return Ok(TauxDeLaCommune::AUCUN) };
    if couvrent.next().is_some() {
        return Err(fautive(&format!("deux périodes de la commune {} couvrent le {}", code, jour.jj_mm_aaaa())));
    }
    Ok(p.taux)
}


/// CE QU'UNE PAIE PEUT LIRE DE LA TABLE DE L'URSSAF (`moteur-atelier reduire-tables`) : les periodes encore en vigueur le
/// jour `depuis` ou apres (sans fin, ou finies ce jour-la ou plus tard), et les seules colonnes que `lire` prend. La table
/// entiere, depuis 1991 et avec le nom, la region et les codes des organismes de chaque commune, reste deposee dans
/// `atelier/reference/sources/versement-mobilite/`. L'ordre des lignes reste.
pub fn pour_les_paies(texte: &str, depuis: &Jour) -> R<String> {
    const GARDEES: [&str; 6] = ["code_commune", "date_debut", "date_fin", "taux_vm", "taux_vma", "taux_vmr"];
    let texte = texte.strip_prefix('\u{feff}').unwrap_or(texte);
    let mut lignes = texte.lines();
    let entete: Vec<&str> = lignes.next().ok_or_else(|| fautive("la table est vide"))?.split(';').map(str::trim).collect();
    let cols: Vec<usize> = GARDEES.iter().map(|nom| entete.iter().position(|c| c == nom).ok_or_else(|| fautive(nom))).collect::<R<_>>()?;
    let mut out = GARDEES.join(";");
    out.push('\n');
    for ligne in lignes.filter(|l| !l.trim().is_empty()) {
        let r: Vec<&str> = ligne.split(';').collect();
        let v = |c: usize| r.get(c).map(|x| x.trim()).ok_or_else(|| fautive(ligne));
        if date(v(cols[2])?)?.is_some_and(|fin| fin < *depuis) {
            continue;
        }
        out.push_str(&cols.iter().map(|c| v(*c)).collect::<R<Vec<_>>>()?.join(";"));
        out.push('\n');
    }
    lire(&out)?;
    Ok(out)
}
