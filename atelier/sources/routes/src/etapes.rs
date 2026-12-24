//! Les routes du mois : `etat-par-engagement`, `etat-du-mois`, `mois-a-ouvrir`, et les lectures
//! qu'elles partagent (`bilan_du_mois`, `fichiers_deposables`) : l'etat de chaque engagement (sa validation, sa DPAE,
//! son contrat, ses documents, la DSN du mois), l'etat du mois, et l'annule-et-remplace.
//!
//! UN PROCESSUS PAR ROUTE, ET CHAQUE FICHIER LU UNE FOIS : le journal des
//! depots, la saisie de chaque mois et le Contexte ne se relisent pas d'un
//! etat a l'autre. Les etats du journal sont ceux de `etats.rs`, appeles
//! directement sur les lignes deja lues.
//!
//! AUCUN CALCUL D'UN ENGAGEMENT. La saisie se charge sans calculer (`charger_saisie` : les engagements, le contrat qui
//! deborde, les numeros attribues en memoire).
//!
//! LES FORMES. Chaque charge est une structure lue une fois a l'entree (`Charge::lire`) ; chaque reponse, une
//! structure : l'etat d'un engagement (`Ligne`, dont la page lit `LigneDePage`), le bilan du mois (`Bilan`, ses `Etape`
//! et leurs `Groupe`), les carres d'un engagement (`Carre`), le geste d'un clic (`Action`). Ce que ce module lit d'un
//! autre domaine se lit tel qu'il est : le journal des envois (`envois::etats` : les DPAE, les signatures, les avenants,
//! les depots ; `envois::journal`), l'engagement ecrit et sa saisie (`engagement` : l'adresse de sa carte, la frise, l'objet brut),
//! la fiche d'un spectacle (son titre), le dossier d'un contrat signe ailleurs (`gestes::signature`), le journal des
//! ecritures (`compagnie::pieces_ecrites`) et un mois importe (`import::mois`).

use droit::fiche::{Lue as _, Nic};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::Serialize;

use engagement::calcul::Paie;
use droit::contexte::{Contexte, IdSalarie};
use droit::echeances::Echeance;
use droit::natures::NumeroDOrdre;
use crate::imprevus::RangDuGeste;
use socle::date::{Jour, PeriodeOuverte};
use socle::mois::{Graphie, Mois};
use socle::paris::{InstantOuJour, Moment};
use engagement;
use engagement::etats::{AFaire, ARefaire, EtatDesPapiers};
use engagement::numeros::NumeroContrat;
use envois::etats::{self, DOCUMENTS, DPAE, DSN, SIGNATURE};
use socle::echec::{Classe, R};
use socle::echec::erreur;
use socle::fichiers::{Empreinte, EmpreinteCourte, NomDeFichier};
use socle::echec::Echec;
use crate::catalogue::{Acte, Fiche};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::SansCharge;
use declarations::echeance_dsn::FenetreDeDepot;
use crate::declaration::{charge, legendes};
use socle::ecran::couleur_de_l_etat;
use crate::enveloppe::{Charge, Dite, Phrase, Porte, Rendu};
use crate::depots::{Designation, EmbaucheDesignee, Quoi};
use crate::gestes::signature::ContratSigneDit;

/// Ou ces routes se voient a l'ecran (une place par module).
const ECRAN: Ecran = Ecran::Piece(Place::Paie);

/// Les routes de ce module, et leurs fiches ; les deux etats d'un mois se servent avec l'ecran du mois (`etat_garde::ROUTES`).
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::MoisAOuvrir,
        geste: "Dire quel mois ouvrir : le plus ancien dont une étape reste à faire.",
        charge: &SansCharge::CHARGE,
        exemple: "{}",
        rend: "mois (celui à ouvrir), courant, reste (les étapes qui restent)",
        refus: &[crate::catalogue::ILLISIBLE],
        acte: Acte::Lit,
        phrase: 0,
        ecran: ECRAN,
    },
];

// ------------------------------------------------------------------ les charges

charge! {
    /// La charge des etats d'un mois (`etat-par-engagement`, `etat-du-mois`, `mois` : `etat_garde`) : le mois.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeMois {
        pub(crate) mois: Mois = legendes::MOIS,
    }
}

charge! {
    /// La charge d'une lecture d'un salarie pour un mois (`documents-partis`, `apercu-du-bulletin`) : le mois, et le
    /// salarie.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeDuSalarieDuMois {
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) salarie: IdSalarie = crate::declaration::dit("Salarié", "la clé du salarié"),
    }
}


// ------------------------------------------------------------------ les reponses

/// Une etape du mois, et le carre d'un engagement qui la porte : sa cle, celle du journal des envois (`envois::etats`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuelleEtape {
    Dpae,
    Signature,
    Dsn,
    Documents,
}

/// L'ACTE D'UN CARRE QUI A DES PIECES, dont s'ouvre la boite (`pieces-parties`) : la DPAE, ou le contrat parti a la
/// signature ; sa cle est celle du carre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub(crate) enum ActeDuCarre {
    #[serde(rename = "dpae")]
    Dpae,
    #[serde(rename = "contrat-signature")]
    Contrat,
}

impl socle::liste::ListeFermee for ActeDuCarre {
    const TOUTES: &'static [ActeDuCarre] = &[ActeDuCarre::Dpae, ActeDuCarre::Contrat];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(self.etape().nom())
    }
}

impl ActeDuCarre {
    /// L'etape du carre qui le porte.
    pub(crate) fn etape(self) -> QuelleEtape {
        match self {
            ActeDuCarre::Dpae => QuelleEtape::Dpae,
            ActeDuCarre::Contrat => QuelleEtape::Signature,
        }
    }
}

impl QuelleEtape {
    pub(crate) fn cle(self) -> &'static str {
        match self {
            QuelleEtape::Dpae => DPAE,
            QuelleEtape::Signature => SIGNATURE,
            QuelleEtape::Dsn => DSN,
            QuelleEtape::Documents => DOCUMENTS,
        }
    }

    fn nom(self) -> &'static str {
        match self {
            QuelleEtape::Dpae => "DPAE",
            QuelleEtape::Signature => "Contrats",
            QuelleEtape::Dsn => "DSN",
            QuelleEtape::Documents => "Documents",
        }
    }
}

impl Serialize for QuelleEtape {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.cle())
    }
}

/// L'etat d'une case, d'un carre, d'un choix : `fait` ; `a_venir` (son premier jour n'est pas venu), `a_faire` (dans les
/// temps), `en_retard` (a faire encore, sa date passee), `trop_tard` (elle ne se fait plus) ; `en_attente`, `refuse` ;
/// `rien` (un mois sans engagement), `information` (un mois importe). Sa couleur est celle de tout l'ecran (`couleur_de_l_etat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EtatCase {
    Fait,
    AVenir,
    AFaire,
    EnRetard,
    TropTard,
    EnAttente,
    Refuse,
    Rien,
    Information,
}

impl EtatCase {
    /// Il y a quelque chose a faire de notre cote : a faire, en retard, ou refuse.
    fn est_a_faire(self) -> bool {
        matches!(self, EtatCase::AFaire | EtatCase::EnRetard | EtatCase::Refuse)
    }

    /// Ce qui se fait encore apres son `echeance` : a faire jusqu'a son jour, en retard ensuite ; sans echeance, a faire.
    pub(crate) fn au_jour(echeance: Option<&Echeance>, aujourdhui: Jour) -> EtatCase {
        match echeance {
            Some(e) if e.jour() < aujourdhui => EtatCase::EnRetard,
            _ => EtatCase::AFaire,
        }
    }

    /// Ce qu'on attend jusqu'a son `echeance` (un contrat parti, qui revient signe) : en attente jusqu'a son jour, en
    /// retard ensuite.
    fn attendu(echeance: Option<&Echeance>, aujourdhui: Jour) -> EtatCase {
        match EtatCase::au_jour(echeance, aujourdhui) {
            EtatCase::EnRetard => EtatCase::EnRetard,
            _ => EtatCase::EnAttente,
        }
    }

    /// La DPAE a deposer d'une embauche : a venir avant son premier jour (`droit::echeances::dpae_au_plus_tot`), puis
    /// comme `au_jour`.
    fn de_la_dpae(echeances: Option<&Echeances>, aujourdhui: Jour) -> R<EtatCase> {
        Ok(match echeances {
            Some(e) if aujourdhui < droit::echeances::dpae_au_plus_tot(&e.dpae.jour())? => EtatCase::AVenir,
            e => EtatCase::au_jour(e.map(|e| &e.dpae), aujourdhui),
        })
    }

    /// L'etat que la couleur lit.
    pub(crate) fn a_l_ecran(self) -> socle::ecran::EtatDEcran {
        match self {
            EtatCase::Fait => socle::ecran::EtatDEcran::Fait,
            EtatCase::AFaire => socle::ecran::EtatDEcran::AFaire,
            EtatCase::EnRetard => socle::ecran::EtatDEcran::EnRetard,
            EtatCase::EnAttente => socle::ecran::EtatDEcran::EnAttente,
            EtatCase::Refuse => socle::ecran::EtatDEcran::Refuse,
            EtatCase::Rien => socle::ecran::EtatDEcran::Rien,
            EtatCase::Information | EtatCase::AVenir | EtatCase::TropTard => socle::ecran::EtatDEcran::Information,
        }
    }

    fn couleur(self) -> &'static str {
        couleur_de_l_etat(self.a_l_ecran())
    }
}

/// LE GESTE D'UN CLIC, en routes du catalogue, celles que l'ecran et le LLM appellent : la route qu'il ouvre (`route`,
/// un apercu le plus souvent), sa charge (`charge`, en sa forme), la route de l'acte qui suit, s'il y en a un (`puis`), et
/// ce que dit le bouton (`libelle`), et son rang dans son ecran (`rang`, `RangDuGeste` : la page en tire la forme du
/// bouton). Ce que la page en fait, la route le dit (`fait`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Action {
    route: Route,
    charge: ChargeDuGeste,
    fait: CeQueFaitLAction,
    puis: Option<Route>,
    libelle: String,
    rang: RangDuGeste,
    /// Ce que son bouton dit au survol ; aucun : rien.
    #[serde(skip_serializing_if = "Option::is_none")]
    titre: Option<&'static str>,
    /// La case de la carte ou il mene (`CaseDUneCarte`) ; aucune : il ouvre son ecran.
    #[serde(skip_serializing_if = "Option::is_none")]
    case: Option<CaseDUneCarte>,
}

/// CE QUE LA PAGE FAIT D'UNE ACTION (`fait`), dit par la route qui la rend : la page suit ce mot, elle ne lit pas le
/// nom de la route ; en ligne de commande, l'action se fait par sa route et sa charge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CeQueFaitLAction {
    /// Appeler sa route avec sa charge (son ecran s'ouvre en boite si sa fiche le dit), puis dire ce qu'elle rend.
    Appeler,
    /// Mener le curseur a la case de la carte ou elle mene (`case`).
    AllerALaCase,
    /// Aller au mois qu'elle nomme, l'ecran des engagements : rien de plus.
    AllerAuMois,
    /// Le bilan du mois, dans l'Historique.
    BilanDuMois,
    /// Le geste de cloture que l'Historique rend sur l'annee, dans sa boite.
    Cloture,
}

impl CeQueFaitLAction {
    /// Ce que fait une action sur la route `route`.
    const fn de(route: Route) -> CeQueFaitLAction {
        match route {
            Route::EtatDuMois => CeQueFaitLAction::AllerAuMois,
            Route::HistoriqueMois => CeQueFaitLAction::BilanDuMois,
            Route::Cloture => CeQueFaitLAction::Cloture,
            _ => CeQueFaitLAction::Appeler,
        }
    }
}

/// LA CASE OU MENE UN GESTE, dans la carte d'un contrat (la fin a qui il manque une case) : le mois de la carte, son
/// adresse dans l'ecran de ce mois, la cle de la case, et ce qui se dit quand la carte ne la montre pas. La page y mene le curseur ; en ligne de commande, la case se dit a
/// `enregistrer-saisie` sur cette carte.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseDUneCarte {
    pub(crate) mois: Mois,
    pub(crate) engagement: engagement::stock::AdresseDeLaCarte,
    pub(crate) champ: &'static str,
    pub(crate) dit: String,
}

/// LA CHARGE D'UN GESTE : celle de la route qu'il ouvre, en sa forme, telle que la route la lit.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDuGeste {
    Mois(ChargeMois),
    Depot(Designation),
    Signature(crate::contrats::ChargeApercuSignature),
    Recu(crate::contrats::ChargeRecu),
    Avenant(crate::contrats::ChargeAvenant),
    Pieces(crate::contrats::ChargePieces),
    Revenir(crate::contrats::ChargeRevenir),
    Versions(crate::contrats::ChargeVersions),
    DpaePartie(crate::historique_mois::ChargeDpaePartie),
    HistoriqueMois(crate::historique_mois::ChargeHistoriqueMois),
    SalarieDuMois(ChargeDuSalarieDuMois),
    FinContrat(crate::imprevus::ChargeFinContratSignaler),
    Arret(crate::imprevus::ChargeArretSignaler),
    ObligationDArret(ChargeObligationDArret),
    Connaissance(crate::obligations::ChargeConnaissance),
    Papiers(crate::imprevus::ChargeFinContratDocuments),
    Annee(ChargeAnnee),
    Faite(crate::rappels::ChargeFaite),
    Piece(crate::documents::ChargePiecePartie),
    Papier(crate::contrats::ChargePapier),
    Fichier(crate::depots::ChargeDuFichier),
    Documents(crate::documents::ChargeEnvoiApercu),
    Proposee(crate::mois::ChargeCarteProposee),
    Carte(crate::mois::ChargeCase),
    Valider(crate::engagement::ChargeValider),
    Modifier(crate::engagement::ChargeModifier),
    Annuler(crate::engagement::ChargeAnnuler),
    Retirer(crate::engagement::ChargeRetirer),
    Lu(crate::messages::ChargeMessageLu),
    Sans(crate::SansCharge),
}

/// La charge du geste d'une obligation d'un arret (`accident-declare`, `attestation-declare`) : le salarie et son dernier
/// jour travaille, qui designent l'arret.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChargeObligationDArret {
    pub(crate) salarie: IdSalarie,
    pub(crate) dernier_jour: socle::date::Jour,
}

/// La charge du geste d'une echeance de l'annee (`cloture`, `export-compta`) : l'annee.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChargeAnnee {
    pub(crate) annee: socle::mois::Annee,
}

macro_rules! charge_du_geste {
    ($($t:ty => $v:ident),* $(,)?) => {
        $(impl From<$t> for ChargeDuGeste {
            fn from(c: $t) -> ChargeDuGeste {
                ChargeDuGeste::$v(c)
            }
        })*
    };
}

charge_du_geste! {
    ChargeMois => Mois,
    Designation => Depot,
    crate::contrats::ChargeApercuSignature => Signature,
    crate::contrats::ChargeRecu => Recu,
    crate::contrats::ChargeAvenant => Avenant,
    crate::contrats::ChargePieces => Pieces,
    crate::contrats::ChargeRevenir => Revenir,
    crate::contrats::ChargeVersions => Versions,
    crate::historique_mois::ChargeDpaePartie => DpaePartie,
    crate::historique_mois::ChargeHistoriqueMois => HistoriqueMois,
    ChargeDuSalarieDuMois => SalarieDuMois,
    crate::imprevus::ChargeFinContratSignaler => FinContrat,
    crate::imprevus::ChargeArretSignaler => Arret,
    ChargeObligationDArret => ObligationDArret,
    crate::obligations::ChargeConnaissance => Connaissance,
    crate::imprevus::ChargeFinContratDocuments => Papiers,
    ChargeAnnee => Annee,
    crate::rappels::ChargeFaite => Faite,
    crate::documents::ChargePiecePartie => Piece,
    crate::contrats::ChargePapier => Papier,
    crate::depots::ChargeDuFichier => Fichier,
    crate::documents::ChargeEnvoiApercu => Documents,
    crate::mois::ChargeCarteProposee => Proposee,
    crate::mois::ChargeCase => Carte,
    crate::engagement::ChargeValider => Valider,
    crate::engagement::ChargeModifier => Modifier,
    crate::engagement::ChargeAnnuler => Annuler,
    crate::engagement::ChargeRetirer => Retirer,
}

/// L'`Action` de `route` sur `charge`, la charge de la route en sa forme.
pub(crate) fn action(route: Route, charge: impl Into<ChargeDuGeste>, puis: Option<Route>, libelle: String) -> Action {
    Action { route, charge: charge.into(), fait: CeQueFaitLAction::de(route), puis, libelle, rang: RangDuGeste::Second, titre: None, case: None }
}

impl Action {
    /// La meme, qui mene a la case `case` de la carte d'un contrat.
    pub(crate) fn vers(self, case: CaseDUneCarte) -> Action {
        Action { case: Some(case), fait: CeQueFaitLAction::AllerALaCase, ..self }
    }

    /// La meme, dite `libelle`.
    pub(crate) fn nommee(self, libelle: &str) -> Action {
        Action { libelle: libelle.to_string(), ..self }
    }

    /// La meme, le geste principal de son ecran (celui d'un rappel).
    pub(crate) fn principale(self) -> Action {
        Action { rang: RangDuGeste::Principal, ..self }
    }

    /// La meme, en bouton secondaire, a cote du geste principal (`RangDuGeste::Secondaire`).
    pub(crate) fn secondaire(self) -> Action {
        Action { rang: RangDuGeste::Secondaire, ..self }
    }

    /// La meme, au rang `rang` (un geste de la boite d'un carre).
    fn au_rang(self, rang: RangDuGeste) -> Action {
        Action { rang, ..self }
    }

    /// La meme, dite `libelle`, au rang `rang`.
    fn dite(self, libelle: &str, rang: RangDuGeste) -> Action {
        Action { libelle: libelle.to_string(), ..self.au_rang(rang) }
    }

    /// La meme, avec ce que son bouton dit au survol.
    fn expliquee(self, titre: &'static str) -> Action {
        Action { titre: Some(titre), ..self }
    }

    /// Envoie-t-elle quelque chose ? Sa route, ou celle qu'elle ouvre ensuite, engage (`envois_en_fond::part_en_fond`) ;
    /// l'Historique, une boite qui ne fait que montrer, n'envoient rien.
    fn envoie(&self) -> bool {
        crate::envois_en_fond::part_en_fond(self.route) || self.puis.is_some_and(crate::envois_en_fond::part_en_fond)
    }
}


/// Le compte d'une case : un nombre, ou ce qui est revenu sur ce qui est parti.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum Compte {
    Nombre(usize),
    Recus { recus: usize, partis: usize },
}

/// UN GROUPE D'UNE ETAPE, une case du panneau : son etat, son compte, ce qu'elle ecrit (`compte_texte` en gras : « 2 »,
/// « 1/2 », « Lyon », ou rien ; `quoi` : « à déposer », « reçu »), sa phrase entiere (`phrase_du_groupe`), son echeance,
/// le geste qu'ouvre un clic, les colonnes qu'elle couvre, sa couleur, et si elle se dessine coupee (une attente : la
/// moitie faite, la moitie qui attend le retour). Un envoi de son etape en vol prend son geste (`Groupe::pendant_les_envois`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Groupe {
    pub(crate) etat: EtatCase,
    compte: Option<Compte>,
    compte_texte: String,
    quoi: String,
    phrase: Option<String>,
    echeance: Option<Echeance>,
    action: Option<Action>,
    colonnes: Vec<String>,
    couleur: &'static str,
    coupee: bool,
}

impl Groupe {
    /// Un groupe : son etat, son compte, ce qu'il ecrit, son echeance et son geste ; sa phrase, les deux joints.
    fn de(etat: EtatCase, compte: Option<Compte>, compte_texte: String, quoi: String, echeance: Option<Echeance>, action: Option<Action>) -> Groupe {
        let phrase = if compte_texte.is_empty() { quoi.clone() } else { format!("{} {}", compte_texte, quoi) };
        Groupe {
            etat,
            compte,
            compte_texte,
            quoi,
            phrase: Some(phrase),
            echeance,
            action,
            colonnes: Vec::new(),
            couleur: etat.couleur(),
            coupee: etat == EtatCase::EnAttente,
        }
    }

    /// Ce qui est fait : le nom de l'etape et la coche, rien d'autre.
    fn fait() -> Groupe {
        Groupe { phrase: None, ..Groupe::de(EtatCase::Fait, None, String::new(), String::new(), None, None) }
    }

    /// Un mois sans aucun engagement : l'etape n'a rien a faire, elle n'est pas faite pour autant. Elle se dit en gris.
    fn rien_ce_mois(colonnes: Vec<String>) -> Groupe {
        Groupe { colonnes, ..Groupe::de(EtatCase::Rien, None, String::new(), "rien ce mois-ci".into(), None, None) }
    }

    fn sous(mut self, colonnes: &[String]) -> Groupe {
        self.colonnes = colonnes.to_vec();
        self
    }

    /// UN ENVOI DE SON ETAPE EN VOL CE MOIS (`envois`) : le geste du groupe couvre l'etape entiere (la boite du mois, ou
    /// tout ce qui reste se coche d'abord), et le refaire attendrait cet envoi puis renverrait ce qui en est parti ; le
    /// groupe dit donc « 1 contrat en cours d'envoi… » a la place de son geste, en entier, quoi que l'envoi emporte. Un
    /// geste qui n'envoie rien (l'Historique) reste. Rend ce qui part (« 1 contrat ») quand l'envoi a pris le geste.
    fn pendant_les_envois(&mut self, cle: QuelleEtape, envois: &crate::envois_en_fond::EnvoisDuMois) -> Option<String> {
        if self.etat == EtatCase::Fait || !self.action.as_ref().is_some_and(Action::envoie) {
            return None;
        }
        let quoi = envois.de_l_etape(cle)?;
        let en_cours = crate::envois_en_fond::phrase_en_cours(&quoi);
        let colonnes = std::mem::take(&mut self.colonnes);
        *self = Groupe { colonnes, ..Groupe::de(EtatCase::EnAttente, None, String::new(), en_cours, self.echeance.clone(), None) };
        Some(quoi)
    }
}

/// UNE ETAPE DU MOIS : sa cle, son nom, ses groupes, et si elle est la suivante (la premiere qui a quelque chose a faire
/// de notre cote). Un mois importe dit sa phrase (`import::mois::etapes`) ; les documents nomment ce qui part.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Etape {
    pub(crate) cle: QuelleEtape,
    nom: &'static str,
    pub(crate) groupes: Vec<Groupe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    phrase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    suivante: bool,
}

impl Etape {
    fn de(cle: QuelleEtape, groupes: Vec<Groupe>) -> Etape {
        Etape { cle, nom: cle.nom(), groupes, phrase: None, detail: None, suivante: false }
    }
}

/// LE BILAN DU MOIS (`bilan_du_mois`), ce que rend `etat-du-mois` : sa phrase, ses colonnes (G d'abord), ses etapes.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Bilan {
    mois: Mois,
    phrase: Phrase,
    colonnes: Vec<String>,
    pub(crate) etapes: Vec<Etape>,
    /// Le cadre sous le mois : son dernier fait et sa prochaine etape (`OuEnEstLeMois`).
    ou_en_est: OuEnEstLeMois,
}

/// OU EN EST LE MOIS, le cadre que la page pose sous lui : son titre, le dernier fait du mois tel que l'Historique le dit
/// (la derniere ligne du journal de ce mois, son acte et ce qui en est revenu : `historique_mois::fait_du_journal`), et
/// la prochaine etape, telle que la colonne des etapes la montre (la premiere case a faire
/// de l'etape suivante, sinon la premiere qui attend : `phrase_du_groupe`). Lu de l'etat du mois, jamais de la page : il
/// est juste apres reouverture, et le meme en ligne de commande. Ce qui part en fond s'y ajoute a la lecture
/// (`etat_garde::DuMois::envois`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct OuEnEstLeMois {
    titre: String,
    /// Le dernier fait, dans le ton de ce qui en est revenu (`historique_mois::fait_du_journal`).
    #[serde(skip_serializing_if = "Option::is_none")]
    dernier: Option<crate::Encart>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prochaine: Option<String>,
    /// La case d'ou vient `prochaine` (son etape, son rang) : un envoi en cours qui prend son geste dit la prochaine
    /// etape a sa place (`Bilan::pendant_les_envois`).
    #[serde(skip)]
    prochaine_de: Option<(QuelleEtape, usize)>,
}

impl OuEnEstLeMois {
    /// Le cadre de `mois` : `lignes`, le journal (`envois::journal::lu`), et ses etapes deja faites.
    fn de(ctx: &Contexte, mois: Mois, lignes: &[envois::journal::Ligne], etapes: &[Etape]) -> OuEnEstLeMois {
        let du_mois: Vec<&envois::journal::Ligne> = envois::journal::filtrer(lignes, None, Some(mois), None).collect();
        // Le plus recent ; a la meme heure, le reel devant son test (l'ordre de l'Historique).
        let dernier = du_mois.iter().max_by(|a, b| (a.quand(), a.mode()).cmp(&(b.quand(), b.mode()))).map(|l| crate::historique_mois::fait_du_journal(ctx, l));
        let groupes = || etapes.iter().flat_map(|e| e.groupes.iter().enumerate().map(move |(i, g)| (e, i, g)));
        let a_faire = groupes().find(|(e, _, g)| e.suivante && g.etat.est_a_faire()).and_then(|(e, i, g)| g.phrase.clone().map(|p| ((e.cle, i), p)));
        let attend = groupes().find(|(_, _, g)| matches!(g.etat, EtatCase::EnAttente | EtatCase::AVenir)).and_then(|(e, i, g)| g.phrase.clone().map(|p| ((e.cle, i), p)));
        let (prochaine, prochaine_de) = match (a_faire, attend) {
            (Some((e, p)), _) => (Some(format!("Prochaine étape — {}.", p)), Some(e)),
            (None, Some((e, p))) => (Some(format!("En attente — {}.", p)), Some(e)),
            (None, None) => (None, None),
        };
        OuEnEstLeMois { titre: format!("Où en est {}", mois.libelle(Graphie::Accentuee)), dernier, prochaine, prochaine_de }
    }
}

/// `mois-a-ouvrir` : le mois a ouvrir, celui du jour, et les etapes qui restent au premier.
#[derive(Debug, Serialize)]
struct MoisAOuvrir {
    phrase: Phrase,
    mois: Mois,
    courant: Mois,
    reste: Vec<QuelleEtape>,
}

/// `etat-par-engagement` : la phrase du mois, les lignes que la page lit (`LigneLue` : ce que dit chacune est dans ses
/// carres et ses versions), et les engagements non actifs du mois.
#[derive(Debug, Serialize)]
pub(crate) struct EtatParEngagement<'a> {
    phrase: Phrase,
    mois: Mois,
    /// Ce que dit chaque ligne fermee, une fois pour toutes : ce que fait son clic , le nom de son montant au
    /// survol, et le geste de son « … », auquel la page ajoute l'`engagement` de la ligne. Aucune ligne fermee, aucun.
    #[serde(skip_serializing_if = "Option::is_none")]
    des_fermees: Option<DesFermees>,
    engagements: Vec<LigneLue<'a>>,
    #[serde(skip_serializing_if = "<[NonActif]>::is_empty")]
    non_actifs: &'a [NonActif],
}

/// CE QUE TOUTES LES LIGNES FERMEES DU MOIS DISENT DE MEME (`EtatParEngagement::des_fermees`).
#[derive(Debug, Serialize)]
struct DesFermees {
    voir: &'static str,
    net_paye_dit: &'static str,
    /// Copier l'engagement pour un autre salarie (`copier-engagement`, puis `enregistrer-saisie`).
    copier: GesteDesFermees,
}

/// UN GESTE DE CHAQUE LIGNE FERMEE : sa route, son mois, son libelle et la route qui l'acheve ; sa charge est ce mois et
/// l'`engagement` de la ligne.
#[derive(Debug, Serialize)]
struct GesteDesFermees {
    route: Route,
    charge: ChargeMois,
    puis: Route,
    libelle: &'static str,
}

impl DesFermees {
    fn du(mois: Mois) -> DesFermees {
        DesFermees {
            voir: "Voir l'engagement",
            net_paye_dit: super::mois::NET_PAYE,
            copier: GesteDesFermees { route: Route::CopierEngagement, charge: ChargeMois { mois }, puis: Route::EnregistrerSaisie, libelle: "Copier l'engagement" },
        }
    }
}

impl Dite for EtatParEngagement<'_> {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Bilan {
    /// La phrase du bilan, celle de l'ecran du mois.
    pub(crate) fn phrase(&self) -> &Phrase {
        &self.phrase
    }

    /// DES ENVOIS DE CE MOIS SONT EN COURS (`envois_en_fond`, la fenetre) : chaque case d'une etape dont un envoi est en
    /// vol dit « 1 contrat en cours d'envoi… » a la place de son geste, et la prochaine etape aussi quand c'est elle
    /// (`Groupe::pendant_les_envois`). Un second clic ne refait pas partir ce qui part.
    fn pendant_les_envois(&mut self, envois: &crate::envois_en_fond::EnvoisDuMois) {
        for e in self.etapes.iter_mut() {
            let cle = e.cle;
            for (i, g) in e.groupes.iter_mut().enumerate() {
                let Some(quoi) = g.pendant_les_envois(cle, envois) else { continue };
                if self.ou_en_est.prochaine_de == Some((cle, i)) {
                    self.ou_en_est.prochaine = Some(format!("En cours d'envoi — {}.", quoi));
                }
            }
        }
    }
}

/// Un engagement non actif du mois (`non_actifs`).
#[derive(Debug, Serialize)]
struct NonActif {
    salarie: Option<IdSalarie>,
    nom: Option<String>,
    numero: Option<NumeroContrat>,
    contrat: PeriodeOuverte,
    non_actif: String,
    non_actif_dit: String,
    /// Le mot que sa carte porte (`non_actif_dit` en dit le jour).
    mot: &'static str,
    dit: String,
    a_faire: Vec<String>,
}

// ------------------------------------------------------------ les groupes

/// Les quatre etapes du mois, dans l'ordre de l'habitude (aucun texte n'impose d'ordre).
const ORDRE: [QuelleEtape; 4] = [QuelleEtape::Dpae, QuelleEtape::Signature, QuelleEtape::Dsn, QuelleEtape::Documents];

/// L'echeance d'un depot de DSN : avant l'instant `limite` (midi du jour de l'echeance ; minuit qui finit sa veille pour
/// un annule-et-remplace), d'apres `source`.
fn echeance_dsn(limite: Moment, source: &str) -> Echeance {
    Echeance { quand: InstantOuJour::Instant(limite), mots: droit::echeances::Tournure::AvantLe, source: source.into() }
}

/// Faire signer les contrats du mois : l'apercu, puis la demande. `salaries` : ceux dont les contrats se cochent d'abord
/// (le detail d'un engagement) ; aucun, tous ceux a envoyer. `signee` : la signature de l'employeur est posee
/// (`contrats::signature_posee`) ; sans elle, rien ne part se faire signer, et le libelle dit ce qui est a faire.
fn faire_signer(mois: Mois, salaries: Option<Vec<IdSalarie>>, signee: bool) -> Action {
    let libelle = if signee { "Demander la signature…" } else { SIGNATURE_A_POSER };
    action(Route::SignatureApercu, crate::contrats::ChargeApercuSignature { mois, salaries }, Some(Route::DemanderSignature), libelle.into())
}

/// Le geste qui fait signer, sans signature de l'employeur posee : ce qui est a faire d'abord ; sa boite dit ou la poser
/// et offre d'imprimer.
const SIGNATURE_A_POSER: &str = "Signature de l'employeur à poser…";

/// LES GESTES QUI REFONT UN ENVOI PARTI EN FOND QUI N'EST PAS ALLE AU BOUT (`envois_en_fond::EnvoiQuiPart`) : la boite d'ou
/// il est parti, rouverte ; ce qui n'est pas parti y est encore a faire partir.
pub(crate) fn refaire_la_signature(mois: Mois) -> Action {
    action(Route::SignatureApercu, crate::contrats::ChargeApercuSignature { mois, salaries: None }, Some(Route::DemanderSignature), REFAIRE_L_ENVOI.into())
}

/// Les documents du mois, rouverts pour un envoi qui n'est pas alle au bout.
pub(crate) fn refaire_les_documents(mois: Mois) -> Action {
    envoyer_documents(mois, None, REFAIRE_L_ENVOI.into())
}

/// Le depot designe, rouvert pour un depot qui n'est pas alle au bout.
pub(crate) fn refaire_le_depot(d: Designation) -> Action {
    action(Route::DepotApercu, d, Some(Route::Deposer), "Refaire le dépôt…".into())
}

const REFAIRE_L_ENVOI: &str = "Refaire l'envoi…";

/// La boite des contrats du mois, vue depuis une case qui n'a rien a faire partir : ce qui est parti, recu ou a relancer.
fn contrats_du_mois(mois: Mois, libelle: &str) -> Action {
    action(Route::SignatureApercu, crate::contrats::ChargeApercuSignature { mois, salaries: None }, Some(Route::ContratRecu), libelle.into())
}

/// Les documents du mois (d'un salarie, depuis le carre de sa carte) : l'apercu, puis l'envoi.
fn envoyer_documents(mois: Mois, salarie: Option<IdSalarie>, libelle: String) -> Action {
    action(Route::EnvoiApercu, crate::documents::ChargeEnvoiApercu { mois, salarie }, Some(Route::EnvoyerDocuments), libelle)
}

/// Ce que les retours du mois ont dit (le bilan d'un refus).
fn historique(mois: Mois) -> Action {
    action(Route::HistoriqueMois, crate::historique_mois::ChargeHistoriqueMois::des_envois(mois), None, "Voir le bilan…".into())
}

/// LA BOITE DES DPAE DU MOIS (`embauches-du-mois`) : les embauches, chacune ce qui en est parti ou si elle se coche,
/// et le geste qui ecrit la DPAE des cochees (`dpae_envoyer`), que le depot suit. La meme pour qui la clique et pour qui
/// lit la route : aucune DPAE ne s'ecrit sans qu'on ait choisi ses embauches.
pub(crate) fn les_dpae(mois: Mois, libelle: &str) -> Action {
    action(Route::EmbauchesDuMois, ChargeMois { mois }, Some(Route::Deposer), libelle.into())
}

/// Les DPAE du mois a ecrire : leur boite, ou l'on choisit les embauches.
fn declarer_embauches(mois: Mois) -> Action {
    les_dpae(mois, "Envoyer les DPAE…")
}

/// La boite des DPAE du mois, vue depuis une case qui n'a rien a declarer : ce qui est parti, et ce qui en est revenu.
fn voir_les_dpae(mois: Mois) -> Action {
    les_dpae(mois, "Voir les DPAE…")
}

/// Ce qui est parti pour la DSN du mois, et ce qui en est revenu.
fn voir_les_dsn(mois: Mois) -> Action {
    action(Route::DsnPartie, ChargeMois { mois }, None, "Voir les DSN…".into())
}

/// La DSN du mois a ecrire, ou a reecrire : l'apercu du depot (qui l'ecrit), puis le depot, test ou reel, que la
/// personne choisit dans sa boite : l'ouvrir ne fait rien partir.
pub(crate) fn deposer_dsn(mois: Mois, nic: Option<&Nic>, libelle: String) -> Action {
    let mut charge = Designation::du_mois(Quoi::Dsn, mois);
    charge.etablissement = nic.cloned();
    action(Route::DepotApercu, charge, Some(Route::Deposer), libelle)
}

/// Le geste d'un carre Contrat en attente : noter revenu signe (`recu`) le contrat de l'engagement `p`, ou l'avenant
/// `avenant` (son numero) ; la route `contrat-recu` rend la phrase qui le dit. Rien pour un
/// engagement qui ne dit pas encore son salarie ou son premier jour.
fn noter_recu(p: &Vue, mois: Mois, libelle: &str, avenant: Option<engagement::numeros::NumeroDAvenant>, recu: bool) -> Option<Action> {
    let charge = crate::contrats::ChargeRecu::un(mois, crate::contrats::PapierVise { salarie: p.salarie.clone()?, debut: p.bornes?.debut(), numero: p.numero.clone(), avenant }, recu);
    Some(action(Route::ContratRecu, charge, None, libelle.into()))
}

/// L'avenant du contrat de l'engagement `p` : l'apercu, puis sa demande de signature. Rien pour un engagement qui ne
/// dit pas encore son salarie ou son premier jour.
fn avenant(p: &Vue, mois: Mois) -> Option<Action> {
    let charge = crate::contrats::ChargeAvenant { salarie: p.salarie.clone()?, debut: p.bornes?.debut(), numero: p.numero.clone(), mois: Some(mois) };
    Some(action(Route::AvenantApercu, charge, Some(Route::DemanderSignature), "Avenant…".into()))
}

/// Une etape qui n'a rien a faire ici pour les engagements de sa case (un contrat commence avant le logiciel) : faite, et
/// elle dit pourquoi (`quoi`).
fn rien_ici(quoi: &str) -> Groupe {
    Groupe::de(EtatCase::Fait, None, String::new(), quoi.into(), None, None)
}

/// `n` engagements auxquels il manque un fait (`A_COMPLETER`) : ce qui reste a faire, sans geste ; la carte
/// de chacun dit ce qui lui manque.
fn a_completer(n: usize) -> Groupe {
    Groupe::de(EtatCase::AFaire, Some(Compte::Nombre(n)), n.to_string(), "à compléter".into(), None, None)
}

/// `n` engagements complets pas encore valides (`A_VALIDER`) : ce qui reste a faire, sans geste ; la carte de
/// chacun porte « Valider l'engagement ».
fn a_valider(n: usize) -> Groupe {
    Groupe::de(EtatCase::AFaire, Some(Compte::Nombre(n)), n.to_string(), "à valider".into(), None, None)
}

/// Marque `suivante` la premiere etape qui a quelque chose a faire de notre cote (`EtatCase::est_a_faire`), et donne a chaque
/// groupe sa phrase entiere (`phrase_du_groupe`).
fn suivante(mut etapes: Vec<Etape>) -> Vec<Etape> {
    let i = etapes.iter().position(|e| e.groupes.iter().any(|x| x.etat.est_a_faire()));
    for (j, e) in etapes.iter_mut().enumerate() {
        e.suivante = Some(j) == i;
        let nom = e.nom;
        for g in &mut e.groupes {
            g.phrase = phrase_du_groupe(nom, g);
        }
    }
    etapes
}

/// LA PHRASE D'UNE CASE, entiere, telle qu'on la lit hors de la case (la ligne de commande ; au survol, quand la case n'ecrit pas le nom de l'etape) : l'etape, ce
/// qu'elle ecrit et son echeance (« DPAE : 2 à déposer, avant le 19/01/2026 »). Une etape qui n'a rien a faire dans un
/// mois sans engagement n'en a pas : la phrase du mois le dit une fois (`bilan_du_mois`).
fn phrase_du_groupe(nom: &str, g: &Groupe) -> Option<String> {
    if g.etat == EtatCase::Rien {
        return None;
    }
    let ecrit = [g.compte_texte.as_str(), g.quoi.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let ecrit = if ecrit.is_empty() && g.etat == EtatCase::Fait { "fait".to_string() } else { ecrit };
    match g.echeance.as_ref().map(Echeance::texte).filter(|t| !t.is_empty()) {
        Some(t) => Some(format!("{} : {}, {}", nom, ecrit, t)),
        None => Some(format!("{} : {}", nom, ecrit)),
    }
}

/// LA PHRASE DU MOIS : ce qu'en disent ses cases, l'une apres l'autre (`phrase_du_groupe`) ; un mois sans engagement le
/// dit une fois en tete (`tete`), sans redire ses etapes qui n'ont rien a faire.
fn phrase_du_mois(tete: Option<String>, etapes: &[Etape]) -> Phrase {
    let cases = etapes.iter().flat_map(|e| &e.groupes).filter_map(|g| g.phrase.clone());
    let morceaux: Vec<String> = tete.into_iter().chain(cases).collect();
    socle::phrase!("{}.", morceaux.join(". "))
}

// ------------------------------------------------------------ les colonnes
//
// Les cases des quatre lignes s'alignent sur les memes colonnes. G, la grande, porte ce qui est le plus avance ; une
// colonne de cote s'ouvre par vague de ce qui est en cours (des embauches nouvelles, un contrat qui change, un
// etablissement dont la DSN diverge), et une vague qui en est au meme point que G y rentre : on ne separe que le temps
// d'un changement. Chaque ligne fond les colonnes voisines qui en sont au meme point en une seule case.

/// Ou en est un engagement, ligne par ligne. Une ligne qui ne le concerne pas (la DPAE d'un contrat qui a commence un
/// mois d'avant, la signature d'un salarie au mois) est faite pour lui. `dsn` : la classe de son etablissement
/// (`groupes_dsn`) ; aucune pour une carte qui ne nomme pas encore son salarie, dans une compagnie de plusieurs
/// etablissements, ni pour une carte qui ne se lit pas (leur DSN est a completer).
/// CE QU'UNE LIGNE DIT D'UN ENGAGEMENT QUI N'EST PAS VALIDE : il lui manque un fait (`ACompleter`), il est complet et
/// personne ne l'a encore valide (`AValider` : rien ne part d'un engagement en saisie, `routes/depots.rs`,
/// `routes/documents.rs`), ou la ligne n'a rien a faire pour lui.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Attente {
    ACompleter,
    AValider,
    Aucune,
}

/// OU EN EST LE DEPOT D'UNE DECLARATION ECRITE (`chemin_de_depot`) : la paie a change depuis son ecriture (la DSN se
/// refait), ou l'etat de son test (`envois::etats::EtatDuTest`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EtapeDuDepot {
    PaieChangee,
    Test(etats::EtatDuTest),
}

/// Le point d'un engagement sur la ligne DPAE. `RienADeclarer` : un contrat commence avant le logiciel, ou une nature sans DPAE (un stage). `AuPremierMois` :
/// un contrat en cours depuis un mois d'avant (son premier mois) dont la DPAE n'est pas partie ; elle se depose avec son
/// premier mois (`embauche_due`), ou elle est a faire : la case de ce mois-ci ne la dit ni faite, ni a faire une seconde
/// fois. `RefuseeEn` : un contrat en cours depuis un mois d'avant dont la DPAE est revenue refusee ; le mois dit est
/// celui de sa ligne du journal, ou l'historique la range : la case de ce mois-ci le dit, sans alarme, et ouvre
/// l'historique de ce mois-la, ou elle se voit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PointDpae {
    Fait,
    AFaire,
    AuPremierMois(Mois),
    Refuse,
    RefuseeEn(Mois),
    ACompleter,
    AValider,
    RienADeclarer,
}

/// Le point d'un engagement sur la ligne Contrats. `RienASigner` : un contrat commence avant le logiciel, ou signe
/// ailleurs. `Inconnu` : ce qui est parti ne se compare pas a l'engagement (`AFaire::Inconnu`), dit sur ce contrat seul.
/// `AuPremierMois` : un contrat en cours depuis un mois d'avant (son premier mois) qui n'est pas encore parti ; il se fait
/// signer avec son premier mois, ou il est a envoyer : la case de ce mois-ci ne le dit ni signe, ni a envoyer une seconde
/// fois.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PointContrat {
    Fait,
    AEnvoyer,
    AuPremierMois(Mois),
    ARefaire,
    Inconnu,
    EnAttente,
    ACompleter,
    AValider,
    RienASigner,
}

/// Le point d'un engagement sur la ligne Documents. `PasEncore` : les documents de son salarie attendent
/// (`EtatDocuments::attente`) : rien ne part encore, seul « Voir les documents… » s'offre.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PointDocuments {
    Fait,
    AEnvoyer,
    ARenvoyer,
    /// Partis sans l'AER, que France Travail a rendue depuis : elle seule reste (`documents::papiers_restants`).
    AerAEnvoyer,
    /// Partis sans d'autres de ses papiers, laisses de cote (`documents::papiers_restants`).
    ResteAEnvoyer,
    PasEncore,
    ACompleter,
    AValider,
}

impl PointDpae {
    fn attente(self) -> Attente {
        match self {
            PointDpae::ACompleter => Attente::ACompleter,
            PointDpae::AValider => Attente::AValider,
            PointDpae::Fait | PointDpae::AFaire | PointDpae::AuPremierMois(_) | PointDpae::Refuse | PointDpae::RefuseeEn(_) | PointDpae::RienADeclarer => Attente::Aucune,
        }
    }
}

impl PointContrat {
    fn attente(self) -> Attente {
        match self {
            PointContrat::ACompleter => Attente::ACompleter,
            PointContrat::AValider => Attente::AValider,
            PointContrat::Fait | PointContrat::AEnvoyer | PointContrat::AuPremierMois(_) | PointContrat::ARefaire | PointContrat::Inconnu | PointContrat::EnAttente | PointContrat::RienASigner => Attente::Aucune,
        }
    }
}

impl PointDocuments {
    fn attente(self) -> Attente {
        match self {
            PointDocuments::ACompleter => Attente::ACompleter,
            PointDocuments::AValider => Attente::AValider,
            PointDocuments::Fait | PointDocuments::AEnvoyer | PointDocuments::ARenvoyer | PointDocuments::AerAEnvoyer | PointDocuments::ResteAEnvoyer | PointDocuments::PasEncore => Attente::Aucune,
        }
    }
}

#[derive(Clone, Copy)]
struct Point {
    dpae: PointDpae,
    contrat: PointContrat,
    documents: PointDocuments,
    dsn: Option<usize>,
}

impl Point {
    /// CELUI D'UNE CARTE QUI NE SE LIT PAS (`LigneRefusee`) : ce qui est parti d'elle est fait, le reste attend qu'elle soit
    /// corrigee, et elle seule ; son etablissement ne se lit pas non plus. Un versement de rappels n'a ni DPAE ni contrat.
    fn refusee(r: &LigneRefusee, mois: Mois, stock: &engagement::stock::Stock, departs: &engagement::departs::Departs) -> Point {
        use engagement::departs::Envoi;
        let (mut dpae, mut contrat, mut documents) = (PointDpae::ACompleter, PointContrat::ACompleter, PointDocuments::ACompleter);
        match r {
            LigneRefusee::Versement { .. } => (dpae, contrat) = (PointDpae::RienADeclarer, PointContrat::RienASigner),
            LigneRefusee::Engagement(c) => {
                let carte = c.objet.carte();
                if let (Some(cle), Some(numero)) = (&carte.salarie, &carte.numero) {
                    if dpae_partie(departs, cle, numero) {
                        dpae = PointDpae::Fait;
                    }
                    if departs.papiers(cle, numero).iter().any(|p| p.avenant.is_none()) {
                        contrat = PointContrat::Fait;
                    }
                    if departs.de(cle, numero).iter().any(|d| d.envoi == Envoi::Documents && d.mois == Some(mois) && d.par.is_none()) {
                        documents = PointDocuments::Fait;
                    }
                }
                if engagement::debut_brut(&c.objet.brut).is_some_and(|d| stock.commence_avant_le_logiciel(d, mois)) {
                    (dpae, contrat) = (PointDpae::RienADeclarer, PointContrat::RienASigner);
                }
            }
        }
        Point { dpae, contrat, documents, dsn: None }
    }

    fn de(p: &Vue, dsn: Option<usize>) -> R<Point> {
        let debut = p.contrat.debut();
        // UN CONTRAT COMMENCE AVANT LE LOGICIEL (`engagement::stock::Stock::commence_avant_le_logiciel`) : sa DPAE et son contrat
        // se sont faits ailleurs ; ici, rien a declarer ni a signer.
        let anterieur = p.contrat.anterieur();
        let sans_dpae = anterieur || p.contrat.sans_dpae();
        // Une DPAE et un contrat deja partis sont faits : ce qui manque ensuite a la carte ne les defait pas. Un contrat en
        // cours depuis un mois d'avant n'a les siens faits que s'ils sont partis : l'engagement se valide en entier, de
        // n'importe lequel de ses mois.
        let dpae_partie = p.etats.dpae.fait.is_some() && !p.etats.dpae.refusee;
        // UNE DPAE D'UN MOIS D'AVANT REVENUE REFUSEE n'est pas « pas encore déposée » : elle est refusee, au mois que porte
        // sa ligne du journal, celui ou l'historique la range (`RefuseeEn`), et non au mois civil de son depot. Toute
        // ligne de DPAE porte son mois (`envois::depot_acte`) ; une qui ne le porterait pas ne se range dans aucun
        // historique, et se lit comme une DPAE pas encore partie.
        let refusee_en = match (debut, p.etats.dpae.au_journal) {
            (DebutDansLeMois::Avant, Some(m)) if p.etats.dpae.refusee => Some(m),
            _ => None,
        };
        let contrat_parti = p.etats.signature.parti();
        // CE QUI EST DEJA PARTI D'UN ENGAGEMENT QUI N'EST PAS VALIDE (a completer, ou a valider) se lit de meme dans les
        // deux : une DPAE et un contrat partis sont faits, une DPAE d'un mois d'avant refusee le dit.
        let dpae_deja_partie = match refusee_en {
            Some(m) => Some(PointDpae::RefuseeEn(m)),
            None if dpae_partie => Some(PointDpae::Fait),
            None => None,
        };
        // UN ENGAGEMENT A COMPLETER (`ligne_a_completer`) : ce qui n'est pas parti de lui attend qu'il soit complet. Il
        // reste a faire, pour qu'on ne l'oublie pas.
        if p.a_completer.is_some() {
            return Ok(Point {
                dpae: match (debut, dpae_deja_partie) {
                    _ if sans_dpae => PointDpae::RienADeclarer,
                    (_, Some(partie)) => partie,
                    (DebutDansLeMois::CeMois | DebutDansLeMois::Avant, None) => PointDpae::ACompleter,
                },
                contrat: match debut {
                    _ if anterieur => PointContrat::RienASigner,
                    _ if contrat_parti => PointContrat::Fait,
                    DebutDansLeMois::CeMois | DebutDansLeMois::Avant if p.contrat.ecrit() => PointContrat::ACompleter,
                    DebutDansLeMois::CeMois | DebutDansLeMois::Avant => PointContrat::Fait,
                },
                documents: PointDocuments::ACompleter,
                dsn,
            });
        }
        // UN ENGAGEMENT EN SAISIE, complet : rien ne part de lui tant qu'il n'est pas valide ; chaque ligne qui
        // l'attend le dit.
        let ecrit = p.contrat.ecrit();
        let ailleurs = p.contrat.ailleurs();
        if !p.valide() {
            return Ok(Point {
                dpae: match (debut, dpae_deja_partie) {
                    _ if sans_dpae => PointDpae::RienADeclarer,
                    (_, Some(partie)) => partie,
                    (DebutDansLeMois::CeMois | DebutDansLeMois::Avant, None) => PointDpae::AValider,
                },
                contrat: match debut {
                    _ if anterieur || ailleurs => PointContrat::RienASigner,
                    _ if contrat_parti => PointContrat::Fait,
                    DebutDansLeMois::CeMois | DebutDansLeMois::Avant if ecrit => PointContrat::AValider,
                    DebutDansLeMois::CeMois | DebutDansLeMois::Avant => PointContrat::Fait,
                },
                documents: PointDocuments::AValider,
                dsn,
            });
        }
        // Un engagement valide dit son premier mois : celui ou se depose sa DPAE, ou se fait signer son contrat.
        let premier = || p.contrat.premier_mois().ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un engagement validé ne dit pas son premier mois.")));
        // LA DPAE A DEPOSER est celle que dit la liste des DPAE a faire (`Moteur::embauches_a_declarer`, `a_declarer`).
        let d = &p.etats.dpae;
        let dpae = match debut {
            _ if sans_dpae => PointDpae::RienADeclarer,
            DebutDansLeMois::Avant if dpae_partie => PointDpae::Fait,
            DebutDansLeMois::Avant => match refusee_en {
                Some(m) => PointDpae::RefuseeEn(m),
                None => PointDpae::AuPremierMois(premier()?),
            },
            DebutDansLeMois::CeMois if d.refusee => PointDpae::Refuse,
            DebutDansLeMois::CeMois if d.a_declarer => PointDpae::AFaire,
            DebutDansLeMois::CeMois => PointDpae::Fait,
        };
        let s = &p.etats.signature;
        // Le contrat se fait signer au mois de l'embauche ; un avenant, a chaque mois du contrat : tant qu'il n'est pas
        // revenu signe, chacun de ses mois le dit.
        // Un contrat signe hors du logiciel ne se fait pas signer ici, ses avenants si.
        let contrat = match debut {
            // CE QUI NE SE COMPARE PAS se dit comme tel, a chaque mois du contrat, ni fait ni en attente.
            _ if !anterieur && (ecrit || ailleurs) && s.inconnu.is_some() => PointContrat::Inconnu,
            DebutDansLeMois::Avant if (ecrit || ailleurs) && s.caduc => PointContrat::ARefaire,
            DebutDansLeMois::CeMois if ailleurs && s.caduc => PointContrat::ARefaire,
            DebutDansLeMois::Avant if (ecrit || ailleurs) && s.avenant_attendu() => PointContrat::EnAttente,
            DebutDansLeMois::CeMois if ailleurs && s.avenant_attendu() => PointContrat::EnAttente,
            _ if anterieur || ailleurs => PointContrat::RienASigner,
            DebutDansLeMois::Avant if ecrit && !contrat_parti => PointContrat::AuPremierMois(premier()?),
            DebutDansLeMois::Avant if ecrit && s.attend.is_some() => PointContrat::EnAttente,
            DebutDansLeMois::Avant => PointContrat::Fait,
            DebutDansLeMois::CeMois if !ecrit => PointContrat::Fait,
            DebutDansLeMois::CeMois if !s.parti() => PointContrat::AEnvoyer,
            DebutDansLeMois::CeMois if s.caduc => PointContrat::ARefaire,
            DebutDansLeMois::CeMois if s.attend.is_some() => PointContrat::EnAttente,
            DebutDansLeMois::CeMois => PointContrat::Fait,
        };
        let o = &p.etats.documents;
        // Avant le dernier jour travaille du mois, rien ne part : ni les documents, ni ceux qui se renvoient.
        let documents = if o.attente.is_some() && (o.caduc || !o.restent.is_empty() || !o.parti()) {
            PointDocuments::PasEncore
        } else if o.caduc {
            PointDocuments::ARenvoyer
        } else if o.restent == [crate::documents::PapierDuMois::Aer] {
            PointDocuments::AerAEnvoyer
        } else if !o.restent.is_empty() {
            PointDocuments::ResteAEnvoyer
        } else if o.parti() {
            PointDocuments::Fait
        } else {
            PointDocuments::AEnvoyer
        };
        Ok(Point { dpae, contrat, documents, dsn })
    }

    /// Sa vague : ce qui reste a faire de notre cote. Une DPAE partie l'est, revenue refusee ou non ; un contrat parti
    /// l'est, signe ou non (`None`). Ce qui reste d'un premier mois d'avant ne fait pas vague avec ce qui reste de ce
    /// mois-ci, ni avec celui d'un autre premier mois : une case ne mele pas deux mois.
    fn vague(&self) -> (Option<PointDpae>, Option<PointContrat>, PointDocuments, Option<usize>) {
        let contrat = matches!(self.contrat, PointContrat::AEnvoyer | PointContrat::AuPremierMois(_) | PointContrat::ARefaire).then_some(self.contrat);
        let dpae = matches!(self.dpae, PointDpae::AFaire | PointDpae::AuPremierMois(_)).then_some(self.dpae);
        (dpae, contrat, self.documents, self.dsn)
    }

    /// Combien de ses lignes sont faites de notre cote : l'ordre des colonnes, la plus avancee en G.
    fn avance(&self, dsn_fait: &[bool]) -> usize {
        [
            !matches!(self.dpae, PointDpae::AFaire | PointDpae::AuPremierMois(_) | PointDpae::ACompleter | PointDpae::AValider),
            matches!(self.contrat, PointContrat::Fait | PointContrat::EnAttente | PointContrat::RienASigner),
            self.documents == PointDocuments::Fait,
            self.dsn.is_some_and(|k| dsn_fait.get(k) == Some(&true)),
        ]
            .iter()
            .filter(|x| **x)
            .count()
    }
}

/// Une colonne : son nom, la classe DSN de ses etablissements, et ses engagements (rangs dans `etat_par_engagement`).
struct Colonne {
    nom: String,
    dsn: Option<usize>,
    membres: Vec<usize>,
}

/// LES COLONNES DU MOIS. Les engagements d'une meme vague font une colonne ; la plus avancee est G. Une DPAE revenue
/// refusee ne reste pas dans G, qui dit ce qui est fait : elle sort a cote. Un etablissement sans engagement du mois
/// dont la DSN diverge a sa colonne. `dsn_fait` : par classe DSN (`groupes_dsn`, une au moins), si elle est faite.
fn colonnes(points: &[Point], dsn_fait: &[bool]) -> Vec<Colonne> {
    let mut vagues: Vec<((Option<PointDpae>, Option<PointContrat>, PointDocuments, Option<usize>), Vec<usize>)> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        match vagues.iter_mut().find(|(v, _)| *v == p.vague()) {
            Some((_, m)) => m.push(i),
            None => vagues.push((p.vague(), vec![i])),
        }
    }
    let mut cols: Vec<(Option<usize>, Vec<usize>)> = vagues.into_iter().map(|(v, m)| (v.3, m)).collect();
    cols.sort_by_key(|(_, m)| std::cmp::Reverse(points[m[0]].avance(dsn_fait)));
    if let Some((dsn, g)) = cols.first_mut() {
        let (refusees, reste): (Vec<usize>, Vec<usize>) = g.iter().partition(|i| matches!(points[**i].dpae, PointDpae::Refuse | PointDpae::RefuseeEn(_)));
        if !refusees.is_empty() && !reste.is_empty() {
            let dsn = *dsn;
            *g = reste;
            cols.insert(1, (dsn, refusees));
        }
    }
    for c in 0..dsn_fait.len() {
        if !cols.iter().any(|(d, _)| *d == Some(c)) {
            cols.push((Some(c), Vec::new()));
        }
    }
    const COTE: &str = "ABCDEFHIJKLMNOPQRSTUVWXYZ";
    cols.into_iter()
        .enumerate()
        .map(|(k, (dsn, membres))| {
            let nom = match k {
                0 => "G".to_string(),
                k => match COTE.chars().nth(k - 1) {
                    Some(c) => c.to_string(),
                    None => format!("C{}", k),
                },
            };
            Colonne { nom, dsn, membres }
        })
        .collect()
}

/// Une ligne en cases : les colonnes voisines au meme point (`point`) se fondent. Chaque case : son point, ses
/// engagements, ses colonnes, et la classe DSN de sa premiere colonne.
fn cases_de_la_ligne<P: PartialEq>(cols: &[Colonne], point: impl Fn(&Colonne) -> P) -> Vec<(P, Vec<usize>, Vec<String>, Option<usize>)> {
    let mut out: Vec<(P, Vec<usize>, Vec<String>, Option<usize>)> = Vec::new();
    for c in cols {
        let p = point(c);
        match out.last_mut() {
            Some((q, m, n, _)) if *q == p => {
                m.extend(&c.membres);
                n.push(c.nom.clone());
            }
            _ => out.push((p, c.membres.clone(), vec![c.nom.clone()], c.dsn)),
        }
    }
    out
}

/// Le point d'une colonne sur une ligne : le premier etat de `ordre` qu'un de ses engagements porte ; sinon le point que
/// tous ses engagements partagent (rien a faire ici pour chacun) ; sinon, ses engagements ne partageant rien qui reste a
/// faire, ou la colonne n'en ayant aucun, `fait`.
fn point_de<P: Copy + PartialEq>(c: &Colonne, points: &[Point], ligne: fn(&Point) -> P, ordre: &[P], fait: P) -> P {
    if let Some(o) = ordre.iter().find(|o| c.membres.iter().any(|i| ligne(&points[*i]) == **o)) {
        return *o;
    }
    let mut tous = c.membres.iter().map(|i| ligne(&points[*i]));
    match tous.next() {
        Some(p) if tous.all(|q| q == p) => p,
        Some(_) | None => fait,
    }
}

// ------------------------------------------------------------ petits outils

/// Le nom d'un etablissement dans une case : sa commune (celle de la fiche Employeur pour le principal), sinon son NIC.
fn nom_de_l_etablissement(ent: &droit::fiche::ChampsEntreprise, nic: &Nic) -> String {
    let commune = if Some(nic) == ent.nic_principal() {
        ent.commune_affichage.remplie().or(ent.commune.portee()).map(|c| c.trim().to_string())
    } else {
        ent.secondaires().into_iter().find(|e| e.nic.dite() == Some(nic)).and_then(|e| e.commune_affichage.remplie().or(e.commune.portee()).map(|c| c.trim().to_string()))
    };
    match commune {
        Some(c) => c,
        None => format!("NIC {}", nic),
    }
}

/// Ce qu'ecrit une case (`etat`), et ce qu'un test refuse en a dit, s'il en a dit quelque chose.
fn avec_refus(etat: &str, refus: Option<String>) -> String {
    match refus {
        Some(r) => format!("{} · {}", etat, r),
        None => etat.to_string(),
    }
}

fn plur(k: usize, un: &'static str, des: &'static str) -> &'static str {
    if k <= 1 {
        un
    } else {
        des
    }
}

/// Un refus du chargement d'une saisie. Les refus que l'ecran ne tient pas
/// pour un defaut du logiciel -- le spectacle pas encore choisi, les jours ou
/// les heures pas encore saisis (`SaisieIncomplete`, leur liste est
/// `engagement::saisie_incomplete`) -- gardent leur classe ; tout autre est
/// celui du moteur.
pub(crate) fn classer_saisie(e: Echec) -> Echec {
    let incomplete = engagement::saisie_incomplete(&e);
    Echec { classe: if incomplete { Some(Classe::SaisieIncomplete) } else { None }, ..e }
}

/// LES PAPIERS QUI ATTENDENT UNE REPONSE, dans toute la compagnie : pour chaque contrat dont un papier est parti, ce que
/// sa seule decision en dit (`EtatDesPapiers::demandes`). La releve de la boite et la boite qui repond d'une compagnie
/// fictive ne cherchent que ceux-la (`envois::etats::signatures_attendues`). Un engagement qui ne se lit pas ne ferme
/// que son contrat : la phrase le dit (le second terme) ; seul le disque qui refuse remonte.
pub(crate) fn papiers_qui_attendent(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, departs: &engagement::departs::Departs) -> R<(envois::etats::PapiersQuiAttendent, Vec<String>)> {
    let mut out = envois::etats::PapiersQuiAttendent::new();
    let mut incidents = Vec::new();
    for (cle, numero) in departs.engagements() {
        // Un contrat dont aucun papier ne peut attendre n'a rien a relever : sa decision ne se calcule pas. Signe hors du
        // logiciel ou non, c'est elle qui le lit ; ici, seuls les papiers partis comptent.
        if engagement::etats::papier_qui_peut_attendre(departs.papiers(cle, numero), false).is_none() {
            continue;
        }
        let etat = socle::echec::ou_son_refus(engagement::etats::valide_du_contrat(ctx, cle, numero).and_then(|v| v.map(|v| engagement::etats::etat_des_papiers(ctx, compagnie, &v, departs)).transpose()))?;
        match etat {
            Ok(Some(etat)) => out.extend(etat.demandes.into_iter().map(|p| (p.ligne, cle.clone(), numero.clone(), p.avenant))),
            Ok(None) => {}
            Err(e) => incidents.push(format!("{} (contrat n° {}) : {}", ctx.nomme(cle), numero, e.phrase)),
        }
    }
    Ok((out, incidents))
}

/// Ce qui est a refaire pour l'engagement `e` : le present compare a la version sur laquelle chaque envoi est parti
/// (`engagement::etats::a_refaire`) ; rien pour un engagement en saisie.
pub(crate) fn a_refaire_de(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, e: &engagement::etats::Etat, departs: &engagement::departs::Departs) -> R<Vec<ARefaire>> {
    // Les papiers du contrat se lisent a part, dans leur seule decision (`papiers_de`).
    let pas_le_contrat = |s: engagement::departs::Envoi| s != engagement::departs::Envoi::Contrat;
    Ok(e.valide().map(|v| engagement::etats::a_refaire_parmi(ctx, compagnie, v, departs, &pas_le_contrat)).transpose()?.into_iter().flatten().collect())
}

/// L'etat des papiers a signer de l'engagement `e` (`engagement::etats::etat_des_papiers`) ; aucun pour un engagement en
/// saisie : rien n'en est parti.
pub(crate) fn papiers_de(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, e: &engagement::etats::Etat, departs: &engagement::departs::Departs) -> R<Option<EtatDesPapiers>> {
    e.valide().map(|v| engagement::etats::etat_des_papiers(ctx, compagnie, v, departs)).transpose()
}

/// L'etat des papiers a signer des contrats de `mois` (`papiers_de`) : `(cle du salarie, numero)` -> leur seule decision,
/// ou le refus qui la tient, dit sur ce contrat seul ; seul le disque qui refuse remonte.
pub(crate) fn etats_des_papiers(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois) -> R<HashMap<(droit::contexte::IdSalarie, engagement::numeros::NumeroContrat), Result<EtatDesPapiers, Echec>>> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let mut out = HashMap::new();
    for e in &engagement::etats::tels_qu_ecrits(ctx, mois, &departs)? {
        let b = &*e.objet().brut;
        let (Some(cle), Some(numero)) = (&b.saisie.carte.salarie, &b.saisie.carte.numero) else { continue };
        match socle::echec::ou_son_refus(papiers_de(ctx, compagnie, e, &departs))? {
            Ok(Some(etat)) => {
                out.insert((cle.clone(), numero.clone()), Ok(etat));
            }
            Ok(None) => {}
            Err(refus) => {
                out.insert((cle.clone(), numero.clone()), Err(refus));
            }
        }
    }
    Ok(out)
}

/// La date d'embauche que la DPAE partie a declaree, quand elle n'est plus celle de l'engagement (`ARefaire::Dpae`).
pub(crate) fn debut_declare(refaire: &[ARefaire]) -> Option<Jour> {
    refaire.iter().find_map(|a| match a {
        ARefaire::Dpae { debut_declare, .. } => *debut_declare,
        _ => None,
    })
}

/// L'etablissement (NIC) dont releve l'engagement `e` : celui de la fiche de son salarie, ou celui que l'engagement dit
/// (`etablissement`) ; aucun pour une carte qui ne nomme pas encore son salarie. Une fiche qui manque, un etablissement
/// qui ne se rattache pas, se refusent.
pub(crate) fn nic_de_l_engagement(ctx: &Contexte, e: &engagement::etats::Etat) -> R<Option<Nic>> {
    nic_de_l_engagement_ecrit(ctx, &e.objet().brut)
}

/// `nic_de_l_engagement`, sur l'engagement tel qu'il est ecrit.
pub(crate) fn nic_de_l_engagement_ecrit(ctx: &Contexte, brut: &engagement::stock::Ecrit) -> R<Option<Nic>> {
    let Some(cle) = brut.saisie.carte.salarie.as_ref() else { return Ok(None) };
    // L'etablissement seul se lit ici : le metier n'y compte pas.
    let mut fiche = droit::fiche::SalarieDuContrat::sans_carte(ctx.fiche_de(cle)?);
    if let Some(n) = &brut.saisie.carte.etablissement {
        fiche.etablissement = Some(n.clone());
    }
    Ok(Some(droit::bareme::etablissement_de(&ctx.entreprise, &fiche)?))
}

/// La DSN de `mois` est-elle a refaire ? Une DSN est celle d'un etablissement (`derniere` : sa ligne du journal, son NIC
/// en `detail.etablissement`, le principal s'il est tu) : seuls comptent les engagements qui en relevent
/// (`nic_de_l_engagement`). La paie de l'un d'eux a change depuis la version sur laquelle elle est partie
/// (`refaire` : `Moteur::a_refaire_du_mois`), ou ils ne sont plus ceux qu'elle a emportes (`versions`) : un engagement ajoute, ou retire.
pub(crate) fn dsn_a_refaire(ctx: &Contexte, mois: Mois, derniere: &envois::journal::Ligne, etats: &[engagement::etats::Etat], refaire: &mut dyn FnMut(&engagement::etats::Etat) -> R<Rc<Vec<ARefaire>>>) -> R<bool> {
    // Une ligne qui ne dit pas ce qu'elle a emporte ne se compare a rien.
    Ok(derniere.versions().map(|emportes| emportes_a_refaire(ctx, mois, derniere, emportes, etats, refaire)).transpose()?.is_some_and(|oui| oui))
}

fn emportes_a_refaire(
    ctx: &Contexte,
    mois: Mois,
    derniere: &envois::journal::Ligne,
    emportes: &[envois::journal::Version],
    etats: &[engagement::etats::Etat],
    refaire: &mut dyn FnMut(&engagement::etats::Etat) -> R<Rc<Vec<ARefaire>>>,
) -> R<bool> {
    let nic = match derniere.etablissement() {
        Some(n) => n.clone(),
        None => ctx.entreprise.nic.exigee(&ctx.entreprise, droit::fiche::CaseEntreprise::Siret)?.clone(),
    };
    let mut siens: Vec<&engagement::etats::Etat> = Vec::new();
    for e in etats {
        if nic_de_l_engagement(ctx, e)?.as_ref() == Some(&nic) {
            siens.push(e);
        }
    }
    for e in &siens {
        if refaire(e)?.iter().any(|a| matches!(a, ARefaire::Dsn { mois: m, .. } if *m == mois)) {
            return Ok(true);
        }
    }
    // Les corrections de mois passes que la ligne porte ne sont pas des engagements de ce mois.
    let mut emportes: Vec<(&IdSalarie, &NumeroContrat)> = emportes.iter().filter(|v| v.mois.is_none()).map(|v| (&v.salarie, &v.numero)).collect();
    let mut presents: Vec<(&IdSalarie, &NumeroContrat)> = siens
        .iter()
        .filter(|e| e.valide().is_some())
        .filter_map(|e| {
            let b = &*e.objet().brut;
            Some((b.saisie.carte.salarie.as_ref()?, b.saisie.carte.numero.as_ref()?))
        })
        .collect();
    emportes.sort();
    presents.sort();
    Ok(emportes != presents)
}

/// L'ORDRE DES FICHIERS DEPOSABLES D'UN MOIS (`fichiers_deposables`), le meme partout : plus jamais la date de
/// modification du fichier, que deux machines -- ou deux rejeux -- ne donnent pas pareille.
/// - Les DSN : D'ABORD LA MENSUELLE (nature 01 ; un etablissement par fichier, le principal `DSN_<Mois>.dsn` avant les
///   `DSN_<Mois>_<NIC>.dsn`, par le nom) : c'est « la DSN du mois » que l'ecran et l'echeance attendent. D'un meme
///   etablissement, LA DERNIERE ECRITE D'ABORD : un annule-et-remplace s'ecrit a cote de la DSN deja
///   partie, sous `DSN_<Mois>_AR<ordre>.dsn` (`depart::fabriquer_dsn`), et c'est lui qui part ; il se reconnait a son numero
///   d'ordre (S20.G00.05.004), le plus grand d'abord. Rangees par le seul nom, la DSN deja deposee
///   (`DSN_Janvier2025.dsn`) passait avant son annule-et-remplace (`DSN_Janvier2025_AR2.dsn`) : la boite « Deposer » et
///   l'etape DSN montraient, testaient et auraient redepose l'ancienne. PUIS LES SIGNALEMENTS (arret, fin de contrat,
///   amorcage...), dans l'ordre de leur numero d'ordre (S20.G00.05.004) : unique et jamais remis a zero, il dit l'ordre ou
///   le moteur les a produits (`ordre_signalements`, cahier technique DSN 2026.1 p. 136), et chacun part a son tour.
/// - Les DPAE : la plus recemment produite d'abord, lue dans son nom (`DPAE_<Mois>_<AAAAMMJJ-HHMM>.txt` apres
///   `DPAE_<Mois>.txt` : l'ordre inverse des noms).
/// La nature et l'ordre d'une DSN se lisent dans ce que sa fabrication a note (`pieces_ecrites::trace_de_la_dsn`). UNE
/// DSN DONT L'EN-TETE NE DIT PAS TOUT n'est ni la mensuelle ni un signalement : elle ne part pas (le depot la refuse,
/// « Refaire la DSN », `depot_acte::trace_a_deposer`), se range apres elles, par son nom, et n'est jamais « la DSN a
/// deposer » du mois (`rappels::dsn_deposable` ne prend que la mensuelle). Une DSN qui ne se lit pas se refuse.
pub(crate) fn ordre_de_depot(racine: &Path, nom: &str, chemin: &Path) -> R<OrdreDeDepot> {
    use std::cmp::Reverse;
    if !a_l_extension(nom, ".dsn") {
        return Ok((RangDeDepot::Mensuelle, None, String::new(), Reverse(None), Reverse(nom.to_string())));
    }
    Ok(match compagnie::pieces_ecrites::trace_de_la_dsn(racine, chemin)? {
        None => (RangDeDepot::EnTeteIncomplet, None, nom.to_string(), Reverse(None), Reverse(String::new())),
        Some(t) if t.est_signalement() => (RangDeDepot::Signalement, Some(t.ordre), nom.to_string(), Reverse(None), Reverse(String::new())),
        Some(t) => {
            (RangDeDepot::Mensuelle, None, sans_annule_et_remplace(nom), Reverse(Some(t.ordre)), Reverse(String::new()))
        }
    })
}

/// Le rang d'un fichier deposable (`ordre_de_depot`) : la mensuelle (et une DPAE), puis les signalements, puis une DSN
/// dont l'en-tete ne dit pas tout (elle ne part pas).
///
/// Rang d'un fichier déposable d'un mois : la mensuelle, et une DPAE ; puis les signalements ; puis une DSN dont
/// l'en-tête ne dit pas tout, qui ne part pas et n'est jamais « la DSN à déposer » du mois ; lu par
/// `etapes::ordre_de_depot`, de la trace d'une DSN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RangDeDepot {
    Mensuelle,
    Signalement,
    EnTeteIncomplet,
}

/// La cle de rangement d'un fichier deposable (`ordre_de_depot`) : son rang, l'ordre d'un signalement,
/// l'etablissement, l'ordre d'une mensuelle (le plus grand d'abord), le nom d'une DPAE (le plus grand d'abord).
pub(crate) type OrdreDeDepot = (RangDeDepot, Option<NumeroDOrdre>, String, std::cmp::Reverse<Option<NumeroDOrdre>>, std::cmp::Reverse<String>);

/// `DSN_<Mois>[_<NIC>]_AR<n>.dsn` -> `DSN_<Mois>[_<NIC>].dsn` ; un autre nom reste tel quel.
fn sans_annule_et_remplace(nom: &str) -> String {
    if let Some(corps) = nom.strip_suffix(".dsn").or_else(|| nom.strip_suffix(".DSN")) {
        if let Some(i) = corps.rfind("_AR") {
            // Ce qui suit `_AR` n'est pas un numero d'ordre : le nom n'est pas celui d'un annule-et-remplace.
            if NumeroDOrdre::lu(&corps[i + 3..]).is_some() {
                return format!("{}.dsn", &corps[..i]);
            }
        }
    }
    nom.to_string()
}

/// Le nom de fichier porte-t-il l'extension `ext` (`.dsn`), a la casse pres ? Un nom sans extension n'en porte aucune.
fn a_l_extension(nom: &str, ext: &str) -> bool {
    nom.rfind('.').filter(|&i| i > 0 && i + 1 < nom.len()).is_some_and(|i| nom[i..].eq_ignore_ascii_case(ext))
}

/// Le nom d'un fichier sans sa dernière extension.
fn radical(nom: &str) -> &str {
    match nom.rfind('.') {
        Some(i) if i > 0 && i + 1 < nom.len() => &nom[..i],
        _ => nom,
    }
}

/// LES LIGNES D'UN MOIS (`Moteur::etat_par_engagement`) : celle de chaque carte qui se lit, et a part chaque carte qui
/// ne se lit pas ou dont la ligne refuse (`engagement::stock::CarteRefusee`), avec son refus, pour elle seule. Ce qui a
/// besoin de toutes (une DSN, un total) refuse en nommant la premiere (`Stock::toutes_les_validees_se_lisent`) ; le bilan
/// du mois et les embauches se lisent sans elle.
#[derive(Default)]
pub(crate) struct LignesDuMois {
    pub(crate) lignes: Vec<Ligne>,
    pub(crate) refusees: Vec<LigneRefusee>,
}

/// UNE CARTE DU MOIS SANS LIGNE (`LignesDuMois`), avec son refus, pour elle seule : celle d'un engagement qui ne se lit
/// pas ou dont la ligne refuse (`engagement::stock::CarteRefusee`), ou celle d'un versement de rappels dont la ligne
/// refuse (son adresse, s'il est valide, et le refus). Ses gestes ne viennent pas d'elle : la route `saisie`
/// les rend, de son adresse (`mois::gestes_de_l_objet`, `mois::gestes_du_versement`), et son refus ne lui en retire aucun.
pub(crate) enum LigneRefusee {
    Engagement(engagement::stock::CarteRefusee),
    Versement { adresse: engagement::stock::AdresseDeLaCarte, gestes: Box<crate::engagement::GestesDeLaCarte>, refus: socle::echec::Echec },
}

impl LigneRefusee {
    /// L'adresse de sa carte ; `None` : un engagement sans numero, ou qui partage le sien (`CarteRefusee`).
    fn adresse(&self) -> Option<&engagement::stock::AdresseDeLaCarte> {
        match self {
            LigneRefusee::Engagement(c) => c.adresse.as_ref(),
            LigneRefusee::Versement { adresse, .. } => Some(adresse),
        }
    }

    /// Les gestes de sa carte, d'adresse `id` a l'ecran de `mois`, tires de ce qui est ecrit, sans calcul.
    fn gestes(&self, mois: Mois, id: &engagement::stock::AdresseDeLaCarte) -> crate::engagement::GestesDeLaCarte {
        match self {
            LigneRefusee::Engagement(c) => crate::mois::gestes_de_l_objet(&c.objet, mois, id),
            LigneRefusee::Versement { gestes, .. } => (**gestes).clone(),
        }
    }

    /// Le refus de sa ligne, a elle seule.
    fn refus(&self) -> &socle::echec::Echec {
        match self {
            LigneRefusee::Engagement(c) => &c.refus,
            LigneRefusee::Versement { refus, .. } => refus,
        }
    }
}

impl LignesDuMois {
    /// La seule ligne lue (`Seule`) : son refus, s'il refuse ; `None` si le mois ne la montre pas.
    fn la_seule(self) -> R<Option<Ligne>> {
        match self.refusees.into_iter().next() {
            Some(c) => Err(c.refus().clone()),
            None => Ok(self.lignes.into_iter().next()),
        }
    }
}

/// Ce qu'une saisie chargee sans calcul porte : une « embauche » par engagement (le salarie, le spectacle, les dates,
/// la nature et le numero du contrat ; aucun montant).
pub(crate) struct SaisieMois {
    /// La paie de chaque engagement du mois, dans l'ordre de `Stock::du_mois` : `None` quand il lui manque un fait
    /// (`manques`), sinon sa paie lue sans paie, ou le refus de sa lecture, pour lui seul.
    pub(crate) paies: Vec<Option<R<Paie>>>,
    /// Ce qui manque a chaque engagement du mois (`None` : rien), dans l'ordre de `Stock::du_mois`.
    pub(crate) manques: Vec<Option<socle::echec::Echec>>,
}

/// Les etats du journal et de la saisie, calcules une fois par processus : ce que le journal des envois dit de chaque
/// contrat (`envois::etats`), lu tel qu'il est.
pub(crate) struct Globales {
    pub(crate) dpae: HashMap<etats::Paire, etats::EtatEmbauche>,
    /// Les avenants partis de chaque contrat, tels que leurs lignes les ecrivent (leur fichier, leur effet, leurs
    /// modifications) ; ce qu'il en est de leur signature, c'est la seule decision qui le dit (`EtatDesPapiers`).
    pub(crate) avenants: HashMap<etats::Paire, Vec<envois::journal::AvenantParti>>,
}

// ------------------------------------------------------------ l'etat d'un engagement

/// Les echeances d'un engagement : sa DPAE (L. 1221-10), la remise de son contrat (L. 1242-13, ou la couche de la
/// convention), et l'avenant de sa version presente (R. 1221-40, ou plus tot par la convention), `droit::echeances`.
#[derive(Debug, Clone)]
pub(crate) struct Echeances {
    dpae: Echeance,
    pub(crate) contrat: Echeance,
    pub(crate) avenant: Option<Echeance>,
}

impl Echeances {
    /// Celles de l'engagement `p` : la remise de son contrat depend de la convention et du metier ; son avenant, de
    /// l'accord des parties et du jour ou la modification prend effet, que date la seule decision
    /// (`engagement::etats::AFaire::Avenant`).
    pub(crate) fn de(ctx: &Contexte, p: &Paie, papier: Option<&EtatDesPapiers>) -> R<Echeances> {
        let debut = p.engagement.contrat().debut();
        let code_emploi = p.engagement.emploi.ecrit.code_emploi_ft.as_ref().or(p.salarie.code_emploi_ft.dite());
        let ent = &ctx.entreprise;
        let avenant = match papier.map(|p| &p.a_faire) {
            Some(engagement::etats::AFaire::Avenant { accord, effet, .. }) => Some(droit::echeances::avenant_ecrit(&accord.jour_de_paris(), effet, p.engagement.nat()?.duree_indeterminee, ent.idcc.dite(), ent.feries_chomes())?),
            _ => None,
        };
        Ok(Echeances { dpae: droit::echeances::dpae(&debut), contrat: droit::echeances::remise_du_contrat(&debut, ent.idcc.dite(), code_emploi, ent.feries_chomes())?, avenant })
    }

    /// Celle du papier a refaire : un contrat pas encore signe garde la date de sa remise ; un avenant a la sienne.
    pub(crate) fn du_papier_a_refaire(&self, contrat: bool) -> Option<&Echeance> {
        if contrat { Some(&self.contrat) } else { self.avenant.as_ref() }
    }
}

/// Ce que la carte d'un engagement dit de son contrat : entier pour un engagement qui ne manque de rien, son premier
/// mois et s'il commence avant le logiciel pour celui auquel il manque un fait.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum ContratDit {
    Complet(ContratComplet),
    ACompleter(ContratACompleter),
    /// Le contrat fini dont la carte du mois ne verse que des rappels de salaire (`engagement::etats::CarteDeVersement`) :
    /// son premier et son dernier mois ; il n'a rien a faire partir dans ce mois que sa paie.
    Fini(ContratFini),
}

/// Le contrat fini d'un versement de rappels : son premier et son dernier mois.
///
/// Contrat fini d'une carte de versement de rappels : son premier et son dernier mois : ce que la route des étapes dit
/// d'un contrat dont la carte du mois ne verse que des rappels, `ContratDit::Fini`.
#[derive(Debug, Clone, Serialize)]
struct ContratFini {
    depuis: Mois,
    jusqu_a: Mois,
}

/// `chevrons` : `routes::mois::chevrons_dits` ; `dossier` : celui d'un contrat signe ailleurs
/// (`signature::contrat_signe_dit`), lus tels qu'ils sont.
#[derive(Debug, Clone, Serialize)]
struct ContratComplet {
    place: engagement::PlaceDuMois,
    chevrons: super::mois::Chevrons,
    depuis: Mois,
    jusqu_a: Mois,
    repris: bool,
    ecrit: bool,
    ailleurs: bool,
    dossier: Option<ContratSigneDit>,
    anterieur: bool,
    /// Sa nature n'a pas de DPAE (`Nature::sans_dpae`).
    sans_dpae: bool,
}

/// Un engagement a completer ne dit que s'il commence ce mois-ci (`DebutDansLeMois`) : sa fin n'est pas sure. Ses dates
/// sont les cases de sa saisie, chacune facultative (`engagement::Assemble`) : son debut lu (`Carte::debut_lu`) et sa
/// fin ecrite ; une carte a completer peut ecrire une fin avant son debut, c'est alors ce qui lui manque.
#[derive(Debug, Clone, Serialize)]
struct ContratACompleter {
    debut: DebutDansLeMois,
    debut_lu: Option<Jour>,
    fin_ecrite: Option<Jour>,
    repris: bool,
    anterieur: bool,
    /// Sa nature, quand elle est dite, n'a pas de DPAE (`Nature::sans_dpae`).
    sans_dpae: bool,
    /// Le logiciel ecrit le contrat de sa nature (`Nature::modele_contrat`).
    ecrit: bool,
}

/// OU COMMENCE LE CONTRAT, AU MOIS DE L'ETAPE : ce mois-ci (son embauche : la DPAE, le contrat a signer), ou avant. Ce
/// qu'en sait un engagement a completer, dont la fin n'est pas sure ; un engagement complet le tire de sa place
/// (`PlaceDuMois`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum DebutDansLeMois {
    CeMois,
    Avant,
}

impl ContratDit {
    /// Ou commence le contrat, au mois de l'etape : sa place dans le mois (`PlaceDuMois`), ou ce qu'en dit un engagement
    /// a completer, qui n'a pas de place sure.
    fn debut(&self) -> DebutDansLeMois {
        match self {
            ContratDit::Complet(c) => match c.place {
                engagement::PlaceDuMois::Seul | engagement::PlaceDuMois::Premier => DebutDansLeMois::CeMois,
                engagement::PlaceDuMois::Dernier | engagement::PlaceDuMois::Milieu => DebutDansLeMois::Avant,
            },
            ContratDit::ACompleter(c) => c.debut,
            ContratDit::Fini(_) => DebutDansLeMois::Avant,
        }
    }

    fn anterieur(&self) -> bool {
        match self {
            ContratDit::Complet(c) => c.anterieur,
            ContratDit::ACompleter(c) => c.anterieur,
            ContratDit::Fini(_) => false,
        }
    }

    /// Sa nature n'a pas de DPAE : un stage.
    fn sans_dpae(&self) -> bool {
        match self {
            ContratDit::Complet(c) => c.sans_dpae,
            ContratDit::ACompleter(c) => c.sans_dpae,
            ContratDit::Fini(_) => false,
        }
    }

    fn ecrit(&self) -> bool {
        match self {
            ContratDit::Complet(c) => c.ecrit,
            ContratDit::ACompleter(c) => c.ecrit,
            ContratDit::Fini(_) => false,
        }
    }

    fn ailleurs(&self) -> bool {
        matches!(self, ContratDit::Complet(c) if c.ailleurs)
    }

    /// Le premier mois du contrat ; aucun pour un contrat a completer.
    fn premier_mois(&self) -> Option<Mois> {
        match self {
            ContratDit::Complet(c) => Some(c.depuis),
            ContratDit::Fini(c) => Some(c.depuis),
            ContratDit::ACompleter(_) => None,
        }
    }

    /// « novembre 2026 » : le premier mois du contrat ; rien pour un contrat a completer.
    fn depuis(&self) -> String {
        match self {
            ContratDit::Complet(c) => c.depuis.libelle(Graphie::Accentuee),
            ContratDit::Fini(c) => c.depuis.libelle(Graphie::Accentuee),
            ContratDit::ACompleter(_) => String::new(),
        }
    }

    fn dossier(&self) -> Option<&ContratSigneDit> {
        match self {
            ContratDit::Complet(c) => c.dossier.as_ref(),
            ContratDit::ACompleter(_) | ContratDit::Fini(_) => None,
        }
    }
}

/// Une date d'embauche changee depuis la version sur laquelle la DPAE est partie : l'ancienne, si sa DPAE vaut, et la
/// phrase qui le dit (`regularisation::dpae_d_une_date_changee`).
#[derive(Debug, Clone, Serialize)]
struct DateChangee {
    avant: Jour,
    vaut: bool,
    phrase: String,
}

/// LA DPAE D'UN ENGAGEMENT : a declarer (la liste des DPAE a faire), partie (`fait` : quand, ou quand elle a ete
/// refusee), et ce que le journal des envois en dit (`envois::etats::etat_des_embauches`, lu tel qu'il est).
#[derive(Debug, Clone)]
struct EtatDpae {
    date_changee: Option<DateChangee>,
    a_declarer: bool,
    fait: Option<InstantOuJour>,
    /// Le mois de sa ligne du journal (`envois::etats::EtatEmbauche::mois`), ou l'historique la range.
    au_journal: Option<Mois>,
    passee: bool,
    refusee: bool,
    anomalies: Option<Vec<String>>,
    /// Ce que le certificat dit de sa personne (`envois::etats::EtatEmbauche::certifiee`).
    certifiee: Option<declarations::dpae::EtatDeLaDpae>,
}

/// Un CDI en cours, d'un mois d'apres son embauche : le mois de sa signature.
#[derive(Debug, Clone)]
pub(crate) struct CdiEnCours {
    signe_en: Mois,
}

/// LA PASTILLE CONTRAT D'UN ENGAGEMENT (`etat_signature`). `fait` : quand le contrat (ou son dernier avenant) est parti ;
/// `par`, `recu`, `avenant` : ce que le journal des envois en dit (`envois::etats`), lu tel qu'il est.
#[derive(Debug, Clone)]
pub(crate) struct Signature {
    pub(crate) fait: Option<InstantOuJour>,
    pub(crate) par: Option<documents::ModeDeRemise>,
    pub(crate) recu: Option<Moment>,
    /// Un papier est a refaire signer (`AFaire::Contrat` ou `AFaire::Avenant`).
    pub(crate) caduc: bool,
    /// Ce papier est le contrat, pas signe, qui se refait en entier (`AFaire::Contrat`) ; sinon c'est un avenant.
    pub(crate) contrat_a_refaire: bool,
    pub(crate) pourquoi: &'static str,
    /// Ce qui est parti ne se compare pas a l'engagement (`AFaire::Inconnu`) : la phrase, dite sur ce contrat seul.
    pub(crate) inconnu: Option<String>,
    /// L'avenant qui attend sa signature, tel que sa ligne l'ecrit (son fichier, son mois).
    pub(crate) avenant: Option<envois::journal::AvenantParti>,
    /// Le papier qui attend sa signature (`EtatDesPapiers::attend`) : le contrat, ou un avenant (son numero).
    pub(crate) attend: Option<engagement::departs::Papier>,
    /// Le papier qui attend, imprime, se refait : on demande s'il est signe avant de le refaire
    /// (`EtatDesPapiers::a_demander`).
    pub(crate) a_demander: bool,
    /// Le papier qui attend, parti par courriel, se refait : la boite se releve avant (`EtatDesPapiers::a_relever`).
    pub(crate) a_relever: bool,
    cdi_en_cours: Option<CdiEnCours>,
}

impl Signature {
    /// Le contrat est parti.
    pub(crate) fn parti(&self) -> bool {
        self.fait.is_some()
    }

    /// UN AVENANT ATTEND SA SIGNATURE : c'est lui, le papier qui attend (`EtatDesPapiers::attend`).
    pub(crate) fn avenant_attendu(&self) -> bool {
        self.attend.as_ref().is_some_and(|d| d.avenant.is_some())
    }
}

/// LA PASTILLE DOCUMENTS d'un engagement pour un mois (`etat_documents`).
#[derive(Debug, Clone)]
struct EtatDocuments {
    fait: Option<InstantOuJour>,
    caduc: bool,
    pourquoi: &'static str,
    /// Partis sans ces papiers-la, qui restent a envoyer (`documents::papiers_restants`).
    restent: Vec<crate::documents::PapierDuMois>,
    /// L'attente des documents de son salarie (`documents::pas_encore`) : rien ne part tant qu'elle dure.
    attente: Option<crate::documents::AttenteDesDocuments>,
}

impl EtatDocuments {
    fn parti(&self) -> bool {
        self.fait.is_some()
    }
}

/// Les etats des envois d'un engagement ; rien, pour un engagement auquel il manque un fait.
#[derive(Debug, Clone)]
struct Etats {
    dpae: EtatDpae,
    signature: Signature,
    documents: EtatDocuments,
}

impl Etats {
    /// Ceux d'un engagement auquel il manque un fait : rien n'est a declarer, rien n'est parti.
    fn sans_envoi() -> Etats {
        Etats {
            dpae: EtatDpae { date_changee: None, a_declarer: false, fait: None, au_journal: None, passee: false, refusee: false, anomalies: None, certifiee: None },
            signature: Signature { fait: None, par: None, recu: None, caduc: false, contrat_a_refaire: false, pourquoi: "", inconnu: None, avenant: None, attend: None, a_demander: false, a_relever: false, cdi_en_cours: None },
            documents: EtatDocuments { fait: None, caduc: false, pourquoi: "", restent: Vec::new(), attente: None },
        }
    }
}

/// CE QUE LES ETAPES LISENT D'UN ENGAGEMENT DU MOIS : qui, quoi, quand, son contrat, ses echeances, son etablissement,
/// ce qu'il recoit (`pieces`), les etats de ses envois. `a_completer` : ce qui lui manque, s'il lui manque un fait (rien
/// ne se calcule sur lui ; son salarie, sa nature, son premier jour peuvent n'etre pas encore dits). `spectacle` : le
/// titre que sa fiche dit.
#[derive(Debug, Clone)]
pub(crate) struct Vue {
    salarie: Option<IdSalarie>,
    nom: Option<String>,
    spectacle: Option<String>,
    /// Le libelle de sa nature de contrat, quand elle est dite.
    libelle_nature: Option<String>,
    numero: Option<NumeroContrat>,
    /// La periode du contrat d'un engagement complet ; aucune pour un engagement a completer, dont les dates sont les
    /// cases de sa saisie (`ContratACompleter`).
    bornes: Option<PeriodeOuverte>,
    etablissement: Option<Nic>,
    echeances: Option<Echeances>,
    valide: Option<Moment>,
    contrat: ContratDit,
    pieces: Vec<&'static str>,
    etats: Etats,
    a_completer: Option<String>,
}

impl Vue {
    fn valide(&self) -> bool {
        self.valide.is_some()
    }
}

/// CE QUE LES ETAPES DU MOIS LISENT D'UNE CARTE EN SAISIE, lu sur elle sans rien calculer : son salarie (son nom, son
/// etablissement dans une compagnie de plusieurs, ce qui est parti de lui), son spectacle, sa nature et son modele de
/// contrat (le contrat a faire signer, signe ailleurs ou non), son debut et sa fin (`Carte::debut_lu`,
/// `Carte::fin_lue` : le premier mois, le contrat commence avant le logiciel, les echeances), son metier (la remise du
/// contrat, `droit::echeances::remise_du_contrat`), son numero (ce qui est parti, au journal), son etablissement ; et si
/// elle est a completer (`Vue::a_completer`, que son affiche dit). Deux egaux : ses etapes sont les memes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LuParLesEtapes {
    salarie: Option<IdSalarie>,
    spectacle: Option<droit::contexte::IdSpectacle>,
    nature: Option<droit::natures::NatureDeContrat>,
    modele_contrat: Option<engagement::carte::IdDeModele>,
    debut: Option<Jour>,
    fin: Option<Jour>,
    metier: Option<droit::emplois::CodeEmploi>,
    numero: Option<NumeroContrat>,
    etablissement: Option<Nic>,
    a_completer: bool,
}

impl LuParLesEtapes {
    /// Ce que les etapes lisent de la carte `c`, a completer ou non.
    pub(crate) fn de(c: &engagement::saisie::Carte, a_completer: bool) -> LuParLesEtapes {
        LuParLesEtapes {
            salarie: c.salarie.clone(),
            spectacle: c.spectacle.clone(),
            nature: c.nature,
            modele_contrat: c.modele_contrat.clone(),
            debut: c.debut_lu(),
            fin: c.fin_lue(),
            metier: c.metier.clone(),
            numero: c.numero.clone(),
            etablissement: c.etablissement.clone(),
            a_completer,
        }
    }
}

/// LA LIGNE D'UN ENGAGEMENT (`etat_par_engagement`) : ce que les etapes lisent (`vue`), ses carres et le choix de sa
/// DPAE, l'adresse de sa carte (`engagement::stock::AdresseDeLaCarte`) et le debut qu'elle dit (`debut`,
/// `Carte::debut_lu`), et la ligne de ses versions (`engagement::versions::ligne_des_versions`), lues telles qu'elles
/// sont ; validee, si sa carte de ce mois est modifiee sans etre ecrite (`modifiee`, `engagement::stock::CarteEnBrouillon`).
#[derive(Debug, Clone)]
pub(crate) struct Ligne {
    vue: Vue,
    carres: Vec<Carre>,
    dpae_choix: Choix,
    versions: Option<String>,
    engagement: engagement::stock::AdresseDeLaCarte,
    debut: Option<socle::date::Jour>,
    /// Le debut que l'ecran montre : celui de son brouillon quand elle est modifiee, sinon `debut`. Il range la ligne.
    debut_montre: Option<socle::date::Jour>,
    modifiee: bool,
}

/// LA SEULE LIGNE QU'ON DEMANDE A `lignes_des_engagements` : celle d'un contrat (son numero, et son salarie quand il est
/// dit : la boite d'un carre), ou celle d'une carte, par son adresse (`CarteRendue::de`).
#[derive(Clone, Copy)]
enum Seule<'a> {
    Contrat(&'a NumeroContrat, Option<&'a IdSalarie>),
    Carte(&'a engagement::stock::AdresseDeLaCarte),
}

impl Ligne {
    #[allow(clippy::too_many_arguments)]
    fn de(vue: Vue, mois: Mois, versions: Option<String>, engagement: engagement::stock::AdresseDeLaCarte, debut: Option<socle::date::Jour>, signee: bool, modifiee: bool, aujourdhui: Jour) -> R<Ligne> {
        Ok(Ligne { carres: carres(&vue, mois, signee, aujourdhui)?, dpae_choix: choix_dpae(&vue, mois, aujourdhui)?, vue, versions, engagement, debut, debut_montre: debut, modifiee })
    }
}

/// LES VERSIONS D'UNE LIGNE, sous sa carte fermee : leur phrase (« Modifié le 02/06, à partir de juillet 2026 »), et la
/// lecture qui les montre quand on l'ouvre (`versions-du-contrat`, en boite).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct VersionsDeLaLigne {
    phrase: String,
    ouvrir: Option<Action>,
}

/// LA LIGNE D'UN ENGAGEMENT TELLE QUE LA PAGE LA LIT. On ne charge que ce qu'on ouvre (`AGENTS.md`) : un engagement
/// valide qu'on ne modifie pas se montre ferme, et n'est que ce que montre sa ligne (`LigneFermee`) ; ouvert, en saisie
/// ou modifie, sa ligne entiere (`LigneOuverte`). Les gestes d'une carte ouverte viennent de la route
/// `saisie` ; ceux d'une carte fermee avec elle, quand on l'ouvre (`une_carte`), ou ici si sa ligne refuse.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum LigneLue<'a> {
    Ouverte(LigneOuverte),
    Fermee(LigneFermee<'a>),
}

/// LA LIGNE OUVERTE D'UNE CARTE (`LigneLue`) : son adresse, si elle est validee, et ses etats (sa ligne entiere) ou le
/// refus de leur calcul, qui porte la route qui l'a rendue. Elle s'ecrit `sorte` (`ecrite`), `engagement`, `validee`,
/// ses `gestes` quand la route `saisie` ne les rend pas, puis `etats` ou `refus`, comme une carte rendue (`CarteRendue`).
#[derive(Debug, Clone)]
pub(crate) struct LigneOuverte {
    engagement: engagement::stock::AdresseDeLaCarte,
    validee: bool,
    /// Les gestes d'une carte fermee dont la ligne refuse : la route `saisie` ne les rend pas, et elle se retire encore. Et
    /// ceux d'une carte en saisie : une fiche qu'on vient de completer lui rend « Valider l'engagement ».
    gestes: Option<crate::engagement::GestesDeLaCarte>,
    etats: Result<LigneDePage, crate::enveloppe::Refus>,
}

impl Serialize for LigneOuverte {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("sorte", "ecrite")?;
        m.serialize_entry("engagement", &self.engagement)?;
        m.serialize_entry("validee", &self.validee)?;
        if let Some(g) = &self.gestes {
            m.serialize_entry("gestes", g)?;
        }
        match &self.etats {
            Ok(l) => m.serialize_entry("etats", l)?,
            Err(r) => m.serialize_entry("refus", r)?,
        }
        m.end()
    }
}

impl<'a> LigneLue<'a> {
    /// La ligne `l` telle que la page la lit : entiere (sa carte) quand elle n'est pas validee telle quelle.
    /// `paie` : ce que sa ligne fermee dit de sa paie, quand le mois a su la lire.
    fn de(l: &'a Ligne, mois: Mois, envois: &crate::envois_en_fond::EnvoisDuMois, paie: Option<&'a super::mois::PaieFermee>) -> LigneLue<'a> {
        let v = &l.vue;
        if v.valide() && !l.modifiee {
            let carres = l
                .carres
                .iter()
                .map(|c| c.pendant_les_envois(envois, v.salarie.as_ref(), v.numero.as_ref()))
                .map(|c| CarreFerme { nom: c.nom, couleur: c.couleur, phrase: c.phrase, coupee: c.coupee.filter(|coupee| *coupee), reste: c.reste })
                .collect();
            let ligne = LigneFermee {
                engagement: &l.engagement,
                nom: v.nom.as_deref(),
                pour_quoi: pour_quoi(v),
                paie,
                carres,
                repris_dit: repris_dit(v),
                numero_dit: numero_dit(v),
                validee_dit: v.valide.map(|q| format!("validée le {}", q.dit())),
            };
            return LigneLue::Fermee(ligne);
        }
        let gestes = (!v.valide()).then(|| crate::engagement::GestesDeLaCarte::de(mois, &l.engagement, None, false).avec_ce_qui_manque(v.a_completer.is_some()));
        LigneLue::Ouverte(LigneOuverte { engagement: l.engagement.clone(), validee: v.valide(), gestes, etats: Ok(LigneDePage::de(l, mois, envois)) })
    }
}

impl LigneDePage {
    /// La ligne entiere de `l`, ses carres tels que les envois en cours de `envois` les laissent.
    fn de(l: &Ligne, mois: Mois, envois: &crate::envois_en_fond::EnvoisDuMois) -> LigneDePage {
        let v = &l.vue;
        LigneDePage {
            valide_dit: v.valide.map(|q| format!("Engagement validé le {}", q.dit())),
            repris_dit: repris_dit(v),
            numero_dit: numero_dit(v),
            nom: v.nom.clone(),
            pour_quoi: pour_quoi(v).map(str::to_string),
            versions: l.versions.as_ref().map(|phrase| VersionsDeLaLigne {
                phrase: phrase.clone(),
                ouvrir: match (&v.salarie, l.debut, &v.numero) {
                    (Some(salarie), Some(debut), Some(numero)) => Some(action(
                        Route::VersionsDuContrat,
                        crate::contrats::ChargeVersions { mois, salarie: salarie.clone(), debut, numero: numero.clone() },
                        None,
                        phrase.clone().into(),
                    )),
                    _ => None,
                },
            }),
            carres: l.carres.iter().map(|c| c.pendant_les_envois(envois, v.salarie.as_ref(), v.numero.as_ref())).collect(),
        }
    }
}

/// Ce que l'engagement dit de lui-meme en un mot : son spectacle, sinon la nature de son contrat.
fn pour_quoi(v: &Vue) -> Option<&str> {
    v.spectacle.as_deref().or(v.libelle_nature.as_deref())
}

/// « contrat repris », pour un contrat repris d'un autre logiciel.
fn repris_dit(v: &Vue) -> Option<&'static str> {
    matches!(&v.contrat, ContratDit::Complet(c) if c.repris).then_some("contrat repris")
}

/// Le numero du contrat d'un engagement, tel que sa ligne et la boite des DPAE le disent.
fn numero_dit(v: &Vue) -> Option<String> {
    v.numero.as_ref().map(|n| format!("contrat n° {}", n))
}

/// LA LIGNE ENTIERE D'UN ENGAGEMENT, les etats de sa carte ouverte (`CarteRendue`, qui porte son adresse et ses
/// gestes) : ce que dit sa ligne (qui, pour quoi, la validation, `valide_dit`, `repris_dit`, `numero_dit`), ses versions,
/// ses carres. Le reste (echeances,
/// pieces, etablissement, etats des envois) ne sert qu'aux etapes du mois ; ce que la boite des DPAE dit de lui, a sa
/// lecture (`embauches-du-mois`).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LigneDePage {
    #[serde(skip_serializing_if = "Option::is_none")]
    nom: Option<String>,
    /// Ce que l'engagement dit de lui-même en un mot : son spectacle, sinon la nature de son contrat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pour_quoi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    versions: Option<VersionsDeLaLigne>,
    carres: Vec<Carre>,
    #[serde(skip_serializing_if = "Option::is_none")]
    valide_dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repris_dit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    numero_dit: Option<String>,
}

/// LA LIGNE D'UN ENGAGEMENT VALIDE, FERMEE : tout ce qu'elle montre, et rien d'autre (qui, pour quoi, ses jours, son net,
/// son bulletin, ses carres, la validation et le contrat au survol). Ce que chacune dit de meme est dit une fois
/// (`DesFermees`) ; ses cases, sa paie et ses gestes se lisent quand on l'ouvre.
#[derive(Debug, Serialize)]
struct LigneFermee<'a> {
    engagement: &'a engagement::stock::AdresseDeLaCarte,
    #[serde(skip_serializing_if = "Option::is_none")]
    nom: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pour_quoi: Option<&'a str>,
    /// Ce qu'elle dit de sa paie ; absent : la paie ne se lit pas, et la carte ouverte dit pourquoi.
    #[serde(flatten)]
    paie: Option<&'a super::mois::PaieFermee>,
    carres: Vec<CarreFerme>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repris_dit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    numero_dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    validee_dit: Option<String>,
}

/// UN CARRE D'UNE LIGNE FERMEE : ce qu'il montre, son nom, sa couleur, sa phrase au survol, s'il se dessine
/// coupe et ce qui lui reste ; ses gestes viennent avec la ligne entiere, quand on l'ouvre.
#[derive(Debug, Serialize)]
struct CarreFerme {
    nom: String,
    couleur: &'static str,
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    coupee: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reste: Option<String>,
}

/// LA BOITE DES DPAE DU MOIS (`embauches-du-mois`) : sa phrase, et son ecran en boite : en tete, ce qui est coche d'avance,
/// ou que tout est declare, puis l'heure et le test avant le reel quand quelque chose se coche ; un rang par embauche, qui
/// se coche ; et le geste qui prepare la DPAE des cochees (l'apercu du depot, d'ou partent le test et le reel), aucun
/// quand rien ne se coche.
#[derive(Debug, Serialize)]
pub(crate) struct EmbauchesDuMois {
    phrase: Phrase,
    mois: Mois,
    #[serde(flatten)]
    boite: crate::ecran::EcranEnBoite<EcranDesEmbauches>,
}

type EcranDesEmbauches = crate::ecran::EcranRendu<Designation, droit::fiche::CaseDeFiche, PartDeLaDpae>;
type RangDUneEmbauche = crate::ecran::RangDeLEcran<Designation, PartDeLaDpae, crate::SansCharge>;

/// CE QU'UNE EMBAUCHE COCHEE AJOUTE AU GESTE DE LA BOITE : elle, dans sa case `engagements`.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct PartDeLaDpae {
    engagements: Vec<EmbaucheDesignee>,
}

impl Dite for EmbauchesDuMois {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// UNE EMBAUCHE DANS LA BOITE DES DPAE, son rang : qui, son spectacle et sa date d'embauche ; son contrat, et la phrase
/// d'une date d'embauche changee depuis sa DPAE ; ou en est sa DPAE ; ce qui en est parti ; sa case (`choix`).
fn rang_de_l_embauche(l: &Ligne, choix: &Choix) -> RangDUneEmbauche {
    let v = &l.vue;
    let debut = match (&v.bornes, &v.contrat) {
        (Some(b), _) => Some(b.debut()),
        (None, ContratDit::ACompleter(c)) => c.debut_lu,
        (None, ContratDit::Complet(_) | ContratDit::Fini(_)) => None,
    };
    let embauche = [v.spectacle.clone(), debut.map(|d| format!("embauche le {}", d.jj_mm_aaaa()))].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let titre = [v.nom.clone(), Some(embauche).filter(|e| !e.is_empty())].into_iter().flatten().collect::<Vec<_>>().join(" — ");
    let dit = numero_dit(v).into_iter().chain(v.etats.dpae.date_changee.as_ref().map(|d| d.phrase.clone())).collect();
    let coche = choix.part.as_ref().map(|e| crate::ecran::CocheDuRang {
        cle: format!("{} {}", e.salarie, e.numero),
        cochee: choix.cochee,
        part: PartDeLaDpae { engagements: vec![e.clone()] },
        question: None,
    });
    RangDUneEmbauche {
        pastille: Some(socle::ecran::Pastille { couleur: choix.couleur, mots: choix.phrase.clone() }),
        actions: choix.parti.iter().cloned().collect(),
        coche,
        ..RangDUneEmbauche::dit(titre, dit)
    }
}

/// UN CARRE DE LA LIGNE D'UN ENGAGEMENT (`carres`) : son nom, son etat, sa phrase (l'infobulle), le geste qu'ouvre un
/// clic, ce que montre son detail (`pieces`, DPAE et Contrat : il ne se rend que dans la boite qu'on ouvre,
/// `BoiteDUnCarre`), sa couleur, ce qui reste en un mot, le lien vers ce qui est
/// parti, et le titre de sa boite. Un carre qui attend qu'on complete ou valide l'engagement n'a ni detail, ni coupure, ni
/// lien.
#[derive(Debug, Clone, Serialize)]
struct Carre {
    cle: QuelleEtape,
    nom: String,
    etat: EtatCase,
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    action: Option<Geste>,
    #[serde(skip)]
    pieces: Option<Pieces>,
    couleur: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    coupee: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reste: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lien: Option<Option<Action>>,
    /// Le titre de sa boite (`boite_du_carre`).
    #[serde(skip)]
    titre: &'static str,
}

impl Carre {
    /// Le carre de l'engagement du salarie `salarie`, contrat `numero`, tel que la page le lit : un envoi en cours de son
    /// etape qui emporte cet engagement le dit a la place de son geste (`LesDeuxEtats`, la meme surcouche que les cases
    /// du bilan) ; un geste qui n'envoie rien (le dossier d'un contrat signe ailleurs, l'Historique) reste.
    fn pendant_les_envois(&self, envois: &crate::envois_en_fond::EnvoisDuMois, salarie: Option<&IdSalarie>, numero: Option<&NumeroContrat>) -> Carre {
        if !Geste::envoie(self.action.as_ref()) || self.etat == EtatCase::Fait {
            return self.clone();
        }
        match envois.ce_qui_part(self.cle, |p| p.emporte(salarie, numero)) {
            // Son detail perd aussi les gestes qui le referaient partir ; ceux qui n'envoient rien restent.
            Some(quoi) => Carre {
                etat: EtatCase::EnAttente,
                couleur: EtatCase::EnAttente.couleur(),
                phrase: crate::envois_en_fond::phrase_en_cours(&quoi),
                action: None,
                pieces: self.pieces.clone().map(|p| Pieces { gestes: p.gestes.into_iter().filter(|a| !a.envoie()).collect(), ..p }),
                coupee: None,
                reste: None,
                ..self.clone()
            },
            None => self.clone(),
        }
    }
}

impl Geste {
    /// Envoie-t-il quelque chose (`Action::envoie`) ? Le dossier d'un contrat signe ailleurs, ou aucun geste, non.
    fn envoie(geste: Option<&Geste>) -> bool {
        match geste {
            Some(Geste::Route(a)) => a.envoie(),
            Some(Geste::Dossier(_)) | None => false,
        }
    }
}

/// Le geste d'un carre : une route du catalogue, ou le dossier d'un contrat signe hors du logiciel (`dossier_du_contrat`).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum Geste {
    Route(Action),
    Dossier(crate::ecran::DossierDuRang),
}

/// LA BOITE D'UN CARRE DE L'ENGAGEMENT DONT ON L'OUVRE (`pieces-parties`, `boite_du_carre`) : son titre
/// (le carre, puis le salarie), ce qu'est l'engagement (son spectacle ou la nature de son contrat, sa periode), la phrase
/// du carre, et ce que montre son detail (`Pieces`).
#[derive(Debug, Clone)]
pub(crate) struct BoiteDUnCarre {
    pub(crate) titre: String,
    dit: Option<String>,
    etat: String,
    pieces: Pieces,
}

impl BoiteDUnCarre {
    /// La boite en ecran : l'encart d'un contrat qui n'est plus le bon, et le rang du carre (ce qu'il est, son etat, la
    /// phrase d'une boite sans piece quand aucune n'est partie, le dossier d'un contrat signe ailleurs, ses gestes).
    pub(crate) fn en_ecran<C, V, X>(self, des_pieces: bool) -> (Option<crate::Encart>, crate::ecran::RangDeLEcran<C, V, X>) {
        let p = self.pieces;
        let dit = self.dit.into_iter().chain(p.vide.filter(|_| !des_pieces)).collect();
        let rang = crate::ecran::RangDeLEcran { etat: Some(self.etat), dossiers: p.dossier.into_iter().collect(), actions: p.gestes, ..crate::ecran::RangDeLEcran::dit(String::new(), dit) };
        (p.encart, rang)
    }
}

/// Ce que montre le detail d'un carre (`pieces_du_contrat`) : la phrase quand rien n'est parti, l'encart d'un contrat qui
/// n'est plus le bon, le dossier d'un contrat signe ailleurs et ses gestes.
#[derive(Debug, Clone)]
struct Pieces {
    vide: Option<String>,
    encart: Option<crate::Encart>,
    dossier: Option<crate::ecran::DossierDuRang>,
    gestes: Vec<Action>,
}

/// CE QUE LA BOITE DES DPAE DIT D'UN ENGAGEMENT (`choix_dpae`) ; `part` : l'embauche qu'il ajoute, coche, a la case
/// `engagements` du geste de la boite (`PartDeLaDpae`), quand il se coche.
#[derive(Debug, Clone, Serialize)]
struct Choix {
    cochable: bool,
    cochee: bool,
    /// Grisee dans la boite : elle ne se coche pas, et rien n'en est parti a ouvrir.
    grisee: bool,
    etat: EtatCase,
    couleur: &'static str,
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<EmbaucheDesignee>,
    /// Ce qui est parti pour sa DPAE, et ce qui en est revenu (`dpae-partie`) ; aucun : rien n'est parti.
    #[serde(skip_serializing_if = "Option::is_none")]
    parti: Option<Action>,
}

impl Choix {
    /// Le choix de l'engagement du salarie `salarie`, contrat `numero`, tel que la boite des DPAE le lit : une DPAE en
    /// cours d'envoi qui emporte son embauche, ce qui se cochait le dit, et ne se coche plus ; les autres se cochent.
    fn pendant_les_envois(&self, envois: &crate::envois_en_fond::EnvoisDuMois, salarie: Option<&IdSalarie>, numero: Option<&NumeroContrat>) -> Choix {
        if !self.cochable {
            return self.clone();
        }
        match envois.ce_qui_part(QuelleEtape::Dpae, |p| p.emporte(salarie, numero)) {
            Some(quoi) => Choix {
                cochable: false,
                cochee: false,
                etat: EtatCase::EnAttente,
                couleur: EtatCase::EnAttente.couleur(),
                phrase: crate::envois_en_fond::phrase_en_cours(&quoi),
                part: None,
                grisee: self.parti.is_none(),
                parti: self.parti.clone(),
            },
            None => self.clone(),
        }
    }
}

/// LES DPAE A FAIRE (`Moteur::embauches_a_declarer`) : celles qui peuvent partir, et les embauches que leur carte ne laisse
/// pas lire, chacune une fois.
#[derive(Default)]
pub struct EmbauchesADeclarer {
    pub dues: Vec<DpaeDue>,
    pub refusees: Vec<EmbaucheRefusee>,
}

/// UNE EMBAUCHE A DECLARER QUI NE SE LIT PAS : son mois, son contrat, son premier jour tel qu'il est ecrit, et le refus qui la
/// nomme.
pub struct EmbaucheRefusee {
    pub mois: Mois,
    pub salarie: IdSalarie,
    pub numero: NumeroContrat,
    pub debut: Option<Jour>,
    pub refus: socle::echec::Echec,
}

impl EmbauchesADeclarer {
    /// Met de cote l'embauche de `o`, que `refus` ferme, si sa DPAE reste a faire (`embauche_retenue`) ; un contrat sur
    /// plusieurs mois ne s'y dit qu'une fois, a son premier mois lu.
    fn refusee(&mut self, ctx: &Contexte, departs: &engagement::departs::Departs, mois: Mois, o: &engagement::stock::Objet, refus: socle::echec::Echec) {
        if !embauche_retenue(departs, mois, o) {
            return;
        }
        let carte = o.carte();
        let (Some(salarie), Some(numero)) = (carte.salarie.clone(), carte.numero.clone()) else { return };
        if self.refusees.iter().any(|r| r.salarie == salarie && r.numero == numero && r.mois <= mois) {
            return;
        }
        self.refusees.retain(|r| r.salarie != salarie || r.numero != numero);
        let refus = engagement::stock::refus_d_une_carte(mois, true, &engagement::stock::qui_de_l_objet(o, &ctx.lu), &refus);
        self.refusees.push(EmbaucheRefusee { mois, salarie, numero, debut: engagement::debut_brut(&o.brut), refus });
    }
}

/// LA DPAE D'UNE CARTE QUI NE SE LIT PAS RESTE-T-ELLE A FAIRE dans `mois` : elle n'est pas partie, et `mois` est celui de
/// l'embauche (sa DPAE part avec son premier mois ; un contrat commence avant le logiciel n'en a pas ici, ni un stage). Un premier jour
/// qui n'est pas dit laisse la carte a completer.
fn embauche_retenue(departs: &engagement::departs::Departs, mois: Mois, o: &engagement::stock::Objet) -> bool {
    let carte = o.carte();
    if carte.nature == Some(droit::natures::NatureDeContrat::Stage) {
        return false;
    }
    let partie = matches!((&carte.salarie, &carte.numero), (Some(cle), Some(numero)) if dpae_partie(departs, cle, numero));
    !partie && engagement::debut_brut(&o.brut).is_none_or(|d| d.mois_civil() == mois)
}

/// La nature que dit la carte `e` n'a pas de DPAE (`Nature::sans_dpae`) ; une carte qui n'en dit pas en aura une.
pub(crate) fn nature_sans_dpae(e: &engagement::saisie::Carte) -> R<bool> {
    Ok(e.nature.map(droit::natures::NatureDeContrat::proprietes).transpose()?.is_some_and(|n| n.sans_dpae()))
}

/// Le logiciel ecrit le contrat de la nature que dit la carte `e` (`Nature::modele_contrat`) ; une carte qui n'en dit pas
/// en aura un.
fn nature_au_contrat_ecrit(e: &engagement::saisie::Carte) -> R<bool> {
    Ok(e.nature.map(droit::natures::NatureDeContrat::proprietes).transpose()?.is_none_or(|n| n.modele_contrat().is_some()))
}

/// Ce que la ligne DPAE dit d'un stage : la declaration est celle d'un salarie (C. trav. L. 1221-10).
const SANS_DPAE: &str = "Un stage n'a pas de DPAE.";

/// La DPAE du contrat `numero` de `cle` est-elle partie ?
fn dpae_partie(departs: &engagement::departs::Departs, cle: &IdSalarie, numero: &NumeroContrat) -> bool {
    departs.de(cle, numero).iter().any(|d| d.envoi == engagement::departs::Envoi::Dpae)
}

/// UNE DPAE A FAIRE (`embauches_a_declarer`) : le mois, le contrat, qui, pour quoi, ses bornes, l'empreinte de ce qu'elle
/// declare, et pourquoi quand une date d'embauche a change. `spectacle` : le titre que sa fiche dit (aucun pour un
/// salarie au mois).
#[derive(Debug, Clone, Serialize)]
pub struct DpaeDue {
    pub mois: Mois,
    pub salarie: IdSalarie,
    pub numero: NumeroContrat,
    pub nom: String,
    pub spectacle: Option<String>,
    pub contrat: PeriodeOuverte,
    pub empreinte: EmpreinteCourte,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pourquoi: Option<String>,
}

/// UN FICHIER DEPOSABLE D'UN MOIS (`fichiers_deposables`) : son chemin.
#[derive(Debug, Clone)]
pub(crate) struct Deposable {
    pub(crate) chemin: PathBuf,
}

/// Les fichiers deposables d'un mois, par acte, le dernier ecrit en tete.
#[derive(Debug, Clone, Default)]
pub(crate) struct Deposables {
    pub(crate) dsn: Vec<Deposable>,
    dpae: Vec<Deposable>,
}

impl Deposables {
    fn de(&self, quoi: &str) -> &[Deposable] {
        if quoi == DSN { &self.dsn } else { &self.dpae }
    }
}

/// OU EN EST LE MOIS VIS-A-VIS DE L'ANNULE-ET-REMPLACE (`etat_remplacement`) : deposee, son dernier ordre et le prochain,
/// la limite et si elle est passee, si la paie a change depuis (`saisie_modifiee`, rien si rien ne se compare), si un
/// annule-et-remplace est a envoyer, si la DSN suivante porte la correction, et la phrase qui le dit.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Remplacement {
    mois: Mois,
    pub(crate) deposee: bool,
    #[serde(with = "droit::natures::en_nombre::option")]
    pub(crate) dernier_ordre: Option<NumeroDOrdre>,
    #[serde(with = "droit::natures::en_nombre")]
    prochain_ordre: NumeroDOrdre,
    pub(crate) limite: Jour,
    admis: bool,
    saisie_modifiee: Option<bool>,
    pub(crate) a_envoyer: bool,
    /// Absente quand il n'y a rien a dire : rien de depose en reel, ou rien ne change apres la limite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) phrase: Option<String>,
    corrigee_par_la_suivante: bool,
}

impl Remplacement {
    /// L'annule-et-remplace de la DSN de ce mois est-il encore admis ?
    pub(crate) fn admis(&self) -> bool {
        self.admis
    }
}

/// Tout ce qu'une route lit, lu une fois.
pub struct Moteur<'a> {
    ctx: &'a Contexte,
    /// La porte de la compagnie de la route qui l'a fait (`engagement::variables`).
    compagnie: &'a engagement::variables::VariablesDeLaCompagnie,
    globales: Option<Rc<Globales>>,
    fichiers: HashMap<Mois, Rc<Deposables>>,
    /// LE MOIS LU A L'OUVERTURE : ce que lit `mois_a_ouvrir`, qui regarde chaque mois passe et ne calcule rien.
    ecrit: bool,
    /// CE QU'IL A LU D'UN MOIS, une fois pour sa vie (une route, l'ecran d'un mois) : la saisie chargee
    /// (`charger_saisie`), ce qui est a refaire de chaque engagement valide (`a_refaire_du_mois`, par mois, salarie et
    /// numero) et l'etat de chaque engagement (`etat_par_engagement`).
    saisies: HashMap<Mois, Rc<SaisieMois>>,
    refaire: HashMap<(Mois, IdSalarie, NumeroContrat), Rc<Vec<ARefaire>>>,
    /// Partagees (`Arc`) : l'ecran d'un mois les prend telles quelles (`LesDeuxEtats`), sans les recopier.
    lignes: HashMap<Mois, std::sync::Arc<LignesDuMois>>,
}

impl<'a> Moteur<'a> {
    pub fn nouveau(ctx: &'a Contexte, compagnie: &'a engagement::variables::VariablesDeLaCompagnie) -> Moteur<'a> {
        Moteur { ctx, compagnie, globales: None, fichiers: HashMap::new(), ecrit: false, saisies: HashMap::new(), refaire: HashMap::new(), lignes: HashMap::new() }
    }

    /// Ce qui est parti (`envois::journal::lu`, tire une fois par contenu du journal) : ce que le moteur passe a
    /// l'engagement, qui ne lit pas le journal.
    pub(crate) fn departs(&self) -> R<engagement::departs::Departs> {
        envois::journal::lu(&self.ctx.racine).map(|j| j.departs)
    }

    /// Les engagements de `mois`, dans l'ordre de l'ecran, tels qu'ils sont ecrits (`engagement::etats::tels_qu_ecrits`).
    pub(crate) fn etats_du_mois(&self, mois: Mois) -> R<Vec<engagement::etats::Etat>> {
        engagement::etats::tels_qu_ecrits(self.ctx, mois, &self.departs()?)
    }

    fn racine(&self) -> &Path {
        &self.ctx.racine
    }

    /// Les lignes de `journal/depots.jsonl` (`envois::journal::lu`, la lecture qui donne aussi `departs`).
    pub(crate) fn lignes(&self) -> R<std::sync::Arc<Vec<envois::journal::Ligne>>> {
        envois::journal::lu(self.racine()).map(|j| j.lignes)
    }

    /// Le NIC de l'etablissement principal, s'il est dit : une compagnie neuve ne l'a pas encore, et n'a que lui (la DSN,
    /// elle, l'exige : « Pour demarrer » le demande).
    fn nic(&self) -> Option<Nic> {
        self.ctx.entreprise.nic_principal().cloned()
    }

    // ------------------------------------------------------ la saisie du mois

    /// La saisie d'un mois, chargee sans calculer la paie : ses engagements qui ne manquent de rien
    /// (`mois::manques_de_la_saisie`), et ce qui manque a chacun de ses engagements, dans son ordre.
    fn charger_saisie(&mut self, mois: Mois) -> R<Rc<SaisieMois>> {
        if let Some(s) = self.saisies.get(&mois) {
            return Ok(s.clone());
        }
        let s = Rc::new(self.saisie_chargee(mois)?);
        self.saisies.insert(mois, s.clone());
        Ok(s)
    }

    /// CE QUI EST A REFAIRE de l'engagement `e` de `mois` (`a_refaire_de`), compare une fois.
    fn a_refaire_du_mois(&mut self, mois: Mois, e: &engagement::etats::Etat, departs: &engagement::departs::Departs) -> R<Rc<Vec<ARefaire>>> {
        let carte = &e.objet().brut.saisie.carte;
        // Rien n'est parti d'un engagement en saisie : rien n'est a refaire.
        let (Some(_), Some(salarie), Some(numero)) = (e.valide(), carte.salarie.as_ref(), carte.numero.as_ref()) else {
            return Ok(Rc::new(Vec::new()));
        };
        let cle = (mois, salarie.clone(), numero.clone());
        if let Some(r) = self.refaire.get(&cle) {
            return Ok(r.clone());
        }
        let r = Rc::new(a_refaire_de(self.ctx, self.compagnie, e, departs)?);
        self.refaire.insert(cle, r.clone());
        Ok(r)
    }

    /// LA SAISIE DE `lu`, CHAQUE ENGAGEMENT POUR LUI SEUL : ceux qui ne manquent de rien se lisent ensemble ; si cette
    /// lecture refuse, chacun se relit avec les engagements de son salarie, ce que son calcul lit (`mois::manque_de`), et
    /// le refus reste sur ceux qu'il touche. Seul le disque qui refuse remonte.
    fn saisie_chargee(&mut self, lu: Mois) -> R<SaisieMois> {
        let data = engagement::vue_requise(&self.ctx.lu, lu).map_err(classer_saisie)?;
        let manques = super::mois::manques_de_la_saisie(self.ctx, self.compagnie, &data);
        let gardes: Vec<usize> = manques.iter().enumerate().filter(|(_, m)| m.is_none()).map(|(j, _)| j).collect();
        let lue = engagement::saisie::VueDuMois { engagements: gardes.iter().map(|j| data.engagements[*j].clone()).collect(), ..data.clone() };
        let mut lues: Vec<R<Paie>> = match engagement::lue_sans_paie(self.ctx, self.compagnie, &lue) {
            Ok(p) => p.into_iter().map(Ok).collect(),
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(_) => (0..lue.engagements.len()).map(|k| self.lue_avec_les_siens(&lue, k)).collect::<R<Vec<_>>>()?,
        };
        engagement::numeros::numeroter_les_contrats(self.ctx, &mut lues, &self.departs()?);
        let mut lues = lues.into_iter();
        let paies = manques.iter().map(|m| if m.is_some() { None } else { lues.next().map(|p| p.map_err(classer_saisie)) }).collect();
        Ok(SaisieMois { paies, manques })
    }

    /// LA SAISIE DE `lu` POUR LES SEULS ENGAGEMENTS DE RANGS `cibles` (une carte, ou un contrat) : ce qui manque a chacun
    /// du mois, et la paie lue sans paie des seules cibles, lues avec les engagements de leurs salaries -- ce que leur
    /// calcul lit (une paie ne lit que les cartes de son salarie, `engagement::engagements`). Les cartes de ces salaries se
    /// numerotent ensemble, dans l'ordre du mois : un numero propose suit ceux des cartes d'avant du meme salarie
    /// (`engagement::numeros::numeroter_les_contrats`), comme dans la saisie du mois entier (`saisie_chargee`).
    fn saisie_des_seules(&self, lu: Mois, cibles: &[usize]) -> R<SaisieMois> {
        let data = engagement::vue_requise(&self.ctx.lu, lu).map_err(classer_saisie)?;
        let manques = super::mois::manques_de_la_saisie(self.ctx, self.compagnie, &data);
        let lues_cibles: Vec<usize> = cibles.iter().copied().filter(|j| matches!(manques.get(*j), Some(None))).collect();
        let salaries: Vec<&IdSalarie> = lues_cibles.iter().filter_map(|j| data.engagements[*j].salarie.as_ref()).collect();
        // Les rangs lus : les cibles, et les cartes de leurs salaries qui ne manquent de rien, dans l'ordre du mois.
        let rangs: Vec<usize> = (0..data.engagements.len())
            .filter(|j| matches!(manques.get(*j), Some(None)))
            .filter(|j| lues_cibles.contains(j) || data.engagements[*j].salarie.as_ref().is_some_and(|s| salaries.contains(&s)))
            .collect();
        let lue = engagement::saisie::VueDuMois { engagements: rangs.iter().map(|j| data.engagements[*j].clone()).collect(), ..data.clone() };
        let mut lues: Vec<R<Paie>> = match engagement::lue_sans_paie(self.ctx, self.compagnie, &lue) {
            Ok(p) => p.into_iter().map(Ok).collect(),
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(_) => (0..lue.engagements.len()).map(|k| self.lue_avec_les_siens(&lue, k)).collect::<R<Vec<_>>>()?,
        };
        engagement::numeros::numeroter_les_contrats(self.ctx, &mut lues, &self.departs()?);
        let mut paies: Vec<Option<R<Paie>>> = (0..data.engagements.len()).map(|_| None).collect();
        for (j, p) in rangs.into_iter().zip(lues) {
            if lues_cibles.contains(&j) {
                paies[j] = Some(p.map_err(classer_saisie));
            }
        }
        Ok(SaisieMois { paies, manques })
    }

    /// La paie de l'engagement de rang `k` de la saisie `lue`, lue avec les seuls engagements de son salarie : ce que son
    /// calcul lit (une paie ne lit que les cartes de son salarie, `engagement::engagements`). `Ok(Err)` : son refus, a
    /// lui ; `Err` : le disque.
    fn lue_avec_les_siens(&self, lue: &engagement::saisie::VueDuMois, k: usize) -> R<R<Paie>> {
        let cle = &lue.engagements[k].salarie;
        let mut rang = 0;
        let mut siens = Vec::new();
        for (j, x) in lue.engagements.iter().enumerate() {
            if j == k {
                rang = siens.len();
            }
            if j == k || (cle.is_some() && x.salarie == *cle) {
                siens.push(x.clone());
            }
        }
        let vue = engagement::saisie::VueDuMois { engagements: siens, ..lue.clone() };
        match engagement::lue_sans_paie(self.ctx, self.compagnie, &vue) {
            Ok(mut p) if rang < p.len() => Ok(Ok(p.swap_remove(rang))),
            Ok(_) => Ok(Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un engagement du mois n'a pas sa paie dans la saisie de son salarié.")))),
            Err(e) if e.vient_du_disque() => Err(e),
            Err(e) => Ok(Err(e)),
        }
    }

    /// L'embauche validee de `mois` que porte le contrat `numero` de `cle`, lue sans paie, et elle seule ; `None` : sa carte
    /// n'est pas validee. Refus : il lui manque un fait, que le refus nomme.
    fn embauche_validee(&self, mois: Mois, cle: &IdSalarie, numero: &NumeroContrat) -> R<Option<Paie>> {
        let mut data = engagement::vue_requise(&self.ctx.lu, mois).map_err(classer_saisie)?;
        data.engagements.retain(|c| c.est_validee() && c.salarie.as_ref() == Some(cle) && c.numero.as_ref() == Some(numero));
        if let Some(manque) = super::mois::manques_de_la_saisie(self.ctx, self.compagnie, &data).into_iter().flatten().next() {
            return Err(manque);
        }
        Ok(engagement::lue_sans_paie(self.ctx, self.compagnie, &data).map_err(classer_saisie)?.into_iter().next())
    }

    // --------------------------------------------- ce que le journal et la saisie disent

    pub(crate) fn globales(&mut self) -> R<Rc<Globales>> {
        if let Some(g) = &self.globales {
            return Ok(g.clone());
        }
        let lignes = self.lignes()?;
        let dpae = etats::etat_des_embauches(&lignes);
        let avenants = etats::avenants_par_contrat(&lignes);
        let g = Rc::new(Globales { dpae, avenants });
        self.globales = Some(g.clone());
        Ok(g)
    }

    // ------------------------------------------------------------ etat_par_engagement

    /// `etat_par_engagement` : ou en est CHAQUE engagement du mois (ce que les etapes lisent ; la route n'en rend que ce
    /// que la page lit, `LigneDePage`).
    pub(crate) fn etat_par_engagement(&mut self, le_mois: Mois) -> R<std::sync::Arc<LignesDuMois>> {
        if let Some(l) = self.lignes.get(&le_mois) {
            return Ok(l.clone());
        }
        let l = std::sync::Arc::new(self.lignes_du_mois(le_mois)?);
        self.lignes.insert(le_mois, l.clone());
        Ok(l)
    }

    /// Les lignes du mois : celles de ses engagements (`lignes_des_engagements`), puis celles de ses versements de rappels
    /// de contrats finis (`lignes_des_versements`), dans l'ordre de l'ecran (`engagement::etats::cartes_de_l_ecran`) ; et
    /// chaque carte dont la ligne refuse, a part, avec son refus.
    fn lignes_du_mois(&mut self, le_mois: Mois) -> R<LignesDuMois> {
        // Le jour ou partent les documents de chaque salarie du mois, lu une fois : chacune de ses lignes le dit.
        let attentes = crate::documents::pas_encore(self.ctx, le_mois, &self.departs()?, None)?;
        let mut out = self.lignes_des_engagements(le_mois, None, Some(&attentes))?;
        let versements = self.lignes_des_versements(le_mois, None, Some(&attentes))?;
        out.lignes.extend(versements.lignes);
        out.refusees.extend(versements.refusees);
        Ok(out)
    }

    /// LA LIGNE DE CHAQUE VERSEMENT DE RAPPELS D'UN CONTRAT FINI DE `mois` (`engagement::etats::CarteDeVersement`) : sa
    /// carte se ferme et s'ouvre comme celle d'un engagement, avec ses gestes (`GestesDeLaCarte::du_versement`). Le contrat
    /// est fini : sa DPAE et son contrat sont d'avant ; ce qui part ce mois-ci est le bulletin du versement, avec les
    /// documents du mois (`envois::journal::versions_du_mois`), et sa DSN. Avec `seule`, celle de la carte de cette
    /// adresse, lue seule (`engagement::etats::versement_a_l_adresse`). `du_mois` : l'attente des documents de chaque
    /// salarie du mois (`documents::pas_encore`), deja lue ; aucun : celle des seuls salaries de ces versements.
    fn lignes_des_versements(&mut self, mois: Mois, seule: Option<&engagement::stock::AdresseDeLaCarte>, du_mois: Option<&HashMap<IdSalarie, crate::documents::AttenteDesDocuments>>) -> R<LignesDuMois> {
        let versements: Vec<(engagement::etats::CarteDeVersement, engagement::stock::AdresseDeLaCarte)> = match seule {
            Some(a) => engagement::etats::versement_a_l_adresse(self.ctx, mois, a)?.map(|v| (v, a.clone())).into_iter().collect(),
            None => engagement::etats::cartes_de_l_ecran(self.ctx, mois)?.versements,
        };
        let mut out = LignesDuMois::default();
        if versements.is_empty() {
            return Ok(out);
        }
        let departs = self.departs()?;
        let signee = crate::contrats::signature_posee(self.ctx)?;
        let leurs;
        let attentes = match du_mois {
            Some(d) => d,
            None => {
                let salaries: Vec<IdSalarie> = versements.iter().map(|(v, _)| v.salarie.clone()).collect();
                leurs = crate::documents::pas_encore(self.ctx, mois, &departs, Some(&salaries))?;
                &leurs
            }
        };
        for (v, id) in versements {
            // UNE LIGNE QUI REFUSE reste sur sa carte : les autres se lisent. Seul le disque qui refuse remonte.
            match self.ligne_du_versement(mois, &v, &id, &departs, signee, attentes.get(&v.salarie).cloned()) {
                Ok(l) => out.lignes.push(l),
                Err(e) if e.vient_du_disque() => return Err(e),
                Err(refus) => out.refusees.push(LigneRefusee::Versement { gestes: Box::new(crate::mois::gestes_du_versement(&v, mois, &id)), adresse: id, refus }),
            }
        }
        Ok(out)
    }

    /// La ligne du versement de rappels `v` de `mois`, d'adresse `id` (`lignes_des_versements`) ; `attente` : celle des
    /// documents de son salarie (`documents::pas_encore`).
    fn ligne_du_versement(&self, mois: Mois, v: &engagement::etats::CarteDeVersement, id: &engagement::stock::AdresseDeLaCarte, departs: &engagement::departs::Departs, signee: bool, attente: Option<crate::documents::AttenteDesDocuments>) -> R<Ligne> {
        {
            let c = &v.carte;
            // Un contrat fini a son debut et sa fin (`engagement::etats::cartes_de_l_ecran`) : sans eux, c'est un defaut.
            let borne = |quoi: &str| {
                erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Le contrat fini n° {} de {} ne dit pas {}."), v.numero, self.ctx.nomme(&v.salarie), quoi))
            };
            let debut = c.debut.ok_or_else(|| borne("son premier jour"))?;
            let fin = c.fin.ok_or_else(|| borne("son dernier jour"))?;
            let valide = engagement::etats::valide_du_versement(self.ctx, &v.salarie, &v.numero, mois)?;
            let etablissement = nic_de_l_engagement_ecrit(self.ctx, &valide.objet().brut)?;
            let libelle_nature = match c.nature {
                Some(n) => Some(n.proprietes()?.libelle.clone()),
                None => None,
            };
            let fait = v.versement.valide.as_ref();
            // SES DOCUMENTS : le dernier envoi des documents de ce mois pour ce contrat ; parti avant la validation
            // presente du versement, il est a renvoyer.
            let documents_le = departs
                .de(&v.salarie, &v.numero)
                .iter()
                .filter(|d| d.envoi == engagement::departs::Envoi::Documents && d.mois == Some(mois) && d.par.is_none())
                .map(|d| d.le)
                .max();
            let caduc = match (fait, documents_le) {
                (Some(f), Some(le)) => le < socle::paris::InstantOuJour::from(f.le),
                _ => false,
            };
            let mut etats = Etats::sans_envoi();
            // Le versement paie un travail deja fait, mais ses documents partent avec ceux de son salarie : s'ils attendent
            // le dernier jour de son travail du mois, il attend avec eux.
            // Un versement de rappels n'a pas d'AER : elle vient avec le contrat du mois.
            etats.documents = etat_documents(documents_le, caduc, &[], attente);
            let vue = Vue {
                salarie: Some(v.salarie.clone()),
                nom: self.ctx.salaries.get(&v.salarie).map(|f| super::nom_a_l_ecran(f, &v.salarie)),
                spectacle: None,
                libelle_nature,
                numero: Some(v.numero.clone()),
                bornes: Some(PeriodeOuverte::du(debut, Some(fin))?),
                etablissement,
                echeances: None,
                valide: fait.map(|f| f.le),
                contrat: ContratDit::Fini(ContratFini { depuis: debut.mois_civil(), jusqu_a: fin.mois_civil() }),
                pieces: vec!["bulletin"],
                etats,
                a_completer: None,
            };
            let modifiee = v.versement.brouillon.as_ref().is_some_and(|b| b.mois == mois);
            Ligne::de(vue, mois, None, id.clone(), c.debut_lu(), signee, modifiee, self.ctx.aujourdhui)
        }
    }

    /// LA LIGNE DE L'ENGAGEMENT `numero` (de `salarie`, quand il est dit) de `le_mois`, telle que `etat_par_engagement` la
    /// rend : ce qui vaut pour le mois entier (ses paies, les etats de ses envois) se lit comme pour l'ecran du mois, et
    /// seule cette ligne se construit. Aucune : le mois ne la montre pas. Refus : celui de sa ligne.
    pub(crate) fn ligne_d_un_engagement(&mut self, le_mois: Mois, numero: &NumeroContrat, salarie: Option<&IdSalarie>) -> R<Option<Ligne>> {
        self.lignes_des_engagements(le_mois, Some(Seule::Contrat(numero, salarie)), None)?.la_seule()
    }

    /// LA LIGNE DE LA CARTE D'ADRESSE `id` de `le_mois` (`CarteRendue::de`) : celle de son engagement, ou de son versement
    /// de rappels, que son adresse dit ; aucune : le mois ne la montre pas. Refus : celui de sa ligne.
    fn ligne_de_la_carte(&mut self, le_mois: Mois, id: &engagement::stock::AdresseDeLaCarte) -> R<Option<Ligne>> {
        match id.sorte {
            engagement::stock::SorteDeCarte::Engagement => self.lignes_des_engagements(le_mois, Some(Seule::Carte(id)), None)?.la_seule(),
            engagement::stock::SorteDeCarte::Versement => self.lignes_des_versements(le_mois, Some(id), None)?.la_seule(),
        }
    }

    /// Les lignes des engagements de `le_mois`, et a part chaque carte qui ne se lit pas ou dont la ligne refuse, avec
    /// son refus (`LignesDuMois`) ; avec `seul`, celle de ce contrat ou de cette carte, et elle seule. `du_mois` :
    /// l'attente des documents de chaque salarie du mois (`documents::pas_encore`), deja lue ; aucun : celle des seuls
    /// salaries des lignes demandees.
    fn lignes_des_engagements(&mut self, le_mois: Mois, seul: Option<Seule<'_>>, du_mois: Option<&HashMap<IdSalarie, crate::documents::AttenteDesDocuments>>) -> R<LignesDuMois> {
        let mois = le_mois;
        let stock = engagement::stock::Stock::du_dossier(&self.ctx.racine, &self.ctx.lu.catalogues)?;
        let mut out = LignesDuMois::default();
        // UN MOIS SANS ENGAGEMENT N'EST PAS UNE ERREUR.
        if !stock.a_une_saisie(le_mois)? {
            return Ok(out);
        }
        // UNE CARTE QUI NE SE LIT PAS (`engagement::stock::CarteRefusee`) n'a pas de ligne : son refus est le sien, et
        // celui d'elle seule.
        for c in stock.refusees_du_mois(le_mois)? {
            let elle = match seul {
                None => true,
                Some(Seule::Contrat(n, qui)) => c.objet.carte().numero.as_ref() == Some(n) && qui.is_none_or(|q| c.objet.carte().salarie.as_ref() == Some(q)),
                Some(Seule::Carte(i)) => c.adresse.as_ref() == Some(i),
            };
            if elle {
                out.refusees.push(LigneRefusee::Engagement(c));
            }
        }
        if seul.is_some() && !out.refusees.is_empty() {
            return Ok(out);
        }
        // Valide, ou parti : la date de la validation (`engagement::etats`), engagement par engagement, chacun avec
        // l'adresse de sa carte (`engagement::stock::AdresseDeLaCarte`).
        let etats_eng = self.etats_du_mois(le_mois)?;
        let ids = stock.adresses_du_mois(le_mois)?;
        let departs = self.departs()?;
        let signee = crate::contrats::signature_posee(self.ctx)?;
        // Les rangs des lignes demandees : toutes, ou celles de `seul`.
        let cibles: Vec<usize> = etats_eng
            .iter()
            .zip(&ids)
            .enumerate()
            .filter(|(_, (e, id))| {
                let carte = &e.objet().brut.saisie.carte;
                match seul {
                    None => true,
                    Some(Seule::Contrat(n, qui)) => carte.numero.as_ref() == Some(n) && qui.is_none_or(|q| carte.salarie.as_ref() == Some(q)),
                    Some(Seule::Carte(i)) => *id == i,
                }
            })
            .map(|(j, _)| j)
            .collect();
        // Le mois entier se lit pour l'ecran du mois ; une ligne seule, avec les seules cartes de son salarie
        // (`saisie_des_seules`).
        let s = match seul {
            None => self.charger_saisie(mois)?,
            Some(_) => Rc::new(self.saisie_des_seules(mois, &cibles)?),
        };
        // L'attente des documents de chaque salarie (`documents::pas_encore`) : celle du mois, deja lue ; pour une ligne
        // seule, celle des seuls salaries de ses cartes, sur leurs paies validees du mois.
        let leurs;
        let attentes = match du_mois {
            Some(d) => d,
            None => {
                let salaries: Vec<IdSalarie> = cibles.iter().filter_map(|j| etats_eng[*j].objet().carte().salarie.clone()).collect();
                leurs = crate::documents::pas_encore(self.ctx, mois, &departs, Some(&salaries))?;
                &leurs
            }
        };
        let restent = crate::documents::papiers_restants(self.ctx, mois)?;
        // Chaque ligne porte `engagement` : l'adresse de sa carte. Un engagement auquel il manque un fait a sa ligne a lui
        // (`ligne_a_completer`) ; les autres retrouvent leur paie dans la saisie du mois, a leur rang. UNE LIGNE QUI
        // REFUSE reste sur sa carte, avec son refus : les autres se lisent. Seul le disque qui refuse remonte.
        for (j, (e, id)) in etats_eng.iter().zip(&ids).enumerate() {
            if !cibles.contains(&j) {
                continue;
            }
            match self.ligne_de_l_engagement(le_mois, j, e, id, &s, attentes, &restent, &departs, signee) {
                Ok(l) => out.lignes.push(l),
                Err(refus) if refus.vient_du_disque() => return Err(refus),
                Err(refus) => out.refusees.push(LigneRefusee::Engagement(engagement::stock::CarteRefusee { objet: e.objet().clone(), adresse: Some(id.clone()), refus, attend_son_numero: false })),
            }
        }
        Ok(out)
    }

    /// LA LIGNE DE L'ENGAGEMENT `e` (de rang `j` dans `le_mois`, d'adresse `id`), depuis la saisie du mois `s`
    /// (`lignes_des_engagements`) : ce qui la fait refuser n'est qu'a elle.
    #[allow(clippy::too_many_arguments)]
    fn ligne_de_l_engagement(&mut self, le_mois: Mois, j: usize, e: &engagement::etats::Etat, id: &engagement::stock::AdresseDeLaCarte, s: &SaisieMois, attentes: &HashMap<IdSalarie, crate::documents::AttenteDesDocuments>, restent: &HashMap<IdSalarie, Vec<crate::documents::PapierDuMois>>, departs: &engagement::departs::Departs, signee: bool) -> R<Ligne> {
        let mois = le_mois;
        let g = self.globales()?;
        {
            if let Some(Some(manque)) = s.manques.get(j) {
                let vue = self.ligne_a_completer(mois, e.objet(), &manque.phrase, departs)?;
                return Ligne::de(vue, le_mois, None, id.clone(), e.objet().carte().debut_lu(), signee, false, self.ctx.aujourdhui);
            }
            // Un engagement ecrit qui ne manque de rien a sa paie dans la saisie du mois (`saisie_chargee`, les memes
            // engagements dans le meme ordre), ou le refus de sa lecture ; ne pas la trouver est un defaut du logiciel.
            let p = match s.paies.get(j) {
                Some(Some(p)) => p.as_ref().map_err(Clone::clone)?,
                _ => return Err(erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("L'engagement de {} n'a pas sa paie dans la saisie du mois."), engagement::etats::qui_de(self.ctx, e.objet())))),
            };
            let cle = p.salarie.id.clone();
            // CE QUI EST A REFAIRE : le present compare a la version sur laquelle chaque envoi est parti.
            let refaire = self.a_refaire_du_mois(mois, e, departs)?;
            let sal = &p.salarie;
            let nat = p.engagement.nat()?;
            let spectacle = match &p.spectacle {
                Some(s) => Some(s.titre.exigee(s, droit::fiche::CaseSpectacle::Titre)?.clone()),
                None => None,
            };
            let mois_du_contrat = p.engagement.mois_du_contrat()?;
            let (Some(&depuis), Some(&jusqu_a)) = (mois_du_contrat.first(), mois_du_contrat.last()) else {
                return Err(erreur(Classe::Manque, socle::fichiers::trop_courte("les mois du contrat")));
            };
            let place = p.engagement.place_du_mois()?;
            // Son etablissement (NIC) : la DSN qui le porte.
            let etablissement = nic_de_l_engagement(self.ctx, e)?;
            // SES PAPIERS A SIGNER, leur seule decision.
            let papier = papiers_de(self.ctx, self.compagnie, e, departs)?;
            let papier = papier.as_ref();
            // LES ECHEANCES de l'engagement : sa DPAE (L. 1221-10) et la remise de son contrat (L. 1242-13, ou la couche
            // de la convention), `droit::echeances`. Les documents n'en ont pas : chaque compagnie les envoie quand elle
            // veut, souvent apres la DSN qui fait remonter l'AER. Un mois passe lu a l'ouverture (`ecrit`) ne les demande pas.
            let echeances = if self.ecrit { None } else { Some(Echeances::de(self.ctx, p, papier)?) };
            // REPRIS D'UN ANCIEN LOGICIEL : la carte le dit (`engagement::importe::vient_d_un_ancien_logiciel`).
            let repris = engagement::importe::vient_d_un_ancien_logiciel(&self.ctx.lu, &p.engagement.salarie, p.engagement.contrat().debut(), p.engagement.numero.as_ref())?;
            // SIGNE AILLEURS : son contrat ecrit ne se fait pas signer ici, ses avenants si (`engagement::signe_ailleurs`).
            let ailleurs = engagement::signe_ailleurs(&self.ctx.lu, &p.engagement)?;
            // ECRIT : le contrat de cet engagement se fait signer ici (`engagement::contrat_a_signer`).
            let contrat = ContratDit::Complet(ContratComplet {
                place,
                chevrons: super::mois::chevrons_dits(&p.engagement)?,
                depuis,
                jusqu_a,
                repris,
                ecrit: engagement::contrat_a_signer(&self.ctx.lu, &p.engagement)?,
                ailleurs,
                dossier: ailleurs.then(|| crate::gestes::signature::contrat_signe_dit(self.ctx, &cle, p.engagement.contrat().debut())).transpose()?,
                anterieur: engagement::stock::Stock::du_dossier(&self.ctx.racine, &self.ctx.lu.catalogues)?.commence_avant_le_logiciel(p.engagement.contrat().debut(), le_mois),
                sans_dpae: nat.sans_dpae(),
            });
            // CE QUE CE SALARIE RECOIT POUR CETTE PAIE : le bulletin s'il y a une paie, le certificat Conges Spectacles
            // du contrat declare a la caisse qui finit (`crate::dossier_salarie::certificats_dus`), l'AER Cinema
            // Spectacle qui lui est due (`aer::due`). L'etape « Documents » du mois les nomme d'apres ceci, et rien d'autre.
            let mut pieces: Vec<&'static str> = Vec::new();
            if !p.engagement.sans_paie() {
                pieces.push("bulletin");
            }
            if matches!(place, engagement::PlaceDuMois::Seul | engagement::PlaceDuMois::Dernier) && p.declaree_a_la_caisse_des_conges()? {
                pieces.push("certificat_cs");
            }
            if documents::aer::due(p)? {
                pieces.push("aer");
            }
            // LA DPAE DE CET ENGAGEMENT : partie (`departs`), et ce qui en est revenu (la ligne qui la porte, par le numero du
            // contrat). Refusee au bilan, elle n'est pas partie ; la ligne dit quand elle a ete refusee.
            let numero = p.engagement.numero.as_ref();
            // Le contrat tel que le journal le designe (`envois::etats::Paire`).
            let k: etats::Paire = (cle.clone(), numero.cloned());
            let mut dpae_v = g.dpae.get(&k);
            let mut partie_le = match numero {
                Some(n) => departs.de(&p.salarie.id, n).iter().filter(|d| d.envoi == engagement::departs::Envoi::Dpae).map(|d| d.le.clone()).max(),
                None => None,
            };
            // UNE DATE D'EMBAUCHE CHANGEE depuis la version sur laquelle la DPAE est partie (`ARefaire::Dpae`) : la DPAE de
            // l'ancienne date vaut-elle (`crate::regularisation::dpae_d_une_date_changee`) ?
            let mut date_changee = None;
            if let Some(avant) = debut_declare(&refaire) {
                let (vaut, phrase) = crate::regularisation::dpae_d_une_date_changee(avant, p.engagement.contrat().debut())?;
                if !vaut {
                    dpae_v = None;
                    partie_le = None;
                }
                date_changee = Some(DateChangee { avant, vaut, phrase });
            }
            let refusee = dpae_v.is_some_and(|d| d.refusee);
            let fait = match partie_le {
                Some(le) => Some(le),
                None if refusee => dpae_v.map(|d| d.quand),
                None => None,
            };
            // A DECLARER : son embauche est de celles que la DPAE du mois depose (`embauche_due`, la seule regle, que lit
            // aussi la liste du mois, `embauches_a_declarer`).
            let a_declarer = match e.valide() {
                Some(v) => self.embauche_due(le_mois, v, &|| Ok(Some(p.clone())), departs)?.is_some_and(|d| numero == Some(&d.numero)),
                None => false,
            };
            let dpae = EtatDpae {
                date_changee,
                a_declarer,
                fait,
                au_journal: dpae_v.and_then(|d| d.mois),
                passee: dpae_v.is_some_and(|d| d.passee),
                refusee,
                anomalies: dpae_v.map(|d| d.anomalies.clone()),
                certifiee: dpae_v.and_then(|d| d.certifiee.clone()),
            };
            let mut signature = etat_signature(papier, g.avenants.get(&k), ailleurs);
            // EN SAISIE, aucune decision sur ses papiers (`papiers_de`) : ce qui est deja parti de son contrat se lit
            // comme sur un engagement a completer.
            if let (None, Some(n)) = (papier, numero) {
                (signature.fait, signature.par) = contrat_parti_en_saisie(departs, &cle, n);
            }
            // UN CDI EN COURS N'A PAS D'ETAT DE CONTRAT MENSUEL.
            if nat.mensuelle() && nat.duree_indeterminee && matches!(place, engagement::PlaceDuMois::Dernier | engagement::PlaceDuMois::Milieu) {
                let signe_en = match signature.recu {
                    Some(r) => r.jour_de_paris().mois_civil(),
                    None => depuis,
                };
                signature.cdi_en_cours = Some(CdiEnCours { signe_en });
            }
            // LES DOCUMENTS DE CET ENGAGEMENT, pour ce mois : son dernier envoi (`departs`), et son bulletin a refaire.
            let documents_le = p.engagement.numero.as_ref().and_then(|n| {
                departs.de(&p.salarie.id, n).iter().filter(|d| d.envoi == engagement::departs::Envoi::Documents && d.mois == Some(le_mois) && d.par.is_none()).map(|d| d.le).max()
            });
            let bulletin = refaire.iter().any(|a| matches!(a, ARefaire::Bulletin { mois: m, .. } if *m == mois));
            // L'attente des documents de son salarie, la meme pour toutes ses lignes du mois (`documents::pas_encore`).
            let documents = etat_documents(documents_le, bulletin, restent.get(&cle).map_or(&[], Vec::as_slice), attentes.get(&cle).cloned());
            let vue = Vue {
                salarie: Some(cle.clone()),
                nom: Some(super::nom_a_l_ecran(sal, &cle)),
                spectacle,
                libelle_nature: Some(nat.libelle.clone()),
                numero: p.engagement.numero.clone(),
                bornes: Some(p.engagement.contrat()),
                etablissement,
                echeances,
                valide: e.valide().map(|v| v.le()),
                contrat,
                pieces,
                etats: Etats { dpae, signature, documents },
                a_completer: None,
            };
            // SES VERSIONS : un engagement modifie apres un envoi le dit sous sa carte ; ses versions se lisent quand on les ouvre.
            let frise = match e.valide() {
                Some(v) => engagement::versions::ligne_des_versions(self.ctx, self.compagnie, v, departs, le_mois)?,
                None => None,
            };
            let brouillon = e.objet().brut.brouillon.as_ref().filter(|b| b.mois == le_mois);
            let ligne = Ligne::de(vue, le_mois, frise, id.clone(), e.objet().carte().debut_lu(), signee, brouillon.is_some(), self.ctx.aujourdhui)?;
            Ok(match brouillon {
                Some(b) => Ligne { debut_montre: b.carte.debut_lu(), ..ligne },
                None => ligne,
            })
        }
    }

    /// LA LIGNE D'UN ENGAGEMENT AUQUEL IL MANQUE UN FAIT : rien ne se calcule sur lui ; il dit qui, quand, ce qui lui
    /// manque, et ce qui est deja parti de lui (`departs`). Ses carres disent « à compléter » (`Point::de`), sauf ce qui
    /// est parti. L'engagement se lit tel que sa saisie l'ecrit (`Objet::vue`).
    fn ligne_a_completer(&mut self, lu: Mois, o: &engagement::stock::Objet, manque: &str, departs: &engagement::departs::Departs) -> R<Vue> {
        let Some(e) = o.vue(lu, &self.ctx.lu.catalogues)? else {
            return Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un engagement du mois ne se lit pas dans ce mois.")));
        };
        let cle = e.salarie.clone();
        // Un salarie qu'aucune fiche ne porte se nomme par sa cle.
        let nom = cle.as_ref().map(|c| match self.ctx.salaries.get(c) {
            Some(f) => super::nom_a_l_ecran(f, c),
            None => c.to_string(),
        });
        let spectacle = match e.spectacle.as_deref().filter(|s| !s.is_empty()) {
            Some(s) => match self.ctx.spectacle(s)?.titre.dite() {
                Some(t) => Some(t.clone()),
                None => Some(s.to_string()),
            },
            None => None,
        };
        let libelle_nature = match e.nature {
            Some(n) => Some(n.proprietes()?.libelle.clone()),
            None => None,
        };
        let debut_du_contrat = match o.premier_mois() {
            m if m == lu => DebutDansLeMois::CeMois,
            _ => DebutDansLeMois::Avant,
        };
        let debut = e.debut_lu();
        let anterieur = if let Some(d) = debut { engagement::stock::Stock::du_dossier(&self.ctx.racine, &self.ctx.lu.catalogues)?.commence_avant_le_logiciel(d, lu) } else { false };
        let numero = e.numero.clone();
        // CE QUI EST DEJA PARTI DE LUI (`departs`, par son numero) : sa DPAE (refusee au bilan, elle n'est pas partie) et
        // son contrat restent faits ; le reste attend qu'il soit complet (`Point::de`).
        let mut etats = Etats::sans_envoi();
        if let (Some(c), Some(n)) = (cle.as_ref(), numero.as_ref()) {
            let partis = departs.de(c, n);
            let le = |envoi: engagement::departs::Envoi| partis.iter().filter(|d| d.envoi == envoi).map(|d| d.le.clone()).max();
            let g = self.globales()?;
            etats.dpae.fait = le(engagement::departs::Envoi::Dpae);
            let au_journal = g.dpae.get(&(c.clone(), Some(n.clone())));
            etats.dpae.refusee = au_journal.is_some_and(|d| d.refusee);
            etats.dpae.au_journal = au_journal.and_then(|d| d.mois);
            (etats.signature.fait, etats.signature.par) = contrat_parti_en_saisie(departs, c, n);
        }
        Ok(Vue {
            salarie: cle,
            nom,
            spectacle,
            libelle_nature,
            numero,
            // Ses dates sont les cases de sa saisie (`ContratACompleter`), pas la periode d'un contrat.
            bornes: None,
            etablissement: None,
            echeances: None,
            valide: None,
            contrat: ContratDit::ACompleter(ContratACompleter { debut: debut_du_contrat, debut_lu: debut, fin_ecrite: e.fin, repris: false, anterieur, sans_dpae: nature_sans_dpae(&e)?, ecrit: nature_au_contrat_ecrit(&e)? }),
            pieces: Vec::new(),
            etats,
            a_completer: Some(manque.to_string()),
        })
    }

    // ------------------------------------------------------ les fichiers deposables

    /// `fichiers_deposables` : les fichiers d'un mois qu'on peut deposer, par
    /// acte, le dernier ecrit en tete.
    pub(crate) fn fichiers_deposables(&mut self, mois: Mois) -> R<Rc<Deposables>> {
        if let Some(v) = self.fichiers.get(&mois) {
            return Ok(v.clone());
        }
        // Les declarations deposables (la DSN, la DPAE) se rangent dans les sorties du mois.
        let sorties = documents::sorties_du_mois::SortiesDuMois::du_mois(self.racine(), mois)?;
        let noms = sorties.noms(documents::DossierDuMois::Sorties)?;
        let rendu = if noms.is_empty() {
            Deposables::default()
        } else {
            let mut tous: Vec<(String, PathBuf)> = Vec::new();
            for n in noms {
                let chemin = sorties.fichier_liste(documents::DossierDuMois::Sorties, &n)?;
                tous.push((n.texte().to_string(), chemin));
            }
            // L'ORDRE NE DEPEND PAS DE L'HEURE D'UN FICHIER (deux rejeux, deux machines, le meme ordre) : il se lit
            // dans ce que le moteur sait de chacun (`ordre_de_depot`).
            let ranger = |v: Vec<&(String, PathBuf)>| -> R<Vec<Deposable>> {
                let mut ranges = v.into_iter().map(|f| Ok((ordre_de_depot(self.racine(), &f.0, &f.1)?, f))).collect::<R<Vec<_>>>()?;
                ranges.sort_by(|a, b| a.0.cmp(&b.0));
                Ok(ranges.into_iter().map(|(_, (_, chemin))| Deposable { chemin: chemin.clone() }).collect())
            };
            let dsn: Vec<_> = tous.iter().filter(|f| a_l_extension(&f.0, ".dsn")).collect();
            let dpae: Vec<_> = tous
                .iter()
                .filter(|f| {
                    matches!(documents::SorteDePieceProduite::du_nom(&f.0), Some((documents::SorteDePieceProduite::Dpae, _)))
                        && a_l_extension(&f.0, ".txt")
                        && !radical(&f.0).ends_with("_recapitulatif")
                })
                .collect();
            Deposables { dsn: ranger(dsn)?, dpae: ranger(dpae)? }
        };
        let rendu = Rc::new(rendu);
        self.fichiers.insert(mois, rendu.clone());
        Ok(rendu)
    }

    // ----------------------------------------------------- l'annule-et-remplace

    /// `limite` : le dernier jour ou un annule-et-remplace est admis, jusqu'a minuit : la veille de l'echeance de depot
    /// (`echeance_dsn::Echeance::veille`, reportee comme elle).
    pub(crate) fn limite(&self, mois: Mois) -> R<Jour> {
        let e = declarations::echeance_dsn::de_la_compagnie(self.ctx, mois)?;
        e.veille()
    }

    /// Le refus d'un annule-et-remplace du mois apres sa `limite` (cahier technique DSN §1.4.2) ; `Ok` jusqu'a elle.
    pub(crate) fn refuser_si_hors_delai(&self, mois: Mois) -> R<()> {
        let limite = self.limite(mois)?;
        if self.ctx.aujourdhui <= limite {
            return Ok(());
        }
        Err(erreur(
            Classe::AnnuleRemplaceHorsDelai,
            format!(
                "La DSN de {} est déjà partie, et l'annule-et-remplace n'est plus admis depuis le {} à minuit (veille de l'échéance, cahier technique DSN §1.4.2). Ce qui a changé dans ce mois part dans la DSN d'un mois suivant, en correction. Rien ne part.",
                mois,
                limite.jj_mm_aaaa()
            ),
        ))
    }

    /// Le plus haut ordre porte par ces depots reels du mois (`depots_reels`) ; `None` s'il n'y en a pas.
    pub(crate) fn dernier_ordre(&self, mois: Mois, faits: &[envois::journal::Ligne]) -> R<Option<NumeroDOrdre>> {
        Ok(faits.iter().map(|l| self.ordre_de_la_ligne(mois, l)).collect::<R<Vec<NumeroDOrdre>>>()?.into_iter().max())
    }

    /// Le rang d'un depot reel du journal : l'ordre que sa ligne porte (S20.G00.05.004 du fichier parti, noté au depot).
    pub(crate) fn ordre_de_la_ligne(&self, mois: Mois, l: &envois::journal::Ligne) -> R<NumeroDOrdre> {
        let refus = || Echec {
            a_part: Some(socle::echec::Lieu { fichier: Some(envois::journal::DEPOTS), cle: Some("ordre".to_string()), ..Default::default() }.into()),
            ..erreur(
                Classe::Illisible,
                format!(socle::du_logiciel!("Un dépôt réel de la DSN de {} ne porte pas son ordre (S20.G00.05.004) dans le journal des envois : le rang d'un annule-et-remplace ne se devine pas."), mois),
            )
        };
        l.dsn().and_then(|e| e.detail.ordre).ok_or_else(refus)
    }

    /// `depots_reels` : les depots REELS de DSN mensuelle du mois que la
    /// plate-forme a pris et qu'aucun bilan n'a refuses (les lignes du journal des envois, telles qu'elles sont).
    pub(crate) fn depots_reels(&mut self, mois: Mois, nic: Option<&Nic>) -> R<Vec<envois::journal::Ligne>> {
        let lignes = self.lignes()?;
        let reels = envois::journal::filtrer(&lignes, Some(documents::Acte::Dsn), Some(mois), Some(socle::mode::Mode::Reel));
        let mut out = Vec::new();
        for l in etats::de_l_etablissement(reels, nic, self.nic().as_ref()) {
            if !l.accepte() || l.signalement() || etats::refuse_par_un_retour(l) {
                continue;
            }
            // Le type de la declaration (S20.G00.05.002), que le depot note : une ligne qui ne le dit pas se refuse.
            let Some(t) = l.dsn().and_then(|e| e.detail.type_declaration) else {
                return Err(Echec {
                    a_part: Some(socle::echec::Lieu { fichier: Some(envois::journal::DEPOTS), cle: Some("type_declaration".to_string()), ..Default::default() }.into()),
                    ..erreur(Classe::Illisible, format!(socle::du_logiciel!("Un dépôt réel de la DSN de {} ne dit pas son type (S20.G00.05.002) dans le journal des envois."), mois))
                });
            };
            if t != droit::type_declaration::TypeDeLaDeclaration::Annule {
                out.push(l.clone());
            }
        }
        Ok(out)
    }

    /// Ou en est le mois vis-a-vis de
    /// l'annule-et-remplace.
    /// `nic` : l'etablissement dont on parle (`Null` : le principal).
    pub(crate) fn etat_remplacement(&mut self, le_mois: Mois, nic: Option<&Nic>) -> R<Remplacement> {
        let faits = self.depots_reels(le_mois, nic)?;
        let lim = self.limite(le_mois)?;
        let mois = le_mois;
        let admis = self.ctx.aujourdhui <= lim;
        let mut out = Remplacement {
            mois: le_mois,
            deposee: !faits.is_empty(),
            dernier_ordre: None,
            prochain_ordre: NumeroDOrdre::PREMIER,
            limite: lim,
            admis,
            saisie_modifiee: None,
            a_envoyer: false,
            phrase: None,
            // Apres la limite : la DSN suivante corrige chaque contrat dont la paie validee a change.
            corrigee_par_la_suivante: false,
        };
        let (Some(derniere), Some(dernier)) = (faits.last(), self.dernier_ordre(le_mois, &faits)?) else {
            return Ok(out);
        };
        out.dernier_ordre = Some(dernier);
        out.prochain_ordre = NumeroDOrdre::suivant(Some(dernier))?;
        // Ce que la DSN a emporte, compare au present des engagements du mois (`dsn_a_refaire`).
        let mut modifiee = false;
        if derniere.versions().is_some() {
            let etats_eng = self.etats_du_mois(le_mois)?;
            let (ctx, departs) = (self.ctx, self.departs()?);
            modifiee = dsn_a_refaire(ctx, mois, derniere, &etats_eng, &mut |e| self.a_refaire_du_mois(mois, e, &departs))?;
            out.saisie_modifiee = Some(modifiee);
        }
        // Apres la limite : les contrats dont la paie validee n'est plus celle que la DSN a declaree, et les engagements
        // retires qu'elle a declares actifs ; la DSN suivante porte leur correction d'elle-meme, choisie comme elle la
        // choisit (`engagement::etats::nombre_de_corrections`, `nombre_d_annulations`), ceux de cet etablissement seuls.
        let corriges = if admis {
            0
        } else {
            let departs = self.departs()?;
            let plusieurs = !self.ctx.entreprise_du_mois(le_mois).secondaires().is_empty();
            let voulu = nic.cloned().or_else(|| self.nic());
            let ctx = self.ctx;
            let de_l_etablissement = |o: &engagement::stock::Objet| -> R<bool> { Ok(!plusieurs || nic_de_l_engagement_ecrit(ctx, &o.brut)? == voulu) };
            let mut n = engagement::etats::nombre_de_corrections(ctx, le_mois, None, &departs, de_l_etablissement)?;
            let non_actifs = engagement::etats::non_actifs_du_mois(ctx, le_mois)?;
            if !non_actifs.is_empty() {
                let porteur = compagnie::etat_dsn::dsn_qui_porte(ctx, le_mois)?;
                n += engagement::etats::nombre_d_annulations(ctx, le_mois, &non_actifs, porteur, &departs, de_l_etablissement)?;
            }
            n
        };
        if corriges > 0 {
            modifiee = true;
            out.saisie_modifiee = Some(true);
        }
        let quand = derniere.quand().dit();
        // La limite, son jour et son heure (« le 14/12/2026 à minuit ») : l'heure dite par `HeureDuJour`.
        let jour = format!("{} {}", lim.jj_mm_aaaa(), socle::paris::HeureDuJour::MINUIT.dite());
        if corriges > 0 {
            let pluriel = if corriges > 1 { "s" } else { "" };
            out.corrigee_par_la_suivante = true;
            out.phrase = Some(format!(
                "Paie modifiée depuis la DSN du {}, après la limite de l'annule-et-remplace ({}) — {} contrat{} corrigé{} par la DSN suivante",
                quand, jour, corriges, pluriel, pluriel
            ));
            return Ok(out);
        }
        if modifiee {
            if admis {
                out.a_envoyer = true;
                out.phrase = Some(format!("Paie modifiée depuis la DSN du {} — annule-et-remplace à envoyer, jusqu'au {}", quand, jour));
            } else {
                out.phrase = Some(format!(
                    "Paie modifiée depuis la DSN du {}, après la limite de l'annule-et-remplace ({}) — la correction part dans la DSN suivante",
                    quand, jour
                ));
            }
        } else if admis {
            out.phrase = Some(format!("Une modification reste possible : la DSN refaite partira en annule-et-remplace (ordre {}), jusqu'au {}", out.prochain_ordre, jour));
        }
        Ok(out)
    }

    /// `paie_changee_depuis_l_ecriture` : `None` si la DSN mensuelle `fichier` de `le_mois` declare la paie
    /// d'aujourd'hui, sinon POURQUOI. Elle la declare tant que les bulletins du mois sont ceux qu'elle porte, compares par
    /// valeur, sans qu'aucun ne manque (`engagement::etats::bulletins_du_mois`) : une paie qui change perd son bulletin, et
    /// le suivant est un autre ; et tant qu'elle corrige des mois passes les memes versions (`depart::versions_portees`) :
    /// une correction validee apres l'ecriture du fichier le rend perime comme une paie du mois qui change. Une note qui ne
    /// dit pas ses bulletins ou son etablissement (ecrite avant de les noter) est a refaire. Le journal des ecritures
    /// (`compagnie::pieces_ecrites`) se lit tel qu'il est.
    pub(crate) fn paie_changee_depuis_l_ecriture(&self, le_mois: Mois, fichier: &Path) -> R<Option<String>> {
        // SANS NOTE, LE MOTEUR NE SAIT PAS : il ne compare pas les dates des fichiers. Une fictive livree, decompressee
        // chez un visiteur, a des dates de fichier qui ne disent rien de l'ordre ou elle a ete ecrite.
        let Some(n) = compagnie::pieces_ecrites::piece_notee(self.racine(), fichier)? else { return Ok(None) };
        let changee = Some(format!("l'engagement a changé depuis que ce fichier a été écrit (le {})", n.quand.dit()));
        let (Some(portes), Some(trace)) = (n.bulletins.as_ref(), n.dsn.as_ref()) else { return Ok(changee) };
        let departs = self.departs()?;
        let du_mois = engagement::etats::bulletins_du_mois(self.ctx, self.compagnie, le_mois, &departs)?;
        if !du_mois.manquent.is_empty() || du_mois.faits != *portes {
            return Ok(changee);
        }
        let regs = declarations::produire_regularisations::regularisations_pour(self.ctx, self.compagnie, le_mois, &departs)?.portees;
        if n.versions_portees.as_ref() != Some(&crate::gestes::depart::versions_portees(self.ctx, &regs, &trace.etablissement)?) {
            return Ok(changee);
        }
        Ok(None)
    }

    // ----------------------------------------------------------- les groupes

    /// LE CHEMIN DU FICHIER A DEPOSER (`quoi` : DPAE ou DSN) : ou il en est (ecrite, en test, testee, test refuse,
    /// paie changee), le fichier, et ce qu'un test refuse a dit ; `None` sans fichier a deposer, ou s'il est deja parti.
    /// `nic` : pour la DSN d'une compagnie a plusieurs etablissements, celle de cet etablissement (S21.G00.11.001, tel
    /// que sa fabrication l'a note : `pieces_ecrites::trace_de_la_dsn`) ; aucun : le premier fichier, quel qu'il soit.
    fn chemin_de_depot(&mut self, le_mois: Mois, quoi: &str, nic: Option<&Nic>) -> R<Option<(EtapeDuDepot, Deposable, Option<String>)>> {
        // « Ecrite » pour une DSN : le meme critere que l'horloge, l'accueil et les rappels (`depart::mois_ecrit`,
        // la DSN mensuelle notee au journal des ecritures), pas un fichier pose dans `sorties/<mois>/`. Un mois passe lu a
        // l'ouverture (`ecrit`) ne demande que ce qui reste, pas le geste qui l'ouvre.
        if self.ecrit || (quoi == DSN && !crate::gestes::depart::mois_ecrit(self.racine(), le_mois)?) {
            return Ok(None);
        }
        let fichiers = self.fichiers_deposables(le_mois)?;
        let mut trouve = None;
        for f in fichiers.de(quoi) {
            let de_l_etablissement = match (quoi == DSN, nic) {
                (true, Some(n)) => compagnie::pieces_ecrites::trace_de_la_dsn(self.racine(), &f.chemin)?.is_some_and(|t| t.etablissement == *n),
                // Une DPAE, ou une DSN sans etablissement demande : le premier fichier, quel qu'il soit.
                (true, None) | (false, Some(_)) | (false, None) => true,
            };
            if de_l_etablissement {
                trouve = Some(f.clone());
                break;
            }
        }
        let Some(premier) = trouve else {
            return Ok(None);
        };
        let chemin = premier.chemin.clone();
        let lignes = self.lignes()?;
        let empreinte = envois::journal::empreinte_fichier(&chemin).map_err(|m| m.reclasser(Classe::FichierAbsent))?;
        let acte = if quoi == DSN { documents::Acte::Dsn } else { documents::Acte::Dpae };
        if etats::deja_depose(&lignes, acte, &empreinte).is_some() {
            return Ok(None);
        }
        let nom = NomDeFichier::du(&chemin)?;
        let r = etats::repetition(&lignes, acte, &empreinte, &nom);
        let etape = if quoi == DSN && self.paie_changee_depuis_l_ecriture(le_mois, &chemin)?.is_some() {
            EtapeDuDepot::PaieChangee
        } else {
            EtapeDuDepot::Test(r.etat)
        };
        // UN TEST REFUSE SE DIT AVEC SES ANOMALIES, la ou l'on propose d'envoyer : le code et le message du bilan.
        let refus = r.motif.as_deref().filter(|_| etape == EtapeDuDepot::Test(etats::EtatDuTest::TestRefuse)).map(|m| m.trim_end_matches('.').to_string());
        Ok(Some((etape, premier, refus)))
    }

    /// LE GESTE d'une case a faire qui depose (DPAE, DSN), une fois sa declaration ecrite : la charge du depot qui la
    /// designe (`depots::designee` : le mois, l'etablissement, les embauches que le fichier ecrit declare) ; sinon `defaut`.
    fn action_de_depot(&mut self, le_mois: Mois, quoi: &str, nic: Option<&Nic>, defaut: Option<Action>) -> R<(Option<Action>, Option<String>)> {
        let Some((etape, fichier, refus)) = self.chemin_de_depot(le_mois, quoi, nic)? else { return Ok((defaut, None)) };
        let mut charge = Designation::du_mois(if quoi == DSN { Quoi::Dsn } else { Quoi::Dpae }, le_mois);
        if quoi == DSN {
            charge.etablissement = nic.cloned();
        }
        if quoi == DPAE {
            let a = crate::depots::apercu_depot_dpae(self.ctx, &fichier.chemin)?;
            // La DPAE s'ecrit depuis des engagements valides : chacune de ses embauches a sa fiche et son contrat.
            let designee = |e: crate::depots::EmbaucheDuFichier| match (e.salarie, e.numero) {
                (Some(salarie), Some(numero)) => Ok(EmbaucheDesignee { salarie, numero }),
                _ => Err(erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Une embauche de la DPAE écrite ({}) n'a pas son engagement."), e.nom))),
            };
            charge.engagements = Some(a.embauches.into_iter().map(designee).collect::<R<Vec<_>>>()?);
        }
        let nom = if quoi == DSN { "la DSN" } else { "la DPAE" };
        let deposer = |libelle: String| action(Route::DepotApercu, charge.clone(), Some(Route::Deposer), libelle);
        let action = match etape {
            // Le fichier ecrit ne declare plus la paie : la DSN se refait depuis les engagements valides, et repasse par
            // le test.
            EtapeDuDepot::PaieChangee => deposer_dsn(le_mois, nic, format!("Réécrire {}…", nom)),
            EtapeDuDepot::Test(etats::EtatDuTest::Ecrite) => deposer(format!("Tester {}…", nom)),
            EtapeDuDepot::Test(etats::EtatDuTest::EnTest) => deposer("Voir le test en cours…".into()),
            EtapeDuDepot::Test(etats::EtatDuTest::Testee) => deposer(format!("Envoyer {} testée…", nom)),
            EtapeDuDepot::Test(etats::EtatDuTest::TestRefuse) => deposer("Voir le refus du test…".into()),
        };
        Ok((Some(action), refus.map(|r| format!("test refusé : {}", r))))
    }

    /// `bilan_du_mois` : LES ETAPES DU MOIS, dans l'ordre de l'habitude (DPAE, Contrats, DSN, Documents), chacune
    /// avec les groupes que le panneau dessine (`Groupe`) : un groupe `fait` n'a pas de compte ; un groupe qui reste compte
    /// en nombre simple, avec son echeance (`texte`, et `court` sans l'annee, que la case ecrit) et le geste qu'ouvre un
    /// clic. `colonnes` : celles du mois (`colonnes`, G d'abord) ; chaque groupe nomme celles qu'il couvre, les memes d'une
    /// etape a l'autre. L'etape `suivante` est la premiere qui a quelque chose a faire de notre cote. Aucun montant : le
    /// brut n'est jamais lu.
    pub(crate) fn bilan_du_mois(&mut self, le_mois: Mois) -> R<Bilan> {
        // UN MOIS TENU AVANT CE LOGICIEL : ses etapes se sont faites ailleurs ; chaque case le dit (« mois importé »),
        // sans geste. Ce que l'import en dit (`import::mois::etapes`) se lit tel qu'il est.
        if let Some(vue) = import::mois::vue(self.ctx, le_mois)? {
            use import::mois::Teinte;
            let b = import::mois::etapes(&vue);
            let colonnes = vec!["G".to_string()];
            let etapes = ORDRE
                .iter()
                .map(|cle| {
                    let x = match cle {
                        QuelleEtape::Dpae => &b.dpae,
                        QuelleEtape::Signature => &b.signature,
                        QuelleEtape::Dsn => &b.dsn,
                        QuelleEtape::Documents => &b.documents,
                    };
                    let etat = match x.teinte {
                        Teinte::Faite => EtatCase::Fait,
                        Teinte::Refusee => EtatCase::Refuse,
                        Teinte::SansTrace => EtatCase::Information,
                    };
                    let quoi = match (&x.courte, x.teinte) {
                        (Some(c), Teinte::Refusee | Teinte::SansTrace) => format!("mois importé · {}", c),
                        _ => "mois importé".to_string(),
                    };
                    let g = Groupe::de(etat, None, String::new(), quoi, None, None).sous(&colonnes);
                    Etape { phrase: x.phrase.clone(), ..Etape::de(*cle, vec![g]) }
                })
                .collect();
            let etapes = suivante(etapes);
            let lignes = envois::journal::lu(&self.ctx.racine)?.lignes;
            let ou_en_est = OuEnEstLeMois::de(self.ctx, le_mois, &lignes, &etapes);
            return Ok(Bilan { mois: le_mois, phrase: phrase_du_mois(None, &etapes), colonnes, etapes, ou_en_est });
        }
        // LE BILAN COMPTE CHAQUE CARTE DU MOIS : une carte qui ne se lit pas y est « à compléter », et ne ferme que ses cases
        // qui attendent (`Point::refusee`) ; sa ligne la montre a sa place, avec son refus et ses gestes.
        let du_mois = self.etat_par_engagement(le_mois)?;
        let paies = &du_mois.lignes;
        let signee = crate::contrats::signature_posee(self.ctx)?;
        let echeance_de = |ps: &[&Vue], dpae: bool| -> Option<Echeance> {
            ps.iter().filter_map(|p| p.echeances.as_ref()).map(|e| if dpae { &e.dpae } else { &e.contrat }).min_by_key(|e| e.jour()).cloned()
        };

        // --- Les colonnes : chaque engagement a son point, la DSN celui de son etablissement.
        let classes = self.groupes_dsn(le_mois)?;
        // La classe d'un engagement : celle de son etablissement. Une compagnie d'un seul etablissement n'a que lui. Une
        // carte qui ne nomme pas encore son salarie, dans une compagnie de plusieurs etablissements, n'en a pas : sa DSN
        // est a completer. Un etablissement qui n'est pas de la compagnie se refuse.
        let classe_de = |p: &Vue| -> R<Option<usize>> {
            match (p.etablissement.as_ref(), classes.len()) {
                (_, 1) => Ok(Some(0)),
                (None, _) => Ok(None),
                (Some(nic), _) => match classes.iter().position(|(nics, _)| nics.iter().any(|n| n == nic)) {
                    Some(k) => Ok(Some(k)),
                    None => Err(erreur(Classe::Illisible, format!("L'établissement {} d'un engagement {} n'est pas un établissement de la compagnie : corrigez la fiche du salarié.", nic, socle::texte::de(&le_mois.libelle(socle::mois::Graphie::Accentuee))))),
                },
            }
        };
        // Les points des cartes qui ne se lisent pas suivent ceux des lignes : ils n'ont pas de `Vue`.
        let mut points: Vec<Point> = paies.iter().map(|l| Point::de(&l.vue, classe_de(&l.vue)?)).collect::<R<Vec<Point>>>()?;
        if !du_mois.refusees.is_empty() {
            let stock = engagement::stock::Stock::du_dossier(&self.ctx.racine, &self.ctx.lu.catalogues)?;
            let departs = self.departs()?;
            points.extend(du_mois.refusees.iter().map(|r| Point::refusee(r, le_mois, &stock, &departs)));
        }
        let dsn_fait: Vec<bool> = classes.iter().map(|(_, g)| g.etat == EtatCase::Fait).collect();
        let cols = colonnes(&points, &dsn_fait);
        let de = |m: &[usize]| -> Vec<(usize, &Vue)> { m.iter().filter_map(|i| paies.get(*i).map(|l| (*i, &l.vue))).collect() };

        // --- DPAE : par embauche du mois. Partie, elle est faite tant qu'aucun retour ne revient KO.
        let mut dpae = Vec::new();
        // Les premiers mois d'avant dont une DPAE ou un contrat n'est pas parti, du plus ancien au plus recent : chacun sa
        // case (`Point::vague`).
        let mois_d_avant: std::collections::BTreeSet<Mois> = points
            .iter()
            .flat_map(|p| {
                let dpae = match p.dpae {
                    PointDpae::AuPremierMois(m) => Some(m),
                    _ => None,
                };
                let contrat = match p.contrat {
                    PointContrat::AuPremierMois(m) => Some(m),
                    _ => None,
                };
                dpae.into_iter().chain(contrat)
            })
            .collect();
        // « de janvier », « d'avril », « de décembre 2025 » : le premier mois d'une embauche, dans l'annee du mois ou
        // non.
        let nom_du_mois = |m: Mois| if m.annee() == le_mois.annee() { m.nom(Graphie::Accentuee).to_string() } else { m.libelle(Graphie::Accentuee) };
        let du_mois = |m: Mois| socle::texte::de(&nom_du_mois(m));
        // Les mois d'avant ou une DPAE est partie et revenue refusee, chacun sa case.
        let refusees_d_avant: std::collections::BTreeSet<Mois> = points
            .iter()
            .filter_map(|p| match p.dpae {
                PointDpae::RefuseeEn(m) => Some(m),
                _ => None,
            })
            .collect();
        let ordre: Vec<PointDpae> = [PointDpae::AFaire]
            .into_iter()
            .chain(mois_d_avant.iter().map(|m| PointDpae::AuPremierMois(*m)))
            .chain([PointDpae::Refuse])
            .chain(refusees_d_avant.iter().map(|m| PointDpae::RefuseeEn(*m)))
            .chain([PointDpae::ACompleter, PointDpae::AValider])
            .collect();
        for (point, m, noms, _) in cases_de_la_ligne(&cols, |c| point_de(c, &points, |p| p.dpae, &ordre, PointDpae::Fait)) {
            let siens: Vec<&Vue> = de(&m).into_iter().filter(|(i, _)| points[*i].dpae == point).map(|(_, p)| p).collect();
            let n = m.iter().filter(|i| points[**i].dpae == point).count();
            let g = match point {
                PointDpae::Refuse =>Groupe::de(EtatCase::Refuse, Some(Compte::Nombre(n)), n.to_string(), format!("refusée{} · l'éditeur est prévenu", plur(n, "", "s")), echeance_de(&siens, true), Some(historique(le_mois))),
                PointDpae::AFaire => {
                    let (a, refus) = self.action_de_depot(le_mois, DPAE, None, Some(declarer_embauches(le_mois)))?;
                    // Le jour de l'embauche passe, la DPAE qui devait le preceder (L. 1221-10) est en retard ; elle se depose
                    // toujours.
                    let echeance = echeance_de(&siens, true);
                    let etats = siens.iter().map(|p| EtatCase::de_la_dpae(p.echeances.as_ref(), self.ctx.aujourdhui)).collect::<R<Vec<_>>>()?;
                    let en_retard = etats.iter().filter(|e| **e == EtatCase::EnRetard).count();
                    // Avant le premier jour de toutes, elles sont a venir : la case dit le jour de la premiere.
                    let des_le = match (&echeance, etats.iter().all(|e| *e == EtatCase::AVenir)) {
                        (Some(e), true) => Some(droit::echeances::dpae_au_plus_tot(&e.jour())?),
                        _ => None,
                    };
                    let (couleur, etat) = match (en_retard, des_le) {
                        (0, Some(jour)) => (EtatCase::AVenir, format!("à déposer dès le {}", jour.jj_mm())),
                        (0, None) => (EtatCase::AFaire, "à déposer".to_string()),
                        (r, _) if r == n => (EtatCase::EnRetard, "à déposer, en retard".to_string()),
                        (r, _) => (EtatCase::EnRetard, format!("à déposer, dont {} en retard", r)),
                    };
                    let quoi = avec_refus(&etat, refus);
                    Groupe::de(couleur, Some(Compte::Nombre(n)), n.to_string(), quoi, echeance, a)
                }
                // UNE DPAE D'UN MOIS D'AVANT, pas partie : elle est a faire au premier mois du contrat, et la case de ce
                // mois-la la compte ; celle-ci le dit, sans la compter une seconde fois, et ouvre la boite de ce mois.
                PointDpae::AuPremierMois(premier) => {
                    let (compte, quoi) = match n {
                        1 => (String::new(), format!("embauche {} pas encore déposée", du_mois(premier))),
                        _ => (n.to_string(), format!("embauches {} pas encore déposées", du_mois(premier))),
                    };
                    Groupe::de(EtatCase::Information, Some(Compte::Nombre(n)), compte, quoi, None, Some(declarer_embauches(premier)))
                }
                // UNE DPAE D'UN MOIS D'AVANT, partie et revenue refusee : la case du mois de l'embauche la dit refusee ;
                // celle-ci le dit sans alarme, et ouvre l'historique du mois de sa ligne du journal, ou elle se voit.
                PointDpae::RefuseeEn(parti) => {
                    // Le mois se dit quand ce n'est pas celui qu'on regarde.
                    let de = if parti == le_mois { String::new() } else { format!(" {}", du_mois(parti)) };
                    let (compte, quoi) = match n {
                        1 => (String::new(), format!("embauche{} refusée", de)),
                        _ => (n.to_string(), format!("embauches{} refusées", de)),
                    };
                    Groupe::de(EtatCase::Information, Some(Compte::Nombre(n)), compte, quoi, None, Some(historique(parti)))
                }
                PointDpae::ACompleter => a_completer(n),
                PointDpae::AValider => a_valider(n),
                PointDpae::RienADeclarer => rien_ici("rien à déclarer"),
                // Faite, la case ouvre la boite des DPAE : ce qui est parti, et ce qui en est revenu.
                PointDpae::Fait => Groupe { action: Some(voir_les_dpae(le_mois)), ..Groupe::fait() },
            };
            dpae.push(g.sous(&noms));
        }

        // --- Contrats : un par embauche dont la nature a un contrat ecrit (`engagement::contrat_a_signer`).
        let mut contrats = Vec::new();
        let ordre: Vec<PointContrat> = [PointContrat::AEnvoyer]
            .into_iter()
            .chain(mois_d_avant.iter().map(|m| PointContrat::AuPremierMois(*m)))
            .chain([PointContrat::ARefaire, PointContrat::Inconnu, PointContrat::EnAttente, PointContrat::ACompleter, PointContrat::AValider])
            .collect();
        for (point, m, noms, _) in cases_de_la_ligne(&cols, |c| point_de(c, &points, |p| p.contrat, &ordre, PointContrat::Fait)) {
            let siens: Vec<&Vue> = de(&m).into_iter().filter(|(i, _)| points[*i].contrat == point).map(|(_, p)| p).collect();
            let n = m.iter().filter(|i| points[**i].contrat == point).count();
            let g = match point {
                PointContrat::EnAttente => {
                    // CE QUI EST REVENU SUR CE QUI VIENT DE PARTIR, et sur cela seul : les contrats de la case partis le
                    // jour du dernier envoi encore attendu.
                    let jour = |p: &Vue| p.etats.signature.fait.map(InstantOuJour::jour);
                    let dernier = siens.iter().map(|p| jour(p)).max().flatten();
                    let partis: Vec<&Vue> = de(&m)
                        .into_iter()
                        .filter(|(i, p)| matches!(points[*i].contrat, PointContrat::Fait | PointContrat::EnAttente) && p.etats.signature.parti() && jour(p) == dernier)
                        .map(|(_, p)| p)
                        .collect();
                    let recus = partis.iter().filter(|p| p.etats.signature.recu.is_some() && !p.etats.signature.avenant_attendu()).count();
                    // L'echeance est celle des contrats attendus (L. 1242-13) ; un avenant attendu n'en a pas ici (la
                    // sienne, ci-dessous, `PointContrat::ARefaire`).
                    let contrats_attendus: Vec<&Vue> = siens.iter().copied().filter(|p| !p.etats.signature.avenant_attendu()).collect();
                    let echeance = echeance_de(&contrats_attendus, false);
                    Groupe::de(
                        EtatCase::attendu(echeance.as_ref(), self.ctx.aujourdhui),
                        Some(Compte::Recus { recus, partis: partis.len() }),
                        format!("{}/{}", recus, partis.len()),
                        format!("reçu{}", plur(recus, "", "s")),
                        echeance,
                        Some(contrats_du_mois(le_mois, "Reçus ou à relancer…")),
                    )
                }
                // LE PAPIER A REFAIRE a son echeance (`Echeances::du_papier_a_refaire`) : la premiere de la case.
                PointContrat::ARefaire => {
                    let echeance = siens.iter().filter_map(|p| p.echeances.as_ref().and_then(|e| e.du_papier_a_refaire(p.etats.signature.contrat_a_refaire))).min_by_key(|e| e.jour()).cloned();
                    Groupe::de(EtatCase::au_jour(echeance.as_ref(), self.ctx.aujourdhui), Some(Compte::Nombre(n)), n.to_string(), "à refaire signer".into(), echeance, Some(faire_signer(le_mois, None, signee)))
                }
                // Sa date passee (L. 1242-13), un contrat s'envoie encore : il est en retard.
                PointContrat::AEnvoyer => {
                    let echeance = echeance_de(&siens, false);
                    Groupe::de(EtatCase::au_jour(echeance.as_ref(), self.ctx.aujourdhui), Some(Compte::Nombre(n)), n.to_string(), "à envoyer".into(), echeance, Some(faire_signer(le_mois, None, signee)))
                }
                // UN CONTRAT D'UN MOIS D'AVANT, pas parti : il est a envoyer au premier mois du contrat, dont la case le
                // compte ; celle-ci le dit, sans le compter une seconde fois, et ouvre la boite de ce mois.
                PointContrat::AuPremierMois(premier) => {
                    let (compte, quoi) = match n {
                        1 => (String::new(), format!("contrat {} pas encore envoyé", du_mois(premier))),
                        _ => (n.to_string(), format!("contrats {} pas encore envoyés", du_mois(premier))),
                    };
                    Groupe::de(EtatCase::Information, Some(Compte::Nombre(n)), compte, quoi, None, Some(faire_signer(premier, None, signee)))
                }
                PointContrat::Inconnu => Groupe::de(EtatCase::Refuse, Some(Compte::Nombre(n)), n.to_string(), "ne se compare pas".into(), None, Some(faire_signer(le_mois, None, signee))),
                PointContrat::ACompleter => a_completer(n),
                PointContrat::AValider => a_valider(n),
                PointContrat::RienASigner => rien_ici("rien à signer"),
                // Fait, la boite des contrats du mois s'ouvre encore : ce qui est parti, signe, et ses gestes.
                PointContrat::Fait => Groupe { action: Some(contrats_du_mois(le_mois, "Voir les contrats…")), ..Groupe::fait() },
            };
            contrats.push(g.sous(&noms));
        }

        // --- DSN : par etablissement (`groupes_dsn`), chaque colonne sous la DSN de ses etablissements ; celle des cartes
        // qui ne nomment pas encore leur salarie, ou qui ne se lisent pas, est a completer.
        let dsn: Vec<Groupe> = cases_de_la_ligne(&cols, |c| c.dsn)
            .into_iter()
            .map(|(_, m, noms, k)| match k {
                Some(k) => classes[k].1.clone().sous(&noms),
                None => a_completer(m.len()).sous(&noms),
            })
            .collect();

        // --- Documents : par salarie du mois, des que son engagement est valide et le dernier jour travaille du mois venu,
        // sans echeance : ils partent quand on veut.
        let mut documents = Vec::new();
        let ordre = [PointDocuments::ARenvoyer, PointDocuments::AEnvoyer, PointDocuments::ResteAEnvoyer, PointDocuments::AerAEnvoyer, PointDocuments::PasEncore, PointDocuments::ACompleter, PointDocuments::AValider];
        for (point, m, noms, _) in cases_de_la_ligne(&cols, |c| point_de(c, &points, |p| p.documents, &ordre, PointDocuments::Fait)) {
            let siens: Vec<&Vue> = de(&m).into_iter().filter(|(i, _)| points[*i].documents == point).map(|(_, p)| p).collect();
            let engagements = m.iter().filter(|i| points[**i].documents == point).count();
            let n = siens.iter().map(|p| p.salarie.as_ref()).collect::<BTreeSet<Option<&IdSalarie>>>().len();
            let g = match point {
                PointDocuments::ARenvoyer => Groupe::de(EtatCase::AFaire, Some(Compte::Nombre(n)), n.to_string(), "à renvoyer".into(), None, Some(envoyer_documents(le_mois, None, format!("Renvoyer les documents corrigés ({})…", n)))),
                PointDocuments::AEnvoyer => Groupe::de(EtatCase::AFaire, Some(Compte::Nombre(n)), n.to_string(), "à envoyer".into(), None, Some(envoyer_documents(le_mois, None, "Envoyer les documents…".into()))),
                PointDocuments::AerAEnvoyer => Groupe::de(EtatCase::AFaire, Some(Compte::Nombre(n)), n.to_string(), "AER à envoyer".into(), None, Some(envoyer_documents(le_mois, None, "Envoyer les AER…".into()))),
                PointDocuments::ResteAEnvoyer => Groupe::de(EtatCase::AFaire, Some(Compte::Nombre(n)), n.to_string(), "à compléter".into(), None, Some(envoyer_documents(le_mois, None, "Envoyer ce qui reste…".into()))),
                // Le travail du mois n'est pas fini : le premier jour ou des documents de la case partent (« en attente » quand
                // aucune ne dit le sien) ; rien ne part, mais la boite des documents se regarde.
                PointDocuments::PasEncore => {
                    use crate::documents::AttenteDesDocuments;
                    let attentes: Vec<&AttenteDesDocuments> = siens.iter().filter_map(|p| p.etats.documents.attente.as_ref()).collect();
                    let premier = attentes.iter().filter_map(|a| match a {
                        AttenteDesDocuments::DesLe(jour) => Some(*jour),
                        AttenteDesDocuments::Retenus(_) => None,
                    });
                    let (etat, mots) = match (premier.min(), attentes.first()) {
                        (Some(jour), _) => (EtatCase::AVenir, AttenteDesDocuments::DesLe(jour).court()),
                        (None, Some(attente)) => (EtatCase::EnAttente, attente.court()),
                        (None, None) => return Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Des documents qui ne partent pas encore ne disent pas pourquoi."))),
                    };
                    Groupe::de(etat, Some(Compte::Nombre(n)), n.to_string(), mots, None, Some(envoyer_documents(le_mois, None, "Voir les documents…".into())))
                }
                // Ce qui reste a completer se compte en engagements, comme a la DPAE.
                PointDocuments::ACompleter => a_completer(engagements),
                PointDocuments::AValider => a_valider(engagements),
                // Partis : la case ouvre la boite des documents, ce qui est parti pour chacun.
                PointDocuments::Fait => Groupe { action: Some(envoyer_documents(le_mois, None, "Voir les documents…".into())), ..Groupe::fait() },
            };
            documents.push(g.sous(&noms));
        }
        // CE QUI PART CE MOIS-CI, NOMME PAR LE MOTEUR : les pieces des paies du mois, dans l'ordre de l'envoi.
        let noms_pieces = [("bulletin", "bulletin"), ("certificat_cs", "certificat Congés Spectacles"), ("aer", "AER")];
        let presentes: Vec<&str> = noms_pieces.iter().filter(|(c, _)| paies.iter().any(|p| p.vue.pieces.contains(c))).map(|(_, n)| *n).collect();

        // UN MOIS SANS ENGAGEMENT n'a rien de fait : ce qui n'a rien a faire s'y dit « rien ce mois-ci », en gris. Ce que le
        // moteur demande quand meme (une DSN due sans salarie) garde son etat.
        let vide = points.is_empty();
        // La DSN d'un mois sans engagement, partie sans individu, est faite ; pas due, elle n'a rien a faire.
        let dsn_partie = vide && compagnie::etat_dsn::du_mois(self.ctx, le_mois, None)?.partie();
        let rien = |gs: Vec<Groupe>| -> Vec<Groupe> { gs.into_iter().map(|g| if vide && g.etat == EtatCase::Fait { Groupe::rien_ce_mois(g.colonnes) } else { g }).collect() };
        let dsn = if dsn_partie { dsn } else { rien(dsn) };
        // Un mois sans engagement se dit une fois : ce qui reste (sa DSN) se dit dans sa case.
        let debut = match (vide, dsn.iter().all(|g| g.etat == EtatCase::Rien)) {
            (false, _) => None,
            (true, rien_du_tout) => Some(format!(
                "Aucun engagement en {} : {}",
                le_mois.libelle(Graphie::Accentuee),
                if rien_du_tout { "rien à faire" } else { "ni DPAE, ni contrat, ni document" }
            )),
        };
        let etapes = vec![
            Etape::de(QuelleEtape::Dpae, rien(dpae)),
            Etape::de(QuelleEtape::Signature, rien(contrats)),
            Etape::de(QuelleEtape::Dsn, dsn),
            Etape { detail: Some(presentes.join(", ")), ..Etape::de(QuelleEtape::Documents, rien(documents)) },
        ];
        let noms: Vec<String> = cols.iter().map(|c| c.nom.clone()).collect();
        let etapes = suivante(etapes);
        let lignes = envois::journal::lu(&self.ctx.racine)?.lignes;
        let ou_en_est = OuEnEstLeMois::de(self.ctx, le_mois, &lignes, &etapes);
        Ok(Bilan { mois: le_mois, phrase: phrase_du_mois(debut, &etapes), colonnes: noms, etapes, ou_en_est })
    }

    /// LA DSN DU MOIS, par etablissement. Elle « est mensuelle et produite par établissement employeur » (cahier technique
    /// DSN 2026.1, § 2.4, `atelier/reference/norme-dsn/texte/chapitre-2-principes-de-constitution.txt`) : chaque
    /// etablissement a la sienne (`groupes_dsn_de`). Les etablissements au meme point (meme etat, phrase et echeance)
    /// forment une classe, une case ; quand ils ne sont pas tous au meme point, la case d'une classe qui n'est pas faite
    /// nomme ses etablissements (« Lyon refusée · l'éditeur est prévenu »). Rend les classes (leurs NIC, leur case), le
    /// principal dans la premiere.
    fn groupes_dsn(&mut self, mois: Mois) -> R<Vec<(Vec<Nic>, Groupe)>> {
        let ent = self.ctx.entreprise_du_mois(mois);
        if ent.secondaires().is_empty() {
            let g = self.groupes_dsn_de(mois, None)?;
            // Une fiche qui ne dit pas encore son NIC n'a que son siege : sa classe ne le nomme pas.
            return Ok(vec![(ent.nic_principal().cloned().into_iter().collect(), g)]);
        }
        let point = |g: &Groupe| (g.etat, g.phrase.clone(), g.echeance.as_ref().map(Echeance::jour));
        let mut classes: Vec<(Vec<Nic>, Groupe)> = Vec::new();
        for nic in ent.nics()? {
            let g = self.groupes_dsn_de(mois, Some(&nic))?;
            match classes.iter_mut().find(|(_, x)| point(x) == point(&g)) {
                Some((nics, _)) => nics.push(nic),
                None => classes.push((vec![nic], g)),
            }
        }
        if classes.len() > 1 {
            for (nics, g) in classes.iter_mut().filter(|(_, g)| g.etat != EtatCase::Fait) {
                let noms: Vec<String> = nics.iter().map(|n| nom_de_l_etablissement(&ent, n)).collect();
                g.compte_texte = noms.join(", ");
                g.phrase = Some(format!("{} {}", noms.join(", "), g.quoi));
            }
        }
        Ok(classes)
    }

    /// LES GROUPES DE LA DSN de l'etablissement `nic` (`Null` : la compagnie n'en a qu'un). Une DSN partie ne se refait que
    /// si ce qu'elle a emporte est a corriger. L'echeance : celle du depot (`echeance_dsn`, le jour meme a midi) ; la veille a minuit pour un
    /// annule-et-remplace ; apres un refus, celle du depot qui la reprend.
    ///
    /// LA DSN REFUSEE n'est pas integree : celle qui la reprend est un depot initial (cahier technique DSN 2026.1,
    /// § 1.4.2, `atelier/reference/norme-dsn/texte/chapitre-1-la-norme.txt` : le depot initial va jusqu'au jour de
    /// l'echeance a midi, l'annule-et-remplace jusqu'a la veille a minuit). INFERENCE : un depot refuse n'ouvre pas
    /// l'annule-et-remplace, puisqu'il n'y a rien a annuler ; l'echeance de la reprise est celle du depot initial.
    fn groupes_dsn_de(&mut self, le_mois: Mois, nic: Option<&Nic>) -> R<Groupe> {
        let echeance = declarations::echeance_dsn::de_la_compagnie(self.ctx, le_mois)?;
        let au_depot = echeance_dsn(echeance.limite()?, "Cahier technique DSN 2026.1, § 1.4.2 ; CSS R. 243-6 et R. 133-14 (declarations::echeance_dsn)");
        let fenetre = echeance.fenetre(&self.ctx.aujourdhui)?;
        let dernier = echeance.dernier_depot()?;
        let trop_tard = |quoi: &str| Groupe::de(EtatCase::TropTard, None, String::new(), format!("{}, trop tard : c'était jusqu'au {}", quoi, dernier.jj_mm_aaaa()), None, Some(voir_les_dsn(le_mois)));
        let e = compagnie::etat_dsn::du_mois(self.ctx, le_mois, nic)?;
        let partie = e.deposee();
        if !partie {
            // Due chaque mois, sans salarie aussi (`etat_dsn::due`, ce que l'echeancier et les rappels lisent) ; un mois
            // sans rien a declarer porte encore la correction d'un mois passe (`dsn_a_declarer`).
            let a_declarer = self.dsn_a_declarer(le_mois, nic)?;
            if !a_declarer && !compagnie::etat_dsn::due(self.ctx, le_mois, nic)? {
                return Ok(Groupe::fait());
            }
            let etat = if a_declarer { "à déposer" } else { "à déposer, sans salarié" };
            // Hors de sa fenetre (`gestes::depart::dans_sa_fenetre`), elle ne se depose pas : avant, la case dit le jour
            // ou elle commence ; apres, qu'il est trop tard. Elle ouvre ce qui est parti pour le mois, son depot grise (`historique_mois::depot_grise`).
            let etat_case = match fenetre {
                FenetreDeDepot::PasEncore => {
                    let quoi = format!("{} dès le {}", etat, echeance.premier_depot()?.jj_mm());
                    return Ok(Groupe::de(EtatCase::AVenir, None, String::new(), quoi, Some(au_depot), Some(voir_les_dsn(le_mois))));
                }
                FenetreDeDepot::Fermee => return Ok(trop_tard("pas déposée")),
                FenetreDeDepot::Ouverte => EtatCase::AFaire,
                FenetreDeDepot::EnRetard => EtatCase::EnRetard,
            };
            let (a, refus) = self.action_de_depot(le_mois, DSN, nic, Some(deposer_dsn(le_mois, nic, "Déposer la DSN…".into())))?;
            let quoi = avec_refus(etat, refus);
            return Ok(Groupe::de(etat_case, None, String::new(), quoi, Some(au_depot), a));
        }
        if e.refusee() && fenetre == FenetreDeDepot::Fermee {
            return Ok(trop_tard("refusée"));
        }
        if e.refusee() {
            return Ok(Groupe::de(EtatCase::Refuse, None, String::new(), "refusée · l'éditeur est prévenu".into(), Some(au_depot), Some(historique(le_mois))));
        }
        // Partie : faite, tant qu'aucun retour ne revient KO. Ce qui la rouvre : une paie modifiee depuis.
        let r = self.etat_remplacement(le_mois, nic)?;
        let libelle = format!("Refaire la DSN (annule-et-remplace, ordre {})…", r.prochain_ordre);
        let veille = echeance_dsn(echeance.limite_de_l_annule_et_remplace()?, "Cahier technique DSN 2026.1, § 1.4.2 (atelier/reference/norme-dsn/texte/chapitre-1-la-norme.txt)");
        let modifiee = r.saisie_modifiee == Some(true);
        if modifiee && r.a_envoyer {
            // Un annule-et-remplace deja ecrit montre son chemin ; sinon, le refaire.
            let ecrit = self.chemin_de_depot(le_mois, DSN, nic)?.is_some();
            let (a, refus) = if ecrit { self.action_de_depot(le_mois, DSN, nic, None)? } else { (Some(deposer_dsn(le_mois, nic, libelle)), None) };
            let quoi = avec_refus("à refaire", refus);
            return Ok(Groupe::de(EtatCase::AFaire, None, String::new(), quoi, Some(veille), a));
        }
        if modifiee {
            // Apres la veille : la correction part dans la DSN qui porte (la premiere d'un mois suivant qui n'est pas
            // partie), celle que l'avertissement de « Modifier l'engagement » nomme aussi.
            let suivant = compagnie::etat_dsn::dsn_qui_porte(self.ctx, le_mois)?;
            let e2 = declarations::echeance_dsn::de_la_compagnie(self.ctx, suivant)?;
            let a = deposer_dsn(suivant, nic, format!("Déposer la DSN {}…", socle::texte::de(&suivant.libelle(Graphie::Accentuee))));
            let etat = match e2.fenetre(&self.ctx.aujourdhui)? {
                FenetreDeDepot::EnRetard => EtatCase::EnRetard,
                FenetreDeDepot::PasEncore | FenetreDeDepot::Ouverte | FenetreDeDepot::Fermee => EtatCase::AFaire,
            };
            return Ok(Groupe::de(
                etat,
                None,
                String::new(),
                format!("à corriger dans la DSN {}", socle::texte::de(&suivant.libelle(Graphie::Accentuee))),
                Some(echeance_dsn(e2.limite()?, "Cahier technique DSN 2026.1, § 1.4.2 (declarations::echeance_dsn)")),
                Some(a),
            ));
        }
        // Partie et a jour, la case ouvre ce qui est parti, et ce qui en est revenu.
        Ok(Groupe { action: Some(voir_les_dsn(le_mois)), ..Groupe::fait() })
    }

    /// LA DSN DE `mois` A-T-ELLE QUELQUE CHOSE A DECLARER pour l'etablissement `nic` (`Null` : le seul) ? Elle est a
    /// deposer des qu'un engagement valide touche le mois (« le dépôt initial de la DSN "normale" peut
    /// être émis jusqu'à 1 mois à l'avance et 3 mois en retard », cahier technique DSN 2026.1, § 1.4.2,
    /// `atelier/reference/norme-dsn/texte/chapitre-1-la-norme.txt`), ou qu'elle porte la correction d'un mois passe
    /// dont l'annule-et-remplace n'est plus admis (§ 2.1.2.1, `chapitre-2-principes-de-constitution.txt` : « Une
    /// correction est un évènement connu après la date de clôture de la paie. Il donne lieu à la déclaration d'une
    /// correction dans la DSN suivante » ; `produire_regularisations::regularisations_pour`). Sinon, rien n'est a faire.
    /// Ne lit que ce qui est ecrit.
    fn dsn_a_declarer(&mut self, le_mois: Mois, nic: Option<&Nic>) -> R<bool> {
        let plusieurs = !self.ctx.entreprise_du_mois(le_mois).secondaires().is_empty();
        let voulu = nic.cloned().or_else(|| self.nic());
        let de_l_etablissement = |ctx: &Contexte, brut: &engagement::stock::Ecrit| -> R<bool> { Ok(!plusieurs || nic_de_l_engagement_ecrit(ctx, brut)? == voulu) };
        for e in self.etats_du_mois(le_mois)? {
            if e.valide().is_some() && de_l_etablissement(self.ctx, &e.objet().brut)? {
                return Ok(true);
            }
        }
        // Un versement de rappels valide d'un contrat fini se declare dans la DSN du mois de son versement
        // (BOI-IR-PAS-30-10-50, § 1, `engagement::etats::versements_valides_du_mois`).
        for (salarie, numero, v) in engagement::paies::versements_du_mois(self.racine(), le_mois)? {
            if v.valide.is_none() {
                continue;
            }
            let valide = engagement::etats::valide_du_versement(self.ctx, &salarie, &numero, le_mois)?;
            if de_l_etablissement(self.ctx, &valide.objet().brut)? {
                return Ok(true);
            }
        }
        let departs = self.departs()?;
        for mm in engagement::stock::Stock::du_dossier(&self.ctx.racine, &self.ctx.lu.catalogues)?.mois_saisis(Mois::du_jour(&self.ctx.aujourdhui))? {
            if mm >= le_mois {
                break;
            }
            if !declarations::produire_regularisations::se_corrige_ailleurs(self.ctx, &departs, mm)? {
                continue;
            }
            // La meme decision que la DSN (`engagement::etats::nombre_de_corrections`, `nombre_d_annulations`), pour cet
            // etablissement.
            let ctx = self.ctx;
            let sien = |o: &engagement::stock::Objet| de_l_etablissement(ctx, &o.brut);
            if engagement::etats::nombre_de_corrections(ctx, mm, Some(le_mois), &departs, sien)? > 0 {
                return Ok(true);
            }
            let non_actifs = engagement::etats::non_actifs_du_mois(ctx, mm)?;
            if engagement::etats::nombre_d_annulations(ctx, mm, &non_actifs, le_mois, &departs, sien)? > 0 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    // ------------------------------------------------------- les autres routes

    /// `exercice_clos` : l'annee `annee` est-elle close (`documents::sorties_du_mois::lire_exercices`) ?
    pub(crate) fn exercice_clos(&self, annee: socle::mois::Annee) -> R<bool> {
        Ok(documents::sorties_du_mois::lire_exercices(self.racine())?.de(annee).is_some())
    }

    /// `mois_a_ouvrir` : le plus ancien mois passe dont une etape n'est pas
    /// verte, sinon le mois du calendrier.
    fn mois_a_ouvrir(&mut self) -> R<MoisAOuvrir> {
        let courant = self.ctx.aujourdhui.mois_civil();
        // A L'OUVERTURE, RIEN NE SE CALCULE : les groupes d'un mois passe se tirent de ce qui est ecrit.
        self.ecrit = true;
        // Un mois passe sans engagement dont la DSN est due (ce que les rappels reclament) s'ouvre aussi.
        for m in crate::rappels::mois_a_parcourir(self.ctx, self.compagnie, self.ctx.aujourdhui)? {
            if m >= courant || self.exercice_clos(m.annee())? {
                continue;
            }
            let reste = self.etapes_restantes(m)?;
            if !reste.is_empty() {
                let phrase = socle::phrase!("À ouvrir : {}, où il reste {}.", m.libelle(socle::mois::Graphie::Accentuee), noms_des_etapes(&reste));
                return Ok(MoisAOuvrir { phrase, mois: m, courant, reste });
            }
        }
        let phrase = socle::phrase!("À ouvrir : {}, le mois du jour ; rien ne reste aux mois d'avant.", courant.libelle(Graphie::Accentuee));
        Ok(MoisAOuvrir { phrase, mois: courant, courant, reste: Vec::new() })
    }

    /// LES ETAPES QUI RESTENT A UN MOIS PASSE : celles dont un groupe n'est pas fait et peut encore
    /// l'etre (`bilan_du_mois`).
    pub(crate) fn etapes_restantes(&mut self, mois: Mois) -> R<Vec<QuelleEtape>> {
        let b = self.bilan_du_mois(mois)?;
        Ok(b.etapes.iter().filter(|e| e.groupes.iter().any(|x| !matches!(x.etat, EtatCase::Fait | EtatCase::Rien | EtatCase::TropTard))).map(|e| e.cle).collect())
    }

    /// `embauches_a_declarer` : les contrats des engagements valides dont la DPAE n'est pas encore partie, chacun avec
    /// l'empreinte de ce que sa DPAE declare. La seule liste des DPAE a faire : le panneau, les rappels, le filet,
    /// l'horloge la lisent. UNE CARTE NE FERME PAS LA LISTE : celle dont la DPAE n'est pas partie et qui ne se lit pas, ou a qui
    /// il manque un fait, y est a part, avec son refus (`EmbauchesADeclarer::refusees`) ; un fichier abime ou une panne
    /// remonte. Une DPAE partie n'a pas besoin de la paie.
    pub fn embauches_a_declarer(&mut self, mois: Option<Mois>) -> R<EmbauchesADeclarer> {
        let departs = self.departs()?;
        let stock = engagement::stock::Stock::du_dossier(&self.ctx.racine, &self.ctx.lu.catalogues)?;
        let mois: Vec<Mois> = match mois {
            Some(m) => vec![m],
            None => {
                let mut v = stock.mois_saisis(Mois::du_jour(&self.ctx.aujourdhui))?;
                v.reverse();
                v
            }
        };
        let mut out = EmbauchesADeclarer::default();
        for le_mois in mois {
            if !stock.a_une_saisie(le_mois)? {
                continue;
            }
            for c in stock.attendues_du_mois(le_mois)?.into_iter().filter(engagement::stock::CarteRefusee::est_validee) {
                out.refusee(self.ctx, &departs, le_mois, &c.objet, c.refus.clone());
            }
            // La saisie du mois deja lue garde la paie de chaque engagement, ou son refus.
            let complete = self.saisies.get(&le_mois).cloned();
            let etats_m = engagement::etats::tels_qu_ecrits(self.ctx, le_mois, &departs)?;
            // La DPAE part de l'engagement valide : un engagement en saisie n'a rien a declarer. Chacun retrouve son embauche
            // par son identite (salarie, numero du contrat).
            for (j, e) in etats_m.iter().enumerate() {
                let Some(v) = e.valide() else { continue };
                let brut = &*v.objet().brut;
                let (Some(cle), Some(numero)) = (&brut.saisie.carte.salarie, &brut.saisie.carte.numero) else { continue };
                let lue = || -> R<Option<Paie>> {
                    match &complete {
                        Some(s) => match s.paies.get(j) {
                            Some(Some(Ok(p))) if p.salarie.id == *cle && p.engagement.numero.as_ref() == Some(numero) => Ok(Some(p.clone())),
                            Some(Some(Err(refus))) => Err(refus.clone()),
                            _ => match s.manques.get(j) {
                                Some(Some(manque)) => Err(manque.clone()),
                                _ => self.embauche_validee(le_mois, cle, numero),
                            },
                        },
                        None => self.embauche_validee(le_mois, cle, numero),
                    }
                };
                match self.embauche_due(le_mois, v, &lue, &departs) {
                    Ok(due) => out.dues.extend(due),
                    Err(panne) if panne.vient_du_disque() => return Err(panne),
                    Err(refus) => out.refusee(self.ctx, &departs, le_mois, v.objet(), refus),
                }
            }
        }
        Ok(out)
    }

    /// L'EMBAUCHE A DECLARER de l'engagement valide `v` de `le_mois`, dont `lue` lit la paie sans paie, seulement quand sa
    /// DPAE reste a faire ; `None` : sa DPAE est partie et vaut encore, ou son contrat est en cours.
    fn embauche_due(&self, le_mois: Mois, v: &engagement::etats::Valide, lue: &dyn Fn() -> R<Option<Paie>>, departs: &engagement::departs::Departs) -> R<Option<DpaeDue>> {
        let brut = &*v.objet().brut;
        let (Some(cle), Some(numero)) = (&brut.saisie.carte.salarie, &brut.saisie.carte.numero) else { return Ok(None) };
        if nature_sans_dpae(&brut.saisie.carte)? {
            return Ok(None);
        }
        // Seule la DPAE partie se compare (`debut_declare`) : les paies parties ne se relisent pas ici, sauf quand le mois
        // a deja compare tout ce qui est a refaire (`a_refaire_du_mois`).
        let refaire: Vec<ARefaire> = match self.refaire.get(&(le_mois, cle.clone(), numero.clone())) {
            Some(r) => r.iter().filter(|a| matches!(a, ARefaire::Dpae { .. })).cloned().collect(),
            None => engagement::etats::a_refaire_parmi(self.ctx, self.compagnie, v, departs, &|s| s == engagement::departs::Envoi::Dpae)?,
        };
        // UNE DPAE PAR EMBAUCHE, reconnue a sa date : « L'embauche d'un salarié ne peut intervenir qu'après déclaration
        // nominative » (code du travail, L. 1221-10), et la DPAE porte la « Date et heure d'embauche » (R. 1221-1, 3°) ;
        // `atelier/reference/sources/code-du-travail/xml/L1221-10.xml` et `R1221-1.xml`. INFERENCE : un cachet ajoute a
        // une date nouvelle d'un engagement deja declare prolonge le meme engagement (un avenant) ; l'embauche et sa date
        // ne changent pas, aucune DPAE ne ressort -- aucun texte depose n'en demande une nouvelle quand la duree
        // (R. 1221-1, 4°) s'allonge. Une date d'embauche avancee, elle, en appelle une (`dpae_d_une_date_changee`, plus bas).
        // La DPAE de cet engagement est partie (`departs`) ; sa date d'embauche n'a pas change depuis (`ARefaire::Dpae`).
        let partie = dpae_partie(departs, cle, numero);
        let ancienne = debut_declare(&refaire);
        if partie && ancienne.is_none() {
            return Ok(None);
        }
        let Some(p) = lue()? else { return Ok(None) };
        // Un contrat en cours se declare avec son premier mois.
        if let engagement::PlaceDuMois::Dernier | engagement::PlaceDuMois::Milieu = p.engagement.place_du_mois()? {
            return Ok(None);
        }
        // UNE DATE D'EMBAUCHE CHANGEE depuis la version sur laquelle la DPAE est partie : reculee, la DPAE de l'ancienne
        // date vaut ; avancee, une DPAE est a deposer, et la phrase dit pourquoi (`dpae_d_une_date_changee`). Seulement
        // quand une date d'embauche a change : le reste du temps, rien a dire.
        let pourquoi = match ancienne {
            Some(a) => {
                let (vaut, phrase) = crate::regularisation::dpae_d_une_date_changee(a, p.engagement.contrat().debut())?;
                if vaut {
                    return Ok(None);
                }
                Some(phrase)
            }
            None => None,
        };
        let titre = p.spectacle.as_ref().and_then(|s| s.titre.dite()).filter(|t| !t.is_empty()).cloned();
        let Some(numero) = p.engagement.numero.clone() else { return Ok(None) };
        Ok(Some(DpaeDue {
            mois: le_mois,
            salarie: cle.clone(),
            numero,
            nom: super::nom_a_l_ecran(&p.salarie, cle),
            spectacle: titre,
            contrat: p.engagement.contrat(),
            empreinte: empreinte_de_l_embauche(&p.engagement, &p.salarie),
            pourquoi,
        }))
    }
}

/// « le 05/11/2026 » : le jour d'un envoi que l'etat dit parti ; sans jour, c'est un defaut du logiciel.
fn le_jour_de(t: Option<Jour>) -> R<String> {
    match t {
        Some(jour) => Ok(format!("le {}", jour.jj_mm_aaaa())),
        None => Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un envoi parti ne dit pas quand."))),
    }
}

/// Un carre, son etat et sa phrase.
fn carre(cle: QuelleEtape, nom: impl Into<String>, etat: EtatCase, phrase: String, action: Option<Geste>, reste: Option<&'static str>) -> Carre {
    Carre { cle, nom: nom.into(), etat, phrase, action, pieces: None, couleur: etat.couleur(), coupee: None, reste: reste.map(str::to_string), lien: None, titre: if cle == QuelleEtape::Dpae { "DPAE" } else { "Contrat" } }
}

/// LES TROIS CARRES DE LA LIGNE D'UN ENGAGEMENT VALIDE (DPAE, Contrat, Documents), lus comme les cases du panneau
/// (`Point::de`) : chacun son nom, son etat (`EtatCase`, au jour `aujourdhui`), sa phrase (l'infobulle), le
/// geste qu'ouvre un clic, et le titre de sa boite. Le contrat ou l'avenant parti et pas revenu se note signe d'un clic
/// (`contrat-recu`).
fn carres(p: &Vue, mois: Mois, signee: bool, aujourdhui: Jour) -> R<Vec<Carre>> {
    // Les carres ne lisent pas la classe DSN du point (la DSN n'a pas de carre).
    let pt = Point::de(p, None)?;
    // A COMPLETER, OU A VALIDER : chaque carre qui l'attend dit ce qui reste, sans geste ; ce qui est deja parti n'attend
    // rien.
    if p.a_completer.is_some() || !p.valide() {
        let attend = |cle: QuelleEtape, nom: &str, attente: Attente| match (attente, p.a_completer.as_deref()) {
            (Attente::ACompleter, Some(manque)) => carre(cle, nom, EtatCase::AFaire, format!("À compléter avant de valider : {}", manque), None, Some("à compléter")),
            (Attente::AValider, _) => carre(cle, nom, EtatCase::AFaire, format!("{} après la validation", nom), None, Some("à valider")),
            (Attente::ACompleter, None) | (Attente::Aucune, _) => carre(cle, nom, EtatCase::Fait, "Rien à faire ici pour cet engagement".into(), None, None),
        };
        // CE QUI EST DEJA PARTI se dit comme sur un engagement valide : le jour ou c'est parti, ou le refus revenu.
        let d = &p.etats.dpae;
        let s = &p.etats.signature;
        let dpae = match pt.dpae {
            PointDpae::Fait if d.fait.is_some() => carre(QuelleEtape::Dpae, "DPAE", EtatCase::Fait, format!("DPAE déposée {}", le_jour_de(d.fait.map(InstantOuJour::jour))?), None, None),
            PointDpae::RefuseeEn(parti) => carre(QuelleEtape::Dpae, "DPAE", EtatCase::Information, format!("DPAE refusée {} : {}", le_jour_de(d.fait.map(InstantOuJour::jour))?, motif_dpae(d)), Some(Geste::Route(historique(parti))), Some("refusée")),
            autre => attend(QuelleEtape::Dpae, "DPAE", autre.attente()),
        };
        let contrat = match pt.contrat {
            PointContrat::Fait if s.recu.is_some() => carre(QuelleEtape::Signature, "Contrat", EtatCase::Fait, format!("Contrat signé {}", le_jour_de(s.recu.map(Moment::jour_de_paris))?), None, None),
            PointContrat::Fait if s.parti() => {
                let par_dit = etats::mot_de_la_remise(s.par, etats::PlaceDeLaRemise::Phrase);
                carre(QuelleEtape::Signature, "Contrat", EtatCase::Fait, format!("Contrat {} {}", par_dit, le_jour_de(s.fait.map(InstantOuJour::jour))?), None, None)
            }
            autre => attend(QuelleEtape::Signature, "Contrat", autre.attente()),
        };
        return Ok(vec![dpae, contrat, attend(QuelleEtape::Documents, "Documents", pt.documents.attente())]);
    }
    let d = &p.etats.dpae;
    let s = &p.etats.signature;
    let o = &p.etats.documents;
    let debut_du_contrat = p.contrat.debut();
    // Un engagement valide dit son premier jour.
    let Some(debut) = p.bornes.map(|b| b.debut()) else {
        return Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Un engagement validé ne dit pas son premier jour.")));
    };
    let debut_dit = debut.jj_mm_aaaa();
    let depuis = p.contrat.depuis();
    let route = |a: Action| Some(Geste::Route(a));

    // Un engagement valide n'est ni a completer ni a valider : ses points sont ceux de ce qui part.
    let (etat, phrase, geste) = match (pt.dpae, debut_du_contrat) {
        (PointDpae::Refuse, _) => {
            let motif = motif_dpae(d);
            (EtatCase::Refuse, format!("DPAE refusée {} : {}", le_jour_de(d.fait.map(InstantOuJour::jour))?, motif), route(historique(mois)))
        }
        (PointDpae::AFaire, _) => {
            let etat = EtatCase::de_la_dpae(p.echeances.as_ref(), aujourdhui)?;
            let phrase = match etat {
                EtatCase::EnRetard => "DPAE à déposer, en retard".to_string(),
                EtatCase::AVenir => format!("DPAE à déposer dès le {}", droit::echeances::dpae_au_plus_tot(&debut)?.jj_mm_aaaa()),
                _ => "DPAE à déposer".to_string(),
            };
            (etat, phrase, route(declarer_embauches(mois)))
        }
        (PointDpae::AuPremierMois(premier), _) => (EtatCase::Information, format!("DPAE de l'embauche {}, pas encore déposée", socle::texte::de(&depuis)), route(declarer_embauches(premier))),
        (PointDpae::RefuseeEn(parti), _) => (EtatCase::Information, format!("DPAE refusée {} : {}", le_jour_de(d.fait.map(InstantOuJour::jour))?, motif_dpae(d)), route(historique(parti))),
        (PointDpae::RienADeclarer, _) if p.contrat.sans_dpae() => (EtatCase::Fait, SANS_DPAE.to_string(), None),
        (PointDpae::RienADeclarer, _) => (EtatCase::Fait, format!("Contrat commencé le {}, avant PuppetPaie : rien à déclarer ici", debut_dit), None),
        (PointDpae::Fait | PointDpae::ACompleter | PointDpae::AValider, DebutDansLeMois::Avant) => (EtatCase::Fait, format!("DPAE faite en {}, à l'embauche", depuis), None),
        (PointDpae::Fait | PointDpae::ACompleter | PointDpae::AValider, DebutDansLeMois::CeMois) if d.passee => (EtatCase::Fait, format!("DPAE déposée {}, passée", le_jour_de(d.fait.map(InstantOuJour::jour))?), None),
        (PointDpae::Fait | PointDpae::ACompleter | PointDpae::AValider, DebutDansLeMois::CeMois) => (EtatCase::Fait, format!("DPAE déposée {}, retour pas encore arrivé", le_jour_de(d.fait.map(InstantOuJour::jour))?), None),
    };
    let pieces = Pieces { vide: Some("Aucune DPAE déposée pour cette embauche.".into()), encart: None, dossier: None, gestes: Vec::new() };
    let dpae = Carre { pieces: Some(pieces), ..carre(QuelleEtape::Dpae, "DPAE", etat, phrase, geste, None) };

    let cdi = &s.cdi_en_cours;
    let ailleurs = p.contrat.ailleurs();
    let dossier = p.contrat.dossier();
    let nom_contrat = match cdi {
        Some(c) if !ailleurs => format!("CDI, signé en {}", c.signe_en.libelle(Graphie::Accentuee)),
        _ => "Contrat".to_string(),
    };
    let par_dit = etats::mot_de_la_remise(s.par, etats::PlaceDeLaRemise::Phrase);
    // LE CARRE NE VISE QUE SON ENGAGEMENT : sa boite ne coche d'abord que son contrat, comme son detail
    // (`pieces_du_contrat`) ; pendant l'envoi d'autres contrats du mois, il ne les renvoie pas.
    let sien = p.salarie.clone().map(|s| vec![s]);
    // LE PAPIER QU'UN CLIC NOTE REÇU SIGNE : celui qui attend (`EtatDesPapiers::attend`, comme la boite des contrats en
    // attente). Le contrat ne se note qu'au carre du mois de son embauche.
    let noter = s
        .attend
        .as_ref()
        .filter(|papier| papier.avenant.is_some() || matches!(debut_du_contrat, DebutDansLeMois::CeMois))
        .and_then(|papier| noter_recu(p, mois, &crate::contrats::libelle_du_recu(papier.avenant), papier.avenant, true))
        .and_then(&route);
    // Sa date (la remise du contrat, l'avenant ecrit) : passee, il s'envoie encore, en retard.
    let remise = p.echeances.as_ref().map(|e| &e.contrat);
    let a_remettre = EtatCase::au_jour(remise, aujourdhui);
    let a_refaire = EtatCase::au_jour(p.echeances.as_ref().and_then(|e| e.du_papier_a_refaire(s.contrat_a_refaire)), aujourdhui);
    let (etat, phrase, geste) = match (pt.contrat, debut_du_contrat) {
        // CE QUI EST PARTI ET NE SE COMPARE PAS a l'engagement se dit sur ce contrat seul (`AFaire::Inconnu`), et rien d'autre.
        (PointContrat::Inconnu, _) => (EtatCase::Refuse, s.inconnu.clone().into_iter().collect(), route(faire_signer(mois, sien.clone(), signee))),
        (PointContrat::AEnvoyer, _) if a_remettre == EtatCase::EnRetard => (a_remettre, "Contrat à envoyer, en retard".to_string(), route(faire_signer(mois, sien.clone(), signee))),
        (PointContrat::AEnvoyer, _) => (a_remettre, "Contrat à envoyer".to_string(), route(faire_signer(mois, sien.clone(), signee))),
        (PointContrat::AuPremierMois(premier), _) => (EtatCase::Information, format!("Contrat de l'embauche {}, pas encore envoyé", socle::texte::de(&depuis)), route(faire_signer(premier, sien.clone(), signee))),
        (PointContrat::ARefaire, _) if !s.parti() => (a_refaire, majuscule_initiale(s.pourquoi), route(faire_signer(mois, sien.clone(), signee))),
        (PointContrat::ARefaire, _) => (a_refaire, format!("Contrat parti {} : {}", le_jour_de(s.fait.map(InstantOuJour::jour))?, s.pourquoi), route(faire_signer(mois, sien.clone(), signee))),
        // Un avenant parti, imprime ou par courriel, se note signe d'un clic, comme le contrat ; la relance est dans la
        // boite des contrats en attente. `par` est celui du dernier depart, l'avenant attendu.
        (PointContrat::EnAttente, _) if s.avenant_attendu() => (
            EtatCase::EnAttente,
            match s.avenant.as_ref().and_then(|a| a.numero) {
                Some(n) => format!("Avenant n° {} {} {}", n, par_dit, le_jour_de(s.avenant.as_ref().map(|a| a.quand.jour()))?),
                None => format!("Avenant {} {}", par_dit, le_jour_de(s.avenant.as_ref().map(|a| a.quand.jour()))?),
            },
            noter.clone(),
        ),
        // Pas revenu signe quand sa date (L. 1242-13) est passee : en retard, et il se note encore.
        (PointContrat::EnAttente, _) => (EtatCase::attendu(remise, aujourdhui), format!("Contrat {} {}", par_dit, le_jour_de(s.fait.map(InstantOuJour::jour))?), noter.clone()),
        (PointContrat::RienASigner, _) if ailleurs && !p.contrat.anterieur() => (EtatCase::Fait, "Contrat signé hors de PuppetPaie : rien à signer ici".to_string(), geste_du_dossier(dossier)),
        (PointContrat::RienASigner, _) => (EtatCase::Fait, format!("Contrat commencé le {}, avant PuppetPaie : rien à signer ici", debut_dit), geste_du_dossier(dossier)),
        (PointContrat::Fait | PointContrat::ACompleter | PointContrat::AValider, _) if cdi.is_some() => (EtatCase::Fait, format!("CDI en cours depuis {}, sans terme : rien à envoyer", depuis), None),
        (PointContrat::Fait | PointContrat::ACompleter | PointContrat::AValider, DebutDansLeMois::Avant) => (EtatCase::Fait, format!("Contrat signé en {}", depuis), None),
        (PointContrat::Fait | PointContrat::ACompleter | PointContrat::AValider, DebutDansLeMois::CeMois) if !p.contrat.ecrit() => (EtatCase::Fait, "Pas de contrat à faire signer ici".to_string(), None),
        (PointContrat::Fait | PointContrat::ACompleter | PointContrat::AValider, DebutDansLeMois::CeMois) => (EtatCase::Fait, format!("Contrat signé {}", le_jour_de(s.recu.map(Moment::jour_de_paris))?), None),
    };
    let contrat = Carre { pieces: Some(pieces_du_contrat(p, mois, s, dossier, signee)), ..carre(QuelleEtape::Signature, nom_contrat, etat, phrase, geste, None) };

    let (etat, phrase, geste) = match pt.documents {
        PointDocuments::ARenvoyer => (EtatCase::AFaire, format!("Documents à renvoyer : {}", o.pourquoi), route(envoyer_documents(mois, p.salarie.clone(), "Renvoyer les documents corrigés…".into()))),
        PointDocuments::AEnvoyer => (EtatCase::AFaire, "Documents à envoyer".to_string(), route(envoyer_documents(mois, p.salarie.clone(), "Envoyer les documents…".into()))),
        PointDocuments::AerAEnvoyer => (EtatCase::AFaire, "L'AER est arrivée après l'envoi des documents : elle reste à envoyer".to_string(), route(envoyer_documents(mois, p.salarie.clone(), "Envoyer l'AER…".into()))),
        PointDocuments::ResteAEnvoyer => (EtatCase::AFaire, crate::documents::reste_a_envoyer(&o.restent), route(envoyer_documents(mois, p.salarie.clone(), "Envoyer ce qui reste…".into()))),
        // Le travail du mois n'est pas fini : rien ne part encore, mais la boite des documents se regarde.
        PointDocuments::PasEncore => {
            let attente = o.attente.as_ref().ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Des documents qui ne partent pas encore ne disent pas pourquoi.")))?;
            let etat = match attente {
                crate::documents::AttenteDesDocuments::DesLe(_) => EtatCase::AVenir,
                crate::documents::AttenteDesDocuments::Retenus(_) => EtatCase::EnAttente,
            };
            (etat, format!("Ses documents {}", attente.ses_documents()), route(envoyer_documents(mois, p.salarie.clone(), "Voir les documents…".into())))
        }
        PointDocuments::Fait | PointDocuments::ACompleter | PointDocuments::AValider => (EtatCase::Fait, format!("Documents partis {}", le_jour_de(o.fait.map(InstantOuJour::jour))?), None),
    };
    let documents = carre(QuelleEtape::Documents, "Documents", etat, phrase, geste, None);
    // CE QUI RESTE, EN UN MOT, sur le carre meme (la phrase entiere est l'infobulle) ; un point fait n'a rien qui reste.
    let restes = [
        match pt.dpae {
            PointDpae::Refuse | PointDpae::RefuseeEn(_) => Some("refusée"),
            PointDpae::AFaire => Some("à déposer"),
            PointDpae::AuPremierMois(_) => Some("pas encore déposée"),
            PointDpae::Fait | PointDpae::ACompleter | PointDpae::AValider | PointDpae::RienADeclarer => None,
        }
        .map(str::to_string),
        match pt.contrat {
            PointContrat::AEnvoyer => Some("à envoyer"),
            PointContrat::AuPremierMois(_) => Some("pas encore envoyé"),
            PointContrat::ARefaire => Some("à refaire signer"),
            PointContrat::EnAttente => Some("signature attendue"),
            PointContrat::Inconnu => Some("ne se compare pas"),
            PointContrat::Fait | PointContrat::ACompleter | PointContrat::AValider | PointContrat::RienASigner => None,
        }
        .map(str::to_string),
        match pt.documents {
            PointDocuments::ARenvoyer => Some("à renvoyer".to_string()),
            PointDocuments::AEnvoyer => Some("à envoyer".to_string()),
            PointDocuments::AerAEnvoyer => Some("AER à envoyer".to_string()),
            PointDocuments::ResteAEnvoyer => Some("à compléter".to_string()),
            PointDocuments::PasEncore => o.attente.as_ref().map(crate::documents::AttenteDesDocuments::court),
            PointDocuments::Fait | PointDocuments::ACompleter | PointDocuments::AValider => None,
        },
    ];
    // LE LIEN DU DETAIL vers les pieces : la DPAE partie, le contrat parti, ou le contrat signe (recu, ou signe hors du
    // logiciel : ses pieces disent ce que son dossier garde, ou qu'il a ete note signe sans fichier). Sur la carte ouverte, c'est le carre lui-meme qui le dit, a la place
    // de son nom (Leandre, 29/11/2026 : « Il ne faut pas qu'il y ait de répétition ») : « DPAE partie », « Contrat signé ».
    // Le lien est le geste qui ouvre la boite du carre (`pieces-parties`), sur le contrat de l'engagement ; celui des
    // Documents, « Voir le bulletin », ouvre l'apercu du bulletin, et ce qui lui reste (« à envoyer ») ouvre leur envoi.
    let parti = |libelle: &'static str, acte: ActeDuCarre| match (p.salarie.clone(), p.numero.clone()) {
        (Some(salarie), Some(numero)) => Some(action(Route::PiecesParties, crate::contrats::ChargePieces::du_carre(mois, salarie, numero, acte), None, libelle.into())),
        _ => None,
    };
    let liens = [
        if d.fait.is_some() { parti("DPAE partie", ActeDuCarre::Dpae) } else { None },
        if ailleurs || s.recu.is_some() {
            parti("Contrat signé", ActeDuCarre::Contrat)
        } else if s.parti() {
            parti("Contrat parti", ActeDuCarre::Contrat)
        } else {
            None
        },
        // Le bulletin de sa paie validee, tel qu'il partirait ou est parti, sans numero ni envoi (`apercu-du-bulletin`) ; un
        // mois sans paie de l'engagement n'a pas de bulletin a montrer.
        p.salarie.clone().filter(|_| p.pieces.contains(&"bulletin")).map(|salarie| action(Route::ApercuDuBulletin, ChargeDuSalarieDuMois { mois, salarie }, None, "Voir le bulletin".into())),
    ];
    let mut tous = vec![dpae, contrat, documents];
    for ((c, reste), lien) in tous.iter_mut().zip(restes).zip(liens) {
        c.coupee = Some(c.etat == EtatCase::EnAttente);
        c.reste = reste;
        c.lien = Some(lien);
    }
    Ok(tous)
}

/// CE QUE MONTRE LE DETAIL DU CONTRAT d'un engagement (les pieces parties, ouvertes depuis la ligne) : la phrase quand
/// aucune piece n'est passee par le logiciel, l'encart d'un contrat qui n'est plus le bon, et les gestes, chacun son
/// libelle, son geste et s'il est le principal. Un contrat parti ou recu se note signe (ou ne l'est plus) ; un contrat
/// signe se modifie par un avenant, commence ou non (code civil, art. 1193) ; un contrat parti pas signe et change se
/// refait ; un contrat jamais parti part a la signature. Un
/// contrat signe hors du logiciel (`dossier` : son dossier, `signature::contrat_signe_dit`) ne part pas : son PDF se range
/// dans son dossier, et il se modifie par un avenant.
fn pieces_du_contrat(p: &Vue, mois: Mois, s: &Signature, dossier: Option<&ContratSigneDit>, signee: bool) -> Pieces {
    let (fait, recu, caduc) = (s.parti(), s.recu.is_some(), s.caduc);
    let ailleurs = dossier.is_some();
    // Un contrat ou un avenant parti (`fait`, imprime ou par courriel) est une piece : le detail la nomme, il n'a pas de
    // phrase « sans piece ».
    // Un contrat signe ailleurs dit son dossier, et ce qu'on y depose.
    let vide = match (fait, recu) {
        _ if ailleurs => None,
        (true, _) => None,
        (false, true) => Some("Le contrat a été noté signé à la main : aucun fichier n'est passé par le logiciel.".into()),
        (false, false) => Some("Aucun contrat n'est parti à la signature pour cet engagement.".into()),
    };
    let encart = caduc.then(|| {
        let pourquoi = majuscule_initiale(s.pourquoi);
        let pourquoi = if pourquoi.is_empty() { "L'engagement a changé depuis qu'il est parti.".to_string() } else { format!("{}.", pourquoi) };
        let suite = if s.contrat_a_refaire {
            "Il se refait : le nouveau annule et remplace celui-ci, et c'est lui que le salarié signe."
        } else {
            "Il se modifie par un avenant, que le salarié signe à son tour."
        };
        crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "Ce contrat n'est plus le bon", format!("{} {}", pourquoi, suite))
    });
    let mut gestes = Vec::new();
    if ailleurs {
        let dossier = dossier.map(dossier_du_contrat);
        if caduc || fait {
            gestes.extend(avenant(p, mois).map(|a| a.au_rang(RangDuGeste::principal_si(caduc)).expliquee("Modifier le contrat signé hors de PuppetPaie : ce qui change, en clair")));
        }
        return Pieces { vide, encart, dossier, gestes };
    }
    if fait || recu {
        let libelle = if recu { "Retirer la mention « signé »" } else { "Noter le contrat signé reçu" };
        gestes.extend(noter_recu(p, mois, libelle, None, !recu).map(|a| a.dite(libelle, RangDuGeste::Second)));
    }
    // Un avenant ne modifie qu'un contrat signe (code civil, art. 1193) ; un contrat parti pas signe se refait.
    if recu && !s.contrat_a_refaire {
        gestes.extend(avenant(p, mois).map(|a| a.au_rang(RangDuGeste::principal_si(caduc)).expliquee("Modifier le contrat signé : l'ancien texte et le nouveau, article par article")));
    }
    if !fait || s.contrat_a_refaire {
        // Depuis le detail de l'engagement, seul son contrat se coche d'abord.
        let siens = p.salarie.clone().map(|s| vec![s]);
        let libelle = if signee { "Envoyer à la signature…" } else { SIGNATURE_A_POSER };
        gestes.push(faire_signer(mois, siens, signee).dite(libelle, RangDuGeste::Principal));
    }
    Pieces { vide, encart, dossier: None, gestes }
}

/// LE DOSSIER D'UN CONTRAT SIGNE HORS DU LOGICIEL (`signature::contrat_signe_dit`, lu tel qu'il est) : ce qu'on y depose,
/// son chemin, et ce qui l'ouvre ; la fenetre l'ouvre et le cree. Le carre l'ouvre d'un clic, sa boite le dit.
fn dossier_du_contrat(d: &ContratSigneDit) -> crate::ecran::DossierDuRang {
    crate::ecran::DossierDuRang { dit: d.phrase.clone(), ou: crate::ecran::OuEstLeDossier::Poste { chemin: d.chemin.clone() }, ouvrir: "Ranger le contrat signé…" }
}

/// Le geste d'un carre qui ouvre ce dossier ; rien pour un autre contrat.
fn geste_du_dossier(dossier: Option<&ContratSigneDit>) -> Option<Geste> {
    dossier.map(|d| Geste::Dossier(dossier_du_contrat(d)))
}

/// « Un terme… » d'« un terme… ».
fn majuscule_initiale(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => t.to_string(),
    }
}

/// CE QUE LA BOITE DES DPAE DIT D'UN ENGAGEMENT : s'il se coche (une embauche du mois), s'il est coche d'avance (pas de
/// DPAE et son premier jour venu, ou une DPAE refusee : c'est la seule raison de redeposer ; une DPAE passee ne se redeclare pas), et son etat
/// (`EtatCase`, au jour `aujourdhui`) avec sa phrase.
fn choix_dpae(p: &Vue, mois: Mois, aujourdhui: Jour) -> R<Choix> {
    let d = &p.etats.dpae;
    // Une DPAE partie (`fait`) se lit telle qu'elle est partie, avec ses retours.
    let parti = match (d.fait, p.salarie.clone(), p.numero.clone()) {
        (Some(_), Some(salarie), Some(numero)) => {
            Some(action(Route::DpaePartie, crate::historique_mois::ChargeDpaePartie { mois, salarie, numero }, None, "Ce qui est parti…".into()))
        }
        _ => None,
    };
    // Ce qui se coche est valide : sa fiche et son contrat sont dits.
    let choix = |cochable: bool, cochee: bool, etat: EtatCase, phrase: String| -> R<Choix> {
        let part = match (cochable, p.salarie.clone(), p.numero.clone()) {
            (false, _, _) => None,
            (true, Some(salarie), Some(numero)) => Some(EmbaucheDesignee { salarie, numero }),
            (true, _, _) => return Err(erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("Une embauche à cocher n'a pas sa fiche ou son contrat."))),
        };
        Ok(Choix { cochable, cochee, grisee: !cochable && parti.is_none(), etat, couleur: etat.couleur(), phrase, part, parti: parti.clone() })
    };
    // Il lui manque un fait : sa DPAE attend qu'il soit complet.
    if let Some(manque) = &p.a_completer {
        return choix(false, false, EtatCase::AFaire, format!("à compléter avant de valider : {}", manque));
    }
    if p.contrat.sans_dpae() {
        return choix(false, false, EtatCase::Fait, SANS_DPAE.into());
    }
    if p.contrat.anterieur() {
        return choix(false, false, EtatCase::Fait, "contrat commencé avant PuppetPaie : rien à déclarer ici".into());
    }
    if let DebutDansLeMois::Avant = p.contrat.debut() {
        let depuis = p.contrat.depuis();
        return choix(false, false, EtatCase::Fait, format!("contrat en cours depuis {} — sa DPAE a été faite ce mois-là", depuis));
    }
    // RIEN NE PART D'UN ENGAGEMENT EN SAISIE : le depot le refuserait, et les autres avec lui.
    if !p.valide() {
        return choix(false, false, EtatCase::AFaire, "à valider avant sa DPAE".into());
    }
    // CE QUI SE COCHE EST CE QUE LE DEPOT PREND : la liste des DPAE a faire (`a_declarer`).
    if d.a_declarer && !d.refusee {
        let etat = EtatCase::de_la_dpae(p.echeances.as_ref(), aujourdhui)?;
        let phrase = match (etat, p.echeances.as_ref()) {
            (EtatCase::EnRetard, _) => "à déclarer, en retard".into(),
            (EtatCase::AVenir, Some(e)) => format!("à déclarer à partir du {}, huit jours avant l'embauche", droit::echeances::dpae_au_plus_tot(&e.dpae.jour())?.jj_mm_aaaa()),
            _ => "à déclarer".into(),
        };
        // Trop tot pour la loi (R. 1221-4) : elle se coche a la main, pas d'avance.
        return choix(true, etat != EtatCase::AVenir, etat, phrase);
    }
    let le = le_jour_de(d.fait.map(InstantOuJour::jour))?;
    if d.refusee {
        let motif = motif_dpae(d);
        return choix(true, true, EtatCase::Refuse, format!("refusée {} — {} — à redéclarer", le, motif));
    }
    if d.passee {
        let dossier = match &d.certifiee {
            Some(declarations::dpae::EtatDeLaDpae::DejaExistante { .. }) => " (déjà existante à l'Urssaf, rien de créé)".to_string(),
            Some(declarations::dpae::EtatDeLaDpae::Enregistree { dossier }) => format!(" (dossier {})", dossier),
            Some(declarations::dpae::EtatDeLaDpae::Refusee { .. }) | None => String::new(),
        };
        return choix(false, false, EtatCase::Fait, format!("déclarée {}{}", le, dossier));
    }
    choix(false, false, EtatCase::EnAttente, format!("déclarée {} — retour pas encore arrivé : on attend, on ne renvoie pas", le))
}

/// Les motifs d'un refus de DPAE, lus des anomalies du retour : « E99 : anomalie fictive », ou « motif non lu ».
fn motif_dpae(d: &EtatDpae) -> String {
    match d.anomalies.as_deref() {
        Some(a) if !a.is_empty() => a.join(" ; "),
        _ => "motif non lu".to_string(),
    }
}

/// Les documents d'un salarie partis pour un mois (`documents_partis`) : quand.
#[derive(Debug, Clone)]
pub(crate) struct DocumentsPartis {
    pub(crate) quand: InstantOuJour,
}

/// LES DOCUMENTS PARTIS DE `mois`, par salarie : le dernier envoi de ceux dont tous les engagements valides du mois sont
/// partis.
pub(crate) fn documents_partis(ctx: &Contexte, mois: Mois, etats: &[engagement::etats::Etat]) -> R<HashMap<IdSalarie, DocumentsPartis>> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let mut out: HashMap<IdSalarie, DocumentsPartis> = HashMap::new();
    // Les documents d'un salarie partent ensemble, pour tous ses engagements valides du mois : un engagement valide dont
    // ils ne sont pas partis (valide apres leur envoi) les rend a envoyer, avec son bulletin.
    let a_envoyer: HashSet<&IdSalarie> = etats
        .iter()
        .filter(|e| matches!(e, engagement::etats::Etat::Valide(_)))
        .filter_map(|e| e.objet().brut.saisie.carte.salarie.as_ref())
        .collect();
    for e in etats {
        if !matches!(e, engagement::etats::Etat::Partis(_)) {
            continue;
        }
        let brut = &*e.objet().brut;
        let (Some(cle), Some(numero)) = (&brut.saisie.carte.salarie, &brut.saisie.carte.numero) else { continue };
        let dernier = departs
            .de(cle, numero)
            .iter()
            .filter(|d| d.envoi == engagement::departs::Envoi::Documents && d.mois.is_some_and(|m| m == mois) && d.par.is_none())
            .map(|d| d.le)
            .max();
        let Some(quand) = dernier else { continue };
        if a_envoyer.contains(cle) {
            continue;
        }
        let plus_recent = out.get(cle).is_some_and(|v| v.quand >= quand);
        if !plus_recent {
            out.insert(cle.clone(), DocumentsPartis { quand });
        }
    }
    Ok(out)
}
/// La phrase de la pastille Documents d'un salarie dont la paie a change depuis l'envoi.
pub(crate) const DOCUMENTS_CADUCS: &str = "la paie a changé depuis l'envoi";

/// LA PASTILLE DOCUMENTS d'un engagement pour un mois. `parti_le` : le dernier envoi de ses documents ; `caduc` : ils
/// sont partis, et sa paie a change depuis la version sur laquelle ils sont partis (`engagement::etats::a_refaire`) --
/// ils ne sont plus les bons, ils sont a renvoyer ; `restent` : ce qui reste a envoyer a son salarie
/// (`documents::papiers_restants`) ; `attente` : celle des documents de son salarie
/// (`documents::pas_encore`).
fn etat_documents(parti_le: Option<InstantOuJour>, caduc: bool, restent: &[crate::documents::PapierDuMois], attente: Option<crate::documents::AttenteDesDocuments>) -> EtatDocuments {
    let d = EtatDocuments { fait: parti_le, caduc: false, pourquoi: "", restent: if parti_le.is_some() { restent.to_vec() } else { Vec::new() }, attente };
    let caduc = d.parti() && caduc;
    EtatDocuments { caduc, pourquoi: if caduc { DOCUMENTS_CADUCS } else { "" }, ..d }
}

/// `DSN_[^\W\d_]+\d{4}(_AR\d+)?\.dsn` : le nom d'une DSN mensuelle.
pub(crate) fn est_une_dsn_mensuelle(nom: &str) -> bool {
    match documents::SorteDePieceProduite::du_nom(nom) {
        Some((documents::SorteDePieceProduite::Dsn, reste)) => reste.strip_suffix(".dsn").is_some_and(nom_du_mois_et_rang),
        _ => false,
    }
}

/// `[^\W\d_]+\d{4}(_AR\d+)?` : ce que le nom d'une DSN mensuelle porte entre `DSN_` et `.dsn`.
fn nom_du_mois_et_rang(reste: &str) -> bool {
    let c: Vec<char> = reste.chars().collect();
    let lettres = c.iter().take_while(|x| etats::lettre_ou_chiffre(**x) && !x.is_ascii_digit() && **x != '_' && !x.is_numeric()).count();
    if lettres == 0 {
        return false;
    }
    let suite = &c[lettres..];
    if suite.len() < 4 || !suite[..4].iter().all(char::is_ascii_digit) {
        return false;
    }
    let fin = &suite[4..];
    fin.is_empty() || (fin.len() > 3 && fin[..3] == ['_', 'A', 'R'] && fin[3..].iter().all(char::is_ascii_digit))
}

/// La phrase de la pastille Contrat d'un engagement dont le contrat n'est pas signe et a change depuis son envoi : il se
/// refait (`ARefaire::Contrat`).
pub(crate) const CONTRAT_A_REFAIRE: &str = "l'engagement a changé depuis l'envoi du contrat, qui n'est pas signé : le contrat est à refaire signer";

/// La meme, pour un contrat signe dont l'engagement a change : un avenant (`ARefaire::Avenant`).
pub(crate) const CONTRAT_SIGNE_A_MODIFIER: &str = "l'engagement a changé depuis le contrat signé : un avenant est à faire signer";

/// La meme, quand l'avenant parti n'est pas signe et que l'engagement a encore change : il se refait sous son numero.
pub(crate) const AVENANT_A_REFAIRE: &str = "l'engagement a changé depuis l'envoi de l'avenant, qui n'est pas signé : l'avenant est à refaire signer";

/// La meme, pour un contrat signe hors du logiciel (`engagement::signe_ailleurs`) dont un terme a change.
pub(crate) const CONTRAT_AILLEURS_A_MODIFIER: &str = "un terme du contrat signé hors de PuppetPaie a changé : un avenant est à faire signer";

/// CE QUI EST PARTI DU CONTRAT D'UN ENGAGEMENT EN SAISIE (`departs`, par son salarie et son numero), qu'aucune decision
/// sur ses papiers ne dit (`papiers_de` : aucune pour lui) : quand son contrat est parti, et comment son dernier papier
/// est parti (le carre dit « Contrat envoyé » ou « Contrat imprimé »).
fn contrat_parti_en_saisie(departs: &engagement::departs::Departs, cle: &IdSalarie, numero: &NumeroContrat) -> (Option<InstantOuJour>, Option<documents::ModeDeRemise>) {
    let fait = departs.de(cle, numero).iter().filter(|d| d.envoi == engagement::departs::Envoi::Contrat).map(|d| d.le.clone()).max();
    let par = fait.as_ref().and(departs.papiers(cle, numero).last()).map(remise_du_papier);
    (fait, par)
}

/// Comment le papier `d` est parti : par courriel, ou imprime pour etre remis.
fn remise_du_papier(d: &engagement::departs::Papier) -> documents::ModeDeRemise {
    if d.par_courriel {
        documents::ModeDeRemise::Courriel
    } else {
        documents::ModeDeRemise::Imprime
    }
}

/// La pastille Contrat d'un engagement.
///
/// `papiers` : la seule decision sur ses papiers (`engagement::etats::etat_des_papiers`), et rien d'autre : quand le
/// dernier papier est parti (`fait`), comment est parti celui qui attend (sinon le dernier, `par`), quand le contrat est
/// revenu signe (`recu`), ce qui est a refaire, et le papier qui attend ; aucune pour un engagement en saisie.
/// `avenants` : les avenants partis, tels que leurs lignes les ecrivent, d'ou se lit celui qui attend.
pub(crate) fn etat_signature(papiers: Option<&EtatDesPapiers>, avenants: Option<&Vec<envois::journal::AvenantParti>>, ailleurs: bool) -> Signature {
    let fait = papiers.and_then(|p| p.dernier.as_ref()).map(|d| d.le);
    let par = papiers.and_then(|p| p.attend.as_ref().or(p.dernier.as_ref())).map(remise_du_papier);
    let recu = papiers.and_then(|p| p.contrat_signe.as_ref()).and_then(|c| c.signe);
    let parti = fait.is_some();
    let attend = papiers.and_then(|p| p.attend.as_ref());
    let avenant_attendu = attend.is_some_and(|d| d.avenant.is_some());
    let a_faire = papiers.map(|p| &p.a_faire);
    let pourquoi = match a_faire {
        Some(AFaire::Contrat { .. }) => CONTRAT_A_REFAIRE,
        Some(AFaire::Avenant { .. }) if avenant_attendu => AVENANT_A_REFAIRE,
        Some(AFaire::Avenant { .. }) if ailleurs => CONTRAT_AILLEURS_A_MODIFIER,
        Some(AFaire::Avenant { .. }) => CONTRAT_SIGNE_A_MODIFIER,
        _ => "",
    };
    Signature {
        fait,
        par: if parti { par } else { None },
        recu,
        caduc: matches!(a_faire, Some(AFaire::Contrat { .. } | AFaire::Avenant { .. })),
        contrat_a_refaire: matches!(a_faire, Some(AFaire::Contrat { .. })),
        pourquoi,
        inconnu: match a_faire {
            Some(AFaire::Inconnu(phrase)) => Some(phrase.clone()),
            _ => None,
        },
        // L'AVENANT QUI ATTEND, tel que sa ligne l'ecrit.
        avenant: avenants.and_then(|a| attend.and_then(|d| d.avenant).and_then(|n| a.iter().rfind(|x| x.numero == Some(n)))).cloned(),
        attend: attend.cloned(),
        a_demander: papiers.is_some_and(|p| p.a_demander().is_some()),
        a_relever: papiers.is_some_and(|p| p.a_relever().is_some()),
        cdi_en_cours: None,
    }
}

// ----------------------------------------------------------- l'aiguillage

/// LES ENGAGEMENTS NON ACTIFS que `mois` montrerait (`engagement::etats::non_actifs_du_mois`), pour qu'ils se lisent :
/// le salarie, son nom, le contrat, depuis quand, et ce que leur desactivation rend a faire (`a_faire`). L'engagement se
/// lit tel qu'il est ecrit (`brut`). Celui qui ne se lit pas ne ferme que lui : son refus, qui le nomme, va dans la
/// seconde liste (`NonActifsDuMois`).
fn non_actifs(ctx: &Contexte, mois: Mois) -> R<NonActifsDuMois> {
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let mut out = NonActifsDuMois::default();
    for lu in engagement::etats::non_actifs_lus_du_mois(ctx, mois)? {
        let n = match lu {
            Ok(n) => n,
            Err(c) => {
                out.refuses.push(c.refus_pour(&ctx.lu, mois));
                continue;
            }
        };
        match non_actif_lu(ctx, &n, &departs) {
            Ok(x) => out.lus.push(x),
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(e) => {
                let qui = engagement::etats::qui_de(ctx, n.objet());
                out.refuses.push(e.reformuler(|p| format!("{} : {}", qui, p)));
            }
        }
    }
    Ok(out)
}

/// Les engagements non actifs du mois (`non_actifs`) : ceux qui se lisent, et le refus de chacun des autres, qui le
/// nomme.
#[derive(Default)]
struct NonActifsDuMois {
    lus: Vec<NonActif>,
    refuses: Vec<socle::echec::Echec>,
}

/// Ce que l'ecran lit de l'engagement non actif `n` (`non_actifs`).
fn non_actif_lu(ctx: &Contexte, n: &engagement::etats::NonActif, departs: &engagement::departs::Departs) -> R<NonActif> {
    let b = &*n.objet().brut;
    let cle = b.saisie.carte.salarie.clone();
    // Un salarie qu'aucune fiche ne porte se nomme par sa cle.
    let nom = cle.as_ref().map(|c| match ctx.salaries.get(c) {
        Some(f) => super::nom_a_l_ecran(f, c).trim().to_string(),
        None => c.to_string(),
    });
    let contrat = b.saisie.carte.contrat()?.ok_or_else(|| ::engagement::carte::manque(::engagement::saisie::Champ::Debut))?;
    let dit = match &b.saisie.carte.numero {
        Some(numero) => format!("contrat {}, {}", numero, crate::contrats::periode_dite(&contrat)),
        None => format!("contrat sans numéro, {}", crate::contrats::periode_dite(&contrat)),
    };
    Ok(NonActif {
        salarie: cle,
        nom,
        numero: b.saisie.carte.numero.clone(),
        dit,
        contrat,
        non_actif: socle::paris::ecrit::seconde::texte(n.le()),
        non_actif_dit: format!("non actif depuis le {}", n.le().dit()),
        mot: "non actif",
        a_faire: crate::engagement::a_faire_en_phrases(&n.a_refaire(departs)),
    })
}

/// La route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::MoisAOuvrir => {
            let SansCharge {} = charge.lire()?;
            Ok(le_mois_a_ouvrir(porte.ctx, &engagement::variables::variables_de_la_compagnie(&porte.ctx.lu))?.1)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for MoisAOuvrir {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LES DEUX ETATS DE `mois`, servis par une meme lecture (`Moteur`) : les lignes de chaque engagement et ceux qui ne sont
/// pas actifs (ce que `etat-par-engagement` rend : `par_engagement`), et le bilan du mois (`etat-du-mois` : `bilan`), tels
/// que l'ecran d'un mois les lit (`etat_garde`). A LA LECTURE, UNE SEULE SURCOUCHE : les envois du mois en cours
/// (`envois_en_fond::EnvoisDuMois`) se disent a la place des gestes qu'ils font, dans l'un comme dans l'autre.
pub(crate) struct LesDeuxEtats {
    mois: Mois,
    lignes: std::sync::Arc<LignesDuMois>,
    /// Le rang de chaque ligne de `lignes` dans l'ordre de l'ecran, celui des cartes (`mois::place_du_debut`) : les
    /// engagements, puis les versements de rappels.
    ordre: Vec<usize>,
    /// Les cartes du mois sans ligne (`LigneRefusee`) qui ont une adresse : chacune rendue avec son refus, apres les
    /// lignes.
    refusees: Vec<LigneOuverte>,
    /// Ce que la boite des embauches dit de chaque carte validee du mois sans ligne dont la DPAE reste a faire
    /// (`embauche_retenue`) : son refus, qui la nomme. Il ne ferme pas les autres embauches.
    refus_des_embauches: Vec<socle::echec::Echec>,
    /// Les engagements non actifs du mois, ou le refus de leur lecture : il ne ferme pas les lignes des engagements.
    non_actifs: R<NonActifsDuMois>,
    /// Le bilan, ou son refus : il ne ferme pas les lignes des engagements.
    bilan: R<Bilan>,
}

impl LesDeuxEtats {
    /// Le bilan du mois, tel que la page le lit : celui qui est garde, et les envois en cours a la place de leurs gestes.
    pub(crate) fn bilan(&self, envois: &crate::envois_en_fond::EnvoisDuMois) -> R<std::borrow::Cow<'_, Bilan>> {
        let bilan = self.bilan.as_ref().map_err(Clone::clone)?;
        if envois.aucun_en_cours() {
            return Ok(std::borrow::Cow::Borrowed(bilan));
        }
        let mut b = bilan.clone();
        b.pendant_les_envois(envois);
        Ok(std::borrow::Cow::Owned(b))
    }

    /// Le bilan garde, sans les envois (ce que le filet emporte, la phrase de l'ecran du mois), ou son refus.
    pub(crate) fn bilan_garde(&self) -> &R<Bilan> {
        &self.bilan
    }

    /// La phrase du mois : combien d'engagements il a.
    fn phrase_du_mois(&self) -> Phrase {
        match self.lignes.lignes.len() + self.lignes.refusees.len() {
            0 => socle::phrase!("Aucun engagement enregistré en {}.", self.mois.libelle(socle::mois::Graphie::Accentuee)),
            n => socle::phrase!("Engagements du mois : {}.", n),
        }
    }

    /// `etat-par-engagement` : la phrase du mois, et ce que la page lit de chaque engagement (`LigneLue`), chacun tel
    /// qu'il se montre. Un envoi en cours de ce mois se dit a la place des gestes de son etape. Ce que montre la boite
    /// d'un carre se lit a son ouverture (`boite_du_carre`, `pieces-parties`).
    /// Un engagement non actif qui ne se lit pas, ou leur lecture qui refuse, se dit dans la phrase : les autres se lisent.
    /// `paies` : ce que chaque ligne fermee dit de sa paie, que l'apercu du mois a lu (`mois::Apercu`) ; `sans_paies` :
    /// le refus de cet apercu, qui laisse les lignes sans montant, quand la reponse est seule a pouvoir le dire.
    pub(crate) fn par_engagement<'a>(&'a self, envois: &crate::envois_en_fond::EnvoisDuMois, paies: &'a super::mois::PaiesFermees, sans_paies: Option<&socle::echec::Echec>) -> R<EtatParEngagement<'a>> {
        let paie = |l: &Ligne| paies.iter().find(|(id, _)| *id == l.engagement).map(|(_, p)| p);
        let lignes = self.ordre.iter().filter_map(|n| self.lignes.lignes.get(*n));
        let engagements: Vec<LigneLue> = lignes.map(|l| LigneLue::de(l, self.mois, envois, paie(l))).chain(self.refusees.iter().cloned().map(LigneLue::Ouverte)).collect();
        let (non_actifs, refuses): (&[NonActif], Vec<String>) = match &self.non_actifs {
            Ok(n) => (&n.lus, n.refuses.iter().map(|e| e.phrase.clone()).collect()),
            Err(e) => (&[], vec![format!("Les engagements retirés de ce mois ne se lisent pas : {}", e.phrase)]),
        };
        let refuses: Vec<String> = refuses.into_iter().chain(sans_paies.map(|e| e.phrase.clone())).collect();
        let phrase = match refuses.is_empty() {
            true => self.phrase_du_mois(),
            false => socle::phrase!("{} {}", self.phrase_du_mois(), refuses.join(" ")),
        };
        let des_fermees = engagements.iter().any(|l| matches!(l, LigneLue::Fermee(_))).then(|| DesFermees::du(self.mois));
        Ok(EtatParEngagement { phrase, mois: self.mois, des_fermees, engagements, non_actifs })
    }

    /// `embauches-du-mois` : la boite des DPAE ; une DPAE en cours d'envoi y dit son envoi a la place de son choix.
    pub(crate) fn embauches(&self, envois: &crate::envois_en_fond::EnvoisDuMois) -> R<EmbauchesDuMois> {
        let choix: Vec<(&Ligne, Choix)> = self.lignes.lignes.iter().map(|l| (l, l.dpae_choix.pendant_les_envois(envois, l.vue.salarie.as_ref(), l.vue.numero.as_ref()))).collect();
        // Toutes parties et aucune a cocher d'avance : c'est ce qu'il y a a dire.
        let note = if self.refus_des_embauches.is_empty() && !choix.is_empty() && choix.iter().all(|(_, c)| c.parti.is_some() && !c.cochee) {
            format!("Toutes les embauches {} sont déclarées.", socle::texte::de(&self.mois.libelle(socle::mois::Graphie::Accentuee)))
        } else {
            let refus = self.refus_des_embauches.iter().map(|e| e.phrase.as_str());
            refus.chain([crate::ouverture::aide("dpae_cochees")?]).collect::<Vec<_>>().join(" ")
        };
        let information = |t: String| crate::Encart::de(socle::ecran::EtatDEcran::Information, "", t);
        let mut encarts = vec![information(note)];
        // Les embauches cochees passent a l'apercu du depot, qui ecrit leur DPAE ; le test et le reel partent de sa boite,
        // au choix de la personne. Celles dont la DPAE est en cours d'envoi ne se cochent pas.
        let mut gestes = Vec::new();
        if choix.iter().any(|(_, c)| c.part.is_some()) {
            encarts.push(information(crate::ouverture::aide("dpae_heure")?.to_string()));
            let cochees = PartDeLaDpae { engagements: choix.iter().filter(|(_, c)| c.cochee).filter_map(|(_, c)| c.part.clone()).collect() };
            let mut charge = Designation::du_mois(Quoi::Dpae, self.mois);
            charge.engagements = Some(cochees.engagements.clone());
            let cases = vec![crate::declaration::cle!(Designation, engagements)];
            gestes.push(crate::imprevus::GesteDeRoute::avec_cases(Route::DepotApercu, charge, PREPARER_LA_DPAE, cases, cochees, crate::SansCharge {}));
        }
        let rangs = choix.iter().map(|(l, c)| rang_de_l_embauche(l, c)).collect();
        Ok(EmbauchesDuMois {
            phrase: self.phrase_du_mois(),
            mois: self.mois,
            boite: crate::ecran::EcranEnBoite {
                titre: format!("Déclarer les embauches — {}", self.mois.libelle(socle::mois::Graphie::Accentuee)),
                fermer: crate::FERMER,
                se_ferme_apres_un_geste: false,
                ecran: EcranDesEmbauches { encarts, gestes, rangs, ..EcranDesEmbauches::vide() },
            },
        })
    }
}

const PREPARER_LA_DPAE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Préparer la DPAE…");

/// LA BOITE DU CARRE `acte` DE LA LIGNE `l` d'un engagement (`Moteur::ligne_d_un_engagement`), telle qu'elle s'ouvre : un
/// envoi en cours de son etape s'y dit a la place de ses gestes qui envoient. Un carre sans pieces n'a pas de boite.
pub(crate) fn boite_du_carre(l: &Ligne, envois: &crate::envois_en_fond::EnvoisDuMois, acte: ActeDuCarre) -> Option<BoiteDUnCarre> {
    let v = &l.vue;
    let c = l.carres.iter().find(|c| c.cle == acte.etape())?.pendant_les_envois(envois, v.salarie.as_ref(), v.numero.as_ref());
    let pieces = c.pieces?;
    let titre = match v.nom.as_deref() {
        Some(nom) => format!("{} — {}", c.titre, nom),
        None => c.titre.to_string(),
    };
    let dit: Vec<String> = [v.spectacle.clone().or_else(|| v.libelle_nature.clone()), v.bornes.as_ref().map(crate::contrats::periode_dite)].into_iter().flatten().collect();
    Some(BoiteDUnCarre { titre, dit: (!dit.is_empty()).then(|| dit.join(", ")), etat: c.phrase, pieces })
}

/// LES DEUX ETATS DU MOIS `mois` (`etat-par-engagement`, `etat-du-mois`, la piece de l'ecran du mois).
pub(crate) fn les_deux_etats(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois) -> R<LesDeuxEtats> {
    let mut m = Moteur::nouveau(ctx, compagnie);
    let lignes = m.etat_par_engagement(mois)?;
    let non_actifs = match non_actifs(ctx, mois) {
        Err(e) if e.vient_du_disque() => return Err(e),
        lus => lus,
    };
    let bilan = m.bilan_du_mois(mois);
    let refusees = lignes
        .refusees
        .iter()
        .filter_map(|r| {
            let engagement = r.adresse()?.clone();
            let gestes = r.gestes(mois, &engagement);
            Some(LigneOuverte { engagement, validee: gestes.validee(), gestes: gestes.d_une_fermee().then_some(gestes), etats: Err(crate::enveloppe::Refus::de(Some(Route::EtatParEngagement), r.refus().clone())) })
        })
        .collect();
    let departs = m.departs()?;
    let refus_des_embauches = lignes
        .refusees
        .iter()
        .filter_map(|r| match r {
            LigneRefusee::Engagement(c) if c.est_validee() && embauche_retenue(&departs, mois, &c.objet) => Some(c.refus_pour(&ctx.lu, mois)),
            LigneRefusee::Engagement(_) | LigneRefusee::Versement { .. } => None,
        })
        .collect();
    let mut ordre: Vec<usize> = (0..lignes.lignes.len()).collect();
    ordre.sort_by_cached_key(|n| {
        // Les versements suivent les engagements, dans l'ordre ou l'ecran les lit.
        lignes.lignes.get(*n).map(|l| (l.engagement.sorte != engagement::stock::SorteDeCarte::Versement).then(|| super::mois::place_du_debut(ctx, l.debut_montre, l.vue.salarie.as_ref()))).map(|p| (p.is_none(), p))
    });
    Ok(LesDeuxEtats { mois, lignes, ordre, refusees, refus_des_embauches, non_actifs, bilan })
}

/// Le refus des etats d'une carte que l'ecran de `mois` ne montre pas (ses dates l'ont mise dans un autre mois) : il
/// ne remplace que ses carres, et dit ou la retrouver.
fn pas_a_l_ecran(mois: Mois) -> socle::echec::Echec {
    socle::refus!("Cet engagement n'est pas dans {} : choisissez le mois de ses dates pour le voir.", mois.libelle(Graphie::Accentuee))
}

/// QUELLE CARTE DE L'ECRAN D'UN MOIS on rend (`CarteRendue`) : retiree par le geste, neuve (rien ne l'a encore ecrite),
/// ou ecrite, par son adresse (celle d'un engagement, ou d'un versement de rappels), avec ses gestes, tires de ce que
/// la route a lu de la carte pour agir, les variables de la compagnie que ses etats calculent, et la route qui la rend,
/// que porte le refus de ses etats.
pub(crate) enum QuelleCarte<'a> {
    Retiree,
    Neuve,
    Ecrite { id: &'a engagement::stock::AdresseDeLaCarte, gestes: crate::engagement::GestesDeLaCarte, compagnie: &'a engagement::variables::VariablesDeLaCompagnie, route: Route },
}

/// LA CARTE RENDUE, LE SEUL TYPE QUI LA PORTE : retiree, neuve (ses gestes), ou ecrite (son adresse, ses gestes, et ses
/// etats : sa ligne entiere, ses carres, ou le refus de leur calcul). Les gestes sont un champ obligatoire, tires sans
/// echec de ce que la route a lu de la carte (`GestesDeLaCarte`) ; ce qui peut echouer (les etats, que prepare le mois) est un
/// champ a part, et un refus n'y remplace que les carres. Chaque route qui pose ou change une carte la rend
/// (`trousse-des-cartes` et `copier-engagement` qui la posent neuve, `enregistrer-saisie`, `valider-engagement`,
/// `modifier-engagement`, `annuler-modification`, `retirer-engagement`), et `etat-par-engagement` celle qu'on ouvre,
/// faite par `CarteRendue::de`, et par elle seule. Elle s'ecrit
/// `sorte` (`retiree`, `neuve`, `ecrite`), `engagement`, `validee` (ce que la page lit pour savoir si la carte est
/// validee, jamais ses carres), `gestes`, puis `etats` ou `refus` (qui porte la route qui a rendu la carte).
#[derive(Debug, Clone)]
pub(crate) enum CarteRendue {
    Retiree,
    Neuve { gestes: crate::engagement::GestesDeLaCarte },
    Ecrite { engagement: engagement::stock::AdresseDeLaCarte, gestes: crate::engagement::GestesDeLaCarte, etats: Result<LigneDePage, crate::enveloppe::Refus> },
}

impl CarteRendue {
    /// La carte `quelle` de l'ecran de `mois`, telle que la compagnie l'a maintenant : la seule fonction qui la rend. Ses
    /// etats se lisent comme pour l'ecran du mois, et seule sa ligne se construit (`Moteur::ligne_de_la_carte`).
    pub(crate) fn de(ctx: &Contexte, mois: Mois, quelle: QuelleCarte<'_>) -> CarteRendue {
        match quelle {
            QuelleCarte::Retiree => CarteRendue::Retiree,
            QuelleCarte::Neuve => CarteRendue::Neuve { gestes: crate::engagement::GestesDeLaCarte::neuve(mois) },
            QuelleCarte::Ecrite { id, gestes, compagnie, route } => {
                let etats = etats_de_la_carte(ctx, compagnie, mois, id).map_err(|e| crate::enveloppe::Refus::de(Some(route), e));
                CarteRendue::Ecrite { engagement: id.clone(), gestes, etats }
            }
        }
    }
}

/// Les etats de la carte `id` de l'ecran de `mois` : sa ligne entiere. Refus : une valeur attend d'etre saisie de
/// nouveau, ce que le mois prepare refuse, ou l'ecran ne la montre pas.
fn etats_de_la_carte(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois, id: &engagement::stock::AdresseDeLaCarte) -> R<LigneDePage> {
    let l = Moteur::nouveau(ctx, compagnie).ligne_de_la_carte(mois, id)?.ok_or_else(|| pas_a_l_ecran(mois))?;
    Ok(LigneDePage::de(&l, mois, &crate::envois_en_fond::EnvoisDuMois::de(&ctx.racine, mois)))
}

impl Serialize for CarteRendue {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(None)?;
        match self {
            CarteRendue::Retiree => m.serialize_entry("sorte", "retiree")?,
            CarteRendue::Neuve { gestes } => {
                m.serialize_entry("sorte", "neuve")?;
                m.serialize_entry("gestes", gestes)?;
            }
            CarteRendue::Ecrite { engagement, gestes, etats } => {
                m.serialize_entry("sorte", "ecrite")?;
                m.serialize_entry("engagement", engagement)?;
                m.serialize_entry("validee", &gestes.validee())?;
                m.serialize_entry("gestes", gestes)?;
                match etats {
                    Ok(l) => m.serialize_entry("etats", l)?,
                    Err(r) => m.serialize_entry("refus", r)?,
                }
            }
        }
        m.end()
    }
}

/// UNE CARTE LUE (`etat-par-engagement` dont la charge nomme la carte) : sa phrase, et la carte rendue, avec ses gestes,
/// comme chaque geste d'une carte la rend (`CarteRendue`).
#[derive(Debug, Serialize)]
pub(crate) struct UneCarte {
    phrase: Phrase,
    carte: CarteRendue,
}

impl Dite for UneCarte {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// La carte `id` de l'ecran de `mois`, lue (`UneCarte`) : ses gestes, ceux de sa seule adresse, sans calcul
/// (`mois::gestes_de_l_adresse`), et ses etats, ou le refus de leur calcul.
pub(crate) fn une_carte(ctx: &Contexte, mois: Mois, id: &engagement::stock::AdresseDeLaCarte) -> R<UneCarte> {
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let gestes = crate::mois::gestes_de_l_adresse(ctx, mois, id)?;
    Ok(UneCarte {
        phrase: socle::phrase!("Engagement {}.", socle::texte::de(&mois.libelle(Graphie::Accentuee))),
        carte: CarteRendue::de(ctx, mois, QuelleCarte::Ecrite { id, gestes, compagnie, route: Route::EtatParEngagement }),
    })
}

/// LE MOIS A OUVRIR (`mois-a-ouvrir`), tel que l'ouverture le lit (`etat_garde`) : le mois, et la reponse rendue.
pub(crate) fn le_mois_a_ouvrir(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie) -> R<(Mois, Rendu)> {
    let m = Moteur::nouveau(ctx, compagnie).mois_a_ouvrir()?;
    Ok((m.mois, Rendu::de(&m)?))
}

/// Les etapes `cles`, telles qu'une phrase les nomme, dans l'ordre du mois.
fn noms_des_etapes(cles: &[QuelleEtape]) -> String {
    ORDRE.iter().filter(|c| cles.contains(c)).map(|c| c.nom()).collect::<Vec<_>>().join(", ")
}

/// CE QUI RESTE AUX MOIS PASSES et qu'aucun rappel ne dit (la DPAE et la DSN ont les leurs) : le plus ancien, avec le geste
/// qui l'ouvre ; les autres se nomment sous lui. `None` : rien.
pub(crate) struct ResteDesMoisPasses {
    pub(crate) titre: String,
    pub(crate) dit: Vec<String>,
    pub(crate) ouvrir: Action,
}

/// Le reste des mois passes, lu de ce qui est ecrit, sans calcul. Un mois qui ne se lit pas le dit a sa place, et ne tait
/// pas les autres.
pub(crate) fn reste_des_mois_passes(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie) -> R<Option<ResteDesMoisPasses>> {
    let mut m = Moteur::nouveau(ctx, compagnie);
    m.ecrit = true;
    let mut restent: Vec<(Mois, String)> = Vec::new();
    for mois in crate::rappels::mois_a_parcourir(ctx, compagnie, ctx.aujourdhui)? {
        if mois >= ctx.aujourdhui.mois_civil() || m.exercice_clos(mois.annee())? {
            continue;
        }
        match socle::echec::ou_son_refus(m.etapes_restantes(mois))? {
            Ok(reste) => {
                let reste: Vec<QuelleEtape> = reste.into_iter().filter(|c| matches!(c, QuelleEtape::Signature | QuelleEtape::Documents)).collect();
                if !reste.is_empty() {
                    restent.push((mois, format!("il reste {}", noms_des_etapes(&reste))));
                }
            }
            Err(e) => restent.push((mois, e.phrase)),
        }
    }
    let mut lignes = restent.into_iter().map(|(mois, reste)| (mois, format!("{} : {}", mois.libelle(Graphie::Accentuee), reste)));
    let Some((mois, titre)) = lignes.next() else { return Ok(None) };
    let ouvrir = action(Route::EtatDuMois, ChargeMois { mois }, None, "Ouvrir le mois".into());
    Ok(Some(ResteDesMoisPasses { titre, dit: lignes.map(|(_, l)| l).collect(), ouvrir }))
}

/// CE QUI RESTE AUX MOIS DE L'ANNEE `annee` : une phrase par mois qui n'est pas fini.
pub(crate) fn reste_de_l_annee(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, annee: socle::mois::Annee) -> R<Vec<String>> {
    let mut m = Moteur::nouveau(ctx, compagnie);
    m.ecrit = true;
    let mut out = Vec::new();
    for mois in annee.les_mois() {
        let reste = m.etapes_restantes(mois)?;
        if !reste.is_empty() {
            out.push(format!("{} ({})", mois.libelle(Graphie::Accentuee), noms_des_etapes(&reste)));
        }
    }
    Ok(out)
}

/// Ce que la DPAE d'une embauche declare, en 16 caracteres : l'identite du salarie telle que l'engagement la lit, les
/// la periode du contrat, le spectacle, la nature ; pas les taux ni les cachets. Un test de DPAE fait sur une autre empreinte
/// ne vaut plus.
fn empreinte_de_l_embauche(e: &engagement::Engagement, sal: &droit::fiche::ChampsSalarie) -> EmpreinteCourte {
    /// Ce que l'empreinte couvre, ecrit en JSON : une case vide y est `null`.
    #[derive(serde::Serialize)]
    struct Embauche<'a> {
        contrat: PeriodeOuverte,
        spectacle: Option<&'a droit::contexte::IdSpectacle>,
        nir: Option<&'a droit::fiche::Nir>,
        nom: Option<&'a str>,
        prenom: Option<&'a str>,
        date_naissance: Option<Jour>,
        lieu_naissance: Option<&'a str>,
        departement_naissance: Option<&'a str>,
        sexe: Option<&'a str>,
        nature: &'a str,
    }
    let embauche = Embauche {
        contrat: e.contrat(),
        spectacle: e.spectacle.as_ref(),
        nir: sal.nir.dite(),
        nom: sal.nom.portee(),
        prenom: sal.prenom.portee(),
        date_naissance: sal.date_naissance.dite().copied(),
        lieu_naissance: sal.lieu_naissance.portee(),
        departement_naissance: sal.departement_naissance.portee(),
        sexe: sal.sexe.code(),
        nature: e.nature.cle(),
    };
    Empreinte::des_octets(socle::ecriture::json_en_ligne(&embauche).as_bytes()).courte()
}
