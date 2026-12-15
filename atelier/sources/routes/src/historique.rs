//! Les routes de l'Historique, hors du detail d'un mois (`historique-mois`) : les annees (leurs DSN, leur cloture, leur
//! export comptable), les corrections par mois d'origine, l'archive d'un mois dans le Drive, et la reprise du journal
//! depuis ce que les retours attestent.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Refus, MANQUE, OPERATION};
use crate::catalogue::Route;
use crate::declaration::{charge, dit, legendes, Legende};
use crate::etapes::{action, Action, ChargeAnnee};
use crate::gestes::exercice_ecrit::{ChargeCloture, ChargeExportCompta};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::ecran::{EcranRendu, RangDeLEcran};
use crate::imprevus::GesteDeRoute;
use crate::ouverture::mois_connus;
use crate::SansCharge;
use droit::contexte::Contexte;
use socle::mode::Mode;
use envois::reprise_journal::DepotVu;
use socle::echec::{Classe, R};

pub(crate) const ANNEE: Legende = dit("Année", "l'année, AAAA");

/// Une lecture sans charge, qui nourrit l'ecran de l'Historique.
const fn lecture(route: Route, geste: &'static str, rend: &'static str) -> Fiche {
    Fiche { route, geste, charge: &SansCharge::CHARGE, exemple: "{}", rend, refus: &[OPERATION], acte: Acte::Lit, phrase: 0, ecran: Ecran::Lecture, pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee }
}

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::HistoriqueEcran,
        geste: "L'écran de l'Historique : les mois, les années, les corrections, le journal.",
        charge: &ChargeDeLEcran::CHARGE,
        exemple: "{}",
        rend: "l'écran : la reprise du journal (s'il reste des dépôts à reprendre), qui se déplie ; les mois, les plus récents d'abord, une poignée, un rang chacun (sa pastille, sa DSN, ses documents ; actions : le reprendre ; déplié, historique-mois ; tant qu'une valeur d'une fiche attend, ce qui est écrit s'y lit, sa pastille, son dépôt, ses documents, et ce qui se calcule, le reprendre, cède la place à la phrase qui dit ce que le mois attend et à redire, le geste qui ouvre la demande : dit, route valeurs-illisibles, charge), et s'il y en a d'autres, le rang « Voir les autres » qui se déplie sur eux (mois_anciens : ces mois seuls) ; les années (gestes : l'export compta, clore ou rouvrir ; le dossier des archives) ; les corrections, par mois d'origine (tant qu'une valeur d'une fiche attend, un rang qui dit le refus de regularisations à leur place, et son redire) ; à la fin, le journal des gestes, qui se déplie",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Rendu(Place::Historique),
    },
    Fiche {
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        ..lecture(
            Route::Exercices,
            "Lister les années : leurs DSN, leur clôture, leur export comptable.",
            "exercices (chacune : DSN, clôture, export ; actions : l'export compta, comme une action des étapes ; gestes : clôturer une année ouverte, rouvrir une année close) et exercices_dit (aucune année), dossier des archives et dossier_dit (son bouton)",
        )
    },
    lecture(Route::Regularisations, "Lister les corrections à porter et portées, par mois d'origine.", "titre (s'il y a des corrections), les corrections, mois par mois (chacun son titre)"),
    Fiche {
        route: Route::Cloture,
        geste: "Clore une année passée : archiver ses engagements, documents et déclarations.",
        charge: &ChargeCloture::CHARGE,
        exemple: r#"{"annee":2025}"#,
        rend: "annee, archive, fichiers, empreinte, manques (ce qui n'a pu s'archiver) ; rouverte : etait_clos_depuis",
        refus: &[OPERATION, MANQUE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-ecran` la rend en geste sur chaque année : la clore, ouverte ; la rouvrir, close.
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::ExportCompta,
        geste: "Écrire l'export comptable d'une année, du mois du au mois au.",
        charge: &ChargeExportCompta::CHARGE,
        exemple: r#"{"annee":2026,"apercu":true}"#,
        rend: "l'année, ses mois, les totaux ; le fichier écrit et sa boîte (fichier_ecrit : ce qu'il faut savoir, le télécharger, ouvrir son dossier, et encarts : chaque paie restée hors du journal, avec la case qui la règle, remplir) ; en aperçu, avertissements et encarts",
        refus: &[MANQUE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-ecran` la rend en geste sur chaque année.
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::Archiver,
        geste: "Déposer les documents d'un mois dans le Drive de la compagnie.",
        charge: &ChargeArchiver::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "mois, dossier (dans le Drive), compte, fichiers (nom, octets, remplace), phrase ; une fictive joue le dépôt, rien ne part",
        refus: &[
            Refus { classe: Classe::SortieAbsente, corriger: "un mois dont les documents sont écrits (une paie validée)" },
            Refus { classe: Classe::Google, corriger: "lier le Drive (route google-autoriser), ou ce que la phrase de Google dit" },
            Refus { classe: Classe::CopieDeDeveloppement, corriger: "rien : une copie de développement n'écrit jamais dans le Drive" },
            OPERATION,
        ],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-mois` la rend en geste, sur un mois qui a des documents.
        ecran: Ecran::GesteAvance(Place::Historique),
    },
    Fiche {
        route: Route::JournalReprise,
        geste: "Dire ce qui se reprendrait au journal des envois d'après les retours relevés.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ce qui se reprend, ligne par ligne ; l'écran : ce qu'est la reprise, un rang par dépôt à reprendre (quand, son mois, qui l'a déposé, sa pastille), le geste qui les reprend (journal-reprendre)",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        // `historique-ecran` la deplie sous le rang de la reprise.
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::JournalReprendre,
        geste: "Reprendre le journal des envois d'après les retours relevés.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ce qui a été repris, ligne par ligne (la forme de journal-reprise)",
        refus: &[OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        // `journal-reprise` la rend en geste, tant qu'il reste à reprendre.
        ecran: Ecran::GesteAvance(Place::Historique),
    },
];

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::Exercices => {
            let SansCharge {} = charge.lire()?;
            en_json(exercices_route(ctx)?)
        }
        Route::Regularisations => {
            let SansCharge {} = charge.lire()?;
            en_json(regularisations(ctx, crate::redire::preuve(ctx)?)?)
        }
        Route::Cloture => en_json(cloture(ctx, charge.lire()?)?),
        Route::ExportCompta => en_json(crate::gestes::exercice_ecrit::export_compta_route(ctx, charge.lire()?)?),
        Route::Archiver => en_json(archiver(ctx, charge.lire()?)?),
        Route::JournalReprise => {
            let SansCharge {} = charge.lire()?;
            en_json(reprise(ctx, false)?)
        }
        Route::JournalReprendre => {
            let SansCharge {} = charge.lire()?;
            en_json(reprise(ctx, true)?)
        }
        Route::HistoriqueEcran => en_json(ecran_de_l_historique(ctx, &charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for ExercicesDits {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Regularisations {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for ClotureDite {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for Archive {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for RepriseDite {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for EcranDeLHistorique {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LA CHARGE QUE L'ECRAN DE L'HISTORIQUE DONNE A SES ROUTES : celle d'un geste des etapes (un mois, une annee), celle de
/// la cloture, celle du journal des gestes (depuis un jour), ou rien.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ChargeDeLHistorique {
    Geste(crate::etapes::ChargeDuGeste),
    Cloture(ChargeCloture),
    Journal(crate::journal_des_gestes::ChargeJournal),
    Ecran(ChargeDeLEcran),
    Rien(SansCharge),
}

charge! {
    /// La charge de `historique-ecran` : rien, l'ecran entier ; `mois_anciens`, les mois plus anciens que ceux qu'il
    /// montre d'abord, seuls.
    #[derive(Debug, Default, Serialize)]
    struct ChargeDeLEcran {
        #[serde(skip_serializing_if = "Option::is_none")]
        mois_anciens: Option<bool> = dit("Mois anciens", "vrai : les mois plus anciens que ceux que l'écran montre d'abord, seuls").avancee(),
    }
}

/// Un rang de l'ecran de l'Historique.
type RangDeLHistorique = RangDeLEcran<ChargeDeLHistorique, SansCharge, SansCharge>;

/// Ce que rend `historique-ecran` : sa phrase et l'ecran.
#[derive(Debug, Serialize)]
struct EcranDeLHistorique {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLHistorique>,
}

/// Les blocs de l'Historique, et ce qu'ils disent quand ils n'ont rien.
const LES_MOIS: &str = "Les mois";
const L_ANNEE: &str = "L'année";
const JOURNAL: &str = "Journal";
const EXPORT_COMPTA: Affiche = Affiche::new("Export compta");
const ARCHIVES_DES_EXERCICES: &str = "Archives des exercices";

/// `historique-ecran` : l'ecran de l'Historique. En tete, la reprise du journal quand des depots attendent d'y etre remis
/// (un depot reel accepte la marque a faire) ; puis les mois, du plus recent au plus ancien, une poignee
/// (`MONTRES_D_ABORD`), et le rang qui se deplie sur les autres ; les annees ; les corrections, par mois d'origine ; a la
/// fin, le journal des gestes (Leandre, 14/12/2026 : « tout le journal devrait être à la fin de l'aperçu pas au début et
/// pas faire de décalage à l'ouverture »). Ce qui se lit long (la reprise, le journal, un mois) se deplie, lu quand on
/// l'ouvre. `mois_anciens` : les mois d'apres la poignee, seuls.
fn ecran_de_l_historique(ctx: &Contexte, c: &ChargeDeLEcran) -> R<EcranDeLHistorique> {
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let mut m = crate::etapes::Moteur::nouveau(ctx, compagnie);
    let tous = crate::ouverture::mois_de_l_historique(ctx)?;
    let d_abord = crate::ecran::MONTRES_D_ABORD.min(tous.len());
    let en_rangs = |m: &mut crate::etapes::Moteur, mois| -> R<Vec<RangDeLHistorique>> {
        Ok(crate::ouverture::bilan_des_mois(m, ctx, mois)?.into_iter().map(|x| x.en_rang(LES_MOIS, |c| ChargeDeLHistorique::Geste(c.into()))).collect())
    };
    if c.mois_anciens == Some(true) {
        let anciens = &tous[d_abord..];
        // Sous le rang qui les deplie, dans le bloc des mois : sans titre de bloc.
        let rangs = en_rangs(&mut m, anciens)?.into_iter().map(|r| RangDeLEcran { bloc: None, ..r }).collect();
        return Ok(EcranDeLHistorique { phrase: socle::phrase!("Historique : {} mois plus anciens.", anciens.len()), ecran: EcranRendu { rangs, ..EcranRendu::vide() } });
    }
    let mut rangs: Vec<RangDeLHistorique> = Vec::new();
    let r = reprise(ctx, false)?;
    if !r.ajoutes.is_empty() {
        let pastille = match r.reels {
            0 => None,
            _ => Some(socle::ecran::Pastille::de(socle::ecran::EtatDEcran::AFaire, "à reprendre")),
        };
        rangs.push(RangDeLEcran { pastille, ..RangDeLEcran::qui_deplie(r.resume, Vec::new(), Route::JournalReprise, ChargeDeLHistorique::Rien(SansCharge {})) });
    }
    // Les mois : les plus recents, puis le rang qui se deplie sur les autres.
    let n = tous.len();
    match tous.is_empty() {
        true => rangs.push(RangDeLEcran::dit(crate::ouverture::AUCUN_MOIS.to_string(), Vec::new()).dans(LES_MOIS)),
        false => rangs.extend(en_rangs(&mut m, &tous[..d_abord])?),
    }
    if n > d_abord {
        let charge = ChargeDeLHistorique::Ecran(ChargeDeLEcran { mois_anciens: Some(true) });
        rangs.push(RangDeLEcran::les_autres(n - d_abord, Route::HistoriqueEcran, charge).dans(LES_MOIS));
    }
    // Les annees : chacune s'exporte, se clot ou se rouvre ; le dossier de leurs archives.
    let exercices = etat_exercices(ctx)?;
    if exercices.is_empty() {
        rangs.push(RangDeLEcran::dit(AUCUNE_ANNEE.to_string(), Vec::new()).dans(L_ANNEE));
    }
    for x in exercices {
        let export = GesteDeRoute::avec_cases(Route::ExportCompta, ChargeDeLHistorique::Geste(ChargeAnnee { annee: x.annee }.into()), EXPORT_COMPTA, Vec::new(), SansCharge {}, SansCharge {});
        let mut gestes = vec![export];
        gestes.extend(x.gestes.into_iter().map(|g| g.parmi(ChargeDeLHistorique::Cloture, |v| v, |c| c)));
        rangs.push(RangDeLEcran { pastille: Some(x.pastille), gestes, ..RangDeLEcran::dit(x.annee.to_string(), vec![x.infos_dit]).dans(L_ANNEE) });
    }
    let dossier = crate::ecran::DossierDuRang { dit: String::new(), ou: crate::ecran::OuEstLeDossier::Poste { chemin: documents::DossierHorsDuMois::Exercices.sous(&ctx.racine) }, ouvrir: DOSSIER_DES_ARCHIVES };
    rangs.push(RangDeLEcran { dossiers: vec![dossier], ..RangDeLEcran::dit(ARCHIVES_DES_EXERCICES.to_string(), Vec::new()).dans(L_ANNEE) });
    // Les corrections, par mois d'origine : elles recalculent des paies, donc prennent la preuve que rien n'attend
    // (`redire::preuve`) ; sans elle, le refus reste sur leur rang, avec le geste qui ouvre la demande.
    let corrections = match crate::redire::preuve(ctx) {
        Ok(rien_n_attend) => regularisations(ctx, rien_n_attend)?.corrections,
        Err(e) => {
            let redire = crate::redire::demande_du_refus(&e);
            rangs.push(RangDeLEcran { redire, ..RangDeLEcran::dit(e.phrase, Vec::new()).dans(LES_CORRECTIONS) });
            Vec::new()
        }
    };
    for c in corrections {
        let bloc = format!("{} · {}", LES_CORRECTIONS, c.titre);
        for x in c.corrections {
            let (titre, dit) = x.correction.dite();
            rangs.push(RangDeLEcran { pastille: Some(x.pastille), ..RangDeLEcran::dit(titre, vec![dit]).dans(&bloc) });
        }
    }
    // Le journal des gestes, a la fin, sous son titre : ouvert, il ne pousse rien.
    rangs.push(
        RangDeLEcran::qui_deplie(
            "Ce qui a été fait".to_string(),
            vec!["Geste par geste, les plus récents d'abord.".to_string()],
            Route::JournalDesGestes,
            ChargeDeLHistorique::Journal(crate::journal_des_gestes::ChargeJournal::default()),
        )
        .dans(JOURNAL),
    );
    Ok(EcranDeLHistorique { phrase: socle::phrase!("Historique : {} mois.", n), ecran: EcranRendu { rangs, ..EcranRendu::vide() } })
}



/// Ce que rendent `journal-reprise` et `journal-reprendre` : sa phrase, ce que la reprise a trouve, ajoute (ou ajouterait),
/// deja connu, sans mois, sans mode (mis de cote, nommes), si elle a ecrit, combien de depots reels acceptes elle remet
/// (`reels`), ce que son rang dit replie (`resume`), et son ecran : ce qu'elle est, un rang par depot, et le geste qui
/// ecrit ce qui se reprend (tant qu'il reste a reprendre et que rien n'est ecrit).
#[derive(Debug, Serialize)]
struct RepriseDite {
    phrase: Phrase,
    trouves: Vec<DepotVu>,
    ajoutes: Vec<DepotVu>,
    deja: Vec<DepotVu>,
    sans_mois: Vec<DepotVu>,
    sans_mode: Vec<envois::reprise_journal::DepotSansMode>,
    ecrit: bool,
    rattaches: usize,
    reels: usize,
    resume: String,
    #[serde(flatten)]
    ecran: EcranRendu<SansCharge>,
}

const REPRENDRE_CES_DEPOTS: Affiche = Affiche::new("Reprendre ces dépôts");


/// `journal-reprise` : la reprise du journal d'apres les retours (`envois::reprise_journal::reprise`), ses incidents
/// notes, et ce que l'ecran en dit.
fn reprise(ctx: &Contexte, ecrire: bool) -> R<RepriseDite> {
    let r = compagnie::incidents::noter_ceux_des_retours(
        &ctx.racine,
        envois::reprise_journal::reprise(ctx, ecrire, compagnie::INTERFACE),
    )?;
    let n = r.ajoutes.len();
    let reels = r.ajoutes.iter().filter(|d| d.mode == Mode::Reel && d.accepte).count();
    let s = if n > 1 { "s" } else { "" };
    let dont = if reels > 0 { format!(" — dont {} réel{}", reels, if reels > 1 { "s" } else { "" }) } else { String::new() };
    let resume = format!("{} dépôt{} retrouvé{} dans les retours, absent{} du journal{}", n, s, s, s, dont);
    let mut explication = "Le journal des dépôts est né le 11/09/2026 ; ce qui est parti avant ne s'y est pas écrit. Les accusés d'enregistrement reçus des organismes, eux, s'en souviennent. Les reprendre ne dépose rien et n'envoie rien : ça remet au journal ce qui a déjà eu lieu.".to_string();
    if reels > 0 {
        explication.push_str(&format!(" {} sont des dépôts réels acceptés.", reels));
    }
    let encarts = vec![
        crate::Encart::de(socle::ecran::EtatDEcran::Information, format!("{} dépôt(s) attestés par les retours, absents du journal", n), explication),
        crate::Encart::de(socle::ecran::EtatDEcran::Information, "Le logiciel de chaque dépôt", "Le nom du logiciel n'est pas une annotation : il est lu dans le certificat de conformité. C'est lui qui distingue le dépôt d'un autre logiciel d'un dépôt PuppetPaie."),
    ];
    // Ce qui reste a reprendre s'ecrit par `journal-reprendre`.
    let gestes = if n > 0 && !r.ecrit {
        vec![GesteDeRoute::avec_cases(Route::JournalReprendre, SansCharge {}, REPRENDRE_CES_DEPOTS, Vec::new(), SansCharge {}, SansCharge {})]
    } else {
        Vec::new()
    };
    // Un depot mis de cote se dit : son bilan ne dit pas s'il etait un essai ou un depot reel.
    let de_cote = match r.sans_mode.len() {
        0 => String::new(),
        k => format!(" ; laissés de côté, leur bilan ne disant pas s'ils étaient de test ou réels : {}", k),
    };
    let phrase = socle::phrase!(
        "Dépôts trouvés dans les retours : {} ; ajoutés au journal : {}{}{}.",
        r.trouves.len(),
        n,
        if r.ecrit { "" } else { " (rien n'est écrit)" },
        de_cote
    );
    let rangs = r.ajoutes.iter().map(rang_du_depot).collect();
    let ecran = EcranRendu { encarts, gestes, rangs, ..EcranRendu::vide() };
    Ok(RepriseDite { phrase, trouves: r.trouves, ajoutes: r.ajoutes, deja: r.deja, sans_mois: r.sans_mois, sans_mode: r.sans_mode, ecrit: r.ecrit, rattaches: r.rattaches, reels, resume, ecran })
}

/// Le rang d'un depot que la reprise remet : quand il a ete recu et son mois, qui l'a depose ; sa pastille : un depot reel
/// accepte, fait ; refuse, refuse ; un depot de test, une information.
fn rang_du_depot(d: &DepotVu) -> RangDeLEcran<SansCharge, SansCharge, SansCharge> {
    let mois = match &d.mois {
        Some(m) => m.libelle(socle::mois::Graphie::Accentuee),
        None => "mois inconnu".to_string(),
    };
    let dit = match &d.quand {
        Some(q) => format!("{} — {}", q.dit(), mois),
        None => mois,
    };
    let origine_dit = match &d.logiciel {
        Some(l) => format!("déposé par {} · flux {}", l, d.flux),
        None => format!("logiciel inconnu · flux {}", d.flux),
    };
    let (acte, etat) = match (d.mode, d.accepte) {
        (Mode::Test, _) => ("test", socle::ecran::EtatDEcran::Information),
        (Mode::Reel, true) => ("dépôt réel", socle::ecran::EtatDEcran::Fait),
        (Mode::Reel, false) => ("dépôt réel", socle::ecran::EtatDEcran::Refuse),
    };
    let mots = format!("{}{}", acte, if d.accepte { "" } else { " — refusé" });
    RangDeLEcran { pastille: Some(socle::ecran::Pastille::de(etat, &mots)), ..RangDeLEcran::dit(dit, vec![origine_dit]) }
}

/// Ce que rend `regularisations` : sa phrase, le titre de l'Historique sur elles (`titre`, s'il y en a : les mois qui se
/// corrigent et ceux en retard se disent sur leur ligne, et rien ne se dit ici quand il n'y a aucune correction), et par
/// mois d'origine les corrections que la page montre.
#[derive(Debug, Serialize)]
struct Regularisations {
    phrase: Phrase,
    #[serde(skip_serializing_if = "Option::is_none")]
    titre: Option<&'static str>,
    corrections: Vec<CorrectionsDuMois>,
}

/// Le titre des corrections dans l'Historique.
const LES_CORRECTIONS: &str = "Les corrections";

/// Les corrections d'un mois d'origine, sous son nom en clair (`titre`).
#[derive(Debug, Serialize)]
struct CorrectionsDuMois {
    mois: socle::mois::Mois,
    titre: String,
    corrections: Vec<CorrectionDite>,
}

/// Une correction, et ou elle en est : portee par une DSN partie, faite ; a porter par la prochaine, a faire.
#[derive(Debug, Serialize)]
struct CorrectionDite {
    #[serde(flatten)]
    correction: crate::regularisation::Correction,
    etat: &'static str,
    pastille: socle::ecran::Pastille,
}

/// La route `regularisations` : par mois d'origine, les corrections que la page montre
/// (`crate::regularisation::corrections_du_mois`) : celles deja portees par la DSN d'un mois suivant, puis celles a porter.
/// `rien_n_attend` : la preuve qu'aucune valeur d'une fiche n'attend d'etre saisie de nouveau, que les corrections exigent
/// (`corrections_du_mois`).
fn regularisations(ctx: &Contexte, rien_n_attend: droit::contexte::RienNAttend) -> R<Regularisations> {
    let mut out = Vec::new();
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    for mois in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))? {
        let (a_porter, portees) = crate::regularisation::corrections_du_mois(ctx, compagnie, mois, rien_n_attend)?;
        let dite = |correction, etat: &'static str, fait: bool| CorrectionDite { correction, etat, pastille: socle::ecran::Pastille::de(if fait { socle::ecran::EtatDEcran::Fait } else { socle::ecran::EtatDEcran::AFaire }, etat) };
        let mut corrections: Vec<CorrectionDite> = portees.into_iter().map(|c| dite(c, "portée", true)).collect();
        corrections.extend(a_porter.into_iter().map(|c| dite(c, "à porter", false)));
        if !corrections.is_empty() {
            out.push(CorrectionsDuMois { mois, titre: mois.libelle(socle::mois::Graphie::Accentuee), corrections });
        }
    }
    Ok(Regularisations { phrase: socle::phrase!("Mois qui portent des corrections : {}.", out.len()), titre: (!out.is_empty()).then_some(LES_CORRECTIONS), corrections: out })
}

/// Ce que rend `cloture` : sa phrase, et l'exercice clos ou rouvert.
#[derive(Debug, serde::Serialize)]
struct ClotureDite {
    phrase: Phrase,
    #[serde(flatten)]
    cloture: crate::gestes::exercice_ecrit::Cloture,
}

/// `cloture` : clore une annee passee, ou la rouvrir (`exercice_ecrit::cloture_route`), et le dire.
fn cloture(ctx: &Contexte, c: crate::gestes::exercice_ecrit::ChargeCloture) -> R<ClotureDite> {
    use crate::gestes::exercice_ecrit::Cloture;
    let cloture = crate::gestes::exercice_ecrit::cloture_route(ctx, c)?;
    let phrase = match &cloture {
        Cloture::Rouverte(r) => socle::phrase!("Exercice {} rouvert ; son archive reste.", r.annee),
        Cloture::Close(e) => {
            let reste = if e.manques.is_empty() { String::new() } else { format!(" Pas archivé : {}.", e.manques.iter().map(|m| m.trim_end_matches('.')).collect::<Vec<_>>().join(" ; ")) };
            socle::phrase!("Exercice {} clos : {} fichiers archivés.{}", e.annee, e.fichiers, reste)
        }
    };
    Ok(ClotureDite { phrase, cloture })
}

/// Ce que rend `exercices` : sa phrase, une ligne par annee (`phrases`), chaque annee (`exercices_dit` quand il n'y en a
/// aucune), et le dossier des archives, avec ce que dit le bouton qui l'ouvre (`dossier_dit`).
#[derive(Debug, serde::Serialize)]
struct ExercicesDits {
    phrase: Phrase,
    phrases: Vec<Phrase>,
    exercices: Vec<ExerciceDit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exercices_dit: Option<&'static str>,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: std::path::PathBuf,
    dossier_dit: &'static str,
}

/// Une annee connue du dossier : ses mois, ses DSN acceptees, sa cloture, son export compta, sa pastille, sa ligne, et
/// ce qu'on peut faire d'elle : la boite de l'export compta (`actions`, comme les actions des etapes et des rappels) ;
/// ouverte, la clore (`gestes` : sa boite, `exercice_ecrit::geste_de_cloture`) ; close, la rouvrir (la route appelee
/// telle quelle).
#[derive(Debug, serde::Serialize)]
struct ExerciceDit {
    infos_dit: String,
    annee: socle::mois::Annee,
    mois: Vec<socle::mois::Mois>,
    dsn_acceptees: Vec<socle::mois::Mois>,
    clos: Option<documents::sorties_du_mois::ExerciceNote>,
    pastille: socle::ecran::Pastille,
    export: Option<ExportDeLAnnee>,
    actions: Vec<Action>,
    gestes: Vec<GesteDeRoute<ChargeCloture, SansCharge, SansCharge>>,
}

/// Ce que l'Historique dit quand aucune annee n'est connue.
const AUCUNE_ANNEE: &str = "Aucune année";

/// Le bouton qui ouvre le dossier des archives des exercices.
const DOSSIER_DES_ARCHIVES: &str = "Dossier des archives";

const ROUVRIR: Affiche = Affiche::new("Rouvrir");

/// L'export compta d'une annee : son fichier, et quand il a ete ecrit.
#[derive(Debug, serde::Serialize)]
struct ExportDeLAnnee {
    fichier: socle::fichiers::NomDeFichier,
    #[serde(with = "socle::paris::ecrit::minute::option")]
    ecrit: Option<socle::paris::Moment>,
}

/// La route `exercices` : chaque annee connue du dossier -- ses mois, sa cloture, son export -- et le dossier des archives.
fn exercices_route(ctx: &Contexte) -> R<ExercicesDits> {
    let exercices = etat_exercices(ctx)?;
    Ok(ExercicesDits {
        phrase: socle::phrase!("Exercices : {}.", exercices.len()),
        phrases: exercices.iter().map(|e| socle::phrase!("{} : {}", e.annee, e.pastille.mots)).collect(),
        exercices_dit: exercices.is_empty().then_some(AUCUNE_ANNEE),
        exercices,
        dossier: documents::DossierHorsDuMois::Exercices.sous(&ctx.racine),
        dossier_dit: DOSSIER_DES_ARCHIVES,
    })
}

/// `etat_exercices` : chaque annee connue du dossier, de la plus recente a la plus ancienne.
fn etat_exercices(ctx: &Contexte) -> R<Vec<ExerciceDit>> {
    let lus = documents::sorties_du_mois::lire_exercices(&ctx.racine)?;
    let clos = lus.clos();
    let mois_tous: Vec<socle::mois::Mois> = mois_connus(&ctx.lu, socle::mois::Mois::du_jour(&ctx.aujourdhui))?.into_iter().map(|(m, _)| m).collect();
    let mut annees: BTreeSet<socle::mois::Annee> = mois_tous.iter().map(|m| m.annee()).collect();
    annees.extend(clos.keys().copied());
    let mut out = Vec::new();
    for &a in annees.iter().rev() {
        let mut mois: Vec<socle::mois::Mois> = mois_tous.iter().filter(|x| x.annee() == a).copied().collect();
        mois.sort();
        let fichier = const { documents::etats_paie::NomDExport::autour(documents::SorteDePieceProduite::Compta.prefixe(), ".csv") }.de(&a.into());
        let chemin = documents::DossierHorsDuMois::Exercices.sous(&ctx.racine).join(&fichier);
        let mut acceptees = Vec::new();
        for &x in &mois {
            if compagnie::etat_dsn::du_mois(ctx, x, None)?.partie() {
                acceptees.push(x);
            }
        }
        let export = match chemin.exists() {
            true => Some(ExportDeLAnnee { fichier, ecrit: compagnie::pieces_ecrites::ecrit_le(&ctx.racine, &chemin)? }),
            false => None,
        };
        // Ce que la ligne de l'annee dit : ses mois, ses DSN acceptees, sa cloture et son export compta.
        let note = clos.get(&a);
        let clos_dit: String = note.iter().map(|c| format!(" · clos le {}", c.le.dit())).collect();
        let export_dit = match &export {
            Some(ExportDeLAnnee { ecrit: Some(e), .. }) => format!(" · export compta du {}", e.dit()),
            Some(_) => " · export compta".to_string(),
            None => " · pas d'export compta".to_string(),
        };
        let infos_dit = format!("{} mois · {}{}{}", mois.len(), socle::ecran::compte(acceptees.len(), "DSN acceptée", "DSN acceptées"), clos_dit, export_dit);
        // Toute annee s'exporte ; une annee ouverte se clot (sa boite fait choisir de clore malgre tout), une close se rouvre.
        let actions = vec![action(Route::ExportCompta, ChargeAnnee { annee: a }, None, "Export compta".into())];
        let gestes = vec![match note {
            Some(_) => GesteDeRoute::avec_cases(Route::Cloture, ChargeCloture::rouvrir(a), ROUVRIR, Vec::new(), SansCharge {}, SansCharge {}),
            None => crate::gestes::exercice_ecrit::geste_de_cloture(a)?,
        }];
        out.push(ExerciceDit {
            infos_dit,
            annee: a,
            mois,
            dsn_acceptees: acceptees,
            clos: note.cloned(),
            // Sa pastille : close, faite ; ouverte, une information (une annee se clot quand la compagnie le veut).
            pastille: if note.is_some() { socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Fait, "clos") } else { socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Information, "ouvert") },
            export,
            actions,
            gestes,
        });
    }
    Ok(out)
}

/// DEPOSER LES DOCUMENTS D'UN MOIS DANS LE DRIVE (`archivage::archiver`) : `PuppetPaie/<la compagnie>/archives/<mois>`
/// du compte lie. Une
/// compagnie fictive joue le depot (`archivage::DriveJoue`) : la meme liste, rien ne part.
fn archiver(ctx: &Contexte, charge: ChargeArchiver) -> R<Archive> {
    use crate::gestes::archivage;
    let joue = compagnie::bridage::branchement(&ctx.racine)?.joue();
    let mut drive_joue = archivage::DriveJoue;
    let client: Option<&mut dyn envois::drive::Drive> = if joue { Some(&mut drive_joue) } else { None };
    let r = archivage::archiver(&ctx.racine, charge.mois, compagnie::sauvegarde::RACINE_DRIVE, client).map_err(|e| e.echec)?;
    let dossier = format!("{}/{}/{}/{}", r.racine_drive, r.compagnie, compagnie::sauvegarde::ARCHIVES, r.mois);
    // Le dossier du Drive tel que l'écran le dit : ses dossiers séparés comme les places de l'écran.
    let ou = format!("{} › {} › {} › {}", r.racine_drive, r.compagnie, compagnie::sauvegarde::ARCHIVES, r.mois);
    let phrase = if joue {
        socle::phrase!("Compagnie fictive : rien ne part au Drive. {} fichier(s) iraient dans le dossier {}.", r.fichiers.len(), ou)
    } else {
        socle::phrase!("{} fichier(s) déposé(s) dans le Drive, dossier {}.", r.fichiers.len(), ou)
    };
    let fichiers = r.fichiers.into_iter().map(|f| FichierDepose { nom: f.nom.into(), octets: f.octets, remplace: f.remplace }).collect();
    Ok(Archive { phrase, mois: r.mois, dossier, compte: r.compte, fichiers })
}

charge! {
    /// La charge d'`archiver` : le mois.
    #[derive(Debug)]
    struct ChargeArchiver {
        mois: socle::mois::Mois = legendes::MOIS,
    }
}

/// Ce que rend `archiver` : sa phrase, le mois, le dossier du Drive, le compte lie, et chaque fichier depose.
#[derive(Debug, Serialize)]
struct Archive {
    phrase: Phrase,
    mois: socle::mois::Mois,
    dossier: String,
    compte: Option<String>,
    fichiers: Vec<FichierDepose>,
}

/// Un fichier depose dans le Drive : son nom, ses octets, s'il en remplace un.
#[derive(Debug, Serialize)]
struct FichierDepose {
    nom: String,
    octets: socle::grandeurs::Octets,
    remplace: bool,
}

