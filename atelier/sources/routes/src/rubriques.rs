//! Configuration › Rubriques (sous « Avancé ») : toutes les rubriques du catalogue de la compagnie, la copie d'une
//! rubrique et le nom d'une rubrique de la compagnie (Leandre, 02/12/2026, #784 : une compagnie qui veut « Cachet » plutot
//! que « Cachet de représentation » copie et renomme), et celles que la convention cite, proposees en tete de la liste
//! d'une ligne de paie, que la compagnie peut passer sous la barre (`engagement::proposees::RubriquesSousLaBarre`).

use serde::Serialize;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Route, FORME, MANQUE, OPERATION};
use crate::ecran::{ApresLeGeste, EcranRendu, EnregistrerLEcran, RangDeLEcran};
use crate::fiches::CaseDeLaFiche;
use crate::Encart;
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
const REND: &str = "phrase (d'un geste : ce qu'il vient de faire), apres (poser_l_ecran), l'écran des rubriques : encarts, gestes (copier une rubrique : les rubriques à copier en choix), rangs (les rubriques de la compagnie, chacune le geste qui la renomme ; « Pour » qui l'on regarde, le geste qui en choisit un autre (sa case : la liste des « Pour », que liste rend quand on l'ouvre : tous les salariés, le code vide, puis chaque métier dont la convention cite des rubriques), et celui qui remet les rubriques de la convention, quand une est décochée), cases (une coche par rubrique citée pour lui, sous son code, cochée quand elle est en tête de liste ; fermée quand elle est décochée pour tous), enregistrer (rubriques-proposees), tableaux (toutes les rubriques : leur unité, et qui l'a créée : PuppetPaie ou la compagnie)";

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Rubriques,
        geste: "Dire les rubriques, et celles proposées en tête de liste pour un métier.",
        charge: &PourQui::CHARGE,
        exemple: r#"{"metier":null}"#,
        rend: REND,
        refus: &[OPERATION, FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::RenduAvance(Place::Configuration(droit::page::PageDeLaConfiguration::Rubriques)),
    },
    Fiche {
        route: Route::RubriqueCopiee,
        geste: "Copier une rubrique sous un autre nom : elle se paie comme l'originale.",
        charge: &RubriqueACopier::CHARGE,
        exemple: r#"{"copie_de":"cachet","libelle":"Cachet de la compagnie","metier":null}"#,
        rend: REND,
        refus: &[OPERATION, MANQUE, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Rubriques)),
    },
    Fiche {
        route: Route::RubriqueRenommee,
        geste: "Renommer une rubrique de la compagnie.",
        charge: &RubriqueARenommer::CHARGE,
        exemple: r#"{"code":"compagnie_1","libelle":"Cachet","metier":null}"#,
        rend: REND,
        refus: &[OPERATION, MANQUE, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Rubriques)),
    },
    Fiche {
        route: Route::RubriquesProposees,
        geste: "Proposer en tête de liste des rubriques citées, ou les passer sous la barre.",
        charge: &RubriquesAProposer::CHARGE,
        exemple: r#"{"metier":null,"proposees":{"cachet":true}}"#,
        rend: REND,
        refus: &[OPERATION, MANQUE, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Rubriques)),
    },
    Fiche {
        route: Route::RubriquesDeLaConvention,
        geste: "Remettre en tête de liste les rubriques que la convention cite.",
        charge: &PourQui::CHARGE,
        exemple: r#"{"metier":null}"#,
        rend: REND,
        refus: &[OPERATION, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Rubriques)),
    },
];

charge! {
    /// La charge de `rubrique-copiee` : la rubrique copiee, le nom de la copie, et le « Pour » qu'on regardait, que
    /// l'ecran rendu garde.
    #[derive(Debug)]
    struct RubriqueACopier {
        copie_de: CodeDeRubrique = dit("Copie de", "le code de la rubrique copiée (cachet)").rendue(),
        libelle: socle::forme::TexteDit = dit("Nom", "le nom de la copie, tel que la liste d'une ligne et le bulletin le disent"),
        metier: Option<CodeEmploi> = dit("Pour", "le « Pour » que l'écran rendu garde : le code du métier ; absent ou nul : tous les salariés"),
    }
}

charge! {
    /// La charge de `rubrique-renommee` : la rubrique de la compagnie, son nom, et le « Pour » qu'on regardait.
    #[derive(Debug)]
    struct RubriqueARenommer {
        code: CodeDeRubrique = dit("Rubrique", "le code de la rubrique de la compagnie (compagnie_1…)"),
        libelle: socle::forme::TexteDit = dit("Nom", "son nouveau nom"),
        metier: Option<CodeEmploi> = dit("Pour", "le « Pour » que l'écran rendu garde : le code du métier ; absent ou nul : tous les salariés"),
    }
}

charge! {
    /// La charge de `rubriques-proposees` : pour qui (aucun metier : tous les salaries), et les coches de l'ecran.
    #[derive(Debug)]
    struct RubriquesAProposer {
        metier: Option<CodeEmploi> = dit("Pour", "le code du métier ; absent ou nul : tous les salariés"),
        proposees: std::collections::BTreeMap<CodeDeRubrique, bool> = dit("En tête de liste", "{code de la rubrique citée: vrai pour la proposer au-dessus de la barre, faux pour la passer dessous} ; une rubrique absente ne change pas"),
    }
}

charge! {
    /// La charge de `rubriques-de-la-convention` : pour qui (aucun metier : tous les salaries).
    #[derive(Debug, Clone, Serialize)]
    struct PourQui {
        metier: Option<CodeEmploi> = dit("Pour", "le code du métier, parmi ceux que l’écran offre ; absent ou nul : tous les salariés").rendue(),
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
        Route::RubriquesProposees => en_json(rubriques_proposees(ctx, charge.lire()?)?),
        Route::RubriquesDeLaConvention => en_json(rubriques_de_la_convention(ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for OngletDesRubriques {
    fn phrase(&self) -> Option<&Phrase> {
        self.phrase.as_ref()
    }
}

const COPIER: Affiche = Affiche::new("Copier une rubrique");
const RENOMMER: Affiche = Affiche::new("Renommer");
const REMETTRE: Affiche = Affiche::new("Remettre les rubriques de la convention");
const CHOISIR: Affiche = Affiche::new("Changer");
const ENREGISTRER: Affiche = Affiche::new("Enregistrer");

/// Le champ de la charge de `rubriques-proposees` ou vont les coches de l'ecran, une par rubrique citee, sous son code.
const PROPOSEES: &str = "proposees";

/// Le bloc des rubriques de la compagnie, chacune avec le geste qui la renomme.
const DE_LA_COMPAGNIE: &str = "Rubriques de la compagnie";

/// Le bloc des rubriques proposees en tete de la liste d'une ligne.
const EN_TETE: &str = "Proposées en tête de liste";
/// Le bloc des coches : les rubriques que la convention cite pour le « Pour ».
const CITEES: &str = "Citées par la convention";

/// Ce que dit le « Pour » qu'on regarde.
const CE_QUI_EST_EN_TETE: &str = "Celles que la convention cite viennent en tête de la liste d'une ligne de paie. Décochée, une rubrique passe sous la barre : elle reste dans la liste.";

/// Ce que dit une rubrique decochee pour tous les salaries, sur la coche d'un metier.
const DECOCHEE_POUR_TOUS: &str = "Décochée pour tous les salariés.";

/// Ce que l'ecran dit en tete.
const COPIE: &str = "Une rubrique qui manque se crée en en copiant une : elle se paie et se déclare comme l'originale, seul son nom change.";

/// Ce qui designe une rubrique a son geste, et le « Pour » que l'ecran garde.
#[derive(Debug, Clone, Serialize)]
struct RubriqueDesignee {
    code: CodeDeRubrique,
    metier: Option<CodeEmploi>,
}

/// LA CHARGE QUE L'ECRAN DES RUBRIQUES DONNE A SES GESTES : la rubrique de la compagnie a renommer, ou pour qui (copier
/// une rubrique, choisir un autre « Pour », remettre les rubriques de la convention) ; chacun garde le « Pour » qu'on
/// regarde.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum ChargeDesRubriques {
    Rubrique(RubriqueDesignee),
    Pour(PourQui),
}

/// Ce que montrent d'abord les cases d'un geste : le nom de la rubrique renommee, le « Pour » qu'on regarde.
#[derive(Debug, Clone, Default, Serialize)]
struct ValeursDesRubriques {
    #[serde(skip_serializing_if = "Option::is_none")]
    libelle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    metier: Option<String>,
}

/// Ce qu'offrent les cases d'un geste qui se choisissent : les rubriques qui se copient (« Copie de ») ; les « Pour »,
/// une liste longue (`liste::ListeLongue::PoursDesRubriques`) qui se lit quand on l'ouvre.
#[derive(Debug, Clone, Default, Serialize)]
struct ChoixDesRubriques {
    #[serde(skip_serializing_if = "Option::is_none")]
    copie_de: Option<Vec<Choix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    metier: Option<crate::liste::CaseALaListe>,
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

/// CE QUE RENDENT LES ROUTES DE L'ONGLET RUBRIQUES : la phrase, et l'ecran, qui se pose a la place de celui ou le geste
/// s'est fait (`apres`).
#[derive(Debug, Serialize)]
struct OngletDesRubriques {
    /// Ce qu'un geste vient de faire ; l'ecran qu'on lit n'en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    phrase: Option<Phrase>,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDesRubriques, CodeDeRubrique, ValeursDesRubriques, ChoixDesRubriques>,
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

/// L'ECRAN DES RUBRIQUES, « Proposées en tête de liste » pour `pour` (aucun metier : tous les salaries), sa phrase
/// `faite` (ce qu'un geste vient de faire) en tete : le geste qui copie une rubrique ; les rubriques de la compagnie,
/// chacune le geste qui la renomme ; pour qui l'on regarde, le geste qui en choisit un autre et celui qui remet les
/// rubriques de la convention quand l'une est decochee ; une coche par rubrique citee (decochee pour tous les salaries,
/// elle ne se coche pas pour un metier, et le dit) et le geste qui les enregistre ; puis toutes les rubriques, en
/// tableau.
fn onglet(ctx: &Contexte, catalogues: &Catalogues, pour: Option<&CodeEmploi>, faite: Option<String>) -> R<OngletDesRubriques> {
    use socle::ecran::{ColonneRendue, EtatDEcran, TableauRendu};
    let cat = catalogues.au(&ctx.aujourdhui)?;
    let barre = RubriquesSousLaBarre::lire(&ctx.racine)?;
    let mut rangs = Vec::new();
    for r in cat.iter().filter(|r| r.origine == OrigineDeRubrique::Compagnie) {
        let renommer = GesteDeRoute::avec_cases(
            Route::RubriqueRenommee,
            ChargeDesRubriques::Rubrique(RubriqueDesignee { code: r.code.clone(), metier: pour.cloned() }),
            RENOMMER,
            vec!["libelle"],
            ValeursDesRubriques { libelle: Some(r.libelle.clone()), metier: None },
            ChoixDesRubriques::default(),
        );
        rangs.push(RangDeLEcran { fait: None, ouvre_le_papier: None, pastille_ouvre: None, papiers: Vec::new(), bloc: Some(DE_LA_COMPAGNIE.to_string()), titre: r.libelle.clone(), dit: Vec::new(), pastille: None, etat: None, montre: None, dossiers: Vec::new(), gestes: vec![renommer], deplie: None, ouvre: None, actions: Vec::new(), coche: None, redire: None, remplir: None });
    }
    let copiables = cat.iter().filter(|r| r.se_choisit()).map(|r| Choix::de(&r.code, &r.libelle)).collect();
    let copier = GesteDeRoute::avec_cases(Route::RubriqueCopiee, ChargeDesRubriques::Pour(PourQui { metier: pour.cloned() }), COPIER, vec!["copie_de", "libelle"], ValeursDesRubriques::default(), ChoixDesRubriques { copie_de: Some(copiables), metier: None }).secondaire();
    let libelle = |c: &CodeDeRubrique| cat.iter().find(|r| r.code == *c).map(|r| r.libelle.clone());
    let tous = citees(ctx, &cat)?;
    let (metier, nom, codes) = match tous.into_iter().find(|(m, _, _)| m.as_ref() == pour) {
        Some(t) => t,
        None => {
            let (nom, codes) = cite_pour(ctx, &cat, pour)?;
            (pour.cloned(), nom, codes)
        }
    };
    let mut cases = Vec::new();
    for code in codes {
        let Some(l) = libelle(&code) else { continue };
        let pour_tous = metier.is_some() && barre.pour_tous(&code);
        let proposee = !barre.sous_la_barre(metier.as_ref(), &code);
        let case = CaseDeLaFiche::coche(code.clone(), l, String::new(), proposee).dans_le_bloc(CITEES);
        cases.push(match pour_tous {
            true => case.fermee(DECOCHEE_POUR_TOUS.to_string()),
            false => case,
        });
    }
    let choisir = GesteDeRoute::avec_cases(
        Route::Rubriques,
        // La case dit pour qui ; vide, tous les salaries.
        ChargeDesRubriques::Pour(PourQui { metier: None }),
        CHOISIR,
        Vec::new(),
        ValeursDesRubriques { libelle: None, metier: metier.as_ref().map(ToString::to_string) },
        ChoixDesRubriques { copie_de: None, metier: Some(crate::liste::CaseALaListe { liste: crate::liste::ListeLongue::PoursDesRubriques, choisi: Some(choix_du_pour(metier.as_ref(), &nom)) }) },
    )
    // Choisir dans la liste « Pour » relit l'ecran pour qui l'on a choisi : la case dit pour qui, le rang ne le redit pas.
    .en_liste("metier");
    let mut gestes_du_pour = vec![choisir];
    if !barre.de(metier.as_ref()).is_empty() {
        gestes_du_pour.push(GesteDeRoute::avec_cases(Route::RubriquesDeLaConvention, ChargeDesRubriques::Pour(PourQui { metier: metier.clone() }), REMETTRE, Vec::new(), Default::default(), Default::default()));
    }
    rangs.push(RangDeLEcran { fait: None, ouvre_le_papier: None, pastille_ouvre: None, papiers: Vec::new(), bloc: Some(EN_TETE.to_string()), titre: String::new(), dit: vec![CE_QUI_EST_EN_TETE.to_string()], pastille: None, etat: None, montre: None, dossiers: Vec::new(), gestes: gestes_du_pour, deplie: None, ouvre: None, actions: Vec::new(), coche: None, redire: None, remplir: None });
    let tableau = TableauRendu::de_lignes(
        vec![ColonneRendue::de_texte("Rubrique"), ColonneRendue::de_texte("Unité"), ColonneRendue::discrete("Créée par")],
        cat.iter().map(|r| vec![Some(r.libelle.clone()), Some(r.unite.cle().to_string()), Some(if r.origine == OrigineDeRubrique::Compagnie { "la compagnie" } else { "PuppetPaie" }.to_string())]),
    )
    .intitule("Toutes les rubriques");
    let phrase = faite.map(|f| socle::phrase!("{}", f));
    let encarts = vec![Encart::de(EtatDEcran::Information, "", COPIE)];
    let enregistrer = Some(EnregistrerLEcran::de(Route::RubriquesProposees, ChargeDesRubriques::Pour(PourQui { metier }), PROPOSEES, ENREGISTRER));
    let ecran = EcranRendu { encarts, gestes: vec![copier], rangs, cases, disposition: crate::ecran::DispositionDesCases::BlocsReplies { chercher: crate::ecran::CHERCHER }, tableaux: vec![tableau], enregistrer, ..EcranRendu::vide() };
    Ok(OngletDesRubriques { phrase, apres: ApresLeGeste::PoserLEcran, ecran })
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
    onglet(ctx, &apres, c.metier.as_ref(), Some(format!("Rubrique « {} » créée : elle se paie et se déclare comme celle qu'elle copie, et se propose dans la liste d'une ligne.", libelle.trim())))
}

fn rubrique_renommee(ctx: &Contexte, c: RubriqueARenommer) -> R<OngletDesRubriques> {
    let libelle = c.libelle.to_string();
    // Le meme nom, renvoye tel quel, ne change rien : rien ne s'ecrit, rien ne se refuse.
    let avant = ctx.lu.catalogues()?;
    let cat = avant.au(&ctx.aujourdhui)?;
    let actuel = cat.iter().find(|r| r.code == c.code);
    if actuel.is_some_and(|r| r.libelle.trim() == libelle.trim()) {
        return onglet(ctx, avant, c.metier.as_ref(), Some("Rien n'a changé.".to_string()));
    }
    let mut r = avant.a_changer();
    r.renommer(&cat, &c.code, &libelle)?;
    let apres = ecrire_les_rubriques(ctx, &r)?;
    onglet(ctx, &apres, c.metier.as_ref(), Some(format!("Rubrique renommée : « {} ».", libelle.trim())))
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

/// Ce que chaque coche de l'ecran des rubriques dit, sous le code de sa rubrique : en tete de liste ou non.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for std::collections::BTreeMap<CodeDeRubrique, bool> {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::Objet;
}

/// DES RUBRIQUES CITEES COCHEES OU DECOCHEES pour `metier` : decochee, une rubrique passe sous la barre de la liste
/// d'une ligne ; cochee, elle y remonte. Rien ne monte au-dessus par la main de la compagnie : une rubrique que la
/// convention ne cite pas pour lui se refuse, et rien ne s'ecrit. Rien de change n'ecrit rien.
fn rubriques_proposees(ctx: &Contexte, c: RubriquesAProposer) -> R<OngletDesRubriques> {
    let compagnie = ctx.lu.catalogues()?;
    let cat = compagnie.au(&ctx.aujourdhui)?;
    let (pour, codes) = cite_pour(ctx, &cat, c.metier.as_ref())?;
    let mut barre = RubriquesSousLaBarre::lire(&ctx.racine)?;
    let mut changees = 0;
    for (code, proposee) in &c.proposees {
        let Some(r) = cat.iter().find(|r| r.code == *code) else {
            return Err(refus("Cette rubrique n'est pas au catalogue : choisissez-la dans la liste. Rien n'est écrit."));
        };
        if !codes.contains(code) {
            return Err(refus(format!("« {} » n'est pas citée par la convention pour « {} » : elle reste sous la barre. Rien n'est écrit.", r.libelle, pour)));
        }
        if barre.sous_la_barre(c.metier.as_ref(), code) == !*proposee {
            continue;
        }
        if c.metier.is_some() && barre.pour_tous(code) {
            return Err(refus(format!("« {} » est décochée pour tous les salariés : cochez-la d'abord pour tous. Rien n'est écrit.", r.libelle)));
        }
        barre.poser(c.metier.as_ref(), code, *proposee);
        changees += 1;
    }
    if changees == 0 {
        return onglet(ctx, compagnie, c.metier.as_ref(), Some("Rien n'a changé.".to_string()));
    }
    ecrire_la_barre(ctx, &barre)?;
    onglet(ctx, compagnie, c.metier.as_ref(), Some(format!("Rubriques proposées en tête de liste pour « {} » : {}.", pour, socle::ecran::compte(changees, "changée", "changées"))))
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
