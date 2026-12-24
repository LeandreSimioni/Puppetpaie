//! Les routes de l'Historique, hors du detail d'un mois (`historique-mois`) : les annees (leurs DSN, leur cloture, leur
//! export comptable), les corrections par mois d'origine, et la reprise du journal
//! depuis ce que les retours attestent.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, MANQUE, OPERATION};
use crate::catalogue::Route;
use crate::declaration::{charge, dit, Legende};
use crate::etapes::{action, Action, ChargeAnnee};
use crate::gestes::exercice_ecrit::{ChargeCloture, ChargeExportCompta};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::ecran::{EcranRendu, RangDeLEcran};
use crate::imprevus::GesteDeRoute;
use crate::ouverture::mois_connus;
use crate::SansCharge;
use droit::contexte::Contexte;
use socle::mode::Mode;
use envois::reprise_journal::{DepotVu, DepotsRegardes};
use socle::echec::{Echec, R};

pub(crate) const ANNEE: Legende = dit("Année", "l'année, AAAA");

/// Une lecture sans charge, qui nourrit l'ecran de l'Historique.
const fn lecture(route: Route, geste: &'static str, rend: &'static str) -> Fiche {
    Fiche { route, geste, charge: &SansCharge::CHARGE, exemple: "{}", rend, refus: &[OPERATION], acte: Acte::Lit, phrase: 0, ecran: Ecran::Piece(Place::Historique) }
}

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::HistoriqueEcran,
        geste: "L'écran de l'Historique : mois, années, corrections, trop-perçus, journal.",
        charge: &ChargeDeLEcran::CHARGE,
        exemple: "{}",
        rend: "l'écran, en lignes : les mois les plus récents et ceux où il reste à faire, une ligne chacun (sa pastille, sa DSN ; actions : le reprendre ; déplié, historique-mois ; tant qu'une valeur d'une fiche attend, la phrase qui dit ce que le mois attend et redire, le geste qui ouvre la demande), puis les autres, une ligne par année, qui se déplie sur eux (annee) ; puis la dernière année (gestes : l'export compta, clore ou rouvrir), et, repliés, chacun avec son compte et sa pastille s'il reste à faire : les autres années, les corrections, les trop-perçus (partie : l'un d'eux, seul) ; à la fin, le journal des gestes",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Rendu(Place::Historique),
    },
    Fiche {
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
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-ecran` la rend en geste sur chaque année : la clore, ouverte ; la rouvrir, close (`saisie` aussi, sur ses mois).
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::ExportCompta,
        geste: "Écrire l'export comptable d'une année, du mois du au mois au.",
        charge: &ChargeExportCompta::CHARGE,
        exemple: r#"{"annee":2026,"apercu":true}"#,
        rend: "l'année, ses mois, les totaux ; le fichier écrit et sa boîte (fichier_ecrit : ce qu'il faut savoir, le télécharger, ouvrir son dossier, et encarts : chaque paie restée hors du journal, avec la case qui la règle, remplir) ; en aperçu, avertissements et encarts",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-ecran` la rend en geste sur chaque année.
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::JournalReprise,
        geste: "Dire ce qui se reprendrait au journal des envois d'après les retours relevés.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ce qui se reprend, ligne par ligne ; l'écran : ce qu'est la reprise, un rang par dépôt à reprendre (quand, son mois, qui l'a déposé, sa pastille), le geste qui les reprend (journal-reprendre)",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        // Le releve des retours et l'import reprennent d'eux-memes les depots attestes (`reprendre_les_depots`).
        ecran: Ecran::SansEcran,
    },
    Fiche {
        route: Route::JournalReprendre,
        geste: "Ajoute au journal les dépôts que les retours attestent et qu'il n'a pas.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ce qui a été repris, ligne par ligne (la forme de journal-reprise)",
        refus: &[OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // `journal-reprise` la rend en geste, tant qu'il reste à reprendre.
        ecran: Ecran::SansEcran,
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
            en_json(regularisations(ctx)?.0)
        }
        Route::Cloture => en_json(cloture(ctx, charge.lire()?)?),
        Route::ExportCompta => en_json(crate::gestes::exercice_ecrit::export_compta_route(ctx, charge.lire()?)?),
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
    Rembourse(crate::trop_percu::ChargeDuSalarie),
    Oublier(crate::trop_percu::ChargeTropPercuOublier),
    DejaVerse(crate::trop_percu::ChargeTropPercuDejaVerseOublier),
}

/// Ce que les cases d'un geste de l'Historique montrent d'abord : ce qu'un salarie reste a rendre, ou rien.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ValeursDeLHistorique {
    Rembourse(crate::trop_percu::ValeursDuRemboursement),
    Rien(SansCharge),
}

impl Default for ValeursDeLHistorique {
    fn default() -> ValeursDeLHistorique {
        ValeursDeLHistorique::Rien(SansCharge {})
    }
}

socle::noms_fermes! {
    /// CE QUE L'HISTORIQUE GARDE REPLIE SOUS LES MOIS, chacun sa ligne : les annees d'avant la derniere, les corrections,
    /// ce que des salaries ont recu en trop.
    PartieDeLHistorique, "la partie de l'Historique" {
        Annees = "annees" : "Les autres années",
        Corrections = "corrections" : "Corrections",
        TropPercus = "trop-percus" : "Trop-perçus",
    }
}

charge! {
    /// La charge de `historique-ecran` : rien, l'ecran entier ; `annee`, les mois de cette annee que l'ecran ne montre pas
    /// d'emblee ; `partie`, ce qu'il garde replie sous les mois.
    #[derive(Debug, Default, Serialize)]
    struct ChargeDeLEcran {
        #[serde(skip_serializing_if = "Option::is_none")]
        annee: Option<socle::mois::Annee> = dit("Année", "les mois de cette année que l'écran ne montre pas d'emblée, seuls"),
        #[serde(skip_serializing_if = "Option::is_none")]
        partie: Option<PartieDeLHistorique> = dit("Partie", "ce que l'écran garde replié sous les mois, seul"),
    }
}

/// Un rang de l'ecran de l'Historique.
type RangDeLHistorique = RangDeLEcran<ChargeDeLHistorique, ValeursDeLHistorique, SansCharge>;

/// Ce que rend `historique-ecran` : sa phrase et l'ecran.
#[derive(Debug, Serialize)]
struct EcranDeLHistorique {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLHistorique, droit::fiche::CaseDeFiche, ValeursDeLHistorique>,
}

/// Les blocs de l'Historique.
const LES_MOIS: &str = "Les mois";
const LE_RESTE: &str = "Le reste";
/// Combien de mois l'Historique montre d'emblee ; un mois plus ancien ou il reste a faire, parmi les
/// `crate::ecran::MONTRES_D_ABORD` derniers, s'y ajoute.
const MOIS_D_EMBLEE: usize = 4;
const EXPORT_COMPTA: Affiche = Affiche::new("Export compta");

/// LES MOIS QUE L'HISTORIQUE MONTRE D'EMBLEE (Leandre, 23/12/2026 : « l'historique il pourrait etre un peu plus replié ») :
/// les `MOIS_D_EMBLEE` plus recents, et, parmi les `MONTRES_D_ABORD` derniers, ceux qui demandent quelque chose ; dans
/// l'ordre de `tous`.
fn mois_d_emblee(m: &mut crate::etapes::Moteur, ctx: &Contexte, tous: &[MoisEtFichiers]) -> R<Vec<(socle::mois::Mois, crate::ouverture::MoisDuBilan)>> {
    let recents = &tous[..crate::ecran::MONTRES_D_ABORD.min(tous.len())];
    let bilans = crate::ouverture::bilan_des_mois(m, ctx, recents)?;
    Ok(recents.iter().map(|(mois, _)| *mois).zip(bilans).enumerate().filter(|(i, (_, b))| *i < MOIS_D_EMBLEE || b.demande_quelque_chose()).map(|(_, x)| x).collect())
}

/// Un mois de l'Historique et les fichiers de ses sorties (`ouverture::mois_de_l_historique`).
type MoisEtFichiers = (socle::mois::Mois, Vec<socle::fichiers::NomDeFichier>);

/// La ligne d'un mois : elle se deplie sur `historique-mois`.
fn ligne_du_mois(b: crate::ouverture::MoisDuBilan) -> RangDeLHistorique {
    b.en_rang(|c| ChargeDeLHistorique::Geste(c.into()))
}

/// La ligne qui se deplie sur une lecture de l'ecran lui-meme (`c`) : une annee de mois, une partie.
fn ligne_repliee(titre: String, dit: String, c: ChargeDeLEcran) -> RangDeLHistorique {
    RangDeLEcran::qui_deplie(titre, vec![dit], Route::HistoriqueEcran, ChargeDeLHistorique::Ecran(c))
}

/// « Janvier à août 2026 » : des mois d'une meme annee, du plus recent au plus ancien ; l'annee entiere, sans autre mois
/// montre (`entiere`), par son nombre.
fn titre_des_mois(annee: socle::mois::Annee, mois: &[socle::mois::Mois], entiere: bool) -> String {
    use socle::mois::Graphie::Accentuee;
    match (mois.last(), mois.first()) {
        (Some(premier), Some(dernier)) if !entiere && premier != dernier => socle::texte::majuscule(&format!("{} à {}", premier.nom(Accentuee), dernier.libelle(Accentuee))),
        (Some(seul), Some(_)) if !entiere => socle::texte::majuscule(&seul.libelle(Accentuee)),
        _ => annee.to_string(),
    }
}

/// `historique-ecran` : l'ecran de l'Historique, replie (Leandre, 23/12/2026 : « chaque catégorie pourrait se déplier », « simplement
/// et joliment ») : les mois (`mois_d_emblee`), puis les autres, une ligne par annee ; la derniere annee, qui s'exporte, se
/// clot ou se rouvre ; et ce qui ne se lit que quand on l'ouvre : les autres annees, les corrections, les trop-percus (sans rien
/// a en dire, pas de ligne) ; a la fin, le journal des gestes (Leandre, 14/12/2026 : « tout le journal devrait être à la fin
/// de l'aperçu pas au début et pas faire de décalage à l'ouverture »).
fn ecran_de_l_historique(ctx: &Contexte, c: &ChargeDeLEcran) -> R<EcranDeLHistorique> {
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let ecran = |phrase: Phrase, rangs: Vec<RangDeLHistorique>| EcranDeLHistorique { phrase, ecran: EcranRendu { rangs, en_lignes: true, ..EcranRendu::vide() } };
    if let Some(partie) = c.partie {
        let rangs = match partie {
            PartieDeLHistorique::Annees => autres_annees(etat_exercices(ctx)?),
            PartieDeLHistorique::Corrections => les_corrections(ctx)?.rangs,
            PartieDeLHistorique::TropPercus => les_trop_percus(ctx, compagnie)?.rangs,
        };
        return Ok(ecran(socle::phrase!("Historique, {} : {}.", socle::liste::ListeFermee::libelle(&partie)?, rangs.len()), rangs));
    }
    let mut m = crate::etapes::Moteur::nouveau(ctx, compagnie);
    let tous = crate::ouverture::mois_de_l_historique(ctx)?;
    if let Some(annee) = c.annee {
        // Les mois montres d'emblee ne se cherchent que si l'annee est parmi eux.
        let recents = &tous[..crate::ecran::MONTRES_D_ABORD.min(tous.len())];
        let montres = match recents.iter().any(|(x, _)| x.annee() == annee) {
            true => mois_d_emblee(&mut m, ctx, &tous)?,
            false => Vec::new(),
        };
        let siens: Vec<MoisEtFichiers> = tous.into_iter().filter(|(x, _)| x.annee() == annee && !montres.iter().any(|(y, _)| x == y)).collect();
        let rangs: Vec<RangDeLHistorique> = crate::ouverture::bilan_des_mois(&mut m, ctx, &siens)?.into_iter().map(ligne_du_mois).collect();
        return Ok(ecran(socle::phrase!("Historique de {} : {} mois.", annee, rangs.len()), rangs));
    }
    let mut rangs: Vec<RangDeLHistorique> = Vec::new();
    if tous.is_empty() {
        rangs.push(RangDeLEcran::dit(crate::ouverture::AUCUN_MOIS.to_string(), Vec::new()));
    }
    let montres = mois_d_emblee(&mut m, ctx, &tous)?;
    let mut autres: Vec<(socle::mois::Annee, Vec<socle::mois::Mois>)> = Vec::new();
    for (mois, _) in tous.iter().filter(|(x, _)| !montres.iter().any(|(y, _)| x == y)) {
        match autres.iter_mut().find(|(a, _)| *a == mois.annee()) {
            Some((_, siens)) => siens.push(*mois),
            None => autres.push((mois.annee(), vec![*mois])),
        }
    }
    let annees_montrees: Vec<socle::mois::Annee> = montres.iter().map(|(x, _)| x.annee()).collect();
    rangs.extend(montres.into_iter().map(|(_, b)| ligne_du_mois(b)));
    for (annee, siens) in autres {
        let titre = titre_des_mois(annee, &siens, !annees_montrees.contains(&annee));
        rangs.push(ligne_repliee(titre, format!("{} mois", siens.len()), ChargeDeLEcran { annee: Some(annee), partie: None }));
    }
    let mut rangs: Vec<RangDeLHistorique> = rangs.into_iter().map(|r| r.dans(LES_MOIS)).collect();
    // Le reste : la derniere annee, puis ce qui se deplie, puis le journal.
    let mut reste: Vec<RangDeLHistorique> = Vec::new();
    let mut exercices = etat_exercices(ctx)?;
    if exercices.is_empty() {
        reste.push(RangDeLEcran::dit(AUCUNE_ANNEE.to_string(), Vec::new()));
    } else {
        let d_avant = exercices.split_off(1);
        // La derniere annee ouvre aussi le dossier des archives, celui de toutes.
        let archives = || crate::ecran::DossierDuRang { dit: String::new(), ou: crate::ecran::OuEstLeDossier::Poste { chemin: documents::DossierHorsDuMois::Exercices.sous(&ctx.racine) }, ouvrir: DOSSIER_DES_ARCHIVES };
        reste.extend(exercices.into_iter().map(|x| RangDeLEcran { dossiers: vec![archives()], ..ligne_de_l_annee(x) }));
        if !d_avant.is_empty() {
            let dit = d_avant.iter().map(|x| x.annee.to_string()).collect::<Vec<_>>().join(", ");
            reste.push(ligne_de_la_partie(PartieDeLHistorique::Annees, dit, None)?);
        }
    }
    for (partie, sa_ligne) in [(PartieDeLHistorique::Corrections, les_corrections(ctx)?), (PartieDeLHistorique::TropPercus, les_trop_percus(ctx, compagnie)?)] {
        if !sa_ligne.rangs.is_empty() {
            reste.push(ligne_de_la_partie(partie, sa_ligne.dit, sa_ligne.pastille)?);
        }
    }
    reste.push(RangDeLEcran::qui_deplie(
        "Ce qui a été fait".to_string(),
        vec!["le journal, geste par geste".to_string()],
        Route::JournalDesGestes,
        ChargeDeLHistorique::Journal(crate::journal_des_gestes::ChargeJournal::default()),
    ));
    rangs.extend(reste.into_iter().map(|r| r.dans(LE_RESTE)));
    Ok(ecran(socle::phrase!("Historique : {} mois.", tous.len()), rangs))
}

/// La ligne d'une partie repliee, son compte et sa pastille.
fn ligne_de_la_partie(partie: PartieDeLHistorique, dit: String, pastille: Option<socle::ecran::Pastille>) -> R<RangDeLHistorique> {
    let titre = socle::liste::ListeFermee::libelle(&partie)?.to_string();
    Ok(RangDeLEcran { pastille, ..ligne_repliee(titre, dit, ChargeDeLEcran { annee: None, partie: Some(partie) }) })
}

/// La ligne d'une annee : elle s'exporte, se clot ou se rouvre.
fn ligne_de_l_annee(x: ExerciceDit) -> RangDeLHistorique {
    let export = GesteDeRoute::avec_cases(Route::ExportCompta, ChargeDeLHistorique::Geste(ChargeAnnee { annee: x.annee }.into()), EXPORT_COMPTA, Vec::new(), ValeursDeLHistorique::default(), SansCharge {});
    let mut gestes = vec![export];
    gestes.extend(x.gestes.into_iter().map(|g| g.parmi(ChargeDeLHistorique::Cloture, ValeursDeLHistorique::Rien, |c| c)));
    RangDeLEcran { pastille: Some(x.pastille), gestes, ..RangDeLEcran::dit(format!("L'année {}", x.annee), vec![x.infos_dit]) }
}

/// Les annees d'avant la derniere.
fn autres_annees(exercices: Vec<ExerciceDit>) -> Vec<RangDeLHistorique> {
    exercices.into_iter().skip(1).map(ligne_de_l_annee).collect()
}

/// CE QU'UNE PARTIE DE L'HISTORIQUE A : ses lignes ; repliee, ce qu'elle en dit et la pastille de ce qui reste a y faire (aucune : rien
/// n'attend).
struct LignesDeLaPartie {
    rangs: Vec<RangDeLHistorique>,
    dit: String,
    pastille: Option<socle::ecran::Pastille>,
}

/// Les corrections, par mois d'origine ; une valeur a saisir de nouveau laisse son refus sur leur ligne, avec le geste
/// qui ouvre la demande.
fn les_corrections(ctx: &Contexte) -> R<LignesDeLaPartie> {
    let (dites, attendent) = regularisations(ctx)?;
    let combien: usize = dites.corrections.iter().map(|c| c.corrections.len()).sum();
    let a_porter = dites.corrections.iter().flat_map(|c| &c.corrections).filter(|x| !x.portee).count();
    let mut pastille = (!attendent.is_empty()).then(|| socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Refuse, "à relire"));
    let mut rangs: Vec<RangDeLHistorique> = Vec::new();
    for e in attendent {
        let redire = crate::redire::demande_du_refus(&e);
        rangs.push(RangDeLEcran { redire, ..RangDeLEcran::dit(e.phrase, Vec::new()) });
    }
    for c in dites.corrections {
        for x in c.corrections {
            if pastille.is_none() && !x.portee {
                pastille = Some(x.pastille.clone());
            }
            let (titre, dit) = x.correction.dite();
            rangs.push(RangDeLEcran { pastille: Some(x.pastille), ..RangDeLEcran::dit(titre, vec![dit]).dans(&c.titre) });
        }
    }
    let dit = match combien - a_porter {
        0 => combien.to_string(),
        portees => format!("{}, dont {} {}", combien, portees, if portees == 1 { "portée" } else { "portées" }),
    };
    Ok(LignesDeLaPartie { rangs, dit, pastille })
}

/// Ce que des salaries doivent d'une paie versee en trop, et ce qu'ils en ont rembourse.
fn les_trop_percus(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie) -> R<LignesDeLaPartie> {
    let (trop_percus, non_lus) = match socle::echec::ou_son_refus(crate::trop_percu::de_la_compagnie(ctx, compagnie))? {
        Ok(lus) => lus,
        Err(e) => (Vec::new(), vec![e.phrase]),
    };
    let dit = socle::ecran::compte(trop_percus.len(), "salarié", "salariés");
    let mut pastille = None;
    let mut rangs: Vec<RangDeLHistorique> = Vec::new();
    if !non_lus.is_empty() {
        pastille = Some(socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Refuse, "à relire"));
        rangs.push(RangDeLEcran { pastille: pastille.clone(), ..RangDeLEcran::dit("Ce qui ne se lit pas".into(), non_lus) });
    }
    for t in trop_percus {
        // Tant qu'il reste a rendre, un geste le note : sa pastille est celle de ce qui attend.
        if pastille.is_none() && t.geste.is_some() {
            pastille.clone_from(&t.pastille);
        }
        let gestes = t.geste.into_iter().map(|g| g.parmi(ChargeDeLHistorique::Rembourse, ValeursDeLHistorique::Rembourse, |c| c)).collect();
        rangs.push(RangDeLEcran { pastille: t.pastille, gestes, ..RangDeLEcran::dit(t.nom.clone(), vec![t.dit]) });
        let rembourses = t.rembourses.into_iter().map(|(dit, g)| (dit, Some(g.parmi(ChargeDeLHistorique::Oublier, ValeursDeLHistorique::Rien, |c| c))));
        let deja_verses = t.deja_verses.into_iter().map(|(dit, g)| (dit, g.map(|g| g.parmi(ChargeDeLHistorique::DejaVerse, ValeursDeLHistorique::Rien, |c| c))));
        for (dit, retirer) in deja_verses.chain(rembourses) {
            let gestes = retirer.into_iter().collect();
            rangs.push(RangDeLEcran { gestes, ..RangDeLEcran::dit(t.nom.clone(), vec![dit]) });
        }
    }
    Ok(LignesDeLaPartie { rangs, dit, pastille })
}

/// Ce que rendent `journal-reprise` et `journal-reprendre` : sa phrase, ce que la reprise a trouve, ajoute (ou ajouterait),
/// deja connu, sans mois, sans mode (mis de cote, nommes), si elle a ecrit, combien de depots reels acceptes elle remet
/// (`reels`), et son ecran : ce qu'elle est, un rang par depot, et le geste qui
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
    #[serde(flatten)]
    ecran: EcranRendu<SansCharge>,
}

const AJOUTER_AU_JOURNAL: Affiche = Affiche::new("Ajouter ces dépôts au journal");


/// `journal-reprise` : la reprise du journal d'apres les retours (`envois::reprise_journal::reprise`), ses incidents
/// notes, et ce que l'ecran en dit.
fn reprise(ctx: &Contexte, ecrire: bool) -> R<RepriseDite> {
    let r = compagnie::incidents::noter_ceux_des_retours(
        &ctx.racine,
        envois::reprise_journal::reprise(ctx, DepotsRegardes::Tous, ecrire, compagnie::INTERFACE),
    )?;
    let n = r.ajoutes.len();
    let reels = r.ajoutes.iter().filter(|d| d.mode == Mode::Reel && d.accepte).count();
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
        vec![GesteDeRoute::avec_cases(Route::JournalReprendre, SansCharge {}, AJOUTER_AU_JOURNAL, Vec::new(), SansCharge {}, SansCharge {})]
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
    Ok(RepriseDite { phrase, trouves: r.trouves, ajoutes: r.ajoutes, deja: r.deja, sans_mois: r.sans_mois, sans_mode: r.sans_mode, ecrit: r.ecrit, rattaches: r.rattaches, reels, ecran })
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
    /// Portee par une DSN ; non : elle reste a porter.
    #[serde(skip)]
    portee: bool,
}

/// La route `regularisations` : par mois d'origine, les corrections que la page montre
/// (`crate::regularisation::corrections_du_mois`) : celles deja portees par la DSN d'un mois suivant, puis celles a porter.
/// Une correction qui attend une valeur a saisir de nouveau, ou dont la paie partie ne se lit plus, se met de cote, avec son refus ; les autres se rendent.
fn regularisations(ctx: &Contexte) -> R<(Regularisations, Vec<Echec>)> {
    let (mut out, mut attendent) = (Vec::new(), Vec::new());
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    for mois in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))? {
        let crate::regularisation::CorrectionsDuMois { a_porter, portees, attendent: du_mois } = crate::regularisation::corrections_du_mois(ctx, compagnie, mois)?;
        for (_, e) in du_mois {
            if !attendent.iter().any(|a: &Echec| a.phrase == e.phrase) {
                attendent.push(e);
            }
        }
        let dite = |correction, etat: &'static str, portee: bool| CorrectionDite { correction, etat, portee, pastille: socle::ecran::Pastille::de(if portee { socle::ecran::EtatDEcran::Fait } else { socle::ecran::EtatDEcran::AFaire }, etat) };
        let mut corrections: Vec<CorrectionDite> = portees.into_iter().map(|c| dite(c, "portée", true)).collect();
        corrections.extend(a_porter.into_iter().map(|c| dite(c, "à porter", false)));
        if !corrections.is_empty() {
            out.push(CorrectionsDuMois { mois, titre: mois.libelle(socle::mois::Graphie::Accentuee), corrections });
        }
    }
    let dit = attendent.iter().map(|e| format!(" {}", e.phrase)).collect::<String>();
    let phrase = socle::phrase!("Mois qui portent des corrections : {}.{}", out.len(), dit);
    Ok((Regularisations { phrase, titre: (!out.is_empty()).then_some(LES_CORRECTIONS), corrections: out }, attendent))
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
    // Ce qui reste a faire dans l'annee se lit avant qu'elle se fige, et se dit apres : clore ne l'empeche pas. Une annee
    // dont l'etat ne se lit pas se clot quand meme, et le dit.
    let compagnie = engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let reste = if c.rouvrir == Some(true) {
        String::new()
    } else {
        match crate::etapes::reste_de_l_annee(ctx, &compagnie, c.annee) {
            Ok(r) if r.is_empty() => String::new(),
            Ok(r) => format!(" Il restait à faire : {}.", r.join(" ; ")),
            Err(e) => format!(" {}", socle::texte::avec_son_point(&e.phrase)),
        }
    };
    let cloture = crate::gestes::exercice_ecrit::cloture_route(ctx, c)?;
    let phrase = match &cloture {
        Cloture::Rouverte(r) => socle::phrase!("Exercice {} rouvert ; son archive reste.", r.annee),
        Cloture::Close(e) => {
            let manques = if e.manques.is_empty() { String::new() } else { format!(" Pas archivé : {}.", e.manques.iter().map(|m| m.trim_end_matches('.')).collect::<Vec<_>>().join(" ; ")) };
            socle::phrase!("Exercice {} clos : {} fichiers archivés.{}{}", e.annee, e.fichiers, manques, reste)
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
            Some(_) => crate::gestes::exercice_ecrit::geste_de_reouverture(a),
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


