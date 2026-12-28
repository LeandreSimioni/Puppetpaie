//! Le plan comptable et les tables des exports : le plan livre (`plan-comptable-base.json`) recouvert par
//! `config/plan-comptable.json`, le sous-compte 421 d'un salarie (le modele `net.par_salarie`, un
//! modèle à champs nommés que ce module rend ou refuse), le contrôle du plan avant un export vers le
//! logiciel du comptable, et les tables fixes des exports (`exports_tables.json`).
//!
//! Un modele de compte individuel qui emploie une forme que ce module ne rend pas -- groupement des milliers avec
//! zeros
//! (`{code:010,}`), types flottants (`{code:e}`, `f`, `g`, `%`), methodes ou attributs de `str`/`int` autres que
//! `real`, `imag`, `numerator`, `denominator` -- est refuse (`Refuse`) en le disant.

use droit::fiche::Lue as _;
use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, Serialize};

use droit::contexte::Contexte;
use droit::fiche::CodeAnalytique;
use droit::catalogue::RegleDeRubrique;
use droit::forme_bareme::IdDeCotisation;
use droit::organismes::CleDOrganisme;
use droit::bulletins::RegroupementDeComparaison;
use droit::plan_comptable::{CompteLivre, NumeroDeCompte, Poste};
use socle::echec::{erreur, Classe, Echec, R};

use crate::ecritures_comptables::{CodeJournal, PosteAnalytique};
use socle::fichiers::repr;
use socle::texte::EntierEcrit;

// ------------------------------------------------------------------ les listes des exports

/// UNE LISTE DU LOGICIEL que les tables des exports (`exports_tables.json`), la charge d'`exporter` et ses lecteurs
/// nomment : chaque valeur s'ecrit, se lit et se trie par son texte ; une autre se refuse a sa lecture.
///
/// AVEC SES LIBELLES (`Csv = "csv" : "CSV"`) : ce que l'ecran montre de chacune ; elle est alors une liste qu'une charge
/// peut lire (`socle::liste::ListeFermee`), et la fiche de la route en tire son champ.
macro_rules! liste_des_exports {
    ($(#[$m:meta])* pub enum $nom:ident, $quoi:literal { $( $var:ident = $txt:literal : $lib:literal ),* $(,)? }) => {
        liste_des_exports! { $(#[$m])* pub enum $nom, $quoi { $( $var = $txt ),* } }

        impl socle::liste::ListeFermee for $nom {
            const TOUTES: &'static [$nom] = $nom::TOUTES;

            fn code(&self) -> R<String> {
                Ok(self.as_str().to_string())
            }

            fn libelle(&self) -> R<&'static str> {
                Ok(match self { $( $nom::$var => $lib ),* })
            }
        }
    };
    ($(#[$m:meta])* pub enum $nom:ident, $quoi:literal { $( $var:ident = $txt:literal ),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $nom { $( $var ),* }

        impl $nom {
            /// Chacune, dans l'ordre de la liste.
            pub const TOUTES: &'static [$nom] = &[$( $nom::$var ),*];

            /// Son texte.
            pub fn as_str(self) -> &'static str {
                match self { $( $nom::$var => $txt ),* }
            }

            /// Son texte dans le nom d'un fichier.
            pub fn nom(self) -> socle::fichiers::NomDeFichier {
                match self { $( $nom::$var => const { socle::fichiers::NomDeFichier::du_moteur($txt) } ),* }
            }

            /// Celle qu'ecrit `texte`, ou la phrase qui le refuse.
            pub fn lire(texte: &str) -> R<$nom> {
                match texte {
                    $( $txt => Ok($nom::$var), )*
                    _ => Err(socle::echec::refus(socle::liste::pas_de_la_liste($quoi, texte, &[$($txt),*]))),
                }
            }
        }

        impl std::fmt::Display for $nom {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl Ord for $nom {
            fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
                self.as_str().cmp(autre.as_str())
            }
        }

        impl PartialOrd for $nom {
            fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(autre))
            }
        }

        impl Serialize for $nom {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $nom {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let texte = String::deserialize(d)?;
                $nom::lire(&texte).map_err(|e| serde::de::Error::custom(e.phrase))
            }
        }
    };
}

liste_des_exports! {
    /// UN ETAT QUE LA PAGE DES EXPORTS PROPOSE (`etats` et `au_mois` des tables) : ce qu'`exporter` fait, ce qu'une
    /// convention ou la taxe sur les salaires reserve, l'etat d'un tableau rendu.
    ///
    /// État d'export : **format d'export**, **regroupement d'un état**, **logiciel du comptable**, **période d'export**
    /// : les listes du logiciel que les tables des exports livrent (`exports_tables.json`) : les états que la page
    /// propose (`livre-de-paie`…), leurs formats (les six des tableaux, `csv`… `json`, puis ceux des logiciels du
    /// comptable, `fec`… `pennylane`), leurs regroupements (`mois`, `organisme`, `salarie`, `spectacle`), les logiciels
    /// du comptable (`oxygene`… `autre`, chacun avec son format ; `FormatBorne` dit ceux dont la notice borne les
    /// zones), les périodes qu'un état propose (`annee`, `mois`, `toutes`). Chacune s'écrit, se lit et se trie par son
    /// texte ; une autre se refuse à sa lecture (les tables, la charge d'`exporter`, de `retenir-logiciel` et des
    /// libellés courts, `config/compta.json`). Que portent la demande d'un état (`etats_paie::Demande`), un tableau
    /// rendu, le livre de paie, les limites d'un format.
    pub enum EtatDExport, "État inconnu" {
        LivreDePaie = "livre-de-paie" : "Livre de paie",
        LivreDePaieDetaille = "livre-de-paie-detaille" : "Livre de paie détaillé",
        RecapitulatifAnnuel = "recapitulatif-annuel" : "Récapitulatif annuel par salarié",
        MasseSalariale = "masse-salariale" : "Masse salariale par mois",
        EtatDesVirements = "etat-des-virements" : "État des virements de salaires",
        PrelevementALaSource = "prelevement-a-la-source" : "Prélèvement à la source",
        CotisationsParOrganisme = "cotisations-par-organisme" : "Cotisations par organisme",
        VersementsOrganismes = "versements-organismes" : "Versements aux organismes",
        BordereauUrssaf = "bordereau-urssaf" : "Bordereau Urssaf",
        ReductionGenerale = "reduction-generale" : "Réduction générale des cotisations",
        Assiettes = "assiettes" : "Assiettes de cotisation",
        RegularisationCascSvp = "regularisation-casc-svp" : "Régularisation de la CASC-SVP",
        FcapSvp = "fcap-svp" : "FCAP-SVP",
        Afdas2642 = "afdas-2642" : "Contributions Afdas",
        ParitarismeBranche = "paritarisme-branche" : "Paritarisme de la branche",
        EcrituresComptables = "ecritures-comptables" : "Journal de paie — écritures comptables",
        GrandLivrePaie = "grand-livre-paie" : "Grand livre des comptes de paie",
        BalancePaie = "balance-paie" : "Balance des comptes de paie",
        TaxeSurLesSalaires = "taxe-sur-les-salaires" : "Taxe sur les salaires",
        CoutParSpectacle = "cout-par-spectacle" : "Coût employeur par spectacle",
        HeuresEtCachets = "heures-et-cachets" : "Heures et cachets (annexes 8 et 10)",
        Contrats = "contrats" : "Liste des contrats",
        RegistreDuPersonnel = "registre-du-personnel" : "Registre unique du personnel",
        FichierDuPersonnel = "fichier-du-personnel" : "Fichier du personnel",
        JournalDesDeclarations = "journal-des-declarations" : "Journal des déclarations et envois",
        ProvisionConges = "provision-conges" : "Provision pour congés payés",
    }
}

liste_des_exports! {
    /// CE QUE L'EMPLOYEUR VIENT CHERCHER DANS LES EXPORTS (`besoin` de chaque etat des tables) : chaque etat sert un
    /// besoin, et l'ecran des exports les range ainsi, le premier etat d'un besoin s'ouvrant d'abord.
    pub enum BesoinDExport, "Besoin inconnu" {
        Comptable = "comptable" : "Envoyer la paie à mon comptable",
        Salaires = "salaires" : "Payer les salaires",
        Caisses = "caisses" : "Payer les caisses",
        Contributions = "contributions" : "Une contribution de l'année",
        Garder = "garder" : "Garder et contrôler",
    }
}

impl BesoinDExport {
    /// Ce que l'ecran dit sous son nom, quand ce nom ne dit pas ce qu'on y trouve ; aucun : le nom suffit.
    pub fn exemple(self) -> Option<&'static str> {
        match self {
            BesoinDExport::Comptable | BesoinDExport::Salaires | BesoinDExport::Caisses => None,
            BesoinDExport::Contributions => Some("Ce qui se paie une fois l'an, hors DSN."),
            BesoinDExport::Garder => Some("Le livre de paie, le registre du personnel, le journal des déclarations…"),
        }
    }
}

liste_des_exports! {
    /// LE FORMAT D'UN EXPORT : les six de la machinerie des tableaux (`tableaux_export::FORMATS_TABLEAU`), puis ceux des
    /// logiciels du comptable (`etats_compta::FORMATS_ECRITURES`).
    pub enum FormatDExport, "Format inconnu" {
        Csv = "csv" : "CSV",
        Tsv = "tsv" : "TSV",
        Xlsx = "xlsx" : "Classeur Excel",
        Pdf = "pdf" : "PDF",
        Html = "html" : "Page web",
        Json = "json" : "JSON",
        Fec = "fec" : "Fichier des écritures comptables (FEC)",
        Ximport = "ximport" : "Ciel (XImport)",
        Oxygene = "oxygene" : "Oxygène",
        Sage = "sage" : "Sage",
        Quadra = "quadra" : "Quadra",
        Ebp = "ebp" : "EBP",
        Pennylane = "pennylane" : "Pennylane",
    }
}

liste_des_exports! {
    /// LE REGROUPEMENT D'UN ETAT : les groupes du livre de paie (par salarie, par mois, par spectacle), ceux des
    /// cotisations (par organisme, par mois).
    pub enum RegroupementDEtat, "Regroupement inconnu" {
        Mois = "mois" : "Par mois",
        Organisme = "organisme" : "Par organisme",
        Salarie = "salarie" : "Par salarié",
        Spectacle = "spectacle" : "Par spectacle",
    }
}

liste_des_exports! {
    /// LE LOGICIEL DU COMPTABLE (`logiciels` des tables) : il fixe le format des ecritures comptables ; `config/compta.json`
    /// garde celui que la compagnie a retenu.
    pub enum LogicielComptable, "Logiciel inconnu" {
        Oxygene = "oxygene",
        Sage = "sage",
        Quadra = "quadra",
        Ciel = "ciel",
        Ebp = "ebp",
        Pennylane = "pennylane",
        Paheko = "paheko",
        Acd = "acd",
        Loop = "loop",
        Isacompta = "isacompta",
        Autre = "autre",
    }
}

liste_des_exports! {
    /// LA PERIODE QU'UN ETAT PROPOSE (`periodes` d'un etat) : une annee, un mois, toutes les annees.
    pub enum PeriodeDExport, "Période inconnue" {
        Annee = "annee" : "Une année",
        Mois = "mois" : "Un mois",
        Toutes = "toutes" : "Toutes les années",
    }
}

/// LE LOGICIEL DU COMPTABLE EST UNE LISTE QU'UNE CHARGE LIT : son libelle est le nom que ses tables lui donnent
/// (`exports_tables.json`, `logiciels[].nom`).
impl socle::liste::ListeFermee for LogicielComptable {
    const TOUTES: &'static [LogicielComptable] = LogicielComptable::TOUTES;

    fn code(&self) -> R<String> {
        Ok(self.as_str().to_string())
    }

    fn libelle(&self) -> R<&'static str> {
        match tables().logiciels.iter().find(|l| l.logiciel == *self) {
            Some(l) => Ok(l.nom.as_str()),
            None => Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Le logiciel du comptable {} n'est pas dans ses tables."), self))),
        }
    }
}

// ------------------------------------------------------------------ les tables des exports

/// LES TABLES FIXES DES EXPORTS ET DES ECRITURES COMPTABLES (`exports_tables.json`) : les etats que la page propose,
/// ceux qu'une convention ou des permanents reservent, les formats, les regroupements, les logiciels du comptable et
/// les largeurs de leurs zones.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tables {
    pub quoi: String,
    etats: Vec<EtatLivre>,
    /// LA PIECE D'UN SALARIE AU MOIS (`droit::fiche::Piece::Permanent`) : les etats qui ne lisent que ses paies (la dette
    /// de conges payes : `engagement::conges::provision_conges_de`), ranges a part. Leur place dit leur piece.
    au_mois: Vec<EtatLivre>,
    /// L'etat -> les conventions (IDCC) qui le demandent.
    pub si_convention: BTreeMap<EtatDExport, Vec<droit::fiche::Idcc>>,
    /// Les etats qui ne servent qu'a une compagnie qui doit la taxe sur les salaires une des annees a exporter.
    pub si_taxe_sur_les_salaires: Vec<EtatDExport>,
    pub formats: Vec<FormatLivre>,
    pub regroupements: Vec<RegroupementLivre>,
    pub logiciels: Vec<Logiciel>,
    /// Le format -> les largeurs de ses zones.
    pub limites: BTreeMap<FormatDExport, Limite>,
}

impl Tables {
    /// Chaque etat livre, dans l'ordre, avec sa piece : celle d'un salarie au mois pour ceux de `au_mois`.
    pub fn etats(&self) -> impl Iterator<Item = (&EtatLivre, Option<droit::fiche::Piece>)> {
        self.etats.iter().map(|e| (e, None)).chain(self.au_mois.iter().map(|e| (e, Some(droit::fiche::Piece::Permanent))))
    }
}

/// Un etat que la page propose : ce qu'il demande (`questions`), ses formats, ses regroupements, ses periodes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EtatLivre {
    pub etat: EtatDExport,
    pub quoi: String,
    pub besoin: BesoinDExport,
    pub questions: Vec<String>,
    pub bouton: String,
    pub apercu: bool,
    pub formats: Vec<FormatDExport>,
    pub regroupements: Vec<RegroupementDEtat>,
    pub periodes: Vec<PeriodeDExport>,
}

/// Un format de fichier, et ce qu'il est.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormatLivre {
    pub format: FormatDExport,
    pub quoi: String,
}

/// Un regroupement du livre de paie, et ce qu'il est.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegroupementLivre {
    pub regroupement: RegroupementDEtat,
    pub quoi: String,
}

/// Un logiciel du comptable : son nom, le format de ses ecritures et pourquoi, ce format en clair, et s'il porte
/// l'analytique.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Logiciel {
    pub logiciel: LogicielComptable,
    pub nom: String,
    pub format: FormatDExport,
    pub pourquoi: String,
    pub format_lisible: String,
    pub analytique: bool,
}

/// Les largeurs des zones d'un format : le compte (absent : la notice ne le borne pas) et le journal.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limite {
    pub nom: String,
    pub compte: Option<usize>,
    pub journal: usize,
}

/// Les tables fixes des exports et des ecritures comptables.
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| match socle::forme::lire_texte(include_str!("exports_tables.json"), socle::du_logiciel!("Les tables des exports livrées ne se lisent pas.")) {
        Ok(t) => t,
        Err(m) => unreachable!("exports_tables.json : {}", m.phrase),
    })
}

/// Les logiciels du comptable que les ecritures comptables connaissent.
pub fn logiciels_connus() -> Vec<LogicielComptable> {
    tables().logiciels.iter().map(|l| l.logiciel).collect()
}


/// Le plan comptable propre a la compagnie, sous sa racine.
pub const PLAN_COMPTABLE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/plan-comptable.json");

/// UN OBJET DONT L'ORDRE COMPTE, lu dans l'ordre du fichier (`socle::forme::en_ordre`) : les lignes, les tiers et les
/// retenues du plan, ou la premiere ligne qui porte un compte lui donne son libelle. `K` : sa cle, un texte (une
/// rubrique), un compte (`NumeroDeCompte`), la cotisation d'une ligne du bulletin (`IdDeCotisation`) ou son
/// regroupement (`RegroupementDeComparaison`), lue a la porte.
#[derive(Debug, Clone, PartialEq)]
pub struct Ordonne<T, K = String>(pub Vec<(K, T)>);

/// Il s'ecrit dans son ordre (`socle::ecriture::en_ordre`), comme il se lit.
impl<T: Serialize, K: Serialize> Serialize for Ordonne<T, K> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        socle::ecriture::en_ordre(&self.0, s)
    }
}

impl<'de, T: Deserialize<'de>, K: Deserialize<'de> + PartialEq + std::fmt::Display> Deserialize<'de> for Ordonne<T, K> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        socle::forme::en_ordre(d).map(Ordonne)
    }
}

impl<T, K: PartialEq> Ordonne<T, K> {
    pub fn get<Q: PartialEq + ?Sized>(&self, cle: &Q) -> Option<&T>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.0.iter().find(|(k, _)| k.borrow() == cle).map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &T)> {
        self.0.iter().map(|(k, v)| (k, v))
    }

    /// Les entrees de `autre` remplacent les siennes a leur place ; les nouvelles s'ajoutent a la fin.
    fn recouvrir(&mut self, autre: Ordonne<T, K>) {
        for (k, v) in autre.0 {
            match self.0.iter_mut().find(|(x, _)| *x == k) {
                Some(place) => place.1 = v,
                None => self.0.push((k, v)),
            }
        }
    }
}

/// Une cle de `lignes` qui n'est pas une cotisation (un regroupement ou un total d'un bulletin), en une phrase.
fn hors_des_cotisations(lignes: &Ordonne<RegleLigne, IdDeCotisation>) -> Option<String> {
    lignes.iter().find_map(|(k, _)| match RegroupementDeComparaison::lire(k.as_str()) {
        Ok(RegroupementDeComparaison::Cotisation(_)) => None,
        Ok(_) => Some(format!("« {} » nomme un regroupement ou un total d'un bulletin, pas une cotisation : un regroupement a sa place sous « regroupements », pas sous « lignes ».", k)),
        Err(e) => Some(e.phrase),
    })
}

/// Une cle de `regroupements` qui n'est pas un regroupement des lignes d'un bulletin importe, en une phrase.
fn hors_des_regroupements(regroupements: &Ordonne<RegleLigne, RegroupementDeComparaison>) -> Option<String> {
    regroupements.iter().find_map(|(k, _)| match k {
        RegroupementDeComparaison::Autres | RegroupementDeComparaison::Convention | RegroupementDeComparaison::Apec => None,
        RegroupementDeComparaison::Cotisation(_) | RegroupementDeComparaison::Total(_) => Some(format!(
            "« {} » n'est pas un regroupement des lignes d'un bulletin importé (autres, convention, apec) : une cotisation a sa place sous « lignes », pas sous « regroupements ».",
            k
        )),
    })
}

/// `lignes` d'un plan propre, quand il les dit : des cotisations seules.
fn cotisations_seules_dites<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Ordonne<RegleLigne, IdDeCotisation>>, D::Error> {
    let lignes = Option::<Ordonne<RegleLigne, IdDeCotisation>>::deserialize(d)?;
    match lignes.as_ref().and_then(hors_des_cotisations) {
        Some(faute) => Err(serde::de::Error::custom(faute)),
        None => Ok(lignes),
    }
}

/// `sections` du plan : le titre d'un spectacle -> son code analytique ; un code vide n'en choisit pas, il ne se garde
/// pas.
fn sections_dites<'de, D: Deserializer<'de>>(d: D) -> Result<Option<BTreeMap<String, CodeAnalytique>>, D::Error> {
    let Some(ecrites) = Option::<BTreeMap<String, String>>::deserialize(d)? else { return Ok(None) };
    let mut sections = BTreeMap::new();
    for (titre, code) in ecrites.into_iter().filter(|(_, c)| !c.is_empty()) {
        let code = CodeAnalytique::lire(&code).map_err(|e| serde::de::Error::custom(e.phrase))?;
        sections.insert(titre, code);
    }
    Ok(Some(sections))
}

/// `regroupements` d'un plan propre, quand il les dit : des regroupements seuls.
fn regroupements_seuls_dits<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Ordonne<RegleLigne, RegroupementDeComparaison>>, D::Error> {
    let regroupements = Option::<Ordonne<RegleLigne, RegroupementDeComparaison>>::deserialize(d)?;
    match regroupements.as_ref().and_then(hors_des_regroupements) {
        Some(faute) => Err(serde::de::Error::custom(faute)),
        None => Ok(regroupements),
    }
}

/// Un compte et son libelle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compte {
    pub compte: NumeroDeCompte,
    pub libelle: String,
}

/// LE NET : le compte 421, son libelle, et le modele du sous-compte individuel (`par_salarie`), absent quand le
/// comptable tient un seul 421. Le modele n'est pas un compte : il en fait un par salarie (`compte_du_salarie`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompteNet {
    pub compte: NumeroDeCompte,
    pub libelle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub par_salarie: Option<String>,
}

/// Une retenue (acompte, avance, saisie) : son compte, et son libelle (absent : celui de la rubrique).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retenue {
    pub compte: NumeroDeCompte,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelle: Option<String>,
}

/// Une ligne de bulletin : son compte de charge, et son libelle (absent : celui du bulletin). Le compte credite est
/// celui de l'organisme qui encaisse la ligne (`Plan::organismes`), que la DSN lui donne
/// (`engagement::encaissements`) : un plan ne le dit pas par ligne.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegleLigne {
    pub charge: NumeroDeCompte,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub libelle: Option<String>,
    /// Le compte de tiers qu'un plan de la compagnie ecrivait par ligne : il se lit, se reporte sur les organismes quand
    /// il se traduit sans doute (`AncienPlan::reprendre`), et se reecrit tel qu'il etait tant que ce qui ne s'en reprend
    /// pas se dit (`garder_l_ancien`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tiers: Option<NumeroDeCompte>,
}

impl RegleLigne {
    /// Elle, au compte de charge `charge`.
    fn au_compte(&self, charge: NumeroDeCompte) -> RegleLigne {
        RegleLigne { charge, ..self.clone() }
    }
}

/// L'ecriture de la provision pour conges payes. Un plan qu'une compagnie a ecrit peut porter les comptes de ses charges
/// sociales : ils se lisent et ne disent rien, c'est le comptable qui les estime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProvisionConges {
    pub conges: Compte,
    pub dette: Compte,
    #[serde(default, deserialize_with = "socle::forme::non_lue", skip_serializing)]
    charges: socle::forme::NonLue,
    #[serde(default, deserialize_with = "socle::forme::non_lue", skip_serializing)]
    dette_charges: socle::forme::NonLue,
}

/// LE PLAN COMPTABLE de la compagnie : le plan livre (`droit::plan_comptable`), recouvert par le sien. Les codes
/// analytiques des spectacles (`sections`) et le poste analytique d'Oxygene (`poste_analytique`) ne sont dits que par la
/// compagnie.
#[derive(Debug, Clone)]
pub struct Plan {
    pub journal: CodeJournal,
    /// Le libelle du journal, au FEC (`JournalLib`).
    pub journal_libelle: String,
    pub brut: Compte,
    pub net: CompteNet,
    pub frais: Compte,
    /// LE COMPTE CREDITE DE LA VALEUR DES AVANTAGES EN NATURE : du brut (au compte `brut`), que le net ne paie pas.
    pub avantages_en_nature: Compte,
    pub pas: Compte,
    /// La regle d'une rubrique de retenue -> son compte : une copie va au compte de son originale (`Regles::de`).
    pub retenues: Ordonne<Retenue, RegleDeRubrique>,
    /// L'organisme qui encaisse des cotisations, tel que la DSN le nomme -> son compte de tiers et son nom : le journal le
    /// credite de ce qu'il encaisse de chaque ligne (`engagement::encaissements`). Plusieurs organismes peuvent avoir le
    /// meme compte.
    pub organismes: Ordonne<Compte, CleDOrganisme>,
    /// LE COMPTE D'ATTENTE (471 du plan comptable general, « Comptes d'attente ») : le journal le credite de ce dont rien
    /// ne dit l'organisme (`engagement::encaissements::Encaisseur::ARepartir`), ou d'un organisme sans compte de tiers,
    /// et le dit ; il porte en charge une ligne d'un bulletin importe que rien ne qualifie.
    pub a_repartir: Compte,
    /// LE COMPTE DE CE QUI EST A RECUPERER SUR UN SALARIE : ce qu'un ecart reprend au salarie y est debite, une creance
    /// sur lui -- un trop-verse, quand ce que l'ecart verse apres son prelevement est negatif
    /// (`engagement::etats::EcartDeclare::a_verser`, `EcartDeclare::indu`).
    pub a_recuperer: Compte,
    /// La cotisation d'une ligne du bulletin -> son compte de charge.
    pub lignes: Ordonne<RegleLigne, IdDeCotisation>,
    /// LE REGROUPEMENT d'une ligne qu'un bulletin importe imprime pour plusieurs cotisations (`autres`, `convention`,
    /// `apec` : `droit::bulletins::RegroupementDeComparaison`) -> son compte de charge. A part des cotisations : un regroupement
    /// n'est pas une ligne du calcul.
    pub regroupements: Ordonne<RegleLigne, RegroupementDeComparaison>,
    /// Le nom d'un compte de charge du plan livre (« Cotisations Urssaf »), sauf celui dont la compagnie nomme la seule ligne.
    pub noms_des_charges: BTreeMap<NumeroDeCompte, String>,
    pub provision_conges: ProvisionConges,
    pub sections: Option<BTreeMap<String, CodeAnalytique>>,
    pub poste_analytique: Option<PosteAnalytique>,
}

/// `config/plan-comptable.json` : ce que la compagnie change au plan livre. Chaque cle dite remplace la sienne ;
/// `lignes`, `regroupements`, `organismes` et `retenues` se recouvrent entree par entree. `tiers` (le nom de chaque
/// compte de tiers, quand chaque ligne disait le sien) et le compte de tiers de chaque ligne se lisent, se reportent sur
/// les organismes quand ils se traduisent sans doute (`AncienPlan::reprendre`, ce qui ne se traduit pas se dit), et se
/// reecrivent tels quels tant que ce qui ne se traduit pas se dit (`garder_l_ancien`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanPropre {
    #[serde(skip_serializing_if = "Option::is_none")]
    quoi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    journal: Option<CodeJournal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    journal_libelle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    brut: Option<Compte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    net: Option<CompteNet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frais: Option<Compte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    avantages_en_nature: Option<Compte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pas: Option<Compte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retenues: Option<Ordonne<Retenue, RegleDeRubrique>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    organismes: Option<Ordonne<Compte, CleDOrganisme>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    a_repartir: Option<Compte>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    a_recuperer: Option<Compte>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tiers: Option<Ordonne<String, NumeroDeCompte>>,
    #[serde(default, deserialize_with = "cotisations_seules_dites", skip_serializing_if = "Option::is_none")]
    lignes: Option<Ordonne<RegleLigne, IdDeCotisation>>,
    #[serde(default, deserialize_with = "regroupements_seuls_dits", skip_serializing_if = "Option::is_none")]
    regroupements: Option<Ordonne<RegleLigne, RegroupementDeComparaison>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provision_conges: Option<ProvisionConges>,
    #[serde(default, deserialize_with = "sections_dites", skip_serializing_if = "Option::is_none")]
    sections: Option<BTreeMap<String, CodeAnalytique>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    poste_analytique: Option<PosteAnalytique>,
}

impl Plan {
    fn recouvrir(&mut self, p: PlanPropre) {
        fn poser<T>(cible: &mut T, v: Option<T>) {
            if let Some(v) = v {
                *cible = v;
            }
        }
        fn poser_dit<T>(cible: &mut Option<T>, v: Option<T>) {
            if v.is_some() {
                *cible = v;
            }
        }
        poser(&mut self.journal, p.journal);
        poser(&mut self.journal_libelle, p.journal_libelle);
        poser(&mut self.brut, p.brut);
        poser(&mut self.net, p.net);
        poser(&mut self.frais, p.frais);
        poser(&mut self.avantages_en_nature, p.avantages_en_nature);
        poser(&mut self.pas, p.pas);
        poser(&mut self.a_repartir, p.a_repartir);
        poser(&mut self.a_recuperer, p.a_recuperer);
        poser(&mut self.provision_conges, p.provision_conges);
        poser_dit(&mut self.sections, p.sections);
        poser_dit(&mut self.poste_analytique, p.poste_analytique);
        if let Some(r) = p.retenues {
            self.retenues.recouvrir(r);
        }
        if let Some(o) = p.organismes {
            self.organismes.recouvrir(o);
        }
        if let Some(l) = p.lignes {
            for (_, r) in l.iter().filter(|(_, r)| r.libelle.is_some()) {
                if self.lignes.iter().filter(|(_, x)| x.charge == r.charge).count() == 1 {
                    self.noms_des_charges.remove(&r.charge);
                }
            }
            self.lignes.recouvrir(l);
        }
        if let Some(r) = p.regroupements {
            self.regroupements.recouvrir(r);
        }
    }

    /// Les comptes d'une ligne de cotisation d'une paie du mois : ceux de sa cotisation (`lignes`), ou ceux de son
    /// regroupement (`regroupements`) ; aucun si le plan ne la nomme pas.
    pub fn regle(&self, id: &RegroupementDeComparaison) -> Option<&RegleLigne> {
        match id {
            RegroupementDeComparaison::Cotisation(c) => self.lignes.get(c),
            autre => self.regroupements.get(autre),
        }
    }

    /// Le compte de tiers de l'organisme `o`, et son nom ; aucun si le plan ne le nomme pas.
    pub fn organisme(&self, o: &CleDOrganisme) -> Option<&Compte> {
        self.organismes.get(o)
    }

    /// LE NOM DU COMPTE DE TIERS `de` (le compte d'un organisme, ou le compte d'attente) : son libelle et celui de chaque
    /// compte du plan qui porte le meme numero, dans l'ordre du plan, chacun une fois. Il en a toujours un : le journal
    /// comptable n'a aucun compte de tiers sans nom.
    pub fn nom_du_tiers(&self, de: &Compte) -> String {
        let mut noms: Vec<&str> = Vec::new();
        for c in self.organismes.iter().map(|(_, c)| c).chain(std::iter::once(&self.a_repartir)).chain(std::iter::once(de)) {
            if c.compte == de.compte && !noms.contains(&c.libelle.as_str()) {
                noms.push(c.libelle.as_str());
            }
        }
        noms.join(" ; ")
    }

    /// LE NOM DU COMPTE DE TIERS `compte` : celui de chaque organisme qui l'a, dans l'ordre du plan ; `None` : aucun
    /// organisme ne l'a.
    pub fn nom_du_compte_d_organismes(&self, compte: &NumeroDeCompte) -> Option<String> {
        let noms: Vec<&str> =
            self.organismes.iter().map(|(_, c)| c).chain(std::iter::once(&self.a_repartir)).filter(|c| c.compte == *compte).map(|c| c.libelle.as_str()).collect();
        (!noms.is_empty()).then(|| noms.join(" ; "))
    }
}

/// LES COMPTES DE TIERS QUE LE PLAN LIVRE DONNAIT A CHAQUE LIGNE, quand un plan le disait par ligne
/// (`plan-comptable-base.json` tel que les compagnies l'ont recu jusqu'ici) : ce que lit `AncienPlan::reprendre` pour
/// traduire le plan d'une compagnie ecrit sous cette forme.
const ANCIENS_COMPTES: &[(&str, &str)] = &[
    ("lignes.versement_mobilite", "431000"), ("lignes.maladie", "431000"), ("lignes.regime_local", "431000"), ("lignes.atmp", "431000"),
    ("lignes.vieil_plaf", "431000"), ("lignes.vieil_deplaf", "431000"), ("lignes.famille", "431000"), ("lignes.csg_ded", "431000"),
    ("lignes.csg_crds_nd", "431000"), ("lignes.autres_1", "431000"), ("lignes.autres_2", "431000"), ("lignes.autres_3", "431000"),
    ("lignes.autres_4", "431000"), ("lignes.chomage", "437200"), ("lignes.prevoyance", "437100"), ("lignes.prevoyance_t2", "437100"),
    ("lignes.prevoyance_tb", "437100"), ("lignes.retraite_t1", "437100"), ("lignes.retraite_t2", "437100"), ("lignes.apec_t1", "437100"),
    ("lignes.apec_t2", "437100"), ("lignes.cet", "437100"), ("lignes.mutuelle", "437100"), ("lignes.conges_spec", "437300"),
    ("lignes.ccn", "437400"), ("lignes.fcap", "437400"), ("lignes.reduction_generale", "431000"), ("lignes.reduction_heures_en_plus", "431000"),
    ("lignes.deduction_heures_supplementaires", "431000"), ("regroupements.autres", "431000"), ("regroupements.convention", "437400"),
    ("regroupements.apec", "437100"),
];

/// LES ORGANISMES QUI ENCAISSENT AUJOURD'HUI LES LIGNES QUE L'ANCIEN PLAN LIVRE CREDITAIT AU COMPTE `ancien`
/// (`ANCIENS_COMPTES`) : l'Urssaf au 431000, les deux Audiens au 437100, France Travail au 437200, la Caisse des Congés
/// Spectacles au 437300, Audiens Sante Prevoyance (CASC-SVP, FNAS, FCAP) au 437400.
fn anciens_organismes(ancien: &str) -> R<Vec<CleDOrganisme>> {
    let base = droit::organismes::base()?;
    let v = &base.versements;
    let siens: &[&droit::organismes::Versement] = match ancien {
        "431000" => &[&v.urssaf],
        "437100" => &[&v.retraite, &v.prevoyance],
        "437200" => &[&v.france_travail],
        "437300" => &[&v.conges_spectacles],
        "437400" => &[&v.prevoyance],
        _ => &[],
    };
    Ok(siens.iter().map(|v| CleDOrganisme::Dsn(v.organisme.clone())).collect())
}

/// Les noms que le plan livre de cette version donnait a ses comptes de tiers (sa cle `tiers`).
const ANCIENS_NOMS: &[(&str, &str)] = &[
    ("431000", "Urssaf"),
    ("437100", "Audiens (retraite et prevoyance)"),
    ("437200", "France Travail (assurance chômage)"),
    ("437300", "Caisse des Congés Spectacles"),
    ("437400", "Organismes conventionnels (Audiens : CASC-SVP, FNAS, FCAP)"),
];

/// CE QU'UN PLAN DE LA COMPAGNIE ECRIT SOUS L'ANCIENNE FORME : le compte de tiers de ses lignes et de ses regroupements
/// (sous leur cle dans le plan, `lignes.maladie`), et le nom de ses comptes de tiers (`tiers`).
struct AncienPlan {
    lignes: Vec<(String, NumeroDeCompte)>,
    noms: Vec<(NumeroDeCompte, String)>,
}

impl AncienPlan {
    /// Ce que `p` ecrit sous l'ancienne forme, qu'il ne garde pas.
    fn tire(p: &mut PlanPropre) -> AncienPlan {
        let mut lignes = Vec::new();
        for (k, r) in p.lignes.iter_mut().flat_map(|o| o.0.iter_mut()) {
            if let Some(t) = r.tiers.take() {
                lignes.push((format!("lignes.{}", k), t));
            }
        }
        for (k, r) in p.regroupements.iter_mut().flat_map(|o| o.0.iter_mut()) {
            if let Some(t) = r.tiers.take() {
                lignes.push((format!("regroupements.{}", k), t));
            }
        }
        AncienPlan { lignes, noms: p.tiers.take().map(|o| o.0).into_iter().flatten().collect() }
    }

    /// REPRENDRE L'ANCIEN PLAN sur `plan` (le plan livre recouvert par la compagnie) : pour chaque compte de tiers du plan
    /// livre de l'ancienne forme, si toutes ses lignes creditent chez la compagnie un meme autre compte, chaque organisme
    /// que le plan livre d'aujourd'hui met a ce compte prend le sien ; un nom de compte qu'un seul organisme porte devient
    /// le sien. Un organisme que la compagnie nomme deja (`dits`) garde ce qu'elle en dit. Rend ce qui ne se traduit pas
    /// sans doute, une phrase chacun : rien ne se perd sans se dire.
    fn reprendre(self, plan: &mut Plan, livre: &Plan, dits: &[CleDOrganisme]) -> R<Vec<String>> {
        let mut dire = Vec::new();
        let comptes: std::collections::BTreeSet<&'static str> = ANCIENS_COMPTES.iter().map(|(_, c)| *c).collect();
        // Chaque organisme et le compte que l'ancien plan lui fait prendre, avec l'ancien compte de ses lignes.
        let mut poses: Vec<(CleDOrganisme, NumeroDeCompte, &'static str)> = Vec::new();
        for a in comptes {
            let lignes: Vec<&str> = ANCIENS_COMPTES.iter().filter(|(_, c)| *c == a).map(|(l, _)| *l).collect();
            // Une ligne que la compagnie n'ecrit pas credite le compte du plan livre.
            let credites: std::collections::BTreeSet<NumeroDeCompte> = lignes
                .iter()
                .map(|l| match self.lignes.iter().find(|(k, _)| k == l) {
                    Some((_, t)) => t.clone(),
                    None => NumeroDeCompte::du_moteur(a),
                })
                .collect();
            if credites.len() == 1 && credites.contains(&NumeroDeCompte::du_moteur(a)) {
                continue;
            }
            // Les organismes qui encaissent aujourd'hui ces lignes, sauf ceux dont la compagnie a deja dit le compte.
            let organismes: Vec<CleDOrganisme> = anciens_organismes(a)?.into_iter().filter(|k| !dits.contains(k)).collect();
            if organismes.is_empty() {
                continue;
            }
            // La cle d'une ligne sans sa section (« maladie »).
            let noms_des_lignes = lignes.iter().filter_map(|l| l.split_once('.')).map(|(_, c)| c).collect::<Vec<_>>().join(", ");
            let credite: Vec<&str> = credites.iter().map(NumeroDeCompte::as_str).collect();
            match credites.iter().next() {
                Some(t) if credites.len() == 1 => poses.extend(organismes.into_iter().map(|o| (o, t.clone(), a))),
                _ => dire.push(format!(
                    "L'ancien plan créditait les lignes {} à plusieurs comptes ({}) ; le plan d'aujourd'hui donne un compte par organisme, et {} garde le compte {} : vérifiez-le parmi les organismes.",
                    noms_des_lignes,
                    credite.join(", "),
                    organismes.iter().filter_map(|k| plan.organisme(k)).map(|c| c.libelle.as_str()).collect::<Vec<_>>().join(", "),
                    organismes.iter().filter_map(|k| livre.organisme(k)).map(|c| c.compte.as_str()).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", "),
                )),
            }
        }
        // Un organisme que deux anciens comptes envoient a deux comptes differents garde le sien, et cela se dit.
        let organismes: Vec<CleDOrganisme> = poses.iter().map(|(o, _, _)| o.clone()).fold(Vec::new(), |mut v, o| {
            if !v.contains(&o) {
                v.push(o);
            }
            v
        });
        for o in organismes {
            let siens: Vec<&(CleDOrganisme, NumeroDeCompte, &str)> = poses.iter().filter(|(k, _, _)| *k == o).collect();
            let vers: std::collections::BTreeSet<&NumeroDeCompte> = siens.iter().map(|(_, t, _)| t).collect();
            let (Some(garde), Some(nom)) = (livre.organisme(&o).map(|c| c.compte.clone()), plan.organisme(&o).map(|c| c.libelle.clone())) else { continue };
            match vers.iter().next() {
                Some(t) if vers.len() == 1 => {
                    if let Some((_, c)) = plan.organismes.0.iter_mut().find(|(k, _)| *k == o) {
                        c.compte = (*t).clone();
                    }
                }
                _ => dire.push(format!(
                    "L'ancien plan créditait au compte {} ce qu'encaisse aujourd'hui {} ; il garde le compte {} : vérifiez-le parmi les organismes.",
                    siens.iter().map(|(_, t, a)| format!("{} (au lieu de {})", t, a)).collect::<Vec<_>>().join(" et "),
                    nom,
                    garde,
                )),
            }
        }
        for (c, nom) in self.noms {
            if ANCIENS_NOMS.iter().any(|(ac, an)| *ac == c.as_str() && *an == nom) {
                continue;
            }
            let portent: Vec<&CleDOrganisme> = plan.organismes.iter().filter(|(_, x)| x.compte == c).map(|(k, _)| k).collect();
            match portent.as_slice() {
                [seul] if !dits.contains(seul) => {
                    let seul = (*seul).clone();
                    if let Some((_, x)) = plan.organismes.0.iter_mut().find(|(k, _)| *k == seul) {
                        x.libelle = nom;
                    }
                }
                [seul] if dits.contains(seul) => {}
                _ => dire.push(format!("L'ancien plan nommait le compte {} « {} » ; {} organismes l'ont aujourd'hui, et ce nom n'est pas repris.", c, nom, portent.len())),
            }
        }
        Ok(dire)
    }
}

/// Le plan comptable de la compagnie, et d'ou il vient (`config/plan-comptable.json` ou le plan livre).
pub fn plan(ctx: &Contexte) -> R<(Plan, String)> {
    Ok((plan_comptable(ctx)?, origine(ctx)?))
}

/// D'ou vient le plan comptable de la compagnie : `config/plan-comptable.json`, ou le plan livre.
fn origine(ctx: &Contexte) -> R<String> {
    Ok(if disque::fichiers::existe_lu(&PLAN_COMPTABLE.dans(&ctx.racine))? {
        PLAN_COMPTABLE.to_string()
    } else {
        "plan livré avec le logiciel (plan-comptable-base.json)".to_string()
    })
}

/// Le plan livre, recouvert par `config/plan-comptable.json`.
pub fn plan_comptable(ctx: &Contexte) -> R<Plan> {
    Ok(plan_et_ancien(ctx)?.0)
}

/// CE QUE L'ANCIEN PLAN DE LA COMPAGNIE DISAIT ET QUE LE PLAN D'AUJOURD'HUI NE REPREND PAS (`AncienPlan::reprendre`), une
/// phrase chacun ; rien : il n'y en a pas, ou tout s'est repris.
pub fn ancien_plan_non_repris(ctx: &Contexte) -> R<Vec<String>> {
    Ok(plan_et_ancien(ctx)?.1)
}

/// Le plan livre, recouvert par `config/plan-comptable.json`, ce qu'il ecrit sous l'ancienne forme repris
/// (`AncienPlan`), et ce qui ne s'en reprend pas.
fn plan_et_ancien(ctx: &Contexte) -> R<(Plan, Vec<String>)> {
    let livre = plan_livre()?;
    match plan_propre(ctx)? {
        Some(p) => recouvert(&livre, p),
        None => Ok((livre, Vec::new())),
    }
}

/// Le plan livre `livre` recouvert par `p`, ce que `p` ecrit sous l'ancienne forme repris, et ce qui ne s'en reprend pas.
fn recouvert(livre: &Plan, mut p: PlanPropre) -> R<(Plan, Vec<String>)> {
    let mut plan = livre.clone();
    let ancien = AncienPlan::tire(&mut p);
    let dits: Vec<CleDOrganisme> = p.organismes.iter().flat_map(|o| o.0.iter().map(|(k, _)| k.clone())).collect();
    plan.recouvrir(p);
    let non_repris = ancien.reprendre(&mut plan, livre, &dits)?;
    Ok((plan, non_repris))
}

/// Le plan livre avec le logiciel (`droit::plan_comptable::plan_livre`), dans la forme que la compagnie recouvre.
fn plan_livre() -> R<Plan> {
    let livre = droit::plan_comptable::plan_livre()?;
    let compte = |c: &CompteLivre| Compte { compte: c.compte.clone(), libelle: c.libelle.to_string() };
    let mut plan = Plan {
        journal: CodeJournal::lire(livre.journal.as_str())?,
        journal_libelle: livre.journal_libelle.to_string(),
        brut: compte(&livre.brut),
        net: CompteNet { compte: livre.net.compte.clone(), libelle: livre.net.libelle.to_string(), par_salarie: None },
        frais: compte(&livre.frais),
        avantages_en_nature: compte(&livre.avantages_en_nature),
        pas: compte(&livre.pas),
        retenues: Ordonne(Vec::new()),
        organismes: Ordonne(Vec::new()),
        a_repartir: compte(&livre.a_repartir),
        a_recuperer: compte(&livre.a_recuperer),
        lignes: Ordonne(Vec::new()),
        regroupements: Ordonne(Vec::new()),
        noms_des_charges: livre.charges.iter().map(|c| (c.compte.clone(), c.libelle.to_string())).collect(),
        provision_conges: ProvisionConges {
            conges: compte(&livre.provision_conges.conges),
            dette: compte(&livre.provision_conges.dette),
            charges: Default::default(),
            dette_charges: Default::default(),
        },
        sections: None,
        poste_analytique: None,
    };
    for c in &livre.retenues {
        plan.retenues.0.extend(c.retenues.iter().map(|Poste { cle, libelle }| (cle.clone(), Retenue { compte: c.compte.clone(), libelle: Some(libelle.to_string()) })));
    }
    for c in &livre.organismes {
        plan.organismes.0.extend(c.organismes.iter().map(|Poste { cle, libelle }| (cle.clone(), Compte { compte: c.compte.clone(), libelle: libelle.to_string() })));
    }
    for c in &livre.charges {
        for Poste { cle, libelle } in &c.lignes {
            let regle = RegleLigne { charge: c.compte.clone(), libelle: Some(libelle.to_string()), tiers: None };
            match cle {
                RegroupementDeComparaison::Cotisation(id) => plan.lignes.0.push((id.clone(), regle)),
                autre => plan.regroupements.0.push((autre.clone(), regle)),
            }
        }
    }
    Ok(plan)
}

/// LA SEULE LECTURE de `config/plan-comptable.json` ; absent, la compagnie ne change rien au plan livre.
fn plan_propre(ctx: &Contexte) -> R<Option<PlanPropre>> {
    let propre = PLAN_COMPTABLE.dans(&ctx.racine);
    if !disque::fichiers::existe_lu(&propre)? {
        return Ok(None);
    }
    let p: PlanPropre = disque::forme::lire_fichier(&propre, "Le plan comptable de la compagnie (config/plan-comptable.json) ne se lit pas : le corriger.")
        .map_err(|m| m.reclasser(Classe::Illisible))?;
    Ok(Some(p))
}

// ------------------------------------------------------------- la page « Plan comptable »

/// UNE LIGNE DE LA PAGE « PLAN COMPTABLE » (Configuration › Plan comptable, Leandre, 21/11/2026, #520 : « une page de la
/// configuration qui puisse tout changer ») : un compte du plan que l'export comptable ecrit, et ce qu'il recoit. Elle
/// s'ecrit par sa place dans le plan : `brut`, `frais`, `avantages_en_nature`, `net`, `pas`, `retenues.<rubrique>`,
/// `organismes.<organisme>`, `lignes.<cotisation>`, `regroupements.<regroupement>`, `provision_conges.conges`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LigneDuPlan {
    Brut,
    Frais,
    AvantagesEnNature,
    Net,
    Pas,
    Retenue(RegleDeRubrique),
    Organisme(CleDOrganisme),
    ARepartir,
    ARecuperer,
    Cotisation(IdDeCotisation),
    Regroupement(RegroupementDeComparaison),
    Conges,
}

/// LA SECTION D'UNE LIGNE DE LA PAGE, dans l'ordre ou elle les montre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionDuPlan {
    Salaires,
    Cotisations,
    Organismes,
    Conges,
}

impl SectionDuPlan {
    /// Son titre.
    pub fn titre(self) -> &'static str {
        match self {
            SectionDuPlan::Salaires => "Salaires",
            SectionDuPlan::Cotisations => "Cotisations",
            SectionDuPlan::Organismes => "Organismes",
            SectionDuPlan::Conges => "Congés",
        }
    }
}

impl LigneDuPlan {
    /// Sa place dans le plan, ecrite.
    pub fn cle(&self) -> String {
        match self {
            LigneDuPlan::Brut => "brut".into(),
            LigneDuPlan::Frais => "frais".into(),
            LigneDuPlan::AvantagesEnNature => "avantages_en_nature".into(),
            LigneDuPlan::Net => "net".into(),
            LigneDuPlan::Pas => "pas".into(),
            LigneDuPlan::Retenue(r) => format!("retenues.{}", r),
            LigneDuPlan::Organisme(o) => format!("organismes.{}", o),
            LigneDuPlan::ARepartir => "a_repartir".into(),
            LigneDuPlan::ARecuperer => "a_recuperer".into(),
            LigneDuPlan::Cotisation(c) => format!("lignes.{}", c),
            LigneDuPlan::Regroupement(r) => format!("regroupements.{}", r),
            LigneDuPlan::Conges => "provision_conges.conges".into(),
        }
    }

    /// Celle qu'ecrit `texte`, ou la phrase qui le refuse.
    pub fn lire(texte: &str) -> R<LigneDuPlan> {
        Ok(match texte {
            "brut" => LigneDuPlan::Brut,
            "frais" => LigneDuPlan::Frais,
            "avantages_en_nature" => LigneDuPlan::AvantagesEnNature,
            "net" => LigneDuPlan::Net,
            "pas" => LigneDuPlan::Pas,
            "a_repartir" => LigneDuPlan::ARepartir,
            "a_recuperer" => LigneDuPlan::ARecuperer,
            "provision_conges.conges" => LigneDuPlan::Conges,
            _ => match texte.split_once('.') {
                // La rubrique qu'une ligne du plan cite est une regle, lue comme le plan la lit.
                Some(("retenues", r)) if !r.is_empty() => {
                    use serde::de::IntoDeserializer;
                    let lue: Result<RegleDeRubrique, serde::de::value::Error> = RegleDeRubrique::deserialize(r.into_deserializer());
                    LigneDuPlan::Retenue(lue.map_err(|e| socle::refus!("« {} » n'est pas une ligne du plan comptable : {}.", texte, e))?)
                }
                Some(("organismes", o)) => LigneDuPlan::Organisme(CleDOrganisme::lire(o)?),
                Some(("lignes", c)) => LigneDuPlan::Cotisation(IdDeCotisation::lire(c)?),
                Some(("regroupements", r)) => LigneDuPlan::Regroupement(RegroupementDeComparaison::lire(r)?),
                _ => return Err(socle::refus!("« {} » n'est pas une ligne du plan comptable.", texte)),
            },
        })
    }

    /// Les comptes qu'elle porte : (un compte debite, un compte credite). Le compte credite des avantages en nature est
    /// un produit (`Plan::avantages_en_nature`), pas un tiers ; celui d'une cotisation est celui de l'organisme qui
    /// l'encaisse (`Organisme`).
    pub fn comptes(&self) -> (bool, bool) {
        match self {
            LigneDuPlan::Brut | LigneDuPlan::Frais | LigneDuPlan::Cotisation(_) | LigneDuPlan::Regroupement(_) => (true, false),
            LigneDuPlan::AvantagesEnNature | LigneDuPlan::Net | LigneDuPlan::Pas | LigneDuPlan::Retenue(_) | LigneDuPlan::ARecuperer | LigneDuPlan::Organisme(_) | LigneDuPlan::ARepartir => (false, true),
            LigneDuPlan::Conges => (true, true),
        }
    }

    /// Sa section.
    pub fn section(&self) -> SectionDuPlan {
        match self {
            LigneDuPlan::Brut | LigneDuPlan::Frais | LigneDuPlan::AvantagesEnNature | LigneDuPlan::Net | LigneDuPlan::Pas | LigneDuPlan::Retenue(_) | LigneDuPlan::ARecuperer => SectionDuPlan::Salaires,
            LigneDuPlan::Cotisation(_) | LigneDuPlan::Regroupement(_) => SectionDuPlan::Cotisations,
            LigneDuPlan::Organisme(_) | LigneDuPlan::ARepartir => SectionDuPlan::Organismes,
            LigneDuPlan::Conges => SectionDuPlan::Conges,
        }
    }
}

impl std::fmt::Display for LigneDuPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.cle())
    }
}

impl Serialize for LigneDuPlan {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.cle())
    }
}

impl<'de> Deserialize<'de> for LigneDuPlan {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = String::deserialize(d)?;
        LigneDuPlan::lire(&texte).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

/// LES COMPTES D'UNE LIGNE DE LA PAGE : son compte de charge et son compte de tiers, ceux qu'elle porte
/// (`LigneDuPlan::comptes`) ; celui qu'elle ne porte pas est vide.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComptesDeLaLigne {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charge: Option<NumeroDeCompte>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiers: Option<NumeroDeCompte>,
}

/// LES COMPTES QUE LA PAGE ENVOIE, ligne par ligne, dans son ordre : la charge de `plan-comptable-enregistrer`.
#[derive(Debug, Clone)]
pub struct ComptesSaisis(pub Vec<(LigneDuPlan, ComptesDeLaLigne)>);

impl<'de> Deserialize<'de> for ComptesSaisis {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        socle::forme::en_ordre(d).map(ComptesSaisis)
    }
}

/// UNE LIGNE DU PLAN TELLE QUE LA PAGE LA MONTRE : la ligne, ce que le compte recoit, et ses comptes.
#[derive(Debug, Clone)]
pub struct LigneMontree {
    pub ligne: LigneDuPlan,
    pub libelle: String,
    pub comptes: ComptesDeLaLigne,
}

/// Le libelle d'une retenue : celui que le plan lui donne, sinon celui de sa rubrique au catalogue de la compagnie ;
/// une retenue dont la rubrique n'est pas au catalogue se dit par sa cle.
fn libelle_de_la_retenue(ctx: &Contexte, cle: &RegleDeRubrique, r: &Retenue) -> R<String> {
    if let Some(l) = &r.libelle {
        return Ok(l.clone());
    }
    Ok(match ctx.lu.catalogues()?.rubrique_du_code(cle.code(), &ctx.aujourdhui)? {
        Some(rub) => rub.libelle,
        None => cle.to_string(),
    })
}

/// LES LIGNES DE LA PAGE, section par section, du plan de la compagnie (le plan livre recouvert par le sien) : les
/// salaires (le brut, les frais, les avantages en nature, le net, le prelevement a la source, chaque retenue), les cotisations (chaque ligne, puis
/// chaque regroupement d'un bulletin importe), les organismes (chacun, et le compte de tiers que ce qu'il encaisse
/// credite), les conges.
pub fn lignes_du_plan(ctx: &Contexte) -> R<(Vec<LigneMontree>, Vec<String>)> {
    let plan = plan_comptable(ctx)?;
    let mut out = Vec::new();
    let charge = |c: &NumeroDeCompte| ComptesDeLaLigne { charge: Some(c.clone()), tiers: None };
    let tiers = |c: &NumeroDeCompte| ComptesDeLaLigne { charge: None, tiers: Some(c.clone()) };
    let deux = |c: &NumeroDeCompte, t: &NumeroDeCompte| ComptesDeLaLigne { charge: Some(c.clone()), tiers: Some(t.clone()) };
    out.push(LigneMontree { ligne: LigneDuPlan::Brut, libelle: plan.brut.libelle.clone(), comptes: charge(&plan.brut.compte) });
    out.push(LigneMontree { ligne: LigneDuPlan::Frais, libelle: plan.frais.libelle.clone(), comptes: charge(&plan.frais.compte) });
    out.push(LigneMontree { ligne: LigneDuPlan::AvantagesEnNature, libelle: plan.avantages_en_nature.libelle.clone(), comptes: tiers(&plan.avantages_en_nature.compte) });
    out.push(LigneMontree { ligne: LigneDuPlan::Net, libelle: plan.net.libelle.clone(), comptes: tiers(&plan.net.compte) });
    out.push(LigneMontree { ligne: LigneDuPlan::Pas, libelle: plan.pas.libelle.clone(), comptes: tiers(&plan.pas.compte) });
    for (k, r) in plan.retenues.iter() {
        out.push(LigneMontree { ligne: LigneDuPlan::Retenue(k.clone()), libelle: libelle_de_la_retenue(ctx, k, r)?, comptes: tiers(&r.compte) });
    }
    out.push(LigneMontree { ligne: LigneDuPlan::ARecuperer, libelle: plan.a_recuperer.libelle.clone(), comptes: tiers(&plan.a_recuperer.compte) });
    // Une ligne que le plan ne nomme pas (le bulletin lui donne alors son libelle) se dit par sa cle.
    let nom = |l: &Option<String>, cle: String| match l {
        Some(l) => l.clone(),
        None => cle,
    };
    for (id, r) in plan.lignes.iter() {
        out.push(LigneMontree { ligne: LigneDuPlan::Cotisation(id.clone()), libelle: nom(&r.libelle, id.to_string()), comptes: charge(&r.charge) });
    }
    for (id, r) in plan.regroupements.iter() {
        out.push(LigneMontree { ligne: LigneDuPlan::Regroupement(id.clone()), libelle: nom(&r.libelle, id.to_string()), comptes: charge(&r.charge) });
    }
    for (o, c) in plan.organismes.iter() {
        out.push(LigneMontree { ligne: LigneDuPlan::Organisme(o.clone()), libelle: c.libelle.clone(), comptes: tiers(&c.compte) });
    }
    // Chaque organisme que les adhesions de la compagnie nomment et que le plan n'a pas : sans compte, ses montants vont
    // au compte d'attente, et la page demande le sien. Des organismes qui ne se lisent pas ne ferment pas la page.
    let mut a_faire = Vec::new();
    match mur::organismes(ctx) {
        Ok(orgs) => {
            let mut vus: Vec<CleDOrganisme> = Vec::new();
            for a in &orgs.adhesions_prevoyance {
                let o = CleDOrganisme::Dsn(droit::organismes::OrganismeDeLaDsn::Identifie(a.delegataire.clone()));
                if plan.organisme(&o).is_some() || vus.contains(&o) {
                    continue;
                }
                let nom = orgs.nom(&o);
                a_faire.push(format!("{} ({}) n'a pas de compte de tiers : ses montants vont au compte {} ; donnez-lui le sien.", nom, o, plan.a_repartir.compte));
                out.push(LigneMontree { ligne: LigneDuPlan::Organisme(o.clone()), libelle: nom, comptes: ComptesDeLaLigne { charge: None, tiers: None } });
                vus.push(o);
            }
        }
        Err(e) if e.vient_du_disque() => return Err(e),
        Err(e) => a_faire.push(format!("Les organismes de la compagnie ne se lisent pas : {} Ceux de ses adhésions n'apparaissent pas ici.", e.phrase)),
    }
    out.push(LigneMontree { ligne: LigneDuPlan::ARepartir, libelle: plan.a_repartir.libelle.clone(), comptes: tiers(&plan.a_repartir.compte) });
    let pc = &plan.provision_conges;
    out.push(LigneMontree { ligne: LigneDuPlan::Conges, libelle: pc.conges.libelle.clone(), comptes: deux(&pc.conges.compte, &pc.dette.compte) });
    Ok((out, a_faire))
}

/// LE PLAN QUE LA COMPAGNIE ECRIT (`config/plan-comptable.json`), tel que la route l'ecrit.
///
/// Plan comptable que la compagnie écrit : `config/plan-comptable.json` : les seuls comptes qui diffèrent du plan
/// livré, et ce qui n'est pas un compte, tel qu'elle l'écrivait), tel que la route l'écrit.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct PlanDeLaCompagnie(PlanPropre);

/// Les entrees de `plan` qui different de `livre`, ou que `livre` n'a pas ; aucune : rien.
fn ce_qui_differe<T: Clone + PartialEq, K: Clone + PartialEq>(plan: &Ordonne<T, K>, livre: &Ordonne<T, K>) -> Option<Ordonne<T, K>> {
    let v: Vec<(K, T)> = plan.0.iter().filter(|(k, v)| !livre.0.iter().any(|(lk, lv)| lk == k && lv == v)).cloned().collect();
    (!v.is_empty()).then_some(Ordonne(v))
}

/// LES COMPTES DU PLAN `plan` QUI DIFFERENT DU PLAN LIVRE, poses sur ce que la compagnie ecrivait (`propre`) : ce qui n'est
/// pas un compte (le journal, les sections, le poste analytique, le modele du sous-compte du net, les notes) reste tel
/// qu'elle l'ecrivait. Un compte revenu a celui du plan livre ne s'ecrit plus.
fn propre_de(plan: &Plan, livre: &Plan, propre: Option<PlanPropre>) -> PlanPropre {
    // Une compagnie sans fichier n'a rien ecrit.
    let mut p = match propre {
        Some(p) => p,
        None => PlanPropre::default(),
    };
    p.brut = (plan.brut != livre.brut).then(|| plan.brut.clone());
    p.net = (plan.net != livre.net).then(|| plan.net.clone());
    p.frais = (plan.frais != livre.frais).then(|| plan.frais.clone());
    p.avantages_en_nature = (plan.avantages_en_nature != livre.avantages_en_nature).then(|| plan.avantages_en_nature.clone());
    p.pas = (plan.pas != livre.pas).then(|| plan.pas.clone());
    p.a_repartir = (plan.a_repartir != livre.a_repartir).then(|| plan.a_repartir.clone());
    p.a_recuperer = (plan.a_recuperer != livre.a_recuperer).then(|| plan.a_recuperer.clone());
    p.provision_conges = (plan.provision_conges != livre.provision_conges).then(|| plan.provision_conges.clone());
    p.retenues = ce_qui_differe(&plan.retenues, &livre.retenues);
    // Ce que l'ancien plan ecrivait ne se reecrit que tant qu'il ne s'en reprend pas tout (`garder_l_ancien`).
    p.tiers = None;
    p.organismes = ce_qui_differe(&plan.organismes, &livre.organismes);
    p.lignes = ce_qui_differe(&plan.lignes, &livre.lignes);
    p.regroupements = ce_qui_differe(&plan.regroupements, &livre.regroupements);
    p
}

/// CE QUI EST UN COMPTE dans une entree du plan : ses numeros. Son libelle n'en est pas un : un libelle propre a la
/// compagnie, ou un ancien libelle recopie dans son fichier, ne fait pas dire qu'un compte differe, et « Remettre les
/// comptes livrés » le laisse. Le nom d'un organisme non plus.
trait SesComptes {
    fn numeros(&self) -> Vec<&NumeroDeCompte>;
    /// Elle-meme, aux comptes de `livre` ; le reste (le libelle) tel qu'elle le dit.
    fn aux_comptes_de(&self, livre: &Self) -> Self;
}

impl SesComptes for Compte {
    fn numeros(&self) -> Vec<&NumeroDeCompte> {
        vec![&self.compte]
    }
    fn aux_comptes_de(&self, livre: &Self) -> Self {
        Compte { compte: livre.compte.clone(), libelle: self.libelle.clone() }
    }
}

impl SesComptes for CompteNet {
    fn numeros(&self) -> Vec<&NumeroDeCompte> {
        vec![&self.compte]
    }
    fn aux_comptes_de(&self, livre: &Self) -> Self {
        CompteNet { compte: livre.compte.clone(), ..self.clone() }
    }
}

impl SesComptes for Retenue {
    fn numeros(&self) -> Vec<&NumeroDeCompte> {
        vec![&self.compte]
    }
    fn aux_comptes_de(&self, livre: &Self) -> Self {
        Retenue { compte: livre.compte.clone(), libelle: self.libelle.clone() }
    }
}

impl SesComptes for RegleLigne {
    fn numeros(&self) -> Vec<&NumeroDeCompte> {
        vec![&self.charge]
    }
    fn aux_comptes_de(&self, livre: &Self) -> Self {
        self.au_compte(livre.charge.clone())
    }
}

impl SesComptes for ProvisionConges {
    fn numeros(&self) -> Vec<&NumeroDeCompte> {
        vec![&self.conges.compte, &self.dette.compte]
    }
    fn aux_comptes_de(&self, livre: &Self) -> Self {
        ProvisionConges {
            conges: self.conges.aux_comptes_de(&livre.conges),
            dette: self.dette.aux_comptes_de(&livre.dette),
            charges: self.charges,
            dette_charges: self.dette_charges,
        }
    }
}

/// Les comptes de `a` sont-ils ceux de `b` ?
fn memes_comptes<T: SesComptes>(a: &T, b: &T) -> bool {
    a.numeros() == b.numeros()
}

/// Une entree de `plan` que `livre` a aussi, sous d'autres comptes ? Une entree que le plan livre n'a pas (la retenue
/// d'une rubrique de la compagnie) n'a rien a quoi se comparer.
fn un_compte_differe<T: SesComptes, K: PartialEq>(plan: &Ordonne<T, K>, livre: &Ordonne<T, K>) -> bool {
    plan.0.iter().any(|(k, v)| livre.0.iter().any(|(lk, lv)| lk == k && !memes_comptes(v, lv)))
}

/// Les entrees que la compagnie ecrit (`propre`), remises aux comptes de `livre` : une entree qui n'en differait que par
/// ses comptes ne s'ecrit plus ; son libelle propre reste ; une entree que le plan livre n'a pas reste telle quelle.
fn remises<T: SesComptes + PartialEq + Clone, K: PartialEq + Clone>(propre: Option<Ordonne<T, K>>, livre: &Ordonne<T, K>) -> Option<Ordonne<T, K>> {
    let v: Vec<(K, T)> = propre?
        .0
        .into_iter()
        .filter_map(|(k, v)| match livre.0.iter().find(|(lk, _)| *lk == k) {
            Some((_, lv)) => Some(v.aux_comptes_de(lv)).filter(|r| r != lv).map(|r| (k, r)),
            None => Some((k, v)),
        })
        .collect();
    (!v.is_empty()).then_some(Ordonne(v))
}

/// Une entree seule que la compagnie ecrit, remise aux comptes de `livre` (`remises`).
fn remise<T: SesComptes + PartialEq>(propre: Option<T>, livre: &T) -> Option<T> {
    propre.map(|v| v.aux_comptes_de(livre)).filter(|v| v != livre)
}

/// LES COMPTES DE LA COMPAGNIE DIFFERENT-ILS DU PLAN LIVRE ? (« Remettre les comptes livrés » n'a sinon rien a faire.)
/// Seuls les comptes comptent (`SesComptes`).
pub fn comptes_changes(ctx: &Contexte) -> R<bool> {
    let livre = plan_livre()?;
    let plan = plan_comptable(ctx)?;
    Ok(!memes_comptes(&plan.brut, &livre.brut)
        || !memes_comptes(&plan.net, &livre.net)
        || !memes_comptes(&plan.frais, &livre.frais)
        || !memes_comptes(&plan.avantages_en_nature, &livre.avantages_en_nature)
        || !memes_comptes(&plan.pas, &livre.pas)
        || !memes_comptes(&plan.a_repartir, &livre.a_repartir)
        || !memes_comptes(&plan.a_recuperer, &livre.a_recuperer)
        || !memes_comptes(&plan.provision_conges, &livre.provision_conges)
        || un_compte_differe(&plan.retenues, &livre.retenues)
        || un_compte_differe(&plan.lignes, &livre.lignes)
        || un_compte_differe(&plan.regroupements, &livre.regroupements)
        || un_compte_differe(&plan.organismes, &livre.organismes))
}

/// CE QUE L'ANCIEN PLAN `ancien` ECRIVAIT ET QUI NE S'EN REPREND PAS SE GARDE dans le plan a ecrire `neuf`, tel qu'il
/// s'ecrivait (le compte de tiers de chaque ligne et de chaque regroupement, le nom des comptes) : sa phrase se dit
/// jusqu'a ce que la compagnie dise le compte des organismes qu'elle nomme (`AncienPlan::reprendre`). Quand plus rien
/// ne se dit, il ne s'ecrit plus.
fn garder_l_ancien(neuf: &mut PlanPropre, ancien: &PlanPropre, livre: &Plan) -> R<()> {
    let mut garde = neuf.clone();
    garde.tiers = ancien.tiers.clone();
    fn reporter<K: PartialEq + Clone>(garde: &mut Option<Ordonne<RegleLigne, K>>, ancien: &Option<Ordonne<RegleLigne, K>>, livre: &Ordonne<RegleLigne, K>) {
        for (k, r) in ancien.iter().flat_map(|o| o.0.iter()).filter(|(_, r)| r.tiers.is_some()) {
            let lignes = garde.get_or_insert_with(|| Ordonne(Vec::new()));
            match lignes.0.iter_mut().find(|(x, _)| x == k) {
                Some((_, x)) => x.tiers = r.tiers.clone(),
                // Une ligne que le plan a ecrire ne dit plus porte les comptes du plan livre, et l'ancien compte de tiers.
                None => {
                    let base = match livre.get(k) {
                        Some(l) => l.clone(),
                        None => r.clone(),
                    };
                    lignes.0.push((k.clone(), RegleLigne { tiers: r.tiers.clone(), ..base }));
                }
            }
        }
    }
    reporter(&mut garde.lignes, &ancien.lignes, &livre.lignes);
    reporter(&mut garde.regroupements, &ancien.regroupements, &livre.regroupements);
    if !recouvert(livre, garde.clone())?.1.is_empty() {
        *neuf = garde;
    }
    Ok(())
}

/// CE QUE LA PAGE ENVOIE, POSE SUR LE PLAN DE LA COMPAGNIE : chaque ligne prend ses comptes (plusieurs organismes
/// peuvent avoir le meme compte de tiers). Rend le plan a ecrire (`config/plan-comptable.json`,
/// les seuls comptes qui different du plan livre, `propre_de`), ou rien quand rien ne change. Un compte vide d'une ligne
/// qui le porte, un compte sur une ligne qui ne le porte pas, une ligne que le plan n'a pas : refus, rien n'est ecrit.
pub fn plan_saisi(ctx: &Contexte, saisis: &ComptesSaisis) -> R<Option<PlanDeLaCompagnie>> {
    let livre = plan_livre()?;
    let propre = plan_propre(ctx)?;
    let mut plan = plan_comptable(ctx)?;
    for (ligne, c) in &saisis.0 {
        // Un organisme que le plan n'a pas (celui d'une adhesion, `lignes_du_plan`) y entre avec le compte qu'on lui
        // donne ; sans compte, rien ne s'ecrit pour lui.
        if let LigneDuPlan::Organisme(o) = ligne {
            if plan.organisme(o).is_none() && c.charge.is_none() {
                if let Some(t) = &c.tiers {
                    let nom = mur::organismes(ctx)?.nom(o);
                    plan.organismes.0.push((o.clone(), Compte { compte: t.clone(), libelle: nom }));
                }
                continue;
            }
        }
        let (avec_charge, avec_tiers) = ligne.comptes();
        let quoi = ligne.section().titre();
        let compte = |dit: &Option<NumeroDeCompte>, porte: bool, nom: &str| -> R<Option<NumeroDeCompte>> {
            match (dit, porte) {
                (Some(x), true) => Ok(Some(x.clone())),
                (None, true) => Err(socle::refus!("{} : le compte {} d'une ligne est vide ; écrivez-le. Rien n'est écrit.", quoi, nom)),
                (Some(_), false) => Err(socle::refus!("{} : une ligne n'a pas de compte {} ; retirez-le. Rien n'est écrit.", quoi, nom)),
                (None, false) => Ok(None),
            }
        };
        let charge = compte(&c.charge, avec_charge, "de charge")?;
        let tiers = compte(&c.tiers, avec_tiers, "de tiers")?;
        let manque = || socle::refus!("« {} » n'est pas une ligne du plan comptable. Rien n'est écrit.", ligne);
        match (ligne, charge, tiers) {
            (LigneDuPlan::Brut, Some(ch), _) => plan.brut.compte = ch,
            (LigneDuPlan::Frais, Some(ch), _) => plan.frais.compte = ch,
            (LigneDuPlan::AvantagesEnNature, _, Some(t)) => plan.avantages_en_nature.compte = t,
            (LigneDuPlan::Net, _, Some(t)) => plan.net.compte = t,
            (LigneDuPlan::Pas, _, Some(t)) => plan.pas.compte = t,
            (LigneDuPlan::Retenue(k), _, Some(t)) => plan.retenues.0.iter_mut().find(|(x, _)| x == k).ok_or_else(manque)?.1.compte = t,
            (LigneDuPlan::Cotisation(id), Some(ch), _) => plan.lignes.0.iter_mut().find(|(x, _)| x == id).ok_or_else(manque)?.1.charge = ch,
            (LigneDuPlan::Regroupement(id), Some(ch), _) => plan.regroupements.0.iter_mut().find(|(x, _)| x == id).ok_or_else(manque)?.1.charge = ch,
            (LigneDuPlan::Organisme(o), _, Some(t)) => plan.organismes.0.iter_mut().find(|(x, _)| x == o).ok_or_else(manque)?.1.compte = t,
            (LigneDuPlan::ARepartir, _, Some(t)) => plan.a_repartir.compte = t,
            (LigneDuPlan::ARecuperer, _, Some(t)) => plan.a_recuperer.compte = t,
            (LigneDuPlan::Conges, Some(ch), Some(t)) => {
                plan.provision_conges.conges.compte = ch;
                plan.provision_conges.dette.compte = t;
            }
            _ => return Err(manque()),
        }
    }
    let mut neuf = propre_de(&plan, &livre, propre.clone());
    if let Some(p) = &propre {
        garder_l_ancien(&mut neuf, p, &livre)?;
    }
    Ok((Some(&neuf) != propre.as_ref() && !(propre.is_none() && neuf == PlanPropre::default())).then_some(PlanDeLaCompagnie(neuf)))
}

/// « REMETTRE LES COMPTES LIVRÉS » : le plan de la compagnie, chaque compte remis a celui du plan livre (`remises`). Ce
/// qui n'est pas un compte reste (le journal, les sections, le poste analytique, le modele du sous-compte du net, un
/// libelle propre, le nom d'un organisme), et ce que le plan livre n'a pas (une retenue d'une rubrique de la compagnie)
/// aussi : le plan livre n'a rien a remettre a sa place. Rend le plan a ecrire, ou rien quand aucun compte ne differe du
/// plan livre.
pub fn plan_livre_remis(ctx: &Contexte) -> R<Option<PlanDeLaCompagnie>> {
    let Some(mut p) = plan_propre(ctx)? else { return Ok(None) };
    if !comptes_changes(ctx)? {
        return Ok(None);
    }
    let livre = plan_livre()?;
    // Ce que l'ancien plan ecrivait par ligne ne se garde plus : chaque compte revient a celui du plan livre.
    AncienPlan::tire(&mut p);
    p.brut = remise(p.brut, &livre.brut);
    p.a_repartir = remise(p.a_repartir, &livre.a_repartir);
    p.a_recuperer = remise(p.a_recuperer, &livre.a_recuperer);
    p.frais = remise(p.frais, &livre.frais);
    p.avantages_en_nature = remise(p.avantages_en_nature, &livre.avantages_en_nature);
    p.pas = remise(p.pas, &livre.pas);
    p.net = remise(p.net, &livre.net);
    p.provision_conges = remise(p.provision_conges, &livre.provision_conges);
    p.retenues = remises(p.retenues, &livre.retenues);
    p.lignes = remises(p.lignes, &livre.lignes);
    p.regroupements = remises(p.regroupements, &livre.regroupements);
    p.organismes = remises(p.organismes, &livre.organismes);
    Ok(Some(PlanDeLaCompagnie(p)))
}

/// Ce qui, dans le plan comptable, ne
/// passerait pas dans ce format -- avant l'export.
pub fn controler_plan(ctx: &Contexte, format: FormatDExport) -> R<Vec<String>> {
    // Un format dont les tables ne bornent pas les zones n'a rien qui depasse.
    Ok(tables().limites.get(&format).map(|lim| controler_contre(ctx, format, lim)).transpose()?.into_iter().flatten().collect())
}

fn controler_contre(ctx: &Contexte, format: FormatDExport, lim: &Limite) -> R<Vec<String>> {
    let plan = plan_comptable(ctx)?;
    let (lim_journal, nom_format) = (lim.journal, lim.nom.as_str());
    let mut comptes: HashSet<NumeroDeCompte> = HashSet::new();
    for c in [&plan.brut.compte, &plan.net.compte, &plan.pas.compte, &plan.avantages_en_nature.compte, &plan.a_recuperer.compte] {
        comptes.insert(c.clone());
    }
    for regle in plan.lignes.iter().map(|(_, r)| r).chain(plan.regroupements.iter().map(|(_, r)| r)) {
        comptes.insert(regle.charge.clone());
    }
    comptes.extend(plan.organismes.iter().map(|(_, c)| c.compte.clone()));
    for (_, regle) in plan.retenues.iter() {
        comptes.insert(regle.compte.clone());
    }
    let mut msgs: Vec<String> = Vec::new();
    let mut fiches: Vec<(&droit::contexte::IdSalarie, &droit::fiche::FicheSalarie)> = ctx.salaries.iter().collect();
    fiches.sort_by(|a, b| a.0.cmp(b.0));
    for (cle, s) in fiches {
        match compte_du_salarie(&plan, s, cle) {
            Ok(Some(c)) => {
                comptes.insert(c);
            }
            Ok(None) => {}
            Err(Refus::Operation(m)) => msgs.push(m),
            Err(Refus::Autre(e)) => return Err(e),
        }
    }
    let journal = plan.journal.as_str();
    let mut tries: Vec<&NumeroDeCompte> = comptes.iter().collect();
    tries.sort();
    for c in tries.into_iter().map(NumeroDeCompte::as_str) {
        if let Some(lim_compte) = lim.compte.filter(|l| c.chars().count() > *l) {
            msgs.push(format!("{} : le compte « {} » a {} caractères, la zone en prend {}.", nom_format, c, c.chars().count(), lim_compte));
        } else if format == FormatDExport::Quadra && !c.chars().all(|x| x.is_ascii_digit()) {
            msgs.push(format!(
                "Quadra : le compte « {} » n'est pas numérique ; Quadra range les comptes de lettres parmi les tiers (clients, fournisseurs).",
                c
            ));
        }
    }
    if journal.chars().count() > lim_journal {
        msgs.push(format!("{} : le journal « {} » a {} caractères, la zone en prend {}.", nom_format, journal, journal.chars().count(), lim_journal));
    }
    if format == FormatDExport::Pennylane && !journal.chars().all(char::is_alphabetic) {
        msgs.push(format!("Pennylane : le code journal « {} » ne doit porter que des lettres.", journal));
    }
    Ok(msgs)
}

pub enum Refus {
    /// Un refus `Refuse` : `controler_plan` le rend en phrase.
    Operation(String),
    Autre(Echec),
}

/// Le sous-compte 421 d'un salarie, ou `None` si le plan n'en tient pas (`net.par_salarie` absent) ou que son modele se
/// remplit a vide (aucun sous-compte).
pub fn compte_du_salarie(plan: &Plan, salarie: &droit::fiche::ChampsSalarie, cle: &droit::contexte::IdSalarie) -> Result<Option<NumeroDeCompte>, Refus> {
    let Some(modele) = &plan.net.par_salarie else { return Ok(None) };
    if modele.is_empty() {
        return Err(Refus::Operation(
            "Le modèle du compte individuel (net.par_salarie du plan comptable) est vide : le retirer pour un seul 421, ou l'écrire (« 421{code:03} », « 421{cle} »).".to_string(),
        ));
    }
    let code = match salarie.code_salarie.portee() {
        Some(t) => EntierEcrit::lu(t.trim()).map_err(|e| {
            Refus::Operation(format!("Le code salarié de {} : « {} » n'est pas un entier que le modèle sait écrire ({}).", cle, t.trim(), e))
        })?,
        None => None,
    };
    let rempli = formater(modele, code, cle.as_str(), 0).map_err(|(classe, message)| {
        // `compte_du_salarie` ne rattrape qu'une valeur illisible ou qui manque ; le reste traverse.
        match classe {
            Classe::Illisible | Classe::Manque => {}
            Classe::FormeNonPortee => {
                return Refus::Autre(Echec {
                    a_part: Some(socle::echec::Lieu { cle: Some("net.par_salarie".to_string()), detail: Some(message), ..socle::echec::Lieu::default() }.into()),
                    ..erreur(
                        Classe::Refuse,
                        socle::mots!(
                            "Le modèle du compte individuel « {} » emploie une forme que le logiciel ne sait pas remplir : l'écrire autrement dans le plan comptable.",
                            modele
                        ),
                    )
                })
            }
            autre => return Refus::Autre(erreur(autre, message)),
        }
        Refus::Operation(format!(
            "Le modèle du compte individuel « {} » (net.par_salarie du plan comptable) ne se remplit pas pour {} : {}. Modèles possibles : « 421{{code:03}} », « 421{{cle}} ».",
            modele,
            cle,
            message
        ))
    })?;
    if rempli.is_empty() {
        return Ok(None);
    }
    match NumeroDeCompte::lire(&rempli) {
        Ok(c) => Ok(Some(c)),
        Err(e) => Err(Refus::Operation(format!(
            "Le modèle du compte individuel « {} » (net.par_salarie du plan comptable) donne pour {} le compte « {} », que le logiciel ne prend pas : {}",
            modele, cle, rempli, e.phrase
        ))),
    }
}

// ------------------------------------------------------------- str.format

/// `FormeNonPortee` : une forme que ce module refuse.
type Faute = (Classe, String);

/// `code` est l'entier de la fiche, ou "" s'il
/// n'en a pas. Refuse, sous la classe de l'erreur (`Illisible`, `Manque`...) et une phrase en francais, en suivant `MarkupIterator_next` et
/// `parse_field`.
fn formater(modele: &str, code: Option<EntierEcrit>, cle: &str, profondeur: u32) -> Result<String, Faute> {
    if profondeur >= 2 {
        return Err((Classe::Illisible, "mise en forme imbriquée trop profondément".into()));
    }
    let c: Vec<char> = modele.chars().collect();
    let mut sortie = String::new();
    let mut i = 0;
    let mut auto: Option<bool> = None; // Some(true) : numerotation automatique, Some(false) : manuelle
    let mut prochain = 0usize;
    while i < c.len() {
        let x = c[i];
        i += 1;
        match x {
            '{' | '}' => {
                let au_bout = i >= c.len();
                if x == '}' && (au_bout || c[i] != '}') {
                    return Err((Classe::Illisible, "« } » seule".into()));
                }
                if au_bout && x == '{' {
                    return Err((Classe::Illisible, "« { » seule".into()));
                }
                if c[i] == x {
                    sortie.push(x);
                    i += 1;
                    continue;
                }
                let (nom, spec, conversion, a_developper) = lire_champ(&c, &mut i)?;
                sortie.push_str(&remplir(&nom, &spec, conversion, a_developper, code, cle, profondeur, &mut auto, &mut prochain)?);
            }
            x => sortie.push(x),
        }
    }
    Ok(sortie)
}

/// `parse_field` : le nom, la specification, la conversion, et si la specification
/// porte des champs a developper. `i` est apres l'accolade ouvrante.
fn lire_champ(c: &[char], i: &mut usize) -> Result<(String, String, Option<char>, bool), Faute> {
    let debut = *i;
    let mut dernier = '\0';
    while *i < c.len() {
        dernier = c[*i];
        *i += 1;
        match dernier {
            '{' => return Err((Classe::Illisible, "« { » inattendue dans un nom de champ".into())),
            '[' => {
                while *i < c.len() && c[*i] != ']' {
                    *i += 1;
                }
                continue;
            }
            '}' | ':' | '!' => break,
            _ => continue,
        }
    }
    let nom: String = c[debut..(*i).saturating_sub(1).max(debut)].iter().collect();
    if dernier == '!' || dernier == ':' {
        let mut conversion = None;
        if dernier == '!' {
            if *i >= c.len() {
                return Err((Classe::Illisible, "conversion inachevée après « ! »".into()));
            }
            conversion = Some(c[*i]);
            *i += 1;
            if *i < c.len() {
                let x = c[*i];
                *i += 1;
                if x == '}' {
                    return Ok((nom, String::new(), conversion, false));
                }
                if x != ':' {
                    return Err((Classe::Illisible, "« : » attendu après la conversion".into()));
                }
            }
        }
        let debut_spec = *i;
        let (mut niveau, mut a_developper) = (1, false);
        while *i < c.len() {
            let x = c[*i];
            *i += 1;
            match x {
                '{' => {
                    a_developper = true;
                    niveau += 1;
                }
                '}' => {
                    niveau -= 1;
                    if niveau == 0 {
                        return Ok((nom, c[debut_spec..*i - 1].iter().collect(), conversion, a_developper));
                    }
                }
                _ => {}
            }
        }
        return Err((Classe::Illisible, "« { » sans « } » dans la mise en forme".into()));
    }
    if dernier != '}' {
        return Err((Classe::Illisible, "« } » attendue avant la fin".into()));
    }
    Ok((nom, String::new(), None, false))
}

enum Objet {
    Entier(EntierEcrit),
    Texte(String),
}

/// Les attributs que l'entier et le texte portent et que ce modele ne sait
/// pas rendre (une methode se montre par son adresse en memoire).
const METHODES_ENTIER: [&str; 9] = ["as_integer_ratio", "bit_count", "bit_length", "conjugate", "from_bytes", "to_bytes", "is_integer", "__class__", "__doc__"];
const METHODES_TEXTE: [&str; 47] = [
    "capitalize", "casefold", "center", "count", "encode", "endswith", "expandtabs", "find", "format", "format_map", "index", "isalnum", "isalpha", "isascii",
    "isdecimal", "isdigit", "isidentifier", "islower", "isnumeric", "isprintable", "isspace", "istitle", "isupper", "join", "ljust", "lower", "lstrip",
    "maketrans", "partition", "removeprefix", "removesuffix", "replace", "rfind", "rindex", "rjust", "rpartition", "rsplit", "rstrip", "split", "splitlines",
    "startswith", "strip", "swapcase", "title", "translate", "upper", "zfill",
];

/// `get_field_object` : le champ `nom` (`code`, `cle`, un numero, avec ses `.attribut`
/// et ses `[indice]`).
fn resoudre(nom: &str, code: Option<EntierEcrit>, cle: &str, auto: &mut Option<bool>, prochain: &mut usize) -> Result<Objet, Faute> {
    let c: Vec<char> = nom.chars().collect();
    let fin_premier = c.iter().take_while(|x| **x != '.' && **x != '[').count();
    let premier: String = c[..fin_premier].iter().collect();
    let mut objet = if premier.is_empty() || premier.chars().all(|x| x.is_ascii_digit()) {
        let n = if premier.is_empty() {
            if *auto == Some(false) {
                return Err((Classe::Illisible, "champs numérotés et non numérotés mêlés".into()));
            }
            *auto = Some(true);
            *prochain += 1;
            (*prochain - 1).to_string()
        } else {
            if *auto == Some(true) {
                return Err((Classe::Illisible, "champs numérotés et non numérotés mêlés".into()));
            }
            *auto = Some(false);
            match premier.trim_start_matches('0') {
                "" => "0".to_string(),
                n => n.to_string(),
            }
        };
        return Err((Classe::Manque, format!("champ {{{}}} sans valeur (seuls {{code}} et {{cle}} en ont une)", n)));
    } else if premier == "code" {
        match code {
            Some(n) => Objet::Entier(n),
            None => Objet::Texte(String::new()),
        }
    } else if premier == "cle" {
        Objet::Texte(cle.to_string())
    } else {
        return Err((Classe::Manque, format!("champ {} inconnu (seuls code et cle en ont un)", repr(&premier))));
    };
    let mut i = fin_premier;
    while i < c.len() {
        if c[i] == '.' {
            i += 1;
            let debut = i;
            while i < c.len() && c[i] != '.' && c[i] != '[' {
                i += 1;
            }
            let attribut: String = c[debut..i].iter().collect();
            if attribut.is_empty() {
                return Err((Classe::Illisible, "attribut vide".into()));
            }
            objet = match (&objet, attribut.as_str()) {
                (Objet::Entier(n), "real") | (Objet::Entier(n), "numerator") => Objet::Entier(*n),
                (Objet::Entier(_), "imag") => Objet::Entier(EntierEcrit::ZERO),
                (Objet::Entier(_), "denominator") => Objet::Entier(EntierEcrit::UN),
                (Objet::Entier(_), a) if METHODES_ENTIER.contains(&a) => return Err((Classe::FormeNonPortee, format!("l'attribut « {} » d'un entier", a))),
                (Objet::Texte(_), a) if METHODES_TEXTE.contains(&a) || a.starts_with("__") => {
                    return Err((Classe::FormeNonPortee, format!("l'attribut « {} » d'un texte", a)))
                }
                (Objet::Entier(_), a) => return Err((Classe::Illisible, format!("un nombre entier n'a pas d'attribut « {} »", a))),
                (Objet::Texte(_), a) => return Err((Classe::Illisible, format!("un texte n'a pas d'attribut « {} »", a))),
            };
        } else {
            // c[i] == '[' : `[indice]`
            i += 1;
            let debut = i;
            while i < c.len() && c[i] != ']' {
                i += 1;
            }
            if i >= c.len() {
                return Err((Classe::Illisible, "« ] » manquant".into()));
            }
            let indice: String = c[debut..i].iter().collect();
            i += 1;
            if indice.is_empty() {
                return Err((Classe::Illisible, "attribut vide".into()));
            }
            if i < c.len() && c[i] != '.' && c[i] != '[' {
                return Err((Classe::Illisible, "seuls « . » ou « [ » suivent « ] »".into()));
            }
            objet = match &objet {
                Objet::Entier(_) => return Err((Classe::MalFormee, "un nombre entier ne s'indexe pas".into())),
                Objet::Texte(t) => {
                    if !indice.chars().all(|x| x.is_ascii_digit()) {
                        return Err((Classe::MalFormee, "un texte ne s'indexe que par un nombre".into()));
                    }
                    match indice.parse::<usize>() {
                        Ok(n) => match t.chars().nth(n) {
                            Some(x) => Objet::Texte(x.to_string()),
                            None => return Err((Classe::Manque, format!("indice {} hors du texte", indice))),
                        },
                        Err(e) => return Err((Classe::Manque, format!("indice {} hors du texte ({})", indice, e))),
                    }
                }
            };
        }
    }
    Ok(objet)
}

/// `output_markup` : le champ resolu, converti, mis en forme.
fn remplir(
    nom: &str,
    spec: &str,
    conversion: Option<char>,
    a_developper: bool,
    code: Option<EntierEcrit>,
    cle: &str,
    profondeur: u32,
    auto: &mut Option<bool>,
    prochain: &mut usize,
) -> Result<String, Faute> {
    let objet = resoudre(nom, code, cle, auto, prochain)?;
    let objet = match conversion {
        None => objet,
        Some('s') => Objet::Texte(match objet {
            Objet::Entier(n) => n.to_string(),
            Objet::Texte(t) => t,
        }),
        Some('r') | Some('a') => Objet::Texte(match objet {
            Objet::Entier(n) => n.to_string(),
            Objet::Texte(t) => {
                let r = repr(&t);
                if conversion == Some('a') {
                    r.chars()
                        .map(|x| match x as u32 {
                            0..=0x7f => x.to_string(),
                            0x80..=0xff => format!("\\x{:02x}", x as u32),
                            0x100..=0xffff => format!("\\u{:04x}", x as u32),
                            n => format!("\\U{:08x}", n),
                        })
                        .collect()
                } else {
                    r
                }
            }
        }),
        Some(x) => return Err((Classe::Illisible, format!("conversion « !{} » inconnue", x))),
    };
    let spec = if a_developper { formater(spec, code, cle, profondeur + 1)? } else { spec.to_string() };
    mettre_en_forme(&objet, &spec)
}

struct Specification {
    remplissage: char,
    alignement: Option<char>,
    signe: Option<char>,
    diese: bool,
    zero: bool,
    largeur: Option<usize>,
    groupe: Option<char>,
    precision: Option<usize>,
    genre: Option<char>,
}

fn lire_specification(spec: &str, nom_du_type: &str) -> Result<Specification, Faute> {
    let c: Vec<char> = spec.chars().collect();
    let invalide = || (Classe::Illisible, format!("mise en forme « {} » invalide pour {}", spec, socle::fichiers::nature(nom_du_type)));
    let est_align = |x: char| matches!(x, '<' | '>' | '=' | '^');
    let mut s = Specification { remplissage: ' ', alignement: None, signe: None, diese: false, zero: false, largeur: None, groupe: None, precision: None, genre: None };
    let mut i = 0;
    if c.len() >= 2 && est_align(c[1]) {
        s.remplissage = c[0];
        s.alignement = Some(c[1]);
        i = 2;
    } else if !c.is_empty() && est_align(c[0]) {
        s.alignement = Some(c[0]);
        i = 1;
    }
    if i < c.len() && matches!(c[i], '+' | '-' | ' ') {
        s.signe = Some(c[i]);
        i += 1;
    }
    if i < c.len() && c[i] == '#' {
        s.diese = true;
        i += 1;
    }
    if i < c.len() && c[i] == '0' {
        s.zero = true;
        i += 1;
    }
    let debut = i;
    while i < c.len() && c[i].is_ascii_digit() {
        i += 1;
    }
    if i > debut {
        s.largeur = Some(c[debut..i].iter().collect::<String>().parse().map_err(|_| (Classe::Illisible, "nombre trop grand dans la mise en forme".to_string()))?);
    }
    if i < c.len() && matches!(c[i], ',' | '_') {
        s.groupe = Some(c[i]);
        i += 1;
    }
    if i < c.len() && c[i] == '.' {
        i += 1;
        let debut = i;
        while i < c.len() && c[i].is_ascii_digit() {
            i += 1;
        }
        if i == debut {
            return Err((Classe::Illisible, "précision manquante après « . »".into()));
        }
        s.precision = Some(c[debut..i].iter().collect::<String>().parse().map_err(|_| (Classe::Illisible, "nombre trop grand dans la mise en forme".to_string()))?);
    }
    if i < c.len() {
        s.genre = Some(c[i]);
        i += 1;
    }
    if i < c.len() {
        return Err(invalide());
    }
    Ok(s)
}

/// `format(objet, spec)`.
fn mettre_en_forme(objet: &Objet, spec: &str) -> Result<String, Faute> {
    match objet {
        Objet::Texte(t) => {
            if spec.is_empty() {
                return Ok(t.clone());
            }
            let s = lire_specification(spec, "str")?;
            if let Some(g) = s.genre.filter(|g| *g != 's') {
                return Err((Classe::Illisible, format!("type « {} » inconnu pour un texte", g)));
            }
            if s.signe.is_some() {
                return Err((Classe::Illisible, "pas de signe pour un texte".into()));
            }
            if s.diese {
                return Err((Classe::Illisible, "pas de forme « # » pour un texte".into()));
            }
            if s.alignement == Some('=') {
                return Err((Classe::Illisible, "pas d'alignement « = » pour un texte".into()));
            }
            if let Some(g) = s.groupe {
                return Err((Classe::Illisible, format!("pas de « {} » avec « s »", g)));
            }
            let mut texte: String = t.clone();
            if let Some(p) = s.precision {
                texte = texte.chars().take(p).collect();
            }
            // Sans alignement dit, un texte se cale a gauche (`format`).
            let (remplissage, alignement) = match s.alignement {
                Some(a) => (s.remplissage, a),
                None => (if s.zero { '0' } else { s.remplissage }, '<'),
            };
            Ok(remplir_largeur(&texte, s.largeur, remplissage, alignement))
        }
        Objet::Entier(n) => {
            if spec.is_empty() {
                return Ok(n.to_string());
            }
            let s = lire_specification(spec, "int")?;
            // Sans type dit, un entier s'ecrit en decimal (`d`).
            let genre = match s.genre {
                Some(g) => g,
                None => 'd',
            };
            if matches!(genre, 'e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%') {
                return Err((Classe::FormeNonPortee, format!("le type « {} » appliqué à un entier", genre)));
            }
            if !matches!(genre, 'd' | 'n' | 'x' | 'X' | 'o' | 'b' | 'c') {
                return Err((Classe::Illisible, format!("type « {} » inconnu pour un nombre entier", genre)));
            }
            if s.precision.is_some() {
                return Err((Classe::Illisible, "pas de précision pour un nombre entier".into()));
            }
            if s.groupe.is_some() && (s.zero || s.alignement == Some('=')) {
                return Err((Classe::FormeNonPortee, "le groupement des milliers avec remplissage de zéros".into()));
            }
            let negatif = n.negatif();
            let mut corps = match genre {
                'c' => {
                    return match n.caractere() {
                        Some(x) => Ok(x.to_string()),
                        None => Err((Classe::Illisible, format!("{} n'est pas un caractère (%c)", n))),
                    }
                }
                base => n.absolu_en(base),
            };
            if let (Some(g), 'd') = (s.groupe, genre) {
                let chiffres: Vec<char> = corps.chars().collect();
                let mut groupes = String::new();
                for (k, ch) in chiffres.iter().enumerate() {
                    if k > 0 && (chiffres.len() - k) % 3 == 0 {
                        groupes.push(g);
                    }
                    groupes.push(*ch);
                }
                corps = groupes;
            }
            let prefixe = if s.diese {
                match genre {
                    'x' => "0x",
                    'X' => "0X",
                    'o' => "0o",
                    'b' => "0b",
                    'd' | 'n' | 'c' => "",
                    autre => return Err((Classe::Illisible, format!("type « {} » inconnu pour un nombre entier", autre))),
                }
            } else {
                ""
            };
            let signe = if negatif {
                "-"
            } else {
                match s.signe {
                    Some('+') => "+",
                    Some(' ') => " ",
                    None | Some('-') => "",
                    Some(autre) => return Err((Classe::Illisible, format!("signe « {} » inconnu", autre))),
                }
            };
            let entete = format!("{}{}", signe, prefixe);
            // Sans alignement dit, un entier se cale a droite, ou apres son signe quand il se complete de zeros.
            let (remplissage, alignement) = match s.alignement {
                Some(a) => (s.remplissage, a),
                None if s.zero => ('0', '='),
                None => (s.remplissage, '>'),
            };
            if alignement == '=' {
                let mut sortie = entete.clone();
                if let Some(largeur) = s.largeur {
                    let total = entete.chars().count() + corps.chars().count();
                    sortie.push_str(&remplissage.to_string().repeat(largeur.saturating_sub(total)));
                }
                sortie.push_str(&corps);
                return Ok(sortie);
            }
            Ok(remplir_largeur(&format!("{}{}", entete, corps), s.largeur, remplissage, alignement))
        }
    }
}

fn remplir_largeur(t: &str, largeur: Option<usize>, remplissage: char, alignement: char) -> String {
    let Some(largeur) = largeur else { return t.to_string() };
    let n = t.chars().count();
    let manque = largeur.saturating_sub(n);
    let bourre = |k: usize| remplissage.to_string().repeat(k);
    match alignement {
        '>' => format!("{}{}", bourre(manque), t),
        '^' => format!("{}{}{}", bourre(manque / 2), t, bourre(manque - manque / 2)),
        _ => format!("{}{}", t, bourre(manque)),
    }
}
