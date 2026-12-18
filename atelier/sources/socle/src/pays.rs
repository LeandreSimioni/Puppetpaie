//! La liste des pays qu'une fiche salarie choisit : pays de naissance (`pays_naissance`, `S21.G00.30.015`) et pays de
//! nationalite (`pays_nationalite`, d'ou se deduit `S21.G00.30.013`).
//!
//! LA LISTE est `logiciel/donnees/pays-base.json`, lue dans le Code officiel geographique de l'INSEE au 1er janvier
//! 2026, fichier « Pays et territoires etrangers »
//! (`atelier/reference/sources/insee-cog-pays/insee-cog-pays-territoires-etrangers-20260101.csv`, `LISEZ-MOI.md` a
//! cote) : le nom (LIBCOG), le code ISO 3166 a deux lettres (CODEISO2), le pays de rattachement d'un territoire
//! (CRPAY). Une ligne du COG sans code ISO, ou qui reprend celui d'un Etat, n'est pas dans la liste (`ecartes`).
//!
//! LA NORME (cahier technique DSN 2026.1, p. 173, `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`, l. 297-303) :
//! « Le Code pays de naissance est à déterminer dans la table "Codes Pays" ISO 3166-1-A2 » ; « X [2,2] Table Pays ».
//!
//! LE PAYS DE NAISSANCE (`S21.G00.30.015`) se lit dans LA TABLE « PAYS » DE LA DSN,
//! livree dans `logiciel/donnees/pays-dsn-base.json` : la nomenclature NEODeS de net-entreprises du 24/09/2026
//! (`atelier/reference/sources/dsn-nomenclatures/tables-PAYS-et-PAY-20260924.txt`, `LISEZ-MOI.md` a cote), 274 codes,
//! les 213 du COG et 61 de plus (XK Kosovo, les Etats disparus : SU URSS, YU Yougoslavie, CS Tchecoslovaquie... ; les
//! territoires et les DROM-COM) : un ne au Kosovo se declare.
//! LE PAYS DE NATIONALITE garde la liste du COG : la DSN n'en declare que la codification UE (`30.013`), qui se deduit
//! du pays ou de son pays de rattachement, et la table « Pays » ne dit ni l'un ni l'autre.
//!
//! LA CODIFICATION UE d'un pays se lit dans `droit::nationalite`, sur son code, ou sur celui de son pays de
//! rattachement pour un territoire.

use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use crate::forme::livree;
use crate::echec::R;

/// LE CODE D'UN PAYS : deux lettres capitales, le code ISO 3166-1 alpha-2 (« Le Code pays de naissance est à déterminer
/// dans la table "Codes Pays" ISO 3166-1-A2 », « X [2,2] » : `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`,
/// l. 297-303 ; CODEISO2 du COG). Qu'il soit dans une liste (celle du COG, la table « Pays » de la DSN) se lit dans la
/// liste (`du_code`, `de_la_table_dsn`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct CodePays(String);

/// Un code de la norme : en clair.
impl crate::forme::Citable for CodePays {
    fn citation(&self) -> crate::forme::Citation {
        crate::forme::Citation::en_clair(&self.0)
    }
}

impl CodePays {
    /// Le code `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<CodePays> {
        CodePays::lu(texte).map_err(crate::echec::refus)
    }

    /// Le code `texte`, ou la phrase qui le refuse, en le citant a sa place.
    fn lu(texte: &str) -> Result<CodePays, crate::forme::PhraseQuiCite> {
        if texte.len() == 2 && texte.bytes().all(|b| b.is_ascii_uppercase()) {
            Ok(CodePays(texte.to_string()))
        } else {
            Err(crate::forme::PhraseQuiCite::mots("« ").puis_citee(texte).puis_mots(" » n'est pas un code de pays : deux lettres capitales, le code ISO 3166 (FR, DE, XK…)"))
        }
    }

    /// La France, FR (CODEISO2 du COG).
    pub fn france() -> CodePays {
        CodePays("FR".to_string())
    }

    /// LE TEXTE SAISI `texte` DANS SA FORME, avant d'etre lu : sans ses blancs de bord, en capitales
    /// (`droit::fiche::FormeDeCase::RANGER`, `forme::range_si_saisi`).
    pub fn rangee(texte: &str) -> String {
        crate::texte::en_capitales(texte)
    }

    /// Ce qui refuse `texte` a la saisie, que la porte a deja range sans blancs de bord et en capitales (`rangee`) ;
    /// rien pour un texte vide.
    pub fn faute(texte: &str) -> Option<crate::forme::PhraseQuiCite> {
        if texte.is_empty() {
            return None;
        }
        CodePays::lu(texte).err()
    }
}

impl std::ops::Deref for CodePays {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for CodePays {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CodePays {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for CodePays {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        CodePays::lu(&crate::forme::range_si_saisi(String::deserialize(d)?, CodePays::rangee)).map_err(crate::forme::refus_qui_cite)
    }
}

/// LE PAYS OU RESIDE QUI HABITE HORS DU SYSTEME POSTAL FRANCAIS, que la DSN declare en S21.G00.30.011 : « Nom du pays
/// (territoire d'un état) de résidence du salarié », « Le code pays ne doit pas être renseigné pour les adresses relevant
/// du système postal français » (la France, ses DROM-COM et Monaco), « X [2,2] Table PAY - Code pays hors système postal
/// français » (cahier technique DSN 2026.1, p. 173 : `atelier/reference/norme-dsn/texte/bloc-S21.G00.30.txt`, l. 240-265 ;
/// `chapitre-4-controles.txt`, l. 699-721). La table PAY est la table « Pays » de la DSN sans ces treize territoires
/// (`PaysDsn::ne_a_l_etranger`, `pays-dsn-base.json`) : un code qui n'y est pas ne se lit pas. Une adresse du systeme
/// postal francais a un code postal ; ce pays n'existe que pour une adresse qui n'en a pas.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct PaysHorsDuSystemePostal(CodePays);

impl crate::forme::Citable for PaysHorsDuSystemePostal {
    fn citation(&self) -> crate::forme::Citation {
        self.0.citation()
    }
}

impl PaysHorsDuSystemePostal {
    /// Le pays `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<PaysHorsDuSystemePostal> {
        let code = CodePays::lire(texte)?;
        match de_la_table_dsn(&code)? {
            Some(p) if p.ne_a_l_etranger => Ok(PaysHorsDuSystemePostal(code)),
            Some(_) => Err(crate::refus!(
                "« {} » relève du système postal français (la France, ses départements et collectivités d'outre-mer, Monaco) : une adresse là s'écrit avec son code postal, sans pays",
                texte
            )),
            None => Err(crate::refus!("« {} » n'est pas un pays de la table de la DSN (S21.G00.30.011) : le choisir dans la liste", texte)),
        }
    }

    /// Ce qui refuse `texte` a la saisie, que la porte a deja range (`CodePays::rangee`) ; rien pour un texte vide.
    pub fn faute(texte: &str) -> Option<crate::forme::PhraseQuiCite> {
        if texte.is_empty() {
            return None;
        }
        PaysHorsDuSystemePostal::lire(texte).err().map(|e| e.phrase)
    }

    /// Son code, que la DSN ecrit (S21.G00.30.011).
    pub fn code(&self) -> &CodePays {
        &self.0
    }

    /// Son nom, tel qu'un document l'imprime : celui du COG quand il en a un, le libelle de la table « Pays » sinon.
    pub fn nom(&self) -> R<String> {
        let ligne = de_la_table_dsn(&self.0)?.ok_or_else(|| crate::refus!("« {} » n'est plus dans la table des pays de la DSN livrée avec le logiciel : le signaler au développeur.", self))?;
        Ok(nom_de_naissance(&ligne, &liste()?))
    }
}

impl AsRef<str> for PaysHorsDuSystemePostal {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for PaysHorsDuSystemePostal {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        PaysHorsDuSystemePostal::lire(&crate::forme::range_si_saisi(String::deserialize(d)?, CodePays::rangee)).map_err(|e| serde::de::Error::custom(e))
    }
}

/// Une ligne de la liste : le code ISO, le nom et le nom officiel du COG, le pays de rattachement d'un territoire.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pays {
    pub code: CodePays,
    pub nom: String,
    pub nom_officiel: String,
    /// Le code du COG et son actualite (1 actuel, 4 territoire) : la provenance de la ligne.
    #[serde(rename = "cog")]
    _cog: String,
    #[serde(rename = "actualite")]
    _actualite: String,
    pub rattachement: Option<CodePays>,
}

/// `pays-base.json` : la liste, et les lignes du COG qu'elle ecarte (sans code ISO, ou qui reprennent celui d'un Etat).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct BasePays {
    #[serde(rename = "quoi")]
    _quoi: String,
    #[serde(rename = "note")]
    _note: String,
    pays: Vec<Pays>,
    #[serde(rename = "ecartes")]
    _ecartes: Vec<Ecarte>,
}

/// Une ligne du COG que la liste ecarte, et pourquoi.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ecarte {
    #[serde(rename = "cog")]
    _cog: String,
    #[serde(rename = "nom")]
    _nom: String,
    #[serde(rename = "nom_officiel")]
    _nom_officiel: String,
    #[serde(rename = "pourquoi")]
    _pourquoi: String,
}

/// La liste livree, dans l'ordre du COG.
pub fn liste() -> R<Arc<Vec<Pays>>> {
    static CACHE: OnceLock<Arc<Vec<Pays>>> = OnceLock::new();
    livree(&CACHE, include_str!("../../../../logiciel/donnees/pays-base.json"), "La liste des pays livrée avec le logiciel ne se lit pas : le signaler au développeur.", |b: BasePays| Ok(b.pays))
}

/// Le pays d'un code ISO (casse et blancs ignores), ou `None` s'il n'est pas dans la liste.
pub fn du_code(code: &str) -> R<Option<Pays>> {
    let c = code.trim().to_uppercase();
    Ok(liste()?.iter().find(|p| *p.code == *c).cloned())
}

/// La phrase d'un code qui n'est pas dans la liste. `quoi` : « Le pays de naissance de X ».
pub fn inconnu(quoi: crate::forme::PhraseQuiCite, code: &str) -> crate::forme::PhraseQuiCite {
    quoi.puis(crate::cite!(
        " (« {} ») n'est pas un pays de la liste du logiciel (Code officiel géographique de l'INSEE, codes ISO 3166 à \
         deux lettres) : le choisir dans la liste de la fiche.",
        code.trim()
    ))
}

/// La phrase d'un pays de nationalite qui n'est pas dans la liste : il s'ecrit a part, et la nationalite DSN se choisit
/// (`droit::nationalite::codification_ue`).
pub fn inconnu_nationalite(quoi: crate::forme::PhraseQuiCite, code: &str) -> crate::forme::PhraseQuiCite {
    inconnu(quoi, code).puis_mots(
        " S'il n'y est pas, laisser « Nationalité » vide, l'écrire sous « Avancé » dans « Pays de nationalité absent de \
         la liste », et choisir la nationalité que la DSN déclare.",
    )
}

/// La phrase d'un pays de naissance qui n'est pas dans la table « Pays » de la DSN. `30.015` est obligatoire en DSN
/// mensuelle (`atelier/reference/norme-dsn/texte/tableaux-des-usages.txt` : « O » en nature 01), se lit dans cette table,
/// « CRE-11 : valeurs autorisées » (cahier technique DSN 2026.1, p. 174, `bloc-S21.G00.30.txt`) : un code qu'elle n'a pas
/// serait invente (regle 1).
pub fn inconnu_naissance(quoi: crate::forme::PhraseQuiCite, code: &str) -> crate::forme::PhraseQuiCite {
    quoi.puis(crate::cite!(
        " (« {} ») n'est pas dans la table « Pays » de la DSN, où se lit S21.G00.30.015 (cahier technique DSN 2026.1 \
         p. 174 ; nomenclature de net-entreprises, 274 pays, le Kosovo et les États disparus compris) : le choisir dans \
         la liste de la fiche.",
        code.trim()
    ))
}

/// Une ligne de la table « Pays » de la DSN (`pays-dsn-base.json`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaysDsn {
    pub code: CodePays,
    pub libelle: String,
    /// Le code est aussi dans la table PAY (la meme sans la France, Monaco, les DROM et les COM).
    pub ne_a_l_etranger: bool,
}

/// `pays-dsn-base.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct BasePaysDsn {
    #[serde(rename = "quoi")]
    _quoi: String,
    #[serde(rename = "note")]
    _note: String,
    pays: Vec<PaysDsn>,
}

/// La table « Pays » de la DSN, dans l'ordre de la nomenclature.
pub fn table_dsn() -> R<Arc<Vec<PaysDsn>>> {
    static CACHE: OnceLock<Arc<Vec<PaysDsn>>> = OnceLock::new();
    livree(&CACHE, include_str!("../../../../logiciel/donnees/pays-dsn-base.json"), "La table des pays de la DSN livrée avec le logiciel ne se lit pas : le signaler au développeur.", |b: BasePaysDsn| Ok(b.pays))
}

/// Le pays de naissance d'un code (casse et blancs ignores) : sa ligne de la table « Pays » de la DSN, ou `None`.
pub fn de_la_table_dsn(code: &str) -> R<Option<PaysDsn>> {
    let c = code.trim().to_uppercase();
    Ok(table_dsn()?.iter().find(|p| *p.code == *c).cloned())
}

/// Le nom d'un pays de naissance a l'ecran : celui du COG quand il en a un (accentue, en casse ordinaire), le libelle de
/// la table « Pays » sinon (« KOSOVO », « URSS »), tel quel.
fn nom_de_naissance(p: &PaysDsn, cog: &[Pays]) -> String {
    match cog.iter().find(|c| c.code == p.code) {
        Some(c) => c.nom.clone(),
        None => p.libelle.clone(),
    }
}

/// Un pays de naissance tel que la page le recoit : son code et son nom.
#[derive(Debug, Clone, Serialize)]
pub struct PaysServi {
    pub code: CodePays,
    pub nom: String,
}

/// Ce que la page recoit pour le pays de naissance (`etat.pays_naissance`) : la table « Pays » de la DSN, triee par nom.
pub fn servir_naissance() -> R<Vec<PaysServi>> {
    let cog = liste()?;
    let mut l: Vec<PaysServi> = table_dsn()?.iter().map(|p| PaysServi { code: p.code.clone(), nom: nom_de_naissance(p, &cog) }).collect();
    // La cle se calcule une fois par pays (`sort_by_cached_key`, stable comme `sort_by_key`), pas a chaque comparaison.
    l.sort_by_cached_key(|p| cle_de_nom(&p.nom));
    Ok(l)
}

/// Le code d'un pays de naissance nomme `texte` (le nom du COG, le nom officiel, ou le libelle de la table « Pays » de la
/// DSN), accents et casse ignores ; `None` sinon.
pub fn naissance_du_nom(texte: &str) -> R<Option<CodePays>> {
    if let Some(p) = du_nom(texte)? {
        return Ok(Some(p.code));
    }
    let t = cle_de_nom(texte);
    if t.is_empty() {
        return Ok(None);
    }
    Ok(table_dsn()?.iter().find(|p| cle_de_nom(&p.libelle) == t).map(|p| p.code.clone()))
}

/// Le nom qui sert a trier et a reconnaitre : sans accents, en minuscules, l'apostrophe typographique droite.
pub fn cle_de_nom(nom: &str) -> String {
    crate::texte::sans_accent(&nom.replace('\u{2019}', "'")).to_lowercase().trim().to_string()
}

/// Le pays dont le nom (celui du COG, ou le nom officiel) est `texte`, accents et casse ignores.
pub fn du_nom(texte: &str) -> R<Option<Pays>> {
    let t = cle_de_nom(texte);
    if t.is_empty() {
        return Ok(None);
    }
    Ok(liste()?.iter().find(|p| cle_de_nom(&p.nom) == t || cle_de_nom(&p.nom_officiel) == t).cloned())
}

/// `S21.G00.30.015` du pays de naissance `code` d'une fiche (`qui` : celui qu'elle nomme) : le code, s'il est dans la
/// table « Pays » de la DSN ; un code blanc tel quel.
pub fn de_naissance(code: &str, qui: Option<&crate::texte::NomDePersonne>) -> R<String> {
    if code.trim().is_empty() {
        return Ok(code.to_string());
    }
    match de_la_table_dsn(code)? {
        Some(p) => Ok(p.code.to_string()),
        None => Err(crate::echec::refus(inconnu_naissance(
            match qui {
                Some(qui) => crate::cite!("Le pays de naissance de {}", qui),
                None => crate::forme::PhraseQuiCite::mots("Le pays de naissance de ce salarié"),
            },
            code,
        ))),
    }
}
