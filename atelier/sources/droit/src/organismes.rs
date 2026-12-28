//! LES ORGANISMES ET LES CONTRATS DE LA DSN d'une compagnie, composes a une date (`mur::organismes`) : ce que la
//! DSN, les signalements, l'amorcage et le contrat ecrit lisent des organismes.
//!
//! Tout se compose a la date lue, depuis les textes livres et la configuration de cette date :
//! - la partie normative (organismes payes, CTP, bloc 08) vient de `donnees/organismes-base.json` (`Base`), la meme
//!   pour toutes ;
//! - les contrats attendus aussi (`contrats` : ceux de toutes les compagnies, puis ceux de la convention en vigueur a
//!   cette date), plus la CASC-SVP (`casc-svp-base.json`, `adhesions::casc_svp`) et les contributions de branche en DSN
//!   que la compagnie doit (`Contexte::contributions_dues`) ;
//! - de la compagnie, seulement ce qui est a elle (`config/organismes.json`, ecrit par Configuration › Organismes et
//!   contrats) : la reference de ses contrats chez l'organisme quand aucun texte ne la donne, l'organisme quand la
//!   branche n'en designe pas, et les identifiants d'adhesion deja attribues.
//!
//! Une compagnie qui n'a rien a saisir (les intermittents d'une 3090 : tous leurs contrats sont donnes par les textes)
//! n'a donc rien a enregistrer. Ce qui manque ne se devine pas : un contrat des permanents sans reference laisse les
//! references des permanents vides (`ParNature`), et la DSN refuse le permanent (`dsn::affiliations`), pas la compagnie.
//!
//! `config/organismes.json` est DATE comme toute la configuration (`fiche::dater`) : sa cle
//! `adhesions_prevoyance` est une liste `{depuis, valeur}`. Les identifiants d'adhesion (S21.G00.15.005) ne bougent
//! jamais : relus dans le fichier, et un identifiant nouveau n'en reprend aucun qu'une autre periode porte.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use socle::date::{Jour, Periode};
use socle::fichiers::CheminRelatif;

/// La table livree des organismes, sous `donnees/`.
pub const BASE: CheminRelatif = CheminRelatif::du_moteur("organismes-base.json");
use socle::echec::R;

use crate::contexte::Contexte;
use crate::fiche::{Datee, Idcc, Lue, Piece};
use crate::avis::CeQueDitLeI;
use crate::source::{regle, regles, Fondement};
use socle::valeur_de_texte::{code_dit_dans, Designation, Mots, MotsDuTexte, ValeurDeTexte};

/// Le premier identifiant d'adhesion libre : ceux d'en dessous sont ceux que les textes donnent (`reference` des
/// contrats de `organismes-base.json`, `identifiant` de la CASC-SVP).
const PREMIER_LIBRE: u32 = 104;

// ------------------------------------------------------------------------------------------ la partie normative

regles! {
    /// `donnees/organismes-base.json`, entier.
    pub struct Base {
        pub versements: Versements,
        pub sans_individu: SansIndividu,
        pub ctp_urssaf: TableCtp,
        pub contrats: Contrats,
        pub hors_dsn: Vec<OrganismeHorsDsn>,
    }
}

regle! {
    /// UN ORGANISME QU'AUCUNE DSN NE PAIE et qui encaisse pourtant une part d'une ligne du bulletin (l'Afdas, qui collecte la
    /// contribution conventionnelle des intermittents) : sa cle, son nom, et le texte qui dit qu'il l'encaisse. Ce qu'il
    /// encaisse, et a quel taux, est un composant de la ligne du bareme (`forme_bareme::ComposantAUnOrganisme`).
    pub struct OrganismeHorsDsn {
        pub nom: MotsDuTexte,
    }
    designe {
        pub cle: CleHorsDsn,
    }
}

crate::cle_opaque! {
    /// LA CLE D'UN ORGANISME QU'AUCUNE DSN NE PAIE, dans `organismes-base.json` (`OrganismeHorsDsn::cle` : `afdas`).
    pub struct CleHorsDsn, "organisme hors DSN";
}

/// L'ORGANISME QUI ENCAISSE UN MONTANT D'UNE PAIE : un organisme que la DSN paie, sous l'identifiant qu'elle lui donne
/// (S21.G00.20.001 d'un versement, `Versement::organisme` ; le delegataire d'une adhesion, S21.G00.15.002), ou un organisme
/// qu'aucune DSN ne paie, sous sa cle dans `organismes-base.json` (`OrganismeHorsDsn`). Il s'ecrit par l'un ou l'autre :
/// une cle de `hors_dsn` est hors DSN, toute autre est l'identifiant de la DSN. Le plan comptable lui donne son compte de
/// tiers ; le journal comptable et l'etat des cotisations par organisme le creditent (`engagement::encaissements`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CleDOrganisme {
    Dsn(OrganismeDeLaDsn),
    HorsDsn(CleHorsDsn),
}

impl CleDOrganisme {
    /// L'organisme ecrit `texte` : la cle d'un organisme hors DSN de la table livree, sinon l'identifiant de la DSN.
    pub fn lire(texte: &str) -> R<CleDOrganisme> {
        if let Some(h) = base()?.hors_dsn.iter().find(|h| h.cle.as_str() == texte) {
            return Ok(CleDOrganisme::HorsDsn(h.cle.clone()));
        }
        OrganismeDeLaDsn::lire(texte).map(CleDOrganisme::Dsn)
    }

    pub fn as_str(&self) -> &str {
        match self {
            CleDOrganisme::Dsn(i) => i.as_str(),
            CleDOrganisme::HorsDsn(h) => h.as_str(),
        }
    }
}

impl std::fmt::Display for CleDOrganisme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for CleDOrganisme {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for CleDOrganisme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = String::deserialize(d)?;
        CleDOrganisme::lire(&texte).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

regles! {
    /// LES ORGANISMES QUE LA DSN PAIE, chacun par ce qu'il encaisse : le code ne recopie aucun de leurs identifiants.
    pub struct Versements {
        pub conges_spectacles: Versement,
        /// L'assurance chomage des intermittents.
        pub france_travail: Versement,
        /// La retraite complementaire du spectacle.
        pub retraite: Versement,
        /// L'institution de prevoyance des contrats des intermittents, de la CASC-SVP et des contributions de branche.
        pub prevoyance: Versement,
        /// L'organisme du bordereau et des CTP.
        pub urssaf: Versement,
    }
}

impl Versements {
    /// Tous, dans l'ordre ou la DSN les ecrit.
    pub fn tous(&self) -> [&Versement; 5] {
        [&self.conges_spectacles, &self.france_travail, &self.retraite, &self.prevoyance, &self.urssaf]
    }
}

regle! {
    /// UN ORGANISME QUE LA DSN PAIE (bloc S21.G00.20) : son identifiant (20.001), son nom, le jour du mois suivant ou il
    /// preleve quand un texte le dit, ses cles de totalisation (les codes 81 qu'il recoit), son adresse quand le contrat
    /// ecrit la nomme ; et, en mots, ce que couvre son versement.
    pub struct Versement {
        pub organisme: OrganismeDeLaDsn,
        pub nom: MotsDuTexte,
        pub jour_de_paiement: Option<socle::mois::JourDUnMois>,
        pub codes81: Vec<crate::code_cotisation::CleDeTotalisation>,
        pub adresse: Option<MotsDuTexte>,
    }
    designe {
        pub objet: Mots,
    }
}

regle! {
    /// Le bloc S20.G00.08 d'un mois sans individu : le code caisse des organismes qui n'ont plus d'individu rattache.
    pub struct SansIndividu {
        pub absence_de_rattachement: Vec<CodeCaisse>,
    }
}

regles! {
    /// La table des CTP du bordereau Urssaf (bloc S21.G00.23), et les lignes du bulletin que ce bordereau recouvre.
    pub struct TableCtp {
        pub lignes: Vec<Ctp>,
        pub lignes_du_bulletin: LignesAuBordereau,
    }
}

regle! {
    /// LES LIGNES DU BULLETIN QUE LE BORDEREAU DE L'URSSAF RECOUVRE ENTIERES : aucune cotisation de la DSN ne les nomme, et
    /// l'Urssaf les encaisse par ses CTP (`engagement::encaissements`). Une ligne du bareme que rien ne nomme ici ni dans
    /// une cotisation n'a pas d'organisme : un test de structure le refuse.
    pub struct LignesAuBordereau {}
    designe {
        pub lignes: Vec<crate::forme_bareme::IdDeCotisation>,
    }
}

/// D'OU UNE LIGNE DU BORDEREAU PREND SON TAUX AT/MP (`taux_at` d'un CTP) : du bareme du mois declare
/// (`declarations::dsn::taux_at_du_ctp`). Une forme de `organismes-base.json`, pas un taux.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TauxAtDuBareme {
    Bareme,
}

impl Designation for TauxAtDuBareme {}

/// UNE RUBRIQUE DE NATURE `X [min,max]` du cahier technique DSN : de `min` a `max` caracteres (comptes en caracteres,
/// non en octets), sans blanc au debut ni a la fin ; l'espace et les lettres accentuees de la table 3.5 sont des
/// caracteres permis (`dsn-cahier-technique-2026.1-formats.txt` l. 6630-6633, 7432-7440). Rien de plus (regle 7).
pub(crate) const fn de_nature_x(texte: &str, min: usize, max: usize) -> bool {
    let o = texte.as_bytes();
    if o.is_empty() || o[0] == b' ' || o[o.len() - 1] == b' ' {
        return false;
    }
    let mut caracteres = 0;
    let mut i = 0;
    while i < o.len() {
        if o[i] & 0xC0 != 0x80 {
            caracteres += 1;
        }
        i += 1;
    }
    caracteres >= min && caracteres <= max
}

/// LE CODE TYPE DE PERSONNEL D'UNE LIGNE DU BORDEREAU URSSAF (S21.G00.23.001) : « X [3,3] Table des Codes Type de
/// Personnel » (cahier technique DSN 2026.1 p. 168, `atelier/reference/norme-dsn/texte/bloc-S21.G00.23.txt` l. 23-27).
/// La table est celle de l'Urssaf (`donnees/urssaf-codes-types-personnel.csv`), datee : qu'un code y soit au jour du
/// bordereau, `documents::bordereau` le juge. La forme est celle du cahier, trois caracteres (`X`), et rien de plus :
/// que la table n'ait que des chiffres ne fonde pas un controle (regle 7).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CodeCtp(std::borrow::Cow<'static, str>);

impl CodeCtp {
    /// Le code ecrit `texte`.
    pub fn lire(texte: &str) -> R<CodeCtp> {
        if !CodeCtp::a_sa_forme(texte) {
            return Err(socle::refus!("CTP {} : un code type de personnel s'écrit de trois caractères.", socle::fichiers::repr(texte)));
        }
        Ok(CodeCtp(std::borrow::Cow::Owned(texte.to_string())))
    }

    const fn a_sa_forme(texte: &str) -> bool {
        de_nature_x(texte, 3, 3)
    }

    /// LE CODE QUE LE MOTEUR NOMME, ecrit en Rust : une constante, dont le compilateur refuse une forme fausse.
    pub const fn du_moteur(code: &'static str) -> CodeCtp {
        assert!(CodeCtp::a_sa_forme(code), "code type de personnel mal forme");
        CodeCtp(std::borrow::Cow::Borrowed(code))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// La table de l'Urssaf l'ecrit en tete de sa ligne (« '027';CONTRIBUTION… », « 060;RR CHOMAGE… »), ou dans la balise de
/// son code (`<codet code="206"`).
impl ValeurDeTexte for CodeCtp {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<CodeCtp, D::Error> {
        CodeCtp::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        texte.starts_with(&format!("'{}';", self)) || texte.starts_with(&format!("{};", self)) || texte.starts_with(&format!("<codet code=\"{}\"", self))
    }
}

impl std::fmt::Display for CodeCtp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for CodeCtp {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<CodeCtp> {
        CodeCtp::lire(&s)
    }
}

impl From<CodeCtp> for String {
    fn from(c: CodeCtp) -> String {
        c.0.into_owned()
    }
}

/// LE FORMAT D'UN CTP dans la table de l'Urssaf (colonne « Format » de `donnees/urssaf-codes-types-personnel.csv`) :
/// il dit si la ligne 23 porte une assiette (S21.G00.23.004) ou un montant (23.005), et comment elle se valorise. Le
/// guide Urssaf de la regularisation, § 1.3 (`atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation.txt`,
/// l. 351-407) : « A, D et K : Taux AT à renseigner » ; « E : Pas de taux AT à renseigner » ; F, « Format utilisé pour
/// déclarer une déduction de cotisation », et R, « Format propre à la déclaration d'une réduction de cotisations sur
/// heures supplémentaires », « ont la particularité de porter un signe négatif » ; « Y : Ce format s'applique uniquement
/// pour le CTP 901 » ; « Z : [...] notamment pour les lignes mobilité (hors VMRR) » ; « V : Taux à renseigner hors taux
/// AT ». B et C sont dans la table, que le tableau du guide ne decrit pas (version 5.2 non plus,
/// `editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt`, l. 345-386) ; le meme guide dit ou leur montant se
/// porte (l. 387-394) : « le montant associé au code type devra systématiquement être porté dans la rubrique 23.004
/// (montant d'assiette), sauf si le CTP [...] est de format "R" ou "F" » : une assiette, comme A. La liste est celle de
/// la table livree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatDeCtp {
    A,
    B,
    C,
    D,
    E,
    F,
    K,
    R,
    V,
    Y,
    Z,
}

impl FormatDeCtp {
    /// Le format ecrit `texte` dans la table, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<FormatDeCtp> {
        Ok(match texte {
            "A" => FormatDeCtp::A,
            "B" => FormatDeCtp::B,
            "C" => FormatDeCtp::C,
            "D" => FormatDeCtp::D,
            "E" => FormatDeCtp::E,
            "F" => FormatDeCtp::F,
            "K" => FormatDeCtp::K,
            "R" => FormatDeCtp::R,
            "V" => FormatDeCtp::V,
            "Y" => FormatDeCtp::Y,
            "Z" => FormatDeCtp::Z,
            _ => return Err(socle::refus!("Format de CTP {} inconnu : la table de l'Urssaf écrit A, B, C, D, E, F, K, R, V, Y ou Z.", socle::fichiers::repr(texte))),
        })
    }

    /// Son nom dans la table.
    pub fn as_str(self) -> &'static str {
        match self {
            FormatDeCtp::A => "A",
            FormatDeCtp::B => "B",
            FormatDeCtp::C => "C",
            FormatDeCtp::D => "D",
            FormatDeCtp::E => "E",
            FormatDeCtp::F => "F",
            FormatDeCtp::K => "K",
            FormatDeCtp::R => "R",
            FormatDeCtp::V => "V",
            FormatDeCtp::Y => "Y",
            FormatDeCtp::Z => "Z",
        }
    }
}

impl std::fmt::Display for FormatDeCtp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// UN ORGANISME QUE LA DSN PAIE, TEL QUE LE BAREME ET LA TABLE LIVREE LE NOMMENT : l'Urssaf, qui est une par region (son SIRET
/// se lit pour chaque etablissement, `urssaf::identifiant`), ou celui qui a le meme identifiant pour toutes les compagnies.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum OrganismeDeLaDsn {
    Urssaf,
    Identifie(IdentifiantDOrganisme),
}

impl OrganismeDeLaDsn {
    const URSSAF: &str = "urssaf";

    /// L'organisme ecrit `texte` : l'Urssaf par son nom, ou par le SIRET de l'une d'elles (une DSN deposee, un plan
    /// comptable que la compagnie a enregistre) ; tout autre, par son identifiant.
    pub fn lire(texte: &str) -> R<OrganismeDeLaDsn> {
        if texte == OrganismeDeLaDsn::URSSAF || crate::urssaf::base()?.a_le_siret(texte) {
            return Ok(OrganismeDeLaDsn::Urssaf);
        }
        IdentifiantDOrganisme::lire(texte).map(OrganismeDeLaDsn::Identifie)
    }

    pub fn as_str(&self) -> &str {
        match self {
            OrganismeDeLaDsn::Urssaf => OrganismeDeLaDsn::URSSAF,
            OrganismeDeLaDsn::Identifie(i) => i.as_str(),
        }
    }

    /// Son identifiant, le meme pour toutes les compagnies ; `None` : l'Urssaf.
    pub fn identifie(&self) -> Option<&IdentifiantDOrganisme> {
        match self {
            OrganismeDeLaDsn::Urssaf => None,
            OrganismeDeLaDsn::Identifie(i) => Some(i),
        }
    }

    /// Ce qu'une DSN en ecrit, l'Urssaf de l'etablissement declare etant `urssaf` (`urssaf::identifiant`).
    pub fn dans_la_dsn<'a>(&'a self, urssaf: &'a IdentifiantDOrganisme) -> &'a IdentifiantDOrganisme {
        match self {
            OrganismeDeLaDsn::Urssaf => urssaf,
            OrganismeDeLaDsn::Identifie(i) => i,
        }
    }
}

impl ValeurDeTexte for OrganismeDeLaDsn {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<OrganismeDeLaDsn, D::Error> {
        OrganismeDeLaDsn::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        match self {
            OrganismeDeLaDsn::Urssaf => texte.contains("Urssaf"),
            OrganismeDeLaDsn::Identifie(i) => i.se_lit_dans(texte),
        }
    }
}

impl Designation for OrganismeDeLaDsn {}

impl std::fmt::Display for OrganismeDeLaDsn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl TryFrom<String> for OrganismeDeLaDsn {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<OrganismeDeLaDsn> {
        OrganismeDeLaDsn::lire(&s)
    }
}

impl From<OrganismeDeLaDsn> for String {
    fn from(o: OrganismeDeLaDsn) -> String {
        o.as_str().to_string()
    }
}

/// L'IDENTIFIANT D'UN ORGANISME DE PROTECTION SOCIALE : celui que la DSN paie (S21.G00.20.001), celui d'une cotisation
/// individuelle (S21.G00.81.002), le code de l'organisme d'une adhesion de prevoyance (S21.G00.15.002). Le cahier
/// technique DSN 2026.1 nomme les deux premiers « Identifiant Organisme de Protection Sociale », « X [2,14] » (p. 154-155,
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.20.txt` l. 25-80 ; p. 306-307, `bloc-S21.G00.81.txt` l. 359-404) :
/// le SIRET de l'Urssaf, de France Travail, de la caisse Congés Spectacles, ou pour un organisme complementaire « code de
/// l'institution de prévoyance, de la mutuelle, de la société d'assurance » (tables PREV, MUT, ASSU, OCI), c'est-a-dire
/// le code de 15.002 (« X [5,9] », p. 151, `bloc-S21.G00.15.txt` l. 45-55), que CCH-13 de 20.001 compare a lui. Une
/// seule notion ; la longueur propre a 15.002 se juge la ou l'adhesion se compose (`composer`). Les tables IVO, ICI,
/// PREV ne sont pas deposees : la forme est celle du cahier, de 2 a 14 caracteres (`X`), et rien de plus (regle 7).
///
/// Identifiant d'organisme : l'organisme de protection sociale que la DSN paie (S21.G00.20.001), d'une cotisation
/// (81.002), d'une adhésion de prévoyance (15.002) : le SIRET de l'Urssaf, de France Travail, de la caisse Congés
/// Spectacles, le code d'une institution (`P0983`), `DGFIP`. Que portent un versement de `organismes-base.json`, un
/// contrat qu'un texte exige, une adhésion, la `org` d'une cotisation DSN du barème, les lignes 81 et les ordres de
/// paiement de la DSN, ce que la lecture d'une DSN garde des blocs 15 et 20, l'organisme et le délégataire qu'un retour
/// de la plate-forme ou un compte rendu d'organisme complémentaire nomme (`envois::retours`). Le code caisse d'un mois sans individu (S20.G00.08.001) est une
/// autre notion.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdentifiantDOrganisme(std::borrow::Cow<'static, str>);

impl IdentifiantDOrganisme {
    /// L'identifiant ecrit `texte`.
    pub fn lire(texte: &str) -> R<IdentifiantDOrganisme> {
        if !IdentifiantDOrganisme::a_sa_forme(texte) {
            return Err(socle::refus!(
                "Organisme {} : l'identifiant d'un organisme de protection sociale s'écrit de 2 à 14 caractères, sans blanc au début ni à la fin.",
                socle::fichiers::repr(texte)
            ));
        }
        Ok(IdentifiantDOrganisme(std::borrow::Cow::Owned(texte.to_string())))
    }

    const fn a_sa_forme(texte: &str) -> bool {
        de_nature_x(texte, 2, 14)
    }

    /// L'IDENTIFIANT QUE LE MOTEUR NOMME, ecrit en Rust : une constante, dont le compilateur refuse une forme fausse.
    pub const fn du_moteur(code: &'static str) -> IdentifiantDOrganisme {
        assert!(IdentifiantDOrganisme::a_sa_forme(code), "identifiant d'organisme mal forme");
        IdentifiantDOrganisme(std::borrow::Cow::Borrowed(code))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ValeurDeTexte for IdentifiantDOrganisme {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<IdentifiantDOrganisme, D::Error> {
        IdentifiantDOrganisme::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        code_dit_dans(texte, self.as_str())
    }
}

impl Designation for IdentifiantDOrganisme {}

impl Designation for CodeCtp {}

impl Designation for CleDOrganisme {}

impl Designation for AdhesionDeLaCotisation {}

impl std::fmt::Display for IdentifiantDOrganisme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IdentifiantDOrganisme {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<IdentifiantDOrganisme> {
        IdentifiantDOrganisme::lire(&s)
    }
}

impl From<IdentifiantDOrganisme> for String {
    fn from(c: IdentifiantDOrganisme) -> String {
        c.0.into_owned()
    }
}

/// LE CODE CAISSE D'UN ORGANISME QUI N'A PLUS D'INDIVIDU RATTACHE (S20.G00.08.001, « Code caisse ») : « Numéro de la
/// caisse destinataire de la DSN sans salarié affilié » (Agirc-Arrco 88, France Travail 93, Congés Spectacles 97…),
/// « Table ODRT », « X [2,6] » (cahier technique DSN 2026.1 p. 140, `atelier/reference/norme-dsn/texte/bloc-S20.G00.08.txt`).
/// Ce n'est pas l'identifiant de l'organisme (`IdentifiantDOrganisme`). La table ODRT n'est pas deposee : la forme est
/// celle du cahier, de 2 a 6 caracteres (`X`), et rien de plus (regle 7).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CodeCaisse(String);

impl CodeCaisse {
    /// Le code ecrit `texte`.
    pub fn lire(texte: &str) -> R<CodeCaisse> {
        if !de_nature_x(texte, 2, 6) {
            return Err(socle::refus!(
                "Code caisse {} : le code d'une caisse sans individu rattaché (S20.G00.08.001) s'écrit de 2 à 6 caractères, sans blanc au début ni à la fin.",
                socle::fichiers::repr(texte)
            ));
        }
        Ok(CodeCaisse(texte.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ValeurDeTexte for CodeCaisse {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<CodeCaisse, D::Error> {
        CodeCaisse::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        code_dit_dans(texte, self.as_str())
    }
}

impl TryFrom<String> for CodeCaisse {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<CodeCaisse> {
        CodeCaisse::lire(&s)
    }
}

impl From<CodeCaisse> for String {
    fn from(c: CodeCaisse) -> String {
        c.0
    }
}

crate::natures::codes_fermes! {
    /// LE QUALIFIANT D'ASSIETTE D'UNE LIGNE DU BORDEREAU (S21.G00.23.002), la liste entiere de la norme (cahier
    /// technique DSN 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.23.txt` l. 33-36 ; relevee dans
    /// `formats-dsn-*-base.json`). Celui de chaque CTP, `organismes-base.json` le dit (`Ctp::qualifiant`).
    QualifiantDAssiette, "Qualifiant d'assiette", "S21.G00.23.002" {
        AutreAssiette = "920",
        AssiettePlafonnee = "921",
    }
}

regle! {
    /// UNE LIGNE DU BORDEREAU URSSAF : le CTP (23.001), et ce que le logiciel y met : son qualifiant d'assiette (23.002), ce qu'il lit (une assiette,
    /// ou un montant), son taux AT/MP, la population qui l'ecrit (`statut`, `nature`) et les seuils d'effectif.
    pub struct Ctp {
        pub code: CodeCtp,
    }
    designe {
        pub qualifiant: QualifiantDAssiette,
        pub assiette: Option<crate::bordereau::AssietteDuBordereau>,
        pub montant: Option<crate::bordereau::MontantDuBordereau>,
        pub taux_at: Option<TauxAtDuBareme>,
        pub statut: Option<crate::fiche::Statut>,
        /// La population : `intermittent` ou `permanent` (`ParNature`).
        #[serde(rename = "nature", default, deserialize_with = "crate::natures::population::option::deserialize")]
        pub population: Option<crate::natures::Paie>,
        /// La ligne ne s'ecrit que ce seuil franchi.
        pub au_dela_de: Option<crate::regles::SeuilNomme>,
        /// La ligne ne s'ecrit que sous ce seuil.
        pub sous: Option<crate::regles::SeuilNomme>,
    }
}

regles! {
    /// LES CONTRATS D'UNE COMPAGNIE : ceux de ses intermittents, que des textes donnent entiers ; ceux de ses permanents,
    /// la prevoyance et la sante, dont sa convention (par IDCC) dit l'organisme, s'il y en a un.
    pub struct Contrats {
        pub intermittents: ContratsDesIntermittents,
        pub permanents: BTreeMap<Idcc, ContratsDesPermanents>,
    }
}

regles! {
    pub struct ContratsDesIntermittents {
        /// La prevoyance de l'accord interbranche.
        pub interbranche: ContratDonne,
        /// Leur sante au travail.
        pub tsintermittents: ContratDonne,
    }
}

regle! {
    /// UN CONTRAT QU'UN TEXTE DONNE ENTIER : sa reference chez l'organisme (S21.G00.15.001), l'organisme (15.002) et le
    /// jour ou il commence ; et, a nous, son nom a l'ecran et l'identifiant de l'adhesion (15.005).
    pub struct ContratDonne {
        pub libelle: ReferenceDeContrat,
        pub organisme: IdentifiantDOrganisme,
        pub depuis: Option<Jour>,
    }
    designe {
        pub nom: Mots,
        pub reference: ReferenceDAdhesion,
    }
}

regles! {
    /// Ce qu'une convention dit de l'organisme de ses permanents, et les options qu'il demande pour leur sante.
    pub struct ContratsDesPermanents {
        pub prevoyance: OrganismeDUnPermanent,
        pub sante: OrganismeDUnPermanent,
        pub options_de_la_sante: Option<Options>,
    }
}

regle! {
    /// L'ORGANISME QU'UNE CONVENTION NOMME POUR UNE GARANTIE DES PERMANENTS, et la reference du contrat s'il n'en a qu'une :
    /// le logiciel les propose, la compagnie ecrit les siens. Aucun organisme : son texte
    /// laisse le choix.
    pub struct OrganismeDUnPermanent {
        pub organisme: Option<IdentifiantDOrganisme>,
        pub libelle: Option<ReferenceDeContrat>,
    }
    designe {
        pub reference: Option<ReferenceDAdhesion>,
    }
}

crate::cle_opaque! {
    /// LA CLE D'UN CONTRAT D'ORGANISME : celle d'un contrat de `organismes-base.json` (`prevoyance_permanents`,
    /// `tsintermittents`), de la CASC-SVP (`casc`), d'une contribution de branche (`contribution_fnas`). Que portent un
    /// contrat qu'un texte exige, une adhesion saisie (`config/organismes.json`), un contrat attendu, la ligne de l'ecran
    /// et la saisie d'`organismes-enregistrer` (`contrats`).
    pub struct CleDeContrat, "clé d'un contrat d'organisme";
}

impl CleDeContrat {
    /// Son role pour un salarie paye au mois ; aucun, un contrat qui n'est pas le sien.
    pub fn role(&self) -> Option<RoleDuContrat> {
        RoleDuContrat::TOUS.into_iter().find(|r| r.cle() == *self)
    }

    /// La cle du contrat d'une contribution de branche : `contribution_` et son nom en minuscules.
    pub fn de_la_contribution(c: &crate::forme_bareme::ContributionDeBranche) -> CleDeContrat {
        CleDeContrat(std::borrow::Cow::Owned(format!("contribution_{}", c.as_str().to_lowercase())))
    }
}

/// La CASC-SVP (`adhesions::casc_svp`).
pub const CASC: CleDeContrat = CleDeContrat::du_moteur("casc");
/// Les contrats des intermittents, dans l'ordre de leur rattachement (S21.G00.70.013).
pub const TSINTERMITTENTS: CleDeContrat = CleDeContrat::du_moteur("tsintermittents");
pub const INTERBRANCHE: CleDeContrat = CleDeContrat::du_moteur("interbranche");
/// Les contrats des permanents, que le contrat ecrit nomme.
pub const PREVOYANCE_PERMANENTS: CleDeContrat = CleDeContrat::du_moteur("prevoyance_permanents");
pub const SANTE_PERMANENTS: CleDeContrat = CleDeContrat::du_moteur("sante_permanents");

/// LE ROLE D'UN CONTRAT D'ORGANISME pour un salarie paye au mois : sa prevoyance, sa sante. Il range le contrat dans la
/// piece d'un permanent (`Attendu::piece`) et ordonne son rattachement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleDuContrat {
    Prevoyance,
    Sante,
}

impl RoleDuContrat {
    /// Les deux, dans l'ordre ou un permanent s'y rattache.
    const TOUS: [RoleDuContrat; 2] = [RoleDuContrat::Prevoyance, RoleDuContrat::Sante];

    /// La cle de son contrat.
    fn cle(self) -> CleDeContrat {
        match self {
            RoleDuContrat::Prevoyance => PREVOYANCE_PERMANENTS,
            RoleDuContrat::Sante => SANTE_PERMANENTS,
        }
    }

    /// Son contrat, a l'ecran.
    fn quoi(self) -> &'static str {
        match self {
            RoleDuContrat::Prevoyance => "Prévoyance des permanents",
            RoleDuContrat::Sante => "Frais de santé des permanents",
        }
    }
}

/// L'ADHESION D'UNE COTISATION : celle sous laquelle se declare sa base 31 (S21.G00.78.005 cite le bloc 70 de cette
/// adhesion). Le bareme la nomme (`CotisationDsn::adhesion`) par le role du contrat d'un permanent (`PREVOYANCE`,
/// `SANTE` : sa reference est celle de la compagnie, que le bareme ne connait pas) ou par la cle d'un contrat des
/// intermittents (`TSINTERMITTENTS`, `INTERBRANCHE`, les contrats que `organismes-base.json` fixe) ; une contribution du
/// mois (la CASC-SVP, une contribution de branche) porte la cle de son adhesion. Un autre nom au bareme refuse a sa
/// lecture. Elle se resout en reference parmi les adhesions de la compagnie (`Organismes::est_de`), puis en place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdhesionDeLaCotisation {
    /// Le contrat de ce role.
    Role(RoleDuContrat),
    /// Le contrat de cette cle (`Adhesion::cle`).
    Contrat(CleDeContrat),
}

impl<'de> Deserialize<'de> for AdhesionDeLaCotisation {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let nom = String::deserialize(d)?;
        Ok(match nom.as_str() {
            "PREVOYANCE" => AdhesionDeLaCotisation::Role(RoleDuContrat::Prevoyance),
            "SANTE" => AdhesionDeLaCotisation::Role(RoleDuContrat::Sante),
            "TSINTERMITTENTS" => AdhesionDeLaCotisation::Contrat(TSINTERMITTENTS),
            "INTERBRANCHE" => AdhesionDeLaCotisation::Contrat(INTERBRANCHE),
            autre => {
                return Err(serde::de::Error::custom(format!(
                    "adhésion d'une cotisation inconnue : {} (connues : PREVOYANCE, SANTE, TSINTERMITTENTS, INTERBRANCHE)",
                    socle::fichiers::repr(autre)
                )))
            }
        })
    }
}

impl std::fmt::Display for AdhesionDeLaCotisation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AdhesionDeLaCotisation::Role(RoleDuContrat::Prevoyance) => write!(f, "PREVOYANCE"),
            AdhesionDeLaCotisation::Role(RoleDuContrat::Sante) => write!(f, "SANTE"),
            AdhesionDeLaCotisation::Contrat(cle) => write!(f, "{}", cle.as_str().to_uppercase()),
        }
    }
}

regles! {
    /// LES CODES OPTION (S21.G00.70.004) QUE L'ORGANISME DEMANDE POUR LA SANTE D'UN PERMANENT : le texte qui les fait
    /// demander, et ceux du regime general, par niveau de garantie. Ceux du regime local d'Alsace-Moselle ne sont dans
    /// aucun texte depose.
    pub struct Options {
        pub demandees: Fondement,
        pub regime_general: BTreeMap<crate::forme_bareme::NiveauDeGarantie, Niveau>,
    }
}

regle! {
    /// Les codes option d'un niveau : seul (`isole`), ou avec un conjoint ou des enfants (`famille`).
    pub struct Niveau {
        pub isole: CodeOption,
        pub famille: CodeOption,
    }
}

/// LE CODE D'UNE OPTION (S21.G00.70.004), tel que la fiche de parametrage de l'organisme l'ecrit (« NIV1/I/GE »).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CodeOption(String);

impl CodeOption {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ValeurDeTexte for CodeOption {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<CodeOption, D::Error> {
        CodeOption::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        code_dit_dans(texte, &self.0)
    }
}

impl ContratsDesPermanents {
    /// Ce que la convention dit de l'organisme de cette garantie.
    pub fn de(&self, role: RoleDuContrat) -> &OrganismeDUnPermanent {
        match role {
            RoleDuContrat::Prevoyance => &self.prevoyance,
            RoleDuContrat::Sante => &self.sante,
        }
    }
}

impl OrganismeDUnPermanent {
    /// Ce que le « i » de sa case en dit, avec les mots de la convention.
    fn i(&self) -> CeQueDitLeI {
        CeQueDitLeI::regle(
            match self.organisme {
                Some(_) => crate::detail!("Votre convention nomme cet organisme. Si votre contrat est chez un autre, écrivez le sien."),
                None => crate::detail!("Votre convention vous laisse choisir l'organisme."),
            },
            &self.source,
        )
    }
}

impl Base {
    /// LE NOM DE L'ORGANISME `cle` : celui de son versement (`Versement::nom`), celui de l'organisme hors DSN, ou, pour
    /// le delegataire d'une adhesion que la table des versements n'a pas, son identifiant.
    pub fn nom(&self, cle: &CleDOrganisme) -> String {
        match cle {
            CleDOrganisme::Dsn(id) => match self.versement(id) {
                Some(v) => v.nom.to_string(),
                None => format!("Organisme {}", id),
            },
            CleDOrganisme::HorsDsn(h) => match self.hors_dsn.iter().find(|x| x.cle == *h) {
                Some(x) => x.nom.to_string(),
                None => format!("Organisme {}", h),
            },
        }
    }
}

/// LA LECTURE DE `donnees/organismes-base.json`, rangé dans le programme, la seule, une fois par processus.
pub fn base() -> R<Arc<Base>> {
    static CACHE: OnceLock<Arc<Base>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/organismes-base.json"), socle::du_logiciel!("La table livrée des organismes ne se lit pas."), une_cle_un_versement)
}

/// UNE CLE DE TOTALISATION VA A UN SEUL VERSEMENT : la DSN fait le montant d'un versement des totaux dont la cle y va, et
/// le journal comptable credite cet organisme (`Organismes::versement_de_la_cle`, le premier qui la recoit) ; une cle que
/// deux versements recevraient retirerait au second ce qui lui est du. La table livree qui en porte une se refuse.
fn une_cle_un_versement(b: Base) -> R<Base> {
    for (i, v) in b.versements.tous().iter().enumerate() {
        for w in &b.versements.tous()[i + 1..] {
            if let Some(k) = v.codes81.iter().find(|k| w.codes81.contains(k)) {
                return Err(socle::echec::erreur(
                    socle::echec::Classe::DefautDuLogiciel,
                    format!(socle::du_logiciel!("La table livrée des organismes donne la clé de totalisation {} à deux versements ({} et {})."), k, v.organisme, w.organisme),
                ));
            }
        }
    }
    Ok(b)
}

impl Base {
    /// Les contrats que des textes donnent entiers a toute compagnie, sous leur cle.
    fn donnes(&self) -> [(CleDeContrat, &ContratDonne); 2] {
        [(INTERBRANCHE, &self.contrats.intermittents.interbranche), (TSINTERMITTENTS, &self.contrats.intermittents.tsintermittents)]
    }

    /// Ce que la convention `idcc` dit des contrats de ses permanents ; rien, si elle n'en dit rien.
    pub fn permanents(&self, idcc: Option<&Idcc>) -> Option<&ContratsDesPermanents> {
        idcc.and_then(|i| self.contrats.permanents.get(i))
    }

    /// Les options que l'organisme demande sous le contrat de reference `libelle` (S21.G00.15.001), pour la convention
    /// `idcc` quand la fiche la dit : celui que la convention nomme pour la sante.
    pub fn options(&self, idcc: Option<&Idcc>, libelle: &str) -> Option<&Options> {
        let p = self.permanents(idcc)?;
        p.options_de_la_sante.as_ref().filter(|_| p.sante.libelle.as_ref().is_some_and(|l| l.as_str() == libelle))
    }

    /// Le versement de l'organisme `organisme`.
    pub fn versement(&self, organisme: &OrganismeDeLaDsn) -> Option<&Versement> {
        self.versements.tous().into_iter().find(|v| v.organisme == *organisme)
    }
}

// ------------------------------------------------------------------------------------------ ce que la compagnie saisit

/// `config/organismes.json` : ce que la compagnie a saisi (Configuration › Organismes et contrats), date. Ecrit par
/// `compagnie::organismes`, lu par `saisis`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FichierOrganismes {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adhesions_prevoyance: Option<Vec<Datee<Vec<Adhesion>>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quoi: Option<String>,
}

/// UNE ADHESION DE PREVOYANCE OU DE SANTE (bloc S21.G00.15) : le contrat (`cle`), sa reference (15.001), l'organisme
/// (15.002), son identifiant (15.005), et ses dates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adhesion {
    pub cle: CleDeContrat,
    pub libelle: ReferenceDeContrat,
    pub delegataire: IdentifiantDOrganisme,
    /// Son type, que la DSN ne lisait pas : une cle retiree.
    #[serde(default, skip_serializing, deserialize_with = "socle::forme::non_lue")]
    pub r#type: socle::forme::NonLue,
    pub reference: ReferenceDAdhesion,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contribution: Option<crate::forme_bareme::ContributionDeBranche>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depuis: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jusqu_a: Option<Jour>,
}

impl Adhesion {
    /// L'adhesion vaut-elle pour la periode `p` (`adhesions::en_vigueur`) ?
    pub fn en_vigueur(&self, p: &Periode) -> bool {
        crate::adhesions::en_vigueur(self.depuis, self.jusqu_a, p)
    }
}

crate::cle_opaque! {
    /// LA REFERENCE D'UNE ADHESION (S21.G00.15.005, l'« identifiant technique Adhésion », que le bloc 70 d'un salarie
    /// cite en S21.G00.70.013) : celle que le moteur attribue a une adhesion (`Adhesion.reference`), qu'un texte fixe
    /// (`ContratDonne.reference`, la CASC-SVP) ; un rattachement les cite (`Rattachement.references`), les ecrivains des blocs
    /// 15 et 70 l'ecrivent, les relectures d'une DSN que le moteur ecrit la lisent (`declarations::dsn`).
    ///
    /// Référence d'une adhésion : S21.G00.15.005, l'« identifiant technique Adhésion », que le bloc 70 d'un salarié
    /// cite en S21.G00.70.013 : une clé du logiciel (`droit::cle_opaque!`). Que portent l'adhésion
    /// (`Adhesion.reference`), un contrat que le texte fixe (`ContratDonne.reference`, la CASC-SVP), un rattachement
    /// (`Rattachement.references`), une affiliation et la contribution d'un mois (`declarations::dsn`), les écrivains
    /// des blocs 15 et 70, et les relectures d'une DSN que le moteur écrit (les affiliations d'un versement écrit ou
    /// déclaré, les composants de versement). Une DSN d'un autre logiciel la lit en texte (`declarations::dsn_lue`), au
    /// mieux.
    pub struct ReferenceDAdhesion, "référence d'adhésion";
}

/// « Cet identifiant est interne au message DSN » : un numero a nous.
/// LA REFERENCE D'UN CONTRAT CHEZ L'ORGANISME (S21.G00.15.001, la « référence contrat » de la fiche de parametrage DSN) :
/// de 1 a 30 caracteres (le cahier technique), la seule regle, ecrite une fois (`bornee`). Celle que la compagnie saisit
/// se range (sans blancs de bord, en capitales : `saisie`) ; celle qu'un texte donne (`du_contrat`) ou que
/// `config/organismes.json` garde (`Adhesion.libelle`, sa lecture) se lit telle qu'elle est.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceDeContrat(String);

impl ReferenceDeContrat {
    /// LA REGLE DU CAHIER TECHNIQUE (S21.G00.15.001, de 1 a 30 caracteres), la seule : la reference `texte` telle qu'elle
    /// est ; sinon, ce qui la refuse, en mots (« « X » dépasse 30 caractères, ce que la DSN n'admet pas. »).
    fn bornee(texte: String) -> Result<ReferenceDeContrat, String> {
        match texte.chars().count() {
            0 => Err("la référence du contrat est vide.".to_string()),
            n if n > 30 => Err(format!("« {} » dépasse 30 caractères, ce que la DSN n'admet pas.", texte)),
            _ => Ok(ReferenceDeContrat(texte)),
        }
    }

    /// La reference saisie `texte`, sans ses blancs autour et en capitales ; des blancs seuls ne disent rien (`None`).
    pub fn saisie(texte: &str) -> R<Option<ReferenceDeContrat>> {
        let Some(t) = rangee(texte) else { return Ok(None) };
        match ReferenceDeContrat::bornee(t) {
            Ok(r) => Ok(Some(r)),
            Err(pourquoi) => Err(socle::refus!("La référence du contrat {}", pourquoi)),
        }
    }

    /// La reference `texte` du contrat `quoi`, telle que le texte ou la compagnie la donnent ; le refus nomme le contrat.
    pub fn du_contrat(quoi: &str, texte: String) -> R<ReferenceDeContrat> {
        ReferenceDeContrat::bornee(texte).map_err(|pourquoi| socle::refus!("{} : {}", quoi, pourquoi))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ReferenceDeContrat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl ValeurDeTexte for ReferenceDeContrat {
    fn lue<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ReferenceDeContrat, D::Error> {
        ReferenceDeContrat::deserialize(d)
    }

    fn se_lit_dans(&self, texte: &str) -> bool {
        code_dit_dans(texte, &self.0)
    }
}

/// Elle s'ecrit comme son texte.
impl Serialize for ReferenceDeContrat {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

/// Elle se lit telle qu'elle est ecrite, dans sa regle (`bornee`).
impl<'de> Deserialize<'de> for ReferenceDeContrat {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<ReferenceDeContrat, D::Error> {
        ReferenceDeContrat::bornee(String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

/// Une case saisie d'un contrat, sans ses blancs autour et en capitales ; des blancs seuls ne disent rien.
fn rangee(texte: &str) -> Option<String> {
    Some(texte.trim()).filter(|t| !t.is_empty()).map(str::to_uppercase)
}

/// Ce que l'ecran saisit d'un contrat (`organismes-enregistrer`, `contrats` : cle -> saisie) : sa reference chez
/// l'organisme et le code de l'organisme, chacun lu dans son type a la porte (`Saisie::lue`). Une case vide est absente
/// ou nulle ; `""` et des blancs seuls se refusent a la porte (`TexteDit`).
#[derive(Debug, Clone, Default)]
pub struct Saisie {
    pub libelle: Option<ReferenceDeContrat>,
    pub organisme: Option<IdentifiantDOrganisme>,
}

/// La saisie d'un contrat telle que la charge l'ecrit.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaisieEcrite {
    libelle: Option<socle::forme::TexteDit>,
    organisme: Option<socle::forme::TexteDit>,
}

impl Saisie {
    /// LA SAISIE D'UN CONTRAT, sa seule porte : la reference (`ReferenceDeContrat::saisie`) et le code de l'organisme,
    /// sans blancs autour et en capitales (`IdentifiantDOrganisme::lire`) ; des blancs seuls ne disent rien. Les fautes
    /// des deux cases se disent ensemble.
    pub fn lue(libelle: Option<&str>, organisme: Option<&str>) -> R<Saisie> {
        let libelle = match libelle {
            Some(l) => ReferenceDeContrat::saisie(l),
            None => Ok(None),
        };
        let organisme = match organisme.and_then(rangee) {
            // Les longueurs du cahier technique (S21.G00.15.002) : cinq (« Pnnnn »), six (« Axxxxx ») ou neuf caracteres.
            Some(o) if !matches!(o.chars().count(), 5 | 6 | 9) || o.contains(char::is_whitespace) => {
                Err(socle::refus!("Le code de l'organisme (« {} ») a 5, 6 ou 9 caractères sans espace, comme P0983 pour Audiens. Il est sur le certificat d'adhésion et la fiche de paramétrage DSN.", o))
            }
            Some(o) => IdentifiantDOrganisme::lire(&o).map(Some),
            None => Ok(None),
        };
        match (libelle, organisme) {
            (Ok(libelle), Ok(organisme)) => Ok(Saisie { libelle, organisme }),
            (Err(e), Ok(_)) | (Ok(_), Err(e)) => Err(e),
            (Err(a), Err(b)) => Err(socle::refus!("{} ; {}", a.phrase, b.phrase)),
        }
    }
}

/// LES SAISIES DES CONTRATS D'UNE CHARGE (`organismes-enregistrer`, `contrats` : cle -> saisie), chacune lue a sa porte
/// (`Saisie::lue`) : les fautes de toutes se disent ensemble, chacune apres la cle de son contrat ; une seule refuse la
/// charge.
#[derive(Debug, Clone, Default)]
pub struct Saisies(pub BTreeMap<CleDeContrat, Saisie>);

impl<'de> Deserialize<'de> for Saisies {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Saisies, D::Error> {
        // Un contrat nul ne dit rien : ses deux cases sont vides.
        let ecrites = BTreeMap::<CleDeContrat, Option<SaisieEcrite>>::deserialize(d)?;
        let mut lues = BTreeMap::new();
        let mut fautes = Vec::new();
        for (cle, s) in ecrites {
            let (libelle, organisme) = match &s {
                Some(s) => (s.libelle.as_deref(), s.organisme.as_deref()),
                None => (None, None),
            };
            match Saisie::lue(libelle, organisme) {
                Ok(lue) => {
                    lues.insert(cle, lue);
                }
                Err(e) => fautes.push(format!("{} : {}", cle, e.phrase)),
            }
        }
        match fautes.is_empty() {
            true => Ok(Saisies(lues)),
            false => Err(serde::de::Error::custom(fautes.join(" ; "))),
        }
    }
}

/// Le numero d'une reference d'adhesion (S21.G00.15.005) : une reference qui n'en est pas un se refuse.
fn numero_de_reference(reference: &ReferenceDAdhesion) -> R<u32> {
    reference.as_str().parse::<u32>().map_err(|_| {
        socle::refus!("La référence d'adhésion « {} » (S21.G00.15.001) n'est pas un nombre : la corriger dans les organismes de la compagnie.", reference)
    })
}

/// Ce que la compagnie a saisi dans `fichier` (`config/organismes.json`, que le mur lit : `mur::fichier_organismes`), a
/// la date du contexte (rien s'il n'y a rien), et les identifiants d'adhesion qu'une
/// periode quelconque du fichier porte. Le fichier ne porte que ce qu'aucun texte ne donne : de lui ne se lisent que les
/// adhesions, et une adhesion qui recopie un contrat qu'un texte donne entier (`donnes_par_un_texte`) n'est pas une
/// saisie, sous quelque convention qu'on lise. Son identifiant reste pris : il a pu partir dans une DSN.
pub fn saisis(ctx: &Contexte, fichier: &FichierOrganismes) -> R<(Vec<Adhesion>, Vec<u32>)> {
    let Some(liste) = fichier.adhesions_prevoyance.as_deref() else { return Ok((Vec::new(), Vec::new())) };
    let prises = liste
        .iter()
        .flat_map(|e| e.valeur.dite().into_iter().flatten())
        .map(|a| numero_de_reference(&a.reference))
        .collect::<R<Vec<u32>>>()?;
    let au = crate::fiche::valeur_au(liste,&ctx.lue_au);
    let textes = donnes_par_un_texte()?;
    let adhesions: Vec<Adhesion> = au
        .dite()
        .into_iter()
        .flatten()
        .filter(|a| {
            let libelle = a.libelle.as_str().trim().to_uppercase();
            !textes.contains(&libelle) && !a.contribution.as_ref().is_some_and(|c| c.est_le_libelle(&libelle))
        })
        .cloned()
        .collect();
    Ok((adhesions, prises))
}

/// Les references de contrat (S21.G00.15.001) qu'un texte livre donne entieres : celles des contrats des intermittents
/// (`organismes-base.json`) et celle de la CASC-SVP (`casc-svp-base.json`). Une contribution de branche se reconnait a son
/// nom (`saisis`).
fn donnes_par_un_texte() -> R<Vec<String>> {
    let base = base()?;
    let mut out: Vec<String> = base.donnes().iter().map(|(_, c)| c.libelle.as_str().to_uppercase()).collect();
    let l = crate::adhesions::casc_svp_base()?.dsn.contrat.as_str().trim().to_uppercase();
    if !l.is_empty() {
        out.push(l);
    }
    Ok(out)
}

// ------------------------------------------------------------------------------------------ les contrats attendus

/// UN CONTRAT ATTENDU d'une compagnie a une date : un contrat qu'un texte donne entier (`ContratDonne`), la CASC-SVP, une
/// contribution de branche du bareme, la prevoyance ou la sante de ses permanents. `libelle_defaut` : la reference que l'ecran propose quand rien n'est saisi.
#[derive(Debug, Clone)]
pub struct Attendu {
    pub cle: CleDeContrat,
    pub role: Option<RoleDuContrat>,
    pub libelle: Option<String>,
    pub libelle_defaut: Option<String>,
    pub reference: Option<ReferenceDAdhesion>,
    pub depuis: Option<Jour>,
    pub beneficiaires: String,
    pub quoi: String,
    pub organisme: Option<IdentifiantDOrganisme>,
    pub organisme_fixe: bool,
    pub contribution: Option<crate::forme_bareme::ContributionDeBranche>,
    pub note: Option<String>,
    /// Ce que sa convention en dit, pour le « i » de sa case.
    pub i: Option<CeQueDitLeI>,
    /// Ce qui empeche de savoir si la compagnie doit la contribution (l'effectif, son CSE : `bareme::contributions_dues`) :
    /// la ligne de l'ecran montre le contrat avec cette demande ; il ne se compose que si une adhesion le nomme deja
    /// (`composer`), et la DSN refuse (`dsn::contributions_dsn`).
    pub demande: Option<socle::echec::Echec>,
}

impl Attendu {
    /// Le contrat qu'un texte donne entier aux intermittents.
    fn donne(cle: CleDeContrat, c: &ContratDonne) -> Attendu {
        Attendu {
            cle,
            role: None,
            libelle: Some(c.libelle.to_string()),
            libelle_defaut: None,
            reference: Some(c.reference.clone()),
            depuis: c.depuis,
            beneficiaires: crate::natures::Paie::Activite.au_pluriel().to_string(),
            quoi: c.nom.as_str().to_string(),
            organisme: Some(c.organisme.clone()),
            organisme_fixe: true,
            contribution: None,
            note: None,
            i: None,
            demande: None,
        }
    }

    /// Le contrat des permanents pour cette garantie : ce que la convention en nomme se propose, la compagnie ecrit le sien.
    fn d_un_permanent(role: RoleDuContrat, dit: Option<&OrganismeDUnPermanent>) -> Attendu {
        Attendu {
            cle: role.cle(),
            role: Some(role),
            libelle: None,
            libelle_defaut: dit.and_then(|d| d.libelle.as_ref()).map(ReferenceDeContrat::to_string),
            reference: dit.and_then(|d| d.reference.clone()),
            depuis: None,
            beneficiaires: crate::natures::Paie::Mensuelle.au_pluriel().to_string(),
            quoi: role.quoi().to_string(),
            organisme: dit.and_then(|d| d.organisme.clone()),
            organisme_fixe: false,
            contribution: None,
            note: None,
            i: dit.map(OrganismeDUnPermanent::i),
            demande: None,
        }
    }
}

/// Le texte d'un champ facultatif, sans ses blancs ; `None` s'il manque ou n'ecrit que des blancs.
fn net(s: &Option<String>) -> Option<String> {
    s.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

impl Attendu {
    /// La reference donnee par le texte, sans ses blancs ; `None` s'il n'en donne pas.
    pub fn libelle_donne(&self) -> Option<String> {
        net(&self.libelle)
    }

    /// SA PIECE : un contrat qui a un role (`prevoyance`, `sante`) est une affiliation d'un salarie paye au mois, que
    /// seul son calcul rattache (`par_nature.permanent`, dans l'ordre de ses roles) : la piece d'un permanent. Son role la
    /// dit ; aucune etiquette.
    pub fn piece(&self) -> Option<Piece> {
        self.role.map(|_| Piece::Permanent)
    }

    /// Le contrat vaut-il pour la periode (`adhesions::en_vigueur`) ?
    pub fn couvre(&self, p: &Periode) -> bool {
        crate::adhesions::en_vigueur(self.depuis, None, p)
    }
}

/// Les contrats que cette compagnie declare a la date du contexte, dans l'ordre ou ils se presentent.
pub fn attendus(ctx: &Contexte) -> R<Vec<Attendu>> {
    let idcc = ctx.entreprise.idcc.dite();
    let base = base()?;
    let mut out: Vec<Attendu> = base.donnes().into_iter().map(|(cle, c)| Attendu::donne(cle, c)).collect();
    // L'exemption de la CASC-SVP se lit avec l'effectif de l'annee du contexte (le mois que l'on compose), pas du jour.
    if let Some(casc) = crate::adhesions::casc_svp(&ctx.entreprise, &ctx.effectif()?, ctx.lue_au.annee())? {
        out.push(Attendu {
            cle: CASC,
            libelle: Some(casc.libelle.to_string()),
            reference: Some(casc.reference),
            beneficiaires: "tous les salariés".into(),
            quoi: "CASC-SVP (activités sociales et culturelles)".into(),
            organisme: Some(casc.delegataire),
            organisme_fixe: true,
            role: None,
            libelle_defaut: None,
            depuis: None,
            contribution: None,
            note: None,
            i: None,
            demande: None,
        });
    }
    // Les contributions de branche que la compagnie doit en DSN (`Contexte::contributions_dues`) : celle dont on ne sait
    // pas encore si elle est due garde sa ligne, avec ce qui manque pour le savoir ; une panne remonte.
    for (c, inconnue) in ctx.contributions_dues(&ctx.lue_au)? {
        let demande = match inconnue {
            Some(e) if !e.dit_un_manque() => return Err(e),
            autre => autre,
        };
        let nom = c.contribution.clone();
        out.push(Attendu {
            cle: CleDeContrat::de_la_contribution(&nom),
            contribution: Some(nom.clone()),
            libelle_defaut: Some(nom.to_string()),
            beneficiaires: "selon le contrat".into(),
            quoi: format!("Contribution {}", nom),
            organisme: base.versements.prevoyance.organisme.identifie().cloned(),
            organisme_fixe: true,
            role: None,
            libelle: None,
            reference: None,
            depuis: None,
            i: None,
            note: Some(format!("En DSN depuis {}.", c.en_dsn_depuis.libelle(socle::mois::Graphie::Accentuee))),
            demande,
        });
    }
    // La prevoyance et la sante des permanents, de toute compagnie dont la convention est dite.
    if idcc.is_some() {
        let dit = base.permanents(idcc);
        out.extend(RoleDuContrat::TOUS.into_iter().map(|r| Attendu::d_un_permanent(r, dit.map(|d| d.de(r)))));
    }
    Ok(out)
}

/// L'adhesion saisie qui tient ce contrat : par sa cle, son identifiant fixe, ou sa contribution.
fn en_place<'a>(spec: &Attendu, saisi: &'a [Adhesion]) -> Option<&'a Adhesion> {
    if let Some(a) = saisi.iter().find(|a| a.cle == spec.cle) {
        return Some(a);
    }
    if let Some(reference) = &spec.reference {
        return saisi.iter().find(|a| a.reference == *reference);
    }
    let contribution = spec.contribution.as_ref()?;
    saisi.iter().find(|a| a.contribution.as_ref().is_some_and(|c| c.est(contribution)) || contribution.est_le_libelle(a.libelle.as_str()))
}

/// UNE LIGNE DE L'ECRAN (`organismes-contrats`) : ce que le contrat couvre, et ce qui vaut (le texte quand il le donne,
/// sinon la saisie).
#[derive(Debug, Clone, Serialize)]
pub struct Ligne {
    pub cle: CleDeContrat,
    pub quoi: String,
    pub beneficiaires: String,
    /// `None` : ni le texte ni la compagnie ne la disent encore.
    pub libelle: Option<String>,
    pub libelle_fixe: bool,
    /// La convention propose cette reference, et la compagnie n'en a saisi aucune.
    #[serde(skip)]
    pub libelle_propose: bool,
    /// `None` : ni le texte ni la compagnie ne le disent encore.
    pub organisme: Option<IdentifiantDOrganisme>,
    pub organisme_fixe: bool,
    /// Sa piece (`Attendu::piece`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub piece: Option<Piece>,
    pub depuis: Option<socle::date::Jour>,
    pub note: Option<String>,
    /// Sa case a-t-elle un « i » (`Attendu::i`) ?
    #[serde(skip)]
    pub a_un_i: bool,
    /// Ce qui manque pour savoir si la compagnie doit le contrat (`Attendu::demande`), dit a la personne.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demande: Option<String>,
}

/// La ligne de l'ecran d'un contrat attendu, sous ce que la compagnie a saisi : ce que le texte donne, sinon ce qu'elle
/// a saisi, sinon ce que le contrat propose (`libelle_defaut`, l'organisme de la contribution).
pub fn ligne(spec: &Attendu, saisi: &[Adhesion]) -> Ligne {
    let place = en_place(spec, saisi);
    let saisie = |t: &str| Some(t.trim().to_string()).filter(|s| !s.is_empty());
    let libelle_fixe = spec.libelle_donne().is_some();
    let libelle = match spec.libelle_donne() {
        Some(donne) => Some(donne),
        None => place.and_then(|a| saisie(a.libelle.as_str())).or_else(|| net(&spec.libelle_defaut)),
    };
    let organisme = if spec.organisme_fixe {
        spec.organisme.clone()
    } else {
        place.map(|a| a.delegataire.clone()).or_else(|| spec.organisme.clone())
    };
    Ligne {
        cle: spec.cle.clone(),
        quoi: spec.quoi.trim().to_string(),
        beneficiaires: spec.beneficiaires.trim().to_string(),
        libelle_propose: spec.role.is_some() && place.is_none() && libelle.is_some(),
        libelle,
        libelle_fixe,
        organisme,
        organisme_fixe: spec.organisme_fixe,
        piece: spec.piece(),
        depuis: spec.depuis,
        note: net(&spec.note),
        a_un_i: spec.i.is_some(),
        demande: spec.demande.as_ref().map(|e| e.phrase.clone()),
    }
}

// ------------------------------------------------------------------------------------------ la composition

/// Ce qu'une nature de contrat rattache (S21.G00.70.013) : les identifiants de ses adhesions, dans l'ordre que le
/// socle attend (pour un permanent, la prevoyance puis la sante), ou pourquoi elles manquent.
#[derive(Debug, Clone, PartialEq)]
pub struct Rattachement {
    pub references: Vec<ReferenceDAdhesion>,
    pub a_confirmer: Option<&'static str>,
}

/// Les rattachements de chaque nature : les intermittents, les permanents.
#[derive(Debug, Clone, PartialEq)]
pub struct ParNature {
    pub intermittent: Rattachement,
    pub permanent: Rattachement,
}

impl ParNature {
    /// Les populations, dans l'ordre : l'intermittent (a l'activite), le permanent (au mois).
    pub fn natures(&self) -> [(crate::natures::Paie, &Rattachement); 2] {
        [(crate::natures::Paie::Activite, &self.intermittent), (crate::natures::Paie::Mensuelle, &self.permanent)]
    }

    /// Le rattachement de la section `section` (`Nature::section_des_organismes`).
    pub fn de(&self, section: crate::natures::Paie) -> &Rattachement {
        match section {
            crate::natures::Paie::Activite => &self.intermittent,
            crate::natures::Paie::Mensuelle => &self.permanent,
        }
    }
}

/// Pourquoi les permanents n'ont pas de rattachement.
const PERMANENTS_A_SAISIR: &str = "La prévoyance et la santé des permanents ne sont pas toutes deux saisies : un permanent \
est refusé tant qu'elles manquent.";

/// LES ORGANISMES COMPOSES d'une compagnie a une date : la partie normative (`base`), ses adhesions (bloc S21.G00.15,
/// dans l'ordre de leurs identifiants) et ce que chaque nature rattache.
#[derive(Debug, Clone)]
pub struct Organismes {
    pub base: Arc<Base>,
    pub adhesions_prevoyance: Vec<Adhesion>,
    pub par_nature: ParNature,
}

impl Organismes {
    /// Les organismes que la DSN paie (bloc S21.G00.20).
    pub fn versements(&self) -> [&Versement; 5] {
        self.base.versements.tous()
    }

    /// L'Urssaf, l'organisme du bordereau, de la DOETH et de la CSA (S21.G00.82.005).
    pub fn urssaf(&self) -> &Versement {
        &self.base.versements.urssaf
    }

    /// Ce versement est-il celui de l'Urssaf ?
    pub fn est_urssaf(&self, v: &Versement) -> bool {
        v.organisme == OrganismeDeLaDsn::Urssaf
    }

    /// LE VERSEMENT QUI RECOIT LA CLE DE TOTALISATION `cle` (`Versement::codes81`) : la DSN y verse le total des
    /// cotisations de cette cle (bloc S21.G00.20), et le journal comptable credite cet organisme de ce qui y va
    /// (`engagement::encaissements`). `None` : aucun versement ne la recoit (le bordereau Urssaf la porte par ses CTP).
    pub fn versement_de_la_cle(&self, cle: &crate::code_cotisation::CleDeTotalisation) -> Option<&Versement> {
        self.versements().into_iter().find(|v| v.codes81.contains(cle))
    }

    /// L'ADHESION SOUS LAQUELLE LA DSN DECLARE LA CONTRIBUTION DE BRANCHE `nom` (`contributions_dsn` du bareme) : celle
    /// dont le contrat la porte, ou dont le libelle la nomme. Son delegataire (S21.G00.15.002) l'encaisse.
    pub fn adhesion_de_la_contribution(&self, nom: &crate::forme_bareme::ContributionDeBranche) -> Option<&Adhesion> {
        self.adhesions_prevoyance.iter().find(|a| a.contribution.as_ref().is_some_and(|c| c.est(nom)) || nom.est_le_libelle(a.libelle.as_str()))
    }

    /// L'ADHESION DE REFERENCE DE CONTRAT `contrat` (S21.G00.15.001 : la CASC-SVP, `adhesions::CascDsn::contrat`).
    pub fn adhesion_du_contrat(&self, contrat: &ReferenceDeContrat) -> Option<&Adhesion> {
        self.adhesions_prevoyance.iter().find(|a| a.libelle.as_str().trim() == contrat.as_str())
    }

    /// Le nom de l'organisme `cle` (`Base::nom`).
    pub fn nom(&self, cle: &CleDOrganisme) -> String {
        self.base.nom(cle)
    }

    /// Les lignes du bulletin que le bordereau de l'Urssaf recouvre entieres (`TableCtp::lignes_du_bulletin`).
    pub fn lignes_au_bordereau_urssaf(&self) -> &[crate::forme_bareme::IdDeCotisation] {
        &self.base.ctp_urssaf.lignes_du_bulletin.lignes
    }

    /// La table des CTP du bordereau.
    pub fn ctp_urssaf(&self) -> &[Ctp] {
        &self.base.ctp_urssaf.lignes
    }

    /// Les organismes du bloc S20.G00.08 d'un mois sans individu.
    pub fn absence_de_rattachement(&self) -> &[CodeCaisse] {
        &self.base.sans_individu.absence_de_rattachement
    }

    /// L'adhesion d'identifiant `reference` (S21.G00.15.005).
    pub fn adhesion(&self, reference: &ReferenceDAdhesion) -> Option<&Adhesion> {
        self.adhesions_prevoyance.iter().find(|a| a.reference == *reference)
    }

    /// L'adhesion `reference` vaut-elle pour la periode `p` ? Une reference qu'aucune adhesion ne porte (une
    /// contribution de branche du bareme) n'a pas de date.
    pub fn adhesion_en_vigueur(&self, reference: &ReferenceDAdhesion, p: &Periode) -> bool {
        self.adhesion(reference).is_none_or(|a| a.en_vigueur(p))
    }

    /// LE ROLE DE L'ADHESION `reference` pour un permanent (sa prevoyance, sa sante) : celui du contrat de sa cle. `None` : aucune adhesion ne porte cette reference, ou son contrat n'a pas
    /// de role (un contrat des intermittents, une contribution).
    pub fn role(&self, reference: &ReferenceDAdhesion) -> Option<RoleDuContrat> {
        self.adhesion(reference)?.cle.role()
    }

    /// L'ADHESION `reference` EST-ELLE CELLE QUE NOMME `de` (l'adhesion d'une cotisation) : son contrat a ce role, ou
    /// cette cle.
    pub fn est_de(&self, reference: &ReferenceDAdhesion, de: &AdhesionDeLaCotisation) -> bool {
        match de {
            AdhesionDeLaCotisation::Role(r) => self.role(reference) == Some(*r),
            AdhesionDeLaCotisation::Contrat(cle) => self.adhesion(reference).is_some_and(|a| a.cle == *cle),
        }
    }
}

/// Compose les organismes a la date du contexte depuis la base, les contrats attendus, ce que la compagnie a saisi
/// (`saisi` : le fichier a cette date ; `prises` : les identifiants que le fichier porte) et ce qu'elle saisit
/// maintenant (`saisies` : cle -> saisie). Chaque contrat garde ses dates (`depuis`) : la DSN de chaque mois
/// ne lit que ceux qui le couvrent.
///
/// `exiger` : la periode que l'ecran enregistre, et si les contrats des permanents s'y montrent
/// (`engagement::permanents::Permanents::ouverts`) ; un contrat qu'il propose pour elle et dont la reference manque se
/// refuse. Sans elle (la lecture), un contrat sans reference ne se declare pas, et ce qui en depend se refuse plus loin.
pub fn composer(
    ctx: &Contexte,
    saisi: &[Adhesion],
    mut prises: Vec<u32>,
    saisies: &BTreeMap<CleDeContrat, Saisie>,
    exiger: Option<(&Periode, bool)>,
) -> R<Organismes> {
    // Chaque contrat retenu, avec sa reference quand le texte ou la saisie la disent.
    let mut retenus: Vec<(Attendu, Option<ReferenceDAdhesion>, ReferenceDeContrat, IdentifiantDOrganisme)> = Vec::new();
    for spec in attendus(ctx)? {
        // Une contribution dont on ne sait pas si elle est due (sa demande reste sur la ligne de l'ecran) ne se compose
        // pas, a l'enregistrement comme a la lecture : enregistrer n'en a pas besoin, et la DSN la refuse a son tour
        // (`bareme::contributions_dues`). L'adhesion que le fichier en porte deja, ou que la compagnie y saisit, se garde
        // telle quelle, avec son identifiant.
        let nommee = en_place(&spec, saisi).is_some() || saisies.get(&spec.cle).is_some_and(|s| s.libelle.is_some());
        if spec.demande.is_some() && !nommee {
            continue;
        }
        let l = ligne(&spec, saisi);
        let maintenant = saisies.get(&spec.cle);
        let quoi = spec.quoi.trim().to_string();
        // La reference que la compagnie saisit s'est lue a sa porte ; celle que le texte donne, ou que le fichier garde,
        // se lit ici dans sa regle (S21.G00.15.001, de 1 a 30 caracteres).
        let libelle = match maintenant {
            Some(s) if !l.libelle_fixe => s.libelle.clone(),
            _ => match l.libelle.clone() {
                Some(t) => Some(ReferenceDeContrat::du_contrat(&quoi, t)?),
                None => None,
            },
        };
        let organisme = match maintenant {
            Some(s) if !l.organisme_fixe => s.organisme.clone(),
            _ => l.organisme.clone(),
        };
        let Some(libelle) = libelle else {
            // Un contrat vide ne se reclame pas quand l'ecran ne l'a pas propose : un contrat des permanents a une
            // compagnie qui n'en emploie pas, un contrat que la periode regardee ne couvre pas.
            let Some((periode, permanents)) = exiger else { continue };
            if (spec.piece() == Some(Piece::Permanent) && !permanents) || !spec.couvre(periode) {
                continue;
            }
            return Err(crate::fiche::CaseARemplir::page(crate::page::PageDeLaConfiguration::Organismes).refus(
                socle::echec::Classe::Refuse,
                socle::mots!(
                    "{} : la référence du contrat manque. Elle se lit sur la fiche de paramétrage DSN de l'organisme \
(« référence contrat »).",
                    quoi
                ),
            ));
        };
        let organisme = match organisme {
            Some(o) => o,
            None => {
                return Err(socle::refus!(
                    "{} : le code de l'organisme manque, comme P0983 pour Audiens. Il est sur le certificat d'adhésion et la fiche \
de paramétrage DSN.",
                    quoi
                ));
            }
        };
        let reference = match &spec.reference {
            Some(r) => Some(r.clone()),
            None => en_place(&spec, saisi).map(|a| a.reference.clone()),
        };
        if let Some(r) = &reference {
            prises.push(numero_de_reference(r)?);
        }
        retenus.push((spec, reference, libelle, organisme));
    }
    // Les identifiants nouveaux, a la suite des pris : ceux deja attribues ne bougent pas.
    let mut libre = PREMIER_LIBRE;
    let retenus: Vec<(Attendu, Adhesion)> = retenus
        .into_iter()
        .map(|(spec, reference, libelle, organisme)| {
            let reference = match reference {
                Some(r) => r,
                None => {
                    while prises.contains(&libre) {
                        libre += 1;
                    }
                    prises.push(libre);
                    ReferenceDAdhesion::lire(&libre.to_string())?
                }
            };
            let a = Adhesion {
                cle: spec.cle.clone(),
                libelle,
                delegataire: organisme,
                r#type: Default::default(),
                reference,
                contribution: spec.contribution.clone(),
                depuis: spec.depuis,
                jusqu_a: None,
            };
            Ok((spec, a))
        })
        .collect::<R<_>>()?;
    let role = |r: RoleDuContrat| retenus.iter().find(|(s, _)| s.role == Some(r)).map(|(_, a)| a.reference.clone());
    let permanent = match (role(RoleDuContrat::Prevoyance), role(RoleDuContrat::Sante)) {
        (Some(p), Some(s)) => Rattachement { references: vec![p, s], a_confirmer: None },
        _ => Rattachement { references: Vec::new(), a_confirmer: Some(PERMANENTS_A_SAISIR) },
    };
    let intermittent: Vec<ReferenceDAdhesion> = [TSINTERMITTENTS, INTERBRANCHE]
        .iter()
        .filter_map(|c| retenus.iter().find(|(s, _)| s.cle == *c).map(|(_, a)| a.reference.clone()))
        .collect();
    let mut adhesions = retenus
        .into_iter()
        .map(|(_, a)| Ok((numero_de_reference(&a.reference)?, a)))
        .collect::<R<Vec<(u32, Adhesion)>>>()?;
    adhesions.sort_by_key(|(n, _)| *n);
    let adhesions: Vec<Adhesion> = adhesions.into_iter().map(|(_, a)| a).collect();
    Ok(Organismes {
        base: base()?,
        adhesions_prevoyance: adhesions,
        par_nature: ParNature { intermittent: Rattachement { references: intermittent, a_confirmer: None }, permanent },
    })
}
