//! LA RELECTURE DES CONTRATS (ticket #844, la page « Mon contrat » de puppetpaie.fr) : une personne depose un ou
//! plusieurs contrats dans `mes-contrats/`, a la racine de l'installation, et la route dit de chacun ce qui s'en lit
//! (`import::contrat_lu`, le seul lecteur de contrats : l'employeur, l'emploi, la convention, les dates, chaque sorte de
//! travail et son prix ; d'une photo, d'un scan ou d'un PDF sans texte, par les mots qu'on y a reconnus hors du moteur,
//! `lu_sur_image`, comme les pieces en image de la page des droits), puis, ligne par ligne, le minimum de sa convention, s'il est atteint, et l'article qui le fixe
//! (`engagement::minima::minimum_d_une_piece`, le chemin des bulletins de la page des droits : sans compagnie, la grille
//! qui lie au jour de la fin du contrat), le SMIC par-dessus le minimum d'une ligne horaire
//! (`engagement::minima::smic_par_dessus`, comme l'aide d'une ligne). Une ligne qui ne se compare pas dit pourquoi, et
//! part chez l'editeur comme une paie d'un bulletin depose (`droits_des_pieces::noter_les_minimums_non_compares`), sauf
//! ce que `engagement::minima::ManqueAuMinimum::va_a_l_editeur` ecarte.
//!
//! Ce qui ne se lit pas se demande sur le contrat a qui il manque, et ne ferme rien d'autre : la convention, le metier,
//! le debut et la fin (une case faite de parties, `ContratDit`), et le prix d'une sorte de travail que le contrat
//! n'imprime pas (`PrixDit`). Un contrat qui n'imprime qu'une sorte de travail, primes et autres lignes comprises, et
//! pas son prix, se partage : son brut total divise par sa quantite (Leandre, 05/12/2026 : « 600 € pour 4 cachets,
//! soit 150 € le cachet »). Seules les conventions dont le logiciel envoie le texte entier se relisent
//! (`droit::texte_de_convention::ENVOYEES`) : un contrat d'une autre le dit, et rien ne s'y compte.
//!
//! Les representations que comptent les paliers des grilles sont celles du mois (`droit::minima::CompteDuMois`) : un
//! contrat d'un seul mois compte les siennes et celles des autres contrats deposes du meme employeur dans ce mois ; un
//! contrat sur plusieurs mois ne dit pas lesquelles tombent dans chacun, et un contrat dont l'employeur ne se lit pas ne
//! dit pas, quand d'autres contrats deposes tombent dans son mois, lesquels sont du meme employeur : un minimum qui en
//! depend ne se compare pas (`RepresentationsNonComptees`). Seul dans son mois, il compte les siennes.
//!
//! Ce que la personne dit d'un fichier qui n'est pas dans `mes-contrats/` ne se perd pas : la reponse le lui dit.
//!
//! Sous « Avancé », chaque metier des contrats relus, et ce que sa convention lui fixe : la meme aide que la route
//! `convention-du-metier` (`convention_du_metier::aide_d_un_contrat`), sans compagnie, l'argent d'abord ; une aide par
//! ce dont elle depend (la convention, le metier, le jour, le compte du mois et les rubriques du contrat).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Unite};
use droit::emplois::{CodeEmploi, Metier};
use droit::fiche::Idcc;
use droit::minima::CompteDuMois;
use droit::source::TexteALire;
use engagement::ligne::{PaiementDeLigne, QuantiteDeLigne};
use engagement::minima::{LigneImprimee, LuPour, ManqueAuMinimum};
use import::bulletin_lu::MotSurImage;
use import::contrat_lu::{ContratImprime, LecteurDeContrats, TravailImprime};
use socle::date::{Jour, Periode};
use socle::echec::{Classe, R};
use socle::fichiers::NomDeFichier;
use socle::grandeurs::{Cachets, Montant, MontantUnitaire, ParUnite, Unites};
use socle::mois::Mois;
use socle::texte::{euros, euros_du_taux};

use crate::importation::lecture::est_une_image;
use super::droits_des_pieces::{noter_les_minimums_non_compares, MinimumDit, MinimumNonCompare, PieceLueSurImage, PiecesComparees};
use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Forme, Partie, Route};
use crate::convention_du_metier::{aide_d_un_contrat, ConventionDuMetier};
use crate::declaration::{charge, dit as legende};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::fiches::{CaseDeLaFiche, PartieDeLaFiche};
use crate::ouverture::Choix;

/// Le dossier des contrats a relire, a la racine de l'installation.
pub const MES_CONTRATS: NomDeFichier = NomDeFichier::du_moteur("mes-contrats");

/// Les lignes de travail des contrats deposes, quand elles ne se comparent pas au minimum.
const CONTRATS_DEPOSES: PiecesComparees = PiecesComparees { ou: "contrats/minimum", quoi: "Contrats : une ligne de travail d'un contrat déposé" };

/// La route de ce module, et sa fiche.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::RelectureDesContrats,
    geste: "Relire des contrats déposés : ce qui s'en lit, et le minimum de leur convention.",
    charge: &ChargeRelectureDesContrats::CHARGE,
    exemple: r#"{}"#,
    rend: "reponse : combien de contrats sont sous le minimum, ce qui manque en euros, combien attendent une réponse ; \
        depot : le dossier où poser les contrats ; contrats, un par fichier : marque (sous, au_minimum, a_faire, \
        sans_minimum, hors_convention, non_lu), dit (dates, employeur, métier et convention lus), lignes (chaque \
        travail, son prix, le minimum et lire, son article), deplacement (les frais que sa convention lui doit en \
        déplacement, chacun avec son montant et son article, quand, et comment ils se paient), demande et cases (ce qu'il faut dire pour le relire), \
        sur_image (ses mots reconnus partent dans lu_sur_image) ; avance : ce que la convention fixe au métier de \
        chacun",
    acte: Acte::Lit,
    phrase: 120,
    ecran: Ecran::Lecture,
}];

charge! {
    /// La charge de `relecture-des-contrats` : ce que la personne dit d'un contrat dont une chose ne se lit pas (aucune :
    /// les contrats tels qu'ils se lisent), et le prix des sortes de travail qu'un contrat n'imprime pas.
    #[derive(Debug)]
    struct ChargeRelectureDesContrats {
        dits: Option<Vec<ContratDit>> = legende("Ce que dit le contrat", "ce que la personne dit d'un contrat (son fichier) qui ne se lit pas : sa convention, son métier, son \
            début et sa fin ; une valeur dite remplace la valeur lue"),
        prix: Option<Vec<PrixDit>> = legende("Prix d'une unité", "le prix d'une unité d'une sorte de travail (sa rubrique, parmi les choix de la case) qu'un contrat n'imprime pas, en euros ; absent : le prix se demande"),
        lu_sur_image: Option<Vec<PieceLueSurImage>> = legende("Contrats lus sur une image", "les mots reconnus sur les contrats dits sur_image : le fichier, et par page la taille de l'image en \
            pixels et chaque mot avec sa boîte [x0, y0, x1, y1] ; absents, ces contrats ne se lisent pas"),
    }
}

/// CE QUE LA PERSONNE DIT D'UN CONTRAT qui ne se lit pas entier : le contrat, par le nom de son fichier, et chaque chose
/// qui ne s'y lit pas. Une valeur dite remplace celle qui se lit ; vide, la valeur lue reste.
///
/// La relecture des contrats déposés dans `mes-contrats/` : route `relecture-des-contrats`, ticket #844) : ce que la
/// personne dit d'un contrat qui ne se lit pas entier (sa convention, son métier, ses dates) et le prix d'une sorte de
/// travail qu'il n'imprime pas (la charge) ; leur valeur à l'ouverture d'une question ; un contrat à relire (ce qui
/// s'en lit et ce qui en est dit) et un métier relu sous « Avancé » (une aide par ce dont elle dépend) ; ce qui empêche
/// de compter les représentations du mois d'un contrat (plusieurs mois, ou un employeur qui ne se lit pas quand
/// d'autres contrats tombent dans son mois) ; la réponse entière, son en-tête (et les fichiers dont la charge parle
/// sans qu'ils soient déposés), le dépôt, la liste des contrats, un contrat relu et sa marque (sous, au minimum, à
/// faire, sans minimum, hors convention, non lu), ce qu'il demande (ce qui lui manque, ou pourquoi il ne se relit pas),
/// ce qui lui manque pour se comparer et qui rend sa phrase (ce qui ne s'y lit pas, un métier hors de sa convention ou
/// de sa grille, des dates à l'envers, un prix, le travail) et une chose qui ne s'y lit pas (la convention, le métier,
/// le début, la fin), une ligne de travail par sa marque (sous ou au minimum : un `MinimumDit` ; sans minimum : sa
/// phrase, qui dit pourquoi), l'« Avancé », un métier et ce que sa convention lui fixe (l'aide de la route
/// `convention-du-metier`, `ConventionDuMetier` ; `PrixDit` ; `ContratNomme` ; `PrixNomme` ; `ContratALire` ;
/// `MetierARelire` ; `RepresentationsNonComptees` ; `RelectureDite` ; `ReponseDesContrats` ; `DepotDesContrats` ;
/// `ContratsDits` ; `ContratRelu` ; `MarqueDuContrat` ; `DemandeDuContrat` ; `ManqueAuContrat` ; `ChoseALire` ;
/// `LigneRelue` ; `AvanceDesContrats` ; `MetierRelu`.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ContratDit {
    contrat: String,
    convention: Option<Idcc>,
    metier: Option<CodeEmploi>,
    du: Option<Jour>,
    au: Option<Jour>,
}

/// Les cases d'un contrat dit, chacune la forme de son type ; la convention et le metier se choisissent dans ce que la
/// route rend.
const PARTIES_DU_CONTRAT: &[Partie] = &[
    Partie { cle: "contrat", libelle: Affiche::new("Contrat"), forme: Forme::Texte, toujours: true },
    Partie { cle: "convention", libelle: Affiche::new("Convention"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "metier", libelle: Affiche::new("Métier"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "du", libelle: Affiche::new("Du"), forme: Forme::Date, toujours: true },
    Partie { cle: "au", libelle: Affiche::new("Au"), forme: Forme::Date, toujours: true },
];

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for ContratDit {
    const FORME: Forme = Forme::Parties(PARTIES_DU_CONTRAT);
}

/// LE PRIX D'UNE SORTE DE TRAVAIL que le contrat n'imprime pas, dit par la personne : le contrat, la rubrique du
/// travail, et ce que paie une unite.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PrixDit {
    contrat: String,
    travail: CodeDeRubrique,
    prix: Option<MontantUnitaire>,
}

/// Les cases d'un prix dit.
const PARTIES_DU_PRIX: &[Partie] = &[
    Partie { cle: "contrat", libelle: Affiche::new("Contrat"), forme: Forme::Texte, toujours: true },
    Partie { cle: "travail", libelle: Affiche::new("Travail"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "prix", libelle: Affiche::new("Prix"), forme: Forme::Montant, toujours: true },
];

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for PrixDit {
    const FORME: Forme = Forme::Parties(PARTIES_DU_PRIX);
}

pub fn route(inst: &Path, nom: Route, charge: &Charge) -> R<Rendu> {
    match nom {
        Route::RelectureDesContrats => en_json(relecture(inst, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

// ------------------------------------------------------------------------------------------------ la reponse

/// CE QUE LA ROUTE REND : la reponse, le depot, les contrats, et sous « Avancé » ce que leurs conventions fixent a
/// leurs metiers.
#[derive(Debug, Serialize)]
struct RelectureDite {
    phrase: Phrase,
    reponse: ReponseDesContrats,
    depot: DepotDesContrats,
    contrats: ContratsDits,
    #[serde(skip_serializing_if = "Option::is_none")]
    avance: Option<AvanceDesContrats>,
}

impl Dite for RelectureDite {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// LA REPONSE, en tete : combien de contrats sont sous le minimum, ce qui manque sur chacun, combien attendent.
#[derive(Debug, Serialize)]
struct ReponseDesContrats {
    titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    manque: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attend: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sans_contrat: Option<String>,
}

/// LE DEPOT DES CONTRATS : le dossier ou ils se posent (`mes-contrats/`), son libelle et ce qu'on y fait.
#[derive(Debug, Serialize)]
struct DepotDesContrats {
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: PathBuf,
    libelle: &'static str,
    aide: &'static str,
}

/// LES CONTRATS DEPOSES, une ligne par fichier pose, et le bouton qui en retire un.
#[derive(Debug, Serialize)]
struct ContratsDits {
    titre: &'static str,
    contrats: Vec<ContratRelu>,
    retirer: &'static str,
}

/// CE QUE DIT UN CONTRAT RELU : son fichier, sa marque, ce qui s'en lit, chaque ligne de travail, et ce qu'il demande.
#[derive(Debug, Serialize)]
struct ContratRelu {
    fichier: String,
    marque: MarqueDuContrat,
    #[serde(skip_serializing_if = "String::is_empty")]
    dit: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lignes: Vec<LigneRelue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    deplacement: Option<DeplacementDit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    demande: Option<DemandeDuContrat>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cases: Vec<CaseDeLaFiche<&'static str>>,
    /// Un contrat en image (une photo, un scan) dont les mots reconnus ne sont pas dans la charge : son nombre de pages.
    #[serde(skip_serializing_if = "Option::is_none")]
    sur_image: Option<usize>,
}

const DEPLACEMENT: &str = "Si vous êtes en déplacement";

/// CE QUE LA CONVENTION DU CONTRAT DOIT EN DEPLACEMENT (`droit::minima::EnDeplacement`), dit sous lui : chaque frais,
/// puis quand il est du et comment il se paie. Rien n'y est reclame : le contrat ne dit pas ce que l'employeur paie
/// lui-meme.
#[derive(Debug, Serialize)]
struct DeplacementDit {
    titre: &'static str,
    frais: Vec<FraisDit>,
    aide: Vec<String>,
}

/// UN FRAIS DE DEPLACEMENT DIT : ce que c'est, ce qui en est paye (un montant, ou « aux frais de l'employeur »), et le
/// lien vers l'article.
#[derive(Debug, Serialize)]
struct FraisDit {
    quoi: String,
    paye: String,
    lire: TexteALire,
}

/// CE QU'UN CONTRAT DEMANDE, ecrit par sa phrase : ce qui lui manque pour se comparer, ou pourquoi il ne se relit pas.
#[derive(Debug)]
enum DemandeDuContrat {
    Manque(ManqueAuContrat),
    /// Le fichier ne se lit pas, ou sa convention ne se relit pas : la phrase qui le dit.
    NeSeRelitPas(String),
}

impl Serialize for DemandeDuContrat {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            DemandeDuContrat::Manque(m) => s.serialize_str(&m.phrase()),
            DemandeDuContrat::NeSeRelitPas(p) => s.serialize_str(p),
        }
    }
}

/// CE QUI MANQUE A UN CONTRAT POUR SE COMPARER, que la personne dit : ce qui ne s'y lit pas, un metier dit hors de sa
/// convention ou que sa grille ne releve pas, des dates a l'envers, le prix d'une sorte de travail, ou le travail
/// lui-meme.
#[derive(Debug, Clone, PartialEq)]
enum ManqueAuContrat {
    /// Ce qui ne s'y lit pas, dans l'ordre de la case : la convention, le metier, le debut, la fin.
    NeSeLitPas(Vec<ChoseALire>),
    /// Le metier dit n'est pas parmi ceux de la convention du contrat.
    MetierHorsDeLaConvention,
    /// La grille de la convention ne releve pas le metier (`ManqueAuMinimum::EmploiHorsDeLaGrille`).
    MetierHorsDeLaGrille,
    /// La fin, lue ou dite, est avant le debut.
    DatesALEnvers { debut: Jour, fin: Jour },
    /// Une sorte de travail n'a pas de prix, ni imprime ni dit.
    Prix,
    /// Aucun travail ne se lit.
    Travail,
}

/// Une chose d'un contrat qui ne se lit pas, et que la personne dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChoseALire {
    Convention,
    Metier,
    Debut,
    Fin,
}

impl ChoseALire {
    fn dite(self) -> &'static str {
        match self {
            ChoseALire::Convention => "la convention",
            ChoseALire::Metier => "le métier",
            ChoseALire::Debut => "le début",
            ChoseALire::Fin => "la fin",
        }
    }
}

impl ManqueAuContrat {
    /// Ce que la personne a a faire.
    fn phrase(&self) -> String {
        match self {
            ManqueAuContrat::NeSeLitPas(choses) => match choses.as_slice() {
                [ChoseALire::Convention] => "La convention ne se lit pas : choisissez-la.".to_string(),
                [ChoseALire::Metier] => "Le métier ne se lit pas : choisissez-le.".to_string(),
                [ChoseALire::Debut] => "Le début ne se lit pas : dites-le.".to_string(),
                [ChoseALire::Fin] => "La fin ne se lit pas : dites-la.".to_string(),
                _ => format!("{} ne se lisent pas : dites-les.", majuscule(&et(&choses.iter().map(|c| c.dite()).collect::<Vec<_>>()))),
            },
            ManqueAuContrat::MetierHorsDeLaConvention => "Ce métier n'est pas dans la convention du contrat : choisissez-le.".to_string(),
            ManqueAuContrat::MetierHorsDeLaGrille => "La convention ne relève pas ce métier : choisissez-le parmi les siens.".to_string(),
            ManqueAuContrat::DatesALEnvers { debut, fin } => format!("La fin du contrat ({}) est avant son début ({}) : dites-les de nouveau.", fin.jj_mm_aaaa(), debut.jj_mm_aaaa()),
            ManqueAuContrat::Prix => "Le contrat n'imprime pas le prix de chaque sorte de travail : dites-le.".to_string(),
            ManqueAuContrat::Travail => "Le travail payé (des cachets, des heures, des services…) ne se lit pas dans ce contrat : déposez celui qui le dit.".to_string(),
        }
    }

    /// Ce qu'un contrat qui attend la personne attend d'elle, dans la reponse.
    fn attendu(&self) -> &'static str {
        match self {
            ManqueAuContrat::MetierHorsDeLaConvention | ManqueAuContrat::MetierHorsDeLaGrille => "son métier : choisissez-le",
            ManqueAuContrat::NeSeLitPas(choses) if choses.as_slice() == [ChoseALire::Metier] => "son métier : choisissez-le",
            _ => "une réponse : dites ce qui ne s'y lit pas",
        }
    }
}

/// CE QUI EMPECHE DE COMPTER LES REPRESENTATIONS DU MOIS D'UN CONTRAT : il court sur plusieurs mois sans dire lesquelles
/// tombent dans chacun, ou son employeur ne se lit pas et d'autres contrats deposes tombent dans son mois.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepresentationsNonComptees {
    PlusieursMois,
    EmployeurNonLu,
    /// Un contrat du mois imprime des cachets de representation dont le nombre ne se lit pas.
    CachetsNonLus,
}

impl RepresentationsNonComptees {
    /// Ce qu'une ligne dont le minimum en depend dit, apres elle.
    fn pourquoi(self) -> &'static str {
        match self {
            RepresentationsNonComptees::PlusieursMois => "ce minimum dépend des représentations de chaque mois, que le contrat ne dit pas : comparez-le sur vos bulletins de paie",
            RepresentationsNonComptees::EmployeurNonLu => "ce minimum dépend des représentations du mois chez l'employeur, qui ne se lit pas sur le contrat : comparez-le sur vos bulletins de paie",
            RepresentationsNonComptees::CachetsNonLus => "ce minimum dépend des représentations du mois, dont un contrat ne dit pas un nombre entier : comparez-le sur vos bulletins de paie",
        }
    }

    /// La meme chose, en tete de l'aide sous « Avancé ».
    fn phrase(self) -> String {
        format!("{}.", majuscule(self.pourquoi()))
    }
}

/// Ou en est un contrat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum MarqueDuContrat {
    /// Une ligne au moins est sous le minimum.
    Sous,
    /// Chaque ligne comparee atteint son minimum.
    AuMinimum,
    /// Une chose ne se lit pas : la personne la dit.
    AFaire,
    /// Rien ne s'y compare : aucune ligne n'a de minimum qui se lise.
    SansMinimum,
    /// Sa convention n'est pas l'une de celles qui se relisent.
    HorsConvention,
    /// Le fichier ne se lit pas.
    NonLu,
}

/// UNE LIGNE DE TRAVAIL D'UN CONTRAT RELU, par sa marque : sous son minimum ou au minimum, la phrase et le lien vers
/// l'article qui le fixe (`MinimumDit`, comme une paie d'un bulletin depose) ; sans minimum qui se compare, sa phrase,
/// qui dit pourquoi.
#[derive(Debug, Serialize)]
#[serde(tag = "marque", rename_all = "snake_case")]
enum LigneRelue {
    Sous(MinimumDit),
    AuMinimum(MinimumDit),
    SansMinimum { phrase: String },
}

/// SOUS « AVANCÉ » : chaque metier des contrats relus, et ce que sa convention lui fixe.
#[derive(Debug, Serialize)]
struct AvanceDesContrats {
    libelle: &'static str,
    metiers: Vec<MetierRelu>,
}

/// UN METIER ET SA CONVENTION, et ce qu'elle lui fixe, tel que la route `convention-du-metier` le dit.
#[derive(Debug, Serialize)]
struct MetierRelu {
    titre: String,
    aide: ConventionDuMetier,
}

// ------------------------------------------------------------------------------------------------ la relecture

/// Un contrat a relire : ce qui s'en lit, et ce que la personne en dit par-dessus.
struct ContratALire {
    nom: String,
    lu: ContratImprime,
    idcc: Option<Idcc>,
    metier: Option<Metier>,
    debut: Option<Jour>,
    fin: Option<Jour>,
    /// Le metier que la personne a dit, tel qu'elle l'a dit : il revient dans la case qui le redemande.
    metier_dit: Option<CodeEmploi>,
    /// Le metier dit qui n'est pas parmi ceux de la convention du contrat.
    metier_hors_choix: bool,
}

impl ContratALire {
    /// Sa periode, quand son debut et sa fin se lisent, ou sont dits, dans l'ordre.
    fn periode(&self) -> Option<Periode> {
        match (self.debut, self.fin) {
            (Some(d), Some(f)) => Periode::du_au(d, f).ok(),
            _ => None,
        }
    }

    /// Le mois de son travail, quand il commence et finit dans le meme.
    fn mois(&self) -> Option<Mois> {
        self.periode().map(|p| (p.debut().mois_civil(), p.fin().mois_civil())).filter(|(d, f)| d == f).map(|(d, _)| d)
    }

    /// Les cachets de representation qu'il imprime (`engagement::minima::est_une_representation`) ; une ligne de
    /// representation dont la quantite ne se lit pas empeche de les compter.
    fn representations(&self) -> R<Result<Cachets, RepresentationsNonComptees>> {
        let mut n = Cachets::ZERO;
        for t in self.lu.travail.iter().filter(|t| t.declaree) {
            if !engagement::minima::est_une_representation(&t.regle)? {
                continue;
            }
            match t.quantite {
                Ok(QuantiteDeLigne::Cachets(q)) => n = n + q,
                Ok(_) => {}
                Err(_) => return Ok(Err(RepresentationsNonComptees::CachetsNonLus)),
            }
        }
        Ok(Ok(n))
    }
}

/// Un metier relu sous « Avancé » : le contrat qui le dit, sa convention, le metier, le jour du contrat, ce que le
/// salarie compte dans le mois (ou ce qui empeche de le compter), et les rubriques de salaire du contrat.
struct MetierARelire {
    fichier: String,
    idcc: Idcc,
    metier: Metier,
    jour: Jour,
    compte: Option<CompteDuMois>,
    manque: Option<RepresentationsNonComptees>,
    salaire: Vec<RegleDeRubrique>,
}

impl MetierARelire {
    /// Les deux metiers relus ont-ils la meme aide : tout ce dont elle depend est-il le meme ?
    fn meme_aide(&self, autre: &MetierARelire) -> bool {
        self.idcc == autre.idcc && self.metier.code == autre.metier.code && self.jour == autre.jour && self.compte == autre.compte && self.manque == autre.manque && self.salaire == autre.salaire
    }
}

fn relecture(inst: &Path, charge: ChargeRelectureDesContrats) -> R<RelectureDite> {
    let dossier = inst.join(MES_CONTRATS.texte());
    if !dossier.exists() {
        std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    }
    let mut fichiers: Vec<(String, PathBuf)> = Vec::new();
    for e in std::fs::read_dir(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))? {
        let e = e.map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
        let chemin = e.path();
        let nom = e.file_name().to_string_lossy().into_owned();
        if chemin.is_file() && !nom.starts_with('.') {
            fichiers.push((nom, chemin));
        }
    }
    fichiers.sort();
    let noms = droit::emplois::noms_des_conventions()?;
    // Chaque fichier, lu : un contrat a relire, ou ce qui dit qu'il ne se lit pas.
    let mut lus: Vec<Result<ContratALire, ContratRelu>> = Vec::new();
    if !fichiers.is_empty() {
        let lecteur = LecteurDeContrats::livre()?;
        for (nom, chemin) in &fichiers {
            let lues = charge.lu_sur_image.iter().flatten().filter(|p| &p.fichier == nom).last();
            lus.push(match lire_le_fichier(nom, chemin, &lecteur, lues)? {
                Ok(lu) => Ok(ce_que_dit_la_personne(nom, lu, &charge)?),
                Err(non_lu) => Err(non_lu),
            });
        }
    }
    // Ce que la personne dit d'un fichier qui n'est pas dans mes-contrats/ : la reponse le lui dit.
    let mut sans_contrat: Vec<&str> = Vec::new();
    let nommes = charge
        .dits
        .iter()
        .flatten()
        .map(|d| d.contrat.as_str())
        .chain(charge.prix.iter().flatten().map(|p| p.contrat.as_str()))
        .chain(charge.lu_sur_image.iter().flatten().map(|p| p.fichier.as_str()));
    for n in nommes {
        if !fichiers.iter().any(|(f, _)| f == n) && !sans_contrat.contains(&n) {
            sans_contrat.push(n);
        }
    }
    let sans_contrat = (!sans_contrat.is_empty()).then(|| sans_contrat.iter().map(|n| format!("« {} » n'est pas parmi vos contrats : déposez-le.", n)).collect::<Vec<_>>().join(" "));
    // Chaque contrat d'un seul mois : son employeur, son mois et ses representations.
    let mut du_mois: Vec<(Option<String>, Mois, Result<Cachets, RepresentationsNonComptees>)> = Vec::new();
    for c in lus.iter().flatten() {
        if let Some(mois) = c.mois() {
            du_mois.push((c.lu.employeur.clone(), mois, c.representations()?));
        }
    }
    let mut contrats = Vec::new();
    let mut a_relire: Vec<MetierARelire> = Vec::new();
    let mut manques: Vec<String> = Vec::new();
    let mut non_comparees: Vec<MinimumNonCompare> = Vec::new();
    for l in lus {
        match l {
            Ok(c) => {
                // Les representations du mois chez son employeur ; un employeur qui ne se lit pas : les siennes, quand
                // aucun autre contrat depose ne tombe dans son mois.
                let representations = match (c.mois(), &c.lu.employeur) {
                    (None, _) => Err(RepresentationsNonComptees::PlusieursMois),
                    (Some(mois), Some(e)) => du_mois.iter().filter(|(x, m, _)| x.as_ref() == Some(e) && *m == mois).try_fold(Cachets::ZERO, |n, (_, _, r)| r.map(|r| n + r)),
                    (Some(mois), None) => match du_mois.iter().filter(|(_, m, _)| *m == mois).count() {
                        1 => c.representations()?,
                        _ => Err(RepresentationsNonComptees::EmployeurNonLu),
                    },
                };
                let (relu, manque) = relire(inst, c, representations, &charge, &noms, &mut a_relire, &mut non_comparees)?;
                manques.extend(manque);
                contrats.push(relu);
            }
            Err(non_lu) => contrats.push(non_lu),
        }
    }
    noter_les_minimums_non_compares(inst, &CONTRATS_DEPOSES, &non_comparees);
    let sous = contrats.iter().filter(|c| c.marque == MarqueDuContrat::Sous).count();
    let au_minimum = contrats.iter().filter(|c| c.marque == MarqueDuContrat::AuMinimum).count();
    let attendent: Vec<&ContratRelu> = contrats.iter().filter(|c| c.marque == MarqueDuContrat::AFaire).collect();
    let titre = match (contrats.is_empty(), sous, au_minimum) {
        (true, _, _) => "Déposez vos contrats : chacun se compare au minimum de sa convention.".to_string(),
        (false, 0, 0) => "Aucun contrat ne se compare encore au minimum.".to_string(),
        (false, 0, 1) => "Le contrat est au minimum.".to_string(),
        (false, 0, _) => "Les contrats sont au minimum.".to_string(),
        (false, 1, _) => "1 contrat est sous le minimum.".to_string(),
        (false, n, _) => format!("{} contrats sont sous le minimum.", n),
    };
    let attend = match attendent.as_slice() {
        [] => None,
        [un] => Some(match &un.demande {
            Some(DemandeDuContrat::Manque(m)) => format!("1 contrat attend {}.", m.attendu()),
            _ => "1 contrat attend une réponse : dites ce qui ne s'y lit pas.".to_string(),
        }),
        n => Some(format!("{} contrats attendent une réponse : dites ce qui ne s'y lit pas.", n.len())),
    };
    let avance = avance(inst, a_relire, &noms)?;
    Ok(RelectureDite {
        phrase: socle::phrase!("{}", titre),
        reponse: ReponseDesContrats { titre, manque: (!manques.is_empty()).then(|| manques.join(" ")), attend, sans_contrat },
        depot: DepotDesContrats { dossier, libelle: "Déposer mes contrats", aide: crate::ecran::GLISSER_OU_CLIQUER },
        contrats: ContratsDits { titre: "Vos contrats", contrats, retirer: "Retirer" },
        avance,
    })
}

/// La valeur d'une case « Ce que dit le contrat » a l'ouverture : son contrat, nomme, le metier que la personne a dit
/// quand la case le redemande parmi des choix qui l'ont, et la date qui se sait quand l'autre se demande.
#[derive(Serialize)]
struct ContratNomme<'a> {
    contrat: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    metier: Option<&'a CodeEmploi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    du: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    au: Option<Jour>,
}

/// La valeur d'une case « Prix d'une unité » a l'ouverture : son contrat et son travail, nommes.
#[derive(Serialize)]
struct PrixNomme<'a> {
    contrat: &'a str,
    travail: &'a CodeDeRubrique,
}

/// LE FICHIER `nom` LU : ce qui s'imprime du contrat, ou ce qui dit qu'il ne se lit pas. Un PDF se lit par son texte ;
/// une image (une photo, un scan : `droits_des_pieces::est_une_image`), ou un PDF sans texte, par les mots qu'on y a
/// reconnus (`lues`, de la charge `lu_sur_image`), le meme chemin que la page des droits ; tant qu'ils n'y sont pas, le
/// contrat le dit (`sur_image`, son nombre de pages). Un autre fichier, ou un PDF qui ne s'ouvre pas, ne se lit pas.
fn lire_le_fichier(nom: &str, chemin: &Path, lecteur: &LecteurDeContrats, lues: Option<&PieceLueSurImage>) -> R<Result<ContratImprime, ContratRelu>> {
    let non_lu = |demande: &str, sur_image: Option<usize>| ContratRelu {
        fichier: nom.to_string(),
        marque: MarqueDuContrat::NonLu,
        dit: String::new(),
        lignes: Vec::new(),
        deplacement: None,
        demande: Some(DemandeDuContrat::NeSeRelitPas(demande.to_string())),
        cases: Vec::new(),
        sur_image,
    };
    // Une image, ou un PDF sans texte, de `pages` page(s) : ses mots reconnus, ou ce qui dit qu'ils manquent.
    let sur_l_image = |pages: usize| -> R<Result<ContratImprime, ContratRelu>> {
        let Some(lues) = lues else { return Ok(Err(non_lu(A_RECONNAITRE, Some(pages)))) };
        let pages: Vec<Vec<MotSurImage<'_>>> = lues.pages.iter().map(|p| p.mots()).collect();
        match lecteur.lire_sur_image(&pages)? {
            Some(lu) => Ok(Ok(lu)),
            None => Ok(Err(non_lu("Le texte de ce contrat ne se reconnaît pas sur son image : déposez-en une photo plus nette, ou le PDF.", None))),
        }
    };
    let est_un_pdf = chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if !est_un_pdf {
        return match est_une_image(chemin)? {
            true => sur_l_image(1),
            false => Ok(Err(non_lu("Ce fichier ne se lit pas : déposez le contrat en PDF, ou une photo en JPEG ou en PNG.", None))),
        };
    }
    let releve = match import::releve::du_pdf(chemin) {
        Ok(r) => r,
        Err(r) => {
            let e = r.en_echec();
            return match e.classe {
                Some(Classe::Disque | Classe::DefautDuLogiciel) => Err(e),
                _ => Ok(Err(non_lu("Ce PDF ne s'ouvre pas : déposez le contrat tel qu'il a été fait.", None))),
            };
        }
    };
    match lecteur.lire_le_releve(&releve)? {
        Some(lu) => Ok(Ok(lu)),
        None if releve.releve.pages.is_empty() => Ok(Err(non_lu("Ce PDF n'a aucune page : déposez le contrat tel qu'il a été fait.", None))),
        None => sur_l_image(releve.releve.pages.len()),
    }
}

/// Ce que dit un contrat en image dont les mots ne sont pas encore reconnus.
const A_RECONNAITRE: &str = "Ce contrat est une image : son texte reste à reconnaître.";

/// UN CONTRAT RELU, et ce qui manque sur lui quand il est sous le minimum (« Il vous manque 60,00 € sur le contrat du
/// 23 au 25/01/2026. ») ; ses representations du mois (`representations`), ou ce qui empeche de les compter. Chaque
/// ligne qui ne se compare pas va dans `non_comparees`, et un contrat qui dit sa convention, son metier et ses dates
/// dans `a_relire`.
#[allow(clippy::too_many_arguments)]
fn relire(
    inst: &Path,
    c: ContratALire,
    representations: Result<Cachets, RepresentationsNonComptees>,
    charge: &ChargeRelectureDesContrats,
    noms: &BTreeMap<Idcc, String>,
    a_relire: &mut Vec<MetierARelire>,
    non_comparees: &mut Vec<MinimumNonCompare>,
) -> R<(ContratRelu, Option<String>)> {
    let nom = c.nom.as_str();
    let envoyees = droit::texte_de_convention::ENVOYEES;
    // Ce qui se lit du contrat, en tete de sa ligne.
    let mut dit: Vec<String> = Vec::new();
    dit.extend(dates_dites(c.debut, c.fin));
    dit.extend(c.lu.employeur.clone());
    match (&c.metier, &c.idcc) {
        (Some(m), Some(i)) => dit.push(format!("{}, {}", minuscule(&m.libelle()), nom_de_la_convention(noms, i))),
        (Some(m), None) => dit.push(minuscule(&m.libelle())),
        (None, Some(i)) => dit.push(nom_de_la_convention(noms, i)),
        (None, None) => {}
    }
    let dit = dit.join(" · ");
    // Une convention qui ne se relit pas : rien ne s'y compte.
    if let Some(i) = c.idcc.as_ref().filter(|i| !envoyees.contains(i)) {
        let demande = format!(
            "Ce contrat relève de la convention {} : seules se relisent ici les conventions {}.",
            convention_dite(noms, i),
            envoyees.iter().map(|i| convention_dite(noms, i)).collect::<Vec<_>>().join(" et ")
        );
        return Ok((ContratRelu { fichier: nom.to_string(), marque: MarqueDuContrat::HorsConvention, dit, lignes: Vec::new(), deplacement: None, demande: Some(DemandeDuContrat::NeSeRelitPas(demande)), cases: Vec::new(), sur_image: None }, None));
    }
    // Le travail que le minimum regarde : ce qui se declare en heures ou en cachets. Une ligne dont la quantite ne se lit
    // pas reste du contrat, ne se compare pas, et part chez l'editeur.
    let travail: Vec<&TravailImprime> = c.lu.travail.iter().filter(|t| t.declaree).collect();
    for t in &travail {
        if let Err(manque) = t.quantite {
            non_comparees.push(MinimumNonCompare { idcc: c.idcc.clone(), emploi: c.lu.emploi.clone(), rubrique: Some(t.regle.clone()), manque });
        }
    }
    // Le brut se partage quand le contrat n'imprime qu'une sorte de travail, toutes lignes comprises, lue entiere, et pas
    // son prix.
    let partage: Option<(Montant, MontantUnitaire)> = match (c.lu.travail.as_slice(), c.lu.brut) {
        ([t], Some(brut)) if t.declaree && t.prix.is_none() && t.quantite.is_ok() => t.quantite.ok().and_then(|q| q.prix_de_chacune(brut)).map(|prix| (brut, prix.dans_sa_case())),
        _ => None,
    };
    let prix_de = |t: &TravailImprime| -> Option<MontantUnitaire> {
        t.prix.or(partage.map(|(_, p)| p)).or_else(|| charge.prix.iter().flatten().filter(|x| x.contrat == nom && x.travail == t.rubrique).filter_map(|x| x.prix).last())
    };
    // Les questions : ce qui manque pour comparer, sur le contrat lui-meme. Le contrat est nomme par la valeur de la case
    // (`ContratNomme`), qui le garde telle quelle : il ne se saisit pas, et n'est pas une partie rendue.
    let mut parties: Vec<PartieDeLaFiche> = Vec::new();
    let mut a_lire: Vec<ChoseALire> = Vec::new();
    if c.idcc.is_none() {
        let choix = envoyees.iter().map(|i| Choix::de(i, convention_dite(noms, i))).collect();
        parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[1], Some(choix)));
        a_lire.push(ChoseALire::Convention);
    }
    // Le metier dit revient dans la case qui le redemande, quand il est parmi ses choix.
    let mut metier_redit: Option<&CodeEmploi> = None;
    if c.metier.is_none() {
        parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[2], Some(choix_des_metiers(c.idcc.as_ref(), noms)?)));
        a_lire.push(ChoseALire::Metier);
        metier_redit = match &c.metier_dit {
            Some(code) if codes_des_metiers(c.idcc.as_ref())?.contains(code) => Some(code),
            _ => None,
        };
    }
    // Une fin avant le debut, lue ou dite : ni l'une ni l'autre ne se garde, les deux se redemandent.
    let a_l_envers: Option<(Jour, Jour)> = match (c.debut, c.fin) {
        (Some(d), Some(f)) if f < d => Some((d, f)),
        _ => None,
    };
    let dates_a_l_envers = a_l_envers.is_some();
    match (c.debut, c.fin) {
        (Some(_), Some(_)) if !dates_a_l_envers => {}
        (Some(_), None) => {
            parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[4], None));
            a_lire.push(ChoseALire::Fin);
        }
        (None, Some(_)) => {
            parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[3], None));
            a_lire.push(ChoseALire::Debut);
        }
        _ => {
            parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[3], None));
            parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[4], None));
            a_lire.push(ChoseALire::Debut);
            a_lire.push(ChoseALire::Fin);
        }
    }
    let mut cases: Vec<CaseDeLaFiche<&'static str>> = Vec::new();
    let mut demande: Option<ManqueAuContrat> = match (a_l_envers, a_lire.as_slice()) {
        (Some((debut, fin)), _) => Some(ManqueAuContrat::DatesALEnvers { debut, fin }),
        (None, []) => None,
        (None, [ChoseALire::Metier]) if c.metier_hors_choix => Some(ManqueAuContrat::MetierHorsDeLaConvention),
        (None, _) => Some(ManqueAuContrat::NeSeLitPas(a_lire.clone())),
    };
    if !a_lire.is_empty() {
        let (du, au) = if dates_a_l_envers { (None, None) } else { (c.debut, c.fin) };
        let valeur = socle::ecriture::ValeurDeCase::de(&ContratNomme { contrat: nom, metier: metier_redit, du, au });
        cases.push(CaseDeLaFiche::de_parties("dits", "Ce que dit le contrat".to_string(), valeur, parties, Vec::new(), None));
    }
    if travail.is_empty() {
        demande.get_or_insert(ManqueAuContrat::Travail);
    }
    let sans_prix: Vec<&&TravailImprime> = travail.iter().filter(|t| t.quantite.is_ok() && prix_de(t).is_none()).collect();
    for t in &sans_prix {
        let valeur = socle::ecriture::ValeurDeCase::de(&PrixNomme { contrat: nom, travail: &t.rubrique });
        // Le contrat et le travail sont nommes par la valeur de la case (`PrixNomme`) : seul le prix se saisit.
        let parties = vec![PartieDeLaFiche::de(&PARTIES_DU_PRIX[2], None)];
        cases.push(CaseDeLaFiche::de_parties("prix", format!("Prix d'une unité : {}", quantite_dite(t)), valeur, parties, Vec::new(), None));
    }
    if !sans_prix.is_empty() && demande.is_none() {
        demande = Some(ManqueAuContrat::Prix);
    }
    // Chaque ligne, telle qu'elle se lit ; un prix partage, au centime.
    let ligne_lue = |t: &TravailImprime| match (t.prix, partage) {
        (Some(p), _) => format!("{} à {}", quantite_dite(t), euros_du_taux(p)),
        (None, Some((brut, p))) => format!("{} pour {}, soit {} {}", euros(brut), quantite_dite(t), euros_du_taux(p.au_centime()), l_unite(t.unite)),
        (None, None) => match prix_de(t) {
            Some(p) => format!("{} à {}", quantite_dite(t), euros_du_taux(p)),
            None => quantite_dite(t),
        },
    };
    // Une ligne dont la quantite ne se lit pas le dit, ou qu'elle soit.
    let ligne_sans_quantite = |t: &TravailImprime| match t.quantite {
        Err(m) => Some(LigneRelue::SansMinimum { phrase: format!("{} : {}.", ligne_lue(t), pourquoi_sans_minimum(m, None)) }),
        Ok(_) => None,
    };
    let catalogues = mur::catalogues(inst);
    let deplacement = match (&c.idcc, c.periode()) {
        (Some(idcc), Some(p)) => en_deplacement(&LuPour::Contrat { catalogues: &catalogues, idcc, jour: p.fin() }, idcc, &p.fin())?,
        _ => None,
    };
    let (Some(idcc), Some(metier), Some(periode)) = (c.idcc.clone(), c.metier.clone(), c.periode()) else {
        let lignes = travail.iter().map(|t| match ligne_sans_quantite(t) {
            Some(l) => l,
            None => LigneRelue::SansMinimum { phrase: ligne_lue(t) },
        });
        let marque = if cases.is_empty() { MarqueDuContrat::SansMinimum } else { MarqueDuContrat::AFaire };
        return Ok((ContratRelu { fichier: nom.to_string(), marque, dit, lignes: lignes.collect(), deplacement, demande: demande.map(DemandeDuContrat::Manque), cases, sur_image: None }, None));
    };
    // La comparaison : chaque ligne qui a sa quantite et son prix, au jour de la fin du contrat, pour les
    // representations du mois.
    let jour = periode.fin();
    let lues: Vec<LigneImprimee> = travail.iter().filter(|t| t.quantite.is_ok()).filter_map(|t| prix_de(t).and_then(|p| t.unite.prix(p)).map(|paye| LigneImprimee { regle: t.regle.clone(), paye, a_l_heure: None })).collect();
    let compte = representations.ok().map(|representations| droit::minima::CompteDuMois { representations, heures_du_contrat: droit::minima::HeuresDuContrat::NonDites, population: droit::natures::Paie::Activite });
    let compare = engagement::minima::minimum_d_une_piece(&*catalogues.clone()?, &idcc, &metier, jour, compte, &lues)?;
    for (regle, manque) in compare.manques.iter().filter(|(_, m)| m.va_a_l_editeur()) {
        non_comparees.push(MinimumNonCompare { idcc: Some(idcc.clone()), emploi: c.lu.emploi.clone(), rubrique: regle.clone(), manque: *manque });
    }
    a_relire.push(MetierARelire {
        fichier: nom.to_string(),
        idcc: idcc.clone(),
        metier: metier.clone(),
        jour,
        compte: compare.compte,
        manque: representations.err(),
        salaire: travail.iter().map(|t| t.regle.clone()).collect(),
    });
    // Le metier que la grille ne releve pas se choisit parmi ceux de la convention.
    if compare.manques.iter().any(|(r, m)| r.is_none() && *m == ManqueAuMinimum::EmploiHorsDeLaGrille) {
        let parties = vec![PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[2], Some(choix_des_metiers(Some(&idcc), noms)?))];
        let valeur = socle::ecriture::ValeurDeCase::de(&ContratNomme { contrat: nom, metier: None, du: None, au: None });
        cases.insert(0, CaseDeLaFiche::de_parties("dits", "Ce que dit le contrat".to_string(), valeur, parties, Vec::new(), None));
        demande = Some(ManqueAuContrat::MetierHorsDeLaGrille);
    }
    let pourquoi_d_une_piece = compare.manques.iter().find(|(r, _)| r.is_none()).map(|(_, m)| *m);
    let lu_pour = LuPour::Contrat { catalogues: &catalogues, idcc: &idcc, jour };
    let smic = lu_pour.smic(&jour)?;
    let mut lignes = Vec::new();
    let mut manque_total = Montant::ZERO;
    for t in &travail {
        let Ok(quantite) = t.quantite else {
            lignes.extend(ligne_sans_quantite(t));
            continue;
        };
        let Some(m) = compare.comparees.iter().find(|m| m.regle == t.regle) else {
            let de_la_ligne = compare.manques.iter().find(|(r, _)| r.as_ref() == Some(&t.regle)).map(|(_, m)| *m);
            let pourquoi = match (prix_de(t), pourquoi_d_une_piece, de_la_ligne) {
                (None, _, _) => None,
                (Some(_), Some(m), _) | (Some(_), None, Some(m)) => Some(pourquoi_sans_minimum(m, representations.err())),
                (Some(_), None, None) => Some("la convention ne fixe pas de minimum à ce métier pour ce travail"),
            };
            let phrase = match pourquoi {
                Some(p) => format!("{} : {}.", ligne_lue(t), p),
                None => ligne_lue(t),
            };
            lignes.push(LigneRelue::SansMinimum { phrase });
            continue;
        };
        // Le SMIC par-dessus le minimum d'une ligne horaire, comme l'aide le met.
        let par_dessus = match smic {
            Some(s) => engagement::minima::smic_par_dessus(m.minimum, s).map(ParUnite::Heure),
            None => None,
        };
        let (minimum, quel) = match par_dessus {
            Some(s) => (s, "le SMIC passe par-dessus le minimum de la convention"),
            None => (m.minimum, "le minimum est"),
        };
        let lire = TexteALire::lire_l_article(&idcc, &m.sources);
        let Some(ordre) = m.paye.partial_cmp(&minimum) else {
            lignes.push(LigneRelue::SansMinimum { phrase: format!("{} : la convention fixe son minimum dans une autre unité.", ligne_lue(t)) });
            continue;
        };
        if ordre.is_lt() {
            let manque = PaiementDeLigne::de(quantite, minimum.dans_sa_case() - m.paye.dans_sa_case()).montant();
            manque_total = manque_total + manque;
            let phrase = match par_dessus {
                Some(_) => format!("{} : {} : {} {}. Il vous manque {}.", ligne_lue(t), quel, euros_du_taux(minimum.dans_sa_case()), par_unite(t.unite), euros(manque)),
                None => format!("{} : {} de {} {}. Il vous manque {}.", ligne_lue(t), quel, euros_du_taux(minimum.dans_sa_case()), par_unite(t.unite), euros(manque)),
            };
            lignes.push(LigneRelue::Sous(MinimumDit { phrase, lire }));
        } else {
            lignes.push(LigneRelue::AuMinimum(MinimumDit { phrase: format!("{} : au minimum.", ligne_lue(t)), lire }));
        }
    }
    let sous = lignes.iter().any(|l| matches!(l, LigneRelue::Sous(_)));
    let au_minimum = lignes.iter().any(|l| matches!(l, LigneRelue::AuMinimum(_)));
    let marque = match (sous, au_minimum, cases.is_empty()) {
        (true, _, _) => MarqueDuContrat::Sous,
        (false, _, false) => MarqueDuContrat::AFaire,
        (false, true, true) => MarqueDuContrat::AuMinimum,
        (false, false, true) => MarqueDuContrat::SansMinimum,
    };
    let manque = sous.then(|| format!("Il vous manque {} sur le contrat {}.", euros(manque_total), du_contrat(&periode)));
    Ok((ContratRelu { fichier: nom.to_string(), marque, dit, lignes, deplacement, demande: demande.map(DemandeDuContrat::Manque), cases, sur_image: None }, manque))
}

/// CE QUE LA CONVENTION `idcc` DOIT EN DEPLACEMENT au `jour` du contrat : la nuitee et le repas a leur tarif
/// (`engagement::tarif_et_passages`), puis ses frais sans tarif. Un tarif que le logiciel n'a pas ce jour-la garde sa
/// ligne, sans montant : le frais est du quand meme. Un refus du bareme se dit dans le cadre, et ne ferme que lui.
fn en_deplacement(lu: &LuPour, idcc: &Idcc, jour: &Jour) -> R<Option<DeplacementDit>> {
    let table = droit::minima::table()?;
    let Some(convention) = table.convention(idcc) else { return Ok(None) };
    let Some(releve) = convention.deplacement.as_ref() else { return Ok(None) };
    let mut frais = Vec::new();
    for (rubrique, quoi) in [(engagement::NUITEE, "Chambre et petit déjeuner"), (engagement::REPAS, "Chaque repas principal")] {
        let (paye, passages) = match engagement::tarif_et_passages(lu, &rubrique, jour)? {
            Ok(Some((montant, passages))) => (euros_du_taux(montant), passages),
            Ok(None) => ("montant à lire dans la convention".to_string(), Vec::new()),
            Err(refus) => return Ok(Some(DeplacementDit { titre: DEPLACEMENT, frais: Vec::new(), aide: vec![refus.to_string()] })),
        };
        frais.push(FraisDit { quoi: quoi.to_string(), paye, lire: TexteALire::lire_l_article(idcc, &passages) });
    }
    for f in &releve.frais {
        let passages: Vec<_> = f.source.sources().into_iter().cloned().collect();
        frais.push(FraisDit { quoi: f.frais.as_str().to_string(), paye: f.paye.as_str().to_string(), lire: TexteALire::lire_l_article(idcc, &passages) });
    }
    let aide = vec![releve.quand.dit.dite(convention)?, releve.paiement.dit.dite(convention)?];
    Ok(Some(DeplacementDit { titre: DEPLACEMENT, frais, aide }))
}

/// POURQUOI UNE LIGNE NE SE COMPARE PAS, dit a la personne (`ManqueAuMinimum`) ; `non_comptees` : ce qui empeche de
/// compter les representations du mois du contrat.
fn pourquoi_sans_minimum(m: ManqueAuMinimum, non_comptees: Option<RepresentationsNonComptees>) -> &'static str {
    match m {
        ManqueAuMinimum::ConventionNonLue => "la convention ne se lit pas",
        ManqueAuMinimum::ConventionSansGrille | ManqueAuMinimum::GrilleDApres => {
            "le logiciel n'a pas la grille des minimums de la convention à la date du contrat"
        }
        ManqueAuMinimum::EmploiNonReconnu | ManqueAuMinimum::EmploiHorsDeLaGrille => "la convention ne relève pas ce métier",
        ManqueAuMinimum::RubriqueHorsDeLaGrille => "la convention ne fixe pas de minimum à ce métier pour ce travail",
        ManqueAuMinimum::PalierNonCompte => match non_comptees {
            Some(n) => n.pourquoi(),
            None => "le minimum dépend d'un fait que le contrat ne dit pas",
        },
        ManqueAuMinimum::MontantNonLu => "le texte de la convention ne donne pas le montant de ce minimum",
        ManqueAuMinimum::TauxNonImprime => "le prix ne se lit pas",
        ManqueAuMinimum::HeuresNonImprimees => "les heures payées ne se lisent pas",
        ManqueAuMinimum::CachetsAVirgule => "le nombre de cachets n'est pas entier",
    }
}

/// CE QUE LA PERSONNE DIT DU CONTRAT `nom` par-dessus ce qui s'en lit : la convention, le metier (parmi ceux que releve
/// la convention du contrat, dite ou lue), le debut et la fin (chacun pour lui-meme ; l'autre reste celui qui se lit).
fn ce_que_dit_la_personne(nom: &str, lu: ContratImprime, charge: &ChargeRelectureDesContrats) -> R<ContratALire> {
    let dit = charge.dits.iter().flatten().filter(|d| d.contrat == nom).last();
    let idcc = dit.and_then(|d| d.convention.clone()).or_else(|| lu.idcc.clone());
    let mut metier = lu.metier.clone();
    let mut metier_hors_choix = false;
    let metier_dit = dit.and_then(|d| d.metier.clone());
    // Un metier dit se verifie contre la convention du contrat ; sans elle, il attend qu'elle soit dite avec lui, et
    // revient dans la case qui la demande.
    match (&metier_dit, &idcc) {
        (Some(code), Some(i)) => match metiers_de_la_convention(i)?.contains(code) {
            true => metier = Some(code.du_catalogue_ou_de_la_nomenclature()?),
            false => {
                metier = None;
                metier_hors_choix = true;
            }
        },
        (Some(_), None) => metier = None,
        (None, _) => {}
    }
    let debut = dit.and_then(|d| d.du).or(lu.debut);
    let fin = dit.and_then(|d| d.au).or(lu.fin);
    Ok(ContratALire { nom: nom.to_string(), lu, idcc, metier, debut, fin, metier_dit, metier_hors_choix })
}

/// Les codes des choix de la case « Métier » (`choix_des_metiers`).
fn codes_des_metiers(idcc: Option<&Idcc>) -> R<Vec<CodeEmploi>> {
    let mut codes = Vec::new();
    for i in &conventions_des_metiers(idcc) {
        codes.extend(metiers_de_la_convention(i)?);
    }
    Ok(codes)
}

/// Les conventions dont la case « Métier » propose les metiers : celle du contrat, ou, quand elle ne se sait pas,
/// chaque convention qui se relit.
fn conventions_des_metiers(idcc: Option<&Idcc>) -> Vec<Idcc> {
    match idcc {
        Some(i) => vec![i.clone()],
        None => droit::texte_de_convention::ENVOYEES.to_vec(),
    }
}

/// Les choix de la case « Métier » : ceux que releve la convention `idcc`, ou, quand elle ne se sait pas, ceux de chaque
/// convention qui se relit, sous son nom.
fn choix_des_metiers(idcc: Option<&Idcc>, noms: &BTreeMap<Idcc, String>) -> R<Vec<Choix>> {
    let mut choix = Vec::new();
    for i in &conventions_des_metiers(idcc) {
        for code in metiers_de_la_convention(i)? {
            let groupe = idcc.is_none().then(|| convention_dite(noms, i));
            choix.push(Choix::de(&code, code.du_catalogue_ou_de_la_nomenclature()?.libelle()).sous(groupe));
        }
    }
    Ok(choix)
}

/// Les metiers que la convention `idcc` releve (`droit::minima::Convention::metiers`), dans l'ordre de la table : ceux
/// que la case « Métier » propose ici et dans la simulation d'une paie (`simulation`).
pub(super) fn metiers_de_la_convention(idcc: &Idcc) -> R<Vec<CodeEmploi>> {
    let t = droit::minima::table()?;
    let mut codes: Vec<CodeEmploi> = Vec::new();
    for m in t.convention(idcc).and_then(|c| c.metiers.as_ref()).into_iter().flatten() {
        for code in &m.metiers {
            if !codes.contains(code) {
                codes.push(code.clone());
            }
        }
    }
    Ok(codes)
}

/// SOUS « AVANCÉ » : chaque metier relu et ce que sa convention lui fixe (`convention_du_metier::aide_d_un_contrat`),
/// une fois par aide (`MetierARelire::meme_aide`) ; deux aides d'un meme metier et d'une meme convention nomment les
/// contrats de chacune.
fn avance(inst: &Path, a_relire: Vec<MetierARelire>, noms: &BTreeMap<Idcc, String>) -> R<Option<AvanceDesContrats>> {
    let mut aides: Vec<(MetierARelire, Vec<String>)> = Vec::new();
    for x in a_relire {
        match aides.iter_mut().find(|(a, _)| a.meme_aide(&x)) {
            Some((_, fichiers)) => fichiers.push(x.fichier),
            None => {
                let fichiers = vec![x.fichier.clone()];
                aides.push((x, fichiers));
            }
        }
    }
    let titre = |x: &MetierARelire| format!("{}, {}", x.metier.libelle(), convention_dite(noms, &x.idcc));
    let mut metiers: Vec<MetierRelu> = Vec::new();
    let catalogues = mur::catalogues(inst);
    for (x, fichiers) in &aides {
        let seule = aides.iter().filter(|(a, _)| a.idcc == x.idcc && a.metier.code == x.metier.code).count() == 1;
        let aide = aide_d_un_contrat(&catalogues, &x.idcc, &x.metier, x.jour, &x.salaire, x.compte.as_ref(), x.manque.map(RepresentationsNonComptees::phrase))?;
        let titre = match seule {
            true => titre(x),
            false => format!("{} · {}", titre(x), fichiers.join(", ")),
        };
        metiers.push(MetierRelu { titre, aide });
    }
    Ok((!metiers.is_empty()).then_some(AvanceDesContrats { libelle: "Avancé", metiers }))
}

// ------------------------------------------------------------------------------------------------ les mots

/// « CCNEAC (IDCC 1285) », ou « IDCC 1285 » quand la convention n'a pas de nom au catalogue.
fn convention_dite(noms: &BTreeMap<Idcc, String>, idcc: &Idcc) -> String {
    match noms.get(idcc) {
        Some(n) => format!("{} (IDCC {})", n, idcc),
        None => format!("IDCC {}", idcc),
    }
}

/// « CCNEAC », ou « IDCC 1285 » quand la convention n'a pas de nom au catalogue.
fn nom_de_la_convention(noms: &BTreeMap<Idcc, String>, idcc: &Idcc) -> String {
    match noms.get(idcc) {
        Some(n) => n.clone(),
        None => format!("IDCC {}", idcc),
    }
}

/// « 3 cachets de représentation » : la quantite et le mot qui la suit (`engagement::calcul::mot_de_la_quantite`) ; une
/// quantite qui ne se lit pas dans l'unite de sa rubrique, le nombre tel qu'il s'imprime (« 1,5 cachet de
/// représentation »).
fn quantite_dite(t: &TravailImprime) -> String {
    match t.quantite {
        Ok(q) => format!("{} {}", q.dit(), engagement::calcul::mot_de_la_quantite(&t.libelle, t.unite, q)),
        Err(_) => {
            let n = t.nombre.grandeur::<Unites>();
            format!("{} {}", socle::texte::virgule(n), engagement::calcul::mot_de_la_quantite(&t.libelle, t.unite, QuantiteDeLigne::Unites(n)))
        }
    }
}

/// « le cachet », « l'heure » : l'unite d'un prix partage.
fn l_unite(u: Unite) -> &'static str {
    match u {
        Unite::Cachet => "le cachet",
        Unite::Heure => "l'heure",
        Unite::Jour => "la journée",
        Unite::Service => "le service",
        Unite::Semaine => "la semaine",
        Unite::Mois => "le mois",
        Unite::Forfait | Unite::Pourcentage => "l'unité",
    }
}

/// « par cachet », « par heure » : l'unite d'un minimum.
fn par_unite(u: Unite) -> &'static str {
    match u {
        Unite::Cachet => "par cachet",
        Unite::Heure => "par heure",
        Unite::Jour => "par journée",
        Unite::Service => "par service",
        Unite::Semaine => "par semaine",
        Unite::Mois => "par mois",
        Unite::Forfait | Unite::Pourcentage => "par unité",
    }
}

/// Les dates qui se savent d'un contrat : sa periode (`periode_dite`), ou la seule qui se sait (« Du 23/01/2026 »,
/// « Au 25/01/2026 ») ; deux dates a l'envers se disent telles quelles.
fn dates_dites(debut: Option<Jour>, fin: Option<Jour>) -> Option<String> {
    match (debut, fin) {
        (Some(d), Some(f)) => Some(match Periode::du_au(d, f) {
            Ok(p) => periode_dite(&p),
            Err(_) => format!("Du {} au {}", d.jj_mm_aaaa(), f.jj_mm_aaaa()),
        }),
        (Some(d), None) => Some(format!("Du {}", d.jj_mm_aaaa())),
        (None, Some(f)) => Some(format!("Au {}", f.jj_mm_aaaa())),
        (None, None) => None,
    }
}

/// « Du 23 au 25/01/2026 », « Du 30/01 au 02/02/2026 », « Le 23/01/2026 ».
fn periode_dite(p: &Periode) -> String {
    let (d, f) = (p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa());
    if d == f {
        format!("Le {}", d)
    } else if d[3..] == f[3..] {
        format!("Du {} au {}", &d[..2], f)
    } else if d[6..] == f[6..] {
        format!("Du {} au {}", &d[..5], f)
    } else {
        format!("Du {} au {}", d, f)
    }
}

/// « du 23 au 25/01/2026 », « du 23/01/2026 » : le contrat que nomme ce qui manque sur lui.
fn du_contrat(p: &Periode) -> String {
    match p.debut() == p.fin() {
        true => format!("du {}", p.debut().jj_mm_aaaa()),
        false => minuscule(&periode_dite(p)),
    }
}

/// « a, b et c ».
fn et(mots: &[&str]) -> String {
    match mots {
        [] => String::new(),
        [un] => un.to_string(),
        [debut @ .., dernier] => format!("{} et {}", debut.join(", "), dernier),
    }
}

fn minuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_lowercase).chain(c).collect()
}

fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}
