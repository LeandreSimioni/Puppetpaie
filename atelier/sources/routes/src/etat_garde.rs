//! L'ECRAN D'UN MOIS ET CE QUE LA PAGE LIT EN S'OUVRANT, d'un coup, par les memes routes que la ligne de commande.
//!
//! L'ecran d'un mois (`mois`) porte TOUT ce que la page d'un mois lit : l'etat de chaque engagement
//! (`etat-par-engagement`), celui du mois (`etat-du-mois`), et les lectures que la page faisait une a une (`LECTURES` :
//! la saisie, les contrats en cours, les fins, les imprevus, l'apercu de la saisie enregistree). L'ouverture d'une
//! compagnie (`demarrage`) porte ce que la page lit en s'ouvrant et qui n'est pas l'ecran d'un mois
//! (`LECTURES_OUVERTURE` : la configuration et l'historique, le mois a ouvrir, les rappels, ce qui manque
//! pour demarrer, les conseils), avec l'ecran du mois a ouvrir.
//!
//! LIRE NE CALCULE RIEN : chaque geste qui ecrit refait ce qui en depend avant de rendre la main (les paies ecrites, les
//! affiches des cartes en saisie, `apres_l_ecriture`) ; une lecture montre ce qui est ecrit. Rien ne se garde donc a cote
//! des feuilles de la compagnie : la fenetre et la ligne de commande servent ces routes par le meme chemin
//! (`servir_la_route`), avec la meme reponse et le meme cout.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use droit::contexte::Contexte;
use socle::date::Jour;
use socle::echec::R;
use socle::mois::Mois;

use crate::catalogue::{Acte, Ecran, Fiche, Place, Route, ILLISIBLE, OPERATION};
use crate::enveloppe::{en_json, route_inconnue, Charge, Dite, Options, Phrase, Porte, Rendu, Reponse};
use crate::etapes::{Bilan, ChargeMois};
use crate::declaration::{charge, dit, legendes};

charge! {
    /// La charge de `etat-par-engagement` : le mois, et la carte qu'on ouvre, s'il n'en rend qu'une.
    #[derive(Debug)]
    struct ChargeEtatParEngagement {
        mois: Mois = legendes::MOIS,
        engagement: Option<engagement::stock::AdresseDeLaCarte> = dit("Carte ouverte", "l'adresse de la carte qu'on ouvre, telle que le moteur l'a rendue : la route ne rend que sa ligne, entière, avec ses gestes ; absente : chaque engagement du mois, un engagement validé qu'on ne modifie pas par sa seule ligne fermée"),
    }
}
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
        rend: "pieces : chaque pièce de l'écran du mois (cartes, contrats_en_cours, apercu, imprevus, dus, etats_des_engagements, etat_du_mois), avec la route et la charge qui la rendent ; lectures : la réponse de ces routes, une entrée par route (l'aperçu d'un mois sans paie n'y est pas : il se demande à sa route) ; pendant qu'une valeur d'une fiche attend d'être saisie de nouveau, chaque lecture répond ou refuse comme sa route, et le refus reste sur sa pièce",
        refus: &[ILLISIBLE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::Demarrage,
        geste: "Lire d'un coup ce que l'écran d'une compagnie montre en s'ouvrant.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "le mois à ouvrir et son écran, aujourdhui, les lectures de l'ouverture (etat, rappels…), signalements (le bouton « Un problème, une idée ? » : titre, survol, reponses_dit ; sa boîte se lit quand il se clique) ; pendant qu'une valeur d'une fiche attend d'être saisie de nouveau, chaque lecture répond ou refuse comme sa route, et le refus reste sur sa pièce",
        refus: &[ILLISIBLE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::PieceAvancee(Place::Paie),
    },
    Fiche {
        route: Route::EtatParEngagement,
        geste: "Lire l'état de chaque engagement du mois : ses carrés DPAE, Contrat, Documents.",
        charge: &ChargeEtatParEngagement::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "engagements (une ligne chacun ; un engagement validé qu'on ne modifie pas, sa ligne fermée, tout ce qu'elle montre : nom, pour_quoi (son spectacle, sinon la nature de son contrat), quand (ses jours du mois), paye_dit (ce qu'il paie), net_paye, bulletin_dit, chevrons (avant, apres : le mois voisin où son contrat commence ou se poursuit), ses carrés (chacun son nom, sa couleur, sa phrase au survol, ce qui lui reste), repris_dit, numero_dit, validee_dit ; des_fermees dit une fois ce qu'elles disent toutes : voir (ce que fait un clic, l'ouvrir), net_paye_dit, copier (le geste du « … », qui copie l'engagement pour un autre salarié ; sa charge prend en plus l'engagement de la ligne) ; avec engagement, la seule carte qu'on ouvre, ou un engagement en saisie ou modifié, sa ligne entière : en plus, ses carrés avec leur geste (celui des Documents ouvre la boîte de ses seuls documents, envoi-apercu sur son salarié) et leur lien (le geste qui ouvre sa boîte : pieces-parties ; celui des Documents, « Voir le bulletin » : apercu-du-bulletin), versions (sa phrase, et ouvrir : la lecture qui les montre, versions-du-contrat), valide_dit ; ses gestes viennent de la route saisie, ou d'ici avec engagement ou quand la ligne d'une carte fermée refuse : en brouillon retirer, et valider quand rien ne lui manque, validé retirer, imprevu (la porte des imprévus, qu'une carte en brouillon n'a pas : son libelle, et la charge que reçoit la boîte de chacun des choix de porte de la route imprevus, salarie et carte_numero), et dès qu'une case a changé annuler et modifier, à qui l'on ajoute les changements), non_actifs ; une ligne ouverte est une carte (sorte ecrite, engagement, validee, etats : sa ligne entière) ; avec engagement, phrase et carte seulement : la carte qu'on ouvre, la même que chaque geste d'une carte rend (sorte : retiree, neuve, ecrite ; ecrite : engagement, gestes, toujours, et etats, ou refus à leur place) ; l'écran ne la montre pas : refus) ; un envoi en fond de ce mois en cours se dit « en cours d'envoi » à la place des gestes de son étape",
        refus: &[ILLISIBLE, OPERATION],
        acte: Acte::Lit,
        phrase: 160,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::EmbauchesDuMois,
        geste: "Lire la boîte des DPAE du mois : chaque embauche et son choix.",
        charge: &ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "phrase, mois, et un écran qui s'ouvre en boîte : titre (et le mois), fermer ; encarts (ce qui est coché d'avance ou que tout est déclaré, l'heure et le test avant le réel) ; rangs, un par embauche (titre : son nom, son spectacle et sa date d'embauche ; dit : son contrat, et sa date d'embauche si elle a changé depuis sa DPAE ; pastille : où en est sa DPAE ; actions : ce qui en est parti et revenu, dpae-partie ; coche : quand sa DPAE peut partir, cle, cochee d'avance, part : ce qu'elle ajoute à la case engagements du geste) ; gestes : préparer la DPAE des embauches cochées (depot-apercu), quand une se coche",
        refus: &[ILLISIBLE, OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        // Le geste « Déclarer les embauches » des étapes du mois l'ouvre (`etapes::les_dpae`).
        ecran: Ecran::Boite(Place::Paie),
    },
    Fiche {
        route: Route::EtatDuMois,
        geste: "Lire les quatre étapes du mois : DPAE, Contrats, DSN, Documents.",
        charge: &ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "les groupes de chaque étape : état, compte, phrase, échéance, et le geste d'un clic (sa route, sa charge, puis, son libellé ; une étape d'où un envoi part en fond dit « en cours d'envoi » à la place de son geste) ; ou_en_est, le cadre sous le mois (titre, dernier : l'encart du dernier fait du mois et de ce qui en est revenu, dans son ton, prochaine : la prochaine étape et son échéance) ; envois (ce qui part en fond de ce mois : etat et phrase, en cours, parti, ou échoué et le geste qui le refait ; avertissements)",
        refus: &[ILLISIBLE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
];

/// Les lectures de l'ecran d'un mois qui ne sont pas les deux etats, chacune sur la charge `{"mois"}`. La page les
/// demandait une a une, chacune dans un processus ; elles sont faites ici, une fois, avec les memes routes, et rendues
/// telles quelles (resultat ou refus). Les arrets n'y sont pas : la page lit les imprevus du mois, chaque arret avec ses
/// obligations. La reprise du journal non plus : le releve et l'import la font d'eux-memes.
const LECTURES: [Route; 4] = [Route::Saisie, Route::ContratsEnCours, Route::FinsDeContrat, Route::Imprevus];


/// Ce que la page lit en s'ouvrant, hors de l'ecran d'un mois (`js/demarrage.js`) : la route et sa charge. Chacune est
/// rendue telle quelle (resultat ou refus), au format d'une reponse de la page. Le mois a ouvrir y est aussi, lu en sa
/// forme (`etapes::le_mois_a_ouvrir`). La boite des messages, qui est celle du poste et non de la compagnie
/// (`problemes::boite_de`), se lit a cote (`signalements_du_poste`) ; la mise a jour, par sa route (`maj-recherche`) ; la veille, qui
/// n'est que dans la fenetre, la page la lit par la fenetre (`js/veille.js`).
/// `rappels` et `pour-demarrer` y sont aussi, faites ensemble : la liste de « Pour démarrer » ne se calcule qu'une fois
/// (`rappels::rappels_et_pour_demarrer`).
const LECTURES_OUVERTURE: [(Route, &str); 2] = [
    (Route::Etat, "{}"),
    (Route::ConseilDuJour, r#"{"decalage": 0}"#),
];

/// Le jour du moteur : celui d'un `Contexte` (`aujourdhui`, que `date` ne regle pas).
fn jour() -> R<Jour> {
    droit::contexte::aujourdhui()
}

// ------------------------------------------------------------------------------------------------- l'ecran d'un mois

/// L'ECRAN D'UN MOIS, lu : ses deux etats en leur forme (`etat-par-engagement` et le bilan du mois : ce que disent le
/// coffre et les envois en cours s'y ajoute, `du_mois`), ou leur refus, et les autres lectures de l'ecran, ecrites.
struct EtatDuMois {
    mois: Mois,
    etats: R<crate::etapes::LesDeuxEtats>,
    /// Ce que chaque ligne fermee dit de sa paie, que l'apercu du mois a lu.
    paies_fermees: crate::mois::PaiesFermees,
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
    let bilan = etats.bilan(&envois)?;
    Ok(DuMois { bilan, mot_de_passe_pose: pose, envois: envois.dits })
}

/// LES ETAPES DE `mois` TELLES QU'`etat-du-mois` LES REND, ou son refus a leur place : ce que l'ecriture d'une carte
/// (`enregistrer-saisie`) rend avec elle, pour que la page les peigne sans relire le mois.
pub(crate) fn etapes_du_mois(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois) -> Reponse {
    let lu = crate::etapes::les_deux_etats(ctx, compagnie, mois).and_then(|etats| {
        let dit = du_mois(&ctx.racine, &etats, crate::envois_en_fond::EnvoisDuMois::de(&ctx.racine, mois))?;
        en_json(dit)
    });
    Reponse::de(Route::EtatDuMois, lu)
}

/// TOUT L'ECRAN D'UN MOIS, tel que la page le lit (`chargerMois`) : la phrase de ses etapes, le mois, ses pieces
/// (`pieces`, chacune la lecture qui la rend) et `lectures` (la reponse de ces lectures, une entree par route, au format
/// d'une reponse de la page).
#[derive(Serialize)]
struct EcranDuMois<'a> {
    phrase: Phrase,
    mois: Mois,
    pieces: Vec<PieceDuMois>,
    lectures: BTreeMap<&'static str, ALaPage<'a>>,
}

/// LES PIECES DE L'ECRAN D'UN MOIS, chacune son seul dessin : ses cartes (`saisie`), les contrats d'un mois passe a
/// reprendre, l'apercu de ses paies, ses imprevus, ce qui est du (les fins de contrat et les arrets), l'etat de chaque
/// engagement et celui du mois.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum SorteDePieceDuMois {
    Cartes,
    ContratsEnCours,
    Apercu,
    Imprevus,
    Dus,
    EtatsDesEngagements,
    EtatDuMois,
}

impl SorteDePieceDuMois {
    const TOUTES: [SorteDePieceDuMois; 7] = [
        SorteDePieceDuMois::Cartes,
        SorteDePieceDuMois::ContratsEnCours,
        SorteDePieceDuMois::Apercu,
        SorteDePieceDuMois::Imprevus,
        SorteDePieceDuMois::Dus,
        SorteDePieceDuMois::EtatsDesEngagements,
        SorteDePieceDuMois::EtatDuMois,
    ];

    /// La route qui rend la piece.
    fn route(self) -> Route {
        match self {
            SorteDePieceDuMois::Cartes => Route::Saisie,
            SorteDePieceDuMois::ContratsEnCours => Route::ContratsEnCours,
            SorteDePieceDuMois::Apercu => Route::Apercu,
            SorteDePieceDuMois::Imprevus => Route::Imprevus,
            SorteDePieceDuMois::Dus => Route::FinsDeContrat,
            SorteDePieceDuMois::EtatsDesEngagements => Route::EtatParEngagement,
            SorteDePieceDuMois::EtatDuMois => Route::EtatDuMois,
        }
    }
}

/// UNE PIECE DE L'ECRAN D'UN MOIS : sa sorte et la lecture qui la rend, sur le mois ; sa reponse est dans `lectures`,
/// sauf l'apercu d'un mois sans paie, que la page demande a sa route quand elle le montre.
#[derive(Debug, Clone, Serialize)]
struct PieceDuMois {
    piece: SorteDePieceDuMois,
    #[serde(flatten)]
    lecture: crate::ecran::LectureDUnePiece<ChargeMois>,
}

/// Les pieces de l'ecran de `mois`, dans l'ordre ou il les montre.
fn pieces_du_mois(mois: Mois) -> Vec<PieceDuMois> {
    SorteDePieceDuMois::TOUTES.iter().map(|p| PieceDuMois { piece: *p, lecture: crate::ecran::LectureDUnePiece { route: p.route(), charge: ChargeMois { mois } } }).collect()
}

impl Dite for EcranDuMois<'_> {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}


impl EtatDuMois {
    fn ecran(&self, racine: &Path) -> R<EcranDuMois<'_>> {
        let mut lectures: BTreeMap<&'static str, ALaPage> = self.lectures.iter().map(|(r, t)| (r.nom(), ALaPage::Ecrite(t))).collect();
        // Les envois du mois en cours, lus une fois pour les deux etats : la meme surcouche.
        // Leur refus (une valeur d'une fiche a saisir de nouveau) reste sur leurs deux pieces, et le mois le dit.
        let phrase = match &self.etats {
            Ok(etats) => {
                let envois = crate::envois_en_fond::EnvoisDuMois::de(racine, self.mois);
                lectures.insert(Route::EtatParEngagement.nom(), ALaPage::Faite(Reponse::de(Route::EtatParEngagement, etats.par_engagement(&envois, &self.paies_fermees, None).and_then(en_json))));
                lectures.insert(Route::EtatDuMois.nom(), ALaPage::Faite(Reponse::de(Route::EtatDuMois, du_mois(racine, etats, envois).and_then(en_json))));
                match etats.bilan_garde() {
                    Ok(b) => b.phrase().clone(),
                    Err(e) => socle::phrase!("{}", e.phrase),
                }
            }
            Err(e) => {
                for route in [Route::EtatParEngagement, Route::EtatDuMois] {
                    lectures.insert(route.nom(), ALaPage::Faite(Reponse::de(route, Err(e.clone()))));
                }
                socle::phrase!("{}", e.phrase)
            }
        };
        Ok(EcranDuMois { phrase, mois: self.mois, pieces: pieces_du_mois(self.mois), lectures })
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
/// moteur, les lectures de l'ouverture (`LECTURES_OUVERTURE`), et ce qui se lit a cote (`signalements_du_poste`). La mise
/// a jour n'y est pas : la page la lit par sa porte (`maj-recherche`).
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
    signalements: Reponse,
    /// Le rond de l'assistant ; aucun : il n'est pas connecte.
    #[serde(skip_serializing_if = "Option::is_none")]
    assistant: Option<crate::assistant::BoutonDeLAssistant>,
}

impl Dite for Demarrage<'_> {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// CE QUI SE LIT A COTE DE L'OUVERTURE : le bouton des signalements (`filet::BoutonDuFilet`), depuis la boite du poste.
fn signalements_du_poste(racine: &Path) -> Reponse {
    Reponse::de(Route::Signalements, crate::filet::bouton_du_filet(&compagnie::problemes::boite_de(racine)).and_then(en_json))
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

/// L'APERCU DU MOIS `mois` (`mois::apercu_du_mois`), et ce que ses lignes fermees disent de leur paie : il se calcule une
/// fois, pour sa piece et pour les lignes. Son refus ne ferme pas les lignes : elles se montrent sans montant.
fn apercu_et_paies_fermees(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois) -> R<(R<Rendu>, crate::mois::PaiesFermees)> {
    match crate::mois::apercu_du_mois(ctx, compagnie, mois) {
        Ok(mut a) => {
            let fermees = a.prendre_les_fermees();
            Ok((en_json(a), fermees))
        }
        Err(e) if e.vient_du_disque() => Err(e),
        Err(e) => Ok((Err(e), Vec::new())),
    }
}

/// L'ecran de `mois`, lu : ses deux etats (`etapes::les_deux_etats`) et ses lectures (`LECTURES`, puis l'apercu de la
/// saisie enregistree).
fn lire_le_mois(o: &Options, ctx: &Contexte, mois: Mois) -> R<EtatDuMois> {
    let charge = charge_du_mois(mois)?;
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let mut paies_fermees = Vec::new();
    let mut lectures: Vec<(Route, String)> = LECTURES.iter().map(|r| (*r, lecture(o, *r, &charge))).collect();
    // L'APERCU : ce que la page demande des qu'un mois s'affiche (`calculerApercu`), sur la saisie qu'elle vient de lire
    // (la meme charge : le mois), quand le mois a une saisie ; la page ne le redemande que quand on modifie la saisie.
    if engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_une_saisie(mois)? || !engagement::paies::versements_du_mois(&ctx.racine, mois)?.is_empty() {
        let (apercu, fermees) = apercu_et_paies_fermees(ctx, compagnie, mois)?;
        paies_fermees = fermees;
        lectures.push((Route::Apercu, socle::ecriture::json_en_ligne(&crate::repondre(o, Route::Apercu, apercu, envois::journal::ecritures_du_fil()))));
    }
    // Les deux etats se font ici : leur refus reste sur leurs pieces, le mois se lit. De meme quand le fichier des
    // engagements du mois ne se lit pas (`engagement::stock::Stock::fichiers_illisibles`) : la piece des cartes le dit ;
    // seul le disque arrete la lecture.
    let etats = match crate::etapes::les_deux_etats(ctx, compagnie, mois) {
        Err(e) if e.vient_du_disque() => return Err(e),
        autre => autre,
    };
    Ok(EtatDuMois { mois, etats, paies_fermees, lectures })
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

/// `etat-par-engagement`, `etat-du-mois`, `mois` et `demarrage`, branches sur l'enveloppe : les deux premiers lisent les
/// etats du mois (`etapes::les_deux_etats`), les deux autres font leurs lectures par les routes, d'ou `o`.
pub fn route(o: &Options, porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::EtatParEngagement => {
            let ChargeEtatParEngagement { mois, engagement } = charge.lire()?;
            match engagement {
                // La carte qu'on ouvre (`etapes::CarteRendue`), par la seule fonction qui la fait, celle que ses gestes
                // appellent.
                Some(id) => en_json(crate::etapes::une_carte(porte.ctx, mois, &id)?),
                None => {
                    let compagnie = engagement::variables::variables_de_la_compagnie(&porte.ctx.lu);
                    let etats = crate::etapes::les_deux_etats(porte.ctx, &compagnie, mois)?;
                    let (apercu, paies) = apercu_et_paies_fermees(porte.ctx, &compagnie, mois)?;
                    let par: crate::etapes::EtatParEngagement = etats.par_engagement(&crate::envois_en_fond::EnvoisDuMois::de(&porte.ctx.racine, mois), &paies, apercu.as_ref().err())?;
                    en_json(par)
                }
            }
        }
        Route::EmbauchesDuMois => {
            let ChargeMois { mois } = charge.lire()?;
            let etats = crate::etapes::les_deux_etats(porte.ctx, &engagement::variables::variables_de_la_compagnie(&porte.ctx.lu), mois)?;
            let boite:crate::etapes::EmbauchesDuMois = etats.embauches(&crate::envois_en_fond::EnvoisDuMois::de(&porte.ctx.racine, mois))?;
            en_json(boite)
        }
        Route::EtatDuMois => {
            let ChargeMois { mois } = charge.lire()?;
            let etats = crate::etapes::les_deux_etats(porte.ctx, &engagement::variables::variables_de_la_compagnie(&porte.ctx.lu), mois)?;
            let dit:DuMois = du_mois(&porte.ctx.racine, &etats, crate::envois_en_fond::EnvoisDuMois::de(&porte.ctx.racine, mois))?;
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
            let signalements = signalements_du_poste(&porte.ctx.racine);
            let r = Demarrage { phrase: ecran.phrase.clone(), mois: etat.mois, aujourdhui: jour.iso(), lectures: ouv.a_la_page(), ecran, signalements, assistant: crate::assistant::bouton(&porte.ctx.racine) };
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
