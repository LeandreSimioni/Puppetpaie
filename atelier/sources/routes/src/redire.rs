//! UNE VALEUR D'UNE FICHE QUI NE SE LIT PLUS, ET LA COMPAGNIE QUI LA SAISIT DE NOUVEAU. Une valeur datee du fichier d'une
//! fiche que le type de sa case ne lit plus (`droit::fiche::NonLu::Valeur`) ne ferme pas la compagnie et ne se devine pas :
//! le logiciel la montre et demande de la saisir de nouveau, comme un cuisinier tend le bocal a l'etiquette illisible.
//!
//! - LA DEMANDE est la route `valeurs-illisibles` : chaque valeur, sa fiche, le libelle de sa case, ce qui est ecrit et
//!   ne se lit plus, depuis quand, et la case elle-meme, dessinee comme dans sa fiche (`fiches::case_a_redire`) ; la
//!   reponse est `enregistrer-fiche`, avec la charge que la demande donne : la case saisie, ou vide expres (`null`). Redite,
//!   la valeur illisible est remplacee a son `depuis`, et elle seule (`droit::fiche::premiere_illisible`,
//!   `fiches::ecriture`).
//! - LE BARRAGE (`barrage`), le seul : tant qu'une valeur attend, une route que sa fiche ne dit pas servie
//!   (`catalogue::PendantLaDemande`) refuse en renvoyant a la demande (`Classe::ValeurARedire`) : rien ne se calcule, ne
//!   s'ecrit de soi-meme ni ne part. Il se tient a l'entree des routes, la ou une route ouvre la compagnie
//!   (`service::contexte_de_la_route`).
//! - LA PREUVE QUE RIEN N'ATTEND (`droit::contexte::RienNAttend`, que seul `Contexte::rien_n_attend` fabrique, et
//!   `preuve` ici) : ce qui calcule la prend en argument (le calcul d'une paie, `engagement::calcul::calculer_apres` ; les
//!   deux etats du mois, « Pour démarrer », le mois a ouvrir, les corrections, l'annule-et-remplace) ; sans elle, cela ne
//!   compile pas. Une lecture servie qui rassemble des pieces (`mois`, `demarrage`, `historique-ecran`) ne l'a pas : la
//!   piece qui calcule rend le refus qui renvoie a la demande (`refus_d_attente`), avec le geste qui l'ouvre
//!   (`la_demande`), sur elle-meme ; ce qui est ecrit se lit. Une fiche montre l'illisible sur sa case, sa seule anomalie
//!   (`anomalies_de`) ; le bandeau le dit, avec le meme geste (`en_attente`).
//! - Une cle inconnue ne demande rien et ne bloque rien : elle se garde, et seul l'editeur l'apprend (`non_lus`).

use droit::contexte::{Contexte, RienNAttend, ValeursEnAttente};
use droit::fiche::{FicheNommee, NomDeFiche, NonLu};
use socle::date::Jour;
use socle::echec::{erreur, Classe, R};

use crate::catalogue::{Acte, Ecran, Fiche, PendantLaDemande, Route, OPERATION};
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
    ecran: Ecran::Lecture,
    pendant_la_demande: PendantLaDemande::Servie,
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

/// UNE VALEUR QUI ATTEND D'ETRE SAISIE DE NOUVEAU : sa fiche (`fiche`, `cle`) et sa case, ce qui est ecrit, son `depuis`.
struct AttenteDUneValeur {
    fiche: FicheNommee,
    case: droit::fiche::CaseDeFiche,
    depuis: Option<Jour>,
    valeur: socle::forme::ValeurIllisible,
}

/// Les valeurs qui attendent, telles que `Contexte::rien_n_attend` les rend, dans l'ordre des fichiers.
fn attentes(v: ValeursEnAttente) -> Vec<AttenteDUneValeur> {
    v.0.into_iter()
        .filter_map(|n| match n {
            NonLu::Valeur { fiche, case, depuis, valeur, .. } => Some(AttenteDUneValeur { fiche, case, depuis, valeur }),
            NonLu::Cle { .. } => None,
        })
        .collect()
}

/// Les valeurs des fiches de la compagnie qui ne se lisent plus, dans l'ordre des fichiers ; aucune si rien n'attend.
fn en_attente_toutes(ctx: &Contexte) -> Vec<AttenteDUneValeur> {
    match ctx.rien_n_attend() {
        Ok(_) => Vec::new(),
        Err(v) => attentes(v),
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

/// « la fiche de l'employeur », « la fiche de Solène Marchetot », « la fiche du spectacle « Titre » ».
fn la_fiche(ctx: &Contexte, f: &FicheNommee) -> String {
    match f {
        FicheNommee::Spectacle(_) => format!("la fiche du spectacle {}", fiche_dite(ctx, f)),
        FicheNommee::Entreprise | FicheNommee::Salarie(_) => format!("la fiche de {}", fiche_dite(ctx, f)),
    }
}

/// Ce que dit une case que la table ne decrit pas : elle n'a pas de libelle, et sa cle est un nom interne.
const SANS_LIBELLE: &str = "une case que la fiche ne montre pas";

/// Le libelle de la case, tel que la fiche le montre ; `SANS_LIBELLE`, si la table ne la decrit pas.
fn libelle(nom: NomDeFiche, case: droit::fiche::CaseDeFiche) -> R<String> {
    Ok(match declarations::champs::champ(nom, case)?.map(|c| c.libelle).filter(|l| !l.is_empty()) {
        Some(l) => l,
        None => SANS_LIBELLE.to_string(),
    })
}

/// La case dans une phrase : son libelle entre guillemets (« Code APE »), ou `SANS_LIBELLE`.
pub(crate) fn libelle_dit(nom: NomDeFiche, case: droit::fiche::CaseDeFiche) -> R<String> {
    Ok(match declarations::champs::champ(nom, case)?.map(|c| c.libelle).filter(|l| !l.is_empty()) {
        Some(l) => format!("« {} »", l),
        None => SANS_LIBELLE.to_string(),
    })
}

/// La phrase qui ouvre une phrase : sa premiere lettre en capitale.
fn capitale(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}

/// LA PHRASE DE LA DEMANDE, la seule (le bandeau, l'ouverture, chaque refus), quand une valeur au moins attend : la
/// premiere nommee (sa fiche, sa case), combien d'autres, et ce qu'il y a a faire.
fn phrase_d_attente(ctx: &Contexte, a: &[AttenteDUneValeur]) -> R<Option<socle::forme::PhraseQuiCite>> {
    let Some(p) = a.first() else { return Ok(None) };
    let autres = match a.len() - 1 {
        0 => String::new(),
        1 => ", et une autre".to_string(),
        n => format!(", et {} autres", n),
    };
    Ok(Some(socle::cite!("Une valeur de {} ne se lit plus ({}){} : la saisir de nouveau.", la_fiche(ctx, &p.fiche), libelle(p.fiche.nom(), p.case)?, autres)))
}

/// LA COMPAGNIE ATTEND-ELLE UNE VALEUR A SAISIR DE NOUVEAU ? La phrase qui le dit (le bandeau de chaque ecran,
/// `ouverture::BandeauDeLaPage`, avec le geste qui ouvre la demande ; l'ouverture, qui rend la main sans rien relever,
/// inscrire ni sauvegarder), ou aucune.
pub(crate) fn en_attente(ctx: &Contexte) -> R<Option<String>> {
    Ok(phrase_d_attente(ctx, &en_attente_toutes(ctx))?.map(|p| p.dite()))
}

/// LES VALEURS DE LA FICHE `brute` QUI NE SE LISENT PLUS, en anomalies de la fiche rendue (`fiches::rendue`) : chacune sur
/// sa case, une erreur qui ne se passe pas outre, qui dit ce qui est ecrit. La fiche les montre, jamais vides ; redite
/// depuis elle, la valeur repond a la demande (`fiches::ecriture`).
pub(crate) fn anomalies_de<F: droit::fiche::FicheDatee>(brute: &F) -> Vec<declarations::champs::Anomalie> {
    struct Illisibles(Vec<declarations::champs::Anomalie>);
    impl droit::fiche::VoirListe for Illisibles {
        fn liste<T: socle::ecriture::EcritureDeCase>(&mut self, cle: droit::fiche::CaseDeFiche, liste: &[droit::fiche::Datee<T>]) {
            for v in liste.iter().filter_map(|e| e.illisible.as_ref()) {
                let citee = socle::forme::PhraseQuiCite::mots("« ").puis_citee(ecrite_dite(cle, v)).puis_mots(" » ne se lit plus : la saisir de nouveau, ou dire qu'elle est vide.");
                self.0.push(declarations::champs::Anomalie {
                    champ: cle,
                    gravite: declarations::champs::Gravite::Erreur,
                    message: citee.dite(),
                    forcable: false,
                    pourquoi: "Tant qu'elle attend, les paies et les déclarations de la compagnie ne se calculent pas.".to_string(),
                    libelle: None,
                    citee: Some(citee),
                });
            }
        }
    }
    let mut a = Illisibles(Vec::new());
    brute.voir_listes(&mut a);
    a.0
}

/// LE BARRAGE A L'ENTREE DES ROUTES, le seul : la route `route` sur la compagnie `ctx`. Sa fiche la dit servie pendant la
/// demande (`PendantLaDemande::Servie`), ou aucune valeur n'attend : elle passe. Sinon elle refuse, en renvoyant a la
/// demande ; une route sans fiche (celles de l'atelier) refuse comme une route que sa fiche ne dit pas servie.
pub(crate) fn barrage(ctx: &Contexte, route: Route) -> R<()> {
    if crate::catalogue::catalogue().iter().any(|f| f.route == route && f.pendant_la_demande == PendantLaDemande::Servie) {
        return Ok(());
    }
    preuve(ctx).map(|_| ())
}

/// LA PREUVE QUE RIEN N'ATTEND (`droit::contexte::RienNAttend`), que ce qui calcule exige, ou LE REFUS QUI RENVOIE A LA
/// DEMANDE, le meme partout : celui d'une route que le barrage arrete, d'une piece d'une lecture servie qui calcule
/// (elle le rend sur elle-meme, le reste de la lecture repond), d'une saisie d'`enregistrer-fiche` qui ne repond pas a la
/// demande (`fiches::ecriture`). Il porte a part la route de la demande (`valeurs-illisibles`), qui rend chaque case a
/// saisir et le geste qui la redit.
pub(crate) fn preuve(ctx: &Contexte) -> R<RienNAttend<'_>> {
    match ctx.rien_n_attend() {
        Ok(p) => Ok(p),
        Err(v) => Err(refus_d_attente(ctx, v)?),
    }
}

/// Le refus qui renvoie a la demande, des valeurs `v` qui attendent (`preuve`).
pub(crate) fn refus_d_attente(ctx: &Contexte, v: ValeursEnAttente) -> R<socle::echec::Echec> {
    let phrase = phrase_d_attente(ctx, &attentes(v))?.ok_or_else(|| erreur(Classe::DefautDuLogiciel, "Défaut du logiciel : une valeur attend sans se nommer."))?;
    // Ce qu'il porte a part, le geste qui ouvre la demande, il le garde jusqu'a la page, ou qu'il tombe : sous le refus
    // d'une route, sur une carte a completer (`mois::ACompleter`), sur un rang (`historique`).
    Ok(crate::enveloppe::APart { redire: Some(la_demande()), ..Default::default() }.refus(erreur(Classe::ValeurARedire, phrase)))
}

/// LE GESTE QUI OUVRE LA DEMANDE (`valeurs-illisibles`), le meme au bandeau et sous chaque refus qui y renvoie.
pub(crate) fn la_demande() -> crate::ecran::AOuvrir<crate::SansCharge> {
    crate::ecran::AOuvrir { dit: "Saisir de nouveau".to_string(), route: Route::ValeursIllisibles, charge: crate::SansCharge {} }
}

/// Le geste qui ouvre la demande, si le refus `e` y renvoie : celui de `refus_d_attente`, ou tout refus de sa classe
/// (`Classe::ValeurARedire`), comme l'etat de la DSN d'un mois qui attend le NIC (`compagnie::etat_dsn::du_mois`).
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
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// La demande : chaque valeur qui ne se lit plus.
fn demande(ctx: &Contexte) -> R<ValeursIllisibles> {
    let mut valeurs = Vec::new();
    for a in en_attente_toutes(ctx) {
        let nom = a.fiche.nom();
        let ecrite = ecrite_dite(a.case, &a.valeur);
        let depuis_dit = match a.depuis {
            Some(j) => format!(" (à partir du {})", j.jj_mm_aaaa()),
            None => String::new(),
        };
        let phrase = format!(
            "{}, {}{} : « {} » ne se lit plus. La saisir de nouveau, ou dire qu'elle est vide.",
            capitale(&la_fiche(ctx, &a.fiche)),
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
