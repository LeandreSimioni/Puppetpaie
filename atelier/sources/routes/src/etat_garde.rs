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
        engagement: Option<engagement::stock::Identite> = dit("Carte ouverte", "l'identité de la carte qu'on ouvre : la route ne rend que sa ligne, entière, avec ses gestes ; absente : chaque engagement du mois, un engagement validé qu'on ne modifie pas par sa seule ligne fermée"),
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
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::Demarrage,
        geste: "Lire d'un coup ce que l'écran d'une compagnie montre en s'ouvrant.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "le mois à ouvrir et son écran, aujourdhui, les lectures de l'ouverture (etat, echeancier, rappels…), signalements (le bouton « Un problème, une idée ? » : titre, survol, reponses_dit ; sa boîte se lit quand il se clique) ; pendant qu'une valeur d'une fiche attend d'être saisie de nouveau, chaque lecture répond ou refuse comme sa route, et le refus reste sur sa pièce",
        refus: &[ILLISIBLE],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::PieceAvancee(Place::Paie),
    },
    Fiche {
        route: Route::EtatParEngagement,
        geste: "Lire l'état de chaque engagement du mois : ses carrés DPAE, Contrat, Documents.",
        charge: &ChargeEtatParEngagement::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "engagements (une ligne chacun ; un engagement validé qu'on ne modifie pas, sa ligne fermée, ce qu'elle montre : nom, pour_quoi (son spectacle, sinon la nature de son contrat), valide, ses carrés (chacun son nom, son état, sa couleur, sa phrase au survol, ce qui lui reste), repris_dit, numero_dit, validee_dit, voir (ce que fait un clic, l'ouvrir), copier (le geste du « … », qui le copie pour un autre salarié) ; avec engagement, la seule carte qu'on ouvre, ou un engagement en saisie ou modifié, sa ligne entière : en plus, ses carrés avec leur geste (celui des Documents ouvre la boîte de ses seuls documents, envoi-apercu sur son salarié) et leur lien (le geste qui ouvre sa boîte : pieces-parties ; celui des Documents, « Voir le bulletin » : apercu-du-bulletin), versions (sa phrase, et ouvrir : la lecture qui les montre, versions-du-contrat), valide_dit, gestes : ceux de sa carte ouverte, en brouillon retirer et valider, validé retirer, imprevu (la porte des imprévus, qu'une carte en brouillon n'a pas : son libelle, et la charge que reçoit la boîte de chacun des choix de porte de la route imprevus, salarie et carte_debut), et dès qu'une case a changé annuler et modifier, à qui l'on ajoute les changements), non_actifs ; une ligne ouverte est une carte (sorte ecrite, engagement, gestes, etats : sa ligne entière) ; avec engagement, phrase et carte seulement : la carte qu'on ouvre, la même que chaque geste d'une carte rend (sorte : retiree, neuve, ecrite ; ecrite : engagement, gestes, toujours, et etats, ou refus à leur place) ; l'écran ne la montre pas : refus) ; un envoi en fond de ce mois en cours se dit « en cours d'envoi » à la place des gestes de son étape",
        refus: &[ILLISIBLE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 160,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::EmbauchesDuMois,
        geste: "Lire la boîte des DPAE du mois : chaque embauche et son choix.",
        charge: &ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "phrase, mois, titre, note (ce qui est coché d'avance, ou que tout est déclaré), embauches (chacune nom, embauche_dit : son spectacle et sa date d'embauche, numero_dit, choix : s'il se coche, s'il est coché d'avance, grisé, son état et sa couleur, sa phrase, part : ce qu'il ajoute coché à la case engagements du geste d'envoi, parti : ce qui est parti pour sa DPAE et ce qui en est revenu, et date_changee : une date d'embauche changée depuis sa DPAE), heure quand quelque chose se coche, envoyer : le geste qui envoie les embauches cochées, rien, fermer ; une DPAE en fond en cours d'envoi se dit « en cours d'envoi » à la place de son choix",
        refus: &[ILLISIBLE, OPERATION],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        // Le geste « Déclarer les embauches » des étapes du mois l'ouvre en boîte (`etapes::les_dpae`).
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::EtatDuMois,
        geste: "Lire les quatre étapes du mois : DPAE, Contrats, DSN, Documents.",
        charge: &ChargeMois::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "les groupes de chaque étape : état, compte, phrase, échéance, et le geste d'un clic (sa route, sa charge, puis, son libellé ; une étape d'où un envoi part en fond dit « en cours d'envoi » à la place de son geste) ; ou_en_est, le cadre sous le mois (titre, dernier : l'encart du dernier fait du mois et de ce qui en est revenu, dans son ton, prochaine : la prochaine étape et son échéance) ; envois (ce qui part en fond de ce mois : etat et phrase, en cours, parti, ou échoué et le geste qui le refait ; avertissements)",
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

/// LES PIECES D'UN MOIS QU'UN GESTE CHANGE, rendues avec lui (`enveloppe::Reponse::avec_les_pieces_du_mois`) : son mois,
/// et chaque piece sous le nom de sa sorte (`SorteDePieceDuMois`), dans la reponse de la route qui la lit, telle
/// qu'elle la rendrait (`etat_du_mois` : les etapes ; `etats_des_engagements` : la ligne de chaque engagement, chacune
/// entiere, gestes compris : le geste a pu changer ceux de chaque carte, un envoi parti change son « Retirer »). Un
/// refus reste sur sa piece.
#[derive(Clone, Debug, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PiecesDuMois {
    mois: Mois,
    etat_du_mois: Reponse,
    etats_des_engagements: Reponse,
}

/// Les pieces du mois `mois` apres le geste `route` (`PiecesDuMois`), sur la compagnie telle qu'il l'a laissee : les
/// deux etats se font une fois, comme pour l'ecran du mois (`lire_le_mois`).
pub(crate) fn pieces_apres_le_geste(o: &Options, route: Route, mois: Mois) -> PiecesDuMois {
    let deux = crate::ouvrir(o, route, Some(mois)).and_then(|ctx| {
        let etats = crate::etapes::les_deux_etats(&ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), mois, crate::redire::preuve(&ctx)?)?;
        let envois = crate::envois_en_fond::EnvoisDuMois::de(&ctx.racine, mois);
        let par = Reponse::de(Route::EtatParEngagement, etats.par_engagement(&envois, true).and_then(en_json));
        let du = Reponse::de(Route::EtatDuMois, du_mois(&ctx.racine, &etats, envois).and_then(en_json));
        Ok((du, par))
    });
    let (etat_du_mois, etats_des_engagements) = match deux {
        Ok(d) => d,
        Err(e) => (Reponse::de(Route::EtatDuMois, Err(e.clone())), Reponse::de(Route::EtatParEngagement, Err(e))),
    };
    PiecesDuMois { mois, etat_du_mois, etats_des_engagements }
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
                lectures.insert(Route::EtatParEngagement.nom(), ALaPage::Faite(Reponse::de(Route::EtatParEngagement, etats.par_engagement(&envois, false).and_then(en_json))));
                lectures.insert(Route::EtatDuMois.nom(), ALaPage::Faite(Reponse::de(Route::EtatDuMois, du_mois(racine, etats, envois).and_then(en_json))));
                etats.bilan_garde().phrase().clone()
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
    // Les deux etats se font ici, sur la preuve que rien n'attend (`redire::preuve`) : pendant qu'une valeur attend,
    // leur refus reste sur leurs pieces, le mois se lit.
    let etats = match crate::redire::preuve(ctx) {
        Ok(rien_n_attend) => Ok(crate::etapes::les_deux_etats(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), mois, rien_n_attend)?),
        Err(e) => Err(e),
    };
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
    // Celles qui se font ici prennent la preuve que rien n'attend (`redire::preuve`) : sans elle, chacune rend son refus.
    let preuve = crate::redire::preuve(ctx);
    let (rappels, pour_demarrer) = match &preuve {
        Ok(rien_n_attend) => crate::rappels::rappels_et_pour_demarrer(ctx, compagnie, *rien_n_attend),
        Err(e) => (Err(e.clone()), Err(e.clone())),
    };
    for (route, rendu) in [(Route::Rappels, rappels), (Route::PourDemarrer, pour_demarrer)] {
        lectures.insert(route.nom().to_string(), socle::ecriture::json_en_ligne(&Reponse::de(route, rendu)));
    }
    let (ouvre, reponse) = match preuve.and_then(|rien_n_attend| crate::etapes::le_mois_a_ouvrir(ctx, compagnie, rien_n_attend)) {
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
                    let etats = crate::etapes::les_deux_etats(porte.ctx, &compagnie, mois, crate::redire::preuve(porte.ctx)?)?;
                    let par: crate::etapes::EtatParEngagement = etats.par_engagement(&crate::envois_en_fond::EnvoisDuMois::de(&porte.ctx.racine, mois), false)?;
                    en_json(par)
                }
            }
        }
        Route::EmbauchesDuMois => {
            let ChargeMois { mois } = charge.lire()?;
            let etats = crate::etapes::les_deux_etats(porte.ctx, &engagement::variables::variables_de_la_compagnie(&porte.ctx.lu), mois, crate::redire::preuve(porte.ctx)?)?;
            let boite:crate::etapes::EmbauchesDuMois = etats.embauches(&crate::envois_en_fond::EnvoisDuMois::de(&porte.ctx.racine, mois))?;
            en_json(boite)
        }
        Route::EtatDuMois => {
            let ChargeMois { mois } = charge.lire()?;
            let etats = crate::etapes::les_deux_etats(porte.ctx, &engagement::variables::variables_de_la_compagnie(&porte.ctx.lu), mois, crate::redire::preuve(porte.ctx)?)?;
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
            let r = Demarrage { phrase: ecran.phrase.clone(), mois: etat.mois, aujourdhui: jour.iso(), lectures: ouv.a_la_page(), ecran, signalements };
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
