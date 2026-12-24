//! UNE VALEUR D'UNE FICHE QUI NE SE LIT PLUS, ET LA COMPAGNIE QUI LA SAISIT DE NOUVEAU. Une valeur datee du fichier d'une
//! fiche que le type de sa case ne lit plus (`droit::fiche::NonLu::Valeur`) ne ferme pas la compagnie et ne se devine pas :
//! le logiciel la montre et demande de la saisir de nouveau, comme un cuisinier tend le bocal a l'etiquette illisible.
//!
//! - LA DEMANDE est la route `valeurs-illisibles` : chaque valeur, sa fiche, le libelle de sa case, ce qui est ecrit et
//!   ne se lit plus, depuis quand, et la case elle-meme, dessinee comme dans sa fiche (`fiches::case_a_redire`) ; la
//!   reponse est `enregistrer-fiche`, avec la charge que la demande donne : la case saisie, ou vide expres (`null`). Redite,
//!   la valeur illisible est remplacee a son `depuis`, et elle seule (`droit::fiche::premiere_illisible`,
//!   `fiches::ecriture`).
//! - SEUL ATTEND CE QUI LA LIT (Leandre, 22/12/2026 : « Le logiciel, il marche toujours ») : chaque case dit ce qu'elle
//!   regle (`droit::fiche::CeQueRegleUneCase`), une paie, un ecrit, ou rien d'autre qu'elle. Une paie de ce salarie, un
//!   ecrit qui la porte refusent (`Contexte::exiger_lisible`, `Classe::ValeurARedire`), avec le geste qui ouvre la demande
//!   (`demande_du_refus`) ; les autres se font. Une fiche montre l'illisible sur sa case, sa seule anomalie
//!   (`anomalies_de`), et la pastille de sa fiche la compte ; l'ouverture le dit (`en_attente`).
//! - Une cle inconnue ne demande rien et ne bloque rien : elle se garde, et seul l'editeur l'apprend (`non_lus`).

use droit::contexte::Contexte;
use droit::fiche::{CeQueRegleUneCase, FicheNommee, NomDeFiche, ValeurARedire};
use socle::date::Jour;
use socle::echec::{Classe, R};

use crate::catalogue::{Acte, Ecran, Fiche, Route, OPERATION};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::CaseDeLaFiche;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::ValeursIllisibles,
    geste: "Dire les valeurs des fiches qui ne se lisent plus, à saisir de nouveau.",
    charge: &crate::SansCharge::CHARGE,
    exemple: r#"{}"#,
    rend: "valeurs (chacune : la fiche, le libellé de la case, ce qui est écrit, depuis quand, la case à saisir telle que la fiche la dessine, et la charge d'enregistrer-fiche qui la redit, la case saisie ou null pour la dire vide) ; titre, vide, enregistrer, confirmer (les boutons) ; phrase",
    refus: &[OPERATION],
    acte: Acte::Lit,
    phrase: 0,
    ecran: Ecran::Demande,
}];

/// `valeurs-illisibles`.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::ValeursIllisibles => {
            let crate::SansCharge {} = charge.lire()?;
            en_json(demande(porte.ctx)?)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// CE QUI EST ECRIT ET NE SE LIT PLUS, tel que la compagnie le lit, court : un texte, un nombre, un oui-non tels
/// qu'ecrits ; une liste par son nombre (« une liste de 3 établissements ») ; la ligne du taux AT/MP par ce qu'elle est ;
/// d'autres cases ecrites ensemble par leurs valeurs (`ValeurIllisible::ecrite`), ou leur nombre si elles sont longues.
fn ecrite_dite(case: droit::fiche::CaseDeFiche, v: &socle::forme::ValeurIllisible) -> String {
    use droit::fiche::CaseEntreprise;
    const LONGUE: usize = 60;
    let (un, plusieurs) = if case == CaseEntreprise::Etablissements.into() { ("établissement", "établissements") } else { ("valeur", "valeurs") };
    if let Some(n) = v.elements() {
        return match n {
            0 => "une liste vide".to_string(),
            1 => format!("une liste d'un{} {}", if un == "valeur" { "e" } else { "" }, un),
            n => format!("une liste de {} {}", n, plusieurs),
        };
    }
    if v.est_un_objet() && case == CaseEntreprise::TauxAtmp.into() {
        return "une ligne du taux AT/MP".to_string();
    }
    let ecrite = v.ecrite();
    if v.est_un_objet() && ecrite.chars().count() > LONGUE {
        return format!("{} valeurs écrites ensemble", ecrite.split(" · ").count());
    }
    ecrite
}

/// LA FICHE EN MOTS : « l'employeur », le nom du salarie (sa cle, si sa fiche ne le nomme pas), le titre du spectacle.
fn fiche_dite(ctx: &Contexte, f: &FicheNommee) -> String {
    match f {
        FicheNommee::Entreprise => "l'employeur".to_string(),
        FicheNommee::Salarie(k) => ctx.nomme(k),
        FicheNommee::Spectacle(k) => match ctx.spectacles.get(k).and_then(|s| s.titre.clone()) {
            Some(t) => format!("« {} »", t),
            None => k.to_string(),
        },
    }
}

/// Ce que dit une case que la table ne decrit pas : elle n'a pas de libelle, et sa cle est un nom interne.
const SANS_LIBELLE: &str = "une case que la fiche ne montre pas";

/// Le libelle de la case, tel que la fiche le montre ; `SANS_LIBELLE`, si la table ne la decrit pas.
fn libelle(nom: NomDeFiche, case: droit::fiche::CaseDeFiche) -> R<String> {
    Ok(match droit::cases_des_fiches::champ(nom, case)?.map(|c| c.libelle).filter(|l| !l.is_empty()) {
        Some(l) => l,
        None => SANS_LIBELLE.to_string(),
    })
}

/// La case dans une phrase : son libelle entre guillemets (« Code APE »), ou `SANS_LIBELLE`.
pub(crate) fn libelle_dit(nom: NomDeFiche, case: droit::fiche::CaseDeFiche) -> R<String> {
    Ok(match droit::cases_des_fiches::champ(nom, case)?.map(|c| c.libelle).filter(|l| !l.is_empty()) {
        Some(l) => format!("« {} »", l),
        None => SANS_LIBELLE.to_string(),
    })
}

/// La phrase qui ouvre une phrase : sa premiere lettre en capitale.
fn capitale(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}

/// LA PHRASE DE LA DEMANDE a l'ouverture, quand une valeur au moins attend : la
/// premiere nommee (sa fiche, sa case), combien d'autres, et ce qu'il y a a faire.
fn phrase_d_attente(ctx: &Contexte, a: &[ValeurARedire]) -> R<Option<String>> {
    let Some(p) = a.first() else { return Ok(None) };
    let autres = match a.len() - 1 {
        0 => String::new(),
        1 => ", et une autre".to_string(),
        n => format!(", et {} autres", n),
    };
    Ok(Some(format!("Une valeur de {} ne se lit plus ({}){} : la saisir de nouveau.", ctx.fiche_dite(&p.fiche), libelle(p.fiche.nom(), p.case)?, autres)))
}

/// LA COMPAGNIE ATTEND-ELLE UNE VALEUR A SAISIR DE NOUVEAU ? La phrase qui le dit a l'ouverture, ou aucune.
pub(crate) fn en_attente(ctx: &Contexte) -> R<Option<String>> {
    phrase_d_attente(ctx, &ctx.a_redire())
}

/// LES VALEURS DE LA FICHE `brute` QUI NE SE LISENT PLUS, en anomalies de la fiche rendue (`fiches::rendue`) : chacune sur
/// sa case, une erreur qui ne se passe pas outre, qui dit ce qui est ecrit. La fiche les montre, jamais vides ; redite
/// depuis elle, la valeur repond a la demande (`fiches::ecriture`).
pub(crate) fn anomalies_de<F: droit::fiche::FicheDatee>(brute: &F, fiche: &FicheNommee) -> Vec<declarations::champs::Anomalie> {
    let mut anomalies = Vec::new();
    for v in droit::fiche::a_redire(brute, fiche) {
        anomalies.push(declarations::champs::Anomalie {
            champ: v.case,
            gravite: declarations::champs::Gravite::Erreur,
            message: format!("« {} » ne se lit plus : la saisir de nouveau, ou dire qu'elle est vide.", ecrite_dite(v.case, &v.valeur)),
            forcable: false,
            pourquoi: ce_qui_l_attend(&v).to_string(),
            libelle: None,
        });
    }
    anomalies
}

/// CE QUI ATTEND LA VALEUR `v`, sous sa case : ce que regle la case (`CeQueRegleUneCase`), pour cette fiche.
fn ce_qui_l_attend(v: &ValeurARedire) -> &'static str {
    match (&v.fiche, v.regle()) {
        (_, CeQueRegleUneCase::LEcran) => "Rien d'autre ne l'attend.",
        (FicheNommee::Entreprise, CeQueRegleUneCase::UnEcrit) => "Les contrats, les bulletins et les déclarations l'attendent ; les paies se calculent.",
        (FicheNommee::Entreprise, CeQueRegleUneCase::LaPaie) => "Les paies et les déclarations l'attendent ; tout le reste marche.",
        (FicheNommee::Salarie(_), CeQueRegleUneCase::UnEcrit) => "Son contrat, ses bulletins et ses déclarations l'attendent ; sa paie se calcule.",
        (FicheNommee::Salarie(_), CeQueRegleUneCase::LaPaie) => "Ses paies et ses déclarations l'attendent ; celles des autres se font.",
        (FicheNommee::Spectacle(_), CeQueRegleUneCase::UnEcrit) => "Les contrats et les déclarations de ce spectacle l'attendent ; ses paies se calculent.",
        (FicheNommee::Spectacle(_), CeQueRegleUneCase::LaPaie) => "Les paies de ce spectacle l'attendent ; les autres se font.",
    }
}

/// LE GESTE QUI OUVRE LA DEMANDE (`valeurs-illisibles`), le meme sous chaque refus qui y renvoie.
pub(crate) fn la_demande() -> crate::ecran::AOuvrir<crate::SansCharge> {
    crate::ecran::AOuvrir { dit: "Saisir de nouveau".to_string(), route: Route::ValeursIllisibles, charge: crate::SansCharge {} }
}

/// Le geste qui ouvre la demande, si le refus `e` y renvoie : celui qu'il porte deja, ou tout refus de sa classe
/// (`Classe::ValeurARedire`).
pub(crate) fn demande_du_refus(e: &socle::echec::Echec) -> Option<crate::ecran::AOuvrir<crate::SansCharge>> {
    match e.forme_a_part::<crate::enveloppe::APart>().and_then(|a| a.redire.as_ref()) {
        Some(d) => Some(d.clone()),
        None => (e.classe == Some(Classe::ValeurARedire)).then(la_demande),
    }
}

/// LA CHARGE D'`enregistrer-fiche` SANS SES `changements` (les cases saisies, `[{case, valeur}]`) : la fiche et sa cle.
/// Ce qui redit une valeur illisible, ce qui enregistre une case de « Pour démarrer » (`rappels::ManqueVu`).
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct ChargeDUneFiche {
    nom: NomDeFiche,
    #[serde(skip_serializing_if = "Option::is_none")]
    cle: Option<String>,
}

impl ChargeDUneFiche {
    /// La charge de la fiche `f`.
    pub(crate) fn de(f: &FicheNommee) -> ChargeDUneFiche {
        let cle = match f {
            FicheNommee::Entreprise => None,
            FicheNommee::Salarie(k) => Some(k.to_string()),
            FicheNommee::Spectacle(k) => Some(k.to_string()),
        };
        ChargeDUneFiche { nom: f.nom(), cle }
    }
}

/// CE QUI ENREGISTRE UNE CASE D'UNE FICHE RENDUE HORS DE SA FICHE (une ligne de « Pour démarrer » : `rappels::ManqueVu` ;
/// une carte : `mois::CaseDUneFiche`) : sa route, `enregistrer-fiche`, et la part fixe de sa charge (la fiche et sa
/// cle) ; la case part dans ses `changements` (`[{case, valeur}]`, sous la cle que la case rendue porte), une ecriture
/// par fiche.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct EnregistrerLaCase {
    route: crate::catalogue::Route,
    charge: ChargeDUneFiche,
}

impl EnregistrerLaCase {
    /// Ce qui enregistre une case de la fiche `f`.
    pub(crate) fn de(f: &FicheNommee) -> EnregistrerLaCase {
        EnregistrerLaCase { route: crate::catalogue::Route::EnregistrerFiche, charge: ChargeDUneFiche::de(f) }
    }

    /// Ce qui enregistre une fiche neuve de la sorte `nom` (sa cle se fabrique a l'enregistrement).
    pub(crate) fn de_la_neuve(nom: NomDeFiche) -> EnregistrerLaCase {
        EnregistrerLaCase { route: crate::catalogue::Route::EnregistrerFiche, charge: ChargeDUneFiche { nom, cle: None } }
    }
}

/// UNE CASE D'UNE FICHE MONTREE HORS DE SA FICHE (sur une carte, sur une ligne de « Pour démarrer », dans la boite
/// d'un geste qui fait corriger une fiche) : la case, dessinee comme dans sa fiche (`fiches::case_a_remplir`), et ce
/// qui l'enregistre dans sa fiche (`EnregistrerLaCase`). Ce qui la montre n'ecrit qu'elle dans sa fiche.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct CaseDUneFiche {
    case: CaseDeLaFiche,
    enregistrer: EnregistrerLaCase,
}

impl CaseDUneFiche {
    /// La case `case` de la fiche `f`.
    pub(crate) fn de(f: &FicheNommee, case: CaseDeLaFiche) -> CaseDUneFiche {
        CaseDUneFiche { case, enregistrer: EnregistrerLaCase::de(f) }
    }

    /// La case `case` d'une fiche neuve de la sorte `nom`, qui se cree a l'enregistrement.
    pub(crate) fn de_la_neuve(nom: NomDeFiche, case: CaseDeLaFiche) -> CaseDUneFiche {
        CaseDUneFiche { case, enregistrer: EnregistrerLaCase::de_la_neuve(nom) }
    }
}

/// UNE VALEUR A SAISIR DE NOUVEAU, telle que la demande la rend : sa phrase, sa fiche et le libelle de sa case en mots, ce
/// qui est ecrit, depuis quand (aucun : de tout temps), la case a saisir (aucune : la table ne la decrit pas, elle ne peut
/// que se dire vide), et la charge de la reponse ; `cle` : la case, telle que les `changements` de la reponse la nomment.
#[derive(Debug, serde::Serialize)]
struct ValeurDemandee {
    phrase: String,
    fiche: String,
    cle: droit::fiche::CaseDeFiche,
    libelle: String,
    ecrite: String,
    depuis: Option<Jour>,
    case: Option<CaseDeLaFiche>,
    enregistrer: ChargeDUneFiche,
}

/// CE QUE REND `valeurs-illisibles` : la phrase, chaque valeur (dans l'ordre des fichiers ; la page les demande une par
/// une), et ce que disent les boutons de la boite.
#[derive(Debug, serde::Serialize)]
struct ValeursIllisibles {
    phrase: Phrase,
    phrases: Vec<String>,
    titre: &'static str,
    vide: &'static str,
    enregistrer: &'static str,
    confirmer: &'static str,
    valeurs: Vec<ValeurDemandee>,
}

impl Dite for ValeursIllisibles {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// La demande : chaque valeur qui ne se lit plus.
fn demande(ctx: &Contexte) -> R<ValeursIllisibles> {
    let mut valeurs = Vec::new();
    for a in ctx.a_redire() {
        let nom = a.fiche.nom();
        let ecrite = ecrite_dite(a.case, &a.valeur);
        let depuis_dit = match a.depuis {
            Some(j) => format!(" (à partir du {})", j.jj_mm_aaaa()),
            None => String::new(),
        };
        let phrase = format!(
            "{}, {}{} : « {} » ne se lit plus. La saisir de nouveau, ou dire qu'elle est vide.",
            capitale(&ctx.fiche_dite(&a.fiche)),
            libelle_dit(nom, a.case)?,
            depuis_dit,
            ecrite
        );
        valeurs.push(ValeurDemandee {
            phrase,
            fiche: fiche_dite(ctx, &a.fiche),
            cle: a.case,
            libelle: libelle(nom, a.case)?,
            ecrite,
            depuis: a.depuis,
            case: crate::fiches::case_a_redire(ctx, nom, a.case)?,
            enregistrer: ChargeDUneFiche::de(&a.fiche),
        });
    }
    let phrase = match valeurs.len() {
        0 => Phrase::fixe("Toutes les valeurs des fiches se lisent."),
        1 => Phrase::fixe("Une valeur ne se lit plus : la saisir de nouveau."),
        n => socle::phrase!("{} valeurs ne se lisent plus : les saisir de nouveau, une par une.", n),
    };
    Ok(ValeursIllisibles {
        phrase,
        phrases: valeurs.iter().map(|v| v.phrase.clone()).collect(),
        titre: "Une valeur ne se lit plus",
        vide: "Elle est vide",
        enregistrer: "Enregistrer",
        confirmer: "Confirmer",
        valeurs,
    })
}
