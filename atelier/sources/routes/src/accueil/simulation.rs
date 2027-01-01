//! LA SIMULATION D'UNE PAIE (`simuler-une-paie`) : une route de l'installation, sans compagnie. Elle fait le calcul de la
//! carte (`engagement::paies_de_la_saisie`), sans rien ecrire, pour une compagnie et un salarie en memoire, sur une seule carte
//! d'un CDDU : ce que la personne recoit, ce que la compagnie paie, et ou va chaque euro, famille par famille de
//! cotisations. La page publique `atelier/site/simulateur/` la montre, avec sa mise en page et ses phrases.
//!
//! Le minimum suffit (la rubrique, la quantite, le montant) ; chaque case de « Plus de précisions » vide que le calcul lit
//! prend une valeur dite : la route rend la valeur prise (`prerempli` de la case) et, a part, la phrase de chaque
//! supposition (`suppose`). Une valeur supposee vient d'un texte quand il y en a un (le taux collectif AT/MP des
//! intermittents du spectacle, de l'arrete du bareme livre), sinon de la paie de la maquette (la 3090, le marionnettiste).
//! Le dossier de la simulation n'existe pas : il se lit vide (`stock::fichiers_dans` : « Un dossier absent n'en a
//! aucun »), et rien ne s'y ecrit.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::Serialize;

use droit::catalogue::{CodeDeRubrique, NatureDeRubrique, Rubrique, Unite};
use droit::contexte::{Contexte, IdSalarie, IdSpectacle, LuDeLaCompagnie};
use droit::emplois::CodeEmploi;
use droit::fiche::{
    CaseDeFiche, CaseSalarie, ChampsEntreprise, CodeInsee, CodePostal, ChampsSalarie, ChampsSpectacle, FicheDatee, FicheEntrepriseDatee, FicheSalarieDatee, FicheSpectacleDatee, Idcc, Nic,
    NomDeCase, NomDeFiche, OptionDfs, ProfessionDfs, ProvenanceAtmp, Salaries, Spectacles, TauxAtmp,
};
use engagement::calcul::Paie;
use engagement::ligne::{DateDeLigne, FormeSaisie, LigneDonnee, QuantiteDeLigne};
use engagement::saisie::{Carte, RangDansLeMois, VueDuMois};
use engagement::viser::Cible;
use socle::conditions::{AlsaceMoselle, Cadre, CinquanteSalariesEtPlus, EmploieDesPermanents, TauxCollectif};
use socle::date::Jour;
use socle::ecriture::ValeurDeCase;
use socle::echec::{Classe, Echec, R};
use socle::forme::Nombre;
use socle::grandeurs::{Brut, Cachets, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, Effectif, Grandeur, ImpotPreleve, Jours, NetApresImpot, NetAvantImpot, Montant, NonNul, ParUnite, Services, StrictementPositif, Taux, Unites};
use socle::mois::{Graphie, Mois};

use crate::catalogue::{Acte, Ecran, Fiche, Forme, Route};
use crate::declaration::{charge, cle, dit as legende};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::fiches::CaseDeLaFiche;
use crate::ouverture::Choix;

/// La route de ce module, et sa fiche.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::SimulerUnePaie,
    geste: "Simuler la paie d'un intermittent du spectacle, sans compagnie.",
    charge: &ChargeSimulerUnePaie::CHARGE,
    exemple: r#"{"rubrique": "cachet", "quantite": 2, "montant": 140, "mois": "2026-12", "en_clair": false}"#,
    rend: "phrase (le net, le brut et le coût, ou ce qui manque), cases, chiffres (net avant impôt, brut, cout, impot et \
        net_apres_impot quand le taux d'impôt est dit), detail (les cotisations par famille, parts salariale et \
        patronale), bulletin (avec en_clair : ligne par ligne, avec le texte qui fonde chaque taux), suppose (chaque \
        supposition), droits (cachets et heures) ; refus : ce qu'il faut corriger",
    acte: Acte::Lit,
    phrase: 120,
    ecran: Ecran::Lecture,
}];

charge! {
    /// La charge de `simuler-une-paie` : la rubrique, la quantite et le montant d'une unite, seuls necessaires ; le reste
    /// (« Plus de précisions ») vide prend la valeur que la route dit (`suppose`).
    ///
    /// La simulation d'une paie d'un intermittent, sans compagnie : route `simuler-une-paie`, ticket #903, la page
    /// `atelier/site/simulateur/`) : sa charge (la rubrique, la quantité, le montant, et « Plus de précisions ») et la
    /// liste longue qu'elle ouvre (les métiers d'une convention) ; la réponse entière ; un montant tel qu'il se compte
    /// et se lit ; les chiffres (le net avant impôt, le brut, le coût, l'impôt et le net après impôt quand le taux est
    /// dit) ; les deux barres (le net, les cotisations salariales et patronales) ; le détail par famille de cotisations
    /// du barème et la ligne « En tout » ; le bulletin en clair, quand la charge le demande ; ce que la paie compte
    /// pour les droits d'un intermittent ; ce que la charge dit, tel que le calcul le prend, et les phrases sous chaque
    /// case ; ce que le calcul rend (la paie, son refus, ou ce qui manque pour le faire ; `ListeOuverte` ;
    /// `PaieSimulee` ; `MontantDit` ; `ChiffresDeLaPaie` ; `BarresDeLaPaie` ; `DetailDeLaPaie` ; `PartDUneFamille` ;
    /// `EnTout` ; `DroitsDeLaPaie` ; `SaisieSimulee` ; `PhrasesSousLesCases` ; `IssueDeLaSimulation` ; `PaieMontree`.
    #[derive(Debug)]
    struct ChargeSimulerUnePaie {
        rubrique: Option<CodeDeRubrique> = legende("Rubrique", "la rubrique de salaire de la ligne (un cachet, une heure, une journée, un service), parmi les choix de la case").rendue(),
        quantite: Option<Nombre> = legende("Quantité", "le nombre de cachets, d'heures, de journées ou de services ; des cachets se comptent entiers"),
        montant: Option<Montant> = legende("Montant", "en euros : le brut d'une unité ; avec « Le montant est » net ou coût, le net ou le coût de toute la paie"),
        vise: Option<Cible> = legende("Le montant est", "brut (le brut d'une unité, de base), net (le net de la paie) ou coût (ce que la compagnie paie)"),
        convention: Option<Idcc> = legende("Convention", "la convention collective de la compagnie, parmi les choix de la case ; vide : celle que la route suppose").rendue(),
        metier: Option<CodeEmploi> = legende("Métier", "le métier de la personne, parmi ceux de la convention ; vide : celui que la route suppose, s'il est de la convention").rendue(),
        cadre: Option<bool> = legende("Cadre", "coché : un emploi de cadre ; absent : ce que le métier dit"),
        mois: Option<Mois> = legende("Mois", "le mois de la paie ; vide : le mois en cours"),
        abattement: Option<ProfessionDfs> = legende("Abattement pour frais", "la profession de l'abattement pour frais professionnels, parmi les choix de la case ; vide : aucun"),
        taux_at: Option<Taux> = legende("Taux accidents du travail", "vide : le taux collectif des intermittents du spectacle"),
        taux_impot: Option<Taux> = legende("Taux d'impôt", "le taux du prélèvement à la source de la personne ; vide : la paie se dit avant l'impôt"),
        effectif: Option<Effectif> = legende("Effectif", "le nombre de salariés de la compagnie, le même depuis plusieurs années ; vide : aucun seuil n'est atteint"),
        code_postal: Option<CodePostal> = legende("Code postal du siège", "vide : hors Alsace-Moselle ; il dit la commune du siège quand le versement mobilité est dû"),
        commune: Option<CodeInsee> = legende("Commune du siège", "parmi les communes du code postal, quand il en a plusieurs").rendue(),
        en_clair: bool = legende("Le bulletin en clair", "coché : la paie se rend aussi en bulletin, ligne par ligne, chaque cotisation avec sa base, ses taux, ses parts et le texte qui fonde son taux ; décoché : le détail par famille seul"),
        ouvrir: Option<ListeOuverte> = legende("Ouvrir", "la liste qu'on ouvre (metiers : la case Métier rend tous ses choix) ; absente : une liste longue ne rend que ce qui y est choisi"),
    }
}

/// UNE LISTE LONGUE DE LA SIMULATION, QU'ON OUVRE (AGENTS, « On ne charge que ce qu'on ouvre ») : la case qui la porte ne
/// rend que ce qui y est choisi, et ses choix quand la charge l'ouvre. Les metiers d'une convention (la 3090 en releve
/// plus de cent soixante).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListeOuverte {
    Metiers,
}

impl socle::liste::ListeFermee for ListeOuverte {
    const TOUTES: &'static [ListeOuverte] = &[ListeOuverte::Metiers];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            ListeOuverte::Metiers => "les métiers",
        })
    }
}

/// LA COMPAGNIE DE LA SIMULATION, sous l'installation : un dossier qui n'existe pas, qui se lit vide et ou rien ne
/// s'ecrit.
const RACINE: &str = "simulation-d-une-paie";

/// Le salarie et le spectacle de la carte, en memoire.
const SALARIE: &str = "SIMULATION";
const NOM_DU_SALARIE: &str = "La personne";
const SPECTACLE: &str = "simulation";
const TITRE_DU_SPECTACLE: &str = "Le spectacle";

/// LE NIC DU SIEGE DE LA COMPAGNIE EN MEMOIRE : le calcul ne s'en sert pas, la fiche le porte.
const NIC: &str = "00010";

/// LA CONVENTION ET LE METIER QUE LA ROUTE SUPPOSE, ceux de la paie de la maquette du simulateur (le Fil de Fer,
/// decembre 2026 : deux cachets d'un marionnettiste, convention 3090). Aucun texte ne les dit : ils ne sont qu'un exemple.
const CONVENTION_SUPPOSEE: Idcc = droit::fiche::IDCC_3090;
const METIER_SUPPOSE: &str = "MAR010";

/// LE CODE RISQUE AT/MP DES INTERMITTENTS DU SPECTACLE (« 92.3AD » de l'arrete de tarification) : son taux collectif est celui que la route suppose quand la case est vide.
const RISQUE_DES_INTERMITTENTS: &str = "923AD";

/// Ce que rend `simuler-une-paie`.
#[derive(Debug, Serialize)]
pub(crate) struct PaieSimulee {
    pub phrase: Phrase,
    pub(crate) cases: Vec<CaseDeLaFiche<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refus: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chiffres: Option<ChiffresDeLaPaie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barres: Option<BarresDeLaPaie>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<DetailDeLaPaie>,
    /// Le bulletin en clair de la paie (`documents::bulletin_en_clair`), quand la charge le demande (`en_clair`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bulletin: Option<socle::ecran::TableauRendu>,
    pub suppose: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub droits: Option<DroitsDeLaPaie>,
}

impl Dite for PaieSimulee {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// UN MONTANT DE LA SIMULATION, tel qu'il se compte et tel qu'il se lit (« 249,16 € »).
#[derive(Debug, Clone, Serialize)]
pub struct MontantDit<N: Grandeur> {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    pub montant: N,
    pub dit: String,
}

impl<N: Grandeur + PartialEq + socle::texte::EnEuros> MontantDit<N> {
    fn de(m: N) -> MontantDit<N> {
        MontantDit { montant: m, dit: socle::texte::euros(m) }
    }

    /// Le montant, s'il n'est pas nul.
    fn non_nul(m: N) -> Option<MontantDit<N>> {
        (m != socle::grandeurs::nulle()).then(|| MontantDit::de(m))
    }
}

/// LES CHIFFRES DE LA PAIE : le net avant impot, le brut, le cout ; l'impot
/// et le net apres impot quand le taux est dit.
#[derive(Debug, Serialize)]
pub struct ChiffresDeLaPaie {
    pub net: MontantDit<NetAvantImpot>,
    pub brut: MontantDit<Brut>,
    pub cout: MontantDit<CoutEmployeur>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impot: Option<MontantDit<ImpotPreleve>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub net_apres_impot: Option<MontantDit<NetApresImpot>>,
}

/// LES DEUX BARRES : le cout, complet, au-dessus ; dessous, ses trois parts, le net, les cotisations
/// salariales et les cotisations patronales (le net et les salariales font le brut).
#[derive(Debug, Serialize)]
pub struct BarresDeLaPaie {
    pub net: MontantDit<NetAvantImpot>,
    pub salariales: MontantDit<CotisationsDuSalarie>,
    pub patronales: MontantDit<CotisationsDeLEmployeur>,
}

/// LE DETAIL DES COTISATIONS, famille par famille du bareme (`LigneCotisation::famille`), par total decroissant ; le
/// salaire net ; et ce que font toutes les cotisations ensemble avec lui (`en_tout`, le cout).
#[derive(Debug, Serialize)]
pub struct DetailDeLaPaie {
    pub familles: Vec<PartDUneFamille>,
    pub net: MontantDit<NetAvantImpot>,
    pub en_tout: EnTout,
}

/// UNE FAMILLE DE COTISATIONS DE LA PAIE : son nom au bareme, sa part salariale et sa part patronale
/// (aucune : nulle), et leur somme.
#[derive(Debug, Serialize)]
pub struct PartDUneFamille {
    pub famille: droit::forme_bareme::FamilleDeCotisation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salariale: Option<MontantDit<CotisationsDuSalarie>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patronale: Option<MontantDit<CotisationsDeLEmployeur>>,
    pub total: MontantDit<Montant>,
}

/// LA LIGNE « EN TOUT » DU DETAIL : les cotisations salariales, les cotisations patronales, et le cout (le net, et les
/// deux).
#[derive(Debug, Serialize)]
pub struct EnTout {
    pub salariale: MontantDit<CotisationsDuSalarie>,
    pub patronale: MontantDit<CotisationsDeLEmployeur>,
    pub total: MontantDit<CoutEmployeur>,
}

/// CE QUE LA PAIE COMPTE POUR LES DROITS D'UN INTERMITTENT (`engagement::cumul::ce_que_compte_la_paie`) : ses cachets,
/// ses heures, et la phrase qui le dit.
#[derive(Debug, Serialize)]
pub struct DroitsDeLaPaie {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    pub cachets: Cachets,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    pub heures: socle::grandeurs::Heures,
    pub phrase: String,
}

/// Sert `simuler-une-paie`.
pub fn route(inst: &Path, nom: Route, charge: &Charge) -> R<Rendu> {
    match nom {
        Route::SimulerUnePaie => {
            type C = ChargeSimulerUnePaie;
            let douces = [
                cle!(C, rubrique),
                cle!(C, quantite),
                cle!(C, montant),
                cle!(C, vise),
                cle!(C, convention),
                cle!(C, metier),
                cle!(C, cadre),
                cle!(C, mois),
                cle!(C, abattement),
                cle!(C, taux_at),
                cle!(C, taux_impot),
            ];
            en_json(simuler(inst, charge.lire_en_ecartant(&douces, &[])?)?)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

// ------------------------------------------------------------------ les cases

/// LE CHAMP `nom` DE LA CHARGE, tel que sa declaration le dit : une case que la route rend pour lui en porte la forme et
/// les mots.
fn champ(nom: &'static str) -> R<crate::catalogue::Champ> {
    match ChargeSimulerUnePaie::CHARGE.champs.iter().find(|c| c.champ.nom == nom) {
        Some(c) => Ok(c.champ),
        None => Err(socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La charge de simuler-une-paie n'a pas de champ {}."), nom))),
    }
}

/// La case du champ `nom`, sa valeur dite, son libelle et sa forme ceux de la charge.
fn case(nom: &'static str, valeur: Option<ValeurDeCase>) -> R<CaseDeLaFiche<&'static str>> {
    let c = champ(nom)?;
    Ok(CaseDeLaFiche::de_la_boite(nom, c.libelle, c.forme, "", valeur))
}

/// CE QU'IL FAUT METTRE DANS LA CASE `cle` dont la valeur ne se lit pas (ou ne se prend pas : `ecrit`, ce qui y est
/// ecrit), selon sa forme.
fn ce_qu_il_faut_y_mettre(cle: &str, ecrit: Option<&str>) -> R<String> {
    let c = ChargeSimulerUnePaie::CHARGE
        .champs
        .iter()
        .find(|c| c.champ.nom == cle)
        .ok_or_else(|| socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La case {} de simuler-une-paie n'a pas de libellé."), cle)))?;
    let negatif = ecrit.is_some_and(|x| x.starts_with('-') || x.starts_with('−'));
    let quoi = match &c.champ.forme {
        Forme::Nombre | Forme::Montant | Forme::Taux if negatif => "un nombre positif.",
        Forme::Nombre => "en chiffres, par exemple 12 ou 7,5.",
        Forme::Taux => "en pourcent, par exemple 7,5.",
        Forme::Montant => "en euros, par exemple 244,20.",
        Forme::Mois => "un mois, par exemple 2026-12.",
        Forme::OuiNon => "cochée ou non.",
        _ => "choisissez dans la liste.",
    };
    Ok(socle::forme::case_refusee(c.champ.libelle.texte(), quoi))
}

/// LES PHRASES SOUS CHAQUE CASE : ce qui ne s'y lit pas, ou ne s'y prend pas.
#[derive(Default)]
struct PhrasesSousLesCases(BTreeMap<String, Vec<String>>);

impl PhrasesSousLesCases {
    fn dire(&mut self, cle: &str, phrase: String) {
        self.0.entry(cle.to_string()).or_default().push(phrase);
    }

    /// La valeur ecrite dans la case `cle` ne se prend pas.
    fn ecarter(&mut self, cle: &str, ecrit: Option<String>) -> R<()> {
        let p = ce_qu_il_faut_y_mettre(cle, ecrit.as_deref())?;
        self.dire(cle, p);
        Ok(())
    }

    fn de(&mut self, cle: &str) -> Vec<String> {
        match self.0.remove(cle) {
            Some(v) => v,
            None => Vec::new(),
        }
    }
}

// ------------------------------------------------------------------ la simulation

/// CE QUE LA CHARGE DIT, TEL QUE LE CALCUL LE PREND : chaque valeur qui ne se prend pas s'ecarte sous sa case.
struct SaisieSimulee {
    rubrique: Option<Rubrique>,
    quantite: Option<QuantiteDeLigne>,
    montant: Option<Montant>,
    vise: Cible,
    convention: Idcc,
    convention_supposee: bool,
    metier: Option<CodeEmploi>,
    metier_suppose: bool,
    mois: Mois,
    mois_suppose: bool,
    /// Le taux AT/MP supposé ; `Err` : le barème livré n'a pas de valeur au mois de la paie, et le calcul le dit.
    taux_at_suppose: Result<Option<(Taux, String)>, droit::contexte::SansValeur>,
    taux_impot: Option<droit::pas::TauxDePas>,
}

/// Le minimum : la rubrique, la quantite et le montant.
const MINIMUM: &str = "Dites la rubrique, la quantité et le montant.";

fn simuler(inst: &Path, s: socle::forme::SaisieDouce<ChargeSimulerUnePaie>) -> R<PaieSimulee> {
    type C = ChargeSimulerUnePaie;
    let c = s.lue;
    let mut sous = PhrasesSousLesCases::default();
    for e in &s.ecartees {
        sous.ecarter(&e.cle, e.ecrit.clone())?;
    }
    let aujourdhui = droit::contexte::aujourdhui()?;
    let racine = inst.join(RACINE);
    let catalogues = mur::catalogues(&racine)?;
    let (mois, mois_suppose) = match c.mois {
        Some(m) => (m, false),
        None => (Mois::du_jour(&aujourdhui), true),
    };
    let jour = mois.premier_jour();

    // La rubrique, parmi celles qu'une carte de CDDU prend et qui se comptent en unites.
    let rubriques = rubriques_simulees(&catalogues, &jour)?;
    let rubrique = match &c.rubrique {
        Some(code) => match rubriques.iter().find(|r| r.code == *code) {
            Some(r) => Some(r.clone()),
            None => {
                sous.ecarter(cle!(C, rubrique), Some(code.to_string()))?;
                None
            }
        },
        None => None,
    };

    // La quantite : plus grande que zero, et dans l'unite de la rubrique.
    let mut quantite = None;
    if let Some(q) = c.quantite {
        match StrictementPositif::<Unites>::lue(q.grandeur()) {
            Err(_) => sous.dire(cle!(C, quantite), socle::forme::case_refusee(champ(cle!(C, quantite))?.libelle.texte(), "un nombre plus grand que zéro.")),
            Ok(_) => match &rubrique {
                Some(r) => match QuantiteDeLigne::imprimee(r.unite, q) {
                    Ok(Some(x)) => quantite = Some(x),
                    Ok(None) => sous.dire(cle!(C, quantite), socle::forme::case_refusee(champ(cle!(C, quantite))?.libelle.texte(), "cette rubrique ne se compte pas.")),
                    Err(_) => sous.dire(cle!(C, quantite), socle::forme::case_refusee(champ(cle!(C, quantite))?.libelle.texte(), "un nombre entier de cachets.")),
                },
                None => {}
            },
        }
    }
    let montant = match c.montant {
        Some(m) if m < Montant::ZERO => {
            sous.ecarter(cle!(C, montant), Some(socle::texte::virgule(m)))?;
            None
        }
        autre => autre,
    };
    let vise = match c.vise {
        Some(v) => v,
        None => Cible::Brut,
    };

    // La convention, parmi celles dont le moteur porte les minima et les clauses ; le metier, parmi ceux qu'elle releve.
    let (convention, convention_supposee) = match &c.convention {
        Some(i) if droit::texte_de_convention::ENVOYEES.contains(i) => (i.clone(), false),
        Some(i) => {
            sous.ecarter(cle!(C, convention), Some(i.to_string()))?;
            (CONVENTION_SUPPOSEE, true)
        }
        None => (CONVENTION_SUPPOSEE, true),
    };
    let metiers = super::relecture_des_contrats::metiers_de_la_convention(&convention)?;
    let suppose_ici = CodeEmploi::lire(METIER_SUPPOSE)?;
    let (metier, metier_suppose) = match &c.metier {
        Some(m) if metiers.contains(m) => (Some(m.clone()), false),
        Some(m) => {
            sous.ecarter(cle!(C, metier), Some(m.to_string()))?;
            (metiers.contains(&suppose_ici).then_some(suppose_ici), true)
        }
        None => (metiers.contains(&suppose_ici).then_some(suppose_ici), true),
    };
    if metier.is_none() {
        sous.dire(cle!(C, metier), "Choisissez le métier.".to_string());
    }
    let taux_impot = match c.taux_impot {
        Some(t) => match droit::pas::TauxDePas::du_taux(t) {
            Some(x) => Some(x),
            None => {
                sous.dire(cle!(C, taux_impot), socle::forme::case_refusee(champ(cle!(C, taux_impot))?.libelle.texte(), "un taux de moins de 100 %, à deux décimales au plus."));
                None
            }
        },
        None => None,
    };
    if let Some(t) = c.taux_at.filter(|t| *t < Taux::ZERO) {
        sous.ecarter(cle!(C, taux_at), Some(socle::texte::virgule(t)))?;
    }

    let lue = SaisieSimulee {
        rubrique,
        quantite,
        montant,
        vise,
        convention,
        convention_supposee,
        metier,
        metier_suppose,
        mois,
        mois_suppose,
        taux_at_suppose: taux_at_suppose(mois)?,
        taux_impot,
    };
    let mut suppose = Vec::new();
    let resultat = calculer(&racine, &catalogues, &c, &lue, aujourdhui, &mut suppose, &mut sous)?;
    let cases = cases(&c, &lue, &rubriques, &mut sous)?;
    Ok(match resultat {
        IssueDeLaSimulation::Faite(f) => {
            let phrase = socle::phrase!("Net {}, brut {}, coût {}.", f.chiffres.net.dit, f.chiffres.brut.dit, f.chiffres.cout.dit);
            PaieSimulee { phrase, cases, refus: None, chiffres: Some(f.chiffres), barres: Some(f.barres), detail: Some(f.detail), bulletin: f.bulletin, suppose, droits: f.droits }
        }
        IssueDeLaSimulation::Refusee(r) => PaieSimulee { phrase: Phrase::fixe("La paie ne se calcule pas : corrigez ce qui est dit."), cases, refus: Some(r), chiffres: None, barres: None, detail: None, bulletin: None, suppose, droits: None },
        IssueDeLaSimulation::Attend(p) => PaieSimulee { phrase: Phrase::fixe(p), cases, refus: None, chiffres: None, barres: None, detail: None, bulletin: None, suppose, droits: None },
    })
}

/// LES RUBRIQUES QUE LA SIMULATION PREND : celles qu'on choisit sur une carte, de salaire, qui se comptent en cachets,
/// en heures, en journees ou en services, qu'un contrat d'usage admet et qu'une paie d'intermittent prend, saisies en
/// unites ; dans l'ordre du catalogue.
fn rubriques_simulees(catalogues: &droit::catalogue::Catalogues, jour: &Jour) -> R<Vec<Rubrique>> {
    let mut out = Vec::new();
    for r in catalogues.au(jour)?.iter() {
        let prise = r.se_choisit()
            && r.nature == NatureDeRubrique::Salaire
            && matches!(r.unite, Unite::Cachet | Unite::Heure | Unite::Jour | Unite::Service)
            && r.hors_d_un_contrat_d_usage().is_none()
            && r.reservee_a() != Some(droit::natures::Paie::Mensuelle);
        if prise && matches!(FormeSaisie::de(r)?, Some(FormeSaisie::Unites | FormeSaisie::UnitesEtHeures)) {
            out.push(r.clone());
        }
    }
    Ok(out)
}

/// Ce que le calcul rend : la paie, ou le refus du calcul (sa phrase), ou ce qui manque pour le faire.
enum IssueDeLaSimulation {
    Faite(Box<PaieMontree>),
    Refusee(String),
    Attend(&'static str),
}

struct PaieMontree {
    chiffres: ChiffresDeLaPaie,
    barres: BarresDeLaPaie,
    detail: DetailDeLaPaie,
    bulletin: Option<socle::ecran::TableauRendu>,
    droits: Option<DroitsDeLaPaie>,
}

/// UN REFUS QUI DIT QUOI CORRIGER (une valeur qui manque, que le bareme n'a pas, qui ne se calcule pas) se montre sous le
/// calcul ; un autre (un defaut du logiciel, le disque) remonte.
fn se_montre(e: &Echec) -> bool {
    matches!(
        e.classe,
        None | Some(
            Classe::Refuse | Classe::TauxAtmpAbsent | Classe::EffectifAbsent | Classe::BaremeSansValeur | Classe::CalculImpossible | Classe::SaisieIncomplete
        )
    )
}

/// LA SIMULATION ELLE-MEME : la compagnie et le salarie en memoire, la carte d'une seule ligne de salaire,
/// et le calcul de la carte (`engagement::paies_de_la_saisie`), ou la visee du net ou du cout (`engagement::viser::viser`).
fn calculer(racine: &Path, catalogues: &Arc<droit::catalogue::Catalogues>, c: &ChargeSimulerUnePaie, l: &SaisieSimulee, aujourdhui: Jour, suppose: &mut Vec<String>, sous: &mut PhrasesSousLesCases) -> R<IssueDeLaSimulation> {
    type C = ChargeSimulerUnePaie;
    let noms = droit::emplois::noms_des_conventions()?;
    if l.convention_supposee {
        suppose.push(match noms.get(&l.convention) {
            Some(n) => format!("Convention : {} (IDCC {}).", n, l.convention),
            None => format!("Convention : IDCC {}.", l.convention),
        });
    }
    if let Some(m) = l.metier.as_ref().filter(|_| l.metier_suppose) {
        suppose.push(format!("Métier : {}.", m.du_catalogue_ou_de_la_nomenclature()?.libelle()));
    }
    if l.mois_suppose {
        suppose.push(format!("Mois : {}.", l.mois.libelle(Graphie::Accentuee)));
    }
    let (Some(rubrique), Some(quantite), Some(montant), Some(metier)) = (&l.rubrique, &l.quantite, l.montant, &l.metier) else {
        let manque: Vec<&str> = [(l.rubrique.is_none(), "la rubrique"), (l.quantite.is_none(), "la quantité"), (l.montant.is_none(), "le montant")]
            .into_iter()
            .filter_map(|(m, q)| m.then_some(q))
            .collect();
        return Ok(IssueDeLaSimulation::Attend(match manque.as_slice() {
            [] => "Choisissez le métier.",
            [_, _, _] => MINIMUM,
            ["la rubrique"] => "Dites la rubrique.",
            ["la quantité"] => "Dites la quantité.",
            ["le montant"] => "Dites le montant.",
            ["la rubrique", "la quantité"] => "Dites la rubrique et la quantité.",
            ["la rubrique", "le montant"] => "Dites la rubrique et le montant.",
            _ => "Dites la quantité et le montant.",
        }));
    };

    let mut jours: Vec<Jour> = Vec::new();
    let journee = droit::grammaire::calculs()?.mesures.duree_maximale_du_travail.journee.heures;
    let suffit = |n: socle::compte::Compte| -> R<bool> {
        Ok(match quantite {
            QuantiteDeLigne::Cachets(x) => Cachets::du_compte(n) >= *x,
            QuantiteDeLigne::Jours(x) => Jours::du_compte(n) >= *x,
            QuantiteDeLigne::Services(x) => Services::du_compte(n) >= *x,
            QuantiteDeLigne::Heures(x) => NonNul::de(Jours::du_compte(n)).is_some_and(|jours| journee.retient(x.par(jours) * Jours::UN)),
            autre => {
                return Err(socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La simulation ne compte pas les jours d'une quantité {:?}."), autre)));
            }
        })
    };
    for k in 1..=l.mois.jours() {
        if suffit(socle::compte::Compte::de(&jours))? {
            break;
        }
        jours.push(l.mois.jour_exige(k)?);
    }
    if !suffit(socle::compte::Compte::de(&jours))? {
        sous.dire(cle!(C, quantite), socle::forme::case_refusee(champ(cle!(C, quantite))?.libelle.texte(), "plus qu'un mois n'en compte."));
        return Ok(IssueDeLaSimulation::Attend("Une quantité qui tient dans le mois."));
    }
    match (jours.first(), jours.last()) {
        (Some(a), Some(b)) if a == b => suppose.push(format!("Jour travaillé : le {}.", a.dit())),
        (Some(a), Some(b)) => suppose.push(format!("Jours travaillés : du {} au {}.", a.dit(), b.dit())),
        _ => {}
    }

    // La ligne de salaire de la carte.
    let dates: Vec<DateDeLigne> = jours.iter().map(|j| DateDeLigne::Nue(*j)).collect();
    let mut salaire = LigneDonnee::neuve(rubrique)?;
    salaire.quantite = Some(Some(quantite.clone()));
    salaire.taux = Some(match l.vise {
        Cible::Brut => rubrique.unite.prix_d_une(montant).map(ParUnite::dans_sa_case),
        Cible::Net | Cible::Cout => None,
    });
    salaire.dates = Some(dates);
    let lignes = vec![salaire];
    let lignes = engagement::ligne::ranger(catalogues, l.mois, lignes, NOM_DU_SALARIE)?;

    // Le taux AT/MP : celui de la case, sinon le taux collectif des intermittents du spectacle, de l'arrete du bareme ;
    // sans lui, le calcul refuse en le nommant (`Classe::TauxAtmpAbsent`).
    let annee = l.mois.annee();
    let code_risque = droit::bareme::CodeRisqueAt::du_moteur(RISQUE_DES_INTERMITTENTS);
    let ligne_at = |t: Taux, provenance: ProvenanceAtmp| TauxAtmp {
        code_risque: Some(code_risque.clone()),
        valeur: Some(t),
        depuis: Some(annee.premier_jour()),
        provenance: Some(provenance),
        notification: None,
    };
    let taux_at_suppose = match &l.taux_at_suppose {
        Ok(t) => t,
        Err(sans) => return Ok(IssueDeLaSimulation::Refusee(Echec::from(sans.clone()).phrase)),
    };
    let taux_atmp = match (c.taux_at.filter(|t| *t >= Taux::ZERO), taux_at_suppose) {
        (Some(t), _) => Some(ligne_at(t, ProvenanceAtmp::Saisie)),
        (None, Some((t, phrase))) => {
            suppose.push(phrase.clone());
            Some(ligne_at(*t, ProvenanceAtmp::Arrete))
        }
        (None, None) => None,
    };

    // La compagnie en memoire : la convention, le taux AT/MP, le code postal de son siege quand il est dit, ses
    // intermittents payes a la fin du mois ; l'abattement pour frais, quand la profession est dite, par accord collectif.
    // Son effectif : celui de la case, le meme les cinq annees civiles qui precedent la paie (ce qu'un seuil demande, CSS
    // L130-1) ; vide, sa premiere embauche au 1er janvier, et aucun seuil n'est franchi. A cinquante, la fiche le dit
    // (`contexte::EffectifsParAnnee::atteint`).
    let effectifs_lus = &droit::grammaire::calculs()?.effectifs;
    let cinquante = c.effectif.is_some_and(|n| effectifs_lus.echeance_de_la_dsn.effectif.franchi(n));
    let mut entreprise = ChampsEntreprise {
        nic: Some(Nic::lire(NIC)?),
        idcc: Some(l.convention.clone()),
        taux_atmp,
        code_postal: c.code_postal.clone(),
        premiere_embauche: if c.effectif.is_some() { None } else { Some(annee.premier_jour()) },
        emploie_des_permanents: cinquante.then_some(EmploieDesPermanents::si(true)),
        date_de_versement_intermittents: Some(droit::fiche::ChoixDuVersement::FinDuMois {}),
        deduction_forfaitaire_option: c.abattement.map(|_| OptionDfs::AccordCollectif),
        ..ChampsEntreprise::default()
    };
    if let Some(cle) = entreprise.avec_permanents().filter(|_| cinquante) {
        entreprise.avec_permanents.ouvrir_mut(&cle).cinquante_salaries_et_plus = Some(CinquanteSalariesEtPlus::si(true));
    }
    let effectifs = c.effectif.map(|valeur| droit::contexte::FichierEffectifs {
        quoi: "L'effectif que la simulation suppose.".to_string(),
        annees: annee
            .les_precedentes(effectifs_lus.franchissement.annees)
            .into_iter()
            .map(|a| {
                let ecrit = droit::contexte::EffectifEcrit { valeur, calcule_le: None, source: None, dit_le: Some(aujourdhui), repris_le: None };
                (a, BTreeMap::from([(droit::contexte::TypeDeParametreNeores::EffectifMoyen, ecrit)]))
            })
            .collect(),
    });
    // A partir de onze salaries, le versement mobilite de la commune du siege (`droit::mobilite`), que son code postal dit
    // (`droit::communes`) : la seule commune du code, ou celle qu'on choisit parmi les siennes. Sans elle, le calcul attend.
    if droit::contexte::EffectifsParAnnee::des_effectifs(effectifs.as_ref(), &entreprise).doit_le_versement_mobilite(annee)?.is_some() {
        let Some(cp) = c.code_postal.as_ref() else {
            sous.dire(cle!(C, code_postal), "À cet effectif, la compagnie doit le versement mobilité, qui dépend de la commune où l'on travaille : ici, celle du siège.".to_string());
            return Ok(IssueDeLaSimulation::Attend("Dites le code postal du siège."));
        };
        let communes = droit::communes::du_code_postal(cp.as_ref())?;
        let commune = match (communes.as_slice(), &c.commune) {
            ([seule], _) => seule.clone(),
            (_, Some(code)) if communes.iter().any(|x| x.code_insee == *code) => communes.into_iter().find(|x| x.code_insee == *code).ok_or_else(|| socle::fichiers::absent("commune"))?,
            ([], _) => {
                sous.dire(cle!(C, code_postal), "Ce code postal n'est pas dans la liste de La Poste : tapez celui de la commune, sans CEDEX.".to_string());
                return Ok(IssueDeLaSimulation::Attend("Dites le code postal de la commune du siège."));
            }
            _ => return Ok(IssueDeLaSimulation::Attend("Choisissez la commune du siège.")),
        };
        entreprise.commune_affichage = Some(commune.acheminement.clone());
        suppose.push(format!("Le siège à {}.", commune.libelle()));
    }
    let salarie = IdSalarie::lire(SALARIE)?;
    let spectacle = IdSpectacle::lire(SPECTACLE)?;
    let mut salaries = Salaries::default();
    salaries.fiches.insert(
        salarie.clone(),
        FicheSalarieDatee::neuve(&ChampsSalarie { nom_affichage: Some(NOM_DU_SALARIE.to_string()), deduction_forfaitaire: c.abattement, ..ChampsSalarie::default() }),
    );
    let mut spectacles = Spectacles::default();
    spectacles.fiches.insert(spectacle.clone(), FicheSpectacleDatee::neuve(&ChampsSpectacle { titre: Some(TITRE_DU_SPECTACLE.to_string()), ..ChampsSpectacle::default() }));
    let lu = Arc::new(LuDeLaCompagnie {
        racine: racine.to_path_buf(),
        entreprise: Arc::new(FicheEntrepriseDatee::neuve(&entreprise)),
        salaries: Arc::new(salaries),
        spectacles: Arc::new(spectacles),
        effectifs: Ok(effectifs),
        surcouches: BTreeMap::new(),
        catalogues: Ok(catalogues.clone()),
        metiers_crees: Ok(Arc::new(droit::emplois::MetiersCrees::aucun())),
    });
    match c.effectif {
        Some(n) => suppose.push(format!("Une compagnie de {} salariés depuis plusieurs années.", socle::texte::virgule(n.a_deux_decimales()))),
        None => suppose.push("Un petit effectif : pas de versement mobilité.".to_string()),
    }
    if c.code_postal.is_none() {
        suppose.push("Hors Alsace-Moselle.".to_string());
    }
    if c.abattement.is_none() {
        suppose.push("Sans abattement pour frais professionnels.".to_string());
    }
    if l.taux_impot.is_none() {
        suppose.push("Avant l'impôt à la source : son taux n'est pas dit.".to_string());
    }

    // La carte, seule dans son mois.
    let carte = Carte {
        salarie: Some(salarie),
        spectacle: Some(spectacle),
        nature: Some(droit::natures::NatureDeContrat::CdduSpectacle),
        metier: Some(metier.clone()),
        cadre: c.cadre.map(Cadre::si),
        lignes: Some(lignes),
        ..Carte::default()
    };
    let vue = VueDuMois { mois: l.mois, taux_cachet: None, engagements: vec![carte] };
    let ctx = Contexte::de(lu.clone(), aujourdhui, aujourdhui);
    let compagnie = engagement::variables::variables_de_la_compagnie(&lu);
    let calcule = match l.vise {
        Cible::Brut => engagement::paies_de_la_saisie(&ctx, &compagnie, &vue, &[]).map(|s| s.paies),
        Cible::Net | Cible::Cout => match RangDansLeMois::du_premier(&vue.engagements, |_| true) {
            Some(i) => match engagement::viser::viser(&ctx, &compagnie, &vue, i, None, l.vise, montant.au_centime()) {
                Ok(v) => Ok(vec![v.paie]),
                Err(engagement::viser::RefusVisee::Refus(e) | engagement::viser::RefusVisee::Calcul(e)) => Err(e),
            },
            None => Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("La simulation n'a pas de carte.").to_string())),
        },
    };
    let paies = match calcule {
        Ok(p) => p,
        Err(e) if se_montre(&e) => return Ok(IssueDeLaSimulation::Refusee(e.phrase)),
        Err(e) => return Err(e),
    };
    let Some(p) = paies.into_iter().next() else {
        return Err(socle::echec::erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Le calcul de la simulation ne rend aucune paie.").to_string()));
    };
    Ok(IssueDeLaSimulation::Faite(Box::new(ce_que_dit_la_paie(&ctx, &p, l.taux_impot, c.en_clair)?)))
}

/// LE TAUX AT/MP QUE LA SIMULATION SUPPOSE au mois `mois` : le taux collectif du risque des intermittents du spectacle
/// (`RISQUE_DES_INTERMITTENTS`) dans l'arrete que le bareme livre releve (`droit::bareme::taux_de_l_arrete`), et la
/// phrase qui le dit ; `None` : le bareme de ce jour ne le porte pas ; `Err` : le bareme livre n'a pas de valeur ce jour.
fn taux_at_suppose(mois: Mois) -> R<Result<Option<(Taux, String)>, droit::contexte::SansValeur>> {
    let pile = match droit::contexte::socle_livre_au(&mois.premier_jour())? {
        Ok(p) => p,
        Err(sans) => return Ok(Err(sans)),
    };
    let code_risque = droit::bareme::CodeRisqueAt::du_moteur(RISQUE_DES_INTERMITTENTS);
    let arrete = droit::bareme::arrete_de_tarification(&pile)?;
    let risque = arrete.risques.iter().find(|r| r.code == code_risque);
    Ok(Ok(risque.and_then(|r| {
        droit::bareme::taux_de_l_arrete(r, TauxCollectif::si(false), AlsaceMoselle::si(false)).map(|t| {
            let phrase = format!("Accidents du travail : {}, le taux collectif « {} » ({}).", socle::texte::pourcent(t), r.libelle, arrete.nom);
            (t, phrase)
        })
    })))
}

/// CE QUE LA PAGE MONTRE D'UNE PAIE CALCULEE : ses chiffres, ses barres, le detail de ses cotisations et ce qu'elle
/// compte pour les droits d'un intermittent ; `en_clair` : son bulletin en clair aussi.
fn ce_que_dit_la_paie(ctx: &Contexte, p: &Paie, taux_impot: Option<droit::pas::TauxDePas>, en_clair: bool) -> R<PaieMontree> {
    let impot_du_bulletin = match taux_impot {
        Some(t) => Some(documents::bulletin::ImpotDuBulletin::au_taux(t, engagement::etats::pas_au_taux_imprime(p, t)?)?),
        None => None,
    };
    let (impot, net_apres_impot) = match &impot_du_bulletin {
        Some(i) => (Some(MontantDit::de(i.montant)), Some(MontantDit::de(p.net_a_payer_verse().apres(i.montant)))),
        None => (None, None),
    };
    let chiffres = ChiffresDeLaPaie {
        net: MontantDit::de(p.net_a_payer_verse()),
        brut: MontantDit::de(p.brut_verse()),
        cout: MontantDit::de(p.cout_employeur_verse()),
        impot,
        net_apres_impot,
    };
    let barres = BarresDeLaPaie { net: MontantDit::de(p.net_a_payer_verse()), salariales: MontantDit::de(p.cotisations_salariales_versees()), patronales: MontantDit::de(p.cotisations_patronales_versees()) };

    // Les familles du bareme : les lignes d'une meme famille n'en font qu'une.
    let mut parts: Vec<(droit::forme_bareme::FamilleDeCotisation, Montant, Montant)> = Vec::new();
    for x in &p.lignes {
        match parts.iter_mut().find(|(f, _, _)| *f == x.famille) {
            Some((_, s, q)) => {
                *s += x.montant_sal;
                *q += x.montant_pat;
            }
            None => parts.push((x.famille.clone(), x.montant_sal, x.montant_pat)),
        }
    }
    parts.retain(|(_, s, q)| !(s.est_nul() && q.est_nul()));
    parts.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)));
    let familles = parts
        .into_iter()
        .map(|(famille, s, q)| PartDUneFamille { famille, salariale: MontantDit::non_nul(CotisationsDuSalarie::dit(s)), patronale: MontantDit::non_nul(CotisationsDeLEmployeur::dit(q)), total: MontantDit::de(s + q) })
        .collect();
    let detail = DetailDeLaPaie {
        familles,
        net: MontantDit::de(p.net_a_payer_verse()),
        en_tout: EnTout { salariale: MontantDit::de(p.cotisations_salariales_versees()), patronale: MontantDit::de(p.cotisations_patronales_versees()), total: MontantDit::de(p.cout_employeur_verse()) },
    };

    let droits = engagement::cumul::ce_que_compte_la_paie(ctx, p)?.map(|d| {
        let phrase = match (d.cachets.est_nul(), d.heures.est_nul()) {
            (false, _) if d.cachets == Cachets::UN => "Ce cachet compte pour les droits au chômage des intermittents.".to_string(),
            (false, _) => format!("Ces {} cachets comptent pour les droits au chômage des intermittents.", socle::texte::virgule(d.cachets)),
            (true, false) => format!("Ces {} heures comptent pour les droits au chômage des intermittents.", socle::texte::virgule(d.heures)),
            (true, true) => "Cette paie ne compte ni cachet ni heure pour les droits au chômage des intermittents.".to_string(),
        };
        DroitsDeLaPaie { cachets: d.cachets, heures: d.heures, phrase }
    });
    let bulletin = if en_clair { Some(crate::documents::bulletin_en_clair(ctx, p, impot_du_bulletin, None, None)?) } else { None };
    Ok(PaieMontree { chiffres, barres, detail, bulletin, droits })
}

// ------------------------------------------------------------------ l'ecran

/// LES CASES, dans l'ordre ou elles se montrent : la rubrique, la quantite et le montant ; puis, sous « Plus de
/// précisions », ce que le montant est, la convention, le metier, cadre, le mois, l'abattement pour frais, le
/// taux AT/MP et le taux d'impot. Chacune porte ce que la charge y dit, la valeur prise quand elle est vide, ses choix
/// et ce qui ne s'y prend pas.
fn cases(c: &ChargeSimulerUnePaie, l: &SaisieSimulee, rubriques: &[Rubrique], sous: &mut PhrasesSousLesCases) -> R<Vec<CaseDeLaFiche<&'static str>>> {
    type C = ChargeSimulerUnePaie;
    let mut out = Vec::new();

    let k = cle!(C, rubrique);
    let choix = rubriques.iter().map(|r| Choix::de(&r.code, &r.libelle)).collect();
    out.push(case(k, c.rubrique.as_ref().and_then(ValeurDeCase::de))?.offrant(choix).disant(sous.de(k)));

    let k = cle!(C, quantite);
    out.push(case(k, c.quantite.as_ref().and_then(ValeurDeCase::de))?.disant(sous.de(k)));

    // Le montant se nomme par ce qu'il est : le brut d'une unite de la rubrique, le net ou le cout de la paie.
    let k = cle!(C, montant);
    let libelle = match (l.vise, l.rubrique.as_ref().map(|r| r.unite)) {
        (Cible::Net, _) => "Net de la paie",
        (Cible::Cout, _) => "Coût de la paie",
        (Cible::Brut, Some(Unite::Cachet)) => "Montant d'un cachet",
        (Cible::Brut, Some(Unite::Heure)) => "Montant d'une heure",
        (Cible::Brut, Some(Unite::Jour)) => "Montant d'une journée",
        (Cible::Brut, Some(Unite::Service)) => "Montant d'un service",
        (Cible::Brut, _) => "Montant d'une unité",
    };
    let valeur = c.montant.map(|m| ValeurDeCase::texte(socle::texte::virgule(m)));
    out.push(CaseDeLaFiche::de_la_boite(k, crate::catalogue::Affiche::new(libelle), Forme::Montant, "", valeur).disant(sous.de(k)));

    let k = cle!(C, vise);
    let choix = vec![Choix::de("brut", "le brut d'une unité"), Choix::de("net", "le net de la paie"), Choix::de("cout", "le coût de la paie")];
    out.push(case(k, c.vise.as_ref().and_then(ValeurDeCase::de))?.offrant(choix).proposant(ValeurDeCase::de(&l.vise)).avancee().disant(sous.de(k)));

    let k = cle!(C, convention);
    let noms = droit::emplois::noms_des_conventions()?;
    let choix = droit::texte_de_convention::ENVOYEES
        .iter()
        .map(|i| match noms.get(i) {
            Some(n) => Choix::de(i, format!("{} (IDCC {})", n, i)),
            None => Choix::de(i, format!("IDCC {}", i)),
        })
        .collect();
    out.push(case(k, c.convention.as_ref().and_then(ValeurDeCase::de))?.offrant(choix).proposant(ValeurDeCase::de(&l.convention)).avancee().disant(sous.de(k)));

    let k = cle!(C, metier);
    // Fermee, la liste ne rend que le metier pris ; ouverte, tous ceux de la convention.
    let mut choix = Vec::new();
    let montres = match c.ouvrir {
        Some(ListeOuverte::Metiers) => super::relecture_des_contrats::metiers_de_la_convention(&l.convention)?,
        None => l.metier.iter().cloned().collect(),
    };
    for code in montres {
        choix.push(Choix::de(&code, code.du_catalogue_ou_de_la_nomenclature()?.libelle()));
    }
    let propose = l.metier.as_ref().and_then(ValeurDeCase::de);
    out.push(case(k, c.metier.as_ref().and_then(ValeurDeCase::de))?.offrant(choix).proposant(propose).avancee().disant(sous.de(k)));

    // Cadre : ce que le metier dit, quand la case n'est pas dite.
    let k = cle!(C, cadre);
    let par_defaut = match &l.metier {
        Some(m) => m.du_catalogue_ou_de_la_nomenclature()?.cadre_par_defaut(Some(&l.convention), None)?,
        None => None,
    };
    out.push(case(k, c.cadre.as_ref().and_then(ValeurDeCase::de))?.proposant(par_defaut.as_ref().and_then(ValeurDeCase::de)).avancee().disant(sous.de(k)));

    let k = cle!(C, mois);
    out.push(case(k, c.mois.as_ref().and_then(ValeurDeCase::de))?.proposant(ValeurDeCase::de(&l.mois)).avancee().disant(sous.de(k)));

    let k = cle!(C, abattement);
    let choix = crate::fiches::choix_de_la_case(NomDeFiche::Salarie, CaseDeFiche::Case(NomDeCase::from(CaseSalarie::DeductionForfaitaire)))?;
    out.push(case(k, c.abattement.as_ref().and_then(ValeurDeCase::de))?.offrant(choix).avancee().disant(sous.de(k)));

    let k = cle!(C, taux_at);
    let propose = match &l.taux_at_suppose {
        Ok(Some((t, _))) => Some(ValeurDeCase::texte(socle::texte::virgule(*t))),
        Ok(None) | Err(_) => None,
    };
    out.push(case(k, c.taux_at.map(|t| ValeurDeCase::texte(socle::texte::virgule(t))))?.proposant(propose).avancee().disant(sous.de(k)));

    let k = cle!(C, taux_impot);
    out.push(case(k, c.taux_impot.map(|t| ValeurDeCase::texte(socle::texte::virgule(t))))?.avancee().disant(sous.de(k)));

    let k = cle!(C, effectif);
    out.push(case(k, c.effectif.map(|n| ValeurDeCase::texte(socle::texte::virgule(n.a_deux_decimales()))))?.avancee().disant(sous.de(k)));

    let k = cle!(C, code_postal);
    out.push(case(k, c.code_postal.as_ref().and_then(ValeurDeCase::de))?.avancee().disant(sous.de(k)));

    // La commune n'a de sens qu'a partir de onze salaries, quand le code postal en a plusieurs : ailleurs, la case n'existe
    // pas.
    let seuil = droit::regles::regles()?.effectifs.versement_mobilite.effectif;
    let plusieurs = match c.code_postal.as_ref() {
        Some(cp) if c.effectif.is_some_and(|n| seuil.franchi(n)) => droit::communes::du_code_postal(cp.as_ref())?,
        _ => Vec::new(),
    };
    if plusieurs.len() > 1 {
        let k = cle!(C, commune);
        let choix = plusieurs.iter().map(|x| Choix::de(x.code_insee.as_ref(), x.libelle())).collect();
        out.push(case(k, c.commune.as_ref().and_then(ValeurDeCase::de))?.offrant(choix).avancee().disant(sous.de(k)));
    }
    Ok(out)
}
