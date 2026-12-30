use std::collections::BTreeMap;

use serde::Deserialize;

use std::sync::{Arc, OnceLock};

use socle::echec::R;

use crate::fiche::{CaseARemplir, CaseEntreprise, ChampsEntreprise, Lue as _};
use crate::organismes::IdentifiantDOrganisme;

/// `urssaf-dpae-base.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseUrssaf {
    pub quoi: String,
    pub note: String,
    pub organismes: Vec<Organisme>,
    /// L'organisme du territoire de chaque departement (deux chiffres, trois outre-mer, 2A et 2B par 20). La cle est le
    /// departement tel que la table l'ecrit (« 971 », trois chiffres outre-mer), que `DepartementNaissance` ne porte pas.
    par_departement: BTreeMap<String, CodeUrssafDpae>,
}

socle::table_relevee!(BaseUrssaf, "sources/urssaf-table-des-urssaf-20260618.csv");

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Organisme {
    pub code: CodeUrssafDpae,
    pub nom: String,
    pub siret: crate::fiche::Siret,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CodeUrssafDpae(String);

impl CodeUrssafDpae {
    /// Le code `texte`, ou ce qui le refuse.
    pub fn lire(texte: &str) -> R<CodeUrssafDpae> {
        if texte.len() == 3 && texte.bytes().all(|b| b.is_ascii_digit()) {
            Ok(CodeUrssafDpae(texte.to_string()))
        } else {
            Err(socle::refus!("{} n'est pas un code Urssaf de la DPAE : trois chiffres (C_URSSAF, Format 120).", socle::fichiers::repr(texte)))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for CodeUrssafDpae {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CodeUrssafDpae {
    type Error = String;
    fn try_from(texte: String) -> Result<CodeUrssafDpae, String> {
        CodeUrssafDpae::lire(&texte).map_err(|e| e.phrase)
    }
}

impl From<CodeUrssafDpae> for String {
    fn from(c: CodeUrssafDpae) -> String {
        c.0
    }
}

/// La table livree, lue par sa forme.
pub fn base() -> R<Arc<BaseUrssaf>> {
    static CACHE: OnceLock<Arc<BaseUrssaf>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/urssaf-dpae-base.json"), socle::du_logiciel!("La table des Urssaf livrée avec le logiciel ne se lit pas."), Ok)
}

fn saisi(brut: &str) -> R<CodeUrssafDpae> {
    let refus = |phrase: &str| socle::echec::a_la_cle(phrase, "code_urssaf", socle::fichiers::repr(brut));
    let code = CodeUrssafDpae::lire(socle::texte::strip(brut))
        .map_err(|_| refus("Le code Urssaf de la fiche Employeur ne se lit pas. Il se choisit dans la liste ; il est aussi sur les bordereaux Urssaf de la compagnie."))?;
    match base()?.existe(&code) {
        true => Ok(code),
        false => Err(refus("Le code Urssaf de la fiche Employeur n'est pas celui d'un organisme de recouvrement connu : le point de dépôt le refuserait. Le code se lit sur les bordereaux Urssaf de la compagnie.")),
    }
}

pub fn de_l_etablissement(ent: &ChampsEntreprise, vue: &ChampsEntreprise) -> R<CodeUrssafDpae> {
    let siege = vue.nic.dite() == ent.nic_principal();
    if let Some(ecrit) = ent.code_urssaf.portee().filter(|_| siege) {
        return saisi(ecrit);
    }
    let base = base()?;
    vue.code_postal.portee().and_then(|cp| base.du_code_postal(cp)).ok_or_else(|| match siege {
        true => CaseARemplir::de_l_entreprise(CaseEntreprise::CodeUrssaf)
            .refus(socle::echec::Classe::SaisieIncomplete, socle::mots!("L'Urssaf de la compagnie ne se lit pas dans son code postal : il manque son code Urssaf.")),
        false => CaseARemplir::de_l_entreprise(CaseEntreprise::Etablissements)
            .refus(socle::echec::Classe::SaisieIncomplete, socle::mots!("L'Urssaf d'un autre établissement ne se lit pas dans son code postal : corrigez ce code postal.")),
    })
}

pub fn identifiant(ent: &ChampsEntreprise, vue: &ChampsEntreprise) -> R<IdentifiantDOrganisme> {
    let code = de_l_etablissement(ent, vue)?;
    match base()?.organismes.iter().find(|o| o.code == code) {
        Some(o) => IdentifiantDOrganisme::lire(o.siret.as_ref()),
        None => Err(socle::echec::erreur(
            socle::echec::Classe::DefautDuLogiciel,
            format!(socle::du_logiciel!("La table livrée des Urssaf donne à un département le code {}, qu'elle n'a pas."), code),
        )),
    }
}

impl BaseUrssaf {
    pub fn a_le_siret(&self, siret: &str) -> bool {
        self.organismes.iter().any(|o| o.siret.as_ref() as &str == siret)
    }

    /// Ce code est-il celui d'un organisme connu ?
    pub fn existe(&self, code: &CodeUrssafDpae) -> bool {
        self.organismes.iter().any(|o| o.code == *code)
    }

    /// L'organisme du TERRITOIRE de ce departement, s'il est connu. Une suggestion, pas une decision.
    pub fn du_departement(&self, dep: &str) -> Option<CodeUrssafDpae> {
        let d = socle::texte::strip(dep).to_uppercase();
        let lu = |k: &str| self.par_departement.get(k).cloned();
        lu(&d).or_else(|| if d == "2A" || d == "2B" { lu("20") } else { None })
    }

    /// Idem, depuis un code postal francais. L'outre-mer se lit sur TROIS chiffres (97139 -> 971), la metropole sur deux.
    pub fn du_code_postal(&self, cp: &str) -> Option<CodeUrssafDpae> {
        let v: Vec<char> = cp.chars().filter(|c| c.is_ascii_digit()).collect();
        if v.len() < 2 {
            return None;
        }
        let n = if v[0] == '9' && (v[1] == '7' || v[1] == '8') { 3 } else { 2 };
        self.du_departement(&v.iter().take(n).collect::<String>())
    }
}
