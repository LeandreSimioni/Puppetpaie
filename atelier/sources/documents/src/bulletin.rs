//! La description du bulletin de paie (`fabrique_pdf::forme`) : des blocs que la fabrique met en page. Ce module
//! s'arrete a la description ; l'ecriture du PDF est `fabrique::ecrire`.

use droit::fiche::QuiSeRemplit;
use engagement::calcul::Paie;
use engagement::conges::CompteurConges;
use droit::contexte::Contexte;
use droit::fiche::{ChampsEntreprise, Lue, ChampsSalarie, FicheSalarie, ModeleBulletin};
use droit::cumul::{tableau_cumul, Colonne};
use engagement::cumul::Passe;
use engagement::numeros::NumeroDeBulletin;
use socle::date::Jour;
use socle::mois::{Graphie, Mois};
use socle::texte::{chiffres_en_euros, euros};
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};
use droit::pas::Versement;
use droit::forme_bareme::{self as cot, IdDeCotisation, Pile};
use droit::bulletins::RegroupementDeComparaison as Regroupement;
use fabrique_pdf::forme::{self as f, Bloc, Cellule, Description, Document, Ligne, Mesure, Morceau};
use fabrique_pdf::mesure;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// LE LIBELLE QUI SIGNE UN BULLETIN DE PUPPETPAIE, en tete de son pied de page : le lecteur des bulletins
/// (`import::bulletin_lu`) reconnait la page a lui.
pub const PLAFOND_DE_LA_PERIODE: &str = "Plafond Urssaf de la période";

pub const ROUGE: &str = "#B22222";
pub const ARDOISE: &str = "#2C3E50";
const GRIS: &str = "#555555";
const GRIS_CLAIR: &str = "#777777";
const FOND_FAMILLE: &str = "#f4f0f0";
const FOND_BRUT: &str = "#fbf7f7";
const NBSP: &str = "\u{a0}";
const BLANC: &str = "#FFFFFF";

/// Emplacement du logo sur la page, en points PDF (A4 = 595 x 842).
pub const LOGO_LARGEUR: Mesure = mesure!("74");
pub const LOGO_MARGE_DROITE: Mesure = mesure!("34");
pub const LOGO_MARGE_HAUT: Mesure = mesure!("28");
/// La marge de la page, sur ses quatre bords.
const MARGE: Mesure = mesure!("42");
/// La part de la largeur du texte que le logo laisse a la tete du bulletin : (595,28 - 42 - 34 - 74 - 6) / 511,28, a six points
/// de lui.
const PART_DE_LA_TETE: Mesure = mesure!("0.859");

/// Le pied de chaque page du bulletin : « Édité avec » et le mot Puppetpaie dessiné (`donnees/puppetpaie-mot.svg`),
/// en gris clair, en bas a droite. Le mot a 657,2 sur 195,4 de cadre, sa ligne de base a 84,1 du bas : a 33 points de
/// large, il descend de 4,2 points sous celle du texte.
const PIED_TEXTE: &str = "Édité avec";
const PIED_GRIS: &str = "#C5C9CE";
const PIED_MOT_LARGEUR: Mesure = mesure!("33");
const PIED_MOT_DESCENTE: Mesure = mesure!("4.2");

/// Dans l'ordre de preference : le vectoriel d'abord.
pub const IDENTITE_EXTENSIONS: [&str; 3] = [".svg", ".png", ".jpg"];

// ------------------------------------------------------------ les formats (util)

/// Le taux d'une ligne de remuneration au bulletin : un montant par unite tel qu'il est applique (« 1 234,50 »,
/// « 13,7903 » : `socle::texte::chiffres_du_taux`), ou le pourcentage de sa base qu'une ligne en pourcentage paie
/// (« 10 % »).
fn fmt_taux_de_ligne(t: engagement::ligne::TauxDeLigne) -> String {
    use socle::texte::chiffres_du_taux;
    match t {
        // Le montant d'une unite.
        engagement::ligne::TauxDeLigne::ParUnite(u) => chiffres_du_taux(u.dans_sa_case()),
        engagement::ligne::TauxDeLigne::PartDeLaBase(c) => format!("{} %", socle::texte::virgule(c.en_taux())),
        // Des heures majorees : le taux horaire de la ligne qu'elles majorent, et leur pourcentage (C. trav. R. 3243-1,
        // 5° : « en mentionnant le ou les taux appliqués aux heures correspondantes »,
        // `atelier/reference/sources/code-du-travail/articles-20260921.md`).
        engagement::ligne::TauxDeLigne::Majore(u, c) => format!("{} × {} %", chiffres_du_taux(u), socle::texte::virgule(socle::grandeurs::sans_zero(c.en_taux()))),
    }
}

/// La ligne `i` de la remuneration de `j.paie` au bulletin : sa designation, a son taux. Une ligne que le calcul pose
/// d'un montant dans une rubrique en pourcentage (`Jeu::sans_taux` : la part facultative de l'abonnement de transport)
/// n'a pas de taux a dire : « à 100 % » d'une base qui est son montant ne dit rien de plus que lui. Elle s'imprime par sa
/// nature et son montant, ce que le texte demande d'un versement (C. trav. R. 3243-1, 8°, b : « La nature et le montant
/// des versements et retenues autres que celles mentionnées au a effectués sur la période, notamment au titre de la prise
/// en charge des frais de transport public », `atelier/reference/sources/code-du-travail/xml/R3243-1.xml`).
fn ligne_au_bulletin(j: &Jeu, i: usize) -> String {
    designation_au_bulletin(&j.paie.remuneration[i], j.sans_taux.contains(&i))
}

/// La designation d'une ligne de remuneration telle que le bulletin l'imprime (`ligne_au_bulletin`), « à » son taux,
/// sauf une ligne `sans_taux`.
fn designation_au_bulletin(l: &engagement::calcul::LigneBrut, sans_taux: bool) -> String {
    if sans_taux {
        l.designation()
    } else {
        format!("{} à {}", l.designation(), fmt_taux_de_ligne(l.paiement.taux()))
    }
}


/// Un taux tel que le bulletin l'imprime : 9.1 -> « 9,100 » (`socle::texte::taux_au_millieme`).
use socle::texte::taux_au_millieme as fmt_taux;

/// Un taux de PAS, imprime comme un taux (`fmt_taux`).
fn fmt_taux_de_pas(t: droit::pas::TauxDePas) -> String {
    fmt_taux(t.taux())
}

/// Des jours de conges : au centieme, sans zero inutile, la virgule decimale.
fn jours_de_conges(j: socle::grandeurs::JoursOuvrables) -> String {
    socle::texte::virgule(j.a_deux_decimales())
}

// ------------------------------------------------------------ les briques

/// Un morceau de texte d'un paragraphe ou d'une cellule, droit ; sans couleur, celle de ce qui le porte.
fn m(texte: impl Into<String>, gras: bool, couleur: Option<&str>) -> Morceau {
    Morceau { texte: texte.into(), gras, italique: false, couleur: couleur.map(str::to_string) }
}

fn mt(texte: impl Into<String>) -> Morceau {
    m(texte, false, None)
}

/// Une mesure du bulletin ; nulle, elle ne se dit pas.
fn dite(x: Mesure) -> Option<Mesure> {
    (!x.est_nulle()).then_some(x)
}

/// Un paragraphe du bulletin, à gauche : ses morceaux, sa taille (nulle : celle de la police), sa couleur, l'espace
/// avant et après.
fn para(morceaux: Vec<Morceau>, taille: Mesure, couleur: Option<&str>, avant: Mesure, apres: Mesure) -> Bloc {
    Bloc::Paragraphe(f::Paragraphe {
        morceaux,
        taille: dite(taille),
        couleur: couleur.map(str::to_string),
        alignement: f::Alignement::Gauche,
        majuscules: false,
        espace_avant: avant,
        espace_apres: apres,
        retrait: Mesure::ZERO,
    })
}

/// Une cellule de morceaux, de la couleur dite.
fn cm(morceaux: Vec<Morceau>, couleur: Option<&str>) -> Cellule {
    Cellule::Decrite(f::CelluleDecrite {
        texte: None,
        morceaux: Some(morceaux),
        gras: false,
        couleur: couleur.map(str::to_string),
        alignement: None,
        etendue: 1,
    })
}

/// Une cellule du bulletin : son texte, sur combien de colonnes, en gras ou non, sa couleur.
fn cell(texte: impl Into<String>, etendue: usize, gras: bool, couleur: Option<&str>) -> Cellule {
    Cellule::Decrite(f::CelluleDecrite {
        texte: Some(texte.into()),
        morceaux: None,
        gras,
        couleur: couleur.map(str::to_string),
        alignement: None,
        etendue,
    })
}

fn cel(texte: impl Into<String>, etendue: usize) -> Cellule {
    cell(texte, etendue, false, None)
}

fn s(texte: impl Into<String>) -> Cellule {
    Cellule::Texte(texte.into())
}

/// Une cellule vide : rien ne s'y ecrit.
fn vide() -> Cellule {
    Cellule::Decrite(f::CelluleDecrite { texte: None, morceaux: None, gras: false, couleur: None, alignement: None, etendue: 1 })
}

/// Une cellule qui dit son texte, ou vide.
fn so(texte: Option<String>) -> Cellule {
    match texte {
        Some(t) => s(t),
        None => vide(),
    }
}

/// Ce qu'une ligne dit en plus de ses cellules.
enum Opt {
    Gras,
    Fond(&'static str),
    Couleur(&'static str),
    Taille(Mesure),
    FiletHaut(&'static str, Mesure),
}

/// Une ligne maigre ; ce qu'aucune option ne dit est celui du tableau.
fn ligne(cellules: Vec<Cellule>, options: Vec<Opt>) -> Ligne {
    let mut l = Ligne { cellules, gras: false, fond: None, couleur: None, taille: None, filet_haut: None, filet_bas: None };
    for o in options {
        match o {
            Opt::Gras => l.gras = true,
            Opt::Fond(c) => l.fond = Some(c.to_string()),
            Opt::Couleur(c) => l.couleur = Some(c.to_string()),
            Opt::Taille(t) => l.taille = Some(t),
            Opt::FiletHaut(c, e) => l.filet_haut = Some(filet(c, e)),
        }
    }
    l
}

fn gras() -> Opt {
    Opt::Gras
}

fn filet_haut(couleur: &'static str, epaisseur: Mesure) -> Opt {
    Opt::FiletHaut(couleur, epaisseur)
}

fn filet(couleur: &str, epaisseur: Mesure) -> f::Filet {
    f::Filet { couleur: couleur.to_string(), epaisseur }
}

/// Les cellules des tableaux : 7 pt, 1,4 pt au-dessus et au-dessous, 3 pt de chaque cote.
fn marge_cellule() -> f::MargeCellule {
    f::MargeCellule { haut: mesure!("1.4"), droite: mesure!("3"), bas: mesure!("1.4"), gauche: mesure!("3") }
}

/// Premiere colonne a gauche, les autres a droite, un filet fin sous chaque ligne.
fn tableau(largeurs: &[Mesure], entete: Vec<Ligne>, lignes: Vec<Ligne>, teinte: &str) -> Bloc {
    let colonnes = largeurs
        .iter()
        .enumerate()
        .map(|(i, l)| f::ColonneTableau {
            largeur: *l,
            alignement: if i == 0 { f::Alignement::Gauche } else { f::Alignement::Droite },
        })
        .collect();
    Bloc::Tableau(f::Tableau {
        colonnes,
        entete: Some(entete),
        lignes: Some(lignes),
        taille: Some(mesure!("7")),
        couleur: None,
        interligne: Some(mesure!("1.27")),
        marge_cellule: marge_cellule(),
        filet_lignes: Some(filet(teinte, mesure!("0.3"))),
        filets_cellules: None,
        espace_avant: Mesure::ZERO,
        espace_apres: Mesure::ZERO,
    })
}

/// Une ligne « net », blanc sur rouge, 9,5 pt, en gras.
fn ligne_net(libelle: &str, montant: Montant, colonnes: usize) -> Ligne {
    ligne(
        vec![cel(libelle, colonnes - 1), s(chiffres_en_euros(montant))],
        vec![gras(), Opt::Fond(ROUGE), Opt::Couleur(BLANC), Opt::Taille(mesure!("9.5"))],
    )
}

// ------------------------------------------------------------ ce que le bulletin dit

/// Le SMIC de la reduction generale, celui que son calcul a retenu (`ReductionGenerale::smic_reference`, sur le SMIC de
/// reference de D. 241-7, II), pas le SMIC du jour ; `None` : la paie n'a pas de reduction generale (un artiste), ou
/// pas d'heures, et le bulletin n'en dit aucun.
pub fn smic_de_la_reduction(p: &Paie) -> Option<String> {
    let rg = p.reduction_generale.as_ref()?;
    // Des heures nulles n'ont pas de SMIC horaire.
    let horaire = rg.smic_reference.par(socle::grandeurs::NonNul::de(rg.heures)?);
    // La phrase cite les trois nombres : sa porte.
    Some(format!("{} ({} h à {})", euros(rg.smic_reference), socle::texte::virgule(rg.heures), euros(horaire)))
}

/// (IDCC, libellé) de la convention d'un contrat, pour ce qui s'imprime : le libellé se lit au catalogue des conventions
/// du barème de l'année de `jour` (`droit::bareme::libelle_convention`), la 1734, qui n'a pas de couche de barème, à
/// son titre KALI (`sources.json`, KALICONT000005635286).
/// LA POSITION DU SALARIE DANS LA CLASSIFICATION DE SA CONVENTION, telle que le bulletin l'imprime : « le nom et l'emploi
/// du salarie ainsi que sa position dans la classification conventionnelle qui lui est applicable. La position du
/// salarie est notamment definie par le niveau ou le coefficient hierarchique qui lui est attribue » (art. R. 3243-1, 4°,
/// du code du travail, `atelier/reference/sources/code-du-travail/articles-20261028.md`). La categorie de la convention
/// (`droit::clauses::profil` : le metier de l'engagement, jamais devinee) dite par le libelle de la convention, puis le
/// classement que la fiche porte dans la grille (`classement_conventionnel`) ; `None` quand ni l'une ni l'autre ne se
/// lisent. Le metier est celui de la paie (`SalarieDuContrat::metier_de_la_paie`), son niveau celui que l'engagement `e`
/// dit (`Engagement::niveau`), cadre ou non tel que la DSN le declare de la fiche de la paie (`emplois::cadre_du_contrat`),
/// dans l'annexe de la convention que la fiche de l'employeur dit (`annexe`).
pub(crate) fn classification(
    idcc: Option<&droit::fiche::Idcc>,
    annexe: Option<droit::fiche::AnnexeConvention>,
    sal: &droit::fiche::SalarieDuContrat,
    e: &engagement::Engagement,
) -> R<Option<String>> {
    let dit = droit::clauses::DitParLEngagement {
        statut: e.emploi.ecrit.statut,
        niveau: e.niveau.clone(),
        metier: sal.metier_de_la_carte().cloned(),
        ..Default::default()
    };
    let profil = droit::clauses::profil(idcc, annexe, sal, &dit)?;
    // La categorie que la DSN declare (S21.G00.40.002, par la meme lecture, `droit::clauses::profil`), telle que la convention
    // la nomme, ou telle que le moteur la nomme quand elle ne la nomme pas : sa position dans la classification
    // conventionnelle (C. trav. R. 3243-1, 4°, atelier/reference/sources/code-du-travail/articles-20261202.md).
    let categorie = match profil.categorie {
        Some(c) => Some(match droit::clauses::categorie_imprimee(idcc, &c)? {
            Some(dite) => dite,
            None => c.as_str().replace('_', " "),
        }),
        None => None,
    };
    let classement = sal.classement_conventionnel.portee().filter(|t| !t.trim().is_empty()).map(str::to_string);
    Ok(match (categorie, classement) {
        (Some(c), Some(k)) => Some(format!("{}, {}", c, k)),
        (Some(c), None) => Some(c),
        (None, Some(k)) => Some(k),
        (None, None) => None,
    })
}

/// Le nom du salarie tel que le bulletin l'imprime : son nom d'usage avec ses accents (`nom_affichage`, sinon `nom`), en
/// capitales, puis son prenom (`prenom_affichage`, sinon `prenom`). La DSN et la DPAE declarent le nom sans accents ;
/// le bulletin est lu par le salarie, sous son nom.
fn nom_imprime(sal: &FicheSalarie) -> R<String> {
    let lu = |cases: [Option<&str>; 2]| -> Option<String> {
        cases.into_iter().flatten().find(|t| !t.trim().is_empty()).map(str::to_string)
    };
    let nom = lu([sal.nom_affichage.portee(), sal.nom.portee()]).ok_or_else(|| sal.a_remplir(droit::fiche::CaseSalarie::Nom).manque())?;
    let prenom = lu([sal.prenom_affichage.portee(), sal.prenom.portee()]).ok_or_else(|| sal.a_remplir(droit::fiche::CaseSalarie::Prenom).manque())?;
    Ok(format!("{} {}", nom.to_uppercase(), prenom))
}

/// L'emploi tel que le bulletin l'imprime : celui que l'engagement choisit, lisible et accorde a la fiche
/// (`emploi_affichage`), sinon celui de la fiche, sinon le libelle que la DSN declare (`emploi`, S21.G00.40.006).
pub(crate) fn emploi_imprime(e: &engagement::Engagement, sal: &FicheSalarie) -> R<String> {
    let lisible = e.emploi.emploi_affichage.clone().filter(|t| !t.trim().is_empty())
        .or_else(|| sal.emploi_affichage.portee().filter(|t| !t.trim().is_empty()).map(str::to_string));
    match lisible {
        Some(t) => Ok(t),
        None => sal.emploi.ecrite(&sal, droit::fiche::CaseSalarie::Emploi).map(str::to_string),
    }
}

pub fn convention_du_contrat(ent: &ChampsEntreprise, sp: Option<&droit::fiche::Spectacle>, sal: &ChampsSalarie, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<(droit::fiche::Idcc, String)> {
    let Some(idcc_compagnie) = &ent.idcc else {
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::Idcc)
            .refus(socle::echec::Classe::Refuse, socle::mots!("Il manque la convention collective de la compagnie.")));
    };
    let idcc = engagement::minima::idcc_du_contrat(idcc_compagnie, sp, sal, metier)?;
    let libelle = if idcc == droit::fiche::IDCC_1734 {
        "Artistes-interprètes engagés pour des émissions de télévision".to_string()
    } else {
        droit::bareme::libelle_convention(&idcc, jour)?
    };
    Ok((idcc, libelle))
}

/// LE BULLETIN RECTIFICATIF d'une paie partie puis refaite : il dit le bulletin qu'il rectifie (`rectifie`, son numero)
/// et le mois de la paie (`mois_origine`, en clair). Tant que la DSN du mois se refait, il REMPLACE en entier celui qui
/// est parti : la paie du mois refaite, imprimee comme un bulletin du mois, sous un nouveau numero. Quand elle ne se
/// refait plus, il porte l'ECART avec le bulletin parti, verse avec une paie suivante (`engagement::etats::EcartDeNet`,
/// le seul calcul de l'ecart).
#[derive(Debug, Clone)]
pub struct Rectificatif {
    pub rectifie: NumeroDeBulletin,
    pub mois_origine: Mois,
    /// `None` : il remplace en entier le bulletin parti.
    pub ecart: Option<engagement::etats::EcartDeNet>,
}

/// Le bas d'un bulletin RECTIFICATIF : l'ecart avec le bulletin parti (`engagement::etats::EcartDeNet`), le prelevement
/// de la difference, et ce qui reste a verser, ou a recuperer sur le salarie.
fn rectificatif_lignes(r: &engagement::etats::EcartDeNet, colonnes: usize) -> R<Vec<Ligne>> {
    let lignes = [
        ("Net à payer avant impôt du bulletin rectifié", r.net_avant),
        ("Net à payer avant impôt rectifié", r.net_apres),
        ("Différence de net à payer", r.difference_net()),
        ("Différence de net imposable", r.difference_net_imposable),
    ];
    let mut out = vec![ligne(
        vec![cel(format!("RÉGULARISATION VERSÉE AVEC LA PAIE {}", socle::texte::de(&r.mois_versement.libelle(Graphie::Accentuee)).to_uppercase()), colonnes)],
        vec![gras(), filet_haut(ROUGE, mesure!("0.6"))],
    )];
    // Les montants s'impriment : leur porte.
    for (libelle, montant) in lignes {
        out.push(ligne(vec![cel(libelle, colonnes - 1), s(chiffres_en_euros(montant))], vec![]));
    }
    let (Some(p), Some(a_verser)) = (&r.pas, r.a_verser()) else {
        out.push(ligne(vec![cel("Impôt prélevé à la source sur la différence", colonnes - 1), s("non calculé")], vec![]));
        return Ok(out);
    };
    let libelle = if r.reprend_un_indu() {
        "Régularisation du prélèvement à la source (taux du mois de l'indu)"
    } else {
        "Impôt sur le revenu prélevé à la source sur la différence"
    };
    out.push(ligne(
        vec![cel(format!("{} (taux {} %)", libelle, fmt_taux_de_pas(p.taux)), colonnes - 1), s(chiffres_en_euros(p.impot_retenu()))],
        vec![],
    ));
    out.push(ligne_net(if a_verser >= Montant::ZERO { "NET À VERSER" } else { "À RÉCUPÉRER SUR LE SALARIÉ" }, a_verser.abs(), colonnes));
    Ok(out)
}

/// L'impot a la source, et le net paye. La ligne du prelevement suit le modele de l'arrete du
/// 25/02/2016 (art. 1, I : « IMPÔT SUR LE REVENU PRÉLEVÉ À LA SOURCE », colonnes Base, Taux, Salarié) : son assiette
/// (le montant soumis, apres l'abattement d'un contrat court ; C. trav. R. 3243-1, 9°), son taux, son montant. Le
/// « Cumul annuel » du modele (art. 1, V) n'est pas imprime : le moteur ne le calcule pas.
///
/// Le salarie domicilie hors de France n'a ni taux ni prelevement (CGI 204 D) : sa ligne est la retenue a la source
/// de CGI 182 A ou 182 A bis (`droit::pas::retenue_du_mois`), que la paie retient comme le prelevement.
fn lignes_pas_tableau(p: &Paie, pas: &Versement, colonnes: usize) -> R<Vec<Ligne>> {
    let impot = match pas.retenue_non_resident {
        Some(r) => ligne(vec![s(IMPOT_NON_RESIDENT), s(""), s(""), s(chiffres_en_euros(r))], vec![]),
        None => ligne(
            vec![
                s(IMPOT_PRELEVE),
                s(chiffres_en_euros(pas.montant_soumis)),
                s(fmt_taux_de_pas(pas.taux)),
                s(chiffres_en_euros(pas.prelevement)),
            ],
            vec![],
        ),
    };
    Ok(vec![impot, ligne_net("MONTANT NET À PAYER (en Euros)", p.net_paye(pas), colonnes)])
}

// ------------------------------------------------------------ ce que dit le renvoi des documents

/// UNE LIGNE DU BULLETIN DONT LE MONTANT CHANGE d'une version de l'engagement a l'autre, sous le libelle que le bulletin
/// lui imprime : une ligne de remuneration (`lignes_changees`), ou un net du bas du bulletin (`net_paye_change`,
/// `nets_du_rectificatif`). C'est ce que dit « Ce qui a changé » du renvoi des documents : ce que la paie compte,
/// jamais ce qui est ecrit dans les cases de la saisie.
#[derive(Debug, Clone, PartialEq)]
pub enum LigneChangee {
    /// Elle est dans les deux paies, a deux montants : sous la designation de la paie presente.
    Change { libelle: String, avant: Montant, apres: Montant },
    /// Elle n'est que dans la paie presente.
    EnPlus { libelle: String, montant: Montant },
    /// Elle n'est que dans la paie partie.
    EnMoins { libelle: String, montant: Montant },
    /// Un montant que seul le bulletin refait imprime : ce qu'un rectificatif verse, ou reprend.
    Seul { libelle: &'static str, montant: Montant },
    /// Un montant que le bulletin refait imprime « non calculé ».
    NonCalcule { libelle: &'static str },
}

impl LigneChangee {
    /// « 3 cachets de représentation à 150,000 : 420,00 € → 450,00 € », « Repas : en plus (17,85 €) »,
    /// « Nuitée : en moins (70,28 €) », « Net à verser : 22,69 € ».
    pub fn dit(&self) -> String {
        match self {
            LigneChangee::Change { libelle, avant, apres } => format!("{} : {} → {}", libelle, euros(*avant), euros(*apres)),
            LigneChangee::EnPlus { libelle, montant } => format!("{} : en plus ({})", libelle, euros(*montant)),
            LigneChangee::EnMoins { libelle, montant } => format!("{} : en moins ({})", libelle, euros(*montant)),
            LigneChangee::Seul { libelle, montant } => format!("{} : {}", libelle, euros(*montant)),
            LigneChangee::NonCalcule { libelle } => format!("{} : non calculé", libelle),
        }
    }
}

/// LES LIGNES DE REMUNERATION DONT LE MONTANT CHANGE de la paie partie (`avant`) a la paie presente (`apres`) d'un meme
/// mois, rapprochees par leur rubrique, dans l'ordre (la deuxieme ligne de cachets de l'une va avec la deuxieme de
/// l'autre), chacune sous la designation que son bulletin lui imprime (`designation_au_bulletin`). Une ligne au meme
/// montant ne se dit pas. Une paie absente (`None`) n'a aucune ligne.
pub fn lignes_changees(ctx: &Contexte, avant: Option<&Paie>, apres: Option<&Paie>) -> R<Vec<LigneChangee>> {
    // Les lignes d'une paie, chacune avec sa designation au bulletin.
    fn dites<'p>(ctx: &Contexte, p: Option<&'p Paie>) -> R<Vec<(&'p engagement::calcul::LigneBrut, String)>> {
        let Some(p) = p else { return Ok(Vec::new()) };
        let sans = sans_taux(ctx, p)?;
        Ok(p.remuneration.iter().enumerate().map(|(i, l)| (l, designation_au_bulletin(l, sans.contains(&i)))).collect())
    }
    let (la, lb) = (dites(ctx, avant)?, dites(ctx, apres)?);
    let mut codes: Vec<&droit::catalogue::CodeDeRubrique> = Vec::new();
    for (l, _) in la.iter().chain(lb.iter()) {
        if !codes.contains(&&l.code) {
            codes.push(&l.code);
        }
    }
    let mut out = Vec::new();
    for c in codes {
        let xs: Vec<&(&engagement::calcul::LigneBrut, String)> = la.iter().filter(|(l, _)| &l.code == c).collect();
        let ys: Vec<&(&engagement::calcul::LigneBrut, String)> = lb.iter().filter(|(l, _)| &l.code == c).collect();
        for k in 0..xs.len().max(ys.len()) {
            match (xs.get(k), ys.get(k)) {
                (Some((x, _)), Some((y, dite))) if x.montant != y.montant => out.push(LigneChangee::Change { libelle: dite.clone(), avant: x.montant, apres: y.montant }),
                (Some((x, dite)), None) => out.push(LigneChangee::EnMoins { libelle: dite.clone(), montant: x.montant }),
                (None, Some((y, dite))) => out.push(LigneChangee::EnPlus { libelle: dite.clone(), montant: y.montant }),
                _ => {}
            }
        }
    }
    Ok(out)
}

/// LE NET A PAYER APRES IMPOT, s'il change, de la paie partie a la paie presente, chacune avec le prelevement que son
/// bulletin imprime (`prelevement::des_paies`) : « MONTANT NET À PAYER (en Euros) », le meme calcul (`Paie::net_paye`).
/// C'est le net d'un bulletin refait qui remplace en entier celui qui est parti (`Rectificatif::ecart` vide).
pub fn net_paye_change(avant: &Paie, pas_avant: &Versement, apres: &Paie, pas_apres: &Versement) -> Option<LigneChangee> {
    let (a, b) = (avant.net_paye(pas_avant), apres.net_paye(pas_apres));
    (a != b).then(|| LigneChangee::Change { libelle: "Net à payer".to_string(), avant: a, apres: b })
}

/// LES NETS D'UN BULLETIN RECTIFICATIF qui porte l'ecart (`rectificatif_lignes`, le meme `EcartDeNet`) : le net a payer
/// avant impot du bulletin rectifie et le rectifie, s'ils different, puis ce qu'il verse, ou reprend, ou que son impot
/// n'est pas calcule.
pub fn nets_du_rectificatif(r: &engagement::etats::EcartDeNet) -> Vec<LigneChangee> {
    let mut out = Vec::new();
    if r.net_avant != r.net_apres {
        out.push(LigneChangee::Change { libelle: "Net à payer avant impôt".to_string(), avant: r.net_avant, apres: r.net_apres });
    }
    match r.a_verser() {
        Some(a) if a > Montant::ZERO => out.push(LigneChangee::Seul { libelle: "Net à verser", montant: a }),
        Some(a) if a < Montant::ZERO => out.push(LigneChangee::Seul { libelle: "À récupérer sur le salarié", montant: a.abs() }),
        Some(_) => {}
        None => out.push(LigneChangee::NonCalcule { libelle: "Impôt prélevé à la source sur la différence" }),
    }
    out
}

/// Une colonne de libelles, une par fenetre.
fn tableau_des_cumuls(colonnes: &[Colonne]) -> Bloc {
    let n = colonnes.len();
    let mut cellules = vec![cell("CUMULS", 1, true, Some(ARDOISE))];
    for c in colonnes {
        cellules.push(cm(vec![m(c.titre.clone(), true, None), mt("\n"), mt(c.sous_titre.clone())], None));
    }
    let entete = vec![ligne(
        cellules,
        vec![Opt::Couleur(ROUGE), Opt::Taille(mesure!("6.8")), Opt::Fond(FOND_FAMILLE), filet_haut(ROUGE, mesure!("0.8"))],
    )];
    let enseigne = colonnes.iter().any(|c| !c.enseignement.est_nul());
    // (libelle, valeur de chaque colonne, suffixe) ; une valeur que la colonne n'a pas laisse sa case vide.
    type Rang = (String, fn(&Colonne) -> Option<String>, &'static str);
    use socle::grandeurs::ecrit::sans_zero::dit;
    let mut rangs: Vec<Rang> = vec![
        ("Cachets".into(), |c| Some(dit(c.cachets)), ""),
        ("Heures déclarées".into(), |c| Some(dit(c.heures)), " h"),
        ("Total heures (cachets × 12 + heures)".into(), |c| Some(dit(c.heures_equivalentes)), " h"),
    ];
    if enseigne {
        rangs.push(("dont enseignement (droits seuls, pas le montant)".into(), |c| Some(dit(c.enseignement)), " h"));
        rangs.push(("Heures retenues pour l'ouverture des droits".into(), |c| c.heures_ouverture.map(dit), " h"));
    }
    rangs.push(("Salaire brut".into(), |c| Some(euros(c.brut)), ""));
    let lignes = rangs
        .iter()
        .map(|(libelle, valeur, suffixe)| {
            let mut cel = vec![s(libelle.clone())];
            cel.extend(colonnes.iter().map(|c| so(valeur(c).map(|v| format!("{}{}", v, suffixe)))));
            ligne(cel, vec![])
        })
        .collect();
    let mut largeurs = vec![mesure!("0.4")];
    // Chaque colonne, la part d'une sur `n` ; aucune colonne, aucune part.
    largeurs.extend((0..n).filter_map(|_| mesure!("0.6").part_sur(n)));
    tableau(&largeurs, entete, lignes, "#eeeeee")
}

/// Le compteur de conges payes d'un permanent.
fn tableau_conges(cpt: &CompteurConges) -> Bloc {
    let mut lignes = vec![("Acquis sur la période", cpt.acquis), ("Pris", cpt.pris)];
    if !cpt.reports.est_nul() {
        lignes.insert(1, ("Report de la période précédente", cpt.reports));
    }
    let entete = vec![ligne(
        vec![
            cm(
                vec![
                    m("CONGÉS PAYÉS", true, None),
                    mt("\n"),
                    mt(format!("période du {} au {}", cpt.periode.debut().jj_mm_aaaa(), cpt.periode.fin().jj_mm_aaaa())),
                ],
                Some(ARDOISE),
            ),
            cell("Jours ouvrables", 1, true, None),
        ],
        vec![Opt::Couleur(ROUGE), Opt::Taille(mesure!("6.8")), Opt::Fond(FOND_FAMILLE), filet_haut(ROUGE, mesure!("0.8"))],
    )];
    let mut corps: Vec<Ligne> =
        lignes.iter().map(|(l, v)| ligne(vec![s(*l), s(format!("{} j", jours_de_conges(*v)))], vec![])).collect();
    corps.push(ligne(vec![s("Solde"), s(format!("{} j", jours_de_conges(cpt.solde())))], vec![gras()]));
    tableau(&[mesure!("0.4"), mesure!("0.6")], entete, corps, "#eeeeee")
}

// ------------------------------------------------------------ le modele de l'arrete

/// Les colonnes du tableau du bulletin : le libelle, puis celles du modele de l'arrete du 25/02/2016, art. 1, I
/// (redaction du 25/06/2024 ; atelier/reference/sources/montant-net-social/legi-arrete-20160225-bulletin/
/// LEGIARTI000049854119.xml) : « Base », « Taux », « Salarié », « Employeur ». Un seul taux : celui du salarie, le seul
/// que le code du travail exige (R. 3243-1, 8°, a : « pour les cotisations et contributions [...] a la charge du
/// salarie, leurs taux ») ; le modele met « - » au taux des lignes que l'employeur paie seul (accidents du travail,
/// famille). Les deux modeles impriment ce tableau-la (voir `ModeleBulletin`).
const COLONNES: usize = 5;
const LARGEURS: [Mesure; 5] = [mesure!("0.55"), mesure!("0.12"), mesure!("0.09"), mesure!("0.12"), mesure!("0.12")];
/// L'annexe du modele *complet* : le libelle, la base, le taux et le montant de chaque part.
const COLONNES_ANNEXE: usize = 6;
const LARGEURS_ANNEXE: [Mesure; 6] = [mesure!("0.46"), mesure!("0.11"), mesure!("0.09"), mesure!("0.11"), mesure!("0.11"), mesure!("0.12")];

/// LES DEUX MODELES DE BULLETIN.
///
/// - *Simplifie* : le modele de l'arrete du 25/02/2016, art. 1, I.
/// - *Complet* : le MEME bulletin, ligne pour ligne, suivi d'une page annexe qui detaille chaque cotisation et
///   contribution sous la ligne du modele qui la porte (sa base, le taux et le montant de chaque part, le taux employeur
///   compris). Le BOSS, FAQ « Règles générales relatives au bulletin de paie », Q 10
///   (atelier/reference/sources/montant-net-social/boss-regles-generales-bulletin-de-paie-20250207-archive-web.txt,
///   l. 170-172, copie de l'archive du web, a redeposer depuis le BOSS) : « Il n'est pas possible d'indiquer plus de
///   détails pour la rubrique « Cotisations et contributions sociales obligatoires » [...] son uniformisation permet
///   d'assurer la lisibilité entre les bulletins des différents employeurs » ; « il est autorisé de fournir le détail de
///   certaines rubriques (cotisations statutaires, autres charges dues, complémentaire garantie frais de santé
///   obligatoire, etc.) au verso du bulletin de paie ou bien sur un document annexe ». Le complet
///   n'ajoute donc ni colonne « Taux employeur » ni lignes « dont ... » DANS la rubrique, que Q 10 refuse.
///   L'annexe est une page qui suit celle du bulletin.
///
/// QUI CHOISIT : la compagnie, pour tous (`modele_bulletin` de la fiche Employeur, ou il se
/// choisit) ; un salarie qui demande l'autre modele l'obtient par la case `modele_bulletin` de sa fiche (Avance),
/// qui l'emporte. Sans choix : le simplifie. Le modele est un choix de la fiche (`droit::fiche::ModeleBulletin`), lu par
/// sa forme : une valeur inconnue refuse la fiche (regle 1).
///
/// Le modele du bulletin d'une paie : la case de la fiche du salarie l'emporte ; sinon celle de la compagnie. Sans choix,
/// le bulletin est celui de l'arrete du 25/02/2016, art. 1, I, le simplifie, sans l'annexe que seul le complet ajoute.
pub fn modele_du_bulletin(ent: &ChampsEntreprise, sal: &FicheSalarie) -> R<ModeleBulletin> {
    Ok(match modele_du_salarie(sal)? {
        Some(m) => m,
        None => modele_de_la_compagnie(ent),
    })
}

/// LE MODELE DE LA COMPAGNIE : celui qu'elle a choisi ; sans choix, le modele que l'arrete du 25/02/2016 donne, art. 1,
/// I (redaction du 25/06/2024 ; atelier/reference/sources/montant-net-social/legi-arrete-20160225-bulletin/
/// LEGIARTI000049854119.xml, l. 68) : « Les informations mentionnées à l'article R. 3243-1 du code du travail sont
/// présentées selon le modèle suivant », le simplifie. Le complet n'y ajoute qu'une page annexe.
pub fn modele_de_la_compagnie(ent: &ChampsEntreprise) -> ModeleBulletin {
    match ent.modele_bulletin.dite() {
        Some(m) => *m,
        None => ModeleBulletin::Simplifie,
    }
}

/// Le style d'un titre de rubrique du modele (« COTISATIONS ET CONTRIBUTIONS SOCIALES OBLIGATOIRES », « IMPÔT SUR LE
/// REVENU »...) : en gras, rouge, sur fond rose.
fn style_section() -> Vec<Opt> {
    vec![gras(), Opt::Couleur(ROUGE), Opt::Taille(mesure!("6.8")), Opt::Fond(FOND_FAMILLE)]
}

/// Ou une ligne de cotisation se range dans le modele : son rang (l'ordre du modele), le titre du groupe qui la porte
/// (« Santé », « Retraite »), et le libelle du modele quand elle est seule sur sa ligne du modele.
#[derive(Clone, PartialEq)]
enum Rang {
    /// « Santé » : ses lignes sous le titre du groupe.
    Sante,
    /// Une ligne du modele (accidents du travail, famille, chomage, Apec, cotisations conventionnelles, CSG,
    /// prevoyance) : seule, elle prend le libelle du modele ; a plusieurs (deux tranches d'Apec, FNAS et FCAP), le
    /// libelle du modele les titre et chacune garde le sien.
    Ligne(u8, &'static str),
    /// « Retraite » : ses lignes sous le titre du groupe.
    Retraite,
    /// « Autres charges dues par l'employeur » : UNE ligne, le seul montant employeur, toutes ses contributions
    /// agregees (C. trav. R. 3243-2, al. 2 ; arrete, art. 3), la caisse des Conges Spectacles comprise.
    Autres,
    /// Une famille que le moteur ne range pas : titree par sa famille.
    Hors(droit::forme_bareme::FamilleDeCotisation),
    /// « COTISATIONS ET CONTRIBUTIONS SOCIALES FACULTATIVES ».
    Facultative(&'static str),
    /// « EXONÉRATIONS ET ALLÈGEMENTS DE COTISATIONS ».
    Allegement,
}

impl Rang {
    /// Le libelle qui titre le rang dans l'annexe du modele complet : la ligne (ou le groupe) du bulletin qui le porte.
    fn titre(&self) -> &str {
        match self {
            Rang::Sante => "Santé",
            Rang::Retraite => "Retraite",
            Rang::Ligne(_, nom) | Rang::Facultative(nom) => nom,
            Rang::Autres => AUTRES,
            Rang::Hors(famille) => famille.as_str(),
            Rang::Allegement => EXONERATIONS,
        }
    }
}

const SANTE_SECU: &str = "Sécurité Sociale Maladie Maternité Invalidité Décès";
const SANTE_COMPLEMENTAIRE: &str = "Complémentaire garanties frais de santé obligatoire";
const ATMP: &str = "Accidents du travail & maladies professionnelles";
const FAMILLE: &str = "Famille";
const CHOMAGE: &str = "Assurance chômage";
const APEC: &str = "Apec";
const AUTRES: &str = "Autres charges dues par l'employeur";
const CONVENTION: &str = "Cotisations statutaires ou prévues par la convention collective";
const CSG_DEDUCTIBLE: &str = "CSG déductible de l'impôt sur le revenu";
const CSG_NON_DEDUCTIBLE: &str = "CSG/CRDS non déductible de l'impôt sur le revenu";
const CSG_DEDUCTIBLE_REMPLACEMENT: &str = "CSG déductible de l'activité partielle";
const CSG_NON_DEDUCTIBLE_REMPLACEMENT: &str = "CSG/CRDS non déductible de l'activité partielle";
const PREVOYANCE: &str = "Prévoyance, Incapacité, Invalidité, Décès, Autres";
const OBLIGATOIRES: &str = "COTISATIONS ET CONTRIBUTIONS SOCIALES OBLIGATOIRES";
const TOTAL_OBLIGATOIRES: &str = "TOTAL DES COTISATIONS ET CONTRIBUTIONS OBLIGATOIRES";
const EXONERATIONS: &str = "EXONÉRATIONS ET ALLÈGEMENTS DE COTISATIONS";
const FACULTATIVES: &str = "COTISATIONS ET CONTRIBUTIONS SOCIALES FACULTATIVES";

/// Le rang d'une ligne de cotisation, par son identifiant (le libelle et la famille sont ceux du bareme, que le
/// bulletin ne lit plus que pour une ligne qu'il ne connait pas). Le modele range la prevoyance, obligatoire ou non,
/// sous « COTISATIONS ET CONTRIBUTIONS SOCIALES FACULTATIVES », sa seule ligne « Prévoyance, Incapacité, Invalidité,
/// Décès, Autres » (art. 1, I) ; la FAQ du BOSS, Q 18 (meme fichier que `modele_du_bulletin`, l. 192-196) : une cotisation rendue
/// obligatoire par un accord de branche, et non par la loi, est facultative.
///
/// La caisse des Conges Spectacles : dans « Autres charges dues par l'employeur », et non sur une ligne
/// a elle, que le modele ne nomme pas (`regles::LignesDuBulletin::propres_au_spectacle`). La caisse est propre au secteur, legale (C. trav. L. 3141-32 et D. 7121-40,
/// atelier/reference/sources/code-du-travail/articles-20261013.md : l'employeur du spectacle « s'affilie ») et a la seule
/// charge de l'employeur (le bareme n'a pas de taux salarial). Thalie sante des intermittents de meme (Q 11) : propre
/// au secteur, a la seule charge de l'employeur (le bareme n'a pas de taux salarial) : la cotisation au service de sante
/// au travail des intermittents (la 3097, art. 26 : « l'employeur doit obligatoirement cotiser au centre médical de la
/// Bourse » ; la 1285, art. XVIII.1 : « Thalie Santé (ex-CMB) » ; `conventions/`).
///
/// Une garantie de prevoyance de la paie (`garanties`, `engagement::calcul::garanties_de_prevoyance`) est facultative.
fn rang(l: &engagement::calcul::LigneCotisation, garanties: &[IdDeCotisation]) -> R<Rang> {
    let seule_employeur = l.taux_sal.is_none() && l.montant_sal.est_nul();
    if garanties.contains(&l.id) {
        return Ok(Rang::Facultative(PREVOYANCE));
    }
    let id = &l.id;
    match Regroupement::de_la_cotisation(id, seule_employeur)? {
        Some(Regroupement::Apec) => return Ok(Rang::Ligne(5, APEC)),
        Some(Regroupement::Autres) => return Ok(Rang::Autres),
        Some(Regroupement::Convention) => return Ok(Rang::Ligne(8, CONVENTION)),
        Some(Regroupement::Cotisation(_) | Regroupement::Total(_)) | None => {}
    }
    if seule_employeur && droit::regles::regles()?.lignes_du_bulletin.propres_au_spectacle.cotisations.contains(id) {
        return Ok(Rang::Autres);
    }
    Ok(if [cot::MALADIE, cot::REGIME_LOCAL, cot::MUTUELLE].contains(id) {
        Rang::Sante
    } else if *id == cot::ATMP {
        Rang::Ligne(1, ATMP)
    } else if [cot::VIEIL_PLAF, cot::VIEIL_DEPLAF, cot::RETRAITE_T1, cot::RETRAITE_T2, cot::CET].contains(id) {
        Rang::Retraite
    } else if *id == cot::ALLOCATIONS_FAMILIALES {
        Rang::Ligne(3, FAMILLE)
    } else if *id == cot::CHOMAGE {
        Rang::Ligne(4, CHOMAGE)
    } else if *id == cot::CSG_DED {
        Rang::Ligne(9, CSG_DEDUCTIBLE)
    } else if *id == cot::CSG_CRDS_ND {
        Rang::Ligne(10, CSG_NON_DEDUCTIBLE)
    } else if *id == cot::CSG_DED_REMPLACEMENT {
        Rang::Ligne(9, CSG_DEDUCTIBLE_REMPLACEMENT)
    } else if *id == cot::CSG_CRDS_ND_REMPLACEMENT {
        Rang::Ligne(10, CSG_NON_DEDUCTIBLE_REMPLACEMENT)
    } else if engagement::calcul::ALLEGEMENTS.contains(id) {
        Rang::Allegement
    } else {
        Rang::Hors(l.famille.clone())
    })
}

/// L'ordre du modele : santé, accidents du travail, retraite, famille, chomage, Apec, autres charges, cotisations
/// conventionnelles, CSG deductible, CSG/CRDS non deductible, (ce que le moteur ne range pas).
fn ordre(r: &Rang) -> u8 {
    match r {
        Rang::Sante => 0,
        Rang::Retraite => 2,
        Rang::Ligne(n, _) => *n,
        Rang::Autres => 6,
        Rang::Hors(_) => 11,
        Rang::Facultative(_) => 20,
        Rang::Allegement => 30,
    }
}

fn obligatoire(r: &Rang) -> bool {
    !matches!(r, Rang::Facultative(_) | Rang::Allegement)
}

/// Les lignes de cotisation d'une paie, groupees par rang dans l'ordre du modele (un tri stable : les familles que le
/// moteur ne range pas gardent leur ordre entre elles, et les lignes d'un rang celui du moteur).
fn rangees<'p>(p: &'p Paie, garanties: &[IdDeCotisation]) -> R<Vec<(Rang, Vec<&'p engagement::calcul::LigneCotisation>)>> {
    let mut rangees: Vec<(Rang, Vec<&engagement::calcul::LigneCotisation>)> = Vec::new();
    for l in &p.lignes {
        let r = rang(l, garanties)?;
        match rangees.iter_mut().find(|(x, _)| *x == r) {
            Some((_, v)) => v.push(l),
            None => rangees.push((r, vec![l])),
        }
    }
    rangees.sort_by_key(|(r, _)| ordre(r));
    Ok(rangees)
}

/// Le libelle qu'une ligne de « Santé » ou de « Retraite » prend du modele ; celles qu'il ne nomme pas (le regime
/// local d'Alsace-Moselle, la CET d'un permanent, que le moteur calcule sur T1 + T2 sans la partager entre les deux
/// tranches) gardent le leur.
fn libelle_du_modele(l: &engagement::calcul::LigneCotisation) -> String {
    const DU_MODELE: [(IdDeCotisation, &str); 6] = [
        (cot::MALADIE, SANTE_SECU),
        (cot::MUTUELLE, SANTE_COMPLEMENTAIRE),
        (cot::VIEIL_PLAF, "Sécurité Sociale Vieillesse plafonnée"),
        (cot::VIEIL_DEPLAF, "Sécurité Sociale Vieillesse déplafonnée"),
        (cot::RETRAITE_T1, "Retraite complémentaire, CEG et CET T1"),
        (cot::RETRAITE_T2, "Retraite complémentaire, CEG et CET T2"),
    ];
    match DU_MODELE.iter().find(|(id, _)| *id == l.id) {
        Some((_, libelle)) => (*libelle).to_string(),
        None => l.libelle.clone(),
    }
}

/// Un montant, que sa case ne dit pas quand il est nul.
fn montant_ou_rien(x: Montant) -> Cellule {
    if x.est_nul() {
        vide()
    } else {
        s(chiffres_en_euros(x))
    }
}

/// Un taux, s'il y en a un.
fn taux_dit(t: Option<Taux>) -> Cellule {
    so(t.map(fmt_taux))
}

/// La base d'une ligne de cotisation, dans la colonne des montants : ses euros, ou ses heures, ecrits de meme.
fn base_dite(l: &engagement::calcul::LigneCotisation) -> Cellule {
    s(base_en_texte(l))
}

fn base_en_texte(l: &engagement::calcul::LigneCotisation) -> String {
    use engagement::calcul::BaseDeCotisation;
    match l.base {
        BaseDeCotisation::Montant(m) => chiffres_en_euros(m),
        BaseDeCotisation::Heures(h) => socle::texte::chiffres_d_heures(h),
    }
}

/// La base d'une ligne, et son taux salarial et son taux employeur ; rien la ou le bareme masque base et taux.
fn base_et_taux(l: &engagement::calcul::LigneCotisation) -> R<(Cellule, Cellule, Cellule)> {
    if l.masquer_base_et_taux {
        return Ok((vide(), vide(), vide()));
    }
    Ok((base_dite(l), taux_dit(l.taux_sal), taux_dit(l.taux_pat)))
}

/// Une ligne de cotisation du bulletin : libelle, base (sauf `masquer_base_et_taux`), taux salarial, montant salarial,
/// montant employeur ; un montant nul ne s'ecrit pas.
fn ligne_cotisation(libelle: String, l: &engagement::calcul::LigneCotisation) -> R<Ligne> {
    let base = if l.masquer_base_et_taux { vide() } else { base_dite(l) };
    Ok(ligne(vec![s(libelle), base, taux_dit(l.taux_sal), montant_ou_rien(l.montant_sal), montant_ou_rien(l.montant_pat)], vec![]))
}

fn titre_groupe(titre: &str, colonnes: usize) -> Ligne {
    ligne(vec![cel(titre, colonnes)], vec![gras()])
}

/// Les lignes d'un groupe de rangs egaux, dans l'ordre du moteur.
fn lignes_du_rang(r: &Rang, lignes: &[&engagement::calcul::LigneCotisation]) -> R<Vec<Ligne>> {
    let mut out = Vec::new();
    match r {
        Rang::Sante | Rang::Retraite => {
            out.push(titre_groupe(r.titre(), COLONNES));
            for l in lignes {
                out.push(ligne_cotisation(libelle_du_modele(l), l)?);
            }
        }
        Rang::Ligne(_, nom) | Rang::Facultative(nom) => {
            if let [seule] = lignes {
                out.push(ligne_cotisation((*nom).to_string(), seule)?);
            } else {
                out.push(titre_groupe(nom, COLONNES));
                for l in lignes {
                    out.push(ligne_cotisation(l.libelle.clone(), l)?);
                }
            }
        }
        Rang::Autres => {
            let total = lignes.iter().fold(Montant::ZERO, |a, l| a + l.montant_pat);
            out.push(ligne(vec![s(AUTRES), vide(), vide(), vide(), s(chiffres_en_euros(total))], vec![]));
        }
        Rang::Hors(famille) => {
            out.push(titre_groupe(famille.as_str(), COLONNES));
            for l in lignes {
                out.push(ligne_cotisation(l.libelle.clone(), l)?);
            }
        }
        Rang::Allegement => {}
    }
    Ok(out)
}

/// Les sommes salariale et employeur des lignes des rangs que `filtre` retient.
fn somme_des_rangs(
    rangees: &[(Rang, Vec<&engagement::calcul::LigneCotisation>)],
    filtre: &dyn Fn(&Rang) -> bool,
) -> (Montant, Montant) {
    rangees.iter().filter(|(r, _)| filtre(r)).flat_map(|(_, v)| v.iter()).fold((Montant::ZERO, Montant::ZERO), |(s, e), l| {
        (s + l.montant_sal, e + l.montant_pat)
    })
}

/// Le milieu du bulletin, du brut au montant net social : le modele de l'arrete du 25/02/2016, art. 1, I.
/// - « COTISATIONS ET CONTRIBUTIONS SOCIALES OBLIGATOIRES », ses lignes dans l'ordre et sous les libelles du modele ;
///   « Autres charges dues par l'employeur » agrege les contributions que l'employeur paie seul (C. trav. R. 3243-2,
///   al. 2 ; arrete, art. 3, `legi-arrete-20160225-bulletin/LEGIARTI000047098507.xml`).
/// - « TOTAL DES COTISATIONS ET CONTRIBUTIONS OBLIGATOIRES » : salarie et employeur, AVANT les exonerations (R. 3243-1,
///   8°, a : « avant deduction des exonerations et exemptions mentionnees au 13° »).
/// - « EXONÉRATIONS ET ALLÈGEMENTS DE COTISATIONS » : les reductions qui ne sont pas deduites de chaque cotisation
///   (arrete, art. 4, `LEGIARTI000047098456.xml` : la reduction generale de L. 241-13 pour l'employeur ; la reduction
///   salariale des heures supplementaires et complementaires de L. 241-17, `engagement::heures_en_plus`).
/// - « COTISATIONS ET CONTRIBUTIONS SOCIALES FACULTATIVES » : la prevoyance.
/// Aucun montant ne change : chaque ligne de la paie s'imprime une fois, et les trois sommes refont les totaux de la
/// paie (sinon refus).
fn tableau_modele(p: &Paie, garanties: &[IdDeCotisation]) -> R<Vec<Ligne>> {
    let rangees = rangees(p, garanties)?;
    let (oblig_sal, oblig_pat) = somme_des_rangs(&rangees, &obligatoire);
    let (fac_sal, fac_pat) = somme_des_rangs(&rangees, &|r| matches!(r, Rang::Facultative(_)));
    let (all_sal, all_pat) = somme_des_rangs(&rangees, &|r| *r == Rang::Allegement);
    let (total_sal, total_pat) = (p.total_sal, p.total_pat);
    if oblig_sal + fac_sal + all_sal != total_sal || oblig_pat + fac_pat + all_pat != total_pat {
        let e = socle::texte::euros;
        return Err(socle::refus!(
            "Le bulletin ne retrouve pas les totaux de la paie : salarié {} + {} + {} pour {}, employeur {} + {} + {} \
             pour {}. Une ligne de cotisation n'a pas trouvé sa place dans le modèle.",
            e(oblig_sal), e(fac_sal), e(all_sal), e(total_sal), e(oblig_pat), e(fac_pat), e(all_pat), e(total_pat)
        ));
    }
    let mut out = vec![ligne(vec![cel(OBLIGATOIRES, COLONNES)], style_section())];
    for (r, lignes) in rangees.iter().filter(|(r, _)| obligatoire(r)) {
        out.extend(lignes_du_rang(r, lignes)?);
    }
    out.push(ligne(
        vec![cel(TOTAL_OBLIGATOIRES, 3), s(chiffres_en_euros(oblig_sal)), s(chiffres_en_euros(oblig_pat))],
        vec![gras(), filet_haut(ROUGE, mesure!("0.6"))],
    ));
    if rangees.iter().any(|(r, _)| *r == Rang::Allegement) {
        out.push(ligne(vec![cel(EXONERATIONS, 3), montant_ou_rien(all_sal), s(chiffres_en_euros(all_pat))], vec![gras()]));
    }
    if rangees.iter().any(|(r, _)| matches!(r, Rang::Facultative(_))) {
        out.push(ligne(vec![cel(FACULTATIVES, COLONNES)], style_section()));
        for (r, lignes) in rangees.iter().filter(|(r, _)| matches!(r, Rang::Facultative(_))) {
            out.extend(lignes_du_rang(r, lignes)?);
        }
    }
    Ok(out)
}

/// L'annexe du modele complet (voir `Modele`) : une page qui suit le bulletin et detaille chacune de ses lignes de
/// cotisation -- chaque ligne du bareme sous la ligne (ou le groupe) du bulletin qui la porte, avec sa base, le taux et
/// le montant de la part salariale et de la part employeur --, puis les trois totaux du bulletin, aux memes montants.
/// Elle ne dit rien que la paie ne dise : chaque ligne de la paie s'y imprime une fois.
fn blocs_annexe(p: &Paie, pile: &Pile, numero: Option<&NumeroDeBulletin>, garanties: &[IdDeCotisation]) -> R<Vec<Bloc>> {
    let sal = &p.salarie;
    // Un bulletin sans numero (un apercu) ne le dit pas.
    let bulletin = if let Some(n) = numero { format!("au bulletin n° {}", n) } else { "au bulletin".to_string() };
    let mut blocs = vec![
        para(vec![m("Détail des cotisations et contributions", true, None)], mesure!("11"), Some(ROUGE), Mesure::ZERO, Mesure::UN),
        para(
            vec![mt(format!(
                "Document annexe {} — {} — du {} au {}.\nIl détaille, sous chaque ligne du bulletin \
                 qui les regroupe, les cotisations et contributions de la paie : leur base, le taux et le montant de la \
                 part salariale et de la part employeur. Il ne remplace aucune ligne du bulletin ; les totaux sont les \
                 siens.",
                bulletin,
                nom_imprime(sal)?,
                p.engagement.periode_payee()?.debut().jj_mm_aaaa(),
                p.engagement.periode_payee()?.fin().jj_mm_aaaa(),
            ))],
            mesure!("7"),
            Some(GRIS),
            Mesure::ZERO,
            mesure!("6"),
        ),
    ];
    let th = vec![Opt::Couleur(BLANC), gras(), Opt::Taille(mesure!("6.6")), Opt::Fond(ROUGE)];
    let entete = vec![ligne(
        vec![
            cell("LIBELLÉ", 1, true, None),
            s("Base"),
            s("Taux salarié"),
            s("Salarié"),
            s("Taux employeur"),
            s("Employeur"),
        ],
        th,
    )];
    let rangees = detail_des_cotisations(p, pile, garanties)?;
    let bases = bases_dites(p, pile, &rangees)?;
    let corps = rangees
        .into_iter()
        .map(|r| match r {
            RangeeDuDetail::Partie(titre) => Ok(ligne(vec![cel(titre, COLONNES_ANNEXE)], style_section())),
            RangeeDuDetail::Groupe(titre) => Ok(titre_groupe(&titre, COLONNES_ANNEXE)),
            RangeeDuDetail::Cotisation(l) => {
                let (base, ts, tp) = base_et_taux(&l)?;
                Ok(ligne(
                    vec![
                        s(format!("{}{}{}", NBSP, NBSP, l.libelle)),
                        base,
                        ts,
                        montant_ou_rien(l.montant_sal),
                        tp,
                        montant_ou_rien(l.montant_pat),
                    ],
                    vec![],
                ))
            }
            RangeeDuDetail::Dont(c) => Ok(ligne(
                vec![
                    s(format!("{}{}{}{}{}", NBSP, NBSP, NBSP, NBSP, c.dite())),
                    vide(),
                    vide(),
                    vide(),
                    taux_dit(Some(c.taux)),
                    montant_ou_rien(c.montant),
                ],
                vec![],
            )),
            RangeeDuDetail::Total { libelle, salarie, employeur } => Ok(ligne(
                vec![cel(libelle, 3), montant_ou_rien(salarie), vide(), s(chiffres_en_euros(employeur))],
                vec![gras(), filet_haut(ROUGE, mesure!("0.6"))],
            )),
        })
        .collect::<R<Vec<Ligne>>>()?;
    blocs.push(tableau(&LARGEURS_ANNEXE, entete, corps, "#e4e4e4"));
    if !bases.is_empty() {
        // Un seul paragraphe : son titre ne reste pas seul au bas d'une page.
        blocs.push(para(vec![m("Les bases\n", true, None), mt(bases.join("\n"))], mesure!("6.6"), Some(GRIS), mesure!("6"), Mesure::ZERO));
    }
    Ok(blocs)
}

/// CE QUE SONT LES BASES DU TABLEAU DE L'ANNEXE qui ne sont pas le brut (`engagement::base_dite`) : le montant tel que le
/// tableau l'ecrit, puis ce qu'il est ; chacune une fois, dans l'ordre du tableau. Une ligne que le calcul compose hors du
/// bareme (un allegement) n'a pas de rubrique, et une ligne qui masque sa base n'en montre pas : elles n'y disent rien. Une
/// base egale au brut se reconnait sur la premiere page (une limite qu'elle n'atteint pas ne s'explique pas), et une base
/// nulle ne cotise rien : elles n'y disent rien non plus.
fn bases_dites(p: &Paie, pile: &Pile, rangees: &[RangeeDuDetail]) -> R<Vec<String>> {
    let mut dites: Vec<String> = Vec::new();
    for r in rangees {
        let RangeeDuDetail::Cotisation(l) = r else { continue };
        if l.base.est_nulle() || l.base == engagement::calcul::BaseDeCotisation::Montant(p.brut) {
            continue;
        }
        let Some(rubrique) = pile.rubrique(&l.id).filter(|_| !l.masquer_base_et_taux) else { continue };
        if let Some(quoi) = engagement::base_dite::ce_qu_est_la_base(pile, p, rubrique)? {
            let dite = format!("{} : {}.", base_en_texte(l), quoi);
            if !dites.contains(&dite) {
                dites.push(dite);
            }
        }
    }
    Ok(dites)
}

// ------------------------------------------------------------ le bulletin en clair

/// UNE RANGEE DU DETAIL DES COTISATIONS : celui de l'annexe du modele complet (`blocs_annexe`) et du bulletin en clair
/// (`en_clair`), chaque ligne du bareme sous la ligne (ou le groupe) du bulletin qui la porte (`rang`), puis les totaux du
/// bulletin, aux memes montants.
#[derive(Debug, Clone)]
pub enum RangeeDuDetail {
    /// Une partie du modele (« COTISATIONS ET CONTRIBUTIONS SOCIALES OBLIGATOIRES ») ou du bas du bulletin.
    Partie(String),
    /// La ligne, ou le groupe, du bulletin qui porte les cotisations qui suivent (« Santé », « Apec »).
    Groupe(String),
    /// Une ligne de cotisation de la paie, telle que le calcul l'a faite.
    Cotisation(engagement::calcul::LigneCotisation),
    /// Une des contributions que la ligne de cotisation qui la precede regroupe : son montant est deja dans cette ligne.
    Dont(engagement::encaissements::ContributionDeLaLigne),
    /// Un total du bulletin : sa part salariale et sa part employeur.
    Total { libelle: String, salarie: Montant, employeur: Montant },
}

/// LE DETAIL DES COTISATIONS DE LA PAIE `p` (`RangeeDuDetail`) : les obligatoires et leur total, avant les exonerations
/// (C. trav. R. 3243-1, 8°, a) ; les exonerations, puis leur total ; les facultatives (voir `tableau_modele`). Chaque ligne
/// de la paie y est une fois, suivie des contributions qu'elle regroupe. `pile` : la pile de la paie.
pub fn detail_des_cotisations(p: &Paie, pile: &Pile, garanties: &[IdDeCotisation]) -> R<Vec<RangeeDuDetail>> {
    let rangees = rangees(p, garanties)?;
    let lignes = |lignes: &[&engagement::calcul::LigneCotisation]| -> R<Vec<RangeeDuDetail>> {
        let mut out = Vec::new();
        for l in lignes {
            out.push(RangeeDuDetail::Cotisation((*l).clone()));
            out.extend(engagement::encaissements::contributions_de_la_ligne(pile, l)?.into_iter().map(RangeeDuDetail::Dont));
        }
        Ok(out)
    };
    let total = |libelle: &str, (salarie, employeur): (Montant, Montant)| RangeeDuDetail::Total { libelle: libelle.to_string(), salarie, employeur };
    let mut out = vec![RangeeDuDetail::Partie(OBLIGATOIRES.to_string())];
    for (r, l) in rangees.iter().filter(|(r, _)| obligatoire(r)) {
        out.push(RangeeDuDetail::Groupe(r.titre().to_string()));
        out.extend(lignes(l)?);
    }
    out.push(total(TOTAL_OBLIGATOIRES, somme_des_rangs(&rangees, &obligatoire)));
    // Les exonerations n'ont pas de titre : la ligne du bulletin qui les porte est leur total, qui les suit.
    for (_, l) in rangees.iter().filter(|(r, _)| *r == Rang::Allegement) {
        out.extend(lignes(l)?);
        out.push(total(EXONERATIONS, somme_des_rangs(&rangees, &|r| *r == Rang::Allegement)));
    }
    if rangees.iter().any(|(r, _)| matches!(r, Rang::Facultative(_))) {
        out.push(RangeeDuDetail::Partie(FACULTATIVES.to_string()));
        for (r, l) in rangees.iter().filter(|(r, _)| matches!(r, Rang::Facultative(_))) {
            out.push(RangeeDuDetail::Groupe(r.titre().to_string()));
            out.extend(lignes(l)?);
        }
    }
    Ok(out)
}

/// L'IMPOT SUR LE REVENU D'UN BULLETIN EN CLAIR : le libelle de sa ligne, sa base et son taux (aucun pour la retenue d'un
/// salarie domicilie hors de France, CGI 182 A et 182 A bis), et ce que la paie retient.
#[derive(Debug, Clone)]
pub struct ImpotDuBulletin {
    pub libelle: &'static str,
    pub base: Option<Montant>,
    pub taux: Option<droit::pas::TauxDePas>,
    pub montant: Montant,
}

impl ImpotDuBulletin {
    /// L'impot du versement `pas` d'une paie validee, tel que le bulletin l'imprime (`lignes_pas_tableau`).
    pub fn du_versement(pas: &Versement) -> ImpotDuBulletin {
        match pas.retenue_non_resident {
            Some(_) => ImpotDuBulletin { libelle: IMPOT_NON_RESIDENT, base: None, taux: None, montant: pas.impot_retenu() },
            None => ImpotDuBulletin { libelle: IMPOT_PRELEVE, base: Some(pas.montant_soumis), taux: Some(pas.taux), montant: pas.prelevement },
        }
    }

    /// Le prelevement au taux `taux` sur le montant soumis `base` (`engagement::etats::pas_au_taux_imprime`).
    pub fn au_taux(taux: droit::pas::TauxDePas, (base, montant): (Montant, Montant)) -> ImpotDuBulletin {
        ImpotDuBulletin { libelle: IMPOT_PRELEVE, base: Some(base), taux: Some(taux), montant }
    }
}

/// De quoi se composent le montant net social (CSS R. 844-1, II) et le net imposable (norme DSN 2026.1, § 2.3.2), comme le
/// calcul les fait (`calcul::net`).
const COMPOSE_LE_NET_SOCIAL: &str = "Tout ce qui paie le travail, moins les cotisations du salarié, avant l'impôt et sans les remboursements de frais. C'est le montant à déclarer pour le RSA et la prime d'activité.";
const COMPOSE_LE_NET_IMPOSABLE: &str = "Le brut moins les cotisations du salarié, plus la CSG et la CRDS non déductibles et ce que l'employeur paie pour la complémentaire santé, moins ce que la loi exonère d'impôt (les heures en plus, l'apprentissage). L'impôt se calcule dessus.";

const IMPOT_PRELEVE: &str = "IMPÔT SUR LE REVENU PRÉLEVÉ À LA SOURCE";
const IMPOT_NON_RESIDENT: &str = "IMPÔT SUR LE REVENU RETENU À LA SOURCE (NON-RÉSIDENT)";

/// CE QU'EST UN MONTANT DU BULLETIN EN CLAIR : un montant du salarie que le modele met en valeur (le brut, les nets :
/// arrete du 25/02/2016, art. 1, VI), un qu'il dit seulement (le net imposable), ou ce que l'employeur verse en tout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SorteDeMontantDuBulletin {
    MisEnValeur,
    Dit,
    VerseParLEmployeur,
}

/// UNE RANGEE DU BULLETIN EN CLAIR (`en_clair`).
///
/// Bulletin en clair d'une paie : que montrent la boîte d'un bulletin et le simulateur,
/// `routes::documents::bulletin_en_clair`) : une rangée (une ligne de rémunération, un remboursement, une rangée du
/// détail des cotisations, un montant du bulletin, l'impôt) ; ce qu'est un montant (mis en valeur, seulement dit, versé
/// par l'employeur) ; l'impôt sur le revenu, sa ligne, sa base, son taux et ce qu'il retient ;
/// `SorteDeMontantDuBulletin` ; `ImpotDuBulletin`.
#[derive(Debug, Clone)]
pub enum RangeeDuBulletin {
    /// Une rangee du detail des cotisations, ou un titre du bas du bulletin.
    Detail(RangeeDuDetail),
    /// Une ligne de remuneration, un remboursement, un avantage en nature qui se deduit : sa designation et son montant.
    Versement { designation: String, montant: Montant },
    /// Un montant du bulletin (le brut, un net, le total verse par l'employeur), ce qu'il est (`SorteDeMontantDuBulletin`),
    /// et de quoi il se compose, quand son nom ne le dit pas.
    Montant { libelle: String, montant: Montant, sorte: SorteDeMontantDuBulletin, compose: Option<&'static str> },
    /// L'impot sur le revenu.
    Impot(ImpotDuBulletin),
    /// Une ligne de cotisation d'un rappel de salaire verse avec la paie (`engagement::rappel::RappelCotise`), sous le
    /// mois qu'il corrige.
    Rappel(engagement::calcul::LigneCotisation),
}

/// LE BULLETIN EN CLAIR DE LA PAIE `p`, du haut en bas : ses lignes de remuneration et son brut, le detail de ses
/// cotisations (`detail_des_cotisations`, ligne par ligne, et non regroupe comme le modele), ses rappels, puis le bas du
/// bulletin aux libelles et montants qu'il imprime (`blocs_un`) : le net social, les remboursements et deductions, le net
/// avant impot, le net imposable, l'impot (`impot` ; aucun : la paie se dit avant l'impot) et le net a payer, le total
/// verse par l'employeur. La boite d'un bulletin et le simulateur le montrent.
pub fn en_clair(ctx: &Contexte, p: &Paie, impot: Option<ImpotDuBulletin>) -> R<Vec<RangeeDuBulletin>> {
    let garanties = engagement::calcul::garanties_de_prevoyance(ctx, p)?;
    let rembourse = remboursements(ctx, p)?;
    let nature = en_nature(ctx, p)?;
    let sans_taux = sans_taux(ctx, p)?;
    let montant = |libelle: &str, montant: Montant, sorte: SorteDeMontantDuBulletin| RangeeDuBulletin::Montant { libelle: libelle.to_string(), montant, sorte, compose: None };
    let compose = |libelle: &str, montant: Montant, sorte: SorteDeMontantDuBulletin, de: &'static str| RangeeDuBulletin::Montant { libelle: libelle.to_string(), montant, sorte, compose: Some(de) };
    let partie = |titre: &str| RangeeDuBulletin::Detail(RangeeDuDetail::Partie(titre.to_string()));
    let mut out = Vec::new();
    for (i, l) in p.remuneration.iter().enumerate().filter(|(i, _)| !rembourse.contains(i)) {
        out.push(RangeeDuBulletin::Versement { designation: designation_au_bulletin(l, sans_taux.contains(&i)), montant: l.montant });
    }
    out.push(montant("MONTANT BRUT", p.brut, SorteDeMontantDuBulletin::MisEnValeur));
    let pile = engagement::calcul::pile_de_la_paie(ctx, p)?;
    out.extend(detail_des_cotisations(p, &pile, &garanties)?.into_iter().map(RangeeDuBulletin::Detail));
    for r in &p.rappels {
        out.push(RangeeDuBulletin::Detail(RangeeDuDetail::Groupe(format!("Au titre {}", socle::texte::de(&r.mois_rappele.libelle(Graphie::Accentuee))))));
        for l in &r.remuneration {
            out.push(RangeeDuBulletin::Versement { designation: l.designation(), montant: l.montant });
        }
        out.extend(r.lignes.iter().cloned().map(RangeeDuBulletin::Rappel));
    }
    let des_rappels = |f: fn(&engagement::rappel::RappelCotise) -> Montant| p.rappels.iter().map(f).sum::<Montant>();
    out.push(compose("MONTANT NET SOCIAL", p.net_social + des_rappels(|r| r.net_social), SorteDeMontantDuBulletin::MisEnValeur, COMPOSE_LE_NET_SOCIAL));
    if !rembourse.is_empty() || !nature.is_empty() {
        out.push(partie("REMBOURSEMENTS ET DÉDUCTIONS DIVERSES"));
        for i in &rembourse {
            out.push(RangeeDuBulletin::Versement { designation: designation_au_bulletin(&p.remuneration[*i], sans_taux.contains(i)), montant: p.remuneration[*i].montant });
        }
        // L'avantage en nature, deja dans le brut (ou, sous la franchise d'un stagiaire, dans ses lignes), se deduit : le salarie l'a recu en nature.
        for i in &nature {
            let l = &p.remuneration[*i];
            out.push(RangeeDuBulletin::Versement { designation: l.designation(), montant: -l.montant });
        }
    }
    let net_a_payer = p.net_a_payer + des_rappels(|r| r.net_a_payer);
    out.push(montant("MONTANT NET À PAYER AVANT IMPÔT SUR LE REVENU", net_a_payer, SorteDeMontantDuBulletin::MisEnValeur));
    out.push(partie("IMPÔT SUR LE REVENU"));
    out.push(compose("Montant net imposable", p.net_imposable + des_rappels(|r| r.net_imposable), SorteDeMontantDuBulletin::Dit, COMPOSE_LE_NET_IMPOSABLE));
    if let Some(i) = impot {
        let retenu = i.montant;
        out.push(RangeeDuBulletin::Impot(i));
        out.push(montant("MONTANT NET À PAYER (en Euros)", net_a_payer - retenu, SorteDeMontantDuBulletin::MisEnValeur));
    }
    out.push(montant("TOTAL VERSÉ PAR L'EMPLOYEUR", p.cout_employeur + des_rappels(|r| r.cout_employeur), SorteDeMontantDuBulletin::VerseParLEmployeur));
    Ok(out)
}

// ------------------------------------------------------------ un bulletin

/// Les arguments des blocs d'un bulletin : ce que le bulletin dit en plus d'elle.
pub struct Jeu<'a> {
    pub paie: &'a Paie,
    /// Le numero du bulletin (`N/AAAA`), tel que l'engagement le porte (`engagement::numeros`) ou que le depart le
    /// reserve : il se donne a cote de la paie, qui ne se copie pas sous un autre numero.
    pub numero: Option<&'a NumeroDeBulletin>,
    pub colonnes: Option<&'a [Colonne]>,
    pub conges: Option<&'a CompteurConges>,
    pub pas: &'a Versement,
    pub rectificatif: Option<&'a Rectificatif>,
    /// Les indices, dans `paie.remuneration`, des lignes hors assiette qui ne sont pas un revenu (remboursements de
    /// frais, acompte : `HorsAssiette::Frais` et `Mouvement`) : elles s'impriment sous « REMBOURSEMENTS ET DEDUCTIONS
    /// DIVERSES », entre le montant net social et le net a payer avant impot (arrete du 25/02/2016, art. 1, I ; BOSS,
    /// montant net social, Q 39). Vide : toutes les lignes sont au-dessus du brut.
    pub remboursements: Vec<usize>,
    /// Les indices, dans `paie.remuneration`, des avantages en nature : comptes dans le brut, recus en nature, ils
    /// s'impriment aussi en deduction sous « REMBOURSEMENTS ET DEDUCTIONS DIVERSES », pour qu'on passe du montant net
    /// social au net a payer avant impot, qui ne les compte pas (R. 3243-1, 9°, `engagement::calcul`). C. trav. R.
    /// 3243-1, 8° b) demande « La nature et le montant des versements et retenues autres que
    /// celles mentionnées au a effectués sur la période », et le modele de l'arrete du 25/02/2016 (art. 1, I) place cette
    /// section entre ces deux nets, sans nommer l'avantage en nature.
    pub en_nature: Vec<usize>,
    /// La pile de bareme de la paie (`engagement::calcul::pile_de_la_paie`) : l'annexe y lit les contributions qu'une ligne
    /// regroupe.
    pub pile: std::sync::Arc<Pile>,
    /// Les garanties de prevoyance de la paie (`engagement::calcul::garanties_de_prevoyance`) : leurs lignes sont
    /// facultatives.
    pub prevoyance: Vec<IdDeCotisation>,
    /// Ce que les mentions de l'engagement font dire au bulletin, en nombre du mois (`mentions`) : le libelle de sa
    /// rubrique et sa quantite, quand le texte qui fonde la rubrique veut que le bulletin la dise (sa `source`).
    pub mentions: Vec<String>,
    /// Les indices, dans `paie.remuneration`, des lignes que le calcul pose d'un montant dans une rubrique en pourcentage
    /// qui ne se saisit pas (`sans_taux`) : elles s'impriment par leur nature et leur montant, sans taux (`ligne_au_bulletin`).
    pub sans_taux: Vec<usize>,
}

/// CE QUE LES MENTIONS DE LA PAIE `p` FONT DIRE AU BULLETIN (`Jeu::mentions`), chacune sous le libelle de sa rubrique lu
/// au jour ou le calcul a lu celui des autres lignes (`ctx.lue_au`, `engagement::calcul::ligne_brut`) : une par rubrique,
/// ses quantites du mois ajoutees.
pub fn mentions(ctx: &Contexte, p: &Paie) -> R<Vec<String>> {
    // Une mention d'une paie calculee dit toujours sa quantite (`engagement::lignes_dites`).
    let mut par_rubrique: Vec<(droit::catalogue::CodeDeRubrique, engagement::ligne::QuantiteDeLigne)> = Vec::new();
    for m in &p.engagement.mentions {
        let q = m.quantite.ok_or_else(|| socle::fichiers::absent("quantite"))?;
        match par_rubrique.iter_mut().find(|(c, _)| *c == m.rubrique) {
            Some((_, total)) => *total = total.plus(q).ok_or_else(|| socle::refus!(socle::du_logiciel!("La mention « {} » dit deux unités."), m.rubrique))?,
            None => par_rubrique.push((m.rubrique.clone(), q)),
        }
    }
    let mut out = Vec::new();
    for (code, q) in par_rubrique {
        let r = ctx.lu.catalogues()?.rubrique(&code, &ctx.lue_au)?;
        out.push(engagement::ligne::Mention::dite(&r.libelle, q));
    }
    Ok(out)
}

/// Les blocs d'UN bulletin.
fn blocs_un(j: &Jeu, ent: &ChampsEntreprise, logo: bool) -> R<Vec<Bloc>> {
    let p = j.paie;
    let (sal, e, sp) = (&p.salarie, &p.engagement, &p.spectacle);
    let conv = convention_du_contrat(ent, sp.as_ref(), sal, sal.metier_de_la_paie()?.as_ref(), &e.fin_mois())?;
    let n = COLONNES;
    let nat = e.nat()?;
    let permanent = nat.mensuelle();
    let tiret = format!("{}—{}", NBSP, NBSP);
    let barre = format!(" {}|{} ", NBSP, NBSP);

    // L'adresse et la commune lisibles de la compagnie, sinon celles de sa fiche, qu'elle doit dire.
    let nom_affichage = ent.nom_affichage.ecrite(&ent, droit::fiche::CaseEntreprise::NomAffichage)?;
    let adresse_civile = ent.adresse.ecrite(&ent, droit::fiche::CaseEntreprise::Adresse)?;
    let adresse = match ent.adresse_affichage.portee() {
        Some(a) => a,
        None => adresse_civile,
    };
    let code_postal = ent.code_postal.ecrite(&ent, droit::fiche::CaseEntreprise::CodePostal)?;
    let commune_civile = ent.commune.ecrite(&ent, droit::fiche::CaseEntreprise::Commune)?;
    let commune = match ent.commune_affichage.portee() {
        Some(c) => c,
        None => commune_civile,
    };
    let licence = ent.licence_spectacle.ecrite(&ent, droit::fiche::CaseEntreprise::LicenceSpectacle)?;
    // « Le nom et l'adresse de l'employeur ainsi que, le cas echeant, la designation de l'etablissement dont depend le
    // salarie » et l'activite « de l'etablissement d'emploi » (code du travail, R. 3243-1, 1° et 2°,
    // `atelier/reference/sources/code-du-travail/xml/R3243-1.xml`) : l'en-tete dit l'employeur, le cadre EMPLOYEUR
    // l'etablissement du contrat, celui sous lequel la DSN le declare (`droit::bareme::entreprise_du_salarie`).
    let vue = droit::bareme::entreprise_du_salarie(ent, sal)?;
    let (siret, naf) = (vue.siret.ecrite(&vue, droit::fiche::CaseEntreprise::Siret)?, vue.naf.ecrite(&vue, droit::fiche::CaseEntreprise::Naf)?);
    let etablissement = vue.nic.dite().and_then(|n| ent.etablissement(n)).map(|l| {
        // La forme lisible, sinon la forme civile ; ce que l'etablissement ne dit pas ne s'imprime pas.
        let ou = |usage: &Option<String>, civil: &Option<String>| usage.remplie().or(civil.portee()).map(str::to_string);
        let complement = l.complement_adresse_affichage.remplie().or(l.complement_adresse.remplie());
        let adresse = ou(&l.adresse_affichage, &l.adresse.en_texte()).map(|a| droit::fiche::avec_complement(a, complement));
        let lieu = [adresse, l.code_postal.en_texte(), ou(&l.commune_affichage, &l.commune.en_texte())]
            .into_iter()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        match l.libelle.portee().filter(|n| !n.trim().is_empty()) {
            Some(nom) => format!("{}, {}", nom, lieu),
            None => lieu,
        }
    });
    let (siret_siege, naf_siege) = (ent.siret.ecrite(&ent, droit::fiche::CaseEntreprise::Siret)?, ent.naf.ecrite(&ent, droit::fiche::CaseEntreprise::Naf)?);
    let mut blocs = vec![
        para(vec![m(nom_affichage, true, None)], mesure!("13"), Some(ARDOISE), Mesure::ZERO, Mesure::ZERO),
        para(
            vec![mt(format!(
                "{} — {} {}\nSiret {} {}·{} APE {} {}·{} Licence {}",
                adresse, code_postal, commune, siret_siege, NBSP, NBSP, naf_siege, NBSP, NBSP, licence
            ))],
            mesure!("6.6"),
            Some(GRIS),
            Mesure::ZERO,
            Mesure::ZERO,
        ),
    ];
    let titre_rectif = if j.rectificatif.is_some() { " — RECTIFICATIF" } else { "" };
    // Un bulletin sans numero est un apercu (`apercu-du-bulletin`) : il le dit la ou il porterait son numero.
    let titre = if let Some(n) = j.numero { format!("Bulletin de paie n° {}{}", n, titre_rectif) } else { format!("Bulletin de paie — aperçu{}", titre_rectif) };
    blocs.push(para(
        vec![m(
            titre,
            true,
            None,
        )],
        mesure!("11"),
        Some(ROUGE),
        mesure!("8"),
        Mesure::UN,
    ));
    if let Some(r) = j.rectificatif {
        let suite = match &r.ecart {
            None => ", qu'il remplace.".to_string(),
            Some(ecart) => format!(" : il en porte l'écart, versé avec la paie {}.", socle::texte::de(&ecart.mois_versement.libelle(Graphie::Accentuee))),
        };
        blocs.push(para(
            vec![m(format!("Rectifie le bulletin n° {} {}", r.rectifie, socle::texte::de(&r.mois_origine.libelle(Graphie::Accentuee))), true, None), mt(suite)],
            mesure!("7"),
            Some(GRIS),
            Mesure::ZERO,
            mesure!("5"),
        ));
    }
    // A cote du logo, la tete se plie dans la largeur qu'il lui laisse.
    if logo {
        let tete = std::mem::take(&mut blocs);
        blocs.push(Bloc::Colonnes(f::Colonnes {
            filet_haut: None,
            espace_avant: Mesure::ZERO,
            marge_interne_haut: Mesure::ZERO,
            colonnes: vec![f::Colonne { largeur: PART_DE_LA_TETE, blocs: Some(tete) }, f::Colonne { largeur: Mesure::UN - PART_DE_LA_TETE, blocs: None }],
        }));
    }
    let k = |t: &str| m(t, false, Some(GRIS_CLAIR));
    let sous_titre;
    let ligne_caisse;
    let travail;
    if nat.stage() {
        sous_titre = "Convention de stage : gratification des heures de présence".to_string();
        ligne_caisse = Vec::new();
        travail = vec![m("Heures de présence :", true, None), mt(format!(" {} h", socle::texte::virgule(socle::grandeurs::sans_zero(p.heures_travaillees))))];
    } else if permanent {
        sous_titre = format!(
            "Durée contractuelle : {} h par mois {} durée de référence de l'entreprise : {} h",
            e.quotite()?.dite(),
            tiret,
            match e.quotite_reference()? {
                Some(q) => q.dite(),
                None => return Err(socle::refus!("nombre de jours absent")),
            }
        );
        ligne_caisse = Vec::new();
        travail = vec![m("Durée du travail :", true, None), mt(format!(" {} h", e.quotite()?.dite()))];
    } else {
        let spectacle = sp.as_ref().ok_or_else(|| socle::fichiers::absent("spectacle"))?;
        sous_titre = format!(
            "Numéro d'objet : {} {} Spectacle : {}",
            spectacle.numero_objet.ecrite(spectacle, droit::fiche::CaseSpectacle::NumeroObjet)?,
            tiret,
            spectacle.titre.ecrite(spectacle, droit::fiche::CaseSpectacle::Titre)?
        );
        ligne_caisse = vec![
            k("N° Congés Spectacles :"),
            // « N'en a pas » s'imprime comme l'absence de numero.
            mt(format!(" {}\n", match sal.num_conges_spectacles.dite().and_then(droit::fiche::NumeroCongesSpectacles::numero) { Some(n) => n, None => "-" })),
        ];
        let dates: Vec<String> = e.dates_travail.iter().map(Jour::jj_mm_aaaa).collect();
        travail = vec![m("Dates travaillées :", true, None), mt(format!(" {}", dates.join(", ")))];
    }
    blocs.push(para(vec![mt(sous_titre)], mesure!("7"), Some(GRIS), Mesure::ZERO, mesure!("5")));

    // Le cadre d'identite : un tableau d'une ligne, deux cellules a filet.
    let nir_affiche = match sal.nir.remplie() {
        Some(n) => format!("{}{}", n, sal.nir_cle.exigee(&sal, droit::fiche::CaseSalarie::NirCle)?),
        None => "en cours d'immatriculation".to_string(),
    };
    // En France, le code postal et la commune ; a l'etranger, le code de distribution, la localite et le pays.
    let adresse = sal.adresse.ecrite(&sal, droit::fiche::CaseSalarie::Adresse).map(str::to_string)?;
    let (code, ville) = sal.ville_de_residence(sal.commune.portee())?;
    let mut salarie = vec![
        m(nom_imprime(sal)?, true, None),
        mt(format!("\n{}\n{}\n\n", adresse, [code, ville].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "))),
        k("N° Sécurité sociale :"),
        mt(format!(" {}\n", nir_affiche)),
        k("Date de naissance :"),
        mt(format!(" {}\n", sal.date_naissance.exigee(&sal, droit::fiche::CaseSalarie::DateNaissance)?.jj_mm_aaaa())),
        k("Emploi :"),
        mt(format!(" {}\n", emploi_imprime(e, sal)?)),
    ];
    if let Some(c) = classification(Some(&conv.0), ent.annexe_convention.dite().copied(), sal, e)? {
        salarie.push(k("Classification :"));
        salarie.push(mt(format!(" {}\n", c)));
    }
    salarie.extend(ligne_caisse);
    // LA DEDUCTION FORFAITAIRE SPECIFIQUE que la paie a appliquee : le taux de l'annee de sa categorie (arrete du
    // 4 septembre 2025, art. 9, II : 16 % en 2026 pour la categorie 20 %, 18 % pour la 25 %), et ce qu'elle a retire,
    // apres le plafond annuel et l'assiette minimum (`engagement::calcul::abattement_dfs` ;
    // `atelier/reference/sources/dfs/LISEZ-MOI.md`).
    salarie.push(k("Abattement :"));
    salarie.push(mt(match &p.deduction_forfaitaire {
        Some(d) => format!(
            " {} % (catégorie {} %, taux de l'année) — {} déduits",
            socle::texte::virgule(d.taux),
            d.categorie,
            euros(d.montant)
        ),
        None => " 0 %".to_string(),
    }));
    // LA PREVOYANCE REINTEGREE (`calcul::Contenu::prevoyance_reintegree`) : la part patronale de prevoyance et de mutuelle
    // au-dela de la limite d'exclusion de l'annee (CSS D. 242-1 ; BOSS, protection sociale complementaire, § 120 et 170)
    // entre dans les bases des cotisations sans etre versee : c'est elle qui ecarte les bases du « MONTANT BRUT ». Une
    // paie sans excedent n'en dit rien ; un excedent negatif (la limite de l'annee remonte, et la paie rend ce que l'annee
    // avait reintegre de trop) se dit pour ce qu'il fait : retire des bases.
    if !p.prevoyance_reintegree.est_nul() {
        salarie.push(mt("\n"));
        salarie.push(k("Prévoyance réintégrée :"));
        let r = p.prevoyance_reintegree;
        salarie.push(mt(match r > socle::grandeurs::Montant::ZERO {
            true => format!(" {} ajoutés aux bases", euros(r)),
            false => format!(" {} rendus, retirés des bases", euros(socle::grandeurs::Montant::ZERO - r)),
        }));
    }
    let mut employeur = vec![m("EMPLOYEUR", true, None), mt("\n\n")];
    if let Some(e) = &etablissement {
        employeur.push(k("Établissement :"));
        employeur.push(mt(format!(" {}\n", e)));
    }
    employeur.extend([
        k("N° Siret :"),
        mt(format!(" {}\n", siret)),
        k("NAF (APE) :"),
        mt(format!(" {}\n", naf)),
        k("Urssaf :"),
        mt(format!(
            " {}\n",
            ent.urssaf_compte.ecrite(&ent, droit::fiche::CaseEntreprise::UrssafCompte)?
        )),
        k("Conv. collective :"),
        mt(format!(" IDCC {} - {}\n", conv.0, conv.1)),
        k("Licence spec. :"),
        mt(format!(" {}", licence)),
    ]);
    let moitie = || f::ColonneTableau { largeur: mesure!("0.5"), alignement: f::Alignement::Gauche };
    blocs.push(Bloc::Tableau(f::Tableau {
        colonnes: vec![moitie(), moitie()],
        entete: None,
        lignes: Some(vec![ligne(vec![cm(salarie, None), cm(employeur, None)], vec![])]),
        taille: Some(mesure!("7")),
        couleur: None,
        interligne: Some(mesure!("1.27")),
        marge_cellule: marge_cellule(),
        filet_lignes: None,
        filets_cellules: Some(filet("#dddddd", mesure!("0.5"))),
        espace_avant: Mesure::ZERO,
        espace_apres: Mesure::ZERO,
    }));

    let contrat_long = if permanent {
        let mut long = format!(" ({} depuis le {}", nat.libelle, e.contrat().debut().jj_mm_aaaa());
        if let Some(f) = e.contrat().fin() {
            long.push_str(&format!(", jusqu'au {}", f.jj_mm_aaaa()));
        }
        long.push(')');
        long
    } else if e.fini_avant_son_mois() || e.place_du_mois()? != engagement::PlaceDuMois::Seul {
        // Un contrat sur plusieurs mois, ou fini avant le mois du bulletin (un versement de rappels) : ses dates.
        let contrat = e.contrat().fermee().ok_or_else(|| socle::refus!("Le contrat qui court sur plusieurs mois depuis le {} n'a pas de date de fin.", e.contrat().debut().jj_mm_aaaa()))?;
        format!(" (contrat du {} au {})", contrat.debut().jj_mm_aaaa(), contrat.fin().jj_mm_aaaa())
    } else {
        String::new()
    };
    let mut periode = vec![
        m("Période :", true, None),
        mt(format!(
            " du {} au {}{} {} ",
            e.periode_payee()?.debut().jj_mm_aaaa(),
            e.periode_payee()?.fin().jj_mm_aaaa(),
            contrat_long,
            tiret
        )),
    ];
    periode.extend(travail);
    for m in &j.mentions {
        periode.push(mt(format!(" {} {}", tiret, m)));
    }
    blocs.push(para(periode, mesure!("7"), Some(GRIS), mesure!("5"), mesure!("5")));

    // Le tableau : le modele de l'arrete du 25/02/2016, art. 1, I (redaction du 25/06/2024, seul modele depuis le
    // 01/01/2026 ; atelier/reference/sources/montant-net-social/legi-arrete-20160225-bulletin/LEGIARTI000049854119.xml),
    // ses colonnes (Base, Taux, Salarié, Employeur), ses libelles, son ordre et ses regroupements : voir `tableau_modele`.
    let th = || {
        vec![Opt::Couleur(BLANC), gras(), Opt::Taille(mesure!("6.6")), Opt::Fond(ROUGE)]
    };
    let entete =
        vec![ligne(vec![cell("LIBELLÉ", 1, true, None), s("Base"), s("Taux"), s("Salarié"), s("Employeur")], th())];
    let mut corps = Vec::new();
    let rem: Vec<usize> = (0..p.remuneration.len()).filter(|i| !j.remboursements.contains(i)).collect();
    // « MONTANT BRUT » (art. 1, I ; VI : mis en valeur).
    if rem.len() <= 1 {
        let titre = match rem.first() {
            Some(i) => ligne_au_bulletin(j, *i),
            None => "SALAIRE".to_string(),
        };
        corps.push(ligne(
            vec![s(format!("{} — MONTANT BRUT", titre)), s(chiffres_en_euros(p.brut))],
            vec![gras(), Opt::Fond(FOND_BRUT)],
        ));
    } else {
        for i in &rem {
            corps.push(ligne(
                vec![s(ligne_au_bulletin(j, *i)), s(chiffres_en_euros(p.remuneration[*i].montant))],
                vec![],
            ));
        }
        corps.push(ligne(vec![s("MONTANT BRUT"), s(chiffres_en_euros(p.brut))], vec![gras(), Opt::Fond(FOND_BRUT)]));
    }
    corps.extend(tableau_modele(p, &j.prevoyance)?);
    // LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE (`engagement::rappel::RappelCotise`) : chacun au titre du mois qu'il
    // corrige, ses lignes de remuneration puis ses cotisations, celles de ce mois (guide Urssaf des regularisations v5.2,
    // § 3.1, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 651-654) ; les
    // nets du bas du tableau les comptent.
    for r in &p.rappels {
        corps.push(titre_groupe(&format!("Au titre {}", socle::texte::de(&r.mois_rappele.libelle(socle::mois::Graphie::Accentuee))), n));
        for l in &r.remuneration {
            corps.push(ligne(vec![s(l.designation()), s(chiffres_en_euros(l.montant))], vec![]));
        }
        for l in &r.lignes {
            corps.push(ligne_cotisation(libelle_du_modele(l), l)?);
        }
    }
    let des_rappels = |f: fn(&engagement::rappel::RappelCotise) -> Montant| p.rappels.iter().map(f).sum::<Montant>();
    // Le bas du tableau : « MONTANT NET SOCIAL », puis « REMBOURSEMENTS ET DÉDUCTIONS DIVERSES », puis
    // « MONTANT NET À PAYER AVANT IMPÔT SUR LE REVENU », puis « IMPÔT SUR LE REVENU » (« Montant net imposable »,
    // « IMPÔT SUR LE REVENU PRÉLEVÉ À LA SOURCE ») et « MONTANT NET À PAYER (en Euros) », enfin « TOTAL VERSÉ PAR
    // L'EMPLOYEUR » ; deux nets egaux ne partagent pas une ligne (la derogation de l'arrete du 31/01/2023 a pris fin
    // au 01/01/2026). Les libelles sont ceux du modele de l'arrete du 25/02/2016, art. 1, I
    // (`legi-arrete-20160225-bulletin/LEGIARTI000049854119.xml`), ecrits avec les accents du francais, capitales comprises.
    corps.push(ligne_net("MONTANT NET SOCIAL", p.net_social + des_rappels(|r| r.net_social), n));
    if !j.remboursements.is_empty() || !j.en_nature.is_empty() {
        corps.push(ligne(vec![cel("REMBOURSEMENTS ET DÉDUCTIONS DIVERSES", n)], style_section()));
        for i in &j.remboursements {
            corps.push(ligne(vec![s(ligne_au_bulletin(j, *i)), s(chiffres_en_euros(p.remuneration[*i].montant))], vec![]));
        }
        // L'avantage en nature, deja dans le brut (ou, sous la franchise d'un stagiaire, dans ses lignes), se deduit : le salarie l'a recu en nature.
        for i in &j.en_nature {
            let l = &p.remuneration[*i];
            corps.push(ligne(vec![s(l.designation()), s(chiffres_en_euros(-l.montant))], vec![]));
        }
    }
    let net_a_payer = p.net_a_payer + des_rappels(|r| r.net_a_payer);
    corps.push(ligne_net("MONTANT NET À PAYER AVANT IMPÔT SUR LE REVENU", net_a_payer, n));
    corps.push(ligne(vec![s("IMPÔT SUR LE REVENU"), s("Base"), s("Taux"), s("Salarié")], style_section()));
    corps.push(ligne(vec![cel("Montant net imposable", 3), s(chiffres_en_euros(p.net_imposable + des_rappels(|r| r.net_imposable)))], vec![]));
    match j.rectificatif.and_then(|r| r.ecart.as_ref()) {
        Some(ecart) => corps.extend(rectificatif_lignes(ecart, n)?),
        None => corps.extend(lignes_pas_tableau(p, j.pas, n)?),
    }
    // « TOTAL VERSÉ PAR L'EMPLOYEUR » (art. 1, I ; C. trav. R. 3243-1, 14° : le brut et les cotisations patronales,
    // exonerations deduites) : le cout employeur de la paie, imprime au pied du bulletin
    // (« Coût total employeur »).
    corps.push(ligne(
        vec![cel("TOTAL VERSÉ PAR L'EMPLOYEUR", n - 1), s(chiffres_en_euros(p.cout_employeur + des_rappels(|r| r.cout_employeur)))],
        vec![gras(), filet_haut(ROUGE, mesure!("0.6"))],
    ));
    // Les montants ne se coupent pas : les largeurs de colonnes le permettent.
    blocs.push(tableau(&LARGEURS, entete, corps, "#e4e4e4"));

    let cumul = if permanent {
        j.conges.map(tableau_conges)
    } else {
        j.colonnes.filter(|c| !c.is_empty()).map(tableau_des_cumuls)
    };
    blocs.extend(cumul);
    let date_paiement = e.date_du_versement()?;
    // Un contrat sans numero (un apercu avant la validation) ne le dit pas.
    let contrat = if let Some(n) = e.numero.as_ref() { format!("Contrat n° {} — {}", n, nat.libelle) } else { format!("Contrat — {}", nat.libelle) };
    // Une paie sans réduction générale n'en dit aucun SMIC.
    let smic_rg = match smic_de_la_reduction(p) {
        Some(s) => format!("SMIC retenu pour la réduction générale : {}{}", s, barre),
        None => String::new(),
    };
    blocs.push(para(
        vec![mt(format!(
            "{PLAFOND_DE_LA_PERIODE} : {}{}{}Règlement le {} \
             par virement.\n{}, convention collective IDCC {}. Conservez ce bulletin sans limitation \
             de durée.",
            euros(p.plafond_urssaf),
            barre,
            smic_rg,
            date_paiement.jj_mm_aaaa(),
            contrat,
            conv.0
        ))],
        mesure!("6.2"),
        Some(GRIS_CLAIR),
        mesure!("5"),
        Mesure::ZERO,
    ));
    Ok(blocs)
}

// ------------------------------------------------------------ la description

/// Un chemin que la fabrique lit : sans `.` ni séparateur double.
pub(crate) fn chemin_net(p: &Path) -> PathBuf {
    p.components().collect::<PathBuf>()
}

/// `identite_de` : le fichier d'identite (`logo`, `signature`) de la compagnie dont `gabarits` est le dossier de
/// gabarits (`Contexte::gabarits`), ou `None` ; un fichier que le disque ne dit ni present ni absent est une erreur, pas
/// une absence.
pub fn identite_de(gabarits: &Path, nom: &str) -> R<Option<PathBuf>> {
    let dossier = gabarits.join("identite");
    for ext in IDENTITE_EXTENSIONS {
        let f = dossier.join(format!("{}{}", nom, ext));
        if f.try_exists().map_err(|e| socle::echec::du_disque(&f, &e).reclasser(socle::echec::Classe::Disque))? {
            return Ok(Some(f));
        }
    }
    Ok(None)
}

/// L'IMAGE `quoi` DE LA COMPAGNIE EST-ELLE POSEE ET SE LIT-ELLE, comme la fabrique la lira : sinon, le document sort sans
/// elle, et l'ecran le dit avant.
pub fn identite_lisible(gabarits: &Path, quoi: crate::SorteDImage) -> R<bool> {
    let Some(f) = identite_de(gabarits, quoi.nom())? else { return Ok(false) };
    // Un fichier que le disque ne donne pas ne se lit pas : la fabrique s'en passe de meme.
    Ok(disque::fichiers::octets(&f).is_ok_and(|octets| fabrique_pdf::alleger::poids_dans_un_document(&octets, quoi.largeur_imprimee()).is_ok()))
}

/// `description` : un document par jeu, chacun sur sa page ; au modele complet (la case du salarie, sinon celle de la
/// compagnie : `modele_du_bulletin`), l'annexe suit le bulletin, document a part (une page neuve).
pub fn description(jeux: &[Jeu], ent: &droit::contexte::EntrepriseDuDocument) -> R<Description> {
    let logo = identite_de(&ent.gabarits, "logo")?;
    let mut documents = Vec::new();
    for j in jeux {
        let modele = modele_du_bulletin(ent, &j.paie.salarie)?;
        documents.push(Document::Blocs(blocs_un(j, ent, logo.is_some())?));
        if modele == ModeleBulletin::Complet {
            documents.push(Document::Blocs(blocs_annexe(j.paie, &j.pile, j.numero, &j.prevoyance)?));
        }
    }
    Ok(Description {
        format: fabrique_pdf::FORMAT,
        nombre_de_pages: None,
        page: Some(f::Page {
            largeur: f::A4_LARGEUR,
            hauteur: f::A4_HAUTEUR,
            marges: f::Marges { haut: MARGE, droite: MARGE, bas: MARGE, gauche: MARGE },
        }),
        police: Some(f::Police { taille: mesure!("7.4"), interligne: mesure!("1.2"), couleur: ARDOISE.to_string() }),
        style: None,
        logo: logo.map(|logo| f::Logo {
            chemin: chemin_net(&logo),
            largeur: LOGO_LARGEUR,
            marge_haut: LOGO_MARGE_HAUT,
            marge_droite: LOGO_MARGE_DROITE,
        }),
        titre: None,
        documents,
        entete_page: None,
        pied_page: Some(f::Repere {
            gauche: None,
            centre: None,
            droite: Some(PIED_TEXTE.to_string()),
            taille: Some(mesure!("6")),
            couleur: Some(PIED_GRIS.to_string()),
            gras: false,
            distance: mesure!("24"),
            premiere_page: true,
            image: Some(f::ImageRepere {
                chemin: chemin_net(&disque::fichiers::dossier_du_code().join("puppetpaie-mot.svg")),
                largeur: PIED_MOT_LARGEUR,
                descente: PIED_MOT_DESCENTE,
            }),
        }),
    })
}

/// Les lignes de remuneration d'une paie qui s'impriment sous « REMBOURSEMENTS ET DEDUCTIONS DIVERSES » : hors assiette
/// et pas un revenu (la nature de la rubrique, `Rubrique::hors_assiette`, celle que le montant net social lit).
pub fn remboursements(ctx: &Contexte, p: &Paie) -> R<Vec<usize>> {
    let mut out = Vec::new();
    for (i, l) in p.remuneration.iter().enumerate() {
        if !l.soumis && ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.hors_assiette()? != droit::catalogue::HorsAssiette::Revenu {
            out.push(i);
        }
    }
    Ok(out)
}

/// Les lignes de remuneration d'une paie que le calcul pose d'un montant (`PaiementDeLigne::une_fois`) dans une rubrique en
/// pourcentage qu'on ne saisit pas (`Rubrique::saisie` vide : la part facultative de l'abonnement de transport,
/// `engagement::abonnement_au_dela`) : sa base entiere, « à 100 % » d'une base qui est son montant. Une ligne saisie en
/// pourcentage garde son taux, meme a 100 % (une majoration a 100 % dit que les heures sont payees double).
pub fn sans_taux(ctx: &Contexte, p: &Paie) -> R<Vec<usize>> {
    let mut out = Vec::new();
    for (i, l) in p.remuneration.iter().enumerate() {
        if matches!(l.paiement, engagement::ligne::PaiementDeLigne::Base(_, c) if c == socle::grandeurs::Coefficient::UN)
            && ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.saisie.is_empty()
        {
            out.push(i);
        }
    }
    Ok(out)
}

/// Les lignes de remuneration d'une paie qui sont un avantage en nature (la nature de leur rubrique) : elles se deduisent
/// sous « REMBOURSEMENTS ET DEDUCTIONS DIVERSES » (`Jeu::en_nature`).
pub fn en_nature(ctx: &Contexte, p: &Paie) -> R<Vec<usize>> {
    let mut out = Vec::new();
    for (i, l) in p.remuneration.iter().enumerate() {
        if ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.nature == droit::catalogue::NatureDeRubrique::AvantageNature {
            out.push(i);
        }
    }
    Ok(out)
}

/// Ce que `bulletin.ecrire` prepare avant d'appeler la fabrique : la licence
/// resolue, le prelevement a la source, les cumuls et le compteur de conges, le
/// plafond ; les mois sans paie sont ecartes. `paies_du_mois` : TOUTES les
/// paies du mois quand on n'en imprime qu'une ; `borne_au_mois` : les cumuls
/// ne lisent que les contrats commences avant la fin du mois ; `rectificatifs` :
/// indice dans `paies` -> ce que le bloc rectificatif imprime ; `numeros` : le numero du bulletin de chaque paie, au
/// meme rang. `passe` : ce que la compagnie a declare jusqu'a `mois`, pour au moins les salaries au cachet de `paies`
/// (`passe_des_bulletins`), lu une fois pour tous les bulletins du geste.
pub fn jeux_et_description(
    ctx: &Contexte,
    compagnie: &engagement::variables::VariablesDeLaCompagnie,
    paies: &[Paie],
    numeros: &[Option<NumeroDeBulletin>],
    ent: &droit::contexte::EntrepriseDuDocument,
    mois: Mois,
    paies_du_mois: Option<&[Paie]>,
    borne_au_mois: bool,
    rectificatifs: &HashMap<usize, Rectificatif>,
    departs: &engagement::departs::Departs,
    passe: &Passe,
) -> R<Description> {
    if numeros.len() != paies.len() {
        return Err(socle::refus!("{} numéros de bulletin pour {} paies.", numeros.len(), paies.len()));
    }
    let pas_par_paie = crate::prelevement::des_paies(ctx, compagnie, paies, departs)?;
    let mut colonnes_par_salarie: HashMap<droit::contexte::IdSalarie, Vec<Colonne>> = HashMap::new();
    // Tout ce que la compagnie a declare jusqu'a ce mois, ce mois-ci compris : les paies
    // qu'on imprime remplacent le fichier de leur mois.
    let courantes = match paies_du_mois {
        Some(toutes) if !toutes.is_empty() => toutes,
        _ => paies,
    };
    // Ce qui ne se compte pas (`non_comptees`) se dit dans les notes du salarie, a la route `droits` ; le bulletin n'a pas encore de place ou le dire.
    let engagement::cumul::LignesDeclarees { comptees: mut engagements, non_comptees: _ } = passe.engagements(Some(courantes))?;
    if borne_au_mois {
        let fin = mois.dernier_jour();
        // Une ligne qui ne dit pas son debut ne vient que d'un contrat prevu, qu'une compagnie ne declare pas.
        engagements.retain(|e| e.debut.is_none_or(|d| d <= fin));
    }
    for pa in paies {
        let cle = pa.salarie.id.clone();
        // Le compteur de conges est par contrat, ecrit dans la paie a la validation (`Paie::conges`) ; le cumul des
        // 507 h par salarie.
        if !pa.engagement.nat()?.mensuelle() && !colonnes_par_salarie.contains_key(&cle) {
            colonnes_par_salarie.insert(cle.clone(), tableau_cumul(ctx, &cle, mois, &engagements)?);
        }
    }
    let mut jeux = Vec::new();
    for (i, p) in paies.iter().enumerate() {
        if p.sans_paie() {
            continue;
        }
        let cle = &p.salarie.id;
        // Une paie qui n'est pas un mois sans paie porte son prelevement (`prelevement::des_paies`).
        let pas = pas_par_paie[i].as_ref().ok_or_else(|| socle::refus!("{} : la paie de {} n'a pas de prélèvement à la source.", cle, p.engagement.mois))?;
        jeux.push(Jeu {
            paie: p,
            numero: numeros[i].as_ref(),
            colonnes: colonnes_par_salarie.get(cle).map(Vec::as_slice),
            conges: p.conges.as_ref(),
            pas,
            rectificatif: rectificatifs.get(&i),
            remboursements: remboursements(ctx, p)?,
            en_nature: en_nature(ctx, p)?,
            pile: engagement::calcul::pile_de_la_paie(ctx, p)?,
            prevoyance: engagement::calcul::garanties_de_prevoyance(ctx, p)?,
            mentions: mentions(ctx, p)?,
            sans_taux: sans_taux(ctx, p)?,
        });
    }
    if jeux.is_empty() {
        return Err(socle::refus!("Aucun bulletin à écrire : toutes les paies sont des mois sans paie."));
    }
    description(&jeux, ent)
}

/// CE QUE LES BULLETINS DE `paies` CUMULENT (`jeux_et_description`) : ce que la compagnie a declare jusqu'a `mois`, pour
/// les seuls salaries au cachet de ces paies -- le cumul ne se tire que pour eux, seuls leurs engagements se relisent.
pub fn passe_des_bulletins<'a>(ctx: &'a Contexte, compagnie: &'a engagement::variables::VariablesDeLaCompagnie, paies: &[Paie], mois: Mois, departs: &'a engagement::departs::Departs) -> R<Passe<'a>> {
    let mut au_cachet = std::collections::BTreeSet::new();
    for pa in paies {
        if !pa.engagement.nat()?.mensuelle() {
            au_cachet.insert(pa.salarie.id.clone());
        }
    }
    Ok(Passe::lire(ctx, compagnie, Some(mois), Some(au_cachet), departs))
}


/// Le modele du bulletin que la fiche du salarie choisit, `None` si elle n'en choisit pas.
pub fn modele_du_salarie(sal: &FicheSalarie) -> R<Option<ModeleBulletin>> {
    Ok(sal.modele_bulletin.dite().copied())
}
