//! L'ECRAN D'UN MOIS ET CE QUE LA PAGE LIT EN S'OUVRANT, d'un coup, par les memes routes que la ligne de commande.
//!
//! L'ecran d'un mois (`mois`) porte TOUT ce que la page d'un mois lit : l'etat de chaque engagement
//! (`etat-par-engagement`), celui du mois (`etat-du-mois`), et les lectures que la page faisait une a une (`LECTURES` :
//! la saisie, les contrats en cours, les fins, les imprevus, l'apercu de la saisie enregistree). L'ouverture d'une
//! compagnie (`demarrage`) porte ce que la page lit en s'ouvrant et qui n'est pas l'ecran d'un mois
//! (`LECTURES_OUVERTURE` : la configuration et l'historique, le mois a ouvrir, l'echeancier, les rappels, ce qui manque
//! pour demarrer, les conseils), avec l'ecran du mois a ouvrir.
//!
//! LIRE NE CALCULE RIEN : chaque geste qui ecrit refait ce qui en depend avant de rendre la main (les paies ecrites, les
//! affiches des cartes en saisie, `apres_l_ecriture`) ; une lecture montre ce qui est ecrit. Rien ne se garde donc a cote
//! des feuilles de la compagnie : la fenetre et la ligne de commande servent ces routes par le meme chemin
//! (`servir_la_route`), avec la meme reponse et le meme cout.
//!
//! LE TABLEAU DE L'ADMINISTRATEUR (`tableau`), lui, se garde ecrit (`config/.tableau.json`), sous l'empreinte de toute la
//! compagnie (`empreinte_de`) : l'accueil le lit sans rien calculer.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use sha2::{Digest, Sha256};

use droit::contexte::Contexte;
use socle::date::Jour;
use socle::echec::{Echec, R};
use socle::fichiers::{CheminRelatif, Empreinte};
use socle::mois::Mois;

use crate::catalogue::{Acte, Ecran, Fiche, Place, Route, ILLISIBLE};
use crate::enveloppe::{en_json, route_inconnue, Charge, Dite, Options, Phrase, Porte, Rendu, Reponse};
use crate::etapes::{Bilan, ChargeMois};
use crate::gestes::administrateur::TableauCompagnie;
use crate::SansCharge;

/// Ou ces routes se voient a l'ecran (une place par module).
const ECRAN: Ecran = Ecran::Piece(Place::Paie);

/// Les routes de l'ecran d'un mois et de l'ouverture, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Mois,
        geste: "Lire tout l'écran d'un mois d'un coup : engagements, étapes, imprévus.",
        charge: &ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "lectures : la réponse de chaque route de l'écran du mois (saisie, etat-par-engagement, etat-du-mois…)",
        refus: &[ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::Demarrage,
        geste: "Lire d'un coup ce que l'écran d'une compagnie montre en s'ouvrant.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "le mois à ouvrir et son écran, aujourdhui, les lectures de l'ouverture (etat, echeancier, rappels…), la mise à jour, les signalements",
        refus: &[ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::PieceAvancee(Place::Paie),
    },
    Fiche {
        route: Route::EtatParEngagement,
        geste: "Lire l'état de chaque engagement du mois : ses carrés DPAE, Contrat, Documents.",
        charge: &ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "engagements (une ligne chacun : ses carrés, ce qui est à refaire, le choix de sa DPAE et sa part, copier : le geste qui le copie pour un autre salarié, gestes : ceux de sa carte ouverte, en brouillon retirer et valider, validé retirer, imprevu (le mot de la porte des imprévus, qu'une carte en brouillon n'a pas), réduire tant qu'aucune case n'a changé, puis annuler et modifier, à qui l'on ajoute les changements), non_actifs, la boîte des DPAE (dpae_titre, dpae_note, dpae_heure quand quelque chose se coche, dpae_envoyer : le geste qui envoie les embauches cochées, dpae_rien) ; un envoi en fond de ce mois en cours se dit « en cours d'envoi » à la place des gestes et des choix de son étape",
        refus: &[ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 160,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::EtatDuMois,
        geste: "Lire les quatre étapes du mois : DPAE, Contrats, DSN, Documents.",
        charge: &ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "les groupes de chaque étape : état, compte, phrase, échéance, et le geste d'un clic (sa route, sa charge, puis, son libellé, et la vue qu'il ouvre quand la route en a deux ; une étape d'où un envoi part en fond dit « en cours d'envoi » à la place de son geste) ; ou_en_est, le cadre sous le mois (titre, dernier : l'encart du dernier fait du mois et de ce qui en est revenu, dans son ton, prochaine : la prochaine étape et son échéance) ; envois (ce qui part en fond de ce mois : etat et phrase, en cours, parti, ou échoué et le geste qui le refait ; avertissements)",
        refus: &[ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
];

/// Les lectures de l'ecran d'un mois qui ne sont pas les deux etats, chacune sur la charge `{"mois"}`. La page les
/// demandait une a une, chacune dans un processus ; elles sont faites ici, une fois, avec les memes routes, et rendues
/// telles quelles (resultat ou refus). Les arrets n'y sont pas : la page lit les imprevus du mois, chaque arret avec ses
/// obligations. La reprise du journal non plus : elle se montre dans l'Historique, avec les envois et leurs retours.
const LECTURES: [Route; 4] = [Route::Saisie, Route::ContratsEnCours, Route::FinsDeContrat, Route::Imprevus];


/// Ce que la page lit en s'ouvrant, hors de l'ecran d'un mois (`js/demarrage.js`) : la route et sa charge. Chacune est
/// rendue telle quelle (resultat ou refus), au format d'une reponse de la page. Le mois a ouvrir y est aussi, lu en sa
/// forme (`etapes::le_mois_a_ouvrir`). La mise a jour, qui vit dans la memoire du programme, et la boite des messages,
/// qui est celle du poste et non de la compagnie (`problemes::boite_de`), se lisent a cote (`ACote::de`) ; la veille, qui
/// n'est que dans la fenetre, la page la lit par la fenetre (`js/veille.js`).
/// `rappels` et `pour-demarrer` y sont aussi, faites ensemble : la liste de « Pour démarrer » ne se calcule qu'une fois
/// (`rappels::rappels_et_pour_demarrer`).
/// L'échéancier n'y est pas : la boîte de l'ouverture le lit quand elle s'ouvre (`ouvrir_a_l_ouverture` des rappels).
const LECTURES_OUVERTURE: [(Route, &str); 3] = [
    (Route::Etat, "{}"),
    (Route::ConseilsResume, "{}"),
    (Route::ConseilDuJour, r#"{"decalage": 0}"#),
];

// ------------------------------------------------------------------------------------------------- l'empreinte du tableau

/// Le dossier, absolu et comparable (sous Windows, sans le `\\?\` de `canonicalize`) ; un dossier qui ne se resout pas
/// se marque par son erreur (l'etat se refera quand il se resoudra).
fn absolu(p: &Path) -> String {
    let t = match socle::fichiers::resolu(p) {
        Ok(abs) => abs.to_string_lossy().into_owned(),
        Err(e) => format!("{} ({:?})", p.to_string_lossy(), e.kind()),
    };
    match t.strip_prefix(r"\\?\") {
        Some(s) => s.to_string(),
        None => t,
    }
}

/// La date de modification d'un fichier, en nanosecondes, ou l'erreur qui l'empeche de se lire : ce qui entre dans
/// l'empreinte.
fn modifie(m: &std::fs::Metadata) -> String {
    match m.modified().map(|t| t.duration_since(std::time::UNIX_EPOCH)) {
        Ok(Ok(d)) => d.as_nanos().to_string(),
        Ok(Err(e)) => format!("avant 1970 ({:?})", e.duration()),
        Err(e) => format!("{:?}", e.kind()),
    }
}

/// Ajoute a `h` chaque fichier du dossier `rel` de `base` que `garder` retient (son chemin relatif a `base`), avec sa
/// date de modification et sa taille, dans l'ordre des noms. Ce qui ne se lit pas (un dossier absent, une entree, une
/// date) entre dans l'empreinte par son erreur : l'etat se refait quand cela change. Sous Windows, la date et la taille
/// viennent de l'enumeration du dossier : pas d'appel de plus par fichier.
fn signer_dossier(h: &mut Sha256, base: &Path, rel: &str, profond: bool, garder: &dyn Fn(&str) -> bool) {
    let signer = |h: &mut Sha256, nom: &str, quoi: &str| {
        h.update(nom.as_bytes());
        h.update([0]);
        h.update(quoi.as_bytes());
        h.update([0]);
    };
    let lus = match std::fs::read_dir(base.join(rel)) {
        Ok(l) => l,
        Err(e) => return signer(h, rel, &format!("{:?}", e.kind())),
    };
    let mut entrees: Vec<std::fs::DirEntry> = Vec::new();
    for e in lus {
        match e {
            Ok(e) => entrees.push(e),
            Err(e) => signer(h, rel, &format!("{:?}", e.kind())),
        }
    }
    entrees.sort_by_key(|e| e.file_name());
    for e in entrees {
        let fichier = e.file_name().to_string_lossy().into_owned();
        let nom = if rel.is_empty() { fichier } else { format!("{}/{}", rel, fichier) };
        match e.file_type() {
            Ok(t) if t.is_dir() => {
                if profond {
                    signer_dossier(h, base, &nom, true, garder);
                }
                continue;
            }
            Ok(_) => {}
            Err(x) => {
                signer(h, &nom, &format!("{:?}", x.kind()));
                continue;
            }
        }
        if !garder(&nom) {
            continue;
        }
        let quoi = match e.metadata() {
            Ok(m) => format!("{} {}", modifie(&m), m.len()),
            Err(x) => format!("{:?}", x.kind()),
        };
        signer(h, &nom, &quoi);
    }
}

/// CE QUE L'ECRAN D'UN MOIS NE LIT PAS, et qui bouge sans lui. Etabli par mesure (`strace` de la
/// route `mois` sur cinq mois d'une compagnie fictive 3090 : aucun de ces fichiers n'est ouvert ni teste) et par le code
/// (chacun n'a de lecteur que hors des lectures du mois : `LECTURES`, `etat-par-engagement`, `etat-du-mois`, l'apercu) :
/// - `config/.ouverture.json` : la trace de la veille (`ouverture.rs`, `chemin_trace`), reecrite a chaque tour ; lue par
///   la veille de la fenetre seulement (`interface::veille`) ;
/// - `config/.sauvegarde.json` : l'index de la sauvegarde (`sauvegarde::chemin_index`), reecrit a chaque sauvegarde ; lu
///   par la sauvegarde et la restauration seulement ;
/// - `config/diagnostic.json` : l'identite du poste chez l'editeur (`incidents.rs`, `POSTE_FICHIER`), ecrite par la
///   veille ; lue par l'envoi des incidents et des signalements et l'import ;
/// - `config/horloge.json` : la memoire de l'horloge d'une compagnie fictive (`horloge.rs`), reecrite a chaque tour de
///   veille ; lue par l'horloge seulement (le jour d'un `Contexte` ne la lit pas) ;
/// - `journal/signalements.json` : la boite « Un probleme, une idee ? » que la compagnie gardait avant que la boite soit
///   celle du poste (`problemes.rs`) ; lu par sa reprise a l'ouverture (`reprendre_l_ancienne_boite`), qui l'efface ;
/// - `journal/incidents.json` : le journal des incidents ;
/// - `config/.ouverture-etape.json` : l'etape d'un passage de l'ouverture, reecrite a chaque etape ; lue par la veille
///   de la fenetre seulement (`gestes::ouverture::etape_en_cours`).
const HORS_DE_L_ECRAN: [CheminRelatif; 8] = [
    socle::fichiers::TRACE_DE_L_OUVERTURE,
    socle::fichiers::ETAPE_DE_L_OUVERTURE,
    compagnie::sauvegarde::INDEX,
    compagnie::incidents::DIAGNOSTIC,
    compagnie::installation::FICHIER_HORLOGE,
    compagnie::problemes::SIGNALEMENTS,
    compagnie::incidents::INCIDENTS,
    // Le tableau de l'administrateur (`administrateur.rs`) : le resume de la compagnie que l'accueil lit.
    socle::fichiers::TABLEAU_GARDE,
];


/// L'empreinte de toute la compagnie au jour `jour` (AAAA-MM-JJ), que porte le tableau de l'administrateur : les
/// engagements et les sorties de tous les mois, les images de l'identite (`gabarits/`), la date et la taille des
/// fichiers du coffre (la configuration dit si la boite courriel est liee, `boite_liee` : rien n'en est lu ici), et
/// l'adresse de la boite posee dans l'environnement (`COURRIEL_COMPTE`). Ce qui ne s'y lit pas reste dehors
/// (`HORS_DE_L_ECRAN`).
pub(crate) fn empreinte_de(racine: &Path, jour: Jour) -> Empreinte {
    let mut h = Sha256::new();
    let compte = match std::env::var("COURRIEL_COMPTE") {
        Ok(c) => c,
        Err(e) => format!("{:?}", e),
    };
    for marque in [env!("PAIE_SOURCES").to_string(), jour.iso(), absolu(racine), absolu(&socle::fichiers::dossier_du_code()), format!("ouverture {}", compte)] {
        h.update(marque.as_bytes());
        h.update([0]);
    }
    // La compagnie : ses engagements (et `engagements/avant/`) et leurs paies, sa configuration, ses journaux, ses
    // imprevus, ses regularisations, son historique importe, ses retours, et ce qui est sorti pour tous les mois.
    for d in engagement::stock::dossiers_tenus() {
        signer_dossier(&mut h, racine, d.texte(), true, &|n| n.ends_with(".json"));
    }
    signer_dossier(&mut h, racine, socle::fichiers::CONFIG.texte(), true, &|n| !n.ends_with(".tmp") && !HORS_DE_L_ECRAN.iter().any(|c| c.texte() == n));
    // Le journal des envois (`depots.jsonl`) est la source des carres DPAE, Contrat et Documents : une note « reçu signe »
    // n'ecrit que lui. Le journal de la fenetre (`interface.log`), reecrit a chaque demande, n'en est pas.
    signer_dossier(&mut h, racine, envois::journal::JOURNAL.texte(), false, &|n| {
        (n.ends_with(".json") || n == envois::journal::DEPOTS.texte()) && !HORS_DE_L_ECRAN.iter().any(|c| c.texte() == n)
    });
    for d in [engagement::imprevus::DOSSIER, import::mois::HISTORIQUE, envois::retours::RETOURS, documents::DossierDuMois::DES_MOIS, droit::contexte::GABARITS] {
        signer_dossier(&mut h, racine, d.texte(), true, &|n| !n.ends_with(".tmp"));
    }
    // Le dossier du code : ce que le programme ne range pas (les modeles, les messages de l'editeur), qu'une mise a jour
    // change sans changer le moteur ; ce qu'il range, sa marque (`PAIE_SOURCES`) le couvre.
    let code = socle::fichiers::dossier_du_code();
    signer_dossier(&mut h, &code, "", true, &|_| true);
    Empreinte::du_hachage(h)
}

/// Le jour du moteur : celui d'un `Contexte` (`aujourdhui`, que `date` ne regle pas).
fn jour() -> R<Jour> {
    droit::contexte::aujourdhui()
}

/// Ce que le tableau gardé ne peut pas dire a un ecran : note au diagnostic du moteur, que le developpeur lit.
fn noter(quoi: &str, e: &Echec) {
    compagnie::diagnostic::noter_moteur(&format!("Tableau gardé : {} ({}).", quoi, e.en_lignes()));
}

// ------------------------------------------------------------------------------------------------- l'ecran d'un mois

/// L'ECRAN D'UN MOIS, lu : ses deux etats en leur forme (`etat-par-engagement` et le bilan du mois : ce que disent le
/// coffre et les envois en cours s'y ajoute, `du_mois`) et les autres lectures de l'ecran, ecrites.
struct EtatDuMois {
    mois: Mois,
    etats: crate::etapes::LesDeuxEtats,
    lectures: Vec<(Route, String)>,
}

/// L'OUVERTURE D'UNE COMPAGNIE, lue : le mois que `mois-a-ouvrir` ouvre (vide s'il refuse : l'ecran ouvre le mois du
/// jour), et les lectures de la page qui s'ouvre, chacune ecrite telle que la porte l'a rendue.
struct EtatDeLOuverture {
    ouvre: Option<Mois>,
    lectures: BTreeMap<String, String>,
}


/// Une lecture rendue a la page : ecrite (faite par sa route, telle que la porte l'a rendue), ou faite sur place.
enum ALaPage<'a> {
    Ecrite(&'a str),
    Faite(Reponse),
}

impl Serialize for ALaPage<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            // La reponse telle que la porte l'a ecrite, et non le texte qui la porte.
            ALaPage::Ecrite(t) => socle::forme::lire_texte::<Reponse>(t, "Une lecture faite ne se relit pas.").map_err(|e| serde::ser::Error::custom(e.phrase))?.serialize(s),
            ALaPage::Faite(r) => r.serialize(s),
        }
    }
}

/// `etat-du-mois` tel que la page le recoit : le bilan, si le mot de passe du logiciel est pose, et ce qui part en fond de
/// ce mois (`envois` : en cours, parti, ou echoue avec le geste qui le refait ; la fenetre seule en fait partir, la ligne
/// de commande va au bout avant de rendre).
#[derive(Serialize)]
struct DuMois<'a> {
    #[serde(flatten)]
    bilan: std::borrow::Cow<'a, Bilan>,
    mot_de_passe_pose: bool,
    envois: Vec<crate::envois_en_fond::EnvoiDit>,
}

impl Dite for DuMois<'_> {
    fn phrase(&self) -> &Phrase {
        self.bilan.phrase()
    }
}

/// Le mois tel que la page le lit : les envois de ce mois en cours se disent a la place des gestes de leur etape
/// (`LesDeuxEtats::bilan`) ; les deux etats n'en changent pas.
fn du_mois<'a>(racine: &Path, etats: &'a crate::etapes::LesDeuxEtats, envois: crate::envois_en_fond::EnvoisDuMois) -> R<DuMois<'a>> {
    let pose = compagnie::coffre::Coffre::du_poste(racine)
        .ouverture_exigee()?;
    let bilan = etats.bilan(&envois);
    Ok(DuMois { bilan, mot_de_passe_pose: pose, envois: envois.dits })
}

/// TOUT L'ECRAN D'UN MOIS, tel que la page le lit (`chargerMois`) : la phrase de ses etapes, le mois, `lectures` (une
/// entree par route, au format d'une reponse de la page).
#[derive(Serialize)]
struct EcranDuMois<'a> {
    phrase: &'a Phrase,
    mois: Mois,
    lectures: BTreeMap<&'static str, ALaPage<'a>>,
}

impl Dite for EcranDuMois<'_> {
    fn phrase(&self) -> &Phrase {
        self.phrase
    }
}


impl EtatDuMois {
    fn ecran(&self, racine: &Path) -> R<EcranDuMois<'_>> {
        let mut lectures: BTreeMap<&'static str, ALaPage> = self.lectures.iter().map(|(r, t)| (r.nom(), ALaPage::Ecrite(t))).collect();
        // Les envois du mois en cours, lus une fois pour les deux etats : la meme surcouche.
        let envois = crate::envois_en_fond::EnvoisDuMois::de(racine, self.mois);
        lectures.insert(Route::EtatParEngagement.nom(), ALaPage::Faite(Reponse::de(Route::EtatParEngagement, self.etats.par_engagement(&envois).and_then(en_json))));
        lectures.insert(Route::EtatDuMois.nom(), ALaPage::Faite(Reponse::de(Route::EtatDuMois, du_mois(racine, &self.etats, envois).and_then(en_json))));
        Ok(EcranDuMois { phrase: self.etats.bilan_garde().phrase(), mois: self.mois, lectures })
    }
}

impl EtatDeLOuverture {
    fn a_la_page(&self) -> BTreeMap<&str, ALaPage<'_>> {
        self.lectures.iter().map(|(r, t)| (r.as_str(), ALaPage::Ecrite(t))).collect()
    }

    /// Le mois qu'ouvre l'ouverture : celui que rend `mois-a-ouvrir` ; s'il refuse (son refus est dans les lectures),
    /// le mois du jour.
    fn mois(&self, jour: &Jour) -> Mois {
        match self.ouvre {
            Some(m) => m,
            None => jour.mois_civil(),
        }
    }
}

/// CE QUE L'ECRAN D'UNE COMPAGNIE LIT EN S'OUVRANT (`demarrage`), d'un coup : le mois a ouvrir et son ecran, le jour du
/// moteur, les lectures de l'ouverture (`LECTURES_OUVERTURE`), et ce qui se lit a cote (`ACote`).
///
/// `aujourdhui` : LE JOUR DU MOTEUR, celui que la page prend pour tout ce qu'elle date ou presente au jour (une date
/// d'effet proposee, l'annee du taux AT/MP, le mois en cours de la grille) -- jamais l'horloge du navigateur : au banc
/// d'essai le moteur a son temps simule (`temps`), et c'est le seul qui vaille (regle 2).
#[derive(Serialize)]
pub struct Demarrage<'a> {
    phrase: Phrase,
    mois: Mois,
    aujourdhui: String,
    lectures: BTreeMap<&'a str, ALaPage<'a>>,
    ecran: EcranDuMois<'a>,
    maj: compagnie::maj::EtatDeLaRecherche,
    signalements: Reponse,
}

impl Dite for Demarrage<'_> {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// CE QUI SE LIT A COTE DE L'OUVERTURE : la recherche de la mise a jour, dans la memoire du programme, et les
/// signalements, dans la boite du poste.
struct ACote {
    maj: compagnie::maj::EtatDeLaRecherche,
    signalements: Reponse,
}

impl ACote {
    fn de(racine: &Path) -> ACote {
        let signalements = Reponse::de(Route::Signalements, crate::filet::signalements_route(&compagnie::problemes::boite_de(racine), false).and_then(en_json));
        ACote { maj: compagnie::maj::RECHERCHE.etat(), signalements }
    }
}

// ------------------------------------------------------------------------------------------------- lire

/// Une route du moteur, faite dans ce geste, ecrite comme la page la recoit (l'enveloppe des routes,
/// `routes::enveloppe::Reponse`).
fn lecture(o: &Options, route: Route, charge: &Charge) -> String {
    socle::ecriture::json_en_ligne(&crate::servir_la_route(o, route, charge))
}

/// La charge `{"mois": mois}` d'une lecture de l'ecran du mois.
fn charge_du_mois(mois: Mois) -> R<Charge> {
    socle::forme::lire_texte(&socle::ecriture::json_en_ligne(&ChargeMois { mois }), "La charge d'un mois ne s'écrit pas.")
}

/// L'ecran de `mois`, lu : ses deux etats (`etapes::les_deux_etats`) et ses lectures (`LECTURES`, puis l'apercu de la
/// saisie enregistree).
fn lire_le_mois(o: &Options, ctx: &Contexte, mois: Mois) -> R<EtatDuMois> {
    let charge = charge_du_mois(mois)?;
    let mut lectures: Vec<(Route, String)> = LECTURES.iter().map(|r| (*r, lecture(o, *r, &charge))).collect();
    // L'APERCU : ce que la page demande des qu'un mois s'affiche (`calculerApercu`), sur la saisie qu'elle vient de lire
    // (la meme charge : le mois), quand le mois a une saisie ; la page ne le redemande que quand on modifie la saisie.
    if engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_une_saisie(mois)? || !engagement::paies::versements_du_mois(&ctx.racine, mois)?.is_empty() {
        lectures.push((Route::Apercu, lecture(o, Route::Apercu, &charge)));
    }
    let etats = crate::etapes::les_deux_etats(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), mois)?;
    Ok(EtatDuMois { mois, etats, lectures })
}

/// L'ouverture, lue : les lectures de la page qui s'ouvre (`LECTURES_OUVERTURE`), telles quelles, et le mois a ouvrir.
fn lire_l_ouverture(o: &Options, ctx: &Contexte) -> R<EtatDeLOuverture> {
    let mut lectures = BTreeMap::new();
    for (route, charge) in LECTURES_OUVERTURE {
        let c: Charge = socle::forme::lire_texte(charge, "La charge d'une lecture de l'ouverture ne se lit pas.")?;
        lectures.insert(route.nom().to_string(), lecture(o, route, &c));
    }
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let (rappels, pour_demarrer) = crate::rappels::rappels_et_pour_demarrer(ctx, compagnie);
    for (route, rendu) in [(Route::Rappels, rappels), (Route::PourDemarrer, pour_demarrer)] {
        lectures.insert(route.nom().to_string(), socle::ecriture::json_en_ligne(&Reponse::de(route, rendu)));
    }
    let (ouvre, reponse) = match crate::etapes::le_mois_a_ouvrir(ctx, compagnie) {
        Ok((m, rendu)) => (Some(m), Reponse::de(Route::MoisAOuvrir, Ok(rendu))),
        Err(e) => (None, Reponse::de(Route::MoisAOuvrir, Err(e))),
    };
    lectures.insert(Route::MoisAOuvrir.nom().to_string(), socle::ecriture::json_en_ligne(&reponse));
    Ok(EtatDeLOuverture { ouvre, lectures })
}

/// LE TABLEAU DE L'ADMINISTRATEUR pour cette compagnie (`config/.tableau.json`) : le garde s'il porte l'empreinte
/// d'aujourd'hui de toute la compagnie, sinon refait.
fn tableau_juste(ctx: &Contexte) -> R<TableauCompagnie> {
    let f = socle::fichiers::TABLEAU_GARDE.dans(&ctx.racine);
    if f.is_file() {
        let empreinte = empreinte_de(&ctx.racine, ctx.aujourdhui);
        match socle::forme::lire_fichier::<TableauCompagnie>(&f, "Le tableau gardé de la compagnie ne se lit pas.") {
            Ok(t) if t.empreinte == empreinte => return Ok(t),
            Ok(_) => {}
            Err(m) => noter("le tableau gardé ne se lit pas, il se refait", &m),
        }
    }
    crate::gestes::administrateur::tableau_compagnie(ctx)
}

/// LE TABLEAU DE LA COMPAGNIE `racine` pour l'administrateur (la fenetre l'assemble, `administrateur::tableau_de`) : juste,
/// refait s'il ne l'est plus, dans une marche (il s'ecrit).
pub fn tableau(racine: &Path) -> R<TableauCompagnie> {
    crate::marche(|| {
        let _geste = socle::forme::geste();
        let o = Options::de_la_compagnie(racine);
        let ctx = crate::service::contexte_de_la_route(&o, Route::AdministrateurTableau)?;
        tableau_juste(&ctx)
    })
}

/// `etat-par-engagement`, `etat-du-mois`, `mois` et `demarrage`, branches sur l'enveloppe : les deux premiers lisent les
/// etats du mois (`etapes::les_deux_etats`), les deux autres font leurs lectures par les routes, d'ou `o`.
pub fn route(o: &Options, porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::EtatParEngagement => {
            let ChargeMois { mois } = charge.lire()?;
            let etats = crate::etapes::les_deux_etats(porte.ctx, &engagement::variables::variables_de_la_compagnie(&porte.ctx.lu), mois)?;
            let par: crate::etapes::EtatParEngagement = etats.par_engagement(&crate::envois_en_fond::EnvoisDuMois::de(&porte.ctx.racine, mois))?;
            en_json(par)
        }
        Route::EtatDuMois => {
            let ChargeMois { mois } = charge.lire()?;
            let etats = crate::etapes::les_deux_etats(porte.ctx, &engagement::variables::variables_de_la_compagnie(&porte.ctx.lu), mois)?;
            let dit: DuMois = du_mois(&porte.ctx.racine, &etats, crate::envois_en_fond::EnvoisDuMois::de(&porte.ctx.racine, mois))?;
            en_json(dit)
        }
        Route::Mois => {
            let ChargeMois { mois } = charge.lire()?;
            let etat = lire_le_mois(o, porte.ctx, mois)?;
            en_json(etat.ecran(&porte.ctx.racine)?)
        }
        Route::Demarrage => {
            let SansCharge {} = charge.lire()?;
            let jour = jour()?;
            let ouv = lire_l_ouverture(o, porte.ctx)?;
            let etat = lire_le_mois(o, porte.ctx, ouv.mois(&jour))?;
            let ecran = etat.ecran(&porte.ctx.racine)?;
            let a_cote = ACote::de(&porte.ctx.racine);
            let r = Demarrage { phrase: ecran.phrase.clone(), mois: etat.mois, aujourdhui: jour.iso(), lectures: ouv.a_la_page(), ecran, maj: a_cote.maj, signalements: a_cote.signalements };
            en_json(r)
        }
        autre => Err(route_inconnue(autre.nom())),
    }
}

/// Les mois dont les affiches se tiennent a jour apres un geste qui ecrit (`apres_l_ecriture`) : ceux que la saisie a
/// touches, et le mois du jour.
pub(crate) fn mois_suivis(racine: &Path) -> R<Vec<Mois>> {
    let courant = jour()?.mois_civil();
    let mut mois = engagement::stock::Stock::du_dossier(racine, &mur::catalogues(racine))?.mois_saisis(courant)?;
    mois.push(courant);
    mois.sort();
    mois.dedup();
    Ok(mois)
}
