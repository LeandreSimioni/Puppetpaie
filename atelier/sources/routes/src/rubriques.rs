//! Configuration › Rubriques (sous « Avancé ») : toutes les rubriques du catalogue de la compagnie, la copie d'une
//! rubrique et le nom d'une rubrique de la compagnie (Leandre, 02/12/2026, #784 : une compagnie qui veut « Cachet » plutot
//! que « Cachet de représentation » copie et renomme), et celles que la convention cite, proposees en tete de la liste
//! d'une ligne de paie, que la compagnie peut passer sous la barre (`engagement::proposees::RubriquesSousLaBarre`).

use serde::Serialize;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Route, FORME, MANQUE, OPERATION};
use crate::declaration::{charge, dit};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::{creer_dossier, ecrire, refus};
use crate::imprevus::GesteDeRoute;
use crate::ouverture::Choix;
use compagnie::avant::sauver_avant;
use droit::catalogue::{Catalogues, CodeDeRubrique, OrigineDeRubrique, Rubrique, RubriquesDeLaCompagnie, RUBRIQUES_COMPAGNIE};
use droit::contexte::Contexte;
use droit::emplois::CodeEmploi;
use engagement::proposees::{RubriquesSousLaBarre, RUBRIQUES_SOUS_LA_BARRE};
use socle::echec::R;
use std::sync::Arc;

/// Ce que rendent les routes de ce module.
const REND: &str = "phrase, titre, colonnes (rubrique, unité), rubriques (chacune son code, son libellé, son unité, d'où elle vient : livrée ou de la compagnie, et renommer, le geste qui renomme une rubrique de la compagnie), gestes (copier une rubrique : sa route, sa charge, ses cases, les rubriques à copier en choix), en_tete (titre, phrase, pour : le libellé de la case qui choisit pour qui ; choix, la case des « Pour » : sa liste (liste les rend quand on l'ouvre : tous les salariés, le code vide, puis chaque métier dont la convention cite des rubriques, son code et son libellé) et celui qu'on regarde ; choisi, celui que la charge nomme (rubriques le lit avec metier ; un geste, pour son métier ; copier et renommer, pour tous) : son metier, son libelle, ses rubriques citées, chacune proposee, son geste cocher, et dit quand elle est décochée pour tous ; remettre, le geste qui remet celles de la convention, quand une est décochée)";

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Rubriques,
        geste: "Dire les rubriques, et celles proposées en tête de liste pour un métier.",
        charge: &PourQui::CHARGE,
        exemple: r#"{"metier":null}"#,
        rend: REND,
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::DessineAvance(Place::Rubriques),
    },
    Fiche {
        route: Route::RubriqueCopiee,
        geste: "Copier une rubrique sous un autre nom : elle se paie comme l'originale.",
        charge: &RubriqueACopier::CHARGE,
        exemple: r#"{"copie_de":"cachet","libelle":"Cachet de la compagnie"}"#,
        rend: REND,
        refus: &[OPERATION, MANQUE, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Rubriques),
    },
    Fiche {
        route: Route::RubriqueRenommee,
        geste: "Renommer une rubrique de la compagnie.",
        charge: &RubriqueARenommer::CHARGE,
        exemple: r#"{"code":"compagnie_1","libelle":"Cachet"}"#,
        rend: REND,
        refus: &[OPERATION, MANQUE, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Rubriques),
    },
    Fiche {
        route: Route::RubriqueProposee,
        geste: "Proposer en tête de liste une rubrique citée, ou la passer sous la barre.",
        charge: &RubriqueAProposer::CHARGE,
        exemple: r#"{"metier":null,"rubrique":"cachet","proposee":true}"#,
        rend: REND,
        refus: &[OPERATION, MANQUE, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::DessineAvance(Place::Rubriques),
    },
    Fiche {
        route: Route::RubriquesDeLaConvention,
        geste: "Remettre en tête de liste les rubriques que la convention cite.",
        charge: &PourQui::CHARGE,
        exemple: r#"{"metier":null}"#,
        rend: REND,
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Rubriques),
    },
];

charge! {
    /// La charge de `rubrique-copiee` : la rubrique copiee et le nom de la copie.
    #[derive(Debug)]
    struct RubriqueACopier {
        copie_de: CodeDeRubrique = dit("Copie de", "le code de la rubrique copiée (cachet)").rendue(),
        libelle: socle::forme::TexteDit = dit("Nom", "le nom de la copie, tel que la liste d'une ligne et le bulletin le disent"),
    }
}

charge! {
    /// La charge de `rubrique-renommee` : la rubrique de la compagnie et son nom.
    #[derive(Debug)]
    struct RubriqueARenommer {
        code: CodeDeRubrique = dit("Rubrique", "le code de la rubrique de la compagnie (compagnie_1…)"),
        libelle: socle::forme::TexteDit = dit("Nom", "son nouveau nom"),
    }
}

charge! {
    /// La charge de `rubrique-proposee` : pour qui (aucun metier : tous les salaries), la rubrique, et si elle est
    /// proposee en tete de liste. Le geste qui coche ou decoche une rubrique citee la porte telle quelle.
    #[derive(Debug, Clone, Serialize)]
    struct RubriqueAProposer {
        metier: Option<CodeEmploi> = dit("Pour", "le code du métier ; absent ou nul : tous les salariés"),
        rubrique: CodeDeRubrique = dit("Rubrique", "le code de la rubrique que la convention cite"),
        proposee: bool = dit("En tête de liste", "vrai : au-dessus de la barre ; faux : dessous"),
    }
}

charge! {
    /// La charge de `rubriques-de-la-convention` : pour qui (aucun metier : tous les salaries).
    #[derive(Debug, Serialize)]
    struct PourQui {
        metier: Option<CodeEmploi> = dit("Pour", "le code du métier ; absent ou nul : tous les salariés"),
    }
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::Rubriques => {
            let c: PourQui = charge.lire()?;
            en_json(onglet(ctx, ctx.lu.catalogues()?, c.metier.as_ref(), None)?)
        }
        Route::RubriqueCopiee => en_json(rubrique_copiee(ctx, charge.lire()?)?),
        Route::RubriqueRenommee => en_json(rubrique_renommee(ctx, charge.lire()?)?),
        Route::RubriqueProposee => en_json(rubrique_proposee(ctx, charge.lire()?)?),
        Route::RubriquesDeLaConvention => en_json(rubriques_de_la_convention(ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for OngletDesRubriques {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

const COPIER: Affiche = Affiche::new("Copier une rubrique");
const RENOMMER: Affiche = Affiche::new("Renommer");
const REMETTRE: Affiche = Affiche::new("Remettre les rubriques de la convention");

/// Ce qui designe une rubrique a son geste.
#[derive(Debug, Clone, Serialize)]
struct RubriqueDesignee {
    code: CodeDeRubrique,
}


/// Ce que montre d'abord la case du nom d'un geste : le nom de la rubrique renommee.
#[derive(Debug, Clone, Default, Serialize)]
struct NomDeDepart {
    #[serde(skip_serializing_if = "Option::is_none")]
    libelle: Option<String>,
}

/// Ce qu'offre la case « Copie de » : les rubriques qui se copient.
#[derive(Debug, Clone, Default, Serialize)]
struct RubriquesACopier {
    #[serde(skip_serializing_if = "Option::is_none")]
    copie_de: Option<Vec<Choix>>,
}

/// UNE RUBRIQUE DE L'ONGLET : son code, son nom, son unite, d'ou elle vient en mots (`de`), et le geste qui la renomme
/// quand elle est de la compagnie.
#[derive(Debug, Serialize)]
struct RubriqueDeLOnglet {
    code: CodeDeRubrique,
    libelle: String,
    unite: &'static str,
    de: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    renommer: Option<GesteDeRoute<RubriqueDesignee, NomDeDepart, RubriquesACopier>>,
}

/// UNE RUBRIQUE CITEE POUR UN « POUR » : si elle est proposee en tete de liste, le geste qui la coche ou la decoche
/// (aucun : decochee pour tous les salaries, elle ne remonte pas pour un metier), et ce qu'elle dit alors.
#[derive(Debug, Serialize)]
struct RubriqueCitee {
    code: CodeDeRubrique,
    libelle: String,
    proposee: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    cocher: Option<GesteDeRoute<RubriqueAProposer>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dit: Option<&'static str>,
}

/// UN CHOIX DE LA CASE « POUR » : tous les salaries (`metier` nul), ou un metier ; les rubriques que la convention cite
/// pour lui, et le geste qui les remet toutes au-dessus quand l'une est decochee.
#[derive(Debug, Serialize)]
struct Pour {
    metier: Option<CodeEmploi>,
    libelle: String,
    rubriques: Vec<RubriqueCitee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    remettre: Option<GesteDeRoute<PourQui>>,
}

/// « Proposées en tête de liste » : son titre, sa phrase, le libelle de la case « Pour », la case qui le choisit
/// (`choix` : la liste des « Pour », `pours`, qui se lit quand on l'ouvre, et celui qu'on regarde), et celui qu'on
/// regarde, ses rubriques citees (`choisi`).
#[derive(Debug, Serialize)]
struct EnTete {
    titre: &'static str,
    phrase: String,
    pour: &'static str,
    choix: crate::liste::CaseALaListe,
    choisi: Pour,
}

/// LES « POUR » DE L'ONGLET RUBRIQUES (`liste::ListeLongue::PoursDesRubriques`) : tous les salaries (le code vide), puis
/// chaque metier dont la convention cite des rubriques (`citees`), son code et son libelle.
pub(crate) fn pours(ctx: &Contexte) -> R<Vec<Choix>> {
    let cat = ctx.lu.catalogues()?.au(&ctx.aujourdhui)?;
    Ok(citees(ctx, &cat)?.into_iter().map(|(m, nom, _)| choix_du_pour(m.as_ref(), &nom)).collect())
}

/// Le choix d'un « Pour » : son metier, ou le code vide pour tous les salaries.
fn choix_du_pour(metier: Option<&CodeEmploi>, libelle: &str) -> Choix {
    match metier {
        Some(m) => Choix::de(m, libelle),
        None => Choix::de("", libelle),
    }
}

/// CE QUE RENDENT LES ROUTES DE L'ONGLET RUBRIQUES.
#[derive(Debug, Serialize)]
struct OngletDesRubriques {
    phrase: Phrase,
    titre: &'static str,
    colonnes: [&'static str; 2],
    rubriques: Vec<RubriqueDeLOnglet>,
    gestes: Vec<GesteDeRoute<crate::SansCharge, NomDeDepart, RubriquesACopier>>,
    en_tete: EnTete,
}

/// LES RUBRIQUES QUE LA CONVENTION CITE POUR CHAQUE « POUR » : pour un metier de la compagnie
/// (`metiers::metiers`), celles qu'elle prevoit pour lui, sa categorie et tout le personnel
/// (`engagement::minima::rubriques_prevues`) ; pour tous les salaries, chacune de celles-la, une fois. Seules celles du
/// catalogue qui se choisissent sur une carte (`Rubrique::se_choisit`) ; une copie est citee la ou son originale l'est
/// (`Rubrique::regle`), a sa place, dans l'ordre du catalogue. Un metier dont elle ne cite rien n'a pas de choix.
fn citees(ctx: &Contexte, cat: &[Rubrique]) -> R<Vec<(Option<CodeEmploi>, String, Vec<CodeDeRubrique>)>> {
    let de_la_regle = |regle: &droit::catalogue::RegleDeRubrique| cat.iter().filter(|r| r.regle() == *regle && r.se_choisit()).map(|r| r.code.clone()).collect::<Vec<_>>();
    let mut tous: Vec<CodeDeRubrique> = Vec::new();
    let mut par_metier = Vec::new();
    for m in crate::metiers::metiers(ctx)? {
        let siennes: Vec<CodeDeRubrique> = engagement::minima::rubriques_prevues(ctx, &m.code, ctx.aujourdhui)?.iter().flat_map(de_la_regle).collect();
        if siennes.is_empty() {
            continue;
        }
        for c in &siennes {
            if !tous.contains(c) {
                tous.push(c.clone());
            }
        }
        par_metier.push((Some(m.code.clone()), m.libelle.clone(), siennes));
    }
    let mut out = vec![(None, "Tous les salariés".to_string(), tous)];
    out.extend(par_metier);
    Ok(out)
}

/// L'ONGLET RUBRIQUES, « Proposées en tête de liste » pour `pour` (aucun metier : tous les salaries), sa phrase `faite`
/// (ce qu'un geste vient de faire) en tete.
fn onglet(ctx: &Contexte, catalogues: &Catalogues, pour: Option<&CodeEmploi>, faite: Option<String>) -> R<OngletDesRubriques> {
    let cat = catalogues.au(&ctx.aujourdhui)?;
    let barre = RubriquesSousLaBarre::lire(&ctx.racine)?;
    let de_la_compagnie = cat.iter().filter(|r| r.origine == OrigineDeRubrique::Compagnie).count();
    let rubriques = cat
        .iter()
        .map(|r| {
            let compagnie = r.origine == OrigineDeRubrique::Compagnie;
            let renommer = compagnie.then(|| {
                GesteDeRoute::avec_cases(Route::RubriqueRenommee, RubriqueDesignee { code: r.code.clone() }, RENOMMER, vec!["libelle"], NomDeDepart { libelle: Some(r.libelle.clone()) }, RubriquesACopier::default())
            });
            RubriqueDeLOnglet { code: r.code.clone(), libelle: r.libelle.clone(), unite: r.unite.cle(), de: if compagnie { "de la compagnie" } else { "livrée" }, renommer }
        })
        .collect();
    let copiables = cat.iter().filter(|r| r.se_choisit()).map(|r| Choix::de(&r.code, &r.libelle)).collect();
    let copier = GesteDeRoute::avec_cases(Route::RubriqueCopiee, crate::SansCharge {}, COPIER, vec!["copie_de", "libelle"], NomDeDepart::default(), RubriquesACopier { copie_de: Some(copiables) });
    let libelle = |c: &CodeDeRubrique| cat.iter().find(|r| r.code == *c).map(|r| r.libelle.clone());
    let tous = citees(ctx, &cat)?;
    let (metier, nom, codes) = match tous.into_iter().find(|(m, _, _)| m.as_ref() == pour) {
        Some(t) => t,
        None => {
            let (nom, codes) = cite_pour(ctx, &cat, pour)?;
            (pour.cloned(), nom, codes)
        }
    };
    let choisi = {
        let mut rubriques = Vec::new();
        for code in codes {
            let Some(l) = libelle(&code) else { continue };
            let pour_tous = metier.is_some() && barre.pour_tous(&code);
            let proposee = !barre.sous_la_barre(metier.as_ref(), &code);
            let cocher = (!pour_tous).then(|| GesteDeRoute::avec_cases(Route::RubriqueProposee, RubriqueAProposer { metier: metier.clone(), rubrique: code.clone(), proposee: !proposee }, Affiche::new("En tête de liste"), Vec::new(), Default::default(), Default::default()));
            rubriques.push(RubriqueCitee { code, libelle: l, proposee, cocher, dit: pour_tous.then_some("Décochée pour tous les salariés.") });
        }
        let remettre = (!barre.de(metier.as_ref()).is_empty()).then(|| GesteDeRoute::avec_cases(Route::RubriquesDeLaConvention, PourQui { metier: metier.clone() }, REMETTRE, Vec::new(), Default::default(), Default::default()));
        Pour { metier, libelle: nom, rubriques, remettre }
    };
    let phrase = match faite {
        Some(f) => socle::phrase!("{}", f),
        None => socle::phrase!(
            "Rubriques : {}, dont {} de la compagnie. Une rubrique qui manque se crée en en copiant une : elle se paie et se déclare comme l'originale, seul son nom change.",
            cat.len(),
            de_la_compagnie
        ),
    };
    Ok(OngletDesRubriques {
        phrase,
        titre: "Rubriques",
        colonnes: ["Rubrique", "Unité"],
        rubriques,
        gestes: vec![copier],
        en_tete: EnTete {
            titre: "Proposées en tête de liste",
            phrase: "Celles que la convention cite viennent en tête de la liste d'une ligne de paie. Décochée, une rubrique passe sous la barre : elle reste dans la liste.".to_string(),
            pour: "Pour",
            choix: crate::liste::CaseALaListe { liste: crate::liste::ListeLongue::PoursDesRubriques, choisi: Some(choix_du_pour(choisi.metier.as_ref(), &choisi.libelle)) },
            choisi,
        },
    })
}

/// LA SEULE ECRITURE de `config/rubriques-compagnie.json`, la version d'avant gardee. Elle rend le catalogue qui
/// s'ouvre apres elle.
fn ecrire_les_rubriques(ctx: &Contexte, r: &RubriquesDeLaCompagnie) -> R<Arc<Catalogues>> {
    let p = RUBRIQUES_COMPAGNIE.dans(&ctx.racine);
    if let Some(parent) = p.parent() {
        creer_dossier(parent)?;
    }
    sauver_avant(&p)?;
    ecrire(&p, r)?;
    mur::catalogues(&ctx.racine)
}

/// LA SEULE ECRITURE de `config/rubriques-sous-la-barre.json`, la version d'avant gardee.
fn ecrire_la_barre(ctx: &Contexte, b: &RubriquesSousLaBarre) -> R<()> {
    let p = RUBRIQUES_SOUS_LA_BARRE.dans(&ctx.racine);
    if let Some(parent) = p.parent() {
        creer_dossier(parent)?;
    }
    sauver_avant(&p)?;
    ecrire(&p, b)
}

fn rubrique_copiee(ctx: &Contexte, c: RubriqueACopier) -> R<OngletDesRubriques> {
    let avant = ctx.lu.catalogues()?;
    let mut r = avant.a_changer();
    let libelle = c.libelle.to_string();
    r.copier(&avant.au(&ctx.aujourdhui)?, &c.copie_de, &libelle)?;
    let apres = ecrire_les_rubriques(ctx, &r)?;
    onglet(ctx, &apres, None, Some(format!("Rubrique « {} » créée : elle se paie et se déclare comme celle qu'elle copie, et se propose dans la liste d'une ligne.", libelle.trim())))
}

fn rubrique_renommee(ctx: &Contexte, c: RubriqueARenommer) -> R<OngletDesRubriques> {
    let libelle = c.libelle.to_string();
    // Le meme nom, renvoye tel quel, ne change rien : rien ne s'ecrit, rien ne se refuse.
    let avant = ctx.lu.catalogues()?;
    let cat = avant.au(&ctx.aujourdhui)?;
    let actuel = cat.iter().find(|r| r.code == c.code);
    if actuel.is_some_and(|r| r.libelle.trim() == libelle.trim()) {
        return onglet(ctx, avant, None, Some("Rien n'a changé.".to_string()));
    }
    let mut r = avant.a_changer();
    r.renommer(&cat, &c.code, &libelle)?;
    let apres = ecrire_les_rubriques(ctx, &r)?;
    onglet(ctx, &apres, None, Some(format!("Rubrique renommée : « {} ».", libelle.trim())))
}

/// Le libelle de `pour` dans les choix de l'onglet, et les rubriques citees pour lui ; un metier dont la convention ne
/// cite rien n'en a aucune.
fn cite_pour(ctx: &Contexte, cat: &[droit::catalogue::Rubrique], pour: Option<&CodeEmploi>) -> R<(String, Vec<CodeDeRubrique>)> {
    let trouve = citees(ctx, cat)?.into_iter().find(|(m, _, _)| m.as_ref() == pour);
    match (trouve, pour) {
        (Some((_, nom, codes)), _) => Ok((nom, codes)),
        (None, Some(m)) => {
            let nom = crate::metiers::metiers(ctx)?.into_iter().find(|x| x.code == *m).map(|x| x.libelle).ok_or_else(|| refus(format!("Le métier {} n'est pas dans la liste des métiers de la compagnie : choisissez-en un de la liste. Rien n'est écrit.", m)))?;
            Ok((nom, Vec::new()))
        }
        (None, None) => Ok(("Tous les salariés".to_string(), Vec::new())),
    }
}

/// UNE RUBRIQUE CITEE COCHEE OU DECOCHEE pour `pour` : decochee, elle passe sous la barre de la liste d'une ligne ;
/// cochee, elle y remonte. Rien ne monte au-dessus par la main de la compagnie : une rubrique que la convention ne cite
/// pas pour `pour` reste sous la barre, et rien ne s'ecrit.
fn rubrique_proposee(ctx: &Contexte, c: RubriqueAProposer) -> R<OngletDesRubriques> {
    let compagnie = ctx.lu.catalogues()?;
    let cat = compagnie.au(&ctx.aujourdhui)?;
    let Some(r) = cat.iter().find(|r| r.code == c.rubrique) else {
        return Err(refus("Cette rubrique n'est pas au catalogue : choisissez-la dans la liste. Rien n'est écrit."));
    };
    let (pour, codes) = cite_pour(ctx, &cat, c.metier.as_ref())?;
    if !codes.contains(&c.rubrique) {
        return onglet(ctx, compagnie, c.metier.as_ref(), Some(format!("« {} » n'est pas citée par la convention pour « {} » : elle reste sous la barre. Rien n'est écrit.", r.libelle, pour)));
    }
    let mut barre = RubriquesSousLaBarre::lire(&ctx.racine)?;
    if c.metier.is_some() && barre.pour_tous(&c.rubrique) {
        return Err(refus(format!("« {} » est décochée pour tous les salariés : cochez-la d'abord pour tous. Rien n'est écrit.", r.libelle)));
    }
    if barre.sous_la_barre(c.metier.as_ref(), &c.rubrique) == !c.proposee {
        return onglet(ctx, compagnie, c.metier.as_ref(), Some("Rien n'a changé.".to_string()));
    }
    barre.poser(c.metier.as_ref(), &c.rubrique, c.proposee);
    ecrire_la_barre(ctx, &barre)?;
    let ou = if c.proposee { "en tête de la liste" } else { "sous la barre" };
    onglet(ctx, compagnie, c.metier.as_ref(), Some(format!("« {} » se propose {} pour « {} ».", r.libelle, ou, pour)))
}

/// TOUTES LES RUBRIQUES QUE LA CONVENTION CITE POUR `pour` remises en tete de la liste (« Remettre les rubriques de la
/// convention » remet ce que la case « Pour » montre).
fn rubriques_de_la_convention(ctx: &Contexte, c: PourQui) -> R<OngletDesRubriques> {
    let compagnie = ctx.lu.catalogues()?;
    let (pour, _) = cite_pour(ctx, &compagnie.au(&ctx.aujourdhui)?, c.metier.as_ref())?;
    let mut barre = RubriquesSousLaBarre::lire(&ctx.racine)?;
    if barre.de(c.metier.as_ref()).is_empty() {
        return onglet(ctx, compagnie, c.metier.as_ref(), Some("Rien n'a changé.".to_string()));
    }
    barre.remettre(c.metier.as_ref());
    ecrire_la_barre(ctx, &barre)?;
    onglet(ctx, compagnie, c.metier.as_ref(), Some(format!("Les rubriques de la convention sont remises en tête de la liste pour « {} ».", pour)))
}
