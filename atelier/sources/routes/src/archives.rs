//! Les routes des Exports : ce qui reste d'une annee de paies (le dossier d'un salarie, les exports et leur logiciel
//! comptable, les droits des intermittents), et ce qui part d'elles (le dossier par courriel, la regularisation de la
//! CASC-SVP).

use droit::fiche::QuiSeRemplit;
use droit::fiche::Lue as _;
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use serde::Serialize;

use compagnie::preuve::{verifier_preuve, Preuve};
use crate::importation::casc::{marquer_regularise, RegularisationNotee};
use crate::dossier_salarie::{construire, DemandeDeDossier, Dossier, DossierEnvoye, DossierRendu, RangementDuDossier, UnFichierParSalarie};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use compagnie::INTERFACE;
use crate::SansCharge;
use socle::mois::{Annee, Mois};
use crate::catalogue::{Acte, Affiche, Forme, Fiche, Refus, FORME, MANQUE, OPERATION};
use crate::declaration::{charge, cle, dit, Legende, ParSaForme, ValeurDeLaCharge};
use crate::imprevus::GesteDeRoute;
use crate::catalogue::Route;
use crate::documents::{client_courriel, expediteur_de, refus, Ouvrir};

use documents::etats_compta::ChoixCompta;
use documents::plan_comptable::{controler_plan, tables, BesoinDExport, EtatDExport, FormatDExport, LogicielComptable, RegroupementDEtat};
use droit::contexte::Contexte;
use envois::envoi::{self, Message};
use envois::ligne_d_envoi::{en_liste, noter, noter_echec_d_envoi, par_courriel};
use envois::journal;
use socle::date::Jour;
use socle::echec::{Classe, R};
use socle::fichiers::NomDeFichier;
use socle::ecran::{ColonneRendue, RangeeRendue, SorteDeRangee, TableauRendu};
use socle::html::courriel_en_html;
use crate::catalogue::{Ecran, Place};
use crate::ecran::{ApresLeGeste, EcranRendu, RangDeLEcran};

const ANNEE: Legende = dit("Année", "l'année, AAAA");
/// La periode d'un etat, que `exports-periodes` offre pour chaque etat (`catalogue::Forme::Periode`).
const PERIODE_D_EXPORT: Legende = dit("Quand", "un mois, une année, ou toutes les années : une de celles que exports-periodes offre pour l'état");
/// La periode d'un dossier, que `dossier-formes` offre (`catalogue::Forme::Periode`).
pub(crate) const PERIODE: Legende = dit("Quand", "un mois, une année, ou toutes les années : une de celles que dossier-formes offre");
/// Les salaries d'un dossier : ceux qu'on coche, au moins un ; rien de coche ne vaut pas tous.
pub(crate) const SALARIES_DU_DOSSIER: Legende = dit("Salariés", "les clés des salariés cochés, au moins un, parmi ceux que dossier-formes offre");
/// Ce que porte un dossier : les sortes cochees, au moins une ; toutes le sont d'avance.
pub(crate) const SORTES_DU_DOSSIER: Legende = dit("Sortes de documents", "les sortes de documents cochées (bulletins, contrats…), au moins une");
const ANALYTIQUE: Legende = dit("Par spectacle", "vrai : par spectacle");
const REGROUPEMENT_D_EXPORT: Legende = dit("Regroupement", "le regroupement des lignes, parmi ceux que l'état propose (exports-periodes)");
const FORMAT_D_EXPORT: Legende = dit("Format", "le format du fichier, parmi ceux que l'état propose (exports-periodes)");
const COORDONNEES_D_EXPORT: Legende = dit("Coordonnées", "vrai : les coordonnées des salariés, quand l'état les propose");
const LOGICIEL_D_EXPORT: Legende = dit("Logiciel du comptable", "le logiciel du comptable, pour les écritures comptables : il fixe le format");

/// Une lecture des Exports, sans charge : un rang de l'ecran des exports se deplie sur elle.
const fn lecture(route: Route, geste: &'static str, rend: &'static str) -> Fiche {
    Fiche { route, geste, charge: &SansCharge::CHARGE, exemple: "{}", rend, refus: &[OPERATION], acte: Acte::Lit, phrase: 0, ecran: Ecran::Deplie(Place::Exports) }
}

/// Un geste des Exports : un ecran des exports le rend.
const GESTE: Ecran = Ecran::Geste(Place::Exports);

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        charge: &ChargeDossierFormes::CHARGE,
        ecran: Ecran::Rendu(Place::Exports),
        ..lecture(Route::ExportsEcran, "L'écran des exports : ce qu'on envoie, ce qu'on paie, ce qu'on garde.", "un rang par besoin, son nom et ce qu'on y trouve, chacun se dépliant sur sa lecture : chaque besoin des états que la compagnie a (exports-periodes : le comptable, les salaires, les caisses, les contributions de l'année, ce qu'on garde), les papiers d'un salarié (dossier-formes, le salarié dit coché), les heures d'un intermittent (droits)")
    },
    Fiche {
        charge: &ChargeDossierFormes::CHARGE,
        ..lecture(Route::DossierFormes, "Dire ce que peut porter le dossier d'un salarié : catégories, périodes.", "l'écran du dossier : ses cases (les salariés, le salarié dit coché ; la période, la dernière année ; les sortes de pièces, toutes cochées), puis ses gestes, qui partent avec elles (l'aperçu, l'écrire, et l'envoyer quand une boîte est posée, avec la demande du mot de passe)")
    },
    Fiche {
        charge: &ChargeDesEtats::CHARGE,
        exemple: r#"{"besoin":"salaires"}"#,
        ..lecture(Route::ExportsPeriodes, "Dire ce qui s'exporte pour un besoin : ses états, leurs périodes et formats.", "l'écran des états du besoin : l'état ouvert (celui que la charge dit, sinon le premier du besoin), ses cases (période, regroupement, logiciel du comptable et analytique, format quand aucun logiciel ne le fixe, coordonnées), montrant ce que la charge en dit, sinon ce qu'il propose et le logiciel retenu, et relues à chaque case changée ; ce que le plan comptable ne tient pas dans le format du logiciel ; son aperçu (exporter-apercu) et le geste qui l'écrit (exporter), qui partent avec les cases et portent ce qu'elles montrent (valeurs) ; sous eux, les libellés trop longs pour le format, quand il y en a, en un rang qui se déplie sur libelles-courts, puis, le besoin ouvert sans état dit, chacun de ses autres états, ce qu'il porte, en un rang qui se déplie sur lui ; aucun mois payé : rien à exporter")
    },
    Fiche {
        route: Route::CascRegularise,
        geste: "Noter régularisée, hors DSN, la CASC-SVP d'une année de mois importés.",
        charge: &ChargeCascRegularise::CHARGE,
        exemple: r#"{"annee":2025,"vire_le":"2026-11-02","montant":"1.12"}"#,
        rend: "la régularisation notée : année, mois, montant, calculé, vire_le",
        refus: &[OPERATION, FORME, MANQUE],
        acte: Acte::Ecrit,
        phrase: 0,
        // `exporter` la rend en geste, une annee par geste, dans la regularisation CASC-SVP.
        ecran: Ecran::Geste(Place::Exports),
    },
    Fiche {
        route: Route::Exporter,
        geste: "Exporter un état (livre de paie, charges…) en tableau ou en fichier.",
        charge: &ChargeExporter::CHARGE,
        exemple: r#"{"etat":"livre-de-paie","periode":"2026-11","regroupement":"salarie","format":"csv"}"#,
        rend: "l'état, et le fichier écrit (fichier_ecrit : celui du livre ou du tableau, et sa boîte : le télécharger, ou ouvrir son dossier ; pour l'état des virements, avec lui le fichier pour la banque, avec : le télécharger) ; l'écran de ce qu'il dit et de son tableau (la régularisation CASC-SVP : ses étapes, ses gestes, dont l'envoi, une date par année ; encarts : chaque paie restée hors du journal comptable, avec la case qui la règle, remplir), qui se pose sous les gestes de l'écran des états (apres : poser_dessous) ; les écritures comptables écrites retiennent le logiciel du comptable et l'analytique qu'elles disent (config/compta.json ; rien de dit : aucun logiciel), que l'écran des états propose ensuite",
        refus: &[OPERATION, MANQUE],
        acte: Acte::Ecrit,
        phrase: 0,
        // `apercu` la rend aussi en geste, sous le mois : « Préparer les virements » (`geste_des_virements`).
        ecran: GESTE,
    },
    Fiche {
        route: Route::ExporterApercu,
        geste: "Montrer un état (livre de paie, charges…) en tableau, sans rien écrire.",
        charge: &ChargeExporter::CHARGE,
        exemple: r#"{"etat":"livre-de-paie","periode":"2026-11","regroupement":"salarie","format":"csv"}"#,
        rend: "ce que rend exporter, sans fichier écrit : l'état, l'écran de ce qu'il dit et de son tableau, qui se pose sous les gestes de l'écran des états (apres : poser_dessous)",
        refus: &[OPERATION, MANQUE],
        acte: Acte::Lit,
        phrase: 0,
        // L'ecran des etats (`exports-periodes`) la rend en geste, « Aperçu ».
        ecran: GESTE,
    },
    Fiche {
        route: Route::DossierEnvoyer,
        geste: "Refaire le dossier de chaque salarié choisi et le lui envoyer par courriel.",
        charge: &ChargeDossierEnvoyer::CHARGE,
        exemple: r#"{"salaries":["FULLER"],"periode":"2026-11","categories":["bulletins"]}"#,
        rend: "le dossier, et envoi (partis)",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel, tapé par un humain au moment de l'envoi ; rien n'est écrit" },
            OPERATION,
        ],
        acte: Acte::Engage,
        phrase: 0,
        ecran: GESTE,
    },
    Fiche {
        route: Route::Droits,
        geste: "Dire les heures et cachets cumulés d'un intermittent (annexes 8 et 10).",
        charge: &ChargeDroits::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "phrase (ce que vaut ce compte), et l'écran : la liste des intermittents dont un engagement est connu ; celui choisi, son rang (son nom et sa fenêtre, ses comptes, où il en est, ses notes) et le tableau du mois",
        refus: &[OPERATION, FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Deplie(Place::Exports),
    },
    Fiche {
        route: Route::CascEnvoyer,
        geste: "Envoyer à Audiens et au CASC-SVP la régularisation des mois importés.",
        charge: &ChargeCasc::CHARGE,
        exemple: r#"{"vire_le":{"2025":"2026-11-02"}}"#,
        rend: "partis (les destinataires), expediteur, periode, total, annees (les régularisations notées), eml",
        refus: &[
            Refus { classe: Classe::PreuveInsuffisante, corriger: "le mot de passe du logiciel, tapé par un humain ; rien n'est parti" },
            Refus { classe: Classe::BoiteAbsente, corriger: "poser la boîte courriel (Configuration, Mots de passe)" },
            Refus { classe: Classe::Refuse, corriger: "la date du virement fait, ou l'année que la phrase nomme ; rien n'est parti" },
        ],
        acte: Acte::Engage,
        phrase: 0,
        // `exporter` la rend en geste dans la regularisation CASC-SVP, la boite posee : une date par annee.
        ecran: Ecran::Geste(Place::Exports),
    },
];

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::DossierFormes => {
            let c: ChargeDossierFormes = charge.lire()?;
            en_json(dossier_formes(ctx, c.salarie)?)
        }
        Route::ExportsEcran => {
            let c: ChargeDossierFormes = charge.lire()?;
            en_json(ecran_des_exports(ctx, c.salarie)?)
        }
        Route::ExportsPeriodes => en_json(exports_periodes(ctx, &charge.lire()?)?),
        Route::CascRegularise => en_json(casc_regularise(ctx, charge.lire()?)?),
        Route::Exporter => en_json(exporter(ctx, &charge.lire()?, true)?),
        Route::ExporterApercu => en_json(exporter(ctx, &charge.lire()?, false)?),
        Route::DossierEnvoyer => en_json(dossier_envoyer(ctx, charge.lire()?, charge.mot_de_passe(), &mut || client_courriel(ctx))?),
        Route::CascEnvoyer => en_json(casc_envoyer(ctx, charge.lire()?, charge.mot_de_passe(), &mut || client_courriel(ctx))?),
        Route::Droits => en_json(droits(ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// La phrase de chaque reponse de ce module, en tete de ce qu'elle rend.
macro_rules! dite {
    ($($t:ty),*) => {
        $(impl Dite for $t {
            fn phrase(&self) -> &Phrase {
                &self.phrase
            }
        })*
    };
}

dite!(FormesDuDossier, EcranDesExports, EtatsAExporter, CascNotee, EtatExporte, CascEnvoyee, Droits);

/// Les pieces du mois a ouvrir ou a remettre a la main : les PDF de `sorties/<mois>/envoi/`, chacune seule (jamais le PDF
/// a imprimer, qui reunit celles de plusieurs salaries : ce fichier n'est la piece de personne).
pub(crate) fn pieces_de_l_envoi(ctx: &Contexte, mois: Mois) -> R<Vec<String>> {
    documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?
        .noms(documents::DossierDuMois::Envoi)?
        .into_iter()
        .map(String::from)
        .filter(|nom| nom.ends_with(".pdf"))
        .filter(|nom| !matches!(documents::SorteDePieceProduite::du_nom(nom), Some((documents::SorteDePieceProduite::Impression, _))))
        .map(Ok)
        .collect()
}

/// Le refus d'un fichier des sorties d'un mois (`chemin`, depuis `sorties/<mois>/`) dont le nom ne dit pas de salarie
/// (`<Piece>__<etiquette>.pdf`) : le moteur ne l'a pas ecrit.
pub(crate) fn piece_etrangere(chemin: &str) -> socle::echec::Echec {
    socle::refus!("`{}` n'est pas un document du moteur : son nom ne dit pas de quel salarié il est. Le retirer de ce dossier.", chemin)
}

// -------------------------------------------------------------- dossier-formes


/// Les mois qu'il y a matiere a exporter (`documents::etats_paie::mois_disponibles`), dans l'ordre.
fn mois_disponibles(ctx: &Contexte) -> R<Vec<Mois>> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let porteurs = compagnie::etat_dsn::porteurs_des_corrections(ctx, &journal, None)?;
    Ok(documents::etats_paie::mois_disponibles(ctx, &journal.departs, &porteurs)?.into_keys().collect())
}

/// Les années des mois, de la plus récente à la plus ancienne.
fn annees_de(dispo: &[Mois]) -> Vec<Annee> {
    let mut annees: Vec<Annee> = dispo.iter().map(|m| m.annee()).collect::<HashSet<_>>().into_iter().collect();
    annees.sort();
    annees.reverse();
    annees
}

/// Un geste sur le dossier d'un salarie : l'apercu, l'ecrire (`dossier-salarie`), l'envoyer (`dossier-envoyer`, une
/// boite posee : il exige le mot de passe du logiciel). Leurs cases se saisissent ensemble, une fois chacune ; chaque
/// geste n'en prend que les siennes.
pub(crate) type GesteDuDossier = GesteDeRoute<CeQueLeGesteFixe, SansCharge, SansCharge>;

/// Ce que la charge d'un geste du dossier porte avant ses cases : l'apercu, pour le geste qui ne fait que regarder.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CeQueLeGesteFixe {
    #[serde(skip_serializing_if = "Option::is_none")]
    apercu: Option<bool>,
}

/// Ce que les cases du dossier montrent d'abord : la derniere annee qu'il y a matiere a exporter, le salarie dont on
/// vient (« Exporter ses documents » de sa fiche) coche, aucun sinon, et toutes les sortes de pieces cochees ; apres
/// un geste, ce qu'il vient de faire.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ValeursDuDossier {
    #[serde(skip_serializing_if = "Option::is_none")]
    periode: Option<socle::mois::PeriodeDemandee>,
    salaries: Vec<droit::contexte::IdSalarie>,
    categories: Vec<documents::CategorieDeDocument>,
}

charge! {
    /// La charge de `dossier-formes` : le salarie dont on vient, que ses cases cochent (absent : aucun).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDossierFormes {
        #[serde(skip_serializing_if = "Option::is_none")]
        salarie: Option<droit::contexte::IdSalarie> = dit("Salarié", "la clé de sa fiche, cochée"),
    }
}

/// LES PERIODES QU'OFFRE UNE CASE DE PERIODE (`catalogue::Forme::Periode`), parmi les sortes `admises` et les mois `mois`
/// qu'il y a matiere a exporter : toutes les annees, puis chaque annee, de la plus recente, et ses mois dans l'ordre ;
/// une annee et ses mois sous le groupe de l'annee.
fn periodes_offertes(mois: &[Mois], admises: &[documents::plan_comptable::PeriodeDExport]) -> R<Vec<crate::ouverture::Choix>> {
    use crate::ouverture::Choix;
    use documents::plan_comptable::PeriodeDExport as P;
    use socle::liste::ListeFermee as _;
    use socle::mois::PeriodeDemandee as D;
    let mut offertes = Vec::new();
    if admises.contains(&P::Toutes) {
        offertes.push(Choix::de(D::Toutes, P::Toutes.libelle()?));
    }
    for a in annees_de(mois) {
        if admises.contains(&P::Annee) {
            offertes.push(Choix::de(D::Annee(a), a).sous(Some(a.to_string())));
        }
        if admises.contains(&P::Mois) {
            for m in mois.iter().filter(|m| m.annee() == a) {
                offertes.push(Choix::de(D::Mois(*m), m.libelle(socle::mois::Graphie::Accentuee)).sous(Some(a.to_string())));
            }
        }
    }
    Ok(offertes)
}

/// Ce que rend `dossier-formes` : sa phrase, et l'ecran du dossier, ses gestes (leurs cases, ce qu'elles montrent et
/// offrent).
#[derive(Serialize)]
struct FormesDuDossier {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranDuDossier,
}

/// L'ECRAN DU DOSSIER D'UN SALARIE : ses cases, puis ses gestes (`GesteDuDossier`), qui partent avec elles ; apres l'un d'eux, ce qu'il a fait au-dessus d'elles
/// (`dossier_salarie::DossierRendu`).
pub(crate) type EcranDuDossier = EcranRendu<CeQueLeGesteFixe, &'static str, SansCharge, SansCharge>;

const APERCU_DU_DOSSIER: Affiche = Affiche::new("Aperçu");
const ECRIRE_LE_DOSSIER: Affiche = Affiche::new("Écrire le dossier");
const ENVOYER_LE_DOSSIER: Affiche = Affiche::new("Envoyer à chacun des cochés");

/// Les salaries qu'offrent les cases du dossier : ceux en activite, puis les archives ; chacun par sa cle, sous son nom.
fn salaries_offerts(ctx: &Contexte) -> Vec<crate::ouverture::Choix> {
    let mut fiches: Vec<(&droit::contexte::IdSalarie, &droit::fiche::FicheSalarie)> = ctx.salaries.iter().collect();
    fiches.sort_by(|a, b| a.1.archivee().cmp(&b.1.archivee()).then(a.0.cmp(b.0)));
    fiches
        .into_iter()
        .map(|(k, v)| {
            let nom = documents::tableaux_export::qui_souple(v);
            crate::ouverture::Choix::de(k.as_str(), if v.archivee() { format!("{} — archivé", nom) } else { nom })
        })
        .collect()
}

/// LES CASES DU DOSSIER D'UN SALARIE ET SES GESTES, aux mois `mois` qu'il y a matiere a exporter : les salaries, la
/// periode et les sortes de pieces, sur l'ecran, montrant `valeurs` et offrant les salaries et les periodes ; puis
/// l'apercu et l'ecrire, et, une boite posee, l'envoyer, qui partent avec elles.
fn questions_du_dossier(ctx: &Contexte, mois: &[Mois], valeurs: ValeursDuDossier) -> R<QuestionsDuDossier> {
    use socle::ecriture::ValeurDeCase;
    let salaries = salaries_offerts(ctx);
    let periodes = periodes_offertes(mois, documents::plan_comptable::PeriodeDExport::TOUTES)?;
    let demande = &DemandeDeDossier::CHARGE;
    let cases = vec![
        case_de_la_charge(demande, cle!(DemandeDeDossier, salaries), ValeurDeCase::de(&valeurs.salaries))?.offrant(salaries),
        case_de_la_charge(demande, cle!(DemandeDeDossier, periode), ValeurDeCase::de(&valeurs.periode))?.offrant(periodes),
        case_de_la_charge(demande, cle!(DemandeDeDossier, categories), ValeurDeCase::de(&valeurs.categories))?,
    ];
    let ecrire = vec![
        cle!(DemandeDeDossier, salaries),
        cle!(DemandeDeDossier, periode),
        cle!(DemandeDeDossier, categories),
    ];
    let mut gestes = vec![
        GesteDeRoute::avec_cases(Route::DossierSalarie, CeQueLeGesteFixe { apercu: Some(true) }, APERCU_DU_DOSSIER, ecrire.clone(), SansCharge {}, SansCharge {}).secondaire(),
        GesteDeRoute::avec_cases(Route::DossierSalarie, CeQueLeGesteFixe { apercu: None }, ECRIRE_LE_DOSSIER, ecrire, SansCharge {}, SansCharge {}).principal(),
    ];
    if crate::ouverture::boite_liee(ctx)? {
        let envoyer = vec![cle!(ChargeDossierEnvoyer, salaries), cle!(ChargeDossierEnvoyer, periode), cle!(ChargeDossierEnvoyer, categories)];
        let geste = GesteDeRoute::avec_cases(Route::DossierEnvoyer, CeQueLeGesteFixe { apercu: None }, ENVOYER_LE_DOSSIER, envoyer, SansCharge {}, SansCharge {})
            .secondaire()
            .exigeant(crate::coffre::demande_d_un_acte(&ctx.racine, GESTE_DOSSIER)?)
            .montrant_les_courriels(crate::imprevus::CircuitDesCourriels::Documents);
        gestes.push(geste);
    }
    Ok(QuestionsDuDossier { cases, gestes })
}

/// Les cases du dossier d'un salarie et ses gestes (`questions_du_dossier`) : ils se posent sur l'ecran du dossier.
pub(crate) struct QuestionsDuDossier {
    pub(crate) cases: Vec<crate::fiches::CaseDeLaFiche<&'static str>>,
    pub(crate) gestes: Vec<GesteDuDossier>,
}

/// Les cases et les gestes du dossier apres l'un d'eux, les cases montrant ce qu'il vient de faire : `salaries`,
/// `periode`, `categories`.
pub(crate) fn questions_apres_le_dossier(ctx: &Contexte, salaries: socle::forme::AuMoinsUn<droit::contexte::IdSalarie>, periode: socle::mois::PeriodeDemandee, categories: socle::forme::AuMoinsUn<documents::CategorieDeDocument>) -> R<QuestionsDuDossier> {
    questions_du_dossier(ctx, &mois_disponibles(ctx)?, ValeursDuDossier { periode: Some(periode), salaries: salaries.into_iter().collect(), categories: categories.into_iter().collect() })
}

/// `dossier-formes` : l'ecran du dossier d'un salarie, ses cases montrant la derniere annee et `salarie` coche (celui
/// dont la fiche mene ici), et ses gestes.
fn dossier_formes(ctx: &Contexte, salarie: Option<droit::contexte::IdSalarie>) -> R<FormesDuDossier> {
    // Le salarie dit est l'un de ceux qu'offrent les cases.
    if let Some(s) = salarie.as_ref().filter(|s| !ctx.salaries.contains_key(*s)) {
        return Err(socle::refus!("Aucune fiche de salarié « {} ». Rien n'est coché.", s.as_str()));
    }
    let mois = mois_disponibles(ctx)?;
    let n = ctx.salaries.len();
    let valeurs = ValeursDuDossier {
        periode: annees_de(&mois).first().map(|a| socle::mois::PeriodeDemandee::Annee(*a)),
        salaries: salarie.into_iter().collect(),
        categories: documents::CategorieDeDocument::TOUTES.to_vec(),
    };
    let QuestionsDuDossier { cases, gestes } = questions_du_dossier(ctx, &mois, valeurs)?;
    Ok(FormesDuDossier {
        phrase: socle::phrase!("Dossiers possibles : {} ; sortes de pièces : {}.", socle::ecran::compte(n, "salarié", "salariés"), documents::CategorieDeDocument::TOUTES.len()),
        ecran: EcranRendu { cases, gestes, ..EcranRendu::vide() },
    })
}

// ------------------------------------------------------------------ l'ecran des exports

/// CE QUE REND `exports-ecran` : sa phrase, et l'ecran des exports, un rang par besoin, chacun se depliant sur sa lecture.
#[derive(Serialize)]
struct EcranDesExports {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<LectureDesExports>,
}

/// La charge de la lecture d'un rang des exports : les etats d'un besoin ; les papiers d'un salarie (celui dont on
/// vient, coche) ; les heures d'un intermittent, aucun salarie choisi.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum LectureDesExports {
    Etats(ChargeDesEtats),
    Dossier(ChargeDossierFormes),
    Rien(SansCharge),
}

/// Le rang des papiers d'un salarie.
const PAPIERS: &str = "Les papiers d'un salarié";
/// Le rang des heures d'un intermittent.
const HEURES: &str = "Les heures d'un intermittent";

/// L'etat `etat` sert-il la compagnie, au regard de sa convention : un etat qu'une convention demande
/// (`Tables::si_convention` : la CASC-SVP de la 3090, un etat de convention) ne sert qu'a qui la dit.
fn sa_convention_le_demande(ctx: &Contexte, etat: EtatDExport) -> bool {
    let idcc = ctx.entreprise.idcc.dite();
    tables().si_convention.get(&etat).is_none_or(|liste| liste.iter().any(|c| Some(c) == idcc))
}

/// UN BESOIN QUE LA COMPAGNIE A : l'un de ses etats sert sa convention (`sa_convention_le_demande`). Ce qui depend de
/// ses paies (un permanent, la taxe sur les salaires) se lit quand son rang se deplie.
fn besoin_offert(ctx: &Contexte, b: BesoinDExport) -> bool {
    tables().etats().any(|(e, _)| e.besoin == b && sa_convention_le_demande(ctx, e.etat))
}

/// LES EXPORTS (`exports-ecran`) : ce que l'employeur vient y chercher, un rang par besoin, dans l'ordre ou l'on s'en
/// sert : chaque besoin des etats que la compagnie a (`BesoinDExport`, `exports-periodes`), les papiers d'un salarie
/// (`dossier-formes`, `salarie` coche : celui dont la fiche mene ici) et les heures d'un intermittent (`droits`) avant
/// ce qu'on garde. Chacun dit ce qu'on y trouve, et se deplie sur ce que sa lecture rend.
fn ecran_des_exports(ctx: &Contexte, salarie: Option<droit::contexte::IdSalarie>) -> R<EcranDesExports> {
    let mut rangs = Vec::new();
    for b in BesoinDExport::TOUTES.iter().copied().filter(|b| besoin_offert(ctx, *b)) {
        if b == BesoinDExport::Garder {
            rangs.push(RangDeLEcran::qui_deplie(PAPIERS.to_string(), Vec::new(), Route::DossierFormes, LectureDesExports::Dossier(ChargeDossierFormes { salarie: salarie.clone() })));
            rangs.push(RangDeLEcran::qui_deplie(HEURES.to_string(), Vec::new(), Route::Droits, LectureDesExports::Rien(SansCharge {})));
        }
        let titre = socle::liste::ListeFermee::libelle(&b)?.to_string();
        rangs.push(RangDeLEcran::qui_deplie(titre, b.exemple().map(str::to_string).into_iter().collect(), Route::ExportsPeriodes, LectureDesExports::Etats(ChargeDesEtats::du_besoin(b))));
    }
    Ok(EcranDesExports { phrase: Phrase::fixe("Exports : ce qu'on envoie, ce qu'on paie, ce qu'on garde."), ecran: EcranRendu { rangs, ..EcranRendu::vide() } })
}

charge! {
    /// La charge de `exports-periodes` : le besoin dont les etats se montrent, puis l'etat (aucun : le premier du besoin
    /// s'ouvre, ses autres etats dessous) ; puis ce que disent les cases de l'etat (aucune : il vient de s'ouvrir, elles
    /// montrent ce qu'il propose).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDesEtats {
        besoin: BesoinDExport = dit("Pour quoi", "ce que l'on vient chercher : envoyer au comptable, payer les salaires ou les caisses, une contribution de l'année, garder"),
        #[serde(skip_serializing_if = "Option::is_none")]
        etat: Option<EtatDExport> = dit("Lequel", "l'état, parmi ceux du besoin ; absent : le premier"),
        #[serde(skip_serializing_if = "Option::is_none")]
        periode: Option<socle::mois::PeriodeDemandee> = PERIODE_D_EXPORT,
        #[serde(skip_serializing_if = "Option::is_none")]
        regroupement: Option<RegroupementDEtat> = REGROUPEMENT_D_EXPORT,
        #[serde(skip_serializing_if = "Option::is_none")]
        logiciel: Option<LogicielComptable> = LOGICIEL_D_EXPORT,
        #[serde(skip_serializing_if = "Option::is_none")]
        analytique: Option<bool> = ANALYTIQUE,
        #[serde(skip_serializing_if = "Option::is_none")]
        format: Option<FormatDExport> = FORMAT_D_EXPORT,
        #[serde(skip_serializing_if = "Option::is_none")]
        coordonnees: Option<bool> = COORDONNEES_D_EXPORT,
    }
}

impl ChargeDesEtats {
    /// La charge qui ouvre le besoin `besoin`, rien d'autre n'etant dit.
    fn du_besoin(besoin: BesoinDExport) -> ChargeDesEtats {
        ChargeDesEtats { besoin, etat: None, periode: None, regroupement: None, logiciel: None, analytique: None, format: None, coordonnees: None }
    }

    /// La charge qui ouvre l'etat `etat` du besoin `besoin`, rien de ses cases n'etant dit.
    fn choisissant(besoin: BesoinDExport, etat: EtatDExport) -> ChargeDesEtats {
        ChargeDesEtats { etat: Some(etat), ..ChargeDesEtats::du_besoin(besoin) }
    }

    /// Les cases de l'etat ne disent rien : il vient d'etre choisi.
    fn rien_de_ses_cases(&self) -> bool {
        self.periode.is_none() && self.regroupement.is_none() && self.logiciel.is_none() && self.analytique.is_none() && self.format.is_none() && self.coordonnees.is_none()
    }
}

/// CE QUE LES CASES D'UN ETAT MONTRENT, sous la cle de chacune dans la charge de `exports-periodes` : ce que ses gestes
/// (`exporter`, `exporter-apercu`) enverront.
#[derive(Debug, Clone, Default, Serialize)]
struct CasesDUnEtat {
    #[serde(skip_serializing_if = "Option::is_none")]
    periode: Option<socle::mois::PeriodeDemandee>,
    #[serde(skip_serializing_if = "Option::is_none")]
    regroupement: Option<RegroupementDEtat>,
    #[serde(skip_serializing_if = "Option::is_none")]
    logiciel: Option<LogicielComptable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    analytique: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<FormatDExport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    coordonnees: Option<bool>,
}

/// L'ecran des etats : ses gestes ont la charge `GesteDesEtats`, leurs cases montrent `ValeursDesEtats` ; ses cases sont
/// celles de la charge de `exports-periodes`, sous leur cle.
type EcranDesEtats = EcranRendu<GesteDesEtats, &'static str, ValeursDesEtats, SansCharge>;

/// La charge d'un geste ou d'un rang de l'ecran des etats : ouvrir un autre etat du besoin (`exports-periodes`), exporter
/// l'etat ouvert ou le regarder (`exporter`, `exporter-apercu`), noter une annee de la CASC-SVP regularisee
/// (`casc-regularise`), envoyer ses deux courriels (`casc-envoyer`), lire ses libelles courts (`libelles-courts`).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum GesteDesEtats {
    Etats(ChargeDesEtats),
    Export(ExportFixe),
    Annee(crate::etapes::ChargeAnnee),
    Libelles(crate::libelles_courts::ChargeLire),
    Rien(SansCharge),
}

/// Ce que la charge d'un export porte avant ses cases : l'etat.
#[derive(Debug, Clone, Serialize)]
struct ExportFixe {
    etat: EtatDExport,
}

/// Ce que les cases d'un geste de l'ecran des etats montrent d'abord : les cases de l'etat (ce que l'export enverra), ou
/// le montant d'une annee de la CASC-SVP.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum ValeursDesEtats {
    Cases(CasesDUnEtat),
    Casc(ValeursDeLaCasc),
    Rien(SansCharge),
}

impl Default for ValeursDesEtats {
    fn default() -> ValeursDesEtats {
        ValeursDesEtats::Rien(SansCharge {})
    }
}

/// Un etat que la compagnie peut exporter, tel que les tables le livrent, et ce que ses cases offrent et montrent
/// d'abord : ses formats et ses regroupements, ce que dit son regroupement, ses periodes et la plus recente.
struct EtatPropose {
    livre: &'static documents::plan_comptable::EtatLivre,
    formats_offerts: Vec<crate::ouverture::Choix>,
    format_propose: Option<FormatDExport>,
    regroupements_offerts: Vec<crate::ouverture::Choix>,
    regroupement_dit: Option<&'static str>,
    periodes_offertes: Vec<crate::ouverture::Choix>,
    periode_proposee: socle::mois::PeriodeDemandee,
}

/// Ce que dit le regroupement du livre de paie : ses trois regroupements disent chacun a qui il sert.
const REGROUPEMENT_LIVRE: &str = "Par salarié, ce qu'on envoie au comptable ; par mois, ce qu'on rapproche de la banque ; par spectacle, ce qui justifie une subvention. Les trois disent la même chose, et le total ne bouge pas.";
/// Ce que dit le regroupement d'un autre etat.
const REGROUPEMENT: &str = "Le total ne bouge pas : seule la répartition des lignes change.";
/// Ce que disent les coordonnees des salaries.
const COORDONNEES: &str = "Les coordonnées des salariés : le NIR, la naissance, l'adresse. Sans elles, rien de tout cela ne sort ; un fichier qui les porte ne s'envoie qu'à qui en a besoin.";
/// Ce que dit l'analytique d'un logiciel qui la porte.
const ANALYTIQUE_DITE: &str = "Par spectacle : les salaires bruts ventilés par spectacle. Le code de chaque spectacle se règle sur sa fiche, case « Code analytique » ; vide, il est tiré du titre.";

/// L'etat `e`, tel que l'ecran le propose (`EtatPropose`), aux mois `mois` qu'il y a matiere a exporter, dans l'ordre :
/// sa periode proposee est la plus recente qu'il admet (le dernier mois, sinon la derniere annee, sinon toutes).
fn etat_propose(e: &'static documents::plan_comptable::EtatLivre, mois: &[Mois]) -> R<EtatPropose> {
    use documents::plan_comptable::PeriodeDExport as P;
    use socle::mois::PeriodeDemandee as D;
    let t = tables();
    // Chaque format se choisit par son nom ; ce qu'il est se lit dans le « i » de la case.
    let formats_offerts = t
        .formats
        .iter()
        .filter(|f| e.formats.contains(&f.format))
        .map(|f| Ok(crate::ouverture::Choix::de(f.format, socle::liste::ListeFermee::libelle(&f.format)?).disant(Some(f.quoi.clone()))))
        .collect::<R<Vec<_>>>()?;
    let regroupements_offerts = e
        .regroupements
        .iter()
        .filter_map(|r| t.regroupements.iter().find(|x| x.regroupement == *r))
        .map(|r| crate::ouverture::Choix::de(r.regroupement, &r.quoi))
        .collect();
    let a_des_regroupements = e.questions.iter().any(|q| q == "regroupement");
    let regroupement_dit = a_des_regroupements.then_some(if e.etat == EtatDExport::LivreDePaie { REGROUPEMENT_LIVRE } else { REGROUPEMENT });
    let periode_proposee = match mois.last().copied() {
        Some(m) if e.periodes.contains(&P::Mois) => D::Mois(m),
        Some(m) if e.periodes.contains(&P::Annee) => D::Annee(m.annee()),
        _ => D::Toutes,
    };
    Ok(EtatPropose {
        formats_offerts,
        format_propose: e.formats.contains(&FormatDExport::Csv).then_some(FormatDExport::Csv),
        regroupements_offerts,
        regroupement_dit,
        periodes_offertes: periodes_offertes(mois, &e.periodes)?,
        periode_proposee,
        livre: e,
    })
}

/// La page ne propose pas la CASC-SVP de la 3090 a une compagnie de la 1285, ni un etat de convention a qui n'en a pas
/// dit (`sa_convention_le_demande`), ni la dette de conges a qui n'a pas de permanent sur les mois a exporter
/// (`permanents` : `engagement::permanents::Permanents::ouverts`), ni la taxe sur les salaires a qui ne la doit aucune
/// des annees a exporter (`taxe_due`). Chacun ne se lit que si le besoin a un etat qui en depend.
fn etat_concerne(ctx: &Contexte, etat: EtatDExport, piece: Option<droit::fiche::Piece>, permanents: impl FnOnce() -> R<bool>, taxe_due: impl FnOnce() -> R<bool>) -> R<bool> {
    if !sa_convention_le_demande(ctx, etat) {
        return Ok(false);
    }
    // Un etat de la piece d'un salarie au mois (`plan_comptable::Tables::etats`).
    if piece.is_some() {
        return permanents();
    }
    if tables().si_taxe_sur_les_salaires.contains(&etat) {
        return taxe_due();
    }
    Ok(true)
}

/// La compagnie doit-elle la taxe sur les salaires d'une des annees `annees` ? Le regime de la fiche telle qu'elle est
/// au 31 decembre de chacune (`taxe_sur_les_salaires::regime_taxe_sur_les_salaires`, CGI art. 231, 1) : une annee ou la
/// fiche ne dit pas encore tout compte, l'etat dit ce qu'il faut repondre ; une annee ou elle n'est pas due, non.
fn taxe_due_une_annee(ctx: &Contexte, annees: &[Annee]) -> R<bool> {
    for a in annees {
        let fin = a.dernier_jour();
        let regime = documents::taxe_sur_les_salaires::regime_taxe_sur_les_salaires(&ctx.entreprise_au(&fin), None);
        if regime.decision != documents::taxe_sur_les_salaires::Decision::NonDue {
            return Ok(true);
        }
    }
    Ok(false)
}

/// LES ETATS DU BESOIN `besoin` QUE LA COMPAGNIE PEUT DEMANDER, aux mois `mois`, dans l'ordre des tables : la CASC-SVP de
/// la 3090 a une compagnie de la 3090, un etat de convention a qui la dit, la dette de conges a qui a des permanents sur
/// ces mois, la taxe sur les salaires a qui la doit une de ces annees (`etat_concerne`).
fn etats_du_besoin(ctx: &Contexte, mois: &[Mois], besoin: BesoinDExport) -> R<Vec<EtatPropose>> {
    // Un permanent se propose-t-il, ou est-il du, du premier au dernier mois ? Aucun mois : aucun permanent.
    let permanents = || -> R<bool> {
        Ok(mois
            .first()
            .zip(mois.last())
            .map(|(premier, dernier)| engagement::permanents::Permanents::de(ctx, &socle::date::Periode::du_au(premier.premier_jour(), dernier.dernier_jour())?))
            .transpose()?
            .is_some_and(|p| p.ouverts()))
    };
    let mut etats = Vec::new();
    for (e, piece) in tables().etats().filter(|(e, _)| e.besoin == besoin) {
        if etat_concerne(ctx, e.etat, piece, &permanents, || taxe_due_une_annee(ctx, &annees_de(mois)))? {
            etats.push(etat_propose(e, mois)?);
        }
    }
    Ok(etats)
}

const APERCU_DE_L_ETAT: Affiche = Affiche::new("Aperçu");

/// Ce que dit une ligne d'un etat : ce qu'il porte, sa premiere lettre en capitale.
fn ce_qu_il_porte(e: &documents::plan_comptable::EtatLivre) -> String {
    let mut lettres = e.quoi.chars();
    match lettres.next() {
        Some(premiere) => premiere.to_uppercase().chain(lettres).collect(),
        None => String::new(),
    }
}

/// L'ECRAN DES ETATS D'UN BESOIN (`exports-periodes`) : l'etat ouvert (celui que la charge dit, sinon le premier du
/// besoin), ses cases deja remplies et ses gestes (`questions_d_un_etat`) ; sous eux, quand le besoin s'ouvre, chacun
/// de ses autres etats, ce qu'il porte, qui se deplie sur ses cases et ses gestes. Un etat que le besoin n'offre pas se
/// refuse. Aucun mois paye : rien a exporter, l'ecran le dit.
fn ecran_des_etats(ctx: &Contexte, c: &ChargeDesEtats) -> R<(Phrase, EcranDesEtats)> {
    use socle::liste::ListeFermee as _;
    let rien = |dit: &'static str| (Phrase::fixe("Exports : rien à exporter ici."), EcranRendu { encarts: vec![crate::Encart::de(socle::ecran::EtatDEcran::Information, "", dit)], ..EcranRendu::vide() });
    let mois = mois_disponibles(ctx)?;
    if mois.is_empty() {
        return Ok(rien("Aucune paie saisie : il n'y a rien à exporter pour l'instant."));
    }
    let etats = etats_du_besoin(ctx, &mois, c.besoin)?;
    let besoin = c.besoin.libelle()?;
    let etat = match (c.etat, etats.first()) {
        (Some(dit), _) => match etats.iter().find(|x| x.livre.etat == dit) {
            Some(e) => e,
            None => return Err(refus(format!("« {} » n'offre pas l'état « {} » à cette compagnie.", besoin, dit.libelle()?))),
        },
        (None, Some(premier)) => premier,
        (None, None) => return Ok(rien("Rien de ce besoin ne sert à cette compagnie pour ses mois payés.")),
    };
    let phrase = socle::phrase!("{} : {}.", besoin, etat.livre.etat.libelle()?);
    let mut ecran = EcranRendu { rangs_sous_les_gestes: true, ..EcranRendu::vide() };
    questions_d_un_etat(ctx, etat, c, &mut ecran)?;
    if c.etat.is_none() {
        // L'etat ouvert dit ce qu'il porte, comme les autres sous lui.
        ecran.encarts.insert(0, crate::Encart::de(socle::ecran::EtatDEcran::Information, etat.livre.etat.libelle()?, ce_qu_il_porte(etat.livre)));
        for autre in etats.iter().skip(1) {
            let charge = GesteDesEtats::Etats(ChargeDesEtats::choisissant(c.besoin, autre.livre.etat));
            ecran.rangs.push(RangDeLEcran::qui_deplie(autre.livre.etat.libelle()?.to_string(), vec![ce_qu_il_porte(autre.livre)], Route::ExportsPeriodes, charge));
        }
    }
    Ok((phrase, ecran))
}

/// Ce que dit le logiciel du comptable quand aucun n'est choisi.
const AUCUN_LOGICIEL: &str = "Aucun : choisir le format";
/// Le rang des libelles trop longs pour le format.
const LIBELLES_COURTS: &str = "Libellés courts";

/// UNE VALEUR QUE LA CHARGE DIT POUR LA CASE `cle` DE L'ETAT, parmi celles que la case offre (`offerts`) ; une autre se
/// refuse, sur sa case.
fn offerte<T: std::fmt::Display>(cle: &'static str, dite: Option<T>, offerts: &[crate::ouverture::Choix]) -> R<Option<T>> {
    match dite {
        Some(v) if !offerts.iter().any(|x| x.code() == v.to_string()) => {
            let permis = offerts.iter().map(|x| x.libelle()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", ");
            let phrase = format!("« {} » : cet état offre {}.", v, permis);
            Err(socle::echec::refus_avec(phrase.clone(), socle::echec::Lieu { cle: Some(cle.to_string()), detail: Some(phrase), ..Default::default() }).reclasser(Classe::Refuse))
        }
        dite => Ok(dite),
    }
}

/// LA CASE `cle` D'UN ECRAN QUE LES GESTES PRENNENT, son libelle et sa forme tels que la charge `charge` de sa route les
/// declare, et ce qu'elle montre (`valeur`) : qui lit la fiche de la route voit la meme case que la personne.
fn case_de_la_charge(charge: &crate::declaration::ChargeDuType, cle: &'static str, valeur: Option<socle::ecriture::ValeurDeCase>) -> R<crate::fiches::CaseDeLaFiche<&'static str>> {
    match charge.champs.iter().find(|c| c.champ.nom == cle) {
        Some(c) => Ok(crate::fiches::CaseDeLaFiche::de_la_boite(cle, c.champ.libelle, c.champ.forme, "", valeur)),
        None => Err(socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La charge n'a pas de champ « {} »."), cle))),
    }
}

/// La case `cle` de l'ecran des etats (`case_de_la_charge`, la charge de `exports-periodes`).
fn case_de_l_etat(cle: &'static str, valeur: Option<socle::ecriture::ValeurDeCase>) -> R<crate::fiches::CaseDeLaFiche<&'static str>> {
    case_de_la_charge(&ChargeDesEtats::CHARGE, cle, valeur)
}

/// LES CASES DE L'ETAT `e` ET SES GESTES, sur l'ecran des etats `ecran`, tels que la charge `c` les dit. Ses cases sont
/// celles qu'il demande (ses `questions` : la periode, le regroupement, le logiciel du comptable et l'analytique, le
/// format, les coordonnees). L'etat qui vient d'etre choisi (aucune case ne dit rien) montre ce qu'il propose, et le
/// logiciel et l'analytique que la compagnie a retenus (`ChoixCompta`) ; ensuite, chacune montre ce que la charge en dit,
/// parmi ce qu'elle offre, et une case que la charge ne dit pas est vide (une coche, pas cochee). Un logiciel choisi
/// fixe le format : sa case n'est pas la. L'analytique n'est la que pour un logiciel qui la porte, ou, sans logiciel, pour le format de l'un d'eux. L'ecran se relit a chaque case changee. Ce que le plan
/// comptable ne tient pas dans le format du logiciel se dit sous sa case ; les libelles trop longs pour le format des
/// ecritures comptables, quand il y en a, font un rang qui se deplie sur eux (`libelles-courts`). L'apercu (quand l'etat en
/// a un, `exporter-apercu`) et le geste qui l'ecrit (`exporter`) partent avec les cases.
fn questions_d_un_etat(ctx: &Contexte, e: &EtatPropose, c: &ChargeDesEtats, ecran: &mut EcranDesEtats) -> R<()> {
    use crate::ouverture::Choix;
    use socle::ecriture::ValeurDeCase;
    let demande = |q: &str| e.livre.questions.iter().any(|x| x == q);
    let retenu = ChoixCompta::lu(&ctx.racine)?;
    let livres = &tables().logiciels;
    let mut cases = Vec::new();
    let mut cles: Vec<&'static str> = Vec::new();
    // Ce que chaque case montre, sous sa cle : les valeurs des gestes qui partent avec elles.
    let mut montre = CasesDUnEtat::default();
    if demande("periode") {
        let cle = cle!(ChargeDesEtats, periode);
        let periode = if c.rien_de_ses_cases() { Some(e.periode_proposee) } else { offerte(cle, c.periode, &e.periodes_offertes)? };
        cases.push(case_de_l_etat(cle, ValeurDeCase::de(&periode))?.offrant(e.periodes_offertes.clone()));
        cles.push(cle);
        montre.periode = periode;
    }
    if demande("regroupement") {
        let cle = cle!(ChargeDesEtats, regroupement);
        let regroupement = if c.rien_de_ses_cases() { e.livre.regroupements.first().copied() } else { offerte(cle, c.regroupement, &e.regroupements_offerts)? };
        montre.regroupement = regroupement;
        let case = case_de_l_etat(cle, ValeurDeCase::de(&regroupement))?.offrant(e.regroupements_offerts.clone());
        cases.push(match e.regroupement_dit {
            Some(d) => case.informant(d.to_string()),
            None => case,
        });
        cles.push(cle);
    }
    // LE LOGICIEL DU COMPTABLE, et l'analytique qu'il porte.
    let mut logiciel = None;
    if demande("logiciel") {
        let cle = cle!(ChargeDesEtats, logiciel);
        // Chaque logiciel se choisit par son nom et son fichier ; ce qu'il est se lit dans le « i » de la case.
        let offerts: Vec<Choix> = std::iter::once(Choix::de("", AUCUN_LOGICIEL))
            .chain(livres.iter().map(|l| {
                let dit = format!("Fichier {} : {}.{}", l.format_lisible, l.pourquoi, if l.analytique { format!(" {}", ANALYTIQUE_DITE) } else { String::new() });
                Choix::de(l.logiciel, format!("{} — {}", l.nom, l.format_lisible)).disant(Some(dit))
            }))
            .collect();
        let dit = offerte(cle, if c.rien_de_ses_cases() { retenu.logiciel } else { c.logiciel }, &offerts)?;
        logiciel = dit.and_then(|d| livres.iter().find(|l| l.logiciel == d));
        // Ce que le plan comptable ne tiendrait pas dans le format du logiciel choisi.
        let trop = match logiciel {
            Some(l) => controler_plan(ctx, l.format)?,
            None => Vec::new(),
        };
        cases.push(case_de_l_etat(cle, ValeurDeCase::de(&dit))?.offrant(offerts).disant(trop));
        cles.push(cle);
        montre.logiciel = dit;
    }
    // LE FORMAT : celui du logiciel choisi ; sans logiciel, celui que la charge dit (l'etat qui vient d'etre choisi : celui qu'il propose).
    let format_dit = if c.rien_de_ses_cases() { e.format_propose } else { offerte(cle!(ChargeDesEtats, format), c.format, &e.formats_offerts)? };
    let format = logiciel.map(|l| l.format).or(format_dit);
    if demande("logiciel") {
        let porte = match logiciel {
            Some(l) => l.analytique,
            None => livres.iter().any(|l| l.analytique && Some(l.format) == format_dit),
        };
        if porte {
            let cle = cle!(ChargeDesEtats, analytique);
            // Une coche que la charge ne dit pas n'est pas cochee ; l'etat qui vient d'etre choisi montre ce que la compagnie a retenu.
            let analytique = if c.rien_de_ses_cases() { retenu.analytique } else { c.analytique == Some(true) };
            cases.push(case_de_l_etat(cle, ValeurDeCase::de(&analytique))?.informant(ANALYTIQUE_DITE.to_string()));
            cles.push(cle);
            montre.analytique = Some(analytique);
        }
    }
    if demande("format") && logiciel.is_none() {
        let cle = cle!(ChargeDesEtats, format);
        cases.push(case_de_l_etat(cle, ValeurDeCase::de(&format_dit))?.offrant(e.formats_offerts.clone()));
        cles.push(cle);
        montre.format = format_dit;
    }
    if demande("coordonnees") {
        // Une coche que la charge ne dit pas n'est pas cochee.
        let cle = cle!(ChargeDesEtats, coordonnees);
        let coordonnees = c.coordonnees == Some(true);
        cases.push(case_de_l_etat(cle, ValeurDeCase::de(&coordonnees))?.informant(COORDONNEES.to_string()));
        cles.push(cle);
        montre.coordonnees = Some(coordonnees);
    }
    // LES LIBELLES TROP LONGS POUR LE FORMAT DES ECRITURES COMPTABLES, quand il y en a : un rang qui se deplie sur eux. Ce
    // qui empeche de les compter (une paie d'un mois qui ne se calcule pas) se dit a leur place : l'export le dira aussi.
    if e.livre.etat == EtatDExport::EcrituresComptables {
        if let Some(f) = format {
            match crate::libelles_courts::a_raccourcir(ctx, f) {
                Ok(None) => {}
                Ok(Some(phrase)) => {
                    let charge = GesteDesEtats::Libelles(crate::libelles_courts::ChargeLire::du_format(f));
                    ecran.rangs.push(RangDeLEcran::qui_deplie(LIBELLES_COURTS.to_string(), vec![phrase.to_string()], Route::LibellesCourts, charge));
                }
                Err(m) if m.vient_du_disque() || m.classe == Some(Classe::DefautDuLogiciel) => return Err(m),
                Err(m) => ecran.encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::Refuse, LIBELLES_COURTS, m.phrase)),
            }
        }
    }
    // Chaque geste porte ce que ses cases montrent (`valeurs`) : joue avec elles, il fait ce que la personne voit.
    let geste = |route: Route, libelle: Affiche| GesteDeRoute::avec_cases(route, GesteDesEtats::Export(ExportFixe { etat: e.livre.etat }), libelle, cles.clone(), ValeursDesEtats::Cases(montre.clone()), SansCharge {});
    if e.livre.apercu {
        ecran.gestes.push(geste(Route::ExporterApercu, APERCU_DE_L_ETAT).secondaire());
    }
    ecran.gestes.push(geste(Route::Exporter, Affiche::new(&e.livre.bouton)).principal());
    ecran.se_relit_a_chaque_case = !cases.is_empty();
    ecran.cases = cases;
    Ok(())
}

/// CE QUE REND `exports-periodes` : sa phrase, l'ecran des etats, et ce que la page en fait (`apres` : il se pose a la
/// place de celui ou l'on a choisi, ou dont on a change une case).
#[derive(Serialize)]
struct EtatsAExporter {
    phrase: Phrase,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranDesEtats,
}

/// `exports-periodes` : l'ecran des etats du besoin, et l'etat que `c` ouvre.
fn exports_periodes(ctx: &Contexte, c: &ChargeDesEtats) -> R<EtatsAExporter> {
    let (phrase, ecran) = ecran_des_etats(ctx, c)?;
    Ok(EtatsAExporter { phrase, apres: ApresLeGeste::PoserLEcran, ecran })
}


charge! {
    /// La charge de `casc-regularise` : l'annee, le jour du virement, le montant vire (tape, il se convertit a la porte :
    /// `Charge::lire`).
    #[derive(Debug)]
    struct ChargeCascRegularise {
        annee: Annee = ANNEE,
        vire_le: Jour = dit("Viré le", "le jour du virement, AAAA-MM-JJ"),
        montant: socle::grandeurs::Montant = dit("Montant viré", "le montant viré"),
    }
}

/// Ce que rend `casc-regularise` : sa phrase, et la regularisation notee.
#[derive(Debug, Serialize)]
struct CascNotee {
    phrase: Phrase,
    #[serde(flatten)]
    notee: RegularisationNotee,
}

/// Note qu'une annee de CASC-SVP est regularisee (apres le virement).
fn casc_regularise(ctx: &Contexte, c: ChargeCascRegularise) -> R<CascNotee> {
    let aujourd_hui = socle::temps::secondes().a_la_seconde().jour_de_paris();
    let vire = socle::grandeurs::sans_zero(c.montant);
    let notee = marquer_regularise(ctx, c.annee, c.vire_le, vire, INTERFACE, aujourd_hui)?;
    let montant = socle::texte::euros(notee.montant);
    Ok(CascNotee { phrase: socle::phrase!("CASC-SVP {} notée régularisée : {} virés le {}.", notee.annee, montant, notee.vire_le.jj_mm_aaaa()), notee })
}

charge! {
    /// La charge de `exporter` : l'etat (le livre de paie sans lui), la periode (`PeriodeDemandee` : un mois, une annee, ou toutes les annees),
    /// le regroupement, le format, les coordonnees des salaries, et pour les ecritures comptables le logiciel du
    /// comptable (il fixe le format) et l'analytique. Le regroupement et le format se disent quand l'etat les demande (ses
    /// `questions`, ses `formats` : les tables des exports) ; ce qui n'est pas dit est absent. `exporter-apercu` prend la
    /// meme charge, et n'ecrit rien.
    #[derive(Debug)]
    pub(crate) struct ChargeExporter {
        etat: EtatDExport = dit("État", "l'état ; exports-periodes dit ceux que la compagnie peut exporter"),
        periode: Option<socle::mois::PeriodeDemandee> = PERIODE_D_EXPORT,
        regroupement: Option<RegroupementDEtat> = REGROUPEMENT_D_EXPORT,
        format: Option<FormatDExport> = FORMAT_D_EXPORT,
        coordonnees: Option<bool> = COORDONNEES_D_EXPORT,
        logiciel: Option<LogicielComptable> = LOGICIEL_D_EXPORT,
        analytique: Option<bool> = ANALYTIQUE,
    }
}

/// LA CHARGE DE « PRÉPARER LES VIREMENTS » (`exporter`) : l'etat des virements de salaires du mois, en PDF.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChargeDesVirements {
    etat: EtatDExport,
    periode: Mois,
    format: FormatDExport,
}

const PREPARER_LES_VIREMENTS: Affiche = Affiche::new("Préparer les virements");

/// « PRÉPARER LES VIREMENTS » DE `mois` (Leandre, 02/12/2026 : « un petit bouton préparer les virements ») : l'etat des
/// virements de salaires du mois (`documents::etats_paie::etat_des_virements` : un virement par salarie et par date de
/// paiement, son net, son motif, ses paies sous lui, le total), ecrit en PDF par `exporter`, et a cote le fichier pour la banque (`documents::virement_sepa`), dont il rend les chemins. Il part
/// sans case.
pub(crate) fn geste_des_virements(mois: Mois) -> GesteDeRoute<ChargeDesVirements, SansCharge, SansCharge> {
    let charge = ChargeDesVirements { etat: EtatDExport::EtatDesVirements, periode: mois, format: FormatDExport::Pdf };
    GesteDeRoute::avec_cases(Route::Exporter, charge, PREPARER_LES_VIREMENTS, Vec::new(), SansCharge {}, SansCharge {}).secondaire()
}

/// Ce que l'etat `forme` demande et que la charge ne dit pas, ou dit hors de ce qu'il permet : sa case (`quoi`, la cle
/// de la charge) et la phrase qui la nomme, ses choix par leur libelle (ceux que la liste de la case montre).
fn choisi<T: Copy + PartialEq + socle::liste::ListeFermee>(quoi: &'static str, dit: Option<T>, permis: &[T]) -> R<Result<T, (&'static str, String)>> {
    let mut libelles = Vec::new();
    for p in permis {
        libelles.push(format!("« {} »", p.libelle()?));
    }
    let permis_dits = libelles.join(", ");
    Ok(match dit {
        Some(v) if permis.contains(&v) => Ok(v),
        Some(v) => Err((quoi, format!("{} « {} » : cet état se fait en {}", quoi, v.libelle()?, permis_dits))),
        None => Err((quoi, format!("choisir le {} : {}", quoi, permis_dits))),
    })
}

/// LES CASES QUE L'ETAT DEMANDE ET QUE LA CHARGE NE DIT PAS, refusees ensemble : la phrase les nomme toutes, la premiere
/// porte la case marquee (`a_part.cle`).
fn refus_des_cases(manques: Vec<(&'static str, String)>) -> R<()> {
    let Some((cle, _)) = manques.first() else { return Ok(()) };
    let phrases: Vec<&str> = manques.iter().map(|(_, p)| p.as_str()).collect();
    let phrase = format!("Pour cet état, {}.", phrases.join(" ; "));
    let lieu = socle::echec::Lieu { cle: Some(cle.to_string()), detail: Some(phrase.clone()), ..Default::default() };
    Err(socle::echec::refus_avec(phrase, lieu).reclasser(Classe::SaisieIncomplete))
}

/// CE QUE REND `exporter` : sa phrase, l'etat tel que son module le rend (le livre de paie, un tableau, la
/// regularisation CASC-SVP), et ce qui se pose sous les gestes de l'ecran des etats (`apres`) : ce que l'etat dit (ses
/// avertissements, dans le rang de son titre, et nulle part ailleurs dans la reponse) et son tableau (pour la CASC-SVP,
/// ses etapes et ce qui s'y fait).
#[derive(Serialize)]
pub(crate) struct EtatExporte {
    phrase: Phrase,
    #[serde(flatten)]
    etat: EtatRendu,
    /// Le fichier ecrit du livre ou d'un tableau, tel que sa boite le propose (le telecharger, ou ouvrir son dossier) ;
    /// aucun en apercu, ni pour la CASC-SVP (ses fichiers sont plusieurs, et partent par ses etapes).
    #[serde(skip_serializing_if = "Option::is_none")]
    fichier_ecrit: Option<socle::ecran::FichierEcrit>,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranDesEtats,
}

/// L'etat lui-meme, tel que la route le rend : la regularisation CASC-SVP, le livre de paie, ou un tableau.
#[derive(Serialize)]
#[serde(untagged)]
enum EtatRendu {
    Casc(crate::importation::casc::Regularisation),
    Livre(documents::etats_paie::LivreDePaie),
    Tableau(documents::tableaux_export::Tableau),
}

/// Ce que dit un etat qui porte des donnees personnelles.
const PERSONNELLES: &str = "Cet état porte des données personnelles : il reste dans le dossier de la compagnie, et ne s'envoie qu'à qui en a besoin.";

/// Ce qu'une cellule du livre dit d'un montant que la ligne ne dit pas (les pieces d'une paie importee l'ont tu).
const MONTANT_TU: &str = "—";

/// CE QUE L'ECRAN DIT DU LIVRE DE PAIE `l`, tel qu'il se lit : ses colonnes (le mois, le salarie, le spectacle, puis les
/// montants de `documents::etats_paie::LigneLivre`, dans cet ordre), puis ses rangees dans l'ordre ou elles se lisent
/// (les lignes de chaque groupe et son sous-total, le total general au bout), chacune ses cellules deja dites, une par
/// colonne.
fn ecran_du_livre(l: &documents::etats_paie::LivreDePaie) -> TableauRendu {
    let mut colonnes = vec![ColonneRendue::de_texte("Mois"), ColonneRendue::de_texte("Salarié"), ColonneRendue::discrete("Spectacle")];
    colonnes.extend(["Brut", "Part salariale", "Part patronale", "Net imposable", "Net à payer avant impôt", "PAS", "Coût employeur"].map(ColonneRendue::de_nombres));
    let total = |sorte, titre: &str, t: &documents::etats_paie::Totaux| {
        // Un total n'a pas de mois.
        let mut cellules = vec![None, Some(titre.to_string()), Some(t.bulletins_dit())];
        cellules.extend(t.sommes_dites().into_iter().map(Some));
        RangeeRendue::de(sorte, cellules)
    };
    let mut rangees = Vec::new();
    for g in &l.groupes {
        for x in &g.lignes {
            // Le spectacle de la ligne ; sans spectacle, sa nature de contrat.
            let quoi = if x.spectacle.is_empty() { x.libelle_nature.clone() } else { x.spectacle.clone() };
            let mut cellules = vec![Some(x.mois.to_string()), Some(x.salarie.clone()), Some(quoi)];
            cellules.extend(x.montants().into_iter().map(|m| match m {
                Some(m) => Some(socle::texte::chiffres_en_euros(m)),
                None => Some(MONTANT_TU.to_string()),
            }));
            rangees.push(RangeeRendue::de(SorteDeRangee::Ligne, cellules));
        }
        rangees.push(total(SorteDeRangee::SousTotal, &g.total_dit, &g.totaux));
    }
    rangees.push(total(SorteDeRangee::TotalGeneral, "TOTAL GÉNÉRAL", &l.totaux));
    TableauRendu::de(colonnes, rangees)
}

/// Ce que la boite qui note une annee regularisee montre d'abord : la cotisation de l'annee.
#[derive(Debug, Clone, Serialize)]
struct ValeursDeLaCasc {
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    montant: socle::grandeurs::Montant,
}

const NOTER_REGULARISEE: Affiche = Affiche::new("Noter comme régularisé");
const ENVOYER_LES_COURRIELS: Affiche = Affiche::new("Envoyer les 2 courriels");
const OUVRIR_LES_FICHIERS: &str = "Ouvrir les fichiers";

/// LA REGULARISATION CASC-SVP `r` A L'ECRAN, dans l'ordre ou on la vit : son titre et ses avertissements ; les virements,
/// une annee par rang, chacune son geste qui la note regularisee (`casc-regularise`) ; les deux courriels, depuis la
/// boite (`casc-envoyer`, qui exige le mot de passe du logiciel et fait saisir la date de chaque virement, la boite
/// posee) ou a la main (les fichiers a ouvrir, quand ils sont ecrits) ; leur texte, replie ; le detail par mois.
fn ecran_de_la_casc(ctx: &Contexte, r: &crate::importation::casc::Regularisation) -> R<(Vec<RangDeLEcran<GesteDesEtats, ValeursDesEtats, SansCharge>>, Vec<crate::ecran::Depliant>, TableauRendu)> {
    use crate::ecran::{Depliant, LigneDuDepliant};
    let mut rangs = vec![RangDeLEcran::dit(format!("Régularisation CASC-SVP — {} — {}", r.periode, socle::texte::euros(r.total)), r.avertissements.clone())];
    for a in &r.annees {
        let noter = GesteDeRoute::avec_cases(Route::CascRegularise, crate::etapes::ChargeAnnee { annee: a.annee }, NOTER_REGULARISEE, vec![cle!(ChargeCascRegularise, vire_le), cle!(ChargeCascRegularise, montant)], ValeursDeLaCasc { montant: a.cotisation }, SansCharge {})
            .disant(vec![format!("CASC-SVP {} : {}, {}.", a.annee, socle::texte::euros(a.cotisation), a.libelle_dit)])
            .parmi(GesteDesEtats::Annee, ValeursDesEtats::Casc, |_| SansCharge {});
        rangs.push(RangDeLEcran { gestes: vec![noter], ..RangDeLEcran::dit(a.annee.to_string(), vec![format!("{}, {}", socle::texte::euros(a.cotisation), a.libelle_dit)]).dans(&r.virements_titre) });
    }
    rangs.push(RangDeLEcran::dit(String::new(), vec!["Vers Audiens Santé Prévoyance – Encaissement. L'IBAN se lit dans l'espace employeur Audiens ou sur la page employeurs du CASC-SVP.".to_string()]).dans(&r.virements_titre));
    const COURRIELS: &str = "Les deux courriels";
    // L'ENVOI DES DEUX COURRIELS, la boite posee : sa case `vire_le` (une table annee -> jour) se saisit une date par
    // annee, sous son annee (`date_libelle`).
    let depuis_la_boite = match r.boite_liee {
        true => {
            let envoi = GesteDeRoute::avec_cases(Route::CascEnvoyer, SansCharge {}, ENVOYER_LES_COURRIELS, vec![cle!(ChargeCasc, vire_le)], SansCharge {}, SansCharge {})
                .principal()
                .exigeant(crate::coffre::demande_d_un_acte(&ctx.racine, GESTE_CASC)?)
                .en_parties(cle!(ChargeCasc, vire_le), r.annees.iter().map(|a| crate::fiches::PartieDeLaFiche::ouverte(a.annee.to_string(), a.date_libelle.clone(), crate::catalogue::Forme::Date, None)).collect())
                .montrant_les_courriels(crate::imprevus::CircuitDesCourriels::Courriel)
                .parmi(GesteDesEtats::Rien, |_| ValeursDesEtats::default(), |_| SansCharge {});
            let dit = "Audiens reçoit les masses et les dates des virements ; le CASC-SVP, la liste nominative. Une copie reste dans le dossier, et les années sont notées régularisées.";
            RangDeLEcran { gestes: vec![envoi], ..RangDeLEcran::dit("Depuis la boîte".to_string(), vec![dit.to_string()]) }
        }
        false => RangDeLEcran::dit("Depuis la boîte".to_string(), vec![concat!("La boîte courriel n'est pas posée : ", droit::page!(MotsDePasse), ". Une fois posée, l'envoi se fait d'ici en un clic.").to_string()]),
    };
    rangs.push(depuis_la_boite.dans(COURRIELS));
    let a_la_main = RangDeLEcran::dit("À la main".to_string(), vec!["Joindre la liste nominative au courriel du CASC-SVP, recopier les deux courriels ci-dessous, puis noter chaque année régularisée.".to_string()]).dans(COURRIELS);
    let dossiers = r.dossier.iter().map(|d| crate::ecran::DossierDuRang { dit: String::new(), ou: crate::ecran::OuEstLeDossier::Poste { chemin: d.clone() }, ouvrir: OUVRIR_LES_FICHIERS }).collect();
    rangs.push(RangDeLEcran { dossiers, ..a_la_main });
    let courriel = |titre: &str, c: &crate::importation::casc::Courriel| Depliant::de(format!("{} — {}", titre, c.entete_dit), vec![LigneDuDepliant { titre: None, dit: c.corps.lines().map(str::to_string).collect() }]);
    let replis = vec![courriel("Courriel à Audiens", &r.courriel_audiens), courriel("Courriel au CASC-SVP", &r.courriel_casc)];
    let mut rangees: Vec<RangeeRendue> = r.mois.iter().map(|m| RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(m.libelle.clone()), Some(socle::texte::chiffres_en_euros(m.masse)), Some(socle::texte::pourcent(m.taux)), Some(socle::texte::chiffres_en_euros(m.cotisation))])).collect();
    rangees.extend(r.annees.iter().map(|a| RangeeRendue::de(SorteDeRangee::SousTotal, vec![Some(a.annee.to_string()), Some(socle::texte::chiffres_en_euros(a.masse)), None, Some(socle::texte::chiffres_en_euros(a.cotisation))])));
    let detail = TableauRendu::de(vec![ColonneRendue::de_texte("Mois"), ColonneRendue::de_nombres("Masse"), ColonneRendue::de_nombres("Taux"), ColonneRendue::de_nombres("CASC")], rangees).intitule("Détail par mois");
    Ok((rangs, replis, detail))
}

/// Le geste de `casc-envoyer`, tel que la demande du mot de passe le dit.
const GESTE_CASC: &str = "envoyer à Audiens et au CASC-SVP les deux courriels de la régularisation";

/// Le geste de `dossier-envoyer`, tel que la demande du mot de passe le dit.
const GESTE_DOSSIER: &str = "envoyer par courriel à chaque salarié choisi son dossier";

/// CHAQUE SALARIE DES PAPIERS A RENVOYER (le courriel perdu, efface) A SON ADRESSE, lue avant que rien ne parte.
pub(crate) fn adresses_des_papiers(ctx: &Contexte, papiers: &[crate::contrats::PapierRessorti]) -> R<()> {
    adresses_de(ctx, &papiers.iter().map(|p| p.salarie.clone()).collect::<Vec<_>>()).map(|_| ())
}

/// LES PAPIERS DEJA PARTIS REPARTENT TELS QUELS (`demander-signature`, `renvois`), un courriel par salarie, la preuve deja
/// verifiee par l'envoi qui le demande. Rend la phrase qui le dit.
pub(crate) fn renvoyer_les_papiers(ctx: &Contexte, papiers: &[crate::contrats::PapierRessorti], mois: socle::mois::Mois, preuve: &Preuve, ouvrir: Ouvrir) -> R<String> {
    let mut servis: Vec<PiecesDUnSalarie> = Vec::new();
    for p in papiers {
        let i = match servis.iter().position(|s| s.salarie == p.salarie) {
            Some(i) => i,
            None => {
                servis.push(PiecesDUnSalarie { salarie: p.salarie.clone(), pieces: Vec::new(), liste: Vec::new(), reedition: false });
                servis.len() - 1
            }
        };
        servis[i].liste.push(p.dit.clone());
        // Deux contrats d'un salarie partis dans le meme PDF n'en font qu'une piece.
        if !servis[i].pieces.contains(&p.fichier) {
            servis[i].pieces.push(p.fichier.clone());
        }
    }
    envoyer_aux_salaries(ctx, &servis, &mois.libelle(socle::mois::Graphie::Accentuee), &[documents::CategorieDeDocument::ContratsSignes], preuve, INTERFACE, ouvrir)?;
    Ok(format!("Renvoyé en copie : {}.", servis.iter().map(|s| format!("{} ({})", ctx.nomme(&s.salarie), s.liste.join(", "))).collect::<Vec<_>>().join(" ; ")))
}

/// Le verbe unique, `exporter <etat>` (`ecrire`) ou `exporter-apercu <etat>` (rien n'est ecrit) : l'etat demande, et ce
/// qu'il montre, qui se pose sous les gestes de l'ecran des etats.
fn exporter(ctx: &Contexte, c: &ChargeExporter, ecrire: bool) -> R<EtatExporte> {
    let nom = |f: &Option<std::path::PathBuf>| -> R<Option<String>> { f.as_deref().map(|p| NomDeFichier::du(p).map(String::from)).transpose() };
    // Le fichier ecrit du livre ou d'un tableau, tel que sa boite le propose : le telecharger, ou ouvrir son dossier.
    let propose = |f: &Option<std::path::PathBuf>, quoi: &str| -> R<Option<socle::ecran::FichierEcrit>> {
        f.as_deref().map(|p| socle::ecran::FichierEcrit::de(&ctx.racine, p, "Fichier écrit".to_string(), format!("{} : {}.", NomDeFichier::du(p)?, quoi))).transpose()
    };
    let exporte = exporter_objet(ctx, c, ecrire)?;
    // Les ecritures comptables ecrites retiennent le logiciel du comptable et l'analytique : l'export suivant les propose.
    if c.etat == EtatDExport::EcrituresComptables && matches!(&exporte, Exporte::Tableau(t) if t.fichier.is_some()) {
        ChoixCompta::retenir(&ctx.racine, c.logiciel, c.analytique == Some(true))?;
    }
    // Ce que l'etat dit et montre ; l'ecran des etats, ses cases et ses gestes, reste au-dessus.
    let mut ecran = EcranDesEtats::vide();
    let mut fichier_ecrit = None;
    // (l'etat, son titre, les fichiers ecrits)
    let (titre, ecrits, etat) = match exporte {
        Exporte::Casc(r) => {
            let ecrits = r.fichiers.iter().map(|f| NomDeFichier::du(f).map(String::from)).collect::<R<Vec<_>>>()?;
            let (rangs, replis, detail) = ecran_de_la_casc(ctx, &r)?;
            ecran.rangs.extend(rangs);
            ecran.replis.extend(replis);
            ecran.tableaux.push(detail);
            (r.periode.clone(), ecrits, EtatRendu::Casc(r))
        }
        Exporte::Livre(l) => {
            let bulletins = l.totaux.bulletins();
            let partiels: Vec<String> = l
                .totaux
                .inconnus()
                .iter()
                .map(|(colonne, n)| {
                    let sur = bulletins.saturating_sub(*n);
                    format!("{} sur {} bulletin{} sur {}", colonne.cle().replace('_', " "), sur, if sur == 1 { "" } else { "s" }, bulletins)
                })
                .collect();
            let mut dit = l.avertissements.clone();
            if !partiels.is_empty() {
                dit.push(format!("Totaux partiels : {}.", partiels.join(" ; ")));
            }
            let titre = format!("{} — {}", socle::liste::ListeFermee::libelle(&EtatDExport::LivreDePaie)?, l.periode);
            ecran.rangs.push(RangDeLEcran::dit(titre, dit));
            ecran.tableaux.push(ecran_du_livre(&l));
            fichier_ecrit = propose(&l.fichier, &l.periode)?.map(|f| f.sachant(l.avertissements.clone()));
            (l.periode.clone(), nom(&l.fichier)?.into_iter().collect(), EtatRendu::Livre(l))
        }
        Exporte::Tableau(mut t) => {
            // Ce qu'une case regle (le compte a ajouter au plan comptable) se dit une fois, dans un encart qui y mene.
            for a in std::mem::take(&mut t.a_completer) {
                ecran.encarts.push(crate::Encart::de_l_avertissement(&a)?);
            }
            let mut dit = t.avertissements.clone();
            if t.donnees_personnelles {
                dit.push(PERSONNELLES.to_string());
            }
            let titre_de_l_etat = match &t.sous_titre {
                Some(s) => format!("{} — {} — {}", t.titre, t.periode, s),
                None => format!("{} — {}", t.titre, t.periode),
            };
            ecran.rangs.push(RangDeLEcran::dit(titre_de_l_etat, dit));
            ecran.tableaux.extend(documents::tableaux_export::ecran(&t));
            if !t.sources.is_empty() {
                let lignes = t.sources.iter().map(|x| crate::ecran::LigneDuDepliant { titre: None, dit: vec![x.clone()] }).collect();
                ecran.replis.push(crate::ecran::Depliant::de("Sources".to_string(), lignes));
            }
            // Le fichier pour la banque, ecrit a cote de l'etat des virements, se propose dans la meme boite.
            fichier_ecrit = match (propose(&t.fichier, &t.titre)?, t.fichier_pour_la_banque.as_deref()) {
                (Some(pdf), Some(banque)) => {
                    let dit = format!("{} : les mêmes virements, à déposer dans l'espace en ligne de la banque (virements groupés, ou remise de fichier).", NomDeFichier::du(banque)?);
                    Some(pdf.avec(socle::ecran::FichierJoint::de(&ctx.racine, banque, dit, "Télécharger le fichier pour la banque")?))
                }
                (f, _) => f,
            }
            // Ce que l'etat dit de lui-meme (un IBAN qui manque, un fichier qui ne s'ecrit pas) se lit aussi dans la boite
            // du fichier : « Préparer les virements » ne montre qu'elle.
            .map(|f| f.sachant(t.avertissements.clone()));
            let mut ecrits: Vec<String> = nom(&t.fichier)?.into_iter().collect();
            ecrits.extend(nom(&t.fichier_pour_la_banque)?);
            (t.titre.clone(), ecrits, EtatRendu::Tableau(t))
        }
    };
    // Le nom de chaque fichier ecrit part dans la reponse (`fichier`, `fichiers`) : la phrase le dit en mots.
    let phrase = match (ecrire, ecrits.len()) {
        (false, _) => socle::phrase!("{} : aperçu, rien n'est écrit.", titre),
        (true, 0) => socle::phrase!("{} : aucun fichier écrit.", titre),
        (true, 1) => socle::phrase!("{} : le fichier est écrit.", titre),
        (true, n) => socle::phrase!("{} : {} fichiers écrits.", titre, n),
    };
    Ok(EtatExporte { phrase, etat, fichier_ecrit, apres: ApresLeGeste::PoserDessous, ecran })
}

/// Ce qu'un export rend, avant d'etre mis en JSON (le chemin ecrit en entier, chaque montant dans sa grandeur).
pub(crate) enum Exporte {
    Casc(crate::importation::casc::Regularisation),
    Livre(documents::etats_paie::LivreDePaie),
    Tableau(documents::tableaux_export::Tableau),
}

/// `exporter`, avant la mise en JSON.
pub(crate) fn exporter_objet(ctx: &Contexte, c: &ChargeExporter, ecrire: bool) -> R<Exporte> {
    use documents::etats_paie::Demande;
    let etat = c.etat;
    let etats: Vec<&documents::plan_comptable::EtatLivre> = documents::plan_comptable::tables().etats().map(|(e, _)| e).collect();
    let Some(forme) = etats.iter().find(|e| e.etat == etat) else {
        let mut noms: Vec<&str> = etats.iter().map(|e| e.etat.as_str()).collect();
        noms.sort_unstable();
        return Err(refus(format!("État inconnu : « {} ». Les états possibles sont {}.", etat, noms.join(", "))));
    };
    let demande = |q: &str| forme.questions.iter().any(|x| x == q);
    // Ce que l'etat ne demande pas ne lui est pas passe (`Demande` n'en porte pas) : un regroupement n'a pas de sens pour
    // les cotisations.
    let regroupement = if demande("regroupement") { Some(choisi("regroupement", c.regroupement, &forme.regroupements)?) } else { None };
    // Le logiciel du comptable, quand l'etat le demande et que la charge le dit, fixe le format.
    let du_logiciel = if demande("logiciel") { c.logiciel.and_then(|l| tables().logiciels.iter().find(|x| x.logiciel == l)).map(|l| l.format) } else { None };
    let format = if forme.formats.is_empty() { None } else { Some(choisi("format", du_logiciel.or(c.format), &forme.formats)?) };
    // Ce qui manque se refuse ensemble, en un appel : la periode d'abord, quand l'etat la demande (rien ne la devine).
    let mut manques = Vec::new();
    if demande("periode") && c.periode.is_none() {
        manques.push(("periode", "choisir la période : un mois, une année, ou toutes les années".to_string()));
    }
    let regroupement = match regroupement {
        None => None,
        Some(Ok(r)) => Some(r),
        Some(Err(m)) => {
            manques.push(m);
            None
        }
    };
    let format = match format {
        None => None,
        Some(Ok(f)) => Some(f),
        Some(Err(m)) => {
            manques.push(m);
            None
        }
    };
    refus_des_cases(manques)?;
    // Une periode non dite n'est ni un mois, ni une annee, ni toutes : l'etat qui en a besoin la demande.
    let (mois, annee, toutes) = match c.periode {
        Some(p) => p.en_trois(),
        None => (None, None, false),
    };
    let journal = envois::journal::lu(&ctx.racine)?;
    // Les porteurs des mois que l'etat lit, jusqu'au dernier de sa periode.
    let jusqu_a = match (mois, annee) {
        (Some(m), _) => Some(m),
        (None, Some(a)) => socle::mois::PeriodeDemandee::Annee(a).dernier_mois(),
        (None, None) => None,
    };
    let porteurs = compagnie::etat_dsn::porteurs_des_corrections(ctx, &journal, jusqu_a)?;
    let departs = journal.departs;
    let d = Demande {
        mois,
        annee,
        toutes,
        regroupement,
        format,
        coordonnees: demande("coordonnees") && c.coordonnees == Some(true),
        ecrire,
        logiciel: c.logiciel,
        analytique: demande("logiciel") && c.analytique == Some(true),
        departs,
        porteurs: std::rc::Rc::new(porteurs),
    };
    use EtatDExport as E;
    let tableau = match etat {
        E::RegularisationCascSvp => {
            let demande = crate::importation::casc::Demande { mois: d.mois, annee: d.annee, toutes_les_annees: d.toutes, boite_liee: crate::ouverture::boite_liee(ctx)?, jusqu_a: None, annees: Vec::new(), vire_le: Vec::new() };
            let mut r = crate::importation::casc::regularisation(ctx, &demande)?.dossier()?;
            if d.ecrire {
                crate::importation::casc::ecrire(ctx, &mut r)?;
            }
            return Ok(Exporte::Casc(r));
        }
        E::LivreDePaie => return Ok(Exporte::Livre(documents::etats_paie::livre_de_paie(ctx, &d)?)),
        E::LivreDePaieDetaille => documents::etats_paie::livre_detaille(ctx, &d),
        E::RecapitulatifAnnuel => documents::etats_paie::recapitulatif_annuel(ctx, &d),
        E::MasseSalariale => documents::etats_paie::masse_salariale(ctx, &d),
        E::EtatDesVirements => documents::etats_paie::etat_des_virements(ctx, &d),
        E::PrelevementALaSource => documents::etats_paie::prelevement_a_la_source(ctx, &d),
        E::CotisationsParOrganisme => declarations::etats_organismes::cotisations_par_organisme(ctx, &d),
        E::VersementsOrganismes => declarations::etats_organismes::versements_organismes(ctx, &d, &crate::gestes::depart::dsn_du_mois),
        E::BordereauUrssaf => declarations::etats_organismes::bordereau_urssaf(ctx, &d, &crate::gestes::depart::dsn_du_mois),
        E::FcapSvp => declarations::etats_organismes::fcap_svp(ctx, &d),
        E::Afdas2642 => declarations::etats_organismes::afdas_2642(ctx, &d),
        E::ParitarismeBranche => declarations::etats_organismes::paritarisme_branche(ctx, &d),
        E::ReductionGenerale => documents::etats_paie::reduction_generale(ctx, &d),
        E::Assiettes => documents::etats_paie::assiettes(ctx, &d),
        E::HeuresEtCachets => documents::etats_paie::heures_et_cachets(ctx, &d),
        E::CoutParSpectacle => documents::etats_paie::cout_par_spectacle(ctx, &d),
        E::Contrats => documents::etats_personnel::liste_des_contrats(ctx, &d),
        E::RegistreDuPersonnel => documents::etats_personnel::registre_du_personnel(ctx, &d),
        E::FichierDuPersonnel => documents::etats_personnel::fichier_du_personnel(ctx, &d),
        E::JournalDesDeclarations => documents::etats_personnel::journal_des_declarations(ctx, &d, &actes_du_journal(ctx)?),
        E::EcrituresComptables => documents::etats_compta::ecritures_comptables(ctx, &d),
        E::GrandLivrePaie => documents::etats_compta::grand_livre(ctx, &d),
        E::BalancePaie => documents::etats_compta::balance(ctx, &d),
        E::ProvisionConges => documents::etats_compta::provision_conges(ctx, &d),
        E::TaxeSurLesSalaires => documents::etats_compta::taxe_sur_les_salaires(ctx, &d),
    }?;
    Ok(Exporte::Tableau(tableau))
}

const CORPS_DOSSIER: &str = "Bonjour {prenom},\n\nTu trouveras ci-joint ton dossier de salarié{periode} : {liste}.\n\n{reedition}Bien à toi,\n{signataire}\n{raison_sociale}\n";

/// Ce que le courriel dit des contrats, quand le dossier en porte : eux seuls se reeditent (les bulletins et les
/// certificats sont les pages memes de l'archive ; le reste se prend tel quel).
const REEDITION_CONTRATS: &str = "Les contrats ont été réédités par notre logiciel de paie depuis les données\nd'origine : les numéros et les montants sont ceux des contrats qui t'ont été\nremis ; seule la mise en page peut avoir changé depuis.\n\n";

charge! {
    motdepasse = crate::declaration::dit("Mot de passe du logiciel", "le mot de passe du logiciel ; sans lui, le moteur le demande à un humain");
    /// La charge de `dossier-envoyer` : les salaries nommes, la periode, les sortes de pieces nommees : rien ne part a
    /// qui n'est pas coche.
    /// L'envoi refait le dossier de chacun : ni apercu, ni dossier d'ensemble.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDossierEnvoyer {
        salaries: socle::forme::AuMoinsUn<droit::contexte::IdSalarie> = SALARIES_DU_DOSSIER,
        periode: socle::mois::PeriodeDemandee = PERIODE,
        categories: socle::forme::AuMoinsUn<documents::CategorieDeDocument> = SORTES_DU_DOSSIER,
    }
}

/// La route `dossier-envoyer` : le dossier se refait ici (`dossier_salarie`, un fichier par salarie, ecrit dans
/// `exports/dossiers/`), puis part a chaque salarie par la boite de la compagnie. La reponse est celle du dossier
/// (`DossierRendu`) et, sous `envoi`, ce que l'envoi a fait.
fn dossier_envoyer(ctx: &Contexte, c: ChargeDossierEnvoyer, motdepasse: Option<&socle::secret::Secret>, ouvrir: Ouvrir) -> R<DossierRendu> {
    let demande = |apercu: bool| DemandeDeDossier {
        salaries: c.salaries.clone(),
        periode: c.periode,
        categories: c.categories.clone(),
        apercu: Some(apercu),
    };
    // CE QUI PARTIRAIT, SANS RIEN ECRIRE : chacun a son adresse, puis la preuve ; le dossier ne s'ecrit qu'ensuite.
    let vu = construire::<UnFichierParSalarie>(ctx, &demande(true))?;
    adresses_de(ctx, &vu.salaries)?;
    let forme = verifier_preuve(ctx, Some(&Preuve::du_mot_de_passe(motdepasse.cloned())), &crate::coffre::demande(&ctx.racine, GESTE_DOSSIER)?)?;
    let d = construire::<UnFichierParSalarie>(ctx, &demande(false))?;
    let envoi = envoyer_dossier(ctx, &d, &Preuve { donnee: Some(forme), ..Preuve::default() }, INTERFACE, ouvrir)?;
    let phrase = socle::phrase!("Dossier de {} ({}) : {}.", d.salaries.iter().map(|c| ctx.nomme(c)).collect::<Vec<_>>().join(", "), d.periode, socle::ecran::compte(d.ecrit.fichiers().len(), "fichier joint", "fichiers joints"));
    let questions = questions_apres_le_dossier(ctx, c.salaries, c.periode, c.categories)?;
    DossierRendu::de(d, phrase, Some(envoi), None, questions)
}

/// Chacun de `cles` a une adresse dans sa fiche ; sinon le refus qui le nomme. Rien n'est parti.
fn adresses_de(ctx: &Contexte, cles: &[droit::contexte::IdSalarie]) -> R<Vec<String>> {
    cles.iter()
        .map(|cle| {
            let s = ctx.fiche_lue(cle)?;
            s.email.en_texte().ok_or_else(|| {
                droit::fiche::CaseARemplir::du_salarie(cle, &ctx.nomme(cle), droit::fiche::CaseSalarie::Email)
                    .refus(socle::echec::Classe::Refuse, format!("Il manque l'adresse e-mail de {}. Rien n'est parti.", ctx.nomme(cle)))
            })
        })
        .collect()
}

/// Envoie a chaque salarie SON dossier, par la boite de la compagnie.
fn envoyer_dossier(ctx: &Contexte, d: &Dossier<UnFichierParSalarie>, preuve: &Preuve, qui: &str, ouvrir: Ouvrir) -> R<DossierEnvoye> {
    // Un dossier construit pour partir est ecrit : un fichier par salarie.
    let fichiers = &d.ecrit.0;
    if fichiers.len() != d.salaries.len() {
        return Err(socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Le dossier à envoyer a {} fichiers pour {} salariés."), fichiers.len(), d.salaries.len())));
    }
    let servis: Vec<PiecesDUnSalarie> = d
        .salaries
        .iter()
        .zip(fichiers)
        .map(|(cle, f)| {
            let ses_pages = d.pages.get(cle.as_str());
            PiecesDUnSalarie {
                salarie: cle.clone(),
                pieces: vec![f.clone()],
                liste: d.categories.iter().filter(|c| ses_pages.is_some_and(|p| p.get(c.texte()).is_some())).map(|c| c.libelle().to_lowercase()).collect(),
                reedition: ses_pages.is_some_and(|p| p.get(documents::CategorieDeDocument::Contrats.texte()).is_some()),
            }
        })
        .collect();
    envoyer_aux_salaries(ctx, &servis, &d.periode, &d.categories, preuve, qui, ouvrir)
}

/// Ce qu'un salarie recoit : ses pieces jointes, ce que le courriel en nomme, et si ses contrats sont reedites.
struct PiecesDUnSalarie {
    salarie: droit::contexte::IdSalarie,
    pieces: Vec<std::path::PathBuf>,
    liste: Vec<String>,
    reedition: bool,
}

/// UN COURRIEL A CHACUN DE `servis`, avec ses pieces (son dossier, ou les papiers qu'on lui renvoie).
/// Irreversible : la meme preuve que les pieces du mois, le meme journal.
fn envoyer_aux_salaries(ctx: &Contexte, servis: &[PiecesDUnSalarie], periode: &str, categories: &[documents::CategorieDeDocument], preuve: &Preuve, qui: &str, ouvrir: Ouvrir) -> R<DossierEnvoye> {
    let mut messages: Vec<Message<droit::contexte::IdSalarie>> = Vec::new();
    let adresses = adresses_de(ctx, &servis.iter().map(|s| s.salarie.clone()).collect::<Vec<_>>())?;
    for (servi, email) in servis.iter().zip(adresses) {
        let cle = &servi.salarie;
        let s = ctx.fiche_lue(cle)?;
        let prenom = s.prenom_affichage.portee().or(s.prenom.portee()).ok_or_else(|| s.a_remplir(droit::fiche::CaseSalarie::Prenom).manque())?.to_string();
        let signataire = ctx.entreprise.signataire.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Signataire)?;
        let signe = signataire.prenom_affichage.remplie().or(signataire.prenom.portee()).ok_or_else(|| droit::fiche::LeSignataire.a_remplir(droit::fiche::CaseSignataire::Prenom).manque())?;
        let corps = envoi::formater(
            CORPS_DOSSIER,
            &[
                ("prenom", prenom.clone()),
                ("periode", if periode == "toute la période" { String::new() } else { format!(" ({})", periode) }),
                ("liste", servi.liste.join(", ")),
                ("reedition", if servi.reedition { REEDITION_CONTRATS.to_string() } else { String::new() }),
                ("signataire", signe.to_string()),
                ("raison_sociale", ctx.entreprise.nommee().ok_or_else(|| ctx.entreprise.a_remplir(droit::fiche::CaseEntreprise::RaisonSociale).manque())?.to_string()),
            ],
        );
        messages.push(Message {
            pour: cle.clone(),
            nom: ctx.nomme(cle),
            destinataire: email.to_lowercase(),
            sujet: format!("Ton dossier de salarié — {}", periode),
            corps,
            pieces: servi.pieces.clone(),
            html: None,
        });
    }
    verifier_preuve(ctx, Some(preuve), &crate::coffre::demande(&ctx.racine, GESTE_DOSSIER)?)?;
    let mut client = ouvrir()?;
    let expediteur = expediteur_de(client.as_ref())?;
    let detail = journal::DetailDossier {
        periode: periode.to_string(),
        categories: categories.to_vec(),
        salaries: servis
            .iter()
            .flat_map(|s| s.pieces.iter().map(|p| Ok(journal::DossierServi { cle: s.salarie.clone(), piece: Some(NomDeFichier::du(p)?) })))
            .collect::<R<Vec<_>>>()?,
        expediteur: expediteur.clone(),
        partis: None,
        echec_a: None,
    };
    // Le dossier se renvoie depuis les Exports, d'ou il est parti.
    crate::envois_en_fond::partir(ctx, || Ok(crate::envois_en_fond::EnvoiQuiPart { quoi: socle::ecran::compte(messages.len(), "dossier de salarié", "dossiers de salariés"), place: crate::envois_en_fond::PlaceDeLEnvoi::Ailleurs, refaire: None, avertissements: Vec::new() }))?;
    let partis = match envoi::envoyer_suivi(&messages, &expediteur, client.as_mut(), None, None) {
        Ok(p) => p,
        Err(e) => {
            noter_echec_d_envoi(ctx, journal::Ligne::DossierSalarie, None, qui, &e.partis, &e.echoue, &e.echec.phrase, detail, None)?;
            return Err(e.echec);
        }
    };
    noter(ctx, journal::Ligne::DossierSalarie(par_courriel(None, qui, true, &en_liste(&partis, ", "), "", detail, None)))?;
    Ok(DossierEnvoye { partis, messages: messages.len(), expediteur })
}

/// Les actes du journal des envois, tels que le journal des declarations les montre.
fn actes_du_journal(ctx: &Contexte) -> R<Vec<documents::etats_personnel::ActeDuJournal>> {
    let lignes = journal::lu(&ctx.racine).map_err(|m| m.reclasser(Classe::Disque))?.lignes;
    Ok(lignes
        .iter()
        .map(|l| documents::etats_personnel::ActeDuJournal {
            quand: l.quand(),
            quoi: l.acte(),
            remise: l.remise(),
            mois: l.mois(),
            mode: l.mode(),
            accepte: l.accepte(),
            fichier: l.fichier().cloned(),
            destinataire: l.destinataire().to_string(),
            reponse: l.reponse().to_string(),
            origine: l.origine().to_string(),
        })
        .collect())
}

/// Le jour de chaque virement fait, par annee : un objet `{annee: jour}`, une partie par annee (le geste d'envoi les
/// rend : `ecran_de_la_casc`) ; une annee sans jour (`null`) n'a pas de virement fait.
impl ValeurDeLaCharge<ParSaForme> for std::collections::BTreeMap<Annee, Option<Jour>> {
    const FORME: Forme = Forme::Parties(&[]);
}

charge! {
    motdepasse = dit("Mot de passe du logiciel", "le mot de passe du logiciel ; sans lui, le moteur le demande à un humain");
    /// La charge de `casc-envoyer` : le jour de chaque virement fait, par annee (AAAA-MM-JJ) ; le mot de passe du
    /// logiciel tape pour l'envoi, l'enveloppe le prend (`Charge::mot_de_passe`).
    #[derive(Debug)]
    struct ChargeCasc {
        vire_le: std::collections::BTreeMap<Annee, Option<Jour>> = dit("Virements faits", "{année: jour du virement fait, AAAA-MM-JJ}"),
    }
}

/// Envoie les deux courriels de la regularisation, APRES les virements.
/// Irreversible. `vire_le` : {annee: AAAA-MM-JJ}, une date par virement fait ; le dossier envoye est celui de ces
/// annees-la, exactement.
///
/// Dans cet ordre : la boite, la preuve, le dossier (ecrit, pour que la liste nominative jointe soit celle du jour),
/// l'envoi, puis ce qui s'en garde -- les deux `.eml` dans `exports/casc-svp/envoyes/`, la ligne de
/// journal, et les annees notees regularisees. Rien de tout cela ne s'ecrit si l'envoi casse.
fn casc_envoyer(ctx: &Contexte, c: ChargeCasc, motdepasse: Option<&socle::secret::Secret>, ouvrir: Ouvrir) -> R<CascEnvoyee> {
    let qui = INTERFACE;
    use crate::importation::casc::{ecrire, regularisation, Demande};
    let aujourdhui = socle::temps::jour_de_paris();
    let mut dates: Vec<(socle::mois::Annee, Jour)> = Vec::new();
    for (a, jour) in c.vire_le.iter().filter_map(|(a, j)| j.map(|j| (a, j))) {
        if jour > aujourdhui {
            return Err(refus(format!(
                "Le virement {} est daté du {}, qui n'est pas encore arrivé : le courriel annonce un virement FAIT. Rien n'est parti.",
                a,
                jour.jj_mm_aaaa()
            )));
        }
        dates.push((*a, jour));
    }
    if dates.is_empty() {
        return Err(refus("Aucune date de virement : les courriels annoncent des virements faits, ils partent après. Rien n'est parti."));
    }
    let mut annees_voulues: Vec<socle::mois::Annee> = dates.iter().map(|(a, _)| *a).collect();
    annees_voulues.sort();

    // La boite et la preuve, puis le dossier, ecrit : la liste nominative jointe est celle du jour.
    let mut r = regularisation(ctx, &Demande { mois: None, annee: None, toutes_les_annees: true, jusqu_a: None, annees: annees_voulues.clone(), vire_le: dates.clone(), boite_liee: false })?.dossier()?;
    let manquent: Vec<String> = annees_voulues.iter().filter(|a| !r.annees.iter().any(|x| x.annee == **a)).map(|a| a.to_string()).collect();
    if !manquent.is_empty() {
        return Err(refus(format!("Rien à régulariser pour {} (déjà fait, ou aucune DSN déposée). Rien n'est parti.", manquent.join(", "))));
    }

    verifier_preuve(ctx, Some(&Preuve::du_mot_de_passe(motdepasse.cloned())), &crate::coffre::demande(&ctx.racine, GESTE_CASC)?)?;
    let mut client = ouvrir()?;

    // La liste nominative est la premiere chose qu'ecrit le dossier (`casc::ecrire`) : si elle ne peut s'ecrire, le refus
    // tombe avant tout autre fichier, et rien ne part.
    let dossier = ecrire(ctx, &mut r)?;
    let classeur = dossier.join("CASC-SVP_liste-nominative.xlsx");

    // Chaque courriel porte le nom court de son organisme : celui du `.eml` garde.
    let messages: Vec<Message<NomDeFichier>> = vec![
        Message {
            pour: const { NomDeFichier::du_moteur("audiens") },
            nom: "Audiens".into(),
            destinataire: r.courriel_audiens.a.clone(),
            sujet: r.courriel_audiens.objet.clone(),
            corps: r.courriel_audiens.corps.clone(),
            pieces: Vec::new(),
            html: Some(courriel_en_html(&r.courriel_audiens.corps)),
        },
        Message {
            pour: const { NomDeFichier::du_moteur("casc") },
            nom: "CASC-SVP".into(),
            destinataire: r.courriel_casc.a.clone(),
            sujet: r.courriel_casc.objet.clone(),
            corps: r.courriel_casc.corps.clone(),
            pieces: vec![classeur],
            html: None,
        },
    ];
    let compte = droit::fiche::Courriel::lire(client.compte())?;
    // Chaque annee regularisee est une annee voulue : son virement a sa date.
    let date_de = |a: socle::mois::Annee| {
        dates
            .iter()
            .find(|(k, _)| *k == a)
            .map(|(_, d)| *d)
            .ok_or_else(|| socle::echec::a_la_cle(socle::du_logiciel!("Une année régularisée n'a pas la date de son virement."), "annee", a).reclasser(Classe::DefautDuLogiciel))
    };
    let annees = r.annees.iter().map(|a| Ok(journal::AnneeCasc { annee: a.annee, vire_le: date_de(a.annee)?, montant: a.cotisation })).collect::<R<Vec<_>>>()?;
    let mut detail = journal::DetailCasc {
        annees,
        mois: r.mois.iter().map(|m| m.mois).collect(),
        total: r.total,
        expediteur: compte.clone(),
        eml: Vec::new(),
        partis: None,
        echec_a: None,
    };
    // Le nom de chaque `.eml` garde se fait avant l'envoi : rien ne se refuse apres que les courriels sont partis.
    let iso = socle::paris::ecrit::seconde::texte(socle::temps::secondes());
    let horodate = NomDeFichier::lire(&format!("{}_{}{}{}", &iso[..10], &iso[11..13], &iso[14..16], &iso[17..19]))?;
    // Le nom d'un `.eml` garde : `<horodate>_CASC-SVP_<pour>.eml`.
    let casc = horodate.suivi_de(&const { NomDeFichier::du_moteur("_CASC-SVP_") });
    let emls: Vec<NomDeFichier> = messages.iter().map(|m| casc.suivi_de(&m.pour).avec_l_extension(&const { NomDeFichier::du_moteur("eml") })).collect();
    let mut copies: Vec<Vec<u8>> = Vec::new();
    // La regularisation se renvoie depuis les Exports, d'ou elle est partie.
    crate::envois_en_fond::partir(ctx, || Ok(crate::envois_en_fond::EnvoiQuiPart { quoi: "Régularisation CASC-SVP".into(), place: crate::envois_en_fond::PlaceDeLEnvoi::Ailleurs, refaire: None, avertissements: Vec::new() }))?;
    let partis = match envoi::envoyer_suivi(&messages, &compte, client.as_mut(), None, Some(&mut copies)) {
        Ok(p) => p,
        Err(e) => {
            noter_echec_d_envoi(ctx, journal::Ligne::RegularisationCasc, None, qui, &e.partis, &e.echoue, &e.echec.phrase, detail, None)?;
            return Err(e.echec);
        }
    };

    // Ce que l'envoi garde : les deux messages tels qu'ils sont partis.
    let garde = dossier.join("envoyes");
    std::fs::create_dir_all(&garde).map_err(|e| socle::echec::du_disque(&garde, &e).reclasser(Classe::Disque))?;
    for (nom, brut) in emls.iter().zip(&copies) {
        let p = garde.join(nom);
        std::fs::write(&p, brut).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
    }
    detail.eml = emls.clone();
    noter(ctx, journal::Ligne::RegularisationCasc(par_courriel(None, qui, true, &en_liste(&partis, ", "), &format!("{} courriel(s) envoyé(s)", partis.len()), detail, None)))?;
    // Les annees regularisees : leurs mois sortent des dossiers suivants. S'ecrit APRES le virement, jamais avant.
    let auj = socle::temps::secondes().a_la_seconde().jour_de_paris();
    let mut annees: Vec<RegularisationNotee> = Vec::new();
    for a in &r.annees {
        annees.push(marquer_regularise(ctx, a.annee, date_de(a.annee)?, a.cotisation, qui, auj)?);
    }
    let dites: Vec<String> = annees.iter().map(|a| a.annee.to_string()).collect();
    let notee = if dites.len() > 1 { "notées régularisées" } else { "notée régularisée" };
    Ok(CascEnvoyee {
        phrase: socle::phrase!("CASC-SVP, {} : {}, envoyé à {} ; {} {}.", r.periode, socle::texte::euros(r.total), en_liste(&partis, " et "), dites.join(" et "), notee),
        partis,
        expediteur: compte,
        periode: r.periode,
        total: r.total,
        annees,
        eml: emls,
        dossier: garde,
    })
}

/// Ce que rend `casc-envoyer` : sa phrase, les destinataires servis, la boite qui envoie, la periode et le total
/// regularises, les annees notees regularisees, les deux messages gardes et leur dossier.
#[derive(Debug, Serialize)]
struct CascEnvoyee {
    phrase: Phrase,
    partis: Vec<droit::fiche::Courriel>,
    expediteur: droit::fiche::Courriel,
    periode: String,
    #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize")]
    total: socle::grandeurs::Montant,
    annees: Vec<RegularisationNotee>,
    eml: Vec<NomDeFichier>,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: PathBuf,
}


// ------------------------------------------------------------------ les droits des intermittents, l'archive d'un mois

charge! {
    /// La charge de `droits` : le salarie dont on compte les heures (aucun : rien ne se compte, la route rend la liste),
    /// le mois du tableau (aucun : celui du jour).
    #[derive(Debug)]
    struct ChargeDroits {
        salarie: Option<droit::contexte::IdSalarie> = dit("Salarié", "la clé de sa fiche, parmi les choix que rend la route ; absent : rien ne se compte").rendue(),
        mois: Option<Mois> = dit("Mois", "le mois du tableau (le mois, l'année civile), AAAA-MM ; absent : celui du jour"),
    }
}

/// Le libelle de la case du salarie que `droits` rend.
const SALARIE_DES_DROITS: Affiche = Affiche::new("Salarié");

/// CE QUE REND `droits` : le mois, ce que vaut ce compte, et l'ecran qui se pose a la place de celui ou l'on a choisi
/// (`apres`) : la liste des intermittents dont un engagement est connu, puis ce qui se compte pour celui qu'on a choisi
/// (son nom et sa fenetre, ses comptes, ou il en est, ses notes, le tableau du mois).
#[derive(Serialize)]
struct Droits {
    phrase: Phrase,
    mois: Mois,
    phrases: Vec<String>,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranRendu<DroitsDuMois, droit::fiche::CaseDeFiche, ValeursDesDroits, ChoixDesDroits>,
}

/// Ce que la charge du choix d'un intermittent porte avant sa case : le mois du tableau (aucun : celui du jour).
#[derive(Debug, Serialize)]
struct DroitsDuMois {
    #[serde(skip_serializing_if = "Option::is_none")]
    mois: Option<Mois>,
}

/// Ce que la liste des intermittents montre : celui qu'on a choisi (aucun : rien).
#[derive(Debug, Serialize)]
struct ValeursDesDroits {
    #[serde(skip_serializing_if = "Option::is_none")]
    salarie: Option<droit::contexte::IdSalarie>,
}

/// Ce que la liste des intermittents offre : ceux dont un engagement est connu, importe ou valide.
#[derive(Debug, Serialize)]
struct ChoixDesDroits {
    salarie: Vec<crate::ouverture::Choix>,
}

/// LES HEURES ET CACHETS D'UN INTERMITTENT au regard des annexes 8 et 10 (`droit::cumul` : la fenetre, le plafond des
/// cachets d'un mois, l'enseignement plafonne, le seuil, lus du bareme) : la case qui fait choisir le salarie, parmi ceux
/// dont un engagement est connu (importe ou valide) ; pour celui qu'on a choisi, son affiliation (`cumul::position_droits` :
/// les 365 jours a sa derniere fin de contrat, sinon aujourd'hui, la date anniversaire de sa fiche disant la
/// readmission) et le tableau du mois. Le compte ne
/// porte que les engagements de cette compagnie : la phrase le dit.
fn droits(ctx: &Contexte, c: ChargeDroits) -> R<Droits> {
    use droit::cumul::{anniversaire_configure, position_droits, tableau_cumul};
    // Le mois dit ; sans lui, celui du jour (la fiche le dit).
    let mois = match c.mois {
        Some(m) => m,
        None => ctx.aujourdhui.mois_civil(),
    };
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let compagnie = engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let passe = engagement::cumul::Passe::lire(ctx, &compagnie, None, None, &departs);
    // Ce qui ne se compte pas (un contrat importe dont la piece ne dit pas ses heures, ses cachets ou son brut, un metier
    // qui ne se lit pas, une annexe qui ne se dit pas : `engagement::cumul::Passe::engagements`) se dit dans les notes de
    // son salarie, qui se choisit meme quand c'est son seul contrat.
    let engagement::cumul::LignesDeclarees { comptees: engs, non_comptees } = passe.engagements(None)?;
    let cles: BTreeSet<&droit::contexte::IdSalarie> = engs.iter().map(|e| &e.salarie).chain(non_comptees.iter().map(|n| &n.salarie)).collect();
    // Un engagement dont la fiche n'est plus la se dit par sa cle.
    let nom_de = |cle: &droit::contexte::IdSalarie| match ctx.salaries.get(cle) {
        Some(f) => crate::nom_a_l_ecran(f, cle),
        None => cle.to_string(),
    };
    let offerts: Vec<crate::ouverture::Choix> = cles.iter().map(|k| crate::ouverture::Choix::de(k, nom_de(k))).collect();
    let mut ecran = EcranRendu::vide();
    // Choisir un intermittent relit l'ecran pour lui ; personne a choisir, pas de liste.
    if !offerts.is_empty() {
        ecran.gestes.push(GesteDeRoute::avec_cases(Route::Droits, DroitsDuMois { mois: c.mois }, SALARIE_DES_DROITS, Vec::new(), ValeursDesDroits { salarie: c.salarie.clone() }, ChoixDesDroits { salarie: offerts }).en_liste("salarie"));
    }
    let mut phrases = Vec::new();
    if let Some(cle) = &c.salarie {
        // Des droits comptes sans la date que la fiche porte seraient faux : elle se redit d'abord.
        if ctx.salarie_brut(cle).is_some_and(|f| droit::fiche::porte_un_illisible(f.anniversaire_droits.as_deref())) {
            return Err(socle::echec::erreur(socle::echec::Classe::ValeurARedire, format!("La date anniversaire des droits de {} ne se lit plus : la saisir de nouveau.", nom_de(cle))));
        }
        let anniv = anniversaire_configure(ctx, cle)?;
        let a = position_droits(ctx, ctx.lu.catalogues()?, cle, &engs, anniv, None)?;
        let p = &a.position;
        use socle::grandeurs::ecrit::sans_zero::dit;
        let h = |n: socle::grandeurs::Heures| format!("{} h", dit(n));
        let (mut lignes, mut notes) = comptes_de_la_position(&a)?;
        if naissance_manque(&a) {
            notes.push("Date de naissance absente de la fiche : le plafond bas de l'enseignement s'applique, peut-être à tort.".to_string());
        }
        notes.extend(non_comptees.iter().filter(|n| n.salarie == *cle).map(|n| n.phrase()));
        // Le reexamen se fait au lendemain de la date anniversaire (annexes VIII et X, art. 9 §1 c).
        if let Some(anniversaire) = anniv {
            let jours = socle::date::Duree::ecoulee(&ctx.aujourdhui, &anniversaire);
            if !jours.nulle() {
                lignes.push(("Avant la date anniversaire".into(), jours.dite_en_abrege()));
            }
        }
        let phrase = if a.manque.est_nul() {
            socle::phrase!("Seuil atteint, avec {} h de marge.", dit(p.heures_ouverture()? - a.heures_exigees))
        } else {
            socle::phrase!("Chez nous : {} h. Les {} h se comptent chez tous ses employeurs.", dit(p.heures_ouverture()?), dit(a.heures_exigees))
        };
        if anniv.is_none() {
            let case = droit::cases_des_fiches::champ(droit::fiche::NomDeFiche::Salarie, droit::fiche::CaseSalarie::AnniversaireDroits)?
                .map(|ch| ch.libelle)
                .filter(|l| !l.is_empty())
                .ok_or_else(|| socle::fichiers::absent("anniversaire_droits (champs-base.json)"))?;
            notes.push(format!("Sans « {} » dans sa fiche, on compte une première ouverture ; la date que France Travail lui notifie dit la réadmission.", case));
        }
        let colonnes = tableau_cumul(ctx, ctx.lu.catalogues()?, cle, mois, &engs)?;
        let rangee = |quoi: &'static str, valeur: &dyn Fn(&droit::cumul::Colonne) -> String| std::iter::once(Some(quoi.to_string())).chain(colonnes.iter().map(|x| Some(valeur(x)))).collect::<Vec<_>>();
        let heures = h;
        let mut titres = vec![ColonneRendue::de_texte("")];
        titres.extend(colonnes.iter().map(|x| ColonneRendue { libelle: format!("{} {}", x.titre, x.sous_titre).trim().to_string().into(), ..ColonneRendue::de_nombres("") }));
        let tableau = TableauRendu::de_lignes(
            titres,
            vec![
                rangee("Cachets", &|x| dit(x.cachets)),
                rangee("Heures déclarées", &|x| heures(x.heures)),
                rangee("Total d'heures", &|x| heures(x.heures_equivalentes)),
                rangee("Salaire brut", &|x| socle::texte::euros(x.brut)),
            ],
        );
        let nom = nom_de(cle);
        phrases.push(format!("{} ({}) : {}", nom, p.libelle_fenetre, phrase));
        let mut dits: Vec<String> = lignes.into_iter().map(|(quoi, valeur)| format!("{} : {}", quoi, valeur)).collect();
        dits.push(phrase.to_string());
        dits.extend(notes);
        ecran.rangs.push(RangDeLEcran::dit(format!("{} — {}", nom, p.libelle_fenetre), dits));
        ecran.tableaux.push(tableau);
    }
    // L'encart dit ce que vaut le compte ; la phrase, ce que dit celui du salarie choisi : la meme ne se dit pas deux fois.
    let encart = if cles.is_empty() {
        "Aucun engagement d'intermittent n'est encore validé ni importé."
    } else {
        "Ce compte ne porte que les engagements de cette compagnie : le relevé de France Travail seul fait foi, et le seuil se compte sur tous les employeurs. Ces totaux sont un plancher."
    };
    ecran.encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::Information, "", encart.to_string()));
    let phrase = match phrases.first() {
        Some(p) => socle::phrase!("{}", p),
        None => Phrase::fixe(encart),
    };
    Ok(Droits { phrase, mois, phrases, apres: ApresLeGeste::PoserLEcran, ecran })
}

/// LA DATE DE NAISSANCE MANQUE-T-ELLE AU PLAFOND DE L'ENSEIGNEMENT de l'affiliation `a` ? Il depend de l'age : sans
/// elle, le plus bas s'applique.
pub(crate) fn naissance_manque(a: &droit::allocation::Affiliation) -> bool {
    !a.position.heures_enseignement().est_nul() && a.position.date_naissance.is_none()
}

/// CE QUE COMPTE L'AFFILIATION D'UN INTERMITTENT (`droit::allocation::Affiliation`, sa position dans sa fenetre), en
/// `[quoi, valeur]` jusqu'aux heures exigees (507, davantage a la readmission allongee), et les notes de ce qui ne compte
/// pas (des cachets au-dela du plafond d'un mois, de l'enseignement au-dela du sien) et de la readmission. Les droits des
/// salaries d'une compagnie (`droits`) et ceux d'un intermittent depuis ses pieces (`accueil::droits_des_pieces`) se
/// disent par elle ; chacun dit a sa facon qu'une date de naissance manque (`naissance_manque`).
pub(crate) fn comptes_de_la_position(a: &droit::allocation::Affiliation) -> R<(Vec<(String, String)>, Vec<String>)> {
    use socle::grandeurs::ecrit::sans_zero::dit;
    let p = &a.position;
    let c = &p.constantes;
    // Au centieme : une limite proratisee ne tombe pas toujours juste (`Heures::au_prorata`).
    let dh = |n: socle::grandeurs::Heures| dit(n.au_centieme());
    let h = |n: socle::grandeurs::Heures| format!("{} h", dh(n));
    let mois = p.mois();
    let cachets_au_dela = mois.iter().any(|m| !m.cachets_au_dela().est_nul());
    let heures_au_dela = mois.iter().any(|m| !m.heures_au_dela().est_nul());
    let mut lignes: Vec<(String, String)> = vec![("Cachets déclarés".into(), dit(p.cachets()))];
    if cachets_au_dela {
        lignes.push((format!("Retenus ({} par mois au plus)", dit(c.cachets_par_mois)), dit(p.cachets_retenus())));
    }
    lignes.push((format!("Convertis ({} h par cachet)", dit(c.heures_par_cachet)), h(p.cachets_retenus() * c.heures_par_cachet)));
    lignes.push(("Heures déclarées".into(), h(p.heures())));
    if heures_au_dela {
        lignes.push(("Heures retenues (limite mensuelle)".into(), h(p.heures_de_travail_retenues() + p.heures_enseignement())));
    }
    if !p.heures_d_un_artiste_au_dela().est_nul() {
        lignes.push((format!("Au-delà de la limite d'un artiste ({} cachets convertis par mois)", dit(c.cachets_par_mois)), format!("− {}", h(p.heures_d_un_artiste_au_dela()))));
    }
    lignes.push(("Total d'heures équivalentes".into(), h(p.heures_retenues())));
    if !p.heures_enseignement().est_nul() {
        // Deux comptes des qu'il y a de l'enseignement : ces heures ouvrent les droits (plafonnees), sans augmenter l'allocation.
        lignes.push(("Dont enseignement".into(), h(p.heures_enseignement())));
        lignes.push((format!("Enseignement retenu (plafond {} h)", dit(p.plafond_enseignement()?)), h(p.heures_enseignement_retenues()?)));
    }
    if !p.heures_formation().est_nul() {
        // La formation ouvre les droits, plafonnee avec l'enseignement (annexes VIII et X, art. 3 §1), sans compter
        // dans le montant.
        lignes.push(("Formation".into(), h(p.heures_formation())));
        lignes.push((format!("Formation retenue (plafond {} h, enseignement compris)", dit(c.plafond_formation)), h(p.heures_formation_retenues()?)));
    }
    let indemnisees = p.heures_indemnisees();
    if !indemnisees.est_nul() {
        // Les arrets et conges indemnises, a cinq heures par jour (annexes VIII et X, art. 3 §3), ouvrent les droits.
        lignes.push((format!("Arrêts et congés ({} h par jour)", dit(c.heures_par_jour_indemnise)), h(indemnisees)));
    }
    if !p.heures_enseignement().est_nul() || !p.heures_formation().est_nul() || !indemnisees.est_nul() {
        lignes.push(("Pour l'ouverture des droits".into(), h(p.heures_ouverture()?)));
        lignes.push(("Pour le montant de l'allocation".into(), h(p.heures_montant())));
    }
    lignes.push(("Seuil des annexes 8 et 10".into(), h(a.heures_exigees)));
    let mut notes = Vec::new();
    // Ce qui depasse la limite d'un mois (annexes VIII et X, art. 3 §1), mois par mois.
    for m in &mois {
        let nom = m.mois.libelle(socle::mois::Graphie::Accentuee);
        let proratisee = m.jours_dans_la_periode.map(|j| j.jours_a_ecrire()).map(|n| format!("proratisée à {} jour{} dans la période de référence", n, if n > 1 { "s" } else { "" }));
        if !m.cachets_au_dela().est_nul() {
            let limite = match &proratisee {
                Some(p) => format!(" (limite {})", p),
                None => String::new(),
            };
            notes.push(format!(
                "En {}, {} cachets : {} au-delà des {} du mois{}, joués, payés et déclarés, mais sans effet sur les droits.",
                nom,
                dit(m.cachets),
                dit(m.cachets_au_dela()),
                dit(m.limite_cachets),
                limite
            ));
        }
        if !m.heures_au_dela().est_nul() {
            let precisions: Vec<String> = (m.employeurs == droit::cumul::EmployeursDuMois::Plusieurs)
                .then(|| "majorée pour plusieurs employeurs".to_string())
                .into_iter()
                .chain(proratisee.clone())
                .collect();
            let limite = match precisions.is_empty() {
                true => String::new(),
                false => format!(" (limite {})", precisions.join(", ")),
            };
            let sauf = match m.employeurs {
                droit::cumul::EmployeursDuMois::NonDits => format!(", sauf jusqu'à {} h s'il y a eu plusieurs employeurs ce mois-là", dh(m.limite_heures_plusieurs_employeurs)),
                droit::cumul::EmployeursDuMois::Un | droit::cumul::EmployeursDuMois::Plusieurs => String::new(),
            };
            notes.push(format!(
                "En {}, {} h de travail : {} h au-delà des {} h du mois{}, travaillées, payées et déclarées, mais sans effet sur les droits{}.",
                nom,
                dh(m.heures),
                dh(m.heures_au_dela()),
                dh(m.limite_heures),
                limite,
                sauf
            ));
        }
        // La limite d'un artiste paye en heures et en cachets (circulaire Unedic 2016-25, fiche 1, 2.1.2.2).
        if !m.heures_d_un_artiste_au_dela().est_nul() {
            let limite = match &proratisee {
                Some(p) => format!("{} cachets convertis, limite {}", dit(m.limite_cachets), p),
                None => format!("{} cachets convertis", dit(m.limite_cachets)),
            };
            notes.push(format!(
                "En {}, {} cachets et {} h de travail d'artiste retenus : {} h au-delà des {} h du mois ({}), travaillées, payées et déclarées, mais sans effet sur les droits.",
                nom,
                dit(m.cachets_retenus()),
                dh(m.heures_d_artiste_retenues()),
                dh(m.heures_d_un_artiste_au_dela()),
                dh(m.limite_d_un_artiste()),
                limite
            ));
        }
    }
    if !p.enseignement_perdu()?.est_nul() {
        notes.push(format!("{} h d'enseignement dépassent le plafond : payées et déclarées, mais sans effet sur les droits.", dit(p.enseignement_perdu()?)));
    }
    if !p.formation_perdue()?.est_nul() {
        notes.push(format!("{} h de formation dépassent le plafond de {} h, enseignement compris : sans effet sur les droits.", dit(p.formation_perdue()?), dit(c.plafond_formation)));
    }
    if let Some(precedente) = a.precedente {
        notes.push(format!("Réadmission : seules comptent les paies qui finissent après le {}, la fin de contrat qui a ouvert le droit précédent.", precedente.jj_mm_aaaa()));
    }
    Ok((lignes, notes))
}
