//! UNE DSN DEPOSEE, LUE UNE FOIS, EN SA FORME (`DsnLue`) : son en-tete (l'envoi S10, la declaration S20.G00.05), ses
//! montants en decimal, ses dates en jours, ses blocs tels que la norme les emboite (l'individu S21.G00.30, ses contrats
//! S21.G00.40, leur arret S21.G00.60 et leur fin S21.G00.62, ses versements S21.G00.50, et dans chacun ses remunerations
//! S21.G00.51, leurs activites S21.G00.53, ses bases S21.G00.78). Une seule fonction la lit (`lire`) ; l'import, le depot
//! et son apercu, les organismes simules, le controle des NTT et l'AER d'une fictive la prennent de la. Les DSN d'un
//! dossier se listent par leur contenu (`fichiers`). Lecture seule, sans reseau.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use droit::base_assujettie::BaseAssujettie;
use droit::code_cotisation::CodeCotisation81;
use droit::fiche::{CaseDeFiche, CaseDeclarantDsn, CaseEntreprise, CaseSalarie, NomDeCase, NomDeFiche};
use droit::fiche::{Bic, Civilite, CodeMedecine, CodeNaf, CodeNationalite, CodePostal, Courriel, DepartementNaissance, Iban, Idcc, Nic, Nir, NumeroObjetSpectacle, Sexe, Siren};
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::natures::{DispositifDePolitiquePublique, Fraction, IdentifiantDeDeclaration, ListeDeLaNorme, ModaliteDuTempsDeTravail, MotifDeRecours, MotifDeRupture, NumeroDOrdre, RubriqueDeLaNorme, TypeDActivite, TypeDeRemuneration, UniteDeMesure, VersionDeLaNorme};
use droit::type_taux_pas::TypeDeTauxPas;
use droit::pas::TauxDePas;
use socle::grandeurs::{Cachets, Heures, Jours, Montant, Taux};
use droit::organismes::IdentifiantDOrganisme;
use droit::type_declaration::TypeDeLaDeclaration;
use engagement::importe::Nets;
use engagement::numeros::NumeroContrat;

use crate::identite::{IdentiteDeclaree, NaissanceDeclaree};
use socle::date::{Jour, PeriodeOuverte};
use socle::echec::{erreur, Classe, R};
use socle::fichiers::NomDeFichier;
use socle::mode::Mode;
use socle::mois::{Mois, MoisOuJour};
use socle::pays::CodePays;
use socle::texte::{blanc, lignes_du_texte, texte_latin1};

/// Ce qu'on dit d'un fichier qui ne dit pas le mois qu'il declare (`DsnLue::mois_declare`).
pub const SANS_MOIS: &str = "il ne porte pas de mois principal déclaré (S20.G00.05.005)";

/// Ce que porte une rubrique de SIREN (S10.G00.01.001, S21.G00.06.001, X [9,9]) et de NIC (S21.G00.06.002,
/// S21.G00.11.001, X [5,5]) : `droit::fiche::Siren`, `Nic`.
const SIREN: &str = "un SIREN (9 chiffres)";
const NIC: &str = "un NIC (5 chiffres)";
/// Ce que porte une rubrique d'IDCC (S21.G00.11.022, S21.G00.40.017, X [4,4]) : `droit::fiche::Idcc`.
const IDCC: &str = "un IDCC (4 chiffres)";
/// Ce que portent les rubriques du compte preleve (S21.G00.20.003, .004) : `droit::fiche::Bic`, `Iban`.
const BIC: &str = "un BIC (ISO 9362)";
const IBAN: &str = "un IBAN (ISO 13616) à la clé juste";
/// Ce que porte le courriel d'un contact (S20.G00.07.003) : `droit::fiche::Courriel`.
const COURRIEL: &str = "une adresse de courriel";
/// Ce que porte le numero d'objet d'un contrat (S21.G00.40.050, X [12,12]) : `droit::fiche::NumeroObjetSpectacle`.
const OBJET: &str = "un numéro d'objet (12 lettres ou chiffres)";
/// Ce que porte le numero d'un contrat (S21.G00.40.009, X [5,20]), et ce que le citent les remunerations (51.010) et les
/// bases (78.006) : `engagement::numeros::NumeroContrat`.
const NUMERO: &str = "un numéro de contrat (5 à 20 caractères)";
/// Ce que porte l'identifiant d'un organisme (S21.G00.15.002, S21.G00.20.001, X [2,14]) :
/// `droit::organismes::IdentifiantDOrganisme`.
const ORGANISME: &str = "un identifiant d'organisme (2 à 14 caractères)";
/// Ce que porte le code emploi d'un contrat (S21.G00.40.005, X [2,6]) : `droit::fiche::CodeEmploiFt`.
const CODE_EMPLOI: &str = "un code emploi (2 à 6 caractères)";
/// S21.G00.40.004 : « X [4,4] » (cahier technique DSN 2026.1 p. 183, `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`).
const PCS_ESE: &str = "un code PCS-ESE (4 caractères)";
/// Ce que portent le code APEN et l'APET (S21.G00.06.003, S21.G00.11.002) : `droit::fiche::CodeNaf`.
const NAF: &str = "un code APE";
/// Ce que porte l'identifiant du service de sante au travail (S21.G00.11.025) : `droit::fiche::IdentifiantSpst`.
const SPST: &str = "un identifiant de service de santé au travail (MT01, ou MT suivi de trois chiffres)";
/// Ce que porte un code postal (S21.G00.06.005, S21.G00.11.004, S21.G00.30.009) : `droit::fiche::CodePostal`.
const CODE_POSTAL: &str = "un code postal";
/// Ce que porte le NIR d'un individu (S21.G00.30.001) : `droit::fiche::Nir`.
const NIR: &str = "un NIR";
/// Ce que portent le departement et le pays de naissance (S21.G00.30.014, .015) : `droit::fiche::DepartementNaissance`,
/// `socle::pays::CodePays`.
const DEPARTEMENT: &str = "un département de naissance";
const PAYS: &str = "un code pays";
/// Ce que porte le pays de residence (S21.G00.30.011, table PAY) : `socle::pays::PaysHorsDuSystemePostal`.
const PAYS_DE_RESIDENCE: &str = "un pays hors du système postal français";
/// Ce que porte le code de distribution a l'etranger (S21.G00.30.012, X [1,50]) :
/// `droit::fiche::CodeDeDistributionALEtranger`, apres le pays de residence qu'il suit (S21.G00.30.011).
const CODE_DISTRIBUTION: &str = "un code de distribution à l'étranger, après son pays de résidence";
/// Ce que porte le matricule d'un individu (S21.G00.30.019, X [1,30]) : `droit::fiche::Matricule`.
const MATRICULE: &str = "un matricule (1 à 30 caractères)";
/// Ce que porte le code risque AT/MP d'un contrat (S21.G00.40.040) : `droit::bareme::CodeRisqueAt`.
const CODE_RISQUE: &str = "un code risque AT/MP";
/// Ce que portent le taux du prelevement a la source et son identifiant (S21.G00.50.006, .008) : `droit::pas::TauxDePas`,
/// `droit::pas::IdentifiantDuTauxPas`.
const TAUX_PAS: &str = "un taux de prélèvement à la source";
const IDENTIFIANT_PAS: &str = "un identifiant de taux de prélèvement à la source";

// Les rubriques que la lecture lit (`lire`), nommees par leur structure, leur bloc et leur numero (`S21_40_012` :
// S21.G00.40.012) ; celle d'une liste de la norme se nomme par sa liste (`ListeDeLaNorme::RUBRIQUE`).
const S10_00_001: RubriqueDeLaNorme = droit::rubrique!("S10.G00.00.001");
const S10_01_001: RubriqueDeLaNorme = droit::rubrique!("S10.G00.01.001");
const S10_01_003: RubriqueDeLaNorme = droit::rubrique!("S10.G00.01.003");
const S10_02_001: RubriqueDeLaNorme = droit::rubrique!("S10.G00.02.001");
const S10_02_002: RubriqueDeLaNorme = droit::rubrique!("S10.G00.02.002");
const S20_05_003: RubriqueDeLaNorme = droit::rubrique!("S20.G00.05.003");
const S20_05_004: RubriqueDeLaNorme = droit::rubrique!("S20.G00.05.004");
/// Le mois principal declare, qui place une DSN dans l'historique (`DsnLue::mois`).
pub const S20_05_005: RubriqueDeLaNorme = droit::rubrique!("S20.G00.05.005");
const S20_05_006: RubriqueDeLaNorme = droit::rubrique!("S20.G00.05.006");
const S20_05_007: RubriqueDeLaNorme = droit::rubrique!("S20.G00.05.007");
const S20_07_001: RubriqueDeLaNorme = droit::rubrique!("S20.G00.07.001");
const S20_07_002: RubriqueDeLaNorme = droit::rubrique!("S20.G00.07.002");
const S20_07_003: RubriqueDeLaNorme = droit::rubrique!("S20.G00.07.003");
const S20_07_004: RubriqueDeLaNorme = droit::rubrique!("S20.G00.07.004");
const S21_06_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.06.001");
const S21_06_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.06.002");
const S21_06_003: RubriqueDeLaNorme = droit::rubrique!("S21.G00.06.003");
const S21_06_004: RubriqueDeLaNorme = droit::rubrique!("S21.G00.06.004");
const S21_06_005: RubriqueDeLaNorme = droit::rubrique!("S21.G00.06.005");
const S21_06_006: RubriqueDeLaNorme = droit::rubrique!("S21.G00.06.006");
const S21_11_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.11.001");
const S21_11_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.11.002");
const S21_11_003: RubriqueDeLaNorme = droit::rubrique!("S21.G00.11.003");
const S21_11_004: RubriqueDeLaNorme = droit::rubrique!("S21.G00.11.004");
const S21_11_005: RubriqueDeLaNorme = droit::rubrique!("S21.G00.11.005");
const S21_11_022: RubriqueDeLaNorme = droit::rubrique!("S21.G00.11.022");
const S21_11_025: RubriqueDeLaNorme = droit::rubrique!("S21.G00.11.025");
const S21_15_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.15.001");
const S21_15_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.15.002");
const S21_15_005: RubriqueDeLaNorme = droit::rubrique!("S21.G00.15.005");
const S21_20_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.20.001");
const S21_20_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.20.002");
const S21_20_003: RubriqueDeLaNorme = droit::rubrique!("S21.G00.20.003");
const S21_20_004: RubriqueDeLaNorme = droit::rubrique!("S21.G00.20.004");
const S21_20_005: RubriqueDeLaNorme = droit::rubrique!("S21.G00.20.005");
const S21_30_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.002");
const S21_30_003: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.003");
const S21_30_004: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.004");
const S21_30_005: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.005");
const S21_30_006: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.006");
const S21_30_007: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.007");
const S21_30_008: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.008");
const S21_30_009: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.009");
const S21_30_010: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.010");
const S21_30_011: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.011");
const S21_30_012: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.012");
const S21_30_013: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.013");
const S21_30_014: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.014");
const S21_30_015: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.015");
const S21_30_018: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.018");
const S21_30_019: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.019");
const S21_40_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.001");
const S21_40_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.002");
const S21_40_003: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.003");
const S21_40_004: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.004");
const S21_40_005: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.005");
const S21_40_006: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.006");
const S21_40_007: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.007");
const S21_40_009: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.009");
const S21_40_010: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.010");
const S21_40_012: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.012");
const S21_40_013: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.013");
const S21_40_017: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.017");
const S21_40_022: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.022");
const S21_40_040: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.040");
const S21_40_043: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.043");
const S21_40_049: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.049");
const S21_40_050: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.050");
const S21_50_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.001");
const S21_50_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.002");
const S21_50_004: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.004");
const S21_50_006: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.006");
const S21_50_008: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.008");
const S21_50_009: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.009");
const S21_51_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.001");
const S21_51_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.002");
const S21_51_010: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.010");
const S21_51_011: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.011");
const S21_51_013: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.013");
const S21_53_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.53.002");
const S21_60_002: RubriqueDeLaNorme = droit::rubrique!("S21.G00.60.002");
const S21_62_001: RubriqueDeLaNorme = droit::rubrique!("S21.G00.62.001");
const S21_70_013: RubriqueDeLaNorme = droit::rubrique!("S21.G00.70.013");
const S21_78_004: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.004");
const S21_78_006: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.006");
const S21_81_003: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.003");

// ------------------------------------------------------------------ la forme

/// Le compte qui paie : le BIC et l'IBAN « du compte sur lequel doit etre preleve le montant de l'ordre de reglement »
/// (S21.G00.20.003, .004 ; cahier technique 2026.1, p. 156, `bloc-S21.G00.20.txt`), la `banque` de la fiche Employeur
/// que le moteur y ecrit (`dsn.rs`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Banque {
    pub bic: Bic,
    pub iban: Iban,
}

/// Un versement a un organisme (bloc S21.G00.20) tel que la lecture le garde : l'identifiant de l'organisme (.001),
/// l'entite d'affectation (.002), le BIC et l'IBAN du compte preleve (.003, .004).
struct Bloc20 {
    organisme: Option<IdentifiantDOrganisme>,
    affectation: String,
    bic: Option<Bic>,
    iban: Option<Iban>,
}

/// Un contact chez le declare (S20.G00.07 : « nom et prenom » en une rubrique, .001 ; telephone .002 ; courriel .003 ;
/// type .004 ; cahier technique 2026.1, p. 139, `bloc-S20.G00.07.txt` l. 63-84), tel que la fiche Employeur le porte
/// (`declarant_dsn`). Son courriel se garde tel que la DSN le declare, capitales comprises : la casse de ce qui precede
/// l'arobase est a l'adresse (« The local-part of a mailbox MUST BE treated as case sensitive », RFC 5321, § 2.4 :
/// `ietf/ietf-rfc5321-simple-mail-transfer-protocol-20081001.txt`, l. 869).
#[derive(Clone, Debug, Serialize)]
pub struct Contact {
    pub nom_prenom: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<Courriel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qualite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub civilite: Option<Civilite>,
}

/// CE QUE LA DSN DECLARE DE L'ENTREPRISE, sous les cles de sa fiche (`champs-base.json`) : les blocs 06 (l'entreprise),
/// 11 (l'etablissement) et 40, PAS l'en-tete S10.G00.01, qui est l'EMETTEUR de l'envoi -- « dans le cas d'un tiers
/// declarant ou d'un concentrateur, c'est l'identifiant SIREN de ce tiers qui doit figurer ici » (cahier technique
/// 2026.1, p. 130, `atelier/reference/norme-dsn/texte/bloc-S10.G00.01.txt`) : un cabinet qui depose y met son nom et son
/// adresse. Le Siren et l'APEN se lisent en S21.G00.06 (p. 141-142, `bloc-S21.G00.06.txt`) ; le NIC, l'adresse et l'APET
/// de l'etablissement, en S21.G00.11 (p. 144-145, `bloc-S21.G00.11.txt`) -- la fiche ne porte qu'un etablissement, celui
/// de son NIC, que le moteur declare en 06.002 et en 11.001 (`dsn.rs`) ; l'adresse du siege (06.004-006) et son NIC
/// (06.002) ne servent qu'a defaut. La DSN ne declare pas la raison sociale de l'entreprise : celle de l'emetteur
/// (S10.G00.01.003) n'est reprise que si l'emetteur EST l'entreprise (meme Siren en S10.G00.01.001 et en S21.G00.06.001)
/// -- une inference : la norme ne dit pas que l'entreprise qui depose elle-meme y met son nom, mais l'emetteur « ayant
/// elabore le present envoi » est alors elle. L'IDCC de la fiche est la convention principale de l'etablissement
/// (S21.G00.11.022, p. 147, `bloc-S21.G00.11.txt`), qui vient avant tout contrat dans le fichier ; l'IDCC d'un contrat
/// (S21.G00.40.017) n'en tient lieu qu'a defaut : il en differe pour la 1734 (`droit::minima::idcc_du_contrat`). Le code
/// convention DSN de la fiche, le moteur le tire de l'IDCC (`routes::fiches::deriver`).
#[derive(Clone, Debug, Default, Serialize)]
pub struct EntrepriseDeclaree {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub siren: Option<Siren>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub naf: Option<CodeNaf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nic: Option<Nic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adresse: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_postal: Option<CodePostal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commune: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idcc: Option<Idcc>,
    /// La DSN declare « 97 puis le numero d'adherent » (S21.G00.40.022, `conges_spectacles::code_dsn`) : la fiche ne
    /// garde que le numero d'adherent, et seulement s'il a la forme que dit la fiche d'Audiens. La cle est
    /// `documents::conges_spectacles::CLE_ADHERENT`.
    #[serde(rename = "congesspectacles_adherent", skip_serializing_if = "Option::is_none")]
    pub adherent_conges_spectacles: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raison_sociale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banque: Option<Banque>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub france_travail_dossier_recouvrement: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declarant_dsn: Option<Contact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub medecine_travail: Option<CodeMedecine>,
    /// La licence du premier contrat (S21.G00.40.049) : la fiche la date (`LectureDsn::licences` du moteur).
    #[serde(skip)]
    pub licence: Option<String>,
}

/// Ce que l'emploi d'un contrat (bloc S21.G00.40) dit du salarie, sous les cles de sa fiche.
#[derive(Clone, Debug, Default, Serialize)]
pub struct EmploiDeclare {
    /// S21.G00.40.002.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statut_conventionnel: Option<droit::fiche::StatutConventionnel>,
    /// S21.G00.40.003.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statut_categoriel_rc: Option<droit::fiche::StatutCategorielRc>,
    /// S21.G00.40.004.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pcs_ese: Option<droit::fiche::CodePcsEse>,
    /// S21.G00.40.005.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_emploi_ft: Option<droit::fiche::CodeEmploiFt>,
    /// S21.G00.40.006.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emploi: Option<String>,
}

impl EmploiDeclare {
    /// Une valeur que la NATURE du contrat fixe (`contrats-base.json`, `codes` : « 999SPT » en 40.005 pour tout permanent,
    /// CCH-18 du bloc 40) ne dit rien du salarie : elle ne passe pas dans sa fiche. `999SPT` n'est pas un metier, et une
    /// DSN de PuppetPaie reimportee le donnerait comme `code_emploi_ft` d'un permanent.
    pub fn du_salarie(&self) -> R<EmploiDeclare> {
        let natures = droit::natures::natures()?;
        fn garder<T: AsRef<str> + Clone>(natures: &[std::sync::Arc<droit::natures::Nature>], rubrique: RubriqueDeLaNorme, v: &Option<T>) -> Option<T> {
            v.clone().filter(|v| !natures.iter().any(|nat| nat.code(rubrique).as_deref() == Some(v.as_ref())))
        }
        Ok(EmploiDeclare {
            statut_conventionnel: garder(&natures, S21_40_002, &self.statut_conventionnel),
            statut_categoriel_rc: garder(&natures, S21_40_003, &self.statut_categoriel_rc),
            pcs_ese: garder(&natures, S21_40_004, &self.pcs_ese),
            code_emploi_ft: garder(&natures, S21_40_005, &self.code_emploi_ft),
            emploi: garder(&natures, S21_40_006, &self.emploi),
        })
    }

    /// CE QUE CET EMPLOI DIT, en emploi ecrit (`droit::emplois::EmploiEcrit`) : ses cinq champs tels qu'ils sont
    /// declares ; le bloc 40 ne dit pas le statut d'artiste ou de technicien, qui reste vide. Rien s'il ne dit rien.
    pub fn ecrit(&self) -> Option<droit::emplois::EmploiEcrit> {
        let EmploiDeclare { statut_conventionnel, statut_categoriel_rc, pcs_ese, code_emploi_ft, emploi } = self.clone();
        Some(droit::emplois::EmploiEcrit { emploi, pcs_ese, code_emploi_ft, statut: None, statut_conventionnel, statut_categoriel_rc })
            .filter(|e| *e != droit::emplois::EmploiEcrit::default())
    }
}

/// UN INDIVIDU (bloc S21.G00.30), sous les cles de la fiche salarie. Le sexe (30.005, « 01 - masculin », « 02 -
/// féminin ») devient le « 1 » ou « 2 » de la fiche (`sexe_de_la_fiche`) : la norme ne le fait porter que s'il differe
/// de celui du NIR ou si le NIR manque (cahier technique 2026.1, p. 171, `atelier/reference/norme-dsn/texte/
/// bloc-S21.G00.30.txt`, l. 154-163). Le nom d'usage (30.003, meme bloc, l. 138-144) va a la case `nom_usage`. La date
/// de naissance n'est pas un jour : la norme admet un jour ou un
/// mois inconnu (« 00MMAAAA ou 99MMAAAA », « JJ00AAAA ou JJ99AAAA », p. 172, l. 175-177) ; elle passe a la fiche en
/// AAAA-MM-JJ, que la fiche controle. Son identite (30.001, .002, .004, .006, .020) passe a la fiche par la porte qui la
/// propose (`import::dsn_aem::SalarieDeclare::fiche`).
#[derive(Clone, Debug, Serialize)]
pub struct IndividuDeclare {
    /// Le NIR (30.001, absent quand l'individu commence a son nom ou que la DSN l'ecrit hors de sa forme :
    /// `Nir::d_une_piece`), le nom (.002), les prenoms (.004), la date de naissance (.006), le NTT (.020).
    #[serde(skip)]
    pub identite: IdentiteDeclaree,
    /// .003, le nom d'usage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nom_usage: Option<String>,
    /// .005.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sexe: Option<Sexe>,
    /// .007.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lieu_naissance: Option<String>,
    /// .008.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adresse: Option<String>,
    /// .009.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_postal: Option<CodePostal>,
    /// .010.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commune: Option<String>,
    /// .011 et .012 : le pays d'une adresse hors du systeme postal francais, et son code de distribution. La DSN ne dit
    /// pas le domicile fiscal : la case reste non cochee.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub residence_a_l_etranger: Option<droit::fiche::ResidenceALEtranger>,
    /// .013.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_nationalite_dsn: Option<CodeNationalite>,
    /// .014.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departement_naissance: Option<DepartementNaissance>,
    /// .015.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pays_naissance: Option<CodePays>,
    /// .018.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<Courriel>,
    /// .019.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_salarie: Option<droit::fiche::Matricule>,
}

/// Un contrat (bloc S21.G00.40) de l'individu qui le precede, son arret (bloc S21.G00.60) et sa fin (bloc S21.G00.62)
/// s'il les declare.
#[derive(Clone, Debug)]
pub struct ContratDeclare {
    pub nir: Option<Nir>,
    /// Le rang de son individu dans `DsnLue::individus` : un individu sans NIR n'a que lui.
    pub individu: usize,
    /// .001 et .010 : ses dates (un CDI n'a pas de fin).
    pub periode: PeriodeOuverte,
    pub emploi: EmploiDeclare,
    /// .007, la nature du contrat.
    pub nature_dsn: Option<String>,
    /// .008, le dispositif de politique publique.
    pub dispositif: Option<DispositifDePolitiquePublique>,
    /// .009.
    pub numero: Option<NumeroContrat>,
    /// .011, l'unite de la quotite ; .012, la quotite de reference de la categorie ; .013, celle du contrat, dans
    /// l'unite de .011 ; .014, la modalite du temps de travail.
    unite_quotite: Option<droit::natures::UniteDeQuotite>,
    pub quotite_reference: Option<droit::natures::QuotiteDuContrat>,
    pub quotite: Option<droit::natures::QuotiteDuContrat>,
    pub modalite: Option<droit::natures::ModaliteDuTempsDeTravail>,
    /// .017, la convention du contrat.
    pub idcc: Option<Idcc>,
    /// .021, le motif de recours.
    pub motif_recours: Option<droit::natures::MotifDeRecours>,
    /// .022, la caisse de conges payes, telle que la DSN l'ecrit.
    pub caisse_conges: Option<String>,
    /// .040 et .043 : le code risque et le taux AT/MP (`bloc-S21.G00.40.txt` l. 1224-1315).
    pub code_risque: Option<droit::bareme::CodeRisqueAt>,
    pub taux_at: Option<Taux>,
    /// .049, la licence.
    pub licence: Option<String>,
    /// .050, le numero d'objet spectacle.
    pub objet: Option<NumeroObjetSpectacle>,
    /// S21.G00.60.002 : le dernier jour travaille avant l'arret que la DSN declare.
    pub dernier_jour_travaille: Option<Jour>,
    /// S21.G00.62.001 et .002 : la fin que la DSN declare, et son motif.
    pub fin_declaree: Option<Jour>,
    pub motif_fin: Option<droit::natures::MotifDeRupture>,
    /// S21.G00.62.017 : la modalite de declaration de la fin d'un contrat d'usage (le circuit derogatoire, ou non).
    pub modalite_fin: Option<droit::natures::ModaliteDeDeclarationDeFin>,
}

/// Une activite (bloc S21.G00.53) de la remuneration qui la precede : son type (.001), sa mesure (.002, lue dans la
/// grandeur que son unite dit : `MesureDActivite::lue`), son unite (.003).
#[derive(Clone, Debug, Default)]
pub struct Activite {
    pub genre: Option<TypeDActivite>,
    pub mesure: Option<crate::dsn::MesureDActivite>,
    pub unite: Option<UniteDeMesure>,
}

/// UNE REMUNERATION (bloc S21.G00.51), « contrepartie de l'activite de l'individu dans le cadre du contrat »
/// (`norme-dsn/texte/bloc-S21.G00.51.txt` l. 22) : sa periode de paie (.001 et .002, « date de debut [de fin] de
/// periode a laquelle la remuneration est rattachee », l. 38-44), LE CONTRAT QU'ELLE PAIE (.010, « identique a la
/// valeur renseignee dans une rubrique Numéro du contrat - S21.G00.40.009 », CCH-11, l. 91-98), son type (.011), son
/// montant (.013), ses activites.
#[derive(Clone, Debug, Default)]
pub struct Remuneration {
    pub debut: Option<Jour>,
    pub fin: Option<Jour>,
    pub contrat: Option<NumeroContrat>,
    pub genre: Option<TypeDeRemuneration>,
    pub montant: Option<Montant>,
    pub activites: Vec<Activite>,
}

impl Remuneration {
    /// Celle d'une periode anterieure au mois principal declare (S20.G00.05.005) est le rappel d'une paie deja declaree
    /// (chapitre 2, §2.1.3.6, `norme-dsn/texte/chapitre-2-principes-de-constitution.txt` l. 607-616), pas la paie du mois.
    pub fn rappel(&self, mois: Mois) -> bool {
        self.debut.is_some_and(|d| d < mois.premier_jour())
    }
}

/// UN VERSEMENT (bloc 50) et ce qui s'y rattache. Ses montants sont ceux du VERSEMENT, pas d'un contrat : le bloc 50 n'a
/// pas de numero de contrat, seules ses remunerations en portent un (S21.G00.51.010), et ses bases (bloc 78) ne le
/// portent que « dans le cas de la declaration de plusieurs blocs Contrat » (S21.G00.78.006, `bloc-S21.G00.79.txt`
/// l. 9-14). 50.004 est le montant net verse de la norme (la remuneration nette fiscale moins CSG/CRDS non deductible et
/// sante patronale, p. 244), pas le net a payer. Le taux du prelevement a la source, son type et son identifiant (50.006
/// a 50.008) se lisent avec lui.
#[derive(Clone, Debug)]
pub struct VersementLu {
    pub nir: Option<Nir>,
    /// Le rang de son individu dans `DsnLue::individus` : un individu sans NIR n'a que lui.
    pub individu: usize,
    /// .001.
    pub verse_le: Option<Jour>,
    /// .002 a .009.
    pub nets: Nets,
    pub remunerations: Vec<Remuneration>,
    /// LES BASES ASSUJETTIES QUE LA DSN DECLARE (bloc 78 ; `norme-dsn/texte/bloc-S21.G00.78.txt`), dans l'ordre.
    pub bases: Vec<BaseLue>,
    /// Une valeur de ses remunerations, activites, bases ou cotisations (blocs 51, 53, 78, 81) ne se lit pas
    /// (`NonLue`) : ce que ses sommes diraient serait faux, et rien ne s'en compte (`DsnLue::mesures`, `paies`).
    sommes_non_lues: bool,
}

/// Une base assujettie (bloc S21.G00.78) : son code (.001), son montant (.004), et le contrat qu'elle nomme (.006, « dans
/// le cas de la declaration de plusieurs blocs Contrat », `bloc-S21.G00.79.txt` l. 9-14 ; « dans le cas de la declaration
/// d'un contrat unique, cette rubrique n'est pas a renseigner »).
#[derive(Clone, Debug)]
pub struct BaseLue {
    pub code: BaseAssujettie,
    pub montant: Montant,
    pub contrat: Option<NumeroContrat>,
    /// L'ASSIETTE DE LA TAXE D'APPRENTISSAGE QUE LA BASE PORTE : la somme des « montant d'assiette » (81.003) de ses
    /// cotisations individuelles « 130 - Part principale de la taxe d'apprentissage » (81.001), que l'Urssaf demande
    /// « pour une cotisation » (`norme-dsn/texte/bloc-S21.G00.81.txt` l. 286 et 406-434). `None` : elle n'en porte pas.
    pub taxe_apprentissage: Option<Montant>,
}

impl Contact {
    /// Un contact a son nom (S20.G00.07.001), le reste dit par les rubriques qui le suivent.
    fn nomme(nom_prenom: String) -> Contact {
        Contact { nom_prenom, tel: None, email: None, qualite: None, civilite: None }
    }
}

impl Adhesion {
    /// Une adhesion a sa reference (S21.G00.15.001), le reste dit par les rubriques qui la suivent.
    fn de(libelle: String) -> Adhesion {
        Adhesion { libelle, organisme: None, reference: None }
    }
}

impl IndividuDeclare {
    /// Un individu a son NIR (S21.G00.30.001), aucun quand il commence a son nom ; le reste dit par les rubriques qui le
    /// suivent.
    fn de(nir: Option<Nir>) -> IndividuDeclare {
        IndividuDeclare {
            identite: IdentiteDeclaree { nir, ..IdentiteDeclaree::default() },
            nom_usage: None,
            sexe: None,
            lieu_naissance: None,
            adresse: None,
            code_postal: None,
            commune: None,
            residence_a_l_etranger: None,
            code_nationalite_dsn: None,
            departement_naissance: None,
            pays_naissance: None,
            email: None,
            code_salarie: None,
        }
    }
}

impl ContratDeclare {
    /// Un contrat de l'individu `individu` a ses dates (S21.G00.40.001 l'ouvre ; .010, sa fin, vient apres), le reste
    /// dit par les rubriques qui le suivent.
    fn de(nir: Option<Nir>, individu: usize, periode: PeriodeOuverte) -> ContratDeclare {
        ContratDeclare {
            nir,
            individu,
            periode,
            emploi: EmploiDeclare::default(),
            nature_dsn: None,
            dispositif: None,
            numero: None,
            unite_quotite: None,
            quotite_reference: None,
            quotite: None,
            modalite: None,
            idcc: None,
            motif_recours: None,
            caisse_conges: None,
            code_risque: None,
            taux_at: None,
            licence: None,
            objet: None,
            dernier_jour_travaille: None,
            fin_declaree: None,
            motif_fin: None,
            modalite_fin: None,
        }
    }
}

impl VersementLu {
    /// Un versement de l'individu a sa date (S21.G00.50.001), le reste dit par les rubriques qui le suivent.
    fn de(nir: Option<Nir>, individu: usize, verse_le: Option<Jour>) -> VersementLu {
        VersementLu {
            nir,
            individu,
            verse_le,
            nets: Nets::default(),
            remunerations: Vec::new(),
            bases: Vec::new(),
            sommes_non_lues: false,
        }
    }
    /// Les contrats que ses remunerations paient (S21.G00.51.010), dans l'ordre ou ils paraissent.
    pub fn contrats(&self) -> Vec<&NumeroContrat> {
        let mut v: Vec<&NumeroContrat> = Vec::new();
        for n in self.remunerations.iter().filter_map(|r| r.contrat.as_ref()) {
            if !v.contains(&n) {
                v.push(n);
            }
        }
        v
    }
}

/// CE QUE LA DSN ATTRIBUE A UN CONTRAT POUR LE MOIS, de tout ce que ses versements portent : ce que la norme rattache au
/// contrat par son numero -- ses remunerations et leurs activites (S21.G00.51.010, CCH-11, `bloc-S21.G00.51.txt`
/// l. 91-98 : `mesures`), ses bases (S21.G00.78.006, `bloc-S21.G00.79.txt` l. 9-14) -- et, quand un seul versement le
/// paie et ne paie que lui, ce que ce versement porte sans le nommer : ses nets, son prelevement (`nets`) et ses bases sans
/// 78.006. Un versement de plusieurs contrats n'attribue a aucun ses nets ni ses bases sans numero : rien ne se repartit.
#[derive(Clone, Debug)]
pub struct PaieDuContrat {
    pub nir: Option<Nir>,
    /// Le rang de son individu dans `DsnLue::individus` : deux individus sans NIR ne se fondent pas.
    pub individu: usize,
    /// Le contrat (S21.G00.51.010).
    pub numero: NumeroContrat,
    /// Le jour du dernier versement qui le paie (S21.G00.50.001).
    pub verse_le: Option<Jour>,
    pub mesures: Mesures,
    /// Ses bases, par code (78.001), sommees.
    pub bases: BTreeMap<BaseAssujettie, Montant>,
    /// L'assiette de sa taxe d'apprentissage, celle de ses bases (`BaseLue::taxe_apprentissage`), sommee ; `None` :
    /// aucune de ses bases n'en porte.
    pub taxe_apprentissage: Option<Montant>,
    pub nets: Option<Nets>,
    /// Les autres contrats que ses versements paient (vide : ils ne paient que lui).
    pub avec: Vec<NumeroContrat>,
}

/// Une adhesion prevoyance (S21.G00.15 : la reference .001, l'organisme .002, la reference de l'adhesion .005).
#[derive(Clone, Debug)]
pub struct Adhesion {
    pub libelle: String,
    pub organisme: Option<IdentifiantDOrganisme>,
    pub reference: Option<String>,
}

/// Ce qu'un contrat declare pour des periodes de paie : son brut (51 de type 001, « remuneration brute non plafonnee » ;
/// `None` : aucun), ses lignes de salaire de base (51 de type 010, « la remuneration brute habituelle du salarie »,
/// `bloc-S21.G00.51.txt` : le salaire du contrat d'un permanent ; `salaire_habituel_du_mois`) et son activite (53 de
/// type 01).
#[derive(Clone, Debug)]
pub struct Mesures {
    pub brut: Option<Montant>,
    /// Les remunerations de type 010 qui disent leur montant, chacune avec sa periode (51.001, .002).
    salaires_de_base: Vec<Remuneration>,
    pub jours: Jours,
    pub cachets: Cachets,
    pub heures: Heures,
    pub remunere: bool,
}

impl Mesures {
    /// LE SALAIRE HABITUEL DU CONTRAT, D'UN MOIS QUE SA PAIE COUVRE ENTIER : le montant de sa ligne de salaire de base
    /// (51 de type 010), quand il n'en a qu'une et que sa periode (51.001, .002) est le mois `mois` entier. Les elements
    /// du bloc Remuneration « sont declares par periode elementaire de paie », sous-partie de la periode de paie qu'un
    /// changement des parametres du calcul decoupe, et une paie infra-mensuelle en a plusieurs dans le mois
    /// (`norme-dsn/texte/chapitre-2-principes-de-constitution.txt` l. 500-512, § 2.1.3.3 l. 543-546) : plusieurs lignes
    /// 010 sont chacune le salaire d'une partie du mois, et une ligne d'une partie du mois (une embauche, un depart)
    /// n'est que la part qu'elle paie. Ni l'une ni l'autre ne dit le salaire mensuel du contrat : `None`.
    pub fn salaire_habituel_du_mois(&self, mois: Mois) -> Option<Montant> {
        match self.salaires_de_base.as_slice() {
            [r] if r.debut == Some(mois.premier_jour()) && r.fin == Some(mois.dernier_jour()) => r.montant,
            _ => None,
        }
    }
}

/// CE QUE DECLARE UNE DSN DEPOSEE.
#[derive(Clone, Debug)]
pub struct DsnLue {
    /// Le logiciel qui l'a ecrite (S10.G00.00.001), la nature de l'envoi (.005 : `01` test, `02` reel).
    pub logiciel: Option<String>,
    pub nature_envoi: Option<Mode>,
    /// Le Siren de l'emetteur (S10.G00.01.001) : celui du cabinet quand un tiers depose (`EntrepriseDeclaree`).
    pub emetteur: Option<Siren>,
    /// La nature de la declaration (S20.G00.05.001 : `01` mensuelle, un signalement sinon).
    pub nature_declaration: Option<NatureDeLaDeclaration>,
    /// Le mois principal declare (S20.G00.05.005) ; un signalement n'en declare pas.
    pub mois: Option<Mois>,
    /// Le type, la fraction et le numero d'ordre de la declaration (S20.G00.05.002, .003, .004), et l'identifiant de
    /// celle qu'elle remplace (.006) ; une valeur hors de sa forme laisse la case vide.
    pub type_declaration: Option<TypeDeLaDeclaration>,
    pub fraction: Option<Fraction>,
    pub ordre: Option<NumeroDOrdre>,
    pub remplace: Option<IdentifiantDeDeclaration>,
    /// Le jour de constitution de l'envoi (S20.G00.05.007).
    pub depot: Option<Jour>,
    /// Le nom du fichier lu ; aucun pour une DSN lue de ses seuls octets.
    pub fichier: Option<NomDeFichier>,
    /// Les lignes du fichier.
    pub lignes: usize,
    /// Le montant de chaque versement a un organisme (S21.G00.20.005), dans l'ordre.
    pub versements_organismes: Vec<Montant>,
    pub entreprise: EntrepriseDeclaree,
    pub individus: Vec<IndividuDeclare>,
    pub contrats: Vec<ContratDeclare>,
    pub versements: Vec<VersementLu>,
    /// Les etablissements declares (S21.G00.11.001) et le NIC du siege (S21.G00.06.002).
    pub etablissements: Vec<Nic>,
    pub nic_siege: Option<Nic>,
    pub adhesions: Vec<Adhesion>,
    /// Les references d'adhesion auxquelles un contrat se rattache (S21.G00.70.013).
    pub rattachements: Vec<String>,
    /// Chaque rubrique lue et la valeur qu'elle declare (`declare`).
    rubriques: BTreeSet<(RubriqueDeLaNorme, String)>,
    /// Ce que la DSN porte et qui ne se lit pas, dans l'ordre du fichier (`NonLue`) : chaque case qui en reste vide.
    pub non_lues: Vec<NonLue>,
}

/// La nature d'une DSN mensuelle (S20.G00.05.001).
pub const MENSUELLE: NatureDeLaDeclaration = NatureDeLaDeclaration::Mensuelle;

impl DsnLue {
    pub fn est_signalement(&self) -> bool {
        self.nature_declaration.is_some_and(NatureDeLaDeclaration::signalement_envoye)
    }

    /// L'etablissement declare (le premier S21.G00.11.001).
    pub fn etablissement(&self) -> Option<&droit::fiche::Nic> {
        self.etablissements.first()
    }

    /// Le jour de l'evenement d'un signalement : l'arret par son dernier jour travaille (S21.G00.60.002), la fin de
    /// contrat par sa date de fin (S21.G00.62.001), l'amorcage par le debut du contrat (S21.G00.40.001), un amorcage de
    /// changement de logiciel (nature 08, sans aucun de ces jours) par sa constitution.
    pub fn evenement(&self) -> Option<Jour> {
        let premier = |f: fn(&ContratDeclare) -> Option<Jour>| self.contrats.iter().find_map(f);
        premier(|c| c.dernier_jour_travaille)
            .or_else(|| premier(|c| c.fin_declaree))
            .or_else(|| self.contrats.first().map(|c| c.periode.debut()))
            .or_else(|| self.depot.filter(|_| self.nature_declaration == Some(crate::amorcage::NATURE)))
    }

    /// LE MOIS QUE LE FICHIER DECLARE (S20.G00.05.005) ; un signalement se date par son evenement, et se range dans le
    /// mois de ce jour ; `None` s'il ne le dit pas (`SANS_MOIS`).
    pub fn mois_declare(&self) -> Option<Mois> {
        match (self.mois, self.evenement()) {
            (Some(m), _) => Some(m),
            (None, Some(j)) if self.est_signalement() => Some(Mois::du_jour(&j)),
            _ => None,
        }
    }

    /// Ce qu'on fait recopier pour prouver qu'on a regarde : le jour de l'evenement d'un signalement (`AAAA-MM-JJ`), le
    /// mois sinon. Un fichier qui ne dit ni l'un ni l'autre refuse : il n'y a rien a recopier.
    pub fn confirmation_attendue(&self) -> R<MoisOuJour> {
        let refuse = |phrase: &str| erreur(Classe::Refuse, phrase);
        if self.est_signalement() {
            self.evenement().map(MoisOuJour::Jour).ok_or_else(|| refuse("Le signalement ne porte pas le jour de son événement : il n'y a rien à confirmer."))
        } else {
            self.mois_declare().map(MoisOuJour::Mois).ok_or_else(|| refuse(SANS_MOIS))
        }
    }

    /// Les versements dont le prelevement a la source est declare (S21.G00.50.007), et ceux preleves sur la grille (un
    /// type autre que `01`, le taux transmis par la DGFiP).
    pub fn pas_versements(&self) -> usize {
        self.versements.iter().filter(|v| v.nets.type_pas.is_some()).count()
    }

    pub fn pas_bareme(&self) -> usize {
        self.versements.iter().filter(|v| v.nets.type_pas.is_some_and(|t| !t.transmis())).count()
    }

    /// LES CONTRATS DE L'INDIVIDU de rang `individu` dans `individus` : dans une DSN, un individu est son bloc
    /// (S21.G00.30), et ce qui le suit est a lui ; deux individus sans NIR ne se fondent pas (deux pieces justes ne
    /// s'effacent jamais l'une l'autre).
    pub fn contrats_de(&self, individu: usize) -> impl Iterator<Item = &ContratDeclare> + '_ {
        self.contrats.iter().filter(move |c| c.individu == individu)
    }

    /// Les versements de l'individu de rang `individu` (`contrats_de`).
    pub fn versements_de(&self, individu: usize) -> impl Iterator<Item = &VersementLu> + '_ {
        self.versements.iter().filter(move |v| v.individu == individu)
    }

    /// LE RANG, DANS CETTE DSN, DE L'INDIVIDU qu'une autre piece identifie (`IdentiteDeclaree::identifiant` : son NIR, a
    /// defaut son NTT) ; aucun s'il n'y est pas. Un individu sans l'un ni l'autre ne se retrouve d'une DSN a l'autre.
    pub fn rang_de(&self, identifiant: &crate::ntt::IdentifiantDIndividu) -> Option<usize> {
        self.individus.iter().position(|i| i.identite.identifiant().as_ref() == Some(identifiant))
    }

    /// CE QUE LE CONTRAT `numero` DE L'INDIVIDU de rang `individu` DECLARE, pour le mois (`rappel` faux) ou en rappel d'un mois deja
    /// declare : ses remunerations (S21.G00.51.010 le nomme) dans tous ses versements, le brut de type 001, les lignes de
    /// salaire de base de type 010, et le travail remunere (S21.G00.53 de type 01 : en heures, unites 10 et 35 ; en
    /// jours, 12 ; en cachets, 36, 37 et 39 : « le nombre de cachets sous un bloc "Activité - S21.G00.53" avec les valeurs
    /// "36 - cachets groupés", "37- cachets isolés" ou "39 - cachet" »,
    /// `norme-dsn/netentreprises-fiche-intermittents-contrat-remunerations-20251113.txt`, « Point d'attention »).
    /// Un versement de l'individu dont une somme ne se lit pas (`VersementLu::sommes_non_lues`) : rien ne se compte, le
    /// brut reste vide (une remuneration non lue, ou que sa rubrique 51.010 n'attribue plus, en manquerait).
    pub fn mesures(&self, individu: usize, numero: &NumeroContrat, rappel: bool) -> Mesures {
        // Les sommes du contrat, a zero avant sa premiere remuneration.
        let mut m = Mesures { brut: None, salaires_de_base: Vec::new(), jours: Jours::ZERO, cachets: Cachets::ZERO, heures: Heures::ZERO, remunere: false };
        if self.sommes_non_lues(individu) {
            return m;
        }
        for r in self.versements_de(individu).flat_map(|v| v.remunerations.iter()) {
            if r.contrat.as_ref() != Some(numero) || self.mois.is_some_and(|m| r.rappel(m)) != rappel {
                continue;
            }
            if let Some(montant) = r.montant {
                m.remunere = true;
                match r.genre {
                    Some(TypeDeRemuneration::Brute) => m.brut = Some(m.brut.into_iter().sum::<Montant>() + montant),
                    Some(TypeDeRemuneration::SalaireDeBase) => m.salaires_de_base.push(r.clone()),
                    _ => {}
                }
            }
            // Une activite sans mesure (53.002) ne compte rien.
            for (a, mesure) in r.activites.iter().filter(|a| a.genre == Some(TypeDActivite::TravailRemunere)).filter_map(|a| a.mesure.map(|m| (a, m))) {
                use crate::dsn::MesureDActivite as M;
                match (a.unite, mesure) {
                    (Some(UniteDeMesure::Heure | UniteDeMesure::HeuresIntermittents), M::Heures(h)) => m.heures += h,
                    (Some(UniteDeMesure::Journee), M::Jours(j)) => m.jours += j,
                    (Some(UniteDeMesure::CachetsGroupes | UniteDeMesure::CachetsIsoles | UniteDeMesure::Cachet), M::Cachets(c)) => m.cachets += c,
                    _ => {}
                }
            }
        }
        m
    }

    /// LES PAIES DU MOIS QUE LA DSN DECLARE, une par contrat qu'un versement paie (S21.G00.51.010), dans l'ordre ou
    /// elles paraissent, chacune avec ce que la DSN lui attribue (`PaieDuContrat`).
    pub fn paies(&self) -> Vec<PaieDuContrat> {
        let mut contrats: Vec<(usize, &NumeroContrat)> = Vec::new();
        for v in &self.versements {
            for c in v.contrats() {
                if !contrats.iter().any(|(individu, numero)| *individu == v.individu && *numero == c) {
                    contrats.push((v.individu, c));
                }
            }
        }
        contrats.into_iter().map(|(individu, numero)| self.paie_du_contrat(individu, numero)).collect()
    }

    /// Ce que la DSN attribue au contrat `numero` de l'individu de rang `individu` (`paies`).
    fn paie_du_contrat(&self, individu: usize, numero: &NumeroContrat) -> PaieDuContrat {
        let payeurs: Vec<&VersementLu> = self.versements_de(individu).filter(|v| v.contrats().contains(&numero)).collect();
        let seul = match payeurs.as_slice() {
            [v] if v.contrats().len() == 1 => Some(*v),
            _ => None,
        };
        let mut avec: Vec<NumeroContrat> = Vec::new();
        for c in payeurs.iter().flat_map(|v| v.contrats()) {
            if c != numero && !avec.contains(c) {
                avec.push(c.clone());
            }
        }
        let mut bases: BTreeMap<BaseAssujettie, Montant> = BTreeMap::new();
        let mut taxe_apprentissage: Option<Montant> = None;
        // Une base ou une cotisation non lue : aucune base ne se compte (`sommes_non_lues`).
        let lues: Vec<&VersementLu> = if self.sommes_non_lues(individu) { Vec::new() } else { self.versements_de(individu).collect() };
        for v in lues {
            let sans_numero = seul.is_some_and(|s| std::ptr::eq(s, v));
            let a_lui = |b: &&BaseLue| match b.contrat.as_ref() {
                Some(c) => c == numero,
                None => sans_numero,
            };
            for b in v.bases.iter().filter(a_lui) {
                bases.entry(b.code).and_modify(|m| *m += b.montant).or_insert(b.montant);
                if let Some(a) = b.taxe_apprentissage {
                    taxe_apprentissage = Some(taxe_apprentissage.into_iter().sum::<Montant>() + a);
                }
            }
        }
        PaieDuContrat {
            nir: self.individus.get(individu).and_then(|i| i.identite.nir.clone()),
            individu,
            numero: numero.clone(),
            verse_le: payeurs.last().and_then(|v| v.verse_le),
            mesures: self.mesures(individu, numero, false),
            bases,
            taxe_apprentissage,
            nets: seul.map(|v| v.nets.clone()),
            avec,
        }
    }

    /// Un versement de l'individu de rang `individu` porte une somme qui ne se lit pas (`VersementLu::sommes_non_lues`).
    fn sommes_non_lues(&self, individu: usize) -> bool {
        self.versements_de(individu).any(|v| v.sommes_non_lues)
    }

    /// LA DSN DECLARE-T-ELLE `valeur` EN `rubrique` ? La rubrique est celle que la table des champs donne a une case
    /// (`champs-base.json`, `rubrique`) ; la valeur, telle que la DSN l'ecrit.
    pub fn declare(&self, rubrique: RubriqueDeLaNorme, valeur: &str) -> bool {
        self.rubriques.contains(&(rubrique, valeur.to_string()))
    }
}

impl EntrepriseDeclaree {
    /// La DSN ne dit rien de ce que la fiche Employeur porte (la licence, que la fiche date a part, n'y compte pas).
    pub fn est_vide(&self) -> bool {
        self.siren.is_none()
            && self.nic.is_none()
            && self.idcc.is_none()
            && self.naf.is_none()
            && self.code_postal.is_none()
            && self.medecine_travail.is_none()
            && [&self.adresse, &self.commune, &self.adherent_conges_spectacles, &self.raison_sociale, &self.france_travail_dossier_recouvrement]
            .iter()
            .all(|c| c.is_none())
            && self.banque.is_none()
            && self.declarant_dsn.is_none()
    }

    /// Ce qu'une DSN plus recente declare remplace ce que disait la precedente.
    pub fn suivre(&mut self, r: &EntrepriseDeclaree) {
        fn prendre<T: Clone>(a: &mut Option<T>, b: &Option<T>) {
            if b.is_some() {
                *a = b.clone();
            }
        }
        prendre(&mut self.siren, &r.siren);
        prendre(&mut self.naf, &r.naf);
        prendre(&mut self.nic, &r.nic);
        prendre(&mut self.adresse, &r.adresse);
        prendre(&mut self.code_postal, &r.code_postal);
        prendre(&mut self.commune, &r.commune);
        prendre(&mut self.idcc, &r.idcc);
        prendre(&mut self.adherent_conges_spectacles, &r.adherent_conges_spectacles);
        prendre(&mut self.raison_sociale, &r.raison_sociale);
        prendre(&mut self.banque, &r.banque);
        prendre(&mut self.france_travail_dossier_recouvrement, &r.france_travail_dossier_recouvrement);
        prendre(&mut self.declarant_dsn, &r.declarant_dsn);
        prendre(&mut self.medecine_travail, &r.medecine_travail);
    }

    /// LES CASES DE LA FICHE ENTREPRISE QUE « POUR DEMARRER » DEMANDE ET QUE LA DSN MENSUELLE D'UN EMPLOYEUR DU SPECTACLE
    /// REMPLIT, sans autre condition (`import::dsn_aem::fiche_entreprise` les passe a la fiche, `routes::import::
    /// fiche_entreprise` y ajoute le Siret et la licence ; une fiche qui existe les recoit si elles y sont vides,
    /// `routes::importation::completer`). Le motif nomme chaque champ et dit pourquoi un champ n'y est pas : un champ de
    /// plus ne compile pas ici tant qu'il n'est pas range. Le contact (`declarant_dsn`) se juge case par case
    /// (`PieceQuiLaPorte::de_la_case`).
    fn cases_remplies() -> Vec<CaseEntreprise> {
        let _chaque_champ_est_range = |e: &EntrepriseDeclaree| {
            let EntrepriseDeclaree {
                naf: _,
                adresse: _,
                code_postal: _,
                commune: _,
                idcc: _,
                // « 97 puis le numero d'adherent » (S21.G00.40.022), que la norme impose a la caisse Conges Spectacles
                // (CRE-11) ; « Pour demarrer » ne le demande qu'a une compagnie qui engage des intermittents.
                adherent_conges_spectacles: _,
                // Celle de l'emetteur (S10.G00.01.003, obligatoire), quand l'emetteur est l'entreprise : la DSN que
                // la compagnie depose elle-meme ; celle qu'un cabinet depose porte le nom du cabinet, que la lecture ne
                // prend pas.
                raison_sociale: _,
                // S21.G00.40.049, que la DSN porte quand la licence est exigee (`demarrage::licence_exigee`).
                licence: _,
                // Le Siren et le NIC : « Pour demarrer » demande le Siret qu'ils font (`Siret` ci-dessous).
                siren: _,
                nic: _,
                // Le compte qui paie : la DSN ne le porte que pour un prelevement (« Si la rubrique "Mode de paiement -
                // S21.G00.20.010" est renseignée avec la valeur "05 - prélèvement SEPA", alors la rubrique "IBAN -
                // S21.G00.20.004" est obligatoire », CCH-12, `atelier/reference/norme-dsn/texte/bloc-S21.G00.20.txt`
                // l. 425-426), et la lecture ne le garde que si tous les versements disent le meme : pas de toute DSN.
                banque: _,
                // La medecine du travail : l'identifiant du SPST (S21.G00.11.025).
                medecine_travail: _,
                // Rien de « Pour demarrer » ne le demande.
                france_travail_dossier_recouvrement: _,
                // Le contact (S20.G00.07, obligatoire) : case par case, sa civilite exceptee (`de_la_case`).
                declarant_dsn: _,
            } = e;
        };
        use CaseEntreprise::*;
        // Le taux AT/MP de l'annee : S21.G00.40.043, obligatoire hors du code risque 999ZZ (SIG-11,
        // `bloc-S21.G00.40.txt` l. 1311-1313), pose par `routes::importation::parametrage::poser_atmp` pour l'annee de la
        // DSN quand tous ses contrats disent le meme.
        vec![Naf, Adresse, CodePostal, Commune, Idcc, CongesspectaclesAdherent, RaisonSociale, LicenceSpectacle, Siret, TauxAtmp]
    }
}

impl IndividuDeclare {
    /// LES CASES DE LA FICHE D'UN SALARIE QUE « POUR DEMARRER » DEMANDE ET QUE LA DSN MENSUELLE REMPLIT
    /// (`import::dsn_aem::SalarieDeclare::fiche`, `routes::import::fiche_salarie`), pour un salarie que l'import rattache
    /// a sa DSN : par son NIR (`routes::import`, « Les salaries, par NIR ») ; une fiche sans NIR ne recoit rien d'une DSN
    /// (`demarrage::manques`). Le motif nomme chaque champ et dit pourquoi un champ n'y est pas.
    fn cases_remplies() -> Vec<CaseSalarie> {
        let _chaque_champ_est_range = |i: &IndividuDeclare| {
            let IndividuDeclare {
                // Le nom, les prenoms, la naissance : obligatoires (S21.G00.30.002, .004, .006) ; le NIR rattache, il
                // ne se remplit pas (une fiche qui le porte ne le demande pas) ; le NTT n'a pas de case.
                identite: IdentiteDeclaree { nom: _, prenoms: _, naissance: _, nir: _, ntt: _ },
                // Conditionnel (S21.G00.30.003, usage C) : seulement pour qui porte un autre nom ; rien ne le demande.
                nom_usage: _,
                // Le lieu, obligatoire pour un salarie ne en France (CCH-11 de S21.G00.30.007) ; le departement, le pays
                // et la nationalite, obligatoires (.013 a .015, `atelier/reference/norme-dsn/texte/tableaux-des-usages.txt`).
                lieu_naissance: _,
                departement_naissance: _,
                pays_naissance: _,
                code_nationalite_dsn: _,
                adresse: _,
                code_postal: _,
                commune: _,
                // Une adresse a l'etranger se dit a la place du code postal ; rien de « Pour demarrer » ne la demande.
                residence_a_l_etranger: _,
                // « Il est à renseigner si différent du sexe porté par le NIR ou si le NIR est absent » (S21.G00.30.005,
                // `bloc-S21.G00.30.txt`) : la fiche ne le demande que sans NIR, et une fiche sans NIR ne se rattache pas.
                sexe: _,
                // « Le renseignement de cette rubrique est conditionné à l'accord explicite » du salarie (S21.G00.30.018).
                email: _,
                // Rien de « Pour demarrer » ne le demande.
                code_salarie: _,
            } = i;
        };
        use CaseSalarie::*;
        // La nationalite que la fiche demande est son pays (`PaysNationalite`) ; le code que la DSN pose
        // (`code_nationalite_dsn`) la dit, et la fiche ne la demande plus (`exige_si` de `pays_nationalite`).
        vec![Nom, Prenom, DateNaissance, LieuNaissance, DepartementNaissance, PaysNaissance, PaysNationalite, CodeNationaliteDsn, Adresse, CodePostal, Commune]
    }
}

impl EmploiDeclare {
    /// LES CASES DE LA FICHE D'UN SALARIE QUE « POUR DEMARRER » DEMANDE ET QUE L'EMPLOI D'UN CONTRAT REMPLIT : le libelle
    /// et le code PCS-ESE (S21.G00.40.006, .004, obligatoires), le code emploi (.005, celui de la nomenclature des
    /// emplois du spectacle pour un intermittent, CCH-18). Le motif nomme chaque champ.
    fn cases_remplies() -> Vec<CaseSalarie> {
        let _chaque_champ_est_range = |e: &EmploiDeclare| {
            // Les statuts (.002, .003) : rien de « Pour demarrer » ne les demande.
            let EmploiDeclare { emploi: _, pcs_ese: _, code_emploi_ft: _, statut_conventionnel: _, statut_categoriel_rc: _ } = e;
        };
        use CaseSalarie::*;
        vec![Emploi, PcsEse, CodeEmploiFt]
    }
}

// ------------------------------------------------------------------ ce qu'une DSN donne a la configuration

/// LA PIECE QUI PORTERAIT CE QUI MANQUE A LA CONFIGURATION : une DSN deposee, que l'import reprend et dont il pose ce
/// qu'elle dit (`Dsn`), ou aucune piece (`Aucune`) : cela se saisit. Ecrit `dsn`, `aucune`. Ce n'est pas
/// `import::reponse::Source`, la piece d'ou une valeur reprise EST venue : celle-ci dit ce qu'une piece pourrait encore
/// donner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PieceQuiLaPorte {
    Dsn,
    Aucune,
}

impl PieceQuiLaPorte {
    /// LA PIECE QUI PORTE la case declaree `chemin` de la fiche `fiche` (la case que les listes nomment, pas sa forme
    /// lisible) : une DSN quand l'import la remplit de toute DSN mensuelle (`EntrepriseDeclaree::cases_remplies`,
    /// `IndividuDeclare::cases_remplies`, `EmploiDeclare::cases_remplies`), aucune sinon. Du contact DSN, la civilite
    /// n'est lue que par inference (celle du contact de l'emetteur quand il est l'entreprise et porte le meme nom) :
    /// aucune. Un spectacle : aucune, l'import cree la fiche d'un numero d'objet declare, il ne complete jamais un
    /// spectacle qui existe sans numero.
    pub fn de_la_case(fiche: NomDeFiche, chemin: &droit::cases_des_fiches::CheminDeFiche) -> PieceQuiLaPorte {
        let remplies: Vec<CaseDeFiche> = match fiche {
            NomDeFiche::Entreprise => EntrepriseDeclaree::cases_remplies().into_iter().map(CaseDeFiche::from).collect(),
            NomDeFiche::Salarie => IndividuDeclare::cases_remplies().into_iter().chain(EmploiDeclare::cases_remplies()).map(CaseDeFiche::from).collect(),
            NomDeFiche::Spectacle => Vec::new(),
        };
        let contact = chemin.champ == CaseDeFiche::from(CaseEntreprise::DeclarantDsn)
            && chemin.dans.as_ref().is_none_or(|d| d.nom != NomDeCase::from(CaseDeclarantDsn::Civilite));
        if (fiche == NomDeFiche::Entreprise && contact) || remplies.contains(&chemin.champ) {
            PieceQuiLaPorte::Dsn
        } else {
            PieceQuiLaPorte::Aucune
        }
    }
}

// ------------------------------------------------------------------ quel fichier est une DSN

/// UNE DSN SE RECONNAIT A SON CONTENU, PAS A SON NOM : elle commence par la rubrique S10.G00.00.001, apres les marques
/// d'ordre d'octets UTF-8 qu'un editeur aurait posees.
pub fn est_une_dsn(tete: &[u8]) -> bool {
    let mut t = tete;
    while t.starts_with(b"\xef\xbb\xbf") {
        t = &t[3..];
    }
    t.starts_with(b"S10.G00.00.001,")
}

/// CE QUE TOUTE DSN PORTE, ET SANS QUOI UN FICHIER N'EN EST PAS UNE : apres son en-tete (`est_une_dsn` : « Il débute
/// par une structure de description de l’envoi (S10) […] Il contient ensuite une ou plusieurs déclarations »,
/// `atelier/reference/norme-dsn/texte/chapitre-3-structuration.txt` l. 12-15), la nature de sa declaration, qui
/// identifie son modele (S20.G00.05.001, meme chapitre l. 104-106), le SIREN de l'entreprise (S21.G00.06.001) et le NIC
/// de son etablissement (S21.G00.11.001), qui font son SIRET : quatre rubriques d'usage obligatoire dans tous les
/// modeles (« O » dans chaque colonne, `tableaux-des-usages.txt` l. 26, 51, 72 et 85 ; Entreprise et Etablissement
/// « (1,1) » dans chaque declaration, `chapitre-8-arborescences.txt`).
const INDISPENSABLES: [(RubriqueDeLaNorme, &str); 4] = [
    (S10_00_001, "le nom du logiciel qui l'a écrite"),
    (NatureDeLaDeclaration::RUBRIQUE, "la nature de la déclaration"),
    (S21_06_001, "le SIREN de l'entreprise"),
    (S21_11_001, "le NIC de l'établissement"),
];

/// UN FICHIER QU'ON NE RECONNAIT PAS COMME UNE DSN (`reconnaitre`) : il ne se lit pas, et l'import le dit (`phrase`).
///
/// Fichier qu'on ne reconnaît pas comme une DSN : le seul refus d'une DSN lue : il n'a pas l'en-tête d'une DSN, ou pas
/// ce que toute DSN porte, la nature de sa déclaration, le SIREN et le NIC qui font son SIRET ; jugé par une seule
/// fonction, `declarations::dsn_lue::reconnaitre` ; le tri de l'import le dit illisible, avec sa phrase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasUneDsn {
    /// Il ne commence pas par l'en-tete d'une DSN (S10.G00.00.001).
    SansEnTete,
    /// Il commence comme une DSN, mais il lui manque ce que toute DSN porte (`INDISPENSABLES`) : la rubrique, et ce
    /// qu'elle dit.
    Manque(RubriqueDeLaNorme, &'static str),
}

impl PasUneDsn {
    /// Ce que l'import dit du fichier, et quoi faire.
    pub fn phrase(&self) -> String {
        match self {
            PasUneDsn::SansEnTete => "ce fichier n'est pas une DSN : il ne commence pas par S10.G00.00.001. Mettez à sa place la DSN telle qu'elle a été déposée.".to_string(),
            PasUneDsn::Manque(r, quoi) => format!("ce fichier n'est pas une DSN : il ne porte pas {} ({}). Mettez à sa place la DSN telle qu'elle a été déposée.", quoi, r),
        }
    }
}

/// LE SEUL REFUS D'UNE DSN LUE : un fichier qu'on ne reconnait pas comme une DSN, faute de ce que toute DSN porte
/// (`INDISPENSABLES`), ecrit sur une ligne de sa rubrique avec une valeur. Ce qui est ecrit et ne se lit pas ne compte
/// pas ici : la lecture le laisse vide (`NonLue`). Le tableau des usages 2026 vaut aussi pour une DSN d'avant 2026 parce
/// que ces quatre rubriques n'ont pas change d'une norme a l'autre : c'est une inference, aucun texte depose d'une norme
/// plus ancienne ne le dit.
pub fn reconnaitre(octets: &[u8]) -> Result<(), PasUneDsn> {
    if !est_une_dsn(octets) {
        return Err(PasUneDsn::SansEnTete);
    }
    let contenu = texte_latin1(octets);
    let ecrites: BTreeSet<RubriqueDeLaNorme> = lignes_du_texte(&contenu)
        .iter()
        .filter_map(|l| l.split_once(','))
        .filter(|(_, v)| !v.trim_matches(blanc).trim_matches('\'').is_empty())
        .filter_map(|(k, _)| RubriqueDeLaNorme::lue(k.trim_start_matches("\u{ef}\u{bb}\u{bf}")))
        .collect();
    match INDISPENSABLES.iter().find(|(r, _)| !ecrites.contains(r)) {
        Some((r, quoi)) => Err(PasUneDsn::Manque(*r, quoi)),
        None => Ok(()),
    }
}

/// LES DSN D'UN DOSSIER ET DE SES SOUS-DOSSIERS (sans suivre un lien vers un dossier), par leur contenu
/// (`est_une_dsn`), dans l'ordre des noms. Un dossier qui n'existe pas n'en a aucune ; un disque qui refuse se dit.
pub fn fichiers(dossier: &Path) -> R<Vec<PathBuf>> {
    let mut out = Vec::new();
    parcourir(dossier, &mut out)?;
    Ok(out)
}

fn parcourir(dossier: &Path, out: &mut Vec<PathBuf>) -> R<()> {
    let panne = |e: std::io::Error, p: &Path| socle::fichiers::panne(&e, p);
    let entrees = match std::fs::read_dir(dossier) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(panne(e, dossier)),
    };
    let mut entrees: Vec<std::fs::DirEntry> = entrees.collect::<Result<_, _>>().map_err(|e| panne(e, dossier))?;
    entrees.sort_by_key(|e| e.file_name());
    for e in entrees {
        let chemin = e.path();
        if e.file_type().map_err(|x| panne(x, &chemin))?.is_dir() {
            parcourir(&chemin, out)?;
        } else if chemin.is_file() && est_une_dsn(&tete(&chemin).map_err(|x| panne(x, &chemin))?) {
            out.push(chemin);
        }
    }
    Ok(())
}

/// Les premiers octets d'un fichier, assez pour reconnaitre l'en-tete d'une DSN derriere des marques d'ordre d'octets.
fn tete(chemin: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut t = Vec::with_capacity(64);
    disque::fichiers::ouvrir(chemin)?.take(64).read_to_end(&mut t)?;
    Ok(t)
}

// ------------------------------------------------------------------ la lecture

/// Le sexe declare (S21.G00.30.005 : « 01 - masculin », « 02 - féminin ») en celui de la fiche ; un autre code ne se
/// lit pas (`NonLues::valeur`).
fn sexe_de_la_fiche(v: &str) -> Option<Sexe> {
    match v {
        "01" => Some(Sexe::Masculin),
        "02" => Some(Sexe::Feminin),
        _ => None,
    }
}

/// Une date de la DSN, JJMMAAAA, qui est un jour.
pub(crate) fn jour_dsn(v: &str) -> Option<Jour> {
    socle::piece::Zone::lue(v, socle::piece::format::Jjmmaaaa).valeur()
}

/// CE QU'UNE DSN PORTE ET QUI NE SE LIT PAS : une valeur qui n'est pas ce que sa rubrique dit (sa case reste vide), ou
/// une ligne qui n'est pas une rubrique de la norme (elle ne dit rien). Une DSN lue vient d'un autre logiciel, et elle
/// est deposee : la compagnie ne peut plus la corriger. Elle se lit donc au mieux, et une valeur que l'autre logiciel a
/// mal ecrite ne refuse jamais la DSN entiere (Léandre, 13/11/2026, ticket #439) ; ce qui manque se demande ensuite,
/// la ou il manque. L'import la porte chez l'editeur, masquee (`importation::incident`).
///
/// Valeur non lue d'une DSN : ce qu'une DSN venue d'ailleurs porte et qui ne se lit pas : une valeur hors de la forme
/// de sa rubrique, ou une ligne qui n'est pas une rubrique ; sa case reste vide, la DSN n'est pas refusée ; notée par
/// la lecture, `DsnLue::non_lues`, portée par le tri, `import::tri::Fichier.non_lues`, et partie chez l'éditeur en
/// incident masqué, `routes::importation::incident`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NonLue {
    Valeur { rubrique: RubriqueDeLaNorme, valeur: String, quoi: &'static str },
    Rubrique { ligne: String, version: Option<VersionDeLaNorme> },
}

impl NonLue {
    /// Ce qui n'est pas lu, sans la valeur ecrite : la rubrique et ce qu'elle attend, la rubrique que la version ne
    /// connait pas, ou la ligne qui n'en est pas une (son texte peut porter une valeur : il n'y entre pas).
    pub fn genre(&self) -> String {
        match self {
            NonLue::Valeur { rubrique, quoi, .. } => format!("{} n'est pas {}", rubrique, quoi),
            NonLue::Rubrique { ligne, version: Some(v) } => format!("{}, une rubrique que la norme DSN {} ne connaît pas", ligne, v),
            NonLue::Rubrique { version: None, .. } => "une ligne qui n'est pas une rubrique de la norme DSN".to_string(),
        }
    }

    /// Ce qui est ecrit : la valeur, ou la ligne.
    pub fn ecrit(&self) -> &str {
        match self {
            NonLue::Valeur { valeur, .. } => valeur,
            NonLue::Rubrique { ligne, .. } => ligne,
        }
    }
}

/// Les blocs dont les valeurs font les sommes d'un versement (`VersementLu::sommes_non_lues`) : ses remunerations (51),
/// leurs activites (53), ses bases (78) et leurs cotisations individuelles (81).
const BLOCS_DES_SOMMES: [RubriqueDeLaNorme; 4] = [S21_51_001, TypeDActivite::RUBRIQUE, BaseAssujettie::RUBRIQUE, <CodeCotisation81 as ListeDeLaNorme>::RUBRIQUE];

/// Les valeurs de la lecture qui ne se lisent pas, dans l'ordre du fichier ; et les versements (leur rang) dont une
/// somme ne se lit pas.
#[derive(Default)]
struct NonLues {
    lues: Vec<NonLue>,
    /// Le versement ouvert (S21.G00.50.001), son rang.
    versement: Option<usize>,
    sommes: BTreeSet<usize>,
}

impl NonLues {
    fn noter(&mut self, f: NonLue) {
        if let (NonLue::Valeur { rubrique, .. }, Some(v)) = (&f, self.versement) {
            if BLOCS_DES_SOMMES.iter().any(|b| b.du_meme_bloc(*rubrique)) {
                self.sommes.insert(v);
            }
        }
        self.lues.push(f);
    }
    /// Une valeur ecrite qui ne se lit pas laisse sa case vide, et se note ; une rubrique vide ne dit rien.
    fn valeur<T>(&mut self, k: RubriqueDeLaNorme, v: &str, quoi: &'static str, lu: Option<T>) -> Option<T> {
        if lu.is_none() && !v.is_empty() {
            self.noter(NonLue::Valeur { rubrique: k, valeur: v.to_string(), quoi });
        }
        lu
    }
    /// Un montant, lu en sa grandeur (`lu::norme`).
    fn euros(&mut self, k: RubriqueDeLaNorme, v: &str) -> Option<Montant> {
        self.valeur(k, v, "un montant", socle::grandeurs::lu::norme(v))
    }
    /// Un nombre, lu dans la grandeur que sa rubrique dit (`lu::norme`).
    fn nombre<G: socle::grandeurs::Grandeur>(&mut self, k: RubriqueDeLaNorme, v: &str) -> Option<G> {
        self.valeur(k, v, "un nombre", socle::grandeurs::lu::norme(v))
    }
    fn jour(&mut self, k: RubriqueDeLaNorme, v: &str) -> Option<Jour> {
        self.valeur(k, v, "une date (JJMMAAAA)", jour_dsn(v))
    }
    /// Une valeur que son type lit (`droit::fiche::Siren`, `Nic`...) : un texte qu'il refuse ne se lit pas, et `quoi`
    /// nomme ce qu'il devait etre.
    fn lue<T>(&mut self, k: RubriqueDeLaNorme, v: &str, quoi: &'static str, lire: fn(&str) -> R<T>) -> Option<T> {
        let lu = match lire(v) {
            Ok(t) => Some(t),
            Err(_) => None,
        };
        self.valeur(k, v, quoi, lu)
    }
    /// Un code d'une liste de la norme (`droit::natures::ListeDeLaNorme`) : un code qu'elle n'a pas ne se lit pas.
    fn code<T: ListeDeLaNorme>(&mut self, k: RubriqueDeLaNorme, v: &str) -> Option<T> {
        self.valeur(k, v, "un code de sa liste dans la norme", T::du_code_de_la_norme(v))
    }
    /// Une quotite (40.012, 40.013), en jours ou en heures selon l'unite que 40.011 a dite (`unite`,
    /// `QuotiteDuContrat::de_la_dsn`) : un texte qui n'est pas un nombre ne se lit pas.
    fn quotite(&mut self, k: RubriqueDeLaNorme, v: &str, unite: Option<droit::natures::UniteDeQuotite>) -> R<Option<droit::natures::QuotiteDuContrat>> {
        Ok(self.valeur(k, v, "un nombre", droit::natures::QuotiteDuContrat::de_la_dsn(unite, v)?))
    }
}

/// Le premier qui le dit.
fn premier<T: Clone>(a: &mut Option<T>, v: &Option<T>) {
    if a.is_none() {
        *a = v.clone();
    }
}

/// La DSN du fichier `chemin` (`lire`) ; `Ok(None)` si on ne le reconnait pas comme une DSN (`reconnaitre`). Un disque
/// qui refuse se dit.
pub fn lire_une_dsn(chemin: &Path) -> R<Option<DsnLue>> {
    let octets = disque::fichiers::octets(chemin).map_err(|e| socle::fichiers::panne(&e, chemin))?;
    if reconnaitre(&octets).is_err() {
        return Ok(None);
    }
    relire(&octets, &NomDeFichier::du(chemin)?).map(Some)
}

/// UNE PIECE DEPOSEE RELUE : la DSN `octets` d'un fichier garde par la compagnie (importee, ou dans les sorties d'un
/// mois, deposee ou a deposer, sa trace comprise), lue (`lire`) et comptee (`Compteur::PiecesDeposeesRelues`). Celle
/// qu'on vient de fabriquer, encore en memoire, se lit par `lire` et ne se compte pas.
pub fn relire(octets: &[u8], fichier: &NomDeFichier) -> R<DsnLue> {
    socle::compteurs::compter(socle::compteurs::Compteur::PiecesDeposeesRelues);
    lire(octets, Some(fichier))
}

/// UNE DSN, LUE AU MIEUX (`fichier` : son nom, aucun pour des octets sans fichier), un signalement sans mois principal
/// compris. Une valeur qui n'est pas ce que sa rubrique dit (un montant, une date), ou une ligne qui n'est pas une
/// rubrique, ne se lit pas : sa case reste vide, rien ne s'y devine (regle 1), et elle se note (`DsnLue::non_lues`) ;
/// la DSN n'est pas refusee pour elle. La rubrique se controle au tableau des usages de la version que le
/// fichier declare (S10.G00.00.006, `usages-dsn-base.json`) ; une version que le logiciel ne livre pas (une DSN d'avant
/// 2026) ne se controle que par la forme de ses rubriques (`RubriqueDeLaNorme::lue`).
pub fn lire(octets: &[u8], fichier: Option<&NomDeFichier>) -> R<DsnLue> {
    let contenu = texte_latin1(octets);
    // L'indicateur d'ordre des octets d'UTF-8, lu en latin-1, n'est pas une rubrique.
    let lignes = lignes_du_texte(contenu.trim_start_matches("\u{ef}\u{bb}\u{bf}"));
    let valeur = |v: &str| v.trim_matches(blanc).trim_matches('\'').to_string();
    let norme = match lignes.iter().find_map(|l| l.split_once(',').filter(|(k, _)| RubriqueDeLaNorme::lue(k) == Some(VersionDeLaNorme::RUBRIQUE)).map(|(_, v)| valeur(v))) {
        // Une version que le logiciel ne livre pas (une DSN d'avant 2026) ne se controle que par la forme.
        Some(v) => match VersionDeLaNorme::du_code(&v) {
            Some(version) => crate::norme::Norme::livree(version)?,
            None => None,
        },
        None => None,
    };
    let mut non_lues = NonLues::default();
    // Le dernier contrat ouvert (S21.G00.40.001) s'est lu : un contrat dont le debut ne se lit pas n'ouvre rien, et ses
    // rubriques ne se posent pas sur le contrat d'avant.
    let mut contrat_lu = false;
    let (mut mois, mut depot): (Option<Mois>, Option<Jour>) = (None, None);
    let mut type_declaration: Option<TypeDeLaDeclaration> = None;
    let (mut fraction, mut ordre, mut remplace): (Option<Fraction>, Option<NumeroDOrdre>, Option<IdentifiantDeDeclaration>) = (None, None, None);
    let (mut logiciel, mut nature_envoi): (Option<String>, Option<Mode>) = (None, None);
    let mut nature: Option<NatureDeLaDeclaration> = None;
    let mut versements_organismes: Vec<Montant> = Vec::new();
    let mut e = EntrepriseDeclaree::default();
    let mut individus: Vec<IndividuDeclare> = Vec::new();
    let mut contrats: Vec<ContratDeclare> = Vec::new();
    let mut versements: Vec<VersementLu> = Vec::new();
    // Une base (78.001) est ouverte dans le versement en cours.
    let mut base = false;
    // La cotisation individuelle en cours (81.001) est la part principale de la taxe d'apprentissage (130).
    let mut taxe_apprentissage = false;
    // Le contrat dont la DSN declare la fin (S21.G00.62.001) : le dernier contrat lu.
    let mut fin_de: Option<usize> = None;
    // L'emetteur, son contact, le siege et l'APET : ce qui ne sert qu'a defaut, ou sous condition (voir
    // `EntrepriseDeclaree`).
    let (mut emetteur_siren, mut emetteur_nom, mut civilite_emetteur, mut nom_emetteur) = (None, None, None, None);
    let (mut nic_siege, mut adresse_siege, mut code_postal_siege, mut commune_siege, mut apet) = (None, None, None, None, None);
    let mut etablissements: Vec<Nic> = Vec::new();
    // Les versements aux organismes (bloc 20) : identifiant, entite d'affectation, BIC, IBAN.
    let mut blocs20: Vec<Bloc20> = Vec::new();
    let mut contacts: Vec<Contact> = Vec::new();
    let mut adhesions: Vec<Adhesion> = Vec::new();
    let mut rattachements: Vec<String> = Vec::new();
    let mut rubriques: BTreeSet<(RubriqueDeLaNorme, String)> = BTreeSet::new();
    let mut spst: Option<droit::fiche::IdentifiantSpst> = None;
    // La mesure (53.002) de l'activite en cours, telle qu'ecrite, jusqu'a son unite (53.003).
    let mut mesure_ecrite: Option<(String, socle::forme::Nombre)> = None;
    for ligne in &lignes {
        if ligne.trim_matches(blanc).is_empty() {
            continue;
        }
        // `rub` la rubrique que la ligne ecrit, lue ; `v` sa valeur telle qu'ecrite.
        let Some((v, rub)) = ligne.split_once(',').and_then(|(k, v)| Some((v, RubriqueDeLaNorme::lue(k)?))) else {
            non_lues.noter(NonLue::Rubrique { ligne: ligne.to_string(), version: None });
            continue;
        };
        if let Some(n) = &norme {
            if !crate::usages::rubrique_connue(n, rub)? {
                non_lues.noter(NonLue::Rubrique { ligne: rub.to_string(), version: Some(n.version) });
                continue;
            }
        }
        let v = valeur(v);
        rubriques.insert((rub, v.clone()));
        let plein = Some(v.clone()).filter(|x| !x.is_empty());
        // UN INDIVIDU SANS NIR (S21.G00.30.001 absent, « En l'absence de NIR ou de NIA », `bloc-S21.G00.30.txt`
        // l. 338-354) commence a son nom (.002).
        if rub == S21_30_002 && individus.last().is_none_or(|i| i.identite.nom.is_some()) {
            individus.push(IndividuDeclare::de(None));
        }
        let individu = individus.len().checked_sub(1);
        let versement = versements.last_mut();
        let contrat = contrats.last_mut().filter(|_| contrat_lu);
        match rub {
            S10_00_001 => premier(&mut logiciel, &plein),
            <Mode as ListeDeLaNorme>::RUBRIQUE => premier(&mut nature_envoi, &Mode::du_code_de_la_norme(&v)),
            NatureDeLaDeclaration::RUBRIQUE => {
                let n = non_lues.code(rub, &v);
                nature = nature.or(n);
            }
            S20_05_003 => premier(&mut fraction, &Fraction::lue(&v)),
            S20_05_006 => premier(&mut remplace, &IdentifiantDeDeclaration::lu(&v)),
            S21_20_005 => versements_organismes.extend(non_lues.euros(rub, &v)),
            crate::ntt::RUBRIQUE => {
                if let Some(i) = individu {
                    individus[i].identite.ntt = non_lues.valeur(rub, &v, "un numéro technique temporaire", crate::ntt::Ntt::lu(&v)?);
                }
            }
            S21_40_012 => {
                if let Some(c) = contrat {
                    c.quotite_reference = non_lues.quotite(rub, &v, c.unite_quotite)?;
                }
            }
            ModaliteDuTempsDeTravail::RUBRIQUE => {
                let m = non_lues.code(rub, &v);
                contrat.into_iter().for_each(|c| c.modalite = m);
            }
            MotifDeRecours::RUBRIQUE => {
                let m = non_lues.code(rub, &v);
                contrat.into_iter().for_each(|c| c.motif_recours = m);
            }
            DispositifDePolitiquePublique::RUBRIQUE => {
                let d = non_lues.code(rub, &v);
                contrat.into_iter().for_each(|c| c.dispositif = d);
            }
            S21_60_002 => {
                let jour = non_lues.jour(rub, &v);
                contrat.into_iter().for_each(|c| c.dernier_jour_travaille = jour);
            }
            S10_01_001 => premier(&mut emetteur_siren, &non_lues.lue(rub, &v, SIREN, Siren::lire)),
            S10_01_003 => premier(&mut emetteur_nom, &plein),
            S10_02_001 => civilite_emetteur = Civilite::du_code(&v),
            S10_02_002 => nom_emetteur = plein,
            TypeDeLaDeclaration::RUBRIQUE => type_declaration = non_lues.code(rub, &v),
            S20_05_004 => ordre = NumeroDOrdre::lu(&v),
            S20_05_005 => {
                // 01MMAAAA : le premier jour du mois.
                let premier_jour = jour_dsn(&v).filter(Jour::premier_du_mois);
                mois = non_lues.valeur(rub, &v, "un mois (01MMAAAA)", premier_jour.map(|j| Mois::du_jour(&j)));
            }
            S20_05_007 => depot = non_lues.jour(rub, &v),
            S20_07_001 => contacts.push(Contact::nomme(v)),
            S20_07_002 | S20_07_004 => {
                if let Some(c) = contacts.last_mut() {
                    *match rub { S20_07_002 => &mut c.tel, _ => &mut c.qualite } = plein;
                }
            }
            S20_07_003 => {
                let email = non_lues.lue(rub, &v, COURRIEL, Courriel::lire);
                if let Some(c) = contacts.last_mut() {
                    c.email = email;
                }
            }
            S21_06_001 => premier(&mut e.siren, &non_lues.lue(rub, &v, SIREN, Siren::lire)),
            S21_06_002 => premier(&mut nic_siege, &non_lues.lue(rub, &v, NIC, Nic::lire)),
            S21_06_003 => premier(&mut e.naf, &non_lues.lue(rub, &v, NAF, CodeNaf::d_une_piece)),
            S21_06_004 => premier(&mut adresse_siege, &plein),
            S21_06_005 => premier(&mut code_postal_siege, &non_lues.lue(rub, &v, CODE_POSTAL, CodePostal::d_une_piece)),
            S21_06_006 => premier(&mut commune_siege, &plein),
            S21_11_001 => {
                let nic = non_lues.lue(rub, &v, NIC, Nic::lire);
                premier(&mut e.nic, &nic);
                if let Some(nic) = nic.filter(|n| !etablissements.contains(n)) {
                    etablissements.push(nic);
                }
            }
            S21_11_002 => premier(&mut apet, &non_lues.lue(rub, &v, NAF, CodeNaf::d_une_piece)),
            S21_11_003 => premier(&mut e.adresse, &plein),
            S21_11_004 => premier(&mut e.code_postal, &non_lues.lue(rub, &v, CODE_POSTAL, CodePostal::d_une_piece)),
            S21_11_005 => premier(&mut e.commune, &plein),
            S21_11_022 => premier(&mut e.idcc, &non_lues.lue(rub, &v, IDCC, Idcc::lire)),
            S21_11_025 => premier(&mut spst, &non_lues.lue(rub, &v, SPST, droit::fiche::IdentifiantSpst::lire)),
            S21_15_001 => adhesions.push(Adhesion::de(v)),
            S21_15_002 => {
                let organisme = non_lues.lue(rub, &v, ORGANISME, IdentifiantDOrganisme::lire);
                if let Some(a) = adhesions.last_mut() {
                    a.organisme = organisme;
                }
            }
            S21_15_005 => {
                if let Some(a) = adhesions.last_mut() {
                    a.reference = plein;
                }
            }
            S21_20_001 => {
                let organisme = non_lues.lue(rub, &v, ORGANISME, IdentifiantDOrganisme::lire);
                blocs20.push(Bloc20 { organisme, affectation: String::new(), bic: None, iban: None })
            }
            S21_20_002 => {
                if let Some(b) = blocs20.last_mut() {
                    b.affectation = v;
                }
            }
            S21_20_003 => {
                let bic = non_lues.lue(rub, &v, BIC, Bic::lire);
                if let Some(b) = blocs20.last_mut() {
                    b.bic = bic;
                }
            }
            S21_20_004 => {
                let iban = non_lues.lue(rub, &v, IBAN, Iban::lire);
                if let Some(b) = blocs20.last_mut() {
                    b.iban = iban;
                }
            }
            crate::ntt::RUBRIQUE_NIR => {
                let nir = non_lues.lue(rub, &v, NIR, Nir::d_une_piece);
                individus.push(IndividuDeclare::de(nir));
            }
            S21_30_006 => {
                let Some(i) = individu else { continue };
                individus[i].identite.naissance = non_lues.valeur(rub, &v, "une date de naissance (JJMMAAAA)", NaissanceDeclaree::lire(&v));
            }
            S21_30_019 => {
                let Some(i) = individu else { continue };
                individus[i].code_salarie = non_lues.lue(rub, &v, MATRICULE, droit::fiche::Matricule::lire);
            }
            S21_30_002 | S21_30_003 | S21_30_004 | S21_30_007 | S21_30_008 | S21_30_010 => {
                let Some(i) = individu else { continue };
                let s = &mut individus[i];
                let case = match rub {
                    S21_30_002 => &mut s.identite.nom,
                    S21_30_003 => &mut s.nom_usage,
                    S21_30_004 => &mut s.identite.prenoms,
                    S21_30_007 => &mut s.lieu_naissance,
                    S21_30_008 => &mut s.adresse,
                    _ => &mut s.commune,
                };
                *case = Some(v);
            }
            S21_30_005 | S21_30_009 | S21_30_013 | S21_30_014 | S21_30_015 => {
                let Some(i) = individu else { continue };
                let s = &mut individus[i];
                match rub {
                    S21_30_005 => s.sexe = non_lues.valeur(rub, &v, "un sexe (01 ou 02)", sexe_de_la_fiche(&v)),
                    S21_30_009 => s.code_postal = non_lues.lue(rub, &v, CODE_POSTAL, CodePostal::d_une_piece),
                    S21_30_013 => s.code_nationalite_dsn = CodeNationalite::du_code(&v),
                    S21_30_014 => s.departement_naissance = non_lues.lue(rub, &v, DEPARTEMENT, DepartementNaissance::lire),
                    _ => s.pays_naissance = non_lues.lue(rub, &v, PAYS, CodePays::lire),
                }
            }
            S21_30_011 => {
                let Some(i) = individu else { continue };
                individus[i].residence_a_l_etranger = non_lues.lue(rub, &v, PAYS_DE_RESIDENCE, socle::pays::PaysHorsDuSystemePostal::lire).map(|pays| droit::fiche::ResidenceALEtranger {
                    pays,
                    code_distribution: None,
                    domicile_fiscal_en_france: None,
                    exonere_par_une_convention: None,
                });
            }
            S21_30_012 => {
                let Some(i) = individu else { continue };
                // Le code suit son pays (S21.G00.30.011, CCH-12 de S21.G00.30.009) : sans lui, il ne se lit pas.
                let residence = individus[i].residence_a_l_etranger.as_mut();
                let lu = residence.is_some().then(|| droit::fiche::CodeDeDistributionALEtranger::lire(&v).ok()).flatten();
                let code = non_lues.valeur(rub, &v, CODE_DISTRIBUTION, lu);
                if let (Some(r), Some(c)) = (residence, code) {
                    r.code_distribution = Some(c);
                }
            }
            S21_30_018 => {
                let Some(i) = individu else { continue };
                individus[i].email = non_lues.lue(rub, &v, COURRIEL, Courriel::lire);
            }
            S21_40_001 => {
                let Some(i) = individu else { continue };
                // Le bloc s'ouvre a son debut : un contrat sans debut ne se lit pas, ni rien de son bloc (ses rubriques ne
                // disent rien d'un autre contrat).
                let Some(debut) = jour_dsn(&v) else {
                    non_lues.noter(NonLue::Valeur { rubrique: rub, valeur: v.clone(), quoi: "une date (JJMMAAAA)" });
                    (contrat_lu, fin_de) = (false, None);
                    continue;
                };
                contrats.push(ContratDeclare::de(individus[i].identite.nir.clone(), i, PeriodeOuverte::du(debut, None)?));
                (contrat_lu, fin_de) = (true, Some(contrats.len() - 1));
            }
            // 40.002 et 40.003 : un code que la fiche connait se lit ; un autre code de la norme (01, 02, 08 a 10 ; 98, 99)
            // laisse la case vide, comme une DSN qui ne le dirait pas (decide par Leandre : la fiche ne les porte pas).
            S21_40_002 => {
                let Some(c) = contrat else { continue };
                c.emploi.statut_conventionnel = droit::fiche::StatutConventionnel::du_code(&v);
            }
            S21_40_003 => {
                let Some(c) = contrat else { continue };
                c.emploi.statut_categoriel_rc = droit::fiche::StatutCategorielRc::du_code(&v);
            }
            S21_40_006 => {
                let Some(c) = contrat else { continue };
                c.emploi.emploi = plein;
            }
            S21_40_004 => {
                let pcs = non_lues.lue(rub, &v, PCS_ESE, droit::fiche::CodePcsEse::lire);
                contrat.into_iter().for_each(|c| c.emploi.pcs_ese = pcs.clone());
            }
            S21_40_005 => {
                let code = non_lues.lue(rub, &v, CODE_EMPLOI, droit::fiche::CodeEmploiFt::lire);
                contrat.into_iter().for_each(|c| c.emploi.code_emploi_ft = code.clone());
            }
            S21_40_007 => contrat.into_iter().for_each(|c| c.nature_dsn = plein.clone()),
            S21_40_009 => {
                let numero = non_lues.lue(rub, &v, NUMERO, NumeroContrat::lire);
                contrat.into_iter().for_each(|c| c.numero = numero.clone());
            }
            S21_40_010 => {
                let fin = non_lues.jour(rub, &v);
                if let Some(c) = contrat {
                    match PeriodeOuverte::du(c.periode.debut(), fin) {
                        Ok(p) => c.periode = p,
                        Err(_) => non_lues.noter(NonLue::Valeur { rubrique: rub, valeur: v.clone(), quoi: "une fin au plus tôt le jour du début du contrat (S21.G00.40.001)" }),
                    }
                }
            }
            <droit::natures::UniteDeQuotite as ListeDeLaNorme>::RUBRIQUE => {
                let u = non_lues.code(rub, &v);
                contrat.into_iter().for_each(|c| c.unite_quotite = u);
            }
            S21_40_013 => {
                if let Some(c) = contrat {
                    c.quotite = non_lues.quotite(rub, &v, c.unite_quotite)?;
                }
            }
            S21_40_017 => {
                let idcc = non_lues.lue(rub, &v, IDCC, Idcc::lire);
                premier(&mut e.idcc, &idcc);
                contrat.into_iter().for_each(|c| c.idcc = idcc.clone());
            }
            S21_40_022 => {
                if let Some(n) = v.strip_prefix("97").filter(|n| documents::conges_spectacles::faute_adherent(n).is_none()) {
                    premier(&mut e.adherent_conges_spectacles, &Some(n.to_string()));
                }
                contrat.into_iter().for_each(|c| c.caisse_conges = plein.clone());
            }
            S21_40_040 => {
                let code = non_lues.lue(rub, &v, CODE_RISQUE, droit::bareme::CodeRisqueAt::lire);
                contrat.into_iter().for_each(|c| c.code_risque = code.clone());
            }
            S21_40_043 => {
                let t = non_lues.nombre::<Taux>(rub, &v);
                contrat.into_iter().for_each(|c| c.taux_at = t);
            }
            S21_40_049 => {
                premier(&mut e.licence, &plein);
                contrat.into_iter().for_each(|c| c.licence = plein.clone());
            }
            S21_40_050 => {
                let objet = non_lues.lue(rub, &v, OBJET, NumeroObjetSpectacle::lire);
                contrat.into_iter().for_each(|c| c.objet = objet.clone());
            }
            S21_62_001 => {
                let fin = non_lues.jour(rub, &v);
                if let Some(c) = fin_de.and_then(|i| contrats.get_mut(i)) {
                    c.fin_declaree = fin;
                }
            }
            MotifDeRupture::RUBRIQUE => {
                let m = non_lues.code(rub, &v);
                if let Some(c) = fin_de.and_then(|i| contrats.get_mut(i)) {
                    c.motif_fin = m;
                }
            }
            droit::natures::ModaliteDeDeclarationDeFin::RUBRIQUE => {
                let m = non_lues.code(rub, &v);
                if let Some(c) = fin_de.and_then(|i| contrats.get_mut(i)) {
                    c.modalite_fin = m;
                }
            }
            S21_50_001 => {
                let Some(i) = individu else { continue };
                let verse_le = non_lues.jour(rub, &v);
                versements.push(VersementLu::de(individus[i].identite.nir.clone(), i, verse_le));
                non_lues.versement = Some(versements.len() - 1);
                base = false;
                taxe_apprentissage = false;
            }
            S21_50_002 => {
                let m = non_lues.euros(rub, &v);
                versement.into_iter().for_each(|x| x.nets.net_imposable = m);
            }
            S21_50_004 => {
                let m = non_lues.euros(rub, &v);
                versement.into_iter().for_each(|x| x.nets.net_verse = m);
            }
            // Un taux ecrit en decimal simple (« 7 », « 7.5 », « 7.50 ») se lit, ses deux decimales ecrites
            // (`TauxDePas::du_taux`) ; toute autre ecriture (« +7 », « 1_0 », « 75e-1 », « 7.500 », « 100 ») laisse la case
            // vide : une DSN venue d'ailleurs se lit au mieux, rien ne s'y devine.
            S21_50_006 => {
                let chiffres = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
                let simple = match v.split_once('.') {
                    Some((entier, decimales)) => chiffres(entier) && chiffres(decimales),
                    None => chiffres(&v),
                };
                let t = non_lues.valeur(rub, &v, TAUX_PAS, if simple { socle::grandeurs::lu::norme::<Taux>(&v).and_then(TauxDePas::du_taux) } else { None });
                versement.into_iter().for_each(|x| x.nets.taux_pas = t);
            }
            TypeDeTauxPas::RUBRIQUE => {
                let t = non_lues.code(rub, &v);
                versement.into_iter().for_each(|x| x.nets.type_pas = t);
            }
            S21_50_008 => {
                let id = non_lues.lue(rub, &v, IDENTIFIANT_PAS, droit::pas::IdentifiantDuTauxPas::lire);
                versement.into_iter().for_each(|x| x.nets.identifiant_pas = id.clone());
            }
            S21_50_009 => {
                let m = non_lues.euros(rub, &v);
                versement.into_iter().for_each(|x| x.nets.pas = m);
            }
            S21_51_001 => {
                let Some(x) = versement else { continue };
                let debut = non_lues.jour(rub, &v);
                x.remunerations.push(Remuneration { debut, ..Remuneration::default() });
            }
            S21_51_002 | S21_51_010 | S21_51_011 | S21_51_013 => {
                let Some(r) = versement.and_then(|x| x.remunerations.last_mut()) else { continue };
                match rub {
                    S21_51_002 => r.fin = non_lues.jour(rub, &v),
                    S21_51_010 => r.contrat = non_lues.lue(rub, &v, NUMERO, NumeroContrat::lire),
                    S21_51_011 => r.genre = non_lues.code(rub, &v),
                    _ => r.montant = non_lues.euros(rub, &v),
                }
            }
            TypeDActivite::RUBRIQUE => {
                mesure_ecrite = None;
                let genre = non_lues.code(rub, &v);
                let Some(r) = versement.and_then(|x| x.remunerations.last_mut()) else { continue };
                r.activites.push(Activite { genre, ..Activite::default() });
            }
            // La mesure (53.002) vient avant son unite (53.003) : elle se lit a la fin du bloc, dans la grandeur que son
            // unite dit (`MesureDActivite::lue`).
            // Une mesure qui n'est pas un nombre est une faute, que son unite suive ou non (53.003 est conditionnelle).
            S21_53_002 => mesure_ecrite = non_lues.valeur(rub, &v, "un nombre", socle::forme::Nombre::de_la_norme(&v)).map(|n| (v.clone(), n)),
            UniteDeMesure::RUBRIQUE => {
                let ecrite = mesure_ecrite.take();
                let unite = non_lues.code(rub, &v);
                let Some(a) = versement.and_then(|x| x.remunerations.last_mut()).and_then(|r| r.activites.last_mut()) else { continue };
                a.unite = unite;
                if let (Some(unite), Some((t, n))) = (a.unite, ecrite) {
                    a.mesure = match crate::dsn::MesureDActivite::lue(unite, n) {
                        Ok(m) => Some(m),
                        Err(quoi) => {
                            non_lues.noter(NonLue::Valeur { rubrique: S21_53_002, valeur: t, quoi });
                            None
                        }
                    };
                }
            }
            S21_70_013 => rattachements.push(v),
            BaseAssujettie::RUBRIQUE => {
                let code = non_lues.code(rub, &v);
                let Some(x) = versement else { continue };
                base = code.is_some();
                if let Some(code) = code {
                    // Zero, avant que 78.004 ne le dise : la somme de rien.
                    x.bases.push(BaseLue { code, montant: std::iter::empty::<Montant>().sum(), contrat: None, taxe_apprentissage: None });
                }
                taxe_apprentissage = false;
            }
            // Une cotisation individuelle (bloc 81) de la base en cours : seule la part principale de la taxe
            // d'apprentissage (130) se garde ; un autre code ne se lit pas, et ne refuse rien.
            <CodeCotisation81 as ListeDeLaNorme>::RUBRIQUE => {
                taxe_apprentissage = base && CodeCotisation81::du_code(&v) == Some(CodeCotisation81::TaxeDApprentissage);
            }
            S21_81_003 if taxe_apprentissage => {
                let m = non_lues.euros(rub, &v);
                let Some(b) = versement.filter(|_| base).and_then(|x| x.bases.last_mut()) else { continue };
                if let Some(m) = m {
                    b.taxe_apprentissage = Some(b.taxe_apprentissage.into_iter().sum::<Montant>() + m);
                }
            }
            S21_78_004 | S21_78_006 => {
                let m = if rub == S21_78_004 { non_lues.euros(rub, &v) } else { None };
                let Some(b) = versement.filter(|_| base).and_then(|x| x.bases.last_mut()) else { continue };
                match rub {
                    S21_78_004 => b.montant += m.into_iter().sum::<Montant>(),
                    _ => b.contrat = non_lues.lue(rub, &v, NUMERO, NumeroContrat::lire),
                }
            }
            _ => {}
        }
    }
    for i in &non_lues.sommes {
        versements[*i].sommes_non_lues = true;
    }
    let emetteur_est_l_entreprise = emetteur_siren.is_some() && emetteur_siren == e.siren;
    if emetteur_est_l_entreprise && emetteur_nom.is_some() {
        e.raison_sociale = emetteur_nom;
    }
    premier(&mut e.nic, &nic_siege);
    premier(&mut e.naf, &apet);
    if e.adresse.is_none() && e.code_postal.is_none() {
        (e.adresse, e.code_postal, e.commune) = (adresse_siege, code_postal_siege, commune_siege.or(e.commune));
    }
    // LE COMPTE QUI PAIE (`Banque`), quand tous les versements de la DSN disent le meme compte ; deux comptes, rien (on ne
    // choisit pas). Le dossier de recouvrement France Travail : l'entite d'affectation (20.002) du versement a France
    // Travail, « identifiant attribue par le centre de recouvrement Spectacle (CS suivi de 8 caracteres numeriques) »
    // (p. 155), que le moteur ecrit depuis `france_travail_dossier_recouvrement`.
    let comptes: BTreeSet<(&Bic, &Iban)> = blocs20.iter().filter_map(|b| b.bic.as_ref().zip(b.iban.as_ref())).collect();
    if let (1, Some((bic, iban))) = (comptes.len(), comptes.iter().next()) {
        e.banque = Some(Banque { bic: (*bic).clone(), iban: (*iban).clone() });
    }
    let base = droit::organismes::base()?;
    let france_travail = base.versements.france_travail.organisme.identifie();
    e.france_travail_dossier_recouvrement =
        blocs20.iter().find(|b| b.organisme.is_some() && b.organisme.as_ref() == france_travail && !b.affectation.is_empty()).map(|b| b.affectation.clone());
    // QUI LES ORGANISMES CONTACTENT : le contact chez le declare de type 04 (« recouvrant, entre autres, des cotisations de
    // Securite sociale ») s'il y en a plusieurs, sinon le premier : le `declarant_dsn` de la fiche, que le moteur ecrit la
    // (`dsn.rs`, `type_du_contact`). Sa civilite n'est pas dans ce bloc : elle se lit dans celle du contact de l'emetteur
    // (S10.G00.02.001, `bloc-S10.G00.02.txt` l. 33-40) quand l'emetteur est l'entreprise (meme Siren, comme pour la raison
    // sociale) et que son contact porte le meme nom et prenom (S10.G00.02.002) -- une inference : c'est alors la meme
    // personne.
    let contact = contacts.iter().find(|c| c.qualite.as_deref() == Some(crate::dsn::TYPE_CONTACT_ORDINAIRE)).or(contacts.first());
    if let Some(c) = contact.filter(|c| !c.nom_prenom.trim().is_empty()) {
        let mut d = c.clone();
        if emetteur_est_l_entreprise && nom_emetteur.as_deref() == Some(c.nom_prenom.as_str()) {
            if let Some(civ) = civilite_emetteur {
                d.civilite = Some(civ);
            }
        }
        e.declarant_dsn = Some(d);
    }
    // LE SERVICE DE SANTE AU TRAVAIL : l'identifiant du SPST en S21.G00.11.025 (`dsn::spst_ecrit`), une valeur du
    // referentiel « sst_dpae » de l'Urssaf (fiche consigne 3370, l. 11), devient le code de la fiche
    // (`CodeMedecine::du_referentiel` : MT01, la medecine interne, s'y ecrit MT999). Qu'il soit le code de la DPAE est une
    // inference : les deux viennent du meme referentiel. La lecture prend ce que toute DSN porte : la rubrique existe des
    // la norme 2026 (`norme-dsn/texte/bloc-S21.G00.11.txt` l. 38), ou rien ne dit encore quoi y ecrire (la fiche 3370
    // ne l'attend qu'a partir de P27V01). Une valeur qui n'a pas la forme d'un identifiant du referentiel ne
    // dit donc pas de service et ne met pas la piece en faute : elle ne se lit pas (`NonLue`), la case reste vide, et
    // « Pour demarrer » la demande.
    if let Some(id) = &spst {
        e.medecine_travail = Some(CodeMedecine::du_referentiel(id)?);
    }
    Ok(DsnLue {
        logiciel,
        nature_envoi,
        emetteur: emetteur_siren,
        nature_declaration: nature,
        mois,
        type_declaration,
        fraction,
        ordre,
        remplace,
        depot,
        fichier: fichier.cloned(),
        lignes: lignes.len(),
        versements_organismes,
        entreprise: e,
        individus,
        contrats,
        versements,
        etablissements,
        nic_siege,
        adhesions,
        rattachements,
        rubriques,
        non_lues: non_lues.lues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ce qu'un contrat declare pour le mois et ce qu'il rappelle d'un mois deja declare : un bloc 51 d'une periode
    /// anterieure au mois principal est un rappel (`bloc-S21.G00.51.txt` l. 38-40 ; §2.1.3.6) ; un montant qui n'en est
    /// pas un laisse sa case vide et se note, sans refuser la DSN (ticket #439).
    #[test]
    fn un_contrat_dit_son_mois_et_ses_rappels() {
        let f = "S20.G00.05.005,'01082026'\nS21.G00.30.001,'1850575123456'\nS21.G00.30.002,'FAVART'\nS21.G00.40.001,'01082026'\nS21.G00.40.009,'FA1.26.13'\n\
                 S21.G00.62.001,'31082026'\nS21.G00.50.001,'31082026'\n\
                 S21.G00.51.001,'01082026'\nS21.G00.51.010,'FA1.26.13'\nS21.G00.51.011,'001'\nS21.G00.51.013,'150.50'\n\
                 S21.G00.51.001,'01082026'\nS21.G00.51.010,'FA1.26.13'\nS21.G00.51.011,'001'\nS21.G00.51.013,'49.50'\n\
                 S21.G00.53.001,'01'\nS21.G00.53.002,'2'\nS21.G00.53.003,'37'\n\
                 S21.G00.51.001,'01072026'\nS21.G00.51.010,'FA1.26.13'\nS21.G00.51.011,'001'\nS21.G00.51.013,'30.00'\n\
                 S21.G00.53.001,'01'\nS21.G00.53.002,'1'\nS21.G00.53.003,'37'\n";
        let d = lire(f.as_bytes(), None).unwrap();
        let numero = NumeroContrat::lire("FA1.26.13").unwrap();
        let (mois, rappel) = (d.mesures(0, &numero, false), d.mesures(0, &numero, true));
        let dit = socle::grandeurs::ecrit::sans_zero::dit::<socle::grandeurs::Cachets>;
        assert_eq!((socle::grandeurs::ecrit::norme::montant(mois.brut.unwrap()), dit(mois.cachets), mois.remunere), ("200.00".to_string(), "2".to_string(), true));
        assert_eq!((socle::grandeurs::ecrit::norme::montant(rappel.brut.unwrap()), dit(rappel.cachets)), ("30.00".to_string(), "1".to_string()));
        assert_eq!(d.contrats[0].fin_declaree.map(|j| j.iso()).as_deref(), Some("2026-08-31"));
        let faux = "S20.G00.05.005,'01082026'\nS21.G00.30.001,'1850575123456'\nS21.G00.50.001,'31082026'\nS21.G00.51.001,'01082026'\nS21.G00.51.010,'FA1.26.13'\nS21.G00.51.013,'12,5'\n";
        let faux = lire(faux.as_bytes(), None).unwrap();
        assert_eq!(faux.versements[0].remunerations[0].montant, None);
        assert_eq!(faux.non_lues, vec![NonLue::Valeur { rubrique: S21_51_013, valeur: "12,5".to_string(), quoi: "un montant" }]);
    }

    /// CE QUI FAIT RECONNAITRE UNE DSN (`reconnaitre`) : l'en-tete (S10.G00.00.001), la nature (S20.G00.05.001), le
    /// SIREN (S21.G00.06.001) et le NIC (S21.G00.11.001), d'usage obligatoire dans tous les modeles
    /// (`norme-dsn/texte/tableaux-des-usages.txt` l. 26, 51, 72, 85), chacun ecrit avec une valeur ; une marque d'ordre
    /// d'octets en tete n'y change rien, et une valeur ecrite qui ne se lit pas ne fait pas « pas une DSN ».
    #[test]
    fn une_dsn_se_reconnait_a_son_en_tete_sa_nature_son_siren_et_son_nic() {
        let dsn = |nature: &str, siren: &str| format!("S10.G00.00.001,'LOGICIEL'\n{}S21.G00.06.001,{}\nS21.G00.11.001,'00012'\n", nature, siren);
        let nature = "S20.G00.05.001,'01'\n";
        assert_eq!(reconnaitre(dsn(nature, "'123456789'").as_bytes()), Ok(()));
        assert_eq!(reconnaitre(dsn(nature, "'ABC'").as_bytes()), Ok(()));
        let avec_marque = [b"\xef\xbb\xbf".as_slice(), dsn(nature, "'123456789'").as_bytes()].concat();
        assert_eq!(reconnaitre(&avec_marque), Ok(()));
        let manque = |octets: &[u8]| match reconnaitre(octets) {
            Err(PasUneDsn::Manque(r, _)) => Some(r),
            _ => None,
        };
        assert_eq!(manque(dsn(nature, "''").as_bytes()), Some(S21_06_001));
        assert_eq!(manque(dsn(nature, "'123456789'").replace("S21.G00.06.001,'123456789'\n", "").as_bytes()), Some(S21_06_001));
        assert_eq!(manque(dsn("", "'123456789'").as_bytes()), Some(NatureDeLaDeclaration::RUBRIQUE));
        assert_eq!(reconnaitre(b"S20.G00.05.001,'01'\n"), Err(PasUneDsn::SansEnTete));
    }

    /// UN VERSEMENT DE DEUX CONTRATS attribue a chacun ce que la norme rattache a son numero : ses remunerations
    /// (S21.G00.51.010, `bloc-S21.G00.51.txt` l. 91-98) et ses bases (S21.G00.78.006, `bloc-S21.G00.79.txt` l. 9-14) ;
    /// ses nets (bloc 50) et une base sans numero ne sont a aucun.
    #[test]
    fn un_versement_de_deux_contrats_attribue_a_chacun_ce_qui_le_nomme() {
        let f = "S20.G00.05.005,'01122025'\nS21.G00.30.001,'1800575123456'\nS21.G00.40.001,'05122025'\nS21.G00.40.009,'MO4.25.16'\n\
                 S21.G00.40.001,'19122025'\nS21.G00.40.009,'MO4.25.17'\nS21.G00.50.001,'31122025'\nS21.G00.50.002,'700.00'\n\
                 S21.G00.51.001,'05122025'\nS21.G00.51.010,'MO4.25.16'\nS21.G00.51.011,'001'\nS21.G00.51.013,'525.00'\n\
                 S21.G00.51.001,'19122025'\nS21.G00.51.010,'MO4.25.17'\nS21.G00.51.011,'001'\nS21.G00.51.013,'350.00'\n\
                 S21.G00.78.001,'02'\nS21.G00.78.004,'525.00'\nS21.G00.78.006,'MO4.25.16'\n\
                 S21.G00.78.001,'02'\nS21.G00.78.004,'350.00'\nS21.G00.78.006,'MO4.25.17'\n\
                 S21.G00.78.001,'31'\nS21.G00.78.004,'875.00'\n";
        let p = lire(f.as_bytes(), None).unwrap().paies();
        let dit = |i: usize| (p[i].numero.as_str(), p[i].mesures.brut.map(socle::grandeurs::ecrit::norme::montant), p[i].bases.get(&BaseAssujettie::BrutePlafonnee).copied().map(socle::grandeurs::ecrit::norme::montant), p[i].bases.len(), p[i].nets.is_some(), p[i].avec.iter().map(ToString::to_string).collect::<Vec<String>>());
        assert_eq!(dit(0), ("MO4.25.16", Some("525.00".into()), Some("525.00".into()), 1, false, vec!["MO4.25.17".to_string()]));
        assert_eq!(dit(1), ("MO4.25.17", Some("350.00".into()), Some("350.00".into()), 1, false, vec!["MO4.25.16".to_string()]));
    }
}
